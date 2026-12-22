use crate::run::{Activity, ActivityKind, Turn};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    kind: String,
    #[serde(default)]
    node_history: bool,
}

pub(super) fn load(path: &Path) -> Result<bool> {
    let bytes = super::plugin_file(&path.join("run-diagnostics.toml"), 1024)?;
    let manifest: Manifest = toml::from_str(std::str::from_utf8(&bytes)?)?;
    ensure!(
        manifest.version == 1 && manifest.kind == "run-diagnostics",
        "不支持的运行诊断清单"
    );
    Ok(manifest.node_history)
}

const SAMPLE_INTERVAL: Duration = Duration::from_secs(30);
const HISTORY_WINDOW: Duration = Duration::from_secs(10 * 60);
const SAMPLE_LIMIT: usize = (HISTORY_WINDOW.as_secs() / SAMPLE_INTERVAL.as_secs()) as usize;

#[derive(Clone, Copy, Deserialize, Serialize)]
pub(crate) struct NodeSample {
    pub uptime_seconds: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub process_cpu_percent: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub process_resident_bytes: Option<u64>,
}

// ponytail: keep a short in-memory history for the live node. Persist samples only if
// troubleshooting across restarts becomes a requirement.
#[derive(Default)]
pub(crate) struct NodeHistory {
    samples: Arc<Mutex<VecDeque<NodeSample>>>,
    task: Option<tokio::task::JoinHandle<()>>,
}

impl NodeHistory {
    pub(crate) fn start(&mut self, started_at: Instant) {
        let samples = self.samples.clone();
        self.task = Some(tokio::spawn(async move {
            let mut previous: Option<(Instant, Duration)> = None;
            loop {
                let measurement = tokio::task::spawn_blocking(|| {
                    (Instant::now(), process_cpu_time(), process_resident_bytes())
                })
                .await;
                if let Ok((now, cpu_time, rss)) = measurement {
                    let process_cpu_percent =
                        previous
                            .zip(cpu_time)
                            .and_then(|((last_time, last_cpu), cpu)| {
                                let elapsed = now.checked_duration_since(last_time)?.as_secs_f64();
                                let cpu = cpu.checked_sub(last_cpu)?.as_secs_f64();
                                (elapsed > 0.0).then(|| cpu * 100.0 / elapsed)
                            });
                    previous = cpu_time.map(|time| (now, time));
                    if (process_cpu_percent.is_some() || rss.is_some())
                        && let Ok(mut samples) = samples.lock()
                    {
                        if samples.len() == SAMPLE_LIMIT {
                            samples.pop_front();
                        }
                        samples.push_back(NodeSample {
                            uptime_seconds: now.duration_since(started_at).as_secs(),
                            process_cpu_percent,
                            process_resident_bytes: rss,
                        });
                    }
                }
                tokio::time::sleep(SAMPLE_INTERVAL).await;
            }
        }));
    }

    pub(crate) fn recent(&self, uptime_seconds: u64) -> Vec<NodeSample> {
        let Ok(samples) = self.samples.lock() else {
            return Vec::new();
        };
        samples
            .iter()
            .copied()
            .filter(|sample| {
                uptime_seconds.saturating_sub(sample.uptime_seconds) < HISTORY_WINDOW.as_secs()
            })
            .collect()
    }
}

impl Drop for NodeHistory {
    fn drop(&mut self) {
        if let Some(task) = &self.task {
            task.abort();
        }
    }
}

#[cfg(windows)]
fn process_cpu_time() -> Option<Duration> {
    use windows::Win32::{
        Foundation::FILETIME,
        System::Threading::{GetCurrentProcess, GetProcessTimes},
    };
    let (mut created, mut exited, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: The handle is for this process and all four outputs are writable.
    unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &mut created,
            &mut exited,
            &mut kernel,
            &mut user,
        )
    }
    .ok()?;
    let duration = |time: FILETIME| {
        let ticks = (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
        Duration::new(ticks / 10_000_000, (ticks % 10_000_000 * 100) as u32)
    };
    duration(kernel).checked_add(duration(user))
}

#[cfg(any(
    target_os = "linux",
    target_os = "android",
    target_os = "macos",
    target_os = "ios"
))]
fn process_cpu_time() -> Option<Duration> {
    let mut time = std::mem::MaybeUninit::<libc::timespec>::uninit();
    // SAFETY: The buffer is writable and success initializes the complete timespec.
    if unsafe { libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, time.as_mut_ptr()) } != 0 {
        return None;
    }
    let time = unsafe { time.assume_init() };
    Some(Duration::new(
        time.tv_sec.try_into().ok()?,
        time.tv_nsec.try_into().ok()?,
    ))
}

