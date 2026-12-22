use super::{
    Ui,
    card,
    disclosure,
    egui,
    heading,
    history_row,
    preview_tabs,
    primary,
    quiet_action,
    read_attachment_index,
    settings,
    show_tool_group,
    table_preview,
    tool_groups,
};
use crate::{
    edge::{DesktopPeer, MAX_FILE_SHARES, NodeExecution, NodeHealth},
    plugins::{
        Filens, interactive_table,
        software::{self, host::LocalProject},
    },
    run::{
        self, ActivityKind, Answer, PlanReview, SourceLocation, ToolPreview, UserAnswer,
        portable::{read_json_body, read_reply, run_source_path},
    },
};
use anyhow::{Context, Result};
use reqwest::Method;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tokio::{
    runtime::Runtime,
    sync::{oneshot, watch},
    task::JoinHandle,
};

mod inbox;
mod plans;

#[derive(Clone, Deserialize, Eq, PartialEq, Ord, PartialOrd)]
#[serde(try_from = "String")]
struct Id(String);

impl TryFrom<String> for Id {
    type Error = &'static str;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        if value.len() == 32 && value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            Ok(Self(value))
        } else {
            Err("家庭节点返回了无效的标识")
        }
    }
}

#[derive(Clone, Eq, PartialEq)]
enum Target {
    Tasks(Option<Id>),
    Thread(Id, Option<Id>),
    Run(Id, Id),
    Outline(OutlineRequest),
    OutlineRun(OutlineRequest, Id),
    Plans(Option<Id>),
    Plan(Id, Option<Id>, bool),
    NodeHealth,
    Notifications(inbox::Page),
    NotificationRun {
        task: Id,
        run: Id,
        page: inbox::Page,
    },
}

#[derive(Clone, Eq, PartialEq)]
struct OutlineRequest {
    task: Id,
    before: Option<Id>,
    query: String,
}

impl Default for Target {
    fn default() -> Self {
        Self::Tasks(None)
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum TaskScope {
    #[default]
    Current,
    Pinned,
    Archived,
}

#[derive(Clone, Default)]
struct TaskFilter {
    scope: TaskScope,
    query: String,
}

#[derive(Deserialize)]
struct Task {
    id: Id,
    title: String,
    #[serde(default)]
    pinned: bool,
    #[serde(default)]
    archived: bool,
    matched_run_id: Option<Id>,
}

impl Task {
    fn target(&self) -> Target {
        match &self.matched_run_id {
            Some(run) => Target::Run(self.id.clone(), run.clone()),
            None => Target::Thread(self.id.clone(), None),
        }
    }
}

#[derive(Deserialize)]
struct Tasks {
    tasks: Vec<Task>,
    next_before: Option<Id>,
}

#[derive(Deserialize)]
struct Thread {
    task: Task,
    runs: Vec<Run>,
    next_before: Option<Id>,
    #[serde(default)]
    editable: bool,
    branch_draft: Option<BranchDraft>,
    #[serde(default)]
    conversation_outline: bool,
}

#[derive(Deserialize)]
struct Outline {
    turns: Vec<OutlineTurn>,
    next_before: Option<Id>,
}

#[derive(Deserialize)]
struct OutlineTurn {
    run_id: Id,
    preview: String,
}

#[derive(Deserialize)]
struct BranchDraft {
    prompt: String,
    workflow: Option<String>,
    attachments: Vec<String>,
}

#[derive(Deserialize)]
struct Location {
    id: Id,
    task_id: Id,
}

#[derive(Deserialize)]
struct Run {
    id: Id,
    prompt: String,
    status: String,
}

impl Run {
    fn status(&self) -> &str {
        match self.status.as_str() {
            "queued" => "排队中",
            "running" => "运行中",
            "waiting_input" => "等待补充",
            "stopped" => "已暂停",
            "interrupted" => "已中断",
            "failed" => "执行失败",
            "complete" => "已完成",
            _ => "状态未知",
        }
    }
}

#[derive(Deserialize)]
struct Detail {
    #[serde(flatten)]
    run: Run,
    revision: i64,
    queue_wait: Option<crate::edge::QueueWait>,
    execution_id: Option<String>,
    model: String,
    workflow: Option<String>,
    error: Option<String>,
    executor: Option<Executor>,
    question: Option<Question>,
    reply: String,
    draft: String,
    #[serde(default)]
    activities: Vec<run::Activity>,
    #[serde(default)]
    diagnostics_available: bool,
    #[serde(default)]
    retry_available: bool,
    #[serde(default)]
    branch_available: bool,
    #[serde(default)]
    regenerate_available: bool,
    #[serde(default)]
    reply_select_available: bool,
    #[serde(default)]
    reply_selected: bool,
    attachments: Vec<String>,
    #[serde(default)]
    image_attachments: Vec<usize>,
    #[serde(default)]
    document_attachments: Vec<DocumentAttachment>,
    artifacts: Vec<SharedArtifact>,
    #[serde(default)]
    approved_artifacts: Vec<usize>,
    #[serde(default)]
    image_generation: bool,
    #[serde(default)]
    image_resume: bool,
    #[serde(default)]
    video_generation: bool,
    #[serde(default)]
    video_resume: bool,
}

#[derive(Deserialize)]
struct DocumentAttachment {
    number: usize,
    format: String,
}

#[derive(Deserialize)]
#[serde(try_from = "Value")]
struct SharedArtifact {
    artifact: run::Artifact,
    format: Option<run::DocumentFormat>,
}

impl TryFrom<Value> for SharedArtifact {
    type Error = anyhow::Error;

    fn try_from(mut value: Value) -> Result<Self> {
        let object = value.as_object_mut().context("家庭节点返回的产物无效")?;
        let format = object
            .get("document")
            .and_then(Value::as_str)
            .map(run::DocumentFormat::parse)
            .transpose()?;
        // Edge describes a PDF by format alone. The saved artifact type also carries a blob reference.
        if format == Some(run::DocumentFormat::Pdf) {
            object.remove("document");
        }
        object
            .entry("content")
            .or_insert(Value::String(String::new()));
        Ok(Self {
            artifact: serde_json::from_value(value)?,
            format,
        })
    }
}

enum PreviewRequest {
    Text,
    Citation,
    Image {
        generated: bool,
    },
    #[cfg(any(windows, target_os = "macos"))]
    Document {
        format: run::DocumentFormat,
        viewer: PathBuf,
        text: Option<run::Artifact>,
    },
}

impl PreviewRequest {
    fn document(
        filens: Option<&Filens>,
        format: run::DocumentFormat,
        text: &mut Option<run::Artifact>,
    ) -> Option<Self> {
        #[cfg(any(windows, target_os = "macos"))]
        if let Some(viewer) = filens.and_then(|plugin| plugin.preview_for(format)) {
            return Some(Self::Document {
                format,
                viewer: viewer.to_owned(),
                text: text.take(),
            });
        }
        let _ = (filens, format, text);
        None
    }

    async fn load(self, peer: DesktopPeer, path: String, name: String) -> Result<LoadedPreview> {
        let limit = match &self {
            Self::Text => run::MAX_LOCAL_TEXT,
            Self::Citation => 64 * 1024,
            Self::Image { generated: false } => run::MAX_IMAGE,
            Self::Image { generated: true } => run::MAX_GENERATED_IMAGE,
            #[cfg(any(windows, target_os = "macos"))]
            Self::Document { .. } => run::MAX_DOCUMENT_PREVIEW as usize,
        };
        let mut response = peer
            .connection
            .send(Method::GET, &path, |request| request)
            .await?
            .error_for_status()?;
        anyhow::ensure!(
            response
                .content_length()
                .is_none_or(|size| size <= limit as u64),
            "预览超出当前格式的读取预算"
        );
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            anyhow::ensure!(
                bytes.len().saturating_add(chunk.len()) <= limit,
                "预览超出当前格式的读取预算"
            );
            bytes.extend_from_slice(&chunk);
        }
        tokio::task::spawn_blocking(move || match self {
            Self::Text => Ok(LoadedPreview::Text(preview_text(
                &name,
                String::from_utf8(bytes)?,
            ))),
            Self::Citation => {
                let excerpt: CitationExcerpt = serde_json::from_slice(&bytes)?;
                let position = match excerpt.location {
                    Some(SourceLocation::Page { page }) => format!("第 {page} 页"),
                    Some(SourceLocation::Cell { sheet, cell }) => format!("{sheet} · {cell}"),
                    Some(SourceLocation::Slide { slide }) => format!("第 {slide} 张幻灯片"),
                    None => format!("第 {} 行", excerpt.line),
                };
                let note = if excerpt.truncated { "\n\n（此行仅显示开头）" } else { "" };
                Ok(LoadedPreview::Citation {
                    title: format!("{} · {position}", excerpt.name),
                    text: preview_text("原文.txt", format!("{position}\n\n{}{note}", excerpt.text)),
                })
            }
            Self::Image { generated } => {
                let image = if generated {
                    run::decode_generated_image(&bytes)?
                } else {
                    run::decode_image(&bytes)?
                };
                Ok(LoadedPreview::Image(image))
            }
            #[cfg(any(windows, target_os = "macos"))]
            Self::Document {
                format,
                viewer,
                text,
            } => Ok(LoadedPreview::Document(
                run::Document::new(format, bytes)?,
                viewer,
                text,
            )),
        })
        .await?
    }
}

#[derive(Deserialize)]
struct CitationExcerpt {
    name: String,
    line: usize,
    text: String,
    truncated: bool,
    location: Option<SourceLocation>,
}

enum LoadedPreview {
    Text(run::Artifact),
    Citation { title: String, text: run::Artifact },
    Image(image::DynamicImage),
    #[cfg(any(windows, target_os = "macos"))]
    Document(run::Document, PathBuf, Option<run::Artifact>),
}

enum PreviewDestination {
    Tab(preview_tabs::Source),
    ActivityImage(usize),
}

struct PreviewFetch {
    destination: PreviewDestination,
    name: String,
    job: JoinHandle<Result<LoadedPreview>>,
}

fn attachment_preview_path(run: &Id, number: usize, mode: &str) -> String {
    format!(
        "v1/runs/{}/source?ref=mocon-attachment%3A{number}%2F1&{mode}=true",
        run.0
    )
}

fn preview_text(name: &str, content: String) -> run::Artifact {
    run::Artifact {
        name: name.into(),
        content,
        comparison: None,
        image: None,
        video: None,
        document: None,
        template: None,
    }
}

impl Detail {
    fn handoff(&self, target: &str) -> serde_json::Value {
        let mut body = json!({"target_device_id": target, "expected_rev": self.revision});
        if let Some(id) = &self.execution_id {
            body["expected_execution"] = json!(id);
        }
        body
    }
}

#[derive(Deserialize)]
struct Executor {
    device_id: String,
}

#[derive(Deserialize)]
struct Question {
    id: usize,
    text: String,
    #[serde(default)]
    options: Vec<String>,
    #[serde(default)]
    multi_select: bool,
    #[serde(default)]
    plan: Vec<String>,
    #[serde(default)]
    fields: Vec<crate::plugins::structured_form::Field>,
    #[serde(default)]
    review_artifacts: Vec<usize>,
}

#[derive(Deserialize)]
struct Workers {
    workers: Vec<Worker>,
}

#[derive(Deserialize)]
struct Worker {
    device: Device,
    models: BTreeMap<String, bool>,
    workflows: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct Device {
    id: Id,
    name: String,
}

#[derive(Default, Deserialize)]
struct Capabilities {
    models: Vec<String>,
    workflows: Vec<Workflow>,
    #[serde(default)]
    retrieval_sources: Vec<Workflow>,
    #[serde(default)]
    device_file_sharing: bool,
    #[serde(default)]
    device_file_share_recipients: bool,
    #[serde(default)]
    task_search: bool,
    #[serde(default)]
    paired_task_management: bool,
    #[serde(default)]
    paired_schedules: bool,
    #[serde(default)]
    schedule_reminders: bool,
    #[serde(default)]
    text_reminder_edit: bool,
    #[serde(default)]
    node_health: bool,
    #[serde(default)]
    notification_inbox: bool,
    #[serde(default)]
    pending_notification_inbox: bool,
    #[serde(default)]
    failure_notifications: bool,
}

#[derive(Deserialize)]
struct Workflow {
    id: String,
    title: String,
    #[serde(default)]
    research: bool,
    #[serde(default)]
    image_generation: bool,
    #[serde(default)]
    video_generation: bool,
}

#[derive(Clone, Deserialize, PartialEq, Eq)]
struct SharedFile {
    id: String,
    name: String,
    source: String,
}

#[derive(Deserialize)]
struct SharedFiles {
    files: Vec<SharedFile>,
}

#[derive(Clone, Default, PartialEq, Eq)]
struct Draft {
    text: String,
    files: Vec<SharedFile>,
    branch_attachments: Vec<String>,
    excerpts: Vec<preview_tabs::Excerpt>,
}

impl Draft {
    fn attachment_count(&self) -> usize {
        self.files.len() + self.branch_attachments.len() + self.excerpts.len()
    }
}

enum View {
    Tasks(Tasks, Capabilities),
    Thread(Thread),
    Outline(Outline),
    Run(Box<Detail>, Workers),
    Plans(plans::Plans),
    Plan(plans::Plan, plans::Runs),
    NodeHealth(NodeHealth),
    Notifications(inbox::Inbox),
}

impl View {
    async fn load(peer: &DesktopPeer, target: Target, filter: TaskFilter) -> Result<Self> {
        async fn get<T: DeserializeOwned>(peer: &DesktopPeer, path: &str) -> Result<T> {
            let response = peer
                .connection
                .send(Method::GET, path, |request| request)
                .await?;
            read_reply(response, 8 * 1024 * 1024).await
        }

        fn page(path: String, before: Option<Id>) -> String {
            before.map_or_else(|| path.clone(), |id| format!("{path}?before={}", id.0))
        }

        match target {
            Target::Tasks(before) => {
                let path = {
                    let mut query = url::form_urlencoded::Serializer::new(String::new());
                    match filter.scope {
                        TaskScope::Current => query.append_pair("pinned_first", "true"),
                        TaskScope::Pinned => query.append_pair("pinned", "true"),
                        TaskScope::Archived => query.append_pair("archived", "true"),
                    };
                    if !filter.query.is_empty() {
                        query.append_pair("q", &filter.query);
                    }
                    if let Some(before) = before {
                        query.append_pair("before", &before.0);
                    }
                    format!("v1/tasks?{}", query.finish())
                };
                let (tasks, capabilities) =
                    tokio::try_join!(get(peer, &path), get(peer, "v1/capabilities"))?;
                Ok(Self::Tasks(tasks, capabilities))
            }
            Target::Thread(task, before) => {
                let path = page(format!("v1/tasks/{}", task.0), before);
                Ok(Self::Thread(get(peer, &path).await?))
            }
            Target::Outline(request) => {
                let path = {
                    let mut query = url::form_urlencoded::Serializer::new(String::new());
                    query.append_pair("q", &request.query);
                    if let Some(before) = request.before {
                        query.append_pair("before", &before.0);
                    }
                    format!("v1/tasks/{}/outline?{}", request.task.0, query.finish())
                };
                Ok(Self::Outline(get(peer, &path).await?))
            }
            Target::Run(_, run) | Target::OutlineRun(_, run) | Target::NotificationRun { run, .. } => {
                let path = format!("v1/runs/{}", run.0);
                let (detail, workers) =
                    tokio::try_join!(get(peer, &path), get(peer, "v1/workers"))?;
                Ok(Self::Run(detail, workers))
            }
            Target::Plans(before) => Ok(Self::Plans(
                get(peer, &page("v1/schedules".into(), before)).await?,
            )),
            Target::Plan(id, before, failures_only) => {
                let path = format!("v1/schedules/{}", id.0);
                let separator = if before.is_some() { '&' } else { '?' };
                let mut runs = page(format!("{path}/runs"), before);
                if failures_only {
                    runs.push(separator);
                    runs.push_str("failures_only=true");
                }
                let (plan, runs) = tokio::try_join!(get(peer, &path), get(peer, &runs))?;
                Ok(Self::Plan(plan, runs))
            }
            Target::NodeHealth => Ok(Self::NodeHealth(get(peer, "v1/node-health").await?)),
            Target::Notifications(page) => Ok(Self::Notifications(get(peer, &page.path()).await?)),
        }
    }
}

#[derive(Clone, Copy)]
enum Destination {
    Run,
    Thread,
    Plan,
    Plans,
}

#[derive(Clone)]
struct Mutation {
    key: String,
    path: String,
    body: Value,
    method: Method,
    revision: Option<String>,
    destination: Destination,
    submitted: Option<(Option<Id>, Draft)>,
}

impl Mutation {
    fn new(path: String, body: Value, submitted: Option<(Option<Id>, Draft)>) -> Result<Self> {
        let mut random = [0; 16];
        getrandom::fill(&mut random)
            .map_err(|error| anyhow::anyhow!("无法创建操作标识：{error}"))?;
        Ok(Self {
            key: random.iter().map(|byte| format!("{byte:02x}")).collect(),
            path,
            body,
            method: Method::POST,
            revision: None,
            destination: Destination::Run,
            submitted,
        })
    }

