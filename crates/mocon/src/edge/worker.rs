#[cfg(feature = "webrtc")]
use super::rtc;
use super::{
    devices::valid_secret,
    execution::{CommitRequest, LEASE_TIME, Readiness},
    pairing, relay,
};
use crate::{
    plugins,
    run::{
        self, Executor, Update,
        portable::{self, Heartbeat},
    },
};
use anyhow::{Context, Result, ensure};
use model_gateway::{Config, Gateway};
use reqwest::{Method, RequestBuilder, Response, StatusCode};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    fs,
    future::Future,
    net::IpAddr,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};
use tokio::sync::{Mutex, OnceCell, mpsc};
use url::Url;

const POLL_INTERVAL: Duration = Duration::from_secs(2);
const MAX_WORK: usize = 72 * 1024 * 1024;
const OFFLINE_TIMEOUT: Duration = Duration::from_secs(2);

pub(crate) enum WorkerExit {
    Offline,
    LeaseExpiry,
}

pub(crate) fn launch(root: PathBuf) -> Result<()> {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?
        .block_on(async {
            let exit = Worker::open_connection(&root, pairing::connect_cli(Some(&root)).await?)?
                .serve(async {
                    tokio::signal::ctrl_c().await?;
                    Ok(())
                })
                .await?;
            if matches!(exit, WorkerExit::LeaseExpiry) {
                eprintln!("家庭节点未确认退出，执行权将按租约过期释放。");
            }
            Ok(())
        })
}

#[cfg(feature = "foreground-worker")]
pub(crate) fn foreground(
    root: PathBuf,
    connection: impl FnOnce() -> Result<HomeConnection>,
    stop: tokio::sync::oneshot::Receiver<()>,
) -> Result<WorkerExit> {
    serve_foreground(
        || async { Worker::open_connection(&root, connection()?) },
        stop,
    )
}

#[cfg(feature = "foreground-worker")]
pub(crate) fn foreground_embedded(
    root: PathBuf,
    connection: impl FnOnce() -> Result<HomeConnection>,
    port: u16,
    alias: String,
    bearer: String,
    stop: tokio::sync::oneshot::Receiver<()>,
) -> Result<WorkerExit> {
    serve_foreground(
        || async {
            let gateway = Gateway::new_embedded_chat(port, alias, &bearer)?;
            let installed = Worker::installed(&root)?;
            Worker::with_gateway(connection()?, gateway, installed.workflows)
        },
        stop,
    )
}

#[cfg(all(feature = "foreground-worker", target_os = "android"))]
pub(crate) fn foreground_system(
    root: PathBuf,
    connection: impl FnOnce() -> Result<HomeConnection>,
    alias: String,
    generate: impl Fn(String) -> Result<String> + Send + Sync + 'static,
    stop: tokio::sync::oneshot::Receiver<()>,
) -> Result<WorkerExit> {
    serve_foreground(
        || async {
            let (gateway, _) = super::system_model::start(alias, generate).await?;
            let installed = Worker::installed(&root)?;
            Worker::with_gateway(connection()?, gateway, installed.workflows)
        },
        stop,
    )
}

#[cfg(feature = "foreground-worker")]
fn serve_foreground<F: Future<Output = Result<Worker>>>(
    open: impl FnOnce() -> F,
    stop: tokio::sync::oneshot::Receiver<()>,
) -> Result<WorkerExit> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            open()
                .await?
                .serve(async {
                    let _ = stop.await;
                    Ok(())
                })
                .await
        })
}

pub(super) struct Worker {
    gateway: Gateway,
    workflows: Vec<plugins::Workflow>,
    ready: Readiness,
    capabilities: OnceCell<WorkerCapabilities>,
    connection: HomeConnection,
}

#[derive(Deserialize)]
struct WorkerCapabilities {
    #[serde(default)]
    phone_photo_tool: bool,
    #[serde(default)]
    phone_recording_tool: bool,
    #[serde(default)]
    model_consultation: bool,
    #[serde(default)]
    required_consultation: bool,
    #[serde(default)]
    verified_retrieval_consultation: bool,
}

#[derive(Clone)]
pub(crate) struct HomeConnection {
    home: Endpoint,
    lan: Option<Direct>,
    discovery: Option<Arc<RelayDiscovery>>,
    lan_updates: Option<Arc<LanUpdates>>,
    #[cfg(feature = "webrtc")]
    upgrade: Option<Arc<rtc::Upgrade>>,
    token: String,
}

