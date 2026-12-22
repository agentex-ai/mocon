use super::native_file::Kind;
use crate::run::{Artifact, Attachment, Turn};
use anyhow::{Context, Result, ensure};
use std::{ops::RangeInclusive, time::Instant};
use table_analysis::{
    Format, Source,
    investment::{self, Mode},
};

const REVIEW: &str = "investment-review.csv";
const TRADES: &str = "investment-trades.csv";
const EQUITY: &str = "investment-equity.csv";
const EXAMPLES: &str = "请用「复盘行情：从 2025-04-01 到 2025-04-30」或「回测均线：AAPL，从 2025-04-01 到 2025-04-30，均线 5 期，单边成本 10 基点」";

fn command(instruction: &str) -> Option<(&str, &str)> {
    let (name, detail) = instruction
        .trim()
        .trim_end_matches(['。', '.'])
        .split_once(['：', ':'])?;
    let name = name.trim();
    let name = name.strip_prefix('请').unwrap_or(name).trim_start();
    let name = name.strip_prefix("帮我").unwrap_or(name).trim_start();
    matches!(name, "复盘行情" | "回测均线").then_some((name, detail.trim()))
}

pub(super) fn requested(instruction: &str) -> bool {
    command(instruction).is_some()
}

fn range(text: &str) -> Result<RangeInclusive<jiff::civil::Date>> {
    let (start, end) = text
        .strip_prefix('从')
        .and_then(|text| text.split_once('到'))
        .context(EXAMPLES)?;
    Ok(investment::date(start.trim())?..=investment::date(end.trim())?)
}

pub(super) fn generate(instruction: &str, attachment: &Attachment, kind: &Kind) -> Result<Turn> {
    let started = Instant::now();
    let (name, detail) = command(instruction).context(EXAMPLES)?;
    let (dates, mode, filename) = if name == "复盘行情" {
        (range(detail)?, Mode::Review, REVIEW)
    } else {
        let mut parts = detail.split(['，', ',']).map(str::trim);
        let symbol = parts
            .next()
            .filter(|value| !value.is_empty())
            .context(EXAMPLES)?;
        let dates = range(parts.next().context(EXAMPLES)?)?;
        let mut window = None;
        let mut fee_bps = None;
        for part in parts {
            if let Some(value) = part
                .strip_prefix("均线")
                .and_then(|value| value.strip_suffix('期'))
            {
                ensure!(window.is_none(), "均线期数只能指定一次");
                window = Some(value.trim().parse().context("均线期数须为整数")?);
            } else if let Some(value) = part
                .strip_prefix("单边成本")
                .and_then(|value| value.strip_suffix("基点"))
            {
                ensure!(fee_bps.is_none(), "单边成本只能指定一次");
                fee_bps = Some(value.trim().parse().context("单边成本须为基点数")?);
            } else {
                anyhow::bail!(EXAMPLES);
            }
        }
        (
            dates,
            Mode::Trend {
                symbol,
                window: window.unwrap_or(5),
                fee_bps: fee_bps.unwrap_or(10.0),
            },
            TRADES,
        )
    };
    let source = Source {
        name: &attachment.name,
        text: attachment.text().context("读取 CSV 失败")?,
        format: Format::Csv,
    };
    let report = investment::analyze(source, dates, mode)?;
    ensure!(
        report.csv.len() + report.equity_csv.as_ref().map_or(0, String::len) <= 1024 * 1024,
        "结果超过 1 MiB，请缩小复盘区间"
    );
    let mut turn = kind.finish(instruction, filename, report.csv, report.summary, started);
    if let Some(content) = report.equity_csv {
        turn.artifacts.push(Artifact {
            name: EQUITY.into(),
            content,
            comparison: None,
            image: None,
            video: None,
            document: None,
            template: None,
        });
    }
    Ok(turn)
}

pub(crate) fn file_content(artifact: &Artifact) -> Option<&str> {
    matches!(artifact.name.as_str(), REVIEW | TRADES | EQUITY)
        .then(|| artifact.text_file())
        .flatten()
}