    async fn send(&self, peer: DesktopPeer) -> Result<Target> {
        let response = peer
            .connection
            .send(self.method.clone(), &self.path, |request| {
                let request = request.header("Idempotency-Key", &self.key);
                let request = if let Some(revision) = &self.revision {
                    request.header(reqwest::header::IF_MATCH, format!("\"{revision}\""))
                } else {
                    request
                };
                match &self.body {
                    Value::String(text) => request
                        .header(reqwest::header::CONTENT_TYPE, "text/plain; charset=utf-8")
                        .body(text.clone()),
                    Value::Null => request,
                    _ => request.json(&self.body),
                }
            })
            .await?;
        if let Err(error) = response.error_for_status_ref() {
            let detail = read_json_body::<Value>(response, 16 * 1024).await.ok();
            return Err(error).with_context(|| {
                detail
                    .as_ref()
                    .and_then(|detail| detail["error"].as_str())
                    .unwrap_or("家庭节点拒绝了操作")
                    .to_owned()
            });
        }
        match self.destination {
            Destination::Run => {
                let run: Location = read_json_body(response, 8 * 1024 * 1024).await?;
                Ok(Target::Run(run.task_id, run.id))
            }
            Destination::Thread => {
                #[derive(Deserialize)]
                struct BranchLocation { task_id: Id }
                let branch: BranchLocation = read_json_body(response, 16 * 1024).await?;
                Ok(Target::Thread(branch.task_id, None))
            }
            Destination::Plan => {
                let plan: plans::Plan = read_json_body(response, 64 * 1024).await?;
                Ok(Target::Plan(plan.id, None, false))
            }
            Destination::Plans => Ok(Target::Plans(None)),
        }
    }
}

struct LocalWorker {
    stop: Option<oneshot::Sender<()>>,
    job: JoinHandle<Result<()>>,
}

#[derive(Deserialize)]
struct ShareRecipients {
    devices: Vec<Device>,
}

struct FileShare {
    file: String,
    recipient: Id,
    recipient_name: String,
    online: watch::Receiver<bool>,
    stop: Option<oneshot::Sender<()>>,
    job: JoinHandle<Result<()>>,
}

impl FileShare {
    fn stop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
    }
}

#[derive(Default)]
pub(super) struct State {
    restore: bool,
    invite: String,
    peer: Option<DesktopPeer>,
    joining: Option<JoinHandle<Result<DesktopPeer>>>,
    worker: Option<LocalWorker>,
    worker_error: Option<String>,
    target: Target,
    view: Option<View>,
    fetch: Option<JoinHandle<Result<View>>>,
    next_fetch: Option<Instant>,
    preview_fetch: Option<PreviewFetch>,
    activity_images: BTreeMap<usize, Result<egui::TextureHandle, String>>,
    pub(super) previews: preview_tabs::Tabs,
    pub(super) preview_open: bool,
    web_projects: BTreeMap<(Id, usize), LocalProject>,
    change: Option<(Mutation, JoinHandle<Result<Target>>)>,
    plan_draft: Option<plans::Draft>,
    task_edit: Option<(Id, JoinHandle<Result<()>>)>,
    task_title: Option<String>,
    task_filter: TaskFilter,
    task_search: String,
    retry: Option<Mutation>,
    error: Option<String>,
    read_error: Option<String>,
    drafts: BTreeMap<Option<Id>, Draft>,
    files: Option<SharedFiles>,
    file_query: Option<JoinHandle<Result<SharedFiles>>>,
    file_error: Option<String>,
    recipients: Option<ShareRecipients>,
    recipient_query: Option<JoinHandle<Result<ShareRecipients>>>,
    file_shares: Vec<FileShare>,
    sharing_error: Option<String>,
    capabilities: Capabilities,
    notice_feed: Option<inbox::live::Feed>,
    pending_notice: Option<super::system_notifications::SharedRunLink>,
    model: Option<String>,
    workflow: Option<String>,
    generic: bool,
    question_id: Option<usize>,
    answer: String,
    choices: BTreeSet<String>,
    exiting: bool,
}

impl State {
    pub(super) fn new(restore: bool) -> Self {
        Self {
            restore,
            ..Self::default()
        }
    }

    pub(super) fn has_workspace(&self) -> bool {
        self.restore
            || self.joining.is_some()
            || self.peer.is_some()
            || self.worker.is_some()
            || !self.file_shares.is_empty()
    }

    pub(super) fn connected(&self) -> bool {
        self.peer.is_some()
    }

    fn join_from_clipboard(&mut self, runtime: &Runtime, root: &Path) {
        let invite = arboard::Clipboard::new().and_then(|mut clipboard| clipboard.get_text());
        match invite {
            Ok(link) if link.trim().starts_with("mocon://pair?") && link.trim().len() <= 2048 => {
                self.join(runtime, root, Some(link.trim().into()));
            }
            _ => self.error = Some("请复制家庭节点的邀请，或在下方粘贴。".into()),
        }
    }

    fn join(&mut self, runtime: &Runtime, root: &Path, invite: Option<String>) {
        let root = root.to_owned();
        self.error = None;
        self.joining =
            Some(runtime.spawn(async move { DesktopPeer::connect(&root, invite).await }));
    }

    fn start_worker(&mut self, runtime: &Runtime, root: PathBuf) {
        let Some(peer) = self.peer.clone() else {
            return;
        };
        let (stop, stopped) = oneshot::channel();
        self.worker_error = None;
        self.worker = Some(LocalWorker {
            stop: Some(stop),
            job: runtime.spawn(async move { peer.serve(&root, stopped).await }),
        });
    }

    fn navigate(&mut self, target: Target) {
        if let Some(query) = self.file_query.take() {
            query.abort();
        }
        self.files = None;
        self.file_error = None;
        if let Some(fetch) = self.fetch.take() {
            fetch.abort();
        }
        if let Some(fetch) = self.preview_fetch.take() {
            fetch.job.abort();
        }
        self.activity_images.clear();
        self.plan_draft = None;
        self.task_title = None;
        self.target = target;
        self.view = None;
        self.next_fetch = None;
        self.read_error = None;
        self.question_id = None;
        self.answer.clear();
        self.choices.clear();
    }

    pub(super) fn add_excerpt(&mut self, excerpt: preview_tabs::Excerpt) {
        let (task, target) = match &self.target {
            Target::Run(task, _) | Target::NotificationRun { task, .. } => {
                (Some(task.clone()), Some(Target::Thread(task.clone(), None)))
            }
            Target::OutlineRun(request, _) => (
                Some(request.task.clone()), Some(Target::Thread(request.task.clone(), None))
            ),
            Target::Thread(task, _) => {
                if !self.drafts.contains_key(&Some(task.clone())) {
                    self.error = Some("请在会话加载完成后加入片段".into());
                    return;
                }
                (Some(task.clone()), None)
            }
            _ => {
                self.task_filter = TaskFilter::default();
                (None, Some(Target::Tasks(None)))
            }
        };
        let draft = self.drafts.entry(task).or_default();
        if draft.attachment_count() >= run::MAX_ATTACHMENTS {
            self.error = Some("请为片段留出一个附件位置".into());
            return;
        }
        draft.excerpts.push(excerpt);
        if let Some(target) = target {
            self.navigate(target);
        }
    }

    fn activate_preview(&mut self, source: preview_tabs::Source) -> bool {
        let open = self.previews.activate(source);
        self.preview_open |= open;
        open
    }

    fn push_preview(
        &mut self,
        source: preview_tabs::Source,
        name: String,
        content: preview_tabs::Content,
    ) {
        self.previews
            .push(preview_tabs::Tab::new(source, name, content));
        self.preview_open = true;
    }

    fn preview_file(
        &mut self,
        runtime: &Runtime,
        destination: PreviewDestination,
        path: String,
        name: String,
        request: PreviewRequest,
    ) {
        let Some(peer) = self.peer.clone() else {
            return;
        };
        let job = runtime.spawn(request.load(peer, path, name.clone()));
        self.preview_fetch = Some(PreviewFetch {
            destination,
            name,
            job,
        });
    }

    fn preview_attachment(
        &mut self,
        runtime: &Runtime,
        detail: &Detail,
        index: usize,
        filens: Option<&Filens>,
    ) -> Result<()> {
        let id = u128::from_str_radix(&detail.run.id.0, 16)?;
        let number = index + 1;
        let source = preview_tabs::Source::SharedAttachment(id, number);
        if self.activate_preview(source) {
            return Ok(());
        }
        let request = if detail.image_attachments.contains(&number) {
            PreviewRequest::Image { generated: false }
        } else {
            detail
                .document_attachments
                .iter()
                .find(|doc| doc.number == number)
                .and_then(|doc| run::DocumentFormat::parse(&doc.format).ok())
                .and_then(|format| PreviewRequest::document(filens, format, &mut None))
                .unwrap_or(PreviewRequest::Text)
        };
        let mode = if matches!(&request, PreviewRequest::Text) {
            "text"
        } else {
            "file"
        };
        self.preview_file(
            runtime,
            PreviewDestination::Tab(source),
            attachment_preview_path(&detail.run.id, number, mode),
            detail.attachments[index].clone(),
            request,
        );
        Ok(())
    }