struct RelayDiscovery {
    local_pin: String,
    cache: Option<PathBuf>,
    learned: OnceLock<LearnedRelay>,
}

struct LanUpdates {
    cache: Option<PathBuf>,
    current: Arc<Mutex<Option<(Instant, LanRoute)>>>,
    recovery: Option<relay::Site>,
    next_scan: Mutex<Option<Instant>>,
}

struct LanRoute {
    site: relay::Site,
    direct: Direct,
}

impl LanRoute {
    fn new(site: relay::Site) -> Result<Self> {
        let direct = Direct::new(Endpoint {
            client: pairing::client(&site.url, Some(&site.fingerprint), true)?,
            url: site.url.clone(),
        });
        Ok(Self { site, direct })
    }
}

struct LearnedRelay {
    site: relay::Site,
    endpoint: Endpoint,
    lan: Direct,
    #[cfg(feature = "webrtc")]
    upgrade: rtc::Upgrade,
}

#[derive(Clone)]
pub(super) struct Endpoint {
    pub url: Url,
    pub client: reqwest::Client,
}

#[derive(Clone)]
struct Direct {
    endpoint: Endpoint,
    preference: Arc<Mutex<Option<(Instant, bool)>>>,
}

impl Endpoint {
    pub(super) async fn reachable(&self) -> bool {
        let Ok(probe) = self.url.join("v1/capabilities") else {
            return false;
        };
        self.client
            .get(probe)
            .timeout(Duration::from_millis(900))
            .send()
            .await
            .is_ok_and(|response| response.status() == StatusCode::UNAUTHORIZED)
    }
}

impl Direct {
    fn new(endpoint: Endpoint) -> Self {
        Self {
            endpoint,
            preference: Arc::new(Mutex::new(None)),
        }
    }

    async fn available(&self, force: bool) -> bool {
        // ponytail: probe one direct endpoint at most once per interval. Add connection
        // racing if this path needs more than a single trusted LAN address.
        let mut preference = self.preference.lock().await;
        if !force
            && let Some((until, usable)) = *preference
            && Instant::now() < until
        {
            return usable;
        }
        let usable = self.endpoint.reachable().await;
        let interval = Duration::from_secs(if usable { 2 } else { 6 });
        *preference = Some((Instant::now() + interval, usable));
        usable
    }
}

impl RelayDiscovery {
    fn learn(&self, local: &Endpoint, site: relay::Site) -> Result<bool> {
        if self.learned.get().is_some() || local.url == site.url {
            return Ok(false);
        }
        let endpoint = Endpoint {
            client: pairing::client(&site.url, Some(&site.fingerprint), false)?,
            url: site.url.clone(),
        };
        let lan = Direct::new(Endpoint {
            client: pairing::client(&local.url, Some(&self.local_pin), true)?,
            url: local.url.clone(),
        });
        Ok(self
            .learned
            .set(LearnedRelay {
                #[cfg(feature = "webrtc")]
                upgrade: rtc::Upgrade::new(site.fingerprint.clone()),
                site,
                endpoint,
                lan,
            })
            .is_ok())
    }
}

pub(super) fn home_url(endpoint: &str) -> Result<Url> {
    let mut endpoint = Url::parse(endpoint).context("家庭节点地址无效")?;
    let loopback = endpoint.host_str().is_some_and(|host| {
        host.trim_matches(['[', ']'])
            .parse::<IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
    });
    ensure!(
        endpoint.host_str().is_some()
            && (endpoint.scheme() == "https" || (endpoint.scheme() == "http" && loopback))
            && endpoint.username().is_empty()
            && endpoint.password().is_none()
            && endpoint.query().is_none()
            && endpoint.fragment().is_none(),
        "家庭节点须通过 HTTPS 或本机回环地址连接"
    );
    if !endpoint.path().ends_with('/') {
        endpoint
            .path_segments_mut()
            .map_err(|()| anyhow::anyhow!("家庭节点地址无效"))?
            .push("");
    }
    Ok(endpoint)
}

pub(super) fn home_client() -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(4))
        .timeout(Duration::from_secs(10))
}

impl HomeConnection {
    pub(super) fn open(endpoint: &str, token: String) -> Result<Self> {
        Self::new(home_url(endpoint)?, token, home_client().build()?)
    }

