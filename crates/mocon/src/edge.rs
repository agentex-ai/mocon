use crate::{
    plugins::{
        self, Filens, Workflow, calendar_event, intent::Router as IntentRouter, lut,
        native_file::Kind as NativeFile, ocr::Ocr, office, pdf_forms, scheduler,
    },
    run::{self, Attachment, Job, Progress, Run, RunStatus},
    store::{
        CaptureKind, EdgeAuditAction, EdgeAuditQuery, EdgeRun, EdgeTask, History,
        MAX_LIBRARY_BYTES, MAX_LIBRARY_FILES, Record,
    },
};
use anyhow::{Context, Result, ensure};
use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, Path, Query, Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header, uri::Authority},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use model_gateway::{
    Config as ModelConfig, Gateway, Generation, ProbeRequest, UsageQuery, UsageRangeError,
    VerifyModel, bearer_from_env,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs,
    net::{IpAddr, SocketAddr},
    ops::ControlFlow,
    path::PathBuf,
    sync::{Arc, atomic::AtomicUsize},
    time::{Duration, Instant},
};
use tokio::{
    net::TcpListener,
    runtime::{Builder, Handle},
    sync::{Notify, OwnedSemaphorePermit, Semaphore, mpsc, oneshot, watch},
};

#[path = "edge/code_tests.rs"]
mod code_tests;
#[cfg(feature = "desktop")]
#[path = "edge/desktop.rs"]
mod desktop;
#[path = "edge/devices.rs"]
mod devices;
#[cfg(all(test, feature = "desktop"))]
pub(crate) use desktop::test_peer_home;
#[cfg(feature = "desktop")]
pub(crate) use desktop::{
    DesktopAction, DesktopHome, DesktopPeer, DesktopView, DeviceInvite, RemoteAccess, desktop_home,
};
#[path = "edge/document_eval.rs"]
pub(crate) mod document_eval;
#[path = "edge/events.rs"]
mod events;
#[path = "edge/execution.rs"]
mod execution;
#[path = "edge/lan.rs"]
mod lan;

#[path = "edge/lan_discovery.rs"]
mod lan_discovery;
#[path = "edge/library.rs"]
mod library;
pub(crate) use lan::invite_phone;
#[path = "edge/inbox.rs"]
mod inbox;
#[cfg(feature = "desktop")]
pub(crate) use inbox::Report as WorkflowInboxReport;
#[path = "edge/knowledge.rs"]
mod knowledge;
#[path = "edge/loopback.rs"]
mod loopback;
#[cfg(feature = "foreground-worker")]
mod mobile_home;
#[path = "edge/replies.rs"]
mod replies;
#[cfg(feature = "foreground-worker")]
pub(crate) use mobile_home::LocalHome;
#[path = "edge/memory.rs"]
mod memory;
#[path = "edge/notifications.rs"]
mod notifications;
#[path = "edge/pairing.rs"]
mod pairing;
#[path = "edge/photos.rs"]
mod photos;
#[path = "edge/prepared.rs"]
pub(crate) mod prepared;
mod queue;
pub(crate) use pairing::launch as launch_pairing;
pub(crate) use queue::QueueWait;
#[path = "edge/resources.rs"]
mod resources;
#[cfg(feature = "desktop")]
pub(crate) use resources::MAX_SHARES as MAX_FILE_SHARES;
pub(crate) use resources::launch as launch_share;
#[path = "edge/relay.rs"]
mod relay;
pub(crate) use relay::{join as join_relay, launch as launch_relay};
#[cfg(feature = "webrtc")]
#[path = "edge/rtc.rs"]
mod rtc;
#[path = "edge/schedules.rs"]
mod schedules;
#[path = "edge/source.rs"]
mod source;
#[cfg(test)]
#[path = "edge/tests.rs"]
mod tests;

#[path = "edge/uploads.rs"]
mod uploads;
#[path = "edge/webhooks.rs"]
mod webhooks;
#[path = "edge/worker.rs"]
mod worker;
#[cfg(feature = "foreground-worker")]
pub(crate) use pairing::{Pairing, exchange as pair_workspace};
pub(crate) use worker::HomeConnection;
pub(crate) use worker::launch as launch_worker;
#[cfg(feature = "foreground-worker")]
pub(crate) use worker::{WorkerExit, foreground as foreground_worker, foreground_embedded};
#[cfg(all(feature = "foreground-worker", any(target_os = "android", test)))]
mod system_model;
#[cfg(all(feature = "foreground-worker", target_os = "android"))]
pub(crate) use worker::foreground_system;

const PAGE: i64 = 20;
const PLUGIN_RELOAD: &str = "/v1/plugins/reload";
const COMPANION_ALERTS_FILE: &str = "companion-alerts.json";
// UTF-8 files can use base64 to preserve the same per-file byte budget as the desktop.
const MAX_BODY: usize = (run::MAX_LOCAL_TEXT.div_ceil(3) * 4) * run::MAX_ATTACHMENTS + 128 * 1024;
type Command = Box<dyn FnOnce(&mut Host) + Send>;
type Client = mpsc::Sender<Command>;
type ApiResult<T> = std::result::Result<T, ApiError>;
type Reply = ApiResult<(StatusCode, Json<Value>)>;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct CompanionAlertState {
    version: u8,
    ids: BTreeSet<String>,
}

fn load_companion_alerts(root: &std::path::Path) -> Result<BTreeSet<String>> {
    let source = match fs::read_to_string(root.join(COMPANION_ALERTS_FILE)) {
        Ok(source) => source,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeSet::new()),
        Err(error) => return Err(error.into()),
    };
    let state: CompanionAlertState = serde_json::from_str(&source)?;
    ensure!(
        state.version == 1 && state.ids.len() <= 1024,
        "Companion 告警状态无效"
    );
    ensure!(
        state
            .ids
            .iter()
            .all(|id| (1..=256).contains(&id.len()) && !id.chars().any(char::is_control)),
        "Companion 告警状态包含无效标识"
    );
    Ok(state.ids)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    version: u8,
    listen: SocketAddr,
    bearer_token_env: String,
    paired_retrieval_consultation: Option<String>,
    #[cfg(feature = "webrtc")]
    turn: Option<rtc::TurnConfig>,
}

impl Settings {
    fn load(root: &std::path::Path, use_defaults: bool) -> Result<Self> {
        let settings = match fs::read_to_string(root.join("edge.toml")) {
            Ok(source) => toml::from_str(&source)?,
            Err(error) if use_defaults && error.kind() == std::io::ErrorKind::NotFound => Self {
                version: 1,
                listen: SocketAddr::from(([127, 0, 0, 1], 8790)),
                bearer_token_env: "MOCON_EDGE_TOKEN".into(),
                paired_retrieval_consultation: None,
                #[cfg(feature = "webrtc")]
                turn: None,
            },
            Err(error) => return Err(error).context("无法读取 edge.toml"),
        };
        ensure!(settings.version == 1, "不支持的边缘服务配置版本");
        ensure!(
            settings.listen.ip().is_loopback(),
            "边缘管理接口须监听回环地址"
        );
        ensure!(
            settings
                .paired_retrieval_consultation
                .as_deref()
                .is_none_or(|alias| {
                    !alias.is_empty()
                        && alias.len() <= 128
                        && alias.trim() == alias
                        && !alias.chars().any(char::is_control)
                }),
            "配对设备的协作模型须为有效的模型别名"
        );
        Ok(settings)
    }

    fn owner(&self, root: &std::path::Path, create: bool) -> Result<HeaderValue> {
        let token_file = root.join("edge-admin.token");
        let auth = if std::env::var_os(&self.bearer_token_env).is_some() {
            bearer_from_env(&self.bearer_token_env)?
        } else {
            let token = match fs::read_to_string(&token_file) {
                Ok(token) => token,
                Err(error) if create && error.kind() == std::io::ErrorKind::NotFound => {
                    let token =
                        devices::secret().map_err(|error| anyhow::anyhow!(error.message))?;
                    let mut private = tempfile::NamedTempFile::new_in(root)?;
                    use std::io::Write;
                    private.write_all(token.as_bytes())?;
                    private.as_file().sync_all()?;
                    private
                        .persist_noclobber(&token_file)
                        .context("无法保存家庭节点管理密钥")?;
                    token
                }
                Err(error) => return Err(error).context("无法读取家庭节点管理密钥"),
            };
            HeaderValue::from_str(&format!("Bearer {}", token.trim()))?
        };
        ensure!(
            auth.as_bytes().len() >= 39,
            "边缘服务密钥至少需要 32 个字符"
        );
        Ok(auth)
    }
}

pub fn launch(root: PathBuf, allow_lan: bool) -> Result<()> {
    let settings = Settings::load(&root, allow_lan)?;
    let listener = std::net::TcpListener::bind(settings.listen)?;
    start(
        root,
        settings,
        listener,
        allow_lan,
        false,
        DeviceAccess::Configured,
        None,
    )
}

pub(crate) fn reload(root: &std::path::Path) -> Result<()> {
    let settings = Settings::load(root, true)?;
    let mut auth = settings.owner(root, false)?;
    auth.set_sensitive(true);
    Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let response = reqwest::Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(30))
                .build()?
                .post(format!("http://{}{PLUGIN_RELOAD}", settings.listen))
                .header(header::AUTHORIZATION, auth)
                .send()
                .await
                .context("无法连接本机 Edge 管理接口")?;
            let status = response.status();
            let value: Value = response.json().await.context("无法读取 Edge 重载结果")?;
            ensure!(
                status.is_success() && value["reloaded"] == true,
                "{}",
                value["error"].as_str().unwrap_or("Edge 拒绝重载插件")
            );
            println!("家庭节点已重载插件");
            Ok(())
        })
}

pub(crate) fn check_plugins(root: &std::path::Path) -> Result<()> {
    let mut installed = load_edge_plugins(root);
    if installed.webhooks.iter().any(|trigger| trigger.enabled) {
        // A new profile gets its generated administrator key only when Edge starts.
        let owner =
            Settings::load(root, true).and_then(|settings| match settings.owner(root, false) {
                Ok(owner) => Ok(Some(owner)),
                Err(error)
                    if error
                        .downcast_ref::<std::io::Error>()
                        .is_some_and(|error| error.kind() == std::io::ErrorKind::NotFound) =>
                {
                    Ok(None)
                }
                Err(error) => Err(error),
            });
        let owner = match owner {
            Ok(owner) => owner,
            Err(error) => {
                installed
                    .errors
                    .push(format!("家庭节点管理凭据：{error:#}"));
                None
            }
        };
        let (_, errors) = webhooks::load(installed.webhooks, owner.as_ref());
        installed.errors.extend(errors);
    }
    let (_, config) = plugins::read_model_config(root, &installed.models);
    if let Err(error) = config.and_then(|config| {
        config
            .map(|config| Gateway::new(config.without_usage()))
            .transpose()
    }) {
        installed.errors.push(format!("模型配置不可用：{error:#}"));
    }
    ensure!(
        installed.errors.is_empty(),
        "{}",
        installed.errors.join("\n")
    );
    Ok(())
}

fn start(
    root: PathBuf,
    settings: Settings,
    listener: std::net::TcpListener,
    allow_lan: bool,
    prefer_lan: bool,
    access: DeviceAccess,
    relay_setup: Option<String>,
) -> Result<()> {
    listener.set_nonblocking(true)?;
    Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?
        .block_on(async move {
            let mut host = Host::open(root)?;
            let auth = settings.owner(&host.root, allow_lan)?;
            let listener = TcpListener::from_std(listener)?;
            let connections = if allow_lan {
                if let Some(setup) = relay_setup {
                    relay::save_setup(&host.root, &setup).await?;
                }
                let connections = DeviceConnections::open(
                    &host.root,
                    listener.local_addr()?.port(),
                    prefer_lan,
                    access,
                )
                .await?;
                let (code, _) = host
                    .new_device_invite()
                    .map_err(|error| anyhow::anyhow!(error.message))?;
                lan::print_invite(
                    &code,
                    connections.lan.as_ref().map(|lan| &lan.site),
                    None,
                    connections.remote().as_ref().filter(|_| !prefer_lan),
                    prefer_lan,
                )?;
                connections
            } else {
                DeviceConnections::default()
            };
            serve_with_client(
                listener,
                auth,
                host,
                connections,
                async {
                    let _ = tokio::signal::ctrl_c().await;
                },
                |_| {},
            )
            .await
        })
}

#[derive(Default)]
struct DeviceConnections {
    lan: Option<lan::Lan>,
    mesh: Option<lan::Lan>,
    relay: Option<relay::Home>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DeviceAccess {
    Automatic,
    Configured,
    Mesh,
}

impl DeviceConnections {
    async fn open(
        root: &std::path::Path,
        port: u16,
        prefer_lan: bool,
        access: DeviceAccess,
    ) -> Result<Self> {
        let default_service = (access == DeviceAccess::Automatic)
            .then(relay::service_invite)
            .flatten();
        let relay = relay::Home::open(root, default_service.as_deref()).await?;
        let mesh = match access {
            DeviceAccess::Automatic => lan::Lan::mesh(root, port).await.unwrap_or_else(|error| {
                eprintln!("无法启动已有组网接入：{error:#}");
                None
            }),
            DeviceAccess::Configured => None,
            DeviceAccess::Mesh => {
                Some(lan::Lan::mesh(root, port).await?.context(
                    "请先让此设备加入 Tailscale 或 ZeroTier，并确认组网已分配 IPv4 地址",
                )?)
            }
        };
        let lan = match lan::Lan::open(root, port).await {
            Ok(lan) => Some(lan),
            Err(error) if (relay.is_some() || mesh.is_some()) && !prefer_lan => {
                eprintln!("无法启动局域网接入：{error:#}");
                None
            }
            Err(error) => return Err(error),
        };
        Ok(Self { lan, mesh, relay })
    }

