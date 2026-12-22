use crate::{
    plugins::Workflow,
    run::{
        self, Checkpoint, Run, RunStatus, Turn,
        knowledge_review::{Mode, Review},
    },
    store::{History, Record, knowledge::Page},
};
use anyhow::{Context, Result, ensure};
use jiff::{
    SignedDuration, Span, Timestamp,
    civil::{Date, Time},
    tz::TimeZone,
};
use model_gateway::Gateway;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, path::Path, time::Duration};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    kind: String,
}

pub(super) fn load(path: &Path) -> Result<()> {
    let bytes = super::plugin_file(&path.join("scheduler.toml"), 4096)?;
    let manifest: Manifest = toml::from_str(std::str::from_utf8(&bytes)?)?;
    ensure!(
        manifest.version == 1 && manifest.kind == "scheduler",
        "不支持的计划任务清单"
    );
    Ok(())
}

#[derive(Clone, Deserialize, Eq, PartialEq, Serialize)]
pub struct Input {
    pub prompt: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub model: String,
    pub workflow: Option<String>,
    pub source_turn: Option<i64>,
    pub goal: bool,
    pub scope: u64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reminder: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calendar: Option<Calendar>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub group_runs: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_paired_run: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub knowledge_review: Option<KnowledgeReview>,
}

#[derive(Clone, Copy, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct KnowledgeReview {
    pub page_id: i64,
    pub revision: i64,
}

impl KnowledgeReview {
    #[cfg(feature = "desktop")]
    pub(crate) fn selected(page: &crate::store::knowledge::Summary) -> Self {
        Self {
            page_id: page.id,
            revision: page.revision,
        }
    }