    fn preview_citation(&mut self, runtime: &Runtime, run: &Id, reference: &str) -> Result<()> {
        let path = run_source_path(&run.0, reference)?;
        let source = preview_tabs::Source::SharedCitation(
            u128::from_str_radix(&run.0, 16)?,
            Sha256::digest(reference.as_bytes()).into(),
        );
        if let Some(fetch) = self.preview_fetch.take() {
            fetch.job.abort();
        }
        self.error = None;
        // ponytail: fetch the authorized excerpt. Full files still open through the attachment actions.
        self.preview_file(
            runtime,
            PreviewDestination::Tab(source),
            path,
            "原文".into(),
            PreviewRequest::Citation,
        );
        Ok(())
    }

    fn show_activity_image(
        &mut self,
        ui: &mut Ui,
        runtime: &Runtime,
        detail: &Detail,
        index: usize,
    ) {
        let Some(name) = detail.attachments.get(index) else {
            ui.label("图片已不可用");
            return;
        };
        let number = index + 1;
        if !detail.image_attachments.contains(&number) {
            ui.label("图片已不可用");
            return;
        }
        let id = u128::from_str_radix(&detail.run.id.0, 16).expect("validated run ID");
        let source = preview_tabs::Source::SharedAttachment(id, number);
        let image = self.previews.image(source).or_else(|| {
            self.activity_images
                .get(&index)
                .and_then(|image| image.as_ref().ok())
        });
        if let Some(texture) = image {
            let width = ui.available_width().min(510.0);
            let height = (ui.ctx().content_rect().height() * 0.29).min(260.0);
            ui.add(
                egui::Image::new(texture)
                    .max_size([width, height].into())
                    .corner_radius(8)
                    .alt_text(name),
            );
        } else if let Some(Err(error)) = self.activity_images.get(&index) {
            ui.colored_label(crate::ui::theme::red(), error);
        } else {
            if self.preview_fetch.is_none() {
                self.preview_file(
                    runtime,
                    PreviewDestination::ActivityImage(index),
                    attachment_preview_path(&detail.run.id, number, "file"),
                    name.clone(),
                    PreviewRequest::Image { generated: false },
                );
            }
            ui.label(egui::RichText::new("正在读取图片…").color(crate::ui::theme::muted()));
        }
        let open = ui.add_enabled_ui(self.preview_fetch.is_none(), |ui| {
            quiet_action(ui, "在侧栏打开图片").on_hover_text(name)
        });
        if open.inner.clicked()
            && let Err(error) = self.preview_attachment(runtime, detail, index, None)
        {
            self.error = Some(error.to_string());
        }
    }

    fn preview_artifact(
        &mut self,
        runtime: &Runtime,
        detail: &Detail,
        index: usize,
        filens: Option<&Filens>,
    ) -> Result<()> {
        let id = u128::from_str_radix(&detail.run.id.0, 16)?;
        let number = index + 1;
        let source = preview_tabs::Source::SharedArtifact(id, number);
        if self.activate_preview(source) {
            return Ok(());
        }
        let shared = &detail.artifacts[index];
        let artifact = &shared.artifact;
        let path = format!("v1/runs/{}/artifacts/{number}", detail.run.id.0);
        if artifact.image.is_some() {
            self.preview_file(
                runtime,
                PreviewDestination::Tab(source),
                path,
                artifact.name.clone(),
                PreviewRequest::Image { generated: true },
            );
        } else if let Some(table) = interactive_table::Table::from_artifact(artifact) {
            self.push_preview(
                source,
                table.title.clone(),
                preview_tabs::Content::Table(table_preview::TablePreview::new(table)),
            );
        } else if let Some(format) = shared.format {
            let text = artifact.plain_content()?.into_owned();
            let mut text =
                (!text.is_empty()).then(|| preview_text(&format!("{}.txt", artifact.name), text));
            if let Some(request) = PreviewRequest::document(filens, format, &mut text) {
                self.preview_file(
                    runtime,
                    PreviewDestination::Tab(source),
                    path,
                    artifact.name.clone(),
                    request,
                );
            } else {
                let text = text.context("此产物需要启用本机 filens 版式预览")?;
                self.push_preview(
                    source,
                    artifact.name.clone(),
                    preview_tabs::Content::Text(text),
                );
            }
        } else {
            self.push_preview(
                source,
                artifact.name.clone(),
                preview_tabs::Content::Text(artifact.clone()),
            );
        }
        Ok(())
    }

    fn open_project(
        &mut self,
        runtime: &Runtime,
        run: &Id,
        number: usize,
        source: &str,
    ) -> Result<String> {
        let key = (run.clone(), number);
        if let Some(project) = self.web_projects.get(&key) {
            return Ok(project.address.clone());
        }
        let peer = self.peer.as_ref().context("共享工作区已断开")?;
        let project = LocalProject::from_peer(
            runtime.handle(),
            source,
            peer.connection.clone(),
            &run.0,
            number,
        )?;
        let address = project.address.clone();
        self.web_projects.insert(key, project);
        Ok(address)
    }

    fn send(&mut self, runtime: &Runtime, mutation: Mutation) {
        let Some(peer) = self.peer.clone() else {
            return;
        };
        self.error = None;
        let request = mutation.clone();
        self.change = Some((
            mutation,
            runtime.spawn(async move { request.send(peer).await }),
        ));
    }

    fn edit_task(&mut self, runtime: &Runtime, id: &Id, body: Value) {
        let Some(peer) = self.peer.clone().filter(|_| self.task_edit.is_none()) else {
            return;
        };
        self.error = None;
        let path = format!("v1/tasks/{}", id.0);
        self.task_edit = Some((
            id.clone(),
            runtime.spawn(async move {
                let response = peer
                    .connection
                    .send(Method::PATCH, &path, |request| request.json(&body))
                    .await?;
                read_reply::<Value>(response, 32 * 1024).await?;
                Ok(())
            }),
        ));
    }

    pub(super) fn stop_for_exit(&mut self) -> bool {
        let waiting = self.worker.is_some()
            || self.change.is_some()
            || self.task_edit.is_some()
            || self.joining.is_some()
            || !self.file_shares.is_empty();
        if waiting {
            self.exiting = true;
            self.stop_worker();
            self.file_shares.iter_mut().for_each(FileShare::stop);
        }
        waiting
    }

    fn stop_worker(&mut self) {
        if let Some(stop) = self.worker.as_mut().and_then(|worker| worker.stop.take()) {
            let _ = stop.send(());
        }
    }

    fn request_share_recipients(&mut self, runtime: &Runtime) {
        let Some(peer) = self.peer.clone() else {
            return;
        };
        self.sharing_error = None;
        self.recipient_query = Some(runtime.spawn(async move {
            let response = peer
                .connection
                .send(Method::GET, "v1/resources/recipients", |request| request)
                .await?;
            read_reply(response, 32 * 1024).await
        }));
    }

    fn share_file(&mut self, runtime: &Runtime, path: PathBuf, recipient: Device) -> Result<()> {
        let peer = self.peer.clone().context("共享工作区已断开")?;
        let file = path
            .file_name()
            .and_then(|file| file.to_str())
            .context("文件名无效")?
            .to_owned();
        anyhow::ensure!(
            self.file_shares.len() < MAX_FILE_SHARES,
            "共享文件数已达上限"
        );
        anyhow::ensure!(
            !self
                .file_shares
                .iter()
                .any(|share| share.recipient == recipient.id && share.file == file),
            "已向此设备共享同名文件，请先撤回旧版",
        );
        self.sharing_error = None;
        let (stop, stopped) = oneshot::channel();
        let (online, status) = watch::channel(false);
        let device_id = recipient.id.0.clone();
        self.file_shares.push(FileShare {
            file,
            recipient: recipient.id,
            recipient_name: recipient.name,
            online: status,
            stop: Some(stop),
            job: runtime
                .spawn(async move { peer.share_file(path, device_id, stopped, online).await }),
        });
        Ok(())
    }

