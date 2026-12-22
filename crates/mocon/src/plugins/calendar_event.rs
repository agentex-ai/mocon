use super::{native_file::Kind, scheduler};
use crate::run::{self, Artifact, Turn};
use anyhow::{Context, Result, bail, ensure};
use jiff::{SignedDuration, Timestamp, tz::TimeZone};
use sha2::{Digest, Sha256};
use std::{
    io::Write,
    path::{Path, PathBuf},
    time::Instant,
};

const EXAMPLE: &str = "请输入「安排日程：明天下午3点，持续45分钟，项目评审」";
const FILE_COMMAND: &str = "创建日程文件";

fn body(text: &str) -> Option<(&str, &str)> {
    let text = text.trim();
    let text = text.strip_prefix('请').unwrap_or(text).trim_start();
    let text = text.strip_prefix("帮我").unwrap_or(text).trim_start();
    let (command, rest) = [FILE_COMMAND, "安排日程", "创建日程"]
        .into_iter()
        .find_map(|command| text.strip_prefix(command).map(|rest| (command, rest)))?;
    (rest.is_empty() || rest.starts_with(['：', ':', ' ', '\t'])).then(|| {
        (
            command,
            rest.trim_start_matches(|ch: char| ch.is_whitespace() || "：:".contains(ch)),
        )
    })
}

pub(super) fn requested_file(text: &str) -> bool {
    matches!(body(text), Some((FILE_COMMAND, detail)) if !detail.is_empty())
}

pub(super) struct Event<'a> {
    pub(super) summary: &'a str,
    pub(super) start: Timestamp,
    pub(super) end: Timestamp,
    pub(super) zone: TimeZone,
}

impl<'a> Event<'a> {
    pub(super) fn parse(instruction: &'a str, now: Timestamp, local: &TimeZone) -> Result<Self> {
        ensure!(instruction.len() <= run::MAX_PROMPT, "日程指令超过 16 KiB");
        let split = |text: &'a str| text.split_once(['，', ',', '；', ';']);
        let (when, rest) = body(instruction)
            .and_then(|(_, detail)| split(detail))
            .context(EXAMPLE)?;
        let (field, summary) = split(rest).context(EXAMPLE)?;
        let when = when.trim();
        let offset_given = when.parse::<Timestamp>().is_ok();
        let (zone, duration, summary) = if let Some(name) = field.trim().strip_prefix("时区") {
            ensure!(!offset_given, "时间已指定 UTC 偏移，请只使用一种时区写法");
            let name = name.trim_start_matches(|ch: char| ch.is_whitespace() || "：:".contains(ch));
            let zone = TimeZone::get(name).context("请填写 IANA 时区，例如 Asia/Shanghai")?;
            let (duration, summary) = split(summary).context(EXAMPLE)?;
            (zone, duration, summary)
        } else {
            (
                if offset_given {
                    TimeZone::UTC
                } else {
                    local.clone()
                },
                field,
                summary,
            )
        };
        let (start, rest) = scheduler::date_time(when, now, &zone)?;
        ensure!(
            rest.trim().is_empty() && start.subsec_nanosecond() == 0,
            "请使用精确到秒或分钟的开始时间"
        );
        let (number, unit) = duration
            .trim()
            .strip_prefix("持续")
            .map(str::trim_start)
            .and_then(scheduler::number_prefix)
            .context("请写清日程时长，例如「持续45分钟」")?;
        let seconds = i64::from(number)
            * match unit.trim() {
                "分钟" => 60,
                "小时" | "个小时" => 3600,
                _ => bail!("请用「分钟」或「小时」填写日程时长"),
            };
        ensure!(seconds > 0, "日程时长须大于零");
        let end = start.checked_add(SignedDuration::from_secs(seconds))?;
        let summary = summary.trim();
        ensure!(
            (1..=240).contains(&summary.chars().count()) && !summary.chars().any(char::is_control),
            "请填写 1–240 字的单行日程标题"
        );
        Ok(Self {
            summary,
            start,
            end,
            zone,
        })
    }