    fn page(self, history: &History) -> Result<Page> {
        if self.page_id == 0 {
            return Ok(history
                .knowledge_sweep_page()?
                .context("没有可复核的知识页")?);
        }
        let page = history
            .knowledge_page(self.page_id)?
            .context("计划关联的知识页已移除")?;
        ensure!(
            page.summary.revision == self.revision,
            "知识页已修订，请在计划中确认当前版本"
        );
        ensure!(page.has_web_sources(), "该知识页没有可复核的网页引文");
        Ok(page)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Calendar {
    pub time: String,
    pub timezone: String,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub weekdays: BTreeSet<i8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub month_day: Option<i8>,
}

#[derive(Serialize)]
pub(crate) struct Occurrence {
    pub(crate) due_at: i64,
    pub(crate) local_time: String,
}

impl Calendar {
    pub(crate) fn preview(&self, mut after: i64) -> Result<Vec<Occurrence>> {
        // ponytail: preview just three dates using the same recurrence as save and execution.
        let zone = TimeZone::get(&self.timezone).context("请填写有效的 IANA 时区")?;
        let mut occurrences = Vec::with_capacity(3);
        for _ in 0..3 {
            after = self.next_after(after)?;
            let local_time = Timestamp::from_second(after)?
                .to_zoned(zone.clone())
                .strftime("%Y-%m-%d %H:%M %:z")
                .to_string();
            occurrences.push(Occurrence {
                due_at: after,
                local_time,
            });
        }
        Ok(occurrences)
    }

    pub fn next_after(&self, now: i64) -> Result<i64> {
        ensure!(self.time.len() == 5, "重复时间格式为 HH:MM");
        let time: Time = self.time.parse().context("重复时间格式为 HH:MM")?;
        ensure!(
            self.time == format!("{:02}:{:02}", time.hour(), time.minute()),
            "重复时间格式为 HH:MM"
        );
        ensure!(
            (1..=128).contains(&self.timezone.len()),
            "请填写有效的 IANA 时区"
        );
        let zone = TimeZone::get(&self.timezone).context("请填写有效的 IANA 时区")?;
        let now = Timestamp::from_second(now)?;
        let mut date = zone.to_datetime(now).date();
        // ponytail: use Jiff's DST rule. Spring gaps move forward by the gap,
        // and autumn folds use the earlier instant.
        let at_time = |date: jiff::civil::Date| {
            zone.to_ambiguous_timestamp(date.to_datetime(time))
                .compatible()
        };
        if let Some(day) = self.month_day {
            ensure!(
                self.weekdays.is_empty() && (1..=31).contains(&day),
                "按月重复请选择 1 至 31 日，并且不要同时设置星期"
            );
            let occurrence = |date: jiff::civil::Date| {
                at_time(date.with().day(day.min(date.days_in_month())).build()?)
            };
            let due = occurrence(date)?;
            if due > now {
                return Ok(due.as_second());
            }
            let next_month = date.first_of_month().checked_add(Span::new().months(1))?;
            return Ok(occurrence(next_month)?.as_second());
        }
        ensure!(
            !self.weekdays.is_empty() && self.weekdays.iter().all(|day| (1..=7).contains(day)),
            "请选择有效的星期，周一为 1，周日为 7"
        );
        for days_ahead in 0..=7 {
            if days_ahead > 0 {
                date = date.tomorrow()?;
            }
            if self
                .weekdays
                .contains(&date.weekday().to_monday_one_offset())
            {
                let due = at_time(date)?;
                if due > now {
                    return Ok(due.as_second());
                }
            }
        }
        anyhow::bail!("找不到下一次计划时间")
    }
}

pub fn local_timezone() -> String {
    TimeZone::system().iana_name().unwrap_or("UTC").to_owned()
}

pub(crate) fn is_reminder_instruction(text: &str) -> bool {
    reminder_parts(text).is_some()
}

pub(crate) fn reminder_label(due: i64) -> Result<String> {
    Ok(Timestamp::from_second(due)?
        .to_zoned(TimeZone::system())
        .strftime("%Y-%m-%d %H:%M:%S %:z")
        .to_string())
}

fn reminder_parts(text: &str) -> Option<(&str, Option<&str>)> {
    let text = text.trim();
    let text = text
        .strip_prefix('请')
        .or_else(|| text.strip_prefix("帮我"))
        .unwrap_or(text)
        .trim_start();
    if let Some(rest) = text
        .strip_prefix("提醒我")
        .or_else(|| text.strip_prefix("设置提醒："))
        .or_else(|| text.strip_prefix("设置提醒:"))
    {
        return Some((
            rest.trim_start_matches(|ch: char| ch.is_whitespace() || "，,：:".contains(ch)),
            None,
        ));
    }
    let (when, subject) = text.split_once("提醒我")?;
    let when = when.strip_prefix('在').unwrap_or(when).trim_start();
    // ponytail: recognize explicit reminder phrasing. Ambiguous or unsupported times use the existing schedule form.
    (number_prefix(when).is_some()
        || [
            "半小时",
            "今天",
            "今早",
            "今晚",
            "明天",
            "明早",
            "明晚",
            "后天",
            "每天",
            "每周一到周五",
        ]
        .iter()
        .any(|prefix| when.starts_with(prefix)))
    .then_some((
        when.trim_end_matches(|ch: char| ch.is_whitespace() || "，,：:".contains(ch)),
        Some(subject),
    ))
}

pub(crate) fn parse_reminder(text: &str, now: Timestamp, zone: &TimeZone) -> Result<(Input, i64)> {
    ensure!(text.len() <= run::MAX_PROMPT, "提醒指令超过 16 KiB");
    let (when, subject) = reminder_parts(text)
        .context("请用一句话说明提醒时间和内容，例如「10 分钟后提醒我开会」")?;
    let when = when.strip_prefix('在').unwrap_or(when).trim_start();
    let (due, calendar, rest) = if let Some((seconds, rest)) = relative_time(when) {
        ensure!(seconds > 0, "提醒时间须晚于现在");
        let instant = now.checked_add(SignedDuration::from_secs(seconds))?;
        (
            instant.as_second() + i64::from(instant.subsec_nanosecond() != 0),
            None,
            rest,
        )
    } else if let Some((weekdays, rest)) = when
        .strip_prefix("每天")
        .map(|rest| (1..=7, rest))
        .or_else(|| when.strip_prefix("每周一到周五").map(|rest| (1..=5, rest)))
    {
        let (time, rest) = reminder_clock(rest.trim_start(), "")?;
        ensure!(time.second() == 0, "重复提醒时间须精确到分钟");
        let calendar = Calendar {
            time: format!("{:02}:{:02}", time.hour(), time.minute()),
            timezone: zone
                .iana_name()
                .context("无法确定本机时区，请在计划任务中指定时区")?
                .to_owned(),
            weekdays: weekdays.collect(),
            month_day: None,
        };
        (calendar.next_after(now.as_second())?, Some(calendar), rest)
    } else {
        let (instant, rest) = date_time(when, now, zone)?;
        (
            instant.as_second() + i64::from(instant.subsec_nanosecond() != 0),
            None,
            rest,
        )
    };
    ensure!(due > now.as_second(), "提醒时间须晚于现在");
    Timestamp::from_second(due)?;
    let rest = rest.trim_start_matches(|ch: char| ch.is_whitespace() || "，,：:".contains(ch));
    if subject.is_some() {
        ensure!(
            rest.is_empty(),
            "请明确提醒时间，例如「明天上午9点提醒我交表」"
        );
    }
    let content = subject
        .unwrap_or(rest)
        .trim_start_matches(|ch: char| ch.is_whitespace() || "，,：:".contains(ch));
    let mut input = Input::reminder(content).context("请补充要提醒的事项")?;
    input.calendar = calendar;
    Ok((input, due))
}

pub(super) fn date_time<'a>(
    when: &'a str,
    now: Timestamp,
    zone: &TimeZone,
) -> Result<(Timestamp, &'a str)> {
    let (first, tail) = when
        .split_once(|ch: char| ch.is_whitespace() || "，,".contains(ch))
        .unwrap_or((when, ""));
    if let Ok(timestamp) = first.parse::<Timestamp>() {
        return Ok((timestamp, tail));
    }
    let day_prefix = [
        ("今天", 0, ""),
        ("今早", 0, "上午"),
        ("今晚", 0, "晚上"),
        ("明天", 1, ""),
        ("明早", 1, "上午"),
        ("明晚", 1, "晚上"),
        ("后天", 2, ""),
    ];
    let (date, clock, period) = if let Some((days, period, rest)) =
        day_prefix.into_iter().find_map(|(prefix, days, period)| {
            when.strip_prefix(prefix).map(|rest| (days, period, rest))
        }) {
        (
            zone.to_datetime(now)
                .date()
                .checked_add(Span::new().days(days))?,
            rest,
            period,
        )
    } else {
        (
            first
                .parse::<Date>()
                .context("请明确日期和时间，例如「明天上午9点」")?,
            tail,
            "",
        )
    };
    let (time, rest) = reminder_clock(clock.trim_start(), period)?;
    let instant = zone
        .to_ambiguous_timestamp(date.to_datetime(time))
        .unambiguous()
        .context(
            "该时刻受夏令时切换影响，请填写带 UTC 偏移的时间，例如 2026-12-06T09:00:00+08:00",
        )?;
    Ok((instant, rest))
}

fn relative_time(text: &str) -> Option<(i64, &str)> {
    if let Some(rest) = text.strip_prefix("半小时后") {
        return Some((1800, rest));
    }
    let (number, remainder) = number_prefix(text)?;
    let remainder = remainder.trim_start();
    [("分钟", 60), ("个小时", 3600), ("小时", 3600), ("秒", 1)]
        .into_iter()
        .find_map(|(unit, factor)| {
            let tail = remainder
                .strip_prefix(unit)?
                .trim_start()
                .strip_prefix('后')?;
            Some((i64::from(number) * factor, tail))
        })
}

const CLOCK_PERIODS: [&str; 5] = ["上午", "早上", "中午", "下午", "晚上"];

fn reminder_clock<'a>(text: &'a str, shorthand: &str) -> Result<(Time, &'a str)> {
    let (time, rest) = clock_prefix(text, shorthand, false)?;
    let suffix = rest.trim_start();
    let zone_token = suffix.split_whitespace().next().unwrap_or_default();
    let upper = zone_token.to_ascii_uppercase();
    ensure!(
        !suffix
            .strip_prefix(['+', '-'])
            .is_some_and(|tail| tail.starts_with(|ch: char| ch.is_ascii_digit()))
            && !matches!(upper.as_str(), "UTC" | "GMT" | "Z")
            && !["UTC+", "UTC-", "GMT+", "GMT-"]
                .iter()
                .any(|prefix| upper.starts_with(*prefix))
            && !(zone_token.contains('/') && TimeZone::get(zone_token).is_ok()),
        "请用带 UTC 偏移的完整时间，例如 2026-12-06T09:00:00+08:00"
    );
    Ok((time, rest))
}

