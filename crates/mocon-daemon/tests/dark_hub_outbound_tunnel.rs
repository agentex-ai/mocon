use anyhow::Result;
use futures_util::future::join_all;
use mocon_daemon::DaemonService;
use mocon_fabric::{
    EncryptedRelayEnvelope, generate_cluster_e2ee_key_b64, open_e2ee_relay_envelope,
    seal_e2ee_relay_envelope,
};
use mocon_mobile_ffi::MobileByocClient;
use mocon_protocol::{JsonRpcRequest, JsonRpcResponse};
use mocon_store::{ByocStore, now_epoch_secs};
use reqwest::StatusCode;
use serde_json::json;
use std::time::Duration;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn dark_hub_zero_inbound_outbound_wss_tunnel_and_blind_e2ee_relay_e2e() -> Result<()> {
    let tmp = tempfile::tempdir()?;

    // =========================================================================
    // 1. Boot Cloud Edge Relay Daemon over Native ECDSA P-256 HTTPS (`serve_tls`)
    //    NOTE: Cloud Edge NEVER holds `cluster_e2ee_key_b64` or NAS documents!
    // =========================================================================
    let edge_db = tmp.path().join("cloud-edge-relay.sqlite3");
    let edge_home = tmp.path().join("edge-home");
    std::fs::create_dir_all(&edge_home)?;

    let edge_listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    edge_listener.set_nonblocking(true)?;
    let edge_addr = edge_listener.local_addr()?;
    let edge_https_url = format!("https://{edge_addr}");

    let edge_svc = DaemonService::new(
        ByocStore::open(&edge_db)?,
        edge_home,
        edge_https_url.clone(),
    )?;
    let edge_cert_fp = edge_svc.snapshot_json().await?["hub_cert_fingerprint"]
        .as_str()
        .unwrap()
        .to_owned();

    tokio::spawn(async move {
        let _ = edge_svc.serve_tls(edge_listener).await;
    });

    let edge_admin = MobileByocClient::new_pinned(&edge_https_url, &edge_cert_fp)?;
    let auth_res = edge_admin
        .call_rpc(
            "fabric.dark_hub.authorize_cluster",
            json!({
                "cluster_id": "home-dark-nas",
                "tunnel_secret": "dark-nas-hmac-secret-2026"
            }),
        )
        .await?;
    assert_eq!(auth_res["authorized"], true);

    // =========================================================================
    // 2. Initialize Home Dark NAS Hub with ZERO Inbound Listening Ports!
    //    (No `TcpListener`, no `serve`, no `serve_tls` — 100% unreachable inbound!)
    // =========================================================================
    let nas_db = tmp.path().join("home-dark-nas.sqlite3");
    let nas_home = tmp.path().join("nas-home");
    std::fs::create_dir_all(&nas_home)?;

    let home_dark_svc = DaemonService::new(
        ByocStore::open(&nas_db)?,
        nas_home,
        "http://127.0.0.1:0".to_owned(),
    )?;

    // Populate private NAS Vault document & 3A run strictly inside the isolated Dark Hub
    home_dark_svc
        .dispatch_rpc(
            "rag.upsert",
            json!({
                "path": "nas/vault/raid_z2_topology.md",
                "content": "RAID-Z2 Pool Tank0 Status: ONLINE (0 read/write/cksum errors).\nNVMe Cache Bay-7 Serial: SN-DARK-99481 Temp 36C."
            }),
        )
        .await?;
    let created_run = home_dark_svc
        .dispatch_rpc(
            "harness.run.create",
            json!({
                "title": "Dark NAS Zero-Inbound SMART Audit",
                "goal_mode": true
            }),
        )
        .await?;
    let created_run_id = created_run["run_id"].as_str().unwrap().to_owned();

    // Workspace 256-bit ChaCha20-Poly1305 E2EE key shared ONLY between Home NAS & User's Mobile Phone
    let workspace_e2ee_key = generate_cluster_e2ee_key_b64()?;

    // =========================================================================
    // 3. Verify MITM Certificate Pin Rejection & Wrong HMAC Secret Rejection
    // =========================================================================
    let bad_pin = home_dark_svc
        .dispatch_rpc(
            "fabric.dark_hub.connect_outbound",
            json!({
                "relay_url": edge_https_url,
                "cluster_id": "home-dark-nas",
                "tunnel_secret": "dark-nas-hmac-secret-2026",
                "cluster_e2ee_key_b64": workspace_e2ee_key,
                "relay_cert_sha256_pin": "sha256:ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff"
            }),
        )
        .await;
    assert!(
        bad_pin.is_err(),
        "Outbound Dark Hub WSS tunnel must reject mismatched Edge X.509 fingerprint!"
    );

    let bad_hmac = home_dark_svc
        .dispatch_rpc(
            "fabric.dark_hub.connect_outbound",
            json!({
                "relay_url": edge_https_url,
                "cluster_id": "home-dark-nas",
                "tunnel_secret": "wrong-hmac-secret-999",
                "cluster_e2ee_key_b64": workspace_e2ee_key,
                "relay_cert_sha256_pin": edge_cert_fp
            }),
        )
        .await;
    assert!(
        bad_hmac.is_err(),
        "Outbound Dark Hub WSS tunnel must reject invalid HMAC-SHA256 secret!"
    );

    // =========================================================================
    // 4. Connect Outbound WSS Reverse Tunnel from Zero-Port Home Dark NAS -> Cloud Edge
    // =========================================================================
    let connected_status = home_dark_svc
        .dispatch_rpc(
            "fabric.dark_hub.connect_outbound",
            json!({
                "relay_url": edge_https_url,
                "cluster_id": "home-dark-nas",
                "tunnel_secret": "dark-nas-hmac-secret-2026",
                "cluster_e2ee_key_b64": workspace_e2ee_key,
                "relay_cert_sha256_pin": edge_cert_fp
            }),
        )
        .await?;
    assert_eq!(connected_status["connected"], true);
    assert_eq!(connected_status["e2ee_enabled"], true);
    assert_eq!(connected_status["tls_cert_pinned"], true);
    let expected_ingress = format!("{edge_https_url}/v1/dark-tunnel/cluster/home-dark-nas");
    assert_eq!(connected_status["public_ingress_url"], expected_ingress);

    // Verify QR invite generation on the Dark Hub automatically advertises the Dark Tunnel ingress!
    let dark_invite = home_dark_svc
        .dispatch_rpc("fabric.invite.create", json!({}))
        .await?;
    assert_eq!(dark_invite["endpoints"][0], expected_ingress);

    // Verify Cloud Edge lists the active Dark Hub tunnel
    let edge_tunnels = edge_admin
        .call_rpc("fabric.dark_hub.list_edge_tunnels", json!({}))
        .await?;
    assert_eq!(edge_tunnels.as_array().unwrap().len(), 1);
    assert_eq!(edge_tunnels[0]["cluster_id"], "home-dark-nas");

    // =========================================================================
    // 5. Remote Mobile Phone Queries Private NAS Vault via Zero-Plaintext ChaCha20-Poly1305 E2EE!
    // =========================================================================
    let mobile_https = MobileByocClient::new_pinned(&edge_https_url, &edge_cert_fp)?
        .http_client()
        .clone();

    let rag_rpc = JsonRpcRequest::new(
        json!("req-e2ee-rag-1"),
        "rag.query",
        Some(json!({ "query": "SN-DARK-99481 RAID-Z2", "top_k": 2 })),
    );
    let sealed_req = seal_e2ee_relay_envelope(
        &workspace_e2ee_key,
        "dev-wei-iphone",
        "dev-hub-local",
        &serde_json::to_vec(&rag_rpc)?,
        now_epoch_secs(),
    )?;

    // Confirm Cloud Edge payload contains zero plaintext
    let wire_json = serde_json::to_string(&sealed_req)?;
    assert!(!wire_json.contains("SN-DARK-99481"));
    assert!(!wire_json.contains("rag.query"));

    let e2ee_http_resp = mobile_https
        .post(format!("{expected_ingress}/e2ee"))
        .json(&sealed_req)
        .send()
        .await?;
    assert_eq!(e2ee_http_resp.status(), StatusCode::OK);
    let sealed_reply: EncryptedRelayEnvelope = e2ee_http_resp.json().await?;

    // Confirm response on Cloud Edge also contains zero plaintext
    let reply_wire_json = serde_json::to_string(&sealed_reply)?;
    assert!(!reply_wire_json.contains("Tank0"));
    assert!(!reply_wire_json.contains("raid_z2_topology.md"));

    // Mobile phone decrypts ChaCha20-Poly1305 response using workspace_e2ee_key
    let plain_reply_bytes = open_e2ee_relay_envelope(&workspace_e2ee_key, &sealed_reply)?;
    let rag_rpc_resp: JsonRpcResponse = serde_json::from_slice(&plain_reply_bytes)?;
    assert!(rag_rpc_resp.error.is_none());
    let hits = rag_rpc_resp.result.unwrap();
    let hits_arr = hits.as_array().expect("rag.query returns citation array");
    assert!(!hits_arr.is_empty());
    assert_eq!(
        hits_arr[0]["document_path"],
        "nas/vault/raid_z2_topology.md"
    );
    assert!(
        hits_arr[0]["verbatim_excerpt"]
            .as_str()
            .unwrap()
            .contains("SN-DARK-99481")
    );
    assert!(!hits_arr[0]["content_sha256"].as_str().unwrap().is_empty());

    // =========================================================================
    // 6. Forged / Wrong-Key E2EE Envelope Fails Safely Without Dropping Persistent Tunnel!
    // =========================================================================
    let attacker_key = generate_cluster_e2ee_key_b64()?;
    let forged_env = seal_e2ee_relay_envelope(
        &attacker_key,
        "dev-attacker",
        "dev-hub-local",
        &serde_json::to_vec(&JsonRpcRequest::new(json!(99), "system.status", None))?,
        now_epoch_secs(),
    )?;
    let forged_resp = mobile_https
        .post(format!("{expected_ingress}/e2ee"))
        .json(&forged_env)
        .send()
        .await?;
    assert_eq!(forged_resp.status(), StatusCode::BAD_REQUEST);

    // Immediately fire 6 concurrent multiplexed E2EE requests over the SAME single outbound WSS connection!
    let mut concurrent_futs = Vec::new();
    for idx in 0..6u64 {
        let client = mobile_https.clone();
        let url = format!("{expected_ingress}/e2ee");
        let key = workspace_e2ee_key.clone();
        concurrent_futs.push(tokio::spawn(async move {
            let rpc = JsonRpcRequest::new(json!(100 + idx), "system.status", Some(json!({})));
            let env = seal_e2ee_relay_envelope(
                &key,
                "dev-wei-iphone",
                "dev-hub-local",
                &serde_json::to_vec(&rpc).unwrap(),
                now_epoch_secs(),
            )
            .unwrap();
            let r = client.post(&url).json(&env).send().await.unwrap();
            assert_eq!(r.status(), StatusCode::OK);
            let enc_out: EncryptedRelayEnvelope = r.json().await.unwrap();
            let plain = open_e2ee_relay_envelope(&key, &enc_out).unwrap();
            let parsed: JsonRpcResponse = serde_json::from_slice(&plain).unwrap();
            parsed.result.unwrap()
        }));
    }
    for join_res in join_all(concurrent_futs).await {
        let snap_val = join_res?;
        assert_eq!(snap_val["runs"][0]["run_id"], created_run_id);
    }

    // =========================================================================
    // 7. Verify Direct Cluster Bearer RPC Guard & Clean Outbound Tunnel Teardown
    // =========================================================================
    let unauth_rpc = mobile_https
        .post(format!("{expected_ingress}/rpc"))
        .json(&JsonRpcRequest::new(json!(7), "system.status", None))
        .send()
        .await?;
    assert_eq!(unauth_rpc.status(), StatusCode::UNAUTHORIZED);

    let authed_rpc = mobile_https
        .post(format!("{expected_ingress}/rpc"))
        .bearer_auth("dark-nas-hmac-secret-2026")
        .json(&JsonRpcRequest::new(json!(8), "system.status", None))
        .send()
        .await?;
    assert_eq!(authed_rpc.status(), StatusCode::OK);
    let authed_rpc_json: JsonRpcResponse = authed_rpc.json().await?;
    assert_eq!(authed_rpc_json.result.unwrap()["nas_doc_count"], 1);

    let final_dark_status = home_dark_svc
        .dispatch_rpc("fabric.dark_hub.status", json!({}))
        .await?;
    assert!(
        final_dark_status["serviced_requests"].as_u64().unwrap() >= 8,
        "Expected >= 8 multiplexed requests serviced by Dark Hub, got: {final_dark_status}"
    );

    // Disconnect outbound tunnel from Home Dark NAS -> subsequent Edge forwards return 502 Bad Gateway
    home_dark_svc
        .dispatch_rpc("fabric.dark_hub.disconnect_outbound", json!({}))
        .await?;
    tokio::time::sleep(Duration::from_millis(80)).await;

    let after_disconnect = mobile_https
        .post(format!("{expected_ingress}/e2ee"))
        .json(&sealed_req)
        .send()
        .await?;
    assert_eq!(after_disconnect.status(), StatusCode::BAD_GATEWAY);

    Ok(())
}
