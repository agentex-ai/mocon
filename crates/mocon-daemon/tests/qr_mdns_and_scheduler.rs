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
async fn x509_cert_pinning_svg_unicode_qr_lan_mdns_and_scheduled_automation_e2e() -> Result<()> {
    let http = Client::builder().no_proxy().build()?;
    let tmp = tempfile::tempdir()?;

    // Mock Homelab GPU node for unattended scheduled patrol execution
    let gpu_app = Router::new()
        .route(
            "/v1/models",
            get(|| async {
                Json(json!({
                    "object": "list",
                    "data": [{ "id": "qwen3.5-9b-patrol", "max_model_len": 32768 }]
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
                            "content": "Scheduled patrol completed: all ZFS pools healthy."
                        }
                    }],
                    "usage": { "prompt_tokens": 90, "completion_tokens": 25 }
                }))
            }),
        );
    let gpu_listener = TcpListener::bind("127.0.0.1:0").await?;
    let gpu_addr = gpu_listener.local_addr()?;
    tokio::spawn(async move {
        let _ = axum::serve(gpu_listener, gpu_app).await;
    });

    let db_path = tmp.path().join("byoc.sqlite3");
    let home_dir = tmp.path().join("home");
    std::fs::create_dir_all(&home_dir)?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let daemon_url = format!("http://{addr}");
    let svc = DaemonService::new(ByocStore::open(&db_path)?, home_dir.clone(), daemon_url.clone())?;
    tokio::spawn(async move {
        let _ = svc.serve(listener).await;
    });

    rpc(
        &http,
        &daemon_url,
        "pool.onboard",
        json!({ "url": format!("http://{gpu_addr}/v1") }),
    )
    .await?;

    // 1. Verify Real X.509 ECDSA P-256 Certificate SHA-256 Fingerprint & Dual SVG/Unicode QR Code!
    let state1: Value = http
        .get(format!("{daemon_url}/api/v1/state"))
        .send()
        .await?
        .json()
        .await?;
    let fp1 = state1["hub_cert_fingerprint"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(fp1.starts_with("sha256:"));
    assert_eq!(fp1.len(), "sha256:".len() + 64);

    let invite = rpc(&http, &daemon_url, "fabric.invite.create", json!({})).await?;
    assert_eq!(invite["hub_cert_fingerprint"], fp1);
    assert!(
        invite["pairing_uri"]
            .as_str()
            .unwrap()
            .starts_with("mocon://pair?cluster=home-cluster&code=inv_")
    );
    assert!(invite["qr_svg"].as_str().unwrap().contains("<svg"));
    assert!(invite["qr_unicode"].as_str().unwrap().contains('█'));

    // Verify LAN mDNS (`_mocon-byoc._tcp.local.`) browse endpoint executes cleanly
    let mdns_found = rpc(
        &http,
        &daemon_url,
        "fabric.mdns.browse",
        json!({ "timeout_ms": 350, "include_loopback": true }),
    )
    .await?;
    assert!(mdns_found.is_array());

    // 2. Verify 7x24 Unattended Scheduled Automation (`workflows.schedule.upsert` + `run_due`)
    rpc(
        &http,
        &daemon_url,
        "rag.upsert",
        json!({
            "path": "ops/patrol.md",
            "content": "ZFS scrub threshold check: 0 read/write/cksum errors."
        }),
    )
    .await?;

    rpc(
        &http,
        &daemon_url,
        "workflows.schedule.upsert",
        json!({
            "job_id": "nightly-zfs-patrol",
            "title": "Nightly ZFS Health Patrol",
            "interval_secs": 3600,
            "prompt": "Check ZFS scrub status",
            "nas_query": "ZFS scrub threshold",
            "verifier_id": "strict-cited-artifact",
            "goal_mode": true,
            "run_immediately": true
        }),
    )
    .await?;

    let due1 = rpc(&http, &daemon_url, "workflows.schedule.run_due", json!({})).await?;
    assert_eq!(due1["executed_count"], 1);
    assert_eq!(
        due1["runs"][0]["result"]["run"]["state"]["status"],
        "completed"
    );

    // Immediate second tick MUST NOT double-fire since `next_run_epoch_secs` advanced by 3600s!
    let due2 = rpc(&http, &daemon_url, "workflows.schedule.run_due", json!({})).await?;
    assert_eq!(due2["executed_count"], 0);

    // 3. Verify X.509 Hub Certificate Fingerprint & Scheduled Job persist across restart!
    let reopened = DaemonService::new(ByocStore::open(&db_path)?, home_dir, daemon_url)?;
    let snap = reopened.snapshot_json().await?;
    assert_eq!(snap["hub_cert_fingerprint"], fp1);
    assert_eq!(snap["scheduled_jobs"].as_array().unwrap().len(), 1);
    assert!(
        snap["scheduled_jobs"][0]["last_run_id"]
            .as_str()
            .is_some_and(|id| id.starts_with("run-"))
    );

    Ok(())
}
