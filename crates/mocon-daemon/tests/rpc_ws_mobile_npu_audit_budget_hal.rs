use anyhow::Result;
use axum::{
    Json, Router,
    body::Bytes,
    http::{HeaderMap, StatusCode},
    routing::post,
};
use futures_util::{SinkExt, StreamExt};
use mocon_daemon::DaemonService;
use mocon_mobile_ffi::MobileByocClient;
use mocon_plugin_market::scaffold_plugin;
use mocon_protocol::{JsonRpcRequest, JsonRpcResponse};
use mocon_security::verify_hitl_payload_hmac;
use mocon_store::ByocStore;
use mocon_system_hal::parse_npu_inventory_lines;
use reqwest::Client;
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::{net::TcpListener, sync::Mutex};
use tokio_tungstenite::tungstenite::Message;

async fn rpc_raw(http: &Client, base_url: &str, method: &str, params: Value) -> Result<JsonRpcResponse> {
    let req = JsonRpcRequest::new(json!(1), method, Some(params));
    let res: JsonRpcResponse = http
        .post(format!("{base_url}/rpc"))
        .json(&req)
        .send()
        .await?
        .json()
        .await?;
    Ok(res)
}

async fn rpc(http: &Client, base_url: &str, method: &str, params: Value) -> Result<Value> {
    let res = rpc_raw(http, base_url, method, params).await?;
    if let Some(err) = res.error {
        anyhow::bail!("RPC {method} error ({}): {}", err.code, err.message);
    }
    Ok(res.result.unwrap_or(Value::Null))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn rpc_ws_hooks_verifier_mobile_on_device_compute_npu_smart_verifiable_audit_and_budget_alerts_e2e()
-> Result<()> {
    let tmp = tempfile::tempdir()?;
    let home_dir = tmp.path().join("home");
    std::fs::create_dir_all(&home_dir)?;

    // =========================================================================
    // 1. Verify Go Official Plugin SDK & `go-rpc` Marketplace Scaffolding
    // =========================================================================
    let go_pkg_dir = tmp.path().join("go-quota-probe");
    let go_audit = scaffold_plugin(&go_pkg_dir, "go-quota-probe", "go-rpc")?;
    assert_eq!(go_audit.manifest.id, "go-quota-probe");
    assert!(go_pkg_dir.join("main.go").is_file());

    // =========================================================================
    // 2. Spin up Tier-2 WebSocket (`ws://`) Out-of-Process JSON-RPC 2.0 Plugin Server
    //    declaring `tools`, `hook_points: ["cluster-pre-handoff"]`, & `verifier_ids`
    // =========================================================================
    let ws_listener = TcpListener::bind("127.0.0.1:0").await?;
    let ws_addr = ws_listener.local_addr()?;
    tokio::spawn(async move {
        if let Ok((tcp, _)) = ws_listener.accept().await
            && let Ok(ws) = tokio_tungstenite::accept_async(tcp).await
        {
            let (mut sink, mut source) = ws.split();
            while let Some(Ok(msg)) = source.next().await {
                let Some(text) = (match msg {
                    Message::Text(t) => Some(t.to_string()),
                    _ => None,
                }) else {
                    continue;
                };
                let Ok(req) = serde_json::from_str::<JsonRpcRequest>(&text) else {
                    continue;
                };
                let params = req.params.unwrap_or_else(|| json!({}));
                let result = match req.method.as_str() {
                    "mocon.plugin.describe" => json!({
                        "id": "ws-policy-and-verifier",
                        "title": "WebSocket Tier-2 Policy & Verifier Daemon",
                        "version": "0.1.0",
                        "capabilities": ["ws.tier2.bridge"],
                        "hook_points": ["cluster-pre-handoff"],
                        "verifier_ids": ["ws-deliverable-check"],
                        "tools": [{
                            "name": "ws_echo_tool",
                            "description": "Echo tool served over WebSocket JSON-RPC 2.0",
                            "single_string_bridge": true,
                            "input_schema": {
                                "type": "object",
                                "properties": { "text": { "type": "string" } }
                            }
                        }]
                    }),
                    "mocon.hook.intercept" => {
                        let target = params["payload"]["target_device_id"]
                            .as_str()
                            .unwrap_or("");
                        if target == "forbidden-device" {
                            json!({
                                "decision": "deny",
                                "reason": "WebSocket Tier-2 hook vetoed target"
                            })
                        } else {
                            json!({ "decision": "allow" })
                        }
                    }
                    "mocon.verifier.evaluate" => {
                        let content = params["artifact"]["content"]
                            .as_str()
                            .unwrap_or("");
                        if content.contains("WS_APPROVED") {
                            json!({
                                "passed": true,
                                "evidence_summary": "Verified by out-of-process WebSocket Tier-2 verifier"
                            })
                        } else {
                            json!({
                                "passed": false,
                                "reason": "missing WS_APPROVED marker",
                                "failure_signature": "ws-missing-marker"
                            })
                        }
                    }
                    _ => json!({ "ok": true }),
                };
                let resp = JsonRpcResponse {
                    jsonrpc: "2.0".to_owned(),
                    id: req.id,
                    result: Some(result),
                    error: None,
                };
                let _ = sink
                    .send(Message::Text(serde_json::to_string(&resp).unwrap().into()))
                    .await;
            }
        }
    });

    // =========================================================================
    // 3. Spin up Mock BYOK Cloud Provider & Signed Webhook Alert Collector
    // =========================================================================
    let received_webhooks: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
    let wh_clone = received_webhooks.clone();
    let wh_secret = "mocon-budget-hmac-secret-2026";

    let mock_cloud_app = Router::new()
        .route(
            "/v1/chat/completions",
            post(|Json(body): Json<Value>| async move {
                Json(json!({
                    "id": "chatcmpl-byok-budget",
                    "model": body["model"],
                    "choices": [{
                        "index": 0,
                        "message": { "role": "assistant", "content": "Paid BYOK fallback reply" },
                        "finish_reason": "stop"
                    }],
                    "usage": { "prompt_tokens": 20, "completion_tokens": 15, "total_tokens": 35 }
                }))
            }),
        )
        .route(
            "/webhook/budget",
            post(move |headers: HeaderMap, raw: Bytes| {
                let wh = wh_clone.clone();
                async move {
                    let sig = headers
                        .get("x-mocon-hitl-signature")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("");
                    assert!(
                        verify_hitl_payload_hmac(wh_secret, &raw, sig),
                        "Budget alert webhook must carry valid HMAC-SHA256 signature"
                    );
                    let val: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
                    wh.lock().await.push(val);
                    StatusCode::OK
                }
            }),
        );
    let cloud_listener = TcpListener::bind("127.0.0.1:0").await?;
    let cloud_addr = cloud_listener.local_addr()?;
    tokio::spawn(async move {
        let _ = axum::serve(cloud_listener, mock_cloud_app).await;
    });

    // =========================================================================
    // 4. Spin up Mocon BYOC Hub
    // =========================================================================
    let hub_listener = TcpListener::bind("127.0.0.1:0").await?;
    let hub_addr = hub_listener.local_addr()?;
    let base_url = format!("http://{hub_addr}");
    let store = ByocStore::open(&tmp.path().join("hub.sqlite3"))?;
    let svc = DaemonService::new(store, home_dir, base_url.clone())?;
    tokio::spawn(async move {
        let _ = axum::serve(hub_listener, svc.router()).await;
    });

    let http = Client::builder().no_proxy().build()?;

    // Confirm `sdk.export_abi` includes Go SDK stub alongside WIT, OpenRPC, TS, and Python
    let sdk_abi = rpc(&http, &base_url, "sdk.export_abi", json!({})).await?;
    let go_sdk = sdk_abi["go_sdk"].as_str().unwrap_or_default();
    assert!(go_sdk.contains("package moconsdk") && go_sdk.contains("ServeStdio"));

    // =========================================================================
    // 5. Connect WebSocket Tier-2 Plugin & Test Remote Hook + Remote OutcomeVerifier
    // =========================================================================
    let ws_mounted = rpc(
        &http,
        &base_url,
        "plugins.connect_rpc_endpoint",
        json!({
            "endpoint": format!("ws://{ws_addr}"),
        }),
    )
    .await?;
    assert_eq!(ws_mounted["plugin_id"], "ws-policy-and-verifier");
    assert_eq!(ws_mounted["hooks"], 1);
    assert_eq!(ws_mounted["verifiers"], 1);

    // Pair an Android companion phone via Zero-Scan 6-digit short code
    let sc = rpc(&http, &base_url, "fabric.pair.create_short_code", json!({})).await?;
    let short_code = sc["short_code"].as_str().unwrap();
    let (mobile_client, mobile_secret) = MobileByocClient::pair_with_short_code(
        &base_url,
        short_code,
        "Pixel 9 Pro NPU Companion",
        "mobile-android",
        &["push.approval", "npu.inference"],
    )
    .await?;

    let ws_run = rpc(
        &http,
        &base_url,
        "harness.run.create",
        json!({
            "title": "Test WS Tier-2 Hook & Verifier",
            "verifier_id": "ws-deliverable-check",
            "goal_mode": true,
        }),
    )
    .await?;
    let ws_run_id = ws_run["run_id"].as_str().unwrap();

    // Handoff to `"forbidden-device"` is vetoed by the WebSocket Tier-2 `ClusterPreHandoff` hook!
    let ws_vetoed = rpc_raw(
        &http,
        &base_url,
        "harness.run.handoff",
        json!({
            "run_id": ws_run_id,
            "target_device_id": "forbidden-device",
            "expected_epoch": 1,
        }),
    )
    .await?;
    assert!(
        ws_vetoed
            .error
            .as_ref()
            .is_some_and(|e| e.message.contains("WebSocket Tier-2 hook vetoed target")),
        "WebSocket Tier-2 hook must intercept ClusterPreHandoff"
    );

    // Handoff to our paired mobile phone succeeds (`epoch` -> 2)!
    let ws_allowed = rpc(
        &http,
        &base_url,
        "harness.run.handoff",
        json!({
            "run_id": ws_run_id,
            "target_device_id": mobile_secret.device_id,
            "expected_epoch": 1,
        }),
    )
    .await?;
    assert_eq!(ws_allowed["epoch"], 2);

    // Evaluate outcome via WebSocket Tier-2 `OutcomeVerifier` (`mocon.verifier.evaluate`)
    let ws_fail = rpc(
        &http,
        &base_url,
        "harness.run.evaluate_outcome",
        json!({
            "run_id": ws_run_id,
            "device_id": mobile_secret.device_id,
            "epoch": 2,
            "artifact_content": "Draft without marker",
        }),
    )
    .await?;
    assert_eq!(ws_fail["verdict"]["verdict"], "repairable");

    let ws_pass = rpc(
        &http,
        &base_url,
        "harness.run.evaluate_outcome",
        json!({
            "run_id": ws_run_id,
            "device_id": mobile_secret.device_id,
            "epoch": 2,
            "artifact_content": "Final deliverable [WS_APPROVED]",
        }),
    )
    .await?;
    assert_eq!(ws_pass["verdict"]["verdict"], "passed");
    assert_eq!(ws_pass["run"]["state"]["status"], "completed");

    // Cleanly unmount WebSocket Tier-2 plugin
    rpc(
        &http,
        &base_url,
        "plugins.unmount",
        json!({ "plugin_id": "ws-policy-and-verifier" }),
    )
    .await?;

    // =========================================================================
    // 6. Mobile On-Device NPU Pull-Worker Compute Pool (`$0` Tier-1 Behind NAT)
    // =========================================================================
    let reg_node = mobile_client
        .register_on_device_model(
            &mobile_secret.device_bearer_token,
            "gemini-nano-aicore-3b",
            16_384,
            true,
        )
        .await?;
    assert!(
        reg_node["endpoint_url"]
            .as_str()
            .unwrap()
            .starts_with("mocon-mobile-pull://")
    );

    // Spawn background mobile NPU worker polling `/v1/mobile/compute/poll`
    let worker_client = MobileByocClient::new(&base_url)?;
    let worker_tok = mobile_secret.device_bearer_token.clone();
    let mobile_worker = tokio::spawn(async move {
        for _ in 0..50 {
            if let Ok(jobs) = worker_client.poll_edge_compute_jobs(&worker_tok).await
                && let Some(job) = jobs.first()
                && let Some(job_id) = job["job_id"].as_str()
            {
                let _ = worker_client
                    .submit_edge_compute_reply(
                        &worker_tok,
                        job_id,
                        "Served by mobile on-device NPU at $0 cost!",
                        16,
                        12,
                    )
                    .await;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
    });

    // Route under `Privacy-Strict` directly to the phone's on-device NPU model!
    let mobile_chat_resp = http
        .post(format!("{base_url}/v1/chat/completions"))
        .json(&json!({
            "model": "auto",
            "_mocon_privacy_strict": true,
            "messages": [{ "role": "user", "content": "Summarize offline meeting note on phone NPU" }]
        }))
        .send()
        .await?;
    assert_eq!(
        mobile_chat_resp
            .headers()
            .get("x-mocon-tier")
            .and_then(|v| v.to_str().ok()),
        Some("LocalZeroCost")
    );
    let mobile_chat_json: Value = mobile_chat_resp.json().await?;
    assert_eq!(
        mobile_chat_json["choices"][0]["message"]["content"],
        "Served by mobile on-device NPU at $0 cost!"
    );
    assert_eq!(
        mobile_chat_json["mocon_served_by_device"],
        mobile_secret.device_id
    );
    let _ = mobile_worker.await;

    // =========================================================================
    // 7. Scoped Virtual Key Budget Threshold Signed Webhook + Mobile Sentinel Alert
    // =========================================================================
    rpc(
        &http,
        &base_url,
        "security.hitl.upsert_webhook",
        json!({
            "channel_id": "finops-sentinel",
            "platform": "generic",
            "webhook_url": format!("http://{cloud_addr}/webhook/budget"),
            "shared_secret": wh_secret,
            "enabled": true,
        }),
    )
    .await?;

    rpc(
        &http,
        &base_url,
        "billing.upsert_member",
        json!({
            "member_id": "byok-frontier-cloud",
            "model": "frontier-cloud-pro",
            "tier": "pay-per-token-byok",
            "endpoint_url": format!("http://{cloud_addr}/v1/"),
        }),
    )
    .await?;

    rpc(
        &http,
        &base_url,
        "billing.upsert_key",
        json!({
            "key_id": "mk_tiny_budget",
            "label": "Budget Guarded Agent",
            "daily_budget_micros": 100,
            "allowed_models": ["frontier-cloud-pro"],
        }),
    )
    .await?;

    // 35 tokens at $4/1M = 140 micros >= 100 micros daily cap -> triggers 100% budget alert!
    let byok_res = http
        .post(format!("{base_url}/v1/chat/completions"))
        .bearer_auth("mk_tiny_budget")
        .json(&json!({
            "model": "frontier-cloud-pro",
            "messages": [{ "role": "user", "content": "Run frontier task" }]
        }))
        .send()
        .await?;
    assert_eq!(byok_res.status(), StatusCode::OK);

    assert!(
        !received_webhooks.lock().await.is_empty(),
        "Crossing virtual key budget threshold must dispatch HMAC-signed billing.budget_threshold webhook"
    );

    let inbox = mobile_client
        .poll_mobile_inbox(&mobile_secret.device_bearer_token)
        .await?;
    assert!(
        inbox["budget_alerts"]
            .as_array()
            .is_some_and(|arr| arr.iter().any(|a| a["key_id"] == "mk_tiny_budget")),
        "Mobile sentinel inbox must surface virtual key budget threshold alerts"
    );

    // Subsequent paid BYOK call with exhausted `mk_tiny_budget` is hard-gated by the budget circuit-breaker!
    let gated_res = http
        .post(format!("{base_url}/v1/chat/completions"))
        .bearer_auth("mk_tiny_budget")
        .json(&json!({
            "model": "frontier-cloud-pro",
            "messages": [{ "role": "user", "content": "Second call after cap" }]
        }))
        .send()
        .await?;
    assert!(
        matches!(
            gated_res.status(),
            StatusCode::SERVICE_UNAVAILABLE | StatusCode::PAYMENT_REQUIRED
        ),
        "Exhausted virtual key daily BYOK budget must block paid cloud routing, got {}",
        gated_res.status()
    );

    // =========================================================================
    // 8. Phase 4 NPU Inventory, `smartctl -j` SMART Parser, Dock Fault & Verifiable Audit Export
    // =========================================================================
    let npus = parse_npu_inventory_lines("DRIVER=amdxdna\nDRIVER=intel_vpu\n");
    assert_eq!(npus.len(), 2);
    assert_eq!(npus[0].vendor, "AMD");
    assert_eq!(npus[0].tops_estimate, Some(50));
    assert_eq!(npus[1].vendor, "Intel");

    let smart_rep = rpc(
        &http,
        &base_url,
        "hal.smart.inspect_json",
        json!({
            "apply_to_ring_slot": 2,
            "smartctl_json": serde_json::to_string(&json!({
                "model_name": "Samsung SSD 990 PRO 4TB",
                "temperature": { "current": 55 },
                "power_on_time": { "hours": 1420 },
                "nvme_smart_health_information_log": { "percentage_used": 2 },
                "smart_status": { "passed": true }
            }))?
        }),
    )
    .await?;
    assert_eq!(smart_rep["temperature_celsius"], 55);
    assert_eq!(smart_rep["smart_passed"], true);

    let snap_hot = rpc(&http, &base_url, "system.status", json!({})).await?;
    assert!(
        snap_hot["cylinder_screen"]["alert_banner"]
            .as_str()
            .unwrap_or("")
            .contains("55C"),
        "Applying 55C smartctl JSON to Ring Slot 2 must raise SMART thermal alert on cylinder screen"
    );

    rpc(&http, &base_url, "hal.detach_ring", json!({ "ring_slot": 2 })).await?;
    rpc(
        &http,
        &base_url,
        "hal.dock.set_status",
        json!({ "healthy": false }),
    )
    .await?;
    let snap_dock = rpc(&http, &base_url, "system.status", json!({})).await?;
    assert_eq!(
        snap_dock["cylinder_screen"]["alert_banner"],
        "DOCK BUS LINK FAULT"
    );

    // Export offline-verifiable SHA-256 audit chain bundle & verify tampering detection
    let mut audit_bundle = rpc(&http, &base_url, "audit.export_verifiable", json!({})).await?;
    assert_eq!(audit_bundle["chain_valid_at_export"], true);
    assert!(audit_bundle["total_records"].as_u64().unwrap_or(0) >= 5);

    let check_ok = rpc(
        &http,
        &base_url,
        "audit.verify_export_bundle",
        json!({ "bundle": audit_bundle }),
    )
    .await?;
    assert_eq!(check_ok["valid"], true);

    // Tamper with a historical audit summary and confirm cryptographic rejection!
    audit_bundle["entries"][0]["summary"] = Value::String("FORGED_SUMMARY".to_owned());
    let check_tampered = rpc(
        &http,
        &base_url,
        "audit.verify_export_bundle",
        json!({ "bundle": audit_bundle }),
    )
    .await?;
    assert_eq!(
        check_tampered["valid"], false,
        "Tampering with any historical entry in exported audit bundle must fail SHA-256 chain verification"
    );

    Ok(())
}