    fn ics(&self, now: Timestamp) -> Result<String> {
        let utc = |timestamp: Timestamp| -> Result<String> {
            let value = timestamp.to_zoned(TimeZone::UTC);
            ensure!(
                (1..=9999).contains(&value.year()),
                "UTC 日期超出 iCalendar 的四位年份范围"
            );
            Ok(value.strftime("%Y%m%dT%H%M%SZ").to_string())
        };
        let start = utc(self.start)?;
        let end = utc(self.end)?;
        let uid = Sha256::digest(format!("{start}\0{end}\0{}", self.summary).as_bytes());
        let summary = self
            .summary
            .replace('\\', "\\\\")
            .replace(',', "\\,")
            .replace(';', "\\;");
        let mut ics = format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Mocon//Calendar//EN\r\nCALSCALE:GREGORIAN\r\nBEGIN:VEVENT\r\nDTSTAMP:{}\r\nDTSTART:{start}\r\nDTEND:{end}\r\n",
            utc(now)?
        );
        fold(&mut ics, &format!("UID:{uid:x}@mocon.local"));
        fold(&mut ics, &format!("SUMMARY:{summary}"));
        ics.push_str("END:VEVENT\r\nEND:VCALENDAR\r\n");
        Ok(ics)
    }
}

fn fold(output: &mut String, mut line: &str) {
    let mut bytes = 75;
    while line.len() > bytes {
        while !line.is_char_boundary(bytes) {
            bytes -= 1;
        }
        let (start, rest) = line.split_at(bytes);
        output.push_str(start);
        output.push_str("\r\n ");
        line = rest;
        bytes = 74;
    }
    output.push_str(line);
    output.push_str("\r\n");
}

pub(super) fn generate(instruction: &str, kind: &Kind) -> Result<Turn> {
    let started = Instant::now();
    let now = Timestamp::now();
    let event = Event::parse(instruction, now, &TimeZone::system())?;
    let label = |timestamp: Timestamp| {
        timestamp
            .to_zoned(event.zone.clone())
            .strftime("%Y-%m-%d %H:%M:%S %:z")
            .to_string()
    };
    let reply = format!(
        "已生成「{}」的日历文件。开始时间为 {}，结束时间为 {}。保存 `.ics` 后可导入日历。",
        event.summary,
        label(event.start),
        label(event.end)
    );
    Ok(kind.finish(
        instruction,
        "mocon-event.ics",
        event.ics(now)?,
        reply,
        started,
    ))
}

pub(crate) fn save(instruction: &str, directory: &Path) -> Result<PathBuf> {
    let now = Timestamp::now();
    let event = Event::parse(instruction, now, &TimeZone::system())?;
    let mut file = tempfile::Builder::new()
        .prefix("calendar-event-")
        .suffix(".tmp")
        .tempfile_in(directory)?;
    let path = file.path().with_extension("ics");
    file.write_all(event.ics(now)?.as_bytes())?;
    file.as_file().sync_all()?;
    file.persist_noclobber(&path).context("无法保存日历文件")?;
    Ok(path)
}

pub(crate) fn file_content(artifact: &Artifact) -> Option<&str> {
    artifact
        .text_file()
        .filter(|_| artifact.name.ends_with(".ics"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_event_preserves_zone_and_title_across_export() -> Result<()> {
        let now = "2026-12-05T18:00:00Z".parse()?;
        let title = format!("设计,验收;路径\\资料{}", "时".repeat(40));
        let request =
            format!("请安排日程：2026-12-07 15:30，时区 Asia/Shanghai，持续45分钟，{title}");
        let event = Event::parse(&request, now, &TimeZone::UTC)?;
        let ics = event.ics(now)?;
        assert!(ics.split("\r\n").all(|line| line.len() <= 75));
        let unfolded = ics.replace("\r\n ", "");
        assert!(unfolded.contains("DTSTART:20261207T073000Z\r\nDTEND:20261207T081500Z\r\n"));
        assert!(unfolded.contains("SUMMARY:设计\\,验收\\;路径\\\\资料"));
        let edited = event
            .ics(now.checked_add(SignedDuration::from_secs(10))?)?
            .replace("\r\n ", "");
        let uid = |text: &str| {
            text.lines()
                .find(|line| line.starts_with("UID:"))
                .unwrap()
                .to_owned()
        };
        assert_eq!(uid(&unfolded), uid(&edited));
        let china = TimeZone::get("Asia/Shanghai")?;
        let relative = Event::parse("安排日程：明天下午3点，持续两小时，评审", now, &china)?;
        assert_eq!(relative.start, "2026-12-07T07:00:00Z".parse::<Timestamp>()?);
        assert_eq!(relative.end, "2026-12-07T09:00:00Z".parse::<Timestamp>()?);
        assert!(
            Event::parse(
                "安排日程：2027-03-14 02:30，时区 America/New_York，持续1小时，复盘",
                now,
                &TimeZone::UTC
            )
            .is_err()
        );
        Ok(())
    }
}
