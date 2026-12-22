use super::{Access, query_dates};
use crate::plugins::calendar_event::Event;
use anyhow::{Context, Result, bail, ensure};
use block2::RcBlock;
use jiff::{Span, Timestamp, tz::TimeZone};
use objc2::{
    exception, msg_send,
    rc::{Retained, autoreleasepool},
    runtime::{AnyClass, AnyObject, Bool, Sel},
    sel,
};
use objc2_foundation::{NSArray, NSBundle, NSDate, NSError, NSString, NSTimeZone};
use std::{
    ffi::{c_char, c_int, c_void},
    panic::AssertUnwindSafe,
    ptr,
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

unsafe extern "C" {
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
}

static EVENT_KIT_LOADED: OnceLock<bool> = OnceLock::new();
const EVENT_ENTITY: usize = 0;
const MAX_RESULTS: usize = 100;

pub(crate) enum Request {
    Query(String),
    Create(String),
}

pub(crate) struct Outcome {
    pub heading: String,
    pub events: Vec<(String, String)>,
}

pub(crate) fn execute(request: Request, cancel: &AtomicBool) -> Result<Outcome> {
    ensure!(
        *EVENT_KIT_LOADED.get_or_init(|| {
            // Load the system classes lazily when the user opens a calendar operation.
            const RTLD_LAZY: c_int = 1;
            unsafe {
                !dlopen(
                    c"/System/Library/Frameworks/EventKit.framework/EventKit".as_ptr(),
                    RTLD_LAZY,
                )
                .is_null()
            }
        }),
        "无法加载 macOS EventKit 框架"
    );
    let store_class = AnyClass::get(c"EKEventStore").context("macOS 系统日历不可用")?;
    let zone = TimeZone::system();
    let now = Timestamp::now();
    let operation = || {
        autoreleasepool(|_| match request {
            Request::Query(text) => {
                let (first, last, start, end) = query_dates(&text, now, &zone)?;
                let store = event_store(store_class, Access::Read, cancel)?;
                ensure!(!cancel.load(Ordering::Acquire), "系统日历操作已停止");
                list(
                    &store,
                    start,
                    end,
                    &zone,
                    if first == last {
                        first.to_string()
                    } else {
                        format!("{first} 至 {last}")
                    },
                )
            }
            Request::Create(text) => {
                let event = Event::parse(&text, now, &zone)?;
                let store = event_store(store_class, Access::Write, cancel)?;
                create(&store, &event, cancel)
            }
        })
    };
    exception::catch(AssertUnwindSafe(operation))
        .map_err(|_| anyhow::anyhow!("系统日历无法完成操作"))?
}

fn event_store(
    class: &AnyClass,
    access: Access,
    cancel: &AtomicBool,
) -> Result<Retained<AnyObject>> {
    ensure!(!cancel.load(Ordering::Acquire), "系统日历操作已停止");
    let bundle = NSBundle::mainBundle();
    ensure!(
        bundle.bundleIdentifier().is_some() && bundle.bundlePath().to_string().ends_with(".app"),
        "请从签名的 Mocon.app 打开系统日历"
    );
    // EventKit methods below are limited to creating a store, checking permission,
    // and requesting the access needed by the current operation.
    unsafe {
        let status: isize = msg_send![class, authorizationStatusForEntityType: EVENT_ENTITY];
        let store: Retained<AnyObject> = msg_send![class, new];
        if !access.needs_request(status)? {
            return Ok(store);
        }
        let (selector, key): (Sel, &str) = match access {
            Access::Read => (
                sel!(requestFullAccessToEventsWithCompletion:),
                "NSCalendarsFullAccessUsageDescription",
            ),
            Access::Write => (
                sel!(requestWriteOnlyAccessToEventsWithCompletion:),
                "NSCalendarsWriteOnlyAccessUsageDescription",
            ),
        };
        let modern: Bool = msg_send![&*store, respondsToSelector: selector];
        let key = if modern.as_bool() {
            key
        } else {
            "NSCalendarsUsageDescription"
        };
        ensure!(
            bundle
                .objectForInfoDictionaryKey(&NSString::from_str(key))
                .and_then(|value| value.downcast::<NSString>().ok())
                .is_some_and(|value| !value.to_string().trim().is_empty()),
            "应用缺少日历权限说明，请重新打包并签名 Mocon.app"
        );
        let (send, receive) = mpsc::sync_channel(1);
        let completion = RcBlock::new(move |granted: Bool, error: *mut NSError| {
            let error = error
                .as_ref()
                .map(|error| error.localizedDescription().to_string());
            let _ = send.try_send((granted.as_bool(), error));
        });
        if !modern.as_bool() {
            let _: () = msg_send![&*store, requestAccessToEntityType: EVENT_ENTITY, completion: &*completion];
        } else {
            match access {
                Access::Read => {
                    let _: () =
                        msg_send![&*store, requestFullAccessToEventsWithCompletion: &*completion];
                }
                Access::Write => {
                    let _: () = msg_send![&*store, requestWriteOnlyAccessToEventsWithCompletion: &*completion];
                }
            }
        }
        let deadline = Instant::now() + Duration::from_secs(90);
        loop {
            ensure!(!cancel.load(Ordering::Acquire), "系统日历操作已停止");
            match receive.recv_timeout(Duration::from_millis(100)) {
                Ok((true, _)) => return Ok(store),
                Ok((false, detail)) => bail!(
                    "请在系统设置的「隐私与安全性 → 日历」中允许 Mocon 访问日历{}",
                    detail
                        .map(|value| format!("（{value}）"))
                        .unwrap_or_default()
                ),
                Err(mpsc::RecvTimeoutError::Timeout) if Instant::now() < deadline => {}
                _ => bail!("等待系统日历权限超时，请完成系统授权后再试"),
            }
        }
    }
}

fn to_date(value: Timestamp) -> Retained<NSDate> {
    NSDate::dateWithTimeIntervalSince1970(value.as_second() as f64)
}

fn timestamp(value: &NSDate) -> Result<Timestamp> {
    let seconds = value.timeIntervalSince1970();
    ensure!(seconds.is_finite(), "系统日历返回了无效时间");
    Ok(Timestamp::from_second(seconds.floor() as i64)?)
}

fn display_time(
    start: Timestamp,
    end: Timestamp,
    zone: &TimeZone,
    all_day: bool,
) -> Result<String> {
    let start = start.to_zoned(zone.clone());
    let end = end.to_zoned(zone.clone());
    if all_day {
        let last = end.date().checked_sub(Span::new().days(1))?;
        return Ok(if last <= start.date() {
            format!("{} 全天", start.date())
        } else {
            format!("{} 至 {last} 全天", start.date())
        });
    }
    Ok(format!(
        "{} 至 {}",
        start.strftime("%Y-%m-%d %H:%M %:z"),
        end.strftime(if start.date() == end.date() {
            "%H:%M %:z"
        } else {
            "%Y-%m-%d %H:%M %:z"
        }),
    ))
}

fn calendar_name(calendar: &AnyObject) -> String {
    let title: Option<Retained<NSString>> = unsafe { msg_send![calendar, title] };
    title
        .map(|title| title.to_string())
        .filter(|title| !title.trim().is_empty())
        .unwrap_or_else(|| "系统默认日历".into())
}

fn list(
    store: &AnyObject,
    start: Timestamp,
    end: Timestamp,
    zone: &TimeZone,
    range: String,
) -> Result<Outcome> {
    let from = to_date(start);
    let until = to_date(end);
    let mut rows = Vec::new();
    // The predicate and result array are produced by EventKit and retained for this query.
    unsafe {
        let calendars: Option<&NSArray<AnyObject>> = None;
        let query: Retained<AnyObject> = msg_send![
            store, predicateForEventsWithStartDate: &*from, endDate: &*until, calendars: calendars
        ];
        let matches: Retained<NSArray<AnyObject>> =
            msg_send![store, eventsMatchingPredicate: &*query];
        for index in 0..matches.count() {
            let item = matches.objectAtIndex(index);
            let item_start: Option<Retained<NSDate>> = msg_send![&*item, startDate];
            let item_end: Option<Retained<NSDate>> = msg_send![&*item, endDate];
            let (Some(item_start), Some(item_end)) = (item_start, item_end) else {
                continue;
            };
            let item_start = timestamp(&item_start)?;
            let item_end = timestamp(&item_end)?;
            let overlaps = if item_start == item_end {
                (start..end).contains(&item_start)
            } else {
                item_start < end && item_end > start
            };
            if !overlaps {
                continue;
            }
            let title: Option<Retained<NSString>> = msg_send![&*item, title];
            let calendar: Option<Retained<AnyObject>> = msg_send![&*item, calendar];
            let all_day: Bool = msg_send![&*item, isAllDay];
            let details = display_time(item_start, item_end, zone, all_day.as_bool())?;
            rows.push((
                item_start,
                title.map_or_else(|| "无标题日程".into(), |value| value.to_string()),
                format!(
                    "{} · {details}",
                    calendar
                        .as_deref()
                        .map_or_else(|| "系统日历".into(), calendar_name)
                ),
            ));
        }
    }
    let total = rows.len();
    rows.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
    Ok(Outcome {
        heading: if total > MAX_RESULTS {
            format!("{range} · {total} 条日程，显示前 {MAX_RESULTS} 条")
        } else {
            format!("{range} · {total} 条日程")
        },
        events: rows
            .into_iter()
            .take(MAX_RESULTS)
            .map(|(_, title, details)| (title, details))
            .collect(),
    })
}

fn create(store: &AnyObject, event: &Event<'_>, cancel: &AtomicBool) -> Result<Outcome> {
    let class = AnyClass::get(c"EKEvent").context("macOS 日程类型不可用")?;
    let start = to_date(event.start);
    let end = to_date(event.end);
    let title = NSString::from_str(event.summary);
    let when = display_time(event.start, event.end, &event.zone, false)?;
    let name = unsafe {
        let calendar: Option<Retained<AnyObject>> = msg_send![store, defaultCalendarForNewEvents];
        let calendar = calendar.context("请在系统日历中设置一个可写的默认日历")?;
        let name = calendar_name(&calendar);
        let entry: Retained<AnyObject> = msg_send![class, eventWithEventStore: store];
        let _: () = msg_send![&*entry, setCalendar: &*calendar];
        let _: () = msg_send![&*entry, setTitle: &*title];
        let _: () = msg_send![&*entry, setStartDate: &*start];
        let _: () = msg_send![&*entry, setEndDate: &*end];
        if let Some(zone) = event
            .zone
            .iana_name()
            .and_then(|name| NSTimeZone::timeZoneWithName(&NSString::from_str(name)))
        {
            let _: () = msg_send![&*entry, setTimeZone: &*zone];
        }
        let mut error = ptr::null_mut::<NSError>();
        ensure!(!cancel.load(Ordering::Acquire), "系统日历操作已停止");
        let saved: Bool = msg_send![store, saveEvent: &*entry, span: 0_isize, commit: Bool::YES, error: &mut error as *mut *mut NSError];
        if !saved.as_bool() {
            if let Some(error) = error.as_ref() {
                bail!("登记到系统日历失败：{}", error.localizedDescription());
            }
            bail!("系统日历未能保存日程");
        }
        name
    };
    Ok(Outcome {
        heading: format!("已登记到「{name}」"),
        events: vec![(event.summary.into(), when)],
    })
}