    pub(super) fn new(endpoint: Url, token: String, client: reqwest::Client) -> Result<Self> {
        Self::with_routes(
            Endpoint {
                url: endpoint,
                client,
            },
            None,
            token,
        )
    }

    pub(super) fn with_routes(
        home: Endpoint,
        lan: Option<Endpoint>,
        token: String,
    ) -> Result<Self> {
        ensure!(valid_secret(&token), "设备密钥无效");
        Ok(Self {
            home,
            token,
            lan: lan.map(Direct::new),
            discovery: None,
            lan_updates: None,
            #[cfg(feature = "webrtc")]
            upgrade: None,
        })
    }

    #[cfg(feature = "webrtc")]
    pub(super) fn enable_webrtc(&mut self, pin: String) {
        self.upgrade = Some(Arc::new(rtc::Upgrade::new(pin)));
    }

    #[cfg(all(feature = "foreground-worker", feature = "webrtc"))]
    pub(crate) async fn relay_proxy(&self) -> Option<rtc::ProxyInfo> {
        let route = self
            .upgrade
            .as_ref()?
            .route(&self.home, &self.token)
            .await?;
        Some(route.info.clone())
    }

    #[cfg(all(feature = "foreground-worker", feature = "webrtc"))]
    pub(crate) async fn relay_proxy_failed(&self, port: u16) {
        if let Some(upgrade) = &self.upgrade {
            upgrade.failed_proxy(port).await;
        }
    }

    pub(super) fn enable_lan_updates(
        &mut self,
        cache: Option<PathBuf>,
        recovery: Option<relay::Site>,
    ) {
        let current = cache
            .as_ref()
            .and_then(|path| fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice::<relay::Site>(&bytes).ok())
            .and_then(|site| super::lan::advertised(site.url.as_str(), &site.fingerprint))
            .filter(|site| site.url != self.home.url)
            .and_then(|site| LanRoute::new(site).ok())
            .map(|route| (Instant::now(), route));
        self.lan_updates = Some(Arc::new(LanUpdates {
            cache,
            current: Arc::new(Mutex::new(current)),
            recovery,
            next_scan: Mutex::new(None),
        }));
    }

    #[cfg(feature = "foreground-worker")]
    pub(super) fn learned_lan(&self) -> Option<relay::Site> {
        let current = self.lan_updates.as_ref()?.current.try_lock().ok()?;
        Some(current.as_ref()?.1.site.clone())
    }

    pub(super) fn enable_discovery(&mut self, local_pin: String, cache: Option<PathBuf>) {
        let discovery = RelayDiscovery {
            local_pin,
            cache,
            learned: OnceLock::new(),
        };
        if let Some(cache) = &discovery.cache
            && let Ok(bytes) = fs::read(cache)
            && let Ok(site) = serde_json::from_slice::<relay::Site>(&bytes)
            && let Some(site) = relay::Site::advertised(site.url.as_str(), &site.fingerprint)
        {
            let _ = discovery.learn(&self.home, site);
        }
        self.discovery = Some(Arc::new(discovery));
    }

    #[cfg(any(test, feature = "foreground-worker"))]
    pub(super) fn learned_relay(&self) -> Option<&relay::Site> {
        Some(&self.discovery.as_ref()?.learned.get()?.site)
    }

    #[cfg(feature = "foreground-worker")]
    pub(crate) fn open_with_certificate(
        endpoint: &str,
        token: String,
        certificate: Option<&[u8]>,
    ) -> Result<Self> {
        let endpoint = home_url(endpoint)?;
        let mut builder = home_client();
        if let Some(certificate) = certificate {
            ensure!(endpoint.scheme() == "https", "配对证书仅用于 HTTPS");
            builder = builder
                .tls_built_in_root_certs(false)
                .add_root_certificate(reqwest::Certificate::from_der(certificate)?);
        }
        Self::new(endpoint, token, builder.build()?)
    }

    #[cfg(feature = "foreground-worker")]
    pub(crate) fn open_with_routes(encoded: &str, token: String) -> Result<Self> {
        ensure!(encoded.len() <= 2048, "连接配置过长");
        serde_json::from_str::<pairing::Routes>(encoded)?.connection(token)
    }

    fn request(&self, endpoint: &Endpoint, method: Method, path: &str) -> Result<RequestBuilder> {
        Ok(endpoint
            .client
            .request(method, endpoint.url.join(path)?)
            .bearer_auth(&self.token))
    }

