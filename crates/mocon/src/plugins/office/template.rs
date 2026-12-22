use super::excel_cell;
use crate::plugins::presentation::{chart_edit, order, structure};
use crate::run::{Document, DocumentFormat};
use anyhow::{Context, Result, ensure};
use quick_xml::{
    NsReader, Writer,
    escape::{escape, resolve_predefined_entity},
    events::{BytesStart, Event},
    name::ResolveResult,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    io::{self, Cursor, Read, Write as _},
    ops::Range,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

pub(crate) const POWERPOINT: &str = "fill_pptx_template";
pub(crate) const WORD: &str = "fill_docx_template";
const DRAWING: &[u8] = b"http://schemas.openxmlformats.org/drawingml/2006/main";
const STRICT_DRAWING: &[u8] = b"http://purl.oclc.org/ooxml/drawingml/main";
const WORDPROCESSING: &[u8] = b"http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const STRICT_WORDPROCESSING: &[u8] = b"http://purl.oclc.org/ooxml/wordprocessingml/main";
const MAX_FIELDS: usize = 64;
const MAX_KEY_BYTES: usize = 64;
const MAX_VALUES: usize = 16 * 1024;
const MAX_WORD_REPLACEMENTS: usize = 20;
const MAX_PART: usize = 4 * 1024 * 1024;
pub(in crate::plugins) const MAX_PACKAGE_XML: u128 = 48 * 1024 * 1024;
const PRESENTATION: &str = "ppt/presentation.xml";

#[derive(Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Edit {
    pub attachment: usize,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    fields: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    order: Option<Vec<usize>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    delete: Option<Vec<usize>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    duplicate: Option<Vec<usize>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    chart_data: Vec<chart_edit::Edit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    replacement: Option<Replacements>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    excel_cell: Option<excel_cell::Edits>,
}

#[derive(Clone, Deserialize, Serialize, PartialEq)]
#[serde(untagged)]
enum Replacements {
    Single(Replacement),
    Batch(Vec<Replacement>),
}

impl Replacements {
    fn as_slice(&self) -> &[Replacement] {
        match self {
            Self::Single(replacement) => std::slice::from_ref(replacement),
            Self::Batch(replacements) => replacements,
        }
    }
}

#[derive(Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Replacement {
    old: String,
    new: String,
    all: bool,
}

const REPLACE_EXAMPLE: &str =
    "请输入「把『初稿』改为『终稿』」这样的替换指令，待替换文字和新文字各用一对引号括起来";

impl Replacement {
    fn parse(text: &str) -> Result<Self> {
        let text = text.trim();
        let text = text.strip_prefix('请').unwrap_or(text).trim_start();
        let text = text.strip_prefix("帮我").unwrap_or(text).trim_start();
        let text = text
            .strip_prefix(['把', '将'])
            .context(REPLACE_EXAMPLE)?
            .trim_start();
        let text = ["正文中的", "正文里的", "文档中的", "文档里的"]
            .iter()
            .find_map(|scope| text.strip_prefix(scope))
            .unwrap_or(text)
            .trim_start();
        let (all, text) = match text
            .strip_prefix("所有")
            .or_else(|| text.strip_prefix("全部"))
        {
            Some(text) => (true, text),
            None => (false, text),
        };
        let (old, rest) = quoted(text).context(REPLACE_EXAMPLE)?;
        let rest = rest.trim_start();
        let (all, rest) = match rest
            .strip_prefix("全部")
            .or_else(|| rest.strip_prefix('都'))
        {
            Some(rest) => (true, rest.trim_start()),
            None => (all, rest),
        };
        let rest = ["替换为", "替换成", "修改为", "改为", "改成", "换成"]
            .iter()
            .find_map(|verb| rest.strip_prefix(verb))
            .context(REPLACE_EXAMPLE)?;
        let (new, end) = quoted(rest).context(REPLACE_EXAMPLE)?;
        ensure!(
            end.trim().trim_matches(['。', '！', '!']).is_empty(),
            "{REPLACE_EXAMPLE}"
        );
        Ok(Self {
            old: old.into(),
            new: new.into(),
            all,
        })
    }
}

pub(in crate::plugins) fn quoted(text: &str) -> Option<(&str, &str)> {
    let text = text.trim_start();
    let open = text.chars().next()?;
    let close = closing_quote(open)?;
    text[open.len_utf8()..].split_once(close)
}