    fn remote(&self) -> Option<relay::Site> {
        self.relay
            .as_ref()
            .map(|relay| relay.site.clone())
            .or_else(|| self.mesh.as_ref().map(|mesh| mesh.site.remote()))
    }
}

async fn serve(
    listener: TcpListener,
    auth: HeaderValue,
    host: Host,
    lan: Option<lan::Lan>,
    relay: Option<relay::Home>,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> Result<()> {
    serve_with_client(
        listener,
        auth,
        host,
        DeviceConnections {
            lan,
            relay,
            mesh: None,
        },
        shutdown,
        |_| {},
    )
    .await
}

async fn serve_with_client(
    listener: TcpListener,
    auth: HeaderValue,
    mut host: Host,
    DeviceConnections { lan, mesh, relay }: DeviceConnections,
    shutdown: impl Future<Output = ()> + Send + 'static,
    ready: impl FnOnce(mpsc::WeakSender<Command>),
) -> Result<()> {
    let (send, receive) = mpsc::channel::<Command>(8);
    let (stop_streams, stopping) = watch::channel(());
    let inboxes = tokio::spawn(inbox::watch_all(
        send.clone(),
        host.workflow_inboxes.subscribe(),
        stopping.clone(),
    ));
    let push_delivery = tokio::spawn(notifications::deliver_push(
        send.downgrade(),
        host.notification_updates.subscribe(),
    ));
    let root = host.root.clone();
    #[cfg(feature = "webrtc")]
    let turn = host.turn.take().map(Arc::new);
    host.lan_site = lan.as_ref().map(|lan| lan.site.clone());
    host.mesh_site = mesh.as_ref().map(|mesh| mesh.site.remote());
    host.relay_site = relay.as_ref().map(|relay| relay.site.clone());
    let relay_connections = host.relay_connections.clone();
    let (endpoints, errors) = webhooks::load(std::mem::take(&mut host.webhooks), Some(&auth));
    host.hook_endpoints = endpoints;
    for error in errors {
        eprintln!("{error}");
    }
    let plugin_reload = host.plugin_reload.clone();
    let worker = tokio::spawn(host.drive(receive));
    let routes = Router::new()
        .route("/v1/capabilities", get(capabilities))
        .route("/v1/node-health", get(node_health))
        .route("/v1/edge-audit", get(edge_audit))
        .route("/v1/sync", get(sync_session))
        .route("/v1/model-routes", get(model_routes))
        .route("/v1/model-usage", get(model_usage))
        .route("/v1/model-probe", post(probe_provider))
        .route("/v1/workflow-recommendation", post(recommend_workflow))
        .route("/v1/tasks", get(list_tasks))
        .route("/v1/tasks/{id}", get(get_task).patch(edit_task))
        .route("/v1/tasks/{id}/outline", get(turn_outline))
        .route("/v1/artifacts", get(list_artifacts))
        .route("/v1/runs", post(submit))
        .route("/v1/runs/{id}", get(get_run))
        .route("/v1/runs/{id}/diagnostics", get(run_diagnostics))
        .route("/v1/workflows/{id}/runs", get(workflow_history))
        .route("/v1/skill-review/candidates", get(skill_review_candidates))
        .route("/v1/reflection/candidates", get(reflection_candidates))
        .route("/v1/runtime/metrics", get(runtime_metrics))
        .route("/v1/context-cache", get(context_cache_snapshot))
        .route(
            "/v1/context-cache/{key}",
            get(context_cache_get)
                .put(context_cache_put)
                .delete(context_cache_delete),
        )
        .route("/v1/companion/sessions", get(companion_sessions))
        .route("/v1/companion/sessions/{id}", get(companion_session))
        .route(
            "/v1/companion/sessions/{id}/events",
            get(companion_session_events),
        )
        .route("/v1/companion/alerts", get(companion_alerts))
        .route("/v1/companion/alerts/{id}/ack", post(companion_alert_ack))
        .route("/v1/runs/{id}/source", get(source::get))
        .route(
            "/v1/runs/{id}/artifacts/{number}",
            get(source::artifact_file),
        )
        .route(
            "/v1/runs/{id}/artifacts/{number}/project-state",
            get(source::read_project_state)
                .put(source::write_project_state)
                .layer(DefaultBodyLimit::max(plugins::software::state::LIMIT + 128)),
        )
        .route("/v1/runs/{id}/answer", post(answer_run))
        .route("/v1/runs/{id}/branch", post(branch_run))
        .route("/v1/runs/{id}/{action}", post(change_run))
        .merge(events::routes(stopping.clone()))
        .merge(library::routes())
        .merge(prepared::routes())
        .merge(memory::routes())
        .merge(knowledge::routes())
        .merge(notifications::routes(stopping.clone()))
        .merge(schedules::routes())
        .merge(devices::routes())
        .merge(code_tests::routes(send.clone()))
        .merge(photos::routes())
        .merge(execution::routes())
        .merge(resources::routes())
        .merge(uploads::routes())
        .layer(DefaultBodyLimit::max(MAX_BODY));
    let secured = |routes: Router<Client>, device_authority, advertise_relay, advertise_lan| {
        routes
            .layer(middleware::from_fn_with_state(
                devices::Access {
                    owner: auth.clone(),
                    client: send.clone(),
                    device_authority,
                    advertise_relay,
                    advertise_lan,
                },
                authenticate,
            ))
            .with_state::<()>(send.clone())
    };
    // ponytail: one live activation. Restart the host to replace the relay listener and its identity.
    let (activate, activated) = oneshot::channel();
    let local_routes = routes
        .clone()
        .route(
            "/v1/model-verification",
            post(verify_model).layer(DefaultBodyLimit::max(1024)),
        )
        .route(
            PLUGIN_RELOAD,
            post(reload_plugins).layer(Extension((auth.clone(), plugin_reload))),
        )
        .route("/v1/webhook-runs", get(webhooks::history))
        .route(
            "/v1/webhooks/{name}/preview",
            post(webhooks::preview).layer(DefaultBodyLimit::max(plugins::webhook::MAX_EVENT)),
        )
        .route("/v1/workflow-inboxes/{id}", get(inbox::status))
        .route("/v1/workflow-inboxes/{id}/runs", get(inbox::history));
    let local = if lan.is_some() || mesh.is_some() || relay.is_some() {
        secured(
            local_routes.route(
                relay::ENABLE_PATH,
                relay::enable_route(root, relay.is_none().then_some(activate)),
            ),
            None,
            false,
            false,
        )
    } else {
        secured(local_routes, None, false, false)
    };
    let local = local.merge(webhooks::routes().with_state::<()>(send.clone()));
    let mut relay_stopping = stopping.clone();
    ready(send.downgrade());
    println!("Mocon edge listening at http://{}", listener.local_addr()?);
    let (stop, stopped) = oneshot::channel();
    let requested = tokio::spawn(async move {
        shutdown.await;
        drop(stop_streams);
        let _ = stop.send(());
    });
    let local = async {
        axum::serve(listener, local)
            .with_graceful_shutdown(async {
                let _ = stopped.await;
            })
            .await
    };
    let direct = |site: Option<lan::Lan>, network, advertise_relay| {
        let stopping = stopping.clone();
        let routes = routes.clone();
        let secured = &secured;
        async move {
            let Some(site) = site else { return Ok(()) };
            println!("Mocon {network} listening at https://{}", site.site.address);
            let app = secured(
                routes,
                Some(site.site.address.to_string().parse()?),
                advertise_relay,
                false,
            );
            serve_device(site.listener, site.tls, app, stopping).await
        }
    };
    let relayed = async {
        let relay = match relay {
            Some(relay) => relay,
            None => tokio::select! {
                _ = relay_stopping.changed() => return Ok(()),
                home = activated => match home {
                    Ok(home) => home,
                    Err(_) => return Ok(()),
                },
            },
        };
        println!("Mocon relay endpoint {}", relay.site.url);
        let relayed_routes = routes.clone();
        #[cfg(feature = "webrtc")]
        let relayed_routes = relayed_routes.merge(rtc::Hub::routes(
            relay.listener.local_addr()?,
            relay.site.url.clone(),
            turn,
            relay_stopping.clone(),
        ));
        let app = secured(
            relayed_routes,
            Some(relay.site.url.authority().parse()?),
            false,
            true,
        );
        let server = serve_device(relay.listener, relay.tls, app, relay_stopping);
        tokio::select! {
            result = server => result,
            _ = async {
                relay.bridge.run(relay_connections).await;
                std::future::pending::<()>().await;
            } => unreachable!(),
        }
    };
    let served = tokio::try_join!(
        async { local.await.map_err(anyhow::Error::from) },
        direct(lan, "local network", true),
        direct(mesh, "private network", false),
        relayed
    );
    requested.abort();
    drop(routes);
    drop(send);
    inboxes.abort();
    let _ = inboxes.await;
    push_delivery.abort();
    let _ = push_delivery.await;
    worker.await?;
    served?;
    Ok(())
}

async fn serve_device(
    listener: std::net::TcpListener,
    tls: axum_server::tls_rustls::RustlsConfig,
    app: Router,
    mut stopping: watch::Receiver<()>,
) -> Result<()> {
    let handle = axum_server::Handle::new();
    let serving = axum_server::from_tcp_rustls(listener, tls)?
        .handle(handle.clone())
        .serve(app.into_make_service());
    tokio::pin!(serving);
    tokio::select! {
        result = &mut serving => result?,
        _ = stopping.changed() => {
            handle.graceful_shutdown(Some(Duration::from_secs(3)));
            serving.await?;
        }
    }
    Ok(())
}

async fn authenticate(
    State(access): State<devices::Access>,
    request: Request,
    next: Next,
) -> Response {
    if !api_origin_allowed(request.headers(), access.device_authority.as_ref()) {
        return ApiError::new(StatusCode::FORBIDDEN, "需要本机 API 客户端或本机反向代理")
            .into_response();
    }
    let mut response = devices::authorize(access, request, next).await;
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

fn api_origin_allowed(headers: &HeaderMap, device_authority: Option<&Authority>) -> bool {
    !headers.contains_key(header::ORIGIN)
        && headers
            .get(header::HOST)
            .and_then(|host| host.to_str().ok())
            .and_then(|host| host.parse::<Authority>().ok())
            .is_some_and(|host| {
                if let Some(expected) = device_authority {
                    return host.host().eq_ignore_ascii_case(expected.host())
                        && host.port_u16().unwrap_or(443) == expected.port_u16().unwrap_or(443);
                }
                host.host().eq_ignore_ascii_case("localhost")
                    || host
                        .host()
                        .trim_start_matches('[')
                        .trim_end_matches(']')
                        .parse::<IpAddr>()
                        .is_ok_and(|ip| ip.is_loopback())
            })
}

async fn dispatch<T: Send + 'static>(
    client: Client,
    action: impl FnOnce(&mut Host) -> ApiResult<T> + Send + 'static,
) -> ApiResult<T> {
    let (send, receive) = oneshot::channel();
    client
        .try_send(Box::new(move |host| {
            let _ = send.send(action(host));
        }))
        .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "边缘执行器忙或已退出"))?;
    receive
        .await
        .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "边缘执行器已退出"))?
}

