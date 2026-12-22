use super::{
    chart::NAMESPACE,
    order::{relationship_id, replace_spans},
    structure::{read_links, relationship_part},
};
use crate::{
    plugins::{
        office::template::{MAX_PACKAGE_XML, read_part},
        workbook,
    },
    run::{Document, DocumentFormat},
};
use anyhow::{Context, Result, bail, ensure};
use quick_xml::{
    NsReader, Writer,
    escape::{escape, unescape},
    events::{BytesStart, Event},
    name::ResolveResult,
};
use serde::{Deserialize, Serialize};
use serde_json::{Number, Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Cursor, Write as _},
    ops::Range,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const STRICT_CHART: &[u8] = b"http://purl.oclc.org/ooxml/drawingml/chart";
const EXTENDED_CHART: &[u8] = b"http://schemas.microsoft.com/office/drawing/2014/chartex";
pub(in crate::plugins) const SHEET: &[u8] =
    b"http://schemas.openxmlformats.org/spreadsheetml/2006/main";
pub(in crate::plugins) const STRICT_SHEET: &[u8] = b"http://purl.oclc.org/ooxml/spreadsheetml/main";
const MAX_EDITS: usize = 16;
const MAX_POINTS: usize = 1024;
const MAX_SERIES: usize = 32;

#[derive(Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(in crate::plugins) struct Edit {
    pub(in crate::plugins) slide: usize,
    #[serde(default = "first_chart", skip_serializing_if = "is_first")]
    pub(in crate::plugins) chart: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    categories: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    series: Vec<SeriesEdit>,
}

#[derive(Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct SeriesEdit {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    values: Option<Vec<Number>>,
}

fn first_chart() -> usize {
    1
}
fn is_first(chart: &usize) -> bool {
    *chart == 1
}

pub(in crate::plugins) fn schema() -> Value {
    json!({"type":"array","minItems":1,"maxItems":MAX_EDITS,"items":{
        "type":"object","additionalProperties":false,"required":["slide"],"properties":{
            "slide":{"type":"integer","minimum":1,"description":"要修改的保留原页码。复制页沿用更新后的数据。"},
            "chart":{"type":"integer","minimum":1,"description":"页内图表位置，默认 1。"},
            "categories":{"type":"array","minItems":1,"maxItems":MAX_POINTS,"items":{"type":"string"},"description":"更新已有文字分类，数量须与原图一致。"},
            "series":{"type":"array","minItems":1,"maxItems":MAX_SERIES,"description":"按原图顺序提供每一个系列，用空对象保留该系列。","items":{
                "type":"object","additionalProperties":false,"properties":{
                    "name":{"type":"string"},
                    "values":{"type":"array","minItems":1,"maxItems":MAX_POINTS,"items":{"type":"number"},"description":"新数值，数量须与原系列一致。"}
                }
            }}
        }
    }})
}

pub(in crate::plugins) fn validate(edits: &[Edit]) -> Result<()> {
    ensure!(edits.len() <= MAX_EDITS, "一次最多更新 {MAX_EDITS} 张图表");
    let mut targets = BTreeSet::new();
    for edit in edits {
        ensure!(
            edit.slide > 0 && edit.chart > 0 && targets.insert((edit.slide, edit.chart)),
            "图表页码和位置须从 1 开始，同一图表只可更新一次"
        );
        ensure!(
            edit.categories.is_some()
                || edit
                    .series
                    .iter()
                    .any(|series| series.name.is_some() || series.values.is_some()),
            "图表更新须提供分类、系列名或数值"
        );
        ensure!(
            edit.series.len() <= MAX_SERIES,
            "图表更新的系列数量超出处理预算"
        );
        if let Some(categories) = &edit.categories {
            ensure!(
                (1..=MAX_POINTS).contains(&categories.len()),
                "图表分类数量超出处理预算"
            );
            for label in categories {
                workbook::validate_text(label)?;
            }
        }
        for series in &edit.series {
            if let Some(name) = &series.name {
                workbook::validate_text(name)?;
            }
            if let Some(values) = &series.values {
                ensure!(
                    (1..=MAX_POINTS).contains(&values.len())
                        && values.iter().all(workbook::valid_number),
                    "图表数据点数量或数值精度超出 Excel 支持范围"
                );
            }
        }
    }
    Ok(())
}

fn namespaced(ns: &ResolveResult<'_>, a: &[u8], b: &[u8]) -> bool {
    matches!(ns, ResolveResult::Bound(uri) if uri.0 == a || uri.0 == b)
}

