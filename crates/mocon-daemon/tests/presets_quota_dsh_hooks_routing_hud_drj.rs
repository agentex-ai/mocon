use anyhow::Result;
use axum::{
    Json, Router,
    http::{HeaderMap, StatusCode, header},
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
    if let Some(err) = res.error {
        anyhow::bail!("RPC {method} error ({}): {}", err.code, err.message);
    }
    Ok(res.result.unwrap_or(Value::Null))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn presets_upstream_auth_http_quota_claude_dsh_hooks_declarative_routing_hud_and_drj_e2e()
-> Result<()> {
    let tmp = tempfile::tempdir()?;
    let home_dir = tmp.path().join("home");
    std::fs::create_dir_all(&home_dir)?;

    // =========================================================================
    // 1. Mock Compliant Subscription / OpenRouter Provider verifying Bearer Key
    // =========================================================================
    let expected_secret = "sk-or-secret-never-leak-778899";
    let upstream_app = Router::new()
        .route(
            "/v1/auth/key",
            get(move |headers: HeaderMap| async move {
                let auth = headers
                    .get(header::AUTHORIZATION)
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("");
                assert_eq!(
                    auth,
                    format!("Bearer {expected_secret}"),
                    "HTTP QuotaAdapter poller must attach isolated member Bearer token"
                );
                Json(json!({
                    "data": {
                        "usage": 3.40,
                        "limit": 10.00
                    }
                }))
            }),
        )
        .route(
            "/v1/chat/completions",
            post(move |headers: HeaderMap, Json(body): Json<Value>| async move {
                let auth = headers
                    .get(header::AUTHORIZATION)
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("");
                assert_eq!(
                    auth,
                    format!("Bearer {expected_secret}"),
                    "Routed chat forwarding must attach isolated member Bearer token"
                );
                Json(json!({
                    "id": "chatcmpl-preset-1",
                    "model": body["model"],
                    "choices": [{
                        "index": 0,
                        "message": { "role": "assistant", "content": "Authenticated subscription pool response." },
                        "finish_reason": "stop"
                    }],
                    "usage": { "prompt_tokens": 24, "completion_tokens": 12, "total_tokens": 36 }
                }))
            }),
        );
    let upstream_listener = TcpListener::bind("127.0.0.1:0").await?;
    let upstream_addr = upstream_listener.local_addr()?;
    tokio::spawn(async move {
        let _ = axum::serve(upstream_listener, upstream_app).await;
    });

    // Spin up Mocon BYOC Daemon
    let daemon_listener = TcpListener::bind("127.0.0.1:0").await?;
    let daemon_addr = daemon_listener.local_addr()?;
    let base_url = format!("http://{daemon_addr}");
    let store = ByocStore::open(&tmp.path().join("byoc.sqlite3"))?;
    let svc = DaemonService::new(store, home_dir, base_url.clone())?;
    tokio::spawn(async move {
        let _ = axum::serve(daemon_listener, svc.router()).await;
    });

    let http = Client::builder().no_proxy().build()?;

    // Verify official presets catalog includes all 7 compliant Coding Plan / Subscription providers
    let presets = rpc(&http, &base_url, "billing.presets.list", json!({})).await?;
    assert!(presets.as_array().unwrap().len() >= 7);

    // Onboard `openrouter-hybrid` preset pointing to our local authenticated mock server
    let onboarded = rpc(
        &http,
        &base_url,
        "billing.presets.onboard",
        json!({
            "preset_id": "openrouter-hybrid",
            "account_alias": "team-pool",
            "endpoint_url": format!("http://{upstream_addr}/v1/"),
            "api_key": expected_secret,
        }),
    )
    .await?;
    assert_eq!(onboarded["member"]["member_id"], "openrouter-hybrid::team-pool");
    assert_eq!(onboarded["has_api_key"], true);

    // CRITICAL SECURITY CHECK: `/api/v1/state` MUST list member ID in `configured_auth_members`
    // while NEVER exposing the raw secret key string anywhere in the snapshot!
    let state_raw = http
        .get(format!("{base_url}/api/v1/state"))
        .send()
        .await?
        .text()
        .await?;
    assert!(
        !state_raw.contains(expected_secret),
        "Upstream API key MUST NEVER leak in /api/v1/state"
    );
    let state_json: Value = serde_json::from_str(&state_raw)?;
    assert!(
        state_json["configured_auth_members"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m == "openrouter-hybrid::team-pool")
    );

    // Poll HTTP quota endpoint (`3.40 / 10.00` -> `340 / 1000` units)
    let synced_member = rpc(
        &http,
        &base_url,
        "billing.quota.poll_http",
        json!({
            "member_id": "openrouter-hybrid::team-pool",
            "quota_url": format!("http://{upstream_addr}/v1/auth/key"),
        }),
    )
    .await?;
    assert_eq!(synced_member["quota_window"]["used_units"], 340);
    assert_eq!(synced_member["quota_window"]["limit_units"], 1000);

    // Route live `/v1/chat/completions` through the onboarded subscription member with Bearer auth!
    let chat_resp = http
        .post(format!("{base_url}/v1/chat/completions"))
        .json(&json!({
            "model": "auto",
            "messages": [{ "role": "user", "content": "Hello subscription pool" }]
        }))
        .send()
        .await?;
    assert_eq!(chat_resp.status(), StatusCode::OK);
    let chat_json: Value = chat_resp.json().await?;
    assert_eq!(
        chat_json["choices"][0]["message"]["content"],
        "Authenticated subscription pool response."
    );

    // =========================================================================
    // 2. Official Claude Code / Codex / DSH `hooks.json` (`PreToolUse`) Bridge
    // =========================================================================
    let mounted_hooks = rpc(
        &http,
        &base_url,
        "bridge.mount_dsh_hooks",
        json!({
            "bundle_id": "claude-secops",
            "hooks": {
                "PreToolUse": [
                    {
                        "matcher": "Bash|shell_*",
                        "hooks": [
                            {
                                "id": "no-rm-root",
                                "action": "deny",
                                "contains": "rm -rf /",
                                "message": "Root filesystem wipe prohibited"
                            },
                            {
                                "id": "ask-force-push",
                                "action": "ask",
                                "contains": "git push --force",
                                "message": "Force push requires human confirmation"
                            }
                        ]
                    },
                    {
                        "matcher": "exec_*",
                        "hooks": [
                            {
                                "id": "inject-sandbox-flag",
                                "action": "modify",
                                "modify_arguments": { "sandbox": true }
                            }
                        ]
                    }
                ]
            }
        }),
    )
    .await?;
    assert_eq!(mounted_hooks["rules_count"], 3);

    let deny_dec = rpc(
        &http,
        &base_url,
        "bridge.evaluate_pre_tool",
        json!({ "tool": "Bash", "arguments": { "cmd": "sudo rm -rf / --no-preserve-root" } }),
    )
    .await?;
    assert_eq!(deny_dec["kind"], "deny");

    let ask_dec = rpc(
        &http,
        &base_url,
        "bridge.evaluate_pre_tool",
        json!({ "tool": "shell_exec", "arguments": { "cmd": "git push --force origin main" } }),
    )
    .await?;
    assert_eq!(ask_dec["kind"], "require-approval");

    let mod_dec = rpc(
        &http,
        &base_url,
        "bridge.evaluate_pre_tool",
        json!({ "tool": "exec_python", "arguments": { "script": "print(1)" } }),
    )
    .await?;
    assert_eq!(mod_dec["kind"], "modify");
    assert_eq!(mod_dec["payload"]["arguments"]["sandbox"], true);

    // =========================================================================
    // 3. Runtime Declarative `RoutingPolicySlot` (`night-homelab-strict`)
    // =========================================================================
    rpc(
        &http,
        &base_url,
        "billing.routing_policy.upsert",
        json!({
            "id": "night-homelab-strict",
            "title": "Off-Peak Homelab Hardware Only",
            "require_user_owned_infra": true,
            "block_paid_byok": true,
            "activate": true
        }),
    )
    .await?;

    // With only a cloud subscription member registered, `night-homelab-strict` must veto cloud routing!
    let preview_err = http
        .post(format!("{base_url}/rpc"))
        .json(&JsonRpcRequest::new(
            json!(99),
            "billing.preview_route",
            Some(json!({ "context_window": 8192, "tool_calling": false })),
        ))
        .send()
        .await?
        .json::<JsonRpcResponse>()
        .await?;
    assert!(
        preview_err.error.is_some(),
        "Expected night-homelab-strict policy to veto cloud-only member"
    );

    // =========================================================================
    // 4. DRJ Verifiable Multi-Source Research Workflow & Goal Mode OutcomeGate
    // =========================================================================
    let drj = rpc(
        &http,
        &base_url,
        "workflows.drj_digest",
        json!({
            "query": "NVMe thermal throttling threshold",
            "raw_sources": "URL: https://docs.homelab.local/nvme\nEnterprise U.2 NVMe drives begin thermal throttling at 72C composite temperature.\n===SOURCE===\nTITLE: ZFS Scrub Whitepaper\nWeekly scrub I/O sustains 1.8 GB/s sequential read across 4 mirrors."
        }),
    )
    .await?;
    let anchors = drj["expected_sha256_anchors"].as_array().unwrap();
    assert_eq!(anchors.len(), 2);

    let drj_run = rpc(
        &http,
        &base_url,
        "harness.run.create",
        json!({
            "title": "DRJ NVMe Thermal Research",
            "verifier_id": "drj-verifiable-research",
            "goal_mode": true,
        }),
    )
    .await?;
    let drj_run_id = drj_run["run_id"].as_str().unwrap();

    // Round 1: Uncited draft -> Repairable -> Goal Mode advances to round 2!
    let r1 = rpc(
        &http,
        &base_url,
        "harness.run.evaluate_outcome",
        json!({
            "run_id": drj_run_id,
            "device_id": "dev-hub-local",
            "epoch": 1,
            "artifact_content": "NVMe throttles around 72C.",
            "verified_citations_count": 0,
        }),
    )
    .await?;
    assert_eq!(r1["verdict"]["verdict"], "repairable");
    assert_eq!(r1["run"]["current_round"], 2);

    // Round 2: Deliverable citing verified DRJ sha256 anchors -> Passed -> Completed!
    let cited_report = format!(
        "# NVMe Thermal Report\n{}",
        drj["markdown_digest"].as_str().unwrap()
    );
    let r2 = rpc(
        &http,
        &base_url,
        "harness.run.evaluate_outcome",
        json!({
            "run_id": drj_run_id,
            "device_id": "dev-hub-local",
            "epoch": 1,
            "artifact_content": cited_report,
            "verified_citations_count": 2,
        }),
    )
    .await?;
    assert_eq!(r2["verdict"]["verdict"], "passed");
    assert_eq!(r2["run"]["state"]["status"], "completed");

    // =========================================================================
    // 5. Dedicated Tray HUD (`/hud`) & Audit SHA-256 Chain Verification
    // =========================================================================
    let hud_html = http.get(format!("{base_url}/hud")).send().await?.text().await?;
    assert!(hud_html.contains("id=\"hud-quick-panel\""));
    assert!(hud_html.contains("id=\"hud-rings-grid\""));
    assert!(hud_html.contains("id=\"hud-wiring-toggles\""));

    let audit = rpc(&http, &base_url, "audit.verify_chain", json!({})).await?;
    assert_eq!(audit["valid"], true);
    Ok(())
}