    pub(crate) async fn send(
        &self,
        method: Method,
        path: &str,
        build: impl Fn(RequestBuilder) -> RequestBuilder,
    ) -> Result<Response> {
        let result = self.send_known(method.clone(), path, &build).await;
        if let Err(error) = &result
            && (method == Method::GET
                || error
                    .downcast_ref::<reqwest::Error>()
                    .is_some_and(reqwest::Error::is_connect))
            && let Some(route) = self.recover_lan().await
        {
            return Ok(build(self.request(&route.endpoint, method, path)?)
                .send()
                .await?);
        }
        result
    }

    async fn send_known(
        &self,
        method: Method,
        path: &str,
        build: impl Fn(RequestBuilder) -> RequestBuilder,
    ) -> Result<Response> {
        let send = |endpoint: &Endpoint| -> Result<_> {
            Ok(build(self.request(endpoint, method.clone(), path)?).send())
        };
        let learned = self
            .discovery
            .as_ref()
            .and_then(|discovery| discovery.learned.get());
        #[cfg(feature = "webrtc")]
        let upgrade = learned
            .map(|relay| &relay.upgrade)
            .or(self.upgrade.as_deref());
        let via_relay = async |home: &Endpoint| -> Result<Response> {
            let started = Instant::now();
            #[cfg(feature = "webrtc")]
            if let Some(upgrade) = upgrade
                && let Some(route) = upgrade.route(home, &self.token).await
            {
                match send(&route.endpoint)?.await {
                    Ok(response) => {
                        self.observe_lan(home, &response, started).await;
                        return Ok(response);
                    }
                    Err(error) => {
                        upgrade.failed(&route).await;
                        // A failed read can be retried. A write may already have reached the household.
                        if !error.is_connect() && method != Method::GET {
                            return Err(error.into());
                        }
                    }
                }
            }
            let response = send(home)?.await?;
            self.observe_lan(home, &response, started).await;
            Ok(response)
        };
        let updated_lan = if let Some(updates) = &self.lan_updates {
            updates
                .current
                .lock()
                .await
                .as_ref()
                .map(|(_, route)| route.direct.clone())
        } else {
            None
        };
        let home = learned.map_or(&self.home, |relay| &relay.endpoint);
        let Some(lan) = updated_lan
            .as_ref()
            .or(self.lan.as_ref())
            .or(learned.map(|relay| &relay.lan))
        else {
            let response = via_relay(home).await?;
            self.observe_relay(&response).await;
            return Ok(response);
        };
        if lan.available(false).await {
            match send(&lan.endpoint)?.await {
                Ok(response) => return Ok(response),
                Err(error) => {
                    *lan.preference.lock().await =
                        Some((Instant::now() + Duration::from_secs(6), false));
                    if !error.is_connect() && method != Method::GET {
                        return Err(error.into());
                    }
                    return via_relay(home).await;
                }
            }
        }
        match via_relay(home).await {
            Err(error)
                if (method == Method::GET
                    || error
                        .downcast_ref::<reqwest::Error>()
                        .is_some_and(reqwest::Error::is_connect))
                    && lan.available(true).await =>
            {
                Ok(send(&lan.endpoint)?.await?)
            }
            response => response,
        }
    }

    async fn observe_lan(&self, home: &Endpoint, response: &Response, started: Instant) {
        let Some(updates) = &self.lan_updates else {
            return;
        };
        if !response.status().is_success()
            || self.lan.is_none()
                && self
                    .discovery
                    .as_ref()
                    .and_then(|discovery| discovery.learned.get())
                    .is_none()
        {
            return;
        }
        let header = |name| {
            response
                .headers()
                .get(name)
                .and_then(|value| value.to_str().ok())
        };
        let (Some(url), Some(pin)) = (
            header(super::lan::URL_HEADER),
            header(super::lan::PIN_HEADER),
        ) else {
            return;
        };
        let Some(site) = super::lan::advertised(url, pin).filter(|site| site.url != home.url)
        else {
            return;
        };
        Self::remember_lan(updates, site, started).await;
    }