fn closing_quote(open: char) -> Option<char> {
    match open {
        '「' => Some('」'),
        '『' => Some('』'),
        '“' => Some('”'),
        '"' => Some('"'),
        _ => None,
    }
}

pub(in crate::plugins) fn edit_clauses(instruction: &str) -> impl Iterator<Item = &str> {
    let mut closing = None;
    instruction.split(move |ch| {
        if let Some(end) = closing {
            if ch == end {
                closing = None;
            }
            false
        } else {
            closing = closing_quote(ch);
            matches!(ch, '，' | ',' | '；' | ';')
        }
    })
}

fn valid_text(text: &str) -> bool {
    text.len() <= 2048
        && !text
            .chars()
            .any(|ch| ch.is_control() || matches!(ch, '\u{fffe}' | '\u{ffff}'))
}

pub(crate) fn properties(attachments: usize, format: DocumentFormat) -> Value {
    let mut properties = json!({
        "attachment":{"type":"integer","minimum":1,"maximum":attachments,"description":"当前任务中作为模板的附件编号。"},
        "name":{"type":"string","description":format!("生成副本时填写以 .{} 结尾的文件名。", format.extension())},
        "fields":{"type":"object","additionalProperties":{"type":"string"},"description":"按字段名提供替换文本。"}
    });
    if format == DocumentFormat::Pptx {
        properties["order"] = json!({"type":"array","items":{"type":"integer","minimum":1},"minItems":1,"maxItems":order::MAX_SLIDES,"description":"按新放映顺序列出全部保留的原页码，每页恰好一次。从 1 开始编号。"});
        properties["delete"] = json!({"type":"array","items":{"type":"integer","minimum":1},"minItems":1,"maxItems":order::MAX_SLIDES,"description":"要删除的原幻灯片页码。从 1 开始，至少留一页。"});
        properties["duplicate"] = json!({"type":"array","items":{"type":"integer","minimum":1},"minItems":1,"maxItems":order::MAX_SLIDES,"description":"要复制的保留原页码。副本放在来源页之后，重复编号可生成多个副本。"});
        properties["chart_data"] = chart_edit::schema();
        properties["inspect_slide"] = json!({"type":"integer","minimum":1,"description":"只读检查指定原页的图表位置、系列及数据点数。"});
    }
    properties
}

impl Edit {
    pub(crate) fn from_tool(args: &Value, format: DocumentFormat) -> Result<Self> {
        let mut parameters = args.as_object().cloned().context("模板操作参数无效")?;
        parameters.remove("name");
        let edit: Self = serde_json::from_value(Value::Object(parameters))
            .context("模板操作的附件编号或修改参数无效")?;
        ensure!(
            edit.replacement.is_none() && edit.excel_cell.is_none(),
            "此入口只接受模板修改参数"
        );
        edit.validate(format)?;
        Ok(edit)
    }

    pub(in crate::plugins) fn replace_word(instruction: &str) -> Result<Self> {
        ensure!(
            instruction.len() <= crate::run::MAX_PROMPT,
            "文字替换请求超过 16 KiB"
        );
        let instruction = super::word_instruction(instruction).unwrap_or(instruction);
        let mut replacements = Vec::new();
        for clause in edit_clauses(instruction) {
            ensure!(
                replacements.len() < MAX_WORD_REPLACEMENTS,
                "一次最多指定 {MAX_WORD_REPLACEMENTS} 项替换"
            );
            replacements.push(Replacement::parse(clause).map_err(|error| {
                anyhow::anyhow!("第 {} 项 Word 替换无效。{error}", replacements.len() + 1)
            })?);
        }
        let replacement = if replacements.len() == 1 {
            Replacements::Single(replacements.pop().expect("one replacement"))
        } else {
            Replacements::Batch(replacements)
        };
        let edit = Self {
            attachment: 1,
            replacement: Some(replacement),
            ..Default::default()
        };
        edit.validate(DocumentFormat::Docx)?;
        Ok(edit)
    }

