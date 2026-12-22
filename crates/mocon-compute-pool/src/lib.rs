//! BYOC Personal Compute Pool registry, 30-second Homelab auto-discovery prober,
//! and NAS verifiable private RAG plugin suite.

pub mod hybrid_memory;
pub mod nas_rag;
pub mod prober;
pub mod translate;

use anyhow::Result;
use mocon_billing::{BillingRouter, PoolMember, PoolTier};
use mocon_protocol::ComputeNodeDescriptor;
use std::collections::BTreeMap;

pub use hybrid_memory::{HybridMemoryPlugin, MemoryEntry, RecalledMemory};
pub use nas_rag::{
    CompressedCloudEvidence, HomelabNasRagPlugin, ZimArchiveRagPlugin, ZimArticleEntry,
    build_zim_archive, compress_citations_for_cloud, extract_structured_document_text,
    parse_zim_articles,
};
pub use prober::{
    ComputeProber, DEFAULT_HOMELAB_PORTS, ProbeOptions, normalize_and_classify_endpoint,
};
pub use translate::{
    anthropic_messages_to_openai_chat, gemini_generate_to_openai_chat,
    openai_chat_to_anthropic_messages, openai_chat_to_anthropic_sse_frames,
    openai_chat_to_gemini_generate, openai_chat_to_gemini_sse_frames,
    openai_chat_to_openai_responses, openai_chat_to_responses_sse_frames,
    openai_chat_to_sse_frames, openai_responses_to_openai_chat,
};

/// Default market benchmark ($3.00 / 1M tokens) used to quantify money saved by user-owned BYOC GPUs.
const DEFAULT_LOCAL_BENCHMARK_MICROS_PER_1M: u64 = 3_000_000;

/// Registry of discovered BYOC hardware nodes synchronizing directly into [`BillingRouter`].
#[derive(Default)]
pub struct ComputePool {
    nodes: BTreeMap<String, ComputeNodeDescriptor>,
    prober: ComputeProber,
}

impl ComputePool {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn nodes(&self) -> impl Iterator<Item = &ComputeNodeDescriptor> {
        self.nodes.values()
    }

    pub fn get_node(&self, node_id: &str) -> Option<&ComputeNodeDescriptor> {
        self.nodes.get(node_id)
    }

    /// Discovers and verifies a compute endpoint within 30 seconds, registers the node,
    /// and populates all of its chat/tool/embedding models into the Magpie [`BillingRouter`].
    pub async fn onboard_endpoint(
        &mut self,
        raw_url: &str,
        options: &ProbeOptions,
        billing: &mut BillingRouter,
    ) -> Result<ComputeNodeDescriptor> {
        let descriptor = self.prober.probe_endpoint(raw_url, options).await?;
        self.register_node(descriptor.clone(), billing);
        Ok(descriptor)
    }

