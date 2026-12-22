use super::{ApiError, Client, Host, Reply, action_key, devices, dispatch, fingerprint, ok};
use crate::{
    plugins::{McpServer, code_verification, context_pack, web_search, wiki},
    run::{
        RunStatus, consultation,
        portable::{self, Heartbeat},
    },
    store::{Assignment, CaptureKind, EdgeRun},
};
use anyhow::Context;
use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::BTreeMap,
    sync::Arc,
    time::{Duration, Instant},
};

pub(super) const LEASE_TIME: Duration = Duration::from_secs(30);
const READY_TIME: Duration = Duration::from_secs(15);
const RETIRED_TIME: Duration = Duration::from_secs(60);
const RETIRED_PER_DEVICE: usize = 16;

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Readiness {
    pub version: u8,
    pub instance: String,
    pub models: BTreeMap<String, bool>,
    pub workflows: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub phone_photo: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub phone_recording: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub model_consultation: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub required_consultation: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub verified_retrieval_consultation: bool,
}

pub(super) struct Worker {
    readiness: Readiness,
    last_seen: Instant,
}

pub(super) struct Lease {
    assignment: Assignment,
    expires: Instant,
    opening: Option<portable::Work>,
    wiki: Option<wiki::Wiki>,
    lookup_calls: usize,
    wiki_articles: Vec<wiki::Article>,
    retrieval_only: bool,
    web_pages: Option<Vec<serde_json::Value>>,
    web_renderer: Option<Arc<web_query::Renderer>>,
    web_search: Option<McpServer>,
    browser_session: Option<McpServer>,
    consultation_sent: bool,
    consultation_reply: Option<String>,
    pub(super) patch_reports: Option<BTreeMap<String, code_verification::Report>>,
}

