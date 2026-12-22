use super::{
    ApiError, ApiResult, Client, Host, InputFile, Reply, Submission, dispatch, ok, uploads,
};
use crate::{
    plugins::workflow_inbox::Inbox,
    store::{AutomationPage, History},
};
use anyhow::{Context, Result, ensure};
use axum::{
    extract::{Path as RoutePath, Query, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{File, Metadata},
    io::{Read, Seek, Write},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime},
};
use tokio::sync::watch;

#[derive(Clone)]
pub(super) struct Active {
    config: Arc<Inbox>,
    report: watch::Sender<Report>,
}

impl Active {
    pub(super) fn new(config: Inbox) -> Self {
        Self {
            config: Arc::new(config),
            report: watch::Sender::new(Report::Scanning),
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(crate) enum Report {
    Scanning,
    Unavailable,
    Ready {
        waiting: usize,
        imported: usize,
        failed: usize,
        failures: Vec<Failure>,
    },
}

#[derive(Clone, Serialize)]
pub(crate) struct Failure {
    pub name: String,
    pub reason: String,
    pub retrying: bool,
}

pub(super) fn report(host: &Host, id: &str) -> ApiResult<Report> {
    host.workflow_inboxes
        .borrow()
        .iter()
        .find(|inbox| inbox.config.id == id)
        .map(|inbox| inbox.report.borrow().clone())
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "收件箱未启用"))
}

pub(super) async fn status(
    State(client): State<Client>,
    RoutePath(id): RoutePath<String>,
) -> Reply {
    dispatch(client, move |host| ok(json!(report(host, &id)?))).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct HistoryQuery {
    before: Option<i64>,
}

pub(super) fn history_source(host: &Host, id: &str) -> ApiResult<(PathBuf, String)> {
    let inboxes = host.workflow_inboxes.borrow();
    let inbox = inboxes
        .iter()
        .find(|inbox| inbox.config.id == id)
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "收件箱未启用"))?;
    Ok((host.path.clone(), inbox.config.event_scope()))
}

pub(super) async fn read_history(
    (path, scope): (PathBuf, String),
    before: Option<i64>,
) -> Result<AutomationPage> {
    tokio::task::spawn_blocking(move || {
        History::open_read_only(&path)?.edge_automation_page(&scope, before, false)
    })
    .await
    .context("无法读取收件箱运行记录")?
}

pub(super) async fn history(
    State(client): State<Client>,
    RoutePath(id): RoutePath<String>,
    Query(query): Query<HistoryQuery>,
) -> Reply {
    if query.before.is_some_and(|before| before <= 0) {
        return Err(ApiError::bad("收件箱运行分页游标无效"));
    }
    let source = dispatch(client.clone(), {
        let id = id.clone();
        move |host| history_source(host, &id)
    })
    .await?;
    let page = read_history(source.clone(), query.before).await?;
    dispatch(client, move |host| {
        if history_source(host, &id)? != source {
            return Err(ApiError::conflict("收件目录已变更，请刷新后重试"));
        }
        let runs: Vec<_> = page
            .runs
            .iter()
            .map(|run| {
                let mut entry = host.automation_run_json(run, false);
                entry["name"] = json!(run.attachment_name);
                entry
            })
            .collect();
        ok(json!({"inbox": id, "runs": runs, "next_before": page.next_before}))
    })
    .await
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Stamp {
    size: u64,
    modified: SystemTime,
    #[cfg(unix)]
    identity: (u64, u64),
}

impl Stamp {
    fn read(metadata: &Metadata) -> Option<Self> {
        if !metadata.is_file() {
            return None;
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
            const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
            if metadata.file_attributes() & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_REPARSE_POINT)
                != 0
            {
                return None;
            }
        }
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        Some(Self {
            size: metadata.len(),
            modified: metadata.modified().ok()?,
            #[cfg(unix)]
            identity: (metadata.dev(), metadata.ino()),
        })
    }
}