pub(super) fn chart_ids(xml: &[u8]) -> Result<Vec<Option<String>>> {
    let mut reader = NsReader::from_reader(xml);
    let mut charts = Vec::new();
    loop {
        let (ns, event) = reader.read_resolved_event()?;
        match event {
            Event::Start(tag) | Event::Empty(tag) if tag.local_name().as_ref() == b"chart" => {
                if namespaced(&ns, NAMESPACE.as_bytes(), STRICT_CHART) {
                    charts.push(Some(
                        relationship_id(&reader, &tag)?.context("幻灯片图表缺少关系编号")?,
                    ));
                } else if namespaced(&ns, EXTENDED_CHART, EXTENDED_CHART) {
                    charts.push(None);
                }
            }
            Event::DocType(_) => bail!("幻灯片含不支持的 XML 文档类型"),
            Event::Eof => return Ok(charts),
            _ => {}
        }
    }
}

#[derive(Default)]
struct Cache {
    literal: bool,
    address: Option<String>,
    count: Option<usize>,
    points: BTreeMap<usize, Range<usize>>,
}

#[derive(Default)]
struct Series {
    circular: bool,
    name: Cache,
    categories: Cache,
    values: Cache,
}

#[derive(Default)]
struct Chart {
    workbook: Option<String>,
    series: Vec<Series>,
}

impl Chart {
    fn read(xml: &[u8]) -> Result<Self> {
        let mut reader = NsReader::from_reader(xml);
        let mut chart = Self::default();
        let mut path = Vec::new();
        let mut point = None;
        const TAGS: &[&str] = &[
            "chartSpace",
            "plotArea",
            "ser",
            "tx",
            "cat",
            "val",
            "strRef",
            "numRef",
            "strCache",
            "numCache",
            "strLit",
            "numLit",
            "pt",
            "ptCount",
            "v",
            "f",
            "externalData",
            "pieChart",
            "pie3DChart",
            "doughnutChart",
            "ofPieChart",
        ];
        loop {
            let (ns, event) = reader.read_resolved_event()?;
            let empty = matches!(&event, Event::Empty(_));
            match event {
                Event::Start(tag) | Event::Empty(tag) => {
                    let local = tag.local_name();
                    let name = if namespaced(&ns, NAMESPACE.as_bytes(), STRICT_CHART) {
                        TAGS.iter()
                            .copied()
                            .find(|name| local.as_ref() == name.as_bytes())
                            .unwrap_or("")
                    } else {
                        ""
                    };
                    if name == "externalData" && path.as_slice() == ["chartSpace"] {
                        ensure!(chart.workbook.is_none(), "图表声明了多个数据工作簿");
                        chart.workbook = Some(
                            relationship_id(&reader, &tag)?.context("图表缺少工作簿关系编号")?,
                        );
                    }
                    if name == "ser"
                        && let [.., "plotArea", kind] = path.as_slice()
                    {
                        chart.series.push(Series {
                            circular: matches!(
                                *kind,
                                "pieChart" | "pie3DChart" | "doughnutChart" | "ofPieChart"
                            ),
                            ..Series::default()
                        });
                    } else if let Some(at) = path.iter().rposition(|tag| *tag == "ser")
                        && let Some(series) = chart.series.last_mut()
                    {
                        let depth = &path[at + 1..];
                        let cache = match depth {
                            ["tx", "strRef", ..] => Some(&mut series.name),
                            ["cat", "strRef" | "strLit", ..] => Some(&mut series.categories),
                            ["val", "numRef" | "numLit", ..] => Some(&mut series.values),
                            _ => None,
                        };
                        if let Some(cache) = cache {
                            cache.literal |= matches!(depth, [_, "strLit" | "numLit", ..]);
                            match (depth, name) {
                                ([_, "strRef" | "numRef"], "f") if !empty => {
                                    ensure!(cache.address.is_none(), "图表数据含多个单元格地址");
                                    let text = reader.read_text(tag.name())?;
                                    cache.address = Some(unescape(&text)?.into_owned());
                                    continue;
                                }
                                (
                                    [_, "strLit" | "numLit"] | [_, _, "strCache" | "numCache"],
                                    "ptCount",
                                ) => {
                                    ensure!(cache.count.is_none(), "图表数据点数量重复");
                                    cache.count = Some(integer(&tag, b"val")?);
                                }
                                (
                                    [_, "strLit" | "numLit"] | [_, _, "strCache" | "numCache"],
                                    "pt",
                                ) => {
                                    point = Some(integer(&tag, b"idx")?);
                                }
                                (
                                    [_, "strLit" | "numLit", "pt"]
                                    | [_, _, "strCache" | "numCache", "pt"],
                                    "v",
                                ) if !empty => {
                                    let index = point.context("图表数据点缺少索引")?;
                                    let span = reader.read_to_end(tag.name())?;
                                    ensure!(
                                        cache
                                            .points
                                            .insert(index, span.start as usize..span.end as usize)
                                            .is_none(),
                                        "图表数据点索引重复"
                                    );
                                    continue;
                                }
                                _ => {}
                            }
                        }
                    }
                    if !empty {
                        path.push(name);
                    }
                }
                Event::End(_) => {
                    path.pop();
                }
                Event::DocType(_) => bail!("图表含不支持的 XML 文档类型"),
                Event::Eof => {
                    ensure!(path.is_empty(), "图表 XML 未闭合");
                    return Ok(chart);
                }
                _ => {}
            }
        }
    }
}