pub(super) fn routes() -> Router<Client> {
    Router::new()
        .route("/v1/workers", get(workers))
        .route(
            "/v1/runs/{id}/handoff",
            post(handoff).layer(DefaultBodyLimit::max(1024)),
        )
        .route(
            "/v1/worker/poll",
            post(poll).layer(DefaultBodyLimit::max(24 * 1024)),
        )
        .route(
            "/v1/worker/lease",
            post(heartbeat).layer(DefaultBodyLimit::max(1024)),
        )
        .route(
            "/v1/worker/offline",
            post(offline).layer(DefaultBodyLimit::max(1024)),
        )
        .route(
            "/v1/worker/wiki",
            post(worker_wiki).layer(DefaultBodyLimit::max(4096)),
        )
        .route(
            "/v1/worker/web",
            post(worker_web).layer(DefaultBodyLimit::max(8 * 1024)),
        )
        .route(
            "/v1/worker/browser-session",
            post(worker_browser_session).layer(DefaultBodyLimit::max(24 * 1024)),
        )
        .route(
            "/v1/worker/history-artifact",
            post(worker_history_artifact).layer(DefaultBodyLimit::max(4096)),
        )
        .route(
            "/v1/worker/consultation",
            post(worker_consultation).layer(DefaultBodyLimit::max(64 * 1024)),
        )
        .route(
            "/v1/worker/commit/{id}",
            post(commit).layer(DefaultBodyLimit::max(16 * 1024 * 1024)),
        )
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Handoff {
    pub(super) target_device_id: String,
    pub(super) expected_rev: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) expected_execution: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Offline {
    instance: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CommitRequest {
    pub instance: String,
    pub progress: portable::Progress,
}

fn valid_id(value: &str) -> bool {
    value.len() == 32 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

impl Readiness {
    fn valid(&self) -> bool {
        self.version == portable::PROTOCOL
            && valid_id(&self.instance)
            && !self.models.is_empty()
            && self.models.len() <= 64
            && self.models.keys().all(|key| {
                !key.is_empty() && key.len() <= 128 && !key.chars().any(char::is_control)
            })
            && self.workflows.len() <= 130
            && self.workflows.iter().all(|(key, digest)| {
                !key.is_empty()
                    && key.len() <= 128
                    && digest.len() == 64
                    && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
            })
    }

    fn supports_home_wiki(&self, digest: &str) -> bool {
        self.workflows
            .get(portable::HOME_WIKI_CAPABILITY)
            .is_some_and(|advertised| advertised == digest)
    }
}

async fn workers(State(client): State<Client>) -> Reply {
    dispatch(client, |host| {
        let wiki_digest = portable::home_wiki_digest()?;
        let wiki_sources = crate::plugins::retrieval_workflows(&host.workflows)
            .filter(crate::plugins::Workflow::retrieves_home_wiki)
            .map(|workflow| Ok((workflow.id.clone(), portable::workflow_digest(&workflow)?)))
            .collect::<anyhow::Result<Vec<_>>>()?;
        let ready: Vec<_> = host.history.edge_devices()?.into_iter().filter_map(|device| {
            let worker = host.workers.get(&device.id).filter(|item| item.last_seen.elapsed() < READY_TIME)?;
            let mut workflows = worker.readiness.workflows.clone();
            if worker.readiness.supports_home_wiki(&wiki_digest) {
                workflows.extend(wiki_sources.iter().cloned());
            }
            workflows.remove(portable::HOME_WIKI_CAPABILITY);
            Some(json!({"device": device, "models": worker.readiness.models, "workflows": workflows}))
        }).collect();
        ok(json!({"workers": ready}))
    }).await
}

async fn handoff(
    State(client): State<Client>,
    Path(id): Path<String>,
    device: Option<Extension<devices::Session>>,
    headers: HeaderMap,
    Json(request): Json<Handoff>,
) -> Reply {
    if request.expected_rev <= 0
        || (request.target_device_id != "home" && !valid_id(&request.target_device_id))
        || request
            .expected_execution
            .as_deref()
            .is_some_and(|id| !devices::valid_secret(id))
    {
        return Err(ApiError::bad("需要有效的目标设备和检查点版本"));
    }
    let key = action_key(&headers)?;
    let digest = fingerprint(&("handoff", &id, &request))?;
    dispatch(client, move |host| {
        devices::require_current(device)?;
        host.handoff(&id, request, &key, &digest)
    })
    .await
}

async fn poll(
    State(client): State<Client>,
    Extension(device): Extension<devices::Session>,
    Json(readiness): Json<Readiness>,
) -> Reply {
    if !readiness.valid() {
        return Err(ApiError::bad("执行节点协议或能力无效"));
    }
    dispatch(client, move |host| {
        device.require_current()?;
        host.poll_worker(&device.id, readiness)
    })
    .await
}

async fn heartbeat(
    State(client): State<Client>,
    Extension(device): Extension<devices::Session>,
    Json(input): Json<Heartbeat>,
) -> Reply {
    dispatch(client, move |host| {
        device.require_current()?;
        let lease = Lease::current(&mut host.remote, &device.id, &input)?;
        if input.release {
            host.release_remote()?;
        } else {
            lease.expires = Instant::now() + LEASE_TIME;
            if let Some(worker) = host.workers.get_mut(&device.id) {
                worker.last_seen = Instant::now();
            }
        }
        ok(json!({"epoch": input.epoch}))
    })
    .await
}

async fn offline(
    State(client): State<Client>,
    Extension(device): Extension<devices::Session>,
    Json(input): Json<Offline>,
) -> Reply {
    if !valid_id(&input.instance) {
        return Err(ApiError::bad("执行节点实例无效"));
    }
    dispatch(client, move |host| {
        device.require_current()?;
        let history = host.retired_workers.entry(device.id.clone()).or_default();
        // ponytail: the finite history covers recently canceled requests.
        // Add a registration sequence if the reconnect window grows.
        if !history
            .iter()
            .any(|(instance, _)| *instance == input.instance)
        {
            if history.len() == RETIRED_PER_DEVICE {
                history.pop_front();
            }
            history.push_back((input.instance.clone(), Instant::now()));
        }
        if host
            .workers
            .get(&device.id)
            .is_some_and(|worker| worker.readiness.instance == input.instance)
        {
            host.workers.remove(&device.id);
        }
        if host.remote.as_ref().is_some_and(|lease| {
            lease.assignment.device_id == device.id && lease.assignment.instance == input.instance
        }) {
            host.release_remote()?;
        }
        ok(json!({"offline": true}))
    })
    .await
}

async fn worker_wiki(
    State(client): State<Client>,
    Extension(device): Extension<devices::Session>,
    Json(input): Json<portable::WikiRequest>,
) -> Reply {
    let portable::WikiRequest {
        lease: proof,
        query,
    } = input;
    if proof.release {
        return Err(ApiError::bad("检索请求不能释放执行租约"));
    }
    let first_proof = proof.clone();
    let caller = device.clone();
    let (wiki, _permit) = dispatch(client.clone(), move |host| {
        caller.require_current()?;
        let lease = Lease::current(&mut host.remote, &caller.id, &first_proof)?;
        let wiki = lease
            .wiki
            .clone()
            .ok_or_else(|| ApiError::new(StatusCode::FORBIDDEN, "当前运行未授权检索家庭 Wiki"))?;
        let run = host
            .history
            .edge_run(&first_proof.run_id)?
            .ok_or_else(ApiError::missing)?;
        let checkpoint = run.record.turn.checkpoint.as_ref().ok_or_else(lease_lost)?;
        let permit = Arc::clone(&host.library_query)
            .try_acquire_owned()
            .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "边缘端正在检索资料"))?;
        lease.reserve_tool(checkpoint)?;
        Ok((wiki, permit))
    })
    .await?;
    let articles = wiki.lookup(&query).await.map_err(|error| {
        eprintln!("执行节点离线 Wiki 检索失败：{error:#}");
        ApiError::new(StatusCode::BAD_GATEWAY, "家庭 Wiki 检索失败")
    })?;
    let response = json!({ "articles": &articles });
    if serde_json::to_vec(&response)
        .context("无法编码 Wiki 检索结果")?
        .len()
        > portable::MAX_WIKI_REPLY
    {
        return Err(ApiError::new(
            StatusCode::PAYLOAD_TOO_LARGE,
            "Wiki 原文超过本轮工具文本预算",
        ));
    }
    dispatch(client, move |host| {
        device.require_current()?;
        let lease = Lease::current(&mut host.remote, &device.id, &proof)?;
        // ponytail: the tool budget caps this list at three articles per search.
        // Index by digest if the runtime raises the per-run budget.
        lease.wiki_articles.extend(articles);
        ok(response)
    })
    .await
}

async fn worker_web(
    State(client): State<Client>,
    Extension(device): Extension<devices::Session>,
    Json(request): Json<portable::WebRequest>,
) -> Reply {
    let portable::WebRequest {
        lease: proof,
        arguments,
    } = request;
    if proof.release {
        return Err(ApiError::bad("检索请求不能释放执行租约"));
    }
    if arguments["render"] == true {
        return Err(ApiError::bad("仅检索由家庭节点按配置自动补读动态网页"));
    }
    let caller = device.clone();
    let first_proof = proof.clone();
    let (_permit, search, renderer) = dispatch(client.clone(), move |host| {
        caller.require_current()?;
        let lease = Lease::current(&mut host.remote, &caller.id, &first_proof)?;
        if lease.web_pages.is_none() {
            return Err(ApiError::new(
                StatusCode::FORBIDDEN,
                "当前运行未授权家庭节点查询公开网页",
            ));
        }
        let run = host
            .history
            .edge_run(&first_proof.run_id)?
            .ok_or_else(ApiError::missing)?;
        let checkpoint = run.record.turn.checkpoint.as_ref().ok_or_else(lease_lost)?;
        let permit = Arc::clone(&host.library_query)
            .try_acquire_owned()
            .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "边缘端正在检索资料"))?;
        lease.reserve_tool(checkpoint)?;
        Ok((permit, lease.web_search.clone(), lease.web_renderer.clone()))
    })
    .await?;
    let (page, _) = web_search::lookup(
        search.as_ref(),
        arguments,
        renderer.as_deref(),
        false,
        false,
    )
    .await
    .map_err(ApiError::input)?;
    dispatch(client, move |host| {
        device.require_current()?;
        let lease = Lease::current(&mut host.remote, &device.id, &proof)?;
        if page["kind"] == "page" {
            lease
                .web_pages
                .as_mut()
                .context("网页检索授权已失效")?
                .push(page.clone());
        }
        ok(page)
    })
    .await
}

