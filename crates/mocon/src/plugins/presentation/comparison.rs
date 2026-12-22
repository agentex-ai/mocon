use super::line_fits;
use crate::run::Attachment;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::cmp::Ordering;
use std::collections::BTreeSet;

pub(crate) struct Evidence<'a> {
    file: &'a str,
    prompt: &'a str,
    options: [&'a str; 2],
    context: Vec<&'a str>,
    headers: Vec<&'a str>,
    first_metric: usize,
    rows: Vec<(usize, Vec<&'a str>)>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    metric: String,
    lines: Vec<usize>,
}

#[derive(Default)]
struct ResultCounts {
    left: usize,
    right: usize,
    tied: usize,
}

impl ResultCounts {
    fn add(&mut self, other: Self) {
        self.left += other.left;
        self.right += other.right;
        self.tied += other.tied;
    }

    fn description(&self, options: [&str; 2]) -> String {
        format!(
            "{}较优 {} 项，{}较优 {} 项，持平 {} 项。",
            options[0], self.left, options[1], self.right, self.tied
        )
    }

    fn finding(&self, options: [&str; 2]) -> String {
        match (self.left > 0, self.right > 0) {
            (true, false) => format!("{}在 {} 组占优", options[0], self.left),
            (false, true) => format!("{}在 {} 组占优", options[1], self.right),
            (false, false) => "各组持平".into(),
            (true, true) => "两种方案各有优势".into(),
        }
    }
}

fn cells(line: &str) -> Option<Vec<&str>> {
    // ponytail: cover plain Markdown rows with explicit pipe boundaries. Rich cells stay in the ordinary attachment path.
    let inner = line.trim().strip_prefix('|')?.strip_suffix('|')?;
    (!inner.contains(['\\', '`'])).then(|| inner.split('|').map(str::trim).collect())
}

fn pair(value: &str) -> Option<[&str; 2]> {
    let (left, right) = value.split_once('→')?;
    let pair = [left.trim(), right.trim()];
    (!right.contains('→') && pair.iter().all(|part| !part.is_empty())).then_some(pair)
}

fn options(text: &str) -> Option<[&str; 2]> {
    let mut mappings = text.lines().filter_map(|line| {
        let line = line.trim();
        if let Some(rest) = line
            .strip_prefix("比较方向：")
            .or_else(|| line.strip_prefix("比较方向:"))
        {
            pair(rest.trim_end_matches(['。', '.']))
        } else if let Some((_, rest)) = line.split_once("箭头都是") {
            pair(rest.split('。').next()?)
        } else {
            let rest = line.strip_prefix("箭头表示从")?.split('。').next()?;
            let (left, right) = rest.split_once("切换到")?;
            Some([left.trim(), right.trim()])
        }
    });
    let labels = mappings.next()?;
    (labels[0] != labels[1]
        && labels.iter().all(|label| line_fits(label, 42, false))
        && mappings.all(|other| other == labels))
    .then_some(labels)
}

impl<'a> Evidence<'a> {
    pub(crate) fn read(files: &'a [Attachment], prompt: &'a str) -> Option<Self> {
        let [file] = files else { return None };
        let text = file.text().filter(|text| text.len() <= 8192)?;
        let options = options(text)?;
        let lines: Vec<_> = text.lines().collect();
        let tables = lines.windows(2).enumerate().filter_map(|(start, pair)| {
            let headers = cells(pair[0])?;
            let delimiter = cells(pair[1])?;
            (headers.len() == delimiter.len()
                && (2..=8).contains(&headers.len())
                && delimiter.iter().all(|cell| {
                    let dashes = cell.trim_matches(':');
                    dashes.len() >= 3 && dashes.bytes().all(|b| b == b'-')
                }))
            .then_some((start, headers))
        });
        let mut found = None;
        for (start, headers) in tables {
            let rows: Vec<_> = lines
                .iter()
                .enumerate()
                .skip(start + 2)
                .map_while(|(index, line)| Some((index + 1, cells(line)?)))
                .take(13)
                .collect();
            let Some(first_metric) = rows
                .first()
                .and_then(|(_, first)| first.iter().position(|value| pair(value).is_some()))
            else {
                continue;
            };
            if first_metric == 0
                || first_metric >= headers.len()
                || rows.len() > 12
                || BTreeSet::from_iter(headers.iter()).len() != headers.len()
                || !headers.iter().all(|header| line_fits(header, 42, false))
                || !rows.iter().all(|(_, row)| {
                    row.len() == headers.len()
                        && row[..first_metric]
                            .iter()
                            .all(|text| !text.is_empty() && !text.contains('→'))
                        && line_fits(&row[..first_metric].join(" · "), 42, false)
                        && row[first_metric..]
                            .iter()
                            .all(|value| pair(value).is_some())
                })
            {
                continue;
            }
            if found.is_some() {
                return None;
            }
            let mut context = lines[..start]
                .iter()
                .rev()
                .copied()
                .map(str::trim)
                .filter(|line| {
                    !line.is_empty() && line.len() <= 360 && !line.starts_with(['|', '#'])
                })
                .take(3)
                .collect::<Vec<_>>();
            context.reverse();
            found = Some(Self {
                file: &file.name,
                prompt,
                options,
                context,
                headers,
                first_metric,
                rows,
            });
        }
        found
    }

    fn whole_table(&self) -> bool {
        // ponytail: keep literal metric, group and layout requests on the model's selection path.
        // If scoped requests outgrow these cues, pass an explicit scope in the presentation plan.
        let prompt = self.prompt.to_ascii_lowercase();
        ![
            "只看",
            "只讲",
            "只展示",
            "仅",
            "聚焦",
            "重点看",
            "分别",
            "分开",
            "单独",
            "每页",
            "每张",
            "最后一页",
            "末页",
            "结尾",
            "收尾",
            "按模型",
            "按会话",
            "按条件",
            "封面",
            "图表",
            "柱状图",
            "折线图",
            "饼图",
            "重试",
            "通过",
            "准确率",
            "耗时",
            "延迟",
            "p50",
            "p95",
        ]
        .iter()
        .copied()
        .chain(self.headers[self.first_metric..].iter().copied())
        .chain(
            self.rows
                .iter()
                .flat_map(|(_, row)| row[..self.first_metric].iter().copied()),
        )
        .any(|cue| prompt.contains(&cue.to_ascii_lowercase()))
            && !prompt.split('第').skip(1).any(|text| {
                text.split_once('页').is_some_and(|(number, _)| {
                    !number.is_empty()
                        && number
                            .trim()
                            .chars()
                            .all(|ch| ch.is_ascii_digit() || "一二三四五六七八九十".contains(ch))
                })
            })
    }

    fn ordered_metrics(&self) -> Vec<usize> {
        let mut metrics = (self.first_metric..self.headers.len()).collect::<Vec<_>>();
        // ponytail: put outcome, typical latency and rework first. Other measures retain source order.
        metrics.sort_by_key(|&metric| match self.headers[metric] {
            "最终通过" | "最终通过率" | "通过率" | "准确率" => 0,
            "P50 耗时" | "耗时" => 1,
            "触发重试的任务" | "重试次数" => 2,
            _ => 3,
        });
        metrics
    }

    fn group_overview(&self, slides: &mut [Value], counts: &ResultCounts) -> bool {
        let metrics = self.ordered_metrics();
        let decision =
            slides.len() > 1 && (self.prompt.contains("选型") || slides.len() == metrics.len() + 1);
        let data_pages = slides.len() - usize::from(decision);
        if data_pages == 0
            || data_pages > metrics.len()
            || self.rows.len() > 5
            || !slides.iter().all(Value::is_object)
        {
            return false;
        }
        let (data, ending) = slides.split_at_mut(data_pages);
        let lines = self.rows.iter().map(|(line, _)| *line).collect::<Vec<_>>();
        for (slide, metric) in data.iter_mut().zip(metrics) {
            *slide = json!({"comparison":{"metric":self.headers[metric],"lines":lines}});
        }
        if let [last] = ending {
            let candidate = self.preferred_option(counts);
            let title = candidate.map_or_else(
                || "按指标取舍，先用目标请求复测".to_owned(),
                |option| format!("优先用{option}试跑同类任务"),
            );
            let mut notes = vec![format!("数据来源：附件「{}」。", self.file)];
            notes.extend(
                self.context
                    .iter()
                    .filter(|line| line_fits(line, 768, false))
                    .map(|line| (*line).to_owned()),
            );
            *last = json!({
                "title":title,
                "bullets":["按模型和使用条件分别复测。","同时核对成功结果、耗时和重试，再决定是否扩大范围。"],
                "notes":notes
            });
        }
        true
    }

    pub(crate) fn context(&self) -> Value {
        let rows: Vec<_> = self
            .rows
            .iter()
            .map(|(line, cells)| {
                let measures: Vec<_> = cells[self.first_metric..]
                    .iter()
                    .map(|value| aligned(value))
                    .collect();
                json!({"line":line,"group":cells[..self.first_metric].join(" · "),"pairs":measures})
            })
            .collect();
        json!({"source":self.file,"options":self.options,"metrics":self.headers[self.first_metric..],"rows":rows,"source_context":self.context,"verified_summary":self.summary()})
    }

    pub(crate) fn schema(&self) -> Value {
        json!({
            "type":"object","additionalProperties":false,"required":["metric","lines"],
            "description":"用原文指标和行号选证据数据。至少一页填写。",
            "properties":{
                "metric":{"type":"string","enum":self.headers[self.first_metric..]},
                "lines":{"type":"array","minItems":1,"maxItems":5,"items":{"type":"integer"}}
            }
        })
    }

    pub(crate) fn summary(&self) -> Option<String> {
        let (_, total) = self.verdict()?;
        let lead = *self.ordered_metrics().first()?;
        let result = self.counts(lead, self.rows.iter().map(|(_, row)| aligned(row[lead])))?;
        Some(format!(
            "{} · {}。{} 结论限于附件所列指标和条件。{}",
            self.headers[lead],
            result.finding(self.options),
            if total.left > 0 && total.right > 0 {
                "其他指标上存在取舍。"
            } else {
                ""
            },
            self.recommendation(&total).unwrap_or_default()
        ))
    }

    fn preferred_option(&self, counts: &ResultCounts) -> Option<&str> {
        match (counts.left > 0, counts.right > 0) {
            (true, false) => Some(self.options[0]),
            (false, true) => Some(self.options[1]),
            _ => None,
        }
    }

    fn recommendation(&self, counts: &ResultCounts) -> Option<String> {
        if !self.prompt.contains("选型") {
            return None;
        }
        let option = self.preferred_option(counts)?;
        Some(format!(
            "同类任务可优先试用{option}，扩围前用目标请求复测。"
        ))
    }

    fn verdict(&self) -> Option<(String, ResultCounts)> {
        if !self.whole_table() {
            return None;
        }
        let mut total = ResultCounts::default();
        for column in self.first_metric..self.headers.len() {
            total.add(self.counts(
                column,
                self.rows.iter().map(|(_, row)| aligned(row[column])),
            )?);
        }
        let decision = match (total.left > 0, total.right > 0) {
            (true, false) => format!("{}在本轮占优", self.options[0]),
            (false, true) => format!("{}在本轮占优", self.options[1]),
            (false, false) => "已测指标全部持平".into(),
            (true, true) => "两种方案在已测指标上各有优势".into(),
        };
        Some((decision, total))
    }

    fn counts(
        &self,
        metric: usize,
        pairs: impl IntoIterator<Item = [String; 2]>,
    ) -> Option<ResultCounts> {
        // ponytail: infer direction only for named metrics with a clear meaning and matching units throughout.
        let higher_is_better = match self.headers[metric] {
            "首轮通过" | "最终通过" | "首轮通过率" | "最终通过率" | "通过率" | "准确率" => {
                true
            }
            "耗时" | "P50 耗时" | "P95 耗时" | "触发重试的任务" | "重试次数" => {
                false
            }
            _ => return None,
        };
        let mut counts = ResultCounts::default();
        for [left, right] in pairs {
            let (left, left_unit) = number_unit(&left)?;
            let (right, right_unit) = number_unit(&right)?;
            if left_unit != right_unit {
                return None;
            }
            let cmp = left.partial_cmp(&right)?;
            match if higher_is_better { cmp } else { cmp.reverse() } {
                Ordering::Greater => counts.left += 1,
                Ordering::Less => counts.right += 1,
                Ordering::Equal => counts.tied += 1,
            }
        }
        Some(counts)
    }

    pub(crate) fn materialize(&self, args: &Value) -> Result<Value> {
        let mut materialized = args.clone();
        let verdict = self.verdict();
        let slides = materialized["slides"]
            .as_array_mut()
            .context("演示内容须为 slides 数组")?;
        let grouped = verdict
            .as_ref()
            .is_some_and(|(_, counts)| self.group_overview(slides, counts));
        let mut used = false;
        for (index, slide) in slides.iter_mut().enumerate() {
            let object = slide.as_object_mut().context("幻灯片须为对象")?;
            let Some(selection) = object.remove("comparison") else {
                if index == 0
                    && let Some((title, total)) = &verdict
                {
                    let mut notes = vec![
                        total.description(self.options),
                        format!(
                            "数据来源：附件「{}」，比较范围涵盖已解析的全部数据行。",
                            self.file
                        ),
                    ];
                    notes.extend(
                        self.context
                            .iter()
                            .copied()
                            .filter(|line| line_fits(line, 768, false))
                            .map(str::to_owned),
                    );
                    let subtitle = self
                        .recommendation(total)
                        .unwrap_or_else(|| "比较范围限于附件所列指标和条件。".into());
                    *slide = json!({
                        "title":title,
                        "bullets":[subtitle],
                        "notes":notes
                    });
                }
                continue;
            };
            ensure!(
                verdict.is_some()
                    || (!object.contains_key("table") && !object.contains_key("chart")),
                "comparison 请单独成页，宿主会从原文写入数据"
            );
            let selection: Selection =
                serde_json::from_value(selection).context("对照资料引用无效")?;
            let metric = self
                .headers
                .iter()
                .enumerate()
                .skip(self.first_metric)
                .find_map(|(index, &label)| (label == selection.metric).then_some(index))
                .with_context(|| {
                    format!(
                        "对照指标须从这些名称中原样选一个：{}",
                        self.headers[self.first_metric..].join("、")
                    )
                })?;
            ensure!(
                (1..=5).contains(&selection.lines.len())
                    && BTreeSet::from_iter(&selection.lines).len() == selection.lines.len(),
                "请选择 1–5 个不重复的资料行号"
            );
            let rows = selection
                .lines
                .iter()
                .map(|line| {
                    let (_, columns) = self
                        .rows
                        .iter()
                        .find(|(source, _)| source == line)
                        .context("对照行号须引用当前附件中的数据行")?;
                    let [left, right] = aligned(columns[metric]);
                    Ok([columns[..self.first_metric].join(" · "), left, right])
                })
                .collect::<Result<Vec<_>>>()?;
            let label = self.headers[metric];
            let table = json!({"headers":[label,self.options[0],self.options[1]],"rows":rows});
            let lines = selection
                .lines
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join("、");
            let note = format!(
                "数据来源：附件「{}」第 {lines} 行，指标「{}」。",
                self.file, label
            );
            if let Some(counts) = verdict.as_ref().and_then(|_| {
                self.counts(
                    metric,
                    rows.iter()
                        .map(|[_, left, right]| [left.clone(), right.clone()]),
                )
            }) {
                let finding = counts.finding(self.options);
                let chart = grouped
                    .then(|| comparison_chart(&rows, self.options))
                    .flatten();
                let display_label = if chart
                    .as_ref()
                    .is_some_and(|(chart, _)| chart["percentage"] == true)
                    && matches!(label, "最终通过" | "首轮通过")
                {
                    format!("{label}率")
                } else {
                    label.to_owned()
                };
                let mut title = format!("{display_label} · {finding}");
                if !line_fits(&title, 72, false) {
                    title = format!("{display_label}对照");
                }
                *slide = if let Some((chart, basis)) = chart {
                    let mut notes = vec![note, counts.description(self.options)];
                    notes.extend(rows.iter().map(|[group, left, right]| {
                        format!(
                            "{group}，{} {left}，{} {right}。",
                            self.options[0], self.options[1]
                        )
                    }));
                    json!({"title":title,"bullets":basis.into_iter().collect::<Vec<_>>(),"chart":chart,"notes":notes})
                } else {
                    json!({"title":title,"table":table,"notes":[note,counts.description(self.options)]})
                };
            } else {
                object.insert("table".into(), table);
                let notes = object.entry("notes").or_insert_with(|| json!([]));
                let notes = notes.as_array_mut().context("演讲备注须为数组")?;
                ensure!(notes.len() < 12, "请给宿主生成的出处保留一条演讲备注");
                notes.push(json!(note));
            }
            used = true;
        }
        ensure!(
            used,
            "请至少用一个 comparison 页引用本轮对照资料，由宿主填写原值"
        );
        Ok(materialized)
    }
}

fn comparison_chart(rows: &[[String; 3]], options: [&str; 2]) -> Option<(Value, Option<String>)> {
    if !rows.iter().all(|row| line_fits(&row[0], 32, false))
        || !options.iter().all(|option| line_fits(option, 28, false))
    {
        return None;
    }
    let (_, unit) = number_unit(&rows.first()?[1])?;
    // ponytail: divide exact shared denominators and keep mixed units as source tables.
    let (divisor, percentage, basis) = match unit {
        "%" => (100.0, true, None),
        "" => (1.0, false, None),
        "秒" | "ms" | "s" | "分钟" | "小时" | "条" | "元" => {
            (1.0, false, Some(format!("单位为 {unit}。")))
        }
        fraction => {
            let denominator = fraction.strip_prefix('/')?.trim().parse::<u64>().ok()?;
            if denominator == 0 {
                return None;
            }
            (
                denominator as f64,
                true,
                Some(format!("各组分母为 {denominator}，柱高为百分比。")),
            )
        }
    };
    let mut categories = Vec::with_capacity(rows.len());
    let mut series = [
        Vec::with_capacity(rows.len()),
        Vec::with_capacity(rows.len()),
    ];
    for [category, left, right] in rows {
        categories.push(category);
        for (value, values) in [left, right].into_iter().zip(&mut series) {
            let (number, value_unit) = number_unit(value)?;
            if value_unit != unit {
                return None;
            }
            values.push(if !percentage && number.fract() == 0.0 {
                json!(number as u64)
            } else {
                json!(number / divisor)
            });
        }
    }
    Some((
        json!({"kind":"column","percentage":percentage,"categories":categories,"series":[
            {"name":options[0],"values":series[0]},
            {"name":options[1],"values":series[1]}
        ]}),
        basis,
    ))
}

fn number_unit(value: &str) -> Option<(f64, &str)> {
    let boundary = value
        .find(|ch: char| !ch.is_ascii_digit() && !matches!(ch, '.' | '+' | '-'))
        .unwrap_or(value.len());
    let number = value[..boundary].parse::<f64>().ok()?;
    let unit = value[boundary..].trim();
    let max = if let Some(part) = unit.strip_prefix('/') {
        let denominator = part.trim().parse::<u64>().ok()?;
        (denominator > 0).then_some(denominator as f64)?
    } else if unit == "%" {
        100.0
    } else {
        1e12
    };
    (number.is_finite() && (0.0..=max).contains(&number)).then_some((number, unit))
}

fn aligned(value: &str) -> [String; 2] {
    let [left, right] = pair(value).expect("comparison rows were already checked");
    let boundary = right.find(|ch: char| !ch.is_ascii_digit() && !matches!(ch, '.' | '+' | '-'));
    let suffix = boundary
        .filter(|&end| right[..end].parse::<f64>().is_ok() && left.parse::<f64>().is_ok())
        .map_or("", |end| &right[end..]);
    let unit = suffix.trim();
    let shared = matches!(
        unit,
        "秒" | "ms" | "s" | "%" | "分钟" | "小时" | "条" | "元"
    ) || unit.strip_prefix('/').is_some_and(|denominator| {
        denominator
            .trim()
            .parse::<u64>()
            .is_ok_and(|value| value > 0)
    });
    [
        if shared {
            format!("{left}{suffix}")
        } else {
            left.to_owned()
        },
        right.to_owned(),
    ]
}

#[test]
fn comparison_binds_options_values_and_original_lines() -> Result<()> {
    const TEXT: &str = "比较方向：多字段 → 单字符串\n\n| 模型 | 条件 | 通过 | P50 |\n| --- | --- | --- | --- |\n| 小模型 | 有历史 | 7 → 15 / 20 | 5.585 → 3.376 秒 |\n| 小模型 | 无历史 | 17 → 17 / 20 | 10 ms → 0.01 s |";
    let files = [Attachment::from_bytes(
        "实测.md".into(),
        TEXT.as_bytes().to_vec(),
    )?];
    let data = Evidence::read(&files, "").context("对照表应可识别")?;
    assert_eq!(data.context()["options"], json!(["多字段", "单字符串"]));
    let draft = |metric, lines| json!({"slides":[{"title":"原值回读","comparison":{"metric":metric,"lines":lines}}]});
    let slides = &data.materialize(&draft("通过", vec![5, 6]))?["slides"];
    assert_eq!(
        slides[0]["table"],
        json!({"headers":["通过","多字段","单字符串"],"rows":[["小模型 · 有历史","7 / 20","15 / 20"],["小模型 · 无历史","17 / 20","17 / 20"]]})
    );
    assert!(
        slides[0]["notes"][0]
            .as_str()
            .unwrap()
            .contains("第 5、6 行")
    );
    assert_eq!(
        data.materialize(&draft("P50", vec![5, 6]))?["slides"][0]["table"]["rows"],
        json!([
            ["小模型 · 有历史", "5.585 秒", "3.376 秒"],
            ["小模型 · 无历史", "10 ms", "0.01 s"]
        ])
    );
    assert!(data.materialize(&draft("通过", vec![4])).is_err());
    assert!(data.materialize(&draft("P95", vec![5])).is_err());
    let without_direction = [Attachment::from_bytes(
        "实测.md".into(),
        TEXT.split_once('\n').unwrap().1.as_bytes().to_vec(),
    )?];
    assert!(Evidence::read(&without_direction, "").is_none());
    let benchmark = TEXT
        .replace("| 通过 | P50 |", "| 最终通过 | P50 耗时 |")
        .replace("10 ms → 0.01 s", "0.01 秒 → 0.01 秒");
    let benchmark = [Attachment::from_bytes(
        "结果.md".into(),
        benchmark.into_bytes(),
    )?];
    let data =
        Evidence::read(&benchmark, "对比附件，给产品团队选型建议").context("测试表应可识别")?;
    let summary = data.summary().context("明确可比指标应有结论")?;
    assert!(summary.contains("最终通过 · 单字符串在 1 组占优"));
    let input = json!({"slides":[
        {"title":"多字段胜出"},
        {"title":"多字段胜出","notes":["多字段更准确"],"table":{"rows":[]},"comparison":{"metric":"最终通过","lines":[5]}},
        {"title":"多字段胜出","comparison":{"metric":"最终通过","lines":[6]}}
    ]});
    let materialized = data.materialize(&input)?;
    let slides = &materialized["slides"];
    assert_eq!(slides[0]["title"], "最终通过率 · 单字符串在 1 组占优");
    assert_eq!(slides[0]["bullets"][0], "各组分母为 20，柱高为百分比。");
    assert_eq!(slides[0]["chart"]["percentage"], true);
    assert_eq!(
        slides[0]["chart"]["series"][0]["values"],
        json!([0.35, 0.85])
    );
    assert_eq!(
        slides[0]["chart"]["series"][1]["values"],
        json!([0.75, 0.85])
    );
    assert_eq!(
        slides[1]["chart"]["series"][0]["values"],
        json!([5.585, 0.01])
    );
    assert_eq!(slides[2]["title"], "优先用单字符串试跑同类任务");
    let pptx = super::build(&super::source(&materialized)?)?;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(pptx))?;
    use std::io::Read as _;
    let mut chart = String::new();
    archive
        .by_name("ppt/charts/chart1.xml")?
        .read_to_string(&mut chart)?;
    assert!(
        chart.contains("<c:formatCode>0%</c:formatCode>") && chart.contains("<c:max val=\"1\"/>")
    );
    assert!(archive.by_name("ppt/charts/data/chart1.xlsx").is_ok());
    assert!(
        comparison_chart(
            &[["同样输入".into(), "10 ms".into(), "0.01 s".into()]],
            ["甲", "乙"]
        )
        .is_none()
    );
    let mut text_summary = input.clone();
    text_summary["slides"][2] = json!({"title":"总结","bullets":["建议验证"]});
    assert_eq!(data.materialize(&text_summary)?["slides"], *slides);
    assert!(
        !slides.to_string().contains("多字段胜出") && !slides.to_string().contains("多字段更准确")
    );
    let scoped = Evidence::read(&benchmark, "分别对比有历史和无历史的最终通过").unwrap();
    let rows = &scoped.materialize(&json!({"slides":[
        {"title":"有历史","comparison":{"metric":"最终通过","lines":[5]}},
        {"title":"无历史","comparison":{"metric":"最终通过","lines":[6]}}
    ]}))?["slides"];
    assert!(scoped.summary().is_none());
    assert_eq!(
        rows[0]["table"]["rows"],
        json!([["小模型 · 有历史", "7 / 20", "15 / 20"]])
    );
    assert_eq!(
        rows[1]["table"]["rows"],
        json!([["小模型 · 无历史", "17 / 20", "17 / 20"]])
    );
    let tradeoff = "比较方向：甲 → 乙\n\n| 条件 | 最终通过 | P50 耗时 |\n| --- | --- | --- |\n| 同样输入 | 4 → 8 / 10 | 2 → 5 秒 |";
    let tradeoff = [Attachment::from_bytes(
        "取舍.md".into(),
        tradeoff.as_bytes().to_vec(),
    )?];
    let data = Evidence::read(&tradeoff, "").context("取舍表应可识别")?;
    assert!(data.summary().unwrap().contains("其他指标上存在取舍"));
    Ok(())
}