    async fn remember_lan(updates: &LanUpdates, site: relay::Site, started: Instant) {
        let mut current = updates.current.clone().lock_owned().await;
        if let Some((seen, route)) = current.as_mut() {
            if started < *seen {
                return;
            }
            if site.url == route.site.url && site.fingerprint == route.site.fingerprint {
                *seen = started;
                return;
            }
        }
        let Ok(route) = LanRoute::new(site) else {
            return;
        };
        if let Some(cache) = updates.cache.clone()
            && let Ok(bytes) = serde_json::to_vec(&route.site)
        {
            // ponytail: serialize infrequent route changes so an earlier write cannot finish last.
            let _ = tokio::task::spawn_blocking(move || {
                if let Err(error) = crate::store::atomic_write(&cache, &bytes) {
                    eprintln!("无法保存局域网连接入口：{error:#}");
                }
                *current = Some((started, route));
            })
            .await;
        } else {
            *current = Some((started, route));
        }
    }

    async fn recover_lan(&self) -> Option<Direct> {
        let updates = self.lan_updates.as_ref()?;
        let identity = updates
            .current
            .lock()
            .await
            .as_ref()
            .map(|(_, route)| route.site.clone())
            .or_else(|| updates.recovery.clone())?;
        let started = Instant::now();
        {
            let mut next = updates.next_scan.lock().await;
            if next.is_some_and(|time| started < time) {
                return None;
            }
            // ponytail: one bounded DNS-SD lookup per interval, only after the known routes fail.
            *next = Some(started + Duration::from_secs(6));
        }
        for address in
            super::lan_discovery::find(&identity.fingerprint, identity.url.port_or_known_default()?)
                .await
        {
            let Some(site) =
                super::lan::advertised(&format!("https://{address}/"), &identity.fingerprint)
            else {
                continue;
            };
            let Ok(route) = LanRoute::new(site.clone()) else {
                continue;
            };
            if route.direct.endpoint.reachable().await {
                Self::remember_lan(updates, site, started).await;
                return Some(route.direct);
            }
        }
        None
    }

    #[cfg(all(test, feature = "webrtc"))]
    pub(super) async fn rtc_route(&self) -> Option<Arc<rtc::ClientRoute>> {
        self.upgrade.as_ref()?.route(&self.home, &self.token).await
    }

    async fn observe_relay(&self, response: &Response) {
        let header = |name| {
            response
                .headers()
                .get(name)
                .and_then(|value| value.to_str().ok())
        };
        if let Some(discovery) = &self.discovery
            && response.status().is_success()
            && let (Some(url), Some(pin)) = (header(relay::URL_HEADER), header(relay::PIN_HEADER))
            && let Some(site) = relay::Site::advertised(url, pin)
            && discovery.learn(&self.home, site).unwrap_or(false)
            && let Some(cache) = discovery.cache.clone()
            && let Some(learned) = discovery.learned.get()
            && let Ok(bytes) = serde_json::to_vec(&learned.site)
        {
            // The first valid hint is cached for the next launch. The current session can still
            // use the pinned relay if the cache directory becomes unavailable.
            if let Ok(Err(error)) =
                tokio::task::spawn_blocking(move || crate::store::atomic_write(&cache, &bytes))
                    .await
            {
                eprintln!("无法保存异地连接入口：{error:#}");
            }
        }
    }

    pub(super) async fn post<T: DeserializeOwned>(
        &self,
        path: &str,
        body: &impl Serialize,
        max: usize,
    ) -> Result<T> {
        let response = self
            .send(Method::POST, path, |request| request.json(body))
            .await?;
        portable::read_reply(response, max).await
    }
}

#[derive(Deserialize)]
struct Poll {
    work: Option<portable::Work>,
}

#[derive(Deserialize)]
struct Ack {
    reply_len: usize,
}

impl Worker {
    #[cfg(test)]
    pub(super) fn open(root: &Path, endpoint: &str, token: String) -> Result<Self> {
        Self::open_connection(root, HomeConnection::open(endpoint, token)?)
    }

    fn installed(root: &Path) -> Result<plugins::Installed> {
        let plugin_root = root.join("plugins");
        fs::create_dir_all(&plugin_root).context("无法打开执行节点的插件目录")?;
        let installed = plugins::load(&plugin_root);
        for error in &installed.errors {
            eprintln!("{error}");
        }
        Ok(installed)
    }

    pub(super) fn open_connection(root: &Path, connection: HomeConnection) -> Result<Self> {
        let installed = Self::installed(root)?;
        let config = match fs::read_to_string(root.join("models.toml")) {
            Ok(source) => Config::parse(&source)?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Config::default(),
            Err(error) => return Err(error).context("无法读取执行节点 models.toml"),
        };
        let gateway = Gateway::new_loopback(
            config
                .with_model_plugins(&installed.models)
                .with_usage_plugin(root),
        )
        .context("执行节点需要配置回环地址的本地模型")?;
        Self::with_gateway(connection, gateway, installed.workflows)
    }