fn scan(inbox: &Inbox) -> Result<BTreeMap<String, Stamp>> {
    ensure!(
        inbox.directory.canonicalize()? == inbox.directory,
        "收件目录位置已变更"
    );
    let mut files = BTreeMap::new();
    for entry in inbox.directory.read_dir()? {
        let Ok(entry) = entry else { continue };
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if name.starts_with('.') || !uploads::valid_name(&name) {
            continue;
        }
        let extension = Path::new(&name).extension().and_then(|ext| ext.to_str());
        if !extension.is_some_and(|ext| inbox.extensions.contains(&ext.to_ascii_lowercase())) {
            continue;
        }
        let stamp = entry
            .path()
            .symlink_metadata()
            .ok()
            .as_ref()
            .and_then(Stamp::read);
        if let Some(stamp) = stamp.filter(|stamp| stamp.size > 0) {
            files.insert(name, stamp);
        }
    }
    Ok(files)
}

fn snapshot(directory: &Path, name: &str, stamp: Stamp) -> Result<Option<(File, [u8; 32])>> {
    let path = directory.join(name);
    let current = || path.symlink_metadata().ok().as_ref().and_then(Stamp::read);
    if current() != Some(stamp) || path.canonicalize()?.parent() != Some(directory) {
        return Ok(None);
    }
    let mut options = File::options();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x00200000;
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let input = options.open(&path)?;
    if Stamp::read(&input.metadata()?) != Some(stamp) {
        return Ok(None);
    }
    let mut input = input.take(stamp.size + 1);
    let mut copy = tempfile::tempfile()?;
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 32 * 1024];
    let mut length = 0;
    loop {
        let read = input.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        let chunk = &buffer[..read];
        hash.update(chunk);
        copy.write_all(chunk)?;
        length += read as u64;
    }
    if length != stamp.size
        || Stamp::read(&input.get_ref().metadata()?) != Some(stamp)
        || current() != Some(stamp)
        || path.canonicalize()?.parent() != Some(directory)
    {
        return Ok(None);
    }
    copy.rewind()?;
    Ok(Some((copy, hash.finalize().into())))
}

async fn import(inbox: &Arc<Inbox>, client: Client, name: &str, stamp: Stamp) -> ApiResult<bool> {
    let state = uploads::Uploads::current(client.clone()).await?;
    let format = uploads::document_input(&state, name)?;
    uploads::upload_limit(&state, &format, stamp.size)?;
    let permit = uploads::reader_permit(&state.readers)?;
    let directory = inbox.directory.clone();
    let filename = name.to_owned();
    let snapshot = tokio::task::spawn_blocking(move || snapshot(&directory, &filename, stamp))
        .await
        .context("收件箱读取任务意外结束")?;
    let Some((input, hash)) = snapshot.map_err(ApiError::input)? else {
        return Ok(false);
    };
    let mut event = Sha256::new();
    event.update(inbox.directory.as_os_str().as_encoded_bytes());
    event.update([0]);
    event.update(name.as_bytes());
    event.update([0]);
    event.update(hash);
    let digest = event.finalize();
    let previous_key = format!("workflow-inbox:{digest:x}");
    let key = format!("{}:{digest:x}", inbox.event_scope());
    let submitted = dispatch(client.clone(), {
        let key = key.clone();
        let previous_key = previous_key.clone();
        move |host| Ok(host.history.edge_inbox_seen(&key, &previous_key)?)
    })
    .await?;
    if submitted {
        return Ok(true);
    }
    let attachment = tokio::task::spawn_blocking({
        let name = name.to_owned();
        move || {
            let _permit = permit;
            uploads::import(&state, name, input, &format)
        }
    })
    .await
    .context("收件箱附件解析意外结束")?
    .map_err(ApiError::input)?;
    let request = Submission {
        prompt: inbox.prompt.clone(),
        model: inbox.model.clone(),
        workflow: inbox.workflow.clone(),
        generic: inbox.workflow.is_none(),
        task_id: None,
        goal: false,
        branch_attachments: false,
        photo_device_id: None,
        recording_device_id: None,
        consultation_model: None,
        consultation_required: false,
        attachments: vec![InputFile {
            upload_id: Some(key.clone()),
            name: None,
            text: None,
            data_base64: None,
            resource_id: None,
        }],
    };
    let inbox = inbox.clone();
    dispatch(client, move |host| {
        if !host
            .workflow_inboxes
            .borrow()
            .iter()
            .any(|item| Arc::ptr_eq(&item.config, &inbox))
        {
            return Ok(false);
        }
        if host.history.edge_inbox_seen(&key, &previous_key)? {
            return Ok(true);
        }
        uploads::stage(host, key.clone(), attachment, None, false)?;
        let result = host.submit(request, &key, &digest, BTreeMap::new(), None, inbox.queue);
        host.staged_uploads.remove(&key);
        result.map(|_| true)
    })
    .await
}

