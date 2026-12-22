use anyhow::Result;
use axum::{
    Json, Router,
    http::StatusCode,
    response::sse::{Event, Sse},
    routing::{get, post},
};
use futures_util::stream;
use mocon_daemon::DaemonService;
use mocon_fabric::{
    generate_cluster_e2ee_key_b64, open_e2ee_relay_envelope, seal_e2ee_relay_envelope,
};
use mocon_protocol::{JsonRpcRequest, JsonRpcResponse};
use mocon_store::ByocStore;
use reqwest::Client;
use serde_json::{Value, json};
use std::{
    convert::Infallible,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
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
    assert!(
        res.error.is_none(),
        "RPC {method} failed: {:?}",
        res.error
    );
    Ok(res.result.unwrap())
}

#[tokio::test]
async fn true_token_sse_dlp_chacha20_e2ee_native_https_tls_health_heartbeat_and_subagent_tree_e2e()
-> Result<()> {
    let tmp = tempfile::tempdir()?;

    // =========================================================================
    // 1. Mock Cloud SSE Streaming Server splitting `<MOCON_SECRET_1>` across 3 separate SSE chunks!
    // =========================================================================
    let cloud_sse_app = Router::new().route(
        "/v1/chat/completions",
        post(|Json(body): Json<Value>| async move {
            let prompt = body["messages"][0]["content"].as_str().unwrap_or("");
            assert!(
                !prompt.contains("sk-live-streamsecret987654"),
                "raw secret leaked to cloud!"
            );
            assert!(prompt.contains("<MOCON_SECRET_1>"));

            let chunks = vec![
                json!({
                    "id": "chatcmpl_stream_1",
                    "object": "chat.completion.chunk",
                    "choices": [{ "index": 0, "delta": { "role": "assistant", "content": "Rotated <MOC" }, "finish_reason": null }]
                })
                .to_string(),
                json!({
                    "id": "chatcmpl_stream_1",
                    "object": "chat.completion.chunk",
                    "choices": [{ "index": 0, "delta": { "content": "ON_SEC" }, "finish_reason": null }]
                })
                .to_string(),
                json!({
                    "id": "chatcmpl_stream_1",
                    "object": "chat.completion.chunk",
                    "choices": [{ "index": 0, "delta": { "content": "RET_1> cleanly!" }, "finish_reason": "stop" }],
                    "usage": { "prompt_tokens": 300, "completion_tokens": 80 }
                })
                .to_string(),
                "[DONE]".to_owned(),
            ];
            Sse::new(stream::iter(
                chunks
                    .into_iter()
                    .map(|d| Ok::<Event, Infallible>(Event::default().data(d))),
            ))
        }),
    );
    let cloud_listener = TcpListener::bind("127.0.0.1:0").await?;
    let cloud_addr = cloud_listener.local_addr()?;
    tokio::spawn(async move {
        let _ = axum::serve(cloud_listener, cloud_sse_app).await;
    });

    // =========================================================================
    // 2. Toggleable Homelab GPU Server to test Health Heartbeat Offline & Auto-Recovery!
    // =========================================================================
    let gpu_alive = Arc::new(AtomicBool::new(true));
    let gpu_alive_models = Arc::clone(&gpu_alive);
    let homelab_app = Router::new()
        .route(
            "/v1/models",
            get(move || {
                let flag = Arc::clone(&gpu_alive_models);
                async move {
                    if flag.load(Ordering::SeqCst) {
                        (
                            StatusCode::OK,
                            Json(json!({
                                "object": "list",
                                "data": [{ "id": "qwen3.5-14b-local", "max_model_len": 65536 }]
                            })),
                        )
                    } else {
                        (
                            StatusCode::SERVICE_UNAVAILABLE,
                            Json(json!({ "error": "GPU maintenance" })),
                        )
                    }
                }
            }),
        )
        .route(
            "/v1/chat/completions",
            post(|Json(body): Json<Value>| async move {
                let p = body["messages"][0]["content"].as_str().unwrap_or("");
                Json(json!({
                    "choices": [{
                        "message": {
                            "role": "assistant",
                            "content": format!("Subagent completed analysis for: {p}")
                        }
                    }],
                    "usage": { "prompt_tokens": 200, "completion_tokens": 60 }
                }))
            }),
        );
    let gpu_listener = TcpListener::bind("127.0.0.1:0").await?;
    let gpu_addr = gpu_listener.local_addr()?;
    tokio::spawn(async move {
        let _ = axum::serve(gpu_listener, homelab_app).await;
    });

    // =========================================================================
    // 3. Boot Native HTTPS TLS `mocon-daemon` (`serve_tls`) pinned to `HubTlsIdentity`!
    // =========================================================================
    let db_path = tmp.path().join("byoc-tls.sqlite3");
    let home_dir = tmp.path().join("home");
    std::fs::create_dir_all(&home_dir)?;

    let std_listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    std_listener.set_nonblocking(true)?;
    let tls_addr = std_listener.local_addr()?;
    let tls_url = format!("https://{tls_addr}");
    let svc = DaemonService::new(ByocStore::open(&db_path)?, home_dir, tls_url.clone())?;
    tokio::spawn(async move {
        let _ = svc.serve_tls(std_listener).await;
    });

    // Build self-signed TLS client for loopback HTTPS verification
    let https_client = Client::builder()
        .no_proxy()
        .danger_accept_invalid_certs(true)
        .build()?;

    let snap: Value = rpc(&https_client, &tls_url, "system.status", json!({})).await?;
    assert!(
        snap["hub_cert_fingerprint"]
            .as_str()
            .unwrap()
            .starts_with("sha256:")
    );

    // =========================================================================
    // 4. Verify True Token-by-Token SSE Pass-Through + Chunk-Boundary `StreamingDlpRestorer`!
    // =========================================================================
    rpc(
        &https_client,
        &tls_url,
        "billing.upsert_member",
        json!({
            "member_id": "cloud-sse-sub",
            "model": "claude-sonnet-4",
            "tier": "subscription-allowance",
            "limit_units": 200,
            "reset_hours": 5,
            "endpoint_url": format!("http://{cloud_addr}/v1/")
        }),
    )
    .await?;

    let sse_text = https_client
        .post(format!("{tls_url}/v1/chat/completions"))
        .json(&json!({
            "model": "auto",
            "stream": true,
            "messages": [{
                "role": "user",
                "content": "Verify my token sk-live-streamsecret987654 in streaming mode"
            }]
        }))
        .send()
        .await?
        .text()
        .await?;

    // Reconstruct streamed delta content across all chunks
    let mut reconstructed = String::new();
    for line in sse_text.lines() {
        if let Some(data) = line.strip_prefix("data: ") {
            if data.trim() == "[DONE]" {
                continue;
            }
            if let Ok(v) = serde_json::from_str::<Value>(data)
                && let Some(c) = v["choices"][0]["delta"]["content"].as_str()
            {
                reconstructed.push_str(c);
            }
        }
    }
    assert_eq!(
        reconstructed,
        "Rotated sk-live-streamsecret987654 cleanly!"
    );

    // =========================================================================
    // 5. Verify Homelab Node Health Heartbeat Offline Transition & Auto-Recovery!
    // =========================================================================
    rpc(
        &https_client,
        &tls_url,
        "pool.onboard",
        json!({
            "url": format!("http://{gpu_addr}/v1"),
            "display_name": "Homelab 14B Node"
        }),
    )
    .await?;

    gpu_alive.store(false, Ordering::SeqCst);
    let hc_offline = rpc(&https_client, &tls_url, "pool.health_check", json!({})).await?;
    assert_eq!(hc_offline["nodes"][0]["healthy"], false);

    gpu_alive.store(true, Ordering::SeqCst);
    let hc_recovered = rpc(&https_client, &tls_url, "pool.health_check", json!({})).await?;
    assert_eq!(hc_recovered["nodes"][0]["healthy"], true);

    // =========================================================================
    // 6. Verify Concurrent Multi-Slot Subagent Tree Fan-Out (`harness.run.fanout_subagents`)!
    // =========================================================================
    let fanout = rpc(
        &https_client,
        &tls_url,
        "harness.run.fanout_subagents",
        json!({
            "title": "3-Way Architecture Review",
            "subtasks": [
                { "title": "Security Audit", "prompt": "Audit DLP boundary" },
                { "title": "FinOps Audit", "prompt": "Audit Magpie waterfall" },
                { "title": "Storage Audit", "prompt": "Audit ZFS scrub" }
            ],
            "goal_mode": true
        }),
    )
    .await?;
    assert_eq!(fanout["parent_run"]["state"]["status"], "completed");
    assert_eq!(
        fanout["parent_run"]["child_run_ids"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    let parent_id = fanout["parent_run"]["run_id"].as_str().unwrap();
    assert_eq!(fanout["child_runs"][0]["parent_run_id"], parent_id);
    assert_eq!(fanout["attribution"]["total_requests"], 3);

    // =========================================================================
    // 7. Verify Real Cryptographic `ring` ChaCha20-Poly1305 E2EE Relay Sealing & Opening!
    // =========================================================================
    let cluster_key = generate_cluster_e2ee_key_b64()?;
    let inv1 = rpc(&https_client, &tls_url, "fabric.invite.create", json!({})).await?;
    let dev_a = rpc(
        &https_client,
        &tls_url,
        "fabric.device.pair",
        json!({ "invite_code": inv1["invite_code"], "display_name": "Phone-A" }),
    )
    .await?;
    let id_a = dev_a["device"]["device_id"].as_str().unwrap();
    let tok_a = dev_a["credential"]["device_bearer_token"].as_str().unwrap();

    let inv2 = rpc(&https_client, &tls_url, "fabric.invite.create", json!({})).await?;
    let dev_b = rpc(
        &https_client,
        &tls_url,
        "fabric.device.pair",
        json!({ "invite_code": inv2["invite_code"], "display_name": "Laptop-B" }),
    )
    .await?;
    let id_b = dev_b["device"]["device_id"].as_str().unwrap();
    let tok_b = dev_b["credential"]["device_bearer_token"].as_str().unwrap();

    let secret_msg = b"Confidential 3A checkpoint handoff payload across untrusted relay";
    let sealed_env = seal_e2ee_relay_envelope(&cluster_key, id_a, id_b, secret_msg, 1_700_000_000)?;

    let send_resp = https_client
        .post(format!("{tls_url}/v1/relay/send"))
        .bearer_auth(tok_a)
        .json(&sealed_env)
        .send()
        .await?;
    assert_eq!(send_resp.status(), StatusCode::OK);

    let polled: Value = https_client
        .get(format!("{tls_url}/v1/relay/poll/{id_b}"))
        .bearer_auth(tok_b)
        .send()
        .await?
        .json()
        .await?;
    let received_env: mocon_fabric::EncryptedRelayEnvelope =
        serde_json::from_value(polled["envelopes"][0].clone())?;
    let opened = open_e2ee_relay_envelope(&cluster_key, &received_env)?;
    assert_eq!(opened, secret_msg);

    // Wrong key MUST fail ChaCha20-Poly1305 AEAD authentication!
    let wrong_key = generate_cluster_e2ee_key_b64()?;
    assert!(open_e2ee_relay_envelope(&wrong_key, &received_env).is_err());

    Ok(())
}