    pub fn register_node(
        &mut self,
        descriptor: ComputeNodeDescriptor,
        billing: &mut BillingRouter,
    ) {
        let tier = if descriptor.location.is_user_owned_infrastructure() {
            PoolTier::LocalZeroCost
        } else {
            PoolTier::PayPerTokenByok
        };
        let latency = descriptor.latency_ttft_ms.unwrap_or(250);

        for model in &descriptor.models {
            let member_id = format!("{}::{}", descriptor.node_id, model.id);
            billing.upsert_member(PoolMember {
                member_id,
                model: model.id.clone(),
                tier,
                location: descriptor.location,
                capabilities: model.capabilities.clone(),
                healthy: true,
                cooldown_until_epoch_secs: None,
                latency_ttft_ms: latency,
                estimated_cost_micros_per_1m: if tier == PoolTier::LocalZeroCost {
                    0
                } else {
                    DEFAULT_LOCAL_BENCHMARK_MICROS_PER_1M
                },
                benchmark_market_micros_per_1m: DEFAULT_LOCAL_BENCHMARK_MICROS_PER_1M,
                quota_window: None,
            });
        }
        self.nodes.insert(descriptor.node_id.clone(), descriptor);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        Json, Router,
        routing::{get, post},
    };
    use mocon_billing::RouteRequest;
    use mocon_kernel::{HookPoint, Kernel};
    use mocon_protocol::{
        ComputeLocation, HookDecision, ModelCapabilities, RagQuery, RoutingProfile,
    };
    use mocon_sdk::{RagSourcePlugin, mount_plugin};
    use serde_json::{Value, json};
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn homelab_30s_auto_onboarding_and_private_nas_rag_end_to_end() -> Result<()> {
        // 1. Spin up a simulated Homelab GPU inference server (OpenAI-compatible + NL tool-bridge).
        let app = Router::new()
            .route(
                "/v1/models",
                get(|| async {
                    Json(json!({
                        "object": "list",
                        "data": [
                            { "id": "qwen3.5-9b-instruct", "max_model_len": 65536 },
                            { "id": "bge-m3-embed" }
                        ]
                    }))
                }),
            )
            .route(
                "/v1/chat/completions",
                post(|Json(body): Json<Value>| async move {
                    if body.get("tools").is_some() {
                        Json(json!({
                            "choices": [{
                                "message": {
                                    "role": "assistant",
                                    "tool_calls": [{
                                        "id": "call_1",
                                        "type": "function",
                                        "function": {
                                            "name": "echo_bridge",
                                            "arguments": "{\"text\":\"ok\"}"
                                        }
                                    }]
                                }
                            }]
                        }))
                    } else {
                        Json(json!({
                            "choices": [{
                                "message": { "role": "assistant", "content": "pong" }
                            }]
                        }))
                    }
                }),
            );

        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        // 2. Paste a raw URL (even with trailing `/v1/chat/completions`!) and onboard in <30s.
        let mut pool = ComputePool::new();
        let mut billing = BillingRouter::new();
        let pasted_url = format!("http://{addr}/v1/chat/completions");
        let node = pool
            .onboard_endpoint(
                &pasted_url,
                &ProbeOptions {
                    cluster_id: "home-cluster".into(),
                    display_name: Some("Homelab RTX Node".into()),
                    ..ProbeOptions::default()
                },
                &mut billing,
            )
            .await?;

        assert_eq!(node.location, ComputeLocation::Loopback);
        assert_eq!(node.models.len(), 2);
        let chat_model = node
            .models
            .iter()
            .find(|m| m.id == "qwen3.5-9b-instruct")
            .expect("chat model discovered");
        assert!(chat_model.capabilities.tool_calling);
        assert!(chat_model.capabilities.single_string_tool_bridge);
        assert_eq!(chat_model.capabilities.context_window, Some(65_536));

        let embed_model = node
            .models
            .iter()
            .find(|m| m.id == "bge-m3-embed")
            .expect("embedding model discovered");
        assert!(embed_model.capabilities.embedding);

        // 3. Mount Homelab NAS Private Verifiable RAG Plugin onto the DSH-style Microkernel.
        let kernel = Kernel::new();
        let rag_plugin = HomelabNasRagPlugin::new("family-nas");
        let digest = rag_plugin.upsert_document(
            "ops/raid-health-policy.md",
            "# NAS Storage Policy\nSMART temperature warning threshold is 52C.\nScrub schedule runs every Sunday at 03:00.",
        )?;
        mount_plugin(&kernel, &rag_plugin)?;

        assert_eq!(kernel.capabilities().len(), 1);
        assert_eq!(kernel.ui_contributions(Some("console.pool")).len(), 1);

        // 4. Query NAS private docs, verify SHA-256 citation integrity, and verify forgery rejection.
        let citations = rag_plugin.search(&RagQuery {
            collection_id: "family-nas".into(),
            query: "SMART temperature threshold".into(),
            top_k: 3,
            privacy_strict: true,
        })?;
        assert!(!citations.is_empty());
        let top = &citations[0];
        assert_eq!(top.content_sha256, digest);
        assert!(top.verbatim_excerpt.contains("52C"));
        assert!(rag_plugin.verify_citation(top)?);

        let mut forged = top.clone();
        forged.verbatim_excerpt = "SMART temperature warning threshold is 99C.".into();
        assert!(!rag_plugin.verify_citation(&forged)?);

        // 5. Verify SecurityPreEgress hook blocks cloud leakage under Privacy-Strict,
        //    and BillingRouter routes the RAG synthesis strictly to our $0 local Homelab GPU!
        let egress_check = kernel.dispatch_hook(
            HookPoint::SecurityPreEgress,
            json!({"privacy_strict": true, "target_is_cloud": true}),
        )?;
        assert!(matches!(egress_check, HookDecision::Deny { .. }));

        let route = billing.select_route(&RouteRequest {
            virtual_key_id: None,
            session_id: Some("nas-rag-session-1"),
            profile: RoutingProfile::PrivacyStrict,
            required_capabilities: ModelCapabilities {
                chat: true,
                single_string_tool_bridge: true,
                context_window: Some(32_768),
                ..ModelCapabilities::default()
            },
            now_epoch_secs: 1_700_000_000,
        })?;
        assert_eq!(route.model, "qwen3.5-9b-instruct");
        assert_eq!(route.tier, PoolTier::LocalZeroCost);

        Ok(())
    }

    #[test]
    fn classifies_loopback_lan_tailscale_and_cloud_endpoints() -> Result<()> {
        let (_, loc1) = normalize_and_classify_endpoint("http://127.0.0.1:11434")?;
        assert_eq!(loc1, ComputeLocation::Loopback);

        let (norm2, loc2) =
            normalize_and_classify_endpoint("http://192.168.50.10:1234/v1/chat/completions")?;
        assert_eq!(loc2, ComputeLocation::LanHomelab);
        assert_eq!(norm2.as_str(), "http://192.168.50.10:1234/v1/");

        let (_, loc3) = normalize_and_classify_endpoint("http://100.88.12.4:8000/v1")?;
        assert_eq!(loc3, ComputeLocation::RemoteCluster);

        let (_, loc4) = normalize_and_classify_endpoint("https://api.openai.com/v1")?;
        assert_eq!(loc4, ComputeLocation::CloudByok);
        Ok(())
    }
}
