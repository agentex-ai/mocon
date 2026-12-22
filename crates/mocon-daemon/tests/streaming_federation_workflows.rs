use anyhow::Result;
use axum::{
    Json, Router,
    routing::{get, post},
};
use mocon_daemon::DaemonService;
use mocon_protocol::{JsonRpcRequest, JsonRpcResponse};
use mocon_store::ByocStore;
use reqwest::{Client, StatusCode};
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use tokio::net::TcpListener;

async fn spawn_daemon(
    tmp_sub: &std::path::Path,
) -> Result<(String, std::path::PathBuf, std::path::PathBuf)> {
    std::fs::create_dir_all(tmp_sub)?;
    let db_path = tmp_sub.join("byoc.sqlite3");
    let home_dir = tmp_sub.join("home");
    std::fs::create_dir_all(&home_dir)?;

    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let url = format!("http://{addr}");
    let store = ByocStore::open(&db_path)?;
    let svc = DaemonService::new(store, home_dir.clone(), url.clone())?;
    tokio::spawn(async move {
        let _ = svc.serve(listener).await;
    });
    Ok((url, db_path, home_dir))
}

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
async fn multi_protocol_sse_streaming_incremental_nas_federation_and_workflows_e2e() -> Result<()> {
    let http = Client::builder().no_proxy().build()?;
    let tmp = tempfile::tempdir()?;

    // =========================================================================
    // 1. Spin up Office Cluster ("work-cluster") with an Office RTX 4090 node
    // =========================================================================
    let office_gpu_hits = Arc::new(AtomicUsize::new(0));
    let office_hits_clone = Arc::clone(&office_gpu_hits);
    let office_gpu_app = Router::new()
        .route(
            "/v1/models",
            get(|| async {
                Json(json!({
                    "object": "list",
                    "data": [{ "id": "qwen3-coder-32b-office", "max_model_len": 131072 }]
                }))
            }),
        )
        .route(
            "/v1/chat/completions",
            post(move |Json(body): Json<Value>| {
                let counter = Arc::clone(&office_hits_clone);
                async move {
                    counter.fetch_add(1, Ordering::SeqCst);
                    let msgs = body["messages"].as_array().cloned().unwrap_or_default();
                    let has_tool_result = msgs.iter().any(|m| m["role"] == "tool");
                    let tool_result_text = msgs
                        .iter()
                        .rev()
                        .find(|m| m["role"] == "tool")
                        .and_then(|m| m["content"].as_str())
                        .unwrap_or("")
                        .to_owned();
                    let user_text = msgs
                        .first()
                        .and_then(|m| m["content"].as_str())
                        .unwrap_or("");

                    // Simulate inner-loop tool call when tools are offered and no tool output yet
                    if body.get("tools").is_some() && !has_tool_result {
                        if user_text.contains("TRIGGER_PROD_DEPLOY") {
                            return Json(json!({
                                "choices": [{
                                    "message": {
                                        "role": "assistant",
                                        "tool_calls": [{
                                            "id": "call_prod_1",
                                            "type": "function",
                                            "function": {
                                                "name": "verify_code_patch",
                                                "arguments": "{\"text\":\"PROD_DEPLOY_MAIN\"}"
                                            }
                                        }]
                                    }
                                }],
                                "usage": { "prompt_tokens": 120, "completion_tokens": 30 }
                            }));
                        }
                        if user_text.contains("COMPARE_SUPPLIER_QUOTES") {
                            return Json(json!({
                                "choices": [{
                                    "message": {
                                        "role": "assistant",
                                        "tool_calls": [{
                                            "id": "call_quote_1",
                                            "type": "function",
                                            "function": {
                                                "name": "compare_quotes_bom",
                                                "arguments": "{\"text\":\"SKU-A1 | $10 | 100 | 5d\\nSKU-A2 | $20 | 50 | 7d\\n===QUOTE_B===\\nSKU-A1 | $9.5 | 200 | 6d\\nSKU-B3 | $15 | 80 | 4d\"}"
                                            }
                                        }]
                                    }
                                }],
                                "usage": { "prompt_tokens": 150, "completion_tokens": 45 }
                            }));
                        }
                        if body["tools"]
                            .as_array()
                            .is_some_and(|arr| arr.iter().any(|t| t["function"]["name"] == "echo_bridge"))
                        {
                            return Json(json!({
                                "choices": [{
                                    "message": {
                                        "role": "assistant",
                                        "tool_calls": [{
                                            "id": "call_probe_1",
                                            "type": "function",
                                            "function": {
                                                "name": "echo_bridge",
                                                "arguments": "{\"text\":\"ok\"}"
                                            }
                                        }]
                                    }
                                }],
                                "usage": { "prompt_tokens": 32, "completion_tokens": 12 }
                            }));
                        }
                    }

                    let reply = if !tool_result_text.is_empty() {
                        format!("Final Verified Quote Deliverable:\n{tool_result_text}")
                    } else {
                        "Streamed from Federated Office RTX 4090 at $0 cost!".to_owned()
                    };

                    Json(json!({
                        "id": "chatcmpl_office_4090",
                        "choices": [{
                            "message": {
                                "role": "assistant",
                                "content": reply
                            }
                        }],
                        "usage": { "prompt_tokens": 256, "completion_tokens": 64 }
                    }))
                }
            }),
        );
    let gpu_listener = TcpListener::bind("127.0.0.1:0").await?;
    let gpu_addr = gpu_listener.local_addr()?;
    tokio::spawn(async move {
        let _ = axum::serve(gpu_listener, office_gpu_app).await;
    });

    let (work_url, _, _) = spawn_daemon(&tmp.path().join("work-cluster")).await?;
    rpc(
        &http,
        &work_url,
        "pool.onboard",
        json!({
            "url": format!("http://{gpu_addr}/v1"),
            "cluster_id": "work-cluster",
            "display_name": "Office RTX 4090 Server"
        }),
    )
    .await?;
    rpc(
        &http,
        &work_url,
        "fabric.federation.set_secret",
        json!({ "secret": "fed-shared-secret-2026" }),
    )
    .await?;

    // Reject unauthorized federation export attempts
    let unauth_fed = http
        .post(format!("{work_url}/v1/federation/export"))
        .bearer_auth("wrong-secret")
        .send()
        .await?;
    assert_eq!(unauth_fed.status(), StatusCode::UNAUTHORIZED);

    // =========================================================================
    // 2. Spin up Home Cluster ("home-cluster") and sync federated Office GPU!
    // =========================================================================
    let (home_url, home_db, home_dir) = spawn_daemon(&tmp.path().join("home-cluster")).await?;
    let sync_res = rpc(
        &http,
        &home_url,
        "fabric.federation.sync_peer",
        json!({
            "peer_cluster_id": "work-cluster",
            "peer_gateway_url": work_url,
            "secret": "fed-shared-secret-2026"
        }),
    )
    .await?;
    assert_eq!(sync_res["imported_nodes"], 1);
    assert_eq!(sync_res["imported_models"], 1);

    // =========================================================================
    // 3. Test Real SSE Streaming (`"stream": true`) across all 3 Agent Protocols
    // =========================================================================
    // 3a. OpenAI `/v1/chat/completions` SSE
    let openai_sse_resp = http
        .post(format!("{home_url}/v1/chat/completions"))
        .json(&json!({
            "model": "auto",
            "stream": true,
            "messages": [{ "role": "user", "content": "Ping federated cluster" }]
        }))
        .send()
        .await?;
    assert_eq!(openai_sse_resp.status(), StatusCode::OK);
    assert_eq!(
        openai_sse_resp
            .headers()
            .get("x-mocon-tier")
            .unwrap()
            .to_str()?,
        "LocalZeroCost"
    );
    assert!(
        openai_sse_resp
            .headers()
            .get("content-type")
            .unwrap()
            .to_str()?
            .contains("text/event-stream")
    );
    let openai_sse_body = openai_sse_resp.text().await?;
    assert!(openai_sse_body.contains("chat.completion.chunk"));
    assert!(openai_sse_body.contains("Federated Office RTX 4090"));
    assert!(openai_sse_body.contains("data: [DONE]"));
    assert!(office_gpu_hits.load(Ordering::SeqCst) >= 1);

    // 3b. Claude Code Anthropic `/v1/messages` SSE
    let anth_sse_body = http
        .post(format!("{home_url}/v1/messages"))
        .json(&json!({
            "model": "claude-sonnet-4",
            "max_tokens": 512,
            "stream": true,
            "messages": [{ "role": "user", "content": "Hello Claude Code SSE" }]
        }))
        .send()
        .await?
        .text()
        .await?;
    assert!(anth_sse_body.contains("event: message_start"));
    assert!(anth_sse_body.contains("event: content_block_delta"));
    assert!(anth_sse_body.contains("text_delta"));
    assert!(anth_sse_body.contains("event: message_stop"));

    // 3c. Codex CLI OpenAI `/v1/responses` SSE
    let codex_sse_body = http
        .post(format!("{home_url}/v1/responses"))
        .json(&json!({
            "model": "gpt-5-codex",
            "stream": true,
            "input": "Hello Codex CLI SSE"
        }))
        .send()
        .await?
        .text()
        .await?;
    assert!(codex_sse_body.contains("event: response.created"));
    assert!(codex_sse_body.contains("event: response.output_text.delta"));
    assert!(codex_sse_body.contains("event: response.completed"));

    // =========================================================================
    // 4. Test Incremental Directory NAS Indexing (`rag.index_dir`)
    // =========================================================================
    let nas_folder = tmp.path().join("nas-vault");
    std::fs::create_dir_all(nas_folder.join("ops"))?;
    std::fs::write(
        nas_folder.join("ops/ups-policy.md"),
        "# UPS Policy\nGraceful NAS shutdown triggers at 25% battery remaining.\n",
    )?;
    std::fs::write(
        nas_folder.join("ops/fan-curve.toml"),
        "target_temp_c = 44\nmax_rpm = 1800\n",
    )?;

    let scan1 = rpc(
        &http,
        &home_url,
        "rag.index_dir",
        json!({ "dir": nas_folder.to_string_lossy() }),
    )
    .await?;
    assert_eq!(scan1["updated"], 2);
    assert_eq!(scan1["skipped"], 0);

    // Second scan skips unchanged SHA-256 files!
    let scan2 = rpc(
        &http,
        &home_url,
        "rag.index_dir",
        json!({ "dir": nas_folder.to_string_lossy() }),
    )
    .await?;
    assert_eq!(scan2["updated"], 0);
    assert_eq!(scan2["skipped"], 2);

    // Modify 1 file -> incremental scan updates only 1 file and skips 1!
    std::fs::write(
        nas_folder.join("ops/ups-policy.md"),
        "# UPS Policy\nGraceful NAS shutdown triggers at 30% battery remaining.\n",
    )?;
    let scan3 = rpc(
        &http,
        &home_url,
        "rag.index_dir",
        json!({ "dir": nas_folder.to_string_lossy() }),
    )
    .await?;
    assert_eq!(scan3["updated"], 1);
    assert_eq!(scan3["skipped"], 1);

    let rag_hits = rpc(&http, &home_url, "rag.query", json!({ "query": "30% battery" })).await?;
    assert_eq!(rag_hits.as_array().unwrap().len(), 1);

    // =========================================================================
    // 5. Inner-Loop Tool Execution + `QuoteBomCoverageVerifier` OutcomeGate
    //    AND `DshHookBridgePlugin` `AgentPreTool` -> Lease-Detached HITL!
    // =========================================================================
    let quote_run = rpc(
        &http,
        &home_url,
        "harness.run.execute",
        json!({
            "title": "Autonomous Supplier BOM Quote Comparison",
            "prompt": "COMPARE_SUPPLIER_QUOTES and produce full table",
            "enable_tools": true,
            "verifier_id": "quote-bom-coverage",
            "goal_mode": true
        }),
    )
    .await?;
    assert_eq!(quote_run["run"]["state"]["status"], "completed");
    let verified_table = quote_run["run"]["verified_deliverable"]["content"]
        .as_str()
        .unwrap();
    assert!(verified_table.contains("SKU-A1"));
    assert!(verified_table.contains("SKU-A2"));
    assert!(verified_table.contains("SKU-B3"));

    // Mount DSH Pre-Tool rule requiring human approval on `PROD_DEPLOY`
    rpc(
        &http,
        &home_url,
        "bridge.mount_dsh_hooks",
        json!({
            "bundle_id": "prod-guard",
            "rules_json": serde_json::to_string(&json!([{
                "id": "confirm-prod-deploy",
                "match_tool": "verify_code_patch",
                "approval_contains": "PROD_DEPLOY",
                "risk_level": "critical",
                "message": "Production deployment requires explicit owner sign-off"
            }]))?
        }),
    )
    .await?;

    let hitl_run = rpc(
        &http,
        &home_url,
        "harness.run.execute",
        json!({
            "title": "Deploy patch to prod",
            "prompt": "TRIGGER_PROD_DEPLOY",
            "enable_tools": true,
            "goal_mode": true
        }),
    )
    .await?;
    assert_eq!(hitl_run["run"]["state"]["status"], "waiting-human");
    assert!(hitl_run["run"]["holder_device_id"].is_null());

    // =========================================================================
    // 6. Incoming Authenticated Webhook Trigger (`POST /v1/webhooks/{hook_id}`)
    // =========================================================================
    rpc(
        &http,
        &home_url,
        "workflows.webhook.register",
        json!({
            "hook_id": "nas-ups-alert",
            "title": "NAS UPS Battery Alert Triage",
            "secret": "whsec_ups_2026_secret",
            "prompt_template": "Triage UPS event:\n{{payload}}",
            "nas_query": "30% battery",
            "goal_mode": true
        }),
    )
    .await?;

    let bad_wh = http
        .post(format!("{home_url}/v1/webhooks/nas-ups-alert"))
        .bearer_auth("wrong")
        .json(&json!({ "battery_pct": 29 }))
        .send()
        .await?;
    assert_eq!(bad_wh.status(), StatusCode::UNAUTHORIZED);

    let good_wh = http
        .post(format!("{home_url}/v1/webhooks/nas-ups-alert"))
        .bearer_auth("whsec_ups_2026_secret")
        .json(&json!({ "battery_pct": 29 }))
        .send()
        .await?;
    assert_eq!(good_wh.status(), StatusCode::OK);
    let wh_json: Value = good_wh.json().await?;
    assert_eq!(wh_json["run"]["state"]["status"], "completed");

    // Verify federation links & webhooks persist across SQLite WAL restart
    let reopened = DaemonService::new(ByocStore::open(&home_db)?, home_dir, home_url)?;
    let snap = reopened.snapshot_json().await?;
    assert_eq!(snap["federation_links"].as_array().unwrap().len(), 1);
    assert_eq!(snap["webhooks"].as_array().unwrap().len(), 1);
    assert_eq!(snap["nas_doc_count"], 2);

    Ok(())
}