async fn worker_browser_session(
    State(client): State<Client>,
    Extension(device): Extension<devices::Session>,
    Json(request): Json<portable::BrowserSessionRequest>,
) -> Reply {
    let portable::BrowserSessionRequest {
        lease: proof,
        arguments,
    } = request;
    if proof.release {
        return Err(ApiError::bad("浏览器会话请求不能释放执行租约"));
    }
    if !arguments.is_object() {
        return Err(ApiError::bad("浏览器会话参数必须是对象"));
    }
    let timeout_ms = arguments
        .get("timeout_ms")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(18_000)
        .clamp(1_000, 300_000);
    let timeout = Duration::from_millis(timeout_ms.saturating_add(2_000));
    let caller = device.clone();
    let first_proof = proof.clone();
    let server = dispatch(client, move |host| {
        caller.require_current()?;
        let lease = Lease::current(&mut host.remote, &caller.id, &first_proof)?;
        let run = host
            .history
            .edge_run(&first_proof.run_id)?
            .ok_or_else(ApiError::missing)?;
        let checkpoint = run.record.turn.checkpoint.as_ref().ok_or_else(lease_lost)?;
        lease.reserve_tool(checkpoint)?;
        lease
            .browser_session
            .clone()
            .ok_or_else(|| ApiError::new(StatusCode::FORBIDDEN, "当前运行未授权家庭节点浏览器会话"))
    })
    .await?;
    let mut session = server.connect(timeout).await.map_err(ApiError::input)?;
    let result = session
        .call_prepared("browser_session", &arguments, timeout, false)
        .await
        .map_err(ApiError::input)?;
    if !result.is_object()
        || serde_json::to_vec(&result)
            .map_err(|error| ApiError::input(error.into()))?
            .len()
            > portable::MAX_REMOTE_REPLY
    {
        return Err(ApiError::new(
            StatusCode::BAD_GATEWAY,
            "家庭节点浏览器会话响应过大或格式无效",
        ));
    }
    ok(result)
}