async fn reload_plugins(
    State(client): State<Client>,
    Extension((owner, slot)): Extension<(HeaderValue, Arc<Semaphore>)>,
) -> Reply {
    let permit = slot
        .try_acquire_owned()
        .map_err(|_| ApiError::conflict("正在重载边缘端插件"))?;
    let (root, old_config, old_gateway) = dispatch(client.clone(), |host| {
        host.available()?;
        Ok((
            host.root.clone(),
            host.model_config.clone(),
            host.gateway.clone(),
        ))
    })
    .await?;
    let (installed, config, gateway, hooks, permit) = tokio::task::spawn_blocking(move || {
        let mut installed = load_edge_plugins(&root);
        let (hooks, errors) = webhooks::load(std::mem::take(&mut installed.webhooks), Some(&owner));
        installed.errors.extend(errors);
        ensure!(
            installed.errors.is_empty(),
            "{}",
            installed.errors.join("\n")
        );
        let (_, config) = plugins::read_model_config(&root, &installed.models);
        let config = config?;
        let gateway = if config == old_config {
            old_gateway
        } else {
            config.clone().map(Gateway::new).transpose()?
        };
        Ok::<_, anyhow::Error>((installed, config, gateway, hooks, permit))
    })
    .await
    .context("无法检查候选插件配置")?
    .map_err(ApiError::input)?;
    dispatch(client, move |host| {
        let _permit = permit;
        host.available()?;
        let sweep_reviews = installed.knowledge_review_all
            && installed.scheduler
            && installed
                .knowledge
                .as_ref()
                .is_some_and(|plugin| plugin.options.review);
        if sweep_reviews {
            host.history
                .ensure_knowledge_review_sweep(crate::plugins::scheduler::now()?)?;
        } else {
            host.history.remove_knowledge_review_sweep()?;
        }
        let previous_queue_block = host.queue_block();
        host.model_config = config;
        host.gateway = gateway;
        host.workflows = installed.workflows;
        host.intent = installed.intent;
        host.filens = installed.filens;
        host.ocr = installed.ocr;
        host.transcriber = installed.transcriber;
        host.next_schedule_check = installed.scheduler.then(Instant::now);
        host.history_backup.configure(installed.history_backup);
        host.notifications = installed.notifications;
        host.apns = installed.apns;
        host.fcm = installed.fcm;
        host.run_diagnostics = installed.run_diagnostics;
        host.prompt_guard = installed.prompt_guard;
        if installed.node_history != host.node_history.is_some() {
            host.node_history = installed.node_history.then(|| {
                let mut history = plugins::run_diagnostics::NodeHistory::default();
                history.start(host.started_at);
                history
            });
        }
        host.model_verification = installed.model_verification;
        host.edge_audit = installed.edge_audit;
        host.artifact_library = installed.artifact_library;
        host.conversation_navigation = installed.conversation_navigation;
        host.hook_endpoints = hooks;
        #[cfg(feature = "desktop")]
        {
            host.webhook_directory = installed.webhook_directory;
        }
        host.workflow_inboxes.send_replace(
            installed
                .workflow_inboxes
                .into_iter()
                .map(inbox::Active::new)
                .collect(),
        );
        host.run_queue = installed.run_queue;
        host.system_contacts = installed.system_contacts;
        host.memory = installed.memory;
        host.knowledge_plugin = installed.knowledge;
        host.knowledge_review_all = sweep_reviews;
        host.reflection_review = installed.reflection_review;
        host.runtime_metrics = installed.runtime_metrics;
        host.companion_monitor = installed.companion_monitor;
        host.context_cache = installed.context_cache.then(|| {
            plugins::context_cache::Cache::open(&host.root, installed.context_cache_persistent)
        });
        host.companion_alerts = if installed.companion_monitor {
            load_companion_alerts(&host.root).map_err(ApiError::input)?
        } else {
            BTreeSet::new()
        };
        host.record_audit(EdgeAuditAction::ConfigReloaded, None);
        if previous_queue_block != host.queue_block() {
            host.updates.send_replace(());
        }
        host.wake.notify_one();
        ok(json!({"reloaded":true}))
    })
    .await
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Cursor {
    before: Option<String>,
}

async fn edge_audit(State(client): State<Client>, Query(query): Query<EdgeAuditQuery>) -> Reply {
    dispatch(client, move |host| {
        if !host.edge_audit {
            return Err(ApiError::new(
                StatusCode::NOT_FOUND,
                "设备授权历史插件未启用",
            ));
        }
        query.validate().map_err(ApiError::bad)?;
        let page = host.history.edge_audit(query)?;
        ok(serde_json::to_value(page).context("无法编码设备授权历史")?)
    })
    .await
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct TasksQuery {
    before: Option<String>,
    q: Option<String>,
    #[serde(default)]
    archived: bool,
    pinned: Option<bool>,
    #[serde(default)]
    pinned_first: bool,
}

async fn capabilities(State(client): State<Client>) -> Reply {
    dispatch(client, |host| {
        let video_audio = host.workflows.iter().any(|workflow| workflow.video_compositor().is_some());
        let prompt_guard = host.prompt_guard;
        let notifications = host.notifications.is_some();
        let knowledge_review = host.knowledge_review_enabled();
        let workflows = host.workflows.iter().map(|workflow| json!({
            "id": workflow.id, "title": workflow.title, "description": workflow.description, "kind": workflow.kind,
            "commands": workflow.commands,
            "manual_only": workflow.manual_only,
            "research": workflow.in_research_menu(),
            "project_context": workflow.context_pack.as_ref().map(|pack| pack.metadata()),
            "memory": workflow.memory,
            "memory_review": workflow.memory_review,
            "ask_user": workflow.ask_user,
            "plan_review": workflow.plan_review,
            "artifact_review": workflow.artifact_review,
            "image_generation": workflow.generation() == Some(Generation::Image),
            "video_generation": workflow.generation() == Some(Generation::Video),
            "pdf_form": workflow.pdf_forms.is_some(),
            "pdf_report": workflow.kind == plugins::WorkflowKind::PdfReport && workflow.web_renderer.is_some(),
            "web_form_inspection": workflow.kind == plugins::WorkflowKind::WebFormInspection && workflow.web_renderer.is_some(),
            "web_form_prefill": workflow.kind == plugins::WorkflowKind::WebFormPrefill && workflow.web_renderer.is_some(),
            "interactive_table": workflow.kind == plugins::WorkflowKind::InteractiveTable,
            "structured_form": workflow.kind == plugins::WorkflowKind::StructuredForm && workflow.ask_user,
            "offline_wiki": workflow.wiki.is_some(),
            "memory_semantic": workflow.semantic_memory.is_some(),
            "library_semantic": workflow.library_semantic.is_some(),
        })).collect::<Vec<_>>();
        let mut reply = json!({
        "models": host.gateway.as_ref().map(|gateway| gateway.routes().keys().filter(|alias| gateway.generation(alias).is_none()).collect::<Vec<_>>()).unwrap_or_default(),
        "image_models": host.gateway.as_ref().map(|gateway| gateway.routes().keys().filter(|alias| gateway.is_image_route(alias)).collect::<Vec<_>>()).unwrap_or_default(),
        "video_models": host.gateway.as_ref().map(|gateway| gateway.routes().keys().filter(|alias| gateway.video_input(alias).is_some()).collect::<Vec<_>>()).unwrap_or_default(),
        "default_model": host.gateway.as_ref().filter(|gateway| gateway.generation(gateway.default_route()).is_none()).map(Gateway::default_route),
        "model_route_diagnostics": host.gateway.is_some(),
        "task_management": true, "session_sync": true,
        "device_pairing": true, "worker_handoff": run::portable::PROTOCOL,
        "workflows": workflows,
        "workflow_recommendation": true,
        "run_queue": host.run_queue.is_some(),
        "run_events": true, "source_preview": true, "run_notifications": notifications, "workflow_memory": host.memory,
        "run_diagnostics": host.run_diagnostics,
        "node_health": host.run_diagnostics,
        "artifact_library": host.artifact_library,
        "conversation_branches": host.conversation_navigation,
        "knowledge_pages": host.knowledge_plugin.is_some(),
        "knowledge_review": knowledge_review,
        "knowledge_review_issues": knowledge_review,
        "source_preview_ranges": true,
        "device_file_sharing": true,
        "device_file_share_recipients": true,
        "phone_photo_tool": true,
        "phone_recording_tool": true,
        "model_consultation": true,
        "calendar_schedules": host.next_schedule_check.is_some(),
        "monthly_schedules": host.next_schedule_check.is_some(),
        "automatic_history_backup": host.history_backup.enabled(),
        "notification_events": notifications,
        "notification_inbox": notifications,
        "apns_notifications": notifications && host.apns.is_some(),
        "fcm_notifications": notifications && host.fcm.is_some(),
        "waiting_input_notifications": notifications,
        "failure_notifications": notifications,
        "attachments": ["text", "png", "jpeg"], "max_attachments": run::MAX_ATTACHMENTS,
        "scanned_pdf_ocr": host.ocr.as_ref().is_some_and(Ocr::reads_scans)
            && host.filens.as_ref().is_some_and(Filens::edge_scan_hints),
        });
        reply["prompt_guard"] = json!(prompt_guard);
        reply["knowledge_review_all"] = json!(host.knowledge_review_all);
        reply["pending_notification_inbox"] = json!(notifications);
        reply["task_search"] = json!(true);
        let scheduling = host.next_schedule_check.is_some();
        reply["scheduling"] = json!(scheduling);
        reply["calendar_schedule_preview"] = json!(scheduling);
        reply["knowledge_review_schedules"] = json!(scheduling && knowledge_review);
        reply["schedule_management"] = json!(scheduling);
        reply["schedule_runs"] = json!(scheduling);
        reply["schedule_reminders"] = json!(scheduling && notifications);
        reply["text_reminder_edit"] = reply["schedule_reminders"].clone();
        reply["workflow_inbox"] = json!(!host.workflow_inboxes.borrow().is_empty());
        reply["library_search"] = json!(host.library_enabled());
        reply["library_site_export"] = reply["library_search"].clone();
        reply["max_library_files"] = json!(host.library_enabled().then_some(MAX_LIBRARY_FILES));
        if host.library_enabled() {
            reply["library_upload_formats"] = json!(uploads::library_formats(host.filens.as_ref()).collect::<Vec<_>>());
        }
        reply["required_consultation"] = json!(true);
        reply["verified_retrieval_consultation"] = json!(true);
        if let Some(alias) = host.paired_retrieval_consultation() {
            reply["paired_retrieval_consultation"] = json!(alias);
        }
        reply["retrieval_sources"] = json!(if host.gateway.as_ref().and_then(|gateway| run::default_retrieval_model(gateway, None)).is_some() {
            plugins::retrieval_workflows(&host.workflows).map(|workflow| json!({
                "id": workflow.id, "title": workflow.title,
                "search_by_keyword": !workflow.retrieves_public_web()
                    || plugins::web_search::available(workflow.web_search.as_ref()),
                "dynamic_web": workflow.retrieves_public_web() && workflow.web_renderer.is_some(),
                "description": workflow.description,
            })).collect::<Vec<_>>()
        } else {
            Vec::new()
        });
        reply["paired_task_management"] = json!(true);
        reply["workflow_run_history"] = json!(host.run_diagnostics);
        reply["skill_review_candidates"] = json!(host.skill_review_candidates);
        reply["reflection_candidates"] = json!(host.reflection_review);
        reply["runtime_metrics"] = json!(host.runtime_metrics);
        reply["companion_monitor"] = json!(host.companion_monitor);
        reply["context_cache"] = json!(host.context_cache.is_some());
        reply["paired_library_search"] = json!(host.library_enabled());
        reply["paired_workflow_memory"] = json!(host.memory);
        reply["workflow_memory_candidates"] = json!(
            host.memory && host.workflows.iter().any(|workflow| workflow.memory_review)
        );
        reply["paired_knowledge_pages"] = json!(host.knowledge_plugin.is_some());
        reply["contact_picker"] = json!(host.system_contacts);
        reply["document_upload_formats"] = json!(uploads::basic_formats()
            .chain(host.filens.iter().flat_map(Filens::edge_formats))
            .chain(host.native_original_uploads().map(run::DocumentFormat::extension))
            .chain(video_audio.then_some("wav")).collect::<Vec<_>>());
        reply["resumable_uploads"] = json!(true);
        reply["paired_document_uploads"] = reply["resumable_uploads"].clone();
        reply["paired_schedules"] = json!(host.next_schedule_check.is_some());
        ok(reply)
    }).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SyncQuery {
    #[serde(default)]
    after_seq: i64,
    generation: Option<String>,
}

async fn sync_session(State(client): State<Client>, Query(query): Query<SyncQuery>) -> Reply {
    let SyncQuery {
        after_seq,
        generation,
    } = query;
    if after_seq < 0
        || (after_seq > 0 && generation.is_none())
        || generation.as_ref().is_some_and(|value| {
            value.len() != 32 || !value.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
    {
        return Err(ApiError::bad("需要有效的同步序号和会话代次"));
    }
    dispatch(client, move |host| {
        let page = host
            .history
            .edge_changes(after_seq, generation.as_deref(), 50)?;
        let status = if page.reset_required() {
            StatusCode::CONFLICT
        } else {
            StatusCode::OK
        };
        Ok((
            status,
            Json(serde_json::to_value(page).context("无法编码会话变更")?),
        ))
    })
    .await
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum NodeExecution {
    Idle,
    Running,
    PendingSave,
}

#[derive(Deserialize, Serialize)]
pub(crate) struct NodeHealth {
    pub uptime_seconds: u64,
    pub execution: NodeExecution,
    pub queued_runs: usize,
    pub queue_limit: Option<usize>,
    pub default_chat_configured: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recent_samples: Option<Vec<plugins::run_diagnostics::NodeSample>>,
    #[serde(flatten)]
    pub resources: plugins::run_diagnostics::Resources,
}

async fn node_health(State(client): State<Client>) -> Reply {
    let (mut health, root) = dispatch(client, |host| {
        if !host.run_diagnostics {
            return Err(ApiError::new(StatusCode::NOT_FOUND, "运行诊断插件未启用"));
        }
        let uptime_seconds = host.started_at.elapsed().as_secs();
        let health = NodeHealth {
            uptime_seconds,
            execution: host.execution_state(),
            queued_runs: host.history.edge_queue_len()?,
            queue_limit: host.run_queue.as_ref().map(|queue| queue.max_pending),
            default_chat_configured: host
                .gateway
                .as_ref()
                .is_some_and(|gateway| gateway.can_chat_text(gateway.default_route())),
            recent_samples: host
                .node_history
                .as_ref()
                .map(|history| history.recent(uptime_seconds)),
            resources: Default::default(),
        };
        Ok((health, host.root.clone()))
    })
    .await?;
    // ponytail: sample on demand using native calls, outside the task state actor.
    health.resources =
        tokio::task::spawn_blocking(move || plugins::run_diagnostics::resources(&root))
            .await
            .unwrap_or_default();
    ok(serde_json::to_value(health).context("无法编码节点状态")?)
}

async fn model_routes(State(client): State<Client>) -> Reply {
    dispatch(client, |host| {
        let gateway = host.gateway()?;
        ok(json!({"routes": gateway.routes(), "providers": gateway.stats()}))
    })
    .await
}

async fn model_usage(State(client): State<Client>, Query(query): Query<UsageQuery>) -> Reply {
    let gateway = dispatch(client, |host| host.gateway().cloned()).await?;
    match tokio::task::spawn_blocking(move || gateway.usage_report(query)).await {
        Ok(Ok(Some(report))) => ok(serde_json::to_value(report).context("无法编码用量报告")?),
        Ok(Ok(None)) => Err(ApiError::new(StatusCode::NOT_FOUND, "模型用量插件未启用")),
        Ok(Err(error)) if error.is::<UsageRangeError>() => Err(ApiError::bad(error.to_string())),
        _ => Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "无法读取本机模型用量库",
        )),
    }
}

async fn probe_provider(State(client): State<Client>, Json(input): Json<ProbeRequest>) -> Reply {
    let gateway = dispatch(client, |host| host.gateway().cloned()).await?;
    let probe = gateway
        .inspect_provider(&input)
        .await
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "供应商未配置"))?;
    ok(json!(probe))
}

async fn verify_model(State(client): State<Client>, Json(input): Json<VerifyModel>) -> Reply {
    let gateway = dispatch(client, |host| {
        if !host.model_verification {
            return Err(ApiError::new(StatusCode::NOT_FOUND, "模型验证插件未启用"));
        }
        host.gateway().cloned()
    })
    .await?;
    let report = gateway
        .verify_model(&input.route, input.index)
        .await
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "找不到待验证的对话模型"))?;
    ok(json!(report))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recommendation {
    task_id: Option<String>,
    prompt: String,
    #[serde(default)]
    attachments: Vec<InputFile>,
}

const LOCAL_VIDEO_REQUIRED: &str = "请在本机工作台或命令行处理视频";

async fn recommend_workflow(
    State(client): State<Client>,
    device: Option<Extension<devices::Session>>,
    Json(request): Json<Recommendation>,
) -> Reply {
    let creates_library = plugins::library_title(&request.prompt).is_some();
    validate_input(
        request.prompt.trim(),
        request.attachments.len(),
        if creates_library {
            MAX_LIBRARY_FILES
        } else {
            run::MAX_ATTACHMENTS
        },
    )?;
    let advice = dispatch(client, move |host| {
        devices::require_current(device.clone())?;
        let owner = device.as_ref().map(|session| session.id.as_str());
        let prompt = request.prompt.trim();
        if plugins::local_video::direct_request(prompt) {
            return Ok(ControlFlow::Break(json!({"status":"clarify", "message":LOCAL_VIDEO_REQUIRED})));
        }
        let task = request.task_id.as_deref().map(|id| host.task_ref(id)).transpose()?;
        if office::continuation_instruction(prompt).is_some() {
            let choice = if request.attachments.is_empty() {
                office::continuation_target(
                    &host.history, task.map(|task| task.row), &host.workflows, None, prompt,
                )
                .map(|(workflow, _, _)| json!({"status":"workflow", "workflow":workflow.id}))
                .unwrap_or_else(|error| json!({"status":"clarify", "message":error.to_string()}))
            } else {
                json!({"status":"clarify", "message":office::CONTINUATION_ATTACHMENTS})
            };
            return Ok(ControlFlow::Break(choice));
        }
        if creates_library {
            host.require_library()?;
        }
        let attachments = request
            .attachments
            .into_iter()
            .map(|file| {
                host.resolve_attachment(file, owner, creates_library)
                    .map(|(attachment, _)| attachment)
            })
            .collect::<ApiResult<Vec<_>>>()?;
        if creates_library {
            let choice = match History::validate_library_input(prompt, &attachments) {
                Ok(_) => json!({"status":"direct", "message":"保留自动选择并提交，即可用附件创建知识库。"}),
                Err(error) => json!({"status":"clarify", "message":error.to_string()}),
            };
            return Ok(ControlFlow::Break(choice));
        }
        let previous = match (host.intent.as_ref(), task) {
            (Some(_), Some(task)) => host
                .history
                .edge_runs(task.row, None, 1)?
                .pop()
                .filter(|run| !plugins::local_video::is_local_run(&run.record.turn))
                .map(|run| run.record.turn.prompt),
            _ => None,
        };
        Ok(ControlFlow::Continue((
            request.prompt,
            host.intent.clone(),
            host.root.clone(),
            host.workflows.clone(),
            previous,
            attachments,
        )))
    })
    .await?;
    let (prompt, router, root, workflows, previous, attachments) = match advice {
        ControlFlow::Break(choice) => return ok(choice),
        ControlFlow::Continue(input) => input,
    };
    let choice = IntentRouter::advise(
        router.as_ref(),
        &root,
        prompt.trim(),
        previous.as_deref(),
        &attachments,
        &workflows,
    )
    .await
    .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "工作流推荐暂不可用"))?;
    ok(choice.into_json())
}

async fn list_tasks(
    State(client): State<Client>,
    device: Option<Extension<devices::Session>>,
    Query(query): Query<TasksQuery>,
) -> Reply {
    if let Some(text) = query.q {
        let text = text.trim().to_owned();
        if !(1..=128).contains(&text.chars().count()) || text.chars().any(char::is_control) {
            return Err(ApiError::bad("请输入 1–128 个字符的单行搜索词"));
        }
        let session = device.clone();
        let (path, permit) = dispatch(client, move |host| {
            devices::require_current(session)?;
            let permit = Arc::clone(&host.library_query)
                .try_acquire_owned()
                .map_err(|_| {
                    ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "边缘端正在检索资料")
                })?;
            Ok((host.path.clone(), permit))
        })
        .await?;
        let response = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            task_list_page(
                &History::open_read_only(&path)?,
                query.before,
                false,
                Some(query.archived),
                query.pinned,
                query.pinned_first,
                Some(&text),
            )
        })
        .await
        .context("会话搜索意外中止")??;
        devices::require_current(device)?;
        return Ok(response);
    }
    dispatch(client, move |host| {
        host.list(
            query.before,
            false,
            Some(query.archived),
            query.pinned,
            query.pinned_first,
        )
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArtifactsQuery {
    #[serde(default)]
    q: String,
    before: Option<String>,
}

async fn list_artifacts(
    State(client): State<Client>,
    device: Option<Extension<devices::Session>>,
    Query(query): Query<ArtifactsQuery>,
) -> Reply {
    use crate::store::artifacts::ArtifactCursor;

    let text = query.q.trim().to_owned();
    if text.chars().count() > 128 || text.chars().any(char::is_control) {
        return Err(ApiError::bad("产物搜索词须为不超过 128 个字符的单行文字"));
    }
    let session = device.clone();
    let (path, permit) = dispatch(client.clone(), move |host| {
        devices::require_current(session)?;
        if !host.artifact_library {
            return Err(ApiError::new(StatusCode::NOT_FOUND, "产物库插件未启用"));
        }
        let permit = Arc::clone(&host.library_query)
            .try_acquire_owned()
            .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "边缘端正在检索资料"))?;
        Ok((host.path.clone(), permit))
    })
    .await?;
    let response = tokio::task::spawn_blocking(move || -> ApiResult<Value> {
        let _permit = permit;
        let history = History::open_read_only(&path)?;
        let before = query
            .before
            .as_deref()
            .map(|cursor| -> ApiResult<ArtifactCursor> {
                let invalid = || ApiError::bad("无效的产物分页游标");
                let (run, number) = cursor.split_once('.').ok_or_else(invalid)?;
                if run.len() != 32 || !run.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                    return Err(invalid());
                }
                let index = number
                    .parse::<u32>()
                    .ok()
                    .and_then(|number| number.checked_sub(1))
                    .ok_or_else(invalid)? as usize;
                let turn = history.edge_run_row(run)?.ok_or_else(ApiError::missing)?;
                Ok(ArtifactCursor { turn, index })
            })
            .transpose()?;
        let page = history.delivered_artifacts(&text, before)?;
        let mut artifacts = Vec::with_capacity(page.rows.len());
        let mut next = None;
        for entry in page.rows {
            let id = history
                .edge_run_id(entry.file.turn)?
                .ok_or_else(ApiError::missing)?;
            let number = entry.file.index + 1;
            if page.next == Some(entry.file) {
                next = Some(format!("{id}.{number}"));
            }
            artifacts.push(json!({"run_id": id, "number": number, "name": entry.name,
                "task_title": entry.title, "archived": entry.archived}));
        }
        Ok(json!({"artifacts": artifacts, "next_before": next}))
    })
    .await
    .context("产物搜索意外中止")??;
    // The device can be revoked or the plugin disabled while SQLite runs on its worker.
    dispatch(client, move |host| {
        devices::require_current(device)?;
        if !host.artifact_library {
            return Err(ApiError::new(StatusCode::NOT_FOUND, "产物库插件未启用"));
        }
        ok(response)
    })
    .await
}