    pub(super) fn poll(
        &mut self,
        ctx: &egui::Context,
        runtime: &Runtime,
        root: &Path,
        visible: bool,
    ) {
        if visible && !self.exiting && std::mem::take(&mut self.restore) {
            self.join(runtime, root, None);
        }
        if self.joining.as_ref().is_some_and(JoinHandle::is_finished) {
            match finish(runtime, self.joining.take().unwrap()) {
                Ok(peer) => {
                    self.invite.clear();
                    self.peer = Some(peer);
                    self.navigate(Target::default());
                    if !self.exiting {
                        self.start_worker(runtime, root.to_owned());
                        if let Some(link) = self.pending_notice.take() {
                            self.open_shared_notification(link);
                        }
                    }
                }
                Err(error) => self.error = Some(format!("无法加入共享工作区：{error:#}")),
            }
        }
        if self
            .worker
            .as_ref()
            .is_some_and(|worker| worker.job.is_finished())
        {
            let worker = self.worker.take().unwrap();
            if let Err(error) = finish(runtime, worker.job) {
                self.worker_error = Some(error.to_string());
            }
        }
        if self
            .change
            .as_ref()
            .is_some_and(|(_, job)| job.is_finished())
        {
            let (mutation, job) = self.change.take().unwrap();
            match finish(runtime, job) {
                Ok(target) => {
                    if let Some((task, submitted)) = &mutation.submitted
                        && self.drafts.get(task) == Some(submitted)
                    {
                        self.drafts.remove(task);
                    }
                    // Answering or resuming from a notice keeps the return link to the inbox page.
                    let target = match (&self.target, &target) {
                        (
                            Target::NotificationRun { task, run, .. },
                            Target::Run(next_task, next_run),
                        ) if task == next_task && run == next_run => self.target.clone(),
                        _ => target,
                    };
                    self.navigate(target);
                }
                Err(error) => {
                    let rejected = error
                        .downcast_ref::<reqwest::Error>()
                        .and_then(reqwest::Error::status)
                        .is_some_and(|status| status.is_client_error() && status.as_u16() != 408);
                    self.retry = (!rejected).then_some(mutation);
                    self.error = Some(format!("操作未确认：{error:#}"));
                    self.next_fetch = None;
                }
            }
        }
        if self
            .task_edit
            .as_ref()
            .is_some_and(|(_, job)| job.is_finished())
        {
            let (task, job) = self.task_edit.take().unwrap();
            match finish(runtime, job) {
                Ok(()) => match &self.target {
                    Target::Tasks(_) => self.navigate(Target::default()),
                    Target::Thread(id, _) if *id == task => {
                        self.task_title = None;
                        if let Some(fetch) = self.fetch.take() {
                            fetch.abort();
                        }
                        self.next_fetch = None;
                    }
                    _ => {}
                },
                Err(error) => self.error = Some(format!("无法更新会话：{error:#}")),
            }
        }
        if self
            .file_query
            .as_ref()
            .is_some_and(JoinHandle::is_finished)
        {
            match finish(runtime, self.file_query.take().unwrap()) {
                Ok(listing) => self.files = Some(listing),
                Err(error) => self.file_error = Some(format!("无法读取共享文件：{error:#}")),
            }
        }
        if self
            .recipient_query
            .as_ref()
            .is_some_and(JoinHandle::is_finished)
        {
            match finish(runtime, self.recipient_query.take().unwrap()) {
                Ok(recipients) => self.recipients = Some(recipients),
                Err(error) => self.sharing_error = Some(format!("无法读取接收设备：{error:#}")),
            }
        }
        while let Some(index) = self
            .file_shares
            .iter()
            .position(|share| share.job.is_finished())
        {
            let share = self.file_shares.remove(index);
            if let Err(error) = finish(runtime, share.job) {
                self.sharing_error = Some(format!("无法共享 {}：{error:#}", share.file));
            }
        }
        if self.fetch.as_ref().is_some_and(JoinHandle::is_finished) {
            match finish(runtime, self.fetch.take().unwrap()) {
                Ok(mut view) => {
                    self.read_error = None;
                    if let View::Tasks(_, capabilities) = &mut view {
                        self.capabilities = std::mem::take(capabilities);
                    }
                    self.view = Some(view);
                    self.next_fetch = Some(Instant::now() + Duration::from_secs(2));
                }
                Err(error) => {
                    let description = match &self.target {
                        Target::Notifications(_) => "无法读取任务通知",
                        Target::NodeHealth => "无法读取家庭节点状态",
                        _ => "无法读取共享会话",
                    };
                    self.read_error = Some(format!("{description}：{error:#}"));
                    self.next_fetch = Some(Instant::now() + Duration::from_secs(4));
                }
            }
        }
        if self
            .preview_fetch
            .as_ref()
            .is_some_and(|fetch| fetch.job.is_finished())
        {
            let PreviewFetch {
                destination,
                name,
                job,
            } = self.preview_fetch.take().unwrap();
            let loaded = finish(runtime, job);
            match (destination, loaded) {
                (PreviewDestination::ActivityImage(index), loaded) => {
                    // ponytail: cache thumbnails for the current run. Full-size files use the sidebar tabs.
                    let texture = loaded.and_then(|loaded| match loaded {
                        LoadedPreview::Image(image) => {
                            Ok(super::bitmap_texture(ctx, &name, image, 1200))
                        }
                        _ => anyhow::bail!("家庭节点返回了无效的图片预览"),
                    });
                    self.activity_images.insert(
                        index,
                        texture.map_err(|error| format!("无法读取图片：{error:#}")),
                    );
                }
                (PreviewDestination::Tab(source), Ok(loaded)) => {
                    let (name, content) = match loaded {
                        LoadedPreview::Text(text) => (name, preview_tabs::Content::Text(text)),
                        LoadedPreview::Citation { title, text } => {
                            self.previews.close_source(source);
                            (title, preview_tabs::Content::Text(text))
                        }
                        LoadedPreview::Image(image) => {
                            let texture = super::bitmap_texture(ctx, &name, image, 4096);
                            (name, preview_tabs::Content::Image(texture))
                        }
                        #[cfg(any(windows, target_os = "macos"))]
                        LoadedPreview::Document(document, viewer, text) => {
                            (name, preview_tabs::Content::Document {
                                file: super::filens_preview::PreviewFile::new(&viewer, document),
                                text,
                                plain: false,
                            })
                        }
                    };
                    self.push_preview(source, name, content);
                }
                (PreviewDestination::Tab(source @ preview_tabs::Source::SharedCitation(..)), Err(error)) => {
                    self.previews.close_source(source);
                    let status = error.downcast_ref::<reqwest::Error>().and_then(reqwest::Error::status);
                    self.error = Some(if matches!(status.map(|code| code.as_u16()), Some(400 | 401 | 403 | 404)) {
                        "此引用无效或来源已不可用".into()
                    } else {
                        format!("无法打开引用原文：{error:#}")
                    });
                }
                (PreviewDestination::Tab(_), Err(error)) => {
                    self.error = Some(format!("无法打开文件预览：{error:#}"));
                }
            }
        }
        if self.exiting {
            if self.worker.is_none()
                && self.change.is_none()
                && self.task_edit.is_none()
                && self.joining.is_none()
                && self.file_shares.is_empty()
            {
                self.exiting = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                ctx.request_repaint_after(Duration::from_millis(150));
            }
            return;
        }
        if visible {
            // ponytail: refresh one displayed page. Use the sync cursor if this view needs a durable cache.
            // Full-text searches run only on demand to avoid repeated history scans.
            let live = match &self.target {
                Target::Tasks(_) => self.task_filter.query.is_empty(),
                Target::Notifications(page) => page.before.is_none(),
                Target::NodeHealth => false,
                _ => true,
            };
            if self.fetch.is_none()
                && self.change.is_none()
                && self.task_edit.is_none()
                && self.next_fetch.is_none_or(|when| live && Instant::now() >= when)
                && let Some(peer) = self.peer.clone()
            {
                let target = self.target.clone();
                let filter = self.task_filter.clone();
                self.fetch =
                    Some(runtime.spawn(async move { View::load(&peer, target, filter).await }));
            }
            ctx.request_repaint_after(Duration::from_millis(200));
        } else if self.joining.is_some()
            || self.change.is_some()
            || self.task_edit.is_some()
            || !self.file_shares.is_empty()
            || self
                .worker
                .as_ref()
                .is_some_and(|worker| worker.stop.is_none())
        {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
    }

    pub(super) fn show_join(&mut self, ui: &mut Ui, runtime: &Runtime, root: &Path) {
        ui.strong("加入共享工作区");
        ui.label("在发出邀请的电脑上打开「连接设备」，然后复制邀请。");
        if let Some(error) = &self.error {
            ui.colored_label(crate::ui::theme::red(), error);
        }
        let can_join =
            self.joining.is_none() && self.worker.is_none() && self.file_shares.is_empty();
        if ui
            .add_enabled(can_join, primary("粘贴加入", 130.0))
            .clicked()
        {
            self.join_from_clipboard(runtime, root);
        }
        ui.collapsing("手动粘贴", |ui| {
            let field = ui.add_enabled(
                can_join,
                egui::TextEdit::singleline(&mut self.invite)
                    .password(true)
                    .char_limit(2048)
                    .desired_width(f32::INFINITY)
                    .hint_text("粘贴邀请链接"),
            );
            let enter = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            let ready = can_join && !self.invite.trim().is_empty();
            if ui.add_enabled(ready, egui::Button::new("加入")).clicked() || ready && enter {
                self.join(runtime, root, Some(self.invite.trim().into()));
            }
        });
        if !can_join {
            ui.spinner();
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        runtime: &Runtime,
        root: &Path,
        filens: Option<&Filens>,
        markdown: &mut egui_commonmark::CommonMarkCache,
    ) {
        settings(ui, |ui| {
            if self.exiting {
                ui.label("正在退出共享工作区");
                return;
            }
            if self.peer.is_none() {
                self.show_join(ui, runtime, root);
                return;
            }
            if let Some(error) = self.error.as_ref().or(self.read_error.as_ref()) {
                ui.colored_label(crate::ui::theme::red(), error);
            }
            if self
                .preview_fetch
                .as_ref()
                .is_some_and(|fetch| matches!(fetch.destination, PreviewDestination::Tab(_)))
            {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("正在读取文件预览");
                });
            }
            ui.horizontal_wrapped(|ui| {
                if self.target != Target::default() && ui.button("返回共享会话").clicked() {
                    self.navigate(Target::default());
                }
                if ui.button("刷新").clicked() {
                    self.next_fetch = None;
                }
                if self.capabilities.node_health
                    && self.target != Target::NodeHealth
                    && ui.button("家庭节点状态").clicked()
                {
                    self.navigate(Target::NodeHealth);
                }
                if self.capabilities.paired_schedules
                    && !matches!(self.target, Target::Plans(None))
                    && ui.button("计划任务").clicked()
                {
                    self.navigate(Target::Plans(None));
                }
                if self.capabilities.notification_inbox {
                    let label = match &self.target {
                        Target::Notifications(page) if page.before.is_some() => Some("最新通知"),
                        Target::Notifications(_) => None,
                        _ => Some("任务通知"),
                    };
                    if let Some(label) = label
                        && ui.button(label).clicked()
                    {
                        let page = match &self.target {
                            Target::Notifications(page) => inbox::Page {
                                before: None,
                                ..page.clone()
                            },
                            _ => inbox::Page {
                                before: None,
                                include_failed: self.capabilities.failure_notifications,
                                pending_only: false,
                            },
                        };
                        self.navigate(Target::Notifications(page));
                    }
                }
                if ui
                    .add_enabled(
                        self.change.is_none() && self.task_edit.is_none(),
                        egui::Button::new("断开连接"),
                    )
                    .clicked()
                {
                    match DesktopPeer::forget(root) {
                        Ok(()) => {
                            self.stop_worker();
                            let worker = self.worker.take();
                            let mut file_shares = std::mem::take(&mut self.file_shares);
                            file_shares.iter_mut().for_each(FileShare::stop);
                            if let Some(query) = self.recipient_query.take() {
                                query.abort();
                            }
                            if let Some(fetch) = self.preview_fetch.take() {
                                fetch.job.abort();
                            }
                            *self = Self {
                                worker,
                                file_shares,
                                ..Self::default()
                            };
                        }
                        Err(error) => self.error = Some(error.to_string()),
                    }
                }
            });
            if self.peer.is_none() {
                return;
            }
            if let Some(error) = &self.worker_error {
                ui.label("本机接管未就绪").on_hover_text(error);
                if ui.button("启用本机接管").clicked() {
                    self.start_worker(runtime, root.to_owned());
                }
            }
            if self.capabilities.device_file_share_recipients {
                self.show_file_shares(ui, runtime);
            }
            if let Some(retry) = self.retry.clone() {
                ui.horizontal(|ui| {
                    if ui.button("重试上次操作").clicked() {
                        self.retry = None;
                        self.send(runtime, retry);
                    }
                    if ui.button("关闭重试").clicked() {
                        self.retry = None;
                        self.error = None;
                    }
                });
            }
            if matches!(self.target, Target::Tasks(_)) {
                self.task_filters(ui);
            }
            if let Target::Outline(request) = &self.target
                && ui.button("返回会话").clicked()
            {
                self.navigate(Target::Thread(request.task.clone(), None));
                return;
            }
            let Some(view) = self.view.take() else {
                if self.fetch.is_some() {
                    ui.spinner();
                }
                return;
            };
            let target = self.target.clone();
            match &view {
                View::Tasks(tasks, _) => {
                    if self.task_filter.scope == TaskScope::Current && self.task_filter.query.is_empty() {
                        self.compose(ui, runtime, None, None);
                        ui.separator();
                    }
                    if tasks.tasks.is_empty() {
                        ui.label(if self.task_filter.query.is_empty() {
                            "这里还没有会话。"
                        } else {
                            "没有匹配的会话。"
                        });
                    }
                    for task in &tasks.tasks {
                        if history_row(ui, &task.title, false).clicked() {
                            self.navigate(task.target());
                        }
                    }
                    if let Some(before) = &tasks.next_before
                        && ui.button("更早的会话").clicked()
                    {
                        self.navigate(Target::Tasks(Some(before.clone())));
                    }
                }
                View::Thread(thread) => {
                    self.show_thread_header(ui, runtime, thread);
                    for run in &thread.runs {
                        if history_row(ui, &run.prompt, false)
                            .on_hover_text(run.status())
                            .clicked()
                        {
                            self.navigate(Target::Run(thread.task.id.clone(), run.id.clone()));
                        }
                    }
                    if let Some(before) = &thread.next_before
                        && ui.button("更早的运行").clicked()
                    {
                        self.navigate(Target::Thread(thread.task.id.clone(), Some(before.clone())));
                    }
                    self.compose(ui, runtime, Some(thread.task.id.clone()), thread.branch_draft.as_ref());
                }
                View::Outline(outline) => {
                    if let Target::Outline(request) = target.clone() {
                        self.show_outline(ui, request, outline);
                    }
                }
                View::Run(detail, workers) => {
                    self.show_run(ui, runtime, detail, &workers.workers, filens, markdown)
                }
                View::Plans(plans) => self.show_plans(ui, runtime, plans),
                View::Plan(plan, runs) => self.show_plan(ui, runtime, plan, runs),
                View::NodeHealth(health) => card(ui, |ui| {
                    ui.strong(match health.execution {
                        NodeExecution::Idle => "可以接收新任务",
                        NodeExecution::Running => "正在执行任务",
                        NodeExecution::PendingSave => "等待保存上一条任务",
                    });
                    let seconds = health.uptime_seconds;
                    ui.label(format!(
                        "已运行 {:02}:{:02}:{:02}",
                        seconds / 3600,
                        seconds / 60 % 60,
                        seconds % 60
                    ));
                    if let Some(limit) = health.queue_limit {
                        ui.label(format!("队列待执行 {} / {limit}", health.queued_runs));
                    } else if health.queued_runs > 0 {
                        ui.label(format!("队列已暂停 · {} 项待执行", health.queued_runs));
                    }
                    ui.label(if health.default_chat_configured {
                        "默认对话模型已配置"
                    } else {
                        "默认对话模型或凭据未配置"
                    });
                    let size = |bytes: u64| {
                        [(40, "TiB"), (30, "GiB"), (20, "MiB"), (10, "KiB")]
                            .into_iter()
                            .find(|(power, _)| bytes >= 1_u64 << power)
                            .map_or_else(
                                || format!("{bytes} B"),
                                |(power, unit)| {
                                    format!("{:.1} {unit}", bytes as f64 / (1_u64 << power) as f64)
                                },
                            )
                    };
                    for (label, value) in [
                        ("数据盘可用空间", health.resources.data_available_bytes),
                        ("节点进程内存", health.resources.process_resident_bytes),
                    ] {
                        if let Some(bytes) = value {
                            ui.label(format!("{label} {}", size(bytes)));
                        }
                    }
                    if let Some(samples) = &health.recent_samples {
                        egui::CollapsingHeader::new("最近 10 分钟的进程资源").show(ui, |ui| {
                            if samples.is_empty() {
                                ui.label("等待节点采样。稍后刷新查看。");
                            }
                            for sample in samples.iter().rev() {
                                let age = seconds.saturating_sub(sample.uptime_seconds);
                                ui.horizontal_wrapped(|ui| {
                                    ui.weak(format!("{:02}:{:02} 前", age / 60, age % 60));
                                    if let Some(cpu) = sample.process_cpu_percent {
                                        ui.label(format!("CPU {cpu:.1}%"));
                                    }
                                    if let Some(bytes) = sample.process_resident_bytes {
                                        ui.label(format!("内存 {}", size(bytes)));
                                    }
                                });
                            }
                            if samples.iter().any(|sample| sample.process_cpu_percent.is_some()) {
                                ui.weak("CPU 100% 相当于占用一个逻辑核心");
                            }
                        });
                    }
                }),
                View::Notifications(inbox) => self.show_inbox(ui, inbox),
            }
            if self.target == target {
                self.view = Some(view);
            }
        });
    }