pub(super) fn describe(xml: &[u8], chart: usize) -> Result<Value> {
    let parsed = Chart::read(xml)?;
    let series: Vec<_> = parsed.series.iter().take(8).map(|series| {
        let name = series.name.points.get(&0)
            .and_then(|span| std::str::from_utf8(&xml[span.clone()]).ok())
            .and_then(|text| unescape(text).ok())
            .map(|text| text.chars().take(40).collect::<String>());
        json!({"name":name, "value_count": series.values.count, "text_category_count": series.categories.count})
    }).collect();
    Ok(json!({"chart":chart,"series_count":parsed.series.len(),"series":series}))
}

fn integer(tag: &BytesStart<'_>, name: &[u8]) -> Result<usize> {
    let value = tag
        .try_get_attribute(name)?
        .context("图表数据缓存缺少编号")?;
    Ok(std::str::from_utf8(&value.value)?.parse()?)
}

#[derive(Clone, PartialEq)]
pub(super) enum Datum {
    Text(String),
    Number(Number),
}

type Cell = (usize, usize);
type Cells = BTreeMap<Cell, Datum>;
type Sheets = BTreeMap<String, Cells>;

pub(in crate::plugins) fn coordinate(address: &str) -> Result<Cell> {
    let address = address.strip_prefix('$').unwrap_or(address);
    let split = address
        .find(|ch: char| !ch.is_ascii_alphabetic())
        .context("图表数据须引用 A1 单元格")?;
    let (letters, row) = address.split_at(split);
    let row = row.strip_prefix('$').unwrap_or(row).parse::<usize>()?;
    ensure!((1..=3).contains(&letters.len()), "图表数据须引用 A1 单元格");
    let mut column = 0;
    for ch in letters.bytes().map(|ch| ch.to_ascii_uppercase()) {
        ensure!(ch.is_ascii_uppercase(), "图表数据须引用 A1 单元格");
        column = column * 26 + usize::from(ch - b'A' + 1);
    }
    ensure!(
        column <= 16_384 && (1..=1_048_576).contains(&row),
        "图表单元格超出 Excel 范围"
    );
    Ok((column, row))
}

fn cell_range(address: &str) -> Result<(String, Cell, Cell)> {
    let (sheet, cells) = address
        .trim()
        .rsplit_once('!')
        .context("图表数据须引用工作表上的单元格")?;
    let sheet = sheet
        .strip_prefix('\'')
        .and_then(|sheet| sheet.strip_suffix('\''))
        .map_or_else(|| sheet.to_owned(), |sheet| sheet.replace("''", "'"));
    ensure!(
        !sheet.is_empty() && !sheet.contains(['[', ']', ':']),
        "图表数据须来自内嵌工作表"
    );
    let (first, last) = cells.split_once(':').unwrap_or((cells, cells));
    let (col, row) = coordinate(first)?;
    let (last_col, last_row) = coordinate(last)?;
    ensure!(
        col <= last_col && row <= last_row && (col == last_col || row == last_row),
        "图表数据须引用连续的单行或单列"
    );
    Ok((sheet.to_lowercase(), (col, row), (last_col, last_row)))
}