async fn worker_history_artifact(
    State(client): State<Client>,
    Extension(device): Extension<devices::Session>,
    Json(input): Json<portable::HistoryArtifactRequest>,
) -> Reply {
    if input.lease.release {
        return Err(ApiError::bad("历史产物读取不能释放执行租约"));
    }
    dispatch(client, move |host| {
        device.require_current()?;
        let lease = Lease::current(&mut host.remote, &device.id, &input.lease)?;
        let run = host
            .history
            .edge_run(&input.lease.run_id)?
            .ok_or_else(ApiError::missing)?;
        let checkpoint = run.record.turn.checkpoint.as_ref().ok_or_else(lease_lost)?;
        lease.reserve_tool(checkpoint)?;
        ok(json!(
            input
                .read
                .page(checkpoint, &host.history)
                .map_err(ApiError::input)?
        ))
    })
    .await
}

async fn worker_consultation(
    State(client): State<Client>,
    Extension(device): Extension<devices::Session>,
    Json(request): Json<portable::ConsultationRequest>,
) -> Reply {
    let portable::ConsultationRequest {
        lease: proof,
        input,
    } = request;
    if proof.release {
        return Err(ApiError::bad("协作请求不能释放执行租约"));
    }
    input.validate().map_err(ApiError::input)?;
    let caller = device.clone();
    let saved_proof = proof.clone();
    let (gateway, grant, input, verified) = dispatch(client.clone(), move |host| {
        caller.require_current()?;
        let stored = host
            .history
            .edge_run(&saved_proof.run_id)?
            .ok_or_else(ApiError::missing)?;
        let checkpoint = stored
            .record
            .turn
            .checkpoint
            .as_ref()
            .ok_or_else(ApiError::missing)?;
        let grant = checkpoint
            .reserved_consultation()
            .cloned()
            .ok_or_else(|| ApiError::new(StatusCode::FORBIDDEN, "本次运行没有已保存的协作请求"))?;
        let gateway = host.gateway()?.clone();
        let lease = Lease::current(&mut host.remote, &caller.id, &saved_proof)?;
        if lease.consultation_sent || !grant.permits(&input)? {
            return Err(ApiError::conflict("协作请求已发出或与检查点不一致"));
        }
        if lease.retrieval_only
            && checkpoint
                .verified_consultation(&stored.record.turn.prompt)
                .map_err(ApiError::input)?
                != input
        {
            return Err(ApiError::bad("协作请求只能提交当前问题和已核对的检索原文"));
        }
        lease.consultation_sent = true;
        Ok((gateway, grant, input, lease.retrieval_only))
    })
    .await?;
    let advice = grant
        .ask(&gateway, &input, verified)
        .await
        .map_err(|error| {
            eprintln!("协作模型调用失败：{error:#}");
            ApiError::new(StatusCode::BAD_GATEWAY, "协作模型调用失败")
        })?;
    dispatch(client, move |host| {
        device.require_current()?;
        let lease = Lease::current(&mut host.remote, &device.id, &proof)?;
        lease.consultation_reply = Some(advice.clone());
        ok(json!({"advice": advice}))
    })
    .await
}

