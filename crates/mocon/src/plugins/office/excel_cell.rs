use super::template::{edit_clauses, quoted, read_part};
use crate::{
    plugins::{
        presentation::{
            chart_edit::{
                SHEET, STRICT_SHEET, coordinate, remove_shared_count, without_attribute,
                write_workbook_parts,
            },
            order::{relationship_id, replace_spans},
            structure::{read_links, relationship_part},
        },
        workbook,
    },
    run::{Document, DocumentFormat, MAX_PROMPT},
};
use anyhow::{Context, Result, bail, ensure};
use quick_xml::{
    NsReader, Writer,
    events::{BytesStart, Event},
    name::ResolveResult,
};
use serde::{Deserialize, Serialize};
use serde_json::Number;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Cursor,
    ops::Range,
};
use zip::ZipArchive;

const BOOK: &str = "xl/workbook.xml";
const MAX_EDITS: usize = 20;
const MAX_CELLS: usize = 500;
const EXAMPLE: &str = "请指定工作表、单元格或范围和新值，例如「把『库存』工作表的 C5:C10 填为 42，清空 D5」。文字请加引号";
type Position = (usize, usize);
type SheetTargets<'a> = BTreeMap<usize, BTreeMap<usize, &'a Value>>;
type Targets<'a> = BTreeMap<&'a str, SheetTargets<'a>>;

#[derive(Clone, Deserialize, Serialize, PartialEq)]
#[serde(untagged)]
pub(super) enum Edits {
    Single(Edit),
    Batch(Vec<Edit>),
}

#[derive(Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Edit {
    sheet: String,
    address: String,
    value: Value,
}

#[derive(Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Value {
    Text(String),
    Number(String),
    Bool(bool),
    Formula(String),
    Blank,
}

impl Edits {
    pub(super) fn parse(instruction: &str) -> Result<Self> {
        let edits = Self::parse_instructions(instruction)?;
        edits.targets()?;
        Ok(edits)
    }

    pub(super) fn parse_instructions(instruction: &str) -> Result<Self> {
        ensure!(instruction.len() <= MAX_PROMPT, "修改请求超过 16 KiB");
        let mut edits: Vec<Edit> = Vec::new();
        for clause in edit_clauses(instruction) {
            ensure!(edits.len() < MAX_EDITS, "一次最多提交 {MAX_EDITS} 项修改");
            let previous_sheet = edits.last().map(|edit| edit.sheet.as_str());
            edits.push(
                Edit::parse(clause, previous_sheet)
                    .with_context(|| format!("第 {} 项 Excel 修改无效", edits.len() + 1))?,
            );
        }
        ensure!(!edits.is_empty(), "{EXAMPLE}");
        Ok(if edits.len() == 1 {
            Self::Single(edits.pop().unwrap())
        } else {
            Self::Batch(edits)
        })
    }

    fn as_slice(&self) -> &[Edit] {
        match self {
            Self::Single(edit) => std::slice::from_ref(edit),
            Self::Batch(edits) => edits,
        }
    }

    fn targets(&self) -> Result<(Targets<'_>, usize)> {
        ensure!(
            (1..=MAX_EDITS).contains(&self.as_slice().len()),
            "一次可提交 1–{MAX_EDITS} 项修改"
        );
        let mut targets = Targets::new();
        let mut formulas = BTreeMap::new();
        let mut count = 0;
        for edit in self.as_slice() {
            let ((left, top), (right, bottom)) = edit.validate()?;
            if let Value::Formula(formula) = &edit.value {
                ensure!(
                    left == right && top == bottom,
                    "每条公式须指定一个目标单元格"
                );
                formulas
                    .entry(edit.sheet.as_str())
                    .or_insert_with(Vec::new)
                    .push(((left, top), formula_bounds(formula)?));
            }
            count += (right - left + 1) as u64 * (bottom - top + 1) as u64;
            ensure!(
                count <= MAX_CELLS as u64,
                "一次最多修改 {MAX_CELLS} 个单元格"
            );
            let rows = targets.entry(edit.sheet.as_str()).or_default();
            for row in top..=bottom {
                let cells = rows.entry(row).or_default();
                for column in left..=right {
                    ensure!(
                        cells.insert(column, &edit.value).is_none(),
                        "工作表「{}」的 {} 出现多次，请只指定一次",
                        edit.sheet,
                        address(column, row)
                    );
                }
            }
        }
        for (sheet, mut pending) in formulas {
            while !pending.is_empty() {
                let next = pending
                    .iter()
                    .position(|(_, ((left, top), (right, bottom)))| {
                        !pending.iter().any(|((column, row), _)| {
                            left <= column && column <= right && top <= row && row <= bottom
                        })
                    })
                    .with_context(|| format!("工作表「{sheet}」的新公式互相引用或引用自身"))?;
                pending.swap_remove(next);
            }
        }
        Ok((targets, count as usize))
    }