impl Cache {
    fn patch(
        &self,
        values: impl IntoIterator<Item = Datum>,
        sheets: &mut Sheets,
        patches: &mut Vec<(Range<usize>, Vec<u8>)>,
    ) -> Result<()> {
        let values: Vec<_> = values.into_iter().collect();
        ensure!(
            self.literal || self.address.is_some(),
            "图表数据缺少可编辑的单元格地址"
        );
        ensure!(
            self.count == Some(values.len()) && self.points.keys().copied().eq(0..values.len()),
            "更新须对应图表原有的数据点数量及位置"
        );
        if let Some(address) = &self.address {
            let (sheet, (col, row), (last_col, last_row)) = cell_range(address)?;
            let cells =
                (row..=last_row).flat_map(move |row| (col..=last_col).map(move |col| (col, row)));
            ensure!(
                last_row - row + last_col - col + 1 == values.len(),
                "图表数据缓存和工作表范围长度不符"
            );
            let sheet = sheets.entry(sheet).or_default();
            for (cell, value) in cells.into_iter().zip(&values) {
                ensure!(
                    sheet.get(&cell).is_none_or(|previous| previous == value),
                    "同一图表工作簿单元格收到冲突的值"
                );
                sheet.insert(cell, value.clone());
            }
        }
        self.patch_points(values.iter().enumerate(), patches);
        Ok(())
    }

    fn patch_points<'a>(
        &self,
        values: impl IntoIterator<Item = (usize, &'a Datum)>,
        patches: &mut Vec<(Range<usize>, Vec<u8>)>,
    ) {
        patches.extend(values.into_iter().map(|(index, value)| {
            let text = match value {
                Datum::Text(text) => escape(text).into_owned(),
                Datum::Number(value) => value.to_string(),
            };
            (self.points[&index].clone(), text.into_bytes())
        }));
    }
}

pub(super) struct ChartPatch {
    pub xml: Vec<u8>,
    pub workbook: Option<(String, Sheets)>,
}

pub(super) fn patch_chart(xml: &[u8], update: &Edit) -> Result<ChartPatch> {
    let chart = Chart::read(xml)?;
    ensure!(!chart.series.is_empty(), "图表没有可编辑的分类系列");
    ensure!(
        update.series.is_empty() || update.series.len() == chart.series.len(),
        "须按顺序提供原图的全部系列"
    );
    let mut sheets = Sheets::new();
    let mut patches = Vec::new();
    let mut unchanged = Vec::new();
    for (index, series) in chart.series.iter().enumerate() {
        let request = update.series.get(index);
        if let Some(name) = request.and_then(|series| series.name.as_ref()) {
            series
                .name
                .patch([Datum::Text(name.clone())], &mut sheets, &mut patches)?;
        } else {
            unchanged.push((&series.name, false, series.circular));
        }
        if let Some(categories) = &update.categories {
            series.categories.patch(
                categories.iter().cloned().map(Datum::Text),
                &mut sheets,
                &mut patches,
            )?;
        }
        if let Some(values) = request.and_then(|series| series.values.as_ref()) {
            if series.circular {
                ensure!(
                    values.iter().all(|n| n.as_f64().is_some_and(|n| n >= 0.0))
                        && values.iter().any(|n| n.as_f64().is_some_and(|n| n > 0.0)),
                    "占比图的数据须为非负值且至少有一个正值"
                );
            }
            series.values.patch(
                values.iter().cloned().map(Datum::Number),
                &mut sheets,
                &mut patches,
            )?;
        } else {
            unchanged.push((&series.values, true, series.circular));
        }
        if update.categories.is_none() {
            unchanged.push((&series.categories, false, series.circular));
        }
    }
    // A single workbook range can feed more than one cache in the same chart.
    for (cache, numeric, circular) in unchanged {
        let Some(address) = &cache.address else {
            continue;
        };
        let Ok((sheet, (col, row), (last_col, last_row))) = cell_range(address) else {
            continue;
        };
        let Some(edits) = sheets.get(&sheet) else {
            continue;
        };
        let changed: Vec<_> = edits
            .range((col, 0)..=(last_col, usize::MAX))
            .filter(|((_, y), _)| (row..=last_row).contains(y))
            .map(|(&(x, y), point)| (x - col + y - row, point))
            .collect();
        if !changed.is_empty() {
            ensure!(
                !circular
                    && changed.iter().all(|(index, point)| {
                        cache.points.contains_key(index)
                            && numeric == matches!(point, Datum::Number(_))
                    }),
                "图表共用数据范围，请同时更新引用该范围的分类和系列"
            );
            cache.patch_points(changed, &mut patches);
        }
    }
    let workbook = if sheets.is_empty() {
        None
    } else {
        Some((chart.workbook.context("图表数据工作簿缺失")?, sheets))
    };
    Ok(ChartPatch {
        xml: replace_spans(xml, patches),
        workbook,
    })
}

