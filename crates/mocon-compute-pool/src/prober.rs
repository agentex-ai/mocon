//! 30-second zero-config compute node discovery & capability probing for Homelab / NAS / LAN GPUs.

use anyhow::{Context, Result, bail};
use mocon_protocol::{
    ComputeLocation, ComputeNodeDescriptor, DiscoveredModel, EngineKind, HardwareTelemetry,
    ModelCapabilities,
};
use reqwest::{Client, Url, header};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    net::IpAddr,
    time::{Duration, Instant},
};

/// Well-known Homelab inference ports scanned during LAN / host auto-discovery.
pub const DEFAULT_HOMELAB_PORTS: &[(u16, EngineKind)] = &[
    (11434, EngineKind::Ollama),
    (1234, EngineKind::LmStudio),
    (8000, EngineKind::Vllm),
    (8080, EngineKind::LlamaCpp),
];

/// Bounded timeout settings guaranteeing onboarding completes within 30 seconds.
#[derive(Clone, Debug)]
pub struct ProbeOptions {
    pub total_budget: Duration,
    pub per_request_timeout: Duration,
    pub cluster_id: String,
    pub display_name: Option<String>,
    pub bearer_token: Option<String>,
    pub verify_tool_calling: bool,
}

impl Default for ProbeOptions {
    fn default() -> Self {
        Self {
            total_budget: Duration::from_secs(30),
            per_request_timeout: Duration::from_secs(6),
            cluster_id: "homelab-default".to_owned(),
            display_name: None,
            bearer_token: None,
            verify_tool_calling: true,
        }
    }
}

/// Normalizes user-pasted URLs (e.g. stripping trailing `/chat/completions` or `/models`)
/// and classifies trust location (Loopback, LAN Homelab, Tailscale/RemoteCluster, or Cloud).
pub fn normalize_and_classify_endpoint(raw_url: &str) -> Result<(Url, ComputeLocation)> {
    let parsed = Url::parse(raw_url.trim()).context("invalid compute endpoint URL")?;
    if !matches!(parsed.scheme(), "http" | "https") {
        bail!("compute endpoint scheme must be http or https");
    }

    let location = classify_host_location(&parsed);

    let mut clean = parsed.clone();
    clean.set_query(None);
    clean.set_fragment(None);
    let trimmed_path = clean
        .path()
        .trim_end_matches('/')
        .trim_end_matches("/chat/completions")
        .trim_end_matches("/responses")
        .trim_end_matches("/messages")
        .trim_end_matches("/models");
    let normalized_path = if trimmed_path.is_empty() {
        "/".to_owned()
    } else {
        format!("{trimmed_path}/")
    };
    clean.set_path(&normalized_path);

    Ok((clean, location))
}

fn classify_host_location(url: &Url) -> ComputeLocation {
    let Some(host_str) = url.host_str() else {
        return ComputeLocation::CloudByok;
    };
    let bare = host_str.trim_start_matches('[').trim_end_matches(']');
    if bare.eq_ignore_ascii_case("localhost") {
        return ComputeLocation::Loopback;
    }
    if bare.ends_with(".local") || bare.ends_with(".lan") || bare.ends_with(".home.arpa") {
        return ComputeLocation::LanHomelab;
    }
    if bare.ends_with(".ts.net") {
        return ComputeLocation::RemoteCluster;
    }
    if let Ok(ip) = bare.parse::<IpAddr>() {
        if ip.is_loopback() {
            return ComputeLocation::Loopback;
        }
        return match ip {
            IpAddr::V4(v4) => {
                let octets = v4.octets();
                if v4.is_private() || v4.is_link_local() {
                    ComputeLocation::LanHomelab
                } else if octets[0] == 100 && (64..=127).contains(&octets[1]) {
                    // RFC 6598 CGNAT range used by Tailscale / ZeroTier / Headscale meshes
                    ComputeLocation::RemoteCluster
                } else {
                    ComputeLocation::CloudByok
                }
            }
            IpAddr::V6(v6) => {
                let seg0 = v6.segments()[0];
                if (seg0 & 0xfe00) == 0xfc00 || (seg0 & 0xffc0) == 0xfe80 {
                    ComputeLocation::LanHomelab
                } else {
                    ComputeLocation::CloudByok
                }
            }
        };
    }
    ComputeLocation::CloudByok
}

