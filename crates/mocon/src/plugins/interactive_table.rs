use crate::run::Artifact;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Number, Value, json};
use std::collections::BTreeSet;
#[cfg(any(feature = "desktop", test))]
use std::{borrow::Cow, cmp::Ordering};

pub(crate) const TOOL: &str = "save_interactive_table";
pub(crate) const NAME: &str = "交互式表格.mocon-table.json";
const MAX_COLUMNS: usize = 8;
const MAX_ROWS: usize = 200;
const MAX_BYTES: usize = 24 * 1024;

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Table {
    pub title: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Cell>>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(untagged)]
pub(crate) enum Cell {
    Number(Number),
    Bool(bool),
    Text(String),
    Empty,
}

pub(crate) fn properties() -> Value {
    json!({
        "title": {"type":"string", "description":"表格标题"},
        "columns": {"type":"array", "minItems":1, "maxItems":MAX_COLUMNS, "items":{"type":"string"}},
        "rows": {"type":"array", "minItems":1, "maxItems":MAX_ROWS, "items":{
            "type":"array", "items":{"anyOf":[{"type":"string"},{"type":"number"},{"type":"boolean"},{"type":"null"}]}
        }}
    })
}

impl Table {
    pub(crate) fn artifact(args: Value) -> Result<Artifact> {
        let table: Self =
            serde_json::from_value(args).context("表格只接受标题、列名和基本类型的单元格")?;
        table.validate()?;
        let content = serde_json::to_string(&table)?;
        ensure!(
            content.len() <= MAX_BYTES,
            "交互式表格超过 24 KiB，请缩小范围"
        );
        Ok(Artifact {
            name: NAME.into(),
            content,
            comparison: None,
            image: None,
            video: None,
            document: None,
            template: None,
        })
    }

    pub(crate) fn from_artifact(artifact: &Artifact) -> Option<Self> {
        let content = artifact.text_file()?;
        if artifact.name != NAME || content.len() > MAX_BYTES {
            return None;
        }
        let table: Self = serde_json::from_str(content).ok()?;
        table.validate().ok()?;
        Some(table)
    }

    fn validate(&self) -> Result<()> {
        ensure!(label(&self.title, 120), "表格标题须为一行有效文字");
        ensure!(
            (1..=MAX_COLUMNS).contains(&self.columns.len()),
            "表格须有 1–8 列"
        );
        let mut unique = BTreeSet::new();
        for column in &self.columns {
            ensure!(
                label(column, 96) && unique.insert(column.trim().to_lowercase()),
                "表格列名须有效且互不重复"
            );
        }
        ensure!(
            (1..=MAX_ROWS).contains(&self.rows.len()),
            "表格须有 1–200 行"
        );
        for row in &self.rows {
            ensure!(
                row.len() == self.columns.len(),
                "数据行的单元格数须与列数一致"
            );
            ensure!(row.iter().all(|cell| !matches!(cell, Cell::Text(text) if text.len() > 512 || text.chars().any(char::is_control))),
                "文本单元格须是最多 512 字节的单行文字");
        }
        Ok(())
    }

    #[cfg(any(feature = "desktop", test))]
    pub(crate) fn matching_rows(&self, filter: &str, sort: Option<(usize, bool)>) -> Vec<&[Cell]> {
        // ponytail: filter and sort the bounded result in memory. Page rendering separately.
        let filter = filter.trim().to_lowercase();
        let mut rows: Vec<_> = self
            .rows
            .iter()
            .filter(|row| {
                filter.is_empty()
                    || row
                        .iter()
                        .any(|cell| cell.text().to_lowercase().contains(&filter))
            })
            .map(Vec::as_slice)
            .collect();
        if let Some((column, ascending)) = sort.filter(|(column, _)| *column < self.columns.len()) {
            rows.sort_by(|left, right| {
                let (left, right) = (&left[column], &right[column]);
                let empty_order = matches!(left, Cell::Empty).cmp(&matches!(right, Cell::Empty));
                empty_order.then_with(|| {
                    if ascending {
                        left.compare(right)
                    } else {
                        right.compare(left)
                    }
                })
            });
        }
        rows
    }
}

fn label(text: &str, limit: usize) -> bool {
    !text.trim().is_empty() && text.len() <= limit && !text.chars().any(char::is_control)
}

#[cfg(any(feature = "desktop", test))]
impl Cell {
    pub(crate) fn text(&self) -> Cow<'_, str> {
        match self {
            Self::Number(number) => Cow::Owned(number.to_string()),
            Self::Bool(true) => Cow::Borrowed("是"),
            Self::Bool(false) => Cow::Borrowed("否"),
            Self::Text(text) => Cow::Borrowed(text),
            Self::Empty => Cow::Borrowed(""),
        }
    }

    fn order(&self) -> u8 {
        match self {
            Self::Number(_) => 0,
            Self::Bool(_) => 1,
            Self::Text(_) => 2,
            Self::Empty => 3,
        }
    }

    fn compare(&self, right: &Self) -> Ordering {
        self.order()
            .cmp(&right.order())
            .then_with(|| match (self, right) {
                (Self::Number(left), Self::Number(right)) => {
                    let integer = |number: &Number| {
                        number
                            .as_i64()
                            .map(i128::from)
                            .or_else(|| number.as_u64().map(i128::from))
                    };
                    left.as_f64()
                        .unwrap_or_default()
                        .total_cmp(&right.as_f64().unwrap_or_default())
                        .then_with(|| integer(left).cmp(&integer(right)))
                }
                (Self::Bool(left), Self::Bool(right)) => left.cmp(right),
                (Self::Text(left), Self::Text(right)) => {
                    left.to_lowercase().cmp(&right.to_lowercase())
                }
                _ => Ordering::Equal,
            })
    }
}

#[test]
fn interactive_table_validates_storage_and_filters_and_sorts_typed_rows() -> Result<()> {
    let args = json!({"title":"费用", "columns":["供应商","金额"], "rows":[
        ["Alpha", 10], ["alpha 两", 2], ["Beta", 9007199254740993_u64],
        ["Gamma", 9007199254740992_u64], ["alpha 未报价",null]
    ]});
    let stored = Table::artifact(args.clone())?;
    let table = Table::from_artifact(&stored).unwrap();
    let values = |query, sort| {
        table
            .matching_rows(query, sort)
            .into_iter()
            .map(|row| row[1].text().into_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(values("ALPHA", Some((1, true))), ["2", "10", ""]);
    assert_eq!(
        values("", Some((1, false))),
        ["9007199254740993", "9007199254740992", "10", "2", ""]
    );
    let mut invalid = args;
    invalid["rows"] = json!([["one cell"]]);
    assert!(Table::artifact(invalid).is_err());
    Ok(())
}
