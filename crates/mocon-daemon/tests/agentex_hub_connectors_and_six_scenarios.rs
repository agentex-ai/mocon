use anyhow::Result;
use mocon_daemon::{DaemonService, ipc_http_request, ipc_rpc_call, unique_test_ipc_endpoint};
use mocon_store::ByocStore;
use serde_json::json;
use std::path::Path;

#[tokio::test]
async fn zero_port_ipc_agentex_distribution_coturn_and_six_deterministic_engines_e2e() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let db_path = tmp.path().join("agentex-zero-port.sqlite3");
    let home_dir = tmp.path().join("home");
    std::fs::create_dir_all(home_dir.join(".cc-switch"))?;
    std::fs::create_dir_all(home_dir.join(".config/magpie"))?;

    let ipc_ep = unique_test_ipc_endpoint(tmp.path(), "hub");
    let ipc_uri = ipc_ep.to_uri();

    let store = ByocStore::open(&db_path)?;
    let svc = DaemonService::new(store, home_dir, ipc_uri.clone())?;
    let bg_ep = ipc_ep.clone();
    tokio::spawn(async move {
        let _ = svc.serve_ipc(&bg_ep).await;
    });

    // 1. Verify Strata-styled clean dashboard (/) & Tray HUD (/hud) over pure IPC
    let console_resp = ipc_http_request(&ipc_ep, "GET", "/", None, None).await?;
    assert_eq!(console_resp.status, 200);
    let console_html = console_resp.text();
    assert!(console_html.contains("--st-accent"));
    assert!(console_html.contains("Agentex"));

    let hud_resp = ipc_http_request(&ipc_ep, "GET", "/hud", None, None).await?;
    assert_eq!(hud_resp.status, 200);
    assert!(hud_resp.text().contains("id=\"hud-quick-panel\""));

    // 2. Verify Self-Hosted Relay + coturn Password & HMAC Dual-Mode Authentication
    let net_hmac = ipc_rpc_call(
        &ipc_ep,
        "agentex.network.configure",
        json!({
            "distribution_origin": "https://agentex.cc",
            "relay_wss_url": "wss://relay.agentex.cc/v1/dark-tunnel/connect",
            "relay_password": "internal-relay-pw-9988",
            "coturn_urls": ["turn:turn.agentex.cc:3478?transport=udp"],
            "coturn_auth_mode": "hmac-secret",
            "coturn_realm": "agentex.cc",
            "coturn_secret": "coturn-hmac-secret-7766",
            "include_public_stun_fallback": false,
        }),
        None,
    )
    .await?;
    assert_eq!(net_hmac["saved"], true);
    assert_eq!(net_hmac["config"]["has_relay_password"], true);
    assert_eq!(net_hmac["config"]["has_coturn_secret"], true);
    // Secrets MUST NEVER be echoed in public config view
    assert!(net_hmac["config"].get("relay_password").is_none());
    assert!(net_hmac["config"].get("coturn_secret").is_none());

    let ice_hmac = ipc_rpc_call(
        &ipc_ep,
        "fabric.webrtc.ice_config",
        json!({ "device_id": "dev-mobile-01", "ttl_secs": 600 }),
        None,
    )
    .await?;
    let servers = ice_hmac["ice_servers"].as_array().unwrap();
    assert_eq!(servers.len(), 1);
    assert!(
        servers[0]["username"]
            .as_str()
            .unwrap()
            .ends_with(":dev-mobile-01")
    );
    assert!(servers[0]["credential"].as_str().is_some());

    // Switch coturn to static username/password (`lt-cred-mech`) and verify ICE + deploy bundle
    let _ = ipc_rpc_call(
        &ipc_ep,
        "agentex.network.configure",
        json!({
            "coturn_auth_mode": "static-password",
            "coturn_username": "family-turn",
            "coturn_secret": "static-turn-pass",
        }),
        None,
    )
    .await?;
    let ice_static = ipc_rpc_call(&ipc_ep, "fabric.webrtc.ice_config", json!({}), None).await?;
    assert_eq!(
        ice_static["ice_servers"][0]["username"],
        "family-turn"
    );
    assert_eq!(
        ice_static["ice_servers"][0]["credential"],
        "static-turn-pass"
    );

    let deploy_bundle = ipc_rpc_call(&ipc_ep, "agentex.network.deploy_bundle", json!({}), None).await?;
    let turn_conf = deploy_bundle["coturn_turnserver_conf"].as_str().unwrap();
    assert!(turn_conf.contains("lt-cred-mech"));
    assert!(turn_conf.contains("denied-peer-ip=192.168.0.0-192.168.255.255"));

    // 3. Execute all 6 parameterized deterministic scenarios and verify real disk files & readbacks!
    // Scenario 1: Custom 6x6x6 warm-coast .cube LUT + 148x100x40mm enclosure
    let s1 = ipc_rpc_call(
        &ipc_ep,
        "scenario.execute",
        json!({
            "scenario_id": "film-and-design",
            "inputs": { "lut_size": 6, "grade_style": "warm-coast", "width_mm": 148.0, "depth_mm": 100.0, "height_mm": 40.0 }
        }),
        None,
    )
    .await?;
    assert_eq!(s1["verdict"]["verdict"], "passed");
    assert_eq!(s1["readback_proof"]["lut_3d_points_verified"], 216);
    assert!(Path::new(s1["readback_proof"]["cube_file_readback"].as_str().unwrap()).is_file());

    // Scenario 2: Custom file + Unified Diff isolated sandbox test
    let s2 = ipc_rpc_call(
        &ipc_ep,
        "scenario.execute",
        json!({
            "scenario_id": "programming-and-web",
            "inputs": {
                "target_file": "src/custom_gate.rs",
                "base_source": "pub fn gate_enabled() -> bool {\n    false\n}\n",
                "patch_diff": "--- a/src/custom_gate.rs\n+++ b/src/custom_gate.rs\n@@ -1,3 +1,3 @@\n pub fn gate_enabled() -> bool {\n-    false\n+    true\n }\n",
                "assert_contains": "true"
            }
        }),
        None,
    )
    .await?;
    assert_eq!(s2["verdict"]["verdict"], "passed");
    assert_eq!(s2["readback_proof"]["exit_code"], 0);

    // Scenario 3: Real OpenXML .docx generation + ZIP CRC32 readback (+ sibling agtx docx verification)
    let s3 = ipc_rpc_call(
        &ipc_ep,
        "scenario.execute",
        json!({
            "scenario_id": "office-and-analysis",
            "inputs": {
                "template_text": "验收方：{{甲方}}\n交付节点：{{节点}}",
                "fields": { "甲方": "星河实验室", "节点": "Agentex 零端口中枢" },
                "event_summary": "星河实验室交付复核"
            }
        }),
        None,
    )
    .await?;
    assert_eq!(s3["verdict"]["verdict"], "passed");
    assert_eq!(s3["readback_proof"]["docx_zip_entries_crc32_verified"], 4);
    assert_eq!(s3["readback_proof"]["template_placeholders_remaining"], 0);
    assert!(Path::new(s3["readback_proof"]["docx_file_path"].as_str().unwrap()).is_file());
    let s3_run_id = s3["run"]["run_id"].as_str().unwrap().to_owned();

    // Scenario 4: Custom offline markdown document indexing + exact line citation + persistent ledger
    let s4 = ipc_rpc_call(
        &ipc_ep,
        "scenario.execute",
        json!({
            "scenario_id": "knowledge-and-ledger",
            "inputs": {
                "doc_path": "acceptance/THERMAL-SPEC-09.md",
                "doc_body": "第一条：常规环境定义。\n第二条：满载连续运行 NVMe 峰值温度不得超过 49 摄氏度。\n第三条：封存归档。",
                "query": "NVMe 峰值温度 49",
                "asset_id": "EQ-NVME-09",
                "asset_name": "2TB 工业级存储环"
            }
        }),
        None,
    )
    .await?;
    assert_eq!(s4["verdict"]["verdict"], "passed");
    assert_eq!(s4["readback_proof"]["citation_doc"], "acceptance/THERMAL-SPEC-09.md");

    // Scenario 5: Zero-port IPC health readback + WEBVTT -> monotonic .srt file on disk
    let s5 = ipc_rpc_call(
        &ipc_ep,
        "scenario.execute",
        json!({ "scenario_id": "computer-and-web-ops" }),
        None,
    )
    .await?;
    assert_eq!(s5["verdict"]["verdict"], "passed");
    assert_eq!(s5["readback_proof"]["srt_cues_verified"], 2);
    assert!(Path::new(s5["readback_proof"]["srt_file_path"].as_str().unwrap()).is_file());

    // Scenario 6: Custom daily price series MA2/MA4 backtest + paper-orders.csv disk readback
    let s6 = ipc_rpc_call(
        &ipc_ep,
        "scenario.execute",
        json!({
            "scenario_id": "investing-and-backtest",
            "inputs": {
                "fast_ma": 2,
                "slow_ma": 4,
                "initial_capital": 50000.0,
                "prices_csv": "2026-05-01,50\n2026-05-02,49\n2026-05-03,48\n2026-05-04,52\n2026-05-05,55\n2026-05-06,51"
            }
        }),
        None,
    )
    .await?;
    assert_eq!(s6["verdict"]["verdict"], "passed");
    assert!(Path::new(s6["readback_proof"]["paper_orders_csv_path"].as_str().unwrap()).is_file());

    // 4. Verify `agentex.cc` Root-Level Hub Endpoint (`https://agentex.cc/{16B}`, zero `/s/`),
    // Subdomain Isolation (`relay.*`, `turn.*`, `api.*`, `pkg.*`), `share-front` 16B/8B Distribution,
    // and 1-Click Endpoint Rotation!
    let ep_status = ipc_rpc_call(&ipc_ep, "agentex.endpoint.status", json!({}), None).await?;
    let ep1_id = ep_status["endpoint"]["endpoint_id_base58"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(mocon_fabric::is_canonical_endpoint_id_base58(&ep1_id));
    assert_eq!(
        ep_status["endpoint"]["public_endpoint_url"],
        format!("https://agentex.cc/{ep1_id}")
    );
    assert_eq!(
        ep_status["endpoint"]["subdomains"]["relay_wss_url"],
        "wss://relay.agentex.cc/v1/dark-tunnel/connect"
    );
    assert_eq!(
        ep_status["endpoint"]["subdomains"]["api_origin"],
        "https://api.agentex.cc"
    );
    assert_eq!(
        ep_status["endpoint"]["subdomains"]["pkg_origin"],
        "https://pkg.agentex.cc"
    );

    // Root `GET /{endpoint_id}` resolves cleanly; unauthenticated `POST /{endpoint_id}/rpc` rejected (`401`) at edge
    let root_probe = ipc_http_request(&ipc_ep, "GET", &format!("/{ep1_id}"), None, None).await?;
    assert_eq!(root_probe.status, 200);
    let unauth_rpc = ipc_http_request(
        &ipc_ep,
        "POST",
        &format!("/{ep1_id}/rpc"),
        None,
        Some(&json!({"jsonrpc":"2.0","id":1,"method":"agentex.endpoint.status","params":{}})),
    )
    .await?;
    assert_eq!(unauth_rpc.status, 401);

    let created_share = ipc_rpc_call(
        &ipc_ep,
        "agentex.distribute.create",
        json!({
            "run_id": s3_run_id,
            "password": "share-pw-2026",
            "ttl_secs": 3600,
        }),
        None,
    )
    .await?;
    let share_id = created_share["share"]["share_id"].as_str().unwrap().to_owned();
    assert!(mocon_fabric::is_canonical_share_id_base58(&share_id));
    let dist_url = created_share["distribution_url"].as_str().unwrap();
    assert!(!dist_url.contains("/s/"));
    assert_eq!(
        dist_url,
        format!("https://agentex.cc/{ep1_id}/{share_id}#p=share-pw-2026")
    );
    assert!(
        !created_share["share"]["public_url_without_secret"]
            .as_str()
            .unwrap()
            .contains("share-pw-2026")
    );

    // Query-string `?p=` leak attempt over HTTP is strictly rejected with 400 Bad Request
    let leaked_query_resp = ipc_http_request(
        &ipc_ep,
        "GET",
        &format!("/{ep1_id}/{share_id}?p=share-pw-2026"),
        None,
        None,
    )
    .await?;
    assert_eq!(leaked_query_resp.status, 400);

    // Wrong password rejected on Hub
    assert!(
        ipc_rpc_call(
            &ipc_ep,
            "agentex.distribute.read_range",
            json!({ "share_id": share_id, "password": "wrong" }),
            None,
        )
        .await
        .is_err()
    );

    // Passing a dirty `?p=` query URL automatically sanitizes it into `#p=` fragment and verifies CRC32 range!
    let dirty_url = format!(
        "{}?p=share-pw-2026",
        created_share["share"]["public_url_without_secret"]
            .as_str()
            .unwrap()
    );
    let range_res = ipc_rpc_call(
        &ipc_ep,
        "agentex.distribute.read_range",
        json!({ "share_id": share_id, "link": dirty_url, "offset": 0, "max_bytes": 65536 }),
        None,
    )
    .await?;
    let sanitized = range_res["sanitized_link"].as_str().unwrap();
    assert!(!sanitized.contains("?p="));
    assert!(sanitized.ends_with("#p=share-pw-2026"));
    assert_eq!(range_res["range"]["eof"], true);
    assert!(
        range_res["range"]["utf8_preview"]
            .as_str()
            .unwrap()
            .contains("星河实验室")
    );

    // 5. Verify 1-Click Endpoint Rotation immediately retires old `/{ep1_id}` (`404`) and activates `/{ep2_id}` (`200`)
    let rotated = ipc_rpc_call(
        &ipc_ep,
        "agentex.endpoint.rotate",
        json!({ "rotate_secret": true }),
        None,
    )
    .await?;
    assert_eq!(rotated["retired_endpoint_id"], ep1_id);
    let ep2_id = rotated["endpoint"]["endpoint_id_base58"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_ne!(ep1_id, ep2_id);
    assert!(mocon_fabric::is_canonical_endpoint_id_base58(&ep2_id));

    let old_ep_resp = ipc_http_request(&ipc_ep, "GET", &format!("/{ep1_id}"), None, None).await?;
    assert_eq!(old_ep_resp.status, 404);
    let new_ep_resp = ipc_http_request(&ipc_ep, "GET", &format!("/{ep2_id}"), None, None).await?;
    assert_eq!(new_ep_resp.status, 200);

    // Revocation immediately blocks reads
    let _ = ipc_rpc_call(
        &ipc_ep,
        "agentex.distribute.revoke",
        json!({ "share_id": share_id }),
        None,
    )
    .await?;
    assert!(
        ipc_rpc_call(
            &ipc_ep,
            "agentex.distribute.read_range",
            json!({ "share_id": share_id, "password": "share-pw-2026" }),
            None,
        )
        .await
        .is_err()
    );

    Ok(())
}