    pub(super) fn preview(&self) -> String {
        self.as_slice()
            .iter()
            .map(Edit::preview)
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub(super) fn build(&self, source: &Document) -> Result<(Document, usize)> {
        let (targets, count) = self.targets()?;
        let names_of_sheets = targets.keys().copied().collect();
        let mut zip = ZipArchive::new(Cursor::new(source.bytes.as_ref()))?;
        let names = zip.file_names().map(str::to_owned).collect();
        ensure!(
            !zip.file_names()
                .any(|name| name.starts_with("_xmlsignatures/")
                    || name.eq_ignore_ascii_case("xl/vbaProject.bin")),
            "请先另存为普通、未签名的 .xlsx 工作簿"
        );
        let links = read_links(
            &read_part(&mut zip.by_name(&relationship_part(BOOK))?)?,
            BOOK,
            &names,
        )?;
        let (ids, book) = update_book(&read_part(&mut zip.by_name(BOOK)?)?, &names_of_sheets)?;
        let mut parts: BTreeMap<&str, Vec<u8>> = BTreeMap::new();
        let mut checks = BTreeMap::new();
        let mut named_parts = BTreeMap::new();
        let mut from_shared = false;
        for (name, targets) in targets {
            let id = &ids[name];
            let mut matches = links.iter().filter(|link| &link.id == id);
            let sheet = matches
                .next()
                .filter(|link| link.kind.ends_with("/worksheet"))
                .and_then(|link| link.target.as_deref())
                .with_context(|| format!("「{name}」需要是普通工作表"))?;
            ensure!(
                matches.next().is_none()
                    && sheet != BOOK
                    && named_parts.insert(sheet, name).is_none(),
                "工作表的部件关系无效"
            );
            let original = read_part(&mut zip.by_name(sheet)?)?;
            let change = apply_sheet(&original, &targets)
                .with_context(|| format!("无法修改工作表「{name}」"))?;
            if let Some(xml) = change.xml {
                parts.insert(sheet, xml);
            }
            from_shared |= change.from_shared;
            checks.insert(sheet, (name, targets, change.expected));
        }
        if parts.is_empty() {
            return Ok((source.clone(), count));
        }
        parts.insert(BOOK, book);
        if from_shared {
            let path = links
                .iter()
                .find(|link| link.kind.ends_with("/sharedStrings"))
                .and_then(|link| link.target.as_deref())
                .context("工作簿缺少共享字符串表")?;
            ensure!(
                path != BOOK && !named_parts.contains_key(path),
                "共享字符串表关系无效"
            );
            if let Some(xml) = remove_shared_count(&read_part(&mut zip.by_name(path)?)?)? {
                parts.insert(path, xml);
            }
        }
        let document = Document::new(DocumentFormat::Xlsx, write_workbook_parts(zip, parts)?)?;
        let mut zip = ZipArchive::new(Cursor::new(document.bytes.as_ref()))?;
        for (sheet, (name, targets, expected)) in checks {
            let xml = read_part(&mut zip.by_name(sheet)?)?;
            let layout = locate(&xml, &targets)?;
            for ((column, row), expected) in expected {
                let found = layout.rows[&row].cells[&column]
                    .original
                    .as_ref()
                    .map(|(_, span)| &xml[span.clone()]);
                ensure!(
                    found == expected.as_deref(),
                    "副本中工作表「{name}」的 {} 与请求不符",
                    address(column, row)
                );
            }
        }
        Ok((document, count))
    }
}

impl Edit {
    fn parse(instruction: &str, previous_sheet: Option<&str>) -> Result<Self> {
        let text = instruction.trim();
        let text = text.strip_prefix('请').unwrap_or(text).trim_start();
        let text = text.strip_prefix("帮我").unwrap_or(text).trim_start();
        let text = if previous_sheet.is_some() {
            text.strip_prefix(['再', '并']).unwrap_or(text).trim_start()
        } else {
            text
        };
        let (clear, text) = if let Some(text) = text.strip_prefix("清空") {
            (true, text)
        } else if let Some(text) = text.strip_prefix(['把', '将']) {
            (false, text)
        } else {
            ensure!(previous_sheet.is_some(), "{EXAMPLE}");
            (false, text)
        };
        let text = text.trim_start();
        let (sheet, text) = if let Some((sheet, rest)) = quoted(text) {
            let rest = rest
                .trim_start()
                .strip_prefix("工作表")
                .context(EXAMPLE)?
                .trim_start();
            let rest = rest
                .strip_prefix(['的', '中', '里'])
                .unwrap_or(rest)
                .trim_start();
            (sheet, rest.strip_prefix('的').unwrap_or(rest).trim_start())
        } else {
            (previous_sheet.context(EXAMPLE)?, text)
        };
        let text = ["单元格", "区域", "范围"]
            .into_iter()
            .find_map(|kind| text.strip_prefix(kind))
            .unwrap_or(text)
            .trim_start();
        let (first, rest) = take_address(text)?;
        let (address, text) =
            if let Some(rest) = rest.strip_prefix([':', '：', '至', '到', '~', '～']) {
                let (last, rest) = take_address(rest.trim_start())?;
                (format!("{first}:{last}").to_ascii_uppercase(), rest)
            } else {
                (first.to_ascii_uppercase(), rest)
            };
        let text = ["单元格", "区域", "范围"]
            .into_iter()
            .find_map(|kind| text.strip_prefix(kind))
            .unwrap_or(text)
            .trim_start();
        let value = if clear {
            ensure!(sentence_end(text).is_empty(), "{EXAMPLE}");
            Value::Blank
        } else {
            let text = [
                "统一填为",
                "全部填为",
                "全部改为",
                "修改为",
                "设置为",
                "改为",
                "改成",
                "设为",
                "填入",
                "填成",
                "填为",
            ]
            .into_iter()
            .find_map(|verb| text.strip_prefix(verb))
            .context(EXAMPLE)?;
            if let Some(formula) = text.trim_start().strip_prefix("公式") {
                let (value, rest) = quoted(formula.trim_start())
                    .context("请用「」引住公式，例如 填入公式「=SUM(C5:C15)」")?;
                ensure!(sentence_end(rest).is_empty(), "{EXAMPLE}");
                Value::Formula(value.trim().to_ascii_uppercase())
            } else if let Some((value, rest)) = quoted(text) {
                ensure!(sentence_end(rest).is_empty(), "{EXAMPLE}");
                Value::Text(value.into())
            } else {
                match sentence_end(text) {
                    "真" | "TRUE" | "true" => Value::Bool(true),
                    "假" | "FALSE" | "false" => Value::Bool(false),
                    "空白" => Value::Blank,
                    text => Value::Number(text.strip_prefix('+').unwrap_or(text).into()),
                }
            }
        };
        Ok(Self {
            sheet: sheet.into(),
            address,
            value,
        })
    }

