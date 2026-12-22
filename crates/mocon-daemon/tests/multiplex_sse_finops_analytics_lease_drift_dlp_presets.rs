use anyhow::Result;
use axum::{
    Json, Router,
    response::{
        IntoResponse,
        sse::{Event, Sse},
    },
    routing::post,
};
use futures_util::stream;
use mocon_daemon::DaemonService;
use mocon_protocol::{JsonRpcRequest, JsonRpcResponse};
use mocon_store::{ByocStore, now_epoch_secs};
use reqwest::Client;
use serde_json::{Value, json};
use std::convert::Infallible;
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
async fn four_protocol_true_sse_dlp_presets_finops_analytics_allowlists_and_3a_lease_drift_e2e()
-> Result<()> {
    let http = Client::builder().no_proxy().build()?;
    let tmp = tempfile::tempdir()?;

    // =========================================================================
    // 1. Mock Cloud SSE Server verifying LAN IP & Email PII DLP masking and splitting
    //    `<MOCON_LAN_IP_1>` + `<MOCON_EMAIL_2>` mid-tag across 4 separate SSE chunks!
    // =========================================================================
    let cloud_sse_app = Router::new().route(
        "/v1/chat/completions",
        post(|Json(body): Json<Value>| async move {
            let prompt = body["messages"][0]["content"].as_str().unwrap_or("");
            assert!(
                !prompt.contains("192.168.50.12"),
                "Private LAN IP leaked to cloud: {prompt}"
            );
            assert!(
                !prompt.contains("ops@homelab.internal"),
                "Internal Email PII leaked to cloud: {prompt}"
            );

            let want_stream = body.get("stream").and_then(Value::as_bool).unwrap_or(false);
            if !want_stream {
                return Json(json!({
                    "choices": [{
                        "message": {
                            "role": "assistant",
                            "content": "Host <MOCON_LAN_IP_1> notifies <MOCON_EMAIL_2>."
                        }
                    }],
                    "usage": { "prompt_tokens": 2000, "completion_tokens": 500 }
                }))
                .into_response();
            }

            let chunks = vec![
                json!({"choices":[{"index":0,"delta":{"content":"Host <MOCON_LA"}}]}).to_string(),
                json!({"choices":[{"index":0,"delta":{"content":"N_IP_1> alerts <MOC"}}]})
                    .to_string(),
                json!({"choices":[{"index":0,"delta":{"content":"ON_EMAIL_2> ok."}}],"usage":{"prompt_tokens":150,"completion_tokens":40}}).to_string(),
                "[DONE]".to_owned(),
            ];
            let s = stream::iter(
                chunks
                    .into_iter()
                    .map(|d| Ok::<Event, Infallible>(Event::default().data(d))),
            );
            Sse::new(s).into_response()
        }),
    );
    let cloud_listener = TcpListener::bind("127.0.0.1:0").await?;
    let cloud_addr = cloud_listener.local_addr()?;
    tokio::spawn(async move {
        let _ = axum::serve(cloud_listener, cloud_sse_app).await;
    });

    // Boot BYOC Control Plane Daemon
    let db_path = tmp.path().join("byoc-multiplex.sqlite3");
    let home_dir = tmp.path().join("home");
    std::fs::create_dir_all(&home_dir)?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let daemon_url = format!("http://{addr}");
    let svc = DaemonService::new(ByocStore::open(&db_path)?, home_dir, daemon_url.clone())?;
    tokio::spawn(async move {
        let _ = svc.serve(listener).await;
    });

    // Enable DLP presets for PEM Private Keys, Private LAN/Tailscale IPs, and Email/Phone PII
    rpc(
        &http,
        &daemon_url,
        "security.dlp.configure_presets",
        json!({
            "scrub_pem_private_keys": true,
            "scrub_private_lan_ips": true,
            "scrub_email_and_phone_pii": true
        }),
    )
    .await?;

    // Register two BYOK models (`claude-sonnet-4` and `claude-opus-4`) pointing to cloud_addr
    for (mid, model, cost) in [
        ("byok-sonnet", "claude-sonnet-4", 4_000_000u64),
        ("byok-opus", "claude-opus-4", 15_000_000u64),
    ] {
        rpc(
            &http,
            &daemon_url,
            "billing.upsert_member",
            json!({
                "member_id": mid,
                "model": model,
                "tier": "pay-per-token-byok",
                "context_window": 200000,
                "cost_per_1m_micros": cost,
                "endpoint_url": format!("http://{cloud_addr}/v1/")
            }),
        )
        .await?;
    }

    // =========================================================================
    // 2. Verify True Streaming SSE + Mid-Chunk DLP Restoration Across Anthropic, Responses & Gemini!
    // =========================================================================
    // 2a. Anthropic `/v1/messages` (`stream: true` — Claude Code wire format)
    let anth_sse = http
        .post(format!("{daemon_url}/v1/messages"))
        .json(&json!({
            "model": "claude-sonnet-4",
            "max_tokens": 256,
            "stream": true,
            "messages": [{
                "role": "user",
                "content": "Check NAS 192.168.50.12 and email ops@homelab.internal"
            }]
        }))
        .send()
        .await?
        .text()
        .await?;
    assert!(anth_sse.contains("event: message_start"), "anth_sse: {anth_sse}");
    assert!(anth_sse.contains("event: content_block_delta"));
    assert!(anth_sse.contains("event: message_stop"));
    // Extract concatenated `text_delta` values from Anthropic SSE stream
    let mut anth_text = String::new();
    for line in anth_sse.lines() {
        if let Some(json_str) = line.strip_prefix("data: ")
            && let Ok(v) = serde_json::from_str::<Value>(json_str)
            && v["type"] == "content_block_delta"
            && let Some(t) = v["delta"]["text"].as_str()
        {
            anth_text.push_str(t);
        }
    }
    assert_eq!(anth_text, "Host 192.168.50.12 alerts ops@homelab.internal ok.");

    // 2b. OpenAI `/v1/responses` (`stream: true` — Codex CLI wire format)
    let resp_sse = http
        .post(format!("{daemon_url}/v1/responses"))
        .json(&json!({
            "model": "gpt-5-codex",
            "stream": true,
            "input": "Check NAS 192.168.50.12 and email ops@homelab.internal"
        }))
        .send()
        .await?
        .text()
        .await?;
    assert!(resp_sse.contains("event: response.created"));
    assert!(resp_sse.contains("event: response.output_text.delta"));
    assert!(resp_sse.contains("event: response.completed"));
    assert!(resp_sse.contains("Host 192.168.50.12 alerts ops@homelab.internal ok."));

    // 2c. Google Gemini `/v1beta/models/gemini-2.5-pro:streamGenerateContent?alt=sse`
    let gem_sse = http
        .post(format!(
            "{daemon_url}/v1beta/models/gemini-2.5-pro:streamGenerateContent?alt=sse"
        ))
        .json(&json!({
            "contents": [{
                "role": "user",
                "parts": [{ "text": "Check NAS 192.168.50.12 and email ops@homelab.internal" }]
            }]
        }))
        .send()
        .await?
        .text()
        .await?;
    let mut gem_text = String::new();
    let mut saw_stop = false;
    for line in gem_sse.lines() {
        if let Some(json_str) = line.strip_prefix("data: ")
            && let Ok(v) = serde_json::from_str::<Value>(json_str)
        {
            if let Some(t) = v["candidates"][0]["content"]["parts"][0]["text"].as_str() {
                gem_text.push_str(t);
            }
            if v["candidates"][0]["finishReason"] == "STOP" {
                saw_stop = true;
            }
        }
    }
    assert!(saw_stop, "Expected Gemini STOP frame: {gem_sse}");
    assert_eq!(gem_text, "Host 192.168.50.12 alerts ops@homelab.internal ok.");

    // =========================================================================
    // 3. Verify ScopedVirtualKey `allowed_models`, `monthly_budget_micros` & FinOps Breakdown Report
    // =========================================================================
    rpc(
        &http,
        &daemon_url,
        "billing.upsert_key",
        json!({
            "key_id": "mk_alice_agent",
            "label": "Alice Studio Key",
            "owner_member_id": "alice",
            "daily_budget_micros": 1_000_000,
            "monthly_budget_micros": 5, // Tiny 5 micro-USD monthly cap -> triggers after 1st BYOK call!
            "allowed_models": ["claude-sonnet*"]
        }),
    )
    .await?;

    // Under `max-frontier`, `claude-opus-4` would normally tie/compete, but `allowed_models: ["claude-sonnet*"]`
    // MUST restrict `mk_alice_agent` strictly to `byok-sonnet`!
    let first_call = http
        .post(format!("{daemon_url}/v1/chat/completions"))
        .bearer_auth("mk_alice_agent")
        .json(&json!({
            "model": "auto",
            "messages": [{ "role": "user", "content": "Ping 192.168.50.12 and ops@homelab.internal" }]
        }))
        .send()
        .await?;
    assert_eq!(first_call.status(), 200);
    assert_eq!(
        first_call
            .headers()
            .get("x-mocon-selected-member")
            .and_then(|v| v.to_str().ok()),
        Some("byok-sonnet")
    );

    // 2500 tokens * $4/1M = 10 micro-USD >= 5 micro-USD `monthly_budget_micros` -> 2nd BYOK call MUST be blocked!
    let capped_call = http
        .post(format!("{daemon_url}/v1/chat/completions"))
        .bearer_auth("mk_alice_agent")
        .json(&json!({
            "model": "auto",
            "messages": [{ "role": "user", "content": "Second paid call after monthly cap" }]
        }))
        .send()
        .await?;
    assert_eq!(capped_call.status(), 503);

    // Inspect `/api/v1/finops/report` multi-dimensional breakdown
    let finops_rep: Value = http
        .get(format!("{daemon_url}/api/v1/finops/report"))
        .send()
        .await?
        .json()
        .await?;
    assert_eq!(
        finops_rep["by_virtual_key"]["mk_alice_agent"]["requests"],
        1
    );
    assert_eq!(finops_rep["by_team_member"]["alice"]["requests"], 1);
    assert!(
        finops_rep["by_model"]["claude-sonnet-4"]["requests"]
            .as_u64()
            .unwrap()
            >= 1
    );

    // =========================================================================
    // 4. Verify 3A Expired-Lease Automatic Fault-Drift Failover & Zombie Worker Epoch Fencing!
    // =========================================================================
    let inv1 = rpc(&http, &daemon_url, "fabric.invite.create", json!({})).await?;
    let worker_a = rpc(
        &http,
        &daemon_url,
        "fabric.device.pair",
        json!({
            "invite_code": inv1["invite_code"],
            "display_name": "GPU Worker A",
            "role": "desktop",
            "capabilities": ["cap.blender.render"]
        }),
    )
    .await?["device"]["device_id"]
        .as_str()
        .unwrap()
        .to_owned();

    let inv2 = rpc(&http, &daemon_url, "fabric.invite.create", json!({})).await?;
    let worker_b = rpc(
        &http,
        &daemon_url,
        "fabric.device.pair",
        json!({
            "invite_code": inv2["invite_code"],
            "display_name": "GPU Worker B",
            "role": "homelab-server",
            "capabilities": ["cap.blender.render"]
        }),
    )
    .await?["device"]["device_id"]
        .as_str()
        .unwrap()
        .to_owned();

    let created_run = rpc(
        &http,
        &daemon_url,
        "harness.run.create",
        json!({
            "title": "3D Scene Batch Render",
            "initiator_device_id": worker_a,
            "required_capabilities": ["cap.blender.render"],
            "goal_mode": true
        }),
    )
    .await?;
    let run_id = created_run["run_id"].as_str().unwrap().to_owned();
    assert_eq!(created_run["holder_device_id"], worker_a);
    assert_eq!(created_run["epoch"], 1);

    // Simulate Worker A stalling past its 30s lease window (`now + 60s`)
    let drift_res = rpc(
        &http,
        &daemon_url,
        "harness.run.reclaim_expired",
        json!({ "now_epoch_secs": now_epoch_secs() + 60 }),
    )
    .await?;
    assert_eq!(drift_res["reclaimed_count"], 1);
    let drifted_run = &drift_res["runs"][0];
    assert_eq!(drifted_run["run_id"], run_id);
    assert_eq!(drifted_run["holder_device_id"], worker_b);
    assert_eq!(drifted_run["epoch"], 2);
    assert_eq!(
        drifted_run["plugin_scoped_state"]["fault_drift.last_failover"]["previous_holder"],
        worker_a
    );

    // Late zombie commit from stalled Worker A using stale `epoch: 1` MUST be fenced off!
    let zombie_evaluate = rpc(
        &http,
        &daemon_url,
        "harness.run.evaluate_outcome",
        json!({
            "run_id": run_id,
            "device_id": worker_a,
            "epoch": 1,
            "artifact_content": "stale zombie output"
        }),
    )
    .await;
    assert!(
        zombie_evaluate.is_err(),
        "Zombie worker with stale epoch=1 must be rejected!"
    );

    // Active Worker B at `epoch: 2` evaluates & completes the run cleanly (`0%` task loss!)
    let completed = rpc(
        &http,
        &daemon_url,
        "harness.run.evaluate_outcome",
        json!({
            "run_id": run_id,
            "device_id": worker_b,
            "epoch": 2,
            "artifact_content": "Verified rendered output from drifted Worker B",
            "verified_citations_count": 1
        }),
    )
    .await?;
    assert_eq!(completed["run"]["state"]["status"], "completed");

    Ok(())
}