    fn with_gateway(
        connection: HomeConnection,
        gateway: Gateway,
        workflows: Vec<plugins::Workflow>,
    ) -> Result<Self> {
        let models: std::collections::BTreeMap<_, _> = gateway
            .routes()
            .keys()
            .filter(|model| gateway.can_chat(model, false))
            .map(|model| (model.clone(), gateway.can_chat(model, true)))
            .collect();
        ensure!(!models.is_empty(), "没有可执行工具调用的本地模型");
        let mut workflow_digests: std::collections::BTreeMap<_, _> = workflows
            .iter()
            .cloned()
            .chain(plugins::retrieval_workflows(&workflows))
            .filter_map(|workflow| {
                portable::workflow_digest(&workflow)
                    .ok()
                    .map(|digest| (workflow.id, digest))
            })
            .collect();
        workflow_digests.insert(
            portable::HOME_WIKI_CAPABILITY.into(),
            portable::home_wiki_digest()?,
        );
        let mut random = [0; 16];
        getrandom::fill(&mut random)
            .map_err(|error| anyhow::anyhow!("无法生成执行节点标识：{error}"))?;
        let instance = random.iter().map(|byte| format!("{byte:02x}")).collect();
        let ready = Readiness {
            version: portable::PROTOCOL,
            instance,
            models,
            workflows: workflow_digests,
            phone_photo: false,
            phone_recording: false,
            model_consultation: false,
            required_consultation: false,
            verified_retrieval_consultation: false,
        };
        Ok(Self {
            gateway,
            workflows,
            ready,
            capabilities: OnceCell::new(),
            connection,
        })
    }

    pub(super) async fn poll(&self) -> Result<Option<portable::Work>> {
        let mut ready = self.ready.clone();
        let capabilities = self
            .capabilities
            .get_or_try_init(|| async {
                let response = self
                    .connection
                    .send(Method::GET, "v1/capabilities", |request| request)
                    .await?;
                portable::read_reply(response, 256 * 1024).await
            })
            .await?;
        ready.phone_photo = capabilities.phone_photo_tool;
        ready.phone_recording = capabilities.phone_recording_tool;
        ready.model_consultation = capabilities.model_consultation;
        ready.required_consultation = capabilities.required_consultation;
        ready.verified_retrieval_consultation = capabilities.verified_retrieval_consultation;
        let reply: Poll = self
            .connection
            .post("v1/worker/poll", &ready, MAX_WORK)
            .await?;
        Ok(reply.work)
    }

    pub(super) async fn serve(
        &self,
        shutdown: impl Future<Output = Result<()>>,
    ) -> Result<WorkerExit> {
        let mut active = None;
        self.while_running(shutdown, &mut active).await?;
        if self.offline().await.is_ok() {
            return Ok(WorkerExit::Offline);
        }
        // Older household nodes can still release the currently assigned lease.
        if let Some(mut lease) = active {
            lease.release = true;
            let _ = tokio::time::timeout(OFFLINE_TIMEOUT, self.heartbeat(&lease)).await;
        }
        Ok(WorkerExit::LeaseExpiry)
    }

    async fn while_running(
        &self,
        shutdown: impl Future<Output = Result<()>>,
        active: &mut Option<Heartbeat>,
    ) -> Result<()> {
        tokio::pin!(shutdown);
        loop {
            let work = tokio::select! {
                biased;
                result = &mut shutdown => return result,
                result = self.poll() => match result {
                    Ok(work) => work,
                    Err(error) => {
                        if error.downcast_ref::<reqwest::Error>().and_then(reqwest::Error::status)
                            .is_some_and(|code| matches!(code.as_u16(), 400 | 401 | 403 | 404 | 422)) {
                            return Err(error).context("家庭节点拒绝了设备密钥或执行协议");
                        }
                        eprintln!("家庭节点暂不可用：{error:#}");
                        None
                    }
                },
            };
            if let Some(work) = work {
                let mut lease = self.lease(&work);
                *active = Some(lease.clone());
                tokio::select! {
                    biased;
                    result = &mut shutdown => return result,
                    result = self.execute(work) => {
                        if let Err(error) = result {
                            eprintln!("执行已暂停：{error:#}");
                            lease.release = true;
                            tokio::select! {
                                biased;
                                result = &mut shutdown => return result,
                                _ = tokio::time::timeout(OFFLINE_TIMEOUT, self.heartbeat(&lease)) => {}
                            }
                        }
                    }
                }
                *active = None;
            } else {
                tokio::select! {
                    biased;
                    result = &mut shutdown => return result,
                    _ = tokio::time::sleep(POLL_INTERVAL) => {},
                }
            }
        }
    }

