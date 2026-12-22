use anyhow::{Context, Result, ensure};
pub use reqwest::Response;
use reqwest::{
    Client, RequestBuilder, StatusCode, Url,
    header::{HeaderValue, USER_AGENT},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    future::Future,
    hash::{Hash, Hasher},
    num::NonZeroU32,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant, SystemTime},
};

mod circuit_breaker;
mod completion;
mod generation_tasks;
mod model_plugin;
mod model_verification;
mod protocol;
pub mod provider_maintenance;
mod provider_race;
mod upstream_diagnostics;
mod usage;
pub use circuit_breaker::CircuitStatus;
pub use completion::{
    ChatCompletion, ModelOutputLength, ModelStreamStalled, ToolCall, read_chat_completion,
    response_body,
};
pub use generation_tasks::{
    GenerationTaskStatus, ImageTaskStatus, accepted_image_task, accepted_task,
};
pub use model_plugin::{ModelPlugin, OLLAMA_SELECTED_ROUTE, OllamaSelection};
pub use model_verification::{
    ModelVerification, ProtocolVerification, VerifyModel,
    validate_manifest as validate_model_verification_plugin, verification_plugin_enabled,
};
pub use protocol::{ChatDecoder, ChatProtocol};
pub use provider_maintenance::validate_provider_maintenance_plugin;
#[cfg(feature = "server")]
pub use provider_race::ProviderRace;
pub use provider_race::validate_provider_race_plugin;
pub use upstream_diagnostics::{UpstreamFailure, validate_upstream_diagnostics_plugin};
pub use usage::{
    TokenUsage, UsageDay, UsageEstimate, UsagePeriod, UsageQuery, UsageRangeError, UsageRecorder,
    UsageReport, UsageRow, UsageSpike, validate_usage_plugin,
};

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    providers: BTreeMap<String, ProviderConfig>,
    #[serde(default)]
    routes: BTreeMap<String, Vec<Target>>,
    pub client_key_env: Option<String>,
    #[serde(skip)]
    usage_database: Option<PathBuf>,
    #[serde(skip)]
    upstream_diagnostics: bool,
    #[serde(skip)]
    paused_providers: BTreeSet<String>,
    #[serde(default, rename = "default_route")]
    preferred_route: Option<String>,
    #[serde(skip)]
    provider_bearers: BTreeMap<String, HeaderValue>,
}

impl Config {
    pub fn parse(source: &str) -> Result<Self> {
        Ok(toml::from_str(source)?)
    }