    pub(super) fn fill_word(instruction: &str) -> Result<Self> {
        ensure!(
            instruction.len() <= crate::run::MAX_PROMPT,
            "模板填写请求超过 16 KiB"
        );
        let mut edit = Self {
            attachment: 1,
            ..Default::default()
        };
        let instruction = instruction.trim_end_matches(['。', '！', '!']);
        for (index, clause) in edit_clauses(instruction).enumerate() {
            ensure!(index < MAX_FIELDS, "最多可填写 {MAX_FIELDS} 个模板字段");
            let example = || format!("第 {} 项请写成「把『字段名』填为『文字』」", index + 1);
            let (key, rest) = clause
                .trim_start()
                .strip_prefix(['把', '将'])
                .and_then(quoted)
                .with_context(example)?;
            let rest = rest.trim_start();
            let (value, end) = ["填为", "填入", "填写为", "填写成"]
                .iter()
                .find_map(|verb| rest.strip_prefix(verb))
                .and_then(quoted)
                .with_context(example)?;
            ensure!(end.trim().is_empty(), "{}", example());
            ensure!(
                edit.fields.insert(key.into(), value.into()).is_none(),
                "模板字段「{key}」重复指定，请只填写一次"
            );
        }
        edit.validate(DocumentFormat::Docx)?;
        Ok(edit)
    }

    pub(super) fn edit_excel(instruction: &str) -> Result<Self> {
        Ok(Self {
            attachment: 1,
            excel_cell: Some(excel_cell::Edits::parse(instruction)?),
            ..Default::default()
        })
    }

    fn validate(&self, format: DocumentFormat) -> Result<()> {
        ensure!(
            matches!(format, DocumentFormat::Docx | DocumentFormat::Pptx),
            "此格式不支持模板填充"
        );
        ensure!(
            self.attachment > 0
                && (!self.fields.is_empty()
                    || self.order.is_some()
                    || self.delete.is_some()
                    || self.duplicate.is_some()
                    || self.replacement.is_some()
                    || !self.chart_data.is_empty()),
            "需要附件编号和至少一项模板修改"
        );
        ensure!(
            self.fields.len() <= MAX_FIELDS,
            "最多可填写 {MAX_FIELDS} 个模板字段"
        );
        for pages in self.order.iter().chain(&self.delete).chain(&self.duplicate) {
            ensure!(
                format == DocumentFormat::Pptx,
                "只有演示模板可重排、删除或复制幻灯片"
            );
            ensure!(
                (1..=order::MAX_SLIDES).contains(&pages.len()),
                "幻灯片页码数量无效"
            );
        }
        if !self.chart_data.is_empty() {
            ensure!(
                format == DocumentFormat::Pptx,
                "只有演示模板支持图表数据更新"
            );
            chart_edit::validate(&self.chart_data)?;
        }
        ensure!(
            self.fields.values().map(String::len).sum::<usize>() <= MAX_VALUES,
            "模板字段总长度超过 16 KiB"
        );
        for (name, value) in &self.fields {
            ensure!(valid_key(name), "模板字段名无效：{name}");
            ensure!(
                valid_text(value),
                "模板字段「{name}」须为不超过 2 KiB 的单行文字"
            );
        }
        if let Some(replacements) = &self.replacement {
            ensure!(
                format == DocumentFormat::Docx && self.fields.is_empty(),
                "该入口只替换 Word 正文文字"
            );
            let replacements = replacements.as_slice();
            ensure!(
                (1..=MAX_WORD_REPLACEMENTS).contains(&replacements.len()),
                "一次可指定 1–{MAX_WORD_REPLACEMENTS} 项替换"
            );
            let mut originals = BTreeSet::new();
            for (index, replacement) in replacements.iter().enumerate() {
                ensure!(
                    !replacement.old.trim().is_empty()
                        && replacement.old != replacement.new
                        && valid_text(&replacement.old)
                        && valid_text(&replacement.new),
                    "第 {} 项需提供不同的新旧文字。原文字不能为空，每段文字须为不超过 2 KiB 的单行文字",
                    index + 1
                );
                ensure!(
                    originals.insert(replacement.old.as_str()),
                    "原文字「{}」出现多次，请只指定一次",
                    replacement.old
                );
            }
        }
        Ok(())
    }

    pub(crate) fn saved_presentation(source: &str) -> Result<Option<Self>> {
        if !source.trim_start().starts_with('{') {
            return Ok(None);
        }
        // Older template edits used an object in content. Generated decks contain slides instead.
        let content: Value = serde_json::from_str(source)?;
        if content.get("slides").is_some() {
            return Ok(None);
        }
        let edit: Self = serde_json::from_str(source)?;
        edit.validate(DocumentFormat::Pptx)?;
        Ok(Some(edit))
    }