fn task_list_page(
    history: &History,
    cursor: Option<String>,
    library_only: bool,
    archived: Option<bool>,
    pinned: Option<bool>,
    pinned_first: bool,
    search: Option<&str>,
) -> Reply {
    // Read the cursor first so a concurrent write can only cause an extra refresh.
    let sync = (cursor.is_none() && !library_only && search.is_none())
        .then(|| history.edge_sync_cursor())
        .transpose()?;
    let before = cursor
        .as_deref()
        .map(|id| history.edge_task(id)?.ok_or_else(ApiError::missing))
        .transpose()?;
    let row = before.as_ref().map(|task| task.row);
    let read = |before, limit, pinned| {
        if let Some(text) = search {
            history.search_edge_tasks(text, before, limit, archived, pinned)
        } else {
            history.edge_tasks(before, limit, library_only, archived, pinned)
        }
    };
    let pinned_first = pinned_first && pinned.is_none();
    let mut tasks = if pinned_first && before.is_none_or(|task| task.pinned) {
        // ponytail: page through two pin groups by ID. Refresh after pin changes from another device.
        let mut tasks = read(row, PAGE + 1, Some(true))?;
        let remaining = PAGE + 1 - tasks.len() as i64;
        if remaining > 0 {
            tasks.extend(read(None, remaining, Some(false))?);
        }
        tasks
    } else {
        read(row, PAGE + 1, pinned_first.then_some(false).or(pinned))?
    };
    let next = page(&mut tasks, |task| &task.id);
    let mut response = json!({"tasks": tasks, "next_before": next});
    if let Some(sync) = sync {
        response["sync_cursor"] = serde_json::to_value(sync).context("无法编码会话游标")?;
    }
    ok(response)
}

async fn get_task(
    State(client): State<Client>,
    Path(id): Path<String>,
    Query(cursor): Query<Cursor>,
) -> Reply {
    dispatch(client, move |host| host.task(&id, cursor)).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OutlineQuery {
    #[serde(default)]
    q: String,
    before: Option<String>,
}

async fn turn_outline(
    State(client): State<Client>,
    Path(id): Path<String>,
    device: Option<Extension<devices::Session>>,
    Query(query): Query<OutlineQuery>,
) -> Reply {
    let text = query.q.trim().to_owned();
    if text.chars().count() > 128 || text.chars().any(char::is_control) {
        return Err(ApiError::bad("请输入不超过 128 个字符的单行搜索词"));
    }
    let session = device.clone();
    let (path, task, before, permit) = dispatch(client, move |host| {
        devices::require_current(session)?;
        if !host.conversation_navigation {
            return Err(ApiError::missing());
        }
        let task = host.task_ref(&id)?.row;
        let before = query
            .before
            .as_deref()
            .map(|id| {
                let run = host.run(id)?;
                if run.task != task {
                    return Err(ApiError::missing());
                }
                Ok(run.record.id)
            })
            .transpose()?;
        let permit = Arc::clone(&host.library_query)
            .try_acquire_owned()
            .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "边缘端正在检索资料"))?;
        Ok((host.path.clone(), task, before, permit))
    })
    .await?;
    let response = tokio::task::spawn_blocking(move || -> Result<Value> {
        let _permit = permit;
        let mut turns =
            History::open_read_only(&path)?.edge_turn_outline(task, before, &text, PAGE + 1)?;
        let next = page(&mut turns, |turn| &turn.0);
        let turns: Vec<_> = turns
            .into_iter()
            .map(|(run, preview)| json!({"run_id":run,"preview":preview}))
            .collect();
        Ok(json!({"turns":turns,"next_before":next}))
    })
    .await
    .context("会话导航意外中止")??;
    devices::require_current(device)?;
    ok(response)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TaskChange {
    title: Option<String>,
    pinned: Option<bool>,
    archived: Option<bool>,
}

async fn edit_task(
    State(client): State<Client>,
    Path(id): Path<String>,
    device: Option<Extension<devices::Session>>,
    Json(change): Json<TaskChange>,
) -> Reply {
    if change.title.is_none() && change.pinned.is_none() && change.archived.is_none() {
        return Err(ApiError::bad("至少需要修改一项任务设置"));
    }
    dispatch(client, move |host| {
        devices::require_current(device)?;
        let title = change
            .title
            .as_deref()
            .map(crate::store::task_title)
            .transpose()
            .map_err(ApiError::input)?;
        let task = host.task_ref(&id)?;
        host.history
            .edit_task(task.row, title, change.pinned, change.archived)?;
        ok(json!({"task":host.task_ref(&id)?}))
    })
    .await
}

async fn get_run(
    State(client): State<Client>,
    Path(id): Path<String>,
    device: Option<Extension<devices::Session>>,
) -> Reply {
    dispatch(client, move |host| {
        let mut snapshot = host.snapshot(&host.run(&id)?, true);
        if let Some(request) = host.history.photo_request(&id)?
            && device
                .as_ref()
                .is_none_or(|session| session.id == request.target)
        {
            let field = match request.kind {
                crate::store::CaptureKind::Photo => "photo_request",
                crate::store::CaptureKind::Recording => "recording_request",
            };
            snapshot[field] = json!(request);
        }
        ok(snapshot)
    })
    .await
}

async fn branch_run(
    State(client): State<Client>,
    Path(id): Path<String>,
    device: Option<Extension<devices::Session>>,
    headers: HeaderMap,
) -> Reply {
    let key = action_key(&headers)?;
    let digest = fingerprint(&(
        "conversation-branch",
        device.as_ref().map(|session| &session.id),
        key,
    ))?;
    dispatch(client, move |host| {
        devices::require_current(device)?;
        let run = host.run(&id)?;
        let can_branch = host.can_branch(&run);
        let task = host
            .history
            .edge_branch(&run, &digest, can_branch)?
            .ok_or_else(|| {
                ApiError::conflict(if can_branch {
                    "该请求标识已用于其他运行"
                } else {
                    "这条运行当前无法编辑为新任务"
                })
            })?;
        host.updates.send_replace(());
        ok(json!({"task_id": task}))
    })
    .await
}

async fn workflow_history(
    State(client): State<Client>,
    Path(id): Path<String>,
    Query(query): Query<crate::store::WorkflowRunsQuery>,
    device: Option<Extension<devices::Session>>,
) -> Reply {
    if !plugins::valid_plugin_id(&id) || query.before.is_some_and(|before| before <= 0) {
        return Err(ApiError::bad("工作流编号或分页位置无效"));
    }
    let reader = device.clone();
    let path = dispatch(client.clone(), move |host| {
        devices::require_current(reader)?;
        if !host.run_diagnostics {
            return Err(ApiError::new(StatusCode::NOT_FOUND, "运行诊断插件未启用"));
        }
        Ok(host.path.clone())
    })
    .await?;
    let workflow = id.clone();
    let page = tokio::task::spawn_blocking(move || {
        History::open_read_only(&path)?.workflow_runs(&workflow, query)
    })
    .await
    .context("工作流历史查询异常退出")??;
    dispatch(client, move |host| {
        devices::require_current(device)?;
        if !host.run_diagnostics {
            return Err(ApiError::new(StatusCode::NOT_FOUND, "运行诊断插件未启用"));
        }
        let mut runs = Vec::new();
        for run in page.runs {
            if let Some(run_id) = host.history.edge_run_id(run.turn)? {
                let live = host
                    .job
                    .as_ref()
                    .is_some_and(|job| job.record.id == run.turn);
                let mut item = json!({
                    "run_id":run_id, "task_title":run.title, "model":run.model,
                    "status":host.run_status(&run_id, &run.status, live), "retry":run.retry,
                });
                if let Some(trigger) = run.trigger {
                    item["trigger"] = json!(trigger);
                }
                if let Some(started_at) = run.started_at {
                    item["started_at"] = json!(started_at);
                }
                if let Some(completed_at) = run.completed_at {
                    item["completed_at"] = json!(completed_at);
                }
                if let Some(duration_ms) = run.duration_ms {
                    item["duration_ms"] = json!(duration_ms);
                }
                runs.push(item);
            }
        }
        ok(json!({"workflow":id, "runs":runs, "next_before":page.next_before}))
    })
    .await
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct SkillReviewCandidatesQuery {
    before: Option<i64>,
}

async fn skill_review_candidates(
    State(client): State<Client>,
    Query(query): Query<SkillReviewCandidatesQuery>,
    device: Option<Extension<devices::Session>>,
) -> Reply {
    if query.before.is_some_and(|before| before <= 0) {
        return Err(ApiError::bad("技能复盘游标须为正整数"));
    }
    let reader = device.clone();
    let path = dispatch(client.clone(), move |host| {
        devices::require_current(reader)?;
        if !host.skill_review_candidates {
            return Err(ApiError::new(
                StatusCode::NOT_FOUND,
                "技能复盘候选插件未启用",
            ));
        }
        Ok(host.path.clone())
    })
    .await?;
    let before = query.before;
    let page = tokio::task::spawn_blocking(move || {
        History::open_read_only(&path)?.skill_review_candidates(before, 13)
    })
    .await
    .context("技能复盘候选查询异常退出")??;
    dispatch(client, move |host| {
        devices::require_current(device)?;
        if !host.skill_review_candidates {
            return Err(ApiError::new(
                StatusCode::NOT_FOUND,
                "技能复盘候选插件未启用",
            ));
        }
        let mut candidates = Vec::new();
        for candidate in page {
            let source = |source: &crate::store::SkillReviewSource| -> Result<Value> {
                let run_id = host.history.edge_run_id(source.turn)?;
                Ok(json!({"run_id":run_id, "task_title":source.title, "turn":source.turn}))
            };
            let mut item = json!({
                "skill": candidate.skill,
                "revision": candidate.revision,
                "source": source(&candidate.source)?,
            });
            if let Some(comparison) = candidate.comparison {
                item["comparison"] = source(&comparison)?;
            }
            candidates.push(item);
        }
        let next_before =
            (candidates.len() > 12).then(|| candidates[11]["source"]["turn"].as_i64().unwrap());
        candidates.truncate(12);
        ok(json!({"candidates":candidates, "next_before":next_before}))
    })
    .await
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReflectionCandidatesQuery {
    before: Option<i64>,
}

async fn reflection_candidates(
    State(client): State<Client>,
    Query(query): Query<ReflectionCandidatesQuery>,
    device: Option<Extension<devices::Session>>,
) -> Reply {
    if query.before.is_some_and(|before| before <= 0) {
        return Err(ApiError::bad("反思候选游标须为正整数"));
    }
    let reader = device.clone();
    let path = dispatch(client.clone(), move |host| {
        devices::require_current(reader)?;
        if !host.reflection_review {
            return Err(ApiError::new(
                StatusCode::NOT_FOUND,
                "运行后改进候选插件未启用",
            ));
        }
        Ok(host.path.clone())
    })
    .await?;
    let before = query.before;
    let page = tokio::task::spawn_blocking(move || {
        History::open_read_only(&path)?.reflection_candidates(before, 12)
    })
    .await
    .context("运行后改进候选查询异常退出")??;
    dispatch(client, move |host| {
        devices::require_current(device)?;
        if !host.reflection_review {
            return Err(ApiError::new(
                StatusCode::NOT_FOUND,
                "运行后改进候选插件未启用",
            ));
        }
        let candidates = page
            .candidates
            .into_iter()
            .map(|candidate| {
                json!({
                    "run_id": candidate.run_id,
                    "task_id": candidate.task_id,
                    "title": candidate.title,
                    "workflow": candidate.workflow,
                    "revision": candidate.revision,
                    "failure": candidate.failure,
                    "successful_runs": candidate.successful_runs,
                })
            })
            .collect::<Vec<_>>();
        ok(json!({"candidates": candidates, "next_before": page.next_before}))
    })
    .await
}

async fn runtime_metrics(State(client): State<Client>) -> Reply {
    let (path, uptime_seconds, execution, queued_runs, gateway) = dispatch(client, |host| {
        if !host.runtime_metrics {
            return Err(ApiError::new(StatusCode::NOT_FOUND, "运行时指标插件未启用"));
        }
        Ok((
            host.path.clone(),
            host.started_at.elapsed().as_secs(),
            host.execution_state(),
            host.history.edge_queue_len()?,
            host.gateway.as_ref().map(Gateway::stats),
        ))
    })
    .await?;
    let metrics =
        tokio::task::spawn_blocking(move || History::open_read_only(&path)?.runtime_metrics())
            .await
            .context("运行时指标查询异常退出")??;
    let mut value = metrics_to_json(&metrics);
    value["uptime_seconds"] = json!(uptime_seconds);
    value["execution"] = json!(execution);
    value["queued_runs"] = json!(queued_runs);
    value["providers"] =
        serde_json::to_value(gateway.unwrap_or_default()).context("无法编码模型代理指标")?;
    ok(value)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ContextCachePut {
    value: String,
    ttl_seconds: u64,
}

async fn context_cache_snapshot(State(client): State<Client>) -> Reply {
    dispatch(client, |host| {
        let cache = host
            .context_cache
            .as_mut()
            .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "上下文缓存插件未启用"))?;
        ok(serde_json::to_value(cache.snapshot()).context("无法编码上下文缓存状态")?)
    })
    .await
}

async fn context_cache_get(State(client): State<Client>, Path(key): Path<String>) -> Reply {
    dispatch(client, move |host| {
        let cache = host
            .context_cache
            .as_mut()
            .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "上下文缓存插件未启用"))?;
        let value = cache
            .get(&key)
            .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "上下文缓存条目不存在"))?;
        ok(json!({"key": key, "value": value}))
    })
    .await
}

async fn context_cache_put(
    State(client): State<Client>,
    Path(key): Path<String>,
    Json(input): Json<ContextCachePut>,
) -> Reply {
    dispatch(client, move |host| {
        let cache = host
            .context_cache
            .as_mut()
            .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "上下文缓存插件未启用"))?;
        cache
            .put(key, input.value, Duration::from_secs(input.ttl_seconds))
            .map_err(ApiError::input)?;
        ok(serde_json::to_value(cache.snapshot()).context("无法编码上下文缓存状态")?)
    })
    .await
}

async fn context_cache_delete(State(client): State<Client>, Path(key): Path<String>) -> Reply {
    dispatch(client, move |host| {
        let cache = host
            .context_cache
            .as_mut()
            .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "上下文缓存插件未启用"))?;
        if !cache.remove(&key) {
            return Err(ApiError::new(StatusCode::NOT_FOUND, "上下文缓存条目不存在"));
        }
        ok(serde_json::to_value(cache.snapshot()).context("无法编码上下文缓存状态")?)
    })
    .await
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct CompanionSessionsQuery {
    before: Option<i64>,
}

async fn companion_sessions(
    State(client): State<Client>,
    Query(query): Query<CompanionSessionsQuery>,
    device: Option<Extension<devices::Session>>,
) -> Reply {
    if query.before.is_some_and(|before| before <= 0) {
        return Err(ApiError::bad("Companion 会话游标须为正整数"));
    }
    let reader = device.clone();
    let path = dispatch(client.clone(), move |host| {
        devices::require_current(reader)?;
        if !host.companion_monitor {
            return Err(ApiError::new(
                StatusCode::NOT_FOUND,
                "Companion 监控插件未启用",
            ));
        }
        Ok(host.path.clone())
    })
    .await?;
    let page = tokio::task::spawn_blocking(move || {
        History::open_read_only(&path)?.companion_sessions(query.before, 20)
    })
    .await
    .context("Companion 会话查询异常退出")??;
    dispatch(client, move |host| {
        devices::require_current(device)?;
        if !host.companion_monitor {
            return Err(ApiError::new(
                StatusCode::NOT_FOUND,
                "Companion 监控插件未启用",
            ));
        }
        let sessions = page
            .sessions
            .into_iter()
            .map(companion_session_json)
            .collect::<Vec<_>>();
        ok(json!({"sessions": sessions, "next_before": page.next_before}))
    })
    .await
}

