use anyhow::{Context, Result, bail, ensure};
use pulldown_cmark::{
    Alignment, Event, HeadingLevel, Options, Parser, Tag, TagEnd, TextMergeWithOffset,
};
use quick_xml::escape::escape;
use std::{
    collections::{BTreeMap, BTreeSet, btree_map::Entry},
    fmt::Write as _,
    io::{Cursor, Write as _},
};
use zip::{ZipWriter, write::SimpleFileOptions};

const CONTENT_TYPES: &str = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
<Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>
</Types>"#;
const PACKAGE_RELS: &str = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;
const DOCUMENT_RELS: &str = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
</Relationships>"#;
const PAGE_WIDTH: usize = 11906;
const PAGE_MARGIN: usize = 1440;
const MAX_TABLE_COLUMNS: usize = 63;
const OFFICE_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const MAX_IMAGE_HEIGHT_EMU: u64 = 6_350_000;
const DOCUMENT_START: &str = r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>"#;
const STYLES: &str = r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/>
<w:pPr><w:widowControl/><w:spacing w:after="150" w:line="340" w:lineRule="atLeast"/></w:pPr>
<w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:eastAsia="Microsoft YaHei"/><w:color w:val="24364B"/><w:sz w:val="22"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/><w:basedOn w:val="Heading1"/><w:next w:val="Normal"/><w:qFormat/>
<w:pPr><w:pBdr><w:bottom w:val="single" w:sz="16" w:space="8" w:color="2563EB"/></w:pBdr><w:spacing w:before="0" w:after="360" w:line="760" w:lineRule="atLeast"/></w:pPr>
<w:rPr><w:sz w:val="64"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/>
<w:pPr><w:keepNext/><w:keepLines/><w:spacing w:before="410" w:after="160"/><w:outlineLvl w:val="0"/></w:pPr>
<w:rPr><w:b/><w:color w:val="153E75"/><w:sz w:val="40"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/>
<w:pPr><w:keepNext/><w:keepLines/><w:spacing w:before="330" w:after="120"/><w:outlineLvl w:val="1"/></w:pPr>
<w:rPr><w:b/><w:color w:val="153E75"/><w:sz w:val="30"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Heading3"><w:name w:val="heading 3"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/>
<w:pPr><w:keepNext/><w:keepLines/><w:spacing w:before="250" w:after="100"/><w:outlineLvl w:val="2"/></w:pPr>
<w:rPr><w:b/><w:sz w:val="24"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="ListParagraph"><w:name w:val="List Paragraph"/><w:basedOn w:val="Normal"/>
<w:pPr><w:spacing w:after="105"/><w:ind w:left="420"/></w:pPr></w:style>
<w:style w:type="paragraph" w:styleId="TableText"><w:name w:val="Table Text"/><w:basedOn w:val="Normal"/>
<w:pPr><w:spacing w:after="0" w:line="290" w:lineRule="atLeast"/></w:pPr><w:rPr><w:sz w:val="21"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="TableHeading"><w:name w:val="Table Heading"/><w:basedOn w:val="TableText"/>
<w:rPr><w:b/><w:color w:val="153E75"/></w:rPr></w:style>
</w:styles>"#;

