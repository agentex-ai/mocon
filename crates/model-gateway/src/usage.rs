use crate::ChatProtocol;
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OpenFlags, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, SyncSender},
    },
    thread,
    time::{Duration, Instant},
};

const APP_ID: i64 = 0x4d4f5553;
#[cfg(feature = "server")]
const RAW_LIMIT: usize = 2 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    kind: String,
    #[serde(default)]
    rates: Vec<Rate>,
}

pub fn validate_usage_plugin(directory: &Path) -> Result<()> {
    read_manifest(directory).map(|_| ())
}

fn read_manifest(directory: &Path) -> Result<Manifest> {
    let path = directory.join("model-usage.toml");
    ensure!(
        path.symlink_metadata()?.is_file(),
        "用量插件清单须为普通文件"
    );
    let mut text = String::new();
    fs::File::open(path)?.take(4097).read_to_string(&mut text)?;
    ensure!(text.len() <= 4096, "用量插件清单超过 4 KiB");
    let manifest: Manifest = toml::from_str(&text)?;
    ensure!(
        manifest.version == 1 && manifest.kind == "model-usage",
        "不支持的模型用量插件清单"
    );
    let mut keys = BTreeSet::new();
    for rate in &manifest.rates {
        ensure!(
            [&rate.provider, &rate.model, &rate.operation]
                .into_iter()
                .all(|value| {
                    !value.is_empty()
                        && value.trim() == value
                        && !value.chars().any(char::is_control)
                })
                && rate.currency.len() == 3
                && rate.currency.bytes().all(|byte| byte.is_ascii_uppercase()),
            "模型费率须填写供应商、上游模型、操作及三字母货币代码"
        );
        ensure!(
            [
                Some(rate.input_per_million),
                Some(rate.output_per_million),
                rate.cache_read_per_million,
                rate.cache_write_per_million
            ]
            .into_iter()
            .flatten()
            .all(|value| value.is_finite() && value >= 0.0),
            "模型费率须为非负有限数值"
        );
        ensure!(
            keys.insert((&rate.provider, &rate.model, &rate.operation)),
            "同一供应商、模型和操作只能设置一条费率"
        );
    }
    Ok(manifest)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rate {
    provider: String,
    model: String,
    operation: String,
    currency: String,
    input_per_million: f64,
    output_per_million: f64,
    cache_read_per_million: Option<f64>,
    cache_write_per_million: Option<f64>,
    #[serde(default)]
    cache_input_separate: bool,
}

impl Rate {
    fn estimate(&self, row: &UsageRow) -> Option<UsageEstimate> {
        if row.with_usage == 0 {
            return None;
        }
        let read = u64::try_from(row.cache_read_tokens.unwrap_or(0)).ok()?;
        let write = u64::try_from(row.cache_write_tokens.unwrap_or(0)).ok()?;
        let included = if self.cache_input_separate {
            0
        } else {
            read.checked_add(write)?
        };
        let input = row
            .input_tokens
            .or((self.input_per_million == 0.0 && included == 0).then_some(0))?;
        let output = row
            .output_tokens
            .or((self.output_per_million == 0.0).then_some(0))?;
        let ordinary = u64::try_from(input).ok()?.checked_sub(included)?;
        let amount = [
            (ordinary, self.input_per_million),
            (u64::try_from(output).ok()?, self.output_per_million),
            (
                read,
                self.cache_read_per_million
                    .unwrap_or(self.input_per_million),
            ),
            (
                write,
                self.cache_write_per_million
                    .unwrap_or(self.input_per_million),
            ),
        ]
        .into_iter()
        .map(|(tokens, rate)| (tokens as f64 / 1_000_000.0) * rate)
        .sum::<f64>();
        amount.is_finite().then(|| UsageEstimate {
            currency: self.currency.clone(),
            amount,
        })
    }
}

#[derive(Clone, Copy, Default, Deserialize)]
pub struct TokenUsage {
    pub prompt_tokens: Option<u64>,
    pub completion_tokens: Option<u64>,
    pub total_tokens: Option<u64>,
    pub cached_tokens: Option<u64>,
}

impl TokenUsage {
    pub fn from_json(value: &Value) -> Self {
        Self {
            prompt_tokens: value["prompt_tokens"]
                .as_u64()
                .or_else(|| value["input_tokens"].as_u64()),
            completion_tokens: value["completion_tokens"]
                .as_u64()
                .or_else(|| value["output_tokens"].as_u64()),
            total_tokens: value["total_tokens"].as_u64(),
            cached_tokens: value["prompt_tokens_details"]["cached_tokens"]
                .as_u64()
                .or_else(|| value["input_tokens_details"]["cached_tokens"].as_u64())
                .or_else(|| value["cache_read_input_tokens"].as_u64())
                .or_else(|| value["prompt_cache_hit_tokens"].as_u64()),
        }
    }

    #[cfg(feature = "server")]
    pub fn update(&mut self, incoming: Self) {
        self.prompt_tokens = incoming.prompt_tokens.or(self.prompt_tokens);
        self.completion_tokens = incoming.completion_tokens.or(self.completion_tokens);
        self.total_tokens = incoming.total_tokens.or(self.total_tokens);
        self.cached_tokens = incoming.cached_tokens.or(self.cached_tokens);
    }
}

#[derive(Clone, Copy, Default)]
struct CacheUsage {
    read: Option<u64>,
    write: Option<u64>,
    separate_input: bool,
}

impl CacheUsage {
    fn observe(&mut self, usage: &Value) {
        self.read = usage["prompt_tokens_details"]["cached_tokens"]
            .as_u64()
            .or_else(|| usage["input_tokens_details"]["cached_tokens"].as_u64())
            .or_else(|| usage["cache_read_input_tokens"].as_u64())
            .or_else(|| usage["prompt_cache_hit_tokens"].as_u64())
            .or(self.read);
        self.write = usage["cache_creation_input_tokens"].as_u64().or(self.write);
    }

    fn measured_input(self, usage: TokenUsage) -> Option<u64> {
        let read = self.read?;
        let mut input = usage.prompt_tokens?;
        if self.separate_input {
            input = input.checked_add(read)?.checked_add(self.write?)?;
        }
        (input > 0 && read <= input).then_some(input)
    }
}

pub(super) struct Ledger {
    path: PathBuf,
    sender: SyncSender<(Sample, SampleBody)>,
    state: Arc<State>,
}

#[derive(Default)]
struct State {
    available: AtomicBool,
    pending: AtomicU64,
    dropped: AtomicU64,
    write_errors: AtomicU64,
    #[cfg(feature = "server")]
    raw_buffers: AtomicU64,
}

struct Sample {
    provider: String,
    model: String,
    operation: &'static str,
}

enum SampleBody {
    Parsed(SampleUsage),
    Interrupted,
    #[cfg(feature = "server")]
    Raw {
        sse: bool,
        chunks: Vec<(bytes::Bytes, i64)>,
        _buffer: RawBuffer,
    },
}

#[derive(Default)]
struct SampleUsage {
    tokens: TokenUsage,
    cache: CacheUsage,
    first_text_ms: Option<i64>,
}

#[cfg(feature = "server")]
struct RawBuffer(Arc<State>);

#[cfg(feature = "server")]
impl Drop for RawBuffer {
    fn drop(&mut self) {
        self.0.raw_buffers.fetch_sub(1, Ordering::Relaxed);
    }
}

#[derive(Serialize)]
pub struct UsageReport {
    pub period: UsagePeriod,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub from: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub to: String,
    pub models: Vec<UsageRow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub days: Option<Vec<UsageDay>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spikes: Option<Vec<UsageSpike>>,
    pub available: bool,
    pub pending: u64,
    pub dropped: u64,
    pub write_errors: u64,
}

#[derive(Serialize)]
pub struct UsageDay {
    pub date: String,
    pub total_tokens: Option<i64>,
    pub estimated_costs: Vec<UsageEstimate>,
}

fn summarize_days(rows: &[UsageRow]) -> Vec<UsageDay> {
    let mut days = BTreeMap::<&str, (Option<i64>, BTreeMap<&str, f64>)>::new();
    for row in rows {
        let Some(date) = row.date.as_deref() else { continue };
        let (tokens, costs) = days.entry(date).or_default();
        if let Some(total) = row.total_tokens {
            *tokens = Some(tokens.unwrap_or(0).saturating_add(total));
        }
        if let Some(estimate) = &row.estimated_cost {
            *costs.entry(&estimate.currency).or_default() += estimate.amount;
        }
    }
    days.into_iter()
        .rev()
        .map(|(date, (total_tokens, costs))| UsageDay {
            date: date.into(),
            total_tokens,
            estimated_costs: costs
                .into_iter()
                .filter(|(_, amount)| amount.is_finite())
                .map(|(currency, amount)| UsageEstimate { currency: currency.into(), amount })
                .collect(),
        })
        .collect()
}

#[derive(Serialize)]
pub struct UsageSpike {
    pub date: String,
    pub total_tokens: i64,
    pub baseline_tokens: f64,
    pub ratio: f64,
}

fn find_spikes(days: BTreeMap<String, i64>) -> Vec<UsageSpike> {
    let days: Vec<_> = days.into_iter().collect();
    let mut spikes = Vec::new();
    // ponytail: reuse Blue's defaults and rank by ratio. Keep these fixed until a report needs tuning.
    for (index, (date, total)) in days.iter().enumerate().skip(3) {
        if *total < 50_000 {
            continue;
        }
        let previous = &days[index.saturating_sub(7)..index];
        let sum: f64 = previous.iter().map(|(_, tokens)| *tokens as f64).sum();
        let baseline = sum / previous.len() as f64;
        if baseline > 0.0 && *total as f64 >= baseline * 2.5 {
            spikes.push(UsageSpike {
                date: date.clone(),
                total_tokens: *total,
                baseline_tokens: baseline,
                ratio: *total as f64 / baseline,
            });
        }
    }
    spikes.sort_unstable_by(|a, b| {
        b.ratio
            .total_cmp(&a.ratio)
            .then_with(|| b.date.cmp(&a.date))
    });
    spikes.truncate(8);
    spikes
}

#[derive(Clone, Copy, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum UsagePeriod {
    #[default]
    All,
    Today,
    #[serde(rename = "7d")]
    Week,
    #[serde(rename = "30d")]
    Month,
    Custom,
}

