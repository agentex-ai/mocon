use anyhow::{Result, ensure};
use quick_xml::escape::escape;
use serde::Deserialize;
use serde_json::{Number, Value, json};
use std::{
    collections::BTreeSet,
    fmt::Write as _,
    io::{Cursor, Write as _},
};
use zip::{ZipWriter, write::SimpleFileOptions};

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PACKAGE_REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const TYPES: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml";
const STYLES: &str = r#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
<fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><color rgb="FFFFFFFF"/><sz val="11"/><name val="Calibri"/></font></fonts>
<fills count="3"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill><fill><patternFill patternType="solid"><fgColor rgb="FF164643"/><bgColor indexed="64"/></patternFill></fill></fills>
<borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders>
<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>
<cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="1" fillId="2" borderId="0" xfId="0" applyFont="1" applyFill="1"/></cellXfs>
<cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles>
</styleSheet>"#;
const MAX_SOURCE: usize = 48 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sheet {
    name: String,
    headers: Vec<String>,
    rows: Vec<Vec<Cell>>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Cell {
    Text(String),
    Number(Number),
    Bool(bool),
    Empty,
}

pub(crate) fn properties() -> Value {
    json!({
        "name": {"type":"string", "description":"以 .xlsx 结尾的文件名。"},
        "sheets": {"type":"array","minItems":1,"maxItems":8,"items":{
            "type":"object","additionalProperties":false,"required":["name","headers","rows"],
            "properties":{
                "name":{"type":"string","maxLength":31},
                "headers":{"type":"array","minItems":1,"maxItems":64,"items":{"type":"string"}},
                "rows":{"type":"array","maxItems":1024,"items":{"type":"array","items":{"type":["string","number","boolean","null"]}}}
            }
        }}
    })
}

pub(crate) fn validate(source: &str) -> Result<()> {
    sheets(source).map(drop)
}

fn sheets(source: &str) -> Result<Vec<Sheet>> {
    ensure!(
        source.len() <= MAX_SOURCE,
        "工作簿数据超过 48 KiB，请拆成多份工作簿"
    );
    let sheets: Vec<Sheet> = serde_json::from_str(source)?;
    ensure!((1..=8).contains(&sheets.len()), "工作簿须有 1–8 张工作表");
    let mut names = BTreeSet::new();
    for sheet in &sheets {
        let name = sheet.name.as_str();
        ensure!(
            !name.trim().is_empty()
                && name.encode_utf16().count() <= 31
                && !name.starts_with('\'')
                && !name.ends_with('\'')
                && !name.eq_ignore_ascii_case("history")
                && !name
                    .chars()
                    .any(|ch| ch.is_control() || "[]:*?/\\\u{fffe}\u{ffff}".contains(ch))
                && names.insert(name.to_uppercase()),
            "工作表名无效或重复：{name}"
        );
        let count = sheet.headers.len();
        let mut headers = BTreeSet::new();
        ensure!(
            (1..=64).contains(&count)
                && sheet
                    .headers
                    .iter()
                    .all(|header| { !header.trim().is_empty() && headers.insert(header.trim()) }),
            "工作表「{name}」须有 1–64 个非空且不重复的列名"
        );
        ensure!(
            sheet.rows.len() <= 1024,
            "工作表「{name}」最多有 1024 行数据"
        );
        for header in &sheet.headers {
            validate_text(header)?;
        }
        for (index, row) in sheet.rows.iter().enumerate() {
            ensure!(
                row.len() == count,
                "工作表「{name}」的第 {} 行与表头列数不同",
                index + 2
            );
            for cell in row {
                match cell {
                    Cell::Text(text) => validate_text(text)?,
                    Cell::Number(number) => {
                        ensure!(
                            valid_number(number),
                            "工作表「{name}」的第 {} 行含 Excel 无法准确保存的数值，请改用字符串",
                            index + 2
                        );
                    }
                    Cell::Bool(_) | Cell::Empty => {}
                }
            }
        }
    }
    Ok(sheets)
}

pub(super) fn valid_number(number: &Number) -> bool {
    let text = number.to_string();
    let mantissa = text.split(['e', 'E']).next().unwrap_or_default();
    let digits = mantissa.replace(['-', '.'], "");
    digits.trim_matches('0').len() <= 15
        && number.as_f64().is_some_and(|value| {
            value == 0.0 || (f64::MIN_POSITIVE..=9.999_999_999_999_99e307).contains(&value.abs())
        })
}

pub(super) fn validate_text(text: &str) -> Result<()> {
    ensure!(text.encode_utf16().count() <= 32_767 && !text.chars().any(|ch| {
        matches!(ch, '\0'..='\u{8}' | '\u{b}'..='\u{c}' | '\u{e}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}')
    }), "工作簿文字含无效字符或超过 Excel 单元格长度");
    Ok(())
}

pub(crate) fn build(source: &str) -> Result<Vec<u8>> {
    let sheets = sheets(source)?;
    // ponytail: sort the bounded string table so identical workbooks produce identical bytes.
    let mut strings: Vec<&str> =
        sheets
            .iter()
            .flat_map(|sheet| {
                sheet.headers.iter().map(String::as_str).chain(
                    sheet.rows.iter().flatten().filter_map(|cell| match cell {
                        Cell::Text(text) => Some(text.as_str()),
                        _ => None,
                    }),
                )
            })
            .collect();
    strings.sort_unstable();
    strings.dedup();
    let mut shared = format!(r#"<sst xmlns="{MAIN}" uniqueCount="{}">"#, strings.len());
    for text in &strings {
        let space = if text.trim() != *text {
            r#" xml:space="preserve""#
        } else {
            ""
        };
        let _ = write!(shared, r#"<si><t{space}>{}</t></si>"#, xml_text(text));
    }
    shared.push_str("</sst>");
    let mut types = String::from(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>"#,
    );
    let mut book = format!(
        r#"<workbook xmlns="{MAIN}" xmlns:r="{REL}"><bookViews><workbookView activeTab="0"/></bookViews><sheets>"#
    );
    let mut links = format!(
        r#"<Relationships xmlns="{PACKAGE_REL}"><Relationship Id="styles" Type="{REL}/styles" Target="styles.xml"/><Relationship Id="strings" Type="{REL}/sharedStrings" Target="sharedStrings.xml"/>"#
    );
    let mut package = ZipWriter::new(Cursor::new(Vec::new()));
    for (index, sheet) in sheets.iter().enumerate() {
        let id = index + 1;
        let path = format!("worksheets/sheet{id}.xml");
        let name = xml_text(&sheet.name);
        let _ = write!(
            book,
            r#"<sheet name="{name}" sheetId="{id}" r:id="rId{id}"/>"#
        );
        let _ = write!(
            links,
            r#"<Relationship Id="rId{id}" Type="{REL}/worksheet" Target="{path}"/>"#
        );
        let _ = write!(
            types,
            r#"<Override PartName="/xl/{path}" ContentType="{TYPES}.worksheet+xml"/>"#
        );
        package.start_file(format!("xl/{path}"), SimpleFileOptions::default())?;
        package.write_all(worksheet(sheet, &strings).as_bytes())?;
    }
    book.push_str("</sheets></workbook>");
    links.push_str("</Relationships>");
    let _ = write!(
        types,
        r#"<Override PartName="/xl/workbook.xml" ContentType="{TYPES}.sheet.main+xml"/><Override PartName="/xl/styles.xml" ContentType="{TYPES}.styles+xml"/><Override PartName="/xl/sharedStrings.xml" ContentType="{TYPES}.sharedStrings+xml"/></Types>"#
    );
    let package_link = format!(
        r#"<Relationships xmlns="{PACKAGE_REL}"><Relationship Id="rId1" Type="{REL}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#
    );
    for (path, xml) in [
        ("[Content_Types].xml", types.as_str()),
        ("_rels/.rels", &package_link),
        ("xl/workbook.xml", &book),
        ("xl/_rels/workbook.xml.rels", &links),
        ("xl/styles.xml", STYLES),
        ("xl/sharedStrings.xml", &shared),
    ] {
        package.start_file(path, SimpleFileOptions::default())?;
        package.write_all(xml.as_bytes())?;
    }
    Ok(package.finish()?.into_inner())
}

fn worksheet(sheet: &Sheet, strings: &[&str]) -> String {
    let columns: Vec<_> = (0..sheet.headers.len()).map(column_name).collect();
    let range = format!("A1:{}{}", columns.last().unwrap(), sheet.rows.len() + 1);
    let width = columns.len();
    let mut xml = format!(
        r#"<worksheet xmlns="{MAIN}"><dimension ref="{range}"/><sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/><selection pane="bottomLeft" activeCell="A2" sqref="A2"/></sheetView></sheetViews><cols><col min="1" max="{width}" width="19" customWidth="1"/></cols><sheetData><row r="1">"#
    );
    for (column, text) in columns.iter().zip(&sheet.headers) {
        string_cell(&mut xml, column, 1, text, r#" s="1""#, strings);
    }
    xml.push_str("</row>");
    for (index, row) in sheet.rows.iter().enumerate() {
        let row_id = index + 2;
        let _ = write!(xml, r#"<row r="{row_id}">"#);
        for (column, cell) in columns.iter().zip(row) {
            match cell {
                Cell::Text(text) => string_cell(&mut xml, column, row_id, text, "", strings),
                Cell::Number(number) => {
                    let _ = write!(xml, r#"<c r="{column}{row_id}" t="n"><v>{number}</v></c>"#);
                }
                Cell::Bool(value) => {
                    let _ = write!(
                        xml,
                        r#"<c r="{column}{row_id}" t="b"><v>{}</v></c>"#,
                        u8::from(*value)
                    );
                }
                Cell::Empty => {}
            }
        }
        xml.push_str("</row>");
    }
    let _ = write!(
        xml,
        r#"</sheetData><autoFilter ref="{range}"/></worksheet>"#
    );
    xml
}

pub(super) fn column_name(mut index: usize) -> String {
    let mut letters = Vec::with_capacity(3);
    loop {
        letters.push(b'A' + (index % 26) as u8);
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    letters.reverse();
    String::from_utf8(letters).expect("column letters are ASCII")
}

fn string_cell(
    xml: &mut String,
    column: &str,
    row: usize,
    text: &str,
    style: &str,
    strings: &[&str],
) {
    let index = strings
        .binary_search(&text)
        .expect("all worksheet text is in the string table");
    let _ = write!(
        xml,
        r#"<c r="{column}{row}" t="s"{style}><v>{index}</v></c>"#
    );
}

pub(super) fn xml_text(mut text: &str) -> String {
    let mut literal = String::new();
    while let Some((before, after)) = text.split_once('_') {
        literal.push_str(before);
        if after.as_bytes().get(..6).is_some_and(|token| {
            token[0] == b'x' && token[1..5].iter().all(u8::is_ascii_hexdigit) && token[5] == b'_'
        }) {
            literal.push_str("_x005F_");
            literal.push_str(&after[..6]);
            text = &after[6..];
        } else {
            literal.push('_');
            text = after;
        }
    }
    literal.push_str(text);
    escape(&literal).replace('\r', "&#13;")
}

pub(crate) fn preview(source: &str) -> Result<String> {
    let sheets = sheets(source)?;
    let mut preview = String::new();
    for sheet in sheets {
        let _ = writeln!(preview, "工作表 {} · {} 行", sheet.name, sheet.rows.len());
        preview.push_str(&sheet.headers.join("\t"));
        preview.push('\n');
        for row in sheet.rows {
            for (index, cell) in row.into_iter().enumerate() {
                if index > 0 {
                    preview.push('\t');
                }
                match cell {
                    Cell::Text(text) => preview.push_str(
                        &text
                            .replace('\t', "\\t")
                            .replace('\n', "\\n")
                            .replace('\r', "\\r"),
                    ),
                    Cell::Number(number) => {
                        let _ = write!(preview, "{number}");
                    }
                    Cell::Bool(value) => {
                        let _ = write!(preview, "{value}");
                    }
                    Cell::Empty => {}
                }
            }
            preview.push('\n');
        }
        preview.push('\n');
    }
    Ok(preview)
}
