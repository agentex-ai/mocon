use anyhow::{Context, Result, ensure};
use input::{Row, Table};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
};

mod input;
pub mod investment;

pub const NAME: &str = "analyze_table";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Csv,
    Tsv,
    Excel,
}

pub struct Source<'a> {
    pub name: &'a str,
    pub text: &'a str,
    pub format: Format,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    operation: Operation,
    attachment: usize,
    sheet: Option<String>,
    column: Option<String>,
    value_column: Option<String>,
    other_attachment: Option<usize>,
    other_sheet: Option<String>,
    #[serde(default = "default_limit")]
    limit: usize,
    #[serde(default)]
    offset: usize,
}

const fn default_limit() -> usize {
    10
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Operation {
    Inspect,
    GroupBy,
    Duplicates,
    Compare,
    Top,
}

pub fn properties() -> Value {
    json!({
        "operation":{"type":"string","enum":["inspect","group_by","duplicates","compare","top"]},
        "attachment":{"type":"integer","minimum":1,"description":"本轮 CSV、TSV 或 Excel 附件编号。compare 中为当前表。"},
        "sheet":{"type":"string","description":"Excel 工作表名，默认首个有数据的工作表。"},
        "column":{"type":"string","description":"group_by 的分组列，duplicates 或 compare 的键列，或 top 的数值列。"},
        "value_column":{"type":"string","description":"group_by 可选求和列，top 可选展示的名称列。"},
        "other_attachment":{"type":"integer","minimum":1,"description":"compare 的基准附件编号。只提供 other_sheet 时比较同一附件。"},
        "other_sheet":{"type":"string","description":"compare 的基准工作表名。"},
        "limit":{"type":"integer","minimum":1,"maximum":20,"description":"最多展示的结果数，默认 10。"},
        "offset":{"type":"integer","minimum":0,"description":"返回结果中的起点，续读使用上一页的 next_offset。"}
    })
}

pub fn execute(args: Value, sources: &[Option<Source<'_>>]) -> Result<String> {
    let args: Request = serde_json::from_value(args).context("表格工具参数无效")?;
    ensure!((1..=20).contains(&args.limit), "每次展示 1–20 项结果");
    let end = args
        .offset
        .checked_add(args.limit)
        .context("结果偏移无效")?;
    let page = args.offset..end;
    ensure!(
        matches!(args.operation, Operation::Compare)
            || (args.other_attachment.is_none() && args.other_sheet.is_none()),
        "只有 compare 使用基准附件或工作表"
    );
    ensure!(
        matches!(args.operation, Operation::GroupBy | Operation::Top)
            || args.value_column.is_none(),
        "只有 group_by 和 top 使用 value_column"
    );
    let source = |index: usize| -> Result<&Source<'_>> {
        index
            .checked_sub(1)
            .and_then(|index| sources.get(index))
            .and_then(Option::as_ref)
            .with_context(|| format!("附件 {index} 没有可计算的 CSV、TSV 或 Excel 正文"))
    };
    let file = source(args.attachment)?;
    let table = Table::read(file, args.sheet.as_deref())?;
    let mut report = json!({"operation":args.operation, "attachment":args.attachment, "file":file.name, "sheet":table.sheet, "rows":table.rows.len()});
    if matches!(args.operation, Operation::Inspect) {
        report["columns"] = json!(
            table
                .columns
                .iter()
                .map(|name| preview(name))
                .collect::<Vec<_>>()
        );
        report["sheets"] = json!(table.sheets);
    } else {
        let name = args.column.as_deref().context("请指定操作使用的 column")?;
        let column = table.column(name)?;
        let value_column = args
            .value_column
            .as_deref()
            .map(|name| table.column(name))
            .transpose()?;
        let rows = match args.operation {
            Operation::GroupBy => group(&table, column, value_column, page)?,
            Operation::Duplicates => duplicates(&table, column, page),
            Operation::Compare => {
                let other_index = args
                    .other_attachment
                    .or_else(|| args.other_sheet.as_ref().map(|_| args.attachment))
                    .context("请指定基准附件 other_attachment 或工作表 other_sheet")?;
                let other_file = source(other_index)?;
                let other = Table::read(other_file, args.other_sheet.as_deref())?;
                report["baseline"] = json!({"attachment":other_index, "file":other_file.name, "sheet":other.sheet, "rows":other.rows.len()});
                compare(&table, &other, column, page)?
            }
            Operation::Top => top(&table, column, value_column, page)?,
            Operation::Inspect => unreachable!(),
        };
        report["column"] = json!(preview(name));
        report["total_results"] = json!(rows.0);
        report["offset"] = json!(args.offset);
        report["results"] = json!(rows.1);
        let length = serde_json::to_string(&report)?.len();
        if length > 24 * 1024 {
            let shown = report["results"].as_array_mut().unwrap();
            let mut budget = 20 * 1024;
            let kept = shown
                .iter()
                .take_while(|item| {
                    let bytes = item.to_string().len() + 1;
                    if bytes > budget {
                        return false;
                    }
                    budget -= bytes;
                    true
                })
                .count();
            shown.truncate(kept);
        }
        let shown = report["results"].as_array().unwrap().len();
        let next = args.offset + shown;
        ensure!(
            shown > 0 || next >= rows.0,
            "单条结果超出展示预算，请缩小表格范围"
        );
        report["truncated"] = json!(next < rows.0);
        report["next_offset"] = json!((next < rows.0).then_some(next));
    }
    let output = serde_json::to_string(&report)?;
    ensure!(
        output.len() <= 24 * 1024,
        "表格工具结果超过 24 KiB，请缩小范围"
    );
    Ok(output)
}

fn number(table: &Table, row: &Row, column: usize) -> Result<Decimal> {
    let raw = row.values[column].trim();
    Decimal::from_str_exact(raw)
        .or_else(|error| {
            if raw.contains(['e', 'E']) {
                Decimal::from_scientific(raw)
            } else {
                Err(error)
            }
        })
        .with_context(|| {
            format!(
                "第 {} 行「{}」列不是可精确计算的十进制数",
                row.number, table.columns[column]
            )
        })
}

fn preview(text: &str) -> String {
    text.char_indices()
        .nth(160)
        .map_or_else(|| text.to_owned(), |(end, _)| format!("{}…", &text[..end]))
}

fn group(
    table: &Table,
    column: usize,
    value: Option<usize>,
    page: Range<usize>,
) -> Result<(usize, Vec<Value>)> {
    let mut counts = BTreeMap::<&str, (usize, Decimal)>::new();
    for row in &table.rows {
        let (count, sum) = counts.entry(&row.values[column]).or_default();
        *count += 1;
        if let Some(value) = value {
            let number = number(table, row, value)?;
            let result = sum
                .checked_add(number)
                .context("分组求和超出支持的数值范围")?;
            ensure!(
                result.scale() >= sum.scale().max(number.scale()),
                "分组求和超出支持的数值精度"
            );
            *sum = result;
        }
    }
    let total = counts.len();
    let shown = counts
        .into_iter()
        .skip(page.start)
        .take(page.len())
        .map(|(key, (count, sum))| {
            let mut result = json!({"key":preview(key),"count":count});
            if value.is_some() {
                result["sum"] = json!(sum.normalize().to_string());
            }
            result
        })
        .collect();
    Ok((total, shown))
}

fn duplicates(table: &Table, column: usize, page: Range<usize>) -> (usize, Vec<Value>) {
    let mut counts = BTreeMap::<&str, (usize, Vec<u64>)>::new();
    for row in &table.rows {
        let (count, positions) = counts.entry(&row.values[column]).or_default();
        *count += 1;
        if positions.len() < 20 {
            positions.push(row.number);
        }
    }
    let duplicate: Vec<_> = counts
        .into_iter()
        .filter(|(_, (count, _))| *count > 1)
        .collect();
    let total = duplicate.len();
    let shown = duplicate.into_iter().skip(page.start).take(page.len()).map(|(key, (count, positions))| {
        json!({"key":preview(key),"count":count,"rows":positions,"more_rows":count-positions.len()})
    }).collect();
    (total, shown)
}

fn top(
    table: &Table,
    column: usize,
    label: Option<usize>,
    page: Range<usize>,
) -> Result<(usize, Vec<Value>)> {
    let mut ranked = table
        .rows
        .iter()
        .map(|row| Ok((number(table, row, column)?, row)))
        .collect::<Result<Vec<_>>>()?;
    ranked.sort_unstable_by(|(left, left_row), (right, right_row)| {
        right.cmp(left).then(left_row.number.cmp(&right_row.number))
    });
    let shown = ranked.into_iter().skip(page.start).take(page.len()).map(|(value, row)| {
        json!({"row":row.number, "value":value.normalize().to_string(), "label":preview(&row.values[label.unwrap_or(0)])})
    }).collect();
    Ok((table.rows.len(), shown))
}

fn keyed_rows(table: &Table, column: usize) -> Result<BTreeMap<&str, &Row>> {
    let mut rows = BTreeMap::new();
    for row in &table.rows {
        let key = row.values[column].as_str();
        ensure!(!key.trim().is_empty(), "第 {} 行对账键为空", row.number);
        if let Some(previous) = rows.insert(key, row) {
            anyhow::bail!(
                "对账键「{}」重复，见第 {} 行和第 {} 行",
                preview(key),
                previous.number,
                row.number
            );
        }
    }
    Ok(rows)
}

fn compare(
    current: &Table,
    baseline: &Table,
    column: usize,
    page: Range<usize>,
) -> Result<(usize, Vec<Value>)> {
    ensure!(
        current.columns.len() == baseline.columns.len(),
        "两张表的列数不同"
    );
    let align = current
        .columns
        .iter()
        .map(|name| baseline.column(name))
        .collect::<Result<Vec<_>>>()?;
    let before = keyed_rows(baseline, align[column]).context("基准表的对账键无效")?;
    let after = keyed_rows(current, column).context("当前表的对账键无效")?;
    let keys: BTreeSet<_> = before.keys().chain(after.keys()).copied().collect();
    let mut total = 0;
    let mut shown = Vec::new();
    for key in keys {
        let old = before.get(key);
        let new = after.get(key);
        let mut changed = Vec::new();
        let status = match (old, new) {
            (Some(old), Some(new)) => {
                changed.extend(
                    align
                        .iter()
                        .enumerate()
                        .filter(|&(index, &other)| old.values[other] != new.values[index]),
                );
                if changed.is_empty() {
                    continue;
                }
                "changed"
            }
            (None, Some(_)) => "added",
            (Some(_), None) => "removed",
            (None, None) => unreachable!(),
        };
        total += 1;
        if total <= page.start || shown.len() == page.len() {
            continue;
        }
        let cells: Vec<_> = changed.iter().take(6).map(|&(index, &other)| {
            json!({"column":preview(&current.columns[index]), "before":preview(&old.unwrap().values[other]), "after":preview(&new.unwrap().values[index])})
        }).collect();
        shown.push(json!({"key":preview(key), "status":status, "before_row":old.map(|row| row.number),
            "after_row":new.map(|row| row.number), "changes":cells, "more_columns":changed.len()-cells.len()}));
    }
    Ok((total, shown))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconciles_quoted_csv_and_preserves_excel_rows() -> Result<()> {
        let inputs = [
            Some(Source {
                name: "本期.csv",
                text: "编号,分类,金额\r\nA,\"设备,配件\",0.10\r\nB,\"设备,配件\",0.20\r\nC,耗材,3\r\n",
                format: Format::Csv,
            }),
            Some(Source {
                name: "基准.tsv",
                text: "金额\t编号\t分类\n0.05\tA\t设备,配件\n0.20\tB\t设备,配件\n2\tD\t耗材\n",
                format: Format::Tsv,
            }),
            Some(Source {
                name: "订单.xlsx",
                text: concat!(
                    "[工作表 \"备份\"] A1\t\"非目标表\"\n",
                    "[工作表 \"本期]\"] B4\t\"编号\"\n",
                    "[工作表 \"本期]\"] C4\t\"金额\"\n",
                    "[工作表 \"本期]\"] B9\t\"A\"\n",
                    "[工作表 \"本期]\"] C9\t\"1.2E2\"\n",
                    "[工作表 \"本期]\"] B11\t\"B\"\n",
                    "[工作表 \"本期]\"] C11\t\"25\"\n",
                ),
                format: Format::Excel,
            }),
        ];
        let run = |args| -> Result<Value> { Ok(serde_json::from_str(&execute(args, &inputs)?)?) };
        let groups = run(
            json!({"operation":"group_by","attachment":1,"column":"分类","value_column":"金额"}),
        )?;
        let sum = groups["results"]
            .as_array()
            .unwrap()
            .iter()
            .find(|group| group["key"] == "设备,配件")
            .unwrap();
        assert_eq!(sum["sum"], "0.3");
        let duplicates = run(json!({"operation":"duplicates","attachment":1,"column":"分类"}))?;
        assert_eq!(duplicates["results"][0]["rows"], json!([2, 3]));
        let differences = run(
            json!({"operation":"compare","attachment":1,"other_attachment":2,"column":"编号"}),
        )?;
        assert_eq!(differences["total_results"], 3);
        assert_eq!(differences["results"][0]["changes"][0]["before"], "0.05");
        assert_eq!(differences["results"][1]["status"], "added");
        assert_eq!(differences["results"][2]["status"], "removed");
        let page = run(
            json!({"operation":"compare","attachment":1,"other_attachment":2,"column":"编号","offset":1,"limit":1}),
        )?;
        assert_eq!(page["results"][0]["status"], "added");
        assert_eq!(page["next_offset"], 2);
        assert_eq!(page["total_results"], 3);
        let top = run(
            json!({"operation":"top","attachment":3,"sheet":"本期]","column":"金额","limit":1}),
        )?;
        assert_eq!(
            top["results"][0],
            json!({"label":"A", "row":9, "value":"120"})
        );
        assert_eq!(top["truncated"], true);
        Ok(())
    }
}