#[cfg(not(any(
    windows,
    target_os = "linux",
    target_os = "android",
    target_os = "macos",
    target_os = "ios"
)))]
fn process_cpu_time() -> Option<Duration> {
    None
}

#[derive(Default, Deserialize, Serialize)]
pub(crate) struct Resources {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_available_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub process_resident_bytes: Option<u64>,
}

pub(crate) fn resources(root: &Path) -> Resources {
    Resources {
        data_available_bytes: data_available_bytes(root),
        process_resident_bytes: process_resident_bytes(),
    }
}

#[cfg(windows)]
fn data_available_bytes(root: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows::{Win32::Storage::FileSystem::GetDiskFreeSpaceExW, core::PCWSTR};

    let mut directory: Vec<u16> = root.as_os_str().encode_wide().collect();
    if directory.contains(&0) {
        return None;
    }
    directory.push(0);
    let mut available = 0;
    // SAFETY: The directory is NUL-terminated and both buffers live through the call.
    unsafe { GetDiskFreeSpaceExW(PCWSTR(directory.as_ptr()), Some(&mut available), None, None) }
        .ok()?;
    Some(available)
}

#[cfg(unix)]
fn data_available_bytes(root: &Path) -> Option<u64> {
    use std::{ffi::CString, mem::MaybeUninit, os::unix::ffi::OsStrExt};

    let directory = CString::new(root.as_os_str().as_bytes()).ok()?;
    let mut stats = MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: The path is NUL-terminated and stats has the size and alignment statvfs requires.
    if unsafe { libc::statvfs(directory.as_ptr(), stats.as_mut_ptr()) } != 0 {
        return None;
    }
    // SAFETY: A successful statvfs initializes the structure.
    let stats = unsafe { stats.assume_init() };
    let block_size = if stats.f_frsize > 0 {
        stats.f_frsize
    } else {
        stats.f_bsize
    };
    u64::try_from(u128::from(stats.f_bavail) * u128::from(block_size)).ok()
}

#[cfg(not(any(windows, unix)))]
fn data_available_bytes(_: &Path) -> Option<u64> {
    None
}

#[cfg(windows)]
fn process_resident_bytes() -> Option<u64> {
    use windows::Win32::System::{
        ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Threading::GetCurrentProcess,
    };

    let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    let mut counters = PROCESS_MEMORY_COUNTERS {
        cb: size,
        ..Default::default()
    };
    // SAFETY: The process handle refers to this process and the buffer is writable for cb bytes.
    unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, size) }.ok()?;
    u64::try_from(counters.WorkingSetSize).ok()
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn process_resident_bytes() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let kib = status
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))?
        .split_whitespace()
        .next()?
        .parse::<u64>()
        .ok()?;
    kib.checked_mul(1024)
}

#[cfg(target_os = "macos")]
fn process_resident_bytes() -> Option<u64> {
    let mut info = std::mem::MaybeUninit::<libc::proc_taskinfo>::uninit();
    let size = size_of::<libc::proc_taskinfo>() as libc::c_int;
    // SAFETY: The buffer is writable for size bytes and the flavor matches its layout.
    let written = unsafe {
        libc::proc_pidinfo(
            libc::getpid(),
            libc::PROC_PIDTASKINFO,
            0,
            info.as_mut_ptr().cast(),
            size,
        )
    };
    // SAFETY: Only read the structure if the OS wrote the full record.
    (written == size).then(|| unsafe { info.assume_init().pti_resident_size })
}

#[cfg(not(any(
    windows,
    target_os = "linux",
    target_os = "android",
    target_os = "macos"
)))]
fn process_resident_bytes() -> Option<u64> {
    None
}

#[cfg(feature = "desktop")]
pub(crate) struct McpCheck {
    pub tools: Vec<String>,
    pub elapsed_ms: u128,
}

#[cfg(feature = "desktop")]
pub(crate) async fn check_mcp(server: &super::McpServer) -> Result<McpCheck, String> {
    let started = std::time::Instant::now();
    server
        .check_connection()
        .await
        .map_err(super::mcp::probe_error)?;
    Ok(McpCheck {
        tools: server.tools().to_vec(),
        elapsed_ms: started.elapsed().as_millis(),
    })
}

#[derive(Default, Serialize)]
pub(crate) struct Counts {
    pub(crate) model_attempts: usize,
    pub(crate) model_without_http: usize,
    pub(crate) model_http_errors: usize,
    pub(crate) tool_events: usize,
    pub(crate) tool_errors: usize,
}