pub(crate) fn build(
    markdown: &str,
    mut load_picture: impl FnMut(usize) -> Result<Vec<u8>>,
) -> Result<Vec<u8>> {
    let mut document = String::from(DOCUMENT_START);
    let mut runs = String::new();
    let mut style = "Normal";
    let (mut bold, mut italic) = (0, 0);
    let mut lists = Vec::<Option<u64>>::new();
    let mut table = Table::default();
    let mut links = BTreeMap::new();
    let mut linked = false;
    let mut pictures = BTreeMap::new();
    let mut picture_count = 0;
    let events = Parser::new_ext(markdown, Options::ENABLE_TABLES)
        .into_offset_iter()
        .map(|(event, span)| {
            let event = match event {
                Event::Html(text) | Event::InlineHtml(text) => Event::Text(text),
                other => other,
            };
            (event, span)
        });
    let mut events = TextMergeWithOffset::new(events);
    while let Some((event, span)) = events.next() {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                style = match level {
                    HeadingLevel::H1 if document == DOCUMENT_START && runs.is_empty() => "Title",
                    HeadingLevel::H1 => "Heading1",
                    HeadingLevel::H2 => "Heading2",
                    _ => "Heading3",
                };
            }
            Event::Start(Tag::List(first)) => {
                let style = if lists.is_empty() {
                    style
                } else {
                    "ListParagraph"
                };
                paragraph(&mut document, &mut runs, style);
                lists.push(first);
            }
            Event::Start(Tag::Item) => {
                // ponytail: keep visible markers as editable text. Add numbering.xml for native lists if needed.
                let marker = match lists.last_mut() {
                    Some(Some(number)) => {
                        let marker = format!("{number}. ");
                        *number += 1;
                        marker
                    }
                    _ => "• ".into(),
                };
                text_run(&mut runs, &marker, false, false, false);
            }
            Event::End(TagEnd::List(_)) => {
                lists.pop();
            }
            Event::Start(Tag::Table(columns)) => {
                paragraph(&mut document, &mut runs, style);
                table = Table::start(&mut document, columns, span.len());
            }
            Event::Start(row @ (Tag::TableHead | Tag::TableRow)) => {
                table.column = 0;
                table.header = matches!(row, Tag::TableHead);
                if !table.verbatim {
                    document.push_str("<w:tr>");
                    if table.header {
                        document.push_str("<w:trPr><w:tblHeader/></w:trPr>");
                    }
                }
            }
            Event::End(TagEnd::TableCell) => {
                table.cell_end = span.end;
                table.cell(&mut document, &mut runs);
            }
            Event::End(TagEnd::TableHead | TagEnd::TableRow) => {
                if !table.header && table.cell_end < span.end {
                    let tail = markdown[table.cell_end..span.end].trim();
                    table.verbatim |= !matches!(tail, "" | "|");
                }
                table.header = false;
                table.row += 1;
                if !table.verbatim {
                    document.push_str("</w:tr>");
                }
            }
            Event::End(TagEnd::Table) => {
                if table.verbatim {
                    // ponytail: preserve source rows when the table cannot represent all cells within its layout budget.
                    document.truncate(table.start);
                    let text = markdown[span].trim_end().replace("\r\n", "\n");
                    text_run(&mut runs, &text, false, false, false);
                    paragraph(&mut document, &mut runs, style);
                } else {
                    document.push_str("</w:tbl>");
                }
                table.columns.clear();
            }
            Event::Start(Tag::Link { dest_url, .. }) => {
                if let Some(url) = external_url(&dest_url) {
                    let next = links.len() + 1;
                    let id = links.entry(url).or_insert(next);
                    let _ = write!(
                        runs,
                        r#"<w:hyperlink xmlns:r="{OFFICE_REL}" r:id="rIdLink{id}">"#
                    );
                    linked = true;
                }
            }
            Event::End(TagEnd::Link) => {
                if std::mem::take(&mut linked) {
                    runs.push_str("</w:hyperlink>");
                }
            }
            Event::Start(Tag::Image { dest_url, .. }) => {
                let alt = image_alt(events.by_ref().map(|(event, _)| event));
                let Some(number) = dest_url.strip_prefix("mocon-attachment:") else {
                    text_run(
                        &mut runs,
                        &alt,
                        bold > 0 || table.header,
                        italic > 0,
                        linked,
                    );
                    continue;
                };
                let index = number
                    .parse::<usize>()
                    .ok()
                    .and_then(|number| number.checked_sub(1))
                    .context("Word 图片引用需使用 mocon-attachment:附件序号")?;
                if table.verbatim && !table.columns.is_empty() {
                    continue;
                }
                let picture = match pictures.entry(index) {
                    Entry::Occupied(entry) => entry.into_mut(),
                    Entry::Vacant(entry) => entry.insert(Picture::load(load_picture(index)?)?),
                };
                picture_count += 1;
                let width = (PAGE_WIDTH - 2 * PAGE_MARGIN) / table.columns.len().max(1);
                let width = if table.columns.is_empty() {
                    width
                } else {
                    width.saturating_sub(240).max(1)
                };
                picture.draw(&mut runs, picture_count, index, &alt, width);
            }
            Event::Start(Tag::Strong) => bold += 1,
            Event::End(TagEnd::Strong) => bold -= 1,
            Event::Start(Tag::Emphasis) => italic += 1,
            Event::End(TagEnd::Emphasis) => italic -= 1,
            Event::Text(text) | Event::Code(text) => {
                text_run(
                    &mut runs,
                    &text,
                    bold > 0 || table.header,
                    italic > 0,
                    linked,
                );
            }
            Event::SoftBreak => text_run(&mut runs, " ", bold > 0, italic > 0, linked),
            Event::HardBreak => runs.push_str("<w:r><w:br/></w:r>"),
            Event::Rule => {
                text_run(&mut runs, "———", false, false, false);
                paragraph(&mut document, &mut runs, style);
            }
            Event::End(TagEnd::Heading(_)) => {
                paragraph(&mut document, &mut runs, style);
                style = "Normal";
            }
            Event::End(
                TagEnd::Paragraph | TagEnd::CodeBlock | TagEnd::HtmlBlock | TagEnd::Item,
            ) => {
                let style = if lists.is_empty() {
                    style
                } else {
                    "ListParagraph"
                };
                paragraph(&mut document, &mut runs, style);
            }
            _ => {}
        }
    }
    paragraph(&mut document, &mut runs, style);
    if !document.contains("<w:p>") {
        text_run(&mut runs, markdown, false, false, false);
        paragraph(&mut document, &mut runs, "Normal");
    }
    let _ = write!(
        document,
        r#"<w:sectPr><w:pgSz w:w="{PAGE_WIDTH}" w:h="16838"/><w:pgMar w:top="1440" w:right="{PAGE_MARGIN}" w:bottom="1440" w:left="{PAGE_MARGIN}" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:body></w:document>"#
    );

    // A fallback table may have discarded markup already assembled for its cells.
    let embedded = relationship_ids(&document, r#"r:embed="rIdImage"#);
    pictures.retain(|index, _| embedded.contains(index));
    let mut types = CONTENT_TYPES.trim_end_matches("</Types>").to_owned();
    for (extension, mime) in [("png", "image/png"), ("jpg", "image/jpeg")] {
        if pictures.values().any(|image| image.extension == extension) {
            let _ = write!(
                types,
                r#"<Default Extension="{extension}" ContentType="{mime}"/>"#
            );
        }
    }
    types.push_str("</Types>");
    let mut relationships = DOCUMENT_RELS
        .trim_end_matches("</Relationships>")
        .to_owned();
    let linked = relationship_ids(&document, r#"r:id="rIdLink"#);
    for (url, id) in links {
        if linked.contains(&id) {
            let _ = write!(
                relationships,
                r#"<Relationship Id="rIdLink{id}" Type="{OFFICE_REL}/hyperlink" Target="{}" TargetMode="External"/>"#,
                escape(&url)
            );
        }
    }
    for (index, picture) in &pictures {
        let _ = write!(
            relationships,
            r#"<Relationship Id="rIdImage{index}" Type="{OFFICE_REL}/image" Target="media/image{index}.{}"/>"#,
            picture.extension
        );
    }
    relationships.push_str("</Relationships>");

    let mut package = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, xml) in [
        ("[Content_Types].xml", types.as_str()),
        ("_rels/.rels", PACKAGE_RELS),
        ("word/document.xml", document.as_str()),
        ("word/styles.xml", STYLES),
        ("word/_rels/document.xml.rels", relationships.as_str()),
    ] {
        package.start_file(name, SimpleFileOptions::default())?;
        package.write_all(xml.as_bytes())?;
    }
    for (index, picture) in pictures {
        package.start_file(
            format!("word/media/image{index}.{}", picture.extension),
            SimpleFileOptions::default(),
        )?;
        package.write_all(&picture.bytes)?;
    }
    Ok(package.finish()?.into_inner())
}