pub(super) fn patch_workbook(bytes: &[u8], mut changes: Sheets) -> Result<Vec<u8>> {
    ensure!(
        Document::validate_office(
            DocumentFormat::Xlsx,
            Cursor::new(bytes),
            MAX_PACKAGE_XML as u64
        )?,
        "图表须内嵌 XLSX 数据工作簿"
    );
    const WORKBOOK: &str = "xl/workbook.xml";
    let mut zip = ZipArchive::new(Cursor::new(bytes))?;
    let names = zip.file_names().map(str::to_owned).collect();
    let relations = read_part(&mut zip.by_name(&relationship_part(WORKBOOK))?)?;
    let links = read_links(&relations, WORKBOOK, &names)?;
    let workbook = read_part(&mut zip.by_name(WORKBOOK)?)?;
    let mut input = NsReader::from_reader(workbook.as_slice());
    let mut worksheets = BTreeMap::new();
    loop {
        let (ns, event) = input.read_resolved_event()?;
        match event {
            Event::Start(tag) | Event::Empty(tag)
                if tag.local_name().as_ref() == b"sheet"
                    && namespaced(&ns, SHEET, STRICT_SHEET) =>
            {
                let name = tag
                    .try_get_attribute("name")?
                    .context("工作表缺少名称")?
                    .decode_and_unescape_value(input.decoder())?;
                let Some(cells) = changes.remove(&name.to_lowercase()) else {
                    continue;
                };
                let id = relationship_id(&input, &tag)?.context("工作表缺少关系编号")?;
                let target = links
                    .iter()
                    .find(|link| link.id == id && link.kind.ends_with("/worksheet"))
                    .and_then(|link| link.target.as_deref())
                    .context("图表数据未指向普通工作表")?;
                ensure!(
                    worksheets.insert(target, cells).is_none(),
                    "多个名称指向同一图表工作表"
                );
            }
            Event::DocType(_) => bail!("工作簿含不支持的 XML 文档类型"),
            Event::Eof => break,
            _ => {}
        }
    }
    ensure!(changes.is_empty(), "图表引用了缺失的数据工作表");

    let mut changed = BTreeMap::new();
    let mut removed_shared = false;
    for (path, cells) in worksheets {
        let xml = read_part(&mut zip.by_name(path)?)?;
        let (updated, from_shared) = patch_sheet(&xml, cells)?;
        removed_shared |= from_shared;
        changed.insert(path, updated);
    }
    if removed_shared
        && let Some(path) = links
            .iter()
            .find(|link| link.kind.ends_with("/sharedStrings"))
            .and_then(|link| link.target.as_deref())
    {
        let xml = read_part(&mut zip.by_name(path)?)?;
        // Inline strings can leave the optional shared-string occurrence count stale.
        if let Some(xml) = remove_shared_count(&xml)? {
            changed.insert(path, xml);
        }
    }
    let updated = write_workbook_parts(zip, changed)?;
    ensure!(
        Document::validate_office(
            DocumentFormat::Xlsx,
            Cursor::new(&updated),
            MAX_PACKAGE_XML as u64
        )?,
        "修改后的图表数据工作簿无效"
    );
    Ok(updated)
}

pub(in crate::plugins) fn write_workbook_parts(
    mut zip: ZipArchive<Cursor<&[u8]>>,
    mut changed: BTreeMap<&str, Vec<u8>>,
) -> Result<Vec<u8>> {
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..zip.len() {
        let part = zip.by_index(index)?;
        let Some(updated) = changed.remove(part.name()) else {
            drop(part);
            output.raw_copy_file(zip.by_index_raw(index)?)?;
            continue;
        };
        let options = SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .last_modified_time(part.last_modified().unwrap_or_default());
        output.start_file(part.name(), options)?;
        output.write_all(&updated)?;
    }
    ensure!(changed.is_empty(), "找不到要更新的工作簿部件");
    Ok(output.finish()?.into_inner())
}

pub(in crate::plugins) fn remove_shared_count(xml: &[u8]) -> Result<Option<Vec<u8>>> {
    let mut reader = NsReader::from_reader(xml);
    loop {
        let start = reader.buffer_position() as usize;
        let (ns, event) = reader.read_resolved_event()?;
        match event {
            Event::Start(tag)
                if namespaced(&ns, SHEET, STRICT_SHEET) && tag.local_name().as_ref() == b"sst" =>
            {
                if tag.try_get_attribute("count")?.is_none() {
                    return Ok(None);
                }
                let mut writer = Writer::new(Vec::new());
                writer.write_event(Event::Start(without_attribute(&tag, b"count")?))?;
                return Ok(Some(replace_spans(
                    xml,
                    vec![(
                        start..reader.buffer_position() as usize,
                        writer.into_inner(),
                    )],
                )));
            }
            Event::DocType(_) | Event::Eof => bail!("共享字符串表 XML 无效"),
            _ => {}
        }
    }
}