    async fn offline(&self) -> Result<()> {
        self.connection
            .send(Method::POST, "v1/worker/offline", |request| {
                request
                    .timeout(OFFLINE_TIMEOUT)
                    .json(&serde_json::json!({"instance": self.ready.instance}))
            })
            .await?
            .error_for_status()?;
        Ok(())
    }

    pub(super) fn lease(&self, work: &portable::Work) -> Heartbeat {
        Heartbeat {
            run_id: work.run_id.clone(),
            epoch: work.epoch,
            instance: self.ready.instance.clone(),
            release: false,
        }
    }

    pub(super) async fn execute(&self, work: portable::Work) -> Result<()> {
        ensure!(
            work.run_id.len() == 32
                && work.run_id.bytes().all(|byte| byte.is_ascii_hexdigit())
                && work.epoch > 0,
            "家庭节点返回了无效执行标识"
        );
        let lease = self.lease(&work);
        let verify_code_patch = work.verify_code_patch;
        let (run, checkpoint, artifact_count) = work.start(&self.gateway, &self.workflows)?;
        // Confirm the lease again after decoding the checkpoint and before any model request.
        self.heartbeat(&lease).await?;
        let (sender, updates) = mpsc::channel(32);
        let home = portable::HomeTools {
            connection: self.connection.clone(),
            lease: lease.clone(),
            verify_code_patch,
        };
        let execute = run::execute(
            run,
            checkpoint,
            artifact_count,
            Executor::Worker(home),
            sender,
            || {},
        );
        let report = self.report(updates, &lease);
        let heartbeats = async {
            loop {
                tokio::time::sleep(LEASE_TIME / 3).await;
                self.heartbeat(&lease).await?;
            }
        };
        tokio::pin!(execute, report, heartbeats);
        tokio::select! {
            result = &mut report => result,
            result = &mut heartbeats => result,
            () = &mut execute => report.await,
        }
    }

    async fn heartbeat(&self, lease: &Heartbeat) -> Result<()> {
        let result = self
            .connection
            .post::<serde::de::IgnoredAny>("v1/worker/lease", lease, 4096)
            .await;
        if self.connection.lan.is_some() && result.as_ref().is_err_and(retryable) {
            self.connection
                .post::<serde::de::IgnoredAny>("v1/worker/lease", lease, 4096)
                .await?;
        } else {
            result?;
        }
        Ok(())
    }

    async fn report(&self, mut updates: mpsc::Receiver<Update>, lease: &Heartbeat) -> Result<()> {
        let url = format!("v1/worker/commit/{}", lease.run_id);
        let mut text = String::new();
        let mut activities = Vec::new();
        let mut sequence = 0;
        while let Some(update) = updates.recv().await {
            let (update, reply) = match update {
                Update::Text(delta) => {
                    text.push_str(&delta);
                    continue;
                }
                Update::Activity(activity) => {
                    activities.push(activity);
                    continue;
                }
                Update::Commit(commit, reply) => (portable::Boundary::Commit(commit), Some(reply)),
                Update::Failed(error) => (portable::Boundary::Failed(error), None),
            };
            let terminal = update.ends_run();
            sequence += 1;
            let message = CommitRequest {
                instance: lease.instance.clone(),
                progress: portable::Progress {
                    epoch: lease.epoch,
                    sequence,
                    text: std::mem::take(&mut text),
                    activities: std::mem::take(&mut activities),
                    update,
                },
            };
            let ack: Ack = match self.connection.post(&url, &message, 4096).await {
                Err(error) if retryable(&error) => {
                    self.connection.post(&url, &message, 4096).await?
                }
                other => other?,
            };
            if let Some(reply) = reply {
                let _ = reply.send(Ok(ack.reply_len));
            }
            if terminal {
                return Ok(());
            }
        }
        anyhow::bail!("执行节点没有提交结束检查点")
    }
}

fn retryable(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<reqwest::Error>()
        .is_some_and(|error| error.status().is_none_or(|status| status.is_server_error()))
}
