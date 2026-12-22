use anyhow::Result;
use axum::{
    Json, Router,
    body::Bytes,
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use mocon_daemon::DaemonService;
use mocon_protocol::{JsonRpcRequest, JsonRpcResponse};
use mocon_security::verify_hitl_payload_hmac;
use mocon_store::ByocStore;
use reqwest::Client;
use serde_json::{Value, json};
use std::{path::Path, sync::Arc};
use tokio::{net::TcpListener, sync::Mutex};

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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn hooks_9point_prober_tps_responses_diag_encrypted_backup_verifiers_and_private_market_e2e()
-> Result<()> {
    let tmp = tempfile::tempdir()?;
    let home_a = tmp.path().join("home-a");
    let home_b = tmp.path().join("home-b");
    std::fs::create_dir_all(&home_a)?;
    std::fs::create_dir_all(&home_b)?;

    // =========================================================================
    // 1. Mock Responses-Only Compute Engine (`/v1/chat/completions` -> 404, `/v1/responses` -> 200)
    //    + HTTP Readback Target Endpoint (`/healthz/ui` -> 200)
    //    + Signed Webhook Receiver (`/webhook/alerts`)
    // =========================================================================
    let received_webhooks: Arc<Mutex<Vec<(String, Value)>>> = Arc::new(Mutex::new(Vec::new()));
    let webhooks_clone = received_webhooks.clone();
    let webhook_secret = "mocon-alert-hmac-secret-2026";

    let mock_engine_app = Router::new()
        .route(
            "/v1/models",
            get(|| async {
                Json(json!({
                    "object": "list",
                    "data": [{ "id": "codex-responses-local-7b", "object": "model" }]
                }))
            }),
        )
        .route(
            "/v1/chat/completions",
            post(|| async {
                (
                    StatusCode::NOT_FOUND,
                    Json(json!({ "error": "this engine only speaks /v1/responses" })),
                )
            }),
        )
        .route(
            "/v1/responses",
            post(|Json(body): Json<Value>| async move {
                let model = body
                    .get("model")
                    .and_then(Value::as_str)
                    .unwrap_or("codex-responses-local-7b");
                Json(json!({
                    "id": "resp_diag_ok_1",
                    "object": "response",
                    "model": model,
                    "output": [{
                        "type": "message",
                        "role": "assistant",
                        "content": [{
                            "type": "output_text",
                            "text": "Auto-remediated response from /v1/responses engine!"
                        }]
                    }],
                    "usage": {
                        "input_tokens": 14,
                        "output_tokens": 32,
                        "total_tokens": 46
                    }
                }))
            }),
        )
        .route(
            "/healthz/ui",
            get(|| async { (StatusCode::OK, "<html><body>MOCON_READBACK_OK v2</body></html>") }),
        )
        .route(
            "/webhook/alerts",
            post(move |headers: HeaderMap, raw: Bytes| {
                let wh = webhooks_clone.clone();
                async move {
                    let sig = headers
                        .get("x-mocon-hitl-signature")
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("");
                    assert!(
                        verify_hitl_payload_hmac(webhook_secret, &raw, sig),
                        "Webhook alert must carry valid HMAC-SHA256 signature"
                    );
                    let parsed: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
                    wh.lock().await.push((sig.to_owned(), parsed));
                    StatusCode::OK
                }
            }),
        );

    let engine_listener = TcpListener::bind("127.0.0.1:0").await?;
    let engine_addr = engine_listener.local_addr()?;
    tokio::spawn(async move {
        let _ = axum::serve(engine_listener, mock_engine_app).await;
    });

    // Ephemeral second compute node that we will shut down to trigger `node_offline_alert`!
    let ephemeral_app = Router::new()
        .route(
            "/v1/models",
            get(|| async {
                Json(json!({
                    "object": "list",
                    "data": [{ "id": "ephemeral-lan-model", "object": "model" }]
                }))
            }),
        )
        .route(
            "/v1/chat/completions",
            post(|| async {
                Json(json!({
                    "id": "chatcmpl-eph",
                    "choices": [{ "index": 0, "message": { "role": "assistant", "content": "ok" }, "finish_reason": "stop" }],
                    "usage": { "prompt_tokens": 4, "completion_tokens": 8, "total_tokens": 12 }
                }))
            }),
        );
    let eph_listener = TcpListener::bind("127.0.0.1:0").await?;
    let eph_addr = eph_listener.local_addr()?;
    let eph_task = tokio::spawn(async move {
        let _ = axum::serve(eph_listener, ephemeral_app).await;
    });

    // =========================================================================
    // 2. Spin up Primary Hub (Daemon A) & Secondary Peer Hub (Daemon B)
    // =========================================================================
    let listener_a = TcpListener::bind("127.0.0.1:0").await?;
    let addr_a = listener_a.local_addr()?;
    let base_a = format!("http://{addr_a}");
    let store_a = ByocStore::open(&tmp.path().join("hub-a.sqlite3"))?;
    let svc_a = DaemonService::new(store_a, home_a, base_a.clone())?;
    tokio::spawn(async move {
        let _ = axum::serve(listener_a, svc_a.router()).await;
    });

    let listener_b = TcpListener::bind("127.0.0.1:0").await?;
    let addr_b = listener_b.local_addr()?;
    let base_b = format!("http://{addr_b}");
    let store_b = ByocStore::open(&tmp.path().join("hub-b.sqlite3"))?;
    let svc_b = DaemonService::new(store_b, home_b, base_b.clone())?;
    tokio::spawn(async move {
        let _ = axum::serve(listener_b, svc_b.router()).await;
    });

    let http = Client::builder().no_proxy().build()?;

    // =========================================================================
    // 3. Verify `HookPoint::SecurityPreAuthorize` via Team RBAC Plugin
    // =========================================================================
    rpc(
        &http,
        &base_a,
        "team.member.upsert",
        json!({
            "member_id": "auditor-alice",
            "display_name": "Alice Auditor",
            "role": "auditor",
        }),
    )
    .await?;

    // Auditor can read telemetry (`system.status`), but cannot mutate pool (`profile.set`)
    let read_ok = rpc(
        &http,
        &base_a,
        "system.status",
        json!({ "actor": "auditor-alice" }),
    )
    .await?;
    assert!(read_ok["gateway_url"].as_str().is_some());

    let denied_mutate = rpc_raw(
        &http,
        &base_a,
        "profile.set",
        json!({ "actor": "auditor-alice", "profile": "max-frontier" }),
    )
    .await?;
    assert!(
        denied_mutate.error.is_some(),
        "SecurityPreAuthorize hook must deny Auditor mutation on profile.set"
    );

    // =========================================================================
    // 4. Verify Prober `throughput_tps` + `/v1/responses` Auto-Diagnosis & Gateway Remediation
    // =========================================================================
    let probed_node = rpc(
        &http,
        &base_a,
        "pool.onboard",
        json!({
            "url": format!("http://{engine_addr}/v1"),
            "display_name": "Responses-Only Local Engine",
        }),
    )
    .await?;
    let diag = probed_node["protocol_diagnostic"]
        .as_str()
        .unwrap_or_default();
    assert!(
        diag.contains("/v1/responses"),
        "Prober must auto-diagnose /v1/responses protocol suffix mismatch, got: {diag}"
    );
    assert!(
        probed_node["throughput_tps"].as_f64().unwrap_or(0.0) > 0.0,
        "Prober must measure positive tok/s throughput"
    );

    // Mount a WASM `HookInterceptor` onto `GatewayPostResponse` that records invocation in SQLite KV!
    let post_resp_wat = r#"(module
      (import "mocon_host" "kv_set" (func $kv_set (param i32 i32 i32 i32) (result i32)))
      (memory (export "memory") 1)
      (data (i32.const 16) "post_resp_fired")
      (data (i32.const 48) "yes")
      (data (i32.const 96) "{\"action\":\"continue\"}")
      (func (export "buffer") (result i32) i32.const 512)
      (func (export "intercept_hook") (param $len i32) (result i32)
        (drop (call $kv_set (i32.const 16) (i32.const 15) (i32.const 48) (i32.const 3)))
        (memory.copy (i32.const 512) (i32.const 96) (i32.const 21))
        i32.const 21)
    )"#;
    rpc(
        &http,
        &base_a,
        "plugin.wasm.mount",
        json!({
            "plugin_id": "wasm-post-response-observer",
            "slot": "hook-interceptor",
            "hook_point": "gateway-post-response",
            "wat": post_resp_wat,
        }),
    )
    .await?;

    // Send standard OpenAI `/v1/chat/completions` request -> transparently routed & translated to `/v1/responses`!
    let chat_res: Value = http
        .post(format!("{base_a}/v1/chat/completions"))
        .json(&json!({
            "model": "auto",
            "messages": [{ "role": "user", "content": "test responses auto-remediation" }]
        }))
        .send()
        .await?
        .json()
        .await?;
    assert_eq!(
        chat_res["choices"][0]["message"]["content"],
        "Auto-remediated response from /v1/responses engine!"
    );

    // Confirm `HookPoint::GatewayPostResponse` executed our WASM hook interceptor!
    let kv_check = rpc(
        &http,
        &base_a,
        "plugin.kv.get",
        json!({
            "plugin_id": "wasm-post-response-observer",
            "key": "post_resp_fired",
        }),
    )
    .await?;
    assert_eq!(kv_check["value"], "yes");

    // =========================================================================
    // 5. Verify `ClusterPreHandoff` Hook + `structured-json-deliverable` & `http-readback-verified`
    // =========================================================================
    // Pair a peer worker device onto Daemon A
    let sc = rpc(&http, &base_a, "fabric.pair.create_short_code", json!({})).await?;
    let code = sc["short_code"].as_str().unwrap().to_owned();
    let _ = mocon_mobile_ffi::MobileByocClient::pair_with_short_code(
        &base_a,
        &code,
        "Peer Mac Worker",
        "mobile-android",
        &["shell"],
    )
    .await?;
    let snap_devs = rpc(&http, &base_a, "system.status", json!({})).await?;
    let peer_dev_id = snap_devs["paired_devices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["device_id"] != "dev-hub-local")
        .and_then(|d| d["device_id"].as_str())
        .unwrap()
        .to_owned();

    let json_run = rpc(
        &http,
        &base_a,
        "harness.run.create",
        json!({
            "title": "Structured JSON Config Generation",
            "verifier_id": "structured-json-deliverable",
            "goal_mode": true,
            "local_compute_only_repairs": true,
        }),
    )
    .await?;
    let json_run_id = json_run["run_id"].as_str().unwrap().to_owned();
    assert_eq!(
        json_run["acceptance"]["goal_mode"]["local_compute_only_repairs"],
        true
    );

    // Mount a WASM `ClusterPreHandoff` blocker, confirm handoff is blocked, then unmount and handoff!
    let deny_handoff_wat = r#"(module
      (memory (export "memory") 1)
      (data (i32.const 32) "{\"action\":\"deny\",\"reason\":\"maintenance freeze\"}")
      (func (export "buffer") (result i32) i32.const 512)
      (func (export "intercept_hook") (param $len i32) (result i32)
        (memory.copy (i32.const 512) (i32.const 32) (i32.const 47))
        i32.const 47)
    )"#;
    rpc(
        &http,
        &base_a,
        "plugin.wasm.mount",
        json!({
            "plugin_id": "wasm-handoff-freeze",
            "slot": "hook-interceptor",
            "hook_point": "cluster-pre-handoff",
            "wat": deny_handoff_wat,
        }),
    )
    .await?;

    let blocked_handoff = rpc_raw(
        &http,
        &base_a,
        "harness.run.handoff",
        json!({
            "run_id": json_run_id,
            "target_device_id": peer_dev_id,
            "expected_epoch": 1,
        }),
    )
    .await?;
    assert!(
        blocked_handoff.error.is_some(),
        "ClusterPreHandoff WASM hook must block handoff during freeze"
    );

    rpc(
        &http,
        &base_a,
        "plugins.unmount",
        json!({ "plugin_id": "wasm-handoff-freeze" }),
    )
    .await?;

    let handed = rpc(
        &http,
        &base_a,
        "harness.run.handoff",
        json!({
            "run_id": json_run_id,
            "target_device_id": peer_dev_id,
            "expected_epoch": 1,
        }),
    )
    .await?;
    assert_eq!(handed["epoch"], 2);

    // Commit `required_json_fields` onto `json_run_id`
    rpc(
        &http,
        &base_a,
        "harness.run.commit_step",
        json!({
            "run_id": json_run_id,
            "device_id": peer_dev_id,
            "epoch": 2,
            "summary": "Declare required JSON schema keys",
            "scoped_state": {
                "required_json_fields": ["service", "healthy"]
            }
        }),
    )
    .await?;

    // Missing `healthy` key -> Repairable
    let eval_incomplete = rpc(
        &http,
        &base_a,
        "harness.run.evaluate_outcome",
        json!({
            "run_id": json_run_id,
            "device_id": peer_dev_id,
            "epoch": 2,
            "artifact_content": "{\"service\":\"nas-vault\"}",
        }),
    )
    .await?;
    assert_eq!(eval_incomplete["verdict"]["verdict"], "repairable");

    // Valid fenced JSON with all required keys -> Passed & Completed!
    let eval_passed = rpc(
        &http,
        &base_a,
        "harness.run.evaluate_outcome",
        json!({
            "run_id": json_run_id,
            "device_id": peer_dev_id,
            "epoch": 2,
            "artifact_content": "```json\n{\"service\":\"nas-vault\",\"healthy\":true}\n```",
        }),
    )
    .await?;
    assert_eq!(eval_passed["verdict"]["verdict"], "passed");
    assert_eq!(eval_passed["run"]["state"]["status"], "completed");

    // HTTP Readback Outcome Verifier E2E
    let http_run = rpc(
        &http,
        &base_a,
        "harness.run.create",
        json!({
            "title": "Verify Live Web Service Readback",
            "verifier_id": "http-readback-verified",
        }),
    )
    .await?;
    let http_run_id = http_run["run_id"].as_str().unwrap();

    let readback_receipt = rpc(
        &http,
        &base_a,
        "workflows.verify_http_readback",
        json!({
            "url": format!("http://{engine_addr}/healthz/ui"),
            "expect_contains": ["MOCON_READBACK_OK"],
            "run_id": http_run_id,
        }),
    )
    .await?;
    assert_eq!(readback_receipt["passed"], true);

    let http_eval = rpc(
        &http,
        &base_a,
        "harness.run.evaluate_outcome",
        json!({
            "run_id": http_run_id,
            "device_id": "dev-hub-local",
            "epoch": 1,
            "artifact_content": "Deployment verified via HTTP 200 readback.",
        }),
    )
    .await?;
    assert_eq!(http_eval["verdict"]["verdict"], "passed");
    assert_eq!(http_eval["run"]["state"]["status"], "completed");

    // =========================================================================
    // 6. Verify Node Offline Alert Webhook + ChaCha20-Poly1305 Encrypted Backup Restore
    // =========================================================================
    rpc(
        &http,
        &base_a,
        "security.hitl.upsert_webhook",
        json!({
            "channel_id": "ops-alerts",
            "platform": "generic",
            "webhook_url": format!("http://{engine_addr}/webhook/alerts"),
            "shared_secret": webhook_secret,
            "enabled": true,
        }),
    )
    .await?;

    let _eph_node = rpc(
        &http,
        &base_a,
        "pool.onboard",
        json!({
            "url": format!("http://{eph_addr}/v1"),
            "display_name": "Ephemeral Homelab Box",
        }),
    )
    .await?;

    // Drop the ephemeral compute node offline and run `pool.health_check`
    eph_task.abort();
    tokio::time::sleep(std::time::Duration::from_millis(80)).await;
    let health_out = rpc(&http, &base_a, "pool.health_check", json!({})).await?;
    assert!(health_out["checked_nodes"].as_u64().unwrap_or(0) >= 2);
    assert!(
        !received_webhooks.lock().await.is_empty(),
        "Stopping a compute node must dispatch an HMAC-signed compute.node_offline webhook alert"
    );

    // Seed a private NAS document on Daemon A, export passphrase-encrypted backup, and restore onto Daemon B!
    rpc(
        &http,
        &base_a,
        "rag.upsert",
        json!({
            "path": "vault/disaster-recovery.md",
            "content": "ChaCha20-Poly1305 encrypted control-plane snapshot marker 994411.",
        }),
    )
    .await?;

    let enc_backup = rpc(
        &http,
        &base_a,
        "system.backup.export_encrypted",
        json!({ "passphrase": "homelab-master-passphrase-2026" }),
    )
    .await?;
    assert_eq!(enc_backup["format"], "mocon-enc-backup-v1");
    assert_eq!(enc_backup["key_mode"], "passphrase-pbkdf2");

    // Wrong passphrase on Daemon B must fail AEAD authentication
    let wrong_pw = rpc_raw(
        &http,
        &base_b,
        "system.backup.import_encrypted",
        json!({
            "encrypted_bundle": enc_backup,
            "passphrase": "wrong-passphrase",
        }),
    )
    .await?;
    assert!(
        wrong_pw.error.is_some(),
        "Wrong passphrase must fail ChaCha20-Poly1305 AEAD decryption"
    );

    // Correct passphrase restores full control-plane state onto Daemon B
    let restored = rpc(
        &http,
        &base_b,
        "system.backup.import_encrypted",
        json!({
            "encrypted_bundle": enc_backup,
            "passphrase": "homelab-master-passphrase-2026",
        }),
    )
    .await?;
    assert_eq!(restored["restored"], true);

    let rag_on_b = rpc(
        &http,
        &base_b,
        "rag.query",
        json!({ "query": "994411", "top_k": 1 }),
    )
    .await?;
    assert_eq!(
        rag_on_b[0]["document_path"],
        "vault/disaster-recovery.md",
        "Encrypted backup restore must rehydrate NAS Vault documents on peer Hub B"
    );

    // =========================================================================
    // 7. Migrate All 60 Workspace `plugins/*` Packages & Sync Over Private Team Registry Feed
    // =========================================================================
    let workspace_plugins_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins");
    let mig = rpc(
        &http,
        &base_a,
        "market.import_legacy_dir",
        json!({ "dir": workspace_plugins_dir.to_string_lossy() }),
    )
    .await?;
    let migrated_cnt = mig["migrated_count"].as_u64().unwrap_or(0);
    assert!(
        migrated_cnt >= 59,
        "Expected all 59 workspace plugins/* directories to migrate cleanly, got {migrated_cnt}"
    );

    // Fetch live `GET /v1/market/registry.json` hosted by Daemon A
    let feed_json: Value = http
        .get(format!("{base_a}/v1/market/registry.json"))
        .send()
        .await?
        .json()
        .await?;
    assert!(
        feed_json["packages"].as_array().unwrap().len() >= 59,
        "Hosted private registry feed must expose all migrated packages"
    );

    let target_pkg_id = mig["plugin_ids"][0]
        .as_str()
        .expect("at least one migrated plugin_id")
        .to_owned();

    // Sync a specific package (`target_pkg_id`) from Daemon A's private registry onto Daemon B and confirm hot-mount!
    let synced = rpc(
        &http,
        &base_b,
        "market.private_source.sync",
        json!({
            "registry_url": format!("{base_a}/v1/market/registry.json"),
            "plugin_id": target_pkg_id,
        }),
    )
    .await?;
    assert_eq!(synced["synced_count"], 1);
    assert_eq!(synced["mounted_ids"][0], target_pkg_id);

    let status_b = rpc(&http, &base_b, "system.status", json!({})).await?;
    let mounted_on_b = status_b["plugins"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["id"] == target_pkg_id);
    assert!(
        mounted_on_b,
        "Synced private registry plugin must be hot-mounted onto Hub B's zero-privilege kernel"
    );

    Ok(())
}
