use anyhow::Result;
use axum::{
    Json, Router,
    routing::{get, post},
};
use mocon_daemon::DaemonService;
use mocon_protocol::{JsonRpcRequest, JsonRpcResponse};
use mocon_store::ByocStore;
use reqwest::Client;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;

#[tokio::test]
async fn full_byoc_daemon_pipeline_end_to_end() -> Result<()> {
    // 1. Mock Homelab GPU server (32K context, supports single-string NL tool-bridge).
    let homelab_app = Router::new()
        .route(
            "/v1/models",
            get(|| async {
                Json(json!({
                    "object": "list",
                    "data": [{ "id": "qwen3.5-9b-local", "max_model_len": 32768 }]
                }))
            }),
        )
        .route(
            "/v1/chat/completions",
            post(|Json(_body): Json<Value>| async move {
                Json(json!({
                    "choices": [{
                        "message": {
                            "role": "assistant",
                            "content": "Answered locally on Homelab GPU at $0 cost",
                            "tool_calls": [{
                                "id": "c1",
                                "type": "function",
                                "function": { "name": "echo_bridge", "arguments": "{\"text\":\"ok\"}" }
                            }]
                        }
                    }],
                    "usage": { "prompt_tokens": 1000, "completion_tokens": 500 }
                }))
            }),
        );
    let homelab_listener = TcpListener::bind("127.0.0.1:0").await?;
    let homelab_addr = homelab_listener.local_addr()?;
    tokio::spawn(async move {
        let _ = axum::serve(homelab_listener, homelab_app).await;
    });

    // 2. Mock Cloud Subscription upstream capturing the raw prompt to prove DLP masking worked!
    let cloud_seen_prompt = Arc::new(Mutex::new(String::new()));
    let cloud_seen_clone = Arc::clone(&cloud_seen_prompt);
    let cloud_app = Router::new().route(
        "/v1/chat/completions",
        post(move |Json(body): Json<Value>| {
            let captured = Arc::clone(&cloud_seen_clone);
            async move {
                let text = body["messages"][0]["content"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned();
                *captured.lock().unwrap() = text;
                Json(json!({
                    "choices": [{
                        "message": {
                            "role": "assistant",
                            "content": "Verified token <MOCON_SECRET_1> is rotated."
                        }
                    }],
                    "usage": { "prompt_tokens": 2000, "completion_tokens": 1000 }
                }))
            }
        }),
    );
    let cloud_listener = TcpListener::bind("127.0.0.1:0").await?;
    let cloud_addr = cloud_listener.local_addr()?;
    tokio::spawn(async move {
        let _ = axum::serve(cloud_listener, cloud_app).await;
    });

    // 3. Boot `mocon-daemon` on a temporary SQLite WAL database & isolated user home dir.
    let tmp = tempfile::tempdir()?;
    let db_path = tmp.path().join("byoc.sqlite3");
    let home_dir = tmp.path().join("home");
    std::fs::create_dir_all(&home_dir)?;

    let daemon_listener = TcpListener::bind("127.0.0.1:0").await?;
    let daemon_addr = daemon_listener.local_addr()?;
    let daemon_url = format!("http://{daemon_addr}");

    let store = ByocStore::open(&db_path)?;
    let svc = DaemonService::new(store, home_dir.clone(), daemon_url.clone())?;
    tokio::spawn(async move {
        let _ = svc.serve(daemon_listener).await;
    });

    let http = Client::builder().no_proxy().build()?;

    // 4. Verify Web Console (`/`) and Menu-Bar Tray HUD (`/hud`) serve cleanly.
    let html = http.get(format!("{daemon_url}/")).send().await?.text().await?;
    assert!(html.contains("Mocon BYOC Control Console"));
    let hud_html = http.get(format!("{daemon_url}/hud")).send().await?.text().await?;
    assert!(hud_html.contains("hud-mode"));

    let rpc_call = |method: &str, params: Value| {
        let client = http.clone();
        let url = format!("{daemon_url}/rpc");
        let req = JsonRpcRequest::new(json!(1), method, Some(params));
        async move {
            let res: JsonRpcResponse = client.post(url).json(&req).send().await?.json().await?;
            assert!(res.error.is_none(), "RPC error: {:?}", res.error);
            Ok::<Value, anyhow::Error>(res.result.unwrap())
        }
    };

    // 5. Onboard Homelab GPU in <30s via RPC.
    let node = rpc_call(
        "pool.onboard",
        json!({
            "url": format!("http://{homelab_addr}/v1"),
            "display_name": "Test Homelab RTX"
        }),
    )
    .await?;
    assert_eq!(node["models"][0]["id"], "qwen3.5-9b-local");

    // 6. Wire Claude Code atomically and verify Scoped Virtual Key auto-provisioning.
    let wired = rpc_call("wiring.apply", json!({ "agent": "claude-code" })).await?;
    assert_eq!(wired["wired_to_mocon"], true);

    // 7. Index private NAS document and run SHA-256 verified retrieval.
    rpc_call(
        "rag.upsert",
        json!({
            "path": "nas/raid-policy.md",
            "content": "Line 1\nRAIDZ2 scrub runs every Sunday.\nLine 3"
        }),
    )
    .await?;
    let hits = rpc_call("rag.query", json!({ "query": "RAIDZ2 scrub" })).await?;
    assert_eq!(hits.as_array().unwrap().len(), 1);

    // 8. Proxy an OpenAI chat request using `mk_claude_code` -> routes to $0 Homelab GPU!
    let local_chat_resp = http
        .post(format!("{daemon_url}/v1/chat/completions"))
        .header("Authorization", "Bearer mk_claude_code")
        .json(&json!({
            "model": "auto",
            "messages": [{ "role": "user", "content": "Hello Homelab" }]
        }))
        .send()
        .await?;
    assert!(local_chat_resp.status().is_success());
    assert_eq!(
        local_chat_resp
            .headers()
            .get("x-mocon-tier")
            .unwrap()
            .to_str()?,
        "LocalZeroCost"
    );

    // 9. Add a Tier-2 Cloud Subscription member (200K context), switch to MaxFrontier,
    //    and verify Cloud Egress DLP scrubs `sk-live-secret123456789` before cloud sees it
    //    AND restores it in the response returned to the client!
    rpc_call(
        "billing.upsert_member",
        json!({
            "member_id": "claude-max-sub",
            "model": "claude-sonnet-4",
            "tier": "subscription-allowance",
            "limit_units": 100,
            "reset_hours": 5,
            "endpoint_url": format!("http://{cloud_addr}/v1/")
        }),
    )
    .await?;
    rpc_call("profile.set", json!({ "profile": "max-frontier" })).await?;

    let cloud_chat_resp: Value = http
        .post(format!("{daemon_url}/v1/chat/completions"))
        .header("Authorization", "Bearer mk_claude_code")
        .json(&json!({
            "model": "auto",
            "messages": [{
                "role": "user",
                "content": "Check my key sk-live-secret123456789 please"
            }]
        }))
        .send()
        .await?
        .json()
        .await?;

    // Cloud upstream NEVER saw the raw secret!
    let upstream_received = cloud_seen_prompt.lock().unwrap().clone();
    assert!(!upstream_received.contains("sk-live-secret123456789"));
    assert!(upstream_received.contains("<MOCON_SECRET_1>"));

    // Local caller received the seamlessly restored secret!
    let final_reply = cloud_chat_resp["choices"][0]["message"]["content"]
        .as_str()
        .unwrap();
    assert_eq!(
        final_reply,
        "Verified token sk-live-secret123456789 is rotated."
    );

    // 10. Phase 2-3 E2E: Multi-cluster pairing, 3A epoch handoff, Lease-Detached HITL,
    //     OutcomeGate + Goal Mode Ralph Loop progression, MCP NL bridge, and Team RBAC.
    rpc_call(
        "fabric.cluster.upsert",
        json!({ "cluster_id": "work-cluster", "display_name": "Office GPU Cluster" }),
    )
    .await?;

    let invite = rpc_call("fabric.invite.create", json!({ "cluster_id": "home-cluster" })).await?;
    let paired = rpc_call(
        "fabric.device.pair",
        json!({
            "invite_code": invite["invite_code"],
            "display_name": "Wei's Phone",
            "role": "mobile-android",
            "capabilities": ["rag.nas.homelab-vault", "sensor.camera"]
        }),
    )
    .await?;
    let phone_id = paired["device"]["device_id"].as_str().unwrap().to_owned();

    let created_run = rpc_call(
        "harness.run.create",
        json!({
            "title": "Cross-device NAS audit report",
            "initiator_device_id": "dev-hub-local",
            "required_capabilities": ["rag.nas.homelab-vault"],
            "verifier_id": "strict-cited-artifact",
            "goal_mode": true
        }),
    )
    .await?;
    let run_id = created_run["run_id"].as_str().unwrap().to_owned();
    assert_eq!(created_run["epoch"], 1);

    // Handoff to phone -> epoch 2
    let handed = rpc_call(
        "harness.run.handoff",
        json!({
            "run_id": run_id,
            "target_device_id": phone_id,
            "expected_epoch": 1
        }),
    )
    .await?;
    assert_eq!(handed["epoch"], 2);

    // Lease-detached HITL pause & resume back on hub -> epoch 3
    let suspended = rpc_call(
        "harness.run.suspend_hitl",
        json!({
            "run_id": run_id,
            "device_id": phone_id,
            "epoch": 2,
            "prompt": "Confirm RAID maintenance window"
        }),
    )
    .await?;
    assert!(suspended["holder_device_id"].is_null());

    let resumed = rpc_call(
        "harness.run.resume_hitl",
        json!({
            "run_id": run_id,
            "resuming_device_id": "dev-hub-local",
            "response": { "window": "Sunday 03:00" }
        }),
    )
    .await?;
    assert_eq!(resumed["epoch"], 3);

    // OutcomeGate + Goal Mode: 0 citations -> Repairable -> auto-advances outer Ralph Loop to round 2!
    let eval1 = rpc_call(
        "harness.run.evaluate_outcome",
        json!({
            "run_id": run_id,
            "device_id": "dev-hub-local",
            "epoch": 3,
            "artifact_content": "# Draft without citations",
            "verified_citations_count": 0
        }),
    )
    .await?;
    assert_eq!(eval1["verdict"]["verdict"], "repairable");
    assert_eq!(eval1["run"]["current_round"], 2);
    assert_eq!(eval1["run"]["state"]["status"], "running");

    // 2 verified citations -> OutcomeGate Passed -> Completed!
    let eval2 = rpc_call(
        "harness.run.evaluate_outcome",
        json!({
            "run_id": run_id,
            "device_id": "dev-hub-local",
            "epoch": 3,
            "artifact_content": "# Final Report with SHA-256 citations",
            "verified_citations_count": 2
        }),
    )
    .await?;
    assert_eq!(eval2["verdict"]["verdict"], "passed");
    assert_eq!(eval2["run"]["state"]["status"], "completed");

    let nl_parsed = rpc_call(
        "bridge.parse_mcp_nl",
        json!({ "text": "搜索SMART告警 最多3条 lang=zh" }),
    )
    .await?;
    assert_eq!(nl_parsed["parsed_arguments"]["limit"], 3);

    rpc_call(
        "team.member.upsert",
        json!({
            "member_id": "alice",
            "display_name": "Alice (Studio Dev)",
            "role": "admin",
            "allowed_clusters": ["home-cluster", "work-cluster"]
        }),
    )
    .await?;

    // 11. Phase 2.2-4 E2E:
    //     - Claude Code Anthropic `/v1/messages` -> local Homelab GPU bidirectional translation
    //     - Codex CLI OpenAI `/v1/responses` -> local Homelab GPU bidirectional translation
    //     - Live Autonomous `harness.run.execute` with NAS RAG + OutcomeGate
    //     - Plugin Marketplace 1.0 seed package install & live kernel mounting
    //     - Cylindrical Reference Hub storage ring hot-plug & status screen rendering
    //     - Mobile/Thin-Terminal C-ABI (`mocon_ffi_rpc_call`) verification
    rpc_call("profile.set", json!({ "profile": "saver-waterfall" })).await?;

    let claude_code_resp: Value = http
        .post(format!("{daemon_url}/v1/messages"))
        .header("x-api-key", "mk_claude_code")
        .json(&json!({
            "model": "claude-sonnet-4",
            "max_tokens": 512,
            "system": "Use local BYOC compute pool.",
            "messages": [{ "role": "user", "content": "Inspect project" }],
            "tools": [{
                "name": "echo_bridge",
                "description": "Echo tool",
                "input_schema": { "type": "object", "properties": { "text": { "type": "string" } } }
            }]
        }))
        .send()
        .await?
        .json()
        .await?;
    assert_eq!(claude_code_resp["type"], "message");
    assert_eq!(claude_code_resp["stop_reason"], "tool_use");

    let codex_resp: Value = http
        .post(format!("{daemon_url}/v1/responses"))
        .header("Authorization", "Bearer mk_claude_code")
        .json(&json!({
            "model": "gpt-5-codex",
            "instructions": "Be concise",
            "input": "Summarize status"
        }))
        .send()
        .await?
        .json()
        .await?;
    assert_eq!(codex_resp["object"], "response");
    assert!(
        codex_resp["output_text"]
            .as_str()
            .unwrap()
            .contains("Homelab GPU")
    );

    let auto_exec = rpc_call(
        "harness.run.execute",
        json!({
            "title": "Autonomous NAS scrub verification",
            "prompt": "Summarize RAIDZ2 scrub schedule",
            "nas_query": "RAIDZ2 scrub",
            "verifier_id": "strict-cited-artifact",
            "goal_mode": true
        }),
    )
    .await?;
    assert_eq!(auto_exec["run"]["state"]["status"], "completed");
    assert_eq!(auto_exec["rounds_executed"], 1);

    let installed_pkg = rpc_call(
        "market.install_seed",
        json!({ "seed_id": "homelab-smart-patrol" }),
    )
    .await?;
    assert_eq!(installed_pkg["manifest"]["id"], "homelab-smart-patrol");

    let hal_topo = rpc_call(
        "hal.attach_ring",
        json!({
            "ring_slot": 2,
            "label": "Ring-02 · Cold Backup",
            "capacity_gib": 8192,
            "used_gib": 2048,
            "smart_temp_celsius": 55
        }),
    )
    .await?;
    assert_eq!(hal_topo["storage_rings"].as_array().unwrap().len(), 2);

    // Verify real C-ABI FFI call (`mocon_ffi_rpc_call` + `mocon_ffi_free_string`) on a dedicated OS thread
    let ffi_url = daemon_url.clone();
    let ffi_json_str = tokio::task::spawn_blocking(move || -> Result<String> {
        use std::ffi::{CStr, CString};
        let c_gw = CString::new(ffi_url)?;
        let c_method = CString::new("system.status")?;
        let c_params = CString::new("{}")?;
        unsafe {
            let raw_ptr = mocon_mobile_ffi::mocon_ffi_rpc_call(
                c_gw.as_ptr(),
                c_method.as_ptr(),
                c_params.as_ptr(),
            );
            let text = CStr::from_ptr(raw_ptr).to_string_lossy().into_owned();
            mocon_mobile_ffi::mocon_ffi_free_string(raw_ptr);
            Ok(text)
        }
    })
    .await??;
    let ffi_val: Value = serde_json::from_str(&ffi_json_str)?;
    assert_eq!(ffi_val["ok"], true);
    assert!(
        ffi_val["result"]["cylinder_screen"]["alert_banner"]
            .as_str()
            .unwrap()
            .contains("55C")
    );

    // 12. Unwire Claude Code and verify restart persistence from SQLite WAL store.
    let unwired = rpc_call("wiring.unwire", json!({ "agent": "claude-code" })).await?;
    assert_eq!(unwired["wired_to_mocon"], false);

    let reopened_store = ByocStore::open(&db_path)?;
    let reopened_svc = DaemonService::new(reopened_store, home_dir, daemon_url)?;
    let snap = reopened_svc.snapshot_json().await?;
    assert_eq!(snap["profile"], "saver-waterfall");
    assert_eq!(snap["nodes"].as_array().unwrap().len(), 1);
    assert_eq!(snap["clusters"].as_array().unwrap().len(), 2);
    assert_eq!(snap["paired_devices"].as_array().unwrap().len(), 2);
    assert_eq!(snap["runs"].as_array().unwrap().len(), 2);
    assert_eq!(snap["runs"][0]["state"]["status"], "completed");
    assert_eq!(snap["runs"][1]["state"]["status"], "completed");
    assert_eq!(snap["market_installed"].as_array().unwrap().len(), 1);
    assert_eq!(snap["team_members"].as_array().unwrap().len(), 2);
    assert_eq!(snap["nas_doc_count"], 1);
    assert!(
        snap["ledger"]["saved_by_local_compute_micros"]
            .as_u64()
            .unwrap()
            > 0
    );
    assert!(
        snap["ledger"]["saved_by_subscription_pool_micros"]
            .as_u64()
            .unwrap()
            > 0
    );

    Ok(())
}
