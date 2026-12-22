//! Zero-I/O wire protocol, unified capability descriptors, JSON-RPC 2.0 envelopes,
//! typed hook decisions, and verifiable RAG citation models for Mocon BYOC infrastructure.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Trust and deployment location of a compute node or model provider.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ComputeLocation {
    /// Loopback interface on the current host (`127.0.0.1` / `::1`).
    Loopback,
    /// User-owned LAN / Homelab / NAS / GPU workstation node.
    LanHomelab,
    /// User-owned remote cluster node connected over E2EE tunnel (e.g. office workstation).
    RemoteCluster,
    /// Pre-paid monthly/weekly cloud subscription pool (BYO-Subscription).
    CloudSubscription,
    /// Pay-per-token external cloud provider using user-supplied API key (BYOK).
    CloudByok,
}

impl ComputeLocation {
    /// Returns `true` when prompts and private RAG excerpts stay inside user-owned infrastructure.
    pub fn is_user_owned_infrastructure(self) -> bool {
        matches!(
            self,
            Self::Loopback | Self::LanHomelab | Self::RemoteCluster
        )
    }
}

/// Inference runtime or upstream API flavor detected for a compute node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EngineKind {
    Ollama,
    Vllm,
    LlamaCpp,
    LmStudio,
    Mlx,
    OpenAiCompatible,
    AnthropicMessages,
    Gemini,
    Custom(String),
}

/// Unified internal capability matrix independent of external wire protocol.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelCapabilities {
    pub chat: bool,
    pub streaming: bool,
    pub tool_calling: bool,
    /// Supports Mocon's single-string natural-language `tool-bridge` schema for small models.
    pub single_string_tool_bridge: bool,
    pub vision: bool,
    pub embedding: bool,
    pub rerank: bool,
    pub audio_transcription: bool,
    pub image_generation: bool,
    pub video_generation: bool,
    pub context_window: Option<u32>,
}

impl ModelCapabilities {
    /// Checks whether this model satisfies all required flags and minimum context window.
    pub fn satisfies(&self, required: &Self) -> bool {
        (!required.chat || self.chat)
            && (!required.streaming || self.streaming)
            && (!required.tool_calling || self.tool_calling)
            && (!required.single_string_tool_bridge || self.single_string_tool_bridge)
            && (!required.vision || self.vision)
            && (!required.embedding || self.embedding)
            && (!required.rerank || self.rerank)
            && (!required.audio_transcription || self.audio_transcription)
            && (!required.image_generation || self.image_generation)
            && (!required.video_generation || self.video_generation)
            && match (required.context_window, self.context_window) {
                (Some(req_ctx), Some(avail_ctx)) => avail_ctx >= req_ctx,
                (Some(_), None) => false,
                (None, _) => true,
            }
    }
}

/// Model entry discovered and verified on a BYOC compute node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredModel {
    pub id: String,
    pub parameter_size: Option<String>,
    pub quantization: Option<String>,
    pub capabilities: ModelCapabilities,
}

/// Optional hardware telemetry reported by Homelab / NAS / workstation nodes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HardwareTelemetry {
    pub accelerator: Option<String>,
    pub vram_total_mib: Option<u64>,
    pub vram_free_mib: Option<u64>,
    pub storage_healthy: Option<bool>,
}

/// Unified descriptor of a registered node in the user's Personal Compute Pool.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComputeNodeDescriptor {
    pub node_id: String,
    pub cluster_id: String,
    pub display_name: String,
    pub endpoint_url: String,
    pub engine: EngineKind,
    pub location: ComputeLocation,
    pub latency_ttft_ms: Option<u64>,
    #[serde(default)]
    pub throughput_tps: Option<f32>,
    #[serde(default)]
    pub protocol_diagnostic: Option<String>,
    pub hardware: HardwareTelemetry,
    pub models: Vec<DiscoveredModel>,
}

/// Dynamic capability descriptor replacing hardcoded workflow fields on execution leases.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DynamicCapabilityGrant {
    pub capability_id: String,
    pub provider_plugin_id: String,
    pub version: u32,
    pub metadata: BTreeMap<String, Value>,
}

/// High-level routing profile switchable from Menu-Bar Tray HUD, Web Console, or TUI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RoutingProfile {
    /// Blocks all cloud egress; schedules strictly across Loopback, LAN/Homelab, and RemoteCluster.
    PrivacyStrict,
    /// Default cost-optimal waterfall: Local Zero-Cost -> Expiring Subscription Pool -> BYOK Pay-per-token.
    #[default]
    SaverWaterfall,
    /// Distributes load across active subscriptions proportional to remaining time until quota reset.
    PaceBalanced,
    /// Prioritizes lowest measured TTFT latency across permitted nodes.
    LatencyRace,
    /// Prefers highest-capability frontier model while keeping retrieval/DLP local.
    MaxFrontier,
}

/// Risk classification used by `security/*` and `agent/pre-tool` approval hooks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RiskLevel {
    Low,
    Medium,
    High,
    Critical,
}

/// Typed outcome returned by DSH-style lifecycle hook interceptors.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum HookDecision<T> {
    /// Keep current payload unchanged and continue down the pipeline.
    Continue,
    /// Replace payload with modified version (e.g. DLP secret masking) and continue.
    Modify { payload: T },
    /// Immediately block execution with an auditable reason.
    Deny { reason: String },
    /// Pause run at checkpoint and request human approval on Desktop Tray / Mobile Push / Web Console.
    RequireApproval {
        prompt: String,
        risk_level: RiskLevel,
    },
}

/// Verifiable private RAG query contract for Homelab / NAS knowledge collections.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RagQuery {
    pub collection_id: String,
    pub query: String,
    pub top_k: usize,
    pub privacy_strict: bool,
}

/// Line-addressed, SHA-256 verifiable citation returned by private RAG plugins.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifiedCitation {
    pub collection_id: String,
    pub document_path: String,
    pub content_sha256: String,
    pub line_start: usize,
    pub line_end: usize,
    pub verbatim_excerpt: String,
    pub score_millis: u32,
}

/// Declarative UI slot contribution allowing plugins to extend Web Console & Tray HUD without GUI coupling.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiContribution {
    pub plugin_id: String,
    pub slot: String,
    pub title: String,
    pub schema: Value,
}

/// Standard JSON-RPC 2.0 request envelope for out-of-process DSH/MCP plugins and UI shells.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JsonRpcRequest {
    pub jsonrpc: String,
    pub id: Value,
    pub method: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

impl JsonRpcRequest {
    pub fn new(id: impl Into<Value>, method: impl Into<String>, params: Option<Value>) -> Self {
        Self {
            jsonrpc: "2.0".to_owned(),
            id: id.into(),
            method: method.into(),
            params,
        }
    }
}

/// Standard JSON-RPC 2.0 response envelope.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JsonRpcResponse {
    pub jsonrpc: String,
    pub id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<JsonRpcError>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JsonRpcError {
    pub code: i32,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}