fn relationship_ids(document: &str, prefix: &str) -> BTreeSet<usize> {
    document
        .split(prefix)
        .skip(1)
        .filter_map(|suffix| suffix.split_once('"')?.0.parse().ok())
        .collect()
}

fn external_url(source: &str) -> Option<String> {
    let url = url::Url::parse(source).ok()?;
    (matches!(url.scheme(), "https" | "http")
        && url.has_host()
        && url.username().is_empty()
        && url.password().is_none())
    .then(|| url.to_string())
}

fn image_alt<'a>(events: impl Iterator<Item = Event<'a>>) -> String {
    let mut alt = String::new();
    let mut depth = 1;
    for event in events {
        match event {
            Event::Start(Tag::Image { .. }) => depth += 1,
            Event::End(TagEnd::Image) => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            Event::Text(text) | Event::Code(text) => alt.push_str(&text),
            Event::SoftBreak | Event::HardBreak => alt.push(' '),
            _ => {}
        }
    }
    alt
}

struct Picture {
    bytes: Vec<u8>,
    extension: &'static str,
    width: u64,
    height: u64,
}

impl Picture {
    fn load(bytes: Vec<u8>) -> Result<Self> {
        let reader =
            image::ImageReader::new(Cursor::new(bytes.as_slice())).with_guessed_format()?;
        let extension = match reader.format() {
            Some(image::ImageFormat::Png) => "png",
            Some(image::ImageFormat::Jpeg) => "jpg",
            _ => bail!("Word 内嵌图片需为 PNG 或 JPEG 附件"),
        };
        let (width, height) = reader.into_dimensions()?;
        ensure!(width > 0 && height > 0, "Word 图片尺寸无效");
        Ok(Self {
            bytes,
            extension,
            width: u64::from(width),
            height: u64::from(height),
        })
    }

