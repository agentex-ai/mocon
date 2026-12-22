use super::{A, R, line_fits};
use crate::plugins::workbook;
use anyhow::{Context, Result, ensure};
use quick_xml::escape::escape;
use serde::Deserialize;
use serde_json::{Number, Value, json};
use std::fmt::Write as _;

pub(super) const NAMESPACE: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
const MAX_SERIES: usize = 4;
const SHEET: &str = "Data";
const CATEGORY_AXIS: u32 = 48650112;
const VALUE_AXIS: u32 = 48672768;
const AXIS_TEXT: &str = r#"<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1100"><a:solidFill><a:srgbClr val="475569"/></a:solidFill></a:defRPr></a:pPr></a:p></c:txPr>"#;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Chart {
    kind: Kind,
    categories: Vec<String>,
    series: Vec<Series>,
    #[serde(default)]
    percentage: bool,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Column,
    Line,
    Pie,
    Doughnut,
}

impl Kind {
    fn circular(self) -> bool {
        matches!(self, Self::Pie | Self::Doughnut)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Series {
    name: String,
    values: Vec<Number>,
}

pub(super) fn schema() -> Value {
    json!({"type":"object","additionalProperties":false,"required":["kind","categories","series"],"properties":{
        "kind":{"type":"string","enum":["column","line","pie","doughnut"],"description":"饼图用一个非负系列，圆环图用每组至少有一个正值的非负系列。"},
        "percentage":{"type":"boolean","description":"百分比柱状图用 true，并按 0 到 1 的比例提交原值。"},
        "categories":{"type":"array","minItems":1,"maxItems":12,"items":{"type":"string"}},
        "series":{"type":"array","minItems":1,"maxItems":MAX_SERIES,"items":{"type":"object",
            "additionalProperties":false,"required":["name","values"],"properties":{
                "name":{"type":"string"},
                "values":{"type":"array","items":{"type":"number"},"description":"每个分类对应一个数值，顺序与 categories 相同。"}
            }
        }}
    }})
}

impl Chart {
    pub(super) fn validate(&self, slide: usize) -> Result<()> {
        let category_width = if matches!(self.kind, Kind::Column) && self.categories.len() <= 5 {
            32
        } else {
            24
        };
        ensure!(
            (1..=12).contains(&self.categories.len())
                && self
                    .categories
                    .iter()
                    .all(|label| line_fits(label, category_width, false)),
            "第 {slide} 张图表须有 1–12 个简短分类"
        );
        ensure!(
            (1..=MAX_SERIES).contains(&self.series.len())
                && self.series.iter().all(|series| {
                    line_fits(&series.name, 28, false)
                        && series.values.len() == self.categories.len()
                }),
            "第 {slide} 张图表须有 1–4 个简短命名的系列，每个分类要有一个对应数值"
        );
        if matches!(self.kind, Kind::Pie) {
            ensure!(self.series.len() == 1, "第 {slide} 张饼图需要一个系列");
        }
        if self.percentage {
            ensure!(
                matches!(self.kind, Kind::Column)
                    && self
                        .values()
                        .all(|value| value.as_f64().is_some_and(|n| (0.0..=1.0).contains(&n))),
                "第 {slide} 张百分比柱状图须使用 0 到 1 的比例"
            );
        }
        if self.kind.circular() {
            ensure!(
                self.series.iter().all(|series| {
                    series
                        .values
                        .iter()
                        .all(|value| value.as_f64().is_some_and(|number| number >= 0.0))
                        && series
                            .values
                            .iter()
                            .any(|value| value.as_f64().is_some_and(|number| number > 0.0))
                }),
                "第 {slide} 张占比图的数值须为非负数，且每个系列至少有一个正值"
            );
        }
        workbook::validate(&self.workbook_source().to_string())
            .with_context(|| format!("第 {slide} 张图表的名称或数值无法写入工作簿"))
    }

    fn workbook_source(&self) -> Value {
        // There are at most four series, so one of these distinct names is free.
        let category = ["分类", "类别", "横轴", "项目", "分组"]
            .into_iter()
            .find(|name| self.series.iter().all(|series| series.name.trim() != *name))
            .expect("a chart has at most four series");
        let headers: Vec<_> = std::iter::once(category)
            .chain(self.series.iter().map(|series| series.name.as_str()))
            .collect();
        let rows: Vec<Vec<_>> = self
            .categories
            .iter()
            .enumerate()
            .map(|(index, label)| {
                std::iter::once(json!(label))
                    .chain(self.series.iter().map(|series| json!(series.values[index])))
                    .collect()
            })
            .collect();
        json!([{"name":SHEET,"headers":headers,"rows":rows}])
    }

    pub(super) fn workbook(&self) -> Result<Vec<u8>> {
        workbook::build(&self.workbook_source().to_string())
    }

    fn values(&self) -> impl Iterator<Item = &Number> {
        self.series.iter().flat_map(|series| &series.values)
    }

    fn number_format(&self) -> &str {
        if !self.percentage {
            return "General";
        }
        if self.values().filter_map(Number::as_f64).all(|value| {
            let percent = value * 100.0;
            (percent - percent.round()).abs() < 1e-8
        }) {
            "0%"
        } else {
            "0.0%"
        }
    }

    pub(super) fn preview(&self, text: &mut String) {
        text.push_str("分类");
        for series in &self.series {
            let _ = write!(text, "\t{}", series.name);
        }
        text.push('\n');
        for (index, label) in self.categories.iter().enumerate() {
            text.push_str(label);
            for series in &self.series {
                let _ = write!(text, "\t{}", series.values[index]);
            }
            text.push('\n');
        }
    }

    pub(super) fn xml(&self, colors: &[&str; 12]) -> String {
        let (plot, options, details) = match self.kind {
            Kind::Column => (
                "barChart",
                r#"<c:barDir val="col"/><c:grouping val="clustered"/>"#,
                r#"<c:gapWidth val="84"/><c:overlap val="0"/>"#,
            ),
            Kind::Line => (
                "lineChart",
                r#"<c:grouping val="standard"/>"#,
                r#"<c:marker val="1"/><c:smooth val="0"/>"#,
            ),
            Kind::Pie => ("pieChart", "", r#"<c:firstSliceAng val="0"/>"#),
            Kind::Doughnut => (
                "doughnutChart",
                "",
                r#"<c:firstSliceAng val="0"/><c:holeSize val="50"/>"#,
            ),
        };
        let circular = self.kind.circular();
        let vary = u8::from(circular);
        let mut xml = format!(
            r#"<c:chartSpace xmlns:c="{NAMESPACE}" xmlns:a="{A}" xmlns:r="{R}"><c:lang val="zh-CN"/><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:{plot}>{options}<c:varyColors val="{vary}"/>"#
        );
        let end = self.categories.len() + 1;
        let categories = string_reference(&format!("{SHEET}!$A$2:$A${end}"), &self.categories);
        let mut points = String::new();
        if circular {
            for (index, color) in colors.iter().take(self.categories.len()).enumerate() {
                let _ = write!(
                    points,
                    r#"<c:dPt><c:idx val="{index}"/><c:spPr><a:solidFill><a:srgbClr val="{color}"/></a:solidFill></c:spPr></c:dPt>"#
                );
            }
        }
        for (index, series) in self.series.iter().enumerate() {
            let column = char::from(b'B' + index as u8);
            let color = colors[index];
            let name = string_reference(
                &format!("{SHEET}!${column}$1"),
                std::slice::from_ref(&series.name),
            );
            let values = number_reference(
                &format!("{SHEET}!${column}$2:${column}${end}"),
                &series.values,
                self.number_format(),
            );
            let (style, marker, extra) = match self.kind {
                Kind::Column => (
                    format!(
                        r#"<c:spPr><a:solidFill><a:srgbClr val="{color}"/></a:solidFill></c:spPr>"#
                    ),
                    "".into(),
                    "",
                ),
                Kind::Line => (
                    format!(
                        r#"<c:spPr><a:ln w="28575"><a:solidFill><a:srgbClr val="{color}"/></a:solidFill></a:ln></c:spPr>"#
                    ),
                    format!(
                        r#"<c:marker><c:symbol val="circle"/><c:size val="5"/><c:spPr><a:solidFill><a:srgbClr val="{color}"/></a:solidFill><a:ln><a:noFill/></a:ln></c:spPr></c:marker>"#
                    ),
                    r#"<c:smooth val="0"/>"#,
                ),
                Kind::Pie | Kind::Doughnut => (String::new(), String::new(), ""),
            };
            let _ = write!(
                xml,
                r#"<c:ser><c:idx val="{index}"/><c:order val="{index}"/><c:tx>{name}</c:tx>{style}{marker}{points}<c:cat>{categories}</c:cat><c:val>{values}</c:val>{extra}</c:ser>"#
            );
        }
        if matches!(self.kind, Kind::Column)
            && self.categories.len() * self.series.len() <= if self.percentage { 10 } else { 8 }
            && (self.percentage || self.values().all(|value| value.to_string().len() <= 6))
        {
            let format = self.number_format();
            let _ = write!(
                xml,
                r#"<c:dLbls><c:numFmt formatCode="{format}" sourceLinked="0"/><c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1350" b="1"><a:solidFill><a:srgbClr val="182C41"/></a:solidFill></a:defRPr></a:pPr></a:p></c:txPr><c:dLblPos val="outEnd"/><c:showLegendKey val="0"/><c:showVal val="1"/><c:showCatName val="0"/><c:showSerName val="0"/><c:showPercent val="0"/><c:showBubbleSize val="0"/></c:dLbls>"#
            );
        }
        xml.push_str(details);
        if !circular {
            let _ = write!(
                xml,
                r#"<c:axId val="{CATEGORY_AXIS}"/><c:axId val="{VALUE_AXIS}"/>"#
            );
        }
        let _ = write!(xml, "</c:{plot}>");
        if !circular {
            self.axes(&mut xml);
        }
        xml.push_str(r#"</c:plotArea><c:legend><c:legendPos val="b"/><c:overlay val="0"/></c:legend><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart><c:spPr><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill><a:ln><a:noFill/></a:ln></c:spPr><c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="1100"/></a:pPr></a:p></c:txPr><c:externalData r:id="rId1"><c:autoUpdate val="0"/></c:externalData></c:chartSpace>"#);
        xml
    }

    fn axes(&self, xml: &mut String) {
        let _ = write!(
            xml,
            r#"<c:catAx><c:axId val="{CATEGORY_AXIS}"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:tickLblPos val="nextTo"/>{AXIS_TEXT}<c:crossAx val="{VALUE_AXIS}"/><c:crosses val="autoZero"/><c:auto val="1"/><c:lblAlgn val="ctr"/><c:lblOffset val="100"/></c:catAx>"#
        );
        let between = if matches!(self.kind, Kind::Column) {
            "between"
        } else {
            "midCat"
        };
        let (format, bounds, tick) = if self.percentage {
            (
                "0%",
                r#"<c:max val="1"/><c:min val="0"/>"#,
                r#"<c:majorUnit val="0.25"/>"#,
            )
        } else {
            ("General", "", "")
        };
        let _ = write!(
            xml,
            r#"<c:valAx><c:axId val="{VALUE_AXIS}"/><c:scaling><c:orientation val="minMax"/>{bounds}</c:scaling><c:delete val="0"/><c:axPos val="l"/><c:majorGridlines><c:spPr><a:ln w="6350"><a:solidFill><a:srgbClr val="DAE3EC"/></a:solidFill></a:ln></c:spPr></c:majorGridlines><c:numFmt formatCode="{format}" sourceLinked="0"/><c:tickLblPos val="nextTo"/>{AXIS_TEXT}<c:crossAx val="{CATEGORY_AXIS}"/><c:crosses val="autoZero"/><c:crossBetween val="{between}"/>{tick}</c:valAx>"#
        );
    }
}

fn string_reference(formula: &str, values: &[String]) -> String {
    // ponytail: cache values for the preview while the relationship supplies the workbook to editors.
    let mut xml = format!(
        r#"<c:strRef><c:f>{formula}</c:f><c:strCache><c:ptCount val="{}"/>"#,
        values.len()
    );
    for (index, value) in values.iter().enumerate() {
        let _ = write!(
            xml,
            r#"<c:pt idx="{index}"><c:v>{}</c:v></c:pt>"#,
            escape(value)
        );
    }
    xml.push_str("</c:strCache></c:strRef>");
    xml
}

fn number_reference(formula: &str, values: &[Number], format: &str) -> String {
    let mut xml = format!(
        r#"<c:numRef><c:f>{formula}</c:f><c:numCache><c:formatCode>{format}</c:formatCode><c:ptCount val="{}"/>"#,
        values.len()
    );
    for (index, value) in values.iter().enumerate() {
        let _ = write!(xml, r#"<c:pt idx="{index}"><c:v>{value}</c:v></c:pt>"#);
    }
    xml.push_str("</c:numCache></c:numRef>");
    xml
}