pub(in crate::plugins) fn without_attribute<'a>(
    tag: &BytesStart<'a>,
    key: &[u8],
) -> Result<BytesStart<'a>> {
    let mut result = tag.clone();
    result.clear_attributes();
    for attr in tag.attributes() {
        let attr = attr?;
        if attr.key.as_ref() != key {
            result.push_attribute(attr);
        }
    }
    Ok(result)
}

fn patch_sheet(xml: &[u8], mut cells: Cells) -> Result<(Vec<u8>, bool)> {
    let mut reader = NsReader::from_reader(xml);
    let mut patches = Vec::new();
    let mut removed_shared = false;
    loop {
        let start = reader.buffer_position() as usize;
        let (ns, event) = reader.read_resolved_event()?;
        let empty = matches!(&event, Event::Empty(_));
        match event {
            Event::Start(tag) | Event::Empty(tag)
                if tag.local_name().as_ref() == b"c" && namespaced(&ns, SHEET, STRICT_SHEET) =>
            {
                let Some(address) = tag.try_get_attribute("r")? else {
                    continue;
                };
                let address = address.decode_and_unescape_value(reader.decoder())?;
                let Some(value) = cells.remove(&coordinate(&address)?) else {
                    continue;
                };
                removed_shared |= tag
                    .try_get_attribute("t")?
                    .is_some_and(|kind| kind.value.as_ref() == b"s");
                ensure!(
                    tag.try_get_attribute("cm")?.is_none()
                        && tag.try_get_attribute("vm")?.is_none(),
                    "图表数据包含带扩展元数据的单元格 {address}"
                );
                if !empty {
                    let mut depth = 1usize;
                    while depth > 0 {
                        let (ns, child) = reader.read_resolved_event()?;
                        match child {
                            Event::Start(child) | Event::Empty(child)
                                if namespaced(&ns, SHEET, STRICT_SHEET)
                                    && child.local_name().as_ref() == b"f" =>
                            {
                                bail!("图表数据引用了公式单元格 {address}")
                            }
                            Event::Start(child) | Event::Empty(child)
                                if namespaced(&ns, SHEET, STRICT_SHEET)
                                    && child.local_name().as_ref() == b"extLst" =>
                            {
                                bail!("图表数据包含带扩展元数据的单元格 {address}")
                            }
                            Event::Start(_) => depth += 1,
                            Event::End(_) => depth -= 1,
                            Event::DocType(_) | Event::Eof => bail!("工作表单元格 XML 无效"),
                            _ => {}
                        }
                    }
                }
                let name = tag.name();
                let prefix = std::str::from_utf8(name.as_ref())?
                    .rsplit_once(':')
                    .map_or("", |(prefix, _)| prefix);
                let qualify = |name: &str| {
                    if prefix.is_empty() {
                        name.to_owned()
                    } else {
                        format!("{prefix}:{name}")
                    }
                };
                let mut opening = without_attribute(&tag, b"t")?;
                let mut writer = Writer::new(Vec::new());
                let content = match value {
                    Datum::Text(text) => {
                        opening.push_attribute(("t", "inlineStr"));
                        let (item, t) = (qualify("is"), qualify("t"));
                        format!(
                            r#"<{item}><{t} xml:space="preserve">{}</{t}></{item}>"#,
                            workbook::xml_text(&text)
                        )
                    }
                    Datum::Number(value) => {
                        let v = qualify("v");
                        format!("<{v}>{value}</{v}>")
                    }
                };
                writer.write_event(Event::Start(opening))?;
                writer.get_mut().extend_from_slice(content.as_bytes());
                writer.write_event(Event::End(tag.to_end()))?;
                patches.push((
                    start..reader.buffer_position() as usize,
                    writer.into_inner(),
                ));
            }
            Event::DocType(_) => bail!("工作表含不支持的 XML 文档类型"),
            Event::Eof => {
                ensure!(cells.is_empty(), "图表工作表缺少要更新的原单元格");
                return Ok((replace_spans(xml, patches), removed_shared));
            }
            _ => {}
        }
    }
}
