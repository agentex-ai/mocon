use super::{Format, Source, Table};
use anyhow::{Context, Result, ensure};
use jiff::civil::Date;
use std::{fmt::Write, ops::RangeInclusive};

pub enum Mode<'a> {
    Review,
    Trend {
        symbol: &'a str,
        window: usize,
        fee_bps: f64,
    },
}

pub struct Report {
    pub csv: String,
    pub summary: String,
    pub equity_csv: Option<String>,
}

struct Quote {
    date: Date,
    prices: Vec<Option<f64>>,
}

pub fn date(text: &str) -> Result<Date> {
    let date = text.parse::<Date>().context("日期须使用 YYYY-MM-DD")?;
    ensure!(
        date.to_string() == text && text.len() == 10,
        "日期须使用 YYYY-MM-DD"
    );
    Ok(date)
}

pub fn analyze(source: Source<'_>, range: RangeInclusive<Date>, mode: Mode<'_>) -> Result<Report> {
    ensure!(source.format == Format::Csv, "投资复盘需要 CSV 报价表");
    ensure!(!range.is_empty(), "开始日期必须早于或等于结束日期");
    let table = Table::read(&source, None)?;
    let (date_column, symbols) = table.columns.split_first().context("报价表缺少表头")?;
    ensure!(
        date_column == "date" && !symbols.is_empty(),
        "首列应为 date，之后为标的代码"
    );
    ensure!(
        symbols.iter().all(|symbol| {
            symbol.len() <= 32
                && symbol
                    .as_bytes()
                    .first()
                    .is_some_and(u8::is_ascii_alphanumeric)
                && symbol
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
        }),
        "标的代码应以字母或数字开头，仅使用字母、数字、点、短横线和下划线"
    );

    let mut last = None;
    let quotes = table
        .rows
        .iter()
        .map(|row| {
            let day =
                date(&row.values[0]).with_context(|| format!("第 {} 行日期无效", row.number))?;
            ensure!(
                last.is_none_or(|last| day > last),
                "第 {} 行的日期须按升序排列且唯一",
                row.number
            );
            last = Some(day);
            let prices = row.values[1..]
                .iter()
                .map(|cell| {
                    let cell = cell.trim();
                    if cell.is_empty() {
                        return Ok(None);
                    }
                    let price = cell
                        .parse::<f64>()
                        .with_context(|| format!("第 {} 行价格应为正数", row.number))?;
                    ensure!(
                        price.is_finite() && price > 0.0,
                        "第 {} 行价格应为有限正数，缺值可留空",
                        row.number
                    );
                    Ok(Some(price))
                })
                .collect::<Result<_>>()?;
            Ok(Quote { date: day, prices })
        })
        .collect::<Result<Vec<_>>>()?;

    match mode {
        Mode::Review => review(symbols, &quotes, range),
        Mode::Trend {
            symbol,
            window,
            fee_bps,
        } => {
            let column = symbols
                .iter()
                .position(|entry| entry == symbol)
                .with_context(|| format!("报价表中找不到标的「{symbol}」"))?;
            trend(symbol, &quotes, column, range, window, fee_bps)
        }
    }
}

fn review(symbols: &[String], quotes: &[Quote], range: RangeInclusive<Date>) -> Result<Report> {
    let common: Vec<_> = quotes
        .iter()
        .filter(|row| range.contains(&row.date) && row.prices.iter().all(Option::is_some))
        .collect();
    ensure!(
        common.len() >= 2,
        "区间需要至少两个所有标的都有收盘价的日期"
    );
    let first = common[0];
    let last = common[common.len() - 1];
    let mut csv = String::from(
        "symbol,from,to,dates,first_close,last_close,price_change_percent,max_close_drawdown_percent\n",
    );
    for (column, symbol) in symbols.iter().enumerate() {
        let opening = first.prices[column].unwrap();
        let closing = last.prices[column].unwrap();
        let mut peak: f64 = opening;
        let mut drawdown: f64 = 0.0;
        for row in &common {
            let price = row.prices[column].unwrap();
            peak = peak.max(price);
            drawdown = drawdown.min(price / peak - 1.0);
        }
        let change = (closing / opening - 1.0) * 100.0;
        ensure!(change.is_finite(), "价格变化超出可计算范围，请检查首末报价");
        writeln!(
            csv,
            "{symbol},{},{},{},{opening},{closing},{change:.2},{:.2}",
            first.date,
            last.date,
            common.len(),
            drawdown * 100.0
        )?;
    }
    Ok(Report {
        csv,
        equity_csv: None,
        summary: format!(
            "{} 至 {}，按 {} 个共同有报价的日期复算 {} 个标的，已交付价格变化和最大收盘回撤 CSV。",
            first.date,
            last.date,
            common.len(),
            symbols.len()
        ),
    })
}