    pub(crate) fn index(&self) -> Result<usize> {
        self.attachment.checked_sub(1).context("模板附件编号无效")
    }

    pub(crate) fn preview(&self) -> String {
        if let Some(edit) = &self.excel_cell {
            return edit.preview();
        }
        if let Some(replacements) = &self.replacement {
            return match replacements.as_slice() {
                [replacement] => {
                    format!("原文字：{}\n新文字：{}", replacement.old, replacement.new)
                }
                batch => batch
                    .iter()
                    .map(|replacement| {
                        format!("「{}」换为「{}」", replacement.old, replacement.new)
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
            };
        }
        let mut text = format!("模板附件 {}\n\n", self.attachment);
        for (key, value) in &self.fields {
            let _ = writeln!(text, "{key}\t{value}");
        }
        for (label, pages) in [
            ("删除的原页码", &self.delete),
            ("幻灯片顺序", &self.order),
            ("复制的原页码", &self.duplicate),
        ] {
            if let Some(pages) = pages {
                let _ = writeln!(
                    text,
                    "{label}：{}",
                    pages
                        .iter()
                        .map(usize::to_string)
                        .collect::<Vec<_>>()
                        .join("、")
                );
            }
        }
        for edit in &self.chart_data {
            let _ = writeln!(text, "更新原第 {} 页的第 {} 张图表", edit.slide, edit.chart);
        }
        text
    }

    pub(crate) fn build(&self, source: &Document, format: DocumentFormat) -> Result<Document> {
        self.build_with_count(source, format)
            .map(|(document, _)| document)
    }

    pub(in crate::plugins) fn build_with_count(
        &self,
        source: &Document,
        format: DocumentFormat,
    ) -> Result<(Document, usize)> {
        ensure!(source.format == format, "模板原件与工作流格式不符");
        if let Some(edit) = &self.excel_cell {
            ensure!(
                format == DocumentFormat::Xlsx
                    && self.attachment == 1
                    && self.fields.is_empty()
                    && self.order.is_none()
                    && self.delete.is_none()
                    && self.duplicate.is_none()
                    && self.chart_data.is_empty()
                    && self.replacement.is_none(),
                "Excel 修改记录无效"
            );
            return edit.build(source);
        }
        self.validate(format)?;
        let mut archive = ZipArchive::new(Cursor::new(source.bytes.as_ref()))?;
        let word_parts = if self.replacement.is_some() {
            BTreeSet::new()
        } else {
            word_story_parts(&mut archive, format)?
        };
        let mut structure =
            if self.delete.is_some() || self.duplicate.is_some() || !self.chart_data.is_empty() {
                Some(structure::plan(
                    &mut archive,
                    self.delete.as_deref().unwrap_or_default(),
                    self.order.as_deref(),
                    self.duplicate.as_deref().unwrap_or_default(),
                    &self.chart_data,
                )?)
            } else {
                None
            };
        let mut counts = BTreeMap::new();
        let mut total = archive.decompressed_size().context("模板解压长度无效")?;
        for name in structure.iter().flat_map(|plan| &plan.omitted) {
            total -= u128::from(archive.by_name(name)?.size());
        }
        let mut output = ZipWriter::new(Cursor::new(Vec::new()));
        let mut word_edits = Vec::new();
        for index in 0..archive.len() {
            let mut part = archive.by_index(index)?;
            if structure
                .as_ref()
                .is_some_and(|plan| plan.omitted.contains(part.name()))
            {
                continue;
            }
            let replacement = structure
                .as_mut()
                .and_then(|plan| plan.changed.remove(part.name()));
            let slides = self
                .order
                .as_deref()
                .filter(|_| structure.is_none() && part.name() == PRESENTATION);
            let editable = if self.replacement.is_some() {
                part.name() == "word/document.xml"
            } else {
                !self.fields.is_empty() && editable_part(part.name(), format, &word_parts)
            };
            if replacement.is_some() || slides.is_some() || editable {
                let original_len = part.size() as u128;
                let updated = if let Some(mut bytes) = replacement {
                    if editable
                        && let Some(edited) = edit_part(&bytes, format, Some(self), &mut counts)?
                    {
                        bytes = edited;
                    }
                    Some(bytes)
                } else {
                    let xml = read_part(&mut part)?;
                    match slides {
                        Some(slides) => order::Index::read(&xml)?.reorder(&xml, slides)?,
                        None => edit_part(&xml, format, Some(self), &mut counts)?,
                    }
                };
                if let Some(updated) = updated {
                    total = total
                        .checked_sub(original_len)
                        .context("模板解压长度无效")?
                        + updated.len() as u128;
                    ensure!(total <= MAX_PACKAGE_XML, "修改后的文档超出解压预算");
                    let options = SimpleFileOptions::default()
                        .compression_method(zip::CompressionMethod::Deflated)
                        .last_modified_time(part.last_modified().unwrap_or_default());
                    output.start_file(part.name(), options)?;
                    output.write_all(&updated)?;
                    if format == DocumentFormat::Docx {
                        word_edits.push((
                            part.name().to_owned(),
                            updated.len() as u64,
                            Sha256::digest(&updated),
                        ));
                    }
                    continue;
                }
            }
            drop(part);
            output.raw_copy_file(archive.by_index_raw(index)?)?;
        }
        if let Some(plan) = structure {
            for (path, mut bytes) in plan.changed {
                if !self.fields.is_empty()
                    && editable_part(&path, format, &word_parts)
                    && let Some(edited) = edit_part(&bytes, format, Some(self), &mut counts)?
                {
                    bytes = edited;
                }
                total += bytes.len() as u128;
                ensure!(total <= MAX_PACKAGE_XML, "修改后的文档超出解压预算");
                output.start_file(
                    path,
                    SimpleFileOptions::default()
                        .compression_method(zip::CompressionMethod::Deflated),
                )?;
                output.write_all(&bytes)?;
            }
        }
        let mut changed = 0;
        for name in self.fields.keys() {
            changed += counts
                .get(name)
                .with_context(|| format!("模板中找不到字段「{name}」"))?;
        }
        if let Some(replacements) = &self.replacement {
            for replacement in replacements.as_slice() {
                let count = counts.get(&replacement.old).copied().unwrap_or_default();
                ensure!(
                    count > 0,
                    "Word 正文中找不到指定的原文字「{}」",
                    replacement.old
                );
                changed += count;
            }
        }
        let document = Document::new(format, output.finish()?.into_inner())?;
        if !word_edits.is_empty() {
            let mut reopened = ZipArchive::new(Cursor::new(document.bytes.as_ref()))?;
            for (name, length, expected) in word_edits {
                let mut hash = Sha256::new();
                let actual = io::copy(&mut reopened.by_name(&name)?.take(length + 1), &mut hash)?;
                ensure!(
                    actual == length && hash.finalize() == expected,
                    "Word 副本部件「{name}」与本次修改不一致"
                );
            }
        }
        Ok((document, changed))
    }
}

pub(crate) fn inspect(source: &Document, attachment: usize, slide: Option<usize>) -> Result<Value> {
    let mut archive = ZipArchive::new(Cursor::new(source.bytes.as_ref()))?;
    if let Some(slide) = slide {
        ensure!(
            source.format == DocumentFormat::Pptx,
            "只有演示模板支持图表检查"
        );
        let index = order::Index::read(&read_part(&mut archive.by_name(PRESENTATION)?)?)?;
        let mut result = structure::describe_slide(&mut archive, index.relationship(slide)?)?;
        result["attachment"] = attachment.into();
        result["slide"] = slide.into();
        result["slide_count"] = index.count().into();
        return Ok(result);
    }
    let word_parts = word_story_parts(&mut archive, source.format)?;
    let mut counts = BTreeMap::new();
    for index in 0..archive.len() {
        let mut part = archive.by_index(index)?;
        if editable_part(part.name(), source.format, &word_parts) {
            edit_part(&read_part(&mut part)?, source.format, None, &mut counts)?;
        }
    }
    let mut result = json!({"attachment":attachment,"fields":counts});
    if source.format == DocumentFormat::Pptx {
        result["slide_count"] =
            order::Index::read(&read_part(&mut archive.by_name(PRESENTATION)?)?)?
                .count()
                .into();
    }
    Ok(result)
}

fn word_story_parts(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    format: DocumentFormat,
) -> Result<BTreeSet<String>> {
    let mut parts = BTreeSet::new();
    if format != DocumentFormat::Docx {
        return Ok(parts);
    }
    let mut types = match archive.by_name("[Content_Types].xml") {
        Ok(part) => part,
        Err(zip::result::ZipError::FileNotFound) => return Ok(parts),
        Err(error) => return Err(error.into()),
    };
    let xml = read_part(&mut types)?;
    let mut reader = NsReader::from_reader(xml.as_slice());
    loop {
        let (ns, event) = reader.read_resolved_event()?;
        match event {
            Event::Start(tag) | Event::Empty(tag)
                if tag.local_name().as_ref() == b"Override"
                    && matches!(ns, ResolveResult::Bound(ns) if ns.0 == b"http://schemas.openxmlformats.org/package/2006/content-types") =>
            {
                let Some(mime) = tag.try_get_attribute("ContentType")? else {
                    continue;
                };
                let mime = mime.decode_and_unescape_value(reader.decoder())?;
                if let Some(kind) = mime
                    .strip_prefix("application/vnd.openxmlformats-officedocument.wordprocessingml.")
                    .and_then(|kind| kind.strip_suffix("+xml"))
                    && matches!(kind, "header" | "footer" | "footnotes" | "endnotes")
                    && let Some(name) = tag.try_get_attribute("PartName")?
                    && let Some(name) = name
                        .decode_and_unescape_value(reader.decoder())?
                        .strip_prefix('/')
                {
                    parts.insert(name.to_owned());
                }
            }
            Event::DocType(_) => anyhow::bail!("模板含不支持的 XML 文档类型"),
            Event::Eof => return Ok(parts),
            _ => {}
        }
    }
}

fn editable_part(name: &str, format: DocumentFormat, word_parts: &BTreeSet<String>) -> bool {
    match format {
        DocumentFormat::Docx => {
            word_parts.contains(name)
                || name.strip_prefix("word/").is_some_and(|file| {
                    matches!(file, "document.xml" | "footnotes.xml" | "endnotes.xml")
                        || ((file.starts_with("header") || file.starts_with("footer"))
                            && file.ends_with(".xml")
                            && !file.contains('/'))
                })
        }
        DocumentFormat::Pptx => ["ppt/slides/", "ppt/notesSlides/"].iter().any(|prefix| {
            name.strip_prefix(prefix)
                .is_some_and(|file| file.ends_with(".xml") && !file.contains('/'))
        }),
        _ => false,
    }
}

pub(in crate::plugins) fn read_part(part: &mut impl Read) -> Result<Vec<u8>> {
    let mut xml = Vec::new();
    part.take((MAX_PART + 1) as u64).read_to_end(&mut xml)?;
    ensure!(xml.len() <= MAX_PART, "模板中单个 XML 部件超过处理预算");
    Ok(xml)
}

struct TextRun<'a> {
    span: Range<usize>,
    text: String,
    start_tag: Option<(usize, BytesStart<'a>)>,
}

fn edit_part(
    xml: &[u8],
    format: DocumentFormat,
    edit: Option<&Edit>,
    counts: &mut BTreeMap<String, usize>,
) -> Result<Option<Vec<u8>>> {
    let mut reader = NsReader::from_reader(xml);
    let word = format == DocumentFormat::Docx;
    let (standard, strict) = if word {
        (WORDPROCESSING, STRICT_WORDPROCESSING)
    } else {
        (DRAWING, STRICT_DRAWING)
    };
    let mut paragraphs = 0usize;
    let mut deleted = 0usize;
    let mut run: Option<TextRun> = None;
    let mut runs = Vec::new();
    let mut patches = Vec::new();
    let mut size = xml.len();
    loop {
        let before = reader.buffer_position() as usize;
        let (namespace, event) = reader.read_resolved_event()?;
        let text_namespace =
            matches!(namespace, ResolveResult::Bound(ns) if ns.0 == standard || ns.0 == strict);
        match event {
            Event::Start(tag) if text_namespace && tag.local_name().as_ref() == b"p" => {
                edit_paragraph(&runs, edit, counts, &mut patches, &mut size)?;
                runs.clear();
                paragraphs += 1;
            }
            Event::End(tag) if text_namespace && tag.local_name().as_ref() == b"p" => {
                edit_paragraph(&runs, edit, counts, &mut patches, &mut size)?;
                runs.clear();
                paragraphs = paragraphs.checked_sub(1).context("模板段落结构无效")?;
            }
            Event::Start(tag)
                if text_namespace
                    && word
                    && matches!(tag.local_name().as_ref(), b"del" | b"moveFrom") =>
            {
                edit_paragraph(&runs, edit, counts, &mut patches, &mut size)?;
                runs.clear();
                deleted += 1;
            }
            Event::End(tag)
                if text_namespace
                    && word
                    && matches!(tag.local_name().as_ref(), b"del" | b"moveFrom") =>
            {
                deleted = deleted.checked_sub(1).context("模板修订结构无效")?;
            }
            Event::Start(tag)
                if text_namespace
                    && paragraphs > 0
                    && deleted == 0
                    && tag.local_name().as_ref() == b"t" =>
            {
                let start = reader.buffer_position() as usize;
                let start_tag = if word
                    && !tag
                        .try_get_attribute("xml:space")?
                        .is_some_and(|attribute| attribute.value.as_ref() == b"preserve")
                {
                    Some((before, tag))
                } else {
                    None
                };
                run = Some(TextRun {
                    span: start..start,
                    text: String::new(),
                    start_tag,
                });
            }
            Event::End(tag) if text_namespace && tag.local_name().as_ref() == b"t" => {
                if let Some(mut item) = run.take() {
                    item.span.end = before;
                    runs.push(item);
                }
            }
            Event::Start(tag) | Event::Empty(tag)
                if text_namespace
                    && paragraphs > 0
                    && text_boundary(tag.local_name().as_ref(), word) =>
            {
                edit_paragraph(&runs, edit, counts, &mut patches, &mut size)?;
                runs.clear();
            }
            Event::End(tag)
                if text_namespace
                    && word
                    && paragraphs > 0
                    && text_boundary(tag.local_name().as_ref(), true) =>
            {
                edit_paragraph(&runs, edit, counts, &mut patches, &mut size)?;
                runs.clear();
            }
            Event::Text(text) => {
                if let Some(run) = &mut run {
                    run.text.push_str(&text.xml10_content()?);
                }
            }
            Event::CData(text) => {
                if let Some(run) = &mut run {
                    run.text.push_str(&text.xml10_content()?);
                }
            }
            Event::GeneralRef(entity) => {
                if let Some(run) = &mut run {
                    if let Some(value) = entity.resolve_char_ref()? {
                        run.text.push(value);
                    } else {
                        run.text.push_str(
                            resolve_predefined_entity(&entity.decode()?)
                                .context("模板正文含未知 XML 实体")?,
                        );
                    }
                }
            }
            Event::DocType(_) => anyhow::bail!("模板含不支持的 XML 文档类型"),
            Event::Eof => break,
            _ => {}
        }
    }
    ensure!(
        paragraphs == 0 && deleted == 0 && run.is_none(),
        "模板正文结构不完整"
    );
    if patches.is_empty() {
        return Ok(None);
    }
    let mut output = Vec::with_capacity(size);
    let mut cursor = 0;
    for (span, text) in patches {
        output.extend_from_slice(&xml[cursor..span.start]);
        output.extend_from_slice(&text);
        cursor = span.end;
    }
    output.extend_from_slice(&xml[cursor..]);
    Ok(Some(output))
}

fn text_boundary(tag: &[u8], word: bool) -> bool {
    tag == b"br"
        || (word
            && matches!(
                tag,
                b"tab"
                    | b"cr"
                    | b"fldChar"
                    | b"instrText"
                    | b"drawing"
                    | b"pict"
                    | b"object"
                    | b"sym"
                    | b"noBreakHyphen"
                    | b"softHyphen"
                    | b"hyperlink"
                    | b"fldSimple"
                    | b"footnoteReference"
                    | b"endnoteReference"
                    | b"ins"
                    | b"moveTo"
            ))
}

fn valid_key(key: &str) -> bool {
    (1..=MAX_KEY_BYTES).contains(&key.len())
        && key
            .chars()
            .all(|ch| ch.is_alphanumeric() || "_.-".contains(ch))
}

fn edit_paragraph(
    runs: &[TextRun<'_>],
    edit: Option<&Edit>,
    counts: &mut BTreeMap<String, usize>,
    patches: &mut Vec<(Range<usize>, Vec<u8>)>,
    size: &mut usize,
) -> Result<()> {
    let whole: String = runs.iter().map(|run| run.text.as_str()).collect();
    let mut changes = Vec::<(Range<usize>, &str)>::new();
    if let Some(replacements) = edit.and_then(|edit| edit.replacement.as_ref()) {
        let mut matched_bytes = 0;
        for replacement in replacements.as_slice() {
            let mut matches = whole.match_indices(&replacement.old).peekable();
            if matches.peek().is_none() {
                continue;
            }
            let count = counts.entry(replacement.old.clone()).or_default();
            for (start, matched) in matches {
                ensure!(
                    replacement.all || *count == 0,
                    "匹配到多处原文字「{}」，请明确写出「把所有」以全部替换",
                    replacement.old
                );
                *count += 1;
                matched_bytes += matched.len();
                ensure!(
                    matched_bytes <= whole.len(),
                    "多项替换的原文位置重叠，请调整替换指令"
                );
                changes.push((start..start + matched.len(), &replacement.new));
            }
        }
        if replacements.as_slice().len() > 1 {
            changes.sort_unstable_by_key(|(span, _)| span.start);
            for pair in changes.windows(2) {
                let (left, right) = (&pair[0].0, &pair[1].0);
                ensure!(
                    left.end <= right.start,
                    "原文字「{}」与「{}」的位置重叠，请调整替换指令",
                    &whole[left.clone()],
                    &whole[right.clone()]
                );
            }
        }
    } else {
        let mut cursor = 0;
        while let Some(open) = whole[cursor..].find("{{") {
            let start = cursor + open;
            let tail = &whole[start + 2..];
            let prefix = &tail.as_bytes()[..tail.len().min(MAX_KEY_BYTES + 2)];
            if let Some(close) = prefix.windows(2).position(|pair| pair == b"}}")
                && let Some(key) = tail.get(..close).filter(|key| valid_key(key))
            {
                let end = start + 4 + close;
                *counts.entry(key.to_owned()).or_default() += 1;
                ensure!(counts.len() <= MAX_FIELDS, "模板含超过 {MAX_FIELDS} 个字段");
                if let Some(value) = edit.and_then(|edit| edit.fields.get(key)) {
                    changes.push((start..end, value));
                }
                cursor = end;
            } else {
                cursor = start + 2;
            }
        }
    }
    if changes.is_empty() {
        return Ok(());
    }
    let paragraph_size = changes
        .iter()
        .fold(whole.len() as u64, |size, (span, value)| {
            size - span.len() as u64 + value.len() as u64
        });
    ensure!(
        paragraph_size <= MAX_PART as u64,
        "修改后的段落超过处理预算"
    );
    let mut offset = 0;
    for run in runs {
        let end = offset + run.text.len();
        let first = changes.partition_point(|(span, _)| span.end <= offset);
        let end_change = changes.partition_point(|(span, _)| span.start < end);
        if run.text.is_empty() || first >= end_change {
            offset = end;
            continue;
        }
        let mut text = String::new();
        let mut at = offset;
        for (span, value) in &changes[first..end_change] {
            if span.start >= offset {
                text.push_str(&whole[at..span.start]);
                text.push_str(value);
            }
            at = span.end.min(end);
        }
        text.push_str(&whole[at..end]);
        if text != run.text {
            let mut span = run.span.clone();
            let mut replacement = Writer::new(Vec::new());
            if let Some((start, tag)) = &run.start_tag
                && (text.starts_with(char::is_whitespace) || text.ends_with(char::is_whitespace))
            {
                let mut patched = tag.clone();
                patched.clear_attributes();
                for attribute in tag.attributes() {
                    let attribute = attribute?;
                    if attribute.key.as_ref() != b"xml:space" {
                        patched.push_attribute(attribute);
                    }
                }
                patched.push_attribute(("xml:space", "preserve"));
                replacement.write_event(Event::Start(patched))?;
                span.start = *start;
            }
            let mut replacement = replacement.into_inner();
            replacement.extend_from_slice(escape(&text).as_bytes());
            *size = *size - span.len() + replacement.len();
            ensure!(*size <= MAX_PART, "填充后的 XML 部件超过处理预算");
            patches.push((span, replacement));
        }
        offset = end;
    }
    Ok(())
}