fn looks_like_embedding_model(model_id: &str) -> bool {
    let lower = model_id.to_ascii_lowercase();
    (lower.contains("embed") || lower.contains("bge-") || lower.starts_with("bge:"))
        && !lower.contains("rerank")
}

fn looks_like_rerank_model(model_id: &str) -> bool {
    let lower = model_id.to_ascii_lowercase();
    lower.contains("rerank")
}

fn looks_like_image_gen_model(model_id: &str) -> bool {
    let lower = model_id.to_ascii_lowercase();
    lower.contains("flux")
        || lower.contains("sdxl")
        || lower.contains("stable-diffusion")
        || lower.contains("dall-e")
        || lower.contains("imagen")
}

fn looks_like_audio_model(model_id: &str) -> bool {
    let lower = model_id.to_ascii_lowercase();
    lower.contains("whisper")
        || lower.contains("sensevoice")
        || lower.contains("paraformer")
        || lower.contains("cosyvoice")
        || lower.contains("kokoro")
        || lower.starts_with("tts-")
}

fn looks_like_vision_model(model_id: &str) -> bool {
    let lower = model_id.to_ascii_lowercase();
    lower.contains("-vl")
        || lower.contains("vision")
        || lower.contains("omni")
        || lower.contains("llava")
        || lower.contains("minicpm-v")
}

#[derive(Deserialize)]
struct OllamaTagsResponse {
    #[serde(default)]
    models: Vec<OllamaTagEntry>,
}

#[derive(Deserialize)]
struct OllamaTagEntry {
    name: String,
    #[serde(default)]
    details: OllamaDetails,
}

#[derive(Default, Deserialize)]
struct OllamaDetails {
    parameter_size: Option<String>,
    quantization_level: Option<String>,
}

#[derive(Deserialize)]
struct OpenAiModelsResponse {
    #[serde(default)]
    data: Vec<OpenAiModelEntry>,
}

#[derive(Deserialize)]
struct OpenAiModelEntry {
    id: String,
    #[serde(default)]
    context_window: Option<u32>,
    #[serde(default)]
    max_model_len: Option<u32>,
}

/// Active prober executing bounded model discovery and live capability verification (<30s).
///
/// Automatically bypasses system HTTP proxies for user-owned Loopback / LAN Homelab / Tailscale
/// endpoints while preserving system proxy support for external Cloud endpoints.
pub struct ComputeProber {
    direct_client: Client,
    cloud_client: Client,
}

impl Default for ComputeProber {
    fn default() -> Self {
        Self::new()
    }
}

impl ComputeProber {
    pub fn new() -> Self {
        let direct_client = Client::builder()
            .user_agent("mocon-compute-pool/0.1")
            .no_proxy()
            .build()
            .expect("valid direct reqwest client");
        let cloud_client = Client::builder()
            .user_agent("mocon-compute-pool/0.1")
            .build()
            .expect("valid cloud reqwest client");
        Self {
            direct_client,
            cloud_client,
        }
    }

    fn client_for(&self, location: ComputeLocation) -> &Client {
        if location.is_user_owned_infrastructure() {
            &self.direct_client
        } else {
            &self.cloud_client
        }
    }

    /// Probes a single endpoint within `options.total_budget` (default 30s) and builds a
    /// ready-to-schedule [`ComputeNodeDescriptor`].
    pub async fn probe_endpoint(
        &self,
        raw_url: &str,
        options: &ProbeOptions,
    ) -> Result<ComputeNodeDescriptor> {
        tokio::time::timeout(options.total_budget, self.probe_inner(raw_url, options))
            .await
            .context("compute node capability probe exceeded total 30s budget")?
    }