fn clock_prefix<'a>(
    text: &'a str,
    shorthand: &str,
    spoken_minutes: bool,
) -> Result<(Time, &'a str)> {
    let (period, text) = CLOCK_PERIODS
        .into_iter()
        .find_map(|p| text.strip_prefix(p).map(|rest| (p, rest)))
        .unwrap_or((shorthand, text));
    ensure!(
        shorthand.is_empty() || period == shorthand,
        "请使用一个明确的时段"
    );
    let (hour, tail) = number_prefix(text.trim_start()).context("请填写提醒时刻")?;
    let tail = tail.trim_start();
    let (minute, rest) =
        if let Some(rest) = tail.strip_prefix(':').or_else(|| tail.strip_prefix('：')) {
            number_prefix(rest).context("请填写分钟，例如 09:30")?
        } else if let Some(rest) = tail.strip_prefix('点') {
            if let Some(rest) = rest.strip_prefix('半') {
                (30, rest)
            } else if let Some((minute, after)) = number_prefix(rest)
                && (spoken_minutes || after.starts_with('分'))
            {
                (minute, after.strip_prefix('分').unwrap_or(after))
            } else {
                (0, rest)
            }
        } else {
            anyhow::bail!("请明确提醒时刻，例如 09:30 或上午九点半");
        };
    let hour = match (period, hour) {
        ("", 1..=12) if tail.starts_with('点') => {
            anyhow::bail!("请说明上午或下午，也可用 24 小时时间，例如 09:00")
        }
        ("", 0..=23)
        | ("上午" | "早上", 0..=11)
        | ("中午", 11..=14)
        | ("下午", 12..=17)
        | ("晚上", 18..=23) => hour,
        ("下午" | "晚上", 1..=11) | ("中午", 1..=2) => hour + 12,
        _ => anyhow::bail!("提醒时刻无效或与时段不符，请用明确的 24 小时时间"),
    };
    let (second, rest) = rest
        .strip_prefix(':')
        .or_else(|| rest.strip_prefix('：'))
        .and_then(number_prefix)
        .unwrap_or((0, rest));
    Ok((
        Time::new(hour as i8, i8::try_from(minute)?, i8::try_from(second)?, 0)?,
        rest,
    ))
}