    fn draw(
        &self,
        out: &mut String,
        id: usize,
        attachment: usize,
        alt: &str,
        available_width: usize,
    ) {
        // Layout coordinates use English Metric Units. Shrink wide or tall originals without resampling them.
        let width = (self.width * 9525)
            .min(available_width as u64 * 635)
            .min(MAX_IMAGE_HEIGHT_EMU * self.width / self.height)
            .max(1);
        let height = (width * self.height / self.width).max(1);
        let alt = xml_text(alt);
        let alt = escape(&alt);
        let _ = write!(
            out,
            r#"<w:r><w:drawing><wp:inline xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing">
<wp:extent cx="{width}" cy="{height}"/><wp:docPr id="{id}" name="Image {id}" descr="{alt}"/>
<a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">
<pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:nvPicPr><pic:cNvPr id="0" name="Image {id}"/><pic:cNvPicPr/></pic:nvPicPr>
<pic:blipFill><a:blip xmlns:r="{OFFICE_REL}" r:embed="rIdImage{attachment}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>
<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{width}" cy="{height}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>
</pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#
        );
    }
}

#[derive(Default)]
struct Table {
    start: usize,
    columns: Vec<Alignment>,
    remaining_cells: usize,
    column: usize,
    row: usize,
    cell_end: usize,
    header: bool,
    verbatim: bool,
}

impl Table {
    fn start(out: &mut String, columns: Vec<Alignment>, source_length: usize) -> Self {
        let start = out.len();
        let count = columns.len();
        let verbatim = count > MAX_TABLE_COLUMNS;
        if !verbatim {
            let width = PAGE_WIDTH - 2 * PAGE_MARGIN;
            let _ = write!(
                out,
                r#"<w:tbl><w:tblPr><w:tblW w:w="{width}" w:type="dxa"/><w:tblBorders>"#
            );
            out.push_str(r#"<w:bottom w:val="single" w:sz="6" w:color="D9E2F0"/><w:insideH w:val="single" w:sz="4" w:color="D9E2F0"/></w:tblBorders><w:tblLayout w:type="fixed"/><w:tblCellMar><w:top w:w="110" w:type="dxa"/><w:left w:w="120" w:type="dxa"/><w:bottom w:w="110" w:type="dxa"/><w:right w:w="120" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblGrid>"#);
            // ponytail: split the page width equally. Add explicit column widths when a report needs them.
            for column in 0..count {
                let cell_width = width * (column + 1) / count - width * column / count;
                let _ = write!(out, r#"<w:gridCol w:w="{cell_width}"/>"#);
            }
            out.push_str("</w:tblGrid>");
        }
        Self {
            start,
            columns,
            remaining_cells: source_length,
            verbatim,
            ..Self::default()
        }
    }

    fn cell(&mut self, out: &mut String, runs: &mut String) {
        // Each explicit cell consumes source bytes. Avoid expanding very sparse rows into a huge grid.
        self.verbatim |= self.remaining_cells == 0;
        self.remaining_cells = self.remaining_cells.saturating_sub(1);
        if !self.verbatim {
            let alignment = match self.columns[self.column] {
                Alignment::None | Alignment::Left => "left",
                Alignment::Center => "center",
                Alignment::Right => "right",
            };
            let (style, fill) = if self.header {
                ("TableHeading", "E7F0FF")
            } else if self.row % 2 == 0 {
                ("TableText", "F4F7FB")
            } else {
                ("TableText", "FFFFFF")
            };
            let _ = write!(
                out,
                r#"<w:tc><w:tcPr><w:shd w:val="clear" w:fill="{fill}"/><w:vAlign w:val="center"/></w:tcPr><w:p><w:pPr><w:pStyle w:val="{style}"/><w:jc w:val="{alignment}"/></w:pPr>{runs}</w:p></w:tc>"#
            );
        }
        self.column += 1;
        runs.clear();
    }
}

fn paragraph(out: &mut String, runs: &mut String, style: &str) {
    if !runs.is_empty() {
        let _ = write!(
            out,
            r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr>{runs}</w:p>"#
        );
        runs.clear();
    }
}

fn text_run(out: &mut String, text: &str, bold: bool, italic: bool, linked: bool) {
    out.push_str("<w:r><w:rPr>");
    if bold {
        out.push_str("<w:b/>");
    }
    if italic {
        out.push_str("<w:i/>");
    }
    if linked {
        out.push_str(r#"<w:color w:val="1D4ED8"/><w:u w:val="single"/>"#);
    }
    out.push_str("</w:rPr>");
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            out.push_str("<w:br/>");
        }
        let line = xml_text(line);
        let _ = write!(out, r#"<w:t xml:space="preserve">{}</w:t>"#, escape(&line));
    }
    out.push_str("</w:r>");
}

fn xml_text(text: &str) -> String {
    text.replace(
        |ch: char| matches!(ch, '\0'..='\u{0008}' | '\u{000B}'..='\u{000C}' | '\u{000E}'..='\u{001F}' | '\u{FFFE}' | '\u{FFFF}'),
        "�",
    )
}