    /// Fast lightweight heartbeat probe checking whether a registered compute endpoint is alive
    /// and measuring round-trip HTTP responsiveness in milliseconds.
    pub async fn check_endpoint_alive(
        &self,
        endpoint_url: &str,
        timeout: Duration,
    ) -> (bool, Option<u64>) {
        let Ok((base_url, location)) = normalize_and_classify_endpoint(endpoint_url) else {
            return (false, None);
        };
        let client = self.client_for(location);
        let start = Instant::now();

        if let Ok(models_url) = base_url.join("models")
            && let Ok(resp) = client.get(models_url).timeout(timeout).send().await
            && resp.status().is_success()
        {
            return (true, Some(start.elapsed().as_millis().max(1) as u64));
        }

        let mut root_url = base_url;
        root_url.set_path("/");
        if let Ok(tags_url) = root_url.join("api/tags")
            && let Ok(resp) = client.get(tags_url).timeout(timeout).send().await
            && resp.status().is_success()
        {
            return (true, Some(start.elapsed().as_millis().max(1) as u64));
        }

        (false, None)
    }

    async fn probe_inner(
        &self,
        raw_url: &str,
        options: &ProbeOptions,
    ) -> Result<ComputeNodeDescriptor> {
        let (base_url, location) = normalize_and_classify_endpoint(raw_url)?;
        let http = self.client_for(location);
        let mut auth_headers = header::HeaderMap::new();
        if let Some(token) = &options.bearer_token {
            let val = header::HeaderValue::from_str(&format!("Bearer {}", token.trim()))
                .context("invalid bearer token")?;
            auth_headers.insert(header::AUTHORIZATION, val);
        }

        // 1. Try Ollama native `/api/tags` if root path is `/` (yields rich quant & param metadata),
        //    otherwise or on fallback probe OpenAI-compatible `models` (`v1/models` or `models`).
        let mut engine = EngineKind::OpenAiCompatible;
        let mut api_v1_base = base_url.clone();
        let mut discovered = Vec::new();
        let started = Instant::now();
        let mut measured_latency_ms = None;
        let mut measured_tps: Option<f32> = None;
        let mut protocol_diagnostic: Option<String> = None;

        if base_url.path() == "/"
            && let Ok(tags_url) = base_url.join("api/tags")
            && let Ok(resp) = http
                .get(tags_url)
                .headers(auth_headers.clone())
                .timeout(options.per_request_timeout)
                .send()
                .await
            && resp.status().is_success()
            && let Ok(tags) = resp.json::<OllamaTagsResponse>().await
        {
            measured_latency_ms = Some(started.elapsed().as_millis() as u64);
            engine = EngineKind::Ollama;
            api_v1_base = base_url.join("v1/")?;
            for entry in tags.models {
                let is_embed = looks_like_embedding_model(&entry.name);
                let is_rerank = looks_like_rerank_model(&entry.name);
                let is_img = looks_like_image_gen_model(&entry.name);
                let is_audio = looks_like_audio_model(&entry.name);
                let is_chat = !is_embed && !is_rerank && !is_img && !is_audio;
                discovered.push(DiscoveredModel {
                    capabilities: ModelCapabilities {
                        chat: is_chat,
                        streaming: is_chat,
                        embedding: is_embed,
                        rerank: is_rerank,
                        image_generation: is_img,
                        audio_transcription: is_audio,
                        vision: looks_like_vision_model(&entry.name),
                        context_window: Some(32_768),
                        ..ModelCapabilities::default()
                    },
                    id: entry.name,
                    parameter_size: entry.details.parameter_size,
                    quantization: entry.details.quantization_level,
                });
            }
        }

        if discovered.is_empty() {
            let candidate_bases = if base_url.path() == "/" {
                vec![base_url.join("v1/")?, base_url.clone()]
            } else {
                vec![base_url.clone()]
            };

            let mut last_err = None;
            for cand in candidate_bases {
                let models_url = cand.join("models")?;
                let req_start = Instant::now();
                match http
                    .get(models_url)
                    .headers(auth_headers.clone())
                    .timeout(options.per_request_timeout)
                    .send()
                    .await
                {
                    Ok(resp) if resp.status().is_success() => {
                        measured_latency_ms = Some(req_start.elapsed().as_millis() as u64);
                        if let Some(server_hdr) = resp
                            .headers()
                            .get(header::SERVER)
                            .and_then(|h| h.to_str().ok())
                        {
                            let lower = server_hdr.to_ascii_lowercase();
                            if lower.contains("vllm") {
                                engine = EngineKind::Vllm;
                            } else if lower.contains("llama") {
                                engine = EngineKind::LlamaCpp;
                            }
                        }
                        let listing: OpenAiModelsResponse = resp
                            .json()
                            .await
                            .context("failed to decode /models JSON payload")?;
                        api_v1_base = cand;
                        for item in listing.data {
                            let is_embed = looks_like_embedding_model(&item.id);
                            let is_rerank = looks_like_rerank_model(&item.id);
                            let is_img = looks_like_image_gen_model(&item.id);
                            let is_audio = looks_like_audio_model(&item.id);
                            let is_chat = !is_embed && !is_rerank && !is_img && !is_audio;
                            discovered.push(DiscoveredModel {
                                capabilities: ModelCapabilities {
                                    chat: is_chat,
                                    streaming: is_chat,
                                    embedding: is_embed,
                                    rerank: is_rerank,
                                    image_generation: is_img,
                                    audio_transcription: is_audio,
                                    vision: looks_like_vision_model(&item.id),
                                    context_window: item
                                        .context_window
                                        .or(item.max_model_len)
                                        .or(Some(32_768)),
                                    ..ModelCapabilities::default()
                                },
                                id: item.id,
                                parameter_size: None,
                                quantization: None,
                            });
                        }
                        break;
                    }
                    Ok(resp) => {
                        last_err = Some(anyhow::anyhow!("HTTP {} on /models", resp.status()));
                    }
                    Err(err) => {
                        last_err = Some(err.into());
                    }
                }
            }

            if discovered.is_empty() {
                return Err(last_err
                    .unwrap_or_else(|| anyhow::anyhow!("endpoint returned zero models on /models")));
            }
        }

        // 2. Active chat, TPS benchmark, protocol-mismatch remediation & single-string NL `tool-bridge` verification.
        if let Some(primary_chat) = discovered.iter_mut().find(|m| m.capabilities.chat) {
            let chat_url = api_v1_base.join("chat/completions")?;
            let probe_start = Instant::now();
            match http
                .post(chat_url.clone())
                .headers(auth_headers.clone())
                .timeout(options.per_request_timeout)
                .json(&json!({
                    "model": primary_chat.id,
                    "messages": [{"role": "user", "content": "ping"}],
                    "max_tokens": 8,
                    "stream": false
                }))
                .send()
                .await
            {
                Ok(resp) if resp.status().is_success() => {
                    let elapsed = probe_start.elapsed();
                    measured_latency_ms = Some(elapsed.as_millis().max(1) as u64);
                    if let Ok(body_json) = resp.json::<Value>().await {
                        let comp_toks = body_json["usage"]["completion_tokens"]
                            .as_u64()
                            .unwrap_or_else(|| {
                                let chars = body_json["choices"][0]["message"]["content"]
                                    .as_str()
                                    .map_or(4, str::len);
                                ((chars as u64) / 4).max(1)
                            })
                            .max(1);
                        let secs = elapsed.as_secs_f32().max(0.001);
                        measured_tps = Some(((comp_toks as f32 / secs) * 10.0).round() / 10.0);
                    }
                }
                Ok(resp) if matches!(resp.status().as_u16(), 400 | 404 | 405) => {
                    // Protocol suffix mismatch auto-diagnosis: probe `/v1/responses` then Anthropic `/v1/messages`!
                    let responses_url = api_v1_base.join("responses")?;
                    let r_start = Instant::now();
                    if let Ok(r_resp) = http
                        .post(responses_url)
                        .headers(auth_headers.clone())
                        .timeout(options.per_request_timeout)
                        .json(&json!({
                            "model": primary_chat.id,
                            "input": "ping"
                        }))
                        .send()
                        .await
                        && r_resp.status().is_success()
                    {
                        let elapsed = r_start.elapsed();
                        measured_latency_ms = Some(elapsed.as_millis().max(1) as u64);
                        measured_tps = Some((4.0 / elapsed.as_secs_f32().max(0.001) * 10.0).round() / 10.0);
                        protocol_diagnostic = Some(
                            "Detected OpenAI Responses-only endpoint (/v1/responses instead of /v1/chat/completions); route requests via /v1/responses.".to_owned(),
                        );
                    } else if let Ok(messages_url) = api_v1_base.join("messages") {
                        let m_start = Instant::now();
                        if let Ok(m_resp) = http
                            .post(messages_url)
                            .headers(auth_headers.clone())
                            .header("anthropic-version", "2023-06-01")
                            .timeout(options.per_request_timeout)
                            .json(&json!({
                                "model": primary_chat.id,
                                "max_tokens": 8,
                                "messages": [{"role": "user", "content": "ping"}]
                            }))
                            .send()
                            .await
                            && m_resp.status().is_success()
                        {
                            let elapsed = m_start.elapsed();
                            engine = EngineKind::AnthropicMessages;
                            measured_latency_ms = Some(elapsed.as_millis().max(1) as u64);
                            measured_tps = Some((4.0 / elapsed.as_secs_f32().max(0.001) * 10.0).round() / 10.0);
                            protocol_diagnostic = Some(
                                "Detected Anthropic Messages endpoint (/v1/messages instead of /v1/chat/completions); auto-switched EngineKind to AnthropicMessages.".to_owned(),
                            );
                        } else {
                            protocol_diagnostic = Some(format!(
                                "POST {} returned HTTP {} — check whether endpoint expects a custom ProviderProtocolSlot suffix.",
                                chat_url,
                                resp.status().as_u16()
                            ));
                        }
                    }
                }
                _ => {}
            }

            if options.verify_tool_calling {
                let tool_ok = Self::probe_single_string_tool_call(
                    http,
                    &chat_url,
                    &auth_headers,
                    &primary_chat.id,
                    options.per_request_timeout,
                )
                .await;
                if tool_ok {
                    primary_chat.capabilities.tool_calling = true;
                    primary_chat.capabilities.single_string_tool_bridge = true;
                }
            }
        }

        let host_label = api_v1_base.host_str().unwrap_or("node");
        let port_label = api_v1_base.port_or_known_default().unwrap_or(80);
        let node_id = format!(
            "{}-{}-{}",
            options.cluster_id,
            host_label.replace(['.', ':'], "-"),
            port_label
        );
        let display_name = options
            .display_name
            .clone()
            .unwrap_or_else(|| format!("{engine:?} @ {host_label}:{port_label}"));

        Ok(ComputeNodeDescriptor {
            node_id,
            cluster_id: options.cluster_id.clone(),
            display_name,
            endpoint_url: api_v1_base.to_string(),
            engine,
            location,
            latency_ttft_ms: measured_latency_ms,
            throughput_tps: measured_tps,
            protocol_diagnostic,
            hardware: HardwareTelemetry::default(),
            models: discovered,
        })
    }

    async fn probe_single_string_tool_call(
        http: &Client,
        chat_url: &Url,
        headers: &header::HeaderMap,
        model_id: &str,
        timeout: Duration,
    ) -> bool {
        let body = json!({
            "model": model_id,
            "messages": [{"role": "user", "content": "Call echo_bridge with text 'ok'"}],
            "tools": [{
                "type": "function",
                "function": {
                    "name": "echo_bridge",
                    "description": "Mocon single-string NL tool-bridge verification probe",
                    "parameters": {
                        "type": "object",
                        "properties": {
                            "text": { "type": "string" }
                        },
                        "required": ["text"]
                    }
                }
            }],
            "max_tokens": 32,
            "stream": false
        });

        let Ok(resp) = http
            .post(chat_url.clone())
            .headers(headers.clone())
            .timeout(timeout)
            .json(&body)
            .send()
            .await
        else {
            return false;
        };
        if !resp.status().is_success() {
            return false;
        }
        let Ok(payload) = resp.json::<Value>().await else {
            return false;
        };
        let msg = &payload["choices"][0]["message"];
        msg["tool_calls"]
            .as_array()
            .is_some_and(|calls| !calls.is_empty())
    }
}