async fn commit(
    State(client): State<Client>,
    Path(run_id): Path<String>,
    Extension(device): Extension<devices::Session>,
    Json(input): Json<CommitRequest>,
) -> Reply {
    let digest = fingerprint(&input.progress)?;
    if input.progress.sequence <= 0 {
        return Err(ApiError::bad("检查点序号必须为正数"));
    }
    dispatch(client, move |host| {
        device.require_current()?;
        let assignment = Assignment {
            run_id,
            device_id: device.id,
            instance: input.instance,
            epoch: input.progress.epoch,
        };
        host.commit_worker(assignment, input.progress, &digest)
    })
    .await
}

fn lease_lost() -> ApiError {
    ApiError::conflict("执行租约已交接、撤销或到期")
}

impl Lease {
    pub(super) fn current<'a>(
        remote: &'a mut Option<Self>,
        device: &str,
        input: &Heartbeat,
    ) -> super::ApiResult<&'a mut Self> {
        remote
            .as_mut()
            .filter(|item| {
                item.matches(device, &input.run_id, &input.instance, input.epoch)
                    && item.expires > Instant::now()
            })
            .ok_or_else(lease_lost)
    }

    pub(super) fn reserve_tool(
        &mut self,
        checkpoint: &crate::run::Checkpoint,
    ) -> super::ApiResult<()> {
        self.lookup_calls =
            portable::reserve_home_tool(checkpoint, self.lookup_calls).map_err(ApiError::input)?;
        Ok(())
    }

    fn matches(&self, device: &str, run: &str, instance: &str, epoch: i64) -> bool {
        self.assignment.device_id == device
            && self.assignment.run_id == run
            && self.assignment.instance == instance
            && self.assignment.epoch == epoch
    }
}

impl Host {
    #[cfg(feature = "desktop")]
    pub(super) fn desktop_view(&self, task: Option<i64>) -> super::ApiResult<super::DesktopView> {
        let devices = self.history.edge_devices()?;
        let (active, executor) = if let Some(job) = &self.job {
            (
                Some((job.task, job.record.id)),
                Some(("home".into(), "家庭节点".into())),
            )
        } else if let Some(lease) = &self.remote {
            let run = self.run(&lease.assignment.run_id)?;
            let name = devices
                .iter()
                .find(|device| device.id == lease.assignment.device_id)
                .map_or_else(|| "已配对设备".into(), |device| device.name.clone());
            (
                Some((run.task, run.record.id)),
                Some((lease.assignment.device_id.clone(), name)),
            )
        } else {
            (None, None)
        };
        let workers = devices
            .iter()
            .filter(|device| {
                self.workers
                    .get(&device.id)
                    .is_some_and(|worker| worker.last_seen.elapsed() < READY_TIME)
            })
            .map(|device| (device.id.clone(), device.name.clone()))
            .collect();
        let can_start = self.available().is_ok();
        let blocked = self.queue_block();
        Ok(super::DesktopView {
            active,
            executor,
            relay_connected: self
                .relay_connections
                .load(std::sync::atomic::Ordering::Relaxed)
                != 0,
            workers,
            devices: devices
                .into_iter()
                .map(|device| (device.id, device.name))
                .collect(),
            file_shares: self.desktop_file_shares(),
            captures: task
                .map(|task| self.history.task_photos(task))
                .transpose()?
                .unwrap_or_default(),
            recording: self.transcriber.is_some(),
            can_start,
            can_queue: !can_start && self.submission_will_queue(true).unwrap_or(false),
            queue_wait: task
                .map(|task| self.history.task_queue_positions(task))
                .transpose()?
                .unwrap_or_default()
                .into_iter()
                .map(|(turn, position)| (turn, super::QueueWait { position, blocked }))
                .collect(),
        })
    }

    fn release_remote(&mut self) -> anyhow::Result<()> {
        self.history.reset_edge_execution()?;
        self.remote = None;
        self.updates.send_replace(());
        Ok(())
    }

    pub(super) fn worker_busy(&self) -> bool {
        self.remote.is_some()
    }

    pub(super) fn forget_worker_run(&mut self, id: &str) {
        if self
            .remote
            .as_ref()
            .is_some_and(|lease| lease.assignment.run_id == id)
        {
            self.remote = None;
        }
    }

    pub(super) fn running_remotely(&self, id: &str) -> bool {
        // Keep the public projection on the same revision until the expiry is saved.
        self.remote
            .as_ref()
            .is_some_and(|lease| lease.assignment.run_id == id)
    }