    fn validate(&self) -> Result<(Position, Position)> {
        ensure!(
            !self.sheet.is_empty() && self.sheet.encode_utf16().count() <= 31,
            "工作表名称无效"
        );
        match &self.value {
            Value::Text(text) => workbook::validate_text(text)?,
            Value::Number(text) => {
                let number: Number = text.parse().context(EXAMPLE)?;
                let digits = text
                    .split(['e', 'E'])
                    .next()
                    .unwrap_or_default()
                    .replace(['-', '.'], "");
                let significant = digits.trim_matches('0').len();
                ensure!(
                    significant <= 15
                        && workbook::valid_number(&number)
                        && (significant == 0
                            || number.as_f64().is_some_and(|number| number != 0.0)),
                    "数值超出 Excel 可准确保存的范围。请加引号作为文字填写"
                );
            }
            _ => {}
        }
        bounds(&self.address)
    }

    fn preview(&self) -> String {
        let value = match &self.value {
            Value::Text(value) => format!("「{value}」"),
            Value::Number(value) => value.clone(),
            Value::Formula(value) => value.clone(),
            Value::Bool(true) => "TRUE".into(),
            Value::Bool(false) => "FALSE".into(),
            Value::Blank => "空白".into(),
        };
        format!("工作表「{}」的 {} → {value}", self.sheet, self.address)
    }
}

impl Value {
    fn cell_xml(&self, tag: BytesStart<'_>) -> Result<Vec<u8>> {
        let mut tag = without_attribute(&tag, b"t")?;
        let prefix = qualifier(&tag)?;
        let body = match self {
            Value::Blank => {
                let mut writer = Writer::new(Vec::new());
                writer.write_event(Event::Empty(tag))?;
                return Ok(writer.into_inner());
            }
            Value::Text(text) => format!(
                r#"<{prefix}is><{prefix}t xml:space="preserve">{}</{prefix}t></{prefix}is>"#,
                workbook::xml_text(text)
            ),
            Value::Number(value) => format!("<{prefix}v>{value}</{prefix}v>"),
            Value::Formula(value) => {
                let expression = value.strip_prefix('=').context("公式须以等号开头")?;
                format!("<{prefix}f>{}</{prefix}f>", workbook::xml_text(expression))
            }
            Value::Bool(value) => format!("<{prefix}v>{}</{prefix}v>", u8::from(*value)),
        };
        match self {
            Value::Text(_) => tag.push_attribute(("t", "inlineStr")),
            Value::Bool(_) => tag.push_attribute(("t", "b")),
            _ => {}
        }
        element(tag, body.as_bytes())
    }
}

fn take_address(text: &str) -> Result<(&str, &str)> {
    let end = text.bytes().take_while(u8::is_ascii_alphanumeric).count();
    ensure!(end > 0, "{EXAMPLE}");
    Ok((&text[..end], text[end..].trim_start()))
}

fn address(column: usize, row: usize) -> String {
    format!("{}{row}", workbook::column_name(column - 1))
}

fn sentence_end(text: &str) -> &str {
    text.trim().trim_end_matches(['。', '！', '!']).trim_end()
}

fn spreadsheet(ns: ResolveResult<'_>) -> bool {
    matches!(ns, ResolveResult::Bound(ns) if ns.0 == SHEET || ns.0 == STRICT_SHEET)
}

fn position(address: &str) -> Result<Position> {
    let digits = address.trim_start_matches(|ch: char| ch.is_ascii_alphabetic());
    ensure!(
        digits.bytes().all(|byte| byte.is_ascii_digit()) && !digits.starts_with('0'),
        "无效的 Excel 单元格地址 {address}"
    );
    coordinate(address).with_context(|| format!("无效的 Excel 单元格地址 {address}"))
}

fn bounds(range: &str) -> Result<(Position, Position)> {
    let (first, last) = range.split_once(':').unwrap_or((range, range));
    let first = position(first)?;
    let last = position(last)?;
    ensure!(
        first.0 <= last.0 && first.1 <= last.1,
        "无效或反向的单元格范围 {range}"
    );
    Ok((first, last))
}

fn formula_bounds(formula: &str) -> Result<(Position, Position)> {
    const EXAMPLE: &str =
        "支持 SUM、AVERAGE、MIN、MAX、COUNT、COUNTA 及一个同工作表的 A1 区域，例如 =SUM(C5:C15)";
    ensure!(
        formula.len() <= 128 && !formula.chars().any(char::is_control),
        "{EXAMPLE}"
    );
    let (function, range) = formula
        .strip_prefix('=')
        .and_then(|formula| formula.split_once('('))
        .context(EXAMPLE)?;
    ensure!(
        matches!(
            function.trim(),
            "SUM" | "AVERAGE" | "MIN" | "MAX" | "COUNT" | "COUNTA"
        ),
        "{EXAMPLE}"
    );
    let range = range.strip_suffix(')').context(EXAMPLE)?.trim();
    let (first, last) = range.split_once(':').unwrap_or((range, range));
    bounds(&format!("{}:{}", first.trim(), last.trim())).context(EXAMPLE)
}

fn qualifier(tag: &BytesStart<'_>) -> Result<String> {
    let name = tag.name();
    let name = std::str::from_utf8(name.as_ref())?;
    Ok(name
        .rsplit_once(':')
        .map_or_else(String::new, |(prefix, _)| format!("{prefix}:")))
}

fn element(tag: BytesStart<'_>, body: &[u8]) -> Result<Vec<u8>> {
    let mut writer = Writer::new(Vec::new());
    writer.write_event(Event::Start(tag.borrow()))?;
    writer.get_mut().extend_from_slice(body);
    writer.write_event(Event::End(tag.to_end()))?;
    Ok(writer.into_inner())
}

fn update_book<'a>(
    xml: &[u8],
    targets: &BTreeSet<&'a str>,
) -> Result<(BTreeMap<&'a str, String>, Vec<u8>)> {
    let mut reader = NsReader::from_reader(xml);
    let mut root = None;
    let mut ids = BTreeMap::new();
    let mut depth = 0usize;
    let mut sheets = false;
    let mut calc = None;
    let mut insert = None;
    loop {
        let start = reader.buffer_position() as usize;
        let (ns, event) = reader.read_resolved_event()?;
        let empty = matches!(event, Event::Empty(_));
        let in_sheet_ns = spreadsheet(ns);
        match event {
            Event::Start(tag) | Event::Empty(tag) => {
                let local = tag.local_name();
                if depth == 0 {
                    ensure!(
                        root.is_none() && in_sheet_ns && local.as_ref() == b"workbook" && !empty,
                        "无效的 Excel 工作簿 XML"
                    );
                    root = Some(tag.clone());
                } else if depth == 1 {
                    sheets = in_sheet_ns && local.as_ref() == b"sheets" && !empty;
                    if in_sheet_ns && local.as_ref() == b"calcPr" {
                        ensure!(calc.is_none(), "工作簿含重复计算设置");
                        let mut tag = without_attribute(&tag, b"fullCalcOnLoad")?;
                        tag = without_attribute(&tag, b"forceFullCalc")?;
                        tag.push_attribute(("fullCalcOnLoad", "1"));
                        tag.push_attribute(("forceFullCalc", "1"));
                        let mut writer = Writer::new(Vec::new());
                        writer.write_event(if empty {
                            Event::Empty(tag)
                        } else {
                            Event::Start(tag)
                        })?;
                        calc = Some((
                            start..reader.buffer_position() as usize,
                            writer.into_inner(),
                        ));
                    } else if matches!(
                        local.as_ref(),
                        b"oleSize"
                            | b"customWorkbookViews"
                            | b"pivotCaches"
                            | b"smartTagPr"
                            | b"smartTagTypes"
                            | b"webPublishing"
                            | b"fileRecoveryPr"
                            | b"webPublishObjects"
                            | b"extLst"
                    ) {
                        insert.get_or_insert(start);
                    }
                } else if depth == 2
                    && sheets
                    && in_sheet_ns
                    && local.as_ref() == b"sheet"
                    && let Some(name) = tag.try_get_attribute("name")?
                    && let Some(&sheet) =
                        targets.get(name.decode_and_unescape_value(reader.decoder())?.as_ref())
                {
                    let id = relationship_id(&reader, &tag)?.context("工作表缺少关系编号")?;
                    ensure!(
                        ids.insert(sheet, id).is_none(),
                        "工作簿含重复工作表名「{sheet}」"
                    );
                }
                depth += usize::from(!empty);
            }
            Event::End(_) => {
                depth -= 1;
                if depth == 0 {
                    insert.get_or_insert(start);
                }
            }
            Event::DocType(_) => bail!("工作簿含不受支持的 XML 文档类型"),
            Event::Eof => break,
            _ => {}
        }
    }
    ensure!(root.is_some() && depth == 0, "工作簿 XML 不完整");
    for target in targets {
        ensure!(ids.contains_key(target), "找不到工作表「{target}」");
    }
    let patch = if let Some(patch) = calc {
        patch
    } else {
        let offset = insert.context("工作簿 XML 不完整")?;
        let prefix = qualifier(&root.context("工作簿 XML 缺少根元素")?)?;
        (
            offset..offset,
            format!(r#"<{prefix}calcPr fullCalcOnLoad="1" forceFullCalc="1"/>"#).into_bytes(),
        )
    };
    Ok((ids, replace_spans(xml, vec![patch])))
}

struct Container<'a> {
    tag: BytesStart<'a>,
    open: Range<usize>,
    empty: bool,
}

