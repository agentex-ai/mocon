use anyhow::Result;
use axum::{
    Json, Router,
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use mocon_daemon::DaemonService;
use mocon_mobile_ffi::{MobileByocClient, mocon_ffi_free_string, mocon_ffi_pair_from_qr};
use mocon_protocol::{JsonRpcRequest, JsonRpcResponse};
use mocon_security::{sign_hitl_payload_hmac, verify_hitl_payload_hmac};
use mocon_store::ByocStore;
use reqwest::Client;
use serde_json::{Value, json};
use std::{
    ffi::{CStr, CString},
    sync::{Arc, Mutex},
};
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
    if let Some(err) = res.error {
        anyhow::bail!("RPC {method} error ({}): {}", err.code, err.message);
    }
    Ok(res.result.unwrap_or(Value::Null))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn extension_slots_embeddings_rerank_entitlements_hitl_webhooks_ota_and_pinned_mobile_qr_e2e()
-> Result<()> {
    let tmp = tempfile::tempdir()?;

    // =========================================================================
    // 1. Mock Cloud Server (verifying Custom Regex DLP masking!) & Mock Homelab GPU + Embedding Server
    // =========================================================================
    let cloud_app = Router::new().route(
        "/v1/chat/completions",
        post(|Json(body): Json<Value>| async move {
            let prompt = body["messages"][0]["content"].as_str().unwrap_or("");
            assert!(
                !prompt.contains("EMP-991024"),
                "Custom DLP regex failed — raw employee badge leaked to cloud: {prompt}"
            );
            assert!(
                prompt.contains("<MOCON_PII_1>"),
                "Expected <MOCON_PII_1> placeholder in cloud payload, got: {prompt}"
            );
            Json(json!({
                "choices": [{
                    "message": {
                        "role": "assistant",
                        "content": "Cloud verified badge <MOCON_PII_1> clearance."
                    }
                }],
                "usage": { "prompt_tokens": 40, "completion_tokens": 16 }
            }))
        }),
    );
    let cloud_listener = TcpListener::bind("127.0.0.1:0").await?;
    let cloud_addr = cloud_listener.local_addr()?;
    tokio::spawn(async move {
        let _ = axum::serve(cloud_listener, cloud_app).await;
    });

    let homelab_app = Router::new()
        .route(
            "/v1/models",
            get(|| async {
                Json(json!({
                    "object": "list",
                    "data": [
                        { "id": "qwen3.5-14b-local", "max_model_len": 32768 },
                        { "id": "bge-m3-embed", "max_model_len": 8192 }
                    ]
                }))
            }),
        )
        .route(
            "/v1/chat/completions",
            post(|Json(body): Json<Value>| async move {
                if body.get("tools").is_some() {
                    return Json(json!({
                        "choices": [{
                            "message": {
                                "role": "assistant",
                                "tool_calls": [{
                                    "id": "call_probe",
                                    "type": "function",
                                    "function": { "name": "echo_bridge", "arguments": "{\"text\":\"ok\"}" }
                                }]
                            }
                        }],
                        "usage": { "prompt_tokens": 12, "completion_tokens": 6 }
                    }));
                }
                Json(json!({
                    "choices": [{
                        "message": {
                            "role": "assistant",
                            "content": "Homelab zero-cost response."
                        }
                    }],
                    "usage": { "prompt_tokens": 30, "completion_tokens": 10 }
                }))
            }),
        )
        .route(
            "/v1/embeddings",
            post(|Json(_body): Json<Value>| async move {
                Json(json!({
                    "object": "list",
                    "model": "bge-m3-embed",
                    "data": [{
                        "object": "embedding",
                        "index": 0,
                        "embedding": [0.25, 0.5, 0.75, 0.35355]
                    }],
                    "usage": { "prompt_tokens": 120, "total_tokens": 120 }
                }))
            }),
        );
    let homelab_listener = TcpListener::bind("127.0.0.1:0").await?;
    let homelab_addr = homelab_listener.local_addr()?;
    tokio::spawn(async move {
        let _ = axum::serve(homelab_listener, homelab_app).await;
    });

    // Mock Slack/SecOps Outbound HITL Webhook Receiver
    let received_webhooks: Arc<Mutex<Vec<(String, Vec<u8>)>>> = Arc::new(Mutex::new(Vec::new()));
    let wh_capture = received_webhooks.clone();
    let slack_app = Router::new().route(
        "/slack-hitl",
        post(move |headers: HeaderMap, body: axum::body::Bytes| {
            let wh_capture = wh_capture.clone();
            async move {
                let sig = headers
                    .get("x-mocon-hitl-signature")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or_default()
                    .to_owned();
                wh_capture
                    .lock()
                    .expect("wh lock")
                    .push((sig, body.to_vec()));
                StatusCode::OK
            }
        }),
    );
    let slack_listener = TcpListener::bind("127.0.0.1:0").await?;
    let slack_addr = slack_listener.local_addr()?;
    tokio::spawn(async move {
        let _ = axum::serve(slack_listener, slack_app).await;
    });

    // =========================================================================
    // 2. Boot Native HTTPS `DaemonService::serve_tls`
    // =========================================================================
    let db_path = tmp.path().join("byoc-slots.sqlite3");
    let home_dir = tmp.path().join("home");
    std::fs::create_dir_all(&home_dir)?;

    let std_listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    std_listener.set_nonblocking(true)?;
    let tls_addr = std_listener.local_addr()?;
    let tls_url = format!("https://{tls_addr}");
    let svc = DaemonService::new(ByocStore::open(&db_path)?, home_dir, tls_url.clone())?;
    let hub_fp = svc.snapshot_json().await?["hub_cert_fingerprint"]
        .as_str()
        .unwrap()
        .to_owned();
    tokio::spawn(async move {
        let _ = svc.serve_tls(std_listener).await;
    });

    // Use real X.509 SHA-256 certificate-pinned client (zero `danger_accept_invalid_certs`!)
    let pinned_admin = MobileByocClient::new_pinned(&tls_url, &hub_fp)?;
    let boot_snap = pinned_admin.call_rpc("system.status", json!({})).await?;
    assert_eq!(boot_snap["hub_cert_fingerprint"], hub_fp);

    // =========================================================================
    // 3. Verify Mobile QR Pairing (`mocon://pair?...`) + Cryptographic Cert-Pin MITM Rejection!
    // =========================================================================
    let invite1 = pinned_admin
        .call_rpc(
            "fabric.invite.create",
            json!({ "endpoints": [tls_url.clone()] }),
        )
        .await?;
    let real_qr_uri = invite1["pairing_uri"].as_str().unwrap().to_owned();
    assert!(real_qr_uri.contains(&hub_fp));

    // Tamper 1 hex character in the QR fingerprint -> TLS handshake MUST reject before sending invite!
    let mut wrong_fp = hub_fp.clone();
    let replacement = if hub_fp.starts_with("sha256:0") {
        "sha256:f"
    } else {
        "sha256:0"
    };
    wrong_fp.replace_range(..8, replacement);
    let tampered_qr_uri = real_qr_uri.replace(&hub_fp, &wrong_fp);
    let mitm_attempt = MobileByocClient::pair_from_qr_uri(
        &tampered_qr_uri,
        "Attacker Phone",
        "mobile-ios",
        &["push.approval"],
    )
    .await;
    assert!(
        mitm_attempt.is_err(),
        "MITM / mismatched X.509 fingerprint must fail TLS handshake!"
    );

    // Now pair with the genuine QR URI — invite is still unconsumed because MITM failed at TLS layer!
    let (mobile_client, paired_res) = MobileByocClient::pair_from_qr_uri(
        &real_qr_uri,
        "iPhone 16 Pro Companion",
        "mobile-ios",
        &["push.approval", "camera.capture"],
    )
    .await?;
    let mobile_token = paired_res["credential"]["device_bearer_token"]
        .as_str()
        .unwrap()
        .to_owned();
    let inbox = mobile_client.poll_mobile_inbox(&mobile_token).await?;
    assert_eq!(inbox["device_id"], paired_res["device"]["device_id"]);

    // Also verify C-ABI `mocon_ffi_pair_from_qr` for Swift / Kotlin JNI consumers!
    let invite2 = pinned_admin
        .call_rpc(
            "fabric.invite.create",
            json!({ "endpoints": [tls_url.clone()] }),
        )
        .await?;
    let c_qr = CString::new(invite2["pairing_uri"].as_str().unwrap())?;
    let c_name = CString::new("Android Pixel JNI")?;
    let c_role = CString::new("mobile-android")?;
    let raw_ptr = unsafe { mocon_ffi_pair_from_qr(c_qr.as_ptr(), c_name.as_ptr(), c_role.as_ptr()) };
    let ffi_json_str = unsafe { CStr::from_ptr(raw_ptr) }.to_str()?.to_owned();
    unsafe { mocon_ffi_free_string(raw_ptr) };
    let ffi_parsed: Value = serde_json::from_str(&ffi_json_str)?;
    assert_eq!(ffi_parsed["ok"], true, "FFI reply: {ffi_parsed}");

    // =========================================================================
    // 4. Verify BYOC Cluster Commercial Plan Entitlements (`Free` vs `Advanced`)
    // =========================================================================
    pinned_admin
        .call_rpc(
            "cluster.plan.set",
            json!({ "tier": "free", "enforcement": "commercial-strict" }),
        )
        .await?;
    let gated_dlp = pinned_admin
        .call_rpc(
            "security.dlp.upsert_rule",
            json!({
                "rule_id": "emp-badge",
                "label": "Employee Badge",
                "regex_pattern": r"EMP-\d{6}",
                "tag_prefix": "MOCON_PII"
            }),
        )
        .await;
    assert!(
        gated_dlp.is_err(),
        "Free tier under CommercialStrict must gate enterprise custom DLP rules"
    );

    // Upgrade cluster to `Advanced` ($24/mo) -> unlocks Custom DLP, Multi-Cluster Federation & HITL Webhooks
    let plan_adv = pinned_admin
        .call_rpc(
            "cluster.plan.set",
            json!({ "tier": "advanced", "enforcement": "commercial-strict" }),
        )
        .await?;
    assert_eq!(plan_adv["monthly_price_usd"], 24);
    assert_eq!(plan_adv["cloud_dlp_egress_gateway"], true);

    pinned_admin
        .call_rpc(
            "security.dlp.upsert_rule",
            json!({
                "rule_id": "emp-badge",
                "label": "Employee Badge",
                "regex_pattern": r"EMP-\d{6}",
                "tag_prefix": "MOCON_PII"
            }),
        )
        .await?;

    // =========================================================================
    // 5. Verify `ProviderProtocolSlot` (`/v1/custom/vendor-x`) + Custom Regex DLP + `RoutingPolicySlot`
    // =========================================================================
    let https_http = Client::builder()
        .no_proxy()
        .danger_accept_invalid_certs(true)
        .build()?;

    // Register cloud BYOK member first to verify Custom DLP + Custom Protocol translation
    rpc(
        &https_http,
        &tls_url,
        "billing.upsert_member",
        json!({
            "member_id": "cloud-byok-frontier",
            "model": "gpt-5-frontier",
            "tier": "pay-per-token-byok",
            "context_window": 200000,
            "cost_per_1m_micros": 5000000,
            "endpoint_url": format!("http://{cloud_addr}/v1/")
        }),
    )
    .await?;

    rpc(
        &https_http,
        &tls_url,
        "protocol.register_custom",
        json!({
            "protocol_id": "vendor-x",
            "title": "Custom Vendor-X Wire Protocol",
            "prompt_field": "query_prompt",
            "response_text_field": "vendor_answer"
        }),
    )
    .await?;

    let custom_proto_resp: Value = https_http
        .post(format!("{tls_url}/v1/custom/vendor-x"))
        .json(&json!({
            "query_prompt": "Verify security clearance for badge EMP-991024 immediately."
        }))
        .send()
        .await?
        .json()
        .await?;
    assert_eq!(custom_proto_resp["protocol_id"], "vendor-x");
    assert_eq!(
        custom_proto_resp["vendor_answer"],
        "Cloud verified badge EMP-991024 clearance."
    );

    // Onboard Homelab node (discovers `qwen3.5-14b-local` + `bge-m3-embed`)
    rpc(
        &https_http,
        &tls_url,
        "pool.onboard",
        json!({ "url": format!("http://{homelab_addr}/v1") }),
    )
    .await?;

    // Activate `RoutingPolicySlot` `off-peak-homelab-batch`: even under `max-frontier`,
    // paid BYOK (`cloud-byok-frontier` 200K ctx) MUST be vetoed in favor of zero-cost Homelab!
    rpc(
        &https_http,
        &tls_url,
        "profile.set",
        json!({ "profile": "max-frontier" }),
    )
    .await?;
    rpc(
        &https_http,
        &tls_url,
        "billing.routing_policy.set_active",
        json!({ "policy_id": "off-peak-homelab-batch" }),
    )
    .await?;
    let preview = rpc(
        &https_http,
        &tls_url,
        "billing.preview_route",
        json!({ "context_window": 16384, "tool_calling": false }),
    )
    .await?;
    assert_eq!(preview["tier"], "local-zero-cost");
    let trace_str = serde_json::to_string(&preview["replay_trace"])?;
    assert!(trace_str.contains("RoutingPolicySlot 'off-peak-homelab-batch'"));

    // Reset active custom policy back to none & saver-waterfall
    rpc(
        &https_http,
        &tls_url,
        "billing.routing_policy.set_active",
        json!({ "policy_id": "" }),
    )
    .await?;
    rpc(
        &https_http,
        &tls_url,
        "profile.set",
        json!({ "profile": "saver-waterfall" }),
    )
    .await?;

    // =========================================================================
    // 6. Verify Multimodal `/v1/embeddings` (Tier 1 Zero-Cost Homelab `bge-m3-embed`) & `/v1/rerank`
    // =========================================================================
    let embed_resp = https_http
        .post(format!("{tls_url}/v1/embeddings"))
        .json(&json!({
            "model": "auto",
            "input": "Homelab ZFS scrub & NVMe SMART thermal monitoring"
        }))
        .send()
        .await?;
    assert_eq!(
        embed_resp
            .headers()
            .get("x-mocon-tier")
            .and_then(|v| v.to_str().ok()),
        Some("LocalZeroCost")
    );
    let embed_json: Value = embed_resp.json().await?;
    assert_eq!(embed_json["model"], "bge-m3-embed");
    assert_eq!(embed_json["data"][0]["embedding"].as_array().unwrap().len(), 4);

    let rerank_json: Value = https_http
        .post(format!("{tls_url}/v1/rerank"))
        .json(&json!({
            "query": "NVMe SMART 52C 过热告警阈值",
            "documents": [
                "前端 CSS 主题采用青玉色调配色方案",
                "墨宫圆柱参考机叠层存储环在 NVMe SMART 达到 52C 时触发过热告警横幅",
                "外部 Coding Agent 支持一键无损备份与还原"
            ],
            "top_n": 2
        }))
        .send()
        .await?
        .json()
        .await?;
    assert_eq!(rerank_json["results"][0]["index"], 1);

    // =========================================================================
    // 7. Verify `SecurityAndHitlSlot` Outbound Signed Slack Push + Signed `/v1/hitl/callback`
    // =========================================================================
    rpc(
        &https_http,
        &tls_url,
        "security.hitl.upsert_webhook",
        json!({
            "channel_id": "slack-secops",
            "platform": "slack",
            "webhook_url": format!("http://{slack_addr}/slack-hitl"),
            "shared_secret": "secops-hmac-key-2026",
            "enabled": true
        }),
    )
    .await?;

    let approval = rpc(
        &https_http,
        &tls_url,
        "security.request_approval",
        json!({
            "source_agent": "codex-cli",
            "action": "git.push_force",
            "prompt": "Force-push hotfix branch?",
            "risk_level": "high"
        }),
    )
    .await?;
    let approval_id = approval["id"].as_u64().unwrap();

    let captured = received_webhooks.lock().expect("wh lock").clone();
    assert_eq!(captured.len(), 1, "Expected outbound Slack HITL push webhook");
    assert!(verify_hitl_payload_hmac(
        "secops-hmac-key-2026",
        &captured[0].1,
        &captured[0].0
    ));

    // Unsigned/forged callback MUST be rejected with 401
    let forged_res = https_http
        .post(format!("{tls_url}/v1/hitl/callback"))
        .header("x-mocon-hitl-channel", "slack-secops")
        .header("x-mocon-hitl-signature", "sha256=0000000000000000000000000000000000000000000000000000000000000000")
        .body(format!(r#"{{"approval_id":{approval_id},"approve":true}}"#))
        .send()
        .await?;
    assert_eq!(forged_res.status(), StatusCode::UNAUTHORIZED);

    // Valid HMAC-SHA256 signed callback approves the pending high-risk action!
    let cb_body = serde_json::to_vec(&json!({
        "approval_id": approval_id,
        "approve": true,
        "actor": "owner"
    }))?;
    let valid_sig = sign_hitl_payload_hmac("secops-hmac-key-2026", &cb_body);
    let ok_cb = https_http
        .post(format!("{tls_url}/v1/hitl/callback"))
        .header("content-type", "application/json")
        .header("x-mocon-hitl-channel", "slack-secops")
        .header("x-mocon-hitl-signature", valid_sig)
        .body(cb_body)
        .send()
        .await?;
    assert_eq!(ok_cb.status(), StatusCode::OK);
    let cb_json: Value = ok_cb.json().await?;
    assert_eq!(cb_json["approval"]["status"], "approved");

    // =========================================================================
    // 8. Verify Phase 4 Host GPU Telemetry Refresh & Atomic SHA-256 OTA Checkpoint Rollback
    // =========================================================================
    let refreshed_topo = rpc(&https_http, &tls_url, "hal.refresh_telemetry", json!({})).await?;
    assert!(refreshed_topo["host_hal"]["logical_cpu_cores"].as_u64().unwrap() >= 1);

    let ckpt = rpc(
        &https_http,
        &tls_url,
        "hal.ota.create_checkpoint",
        json!({ "label": "golden-before-bad-config" }),
    )
    .await?;
    let ckpt_id = ckpt["checkpoint_id"].as_str().unwrap().to_owned();

    // Apply faulty post-OTA configuration mutations
    rpc(
        &https_http,
        &tls_url,
        "profile.set",
        json!({ "profile": "privacy-strict" }),
    )
    .await?;
    rpc(
        &https_http,
        &tls_url,
        "billing.upsert_key",
        json!({ "key_id": "mk_bad_ota_mutation", "label": "corrupt", "daily_budget_micros": 100 }),
    )
    .await?;
    assert_eq!(
        rpc(&https_http, &tls_url, "system.status", json!({})).await?["profile"],
        "privacy-strict"
    );

    // Atomically roll back to the SHA-256 verified OTA checkpoint!
    rpc(
        &https_http,
        &tls_url,
        "hal.ota.atomic_rollback",
        json!({ "checkpoint_id": ckpt_id }),
    )
    .await?;
    let after_rollback = rpc(&https_http, &tls_url, "system.status", json!({})).await?;
    assert_eq!(after_rollback["profile"], "saver-waterfall");
    let vkeys_after = after_rollback["virtual_keys"].as_array().unwrap();
    assert!(
        !vkeys_after
            .iter()
            .any(|k| k["key_id"] == "mk_bad_ota_mutation"),
        "Bogus virtual key created after OTA checkpoint must be rolled back!"
    );
    assert_eq!(after_rollback["audit_chain"]["valid"], true);

    Ok(())
}