    pub(super) fn expire_worker(&mut self) {
        if self
            .remote
            .as_ref()
            .is_some_and(|lease| lease.expires <= Instant::now())
            && let Err(error) = self.release_remote()
        {
            eprintln!("无法保存执行租约到期状态：{error:#}");
        }
        self.workers
            .retain(|_, worker| worker.last_seen.elapsed() < READY_TIME);
        self.retired_workers.retain(|_, history| {
            history.retain(|(_, when)| when.elapsed() < RETIRED_TIME);
            !history.is_empty()
        });
    }

    pub(super) fn drop_worker(&mut self, id: &str) {
        self.workers.remove(id);
        self.retired_workers.remove(id);
        if self
            .remote
            .as_ref()
            .is_some_and(|lease| lease.assignment.device_id == id)
        {
            self.remote = None;
            self.updates.send_replace(());
        }
    }

    pub(super) fn worker_view(&self, id: &str) -> Option<serde_json::Value> {
        let lease = self.remote.as_ref().filter(|_| self.running_remotely(id))?;
        Some(json!({"device_id": lease.assignment.device_id, "epoch": lease.assignment.epoch}))
    }

    pub(super) fn active_execution_id(&self, run: &EdgeRun) -> Option<&str> {
        let local = self
            .job
            .as_ref()
            .is_some_and(|job| job.record.id == run.record.id);
        if matches!(run.record.turn.status, RunStatus::Running)
            && (local || self.running_remotely(&run.id))
        {
            return self.running_execution_id.as_deref();
        }
        None
    }