async fn companion_session(
    State(client): State<Client>,
    Path(id): Path<String>,
    device: Option<Extension<devices::Session>>,
) -> Reply {
    dispatch(client, move |host| {
        devices::require_current(device)?;
        if !host.companion_monitor {
            return Err(ApiError::new(
                StatusCode::NOT_FOUND,
                "Companion 监控插件未启用",
            ));
        }
        let run = host.run(&id)?;
        ok(host.snapshot(&run, true))
    })
    .await
}

async fn companion_session_events(
    State(client): State<Client>,
    Path(id): Path<String>,
    device: Option<Extension<devices::Session>>,
) -> Reply {
    dispatch(client, move |host| {
        devices::require_current(device)?;
        if !host.companion_monitor {
            return Err(ApiError::new(
                StatusCode::NOT_FOUND,
                "Companion 监控插件未启用",
            ));
        }
        let run = host.run(&id)?;
        let activities = run
            .record
            .turn
            .activities
            .iter()
            .enumerate()
            .map(|(index, activity)| companion_activity_json(&id, index, activity))
            .collect::<Vec<_>>();
        ok(json!({"events": activities, "total": activities.len()}))
    })
    .await
}

async fn companion_alerts(
    State(client): State<Client>,
    Query(query): Query<CompanionSessionsQuery>,
    device: Option<Extension<devices::Session>>,
) -> Reply {
    if query.before.is_some_and(|before| before <= 0) {
        return Err(ApiError::bad("Companion 告警游标须为正整数"));
    }
    let reader = device.clone();
    let path = dispatch(client.clone(), move |host| {
        devices::require_current(reader)?;
        if !host.companion_monitor {
            return Err(ApiError::new(
                StatusCode::NOT_FOUND,
                "Companion 监控插件未启用",
            ));
        }
        Ok(host.path.clone())
    })
    .await?;
    let page = tokio::task::spawn_blocking(move || {
        History::open_read_only(&path)?.companion_sessions(query.before, 20)
    })
    .await
    .context("Companion 告警查询异常退出")??;
    dispatch(client, move |host| {
        devices::require_current(device)?;
        if !host.companion_monitor {
            return Err(ApiError::new(
                StatusCode::NOT_FOUND,
                "Companion 监控插件未启用",
            ));
        }
        let alerts = page
            .sessions
            .into_iter()
            .filter_map(|session| match session.status {
                RunStatus::Failed(error) => Some(json!({
                    "id": format!("{}:failed", session.run_id),
                    "session_id": session.run_id,
                    "kind": "run_failed",
                    "severity": "warning",
                    "title": "运行失败",
                    "description": error,
                })),
                RunStatus::WaitingInput => Some(json!({
                    "id": format!("{}:waiting", session.run_id),
                    "session_id": session.run_id,
                    "kind": "waiting_input",
                    "severity": "info",
                    "title": "等待补充信息",
                })),
                _ => None,
            })
            .filter(|alert| {
                !host
                    .companion_alerts
                    .contains(alert["id"].as_str().unwrap_or_default())
            })
            .collect::<Vec<_>>();
        ok(json!({"alerts": alerts, "next_before": page.next_before}))
    })
    .await
}

async fn companion_alert_ack(
    State(client): State<Client>,
    Path(id): Path<String>,
    device: Option<Extension<devices::Session>>,
) -> Reply {
    dispatch(client, move |host| {
        devices::require_current(device)?;
        if !host.companion_monitor {
            return Err(ApiError::new(
                StatusCode::NOT_FOUND,
                "Companion 监控插件未启用",
            ));
        }
        if !(1..=256).contains(&id.len()) || id.chars().any(char::is_control) {
            return Err(ApiError::bad("Companion 告警标识无效"));
        }
        let (run_id, kind) = id
            .rsplit_once(':')
            .ok_or_else(|| ApiError::bad("Companion 告警标识无效"))?;
        let run = host.run(run_id)?;
        let valid = match (kind, &run.record.turn.status) {
            ("failed", RunStatus::Failed(_)) | ("waiting", RunStatus::WaitingInput) => true,
            _ => false,
        };
        if !valid {
            return Err(ApiError::bad("Companion 告警已失效"));
        }
        host.companion_alerts.insert(id.clone());
        while host.companion_alerts.len() > 1024 {
            if let Some(old) = host.companion_alerts.iter().next().cloned() {
                host.companion_alerts.remove(&old);
            }
        }
        host.save_companion_alerts().map_err(ApiError::input)?;
        ok(json!({"id": id, "acknowledged": true}))
    })
    .await
}

fn companion_session_json(session: crate::store::CompanionSession) -> Value {
    json!({
        "id": session.run_id,
        "task_id": session.task_id,
        "title": session.title,
        "workflow": session.workflow,
        "model": session.model,
        "status": companion_status(&session.status),
        "started_at": session.started_at,
        "completed_at": session.completed_at,
        "duration_ms": session.duration_ms,
        "event_count": session.activity_count,
    })
}

fn companion_activity_json(id: &str, index: usize, activity: &run::Activity) -> Value {
    let mut event = json!({
        "id": format!("{id}:{index}"),
        "session_id": id,
        "index": index,
        "elapsed_ms": activity.elapsed_ms,
        "reply_offset": activity.reply_offset,
        "attachment_read": activity.attachment_read,
    });
    match &activity.kind {
        run::ActivityKind::Route {
            provider,
            model,
            status,
            latency_ms,
            failure,
        } => {
            event["type"] = json!("llm_request");
            event["provider"] = json!(provider);
            event["model"] = json!(model);
            event["status"] = json!(status);
            event["latency_ms"] = json!(latency_ms);
            event["failure"] = json!(failure);
        }
        run::ActivityKind::Tool { title, ok, preview } => {
            event["type"] = json!("tool_call");
            event["title"] = json!(title);
            event["ok"] = json!(ok);
            event["preview_kind"] = json!(preview.as_ref().map(companion_preview_kind));
        }
    }
    event
}

fn companion_preview_kind(preview: &run::ToolPreview) -> &'static str {
    match preview {
        run::ToolPreview::Text(_) => "text",
        run::ToolPreview::Image(_) => "image",
        run::ToolPreview::Artifact(_) => "artifact",
        run::ToolPreview::HistoryArtifact(_) => "history_artifact",
        run::ToolPreview::LibraryHits(_) => "library_hits",
        run::ToolPreview::MemoryHits(_) => "memory_hits",
        run::ToolPreview::ConversationHits(_) => "conversation_hits",
        run::ToolPreview::WebSnapshot { .. } => "web_snapshot",
    }
}

fn companion_status(status: &RunStatus) -> &'static str {
    match status {
        RunStatus::Queued => "queued",
        RunStatus::Running => "running",
        RunStatus::Complete => "complete",
        RunStatus::Stopped => "stopped",
        RunStatus::Failed(_) => "failed",
        RunStatus::WaitingInput => "waiting_input",
    }
}

fn metrics_to_json(metrics: &crate::store::RuntimeMetrics) -> Value {
    json!({
        "runs": {
            "total": metrics.total,
            "complete": metrics.complete,
            "failed": metrics.failed,
            "stopped": metrics.stopped,
            "waiting_input": metrics.waiting_input,
            "queued": metrics.queued,
            "running": metrics.running,
        },
        "duration_ms": {
            "samples": metrics.duration_samples,
            "average": metrics.average_duration_ms,
            "p95": metrics.p95_duration_ms,
        }
    })
}

async fn run_diagnostics(
    State(client): State<Client>,
    Path(id): Path<String>,
    Query(query): Query<plugins::run_diagnostics::Query>,
) -> Reply {
    if query.before == Some(0) {
        return Err(ApiError::bad("运行诊断游标须为正整数"));
    }
    dispatch(client, move |host| {
        if !host.run_diagnostics {
            return Err(ApiError::new(StatusCode::NOT_FOUND, "运行诊断插件未启用"));
        }
        let run = host.run(&id)?;
        let (turn, _, status) = host.run_view(&run);
        let mut report = plugins::run_diagnostics::report(turn, query);
        if let Some(route) = host
            .gateway
            .as_ref()
            .and_then(|gateway| plugins::run_diagnostics::home_route(gateway, &turn.model))
        {
            report["home_route"] = route;
        }
        report["run_id"] = json!(run.id);
        report["revision"] = json!(run.revision);
        report["status"] = json!(status);
        ok(report)
    })
    .await
}

async fn submit(
    State(client): State<Client>,
    device: Option<Extension<devices::Session>>,
    headers: HeaderMap,
    Json(request): Json<Submission>,
) -> Reply {
    let key = action_key(&headers)?;
    let creates_library = request.creates_library();
    validate_input(
        request.prompt.trim(),
        request.attachments.len(),
        if creates_library {
            MAX_LIBRARY_FILES
        } else {
            run::MAX_ATTACHMENTS
        },
    )?;
    if request.continues_office() && !request.attachments.is_empty() {
        return Err(ApiError::bad(office::CONTINUATION_ATTACHMENTS));
    }
    if device.is_some()
        && (request.photo_device_id.is_some() || request.recording_device_id.is_some())
    {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "须由家庭节点管理员授权手机采集工具",
        ));
    }
    if request.photo_device_id.is_some() && request.recording_device_id.is_some() {
        return Err(ApiError::bad("本次运行只能授权一种手机采集"));
    }
    let owner = device.as_ref().map(|session| session.id.clone());
    let mut files = BTreeMap::new();
    let digest = if request
        .attachments
        .iter()
        .any(|file| file.resource_id.is_some())
    {
        let Some(Extension(session)) = &device else {
            return Err(ApiError::new(
                StatusCode::FORBIDDEN,
                "共享文件须由获得授权的配对设备使用",
            ));
        };
        let digest = fingerprint(&("submit-shared-files", &session.id, &request))?;
        let resources = request
            .attachments
            .iter()
            .filter_map(|file| file.resource_id.as_ref().map(|id| (file, id)))
            .map(|(file, id)| {
                if file.name.is_some()
                    || file.text.is_some()
                    || file.data_base64.is_some()
                    || file.upload_id.is_some()
                {
                    return Err(ApiError::bad("resource_id 不能与其他附件字段同时使用"));
                }
                Ok(id.clone())
            })
            .collect::<ApiResult<BTreeSet<_>>>()?;
        if let Some(saved) = dispatch(client.clone(), {
            let key = key.clone();
            let session = session.clone();
            let resources = resources.clone();
            move |host| {
                session.require_current()?;
                if let Some(saved) = host.replay(&key, &digest)? {
                    return Ok(Some(saved));
                }
                if host.available().is_err() {
                    host.submission_will_queue(true)?;
                }
                for id in resources {
                    host.shared_file(&id, &session.id)?;
                }
                Ok(None)
            }
        })
        .await?
        {
            return ok(saved);
        }
        let mut remaining = if creates_library {
            MAX_LIBRARY_BYTES
        } else {
            usize::MAX
        };
        for id in resources {
            let file = resources::fetch(client.clone(), session.clone(), id.clone()).await?;
            remaining = remaining
                .checked_sub(file.file.storage_bytes())
                .ok_or_else(|| ApiError::bad("知识库导入的正文和预览超过 80 MiB"))?;
            files.insert(id, file);
        }
        digest
    } else if let Some(owner) = &owner
        && request.branch_attachments
    {
        fingerprint(&("submit-branch", owner, &request))?
    } else if let Some(owner) = &owner
        && request.consultation_model.is_some()
    {
        fingerprint(&("submit-device-consultation", owner, &request))?
    } else if let Some(owner) = &owner
        && request
            .attachments
            .iter()
            .any(|file| file.upload_id.is_some())
    {
        fingerprint(&("submit-device-upload", owner, &request))?
    } else {
        fingerprint(&("submit", &request))?
    };
    let (submission, device, files, owner, key) = dispatch(client.clone(), move |host| {
        devices::require_current(device.clone())?;
        if let Some(saved) = host.replay(&key, &digest)? {
            return Ok((
                SubmissionResult::Immediate(ok(saved)?),
                device,
                files,
                owner,
                key,
            ));
        }
        if let Some(Extension(session)) = &device {
            for (id, file) in &files {
                file.require_grant(host, id, &session.id)?;
            }
        }
        let prepared =
            host.prepare_submission(request, &key, &digest, &files, owner.as_deref(), true)?;
        Ok((prepared, device, files, owner, key))
    })
    .await?;
    let (job, consumed) = match submission {
        SubmissionResult::Immediate(reply) => return Ok(reply),
        SubmissionResult::NativeFile(job, consumed) => (job, consumed),
    };
    let (job, turn) = tokio::task::spawn_blocking(move || job.generate())
        .await
        .context("本机文件任务意外中止")??;
    dispatch(client, move |host| {
        devices::require_current(device.clone())?;
        if let Some(Extension(session)) = &device {
            for (id, file) in &files {
                file.require_grant(host, id, &session.id)?;
            }
        }
        host.finish_native_submission(job, turn, consumed, &key, &digest, owner.as_deref())
    })
    .await
}

async fn change_run(
    State(client): State<Client>,
    device: Option<Extension<devices::Session>>,
    Path((id, action)): Path<(String, Action)>,
    headers: HeaderMap,
) -> Reply {
    let key = action_key(&headers)?;
    let digest = fingerprint(&(action, &id))?;
    dispatch(client, move |host| {
        let paired = device.is_some();
        devices::require_current(device)?;
        if paired && matches!(action, Action::Retry | Action::Resume) {
            host.require_skill_operator(&id)?;
        }
        host.change(&id, action, &key, &digest)
    })
    .await
}

async fn answer_run(
    State(client): State<Client>,
    device: Option<Extension<devices::Session>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(answer): Json<run::UserAnswer>,
) -> Reply {
    let key = action_key(&headers)?;
    let digest = fingerprint(&("answer", &id, &answer))?;
    dispatch(client, move |host| {
        let paired = device.is_some();
        devices::require_current(device)?;
        if paired {
            host.require_skill_operator(&id)?;
        }
        host.answer(&id, &answer, &key, &digest)
    })
    .await
}

fn action_key(headers: &HeaderMap) -> ApiResult<String> {
    let mut keys = headers.get_all("idempotency-key").iter();
    keys.next()
        .and_then(|key| key.to_str().ok())
        .filter(|key| {
            (1..=128).contains(&key.len())
                && key
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
        })
        .filter(|_| keys.next().is_none())
        .map(str::to_owned)
        .ok_or_else(|| ApiError::bad("需要一个有效的 Idempotency-Key"))
}

