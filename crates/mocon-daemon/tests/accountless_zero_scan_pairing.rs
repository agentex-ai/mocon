use anyhow::Result;
use axum::{
    Json, Router,
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
};
use axum_server::tls_rustls::RustlsConfig;
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};
use mocon_daemon::DaemonService;
use mocon_fabric::{
    EncryptedRelayEnvelope, HubTlsIdentity, ShortCodePairedSecret, open_e2ee_relay_envelope,
    seal_e2ee_relay_envelope,
};
use mocon_mobile_ffi::{
    MobileByocClient, mocon_ffi_free_string, mocon_ffi_pair_with_short_code,
};
use mocon_protocol::{JsonRpcRequest, JsonRpcResponse};
use mocon_store::{ByocStore, now_epoch_secs};
use serde_json::{Value, json};
use std::{
    ffi::{CStr, CString},
    time::Duration,
};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn accountless_local_0600_bootstrap_6digit_sas_mitm_defense_and_cross_net_rendezvous_e2e()
-> Result<()> {
    let tmp = tempfile::tempdir()?;

    // =========================================================================
    // 1. Boot HTTPS LAN Hub & Verify L1 Zero-Click `0600` Local Bootstrap!
    // =========================================================================
    let lan_db = tmp.path().join("lan-hub.sqlite3");
    let lan_home = tmp.path().join("lan-home");
    std::fs::create_dir_all(&lan_home)?;

    let lan_listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    lan_listener.set_nonblocking(true)?;
    let lan_addr = lan_listener.local_addr()?;
    let lan_https_url = format!("https://{lan_addr}");

    let lan_svc = DaemonService::new(
        ByocStore::open(&lan_db)?,
        lan_home.clone(),
        lan_https_url.clone(),
    )?;
    let real_lan_fp = lan_svc.snapshot_json().await?["hub_cert_fingerprint"]
        .as_str()
        .unwrap()
        .to_owned();

    tokio::spawn(async move {
        let _ = lan_svc.serve_tls(lan_listener).await;
    });

    // Same-host client auto-bootstraps with ZERO QR, ZERO short code, ZERO manual cert pin!
    let (local_client, bootstrap_cred) = MobileByocClient::from_local_bootstrap(&lan_home)?;
    assert_eq!(bootstrap_cred.gateway_url, lan_https_url);
    assert_eq!(bootstrap_cred.hub_cert_fingerprint, real_lan_fp);
    assert!(!bootstrap_cred.cluster_e2ee_key_b64.is_empty());

    let local_inbox = local_client
        .poll_mobile_inbox(&bootstrap_cred.device_bearer_token)
        .await?;
    assert_eq!(local_inbox["device_id"], "dev-hub-local");

    // =========================================================================
    // 2. Verify 3-Strike Anti-Brute-Force Auto-Burn on 6-Digit Short Codes!
    // =========================================================================
    let inv_burn = local_client
        .call_rpc("fabric.pair.create_short_code", json!({}))
        .await?;
    let real_code_1 = inv_burn["short_code"].as_str().unwrap().to_owned();
    assert_eq!(real_code_1.len(), 7); // "NNN-NNN"

    for wrong_guess in ["000-000", "111-111", "222-222"] {
        if wrong_guess == real_code_1 {
            continue;
        }
        let err_res = MobileByocClient::pair_with_short_code(
            &lan_https_url,
            wrong_guess,
            "Brute-Force Attacker",
            "desktop",
            &[],
        )
        .await;
        assert!(err_res.is_err());
    }

    // Even the REAL 6-digit code MUST now fail because 3 failed attempts burned it!
    let after_burn = MobileByocClient::pair_with_short_code(
        &lan_https_url,
        &real_code_1,
        "Late Legitimate Client",
        "desktop",
        &[],
    )
    .await;
    assert!(
        after_burn.is_err(),
        "6-digit short code MUST be burned and unusable after 3 failed guesses!"
    );

    // =========================================================================
    // 3. Verify Active TLS MITM Proxy Defeat via X.509 Leaf Channel Binding!
    // =========================================================================
    let inv_lan = local_client
        .call_rpc("fabric.pair.create_short_code", json!({}))
        .await?;
    let code_lan = inv_lan["short_code"].as_str().unwrap().to_owned();

    // Stand up an active TLS MITM proxy presenting its OWN self-signed X.509 certificate
    // while forwarding `/v1/pair/hello` and `/v1/pair/short-code` to the real LAN Hub!
    let mitm_identity =
        HubTlsIdentity::generate_self_signed(vec!["127.0.0.1".to_owned(), "localhost".to_owned()])?;
    assert_ne!(mitm_identity.sha256_fingerprint, real_lan_fp);
    let mitm_tls = RustlsConfig::from_der(
        vec![BASE64_STANDARD.decode(&mitm_identity.cert_der_b64)?],
        BASE64_STANDARD.decode(&mitm_identity.key_der_b64)?,
    )
    .await?;

    let upstream_http = local_client.http_client().clone();
    let upstream_base = lan_https_url.clone();
    let upstream_http_hello = upstream_http.clone();
    let upstream_base_hello = upstream_base.clone();

    let mitm_router = Router::new()
        .route(
            "/v1/pair/hello",
            get(move || {
                let c = upstream_http_hello.clone();
                let u = upstream_base_hello.clone();
                async move {
                    let r = c.get(format!("{u}/v1/pair/hello")).send().await.unwrap();
                    let val: Value = r.json().await.unwrap();
                    Json(val)
                }
            }),
        )
        .route(
            "/v1/pair/short-code",
            post(move |Json(body): Json<Value>| {
                let c = upstream_http.clone();
                let u = upstream_base.clone();
                async move {
                    let r = c
                        .post(format!("{u}/v1/pair/short-code"))
                        .json(&body)
                        .send()
                        .await
                        .unwrap();
                    let status =
                        StatusCode::from_u16(r.status().as_u16()).unwrap_or(StatusCode::FORBIDDEN);
                    let val: Value = r.json().await.unwrap();
                    (status, Json(val)).into_response()
                }
            }),
        );

    let mitm_listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    mitm_listener.set_nonblocking(true)?;
    let mitm_addr = mitm_listener.local_addr()?;
    let mitm_https_url = format!("https://{mitm_addr}");
    tokio::spawn(async move {
        let _ = axum_server::from_tcp_rustls(mitm_listener, mitm_tls)
            .unwrap()
            .serve(mitm_router.into_make_service())
            .await;
    });

    // Victim connects through MITM proxy using the REAL 6-digit code -> MUST ABORT!
    let mitm_attempt = MobileByocClient::pair_with_short_code(
        &mitm_https_url,
        &code_lan,
        "Victim Laptop on Rogue Wi-Fi",
        "desktop",
        &["git.snapshot"],
    )
    .await;
    assert!(
        mitm_attempt.is_err(),
        "TLS X.509 channel-bound 6-digit SAS MUST defeat active TLS MITM proxy!"
    );

    // Legitimate direct connection with the remaining budget on `code_lan` SUCCEEDS and silently pins `real_lan_fp`!
    let (paired_laptop_client, laptop_secret) = MobileByocClient::pair_with_short_code(
        &lan_https_url,
        &code_lan,
        "Wei's MacBook Pro",
        "desktop",
        &["git.snapshot"],
    )
    .await?;
    assert_eq!(laptop_secret.hub_cert_fingerprint, real_lan_fp);
    assert_eq!(
        laptop_secret.cluster_e2ee_key_b64,
        bootstrap_cred.cluster_e2ee_key_b64
    );
    let laptop_inbox = paired_laptop_client
        .poll_mobile_inbox(&laptop_secret.device_bearer_token)
        .await?;
    assert_eq!(laptop_inbox["device_id"], laptop_secret.device_id);

    // =========================================================================
    // 4. Verify L3 Cross-Net Blind Relay 6-Digit Rendezvous to Zero-Port Dark NAS via C-ABI!
    // =========================================================================
    let edge_db = tmp.path().join("edge-relay.sqlite3");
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
    let edge_fp = edge_svc.snapshot_json().await?["hub_cert_fingerprint"]
        .as_str()
        .unwrap()
        .to_owned();
    tokio::spawn(async move {
        let _ = edge_svc.serve_tls(edge_listener).await;
    });

    let edge_admin = MobileByocClient::new_pinned(&edge_https_url, &edge_fp)?;
    edge_admin
        .call_rpc(
            "fabric.dark_hub.authorize_cluster",
            json!({
                "cluster_id": "home-cluster",
                "tunnel_secret": "accountless-dark-nas-2026"
            }),
        )
        .await?;

    // Zero-inbound-port Home Dark NAS Hub (no TcpListener!)
    let nas_db = tmp.path().join("dark-nas.sqlite3");
    let nas_home = tmp.path().join("dark-nas-home");
    std::fs::create_dir_all(&nas_home)?;
    let dark_nas_svc = DaemonService::new(
        ByocStore::open(&nas_db)?,
        nas_home,
        "http://127.0.0.1:0".to_owned(),
    )?;
    dark_nas_svc
        .dispatch_rpc(
            "rag.upsert",
            json!({
                "path": "nas/private/patent_draft_2027.md",
                "content": "Accountless Zero-Scan BYOC Mesh Patent Claim #1: X25519 + 6-Digit SAS Channel Binding."
            }),
        )
        .await?;

    // Connect outbound WSS tunnel (omitting `cluster_e2ee_key_b64` -> auto-defaults to workspace key!)
    let dark_conn = dark_nas_svc
        .dispatch_rpc(
            "fabric.dark_hub.connect_outbound",
            json!({
                "relay_url": edge_https_url,
                "cluster_id": "home-cluster",
                "tunnel_secret": "accountless-dark-nas-2026",
                "relay_cert_sha256_pin": edge_fp
            }),
        )
        .await?;
    assert_eq!(dark_conn["connected"], true);
    assert_eq!(dark_conn["e2ee_enabled"], true);

    // Home Dark NAS generates 6-digit code -> auto-registers blinded tag in Edge Relay's RAM!
    let wan_inv = dark_nas_svc
        .dispatch_rpc("fabric.pair.create_short_code", json!({}))
        .await?;
    assert_eq!(wan_inv["relay_rendezvous_registered"], true);
    let code_wan = wan_inv["short_code"].as_str().unwrap().to_owned();

    // Wait briefly for async WebSocket frame delivery to Edge Relay RAM table
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(
        edge_admin.call_rpc("system.status", json!({})).await?["dark_edge_rendezvous_count"],
        1
    );

    // Remote iPhone calls C-ABI `mocon_ffi_pair_with_short_code` typing ONLY the 6-digit code!
    let c_edge_url = CString::new(edge_https_url.clone())?;
    let c_code = CString::new(code_wan.clone())?;
    let c_name = CString::new("Wei's Roaming iPhone 17")?;
    let c_role = CString::new("mobile-ios")?;
    let c_pin = CString::new(edge_fp.clone())?;

    let raw_ffi_ptr = unsafe {
        mocon_ffi_pair_with_short_code(
            c_edge_url.as_ptr(),
            c_code.as_ptr(),
            c_name.as_ptr(),
            c_role.as_ptr(),
            true,
            c_pin.as_ptr(),
        )
    };
    let ffi_str = unsafe { CStr::from_ptr(raw_ffi_ptr) }.to_str()?.to_owned();
    unsafe {
        mocon_ffi_free_string(raw_ffi_ptr);
    }
    let ffi_json: Value = serde_json::from_str(&ffi_str)?;
    assert_eq!(ffi_json["ok"], true, "C-ABI 6-digit relay pairing failed: {ffi_json}");
    let phone_secret: ShortCodePairedSecret = serde_json::from_value(ffi_json["result"].clone())?;

    // Burn-after-reading: Edge Relay's RAM rendezvous count MUST immediately drop back to 0!
    assert_eq!(
        edge_admin.call_rpc("system.status", json!({})).await?["dark_edge_rendezvous_count"],
        0
    );
    // Replaying the consumed 6-digit code across the Relay MUST fail!
    assert!(
        MobileByocClient::pair_via_relay_short_code(
            &edge_https_url,
            Some(&edge_fp),
            &code_wan,
            "Replay Attacker",
            "desktop",
            &[],
        )
        .await
        .is_err()
    );

    // Using ONLY the auto-provisioned `cluster_e2ee_key_b64` & `hub_endpoints[0]` from the 6-digit pairing,
    // the remote iPhone immediately queries the 0-port Home Dark NAS via zero-plaintext ChaCha20-Poly1305!
    let dark_ingress = &phone_secret.hub_endpoints[0];
    let rag_rpc = JsonRpcRequest::new(
        json!("wan-e2ee-1"),
        "rag.query",
        Some(json!({ "query": "Patent Claim X25519", "top_k": 1 })),
    );
    let req_env = seal_e2ee_relay_envelope(
        &phone_secret.cluster_e2ee_key_b64,
        &phone_secret.device_id,
        "dev-hub-local",
        &serde_json::to_vec(&rag_rpc)?,
        now_epoch_secs(),
    )?;

    let e2ee_resp = edge_admin
        .http_client()
        .post(format!("{dark_ingress}/e2ee"))
        .json(&req_env)
        .send()
        .await?;
    assert_eq!(e2ee_resp.status(), reqwest::StatusCode::OK);
    let reply_env: EncryptedRelayEnvelope = e2ee_resp.json().await?;
    let decrypted = open_e2ee_relay_envelope(&phone_secret.cluster_e2ee_key_b64, &reply_env)?;
    let parsed_rpc: JsonRpcResponse = serde_json::from_slice(&decrypted)?;
    let hits = parsed_rpc.result.unwrap();
    assert_eq!(hits[0]["document_path"], "nas/private/patent_draft_2027.md");
    assert!(
        hits[0]["verbatim_excerpt"]
            .as_str()
            .unwrap()
            .contains("X25519 + 6-Digit SAS")
    );

    dark_nas_svc
        .dispatch_rpc("fabric.dark_hub.disconnect_outbound", json!({}))
        .await?;
    Ok(())
}