    fn task_filters(&mut self, ui: &mut Ui) {
        let scope = self.task_filter.scope;
        if self.capabilities.paired_task_management {
            ui.horizontal_wrapped(|ui| {
                for (scope, label) in [
                    (TaskScope::Current, "当前"),
                    (TaskScope::Pinned, "置顶"),
                    (TaskScope::Archived, "归档"),
                ] {
                    ui.selectable_value(&mut self.task_filter.scope, scope, label);
                }
            });
        }
        let mut submit = false;
        if self.capabilities.task_search {
            ui.horizontal_wrapped(|ui| {
                let label = ui.label("搜索会话");
                let input = ui
                    .add(egui::TextEdit::singleline(&mut self.task_search).char_limit(128))
                    .labelled_by(label.id);
                submit = (input.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)))
                    || ui.button("搜索").clicked();
                if !self.task_search.is_empty() && ui.button("清除搜索").clicked() {
                    self.task_search.clear();
                    submit = true;
                }
            });
        }
        if submit {
            self.task_filter.query = self.task_search.trim().into();
        }
        if submit || self.task_filter.scope != scope {
            self.navigate(Target::default());
        }
    }

    fn show_thread_header(&mut self, ui: &mut Ui, runtime: &Runtime, thread: &Thread) {
        let task = &thread.task;
        let mut edit = None;
        let mut rename = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(heading(&task.title, 21.0));
            if thread.conversation_outline && ui.button("会话导航").clicked() {
                ui.ctx().data_mut(|data| data.remove::<String>(egui::Id::new(("outline-search", &task.id.0))));
                self.navigate(Target::Outline(OutlineRequest { task: task.id.clone(), before: None, query: String::new() }));
            }
            if thread.editable {
                ui.add_enabled_ui(self.task_edit.is_none(), |ui| {
                    ui.menu_button("会话操作", |ui| {
                        if ui.button("重命名").clicked() {
                            rename = true;
                            self.task_title = Some(task.title.clone());
                            ui.close();
                        }
                        if ui
                            .button(if task.pinned { "取消置顶" } else { "置顶" })
                            .clicked()
                        {
                            edit = Some(json!({"pinned": !task.pinned}));
                            ui.close();
                        }
                        if ui
                            .button(if task.archived { "恢复到当前列表" } else { "归档" })
                            .clicked()
                        {
                            edit = Some(json!({"archived": !task.archived}));
                            ui.close();
                        }
                    });
                });
            }
            if self.task_edit.as_ref().is_some_and(|(id, _)| id == &task.id) {
                ui.spinner();
            }
        });
        if let Some(title) = &mut self.task_title {
            let mut cancel = false;
            ui.add_enabled_ui(self.task_edit.is_none(), |ui| {
                ui.horizontal_wrapped(|ui| {
                    let label = ui.label("会话名称");
                    let input = ui
                        .add(egui::TextEdit::singleline(title).char_limit(96))
                        .labelled_by(label.id);
                    if rename {
                        input.request_focus();
                    }
                    let save = ui.button("保存名称").clicked()
                        || (input.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)));
                    if save {
                        match crate::store::task_title(title) {
                            Ok(title) => edit = Some(json!({"title": title})),
                            Err(error) => self.error = Some(error.to_string()),
                        }
                    }
                    cancel = ui.button("取消").clicked();
                });
            });
            if cancel {
                self.task_title = None;
            }
        }
        if let Some(edit) = edit {
            self.edit_task(runtime, &task.id, edit);
        }
    }

    fn show_file_shares(&mut self, ui: &mut Ui, runtime: &Runtime) {
        ui.collapsing("共享本机文件", |ui| {
            if self.recipients.is_none()
                && self.recipient_query.is_none()
                && self.sharing_error.is_none()
                || ui
                    .add_enabled(
                        self.recipient_query.is_none(),
                        egui::Button::new("刷新设备"),
                    )
                    .clicked()
            {
                self.request_share_recipients(runtime);
            }
            if self.recipient_query.is_some() {
                ui.spinner();
            }
            if let Some(error) = &self.sharing_error {
                ui.colored_label(crate::ui::theme::red(), error);
            }
            let mut chosen = None;
            if let Some(recipients) = &self.recipients {
                if recipients.devices.is_empty() {
                    ui.label("还没有其他配对设备。");
                }
                for device in &recipients.devices {
                    ui.push_id(&device.id.0, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(&device.name);
                            if ui
                                .add_enabled(
                                    self.file_shares.len() < MAX_FILE_SHARES,
                                    egui::Button::new("选择文件…"),
                                )
                                .clicked()
                            {
                                chosen = Some(Device {
                                    id: device.id.clone(),
                                    name: device.name.clone(),
                                });
                            }
                        });
                    });
                }
            }
            for share in &mut self.file_shares {
                let id = ui.id().with((&share.recipient.0, &share.file));
                ui.push_id(id, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("{} · {}", share.file, share.recipient_name));
                        if share.stop.is_none() {
                            ui.label("正在撤回");
                        } else {
                            ui.label(if *share.online.borrow() {
                                "已共享"
                            } else {
                                "正在连接"
                            });
                            if ui.button("撤回").clicked() {
                                share.stop();
                            }
                        }
                    });
                });
            }
            if let Some(recipient) = chosen
                && let Some(path) = rfd::FileDialog::new().set_title("选择共享文件").pick_file()
                && let Err(error) = self.share_file(runtime, path, recipient)
            {
                self.sharing_error = Some(error.to_string());
            }
        });
    }

    fn compose(&mut self, ui: &mut Ui, runtime: &Runtime, task: Option<Id>, branch: Option<&BranchDraft>) {
        let ready = self.change.is_none() && self.retry.is_none();
        if let Some(branch) = branch && !self.drafts.contains_key(&task) {
            self.workflow = branch.workflow.clone();
            self.generic = self.workflow.is_none();
            self.drafts.insert(task.clone(), Draft {
                text: branch.prompt.clone(),
                branch_attachments: branch.attachments.clone(),
                ..Draft::default()
            });
        }
        card(ui, |ui| {
            if self
                .model
                .as_ref()
                .is_some_and(|model| !self.capabilities.models.contains(model))
            {
                self.model = None;
            }
            let draft = self.drafts.entry(task.clone()).or_default();
            ui.add(
                egui::TextEdit::multiline(&mut draft.text)
                    .hint_text(if task.is_some() {
                        "继续这个会话"
                    } else {
                        "发起共享任务"
                    })
                    .desired_width(f32::INFINITY)
                    .desired_rows(3)
                    .char_limit(run::MAX_PROMPT),
            );
            let prompt = draft.text.trim();
            let mut send = false;
            let available = self
                .capabilities
                .workflows
                .iter()
                .chain(&self.capabilities.retrieval_sources)
                .filter(|workflow| !workflow.image_generation && !workflow.video_generation);
            ui.horizontal_wrapped(|ui| {
                if self.capabilities.device_file_sharing
                    && ui
                        .add_enabled(
                            ready
                                && self.file_query.is_none()
                                && draft.attachment_count() < run::MAX_ATTACHMENTS,
                            egui::Button::new("添加共享文件"),
                        )
                        .clicked()
                    && let Some(peer) = self.peer.clone()
                {
                    self.files = None;
                    self.file_error = None;
                    self.file_query = Some(runtime.spawn(async move {
                        let response = peer
                            .connection
                            .send(Method::GET, "v1/resources", |request| request)
                            .await?;
                        read_reply(response, 512 * 1024).await
                    }));
                }
                if self.capabilities.models.len() > 1
                    && !self
                        .workflow
                        .as_deref()
                        .is_some_and(|id| id.starts_with("retrieval:"))
                {
                    egui::ComboBox::from_id_salt("shared-model")
                        .selected_text(self.model.as_deref().unwrap_or("默认模型"))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.model, None, "默认模型");
                            for model in &self.capabilities.models {
                                ui.selectable_value(&mut self.model, Some(model.clone()), model);
                            }
                        });
                }
                if self.workflow.is_some() || available.clone().next().is_some() {
                    let default = if self.generic {
                        "通用任务"
                    } else {
                        "自动选择"
                    };
                    let title = self.workflow.as_deref().map_or(default, |id| {
                        available
                            .clone()
                            .find(|workflow| workflow.id == id)
                            .map_or("资料源或工作流已不可用", |workflow| {
                                workflow.title.as_str()
                            })
                    });
                    let picker = egui::ComboBox::from_id_salt("shared-workflow")
                        .selected_text(title)
                        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                        .show_ui(ui, |ui| {
                            for (generic, label) in [(false, "自动选择"), (true, "通用任务")]
                            {
                                if ui
                                    .selectable_label(
                                        self.workflow.is_none() && self.generic == generic,
                                        label,
                                    )
                                    .clicked()
                                {
                                    self.workflow = None;
                                    self.generic = generic;
                                    ui.close();
                                }
                            }
                            let choose = |ui: &mut Ui, research| {
                                available.clone().filter(|workflow| workflow.research == research)
                                    .find_map(|workflow| {
                                        ui.selectable_label(
                                            self.workflow.as_deref() == Some(workflow.id.as_str()),
                                            &workflow.title,
                                        )
                                        .clicked()
                                        .then(|| workflow.id.clone())
                                    })
                            };
                            let research = if available.clone().any(|workflow| workflow.research) {
                                egui::CollapsingHeader::new("研究")
                                    .show(ui, |ui| choose(ui, true))
                                    .body_returned
                                    .flatten()
                            } else {
                                None
                            };
                            if let Some(id) = research.or_else(|| choose(ui, false)) {
                                self.workflow = Some(id);
                                self.generic = false;
                                ui.close();
                            }
                        });
                    picker.response.widget_info(|| {
                        let mut info = egui::WidgetInfo::labeled(
                            egui::WidgetType::ComboBox,
                            picker.response.enabled(),
                            "工作流",
                        );
                        info.current_text_value = Some(title.to_owned());
                        info
                    });
                }
                let selection_available = self
                    .workflow
                    .as_ref()
                    .is_none_or(|id| available.clone().any(|workflow| &workflow.id == id));
                send = ui
                    .add_enabled(
                        ready && selection_available && !prompt.is_empty(),
                        primary("发送", 76.0),
                    )
                    .clicked();
            });
            if self.file_query.is_some() {
                ui.spinner();
            } else if let Some(error) = &self.file_error {
                ui.label(error);
            } else if let Some(listing) = &self.files {
                let mut choices = listing
                    .files
                    .iter()
                    .filter(|file| !draft.files.iter().any(|selected| selected.id == file.id))
                    .peekable();
                if choices.peek().is_none() {
                    ui.label("目前没有可添加的共享文件。");
                }
                let mut picked = None;
                for file in choices {
                    ui.push_id(&file.id, |ui| {
                        if ui
                            .add_enabled(
                                ready,
                                egui::Button::new(format!("{} · {}", file.name, file.source)),
                            )
                            .clicked()
                        {
                            picked = Some(file.clone());
                        }
                    });
                }
                if let Some(file) = picked {
                    if draft.attachment_count() < run::MAX_ATTACHMENTS {
                        draft.files.push(file);
                    }
                    self.files = None;
                }
            }
            draft.files.retain(|file| {
                let mut remove = false;
                ui.push_id(&file.id, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(&file.name);
                        remove = ui.add_enabled(ready, egui::Button::new("移除")).clicked();
                    });
                });
                !remove
            });
            draft.excerpts.retain(|excerpt| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(&excerpt.name);
                    !ui.add_enabled(ready, egui::Button::new("移除")).clicked()
                }).inner
            });
            if !draft.branch_attachments.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("原附件 · {}", draft.branch_attachments.join("、")));
                    if ui.add_enabled(ready, egui::Button::new("移除原附件")).clicked() {
                        draft.branch_attachments.clear();
                    }
                });
            }
            if send {
                let model = self.model.as_ref().filter(|_| {
                    !self
                        .workflow
                        .as_deref()
                        .is_some_and(|id| id.starts_with("retrieval:"))
                });
                let mut body = json!({
                    "prompt": draft.text, "task_id": task.as_ref().map(|id| &id.0),
                    "workflow": self.workflow, "generic": self.generic, "model": model
                });
                if !draft.files.is_empty() || !draft.excerpts.is_empty() {
                    body["attachments"] = json!(
                        draft
                            .files
                            .iter()
                            .map(|file| json!({"resource_id": file.id}))
                            .chain(draft.excerpts.iter().map(|excerpt| {
                                json!({"name": excerpt.name, "text": excerpt.text})
                            }))
                            .collect::<Vec<_>>()
                    );
                }
                if !draft.branch_attachments.is_empty() {
                    body["branch_attachments"] = json!(true);
                }
                let submitted = Some((task, draft.clone()));
                self.operate(runtime, "v1/runs".into(), body, submitted);
            }
        });
    }

    fn operate(
        &mut self,
        runtime: &Runtime,
        path: String,
        body: Value,
        submitted: Option<(Option<Id>, Draft)>,
    ) {
        match Mutation::new(path, body, submitted) {
            Ok(mutation) => self.send(runtime, mutation),
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    fn show_outline(&mut self, ui: &mut Ui, mut request: OutlineRequest, outline: &Outline) {
        ui.label(heading("会话导航", 21.0));
        let field = egui::Id::new(("outline-search", &request.task.0));
        let mut search = ui.ctx().data(|data| data.get_temp::<String>(field))
            .unwrap_or_else(|| request.query.clone());
        let submitted = ui.horizontal_wrapped(|ui| {
            let label = ui.label("筛选提问");
            let input = ui.text_edit_singleline(&mut search).labelled_by(label.id);
            ui.button("查找").clicked()
                || input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
        }).inner;
        ui.ctx().data_mut(|data| data.insert_temp(field, search.clone()));
        if submitted {
            request.before = None;
            request.query = search.trim().into();
            self.navigate(Target::Outline(request));
            return;
        }
        if outline.turns.is_empty() {
            ui.label("没有匹配的提问。");
        }
        for turn in &outline.turns {
            if history_row(ui, &turn.preview, false).clicked() {
                self.navigate(Target::OutlineRun(request, turn.run_id.clone()));
                return;
            }
        }
        if let Some(before) = &outline.next_before && ui.button("更早的提问").clicked() {
            request.before = Some(before.clone());
            self.navigate(Target::Outline(request));
        }
    }

    fn show_run(
        &mut self,
        ui: &mut Ui,
        runtime: &Runtime,
        detail: &Detail,
        workers: &[Worker],
        filens: Option<&Filens>,
        markdown: &mut egui_commonmark::CommonMarkCache,
    ) {
        let back = match &self.target {
            Target::OutlineRun(request, _) if ui.button("返回会话导航").clicked() => {
                Some(Target::Outline(request.clone()))
            }
            Target::Run(task, _) if ui.button("返回会话").clicked() => {
                Some(Target::Thread(task.clone(), None))
            }
            Target::NotificationRun { page, .. } if ui.button("返回通知").clicked() => {
                Some(Target::Notifications(page.clone()))
            }
            _ => None,
        };
        if let Some(back) = back {
            self.navigate(back);
            return;
        }
        let executor = detail
            .executor
            .as_ref()
            .map(|executor| executor.device_id.as_str());
        let own = self.peer.as_ref().map(|peer| peer.device_id.clone());
        let executor_name = executor.map(|id| {
            if id == "home" {
                "家庭节点"
            } else if Some(id) == own.as_deref() {
                "这台电脑"
            } else {
                workers
                    .iter()
                    .find(|worker| worker.device.id.0 == id)
                    .map_or("已配对设备", |worker| worker.device.name.as_str())
            }
        });
        ui.horizontal(|ui| {
            if let Some(wait) = &detail.queue_wait {
                ui.strong(wait.label());
            } else {
                ui.strong(detail.run.status());
            }
            if let Some(name) = executor_name {
                ui.label(name);
            }
        });
        ui.label(heading(&detail.run.prompt, 21.0));
        if let Some(error) = &detail.error {
            ui.colored_label(crate::ui::theme::red(), error);
        }
        if detail.diagnostics_available {
            egui::CollapsingHeader::new("运行诊断")
                .id_salt(&detail.run.id.0)
                .show(ui, |ui| super::run_diagnostics::show(ui, &detail.activities));
        }
        if !detail.attachments.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label("附件");
                for (index, name) in detail.attachments.iter().enumerate() {
                    if ui
                        .add_enabled(self.preview_fetch.is_none(), egui::Button::new(name))
                        .clicked()
                        && let Err(error) = self.preview_attachment(runtime, detail, index, filens)
                    {
                        self.error = Some(error.to_string());
                    }
                }
            });
        }
        let ready = self.change.is_none() && self.retry.is_none();
        let path = format!("v1/runs/{}", detail.run.id.0);
        let mut action = None;
        ui.add_enabled_ui(ready, |ui| {
            ui.horizontal_wrapped(|ui| {
                let status = detail.run.status.as_str();
                let generation = detail.image_generation || detail.video_generation;
                let can_resume = matches!(status, "stopped" | "interrupted" | "failed")
                    && (!generation || detail.image_resume || detail.video_resume);
                if matches!(status, "running" | "queued")
                    && ui.button(if status == "queued" { "取消排队" } else { "停止" }).clicked()
                {
                    action = Some(("cancel", json!({})));
                }
                if can_resume && ui.button("在家庭节点继续").clicked() {
                    action = Some(("resume", json!({})));
                }
                if detail.retry_available
                    && ui.button(if generation { "重新生成" } else { "重新运行" })
                        .on_hover_text("使用原提问、模型和已保存的附件，开始一次新运行")
                        .clicked()
                {
                    action = Some(("retry", Value::Null));
                }
                if detail.branch_available && ui.button("编辑为新任务").clicked() {
                    action = Some(("branch", Value::Null));
                }
                if detail.regenerate_available && ui.button("重新回答").clicked() {
                    action = Some(("regenerate", Value::Null));
                }
                if detail.reply_select_available && ui.button("用此答复继续").clicked() {
                    action = Some(("select_reply", Value::Null));
                }
                if detail.reply_selected {
                    ui.label(egui::RichText::new("用于续问").color(crate::ui::theme::muted()));
                }
                if !generation && (status == "running" || can_resume) {
                    let compatible = workers.iter().filter(|worker| {
                        Some(worker.device.id.0.as_str()) != executor
                            && worker.models.contains_key(&detail.model)
                            && detail.workflow.as_ref().is_none_or(|workflow| worker.workflows.contains_key(workflow))
                    });
                    ui.menu_button("接管任务", |ui| {
                        for worker in compatible {
                            let name = if Some(worker.device.id.0.as_str()) == own.as_deref() {
                                "这台电脑"
                            } else {
                                worker.device.name.as_str()
                            };
                            if ui.button(name).clicked() {
                                action = Some(("handoff", detail.handoff(&worker.device.id.0)));
                                ui.close();
                            }
                        }
                        if status == "running"
                            && executor.is_some_and(|id| id != "home")
                            && ui.button("交回家庭节点").clicked()
                        {
                            action = Some(("handoff", detail.handoff("home")));
                            ui.close();
                        }
                    });
                }
            });
            if let Some(question) = &detail.question
                && let Some(answer) = self.show_question(ui, &path, question)
            {
                action = Some(("answer", json!(UserAnswer { id: question.id, answer })));
            }
        });
        if let Some((verb, body)) = action {
            let path = format!("{path}/{verb}");
            if verb == "branch" {
                match Mutation::new(path, body, None) {
                    Ok(mut mutation) => {
                        mutation.destination = Destination::Thread;
                        self.send(runtime, mutation);
                    }
                    Err(error) => self.error = Some(error.to_string()),
                }
            } else {
                self.operate(runtime, path, body, None);
            }
        }
        if !detail.reply.is_empty()
            || detail
                .activities
                .iter()
                .any(|activity| matches!(activity.kind, ActivityKind::Tool { .. }))
        {
            ui.separator();
        }
        let mut reply_start = 0;
        let mut citation = None;
        for (offset, rows, count) in tool_groups(&detail.reply, &detail.activities) {
            citation = super::render_markdown_link(ui, markdown, &detail.reply[reply_start..offset])
                .or(citation);
            reply_start = offset;
            let first = rows.start;
            show_tool_group(ui, (&detail.run.id.0, "reads", first), count, |ui| {
                for number in rows {
                    let activity = &detail.activities[number];
                    let ActivityKind::Tool { title, ok, preview } = &activity.kind else {
                        continue;
                    };
                    disclosure(ui, (&detail.run.id.0, "tool", number), title, *ok, |ui| {
                        match preview {
                            Some(ToolPreview::Image(index)) => {
                                self.show_activity_image(ui, runtime, detail, *index);
                            }
                            Some(ToolPreview::Text(text)) => {
                                if let Some(index) =
                                    read_attachment_index(activity, &detail.attachments)
                                    && ui
                                        .add_enabled_ui(self.preview_fetch.is_none(), |ui| {
                                            quiet_action(ui, "在侧栏打开附件")
                                        })
                                        .inner
                                        .clicked()
                                    && let Err(error) =
                                        self.preview_attachment(runtime, detail, index, filens)
                                {
                                    self.error = Some(error.to_string());
                                }
                                super::preview_text(ui, text);
                            }
                            Some(ToolPreview::WebSnapshot { text, .. }) => {
                                super::preview_text(ui, text);
                            }
                            Some(ToolPreview::Artifact(index)) => {
                                if let Some(shared) = detail.artifacts.get(*index) {
                                    ui.label(&shared.artifact.name);
                                    if (shared.format.is_some()
                                        || shared.artifact.image.is_some()
                                        || !shared.artifact.content.is_empty())
                                        && ui
                                            .add_enabled_ui(self.preview_fetch.is_none(), |ui| {
                                                quiet_action(ui, "在侧栏预览")
                                            })
                                            .inner
                                            .clicked()
                                        && let Err(error) =
                                            self.preview_artifact(runtime, detail, *index, filens)
                                    {
                                        self.error = Some(error.to_string());
                                    }
                                }
                            }
                            _ => {
                                ui.label(if *ok {
                                    "工具已完成"
                                } else {
                                    "工具执行失败"
                                });
                            }
                        }
                    });
                }
            });
        }
        citation = super::render_markdown_link(ui, markdown, &detail.reply[reply_start..]).or(citation);
        if let Some((_, reference)) = citation {
            if let Err(error) = self.preview_citation(runtime, &detail.run.id, &reference) {
                self.error = Some(error.to_string());
            }
            ui.ctx().request_repaint();
        }
        if !detail.draft.is_empty() {
            ui.label(egui::RichText::new(&detail.draft).color(crate::ui::theme::muted()));
        }
        for (index, shared) in detail.artifacts.iter().enumerate() {
            let artifact = &shared.artifact;
            let title = if detail.approved_artifacts.contains(&(index + 1)) {
                format!("已确认 · {}", artifact.name)
            } else if detail.question.as_ref().is_some_and(|question| question.review_artifacts.contains(&(index + 1))) {
                format!("待审阅 · {}", artifact.name)
            } else {
                artifact.name.clone()
            };
            ui.collapsing(title, |ui| {
                if (shared.format.is_some()
                    || artifact.image.is_some()
                    || !artifact.content.is_empty())
                    && ui
                        .add_enabled(
                            self.preview_fetch.is_none(),
                            egui::Button::new("在侧栏预览"),
                        )
                        .clicked()
                    && let Err(error) = self.preview_artifact(runtime, detail, index, filens)
                {
                    self.error = Some(error.to_string());
                }
                if detail.run.status == "complete"
                    && let Some(source) = software::saved_source(&artifact.name, &artifact.content)
                    && ui.button("在浏览器运行").clicked()
                {
                    match self.open_project(runtime, &detail.run.id, index + 1, source) {
                        Ok(address) => ui.ctx().open_url(egui::OpenUrl::new_tab(address)),
                        Err(error) => self.error = Some(format!("无法启动网页项目：{error:#}")),
                    }
                }
                match artifact.plain_content() {
                    Ok(content) => {
                        ui.label(content.as_ref());
                        if !content.is_empty() && ui.button("复制内容").clicked() {
                            ui.ctx().copy_text(content.into_owned());
                        }
                    }
                    Err(error) => {
                        ui.label(format!("无法读取产物：{error:#}"));
                    }
                }
            });
        }
    }

    fn show_question(&mut self, ui: &mut Ui, path: &str, question: &Question) -> Option<Answer> {
        if self.question_id != Some(question.id) {
            self.question_id = Some(question.id);
            self.answer.clear();
            self.choices.clear();
        }
        ui.strong(&question.text);
        if !question.fields.is_empty() {
            let id = ui.make_persistent_id(("structured-form", path, question.id));
            let form = super::form_fields::input(ui, id, &question.fields);
            return ui.add_enabled(form.is_some(), egui::Button::new("提交表单"))
                .clicked().then_some(form).flatten().map(Answer::Form);
        }
        for step in &question.plan {
            ui.label(step);
        }
        let artifact_review = !question.review_artifacts.is_empty();
        let review = artifact_review || !question.plan.is_empty();
        if review && ui.button(if artifact_review { "确认交付" } else { "确认计划" }).clicked() {
            return Some(Answer::Review(PlanReview::Approve));
        }
        if question.options.is_empty() {
            ui.add(
                egui::TextEdit::multiline(&mut self.answer)
                    .desired_width(f32::INFINITY)
                    .desired_rows(2)
                    .char_limit(run::MAX_PROMPT),
            );
        } else if question.multi_select {
            for option in &question.options {
                let mut selected = self.choices.contains(option);
                if ui.checkbox(&mut selected, option).changed() {
                    if selected {
                        self.choices.insert(option.clone());
                    } else {
                        self.choices.remove(option);
                    }
                }
            }
        } else {
            for option in &question.options {
                if ui.radio(self.answer == *option, option).clicked() {
                    self.answer.clone_from(option);
                }
            }
        }
        let text = self.answer.trim();
        let ready = if question.multi_select {
            !self.choices.is_empty()
        } else {
            !text.is_empty()
        };
        let label = if review {
            "提交修改意见"
        } else {
            "发送补充信息"
        };
        ui.add_enabled(ready, egui::Button::new(label))
            .clicked()
            .then(|| {
                if review {
                    Answer::Review(PlanReview::Revise {
                        feedback: text.into(),
                    })
                } else if question.multi_select {
                    Answer::Choices(self.choices.iter().cloned().collect())
                } else {
                    Answer::Text(text.into())
                }
            })
    }
}