pub(crate) fn prompt_clock(prompt: &str) -> Option<String> {
    let mut found = None;
    let mut consumed = 0;
    let clock_number = |ch: char| ch.is_ascii_digit() || "零一二两三四五六七八九十".contains(ch);
    // ponytail: recognize one explicit clock in this request. Leave multiple or vague times to the agent.
    for (index, ch) in prompt.char_indices() {
        if index < consumed {
            continue;
        }
        let text = &prompt[index..];
        let period = CLOCK_PERIODS
            .into_iter()
            .find_map(|period| text.strip_prefix(period));
        let clock = if let Some(tail) = period {
            number_prefix(tail.trim_start())
                .is_some_and(|(_, suffix)| suffix.trim_start().starts_with(['点', ':', '：']))
        } else {
            clock_number(ch)
                && !prompt[..index].ends_with(|previous: char| {
                    previous.is_ascii_alphanumeric()
                        || clock_number(previous)
                        || "+-:：".contains(previous)
                })
                && number_prefix(text)
                    .is_some_and(|(_, suffix)| suffix.trim_start().starts_with(['点', ':', '：']))
        };
        if clock {
            let (time, rest) = clock_prefix(text, "", true).ok()?;
            if found.is_some()
                || time.second() != 0
                || rest.starts_with([':', '：', '钟', '几', '多'])
                || rest
                    .strip_prefix('.')
                    .is_some_and(|tail| tail.starts_with(|ch: char| ch.is_ascii_digit()))
            {
                return None;
            }
            consumed = prompt.len() - rest.len();
            found = Some(format!("{:02}:{:02}", time.hour(), time.minute()));
        }
    }
    found
}

