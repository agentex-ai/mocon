use crate::run::Attachment;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
};

pub const PROMPT: &str = "按料号对比两份报价";
pub const FIELDS: [&str; 4] = ["料号", "单价", "起订量", "交期"];
pub const MISSING: &str = "待确认";
pub const ATTACHMENTS: &str = "请附加两份非空的文本报价。";

#[derive(Clone, Deserialize, Serialize)]
pub struct Comparison {
    pub sources: [Source; 2],
    pub rows: Vec<Row>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acceptance: Option<Acceptance>,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Acceptance {
    verified: usize,
    missing: usize,
    coverage: [bool; 2],
}

impl Acceptance {
    pub fn summary(&self) -> String {
        let coverage = self
            .coverage
            .map(|verified| if verified { "已核对" } else { "待确认" });
        format!(
            "已核对 {} 处原文引用 · {} 处字段待确认 · 料号覆盖：附件 1 {}，附件 2 {}",
            self.verified, self.missing, coverage[0], coverage[1]
        )
    }
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Source {
    pub name: String,
    pub lines: BTreeMap<usize, String>,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Reference {
    pub value: String,
    pub line: usize,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Row {
    pub part: String,
    pub fields: [Pair; 4],
}

pub type Pair = [Option<Reference>; 2];

pub fn status(pair: &Pair) -> &'static str {
    match pair {
        [Some(left), Some(right)] if left.value == right.value => "一致",
        [Some(_), Some(_)] => "有差异",
        _ => MISSING,
    }
}

pub fn text_sources(attachments: &[Attachment]) -> Result<[&str; 2]> {
    let [left, right] = attachments else {
        anyhow::bail!("{ATTACHMENTS}");
    };
    let [Some(left), Some(right)] = [left.text(), right.text()] else {
        anyhow::bail!("{ATTACHMENTS}");
    };
    ensure!(
        !left.trim().is_empty() && !right.trim().is_empty(),
        "{ATTACHMENTS}"
    );
    Ok([left, right])
}

pub fn schema() -> Value {
    let reference = json!({
        "type": "object",
        "properties": {
            "value": {"type": "string", "description": "逐字引用的字段值，保留连续的单位和币种"},
            "line": {"type": "integer", "minimum": 1, "description": "附件原文中的行号"}
        },
        "required": ["value", "line"],
        "additionalProperties": false
    });
    let mut optional = reference.clone();
    optional["type"] = json!(["object", "null"]);
    json!({
        "quotes": {
            "type": "array",
            "items": {
                "type": "object",
                "properties": {
                    "attachment": {"type": "integer", "enum": [1, 2]},
                    "part": reference,
                    "unit_price": optional,
                    "moq": optional,
                    "lead_time": optional
                },
                "required": ["attachment", "part"],
                "additionalProperties": false
            }
        }
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct QuotedPart {
    attachment: usize,
    part: Reference,
    unit_price: Option<Reference>,
    moq: Option<Reference>,
    lead_time: Option<Reference>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Submission {
    quotes: Vec<QuotedPart>,
}

impl Comparison {
    pub fn from_quotes(attachments: &[Attachment], args: Value) -> Result<Self> {
        let texts = text_sources(attachments)?;
        let tables = texts.map(quote_table);
        let Submission { mut quotes } = serde_json::from_value(args).context("报价数据格式无效")?;
        ensure!(!quotes.is_empty(), "请至少提交一个有原文出处的料号");
        ensure!(
            quotes
                .iter()
                .all(|quote| (1..=2).contains(&quote.attachment)),
            "报价附件编号须为 1 或 2"
        );
        let mut sources = std::array::from_fn(|index| Source {
            name: attachments[index].name.clone(),
            lines: BTreeMap::new(),
        });
        let mut rows = BTreeMap::new();
        quotes.sort_by_key(|quote| (quote.attachment, quote.part.line));
        let mut quotes = quotes.into_iter().peekable();
        let texts = texts.map(|text| text.lines().collect::<Vec<_>>());
        while let Some(quote) = quotes.next() {
            let side = quote.attachment - 1;
            let lines = &texts[side];
            let source = &mut sources[side];
            let first = quote.part.line;
            let end = quotes
                .peek()
                .filter(|next| next.attachment == quote.attachment)
                .map_or(lines.len() + 1, |next| next.part.line);
            let part = quote.part.value.trim().to_owned();
            let row: &mut Row = rows.entry(part.clone()).or_insert_with(|| Row {
                part,
                fields: Default::default(),
            });
            ensure!(
                row.fields[0][side].is_none(),
                "附件 {} 重复提交料号「{}」，请确认每个料号使用哪条报价",
                quote.attachment,
                row.part
            );
            // ponytail: evidence uses single source lines and exact SKU strings. Add
            // spans and explicit SKU mapping for multi-line fields or supplier aliases.
            for (index, ((field, pair), reference)) in FIELDS
                .into_iter()
                .zip(&mut row.fields)
                .zip([
                    Some(quote.part),
                    quote.unit_price,
                    quote.moq,
                    quote.lead_time,
                ])
                .enumerate()
            {
                if let Some(table) = &tables[side] {
                    let cell = table.columns[index]
                        .and_then(|column| {
                            first
                                .checked_sub(1)
                                .and_then(|line| lines.get(line))
                                .and_then(|line| line.split('\t').nth(column))
                        })
                        .map(str::trim)
                        .filter(|cell| !cell.is_empty());
                    ensure!(
                        match (&reference, cell) {
                            (None, None) => true,
                            (Some(reference), Some(cell)) =>
                                reference.line == first && reference.value.trim() == cell,
                            _ => false,
                        },
                        "附件 {} 第 {first} 行料号「{}」的{field}与原表单元格不符，请引用完整单元格或将空列留空",
                        quote.attachment,
                        row.part
                    );
                }
                let Some(mut reference) = reference else {
                    continue;
                };
                reference.value = reference.value.trim().to_owned();
                let original = reference
                    .line
                    .checked_sub(1)
                    .and_then(|index| lines.get(index))
                    .filter(|line| {
                        (first..end).contains(&reference.line)
                            && !reference.value.is_empty()
                            && contains_value(line, &reference.value, index != 0)
                    })
                    .with_context(|| {
                        format!(
                            "附件 {} 第 {} 行无法核对料号「{}」的{field}",
                            quote.attachment, reference.line, row.part
                        )
                    })?;
                source
                    .lines
                    .entry(reference.line)
                    .or_insert_with(|| (*original).into());
                pair[side] = Some(reference);
            }
        }
        let rows: Vec<_> = rows.into_values().collect();
        for (side, table) in tables.iter().enumerate() {
            let Some(table) = table else { continue };
            let submitted: BTreeSet<_> = rows
                .iter()
                .filter_map(|row| row.fields[0][side].as_ref())
                .map(|part| (part.line, part.value.as_str()))
                .collect();
            if let Some((line, part)) = table.parts.difference(&submitted).next() {
                anyhow::bail!("附件 {} 第 {line} 行漏掉了料号「{part}」", side + 1);
            }
            if let Some((line, part)) = submitted.difference(&table.parts).next() {
                anyhow::bail!("附件 {} 第 {line} 行「{part}」不在料号列中", side + 1);
            }
        }
        let verified = rows
            .iter()
            .flat_map(|row| row.fields.iter().flatten())
            .flatten()
            .count();
        Ok(Self {
            sources,
            acceptance: Some(Acceptance {
                verified,
                missing: rows.len() * FIELDS.len() * 2 - verified,
                coverage: tables.map(|table| table.is_some()),
            }),
            rows,
        })
    }

    pub fn markdown(&self) -> String {
        let [left, right] = self
            .sources
            .each_ref()
            .map(|source| table_text(&source.name));
        let mut out = "# 报价对比\n\n".to_owned();
        if let Some(acceptance) = &self.acceptance {
            let _ = writeln!(out, "{}\n", acceptance.summary());
        }
        let _ = writeln!(
            out,
            "| 料号 | 字段 | 附件 1：{left} | 附件 2：{right} | 结果 |\n| --- | --- | --- | --- | --- |"
        );
        for row in &self.rows {
            let part = table_text(&row.part);
            for (field, pair) in FIELDS.into_iter().zip(&row.fields) {
                let [left, right] = pair.each_ref().map(|reference| match reference {
                    Some(reference) => format!(
                        "{}（第 {} 行）",
                        table_text(&reference.value),
                        reference.line
                    ),
                    None => MISSING.into(),
                });
                let _ = writeln!(
                    out,
                    "| {part} | {field} | {left} | {right} | {} |",
                    status(pair)
                );
            }
        }
        out
    }
}

struct QuoteTable<'a> {
    columns: [Option<usize>; 4],
    parts: BTreeSet<(usize, &'a str)>,
}

fn quote_table(text: &str) -> Option<QuoteTable<'_>> {
    // ponytail: check coverage only for plain TSV with an explicit SKU column.
    // Add independently parsed rows for other formats when real samples justify them.
    let mut lines = text
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty());
    let (_, header) = lines.next()?;
    let columns: Vec<_> = header.split('\t').map(str::trim).collect();
    if columns.len() < 2 || columns.iter().any(|column| !FIELDS.contains(column)) {
        return None;
    }
    let positions = FIELDS.map(|field| columns.iter().position(|column| *column == field));
    let part_column = positions[0]?;
    if columns.iter().copied().collect::<BTreeSet<_>>().len() != columns.len() {
        return None;
    }
    let mut parts = BTreeSet::new();
    for (index, line) in lines {
        let cells: Vec<_> = line.split('\t').map(str::trim).collect();
        let part = *cells.get(part_column)?;
        if cells.len() != columns.len() || part.is_empty() || part.contains('"') {
            return None;
        }
        parts.insert((index + 1, part));
    }
    (!parts.is_empty()).then_some(QuoteTable {
        columns: positions,
        parts,
    })
}

#[cfg(test)]
#[test]
fn comparable_tabular_parts_must_all_be_submitted() -> Result<()> {
    let attachments = [
        Attachment::from_bytes(
            "甲.tsv".into(),
            "料号\t起订量\t单价\t交期\nA-12\t10 件\t¥3.50 元/件\t7 天\nB-12\t\t4 元\t"
                .as_bytes()
                .to_vec(),
        )?,
        Attachment::from_bytes("乙.txt".into(), b"A-12 | 5".to_vec())?,
    ];
    let mut submission = json!({"quotes": [
        {"attachment": 1, "part": {"line": 2, "value": "A-12"},
         "unit_price": {"line": 2, "value": "¥3.50 元/件"}, "moq": {"line": 2, "value": "10 件"},
         "lead_time": {"line": 2, "value": "7 天"}},
        {"attachment": 2, "part": {"line": 1, "value": "A-12"}}
    ]});
    let error = Comparison::from_quotes(&attachments, submission.clone())
        .err()
        .context("错误的覆盖验收结果")?;
    assert!(error.to_string().contains("第 3 行漏掉了料号「B-12」"));
    submission["quotes"].as_array_mut().unwrap().push(json!(
        {"attachment": 1, "part": {"line": 3, "value": "B-12"}, "unit_price": {"line": 3, "value": "4 元"}}
    ));
    for (field, value) in [
        ("unit_price", json!({"line": 2, "value": "10 件"})),
        ("unit_price", json!({"line": 2, "value": "3.50 元"})),
        ("unit_price", json!({"line": 3, "value": "¥3.50 元/件"})),
        ("lead_time", Value::Null),
    ] {
        let mut incorrect = submission.clone();
        incorrect["quotes"][0][field] = value;
        let err = Comparison::from_quotes(&attachments, incorrect)
            .err()
            .context("错误字段通过了验收")?;
        assert!(err.to_string().contains("第 2 行料号「A-12」"));
    }
    let mut extra = submission.clone();
    extra["quotes"][2]["moq"] = json!({"line": 3, "value": "4 元"});
    assert!(Comparison::from_quotes(&attachments, extra).is_err());
    let comparison = Comparison::from_quotes(&attachments, submission)?;
    let acceptance = comparison.acceptance.as_ref().unwrap();
    assert_eq!(acceptance.coverage, [true, false]);
    assert_eq!(acceptance.verified, 7);
    assert!(
        comparison
            .markdown()
            .contains("附件 1 已核对，附件 2 待确认")
    );
    Ok(())
}

#[cfg(test)]
#[test]
fn unstructured_references_keep_adjacent_units() {
    let line = "单价 ¥12.50元/件，交期7天";
    for fragment in ["12", "12.50元/件", "¥12.50元", "¥12.50", "7"] {
        assert!(!contains_value(line, fragment, true), "{fragment}");
    }
    assert!(contains_value(line, "¥12.50元/件", true));
    assert!(contains_value(line, "7天", true));
    assert!(contains_value("料号 A-7件号", "A-7", false));
}

fn contains_value(line: &str, value: &str, quantity: bool) -> bool {
    let joined = |edge: Option<char>, adjacent: Option<char>, next: Option<char>| {
        let Some(edge) = edge else { return false };
        (edge.is_ascii_alphanumeric() && adjacent.is_some_and(|c| c.is_ascii_alphanumeric()))
            || (edge.is_ascii_digit()
                && matches!(adjacent, Some('.' | ',' | '，' | '．'))
                && next.is_some_and(|c| c.is_ascii_digit()))
            || (edge.is_ascii_alphanumeric()
                && matches!(adjacent, Some('-' | '_'))
                && next.is_some_and(|c| c.is_ascii_alphanumeric()))
    };
    line.match_indices(value).any(|(start, text)| {
        let end = start + text.len();
        let mut before = line[..start].chars().rev();
        let mut after = line[end..].chars();
        let first = text.chars().next();
        let previous = before.next();
        let omitted_sign_or_currency = first.is_some_and(|c| c.is_ascii_digit())
            && matches!(
                previous,
                Some('-' | '−' | '－' | '+' | '$' | '¥' | '￥' | '€' | '£')
            );
        let last = text.chars().next_back();
        let next = after.next();
        let after_next = after.next();
        let omitted_unit = quantity
            && (last.is_some_and(|c| c.is_ascii_digit())
                && next.is_some_and(|c| {
                    "元角分钱圆件个套盒箱袋片台支包只根张吨天日周月年%％‰".contains(c)
                })
                || next == Some('/') && after_next.is_some_and(char::is_alphanumeric));
        !(omitted_sign_or_currency
            || omitted_unit
            || joined(first, previous, before.next())
            || joined(last, next, after_next))
    })
}

fn table_text(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_control() {
            out.push(' ');
        } else {
            if matches!(
                c,
                '\\' | '|' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '&' | '~'
            ) {
                out.push('\\');
            }
            out.push(c);
        }
    }
    out
}