fn finish<T>(runtime: &Runtime, job: JoinHandle<Result<T>>) -> Result<T> {
    runtime.block_on(job).context("工作区操作意外退出")?
}

#[cfg(test)]
#[test]
fn research_menu_opens_and_selects_the_original_workflow() -> Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread().build()?;
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    ctx.style_mut(|style| style.animation_time = 0.0);
    let mut state = State::new(false);
    state.generic = true;
    state.capabilities = serde_json::from_value(json!({
        "models": [],
        "workflows": [
            {"id":"deep-analysis", "title":"深度分析", "research":true},
            {"id":"draft", "title":"起草文档"},
        ]
    }))?;
    let render = |state: &mut State, events| {
        ctx.run(egui::RawInput { events, ..Default::default() }, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| state.compose(ui, &runtime, None, None));
        }).platform_output.accesskit_update.map_or_else(Vec::new, |update| update.nodes)
    };
    let click = |target| vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
        action: egui::accesskit::Action::Click, target, data: None,
    })];
    let picker = render(&mut state, Vec::new()).into_iter()
        .find_map(|(id, node)| (node.label() == Some("工作流")).then_some(id))
        .context("无法找到工作流选择器")?;
    let menu = render(&mut state, click(picker));
    assert!(!menu.iter().any(|(_, node)| node.label() == Some("深度分析")));
    let research = menu.into_iter()
        .find_map(|(id, node)| (node.label() == Some("研究")).then_some(id))
        .context("无法找到研究菜单")?;
    let choice = render(&mut state, click(research)).into_iter()
        .find_map(|(id, node)| (node.label() == Some("深度分析")).then_some(id))
        .context("研究菜单未展开")?;
    render(&mut state, click(choice));
    assert_eq!(state.workflow.as_deref(), Some("deep-analysis"));
    assert!(!state.generic);
    assert!(!egui::Popup::is_any_open(&ctx));
    Ok(())
}

