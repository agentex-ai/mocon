use anyhow::{Result, ensure};
use serde::Deserialize;
use std::path::Path;

#[cfg(any(test, all(target_os = "macos", feature = "desktop")))]
use jiff::{
    Span, Timestamp,
    civil::{Date, Time},
    tz::TimeZone,
};

#[cfg(all(target_os = "macos", feature = "desktop"))]
mod macos;
#[cfg(all(target_os = "macos", feature = "desktop"))]
pub(crate) use macos::{Outcome, Request, execute};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    kind: String,
}

pub(super) fn load(path: &Path) -> Result<()> {
    let bytes = super::plugin_file(&path.join("system-calendar.toml"), 4096)?;
    let manifest: Manifest = toml::from_str(std::str::from_utf8(&bytes)?)?;
    ensure!(
        manifest.version == 1 && manifest.kind == "system-calendar",
        "不支持的系统日历清单"
    );
    Ok(())
}

#[cfg(any(test, all(target_os = "macos", feature = "desktop")))]
fn query_dates(
    text: &str,
    now: Timestamp,
    zone: &TimeZone,
) -> Result<(Date, Date, Timestamp, Timestamp)> {
    use anyhow::Context;

    let today = zone.to_datetime(now).date();
    let (first, days) = match text.trim() {
        "今天" => (today, 1),
        "明天" => (today.checked_add(Span::new().days(1))?, 1),
        week @ ("本周" | "下周") => {
            let delta = i32::from(today.weekday().to_monday_one_offset()) - 1;
            let ahead = if week == "下周" { 7 } else { 0 };
            (today.checked_add(Span::new().days(ahead - delta))?, 7)
        }
        text => (
            text.parse::<Date>()
                .context("请输入今天、明天、本周、下周或 YYYY-MM-DD")?,
            1,
        ),
    };
    let exclusive = first.checked_add(Span::new().days(days))?;
    let midnight = |day: Date| {
        zone.to_ambiguous_timestamp(day.to_datetime(Time::MIN))
            .compatible()
    };
    let start = midnight(first)?;
    let end = midnight(exclusive)?;
    ensure!(start < end, "该日期在系统时区中不存在");
    Ok((
        first,
        exclusive.checked_sub(Span::new().days(1))?,
        start,
        end,
    ))
}

#[cfg(any(test, all(target_os = "macos", feature = "desktop")))]
#[derive(Clone, Copy)]
enum Access {
    Read,
    Write,
}

#[cfg(any(test, all(target_os = "macos", feature = "desktop")))]
impl Access {
    fn needs_request(self, status: isize) -> Result<bool> {
        // ponytail: EventKit permission states are stable from legacy access to macOS 14.
        Ok(match (self, status) {
            (_, 3) | (Self::Write, 4) => false, // FullAccess / Authorized and WriteOnly
            (_, 0) | (Self::Read, 4) => true,   // NotDetermined or request a read upgrade
            _ => anyhow::bail!("请在系统设置的「隐私与安全性 → 日历」中允许 Mocon 访问日历"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_plugin_keeps_civil_day_boundaries_and_separate_permissions() -> Result<()> {
        let folder = tempfile::tempdir()?;
        assert!(!crate::plugins::load(folder.path()).system_calendar);
        let plugin = folder.path().join("system-calendar");
        std::fs::create_dir(&plugin)?;
        std::fs::write(
            plugin.join("system-calendar.toml"),
            include_str!("../../../../plugins/system-calendar/system-calendar.toml"),
        )?;
        let installed = crate::plugins::load(folder.path());
        assert!(installed.errors.is_empty());
        assert_eq!(
            installed.system_calendar,
            cfg!(all(target_os = "macos", feature = "desktop"))
        );
        assert!(installed.workflows.is_empty());

        let zone = TimeZone::get("America/New_York")?;
        let now = "2027-03-14T15:00:00Z".parse()?;
        let (first, last, start, end) = query_dates("今天", now, &zone)?;
        assert_eq!(first.to_string(), "2027-03-14");
        assert_eq!(first, last);
        assert_eq!(start, "2027-03-14T05:00:00Z".parse::<Timestamp>()?);
        assert_eq!(end, "2027-03-15T04:00:00Z".parse::<Timestamp>()?);
        let (first, last, ..) = query_dates("本周", now, &zone)?;
        assert_eq!(first.to_string(), "2027-03-08");
        assert_eq!(last.to_string(), "2027-03-14");
        assert!(query_dates("2027-02-30", now, &zone).is_err());
        assert!(Access::Read.needs_request(4)?);
        assert!(!Access::Write.needs_request(4)?);
        assert!(!Access::Read.needs_request(3)?);
        assert!(Access::Write.needs_request(2).is_err());
        Ok(())
    }
}