    pub fn with_usage_plugin(mut self, directory: &Path) -> Self {
        self.usage_database = None;
        let plugin = directory.join("plugins/model-usage");
        match plugin.symlink_metadata() {
            Ok(info) if info.is_dir() => match plugin.join(".mocon-disabled").symlink_metadata() {
                Ok(_) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    match validate_usage_plugin(&plugin) {
                        Ok(()) => self.usage_database = Some(directory.join("model-usage.sqlite3")),
                        Err(error)
                            if error.downcast_ref::<std::io::Error>().is_some_and(|error| {
                                error.kind() == std::io::ErrorKind::NotFound
                            }) => {}
                        Err(error) => eprintln!("模型用量插件：{error:#}"),
                    }
                }
                Err(error) => eprintln!("无法检查模型用量插件启用状态：{error}"),
            },
            Ok(_) => eprintln!("模型用量插件目录须为普通目录"),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => eprintln!("无法读取模型用量插件目录：{error}"),
        }
        self
    }

    pub fn without_usage(mut self) -> Self {
        self.usage_database = None;
        self
    }

    pub fn with_upstream_diagnostics_plugin(mut self, root: &Path) -> Self {
        self.upstream_diagnostics = upstream_diagnostics::enabled(root).unwrap_or_else(|error| {
            eprintln!("上游错误诊断插件：{error:#}");
            false
        });
        self
    }

    pub fn with_provider_maintenance_plugin(self, root: &Path) -> Result<Self> {
        let paused = provider_maintenance::read_active(root)?
            .map(|(_, paused)| paused)
            .unwrap_or_default();
        self.with_paused_providers(paused)
    }

    pub fn with_paused_providers(mut self, paused: BTreeSet<String>) -> Result<Self> {
        provider_maintenance::check_providers(&self.providers, &paused)?;
        self.paused_providers = paused;
        Ok(self)
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct ProviderConfig {
    base_url: String,
    api_key_env: Option<String>,
    location: Option<ProviderLocation>,
    #[serde(default)]
    protocol: ChatProtocol,
    #[serde(default, alias = "image_protocol")]
    media_protocol: generation_tasks::MediaProtocol,
    circuit_breaker: Option<circuit_breaker::Policy>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ProviderLocation {
    Local,
    Cloud,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub provider: String,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vision: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_window: Option<NonZeroU32>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub image_generation: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_generation: Option<VideoInput>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, Hash, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Generation {
    #[default]
    Image,
    Video,
}

impl Generation {
    pub fn label(self) -> &'static str {
        match self {
            Self::Image => "图片",
            Self::Video => "视频",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Hash, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum VideoInput {
    Text,
    Image,
}

impl Target {
    pub fn generation(&self) -> Option<Generation> {
        if self.image_generation {
            Some(Generation::Image)
        } else {
            self.video_generation.map(|_| Generation::Video)
        }
    }

    fn wider_context_than(&self, rejected: &Self) -> bool {
        (self.provider != rejected.provider || self.model != rejected.model)
            && self
                .context_window
                .zip(rejected.context_window)
                .is_some_and(|(next, previous)| next > previous)
    }
}

impl Hash for Target {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Preserve checkpoint scopes created before the image capability was added.
        self.provider.hash(state);
        self.model.hash(state);
        self.tools.hash(state);
        self.vision.hash(state);
        if let Some(window) = self.context_window {
            "context-window".hash(state);
            window.hash(state);
        }
        if self.image_generation {
            "image-generation".hash(state);
        }
        if let Some(input) = self.video_generation {
            "video-generation".hash(state);
            input.hash(state);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Endpoint {
    Chat,
    Responses,
    Embeddings,
    Images,
    ImageTasks,
    VideoTasks,
}

impl Endpoint {
    fn path(self) -> &'static str {
        match self {
            Self::Chat => "chat/completions",
            Self::Responses => "responses",
            Self::Embeddings => "embeddings",
            Self::Images => "images/generations",
            Self::ImageTasks => "image-tasks",
            Self::VideoTasks => "services/aigc/video-generation/video-synthesis",
        }
    }

    fn generation(self) -> Option<Generation> {
        match self {
            Self::Images | Self::ImageTasks => Some(Generation::Image),
            Self::VideoTasks => Some(Generation::Video),
            _ => None,
        }
    }
}

#[derive(Clone)]
pub struct Gateway(Arc<Inner>, Arc<BTreeSet<String>>);

struct LazyClient {
    seconds: u64,
    direct: bool,
    cell: OnceLock<Client>,
}

impl LazyClient {
    fn new(seconds: u64, direct: bool) -> Self {
        Self {
            seconds,
            direct,
            cell: OnceLock::new(),
        }
    }

    fn get(&self) -> &Client {
        self.cell.get_or_init(|| {
            let builder = Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .retry(reqwest::retry::never())
                .connect_timeout(Duration::from_secs(10))
                .read_timeout(Duration::from_secs(self.seconds));
            if self.direct {
                builder.no_proxy()
            } else {
                builder
            }
            .build()
            .expect("HTTP client")
        })
    }
}

struct Inner {
    client: LazyClient,
    local_chat: Option<LazyClient>,
    media_client: Option<LazyClient>,
    providers: BTreeMap<String, Provider>,
    routes: BTreeMap<String, Vec<Target>>,
    default_route: String,
    stats: Mutex<BTreeMap<String, ProviderStats>>,
    usage: Option<Arc<usage::Ledger>>,
    upstream_diagnostics: Option<tokio::sync::Semaphore>,
}

struct Provider {
    base_url: Url,
    location: Option<ProviderLocation>,
    protocol: ChatProtocol,
    media_protocol: generation_tasks::MediaProtocol,
    scope: String,
    auth: Result<Option<HeaderValue>, String>,
    retry_at: Mutex<Option<Instant>>,
    circuit_breaker: Option<circuit_breaker::Breaker>,
}

impl Provider {
    fn retry_wait(&self, now: Instant) -> Duration {
        self.retry_at
            .lock()
            .unwrap()
            .map_or(Duration::ZERO, |until| until.saturating_duration_since(now))
    }

    fn defer(&self, duration: Duration) {
        let until = Instant::now() + duration;
        let mut retry_at = self.retry_at.lock().unwrap();
        *retry_at = Some(retry_at.map_or(until, |current| current.max(until)));
    }

    fn headers(
        &self,
        mut request: RequestBuilder,
        auth: Option<&HeaderValue>,
        protocol: ChatProtocol,
    ) -> RequestBuilder {
        request = request.header(USER_AGENT, "mocon-model-gateway");
        if let Some(auth) = auth {
            request = request.header(self.protocol.key_header(), auth.clone());
        }
        if protocol == ChatProtocol::AnthropicMessages {
            request = request.header("anthropic-version", "2023-06-01");
        }
        request
    }
}

#[derive(Clone, Default, Serialize)]
pub struct ProviderStats {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<ProviderLocation>,
    pub attempts: u64,
    #[serde(skip_serializing_if = "is_zero_u64")]
    pub race_cancelled: u64,
    pub headers_ok: u64,
    pub last_status: Option<u16>,
    pub last_latency_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_failure: Option<UpstreamFailure>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub credentials_unavailable: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub paused: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backoff_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub circuit_breaker: Option<CircuitStatus>,
}

fn is_zero_u64(value: &u64) -> bool {
    *value == 0
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProbeRequest {
    pub provider: String,
    #[serde(default)]
    pub include_models: bool,
    pub cursor: Option<String>,
}

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ProviderProbe {
    CredentialsUnavailable,
    Timeout,
    ConnectionFailed,
    Http {
        status: u16,
        latency_ms: u64,
    },
    Catalog {
        status: u16,
        latency_ms: u64,
        models: Vec<String>,
        #[serde(skip_serializing_if = "BTreeMap::is_empty")]
        model_limits: BTreeMap<String, CatalogModelLimits>,
        next_cursor: Option<String>,
    },
    InvalidCatalog {
        status: u16,
        latency_ms: u64,
    },
    InvalidCursor,
}

#[derive(Default, PartialEq, Eq, Serialize)]
pub struct CatalogModelLimits {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context_window: Option<NonZeroU32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_input_tokens: Option<NonZeroU32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_output_tokens: Option<NonZeroU32>,
}

#[derive(Deserialize)]
struct UpstreamModelList {
    data: Option<Vec<UpstreamModel>>,
    models: Option<Vec<UpstreamModel>>,
    #[serde(default)]
    has_more: bool,
    last_id: Option<String>,
    #[serde(rename = "nextPageToken")]
    next_page_token: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct UpstreamModel {
    id: Option<String>,
    name: Option<String>,
    context_window: Value,
    context_length: Value,
    max_model_len: Value,
    max_input_tokens: Value,
    max_output_tokens: Value,
    max_output: Value,
    max_completion_tokens: Value,
    max_tokens: Value,
    top_provider: Value,
    #[serde(rename = "inputTokenLimit")]
    input_token_limit: Value,
    #[serde(rename = "outputTokenLimit")]
    output_token_limit: Value,
}

impl UpstreamModel {
    fn limits(&self, protocol: ChatProtocol) -> CatalogModelLimits {
        fn count(value: &Value) -> Option<NonZeroU32> {
            NonZeroU32::new(u32::try_from(value.as_u64()?).ok()?)
        }

        let max_input_tokens = match protocol {
            ChatProtocol::Gemini => count(&self.input_token_limit),
            _ => None,
        };
        let max_output_tokens = match protocol {
            ChatProtocol::Gemini => count(&self.output_token_limit),
            ChatProtocol::AnthropicMessages => count(&self.max_tokens),
            _ => None,
        };
        CatalogModelLimits {
            context_window: count(&self.context_window)
                .or_else(|| count(&self.context_length))
                .or_else(|| count(&self.max_model_len)),
            max_input_tokens: max_input_tokens.or_else(|| count(&self.max_input_tokens)),
            max_output_tokens: max_output_tokens
                .or_else(|| count(&self.max_output_tokens))
                .or_else(|| count(&self.max_output))
                .or_else(|| count(&self.max_completion_tokens))
                .or_else(|| count(&self.top_provider["max_completion_tokens"])),
        }
    }
}

fn catalog_text(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 512
        && value.trim() == value
        && !value.chars().any(char::is_control)
}

async fn read_model_catalog(
    response: Response,
    protocol: ChatProtocol,
    cursor: Option<&str>,
    latency_ms: u64,
) -> ProviderProbe {
    let status = response.status().as_u16();
    let invalid = ProviderProbe::InvalidCatalog { status, latency_ms };
    let bytes = match read_model_metadata(response).await {
        Ok(bytes) => bytes,
        Err(error)
            if error
                .downcast_ref::<reqwest::Error>()
                .is_some_and(reqwest::Error::is_timeout) =>
        {
            return ProviderProbe::Timeout;
        }
        Err(_) => return invalid,
    };
    let Ok(page) = serde_json::from_slice::<UpstreamModelList>(&bytes) else {
        return invalid;
    };
    let gemini = protocol == ChatProtocol::Gemini;
    let Some(entries) = (if gemini { page.models } else { page.data }) else {
        return invalid;
    };
    let mut models = Vec::new();
    let mut model_limits = BTreeMap::new();
    for entry in entries {
        let id = if gemini {
            entry
                .name
                .as_deref()
                .map(|name| name.strip_prefix("models/").unwrap_or(name))
        } else {
            entry.id.as_deref()
        };
        let Some(id) = id.filter(|id| catalog_text(id)) else {
            continue;
        };
        let limits = entry.limits(protocol);
        if limits != CatalogModelLimits::default() {
            model_limits.entry(id.to_owned()).or_insert(limits);
        }
        models.push(id.to_owned());
    }
    let next_cursor = if gemini {
        page.next_page_token
    } else if page.has_more {
        page.last_id.or_else(|| models.last().cloned())
    } else {
        None
    }
    .filter(|next| catalog_text(next) && Some(next.as_str()) != cursor);
    models.sort_unstable();
    models.dedup();
    ProviderProbe::Catalog {
        status,
        latency_ms,
        models,
        model_limits,
        next_cursor,
    }
}

async fn read_model_metadata(mut response: Response) -> Result<Vec<u8>> {
    const LIMIT: usize = 1024 * 1024;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(chunk.len() <= LIMIT - bytes.len(), "模型信息超过 1 MiB");
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

fn ollama_show_url(base_url: &Url) -> Option<Url> {
    if !loopback_url(base_url) || !base_url.path().ends_with("/v1/") {
        return None;
    }
    base_url.join("../api/show").ok()
}

#[derive(Debug)]
pub struct RequestError {
    pub status: u16,
    pub message: String,
    pub attempts: Vec<Attempt>,
    pub retry_after_seconds: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct Attempt {
    pub provider: String,
    pub model: String,
    pub status: Option<u16>,
    pub latency_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure: Option<UpstreamFailure>,
}

pub struct RoutedResponse {
    pub response: Response,
    pub attempts: Vec<Attempt>,
    pub protocol: ChatProtocol,
    pub usage: Option<UsageRecorder>,
    #[cfg(feature = "server")]
    pub stream_prefix: Vec<bytes::Bytes>,
}

pub fn is_event_stream(response: &Response) -> bool {
    response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .is_some_and(|mime| mime.trim().eq_ignore_ascii_case("text/event-stream"))
}

impl Gateway {
    pub fn new(config: Config) -> Result<Self> {
        Self::build(config, false)
    }

    pub fn new_embedded_chat(port: u16, alias: String, bearer: &str) -> Result<Self> {
        ensure!(port != 0, "本机模型端口无效");
        ensure!(
            !alias.trim().is_empty() && alias.len() <= 128 && !alias.chars().any(char::is_control),
            "本机模型别名无效"
        );
        ensure!(
            bearer.len() == 64 && bearer.bytes().all(|byte| byte.is_ascii_hexdigit()),
            "本机模型密钥无效"
        );
        let config = Config {
            providers: BTreeMap::from([(
                "embedded".into(),
                ProviderConfig {
                    base_url: format!("http://127.0.0.1:{port}/v1"),
                    api_key_env: None,
                    location: None,
                    protocol: ChatProtocol::OpenaiChat,
                    media_protocol: generation_tasks::MediaProtocol::default(),
                    circuit_breaker: None,
                },
            )]),
            routes: BTreeMap::from([(
                alias,
                vec![Target {
                    provider: "embedded".into(),
                    model: "mocon-on-device".into(),
                    tools: Some(true),
                    vision: Some(false),
                    context_window: None,
                    image_generation: false,
                    video_generation: None,
                }],
            )]),
            ..Config::default()
        };
        let mut gateway = Self::new_loopback(config)?;
        let mut auth = HeaderValue::from_str(&format!("Bearer {bearer}"))?;
        auth.set_sensitive(true);
        let inner = Arc::get_mut(&mut gateway.0).context("本机模型网关已被使用")?;
        inner
            .providers
            .get_mut("embedded")
            .expect("embedded provider")
            .auth = Ok(Some(auth));
        Ok(gateway)
    }

    pub fn new_loopback(mut config: Config) -> Result<Self> {
        config
            .providers
            .retain(|_, provider| api_url(&provider.base_url).is_ok_and(|url| loopback_url(&url)));
        config.paused_providers.retain(|name| config.providers.contains_key(name));
        config.routes.retain(|_, targets| {
            targets.retain(|target| config.providers.contains_key(&target.provider));
            !targets.is_empty()
        });
        if config
            .preferred_route
            .as_ref()
            .is_some_and(|alias| !config.routes.contains_key(alias))
        {
            config.preferred_route = None;
        }
        Self::build(config, true)
    }

    fn build(mut config: Config, loopback: bool) -> Result<Self> {
        let default_route = config
            .preferred_route
            .filter(|alias| {
                config
                    .routes
                    .get(alias)
                    .and_then(|targets| targets.first())
                    .is_some_and(|target| target.generation().is_none())
            })
            .or_else(|| {
                config
                    .routes
                    .iter()
                    .find(|(_, targets)| {
                        targets
                            .first()
                            .is_some_and(|target| target.generation().is_none())
                    })
                    .map(|(alias, _)| alias.clone())
            })
            .or_else(|| config.routes.keys().next().cloned())
            .context("至少需要一个模型路由")?;
        let mut providers = BTreeMap::new();
        for (name, provider) in config.providers {
            ensure!(!name.trim().is_empty(), "供应商名称不能为空");
            let base_url =
                api_url(&provider.base_url).with_context(|| format!("{name} 的地址无效"))?;
            let protocol = provider.protocol;
            let auth = match config.provider_bearers.remove(&name) {
                Some(header) => Ok(Some(header)),
                None => provider
                    .api_key_env
                    .as_deref()
                    .map(|name| auth_from_env(name, protocol.key_header() == "authorization"))
                    .transpose()
                    .map_err(|err| err.to_string()),
            };
            providers.insert(
                name,
                Provider {
                    scope: if provider.media_protocol
                        == generation_tasks::MediaProtocol::DashscopeWan
                    {
                        format!("dashscope-wan:{base_url}")
                    } else if protocol == ChatProtocol::OpenaiChat {
                        base_url.to_string()
                    } else {
                        format!("{}:{base_url}", protocol.name())
                    },
                    location: provider.location.or_else(|| {
                        // ponytail: infer loopback only. LAN and remote endpoints may lead anywhere.
                        loopback_url(&base_url).then_some(ProviderLocation::Local)
                    }),
                    base_url,
                    protocol,
                    media_protocol: provider.media_protocol,
                    auth,
                    retry_at: Mutex::new(None),
                    circuit_breaker: provider.circuit_breaker.map(circuit_breaker::Breaker::new),
                },
            );
        }
        for (alias, targets) in &config.routes {
            ensure!(
                !alias.trim().is_empty() && !targets.is_empty(),
                "模型别名和目标不能为空"
            );
            ensure!(
                targets[0].generation().is_none() || targets.len() == 1,
                "媒体生成路由 {alias} 只接受一个上游目标"
            );
            for target in targets {
                ensure!(
                    providers.contains_key(&target.provider) && !target.model.trim().is_empty(),
                    "路由 {alias} 的目标 {}/{} 无效",
                    target.provider,
                    target.model
                );
                ensure!(
                    target.generation() == targets[0].generation()
                        && !(target.image_generation && target.video_generation.is_some()),
                    "路由 {alias} 须为同一种模型能力"
                );
                ensure!(
                    target.generation().is_none()
                        || matches!(
                            providers[&target.provider].protocol,
                            ChatProtocol::OpenaiChat | ChatProtocol::OpenaiResponses
                        ),
                    "路由 {alias} 的媒体生成供应商需要使用 Bearer 鉴权"
                );
                ensure!(
                    target.generation().is_some()
                        || providers[&target.provider].media_protocol
                            != generation_tasks::MediaProtocol::DashscopeWan,
                    "DashScope 万相供应商只能配置媒体生成路由"
                );
                ensure!(
                    target.video_generation.is_none()
                        || providers[&target.provider].media_protocol
                            == generation_tasks::MediaProtocol::DashscopeWan,
                    "视频生成路由 {alias} 需要 DashScope 万相供应商"
                );
            }
        }
        let client = LazyClient::new(90, loopback);
        let local_chat = (!loopback
            && providers
                .values()
                .any(|provider| loopback_url(&provider.base_url)))
        .then(|| LazyClient::new(90, true));
        let media_client = config
            .routes
            .values()
            .any(|targets| targets[0].generation().is_some())
            .then(|| LazyClient::new(180, loopback));
        let stats = providers
            .keys()
            .map(|id| (id.clone(), ProviderStats::default()))
            .collect();
        let usage = config
            .usage_database
            .map(usage::Ledger::start)
            .map(Arc::new);
        Ok(Self(
            Arc::new(Inner {
                client,
                local_chat,
                media_client,
                providers,
                routes: config.routes,
                default_route,
                stats: Mutex::new(stats),
                usage,
                upstream_diagnostics: config
                    .upstream_diagnostics
                    .then(|| tokio::sync::Semaphore::new(4)),
            }),
            Arc::new(config.paused_providers),
        ))
    }

    pub fn routes(&self) -> &BTreeMap<String, Vec<Target>> {
        &self.0.routes
    }

    pub fn default_route(&self) -> &str {
        &self.0.default_route
    }

    pub fn is_image_route(&self, alias: &str) -> bool {
        self.generation(alias) == Some(Generation::Image)
    }

    pub fn generation(&self, alias: &str) -> Option<Generation> {
        self.0
            .routes
            .get(alias)
            .and_then(|targets| targets[0].generation())
    }

    pub fn video_input(&self, alias: &str) -> Option<VideoInput> {
        self.0
            .routes
            .get(alias)
            .and_then(|targets| targets[0].video_generation)
    }

    pub fn is_loopback_route(&self, alias: &str) -> bool {
        self.0.routes.get(alias).is_some_and(|targets| {
            targets
                .iter()
                .all(|target| self.is_loopback_provider(&target.provider))
        })
    }

    pub fn is_loopback_provider(&self, name: &str) -> bool {
        self.0.providers.get(name).is_some_and(|provider| loopback_url(&provider.base_url))
    }

    fn provider_paused(&self, name: &str) -> bool {
        self.paused_providers().contains(name)
    }

    pub fn paused_providers(&self) -> &BTreeSet<String> {
        &self.1
    }

    pub fn with_paused_providers(&self, paused: BTreeSet<String>) -> Result<Self> {
        provider_maintenance::check_providers(&self.0.providers, &paused)?;
        // ponytail: only the policy is replaced. Existing runs keep their own policy and share provider health.
        Ok(Self(self.0.clone(), Arc::new(paused)))
    }

    pub fn can_chat(&self, alias: &str, images: bool) -> bool {
        self.can_chat_with(alias, ChatInput::Legacy { images })
    }

    pub fn can_chat_text(&self, alias: &str) -> bool {
        self.can_chat_with(alias, ChatInput::Text)
    }

    pub fn can_chat_vision(&self, alias: &str) -> bool {
        self.can_chat_with(alias, ChatInput::DeclaredVision)
    }

    fn can_chat_with(&self, alias: &str, input: ChatInput) -> bool {
        self.0.routes.get(alias).is_some_and(|targets| {
            targets.iter().enumerate().any(|(index, target)| {
                let provider = &self.0.providers[&target.provider];
                chat_capable(index, target, input)
                    && !self.provider_paused(&target.provider)
                    && provider.auth.is_ok()
            })
        })
    }

    pub fn route_scope(&self, alias: &str) -> Option<Vec<(&Target, &str)>> {
        Some(
            self.0
                .routes
                .get(alias)?
                .iter()
                .map(|target| (target, self.0.providers[&target.provider].scope.as_str()))
                .collect(),
        )
    }

    pub fn stats(&self) -> BTreeMap<String, ProviderStats> {
        let mut stats = self.0.stats.lock().unwrap().clone();
        let now = Instant::now();
        for (name, provider) in &self.0.providers {
            let stats = stats.get_mut(name).expect("registered provider");
            stats.location = provider.location;
            stats.credentials_unavailable = provider.auth.is_err();
            stats.paused = self.provider_paused(name);
            let wait = provider.retry_wait(now);
            stats.backoff_ms = (!wait.is_zero()).then(|| (wait.as_millis() as u64).max(1));
            stats.circuit_breaker = provider
                .circuit_breaker
                .as_ref()
                .map(circuit_breaker::Breaker::status);
        }
        stats
    }

    pub fn usage(&self) -> Result<Option<UsageReport>> {
        self.usage_for(UsagePeriod::All)
    }

    pub fn usage_for(&self, period: UsagePeriod) -> Result<Option<UsageReport>> {
        self.usage_report(UsageQuery {
            period,
            ..Default::default()
        })
    }

    pub fn usage_report(&self, query: UsageQuery) -> Result<Option<UsageReport>> {
        self.0
            .usage
            .as_ref()
            .map(|ledger| ledger.report(query))
            .transpose()
    }

    pub fn usage_enabled(&self) -> bool {
        self.0.usage.is_some()
    }

    pub fn upstream_diagnostics_enabled(&self) -> bool {
        self.0.upstream_diagnostics.is_some()
    }

    pub async fn probe_provider(&self, name: &str) -> Option<ProviderProbe> {
        self.model_listing(name, false, None).await
    }

    pub async fn inspect_provider(&self, input: &ProbeRequest) -> Option<ProviderProbe> {
        self.model_listing(
            &input.provider,
            input.include_models,
            input.cursor.as_deref(),
        )
        .await
    }

    pub fn chat_target_protocol(&self, alias: &str, index: usize) -> Option<ChatProtocol> {
        let target = self.0.routes.get(alias)?.get(index)?;
        target
            .generation()
            .is_none()
            .then(|| self.0.providers[&target.provider].protocol)
    }

    pub async fn probe_chat_target(
        &self,
        alias: &str,
        index: usize,
        body: Value,
    ) -> Result<Response> {
        self.probe_chat_target_with_protocol(alias, index, None, body)
            .await
    }

    async fn probe_chat_target_with_protocol(
        &self,
        alias: &str,
        index: usize,
        protocol: Option<ChatProtocol>,
        mut body: Value,
    ) -> Result<Response> {
        let configured = self
            .chat_target_protocol(alias, index)
            .context("找不到待验证的对话模型")?;
        let protocol = protocol.unwrap_or(configured);
        ensure!(
            protocol.key_header() == configured.key_header(),
            "验证须使用现有凭据格式"
        );
        let target = &self.0.routes[alias][index];
        let provider = &self.0.providers[&target.provider];
        let auth = provider.auth.as_ref().ok().context("上游凭据不可用")?;
        ensure!(body.is_object(), "验证请求须为 JSON 对象");
        body["model"] = serde_json::json!(target.model);
        if protocol == ChatProtocol::OpenaiChat
            && provider.base_url.host_str() == Some("api.openai.com")
            && let Some(limit) = body
                .as_object_mut()
                .expect("validated probe body")
                .remove("max_tokens")
        {
            body["max_completion_tokens"] = limit;
        }
        let (url, payload) = protocol
            .chat_request(
                &provider.base_url,
                &target.provider,
                &target.model,
                &body,
                true,
            )
            .context("无法按当前模型协议准备验证请求")?;
        let client = if loopback_url(&provider.base_url) {
            self.0.local_chat.as_ref().unwrap_or(&self.0.client).get()
        } else {
            self.0.client.get()
        };
        // ponytail: one request to the selected target without updating live routing state.
        provider
            .headers(client.post(url), auth.as_ref(), protocol)
            .json(&payload)
            .timeout(Duration::from_secs(15))
            .send()
            .await
            .map_err(|error| {
                anyhow::anyhow!(if error.is_timeout() {
                    "验证请求超时"
                } else {
                    "无法连接选中的上游"
                })
            })
    }

    pub async fn inspect_ollama_model(&self, model: &str) -> Result<OllamaSelection> {
        ensure!(catalog_text(model), "Ollama 模型 ID 无效");
        let provider = self
            .0
            .providers
            .get("plugin/ollama")
            .context("请先安装 Ollama 插件")?;
        ensure!(
            provider.protocol == ChatProtocol::OpenaiChat,
            "Ollama 插件需要使用 OpenAI 兼容协议"
        );
        let url = ollama_show_url(&provider.base_url).context("请使用本机 Ollama 的 /v1 地址")?;
        let auth = provider.auth.as_ref().ok().context("Ollama 凭据不可用")?;
        let client = self.0.local_chat.as_ref().unwrap_or(&self.0.client).get();
        let response = provider
            .headers(client.post(url), auth.as_ref(), provider.protocol)
            .json(&serde_json::json!({"model": model}))
            .timeout(Duration::from_secs(5))
            .send()
            .await?
            .error_for_status()?;
        let metadata: Value = serde_json::from_slice(&read_model_metadata(response).await?)?;
        let capabilities = metadata["capabilities"]
            .as_array()
            .context("Ollama 未提供模型能力，请更新 Ollama 后重试")?;
        let has = |name: &str| capabilities.iter().any(|item| item.as_str() == Some(name));
        ensure!(
            has("completion") && has("tools"),
            "请选择支持对话和工具调用的 Ollama 模型"
        );
        Ok(OllamaSelection {
            version: 1,
            base_url: provider.base_url.to_string(),
            model: model.into(),
            vision: has("vision"),
        })
    }

    async fn model_listing(
        &self,
        name: &str,
        include_models: bool,
        cursor: Option<&str>,
    ) -> Option<ProviderProbe> {
        let provider = self.0.providers.get(name)?;
        if cursor.is_some_and(|cursor| !include_models || !catalog_text(cursor)) {
            return Some(ProviderProbe::InvalidCursor);
        }
        let Ok(auth) = &provider.auth else {
            return Some(ProviderProbe::CredentialsUnavailable);
        };
        let url = provider.base_url.join("models").expect("validated API URL");
        let mut request =
            provider.headers(self.0.client.get().get(url), auth.as_ref(), provider.protocol);
        if let Some(cursor) = cursor {
            let parameter = match provider.protocol {
                ChatProtocol::Gemini => "pageToken",
                ChatProtocol::AnthropicMessages => "after_id",
                _ => "after",
            };
            request = request.query(&[(parameter, cursor)]);
        }
        let start = Instant::now();
        let result = request.timeout(Duration::from_secs(5)).send().await;
        Some(match result {
            Ok(response) if include_models && response.status().is_success() => {
                read_model_catalog(
                    response,
                    provider.protocol,
                    cursor,
                    start.elapsed().as_millis() as u64,
                )
                .await
            }
            Ok(response) => ProviderProbe::Http {
                status: response.status().as_u16(),
                latency_ms: start.elapsed().as_millis() as u64,
            },
            Err(error) if error.is_timeout() => ProviderProbe::Timeout,
            Err(_) => ProviderProbe::ConnectionFailed,
        })
    }

    pub fn report_stream_stall(&self, provider: &str) {
        if let Some(provider) = self.0.providers.get(provider) {
            provider.defer(Duration::from_secs(30));
        }
    }

    pub async fn request(
        &self,
        endpoint: Endpoint,
        body: Value,
    ) -> Result<RoutedResponse, RequestError> {
        self.request_inner(endpoint, body, None, None, |_| async { Ok(()) })
            .await
    }

    pub async fn request_chat<F: Future<Output = Result<(), String>>>(
        &self,
        body: Value,
        images: bool,
        deferred_provider: Option<&str>,
        reserve: impl FnMut(&Target) -> F,
    ) -> Result<RoutedResponse, RequestError> {
        self.request_inner(
            Endpoint::Chat,
            body,
            Some(ChatInput::Legacy { images }),
            deferred_provider,
            reserve,
        )
        .await
    }

    pub async fn request_vision_chat<F: Future<Output = Result<(), String>>>(
        &self,
        body: Value,
        deferred_provider: Option<&str>,
        reserve: impl FnMut(&Target) -> F,
    ) -> Result<RoutedResponse, RequestError> {
        self.request_inner(
            Endpoint::Chat,
            body,
            Some(ChatInput::DeclaredVision),
            deferred_provider,
            reserve,
        )
        .await
    }

    pub async fn request_text_chat<F: Future<Output = Result<(), String>>>(
        &self,
        body: Value,
        reserve: impl FnMut(&Target) -> F,
    ) -> Result<RoutedResponse, RequestError> {
        self.request_inner(Endpoint::Chat, body, Some(ChatInput::Text), None, reserve)
            .await
    }

    pub async fn request_image<F: Future<Output = Result<(), String>>>(
        &self,
        body: Value,
        reserve: impl FnMut(&Target) -> F,
    ) -> Result<RoutedResponse, RequestError> {
        let endpoint = if body["model"]
            .as_str()
            .is_some_and(|alias| self.is_async_image_route(alias))
        {
            Endpoint::ImageTasks
        } else {
            Endpoint::Images
        };
        self.request_inner(endpoint, body, None, None, reserve)
            .await
    }

    pub async fn request_video<F: Future<Output = Result<(), String>>>(
        &self,
        body: Value,
        reserve: impl FnMut(&Target) -> F,
    ) -> Result<RoutedResponse, RequestError> {
        self.request_inner(Endpoint::VideoTasks, body, None, None, reserve)
            .await
    }

    async fn request_inner<F: Future<Output = Result<(), String>>>(
        &self,
        endpoint: Endpoint,
        body: Value,
        chat_input: Option<ChatInput>,
        deferred_provider: Option<&str>,
        reserve: impl FnMut(&Target) -> F,
    ) -> Result<RoutedResponse, RequestError> {
        let alias = body["model"]
            .as_str()
            .filter(|model| !model.is_empty())
            .ok_or_else(|| RequestError::invalid(400, "model 字段必须是非空字符串".into()))?;
        let targets = self
            .0
            .routes
            .get(alias)
            .ok_or_else(|| RequestError::invalid(404, format!("未知模型 {alias}")))?;
        self.request_targets(
            endpoint,
            body,
            targets,
            chat_input,
            deferred_provider,
            reserve,
        )
        .await
    }

    async fn request_targets<F: Future<Output = Result<(), String>>>(
        &self,
        endpoint: Endpoint,
        mut body: Value,
        targets: &[Target],
        chat_input: Option<ChatInput>,
        deferred_provider: Option<&str>,
        mut reserve: impl FnMut(&Target) -> F,
    ) -> Result<RoutedResponse, RequestError> {
        let invalid = RequestError::invalid;
        let generation = endpoint.generation();
        let mut paused = false;
        let mut targets: Vec<_> = targets
            .iter()
            .enumerate()
            .filter(|(index, target)| {
                if target.generation() != generation {
                    return false;
                }
                let provider = &self.0.providers[&target.provider];
                if generation == Some(Generation::Image)
                    && (provider.media_protocol == generation_tasks::MediaProtocol::DashscopeWan)
                        != (endpoint == Endpoint::ImageTasks)
                {
                    return false;
                }
                let protocol = provider.protocol;
                if endpoint != Endpoint::Chat
                    && !matches!(
                        protocol,
                        ChatProtocol::OpenaiChat | ChatProtocol::OpenaiResponses
                    )
                {
                    return false;
                }
                // Preserve the configured primary's legacy capability inference.
                // Backups handling tool or image data must explicitly support it.
                if chat_input.is_some_and(|input| !chat_capable(*index, target, input)) {
                    return false;
                }
                let provider_paused = self.provider_paused(&target.provider);
                paused |= provider_paused;
                !provider_paused
            })
            .map(|(_, target)| target)
            .collect();
        if generation.is_some() {
            // ponytail: one dispatch until providers expose a reliable way to reconcile billed requests.
            targets.truncate(1);
        }
        if let Some(provider) = deferred_provider {
            targets.sort_by_key(|target| target.provider == provider);
        }
        if targets.is_empty() {
            if paused {
                return Err(invalid(503, "符合本次请求要求的供应商均已暂停".into()));
            }
            return Err(invalid(
                422,
                "没有符合本次请求协议或任务能力要求的模型路由".into(),
            ));
        }
        let mut attempts = Vec::new();
        let mut last_response = None;
        let mut context_rejection: Option<(&Target, Response, ChatProtocol)> = None;
        let mut config_error = None;
        let mut request_error = None;
        let mut cooldown: Option<Duration> = None;
        let mut circuit_skipped = false;
        let mut retry_delay = Duration::ZERO;
        let desktop = chat_input.is_some();
        let mut candidates = targets.iter().copied().enumerate();
        let mut retry = None;
        while !desktop || attempts.len() < 4 {
            let (index, target, retrying) = match candidates.next() {
                Some((index, target)) => (index, target, false),
                None => match retry.take() {
                    Some(target) => (targets.len(), target, true),
                    None => break,
                },
            };
            if context_rejection
                .as_ref()
                .is_some_and(|(rejected, _, _)| !target.wider_context_than(rejected))
            {
                continue;
            }
            let provider = &self.0.providers[&target.provider];
            let auth = match &provider.auth {
                Ok(auth) => auth,
                Err(err) => {
                    config_error = Some(format!("{} 的凭据不可用：{err}", target.provider));
                    continue;
                }
            };
            let wait = provider.retry_wait(Instant::now());
            let wait = if retrying {
                wait.max(retry_delay)
            } else {
                wait
            };
            if !wait.is_zero() {
                if !desktop || index + 1 < targets.len() || wait > Duration::from_secs(5) {
                    cooldown = Some(cooldown.map_or(wait, |earliest| earliest.min(wait)));
                    continue;
                }
                tokio::time::sleep(wait).await;
            }
            body["model"] = Value::String(target.model.clone());
            let (protocol, url, payload) = if endpoint == Endpoint::Chat {
                match provider.protocol.chat_request(
                    &provider.base_url,
                    &target.provider,
                    &target.model,
                    &body,
                    desktop,
                ) {
                    Ok((url, payload)) => (provider.protocol, url, payload),
                    Err(err) => {
                        request_error =
                            Some(format!("无法准备 {} 的请求：{err:#}", target.provider));
                        continue;
                    }
                }
            } else if endpoint == Endpoint::ImageTasks {
                let Some(prompt) = body["prompt"]
                    .as_str()
                    .filter(|prompt| !prompt.trim().is_empty())
                else {
                    return Err(invalid(400, "图片任务需要非空 prompt".into()));
                };
                let url = provider
                    .base_url
                    .join("services/aigc/image-generation/generation")
                    .expect("validated API URL");
                (
                    ChatProtocol::OpenaiChat,
                    url,
                    serde_json::json!({
                        "model": target.model,
                        "input": {"messages":[{"role":"user","content":[{"text":prompt}]}]},
                        "parameters": {"n":1},
                    }),
                )
            } else if endpoint == Endpoint::VideoTasks {
                let payload = generation_tasks::video_payload(&body, target)
                    .map_err(|error| invalid(400, error.to_string()))?;
                let url = provider
                    .base_url
                    .join(endpoint.path())
                    .expect("validated API URL");
                (ChatProtocol::OpenaiChat, url, payload)
            } else {
                let url = provider
                    .base_url
                    .join(endpoint.path())
                    .expect("validated API URL");
                (ChatProtocol::OpenaiChat, url, body.clone())
            };
            let permit = match &provider.circuit_breaker {
                Some(breaker) => match breaker.enter() {
                    Some(permit) => Some(permit),
                    None => {
                        circuit_skipped = true;
                        continue;
                    }
                },
                None => None,
            };
            if let Err(message) = reserve(target).await {
                return Err(RequestError {
                    status: 503,
                    message,
                    attempts,
                    retry_after_seconds: None,
                });
            }
            let client = if generation.is_some() {
                self.0
                    .media_client
                    .as_ref()
                    .expect("configured media route")
                    .get()
            } else if endpoint == Endpoint::Chat && loopback_url(&provider.base_url) {
                self.0.local_chat.as_ref().unwrap_or(&self.0.client).get()
            } else {
                self.0.client.get()
            };
            let mut request =
                provider.headers(client.post(url).json(&payload), auth.as_ref(), protocol);
            if matches!(endpoint, Endpoint::ImageTasks | Endpoint::VideoTasks) {
                request = request
                    .header("x-dashscope-async", "enable")
                    .timeout(Duration::from_secs(25));
            }
            let start = Instant::now();
            let result = if desktop {
                tokio::time::timeout(Duration::from_secs(45), request.send())
                    .await
                    .ok()
            } else {
                Some(request.send().await)
            };
            let mut failure = if self.upstream_diagnostics_enabled() {
                match &result {
                    Some(Ok(response)) => upstream_diagnostics::from_status(response.status()),
                    None => Some(UpstreamFailure::Timeout),
                    Some(Err(error)) if error.is_timeout() => Some(UpstreamFailure::Timeout),
                    Some(Err(_)) => Some(UpstreamFailure::ConnectionFailed),
                }
            } else {
                None
            };
            let mut response = result.and_then(Result::ok);
            let status = response.as_ref().map(Response::status);
            if let Some(permit) = permit {
                permit.finish(status.is_none_or(|code| {
                    code.is_server_error() || code == StatusCode::REQUEST_TIMEOUT
                }));
            }
            let latency_ms = start.elapsed().as_millis() as u64;
            let attempt_number = {
                let mut stats = self.0.stats.lock().unwrap();
                let stats = stats
                    .get_mut(&target.provider)
                    .expect("registered provider");
                stats.attempts += 1;
                stats.headers_ok += u64::from(status.is_some_and(|code| code.is_success()));
                stats.last_status = status.map(|code| code.as_u16());
                stats.last_latency_ms = latency_ms;
                stats.last_failure = failure;
                stats.attempts
            };
            if desktop && !retrying {
                retry = Some(target);
            }
            retry_delay = Duration::from_millis(400);
            let retryable = status.is_some_and(retryable_status);
            if retryable && let Some(response) = response.as_ref() {
                let retry_after = response
                    .headers()
                    .get(reqwest::header::RETRY_AFTER)
                    .and_then(|value| value.to_str().ok())
                    .and_then(|value| {
                        value
                            .parse::<u64>()
                            .map(Duration::from_secs)
                            .ok()
                            .or_else(|| {
                                httpdate::parse_http_date(value).ok().map(|time| {
                                    time.duration_since(SystemTime::now()).unwrap_or_default()
                                })
                            })
                    });
                retry_delay = retry_after.unwrap_or(retry_delay);
                if status == Some(StatusCode::TOO_MANY_REQUESTS) || retry_after.is_some() {
                    provider.defer(retry_delay.min(Duration::from_secs(24 * 3600)));
                }
            }
            if status.is_some_and(|code| code.is_client_error() || code.is_server_error())
                && let Some(slots) = &self.0.upstream_diagnostics
                && let Ok(_permit) = slots.try_acquire()
                && let Some(raw) = response.take()
            {
                let (replayed, classified) = upstream_diagnostics::inspect(raw).await;
                response = Some(replayed);
                if let Some(classified) = classified {
                    failure = Some(classified);
                    let mut stats = self.0.stats.lock().unwrap();
                    let stats = stats
                        .get_mut(&target.provider)
                        .expect("registered provider");
                    if stats.attempts == attempt_number {
                        stats.last_failure = failure;
                    }
                }
            }
            attempts.push(Attempt {
                provider: target.provider.clone(),
                model: target.model.clone(),
                status: status.map(|code| code.as_u16()),
                latency_ms,
                failure,
            });
            if let Some(response) = response {
                let code = response.status();
                if endpoint == Endpoint::Chat
                    && upstream_diagnostics::context_rejected(code, failure)
                    && candidates
                        .clone()
                        .any(|(_, next)| next.wider_context_than(target))
                {
                    // ponytail: use declared windows after an explicit rejection. Add a
                    // tokenizer only if preflight estimates prove useful across providers.
                    context_rejection = Some((target, response, protocol));
                    retry = None;
                    continue;
                }
                if !retryable
                    || !desktop && context_rejection.is_none() && index + 1 == targets.len()
                {
                    // ponytail: commit at response headers. A fallback after streaming begins
                    // would require an explicit replay policy and could duplicate inference.
                    let usage = self
                        .0
                        .usage
                        .as_ref()
                        .filter(|_| code.is_success())
                        .map(|ledger| {
                            ledger.recorder(&target.provider, &target.model, endpoint.path(), start)
                        });
                    return Ok(RoutedResponse {
                        response,
                        attempts,
                        protocol,
                        usage,
                        #[cfg(feature = "server")]
                        stream_prefix: Vec::new(),
                    });
                }
                last_response = Some((response, protocol));
            }
        }
        if let Some((response, protocol)) = context_rejection
            .map(|(_, response, protocol)| (response, protocol))
            .or_else(|| last_response.filter(|_| desktop || circuit_skipped || cooldown.is_some()))
        {
            return Ok(RoutedResponse {
                response,
                attempts,
                protocol,
                usage: None,
                #[cfg(feature = "server")]
                stream_prefix: Vec::new(),
            });
        }
        if let Some(wait) = cooldown {
            let seconds = wait.as_secs() + u64::from(wait.subsec_nanos() > 0);
            return Err(RequestError {
                status: 429,
                message: format!("模型路由正在退避，约 {seconds} 秒后可重试"),
                attempts,
                retry_after_seconds: Some(seconds),
            });
        }
        if attempts.is_empty()
            && let Some(message) = request_error
        {
            return Err(invalid(400, message));
        }
        if attempts.is_empty() && circuit_skipped {
            return Err(invalid(503, "模型上游处于熔断或恢复探测中".into()));
        }
        if attempts.is_empty()
            && let Some(message) = config_error
        {
            return Err(invalid(503, message));
        }
        Err(RequestError {
            status: 502,
            message: "模型供应商连接失败".into(),
            attempts,
            retry_after_seconds: None,
        })
    }
}

fn retryable_status(code: StatusCode) -> bool {
    code.is_server_error()
        || matches!(
            code,
            StatusCode::TOO_MANY_REQUESTS | StatusCode::REQUEST_TIMEOUT
        )
}

impl RequestError {
    fn invalid(status: u16, message: String) -> Self {
        Self {
            status,
            message,
            attempts: Vec::new(),
            retry_after_seconds: None,
        }
    }
}

#[derive(Clone, Copy)]
enum ChatInput {
    Legacy { images: bool },
    DeclaredVision,
    Text,
}

fn chat_capable(index: usize, target: &Target, input: ChatInput) -> bool {
    let default = index == 0;
    target.generation().is_none()
        && match input {
            ChatInput::Legacy { images } => {
                target.tools.unwrap_or(default) && (!images || target.vision.unwrap_or(default))
            }
            ChatInput::DeclaredVision => {
                target.tools.unwrap_or(default) && target.vision == Some(true)
            }
            ChatInput::Text => true,
        }
}

fn loopback_url(url: &Url) -> bool {
    url.host_str()
        .and_then(|host| {
            host.trim_matches(['[', ']'])
                .parse::<std::net::IpAddr>()
                .ok()
        })
        .is_some_and(|ip| ip.is_loopback())
}

fn api_url(value: &str) -> Result<Url> {
    let mut url = Url::parse(value)?;
    ensure!(
        matches!(url.scheme(), "http" | "https")
            && url.host().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none(),
        "地址必须为 HTTP(S) API 根地址"
    );
    if !url.path().ends_with('/') {
        url.path_segments_mut()
            .map_err(|_| anyhow::anyhow!("无效的 API 地址"))?
            .push("");
    }
    Ok(url)
}

pub fn bearer_from_env(name: &str) -> Result<HeaderValue> {
    auth_from_env(name, true)
}

fn auth_from_env(name: &str, bearer: bool) -> Result<HeaderValue> {
    ensure!(
        !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'),
        "无效的凭据环境变量名称"
    );
    let secret = std::env::var(name).with_context(|| format!("环境变量 {name} 不可用"))?;
    credential_header(&secret, bearer).with_context(|| format!("环境变量 {name} 无效"))
}

fn credential_header(secret: &str, bearer: bool) -> Result<HeaderValue> {
    ensure!(
        !secret.is_empty() && secret.bytes().all(|b| b.is_ascii_graphic()),
        "API 凭据为空或含有空白字符"
    );
    let value = if bearer {
        format!("Bearer {secret}")
    } else {
        secret.to_owned()
    };
    let mut header = HeaderValue::from_str(&value).context("无效的 API 凭据")?;
    header.set_sensitive(true);
    Ok(header)
}