#[derive(Default)]
struct CellLayout<'a> {
    original: Option<(BytesStart<'a>, Range<usize>)>,
    insert: Option<usize>,
}

struct RowLayout<'a> {
    original: Option<Container<'a>>,
    insert: Option<usize>,
    cells: BTreeMap<usize, CellLayout<'a>>,
}

struct Layout<'a> {
    data: Option<Container<'a>>,
    dimension: Option<Range<usize>>,
    rows: BTreeMap<usize, RowLayout<'a>>,
}

struct SheetEdit {
    xml: Option<Vec<u8>>,
    from_shared: bool,
    expected: Vec<(Position, Option<Vec<u8>>)>,
}

fn apply_sheet(original: &[u8], targets: &SheetTargets<'_>) -> Result<SheetEdit> {
    let layout = locate(original, targets)?;
    let data = layout.data.context("工作表缺少 sheetData")?;
    let mut result = SheetEdit {
        xml: None,
        from_shared: false,
        expected: Vec::new(),
    };
    let mut patches = Vec::new();
    let mut insertions: BTreeMap<usize, Vec<u8>> = BTreeMap::new();
    let mut new_rows = Vec::new();
    let mut inserted = false;
    for (&row, columns) in targets {
        let row_layout = &layout.rows[&row];
        let container = row_layout.original.as_ref().unwrap_or(&data);
        let prefix = qualifier(&container.tag)?;
        let mut new_cells = Vec::new();
        let mut row_inserted = false;
        for (&column, &value) in columns {
            let cell = &row_layout.cells[&column];
            let expected = if let Some((tag, span)) = &cell.original {
                result.from_shared |= tag
                    .try_get_attribute("t")?
                    .is_some_and(|attr| attr.value.as_ref() == b"s");
                let changed = value.cell_xml(tag.clone())?;
                patches.push((span.clone(), changed.clone()));
                Some(changed)
            } else if matches!(value, Value::Blank) {
                None
            } else {
                let reference = address(column, row);
                let tag = BytesStart::new(format!("{prefix}c"))
                    .with_attributes([("r", reference.as_str())]);
                let changed = value.cell_xml(tag)?;
                if row_layout.original.is_some() && !container.empty {
                    let offset = cell.insert.context("找不到新单元格的写入位置")?;
                    insertions
                        .entry(offset)
                        .or_default()
                        .extend_from_slice(&changed);
                } else {
                    new_cells.extend_from_slice(&changed);
                }
                row_inserted = true;
                Some(changed)
            };
            result.expected.push(((column, row), expected));
        }
        if !row_inserted {
            continue;
        }
        inserted = true;
        if let Some(row) = &row_layout.original {
            if row.empty {
                let tag = without_attribute(&row.tag, b"spans")?;
                patches.push((row.open.clone(), element(tag, &new_cells)?));
            } else if row.tag.try_get_attribute("spans")?.is_some() {
                let mut writer = Writer::new(Vec::new());
                writer.write_event(Event::Start(without_attribute(&row.tag, b"spans")?))?;
                patches.push((row.open.clone(), writer.into_inner()));
            }
        } else {
            let number = row.to_string();
            let tag =
                BytesStart::new(format!("{prefix}row")).with_attributes([("r", number.as_str())]);
            let row_xml = element(tag, &new_cells)?;
            if data.empty {
                new_rows.extend(row_xml);
            } else {
                let offset = row_layout.insert.context("找不到新行的写入位置")?;
                insertions.entry(offset).or_default().extend(row_xml);
            }
        }
    }
    if !new_rows.is_empty() {
        patches.push((data.open, element(data.tag, &new_rows)?));
    }
    // The dimension and row spans are hints. Excel derives the new used range.
    if inserted && let Some(dimension) = layout.dimension {
        patches.push((dimension, Vec::new()));
    }
    for (span, replacement) in &mut patches {
        if let Some(mut prefix) = insertions.remove(&span.start) {
            prefix.append(replacement);
            *replacement = prefix;
        }
    }
    patches.extend(
        insertions
            .into_iter()
            .map(|(offset, bytes)| (offset..offset, bytes)),
    );
    result.xml = (!patches.is_empty()).then(|| replace_spans(original, patches));
    Ok(result)
}