    pub(super) fn handoff(
        &mut self,
        id: &str,
        request: Handoff,
        key: &str,
        digest: &[u8],
    ) -> Reply {
        if let Some(saved) = self.replay(key, digest)? {
            return ok(saved);
        }
        self.require_no_capture(id)?;
        self.expire_worker();
        let mut stored = self.run(id)?;
        // ponytail: the one active execution keeps its ID through checkpoint updates.
        let expected_state_matches = match request.expected_execution.as_deref() {
            Some(id) => {
                stored.revision >= request.expected_rev
                    && self.active_execution_id(&stored) == Some(id)
            }
            None => stored.revision == request.expected_rev,
        };
        if !expected_state_matches {
            return Err(ApiError::conflict("运行已有新检查点，请刷新后再接管"));
        }
        if matches!(
            stored.record.turn.status,
            RunStatus::Complete | RunStatus::WaitingInput
        ) {
            return Err(ApiError::conflict("只可交接可继续执行的任务"));
        }
        if self.pending_save.is_some()
            || self
                .job
                .as_ref()
                .is_some_and(|job| job.record.id != stored.record.id)
            || (self.worker_busy() && !self.running_remotely(id))
        {
            return Err(ApiError::conflict("执行槽正在处理其他任务或等待持久化"));
        }
        let run = self.saved_run(&stored)?;
        let checkpoint = stored
            .record
            .turn
            .prepare_resume(&run)
            .map_err(ApiError::input)?;
        let target = if request.target_device_id == "home" {
            None
        } else {
            let worker = self
                .workers
                .get(&request.target_device_id)
                .filter(|item| item.last_seen.elapsed() < READY_TIME)
                .ok_or_else(|| ApiError::conflict("目标设备尚未连接或已经离线"))?;
            let capture = checkpoint.authorized_capture();
            if (capture == Some(CaptureKind::Photo) || checkpoint.has_phone_photo())
                && !worker.readiness.phone_photo
            {
                return Err(ApiError::conflict("目标执行节点需要升级以支持拍照工具"));
            }
            if capture == Some(CaptureKind::Recording) && !worker.readiness.phone_recording {
                return Err(ApiError::conflict("目标执行节点需要升级以支持录音工具"));
            }
            if checkpoint.consultation.is_some() && !worker.readiness.model_consultation {
                return Err(ApiError::conflict("目标执行节点需要升级以支持协作模型"));
            }
            if checkpoint.consultation.is_some()
                && run
                    .workflow
                    .as_ref()
                    .is_some_and(crate::plugins::Workflow::retrieval_only)
                && !worker.readiness.verified_retrieval_consultation
            {
                return Err(ApiError::conflict("目标执行节点需要升级以支持检索后协作"));
            }
            if checkpoint
                .consultation
                .as_ref()
                .is_some_and(consultation::Grant::required)
                && !worker.readiness.required_consultation
            {
                return Err(ApiError::conflict("目标执行节点需要升级以支持必用协作模型"));
            }
            let vision = worker
                .readiness
                .models
                .get(&run.model)
                .ok_or_else(|| ApiError::conflict("目标设备缺少可用的本地模型别名"))?;
            if !vision && run.attachments.iter().any(|file| file.image().is_some()) {
                return Err(ApiError::conflict("目标设备模型缺少图像能力"));
            }
            if let Some(workflow) = &run.workflow {
                let hash = portable::workflow_digest(workflow).map_err(ApiError::input)?;
                let supports_home_wiki = workflow.retrieves_home_wiki()
                    && worker.readiness.supports_home_wiki(
                        &portable::home_wiki_digest().map_err(ApiError::input)?,
                    );
                if !supports_home_wiki
                    && worker.readiness.workflows.get(&workflow.id) != Some(&hash)
                {
                    return Err(ApiError::conflict("目标设备缺少相同版本的工作流"));
                }
            }
            let mut work = portable::Work::build(stored.id.clone(), 0, &stored.record.turn, &run)
                .map_err(ApiError::input)?;
            if let Some(project) = stored
                .record
                .turn
                .project_context()
                .filter(|pack| pack.is_git())
                && let Some(workflow) = &run.workflow
            {
                work.verify_code_patch = context_pack::configured_verification(
                    &self.root.join("plugins"),
                    project,
                    &workflow.id,
                )
                .map_err(ApiError::input)?
                .is_some();
            }
            Some((worker.readiness.instance.clone(), work))
        };
        let epoch = self
            .history
            .handoff_edge(
                &stored,
                target
                    .as_ref()
                    .map(|(instance, _)| (request.target_device_id.as_str(), instance.as_str())),
                key,
                digest,
            )?
            .ok_or_else(|| ApiError::conflict("运行已有新检查点，请刷新后再接管"))?;
        if let Some(job) = self.job.take() {
            job.abort();
        }
        match target {
            Some((instance, mut work)) => {
                self.running_execution_id = devices::secret().ok();
                work.epoch = epoch;
                let patch_reports = work.verify_code_patch.then(BTreeMap::new);
                let workflow = run.workflow.as_ref();
                self.remote = Some(Lease {
                    assignment: Assignment {
                        run_id: stored.id,
                        device_id: request.target_device_id,
                        instance,
                        epoch,
                    },
                    expires: Instant::now() + LEASE_TIME,
                    opening: Some(work),
                    wiki: workflow.and_then(|workflow| workflow.wiki.clone()),
                    lookup_calls: 0,
                    wiki_articles: Vec::new(),
                    retrieval_only: workflow.is_some_and(crate::plugins::Workflow::retrieval_only),
                    web_pages: workflow
                        .is_some_and(crate::plugins::Workflow::retrieves_public_web)
                        .then(Vec::new),
                    web_renderer: workflow
                        .filter(|workflow| workflow.retrieves_public_web())
                        .and_then(|workflow| workflow.web_renderer.clone()),
                    web_search: workflow.and_then(|workflow| workflow.web_search.clone()),
                    browser_session: workflow
                        .and_then(|workflow| workflow.mcp_server.clone())
                        .filter(|server| {
                            server.tools().iter().any(|tool| tool == "browser_session")
                        }),
                    consultation_sent: checkpoint
                        .consultation
                        .as_ref()
                        .is_some_and(consultation::Grant::used),
                    consultation_reply: None,
                    // ponytail: keep reports in the lease. A new lease can rerun read-only tests.
                    patch_reports,
                });
            }
            None => {
                self.remote = None;
                self.start(stored.task, stored.record, run, checkpoint);
            }
        }
        self.updates.send_replace(());
        Ok((
            StatusCode::ACCEPTED,
            Json(self.snapshot(&self.run(id)?, true)),
        ))
    }

    fn poll_worker(&mut self, id: &str, readiness: Readiness) -> Reply {
        self.expire_worker();
        if self.retired_workers.get(id).is_some_and(|history| {
            history
                .iter()
                .any(|(instance, _)| *instance == readiness.instance)
        }) {
            return Err(ApiError::conflict("此执行节点实例已退出"));
        }
        let lease = self
            .remote
            .as_ref()
            .filter(|lease| lease.assignment.device_id == id);
        if lease.is_some_and(|lease| lease.assignment.instance != readiness.instance) {
            return Err(ApiError::conflict("此设备的另一个进程仍在执行任务"));
        }
        self.workers.insert(
            id.into(),
            Worker {
                readiness,
                last_seen: Instant::now(),
            },
        );
        ok(json!({"work": lease.and_then(|lease| lease.opening.as_ref())}))
    }