#[test]
fn prompt_clock_requires_one_explicit_time() {
    assert_eq!(
        prompt_clock("今天世界协调时间晚上十一点五十五，换成东京几点？").as_deref(),
        Some("23:55")
    );
    assert_eq!(
        prompt_clock("今天 23:55 UTC 是几点？").as_deref(),
        Some("23:55")
    );
    for prompt in [
        "晚上八点还是九点",
        "09:00 和 10:15",
        "UTC+05:30",
        "明天九点",
        "下午三点七十分",
        "09:00:10",
        "十三点五分钟",
        "晚上八点多",
        "09:00:00.5",
    ] {
        assert!(prompt_clock(prompt).is_none(), "{prompt}");
    }
}

pub(super) fn number_prefix(text: &str) -> Option<(u32, &str)> {
    let digit = |ch: char| {
        "零一二三四五六七八九"
            .chars()
            .position(|value| ch == value)
            .map(|value| value as u32)
            .or_else(|| (ch == '两').then_some(2))
    };
    let end = text
        .find(|ch: char| !ch.is_ascii_digit() && ch != '十' && digit(ch).is_none())
        .unwrap_or(text.len());
    let (number, rest) = text.split_at(end);
    let single = |text: &str| {
        let mut chars = text.chars();
        digit(chars.next()?).filter(|_| chars.next().is_none())
    };
    if let Ok(number) = number.parse::<u32>() {
        return Some((number, rest));
    }
    if let Some((tens, ones)) = number.split_once('十') {
        let tens = if tens.is_empty() { 1 } else { single(tens)? };
        let ones = if ones.is_empty() { 0 } else { single(ones)? };
        return Some((tens * 10 + ones, rest));
    }
    single(number).map(|number| (number, rest))
}

impl Input {
    pub(crate) fn for_knowledge_review(target: KnowledgeReview) -> Self {
        Self {
            prompt: String::new(),
            name: String::new(),
            model: String::new(),
            workflow: None,
            source_turn: None,
            goal: false,
            scope: 0,
            reminder: false,
            calendar: None,
            group_runs: false,
            allow_paired_run: false,
            knowledge_review: Some(target),
        }
    }

    pub fn reminder(prompt: &str) -> Result<Self> {
        let prompt = prompt.trim();
        ensure!(
            !prompt.is_empty() && prompt.len() <= run::MAX_PROMPT,
            "请填写有效的提醒内容"
        );
        Ok(Self {
            prompt: prompt.into(),
            name: String::new(),
            model: String::new(),
            workflow: None,
            source_turn: None,
            goal: false,
            scope: 0,
            reminder: true,
            calendar: None,
            group_runs: false,
            allow_paired_run: false,
            knowledge_review: None,
        })
    }

    pub fn reminder_turn(&self) -> Result<Turn> {
        ensure!(
            self.reminder && self.knowledge_review.is_none(),
            "这不是提醒计划"
        );
        let input = Self::reminder(&self.prompt)?;
        Ok(input.local_turn("到期提醒", RunStatus::Complete))
    }

    fn local_turn(&self, title: &str, status: RunStatus) -> Turn {
        Turn {
            prompt: self.prompt.clone(),
            model: String::new(),
            workflow: Some(title.into()),
            workflow_id: None,
            retry_of: None,
            reply_version: None,
            attachments: Vec::new(),
            images: Vec::new(),
            documents: Vec::new(),
            reply: String::new(),
            activities: Vec::new(),
            artifacts: Vec::new(),
            status,
            checkpoint: None,
            interrupted_reply: String::new(),
        }
    }

    pub(crate) fn confirm_knowledge_review(
        &mut self,
        history: &History,
        enabled: bool,
    ) -> Result<()> {
        let target = self.knowledge_review.context("请选择知识页")?;
        ensure!(enabled, "请先启用知识页复核");
        ensure!(
            !self.reminder
                && self.model.is_empty()
                && self.workflow.is_none()
                && self.source_turn.is_none()
                && !self.goal
                && self.scope == 0,
            "知识页复核只使用已选知识页的网页引文"
        );
        let page = target.page(history)?;
        self.prompt = format!("复核网页引文 · {}", page.summary.title);
        Ok(())
    }

