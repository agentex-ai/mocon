use anyhow::{Result, ensure};
use quick_xml::escape::escape;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fmt::Write as _,
    io::{Cursor, Write as _},
};
use zip::{ZipWriter, write::SimpleFileOptions};

mod chart;
pub(super) mod chart_edit;
pub(crate) mod comparison;
pub(super) mod order;
pub(super) mod structure;
use chart::Chart;

const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const TYPES: &str = "application/vnd.openxmlformats-officedocument.presentationml";
const ROOT_SHAPE: &str = r#"<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>"#;
const COLOR_MAP: &str = r#"bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink""#;
const COLOR_OVERRIDE: &str = "<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>";
const TITLE_PLACEHOLDER: &str = r#"<p:ph type="title"/>"#;
const BODY_PLACEHOLDER: &str = r#"<p:ph type="body" idx="1"/>"#;
const SUBTITLE_PLACEHOLDER: &str = r#"<p:ph type="subTitle" idx="1"/>"#;
const SLIDE_WIDTH: u32 = 12_192_000;
const SLIDE_HEIGHT: u32 = 6_858_000;
const LEFT: u32 = 876_300;
const CONTENT_WIDTH: u32 = SLIDE_WIDTH - 2 * LEFT;
const DATA_WIDTH: u32 = 7_340_000;
const EAST_ASIA_FONT: &str = "Microsoft YaHei";
const MAX_SLIDES: usize = 24;

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Theme {
    Mocon,
    Midnight,
    Editorial,
}