pub(super) async fn watch_all(
    client: Client,
    mut configs: watch::Receiver<Vec<Active>>,
    mut stopping: watch::Receiver<()>,
) {
    loop {
        let mut tasks = tokio::task::JoinSet::new();
        for config in configs.borrow_and_update().iter().cloned() {
            tasks.spawn(watch(config, client.clone()));
        }
        tokio::select! {
            _ = stopping.changed() => break,
            result = configs.changed() => {
                if result.is_err() {
                    break;
                }
            }
        }
    }
}

async fn watch(
    Active {
        config: inbox,
        report,
    }: Active,
    client: Client,
) {
    // ponytail: poll a single level and ignore unchanged files before reading bytes.
    // Use filesystem events if large inboxes make scanning observable.
    let mut previous = BTreeMap::new();
    let mut outcomes = BTreeMap::<String, (Stamp, Option<Failure>)>::new();
    let mut scan_failed = false;
    loop {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let result = tokio::task::spawn_blocking({
            let inbox = inbox.clone();
            move || scan(&inbox)
        })
        .await;
        let Ok(result) = result else { return };
        let current = match result {
            Ok(current) => current,
            Err(error) => {
                if !scan_failed {
                    eprintln!(
                        "工作流收件箱 {} 扫描失败：{error:#}",
                        inbox.directory.display()
                    );
                    scan_failed = true;
                    report.send_replace(Report::Unavailable);
                }
                previous.clear();
                continue;
            }
        };
        scan_failed = false;
        outcomes.retain(|name, (stamp, _)| current.get(name) == Some(stamp));
        for (name, stamp) in &current {
            if previous.get(name) != Some(stamp)
                || outcomes.get(name).is_some_and(|(_, failure)| {
                    failure.as_ref().is_none_or(|failure| !failure.retrying)
                })
            {
                continue;
            }
            let allow_queue = inbox.queue;
            // ponytail: use model-task admission for this preflight to avoid parsing files
            // while the shared queue is full. Submission checks the actual workflow again.
            if dispatch(client.clone(), move |host| {
                host.submission_will_queue(allow_queue)
            })
            .await
            .is_err()
            {
                break;
            }
            match import(&inbox, client.clone(), name, *stamp).await {
                Ok(true) => {
                    outcomes.insert(name.clone(), (*stamp, None));
                    break;
                }
                Ok(false) => {}
                Err(error) => {
                    let failure = Failure {
                        name: name.clone(),
                        reason: error
                            .message
                            .chars()
                            .filter(|ch| !ch.is_control())
                            .take(240)
                            .collect(),
                        retrying: !matches!(
                            error.status,
                            StatusCode::BAD_REQUEST | StatusCode::PAYLOAD_TOO_LARGE
                        ),
                    };
                    if outcomes
                        .insert(name.clone(), (*stamp, Some(failure)))
                        .is_none()
                    {
                        eprintln!(
                            "工作流收件箱 {} 未能导入 {name}：{}",
                            inbox.directory.display(),
                            error.message
                        );
                    }
                }
            }
        }
        // ponytail: keep a bounded preview of failures from the current scan. Use a
        // persistent history only if operators need to diagnose already removed files.
        let mut failed = 0;
        let mut failures = Vec::new();
        for (_, failure) in outcomes.values() {
            if let Some(failure) = failure {
                failed += 1;
                if failures.len() < 20 {
                    failures.push(failure.clone());
                }
            }
        }
        report.send_replace(Report::Ready {
            waiting: current.len() - outcomes.len(),
            imported: outcomes.len() - failed,
            failed,
            failures,
        });
        previous = current;
    }
}