    pub(crate) fn prepare_knowledge_review(&self, history: &History) -> Result<(Turn, Review)> {
        let page = self
            .knowledge_review
            .context("请选择知识页")?
            .page(history)?;
        // ponytail: recurring checks reuse the model-free review of the selected page's citations.
        let review = Review::prepare(history, page, Mode::Sources)?;
        Ok((
            self.local_turn("知识页引文复核", RunStatus::Running),
            review,
        ))
    }
}

pub(crate) const MAX_NAME_CHARS: usize = 80;

pub(crate) fn plan_name(name: &str) -> Result<String> {
    let name = name.trim();
    ensure!(
        name.chars().count() <= MAX_NAME_CHARS
            && !name
                .chars()
                .any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}')),
        "计划名称须为单行，最多 {MAX_NAME_CHARS} 个字符"
    );
    Ok(name.into())
}

#[cfg(feature = "desktop")]
#[derive(Clone, Copy)]
pub(crate) enum Action {
    Run,
    Pause,
    Enable,
    Delete,
}

#[derive(Clone)]
pub struct Plan {
    pub id: i64,
    pub(crate) edge_id: Option<String>,
    pub input: Input,
    pub due: Option<i64>,
    pub due_label: Option<String>,
    pub interval: i64,
    pub enabled: bool,
    pub last_task: Option<i64>,
    pub error: Option<String>,
}

impl Plan {
    pub(crate) fn display_name(&self) -> &str {
        if self.input.name.is_empty() {
            self.input.prompt.lines().next().unwrap_or_default()
        } else {
            &self.input.name
        }
    }

    pub fn advance(&self, now: i64) -> Result<Option<i64>> {
        let due = self.due.context("这个计划已完成")?;
        ensure!(
            self.enabled && now >= due && self.interval >= 0,
            "计划当前不可运行"
        );
        if let Some(calendar) = &self.input.calendar {
            ensure!(self.interval == 0, "日历计划不能同时设置固定间隔");
            return calendar.next_after(now).map(Some);
        }
        if self.interval == 0 {
            return Ok(None);
        }
        // Catch up once and keep the original cadence after a long shutdown.
        let elapsed = now.checked_sub(due).context("计划时间超出范围")?;
        let next = now
            .checked_add(self.interval - elapsed % self.interval)
            .context("计划时间超出范围")?;
        Ok(Some(next))
    }
}

pub fn now() -> Result<i64> {
    Ok(i64::try_from(crate::run::epoch_ms()? / 1000)?)
}

pub(crate) fn validate_timing(history: &History, now: i64, due: i64, interval: i64) -> Result<()> {
    ensure!(due > now, "下次运行时间须晚于现在");
    let next = due
        .checked_add(interval)
        .filter(|_| interval >= 0)
        .context("计划间隔无效")?;
    history.schedule_label(next).context("计划时间超出范围")?;
    Ok(())
}

pub(crate) enum Due {
    Wait(Duration),
    Paused(anyhow::Error),
    Started(Box<ScheduledRun>),
    Reminder {
        task: i64,
        turn: i64,
        text: String,
    },
    KnowledgeReview {
        task: i64,
        record: Record,
        review: Review,
    },
}

pub struct ScheduledRun {
    pub task: i64,
    pub record: Record,
    pub run: Run,
    pub checkpoint: Checkpoint,
}

pub fn prepare(
    history: &History,
    path: &Path,
    gateway: &Gateway,
    workflows: &[Workflow],
    input: &Input,
) -> Result<Run> {
    ensure!(
        input.knowledge_review.is_none(),
        "知识页复核使用固定页面版本"
    );
    ensure!(
        gateway.routes().contains_key(&input.model),
        "计划选用的模型已不可用"
    );
    let prompt = input.prompt.trim();
    ensure!(
        !prompt.is_empty() && prompt.len() <= run::MAX_PROMPT,
        "请填写有效的任务提问"
    );
    let workflow = input
        .workflow
        .as_ref()
        .map(|id| {
            workflows
                .iter()
                .find(|workflow| &workflow.id == id)
                .cloned()
                .context("计划选用的工作流已不可用")
        })
        .transpose()?;
    let attachments = input
        .source_turn
        .map(|id| history.attachments(&history.turn(id)?))
        .transpose()?
        .unwrap_or_default();
    Ok(Run {
        gateway: gateway.clone(),
        model: input.model.clone(),
        prompt: prompt.into(),
        context: Default::default(),
        workflow,
        attachments,
        history_path: Some(path.to_owned()),
    })
}

