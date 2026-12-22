use super::{Format, Source};
use anyhow::{Context, Result, ensure};
use std::collections::{BTreeMap, BTreeSet};

const MAX_CELLS: usize = 500_000;
const MAX_COLUMNS: usize = 256;
const MAX_TEXT: usize = 8 * 1024 * 1024;

pub(super) struct Row {
    pub number: u64,
    pub values: Vec<String>,
}

pub(super) struct Table {
    pub columns: Vec<String>,
    pub rows: Vec<Row>,
    pub sheet: Option<String>,
    pub sheets: Vec<String>,
}

impl Table {
    pub fn read(source: &Source<'_>, sheet: Option<&str>) -> Result<Self> {
        ensure!(source.text.len() <= MAX_TEXT, "表格正文超过 8 MiB");
        let table = match source.format {
            Format::Excel => excel(source.text, sheet),
            Format::Csv | Format::Tsv => {
                ensure!(sheet.is_none(), "CSV 和 TSV 没有工作表");
                delimited(
                    source.text,
                    if source.format == Format::Csv {
                        b','
                    } else {
                        b'\t'
                    },
                )
            }
        };
        table.with_context(|| format!("读取表格「{}」失败", source.name))
    }

    pub fn column(&self, name: &str) -> Result<usize> {
        self.columns
            .iter()
            .position(|column| column == name)
            .with_context(|| format!("表中没有列「{name}」"))
    }
}

fn headers(values: impl IntoIterator<Item = String>) -> Result<Vec<String>> {
    let columns: Vec<_> = values
        .into_iter()
        .map(|value| value.trim().to_owned())
        .collect();
    ensure!(
        (1..=MAX_COLUMNS).contains(&columns.len()),
        "表头须有 1–256 列"
    );
    ensure!(columns.iter().all(|name| !name.is_empty()), "表头含空列名");
    let distinct: BTreeSet<_> = columns.iter().collect();
    ensure!(distinct.len() == columns.len(), "表头含重复列名");
    Ok(columns)
}

fn delimited(text: &str, delimiter: u8) -> Result<Table> {
    let input = text.trim_start_matches('\u{feff}').as_bytes();
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .from_reader(input);
    let columns = headers(reader.headers()?.iter().map(str::to_owned))?;
    let mut rows = Vec::new();
    let mut scanned = 0;
    let mut number = 1;
    for record in reader.records() {
        let record = record?;
        ensure!(
            (rows.len() + 1) * columns.len() <= MAX_CELLS,
            "表格超过 50 万个数据单元格"
        );
        let start = usize::try_from(record.position().context("缺少原表行号")?.byte())?;
        // With CRLF the position can still point at the previous row's LF.
        let start = start
            + input[start..]
                .iter()
                .take_while(|&&byte| matches!(byte, b'\r' | b'\n'))
                .count();
        while scanned < start {
            if input[scanned] == b'\n'
                || (input[scanned] == b'\r' && input.get(scanned + 1) != Some(&b'\n'))
            {
                number += 1;
            }
            scanned += 1;
        }
        rows.push(Row {
            number,
            values: record.iter().map(str::to_owned).collect(),
        });
    }
    Ok(Table {
        columns,
        rows,
        sheet: None,
        sheets: vec![],
    })
}

fn excel(text: &str, requested: Option<&str>) -> Result<Table> {
    ensure!(
        text.lines().last() != Some("[正文达到本地处理预算，后续内容省略]"),
        "Excel 正文提取已截断，请缩小工作簿范围后重新导入"
    );
    let mut selected = requested.map(str::to_owned);
    let mut sheets = Vec::new();
    let mut rows = BTreeMap::<u64, Vec<String>>::new();
    let mut cell_count = 0;
    // ponytail: read the existing filens cell export. Switch to a structured cell
    // stream if filens changes this format or needs to expose cell types.
    for line in text.lines().filter(|line| !line.is_empty()) {
        let content = line
            .strip_prefix("[工作表 ")
            .context("Excel 正文格式不受支持，请用最新版 filens 重新导入")?;
        let mut decoder = serde_json::Deserializer::from_str(content).into_iter::<String>();
        let sheet = decoder.next().context("Excel 正文缺少工作表名")??;
        if sheets.last() != Some(&sheet) && !sheets.contains(&sheet) {
            sheets.push(sheet.clone());
        }
        if selected.get_or_insert_with(|| sheet.clone()) != &sheet {
            continue;
        }
        let (address, raw) = content[decoder.byte_offset()..]
            .strip_prefix("] ")
            .and_then(|content| content.split_once('\t'))
            .context("Excel 正文缺少单元格地址或值")?;
        let (row, column) = cell_address(address)?;
        let values = rows.entry(row).or_default();
        if column >= values.len() {
            cell_count += column + 1 - values.len();
            ensure!(cell_count <= MAX_CELLS, "工作表超过 50 万个数据单元格");
            values.resize(column + 1, String::new());
        }
        ensure!(values[column].is_empty(), "工作表含重复单元格 {address}");
        values[column] = serde_json::from_str(raw).context("Excel 单元格值无效")?;
    }
    let mut rows = rows.into_iter();
    let (_, head) = rows
        .next()
        .with_context(|| format!("找不到有数据的工作表，已有工作表：{}", sheets.join("、")))?;
    let first_column = head
        .iter()
        .position(|name| !name.trim().is_empty())
        .context("工作表首行没有表头")?;
    let columns = headers(head.into_iter().skip(first_column))?;
    let width = first_column + columns.len();
    ensure!(
        rows.len() * columns.len() <= MAX_CELLS,
        "工作表超过 50 万个数据单元格"
    );
    let rows = rows
        .map(|(number, mut values)| {
            ensure!(
                values.len() <= width && values.iter().take(first_column).all(String::is_empty),
                "第 {number} 行有数据位于表头范围之外"
            );
            values.resize(width, String::new());
            Ok(Row {
                number,
                values: values.into_iter().skip(first_column).collect(),
            })
        })
        .collect::<Result<_>>()?;
    Ok(Table {
        columns,
        rows,
        sheet: selected,
        sheets,
    })
}

fn cell_address(address: &str) -> Result<(u64, usize)> {
    let letters = address.bytes().take_while(u8::is_ascii_uppercase).count();
    ensure!(
        (1..=3).contains(&letters),
        "无效的 Excel 单元格地址 {address}"
    );
    let column = address[..letters].bytes().fold(0, |column, letter| {
        column * 26 + usize::from(letter - b'A' + 1)
    });
    let row: u64 = address[letters..]
        .parse()
        .with_context(|| format!("无效的 Excel 单元格地址 {address}"))?;
    ensure!(
        (1..=1_048_576).contains(&row) && column <= MAX_COLUMNS,
        "Excel 行号无效或超过 256 列"
    );
    Ok((row, column - 1))
}