#[cfg(all(test, any(windows, target_os = "macos")))]
#[test]
fn shared_run_opens_saved_files_in_separate_preview_tabs() -> Result<()> {
    use crate::{
        run::{Attachment, Document, DocumentFormat},
        store::History,
    };
    use std::{fs, io::Cursor};

    let ending = "已完成。[第二行原文](mocon-attachment:1/2) · [无效原文](mocon-attachment:1/99)";
    let runtime = Runtime::new()?;
    let home = tempfile::tempdir()?;
    let desktop = tempfile::tempdir()?;
    let diagnostics = home.path().join("plugins/run-diagnostics");
    fs::create_dir_all(&diagnostics)?;
    fs::write(
        diagnostics.join("run-diagnostics.toml"),
        include_str!("../../../../plugins/run-diagnostics/run-diagnostics.toml"),
    )?;
    let mut png = Cursor::new(Vec::new());
    image::RgbImage::from_pixel(2, 2, image::Rgb([12, 40, 85]))
        .write_to(&mut png, image::ImageFormat::Png)?;
    let pdf = b"%PDF-1.4\n% preview fixture\n".to_vec();
    let files = [
        Attachment::from_bytes("notes.txt".into(), b"first line\nsecond line\n".to_vec())?,
        Attachment::from_bytes("photo.png".into(), png.into_inner())?,
        Attachment::from_document(
            "manual.pdf".into(),
            Document::new(DocumentFormat::Pdf, pdf.clone())?,
            Some("first page\nsecond page".into()),
        )?,
        Attachment::from_bytes("notes.txt".into(), b"second attachment\n".to_vec())?,
    ];
    let (task, id) = {
        let mut history = History::open(&History::path(home.path())?)?;
        history.prepare_edge()?;
        let artifact = run::Artifact::from_pdf("report.pdf".into(), "report contents".into(), pdf)?;
        let mut turn: run::Turn = serde_json::from_value(json!({
            "prompt":"复核附件", "model":"local", "reply":format!("先检查。{ending}"), "status":"Complete",
            "attachments": files.iter().map(|file| &file.name).collect::<Vec<_>>(),
            "activities":[
                {"elapsed_ms":7, "reply_offset":"先检查。".len(),
                    "kind":{"Tool":{"title":"查看图片 photo.png", "ok":true, "preview":{"Image":1}}}},
                {"elapsed_ms":8, "reply_offset":"先检查。".len(), "attachment_read":3,
                    "kind":{"Tool":{"title":"读取 notes.txt", "ok":true, "preview":{"Text":"second attachment"}}}},
                {"elapsed_ms":9, "reply_offset":"先检查。已完成。".len(),
                    "kind":{"Tool":{"title":"读取 manual.pdf", "ok":true, "preview":{"Text":"first page"}}}},
                {"elapsed_ms":10, "reply_offset":"先检查。已完成。".len(),
                    "kind":{"Tool":{"title":"读取缺失附件", "ok":false, "preview":{"Text":"附件不可用"}}}},
            ],
            "artifacts":[]
        }))?;
        for response in 0..=24 {
            turn.activities.push(run::Activity {
                elapsed_ms: 11 + response,
                reply_offset: None,
                attachment_read: None,
                kind: run::ActivityKind::Route {
                    provider: if response == 0 { "初始路由" } else { "可用路由" }.into(),
                    model: "local".into(),
                    status: Some(if response == 0 { 429 } else { 200 }),
                    latency_ms: 2,
                    failure: None,
                },
            });
        }
        turn.artifacts.push(artifact);
        let (_, record) = history.begin(None, turn, &files)?;
        let task = history.edge_tasks(None, 1, false, None, None)?.remove(0).id;
        (
            Id::try_from(task).unwrap(),
            Id::try_from(history.edge_run_id(record.id)?.unwrap()).unwrap(),
        )
    };
    let package = desktop.path().join("plugins/filens");
    fs::create_dir_all(package.join("preview"))?;
    fs::write(
        package.join("processor.toml"),
        "version = 1\nkind = 'filens-wasi'\n",
    )?;
    fs::write(
        package.join("converter-core.wasm"),
        wat::parse_str("(module)")?,
    )?;
    fs::write(
        package.join("preview/index.html"),
        "<!doctype html><title>Fixture</title>",
    )?;
    let plugins = crate::plugins::load(&desktop.path().join("plugins"));
    let filens = plugins.filens.as_ref().context("测试预览插件未加载")?;
    let ([invite, _], stop, home_service) =
        runtime.block_on(crate::edge::test_peer_home(home.path().into()))?;
    let peer = runtime.block_on(DesktopPeer::connect(
        desktop.path(),
        Some(invite.link.into()),
    ))?;
    let target = Target::Run(task, id.clone());
    let View::Run(detail, _) =
        runtime.block_on(View::load(&peer, target.clone(), TaskFilter::default()))?
    else {
        anyhow::bail!("无法读取共享运行")
    };
    let ctx = egui::Context::default();
    let mut state = State {
        peer: Some(peer),
        target,
        ..State::default()
    };
    let complete = |state: &mut State| -> Result<()> {
        let deadline = Instant::now() + Duration::from_secs(5);
        while state.preview_fetch.is_some() && Instant::now() < deadline {
            state.poll(&ctx, &runtime, desktop.path(), false);
            std::thread::sleep(Duration::from_millis(10));
        }
        anyhow::ensure!(state.preview_fetch.is_none(), "文件预览未完成");
        anyhow::ensure!(state.error.is_none(), "{:?}", state.error);
        Ok(())
    };
    let run = u128::from_str_radix(&id.0, 16)?;
    let image = preview_tabs::Source::SharedAttachment(run, 2);
    super::install_style(&ctx, super::load_fonts());
    ctx.enable_accesskit();
    ctx.style_mut(|style| style.animation_time = 0.0);
    let mut reply_markdown = egui_commonmark::CommonMarkCache::default();
    let mut render = |state: &mut State, events| {
        ctx.run(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    state.show_run(ui, &runtime, &detail, &[], Some(filens), &mut reply_markdown);
                });
            },
        )
    };
    let click = |frame: egui::FullOutput, label| -> Result<_> {
        let target = frame
            .platform_output
            .accesskit_update
            .context("缺少界面节点")?
            .nodes
            .into_iter()
            .find_map(|(id, node)| (node.label() == Some(label)).then_some(id))
            .with_context(|| format!("找不到操作：{label}"))?;
        Ok(vec![egui::Event::AccessKitActionRequest(
            egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click,
                target,
                data: None,
            },
        )])
    };
    assert!(detail.diagnostics_available);
    let frame = render(&mut state, vec![]);
    let _ = render(&mut state, click(frame, "运行诊断")?);
    fn shows_text(shape: &egui::Shape, expected: &str) -> bool {
        match shape {
            egui::Shape::Text(text) => text.galley.text().contains(expected),
            egui::Shape::Vec(shapes) => shapes.iter().any(|shape| shows_text(shape, expected)),
            _ => false,
        }
    }
    let contains = |frame: &egui::FullOutput, expected| {
        frame.shapes.iter().any(|shape| shows_text(&shape.shape, expected))
    };
    let recent = render(&mut state, vec![]);
    assert!(!contains(&recent, "5. 初始路由"));
    let _ = render(&mut state, click(recent, "只看失败")?);
    let _ = render(&mut state, vec![]);
    let failures = render(&mut state, vec![]);
    assert!(contains(&failures, "5. 初始路由"));
    assert!(!contains(&failures, "6. 可用路由"));
    let _ = render(&mut state, click(failures, "运行诊断")?);
    let frame = render(&mut state, vec![]);
    assert!(state.preview_fetch.is_none());
    assert!(state.activity_images.is_empty());
    assert!(contains(&frame, "读取资料 · 2 次"));
    assert!(contains(&frame, "读取 manual.pdf"));
    assert!(contains(&frame, "读取缺失附件 · 失败"));
    assert!(!contains(&frame, "查看图片 photo.png"));
    let offset = super::tool_reply_offset(&detail.reply, 0, detail.activities[0].reply_offset);
    assert_eq!(detail.reply.split_at(offset), ("先检查。", ending));
    assert_eq!(
        super::tool_reply_offset(&detail.reply, 0, Some(1)),
        detail.reply.len()
    );
    let _ = render(&mut state, click(frame, "读取资料 · 2 次")?);
    let frame = render(&mut state, vec![]);
    assert!(state.preview_fetch.is_none());
    let _ = render(&mut state, click(frame, "查看图片 photo.png")?);
    // The disclosure body starts loading its image on the first fully open frame.
    let _ = render(&mut state, vec![]);
    assert!(state.preview_fetch.is_some());
    complete(&mut state)?;
    assert!(state.activity_images.get(&1).is_some_and(Result::is_ok));
    assert!(state.previews.is_empty());
    let frame = render(&mut state, vec![]);
    assert!(frame.platform_output.accesskit_update.as_ref().is_some_and(|update| {
        update.nodes.iter().any(|(_, node)| {
            node.role() == egui::accesskit::Role::Image && node.label() == Some("photo.png")
        })
    }));
    let _ = render(&mut state, click(frame, "在侧栏打开图片")?);
    complete(&mut state)?;
    assert!(state.preview_open);
    assert!(state.previews.image(image).is_some());
    let frame = render(&mut state, vec![]);
    let _ = render(&mut state, click(frame, "读取 notes.txt")?);
    let frame = render(&mut state, vec![]);
    let _ = render(&mut state, click(frame, "在侧栏打开附件")?);
    complete(&mut state)?;
    assert!(
        state
            .previews
            .activate(preview_tabs::Source::SharedAttachment(run, 4))
    );
    assert!(
        !state
            .previews
            .activate(preview_tabs::Source::SharedAttachment(run, 1))
    );

    let pdf = preview_tabs::Source::SharedAttachment(run, 3);
    let mut fallback = State { peer: state.peer.clone(), ..State::default() };
    fallback.preview_attachment(&runtime, &detail, 2, None)?;
    complete(&mut fallback)?;
    fallback.previews.jump_to(pdf, 1)?;

    state.preview_attachment(&runtime, &detail, 0, None)?;
    complete(&mut state)?;
    state.preview_attachment(&runtime, &detail, 2, Some(filens))?;
    complete(&mut state)?;
    state.preview_artifact(&runtime, &detail, 0, Some(filens))?;
    complete(&mut state)?;
    assert!(state.preview_open);
    assert!(
        state
            .previews
            .activate(preview_tabs::Source::SharedArtifact(run, 1))
    );
    assert!(state.previews.activate(pdf));
    let mut markdown = egui_commonmark::CommonMarkCache::default();
    let mut placement = None;
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        placement = state
            .previews
            .show(ctx, &mut markdown, crate::ui::theme::canvas(), false, false)
            .document;
    });
    assert_eq!(placement.map(|(source, _)| source), Some(pdf));
    assert!(state.previews.activate(image));
    let text = preview_tabs::Source::SharedAttachment(run, 1);
    assert!(state.previews.activate(text));
    state.previews.jump_to(text, 1)?;

    let frame = render(&mut state, vec![]);
    let _ = render(&mut state, click(frame, "第二行原文")?);
    assert!(state.preview_fetch.is_some());
    complete(&mut state)?;
    let source = preview_tabs::Source::SharedCitation(run, Sha256::digest(b"mocon-attachment:1/2").into());
    assert!(state.previews.activate(source));
    let frame = ctx.run(egui::RawInput::default(), |ctx| {
        state.previews.show(ctx, &mut markdown, crate::ui::theme::canvas(), false, false);
    });
    assert!(contains(&frame, "第 2 行\n\nsecond line"));

    let frame = render(&mut state, vec![]);
    let _ = render(&mut state, click(frame, "无效原文")?);
    assert!(state.preview_fetch.is_some());
    assert!(complete(&mut state).is_err());
    assert_eq!(state.error.as_deref(), Some("此引用无效或来源已不可用"));
    assert!(state.previews.activate(source));
    stop.send(()).unwrap();
    runtime.block_on(home_service)??;
    Ok(())
}