pub(crate) fn authorized_run(
    history: &History,
    path: &Path,
    gateway: &Gateway,
    workflows: &[Workflow],
    input: &Input,
) -> Result<(Run, Checkpoint)> {
    let run = prepare(history, path, gateway, workflows, input)?;
    let checkpoint = run.checkpoint(input.goal)?;
    ensure!(
        checkpoint.scope_id() == input.scope,
        "模型路由、工作流或授权已变更，请确认后重新启用"
    );
    Ok((run, checkpoint))
}

pub(crate) fn start_due(
    history: &mut History,
    path: &Path,
    gateway: Option<&Gateway>,
    workflows: &[Workflow],
    reminders: bool,
    knowledge_review: bool,
) -> Result<Due> {
    let Some(plan) = history.next_schedule(gateway.is_some(), reminders, knowledge_review)? else {
        return Ok(Due::Wait(Duration::from_secs(60)));
    };
    let now = now()?;
    let due = plan.due.context("计划缺少到期时间")?;
    if due > now {
        return Ok(Due::Wait(Duration::from_secs(
            (due - now).clamp(1, 60) as u64
        )));
    }
    if plan.input.knowledge_review.is_some() {
        let (turn, review) = match plan.input.prepare_knowledge_review(history) {
            Ok(prepared) => prepared,
            Err(error) => {
                history.pause_schedule(plan.id, Some(&format!("{error:#}")))?;
                return Ok(Due::Paused(error));
            }
        };
        let (task, record) = history.begin_scheduled(&plan, now, turn, &[])?;
        return Ok(Due::KnowledgeReview {
            task,
            record,
            review,
        });
    }
    if plan.input.reminder {
        let (task, record) =
            history.begin_scheduled(&plan, now, plan.input.reminder_turn()?, &[])?;
        return Ok(Due::Reminder {
            task,
            turn: record.id,
            text: record.turn.prompt,
        });
    }
    let gateway = gateway.context("请先配置模型路由")?;
    let (run, checkpoint) = match authorized_run(history, path, gateway, workflows, &plan.input) {
        Ok(prepared) => prepared,
        Err(error) => {
            history.pause_schedule(plan.id, Some(&format!("{error:#}")))?;
            return Ok(Due::Paused(error));
        }
    };
    let turn = run.pending_turn(None, &checkpoint);
    let (task, record) = history.begin_scheduled(&plan, now, turn, &run.attachments)?;
    Ok(Due::Started(Box::new(ScheduledRun {
        task,
        record,
        run,
        checkpoint,
    })))
}

#[test]
fn natural_reminders_keep_precise_times_and_reject_ambiguous_ones() -> Result<()> {
    let zone = TimeZone::get("Asia/Shanghai")?;
    let now: Timestamp = "2026-12-05T01:05:20.500Z".parse()?;
    for (text, expected) in [
        ("帮我十分钟后提醒我交表", "2026-12-05T01:15:21Z"),
        ("提醒我在半小时后交表", "2026-12-05T01:35:21Z"),
        ("明早九点半提醒我交表", "2026-12-06T01:30:00Z"),
        ("提醒我明天下午三点十五分交表", "2026-12-06T07:15:00Z"),
        ("设置提醒：2026-12-06 09:30，交表", "2026-12-06T01:30:00Z"),
        ("提醒我：2026-12-06 09:30:15，交表", "2026-12-06T01:30:15Z"),
        (
            "设置提醒：2026-12-06T09:30:00+01:00，交表",
            "2026-12-06T08:30:00Z",
        ),
    ] {
        ensure!(is_reminder_instruction(text), "未识别提醒指令：{text}");
        let (input, due) = parse_reminder(text, now, &zone).with_context(|| text.to_owned())?;
        assert_eq!(due, expected.parse::<Timestamp>()?.as_second(), "{text}");
        assert_eq!(input.prompt, "交表");
        assert!(input.reminder && input.calendar.is_none() && input.model.is_empty());
    }
    let (input, due) = parse_reminder("每天上午九点提醒我检查仪表", now, &zone)?;
    let calendar = input.calendar.context("缺少日历规则")?;
    assert_eq!(calendar.time, "09:00");
    assert_eq!(calendar.weekdays, (1..=7).collect());
    assert_eq!(
        due,
        "2026-12-06T01:00:00Z".parse::<Timestamp>()?.as_second()
    );
    let (input, due) = parse_reminder("每周一到周五下午三点提醒我提交日报", now, &zone)?;
    assert_eq!(input.calendar.unwrap().weekdays, (1..=5).collect());
    assert_eq!(
        due,
        "2026-12-07T07:00:00Z".parse::<Timestamp>()?.as_second()
    );
    for text in [
        "提醒我明天九点交表",
        "今天上午九点提醒我复检",
        "提醒我明天上午九点",
        "明天下午三十点提醒我交表",
        "明天不要提醒我交表",
        "提醒我明天09:30 UTC 交表",
        "提醒我明天09:30+08:00交表",
        "每天09:30:30提醒我交表",
    ] {
        assert!(
            parse_reminder(text, now, &zone).is_err(),
            "错误地接受了：{text}"
        );
    }
    assert!(!is_reminder_instruction("不用提醒我，也不用每天总结"));
    let now: Timestamp = "2026-11-01T00:00:00Z".parse()?;
    let zone = TimeZone::get("America/New_York")?;
    assert!(parse_reminder("提醒我在 2026-11-01 01:30 复检", now, &zone).is_err());
    Ok(())
}