    fn commit_worker(
        &mut self,
        assignment: Assignment,
        progress: portable::Progress,
        digest: &[u8],
    ) -> Reply {
        let receipt = self
            .history
            .edge_receipt(&assignment)?
            .ok_or_else(lease_lost)?;
        let lease = self.remote.as_ref().filter(|lease| {
            lease.matches(
                &assignment.device_id,
                &assignment.run_id,
                &assignment.instance,
                assignment.epoch,
            ) && lease.expires > Instant::now()
        });
        if (lease.is_some() || receipt.finished)
            && progress.sequence == receipt.sequence
            && receipt.digest.as_deref() == Some(digest)
        {
            return ok(json!({"reply_len": receipt.reply_len}));
        }
        let lease = lease.ok_or_else(lease_lost)?;
        if receipt.finished || progress.sequence != receipt.sequence + 1 {
            return Err(lease_lost());
        }
        let mut run = self.run(&assignment.run_id)?;
        let sequence = progress.sequence;
        progress
            .apply(
                &mut run.record.turn,
                &lease.wiki_articles,
                lease.consultation_reply.as_deref(),
                lease.retrieval_only,
                lease.web_pages.as_deref(),
                lease.patch_reports.as_ref(),
            )
            .map_err(ApiError::input)?;
        let Some(notified) = self.history.save_edge_checkpoint(
            &assignment,
            sequence,
            digest,
            &run.record,
            self.notifications,
            lease.expires,
        )?
        else {
            return Err(lease_lost());
        };
        if matches!(run.record.turn.status, RunStatus::Running) {
            self.remote.as_mut().context("执行租约丢失")?.opening = None;
        } else {
            self.remote = None;
            if self.next_schedule_check.is_some() {
                self.next_schedule_check = Some(Instant::now());
            }
        }
        if notified {
            self.notification_updates.send_replace(());
        }
        self.updates.send_replace(());
        ok(json!({"reply_len": run.record.turn.committed_reply_len()}))
    }
}

#[cfg(test)]
#[test]
fn expired_lease_publishes_interruption_with_a_new_sync_revision() -> anyhow::Result<()> {
    let root = tempfile::tempdir()?;
    let mut host = Host::open(root.path().to_owned())?;
    let invitation = [1; 32];
    host.history.edge_invite(&invitation)?.unwrap();
    let device = host
        .history
        .edge_pair(&invitation, "worker", &[2; 32])?
        .unwrap();
    let turn = serde_json::from_value(json!({
        "prompt": "test", "model": "local", "reply": "", "status": "Running",
        "attachments": [], "activities": [], "artifacts": []
    }))?;
    let run = host
        .history
        .begin_edge(None, turn, &[], "start", &[3; 32])?;
    let instance = "b".repeat(32);
    let epoch = host
        .history
        .handoff_edge(&run, Some((&device.id, &instance)), "handoff", &[4; 32])?
        .unwrap();
    host.remote = Some(Lease {
        assignment: Assignment {
            run_id: run.id.clone(),
            device_id: device.id,
            instance,
            epoch,
        },
        expires: Instant::now() - Duration::from_millis(1),
        opening: None,
        wiki: None,
        lookup_calls: 0,
        wiki_articles: Vec::new(),
        retrieval_only: false,
        web_pages: None,
        web_renderer: None,
        web_search: None,
        browser_session: None,
        consultation_sent: false,
        consultation_reply: None,
        patch_reports: None,
    });
    let assigned = host
        .history
        .edge_run(&run.id)?
        .context("缺少已分配的运行")?;
    assert_eq!(host.snapshot(&assigned, true)["status"], "running");
    host.expire_worker();
    let expired = host.history.edge_run(&run.id)?.context("缺少到期的运行")?;
    assert_eq!(host.snapshot(&expired, true)["status"], "interrupted");
    assert!(expired.revision > assigned.revision);
    let sync = serde_json::to_value(host.history.edge_changes(assigned.revision, None, 50)?)?;
    assert_eq!(sync["changes"][0]["run_id"], run.id);
    assert_eq!(sync["changes"][0]["seq"], expired.revision);
    Ok(())
}
