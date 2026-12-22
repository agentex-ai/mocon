use anyhow::Result;
use axum::{Json, Router, http::StatusCode, routing::post};
use mocon_daemon::DaemonService;
use mocon_plugin_market::{
    generate_publisher_keypair, publish_plugin_bundle, scaffold_plugin, sign_plugin_dir,
    test_plugin_dir,
};
use mocon_protocol::{JsonRpcRequest, JsonRpcResponse};
use mocon_store::ByocStore;
use reqwest::Client;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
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

#[tokio::test]
async fn ed25519_signed_bundles_process_sandbox_tunnels_webrtc_turn_and_frontier_compression_e2e()
-> Result<()> {
    let http = Client::builder().no_proxy().build()?;
    let tmp = tempfile::tempdir()?;

    // =========================================================================
    // 1. Mock Frontier Cloud Server capturing Locally Distilled NAS Evidence!
    // =========================================================================
    let captured_cloud_prompts: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let cap_clone = captured_cloud_prompts.clone();
    let frontier_app = Router::new().route(
        "/v1/chat/completions",
        post(move |Json(body): Json<Value>| {
            let cap_clone = cap_clone.clone();
            async move {
                let prompt = body["messages"][0]["content"]
                    .as_str()
                    .unwrap_or("")
                    .to_owned();
                cap_clone.lock().expect("prompt lock").push(prompt);
                Json(json!({
                    "choices": [{
                        "message": {
                            "role": "assistant",
                            "content": "Frontier synthesis based on locally distilled NAS citations: ZFS scrub interval is 7 days and NVMe thermal threshold is 52C."
                        }
                    }],
                    "usage": { "prompt_tokens": 64, "completion_tokens": 28 }
                }))
            }
        }),
    );
    let frontier_listener = TcpListener::bind("127.0.0.1:0").await?;
    let frontier_addr = frontier_listener.local_addr()?;
    tokio::spawn(async move {
        let _ = axum::serve(frontier_listener, frontier_app).await;
    });

    // Boot BYOC Control Plane Daemon
    let db_path = tmp.path().join("byoc-phase234.sqlite3");
    let home_dir = tmp.path().join("home");
    std::fs::create_dir_all(&home_dir)?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let daemon_url = format!("http://{addr}");
    let svc = DaemonService::new(ByocStore::open(&db_path)?, home_dir, daemon_url.clone())?;
    tokio::spawn(async move {
        let _ = svc.serve(listener).await;
    });

    // =========================================================================
    // 2. Ed25519 Signed Plugin Bundle Marketplace 1.0 + Standalone `SKILL.md` Hot-Import
    // =========================================================================
    let pkg_dir = tmp.path().join("wasm-pkg");
    scaffold_plugin(&pkg_dir, "signed-log-norm", "wasm-wat")?;
    let kp = generate_publisher_keypair("mocon-verified-labs")?;
    sign_plugin_dir(&pkg_dir, &kp.publisher_id, &kp.pkcs8_der_b64)?;

    let smoke = test_plugin_dir(&pkg_dir)?;
    assert!(smoke.audit_passed && smoke.kernel_mount_passed);
    assert_eq!(smoke.signature_verified, Some(true));
    assert_eq!(smoke.wasm_smoke_output.as_deref(), Some("mocon-smoke-input"));

    let bundle = publish_plugin_bundle(&pkg_dir, None)?;

    // Installing with `require_trusted_signature: true` MUST fail before publisher key is trusted!
    let untrusted_install = rpc(
        &http,
        &daemon_url,
        "market.install_bundle",
        json!({
            "require_trusted_signature": true,
            "bundle": bundle
        }),
    )
    .await;
    assert!(
        untrusted_install.is_err(),
        "Bundle from untrusted publisher must be rejected under strict verification"
    );

    // Trust publisher Ed25519 public key -> install & hot-mount succeeds!
    rpc(
        &http,
        &daemon_url,
        "market.publisher.trust_key",
        json!({
            "publisher_id": kp.publisher_id,
            "public_key_b64": kp.public_key_b64
        }),
    )
    .await?;

    let installed_rep = rpc(
        &http,
        &daemon_url,
        "market.install_bundle",
        json!({
            "require_trusted_signature": true,
            "bundle": bundle
        }),
    )
    .await?;
    assert_eq!(installed_rep["signature_valid"], true);

    // Import standalone `SKILL.md` with YAML frontmatter directly into the live daemon!
    let skill_folder = tmp.path().join("ops-skill");
    std::fs::create_dir_all(&skill_folder)?;
    std::fs::write(
        skill_folder.join("SKILL.md"),
        "---\nname: homelab-ups-guardian\ndescription: Monitor NUT UPS battery runtime and trigger graceful NAS shutdown\n---\n# Homelab UPS Guardian\nInspect upsc status.\n",
    )?;
    let skill_installed = rpc(
        &http,
        &daemon_url,
        "market.import_skill",
        json!({ "path": skill_folder.to_string_lossy() }),
    )
    .await?;
    assert_eq!(skill_installed["manifest"]["id"], "homelab-ups-guardian");
    assert_eq!(skill_installed["trust_level"], "level1-sandboxed");

    // =========================================================================
    // 3. Tier-2 Child Process Env Sandbox & Explicit Permission Consent Gate (`ProcessSandboxPolicy`)
    // =========================================================================
    let daemon_bin = env!("CARGO_BIN_EXE_mocon-daemon");

    // `--demo-quota-rpc-plugin` declares `permissions: ["net:egress:quota-api"]`.
    // Spawning with `enforce_permission_consent: true` BEFORE user grant MUST kill & reject child!
    let unapproved_spawn = rpc(
        &http,
        &daemon_url,
        "plugins.spawn_rpc_daemon",
        json!({
            "plugin_id": "rpc-coding-quota-probe",
            "program": daemon_bin,
            "args": ["--demo-quota-rpc-plugin"],
            "enforce_permission_consent": true
        }),
    )
    .await;
    assert!(
        unapproved_spawn.is_err(),
        "Tier-2 RPC daemon requesting unapproved OS permissions must be blocked!"
    );

    // Explicitly grant user consent for `net:egress:quota-api` -> sandboxed spawn succeeds!
    rpc(
        &http,
        &daemon_url,
        "market.permissions.grant",
        json!({
            "plugin_id": "rpc-coding-quota-probe",
            "permissions": ["net:egress:quota-api"]
        }),
    )
    .await?;

    let approved_spawn = rpc(
        &http,
        &daemon_url,
        "plugins.spawn_rpc_daemon",
        json!({
            "plugin_id": "rpc-coding-quota-probe",
            "program": daemon_bin,
            "args": ["--demo-quota-rpc-plugin"],
            "enforce_permission_consent": true
        }),
    )
    .await?;
    assert_eq!(approved_spawn["mounted"], true);
    assert_eq!(approved_spawn["plugin_id"], "rpc-coding-quota-probe");

    // Cleanly unmount child process
    rpc(
        &http,
        &daemon_url,
        "plugins.unmount",
        json!({ "plugin_id": "rpc-coding-quota-probe" }),
    )
    .await?;

    // =========================================================================
    // 4. Cloudflare Tunnel / FRP `TransportAdapterSlot` + WebRTC TURN & Authenticated Signaling
    // =========================================================================
    rpc(
        &http,
        &daemon_url,
        "fabric.tunnel.upsert",
        json!({
            "tunnel_id": "cf-homelab-ingress",
            "provider": "cloudflare-tunnel",
            "public_https_url": "https://mocon-hub.example.trycloudflare.com",
            "enabled": true
        }),
    )
    .await?;

    // Invite QR code now prioritizes the public Cloudflare Tunnel HTTPS ingress for cross-NAT mobile pairing!
    let tunnel_invite = rpc(&http, &daemon_url, "fabric.invite.create", json!({})).await?;
    assert!(
        tunnel_invite["pairing_uri"]
            .as_str()
            .unwrap()
            .contains("ep=https://mocon-hub.example.trycloudflare.com")
    );

    // Configure TURN server & verify ephemeral RFC 5389 / coturn HMAC-SHA1 credentials
    rpc(
        &http,
        &daemon_url,
        "fabric.webrtc.configure_turn",
        json!({
            "turn_urls": ["turn:turn.mocon.cloud:3478?transport=udp"],
            "turn_shared_secret": "coturn-cluster-secret-2026"
        }),
    )
    .await?;
    let ice_cfg = rpc(
        &http,
        &daemon_url,
        "fabric.webrtc.ice_config",
        json!({ "device_id": "dev-phone-01", "ttl_secs": 1800 }),
    )
    .await?;
    let ice_servers = ice_cfg["ice_servers"].as_array().unwrap();
    assert_eq!(ice_servers.len(), 2);
    assert!(
        ice_servers[1]["username"]
            .as_str()
            .unwrap()
            .ends_with(":dev-phone-01")
    );
    assert!(
        !ice_servers[1]["credential"]
            .as_str()
            .unwrap()
            .is_empty()
    );

    // Pair two devices (`Phone` & `Workstation`) and exchange WebRTC P2P SDP Offer/Answer over authenticated HTTP!
    let inv_a = rpc(&http, &daemon_url, "fabric.invite.create", json!({})).await?;
    let pair_a = rpc(
        &http,
        &daemon_url,
        "fabric.device.pair",
        json!({ "invite_code": inv_a["invite_code"], "display_name": "Phone A", "role": "mobile-ios" }),
    )
    .await?;
    let dev_a_id = pair_a["device"]["device_id"].as_str().unwrap().to_owned();
    let dev_a_tok = pair_a["credential"]["device_bearer_token"]
        .as_str()
        .unwrap()
        .to_owned();

    let inv_b = rpc(&http, &daemon_url, "fabric.invite.create", json!({})).await?;
    let pair_b = rpc(
        &http,
        &daemon_url,
        "fabric.device.pair",
        json!({ "invite_code": inv_b["invite_code"], "display_name": "Workstation B", "role": "desktop" }),
    )
    .await?;
    let dev_b_id = pair_b["device"]["device_id"].as_str().unwrap().to_owned();
    let dev_b_tok = pair_b["credential"]["device_bearer_token"]
        .as_str()
        .unwrap()
        .to_owned();

    let send_offer = http
        .post(format!("{daemon_url}/v1/webrtc/signal"))
        .bearer_auth(&dev_a_tok)
        .json(&json!({
            "target_device_id": dev_b_id,
            "signal_kind": "offer",
            "payload": { "sdp": "v=0\r\no=- 42 2 IN IP4 127.0.0.1\r\n" }
        }))
        .send()
        .await?;
    assert_eq!(send_offer.status(), StatusCode::OK);

    // Device A MUST NOT be allowed to snoop Device B's WebRTC signaling queue!
    let snoop_res = http
        .get(format!("{daemon_url}/v1/webrtc/poll/{dev_b_id}"))
        .bearer_auth(&dev_a_tok)
        .send()
        .await?;
    assert_eq!(snoop_res.status(), StatusCode::FORBIDDEN);

    // Device B drains its own signaling queue and receives Device A's SDP Offer!
    let polled_b: Value = http
        .get(format!("{daemon_url}/v1/webrtc/poll/{dev_b_id}"))
        .bearer_auth(&dev_b_tok)
        .send()
        .await?
        .json()
        .await?;
    let sigs = polled_b["signals"].as_array().unwrap();
    assert_eq!(sigs.len(), 1);
    assert_eq!(sigs[0]["sender_device_id"], dev_a_id);
    assert_eq!(sigs[0]["signal_kind"], "offer");

    // =========================================================================
    // 5. `Max-Frontier` Local Evidence Pre-Distillation (`consult_model` Compression Pipeline)
    // =========================================================================
    rpc(
        &http,
        &daemon_url,
        "billing.upsert_member",
        json!({
            "member_id": "frontier-cloud-pro",
            "model": "claude-opus-frontier",
            "tier": "pay-per-token-byok",
            "context_window": 200000,
            "cost_per_1m_micros": 15000000,
            "endpoint_url": format!("http://{frontier_addr}/v1/")
        }),
    )
    .await?;

    let verbose_nas_doc = "\
# =====================================================================
# Homelab Storage & ZFS Operations Manual (Internal Revision)
# =====================================================================

General overview paragraph discussing generic rack cabling, labeling conventions,
color-coded velcro straps, and cabinet airflow best practices across home offices.

-----------------------------------------------------------------------
Section 4.2: Critical Thresholds
ZFS pool scrub schedule MUST run every 7 days on Ring-01 NVMe Knowledge Vault.
NVMe SMART thermal alarm triggers at 52C and suspends heavy background indexing.
-----------------------------------------------------------------------

Appendix boilerplate footer with miscellaneous historical notes and formatting lines.
=======================================================================
";
    rpc(
        &http,
        &daemon_url,
        "rag.upsert",
        json!({
            "path": "ops/zfs-smart-manual.md",
            "content": verbose_nas_doc
        }),
    )
    .await?;

    rpc(
        &http,
        &daemon_url,
        "profile.set",
        json!({ "profile": "max-frontier" }),
    )
    .await?;

    let run_res = rpc(
        &http,
        &daemon_url,
        "harness.run.execute",
        json!({
            "title": "Summarize critical ZFS scrub & SMART thresholds",
            "prompt": "What are the ZFS scrub schedule and NVMe SMART 52C rules?",
            "nas_query": "ZFS scrub NVMe SMART 52C",
            "privacy_strict": false,
            "compress_evidence_locally": true,
            "max_lines_per_citation": 2,
            "verifier_id": "strict-cited-artifact",
            "goal_mode": true
        }),
    )
    .await?;

    assert_eq!(run_res["run"]["state"]["status"], "completed");
    let comp = &run_res["compressed_evidence"];
    assert!(
        comp["compressed_chars"].as_u64().unwrap() < comp["original_chars"].as_u64().unwrap(),
        "Expected local pre-distillation to compress NAS evidence before cloud egress: {comp}"
    );
    assert!(comp["estimated_tokens_saved"].as_u64().unwrap() > 0);

    let cloud_prompts = captured_cloud_prompts.lock().expect("prompt lock").clone();
    assert_eq!(cloud_prompts.len(), 1);
    assert!(cloud_prompts[0].contains("Locally Distilled NAS Evidence"));
    assert!(cloud_prompts[0].contains("ops/zfs-smart-manual.md"));
    assert!(!cloud_prompts[0].contains("color-coded velcro straps"));

    Ok(())
}