struct Palette {
    name: &'static str,
    cover: &'static str,
    cover_panel: &'static str,
    subtitle: &'static str,
    highlight: &'static str,
    surface: &'static str,
    heading: &'static str,
    text: &'static str,
    stripe: &'static str,
    title_font: Option<&'static str>,
    extra_accents: [&'static str; 2],
    links: [&'static str; 2],
    chart: [&'static str; 12],
}

impl Theme {
    fn palette(self) -> Palette {
        match self {
            Self::Mocon => Palette {
                name: "Mocon",
                cover: "123A37",
                cover_panel: "194B45",
                subtitle: "CEE9E4",
                highlight: "8EE0CA",
                surface: "FCFDFC",
                heading: "164643",
                text: "203C3A",
                stripe: "E5F0EE",
                title_font: None,
                extra_accents: ["BF884F", "885C72"],
                links: ["22675D", "705D88"],
                chart: [
                    "227669", "51759D", "B56832", "8B5478", "687D31", "BB646C", "3C8A96", "846E57",
                    "B59036", "557461", "7465A3", "9B6750",
                ],
            },
            Self::Midnight => Palette {
                name: "Mocon Midnight",
                cover: "0F1D2F",
                cover_panel: "192F52",
                subtitle: "BFD5E7",
                highlight: "83A8FF",
                surface: "FBFCFF",
                heading: "1E3A5F",
                text: "26374A",
                stripe: "E8EEF4",
                title_font: Some("Georgia"),
                extra_accents: ["9C5700", "AD4356"],
                links: ["245D87", "68508C"],
                chart: [
                    "8094AE", "087769", "9C5700", "68508C", "32678D", "AD4356", "627727", "855A47",
                    "00A68C", "6E7A89", "847727", "C15F47",
                ],
            },
            Self::Editorial => Palette {
                name: "Mocon Editorial",
                cover: "0A0D14",
                cover_panel: "242834",
                subtitle: "FFB700",
                highlight: "FFB700",
                surface: "FFFBF3",
                heading: "0A0D14",
                text: "332E25",
                stripe: "FFF4D1",
                title_font: Some("Arial Black"),
                extra_accents: ["007689", "5E4F8D"],
                links: ["8A4D00", "5E4F8D"],
                chart: [
                    "A85D00", "007689", "AB4130", "5E4F8D", "397344", "D47A00", "396BB5", "A64D77",
                    "806334", "344453", "938329", "417E71",
                ],
            },
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ThemedSlides {
    theme: Theme,
    slides: Vec<Slide>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Slide {
    title: String,
    #[serde(default)]
    bullets: Vec<String>,
    #[serde(default)]
    notes: Vec<String>,
    #[serde(default)]
    callouts: Vec<Callout>,
    table: Option<Table>,
    chart: Option<Chart>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Callout {
    label: String,
    value: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Table {
    headers: Vec<String>,
    rows: Vec<Vec<String>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Layout {
    Cover,
    Content,
    Data,
    Section,
}

impl Layout {
    const ALL: [Self; 4] = [Self::Cover, Self::Content, Self::Data, Self::Section];

    fn for_slide(slide: &Slide, first: bool) -> Self {
        if slide.table.is_some() || slide.chart.is_some() {
            Self::Data
        } else if first && slide.bullets.len() <= 1 {
            Self::Cover
        } else if slide.bullets.is_empty() && slide.callouts.is_empty() {
            Self::Section
        } else {
            Self::Content
        }
    }

    fn file(self) -> String {
        format!("slideLayout{}.xml", self as usize + 1)
    }

    fn dark(self) -> bool {
        matches!(self, Self::Cover | Self::Section)
    }

    fn title_size(self) -> u32 {
        match self {
            Self::Cover => 5400,
            Self::Section => 4800,
            Self::Content | Self::Data => 3200,
        }
    }
}

pub(crate) fn properties() -> Value {
    let line = json!({"type":"string"});
    json!({
        "name":{"type":"string","description":"以 .pptx 结尾的文件名。"},
        "slides":{"type":"array","minItems":1,"maxItems":MAX_SLIDES,"items":{
            "type":"object","additionalProperties":false,"required":["title"],"properties":{
                "title":{"type":"string","description":"简短标题，最多 44 个汉字或等宽文字。"},
                "bullets":{"type":"array","maxItems":5,"items":line,"description":"每条使用短句。有数据表或图表时最多保留两条。"},
                "notes":{"type":"array","maxItems":12,"items":line,"description":"供演讲者参考的说明和出处，每项一段。"},
                "callouts":{"type":"array","maxItems":2,"description":"单独突出一至两个有依据的关键数据。每项含短值和说明其含义的短标签。","items":{
                    "type":"object","additionalProperties":false,"required":["label","value"],"properties":{"label":line,"value":line}
                }},
                "table":{"type":"object","additionalProperties":false,"required":["headers","rows"],"properties":{
                    "headers":{"type":"array","minItems":2,"maxItems":4,"items":line},
                    "rows":{"type":"array","minItems":1,"maxItems":5,"items":{"type":"array","items":line}}
                }},
                "chart":chart::schema()
            }
        }}
    })
}

pub(crate) fn validate(source: &str) -> Result<()> {
    deck(source).map(drop)
}

pub(crate) fn explicit_comparison(prompt: &str) -> bool {
    let prompt = prompt.trim();
    let comparison = |text: &str| {
        let text = text.strip_prefix('请').unwrap_or(text).trim_start();
        let text = text.strip_prefix("帮我").unwrap_or(text).trim_start();
        ["对比", "对照", "比较"]
            .into_iter()
            .any(|word| text.starts_with(word))
    };
    // ponytail: enforce the layout for explicit compare commands. Widen detection only with tested phrasing.
    let explicit = comparison(prompt)
        || prompt.split_once(['：', ':']).is_some_and(|(_, detail)| {
            comparison(detail.trim_start())
                && super::matching_workflow_kind(prompt, &[])
                    == Some(super::WorkflowKind::Presentation)
        });
    let text_only = ["纯文字", "只用文字", "不要图表", "不用图表", "不加图表"]
        .into_iter()
        .any(|phrase| prompt.contains(phrase));
    explicit && !text_only
}

pub(crate) fn validate_comparison(prompt: &str, slides: &Value) -> Result<()> {
    if explicit_comparison(prompt)
        && let Some(slides) = slides.as_array()
    {
        ensure!(
            slides
                .iter()
                .any(|slide| slide["table"].is_object() || slide["chart"].is_object()),
            "对比演示至少需要一页用 table 或 chart 并排展示同口径的要点，请修改后再保存"
        );
    }
    Ok(())
}

pub(crate) fn source(args: &Value) -> Result<String> {
    let slides = &args["slides"];
    ensure!(slides.is_array(), "演示内容须为 slides 数组");
    Ok(json!({"theme": Theme::Editorial, "slides": slides}).to_string())
}

#[test]
fn new_presentations_use_editorial_and_saved_themes_still_load() -> Result<()> {
    let slides = json!([{"title":"样件验收"}]);
    assert!(properties().get("theme").is_none());
    let new = source(&json!({"slides":slides}))?;
    assert!(matches!(deck(&new)?.theme, Theme::Editorial));
    for theme in ["mocon", "midnight"] {
        let legacy_request = source(&json!({"theme":theme,"slides":slides}))?;
        assert!(matches!(deck(&legacy_request)?.theme, Theme::Editorial));
    }
    let midnight = json!({"theme":"midnight","slides":slides});
    assert!(matches!(
        deck(&midnight.to_string())?.theme,
        Theme::Midnight
    ));
    assert!(matches!(deck(&slides.to_string())?.theme, Theme::Mocon));
    Ok(())
}

fn deck(source: &str) -> Result<ThemedSlides> {
    ensure!(
        source.len() <= 48 * 1024,
        "演示内容超过 48 KiB，请拆分为多个演示文稿"
    );
    let deck = if source.trim_start().starts_with('[') {
        ThemedSlides {
            theme: Theme::Mocon,
            slides: serde_json::from_str(source)?,
        }
    } else {
        serde_json::from_str(source)?
    };
    let slides = &deck.slides;
    ensure!(
        (1..=MAX_SLIDES).contains(&slides.len()),
        "演示文稿须有 1–{MAX_SLIDES} 张幻灯片"
    );
    for (index, slide) in slides.iter().enumerate() {
        let number = index + 1;
        ensure!(
            line_fits(&slide.title, 88, false),
            "第 {number} 张须有简短标题，最多 44 个汉字或等宽文字"
        );
        ensure!(
            slide.table.is_none() || slide.chart.is_none(),
            "第 {number} 张请将表格和图表拆成两页"
        );
        let max_bullets = if slide.table.is_some() || slide.chart.is_some() {
            2
        } else {
            5
        };
        ensure!(
            slide.bullets.len() <= max_bullets
                && slide.bullets.iter().all(|line| line_fits(line, 108, false)),
            "第 {number} 张最多 {max_bullets} 条简短要点，请把详细说明放入备注"
        );
        ensure!(
            slide.notes.len() <= 12 && slide.notes.iter().all(|line| line_fits(line, 768, false)),
            "第 {number} 张的演讲备注太长或含无效字符"
        );
        ensure!(
            slide.callouts.len() <= 2
                && slide.callouts.iter().all(|item| {
                    line_fits(&item.label, 34, false) && line_fits(&item.value, 20, false)
                }),
            "第 {number} 张最多两个关键数字，请使用短值和短标签"
        );
        if let Some(table) = &slide.table {
            let columns = table.headers.len();
            ensure!(
                (2..=4).contains(&columns) && (1..=5).contains(&table.rows.len()),
                "第 {number} 张数据表须有 2–4 列和 1–5 行数据"
            );
            let width = 128 / columns;
            ensure!(
                table
                    .headers
                    .iter()
                    .all(|cell| line_fits(cell, width, false))
                    && table.rows.iter().all(|row| {
                        row.len() == columns && row.iter().all(|cell| line_fits(cell, width, true))
                    }),
                "第 {number} 张数据表的列数不一致或单元格文字过长"
            );
        }
        if let Some(chart) = &slide.chart {
            chart.validate(number)?;
        }
    }
    Ok(deck)
}

fn line_fits(text: &str, width: usize, empty: bool) -> bool {
    // ponytail: reserve two width units for CJK and use Office's text fitting for actual fonts.
    (empty || !text.trim().is_empty())
        && !text
            .chars()
            .any(|ch| ch.is_control() || matches!(ch, '\u{fffe}' | '\u{ffff}'))
        && text
            .chars()
            .map(|ch| if ch <= '\u{07ff}' { 1 } else { 2 })
            .sum::<usize>()
            <= width
}

pub(crate) fn build(source: &str) -> Result<Vec<u8>> {
    let ThemedSlides { theme, slides } = deck(source)?;
    let palette = theme.palette();
    let ns = format!(r#"xmlns:a="{A}" xmlns:p="{P}" xmlns:r="{R}""#);
    let has_notes = slides.iter().any(|slide| !slide.notes.is_empty());
    let mut types = String::from(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>"#,
    );
    if slides.iter().any(|slide| slide.chart.is_some()) {
        let mime = crate::run::DocumentFormat::Xlsx.mime();
        let _ = write!(types, r#"<Default Extension="xlsx" ContentType="{mime}"/>"#);
    }
    types.push_str(r#"<Override PartName="/ppt/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/>"#);
    let mut presentation = format!(
        r#"<p:presentation {ns}><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="master"/></p:sldMasterIdLst>"#
    );
    let mut rels = vec![(
        "master".to_owned(),
        "slideMaster",
        "slideMasters/slideMaster1.xml".to_owned(),
    )];
    if has_notes {
        presentation.push_str(
            r#"<p:notesMasterIdLst><p:notesMasterId r:id="notesMaster"/></p:notesMasterIdLst>"#,
        );
        rels.push((
            "notesMaster".into(),
            "notesMaster",
            "notesMasters/notesMaster1.xml".into(),
        ));
        content_type(&mut types, "notesMasters/notesMaster1.xml", "notesMaster");
    }
    presentation.push_str("<p:sldIdLst>");
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (index, slide) in slides.iter().enumerate() {
        let number = index + 1;
        let layout = Layout::for_slide(slide, index == 0);
        let id = format!("rId{number}");
        let path = format!("slides/slide{number}.xml");
        let _ = write!(
            presentation,
            r#"<p:sldId id="{}" r:id="{id}"/>"#,
            256 + index
        );
        content_type(&mut types, &path, "slide");
        add(
            &mut writer,
            &format!("ppt/{path}"),
            slide_xml(&ns, slide, layout, &palette),
        )?;
        rels.push((id, "slide", path));
        let mut slide_rels = vec![(
            "layout",
            "slideLayout",
            format!("../slideLayouts/{}", layout.file()),
        )];
        if let Some(chart) = &slide.chart {
            let path = format!("charts/chart{number}.xml");
            // Keep chart data with its owning part so previews don't list it as a separate attachment.
            let workbook = format!("data/chart{number}.xlsx");
            let _ = write!(
                types,
                r#"<Override PartName="/ppt/{path}" ContentType="application/vnd.openxmlformats-officedocument.drawingml.chart+xml"/>"#
            );
            add(
                &mut writer,
                &format!("ppt/{path}"),
                chart.xml(&palette.chart),
            )?;
            add(
                &mut writer,
                &format!("ppt/charts/{workbook}"),
                chart.workbook()?,
            )?;
            add(
                &mut writer,
                &format!("ppt/charts/_rels/chart{number}.xml.rels"),
                relationships(&[("rId1", "package", &workbook)]),
            )?;
            slide_rels.push(("chart", "chart", format!("../{path}")));
        }
        if !slide.notes.is_empty() {
            let path = format!("notesSlides/notesSlide{number}.xml");
            content_type(&mut types, &path, "notesSlide");
            add(
                &mut writer,
                &format!("ppt/{path}"),
                notes_xml(&ns, &slide.notes, palette.text),
            )?;
            add(
                &mut writer,
                &format!("ppt/notesSlides/_rels/notesSlide{number}.xml.rels"),
                &relationships(&[
                    (
                        "slide",
                        "slide",
                        format!("../slides/slide{number}.xml").as_str(),
                    ),
                    ("master", "notesMaster", "../notesMasters/notesMaster1.xml"),
                ]),
            )?;
            slide_rels.push(("notes", "notesSlide", format!("../{path}")));
        }
        let refs: Vec<_> = slide_rels
            .iter()
            .map(|(id, kind, path)| (*id, *kind, path.as_str()))
            .collect();
        add(
            &mut writer,
            &format!("ppt/slides/_rels/slide{number}.xml.rels"),
            &relationships(&refs),
        )?;
    }
    let _ = write!(
        presentation,
        r#"</p:sldIdLst><p:sldSz cx="{SLIDE_WIDTH}" cy="{SLIDE_HEIGHT}"/><p:notesSz cx="6858000" cy="9144000"/></p:presentation>"#
    );
    content_type(&mut types, "presentation.xml", "presentation.main");
    content_type(&mut types, "slideMasters/slideMaster1.xml", "slideMaster");
    add_master(&mut writer, &mut types, &ns, theme)?;
    types.push_str("</Types>");
    let presentation_refs: Vec<_> = rels
        .iter()
        .map(|(id, kind, path)| (id.as_str(), *kind, path.as_str()))
        .collect();
    add(&mut writer, "[Content_Types].xml", &types)?;
    add(
        &mut writer,
        "_rels/.rels",
        &relationships(&[("rId1", "officeDocument", "ppt/presentation.xml")]),
    )?;
    add(&mut writer, "ppt/presentation.xml", &presentation)?;
    add(
        &mut writer,
        "ppt/_rels/presentation.xml.rels",
        &relationships(&presentation_refs),
    )?;
    add(&mut writer, "ppt/theme/theme1.xml", theme_xml(&palette))?;
    if has_notes {
        let body = text_box(
            2,
            "Notes",
            Some((570000, 4370000, 5700000, 3970000)),
            BODY_PLACEHOLDER,
            "<a:p/>",
        );
        add(
            &mut writer,
            "ppt/notesMasters/notesMaster1.xml",
            &format!(
                r#"<p:notesMaster {ns}><p:cSld><p:spTree>{ROOT_SHAPE}{body}</p:spTree></p:cSld><p:clrMap {COLOR_MAP}/></p:notesMaster>"#
            ),
        )?;
        add(
            &mut writer,
            "ppt/notesMasters/_rels/notesMaster1.xml.rels",
            &relationships(&[("theme", "theme", "../theme/theme1.xml")]),
        )?;
    }
    Ok(writer.finish()?.into_inner())
}

fn add(
    writer: &mut ZipWriter<Cursor<Vec<u8>>>,
    path: &str,
    content: impl AsRef<[u8]>,
) -> Result<()> {
    writer.start_file(path, SimpleFileOptions::default())?;
    writer.write_all(content.as_ref())?;
    Ok(())
}

fn content_type(xml: &mut String, path: &str, kind: &str) {
    let _ = write!(
        xml,
        r#"<Override PartName="/ppt/{path}" ContentType="{TYPES}.{kind}+xml"/>"#
    );
}

fn relationships(items: &[(&str, &str, &str)]) -> String {
    let mut xml = String::from(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
    );
    for (id, kind, target) in items {
        let _ = write!(
            xml,
            r#"<Relationship Id="{id}" Type="{R}/{kind}" Target="{target}"/>"#
        );
    }
    xml.push_str("</Relationships>");
    xml
}

fn add_master(
    writer: &mut ZipWriter<Cursor<Vec<u8>>>,
    types: &mut String,
    ns: &str,
    theme: Theme,
) -> Result<()> {
    let mut ids = String::new();
    let mut targets = Vec::new();
    for (index, layout) in Layout::ALL.into_iter().enumerate() {
        let file = layout.file();
        let _ = write!(
            ids,
            r#"<p:sldLayoutId id="{}" r:id="layout{index}"/>"#,
            2147483649_u32 + index as u32
        );
        content_type(types, &format!("slideLayouts/{file}"), "slideLayout");
        add(
            writer,
            &format!("ppt/slideLayouts/{file}"),
            layout_xml(ns, layout, theme),
        )?;
        add(
            writer,
            &format!("ppt/slideLayouts/_rels/{file}.rels"),
            relationships(&[("master", "slideMaster", "../slideMasters/slideMaster1.xml")]),
        )?;
        targets.push((format!("layout{index}"), format!("../slideLayouts/{file}")));
    }
    let mut refs: Vec<_> = targets
        .iter()
        .map(|(id, path)| (id.as_str(), "slideLayout", path.as_str()))
        .collect();
    refs.push(("theme", "theme", "../theme/theme1.xml"));
    let background = slide_background("lt2");
    let rule = slide_shape(
        2,
        "Footer rule",
        "rect",
        (LEFT, 6_450_000, CONTENT_WIDTH, 16_000),
        "accent3",
    );
    add(
        writer,
        "ppt/slideMasters/slideMaster1.xml",
        format!(
            r#"<p:sldMaster {ns}><p:cSld name="Mocon">{background}<p:spTree>{ROOT_SHAPE}{rule}</p:spTree></p:cSld><p:clrMap {COLOR_MAP}/><p:sldLayoutIdLst>{ids}</p:sldLayoutIdLst></p:sldMaster>"#
        ),
    )?;
    add(
        writer,
        "ppt/slideMasters/_rels/slideMaster1.xml.rels",
        relationships(&refs),
    )
}

fn layout_xml(ns: &str, layout: Layout, theme: Theme) -> String {
    let (name, kind, title_bounds, accent) = match layout {
        Layout::Cover => (
            "Cover",
            "title",
            (LEFT, 1_305_000, 7_260_000, 2_965_000),
            (LEFT, 925_000, 770_000, 74_000),
        ),
        Layout::Section => (
            "Section",
            "secHead",
            (LEFT, 2_115_000, 9_100_000, 2_650_000),
            (LEFT, 1_705_000, 810_000, 74_000),
        ),
        Layout::Content => (
            "Content",
            "tx",
            (LEFT, 690_000, CONTENT_WIDTH, 1_145_000),
            (LEFT, 440_000, 620_000, 50_000),
        ),
        Layout::Data => (
            "Data",
            "obj",
            (LEFT, 690_000, CONTENT_WIDTH, 1_145_000),
            (LEFT, 440_000, 620_000, 50_000),
        ),
    };
    let background = if layout.dark() {
        slide_background("dk2")
    } else {
        String::new()
    };
    let title_color = if layout.dark() { "lt1" } else { "accent1" };
    let accent_color = if layout.dark() || matches!(theme, Theme::Editorial) {
        "accent2"
    } else {
        "accent1"
    };
    let mut shapes = slide_shape(5, "Accent rule", "rect", accent, accent_color);
    if layout == Layout::Cover {
        shapes.push_str(&slide_shape(
            6,
            "Cover panel",
            "rect",
            (8_505_000, 645_000, 2_975_000, 5_565_000),
            "accent4",
        ));
        let (geometry, motif, highlight) = if matches!(theme, Theme::Editorial) {
            (
                "rect",
                (8_900_000, 1_130_000, 2_185_000, 4_595_000),
                (9_790_000, 2_560_000, 1_295_000, 3_165_000),
            )
        } else {
            (
                "ellipse",
                (8_775_000, 2_205_000, 2_435_000, 2_435_000),
                (10_355_000, 2_115_000, 615_000, 615_000),
            )
        };
        let (motif_color, highlight_color) = if matches!(theme, Theme::Editorial) {
            ("accent2", "dk2")
        } else {
            ("dk2", "accent2")
        };
        shapes.push_str(&slide_shape(7, "Cover motif", geometry, motif, motif_color));
        shapes.push_str(&slide_shape(
            8,
            "Cover highlight",
            geometry,
            highlight,
            highlight_color,
        ));
    }
    shapes.push_str(&text_box(
        2,
        "Title",
        Some(title_bounds),
        TITLE_PLACEHOLDER,
        &placeholder_style(layout.title_size(), title_color, true, "+mj-lt"),
    ));
    let body = match layout {
        Layout::Cover => Some((
            "Subtitle",
            (LEFT, 4_440_000, 7_010_000, 1_365_000),
            SUBTITLE_PLACEHOLDER,
            2100,
            "lt1",
        )),
        Layout::Section => None,
        Layout::Content => Some((
            "Body",
            (LEFT, 2_035_000, CONTENT_WIDTH, 4_100_000),
            BODY_PLACEHOLDER,
            2300,
            "dk1",
        )),
        Layout::Data => Some((
            "Summary",
            (LEFT, 1_875_000, CONTENT_WIDTH, 740_000),
            BODY_PLACEHOLDER,
            1700,
            "dk1",
        )),
    };
    if let Some((name, bounds, placeholder, size, color)) = body {
        shapes.push_str(&text_box(
            3,
            name,
            Some(bounds),
            placeholder,
            &placeholder_style(size, color, false, "+mn-lt"),
        ));
    }
    format!(
        r#"<p:sldLayout {ns} type="{kind}" preserve="1"><p:cSld name="{name}">{background}<p:spTree>{ROOT_SHAPE}{shapes}</p:spTree></p:cSld>{COLOR_OVERRIDE}</p:sldLayout>"#
    )
}

fn placeholder_style(size: u32, color: &str, bold: bool, font: &str) -> String {
    let weight = u8::from(bold);
    format!(
        r#"<a:p><a:pPr><a:defRPr sz="{size}" b="{weight}"><a:solidFill><a:schemeClr val="{color}"/></a:solidFill><a:latin typeface="{font}"/><a:ea typeface="{EAST_ASIA_FONT}"/></a:defRPr></a:pPr></a:p>"#
    )
}

fn slide_background(color: &str) -> String {
    format!(
        r#"<p:bg><p:bgPr><a:solidFill><a:schemeClr val="{color}"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>"#
    )
}

fn slide_xml(ns: &str, slide: &Slide, layout: Layout, palette: &Palette) -> String {
    let has_visual = layout == Layout::Data;
    let cover = layout == Layout::Cover;
    let title_color = if layout.dark() {
        "FFFFFF"
    } else {
        palette.heading
    };
    let body_color = if cover {
        palette.subtitle
    } else {
        palette.text
    };
    let main_width = if !cover && !slide.callouts.is_empty() {
        DATA_WIDTH
    } else {
        CONTENT_WIDTH
    };
    let title_size = if cover && !line_fits(&slide.title, 48, false) {
        4200
    } else {
        layout.title_size()
    };
    let title = text_box(
        2,
        "Title",
        None,
        TITLE_PLACEHOLDER,
        &paragraph(
            &slide.title,
            title_size,
            title_color,
            true,
            "",
            Some(palette.title_font.unwrap_or("+mj-lt")),
        ),
    );
    let mut xml = format!(r#"<p:sld {ns}><p:cSld><p:spTree>{ROOT_SHAPE}{title}"#);
    if !slide.bullets.is_empty() {
        let (size, space) = if cover {
            (2100, 0)
        } else if has_visual {
            (1700, 520)
        } else if slide.bullets.len() >= 4 {
            (2000, 760)
        } else {
            (2300, 1250)
        };
        let bullet = format!(
            r#"<a:pPr marL="275000" indent="-255000"><a:spcAft><a:spcPts val="{space}"/></a:spcAft><a:buClr><a:schemeClr val="accent1"/></a:buClr><a:buChar char="•"/></a:pPr>"#
        );
        let paragraphs: String = slide
            .bullets
            .iter()
            .map(|line| {
                paragraph(
                    line,
                    size,
                    body_color,
                    false,
                    if cover { "" } else { &bullet },
                    None,
                )
            })
            .collect();
        let bounds = if has_visual {
            Some((
                LEFT,
                1_875_000,
                CONTENT_WIDTH,
                if slide.bullets.len() == 1 {
                    740_000
                } else {
                    1_285_000
                },
            ))
        } else if main_width != CONTENT_WIDTH {
            Some((LEFT, 2_035_000, main_width, 4_100_000))
        } else {
            None
        };
        let (name, placeholder) = if cover {
            ("Subtitle", SUBTITLE_PLACEHOLDER)
        } else {
            ("Body", BODY_PLACEHOLDER)
        };
        xml.push_str(&text_box(3, name, bounds, placeholder, &paragraphs));
    }
    let visual_y = match slide.bullets.len() {
        0 => 1_950_000,
        1 => 2_685_000,
        _ => 3_245_000,
    };
    if let Some(table) = &slide.table {
        xml.push_str(&table_xml(table, visual_y, main_width, palette));
    }
    if slide.chart.is_some() {
        let height = SLIDE_HEIGHT - visual_y - 500_000;
        let ns = chart::NAMESPACE;
        let _ = write!(
            xml,
            r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="4" name="Chart"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="{LEFT}" y="{visual_y}"/><a:ext cx="{main_width}" cy="{height}"/></p:xfrm><a:graphic><a:graphicData uri="{ns}"><c:chart xmlns:c="{ns}" r:id="chart"/></a:graphicData></a:graphic></p:graphicFrame>"#
        );
    }
    let callout_top = if cover {
        1_720_000
    } else if has_visual {
        visual_y
    } else {
        2_040_000
    };
    slide_callouts(&mut xml, &slide.callouts, callout_top, cover, palette);
    let _ = write!(xml, "</p:spTree></p:cSld>{COLOR_OVERRIDE}</p:sld>");
    xml
}

fn slide_callouts(
    xml: &mut String,
    callouts: &[Callout],
    top: u32,
    cover: bool,
    palette: &Palette,
) {
    // ponytail: use one shared rail for at most two figures, sized to the smallest chart area.
    let (x, width) = if cover {
        (8_680_000, 2_860_000)
    } else {
        (8_590_000, 2_725_700)
    };
    let value_color = if cover {
        palette.highlight
    } else {
        palette.heading
    };
    let label_color = if cover {
        palette.subtitle
    } else {
        palette.text
    };
    for (index, item) in callouts.iter().enumerate() {
        let id = 10 + 3 * index as u32;
        let y = top + index as u32 * if cover { 1_685_000 } else { 1_535_000 };
        let fill = if cover { "dk2" } else { "accent3" };
        xml.push_str(&slide_shape(
            id,
            "Figure card",
            "rect",
            (x, y, width, 1_395_000),
            fill,
        ));
        let value_size = if line_fits(&item.value, 12, false) {
            3000
        } else {
            2000
        };
        xml.push_str(&text_box(
            id + 1,
            "Figure value",
            Some((x + 230_000, y + 125_000, width - 460_000, 670_000)),
            "",
            &paragraph(
                &item.value,
                value_size,
                value_color,
                true,
                "",
                Some("Segoe UI"),
            ),
        ));
        xml.push_str(&text_box(
            id + 2,
            "Figure label",
            Some((x + 230_000, y + 845_000, width - 460_000, 450_000)),
            "",
            &paragraph(&item.label, 1300, label_color, false, "", None),
        ));
    }
}

fn slide_shape(
    id: u32,
    name: &str,
    geometry: &str,
    (x, y, width, height): (u32, u32, u32, u32),
    fill: &str,
) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{width}" cy="{height}"/></a:xfrm><a:prstGeom prst="{geometry}"><a:avLst/></a:prstGeom><a:solidFill><a:schemeClr val="{fill}"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#
    )
}

fn notes_xml(ns: &str, notes: &[String], color: &str) -> String {
    let paragraphs: String = notes
        .iter()
        .map(|line| paragraph(line, 1200, color, false, "", None))
        .collect();
    let body = text_box(
        2,
        "Notes",
        Some((570000, 4370000, 5700000, 3970000)),
        BODY_PLACEHOLDER,
        &paragraphs,
    );
    format!(
        "<p:notes {ns}><p:cSld><p:spTree>{ROOT_SHAPE}{body}</p:spTree></p:cSld>{COLOR_OVERRIDE}</p:notes>"
    )
}

fn paragraph(
    text: &str,
    size: u32,
    color: &str,
    bold: bool,
    properties: &str,
    font: Option<&str>,
) -> String {
    let weight = u8::from(bold);
    let text = escape(text);
    let font = font.map_or_else(String::new, |name| {
        format!(r#"<a:latin typeface="{name}"/>"#)
    });
    format!(
        r#"<a:p>{properties}<a:r><a:rPr lang="zh-CN" sz="{size}" b="{weight}"><a:solidFill><a:srgbClr val="{color}"/></a:solidFill>{font}<a:ea typeface="{EAST_ASIA_FONT}"/></a:rPr><a:t>{text}</a:t></a:r></a:p>"#
    )
}

fn text_box(
    id: u32,
    name: &str,
    bounds: Option<(u32, u32, u32, u32)>,
    placeholder: &str,
    paragraphs: &str,
) -> String {
    let shape = bounds.map_or_else(String::new, |(x, y, width, height)| {
        format!(r#"<a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{width}" cy="{height}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/>"#)
    });
    let text_box = if placeholder.is_empty() {
        r#" txBox="1""#
    } else {
        ""
    };
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}"/><p:cNvSpPr{text_box}/><p:nvPr>{placeholder}</p:nvPr></p:nvSpPr><p:spPr>{shape}</p:spPr><p:txBody><a:bodyPr wrap="square" lIns="0" tIns="0" rIns="0" bIns="0"><a:normAutofit/></a:bodyPr><a:lstStyle/>{paragraphs}</p:txBody></p:sp>"#
    )
}

fn table_xml(table: &Table, y: u32, total_width: u32, palette: &Palette) -> String {
    let row_height = 515_000;
    let height = row_height * (table.rows.len() as u32 + 1);
    let width = total_width / table.headers.len() as u32;
    // ponytail: give long labels room beside compact values on narrow three-column tables.
    let grid = if total_width < CONTENT_WIDTH
        && table.headers.len() == 3
        && table.rows.iter().any(|row| !line_fits(&row[0], 24, true))
        && std::iter::once(&table.headers)
            .chain(&table.rows)
            .all(|row| row[1..].iter().all(|value| line_fits(value, 20, true)))
    {
        let value_width = total_width * 29 / 100;
        let label_width = total_width - 2 * value_width;
        format!(
            r#"<a:gridCol w="{label_width}"/><a:gridCol w="{value_width}"/><a:gridCol w="{value_width}"/>"#
        )
    } else {
        format!(r#"<a:gridCol w="{width}"/>"#).repeat(table.headers.len())
    };
    let mut xml = format!(
        r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="4" name="Data table"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="{LEFT}" y="{y}"/><a:ext cx="{total_width}" cy="{height}"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"><a:tbl><a:tblPr/><a:tblGrid>{grid}</a:tblGrid>"#
    );
    for (index, row) in std::iter::once(&table.headers)
        .chain(&table.rows)
        .enumerate()
    {
        let header = index == 0;
        let (fill, text) = if header {
            (palette.heading, "FFFFFF")
        } else if index % 2 == 0 {
            (palette.stripe, palette.text)
        } else {
            ("FFFFFF", palette.text)
        };
        let _ = write!(xml, r#"<a:tr h="{row_height}">"#);
        for cell in row {
            let content = paragraph(cell, 1500, text, header, "", None);
            let _ = write!(
                xml,
                r#"<a:tc><a:txBody><a:bodyPr/><a:lstStyle/>{content}</a:txBody><a:tcPr marL="110000" marR="110000" anchor="ctr"><a:solidFill><a:srgbClr val="{fill}"/></a:solidFill></a:tcPr></a:tc>"#
            );
        }
        xml.push_str("</a:tr>");
    }
    xml.push_str("</a:tbl></a:graphicData></a:graphic></p:graphicFrame>");
    xml
}

fn theme_xml(palette: &Palette) -> String {
    let mut colors = String::new();
    let roles = [
        "dk1", "lt1", "dk2", "lt2", "accent1", "accent2", "accent3", "accent4", "accent5",
        "accent6", "hlink", "folHlink",
    ];
    let values = [
        palette.text,
        "FFFFFF",
        palette.cover,
        palette.surface,
        palette.heading,
        palette.highlight,
        palette.stripe,
        palette.cover_panel,
    ]
    .into_iter()
    .chain(palette.extra_accents)
    .chain(palette.links);
    for (name, color) in roles.into_iter().zip(values) {
        let _ = write!(colors, r#"<a:{name}><a:srgbClr val="{color}"/></a:{name}>"#);
    }
    let name = palette.name;
    let title_font = palette.title_font.unwrap_or("Calibri");
    let other_fonts = format!(r#"<a:ea typeface="{EAST_ASIA_FONT}"/><a:cs typeface=""/>"#);
    let fill = r#"<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>"#;
    let fills = fill.repeat(3);
    let lines = [9525, 15875, 22225]
        .map(|width| format!(r#"<a:ln w="{width}">{fill}</a:ln>"#))
        .concat();
    let effects = "<a:effectStyle><a:effectLst/></a:effectStyle>".repeat(3);
    format!(
        r#"<a:theme xmlns:a="{A}" name="{name}"><a:themeElements><a:clrScheme name="{name}">{colors}</a:clrScheme><a:fontScheme name="{name}"><a:majorFont><a:latin typeface="{title_font}"/>{other_fonts}</a:majorFont><a:minorFont><a:latin typeface="Calibri"/>{other_fonts}</a:minorFont></a:fontScheme><a:fmtScheme name="{name}"><a:fillStyleLst>{fills}</a:fillStyleLst><a:lnStyleLst>{lines}</a:lnStyleLst><a:effectStyleLst>{effects}</a:effectStyleLst><a:bgFillStyleLst>{fills}</a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>"#
    )
}

pub(crate) fn preview(source: &str) -> Result<String> {
    let mut text = String::new();
    for (index, slide) in deck(source)?.slides.into_iter().enumerate() {
        let _ = writeln!(text, "第 {} 张 · {}", index + 1, slide.title);
        for bullet in slide.bullets {
            let _ = writeln!(text, "• {bullet}");
        }
        for item in slide.callouts {
            let _ = writeln!(text, "{} · {}", item.label, item.value);
        }
        if let Some(table) = slide.table {
            let _ = writeln!(text, "{}", table.headers.join("\t"));
            for row in table.rows {
                let _ = writeln!(text, "{}", row.join("\t"));
            }
        }
        if let Some(chart) = slide.chart {
            chart.preview(&mut text);
        }
        for note in slide.notes {
            let _ = writeln!(text, "备注 · {note}");
        }
        text.push('\n');
    }
    Ok(text)
}
