use anyhow::Result;
use axum::{Router, routing::get};
use mocon_daemon::DaemonService;
use mocon_fabric::classify_interface_kind;
use mocon_plugin_market::{
    AnonymousPluginLicenseClaims, generate_publisher_keypair,
    issue_anonymous_plugin_license_token, publish_plugin_bundle, scaffold_plugin, sign_plugin_dir,
};
use mocon_protocol::{JsonRpcRequest, JsonRpcResponse};
use mocon_store::ByocStore;
use reqwest::Client;
use serde_json::{Value, json};
use std::net::Ipv4Addr;
use tokio::net::TcpListener;

async fn rpc_raw(
    http: &Client,
    base_url: &str,
    method: &str,
    params: Value,
) -> Result<JsonRpcResponse> {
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
async fn isolated_patch_sandbox_url_skill_lock_commercial_license_wiring_guardian_and_mesh_peers_e2e()
-> Result<()> {
    let tmp = tempfile::tempdir()?;
    let home_dir = tmp.path().join("home");
    let data_dir = tmp.path().join("data");
    std::fs::create_dir_all(&home_dir)?;
    std::fs::create_dir_all(&data_dir)?;

    // Pre-populate original external IDE configs before Mocon ever touches them
    let cursor_cfg_path = home_dir.join(".cursor/mocon-gateway.json");
    std::fs::create_dir_all(cursor_cfg_path.parent().unwrap())?;
    let original_cursor_bytes = b"{\n  \"editorTheme\": \"tokyo-night\"\n}\n";
    std::fs::write(&cursor_cfg_path, original_cursor_bytes)?;

    let zed_cfg_path = home_dir.join(".config/zed/settings.json");
    std::fs::create_dir_all(zed_cfg_path.parent().unwrap())?;
    std::fs::write(&zed_cfg_path, b"{\n  \"vim_mode\": true\n}\n")?;

    // Build a signed commercial plugin bundle ($19.00, 85% creator / 15% marketplace)
    let publisher_kp = generate_publisher_keypair("studio-labs")?;
    let comm_pkg_dir = tmp.path().join("pro-finops-pack");
    scaffold_plugin(&comm_pkg_dir, "pro-finops-pack", "declarative")?;
    let mut manifest_toml = std::fs::read_to_string(comm_pkg_dir.join("mocon-plugin.toml"))?;
    manifest_toml.push_str(
        "\n[commercial]\nprice_usd_cents = 1900\ncreator_publisher_id = \"studio-labs\"\ncreator_share_bps = 8500\n",
    );
    std::fs::write(comm_pkg_dir.join("mocon-plugin.toml"), manifest_toml)?;
    sign_plugin_dir(
        &comm_pkg_dir,
        &publisher_kp.publisher_id,
        &publisher_kp.pkcs8_der_b64,
    )?;
    let comm_bundle = publish_plugin_bundle(&comm_pkg_dir, None)?;
    let comm_bundle_json = serde_json::to_string(&comm_bundle)?;

    // Host an HTTP server serving a remote SKILL.md and the commercial .mocon-pkg.json bundle
    let skill_markdown = "---\nname: zfs-scrub-advisor\ndescription: Audits ZFS pool scrub schedules and ECC errors\n---\nAlways check `zpool status -x` and report scrub age.\n";
    let bundle_body = comm_bundle_json.clone();
    let files_app = Router::new()
        .route(
            "/skills/zfs-scrub-advisor/SKILL.md",
            get(move || {
                let body = skill_markdown.to_owned();
                async move { body }
            }),
        )
        .route(
            "/packages/pro-finops-pack.mocon-pkg.json",
            get(move || {
                let body = bundle_body.clone();
                async move { body }
            }),
        );
    let files_listener = TcpListener::bind("127.0.0.1:0").await?;
    let files_addr = files_listener.local_addr()?;
    tokio::spawn(async move {
        let _ = axum::serve(files_listener, files_app).await;
    });

    // Spin up Mocon BYOC Daemon
    let daemon_listener = TcpListener::bind("127.0.0.1:0").await?;
    let daemon_addr = daemon_listener.local_addr()?;
    let base_url = format!("http://{daemon_addr}");
    let store = ByocStore::open(&data_dir.join("byoc-control.sqlite3"))?;
    let svc = DaemonService::new(store, home_dir.clone(), base_url.clone())?;
    tokio::spawn(async move {
        let _ = svc.serve(daemon_listener).await;
    });

    let http = Client::builder().no_proxy().build()?;

    // =========================================================================
    // 1. Isolated Patch & Sandboxed Test Runner (`workflows.verify_patch_and_test`
    //    + `CodePatchApplicableVerifier` / `code-patch-applicable`)
    // =========================================================================
    let base_rs = "pub fn max_retries() -> u32 {\n    1\n}\n\npub fn label() -> &'static str {\n    \"v1\"\n}\n";
    let candidate_diff = "\
--- a/src/policy.rs
+++ b/src/policy.rs
@@ -1,3 +1,3 @@
 pub fn max_retries() -> u32 {
-    1
+    3
 }
@@ -5,3 +5,3 @@
 pub fn label() -> &'static str {
-    \"v1\"
+    \"v2-hardened\"
 }
";

    let patch_run = rpc(
        &http,
        &base_url,
        "harness.run.create",
        json!({
            "title": "Harden retry policy with isolated sandbox test verification",
            "verifier_id": "code-patch-applicable",
            "goal_mode": true,
        }),
    )
    .await?;
    let run_id = patch_run["run_id"].as_str().unwrap().to_owned();
    let epoch = patch_run["epoch"].as_u64().unwrap();

    let (fail_prog, fail_args, pass_prog, pass_args): (&str, Vec<&str>, &str, Vec<&str>) =
        if cfg!(windows) {
            (
                "cmd",
                vec!["/C", "if exist src\\policy.rs (exit /b 1) else (exit /b 2)"],
                "cmd",
                vec!["/C", "if exist src\\policy.rs (exit /b 0) else (exit /b 2)"],
            )
        } else {
            (
                "sh",
                vec!["-c", "test -f src/policy.rs && exit 1"],
                "sh",
                vec!["-c", "grep -q v2-hardened src/policy.rs"],
            )
        };

    // Round 1: Multi-hunk patch applies cleanly in ephemeral scratch dir, but sandbox test fails (exit 1)
    let receipt_fail = rpc(
        &http,
        &base_url,
        "workflows.verify_patch_and_test",
        json!({
            "run_id": run_id,
            "target_rel_path": "src/policy.rs",
            "base_source": base_rs,
            "patch_diff": candidate_diff,
            "test_program": fail_prog,
            "test_args": fail_args,
            "timeout_ms": 5000,
        }),
    )
    .await?;
    assert_eq!(receipt_fail["test_command_executed"], true);
    assert_eq!(receipt_fail["exit_code"], 1);
    assert_eq!(receipt_fail["passed"], false);
    assert!(
        receipt_fail["patched_preview"]
            .as_str()
            .unwrap()
            .contains("v2-hardened")
    );

    let eval_r1 = rpc(
        &http,
        &base_url,
        "harness.run.evaluate_outcome",
        json!({
            "run_id": run_id,
            "device_id": "dev-hub-local",
            "epoch": epoch,
            "artifact_name": "retry-fix.diff",
            "artifact_content": candidate_diff,
        }),
    )
    .await?;
    assert_eq!(eval_r1["verdict"]["verdict"], "repairable");
    assert_eq!(eval_r1["verdict"]["failure_signature"], "patch-test-exit-1");
    assert_eq!(eval_r1["run"]["state"]["status"], "running");

    // Round 2: Sandboxed test passes (exit 0) -> OutcomeGate marks run Completed!
    let receipt_pass = rpc(
        &http,
        &base_url,
        "workflows.verify_patch_and_test",
        json!({
            "run_id": run_id,
            "target_rel_path": "src/policy.rs",
            "base_source": base_rs,
            "patch_diff": candidate_diff,
            "test_program": pass_prog,
            "test_args": pass_args,
            "timeout_ms": 5000,
        }),
    )
    .await?;
    assert_eq!(receipt_pass["exit_code"], 0);
    assert_eq!(receipt_pass["passed"], true);

    let eval_r2 = rpc(
        &http,
        &base_url,
        "harness.run.evaluate_outcome",
        json!({
            "run_id": run_id,
            "device_id": "dev-hub-local",
            "epoch": epoch,
            "artifact_name": "retry-fix.diff",
            "artifact_content": candidate_diff,
        }),
    )
    .await?;
    assert_eq!(eval_r2["verdict"]["verdict"], "passed");
    assert_eq!(eval_r2["run"]["state"]["status"], "completed");

    // =========================================================================
    // 2. Remote URL `SKILL.md` `--sha256` Hash-Locked Inspection & Hot-Mount
    // =========================================================================
    let skill_url = format!("http://{files_addr}/skills/zfs-scrub-advisor/SKILL.md");
    let inspected = rpc(
        &http,
        &base_url,
        "market.install_remote_url",
        json!({
            "url": skill_url,
            "inspect_only": true,
        }),
    )
    .await?;
    assert_eq!(inspected["inspected_only"], true);
    let locked_sha256 = inspected["raw_skill_sha256"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(locked_sha256.len(), 64);

    // Wrong --sha256 digest MUST fail closed
    let bad_sha = rpc_raw(
        &http,
        &base_url,
        "market.install_remote_url",
        json!({
            "url": skill_url,
            "expected_sha256": "0000000000000000000000000000000000000000000000000000000000000000",
        }),
    )
    .await?;
    assert!(bad_sha.error.is_some());

    // Exact --sha256 digest installs & hot-mounts into zero-privilege microkernel
    let installed_skill = rpc(
        &http,
        &base_url,
        "market.install_remote_url",
        json!({
            "url": skill_url,
            "expected_sha256": locked_sha256,
        }),
    )
    .await?;
    assert_eq!(installed_skill["installed"], true);
    assert_eq!(installed_skill["mounted"], true);
    assert_eq!(
        installed_skill["report"]["manifest"]["id"],
        "zfs-scrub-advisor"
    );

    // =========================================================================
    // 3. Accountless Ed25519 Commercial Plugin License Voucher & 85%/15% Split
    // =========================================================================
    rpc(
        &http,
        &base_url,
        "market.publisher.trust_key",
        json!({
            "publisher_id": publisher_kp.publisher_id,
            "public_key_b64": publisher_kp.public_key_b64,
        }),
    )
    .await?;

    let bundle_url = format!("http://{files_addr}/packages/pro-finops-pack.mocon-pkg.json");
    let comm_install = rpc(
        &http,
        &base_url,
        "market.install_remote_url",
        json!({
            "url": bundle_url,
            "expected_sha256": comm_bundle.package_sha256,
            "require_trusted_signature": true,
        }),
    )
    .await?;
    assert_eq!(comm_install["installed"], true);
    // Commercial plugin ($19.00) must NOT mount before license voucher activation!
    assert_eq!(comm_install["mounted"], false);

    let voucher_token = issue_anonymous_plugin_license_token(
        &publisher_kp.pkcs8_der_b64,
        &AnonymousPluginLicenseClaims {
            anonymous_voucher_id: "lic-anon-9941".to_owned(),
            plugin_id: "pro-finops-pack".to_owned(),
            publisher_id: "studio-labs".to_owned(),
            price_usd_cents: 1_900,
            creator_share_bps: 8_500,
            expires_at_epoch_secs: 4_102_444_800,
        },
    )?;
    assert!(voucher_token.starts_with("mplic_"));

    let activated = rpc(
        &http,
        &base_url,
        "market.license.activate_anonymous",
        json!({ "token": voucher_token }),
    )
    .await?;
    assert_eq!(activated["activated"], true);
    assert_eq!(activated["mounted"], true);
    assert_eq!(activated["revenue_split"]["gross_usd_cents"], 1_900);
    assert_eq!(activated["revenue_split"]["creator_payout_cents"], 1_615);
    assert_eq!(activated["revenue_split"]["marketplace_fee_cents"], 285);

    // =========================================================================
    // 4. Zed ACP/MCP Deep Wiring & Config-Drift Guardian Auto-Healing
    // =========================================================================
    let zed_wired = rpc(
        &http,
        &base_url,
        "wiring.apply",
        json!({ "agent": "zed-editor" }),
    )
    .await?;
    assert_eq!(zed_wired["wired_to_mocon"], true);
    let zed_json: Value = serde_json::from_slice(&std::fs::read(&zed_cfg_path)?)?;
    assert_eq!(zed_json["vim_mode"], true);
    assert_eq!(
        zed_json["context_servers"]["mocon_byoc"]["command"]["args"][0],
        "--mcp-server"
    );
    assert_eq!(
        zed_json["agent_servers"]["mocon_acp"]["protocol"],
        "acp-v1"
    );

    let cursor_wired = rpc(
        &http,
        &base_url,
        "wiring.apply",
        json!({ "agent": "cursor-ide", "virtual_key_id": "mk_cursor_team" }),
    )
    .await?;
    assert_eq!(cursor_wired["wired_to_mocon"], true);
    assert_eq!(cursor_wired["drifted"], false);

    // Simulate Cursor IDE update overwriting its config file and wiping Mocon gateway keys
    std::fs::write(&cursor_cfg_path, b"{\n  \"editorTheme\": \"reset-by-ide\"\n}\n")?;

    let st_before_heal: Value = http
        .get(format!("{base_url}/api/v1/state"))
        .send()
        .await?
        .json()
        .await?;
    let cursor_entry = st_before_heal["agent_wiring"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["agent"] == "cursor-ide")
        .unwrap();
    assert_eq!(cursor_entry["wired_to_mocon"], false);
    assert_eq!(cursor_entry["drifted"], true);
    assert_eq!(cursor_entry["virtual_key_id"], "mk_cursor_team");

    // Config-Drift Guardian heals Cursor back to Mocon while preserving original .mocon-backup!
    let heal_res = rpc(&http, &base_url, "wiring.guardian.heal", json!({})).await?;
    assert_eq!(heal_res["healed_count"], 1);
    assert_eq!(heal_res["healed"][0]["agent"], "cursor-ide");
    assert_eq!(heal_res["healed"][0]["wired_to_mocon"], true);
    assert_eq!(heal_res["healed"][0]["drifted"], false);
    assert_eq!(heal_res["healed"][0]["virtual_key_id"], "mk_cursor_team");

    // Unwiring must still restore the byte-for-byte original pre-Mocon config!
    rpc(
        &http,
        &base_url,
        "wiring.unwire",
        json!({ "agent": "cursor-ide" }),
    )
    .await?;
    assert_eq!(std::fs::read(&cursor_cfg_path)?, original_cursor_bytes);

    // =========================================================================
    // 5. EasyTier Interface Classification & Overlay Mesh Peer Auto-Discovery
    // =========================================================================
    assert_eq!(
        classify_interface_kind("etun0", Ipv4Addr::new(100, 100, 10, 2)),
        "easytier-mesh"
    );
    assert_eq!(
        classify_interface_kind("tailscale0", Ipv4Addr::new(100, 88, 1, 5)),
        "tailscale-mesh"
    );

    let mesh_peers = rpc(
        &http,
        &base_url,
        "fabric.mesh.discover_peers",
        json!({
            "port": 9443,
            "tailscale_status_json": serde_json::to_string(&json!({
                "Peer": {
                    "nodekey:abc": {
                        "HostName": "nas-homelab",
                        "Online": true,
                        "TailscaleIPs": ["100.88.1.5", "fd7a:115c:a1e0::5"]
                    }
                }
            }))?,
            "easytier_peers_json": serde_json::to_string(&json!([
                {
                    "hostname": "studio-mac-ultra",
                    "ipv4": "10.144.144.2/24",
                    "cost": "p2p"
                }
            ]))?,
        }),
    )
    .await?;
    assert_eq!(mesh_peers["peers_count"], 2);
    assert_eq!(
        mesh_peers["peers"][0]["candidate_hub_url"],
        "https://100.88.1.5:9443"
    );
    assert_eq!(mesh_peers["peers"][0]["mesh_kind"], "tailscale-mesh");
    assert_eq!(
        mesh_peers["peers"][1]["candidate_hub_url"],
        "https://10.144.144.2:9443"
    );
    assert_eq!(mesh_peers["peers"][1]["mesh_kind"], "easytier-mesh");

    // =========================================================================
    // 6. Mobile PWA 4-in-1 Touchpoints & Audit Chain Verification
    // =========================================================================
    let mobile_html = http
        .get(format!("{base_url}/mobile"))
        .send()
        .await?
        .text()
        .await?;
    assert!(mobile_html.contains("submitDeviceCapture"));
    assert!(mobile_html.contains("toggleVoiceCapture"));
    assert!(mobile_html.contains("registerEdgeWorker"));
    assert!(mobile_html.contains("budget_alerts"));

    let audit_verify = rpc(&http, &base_url, "audit.verify_chain", json!({})).await?;
    assert_eq!(audit_verify["valid"], true);

    Ok(())
}