#[test]
fn calendar_repeats_once_across_daylight_saving_changes() -> Result<()> {
    let seconds = |text: &str| -> Result<i64> { Ok(text.parse::<Timestamp>()?.as_second()) };
    let mut rule = Calendar {
        time: "02:30".into(),
        timezone: "America/New_York".into(),
        weekdays: [7].into(),
        month_day: None,
    };
    assert_eq!(
        rule.next_after(seconds("2026-03-07T12:00:00Z")?)?,
        seconds("2026-03-08T07:30:00Z")?
    );
    assert_eq!(
        rule.next_after(seconds("2026-03-08T07:30:00Z")?)?,
        seconds("2026-03-15T06:30:00Z")?
    );
    let dates = rule.preview(seconds("2026-03-07T12:00:00Z")?)?;
    assert_eq!(dates[0].local_time, "2026-03-08 03:30 -04:00");
    assert_eq!(dates[1].local_time, "2026-03-15 02:30 -04:00");
    rule.time = "01:30".into();
    assert_eq!(
        rule.next_after(seconds("2026-11-01T04:00:00Z")?)?,
        seconds("2026-11-01T05:30:00Z")?
    );
    assert_eq!(
        rule.next_after(seconds("2026-11-01T05:30:00Z")?)?,
        seconds("2026-11-08T06:30:00Z")?
    );
    rule.weekdays.clear();
    assert!(rule.next_after(seconds("2026-12-01T12:00:00Z")?).is_err());
    Ok(())
}

#[test]
fn monthly_schedule_clamps_short_months_and_keeps_the_requested_day() -> Result<()> {
    let rule: Calendar = serde_json::from_value(serde_json::json!({
        "time": "09:00", "timezone": "Asia/Shanghai", "month_day": 31
    }))?;
    let seconds = |text: &str| -> Result<i64> { Ok(text.parse::<Timestamp>()?.as_second()) };
    for (now, expected) in [
        ("2027-01-31T00:59:59Z", "2027-01-31T01:00:00Z"),
        ("2027-01-31T01:00:00Z", "2027-02-28T01:00:00Z"),
        ("2027-02-28T01:00:00Z", "2027-03-31T01:00:00Z"),
        ("2028-01-31T01:00:00Z", "2028-02-29T01:00:00Z"),
        ("2028-12-31T01:00:00Z", "2029-01-31T01:00:00Z"),
    ] {
        assert_eq!(rule.next_after(seconds(now)?)?, seconds(expected)?);
    }
    let dates = rule.preview(seconds("2027-01-31T00:59:59Z")?)?;
    assert_eq!(
        dates
            .iter()
            .map(|date| date.local_time.as_str())
            .collect::<Vec<_>>(),
        [
            "2027-01-31 09:00 +08:00",
            "2027-02-28 09:00 +08:00",
            "2027-03-31 09:00 +08:00",
        ]
    );
    Ok(())
}