impl UsagePeriod {
    fn days(self) -> Option<i64> {
        match self {
            Self::All | Self::Custom => None,
            Self::Today => Some(1),
            Self::Week => Some(7),
            Self::Month => Some(30),
        }
    }
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
pub struct UsageQuery {
    pub period: UsagePeriod,
    pub from: String,
    pub to: String,
    pub provider: String,
    pub model: String,
    pub daily: bool,
    pub spikes: bool,
}

#[derive(Debug)]
pub struct UsageRangeError(&'static str);

impl std::fmt::Display for UsageRangeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for UsageRangeError {}

impl UsageQuery {
    fn custom_days(&self) -> Result<(Option<i64>, Option<i64>)> {
        if self.period != UsagePeriod::Custom {
            ensure!(
                self.from.is_empty() && self.to.is_empty(),
                UsageRangeError("填写起止日期时请选择自选日期")
            );
            return Ok((None, None));
        }
        // ponytail: reuse SQLite's calendar on the report path, including leap days.
        let db = Connection::open_in_memory()?;
        let (from, to): (Option<i64>, Option<i64>) = db.query_row(
            "SELECT CASE WHEN date(?1, '+0 days') = ?1 THEN unixepoch(?1) / 86400 END,
                    CASE WHEN date(?2, '+0 days') = ?2 THEN unixepoch(?2) / 86400 END",
            params![self.from, self.to],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let from = from.ok_or(UsageRangeError("请填写有效的开始日期（YYYY-MM-DD）"))?;
        let to = to.ok_or(UsageRangeError("请填写有效的结束日期（YYYY-MM-DD）"))?;
        ensure!(from <= to, UsageRangeError("结束日期须等于或晚于开始日期"));
        Ok((Some(from), Some(to)))
    }
}

#[derive(Serialize)]
pub struct UsageEstimate {
    pub currency: String,
    pub amount: f64,
}

#[derive(Serialize)]
pub struct UsageRow {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    pub provider: String,
    pub model: String,
    pub operation: String,
    pub responses: i64,
    pub with_usage: i64,
    pub interrupted: i64,
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    pub total_tokens: Option<i64>,
    pub cache_read_tokens: Option<i64>,
    pub cache_write_tokens: Option<i64>,
    pub cache_hits: i64,
    pub cache_misses: i64,
    pub cache_sample_read_tokens: i64,
    pub cache_sample_input_tokens: i64,
    pub first_text_samples: i64,
    pub first_text_total_ms: i64,
    pub updated_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estimated_cost: Option<UsageEstimate>,
}

impl UsageRow {
    fn add(&mut self, row: Self) {
        let add =
            |a: Option<i64>, b: Option<i64>| a.map(|a| a.saturating_add(b.unwrap_or(0))).or(b);
        self.responses = self.responses.saturating_add(row.responses);
        self.with_usage = self.with_usage.saturating_add(row.with_usage);
        self.interrupted = self.interrupted.saturating_add(row.interrupted);
        self.input_tokens = add(self.input_tokens, row.input_tokens);
        self.output_tokens = add(self.output_tokens, row.output_tokens);
        self.total_tokens = add(self.total_tokens, row.total_tokens);
        self.cache_read_tokens = add(self.cache_read_tokens, row.cache_read_tokens);
        self.cache_write_tokens = add(self.cache_write_tokens, row.cache_write_tokens);
        self.cache_hits = self.cache_hits.saturating_add(row.cache_hits);
        self.cache_misses = self.cache_misses.saturating_add(row.cache_misses);
        self.cache_sample_read_tokens = self
            .cache_sample_read_tokens
            .saturating_add(row.cache_sample_read_tokens);
        self.cache_sample_input_tokens = self
            .cache_sample_input_tokens
            .saturating_add(row.cache_sample_input_tokens);
        self.first_text_samples = self.first_text_samples.saturating_add(row.first_text_samples);
        self.first_text_total_ms = self.first_text_total_ms.saturating_add(row.first_text_total_ms);
        self.updated_at = self.updated_at.max(row.updated_at);
    }
}

pub struct UsageRecorder {
    ledger: Arc<Ledger>,
    sample: Option<Sample>,
    cache: CacheUsage,
    started: Instant,
    first_text_ms: Option<i64>,
}

impl Ledger {
    pub(super) fn start(path: PathBuf) -> Self {
        let (sender, receiver) = mpsc::sync_channel::<(Sample, SampleBody)>(24);
        let state = Arc::new(State::default());
        let worker_path = path.clone();
        let worker_state = state.clone();
        let worker = thread::Builder::new()
            .name("mocon-model-usage".into())
            .spawn(move || {
                let db = match Self::open(&worker_path) {
                    Ok(db) => db,
                    Err(error) => {
                        worker_state.write_errors.fetch_add(1, Ordering::Relaxed);
                        eprintln!("无法启用模型用量库：{error:#}");
                        // Drain any initial samples and keep accepting discards until the gateway closes.
                        for _ in receiver {
                            worker_state.pending.fetch_sub(1, Ordering::Relaxed);
                            worker_state.dropped.fetch_add(1, Ordering::Relaxed);
                        }
                        return;
                    }
                };
                worker_state.available.store(true, Ordering::Release);
                while let Ok(first) = receiver.recv() {
                    // Parse and release raw buffers before opening the write transaction.
                    let batch: Vec<_> = std::iter::once(first)
                        .chain(receiver.try_iter().take(23))
                        .map(|(sample, body)| (sample, body.parse()))
                        .collect();
                    let count = batch.len() as u64;
                    let write = (|| -> Result<()> {
                        let tx = db.unchecked_transaction()?;
                        for (sample, usage) in batch {
                            sample.save(&tx, usage)?;
                        }
                        tx.commit()?;
                        Ok(())
                    })();
                    if write.is_err() {
                        worker_state
                            .write_errors
                            .fetch_add(count, Ordering::Relaxed);
                    }
                    worker_state.pending.fetch_sub(count, Ordering::Release);
                }
            });
        if let Err(error) = worker {
            state.write_errors.fetch_add(1, Ordering::Relaxed);
            eprintln!("无法启动模型用量统计：{error}");
        }
        Self {
            path,
            sender,
            state,
        }
    }

    fn open(path: &Path) -> Result<Connection> {
        match path.symlink_metadata() {
            Ok(info) => ensure!(info.is_file(), "模型用量库须为普通文件"),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        let mut db = Connection::open(path).context("无法打开模型用量库")?;
        db.busy_timeout(Duration::from_millis(150))?;
        {
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let owner: i64 = tx.pragma_query_value(None, "application_id", |row| row.get(0))?;
            if owner == 0 {
                let empty: bool = tx.query_row(
                    "SELECT NOT EXISTS (SELECT 1 FROM sqlite_schema WHERE name NOT GLOB 'sqlite_*')",
                    [], |row| row.get(0),
                )?;
                ensure!(empty, "用量库路径指向另一个 SQLite 数据库");
                tx.pragma_update(None, "application_id", APP_ID)?;
            } else {
                ensure!(owner == APP_ID, "用量库路径指向另一个 SQLite 数据库");
            }
            tx.execute_batch("CREATE TABLE IF NOT EXISTS usage (
                provider TEXT NOT NULL, model TEXT NOT NULL, operation TEXT NOT NULL,
                responses INTEGER NOT NULL, with_usage INTEGER NOT NULL, interrupted INTEGER NOT NULL,
                input_tokens INTEGER, output_tokens INTEGER, total_tokens INTEGER,
                updated_at INTEGER NOT NULL DEFAULT (unixepoch()),
                PRIMARY KEY (provider, model, operation)
            );")?;
            let version: i64 = tx.pragma_query_value(None, "user_version", |row| row.get(0))?;
            if version == 0 {
                tx.execute_batch(
                    "ALTER TABLE usage ADD COLUMN cache_read_tokens INTEGER;
                     ALTER TABLE usage ADD COLUMN cache_write_tokens INTEGER;",
                )?;
            }
            if version < 2 {
                tx.execute_batch(
                    "CREATE TABLE usage_daily (
                        utc_day INTEGER NOT NULL,
                        provider TEXT NOT NULL, model TEXT NOT NULL, operation TEXT NOT NULL,
                        responses INTEGER NOT NULL, with_usage INTEGER NOT NULL, interrupted INTEGER NOT NULL,
                        input_tokens INTEGER, output_tokens INTEGER, total_tokens INTEGER,
                        cache_read_tokens INTEGER, cache_write_tokens INTEGER,
                        updated_at INTEGER NOT NULL DEFAULT (unixepoch()),
                        PRIMARY KEY (utc_day, provider, model, operation)
                     ) WITHOUT ROWID;",
                )?;
            }
            if version < 3 {
                // Old aggregates cannot tell how many responses reported a cache hit.
                tx.execute_batch(
                    "ALTER TABLE usage_daily ADD COLUMN cache_hits INTEGER NOT NULL DEFAULT 0;
                     ALTER TABLE usage_daily ADD COLUMN cache_misses INTEGER NOT NULL DEFAULT 0;
                     ALTER TABLE usage_daily ADD COLUMN cache_sample_read_tokens INTEGER NOT NULL DEFAULT 0;
                     ALTER TABLE usage_daily ADD COLUMN cache_sample_input_tokens INTEGER NOT NULL DEFAULT 0;",
                )?;
            }
            if version < 4 {
                tx.execute_batch(
                    "ALTER TABLE usage_daily ADD COLUMN first_text_samples INTEGER NOT NULL DEFAULT 0;
                     ALTER TABLE usage_daily ADD COLUMN first_text_total_ms INTEGER NOT NULL DEFAULT 0;
                     PRAGMA user_version = 4;",
                )?;
            }
            tx.commit()?;
        }
        db.pragma_update(None, "journal_mode", "WAL")?;
        // ponytail: best-effort totals may lose recent writes on power loss. Use FULL for durable accounting.
        db.pragma_update(None, "synchronous", "NORMAL")?;
        Ok(db)
    }

    pub(super) fn recorder(
        self: &Arc<Self>,
        provider: &str,
        model: &str,
        operation: &'static str,
        started: Instant,
    ) -> UsageRecorder {
        UsageRecorder {
            ledger: self.clone(),
            cache: CacheUsage::default(),
            started,
            first_text_ms: None,
            sample: Some(Sample {
                provider: provider.into(),
                model: model.into(),
                operation,
            }),
        }
    }

    pub(super) fn report(&self, filter: UsageQuery) -> Result<UsageReport> {
        let (from_day, to_day) = filter.custom_days()?;
        let available = self.state.available.load(Ordering::Acquire);
        let mut models: Vec<UsageRow> = Vec::new();
        let mut daily_totals = filter.spikes.then(BTreeMap::<String, i64>::new);
        if available {
            let db = Connection::open_with_flags(&self.path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            db.busy_timeout(Duration::from_millis(150))?;
            let owner: i64 = db.pragma_query_value(None, "application_id", |row| row.get(0))?;
            ensure!(owner == APP_ID, "用量库路径指向另一个 SQLite 数据库");
            // ponytail: keep one write per sample. Fold the daily rows only when
            // somebody reads a report. Cache all-time totals if this scan gets large.
            let mut query = db.prepare("SELECT * FROM (
                SELECT provider, model, operation, responses, with_usage, interrupted,
                input_tokens, output_tokens, total_tokens, cache_read_tokens, cache_write_tokens, updated_at,
                cache_hits, cache_misses, cache_sample_read_tokens, cache_sample_input_tokens,
                first_text_samples, first_text_total_ms,
                CASE WHEN ?4 OR ?7 THEN date(utc_day * 86400, 'unixepoch') END AS date
                FROM usage_daily
                WHERE utc_day BETWEEN COALESCE(?5, CASE WHEN ?1 IS NULL THEN 0 ELSE unixepoch() / 86400 - ?1 + 1 END)
                    AND COALESCE(?6, CASE WHEN ?1 IS NULL THEN 9223372036854775807 ELSE unixepoch() / 86400 END)
                    AND (?2 = '' OR provider = ?2) AND (?3 = '' OR model = ?3)
                UNION ALL
                SELECT provider, model, operation, responses, with_usage, interrupted,
                input_tokens, output_tokens, total_tokens, cache_read_tokens, cache_write_tokens, updated_at,
                0, 0, 0, 0, 0, 0, NULL
                FROM usage WHERE ?1 IS NULL AND ?5 IS NULL
                    AND (?2 = '' OR provider = ?2) AND (?3 = '' OR model = ?3)
                ) ORDER BY CASE WHEN ?4 THEN date END DESC, provider, model, operation")?;
            let rows = query.query_map(
                params![
                    filter.period.days(),
                    filter.provider,
                    filter.model,
                    filter.daily,
                    from_day,
                    to_day,
                    filter.spikes
                ],
                |row| {
                    Ok(UsageRow {
                        provider: row.get(0)?,
                        model: row.get(1)?,
                        operation: row.get(2)?,
                        responses: row.get(3)?,
                        with_usage: row.get(4)?,
                        interrupted: row.get(5)?,
                        input_tokens: row.get(6)?,
                        output_tokens: row.get(7)?,
                        total_tokens: row.get(8)?,
                        cache_read_tokens: row.get(9)?,
                        cache_write_tokens: row.get(10)?,
                        updated_at: row.get(11)?,
                        cache_hits: row.get(12)?,
                        cache_misses: row.get(13)?,
                        cache_sample_read_tokens: row.get(14)?,
                        cache_sample_input_tokens: row.get(15)?,
                        first_text_samples: row.get(16)?,
                        first_text_total_ms: row.get(17)?,
                        date: row.get(18)?,
                        estimated_cost: None,
                    })
                },
            )?;
            for row in rows {
                let mut row = row?;
                if let Some(days) = &mut daily_totals
                    && let (Some(date), Some(tokens)) = (&row.date, row.total_tokens)
                {
                    let total = days.entry(date.clone()).or_default();
                    *total = total.saturating_add(tokens);
                }
                if !filter.daily {
                    row.date = None;
                }
                if let Some(previous) = models.last_mut()
                    && previous.date == row.date
                    && (&previous.provider, &previous.model, &previous.operation)
                        == (&row.provider, &row.model, &row.operation)
                {
                    previous.add(row);
                } else {
                    models.push(row);
                }
            }
        }
        // ponytail: match the small configured rate list only when viewing a report.
        if !models.is_empty()
            && let Some(directory) = self.path.parent()
            && let Ok(manifest) = read_manifest(&directory.join("plugins/model-usage"))
        {
            for row in &mut models {
                row.estimated_cost = manifest
                    .rates
                    .iter()
                    .find(|rate| {
                        (&rate.provider, &rate.model, &rate.operation)
                            == (&row.provider, &row.model, &row.operation)
                    })
                    .and_then(|rate| rate.estimate(row));
            }
        }
        Ok(UsageReport {
            period: filter.period,
            from: filter.from,
            to: filter.to,
            days: filter.daily.then(|| summarize_days(&models)),
            models,
            spikes: daily_totals.map(find_spikes),
            available,
            pending: self.state.pending.load(Ordering::Acquire),
            dropped: self.state.dropped.load(Ordering::Relaxed),
            write_errors: self.state.write_errors.load(Ordering::Relaxed),
        })
    }

    fn submit(&self, sample: Sample, body: SampleBody) {
        self.state.pending.fetch_add(1, Ordering::Relaxed);
        if self.sender.try_send((sample, body)).is_err() {
            self.state.pending.fetch_sub(1, Ordering::Relaxed);
            self.state.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }
}

impl UsageRecorder {
    pub fn finish(mut self, usage: TokenUsage) {
        self.finish_with(SampleBody::Parsed(SampleUsage {
            tokens: usage,
            cache: self.cache,
            first_text_ms: self.first_text_ms,
        }));
    }

    pub fn observe_text(&mut self, text: &str) {
        if self.first_text_ms.is_none() && visible_text(text) {
            self.first_text_ms = Some(self.elapsed_ms());
        }
    }

    fn elapsed_ms(&self) -> i64 {
        i64::try_from(self.started.elapsed().as_millis()).unwrap_or(i64::MAX)
    }

    pub fn observe_cache(&mut self, protocol: ChatProtocol, packet: &Value) {
        let usage = match protocol {
            ChatProtocol::OpenaiChat => packet.get("usage"),
            ChatProtocol::OpenaiResponses => packet["response"]
                .get("usage")
                .or_else(|| packet.get("usage")),
            ChatProtocol::AnthropicMessages => {
                self.cache.separate_input = true;
                packet["message"]
                    .get("usage")
                    .or_else(|| packet.get("usage"))
            }
            ChatProtocol::Gemini => {
                self.cache.read = packet["usageMetadata"]["cachedContentTokenCount"]
                    .as_u64()
                    .or(self.cache.read);
                return;
            }
        };
        if let Some(usage) = usage {
            self.cache.observe(usage);
        }
    }

    #[cfg(feature = "server")]
    pub fn observe_raw(
        self,
        upstream: impl futures_util::Stream<Item = reqwest::Result<bytes::Bytes>>,
        sse: bool,
    ) -> impl futures_util::Stream<Item = reqwest::Result<bytes::Bytes>> {
        use futures_util::{StreamExt, stream};
        use std::task::Poll;

        // ponytail: cap whole-response sampling. Add incremental parsing if larger streams need coverage.
        if self
            .ledger
            .state
            .raw_buffers
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |in_use| {
                (in_use < 4).then_some(in_use + 1)
            })
            .is_err()
        {
            self.discard();
            return upstream.left_stream();
        }
        let buffer = RawBuffer(self.ledger.state.clone());
        let mut capture = Some((self, Vec::new(), RAW_LIMIT, buffer));
        let mut upstream = Box::pin(upstream);
        stream::poll_fn(move |cx| {
            let next = upstream.as_mut().poll_next(cx);
            if let Some((recorder, chunks, remaining, _)) = &mut capture {
                match &next {
                    // Retain shared byte chunks. Only the usage worker parses them.
                    Poll::Ready(Some(Ok(chunk)))
                        if chunk.len() <= *remaining && chunks.len() < 4096 =>
                    {
                        *remaining -= chunk.len();
                        let elapsed = if sse { recorder.elapsed_ms() } else { 0 };
                        chunks.push((chunk.clone(), elapsed));
                    }
                    Poll::Ready(Some(Ok(_))) => {
                        if let Some((recorder, _, _, _)) = capture.take() {
                            recorder.discard();
                        }
                    }
                    Poll::Ready(Some(Err(_))) => {
                        capture = None;
                    }
                    Poll::Ready(None) => {
                        if let Some((mut recorder, chunks, _, buffer)) = capture.take() {
                            recorder.finish_with(SampleBody::Raw {
                                sse,
                                chunks,
                                _buffer: buffer,
                            });
                        }
                    }
                    Poll::Pending => {}
                }
            }
            next
        })
        .right_stream()
    }

    #[cfg(feature = "server")]
    fn discard(mut self) {
        if self.sample.take().is_some() {
            self.ledger.state.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn finish_with(&mut self, body: SampleBody) {
        if let Some(sample) = self.sample.take() {
            self.ledger.submit(sample, body);
        }
    }
}

impl Drop for UsageRecorder {
    fn drop(&mut self) {
        self.finish_with(SampleBody::Interrupted);
    }
}

fn visible_text(text: &str) -> bool {
    !text.trim().is_empty()
}

impl SampleBody {
    fn parse(self) -> Option<SampleUsage> {
        match self {
            Self::Parsed(usage) => Some(usage),
            Self::Interrupted => None,
            #[cfg(feature = "server")]
            Self::Raw {
                sse,
                chunks,
                _buffer,
            } => raw_usage(sse, chunks),
        }
    }
}

impl Sample {
    fn save(self, db: &Connection, usage: Option<SampleUsage>) -> Result<()> {
        let completed = usage.is_some();
        let SampleUsage { tokens: usage, cache, first_text_ms } = usage.unwrap_or_default();
        let count = |value: Option<u64>| value.and_then(|value| i64::try_from(value).ok());
        let input = count(usage.prompt_tokens);
        let output = count(usage.completion_tokens);
        let total = count(usage.total_tokens);
        let read = count(cache.read);
        let write = count(cache.write);
        // ponytail: count only explicit cache reports, and only paired token counts for reuse.
        let hit = read.is_some_and(|read| read > 0);
        let miss = read == Some(0);
        let sample_input = count(cache.measured_input(usage)).unwrap_or(0);
        let sample_read = if sample_input > 0 {
            read.unwrap_or(0)
        } else {
            0
        };
        let reported = [input, output, total, read, write]
            .iter()
            .any(Option::is_some);
        db.prepare_cached(
            "INSERT INTO usage_daily(utc_day, provider, model, operation, responses, with_usage, interrupted,
                input_tokens, output_tokens, total_tokens, cache_read_tokens, cache_write_tokens,
                cache_hits, cache_misses, cache_sample_read_tokens, cache_sample_input_tokens,
                first_text_samples, first_text_total_ms)
             VALUES (unixepoch() / 86400, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
             ON CONFLICT(utc_day, provider, model, operation) DO UPDATE SET
                responses = responses + excluded.responses, with_usage = with_usage + excluded.with_usage,
                interrupted = interrupted + excluded.interrupted, updated_at = unixepoch(),
                cache_hits = min(cache_hits, 9223372036854775807 - excluded.cache_hits) + excluded.cache_hits,
                cache_misses = min(cache_misses, 9223372036854775807 - excluded.cache_misses) + excluded.cache_misses,
                cache_sample_read_tokens = min(cache_sample_read_tokens, 9223372036854775807 - excluded.cache_sample_read_tokens) + excluded.cache_sample_read_tokens,
                cache_sample_input_tokens = min(cache_sample_input_tokens, 9223372036854775807 - excluded.cache_sample_input_tokens) + excluded.cache_sample_input_tokens,
                first_text_samples = min(first_text_samples, 9223372036854775807 - excluded.first_text_samples) + excluded.first_text_samples,
                first_text_total_ms = min(first_text_total_ms, 9223372036854775807 - excluded.first_text_total_ms) + excluded.first_text_total_ms,
                input_tokens = CASE WHEN excluded.input_tokens IS NULL THEN input_tokens
                    ELSE min(coalesce(input_tokens, 0), 9223372036854775807 - excluded.input_tokens) + excluded.input_tokens END,
                output_tokens = CASE WHEN excluded.output_tokens IS NULL THEN output_tokens
                    ELSE min(coalesce(output_tokens, 0), 9223372036854775807 - excluded.output_tokens) + excluded.output_tokens END,
                total_tokens = CASE WHEN excluded.total_tokens IS NULL THEN total_tokens
                    ELSE min(coalesce(total_tokens, 0), 9223372036854775807 - excluded.total_tokens) + excluded.total_tokens END,
                cache_read_tokens = CASE WHEN excluded.cache_read_tokens IS NULL THEN cache_read_tokens
                    ELSE min(coalesce(cache_read_tokens, 0), 9223372036854775807 - excluded.cache_read_tokens) + excluded.cache_read_tokens END,
                cache_write_tokens = CASE WHEN excluded.cache_write_tokens IS NULL THEN cache_write_tokens
                    ELSE min(coalesce(cache_write_tokens, 0), 9223372036854775807 - excluded.cache_write_tokens) + excluded.cache_write_tokens END",
        )?
        .execute(
            params![self.provider, self.model, self.operation, completed, reported, !completed,
                input, output, total, read, write, hit, miss, sample_read, sample_input,
                first_text_ms.is_some(), first_text_ms.unwrap_or(0)],
        )?;
        Ok(())
    }
}

#[cfg(feature = "server")]
#[derive(Default, Deserialize)]
struct RawPacket {
    #[serde(rename = "type")]
    kind: Option<String>,
    error: Option<serde::de::IgnoredAny>,
    usage: Option<Value>,
    response: Option<RawResponse>,
    choices: Option<Vec<RawChoice>>,
    #[serde(default)]
    delta: Value,
}

#[cfg(feature = "server")]
#[derive(Deserialize)]
struct RawResponse {
    usage: Option<Value>,
    #[serde(default)]
    output: Value,
}

#[cfg(feature = "server")]
#[derive(Deserialize)]
struct RawChoice {
    finish_reason: Option<String>,
    #[serde(default)]
    delta: Value,
    #[serde(default)]
    message: Value,
}

#[cfg(feature = "server")]
impl RawPacket {
    fn usage(&self) -> Option<&Value> {
        self.response
            .as_ref()
            .and_then(|response| response.usage.as_ref())
            .or(self.usage.as_ref())
    }

    fn has_text(&self) -> bool {
        (self.kind.as_deref() == Some("response.output_text.delta")
            && self.delta.as_str().is_some_and(visible_text))
            || self.choices.iter().flatten().any(|choice| {
                [&choice.delta, &choice.message]
                    .into_iter()
                    .any(|part| part["content"].as_str().is_some_and(visible_text))
            })
            || self.response.as_ref().and_then(|response| response.output.as_array())
                .into_iter().flatten().filter(|item| item["type"] == "message")
                .flat_map(|item| item["content"].as_array().into_iter().flatten())
                .any(|part| part["type"] == "output_text" && part["text"].as_str().is_some_and(visible_text))
    }
}

#[cfg(feature = "server")]
fn raw_usage(sse: bool, chunks: Vec<(bytes::Bytes, i64)>) -> Option<SampleUsage> {
    use eventsource_stream::Eventsource;
    use futures_util::{FutureExt, StreamExt, stream};
    use std::cell::Cell;
    let mut cache = CacheUsage::default();
    if !sse {
        // Parse single-chunk bodies without copying.
        let packet: RawPacket = match chunks.as_slice() {
            [(chunk, _)] => serde_json::from_slice(chunk),
            _ => {
                let mut body = Vec::with_capacity(chunks.iter().map(|(chunk, _)| chunk.len()).sum());
                for (chunk, _) in chunks {
                    body.extend_from_slice(&chunk);
                }
                serde_json::from_slice(&body)
            }
        }
        .unwrap_or_default();
        return packet.error.is_none().then(|| {
            let usage = packet.usage().unwrap_or(&Value::Null);
            cache.observe(usage);
            SampleUsage { tokens: TokenUsage::from_json(usage), cache, first_text_ms: None }
        });
    }
    // ponytail: timestamp the transport chunk that completes an SSE event. Parse the
    // existing bounded capture on the worker, so reading its contents never gates forwarding.
    let elapsed = Cell::new(0);
    let mut events = Box::pin(stream::iter(chunks.into_iter().map(|(chunk, time)| {
        elapsed.set(time);
        Ok::<_, std::convert::Infallible>(chunk)
    })).eventsource());
    let mut usage = TokenUsage::default();
    let mut first_text_ms = None;
    let mut finished = false;
    while let Some(event) = events.next().now_or_never().flatten() {
        let event = event.ok()?;
        if event.data == "[DONE]" {
            finished = true;
            break;
        }
        let Ok(packet) = serde_json::from_str::<RawPacket>(&event.data) else {
            continue;
        };
        if packet.error.is_some() || packet.kind.as_deref() == Some("response.failed") {
            return None;
        }
        if first_text_ms.is_none() && packet.has_text() {
            first_text_ms = Some(elapsed.get());
        }
        if let Some(fields) = packet.usage() {
            usage.update(TokenUsage::from_json(fields));
            cache.observe(fields);
        }
        finished |= matches!(
            packet.kind.as_deref(),
            Some("response.completed" | "response.incomplete")
        ) || packet
            .choices
            .is_some_and(|choices| choices.iter().any(|choice| choice.finish_reason.is_some()));
    }
    finished.then_some(SampleUsage { tokens: usage, cache, first_text_ms })
}

#[cfg(all(test, feature = "server"))]
mod tests {
    use super::*;
    use bytes::Bytes;
    use futures_util::{FutureExt, StreamExt, stream};

    #[test]
    fn raw_usage_reads_counts_from_split_bodies_and_stream_frames() {
        let body = vec![
            (Bytes::from_static(br#"{"data":[{"b64_json":"abc"}],"usage":{"total_tokens":"#), 0),
            (Bytes::from_static(br#"12,"prompt_tokens_details":{"cached_tokens":0}}}"#), 0),
        ];
        let sample = raw_usage(false, body).unwrap();
        assert_eq!(sample.tokens.total_tokens, Some(12));
        assert_eq!(sample.cache.read, Some(0));
        assert_eq!(sample.cache.write, None);
        assert_eq!(sample.first_text_ms, None);

        let frame = Bytes::from_static(
            b"data: {\"type\":\"response.completed\",\"error\":null,\"response\":{\"output\":[{\"text\":\"ignored\"}],\"usage\":{\"input_tokens\":9,\"output_tokens\":3,\"total_tokens\":12}}}\n\n",
        );
        let reasoning = Bytes::from_static(b"data: {\"type\":\"response.reasoning_summary_text.delta\",\"delta\":\"thinking\"}\n\n");
        let text = Bytes::from_static(b"data: {\"type\":\"response.output_text.delta\",\"delta\":\"hello\"}\n\n");
        let sample = raw_usage(true, vec![(reasoning, 20), (text, 32), (frame, 50)]).unwrap();
        assert_eq!(sample.tokens.prompt_tokens, Some(9));
        assert_eq!(sample.tokens.completion_tokens, Some(3));
        assert_eq!(sample.tokens.total_tokens, Some(12));
        assert_eq!(sample.first_text_ms, Some(32));
        assert!(raw_usage(false, vec![(Bytes::from_static(br#"{"error":{"code":1}}"#), 0)]).is_none());

        let chunks = [
            (b"data: {\"choices\":[{\"delta\":{\"role\":\"assistant\",\"reasoning_content\":\"thought\",\"content\":\" \"}}]}\n\n".as_slice(), 15),
            (b"data: {\"choices\":[{\"delta\":{\"content\":\"hel".as_slice(), 25),
            (b"lo\"}}]}\n\n".as_slice(), 40),
            (b"data: {\"choices\":[{\"delta\":{\"content\":\" again\"},\"finish_reason\":\"stop\"}]}\n\n".as_slice(), 65),
        ];
        let sample = raw_usage(true, chunks.into_iter().map(|(chunk, ms)| (Bytes::from_static(chunk), ms)).collect()).unwrap();
        assert_eq!(sample.first_text_ms, Some(40));

        let message = Bytes::from_static(b"data: {\"choices\":[{\"message\":{\"content\":\"whole message\"},\"finish_reason\":\"stop\"}]}\n\n");
        assert_eq!(raw_usage(true, vec![(message, 42)]).unwrap().first_text_ms, Some(42));
    }

    #[test]
    fn oversized_response_releases_usage_slot_before_stream_ends() {
        let (sender, receiver) = mpsc::sync_channel(1);
        let ledger = Arc::new(Ledger {
            path: PathBuf::new(),
            sender,
            state: Arc::default(),
        });
        let first = Bytes::from(vec![b'a'; RAW_LIMIT]);
        let last = Bytes::from_static(b"b");
        let upstream = stream::iter([Ok(first.clone()), Ok(last.clone())]).chain(stream::pending());
        let mut observed = std::pin::pin!(
            ledger
                .recorder("local", "fixture", "chat", Instant::now())
                .observe_raw(upstream, false)
        );

        assert!(observed.next().now_or_never().unwrap().unwrap().unwrap() == first);
        assert_eq!(ledger.state.raw_buffers.load(Ordering::Relaxed), 1);
        assert_eq!(
            observed.next().now_or_never().unwrap().unwrap().unwrap(),
            last
        );
        assert!(observed.next().now_or_never().is_none());
        assert_eq!(ledger.state.raw_buffers.load(Ordering::Relaxed), 0);
        assert_eq!(ledger.state.dropped.load(Ordering::Relaxed), 1);
        assert!(receiver.try_recv().is_err());
    }
}