#[cfg(test)]
#[test]
fn second_desktop_joins_and_completes_the_same_shared_run() -> Result<()> {
    use axum::{Json, Router, routing::post};
    use std::{fs, sync::{Arc, atomic::{AtomicBool, Ordering}}};
    use tokio::net::TcpListener;

    fn wait_for(state: &mut State, runtime: &Runtime, root: &Path, ready: impl Fn(&State) -> bool) {
        let ctx = egui::Context::default();
        let deadline = Instant::now() + Duration::from_secs(12);
        while !ready(state) && Instant::now() < deadline {
            state.poll(&ctx, runtime, root, true);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(
            ready(state),
            "workspace error {:?}, action error {:?}, worker error {:?}, file sharing error {:?}",
            state.read_error,
            state.error,
            state.worker_error,
            state.sharing_error,
        );
    }

    let runtime = Runtime::new()?;
    let home = tempfile::tempdir()?;
    let second = tempfile::tempdir()?;
    let receiver = tempfile::tempdir()?;
    let (home_model, second_model) = runtime.block_on(async {
        Ok::<_, std::io::Error>((
            TcpListener::bind("127.0.0.1:0").await?,
            TcpListener::bind("127.0.0.1:0").await?,
        ))
    })?;
    for (profile, model) in [(home.path(), &home_model), (second.path(), &second_model)] {
        fs::write(
            profile.join("models.toml"),
            format!(
                "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='test',tools=true}}]",
                model.local_addr()?,
            ),
        )?;
    }
    let finish_at_home = Arc::new(AtomicBool::new(false));
    let finish = Arc::clone(&finish_at_home);
    let home_model = runtime.spawn(async move {
        let routes = Router::new().route(
            "/v1/chat/completions",
            post(move || {
                let finish = Arc::clone(&finish);
                async move {
                    if !finish.load(Ordering::Relaxed) {
                        std::future::pending::<()>().await;
                    }
                    Json(json!({"choices":[{"finish_reason":"stop", "message":{"content":"在家庭节点重试完成"}}]}))
                }
            }),
        );
        axum::serve(home_model, routes).await
    });
    let second_model = runtime.spawn(async {
        let routes = Router::new().route("/v1/chat/completions", post(|| async {
            Json(json!({"choices":[{"finish_reason":"stop", "message":{"content":"来自接管的电脑"}}]}))
        }));
        axum::serve(second_model, routes).await
    });
    let ([invite, receiver_invite], stop, service) =
        runtime.block_on(crate::edge::test_peer_home(home.path().into()))?;
    let mut state = State::default();
    state.join(&runtime, second.path(), Some(invite.link.into()));
    wait_for(&mut state, &runtime, second.path(), |state| {
        matches!(&state.view, Some(View::Tasks(_, _)))
    });
    assert_eq!(state.capabilities.models, ["local"]);
    let device = state.peer.as_ref().unwrap().device_id.clone();
    let receiver = runtime.block_on(DesktopPeer::connect(
        receiver.path(),
        Some(receiver_invite.link.into()),
    ))?;
    state.request_share_recipients(&runtime);
    wait_for(&mut state, &runtime, second.path(), |state| {
        state.recipients.is_some()
    });
    let mut choices = state.recipients.take().unwrap().devices;
    assert_eq!(choices.len(), 1);
    let recipient = choices.pop().unwrap();
    assert_eq!(recipient.id.0, receiver.device_id);
    let file = second.path().join("from-peer.txt");
    fs::write(&file, "original peer snapshot 100%&")?;
    state.share_file(&runtime, file.clone(), recipient)?;
    wait_for(&mut state, &runtime, second.path(), |state| {
        state
            .file_shares
            .first()
            .is_some_and(|share| *share.online.borrow())
    });
    fs::write(file, "private local edit")?;
    let list_files = |peer: DesktopPeer| async move {
        let response = peer
            .connection
            .send(Method::GET, "v1/resources", |request| request)
            .await?;
        read_reply::<SharedFiles>(response, 32 * 1024).await
    };
    assert!(
        runtime
            .block_on(list_files(state.peer.as_ref().unwrap().clone()))?
            .files
            .is_empty()
    );
    let shared = runtime.block_on(list_files(receiver.clone()))?.files;
    assert_eq!(shared.len(), 1);
    assert_eq!(shared[0].name, "from-peer.txt");
    let Target::Run(task, run) = runtime.block_on(
        Mutation::new(
            "v1/runs".into(),
            json!({
                "prompt": "在另一台电脑接管", "generic": true, "model": "local",
                "attachments": [{"resource_id": shared[0].id}]
            }),
            None,
        )?
        .send(receiver.clone()),
    )? else {
        anyhow::bail!("提交后未返回运行标识")
    };
    state.file_shares[0].stop();
    wait_for(&mut state, &runtime, second.path(), |state| {
        state.file_shares.is_empty()
    });
    assert!(
        runtime
            .block_on(list_files(receiver.clone()))?
            .files
            .is_empty()
    );
    state.navigate(Target::Run(task.clone(), run));
    wait_for(&mut state, &runtime, second.path(), |state| {
        matches!(&state.view, Some(View::Run(run, Workers { workers })) if run.run.status == "running"
            && workers.iter().any(|worker| worker.device.id.0 == device))
    });
    let Some(View::Run(run, _)) = &state.view else {
        unreachable!()
    };
    let id = run.run.id.clone();
    state.operate(
        &runtime,
        format!("v1/runs/{}/handoff", id.0),
        json!({"target_device_id":device,"expected_rev":run.revision}),
        None,
    );
    wait_for(&mut state, &runtime, second.path(), |state| {
        matches!(&state.view, Some(View::Run(run, _)) if run.run.id == id
            && run.run.status == "complete" && run.reply == "来自接管的电脑")
    });
    let citation: Value = runtime.block_on(async {
        let response = receiver
            .connection
            .send(
                Method::GET,
                &format!("v1/runs/{}/source", id.0),
                |request| request.query(&[("ref", "mocon-attachment:1/1")]),
            )
            .await?;
        read_reply(response, 32 * 1024).await
    })?;
    assert_eq!(citation["text"], "original peer snapshot 100%&");

    state.navigate(Target::Thread(task.clone(), None));
    wait_for(&mut state, &runtime, second.path(), |state| {
        matches!(&state.view, Some(View::Thread(thread)) if thread.editable)
    });
    state.edit_task(&runtime, &task, json!({"title":"复检工作台","pinned":true}));
    wait_for(&mut state, &runtime, second.path(), |state| {
        matches!(&state.view, Some(View::Thread(thread)) if thread.task.title == "复检工作台" && thread.task.pinned)
    });
    state.task_filter = TaskFilter {
        scope: TaskScope::Pinned,
        query: "100%&".into(),
    };
    state.navigate(Target::default());
    wait_for(&mut state, &runtime, second.path(), |state| {
        matches!(&state.view, Some(View::Tasks(tasks, _)) if tasks.tasks.len() == 1)
    });
    let Some(View::Tasks(tasks, _)) = &state.view else {
        unreachable!()
    };
    let target = tasks.tasks[0].target();
    assert!(matches!(&target, Target::Run(task_id, run_id) if *task_id == task && *run_id == id));
    state.next_fetch = Some(Instant::now());
    state.poll(&egui::Context::default(), &runtime, second.path(), true);
    assert!(state.fetch.is_none());
    state.navigate(target);
    wait_for(&mut state, &runtime, second.path(), |state| {
        matches!(&state.view, Some(View::Run(detail, _)) if detail.run.id == id)
    });

    state.navigate(Target::Thread(task.clone(), None));
    state.edit_task(&runtime, &task, json!({"archived":true}));
    wait_for(&mut state, &runtime, second.path(), |state| {
        matches!(&state.view, Some(View::Thread(thread)) if thread.task.archived)
    });
    state.navigate(Target::default());
    wait_for(&mut state, &runtime, second.path(), |state| {
        matches!(&state.view, Some(View::Tasks(tasks, _)) if tasks.tasks.is_empty())
    });
    state.task_filter.scope = TaskScope::Archived;
    state.navigate(Target::default());
    wait_for(&mut state, &runtime, second.path(), |state| {
        matches!(&state.view, Some(View::Tasks(tasks, _)) if tasks.tasks.len() == 1
            && tasks.tasks[0].archived && tasks.tasks[0].matched_run_id.as_ref() == Some(&id))
    });
    state.navigate(Target::Thread(task.clone(), None));
    state.edit_task(&runtime, &task, json!({"archived":false}));
    wait_for(&mut state, &runtime, second.path(), |state| {
        matches!(&state.view, Some(View::Thread(thread)) if !thread.task.archived)
    });
    assert!(state.stop_for_exit());
    wait_for(&mut state, &runtime, second.path(), |state| {
        state.worker.is_none()
    });

    let mut reopened = State::new(DesktopPeer::has_pairing(second.path()));
    wait_for(
        &mut reopened,
        &runtime,
        second.path(),
        |state| matches!(&state.view, Some(View::Tasks(tasks, _)) if tasks.tasks.len() == 1),
    );
    assert_eq!(reopened.peer.as_ref().unwrap().device_id, device);
    reopened.navigate(Target::Run(task.clone(), id.clone()));
    wait_for(&mut reopened, &runtime, second.path(), |state| {
        matches!(&state.view, Some(View::Run(detail, _)) if detail.run.id == id)
    });
    let draft = Some(task.clone());
    reopened.drafts.entry(draft.clone()).or_default().text = "核对这个片段".into();
    reopened.add_excerpt(preview_tabs::Excerpt {
        name: "片段 1–1 · from-peer.txt.txt".into(),
        text: "来源 from-peer.txt · 第 1–1 行\n\npeer snapshot".into(),
    });
    assert_eq!(reopened.drafts[&draft].text, "核对这个片段");
    assert!(matches!(&reopened.target, Target::Thread(current, _) if *current == task));

    let ctx = egui::Context::default();
    super::install_style(&ctx, super::load_fonts());
    ctx.enable_accesskit();
    let mut render = |ctx: &egui::Context| {
        egui::CentralPanel::default().show(ctx, |ui| {
            reopened.compose(ui, &runtime, draft.clone(), None);
        });
    };
    let frame = ctx.run(Default::default(), &mut render);
    let send = frame.platform_output.accesskit_update.and_then(|update| {
        update.nodes.into_iter().find_map(|(id, node)| (node.label() == Some("发送")).then_some(id))
    }).context("无法发送片段所在的草稿")?;
    let _ = ctx.run(
        egui::RawInput {
            events: vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click,
                target: send,
                data: None,
            })],
            ..Default::default()
        },
        &mut render,
    );
    wait_for(&mut reopened, &runtime, second.path(), |state| {
        matches!(&state.target, Target::Run(current, run) if *current == task && *run != id)
    });
    let Target::Run(_, followup) = reopened.target.clone() else { unreachable!() };
    let citation: Value = runtime.block_on(async {
        let response = receiver.connection.send(
            Method::GET,
            &format!("v1/runs/{}/source", followup.0),
            |request| request.query(&[("ref", "mocon-attachment:1/3")]),
        ).await?;
        read_reply(response, 32 * 1024).await
    })?;
    assert_eq!(citation["text"], "peer snapshot");

    reopened.operate(&runtime, format!("v1/runs/{}/cancel", followup.0), json!({}), None);
    wait_for(&mut reopened, &runtime, second.path(), |state| {
        matches!(&state.view, Some(View::Run(detail, _)) if detail.run.id == followup
            && detail.run.status == "stopped" && detail.retry_available)
    });
    finish_at_home.store(true, Ordering::Relaxed);
    let Some(View::Run(detail, workers)) = reopened.view.take() else { unreachable!() };
    let mut markdown = egui_commonmark::CommonMarkCache::default();
    let mut render = |ctx: &egui::Context| {
        egui::CentralPanel::default().show(ctx, |ui| {
            reopened.show_run(ui, &runtime, &detail, &workers.workers, None, &mut markdown);
        });
    };
    let frame = ctx.run(Default::default(), &mut render);
    let retry = frame.platform_output.accesskit_update.and_then(|update| {
        update.nodes.into_iter().find_map(|(id, node)| (node.label() == Some("重新运行")).then_some(id))
    }).context("原运行没有重新运行入口")?;
    let _ = ctx.run(egui::RawInput {
        events: vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target: retry,
            data: None,
        })],
        ..Default::default()
    }, &mut render);
    let (request, _) = reopened.change.as_ref().context("没有发送重新运行请求")?;
    let request = request.clone();
    wait_for(&mut reopened, &runtime, second.path(), |state| {
        matches!(&state.view, Some(View::Run(next, _)) if next.run.id != followup
            && next.run.status == "complete" && next.reply == "在家庭节点重试完成")
    });
    let Target::Run(retry_task, retry_id) = &reopened.target else { unreachable!() };
    assert_eq!(retry_task.0, task.0);
    assert!(matches!(runtime.block_on(request.send(receiver.clone()))?,
        Target::Run(saved_task, saved_run) if saved_task == task && saved_run == *retry_id));
    let original = runtime.block_on(View::load(
        &receiver, Target::Run(task.clone(), followup), TaskFilter::default(),
    ))?;
    assert!(matches!(original, View::Run(detail, _) if detail.run.status == "stopped"));
    let source: Value = runtime.block_on(async {
        let response = receiver.connection.send(
            Method::GET,
            &format!("v1/runs/{}/source", retry_id.0),
            |request| request.query(&[("ref", "mocon-attachment:1/3")]),
        ).await?;
        read_reply(response, 32 * 1024).await
    })?;
    assert_eq!(source["text"], "peer snapshot");

    reopened.stop_for_exit();
    wait_for(&mut reopened, &runtime, second.path(), |state| {
        state.worker.is_none()
    });
    stop.send(()).unwrap();
    runtime.block_on(service)??;
    home_model.abort();
    second_model.abort();
    Ok(())
}