fn trend(
    symbol: &str,
    quotes: &[Quote],
    column: usize,
    range: RangeInclusive<Date>,
    window: usize,
    fee_bps: f64,
) -> Result<Report> {
    ensure!((2..=200).contains(&window), "均线须为 2 至 200 个报价期");
    ensure!(
        (0.0..=500.0).contains(&fee_bps),
        "单边成本须为 0 至 500 个基点"
    );
    let quotes: Vec<_> = quotes
        .iter()
        .take_while(|row| row.date <= *range.end())
        .filter_map(|row| row.prices[column].map(|price| (row.date, price)))
        .collect();
    let first = quotes.partition_point(|(date, _)| date < range.start());
    ensure!(quotes.len() >= first + 2, "区间需要至少两个标的报价");
    ensure!(
        quotes.len() > window,
        "可用历史不足以形成均线并测试下一期成交"
    );
    let fee_rate = fee_bps / 10_000.0;
    let capital = 10_000.0;
    let net_capital = capital / (1.0 + fee_rate);
    let hold_quantity = net_capital / quotes[first].1;
    ensure!(hold_quantity.is_finite(), "基准持仓数量超出可计算范围");
    let (mut cash, mut quantity, mut fees, mut equity, mut peak, mut drawdown) =
        (capital, 0.0, 0.0, capital, capital, 0.0_f64);
    let (mut hold_equity, mut hold_peak, mut hold_drawdown) = (capital, capital, 0.0_f64);
    let mut signal: Option<(Date, bool)> = None;
    let mut trades = 0;
    let mut sum = 0.0;
    let mut csv = String::from("symbol,side,signal_date,trade_date,price,quantity,fee,cash\n");
    let mut equity_csv = String::from(
        "symbol,date,close,window,fee_bps,initial_capital,cash,quantity,strategy_equity,buy_hold_equity\n",
    );

    for (index, &(day, price)) in quotes.iter().enumerate() {
        sum += price;
        if index >= window {
            sum -= quotes[index - window].1;
        }
        ensure!(sum.is_finite(), "均线超出可计算范围，请检查报价");
        if index < first {
            continue;
        }
        if let Some((signal_date, buying)) = signal.take() {
            let traded = if buying {
                cash / (1.0 + fee_rate) / price
            } else {
                quantity
            };
            let amount = traded * price;
            let fee = amount * fee_rate;
            (quantity, cash) = if buying {
                (traded, 0.0)
            } else {
                (0.0, amount - fee)
            };
            fees += fee;
            ensure!(
                traded.is_finite() && cash.is_finite() && fees.is_finite(),
                "模拟成交超出可计算范围"
            );
            let side = if buying { "buy" } else { "sell" };
            writeln!(
                csv,
                "{symbol},{side},{signal_date},{day},{price},{traded:.9},{fee:.2},{cash:.2}"
            )?;
            trades += 1;
        }
        equity = cash + quantity * price;
        hold_equity = hold_quantity * price;
        ensure!(
            equity.is_finite() && hold_equity.is_finite(),
            "收盘权益超出可计算范围"
        );
        peak = peak.max(equity);
        drawdown = drawdown.min(equity / peak - 1.0);
        hold_peak = hold_peak.max(hold_equity);
        hold_drawdown = hold_drawdown.min(hold_equity / hold_peak - 1.0);
        writeln!(
            equity_csv,
            "{symbol},{day},{price},{window},{fee_bps},{capital:.2},{cash:.2},{quantity:.9},{equity:.2},{hold_equity:.2}"
        )?;
        if index + 1 >= window {
            let buying = price > sum / window as f64;
            if buying != (quantity > 0.0) {
                signal = Some((day, buying));
            }
        }
    }
    let mut summary = format!(
        "{symbol} 从 {} 至 {}，初始资金 10000.00。\n\n| 指标 | 均线策略 | 买入并持有 |\n| --- | ---: | ---: |\n| 期末权益 | {equity:.2} | {hold_equity:.2} |\n| 区间变化 | {:+.2}% | {:+.2}% |\n| 最大收盘回撤 | {:.2}% | {:.2}% |\n| 累计成本 | {fees:.2} | {:.2} |\n\n共 {trades} 笔模拟成交。",
        quotes[first].0,
        quotes.last().unwrap().0,
        (equity / capital - 1.0) * 100.0,
        (hold_equity / capital - 1.0) * 100.0,
        drawdown * 100.0,
        hold_drawdown * 100.0,
        capital - net_capital
    );
    if let Some((day, buying)) = signal {
        write!(
            summary,
            " {day} 的{}信号待下一个报价。",
            if buying { "买入" } else { "卖出" }
        )?;
    }
    Ok(Report {
        csv,
        summary,
        equity_csv: Some(equity_csv),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn market_csv_matches_the_published_sample() -> Result<()> {
        let fixture = || Source {
            name: "april-2025.csv",
            text: include_str!("../../../site/public/showcase/investing/april-2025.csv"),
            format: Format::Csv,
        };
        let range = date("2025-04-01")?..=date("2025-04-30")?;
        let review = analyze(fixture(), range.clone(), Mode::Review)?;
        assert!(
            review
                .csv
                .contains("AAPL,2025-04-01,2025-04-30,21,223.19,212.5,-4.79,-22.99")
        );
        assert!(
            review
                .csv
                .contains("BTC-USD,2025-04-01,2025-04-30,21,85170.37,94182.54,10.58,-10.47")
        );
        let trend = analyze(
            fixture(),
            range,
            Mode::Trend {
                symbol: "AAPL",
                window: 5,
                fee_bps: 10.0,
            },
        )?;
        assert_eq!(trend.csv.lines().count(), 4);
        assert!(trend.csv.contains("AAPL,buy,2025-04-09,2025-04-10,190.42"));
        assert!(trend.summary.contains("| 期末权益 | 10711.74 | 9511.52 |"));
        assert!(date("2025-04-31").is_err());
        Ok(())
    }
}
