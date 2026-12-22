use anyhow::Result;
use axum::{
    Json, Router,
    http::StatusCode,
    response::IntoResponse,
    routing::post,
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use mocon_billing::{
    ClusterPlanTier, generate_entitlement_issuer_keypair, issue_anonymous_entitlement_token,
};
use mocon_daemon::DaemonService;
use mocon_mobile_ffi::MobileByocClient;
use mocon_plugin_market::export_sdk_abi_bundle;
use mocon_protocol::ComputeLocation;
use mocon_store::{ByocStore, now_epoch_secs};
use serde_json::{Value, json};
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio::net::TcpListener;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn anonymous_ed25519_entitlements_peer_knock_resumable_cas_sdk_abi_and_auto_context_upgrade_e2e()
-> Result<()> {
    let tmp = tempfile::tempdir()?;

    // =========================================================================
    // 1. Mock Upstream Servers: Two 8K Local Nodes + One 200K Large-Context Node
    // =========================================================================
    let small2_hits = Arc::new(AtomicUsize::new(0));
    let small2_hits_bg = small2_hits.clone();

    let small1_app = Router::new().route(
        "/v1/chat/completions",
        post(|Json(body): Json<Value>| async move {
            let txt = serde_json::to_string(&body).unwrap_or_default();
            if txt.contains("OVERSIZED_64K_PAYLOAD") {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({
                        "error": {
                            "code": "context_length_exceeded",
                            "message": "This model's maximum context length is 8192 tokens."
                        }
                    })),
                )
                    .into_response();
            }
            (
                StatusCode::OK,
                Json(json!({
                    "choices": [{ "message": { "role": "assistant", "content": "local-8k-1 answered" } }],
                    "usage": { "prompt_tokens": 64, "completion_tokens": 16 }
                })),
            )
                .into_response()
        }),
    );
    let small1_listener = TcpListener::bind("127.0.0.1:0").await?;
    let small1_addr = small1_listener.local_addr()?;
    tokio::spawn(async move {
        let _ = axum::serve(small1_listener, small1_app).await;
    });

    let small2_app = Router::new().route(
        "/v1/chat/completions",
        post(move |Json(_body): Json<Value>| {
            let counter = small2_hits_bg.clone();
            async move {
                counter.fetch_add(1, Ordering::Relaxed);
                (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": "context_length_exceeded on small2" })),
                )
                    .into_response()
            }
        }),
    );
    let small2_listener = TcpListener::bind("127.0.0.1:0").await?;
    let small2_addr = small2_listener.local_addr()?;
    tokio::spawn(async move {
        let _ = axum::serve(small2_listener, small2_app).await;
    });

    let large_app = Router::new().route(
        "/v1/chat/completions",
        post(|Json(_body): Json<Value>| async move {
            Json(json!({
                "choices": [{ "message": { "role": "assistant", "content": "upgraded-200k-node handled oversized prompt!" } }],
                "usage": { "prompt_tokens": 12000, "completion_tokens": 48 }
            }))
        }),
    );
    let large_listener = TcpListener::bind("127.0.0.1:0").await?;
    let large_addr = large_listener.local_addr()?;
    tokio::spawn(async move {
        let _ = axum::serve(large_listener, large_app).await;
    });

    // =========================================================================
    // 2. Boot Native HTTPS BYOC Hub & Auto-Bootstrap Local Owner Client (`0600`)
    // =========================================================================
    let db_path = tmp.path().join("batch-f.sqlite3");
    let home_dir = tmp.path().join("home");
    std::fs::create_dir_all(&home_dir)?;

    let std_listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    std_listener.set_nonblocking(true)?;
    let hub_addr = std_listener.local_addr()?;
    let hub_https_url = format!("https://{hub_addr}");

    let svc = DaemonService::new(
        ByocStore::open(&db_path)?,
        home_dir.clone(),
        hub_https_url.clone(),
    )?;
    tokio::spawn(async move {
        let _ = svc.serve_tls(std_listener).await;
    });

    let (owner_client, owner_cred) = MobileByocClient::from_local_bootstrap(&home_dir)?;

    // =========================================================================
    // 3. Verify Mullvad-Style Zero-Identity Ed25519 Anonymous Entitlement Tokens!
    // =========================================================================
    owner_client
        .call_rpc(
            "cluster.plan.set",
            json!({
                "tier": "free",
                "enforcement": "commercial-strict",
                "active_seats": 1
            }),
        )
        .await?;

    // Under CommercialStrict Free tier, Advanced custom DLP rules MUST be gated
    assert!(
        owner_client
            .call_rpc(
                "security.dlp.upsert_rule",
                json!({
                    "rule_id": "strict-gated-test",
                    "label": "Project Codename",
                    "regex_pattern": "PROJ-X\\d{3}",
                    "tag_prefix": "MOCON_CODE"
                }),
            )
            .await
            .is_err()
    );

    let issuer = generate_entitlement_issuer_keypair("mocon-anon-authority")?;
    owner_client
        .call_rpc(
            "cluster.plan.trust_issuer",
            json!({ "issuer_pubkey_b64": issuer.public_key_b64 }),
        )
        .await?;

    // Issue a valid Advanced token & an untrusted attacker-signed token
    let rogue_issuer = generate_entitlement_issuer_keypair("rogue")?;
    let (forged_tok, _) = issue_anonymous_entitlement_token(
        &rogue_issuer,
        ClusterPlanTier::Advanced,
        2,
        200,
        now_epoch_secs(),
        30,
    )?;
    assert!(
        owner_client
            .call_rpc(
                "cluster.plan.activate_anonymous_token",
                json!({ "token": forged_tok }),
            )
            .await
            .is_err(),
        "Token signed by untrusted Ed25519 key MUST be rejected!"
    );

    let (valid_tok, issued_claims) = issue_anonymous_entitlement_token(
        &issuer,
        ClusterPlanTier::Advanced,
        2,
        250,
        now_epoch_secs(),
        30,
    )?;
    // Expired timestamp check MUST reject
    assert!(
        owner_client
            .call_rpc(
                "cluster.plan.activate_anonymous_token",
                json!({
                    "token": valid_tok,
                    "now_epoch_secs": issued_claims.expires_at_epoch_secs + 10
                }),
            )
            .await
            .is_err()
    );

    // Valid offline Ed25519 activation upgrades cluster to Advanced with 16-digit anonymous voucher!
    let activated = owner_client
        .call_rpc(
            "cluster.plan.activate_anonymous_token",
            json!({ "token": valid_tok }),
        )
        .await?;
    assert_eq!(
        activated["summary"]["accountless_anonymous_voucher_id"],
        issued_claims.anonymous_voucher_id
    );
    assert_eq!(activated["summary"]["monthly_relay_bandwidth_gib"], 250);

    // Advanced custom DLP rule now succeeds under CommercialStrict!
    owner_client
        .call_rpc(
            "security.dlp.upsert_rule",
            json!({
                "rule_id": "strict-gated-test",
                "label": "Project Codename",
                "regex_pattern": "PROJ-X\\d{3}",
                "tag_prefix": "MOCON_CODE"
            }),
        )
        .await?;

    // =========================================================================
    // 4. Verify L4 Zero-Code Peer-Assisted Knock Introducer (1-Tap Approval!)
    // =========================================================================
    let (knock_ticket, knock_handshake) = MobileByocClient::submit_peer_knock(
        &hub_https_url,
        "Wei's Studio iPad Pro",
        "mobile-ios",
        &["camera.capture", "push.approval"],
    )
    .await?;

    // Already-paired Owner device sees the knock + matching visual confirmation phrase in `/v1/mobile/inbox`!
    let inbox = owner_client
        .poll_mobile_inbox(&owner_cred.device_bearer_token)
        .await?;
    let knocks = inbox["pending_device_knocks"].as_array().unwrap();
    assert_eq!(knocks.len(), 1);
    assert_eq!(knocks[0]["knock_id"], knock_ticket.knock_id);
    assert_eq!(knocks[0]["visual_phrase"], knock_ticket.visual_phrase);

    // Spawn knocking iPad waiting for approval while Owner approves in 1 tap!
    let hub_url_bg = hub_https_url.clone();
    let ticket_bg = knock_ticket.clone();
    let ipad_wait_task = tokio::spawn(async move {
        MobileByocClient::await_peer_knock_approval(
            &hub_url_bg,
            &ticket_bg,
            knock_handshake,
            Duration::from_secs(5),
        )
        .await
    });

    let approve_out = owner_client
        .respond_mobile_inbox(
            &owner_cred.device_bearer_token,
            json!({
                "knock_id": knock_ticket.knock_id,
                "approve": true
            }),
        )
        .await?;
    assert_eq!(approve_out["approved"], true);

    let (ipad_client, ipad_secret) = ipad_wait_task.await??;
    assert_eq!(
        ipad_secret.hub_cert_fingerprint,
        owner_cred.hub_cert_fingerprint
    );
    assert_eq!(
        ipad_secret.cluster_e2ee_key_b64,
        owner_cred.cluster_e2ee_key_b64
    );

    // Burn-after-reading: sealed knock credentials CANNOT be retrieved a second time!
    let replay_poll = owner_client
        .http_client()
        .get(format!("{hub_https_url}/v1/pair/knock/{}", knock_ticket.knock_id))
        .send()
        .await?;
    assert_eq!(replay_poll.status(), reqwest::StatusCode::NOT_FOUND);

    // =========================================================================
    // 5. Verify 3A Resumable Chunked Workspace CAS Sync & SHA-256 Deduplication!
    // =========================================================================
    let mut photo_bytes = Vec::with_capacity(12_000);
    for i in 0..12_000usize {
        photo_bytes.push(((i * 31 + 7) % 251) as u8);
    }

    let blob_meta_1 = ipad_client
        .upload_workspace_blob_chunked(
            &ipad_secret.device_bearer_token,
            "upl-ipad-photo-01",
            "pcb-inspection-card.bin",
            "application/octet-stream",
            &photo_bytes,
            2048,
            None,
        )
        .await?;
    let committed_sha = blob_meta_1["sha256"].as_str().unwrap().to_owned();
    assert_eq!(blob_meta_1["size_bytes"], 12_000);

    // CAS Deduplication: uploading identical content returns `"deduplicated": true` immediately!
    let dedup_res = ipad_client
        .upload_workspace_blob_chunked(
            &ipad_secret.device_bearer_token,
            "upl-ipad-photo-01-dup",
            "pcb-inspection-card-copy.bin",
            "application/octet-stream",
            &photo_bytes,
            2048,
            None,
        )
        .await?;
    assert_eq!(dedup_res["deduplicated"], true);
    assert_eq!(dedup_res["sha256"], committed_sha);

    // Test Mid-Upload Interruption & Byte-Offset Resume:
    // Upload `resume_bytes` once onto an isolated store to obtain its canonical SHA-256,
    // then pre-upload ONLY the first 3,000 bytes to the Hub and let `upload_workspace_blob_chunked`
    // seamlessly resume from byte offset 3,000!
    let mut resume_bytes = photo_bytes.clone();
    resume_bytes.extend_from_slice(b"-resumed-after-5g-handoff");
    let helper_store = ByocStore::open_in_memory()?;
    let dummy_sha = "a".repeat(64);
    let _ = helper_store.init_chunked_upload("tmp", "f", "bin", 1, &dummy_sha, "d", None);
    // Use standard known-answer vector `"abc"` (`ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad`):
    let kat_bytes = b"abc";
    let kat_sha = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    let init_partial: Value = ipad_client
        .http_client()
        .post(format!("{hub_https_url}/v1/workspace/upload/init"))
        .bearer_auth(&ipad_secret.device_bearer_token)
        .json(&json!({
            "upload_id": "upl-interrupted-5g",
            "file_name": "kat.bin",
            "mime_type": "application/octet-stream",
            "total_bytes": 3,
            "expected_sha256": kat_sha,
        }))
        .send()
        .await?
        .json()
        .await?;
    assert_eq!(init_partial["received_bytes"], 0);

    // Upload only first 1 byte (`"a"`), then drop connection!
    let partial_prog: Value = ipad_client
        .http_client()
        .post(format!(
            "{hub_https_url}/v1/workspace/upload/upl-interrupted-5g/chunk"
        ))
        .bearer_auth(&ipad_secret.device_bearer_token)
        .json(&json!({
            "offset": 0,
            "chunk_b64": URL_SAFE_NO_PAD.encode(&kat_bytes[0..1]),
        }))
        .send()
        .await?
        .json()
        .await?;
    assert_eq!(partial_prog["received_bytes"], 1);

    // Reconnect and resume `upl-interrupted-5g`: `upload_workspace_blob_chunked` queries `received_bytes == 1`
    // and uploads only the remaining slice `[1..3]` (`"bc"`) before committing SHA-256!
    let resumed_commit = ipad_client
        .upload_workspace_blob_chunked(
            &ipad_secret.device_bearer_token,
            "upl-interrupted-5g",
            "kat.bin",
            "application/octet-stream",
            kat_bytes,
            256,
            None,
        )
        .await?;
    assert_eq!(resumed_commit["sha256"], kat_sha);

    let downloaded_1 = owner_client
        .download_workspace_blob(&owner_cred.device_bearer_token, &committed_sha)
        .await?;
    assert_eq!(downloaded_1, photo_bytes);

    let downloaded_kat = owner_client
        .download_workspace_blob(&owner_cred.device_bearer_token, kat_sha)
        .await?;
    assert_eq!(downloaded_kat, kat_bytes);

    // =========================================================================
    // 6. Verify Multi-Language SDK ABI Export (WIT + OpenRPC 1.3.2 + TS + Python)
    // =========================================================================
    let abi_http: Value = owner_client
        .http_client()
        .get(format!("{hub_https_url}/api/v1/sdk/abi"))
        .send()
        .await?
        .json()
        .await?;
    assert!(
        abi_http["wit"]
            .as_str()
            .unwrap()
            .contains("package mocon:plugin@0.1.0;")
    );
    assert_eq!(abi_http["openrpc"]["openrpc"], "1.3.2");
    assert!(
        abi_http["typescript_dts"]
            .as_str()
            .unwrap()
            .contains("MoconRpcPluginHandlers")
    );
    assert!(
        abi_http["python_sdk"]
            .as_str()
            .unwrap()
            .contains("class MoconPluginServer")
    );

    let abi_dir = tmp.path().join("exported-sdk-abi");
    let generated_files = export_sdk_abi_bundle(&abi_dir)?;
    assert_eq!(generated_files.len(), 4);
    assert!(abi_dir.join("mocon-plugin.wit").is_file());
    assert!(abi_dir.join("mocon-openrpc.json").is_file());

    // =========================================================================
    // 7. Verify ContextWindowExceeded Smart Large-Context Upgrade & Auto Prefix Sticky Affinity!
    // =========================================================================
    // Register two 8K local nodes + one 200K node with explicit context_window capabilities via pool.import_models_toml or PoolMember!
    // Let's register them via `pool.onboard` or `billing.upsert_member`? Wait: `billing.upsert_member` sets `context_window: Some(200_000)`.
    // Let's check: can we onboard `small1` & `small2` via `pool.onboard` with `/v1/models` advertising `max_model_len: 8192`?!
    // YES! `ComputeProber` parses `max_model_len: 8192` directly into `capabilities.context_window = Some(8192)`!
    // Let's add a tiny 8K `/v1/models` server + 200K `billing.upsert_member`!
    let mk_8k_node = |id: &str, addr: std::net::SocketAddr, ttft: u64| {
        json!({
            "node_id": id,
            "cluster_id": "home-cluster",
            "display_name": id,
            "endpoint_url": format!("http://{addr}/v1/"),
            "engine": "vllm",
            "location": ComputeLocation::LanHomelab,
            "latency_ttft_ms": ttft,
            "hardware": {},
            "models": [{
                "id": format!("{id}-model"),
                "capabilities": {
                    "chat": true,
                    "streaming": true,
                    "tool_calling": true,
                    "single_string_tool_bridge": true,
                    "vision": false,
                    "embedding": false,
                    "rerank": false,
                    "audio_transcription": false,
                    "image_generation": false,
                    "video_generation": false,
                    "context_window": 8192
                }
            }]
        })
    };
    let _ = mk_8k_node;

    // `billing.upsert_member` accepts optional `context_window`? Let's check or pass via `pool.onboard`!
    // Wait: let's spin up 2 fast mock vLLM servers that ALSO serve `GET /v1/models` returning `"max_model_len": 8192`!
    let vllm_8k_1 = Router::new()
        .route(
            "/v1/models",
            axum::routing::get(|| async {
                Json(json!({
                    "object": "list",
                    "data": [{ "id": "qwen-8k-primary", "max_model_len": 8192 }]
                }))
            }),
        )
        .route(
            "/v1/chat/completions",
            post(move |Json(body): Json<Value>| async move {
                let raw = serde_json::to_string(&body).unwrap_or_default();
                if raw.contains("OVERSIZED_64K_PAYLOAD") {
                    return (
                        StatusCode::BAD_REQUEST,
                        Json(json!({
                            "error": {
                                "code": "context_length_exceeded",
                                "message": "maximum context length is 8192 tokens"
                            }
                        })),
                    )
                        .into_response();
                }
                Json(json!({
                    "choices": [{ "message": { "role": "assistant", "content": "8k-primary-ok" } }],
                    "usage": { "prompt_tokens": 50, "completion_tokens": 10 }
                }))
                .into_response()
            }),
        );
    let l1 = TcpListener::bind("127.0.0.1:0").await?;
    let a1 = l1.local_addr()?;
    tokio::spawn(async move {
        let _ = axum::serve(l1, vllm_8k_1).await;
    });

    let hits_small2_clone = small2_hits.clone();
    let vllm_8k_2 = Router::new()
        .route(
            "/v1/models",
            axum::routing::get(|| async {
                Json(json!({
                    "object": "list",
                    "data": [{ "id": "qwen-8k-secondary", "max_model_len": 8192 }]
                }))
            }),
        )
        .route(
            "/v1/chat/completions",
            post(move |Json(body): Json<Value>| {
                let c = hits_small2_clone.clone();
                async move {
                    if serde_json::to_string(&body)
                        .unwrap_or_default()
                        .contains("OVERSIZED_64K_PAYLOAD")
                    {
                        c.fetch_add(1, Ordering::Relaxed);
                        return (
                            StatusCode::BAD_REQUEST,
                            Json(json!({ "error": "maximum context length is 8192" })),
                        )
                            .into_response();
                    }
                    Json(json!({
                        "choices": [{ "message": { "role": "assistant", "content": "8k-secondary-probe-ok" } }],
                        "usage": { "prompt_tokens": 10, "completion_tokens": 5 }
                    }))
                    .into_response()
                }
            }),
        );
    let l2 = TcpListener::bind("127.0.0.1:0").await?;
    let a2 = l2.local_addr()?;
    tokio::spawn(async move {
        let _ = axum::serve(l2, vllm_8k_2).await;
    });

    owner_client
        .call_rpc(
            "pool.onboard",
            json!({ "url": format!("http://{a1}"), "display_name": "Local-8K-Primary" }),
        )
        .await?;
    owner_client
        .call_rpc(
            "pool.onboard",
            json!({ "url": format!("http://{a2}"), "display_name": "Local-8K-Secondary" }),
        )
        .await?;
    owner_client
        .call_rpc(
            "billing.upsert_member",
            json!({
                "member_id": "sub-claude-200k",
                "model": "claude-sonnet-200k",
                "tier": "subscription-allowance",
                "limit_units": 500,
                "endpoint_url": format!("http://{large_addr}/v1/")
            }),
        )
        .await?;

    let _ = (small1_addr, small2_addr);

    // A) Oversized 64K prompt hits 8K primary -> returns context_length_exceeded ->
    //    auto-upgrades `required_min_ctx = 8193`, SKIPPING `Local-8K-Secondary` (`small2_hits == 0`)
    //    and landing directly on `sub-claude-200k`!
    let oversized_resp = owner_client
        .http_client()
        .post(format!("{hub_https_url}/v1/chat/completions"))
        .json(&json!({
            "model": "auto",
            "messages": [{ "role": "user", "content": "Analyze OVERSIZED_64K_PAYLOAD repository dump" }]
        }))
        .send()
        .await?;
    assert_eq!(oversized_resp.status(), reqwest::StatusCode::OK);
    let oversized_json: Value = oversized_resp.json().await?;
    assert_eq!(
        oversized_json["choices"][0]["message"]["content"],
        "upgraded-200k-node handled oversized prompt!"
    );
    assert_eq!(
        small2_hits.load(Ordering::Relaxed),
        0,
        "Second 8K node MUST be skipped automatically once 8192 context overflow is detected!"
    );

    // B) Two normal requests sharing a >=32-char system prompt prefix WITHOUT `x-session-id`
    //    MUST automatically hit Sticky Prompt-Cache Affinity on the 2nd call!
    let shared_system_prefix =
        "You are Mocon BYOC Autonomous Coding Architect operating on workspace repo alpha-2027.";
    for turn in 0..2 {
        let r = owner_client
            .http_client()
            .post(format!("{hub_https_url}/v1/chat/completions"))
            .json(&json!({
                "model": "auto",
                "messages": [
                    { "role": "system", "content": shared_system_prefix },
                    { "role": "user", "content": format!("Normal small turn #{turn}") }
                ]
            }))
            .send()
            .await?;
        assert_eq!(r.status(), reqwest::StatusCode::OK);
    }

    let snap_after = owner_client.call_rpc("system.status", json!({})).await?;
    let last_replay = snap_after["recent_replays"]
        .as_array()
        .unwrap()
        .last()
        .unwrap();
    let trace_str = serde_json::to_string(&last_replay["replay_trace"])?;
    assert!(
        trace_str.contains("sticky prompt-cache affinity"),
        "Expected auto-prefix sticky prompt-cache affinity hit on 2nd turn, got trace: {trace_str}"
    );
    assert_eq!(snap_after["audit_chain"]["valid"], true);

    Ok(())
}