fn fingerprint(value: &impl Serialize) -> ApiResult<[u8; 32]> {
    Ok(Sha256::digest(serde_json::to_vec(value).context("无法计算请求摘要")?).into())
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Submission {
    task_id: Option<String>,
    prompt: String,
    model: Option<String>,
    workflow: Option<String>,
    #[serde(default)]
    generic: bool,
    #[serde(default)]
    goal: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    branch_attachments: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    photo_device_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    recording_device_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    consultation_model: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    consultation_required: bool,
    #[serde(default)]
    attachments: Vec<InputFile>,
}

impl Submission {
    fn creates_library(&self) -> bool {
        !self.generic && self.workflow.is_none() && plugins::library_title(&self.prompt).is_some()
    }

    fn continues_office(&self) -> bool {
        !self.generic && office::continuation_instruction(&self.prompt).is_some()
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct InputFile {
    name: Option<String>,
    text: Option<String>,
    data_base64: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    upload_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    resource_id: Option<String>,
}

fn validate_input(prompt: &str, attachment_count: usize, attachment_limit: usize) -> ApiResult<()> {
    if prompt.is_empty() || prompt.len() > run::MAX_PROMPT || attachment_count > attachment_limit {
        return Err(ApiError::bad("需要有效的提问和附件数量"));
    }
    Ok(())
}

impl InputFile {
    fn attachment(self) -> ApiResult<Attachment> {
        let name = self
            .name
            .filter(|name| uploads::valid_name(name))
            .ok_or_else(|| ApiError::bad("附件需要有效的文件名"))?;
        let bytes = match (self.text, self.data_base64) {
            (Some(text), None) => text.into_bytes(),
            (None, Some(data)) if data.len() <= run::MAX_LOCAL_TEXT.div_ceil(3) * 4 => STANDARD
                .decode(data)
                .map_err(|_| ApiError::bad("附件的 Base64 编码无效"))?,
            (None, Some(_)) => return Err(ApiError::bad("附件超过本地处理预算")),
            _ => return Err(ApiError::bad("附件须提供 text 或 data_base64")),
        };
        Attachment::from_bytes(name, bytes).map_err(ApiError::input)
    }
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Action {
    Cancel,
    Resume,
    Retry,
    Regenerate,
    SelectReply,
}

enum SubmissionResult {
    Immediate((StatusCode, Json<Value>)),
    NativeFile(NativeFileJob, Vec<String>),
}

struct NativeFileJob {
    task: Option<i64>,
    kind: NativeFile,
    instruction: String,
    files: Vec<Attachment>,
    _slot: OwnedSemaphorePermit,
}

impl NativeFileJob {
    fn generate(self) -> ApiResult<(Self, run::Turn)> {
        let turn = self
            .kind
            .generate(&self.instruction, &self.files)
            .map_err(ApiError::input)?;
        Ok((self, turn))
    }
}

struct Host {
    started_at: Instant,
    history_backup: plugins::history_backup::State,
    _lock: rusqlite::Connection,
    history: History,
    path: PathBuf,
    root: PathBuf,
    lan_site: Option<lan::Site>,
    mesh_site: Option<relay::Site>,
    relay_site: Option<relay::Site>,
    relay_connections: Arc<AtomicUsize>,
    #[cfg(feature = "webrtc")]
    turn: Option<rtc::Turn>,
    gateway: Option<Gateway>,
    model_config: Option<ModelConfig>,
    paired_retrieval_consultation: Option<String>,
    workflows: Vec<Workflow>,
    intent: Option<IntentRouter>,
    filens: Option<Filens>,
    ocr: Option<Ocr>,
    transcriber: Option<media_transcription::Transcriber>,
    staged_uploads: BTreeMap<String, uploads::PendingUpload>,
    upload_sessions: uploads::Sessions,
    upload_readers: Arc<Semaphore>,
    file_shares: BTreeMap<String, resources::Share>,
    next_schedule_check: Option<Instant>,
    notifications: Option<plugins::notifications::Policy>,
    apns: Option<plugins::notifications::Apns>,
    fcm: Option<plugins::notifications::Fcm>,
    run_diagnostics: bool,
    prompt_guard: bool,
    node_history: Option<plugins::run_diagnostics::NodeHistory>,
    model_verification: bool,
    edge_audit: bool,
    artifact_library: bool,
    conversation_navigation: bool,
    skill_review_candidates: bool,
    reflection_review: bool,
    runtime_metrics: bool,
    companion_monitor: bool,
    context_cache: Option<plugins::context_cache::Cache>,
    companion_alerts: BTreeSet<String>,
    webhooks: Vec<plugins::webhook::Trigger>,
    #[cfg(feature = "desktop")]
    webhook_directory: Option<PathBuf>,
    hook_endpoints: Vec<webhooks::Endpoint>,
    plugin_reload: Arc<Semaphore>,
    workflow_inboxes: watch::Sender<Vec<inbox::Active>>,
    run_queue: Option<plugins::run_queue::Plugin>,
    system_contacts: bool,
    memory: bool,
    knowledge_plugin: Option<plugins::knowledge::Plugin>,
    knowledge_review_all: bool,
    library_query: Arc<Semaphore>,
    native_file: Arc<Semaphore>,
    job: Option<Job>,
    running_execution_id: Option<String>,
    pending_save: Option<Record>,
    device_sessions: BTreeMap<String, watch::Sender<()>>,
    workers: BTreeMap<String, execution::Worker>,
    retired_workers: BTreeMap<String, VecDeque<(String, Instant)>>,
    remote: Option<execution::Lease>,
    wake: Arc<Notify>,
    updates: watch::Sender<()>,
    notification_updates: watch::Sender<()>,
}

fn load_edge_plugins(root: &std::path::Path) -> plugins::Installed {
    let mut installed = plugins::load(&root.join("plugins"));
    installed
        .workflows
        .retain(|workflow| workflow.kind != plugins::WorkflowKind::LocalVideo);
    // ponytail: these manifests only depend on a workflow ID. Use the same lookup as submit.
    let missing = |id: &str| plugins::workflow_by_id(&installed.workflows, id).is_none();
    let errors = &mut installed.errors;
    installed.webhooks.retain(|trigger| {
        if trigger.enabled
            && let Some(id) = trigger.workflow.as_deref().filter(|id| missing(id))
        {
            errors.push(format!(
                "Webhook {} 引用的工作流「{id}」不可用",
                trigger.name
            ));
            return false;
        }
        true
    });
    installed.workflow_inboxes.retain(|inbox| {
        if let Some(id) = inbox.workflow.as_deref().filter(|id| missing(id)) {
            errors.push(format!(
                "收件箱 {} 引用的工作流「{id}」不可用",
                inbox.directory.display()
            ));
            return false;
        }
        true
    });
    installed
}

impl Host {
    fn open(root: PathBuf) -> Result<Self> {
        fs::create_dir_all(root.join("plugins"))?;
        let lock = History::execution_lock(&root.join("execution.sqlite3"))
            .context("当前数据目录已被其他实例占用")?;
        Self::open_locked(root, lock)
    }

    fn open_locked(root: PathBuf, lock: rusqlite::Connection) -> Result<Self> {
        let settings = Settings::load(&root, true)?;
        #[cfg(feature = "webrtc")]
        let turn = settings.turn.map(rtc::TurnConfig::load).transpose()?;
        let path = History::path(&root)?;
        let mut history = History::open(&path)?;
        history.prepare_edge()?;
        history.reset_edge_execution()?;
        let installed = load_edge_plugins(&root);
        let sweep_reviews = installed.knowledge_review_all
            && installed.scheduler
            && installed
                .knowledge
                .as_ref()
                .is_some_and(|plugin| plugin.options.review);
        if sweep_reviews {
            history.ensure_knowledge_review_sweep(crate::plugins::scheduler::now()?)?;
        } else {
            history.remove_knowledge_review_sweep()?;
        }
        for error in installed.errors {
            eprintln!("{error}");
        }
        let skill_review_candidates = installed.eval_comparison
            && installed.workflows.iter().any(|workflow| {
                workflow.id == "task-retrospective"
                    && workflow.conversation_search
                    && workflow.artifact_review
            });
        let companion_alerts = if installed.companion_monitor {
            load_companion_alerts(&root)?
        } else {
            BTreeSet::new()
        };
        let (_, model_config) = plugins::read_model_config(&root, &installed.models);
        let (model_config, gateway) = match model_config.and_then(|config| {
            let gateway = config.clone().map(Gateway::new).transpose()?;
            Ok((config, gateway))
        }) {
            Ok(models) => models,
            Err(error) => {
                eprintln!("模型配置不可用：{error:#}");
                (None, None)
            }
        };
        Ok(Self {
            started_at: Instant::now(),
            history_backup: plugins::history_backup::State::new(installed.history_backup),
            _lock: lock,
            history,
            path,
            root: root.clone(),
            lan_site: None,
            mesh_site: None,
            relay_site: None,
            relay_connections: Arc::default(),
            #[cfg(feature = "webrtc")]
            turn,
            gateway,
            model_config,
            paired_retrieval_consultation: settings.paired_retrieval_consultation,
            workflows: installed.workflows,
            intent: installed.intent,
            filens: installed.filens,
            ocr: installed.ocr,
            transcriber: installed.transcriber,
            staged_uploads: BTreeMap::new(),
            upload_sessions: BTreeMap::new(),
            upload_readers: Arc::new(Semaphore::new(2)),
            file_shares: BTreeMap::new(),
            next_schedule_check: installed.scheduler.then(Instant::now),
            notifications: installed.notifications,
            apns: installed.apns,
            fcm: installed.fcm,
            run_diagnostics: installed.run_diagnostics,
            prompt_guard: installed.prompt_guard,
            node_history: installed.node_history.then(Default::default),
            model_verification: installed.model_verification,
            edge_audit: installed.edge_audit,
            artifact_library: installed.artifact_library,
            conversation_navigation: installed.conversation_navigation,
            skill_review_candidates,
            reflection_review: installed.reflection_review,
            runtime_metrics: installed.runtime_metrics,
            companion_monitor: installed.companion_monitor,
            context_cache: installed.context_cache.then(|| {
                plugins::context_cache::Cache::open(&root, installed.context_cache_persistent)
            }),
            companion_alerts,
            webhooks: installed.webhooks,
            #[cfg(feature = "desktop")]
            webhook_directory: installed.webhook_directory,
            hook_endpoints: Vec::new(),
            plugin_reload: Arc::new(Semaphore::new(1)),
            workflow_inboxes: watch::Sender::new(
                installed
                    .workflow_inboxes
                    .into_iter()
                    .map(inbox::Active::new)
                    .collect(),
            ),
            run_queue: installed.run_queue,
            system_contacts: installed.system_contacts,
            memory: installed.memory,
            knowledge_plugin: installed.knowledge,
            knowledge_review_all: sweep_reviews,
            library_query: Arc::new(Semaphore::new(1)),
            native_file: Arc::new(Semaphore::new(1)),
            job: None,
            running_execution_id: None,
            pending_save: None,
            device_sessions: BTreeMap::new(),
            workers: BTreeMap::new(),
            retired_workers: BTreeMap::new(),
            remote: None,
            wake: Arc::new(Notify::new()),
            updates: watch::Sender::new(()),
            notification_updates: watch::Sender::new(()),
        })
    }

    fn record_audit(&mut self, action: EdgeAuditAction, device: Option<(&str, &str)>) {
        // ponytail: record after success so an audit write failure never prevents revocation.
        if self.edge_audit
            && let Err(error) = self.history.record_edge_audit(action, device)
        {
            eprintln!("无法保存设备授权历史：{error:#}");
        }
    }

    fn save_companion_alerts(&self) -> Result<()> {
        let state = CompanionAlertState {
            version: 1,
            ids: self.companion_alerts.clone(),
        };
        crate::store::atomic_write(
            &self.root.join(COMPANION_ALERTS_FILE),
            serde_json::to_vec(&state)?.as_slice(),
        )
    }

    async fn drive(mut self, mut commands: mpsc::Receiver<Command>) {
        if let Some(history) = &mut self.node_history {
            history.start(self.started_at);
        }
        let wake = Arc::clone(&self.wake);
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        loop {
            tokio::select! {
                command = commands.recv() => match command { Some(command) => command(&mut self), None => break },
                _ = wake.notified() => {
                    self.poll();
                    self.poll_queue();
                },
                _ = tick.tick() => {
                    self.staged_uploads.retain(|_, upload| !upload.expired());
                    uploads::prune_sessions(&mut self.upload_sessions);
                    self.file_shares.retain(|_, share| !share.expired());
                    if let Some(record) = &self.pending_save
                        && let Ok(notified) = self.history.save_job_update(record, self.notifications)
                    {
                        self.pending_save = None;
                        if notified {
                            self.notification_updates.send_replace(());
                        }
                        self.updates.send_replace(());
                    }
                    self.poll();
                    self.expire_worker();
                    self.poll_queue();
                    self.poll_schedules();
                    let _ = self.history_backup.poll(&self.path, true);
                }
            }
        }
        if let Some(job) = &self.job {
            job.abort();
        }
    }

    fn poll(&mut self) {
        let Some(mut job) = self.job.take() else {
            return;
        };
        let changed = match job.poll(&self.history, self.notifications) {
            Progress::Active { changed } => {
                self.job = Some(job);
                changed
            }
            Progress::Finished { notified } => {
                if self.next_schedule_check.is_some() {
                    self.next_schedule_check = Some(Instant::now());
                }
                if notified {
                    self.notification_updates.send_replace(());
                }
                true
            }
            Progress::Unsaved(error) => {
                eprintln!("边缘任务保存失败：{error:#}");
                self.pending_save = Some(job.record);
                true
            }
        };
        if changed {
            self.updates.send_replace(());
        }
    }

    fn poll_schedules(&mut self) {
        let Some(next) = self.next_schedule_check else {
            return;
        };
        if next > Instant::now() || self.pending_save.is_some() {
            return;
        }
        let idle = self.available().is_ok();
        let reviews = idle && self.knowledge_review_enabled();
        let delay = match scheduler::start_due(
            &mut self.history,
            &self.path,
            self.gateway.as_ref().filter(|_| idle),
            &self.workflows,
            self.notifications.is_some(),
            reviews,
        ) {
            Ok(scheduler::Due::Wait(delay)) => delay,
            Ok(scheduler::Due::Paused(error)) => {
                eprintln!("边缘计划已暂停：{error:#}");
                Duration::from_secs(1)
            }
            Ok(scheduler::Due::Reminder { .. }) => {
                self.notification_updates.send_replace(());
                self.updates.send_replace(());
                Duration::from_secs(1)
            }
            Ok(scheduler::Due::Started(started)) => {
                let scheduler::ScheduledRun {
                    task,
                    record,
                    run,
                    checkpoint,
                } = *started;
                self.start(task, record, run, checkpoint);
                Duration::from_secs(1)
            }
            Ok(scheduler::Due::KnowledgeReview {
                task,
                record,
                review,
            }) => {
                self.start_scheduled_knowledge_review(task, record, review);
                self.updates.send_replace(());
                Duration::from_secs(1)
            }
            Err(error) => {
                eprintln!("检查边缘计划失败：{error:#}");
                Duration::from_secs(15)
            }
        };
        self.next_schedule_check = Some(Instant::now() + delay);
    }

    fn task_ref(&self, id: &str) -> ApiResult<EdgeTask> {
        self.history.edge_task(id)?.ok_or_else(ApiError::missing)
    }

    fn run(&self, id: &str) -> ApiResult<EdgeRun> {
        self.history.edge_run(id)?.ok_or_else(ApiError::missing)
    }

    fn can_branch(&self, run: &EdgeRun) -> bool {
        self.conversation_navigation
            && self
                .pending_save
                .as_ref()
                .is_none_or(|record| record.id != run.record.id)
            && matches!(
                run.record.turn.status,
                RunStatus::Complete | RunStatus::Stopped | RunStatus::Failed(_)
            )
    }

    fn list(
        &self,
        cursor: Option<String>,
        library_only: bool,
        archived: Option<bool>,
        pinned: Option<bool>,
        pinned_first: bool,
    ) -> Reply {
        task_list_page(
            &self.history,
            cursor,
            library_only,
            archived,
            pinned,
            pinned_first,
            None,
        )
    }

    fn task(&self, id: &str, cursor: Cursor) -> Reply {
        let sync = cursor
            .before
            .is_none()
            .then(|| self.history.edge_sync_cursor())
            .transpose()?;
        let task = self.task_ref(id)?;
        let before = if let Some(before) = cursor.before {
            let run = self.run(&before)?;
            if run.task != task.row {
                return Err(ApiError::missing());
            }
            Some(run.record.id)
        } else {
            None
        };
        let mut runs = self.history.edge_runs(task.row, before, PAGE + 1)?;
        let next = page(&mut runs, |run| &run.id);
        let runs: Vec<_> = runs.iter().map(|run| self.snapshot(run, false)).collect();
        let mut response = json!({
            "task": task,
            "runs": runs,
            "next_before": next,
            "editable": true,
            "conversation_outline": self.conversation_navigation,
            "library_site_export": task.in_library && self.library_enabled(),
        });
        if let Some(sync) = sync {
            response["sync_cursor"] = serde_json::to_value(sync).context("无法编码会话游标")?;
            if self.conversation_navigation
                && let Some(source) = self.history.pending_branch_source(task.row)?
            {
                response["branch_draft"] = json!({
                    "prompt": source.turn.prompt, "workflow": source.turn.workflow_id,
                    "attachments": source.turn.attachments
                });
            }
        }
        ok(response)
    }

    fn run_view<'a>(&'a self, run: &'a EdgeRun) -> (&'a run::Turn, bool, &'static str) {
        let live = self
            .job
            .as_ref()
            .filter(|job| job.record.id == run.record.id);
        let turn = &live.map_or(&run.record, |job| &job.record).turn;
        let status = self.run_status(&run.id, &turn.status, live.is_some());
        (turn, live.is_some(), status)
    }

    fn automation_run_json(&self, run: &crate::store::AutomationRun, saved_only: bool) -> Value {
        let status = |turn, id: &str, saved: &RunStatus| {
            let live = self.job.as_ref().filter(|job| job.record.id == turn);
            let status = if saved_only {
                saved
            } else {
                live.map_or(saved, |job| &job.record.turn.status)
            };
            self.run_status(id, status, live.is_some())
        };
        let mut entry = json!({
            "run_id": run.run_id,
            "task_id": run.task_id,
            "accepted_at": run.accepted_at,
            "status": status(run.turn, &run.run_id, &run.status),
        });
        if run.sample {
            entry["source"] = json!("sample");
        }
        if let Some(retry) = &run.latest_retry
            && let Some(id) = &retry.run_id
        {
            entry["latest_retry"] = json!({
                "run_id": id,
                "status": status(retry.turn, id, &retry.status),
            });
        }
        entry
    }

    fn run_status(&self, id: &str, status: &RunStatus, live: bool) -> &'static str {
        match status {
            RunStatus::Running if live || self.running_remotely(id) => "running",
            RunStatus::Running => "interrupted",
            RunStatus::Queued => "queued",
            RunStatus::Complete => "complete",
            RunStatus::Stopped => "stopped",
            RunStatus::Failed(_) => "failed",
            RunStatus::WaitingInput => "waiting_input",
        }
    }

    fn snapshot(&self, run: &EdgeRun, detail: bool) -> Value {
        let (turn, live, status) = self.run_view(run);
        let error = match &turn.status {
            RunStatus::Failed(reason) => Some(reason),
            _ => None,
        };
        let mut reply = json!({"id": run.id, "task_id": run.task_id, "status": status, "error": error, "prompt": turn.prompt, "model": turn.model, "workflow": turn.workflow_id, "revision": run.revision});
        if let Some(executor) = self.worker_view(&run.id) {
            reply["executor"] = executor;
        } else if live {
            reply["executor"] = json!({"device_id":"home"});
        }
        if !detail {
            let committed = turn
                .reply
                .get(..turn.committed_reply_len())
                .unwrap_or_default();
            if !committed.is_empty() {
                let mut chars = committed.chars();
                let mut preview: String = chars.by_ref().take(1800).collect();
                if !chars.as_str().is_empty() {
                    preview.push('…');
                }
                reply["reply_preview"] = json!(preview);
            }
        }
        if detail {
            if status == "queued"
                && let Ok(Some(position)) = self.history.edge_queue_position(run.record.id)
            {
                reply["queue_wait"] = json!(QueueWait {
                    position,
                    blocked: self.queue_block()
                });
            }
            self.reply_version_controls(run, &mut reply, status);
            if self.can_branch(run) {
                reply["branch_available"] = json!(true);
            }
            if self.run_diagnostics {
                reply["diagnostics_available"] = json!(true);
                if turn
                    .workflow_id
                    .as_deref()
                    .is_some_and(plugins::valid_plugin_id)
                {
                    reply["workflow_run_history"] = json!(true);
                }
            }
            if let Some(execution_id) = self.active_execution_id(run) {
                reply["execution_id"] = json!(execution_id);
            }
            let checkpoint = turn.checkpoint.as_ref();
            let persistence_pending = self
                .pending_save
                .as_ref()
                .is_some_and(|record| record.id == run.record.id);
            if matches!(status, "interrupted" | "stopped" | "failed")
                && !persistence_pending
                && (!matches!(turn.reply_version, Some(run::ReplyVersion::Alternative(_)))
                    || self
                        .history
                        .latest_reply_original(run.task, &run.record)
                        .is_ok_and(|group| group.is_some()))
                && self
                    .gateway
                    .as_ref()
                    .is_some_and(|gateway| gateway.routes().contains_key(&turn.model))
            {
                reply["retry_available"] = json!(true);
            }
            if let Some(plugin) = &self.knowledge_plugin
                && !persistence_pending
                && status == "complete"
                && crate::store::knowledge::can_promote(turn, plugin.options.archive_answers)
            {
                reply["knowledge_available"] = json!(true);
            }
            if !persistence_pending
                && status == "complete"
                && turn
                    .workflow_id
                    .as_deref()
                    .is_some_and(|id| self.memory_scope(id))
                && !turn.reply.trim().is_empty()
            {
                reply["memory_available"] = json!(true);
            }
            let generation = checkpoint
                .and_then(run::Checkpoint::pending_generation)
                .or_else(|| {
                    self.gateway
                        .as_ref()
                        .and_then(|gateway| gateway.generation(&turn.model))
                });
            if let Some(kind) = generation {
                let (capability, resume) = match kind {
                    Generation::Image => ("image_generation", "image_resume"),
                    Generation::Video => ("video_generation", "video_resume"),
                };
                reply[capability] = json!(true);
                reply[resume] = json!(
                    !persistence_pending
                        && matches!(status, "interrupted" | "stopped" | "failed")
                        && checkpoint.is_some_and(|checkpoint| checkpoint.resume_budget().is_ok())
                );
            }
            if let Some(question) = turn.question() {
                let mut view = json!({"id":question.id, "text":question.text});
                if !question.options.is_empty() {
                    view["options"] = json!(question.options);
                    view["multi_select"] = json!(question.multi_select);
                }
                if !question.plan.is_empty() {
                    view["plan"] = json!(question.plan);
                }
                if !question.fields.is_empty() {
                    view["fields"] = json!(question.fields);
                }
                if let Some(numbers) = &question.review_artifacts {
                    view["review_artifacts"] = json!(numbers);
                }
                reply["question"] = view;
            }
            if !turn.approved_artifacts().is_empty() {
                reply["approved_artifacts"] = json!(turn.approved_artifacts());
            }
            if turn.has_artifact_review() {
                reply["artifact_review"] = json!(true);
            }
            let split = turn.committed_reply_len();
            reply["reply"] = json!(turn.reply.get(..split).unwrap_or_default());
            reply["draft"] = json!(
                turn.reply
                    .get(split..)
                    .filter(|text| !text.is_empty())
                    .unwrap_or(&turn.interrupted_reply)
            );
            reply["attachments"] = json!(turn.attachments);
            if !turn.images.is_empty() {
                reply["image_attachments"] = json!(
                    turn.images
                        .iter()
                        .map(|index| index + 1)
                        .collect::<Vec<_>>()
                );
            }
            if !turn.documents.is_empty()
                && let Ok(formats) = self.history.document_preview_formats(run.record.id)
            {
                reply["document_attachments"] = Value::Array(
                    formats
                        .into_iter()
                        .filter_map(|(index, format)| {
                            let index = usize::try_from(index).ok()?;
                            turn.documents
                                .contains(&index)
                                .then(|| json!({"number": index + 1, "format": format}))
                        })
                        .collect(),
                );
            }
            if let Some(pack) = turn.project_context() {
                reply["project_context"] = pack.metadata();
            }
            let mut activities = json!(turn.activities);
            for (rows, _) in run::tool_groups(&turn.activities) {
                let first = rows.start;
                if turn.activities[first].is_successful_read() {
                    for index in rows {
                        if matches!(turn.activities[index].kind, run::ActivityKind::Tool { .. }) {
                            activities[index]["read_group_start"] = json!(first);
                        }
                    }
                }
            }
            reply["activities"] = activities;
            reply["artifacts"] = Value::Array(
                turn.artifacts
                    .iter()
                    .map(|artifact| {
                        if let Some(table) = plugins::interactive_table::Table::from_artifact(artifact) {
                            json!({"name": artifact.name, "content": artifact.content, "table": table})
                        } else if artifact.pdf().is_some() {
                            json!({"name": artifact.name, "content": artifact.content, "document": "pdf"})
                        } else if plugins::software::saved_shared_project(&artifact.name, &artifact.content) {
                            json!({"name": artifact.name, "content": artifact.content, "shared_project": true})
                        } else if lut::file_content(artifact).is_some()
                            || calendar_event::file_content(artifact).is_some()
                            || plugins::cad_plate::file_content(artifact).is_some()
                            || plugins::pcb_board::file_content(artifact).is_some()
                            || plugins::library_site::file_title(artifact).is_some()
                        {
                            json!({"name": artifact.name})
                        } else {
                            json!(artifact)
                        }
                    })
                    .collect(),
            );
            reply["pending_step"] = json!(
                turn.checkpoint
                    .as_ref()
                    .and_then(run::Checkpoint::pending_step)
            );
            reply["persistence_pending"] = json!(persistence_pending);
        }
        reply
    }

    fn replay(&self, key: &str, digest: &[u8]) -> ApiResult<Option<Value>> {
        let Some((previous, id)) = self.history.edge_replay(key)? else {
            return Ok(None);
        };
        if previous != digest {
            return Err(ApiError::conflict("同一个 Idempotency-Key 已用于其他请求"));
        }
        let id = id.ok_or_else(ApiError::missing)?;
        Ok(Some(self.snapshot(&self.run(&id)?, true)))
    }

    fn execution_state(&self) -> NodeExecution {
        if self.pending_save.is_some() {
            NodeExecution::PendingSave
        } else if self.job.is_some()
            || self.worker_busy()
            || self.native_file.available_permits() == 0
        {
            NodeExecution::Running
        } else {
            NodeExecution::Idle
        }
    }

    fn available(&self) -> ApiResult<()> {
        match self.execution_state() {
            NodeExecution::Idle => Ok(()),
            NodeExecution::Running => Err(ApiError::conflict("边缘端正在执行另一条任务")),
            NodeExecution::PendingSave => Err(ApiError::conflict("上一条任务记录等待保存")),
        }
    }

    fn paired_retrieval_consultation(&self) -> Option<&str> {
        let alias = self.paired_retrieval_consultation.as_deref()?;
        let gateway = self.gateway.as_ref()?;
        (gateway.can_chat_text(alias)
            && run::default_retrieval_model(gateway, Some(alias)).is_some())
        .then_some(alias)
    }

    fn gateway(&self) -> ApiResult<&Gateway> {
        self.gateway
            .as_ref()
            .ok_or_else(|| ApiError::conflict("请先配置边缘端的模型路由"))
    }

    fn start(&mut self, task: i64, record: Record, run: Run, checkpoint: run::Checkpoint) {
        let wake = Arc::clone(&self.wake);
        self.running_execution_id = devices::secret().ok();
        self.job = Some(Job::spawn(
            &Handle::current(),
            task,
            record,
            run,
            checkpoint,
            move || wake.notify_one(),
        ));
    }

    fn start_scheduled_knowledge_review(
        &mut self,
        task: i64,
        record: Record,
        review: run::knowledge_review::Review,
    ) {
        let wake = Arc::clone(&self.wake);
        self.running_execution_id = devices::secret().ok();
        self.job = Some(Job::spawn_knowledge_review(
            &Handle::current(),
            task,
            record,
            review,
            move || wake.notify_one(),
        ));
    }

    fn resolve_attachment(
        &self,
        file: InputFile,
        owner: Option<&str>,
        library: bool,
    ) -> ApiResult<(Attachment, Option<String>)> {
        if file.resource_id.is_some() {
            return Err(ApiError::bad("共享文件可在提交任务时取用"));
        }
        let Some(id) = file.upload_id else {
            return Ok((file.attachment()?, None));
        };
        if file.name.is_some() || file.text.is_some() || file.data_base64.is_some() {
            return Err(ApiError::bad("upload_id 不能与内联附件字段同时使用"));
        }
        let upload = self
            .staged_uploads
            .get(&id)
            .filter(|upload| upload.owner.as_deref() == owner && !upload.expired())
            .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "文档暂存已失效，请重新上传"))?;
        if upload.library && !library {
            return Err(ApiError::bad("此附件须用于创建知识库"));
        }
        Ok((upload.attachment.clone(), Some(id)))
    }

    fn native_original_uploads(&self) -> impl Iterator<Item = run::DocumentFormat> + '_ {
        [
            plugins::WorkflowKind::WordReplace,
            plugins::WorkflowKind::ExcelEdit,
        ]
        .into_iter()
        .filter(|kind| self.workflows.iter().any(|workflow| workflow.kind == *kind))
        .filter_map(plugins::WorkflowKind::original_format)
        .filter(|format| {
            self.filens.as_ref().is_none_or(|filens| {
                !filens
                    .edge_formats()
                    .any(|extension| extension == format.extension())
            })
        })
    }

    fn submit(
        &mut self,
        request: Submission,
        key: &str,
        digest: &[u8],
        files: BTreeMap<String, resources::Received>,
        owner: Option<&str>,
        allow_queue: bool,
    ) -> Reply {
        match self.prepare_submission(request, key, digest, &files, owner, allow_queue)? {
            SubmissionResult::Immediate(reply) => Ok(reply),
            SubmissionResult::NativeFile(work, consumed) => {
                if matches!(&work.kind, NativeFile::Slideshow(..)) {
                    return Err(ApiError::bad("请从任务输入区提交视频合成指令和本轮图片"));
                }
                let (work, turn) = work.generate()?;
                self.finish_native_submission(work, turn, consumed, key, digest, owner)
            }
        }
    }

    fn prepare_submission(
        &mut self,
        request: Submission,
        key: &str,
        digest: &[u8],
        files: &BTreeMap<String, resources::Received>,
        owner: Option<&str>,
        allow_queue: bool,
    ) -> ApiResult<SubmissionResult> {
        if owner.is_some()
            && (request.consultation_model.is_some() || request.consultation_required)
            && (request.generic
                || !request
                    .workflow
                    .as_deref()
                    .is_some_and(|id| id.starts_with("retrieval:"))
                || !self
                    .paired_retrieval_consultation()
                    .is_some_and(|alias| request.consultation_model.as_deref() == Some(alias)))
        {
            return Err(ApiError::new(
                StatusCode::FORBIDDEN,
                "配对设备只能在检索任务中使用家庭节点已授权的协作模型",
            ));
        }
        let queue_enabled = allow_queue && self.run_queue.is_some();
        if !queue_enabled {
            self.available()?;
        }
        let creates_library = request.creates_library();
        let continues_office = request.continues_office();
        if continues_office && !request.attachments.is_empty() {
            return Err(ApiError::bad(office::CONTINUATION_ATTACHMENTS));
        }
        let prompt = request.prompt.trim();
        if !request.generic
            && request.workflow.is_none()
            && plugins::local_video::direct_request(prompt)
        {
            return Err(ApiError::bad(LOCAL_VIDEO_REQUIRED));
        }
        let task = request
            .task_id
            .as_deref()
            .map(|id| self.task_ref(id).map(|task| task.row))
            .transpose()?;
        let workflow = match (request.generic, request.workflow.as_deref()) {
            (true, Some(_)) => return Err(ApiError::bad("通用任务与指定工作流只能选择一种")),
            (false, Some(id)) => Some(
                plugins::workflow_by_id(&self.workflows, id)
                    .ok_or_else(|| ApiError::bad("未知的工作流或检索来源"))?,
            ),
            (_, None) => plugins::workflow_command(&self.workflows, prompt, |item| &item.commands)
                .map_err(ApiError::input)?
                .cloned(),
        };
        let mut consumed = Vec::new();
        let mut attachments = if request.branch_attachments {
            if !self.conversation_navigation || creates_library {
                return Err(ApiError::bad("本次请求无法带入分支原附件"));
            }
            let task = task.ok_or_else(|| ApiError::bad("原附件只能用于对应的分支任务"))?;
            let source = self
                .history
                .pending_branch_source(task)?
                .ok_or_else(|| ApiError::conflict("分支已提交或无法找到原附件"))?;
            self.history.attachments(&source)?
        } else {
            Vec::new()
        };
        attachments.extend(
            request
                .attachments
                .into_iter()
                .map(|file| {
                    if let Some(id) = &file.resource_id {
                        return files
                            .get(id)
                            .map(|resource| resource.file.clone())
                            .ok_or_else(|| ApiError::bad("共享文件尚未读取"));
                    }
                    let (attachment, upload_id) =
                        self.resolve_attachment(file, owner, creates_library)?;
                    if let Some(id) = upload_id {
                        consumed.push(id);
                    }
                    Ok(attachment)
                })
                .collect::<ApiResult<Vec<_>>>()?,
        );
        if request.branch_attachments {
            validate_input(prompt, attachments.len(), run::MAX_ATTACHMENTS)?;
            if continues_office && !attachments.is_empty() {
                return Err(ApiError::bad(office::CONTINUATION_ATTACHMENTS));
            }
        }
        let workflow = if workflow.is_none() && !request.generic {
            plugins::automatic_match(&self.workflows, prompt, &attachments)
                .map_err(ApiError::input)?
                .cloned()
        } else {
            workflow
        };
        let native = if continues_office {
            let (kind, previous) = office::continue_previous(
                &self.history,
                task,
                &self.workflows,
                workflow.as_ref(),
                prompt,
            )
            .map_err(ApiError::input)?;
            attachments.push(previous);
            Some(kind)
        } else {
            workflow
                .as_ref()
                .and_then(|workflow| NativeFile::for_instruction(workflow, prompt))
        };
        let queued =
            queue_enabled && self.submission_will_queue(native.is_none() && !creates_library)?;
        if pdf_forms::direct_instruction(prompt).is_some() && native.is_none() {
            return Err(ApiError::bad("请选择已启用的「填写 PDF 表单」工作流"));
        }
        if !request.generic
            && plugins::video::slideshow_instruction(prompt).is_some()
            && native.is_none()
        {
            return Err(ApiError::bad("请选择已启用的「合成本机视频」工作流"));
        }
        if let Some(kind) = native {
            if request.goal
                || request.photo_device_id.is_some()
                || request.recording_device_id.is_some()
                || request.consultation_required
                || request.consultation_model.is_some()
            {
                return Err(ApiError::bad(format!(
                    "请单独提交{}的文字请求",
                    kind.label()
                )));
            }
            if kind.runs_in_background() {
                let work = self.prepare_native_file(task, kind, request.prompt, attachments)?;
                return Ok(SubmissionResult::NativeFile(work, consumed));
            }
            let run =
                self.create_native_file(task, kind, &request.prompt, &attachments, key, digest)?;
            self.consume_uploads(consumed);
            return Ok(SubmissionResult::Immediate((
                StatusCode::ACCEPTED,
                Json(self.snapshot(&run, true)),
            )));
        }
        if creates_library {
            if request.goal
                || request.photo_device_id.is_some()
                || request.recording_device_id.is_some()
                || request.consultation_required
                || request.consultation_model.is_some()
            {
                return Err(ApiError::bad("创建知识库直接使用本轮附件"));
            }
            let run = self.create_library(prompt, &attachments, key, digest)?;
            self.consume_uploads(consumed);
            return Ok(SubmissionResult::Immediate((
                StatusCode::ACCEPTED,
                Json(self.snapshot(&run, true)),
            )));
        }
        if let Some(issue) = workflow
            .as_ref()
            .and_then(|item| item.kind.attachment_issue(&attachments))
        {
            return Err(ApiError::bad(issue));
        }
        let gateway = self.gateway()?;
        let generation = workflow.as_ref().and_then(Workflow::generation);
        let model = match request.model.as_deref() {
            Some(alias) if gateway.routes().contains_key(alias) => alias,
            Some(_) => return Err(ApiError::bad("未知的模型别名")),
            None if generation.is_some() => gateway
                .routes()
                .keys()
                .find(|alias| {
                    run::task_route_matches(gateway, alias, generation, !attachments.is_empty())
                })
                .map(String::as_str)
                .ok_or_else(|| ApiError::bad("请先配置与当前输入匹配的生成模型"))?,
            None if workflow.as_ref().is_some_and(Workflow::retrieval_only) => {
                run::default_retrieval_model(gateway, request.consultation_model.as_deref())
                    .ok_or_else(|| ApiError::bad("请先配置仅检索使用的本机编排模型"))?
            }
            None => gateway.default_route(),
        };
        if request.goal && !workflow.as_ref().is_some_and(Workflow::compares_quotes) {
            return Err(ApiError::bad("Goal Mode 需要对比报价工作流"));
        }
        let previous = task
            .filter(|_| !queued)
            .map(|task| self.history.browse_turns(task).map(|(records, _)| records))
            .transpose()?
            .unwrap_or_default();
        let run = Run {
            gateway: gateway.clone(),
            model: model.into(),
            prompt: prompt.into(),
            context: run::context(previous.iter(), workflow.as_ref(), gateway, model),
            workflow,
            attachments,
            history_path: Some(self.path.clone()),
        };
        let capture = request
            .photo_device_id
            .map(|target| (CaptureKind::Photo, target))
            .or_else(|| {
                request
                    .recording_device_id
                    .map(|target| (CaptureKind::Recording, target))
            });
        let options = run::RunOptions {
            goal: request.goal,
            capture,
            consultation: request.consultation_model,
            consultation_required: request.consultation_required,
            allow_skill_operations: owner.is_none(),
            alternative_of: None,
        };
        let record = if queued {
            self.enqueue_run(task, run, options, key, digest, owner)?
        } else {
            self.begin_run(task, run, None, options, key, digest)?
        };
        self.consume_uploads(consumed);
        Ok(SubmissionResult::Immediate((
            StatusCode::ACCEPTED,
            Json(self.snapshot(&record, true)),
        )))
    }

    fn consume_uploads(&mut self, consumed: Vec<String>) {
        for id in consumed {
            self.staged_uploads.remove(&id);
            self.upload_sessions.remove(&id);
        }
    }

    fn create_native_file(
        &mut self,
        task: Option<i64>,
        kind: NativeFile,
        instruction: &str,
        files: &[Attachment],
        key: &str,
        digest: &[u8],
    ) -> ApiResult<EdgeRun> {
        self.available()?;
        validate_input(instruction, files.len(), run::MAX_ATTACHMENTS)?;
        let turn = kind.generate(instruction, files).map_err(ApiError::input)?;
        self.save_native_file(task, turn, files, key, digest)
    }

    fn prepare_native_file(
        &self,
        task: Option<i64>,
        kind: NativeFile,
        instruction: String,
        files: Vec<Attachment>,
    ) -> ApiResult<NativeFileJob> {
        self.available()?;
        validate_input(&instruction, files.len(), run::MAX_ATTACHMENTS)?;
        let slot = self
            .native_file
            .clone()
            .try_acquire_owned()
            .map_err(|_| ApiError::conflict("边缘端正在执行另一条任务"))?;
        Ok(NativeFileJob {
            task,
            kind,
            instruction,
            files,
            _slot: slot,
        })
    }

    fn finish_native_submission(
        &mut self,
        job: NativeFileJob,
        turn: run::Turn,
        consumed: Vec<String>,
        key: &str,
        digest: &[u8],
        owner: Option<&str>,
    ) -> Reply {
        if let Some(saved) = self.replay(key, digest)? {
            return ok(saved);
        }
        for id in &consumed {
            if !self
                .staged_uploads
                .get(id)
                .is_some_and(|upload| upload.owner.as_deref() == owner && !upload.expired())
            {
                return Err(ApiError::new(
                    StatusCode::NOT_FOUND,
                    "文档暂存已失效，请重新上传",
                ));
            }
        }
        let run = self.save_native_file(job.task, turn, &job.files, key, digest)?;
        self.consume_uploads(consumed);
        Ok((StatusCode::ACCEPTED, Json(self.snapshot(&run, true))))
    }

    fn save_native_file(
        &mut self,
        task: Option<i64>,
        turn: run::Turn,
        files: &[Attachment],
        key: &str,
        digest: &[u8],
    ) -> ApiResult<EdgeRun> {
        let run = self.history.begin_edge(task, turn, files, key, digest)?;
        self.updates.send_replace(());
        Ok(run)
    }

    fn begin_run(
        &mut self,
        task: Option<i64>,
        run: Run,
        retry_of: Option<i64>,
        options: run::RunOptions,
        key: &str,
        digest: &[u8],
    ) -> ApiResult<EdgeRun> {
        let options_alternative = options.alternative_of;
        let checkpoint = self.initial_checkpoint(&run, retry_of, options)?;
        let mut pending = run.pending_turn(retry_of, &checkpoint);
        pending.reply_version = options_alternative.map(run::ReplyVersion::Alternative);
        let record = self
            .history
            .begin_edge(task, pending, &run.attachments, key, digest)?;
        self.start(record.task, record.record.clone(), run, checkpoint);
        Ok(record)
    }

    fn initial_checkpoint(
        &self,
        run: &Run,
        retry_of: Option<i64>,
        options: run::RunOptions,
    ) -> ApiResult<run::Checkpoint> {
        let mut checkpoint = run.checkpoint(options.goal).map_err(ApiError::input)?;
        checkpoint.alternative_reply = options.alternative_of.is_some();
        if options.allow_skill_operations {
            run.authorize_skill_operations(&mut checkpoint);
        }
        run.authorize_consultation(
            &mut checkpoint,
            options.consultation,
            options.consultation_required,
        )
        .map_err(ApiError::input)?;
        if let Some(turn) = retry_of {
            checkpoint.inherit_phone_photo(self.history.turn(turn)?.turn.checkpoint.as_ref());
        }
        if let Some((kind, target)) = options.capture {
            if !run.allows_phone_capture(kind) {
                return Err(ApiError::bad(match kind {
                    CaptureKind::Photo => "拍照工具需要支持图片的对话路由和可用附件名额",
                    CaptureKind::Recording => "录音工具需要对话路由和可用附件名额",
                }));
            }
            if kind == CaptureKind::Recording && self.transcriber.is_none() {
                return Err(ApiError::bad("家庭节点需要配置本机音频转录"));
            }
            if !self
                .history
                .edge_devices()?
                .iter()
                .any(|device| device.id == target)
            {
                return Err(ApiError::bad("采集设备已取消配对"));
            }
            checkpoint.authorize_capture(target, kind);
        }
        Ok(checkpoint)
    }

    fn require_skill_operator(&self, id: &str) -> ApiResult<()> {
        if self
            .run(id)?
            .record
            .turn
            .checkpoint
            .as_ref()
            .is_some_and(|saved| saved.allow_skill_operations)
        {
            return Err(ApiError::new(
                StatusCode::FORBIDDEN,
                "须由本机管理员继续使用 Skill 预制操作",
            ));
        }
        Ok(())
    }

    fn change(&mut self, id: &str, action: Action, key: &str, digest: &[u8]) -> Reply {
        if let Some(saved) = self.replay(key, digest)? {
            return ok(saved);
        }
        let mut stored = self.run(id)?;
        let live = self
            .job
            .as_ref()
            .filter(|job| job.record.id == stored.record.id);
        let local_running = live.is_some();
        if self
            .pending_save
            .as_ref()
            .is_some_and(|record| record.id == stored.record.id)
        {
            return Err(ApiError::conflict("任务记录等待保存"));
        }
        match action {
            Action::Regenerate => {
                let run = self.regenerate_reply(&stored, key, digest)?;
                return Ok((StatusCode::ACCEPTED, Json(self.snapshot(&run, true))));
            }
            Action::SelectReply => {
                self.adopt_reply(&stored, key, digest)?;
                return ok(self.snapshot(&self.run(id)?, true));
            }
            Action::Retry => {
                let run = self.retry_run(&stored, key, digest)?;
                return Ok((StatusCode::ACCEPTED, Json(self.snapshot(&run, true))));
            }
            Action::Cancel
                if matches!(
                    stored.record.turn.status,
                    RunStatus::Queued | RunStatus::Running | RunStatus::WaitingInput
                ) =>
            {
                if let Some(job) = live {
                    stored.record.clone_from(&job.record);
                }
                if matches!(stored.record.turn.status, RunStatus::Queued) {
                    stored.record.turn.checkpoint = None;
                }
                stored.record.turn.retain_interrupted_reply();
                stored.record.turn.status = RunStatus::Stopped;
                self.history
                    .accept_edge_action(key, digest, id, Some(&stored.record))?;
                self.forget_worker_run(id);
                if local_running && let Some(job) = self.job.take() {
                    job.abort();
                    if self.next_schedule_check.is_some() {
                        self.next_schedule_check = Some(Instant::now());
                    }
                }
                self.updates.send_replace(());
            }
            Action::Resume
                if !local_running
                    && !self.running_remotely(id)
                    && !matches!(stored.record.turn.status, RunStatus::Complete) =>
            {
                self.require_no_capture(id)?;
                self.continue_run(&mut stored, None, key, digest)?;
            }
            _ => self.history.accept_edge_action(key, digest, id, None)?,
        }
        ok(self.snapshot(&self.run(id)?, true))
    }

    fn retry_run(&mut self, stored: &EdgeRun, key: &str, digest: &[u8]) -> ApiResult<EdgeRun> {
        self.require_no_capture(&stored.id)?;
        self.available()?;
        if matches!(
            stored.record.turn.reply_version,
            Some(run::ReplyVersion::Alternative(_))
        ) && self
            .history
            .latest_reply_original(stored.task, &stored.record)?
            .is_none()
        {
            return Err(ApiError::conflict("只能重新回答最近一轮提问"));
        }
        if matches!(
            stored.record.turn.status,
            RunStatus::Queued | RunStatus::Complete | RunStatus::WaitingInput
        ) {
            return Err(ApiError::conflict("只有失败、停止或中断的任务可以重新运行"));
        }
        let run = self.saved_run(stored)?;
        let goal = stored
            .record
            .turn
            .checkpoint
            .as_ref()
            .is_some_and(run::Checkpoint::goal);
        self.begin_run(
            Some(stored.task),
            run,
            Some(stored.record.id),
            run::RunOptions {
                goal,
                allow_skill_operations: stored
                    .record
                    .turn
                    .checkpoint
                    .as_ref()
                    .is_some_and(|saved| saved.allow_skill_operations),
                alternative_of: match stored.record.turn.reply_version {
                    Some(run::ReplyVersion::Alternative(original)) => Some(original),
                    _ => None,
                },
                ..Default::default()
            },
            key,
            digest,
        )
    }

    fn answer(&mut self, id: &str, answer: &run::UserAnswer, key: &str, digest: &[u8]) -> Reply {
        if let Some(saved) = self.replay(key, digest)? {
            return ok(saved);
        }
        let mut stored = self.run(id)?;
        if !stored
            .record
            .turn
            .question()
            .is_some_and(|question| question.id == answer.id)
        {
            return Err(ApiError::conflict("这个问题已经失效"));
        }
        self.continue_run(&mut stored, Some(answer), key, digest)?;
        ok(self.snapshot(&self.run(id)?, true))
    }

    fn continue_run(
        &mut self,
        stored: &mut EdgeRun,
        answer: Option<&run::UserAnswer>,
        key: &str,
        digest: &[u8],
    ) -> ApiResult<()> {
        self.available()?;
        let run = self.saved_run(stored)?;
        let checkpoint = match answer {
            Some(answer) => stored.record.turn.prepare_continuation(&run, Some(answer)),
            None => stored.record.turn.prepare_resume(&run),
        }
        .map_err(ApiError::input)?;
        self.history
            .accept_edge_action(key, digest, &stored.id, Some(&stored.record))?;
        self.forget_worker_run(&stored.id);
        self.start(stored.task, stored.record.clone(), run, checkpoint);
        Ok(())
    }

    fn saved_run(&self, stored: &EdgeRun) -> ApiResult<Run> {
        let (mut previous, _) = self.history.browse_turns(stored.task)?;
        previous.retain(|record| record.id < stored.record.id);
        Run::from_record(
            self.gateway()?,
            &self.workflows,
            &self.history,
            self.path.clone(),
            &stored.record,
            &previous,
        )
        .map_err(ApiError::input)
    }
}

fn page<T>(items: &mut Vec<T>, id: impl Fn(&T) -> &str) -> Option<String> {
    if items.len() as i64 <= PAGE {
        return None;
    }
    items.truncate(PAGE as usize);
    items.last().map(|item| id(item).to_owned())
}

fn ok(value: Value) -> Reply {
    Ok((StatusCode::OK, Json(value)))
}

struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }
    fn bad(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, message)
    }
    fn input(error: anyhow::Error) -> Self {
        Self::bad(format!("{error:#}"))
    }
    fn conflict(message: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, message)
    }
    fn missing() -> Self {
        Self::new(StatusCode::NOT_FOUND, "找不到任务或运行")
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(error: anyhow::Error) -> Self {
        eprintln!("边缘 API 失败：{error:#}");
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "边缘端无法读取或保存任务",
        )
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({"error":self.message}))).into_response()
    }
}