impl RowLayout<'_> {
    fn insert_remaining_cells(&mut self, column: usize, offset: usize) {
        for (_, cell) in self.cells.range_mut((column + 1)..) {
            cell.insert.get_or_insert(offset);
        }
    }
}

fn first_protected(
    rows: &BTreeMap<usize, RowLayout<'_>>,
    ((left, top), (right, bottom)): (Position, Position),
    allow: Option<Position>,
) -> Option<Position> {
    for (&row, layout) in rows.range(top..=bottom) {
        for (&column, _) in layout.cells.range(left..=right) {
            if Some((column, row)) != allow {
                return Some((column, row));
            }
        }
    }
    None
}

fn locate<'a>(xml: &'a [u8], targets: &SheetTargets<'_>) -> Result<Layout<'a>> {
    let mut layout = Layout {
        data: None,
        dimension: None,
        rows: targets
            .iter()
            .map(|(&row, cells)| {
                (
                    row,
                    RowLayout {
                        original: None,
                        insert: None,
                        cells: cells
                            .keys()
                            .map(|&column| (column, CellLayout::default()))
                            .collect(),
                    },
                )
            })
            .collect(),
    };
    let mut reader = NsReader::from_reader(xml);
    let mut depth = 0usize;
    let mut root = false;
    let mut data = false;
    let mut merges = false;
    let mut dimension = None;
    let mut row = 0;
    let mut column = 0;
    let mut in_target_cell = false;
    loop {
        let start = reader.buffer_position() as usize;
        let (ns, event) = reader.read_resolved_event()?;
        let empty = matches!(event, Event::Empty(_));
        let in_sheet_ns = spreadsheet(ns);
        let end = reader.buffer_position() as usize;
        match event {
            Event::Start(tag) | Event::Empty(tag) => {
                let local = tag.local_name();
                let local = local.as_ref();
                match depth {
                    0 => {
                        ensure!(
                            !root && in_sheet_ns && local == b"worksheet" && !empty,
                            "无效的工作表 XML"
                        );
                        root = true;
                    }
                    1 if in_sheet_ns => match local {
                        b"sheetData" => {
                            ensure!(layout.data.is_none(), "工作表含重复的 sheetData");
                            data = !empty;
                            layout.data = Some(Container {
                                tag,
                                open: start..end,
                                empty,
                            });
                        }
                        b"dimension" => {
                            ensure!(layout.dimension.is_none(), "工作表含重复的尺寸记录");
                            if empty {
                                layout.dimension = Some(start..end);
                            } else {
                                dimension = Some(start);
                            }
                        }
                        b"mergeCells" => merges = !empty,
                        b"sheetProtection" => ensure!(
                            !tag.try_get_attribute("sheet")?.is_some_and(|attr| attr
                                .value
                                .as_ref()
                                != b"0"
                                && attr.value.as_ref() != b"false"),
                            "请先在 Excel 中解除编辑保护"
                        ),
                        _ => {}
                    },
                    2 if data => {
                        ensure!(in_sheet_ns && local == b"row", "工作表含不支持的行结构");
                        // ponytail: require explicit, ordered coordinates. Support implicit row or
                        // cell indices if producers that omit r need editing.
                        let row_attr = tag.try_get_attribute("r")?.context("工作表缺少显式行号")?;
                        let number: usize = row_attr
                            .decode_and_unescape_value(reader.decoder())?
                            .parse()?;
                        ensure!(
                            number > row && number <= 1_048_576,
                            "工作表行号超出范围、重复或未排序"
                        );
                        for (_, pending) in layout.rows.range_mut((row + 1)..number) {
                            pending.insert = Some(start);
                        }
                        row = number;
                        column = 0;
                        if let Some(target_row) = layout.rows.get_mut(&row) {
                            target_row.original = Some(Container {
                                tag,
                                open: start..end,
                                empty,
                            });
                        }
                    }
                    2 if merges && in_sheet_ns && local == b"mergeCell" => {
                        let attr = tag.try_get_attribute("ref")?.context("合并区域缺少地址")?;
                        let range = attr.decode_and_unescape_value(reader.decoder())?;
                        let area = bounds(&range)?;
                        if let Some((column, row)) =
                            first_protected(&layout.rows, area, Some(area.0))
                        {
                            bail!(
                                "{} 是合并区域 {range} 的从属单元格，请指定左上角单元格",
                                address(column, row)
                            );
                        }
                    }
                    3 if data => {
                        if in_sheet_ns && local == b"extLst" {
                            if let Some(target_row) = layout.rows.get_mut(&row) {
                                target_row.insert_remaining_cells(column, start);
                            }
                        } else {
                            ensure!(in_sheet_ns && local == b"c", "工作表含不支持的单元格结构");
                            let reference = tag
                                .try_get_attribute("r")?
                                .context("工作表缺少显式单元格地址")?;
                            let (current, cell_row) =
                                position(&reference.decode_and_unescape_value(reader.decoder())?)?;
                            ensure!(
                                cell_row == row && current > column,
                                "工作表单元格地址重复、乱序或与所在行不符"
                            );
                            if let Some(target_row) = layout.rows.get_mut(&row) {
                                for (_, cell) in target_row.cells.range_mut((column + 1)..current) {
                                    cell.insert.get_or_insert(start);
                                }
                                if let Some(cell) = target_row.cells.get_mut(&current) {
                                    ensure!(
                                        tag.try_get_attribute("cm")?.is_none()
                                            && tag.try_get_attribute("vm")?.is_none(),
                                        "{} 含 Excel 扩展元数据",
                                        address(current, row)
                                    );
                                    in_target_cell = !empty;
                                    cell.original = Some((tag, start..end));
                                }
                            }
                            column = current;
                        }
                    }
                    4 if data && in_sheet_ns && local == b"f" => {
                        let range = tag.try_get_attribute("ref")?;
                        if in_target_cell {
                            let expected = targets.get(&row).and_then(|cells| cells.get(&column));
                            ensure!(
                                matches!(expected, Some(Value::Formula(_)))
                                    && range.is_none()
                                    && tag
                                        .try_get_attribute("t")?
                                        .is_none_or(|mode| mode.value.as_ref() == b"normal"),
                                "{} 含公式或受公式区域保护",
                                address(column, row)
                            );
                        }
                        if let Some(range) = range {
                            let range = range.decode_and_unescape_value(reader.decoder())?;
                            if let Some((column, row)) =
                                first_protected(&layout.rows, bounds(&range)?, None)
                            {
                                bail!("{} 属于公式区域 {range}", address(column, row));
                            }
                        }
                    }
                    4 if in_target_cell => {
                        ensure!(
                            in_sheet_ns && matches!(local, b"v" | b"is"),
                            "{} 含不支持的内容",
                            address(column, row)
                        );
                    }
                    _ => {}
                }
                depth += usize::from(!empty);
            }
            Event::End(_) => {
                depth -= 1;
                if depth == 3 && in_target_cell {
                    in_target_cell = false;
                    let cell = layout
                        .rows
                        .get_mut(&row)
                        .unwrap()
                        .cells
                        .get_mut(&column)
                        .unwrap();
                    cell.original.as_mut().unwrap().1.end = end;
                } else if depth == 2 && data {
                    if let Some(target_row) = layout.rows.get_mut(&row) {
                        target_row.insert_remaining_cells(column, start);
                    }
                } else if depth == 1 {
                    if data {
                        for (_, pending) in layout.rows.range_mut((row + 1)..) {
                            pending.insert = Some(start);
                        }
                    }
                    data = false;
                    merges = false;
                    if let Some(start) = dimension.take() {
                        layout.dimension = Some(start..end);
                    }
                }
            }
            Event::DocType(_) => bail!("工作表含不受支持的 XML 文档类型"),
            Event::Eof => {
                ensure!(root && depth == 0, "工作表 XML 不完整");
                return Ok(layout);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aggregates_use_ordinary_formula_cells_and_reject_batch_cycles() -> Result<()> {
        let source = br#"<s:worksheet xmlns:s="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><s:sheetData><s:row r="6"><s:c r="B6" s="2"><s:f>SUM(B2:B4)</s:f><s:v>7</s:v></s:c><s:c r="C6"><s:f t="array" ref="C6:C7">C2:C3*2</s:f></s:c></s:row></s:sheetData></s:worksheet>"#;
        let edits = Edits::parse(
            "把「库存」工作表的 B6 填入公式「=sum(B2:B5)」，B7 填入公式「=MAX(B6)」，B8 填入「=SUM(B2:B5)」",
        )?;
        let (targets, count) = edits.targets()?;
        assert_eq!(count, 3);
        let changed = apply_sheet(source, &targets["库存"])?;
        let xml = String::from_utf8(changed.xml.unwrap())?;
        assert!(xml.contains(r#"<s:c r="B6" s="2"><s:f>SUM(B2:B5)</s:f></s:c>"#));
        assert!(xml.contains(r#"<s:c r="B7"><s:f>MAX(B6)</s:f></s:c>"#));
        assert!(xml.contains(r#"<s:c r="B8" t="inlineStr">"#));
        assert!(xml.contains(r#"<s:f t="array" ref="C6:C7">C2:C3*2</s:f>"#));
        assert!(locate(xml.as_bytes(), &targets["库存"]).is_ok());

        for request in [
            "把「库存」工作表的 B6 填入公式「=SUM(B2:B6)」",
            "把「库存」工作表的 B6 填入公式「=SUM(B7)」，B7 填入公式「=SUM(B6)」",
            "把「库存」工作表的 B6:B7 填入公式「=COUNT(B2:B3)」",
            "把「库存」工作表的 B6 填入公式「=SUM([外部.xlsx]记录!B2:B4)」",
        ] {
            assert!(Edits::parse(request).is_err(), "{request}");
        }
        for request in [
            "把「库存」工作表的 C6 填入公式「=MIN(C2:C3)」",
            "把「库存」工作表的 C7 填入公式「=MIN(C2:C3)」",
            "把「库存」工作表的 B6 填为 42",
        ] {
            let edits = Edits::parse(request)?;
            assert!(apply_sheet(source, &edits.targets()?.0["库存"]).is_err());
        }
        Ok(())
    }

    #[test]
    fn ranges_preserve_styles_and_plan_sorted_sparse_insertions() -> Result<()> {
        let source = br#"<s:worksheet xmlns:s="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><s:dimension ref="A1:F4"/><s:sheetData><s:row r="1"><s:c r="A1"><s:f>SUM(B2:D4)</s:f></s:c></s:row><s:row r="3" spans="3:6"><s:c r="C3" s="2" t="s"><s:v>1</s:v></s:c><s:c r="F3" s="4"><s:v>14</s:v></s:c></s:row><s:row r="4" spans="1:1"/></s:sheetData></s:worksheet>"#;
        let edits = Edits::parse(
            "把「库存」工作表的 B2:D4 全部填为「00017」，清空 F2 至 F4，XFD4 填入 TRUE",
        )?;
        let (targets, count) = edits.targets()?;
        assert_eq!(count, 13);
        let change = apply_sheet(source, &targets["库存"])?;
        assert!(change.from_shared);
        let xml = String::from_utf8(change.xml.unwrap())?;
        assert!(!xml.contains("spans=") && !xml.contains("dimension"));
        assert!(xml.contains("<s:f>SUM(B2:D4)</s:f>"));
        assert!(xml.contains("<s:c r=\"C3\" s=\"2\" t=\"inlineStr\">"));
        assert!(xml.contains("<s:c r=\"F3\" s=\"4\"/>"));
        assert!(xml.contains("<s:c r=\"XFD4\" t=\"b\"><s:v>1</s:v>"));
        let checked = locate(xml.as_bytes(), &targets["库存"])?;
        for ((column, row), expected) in change.expected {
            let found = checked.rows[&row].cells[&column]
                .original
                .as_ref()
                .map(|(_, span)| &xml.as_bytes()[span.clone()]);
            assert_eq!(found, expected.as_deref());
        }

        let add_guard = |tail: &str| format!("{}{}", xml.trim_end_matches("</s:worksheet>"), tail);
        let merged =
            add_guard("<s:mergeCells><s:mergeCell ref=\"B2:C2\"/></s:mergeCells></s:worksheet>");
        assert!(
            apply_sheet(merged.as_bytes(), &targets["库存"])
                .err()
                .unwrap()
                .to_string()
                .contains("C2")
        );
        let formula = xml.replace("r=\"A1\"><s:f>", "r=\"A1\"><s:f ref=\"A1:B2\">");
        assert!(
            apply_sheet(formula.as_bytes(), &targets["库存"])
                .err()
                .unwrap()
                .to_string()
                .contains("B2")
        );
        assert!(Edits::parse("把「库存」工作表的 A1:J50 填为 1").is_ok());
        assert!(Edits::parse("把「库存」工作表的 A1:J50 填为 1，清空 K1").is_err());
        assert!(Edits::parse("把「库存」工作表的 B2:D4 填为 1，清空 c3").is_err());
        Ok(())
    }
}