pub(crate) fn counts(activities: &[Activity]) -> Counts {
    let mut counts = Counts::default();
    for activity in activities {
        match activity.kind {
            ActivityKind::Route { status, .. } => {
                counts.model_attempts += 1;
                match status {
                    None => counts.model_without_http += 1,
                    Some(200..=299) => {}
                    Some(_) => counts.model_http_errors += 1,
                }
            }
            ActivityKind::Tool { ok, .. } => {
                counts.tool_events += 1;
                counts.tool_errors += usize::from(!ok);
            }
        }
    }
    counts
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Query {
    #[serde(default)]
    pub(crate) failures_only: bool,
    pub(crate) before: Option<usize>,
}

pub(crate) struct StepPage<'a> {
    pub(crate) steps: Vec<(usize, &'a Activity)>,
    pub(crate) omitted_steps: usize,
    pub(crate) next_before: Option<usize>,
}

pub(crate) fn failed(activity: &Activity) -> bool {
    match activity.kind {
        ActivityKind::Route { status, .. } => !matches!(status, Some(200..=299)),
        ActivityKind::Tool { ok, .. } => !ok,
    }
}

pub(crate) fn page(activities: &[Activity], query: Query) -> StepPage<'_> {
    let end = query.before.map_or(activities.len(), |before| {
        before.saturating_sub(1).min(activities.len())
    });
    // ponytail: the saved run already contains the activity list. Select only the
    // requested page and keep original step numbers across filters and live appends.
    let mut matching = activities[..end]
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, activity)| !query.failures_only || failed(activity));
    let mut steps: Vec<_> = matching
        .by_ref()
        .take(24)
        .map(|(index, activity)| (index + 1, activity))
        .collect();
    let omitted_steps = matching.count();
    steps.reverse();
    let next_before = (omitted_steps > 0).then(|| steps[0].0);
    StepPage {
        steps,
        omitted_steps,
        next_before,
    }
}

pub(crate) fn report(turn: &Turn, query: Query) -> Value {
    let page = page(&turn.activities, query);
    let steps: Vec<_> = page
        .steps
        .into_iter()
        .map(|(number, activity)| match &activity.kind {
            ActivityKind::Route {
                provider,
                model,
                status,
                latency_ms,
                failure,
            } => {
                let mut step = json!({
                    "number": number,
                    "kind": "model_route",
                    "provider": provider,
                    "model": model,
                    "http_status": status,
                    "latency_ms": latency_ms,
                    "elapsed_ms": activity.elapsed_ms,
                });
                if let Some(failure) = failure {
                    step["failure"] = json!(failure);
                }
                step
            }
            ActivityKind::Tool { title, ok, .. } => json!({
                "number": number,
                "kind": "tool",
                "title": title,
                "ok": ok,
                "elapsed_ms": activity.elapsed_ms,
            }),
        })
        .collect();
    json!({
        "counts": counts(&turn.activities),
        "steps": steps,
        "omitted_steps": page.omitted_steps,
        "next_before": page.next_before,
        "failures_only": query.failures_only,
        "checkpoint": turn.checkpoint.as_ref().map(crate::run::Checkpoint::diagnostic_counts)
    })
}

pub(crate) fn home_route(gateway: &model_gateway::Gateway, alias: &str) -> Option<Value> {
    let targets = gateway.routes().get(alias)?;
    if targets.first()?.generation().is_some() {
        return None;
    }
    let stats = gateway.stats();
    // Paired devices get locations and affected positions for this run's alias. The full
    // route table and provider identities are available through the owner API.
    let locations = targets
        .iter()
        .map(|target| stats[&target.provider].location)
        .collect::<Vec<_>>();
    let issues = targets
        .iter()
        .enumerate()
        .filter_map(|(index, target)| {
            let upstream = stats.get(&target.provider)?;
            let circuit = upstream
                .circuit_breaker
                .as_ref()
                .filter(|circuit| matches!(circuit.state, "open" | "half_open"));
            (upstream.paused
                || upstream.credentials_unavailable
                || upstream.backoff_ms.is_some()
                || circuit.is_some())
            .then(|| {
                let mut issue = json!({
                    "position": index + 1,
                    "credentials_unavailable": upstream.credentials_unavailable,
                    "backoff_ms": upstream.backoff_ms,
                    "circuit_breaker": circuit,
                });
                if upstream.paused {
                    issue["paused"] = json!(true);
                }
                issue
            })
        })
        .collect::<Vec<_>>();
    (locations.iter().any(Option::is_some) || !issues.is_empty())
        .then(|| json!({"alias": alias, "locations": locations, "issues": issues}))
}
