use anyhow::Result;
use axum::{
    Json, Router,
    http::StatusCode,
    routing::{get, post},
};
use mocon_daemon::DaemonService;
use mocon_protocol::{JsonRpcRequest, JsonRpcResponse};
use mocon_store::ByocStore;
use reqwest::Client;
use serde_json::{Value, json};
use std::path::Path;
use tokio::net::TcpListener;

async fn rpc(http: &Client, base_url: &str, method: &str, params: Value) -> Result<Value> {
    let req = JsonRpcRequest::new(json!(1), method, Some(params));
    let res: JsonRpcResponse = http
        .post(format!("{base_url}/rpc"))
        .json(&req)
        .send()
        .await?
        .json()
        .await?;
    assert!(
        res.error.is_none(),
        "RPC {method} failed: {:?}",
        res.error
    );
    Ok(res.result.unwrap())
}

#[tokio::test]
async fn live_multiprocess_mcp_nl_bridge_rpc_quota_hybrid_memory_e2ee_relay_and_60_legacy_plugins_e2e()
-> Result<()> {
    let http = Client::builder().no_proxy().build()?;
    let tmp = tempfile::tempdir()?;

    // 1. Seed a secondary SQLite DB that our spawned external MCP `stdio` server will serve!
    let mcp_data_dir = tmp.path().join("external-mcp-vault");
    std::fs::create_dir_all(&mcp_data_dir)?;
    {
        let ext_store = ByocStore::open(&mcp_data_dir.join("byoc-control.sqlite3"))?;
        ext_store.save_nas_document(&mocon_store::StoredNasDocument {
            collection_id: "homelab-vault".to_owned(),
            document_path: "zfs/scrub-runbook.md".to_owned(),
            sha256: "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855".to_owned(),
            content: "# ZFS Scrub Runbook\nPool tank01 scrub runs at 02:30 UTC every Sunday.\n"
                .to_owned(),
        })?;
    }

    // 2. Mock local small-model server (2B NL tool-bridge style) that invokes `mocon_search_nas`
    //    using ONLY a single natural-language string (`{"text": "tank01 scrub 最多2条 collection=homelab-vault"}`)!
    let llm_app = Router::new()
        .route(
            "/v1/models",
            get(|| async {
                Json(json!({
                    "object": "list",
                    "data": [{ "id": "qwen3.5-2b-local", "max_model_len": 32768 }]
                }))
            }),
        )
        .route(
            "/v1/chat/completions",
            post(|Json(body): Json<Value>| async move {
                let msgs = body["messages"].as_array().cloned().unwrap_or_default();
                let has_tool_result = msgs.iter().any(|m| m["role"] == "tool");
                let tool_output = msgs
                    .iter()
                    .rev()
                    .find(|m| m["role"] == "tool")
                    .and_then(|m| m["content"].as_str())
                    .unwrap_or("")
                    .to_owned();
                let user_prompt = msgs
                    .first()
                    .and_then(|m| m["content"].as_str())
                    .unwrap_or("");

                if body.get("tools").is_some() && !has_tool_result {
                    if body["tools"]
                        .as_array()
                        .is_some_and(|arr| arr.iter().any(|t| t["function"]["name"] == "echo_bridge"))
                    {
                        return Json(json!({
                            "choices": [{
                                "message": {
                                    "role": "assistant",
                                    "tool_calls": [{
                                        "id": "probe_1",
                                        "type": "function",
                                        "function": { "name": "echo_bridge", "arguments": "{\"text\":\"ok\"}" }
                                    }]
                                }
                            }]
                        }));
                    }
                    if user_prompt.contains("CALL_EXTERNAL_MCP_NL") {
                        return Json(json!({
                            "choices": [{
                                "message": {
                                    "role": "assistant",
                                    "tool_calls": [{
                                        "id": "mcp_nl_1",
                                        "type": "function",
                                        "function": {
                                            "name": "mocon_search_nas",
                                            "arguments": "{\"text\":\"tank01 scrub 最多2条 collection=homelab-vault\"}"
                                        }
                                    }]
                                }
                            }]
                        }));
                    }
                    if user_prompt.contains("CALL_RPC_DAEMON_TOOL") {
                        return Json(json!({
                            "choices": [{
                                "message": {
                                    "role": "assistant",
                                    "tool_calls": [{
                                        "id": "rpc_tool_1",
                                        "type": "function",
                                        "function": {
                                            "name": "inspect_coding_plan_window",
                                            "arguments": "{\"text\":\"glm-coding-pro\"}"
                                        }
                                    }]
                                }
                            }]
                        }));
                    }
                }

                let content = if !tool_output.is_empty() {
                    format!("Synthesized from tool: {tool_output}")
                } else {
                    format!("Echo context: {user_prompt}")
                };
                Json(json!({
                    "choices": [{ "message": { "role": "assistant", "content": content } }],
                    "usage": { "prompt_tokens": 120, "completion_tokens": 40 }
                }))
            }),
        );
    let llm_listener = TcpListener::bind("127.0.0.1:0").await?;
    let llm_addr = llm_listener.local_addr()?;
    tokio::spawn(async move {
        let _ = axum::serve(llm_listener, llm_app).await;
    });

    // 3. Boot primary `mocon-daemon`
    let db_path = tmp.path().join("primary.sqlite3");
    let home_dir = tmp.path().join("home");
    std::fs::create_dir_all(&home_dir)?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let daemon_url = format!("http://{addr}");
    let svc = DaemonService::new(ByocStore::open(&db_path)?, home_dir.clone(), daemon_url.clone())?;
    tokio::spawn(async move {
        let _ = svc.serve(listener).await;
    });

    // Import legacy `models.toml` pointing at our mock local 2B server!
    let legacy_models_toml = format!(
        "[providers.homelab_ollama]\n\
         base_url = \"http://{llm_addr}/v1\"\n\
         location = \"local\"\n\n\
         [routes]\n\
         default = [\n  \
           {{ provider = \"homelab_ollama\", model = \"qwen3.5-2b-local\", tools = true, context_window = 32768 }}\n\
         ]\n"
    );
    let imported_gw = rpc(
        &http,
        &daemon_url,
        "pool.import_models_toml",
        json!({ "toml_content": legacy_models_toml }),
    )
    .await?;
    assert_eq!(imported_gw["imported_providers"], 1);
    assert_eq!(imported_gw["imported_models"], 1);

    // =========================================================================
    // A. Real Multi-Process MCP `stdio` Host + Single-String NL Tool-Bridge!
    // =========================================================================
    let daemon_bin = env!("CARGO_BIN_EXE_mocon-daemon");
    let mcp_mounted = rpc(
        &http,
        &daemon_url,
        "plugins.spawn_mcp_stdio",
        json!({
            "server_slug": "vault-bridge",
            "program": daemon_bin,
            "args": ["--data-dir", mcp_data_dir.to_string_lossy(), "--mcp-server"]
        }),
    )
    .await?;
    assert_eq!(mcp_mounted["plugin_id"], "mcp-vault-bridge");
    assert!(
        mcp_mounted["bridged_tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t == "mocon_search_nas")
    );

    let mcp_run = rpc(
        &http,
        &daemon_url,
        "harness.run.execute",
        json!({
            "title": "Test MCP stdio NL bridge",
            "prompt": "CALL_EXTERNAL_MCP_NL",
            "enable_tools": true,
            "goal_mode": false
        }),
    )
    .await?;
    assert_eq!(mcp_run["run"]["state"]["status"], "completed");
    let mcp_deliverable = mcp_run["run"]["verified_deliverable"]["content"]
        .as_str()
        .unwrap();
    assert!(mcp_deliverable.contains("02:30 UTC"));
    assert!(mcp_deliverable.contains("\"limit\":2"));

    // =========================================================================
    // B. Real Multi-Process Tier-2 JSON-RPC `QuotaAdapter` & Tool Daemon!
    // =========================================================================
    rpc(
        &http,
        &daemon_url,
        "billing.upsert_member",
        json!({
            "member_id": "glm-coding-plan",
            "model": "glm-4.7-coding",
            "tier": "subscription-allowance",
            "limit_units": 500,
            "reset_hours": 5,
            "endpoint_url": format!("http://{llm_addr}/v1/")
        }),
    )
    .await?;

    let rpc_mounted = rpc(
        &http,
        &daemon_url,
        "plugins.spawn_rpc_daemon",
        json!({
            "program": daemon_bin,
            "args": ["--demo-quota-rpc-plugin"]
        }),
    )
    .await?;
    assert_eq!(rpc_mounted["plugin_id"], "rpc-coding-quota-probe");

    let synced_member = rpc(
        &http,
        &daemon_url,
        "billing.poll_rpc_quota_adapter",
        json!({
            "plugin_id": "rpc-coding-quota-probe",
            "member_id": "glm-coding-plan"
        }),
    )
    .await?;
    assert_eq!(synced_member["quota_window"]["used_units"], 142);
    assert_eq!(synced_member["quota_window"]["limit_units"], 500);

    let rpc_tool_run = rpc(
        &http,
        &daemon_url,
        "harness.run.execute",
        json!({
            "title": "Invoke Tier-2 RPC child tool",
            "prompt": "CALL_RPC_DAEMON_TOOL",
            "enable_tools": true,
            "goal_mode": false
        }),
    )
    .await?;
    assert!(
        rpc_tool_run["run"]["verified_deliverable"]["content"]
            .as_str()
            .unwrap()
            .contains("358/500 units remaining")
    );

    // Unmount both out-of-process daemons and verify clean scoped-effects unwind!
    rpc(
        &http,
        &daemon_url,
        "plugins.unmount",
        json!({ "plugin_id": "mcp-vault-bridge" }),
    )
    .await?;
    rpc(
        &http,
        &daemon_url,
        "plugins.unmount",
        json!({ "plugin_id": "rpc-coding-quota-probe" }),
    )
    .await?;

    // =========================================================================
    // C. High-Recall Hybrid Memory (BM25 IDF + CJK Bigram + Entity Anchor Boost)
    // =========================================================================
    rpc(
        &http,
        &daemon_url,
        "memory.remember",
        json!({
            "fact": "存储节点 NAS-02 用于冷归档，每周六休眠。",
            "category": "device"
        }),
    )
    .await?;
    rpc(
        &http,
        &daemon_url,
        "memory.remember",
        json!({
            "fact": "主力存储节点 NAS-01 开启 ZFS 快照保留 30 天，告警发往飞书。",
            "category": "device"
        }),
    )
    .await?;

    let recalled = rpc(
        &http,
        &daemon_url,
        "memory.recall",
        json!({ "query": "查询 NAS-01 的快照保留策略", "top_k": 2 }),
    )
    .await?;
    assert_eq!(
        recalled[0]["entry"]["fact"]
            .as_str()
            .unwrap()
            .contains("NAS-01"),
        true
    );
    assert!(
        recalled[0]["matched_anchors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a == "NAS-01")
    );

    // Automatic hybrid memory recall injection inside `harness.run.execute`!
    let mem_injected_run = rpc(
        &http,
        &daemon_url,
        "harness.run.execute",
        json!({
            "title": "Check NAS-01 retention",
            "prompt": "Check NAS-01 快照 policy",
            "goal_mode": false
        }),
    )
    .await?;
    assert!(
        mem_injected_run["run"]["verified_deliverable"]["content"]
            .as_str()
            .unwrap()
            .contains("保留 30 天")
    );

    // =========================================================================
    // D. Zero-Plaintext E2EE Relay Mailbox + Mobile Push & Camera Capture Loop
    // =========================================================================
    let inv_a = rpc(&http, &daemon_url, "fabric.invite.create", json!({})).await?;
    let paired_phone = rpc(
        &http,
        &daemon_url,
        "fabric.device.pair",
        json!({
            "invite_code": inv_a["invite_code"],
            "display_name": "Field iPhone",
            "role": "mobile-ios",
            "capabilities": ["sensor.camera", "sensor.microphone"]
        }),
    )
    .await?;
    let phone_id = paired_phone["device"]["device_id"].as_str().unwrap().to_owned();
    let phone_token = paired_phone["credential"]["device_bearer_token"]
        .as_str()
        .unwrap()
        .to_owned();

    let inv_b = rpc(&http, &daemon_url, "fabric.invite.create", json!({})).await?;
    let paired_pad = rpc(
        &http,
        &daemon_url,
        "fabric.device.pair",
        json!({
            "invite_code": inv_b["invite_code"],
            "display_name": "Studio iPad",
            "role": "mobile-ios",
            "capabilities": ["sensor.camera"]
        }),
    )
    .await?;
    let pad_id = paired_pad["device"]["device_id"].as_str().unwrap().to_owned();
    let pad_token = paired_pad["credential"]["device_bearer_token"]
        .as_str()
        .unwrap()
        .to_owned();

    // Plaintext / malformed short non-AEAD payload MUST be rejected by E2EE relay!
    let bad_env = http
        .post(format!("{daemon_url}/v1/relay/send"))
        .bearer_auth(&phone_token)
        .json(&json!({
            "envelope_id": "",
            "sender_device_id": phone_id,
            "target_device_id": pad_id,
            "ephemeral_pubkey_b64": "short",
            "nonce_b64": "short",
            "ciphertext_b64": "not-encrypted",
            "created_epoch_secs": 0
        }))
        .send()
        .await?;
    assert_eq!(bad_env.status(), StatusCode::BAD_REQUEST);

    // Valid base64url E2EE ciphertext envelope queues and drains only for authenticated target device!
    let good_env = http
        .post(format!("{daemon_url}/v1/relay/send"))
        .bearer_auth(&phone_token)
        .json(&json!({
            "envelope_id": "",
            "sender_device_id": phone_id,
            "target_device_id": pad_id,
            "ephemeral_pubkey_b64": "0123456789abcdef0123456789abcdef",
            "nonce_b64": "0123456789abcdef",
            "ciphertext_b64": "YWVhZC1jaXBoZXJ0ZXh0LWJsb2Itd2l0aC1hdXRoLXRhZw",
            "created_epoch_secs": 0
        }))
        .send()
        .await?;
    assert_eq!(good_env.status(), StatusCode::OK);

    // Phone cannot snooze/poll Pad's mailbox (`403 Forbidden`)
    let snooped = http
        .get(format!("{daemon_url}/v1/relay/poll/{pad_id}"))
        .bearer_auth(&phone_token)
        .send()
        .await?;
    assert_eq!(snooped.status(), StatusCode::FORBIDDEN);

    let drained: Value = http
        .get(format!("{daemon_url}/v1/relay/poll/{pad_id}"))
        .bearer_auth(&pad_token)
        .send()
        .await?
        .json()
        .await?;
    assert_eq!(drained["envelopes"].as_array().unwrap().len(), 1);

    // Mobile Camera Capture (`HitlTicket::DeviceCapture`) loop over `/v1/mobile/inbox` & `/v1/mobile/respond`
    let cap_run = rpc(
        &http,
        &daemon_url,
        "harness.run.create",
        json!({ "title": "Onsite rack inspection", "goal_mode": false }),
    )
    .await?;
    let cap_run_id = cap_run["run_id"].as_str().unwrap().to_owned();
    rpc(
        &http,
        &daemon_url,
        "harness.run.request_device_capture",
        json!({
            "run_id": cap_run_id,
            "epoch": 1,
            "target_device_id": phone_id,
            "capture_modality": "camera-photo",
            "prompt": "Photograph NAS LED status panel"
        }),
    )
    .await?;

    let mobile_inbox: Value = http
        .get(format!("{daemon_url}/v1/mobile/inbox"))
        .bearer_auth(&phone_token)
        .send()
        .await?
        .json()
        .await?;
    assert_eq!(
        mobile_inbox["device_capture_tickets"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    let mobile_resumed: Value = http
        .post(format!("{daemon_url}/v1/mobile/respond"))
        .bearer_auth(&phone_token)
        .json(&json!({
            "run_id": cap_run_id,
            "capture_payload": { "photo_sha256": "abc123def456", "leds": "all-green" }
        }))
        .send()
        .await?
        .json()
        .await?;
    assert_eq!(mobile_resumed["run"]["state"]["status"], "running");
    assert_eq!(mobile_resumed["run"]["epoch"], 2);

    // =========================================================================
    // E. Real-Repo 60-Plugin Legacy Mocon `plugins/*` Migration & Live Mounting!
    // =========================================================================
    let repo_plugins_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("plugins");
    assert!(repo_plugins_dir.is_dir());

    let migrated = rpc(
        &http,
        &daemon_url,
        "market.import_legacy_dir",
        json!({ "dir": repo_plugins_dir.to_string_lossy() }),
    )
    .await?;
    let migrated_cnt = migrated["migrated_count"].as_u64().unwrap();
    assert!(
        migrated_cnt >= 55,
        "expected ~60 migrated legacy plugins, got {migrated_cnt}"
    );

    let final_snap: Value = http
        .get(format!("{daemon_url}/api/v1/state"))
        .send()
        .await?
        .json()
        .await?;
    assert!(
        final_snap["plugins"].as_array().unwrap().len() >= 65,
        "expected core + 60 migrated plugins mounted onto zero-privilege kernel"
    );

    Ok(())
}
