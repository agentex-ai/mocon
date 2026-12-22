//! Unified BYOC Personal AI Control Plane Daemon (`mocon-daemon`).
#![recursion_limit = "256"]
//!
//! Combines:
//! - DSH-style zero-privilege microkernel (`mocon-kernel`)
//! - Homelab / NAS 30s compute prober & verifiable private RAG (`mocon-compute-pool`)
//! - Magpie 3-tier waterfall billing, subscription pooling & scoped virtual keys (`mocon-billing`)
//! - Cloud egress DLP secret masking & human-in-the-loop approval inbox (`mocon-security`)
//! - 1-click external coding-agent configuration wiring (`mocon-agent-wiring`)
//! - OpenAI-compatible proxy (`/v1/models`, `/v1/chat/completions`), JSON-RPC 2.0 (`/rpc`),
//!   and built-in responsive Web Console (`/`) + Menu-Bar Tray HUD (`/hud`).

use anyhow::{Context, Result, bail};
use axum::{
    Json, Router,
    extract::{Path as AxumPath, Query as AxumQuery},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{
        Html, IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
    routing::{get, post},
};

pub mod ipc_transport;
mod mobile_workspace;
mod scenarios_and_connectors;
pub use ipc_transport::{
    DEFAULT_WINDOWS_PIPE, IpcEndpoint, IpcHttpResponse, default_ipc_endpoint, ipc_http_request,
    ipc_http_request_raw, ipc_rpc_call, serve_router_over_ipc, unique_test_ipc_endpoint,
};
pub use scenarios_and_connectors::{
    OFFICIAL_SCENARIOS, OfficialScenarioSpec, SharedEquipmentLedgerItem,
};
use axum_server::tls_rustls::RustlsConfig;
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD as BASE64_STANDARD, URL_SAFE_NO_PAD},
};
use eventsource_stream::Eventsource;
use futures_util::{SinkExt, StreamExt, future::join_all, stream};
use mocon_agent_wiring::{AgentWiringManager, ExternalAgentKind};
use mocon_billing::{
    BillingRouter, CandidateTrace, ClusterEntitlementConfig, ClusterPlanTier,
    DeclarativeRoutingPolicy, EntitlementEnforcementMode, OFFICIAL_SUBSCRIPTION_PRESETS,
    PoolMember, PoolTier, QuotaWindow, RouteRequest, RouteSelection, ScopedVirtualKey,
    classify_upstream_error, instantiate_preset_member,
};
use mocon_compute_pool::{
    ComputePool, DEFAULT_HOMELAB_PORTS, HomelabNasRagPlugin, HybridMemoryPlugin, MemoryEntry,
    ProbeOptions, anthropic_messages_to_openai_chat, compress_citations_for_cloud,
    extract_structured_document_text, gemini_generate_to_openai_chat,
    openai_chat_to_anthropic_messages, openai_chat_to_anthropic_sse_frames,
    openai_chat_to_gemini_generate, openai_chat_to_gemini_sse_frames,
    openai_chat_to_openai_responses, openai_chat_to_responses_sse_frames,
    openai_chat_to_sse_frames, openai_responses_to_openai_chat, parse_zim_articles,
};
use mocon_fabric::{
    DarkHubOutboundConfig, DarkHubOutboundHandle, DarkHubOutboundStatus, DarkRelayEdgeHub,
    DeviceCluster, DeviceGraph, DeviceRole, DeviceRoutes, EncryptedBackupEnvelope,
    EncryptedRelayEnvelope, ExternalTunnelEndpoint, ExternalTunnelTransportPlugin,
    FederatedClusterExport, FederationLink, HubTlsIdentity, KnockJoinRequest,
    LanAndMeshTransportPlugin, LocalBootstrapCredential, PairedDevice, ShortCodePairRequest,
    WebRtcSignalMessage, browse_mdns_byoc_hubs, connect_dark_hub_outbound,
    discover_local_and_mesh_interfaces, discover_overlay_mesh_peers, generate_webrtc_ice_servers,
    open_encrypted_backup_bytes, parse_easytier_peers_json, parse_tailscale_status_json,
    seal_encrypted_backup_bytes, write_local_bootstrap_file,
};
use mocon_harness::{
    AcceptancePolicy, DeliverableArtifact, DshHookBridgePlugin, GoalModePolicy, HarnessEngine,
    HitlTicket, McpSingleStringBridge, McpStdioHost, OutcomeVerdict, OutcomeVerifier, PortableRun,
    RunLifecycle, WasmHookInterceptorPlugin, WasmKvBackend, WasmOutcomeVerifierPlugin,
    WasmProtocolTranslatorPlugin, WasmSandboxLimits, WasmTextToolPlugin, compile_wasm_or_wat,
    execute_wasm_entrypoint_with_kv,
};
use mocon_kernel::{
    HookInterceptor, HookPoint, JsonRpcDaemonHost, Kernel, PluginTier, ProcessSandboxPolicy,
};
use mocon_plugin_market::{
    PluginRegistryManager, PrivatePluginRegistryFeed, PublishedPluginBundle, SEED_CATALOG,
    import_skill_markdown, import_skill_markdown_from_str,
};
use mocon_protocol::{
    ComputeLocation, ComputeNodeDescriptor, DiscoveredModel, EngineKind, HardwareTelemetry,
    HookDecision, JsonRpcError, JsonRpcRequest, JsonRpcResponse, ModelCapabilities, RagQuery,
    RiskLevel, RoutingProfile, UiContribution,
};
use mocon_sdk::{
    ProviderProtocolPlugin, RagSourcePlugin, TransportAdapterPlugin, export_go_sdk_stub,
    export_openrpc_schema, export_python_sdk_stub, export_typescript_sdk_dts,
    export_wit_world_spec, mount_plugin,
};
use mocon_security::{
    ApprovalGate, CustomDlpRule, DlpPolicyPresetConfig, DlpPrivacyPlugin,
    ExternalHitlWebhookPlugin, HitlWebhookChannel, PromptGuardPlugin, RbacAction, TeamMember,
    TeamRbacRegistry, TeamRole, sign_hitl_payload_hmac, verify_hitl_payload_hmac,
};
use mocon_store::{
    ByocStore, ControlPlaneBackupBundle, StoredNasDocument, VerifiableAuditExportBundle,
    now_epoch_secs, verify_exported_audit_bundle,
};
use mocon_system_hal::{
    OtaCheckpointMeta, StorageRingModule, SystemHalPlugin, parse_smartctl_json,
};
use mocon_workflows::{
    CodePatchApplicableVerifier, CodePatchWorkflowPlugin, DrjEvidenceCitationVerifier,
    DrjResearchWorkflowPlugin, IntentRouterPlugin, QuoteBomCoverageVerifier,
    QuoteComparisonWorkflowPlugin, ScheduledAutomationPlugin, ScheduledJobConfig,
    ValenClassifierHead, WebhookAutomationPlugin, WebhookEndpointConfig, compare_two_quotes,
    digest_drj_sources, execute_isolated_patch_and_test, verify_and_apply_isolated_patch,
};
use reqwest::Client;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    convert::Infallible,
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tokio::{
    net::TcpListener,
    sync::{Mutex, broadcast},
};

const CONSOLE_HTML: &str = include_str!("console.html");

struct MutablePoolState {
    profile: RoutingProfile,
    pool: ComputePool,
    billing: BillingRouter,
    /// Optional upstream endpoint URL per pool member ID for live `/v1/chat/completions` forwarding.
    member_endpoints: BTreeMap<String, String>,
    /// Isolated upstream provider API keys / OAuth tokens per pool member ID (never exposed in `/api/v1/state`).
    member_auth_tokens: BTreeMap<String, String>,
    device_graph: DeviceGraph,
    harness: HarnessEngine,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct PersistedMemberEndpoint {
    pub member_id: String,
    pub endpoint_url: String,
    #[serde(default)]
    pub quota_http_url: Option<String>,
}

/// Runtime-registrable `ProviderProtocolSlot` adapter mapping custom vendor JSON fields
/// to and from Mocon's normalized OpenAI Chat Completions format.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CustomProtocolTemplate {
    pub protocol_id: String,
    pub title: String,
    pub prompt_field: String,
    pub response_text_field: String,
    #[serde(default = "default_auto_model")]
    pub default_model: String,
}

fn default_auto_model() -> String {
    "auto".to_owned()
}

impl mocon_sdk::MoconPlugin for CustomProtocolTemplate {
    fn manifest(&self) -> mocon_kernel::PluginManifest {
        mocon_kernel::PluginManifest {
            id: format!("protocol-adapter-{}", self.protocol_id),
            title: self.title.clone(),
            version: "0.1.0".to_owned(),
            tier: PluginTier::Declarative,
            permissions: BTreeSet::new(),
        }
    }

    fn register(&self, scope: &mut mocon_kernel::PluginScope<'_>) -> Result<()> {
        scope.register_capability(
            format!("gateway.protocol.{}", self.protocol_id),
            1,
            BTreeMap::new(),
        )?;
        Ok(())
    }
}

impl ProviderProtocolPlugin for CustomProtocolTemplate {
    fn protocol_id(&self) -> &str {
        &self.protocol_id
    }

    fn translate_request(&self, custom_req: &Value) -> Result<Value> {
        let prompt = custom_req
            .get(&self.prompt_field)
            .and_then(Value::as_str)
            .with_context(|| format!("missing '{}' string field in custom protocol request", self.prompt_field))?;
        let model = custom_req
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or(&self.default_model);
        Ok(json!({
            "model": model,
            "messages": [{ "role": "user", "content": prompt }]
        }))
    }

    fn translate_response(&self, openai_resp: &Value) -> Result<Value> {
        let text = openai_resp["choices"][0]["message"]["content"]
            .as_str()
            .unwrap_or_default();
        let mut map = serde_json::Map::new();
        map.insert(
            "protocol_id".to_owned(),
            Value::String(self.protocol_id.clone()),
        );
        map.insert(
            self.response_text_field.clone(),
            Value::String(text.to_owned()),
        );
        map.insert(
            "model".to_owned(),
            openai_resp
                .get("model")
                .cloned()
                .unwrap_or_else(|| Value::String(self.default_model.clone())),
        );
        if let Some(usage) = openai_resp.get("usage") {
            map.insert("usage".to_owned(), usage.clone());
        }
        Ok(Value::Object(map))
    }
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
struct WebRtcTurnConfig {
    pub turn_urls: Vec<String>,
    pub turn_shared_secret: Option<String>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct PersistedDarkClusterAuth {
    pub cluster_id: String,
    pub tunnel_secret: String,
}

#[derive(Clone)]
struct StoreWasmKvBackend {
    store: ByocStore,
    plugin_id: String,
}

impl WasmKvBackend for StoreWasmKvBackend {
    fn kv_get(&self, key: &str) -> Result<Option<String>> {
        let Some(val) = self.store.plugin_get(&self.plugin_id, key)? else {
            return Ok(None);
        };
        Ok(Some(match val {
            Value::String(s) => s,
            other => other.to_string(),
        }))
    }

    fn kv_set(&self, key: &str, value: &str) -> Result<()> {
        let parsed = serde_json::from_str::<Value>(value)
            .unwrap_or_else(|_| Value::String(value.to_owned()));
        self.store.plugin_set(&self.plugin_id, key, &parsed)
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct PersistedWasmPluginSpec {
    pub plugin_id: String,
    pub title: String,
    pub slot: String,
    pub wasm_base64: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub hook_point: Option<HookPoint>,
    #[serde(default)]
    pub priority: Option<i32>,
    #[serde(default)]
    pub protocol_id: Option<String>,
    #[serde(default)]
    pub ui_contribution: Option<UiContribution>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct MobileEdgeComputeJob {
    pub job_id: String,
    pub device_id: String,
    pub model: String,
    pub openai_request: Value,
    pub created_epoch_secs: u64,
}

#[derive(Default)]
struct MobileComputeBroker {
    next_job_seq: u64,
    queues: BTreeMap<String, VecDeque<MobileEdgeComputeJob>>,
    waiters: BTreeMap<String, tokio::sync::oneshot::Sender<std::result::Result<Value, String>>>,
}

/// Shared control-plane state served across `/`, `/hud`, `/rpc`, `/api/v1/state`, and `/v1/*`.
#[derive(Clone)]
pub struct DaemonService {
    pub(crate) gateway_url: String,
    pub(crate) home_dir: PathBuf,
    local_bootstrap_file: PathBuf,
    ota_dir: PathBuf,
    pub(crate) sandbox_root: PathBuf,
    hub_identity: HubTlsIdentity,
    kernel: Kernel,
    pub(crate) store: ByocStore,
    pub(crate) nas_rag: HomelabNasRagPlugin,
    hybrid_memory: HybridMemoryPlugin,
    dlp: DlpPrivacyPlugin,
    hitl_webhooks: ExternalHitlWebhookPlugin,
    external_tunnels: ExternalTunnelTransportPlugin,
    dark_edge_hub: DarkRelayEdgeHub,
    dark_outbound: Arc<Mutex<Option<DarkHubOutboundHandle>>>,
    webrtc_turn: Arc<Mutex<WebRtcTurnConfig>>,
    custom_protocols: Arc<Mutex<BTreeMap<String, CustomProtocolTemplate>>>,
    wasm_tools: Arc<Mutex<BTreeMap<String, WasmTextToolPlugin>>>,
    wasm_protocols: Arc<Mutex<BTreeMap<String, WasmProtocolTranslatorPlugin>>>,
    mobile_compute_broker: Arc<Mutex<MobileComputeBroker>>,
    prompt_guard: PromptGuardPlugin,
    system_hal: SystemHalPlugin,
    intent_router: IntentRouterPlugin,
    webhooks: WebhookAutomationPlugin,
    scheduler: ScheduledAutomationPlugin,
    plugin_market: PluginRegistryManager,
    rpc_daemons: Arc<Mutex<BTreeMap<String, Arc<JsonRpcDaemonHost>>>>,
    mcp_hosts: Arc<Mutex<BTreeMap<String, Arc<McpStdioHost>>>>,
    approvals: ApprovalGate,
    team_rbac: TeamRbacRegistry,
    wiring: AgentWiringManager,
    events_tx: broadcast::Sender<Value>,
    pub(crate) direct_http: Client,
    cloud_http: Client,
    pub(crate) inner: Arc<Mutex<MutablePoolState>>,
}

impl DaemonService {
    /// Initializes the BYOC control plane, mounts core plugins, and rehydrates persisted SQLite state.
    pub fn new(store: ByocStore, home_dir: PathBuf, gateway_url: String) -> Result<Self> {
        mobile_workspace::init_boot_clock();
        let kernel = Kernel::new();
        let nas_rag = HomelabNasRagPlugin::new("homelab-vault");
        let hybrid_memory = HybridMemoryPlugin::new();
        let dlp = DlpPrivacyPlugin::new();
        let hitl_webhooks = ExternalHitlWebhookPlugin::new();
        let external_tunnels = ExternalTunnelTransportPlugin::new();
        let ota_dir = home_dir.join(".mocon-ota-checkpoints");
        let sandbox_root = home_dir.join(".mocon-process-sandbox");
        let prompt_guard = PromptGuardPlugin::new();
        let mesh_transport = LanAndMeshTransportPlugin::new(9443);
        let system_hal = SystemHalPlugin::new();
        let intent_router = IntentRouterPlugin::new();
        if let Some(saved_head) = store
            .load_bucket_entities::<ValenClassifierHead>("valen_heads")?
            .into_iter()
            .next()
        {
            let _ = intent_router.set_valen_head(saved_head);
        }
        let webhooks = WebhookAutomationPlugin::new();
        let scheduler = ScheduledAutomationPlugin::new();
        let plugin_market = PluginRegistryManager::new(&home_dir.join(".mocon-marketplace"))?;
        let (events_tx, _) = broadcast::channel(256);

        let hub_identity = match store
            .load_bucket_entities::<HubTlsIdentity>("hub_tls_identity")?
            .into_iter()
            .next()
        {
            Some(existing) => existing,
            None => {
                let mut sans = vec!["localhost".to_owned(), "127.0.0.1".to_owned()];
                if let Ok(parsed) = reqwest::Url::parse(&gateway_url)
                    && let Some(host) = parsed.host_str()
                    && host != "0.0.0.0"
                    && host != "::"
                    && !sans.iter().any(|s| s == host)
                {
                    sans.push(host.to_owned());
                }
                for lan_ep in discover_local_and_mesh_interfaces(9443) {
                    if let Ok(u) = reqwest::Url::parse(&lan_ep.https_url)
                        && let Some(host) = u.host_str()
                        && !sans.iter().any(|s| s == host)
                    {
                        sans.push(host.to_owned());
                    }
                }
                let generated = HubTlsIdentity::generate_self_signed(sans)?;
                store.save_bucket_entity("hub_tls_identity", "primary", &generated)?;
                generated
            }
        };

        for doc in store.load_nas_documents(Some("homelab-vault"))? {
            nas_rag.upsert_document(doc.document_path, &doc.content)?;
        }
        for mem in store.load_bucket_entities::<MemoryEntry>("hybrid_memories")? {
            hybrid_memory.restore_entry(mem)?;
        }
        for dlp_rule in store.load_bucket_entities::<CustomDlpRule>("custom_dlp_rules")? {
            dlp.upsert_custom_rule(dlp_rule)?;
        }
        if let Some(preset_cfg) = store
            .load_bucket_entities::<DlpPolicyPresetConfig>("dlp_preset_config")?
            .into_iter()
            .next()
        {
            dlp.set_preset_config(preset_cfg);
        }
        for hitl_ch in store.load_bucket_entities::<HitlWebhookChannel>("hitl_webhooks")? {
            hitl_webhooks.upsert_channel(hitl_ch)?;
        }
        for tun in store.load_bucket_entities::<ExternalTunnelEndpoint>("external_tunnels")? {
            external_tunnels.upsert_tunnel(tun)?;
        }
        let dark_edge_hub = DarkRelayEdgeHub::new();
        for auth in store.load_bucket_entities::<PersistedDarkClusterAuth>("dark_edge_clusters")? {
            let _ = dark_edge_hub.authorize_cluster(&auth.cluster_id, &auth.tunnel_secret);
        }
        let webrtc_turn_cfg = store
            .load_bucket_entities::<WebRtcTurnConfig>("webrtc_turn_config")?
            .into_iter()
            .next()
            .unwrap_or_default();
        let mut custom_protocols_map = BTreeMap::new();
        for proto in store.load_bucket_entities::<CustomProtocolTemplate>("custom_protocols")? {
            let _ = mount_plugin(&kernel, &proto);
            custom_protocols_map.insert(proto.protocol_id.clone(), proto);
        }
        for hook_cfg in store.load_bucket_entities::<WebhookEndpointConfig>("webhooks")? {
            webhooks.upsert_config(hook_cfg)?;
        }
        for job_cfg in store.load_bucket_entities::<ScheduledJobConfig>("scheduled_jobs")? {
            scheduler.restore_job(job_cfg)?;
        }
        for dsh_bundle in store.load_bucket_entities::<DshHookBridgePlugin>("dsh_hook_bundles")? {
            let _ = mount_plugin(&kernel, &dsh_bundle);
        }

        mount_plugin(&kernel, &nas_rag)?;
        mount_plugin(&kernel, &hybrid_memory)?;
        mount_plugin(&kernel, &dlp)?;
        mount_plugin(&kernel, &hitl_webhooks)?;
        mount_plugin(&kernel, &external_tunnels)?;
        mount_plugin(&kernel, &prompt_guard)?;
        mount_plugin(&kernel, &mesh_transport)?;
        mount_plugin(&kernel, &system_hal)?;
        mount_plugin(&kernel, &QuoteComparisonWorkflowPlugin)?;
        mount_plugin(&kernel, &CodePatchWorkflowPlugin)?;
        mount_plugin(&kernel, &DrjResearchWorkflowPlugin)?;
        mount_plugin(&kernel, &intent_router)?;
        mount_plugin(&kernel, &webhooks)?;
        mount_plugin(&kernel, &scheduler)?;

        for installed in plugin_market.list_installed()? {
            let _ = plugin_market.mount_installed_onto_kernel(&kernel, &installed.manifest.id);
        }

        let team_rbac = TeamRbacRegistry::new();
        for member in store.load_bucket_entities::<TeamMember>("team_members")? {
            team_rbac.upsert_member(member)?;
        }
        mount_plugin(&kernel, &team_rbac)?;

        let mut device_graph = DeviceGraph::new();
        if let Some(persisted_e2ee) = store
            .load_bucket_entities::<String>("cluster_e2ee_keys")?
            .into_iter()
            .next()
        {
            device_graph.set_cluster_e2ee_key_b64(persisted_e2ee);
        } else {
            store.save_bucket_entity(
                "cluster_e2ee_keys",
                "primary",
                &device_graph.cluster_e2ee_key_b64().to_owned(),
            )?;
        }
        for cluster in store.load_bucket_entities::<DeviceCluster>("clusters")? {
            device_graph.upsert_cluster(cluster);
        }
        for link in store.load_bucket_entities::<FederationLink>("federation_links")? {
            device_graph.restore_federation_link(link);
        }
        let persisted_devices = store.load_bucket_entities::<PairedDevice>("paired_devices")?;
        if persisted_devices.is_empty() {
            let hub_dev = PairedDevice {
                device_id: "dev-hub-local".to_owned(),
                cluster_id: "home-cluster".to_owned(),
                display_name: "本机家庭中枢 (Hub)".to_owned(),
                role: DeviceRole::HomelabServer,
                capabilities: BTreeSet::from([
                    "rag.nas.homelab-vault".to_owned(),
                    "sandbox.wasm".to_owned(),
                    "git.snapshot".to_owned(),
                ]),
                hardware: HardwareTelemetry::default(),
                routes: DeviceRoutes::default(),
                token_sha256_hex: String::new(),
                revoked: false,
                last_seen_epoch_secs: now_epoch_secs(),
            };
            store.save_bucket_entity("paired_devices", &hub_dev.device_id, &hub_dev)?;
            device_graph.upsert_device(hub_dev);
        } else {
            for dev in persisted_devices {
                device_graph.upsert_device(dev);
            }
        }

        let persisted_local_tok = store
            .load_bucket_entities::<String>("local_bootstrap_tokens")?
            .into_iter()
            .next();
        let local_owner_token = device_graph.ensure_local_owner_token(
            "dev-hub-local",
            persisted_local_tok,
            now_epoch_secs(),
        )?;
        store.save_bucket_entity("local_bootstrap_tokens", "primary", &local_owner_token)?;
        if let Some(updated_hub_dev) = device_graph.get_device("dev-hub-local") {
            store.save_bucket_entity("paired_devices", "dev-hub-local", updated_hub_dev)?;
        }
        let local_bootstrap_cred = LocalBootstrapCredential {
            gateway_url: gateway_url.clone(),
            cluster_id: "home-cluster".to_owned(),
            hub_cert_fingerprint: hub_identity.sha256_fingerprint.clone(),
            device_id: "dev-hub-local".to_owned(),
            device_bearer_token: local_owner_token,
            cluster_e2ee_key_b64: device_graph.cluster_e2ee_key_b64().to_owned(),
            updated_epoch_secs: now_epoch_secs(),
        };
        let local_bootstrap_file = write_local_bootstrap_file(&home_dir, &local_bootstrap_cred)?;

        let mut harness = HarnessEngine::new();
        harness.register_verifier(Arc::new(QuoteBomCoverageVerifier));
        harness.register_verifier(Arc::new(CodePatchApplicableVerifier));
        harness.register_verifier(Arc::new(DrjEvidenceCitationVerifier));
        for run in store.load_bucket_entities::<PortableRun>("portable_runs")? {
            harness.upsert_run(run);
        }

        let mut wasm_tools_map = BTreeMap::new();
        let mut wasm_protocols_map = BTreeMap::new();
        for spec in store.load_bucket_entities::<PersistedWasmPluginSpec>("wasm_plugins")? {
            if let Ok(raw_wasm) = BASE64_STANDARD.decode(&spec.wasm_base64) {
                let kv: Arc<dyn WasmKvBackend> = Arc::new(StoreWasmKvBackend {
                    store: store.clone(),
                    plugin_id: spec.plugin_id.clone(),
                });
                match spec.slot.as_str() {
                    "tool" => {
                        let mut plug = WasmTextToolPlugin::new(
                            spec.plugin_id.clone(),
                            spec.title.clone(),
                            spec.description.clone(),
                            raw_wasm,
                        )
                        .with_kv(kv);
                        if let Some(ui) = spec.ui_contribution.clone() {
                            plug = plug.with_ui_contribution(ui);
                        }
                        if mount_plugin(&kernel, &plug).is_ok() {
                            wasm_tools_map.insert(spec.plugin_id.clone(), plug);
                        }
                    }
                    "outcome-verifier" => {
                        if let Ok(plug) = WasmOutcomeVerifierPlugin::new(
                            spec.plugin_id.clone(),
                            spec.title.clone(),
                            &raw_wasm,
                            Some(kv),
                        ) && mount_plugin(&kernel, &plug).is_ok()
                        {
                            harness.register_verifier(Arc::new(plug));
                        }
                    }
                    "hook-interceptor" => {
                        let hp = spec.hook_point.unwrap_or(HookPoint::AgentPreTool);
                        let prio = spec.priority.unwrap_or(50);
                        if let Ok(plug) = WasmHookInterceptorPlugin::new(
                            spec.plugin_id.clone(),
                            spec.title.clone(),
                            hp,
                            prio,
                            &raw_wasm,
                            Some(kv),
                        ) {
                            let _ = mount_plugin(&kernel, &plug);
                        }
                    }
                    "provider-protocol" => {
                        let pid = spec
                            .protocol_id
                            .clone()
                            .unwrap_or_else(|| spec.plugin_id.clone());
                        if let Ok(plug) = WasmProtocolTranslatorPlugin::new(
                            spec.plugin_id.clone(),
                            spec.title.clone(),
                            pid.clone(),
                            &raw_wasm,
                            Some(kv),
                        ) && mount_plugin(&kernel, &plug).is_ok()
                        {
                            wasm_protocols_map.insert(pid, plug);
                        }
                    }
                    _ => {}
                }
            }
        }

        let profile = store.load_routing_profile()?;
        let mut pool = ComputePool::new();
        let mut billing = BillingRouter::new();
        billing.set_ledger(store.load_savings_ledger()?);
        if let Some(mut plan_cfg) = store
            .load_bucket_entities::<ClusterEntitlementConfig>("cluster_plan")?
            .into_iter()
            .next()
        {
            if !plan_cfg.verify_persisted_license_integrity(
                &hub_identity.sha256_fingerprint,
                now_epoch_secs(),
            ) {
                let _ = store.append_audit(
                    "license-integrity-guard",
                    "system",
                    "Detected invalid or tampered persisted license state; reset effective tier to Free",
                    &json!({ "hub_fingerprint": hub_identity.sha256_fingerprint }),
                );
            }
            billing.set_cluster_plan(plan_cfg);
        }
        for custom_pol in
            store.load_bucket_entities::<DeclarativeRoutingPolicy>("custom_routing_policies")?
        {
            billing.register_routing_policy(Arc::new(custom_pol));
        }
        if let Some(active_pol) = store
            .load_bucket_entities::<String>("active_routing_policy")?
            .into_iter()
            .next()
        {
            let _ = billing.set_active_custom_policy(Some(&active_pol));
        }
        let mut member_endpoints = BTreeMap::new();
        let mut member_auth_tokens = BTreeMap::new();

        for node in store.load_compute_nodes()? {
            for m in &node.models {
                member_endpoints.insert(
                    format!("{}::{}", node.node_id, m.id),
                    node.endpoint_url.clone(),
                );
            }
            pool.register_node(node, &mut billing);
        }
        for ep in store.load_bucket_entities::<PersistedMemberEndpoint>("member_endpoints")? {
            member_endpoints.insert(ep.member_id, ep.endpoint_url);
        }
        for member in store.load_pool_members()? {
            if let Ok(Some(Value::String(tok))) =
                store.plugin_get("__mocon_upstream_auth", &member.member_id)
                && !tok.trim().is_empty()
            {
                member_auth_tokens.insert(member.member_id.clone(), tok);
            }
            billing.upsert_member(member);
        }
        for vkey in store.load_virtual_keys()? {
            billing.upsert_virtual_key(vkey);
        }

        let direct_http = Client::builder()
            .user_agent("mocon-daemon/0.1")
            .no_proxy()
            .build()
            .context("failed to build direct HTTP client")?;
        let cloud_http = Client::builder()
            .user_agent("mocon-daemon/0.1")
            .build()
            .context("failed to build cloud HTTP client")?;

        Ok(Self {
            gateway_url,
            home_dir: home_dir.clone(),
            local_bootstrap_file,
            ota_dir,
            sandbox_root,
            hub_identity,
            kernel,
            store,
            nas_rag,
            hybrid_memory,
            dlp,
            hitl_webhooks,
            external_tunnels,
            dark_edge_hub,
            dark_outbound: Arc::new(Mutex::new(None)),
            webrtc_turn: Arc::new(Mutex::new(webrtc_turn_cfg)),
            custom_protocols: Arc::new(Mutex::new(custom_protocols_map)),
            wasm_tools: Arc::new(Mutex::new(wasm_tools_map)),
            wasm_protocols: Arc::new(Mutex::new(wasm_protocols_map)),
            mobile_compute_broker: Arc::new(Mutex::new(MobileComputeBroker::default())),
            prompt_guard,
            system_hal,
            intent_router,
            webhooks,
            scheduler,
            plugin_market,
            rpc_daemons: Arc::new(Mutex::new(BTreeMap::new())),
            mcp_hosts: Arc::new(Mutex::new(BTreeMap::new())),
            approvals: ApprovalGate::new(),
            team_rbac,
            wiring: AgentWiringManager::new(home_dir),
            events_tx,
            direct_http,
            cloud_http,
            inner: Arc::new(Mutex::new(MutablePoolState {
                profile,
                pool,
                billing,
                member_endpoints,
                member_auth_tokens,
                device_graph,
                harness,
            })),
        })
    }

    pub fn router(&self) -> Router {
        Router::new()
            .route("/", get(serve_console))
            .route("/hud", get(serve_console))
            .route("/mobile", get(mobile_workspace::serve_mobile_pwa))
            .route("/health", get(handle_pair_hello))
            .route("/api/v1/state", get(handle_state))
            .route("/api/v1/finops/report", get(handle_finops_report))
            .route("/api/v1/sdk/abi", get(handle_sdk_abi_export))
            .route("/api/v1/events", get(handle_sse_events))
            .route("/api/v1/audit/export", get(handle_audit_export))
            .route("/rpc", post(handle_rpc))
            .route("/v1/models", get(handle_openai_models))
            .route("/v1/chat/completions", post(handle_openai_chat))
            .route("/v1/embeddings", post(handle_openai_embeddings))
            .route("/v1/rerank", post(handle_rerank))
            .route("/v1/images/generations", post(handle_openai_images_generations))
            .route("/v1/audio/speech", post(handle_openai_audio_speech))
            .route("/v1/audio/transcriptions", post(handle_openai_audio_transcriptions))
            .route("/v1/custom/{protocol_id}", post(handle_custom_protocol_proxy))
            .route("/v1/messages", post(handle_anthropic_messages))
            .route("/v1/responses", post(handle_openai_responses))
            .route("/v1beta/models/{model_action}", post(handle_gemini_v1beta))
            .route("/v1/webhooks/{hook_id}", post(handle_incoming_webhook))
            .route("/v1/market/registry.json", get(handle_private_market_registry))
            .route("/v1/hitl/callback", post(handle_hitl_webhook_callback))
            .route("/v1/federation/export", post(handle_federation_export))
            .route("/v1/relay/send", post(handle_relay_send))
            .route("/v1/relay/poll/{device_id}", get(handle_relay_poll))
            .route("/v1/pair/hello", get(handle_pair_hello))
            .route("/v1/pair/short-code", post(handle_pair_short_code))
            .route("/v1/pair/knock", post(handle_pair_knock_submit))
            .route("/v1/pair/knock/{knock_id}", get(handle_pair_knock_poll))
            .route(
                "/v1/workspace/upload/init",
                post(handle_workspace_upload_init),
            )
            .route(
                "/v1/workspace/upload/{upload_id}/chunk",
                post(handle_workspace_upload_chunk),
            )
            .route(
                "/v1/workspace/upload/{upload_id}/complete",
                post(handle_workspace_upload_complete),
            )
            .route("/v1/workspace/blobs", get(handle_workspace_blobs_list))
            .route(
                "/v1/workspace/blobs/{sha256}",
                get(handle_workspace_blob_download),
            )
            .route("/v1/dark-tunnel/connect", get(handle_dark_tunnel_ws_upgrade))
            .route(
                "/v1/dark-tunnel/rendezvous/pair",
                post(handle_dark_tunnel_rendezvous_pair),
            )
            .route(
                "/v1/dark-tunnel/cluster/{cluster_id}/e2ee",
                post(handle_dark_tunnel_forward_e2ee),
            )
            .route(
                "/v1/dark-tunnel/cluster/{cluster_id}/rpc",
                post(handle_dark_tunnel_forward_rpc),
            )
            .route("/v1/webrtc/signal", post(handle_webrtc_signal_send))
            .route("/v1/webrtc/poll/{device_id}", get(handle_webrtc_signal_poll))
            .route("/v1/mobile/inbox", get(handle_mobile_inbox))
            .route("/v1/mobile/respond", post(handle_mobile_respond))
            .route(
                "/v1/mobile/compute/register",
                post(handle_mobile_compute_register),
            )
            .route("/v1/mobile/compute/poll", get(handle_mobile_compute_poll))
            .route(
                "/v1/mobile/compute/reply",
                post(handle_mobile_compute_reply),
            )
            .route(
                "/v1/capabilities",
                get(mobile_workspace::handle_edge_capabilities),
            )
            .route(
                "/v1/node-health",
                get(mobile_workspace::handle_edge_node_health),
            )
            .route("/v1/sync", get(mobile_workspace::handle_edge_sync))
            .route("/v1/tasks", get(mobile_workspace::handle_edge_tasks_list))
            .route(
                "/v1/tasks/{task_id}",
                get(mobile_workspace::handle_edge_task_get)
                    .patch(mobile_workspace::handle_edge_task_patch),
            )
            .route("/v1/runs", post(mobile_workspace::handle_edge_run_submit))
            .route(
                "/v1/runs/{run_id}",
                get(mobile_workspace::handle_edge_run_get),
            )
            .route(
                "/v1/notifications/inbox",
                get(mobile_workspace::handle_edge_notifications_inbox),
            )
            .route(
                "/v1/capture/requests",
                get(mobile_workspace::handle_edge_capture_requests),
            )
            .route("/v1/workers", get(mobile_workspace::handle_edge_workers))
            .route("/{endpoint_id}", get(handle_root_endpoint_status))
            .route(
                "/{endpoint_id}/{subseg}",
                get(handle_root_endpoint_sub_get).post(handle_root_endpoint_sub_post),
            )
            .with_state(self.clone())
    }

    /// Starts serving on `listener` until shutdown, advertising `_mocon-byoc._tcp.local.`
    /// via LAN mDNS and ticking 7x24 unattended scheduled automation jobs in the background.
    pub async fn serve(self, listener: TcpListener) -> Result<()> {
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        let _mdns_guard = listener.local_addr().ok().and_then(|bound| {
            mocon_fabric::MdnsByocAnnouncement::start(
                bound,
                "home-cluster",
                &self.hub_identity.sha256_fingerprint,
            )
            .ok()
        });

        let bg_svc = self.clone();
        let ticker_handle = tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(10));
            let mut ticks = 0u64;
            interval.tick().await;
            loop {
                interval.tick().await;
                ticks += 1;
                let _ = bg_svc.run_due_scheduled_jobs().await;
                let _ = bg_svc.reclaim_expired_3a_leases(None).await;
                if ticks % 3 == 0 {
                    let _ = bg_svc.check_pool_health().await;
                    let _ = bg_svc.wiring.heal_drifted(&bg_svc.gateway_url);
                }
            }
        });

        let res = axum::serve(listener, self.router())
            .await
            .context("mocon-daemon HTTP server exited with error");
        ticker_handle.abort();
        res
    }

    /// Serves the full `Agentex` AI Hub router exclusively over OS-native IPC
    /// (Unix Domain Socket `0600` on Unix/AI-Native OS, Named Pipe on Windows)
    /// with **zero inbound TCP ports** and **zero mDNS TCP broadcasts**.
    pub async fn serve_ipc(self, endpoint: &IpcEndpoint) -> Result<()> {
        let bg_svc = self.clone();
        let ticker_handle = tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(10));
            let mut ticks = 0u64;
            interval.tick().await;
            loop {
                interval.tick().await;
                ticks += 1;
                let _ = bg_svc.run_due_scheduled_jobs().await;
                let _ = bg_svc.reclaim_expired_3a_leases(None).await;
                if ticks % 3 == 0 {
                    let _ = bg_svc.check_pool_health().await;
                }
            }
        });

        let res = ipc_transport::serve_router_over_ipc(endpoint, self.router()).await;
        ticker_handle.abort();
        res
    }

    /// Starts serving native HTTPS (TLS 1.2/1.3) pinned directly to `self.hub_identity`'s
    /// ECDSA P-256 X.509 DER certificate (`sha256:<fingerprint>`).
    pub async fn serve_tls(self, std_listener: std::net::TcpListener) -> Result<()> {
        let cert_der = BASE64_STANDARD
            .decode(&self.hub_identity.cert_der_b64)
            .context("invalid base64 hub X.509 certificate DER")?;
        let key_der = BASE64_STANDARD
            .decode(&self.hub_identity.key_der_b64)
            .context("invalid base64 hub private key DER")?;
        let tls = RustlsConfig::from_der(vec![cert_der], key_der)
            .await
            .context("failed to initialize RustlsConfig from hub X.509 DER")?;

        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        let _mdns_guard = std_listener.local_addr().ok().and_then(|bound| {
            mocon_fabric::MdnsByocAnnouncement::start_with_scheme(
                bound,
                "home-cluster",
                &self.hub_identity.sha256_fingerprint,
                "https",
            )
            .ok()
        });

        let bg_svc = self.clone();
        let ticker_handle = tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(10));
            let mut ticks = 0u64;
            interval.tick().await;
            loop {
                interval.tick().await;
                ticks += 1;
                let _ = bg_svc.run_due_scheduled_jobs().await;
                let _ = bg_svc.reclaim_expired_3a_leases(None).await;
                if ticks % 3 == 0 {
                    let _ = bg_svc.check_pool_health().await;
                    let _ = bg_svc.wiring.heal_drifted(&bg_svc.gateway_url);
                }
            }
        });

        let res = axum_server::from_tcp_rustls(std_listener, tls)
            .context("failed to bind TLS listener")?
            .serve(self.router().into_make_service())
            .await
            .context("mocon-daemon HTTPS server exited with error");
        ticker_handle.abort();
        res
    }

    /// Sweeps active 3A runs for expired device leases or revoked holders, incrementing `epoch`
    /// to fence off zombie workers and seamlessly drifting runs onto online capable devices!
    pub async fn reclaim_expired_3a_leases(&self, now_override: Option<u64>) -> Result<Vec<PortableRun>> {
        let ts = now_override.unwrap_or_else(now_epoch_secs);
        let reclaimed = {
            let mut guard = self.inner.lock().await;
            let state = &mut *guard;
            let candidates = state.device_graph.devices();
            state.harness.reclaim_expired_leases(&candidates, ts)
        };
        for r in &reclaimed {
            let _ = self.store.save_bucket_entity("portable_runs", &r.run_id, r);
            let _ = self.store.append_audit(
                "3a-fault-drift",
                "harness-sweeper",
                &format!(
                    "Auto-reclaimed expired lease on {} -> {:?} (epoch={})",
                    r.run_id, r.holder_device_id, r.epoch
                ),
                &json!({
                    "run_id": r.run_id,
                    "new_holder": r.holder_device_id,
                    "new_epoch": r.epoch,
                }),
            );
            let _ = self.events_tx.send(json!({
                "type": "run_lease_drifted",
                "run_id": r.run_id,
                "new_holder": r.holder_device_id,
                "epoch": r.epoch,
                "ts": ts,
            }));
        }
        Ok(reclaimed)
    }

    /// Probes all registered compute nodes, updates `BillingRouter` member health & latency,
    /// auto-recovers restored Homelab nodes, and records offline/recovery audit alerts.
    pub async fn check_pool_health(&self) -> Result<Value> {
        let nodes: Vec<ComputeNodeDescriptor> = {
            let guard = self.inner.lock().await;
            guard.pool.nodes().cloned().collect()
        };
        let prober = mocon_compute_pool::ComputeProber::new();
        let mut results = Vec::new();

        for node in nodes {
            let (alive, latency_ms) =
                if let Some(rest) = node.endpoint_url.strip_prefix("mocon-mobile-pull://") {
                    let dev_id = rest.trim_matches('/');
                    let is_active = self
                        .inner
                        .lock()
                        .await
                        .device_graph
                        .get_device(dev_id)
                        .is_some_and(|d| !d.revoked);
                    (is_active, node.latency_ttft_ms)
                } else {
                    prober
                        .check_endpoint_alive(&node.endpoint_url, Duration::from_millis(1500))
                        .await
                };
            let prefix = format!("{}::", node.node_id);
            let mut state_changed = false;

            {
                let mut guard = self.inner.lock().await;
                let member_ids: Vec<(String, bool)> = guard
                    .billing
                    .members()
                    .into_iter()
                    .filter(|m| m.member_id.starts_with(&prefix))
                    .map(|m| (m.member_id, m.healthy))
                    .collect();
                for (mid, was_healthy) in member_ids {
                    if was_healthy != alive {
                        state_changed = true;
                    }
                    if let Some(updated) =
                        guard.billing.update_member_health(&mid, alive, latency_ms)
                    {
                        let _ = self.store.save_pool_member(&updated);
                    }
                }
            }

            if state_changed {
                let transition = if alive { "recovered online" } else { "went offline" };
                let _ = self.store.append_audit(
                    "compute-health",
                    &node.node_id,
                    &format!("Compute node '{}' {transition}", node.display_name),
                    &json!({
                        "node_id": node.node_id,
                        "healthy": alive,
                        "latency_ms": latency_ms,
                    }),
                );
                let _ = self.events_tx.send(json!({
                    "type": if alive { "node_health_changed" } else { "node_offline_alert" },
                    "node_id": node.node_id,
                    "display_name": node.display_name,
                    "healthy": alive,
                    "ts": now_epoch_secs(),
                }));
                if !alive {
                    self.dispatch_hitl_webhooks(
                        "compute.node_offline",
                        &json!({
                            "node_id": node.node_id,
                            "title": format!("Compute node '{}' went offline", node.display_name),
                            "endpoint_url": node.endpoint_url,
                        }),
                    )
                    .await;
                }
            }

            results.push(json!({
                "node_id": node.node_id,
                "display_name": node.display_name,
                "healthy": alive,
                "latency_ms": latency_ms,
            }));
        }

        Ok(json!({ "checked_nodes": results.len(), "nodes": results }))
    }

    pub fn fanout_subagents_boxed(
        &self,
        params: Value,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Value>> + Send + '_>> {
        Box::pin(async move {
            let title = params
                .get("title")
                .and_then(Value::as_str)
                .context("missing 'title'")?;
            let subtasks = params
                .get("subtasks")
                .and_then(Value::as_array)
                .cloned()
                .context("missing 'subtasks' array")?;
            if subtasks.is_empty() {
                bail!("'subtasks' array cannot be empty");
            }
            let verifier_id = params
                .get("verifier_id")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .map(str::to_owned);
            let enable_goal_mode = params
                .get("goal_mode")
                .and_then(Value::as_bool)
                .unwrap_or(true);

            let parent = self.inner.lock().await.harness.create_run(
                title,
                "dev-hub-local",
                BTreeSet::new(),
                24,
                AcceptancePolicy {
                    verifier_id,
                    goal_mode: enable_goal_mode.then(GoalModePolicy::default),
                },
                now_epoch_secs(),
            );
            let parent_id = parent.run_id.clone();
            self.store
                .save_bucket_entity("portable_runs", &parent_id, &parent)?;

            // Concurrent multi-slot fan-out across all subagents!
            let futs = subtasks.into_iter().enumerate().map(|(idx, item)| {
                let svc = self.clone();
                let pid = parent_id.clone();
                async move {
                    let (sub_title, sub_prompt, sub_nas) = match &item {
                        Value::String(s) => (
                            format!("Subagent #{} · {}", idx + 1, s),
                            s.clone(),
                            None,
                        ),
                         obj => {
                            let st = obj
                                .get("title")
                                .and_then(Value::as_str)
                                .map(str::to_owned)
                                .unwrap_or_else(|| format!("Subagent #{}", idx + 1));
                            let sp = obj
                                .get("prompt")
                                .and_then(Value::as_str)
                                .unwrap_or(&st)
                                .to_owned();
                            let sn = obj
                                .get("nas_query")
                                .and_then(Value::as_str)
                                .map(str::to_owned);
                            (st, sp, sn)
                        }
                    };
                    svc.dispatch_rpc(
                        "harness.run.execute",
                        json!({
                            "title": sub_title,
                            "prompt": sub_prompt,
                            "nas_query": sub_nas,
                            "parent_run_id": pid,
                            "goal_mode": enable_goal_mode,
                        }),
                    )
                    .await
                }
            });

            let child_outcomes = join_all(futs).await;
            let mut child_runs = Vec::new();
            let mut synthesis_sections = Vec::new();
            let mut total_citations = 0usize;

            for (idx, res) in child_outcomes.into_iter().enumerate() {
                let out = res?;
                let child_run: PortableRun = serde_json::from_value(out["run"].clone())?;
                let cid = child_run.run_id.clone();
                let (updated_parent, updated_child) = self
                    .inner
                    .lock()
                    .await
                    .harness
                    .link_subagent_run(&parent_id, &cid)?;
                self.store
                    .save_bucket_entity("portable_runs", &parent_id, &updated_parent)?;
                self.store
                    .save_bucket_entity("portable_runs", &cid, &updated_child)?;

                let content = updated_child
                    .verified_deliverable
                    .as_ref()
                    .or(updated_child.candidate_deliverable.as_ref())
                    .map(|a| {
                        total_citations += a.verified_citations_count;
                        a.content.clone()
                    })
                    .unwrap_or_default();
                synthesis_sections.push(format!(
                    "## Subagent {} (`{}` · {})\n{}",
                    idx + 1,
                    cid,
                    updated_child.title,
                    content
                ));
                child_runs.push(updated_child);
            }

            let combined_md = format!(
                "# Parallel Subagent Synthesis: {title}\n\n{}",
                synthesis_sections.join("\n\n---\n\n")
            );
            let candidate = DeliverableArtifact::new_text(
                "subagent-synthesis.md",
                "text/markdown",
                combined_md,
                total_citations,
            );
            let (final_parent, verdict) =
                self.inner.lock().await.harness.evaluate_turn_outcome(
                    &parent_id,
                    "dev-hub-local",
                    parent.epoch,
                    Some(candidate),
                    now_epoch_secs(),
                )?;
            self.store
                .save_bucket_entity("portable_runs", &parent_id, &final_parent)?;

            let attribution = {
                let guard = self.inner.lock().await;
                guard
                    .billing
                    .run_attributions()
                    .into_iter()
                    .find(|a| a.root_run_id == parent_id)
            };

            Ok(json!({
                "parent_run": final_parent,
                "verdict": verdict,
                "child_runs": child_runs,
                "attribution": attribution,
            }))
        })
    }

    pub fn run_due_scheduled_jobs(
        &self,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Value>> + Send + '_>> {
        Box::pin(async move {
            let due_jobs = self.scheduler.claim_due_jobs(now_epoch_secs())?;
            let mut executed = Vec::new();
            for job in due_jobs {
                self.store
                    .save_bucket_entity("scheduled_jobs", &job.job_id, &job)?;
                let run_out = self
                    .dispatch_rpc(
                        "harness.run.execute",
                        json!({
                            "title": format!("Schedule · {}", job.title),
                            "prompt": job.prompt,
                            "nas_query": job.nas_query,
                            "verifier_id": job.verifier_id,
                            "goal_mode": job.goal_mode,
                        }),
                    )
                    .await?;
                if let Some(run_id) = run_out["run"]["run_id"].as_str()
                    && let Some(updated_job) =
                        self.scheduler.record_job_run(&job.job_id, run_id.to_owned())?
                {
                    self.store.save_bucket_entity(
                        "scheduled_jobs",
                        &updated_job.job_id,
                        &updated_job,
                    )?;
                }
                executed.push(json!({
                    "job_id": job.job_id,
                    "result": run_out,
                }));
            }
            if !executed.is_empty() {
                let _ = self.events_tx.send(json!({
                    "type": "scheduled_jobs_executed",
                    "count": executed.len(),
                    "ts": now_epoch_secs(),
                }));
            }
            Ok(json!({
                "executed_count": executed.len(),
                "runs": executed,
            }))
        })
    }

    /// Asynchronously dispatches HMAC-SHA256 signed HITL / Approval notifications to all configured
    /// external IM / mobile push webhook bridges (`SecurityAndHitlSlot`).
    pub async fn dispatch_hitl_webhooks(&self, event_kind: &str, payload: &Value) {
        let channels: Vec<HitlWebhookChannel> = self
            .hitl_webhooks
            .list_channels()
            .into_iter()
            .filter(|c| c.enabled)
            .collect();
        for ch in channels {
            let formatted =
                ExternalHitlWebhookPlugin::format_for_platform(&ch.platform, event_kind, payload);
            let Ok(raw_bytes) = serde_json::to_vec(&formatted) else {
                continue;
            };
            let signature = sign_hitl_payload_hmac(&ch.shared_secret, &raw_bytes);
            let use_direct =
                mocon_compute_pool::normalize_and_classify_endpoint(&ch.webhook_url)
                    .map(|(_, loc)| loc.is_user_owned_infrastructure())
                    .unwrap_or(false);
            let client = if use_direct {
                self.direct_http.clone()
            } else {
                self.cloud_http.clone()
            };
            let _ = client
                .post(&ch.webhook_url)
                .header(header::CONTENT_TYPE, "application/json")
                .header("x-mocon-hitl-channel", &ch.channel_id)
                .header("x-mocon-hitl-signature", signature)
                .timeout(Duration::from_secs(5))
                .body(raw_bytes)
                .send()
                .await;
        }
    }

    pub fn list_ota_checkpoints(&self) -> Result<Vec<OtaCheckpointMeta>> {
        if !self.ota_dir.exists() {
            return Ok(Vec::new());
        }
        let mut list = Vec::new();
        for entry in std::fs::read_dir(&self.ota_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("json")
                && let Ok(raw) = std::fs::read_to_string(&path)
                && let Ok(parsed) = serde_json::from_str::<Value>(&raw)
                && let Some(meta_val) = parsed.get("meta")
                && let Ok(meta) = serde_json::from_value::<OtaCheckpointMeta>(meta_val.clone())
            {
                list.push(meta);
            }
        }
        list.sort_by(|a, b| {
            b.created_at_epoch_secs
                .cmp(&a.created_at_epoch_secs)
                .then_with(|| b.checkpoint_id.cmp(&a.checkpoint_id))
        });
        Ok(list)
    }

    pub fn create_ota_checkpoint(&self, label: &str) -> Result<OtaCheckpointMeta> {
        std::fs::create_dir_all(&self.ota_dir)?;
        let bundle = self.store.export_backup_bundle()?;
        let ts = now_epoch_secs();
        let short_hash = &bundle.payload_sha256[..8.min(bundle.payload_sha256.len())];
        let checkpoint_id = format!("ota-{ts}-{short_hash}");
        let meta = OtaCheckpointMeta {
            checkpoint_id: checkpoint_id.clone(),
            label: label.to_owned(),
            created_at_epoch_secs: ts,
            payload_sha256: bundle.payload_sha256.clone(),
        };
        let file_path = self.ota_dir.join(format!("{checkpoint_id}.json"));
        let serialized = serde_json::to_string_pretty(&json!({
            "meta": meta,
            "bundle": bundle,
        }))?;
        std::fs::write(file_path, serialized)?;

        // Bound to latest 16 OTA checkpoints
        let all = self.list_ota_checkpoints()?;
        if all.len() > 16 {
            for stale in all.into_iter().skip(16) {
                let _ = std::fs::remove_file(
                    self.ota_dir.join(format!("{}.json", stale.checkpoint_id)),
                );
            }
        }
        Ok(meta)
    }

    pub async fn atomic_ota_rollback(&self, checkpoint_id: &str) -> Result<OtaCheckpointMeta> {
        let safe_id: String = checkpoint_id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect();
        let file_path = self.ota_dir.join(format!("{safe_id}.json"));
        let raw = std::fs::read_to_string(&file_path)
            .with_context(|| format!("unknown OTA checkpoint '{checkpoint_id}'"))?;
        let parsed: Value = serde_json::from_str(&raw)?;
        let meta: OtaCheckpointMeta = serde_json::from_value(parsed["meta"].clone())?;
        let bundle: ControlPlaneBackupBundle = serde_json::from_value(parsed["bundle"].clone())?;

        // Atomically verifies SHA-256 and replaces SQLite tables in a single transaction
        self.store.import_backup_bundle(&bundle)?;

        // Rehydrate in-memory state seamlessly
        for doc in &bundle.nas_documents {
            if doc.collection_id == "homelab-vault" {
                let _ = self
                    .nas_rag
                    .upsert_document(doc.document_path.clone(), &doc.content);
            }
        }
        for existing_rule in self.dlp.list_custom_rules() {
            self.dlp.remove_custom_rule(&existing_rule.rule_id);
        }
        for rule in self
            .store
            .load_bucket_entities::<CustomDlpRule>("custom_dlp_rules")?
        {
            let _ = self.dlp.upsert_custom_rule(rule);
        }

        let restored_plan = self
            .store
            .load_bucket_entities::<ClusterEntitlementConfig>("cluster_plan")?
            .into_iter()
            .next()
            .unwrap_or_default();
        let restored_policy = self
            .store
            .load_bucket_entities::<String>("active_routing_policy")?
            .into_iter()
            .next();

        {
            let mut guard = self.inner.lock().await;
            let state = &mut *guard;
            state.profile = bundle.routing_profile;
            state.pool = ComputePool::new();
            state.billing = BillingRouter::new();
            state.billing.set_ledger(bundle.savings_ledger);
            state.billing.set_cluster_plan(restored_plan);
            let _ = state
                .billing
                .set_active_custom_policy(restored_policy.as_deref());
            state.member_endpoints.clear();
            for node in bundle.compute_nodes {
                for m in &node.models {
                    state.member_endpoints.insert(
                        format!("{}::{}", node.node_id, m.id),
                        node.endpoint_url.clone(),
                    );
                }
                state.pool.register_node(node, &mut state.billing);
            }
            for member in bundle.pool_members {
                state.billing.upsert_member(member);
            }
            for vkey in bundle.virtual_keys {
                state.billing.upsert_virtual_key(vkey);
            }
        }

        self.store.append_audit(
            "ota-rollback",
            "system-hal",
            &format!("Atomically rolled back control plane to OTA checkpoint '{}'", meta.checkpoint_id),
            &serde_json::to_value(&meta)?,
        )?;
        Ok(meta)
    }

    async fn apply_imported_backup_bundle(&self, bundle: ControlPlaneBackupBundle) -> Result<Value> {
        let payload_sha256 = bundle.payload_sha256.clone();
        self.store.import_backup_bundle(&bundle)?;

        for doc in &bundle.nas_documents {
            if doc.collection_id == "homelab-vault" {
                let _ = self
                    .nas_rag
                    .upsert_document(doc.document_path.clone(), &doc.content);
            }
        }
        for existing_rule in self.dlp.list_custom_rules() {
            self.dlp.remove_custom_rule(&existing_rule.rule_id);
        }
        for rule in self
            .store
            .load_bucket_entities::<CustomDlpRule>("custom_dlp_rules")?
        {
            let _ = self.dlp.upsert_custom_rule(rule);
        }
        for member in self.store.load_bucket_entities::<TeamMember>("team_members")? {
            let _ = self.team_rbac.upsert_member(member);
        }

        let restored_plan = self
            .store
            .load_bucket_entities::<ClusterEntitlementConfig>("cluster_plan")?
            .into_iter()
            .next()
            .unwrap_or_default();
        let restored_custom_policies = self
            .store
            .load_bucket_entities::<DeclarativeRoutingPolicy>("custom_routing_policies")?;
        let restored_active_policy = self
            .store
            .load_bucket_entities::<String>("active_routing_policy")?
            .into_iter()
            .next();
        let restored_member_eps = self
            .store
            .load_bucket_entities::<PersistedMemberEndpoint>("member_endpoints")?;
        let restored_clusters = self
            .store
            .load_bucket_entities::<DeviceCluster>("clusters")?;
        let restored_devices = self
            .store
            .load_bucket_entities::<PairedDevice>("paired_devices")?;
        let restored_runs = self
            .store
            .load_bucket_entities::<PortableRun>("portable_runs")?;

        {
            let mut guard = self.inner.lock().await;
            let state = &mut *guard;
            state.profile = bundle.routing_profile;
            state.pool = ComputePool::new();
            state.billing = BillingRouter::new();
            state.billing.set_ledger(bundle.savings_ledger);
            state.billing.set_cluster_plan(restored_plan);
            for pol in restored_custom_policies {
                state.billing.register_routing_policy(Arc::new(pol));
            }
            let _ = state
                .billing
                .set_active_custom_policy(restored_active_policy.as_deref());
            state.member_endpoints.clear();
            for node in bundle.compute_nodes {
                for m in &node.models {
                    state.member_endpoints.insert(
                        format!("{}::{}", node.node_id, m.id),
                        node.endpoint_url.clone(),
                    );
                }
                state.pool.register_node(node, &mut state.billing);
            }
            for ep in restored_member_eps {
                state
                    .member_endpoints
                    .insert(ep.member_id, ep.endpoint_url);
            }
            for member in bundle.pool_members {
                state.billing.upsert_member(member);
            }
            for vkey in bundle.virtual_keys {
                state.billing.upsert_virtual_key(vkey);
            }
            for cl in restored_clusters {
                state.device_graph.upsert_cluster(cl);
            }
            for dev in restored_devices {
                state.device_graph.upsert_device(dev);
            }
            for run in restored_runs {
                state.harness.upsert_run(run);
            }
        }

        self.store.append_audit(
            "backup",
            "owner",
            "Imported verified control-plane backup bundle",
            &json!({ "payload_sha256": payload_sha256 }),
        )?;
        Ok(json!({ "restored": true, "payload_sha256": payload_sha256 }))
    }

    async fn attach_rpc_daemon_bridges(&self, host: Arc<JsonRpcDaemonHost>) -> Result<()> {
        let hook_points: Vec<HookPoint> = host.hook_points().to_vec();
        let verifier_ids: Vec<String> = host.verifier_ids().to_vec();
        if hook_points.is_empty() && verifier_ids.is_empty() {
            return Ok(());
        }
        let tx = spawn_rpc_sync_bridge_worker(host.clone());
        let plugin_id = host.plugin_id().to_owned();
        for hp in hook_points {
            let bridge = Arc::new(RpcDaemonHookBridge { tx: tx.clone() });
            self.kernel.attach_scoped_hook(&plugin_id, hp, 90, bridge)?;
        }
        if !verifier_ids.is_empty() {
            let mut guard = self.inner.lock().await;
            for vid in verifier_ids {
                guard
                    .harness
                    .register_verifier(Arc::new(RpcDaemonOutcomeVerifier {
                        id: vid,
                        tx: tx.clone(),
                    }));
            }
        }
        Ok(())
    }

    pub async fn register_mobile_edge_compute(
        &self,
        device_id: &str,
        display_name: Option<&str>,
        model_id: &str,
        context_window: u32,
        vision: bool,
    ) -> Result<ComputeNodeDescriptor> {
        let cluster_id = {
            let guard = self.inner.lock().await;
            let dev = guard
                .device_graph
                .get_device(device_id)
                .with_context(|| format!("unknown paired device '{device_id}'"))?;
            if dev.revoked {
                bail!("paired device '{device_id}' is revoked");
            }
            dev.cluster_id.clone()
        };
        let node_id = format!("mobile-edge-{device_id}");
        let endpoint_url = format!("mocon-mobile-pull://{device_id}/");
        let label = display_name
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("Mobile On-Device NPU ({device_id})"));
        let descriptor = ComputeNodeDescriptor {
            node_id: node_id.clone(),
            cluster_id,
            display_name: label,
            endpoint_url: endpoint_url.clone(),
            engine: EngineKind::OpenAiCompatible,
            location: ComputeLocation::LanHomelab,
            latency_ttft_ms: Some(45),
            throughput_tps: Some(28.0),
            protocol_diagnostic: None,
            hardware: HardwareTelemetry::default(),
            models: vec![DiscoveredModel {
                id: model_id.trim().to_owned(),
                parameter_size: Some("on-device".to_owned()),
                quantization: Some("npu-int4".to_owned()),
                capabilities: ModelCapabilities {
                    chat: true,
                    streaming: false,
                    tool_calling: true,
                    single_string_tool_bridge: true,
                    vision,
                    context_window: Some(context_window.max(2048)),
                    ..ModelCapabilities::default()
                },
            }],
        };

        self.store.save_compute_node(&descriptor)?;
        let member_key = format!("{node_id}::{}", model_id.trim());
        self.store.save_bucket_entity(
            "member_endpoints",
            &member_key,
            &PersistedMemberEndpoint {
                member_id: member_key.clone(),
                endpoint_url: endpoint_url.clone(),
                quota_http_url: None,
            },
        )?;
        {
            let mut guard = self.inner.lock().await;
            let state = &mut *guard;
            state.member_endpoints.insert(member_key, endpoint_url);
            state.pool.register_node(descriptor.clone(), &mut state.billing);
            for m in state.billing.members() {
                if m.member_id.starts_with(&format!("{node_id}::")) {
                    let _ = self.store.save_pool_member(&m);
                }
            }
        }
        self.store.append_audit(
            "mobile-edge-compute",
            device_id,
            &format!(
                "Registered mobile on-device model '{}' into Tier-1 $0 pool",
                model_id.trim()
            ),
            &json!({ "node_id": node_id, "model_id": model_id.trim() }),
        )?;
        Ok(descriptor)
    }

    async fn evaluate_virtual_key_budget_alerts(&self, key_id: &str) {
        let vk_opt = {
            let guard = self.inner.lock().await;
            guard
                .billing
                .virtual_keys()
                .into_iter()
                .find(|k| k.key_id == key_id)
        };
        let Some(vk) = vk_opt else {
            return;
        };
        let _ = self.store.save_virtual_key(&vk);

        for (window, spent, cap_opt) in [
            ("daily", vk.spent_today_micros, vk.daily_budget_micros),
            ("monthly", vk.spent_month_micros, vk.monthly_budget_micros),
        ] {
            let Some(cap) = cap_opt.filter(|c| *c > 0) else {
                continue;
            };
            let pct = (spent.saturating_mul(100)) / cap;
            let level_opt = if spent >= cap {
                Some("hard_limit_100")
            } else if pct >= 80 {
                Some("soft_warn_80")
            } else {
                None
            };
            let state_key = format!("{key_id}:{window}");
            let Some(level) = level_opt else {
                // Reset state if budget was raised above 80%
                let _ = self
                    .store
                    .plugin_set("__mocon_budget_alert_state", &state_key, &Value::Null);
                continue;
            };
            if let Ok(Some(Value::String(prev))) =
                self.store.plugin_get("__mocon_budget_alert_state", &state_key)
                && prev == level
            {
                continue;
            }
            let _ = self.store.plugin_set(
                "__mocon_budget_alert_state",
                &state_key,
                &Value::String(level.to_owned()),
            );

            let ts = now_epoch_secs();
            let alert_id = format!("bgt-{key_id}-{window}-{level}-{ts}");
            let alert_val = json!({
                "alert_id": alert_id,
                "key_id": vk.key_id,
                "label": vk.label,
                "window": window,
                "level": level,
                "utilization_percent": pct,
                "spent_micros": spent,
                "budget_micros": cap,
                "created_at_epoch_secs": ts,
            });
            let _ = self
                .store
                .save_bucket_entity("budget_alerts", &alert_id, &alert_val);
            let _ = self.store.append_audit(
                "finops-budget-alert",
                &vk.key_id,
                &format!(
                    "Scoped virtual key '{}' ({}) crossed {}% {} budget threshold",
                    vk.key_id, vk.label, pct, window
                ),
                &alert_val,
            );
            let _ = self.events_tx.send(json!({
                "type": "budget_threshold_alert",
                "alert": alert_val,
                "ts": ts,
            }));
            self.dispatch_hitl_webhooks(
                "billing.budget_threshold",
                &json!({
                    "key_id": vk.key_id,
                    "title": format!("Virtual Key '{}' reached {}% of {} budget", vk.label, pct, window),
                    "level": level,
                    "spent_micros": spent,
                    "budget_micros": cap,
                }),
            )
            .await;
        }
    }

    pub async fn snapshot_json(&self) -> Result<Value> {
        let guard = self.inner.lock().await;
        let nodes: Vec<_> = guard.pool.nodes().cloned().collect();
        let pool_members = guard.billing.members();
        let virtual_keys = guard.billing.virtual_keys();
        let ledger = guard.billing.ledger().clone();
        let finops_analytics = guard.billing.analytics_report();
        let run_attributions = guard.billing.run_attributions();
        let recent_replays = guard.billing.recent_replays();
        let routing_policies = guard.billing.list_routing_policies();
        let active_custom_routing_policy = guard.billing.active_custom_policy().map(str::to_owned);
        let configured_auth_members: Vec<String> =
            guard.member_auth_tokens.keys().cloned().collect();
        let cluster_plan = guard.billing.cluster_plan().summary();
        let profile = guard.profile;
        let clusters = guard.device_graph.clusters();
        let paired_devices = guard.device_graph.devices();
        let active_short_codes = guard
            .device_graph
            .active_short_code_invites(now_epoch_secs());
        let pending_knocks = guard.device_graph.list_pending_knocks(now_epoch_secs());
        let federation_links = guard.device_graph.federation_links();
        let relay_pending_count = guard.device_graph.relay_pending_count();
        let runs = guard.harness.list_runs();
        let verifiers = guard.harness.verifiers();
        drop(guard);

        let custom_protocols: Vec<CustomProtocolTemplate> = self
            .custom_protocols
            .lock()
            .await
            .values()
            .cloned()
            .collect();
        let dark_hub_status = self
            .dark_outbound
            .lock()
            .await
            .as_ref()
            .map(|h| h.status())
            .unwrap_or_default();
        let dark_edge_tunnels = self.dark_edge_hub.list_active_tunnels();

        let active_runs_cnt = runs
            .iter()
            .filter(|r| r.state == RunLifecycle::Running)
            .count();
        let cylinder_hub = self.system_hal.snapshot();
        let cylinder_screen = self.system_hal.render_status_screen(
            profile,
            pool_members.len(),
            ledger.total_saved_micros(),
            active_runs_cnt,
        );

        let ui_contributions = self.kernel.ui_contributions(None);
        let mut plugin_kv_settings = BTreeMap::new();
        for contrib in &ui_contributions {
            if !plugin_kv_settings.contains_key(&contrib.plugin_id)
                && let Ok(Some(val)) = self.store.plugin_get(&contrib.plugin_id, "settings")
            {
                plugin_kv_settings.insert(contrib.plugin_id.clone(), val);
            }
        }

        Ok(json!({
            "gateway_url": self.gateway_url,
            "hub_cert_fingerprint": self.hub_identity.sha256_fingerprint,
            "profile": profile,
            "cluster_plan": cluster_plan,
            "routing_policies": routing_policies,
            "active_custom_routing_policy": active_custom_routing_policy,
            "subscription_presets": OFFICIAL_SUBSCRIPTION_PRESETS,
            "configured_auth_members": configured_auth_members,
            "nodes": nodes,
            "pool_members": pool_members,
            "virtual_keys": virtual_keys,
            "ledger": ledger,
            "finops_analytics": finops_analytics,
            "run_attributions": run_attributions,
            "recent_replays": recent_replays,
            "clusters": clusters,
            "paired_devices": paired_devices,
            "active_short_codes": active_short_codes,
            "pending_knocks": pending_knocks,
            "workspace_blobs": self.store.list_workspace_blobs(None).unwrap_or_default(),
            "local_bootstrap_path": self.local_bootstrap_file.to_string_lossy(),
            "federation_links": federation_links,
            "webhooks": self.webhooks.list_webhooks(),
            "hitl_webhooks": self.hitl_webhooks.list_channels(),
            "external_tunnels": self.external_tunnels.list_tunnels(),
            "dark_hub_status": dark_hub_status,
            "dark_edge_tunnels": dark_edge_tunnels,
            "dark_edge_rendezvous_count": self.dark_edge_hub.active_rendezvous_count(),
            "trusted_publishers": self.plugin_market.list_trusted_publishers().unwrap_or_default(),
            "granted_plugin_permissions": self.plugin_market.list_all_granted_permissions().unwrap_or_default(),
            "custom_dlp_rules": self.dlp.list_custom_rules(),
            "dlp_presets": self.dlp.preset_config(),
            "custom_protocols": custom_protocols,
            "ota_checkpoints": self.list_ota_checkpoints().unwrap_or_default(),
            "scheduled_jobs": self.scheduler.list_jobs(),
            "mesh_interfaces": discover_local_and_mesh_interfaces(9443),
            "official_scenarios": OFFICIAL_SCENARIOS,
            "shared_equipment_ledger": self.list_shared_equipment_ledger().unwrap_or_default(),
            "runs": runs,
            "outcome_verifiers": verifiers,
            "team_members": self.team_rbac.list_members(),
            "cylinder_hub": cylinder_hub,
            "cylinder_screen": cylinder_screen,
            "market_catalog": SEED_CATALOG,
            "market_installed": self.plugin_market.list_installed()?,
            "plugins": self.kernel.mounted_plugins(),
            "capabilities": self.kernel.capabilities(),
            "tools": self.kernel.tools(),
            "ui_contributions": ui_contributions,
            "plugin_kv_settings": plugin_kv_settings,
            "pending_approvals": self.approvals.list(true),
            "critical_quorum": self.approvals.critical_quorum(),
            "agent_wiring": self.wiring.inspect_all(&self.gateway_url),
            "nas_doc_count": self.nas_rag.document_count(),
            "hybrid_memory_count": self.hybrid_memory.count(),
            "relay_pending_count": relay_pending_count,
            "dlp_redactions_total": self.dlp.redactions_total(),
            "prompt_guard_blocked_total": self.prompt_guard.blocked_total(),
            "audit_chain": self.store.verify_audit_chain()?,
            "recent_audits": self.store.recent_audits(20)?,
        }))
    }

    async fn discover_advertised_endpoints(&self) -> Vec<String> {
        let mut eps: Vec<String> = self
            .external_tunnels
            .discover_https_endpoints()
            .unwrap_or_default();
        if let Some(dark_url) = self
            .dark_outbound
            .lock()
            .await
            .as_ref()
            .map(|h| h.status())
            .filter(|st| st.connected)
            .and_then(|st| st.public_ingress_url)
            && !eps.contains(&dark_url)
        {
            eps.insert(0, dark_url);
        }
        // In Zero-Inbound-Port IPC mode (`pipe://...` or `unix://...`), no inbound TCP port is open:
        // cross-device pairing & sync go strictly over outbound relay rendezvous + dynamic WebRTC hole-punching.
        if self.gateway_url.starts_with("pipe://") || self.gateway_url.starts_with("unix://") {
            return eps;
        }
        let parsed_gw = reqwest::Url::parse(&self.gateway_url).ok();
        let bound_port = parsed_gw
            .as_ref()
            .and_then(reqwest::Url::port_or_known_default)
            .unwrap_or(9527);
        let scheme = parsed_gw
            .as_ref()
            .map(reqwest::Url::scheme)
            .unwrap_or("http");
        for lan_ep in discover_local_and_mesh_interfaces(bound_port) {
            let url = if scheme == "http" {
                lan_ep.https_url.replacen("https://", "http://", 1)
            } else {
                lan_ep.https_url
            };
            if !eps.contains(&url) {
                eps.push(url);
            }
        }
        let is_unspecified_gw = parsed_gw
            .as_ref()
            .and_then(reqwest::Url::host_str)
            .map(|h| h == "0.0.0.0" || h == "::" || h == "[::]")
            .unwrap_or(false);
        if !is_unspecified_gw && !eps.contains(&self.gateway_url) {
            eps.push(self.gateway_url.clone());
        }
        eps
    }

    /// Dispatches a JSON-RPC 2.0 control method.
    pub fn dispatch_rpc<'a>(
        &'a self,
        method: &'a str,
        params: Value,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Value>> + Send + 'a>> {
        Box::pin(async move {
            match method {
                "system.status" => self.snapshot_json().await,

            "profile.set" => {
                let raw = params
                    .get("profile")
                    .cloned()
                    .context("missing 'profile' parameter")?;
                let profile: RoutingProfile =
                    serde_json::from_value(raw).context("invalid routing profile")?;
                {
                    let mut guard = self.inner.lock().await;
                    guard.profile = profile;
                }
                self.store.save_routing_profile(profile)?;
                self.store.append_audit(
                    "routing",
                    "console",
                    &format!("Switched routing profile to {profile:?}"),
                    &json!({ "profile": profile }),
                )?;
                Ok(json!({ "profile": profile }))
            }

            "pool.onboard" => {
                let url = params
                    .get("url")
                    .and_then(Value::as_str)
                    .context("missing 'url'")?;
                let cluster_id = params
                    .get("cluster_id")
                    .and_then(Value::as_str)
                    .unwrap_or("homelab-default")
                    .to_owned();
                let display_name = params
                    .get("display_name")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned);
                let bearer_token = params
                    .get("bearer_token")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned);

                let opts = ProbeOptions {
                    cluster_id,
                    display_name,
                    bearer_token,
                    ..ProbeOptions::default()
                };

                let prober = mocon_compute_pool::ComputeProber::new();
                let descriptor = prober.probe_endpoint(url, &opts).await?;
                self.store.save_compute_node(&descriptor)?;

                {
                    let mut guard = self.inner.lock().await;
                    let state = &mut *guard;
                    for m in &descriptor.models {
                        state.member_endpoints.insert(
                            format!("{}::{}", descriptor.node_id, m.id),
                            descriptor.endpoint_url.clone(),
                        );
                    }
                    state.pool.register_node(descriptor.clone(), &mut state.billing);
                    for m in state.billing.members() {
                        if m.member_id.starts_with(&format!("{}::", descriptor.node_id)) {
                            let _ = self.store.save_pool_member(&m);
                        }
                    }
                }

                self.store.append_audit(
                    "compute-pool",
                    "prober",
                    &format!("Onboarded BYOC compute node {}", descriptor.display_name),
                    &json!({ "node_id": descriptor.node_id, "models": descriptor.models.len() }),
                )?;
                Ok(serde_json::to_value(descriptor)?)
            }

            "pool.scan_local" => {
                let host = params
                    .get("host")
                    .and_then(Value::as_str)
                    .unwrap_or("127.0.0.1");
                let prober = mocon_compute_pool::ComputeProber::new();
                let mut discovered_nodes = Vec::new();

                for (port, _) in DEFAULT_HOMELAB_PORTS {
                    let candidate_url = format!("http://{host}:{port}");
                    let fast_opts = ProbeOptions {
                        total_budget: Duration::from_secs(3),
                        per_request_timeout: Duration::from_millis(1200),
                        ..ProbeOptions::default()
                    };
                    if let Ok(desc) = prober.probe_endpoint(&candidate_url, &fast_opts).await {
                        self.store.save_compute_node(&desc)?;
                        let mut guard = self.inner.lock().await;
                        let state = &mut *guard;
                        for m in &desc.models {
                            state.member_endpoints.insert(
                                format!("{}::{}", desc.node_id, m.id),
                                desc.endpoint_url.clone(),
                            );
                        }
                        state.pool.register_node(desc.clone(), &mut state.billing);
                        discovered_nodes.push(desc);
                    }
                }
                Ok(serde_json::to_value(discovered_nodes)?)
            }

            "pool.health_check" => self.check_pool_health().await,

            "model.connectors.discover" => self.discover_upstream_connectors().await,

            "model.connectors.connect" => self.connect_upstream_source(params).await,

            "agentex.hub.status" => self.discover_agentex_hub_status().await,

            "agentex.hub.run_pack" => self.invoke_agentex_pack(params).await,

            "agentex.endpoint.status" => self.get_hub_public_endpoint_status().await,

            "agentex.endpoint.rotate" => Box::pin(self.rotate_hub_public_endpoint(params)).await,

            "agentex.network.status" => self.get_self_hosted_network_status().await,

            "agentex.network.configure" => Box::pin(self.configure_self_hosted_network(params)).await,

            "agentex.network.deploy_bundle" => self.generate_self_hosted_deploy_bundle(),

            "agentex.distribute.create" => self.create_distribution_share(params).await,

            "agentex.distribute.list" => {
                Ok(serde_json::to_value(self.list_distribution_shares()?)?)
            }

            "agentex.distribute.read_range" => self.read_distribution_share_range(params),

            "agentex.distribute.revoke" => self.revoke_distribution_share(params),

            "scenario.catalog" => Ok(serde_json::to_value(OFFICIAL_SCENARIOS)?),

            "scenario.execute" => self.execute_official_scenario(params).await,

            "ledger.list_items" => Ok(serde_json::to_value(self.list_shared_equipment_ledger()?)?),

            "ledger.upsert_item" => {
                let asset_id = params
                    .get("asset_id")
                    .and_then(Value::as_str)
                    .context("missing 'asset_id'")?
                    .to_owned();
                let name = params
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or(&asset_id)
                    .to_owned();
                let category = params
                    .get("category")
                    .and_then(Value::as_str)
                    .unwrap_or("设备资产")
                    .to_owned();
                let assigned_endpoint = params
                    .get("assigned_endpoint")
                    .and_then(Value::as_str)
                    .unwrap_or("dev-hub-local")
                    .to_owned();
                let status = params
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or("在役")
                    .to_owned();
                let location = params
                    .get("location")
                    .and_then(Value::as_str)
                    .unwrap_or("家庭中心")
                    .to_owned();
                let updated_by = params
                    .get("updated_by")
                    .and_then(Value::as_str)
                    .unwrap_or(&assigned_endpoint)
                    .to_owned();
                let saved = self.upsert_shared_equipment_ledger(SharedEquipmentLedgerItem {
                    asset_id,
                    name,
                    category,
                    assigned_endpoint,
                    status,
                    location,
                    updated_by,
                    updated_epoch_secs: now_epoch_secs(),
                })?;
                Ok(serde_json::to_value(saved)?)
            }

            "billing.upsert_member" => {
                let member_id = params
                    .get("member_id")
                    .and_then(Value::as_str)
                    .context("missing 'member_id'")?
                    .to_owned();
                let model = params
                    .get("model")
                    .and_then(Value::as_str)
                    .context("missing 'model'")?
                    .to_owned();
                let tier: PoolTier = params
                    .get("tier")
                    .cloned()
                    .map(serde_json::from_value)
                    .transpose()?
                    .unwrap_or(PoolTier::SubscriptionAllowance);
                let limit_units = params
                    .get("limit_units")
                    .and_then(Value::as_u64)
                    .unwrap_or(500);
                let reset_hours = params
                    .get("reset_hours")
                    .and_then(Value::as_u64)
                    .unwrap_or(5);
                let endpoint_url = params
                    .get("endpoint_url")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                let api_key = params
                    .get("api_key")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned);

                let location = match tier {
                    PoolTier::LocalZeroCost => ComputeLocation::LanHomelab,
                    PoolTier::SubscriptionAllowance => ComputeLocation::CloudSubscription,
                    PoolTier::PayPerTokenByok => ComputeLocation::CloudByok,
                };
                let quota_window = (tier == PoolTier::SubscriptionAllowance).then(|| QuotaWindow {
                    used_units: 0,
                    limit_units,
                    reset_at_epoch_secs: now_epoch_secs() + reset_hours.saturating_mul(3600),
                });
                let member = PoolMember {
                    member_id: member_id.clone(),
                    model,
                    tier,
                    location,
                    capabilities: ModelCapabilities {
                        chat: true,
                        streaming: true,
                        tool_calling: true,
                        single_string_tool_bridge: true,
                        vision: true,
                        context_window: Some(200_000),
                        ..ModelCapabilities::default()
                    },
                    healthy: true,
                    cooldown_until_epoch_secs: None,
                    latency_ttft_ms: 280,
                    estimated_cost_micros_per_1m: if tier == PoolTier::PayPerTokenByok {
                        4_000_000
                    } else {
                        0
                    },
                    benchmark_market_micros_per_1m: 5_000_000,
                    quota_window,
                };
                self.store.save_pool_member(&member)?;
                if let Some(ref ep) = endpoint_url {
                    self.store.save_bucket_entity(
                        "member_endpoints",
                        &member_id,
                        &PersistedMemberEndpoint {
                            member_id: member_id.clone(),
                            endpoint_url: ep.clone(),
                            quota_http_url: None,
                        },
                    )?;
                }
                if let Some(ref key) = api_key {
                    self.store.plugin_set(
                        "__mocon_upstream_auth",
                        &member_id,
                        &Value::String(key.clone()),
                    )?;
                }
                {
                    let mut guard = self.inner.lock().await;
                    if let Some(ep) = endpoint_url {
                        guard.member_endpoints.insert(member_id.clone(), ep);
                    }
                    if let Some(key) = api_key {
                        guard.member_auth_tokens.insert(member_id, key);
                    }
                    guard.billing.upsert_member(member.clone());
                }
                Ok(serde_json::to_value(member)?)
            }

            "billing.presets.list" => Ok(serde_json::to_value(OFFICIAL_SUBSCRIPTION_PRESETS)?),

            "billing.presets.onboard" => {
                let preset_id = params
                    .get("preset_id")
                    .and_then(Value::as_str)
                    .context("missing 'preset_id'")?;
                let account_alias = params.get("account_alias").and_then(Value::as_str);
                let model_override = params.get("model").and_then(Value::as_str);
                let limit_units = params.get("limit_units").and_then(Value::as_u64);
                let endpoint_override = params.get("endpoint_url").and_then(Value::as_str);
                let api_key = params
                    .get("api_key")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned);

                let (member, normalized_ep, default_quota_url) = instantiate_preset_member(
                    preset_id,
                    account_alias,
                    model_override,
                    limit_units,
                    endpoint_override,
                    now_epoch_secs(),
                )?;
                let member_id = member.member_id.clone();
                self.store.save_pool_member(&member)?;
                self.store.save_bucket_entity(
                    "member_endpoints",
                    &member_id,
                    &PersistedMemberEndpoint {
                        member_id: member_id.clone(),
                        endpoint_url: normalized_ep.clone(),
                        quota_http_url: default_quota_url.clone(),
                    },
                )?;
                if let Some(ref key) = api_key {
                    self.store.plugin_set(
                        "__mocon_upstream_auth",
                        &member_id,
                        &Value::String(key.clone()),
                    )?;
                }
                {
                    let mut guard = self.inner.lock().await;
                    guard
                        .member_endpoints
                        .insert(member_id.clone(), normalized_ep.clone());
                    if let Some(key) = api_key.clone() {
                        guard.member_auth_tokens.insert(member_id.clone(), key);
                    }
                    guard.billing.upsert_member(member.clone());
                }
                self.store.append_audit(
                    "billing-preset",
                    "owner",
                    &format!("Onboarded compliant provider preset '{preset_id}' as '{member_id}'"),
                    &json!({
                        "preset_id": preset_id,
                        "member_id": member_id,
                        "endpoint_url": normalized_ep,
                        "has_api_key": api_key.is_some(),
                    }),
                )?;
                Ok(json!({
                    "member": member,
                    "endpoint_url": normalized_ep,
                    "quota_http_url": default_quota_url,
                    "has_api_key": api_key.is_some(),
                }))
            }

            "billing.quota.poll_http" => {
                let member_id = params
                    .get("member_id")
                    .and_then(Value::as_str)
                    .context("missing 'member_id'")?;
                let explicit_url = params
                    .get("quota_url")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned);

                let (auth_tok, base_ep) = {
                    let guard = self.inner.lock().await;
                    (
                        guard.member_auth_tokens.get(member_id).cloned(),
                        guard.member_endpoints.get(member_id).cloned(),
                    )
                };
                let persisted_quota_url = self
                    .store
                    .load_bucket_entities::<PersistedMemberEndpoint>("member_endpoints")?
                    .into_iter()
                    .find(|e| e.member_id == member_id)
                    .and_then(|e| e.quota_http_url);
                let quota_url = explicit_url
                    .or(persisted_quota_url)
                    .or_else(|| base_ep.map(|b| format!("{}quota", b.trim_end_matches('/')).replace("/v1quota", "/v1/quota")))
                    .context("missing 'quota_url' and no default quota endpoint configured for member")?;

                let use_direct = mocon_compute_pool::normalize_and_classify_endpoint(&quota_url)
                    .map(|(_, loc)| loc.is_user_owned_infrastructure())
                    .unwrap_or(false);
                let client = if use_direct {
                    &self.direct_http
                } else {
                    &self.cloud_http
                };
                let mut req = client.get(&quota_url).timeout(Duration::from_secs(12));
                if let Some(ref tok) = auth_tok {
                    req = req.bearer_auth(tok);
                }
                let resp = req
                    .send()
                    .await
                    .with_context(|| format!("failed to poll HTTP quota endpoint '{quota_url}'"))?;
                if !resp.status().is_success() {
                    bail!("HTTP quota endpoint '{}' returned {}", quota_url, resp.status());
                }
                let payload: Value = resp.json().await.context("invalid JSON from HTTP quota endpoint")?;

                // Support both OpenRouter `{ "data": { "usage": f64, "limit": Option<f64> } }`
                // and Mocon/Coding-Plan `{ "used_units": u64, "limit_units": u64, "reset_at_epoch_secs": u64 }`
                let (used_units, limit_units, reset_at, healthy) =
                    if let Some(or_data) = payload.get("data").and_then(Value::as_object) {
                        let used = or_data
                            .get("usage")
                            .and_then(Value::as_f64)
                            .map(|u| (u * 100.0).round().max(0.0) as u64)
                            .unwrap_or(0);
                        let lim = or_data
                            .get("limit")
                            .and_then(Value::as_f64)
                            .map(|l| (l * 100.0).round().max(1.0) as u64)
                            .unwrap_or(10_000);
                        (used, lim, now_epoch_secs() + 30 * 86_400, used < lim)
                    } else {
                        let used = payload
                            .get("used_units")
                            .and_then(Value::as_u64)
                            .unwrap_or(0);
                        let lim = payload
                            .get("limit_units")
                            .and_then(Value::as_u64)
                            .unwrap_or(100)
                            .max(1);
                        let reset = payload
                            .get("reset_at_epoch_secs")
                            .and_then(Value::as_u64)
                            .unwrap_or_else(|| now_epoch_secs() + 3600);
                        let ok = payload
                            .get("healthy")
                            .and_then(Value::as_bool)
                            .unwrap_or(used < lim);
                        (used, lim, reset, ok)
                    };

                let updated = self.inner.lock().await.billing.sync_quota_window(
                    member_id,
                    QuotaWindow {
                        used_units,
                        limit_units,
                        reset_at_epoch_secs: reset_at,
                    },
                    healthy,
                    now_epoch_secs(),
                )?;
                self.store.save_pool_member(&updated)?;
                Ok(serde_json::to_value(updated)?)
            }

            "billing.quota.poll_all_rpc" => {
                let daemons: Vec<(String, Arc<JsonRpcDaemonHost>)> = self
                    .rpc_daemons
                    .lock()
                    .await
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                let mut refreshed = Vec::new();
                for (plugin_id, host) in daemons {
                    for member_id in host.quota_adapter_members() {
                        if let Ok(poll_res) = host
                            .call("mocon.quota.poll", Some(json!({ "member_id": member_id })))
                            .await
                        {
                            let used_units = poll_res
                                .get("used_units")
                                .and_then(Value::as_u64)
                                .unwrap_or(0);
                            let limit_units = poll_res
                                .get("limit_units")
                                .and_then(Value::as_u64)
                                .unwrap_or(100)
                                .max(1);
                            let reset_at = poll_res
                                .get("reset_at_epoch_secs")
                                .and_then(Value::as_u64)
                                .unwrap_or_else(|| now_epoch_secs() + 3600);
                            let healthy = poll_res
                                .get("healthy")
                                .and_then(Value::as_bool)
                                .unwrap_or(true);
                            if let Ok(updated) = self.inner.lock().await.billing.sync_quota_window(
                                member_id,
                                QuotaWindow {
                                    used_units,
                                    limit_units,
                                    reset_at_epoch_secs: reset_at,
                                },
                                healthy,
                                now_epoch_secs(),
                            ) {
                                let _ = self.store.save_pool_member(&updated);
                                refreshed.push(json!({
                                    "plugin_id": plugin_id,
                                    "member_id": member_id,
                                    "quota_window": updated.quota_window,
                                }));
                            }
                        }
                    }
                }
                Ok(json!({ "refreshed": refreshed }))
            }

            "billing.routing_policy.upsert" => {
                let activate = params
                    .get("activate")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let policy: DeclarativeRoutingPolicy = serde_json::from_value(params)
                    .context("invalid DeclarativeRoutingPolicy JSON payload")?;
                let policy_id = policy.id.clone();
                self.store
                    .save_bucket_entity("custom_routing_policies", &policy_id, &policy)?;
                {
                    let mut guard = self.inner.lock().await;
                    guard
                        .billing
                        .register_routing_policy(Arc::new(policy.clone()));
                    if activate {
                        guard.billing.set_active_custom_policy(Some(&policy_id))?;
                        self.store
                            .save_bucket_entity("active_routing_policy", "primary", &policy_id)?;
                    }
                }
                self.store.append_audit(
                    "routing-policy",
                    "owner",
                    &format!("Registered declarative RoutingPolicySlot '{}'", policy.id),
                    &serde_json::to_value(&policy)?,
                )?;
                Ok(json!({
                    "registered": true,
                    "policy": policy,
                    "activated": activate,
                }))
            }

            "billing.upsert_key" => {
                let key_id = params
                    .get("key_id")
                    .and_then(Value::as_str)
                    .context("missing 'key_id'")?
                    .to_owned();
                let label = params
                    .get("label")
                    .and_then(Value::as_str)
                    .unwrap_or("scoped-agent")
                    .to_owned();
                let daily_budget_micros = params
                    .get("daily_budget_micros")
                    .and_then(Value::as_u64);
                let monthly_budget_micros = params
                    .get("monthly_budget_micros")
                    .and_then(Value::as_u64);
                let force_privacy_strict = params
                    .get("force_privacy_strict")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let allowed_models: BTreeSet<String> = params
                    .get("allowed_models")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                let owner_member_id = params
                    .get("owner_member_id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned);

                let vkey = ScopedVirtualKey {
                    key_id,
                    label,
                    daily_budget_micros,
                    spent_today_micros: 0,
                    monthly_budget_micros,
                    spent_month_micros: 0,
                    force_privacy_strict,
                    allowed_models,
                    owner_member_id,
                };
                self.store.save_virtual_key(&vkey)?;
                self.inner.lock().await.billing.upsert_virtual_key(vkey.clone());
                Ok(serde_json::to_value(vkey)?)
            }

            "billing.preview_route" => {
                let context_window = params
                    .get("context_window")
                    .and_then(Value::as_u64)
                    .map(|v| v as u32);
                let tool_calling = params
                    .get("tool_calling")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let session_id = params.get("session_id").and_then(Value::as_str);
                let virtual_key_id = params.get("virtual_key_id").and_then(Value::as_str);

                let mut guard = self.inner.lock().await;
                let profile = guard.profile;
                let sel = guard.billing.select_route(&RouteRequest {
                    virtual_key_id,
                    session_id,
                    profile,
                    required_capabilities: ModelCapabilities {
                        chat: true,
                        tool_calling,
                        context_window,
                        ..ModelCapabilities::default()
                    },
                    now_epoch_secs: now_epoch_secs(),
                })?;
                Ok(serde_json::to_value(sel)?)
            }

            "rag.upsert" => {
                let path = params
                    .get("path")
                    .and_then(Value::as_str)
                    .context("missing 'path'")?;
                let content = params
                    .get("content")
                    .and_then(Value::as_str)
                    .context("missing 'content'")?;
                let sha256 = self.nas_rag.upsert_document(path, content)?;
                self.store.save_nas_document(&StoredNasDocument {
                    collection_id: "homelab-vault".to_owned(),
                    document_path: path.to_owned(),
                    sha256: sha256.clone(),
                    content: content.to_owned(),
                })?;
                Ok(json!({ "path": path, "sha256": sha256 }))
            }

            "rag.index_dir" => {
                let dir = params
                    .get("dir")
                    .and_then(Value::as_str)
                    .context("missing 'dir'")?;
                let max_files = params
                    .get("max_files")
                    .and_then(Value::as_u64)
                    .unwrap_or(200) as usize;
                let max_file_bytes = params
                    .get("max_file_bytes")
                    .and_then(Value::as_u64)
                    .unwrap_or(2 * 1024 * 1024);

                let (updated, skipped, changed_docs) =
                    self.nas_rag
                        .index_directory(Path::new(dir), max_files, max_file_bytes)?;
                for (rel_path, sha256, content) in changed_docs {
                    self.store.save_nas_document(&StoredNasDocument {
                        collection_id: "homelab-vault".to_owned(),
                        document_path: rel_path,
                        sha256,
                        content,
                    })?;
                }
                self.store.append_audit(
                    "nas-rag",
                    "indexer",
                    &format!("Indexed NAS directory '{dir}' (updated={updated}, skipped={skipped})"),
                    &json!({ "dir": dir, "updated": updated, "skipped": skipped }),
                )?;
                Ok(json!({
                    "dir": dir,
                    "updated": updated,
                    "skipped": skipped,
                    "total_documents": self.nas_rag.document_count()
                }))
            }

            "rag.query" => {
                let query = params
                    .get("query")
                    .and_then(Value::as_str)
                    .context("missing 'query'")?;
                let top_k = params
                    .get("top_k")
                    .and_then(Value::as_u64)
                    .unwrap_or(5) as usize;
                let hits = self.nas_rag.search(&RagQuery {
                    collection_id: "homelab-vault".to_owned(),
                    query: query.to_owned(),
                    top_k,
                    privacy_strict: true,
                })?;
                for hit in &hits {
                    if !self.nas_rag.verify_citation(hit)? {
                        bail!("SHA-256 citation integrity verification failed for {}", hit.document_path);
                    }
                }
                Ok(serde_json::to_value(hits)?)
            }

            "rag.zim.ingest" => {
                let archive_name = params
                    .get("archive_name")
                    .and_then(Value::as_str)
                    .unwrap_or("offline.zim")
                    .trim_matches('/');
                let zim_bytes = if let Some(b64) = params.get("zim_base64").and_then(Value::as_str)
                {
                    BASE64_STANDARD
                        .decode(b64.trim())
                        .context("invalid 'zim_base64'")?
                } else if let Some(fp) = params.get("file_path").and_then(Value::as_str) {
                    std::fs::read(fp)
                        .with_context(|| format!("failed to read ZIM archive '{fp}'"))?
                } else {
                    bail!("missing 'zim_base64' or 'file_path' in rag.zim.ingest");
                };
                let articles = parse_zim_articles(&zim_bytes)?;
                let mut ingested = 0usize;
                for art in articles {
                    let vpath = format!("zim://{archive_name}/{}", art.url);
                    let content = format!("# {}\n{}", art.title, art.body_text);
                    let sha256 = self.nas_rag.upsert_document(vpath.clone(), &content)?;
                    self.store.save_nas_document(&StoredNasDocument {
                        collection_id: "homelab-vault".to_owned(),
                        document_path: vpath,
                        sha256,
                        content,
                    })?;
                    ingested += 1;
                }
                self.store.append_audit(
                    "nas-rag-zim",
                    "indexer",
                    &format!("Ingested {ingested} offline Kiwix ZIM articles from '{archive_name}'"),
                    &json!({ "archive_name": archive_name, "articles_ingested": ingested }),
                )?;
                Ok(json!({
                    "archive_name": archive_name,
                    "articles_ingested": ingested,
                    "total_documents": self.nas_rag.document_count(),
                }))
            }

            "rag.doc.ingest_binary" => {
                let path = params
                    .get("path")
                    .and_then(Value::as_str)
                    .context("missing 'path'")?;
                let b64 = params
                    .get("content_base64")
                    .and_then(Value::as_str)
                    .context("missing 'content_base64'")?;
                let raw = BASE64_STANDARD
                    .decode(b64.trim())
                    .context("invalid 'content_base64'")?;
                let ext = Path::new(path)
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("");
                let extracted = extract_structured_document_text(ext, &raw)?;
                if extracted.trim().is_empty() {
                    bail!("no extractable text found in '{path}'");
                }
                let sha256 = self.nas_rag.upsert_document(path, &extracted)?;
                self.store.save_nas_document(&StoredNasDocument {
                    collection_id: "homelab-vault".to_owned(),
                    document_path: path.to_owned(),
                    sha256: sha256.clone(),
                    content: extracted.clone(),
                })?;
                Ok(json!({
                    "path": path,
                    "sha256": sha256,
                    "extracted_chars": extracted.len(),
                }))
            }

            "intent.valen.load_head" => {
                let head: ValenClassifierHead = serde_json::from_value(params)
                    .context("invalid ValenClassifierHead JSON payload")?;
                self.intent_router.set_valen_head(head.clone())?;
                self.store
                    .save_bucket_entity("valen_heads", "active", &head)?;
                self.store.append_audit(
                    "valen-router",
                    "owner",
                    &format!("Loaded VALEN classifier head '{}'", head.model_id),
                    &json!({ "model_id": head.model_id, "labels": head.labels }),
                )?;
                Ok(json!({
                    "loaded": true,
                    "model_id": head.model_id,
                    "labels": head.labels,
                    "confidence_threshold": head.confidence_threshold,
                }))
            }

            "intent.classify" => {
                let prompt = params
                    .get("prompt")
                    .and_then(Value::as_str)
                    .context("missing 'prompt'")?;
                let prev_turn = params.get("prev_turn").and_then(Value::as_str);
                let valen = self.intent_router.classify_valen(prompt, prev_turn);
                let hook_decision = self
                    .kernel
                    .dispatch_hook(HookPoint::AgentIntentResolve, params)?;
                Ok(json!({
                    "valen_prediction": valen,
                    "hook_decision": hook_decision,
                }))
            }

            "security.request_approval" => {
                let source_agent = params
                    .get("source_agent")
                    .and_then(Value::as_str)
                    .unwrap_or("external-agent");
                let action = params
                    .get("action")
                    .and_then(Value::as_str)
                    .unwrap_or("tool.execute");
                let prompt = params
                    .get("prompt")
                    .and_then(Value::as_str)
                    .unwrap_or("Approve high-risk action?");
                let risk_level: RiskLevel = params
                    .get("risk_level")
                    .cloned()
                    .map(serde_json::from_value)
                    .transpose()?
                    .unwrap_or(RiskLevel::High);
                let item =
                    self.approvals
                        .request_approval(source_agent, action, prompt, risk_level)?;
                let item_val = serde_json::to_value(&item)?;
                self.store.append_audit(
                    "approval",
                    source_agent,
                    &format!("Requested approval #{}: {action}", item.id),
                    &item_val,
                )?;
                self.dispatch_hitl_webhooks("approval.requested", &item_val)
                    .await;
                Ok(item_val)
            }

            "security.decide_approval" => {
                let id = params
                    .get("id")
                    .and_then(Value::as_u64)
                    .context("missing 'id'")?;
                let approve = params
                    .get("approve")
                    .and_then(Value::as_bool)
                    .context("missing 'approve'")?;
                let actor = params
                    .get("actor")
                    .and_then(Value::as_str)
                    .unwrap_or("owner");
                self.team_rbac
                    .authorize(actor, RbacAction::ApproveHighRiskHitl, None)?;
                let item = self.approvals.decide(id, approve, actor)?;
                self.store.append_audit(
                    "approval",
                    actor,
                    &format!("Approval #{id} -> {:?}", item.status),
                    &serde_json::to_value(&item)?,
                )?;
                Ok(serde_json::to_value(item)?)
            }

            "team.set_critical_quorum" => {
                let quorum = params
                    .get("quorum")
                    .and_then(Value::as_u64)
                    .context("missing 'quorum'")? as usize;
                if quorum > 1 {
                    self.inner
                        .lock()
                        .await
                        .billing
                        .cluster_plan()
                        .check_tier_gate_at(
                            "team-multi-admin-quorum",
                            ClusterPlanTier::Team,
                            now_epoch_secs(),
                        )?;
                }
                self.approvals.set_critical_quorum(quorum);
                self.store.append_audit(
                    "team-rbac",
                    "owner",
                    &format!("Set critical approval quorum to {}", self.approvals.critical_quorum()),
                    &json!({ "critical_quorum": self.approvals.critical_quorum() }),
                )?;
                Ok(json!({ "critical_quorum": self.approvals.critical_quorum() }))
            }

            "billing.sync_quota_window" => {
                let member_id = params
                    .get("member_id")
                    .and_then(Value::as_str)
                    .context("missing 'member_id'")?;
                let used_units = params
                    .get("used_units")
                    .and_then(Value::as_u64)
                    .context("missing 'used_units'")?;
                let limit_units = params
                    .get("limit_units")
                    .and_then(Value::as_u64)
                    .context("missing 'limit_units'")?;
                let reset_at_epoch_secs = params
                    .get("reset_at_epoch_secs")
                    .and_then(Value::as_u64)
                    .unwrap_or_else(|| now_epoch_secs() + 3600);
                let healthy = params
                    .get("healthy")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);

                let updated = self.inner.lock().await.billing.sync_quota_window(
                    member_id,
                    QuotaWindow {
                        used_units,
                        limit_units,
                        reset_at_epoch_secs,
                    },
                    healthy,
                    now_epoch_secs(),
                )?;
                self.store.save_pool_member(&updated)?;
                Ok(serde_json::to_value(updated)?)
            }

            "audit.verify_chain" => {
                let report = self.store.verify_audit_chain()?;
                Ok(serde_json::to_value(report)?)
            }

            "audit.export_verifiable" => {
                let bundle = self.store.export_verifiable_audit_bundle()?;
                Ok(serde_json::to_value(bundle)?)
            }

            "audit.verify_export_bundle" => {
                let raw = params
                    .get("bundle")
                    .cloned()
                    .unwrap_or_else(|| params.clone());
                let bundle: VerifiableAuditExportBundle = serde_json::from_value(raw)
                    .context("invalid VerifiableAuditExportBundle JSON")?;
                let report = verify_exported_audit_bundle(&bundle);
                Ok(serde_json::to_value(report)?)
            }

            "system.backup.export" => {
                let bundle = self.store.export_backup_bundle()?;
                Ok(serde_json::to_value(bundle)?)
            }

            "system.backup.export_encrypted" => {
                let passphrase = params.get("passphrase").and_then(Value::as_str);
                let bundle = self.store.export_backup_bundle()?;
                let raw_bytes = serde_json::to_vec(&bundle)?;
                let cluster_key = self
                    .inner
                    .lock()
                    .await
                    .device_graph
                    .cluster_e2ee_key_b64()
                    .to_owned();
                let sealed = seal_encrypted_backup_bytes(
                    &raw_bytes,
                    &cluster_key,
                    passphrase,
                    now_epoch_secs(),
                )?;
                self.store.append_audit(
                    "backup-encrypted",
                    "owner",
                    &format!("Exported ChaCha20-Poly1305 encrypted backup ({})", sealed.key_mode),
                    &json!({
                        "key_mode": sealed.key_mode,
                        "payload_sha256": bundle.payload_sha256,
                    }),
                )?;
                Ok(serde_json::to_value(sealed)?)
            }

            "system.backup.import_encrypted" => {
                let passphrase = params.get("passphrase").and_then(Value::as_str);
                let raw_env = params
                    .get("encrypted_bundle")
                    .cloned()
                    .unwrap_or_else(|| params.clone());
                let enc: EncryptedBackupEnvelope = serde_json::from_value(raw_env)
                    .context("invalid EncryptedBackupEnvelope JSON")?;
                let cluster_key = self
                    .inner
                    .lock()
                    .await
                    .device_graph
                    .cluster_e2ee_key_b64()
                    .to_owned();
                let plain_bytes = open_encrypted_backup_bytes(&enc, &cluster_key, passphrase)?;
                let bundle: ControlPlaneBackupBundle = serde_json::from_slice(&plain_bytes)
                    .context("decrypted backup payload is not a valid ControlPlaneBackupBundle")?;
                self.apply_imported_backup_bundle(bundle).await
            }

            "system.backup.import" => {
                let raw = params
                    .get("bundle")
                    .cloned()
                    .unwrap_or_else(|| params.clone());
                let bundle: ControlPlaneBackupBundle =
                    serde_json::from_value(raw).context("invalid ControlPlaneBackupBundle")?;
                self.apply_imported_backup_bundle(bundle).await
            }

            "hal.generate_oem_bundle" => {
                let listen_addr = params
                    .get("listen_addr")
                    .and_then(Value::as_str)
                    .unwrap_or("unix:///run/agentex/agentex.sock");
                let cluster_id = params
                    .get("cluster_id")
                    .and_then(Value::as_str)
                    .unwrap_or("home-cluster");
                let data_dir = params
                    .get("data_dir")
                    .and_then(Value::as_str)
                    .unwrap_or("/var/lib/mocon-byoc");
                let bundle =
                    self.system_hal
                        .generate_oem_deployment_bundle(listen_addr, cluster_id, data_dir);
                Ok(serde_json::to_value(bundle)?)
            }

            "security.test_dlp" => {
                let text = params
                    .get("text")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let payload = json!({ "messages": [{ "role": "user", "content": text }] });
                let (masked, session) = self.dlp.scrub_cloud_payload(&payload);
                Ok(json!({
                    "masked_count": session.masked_count(),
                    "outbound_cloud_payload": masked,
                    "restored_check": session.restore_json(&masked),
                }))
            }

            "wiring.apply" => {
                let slug = params
                    .get("agent")
                    .and_then(Value::as_str)
                    .context("missing 'agent'")?;
                let kind = ExternalAgentKind::parse(slug)?;
                let vkey_id = params
                    .get("virtual_key_id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| kind.default_virtual_key_id())
                    .to_owned();
                let custom_daily = params.get("daily_budget_micros").and_then(Value::as_u64);
                let custom_monthly = params.get("monthly_budget_micros").and_then(Value::as_u64);
                let custom_strict = params.get("force_privacy_strict").and_then(Value::as_bool);
                let custom_models: Option<BTreeSet<String>> = params
                    .get("allowed_models")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    });
                {
                    let mut guard = self.inner.lock().await;
                    let existing = guard
                        .billing
                        .virtual_keys()
                        .iter()
                        .find(|k| k.key_id == vkey_id)
                        .cloned();
                    let has_overrides = custom_daily.is_some()
                        || custom_monthly.is_some()
                        || custom_strict.is_some()
                        || custom_models.is_some();
                    if existing.is_none() || has_overrides {
                        let base = existing.unwrap_or_else(|| ScopedVirtualKey {
                            key_id: vkey_id.clone(),
                            label: kind.display_name().to_owned(),
                            daily_budget_micros: Some(10_000_000), // Default $10/day BYOK safety cap
                            spent_today_micros: 0,
                            monthly_budget_micros: Some(200_000_000), // Default $200/mo BYOK safety cap
                            spent_month_micros: 0,
                            force_privacy_strict: false,
                            allowed_models: BTreeSet::new(),
                            owner_member_id: None,
                        });
                        let vkey = ScopedVirtualKey {
                            daily_budget_micros: custom_daily.or(base.daily_budget_micros),
                            monthly_budget_micros: custom_monthly.or(base.monthly_budget_micros),
                            force_privacy_strict: custom_strict.unwrap_or(base.force_privacy_strict),
                            allowed_models: custom_models.unwrap_or(base.allowed_models),
                            ..base
                        };
                        self.store.save_virtual_key(&vkey)?;
                        guard.billing.upsert_virtual_key(vkey);
                    }
                }
                let status = self.wiring.wire(kind, &self.gateway_url, &vkey_id)?;
                self.store.append_audit(
                    "agent-wiring",
                    "owner",
                    &format!("Wired {} to local BYOC gateway", kind.display_name()),
                    &serde_json::to_value(&status)?,
                )?;
                Ok(serde_json::to_value(status)?)
            }

            "wiring.unwire" => {
                let slug = params
                    .get("agent")
                    .and_then(Value::as_str)
                    .context("missing 'agent'")?;
                let kind = ExternalAgentKind::parse(slug)?;
                let status = self.wiring.unwire(kind, &self.gateway_url)?;
                self.store.append_audit(
                    "agent-wiring",
                    "owner",
                    &format!("Restored original config for {}", kind.display_name()),
                    &serde_json::to_value(&status)?,
                )?;
                Ok(serde_json::to_value(status)?)
            }

            "wiring.guardian.heal" => {
                let healed = self.wiring.heal_drifted(&self.gateway_url)?;
                if !healed.is_empty() {
                    self.store.append_audit(
                        "agent-wiring-guardian",
                        "guardian",
                        &format!(
                            "Auto-healed {} drifted external agent configuration(s)",
                            healed.len()
                        ),
                        &serde_json::to_value(&healed)?,
                    )?;
                }
                Ok(json!({
                    "healed_count": healed.len(),
                    "healed": healed,
                    "all_status": self.wiring.inspect_all(&self.gateway_url),
                }))
            }

            "plugins.unmount" => {
                let plugin_id = params
                    .get("plugin_id")
                    .and_then(Value::as_str)
                    .context("missing 'plugin_id'")?;
                if let Some(rpc_host) = self.rpc_daemons.lock().await.remove(plugin_id) {
                    let vids: Vec<String> = rpc_host.verifier_ids().to_vec();
                    let _ = rpc_host.shutdown_shared(&self.kernel).await;
                    let mut guard = self.inner.lock().await;
                    for vid in vids {
                        guard.harness.unregister_verifier(&vid);
                    }
                }
                if let Some(mcp_host) = self.mcp_hosts.lock().await.remove(plugin_id) {
                    let _ = mcp_host.shutdown_shared(&self.kernel).await;
                }
                self.wasm_tools.lock().await.remove(plugin_id);
                self.wasm_protocols
                    .lock()
                    .await
                    .retain(|_, p| mocon_sdk::MoconPlugin::manifest(p).id != plugin_id);
                let _ = self.store.delete_bucket_entity("wasm_plugins", plugin_id);
                let removed = self.kernel.unmount(plugin_id).unwrap_or(true);
                Ok(json!({ "unmounted": removed, "plugin_id": plugin_id }))
            }

            "plugin.wasm.mount" => {
                let plugin_id = params
                    .get("plugin_id")
                    .and_then(Value::as_str)
                    .context("missing 'plugin_id'")?;
                let title = params
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or(plugin_id);
                let slot = params
                    .get("slot")
                    .and_then(Value::as_str)
                    .unwrap_or("tool");
                let raw_input_bytes = if let Some(wat_text) =
                    params.get("wat").and_then(Value::as_str)
                {
                    wat_text.as_bytes().to_vec()
                } else if let Some(b64) = params.get("wasm_base64").and_then(Value::as_str) {
                    BASE64_STANDARD
                        .decode(b64.trim())
                        .context("invalid 'wasm_base64' encoding")?
                } else {
                    bail!("missing 'wat' or 'wasm_base64' in plugin.wasm.mount");
                };
                let wasm_bytes = compile_wasm_or_wat(&raw_input_bytes)?;
                let kv: Arc<dyn WasmKvBackend> = Arc::new(StoreWasmKvBackend {
                    store: self.store.clone(),
                    plugin_id: plugin_id.to_owned(),
                });

                // Unmount previous revision if hot-reloading same plugin_id
                let _ = self.kernel.unmount(plugin_id);
                let description = params
                    .get("description")
                    .and_then(Value::as_str)
                    .unwrap_or("Tier-1 WASM sandboxed tool")
                    .to_owned();
                let ui_contribution = params.get("ui_contribution").and_then(|u| {
                    let ui_slot = u.get("slot")?.as_str()?.to_owned();
                    let ui_title = u
                        .get("title")
                        .and_then(Value::as_str)
                        .unwrap_or(title)
                        .to_owned();
                    let schema = u.get("schema").cloned().unwrap_or_else(|| json!({}));
                    Some(UiContribution {
                        plugin_id: plugin_id.to_owned(),
                        slot: ui_slot,
                        title: ui_title,
                        schema,
                    })
                });
                let mut hook_point_parsed = None;
                let mut priority_parsed = None;
                let mut protocol_id_parsed = None;

                match slot {
                    "tool" => {
                        let mut plug = WasmTextToolPlugin::new(
                            plugin_id.to_owned(),
                            title.to_owned(),
                            description.clone(),
                            wasm_bytes.clone(),
                        )
                        .with_kv(kv);
                        if let Some(ui) = ui_contribution.clone() {
                            plug = plug.with_ui_contribution(ui);
                        }
                        mount_plugin(&self.kernel, &plug)?;
                        self.wasm_tools
                            .lock()
                            .await
                            .insert(plugin_id.to_owned(), plug);
                    }
                    "outcome-verifier" => {
                        let plug = WasmOutcomeVerifierPlugin::new(
                            plugin_id.to_owned(),
                            title.to_owned(),
                            &wasm_bytes,
                            Some(kv),
                        )?;
                        mount_plugin(&self.kernel, &plug)?;
                        self.inner
                            .lock()
                            .await
                            .harness
                            .register_verifier(Arc::new(plug));
                    }
                    "hook-interceptor" => {
                        let hp: HookPoint = match params.get("hook_point") {
                            Some(v) => serde_json::from_value(v.clone())
                                .context("invalid 'hook_point'")?,
                            None => HookPoint::AgentPreTool,
                        };
                        let prio = params
                            .get("priority")
                            .and_then(Value::as_i64)
                            .unwrap_or(50) as i32;
                        hook_point_parsed = Some(hp);
                        priority_parsed = Some(prio);
                        let plug = WasmHookInterceptorPlugin::new(
                            plugin_id.to_owned(),
                            title.to_owned(),
                            hp,
                            prio,
                            &wasm_bytes,
                            Some(kv),
                        )?;
                        mount_plugin(&self.kernel, &plug)?;
                    }
                    "provider-protocol" => {
                        let pid = params
                            .get("protocol_id")
                            .and_then(Value::as_str)
                            .unwrap_or(plugin_id)
                            .to_owned();
                        protocol_id_parsed = Some(pid.clone());
                        let plug = WasmProtocolTranslatorPlugin::new(
                            plugin_id.to_owned(),
                            title.to_owned(),
                            pid.clone(),
                            &wasm_bytes,
                            Some(kv),
                        )?;
                        mount_plugin(&self.kernel, &plug)?;
                        self.wasm_protocols.lock().await.insert(pid, plug);
                    }
                    other => bail!(
                        "unsupported WASM slot '{other}' (expected tool | outcome-verifier | hook-interceptor | provider-protocol)"
                    ),
                }

                let persisted = PersistedWasmPluginSpec {
                    plugin_id: plugin_id.to_owned(),
                    title: title.to_owned(),
                    slot: slot.to_owned(),
                    wasm_base64: BASE64_STANDARD.encode(&wasm_bytes),
                    description,
                    hook_point: hook_point_parsed,
                    priority: priority_parsed,
                    protocol_id: protocol_id_parsed.clone(),
                    ui_contribution,
                };
                self.store
                    .save_bucket_entity("wasm_plugins", plugin_id, &persisted)?;
                self.store.append_audit(
                    "plugin-wasm",
                    "owner",
                    &format!("Mounted Tier-1 WASM plugin '{plugin_id}' on slot '{slot}'"),
                    &json!({
                        "plugin_id": plugin_id,
                        "slot": slot,
                        "wasm_size_bytes": wasm_bytes.len(),
                        "protocol_id": protocol_id_parsed,
                    }),
                )?;
                Ok(json!({
                    "mounted": true,
                    "plugin_id": plugin_id,
                    "slot": slot,
                    "tier": "wasm-component",
                    "wasm_size_bytes": wasm_bytes.len(),
                }))
            }

            "plugin.wasm.invoke" => {
                let plugin_id = params
                    .get("plugin_id")
                    .and_then(Value::as_str)
                    .context("missing 'plugin_id'")?;
                let input = params
                    .get("input")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if let Some(tool) = self.wasm_tools.lock().await.get(plugin_id).cloned() {
                    let receipt = tool.invoke(input)?;
                    return Ok(serde_json::to_value(receipt)?);
                }
                bail!("WASM tool plugin '{plugin_id}' is not mounted")
            }

            "plugin.kv.get" => {
                let plugin_id = params
                    .get("plugin_id")
                    .and_then(Value::as_str)
                    .context("missing 'plugin_id'")?;
                let key = params
                    .get("key")
                    .and_then(Value::as_str)
                    .unwrap_or("settings");
                let val = self.store.plugin_get(plugin_id, key)?;
                Ok(json!({
                    "plugin_id": plugin_id,
                    "key": key,
                    "value": val,
                }))
            }

            "plugin.kv.set" => {
                let plugin_id = params
                    .get("plugin_id")
                    .and_then(Value::as_str)
                    .context("missing 'plugin_id'")?;
                let key = params
                    .get("key")
                    .and_then(Value::as_str)
                    .unwrap_or("settings");
                let value = params.get("value").cloned().unwrap_or(Value::Null);
                self.store.plugin_set(plugin_id, key, &value)?;
                Ok(json!({
                    "plugin_id": plugin_id,
                    "key": key,
                    "saved": true,
                    "value": value,
                }))
            }

            "plugin.ui.list" => {
                let slot_filter = params.get("slot").and_then(Value::as_str);
                let contribs = self.kernel.ui_contributions(slot_filter);
                let mut settings = BTreeMap::new();
                for c in &contribs {
                    if let Ok(Some(v)) = self.store.plugin_get(&c.plugin_id, "settings") {
                        settings.insert(c.plugin_id.clone(), v);
                    }
                }
                Ok(json!({
                    "ui_contributions": contribs,
                    "plugin_kv_settings": settings,
                }))
            }

            "plugins.spawn_rpc_daemon" => {
                let program = params
                    .get("program")
                    .and_then(Value::as_str)
                    .context("missing 'program'")?;
                let args: Vec<String> = params
                    .get("args")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
                let timeout_ms = params
                    .get("timeout_ms")
                    .and_then(Value::as_u64)
                    .unwrap_or(8_000);
                let enforce_consent = params
                    .get("enforce_permission_consent")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let env_whitelist: Vec<(String, String)> = params
                    .get("env_whitelist")
                    .and_then(Value::as_object)
                    .map(|obj| {
                        obj.iter()
                            .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_owned())))
                            .collect()
                    })
                    .unwrap_or_default();
                let approved_permissions = if enforce_consent {
                    let plugin_hint = params
                        .get("plugin_id")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let all_grants = self.plugin_market.list_all_granted_permissions()?;
                    Some(
                        all_grants
                            .get(plugin_hint)
                            .cloned()
                            .unwrap_or_default(),
                    )
                } else {
                    None
                };

                let sandbox_dir = self
                    .sandbox_root
                    .join(format!("rpc-{}", now_epoch_secs()));
                let policy = ProcessSandboxPolicy {
                    isolated_workdir: Some(sandbox_dir),
                    env_whitelist,
                    approved_permissions,
                    prefer_os_container_wrapper: params
                        .get("prefer_os_container_wrapper")
                        .and_then(Value::as_bool)
                        .unwrap_or(false),
                };

                let host = Arc::new(
                    JsonRpcDaemonHost::spawn_and_mount_with_policy(
                        &self.kernel,
                        program,
                        &arg_refs,
                        &policy,
                        Duration::from_millis(timeout_ms),
                    )
                    .await?,
                );
                let plugin_id = host.plugin_id().to_owned();
                self.attach_rpc_daemon_bridges(host.clone()).await?;
                self.rpc_daemons
                    .lock()
                    .await
                    .insert(plugin_id.clone(), host);
                self.store.append_audit(
                    "plugin-daemon",
                    "owner",
                    &format!("Spawned & mounted out-of-process JSON-RPC plugin '{plugin_id}'"),
                    &json!({ "plugin_id": plugin_id, "program": program }),
                )?;
                Ok(json!({ "mounted": true, "plugin_id": plugin_id }))
            }

            "plugins.connect_rpc_endpoint" => {
                let endpoint = params
                    .get("endpoint")
                    .and_then(Value::as_str)
                    .context("missing 'endpoint' (expected ws://, tcp://, or unix://)")?;
                let timeout_ms = params
                    .get("timeout_ms")
                    .and_then(Value::as_u64)
                    .unwrap_or(8_000);
                let enforce_consent = params
                    .get("enforce_permission_consent")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let approved_permissions = if enforce_consent {
                    let plugin_hint = params
                        .get("plugin_id")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let all_grants = self.plugin_market.list_all_granted_permissions()?;
                    Some(
                        all_grants
                            .get(plugin_hint)
                            .cloned()
                            .unwrap_or_default(),
                    )
                } else {
                    None
                };

                let host = Arc::new(
                    connect_remote_rpc_plugin_stream(
                        &self.kernel,
                        endpoint,
                        approved_permissions.as_ref(),
                        Duration::from_millis(timeout_ms),
                    )
                    .await?,
                );
                let plugin_id = host.plugin_id().to_owned();
                let hook_cnt = host.hook_points().len();
                let verifier_cnt = host.verifier_ids().len();
                self.attach_rpc_daemon_bridges(host.clone()).await?;
                self.rpc_daemons
                    .lock()
                    .await
                    .insert(plugin_id.clone(), host);
                self.store.append_audit(
                    "plugin-daemon-remote",
                    "owner",
                    &format!("Connected & mounted stream JSON-RPC plugin '{plugin_id}' via {endpoint}"),
                    &json!({
                        "plugin_id": plugin_id,
                        "endpoint": endpoint,
                        "hooks": hook_cnt,
                        "verifiers": verifier_cnt,
                    }),
                )?;
                Ok(json!({
                    "mounted": true,
                    "plugin_id": plugin_id,
                    "endpoint": endpoint,
                    "hooks": hook_cnt,
                    "verifiers": verifier_cnt,
                }))
            }

            "plugins.spawn_mcp_stdio" => {
                let server_slug = params
                    .get("server_slug")
                    .and_then(Value::as_str)
                    .context("missing 'server_slug'")?;
                let program = params
                    .get("program")
                    .and_then(Value::as_str)
                    .context("missing 'program'")?;
                let args: Vec<String> = params
                    .get("args")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
                let timeout_ms = params
                    .get("timeout_ms")
                    .and_then(Value::as_u64)
                    .unwrap_or(8_000);

                let host = McpStdioHost::spawn_and_mount(
                    &self.kernel,
                    server_slug,
                    program,
                    &arg_refs,
                    &[],
                    Duration::from_millis(timeout_ms),
                )
                .await?;
                let plugin_id = host.plugin_id().to_owned();
                let bridged_tools = host.bridged_tool_names();
                self.mcp_hosts
                    .lock()
                    .await
                    .insert(plugin_id.clone(), Arc::new(host));
                self.store.append_audit(
                    "mcp-host",
                    "owner",
                    &format!(
                        "Mounted external MCP stdio server '{plugin_id}' ({} bridged tools)",
                        bridged_tools.len()
                    ),
                    &json!({ "plugin_id": plugin_id, "tools": bridged_tools }),
                )?;
                Ok(json!({
                    "mounted": true,
                    "plugin_id": plugin_id,
                    "bridged_tools": bridged_tools,
                }))
            }

            "billing.poll_rpc_quota_adapter" => {
                let plugin_id = params
                    .get("plugin_id")
                    .and_then(Value::as_str)
                    .context("missing 'plugin_id'")?;
                let member_id = params
                    .get("member_id")
                    .and_then(Value::as_str)
                    .context("missing 'member_id'")?;
                let host = self
                    .rpc_daemons
                    .lock()
                    .await
                    .get(plugin_id)
                    .cloned()
                    .with_context(|| format!("active JSON-RPC daemon '{plugin_id}' not found"))?;

                let poll_res = host
                    .call("mocon.quota.poll", Some(json!({ "member_id": member_id })))
                    .await?;
                let used_units = poll_res
                    .get("used_units")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                let limit_units = poll_res
                    .get("limit_units")
                    .and_then(Value::as_u64)
                    .unwrap_or(100);
                let reset_at_epoch_secs = poll_res
                    .get("reset_at_epoch_secs")
                    .and_then(Value::as_u64)
                    .unwrap_or_else(|| now_epoch_secs() + 3600);
                let healthy = poll_res
                    .get("healthy")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);

                let updated = self.inner.lock().await.billing.sync_quota_window(
                    member_id,
                    QuotaWindow {
                        used_units,
                        limit_units,
                        reset_at_epoch_secs,
                    },
                    healthy,
                    now_epoch_secs(),
                )?;
                self.store.save_pool_member(&updated)?;
                Ok(serde_json::to_value(updated)?)
            }

            "memory.remember" => {
                let fact = params
                    .get("fact")
                    .and_then(Value::as_str)
                    .context("missing 'fact'")?;
                let category = params.get("category").and_then(Value::as_str);
                let tags: Vec<String> = params
                    .get("entity_tags")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                let source = params
                    .get("source")
                    .and_then(Value::as_str)
                    .unwrap_or("user");
                let entry =
                    self.hybrid_memory
                        .remember(fact, category, tags, source, now_epoch_secs())?;
                self.store
                    .save_bucket_entity("hybrid_memories", &entry.memory_id, &entry)?;
                Ok(serde_json::to_value(entry)?)
            }

            "memory.recall" => {
                let query = params
                    .get("query")
                    .and_then(Value::as_str)
                    .context("missing 'query'")?;
                let top_k = params
                    .get("top_k")
                    .and_then(Value::as_u64)
                    .unwrap_or(5) as usize;
                let hits = self.hybrid_memory.recall(query, top_k, now_epoch_secs())?;
                Ok(serde_json::to_value(hits)?)
            }

            "harness.run.request_device_capture" => {
                let run_id = params
                    .get("run_id")
                    .and_then(Value::as_str)
                    .context("missing 'run_id'")?;
                let device_id = params
                    .get("device_id")
                    .and_then(Value::as_str)
                    .unwrap_or("dev-hub-local");
                let epoch = params
                    .get("epoch")
                    .and_then(Value::as_u64)
                    .context("missing 'epoch'")?;
                let target_device_id = params
                    .get("target_device_id")
                    .and_then(Value::as_str)
                    .context("missing 'target_device_id'")?
                    .to_owned();
                let capture_modality = params
                    .get("capture_modality")
                    .and_then(Value::as_str)
                    .unwrap_or("camera-photo")
                    .to_owned();
                let prompt = params
                    .get("prompt")
                    .and_then(Value::as_str)
                    .unwrap_or("Please capture onsite photo")
                    .to_owned();

                let run = self.inner.lock().await.harness.suspend_for_human(
                    run_id,
                    device_id,
                    epoch,
                    HitlTicket::DeviceCapture {
                        target_device_id,
                        capture_modality,
                        prompt,
                    },
                    now_epoch_secs(),
                )?;
                self.store
                    .save_bucket_entity("portable_runs", &run.run_id, &run)?;
                Ok(serde_json::to_value(run)?)
            }

            "market.import_legacy_dir" => {
                let dir = params
                    .get("dir")
                    .and_then(Value::as_str)
                    .context("missing 'dir'")?;
                let summary = self
                    .plugin_market
                    .migrate_legacy_plugins_dir(Path::new(dir), Some(&self.kernel))?;
                self.store.append_audit(
                    "legacy-migration",
                    "owner",
                    &format!(
                        "Migrated & mounted {} legacy Mocon plugins into zero-privilege kernel",
                        summary.migrated_count
                    ),
                    &json!({ "migrated_count": summary.migrated_count }),
                )?;
                Ok(serde_json::to_value(summary)?)
            }

            "pool.import_models_toml" => {
                let toml_text = if let Some(raw) = params.get("toml_content").and_then(Value::as_str)
                {
                    raw.to_owned()
                } else {
                    let path = params
                        .get("path")
                        .and_then(Value::as_str)
                        .context("missing 'toml_content' or 'path'")?;
                    std::fs::read_to_string(path)
                        .with_context(|| format!("failed to read models.toml at '{path}'"))?
                };
                let parsed: toml::Value =
                    toml::from_str(&toml_text).context("invalid legacy models.toml syntax")?;

                let mut imported_nodes = 0usize;
                let mut imported_models = 0usize;

                let providers = parsed
                    .get("providers")
                    .and_then(toml::Value::as_table)
                    .cloned()
                    .unwrap_or_default();
                let routes = parsed
                    .get("routes")
                    .and_then(toml::Value::as_table)
                    .cloned()
                    .unwrap_or_default();

                let mut models_by_provider: BTreeMap<String, Vec<DiscoveredModel>> = BTreeMap::new();
                for (_route_name, targets_val) in &routes {
                    if let Some(arr) = targets_val.as_array() {
                        for item in arr {
                            let Some(tbl) = item.as_table() else {
                                continue;
                            };
                            let Some(prov) = tbl.get("provider").and_then(toml::Value::as_str) else {
                                continue;
                            };
                            let Some(mod_id) = tbl.get("model").and_then(toml::Value::as_str) else {
                                continue;
                            };
                            let tools = tbl.get("tools").and_then(toml::Value::as_bool).unwrap_or(true);
                            let vision = tbl.get("vision").and_then(toml::Value::as_bool).unwrap_or(false);
                            let ctx = tbl
                                .get("context_window")
                                .and_then(toml::Value::as_integer)
                                .map(|v| v as u32)
                                .or(Some(65_536));

                            let entry = models_by_provider.entry(prov.to_owned()).or_default();
                            if !entry.iter().any(|m| m.id == mod_id) {
                                entry.push(DiscoveredModel {
                                    id: mod_id.to_owned(),
                                    parameter_size: None,
                                    quantization: None,
                                    capabilities: ModelCapabilities {
                                        chat: true,
                                        streaming: true,
                                        tool_calling: tools,
                                        single_string_tool_bridge: tools,
                                        vision,
                                        context_window: ctx,
                                        ..ModelCapabilities::default()
                                    },
                                });
                            }
                        }
                    }
                }

                {
                    let mut guard = self.inner.lock().await;
                    let state = &mut *guard;

                    for (prov_id, prov_val) in providers {
                        let Some(tbl) = prov_val.as_table() else {
                            continue;
                        };
                        let Some(base_url) = tbl.get("base_url").and_then(toml::Value::as_str) else {
                            continue;
                        };
                        let (norm_url, auto_loc) =
                            mocon_compute_pool::normalize_and_classify_endpoint(base_url)
                                .unwrap_or_else(|_| {
                                    let mut s = base_url.trim_end_matches('/').to_owned();
                                    s.push('/');
                                    let u = reqwest::Url::parse(&s)
                                        .unwrap_or_else(|_| reqwest::Url::parse("http://127.0.0.1/").unwrap());
                                    (u, ComputeLocation::CloudByok)
                                });
                        let loc_override = tbl
                            .get("location")
                            .and_then(toml::Value::as_str)
                            .map(|l| {
                                if l.eq_ignore_ascii_case("local") {
                                    ComputeLocation::LanHomelab
                                } else {
                                    ComputeLocation::CloudByok
                                }
                            });
                        let location = loc_override.unwrap_or(auto_loc);
                        let models = models_by_provider.remove(&prov_id).unwrap_or_default();
                        imported_models += models.len();
                        let node_id = format!("legacy-gw-{prov_id}");
                        let ep_str = norm_url.to_string();

                        let node = ComputeNodeDescriptor {
                            node_id: node_id.clone(),
                            cluster_id: "home-cluster".to_owned(),
                            display_name: format!("Imported Provider · {prov_id}"),
                            endpoint_url: ep_str.clone(),
                            engine: EngineKind::OpenAiCompatible,
                            location,
                            latency_ttft_ms: Some(180),
                            throughput_tps: None,
                            protocol_diagnostic: None,
                            hardware: HardwareTelemetry::default(),
                            models,
                        };
                        self.store.save_compute_node(&node)?;
                        for m in &node.models {
                            state
                                .member_endpoints
                                .insert(format!("{node_id}::{}", m.id), ep_str.clone());
                        }
                        let prefix = format!("{node_id}::");
                        state.pool.register_node(node, &mut state.billing);
                        for m in state.billing.members() {
                            if m.member_id.starts_with(&prefix) {
                                let _ = self.store.save_pool_member(&m);
                            }
                        }
                        imported_nodes += 1;
                    }
                }

                Ok(json!({
                    "imported_providers": imported_nodes,
                    "imported_models": imported_models,
                }))
            }

            "fabric.cluster.upsert" => {
                let cluster_id = params
                    .get("cluster_id")
                    .and_then(Value::as_str)
                    .context("missing 'cluster_id'")?
                    .to_owned();
                let display_name = params
                    .get("display_name")
                    .and_then(Value::as_str)
                    .unwrap_or(&cluster_id)
                    .to_owned();
                let tier_plan = params
                    .get("tier_plan")
                    .and_then(Value::as_str)
                    .unwrap_or("advanced")
                    .to_owned();
                let cluster = DeviceCluster {
                    cluster_id: cluster_id.clone(),
                    display_name,
                    tier_plan,
                    relay_endpoint: params
                        .get("relay_endpoint")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                };
                self.store.save_bucket_entity("clusters", &cluster_id, &cluster)?;
                self.inner.lock().await.device_graph.upsert_cluster(cluster.clone());
                Ok(serde_json::to_value(cluster)?)
            }

            "fabric.invite.create" => {
                let cluster_id = params
                    .get("cluster_id")
                    .and_then(Value::as_str)
                    .unwrap_or("home-cluster");
                let explicit_eps: Vec<String> = params
                    .get("endpoints")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();

                let endpoints = if !explicit_eps.is_empty() {
                    explicit_eps
                } else {
                    self.discover_advertised_endpoints().await
                };
                let invite = self.inner.lock().await.device_graph.create_invite(
                    cluster_id,
                    self.hub_identity.sha256_fingerprint.clone(),
                    endpoints,
                    now_epoch_secs(),
                    600,
                )?;
                Ok(serde_json::to_value(invite)?)
            }

            "fabric.mdns.browse" => {
                let timeout_ms = params
                    .get("timeout_ms")
                    .and_then(Value::as_u64)
                    .unwrap_or(600)
                    .clamp(100, 5_000);
                let include_loopback = params
                    .get("include_loopback")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                let found =
                    browse_mdns_byoc_hubs(Duration::from_millis(timeout_ms), include_loopback)
                        .await;
                Ok(serde_json::to_value(found)?)
            }

            "workflows.schedule.upsert" => {
                let job_id = params
                    .get("job_id")
                    .and_then(Value::as_str)
                    .context("missing 'job_id'")?;
                let title = params
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or(job_id);
                let interval_secs = params
                    .get("interval_secs")
                    .and_then(Value::as_u64)
                    .unwrap_or(3600);
                let prompt = params
                    .get("prompt")
                    .and_then(Value::as_str)
                    .unwrap_or(title);
                let nas_query = params
                    .get("nas_query")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned);
                let verifier_id = params
                    .get("verifier_id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned);
                let goal_mode = params
                    .get("goal_mode")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                let run_immediately = params
                    .get("run_immediately")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);

                let cfg = self.scheduler.upsert_job(
                    job_id,
                    title,
                    interval_secs,
                    prompt,
                    nas_query,
                    verifier_id,
                    goal_mode,
                    run_immediately,
                    now_epoch_secs(),
                )?;
                self.store
                    .save_bucket_entity("scheduled_jobs", &cfg.job_id, &cfg)?;
                Ok(serde_json::to_value(cfg)?)
            }

            "workflows.schedule.run_due" => self.run_due_scheduled_jobs().await,

            "fabric.device.pair" => {
                let invite_code = params
                    .get("invite_code")
                    .and_then(Value::as_str)
                    .context("missing 'invite_code'")?;
                let display_name = params
                    .get("display_name")
                    .and_then(Value::as_str)
                    .unwrap_or("Paired Mocon Device");
                let role: DeviceRole = params
                    .get("role")
                    .cloned()
                    .map(serde_json::from_value)
                    .transpose()?
                    .unwrap_or(DeviceRole::MobileAndroid);
                let capabilities: BTreeSet<String> = params
                    .get("capabilities")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();

                let (dev, cred) = self.inner.lock().await.device_graph.complete_pairing(
                    invite_code,
                    display_name,
                    role,
                    capabilities,
                    DeviceRoutes::default(),
                    now_epoch_secs(),
                )?;
                self.store.save_bucket_entity("paired_devices", &dev.device_id, &dev)?;
                self.store.append_audit(
                    "device-graph",
                    &dev.device_id,
                    &format!("Paired device '{}' into {}", dev.display_name, dev.cluster_id),
                    &serde_json::to_value(&dev)?,
                )?;
                Ok(json!({ "device": dev, "credential": cred }))
            }

            "fabric.device.revoke" => {
                let device_id = params
                    .get("device_id")
                    .and_then(Value::as_str)
                    .context("missing 'device_id'")?;
                let dev = self.inner.lock().await.device_graph.revoke_device(device_id)?;
                self.store.save_bucket_entity("paired_devices", &dev.device_id, &dev)?;
                self.store.append_audit(
                    "device-graph",
                    "owner",
                    &format!("Revoked paired device '{}'", dev.device_id),
                    &json!({ "device_id": dev.device_id }),
                )?;
                Ok(serde_json::to_value(dev)?)
            }

            "fabric.device.register_edge_compute" => {
                let device_id = params
                    .get("device_id")
                    .and_then(Value::as_str)
                    .context("missing 'device_id'")?;
                let model_id = params
                    .get("model_id")
                    .and_then(Value::as_str)
                    .context("missing 'model_id'")?;
                let display_name = params.get("display_name").and_then(Value::as_str);
                let context_window = params
                    .get("context_window")
                    .and_then(Value::as_u64)
                    .unwrap_or(16_384) as u32;
                let vision = params
                    .get("vision")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let desc = self
                    .register_mobile_edge_compute(
                        device_id,
                        display_name,
                        model_id,
                        context_window,
                        vision,
                    )
                    .await?;
                Ok(serde_json::to_value(desc)?)
            }

            "fabric.mesh.discover_peers" => {
                let port = params
                    .get("port")
                    .and_then(Value::as_u64)
                    .unwrap_or(9443) as u16;
                let mut peers = Vec::new();
                let mut used_override = false;
                if let Some(ts_raw) = params.get("tailscale_status_json").and_then(Value::as_str) {
                    peers.extend(parse_tailscale_status_json(ts_raw, port)?);
                    used_override = true;
                }
                if let Some(et_raw) = params.get("easytier_peers_json").and_then(Value::as_str) {
                    peers.extend(parse_easytier_peers_json(et_raw, port)?);
                    used_override = true;
                }
                if !used_override {
                    peers = discover_overlay_mesh_peers(port);
                }
                Ok(json!({
                    "port": port,
                    "peers_count": peers.len(),
                    "peers": peers,
                    "local_mesh_interfaces": discover_local_and_mesh_interfaces(port),
                }))
            }

            "harness.run.create" => {
                let title = params
                    .get("title")
                    .and_then(Value::as_str)
                    .context("missing 'title'")?;
                let initiator = params
                    .get("initiator_device_id")
                    .and_then(Value::as_str)
                    .unwrap_or("dev-hub-local");
                let required_capabilities: BTreeSet<String> = params
                    .get("required_capabilities")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                let verifier_id = params
                    .get("verifier_id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned);
                let enable_goal_mode = params
                    .get("goal_mode")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let local_compute_only_repairs = params
                    .get("local_compute_only_repairs")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let max_repair_rounds = params
                    .get("max_repair_rounds")
                    .and_then(Value::as_u64)
                    .map(|v| v as u32)
                    .unwrap_or(2);
                let acceptance = AcceptancePolicy {
                    verifier_id,
                    goal_mode: enable_goal_mode.then(|| GoalModePolicy {
                        max_repair_rounds,
                        local_compute_only_repairs,
                        ..GoalModePolicy::default()
                    }),
                };

                let run = self.inner.lock().await.harness.create_run(
                    title,
                    initiator,
                    required_capabilities,
                    12,
                    acceptance,
                    now_epoch_secs(),
                );
                self.store.save_bucket_entity("portable_runs", &run.run_id, &run)?;
                Ok(serde_json::to_value(run)?)
            }

            "harness.run.handoff" => {
                let run_id = params
                    .get("run_id")
                    .and_then(Value::as_str)
                    .context("missing 'run_id'")?;
                let target_device_id = params
                    .get("target_device_id")
                    .and_then(Value::as_str)
                    .context("missing 'target_device_id'")?;
                let expected_epoch = params
                    .get("expected_epoch")
                    .and_then(Value::as_u64)
                    .context("missing 'expected_epoch'")?;

                if let HookDecision::Deny { reason } = self.kernel.dispatch_hook(
                    HookPoint::ClusterPreHandoff,
                    json!({
                        "run_id": run_id,
                        "target_device_id": target_device_id,
                        "expected_epoch": expected_epoch,
                    }),
                )? {
                    bail!("ClusterPreHandoff blocked handoff: {reason}");
                }

                let run = {
                    let mut guard = self.inner.lock().await;
                    let state = &mut *guard;
                    let target = state
                        .device_graph
                        .get_device(target_device_id)
                        .cloned()
                        .with_context(|| format!("unknown device '{target_device_id}'"))?;
                    state
                        .harness
                        .handoff_run(run_id, &target, expected_epoch, now_epoch_secs())?
                };
                self.store.save_bucket_entity("portable_runs", &run.run_id, &run)?;
                self.store.append_audit(
                    "harness-handoff",
                    target_device_id,
                    &format!("3A Handoff {} -> {} (epoch {})", run.run_id, target_device_id, run.epoch),
                    &json!({ "run_id": run.run_id, "epoch": run.epoch }),
                )?;
                Ok(serde_json::to_value(run)?)
            }

            "harness.run.suspend_hitl" => {
                let run_id = params
                    .get("run_id")
                    .and_then(Value::as_str)
                    .context("missing 'run_id'")?;
                let device_id = params
                    .get("device_id")
                    .and_then(Value::as_str)
                    .context("missing 'device_id'")?;
                let epoch = params
                    .get("epoch")
                    .and_then(Value::as_u64)
                    .context("missing 'epoch'")?;
                let question = params
                    .get("prompt")
                    .and_then(Value::as_str)
                    .unwrap_or("Awaiting human confirmation")
                    .to_owned();
                let run = self.inner.lock().await.harness.suspend_for_human(
                    run_id,
                    device_id,
                    epoch,
                    HitlTicket::ClarificationInput {
                        question: question.clone(),
                    },
                    now_epoch_secs(),
                )?;
                self.store.save_bucket_entity("portable_runs", &run.run_id, &run)?;
                let run_val = serde_json::to_value(&run)?;
                self.dispatch_hitl_webhooks(
                    "harness.waiting_human",
                    &json!({
                        "run_id": run.run_id,
                        "title": run.title,
                        "epoch": run.epoch,
                        "prompt": question,
                    }),
                )
                .await;
                Ok(run_val)
            }

            "harness.run.resume_hitl" => {
                let run_id = params
                    .get("run_id")
                    .and_then(Value::as_str)
                    .context("missing 'run_id'")?;
                let device_id = params
                    .get("resuming_device_id")
                    .and_then(Value::as_str)
                    .unwrap_or("dev-hub-local");
                let response_val = params.get("response").cloned().unwrap_or_else(|| json!({"approved": true}));
                let run = {
                    let mut guard = self.inner.lock().await;
                    let state = &mut *guard;
                    let dev = state
                        .device_graph
                        .get_device(device_id)
                        .cloned()
                        .with_context(|| format!("unknown device '{device_id}'"))?;
                    state
                        .harness
                        .resume_from_human(run_id, &dev, response_val, now_epoch_secs())?
                };
                self.store.save_bucket_entity("portable_runs", &run.run_id, &run)?;
                Ok(serde_json::to_value(run)?)
            }

            "harness.run.commit_step" => {
                let run_id = params
                    .get("run_id")
                    .and_then(Value::as_str)
                    .context("missing 'run_id'")?;
                let device_id = params
                    .get("device_id")
                    .and_then(Value::as_str)
                    .unwrap_or("dev-hub-local");
                let epoch = params
                    .get("epoch")
                    .and_then(Value::as_u64)
                    .context("missing 'epoch'")?;
                let idempotency_key = params
                    .get("idempotency_key")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("{run_id}-step-{}", now_epoch_secs()));
                let summary = params
                    .get("summary")
                    .and_then(Value::as_str)
                    .unwrap_or("Committed portable 3A step")
                    .to_owned();
                let tool_receipt = params
                    .get("tool_receipt")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                let scoped_updates: BTreeMap<String, Value> = params
                    .get("scoped_state")
                    .and_then(Value::as_object)
                    .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                    .unwrap_or_default();

                let run = self.inner.lock().await.harness.commit_step(
                    run_id,
                    device_id,
                    epoch,
                    idempotency_key,
                    summary,
                    tool_receipt,
                    scoped_updates,
                    now_epoch_secs(),
                )?;
                self.store
                    .save_bucket_entity("portable_runs", &run.run_id, &run)?;
                Ok(serde_json::to_value(run)?)
            }

            "harness.run.evaluate_outcome" => {
                let run_id = params
                    .get("run_id")
                    .and_then(Value::as_str)
                    .context("missing 'run_id'")?;
                let device_id = params
                    .get("device_id")
                    .and_then(Value::as_str)
                    .context("missing 'device_id'")?;
                let epoch = params
                    .get("epoch")
                    .and_then(Value::as_u64)
                    .context("missing 'epoch'")?;
                let mut candidate = params.get("artifact_content").and_then(Value::as_str).map(|c| {
                    let citations = params
                        .get("verified_citations_count")
                        .and_then(Value::as_u64)
                        .unwrap_or(0) as usize;
                    let name = params
                        .get("artifact_name")
                        .and_then(Value::as_str)
                        .unwrap_or("deliverable.md");
                    DeliverableArtifact::new_text(name, "text/markdown", c, citations)
                });

                match self.kernel.dispatch_hook(
                    HookPoint::AgentOutcomeGate,
                    json!({
                        "run_id": run_id,
                        "device_id": device_id,
                        "epoch": epoch,
                        "candidate": candidate,
                    }),
                )? {
                    HookDecision::Deny { reason } => {
                        bail!("AgentOutcomeGate hook rejected deliverable: {reason}");
                    }
                    HookDecision::Modify { payload } => {
                        if let Some(c_val) = payload.get("candidate")
                            && let Ok(updated_cand) =
                                serde_json::from_value::<DeliverableArtifact>(c_val.clone())
                        {
                            candidate = Some(updated_cand);
                        }
                    }
                    _ => {}
                }

                let (run, verdict) = self.inner.lock().await.harness.evaluate_turn_outcome(
                    run_id,
                    device_id,
                    epoch,
                    candidate,
                    now_epoch_secs(),
                )?;
                self.store.save_bucket_entity("portable_runs", &run.run_id, &run)?;
                Ok(json!({ "run": run, "verdict": verdict }))
            }

            "bridge.parse_mcp_nl" => {
                let text = params
                    .get("text")
                    .and_then(Value::as_str)
                    .context("missing 'text'")?;
                let bridge = McpSingleStringBridge::wrap(
                    "mcp_search",
                    "MCP 单字符串自然语言参数桥接",
                    "query",
                    json!({
                        "type": "object",
                        "properties": {
                            "query": { "type": "string" },
                            "limit": { "type": "integer" },
                            "lang": { "type": "string" }
                        }
                    }),
                );
                let parsed = bridge.parse_natural_call(text)?;
                Ok(json!({
                    "exposed_schema": bridge.exposed_single_string_schema(),
                    "parsed_arguments": parsed
                }))
            }

            "bridge.mount_dsh_hooks" => {
                let bundle_id = params
                    .get("bundle_id")
                    .and_then(Value::as_str)
                    .unwrap_or("custom");
                let plugin = if let Some(rules_json) =
                    params.get("rules_json").and_then(Value::as_str)
                {
                    DshHookBridgePlugin::from_json_str(bundle_id, rules_json)?
                } else if let Some(hooks_val) = params.get("hooks_doc").or_else(|| params.get("rules"))
                {
                    DshHookBridgePlugin::from_json_value(bundle_id, hooks_val)?
                } else if params.get("hooks").is_some() {
                    DshHookBridgePlugin::from_json_value(bundle_id, &params)?
                } else {
                    bail!("missing 'rules_json', 'hooks_doc', or 'hooks' in bridge.mount_dsh_hooks");
                };
                let plugin_id = format!("dsh-hooks-{bundle_id}");
                let _ = self.kernel.unmount(&plugin_id);
                mount_plugin(&self.kernel, &plugin)?;
                self.store
                    .save_bucket_entity("dsh_hook_bundles", bundle_id, &plugin)?;
                self.store.append_audit(
                    "dsh-hook-bridge",
                    "owner",
                    &format!(
                        "Mounted DSH hooks.json bundle '{}' ({} rules)",
                        bundle_id,
                        plugin.rules().len()
                    ),
                    &json!({ "bundle_id": bundle_id, "rules_count": plugin.rules().len() }),
                )?;
                Ok(json!({
                    "mounted": plugin_id,
                    "bundle_id": bundle_id,
                    "rules_count": plugin.rules().len(),
                }))
            }

            "bridge.evaluate_pre_tool" => {
                let decision = self
                    .kernel
                    .dispatch_hook(HookPoint::AgentPreTool, params)?;
                Ok(serde_json::to_value(decision)?)
            }

            "team.member.upsert" => {
                let member_id = params
                    .get("member_id")
                    .and_then(Value::as_str)
                    .context("missing 'member_id'")?
                    .to_owned();
                let display_name = params
                    .get("display_name")
                    .and_then(Value::as_str)
                    .unwrap_or(&member_id)
                    .to_owned();
                let role: TeamRole = params
                    .get("role")
                    .cloned()
                    .map(serde_json::from_value)
                    .transpose()?
                    .unwrap_or(TeamRole::Member);
                let allowed_clusters: BTreeSet<String> = params
                    .get("allowed_clusters")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_else(|| BTreeSet::from(["home-cluster".to_owned()]));
                let virtual_key_id = params
                    .get("virtual_key_id")
                    .and_then(Value::as_str)
                    .map(str::to_owned);

                let member = TeamMember {
                    member_id: member_id.clone(),
                    display_name,
                    role,
                    allowed_clusters,
                    virtual_key_id,
                };
                self.team_rbac.upsert_member(member.clone())?;
                self.store.save_bucket_entity("team_members", &member_id, &member)?;
                Ok(serde_json::to_value(member)?)
            }

            "market.catalog" => Ok(serde_json::to_value(SEED_CATALOG)?),

            "market.installed" => Ok(serde_json::to_value(self.plugin_market.list_installed()?)?),

            "market.install_seed" => {
                let seed_id = params
                    .get("seed_id")
                    .and_then(Value::as_str)
                    .context("missing 'seed_id'")?;
                let report = self.plugin_market.install_seed_package(seed_id)?;
                self.plugin_market
                    .mount_installed_onto_kernel(&self.kernel, &report.manifest.id)?;
                self.store.append_audit(
                    "plugin-market",
                    "owner",
                    &format!("Installed & mounted marketplace package '{}'", report.manifest.id),
                    &json!({ "sha256": report.package_sha256, "trust": report.trust_level }),
                )?;
                Ok(serde_json::to_value(report)?)
            }

            "market.rollback" => {
                let plugin_id = params
                    .get("plugin_id")
                    .and_then(Value::as_str)
                    .context("missing 'plugin_id'")?;
                let report = self.plugin_market.rollback(plugin_id)?;
                self.plugin_market
                    .mount_installed_onto_kernel(&self.kernel, plugin_id)?;
                Ok(serde_json::to_value(report)?)
            }

            "market.private_source.export" => {
                let reg_id = params
                    .get("registry_id")
                    .and_then(Value::as_str)
                    .unwrap_or("mocon-private-registry");
                let feed = self
                    .plugin_market
                    .export_private_registry_feed(reg_id, now_epoch_secs())?;
                Ok(serde_json::to_value(feed)?)
            }

            "market.private_source.sync" => {
                let registry_url = params
                    .get("registry_url")
                    .and_then(Value::as_str)
                    .context("missing 'registry_url'")?;
                let filter_plugin_id = params
                    .get("plugin_id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty());
                let require_trusted_signature = params
                    .get("require_trusted_signature")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let trust_feed_publishers = params
                    .get("trust_feed_publishers")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);

                let use_direct =
                    mocon_compute_pool::normalize_and_classify_endpoint(registry_url)
                        .map(|(_, loc)| loc.is_user_owned_infrastructure())
                        .unwrap_or(false);
                let client = if use_direct {
                    &self.direct_http
                } else {
                    &self.cloud_http
                };
                let resp = client
                    .get(registry_url)
                    .timeout(Duration::from_secs(15))
                    .send()
                    .await
                    .with_context(|| {
                        format!("failed to fetch private plugin registry '{registry_url}'")
                    })?;
                if !resp.status().is_success() {
                    bail!(
                        "private plugin registry '{}' returned HTTP {}",
                        registry_url,
                        resp.status()
                    );
                }
                let feed: PrivatePluginRegistryFeed = resp
                    .json()
                    .await
                    .context("invalid PrivatePluginRegistryFeed JSON")?;

                if trust_feed_publishers {
                    for pub_key in &feed.trusted_publishers {
                        let _ = self.plugin_market.trust_publisher_key(
                            &pub_key.publisher_id,
                            &pub_key.public_key_b64,
                        );
                    }
                }

                let mut installed_ids = Vec::new();
                let mut mounted_ids = Vec::new();
                for pkg in &feed.packages {
                    if let Some(wanted) = filter_plugin_id
                        && pkg.manifest.id != wanted
                    {
                        continue;
                    }
                    let report = self
                        .plugin_market
                        .install_bundle(pkg, require_trusted_signature)?;
                    installed_ids.push(report.manifest.id.clone());
                    if self.plugin_market.check_execution_consent(&report).is_ok()
                        && self
                            .plugin_market
                            .mount_installed_onto_kernel(&self.kernel, &report.manifest.id)
                            .is_ok()
                    {
                        mounted_ids.push(report.manifest.id);
                    }
                }

                self.store.append_audit(
                    "private-plugin-registry",
                    "owner",
                    &format!(
                        "Synced {} packages from private registry '{}' ({})",
                        installed_ids.len(),
                        feed.registry_id,
                        registry_url
                    ),
                    &json!({
                        "registry_id": feed.registry_id,
                        "registry_url": registry_url,
                        "installed_ids": installed_ids,
                        "mounted_ids": mounted_ids,
                    }),
                )?;

                Ok(json!({
                    "registry_id": feed.registry_id,
                    "synced_count": installed_ids.len(),
                    "installed_ids": installed_ids,
                    "mounted_ids": mounted_ids,
                }))
            }

            "hal.attach_ring" => {
                let ring_slot = params
                    .get("ring_slot")
                    .and_then(Value::as_u64)
                    .unwrap_or(2) as u8;
                let label = params
                    .get("label")
                    .and_then(Value::as_str)
                    .unwrap_or("Expansion Storage Ring")
                    .to_owned();
                let capacity_gib = params
                    .get("capacity_gib")
                    .and_then(Value::as_u64)
                    .unwrap_or(4096);
                let used_gib = params
                    .get("used_gib")
                    .and_then(Value::as_u64)
                    .unwrap_or(512);
                let smart_temp_celsius = params
                    .get("smart_temp_celsius")
                    .and_then(Value::as_u64)
                    .unwrap_or(41) as u8;

                let topo = self.system_hal.attach_storage_ring(StorageRingModule {
                    ring_slot,
                    label,
                    capacity_gib,
                    used_gib,
                    smart_temp_celsius,
                    scrub_healthy: true,
                })?;
                Ok(serde_json::to_value(topo)?)
            }

            "hal.detach_ring" => {
                let ring_slot = params
                    .get("ring_slot")
                    .and_then(Value::as_u64)
                    .context("missing 'ring_slot' (2..=8)")? as u8;
                let topo = self.system_hal.detach_storage_ring(ring_slot)?;
                Ok(serde_json::to_value(topo)?)
            }

            "hal.dock.set_status" => {
                let healthy = params
                    .get("healthy")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                let topo = self.system_hal.set_dock_interconnect_healthy(healthy)?;
                Ok(serde_json::to_value(topo)?)
            }

            "hal.smart.inspect_json" => {
                let raw_json = params
                    .get("smartctl_json")
                    .and_then(Value::as_str)
                    .context("missing 'smartctl_json' string")?;
                let report = parse_smartctl_json(raw_json)?;
                if let Some(slot) = params.get("apply_to_ring_slot").and_then(Value::as_u64) {
                    let slot_u8 = slot as u8;
                    let current = self
                        .system_hal
                        .snapshot()
                        .storage_rings
                        .into_iter()
                        .find(|r| r.ring_slot == slot_u8);
                    let ring = match current {
                        Some(mut existing) => {
                            existing.smart_temp_celsius = report.temperature_celsius;
                            existing.scrub_healthy = report.smart_passed;
                            existing
                        }
                        None => StorageRingModule {
                            ring_slot: slot_u8,
                            label: format!("Ring-{slot_u8:02} · {}", report.model_name),
                            capacity_gib: 4096,
                            used_gib: 1024,
                            smart_temp_celsius: report.temperature_celsius,
                            scrub_healthy: report.smart_passed,
                        },
                    };
                    let _ = self.system_hal.attach_storage_ring(ring)?;
                }
                Ok(serde_json::to_value(report)?)
            }

            "workflows.compare_quotes" => {
                let (quote_a, quote_b) = if let Some(combined) =
                    params.get("combined").and_then(Value::as_str)
                {
                    combined.split_once("===QUOTE_B===").unwrap_or((combined, ""))
                } else {
                    (
                        params
                            .get("quote_a")
                            .and_then(Value::as_str)
                            .context("missing 'quote_a'")?,
                        params
                            .get("quote_b")
                            .and_then(Value::as_str)
                            .context("missing 'quote_b'")?,
                    )
                };
                let report = compare_two_quotes(quote_a, quote_b);
                Ok(serde_json::to_value(report)?)
            }

            "workflows.verify_patch" => {
                let base_source = params
                    .get("base_source")
                    .and_then(Value::as_str)
                    .context("missing 'base_source'")?;
                let patch_diff = params
                    .get("patch_diff")
                    .and_then(Value::as_str)
                    .context("missing 'patch_diff'")?;
                let patched = verify_and_apply_isolated_patch(base_source, patch_diff)?;
                Ok(json!({ "clean": true, "patched_preview": patched }))
            }

            "workflows.verify_patch_and_test" => {
                let base_source = params
                    .get("base_source")
                    .and_then(Value::as_str)
                    .context("missing 'base_source'")?
                    .to_owned();
                let patch_diff = params
                    .get("patch_diff")
                    .and_then(Value::as_str)
                    .context("missing 'patch_diff'")?
                    .to_owned();
                let target_rel_path = params
                    .get("target_rel_path")
                    .and_then(Value::as_str)
                    .unwrap_or("patched_target.txt")
                    .to_owned();
                let test_program = params
                    .get("test_program")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned);
                let test_args: Vec<String> = params
                    .get("test_args")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                let timeout_ms = params
                    .get("timeout_ms")
                    .and_then(Value::as_u64)
                    .unwrap_or(10_000)
                    .clamp(100, 60_000);
                let scratch_root = self.sandbox_root.clone();

                let receipt = tokio::task::spawn_blocking(move || {
                    execute_isolated_patch_and_test(
                        &scratch_root,
                        &target_rel_path,
                        &base_source,
                        &patch_diff,
                        test_program.as_deref(),
                        &test_args,
                        Duration::from_millis(timeout_ms),
                    )
                })
                .await
                .context("isolated patch sandbox worker panicked")??;

                let receipt_val = serde_json::to_value(&receipt)?;
                if let Some(run_id) = params
                    .get("run_id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                {
                    let (holder, epoch) = {
                        let guard = self.inner.lock().await;
                        let r = guard
                            .harness
                            .get_run(run_id)
                            .with_context(|| format!("unknown run_id '{run_id}'"))?;
                        let h = params
                            .get("device_id")
                            .and_then(Value::as_str)
                            .map(str::to_owned)
                            .or_else(|| r.holder_device_id.clone())
                            .unwrap_or_else(|| "dev-hub-local".to_owned());
                        let ep = params
                            .get("epoch")
                            .and_then(Value::as_u64)
                            .unwrap_or(r.epoch);
                        (h, ep)
                    };
                    let mut updates = BTreeMap::new();
                    if let Some(bs) = params.get("base_source").and_then(Value::as_str) {
                        updates.insert(
                            "base_file_snapshot".to_owned(),
                            Value::String(bs.to_owned()),
                        );
                    }
                    updates.insert("require_sandbox_test_pass".to_owned(), Value::Bool(true));
                    updates.insert("sandbox_test_receipt".to_owned(), receipt_val.clone());
                    let updated_run = self.inner.lock().await.harness.commit_step(
                        run_id,
                        &holder,
                        epoch,
                        format!(
                            "{run_id}-patch-test-{}-{}",
                            &receipt.patched_sha256[..12],
                            receipt.exit_code
                        ),
                        format!(
                            "Isolated patch sandbox test exit_code={} (passed={})",
                            receipt.exit_code, receipt.passed
                        ),
                        receipt_val.clone(),
                        updates,
                        now_epoch_secs(),
                    )?;
                    self.store
                        .save_bucket_entity("portable_runs", &updated_run.run_id, &updated_run)?;
                }

                Ok(receipt_val)
            }

            "workflows.verify_http_readback" => {
                let url = params
                    .get("url")
                    .and_then(Value::as_str)
                    .context("missing 'url'")?;
                let expect_contains: Vec<String> = params
                    .get("expect_contains")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();

                let use_direct = mocon_compute_pool::normalize_and_classify_endpoint(url)
                    .map(|(_, loc)| loc.is_user_owned_infrastructure())
                    .unwrap_or(false);
                let client = if use_direct {
                    &self.direct_http
                } else {
                    &self.cloud_http
                };
                let resp = client
                    .get(url)
                    .timeout(Duration::from_secs(12))
                    .send()
                    .await
                    .with_context(|| format!("HTTP readback GET failed for '{url}'"))?;
                let status_code = resp.status().as_u16();
                let body_text = resp.text().await.unwrap_or_default();

                let mut missing = Vec::new();
                for needle in &expect_contains {
                    if !body_text.contains(needle) {
                        missing.push(needle.clone());
                    }
                }
                let matched_count = expect_contains.len().saturating_sub(missing.len());
                let passed = (200..300).contains(&status_code) && missing.is_empty();
                let receipt = json!({
                    "url": url,
                    "status_code": status_code,
                    "passed": passed,
                    "matched_count": matched_count,
                    "missing_selectors": missing,
                    "verified_at_epoch_secs": now_epoch_secs(),
                });

                if let Some(run_id) = params
                    .get("run_id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                {
                    let (holder, epoch) = {
                        let guard = self.inner.lock().await;
                        let r = guard
                            .harness
                            .get_run(run_id)
                            .with_context(|| format!("unknown run_id '{run_id}'"))?;
                        let h = params
                            .get("device_id")
                            .and_then(Value::as_str)
                            .map(str::to_owned)
                            .or_else(|| r.holder_device_id.clone())
                            .unwrap_or_else(|| "dev-hub-local".to_owned());
                        let ep = params
                            .get("epoch")
                            .and_then(Value::as_u64)
                            .unwrap_or(r.epoch);
                        (h, ep)
                    };
                    let mut updates = BTreeMap::new();
                    updates.insert("http_readback_receipt".to_owned(), receipt.clone());
                    let updated_run = self.inner.lock().await.harness.commit_step(
                        run_id,
                        &holder,
                        epoch,
                        format!("{run_id}-http-readback-{}", now_epoch_secs()),
                        format!("HTTP readback {status_code} on {url} (passed={passed})"),
                        receipt.clone(),
                        updates,
                        now_epoch_secs(),
                    )?;
                    self.store
                        .save_bucket_entity("portable_runs", &updated_run.run_id, &updated_run)?;
                }

                Ok(receipt)
            }

            "workflows.drj_digest" => {
                let query = params
                    .get("query")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let raw_sources = params
                    .get("raw_sources")
                    .and_then(Value::as_str)
                    .context("missing 'raw_sources'")?;
                let digest = digest_drj_sources(query, raw_sources);
                Ok(serde_json::to_value(digest)?)
            }

            "workflows.webhook.register" => {
                let hook_id = params
                    .get("hook_id")
                    .and_then(Value::as_str)
                    .context("missing 'hook_id'")?;
                let title = params
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or(hook_id);
                let secret = params
                    .get("secret")
                    .and_then(Value::as_str)
                    .context("missing 'secret'")?;
                let prompt_template = params
                    .get("prompt_template")
                    .and_then(Value::as_str)
                    .unwrap_or("Handle webhook payload:\n{{payload}}");
                let nas_query = params
                    .get("nas_query")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned);
                let goal_mode = params
                    .get("goal_mode")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);

                let cfg = self.webhooks.register_webhook(
                    hook_id,
                    title,
                    secret,
                    prompt_template,
                    nas_query,
                    goal_mode,
                )?;
                self.store
                    .save_bucket_entity("webhooks", &cfg.hook_id, &cfg)?;
                self.store.append_audit(
                    "webhook",
                    "owner",
                    &format!("Registered incoming webhook '{}'", cfg.hook_id),
                    &json!({ "hook_id": cfg.hook_id, "title": cfg.title }),
                )?;
                Ok(serde_json::to_value(cfg)?)
            }

            "fabric.federation.set_secret" => {
                let secret = params
                    .get("secret")
                    .and_then(Value::as_str)
                    .context("missing 'secret'")?;
                self.inner
                    .lock()
                    .await
                    .device_graph
                    .set_inbound_federation_secret(secret)?;
                Ok(json!({ "configured": true }))
            }

            "fabric.federation.sync_peer" => {
                self.inner
                    .lock()
                    .await
                    .billing
                    .cluster_plan()
                    .check_tier_gate_at(
                        "multi-cluster-federation",
                        ClusterPlanTier::Advanced,
                        now_epoch_secs(),
                    )?;
                let peer_gateway_url = params
                    .get("peer_gateway_url")
                    .and_then(Value::as_str)
                    .context("missing 'peer_gateway_url'")?
                    .trim_end_matches('/')
                    .to_owned();
                let secret = params
                    .get("secret")
                    .and_then(Value::as_str)
                    .context("missing 'secret'")?;

                let export_url = format!("{peer_gateway_url}/v1/federation/export");
                let use_direct =
                    mocon_compute_pool::normalize_and_classify_endpoint(&peer_gateway_url)
                        .map(|(_, loc)| loc.is_user_owned_infrastructure())
                        .unwrap_or(false);
                let client = if use_direct {
                    &self.direct_http
                } else {
                    &self.cloud_http
                };

                let resp = client
                    .post(&export_url)
                    .bearer_auth(secret)
                    .timeout(Duration::from_secs(15))
                    .send()
                    .await
                    .with_context(|| format!("failed to contact peer cluster at {export_url}"))?;
                if !resp.status().is_success() {
                    bail!(
                        "peer federation export rejected with HTTP {}",
                        resp.status()
                    );
                }
                let export: FederatedClusterExport = resp
                    .json()
                    .await
                    .context("invalid FederatedClusterExport JSON from peer cluster")?;

                let peer_cluster_id = params
                    .get("peer_cluster_id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or(&export.cluster_id)
                    .to_owned();

                let mut imported_nodes = 0usize;
                let mut imported_models = 0usize;
                let proxy_v1_url = format!("{peer_gateway_url}/v1/");

                {
                    let mut guard = self.inner.lock().await;
                    let state = &mut *guard;

                    let peer_cluster = DeviceCluster {
                        cluster_id: peer_cluster_id.clone(),
                        display_name: format!("联邦集群 ({peer_cluster_id})"),
                        tier_plan: "federated".to_owned(),
                        relay_endpoint: Some(peer_gateway_url.clone()),
                    };
                    self.store
                        .save_bucket_entity("clusters", &peer_cluster_id, &peer_cluster)?;
                    state.device_graph.upsert_cluster(peer_cluster);

                    let link = state.device_graph.upsert_federation_link(
                        peer_cluster_id.clone(),
                        peer_gateway_url.clone(),
                        secret,
                    );
                    self.store.save_bucket_entity(
                        "federation_links",
                        &link.peer_cluster_id,
                        &link,
                    )?;

                    for mut node in export.compute_nodes {
                        if !node.node_id.starts_with("fed-") {
                            node.node_id = format!("fed-{peer_cluster_id}-{}", node.node_id);
                        }
                        node.cluster_id = peer_cluster_id.clone();
                        node.location = ComputeLocation::RemoteCluster;
                        node.endpoint_url = proxy_v1_url.clone();

                        self.store.save_compute_node(&node)?;
                        for m in &node.models {
                            imported_models += 1;
                            state.member_endpoints.insert(
                                format!("{}::{}", node.node_id, m.id),
                                proxy_v1_url.clone(),
                            );
                        }
                        let prefix = format!("{}::", node.node_id);
                        state.pool.register_node(node, &mut state.billing);
                        for m in state.billing.members() {
                            if m.member_id.starts_with(&prefix) {
                                let _ = self.store.save_pool_member(&m);
                            }
                        }
                        imported_nodes += 1;
                    }

                    for mut dev in export.devices {
                        if !dev.device_id.starts_with("fed-") {
                            dev.device_id = format!("fed-{peer_cluster_id}-{}", dev.device_id);
                        }
                        dev.cluster_id = peer_cluster_id.clone();
                        dev.token_sha256_hex.clear();
                        self.store
                            .save_bucket_entity("paired_devices", &dev.device_id, &dev)?;
                        state.device_graph.upsert_device(dev);
                    }
                }

                self.store.append_audit(
                    "federation",
                    &peer_cluster_id,
                    &format!(
                        "Synced federated cluster '{peer_cluster_id}' ({imported_nodes} nodes, {imported_models} models)"
                    ),
                    &json!({
                        "peer_cluster_id": peer_cluster_id,
                        "peer_gateway_url": peer_gateway_url,
                        "imported_nodes": imported_nodes,
                        "imported_models": imported_models,
                    }),
                )?;

                Ok(json!({
                    "peer_cluster_id": peer_cluster_id,
                    "imported_nodes": imported_nodes,
                    "imported_models": imported_models,
                }))
            }

            "harness.run.execute" => {
                let effective_params = match self
                    .kernel
                    .dispatch_hook(HookPoint::AgentIntentResolve, params.clone())?
                {
                    HookDecision::Modify { payload } => payload,
                    HookDecision::Deny { reason } => bail!("Intent blocked: {reason}"),
                    _ => params,
                };

                let title = effective_params
                    .get("title")
                    .and_then(Value::as_str)
                    .context("missing 'title'")?;
                let prompt = effective_params
                    .get("prompt")
                    .and_then(Value::as_str)
                    .unwrap_or(title);
                let nas_query = effective_params
                    .get("nas_query")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty());
                let privacy_strict = effective_params
                    .get("privacy_strict")
                    .and_then(Value::as_bool)
                    .unwrap_or(nas_query.is_some());
                let verifier_id = effective_params
                    .get("verifier_id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned);
                let enable_goal_mode = effective_params
                    .get("goal_mode")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                let local_compute_only_repairs = effective_params
                    .get("local_compute_only_repairs")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let max_repair_rounds = effective_params
                    .get("max_repair_rounds")
                    .and_then(Value::as_u64)
                    .map(|v| v as u32)
                    .unwrap_or(2);
                let enable_tools = effective_params
                    .get("enable_tools")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let parent_run_override = effective_params
                    .get("parent_run_id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned);
                let resolved_intent = effective_params
                    .get("resolved_intent")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                let initial_state: BTreeMap<String, Value> = effective_params
                    .get("initial_state")
                    .and_then(Value::as_object)
                    .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                    .unwrap_or_default();

                // 1. Optional NAS Private RAG verified retrieval + PromptGuard firewall scan
                let citations = if let Some(q) = nas_query {
                    self.nas_rag.search(&RagQuery {
                        collection_id: "homelab-vault".to_owned(),
                        query: q.to_owned(),
                        top_k: 3,
                        privacy_strict,
                    })?
                } else {
                    Vec::new()
                };
                let citations_cnt = citations.len();
                let current_profile = self.inner.lock().await.profile;
                let compress_locally = effective_params
                    .get("compress_evidence_locally")
                    .and_then(Value::as_bool)
                    .unwrap_or(current_profile == RoutingProfile::MaxFrontier && !privacy_strict);

                let (evidence_context, compressed_stats) = if citations.is_empty() {
                    (String::new(), None)
                } else if compress_locally {
                    let q_str = nas_query.unwrap_or(prompt);
                    let max_lines = effective_params
                        .get("max_lines_per_citation")
                        .and_then(Value::as_u64)
                        .unwrap_or(2) as usize;
                    let distilled = compress_citations_for_cloud(q_str, &citations, max_lines);
                    let assembled = format!(
                        "\n\nLocally Distilled NAS Evidence (saved ~{} tokens):\n{}",
                        distilled.estimated_tokens_saved, distilled.distilled_context
                    );
                    if let HookDecision::Deny { reason } = self.kernel.dispatch_hook(
                        HookPoint::AgentContextAssemble,
                        json!({ "untrusted_context": assembled }),
                    )? {
                        bail!("{reason}");
                    }
                    (assembled, Some(distilled))
                } else {
                    let blocks: Vec<String> = citations
                        .iter()
                        .map(|c| {
                            format!(
                                "[{} L{}-L{} sha256:{}]\n{}",
                                c.document_path,
                                c.line_start,
                                c.line_end,
                                &c.content_sha256[..12],
                                c.verbatim_excerpt
                            )
                        })
                        .collect();
                    let assembled = format!(
                        "\n\nVerified Private NAS Evidence:\n{}",
                        blocks.join("\n---\n")
                    );
                    if let HookDecision::Deny { reason } = self.kernel.dispatch_hook(
                        HookPoint::AgentContextAssemble,
                        json!({ "untrusted_context": assembled }),
                    )? {
                        bail!("{reason}");
                    }
                    (assembled, None)
                };

                // 2. Create PortableRun with AcceptancePolicy & optional Goal Mode
                let mut run = self.inner.lock().await.harness.create_run(
                    title,
                    "dev-hub-local",
                    BTreeSet::new(),
                    16,
                    AcceptancePolicy {
                        verifier_id,
                        goal_mode: enable_goal_mode.then(|| GoalModePolicy {
                            max_repair_rounds,
                            local_compute_only_repairs,
                            ..GoalModePolicy::default()
                        }),
                    },
                    now_epoch_secs(),
                );
                if !initial_state.is_empty() {
                    run = self.inner.lock().await.harness.commit_step(
                        &run.run_id,
                        "dev-hub-local",
                        run.epoch,
                        format!("{}-init-state", run.run_id),
                        "Seeded initial workflow scoped state",
                        json!({}),
                        initial_state,
                        now_epoch_secs(),
                    )?;
                }
                self.store.save_bucket_entity("portable_runs", &run.run_id, &run)?;

                let openai_tools: Vec<Value> = if enable_tools {
                    self.kernel
                        .tools()
                        .into_iter()
                        .map(|t| {
                            json!({
                                "type": "function",
                                "function": {
                                    "name": t.name,
                                    "description": t.description,
                                    "parameters": t.input_schema
                                }
                            })
                        })
                        .collect()
                } else {
                    Vec::new()
                };

                // 3. Autonomous Inner Tool Loop + Outer Ralph Loop until OutcomeGate settles!
                let mut rounds_executed = 0u32;
                while run.state == RunLifecycle::Running {
                    rounds_executed += 1;
                    let repair_note = if let Some(brief) = &run.ralph_brief {
                        format!(
                            "\n\n[Goal Mode Repair Round {}] Fix failed items: {:?}. Next step: {}",
                            brief.repair_round, brief.failed_items, brief.suggested_next_step
                        )
                    } else {
                        String::new()
                    };
                    let force_local_repair = run
                        .acceptance
                        .goal_mode
                        .as_ref()
                        .is_some_and(|g| g.local_compute_only_repairs && run.repair_rounds_used > 0);

                    let holder = run
                        .holder_device_id
                        .clone()
                        .unwrap_or_else(|| "dev-hub-local".to_owned());
                    let epoch = run.epoch;

                    let memory_hits = self
                        .hybrid_memory
                        .recall(prompt, 2, now_epoch_secs())
                        .unwrap_or_default();
                    let memory_context = if memory_hits.is_empty() {
                        String::new()
                    } else {
                        let lines: Vec<String> = memory_hits
                            .iter()
                            .map(|m| format!("- [{}] {}", m.entry.memory_id, m.entry.fact))
                            .collect();
                        format!("\n\nRecalled Long-Term Hybrid Memory:\n{}", lines.join("\n"))
                    };

                    let mut messages = vec![json!({
                        "role": "user",
                        "content": format!("{prompt}{memory_context}{evidence_context}{repair_note}")
                    })];
                    let mut dynamic_citations_cnt = 0usize;
                    let mut reply_text = String::new();
                    let mut last_route_sel: Option<RouteSelection> = None;

                    for inner_turn in 0..4u32 {
                        let mut chat_req = json!({
                            "model": "auto",
                            "_mocon_privacy_strict": privacy_strict || force_local_repair,
                            "messages": messages,
                        });
                        if !openai_tools.is_empty() {
                            chat_req["tools"] = Value::Array(openai_tools.clone());
                        }

                        let root_attr_id = parent_run_override
                            .as_deref()
                            .unwrap_or(&run.run_id);
                        let (_, chat_resp, route_sel) = self
                            .execute_routed_chat(
                                None,
                                Some(&run.run_id),
                                Some(root_attr_id),
                                chat_req,
                            )
                            .await
                            .map_err(|(_, msg)| anyhow::anyhow!(msg))?;
                        last_route_sel = Some(route_sel);

                        let assistant_msg = chat_resp["choices"][0]["message"].clone();
                        reply_text = assistant_msg
                            .get("content")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned();

                        let tool_calls = assistant_msg
                            .get("tool_calls")
                            .and_then(Value::as_array)
                            .cloned()
                            .unwrap_or_default();

                        if tool_calls.is_empty() || !enable_tools {
                            break;
                        }

                        messages.push(assistant_msg);
                        for (t_idx, tc) in tool_calls.iter().enumerate() {
                            let call_id = tc
                                .get("id")
                                .and_then(Value::as_str)
                                .unwrap_or("call_1")
                                .to_owned();
                            let tool_name = tc["function"]["name"]
                                .as_str()
                                .unwrap_or("unknown_tool")
                                .to_owned();
                            let raw_args = tc["function"]["arguments"].as_str().unwrap_or("{}");
                            let args_json: Value = serde_json::from_str(raw_args)
                                .unwrap_or_else(|_| json!({ "text": raw_args }));

                            let hook_decision = self.kernel.dispatch_hook(
                                HookPoint::AgentPreTool,
                                json!({
                                    "run_id": run.run_id,
                                    "tool": tool_name,
                                    "arguments": args_json
                                }),
                            )?;

                            match hook_decision {
                                HookDecision::RequireApproval {
                                    prompt: approval_prompt,
                                    risk_level,
                                } => {
                                    let _ = self.approvals.request_approval(
                                        &run.run_id,
                                        &tool_name,
                                        &approval_prompt,
                                        risk_level,
                                    )?;
                                    let suspended =
                                        self.inner.lock().await.harness.suspend_for_human(
                                            &run.run_id,
                                            &holder,
                                            epoch,
                                            HitlTicket::ToolApproval {
                                                action: tool_name,
                                                prompt: approval_prompt,
                                            },
                                            now_epoch_secs(),
                                        )?;
                                    self.store.save_bucket_entity(
                                        "portable_runs",
                                        &suspended.run_id,
                                        &suspended,
                                    )?;
                                    return Ok(json!({
                                        "run": suspended,
                                        "rounds_executed": rounds_executed,
                                        "verified_citations": citations
                                    }));
                                }
                                HookDecision::Deny { reason } => {
                                    messages.push(json!({
                                        "role": "tool",
                                        "tool_call_id": call_id,
                                        "content": format!("Tool blocked by policy hook: {reason}")
                                    }));
                                }
                                other_decision => {
                                    let effective_args = match other_decision {
                                        HookDecision::Modify { payload } => payload
                                            .get("arguments")
                                            .cloned()
                                            .unwrap_or_else(|| args_json.clone()),
                                        _ => args_json.clone(),
                                    };
                                    let mut scoped_updates = BTreeMap::new();
                                    let tool_out = self
                                        .execute_harness_tool(
                                            &tool_name,
                                            &effective_args,
                                            &mut scoped_updates,
                                            &mut dynamic_citations_cnt,
                                        )
                                        .await?;
                                    run = self.inner.lock().await.harness.commit_step(
                                        &run.run_id,
                                        &holder,
                                        epoch,
                                        format!(
                                            "{}-r{rounds_executed}-t{inner_turn}-{t_idx}",
                                            run.run_id
                                        ),
                                        format!("Executed tool '{tool_name}'"),
                                        effective_args,
                                        scoped_updates,
                                        now_epoch_secs(),
                                    )?;
                                    messages.push(json!({
                                        "role": "tool",
                                        "tool_call_id": call_id,
                                        "content": tool_out
                                    }));
                                }
                            }
                        }
                    }

                    if let Some(route_sel) = last_route_sel {
                        self.inner.lock().await.harness.commit_step(
                            &run.run_id,
                            &holder,
                            epoch,
                            format!("{}-round-{rounds_executed}", run.run_id),
                            format!("Executed model {} via {:?}", route_sel.model, route_sel.tier),
                            json!({ "member": route_sel.selected_member_id }),
                            BTreeMap::new(),
                            now_epoch_secs(),
                        )?;
                    }

                    let mut candidate = DeliverableArtifact::new_text(
                        "deliverable.md",
                        "text/markdown",
                        reply_text,
                        citations_cnt + dynamic_citations_cnt,
                    );
                    match self.kernel.dispatch_hook(
                        HookPoint::AgentOutcomeGate,
                        json!({
                            "run_id": run.run_id,
                            "device_id": holder,
                            "epoch": epoch,
                            "candidate": candidate,
                        }),
                    )? {
                        HookDecision::Deny { reason } => {
                            bail!("AgentOutcomeGate hook rejected deliverable: {reason}");
                        }
                        HookDecision::Modify { payload } => {
                            if let Some(c_val) = payload.get("candidate")
                                && let Ok(updated_cand) =
                                    serde_json::from_value::<DeliverableArtifact>(c_val.clone())
                            {
                                candidate = updated_cand;
                            }
                        }
                        _ => {}
                    }
                    let (updated, _) = self.inner.lock().await.harness.evaluate_turn_outcome(
                        &run.run_id,
                        &holder,
                        epoch,
                        Some(candidate),
                        now_epoch_secs(),
                    )?;
                    run = updated;
                    self.store.save_bucket_entity("portable_runs", &run.run_id, &run)?;
                }

                Ok(json!({
                    "run": run,
                    "rounds_executed": rounds_executed,
                    "resolved_intent": resolved_intent,
                    "verified_citations": citations,
                    "compressed_evidence": compressed_stats,
                }))
            }

            "harness.run.fanout_subagents" => self.fanout_subagents_boxed(params).await,

            "cluster.plan.get" => {
                let summary = self.inner.lock().await.billing.cluster_plan().summary();
                Ok(serde_json::to_value(summary)?)
            }

            "cluster.plan.set" => {
                let tier: ClusterPlanTier = params
                    .get("tier")
                    .cloned()
                    .map(serde_json::from_value)
                    .transpose()?
                    .unwrap_or(ClusterPlanTier::Free);
                let enforcement: EntitlementEnforcementMode = params
                    .get("enforcement")
                    .cloned()
                    .map(serde_json::from_value)
                    .transpose()?
                    .unwrap_or(EntitlementEnforcementMode::OpenCorePermissive);
                let active_seats = params
                    .get("active_seats")
                    .and_then(Value::as_u64)
                    .unwrap_or(1) as u32;
                let cfg = ClusterEntitlementConfig {
                    tier,
                    enforcement,
                    active_seats: active_seats.max(1),
                    ..ClusterEntitlementConfig::default()
                };
                let (saved_cfg, summary) = {
                    let mut guard = self.inner.lock().await;
                    guard.billing.set_cluster_plan(cfg);
                    let cur = guard.billing.cluster_plan().clone();
                    let sum = cur.summary();
                    (cur, sum)
                };
                self.store
                    .save_bucket_entity("cluster_plan", "primary", &saved_cfg)?;
                self.store.append_audit(
                    "cluster-plan",
                    "owner",
                    &format!("Updated BYOC cluster subscription tier to {:?} ({:?})", tier, enforcement),
                    &serde_json::to_value(&summary)?,
                )?;
                Ok(serde_json::to_value(summary)?)
            }

            "billing.routing_policy.list" => {
                let guard = self.inner.lock().await;
                Ok(json!({
                    "policies": guard.billing.list_routing_policies(),
                    "active": guard.billing.active_custom_policy(),
                }))
            }

            "billing.routing_policy.set_active" => {
                let policy_id = params
                    .get("policy_id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty());
                {
                    let mut guard = self.inner.lock().await;
                    guard.billing.set_active_custom_policy(policy_id)?;
                }
                if let Some(pid) = policy_id {
                    self.store
                        .save_bucket_entity("active_routing_policy", "primary", &pid)?;
                } else {
                    let _ = self.store.delete_bucket_entity("active_routing_policy", "primary");
                }
                Ok(json!({ "active_custom_routing_policy": policy_id }))
            }

            "security.dlp.upsert_rule" => {
                self.inner
                    .lock()
                    .await
                    .billing
                    .cluster_plan()
                    .check_tier_gate_at(
                        "custom-dlp-regex-rules",
                        ClusterPlanTier::Advanced,
                        now_epoch_secs(),
                    )?;
                let rule: CustomDlpRule =
                    serde_json::from_value(params).context("invalid CustomDlpRule payload")?;
                let saved = self.dlp.upsert_custom_rule(rule)?;
                self.store
                    .save_bucket_entity("custom_dlp_rules", &saved.rule_id, &saved)?;
                self.store.append_audit(
                    "dlp-rule",
                    "owner",
                    &format!("Upserted custom DLP rule '{}'", saved.rule_id),
                    &serde_json::to_value(&saved)?,
                )?;
                Ok(serde_json::to_value(saved)?)
            }

            "security.dlp.remove_rule" => {
                let rule_id = params
                    .get("rule_id")
                    .and_then(Value::as_str)
                    .context("missing 'rule_id'")?;
                let removed = self.dlp.remove_custom_rule(rule_id);
                let _ = self.store.delete_bucket_entity("custom_dlp_rules", rule_id);
                Ok(json!({ "removed": removed, "rule_id": rule_id }))
            }

            "security.dlp.list_rules" => Ok(serde_json::to_value(self.dlp.list_custom_rules())?),

            "security.hitl.upsert_webhook" => {
                self.inner
                    .lock()
                    .await
                    .billing
                    .cluster_plan()
                    .check_tier_gate_at(
                        "external-hitl-push-webhook",
                        ClusterPlanTier::Pro,
                        now_epoch_secs(),
                    )?;
                let channel: HitlWebhookChannel =
                    serde_json::from_value(params).context("invalid HitlWebhookChannel payload")?;
                let saved = self.hitl_webhooks.upsert_channel(channel)?;
                self.store
                    .save_bucket_entity("hitl_webhooks", &saved.channel_id, &saved)?;
                self.store.append_audit(
                    "hitl-webhook",
                    "owner",
                    &format!("Registered HITL webhook channel '{}' ({})", saved.channel_id, saved.platform),
                    &json!({ "channel_id": saved.channel_id, "platform": saved.platform, "webhook_url": saved.webhook_url }),
                )?;
                Ok(serde_json::to_value(saved)?)
            }

            "security.hitl.list_webhooks" => {
                Ok(serde_json::to_value(self.hitl_webhooks.list_channels())?)
            }

            "protocol.register_custom" => {
                let proto: CustomProtocolTemplate = serde_json::from_value(params)
                    .context("invalid CustomProtocolTemplate payload")?;
                let _ = mount_plugin(&self.kernel, &proto);
                self.store
                    .save_bucket_entity("custom_protocols", &proto.protocol_id, &proto)?;
                self.custom_protocols
                    .lock()
                    .await
                    .insert(proto.protocol_id.clone(), proto.clone());
                Ok(serde_json::to_value(proto)?)
            }

            "protocol.list_custom" => {
                let list: Vec<CustomProtocolTemplate> = self
                    .custom_protocols
                    .lock()
                    .await
                    .values()
                    .cloned()
                    .collect();
                Ok(serde_json::to_value(list)?)
            }

            "hal.refresh_telemetry" => {
                let topo = self.system_hal.refresh_host_telemetry()?;
                Ok(serde_json::to_value(topo)?)
            }

            "hal.ota.create_checkpoint" => {
                let label = params
                    .get("label")
                    .and_then(Value::as_str)
                    .unwrap_or("pre-ota-update");
                let meta = self.create_ota_checkpoint(label)?;
                self.store.append_audit(
                    "ota-checkpoint",
                    "system-hal",
                    &format!("Created SHA-256 OTA checkpoint '{}'", meta.checkpoint_id),
                    &serde_json::to_value(&meta)?,
                )?;
                Ok(serde_json::to_value(meta)?)
            }

            "hal.ota.list_checkpoints" => Ok(serde_json::to_value(self.list_ota_checkpoints()?)?),

            "hal.ota.atomic_rollback" => {
                let cid = params
                    .get("checkpoint_id")
                    .and_then(Value::as_str)
                    .context("missing 'checkpoint_id'")?;
                let meta = self.atomic_ota_rollback(cid).await?;
                Ok(serde_json::to_value(meta)?)
            }

            "market.publisher.trust_key" => {
                let pub_id = params
                    .get("publisher_id")
                    .and_then(Value::as_str)
                    .context("missing 'publisher_id'")?;
                let pk = params
                    .get("public_key_b64")
                    .and_then(Value::as_str)
                    .context("missing 'public_key_b64'")?;
                let trusted = self.plugin_market.trust_publisher_key(pub_id, pk)?;
                self.store.append_audit(
                    "marketplace-keyring",
                    "owner",
                    &format!("Trusted Ed25519 publisher key '{}'", trusted.publisher_id),
                    &serde_json::to_value(&trusted)?,
                )?;
                Ok(serde_json::to_value(trusted)?)
            }

            "market.publisher.list" => {
                Ok(serde_json::to_value(self.plugin_market.list_trusted_publishers()?)?)
            }

            "market.permissions.grant" => {
                let plugin_id = params
                    .get("plugin_id")
                    .and_then(Value::as_str)
                    .context("missing 'plugin_id'")?;
                let perms: BTreeSet<String> = params
                    .get("permissions")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                let granted = self.plugin_market.grant_plugin_permissions(plugin_id, perms)?;
                self.store.append_audit(
                    "marketplace-permissions",
                    "owner",
                    &format!("Granted permissions to plugin '{plugin_id}'"),
                    &json!({ "plugin_id": plugin_id, "permissions": granted }),
                )?;
                Ok(json!({ "plugin_id": plugin_id, "permissions": granted }))
            }

            "market.permissions.list" => Ok(serde_json::to_value(
                self.plugin_market.list_all_granted_permissions()?,
            )?),

            "market.install_bundle" => {
                let strict = params
                    .get("require_trusted_signature")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                let bundle_val = params
                    .get("bundle")
                    .cloned()
                    .context("missing 'bundle' payload")?;
                let bundle: PublishedPluginBundle = serde_json::from_value(bundle_val)
                    .context("invalid PublishedPluginBundle JSON")?;
                let rep = self.plugin_market.install_bundle(&bundle, strict)?;
                self.plugin_market
                    .mount_installed_onto_kernel(&self.kernel, &rep.manifest.id)?;
                self.store.append_audit(
                    "marketplace-bundle",
                    "owner",
                    &format!("Verified & installed plugin bundle '{}'", rep.manifest.id),
                    &json!({
                        "plugin_id": rep.manifest.id,
                        "sha256": rep.package_sha256,
                        "trust_level": rep.trust_level,
                    }),
                )?;
                Ok(serde_json::to_value(rep)?)
            }

            "market.import_skill" => {
                let path_str = params
                    .get("path")
                    .and_then(Value::as_str)
                    .context("missing 'path' to SKILL.md or directory")?;
                let override_id = params.get("id").and_then(Value::as_str);
                let staging = self
                    .sandbox_root
                    .join(format!("skill-import-{}", now_epoch_secs()));
                if staging.exists() {
                    let _ = std::fs::remove_dir_all(&staging);
                }
                let audited = import_skill_markdown(Path::new(path_str), &staging, override_id)?;
                let installed = self
                    .plugin_market
                    .install_from_dir(&staging, Some(&audited.package_sha256))?;
                let _ = std::fs::remove_dir_all(&staging);
                self.plugin_market
                    .mount_installed_onto_kernel(&self.kernel, &installed.manifest.id)?;
                Ok(serde_json::to_value(installed)?)
            }

            "market.install_remote_url" => {
                let url = params
                    .get("url")
                    .and_then(Value::as_str)
                    .context("missing 'url' (expected remote SKILL.md or .mocon-pkg.json URL)")?;
                let expected_sha256 = params
                    .get("expected_sha256")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty());
                let inspect_only = params
                    .get("inspect_only")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let override_id = params.get("id").and_then(Value::as_str);
                let strict_sig = params
                    .get("require_trusted_signature")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);

                let use_direct = mocon_compute_pool::normalize_and_classify_endpoint(url)
                    .map(|(_, loc)| loc.is_user_owned_infrastructure())
                    .unwrap_or(false);
                let client = if use_direct {
                    &self.direct_http
                } else {
                    &self.cloud_http
                };
                let resp = client
                    .get(url)
                    .timeout(Duration::from_secs(15))
                    .send()
                    .await
                    .with_context(|| format!("failed to fetch remote plugin/skill URL '{url}'"))?;
                if !resp.status().is_success() {
                    bail!("remote plugin/skill URL '{}' returned HTTP {}", url, resp.status());
                }
                let body_text = resp.text().await?;

                // Branch A: `.mocon-pkg.json` bundle
                if url.ends_with(".mocon-pkg.json")
                    || (body_text.trim_start().starts_with('{')
                        && body_text.contains("\"files_b64\""))
                {
                    let bundle: PublishedPluginBundle = serde_json::from_str(&body_text)
                        .context("invalid remote PublishedPluginBundle JSON")?;
                    if let Some(exp) = expected_sha256
                        && !bundle.package_sha256.eq_ignore_ascii_case(exp.trim())
                    {
                        bail!(
                            "remote bundle SHA-256 mismatch: expected {}, got {}",
                            exp.trim(),
                            bundle.package_sha256
                        );
                    }
                    if inspect_only {
                        return Ok(json!({
                            "inspected_only": true,
                            "kind": "bundle",
                            "manifest": bundle.manifest,
                            "package_sha256": bundle.package_sha256,
                            "signed": bundle.signature.is_some(),
                        }));
                    }
                    let rep = self.plugin_market.install_bundle(&bundle, strict_sig)?;
                    let mounted = self
                        .plugin_market
                        .mount_installed_onto_kernel(&self.kernel, &rep.manifest.id)
                        .is_ok();
                    return Ok(json!({
                        "installed": true,
                        "mounted": mounted,
                        "report": rep,
                    }));
                }

                // Branch B: Remote / GitHub raw `SKILL.md`
                let staging = self
                    .sandbox_root
                    .join(format!("remote-skill-{}", now_epoch_secs()));
                if staging.exists() {
                    let _ = std::fs::remove_dir_all(&staging);
                }
                let (raw_sha256, audited) = import_skill_markdown_from_str(
                    &body_text,
                    &staging,
                    override_id,
                    expected_sha256,
                )?;
                if inspect_only {
                    let _ = std::fs::remove_dir_all(&staging);
                    return Ok(json!({
                        "inspected_only": true,
                        "kind": "skill-md",
                        "raw_skill_sha256": raw_sha256,
                        "report": audited,
                    }));
                }
                let pkg_dir = staging.join("pkg");
                let installed = self
                    .plugin_market
                    .install_from_dir(&pkg_dir, Some(&audited.package_sha256))?;
                let _ = std::fs::remove_dir_all(&staging);
                self.plugin_market
                    .mount_installed_onto_kernel(&self.kernel, &installed.manifest.id)?;
                self.store.append_audit(
                    "remote-skill-install",
                    "owner",
                    &format!("Installed & mounted remote SKILL.md '{}' from {url}", installed.manifest.id),
                    &json!({
                        "plugin_id": installed.manifest.id,
                        "url": url,
                        "raw_skill_sha256": raw_sha256,
                        "package_sha256": installed.package_sha256,
                    }),
                )?;
                Ok(json!({
                    "installed": true,
                    "mounted": true,
                    "raw_skill_sha256": raw_sha256,
                    "report": installed,
                }))
            }

            "market.license.activate_anonymous" => {
                let token = params
                    .get("token")
                    .and_then(Value::as_str)
                    .context("missing 'token' (expected mplic_...)")?;
                let now_ts = params
                    .get("now_epoch_secs")
                    .and_then(Value::as_u64)
                    .unwrap_or_else(now_epoch_secs);
                let (claims, split) = self
                    .plugin_market
                    .activate_commercial_license(token, now_ts)?;
                let remounted = self
                    .plugin_market
                    .mount_installed_onto_kernel(&self.kernel, &claims.plugin_id)
                    .is_ok();
                self.store.append_audit(
                    "commercial-plugin-license",
                    "accountless-voucher",
                    &format!(
                        "Activated anonymous commercial plugin license '{}' for '{}' (creator_payout=${:.2}, fee=${:.2})",
                        claims.anonymous_voucher_id,
                        claims.plugin_id,
                        (split.creator_payout_cents as f64) / 100.0,
                        (split.marketplace_fee_cents as f64) / 100.0,
                    ),
                    &json!({
                        "claims": claims,
                        "revenue_split": split,
                        "mounted": remounted,
                    }),
                )?;
                Ok(json!({
                    "activated": true,
                    "mounted": remounted,
                    "claims": claims,
                    "revenue_split": split,
                }))
            }

            "market.license.list" => Ok(serde_json::to_value(
                self.plugin_market.list_active_commercial_licenses()?,
            )?),

            "fabric.tunnel.upsert" => {
                let ep: ExternalTunnelEndpoint = serde_json::from_value(params)
                    .context("invalid ExternalTunnelEndpoint payload")?;
                let saved = self.external_tunnels.upsert_tunnel(ep)?;
                self.store
                    .save_bucket_entity("external_tunnels", &saved.tunnel_id, &saved)?;
                Ok(serde_json::to_value(saved)?)
            }

            "fabric.tunnel.remove" => {
                let tunnel_id = params
                    .get("tunnel_id")
                    .and_then(Value::as_str)
                    .context("missing 'tunnel_id'")?;
                let removed = self.external_tunnels.remove_tunnel(tunnel_id);
                let _ = self.store.delete_bucket_entity("external_tunnels", tunnel_id);
                Ok(json!({ "removed": removed, "tunnel_id": tunnel_id }))
            }

            "fabric.tunnel.list" => {
                Ok(serde_json::to_value(self.external_tunnels.list_tunnels())?)
            }

            "fabric.webrtc.configure_turn" => {
                self.inner
                    .lock()
                    .await
                    .billing
                    .cluster_plan()
                    .check_tier_gate_at(
                        "webrtc-turn-acceleration",
                        ClusterPlanTier::Pro,
                        now_epoch_secs(),
                    )?;
                let turn_urls: Vec<String> = params
                    .get("turn_urls")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                let turn_shared_secret = params
                    .get("turn_shared_secret")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned);
                let cfg = WebRtcTurnConfig {
                    turn_urls,
                    turn_shared_secret,
                };
                self.store
                    .save_bucket_entity("webrtc_turn_config", "primary", &cfg)?;
                *self.webrtc_turn.lock().await = cfg;
                Ok(json!({ "configured": true }))
            }

            "fabric.webrtc.ice_config" => {
                let device_id = params
                    .get("device_id")
                    .and_then(Value::as_str)
                    .unwrap_or("dev-hub-local");
                let ttl_secs = params
                    .get("ttl_secs")
                    .and_then(Value::as_u64)
                    .unwrap_or(3600);
                let self_hosted = self.load_self_hosted_network_config().unwrap_or_default();
                let servers = if !self_hosted.coturn_urls.is_empty() {
                    self_hosted.build_ice_servers(device_id, now_epoch_secs(), ttl_secs)
                } else {
                    let cfg = self.webrtc_turn.lock().await.clone();
                    generate_webrtc_ice_servers(
                        &cfg.turn_urls,
                        cfg.turn_shared_secret.as_deref(),
                        device_id,
                        now_epoch_secs(),
                        ttl_secs,
                    )
                };
                Ok(json!({ "ice_servers": servers }))
            }

            "fabric.webrtc.send_signal" => {
                let msg = WebRtcSignalMessage {
                    signal_id: String::new(),
                    sender_device_id: params
                        .get("sender_device_id")
                        .and_then(Value::as_str)
                        .unwrap_or("dev-hub-local")
                        .to_owned(),
                    target_device_id: params
                        .get("target_device_id")
                        .and_then(Value::as_str)
                        .context("missing 'target_device_id'")?
                        .to_owned(),
                    signal_kind: params
                        .get("signal_kind")
                        .and_then(Value::as_str)
                        .context("missing 'signal_kind'")?
                        .to_owned(),
                    payload: params.get("payload").cloned().unwrap_or(Value::Null),
                    created_epoch_secs: now_epoch_secs(),
                };
                let queued = self
                    .inner
                    .lock()
                    .await
                    .device_graph
                    .enqueue_webrtc_signal(msg)?;
                Ok(serde_json::to_value(queued)?)
            }

            "fabric.webrtc.poll_signals" => {
                let device_id = params
                    .get("device_id")
                    .and_then(Value::as_str)
                    .context("missing 'device_id'")?;
                let signals = self
                    .inner
                    .lock()
                    .await
                    .device_graph
                    .drain_webrtc_signals(device_id);
                Ok(json!({ "signals": signals }))
            }

            "rag.compress_for_cloud" => {
                let query = params
                    .get("query")
                    .and_then(Value::as_str)
                    .context("missing 'query'")?;
                let top_k = params.get("top_k").and_then(Value::as_u64).unwrap_or(3) as usize;
                let max_lines = params
                    .get("max_lines_per_citation")
                    .and_then(Value::as_u64)
                    .unwrap_or(2) as usize;
                let hits = self.nas_rag.search(&RagQuery {
                    collection_id: "homelab-vault".to_owned(),
                    query: query.to_owned(),
                    top_k,
                    privacy_strict: false,
                })?;
                let compressed = compress_citations_for_cloud(query, &hits, max_lines);
                Ok(serde_json::to_value(compressed)?)
            }

            "billing.analytics_report" => {
                let rep = self.inner.lock().await.billing.analytics_report();
                Ok(serde_json::to_value(rep)?)
            }

            "security.dlp.get_presets" => Ok(serde_json::to_value(self.dlp.preset_config())?),

            "security.dlp.configure_presets" => {
                let cfg: DlpPolicyPresetConfig = serde_json::from_value(params)
                    .context("invalid DlpPolicyPresetConfig payload")?;
                let applied = self.dlp.set_preset_config(cfg);
                self.store
                    .save_bucket_entity("dlp_preset_config", "primary", &applied)?;
                self.store.append_audit(
                    "dlp-presets",
                    "owner",
                    "Updated Cloud Egress DLP Infrastructure & PII presets",
                    &serde_json::to_value(&applied)?,
                )?;
                Ok(serde_json::to_value(applied)?)
            }

            "harness.run.reclaim_expired" => {
                let now_override = params.get("now_epoch_secs").and_then(Value::as_u64);
                let reclaimed = self.reclaim_expired_3a_leases(now_override).await?;
                Ok(json!({
                    "reclaimed_count": reclaimed.len(),
                    "runs": reclaimed,
                }))
            }

            "fabric.dark_hub.authorize_cluster" => {
                let cluster_id = params
                    .get("cluster_id")
                    .and_then(Value::as_str)
                    .context("missing 'cluster_id'")?
                    .trim()
                    .to_owned();
                let tunnel_secret = params
                    .get("tunnel_secret")
                    .and_then(Value::as_str)
                    .context("missing 'tunnel_secret'")?
                    .trim()
                    .to_owned();
                self.dark_edge_hub
                    .authorize_cluster(&cluster_id, &tunnel_secret)?;
                let rec = PersistedDarkClusterAuth {
                    cluster_id: cluster_id.clone(),
                    tunnel_secret,
                };
                self.store
                    .save_bucket_entity("dark_edge_clusters", &cluster_id, &rec)?;
                self.store.append_audit(
                    "dark-edge-relay",
                    "owner",
                    &format!("Authorized Dark Hub reverse tunnel for cluster '{cluster_id}'"),
                    &json!({ "cluster_id": cluster_id }),
                )?;
                Ok(json!({ "authorized": true, "cluster_id": cluster_id }))
            }

            "fabric.dark_hub.list_edge_tunnels" => {
                Ok(serde_json::to_value(self.dark_edge_hub.list_active_tunnels())?)
            }

            "fabric.dark_hub.connect_outbound" => {
                self.inner
                    .lock()
                    .await
                    .billing
                    .cluster_plan()
                    .check_tier_gate_at(
                        "dark-hub-zero-inbound-tunnel",
                        ClusterPlanTier::Pro,
                        now_epoch_secs(),
                    )?;

                let relay_url = params
                    .get("relay_url")
                    .and_then(Value::as_str)
                    .context("missing 'relay_url'")?
                    .to_owned();
                let cluster_id = params
                    .get("cluster_id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("home-cluster")
                    .to_owned();
                let tunnel_secret = params
                    .get("tunnel_secret")
                    .and_then(Value::as_str)
                    .context("missing 'tunnel_secret'")?
                    .to_owned();
                let cluster_e2ee_key_b64 = match params
                    .get("cluster_e2ee_key_b64")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned)
                {
                    Some(explicit) => Some(explicit),
                    None => Some(
                        self.inner
                            .lock()
                            .await
                            .device_graph
                            .cluster_e2ee_key_b64()
                            .to_owned(),
                    ),
                };
                let relay_cert_sha256_pin = params
                    .get("relay_cert_sha256_pin")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned);

                if let Some(prev) = self.dark_outbound.lock().await.take() {
                    prev.shutdown();
                }

                let svc_for_tunnel = self.clone();
                let handle = connect_dark_hub_outbound(
                    DarkHubOutboundConfig {
                        relay_url,
                        cluster_id: cluster_id.clone(),
                        tunnel_secret,
                        hub_cert_fingerprint: self.hub_identity.sha256_fingerprint.clone(),
                        cluster_e2ee_key_b64,
                        relay_cert_sha256_pin,
                    },
                    move |rpc_req| -> std::pin::Pin<
                        Box<dyn std::future::Future<Output = JsonRpcResponse> + Send>,
                    > {
                        let svc = svc_for_tunnel.clone();
                        Box::pin(async move {
                            let method_name = rpc_req.method.clone();
                            let p = rpc_req.params.unwrap_or_else(|| json!({}));
                            match svc.dispatch_rpc(&method_name, p).await {
                                Ok(res) => {
                                    if !matches!(
                                        method_name.as_str(),
                                        "system.status"
                                            | "billing.preview_route"
                                            | "rag.query"
                                            | "market.catalog"
                                            | "market.installed"
                                            | "fabric.dark_hub.status"
                                            | "fabric.dark_hub.list_edge_tunnels"
                                    ) {
                                        let _ = svc.events_tx.send(json!({
                                            "type": "rpc_mutated",
                                            "method": method_name,
                                            "via": "dark_hub_tunnel",
                                            "ts": now_epoch_secs(),
                                        }));
                                    }
                                    JsonRpcResponse {
                                        jsonrpc: "2.0".to_owned(),
                                        id: rpc_req.id,
                                        result: Some(res),
                                        error: None,
                                    }
                                }
                                Err(err) => JsonRpcResponse {
                                    jsonrpc: "2.0".to_owned(),
                                    id: rpc_req.id,
                                    result: None,
                                    error: Some(JsonRpcError {
                                        code: -32000,
                                        message: err.to_string(),
                                        data: None,
                                    }),
                                },
                            }
                        })
                    },
                )
                .await?;

                let status = handle.status();
                *self.dark_outbound.lock().await = Some(handle);
                self.store.append_audit(
                    "dark-hub-outbound",
                    "owner",
                    &format!("Connected zero-inbound Dark Hub outbound tunnel for '{cluster_id}'"),
                    &serde_json::to_value(&status)?,
                )?;
                Ok(serde_json::to_value(status)?)
            }

            "fabric.dark_hub.disconnect_outbound" => {
                if let Some(prev) = self.dark_outbound.lock().await.take() {
                    prev.shutdown();
                }
                Ok(serde_json::to_value(DarkHubOutboundStatus::default())?)
            }

            "fabric.dark_hub.status" => {
                let status = self
                    .dark_outbound
                    .lock()
                    .await
                    .as_ref()
                    .map(|h| h.status())
                    .unwrap_or_default();
                Ok(serde_json::to_value(status)?)
            }

            "fabric.bootstrap.info" => Ok(json!({
                "accountless": true,
                "local_bootstrap_path": self.local_bootstrap_file.to_string_lossy(),
                "hub_cert_fingerprint": self.hub_identity.sha256_fingerprint,
            })),

            "fabric.pair.create_short_code" => {
                let cluster_id = params
                    .get("cluster_id")
                    .and_then(Value::as_str)
                    .unwrap_or("home-cluster");
                let ttl_secs = params
                    .get("ttl_secs")
                    .and_then(Value::as_u64)
                    .unwrap_or(300);
                let explicit_eps: Vec<String> = params
                    .get("endpoints")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        arr.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                let endpoints = if !explicit_eps.is_empty() {
                    explicit_eps
                } else {
                    self.discover_advertised_endpoints().await
                };

                let mut invite = self
                    .inner
                    .lock()
                    .await
                    .device_graph
                    .create_short_code_invite(
                        cluster_id,
                        self.hub_identity.sha256_fingerprint.clone(),
                        endpoints,
                        now_epoch_secs(),
                        ttl_secs,
                    )?;

                self.dark_edge_hub.register_ephemeral_rendezvous(
                    &invite.rendezvous_tag,
                    &invite.cluster_id,
                    invite.expires_at_epoch_secs,
                );
                if let Some(outbound) = self.dark_outbound.lock().await.as_ref()
                    && outbound.register_rendezvous(
                        &invite.rendezvous_tag,
                        invite.expires_at_epoch_secs,
                    )
                {
                    invite.relay_rendezvous_registered = true;
                }
                Ok(serde_json::to_value(invite)?)
            }

            "fabric.pair.list_short_codes" => {
                let list = self
                    .inner
                    .lock()
                    .await
                    .device_graph
                    .active_short_code_invites(now_epoch_secs());
                Ok(serde_json::to_value(list)?)
            }

            "fabric.pair.complete_short_code" => {
                let req: ShortCodePairRequest = serde_json::from_value(params)
                    .context("invalid ShortCodePairRequest payload")?;
                let (dev, sealed) = self
                    .inner
                    .lock()
                    .await
                    .device_graph
                    .complete_short_code_pairing(req, DeviceRoutes::default(), now_epoch_secs())?;
                self.store
                    .save_bucket_entity("paired_devices", &dev.device_id, &dev)?;
                self.store.append_audit(
                    "zero-scan-pair",
                    &dev.device_id,
                    &format!(
                        "Paired device '{}' via 6-digit X25519+SAS channel-bound handshake",
                        dev.display_name
                    ),
                    &json!({
                        "device_id": dev.device_id,
                        "cluster_id": dev.cluster_id,
                        "role": dev.role,
                    }),
                )?;
                Ok(serde_json::to_value(sealed)?)
            }

            "fabric.pair.list_knocks" => {
                let knocks = self
                    .inner
                    .lock()
                    .await
                    .device_graph
                    .list_pending_knocks(now_epoch_secs());
                Ok(serde_json::to_value(knocks)?)
            }

            "fabric.pair.decide_knock" => {
                let knock_id = params
                    .get("knock_id")
                    .and_then(Value::as_str)
                    .context("missing 'knock_id'")?;
                let approve = params
                    .get("approve")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let approver = params
                    .get("approver_device_id")
                    .and_then(Value::as_str)
                    .unwrap_or("dev-hub-local");

                let maybe_dev = self.inner.lock().await.device_graph.decide_knock_request(
                    knock_id,
                    approver,
                    approve,
                    DeviceRoutes::default(),
                    now_epoch_secs(),
                )?;
                if let Some(ref dev) = maybe_dev {
                    self.store
                        .save_bucket_entity("paired_devices", &dev.device_id, dev)?;
                    self.store.append_audit(
                        "peer-knock-approval",
                        approver,
                        &format!(
                            "Peer device '{}' approved zero-code knock for '{}'",
                            approver, dev.display_name
                        ),
                        &json!({
                            "knock_id": knock_id,
                            "device_id": dev.device_id,
                        }),
                    )?;
                }
                Ok(json!({
                    "knock_id": knock_id,
                    "approved": approve,
                    "device": maybe_dev,
                }))
            }

            "cluster.plan.activate_license_file" => {
                let raw_file = params
                    .get("license_file")
                    .or_else(|| params.get("content"))
                    .or_else(|| params.get("token"))
                    .and_then(Value::as_str)
                    .context("missing 'license_file' content (.agentex-license JSON)")?;
                let now = params
                    .get("now_epoch_secs")
                    .and_then(Value::as_u64)
                    .unwrap_or_else(now_epoch_secs);
                let (claims, plan_cfg, summary) = {
                    let mut guard = self.inner.lock().await;
                    let c = guard.billing.activate_license_file_for_hub(
                        raw_file,
                        &self.hub_identity.sha256_fingerprint,
                        now,
                    )?;
                    let cfg = guard.billing.cluster_plan().clone();
                    let sum = cfg.summary();
                    (c, cfg, sum)
                };
                self.store
                    .save_bucket_entity("cluster_plan", "primary", &plan_cfg)?;
                self.store.append_audit(
                    "hub-license-file",
                    "owner",
                    &format!(
                        "Activated offline .agentex-license '{}' ({:?})",
                        claims.anonymous_voucher_id, claims.tier
                    ),
                    &json!({
                        "license_id": claims.anonymous_voucher_id,
                        "tier": claims.tier,
                        "hub_fingerprint": self.hub_identity.sha256_fingerprint,
                        "expires_at_epoch_secs": claims.expires_at_epoch_secs,
                    }),
                )?;
                Ok(json!({
                    "activated": true,
                    "claims": claims,
                    "summary": summary,
                }))
            }

            "cluster.plan.trust_issuer" => {
                let pk = params
                    .get("issuer_pubkey_b64")
                    .and_then(Value::as_str)
                    .context("missing 'issuer_pubkey_b64'")?;
                let plan_cfg = {
                    let mut guard = self.inner.lock().await;
                    guard.billing.set_trusted_entitlement_issuer(pk);
                    guard.billing.cluster_plan().clone()
                };
                self.store
                    .save_bucket_entity("cluster_plan", "primary", &plan_cfg)?;
                Ok(json!({ "trusted": true }))
            }

            "cluster.plan.activate_anonymous_token" => {
                let token = params
                    .get("token")
                    .and_then(Value::as_str)
                    .context("missing 'token' (expected ment_...)")?;
                let now = params
                    .get("now_epoch_secs")
                    .and_then(Value::as_u64)
                    .unwrap_or_else(now_epoch_secs);
                let (claims, plan_cfg, summary) = {
                    let mut guard = self.inner.lock().await;
                    let c = guard
                        .billing
                        .activate_anonymous_entitlement_token(token, now)?;
                    let cfg = guard.billing.cluster_plan().clone();
                    let sum = cfg.summary();
                    (c, cfg, sum)
                };
                self.store
                    .save_bucket_entity("cluster_plan", "primary", &plan_cfg)?;
                self.store.append_audit(
                    "anonymous-entitlement",
                    "accountless-voucher",
                    &format!(
                        "Activated Ed25519 anonymous entitlement voucher '{}' ({:?})",
                        claims.anonymous_voucher_id, claims.tier
                    ),
                    &json!({
                        "anonymous_voucher_id": claims.anonymous_voucher_id,
                        "tier": claims.tier,
                        "expires_at_epoch_secs": claims.expires_at_epoch_secs,
                    }),
                )?;
                Ok(json!({
                    "claims": claims,
                    "summary": summary,
                }))
            }

            "workspace.blobs.list" => {
                let run_id = params.get("run_id").and_then(Value::as_str);
                Ok(serde_json::to_value(
                    self.store.list_workspace_blobs(run_id)?,
                )?)
            }

            "sdk.export_abi" => Ok(json!({
                "wit": export_wit_world_spec(),
                "openrpc": export_openrpc_schema(),
                "typescript_dts": export_typescript_sdk_dts(),
                "python_sdk": export_python_sdk_stub(),
                "go_sdk": export_go_sdk_stub(),
            })),

            other => bail!("unknown RPC method '{other}'"),
            }
        })
    }
}

async fn serve_console() -> Html<&'static str> {
    Html(CONSOLE_HTML)
}

async fn handle_state(axum::extract::State(svc): axum::extract::State<DaemonService>) -> Response {
    match svc.snapshot_json().await {
        Ok(val) => Json(val).into_response(),
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn handle_finops_report(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
) -> Response {
    let rep = svc.inner.lock().await.billing.analytics_report();
    Json(rep).into_response()
}

async fn handle_sdk_abi_export() -> Response {
    Json(json!({
        "wit": export_wit_world_spec(),
        "openrpc": export_openrpc_schema(),
        "typescript_dts": export_typescript_sdk_dts(),
        "python_sdk": export_python_sdk_stub(),
        "go_sdk": export_go_sdk_stub(),
    }))
    .into_response()
}

async fn handle_private_market_registry(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
) -> Response {
    match svc
        .plugin_market
        .export_private_registry_feed("mocon-private-registry", now_epoch_secs())
    {
        Ok(feed) => (StatusCode::OK, Json(feed)).into_response(),
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

fn derive_auto_prefix_session_id(body: &Value) -> Option<String> {
    let first_msg = body.get("messages")?.as_array()?.first()?;
    let role = first_msg.get("role").and_then(Value::as_str).unwrap_or("user");
    let content = first_msg.get("content")?.as_str()?.trim();
    if content.len() < 32 {
        return None;
    }
    let prefix = &content[..content.floor_char_boundary(content.len().min(512))];
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in role.as_bytes().iter().chain(b"|").chain(prefix.as_bytes()) {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    Some(format!("autopfx_{hash:016x}"))
}

async fn handle_sse_events(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
) -> Sse<impl futures_util::Stream<Item = std::result::Result<Event, Infallible>>> {
    let rx = svc.events_tx.subscribe();
    let initial = svc
        .snapshot_json()
        .await
        .unwrap_or_else(|e| json!({ "error": e.to_string() }));
    let first_stream = stream::once(async move {
        Ok::<Event, Infallible>(Event::default().event("snapshot").data(initial.to_string()))
    });
    let live_stream = stream::unfold(rx, |mut rx| async move {
        loop {
            match rx.recv().await {
                Ok(val) => {
                    let ev = Event::default().event("update").data(val.to_string());
                    return Some((Ok::<Event, Infallible>(ev), rx));
                }
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => return None,
            }
        }
    });
    Sse::new(first_stream.chain(live_stream))
        .keep_alive(KeepAlive::new().interval(Duration::from_secs(15)).text("keepalive"))
}

fn classify_rpc_rbac_action_kind(method: &str) -> &'static str {
    if matches!(
        method,
        "system.status"
            | "billing.preview_route"
            | "billing.presets.list"
            | "rag.query"
            | "memory.recall"
            | "market.catalog"
            | "market.installed"
            | "audit.verify_chain"
            | "audit.export_verifiable"
            | "audit.verify_export_bundle"
            | "plugin.ui.list"
            | "plugin.kv.get"
            | "cluster.plan.get"
            | "sdk.export_abi"
    ) {
        "read"
    } else if matches!(
        method,
        "security.decide_approval" | "fabric.pair.decide_knock" | "harness.run.resume_hitl"
    ) {
        "approve_hitl"
    } else if method.starts_with("pool.")
        || method.starts_with("profile.")
        || method.starts_with("billing.")
        || method.starts_with("plugin")
        || method.starts_with("market.")
        || method.starts_with("security.")
        || method.starts_with("wiring.")
        || method.starts_with("team.")
        || method.starts_with("fabric.")
        || method.starts_with("cluster.")
        || method.starts_with("backup.")
        || method.starts_with("system.backup.")
        || method.starts_with("hal.ota.")
    {
        "manage_pool_and_plugins"
    } else {
        "submit_task"
    }
}

async fn handle_rpc(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    headers: HeaderMap,
    Json(req): Json<JsonRpcRequest>,
) -> Json<JsonRpcResponse> {
    let method_name = req.method.clone();
    let params = req.params.unwrap_or_else(|| json!({}));
    let actor_opt = headers
        .get("x-mocon-actor")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
        .or_else(|| {
            params
                .get("_actor")
                .or_else(|| params.get("actor"))
                .and_then(Value::as_str)
                .map(str::to_owned)
        });
    let cluster_opt = params.get("cluster_id").and_then(Value::as_str);

    match svc.kernel.dispatch_hook(
        HookPoint::SecurityPreAuthorize,
        json!({
            "surface": "rpc",
            "method": method_name,
            "action_kind": classify_rpc_rbac_action_kind(&method_name),
            "actor_member_id": actor_opt,
            "cluster_id": cluster_opt,
        }),
    ) {
        Ok(HookDecision::Deny { reason }) => {
            return Json(JsonRpcResponse {
                jsonrpc: "2.0".to_owned(),
                id: req.id,
                result: None,
                error: Some(JsonRpcError {
                    code: -32003,
                    message: reason,
                    data: None,
                }),
            });
        }
        Err(err) => {
            return Json(JsonRpcResponse {
                jsonrpc: "2.0".to_owned(),
                id: req.id,
                result: None,
                error: Some(JsonRpcError {
                    code: -32000,
                    message: err.to_string(),
                    data: None,
                }),
            });
        }
        _ => {}
    }

    match svc.dispatch_rpc(&req.method, params).await {
        Ok(result) => {
            if !matches!(
                method_name.as_str(),
                "system.status"
                    | "billing.preview_route"
                    | "rag.query"
                    | "market.catalog"
                    | "market.installed"
                    | "fabric.dark_hub.status"
                    | "fabric.dark_hub.list_edge_tunnels"
            ) {
                let _ = svc.events_tx.send(json!({
                    "type": "rpc_mutated",
                    "method": method_name,
                    "ts": now_epoch_secs(),
                }));
            }
            Json(JsonRpcResponse {
                jsonrpc: "2.0".to_owned(),
                id: req.id,
                result: Some(result),
                error: None,
            })
        }
        Err(err) => Json(JsonRpcResponse {
            jsonrpc: "2.0".to_owned(),
            id: req.id,
            result: None,
            error: Some(JsonRpcError {
                code: -32000,
                message: err.to_string(),
                data: None,
            }),
        }),
    }
}

async fn handle_openai_models(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
) -> Json<Value> {
    let guard = svc.inner.lock().await;
    let data: Vec<Value> = guard
        .billing
        .members()
        .into_iter()
        .map(|m| {
            json!({
                "id": m.model,
                "object": "model",
                "owned_by": m.member_id,
                "mocon_tier": m.tier,
                "mocon_location": m.location,
            })
        })
        .collect();
    Json(json!({ "object": "list", "data": data }))
}

fn extract_virtual_key(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .or_else(|| headers.get("x-api-key").and_then(|v| v.to_str().ok()))
        .or_else(|| headers.get("x-goog-api-key").and_then(|v| v.to_str().ok()))
        .map(str::trim)
        .filter(|s| s.starts_with("mk_"))
}

fn extract_parent_run_id(headers: &HeaderMap) -> Option<&str> {
    headers
        .get("x-parent-run-id")
        .or_else(|| headers.get("x-mocon-parent-run-id"))
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

impl DaemonService {
    async fn execute_harness_tool(
        &self,
        tool_name: &str,
        args_json: &Value,
        scoped_updates: &mut BTreeMap<String, Value>,
        dynamic_citations_cnt: &mut usize,
    ) -> Result<String> {
        let text_arg = args_json
            .get("text")
            .and_then(Value::as_str)
            .or_else(|| args_json.get("query").and_then(Value::as_str))
            .unwrap_or_default();

        match tool_name {
            "query_nas_homelab_vault" => {
                let hits = self.nas_rag.search(&RagQuery {
                    collection_id: "homelab-vault".to_owned(),
                    query: text_arg.to_owned(),
                    top_k: 4,
                    privacy_strict: true,
                })?;
                *dynamic_citations_cnt += hits.len();
                let formatted: Vec<String> = hits
                    .iter()
                    .map(|c| {
                        format!(
                            "[{} L{}-L{} sha256:{}]\n{}",
                            c.document_path,
                            c.line_start,
                            c.line_end,
                            &c.content_sha256[..12],
                            c.verbatim_excerpt
                        )
                    })
                    .collect();
                Ok(if formatted.is_empty() {
                    "No matching private NAS documents found.".to_owned()
                } else {
                    formatted.join("\n---\n")
                })
            }
            "compare_quotes_bom" => {
                let (qa, qb) = text_arg
                    .split_once("===QUOTE_B===")
                    .unwrap_or((text_arg, ""));
                let report = compare_two_quotes(qa, qb);
                *dynamic_citations_cnt += report.citations_verified;
                scoped_updates.insert(
                    "expected_bom_parts".to_owned(),
                    serde_json::to_value(&report.union_part_numbers)?,
                );
                Ok(report.markdown_table)
            }
            "verify_code_patch" => {
                let (base, diff) = text_arg
                    .split_once("===PATCH===")
                    .unwrap_or(("", text_arg));
                match verify_and_apply_isolated_patch(base, diff) {
                    Ok(patched) => Ok(format!("Patch applies cleanly:\n{patched}")),
                    Err(e) => Ok(format!("Patch failed verification: {e}")),
                }
            }
            "drj_research_digest" => {
                let (query, sources) = text_arg
                    .split_once("===QUERY===")
                    .unwrap_or(("", text_arg));
                let digest = digest_drj_sources(query.trim(), sources);
                *dynamic_citations_cnt += digest.sources.len();
                let _ = scoped_updates.insert(
                    "expected_drj_anchors".to_owned(),
                    serde_json::to_value(&digest.expected_sha256_anchors)?,
                );
                Ok(digest.markdown_digest)
            }
            "inspect_system_hal" => Ok(serde_json::to_string(&self.system_hal.snapshot())?),
            "remember_fact" => {
                let entry = self.hybrid_memory.remember(
                    text_arg,
                    Some("agent"),
                    Vec::new(),
                    "harness-tool",
                    now_epoch_secs(),
                )?;
                self.store
                    .save_bucket_entity("hybrid_memories", &entry.memory_id, &entry)?;
                Ok(format!("Remembered [{}]: {}", entry.memory_id, entry.fact))
            }
            "recall_memory" => {
                let hits = self
                    .hybrid_memory
                    .recall(text_arg, 4, now_epoch_secs())?;
                *dynamic_citations_cnt += hits.len();
                let formatted: Vec<String> = hits
                    .iter()
                    .map(|h| format!("[{}] {}", h.entry.memory_id, h.entry.fact))
                    .collect();
                Ok(if formatted.is_empty() {
                    "No matching long-term memories found.".to_owned()
                } else {
                    formatted.join("\n")
                })
            }
            other => {
                // 1. Check live external MCP stdio server hosts (auto NL -> MCP argument bridge)
                let mcp_owner = {
                    let guard = self.mcp_hosts.lock().await;
                    guard.values().find(|h| h.owns_tool(other)).cloned()
                };
                if let Some(mcp_host) = mcp_owner {
                    return mcp_host.call_tool(other, args_json).await;
                }

                // 2. Check live Tier-2 out-of-process JSON-RPC 2.0 daemon plugins
                let owning_plugin_id = self
                    .kernel
                    .tools()
                    .into_iter()
                    .find(|t| t.name == other)
                    .map(|t| t.plugin_id);
                if let Some(pid) = owning_plugin_id {
                    let rpc_host = self.rpc_daemons.lock().await.get(&pid).cloned();
                    if let Some(host) = rpc_host {
                        let val = host
                            .call(
                                "mocon.tool.invoke",
                                Some(json!({ "tool": other, "arguments": args_json })),
                            )
                            .await?;
                        return Ok(match val {
                            Value::String(s) => s,
                            other_v => other_v.to_string(),
                        });
                    }
                    if let Some(wasm_tool) = self.wasm_tools.lock().await.get(&pid).cloned() {
                        let receipt = wasm_tool.invoke(text_arg)?;
                        return Ok(receipt.output);
                    }
                }

                // 3. Check installed WASM Marketplace components
                if let Ok(installed) = self.plugin_market.list_installed() {
                    for pkg in installed {
                        if pkg.manifest.tier == PluginTier::WasmComponent {
                            let expected_tool = pkg
                                .manifest
                                .single_string_tool
                                .clone()
                                .unwrap_or_else(|| pkg.manifest.id.replace('-', "_"));
                            if expected_tool == other {
                                let wasm_file = pkg
                                    .manifest
                                    .entrypoint
                                    .as_deref()
                                    .unwrap_or("tool.wasm");
                                let wasm_path = self
                                    .plugin_market
                                    .plugins_root()
                                    .join(&pkg.manifest.id)
                                    .join(wasm_file);
                                let wasm_bytes = std::fs::read(&wasm_path)?;
                                let kv: Arc<dyn WasmKvBackend> = Arc::new(StoreWasmKvBackend {
                                    store: self.store.clone(),
                                    plugin_id: pkg.manifest.id.clone(),
                                });
                                let receipt = execute_wasm_entrypoint_with_kv(
                                    &wasm_bytes,
                                    "run",
                                    text_arg,
                                    WasmSandboxLimits::default(),
                                    Some(kv),
                                )?;
                                return Ok(receipt.output);
                            }
                        }
                    }
                }
                Ok(json!({ "tool": other, "echo": text_arg }).to_string())
            }
        }
    }

    async fn send_single_upstream_attempt(
        &self,
        base_str: &str,
        target_is_cloud: bool,
        auth_token: Option<&str>,
        outbound_body: &Value,
    ) -> std::result::Result<(StatusCode, Value), (u16, String, Option<u64>)> {
        if let Some(rest) = base_str.strip_prefix("mocon-mobile-pull://") {
            let device_id = rest.trim_matches('/').to_owned();
            let model = outbound_body
                .get("model")
                .and_then(Value::as_str)
                .unwrap_or("mobile-on-device")
                .to_owned();
            let (tx, rx) = tokio::sync::oneshot::channel();
            let job_id = {
                let mut broker = self.mobile_compute_broker.lock().await;
                broker.next_job_seq += 1;
                let jid = format!("mjob-{:06}", broker.next_job_seq);
                let job = MobileEdgeComputeJob {
                    job_id: jid.clone(),
                    device_id: device_id.clone(),
                    model,
                    openai_request: outbound_body.clone(),
                    created_epoch_secs: now_epoch_secs(),
                };
                broker
                    .queues
                    .entry(device_id.clone())
                    .or_default()
                    .push_back(job);
                broker.waiters.insert(jid.clone(), tx);
                jid
            };
            let _ = self.events_tx.send(json!({
                "type": "mobile_compute_job_queued",
                "device_id": device_id,
                "job_id": job_id,
                "ts": now_epoch_secs(),
            }));

            return match tokio::time::timeout(Duration::from_secs(20), rx).await {
                Ok(Ok(Ok(resp_val))) => Ok((StatusCode::OK, resp_val)),
                Ok(Ok(Err(err_msg))) => Err((502u16, err_msg, None)),
                _ => {
                    let mut broker = self.mobile_compute_broker.lock().await;
                    broker.waiters.remove(&job_id);
                    if let Some(q) = broker.queues.get_mut(&device_id) {
                        q.retain(|j| j.job_id != job_id);
                    }
                    Err((
                        504u16,
                        format!("mobile on-device worker '{device_id}' timed out"),
                        None,
                    ))
                }
            };
        }

        let use_direct_transport = mocon_compute_pool::normalize_and_classify_endpoint(base_str)
            .map(|(_, hop_loc)| hop_loc.is_user_owned_infrastructure())
            .unwrap_or(!target_is_cloud);
        let client = if use_direct_transport {
            &self.direct_http
        } else {
            &self.cloud_http
        };

        // Native Anthropic `/v1/messages` auto-translation when targeting `api.anthropic.com`
        let is_native_anthropic = base_str.contains("api.anthropic.com");
        let (target_url, wire_body) = if is_native_anthropic {
            let url = reqwest::Url::parse(base_str)
                .and_then(|u| u.join("messages"))
                .map_err(|_| (502u16, "invalid Anthropic endpoint URL".to_owned(), None))?;
            let anth_req = openai_chat_req_to_anthropic_messages(outbound_body);
            (url, anth_req)
        } else {
            let url = reqwest::Url::parse(base_str)
                .and_then(|u| u.join("chat/completions"))
                .map_err(|_| (502u16, "invalid upstream endpoint URL".to_owned(), None))?;
            (url, outbound_body.clone())
        };

        let mut req_builder = client
            .post(target_url)
            .timeout(Duration::from_secs(90))
            .json(&wire_body);
        if let Some(tok) = auth_token.filter(|s| !s.trim().is_empty()) {
            if is_native_anthropic {
                req_builder = req_builder
                    .header("x-api-key", tok)
                    .header("anthropic-version", "2023-06-01");
            } else {
                req_builder = req_builder.bearer_auth(tok);
            }
        }

        let upstream_resp = req_builder
            .send()
            .await
            .map_err(|e| (502u16, format!("upstream request failed: {e}"), None))?;

        let raw_code = upstream_resp.status().as_u16();
        let retry_after = upstream_resp
            .headers()
            .get(header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.trim().parse::<u64>().ok());

        if !upstream_resp.status().is_success() {
            let err_body = upstream_resp.text().await.unwrap_or_default();
            if !is_native_anthropic && matches!(raw_code, 400 | 404 | 405) {
                // Auto-remediate protocol-suffix mismatch (`/v1/responses` or `/v1/messages`)
                if let Ok(resp_url) = reqwest::Url::parse(base_str).and_then(|u| u.join("responses"))
                {
                    let responses_req = openai_chat_req_to_responses(outbound_body);
                    let mut rb = client
                        .post(resp_url)
                        .timeout(Duration::from_secs(90))
                        .json(&responses_req);
                    if let Some(tok) = auth_token.filter(|s| !s.trim().is_empty()) {
                        rb = rb.bearer_auth(tok);
                    }
                    if let Ok(alt_resp) = rb.send().await
                        && alt_resp.status().is_success()
                    {
                        let status =
                            StatusCode::from_u16(alt_resp.status().as_u16()).unwrap_or(StatusCode::OK);
                        if let Ok(alt_json) = alt_resp.json::<Value>().await {
                            return Ok((status, openai_responses_resp_to_openai_chat(&alt_json)));
                        }
                    }
                }
                if let Ok(msg_url) = reqwest::Url::parse(base_str).and_then(|u| u.join("messages")) {
                    let anth_req = openai_chat_req_to_anthropic_messages(outbound_body);
                    let mut rb = client
                        .post(msg_url)
                        .timeout(Duration::from_secs(90))
                        .header("anthropic-version", "2023-06-01")
                        .json(&anth_req);
                    if let Some(tok) = auth_token.filter(|s| !s.trim().is_empty()) {
                        rb = rb.bearer_auth(tok).header("x-api-key", tok);
                    }
                    if let Ok(alt_resp) = rb.send().await
                        && alt_resp.status().is_success()
                    {
                        let status =
                            StatusCode::from_u16(alt_resp.status().as_u16()).unwrap_or(StatusCode::OK);
                        if let Ok(alt_json) = alt_resp.json::<Value>().await {
                            return Ok((status, anthropic_messages_resp_to_openai_chat(&alt_json)));
                        }
                    }
                }
            }
            return Err((raw_code, err_body, retry_after));
        }

        let status = StatusCode::from_u16(raw_code).unwrap_or(StatusCode::OK);
        let mut raw_json: Value = upstream_resp
            .json()
            .await
            .map_err(|e| (502u16, format!("invalid upstream JSON: {e}"), None))?;
        if is_native_anthropic && raw_json.get("choices").is_none() {
            raw_json = anthropic_messages_resp_to_openai_chat(&raw_json);
        }
        Ok((status, raw_json))
    }

    async fn execute_routed_chat(
        &self,
        bearer_key: Option<&str>,
        session_id: Option<&str>,
        parent_run_id: Option<&str>,
        mut body: Value,
    ) -> std::result::Result<(StatusCode, Value, RouteSelection), (StatusCode, String)> {
        let needs_tools = body
            .get("tools")
            .and_then(Value::as_array)
            .is_some_and(|a| !a.is_empty());

        let privacy_tag = body
            .get("_mocon_privacy_strict")
            .and_then(Value::as_bool)
            .unwrap_or(false);

        if let Some(obj) = body.as_object_mut() {
            obj.remove("_mocon_privacy_strict");
        }
        body["stream"] = Value::Bool(false);

        let mut effective_profile = {
            let guard = self.inner.lock().await;
            if privacy_tag {
                RoutingProfile::PrivacyStrict
            } else {
                guard.profile
            }
        };

        match self.kernel.dispatch_hook(
            HookPoint::SecurityPreAuthorize,
            json!({
                "surface": "gateway.chat",
                "virtual_key_id": bearer_key,
                "session_id": session_id,
                "parent_run_id": parent_run_id,
            }),
        ) {
            Ok(HookDecision::Deny { reason }) => return Err((StatusCode::FORBIDDEN, reason)),
            Err(err) => return Err((StatusCode::INTERNAL_SERVER_ERROR, err.to_string())),
            _ => {}
        }

        match self.kernel.dispatch_hook(
            HookPoint::GatewayPreRoute,
            json!({
                "profile": effective_profile,
                "needs_tools": needs_tools,
                "virtual_key_id": bearer_key,
            }),
        ) {
            Ok(HookDecision::Deny { reason }) => return Err((StatusCode::FORBIDDEN, reason)),
            Ok(HookDecision::Modify { payload }) => {
                if !privacy_tag
                    && let Some(p_val) = payload.get("profile")
                    && let Ok(overridden) = serde_json::from_value::<RoutingProfile>(p_val.clone())
                {
                    effective_profile = overridden;
                }
            }
            Err(err) => return Err((StatusCode::INTERNAL_SERVER_ERROR, err.to_string())),
            _ => {}
        }

        let auto_session = session_id
            .is_none()
            .then(|| derive_auto_prefix_session_id(&body))
            .flatten();
        let effective_session_id = session_id.or(auto_session.as_deref());

        let mut excluded = BTreeSet::new();
        let mut required_min_ctx: Option<u32> = None;
        let mut failover_attempts = 0u32;
        let mut combined_trace: Vec<CandidateTrace> = Vec::new();
        let mut last_err: Option<(StatusCode, String)> = None;

        for _attempt in 0..4u32 {
            let (selection, target_location, upstream_base, primary_auth_tok, backup_info) = {
                let mut guard = self.inner.lock().await;
                let sel = match guard.billing.select_route_excluding(
                    &RouteRequest {
                        virtual_key_id: bearer_key,
                        session_id: effective_session_id,
                        profile: effective_profile,
                        required_capabilities: ModelCapabilities {
                            chat: true,
                            tool_calling: needs_tools,
                            context_window: required_min_ctx,
                            ..ModelCapabilities::default()
                        },
                        now_epoch_secs: now_epoch_secs(),
                    },
                    &excluded,
                ) {
                    Ok(s) => s,
                    Err(e) => {
                        return Err(last_err
                            .unwrap_or((StatusCode::SERVICE_UNAVAILABLE, e.to_string())));
                    }
                };

                let location = guard
                    .billing
                    .get_member(&sel.selected_member_id)
                    .map(|m| m.location)
                    .unwrap_or(ComputeLocation::LanHomelab);
                let endpoint = guard
                    .member_endpoints
                    .get(&sel.selected_member_id)
                    .cloned();
                let auth_tok = guard
                    .member_auth_tokens
                    .get(&sel.selected_member_id)
                    .cloned();

                let backup = if effective_profile == RoutingProfile::LatencyRace {
                    sel.fallback_member_ids.iter().find_map(|fb_id| {
                        let m = guard.billing.get_member(fb_id)?;
                        let ep = guard.member_endpoints.get(fb_id)?.clone();
                        let b_tok = guard.member_auth_tokens.get(fb_id).cloned();
                        Some((m.member_id.clone(), m.model.clone(), m.tier, m.location, ep, b_tok))
                    })
                } else {
                    None
                };

                (sel, location, endpoint, auth_tok, backup)
            };

            combined_trace.extend(selection.replay_trace.clone());
            let target_is_cloud = !target_location.is_user_owned_infrastructure();

            match self.kernel.dispatch_hook(
                HookPoint::SecurityPreEgress,
                json!({
                    "privacy_strict": privacy_tag,
                    "target_is_cloud": target_is_cloud,
                }),
            ) {
                Ok(HookDecision::Deny { reason }) => return Err((StatusCode::FORBIDDEN, reason)),
                Err(err) => return Err((StatusCode::INTERNAL_SERVER_ERROR, err.to_string())),
                _ => {}
            }

            let Some(base_str) = upstream_base else {
                excluded.insert(selection.selected_member_id.clone());
                failover_attempts += 1;
                last_err = Some((
                    StatusCode::BAD_GATEWAY,
                    format!(
                        "member '{}' has no upstream endpoint URL configured",
                        selection.selected_member_id
                    ),
                ));
                continue;
            };

            let mut primary_body = body.clone();
            primary_body["model"] = Value::String(selection.model.clone());
            let (outbound_body, redaction_session) = if target_is_cloud {
                self.dlp.scrub_cloud_payload(&primary_body)
            } else {
                (primary_body, mocon_security::RedactionSession::default())
            };

            // Optional Latency-Race hedged execution (spawns backup after 120ms if primary hasn't answered)
            let attempt_outcome = if let Some((b_id, b_model, b_tier, b_loc, b_ep, b_tok)) = backup_info {
                let b_is_cloud = !b_loc.is_user_owned_infrastructure();
                let b_egress_ok = !matches!(
                    self.kernel.dispatch_hook(
                        HookPoint::SecurityPreEgress,
                        json!({
                            "privacy_strict": privacy_tag,
                            "target_is_cloud": b_is_cloud,
                        }),
                    ),
                    Ok(HookDecision::Deny { .. }) | Err(_)
                );
                if b_egress_ok {
                    let mut b_body = body.clone();
                    b_body["model"] = Value::String(b_model.clone());
                    let (b_outbound, b_redaction) = if b_is_cloud {
                        self.dlp.scrub_cloud_payload(&b_body)
                    } else {
                        (b_body, mocon_security::RedactionSession::default())
                    };
                    let b_sel = RouteSelection {
                        selected_member_id: b_id.clone(),
                        model: b_model,
                        tier: b_tier,
                        sticky_hit: false,
                        fallback_member_ids: Vec::new(),
                        replay_trace: Vec::new(),
                    };

                    let primary_fut = self.send_single_upstream_attempt(
                        &base_str,
                        target_is_cloud,
                        primary_auth_tok.as_deref(),
                        &outbound_body,
                    );
                    let backup_fut = async {
                        tokio::time::sleep(Duration::from_millis(120)).await;
                        self.send_single_upstream_attempt(
                            &b_ep,
                            b_is_cloud,
                            b_tok.as_deref(),
                            &b_outbound,
                        )
                        .await
                    };
                    tokio::pin!(primary_fut);
                    tokio::pin!(backup_fut);

                    tokio::select! {
                        biased;
                        p_res = &mut primary_fut => match p_res {
                            Ok((st, raw)) => Ok((st, redaction_session.restore_json(&raw), selection.clone())),
                            Err(_) => match backup_fut.await {
                                Ok((st, raw)) => {
                                    combined_trace.push(CandidateTrace {
                                        member_id: b_id,
                                        outcome: "won Latency-Race hedge after primary error".into(),
                                    });
                                    Ok((st, b_redaction.restore_json(&raw), b_sel))
                                }
                                Err(e) => Err(e),
                            }
                        },
                        b_res = &mut backup_fut => match b_res {
                            Ok((st, raw)) => {
                                combined_trace.push(CandidateTrace {
                                    member_id: b_id,
                                    outcome: "won Latency-Race TTFT hedge (>120ms)".into(),
                                });
                                Ok((st, b_redaction.restore_json(&raw), b_sel))
                            }
                            Err(_) => primary_fut
                                .await
                                .map(|(st, raw)| (st, redaction_session.restore_json(&raw), selection.clone())),
                        }
                    }
                } else {
                    self.send_single_upstream_attempt(
                        &base_str,
                        target_is_cloud,
                        primary_auth_tok.as_deref(),
                        &outbound_body,
                    )
                    .await
                    .map(|(st, raw)| (st, redaction_session.restore_json(&raw), selection.clone()))
                }
            } else {
                self.send_single_upstream_attempt(
                    &base_str,
                    target_is_cloud,
                    primary_auth_tok.as_deref(),
                    &outbound_body,
                )
                .await
                .map(|(st, raw)| (st, redaction_session.restore_json(&raw), selection.clone()))
            };

            match attempt_outcome {
                Ok((status, restored_json, mut winning_sel)) => {
                    let prompt_tokens = restored_json["usage"]["prompt_tokens"]
                        .as_u64()
                        .unwrap_or(128);
                    let completion_tokens = restored_json["usage"]["completion_tokens"]
                        .as_u64()
                        .unwrap_or(64);
                    let cached_tokens =
                        restored_json["usage"]["prompt_tokens_details"]["cached_tokens"]
                            .as_u64()
                            .unwrap_or(0);
                    let ordinary_tokens = prompt_tokens
                        .saturating_add(completion_tokens)
                        .saturating_sub(cached_tokens);

                    winning_sel.replay_trace = combined_trace.clone();
                    let saved_micros = {
                        let mut guard = self.inner.lock().await;
                        let saved = guard
                            .billing
                            .record_usage_attributed(
                                &winning_sel.selected_member_id,
                                bearer_key,
                                parent_run_id,
                                effective_session_id,
                                ordinary_tokens,
                                cached_tokens,
                                1,
                                failover_attempts,
                                combined_trace,
                                now_epoch_secs(),
                            )
                            .unwrap_or(0);
                        if let Some(m) = guard.billing.get_member(&winning_sel.selected_member_id) {
                            let _ = self.store.save_pool_member(m);
                        }
                        let _ = self.store.save_savings_ledger(guard.billing.ledger());
                        saved
                    };
                    if let Some(vk_id) = bearer_key {
                        self.evaluate_virtual_key_budget_alerts(vk_id).await;
                    }
                    let _ = self.kernel.dispatch_hook(
                        HookPoint::GatewayPostResponse,
                        json!({
                            "member_id": winning_sel.selected_member_id,
                            "model": winning_sel.model,
                            "tier": winning_sel.tier,
                            "ordinary_tokens": ordinary_tokens,
                            "cached_tokens": cached_tokens,
                            "saved_micros": saved_micros,
                            "failover_attempts": failover_attempts,
                        }),
                    );
                    let _ = self.events_tx.send(json!({
                        "type": "usage_recorded",
                        "member_id": winning_sel.selected_member_id,
                        "tier": winning_sel.tier,
                        "failover_attempts": failover_attempts,
                        "ts": now_epoch_secs(),
                    }));

                    return Ok((status, restored_json, winning_sel));
                }
                Err((raw_code, err_text, retry_after)) => {
                    let kind = classify_upstream_error(raw_code, &err_text, retry_after);
                    {
                        let mut guard = self.inner.lock().await;
                        if kind == mocon_billing::UpstreamFailureKind::ContextWindowExceeded
                            && let Some(failed_ctx) = guard
                                .billing
                                .get_member(&selection.selected_member_id)
                                .and_then(|m| m.capabilities.context_window)
                        {
                            required_min_ctx = Some(
                                required_min_ctx
                                    .unwrap_or(0)
                                    .max(failed_ctx.saturating_add(1)),
                            );
                        }
                        if let Some(cooled) = guard.billing.apply_smart_cooldown(
                            &selection.selected_member_id,
                            kind,
                            now_epoch_secs(),
                        ) {
                            let _ = self.store.save_pool_member(&cooled);
                        }
                    }
                    combined_trace.push(CandidateTrace {
                        member_id: selection.selected_member_id.clone(),
                        outcome: format!(
                            "failed in-flight (HTTP {raw_code} -> {kind:?}) · auto-failover"
                        ),
                    });
                    excluded.insert(selection.selected_member_id);
                    failover_attempts += 1;
                    last_err = Some((
                        StatusCode::from_u16(raw_code).unwrap_or(StatusCode::BAD_GATEWAY),
                        format!("upstream error ({kind:?}): {err_text}"),
                    ));
                }
            }
        }

        Err(last_err.unwrap_or((
            StatusCode::BAD_GATEWAY,
            "all eligible pool candidates failed".to_owned(),
        )))
    }

    async fn record_completed_stream_usage(
        &self,
        member_id: &str,
        virtual_key_id: Option<&str>,
        parent_run_id: Option<&str>,
        session_id: Option<&str>,
        prompt_tokens: u64,
        completion_tokens: u64,
        cached_tokens: u64,
        failover_attempts: u32,
        replay_trace: Vec<CandidateTrace>,
    ) {
        let ordinary_tokens = prompt_tokens
            .saturating_add(completion_tokens)
            .saturating_sub(cached_tokens);
        {
            let mut guard = self.inner.lock().await;
            let _ = guard.billing.record_usage_attributed(
                member_id,
                virtual_key_id,
                parent_run_id,
                session_id,
                ordinary_tokens,
                cached_tokens,
                1,
                failover_attempts,
                replay_trace,
                now_epoch_secs(),
            );
            if let Some(m) = guard.billing.get_member(member_id) {
                let _ = self.store.save_pool_member(m);
            }
            let _ = self.store.save_savings_ledger(guard.billing.ledger());
        }
        if let Some(vk_id) = virtual_key_id {
            self.evaluate_virtual_key_budget_alerts(vk_id).await;
        }
        let _ = self.events_tx.send(json!({
            "type": "usage_recorded",
            "member_id": member_id,
            "streamed": true,
            "failover_attempts": failover_attempts,
            "ts": now_epoch_secs(),
        }));
    }
}

#[derive(Clone, Debug)]
enum WireStreamProtocol {
    OpenAiChat,
    AnthropicMessages { requested_model: String },
    OpenAiResponses { requested_model: String },
    GeminiV1Beta { requested_model: String },
}

fn push_protocol_delta_event(
    queue: &mut VecDeque<Event>,
    proto: &WireStreamProtocol,
    selected_model: &str,
    delta_text: &str,
    openai_chunk_override: Option<Value>,
) {
    if delta_text.is_empty() && openai_chunk_override.is_none() {
        return;
    }
    match proto {
        WireStreamProtocol::OpenAiChat => {
            let chunk = openai_chunk_override.unwrap_or_else(|| {
                json!({
                    "id": "chatcmpl_mocon_stream",
                    "object": "chat.completion.chunk",
                    "model": selected_model,
                    "choices": [{
                        "index": 0,
                        "delta": { "content": delta_text },
                        "finish_reason": Value::Null
                    }]
                })
            });
            queue.push_back(Event::default().data(chunk.to_string()));
        }
        WireStreamProtocol::AnthropicMessages { .. } => {
            if !delta_text.is_empty() {
                let ev_json = json!({
                    "type": "content_block_delta",
                    "index": 0,
                    "delta": { "type": "text_delta", "text": delta_text }
                });
                queue.push_back(
                    Event::default()
                        .event("content_block_delta")
                        .data(ev_json.to_string()),
                );
            }
        }
        WireStreamProtocol::OpenAiResponses { .. } => {
            if !delta_text.is_empty() {
                let ev_json = json!({
                    "type": "response.output_text.delta",
                    "output_index": 0,
                    "content_index": 0,
                    "delta": delta_text
                });
                queue.push_back(
                    Event::default()
                        .event("response.output_text.delta")
                        .data(ev_json.to_string()),
                );
            }
        }
        WireStreamProtocol::GeminiV1Beta { requested_model } => {
            if !delta_text.is_empty() {
                let ev_json = json!({
                    "candidates": [{
                        "content": {
                            "role": "model",
                            "parts": [{ "text": delta_text }]
                        },
                        "index": 0
                    }],
                    "modelVersion": requested_model
                });
                queue.push_back(Event::default().data(ev_json.to_string()));
            }
        }
    }
}

fn push_protocol_closing_events(
    queue: &mut VecDeque<Event>,
    proto: &WireStreamProtocol,
    assembled_text: &str,
    pt: u64,
    ct: u64,
) {
    match proto {
        WireStreamProtocol::OpenAiChat => {
            queue.push_back(Event::default().data("[DONE]"));
        }
        WireStreamProtocol::AnthropicMessages { .. } => {
            queue.push_back(
                Event::default()
                    .event("content_block_stop")
                    .data(json!({ "type": "content_block_stop", "index": 0 }).to_string()),
            );
            queue.push_back(
                Event::default().event("message_delta").data(
                    json!({
                        "type": "message_delta",
                        "delta": { "stop_reason": "end_turn", "stop_sequence": Value::Null },
                        "usage": { "output_tokens": ct }
                    })
                    .to_string(),
                ),
            );
            queue.push_back(
                Event::default()
                    .event("message_stop")
                    .data(json!({ "type": "message_stop" }).to_string()),
            );
        }
        WireStreamProtocol::OpenAiResponses { requested_model } => {
            queue.push_back(
                Event::default().event("response.completed").data(
                    json!({
                        "type": "response.completed",
                        "response": {
                            "id": "resp_mocon_stream",
                            "object": "response",
                            "status": "completed",
                            "model": requested_model,
                            "output": [{
                                "type": "message",
                                "role": "assistant",
                                "content": [{ "type": "output_text", "text": assembled_text }]
                            }],
                            "usage": {
                                "input_tokens": pt,
                                "output_tokens": ct,
                                "total_tokens": pt + ct
                            }
                        }
                    })
                    .to_string(),
                ),
            );
        }
        WireStreamProtocol::GeminiV1Beta { requested_model } => {
            queue.push_back(
                Event::default().data(
                    json!({
                        "candidates": [{
                            "content": { "role": "model", "parts": [{ "text": "" }] },
                            "finishReason": "STOP",
                            "index": 0
                        }],
                        "usageMetadata": {
                            "promptTokenCount": pt,
                            "candidatesTokenCount": ct,
                            "totalTokenCount": pt + ct
                        },
                        "modelVersion": requested_model
                    })
                    .to_string(),
                ),
            );
        }
    }
}

impl DaemonService {
    /// True token-by-token multi-protocol SSE streaming proxy (OpenAI Chat, Anthropic Messages,
    /// OpenAI Responses, and Google Gemini v1beta) with Smart Cooldown failover and chunk-boundary
    /// `StreamingDlpRestorer` unmasking `<MOCON_*>` tags mid-flight!
    async fn execute_routed_protocol_stream(
        &self,
        bearer_key: Option<&str>,
        session_id: Option<&str>,
        parent_run_id: Option<&str>,
        mut body: Value,
        protocol: WireStreamProtocol,
    ) -> std::result::Result<Response, (StatusCode, String)> {
        let needs_tools = body
            .get("tools")
            .and_then(Value::as_array)
            .is_some_and(|a| !a.is_empty());
        let privacy_tag = body
            .get("_mocon_privacy_strict")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if let Some(obj) = body.as_object_mut() {
            obj.remove("_mocon_privacy_strict");
        }
        body["stream"] = Value::Bool(true);

        let mut effective_profile = {
            let guard = self.inner.lock().await;
            if privacy_tag {
                RoutingProfile::PrivacyStrict
            } else {
                guard.profile
            }
        };

        match self.kernel.dispatch_hook(
            HookPoint::SecurityPreAuthorize,
            json!({
                "surface": "gateway.chat",
                "virtual_key_id": bearer_key,
                "session_id": session_id,
                "parent_run_id": parent_run_id,
            }),
        ) {
            Ok(HookDecision::Deny { reason }) => return Err((StatusCode::FORBIDDEN, reason)),
            Err(err) => return Err((StatusCode::INTERNAL_SERVER_ERROR, err.to_string())),
            _ => {}
        }

        match self.kernel.dispatch_hook(
            HookPoint::GatewayPreRoute,
            json!({
                "profile": effective_profile,
                "needs_tools": needs_tools,
                "virtual_key_id": bearer_key,
            }),
        ) {
            Ok(HookDecision::Deny { reason }) => return Err((StatusCode::FORBIDDEN, reason)),
            Ok(HookDecision::Modify { payload }) => {
                if !privacy_tag
                    && let Some(p_val) = payload.get("profile")
                    && let Ok(overridden) = serde_json::from_value::<RoutingProfile>(p_val.clone())
                {
                    effective_profile = overridden;
                }
            }
            Err(err) => return Err((StatusCode::INTERNAL_SERVER_ERROR, err.to_string())),
            _ => {}
        }

        let auto_session = session_id
            .is_none()
            .then(|| derive_auto_prefix_session_id(&body))
            .flatten();
        let effective_session_id = session_id.or(auto_session.as_deref());

        let mut excluded = BTreeSet::new();
        let mut required_min_ctx: Option<u32> = None;
        let mut failover_attempts = 0u32;
        let mut combined_trace: Vec<CandidateTrace> = Vec::new();
        let mut last_err: Option<(StatusCode, String)> = None;

        for _attempt in 0..4u32 {
            let (selection, target_location, upstream_base, stream_auth_tok) = {
                let mut guard = self.inner.lock().await;
                let sel = match guard.billing.select_route_excluding(
                    &RouteRequest {
                        virtual_key_id: bearer_key,
                        session_id: effective_session_id,
                        profile: effective_profile,
                        required_capabilities: ModelCapabilities {
                            chat: true,
                            streaming: true,
                            tool_calling: needs_tools,
                            context_window: required_min_ctx,
                            ..ModelCapabilities::default()
                        },
                        now_epoch_secs: now_epoch_secs(),
                    },
                    &excluded,
                ) {
                    Ok(s) => s,
                    Err(e) => {
                        return Err(last_err
                            .unwrap_or((StatusCode::SERVICE_UNAVAILABLE, e.to_string())));
                    }
                };
                let loc = guard
                    .billing
                    .get_member(&sel.selected_member_id)
                    .map(|m| m.location)
                    .unwrap_or(ComputeLocation::LanHomelab);
                let ep = guard.member_endpoints.get(&sel.selected_member_id).cloned();
                let auth_tok = guard
                    .member_auth_tokens
                    .get(&sel.selected_member_id)
                    .cloned();
                (sel, loc, ep, auth_tok)
            };

            combined_trace.extend(selection.replay_trace.clone());
            let target_is_cloud = !target_location.is_user_owned_infrastructure();

            match self.kernel.dispatch_hook(
                HookPoint::SecurityPreEgress,
                json!({
                    "privacy_strict": privacy_tag,
                    "target_is_cloud": target_is_cloud,
                }),
            ) {
                Ok(HookDecision::Deny { reason }) => return Err((StatusCode::FORBIDDEN, reason)),
                Err(err) => return Err((StatusCode::INTERNAL_SERVER_ERROR, err.to_string())),
                _ => {}
            }

            let Some(base_str) = upstream_base else {
                excluded.insert(selection.selected_member_id);
                failover_attempts += 1;
                continue;
            };
            let Ok(chat_url) = reqwest::Url::parse(&base_str).and_then(|u| u.join("chat/completions")) else {
                excluded.insert(selection.selected_member_id);
                failover_attempts += 1;
                continue;
            };

            let mut primary_body = body.clone();
            primary_body["model"] = Value::String(selection.model.clone());
            let (outbound_body, redaction_session) = if target_is_cloud {
                self.dlp.scrub_cloud_payload(&primary_body)
            } else {
                (primary_body, mocon_security::RedactionSession::default())
            };

            let use_direct = mocon_compute_pool::normalize_and_classify_endpoint(&base_str)
                .map(|(_, hop_loc)| hop_loc.is_user_owned_infrastructure())
                .unwrap_or(!target_is_cloud);
            let client = if use_direct {
                &self.direct_http
            } else {
                &self.cloud_http
            };

            let mut req_builder = client
                .post(chat_url)
                .timeout(Duration::from_secs(90))
                .json(&outbound_body);
            if let Some(ref tok) = stream_auth_tok
                && !tok.trim().is_empty()
            {
                req_builder = req_builder.bearer_auth(tok);
            }
            let resp_res = req_builder.send().await;

            let upstream_resp = match resp_res {
                Ok(r) => r,
                Err(e) => {
                    {
                        let mut guard = self.inner.lock().await;
                        let _ = guard.billing.apply_smart_cooldown(
                            &selection.selected_member_id,
                            mocon_billing::UpstreamFailureKind::TransientUpstream5xx,
                            now_epoch_secs(),
                        );
                    }
                    excluded.insert(selection.selected_member_id);
                    failover_attempts += 1;
                    last_err = Some((StatusCode::BAD_GATEWAY, format!("upstream failed: {e}")));
                    continue;
                }
            };

            if !upstream_resp.status().is_success() {
                let raw_code = upstream_resp.status().as_u16();
                let retry_after = upstream_resp
                    .headers()
                    .get(header::RETRY_AFTER)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.trim().parse::<u64>().ok());
                let err_text = upstream_resp.text().await.unwrap_or_default();
                let kind = classify_upstream_error(raw_code, &err_text, retry_after);
                {
                    let mut guard = self.inner.lock().await;
                    if kind == mocon_billing::UpstreamFailureKind::ContextWindowExceeded
                        && let Some(failed_ctx) = guard
                            .billing
                            .get_member(&selection.selected_member_id)
                            .and_then(|m| m.capabilities.context_window)
                    {
                        required_min_ctx = Some(
                            required_min_ctx
                                .unwrap_or(0)
                                .max(failed_ctx.saturating_add(1)),
                        );
                    }
                    if let Some(cooled) = guard.billing.apply_smart_cooldown(
                        &selection.selected_member_id,
                        kind,
                        now_epoch_secs(),
                    ) {
                        let _ = self.store.save_pool_member(&cooled);
                    }
                }
                combined_trace.push(CandidateTrace {
                    member_id: selection.selected_member_id.clone(),
                    outcome: format!("failed in-flight (HTTP {raw_code} -> {kind:?}) · auto-failover"),
                });
                excluded.insert(selection.selected_member_id);
                failover_attempts += 1;
                last_err = Some((
                    StatusCode::from_u16(raw_code).unwrap_or(StatusCode::BAD_GATEWAY),
                    err_text,
                ));
                continue;
            }

            let is_event_stream = upstream_resp
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .is_some_and(|ct| ct.to_ascii_lowercase().contains("text/event-stream"));

            if is_event_stream {
                // Real token-by-token upstream SSE pass-through with StreamingDlpRestorer across all 4 wire protocols!
                let ev_source = upstream_resp.bytes_stream().eventsource();
                let restorer = redaction_session.into_stream_restorer();
                let svc_clone = self.clone();
                let member_owned = selection.selected_member_id.clone();
                let model_owned = selection.model.clone();
                let vkey_owned = bearer_key.map(str::to_owned);
                let sess_owned = effective_session_id.map(str::to_owned);
                let parent_owned = parent_run_id.map(str::to_owned);

                let mut init_queue: VecDeque<Event> = VecDeque::new();
                match &protocol {
                    WireStreamProtocol::AnthropicMessages { requested_model } => {
                        init_queue.push_back(
                            Event::default().event("message_start").data(
                                json!({
                                    "type": "message_start",
                                    "message": {
                                        "id": "msg_mocon_stream",
                                        "type": "message",
                                        "role": "assistant",
                                        "model": requested_model,
                                        "content": [],
                                        "stop_reason": Value::Null,
                                        "usage": { "input_tokens": 0, "output_tokens": 0 }
                                    }
                                })
                                .to_string(),
                            ),
                        );
                        init_queue.push_back(
                            Event::default().event("content_block_start").data(
                                json!({
                                    "type": "content_block_start",
                                    "index": 0,
                                    "content_block": { "type": "text", "text": "" }
                                })
                                .to_string(),
                            ),
                        );
                    }
                    WireStreamProtocol::OpenAiResponses { requested_model } => {
                        init_queue.push_back(
                            Event::default().event("response.created").data(
                                json!({
                                    "type": "response.created",
                                    "response": {
                                        "id": "resp_mocon_stream",
                                        "object": "response",
                                        "status": "in_progress",
                                        "model": requested_model
                                    }
                                })
                                .to_string(),
                            ),
                        );
                    }
                    WireStreamProtocol::OpenAiChat | WireStreamProtocol::GeminiV1Beta { .. } => {}
                }

                let live_sse = stream::unfold(
                    (
                        ev_source,
                        restorer,
                        false,
                        128u64,
                        64u64,
                        0u64,
                        svc_clone,
                        member_owned,
                        model_owned,
                        vkey_owned,
                        sess_owned,
                        parent_owned,
                        failover_attempts,
                        combined_trace,
                        protocol.clone(),
                        init_queue,
                        String::new(),
                    ),
                    |mut st| async move {
                        loop {
                            if let Some(queued_ev) = st.15.pop_front() {
                                return Some((Ok::<Event, Infallible>(queued_ev), st));
                            }
                            if st.2 {
                                return None;
                            }
                            match st.0.next().await {
                                Some(Ok(ev)) => {
                                    let raw_data = ev.data.trim();
                                    if raw_data == "[DONE]" {
                                        let tail = st.1.finish();
                                        if !tail.is_empty() {
                                            st.16.push_str(&tail);
                                            push_protocol_delta_event(
                                                &mut st.15,
                                                &st.14,
                                                &st.8,
                                                &tail,
                                                None,
                                            );
                                        }
                                        st.2 = true;
                                        st.6.record_completed_stream_usage(
                                            &st.7,
                                            st.9.as_deref(),
                                            st.11.as_deref(),
                                            st.10.as_deref(),
                                            st.3,
                                            st.4,
                                            st.5,
                                            st.12,
                                            std::mem::take(&mut st.13),
                                        )
                                        .await;
                                        push_protocol_closing_events(
                                            &mut st.15,
                                            &st.14,
                                            &st.16,
                                            st.3,
                                            st.4,
                                        );
                                        continue;
                                    }

                                    if let Ok(mut chunk_val) = serde_json::from_str::<Value>(raw_data)
                                    {
                                        if let Some(pt) =
                                            chunk_val["usage"]["prompt_tokens"].as_u64()
                                        {
                                            st.3 = pt;
                                        }
                                        if let Some(ct) =
                                            chunk_val["usage"]["completion_tokens"].as_u64()
                                        {
                                            st.4 = ct;
                                        }
                                        if let Some(cached) = chunk_val["usage"]
                                            ["prompt_tokens_details"]["cached_tokens"]
                                            .as_u64()
                                        {
                                            st.5 = cached;
                                        }
                                        let mut emitted_delta = String::new();
                                        if let Some(delta_text) = chunk_val["choices"][0]["delta"]
                                            ["content"]
                                            .as_str()
                                            .map(str::to_owned)
                                        {
                                            let unmasked = st.1.push_delta(&delta_text);
                                            st.16.push_str(&unmasked);
                                            chunk_val["choices"][0]["delta"]["content"] =
                                                Value::String(unmasked.clone());
                                            emitted_delta = unmasked;
                                        }
                                        if matches!(st.14, WireStreamProtocol::OpenAiChat) {
                                            st.15.push_back(
                                                Event::default().data(chunk_val.to_string()),
                                            );
                                        } else if !emitted_delta.is_empty() {
                                            push_protocol_delta_event(
                                                &mut st.15,
                                                &st.14,
                                                &st.8,
                                                &emitted_delta,
                                                None,
                                            );
                                        }
                                        continue;
                                    }

                                    let unmasked_raw = st.1.push_delta(raw_data);
                                    if !unmasked_raw.is_empty() {
                                        st.16.push_str(&unmasked_raw);
                                        push_protocol_delta_event(
                                            &mut st.15,
                                            &st.14,
                                            &st.8,
                                            &unmasked_raw,
                                            None,
                                        );
                                    }
                                }
                                Some(Err(_)) | None => {
                                    let tail = st.1.finish();
                                    if !tail.is_empty() {
                                        st.16.push_str(&tail);
                                        push_protocol_delta_event(
                                            &mut st.15,
                                            &st.14,
                                            &st.8,
                                            &tail,
                                            None,
                                        );
                                    }
                                    st.2 = true;
                                    st.6.record_completed_stream_usage(
                                        &st.7,
                                        st.9.as_deref(),
                                        st.11.as_deref(),
                                        st.10.as_deref(),
                                        st.3,
                                        st.4,
                                        st.5,
                                        st.12,
                                        std::mem::take(&mut st.13),
                                    )
                                    .await;
                                    push_protocol_closing_events(
                                        &mut st.15,
                                        &st.14,
                                        &st.16,
                                        st.3,
                                        st.4,
                                    );
                                }
                            }
                        }
                    },
                );
                return Ok(attach_route_headers(
                    Sse::new(live_sse).into_response(),
                    &selection,
                ));
            } else {
                // Fallback when upstream returns single JSON payload even with `stream: true`
                let raw_json: Value = upstream_resp
                    .json()
                    .await
                    .map_err(|e| (StatusCode::BAD_GATEWAY, format!("invalid upstream JSON: {e}")))?;
                let restored_json = redaction_session.restore_json(&raw_json);
                let pt = restored_json["usage"]["prompt_tokens"].as_u64().unwrap_or(128);
                let ct = restored_json["usage"]["completion_tokens"].as_u64().unwrap_or(64);
                let cached = restored_json["usage"]["prompt_tokens_details"]["cached_tokens"]
                    .as_u64()
                    .unwrap_or(0);
                self.record_completed_stream_usage(
                    &selection.selected_member_id,
                    bearer_key,
                    parent_run_id,
                    session_id,
                    pt,
                    ct,
                    cached,
                    failover_attempts,
                    combined_trace,
                )
                .await;
                let frames = match &protocol {
                    WireStreamProtocol::OpenAiChat => {
                        openai_chat_to_sse_frames(&restored_json, &selection.model)
                    }
                    WireStreamProtocol::AnthropicMessages { requested_model } => {
                        openai_chat_to_anthropic_sse_frames(&restored_json, requested_model)
                    }
                    WireStreamProtocol::OpenAiResponses { requested_model } => {
                        openai_chat_to_responses_sse_frames(&restored_json, requested_model)
                    }
                    WireStreamProtocol::GeminiV1Beta { requested_model } => {
                        openai_chat_to_gemini_sse_frames(&restored_json, requested_model)
                    }
                };
                return Ok(sse_frames_response(frames, &selection));
            }
        }

        Err(last_err.unwrap_or((
            StatusCode::BAD_GATEWAY,
            "all eligible streaming pool candidates failed".to_owned(),
        )))
    }
}

fn attach_route_headers(mut resp: Response, selection: &RouteSelection) -> Response {
    if let Ok(v) = HeaderValue::from_str(&selection.selected_member_id) {
        resp.headers_mut().insert("x-mocon-selected-member", v);
    }
    if let Ok(v) = HeaderValue::from_str(&format!("{:?}", selection.tier)) {
        resp.headers_mut().insert("x-mocon-tier", v);
    }
    resp
}

fn sse_frames_response(
    frames: Vec<(Option<&'static str>, String)>,
    selection: &RouteSelection,
) -> Response {
    let event_stream = stream::iter(frames.into_iter().map(|(ev_name, data)| {
        let ev = match ev_name {
            Some(name) => Event::default().event(name).data(data),
            None => Event::default().data(data),
        };
        Ok::<Event, Infallible>(ev)
    }));
    attach_route_headers(Sse::new(event_stream).into_response(), selection)
}

async fn handle_openai_chat(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let want_stream = body
        .get("stream")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let bearer_key = extract_virtual_key(&headers);
    let session_id = headers
        .get("x-mocon-session-id")
        .and_then(|v| v.to_str().ok());
    let parent_run_id = extract_parent_run_id(&headers);

    if want_stream {
        return match svc
            .execute_routed_protocol_stream(
                bearer_key,
                session_id,
                parent_run_id,
                body,
                WireStreamProtocol::OpenAiChat,
            )
            .await
        {
            Ok(resp) => resp,
            Err((code, msg)) => {
                (code, Json(json!({ "error": { "message": msg } }))).into_response()
            }
        };
    }

    match svc
        .execute_routed_chat(bearer_key, session_id, parent_run_id, body)
        .await
    {
        Ok((status, payload, sel)) => {
            attach_route_headers((status, Json(payload)).into_response(), &sel)
        }
        Err((code, msg)) => (code, Json(json!({ "error": { "message": msg } }))).into_response(),
    }
}

async fn handle_anthropic_messages(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let want_stream = body
        .get("stream")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let requested_model = body
        .get("model")
        .and_then(Value::as_str)
        .unwrap_or("claude-sonnet")
        .to_owned();
    let chat_body = match anthropic_messages_to_openai_chat(&body) {
        Ok(b) => b,
        Err(err) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "type": "error", "error": { "type": "invalid_request_error", "message": err.to_string() } })),
            )
                .into_response();
        }
    };
    let bearer_key = extract_virtual_key(&headers);
    let session_id = headers
        .get("x-mocon-session-id")
        .and_then(|v| v.to_str().ok());
    let parent_run_id = extract_parent_run_id(&headers);

    if want_stream {
        return match svc
            .execute_routed_protocol_stream(
                bearer_key,
                session_id,
                parent_run_id,
                chat_body,
                WireStreamProtocol::AnthropicMessages { requested_model },
            )
            .await
        {
            Ok(resp) => resp,
            Err((code, msg)) => (
                code,
                Json(json!({ "type": "error", "error": { "type": "api_error", "message": msg } })),
            )
                .into_response(),
        };
    }

    match svc
        .execute_routed_chat(bearer_key, session_id, parent_run_id, chat_body)
        .await
    {
        Ok((status, chat_resp, sel)) => {
            let anth_resp = openai_chat_to_anthropic_messages(&chat_resp, &requested_model);
            attach_route_headers((status, Json(anth_resp)).into_response(), &sel)
        }
        Err((code, msg)) => (
            code,
            Json(json!({ "type": "error", "error": { "type": "api_error", "message": msg } })),
        )
            .into_response(),
    }
}

async fn handle_openai_responses(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let want_stream = body
        .get("stream")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let requested_model = body
        .get("model")
        .and_then(Value::as_str)
        .unwrap_or("gpt-5-codex")
        .to_owned();
    let chat_body = match openai_responses_to_openai_chat(&body) {
        Ok(b) => b,
        Err(err) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": { "message": err.to_string() } })),
            )
                .into_response();
        }
    };
    let bearer_key = extract_virtual_key(&headers);
    let session_id = headers
        .get("x-mocon-session-id")
        .and_then(|v| v.to_str().ok());
    let parent_run_id = extract_parent_run_id(&headers);

    if want_stream {
        return match svc
            .execute_routed_protocol_stream(
                bearer_key,
                session_id,
                parent_run_id,
                chat_body,
                WireStreamProtocol::OpenAiResponses { requested_model },
            )
            .await
        {
            Ok(resp) => resp,
            Err((code, msg)) => (code, Json(json!({ "error": { "message": msg } }))).into_response(),
        };
    }

    match svc
        .execute_routed_chat(bearer_key, session_id, parent_run_id, chat_body)
        .await
    {
        Ok((status, chat_resp, sel)) => {
            let responses_payload = openai_chat_to_openai_responses(&chat_resp, &requested_model);
            attach_route_headers((status, Json(responses_payload)).into_response(), &sel)
        }
        Err((code, msg)) => (code, Json(json!({ "error": { "message": msg } }))).into_response(),
    }
}

async fn handle_gemini_v1beta(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    AxumPath(model_action): AxumPath<String>,
    AxumQuery(query): AxumQuery<BTreeMap<String, String>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let (model_name, action) = model_action
        .split_once(':')
        .unwrap_or((model_action.as_str(), "generateContent"));
    let want_stream =
        action == "streamGenerateContent" || query.get("alt").is_some_and(|v| v == "sse");
    let chat_body = match gemini_generate_to_openai_chat(&body, model_name) {
        Ok(b) => b,
        Err(err) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": { "code": 400, "message": err.to_string(), "status": "INVALID_ARGUMENT" } })),
            )
                .into_response();
        }
    };
    let bearer_key = extract_virtual_key(&headers).or_else(|| {
        query
            .get("key")
            .map(String::as_str)
            .filter(|s| s.starts_with("mk_"))
    });
    let session_id = headers
        .get("x-mocon-session-id")
        .and_then(|v| v.to_str().ok());
    let parent_run_id = extract_parent_run_id(&headers);

    if want_stream {
        return match svc
            .execute_routed_protocol_stream(
                bearer_key,
                session_id,
                parent_run_id,
                chat_body,
                WireStreamProtocol::GeminiV1Beta {
                    requested_model: model_name.to_owned(),
                },
            )
            .await
        {
            Ok(resp) => resp,
            Err((code, msg)) => (
                code,
                Json(json!({ "error": { "code": code.as_u16(), "message": msg } })),
            )
                .into_response(),
        };
    }

    match svc
        .execute_routed_chat(bearer_key, session_id, parent_run_id, chat_body)
        .await
    {
        Ok((status, chat_resp, sel)) => {
            let gem_resp = openai_chat_to_gemini_generate(&chat_resp, model_name);
            attach_route_headers((status, Json(gem_resp)).into_response(), &sel)
        }
        Err((code, msg)) => (
            code,
            Json(json!({ "error": { "code": code.as_u16(), "message": msg } })),
        )
            .into_response(),
    }
}

async fn handle_audit_export(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
) -> Response {
    match (
        svc.store.verify_audit_chain(),
        svc.store.recent_audits(500),
        svc.store.export_verifiable_audit_bundle(),
    ) {
        (Ok(verification), Ok(records), Ok(verifiable_bundle)) => (
            StatusCode::OK,
            Json(json!({
                "verification": verification,
                "records": records,
                "verifiable_bundle": verifiable_bundle,
            })),
        )
            .into_response(),
        (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

fn extract_raw_bearer<'a>(headers: &'a HeaderMap, fallback_header: &str) -> Option<&'a str> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .or_else(|| headers.get(fallback_header).and_then(|v| v.to_str().ok()))
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

async fn handle_incoming_webhook(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    AxumPath(hook_id): AxumPath<String>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Response {
    let Some(secret) = extract_raw_bearer(&headers, "x-mocon-webhook-secret") else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "missing webhook bearer secret" })),
        )
            .into_response();
    };
    let cfg = match svc.webhooks.verify_and_resolve(&hook_id, secret) {
        Ok(c) => c,
        Err(err) => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "error": err.to_string() })),
            )
                .into_response();
        }
    };

    let payload_str = serde_json::to_string_pretty(&payload).unwrap_or_else(|_| payload.to_string());
    let rendered_prompt = if cfg.target_prompt_template.contains("{{payload}}") {
        cfg.target_prompt_template.replace("{{payload}}", &payload_str)
    } else {
        format!("{}\n\nWebhook Payload:\n{payload_str}", cfg.target_prompt_template)
    };

    match svc
        .dispatch_rpc(
            "harness.run.execute",
            json!({
                "title": format!("Webhook: {}", cfg.title),
                "prompt": rendered_prompt,
                "nas_query": cfg.nas_query,
                "goal_mode": cfg.goal_mode,
            }),
        )
        .await
    {
        Ok(res) => {
            let _ = svc.events_tx.send(json!({
                "type": "webhook_triggered",
                "hook_id": hook_id,
                "ts": now_epoch_secs(),
            }));
            (StatusCode::OK, Json(res)).into_response()
        }
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn handle_federation_export(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    headers: HeaderMap,
) -> Response {
    let Some(secret) = extract_raw_bearer(&headers, "x-mocon-federation-secret") else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "missing federation bearer secret" })),
        )
            .into_response();
    };

    let guard = svc.inner.lock().await;
    if !guard.device_graph.verify_inbound_federation_secret(secret) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "invalid or unconfigured inbound federation secret" })),
        )
            .into_response();
    }

    let local_cluster_id = guard
        .device_graph
        .clusters()
        .into_iter()
        .find(|c| c.tier_plan != "federated")
        .map(|c| c.cluster_id)
        .unwrap_or_else(|| "home-cluster".to_owned());
    let compute_nodes = guard
        .pool
        .nodes()
        .filter(|n| n.location != ComputeLocation::RemoteCluster)
        .cloned()
        .collect();
    let devices = guard
        .device_graph
        .devices()
        .into_iter()
        .filter(|d| !d.revoked && !d.device_id.starts_with("fed-"))
        .collect();
    drop(guard);

    let export = FederatedClusterExport {
        cluster_id: local_cluster_id,
        gateway_url: svc.gateway_url.clone(),
        compute_nodes,
        devices,
    };
    (StatusCode::OK, Json(export)).into_response()
}

fn compute_local_hash_embedding(text: &str, dims: usize) -> Vec<f32> {
    let mut vec = vec![0.0f32; dims.max(8)];
    let chars: Vec<char> = text.to_lowercase().chars().collect();
    if chars.is_empty() {
        vec[0] = 1.0;
        return vec;
    }
    for window in chars.windows(3.min(chars.len())) {
        let mut h: u64 = 0xcbf29ce484222325;
        for &c in window {
            h ^= c as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        let bucket = (h as usize) % vec.len();
        let sign = if (h >> 63) == 0 { 1.0 } else { -1.0 };
        vec[bucket] += sign;
    }
    let norm: f32 = vec.iter().map(|v| v * v).sum::<f32>().sqrt();
    if norm > f32::EPSILON {
        for v in &mut vec {
            *v /= norm;
        }
    } else {
        vec[0] = 1.0;
    }
    vec
}

fn score_local_rerank(query: &str, doc: &str) -> f64 {
    let q_lower = query.to_lowercase();
    let d_lower = doc.to_lowercase();
    if q_lower.trim().is_empty() || d_lower.trim().is_empty() {
        return 0.0;
    }
    let q_tokens: Vec<&str> = q_lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    let mut hits = 0usize;
    for tok in &q_tokens {
        if d_lower.contains(tok) {
            hits += 2;
        }
    }
    let q_chars: Vec<char> = q_lower.chars().filter(|c| !c.is_whitespace()).collect();
    let mut bigram_total = 0usize;
    let mut bigram_hits = 0usize;
    for bg in q_chars.windows(2) {
        bigram_total += 1;
        let pat: String = bg.iter().collect();
        if d_lower.contains(&pat) {
            bigram_hits += 1;
        }
    }
    let denom = (q_tokens.len() * 2 + bigram_total).max(1) as f64;
    ((hits + bigram_hits) as f64 / denom).clamp(0.0, 1.0)
}

async fn handle_openai_embeddings(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let bearer_key = extract_virtual_key(&headers);
    let session_id = headers
        .get("x-mocon-session-id")
        .and_then(|v| v.to_str().ok());
    let parent_run_id = extract_parent_run_id(&headers);

    let inputs: Vec<String> = match body.get("input") {
        Some(Value::String(s)) => vec![s.clone()],
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        _ => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": { "message": "missing string or string[] 'input'" } })),
            )
                .into_response();
        }
    };
    let est_tokens: u64 = inputs
        .iter()
        .map(|s| ((s.len() as u64) / 4).max(4))
        .sum::<u64>()
        .max(8);

    // Attempt Magpie 3-tier waterfall routing for embedding-capable pool members first!
    let selected_opt = {
        let mut guard = svc.inner.lock().await;
        let profile = guard.profile;
        match guard.billing.select_route(&RouteRequest {
            virtual_key_id: bearer_key,
            session_id,
            profile,
            required_capabilities: ModelCapabilities {
                embedding: true,
                ..ModelCapabilities::default()
            },
            now_epoch_secs: now_epoch_secs(),
        }) {
            Ok(sel) => {
                let loc = guard
                    .billing
                    .get_member(&sel.selected_member_id)
                    .map(|m| m.location)
                    .unwrap_or(ComputeLocation::LanHomelab);
                let ep = guard.member_endpoints.get(&sel.selected_member_id).cloned();
                Some((sel, loc, ep))
            }
            Err(e) => {
                if bearer_key.is_some() && e.to_string().contains("unknown scoped virtual key") {
                    return (
                        StatusCode::UNAUTHORIZED,
                        Json(json!({ "error": { "message": e.to_string() } })),
                    )
                        .into_response();
                }
                None
            }
        }
    };

    if let Some((selection, target_location, Some(base_str))) = selected_opt
        && let Ok(embed_url) = reqwest::Url::parse(&base_str).and_then(|u| u.join("embeddings"))
    {
        let target_is_cloud = !target_location.is_user_owned_infrastructure();
        let mut outbound = body.clone();
        outbound["model"] = Value::String(selection.model.clone());
        let (masked_body, _) = if target_is_cloud {
            svc.dlp.scrub_cloud_payload(&outbound)
        } else {
            (outbound, mocon_security::RedactionSession::default())
        };
        let use_direct = mocon_compute_pool::normalize_and_classify_endpoint(&base_str)
            .map(|(_, hop)| hop.is_user_owned_infrastructure())
            .unwrap_or(!target_is_cloud);
        let client = if use_direct {
            &svc.direct_http
        } else {
            &svc.cloud_http
        };
        if let Ok(resp) = client
            .post(embed_url)
            .timeout(Duration::from_secs(30))
            .json(&masked_body)
            .send()
            .await
            && resp.status().is_success()
            && let Ok(upstream_json) = resp.json::<Value>().await
        {
            let total_tok = upstream_json["usage"]["total_tokens"]
                .as_u64()
                .unwrap_or(est_tokens);
            {
                let mut guard = svc.inner.lock().await;
                let _ = guard.billing.record_usage_attributed(
                    &selection.selected_member_id,
                    bearer_key,
                    parent_run_id,
                    session_id,
                    total_tok,
                    0,
                    1,
                    0,
                    selection.replay_trace.clone(),
                    now_epoch_secs(),
                );
                let _ = svc.store.save_savings_ledger(guard.billing.ledger());
                for vk in guard.billing.virtual_keys() {
                    let _ = svc.store.save_virtual_key(&vk);
                }
            }
            return attach_route_headers((StatusCode::OK, Json(upstream_json)).into_response(), &selection);
        }
    }

    // Zero-cost built-in deterministic L2-normalized local embeddings fallback
    let data: Vec<Value> = inputs
        .iter()
        .enumerate()
        .map(|(idx, text)| {
            json!({
                "object": "embedding",
                "index": idx,
                "embedding": compute_local_hash_embedding(text, 64),
            })
        })
        .collect();
    (
        StatusCode::OK,
        Json(json!({
            "object": "list",
            "model": "mocon-local-hash-embed-64d",
            "data": data,
            "usage": {
                "prompt_tokens": est_tokens,
                "total_tokens": est_tokens
            }
        })),
    )
        .into_response()
}

async fn handle_rerank(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let bearer_key = extract_virtual_key(&headers);
    let query = match body.get("query").and_then(Value::as_str) {
        Some(q) => q,
        None => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": { "message": "missing 'query' string" } })),
            )
                .into_response();
        }
    };
    let docs: Vec<String> = match body.get("documents").and_then(Value::as_array) {
        Some(arr) => arr
            .iter()
            .filter_map(|v| {
                v.as_str()
                    .map(str::to_owned)
                    .or_else(|| v.get("text").and_then(Value::as_str).map(str::to_owned))
            })
            .collect(),
        None => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": { "message": "missing 'documents' array" } })),
            )
                .into_response();
        }
    };
    let top_n = body
        .get("top_n")
        .and_then(Value::as_u64)
        .map(|n| n as usize)
        .unwrap_or(docs.len())
        .min(docs.len());

    // Try pool member with `rerank = true` first
    let selected_opt = {
        let mut guard = svc.inner.lock().await;
        let profile = guard.profile;
        guard
            .billing
            .select_route(&RouteRequest {
                virtual_key_id: bearer_key,
                session_id: None,
                profile,
                required_capabilities: ModelCapabilities {
                    rerank: true,
                    ..ModelCapabilities::default()
                },
                now_epoch_secs: now_epoch_secs(),
            })
            .ok()
            .map(|sel| {
                let ep = guard.member_endpoints.get(&sel.selected_member_id).cloned();
                (sel, ep)
            })
    };

    if let Some((selection, Some(base_str))) = selected_opt
        && let Ok(rerank_url) = reqwest::Url::parse(&base_str).and_then(|u| u.join("rerank"))
        && let Ok(resp) = svc
            .direct_http
            .post(rerank_url)
            .timeout(Duration::from_secs(20))
            .json(&body)
            .send()
            .await
        && resp.status().is_success()
        && let Ok(upstream_json) = resp.json::<Value>().await
    {
        return attach_route_headers((StatusCode::OK, Json(upstream_json)).into_response(), &selection);
    }

    let mut scored: Vec<(usize, f64, String)> = docs
        .into_iter()
        .enumerate()
        .map(|(idx, text)| {
            let s = score_local_rerank(query, &text);
            (idx, s, text)
        })
        .collect();
    scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    scored.truncate(top_n);

    let results: Vec<Value> = scored
        .into_iter()
        .map(|(index, relevance_score, text)| {
            json!({
                "index": index,
                "relevance_score": relevance_score,
                "document": { "text": text }
            })
        })
        .collect();

    (
        StatusCode::OK,
        Json(json!({
            "model": body.get("model").and_then(Value::as_str).unwrap_or("mocon-local-hybrid-reranker"),
            "results": results,
        })),
    )
        .into_response()
}

fn check_virtual_key_gate(
    guard: &MutablePoolState,
    bearer_key: Option<&str>,
) -> std::result::Result<(), (StatusCode, String)> {
    let Some(key_id) = bearer_key else {
        return Ok(());
    };
    let Some(vk) = guard.billing.virtual_keys().into_iter().find(|k| k.key_id == key_id) else {
        return Err((
            StatusCode::UNAUTHORIZED,
            format!("unknown scoped virtual key '{key_id}'"),
        ));
    };
    if let Some(day_cap) = vk.daily_budget_micros
        && vk.spent_today_micros >= day_cap
    {
        return Err((
            StatusCode::PAYMENT_REQUIRED,
            format!("scoped virtual key '{key_id}' exceeded daily budget cap"),
        ));
    }
    if let Some(month_cap) = vk.monthly_budget_micros
        && vk.spent_month_micros >= month_cap
    {
        return Err((
            StatusCode::PAYMENT_REQUIRED,
            format!("scoped virtual key '{key_id}' exceeded monthly budget cap"),
        ));
    }
    Ok(())
}

async fn handle_openai_images_generations(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let bearer_key = extract_virtual_key(&headers);
    let session_id = headers
        .get("x-mocon-session-id")
        .and_then(|v| v.to_str().ok());
    let parent_run_id = extract_parent_run_id(&headers);

    let Some(prompt) = body.get("prompt").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": { "message": "missing non-empty 'prompt' string" } })),
        )
            .into_response();
    };
    let count = body
        .get("n")
        .and_then(Value::as_u64)
        .unwrap_or(1)
        .clamp(1, 4) as usize;

    let selected_opt = {
        let mut guard = svc.inner.lock().await;
        if let Err((code, msg)) = check_virtual_key_gate(&guard, bearer_key) {
            return (code, Json(json!({ "error": { "message": msg } }))).into_response();
        }
        let profile = guard.profile;
        guard
            .billing
            .select_route(&RouteRequest {
                virtual_key_id: bearer_key,
                session_id,
                profile,
                required_capabilities: ModelCapabilities {
                    image_generation: true,
                    ..ModelCapabilities::default()
                },
                now_epoch_secs: now_epoch_secs(),
            })
            .ok()
            .map(|sel| {
                let loc = guard
                    .billing
                    .get_member(&sel.selected_member_id)
                    .map(|m| m.location)
                    .unwrap_or(ComputeLocation::LanHomelab);
                let ep = guard.member_endpoints.get(&sel.selected_member_id).cloned();
                (sel, loc, ep)
            })
    };

    if let Some((selection, target_location, Some(base_str))) = selected_opt
        && let Ok(img_url) = reqwest::Url::parse(&base_str).and_then(|u| u.join("images/generations"))
    {
        let target_is_cloud = !target_location.is_user_owned_infrastructure();
        let mut outbound = body.clone();
        outbound["model"] = Value::String(selection.model.clone());
        let (masked_body, _) = if target_is_cloud {
            svc.dlp.scrub_cloud_payload(&outbound)
        } else {
            (outbound, mocon_security::RedactionSession::default())
        };
        let client = if target_is_cloud {
            &svc.cloud_http
        } else {
            &svc.direct_http
        };
        if let Ok(resp) = client
            .post(img_url)
            .timeout(Duration::from_secs(60))
            .json(&masked_body)
            .send()
            .await
            && resp.status().is_success()
            && let Ok(upstream_json) = resp.json::<Value>().await
        {
            let est_units = (count as u64) * 1_000;
            let mut guard = svc.inner.lock().await;
            let _ = guard.billing.record_usage_attributed(
                &selection.selected_member_id,
                bearer_key,
                parent_run_id,
                session_id,
                est_units,
                0,
                1,
                0,
                selection.replay_trace.clone(),
                now_epoch_secs(),
            );
            let _ = svc.store.save_savings_ledger(guard.billing.ledger());
            for vk in guard.billing.virtual_keys() {
                let _ = svc.store.save_virtual_key(&vk);
            }
            drop(guard);
            return attach_route_headers((StatusCode::OK, Json(upstream_json)).into_response(), &selection);
        }
    }

    // Zero-cost local BYOC deterministic SVG/PNG preview card fallback
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"512\" height=\"512\"><rect width=\"100%\" height=\"100%\" fill=\"#0f172a\"/><text x=\"24\" y=\"64\" fill=\"#34d399\" font-family=\"monospace\" font-size=\"18\">MOCON BYOC LOCAL IMAGE</text><text x=\"24\" y=\"110\" fill=\"#e2e8f0\" font-family=\"sans-serif\" font-size=\"14\">{}</text></svg>",
        prompt.chars().take(48).collect::<String>().replace('<', "").replace('>', "")
    );
    let b64 = BASE64_STANDARD.encode(svg.as_bytes());
    let data: Vec<Value> = (0..count)
        .map(|_| {
            json!({
                "b64_json": b64,
                "revised_prompt": prompt,
            })
        })
        .collect();
    (
        StatusCode::OK,
        Json(json!({
            "created": now_epoch_secs(),
            "model": "mocon-local-media-preview",
            "data": data,
        })),
    )
        .into_response()
}

async fn handle_openai_audio_speech(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let bearer_key = extract_virtual_key(&headers);
    let session_id = headers
        .get("x-mocon-session-id")
        .and_then(|v| v.to_str().ok());
    let parent_run_id = extract_parent_run_id(&headers);

    let Some(input_text) = body.get("input").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": { "message": "missing non-empty 'input' text" } })),
        )
            .into_response();
    };

    let selected_opt = {
        let mut guard = svc.inner.lock().await;
        if let Err((code, msg)) = check_virtual_key_gate(&guard, bearer_key) {
            return (code, Json(json!({ "error": { "message": msg } }))).into_response();
        }
        let profile = guard.profile;
        guard
            .billing
            .select_route(&RouteRequest {
                virtual_key_id: bearer_key,
                session_id,
                profile,
                required_capabilities: ModelCapabilities {
                    audio_transcription: true,
                    ..ModelCapabilities::default()
                },
                now_epoch_secs: now_epoch_secs(),
            })
            .ok()
            .map(|sel| {
                let loc = guard
                    .billing
                    .get_member(&sel.selected_member_id)
                    .map(|m| m.location)
                    .unwrap_or(ComputeLocation::LanHomelab);
                let ep = guard.member_endpoints.get(&sel.selected_member_id).cloned();
                (sel, loc, ep)
            })
    };

    if let Some((selection, target_location, Some(base_str))) = selected_opt
        && let Ok(tts_url) = reqwest::Url::parse(&base_str).and_then(|u| u.join("audio/speech"))
    {
        let target_is_cloud = !target_location.is_user_owned_infrastructure();
        let client = if target_is_cloud {
            &svc.cloud_http
        } else {
            &svc.direct_http
        };
        if let Ok(resp) = client
            .post(tts_url)
            .timeout(Duration::from_secs(45))
            .json(&body)
            .send()
            .await
            && resp.status().is_success()
            && let Ok(audio_bytes) = resp.bytes().await
        {
            let est_tok = ((input_text.len() as u64) / 3).max(16);
            let mut guard = svc.inner.lock().await;
            let _ = guard.billing.record_usage_attributed(
                &selection.selected_member_id,
                bearer_key,
                parent_run_id,
                session_id,
                est_tok,
                0,
                1,
                0,
                selection.replay_trace.clone(),
                now_epoch_secs(),
            );
            let _ = svc.store.save_savings_ledger(guard.billing.ledger());
            drop(guard);
            let mut res = (StatusCode::OK, audio_bytes.to_vec()).into_response();
            res.headers_mut()
                .insert(header::CONTENT_TYPE, HeaderValue::from_static("audio/wav"));
            return attach_route_headers(res, &selection);
        }
    }

    // Local valid 8kHz mono 16-bit PCM RIFF WAV frame fallback (320 samples = 40ms)
    let wav_bytes = synthesize_minimal_pcm_wav(input_text.as_bytes());
    let mut res = (StatusCode::OK, wav_bytes).into_response();
    res.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("audio/wav"));
    res
}

async fn handle_openai_audio_transcriptions(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    headers: HeaderMap,
    raw_body: axum::body::Bytes,
) -> Response {
    let bearer_key = extract_virtual_key(&headers);
    let session_id = headers
        .get("x-mocon-session-id")
        .and_then(|v| v.to_str().ok());
    let parent_run_id = extract_parent_run_id(&headers);

    if raw_body.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": { "message": "empty audio transcription payload" } })),
        )
            .into_response();
    }

    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/octet-stream")
        .to_owned();

    let selected_opt = {
        let mut guard = svc.inner.lock().await;
        if let Err((code, msg)) = check_virtual_key_gate(&guard, bearer_key) {
            return (code, Json(json!({ "error": { "message": msg } }))).into_response();
        }
        let profile = guard.profile;
        guard
            .billing
            .select_route(&RouteRequest {
                virtual_key_id: bearer_key,
                session_id,
                profile,
                required_capabilities: ModelCapabilities {
                    audio_transcription: true,
                    ..ModelCapabilities::default()
                },
                now_epoch_secs: now_epoch_secs(),
            })
            .ok()
            .map(|sel| {
                let loc = guard
                    .billing
                    .get_member(&sel.selected_member_id)
                    .map(|m| m.location)
                    .unwrap_or(ComputeLocation::LanHomelab);
                let ep = guard.member_endpoints.get(&sel.selected_member_id).cloned();
                (sel, loc, ep)
            })
    };

    if let Some((selection, target_location, Some(base_str))) = selected_opt
        && let Ok(asr_url) = reqwest::Url::parse(&base_str).and_then(|u| u.join("audio/transcriptions"))
    {
        let target_is_cloud = !target_location.is_user_owned_infrastructure();
        let client = if target_is_cloud {
            &svc.cloud_http
        } else {
            &svc.direct_http
        };
        if let Ok(resp) = client
            .post(asr_url)
            .header(header::CONTENT_TYPE, &content_type)
            .timeout(Duration::from_secs(60))
            .body(raw_body.to_vec())
            .send()
            .await
            && resp.status().is_success()
            && let Ok(upstream_json) = resp.json::<Value>().await
        {
            let est_tok = ((raw_body.len() as u64) / 32).max(32);
            let mut guard = svc.inner.lock().await;
            let _ = guard.billing.record_usage_attributed(
                &selection.selected_member_id,
                bearer_key,
                parent_run_id,
                session_id,
                est_tok,
                0,
                1,
                0,
                selection.replay_trace.clone(),
                now_epoch_secs(),
            );
            let _ = svc.store.save_savings_ledger(guard.billing.ledger());
            drop(guard);
            return attach_route_headers((StatusCode::OK, Json(upstream_json)).into_response(), &selection);
        }
    }

    let hint = serde_json::from_slice::<Value>(&raw_body)
        .ok()
        .and_then(|v| {
            v.get("prompt")
                .or_else(|| v.get("transcript_hint"))
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .unwrap_or_else(|| format!("[local-asr {} bytes]", raw_body.len()));
    (
        StatusCode::OK,
        Json(json!({
            "task": "transcribe",
            "model": "mocon-local-asr-fallback",
            "text": hint,
        })),
    )
        .into_response()
}

fn synthesize_minimal_pcm_wav(seed: &[u8]) -> Vec<u8> {
    let sample_rate: u32 = 8_000;
    let num_samples: usize = 320;
    let data_bytes = (num_samples * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM = 1
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes()); // block align
    wav.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    let freq_step = (seed.first().copied().unwrap_or(8) as i32 % 16) + 8;
    for i in 0..num_samples {
        let phase = ((i as i32 * freq_step) & 0x3f) - 32;
        let sample: i16 = (phase * 180) as i16;
        wav.extend_from_slice(&sample.to_le_bytes());
    }
    wav
}

async fn handle_custom_protocol_proxy(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    AxumPath(protocol_id): AxumPath<String>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let decl_adapter = svc.custom_protocols.lock().await.get(&protocol_id).cloned();
    let wasm_adapter = if decl_adapter.is_none() {
        svc.wasm_protocols.lock().await.get(&protocol_id).cloned()
    } else {
        None
    };
    if decl_adapter.is_none() && wasm_adapter.is_none() {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": format!("unknown custom ProviderProtocolSlot '{protocol_id}'") })),
        )
            .into_response();
    }
    let openai_req = match if let Some(ref a) = decl_adapter {
        a.translate_request(&body)
    } else {
        wasm_adapter.as_ref().unwrap().translate_request(&body)
    } {
        Ok(r) => r,
        Err(e) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": e.to_string() })),
            )
                .into_response();
        }
    };
    let bearer_key = extract_virtual_key(&headers);
    let session_id = headers
        .get("x-mocon-session-id")
        .and_then(|v| v.to_str().ok());
    let parent_run_id = extract_parent_run_id(&headers);

    match svc
        .execute_routed_chat(bearer_key, session_id, parent_run_id, openai_req)
        .await
    {
        Ok((status, chat_resp, sel)) => match if let Some(ref a) = decl_adapter {
            a.translate_response(&chat_resp)
        } else {
            wasm_adapter.as_ref().unwrap().translate_response(&chat_resp)
        } {
            Ok(translated) => attach_route_headers((status, Json(translated)).into_response(), &sel),
            Err(e) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": e.to_string() })),
            )
                .into_response(),
        },
        Err((code, msg)) => (code, Json(json!({ "error": msg }))).into_response(),
    }
}

async fn handle_hitl_webhook_callback(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    headers: HeaderMap,
    raw_bytes: axum::body::Bytes,
) -> Response {
    let parsed: Value = match serde_json::from_slice(&raw_bytes) {
        Ok(v) => v,
        Err(e) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": format!("invalid JSON callback body: {e}") })),
            )
                .into_response();
        }
    };
    let channel_id = headers
        .get("x-mocon-hitl-channel")
        .and_then(|v| v.to_str().ok())
        .or_else(|| parsed.get("channel_id").and_then(Value::as_str))
        .unwrap_or_default();
    let signature = headers
        .get("x-mocon-hitl-signature")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();

    let Some(channel) = svc.hitl_webhooks.get_channel(channel_id) else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "unknown HITL webhook channel_id" })),
        )
            .into_response();
    };
    if !verify_hitl_payload_hmac(&channel.shared_secret, &raw_bytes, signature) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "invalid HMAC-SHA256 signature on HITL callback" })),
        )
            .into_response();
    }

    if let Some(approval_id) = parsed.get("approval_id").and_then(Value::as_u64) {
        let approve = parsed
            .get("approve")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let actor = parsed
            .get("actor")
            .and_then(Value::as_str)
            .unwrap_or("owner");
        if let Err(e) = svc
            .team_rbac
            .authorize(actor, RbacAction::ApproveHighRiskHitl, None)
        {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({ "error": e.to_string() })),
            )
                .into_response();
        }
        return match svc.approvals.decide(approval_id, approve, actor) {
            Ok(item) => {
                let _ = svc.store.append_audit(
                    "hitl-webhook-callback",
                    &channel.channel_id,
                    &format!("Signed webhook '{}' decided approval #{approval_id} -> {:?}", channel.channel_id, item.status),
                    &serde_json::to_value(&item).unwrap_or(Value::Null),
                );
                let _ = svc.events_tx.send(json!({
                    "type": "hitl_callback_decided",
                    "channel_id": channel.channel_id,
                    "approval_id": approval_id,
                    "status": item.status,
                    "ts": now_epoch_secs(),
                }));
                (StatusCode::OK, Json(json!({ "approval": item }))).into_response()
            }
            Err(e) => (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": e.to_string() })),
            )
                .into_response(),
        };
    }

    if let Some(run_id) = parsed.get("run_id").and_then(Value::as_str) {
        let response_val = parsed
            .get("response")
            .cloned()
            .unwrap_or_else(|| json!({ "approved_via_webhook": channel.channel_id }));
        let resume_on = parsed
            .get("resuming_device_id")
            .and_then(Value::as_str)
            .unwrap_or("dev-hub-local");

        let resumed_res = {
            let mut guard = svc.inner.lock().await;
            let state = &mut *guard;
            match state.device_graph.get_device(resume_on).cloned() {
                Some(dev) => {
                    state
                        .harness
                        .resume_from_human(run_id, &dev, response_val, now_epoch_secs())
                }
                None => Err(anyhow::anyhow!("unknown resume target '{resume_on}'")),
            }
        };
        return match resumed_res {
            Ok(run) => {
                let _ = svc
                    .store
                    .save_bucket_entity("portable_runs", &run.run_id, &run);
                let _ = svc.store.append_audit(
                    "hitl-webhook-callback",
                    &channel.channel_id,
                    &format!("Signed webhook '{}' resumed HITL run {run_id}", channel.channel_id),
                    &json!({ "run_id": run.run_id, "epoch": run.epoch }),
                );
                (StatusCode::OK, Json(json!({ "run": run }))).into_response()
            }
            Err(e) => (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": e.to_string() })),
            )
                .into_response(),
        };
    }

    (
        StatusCode::BAD_REQUEST,
        Json(json!({ "error": "expected 'approval_id' or 'run_id' in signed HITL callback" })),
    )
        .into_response()
}

async fn authenticate_paired_device(
    svc: &DaemonService,
    headers: &HeaderMap,
) -> std::result::Result<PairedDevice, Response> {
    let Some(token) = extract_raw_bearer(headers, "x-mocon-device-token") else {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "missing paired device bearer token" })),
        )
            .into_response());
    };
    let mut guard = svc.inner.lock().await;
    match guard
        .device_graph
        .authenticate_device(token, now_epoch_secs())
        .cloned()
    {
        Some(dev) => Ok(dev),
        None => Err((
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "invalid or revoked paired device token" })),
        )
            .into_response()),
    }
}

async fn handle_relay_send(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    headers: HeaderMap,
    Json(mut env): Json<EncryptedRelayEnvelope>,
) -> Response {
    let sender = match authenticate_paired_device(&svc, &headers).await {
        Ok(d) => d,
        Err(resp) => return resp,
    };
    env.sender_device_id = sender.device_id;
    env.created_epoch_secs = now_epoch_secs();

    let mut guard = svc.inner.lock().await;
    match guard.device_graph.enqueue_encrypted_envelope(env) {
        Ok(queued) => (StatusCode::OK, Json(queued)).into_response(),
        Err(err) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn handle_relay_poll(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    AxumPath(device_id): AxumPath<String>,
    headers: HeaderMap,
) -> Response {
    let authed = match authenticate_paired_device(&svc, &headers).await {
        Ok(d) => d,
        Err(resp) => return resp,
    };
    if authed.device_id != device_id {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "cannot poll another device's encrypted relay mailbox" })),
        )
            .into_response();
    }
    let envelopes = svc
        .inner
        .lock()
        .await
        .device_graph
        .drain_relay_mailbox(&device_id);
    (StatusCode::OK, Json(json!({ "envelopes": envelopes }))).into_response()
}

async fn handle_dark_tunnel_ws_upgrade(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    req: axum::extract::Request,
) -> Response {
    let is_ws_upgrade = req
        .headers()
        .get(header::UPGRADE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.eq_ignore_ascii_case("websocket"));
    let Some(sec_key) = req
        .headers()
        .get("sec-websocket-key")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
    else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "missing Sec-WebSocket-Key header for Dark Hub upgrade" })),
        )
            .into_response();
    };
    if !is_ws_upgrade {
        return (
            StatusCode::UPGRADE_REQUIRED,
            Json(json!({ "error": "expected Upgrade: websocket header" })),
        )
            .into_response();
    }

    let accept_key =
        tokio_tungstenite::tungstenite::handshake::derive_accept_key(sec_key.as_bytes());
    let edge_base = svc.gateway_url.clone();
    let edge_hub = svc.dark_edge_hub.clone();

    tokio::spawn(async move {
        if let Ok(upgraded) = hyper::upgrade::on(req).await {
            let ws = tokio_tungstenite::WebSocketStream::from_raw_socket(
                hyper_util::rt::TokioIo::new(upgraded),
                tokio_tungstenite::tungstenite::protocol::Role::Server,
                None,
            )
            .await;
            let _ = edge_hub.accept_stream(ws, edge_base).await;
        }
    });

    Response::builder()
        .status(StatusCode::SWITCHING_PROTOCOLS)
        .header(header::UPGRADE, HeaderValue::from_static("websocket"))
        .header(header::CONNECTION, HeaderValue::from_static("Upgrade"))
        .header("Sec-WebSocket-Accept", accept_key)
        .body(axum::body::Body::empty())
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

async fn handle_pair_hello(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
) -> Response {
    (
        StatusCode::OK,
        Json(json!({
            "accountless": true,
            "hub_cert_fingerprint": svc.hub_identity.sha256_fingerprint,
            "pairing_modes": ["local-bootstrap-0600", "short-code-6digit-sas", "relay-rendezvous-6digit", "peer-knock-1tap", "qr-fallback"]
        })),
    )
        .into_response()
}

async fn handle_pair_knock_submit(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    Json(req): Json<KnockJoinRequest>,
) -> Response {
    let eps = svc.discover_advertised_endpoints().await;
    let fp = svc.hub_identity.sha256_fingerprint.clone();
    let res = svc.inner.lock().await.device_graph.submit_knock_request(
        "home-cluster",
        fp,
        eps,
        req,
        now_epoch_secs(),
        300,
    );
    match res {
        Ok(ticket) => {
            let _ = svc.events_tx.send(json!({
                "type": "device_knock_pending",
                "knock_id": ticket.knock_id,
                "visual_phrase": ticket.visual_phrase,
                "ts": now_epoch_secs(),
            }));
            (StatusCode::OK, Json(ticket)).into_response()
        }
        Err(err) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn handle_pair_knock_poll(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    AxumPath(knock_id): AxumPath<String>,
) -> Response {
    let res = svc
        .inner
        .lock()
        .await
        .device_graph
        .poll_knock_status(&knock_id, now_epoch_secs());
    match res {
        Ok(status) => (StatusCode::OK, Json(status)).into_response(),
        Err(err) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn handle_workspace_upload_init(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let dev = match authenticate_paired_device(&svc, &headers).await {
        Ok(d) => d,
        Err(resp) => return resp,
    };
    let Some(upload_id) = body.get("upload_id").and_then(Value::as_str) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "missing 'upload_id'" })),
        )
            .into_response();
    };
    let Some(file_name) = body.get("file_name").and_then(Value::as_str) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "missing 'file_name'" })),
        )
            .into_response();
    };
    let mime_type = body
        .get("mime_type")
        .and_then(Value::as_str)
        .unwrap_or("application/octet-stream");
    let total_bytes = body.get("total_bytes").and_then(Value::as_u64).unwrap_or(0) as usize;
    let Some(expected_sha256) = body.get("expected_sha256").and_then(Value::as_str) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "missing 'expected_sha256'" })),
        )
            .into_response();
    };
    let run_id = body.get("run_id").and_then(Value::as_str);

    match svc.store.init_chunked_upload(
        upload_id,
        file_name,
        mime_type,
        total_bytes,
        expected_sha256,
        &dev.device_id,
        run_id,
    ) {
        Ok(prog) => (StatusCode::OK, Json(prog)).into_response(),
        Err(err) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn handle_workspace_upload_chunk(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    AxumPath(upload_id): AxumPath<String>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    if let Err(resp) = authenticate_paired_device(&svc, &headers).await {
        return resp;
    }
    let offset = body.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
    let Some(chunk_b64) = body.get("chunk_b64").and_then(Value::as_str) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "missing 'chunk_b64'" })),
        )
            .into_response();
    };
    let Ok(chunk_bytes) = URL_SAFE_NO_PAD.decode(chunk_b64.trim_end_matches('=')) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "invalid base64url 'chunk_b64'" })),
        )
            .into_response();
    };
    match svc.store.append_upload_chunk(&upload_id, offset, &chunk_bytes) {
        Ok(prog) => (StatusCode::OK, Json(prog)).into_response(),
        Err(err) => (
            StatusCode::CONFLICT,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn handle_workspace_upload_complete(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    AxumPath(upload_id): AxumPath<String>,
    headers: HeaderMap,
) -> Response {
    let dev = match authenticate_paired_device(&svc, &headers).await {
        Ok(d) => d,
        Err(resp) => return resp,
    };
    match svc.store.finalize_chunked_upload(&upload_id) {
        Ok(meta) => {
            let _ = svc.store.append_audit(
                "workspace-cas-sync",
                &dev.device_id,
                &format!(
                    "Committed SHA-256 verified workspace blob '{}' ({} bytes)",
                    meta.file_name, meta.size_bytes
                ),
                &serde_json::to_value(&meta).unwrap_or(Value::Null),
            );
            (StatusCode::OK, Json(meta)).into_response()
        }
        Err(err) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn handle_workspace_blobs_list(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    AxumQuery(q): AxumQuery<BTreeMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authenticate_paired_device(&svc, &headers).await {
        return resp;
    }
    let run_id = q.get("run_id").map(String::as_str);
    match svc.store.list_workspace_blobs(run_id) {
        Ok(list) => (StatusCode::OK, Json(json!({ "blobs": list }))).into_response(),
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn handle_workspace_blob_download(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    AxumPath(sha256): AxumPath<String>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authenticate_paired_device(&svc, &headers).await {
        return resp;
    }
    match svc.store.load_workspace_blob(&sha256) {
        Ok(Some((meta, bytes))) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, meta.mime_type)
            .header("x-mocon-blob-sha256", meta.sha256)
            .body(axum::body::Body::from(bytes))
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "workspace CAS blob not found" })),
        )
            .into_response(),
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn handle_pair_short_code(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    Json(req): Json<ShortCodePairRequest>,
) -> Response {
    let Ok(params) = serde_json::to_value(&req) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "invalid ShortCodePairRequest" })),
        )
            .into_response();
    };
    match svc
        .dispatch_rpc("fabric.pair.complete_short_code", params)
        .await
    {
        Ok(sealed) => {
            let _ = svc.events_tx.send(json!({
                "type": "device_paired_short_code",
                "ts": now_epoch_secs(),
            }));
            (StatusCode::OK, Json(sealed)).into_response()
        }
        Err(err) => (
            StatusCode::FORBIDDEN,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn handle_dark_tunnel_rendezvous_pair(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    Json(req): Json<ShortCodePairRequest>,
) -> Response {
    match svc
        .dark_edge_hub
        .forward_rendezvous_pair(req, Duration::from_secs(15))
        .await
    {
        Ok(sealed) => (StatusCode::OK, Json(sealed)).into_response(),
        Err(err) => {
            let msg = err.to_string();
            let code = if msg.contains("not found on Edge Relay") {
                StatusCode::NOT_FOUND
            } else {
                StatusCode::FORBIDDEN
            };
            (code, Json(json!({ "error": msg }))).into_response()
        }
    }
}

async fn handle_dark_tunnel_forward_e2ee(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    AxumPath(cluster_id): AxumPath<String>,
    Json(envelope): Json<EncryptedRelayEnvelope>,
) -> Response {
    match svc
        .dark_edge_hub
        .forward_e2ee(&cluster_id, envelope, Duration::from_secs(30))
        .await
    {
        Ok(resp_env) => (StatusCode::OK, Json(resp_env)).into_response(),
        Err(err) => {
            let msg = err.to_string();
            let code = if msg.contains("no active outbound tunnel") {
                StatusCode::BAD_GATEWAY
            } else {
                StatusCode::BAD_REQUEST
            };
            (code, Json(json!({ "error": msg }))).into_response()
        }
    }
}

async fn handle_dark_tunnel_forward_rpc(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    AxumPath(cluster_id): AxumPath<String>,
    headers: HeaderMap,
    Json(rpc_req): Json<JsonRpcRequest>,
) -> Response {
    let bearer = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .map(str::trim)
        .unwrap_or("");
    if bearer.is_empty() || !svc.dark_edge_hub.verify_cluster_bearer(&cluster_id, bearer) {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "invalid or missing Dark Hub cluster tunnel bearer secret" })),
        )
            .into_response();
    }

    match svc
        .dark_edge_hub
        .forward_rpc(&cluster_id, rpc_req, Duration::from_secs(30))
        .await
    {
        Ok(resp) => (StatusCode::OK, Json(resp)).into_response(),
        Err(err) => (
            StatusCode::BAD_GATEWAY,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn handle_root_endpoint_status(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    AxumPath(endpoint_id): AxumPath<String>,
) -> Response {
    if !mocon_fabric::is_canonical_endpoint_id_base58(&endpoint_id) {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "route not found" })),
        )
            .into_response();
    }
    let tunnel_online = svc.dark_edge_hub.is_cluster_online(&endpoint_id);
    let is_local_hub = svc
        .load_or_init_hub_public_endpoint()
        .ok()
        .is_some_and(|ep| ep.endpoint_id_base58 == endpoint_id);
    if !tunnel_online && !is_local_hub {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "endpoint not found or rotated" })),
        )
            .into_response();
    }
    (
        StatusCode::OK,
        Json(json!({
            "endpoint_id": endpoint_id,
            "online": true,
            "mode": if tunnel_online { "outbound-relay-multiplex" } else { "local-hub-direct" },
            "zero_inbound_ports": true,
            "routes": {
                "e2ee": format!("/{endpoint_id}/e2ee"),
                "rpc": format!("/{endpoint_id}/rpc"),
                "pair": format!("/{endpoint_id}/pair"),
            }
        })),
    )
        .into_response()
}

async fn handle_root_endpoint_sub_get(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    AxumPath((endpoint_id, subseg)): AxumPath<(String, String)>,
    AxumQuery(q): AxumQuery<BTreeMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    if !mocon_fabric::is_canonical_endpoint_id_base58(&endpoint_id)
        || !mocon_fabric::is_canonical_share_id_base58(&subseg)
    {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "route not found" })),
        )
            .into_response();
    }
    if q.contains_key("p") || q.contains_key("password") {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "error": "share password must remain strictly in #p= URL fragment, never in HTTP query string"
            })),
        )
            .into_response();
    }

    let offset = q
        .get("offset")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(0);
    let max_bytes = q
        .get("max_bytes")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(262_144);
    let pw = headers
        .get("x-agentex-share-password")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);

    let read_params = json!({
        "share_id": subseg,
        "password": pw,
        "offset": offset,
        "max_bytes": max_bytes,
    });

    if svc.dark_edge_hub.is_cluster_online(&endpoint_id) {
        let rpc_req = JsonRpcRequest {
            jsonrpc: "2.0".to_owned(),
            id: json!("root-share-read"),
            method: "agentex.distribute.read_range".to_owned(),
            params: Some(read_params),
        };
        return match svc
            .dark_edge_hub
            .forward_rpc(&endpoint_id, rpc_req, Duration::from_secs(30))
            .await
        {
            Ok(resp) => {
                if let Some(res) = resp.result {
                    (StatusCode::OK, Json(res)).into_response()
                } else {
                    let msg = resp
                        .error
                        .map(|e| e.message)
                        .unwrap_or_else(|| "share access denied".to_owned());
                    let code = if msg.contains("password") {
                        StatusCode::UNAUTHORIZED
                    } else {
                        StatusCode::NOT_FOUND
                    };
                    (code, Json(json!({ "error": msg }))).into_response()
                }
            }
            Err(err) => (
                StatusCode::BAD_GATEWAY,
                Json(json!({ "error": err.to_string() })),
            )
                .into_response(),
        };
    }

    let is_local_hub = svc
        .load_or_init_hub_public_endpoint()
        .ok()
        .is_some_and(|ep| ep.endpoint_id_base58 == endpoint_id);
    if !is_local_hub {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "endpoint not found or rotated" })),
        )
            .into_response();
    }

    match svc.read_distribution_share_range(read_params) {
        Ok(val) => (StatusCode::OK, Json(val)).into_response(),
        Err(err) => {
            let msg = err.to_string();
            let code = if msg.contains("password") {
                StatusCode::UNAUTHORIZED
            } else {
                StatusCode::NOT_FOUND
            };
            (code, Json(json!({ "error": msg }))).into_response()
        }
    }
}

async fn handle_root_endpoint_sub_post(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    AxumPath((endpoint_id, subseg)): AxumPath<(String, String)>,
    headers: HeaderMap,
    body_bytes: axum::body::Bytes,
) -> Response {
    if !mocon_fabric::is_canonical_endpoint_id_base58(&endpoint_id) {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "route not found" })),
        )
            .into_response();
    }

    match subseg.as_str() {
        "e2ee" => {
            let Ok(envelope) = serde_json::from_slice::<EncryptedRelayEnvelope>(&body_bytes) else {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": "invalid EncryptedRelayEnvelope JSON" })),
                )
                    .into_response();
            };
            match svc
                .dark_edge_hub
                .forward_e2ee(&endpoint_id, envelope, Duration::from_secs(30))
                .await
            {
                Ok(resp_env) => (StatusCode::OK, Json(resp_env)).into_response(),
                Err(err) => {
                    let msg = err.to_string();
                    let code = if msg.contains("no active outbound tunnel") {
                        StatusCode::NOT_FOUND
                    } else {
                        StatusCode::BAD_REQUEST
                    };
                    (code, Json(json!({ "error": msg }))).into_response()
                }
            }
        }
        "rpc" => {
            let bearer = headers
                .get(header::AUTHORIZATION)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.strip_prefix("Bearer "))
                .map(str::trim)
                .unwrap_or("");

            if svc.dark_edge_hub.is_cluster_online(&endpoint_id) {
                if bearer.is_empty() || !svc.dark_edge_hub.verify_cluster_bearer(&endpoint_id, bearer)
                {
                    return (
                        StatusCode::UNAUTHORIZED,
                        Json(json!({ "error": "invalid or missing edge bearer token" })),
                    )
                        .into_response();
                }
                let Ok(rpc_req) = serde_json::from_slice::<JsonRpcRequest>(&body_bytes) else {
                    return (
                        StatusCode::BAD_REQUEST,
                        Json(json!({ "error": "invalid JsonRpcRequest JSON" })),
                    )
                        .into_response();
                };
                return match svc
                    .dark_edge_hub
                    .forward_rpc(&endpoint_id, rpc_req, Duration::from_secs(30))
                    .await
                {
                    Ok(resp) => (StatusCode::OK, Json(resp)).into_response(),
                    Err(err) => (
                        StatusCode::BAD_GATEWAY,
                        Json(json!({ "error": err.to_string() })),
                    )
                        .into_response(),
                };
            }

            let Some(local_ep) = svc
                .load_or_init_hub_public_endpoint()
                .ok()
                .filter(|ep| ep.endpoint_id_base58 == endpoint_id)
            else {
                return (
                    StatusCode::NOT_FOUND,
                    Json(json!({ "error": "endpoint not found or rotated" })),
                )
                    .into_response();
            };
            if bearer.is_empty() || !local_ep.verify_edge_bearer(bearer) {
                return (
                    StatusCode::UNAUTHORIZED,
                    Json(json!({ "error": "invalid or missing edge bearer token" })),
                )
                    .into_response();
            }
            let Ok(rpc_req) = serde_json::from_slice::<JsonRpcRequest>(&body_bytes) else {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": "invalid JsonRpcRequest JSON" })),
                )
                    .into_response();
            };
            let resp = handle_rpc(axum::extract::State(svc), headers, Json(rpc_req)).await;
            (StatusCode::OK, resp).into_response()
        }
        "pair" => {
            let Ok(req) = serde_json::from_slice::<ShortCodePairRequest>(&body_bytes) else {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": "invalid ShortCodePairRequest JSON" })),
                )
                    .into_response();
            };
            if svc.dark_edge_hub.is_cluster_online(&endpoint_id) {
                return handle_dark_tunnel_rendezvous_pair(axum::extract::State(svc), Json(req))
                    .await;
            }
            let is_local_hub = svc
                .load_or_init_hub_public_endpoint()
                .ok()
                .is_some_and(|ep| ep.endpoint_id_base58 == endpoint_id);
            if !is_local_hub {
                return (
                    StatusCode::NOT_FOUND,
                    Json(json!({ "error": "endpoint not found or rotated" })),
                )
                    .into_response();
            }
            handle_pair_short_code(axum::extract::State(svc), Json(req)).await
        }
        _ => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "route not found" })),
        )
            .into_response(),
    }
}

async fn handle_webrtc_signal_send(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let sender = match authenticate_paired_device(&svc, &headers).await {
        Ok(d) => d,
        Err(resp) => return resp,
    };
    let Some(target_device_id) = body.get("target_device_id").and_then(Value::as_str) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "missing 'target_device_id'" })),
        )
            .into_response();
    };
    let Some(signal_kind) = body.get("signal_kind").and_then(Value::as_str) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "missing 'signal_kind'" })),
        )
            .into_response();
    };
    let msg = WebRtcSignalMessage {
        signal_id: String::new(),
        sender_device_id: sender.device_id,
        target_device_id: target_device_id.to_owned(),
        signal_kind: signal_kind.to_owned(),
        payload: body.get("payload").cloned().unwrap_or(Value::Null),
        created_epoch_secs: now_epoch_secs(),
    };
    let mut guard = svc.inner.lock().await;
    match guard.device_graph.enqueue_webrtc_signal(msg) {
        Ok(queued) => (StatusCode::OK, Json(queued)).into_response(),
        Err(err) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
    }
}

async fn handle_webrtc_signal_poll(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    AxumPath(device_id): AxumPath<String>,
    headers: HeaderMap,
) -> Response {
    let authed = match authenticate_paired_device(&svc, &headers).await {
        Ok(d) => d,
        Err(resp) => return resp,
    };
    if authed.device_id != device_id {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "cannot poll another device's WebRTC signaling queue" })),
        )
            .into_response();
    }
    let signals = svc
        .inner
        .lock()
        .await
        .device_graph
        .drain_webrtc_signals(&device_id);
    (StatusCode::OK, Json(json!({ "signals": signals }))).into_response()
}

async fn handle_mobile_inbox(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    headers: HeaderMap,
) -> Response {
    let dev = match authenticate_paired_device(&svc, &headers).await {
        Ok(d) => d,
        Err(resp) => return resp,
    };
    let pending_approvals = svc.approvals.list(true);
    let (runs, pending_device_knocks) = {
        let guard = svc.inner.lock().await;
        (
            guard.harness.list_runs(),
            guard.device_graph.list_pending_knocks(now_epoch_secs()),
        )
    };
    let capture_requests: Vec<Value> = runs
        .into_iter()
        .filter_map(|r| match &r.state {
            RunLifecycle::WaitingHuman {
                ticket:
                    HitlTicket::DeviceCapture {
                        target_device_id,
                        capture_modality,
                        prompt,
                    },
            } if target_device_id == &dev.device_id => Some(json!({
                "run_id": r.run_id,
                "title": r.title,
                "epoch": r.epoch,
                "capture_modality": capture_modality,
                "prompt": prompt,
            })),
            _ => None,
        })
        .collect();

    let budget_alerts = svc
        .store
        .load_bucket_entities::<Value>("budget_alerts")
        .unwrap_or_default();

    (
        StatusCode::OK,
        Json(json!({
            "device_id": dev.device_id,
            "pending_approvals": pending_approvals,
            "device_capture_tickets": capture_requests,
            "pending_device_knocks": pending_device_knocks,
            "budget_alerts": budget_alerts,
        })),
    )
        .into_response()
}

async fn handle_mobile_respond(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let dev = match authenticate_paired_device(&svc, &headers).await {
        Ok(d) => d,
        Err(resp) => return resp,
    };

    if let Some(approval_id) = body.get("approval_id").and_then(Value::as_u64) {
        let approve = body
            .get("approve")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        match svc.approvals.decide(approval_id, approve, "owner") {
            Ok(item) => {
                let _ = svc.store.append_audit(
                    "mobile-push-approval",
                    &dev.device_id,
                    &format!("Mobile device approved={approve} on #{}", item.id),
                    &serde_json::to_value(&item).unwrap_or(Value::Null),
                );
                return (StatusCode::OK, Json(json!({ "approval": item }))).into_response();
            }
            Err(e) => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": e.to_string() })),
                )
                    .into_response();
            }
        }
    }

    if let Some(run_id) = body.get("run_id").and_then(Value::as_str) {
        let capture_payload = body
            .get("capture_payload")
            .cloned()
            .unwrap_or_else(|| json!({ "captured_by": dev.device_id }));
        let resume_on = body
            .get("resume_on_device_id")
            .and_then(Value::as_str)
            .unwrap_or("dev-hub-local");

        let resumed_res = {
            let mut guard = svc.inner.lock().await;
            let state = &mut *guard;
            match state.device_graph.get_device(resume_on).cloned() {
                Some(target_dev) => state.harness.resume_from_human(
                    run_id,
                    &target_dev,
                    capture_payload,
                    now_epoch_secs(),
                ),
                None => Err(anyhow::anyhow!("unknown resume target '{resume_on}'")),
            }
        };
        return match resumed_res {
            Ok(run) => {
                let _ = svc
                    .store
                    .save_bucket_entity("portable_runs", &run.run_id, &run);
                (StatusCode::OK, Json(json!({ "run": run }))).into_response()
            }
            Err(e) => (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": e.to_string() })),
            )
                .into_response(),
        };
    }

    if let Some(knock_id) = body.get("knock_id").and_then(Value::as_str) {
        let approve = body
            .get("approve")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let res = svc.inner.lock().await.device_graph.decide_knock_request(
            knock_id,
            &dev.device_id,
            approve,
            DeviceRoutes::default(),
            now_epoch_secs(),
        );
        return match res {
            Ok(maybe_new_dev) => {
                if let Some(ref nd) = maybe_new_dev {
                    let _ = svc
                        .store
                        .save_bucket_entity("paired_devices", &nd.device_id, nd);
                    let _ = svc.store.append_audit(
                        "mobile-peer-knock-approval",
                        &dev.device_id,
                        &format!(
                            "Paired device '{}' 1-tap approved knock for '{}'",
                            dev.device_id, nd.display_name
                        ),
                        &json!({ "knock_id": knock_id, "new_device_id": nd.device_id }),
                    );
                }
                (
                    StatusCode::OK,
                    Json(json!({
                        "knock_id": knock_id,
                        "approved": approve,
                        "device": maybe_new_dev,
                    })),
                )
                    .into_response()
            }
            Err(e) => (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": e.to_string() })),
            )
                .into_response(),
        };
    }

    (
        StatusCode::BAD_REQUEST,
        Json(json!({ "error": "expected 'approval_id', 'run_id', or 'knock_id' in mobile response" })),
    )
        .into_response()
}

async fn handle_mobile_compute_register(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let dev = match authenticate_paired_device(&svc, &headers).await {
        Ok(d) => d,
        Err(resp) => return resp,
    };
    let Some(model_id) = body
        .get("model_id")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
    else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "missing 'model_id'" })),
        )
            .into_response();
    };
    let display_name = body
        .get("display_name")
        .and_then(Value::as_str)
        .or(Some(&dev.display_name));
    let context_window = body
        .get("context_window")
        .and_then(Value::as_u64)
        .unwrap_or(16_384) as u32;
    let vision = body
        .get("vision")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    match svc
        .register_mobile_edge_compute(&dev.device_id, display_name, model_id, context_window, vision)
        .await
    {
        Ok(desc) => (StatusCode::OK, Json(desc)).into_response(),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn handle_mobile_compute_poll(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    headers: HeaderMap,
) -> Response {
    let dev = match authenticate_paired_device(&svc, &headers).await {
        Ok(d) => d,
        Err(resp) => return resp,
    };
    let jobs: Vec<MobileEdgeComputeJob> = svc
        .mobile_compute_broker
        .lock()
        .await
        .queues
        .remove(&dev.device_id)
        .map(IntoIterator::into_iter)
        .map(Iterator::collect)
        .unwrap_or_default();
    (StatusCode::OK, Json(json!({ "jobs": jobs }))).into_response()
}

async fn handle_mobile_compute_reply(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let dev = match authenticate_paired_device(&svc, &headers).await {
        Ok(d) => d,
        Err(resp) => return resp,
    };
    let Some(job_id) = body.get("job_id").and_then(Value::as_str) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "missing 'job_id'" })),
        )
            .into_response();
    };
    let waiter_opt = svc
        .mobile_compute_broker
        .lock()
        .await
        .waiters
        .remove(job_id);
    let Some(waiter) = waiter_opt else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": format!("unknown or expired job_id '{job_id}'") })),
        )
            .into_response();
    };
    if let Some(err_msg) = body.get("error").and_then(Value::as_str) {
        let _ = waiter.send(Err(err_msg.to_owned()));
        return (StatusCode::OK, Json(json!({ "delivered": true, "failed": true }))).into_response();
    }

    let openai_resp = if let Some(full) = body.get("openai_response") {
        full.clone()
    } else {
        let text = body
            .get("content")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let model = body
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or("mobile-on-device");
        let pt = body
            .get("prompt_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(32);
        let ct = body
            .get("completion_tokens")
            .and_then(Value::as_u64)
            .unwrap_or_else(|| ((text.len() / 4).max(1)) as u64);
        json!({
            "id": format!("chatcmpl-{job_id}"),
            "object": "chat.completion",
            "model": model,
            "choices": [{
                "index": 0,
                "message": { "role": "assistant", "content": text },
                "finish_reason": "stop"
            }],
            "usage": {
                "prompt_tokens": pt,
                "completion_tokens": ct,
                "total_tokens": pt + ct
            },
            "mocon_served_by_device": dev.device_id,
        })
    };
    let _ = waiter.send(Ok(openai_resp));
    (StatusCode::OK, Json(json!({ "delivered": true }))).into_response()
}

/// Runs `mocon-daemon` in MCP `stdio` Server mode (`mocon-daemon --mcp-server`),
/// exposing Mocon's private NAS Vault and Hybrid Memory tools to any MCP-compatible IDE or Agent!
pub async fn run_mcp_stdio_server(data_dir: PathBuf) -> Result<()> {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    let db_path = data_dir.join("byoc-control.sqlite3");
    let store = ByocStore::open(&db_path)?;
    let nas_rag = HomelabNasRagPlugin::new("homelab-vault");
    for doc in store.load_nas_documents(Some("homelab-vault"))? {
        let _ = nas_rag.upsert_document(doc.document_path, &doc.content);
    }
    let hybrid_mem = HybridMemoryPlugin::new();
    for m in store.load_bucket_entities::<MemoryEntry>("hybrid_memories")? {
        let _ = hybrid_mem.restore_entry(m);
    }

    let stdin = BufReader::new(tokio::io::stdin());
    let mut stdout = tokio::io::stdout();
    let mut lines = stdin.lines();

    while let Some(line) = lines.next_line().await? {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(raw_msg) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        let Some(req_id) = raw_msg.get("id").cloned() else {
            // Notification (e.g. `notifications/initialized`) requires no response
            continue;
        };
        let method = raw_msg
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let params = raw_msg.get("params").cloned().unwrap_or_else(|| json!({}));

        let result_res: Result<Value> = match method {
            "initialize" => Ok(json!({
                "protocolVersion": "2024-11-05",
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "mocon-byoc-mcp", "version": "0.1.0" }
            })),
            "tools/list" => Ok(json!({
                "tools": [
                    {
                        "name": "mocon_search_nas",
                        "description": "Search Mocon private Homelab NAS documents with SHA-256 line citations",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "query": { "type": "string" },
                                "limit": { "type": "integer" },
                                "collection": { "type": "string" }
                            },
                            "required": ["query"]
                        }
                    },
                    {
                        "name": "mocon_recall_memory",
                        "description": "Recall facts from Mocon hybrid BM25 + entity memory",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "query": { "type": "string" },
                                "limit": { "type": "integer" }
                            },
                            "required": ["query"]
                        }
                    }
                ]
            })),
            "tools/call" => {
                let t_name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
                let query = args.get("query").and_then(Value::as_str).unwrap_or("");
                let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(3) as usize;
                let text = match t_name {
                    "mocon_search_nas" => {
                        let hits = nas_rag.search(&RagQuery {
                            collection_id: "homelab-vault".to_owned(),
                            query: query.to_owned(),
                            top_k: limit,
                            privacy_strict: true,
                        })?;
                        serde_json::to_string(&json!({
                            "tool": "mocon_search_nas",
                            "query": query,
                            "limit": limit,
                            "collection": args.get("collection").and_then(Value::as_str).unwrap_or("homelab-vault"),
                            "hits": hits
                        }))?
                    }
                    "mocon_recall_memory" => {
                        let hits = hybrid_mem.recall(query, limit, now_epoch_secs())?;
                        serde_json::to_string(&hits)?
                    }
                    other => bail!("unknown MCP tool '{other}'"),
                };
                Ok(json!({
                    "content": [{ "type": "text", "text": text }]
                }))
            }
            other => bail!("unsupported MCP method '{other}'"),
        };

        let resp = match result_res {
            Ok(res) => JsonRpcResponse {
                jsonrpc: "2.0".to_owned(),
                id: req_id,
                result: Some(res),
                error: None,
            },
            Err(e) => JsonRpcResponse {
                jsonrpc: "2.0".to_owned(),
                id: req_id,
                result: None,
                error: Some(JsonRpcError {
                    code: -32601,
                    message: e.to_string(),
                    data: None,
                }),
            },
        };
        let mut out_line = serde_json::to_string(&resp)?;
        out_line.push('\n');
        stdout.write_all(out_line.as_bytes()).await?;
        stdout.flush().await?;
    }
    Ok(())
}

/// Reference Tier-2 Out-of-Process JSON-RPC 2.0 `QuotaAdapter` & Tool Daemon (`--demo-quota-rpc-plugin`).
pub async fn run_demo_quota_rpc_daemon() -> Result<()> {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    let stdin = BufReader::new(tokio::io::stdin());
    let mut stdout = tokio::io::stdout();
    let mut lines = stdin.lines();

    while let Some(line) = lines.next_line().await? {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let req: JsonRpcRequest = serde_json::from_str(trimmed)?;
        let params = req.params.unwrap_or_else(|| json!({}));
        let res: Result<Value> = match req.method.as_str() {
            "mocon.plugin.describe" => Ok(json!({
                "id": "rpc-coding-quota-probe",
                "title": "Out-of-Process Coding Plan Quota & Diagnostics Daemon",
                "version": "0.1.0",
                "permissions": ["net:egress:quota-api"],
                "capabilities": ["billing.quota-adapter.coding-plan"],
                "tools": [{
                    "name": "inspect_coding_plan_window",
                    "description": "Query live Coding Plan allowance window from isolated RPC child process",
                    "single_string_bridge": true,
                    "input_schema": {
                        "type": "object",
                        "properties": { "text": { "type": "string" } }
                    }
                }]
            })),
            "mocon.quota.poll" => Ok(json!({
                "member_id": params.get("member_id").and_then(Value::as_str).unwrap_or("coding-plan"),
                "used_units": 142,
                "limit_units": 500,
                "reset_at_epoch_secs": now_epoch_secs() + 7200,
                "healthy": true
            })),
            "mocon.tool.invoke" => {
                let text = params["arguments"]["text"]
                    .as_str()
                    .unwrap_or("default-window");
                Ok(Value::String(format!(
                    "RPC child daemon inspected '{text}': 358/500 units remaining"
                )))
            }
            other => bail!("unknown daemon RPC '{other}'"),
        };

        let resp = match res {
            Ok(v) => JsonRpcResponse {
                jsonrpc: "2.0".to_owned(),
                id: req.id,
                result: Some(v),
                error: None,
            },
            Err(e) => JsonRpcResponse {
                jsonrpc: "2.0".to_owned(),
                id: req.id,
                result: None,
                error: Some(JsonRpcError {
                    code: -32000,
                    message: e.to_string(),
                    data: None,
                }),
            },
        };
        let mut out_line = serde_json::to_string(&resp)?;
        out_line.push('\n');
        stdout.write_all(out_line.as_bytes()).await?;
        stdout.flush().await?;
    }
    Ok(())
}

/// Resolves default user data directory and home directory for `mocon-daemon`.
pub fn default_paths() -> Result<(PathBuf, PathBuf)> {
    let base = directories::BaseDirs::new().context("unable to resolve user home directory")?;
    let home = base.home_dir().to_path_buf();
    let data = base.data_local_dir().join("mocon-byoc");
    Ok((data, home))
}

/// Zero-Inbound-Port default entrypoint: binds `Agentex` AI Hub exclusively on OS-native local IPC
/// (`unix://<data_dir>/agentex.sock` with `0600` permissions on Unix, `\\.\pipe\agentex-hub` Named Pipe on Windows),
/// using pure outbound relay rendezvous + dynamic WebRTC hole-punching for cross-device Mocon sessions.
pub async fn bind_and_run_ipc(
    endpoint: IpcEndpoint,
    data_dir: PathBuf,
    home_dir: PathBuf,
) -> Result<()> {
    let db_path = data_dir.join("byoc-control.sqlite3");
    let store = ByocStore::open(&db_path)?;
    let ipc_uri = endpoint.to_uri();
    let svc = DaemonService::new(store, home_dir, ipc_uri.clone())?;
    println!(
        "Agentex AI Hub · Zero-Inbound-Port IPC Mode active on {}",
        endpoint.display_addr()
    );
    println!("  Local IPC URI     : {ipc_uri}");
    println!("  Inbound TCP Ports : NONE (0 ports open)");
    println!("  Cross-Device Mesh : Outbound Relay Rendezvous + Dynamic WebRTC P2P");
    println!(
        "  X.509 Hub Identity: {}",
        svc.hub_identity.sha256_fingerprint
    );
    svc.serve_ipc(&endpoint).await
}

/// Convenience helper binding `mocon-daemon` on `addr` (optional TCP mode for HTTP integration tests).
pub async fn bind_and_run(addr: SocketAddr, data_dir: PathBuf, home_dir: PathBuf) -> Result<()> {
    bind_and_run_with_options(addr, data_dir, home_dir, false).await
}

/// Binds `mocon-daemon` on `addr` in either plain HTTP mode (`enable_tls = false`) or native
/// ECDSA P-256 HTTPS mode (`enable_tls = true`, pinned to `HubTlsIdentity`).
pub async fn bind_and_run_with_options(
    addr: SocketAddr,
    data_dir: PathBuf,
    home_dir: PathBuf,
    enable_tls: bool,
) -> Result<()> {
    let db_path = data_dir.join("byoc-control.sqlite3");
    let store = ByocStore::open(&db_path)?;
    let resolve_gw = |scheme: &str, bound: SocketAddr| -> String {
        if bound.ip().is_unspecified() {
            let discovered = discover_local_and_mesh_interfaces(bound.port());
            let preferred = discovered
                .iter()
                .find(|e| e.kind == "lan-direct")
                .or_else(|| {
                    discovered
                        .iter()
                        .find(|e| !e.https_url.contains("://198.18.") && !e.https_url.contains("://198.19."))
                })
                .or_else(|| discovered.first());
            if let Some(first_lan) = preferred
                && let Ok(u) = reqwest::Url::parse(&first_lan.https_url)
                && let Some(host) = u.host_str()
            {
                return format!("{scheme}://{host}:{}", bound.port());
            }
            return format!("{scheme}://127.0.0.1:{}", bound.port());
        }
        format!("{scheme}://{bound}")
    };
    if enable_tls {
        let std_listener = std::net::TcpListener::bind(addr)
            .with_context(|| format!("failed to bind TLS mocon-daemon on {addr}"))?;
        std_listener.set_nonblocking(true)?;
        let bound = std_listener.local_addr()?;
        let gateway_url = resolve_gw("https", bound);
        let svc = DaemonService::new(store, home_dir, gateway_url.clone())?;
        println!("Agentex AI Hub · Home Center Server (HTTPS TLS) listening on {bound} ({gateway_url})");
        println!(
            "  X.509 Cert Pin: {}",
            svc.hub_identity.sha256_fingerprint
        );
        println!("  Agentex Hub UI: {gateway_url}/");
        println!("  Mocon Mobile  : {gateway_url}/mobile");
        println!("  Tray HUD      : {gateway_url}/hud");
        println!("  JSON-RPC 2.0  : {gateway_url}/rpc");
        svc.serve_tls(std_listener).await
    } else {
        let listener = TcpListener::bind(addr)
            .await
            .with_context(|| format!("failed to bind mocon-daemon on {addr}"))?;
        let bound = listener.local_addr()?;
        let gateway_url = resolve_gw("http", bound);
        println!("Agentex AI Hub · Home Center Server listening on {bound} ({gateway_url})");
        println!("  Agentex Hub UI: {gateway_url}/");
        println!("  Mocon Mobile  : {gateway_url}/mobile");
        println!("  Tray HUD      : {gateway_url}/hud");
        println!("  JSON-RPC 2.0  : {gateway_url}/rpc");

        let svc = DaemonService::new(store, home_dir, gateway_url)?;
        svc.serve(listener).await
    }
}

fn openai_chat_req_to_anthropic_messages(openai_req: &Value) -> Value {
    let model = openai_req
        .get("model")
        .and_then(Value::as_str)
        .unwrap_or("claude-sonnet-4-5");
    let max_tokens = openai_req
        .get("max_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(4096);
    let mut system_parts = Vec::new();
    let mut anth_msgs = Vec::new();
    if let Some(msgs) = openai_req.get("messages").and_then(Value::as_array) {
        for m in msgs {
            let role = m.get("role").and_then(Value::as_str).unwrap_or("user");
            let content = m.get("content").and_then(Value::as_str).unwrap_or("");
            if role == "system" {
                if !content.is_empty() {
                    system_parts.push(content.to_owned());
                }
            } else {
                let mapped_role = if role == "assistant" {
                    "assistant"
                } else {
                    "user"
                };
                anth_msgs.push(json!({ "role": mapped_role, "content": content }));
            }
        }
    }
    let mut out = json!({
        "model": model,
        "max_tokens": max_tokens,
        "messages": anth_msgs,
    });
    if !system_parts.is_empty() {
        out["system"] = Value::String(system_parts.join("\n"));
    }
    out
}

fn anthropic_messages_resp_to_openai_chat(anth_resp: &Value) -> Value {
    let model = anth_resp
        .get("model")
        .and_then(Value::as_str)
        .unwrap_or("claude-sonnet-4-5");
    let mut texts = Vec::new();
    if let Some(blocks) = anth_resp.get("content").and_then(Value::as_array) {
        for b in blocks {
            if let Some(t) = b.get("text").and_then(Value::as_str) {
                texts.push(t);
            }
        }
    }
    let prompt_tok = anth_resp["usage"]["input_tokens"].as_u64().unwrap_or(0);
    let comp_tok = anth_resp["usage"]["output_tokens"].as_u64().unwrap_or(0);
    json!({
        "id": anth_resp.get("id").and_then(Value::as_str).unwrap_or("chatcmpl-anthropic"),
        "object": "chat.completion",
        "model": model,
        "choices": [{
            "index": 0,
            "message": { "role": "assistant", "content": texts.join("\n") },
            "finish_reason": "stop"
        }],
        "usage": {
            "prompt_tokens": prompt_tok,
            "completion_tokens": comp_tok,
            "total_tokens": prompt_tok + comp_tok
        }
    })
}

fn openai_chat_req_to_responses(openai_req: &Value) -> Value {
    let model = openai_req
        .get("model")
        .and_then(Value::as_str)
        .unwrap_or("gpt-5-codex");
    let input = openai_req
        .get("messages")
        .cloned()
        .unwrap_or_else(|| json!([]));
    json!({
        "model": model,
        "input": input,
    })
}

fn openai_responses_resp_to_openai_chat(resp_json: &Value) -> Value {
    let model = resp_json
        .get("model")
        .and_then(Value::as_str)
        .unwrap_or("gpt-5-codex");
    let mut texts = Vec::new();
    if let Some(ot) = resp_json.get("output_text").and_then(Value::as_str)
        && !ot.is_empty()
    {
        texts.push(ot.to_owned());
    } else if let Some(items) = resp_json.get("output").and_then(Value::as_array) {
        for item in items {
            if let Some(parts) = item.get("content").and_then(Value::as_array) {
                for p in parts {
                    if let Some(t) = p.get("text").and_then(Value::as_str) {
                        texts.push(t.to_owned());
                    }
                }
            } else if let Some(t) = item.get("text").and_then(Value::as_str) {
                texts.push(t.to_owned());
            }
        }
    }
    let prompt_tok = resp_json["usage"]["input_tokens"].as_u64().unwrap_or(0);
    let comp_tok = resp_json["usage"]["output_tokens"].as_u64().unwrap_or(0);
    json!({
        "id": resp_json.get("id").and_then(Value::as_str).unwrap_or("chatcmpl-responses"),
        "object": "chat.completion",
        "model": model,
        "choices": [{
            "index": 0,
            "message": { "role": "assistant", "content": texts.join("\n") },
            "finish_reason": "stop"
        }],
        "usage": {
            "prompt_tokens": prompt_tok,
            "completion_tokens": comp_tok,
            "total_tokens": prompt_tok + comp_tok
        }
    })
}

type RpcSyncTx = tokio::sync::mpsc::UnboundedSender<(
    String,
    Option<Value>,
    std::sync::mpsc::SyncSender<Result<Value>>,
)>;

fn spawn_rpc_sync_bridge_worker(host: Arc<JsonRpcDaemonHost>) -> RpcSyncTx {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(
        String,
        Option<Value>,
        std::sync::mpsc::SyncSender<Result<Value>>,
    )>();
    tokio::spawn(async move {
        while let Some((method, params, reply_tx)) = rx.recv().await {
            let res = host.call(&method, params).await;
            let _ = reply_tx.send(res);
        }
    });
    tx
}

fn call_rpc_daemon_sync(tx: &RpcSyncTx, method: &str, params: Value) -> Result<Value> {
    let (reply_tx, reply_rx) = std::sync::mpsc::sync_channel(1);
    tx.send((method.to_owned(), Some(params), reply_tx))
        .map_err(|_| anyhow::anyhow!("Tier-2 JSON-RPC plugin worker channel closed"))?;
    let wait_timeout = Duration::from_secs(8);
    let is_mt = tokio::runtime::Handle::try_current()
        .is_ok_and(|h| h.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread);
    let recv_res = if is_mt {
        tokio::task::block_in_place(|| reply_rx.recv_timeout(wait_timeout))
    } else {
        reply_rx.recv_timeout(wait_timeout)
    };
    recv_res.context("Tier-2 JSON-RPC synchronous bridge timed out")?
}

struct RpcDaemonHookBridge {
    tx: RpcSyncTx,
}

impl HookInterceptor for RpcDaemonHookBridge {
    fn intercept(&self, point: HookPoint, payload: &Value) -> Result<HookDecision<Value>> {
        let val = call_rpc_daemon_sync(
            &self.tx,
            "mocon.hook.intercept",
            json!({
                "hook_point": point,
                "payload": payload,
            }),
        )?;
        if let Ok(parsed) = serde_json::from_value::<HookDecision<Value>>(val.clone()) {
            return Ok(parsed);
        }
        let kind = val
            .get("decision")
            .or_else(|| val.get("action"))
            .and_then(Value::as_str)
            .unwrap_or("continue");
        match kind {
            "allow" | "continue" => Ok(HookDecision::Continue),
            "deny" | "block" => Ok(HookDecision::Deny {
                reason: val
                    .get("reason")
                    .and_then(Value::as_str)
                    .unwrap_or("blocked by Tier-2 JSON-RPC hook")
                    .to_owned(),
            }),
            "modify" => Ok(HookDecision::Modify {
                payload: val.get("payload").cloned().unwrap_or(Value::Null),
            }),
            "require-approval" => Ok(HookDecision::RequireApproval {
                prompt: val
                    .get("prompt")
                    .and_then(Value::as_str)
                    .unwrap_or("Tier-2 JSON-RPC hook requested human approval")
                    .to_owned(),
                risk_level: RiskLevel::High,
            }),
            other => bail!("unknown Tier-2 JSON-RPC hook decision '{other}'"),
        }
    }
}

struct RpcDaemonOutcomeVerifier {
    id: String,
    tx: RpcSyncTx,
}

impl OutcomeVerifier for RpcDaemonOutcomeVerifier {
    fn verifier_id(&self) -> &str {
        &self.id
    }

    fn evaluate(
        &self,
        run: &PortableRun,
        candidate: Option<&DeliverableArtifact>,
    ) -> Result<OutcomeVerdict> {
        let val = call_rpc_daemon_sync(
            &self.tx,
            "mocon.verifier.evaluate",
            json!({
                "run_id": run.run_id,
                "artifact": candidate,
                "scoped_state": run.plugin_scoped_state,
            }),
        )?;
        if let Ok(parsed) = serde_json::from_value::<OutcomeVerdict>(val.clone()) {
            return Ok(parsed);
        }
        if val.get("passed").and_then(Value::as_bool) == Some(true) {
            return Ok(OutcomeVerdict::Passed {
                evidence_summary: val
                    .get("evidence_summary")
                    .and_then(Value::as_str)
                    .unwrap_or("Tier-2 JSON-RPC verifier passed")
                    .to_owned(),
            });
        }
        Ok(OutcomeVerdict::Repairable {
            failed_items: vec![
                val.get("reason")
                    .and_then(Value::as_str)
                    .unwrap_or("Tier-2 JSON-RPC verifier failed")
                    .to_owned(),
            ],
            failure_signature: val
                .get("failure_signature")
                .and_then(Value::as_str)
                .unwrap_or("rpc-verifier-failed")
                .to_owned(),
            suggested_next_step: val
                .get("suggested_next_step")
                .and_then(Value::as_str)
                .unwrap_or("Address Tier-2 verifier feedback and resubmit.")
                .to_owned(),
        })
    }
}

async fn connect_remote_rpc_plugin_stream(
    kernel: &Kernel,
    endpoint: &str,
    approved_permissions: Option<&BTreeSet<String>>,
    timeout: Duration,
) -> Result<JsonRpcDaemonHost> {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    if let Some(host_port) = endpoint.strip_prefix("tcp://") {
        let stream = tokio::net::TcpStream::connect(host_port)
            .await
            .with_context(|| format!("failed to connect TCP JSON-RPC plugin at '{endpoint}'"))?;
        let (r, w) = tokio::io::split(stream);
        return JsonRpcDaemonHost::attach_stream_and_mount(
            kernel,
            r,
            w,
            approved_permissions,
            timeout,
        )
        .await;
    }

    #[cfg(unix)]
    if let Some(sock_path) = endpoint.strip_prefix("unix://") {
        let stream = tokio::net::UnixStream::connect(sock_path)
            .await
            .with_context(|| format!("failed to connect UDS JSON-RPC plugin at '{endpoint}'"))?;
        let (r, w) = tokio::io::split(stream);
        return JsonRpcDaemonHost::attach_stream_and_mount(
            kernel,
            r,
            w,
            approved_permissions,
            timeout,
        )
        .await;
    }

    #[cfg(windows)]
    if endpoint.starts_with("pipe://") || endpoint.starts_with(r"\\.\pipe\") {
        let parsed = IpcEndpoint::parse(endpoint)?;
        if let IpcEndpoint::WindowsNamedPipe(pipe_name) = parsed {
            let stream = ipc_transport::open_windows_named_pipe_client(&pipe_name)
                .await
                .with_context(|| {
                    format!("failed to connect Windows Named Pipe JSON-RPC plugin at '{endpoint}'")
                })?;
            let (r, w) = tokio::io::split(stream);
            return JsonRpcDaemonHost::attach_stream_and_mount(
                kernel,
                r,
                w,
                approved_permissions,
                timeout,
            )
            .await;
        }
    }

    if endpoint.starts_with("ws://") {
        let parsed = url::Url::parse(endpoint).context("invalid ws:// plugin URL")?;
        let host = parsed
            .host_str()
            .context("missing host in ws:// plugin URL")?;
        let port = parsed.port_or_known_default().unwrap_or(80);
        let tcp = tokio::net::TcpStream::connect(format!("{host}:{port}"))
            .await
            .with_context(|| format!("failed to connect WebSocket TCP socket {host}:{port}"))?;
        let (ws_stream, _) = tokio_tungstenite::client_async(endpoint, tcp)
            .await
            .with_context(|| format!("WebSocket handshake failed for '{endpoint}'"))?;
        let (mut ws_sink, mut ws_source) = ws_stream.split();
        let (host_side, bridge_side) = tokio::io::duplex(64 * 1024);
        let (host_reader, host_writer) = tokio::io::split(host_side);
        let (bridge_reader, mut bridge_writer) = tokio::io::split(bridge_side);

        tokio::spawn(async move {
            let mut lines = BufReader::new(bridge_reader).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if ws_sink
                    .send(tokio_tungstenite::tungstenite::Message::Text(line.into()))
                    .await
                    .is_err()
                {
                    break;
                }
            }
        });
        tokio::spawn(async move {
            while let Some(Ok(msg)) = ws_source.next().await {
                let text_opt = match msg {
                    tokio_tungstenite::tungstenite::Message::Text(t) => Some(t.to_string()),
                    tokio_tungstenite::tungstenite::Message::Binary(b) => {
                        String::from_utf8(b.to_vec()).ok()
                    }
                    tokio_tungstenite::tungstenite::Message::Close(_) => break,
                    _ => None,
                };
                if let Some(mut txt) = text_opt {
                    if !txt.ends_with('\n') {
                        txt.push('\n');
                    }
                    if bridge_writer.write_all(txt.as_bytes()).await.is_err()
                        || bridge_writer.flush().await.is_err()
                    {
                        break;
                    }
                }
            }
        });

        return JsonRpcDaemonHost::attach_stream_and_mount(
            kernel,
            host_reader,
            host_writer,
            approved_permissions,
            timeout,
        )
        .await;
    }

    bail!("unsupported Tier-2 remote RPC plugin endpoint '{endpoint}' (expected ws://, tcp://, or unix://)")
}
