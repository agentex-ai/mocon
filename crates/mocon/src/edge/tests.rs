use super::loopback::sse_events;
use super::*;
use axum::body::Body;
use futures_util::{Stream, StreamExt, stream};
use std::{
    convert::Infallible,
    path::Path,
    pin::{Pin, pin},
    sync::atomic::{AtomicUsize, Ordering},
};
use tokio::task::JoinHandle;

mod document_eval {
    #[tokio::test]
    #[ignore = "requires a document dataset and a running tool-capable model"]
    async fn evaluate_document_reading() -> anyhow::Result<()> {
        super::super::document_eval::evaluate().await
    }
}

const KEY: &str = "only-for-the-loopback-edge-integration-test";

#[tokio::test]
async fn parallel_search_is_an_opt_in_backend_for_the_existing_web_tool() -> Result<()> {
    let root = tempfile::tempdir()?;
    let plugins = root.path().join("plugins");
    let workflow = plugins.join("web-query");
    let parallel = plugins.join("parallel-search");
    let renderer = plugins.join("web-render");
    fs::create_dir_all(&workflow)?;
    fs::create_dir_all(&parallel)?;
    let browser_package = renderer.join("node_modules/playwright-core");
    fs::create_dir_all(&browser_package)?;
    fs::write(browser_package.join("package.json"), "{}")?;
    fs::write(
        renderer.join("web-render.toml"),
        format!(
            "version=1\nkind='web-render'\nbrowser={}\nfallback_on_empty_html=true\n",
            serde_json::to_string(&std::env::current_exe()?)?
        ),
    )?;
    fs::write(
        workflow.join("plugin.toml"),
        include_str!("../../../../plugins/web-query/plugin.toml"),
    )?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    fs::write(
        parallel.join("parallel-search.toml"),
        format!("version=1\nkind='parallel-search'\nendpoint='http://{address}/mcp'\n"),
    )?;
    fs::write(
        root.path().join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{address}/v1'\n[routes]\nlocal=[{{provider='local',model='fixture',tools=true}}]"
        ),
    )?;

    let stalled = Arc::new(tokio::sync::Notify::new());
    let home_started = stalled.clone();
    let searched = Arc::new(tokio::sync::Notify::new());
    let worker_searched = searched.clone();
    let fixture = Router::new()
        .route("/mcp", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
            assert!(headers.get(header::AUTHORIZATION).is_none());
            let result = match body["method"].as_str() {
                Some("initialize") => json!({
                    "protocolVersion":"2025-03-26","capabilities":{"tools":{}}
                }),
                Some("notifications/initialized") => return StatusCode::ACCEPTED.into_response(),
                Some("tools/list") => json!({
                    "tools":[{"name":"web_search","inputSchema":{"type":"object"}}]
                }),
                Some("tools/call") => {
                    assert_eq!(body["params"], json!({
                        "name":"web_search","arguments":{
                            "objective":"Rust OnceLock","search_queries":["Rust OnceLock"]
                        }
                    }));
                    let hit = json!({"title":"OnceLock","url":"https://doc.rust-lang.org/std/sync/struct.OnceLock.html",
                        "excerpts":["Rust standard library documentation"]});
                    json!({"structuredContent":{"results":[hit.clone(),hit,{
                        "title":"Private service","url":"http://127.0.0.1/","excerpts":["private"]
                    }]}})
                }
                other => panic!("Unexpected MCP method {other:?}"),
            };
            Json(json!({"jsonrpc":"2.0","id":body["id"],"result":result})).into_response()
        }))
        .route("/v1/chat/completions", post(move |Json(body): Json<Value>| {
            let home_started = home_started.clone();
            let worker_searched = worker_searched.clone();
            async move {
                let last = body["messages"].as_array().unwrap().last().unwrap();
                if body["model"] == "fixture" && last["content"] == "交给执行设备检索" {
                    home_started.notify_one();
                    std::future::pending::<()>().await;
                }
                let choice = if last["role"] == "tool" {
                    let result: Value = serde_json::from_str(last["content"].as_str().unwrap()).unwrap();
                    assert_eq!(result, json!({
                        "kind":"search","provider":"parallel","query":"Rust OnceLock","results":[{
                            "title":"OnceLock","url":"https://doc.rust-lang.org/std/sync/struct.OnceLock.html",
                            "snippet":"Rust standard library documentation"}]
                    }));
                    if body["model"] == "worker-fixture" {
                        worker_searched.notify_one();
                        std::future::pending::<()>().await;
                    }
                    json!({"finish_reason":"stop","message":{"content":"已找到 Rust 标准库文档。"}})
                } else {
                    let tool = body["tools"].as_array().unwrap().iter()
                        .find(|tool| tool["function"]["name"] == "web_lookup").unwrap();
                    assert!(tool["function"]["parameters"]["properties"].get("freshness").is_none());
                    json!({"finish_reason":"tool_calls","message":{"tool_calls":[{"id":"lookup",
                        "function":{"name":"web_lookup","arguments":"{\"query\":\"Rust OnceLock\"}"}}]}})
                };
                Json(json!({"choices":[choice]}))
            }
        }));
    let upstream = tokio::spawn(axum::serve(listener, fixture).into_future());
    let (base, stop, server) = start(root.path()).await?;
    let client = reqwest::Client::new();
    let (_, phone) = pair(&client, &base, "搜索测试手机").await?;
    let run = loopback::mutate(
        client.post(format!("{base}/runs")).bearer_auth(phone),
        "parallel-search",
        Some(&json!({"workflow":"web-query","prompt":"查 Rust OnceLock。省略内部标记 P-193。"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let path = format!("/runs/{}", run["id"].as_str().unwrap());
    let result = wait_for(&client, &base, &path, "status", "complete").await?;
    assert_eq!(result["reply"], "已找到 Rust 标准库文档。");
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["retrieval_sources"][0]["search_by_keyword"],
        true,
    );
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["retrieval_sources"][0]["dynamic_web"],
        true,
    );

    let (worker_id, worker_token) = pair(&client, &base, "搜索测试执行设备").await?;
    let worker_root = tempfile::tempdir()?;
    fs::write(
        worker_root.path().join("models.toml"),
        fs::read_to_string(root.path().join("models.toml"))?
            .replace("model='fixture'", "model='worker-fixture'"),
    )?;
    let worker = worker::Worker::open(
        worker_root.path(),
        base.trim_end_matches("/v1"),
        worker_token.clone(),
    )?;
    assert!(worker.poll().await?.is_none());
    let delegated = mutate(
        &client,
        &base,
        "/runs",
        "parallel-delegated",
        Some(&json!({"workflow":"retrieval:web","prompt":"交给执行设备检索"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    tokio::time::timeout(Duration::from_secs(5), stalled.notified()).await?;
    let path = format!("/runs/{}", delegated["id"].as_str().unwrap());
    let active = fetch(&client, &base, &path).await?;
    mutate(
        &client,
        &base,
        &format!("{path}/handoff"),
        "delegate-parallel",
        Some(&json!({"target_device_id":worker_id,"expected_rev":active["revision"]})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let work = worker.poll().await?.context("执行设备未收到网页检索运行")?;
    let premature = client
        .post(format!("{base}/worker/web"))
        .bearer_auth(worker_token)
        .json(&json!({
            "lease":worker.lease(&work),"arguments":{"query":"Rust OnceLock"}
        }))
        .send()
        .await?;
    assert_eq!(premature.status(), StatusCode::BAD_REQUEST);
    let drive = worker.execute(work);
    tokio::pin!(drive);
    tokio::select! {
        result = &mut drive => anyhow::bail!("执行设备未收到搜索结果：{result:?}"),
        result = tokio::time::timeout(Duration::from_secs(6), searched.notified()) => result?,
    }
    mutate(
        &client,
        &base,
        &format!("{path}/cancel"),
        "cancel-parallel",
        None,
        StatusCode::OK,
    )
    .await?;

    crate::plugins::set_plugin_enabled(&plugins, "parallel-search", false)?;
    mutate(
        &client,
        &base,
        "/plugins/reload",
        "disable-parallel",
        None,
        StatusCode::OK,
    )
    .await?;
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["retrieval_sources"][0]["search_by_keyword"],
        web_query::search_available(),
    );
    stop.send(()).unwrap();
    server.await??;
    upstream.abort();
    Ok(())
}

#[tokio::test]
async fn paired_artifact_library_pages_and_opens_only_listed_deliveries() -> Result<()> {
    let root = tempfile::tempdir()?;
    let plugins = root.path().join("plugins");
    let approval = plugins.join("draft-approval");
    fs::create_dir_all(&approval)?;
    fs::write(
        approval.join("plugin.toml"),
        include_str!("../../../../plugins/draft-approval/plugin.toml"),
    )?;
    let mut host = Host::open(root.path().to_owned())?;
    let turn = |prompt, status, artifacts| -> Result<run::Turn> {
        Ok(serde_json::from_value(json!({
            "prompt":prompt, "model":"fixture", "reply":"完成", "status":status,
            "attachments":[], "activities":[], "artifacts":artifacts
        }))?)
    };
    let review = run::Run {
        gateway: Gateway::new(ModelConfig::parse(
            "[providers.fixture]\nbase_url = 'http://127.0.0.1:9/v1'\n[routes]\nfixture = [{provider='fixture', model='fixture', tools=true}]",
        )?)?,
        model: "fixture".into(),
        prompt: "归档验收 A+B".into(),
        workflow: host.workflows.first().cloned(),
        context: Default::default(),
        attachments: Vec::new(),
        history_path: None,
    };
    let mut checkpoint = serde_json::to_value(review.checkpoint(false)?)?;
    checkpoint["artifact_review"]["approved"] = json!([2]);
    let mut reviewed = turn(
        "归档验收 A+B",
        "Complete",
        json!([
            {"name":"草稿.md", "content":"未确认的草稿"},
            {"name":"验收 A+B.md", "content":"确认交付的证据"}
        ]),
    )?;
    reviewed.checkpoint = Some(serde_json::from_value(checkpoint)?);
    assert_eq!(reviewed.approved_artifacts(), &[2]);
    let archived = host
        .history
        .begin_edge(None, reviewed, &[], "archived-delivery", &[0; 32])?;
    host.history
        .edit_task(archived.task, None, None, Some(true))?;
    let recent: Vec<_> = (1..=41)
        .map(|number| json!({"name":format!("result-{number}.md"), "content":"bulk"}))
        .collect();
    let batch = host.history.begin_edge(
        None,
        turn("批量产物", "Complete", json!(recent))?,
        &[],
        "batch-delivery",
        &[0; 32],
    )?;
    host.history.begin_edge(
        None,
        turn(
            "运行中",
            "Running",
            json!([{"name":"未完成.md", "content":"draft"}]),
        )?,
        &[],
        "unfinished-delivery",
        &[0; 32],
    )?;

    let (base, stop, server) = loopback::start_host(host, KEY).await?;
    let client = reqwest::Client::new();
    let (device_id, token) = pair(&client, &base, "产物库测试手机").await?;
    let url = format!("{base}/artifacts");
    let request = || client.get(&url).bearer_auth(&token);
    assert_eq!(request().send().await?.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        client.get(&url).send().await?.status(),
        StatusCode::UNAUTHORIZED
    );

    let library = plugins.join("artifact-library");
    fs::create_dir_all(&library)?;
    fs::write(
        library.join("artifact-library.toml"),
        include_str!("../../../../examples/artifact-library/artifact-library.toml"),
    )?;
    mutate(
        &client,
        &base,
        "/plugins/reload",
        "enable-artifacts",
        None,
        StatusCode::OK,
    )
    .await?;
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["artifact_library"],
        true
    );
    let first = loopback::fetch(request()).await?;
    assert_eq!(first["artifacts"].as_array().unwrap().len(), 40);
    assert_eq!(first["artifacts"][0]["run_id"], batch.id);
    assert_eq!(first["artifacts"][0]["number"], 1);
    let cursor = first["next_before"].as_str().unwrap();
    let last = loopback::fetch(request().query(&[("before", cursor)])).await?;
    assert_eq!(last["artifacts"].as_array().unwrap().len(), 2);
    assert_eq!(last["artifacts"][0]["name"], "result-41.md");
    assert_eq!(
        last["artifacts"][1],
        json!({
            "name":"验收 A+B.md", "run_id":archived.id, "number":2,
            "task_title":"归档验收 A+B", "archived":true
        })
    );
    assert!(last["next_before"].is_null());
    let matches = loopback::fetch(request().query(&[("q", "验收 A+B")])).await?;
    assert_eq!(matches["artifacts"], json!([last["artifacts"][1]]));
    let run = loopback::fetch(
        client
            .get(format!("{base}/runs/{}", archived.id))
            .bearer_auth(&token),
    )
    .await?;
    assert_eq!(run["approved_artifacts"], json!([2]));
    assert_eq!(run["artifacts"][1]["content"], "确认交付的证据");
    assert_eq!(
        request()
            .query(&[("before", "forged.0")])
            .send()
            .await?
            .status(),
        StatusCode::BAD_REQUEST
    );

    fs::write(library.join(".mocon-disabled"), "")?;
    mutate(
        &client,
        &base,
        "/plugins/reload",
        "disable-artifacts",
        None,
        StatusCode::OK,
    )
    .await?;
    assert_eq!(request().send().await?.status(), StatusCode::NOT_FOUND);
    client
        .delete(format!("{base}/devices/{device_id}"))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(request().send().await?.status(), StatusCode::UNAUTHORIZED);
    stop.send(()).unwrap();
    server.await??;
    Ok(())
}

#[tokio::test]
async fn run_diagnostics_exposes_only_step_metadata_to_a_paired_device() -> Result<()> {
    let root = tempfile::tempdir()?;
    let upstream = TcpListener::bind("127.0.0.1:0").await?;
    let address = upstream.local_addr()?;
    let fixture = Router::new().route(
        "/v1/chat/completions",
        post(|| async { (StatusCode::SERVICE_UNAVAILABLE, [("retry-after", "120")]) }),
    );
    let upstream = tokio::spawn(async move { axum::serve(upstream, fixture).await });
    fs::write(
        root.path().join("models.toml"),
        format!(
            r#"
        [providers.private-missing]
        base_url = "http://{address}/v1"
        api_key_env = "MOCON_TEST_PAIRED_DIAGNOSTICS_UNSET_KEY"
        [providers.private-unavailable]
        base_url = "http://{address}/v1"
        location = "cloud"
        [providers.private-unavailable.circuit_breaker]
        failures = 1
        cooldown_seconds = 120
        [routes]
        fixture = [
            {{provider = "private-missing", model = "private-missing-model", tools = true}},
            {{provider = "private-unavailable", model = "private-unavailable-model", tools = true}},
        ]
        private-unrelated = [{{provider = "private-missing", model = "private-unrelated-model"}}]
    "#
        ),
    )?;
    let maintenance = root.path().join("plugins/provider-maintenance");
    fs::create_dir_all(&maintenance)?;
    fs::write(
        maintenance.join("provider-maintenance.toml"),
        "version=1\nkind='provider-maintenance'\npaused=['private-missing']\n",
    )?;
    let mut host = Host::open(root.path().to_owned())?;
    let routed = host
        .gateway
        .as_ref()
        .context("缺少测试模型网关")?
        .request_chat(json!({"model":"fixture"}), false, None, |_| async {
            Ok(())
        })
        .await
        .map_err(|error| anyhow::anyhow!(error.message))?;
    assert_eq!(routed.response.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(routed.attempts.len(), 1);
    let mut turn: run::Turn = serde_json::from_value(json!({
        "prompt": "private-prompt", "model": "fixture", "reply": "private-reply",
        "status": {"Failed":"private-error"}, "attachments": ["private-attachment.txt"],
        "activities": [], "artifacts": []
    }))?;
    for elapsed_ms in 1..=25 {
        turn.activities.push(run::Activity {
            elapsed_ms,
            reply_offset: None,
            attachment_read: None,
            kind: run::ActivityKind::Tool {
                title: "读取附件".into(),
                ok: elapsed_ms != 2 && elapsed_ms != 25,
                preview: Some(run::ToolPreview::Text("private-tool-result".into())),
            },
        });
    }
    for status in [None, Some(429), Some(200)] {
        turn.activities.push(run::Activity {
            elapsed_ms: 40,
            reply_offset: None,
            attachment_read: None,
            kind: run::ActivityKind::Route {
                provider: "fixture".into(),
                model: "fixture-model".into(),
                status,
                latency_ms: 5,
                failure: (status == Some(429))
                    .then_some(model_gateway::UpstreamFailure::QuotaExhausted),
            },
        });
    }
    let attachment =
        Attachment::from_bytes("private-attachment.txt".into(), b"private-text".to_vec())?;
    let saved = host
        .history
        .begin_edge(None, turn, &[attachment], "diag", &[0; 32])?;
    let (base, stop, server) = loopback::start_host(host, KEY).await?;
    let client = reqwest::Client::new();
    let (_, device) = pair(&client, &base, "诊断测试手机").await?;
    let url = format!("{base}/runs/{}/diagnostics", saved.id);
    let request = || client.get(&url).bearer_auth(&device);
    assert_eq!(request().send().await?.status(), StatusCode::NOT_FOUND);

    let plugin = root.path().join("plugins/run-diagnostics");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("run-diagnostics.toml"),
        include_str!("../../../../plugins/run-diagnostics/run-diagnostics.toml"),
    )?;
    mutate(
        &client,
        &base,
        "/plugins/reload",
        "diag-enable",
        None,
        StatusCode::OK,
    )
    .await?;
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["run_diagnostics"],
        true
    );
    assert_eq!(
        fetch(&client, &base, &format!("/runs/{}", saved.id)).await?["diagnostics_available"],
        true
    );
    assert_eq!(
        client.get(&url).send().await?.status(),
        StatusCode::UNAUTHORIZED
    );
    let report = loopback::fetch(request()).await?;
    assert!(!report.to_string().contains("private-"));
    assert_eq!(report["home_route"]["alias"], "fixture");
    assert_eq!(report["home_route"]["locations"], json!(["local", "cloud"]));
    let issues = report["home_route"]["issues"]
        .as_array()
        .context("缺少路由快照")?;
    assert_eq!(issues.len(), 2);
    assert_eq!(issues[0]["position"], 1);
    assert_eq!(issues[0]["credentials_unavailable"], true);
    assert_eq!(issues[0]["paused"], true);
    assert_eq!(issues[1]["position"], 2);
    assert!(issues[1]["backoff_ms"].as_u64().is_some_and(|ms| ms > 0));
    assert_eq!(issues[1]["circuit_breaker"]["state"], "open");
    assert_eq!(
        client
            .get(format!("{base}/model-routes"))
            .bearer_auth(&device)
            .send()
            .await?
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(report["run_id"], saved.id);
    assert_eq!(report["status"], "failed");
    assert!(report["checkpoint"].is_null());
    assert_eq!(
        report["counts"],
        json!({
            "model_attempts":3, "model_without_http":1, "model_http_errors":1,
            "tool_events":25, "tool_errors":2,
        })
    );
    assert_eq!(report["omitted_steps"], 4);
    assert_eq!(report["next_before"], 5);
    assert_eq!(report["failures_only"], false);
    let steps = report["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 24);
    assert_eq!(steps[0]["number"], 5);
    assert_eq!(steps[20]["ok"], false);
    assert_eq!(steps[22]["http_status"], 429);
    assert_eq!(steps[22]["failure"], "quota_exhausted");
    assert_eq!(steps[23]["http_status"], 200);

    let earlier = loopback::fetch(request().query(&[("before", 5)])).await?;
    let numbers = |page: &Value| {
        page["steps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|step| step["number"].as_u64().unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(numbers(&earlier), [1, 2, 3, 4]);
    assert_eq!(earlier["counts"], report["counts"]);
    assert!(earlier["next_before"].is_null());
    let failures = loopback::fetch(request().query(&[("failures_only", true)])).await?;
    assert!(failures["failures_only"].as_bool().unwrap());
    assert_eq!(numbers(&failures), [2, 25, 26, 27]);
    assert_eq!(failures["counts"], report["counts"]);
    assert!(!failures.to_string().contains("private-"));
    assert_eq!(
        request().query(&[("before", 0)]).send().await?.status(),
        StatusCode::BAD_REQUEST
    );

    fs::write(plugin.join(".mocon-disabled"), "")?;
    mutate(
        &client,
        &base,
        "/plugins/reload",
        "diag-disable",
        None,
        StatusCode::OK,
    )
    .await?;
    assert_eq!(request().send().await?.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        fetch(&client, &base, &format!("/runs/{}", saved.id)).await?["status"],
        "failed"
    );
    stop.send(()).unwrap();
    server.await??;
    upstream.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn edge_audit_records_admin_history_without_disclosing_credentials() -> Result<()> {
    let root = tempfile::tempdir()?;
    let (base, stop, server) = start(root.path()).await?;
    let client = reqwest::Client::new();
    let url = format!("{base}/edge-audit");
    let admin = || client.get(&url).bearer_auth(KEY);
    assert_eq!(admin().send().await?.status(), StatusCode::NOT_FOUND);
    let (earlier_device, _) = pair(&client, &base, "启用前的设备").await?;

    crate::plugins::cli::launch(
        root.path(),
        ["install".into(), "edge-audit".into()].into_iter(),
    )?;
    mutate(
        &client,
        &base,
        "/plugins/reload",
        "audit-enable",
        None,
        StatusCode::OK,
    )
    .await?;
    let (device, token) = pair(&client, &base, "记录内的手机").await?;
    assert_eq!(
        client.get(&url).bearer_auth(&token).send().await?.status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        client.get(&url).send().await?.status(),
        StatusCode::UNAUTHORIZED
    );
    let revoke = || {
        client
            .delete(format!("{base}/devices/{device}"))
            .bearer_auth(KEY)
    };
    revoke().send().await?.error_for_status()?;
    assert_eq!(revoke().send().await?.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        client.get(&url).bearer_auth(&token).send().await?.status(),
        StatusCode::UNAUTHORIZED
    );
    let saved = loopback::fetch(admin()).await?;
    let events = saved["events"].as_array().context("缺少授权记录")?;
    assert_eq!(events.len(), 3);
    assert_eq!(events[0]["action"], "revoked");
    assert_eq!(events[1]["action"], "paired");
    assert_eq!(events[2]["action"], "config_reloaded");
    for event in &events[..2] {
        assert_eq!(event["device_id"], device);
        assert_eq!(event["device_name"], "记录内的手机");
        assert!(event["created_at"].is_i64());
    }
    assert!(events[2]["device_id"].is_null());
    let report = saved.to_string();
    assert!(!report.contains(&token) && !report.contains(&earlier_device));
    let older = loopback::fetch(
        admin().query(&[("before", events[0]["id"].as_i64().unwrap().to_string())]),
    )
    .await?;
    assert_eq!(older["events"], json!(events[1..]));
    let filtered = loopback::fetch(admin().query(&[("action", "revoked")])).await?;
    assert_eq!(filtered["events"], json!([events[0]]));
    stop.send(()).unwrap();
    server.await??;

    let (base, stop, server) = start(root.path()).await?;
    assert_eq!(fetch(&client, &base, "/edge-audit").await?, saved);
    let database = rusqlite::Connection::open(History::path(root.path())?)?;
    let from = 946_684_800_i64;
    let until = from + 21;
    for time in from - 1..=until {
        database.execute(
            "INSERT INTO edge_audit(created_at, action) VALUES (?1, 'paired')",
            [time],
        )?;
    }
    database.execute(
        "INSERT INTO edge_audit(created_at, action) VALUES (?1, 'revoked')",
        [from + 5],
    )?;
    let query = || {
        client
            .get(format!("{base}/edge-audit"))
            .bearer_auth(KEY)
            .query(&[
                ("from", from.to_string()),
                ("until", until.to_string()),
                ("action", "paired".to_owned()),
            ])
    };
    let first = loopback::fetch(query()).await?;
    let items = first["events"].as_array().context("缺少筛选结果")?;
    assert_eq!(items.len(), 20);
    assert_eq!(items[0]["created_at"], until - 1);
    assert!(items.iter().all(|event| event["action"] == "paired"));
    let next = first["next_before"].as_i64().context("缺少筛选游标")?;
    let second = loopback::fetch(query().query(&[("before", next)])).await?;
    let items = second["events"].as_array().context("缺少下一页筛选结果")?;
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["created_at"], from);
    assert!(second["next_before"].is_null());
    for (start, end) in [("20", "20"), ("21", "20"), ("yesterday", "20")] {
        let response = client
            .get(format!("{base}/edge-audit"))
            .bearer_auth(KEY)
            .query(&[("from", start), ("until", end)])
            .send()
            .await?;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }

    let (device, token) = pair(&client, &base, "撤销时审计写入失败").await?;
    database.execute_batch(
        "CREATE TRIGGER test_audit_write_failure BEFORE INSERT ON edge_audit
         BEGIN SELECT RAISE(ABORT, 'test audit write failure'); END;",
    )?;
    client
        .delete(format!("{base}/devices/{device}"))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(
        client
            .get(format!("{base}/tasks"))
            .bearer_auth(token)
            .send()
            .await?
            .status(),
        StatusCode::UNAUTHORIZED
    );
    crate::plugins::cli::launch(
        root.path(),
        ["disable".into(), "edge-audit".into()].into_iter(),
    )?;
    mutate(
        &client,
        &base,
        "/plugins/reload",
        "audit-disable",
        None,
        StatusCode::OK,
    )
    .await?;
    assert_eq!(
        client
            .get(format!("{base}/edge-audit"))
            .bearer_auth(KEY)
            .send()
            .await?
            .status(),
        StatusCode::NOT_FOUND
    );
    stop.send(()).unwrap();
    server.await??;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reload_publishes_valid_plugins_between_runs() -> Result<()> {
    let root = tempfile::tempdir()?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.path().join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='reload-fixture',tools=true}}]",
            listener.local_addr()?,
        ),
    )?;
    let release = Arc::new(Notify::new());
    let gate = Arc::clone(&release);
    let provider = Router::new().route(
        "/v1/chat/completions",
        post(move || {
            let gate = Arc::clone(&gate);
            async move {
                gate.notified().await;
                Json(json!({"choices":[{"finish_reason":"stop","message":{"content":"已完成当前任务"}}]}))
            }
        }),
    );
    let upstream = tokio::spawn(axum::serve(listener, provider).into_future());
    let client = reqwest::Client::new();
    let (base, stop, server) = start(root.path()).await?;
    let reload = "/plugins/reload";
    assert_eq!(
        client
            .post(format!("{base}{reload}"))
            .send()
            .await?
            .status(),
        StatusCode::UNAUTHORIZED,
    );
    let active = mutate(
        &client,
        &base,
        "/runs",
        "reload-active",
        Some(&json!({"prompt":"仍在执行"})),
        StatusCode::ACCEPTED,
    )
    .await?;

    let plugins = root.path().join("plugins");
    let notifications = plugins.join("run-notifications");
    let word = plugins.join("word-replace");
    let inbox = plugins.join("word-inbox");
    let incoming = root.path().join("incoming");
    fs::create_dir_all(&notifications)?;
    fs::create_dir_all(&word)?;
    fs::create_dir_all(&inbox)?;
    fs::create_dir(&incoming)?;
    fs::write(
        inbox.join("workflow-inbox.toml"),
        format!(
            "version=1\nkind='workflow-inbox'\ndirectory={}\nextensions=['docx']\nprompt='处理来件'\nworkflow='word-replace'\n",
            serde_json::to_string(&incoming)?
        ),
    )?;
    let manifest = notifications.join("notifications.toml");
    let valid = include_str!("../../../../examples/run-notifications/notifications.toml");
    fs::write(&manifest, valid)?;
    fs::write(
        word.join("plugin.toml"),
        include_str!("../../../../plugins/word-replace/plugin.toml"),
    )?;
    mutate(&client, &base, reload, "busy", None, StatusCode::CONFLICT).await?;
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["run_notifications"],
        false
    );
    release.notify_one();
    let run = format!("/runs/{}", active["id"].as_str().unwrap());
    assert_eq!(
        wait_for(&client, &base, &run, "status", "complete").await?["reply"],
        "已完成当前任务"
    );
    let stats = fetch(&client, &base, "/model-routes").await?["providers"].clone();
    assert_eq!(stats["local"]["attempts"], 1);

    fs::write(&manifest, "version = 0")?;
    mutate(
        &client,
        &base,
        reload,
        "invalid",
        None,
        StatusCode::BAD_REQUEST,
    )
    .await?;
    let upload = json!({"name":"draft.docx","size":40,"sha256":"0".repeat(64)});
    mutate(
        &client,
        &base,
        "/upload-sessions",
        "no-word",
        Some(&upload),
        StatusCode::BAD_REQUEST,
    )
    .await?;
    fs::write(&manifest, valid)?;
    assert_eq!(
        mutate(&client, &base, reload, "valid", None, StatusCode::OK).await?["reloaded"],
        true
    );
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["run_notifications"],
        true
    );
    assert_eq!(
        fetch(&client, &base, "/model-routes").await?["providers"],
        stats
    );
    mutate(
        &client,
        &base,
        "/upload-sessions",
        "word",
        Some(&upload),
        StatusCode::CREATED,
    )
    .await?;
    fs::write(word.join(".mocon-disabled"), "")?;
    fs::write(notifications.join(".mocon-disabled"), "")?;
    let failed = mutate(
        &client,
        &base,
        reload,
        "dependent-inbox",
        None,
        StatusCode::BAD_REQUEST,
    )
    .await?;
    assert!(failed["error"].as_str().unwrap().contains("word-replace"));
    let capabilities = fetch(&client, &base, "/capabilities").await?;
    assert_eq!(capabilities["workflow_inbox"], true);
    assert_eq!(capabilities["run_notifications"], true);
    let cold = load_edge_plugins(root.path());
    assert!(cold.workflow_inboxes.is_empty());
    assert_eq!(cold.errors.len(), 1);
    fs::write(inbox.join(".mocon-disabled"), "")?;
    mutate(&client, &base, reload, "disabled", None, StatusCode::OK).await?;
    let capabilities = fetch(&client, &base, "/capabilities").await?;
    assert_eq!(capabilities["workflow_inbox"], false);
    assert_eq!(capabilities["run_notifications"], false);
    mutate(
        &client,
        &base,
        "/upload-sessions",
        "word-disabled",
        Some(&upload),
        StatusCode::BAD_REQUEST,
    )
    .await?;
    assert_eq!(fetch(&client, &base, &run).await?["status"], "complete");
    stop.send(()).unwrap();
    server.await??;
    upstream.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn manual_run_queue_keeps_order_and_survives_restart() -> Result<()> {
    let root = tempfile::tempdir()?;
    let plugin = root.path().join("plugins/run-queue");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("run-queue.toml"),
        "version=1\nkind='run-queue'\nmax_pending=2\n",
    )?;
    let incoming = root.path().join("incoming");
    let inbox = root.path().join("plugins/workflow-inbox");
    fs::create_dir(&incoming)?;
    fs::create_dir(&inbox)?;
    fs::write(
        inbox.join("workflow-inbox.toml"),
        format!(
            "version=1\nkind='workflow-inbox'\ndirectory={}\nextensions=['txt']\nprompt='重启后处理来件'\nqueue=true\n",
            serde_json::to_string(&incoming)?,
        ),
    )?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.path().join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='queue-fixture',tools=true}}]",
            listener.local_addr()?,
        ),
    )?;
    let release = Arc::new(Notify::new());
    let gate = Arc::clone(&release);
    let provider = Router::new().route("/v1/chat/completions", post(move |Json(body): Json<Value>| {
        let gate = Arc::clone(&gate);
        async move {
            let messages = body["messages"].as_array().unwrap();
            let last = messages.last().unwrap();
            let prompt = last["content"].as_str().unwrap();
            let reply = if last["role"] == "tool" {
                assert!(prompt.contains("等待期间保存的正文"));
                "恢复后读到了附件"
            } else if prompt.starts_with("重启后处理") {
                return Json(json!({"choices":[{"finish_reason":"tool_calls","message":{"tool_calls":[
                    {"id":"queued-file", "function":{"name":"read_attachment", "arguments":"{\"index\":1}"}}
                ]}}]}));
            } else {
                match prompt {
                    "占用执行槽" => { gate.notified().await; "前一轮确认" }
                    "第一项" => {
                        assert!(messages.iter().any(|item| item["content"] == "前一轮确认"));
                        "先执行了第一项"
                    }
                    "第二项" => {
                        assert!(messages.iter().any(|item| item["content"] == "先执行了第一项"));
                        "再执行了第二项"
                    }
                    "停机前占用" => std::future::pending().await,
                    other => panic!("意外执行了 {other}"),
                }
            };
            Json(json!({"choices":[{"finish_reason":"stop","message":{"content":reply}}]}))
        }
    }));
    let upstream = tokio::spawn(axum::serve(listener, provider).into_future());
    let client = reqwest::Client::new();
    let (base, stop, server) = start(root.path()).await?;
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["run_queue"],
        true
    );
    let (_, device) = pair(&client, &base, "节点状态测试设备").await?;
    let health_url = format!("{base}/node-health");
    let health = || client.get(&health_url).bearer_auth(&device);
    assert_eq!(health().send().await?.status(), StatusCode::NOT_FOUND);
    let diagnostics = root.path().join("plugins/run-diagnostics");
    fs::create_dir_all(&diagnostics)?;
    fs::write(
        diagnostics.join("run-diagnostics.toml"),
        include_str!("../../../../plugins/run-diagnostics/run-diagnostics.toml"),
    )?;
    mutate(
        &client,
        &base,
        "/plugins/reload",
        "enable-node-health",
        None,
        StatusCode::OK,
    )
    .await?;
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["node_health"],
        true
    );
    assert_eq!(
        client.get(&health_url).send().await?.status(),
        StatusCode::UNAUTHORIZED
    );
    let idle = loopback::fetch(health()).await?;
    assert_eq!(idle["execution"], "idle");
    assert_eq!(idle["queued_runs"], 0);
    assert_eq!(idle["queue_limit"], 2);
    assert_eq!(idle["default_chat_configured"], true);
    assert!(idle["uptime_seconds"].is_u64());
    #[cfg(any(windows, unix))]
    assert!(idle["data_available_bytes"].is_u64());
    #[cfg(any(
        windows,
        target_os = "linux",
        target_os = "android",
        target_os = "macos"
    ))]
    assert!(
        idle["process_resident_bytes"]
            .as_u64()
            .is_some_and(|bytes| bytes > 0)
    );

    let mut legacy = idle.as_object().context("缺少节点状态")?.clone();
    legacy.remove("data_available_bytes");
    legacy.remove("process_resident_bytes");
    legacy.remove("recent_samples");
    let legacy = Value::Object(legacy);
    assert_eq!(
        serde_json::to_value(serde_json::from_value::<super::NodeHealth>(legacy.clone())?)?,
        legacy
    );

    let active = mutate(
        &client,
        &base,
        "/runs",
        "queue-active",
        Some(&json!({"prompt":"占用执行槽"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    assert!(active.get("queue_wait").is_none());
    let task = &active["task_id"];
    let canceled = mutate(
        &client,
        &base,
        "/runs",
        "queue-canceled",
        Some(&json!({"prompt":"应当取消"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    assert_eq!(canceled["queue_wait"], json!({"position":1}));
    let request = json!({"task_id":task, "prompt":"第一项"});
    let first = mutate(
        &client,
        &base,
        "/runs",
        "queue-first",
        Some(&request),
        StatusCode::ACCEPTED,
    )
    .await?;
    assert_eq!(first["status"], "queued");
    assert_eq!(first["queue_wait"], json!({"position":2}));
    let busy = loopback::fetch(health()).await?;
    assert_eq!(busy["execution"], "running");
    assert_eq!(busy["queued_runs"], 2);
    let replay = mutate(
        &client,
        &base,
        "/runs",
        "queue-first",
        Some(&request),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(replay["id"], first["id"]);
    assert_eq!(replay["queue_wait"], first["queue_wait"]);
    let first_run = format!("{base}/runs/{}", first["id"].as_str().unwrap());
    let mut events = Box::pin(
        loopback::subscribe(
            client
                .get(format!("{first_run}/events"))
                .bearer_auth(&device),
        )
        .await?,
    );
    let initial = tokio::time::timeout(Duration::from_secs(5), events.next())
        .await?
        .context("缺少初始队列快照")??;
    assert_eq!(initial["queue_wait"], first["queue_wait"]);
    mutate(
        &client,
        &base,
        "/runs",
        "queue-overflow",
        Some(&json!({"prompt":"超过限制"})),
        StatusCode::CONFLICT,
    )
    .await?;
    let cancel_path = format!("/runs/{}/cancel", canceled["id"].as_str().unwrap());
    let stopped = mutate(
        &client,
        &base,
        &cancel_path,
        "queue-cancel-action",
        None,
        StatusCode::OK,
    )
    .await?;
    assert_eq!(stopped["status"], "stopped");
    assert!(stopped.get("queue_wait").is_none());
    let moved = tokio::time::timeout(Duration::from_secs(5), events.next())
        .await?
        .context("取消前序任务后缺少队列快照")??;
    assert_eq!(moved["status"], "queued");
    assert_eq!(moved["revision"], initial["revision"]);
    assert_eq!(moved["queue_wait"], json!({"position":1}));
    let paired_detail = loopback::fetch(client.get(&first_run).bearer_auth(&device)).await?;
    assert_eq!(paired_detail["queue_wait"], moved["queue_wait"]);
    #[cfg(feature = "desktop")]
    {
        let history = History::open_read_only(&History::path(root.path())?)?;
        let run = history.edge_run(first["id"].as_str().unwrap())?.unwrap();
        assert_eq!(
            history.task_queue_positions(run.task)?,
            [(run.record.id, 1)]
        );
    }
    drop(events);
    let second = mutate(
        &client,
        &base,
        "/runs",
        "queue-second",
        Some(&json!({"task_id":task,"prompt":"第二项"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    assert_eq!(second["status"], "queued");
    assert_eq!(second["queue_wait"], json!({"position":2}));
    release.notify_one();
    wait_for(
        &client,
        &base,
        &format!("/runs/{}", second["id"].as_str().unwrap()),
        "status",
        "complete",
    )
    .await?;

    let interrupted = mutate(
        &client,
        &base,
        "/runs",
        "queue-before-restart",
        Some(&json!({"prompt":"停机前占用"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let queued = mutate(&client, &base, "/runs", "queue-durable", Some(&json!({"prompt":"重启后处理", "attachments":[{"name":"material.txt","text":"等待期间保存的正文"}]})), StatusCode::ACCEPTED).await?;
    assert_eq!(queued["status"], "queued");
    let inbox_route = "/workflow-inboxes/workflow-inbox";
    let inbox_history = format!("{inbox_route}/runs");
    let source = incoming.join("queued.txt");
    fs::write(&source, "等待期间保存的正文")?;
    let report = wait_for(&client, &base, inbox_route, "imported", 1).await?;
    assert_eq!(report["failed"], 0);
    let imported = fetch(&client, &base, &inbox_history).await?;
    let entry = &imported["runs"][0];
    assert_eq!(entry["name"], "queued.txt");
    assert_eq!(entry["status"], "queued");
    let inbox_run = format!(
        "/runs/{}",
        entry["run_id"].as_str().context("缺少来件运行标识")?
    );
    assert_eq!(
        fetch(&client, &base, &inbox_run).await?["queue_wait"],
        json!({"position":2})
    );
    mutate(
        &client,
        &base,
        "/runs",
        "queue-inbox-overflow",
        Some(&json!({"prompt":"应当继续等待"})),
        StatusCode::CONFLICT,
    )
    .await?;
    fs::rename(source, root.path().join("filed.txt"))?;
    stop.send(()).unwrap();
    server.await??;
    let models = root.path().join("models.toml");
    let offline_models = root.path().join("models.offline");
    fs::rename(&models, &offline_models)?;
    fs::write(
        plugin.join("run-queue.toml"),
        "version=1\nkind='run-queue'\nmax_pending=1\n",
    )?;
    let library = root.path().join("plugins/local-search");
    fs::create_dir_all(&library)?;
    fs::write(
        library.join("plugin.toml"),
        include_str!("../../../../plugins/local-search/plugin.toml"),
    )?;
    let (base, stop, server) = start(root.path()).await?;
    let path = format!("/runs/{}", queued["id"].as_str().unwrap());
    let mut events = Box::pin(subscribe(&client, &base, &path).await?);
    let waiting = tokio::time::timeout(Duration::from_secs(5), events.next())
        .await?
        .context("缺少模型未配置时的队列快照")??;
    assert_eq!(
        waiting["queue_wait"],
        json!({"position":1,"blocked":"model_unavailable"})
    );
    let immediate = mutate(&client, &base, "/runs", "library-with-full-queue", Some(&json!({
        "prompt":"创建知识库：本地验收", "attachments":[{"name":"evidence.txt","text":"本地证据"}]
    })), StatusCode::ACCEPTED).await?;
    assert_eq!(immediate["status"], "complete");
    let marker = plugin.join(".mocon-disabled");
    fs::write(&marker, b"")?;
    mutate(
        &client,
        &base,
        "/plugins/reload",
        "pause-queue",
        None,
        StatusCode::OK,
    )
    .await?;
    let paused = tokio::time::timeout(Duration::from_secs(5), events.next())
        .await?
        .context("热重载后缺少队列暂停快照")??;
    assert_eq!(
        paused["queue_wait"],
        json!({"position":1,"blocked":"paused"})
    );
    drop(events);
    stop.send(()).unwrap();
    server.await??;
    fs::rename(&offline_models, &models)?;
    let (base, stop, server) = start(root.path()).await?;
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["run_queue"],
        false
    );
    assert_eq!(fetch(&client, &base, &path).await?["status"], "queued");
    stop.send(()).unwrap();
    server.await??;
    fs::remove_file(marker)?;
    let (base, stop, server) = start(root.path()).await?;
    let done = wait_for(&client, &base, &path, "status", "complete").await?;
    assert_eq!(done["reply"], "恢复后读到了附件");
    assert!(done.get("queue_wait").is_none());
    let done = wait_for(&client, &base, &inbox_run, "status", "complete").await?;
    assert_eq!(done["reply"], "恢复后读到了附件");
    assert_eq!(done["attachments"], json!(["queued.txt"]));
    let resumed = fetch(&client, &base, &inbox_history).await?;
    assert_eq!(resumed["runs"].as_array().unwrap().len(), 1);
    assert_eq!(resumed["runs"][0]["run_id"], entry["run_id"]);
    assert_eq!(resumed["runs"][0]["status"], "complete");
    let prior = fetch(
        &client,
        &base,
        &format!("/runs/{}", interrupted["id"].as_str().unwrap()),
    )
    .await?;
    assert_eq!(prior["status"], "interrupted");
    stop.send(()).unwrap();
    server.await??;
    upstream.abort();
    Ok(())
}

#[cfg(any(
    windows,
    target_os = "linux",
    target_os = "android",
    target_os = "macos"
))]
#[tokio::test]
#[ignore = "需要等待下一次 30 秒节点采样"]
async fn node_resource_history_samples_cpu_and_follows_plugin_configuration() -> Result<()> {
    let root = tempfile::tempdir()?;
    let plugin = root.path().join("plugins/run-diagnostics");
    fs::create_dir_all(&plugin)?;
    let manifest = plugin.join("run-diagnostics.toml");
    let enabled = include_str!("../../../../plugins/run-diagnostics/run-diagnostics.toml");
    fs::write(&manifest, "version = 1\nkind = 'run-diagnostics'\n")?;
    let (base, stop, server) = start(root.path()).await?;
    let client = reqwest::Client::new();
    let (_, phone) = pair(&client, &base, "资源历史测试设备").await?;
    let health = || {
        loopback::fetch(
            client
                .get(format!("{base}/node-health"))
                .bearer_auth(&phone),
        )
    };
    assert!(health().await?.get("recent_samples").is_none());

    fs::write(&manifest, enabled)?;
    let reload =
        |key: &'static str| mutate(&client, &base, "/plugins/reload", key, None, StatusCode::OK);
    reload("enable-node-samples").await?;
    let readings = tokio::time::timeout(Duration::from_secs(38), async {
        loop {
            let status = health().await?;
            let readings = status["recent_samples"]
                .as_array()
                .context("缺少资源采样历史")?;
            if readings.len() >= 2 {
                break Ok::<_, anyhow::Error>(readings.clone());
            }
            tokio::time::sleep(Duration::from_millis(400)).await;
        }
    })
    .await??;
    assert!(readings[0].get("process_cpu_percent").is_none());
    assert!(
        readings[0]["process_resident_bytes"]
            .as_u64()
            .is_some_and(|value| value > 0)
    );
    assert!(
        readings[1]["process_cpu_percent"]
            .as_f64()
            .is_some_and(|value| value.is_finite() && value >= 0.0)
    );
    assert!(
        readings[1]["uptime_seconds"].as_u64().unwrap()
            - readings[0]["uptime_seconds"].as_u64().unwrap()
            >= 30
    );
    reload("keep-node-samples").await?;
    assert_eq!(health().await?["recent_samples"][0], readings[0]);

    fs::write(
        &manifest,
        enabled.replace("node_history = true", "node_history = false"),
    )?;
    reload("disable-node-samples").await?;
    assert!(health().await?.get("recent_samples").is_none());
    let _ = stop.send(());
    server.await??;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn paired_task_search_respects_filters_and_links_to_the_matching_run() -> Result<()> {
    let root = tempfile::tempdir()?;
    let mut history = History::open(&History::path(root.path())?)?;
    history.prepare_edge()?;
    let word = "CASE+%&";
    let file = Attachment::from_bytes("manual.txt".into(), "维护文档里的步骤".as_bytes().to_vec())?;
    let turn = |prompt: &str, reply: &str| {
        json!({
            "prompt":prompt, "reply":reply, "model":"local", "status":"Complete", "attachments":[],
            "activities":[], "artifacts":[]
        })
    };
    let mut matching = turn("验收会话", word);
    matching["attachments"] = json!(["manual.txt"]);
    matching["artifacts"] = json!([{"name":"notes.md", "content":"复核结论来自实际记录"}]);
    let (pinned, hit) = history.begin(None, serde_json::from_value(matching)?, &[file])?;
    history.edit_task(pinned, None, Some(true), None)?;
    let mut newer = turn("再问一条", "其他答复");
    newer["interrupted_reply"] = json!("临时草稿不应进入搜索");
    history.begin(Some(pinned), serde_json::from_value(newer)?, &[])?;
    let (archived, _) = history.begin(None, serde_json::from_value(turn("旧档案", word))?, &[])?;
    history.edit_task(archived, None, None, Some(true))?;
    for index in 0..PAGE {
        history.begin(
            None,
            serde_json::from_value(turn(&format!("样本 {index}"), word))?,
            &[],
        )?;
    }
    let (title, _) = history.begin(
        None,
        serde_json::from_value(turn("不同问题", "普通答复"))?,
        &[],
    )?;
    history.edit_task(title, Some("只有标题含 CASE+%&"), None, None)?;
    let hit_id = history.edge_run_id(hit.id)?.unwrap();
    drop(history);

    let (base, stop, server) = start(root.path()).await?;
    let client = reqwest::Client::new();
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["task_search"],
        true
    );
    let url = format!("{base}/tasks");
    assert_eq!(
        client
            .get(&url)
            .query(&[("q", word)])
            .send()
            .await?
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let (_, token) = pair(&client, &base, "手机搜索").await?;
    let search =
        |params: &[(&str, &str)]| client.get(&url).bearer_auth(&token).query(params).send();
    let first: Value = search(&[("q", "case+%&"), ("pinned_first", "true")])
        .await?
        .error_for_status()?
        .json()
        .await?;
    let tasks = first["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), PAGE as usize);
    assert_eq!(tasks[0]["matched_run_id"], hit_id);
    assert_eq!(tasks[0]["pinned"], true);
    assert!(tasks[1].get("matched_run_id").is_none());
    assert!(first.get("sync_cursor").is_none());
    let next = first["next_before"].as_str().unwrap();
    let older: Value = search(&[("q", word), ("pinned_first", "true"), ("before", next)])
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(older["tasks"].as_array().unwrap().len(), 2);
    assert!(older["next_before"].is_null());
    let archived: Value = search(&[("q", word), ("archived", "true")])
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(archived["tasks"].as_array().unwrap().len(), 1);
    assert_eq!(archived["tasks"][0]["title"], "旧档案");
    for text in ["manual.txt", "维护文档里的步骤", "复核结论"] {
        let found: Value = search(&[("q", text)])
            .await?
            .error_for_status()?
            .json()
            .await?;
        assert_eq!(found["tasks"][0]["matched_run_id"], hit_id);
    }
    let hidden: Value = search(&[("q", "临时草稿不应进入搜索")])
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(hidden["tasks"], json!([]));
    assert_eq!(
        search(&[("q", " ")]).await?.status(),
        StatusCode::BAD_REQUEST
    );
    let matched: Value = client
        .get(format!("{base}/runs/{hit_id}"))
        .bearer_auth(&token)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(matched["reply"], word);
    stop.send(()).unwrap();
    server.await??;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn paired_conversation_branch_preserves_source_and_reuses_attachments_after_restart()
-> Result<()> {
    let root = tempfile::tempdir()?;
    let plugin = root.path().join("plugins/conversation-navigation");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("conversation-navigation.toml"),
        "version=1\nkind='conversation-navigation'",
    )?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.path().join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='fixture',tools=true}}]",
            listener.local_addr()?,
        ),
    )?;
    let fixture = Router::new().route(
        "/v1/chat/completions",
        post(|Json(body): Json<Value>| async move {
            let messages = body["messages"].as_array().unwrap();
            assert!(messages.iter().any(|item| item["content"] == "先保存约定"));
            assert!(
                messages
                    .iter()
                    .all(|item| item["content"] != "原任务后来的要求")
            );
            assert!(messages.iter().all(|item| item["content"] != "原回答"));
            let last = messages.last().unwrap();
            let choice = if last["role"] == "tool" {
                assert!(
                    last["content"]
                        .as_str()
                        .unwrap()
                        .contains("附件原文 17.5 kPa")
                );
                json!({"finish_reason":"stop","message":{"content":"已核对原附件。"}})
            } else {
                assert!(
                    last["content"]
                        .as_str()
                        .unwrap()
                        .starts_with("编辑后的提问")
                );
                json!({"finish_reason":"tool_calls","message":{"tool_calls":[{
                    "id":"read","function":{"name":"read_attachment","arguments":"{\"index\":1}"}
                }]}})
            };
            Json(json!({"choices":[choice]}))
        }),
    );
    let upstream = tokio::spawn(axum::serve(listener, fixture).into_future());

    let mut history = History::open(&History::path(root.path())?)?;
    history.prepare_edge()?;
    let turn = |prompt: &str, reply: &str| -> Result<run::Turn> {
        Ok(serde_json::from_value(json!({
            "prompt":prompt, "model":"local", "reply":reply,
            "attachments":[], "artifacts":[], "activities":[], "status":"Complete"
        }))?)
    };
    let (task, first) = history.begin(None, turn("先保存约定", "kPa")?, &[])?;
    let file = Attachment::from_bytes("压力.txt".into(), "附件原文 17.5 kPa".as_bytes().to_vec())?;
    let mut selected = turn("原始提问", "原回答")?;
    selected.attachments.push("压力.txt".into());
    let (_, selected) = history.begin(Some(task), selected, &[file])?;
    history.begin(Some(task), turn("原任务后来的要求", "稍后再看")?, &[])?;
    let first = history
        .edge_run(&history.edge_run_id(first.id)?.unwrap())?
        .unwrap();
    let source = history.edge_run_id(selected.id)?.unwrap();
    drop(history);

    let client = reqwest::Client::new();
    let (base, stop, server) = start(root.path()).await?;
    let (_, token) = pair(&client, &base, "分支测试手机").await?;
    assert_eq!(
        fetch(&client, &base, &format!("/runs/{source}")).await?["branch_available"],
        true
    );
    let request = client
        .post(format!("{base}/runs/{source}/branch"))
        .bearer_auth(&token);
    let branched = loopback::mutate(
        request.try_clone().unwrap(),
        "fork-one",
        None,
        StatusCode::OK,
    )
    .await?;
    assert_eq!(
        loopback::mutate(request, "fork-one", None, StatusCode::OK).await?,
        branched
    );
    loopback::mutate(
        client
            .post(format!("{base}/runs/{}/branch", first.id))
            .bearer_auth(&token),
        "fork-one",
        None,
        StatusCode::CONFLICT,
    )
    .await?;
    let branch = branched["task_id"].as_str().unwrap();
    assert_ne!(branch, first.task_id);
    stop.send(()).unwrap();
    server.await??;

    let (base, stop, server) = start(root.path()).await?;
    let path = format!("/tasks/{branch}");
    let draft = client
        .get(format!("{base}{path}"))
        .bearer_auth(&token)
        .send()
        .await?
        .error_for_status()?
        .json::<Value>()
        .await?;
    assert_eq!(draft["branch_draft"]["prompt"], "原始提问");
    assert_eq!(draft["branch_draft"]["attachments"], json!(["压力.txt"]));
    assert_eq!(draft["runs"].as_array().unwrap().len(), 1);
    loopback::mutate(
        client.post(format!("{base}/runs")).bearer_auth(&token),
        "wrong-task", Some(&json!({
            "task_id":first.task_id,"prompt":"不在分支中使用原附件","generic":true,"branch_attachments":true
        })),
        StatusCode::CONFLICT,
    ).await?;
    let body =
        json!({"task_id":branch,"prompt":"编辑后的提问","generic":true,"branch_attachments":true});
    let run = loopback::mutate(
        client.post(format!("{base}/runs")).bearer_auth(&token),
        "send-branch",
        Some(&body),
        StatusCode::ACCEPTED,
    )
    .await?;
    let done = wait_for(
        &client,
        &base,
        &format!("/runs/{}", run["id"].as_str().unwrap()),
        "status",
        "complete",
    )
    .await?;
    assert_eq!(done["attachments"], json!(["压力.txt"]));
    assert_eq!(done["reply"], "已核对原附件。");
    let original = fetch(&client, &base, &format!("/tasks/{}", first.task_id)).await?;
    assert_eq!(original["runs"].as_array().unwrap().len(), 3);
    assert!(
        fetch(&client, &base, &path)
            .await?
            .get("branch_draft")
            .is_none()
    );
    loopback::mutate(
        client.post(format!("{base}/runs")).bearer_auth(&token),
        "reuse-after-submit",
        Some(&body),
        StatusCode::CONFLICT,
    )
    .await?;
    stop.send(()).unwrap();
    server.await??;
    upstream.abort();
    Ok(())
}

#[tokio::test]
async fn workflow_history_is_opt_in_and_filters_before_paging() -> Result<()> {
    let root = tempfile::tempdir()?;
    let mut history = History::open(&History::path(root.path())?)?;
    history.prepare_edge()?;
    let turn = |workflow: Option<&str>, status: Value| -> Result<run::Turn> {
        Ok(serde_json::from_value(json!({
            "prompt":"验收记录", "model":"local", "workflow_id":workflow, "reply":"已记录",
            "activities":[], "attachments":[], "artifacts":[], "status":status
        }))?)
    };
    let (task, failed) = history.begin(
        None,
        turn(Some("acceptance"), json!({"Failed":"私有详情"}))?,
        &[],
    )?;
    history.edit_task(task, None, None, Some(true))?;
    for _ in 0..20 {
        history.begin(
            Some(task),
            turn(Some("acceptance"), json!("Complete"))?,
            &[],
        )?;
    }
    let mut retry = turn(Some("acceptance"), json!("Complete"))?;
    retry.retry_of = Some(failed.id);
    let (_, retry) = history.begin(Some(task), retry, &[])?;
    let mut alternative = turn(Some("acceptance"), json!("Complete"))?;
    alternative.retry_of = Some(retry.id);
    alternative.reply_version = Some(run::ReplyVersion::Alternative(retry.id));
    let (_, alternative) = history.begin(Some(task), alternative, &[])?;
    history.begin(
        Some(task),
        turn(Some("unrelated"), json!({"Failed":"其他工作流"}))?,
        &[],
    )?;
    history.begin(Some(task), turn(None, json!({"Failed":"旧记录"}))?, &[])?;
    let failed_id = history.edge_run_id(failed.id)?.unwrap();
    let retry_id = history.edge_run_id(retry.id)?.unwrap();
    let alternative_id = history.edge_run_id(alternative.id)?.unwrap();
    drop(history);

    let (base, stop, server) = start(root.path()).await?;
    let client = reqwest::Client::new();
    let (_, token) = pair(&client, &base, "工作流历史测试").await?;
    let request = |route: &str| client.get(format!("{base}{route}")).bearer_auth(&token);
    let path = "/workflows/acceptance/runs";
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["workflow_run_history"],
        false
    );
    assert_eq!(request(path).send().await?.status(), StatusCode::NOT_FOUND);

    let plugin = root.path().join("plugins/run-diagnostics");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("run-diagnostics.toml"),
        "version=1\nkind='run-diagnostics'\n",
    )?;
    mutate(
        &client,
        &base,
        "/plugins/reload",
        "history-enable",
        None,
        StatusCode::OK,
    )
    .await?;
    assert_eq!(
        loopback::fetch(request("/capabilities")).await?["workflow_run_history"],
        true
    );
    assert_eq!(
        client.get(format!("{base}{path}")).send().await?.status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        request(path).query(&[("before", 0)]).send().await?.status(),
        StatusCode::BAD_REQUEST
    );

    let first = loopback::fetch(request(path)).await?;
    let runs = first["runs"].as_array().unwrap();
    assert_eq!(first["workflow"], "acceptance");
    assert_eq!(runs.len(), 20);
    assert_eq!(runs[0]["run_id"], alternative_id);
    assert_eq!(runs[0]["retry"], false);
    assert_eq!(runs[0]["trigger"], "manual");
    assert!(runs[0]["started_at"].is_i64());
    assert!(runs[0]["duration_ms"].is_u64());
    assert_eq!(runs[1]["run_id"], retry_id);
    assert_eq!(runs[1]["retry"], true);
    assert_eq!(runs[1]["trigger"], "retry");
    let before = first["next_before"].as_i64().unwrap();
    let older = loopback::fetch(request(path).query(&[("before", before)])).await?;
    let runs = older["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 3);
    assert_eq!(runs[2]["run_id"], failed_id);
    assert!(older["next_before"].is_null());
    let failures = loopback::fetch(request(path).query(&[("failures_only", true)])).await?;
    assert_eq!(failures["runs"].as_array().map(|runs| runs.len()), Some(1));
    assert_eq!(failures["runs"][0]["run_id"], failed_id);
    assert_eq!(failures["runs"][0]["status"], "failed");
    assert_eq!(failures["runs"][0]["trigger"], "manual");
    assert!(failures["next_before"].is_null());
    let details = loopback::fetch(request(&format!("/runs/{failed_id}"))).await?;
    assert_eq!(details["id"], failed_id);
    assert_eq!(details["error"], "私有详情");
    assert_eq!(details["workflow_run_history"], true);

    plugins::set_plugin_enabled(&root.path().join("plugins"), "run-diagnostics", false)?;
    mutate(
        &client,
        &base,
        "/plugins/reload",
        "history-disable",
        None,
        StatusCode::OK,
    )
    .await?;
    assert_eq!(request(path).send().await?.status(), StatusCode::NOT_FOUND);
    assert!(
        loopback::fetch(request(&format!("/runs/{failed_id}")))
            .await?
            .get("workflow_run_history")
            .is_none()
    );
    stop.send(()).unwrap();
    server.await??;
    Ok(())
}

#[tokio::test]
async fn paired_skill_review_candidates_are_opt_in() -> Result<()> {
    let root = tempfile::tempdir()?;
    for (id, manifest) in [
        (
            "task-retrospective",
            include_str!("../../../../plugins/task-retrospective/plugin.toml"),
        ),
        (
            "eval-comparison",
            include_str!("../../../../plugins/eval-comparison/eval-comparison.toml"),
        ),
    ] {
        let directory = root.path().join("plugins").join(id);
        fs::create_dir_all(&directory)?;
        fs::write(
            directory.join(if id == "eval-comparison" {
                "eval-comparison.toml"
            } else {
                "plugin.toml"
            }),
            manifest,
        )?;
    }
    let (base, stop, server) = start(root.path()).await?;
    let client = reqwest::Client::new();
    let (_, token) = pair(&client, &base, "技能复盘测试").await?;
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["skill_review_candidates"],
        true
    );
    let candidates = loopback::fetch(
        client
            .get(format!("{base}/skill-review/candidates"))
            .bearer_auth(&token),
    )
    .await?;
    assert_eq!(candidates["candidates"], json!([]));
    assert!(candidates["next_before"].is_null());
    assert_eq!(
        client
            .get(format!("{base}/skill-review/candidates?before=0"))
            .bearer_auth(&token)
            .send()
            .await?
            .status(),
        StatusCode::BAD_REQUEST
    );
    stop.send(()).unwrap();
    server.await??;
    Ok(())
}

#[tokio::test]
async fn reflection_review_candidates_are_read_only_and_paginated() -> Result<()> {
    let root = tempfile::tempdir()?;
    let (task_id, run_id) = {
        let mut history = History::open(&History::path(root.path())?)?;
        history.prepare_edge()?;
        let failed: run::Turn = serde_json::from_value(json!({
            "prompt":"失败任务", "model":"local", "workflow":"writer", "workflow_id":"writer",
            "reply":"", "attachments":[], "activities":[], "artifacts":[],
            "status":{"Failed":"工具失败"}
        }))?;
        let failed = history.begin_edge(None, failed, &[], "reflection-failed", &[1; 32])?;
        let complete: run::Turn = serde_json::from_value(json!({
            "prompt":"完成任务", "model":"local", "workflow":"writer", "workflow_id":"writer",
            "reply":"完成", "attachments":[], "activities":[], "artifacts":[], "status":"Complete"
        }))?;
        history.begin_edge(
            Some(failed.task),
            complete,
            &[],
            "reflection-complete",
            &[2; 32],
        )?;
        (failed.task_id, failed.id)
    };
    let plugin = root.path().join("plugins/reflection-review");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("reflection-review.toml"),
        include_str!("../../../../plugins/reflection-review/reflection-review.toml"),
    )?;
    let (base, stop, server) = start(root.path()).await?;
    let client = reqwest::Client::new();
    let (_, token) = pair(&client, &base, "运行后改进测试").await?;
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["reflection_candidates"],
        true
    );
    let path = format!("{base}/reflection/candidates");
    let candidates = loopback::fetch(client.get(&path).bearer_auth(&token)).await?;
    assert_eq!(candidates["candidates"].as_array().map(Vec::len), Some(1));
    assert_eq!(candidates["candidates"][0]["run_id"], run_id);
    assert_eq!(candidates["candidates"][0]["workflow"], "writer");
    assert_eq!(candidates["candidates"][0]["successful_runs"], 1);
    assert_eq!(
        client
            .get(format!("{path}?before=0"))
            .bearer_auth(&token)
            .send()
            .await?
            .status(),
        StatusCode::BAD_REQUEST
    );
    client
        .patch(format!("{base}/tasks/{task_id}"))
        .bearer_auth(&token)
        .json(&json!({"archived":true}))
        .send()
        .await?
        .error_for_status()?;
    let archived = loopback::fetch(client.get(&path).bearer_auth(&token)).await?;
    assert_eq!(archived["candidates"], json!([]));
    plugins::set_plugin_enabled(&root.path().join("plugins"), "reflection-review", false)?;
    mutate(
        &client,
        &base,
        "/plugins/reload",
        "reflection-disable",
        None,
        StatusCode::OK,
    )
    .await?;
    assert_eq!(
        client.get(&path).bearer_auth(&token).send().await?.status(),
        StatusCode::NOT_FOUND
    );
    stop.send(()).unwrap();
    server.await??;
    Ok(())
}

#[tokio::test]
async fn runtime_metrics_plugin_returns_bounded_read_only_snapshot() -> Result<()> {
    let root = tempfile::tempdir()?;
    {
        let mut history = History::open(&History::path(root.path())?)?;
        history.prepare_edge()?;
        for (key, status) in [
            ("runtime-failed", json!({"Failed":"error"})),
            ("runtime-complete", json!("Complete")),
        ] {
            let turn: run::Turn = serde_json::from_value(json!({
                "prompt":key, "model":"local", "workflow_id":"metrics", "reply":"",
                "attachments":[], "activities":[], "artifacts":[], "status":status
            }))?;
            history.begin_edge(None, turn, &[], key, &[key.as_bytes()[0]; 32])?;
        }
    }
    let plugin = root.path().join("plugins/runtime-metrics");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("runtime-metrics.toml"),
        include_str!("../../../../plugins/runtime-metrics/runtime-metrics.toml"),
    )?;
    let (base, stop, server) = start(root.path()).await?;
    let client = reqwest::Client::new();
    let (_, token) = pair(&client, &base, "运行时指标测试").await?;
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["runtime_metrics"],
        true
    );
    let metrics = loopback::fetch(
        client
            .get(format!("{base}/runtime/metrics"))
            .bearer_auth(&token),
    )
    .await?;
    assert_eq!(metrics["runs"]["total"], 2);
    assert_eq!(metrics["runs"]["complete"], 1);
    assert_eq!(metrics["runs"]["failed"], 1);
    assert!(
        metrics["duration_ms"]["samples"]
            .as_i64()
            .unwrap_or_default()
            >= 2
    );
    assert!(metrics["providers"].is_object());
    stop.send(()).unwrap();
    server.await??;
    Ok(())
}

#[tokio::test]
async fn companion_monitor_exposes_sessions_events_and_derived_alerts() -> Result<()> {
    let root = tempfile::tempdir()?;
    let failed_id = {
        let mut history = History::open(&History::path(root.path())?)?;
        history.prepare_edge()?;
        let complete: run::Turn = serde_json::from_value(json!({
            "prompt":"完成会话", "model":"local", "workflow_id":"companion", "reply":"完成",
            "attachments":[], "activities":[], "artifacts":[], "status":"Complete"
        }))?;
        history.begin_edge(None, complete, &[], "companion-complete", &[1; 32])?;
        let failed: run::Turn = serde_json::from_value(json!({
            "prompt":"失败会话", "model":"local", "workflow_id":"companion", "reply":"",
            "attachments":[], "activities":[{"elapsed_ms":12,"kind":{"Tool":{
                "title":"读取文件", "ok":true, "preview":{"Text":"敏感正文"}
            }}}], "artifacts":[], "status":{"Failed":"上游错误"}
        }))?;
        history
            .begin_edge(None, failed, &[], "companion-failed", &[2; 32])?
            .id
    };
    let plugin = root.path().join("plugins/companion-monitor");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("companion-monitor.toml"),
        include_str!("../../../../plugins/companion-monitor/companion-monitor.toml"),
    )?;
    let (base, stop, server) = start(root.path()).await?;
    let client = reqwest::Client::new();
    let (_, token) = pair(&client, &base, "Companion 监控测试").await?;
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["companion_monitor"],
        true
    );
    let sessions = loopback::fetch(
        client
            .get(format!("{base}/companion/sessions"))
            .bearer_auth(&token),
    )
    .await?;
    assert_eq!(sessions["sessions"].as_array().map(Vec::len), Some(2));
    assert_eq!(sessions["sessions"][0]["id"], failed_id);
    assert_eq!(sessions["sessions"][0]["status"], "failed");
    let detail = loopback::fetch(
        client
            .get(format!("{base}/companion/sessions/{failed_id}"))
            .bearer_auth(&token),
    )
    .await?;
    assert_eq!(detail["status"], "failed");
    let events = loopback::fetch(
        client
            .get(format!("{base}/companion/sessions/{failed_id}/events"))
            .bearer_auth(&token),
    )
    .await?;
    assert_eq!(events["total"], 1);
    assert_eq!(events["events"][0]["type"], "tool_call");
    assert_eq!(events["events"][0]["preview_kind"], "text");
    assert!(events["events"][0].get("activity").is_none());
    let alerts = loopback::fetch(
        client
            .get(format!("{base}/companion/alerts"))
            .bearer_auth(&token),
    )
    .await?;
    assert_eq!(alerts["alerts"].as_array().map(Vec::len), Some(1));
    assert_eq!(alerts["alerts"][0]["session_id"], failed_id);
    assert_eq!(
        client
            .get(format!("{base}/companion/sessions?before=0"))
            .bearer_auth(&token)
            .send()
            .await?
            .status(),
        StatusCode::BAD_REQUEST
    );
    plugins::set_plugin_enabled(&root.path().join("plugins"), "companion-monitor", false)?;
    mutate(
        &client,
        &base,
        "/plugins/reload",
        "companion-disable",
        None,
        StatusCode::OK,
    )
    .await?;
    assert_eq!(
        client
            .get(format!("{base}/companion/sessions"))
            .bearer_auth(&token)
            .send()
            .await?
            .status(),
        StatusCode::NOT_FOUND
    );
    stop.send(()).unwrap();
    server.await??;
    Ok(())
}

#[test]
fn workflow_history_records_automation_sources_and_timing() -> Result<()> {
    let root = tempfile::tempdir()?;
    let mut history = History::open(&History::path(root.path())?)?;
    history.prepare_edge()?;
    let turn = |workflow: &str| -> Result<run::Turn> {
        Ok(serde_json::from_value(json!({
            "prompt":"来源测试", "model":"local", "workflow_id":workflow, "reply":"已完成",
            "activities":[], "attachments":[], "artifacts":[], "status":"Complete"
        }))?)
    };
    history.begin_edge(None, turn("source-test")?, &[], "webhook:invoice", &[1; 32])?;
    history.begin_edge(
        None,
        turn("source-test")?,
        &[],
        "workflow-inbox:file.txt",
        &[2; 32],
    )?;
    let page = history.workflow_runs("source-test", crate::store::WorkflowRunsQuery::default())?;
    assert_eq!(page.runs.len(), 2);
    assert_eq!(page.runs[0].trigger.as_deref(), Some("file_change"));
    assert_eq!(page.runs[1].trigger.as_deref(), Some("webhook"));
    assert!(page.runs.iter().all(|run| run.started_at.is_some()));
    assert!(page.runs.iter().all(|run| run.completed_at.is_some()));
    assert!(page.runs.iter().all(|run| run.duration_ms.is_some()));
    Ok(())
}

#[tokio::test]
async fn paired_conversation_outline_filters_saved_prompts_before_paging() -> Result<()> {
    let root = tempfile::tempdir()?;
    let plugin = root.path().join("plugins/conversation-navigation");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("conversation-navigation.toml"),
        "version=1\nkind='conversation-navigation'",
    )?;
    let mut history = History::open(&History::path(root.path())?)?;
    history.prepare_edge()?;
    let turn = |prompt: &str| -> Result<run::Turn> {
        Ok(serde_json::from_value(
            json!({"prompt":prompt,"model":"local","reply":"B+C",
            "attachments":[],"artifacts":[],"activities":[],"status":"Complete"}),
        )?)
    };
    let prompt = format!("{}A+B 的原始提问", "资料".repeat(130));
    let (task, oldest) = history.begin(None, turn(&prompt)?, &[])?;
    let (_, foreign) = history.begin(None, turn("A+B 另一个会话")?, &[])?;
    for index in 0..PAGE {
        history.begin(Some(task), turn(&format!("a+b 提问 {index}"))?, &[])?;
        history.begin(Some(task), turn("C 未匹配提问")?, &[])?;
    }
    let oldest = history
        .edge_run(&history.edge_run_id(oldest.id)?.unwrap())?
        .unwrap();
    let foreign_id = history.edge_run_id(foreign.id)?.unwrap();
    drop(history);
    let (base, stop, server) = start(root.path()).await?;
    let client = reqwest::Client::new();
    let (_, token) = pair(&client, &base, "会话导航测试").await?;
    let request = |path: &str| {
        client
            .get(format!("{base}/tasks/{}{path}", oldest.task_id))
            .bearer_auth(&token)
    };
    assert_eq!(
        loopback::fetch(request("")).await?["conversation_outline"],
        true
    );
    let first = loopback::fetch(request("/outline").query(&[("q", "A+B")])).await?;
    assert_eq!(first["turns"].as_array().unwrap().len(), PAGE as usize);
    let before = first["next_before"].as_str().unwrap();
    let second =
        loopback::fetch(request("/outline").query(&[("q", "A+B"), ("before", before)])).await?;
    let last = &second["turns"][0];
    assert_eq!(last["run_id"], oldest.id);
    assert!(last["preview"].as_str().unwrap().contains("A+B 的原始提问"));
    assert!(last.get("reply").is_none());
    assert!(second["next_before"].is_null());
    assert_eq!(
        loopback::fetch(request("/outline").query(&[("q", "B+C")])).await?["turns"],
        json!([])
    );
    assert_eq!(
        request("/outline")
            .query(&[("before", foreign_id)])
            .send()
            .await?
            .status(),
        StatusCode::NOT_FOUND
    );
    stop.send(()).unwrap();
    server.await??;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn paired_retry_reuses_saved_inputs_without_overwriting_the_failed_run() -> Result<()> {
    let root = tempfile::tempdir()?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.path().join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='fixture',tools=true}}]",
            listener.local_addr()?,
        ),
    )?;
    let recovered = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let model_recovered = recovered.clone();
    let upstream = Router::new().route("/v1/chat/completions", post(move |Json(body): Json<Value>| {
        let recovered = model_recovered.clone();
        async move {
            let messages = body["messages"].as_array().unwrap();
            let last = messages.last().unwrap();
            let choice = if last["content"] == "项目背景" {
                json!({"finish_reason":"stop","message":{"content":"设备编号是 K-19"}})
            } else if !recovered.load(Ordering::Relaxed) {
                json!({"finish_reason":"length","message":{"content":"未完成的答复"}})
            } else if last["role"] == "tool" {
                assert!(messages.iter().any(|msg| msg["content"] == "设备编号是 K-19"));
                assert!(last["content"].as_str().unwrap().contains("旧文件中的验收记录"));
                json!({"finish_reason":"stop","message":{"content":"已读取 K-19 的验收记录。"}})
            } else {
                assert!(last["content"].as_str().unwrap().starts_with("核对验收"));
                json!({"finish_reason":"tool_calls","message":{"tool_calls":[{
                    "id":"read","function":{"name":"read_attachment","arguments":"{\"index\":1}"}
                }]}})
            };
            Json(json!({"choices":[choice]}))
        }
    }));
    let upstream = tokio::spawn(axum::serve(listener, upstream).into_future());
    let client = reqwest::Client::new();
    let (base, stop, server) = start(root.path()).await?;
    let (_, phone) = pair(&client, &base, "任务重试手机").await?;
    let first = mutate(
        &client,
        &base,
        "/runs",
        "context",
        Some(&json!({"prompt":"项目背景","generic":true})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let first_path = format!("/runs/{}", first["id"].as_str().unwrap());
    wait_for(&client, &base, &first_path, "status", "complete").await?;
    let failed = mutate(
        &client,
        &base,
        "/runs",
        "initial",
        Some(&json!({
            "task_id":first["task_id"],"prompt":"核对验收","generic":true,
            "attachments":[{"name":"记录.txt","text":"旧文件中的验收记录"}]
        })),
        StatusCode::ACCEPTED,
    )
    .await?;
    let failed_path = format!("/runs/{}", failed["id"].as_str().unwrap());
    let failure = wait_for(&client, &base, &failed_path, "status", "failed").await?;
    assert_eq!(failure["retry_available"], true);
    stop.send(()).unwrap();
    server.await??;

    recovered.store(true, Ordering::Relaxed);
    let (base, stop, server) = start(root.path()).await?;
    let endpoint = format!("{base}{failed_path}/retry");
    let attempt = client.post(endpoint).bearer_auth(&phone);
    let retried = loopback::mutate(
        attempt.try_clone().unwrap(),
        "retry-from-phone",
        None,
        StatusCode::ACCEPTED,
    )
    .await?;
    assert_ne!(retried["id"], failed["id"]);
    assert_eq!(retried["task_id"], failed["task_id"]);
    let path = format!("/runs/{}", retried["id"].as_str().unwrap());
    let done = wait_for(&client, &base, &path, "status", "complete").await?;
    assert_eq!(done["reply"], "已读取 K-19 的验收记录。");
    assert_eq!(done["attachments"], json!(["记录.txt"]));
    assert_eq!(
        loopback::mutate(attempt, "retry-from-phone", None, StatusCode::OK).await?["id"],
        done["id"]
    );
    assert_eq!(
        fetch(&client, &base, &failed_path).await?["status"],
        "failed"
    );
    loopback::mutate(
        client
            .post(format!("{base}{path}/retry"))
            .bearer_auth(&phone),
        "completed",
        None,
        StatusCode::CONFLICT,
    )
    .await?;
    let task = format!("/tasks/{}", done["task_id"].as_str().unwrap());
    assert_eq!(
        fetch(&client, &base, &task).await?["runs"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    stop.send(()).unwrap();
    server.await??;
    upstream.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn inboxes_route_stable_attachments_and_deduplicate_across_restart() -> Result<()> {
    async fn latest(client: &reqwest::Client, base: &str, count: usize) -> Result<String> {
        tokio::time::timeout(Duration::from_secs(12), async {
            loop {
                let list = fetch(client, base, "/tasks").await?;
                let tasks = list["tasks"].as_array().unwrap();
                assert!(tasks.len() <= count);
                if tasks.len() == count {
                    let task = tasks[0]["id"].as_str().unwrap();
                    let detail = fetch(client, base, &format!("/tasks/{task}")).await?;
                    return Ok(format!(
                        "/runs/{}",
                        detail["runs"][0]["id"].as_str().unwrap()
                    ));
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await?
    }

    async fn inbox_report(
        client: &reqwest::Client,
        base: &str,
        id: &str,
        ready: impl Fn(&Value) -> bool,
    ) -> Result<Value> {
        let route = format!("/workflow-inboxes/{id}");
        tokio::time::timeout(Duration::from_secs(12), async {
            loop {
                let report = fetch(client, base, &route).await?;
                if ready(&report) {
                    return Ok(report);
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await?
    }

    let temporary = tempfile::tempdir()?;
    let root = temporary.path();
    let directory = root.join("incoming");
    let shipping = root.join("shipping");
    let conflict = root.join("conflict");
    fs::create_dir_all(directory.join("nested"))?;
    fs::create_dir(&shipping)?;
    fs::create_dir(&conflict)?;
    fs::write(directory.join(".hidden.txt"), "应跳过隐藏文件")?;
    fs::write(directory.join("nested/ignored.txt"), "应跳过子目录")?;
    #[cfg(unix)]
    std::os::unix::fs::symlink(directory.join(".hidden.txt"), directory.join("link.txt"))?;
    fs::write(directory.join("first.txt.part"), "入件 A")?;
    fs::write(directory.join("broken.TXT"), [255])?;
    fs::write(conflict.join("ignored.txt"), "配置冲突，须暂停接收")?;
    let install = |id: &str, directory: &Path, workflow: &str, model: &str| -> Result<()> {
        let plugin = root.join("plugins").join(id);
        fs::create_dir_all(&plugin)?;
        fs::write(
            plugin.join("workflow-inbox.toml"),
            include_str!("../../../../examples/workflow-inbox/workflow-inbox.toml")
                .replace("\"C:/Mocon/Inbox\"", &serde_json::to_string(directory)?)
                .replace(
                    "# workflow = \"deep-analysis\"",
                    &format!("workflow = '{workflow}'"),
                )
                .replace("# model = \"local\"", &format!("model = '{model}'")),
        )?;
        Ok(())
    };
    install("workflow-inbox", &directory, "intake", "local")?;
    install("shipping-inbox", &shipping, "shipping", "shipping")?;
    install("conflict-intake", &conflict, "intake", "local")?;
    install(
        "conflict-shipping",
        &conflict.join("."),
        "shipping",
        "shipping",
    )?;
    for (id, instruction) in [
        ("intake", "整理收件箱正文。"),
        ("shipping", "核对运单附件。"),
    ] {
        let plugin = root.join("plugins").join(id);
        fs::create_dir_all(&plugin)?;
        fs::write(
            plugin.join("plugin.toml"),
            format!(
                "version=1\ntitle='{id}'\ndescription='整理来件'\ninstructions='{instruction}'\n"
            ),
        )?;
    }
    let installed = plugins::load(&root.join("plugins"));
    assert_eq!(installed.workflow_inboxes.len(), 2);
    assert_eq!(installed.errors.len(), 1);
    assert!(installed.errors[0].contains("收件目录有多份清单"));
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='fixture',tools=true}}]\nshipping=[{{provider='local',model='shipping-fixture',tools=true}}]",
            listener.local_addr()?,
        ),
    )?;
    let router = Router::new().route(
        "/v1/chat/completions",
        post(|Json(body): Json<Value>| async move {
            let last = body["messages"].as_array().unwrap().last().unwrap();
            if last["role"] == "tool" {
                let content = last["content"].as_str().unwrap();
                let label = ["入件 A", "入件 B", "入件 A 新版"]
                    .into_iter()
                    .rev()
                    .find(|label| content.contains(*label))
                    .unwrap();
                return Json(
                    json!({"choices":[{"finish_reason":"stop","message":{"content":label}}]}),
                );
            }
            let instruction = if body["model"] == "shipping-fixture" {
                "核对运单附件"
            } else {
                "整理收件箱正文"
            };
            assert!(
                body["messages"][0]["content"]
                    .as_str()
                    .unwrap()
                    .contains(instruction)
            );
            Json(
                json!({"choices":[{"finish_reason":"tool_calls","message":{"tool_calls":[{
                    "id":"open","function":{"name":"read_attachment","arguments":"{\"index\":1}"}
                }]}}]}),
            )
        }),
    );
    let upstream = tokio::spawn(axum::serve(listener, router).into_future());
    let client = reqwest::Client::new();
    let (base, stop, server) = start(root).await?;
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["workflow_inbox"],
        true
    );
    assert_eq!(fetch(&client, &base, "/tasks").await?["tasks"], json!([]));
    let missing = client
        .get(format!("{base}/workflow-inboxes/conflict-intake"))
        .bearer_auth(KEY);
    assert_eq!(missing.send().await?.status(), StatusCode::NOT_FOUND);
    let private = client.get(format!("{base}/workflow-inboxes/workflow-inbox"));
    assert_eq!(
        private.try_clone().unwrap().send().await?.status(),
        StatusCode::UNAUTHORIZED
    );
    let (_, device) = pair(&client, &base, "收件箱诊断权限测试").await?;
    assert_eq!(
        private.bearer_auth(&device).send().await?.status(),
        StatusCode::FORBIDDEN
    );
    let history_route = "/workflow-inboxes/workflow-inbox/runs";
    let private = client.get(format!("{base}{history_route}"));
    assert_eq!(
        private.try_clone().unwrap().send().await?.status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        private.bearer_auth(&device).send().await?.status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        fetch(&client, &base, history_route).await?["runs"],
        json!([])
    );
    fs::rename(
        directory.join("first.txt.part"),
        directory.join("first.txt"),
    )?;
    let first = latest(&client, &base, 1).await?;
    let done = wait_for(&client, &base, &first, "status", "complete").await?;
    assert_eq!(done["workflow"], "intake");
    assert_eq!(done["attachments"], json!(["first.txt"]));
    assert_eq!(done["reply"], "入件 A");
    let report = inbox_report(&client, &base, "workflow-inbox", |value| {
        value["imported"] == 1
    })
    .await?;
    assert_eq!(report["waiting"], 0);
    assert_eq!(report["failed"], 1);
    assert_eq!(report["failures"][0]["name"], "broken.TXT");
    assert_eq!(report["failures"][0]["retrying"], false);
    assert!(
        report["failures"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("文本附件须为 UTF-8")
    );

    fs::write(shipping.join("first.txt"), "入件 A")?;
    let shipped = latest(&client, &base, 2).await?;
    let done = wait_for(&client, &base, &shipped, "status", "complete").await?;
    assert_eq!(done["workflow"], "shipping");
    assert_eq!(done["model"], "shipping");
    assert_eq!(done["attachments"], json!(["first.txt"]));
    assert_eq!(done["reply"], "入件 A");
    let report = inbox_report(&client, &base, "shipping-inbox", |value| {
        value["imported"] == 1
    })
    .await?;
    assert_eq!(report["failed"], 0);
    assert_eq!(report["failures"], json!([]));

    fs::write(directory.join("broken.TXT"), "入件 B")?;
    let second = latest(&client, &base, 3).await?;
    assert_eq!(
        wait_for(&client, &base, &second, "status", "complete").await?["reply"],
        "入件 B"
    );
    let repaired = inbox_report(&client, &base, "workflow-inbox", |value| {
        value["imported"] == 2
    })
    .await?;
    assert_eq!(repaired["failed"], 0);
    assert_eq!(repaired["failures"], json!([]));

    let original = fetch(&client, &base, history_route).await?;
    assert_eq!(original["runs"].as_array().unwrap().len(), 2);
    assert_eq!(
        original["runs"][0]["run_id"],
        second.trim_start_matches("/runs/")
    );
    assert_eq!(original["runs"][0]["name"], "broken.TXT");
    assert_eq!(
        original["runs"][1]["run_id"],
        first.trim_start_matches("/runs/")
    );
    assert_eq!(original["runs"][1]["name"], "first.txt");
    assert_eq!(original["runs"][1]["status"], "complete");
    assert!(original["runs"][1]["accepted_at"].is_i64());
    assert!(original["next_before"].is_null());
    let other = fetch(&client, &base, "/workflow-inboxes/shipping-inbox/runs").await?;
    assert_eq!(other["runs"].as_array().unwrap().len(), 1);
    assert_eq!(
        other["runs"][0]["run_id"],
        shipped.trim_start_matches("/runs/")
    );
    assert_eq!(other["runs"][0]["name"], "first.txt");

    let moved = root.join("incoming-offline");
    fs::rename(&directory, &moved)?;
    inbox_report(&client, &base, "workflow-inbox", |value| {
        value["state"] == "unavailable"
    })
    .await?;
    assert_eq!(fetch(&client, &base, history_route).await?, original);
    fs::rename(moved, &directory)?;
    stop.send(()).unwrap();
    server.await??;

    let cursor: i64 = {
        let db = rusqlite::Connection::open(History::path(root)?)?;
        let first_run = first.trim_start_matches("/runs/");
        assert_eq!(
            db.execute(
                "UPDATE edge_actions SET key = 'workflow-inbox:' || substr(key, -64)
             WHERE run = ? AND key LIKE 'workflow-inbox:%:%'",
                [first_run],
            )?,
            1
        );
        db.query_row(
            "SELECT turn FROM edge_runs WHERE id = ?",
            [second.trim_start_matches("/runs/")],
            |row| row.get(0),
        )?
    };

    let (base, stop, server) = start(root).await?;
    inbox_report(&client, &base, "workflow-inbox", |value| {
        value["imported"] == 2
    })
    .await?;
    assert_eq!(fetch(&client, &base, history_route).await?, original);
    let older = fetch(&client, &base, &format!("{history_route}?before={cursor}")).await?;
    assert_eq!(older["runs"], json!([original["runs"][1]]));
    fs::rename(directory.join("broken.TXT"), root.join("processed.txt"))?;
    assert_eq!(fetch(&client, &base, history_route).await?, original);
    assert_eq!(
        wait_for(&client, &base, &second, "status", "complete").await?["reply"],
        "入件 B"
    );
    assert_eq!(fetch(&client, &base, &first).await?["reply"], "入件 A");
    assert_eq!(
        fetch(&client, &base, &shipped).await?["workflow"],
        "shipping"
    );
    assert_eq!(fs::read_to_string(directory.join("first.txt"))?, "入件 A");

    fs::write(directory.join("first.txt"), "入件 A 新版")?;
    let third = latest(&client, &base, 4).await?;
    assert_eq!(
        wait_for(&client, &base, &third, "status", "complete").await?["reply"],
        "入件 A 新版"
    );
    stop.send(()).unwrap();
    server.await??;
    upstream.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn excel_edit_uploads_and_reopens_the_verified_copy_without_a_model() -> Result<()> {
    use std::io::{Cursor, Read};

    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let plugin = root.join("plugins/excel-edit");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("plugin.toml"),
        include_str!("../../../../plugins/excel-edit/plugin.toml"),
    )?;
    let source = plugins::workbook::build(
        r#"[{"name":"库存","headers":["条目","状态"],"rows":[["一","原值"]]},{"name":"历史","headers":["条目","状态"],"rows":[["一","原值"]]},{"name":"保留","headers":["内容"],"rows":[["未改"]]}]"#,
    )?;
    let client = reqwest::Client::new();
    let (base, stop, server) = start(root).await?;
    let upload: Value = client
        .post(format!("{base}/uploads?name=stock.xlsx"))
        .bearer_auth(KEY)
        .body(source.clone())
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(upload["preview"], true);
    let attachments = json!([{"upload_id":upload["upload_id"]}]);
    for (key, prompt) in [
        (
            "wrong-sheet",
            "把「库存」工作表的 B1 改为 42；把「缺货」工作表的 B1 改为 7",
        ),
        (
            "duplicate-cell",
            "把「库存」工作表的 b1:c2 填为 42，清空 C2",
        ),
    ] {
        mutate(
            &client,
            &base,
            "/runs",
            key,
            Some(&json!({
            "prompt":prompt, "attachments":attachments
            })),
            StatusCode::BAD_REQUEST,
        )
        .await?;
    }
    let prompt = "请把「库存」工作表的 b1 改为「=1+1 & _x0041_，备注；保留」，C5:C6 填为 42，D5:D6 填入 FALSE；把「历史」工作表的 B2 改为「00017」，清空 ZZ200:ZZ201。";
    let request = json!({"prompt":prompt,"attachments":attachments});
    let run = mutate(
        &client,
        &base,
        "/runs",
        "excel-edit",
        Some(&request),
        StatusCode::ACCEPTED,
    )
    .await?;
    assert_eq!(run["status"], "complete");
    assert_eq!(run["artifacts"][0]["document"], "xlsx");
    assert!(
        run["reply"]
            .as_str()
            .unwrap()
            .contains("回读核对 8 个单元格")
    );
    let route = format!("/runs/{}/artifacts/1", run["id"].as_str().unwrap());
    let continuation = "在上一版上继续修改：把「库存」工作表的 C5 改为 77";
    for (key, request, reason) in [
        (
            "continue-without-task",
            json!({"prompt":continuation}),
            "请打开交付了上一版",
        ),
        (
            "continue-with-attachment",
            json!({"task_id":run["task_id"],"prompt":continuation,"attachments":attachments}),
            "请移除本轮新增的附件",
        ),
    ] {
        let error = mutate(
            &client,
            &base,
            "/runs",
            key,
            Some(&request),
            StatusCode::BAD_REQUEST,
        )
        .await?;
        assert!(error["error"].as_str().unwrap().contains(reason), "{error}");
    }
    let (_, phone) = pair(&client, &base, "复核手机").await?;
    let submit = || {
        client
            .post(format!("{base}/runs"))
            .bearer_auth(&phone)
            .header("Idempotency-Key", "continue-excel")
            .json(&json!({"task_id":run["task_id"],"prompt":continuation}))
    };
    let continued: Value = submit().send().await?.error_for_status()?.json().await?;
    assert_eq!(continued["task_id"], run["task_id"]);
    assert_eq!(continued["prompt"], continuation);
    assert_eq!(continued["workflow"], "excel-edit");
    assert_eq!(continued["status"], "complete");
    assert_eq!(continued["model"], "");
    let replay: Value = submit().send().await?.error_for_status()?.json().await?;
    assert_eq!(replay["id"], continued["id"]);
    let latest_route = format!("/runs/{}/artifacts/1", continued["id"].as_str().unwrap());
    stop.send(()).unwrap();
    server.await??;
    fs::rename(plugin, root.join("disabled-excel-edit"))?;
    let (base, stop, server) = start(root).await?;
    let edited = client
        .get(format!("{base}{route}"))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    fn part(bytes: &[u8], name: &str) -> Result<String> {
        let mut contents = String::new();
        zip::ZipArchive::new(Cursor::new(bytes))?
            .by_name(name)?
            .read_to_string(&mut contents)?;
        Ok(contents)
    }
    let stock = part(&edited, "xl/worksheets/sheet1.xml")?;
    assert!(stock.contains(
        r#"<c r="B1" s="1" t="inlineStr"><is><t xml:space="preserve">=1+1 &amp; _x005F_x0041_，备注；保留</t></is></c>"#
    ));
    assert!(
        stock.contains(r#"<row r="5"><c r="C5"><v>42</v></c><c r="D5" t="b"><v>0</v></c></row>"#)
    );
    assert!(
        stock.contains(r#"<row r="6"><c r="C6"><v>42</v></c><c r="D6" t="b"><v>0</v></c></row>"#)
    );
    let history = part(&edited, "xl/worksheets/sheet2.xml")?;
    assert!(
        history
            .contains(r#"<c r="B2" t="inlineStr"><is><t xml:space="preserve">00017</t></is></c>"#)
    );
    assert!(!history.contains("ZZ200"));
    let latest = client
        .get(format!("{base}{latest_route}"))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    let latest_stock = part(&latest, "xl/worksheets/sheet1.xml")?;
    assert_eq!(
        latest_stock,
        stock.replace("<c r=\"C5\"><v>42</v></c>", "<c r=\"C5\"><v>77</v></c>")
    );
    assert_eq!(part(&latest, "xl/worksheets/sheet2.xml")?, history);
    for name in ["xl/styles.xml", "xl/worksheets/sheet3.xml"] {
        assert_eq!(part(&edited, name)?, part(&source, name)?);
    }
    let preview = fetch(&client, &base, &format!("{route}?text=true")).await?;
    let preview = preview["text"].as_str().unwrap();
    assert!(preview.contains("「库存」的 B1") && preview.contains("「历史」的 ZZ200:ZZ201 → 空白"));
    let legacy: plugins::office::template::Edit = serde_json::from_value(json!({
        "attachment":1, "excel_cell":{"sheet":"库存","address":"B2","value":{"number":"7"}}
    }))?;
    let source = run::Document::new(run::DocumentFormat::Xlsx, source)?;
    let old_copy = legacy.build(&source, run::DocumentFormat::Xlsx)?;
    assert!(
        part(&old_copy.bytes, "xl/worksheets/sheet1.xml")?.contains(r#"<c r="B2"><v>7</v></c>"#)
    );
    stop.send(()).unwrap();
    server.await??;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn word_replacement_routes_from_the_uploaded_original_without_a_model() -> Result<()> {
    use std::io::{Cursor, Read};

    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let plugin = root.join("plugins/word-replace");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("plugin.toml"),
        include_str!("../../../../plugins/word-replace/plugin.toml"),
    )?;
    let source = plugins::word_report::build("初稿\n\n初稿\n\n部门待定", |_| {
        anyhow::bail!("没有图片")
    })?;
    let (base, stop, server) = start(root).await?;
    let client = reqwest::Client::new();
    let upload: Value = client
        .post(format!("{base}/uploads?name=revision.docx"))
        .bearer_auth(KEY)
        .body(source.clone())
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(upload["preview"], true);
    let other: Value = client
        .post(format!("{base}/uploads?name=other.docx"))
        .bearer_auth(KEY)
        .body(source)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let attachments = json!([{"upload_id":upload["upload_id"]}]);
    let prompt = "把所有「初稿」改为「终稿」；把「部门待定」改为「质量组」";
    let multiple = mutate(
        &client,
        &base,
        "/runs",
        "word-with-two-originals",
        Some(&json!({"prompt":prompt,"attachments":[
            {"upload_id":upload["upload_id"]},{"upload_id":other["upload_id"]}
        ]})),
        StatusCode::BAD_REQUEST,
    )
    .await?;
    assert_eq!(multiple["error"], "请只保留一份可读取的 .docx 原件");
    for (key, request, status) in [
        (
            "explicit-needs-original",
            json!({"prompt":format!("Word 替换：{prompt}")}),
            StatusCode::BAD_REQUEST,
        ),
        (
            "generic-keeps-model-route",
            json!({"generic":true,"prompt":prompt,"attachments":attachments}),
            StatusCode::CONFLICT,
        ),
        (
            "ambiguous-match",
            json!({"prompt":"把「初稿」改为「终稿」","attachments":attachments}),
            StatusCode::BAD_REQUEST,
        ),
    ] {
        mutate(&client, &base, "/runs", key, Some(&request), status).await?;
    }
    let request = json!({"prompt":prompt,"attachments":attachments});
    let run = mutate(
        &client,
        &base,
        "/runs",
        "auto-word-edit",
        Some(&request),
        StatusCode::ACCEPTED,
    )
    .await?;
    assert_eq!(run["status"], "complete");
    assert_eq!(run["workflow"], "word-replace");
    let edited = client
        .get(format!(
            "{base}/runs/{}/artifacts/1",
            run["id"].as_str().unwrap()
        ))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    let mut body = String::new();
    zip::ZipArchive::new(Cursor::new(edited))?
        .by_name("word/document.xml")?
        .read_to_string(&mut body)?;
    assert_eq!(body.matches("终稿").count(), 2);
    assert!(body.contains("质量组") && !body.contains("初稿") && !body.contains("部门待定"));
    stop.send(()).unwrap();
    server.await??;
    Ok(())
}

const WORD_TEMPLATE_STYLE: &str = "<keep>{{客户}}</keep>";

fn word_template_fixture() -> Result<Vec<u8>> {
    use std::io::{Cursor, Write};

    const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    const MAIN: &str = concat!(
        "<w:body><w:p><w:r><w:t>已验收 {{客</w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>户}} / {{日期}}</w:t></w:r></w:p>",
        "<w:tbl><w:tr><w:tc><w:p><w:r><w:t xml:space=\"default\">{{空格}}</w:t></w:r></w:p></w:tc></w:tr></w:tbl>",
        "<w:p><w:r><w:t>{{跨</w:t><w:tab/><w:t>段}}</w:t><w:instrText>{{指令}}</w:instrText></w:r>",
        "<w:del><w:r><w:delText>{{删除}}</w:delText></w:r></w:del></w:p></w:body>",
    );
    const TYPES: &str = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/word/branding/head.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"/></Types>"#;
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (path, root, contents) in [
        ("word/document.xml", "document", MAIN),
        (
            "word/branding/head.xml",
            "hdr",
            "<w:p><w:r><w:t>页眉 {{客户}}</w:t></w:r></w:p>",
        ),
        (
            "word/footer1.xml",
            "ftr",
            "<w:p><w:r><w:t>页脚 &#123;{日期}}</w:t></w:r></w:p>",
        ),
        (
            "word/footnotes.xml",
            "footnotes",
            "<w:footnote w:id=\"1\"><w:p><w:r><w:t>脚注 {{客户}}</w:t></w:r></w:p></w:footnote>",
        ),
        ("word/styles.xml", "", WORD_TEMPLATE_STYLE),
        ("[Content_Types].xml", "", TYPES),
    ] {
        zip.start_file(path, zip::write::SimpleFileOptions::default())?;
        if root.is_empty() {
            zip.write_all(contents.as_bytes())?;
        } else {
            write!(zip, r#"<w:{root} xmlns:w="{W}">{contents}</w:{root}>"#)?;
        }
    }
    Ok(zip.finish()?.into_inner())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn word_template_fills_from_the_uploaded_original_without_a_model() -> Result<()> {
    use std::io::{Cursor, Read};

    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let plugin = root.join("plugins/word-replace");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("plugin.toml"),
        include_str!("../../../../plugins/word-replace/plugin.toml"),
    )?;
    for (id, manifest) in [
        (
            "software",
            include_str!("../../../../plugins/software/plugin.toml"),
        ),
        ("lut", include_str!("../../../../plugins/lut/plugin.toml")),
    ] {
        let plugin = root.join("plugins").join(id);
        fs::create_dir_all(&plugin)?;
        fs::write(plugin.join("plugin.toml"), manifest)?;
    }
    let original = word_template_fixture()?;
    let (base, stop, server) = start(root).await?;
    let client = reqwest::Client::new();
    let upload: Value = client
        .post(format!("{base}/uploads?name=template.docx"))
        .bearer_auth(KEY)
        .body(original)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(upload["preview"], true);
    let attachments = json!([{"upload_id":upload["upload_id"]}]);
    let prompt =
        "请填写 Word 模板：把「客户」填为「青墨，& <零件>」；将「空格」填入「  留空格  」。";
    let advise = |request: Value| {
        loopback::fetch(
            client
                .post(format!("{base}/workflow-recommendation"))
                .bearer_auth(KEY)
                .json(&request),
        )
    };
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["workflow_recommendation"],
        true
    );
    let tasks = fetch(&client, &base, "/tasks").await?;
    for (prompt, attachments, status, workflow, message) in [
        (
            prompt,
            json!([]),
            "clarify",
            Some("word-replace"),
            ".docx 原件",
        ),
        (
            prompt,
            attachments.clone(),
            "workflow",
            Some("word-replace"),
            "",
        ),
        (
            "JavaScript 小程序：汇总费用",
            json!([]),
            "workflow",
            Some("software"),
            "",
        ),
        ("生成暖调 LUT", json!([]), "workflow", Some("lut"), ""),
        (
            "剪辑视频「演示.mp4」从 0 秒到 5 秒",
            json!([]),
            "clarify",
            None,
            LOCAL_VIDEO_REQUIRED,
        ),
        (
            "在上一版上：修改日期",
            json!([]),
            "clarify",
            None,
            "请打开交付了上一版",
        ),
        ("它呢？", json!([]), "uncertain", None, ""),
    ] {
        let choice = advise(json!({"prompt":prompt,"attachments":attachments})).await?;
        assert_eq!(choice["status"], status, "{prompt}: {choice}");
        assert_eq!(choice["workflow"].as_str(), workflow);
        assert!(
            choice["message"]
                .as_str()
                .unwrap_or_default()
                .contains(message)
        );
    }
    let install = advise(json!({"prompt":"生成 DOCX：验收计划"})).await?;
    assert_eq!(install["market_suggestion"]["id"], "word-report");
    assert_eq!(fetch(&client, &base, "/tasks").await?, tasks);
    for (key, request, reason) in [
        (
            "template-needs-original",
            json!({"prompt":prompt}),
            ".docx 原件",
        ),
        (
            "template-missing-field",
            json!({"prompt":"填写 Word 模板：把「客户」填为「青墨」；把「未知」填为「拒绝写入」","attachments":attachments}),
            "找不到字段",
        ),
        (
            "template-duplicate-field",
            json!({"prompt":"填写 Word 模板：把「客户」填为「青墨」；把「客户」填为「青竹」","attachments":attachments}),
            "重复指定",
        ),
        (
            "template-trailing-text",
            json!({"prompt":"填写 Word 模板：把「客户」填为「青墨」并发送邮件","attachments":attachments}),
            "第 1 项",
        ),
    ] {
        let error = mutate(
            &client,
            &base,
            "/runs",
            key,
            Some(&request),
            StatusCode::BAD_REQUEST,
        )
        .await?;
        assert!(error["error"].as_str().unwrap().contains(reason), "{error}");
    }
    let request = json!({"prompt":prompt,"attachments":attachments});
    let saved = mutate(
        &client,
        &base,
        "/runs",
        "native-word-template",
        Some(&request),
        StatusCode::ACCEPTED,
    )
    .await?;
    assert_eq!(saved["status"], "complete");
    assert_eq!(saved["workflow"], "word-replace");
    assert_eq!(saved["model"], "");
    assert_eq!(saved["artifacts"][0]["name"], "mocon-filled.docx");
    assert!(saved["reply"].as_str().unwrap().contains("核对 4 处占位符"));
    let replay = client
        .post(format!("{base}/runs"))
        .bearer_auth(KEY)
        .header("Idempotency-Key", "native-word-template")
        .json(&request)
        .send()
        .await?
        .error_for_status()?
        .json::<Value>()
        .await?;
    assert_eq!(replay["id"], saved["id"]);
    let continuation = json!({"task_id":saved["task_id"],"prompt":"在上一版上：填写 Word 模板：把「日期」填为「12 月 6 日」"});
    let choice = advise(continuation.clone()).await?;
    assert_eq!(
        choice,
        json!({"status":"workflow", "workflow":"word-replace"})
    );
    let mut extra = continuation.clone();
    extra["attachments"] = json!([{"name":"备注.txt","text":"本轮新资料"}]);
    assert_eq!(
        advise(extra).await?,
        json!({"status":"clarify", "message":office::CONTINUATION_ATTACHMENTS})
    );
    let task_path = format!("/tasks/{}", saved["task_id"].as_str().unwrap());
    assert_eq!(
        fetch(&client, &base, &task_path).await?["runs"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let mut continuation = continuation;
    continuation["workflow"] = choice["workflow"].clone();
    let continued = mutate(
        &client,
        &base,
        "/runs",
        "continue-template",
        Some(&continuation),
        StatusCode::ACCEPTED,
    )
    .await?;
    assert_eq!(continued["task_id"], saved["task_id"]);
    assert_eq!(continued["model"], "");
    assert_eq!(continued["status"], "complete");
    stop.send(()).unwrap();
    server.await??;
    fs::rename(plugin, root.join("disabled-word-replace"))?;

    let (base, stop, server) = start(root).await?;
    for (run, date) in [(&saved, "{{日期}}"), (&continued, "12 月 6 日")] {
        let id = run["id"].as_str().unwrap();
        let bytes = client
            .get(format!("{base}/runs/{id}/artifacts/1"))
            .bearer_auth(KEY)
            .send()
            .await?
            .error_for_status()?
            .bytes()
            .await?;
        let mut package = zip::ZipArchive::new(Cursor::new(bytes))?;
        let mut part = |name| -> Result<String> {
            let mut xml = String::new();
            package.by_name(name)?.read_to_string(&mut xml)?;
            Ok(xml)
        };
        let xml = part("word/document.xml")?;
        assert!(xml.contains("青墨，&amp; &lt;零件&gt;") && xml.contains("<w:b/>"));
        assert!(xml.contains(date));
        assert!(xml.contains(r#"<w:t xml:space="preserve">  留空格  </w:t>"#));
        assert!(part("word/branding/head.xml")?.contains("页眉 青墨，&amp; &lt;零件&gt;"));
        assert!(part("word/footnotes.xml")?.contains("脚注 青墨，&amp; &lt;零件&gt;"));
        assert!(
            part("word/footer1.xml")?.contains(&format!("页脚 {}", date.replace("{{", "&#123;{")))
        );
        assert_eq!(part("word/styles.xml")?, WORD_TEMPLATE_STYLE);
    }
    stop.send(()).unwrap();
    server.await??;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn word_report_fills_template_stories_and_reopens_the_original() -> Result<()> {
    use std::io::{Cursor, Read};

    let original = word_template_fixture()?;
    let document = run::Document::new(run::DocumentFormat::Docx, original.clone())?;
    let attachment =
        Attachment::from_document("验收模板.docx".into(), document, Some("验收模板".into()))?;

    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let plugin = root.join("plugins/word-report");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("plugin.toml"),
        include_str!("../../../../plugins/word-report/plugin.toml"),
    )?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='word-template-fixture',tools=true}}]",
            listener.local_addr()?,
        ),
    )?;
    let provider = Router::new().route("/v1/chat/completions", post(|Json(body): Json<Value>| async move {
        const TOOL: &str = "fill_docx_template";
        let tool = body["tools"].as_array().unwrap().iter().find(|tool| tool["function"]["name"] == TOOL).unwrap();
        assert!(tool["function"]["parameters"]["properties"].get("order").is_none());
        let last = body["messages"].as_array().unwrap().last().unwrap();
        let call = |id, args: Value| json!({"finish_reason":"tool_calls","message":{"tool_calls":[{
            "id":id,"function":{"name":TOOL,"arguments":args.to_string()}
        }]}});
        let save = |id| call(id, json!({"attachment":1,"name":"验收确认.docx",
            "fields":{"客户":"青墨 & <零件>","日期":"12 月 5 日","空格":"  保留 {{日期}} "}}));
        Json(json!({"choices":[match last["tool_call_id"].as_str() {
            None => call("inspect", json!({"attachment":1})),
            Some("inspect") => {
                let result: Value = serde_json::from_str(last["content"].as_str().unwrap()).unwrap();
                assert_eq!(result["fields"], json!({"客户":3,"日期":2,"空格":1}));
                call("missing", json!({"attachment":1,"name":"验收确认.docx","fields":{"未知":"拒绝写入"}}))
            }
            Some("missing") => {
                assert!(last["content"].as_str().unwrap().contains("找不到字段"));
                save("save")
            }
            Some("save") => save("same"),
            Some("same") => {
                assert!(last["content"].as_str().unwrap().contains("已保存相同内容"));
                json!({"finish_reason":"stop","message":{"content":"已生成验收确认。"}})
            }
            _ => unreachable!(),
        }]}))
    }));
    let mock = tokio::spawn(axum::serve(listener, provider).into_future());
    let mut host = Host::open(root.to_owned())?;
    let run = Run {
        gateway: host
            .gateway()
            .map_err(|error| anyhow::anyhow!(error.message))?
            .clone(),
        model: "local".into(),
        prompt: "填写验收模板".into(),
        context: Default::default(),
        workflow: host
            .workflows
            .iter()
            .find(|workflow| workflow.id == "word-report")
            .cloned(),
        attachments: vec![attachment],
        history_path: None,
    };
    let saved = host
        .begin_run(
            None,
            run,
            None,
            run::RunOptions::default(),
            "word-fill",
            b"word-template",
        )
        .map_err(|error| anyhow::anyhow!(error.message))?;
    let (base, stop, server) = loopback::start_host(host, KEY).await?;
    let client = reqwest::Client::new();
    let route = format!("/runs/{}", saved.id);
    let done = wait_for(&client, &base, &route, "status", "complete").await?;
    assert_eq!(done["artifacts"].as_array().unwrap().len(), 1);
    assert_eq!(done["artifacts"][0]["document"], "docx");
    let summary = fetch(&client, &base, &format!("{route}/artifacts/1?text=true")).await?;
    assert!(summary["text"].as_str().unwrap().contains("青墨 & <零件>"));
    stop.send(()).unwrap();
    server.await??;
    fs::rename(plugin, root.join("disabled-word-report"))?;

    let (base, stop, server) = start(root).await?;
    let bytes = client
        .get(format!("{base}{route}/artifacts/1"))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    let mut package = zip::ZipArchive::new(Cursor::new(bytes))?;
    let mut part = |name| -> Result<String> {
        let mut xml = String::new();
        package.by_name(name)?.read_to_string(&mut xml)?;
        Ok(xml)
    };
    let xml = part("word/document.xml")?;
    assert!(xml.contains("已验收 青墨 &amp; &lt;零件&gt;") && xml.contains("<w:b/>"));
    assert!(xml.contains(r#"<w:t xml:space="preserve">  保留 {{日期}} </w:t>"#));
    assert!(
        xml.contains("{{跨</w:t><w:tab/><w:t>段}}")
            && xml.contains("{{指令}}")
            && xml.contains("{{删除}}")
    );
    assert!(part("word/branding/head.xml")?.contains("页眉 青墨 &amp; &lt;零件&gt;"));
    assert!(part("word/footer1.xml")?.contains("页脚 12 月 5 日"));
    assert!(part("word/footnotes.xml")?.contains("脚注 青墨 &amp; &lt;零件&gt;"));
    assert_eq!(part("word/styles.xml")?, WORD_TEMPLATE_STYLE);
    stop.send(()).unwrap();
    server.await??;
    let host = Host::open(root.to_owned())?;
    assert_eq!(
        host.history.document(saved.record.id, 0)?.bytes.as_ref(),
        original
    );
    mock.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn presentation_fills_and_reorders_the_saved_template() -> Result<()> {
    use std::io::{Cursor, Read, Write};

    const SLIDE: &str = r#"<p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:d="http://schemas.openxmlformats.org/drawingml/2006/main">
      <p:cSld name="{{客户}}"><p:spTree><p:sp><p:txBody><d:p>
      <d:r><d:rPr b="1"/><d:t>客户 &amp; 前缀 {{客</d:t></d:r><d:r><d:rPr i="1"/><d:t>户}} / {{日期}} 后缀</d:t></d:r>
      </d:p><d:p><d:r><d:t>{{跨</d:t></d:r><d:br/><d:r><d:t>行}}</d:t></d:r></d:p></p:txBody></p:sp></p:spTree></p:cSld>
    </p:sld>"#;
    const NOTES: &str = r#"<p:notes xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:p><a:r><a:t>归档 &#123;{日期}}</a:t></a:r></a:p></p:notes>"#;
    const STYLE: &str = "<a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" name=\"{{客户}}\"/>";
    const PRESENTATION: &str = r#"<p:presentation xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:m="http://schemas.microsoft.com/office/powerpoint/2010/main">
      <p:sldIdLst><p:sldId id="256" r:id="A"><p:extLst/></p:sldId><!-- keep -->
      <p:sldId id="257" r:id="B"/><p:sldId id="258" r:id="C"/><p:sldId id="259" r:id="D"/></p:sldIdLst>
      <p:extLst><p:ext uri="{521415D9-36F7-43E2-AB2F-B90AF26B5E84}"><m:sectionLst>
      <m:section name="一" id="one"><m:sldIdLst><m:sldId id="256"/><m:sldId id="257"/></m:sldIdLst></m:section>
      <m:section name="二" id="two"><m:sldIdLst><m:sldId id="258"/><m:sldId id="259"/></m:sldIdLst></m:section>
      </m:sectionLst></p:ext></p:extLst></p:presentation>"#;
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, part) in [
        ("ppt/presentation.xml", PRESENTATION),
        ("ppt/slides/slide1.xml", SLIDE),
        ("ppt/notesSlides/notesSlide1.xml", NOTES),
        ("ppt/theme/theme1.xml", STYLE),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())?;
        zip.write_all(part.as_bytes())?;
    }
    let original = zip.finish()?.into_inner();
    let document = run::Document::new(run::DocumentFormat::Pptx, original.clone())?;
    let attachment = Attachment::from_document("原始模板.pptx".into(), document, None)?;

    let fixture = tempfile::tempdir()?;
    let root = fixture.path();
    let plugin = root.join("plugins/presentation");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("plugin.toml"),
        include_str!("../../../../plugins/presentation/plugin.toml"),
    )?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='template-fixture',tools=true}}]",
            listener.local_addr()?
        ),
    )?;
    let provider = Router::new().route("/v1/chat/completions", post(|Json(body): Json<Value>| async move {
        const TOOL: &str = "fill_pptx_template";
        assert!(body["tools"].as_array().unwrap().iter().any(|tool| tool["function"]["name"] == TOOL));
        let last = body["messages"].as_array().unwrap().last().unwrap();
        let call = |id, args: Value| json!({"finish_reason":"tool_calls","message":{"tool_calls":[{
            "id":id,"function":{"name":TOOL,"arguments":args.to_string()}
        }]}});
        let save = |id| call(id, json!({"attachment":1,"name":"填充重排副本.pptx","order":[4,3,2,1],"fields":{"客户":"中 & <示例> {{日期}}","日期":"12 月 5 日"}}));
        Json(json!({"choices":[match last["tool_call_id"].as_str() {
            None => call("inspect", json!({"attachment":1})),
            Some("inspect") => {
                let fields: Value = serde_json::from_str(last["content"].as_str().unwrap()).unwrap();
                assert_eq!(fields["fields"], json!({"客户":1,"日期":2}));
                assert_eq!(fields["slide_count"], 4);
                call("invalid-order", json!({"attachment":1,"name":"填充重排副本.pptx","order":[1,1,3,4]}))
            }
            Some("invalid-order") => {
                assert!(last["content"].as_str().unwrap().contains("包含每张原幻灯片一次"));
                call("interleaved", json!({"attachment":1,"name":"填充重排副本.pptx","order":[1,3,2,4]}))
            }
            Some("interleaved") => {
                assert!(last["content"].as_str().unwrap().contains("同一节的幻灯片必须相邻"));
                call("missing", json!({"attachment":1,"name":"填充副本.pptx","fields":{"未知":"拒绝写入"}}))
            }
            Some("missing") => {
                assert!(last["content"].as_str().unwrap().contains("找不到字段"));
                save("saved")
            }
            Some("saved") => save("duplicate"),
            Some("duplicate") => {
                assert!(last["content"].as_str().unwrap().contains("已保存相同内容"));
                json!({"finish_reason":"stop","message":{"content":"已填充演示模板。"}})
            }
            _ => unreachable!(),
        }]}))
    }));
    let mock = tokio::spawn(axum::serve(listener, provider).into_future());
    let mut host = Host::open(root.to_owned())?;
    let run = Run {
        gateway: host
            .gateway()
            .map_err(|error| anyhow::anyhow!(error.message))?
            .clone(),
        model: "local".into(),
        prompt: "填充演示模板".into(),
        context: Default::default(),
        workflow: host
            .workflows
            .iter()
            .find(|workflow| workflow.id == "presentation")
            .cloned(),
        attachments: vec![attachment],
        history_path: None,
    };
    let saved = host
        .begin_run(
            None,
            run,
            None,
            run::RunOptions::default(),
            "fill-test",
            b"template",
        )
        .map_err(|error| anyhow::anyhow!(error.message))?;
    let (base, stop, server) = loopback::start_host(host, KEY).await?;
    let client = reqwest::Client::new();
    let route = format!("/runs/{}", saved.id);
    let done = wait_for(&client, &base, &route, "status", "complete").await?;
    assert_eq!(done["artifacts"].as_array().unwrap().len(), 1);
    assert_eq!(done["artifacts"][0]["document"], "pptx");
    stop.send(()).unwrap();
    server.await??;
    fs::rename(plugin, root.join("disabled-presentation"))?;

    let (base, stop, server) = start(root).await?;
    let file = format!("{base}{route}/artifacts/1");
    let response = client
        .get(&file)
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?;
    let bytes = response.bytes().await?;
    let mut filled = zip::ZipArchive::new(Cursor::new(&bytes))?;
    let mut part = |name| -> Result<String> {
        let mut value = String::new();
        filled.by_name(name)?.read_to_string(&mut value)?;
        Ok(value)
    };
    let slide = part("ppt/slides/slide1.xml")?;
    assert!(
        slide.contains(r#"name="{{客户}}""#)
            && slide
                .contains(r#"<d:rPr b="1"/><d:t>客户 &amp; 前缀 中 &amp; &lt;示例&gt; {{日期}}"#)
    );
    assert!(slide.contains(r#"<d:rPr i="1"/><d:t> / 12 月 5 日 后缀"#));
    assert!(part("ppt/notesSlides/notesSlide1.xml")?.contains("归档 12 月 5 日"));
    assert_eq!(part("ppt/theme/theme1.xml")?, STYLE);
    let order = part("ppt/presentation.xml")?;
    let page_ids = ['D', 'C', 'B', 'A'].map(|id| order.find(&format!("r:id=\"{id}\"")).unwrap());
    assert!(page_ids.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(order.contains(r#"r:id="A"><p:extLst/></p:sldId>"#));
    assert!(order.contains("<!-- keep -->"));
    let second = order.find(r#"name="二""#).unwrap();
    let first = order.find(r#"name="一""#).unwrap();
    assert!(second < first);
    assert!(order[second..first].contains(r#"<m:sldId id="259"/><m:sldId id="258"/>"#));
    assert!(order[first..].contains(r#"<m:sldId id="257"/><m:sldId id="256"/>"#));
    stop.send(()).unwrap();
    server.await??;
    let host = Host::open(root.to_owned())?;
    assert_eq!(
        host.history.document(saved.record.id, 0)?.bytes.as_ref(),
        original
    );
    let mut old = serde_json::to_value(&host.history.turn(saved.record.id)?.turn.artifacts[0])?;
    let previous_content = old.as_object_mut().unwrap().remove("template").unwrap();
    old["content"] = previous_content.to_string().into();
    let old: run::Artifact = serde_json::from_value(old)?;
    let old = old
        .document(
            |index| host.history.document(saved.record.id, index),
            |_| unreachable!(),
        )?
        .unwrap();
    assert_eq!(old.bytes.as_ref(), bytes.as_ref());
    mock.abort();
    Ok(())
}

#[tokio::test]
async fn presentation_draft_uses_the_advanced_route_with_current_text() -> Result<()> {
    let root = tempfile::tempdir()?;
    let plugin = root.path().join("plugins/presentation");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("plugin.toml"),
        include_str!("../../../../plugins/presentation/plugin.toml"),
    )?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    fs::write(
        root.path().join("models.toml"),
        format!(
            "default_route='local'\n[providers.local]\nbase_url='http://{address}/local'\n[providers.advanced]\nbase_url='http://{address}/advanced'\n[routes]\nlocal=[{{provider='local',model='small',tools=true}}]\npresentation-draft=[{{provider='advanced',model='large',tools=true}}]"
        ),
    )?;
    let provider = Router::new()
        .route("/local/chat/completions", post(|Json(body): Json<Value>| async move {
            assert_eq!(body["model"], "small");
            Json(json!({"choices":[{"message":{"content":"普通任务完成"}}]}))
        }))
        .route("/advanced/chat/completions", post(|Json(body): Json<Value>| async move {
            assert_eq!(body["model"], "large");
            assert_eq!(body["tool_choice"], "required");
            let tools = body["tools"].as_array().unwrap();
            assert_eq!(tools.len(), 1);
            assert_eq!(tools[0]["function"]["name"], "draft_artifact");
            let messages = body["messages"].as_array().unwrap();
            assert_eq!(messages.len(), 2);
            assert!(messages[1]["content"].as_str().unwrap().contains("打开原会话里的待办"));
            let args = json!({"name":"Mocon.pptx","slides":[{"title":"手机开工，电脑接力","bullets":["打开原会话里的待办"]}]});
            Json(json!({"choices":[{"finish_reason":"tool_calls","message":{"tool_calls":[{
                "id":"draft","function":{"name":"draft_artifact","arguments":args.to_string()}
            }]}}]}))
        }));
    let mock = tokio::spawn(axum::serve(listener, provider).into_future());
    let client = reqwest::Client::new();
    let (base, stop, server) = start(root.path()).await?;
    let ordinary = mutate(
        &client,
        &base,
        "/runs",
        "ordinary",
        Some(&json!({"prompt":"你好"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let ordinary = wait_for(
        &client,
        &base,
        &format!("/runs/{}", ordinary["id"].as_str().unwrap()),
        "status",
        "complete",
    )
    .await?;
    assert!(ordinary["reply"].as_str().unwrap().contains("普通任务完成"));
    let draft = mutate(
        &client,
        &base,
        "/runs",
        "advanced-pptx",
        Some(&json!({
            "prompt":"制作 PowerPoint 演示：介绍 Mocon",
            "attachments":[{"name":"Mocon.txt","text":"打开原会话里的待办"}]
        })),
        StatusCode::ACCEPTED,
    )
    .await?;
    let path = format!("/runs/{}", draft["id"].as_str().unwrap());
    let done = wait_for(&client, &base, &path, "status", "complete").await?;
    assert_eq!(done["artifacts"][0]["document"], "pptx");
    let file = client
        .get(format!("{base}{path}/artifacts/1"))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(file))?;
    assert!(zip.by_name("ppt/slides/slide1.xml").is_ok());
    stop.send(()).unwrap();
    server.await??;
    mock.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn presentation_saves_editable_slides_tables_notes_and_charts() -> Result<()> {
    use std::io::{Cursor, Read};

    let fixture = tempfile::tempdir()?;
    let root = fixture.path();
    fs::create_dir_all(root.join("plugins"))?;
    fs::write(root.join("plugin-sources.toml"), "sources = []")?;
    let listing = plugins::market::CATEGORIES
        .iter()
        .flat_map(|(_, entries)| *entries)
        .find(|listing| listing.id == "presentation")
        .unwrap();
    plugins::market::install(root, listing).await?;

    let listener = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='slide-fixture',tools=true}}]",
            listener.local_addr()?
        ),
    )?;
    let provider = Router::new().route("/v1/chat/completions", post(|Json(body): Json<Value>| async move {
        let tools = body["tools"].as_array().unwrap();
        let draft = tools.iter().find(|tool| tool["function"]["name"] == "draft_artifact").unwrap();
        assert_eq!(draft["function"]["parameters"]["required"], json!(["name", "slides"]));
        assert_eq!(draft["function"]["parameters"]["properties"]["theme"]["enum"], json!(["mocon", "midnight", "editorial"]));
        let messages = body["messages"].as_array().unwrap();
        let reply = |call_id: &str| messages.iter().find(|msg| msg["tool_call_id"] == call_id)
            .unwrap()["content"].as_str().unwrap();
        let call = |id, tool, args: Value| json!({
            "id":id,"function":{"name":tool,"arguments":args.to_string()}
        });
        let calls = |items: Vec<Value>| json!({"finish_reason":"tool_calls","message":{"tool_calls":items}});
        let save = |id, theme: Option<&str>| {
            let mut draft = json!({"name":"样件 验收.pptx","slides":[
                {"title":"样件 & 验收：十二月项目的最终检查结果与下一阶段的交付安排","bullets":["十二月项目汇报"],
                    "callouts":[{"label":"已通过的样件","value":"9 / 12"}]},
            {"title":"本周进度","bullets":["A-07 已通过复检"],"notes":["来源：验收.txt 第 1 行 <记录>"],
                "table":{"headers":["样件","状态"],"rows":[["A-07","已验收"]]}},
            {"title":"本月验收数量","chart":{"kind":"column","categories":["甲 & 乙","丙"],
                "series":[{"name":"待检","values":[-2,5]},{"name":"通过","values":[3.5,6]}]}},
            {"title":"验收趋势","chart":{"kind":"line","categories":["上周","本周"],
                "series":[{"name":"通过","values":[6,9]}]}},
            {"title":"验收构成","chart":{"kind":"pie","categories":["通过","待检","取消"],
                "series":[{"name":"样件数","values":[9,3,0]}]}},
            {"title":"两批样件构成","chart":{"kind":"doughnut","categories":["通过","待检"],
                "series":[{"name":"第一批","values":[9,3]},{"name":"第二批","values":[6,6]}]}},
            {"title":"下一步"},
            {"title":"优先复核待检样件","bullets":["逐项核对记录","与负责人确认时间","整理未关闭问题","更新验收计划","归档本周记录"]}
            ]});
            if let Some(theme) = theme {
                draft["theme"] = json!(theme);
            }
            calls(vec![call(id, "draft_artifact", draft)])
        };
        let choice = match messages.last().unwrap()["tool_call_id"].as_str() {
            None => calls(vec![
                call("read", "read_attachment", json!({"index":1,"line_numbers":true})),
                call("no-comparison", "draft_artifact", json!({"name":"样件 验收.pptx","slides":[
                    {"title":"对比样件情况","bullets":["已核对样件记录"]}
                ]})),
                call("invalid-table", "draft_artifact", json!({"name":"样件 验收.pptx","slides":[
                    {"title":"本周进度","table":{"headers":["样件","状态"],"rows":[["A-07"]]}}
                ]})),
                call("invalid-chart", "draft_artifact", json!({"name":"样件 验收.pptx","slides":[
                    {"title":"验收趋势","chart":{"kind":"line","categories":["上周","本周"],
                    "series":[{"name":"通过","values":[6]}]}}
                ]})),
                call("invalid-pie", "draft_artifact", json!({"name":"样件 验收.pptx","slides":[
                    {"title":"验收构成","chart":{"kind":"pie","categories":["通过","待检"],
                    "series":[{"name":"样件数","values":[6,-1]}]}}
                ]})),
                call("invalid-theme", "draft_artifact", json!({"name":"样件 验收.pptx","slides":[{"title":"验收"}],"theme":"custom"})),
            ]),
            Some("invalid-theme") => {
                assert!(reply("read").contains("A-07 已通过复检"));
                assert!(reply("no-comparison").contains("并排展示同口径的要点"));
                assert!(reply("invalid-table").contains("列数不一致"));
                assert!(reply("invalid-chart").contains("每个分类要有一个对应数值"));
                assert!(reply("invalid-pie").contains("占比图的数值须为非负数"));
                assert!(reply("invalid-theme").contains("演示主题须为"));
                save("default", None)
            }
            Some("default") => save("repeat-default", Some("mocon")),
            Some("repeat-default") => {
                assert!(reply("repeat-default").contains("已保存相同内容"));
                save("midnight", Some("midnight"))
            }
            Some("midnight") => save("repeat-midnight", Some("midnight")),
            Some("repeat-midnight") => {
                assert!(reply("repeat-midnight").contains("已保存相同内容"));
                save("editorial", Some("editorial"))
            }
            Some("editorial") => {
                json!({"finish_reason":"stop","message":{"content":"已生成项目汇报。"}})
            }
            _ => unreachable!(),
        };
        Json(json!({"choices":[choice]}))
    }));
    let mock = tokio::spawn(axum::serve(listener, provider).into_future());
    let client = reqwest::Client::new();
    let (base, stop, server) = start(root).await?;
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["workflows"][0]["id"],
        "presentation"
    );
    let started = mutate(
        &client,
        &base,
        "/runs",
        "presentation",
        Some(
            &json!({"prompt":"制作 PowerPoint 演示：对比验收记录中的样件情况","workflow":"presentation",
                "attachments":[{"name":"验收.txt","text":"A-07 已通过复检"}]
            }),
        ),
        StatusCode::ACCEPTED,
    )
    .await?;
    let route = format!("/runs/{}", started["id"].as_str().unwrap());
    let done = wait_for(&client, &base, &route, "status", "complete").await?;
    assert_eq!(done["artifacts"].as_array().unwrap().len(), 3);
    assert_eq!(done["artifacts"][0]["document"], "pptx");
    stop.send(()).unwrap();
    server.await??;
    fs::rename(
        root.join("plugins/presentation"),
        root.join("disabled-presentation"),
    )?;
    let (base, stop, server) = start(root).await?;
    let text = fetch(&client, &base, &format!("{route}/artifacts/2?text=true")).await?;
    let text = text["text"].as_str().unwrap();
    assert!(
        text.contains("第 2 张 · 本周进度")
            && text.contains("A-07\t已验收")
            && text.contains("第 1 行 <记录>")
            && text.contains("甲 & 乙\t-2\t3.5")
            && text.contains("通过\t9\t6")
    );
    for (number, expected) in [(1, "123A37"), (3, "FFB700")] {
        let bytes = client
            .get(format!("{base}{route}/artifacts/{number}"))
            .bearer_auth(KEY)
            .send()
            .await?
            .error_for_status()?
            .bytes()
            .await?;
        let mut archive = zip::ZipArchive::new(Cursor::new(&bytes))?;
        let mut theme = String::new();
        archive
            .by_name("ppt/theme/theme1.xml")?
            .read_to_string(&mut theme)?;
        assert!(theme.contains(expected));
    }
    let file = format!("{base}{route}/artifacts/2");
    let response = client
        .get(&file)
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        run::DocumentFormat::Pptx.mime()
    );
    assert!(
        response.headers()[header::CONTENT_DISPOSITION]
            .to_str()?
            .contains("document.pptx")
    );
    let etag = response.headers()[header::ETAG].clone();
    let bytes = response.bytes().await?;
    let mut package = zip::ZipArchive::new(Cursor::new(&bytes))?;
    let mut entry = |part: &str| -> Result<String> {
        let mut text = String::new();
        package.by_name(part)?.read_to_string(&mut text)?;
        Ok(text)
    };
    let cover = entry("ppt/slides/slide1.xml")?;
    assert!(
        cover.contains("样件 &amp; 验收")
            && cover.contains("Georgia")
            && cover.contains(r#"<p:ph type="title"/>"#)
            && cover.contains(r#"sz="4200""#)
    );
    assert!(cover.contains("Figure value") && cover.contains("9 / 12"));
    let theme = entry("ppt/theme/theme1.xml")?;
    assert!(theme.contains("Mocon Midnight") && theme.contains("0F1D2F"));
    let master = entry("ppt/slideMasters/slideMaster1.xml")?;
    assert!(master.contains("Footer rule") && master.matches("<p:sldLayoutId ").count() == 4);
    let master_rels = entry("ppt/slideMasters/_rels/slideMaster1.xml.rels")?;
    let types = entry("[Content_Types].xml")?;
    for (slide, layout, name) in [
        (1, 1, "Cover"),
        (2, 3, "Data"),
        (7, 4, "Section"),
        (8, 2, "Content"),
    ] {
        let part = format!("slideLayouts/slideLayout{layout}.xml");
        assert!(master_rels.contains(&part) && types.contains(&part));
        assert!(entry(&format!("ppt/slides/_rels/slide{slide}.xml.rels"))?.contains(&part));
        assert!(entry(&format!("ppt/{part}"))?.contains(&format!(r#"name="{name}""#)));
    }
    assert!(entry("ppt/slideLayouts/slideLayout1.xml")?.contains("Cover panel"));
    assert!(entry("ppt/slides/slide8.xml")?.contains(r#"sz="2000""#));
    let slide = entry("ppt/slides/slide2.xml")?;
    assert!(
        slide.contains("<a:buChar")
            && slide.contains("<a:tbl>")
            && slide.contains("已验收")
            && slide.contains("1E3A5F")
    );
    assert!(entry("ppt/slides/_rels/slide2.xml.rels")?.contains("../notesSlides/notesSlide2.xml"));
    assert!(entry("ppt/notesSlides/notesSlide2.xml")?.contains("第 1 行 &lt;记录&gt;"));
    assert!(entry("ppt/slides/_rels/slide3.xml.rels")?.contains("../charts/chart3.xml"));
    let column = entry("ppt/charts/chart3.xml")?;
    assert!(
        column.contains("<c:barChart>")
            && column.contains("<c:showVal val=\"1\"/>")
            && column.contains("甲 &amp; 乙")
            && column.contains("Data!$C$2:$C$3")
            && column.contains("087769")
    );
    assert!(entry("ppt/charts/chart4.xml")?.contains("<c:lineChart>"));
    let pie = entry("ppt/charts/chart5.xml")?;
    assert!(
        pie.contains("<c:pieChart>")
            && !pie.contains("<c:axId")
            && pie.matches("<c:dPt>").count() == 3
    );
    let ring = entry("ppt/charts/chart6.xml")?;
    assert!(
        ring.contains("<c:doughnutChart>")
            && !ring.contains("<c:axId")
            && ring.matches("<c:ser>").count() == 2
    );
    assert!(entry("ppt/charts/_rels/chart6.xml.rels")?.contains("data/chart6.xlsx"));
    assert!(entry("ppt/charts/_rels/chart3.xml.rels")?.contains("data/chart3.xlsx"));
    let mut xlsx = Vec::new();
    package
        .by_name("ppt/charts/data/chart3.xlsx")?
        .read_to_end(&mut xlsx)?;
    let mut workbook = zip::ZipArchive::new(Cursor::new(xlsx))?;
    let mut cells = String::new();
    workbook
        .by_name("xl/worksheets/sheet1.xml")?
        .read_to_string(&mut cells)?;
    assert!(cells.contains(r#"r="C2" t="n"><v>3.5</v>"#));
    let mut ring_data = Vec::new();
    package
        .by_name("ppt/charts/data/chart6.xlsx")?
        .read_to_end(&mut ring_data)?;
    let mut ring_book = zip::ZipArchive::new(Cursor::new(ring_data))?;
    cells.clear();
    ring_book
        .by_name("xl/worksheets/sheet1.xml")?
        .read_to_string(&mut cells)?;
    assert!(
        cells.contains(r#"r="B2" t="n"><v>9</v>"#) && cells.contains(r#"r="C2" t="n"><v>6</v>"#)
    );
    let partial = client
        .get(&file)
        .bearer_auth(KEY)
        .header(header::RANGE, "bytes=0-7")
        .header(header::IF_RANGE, etag)
        .send()
        .await?;
    assert_eq!(partial.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(&partial.bytes().await?[..], &bytes[..8]);
    stop.send(()).unwrap();
    server.await??;
    mock.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn workbook_uses_table_results_and_preserves_typed_cells_after_restart() -> Result<()> {
    use std::io::{Cursor, Read};

    let fixture = tempfile::tempdir()?;
    let root = fixture.path();
    fs::create_dir_all(root.join("plugins"))?;
    fs::write(root.join("plugin-sources.toml"), "sources = []")?;
    let listing = plugins::market::CATEGORIES
        .iter()
        .flat_map(|(_, entries)| *entries)
        .find(|listing| listing.id == "workbook")
        .unwrap();
    plugins::market::install(root, listing).await?;

    let listener = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='workbook-fixture',tools=true}}]",
            listener.local_addr()?
        ),
    )?;
    let provider = Router::new().route("/v1/chat/completions", post(|Json(body): Json<Value>| async move {
        let tools = body["tools"].as_array().unwrap();
        assert!(tools.iter().any(|tool| tool["function"]["name"] == "analyze_table"));
        let draft = tools.iter().find(|tool| tool["function"]["name"] == "draft_artifact").unwrap();
        assert_eq!(draft["function"]["parameters"]["required"], json!(["name","sheets"]));
        let last = body["messages"].as_array().unwrap().last().unwrap();
        let call = |id, tool, args: Value| json!({"finish_reason":"tool_calls","message":{"tool_calls":[{
            "id":id,"function":{"name":tool,"arguments":args.to_string()}
        }]}});
        let save = |id| call(id, "draft_artifact", json!({"name":"月度 对账.xlsx","sheets":[
            {"name":"汇总 & 核对","headers":["分类","合计","已复核"],"rows":[["设备",0.3,true]]},
            {"name":"明细","headers":["料号","备注","待补"],"rows":[["00047","=1+1 & _x0041_",null]]}
        ]}));
        let choice = match last["tool_call_id"].as_str() {
            None => call("sum", "analyze_table", json!({"operation":"group_by","attachment":1,"column":"分类","value_column":"金额"})),
            Some("sum") => {
                let result: Value = serde_json::from_str(last["content"].as_str().unwrap()).unwrap();
                assert_eq!(result["results"][0]["sum"], "0.3");
                call("invalid", "draft_artifact", json!({"name":"月度 对账.xlsx","sheets":[
                    {"name":"明细","headers":["料号"],"rows":[[1234567890123456_u64]]}
                ]}))
            }
            Some("invalid") => {
                assert!(last["content"].as_str().unwrap().contains("请改用字符串"));
                save("save")
            }
            Some("save") => save("repeat"),
            Some("repeat") => {
                assert!(last["content"].as_str().unwrap().contains("已保存相同内容"));
                json!({"finish_reason":"stop","message":{"content":"已生成工作簿。"}})
            }
            _ => unreachable!(),
        };
        Json(json!({"choices":[choice]}))
    }));
    let mock = tokio::spawn(axum::serve(listener, provider).into_future());
    let client = reqwest::Client::new();
    let (base, stop, server) = start(root).await?;
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["workflows"][0]["id"],
        "workbook"
    );
    let run = mutate(
        &client,
        &base,
        "/runs",
        "workbook",
        Some(&json!({"prompt":"汇总本月设备金额","workflow":"workbook",
            "attachments":[{"name":"明细.csv","text":"分类,金额\n设备,0.1\n设备,0.2"}]
        })),
        StatusCode::ACCEPTED,
    )
    .await?;
    let route = format!("/runs/{}", run["id"].as_str().unwrap());
    let done = wait_for(&client, &base, &route, "status", "complete").await?;
    assert_eq!(done["artifacts"].as_array().unwrap().len(), 1);
    assert_eq!(done["artifacts"][0]["document"], "xlsx");
    stop.send(()).unwrap();
    server.await??;
    let (base, stop, server) = start(root).await?;
    let response = client
        .get(format!("{base}{route}/artifacts/1"))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        run::DocumentFormat::Xlsx.mime()
    );
    assert!(
        response.headers()[header::CONTENT_DISPOSITION]
            .to_str()?
            .contains("document.xlsx")
    );
    let bytes = response.bytes().await?;
    let mut package = zip::ZipArchive::new(Cursor::new(bytes))?;
    let mut entry = |name| -> Result<String> {
        let mut text = String::new();
        package.by_name(name)?.read_to_string(&mut text)?;
        Ok(text)
    };
    assert!(entry("xl/workbook.xml")?.contains("汇总 &amp; 核对"));
    let summary = entry("xl/worksheets/sheet1.xml")?;
    assert!(summary.contains(r#"r="B2" t="n"><v>0.3"#));
    assert!(summary.contains(r#"r="C2" t="b"><v>1"#));
    assert!(
        summary.contains(r#"<autoFilter ref="A1:C2""#) && summary.contains(r#"state="frozen""#)
    );
    let detail = entry("xl/worksheets/sheet2.xml")?;
    assert!(detail.contains(r#"r="A2" t="s""#) && detail.contains(r#"r="B2" t="s""#));
    assert!(!detail.contains("<f>") && !detail.contains(r#"r="C2""#));
    let strings = entry("xl/sharedStrings.xml")?;
    assert!(strings.contains("<t>00047</t>") && strings.contains("=1+1 &amp; _x005F_x0041_"));
    stop.send(()).unwrap();
    server.await??;
    mock.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn word_report_returns_an_editable_document_after_restart() -> Result<()> {
    use std::io::{Cursor, Read};

    const REPORT: &str = concat!(
        "# 交付 & 验收\n\n复核 **样件 <A>**。\n\n## 时间\n\n1. 周四交付\n2. 周五验收\n\n",
        "| 样件 | 状态 | 金额 |\n| :--- | :---: | ---: |\n| A\\|07 | **通过 & 可寄** | 12.30 |\n| 008 | *待检* |\n\n",
        "| 项目 | 备注 |\n| --- | --- |\n| 溢出行 | 仍保留 | 额外内容 |\n\n请按时复核。\n\n",
        "[**验收来源**](https://example.test/check?a=1&b=2) · [同一来源](https://example.test/check?a=1&b=2) · ",
        "[本机说明](file:///C:/notes.txt) · [原附件](mocon-attachment:3/1)\n\n",
        "![原图 & \"说明\"](mocon-attachment:1)\n\n![重复引用](mocon-attachment:1)\n\n",
        "![拍照](mocon-attachment:2)\n\n![远程图说明](https://example.test/fetch.jpg)",
    );
    let mut png = Cursor::new(Vec::new());
    let mut jpeg = Cursor::new(Vec::new());
    let picture = image::DynamicImage::new_rgb8(4, 2);
    picture.write_to(&mut png, image::ImageFormat::Png)?;
    picture.write_to(&mut jpeg, image::ImageFormat::Jpeg)?;

    let fixture = tempfile::tempdir()?;
    let root = fixture.path();
    let upstream = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='word-fixture',tools=true}}]",
            upstream.local_addr()?
        ),
    )?;
    let provider = Router::new().route("/v1/chat/completions", post(|Json(body): Json<Value>| async move {
        let messages = body["messages"].as_array().unwrap();
        let last = messages.last().unwrap();
        let tool = body["tools"].as_array().unwrap().iter().find(|tool| tool["function"]["name"] == "draft_artifact").unwrap();
        let word = tool["function"]["description"].as_str().unwrap().contains("Word");
        let withhold_artifact = messages.iter().any(|message| message["content"] == "持续声称已生成");
        let call = |id, name, content| json!({"finish_reason":"tool_calls","message":{"tool_calls":[{
            "id":id,"function":{"name":"draft_artifact","arguments":json!({"name":name,"content":content}).to_string()}
        }]}});
        Json(json!({"choices":[match last["tool_call_id"].as_str() {
            _ if withhold_artifact => json!({"finish_reason":"stop","message":{"content":"已生成文件。"}}),
            None if word && body["tool_choice"] == "required" => {
                assert!(last["content"].as_str().unwrap().contains("还没有保存产物"));
                call("wrong-extension", "验收.md", REPORT)
            }
            None if word => json!({"finish_reason":"stop","message":{"content":"已生成文件。"}}),
            Some("wrong-extension") => {
                assert!(last["content"].as_str().unwrap().contains(".docx"));
                call("wrong-picture", "验收 计划.docx", "![文本附件](mocon-attachment:3)")
            }
            Some("wrong-picture") => {
                assert!(last["content"].as_str().unwrap().contains("附件 3 不是可用图片"));
                call("valid-word", "验收 计划.docx", REPORT)
            }
            Some("valid-word") => json!({"finish_reason":"stop","message":{"content":""}}),
            None => call("ordinary-text", "验收 计划.docx", REPORT),
            _ => json!({"finish_reason":"stop","message":{"content":"已整理验收计划。"}}),
        }]}))
    }));
    let mock = tokio::spawn(axum::serve(upstream, provider).into_future());
    let client = reqwest::Client::new();
    let (base, stop, server) = start(root).await?;
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["workflows"],
        json!([])
    );
    let ordinary = mutate(
        &client,
        &base,
        "/runs",
        "ordinary-text",
        Some(&json!({"prompt":"起草验收计划"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let ordinary = format!("/runs/{}", ordinary["id"].as_str().unwrap());
    let completed = wait_for(&client, &base, &ordinary, "status", "complete").await?;
    assert!(completed["artifacts"][0]["document"].is_null());
    assert_eq!(
        client
            .get(format!("{base}{ordinary}/artifacts/1"))
            .bearer_auth(KEY)
            .send()
            .await?
            .status(),
        StatusCode::NOT_FOUND
    );
    stop.send(()).unwrap();
    server.await??;

    fs::create_dir_all(root.join("plugins"))?;
    fs::write(root.join("plugin-sources.toml"), "sources = []")?;
    let listing = plugins::market::CATEGORIES
        .iter()
        .flat_map(|(_, entries)| *entries)
        .find(|listing| listing.id == "word-report")
        .unwrap();
    plugins::market::install(root, listing).await?;
    let (base, stop, server) = start(root).await?;
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["workflows"][0]["id"],
        "word-report"
    );
    let run = mutate(
        &client,
        &base,
        "/runs",
        "word-report",
        Some(&json!({"prompt":"请生成 DOCX：起草验收计划","attachments":[
            {"name":"样件.png","data_base64":STANDARD.encode(png.get_ref())},
            {"name":"拍照.jpg","data_base64":STANDARD.encode(jpeg.get_ref())},
            {"name":"记录.txt","text":"验收记录"}
        ]})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let route = format!("/runs/{}", run["id"].as_str().unwrap());
    let completed = wait_for(&client, &base, &route, "status", "complete").await?;
    assert_eq!(completed["artifacts"].as_array().unwrap().len(), 1);
    assert_eq!(completed["artifacts"][0]["name"], "验收 计划.docx");
    assert_eq!(completed["artifacts"][0]["document"], "docx");
    assert_eq!(completed["reply"], "产物已保存。");
    let response = client
        .get(format!("{base}{route}/artifacts/1"))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        run::DocumentFormat::Docx.mime()
    );
    assert!(
        response.headers()[header::CONTENT_DISPOSITION]
            .to_str()?
            .contains("%20")
    );
    let etag = response.headers()[header::ETAG].clone();
    let bytes = response.bytes().await?;
    let mut package = zip::ZipArchive::new(Cursor::new(&bytes))?;
    let mut xml = String::new();
    package
        .by_name("word/document.xml")?
        .read_to_string(&mut xml)?;
    assert!(xml.contains(r#"<w:pStyle w:val="Title"/>"#) && xml.contains("Heading2"));
    assert!(
        xml.contains("交付 &amp; 验收")
            && xml.contains("样件 &lt;A&gt;")
            && xml.contains("周五验收")
    );
    assert!(xml.contains("<w:b/>"));
    assert_eq!(xml.matches("<w:tbl>").count(), 1);
    let table = xml
        .split_once("<w:tbl>")
        .unwrap()
        .1
        .split_once("</w:tbl>")
        .unwrap()
        .0;
    assert_eq!(table.matches("<w:tr>").count(), 3);
    assert_eq!(table.matches("<w:tc>").count(), 9);
    assert!(table.contains("<w:tblHeader/>") && table.contains(r#"<w:jc w:val="right"/>"#));
    assert!(table.contains("TableHeading") && table.contains("E7F0FF") && table.contains("F4F7FB"));
    assert!(
        table.contains("A|07") && table.contains("通过 &amp; 可寄") && table.contains("<w:i/>")
    );
    assert!(xml.contains("| 溢出行 | 仍保留 | 额外内容 |") && xml.contains("请按时复核。"));
    assert_eq!(xml.matches(r#"r:id="rIdLink1""#).count(), 2);
    assert_eq!(xml.matches(r#"r:embed="rIdImage0""#).count(), 2);
    assert_eq!(xml.matches(r#"r:embed="rIdImage1""#).count(), 1);
    assert!(xml.contains(r#"descr="原图 &amp; &quot;说明&quot;""#) && xml.contains("远程图说明"));
    let mut relationships = String::new();
    package
        .by_name("word/_rels/document.xml.rels")?
        .read_to_string(&mut relationships)?;
    assert_eq!(relationships.matches(r#"TargetMode="External""#).count(), 1);
    assert!(relationships.contains("https://example.test/check?a=1&amp;b=2"));
    let mut media = Vec::new();
    package
        .by_name("word/media/image0.png")?
        .read_to_end(&mut media)?;
    assert_eq!(&media, png.get_ref());
    media.clear();
    package
        .by_name("word/media/image1.jpg")?
        .read_to_end(&mut media)?;
    assert_eq!(&media, jpeg.get_ref());
    let mut styles = String::new();
    package
        .by_name("word/styles.xml")?
        .read_to_string(&mut styles)?;
    assert!(styles.contains(r#"w:styleId="Title""#) && styles.contains("Microsoft YaHei"));
    let refused = mutate(
        &client,
        &base,
        "/runs",
        "word-without-file",
        Some(&json!({"prompt":"持续声称已生成","workflow":"word-report"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let refused = format!("/runs/{}", refused["id"].as_str().unwrap());
    let refused = wait_for(&client, &base, &refused, "status", "failed").await?;
    assert_eq!(refused["artifacts"], json!([]));
    assert_eq!(refused["reply"], "");
    assert!(
        refused["error"]
            .as_str()
            .unwrap()
            .contains("未保存有效产物")
    );
    stop.send(()).unwrap();
    server.await??;

    fs::rename(
        root.join("plugins/word-report"),
        root.join("disabled-word-report"),
    )?;
    let (base, stop, server) = start(root).await?;
    let file = format!("{base}{route}/artifacts/1");
    let head = client
        .head(&file)
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(head.headers()[header::ETAG], etag);
    assert_eq!(
        head.headers()[header::CONTENT_LENGTH]
            .to_str()?
            .parse::<usize>()?,
        bytes.len()
    );
    assert!(head.bytes().await?.is_empty());
    let partial = client
        .get(&file)
        .bearer_auth(KEY)
        .header(header::RANGE, "bytes=1-5")
        .header(header::IF_RANGE, etag)
        .send()
        .await?;
    assert_eq!(partial.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(&partial.bytes().await?[..], &bytes[1..6]);
    assert_eq!(
        client.get(file).send().await?.status(),
        StatusCode::UNAUTHORIZED
    );
    stop.send(()).unwrap();
    server.await??;
    mock.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn async_image_saves_task_id_and_resumes_only_polling_after_restart() -> Result<()> {
    let fixture = tempfile::tempdir()?;
    let root = fixture.path();
    let workflow = root.join("plugins/image-generation");
    let model = root.join("plugins/dashscope-wan");
    fs::create_dir_all(&workflow)?;
    fs::create_dir_all(&model)?;
    fs::write(
        workflow.join("plugin.toml"),
        include_str!("../../../../examples/image-generation/plugin.toml"),
    )?;
    let vendor = TcpListener::bind("127.0.0.1:0").await?;
    let address = vendor.local_addr()?;
    fs::write(
        model.join("model.toml"),
        include_str!("../../../../examples/dashscope-wan/model.toml")
            .replace(
                "https://dashscope.aliyuncs.com",
                &format!("http://{address}"),
            )
            .replace("api_key_env = \"DASHSCOPE_API_KEY\"\n", ""),
    )?;
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(4, 4, image::Rgb([20, 43, 90]))
        .write_to(&mut png, image::ImageFormat::Png)?;
    let png = png.into_inner();
    let posts = Arc::new(AtomicUsize::new(0));
    let polls = Arc::new(AtomicUsize::new(0));
    let return_state = Arc::new(AtomicUsize::new(0));
    let submitted = Arc::new(Notify::new());
    let accept = Arc::new(Notify::new());
    let upstream = Router::new()
        .route("/api/v1/services/aigc/image-generation/generation", post({
            let (posts, submitted, accept) = (posts.clone(), submitted.clone(), accept.clone());
            move |headers: HeaderMap, Json(body): Json<Value>| {
                let (posts, submitted, accept) = (posts.clone(), submitted.clone(), accept.clone());
                async move {
                    assert_eq!(headers["x-dashscope-async"], "enable");
                    assert_eq!(body["model"], "wan2.6-t2i");
                    assert_eq!(body["parameters"]["n"], 1);
                    assert!(body["input"]["messages"][0]["content"][0]["text"].as_str().unwrap().starts_with("异步样图"));
                    posts.fetch_add(1, Ordering::Relaxed);
                    submitted.notify_one();
                    accept.notified().await;
                    Json(json!({"output":{"task_id":"image-1","task_status":"PENDING"}}))
                }
            }
        }))
        .route("/api/v1/tasks/image-1", get({
            let (polls, return_state) = (polls.clone(), return_state.clone());
            move || {
                let (polls, return_state) = (polls.clone(), return_state.clone());
                async move {
                    polls.fetch_add(1, Ordering::Relaxed);
                    if return_state.load(Ordering::Relaxed) == 0 {
                        return Json(json!({"output":{"task_id":"image-1","task_status":"RUNNING"}}));
                    }
                    let url = if return_state.load(Ordering::Relaxed) == 1 {
                        "http://127.0.0.1:1/untrusted.png".into()
                    } else {
                        format!("http://{address}/result.png?signature=fixture")
                    };
                    Json(json!({"output":{"task_id":"image-1","task_status":"SUCCEEDED","choices":[{
                        "message":{"content":[{"image":url,"type":"image"}]}
                    }]}}))
                }
            }
        }))
        .route("/result.png", get({
            let png = png.clone();
            move |headers: HeaderMap| {
                let png = png.clone();
                async move {
                    assert!(headers.get(header::AUTHORIZATION).is_none());
                    ([(header::CONTENT_TYPE, "image/png")], png)
                }
            }
        }));
    let upstream = tokio::spawn(axum::serve(vendor, upstream).into_future());
    let (base, stop, handler) = start(root).await?;
    let phone = reqwest::Client::new();
    let input = json!({"prompt":"异步样图","workflow":"image-generation"});
    let run = mutate(
        &phone,
        &base,
        "/runs",
        "wan-submit",
        Some(&input),
        StatusCode::ACCEPTED,
    )
    .await?;
    let path = format!("/runs/{}", run["id"].as_str().unwrap());
    assert_eq!(run["image_generation"], true);
    assert_eq!(run["image_resume"], false);
    tokio::time::timeout(Duration::from_secs(5), submitted.notified()).await?;
    let writer = rusqlite::Connection::open(root.join("history.sqlite3"))?;
    writer.execute_batch("BEGIN IMMEDIATE")?;
    accept.notify_one();
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if fetch(&phone, &base, &path).await?["persistence_pending"] == true {
                break Ok::<_, anyhow::Error>(());
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await??;
    assert_eq!(polls.load(Ordering::Relaxed), 0);
    writer.execute_batch("ROLLBACK")?;
    wait_for(&phone, &base, &path, "status", "failed").await?;
    stop.send(()).unwrap();
    handler.await??;
    let id: String = writer.query_row(
        "SELECT json_extract(data, '$.checkpoint.pending.ImageTask.id') FROM turns",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(id, "image-1");
    writer.execute(
        "UPDATE turns SET data = json_remove(
            json_set(data, '$.checkpoint.deadline_ms', 1),
            '$.checkpoint.pending.ImageTask.kind'
        )",
        [],
    )?;
    drop(writer);

    let (base, stop, handler) = start(root).await?;
    let resume = format!("{path}/resume");
    assert_eq!(fetch(&phone, &base, &path).await?["image_resume"], true);
    mutate(&phone, &base, &resume, "wan-resume", None, StatusCode::OK).await?;
    wait_for(&phone, &base, &path, "pending_step", "上游图片任务生成").await?;
    mutate(
        &phone,
        &base,
        &format!("{path}/cancel"),
        "wan-stop",
        None,
        StatusCode::OK,
    )
    .await?;
    return_state.store(1, Ordering::Relaxed);
    mutate(&phone, &base, &resume, "wan-bad-url", None, StatusCode::OK).await?;
    let failed = wait_for(&phone, &base, &path, "status", "failed").await?;
    assert!(
        failed["error"]
            .as_str()
            .unwrap()
            .contains("不属于允许的结果服务")
    );
    return_state.store(2, Ordering::Relaxed);
    mutate(&phone, &base, &resume, "wan-download", None, StatusCode::OK).await?;
    let finished = wait_for(&phone, &base, &path, "status", "complete").await?;
    assert_eq!(finished["artifacts"][0]["image"]["length"], png.len());
    let response = phone
        .get(format!("{base}{path}/artifacts/1"))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(&response.bytes().await?[..], png);
    assert_eq!(posts.load(Ordering::Relaxed), 1);
    assert!(polls.load(Ordering::Relaxed) >= 3);
    stop.send(()).unwrap();
    handler.await??;
    upstream.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn wan_video_keeps_one_submission_and_plays_the_persisted_mp4() -> Result<()> {
    const MP4: &[u8] = include_bytes!("fixtures/generated-video.mp4");
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let workflow = root.join("plugins/video-generation");
    let model = root.join("plugins/dashscope-video");
    fs::create_dir_all(&workflow)?;
    fs::create_dir_all(&model)?;
    fs::write(
        workflow.join("plugin.toml"),
        include_str!("../../../../plugins/video-generation/plugin.toml"),
    )?;
    let vendor = TcpListener::bind("127.0.0.1:0").await?;
    let address = vendor.local_addr()?;
    fs::write(
        model.join("model.toml"),
        include_str!("../../../../examples/dashscope-video/model.toml")
            .replace(
                "https://dashscope.aliyuncs.com",
                &format!("http://{address}"),
            )
            .replace("api_key_env = \"DASHSCOPE_API_KEY\"\n", ""),
    )?;
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(320, 240, image::Rgb([30, 140, 135]))
        .write_to(&mut png, image::ImageFormat::Png)?;
    let png = STANDARD.encode(png.into_inner());
    let first_frame = format!("data:image/png;base64,{png}");
    let posts = Arc::new(AtomicUsize::new(0));
    let video_state = Arc::new(AtomicUsize::new(0));
    let upstream = Router::new()
        .route("/api/v1/services/aigc/video-generation/video-synthesis", post({
            let posts = posts.clone();
            move |headers: HeaderMap, Json(body): Json<Value>| {
                let (posts, first_frame) = (posts.clone(), first_frame.clone());
                async move {
                    assert_eq!(headers["x-dashscope-async"], "enable");
                    assert_eq!(body["parameters"], json!({"resolution":"720P","duration":5}));
                    posts.fetch_add(1, Ordering::Relaxed);
                    let prompt = body["input"]["prompt"].as_str().unwrap();
                    if prompt.starts_with("未收到任务编号") {
                        return Json(json!({"output":{"task_status":"PENDING"}}));
                    }
                    let id = if prompt.starts_with("让首帧中的物体转动") {
                        assert_eq!(body["model"], "wan2.6-i2v-flash");
                        assert_eq!(body["input"]["img_url"], first_frame);
                        "video-image"
                    } else {
                        assert!(prompt.starts_with("一台青色小机器人"));
                        assert_eq!(body["model"], "wan2.7-t2v");
                        assert!(body["input"].get("img_url").is_none());
                        "video-text"
                    };
                    Json(json!({"output":{"task_id":id,"task_status":"PENDING"}}))
                }
            }
        }))
        .route("/api/v1/tasks/{id}", get({
            let video_state = video_state.clone();
            move |axum::extract::Path(id): axum::extract::Path<String>| {
                let state = video_state.load(Ordering::Relaxed);
                async move {
                    if id == "video-image" && state == 0 {
                        return Json(json!({"output":{"task_id":id,"task_status":"RUNNING"}}));
                    }
                    let filename = if id == "video-image" && state == 1 { "bad.mp4" } else { "clip.mp4" };
                    let url = format!("http://{address}/{filename}?signature=fixture");
                    Json(json!({"output":{"task_id":id,"task_status":"SUCCEEDED","video_url":url}}))
                }
            }
        }))
        .route("/clip.mp4", get(|headers: HeaderMap| async move {
            assert!(headers.get(header::AUTHORIZATION).is_none());
            ([(header::CONTENT_TYPE, "video/mp4")], MP4)
        }))
        .route("/bad.mp4", get(|| async { &MP4[..24] }));
    let upstream = tokio::spawn(axum::serve(vendor, upstream).into_future());
    let client = reqwest::Client::new();
    let (base, stop, edge) = start(root).await?;
    let capabilities = fetch(&client, &base, "/capabilities").await?;
    assert_eq!(capabilities["models"], json!([]));
    assert_eq!(capabilities["workflows"][0]["video_generation"], true);
    assert_eq!(
        capabilities["video_models"],
        json!(["dashscope-video/wan-image", "dashscope-video/wan-text"])
    );

    let text = json!({"workflow":"video-generation","prompt":"一台青色小机器人"});
    let invalid = json!({
        "workflow":"video-generation", "prompt":"错误附件",
        "attachments":[{"name":"note.txt","text":"text"}],
    });
    mutate(
        &client,
        &base,
        "/runs",
        "bad-video-input",
        Some(&invalid),
        StatusCode::BAD_REQUEST,
    )
    .await?;
    assert_eq!(posts.load(Ordering::Relaxed), 0);

    let first = mutate(
        &client,
        &base,
        "/runs",
        "wan-video-text",
        Some(&text),
        StatusCode::ACCEPTED,
    )
    .await?;
    let first_path = format!("/runs/{}", first["id"].as_str().unwrap());
    assert_eq!(first["model"], "dashscope-video/wan-text");
    assert_eq!(
        wait_for(&client, &base, &first_path, "status", "complete").await?["artifacts"][0]["video"]
            ["length"],
        MP4.len()
    );

    let unknown = json!({"workflow":"video-generation","prompt":"未收到任务编号"});
    let run = mutate(
        &client,
        &base,
        "/runs",
        "wan-video-no-ack",
        Some(&unknown),
        StatusCode::ACCEPTED,
    )
    .await?;
    let unknown_path = format!("/runs/{}", run["id"].as_str().unwrap());
    let failed = wait_for(&client, &base, &unknown_path, "status", "failed").await?;
    assert_eq!(failed["video_resume"], false);
    mutate(
        &client,
        &base,
        &format!("{unknown_path}/resume"),
        "wan-no-ack-resume",
        None,
        StatusCode::BAD_REQUEST,
    )
    .await?;

    let input = json!({
        "workflow":"video-generation", "prompt":"让首帧中的物体转动",
        "attachments":[{"name":"first.png","data_base64":png}],
    });
    let second = mutate(
        &client,
        &base,
        "/runs",
        "wan-video-image",
        Some(&input),
        StatusCode::ACCEPTED,
    )
    .await?;
    let path = format!("/runs/{}", second["id"].as_str().unwrap());
    assert_eq!(second["model"], "dashscope-video/wan-image");
    let active = wait_for(&client, &base, &path, "pending_step", "上游视频任务生成").await?;
    assert_eq!(active["video_generation"], true);
    stop.send(()).unwrap();
    edge.await??;

    let (base, stop, edge) = start(root).await?;
    assert_eq!(fetch(&client, &base, &path).await?["video_resume"], true);
    let replay = mutate(
        &client,
        &base,
        "/runs",
        "wan-video-image",
        Some(&input),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(replay["id"], second["id"]);
    let resume = format!("{path}/resume");
    video_state.store(1, Ordering::Relaxed);
    mutate(
        &client,
        &base,
        &resume,
        "wan-video-bad-result",
        None,
        StatusCode::OK,
    )
    .await?;
    let failed = wait_for(&client, &base, &path, "status", "failed").await?;
    assert_eq!(failed["video_resume"], true);
    assert_eq!(failed["artifacts"], json!([]));
    video_state.store(2, Ordering::Relaxed);
    mutate(
        &client,
        &base,
        &resume,
        "wan-video-resume",
        None,
        StatusCode::OK,
    )
    .await?;
    let complete = wait_for(&client, &base, &path, "status", "complete").await?;
    assert_eq!(complete["artifacts"][0]["video"]["mime"], "video/mp4");
    assert_eq!(posts.load(Ordering::Relaxed), 3);
    stop.send(()).unwrap();
    edge.await??;

    fs::rename(workflow, root.join("disabled-video-generation"))?;
    fs::rename(model, root.join("disabled-dashscope-video"))?;
    let (base, stop, edge) = start(root).await?;
    let file = format!("{base}{path}/artifacts/1");
    let head = client
        .head(&file)
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(head.headers()[header::CONTENT_TYPE], "video/mp4");
    let response = client
        .get(&file)
        .bearer_auth(KEY)
        .header(header::IF_RANGE, &head.headers()[header::ETAG])
        .header(header::RANGE, "bytes=100-")
        .send()
        .await?;
    assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(&response.bytes().await?[..], &MP4[100..]);
    stop.send(()).unwrap();
    edge.await??;
    upstream.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn image_workflow_persists_outputs_and_does_not_replay_billed_requests() -> Result<()> {
    let fixture = tempfile::tempdir()?;
    let root = fixture.path();
    let directory = root.join("plugins/image-generation");
    fs::create_dir_all(&directory)?;
    fs::write(
        directory.join("plugin.toml"),
        include_str!("../../../../examples/image-generation/plugin.toml"),
    )?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\na-image=[{{provider='local',model='image-fixture',image_generation=true}}]\nz-chat=[{{provider='local',model='chat-fixture'}}]",
            listener.local_addr()?,
        ),
    )?;
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(8, 4, image::Rgb([10, 80, 90]))
        .write_to(&mut png, image::ImageFormat::Png)?;
    let png = png.into_inner();
    let result = json!({"data":[{"b64_json":STANDARD.encode(&png)}]});
    let requests = Arc::new(AtomicUsize::new(0));
    let dispatched = Arc::new(Notify::new());
    let return_image = Arc::new(Notify::new());
    let upstream = Router::new().route(
        "/v1/images/generations",
        post({
            let (requests, dispatched, return_image) =
                (requests.clone(), dispatched.clone(), return_image.clone());
            move |Json(body): Json<Value>| {
                let (requests, dispatched, return_image, result) = (
                    requests.clone(),
                    dispatched.clone(),
                    return_image.clone(),
                    result.clone(),
                );
                async move {
                    assert_eq!(body["model"], "image-fixture");
                    assert_eq!(body["n"], 1);
                    assert!(body.get("messages").is_none());
                    requests.fetch_add(1, Ordering::Relaxed);
                    dispatched.notify_one();
                    if body["prompt"].as_str().unwrap().starts_with("中断") {
                        std::future::pending::<()>().await;
                    }
                    return_image.notified().await;
                    Json(result)
                }
            }
        }),
    );
    let mock = tokio::spawn(axum::serve(listener, upstream).into_future());
    let (base, stop, handler) = start(root).await?;
    let phone = reqwest::Client::new();
    let capabilities = fetch(&phone, &base, "/capabilities").await?;
    assert_eq!(capabilities["default_model"], "z-chat");
    assert_eq!(capabilities["image_models"], json!(["a-image"]));
    assert_eq!(capabilities["workflows"][0]["image_generation"], true);

    let input = json!({"prompt":"生成样图","workflow":"image-generation"});
    let started = mutate(
        &phone,
        &base,
        "/runs",
        "image",
        Some(&input),
        StatusCode::ACCEPTED,
    )
    .await?;
    let path = format!("/runs/{}", started["id"].as_str().unwrap());
    tokio::time::timeout(Duration::from_secs(5), dispatched.notified()).await?;
    let running = fetch(&phone, &base, &path).await?;
    assert_eq!(running["pending_step"], "图片生成 local / image-fixture");
    let writer = rusqlite::Connection::open(root.join("history.sqlite3"))?;
    writer.execute_batch("BEGIN IMMEDIATE")?;
    return_image.notify_one();
    tokio::time::timeout(Duration::from_secs(6), async {
        loop {
            if fetch(&phone, &base, &path).await?["persistence_pending"] == true {
                break Ok::<_, anyhow::Error>(());
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await??;
    writer.execute_batch("ROLLBACK")?;
    drop(writer);
    let finished = wait_for(&phone, &base, &path, "status", "complete").await?;
    assert_eq!(finished["artifacts"][0]["image"]["mime"], "image/png");
    assert_eq!(finished["artifacts"][0]["image"]["length"], png.len());
    assert!(finished["artifacts"][0]["image"].get("data").is_none());
    let file = format!("{base}{path}/artifacts/1");
    assert_eq!(
        phone.get(&file).send().await?.status(),
        StatusCode::UNAUTHORIZED
    );
    let (_, token) = pair(&phone, &base, "手机预览").await?;
    let response = phone
        .get(&file)
        .bearer_auth(&token)
        .header(header::RANGE, "bytes=0-7")
        .send()
        .await?;
    assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(response.headers()[header::CONTENT_TYPE], "image/png");
    assert_eq!(&response.bytes().await?[..], &png[..8]);
    assert_eq!(
        mutate(
            &phone,
            &base,
            "/runs",
            "image",
            Some(&input),
            StatusCode::OK
        )
        .await?["id"],
        started["id"]
    );

    let interrupted = mutate(
        &phone,
        &base,
        "/runs",
        "interrupt-image",
        Some(&json!({
            "prompt":"中断这次生成", "workflow":"image-generation"
        })),
        StatusCode::ACCEPTED,
    )
    .await?;
    let interrupted = format!("/runs/{}", interrupted["id"].as_str().unwrap());
    tokio::time::timeout(Duration::from_secs(5), dispatched.notified()).await?;
    mutate(
        &phone,
        &base,
        &format!("{interrupted}/cancel"),
        "cancel-image",
        None,
        StatusCode::OK,
    )
    .await?;
    let rejected = mutate(
        &phone,
        &base,
        &format!("{interrupted}/resume"),
        "resume-image",
        None,
        StatusCode::BAD_REQUEST,
    )
    .await?;
    assert!(rejected.to_string().contains("可能已生成结果或计费"));
    assert_eq!(requests.load(Ordering::Relaxed), 2);

    stop.send(()).unwrap();
    handler.await??;
    let (base, stop, handler) = start(root).await?;
    let response = phone
        .get(format!("{base}{path}/artifacts/1"))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(&response.bytes().await?[..], png);
    stop.send(()).unwrap();
    handler.await??;
    mock.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn installed_skill_keeps_its_reference_snapshot_during_handoff() -> Result<()> {
    const ORIGINAL: &str = "原版纪要格式\n先列决定，再列待办。";
    const REFERENCE: &str = "references/format/agenda.md";
    let fixture = tempfile::tempdir()?;
    let root = fixture.path();
    fs::create_dir(root.join("plugins"))?;
    let source = root.join("SKILL.md");
    let document = include_str!("../../../../examples/meeting-notes/SKILL.md")
        .replace("---\n\n#", "allowed-tools: Bash\n---\n\n#")
        .replace('\n', "\r\n");
    fs::write(&source, format!("\u{feff}{document}"))?;
    assert_eq!(
        plugins::market::install_skill(root, &source)?,
        "meeting-notes"
    );
    assert!(plugins::market::install_skill(root, &source).is_err());
    fs::create_dir_all(root.join("references/format"))?;
    fs::write(root.join(REFERENCE), ORIGINAL)?;
    fs::write(
        root.join("references/install.sh"),
        "echo outside-the-tool-catalog",
    )?;
    assert_eq!(
        plugins::market::install_skill(root, &source)?,
        "meeting-notes"
    );
    let package = root.join("plugins/meeting-notes");
    assert_eq!(fs::read_to_string(package.join(REFERENCE))?, ORIGINAL);
    assert!(!package.join("references/install.sh").exists());
    assert!(plugins::market::install_skill(root, &source).is_err());
    let execution = tempfile::tempdir()?;
    let executor = execution.path();
    fs::create_dir(executor.join("plugins"))?;
    plugins::market::install_skill(executor, &source)?;
    fs::write(
        executor.join("plugins/meeting-notes").join(REFERENCE),
        "另一设备已更新这份参考资料。",
    )?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let models = format!(
        "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='fixture',tools=true}}]",
        listener.local_addr()?
    );
    fs::write(root.join("models.toml"), &models)?;
    fs::write(executor.join("models.toml"), &models)?;
    let first = Arc::new(Notify::new());
    let starts = Arc::new(AtomicUsize::new(0));
    let citation = format!(
        "mocon-context:1/{:x}/2",
        Sha256::digest(ORIGINAL.as_bytes())
    );
    let upstream = Router::new().route(
        "/v1/chat/completions",
        post({
            let (first, citation) = (first.clone(), citation.clone());
            move |Json(body): Json<Value>| {
                let (first, starts, citation) = (first.clone(), starts.clone(), citation.clone());
                async move {
                    let messages = body["messages"].as_array().unwrap();
                    let user = messages.iter().find(|message| message["role"] == "user").unwrap()["content"].as_str().unwrap();
                    let selected = user.starts_with("选择技能");
                    let system = messages[0]["content"].as_str().unwrap();
                    assert_eq!(system.contains("从用户提供的会议记录提取已确认的决定"), selected);
                    assert!(!system.contains("allowed-tools:"));
                    let tools = body["tools"].as_array().unwrap();
                    assert!(tools.iter().all(|tool| matches!(tool["function"]["name"].as_str(), Some("draft_artifact" | run::READ_PROJECT_CONTEXT))));
                    assert_eq!(tools.iter().any(|tool| tool["function"]["name"] == run::READ_PROJECT_CONTEXT), selected);
                    assert_eq!(user.contains(REFERENCE), selected);
                    assert!(!user.contains("先列决定") && !system.contains("先列决定"));
                    let content = if !selected {
                        "通用回复".into()
                    } else if let Some(tool) = messages.iter().find(|message| message["tool_call_id"] == "read-reference") {
                        let content = tool["content"].as_str().unwrap();
                        assert!(content.contains("2\t先列决定，再列待办。") && !content.contains("已更新"));
                        format!("[格式依据]({citation})")
                    } else if starts.fetch_add(1, Ordering::Relaxed) == 0 {
                        first.notify_one();
                        std::future::pending().await
                    } else {
                        return Json(json!({"choices":[{"finish_reason":"tool_calls","message":{"tool_calls":[
                            {"id":"read-reference","function":{"name":run::READ_PROJECT_CONTEXT,"arguments":"{\"index\":1}"}}
                        ]}}]}));
                    };
                    Json(json!({"choices":[{"finish_reason":"stop","message":{"content":content}}]}))
                }
            }
        }),
    );
    let mock = tokio::spawn(axum::serve(listener, upstream).into_future());
    let phone = reqwest::Client::new();
    let marker = package.join(".mocon-disabled");
    fs::write(&marker, [])?;
    let (base, stop, handler) = start(root).await?;
    assert_eq!(
        fetch(&phone, &base, "/capabilities").await?["workflows"],
        json!([])
    );
    mutate(
        &phone,
        &base,
        "/runs",
        "disabled-skill",
        Some(&json!({"prompt":"选择技能","workflow":"meeting-notes"})),
        StatusCode::BAD_REQUEST,
    )
    .await?;
    stop.send(()).unwrap();
    handler.await??;
    fs::remove_file(marker)?;
    assert_eq!(fs::read_to_string(package.join(REFERENCE))?, ORIGINAL);
    let (base, stop, handler) = start(root).await?;
    let capabilities = fetch(&phone, &base, "/capabilities").await?;
    assert_eq!(capabilities["workflows"][0]["id"], "meeting-notes");
    assert_eq!(
        capabilities["workflows"][0]["description"],
        "将会议记录整理成会议纪要，列出已确认的决定、待办和需要补充的信息。 适用于会议笔记或文字转录稿。"
    );
    let generic = mutate(
        &phone,
        &base,
        "/runs",
        "generic",
        Some(&json!({"prompt":"通用任务","generic":true})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let generic_path = format!("/runs/{}", generic["id"].as_str().unwrap());
    assert_eq!(
        wait_for(&phone, &base, &generic_path, "status", "complete").await?["reply"],
        "通用回复"
    );
    let (worker_id, worker_key) = pair(&phone, &base, "Skill worker").await?;
    let worker = worker::Worker::open(executor, base.trim_end_matches("/v1"), worker_key)?;
    assert!(worker.poll().await?.is_none());
    let run = mutate(
        &phone,
        &base,
        "/runs",
        "skill",
        Some(&json!({"prompt":"选择技能","workflow":"meeting-notes"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let path = format!("/runs/{}", run["id"].as_str().unwrap());
    tokio::time::timeout(Duration::from_secs(5), first.notified()).await?;
    let current = fetch(&phone, &base, &path).await?;
    assert_eq!(current["project_context"]["files"][0]["name"], REFERENCE);
    mutate(
        &phone,
        &base,
        &format!("{path}/handoff"),
        "skill-handoff",
        Some(&json!({
            "target_device_id":worker_id,"expected_rev":current["revision"]
        })),
        StatusCode::ACCEPTED,
    )
    .await?;
    let work = worker.poll().await?.context("执行节点没有收到技能任务")?;
    tokio::time::timeout(Duration::from_secs(8), worker.execute(work)).await??;
    let finished = wait_for(&phone, &base, &path, "status", "complete").await?;
    assert!(finished["reply"].as_str().unwrap().contains(&citation));
    assert_eq!(
        fetch(&phone, &base, &format!("{path}/source?ref={citation}")).await?["text"],
        "先列决定，再列待办。"
    );
    stop.send(()).unwrap();
    handler.await??;
    mock.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn paired_code_patch_uses_the_selected_git_commit_on_a_worker() -> Result<()> {
    const FILE: &str = "src/answer.rs";
    const SOURCE: &str = "pub fn answer() -> u32 {\n    41\n}\n";
    const NEW_FILE: &str = "tests/generated/check_answer.py";
    const TEST_SOURCE: &str = "from pathlib import Path\nassert '    42' in Path('src/answer.rs').read_text().splitlines()\n";
    let home = tempfile::tempdir()?;
    let worker = tempfile::tempdir()?;
    let repo = home.path().join("repo");
    fs::create_dir_all(repo.join("src"))?;
    fs::write(repo.join(FILE), SOURCE)?;
    fs::write(
        repo.join("verify.py"),
        r#"
import os
import runpy
import socket
import sys
import time
from pathlib import Path
assert Path("src/answer.rs").read_text() == "pub fn answer() -> u32 {\n    42\n}\n"
runpy.run_path("tests/generated/check_answer.py")
assert not Path(".git").exists()
assert not Path("/mnt/c").exists()
assert not Path("/home").exists()
assert "WSL_INTEROP" not in os.environ
assert "MOCON_TEST_SECRET" not in os.environ
assert {name for _, name in socket.if_nameindex()} == {"lo"}
print("pinned patch and sandbox boundaries verified")
if len(sys.argv) > 1:
    time.sleep(1)
    print("configured project test failed")
    sys.exit(3)
"#,
    )?;
    let git = |args: &[&str]| -> Result<String> {
        let output = std::process::Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args(args)
            .output()?;
        anyhow::ensure!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        Ok(String::from_utf8(output.stdout)?.trim().into())
    };
    git(&["init", "-q"])?;
    git(&["-c", "core.autocrlf=false", "add", "--", FILE, "verify.py"])?;
    git(&[
        "-c",
        "user.name=Mocon",
        "-c",
        "user.email=mocon@example.invalid",
        "-c",
        "commit.gpgsign=false",
        "-c",
        "core.hooksPath=.git/no-hooks",
        "commit",
        "-qm",
        "baseline",
    ])?;
    let revision = git(&["rev-parse", "HEAD"])?;
    fs::write(repo.join(FILE), "unsaved working-tree edit\n")?;
    let pack = home.path().join("plugins/tutorial-source");
    fs::create_dir_all(&pack)?;
    let sandbox = std::env::var("MOCON_TEST_PATCH_BWRAP").ok();
    let mut verification = String::new();
    if let Some(binary) = &sandbox {
        verification = format!("\n[verify]\nargv=['python3','verify.py']\nbubblewrap={binary:?}");
        if let Ok(distro) = std::env::var("MOCON_TEST_PATCH_WSL") {
            verification.push_str(&format!("\nwsl_distribution={distro:?}"));
        }
    }
    fs::write(
        pack.join("context-pack.toml"),
        format!(
            "version=1\ntitle='Tutorial'\nrevision='{revision}'\nrepository={:?}\nworkflows=['code-patch']\nfiles=['{FILE}']\nnew_files=['{NEW_FILE}']{verification}",
            repo.to_str().unwrap()
        ),
    )?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    for (profile, model) in [(home.path(), "home"), (worker.path(), "worker")] {
        let plugin = profile.join("plugins/code-patch");
        fs::create_dir_all(&plugin)?;
        fs::write(
            plugin.join("plugin.toml"),
            include_str!("../../../../plugins/code-patch/plugin.toml"),
        )?;
        fs::write(
            profile.join("models.toml"),
            format!(
                "[providers.local]\nbase_url='http://{address}/v1'\n[routes]\nlocal=[{{provider='local',model='{model}',tools=true}}]"
            ),
        )?;
    }
    let started = Arc::new(Notify::new());
    let verify_at_home = sandbox.is_some();
    let fixture = Router::new().route("/v1/chat/completions", post({
        let started = started.clone();
        move |Json(body): Json<Value>| {
            let started = started.clone();
            async move {
                let messages = body["messages"].as_array().unwrap();
                let local = body["model"] == "home";
                if local && !messages.iter().any(|message| {
                    message["role"] == "user" && message["content"].as_str()
                        .is_some_and(|text| text.starts_with("在家庭节点把答案改成 42"))
                }) {
                    started.notify_one();
                    return std::future::pending::<Json<Value>>().await;
                }
                let last = messages.last().unwrap();
                let call = match last["tool_call_id"].as_str() {
                    None => ("read-source", run::READ_PROJECT_CONTEXT, json!({"index":1})),
                    Some("read-source" | "out-of-scope")
                        if local || verify_at_home && last["tool_call_id"] == "out-of-scope" =>
                    {
                        if !local {
                            assert!(last["content"].as_str().unwrap().contains("只能修改已选文本文件"));
                        }
                        ("failing-patch", "draft_artifact", json!({
                            "name":"failing.patch",
                            "edits":[{"path":FILE,"before":"    41","after":"    43"}],
                        }))
                    }
                    Some("read-source") => {
                        assert!(last["content"].as_str().unwrap().contains("41"));
                        assert!(!last["content"].as_str().unwrap().contains("unsaved"));
                        ("out-of-scope", "draft_artifact", json!({
                            "name":"changes.patch",
                            "edits":[{"path":"src/unselected.rs","before":"","after":"    42"}],
                        }))
                    }
                    Some("out-of-scope" | "failing-patch") => {
                        let feedback = last["content"].as_str().unwrap();
                        if last["tool_call_id"] == "failing-patch" {
                            assert!(feedback.contains("候选补丁未通过项目测试"), "{feedback}");
                            assert!(feedback.contains("AssertionError"), "{feedback}");
                        } else {
                            assert!(feedback.contains("只能修改已选文本文件"), "{feedback}");
                        }
                        ("save-patch", "draft_artifact", json!({
                            "name":"changes.patch",
                            "edits":[{"path":FILE,"before":"    41","after":"    42"},
                                     {"path":NEW_FILE,"before":"","after":TEST_SOURCE}],
                        }))
                    }
                    Some("save-patch") => {
                        let feedback = last["content"].as_str().unwrap();
                        assert!(feedback.contains("适用性检查通过"), "{feedback}");
                        if verify_at_home {
                            assert!(feedback.contains("隔离项目测试通过"), "{feedback}");
                            assert!(feedback.contains("patch-test-1.txt"), "{feedback}");
                        }
                        ("repeat-patch", "draft_artifact", json!({
                            "name":"changes.patch",
                            "edits":[{"path":FILE,"before":"    41","after":"    42"},
                                     {"path":NEW_FILE,"before":"","after":TEST_SOURCE}],
                        }))
                    }
                    Some("repeat-patch") => {
                        assert!(last["content"].as_str().unwrap().contains("已保存相同内容"));
                        return Json(json!({"choices":[{"finish_reason":"stop","message":{"content":"候选补丁已保存。"}}]}));
                    }
                    Some(other) => panic!("unexpected tool call {other}"),
                };
                Json(json!({"choices":[{"finish_reason":"tool_calls","message":{"tool_calls":[{
                    "id":call.0,"function":{"name":call.1,"arguments":call.2.to_string()}
                }]}}]}))
            }
        }
    }));
    let mock = tokio::spawn(axum::serve(listener, fixture).into_future());
    let (base, stop, server) = start(home.path()).await?;
    let client = reqwest::Client::new();
    let (_, phone) = pair(&client, &base, "Code review phone").await?;
    let (device, token) = pair(&client, &base, "Code review worker").await?;
    let pc = worker::Worker::open(worker.path(), base.trim_end_matches("/v1"), token.clone())?;
    assert!(pc.poll().await?.is_none());
    let started_run = loopback::mutate(
        client.post(format!("{base}/runs")).bearer_auth(&phone),
        "code-from-phone",
        Some(&json!({"prompt":"把答案改成 42 并新增一个校验脚本","workflow":"code-patch"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    tokio::time::timeout(Duration::from_secs(8), started.notified()).await?;
    let route = format!("/runs/{}", started_run["id"].as_str().unwrap());
    let running = fetch(&client, &base, &route).await?;
    assert_eq!(running["project_context"]["revision"], revision);
    assert_eq!(running["project_context"]["new_files"], json!([NEW_FILE]));
    mutate(
        &client,
        &base,
        &format!("{route}/handoff"),
        "code-to-worker",
        Some(&json!({"target_device_id":device,"expected_rev":running["revision"]})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let work = pc
        .poll()
        .await?
        .context("worker did not receive the pinned code task")?;
    assert_eq!(work.run_id, started_run["id"]);
    assert_eq!(work.verify_code_patch, verify_at_home);
    let proof = pc.lease(&work);
    let attempt = |token: &str| {
        client
            .post(format!("{base}/worker/verify-patch"))
            .bearer_auth(token)
            .json(&json!({"lease":proof, "name":"changes.patch", "patch":"candidate"}))
    };
    assert_eq!(attempt(&phone).send().await?.status(), StatusCode::CONFLICT);
    let allowance = if verify_at_home { 100 } else { 12 };
    tokio::time::timeout(Duration::from_secs(allowance), pc.execute(work)).await??;
    let completed = wait_for(&client, &base, &route, "status", "complete").await?;
    assert_eq!(attempt(&token).send().await?.status(), StatusCode::CONFLICT);
    assert_eq!(completed["task_id"], started_run["task_id"]);
    assert_eq!(
        completed["artifacts"].as_array().unwrap().len(),
        1 + usize::from(verify_at_home)
    );
    assert_eq!(completed["artifacts"][0]["name"], "changes.patch");
    let saved = client
        .get(format!("{base}{route}/artifacts/1"))
        .bearer_auth(&phone)
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    assert!(saved.starts_with("diff --git a/src/answer.rs b/src/answer.rs\n"));
    assert!(saved.contains("-    41\n+    42\n"));
    assert!(saved.contains(&format!("+++ b/{NEW_FILE}\n")) && saved.contains("--- /dev/null\n"));
    if verify_at_home {
        assert_eq!(completed["artifacts"][1]["name"], "patch-test-1.txt");
        let log = client
            .get(format!("{base}{route}/artifacts/2"))
            .bearer_auth(&phone)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;
        assert!(log.contains("隔离项目测试 通过"), "{log}");
        assert!(
            log.contains("pinned patch and sandbox boundaries verified"),
            "{log}"
        );
        assert!(log.contains(&revision), "{log}");
        assert!(
            log.contains(&format!("{:x}", Sha256::digest(saved.as_bytes()))),
            "{log}"
        );
    }
    let verify = |rev| {
        client
            .post(format!("{base}{route}/verify-patch"))
            .bearer_auth(&phone)
            .json(&json!({"artifact":1, "expected_rev":rev}))
    };
    assert_eq!(
        verify(&running["revision"]).send().await?.status(),
        StatusCode::CONFLICT
    );
    let checked = verify(&completed["revision"]).send().await?;
    let status = checked.status();
    let body = checked.text().await?;
    if sandbox.is_some() {
        assert_eq!(status, StatusCode::OK, "{body}");
        let report: Value = serde_json::from_str(&body)?;
        assert_eq!(report["passed"], true, "{report}");
        assert_eq!(report["run"]["id"], started_run["id"]);
        assert_eq!(report["run"]["artifacts"][1]["name"], "patch-test-1.txt");
        let log = client
            .get(format!("{base}{route}/artifacts/2"))
            .bearer_auth(&phone)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;
        assert!(log.contains("pinned patch and sandbox boundaries verified"));
        let local_run = loopback::mutate(
            client.post(format!("{base}/runs")).bearer_auth(&phone),
            "code-verified-at-home",
            Some(&json!({"prompt":"在家庭节点把答案改成 42","workflow":"code-patch"})),
            StatusCode::ACCEPTED,
        )
        .await?;
        let local_route = format!("/runs/{}", local_run["id"].as_str().unwrap());
        let local = wait_for(&client, &base, &local_route, "status", "complete").await?;
        assert_eq!(local["artifacts"].as_array().unwrap().len(), 2, "{local}");
        assert_eq!(local["artifacts"][0]["name"], "changes.patch");
        assert_eq!(local["artifacts"][1]["name"], "patch-test-1.txt");
        let local_patch = client
            .get(format!("{base}{local_route}/artifacts/1"))
            .bearer_auth(&phone)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;
        let local_log = client
            .get(format!("{base}{local_route}/artifacts/2"))
            .bearer_auth(&phone)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;
        assert_eq!(saved, local_patch);
        assert!(local_log.contains("隔离项目测试 通过"), "{local_log}");
        assert!(
            local_log.contains("pinned patch and sandbox boundaries verified"),
            "{local_log}"
        );
        assert!(local_log.contains(&revision), "{local_log}");
        assert!(
            local_log.contains(&format!("{:x}", Sha256::digest(local_patch.as_bytes()))),
            "{local_log}"
        );
        let manifest = pack.join("context-pack.toml");
        let settings = fs::read_to_string(&manifest)?.replace(
            "argv=['python3','verify.py']",
            "argv=['python3','verify.py','fail']",
        );
        fs::write(manifest, settings)?;
        let error = verify(&report["run"]["revision"])
            .timeout(Duration::from_millis(350))
            .send()
            .await
            .unwrap_err();
        assert!(error.is_timeout());
        tokio::time::timeout(Duration::from_secs(45), async {
            loop {
                let refreshed = fetch(&client, &base, &route).await?;
                assert_eq!(refreshed["artifacts"].as_array().unwrap().len(), 2);
                let log = refreshed["artifacts"][1]["content"].as_str().unwrap();
                if refreshed["revision"] != report["run"]["revision"] {
                    assert!(log.contains("隔离项目测试 失败"), "{log}");
                    assert!(log.contains("configured project test failed"), "{log}");
                    return Ok::<(), anyhow::Error>(());
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await??;
    } else {
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        assert!(body.contains("未配置隔离测试命令"), "{body}");
    }
    assert_eq!(
        fs::read_to_string(repo.join(FILE))?,
        "unsaved working-tree edit\n"
    );
    assert_eq!(git(&["rev-parse", "HEAD"])?, revision);
    let new_path = repo.join(NEW_FILE);
    assert!(!new_path.exists());
    let writeback = format!("{base}{route}/artifacts/1/writeback");
    let preview = || client.get(&writeback).bearer_auth(KEY);
    let confirm = |approval: &Value| client.post(&writeback).bearer_auth(KEY).json(approval);
    assert_eq!(
        client
            .get(&writeback)
            .bearer_auth(&phone)
            .send()
            .await?
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(preview().send().await?.status(), StatusCode::CONFLICT);
    git(&["add", "--", FILE])?;
    fs::write(repo.join(FILE), SOURCE)?;
    assert_eq!(preview().send().await?.status(), StatusCode::CONFLICT);
    git(&["restore", "--staged", "--", FILE])?;
    fs::write(repo.join("verify.py"), "unrelated staged content\n")?;
    git(&["add", "--", "verify.py"])?;
    fs::write(repo.join("verify.py"), "unrelated working copy\n")?;
    fs::write(repo.join(FILE), SOURCE.replace("41", "42"))?;
    fs::create_dir_all(new_path.parent().unwrap())?;
    fs::write(&new_path, "unrelated untracked file\n")?;
    assert_eq!(preview().send().await?.status(), StatusCode::CONFLICT);
    assert_eq!(fs::read_to_string(&new_path)?, "unrelated untracked file\n");
    fs::write(&new_path, TEST_SOURCE)?;
    assert_eq!(
        loopback::fetch(preview()).await?["state"],
        "already_present"
    );
    fs::remove_file(&new_path)?;
    fs::remove_dir(new_path.parent().unwrap())?;
    fs::remove_dir(repo.join("tests"))?;
    fs::write(repo.join(FILE), SOURCE)?;
    let approval = loopback::fetch(preview()).await?;
    assert_eq!(approval["state"], "ready");
    assert_eq!(approval["paths"], json!([FILE, NEW_FILE]));
    assert_eq!(approval["base_commit"], revision);
    assert_eq!(
        approval["patch_sha256"],
        format!("{:x}", Sha256::digest(saved.as_bytes()))
    );
    assert_eq!(fs::read_to_string(repo.join(FILE))?, SOURCE);
    let mut confirmation = json!({
        "confirm":true, "expected_rev":approval["expected_rev"], "base_commit":approval["base_commit"],
        "patch_sha256":approval["patch_sha256"], "destination":approval["destination"],
    });
    assert_eq!(
        client
            .post(&writeback)
            .bearer_auth(&phone)
            .json(&confirmation)
            .send()
            .await?
            .status(),
        StatusCode::FORBIDDEN,
    );
    confirmation["confirm"] = json!(false);
    assert_eq!(
        confirm(&confirmation).send().await?.status(),
        StatusCode::BAD_REQUEST
    );
    confirmation["confirm"] = json!(true);
    confirmation["expected_rev"] = running["revision"].clone();
    assert_eq!(
        confirm(&confirmation).send().await?.status(),
        StatusCode::CONFLICT
    );
    confirmation["expected_rev"] = approval["expected_rev"].clone();
    confirmation["destination"] = json!("different-worktree");
    assert_eq!(
        confirm(&confirmation).send().await?.status(),
        StatusCode::CONFLICT
    );
    confirmation["destination"] = approval["destination"].clone();
    assert_eq!(fs::read_to_string(repo.join(FILE))?, SOURCE);
    fs::create_dir_all(new_path.parent().unwrap())?;
    fs::write(&new_path, "created after approval\n")?;
    assert_eq!(
        confirm(&confirmation).send().await?.status(),
        StatusCode::CONFLICT
    );
    assert_eq!(fs::read_to_string(&new_path)?, "created after approval\n");
    assert_eq!(fs::read_to_string(repo.join(FILE))?, SOURCE);
    fs::remove_file(&new_path)?;
    fs::remove_dir(new_path.parent().unwrap())?;
    fs::remove_dir(repo.join("tests"))?;

    let written: Value = confirm(&confirmation)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(written["receipt"]["state"], "applied", "{written}");
    assert_eq!(
        fs::read_to_string(repo.join(FILE))?,
        SOURCE.replace("41", "42")
    );
    assert_eq!(git(&["rev-parse", "HEAD"])?, revision);
    assert_eq!(git(&["show", ":src/answer.rs"])?, SOURCE.trim_end());
    assert_eq!(fs::read_to_string(&new_path)?, TEST_SOURCE);
    assert_eq!(git(&["ls-files", "--", NEW_FILE])?, "");
    assert_eq!(git(&["show", ":verify.py"])?, "unrelated staged content");
    assert_eq!(
        fs::read_to_string(repo.join("verify.py"))?,
        "unrelated working copy\n"
    );
    let run = loopback::fetch(client.get(format!("{base}{route}")).bearer_auth(&phone)).await?;
    let artifacts = run["artifacts"].as_array().unwrap();
    let index = artifacts
        .iter()
        .position(|artifact| artifact["name"] == "patch-writeback-1.json")
        .unwrap();
    let audit = loopback::fetch(
        client
            .get(format!("{base}{route}/artifacts/{}", index + 1))
            .bearer_auth(&phone),
    )
    .await?;
    assert_eq!(audit, written["receipt"]);
    assert!(
        !audit
            .to_string()
            .contains(repo.file_name().unwrap().to_str().unwrap())
    );
    fs::write(repo.join(FILE), "later user edit\n")?;
    let replay: Value = confirm(&confirmation)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(replay["replayed"], true);
    assert_eq!(replay["receipt"], written["receipt"]);
    assert_eq!(fs::read_to_string(repo.join(FILE))?, "later user edit\n");
    stop.send(()).unwrap();
    server.await??;
    mock.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn edge_model_usage_observes_the_normal_completion() -> Result<()> {
    const FRAMES: &str = concat!(
        "data: {\"choices\":[{\"delta\":{\"content\":\"模型答复\"},\"finish_reason\":\"stop\"}]}\n\n",
        "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":24,\"completion_tokens\":5,\"total_tokens\":29,\"prompt_cache_hit_tokens\":16}}\n\n",
        "data: [DONE]\n\n",
    );
    let fixture = tempfile::tempdir()?;
    let root = fixture.path();
    let plugin = root.join("plugins/model-usage");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("model-usage.toml"),
        include_str!("../../../../examples/model-usage/model-usage.toml"),
    )?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='fixture'}}]\nverification=[{{provider='local',model='verification-fixture',tools=false}}]",
            listener.local_addr()?
        ),
    )?;
    let upstream = Router::new().route(
        "/v1/chat/completions",
        post(|Json(body): Json<Value>| async move {
            assert!(body.get("stream_options").is_none());
            ([(header::CONTENT_TYPE, "text/event-stream")], FRAMES)
        }),
    );
    let mock = tokio::spawn(axum::serve(listener, upstream).into_future());
    let phone = reqwest::Client::new();
    let (base, stop, handler) = start(root).await?;
    let run = mutate(
        &phone,
        &base,
        "/runs",
        "tracked",
        Some(&json!({"prompt":"查看用量","generic":true})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let path = format!("/runs/{}", run["id"].as_str().unwrap());
    assert_eq!(
        wait_for(&phone, &base, &path, "status", "complete").await?["reply"],
        "模型答复"
    );
    let usage = tokio::time::timeout(Duration::from_secs(6), async {
        loop {
            let report = fetch(&phone, &base, "/model-usage").await?;
            if report["models"][0]["responses"] == 1 {
                break Ok::<_, anyhow::Error>(report);
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await??;
    assert_eq!(usage["models"][0]["provider"], "local");
    assert_eq!(usage["models"][0]["model"], "fixture");
    assert_eq!(usage["models"][0]["with_usage"], 1);
    assert_eq!(usage["models"][0]["total_tokens"], 29);
    assert_eq!(usage["models"][0]["cache_read_tokens"], 16);
    assert_eq!(usage["models"][0]["cache_write_tokens"], Value::Null);
    assert_eq!(usage["models"][0]["cache_hits"], 1);
    assert_eq!(usage["models"][0]["cache_misses"], 0);
    assert_eq!(usage["models"][0]["cache_sample_read_tokens"], 16);
    assert_eq!(usage["models"][0]["cache_sample_input_tokens"], 24);
    assert_eq!(usage["models"][0]["first_text_samples"], 1);
    assert!(
        usage["models"][0]["first_text_total_ms"]
            .as_i64()
            .is_some_and(|ms| ms >= 0)
    );
    let probe = || {
        phone
            .post(format!("{base}/model-verification"))
            .json(&json!({"route":"verification"}))
    };
    assert_eq!(
        probe().bearer_auth(KEY).send().await?.status(),
        StatusCode::NOT_FOUND
    );
    let verification = root.join("plugins/model-verification");
    fs::create_dir_all(&verification)?;
    fs::write(
        verification.join("model-verification.toml"),
        include_str!("../../../../plugins/model-verification/model-verification.toml"),
    )?;
    mutate(
        &phone,
        &base,
        "/plugins/reload",
        "enable-model-verification",
        None,
        StatusCode::OK,
    )
    .await?;
    let (_, paired) = pair(&phone, &base, "检验权限的配对手机").await?;
    assert_eq!(
        probe().bearer_auth(paired).send().await?.status(),
        StatusCode::FORBIDDEN
    );
    let report: Value = probe()
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(report["protocol"], "openai-chat");
    assert!(
        report["request_url"]
            .as_str()
            .unwrap()
            .ends_with("/v1/chat/completions")
    );
    assert_eq!(report["chat"]["http_status"], 200);
    assert_eq!(report["chat"]["error"], Value::Null);
    assert_eq!(report["tools"], Value::Null);
    assert_eq!(
        fetch(&phone, &base, "/model-routes").await?["providers"]["local"]["attempts"],
        1
    );
    assert_eq!(
        fetch(&phone, &base, "/model-usage").await?["models"],
        usage["models"]
    );
    let recent = fetch(&phone, &base, "/model-usage?period=7d").await?;
    assert_eq!(recent["period"], "7d");
    assert_eq!(recent["models"], usage["models"]);
    let custom = fetch(
        &phone,
        &base,
        "/model-usage?period=custom&from=1970-01-01&to=9999-12-31&spikes=true",
    )
    .await?;
    assert_eq!(custom["models"], usage["models"]);
    assert_eq!(custom["spikes"], json!([]));
    assert_eq!(custom["from"], "1970-01-01");
    assert_eq!(
        phone
            .get(format!("{base}/model-usage?period=custom&from=2026-01-01"))
            .bearer_auth(KEY)
            .send()
            .await?
            .status(),
        StatusCode::BAD_REQUEST
    );
    let (_, token) = pair(&phone, &base, "手机").await?;
    assert_eq!(
        phone
            .get(format!("{base}/model-usage?period=7d"))
            .bearer_auth(&token)
            .send()
            .await?
            .status(),
        StatusCode::FORBIDDEN
    );
    stop.send(()).unwrap();
    handler.await??;
    let marker = plugin.join(".mocon-disabled");
    fs::write(&marker, b"")?;
    let (base, stop, handler) = start(root).await?;
    let untracked = mutate(
        &phone,
        &base,
        "/runs",
        "usage-plugin-paused",
        Some(&json!({"prompt":"停用期间继续对话","generic":true})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let path = format!("/runs/{}", untracked["id"].as_str().unwrap());
    wait_for(&phone, &base, &path, "status", "complete").await?;
    assert_eq!(
        phone
            .get(format!("{base}/model-usage"))
            .bearer_auth(KEY)
            .send()
            .await?
            .status(),
        StatusCode::NOT_FOUND
    );
    stop.send(()).unwrap();
    handler.await??;
    fs::remove_file(marker)?;
    let (base, stop, handler) = start(root).await?;
    assert_eq!(
        wait_for(&phone, &base, "/model-usage", "available", true).await?["models"],
        usage["models"]
    );
    stop.send(()).unwrap();
    handler.await??;
    mock.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn knowledge_pages_preserve_verified_evidence_and_maintain_backlinks() -> Result<()> {
    let fixture = tempfile::tempdir()?;
    let root = fixture.path();
    let knowledge = root.join("plugins/knowledge-pages");
    let research = root.join("plugins/deep-analysis");
    fs::create_dir_all(&knowledge)?;
    fs::create_dir_all(&research)?;
    fs::write(
        knowledge.join("knowledge-pages.toml"),
        include_str!("../../../../examples/knowledge-pages/knowledge-pages.toml"),
    )?;
    fs::write(
        research.join("plugin.toml"),
        include_str!("../../../../plugins/deep-analysis/plugin.toml"),
    )?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='knowledge-fixture',tools=true,vision=false}}]",
            listener.local_addr()?
        ),
    )?;
    let review_calls = Arc::new(AtomicUsize::new(0));
    let review_waiting = Arc::new(Notify::new());
    let review_continue = Arc::new(Notify::new());
    let router = Router::new().route("/v1/chat/completions", post({
        let review_calls = review_calls.clone();
        let review_waiting = review_waiting.clone();
        let review_continue = review_continue.clone();
        move |Json(input): Json<Value>| {
        let review_calls = review_calls.clone();
        let review_waiting = review_waiting.clone();
        let review_continue = review_continue.clone();
        async move {
        let last = input["messages"].as_array().unwrap().last().unwrap();
        if input["messages"].as_array().unwrap().iter().any(|message| {
            message["role"] == "user" && message["content"].as_str().is_some_and(|text| text.starts_with("复核采用后需要谁签字？"))
        }) {
            if last["role"] == "user" {
                return Json(json!({"choices":[{"finish_reason":"tool_calls","message":{"tool_calls":[
                    {"id":"resolution","function":{"name":"read_attachment","arguments":"{\"index\":1}"}}
                ]}}]}));
            }
            let snapshot = last["content"].as_str().unwrap();
            assert!(snapshot.contains("已复核结论") && snapshot.contains("仅需单人签字"));
            assert!(snapshot.contains("原结论（已复核）") && snapshot.contains("质量员需双人签字。"));
            return Json(json!({"choices":[{"finish_reason":"stop","message":{"content":"仅需单人签字。"}}]}));
        }
        if input["messages"].as_array().unwrap().iter().any(|message| {
            message["role"] == "user" && message["content"].as_str().is_some_and(|text| text.starts_with("复检需要谁签字？"))
        }) {
            if last["role"] == "user" {
                return Json(json!({"choices":[{"finish_reason":"tool_calls","message":{"tool_calls":[
                    {"id":"snapshot","function":{"name":"read_attachment","arguments":"{\"index\":1}"}}
                ]}}]}));
            }
            let snapshot = last["content"].as_str().unwrap();
            assert!(snapshot.contains("质量员需双人签字。") && snapshot.contains("反证"));
            assert!(snapshot.contains("何时开始执行？"));
            for private in ["等待启用日期", "复检计划", "仅需单人签字"] {
                assert!(!snapshot.contains(private), "{snapshot}");
            }
            return Json(json!({"choices":[{"finish_reason":"stop","message":{
                "content":"[质量员需双人签字。](mocon-attachment:1/10)"
            }}]}));
        }
        let offered = input["tools"].as_array().is_some_and(|tools| tools.iter().any(|tool| tool["function"]["name"] == deep_analysis::NAME));
        if let Some(prompt) = last["content"].as_str().and_then(|text| serde_json::from_str::<Value>(text).ok())
            && prompt["candidates"].is_array() {
            assert_eq!(prompt["subject"], "需要双人签字");
            assert_eq!(prompt["candidates"], json!([{"index":1,"text":"仅需单人签字"}]));
            let call = review_calls.fetch_add(1, Ordering::Relaxed);
            if call == 2 {
                review_waiting.notify_one();
                review_continue.notified().await;
            }
            let candidate_quote = if call == 1 { "伪造引文" } else { "单人签字" };
            let reply = json!({"decisions":[{"index":1,"relation":"conflict","subject_quote":"双人签字","candidate_quote":candidate_quote}]});
            return Json(json!({"choices":[{"finish_reason":"stop","message":{"content":reply.to_string()}}]}));
        }
        if offered && last["role"] == "user" {
            let old = last["content"].as_str().unwrap_or_default().contains("核对旧版签字规则");
            let (claim, evidence, counterevidence) = if old {
                ("仅需单人签字", "旧流程只需单人。", "质量员需双人签字。")
            } else { ("需要双人签字", "质量员需双人签字。", "旧流程只需单人。") };
            let analysis = json!({"findings":[{"claim":claim,"kind":"fact",
                "evidence":[{"source":1,"quote":evidence}],
                "counterevidence":[{"source":1,"quote":counterevidence}]}],"open_questions":["何时开始执行？"]});
            Json(json!({"choices":[{"finish_reason":"tool_calls","message":{"tool_calls":[{
               "id":"verify","function":{"name":deep_analysis::NAME,"arguments":analysis.to_string()}
            }]}}]}))
        } else {
            let content = if offered { "核对完成" } else { "归档正文：更换前台验收清单。" };
            Json(json!({"choices":[{"finish_reason":"stop","message":{"content":content}}]}))
        }
        }
        }
    }));
    let mock = tokio::spawn(axum::serve(listener, router).into_future());
    let client = reqwest::Client::new();
    let database = History::path(root)?;
    drop(History::open(&database)?);
    rusqlite::Connection::open(database)?.execute_batch(
        "ALTER TABLE knowledge_pages DROP COLUMN tags;
            ALTER TABLE knowledge_pages DROP COLUMN resolutions;",
    )?;
    let (base, stop, handler) = start(root).await?;
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["knowledge_pages"],
        true
    );
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["paired_knowledge_pages"],
        true
    );
    let (_, token) = pair(&client, &base, "手机知识页").await?;
    let endpoint = |base: &str, path: &str| format!("{base}{path}");
    let ordinary = mutate(
        &client,
        &base,
        "/runs",
        "ordinary",
        Some(&json!({"prompt":"问候", "generic":true})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let ordinary = format!("/runs/{}", ordinary["id"].as_str().unwrap());
    let ordinary_snapshot = wait_for(&client, &base, &ordinary, "status", "complete").await?;
    assert!(ordinary_snapshot["knowledge_available"].is_null());
    assert_eq!(
        client
            .put(endpoint(&base, &format!("{ordinary}/knowledge")))
            .bearer_auth(&token)
            .send()
            .await?
            .status(),
        StatusCode::BAD_REQUEST
    );
    let input = json!({"prompt":"核对签字规则","workflow":"deep-analysis",
        "attachments":[{"name":"质检.txt","text":"质检手册\n质量员需双人签字。\n旧流程只需单人。"}]});

    let mut pages = Vec::new();
    for (key, line, counter) in [
        ("one", 2, "旧流程只需单人。"),
        ("two", 3, "质量员需双人签字。"),
    ] {
        let mut input = input.clone();
        if line == 3 {
            input["prompt"] = json!("核对旧版签字规则");
        }
        let started = mutate(
            &client,
            &base,
            "/runs",
            key,
            Some(&input),
            StatusCode::ACCEPTED,
        )
        .await?;
        let run = format!("/runs/{}", started["id"].as_str().unwrap());
        let finished = wait_for(&client, &base, &run, "status", "complete").await?;
        assert_eq!(finished["knowledge_available"], true);
        let promote = client
            .put(endpoint(&base, &format!("{run}/knowledge")))
            .bearer_auth(&token);
        let page: Value = promote
            .try_clone()
            .unwrap()
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let again: Value = promote.send().await?.error_for_status()?.json().await?;
        assert_eq!(again["page"]["id"], page["page"]["id"]);
        assert_eq!(page["page"]["tags"], json!([]));
        let proof = &page["report"]["findings"][0]["evidence"][0];
        let citation = proof["reference"].as_str().unwrap();
        assert_eq!(citation, format!("mocon-attachment:1/{line}"));
        assert_eq!(
            loopback::fetch(
                client
                    .get(endpoint(&base, &format!("{run}/source")))
                    .query(&[("ref", citation)])
                    .bearer_auth(&token)
            )
            .await?["text"],
            proof["quote"]
        );
        assert_eq!(
            page["report"]["findings"][0]["counterevidence"][0]["quote"],
            counter
        );
        assert_eq!(page["report"]["open_questions"][0], "何时开始执行？");
        pages.push(page["page"]["id"].as_i64().unwrap());
    }
    let [first, second] = pages.as_slice() else {
        unreachable!()
    };
    let first_path = format!("/knowledge/{first}");
    let second_path = format!("/knowledge/{second}");
    let change = json!({"revision":1,"title":"签字规则","notes":"等待启用日期","links":[second],
        "tags":[" 复检计划 ", "QA"]});
    let edit = client
        .put(endpoint(&base, &first_path))
        .bearer_auth(&token)
        .json(&change);
    let revised: Value = edit
        .try_clone()
        .unwrap()
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(revised["page"]["revision"], 2);
    assert_eq!(revised["ask_available"], true);
    let tags = json!(["复检计划", "QA"]);
    assert_eq!(revised["page"]["tags"], tags);
    assert_eq!(edit.send().await?.status(), StatusCode::CONFLICT);
    let ask = |revision, key| {
        client
            .post(endpoint(&base, &format!("{first_path}/ask")))
            .bearer_auth(&token)
            .header("idempotency-key", key)
            .json(&json!({"revision":revision,"text":"复检需要谁签字？"}))
    };
    assert_eq!(
        ask(1, "stale-page").send().await?.status(),
        StatusCode::CONFLICT
    );
    let response = ask(2, "ask-page").send().await?;
    assert_eq!(response.status(), StatusCode::ACCEPTED);
    let run: Value = response.json().await?;
    assert_eq!(run["attachments"], json!([format!("知识页-{first}-v2.md")]));
    let path = format!("/runs/{}", run["id"].as_str().unwrap());
    let complete = wait_for(&client, &base, &path, "status", "complete").await?;
    assert!(
        complete["reply"]
            .as_str()
            .unwrap()
            .contains("mocon-attachment:1/10")
    );
    assert_eq!(
        loopback::fetch(
            client
                .get(endpoint(&base, &format!("{path}/source")))
                .bearer_auth(&token)
                .query(&[("ref", "mocon-attachment:1/10")])
        )
        .await?["text"],
        "质量员需双人签字。"
    );
    let replay = loopback::fetch(ask(2, "ask-page")).await?;
    assert_eq!(replay["id"], run["id"]);
    assert_eq!(replay["task_id"], run["task_id"]);
    assert_eq!(
        ask(1, "ask-page").send().await?.status(),
        StatusCode::CONFLICT
    );
    for invalid in [
        json!({"revision":2,"title":"不应写入","notes":"","links":[first],"tags":["更改"]}),
        json!({"revision":2,"title":"不应写入","notes":"","links":[],"tags":["QA","qa"]}),
    ] {
        assert_eq!(
            client
                .put(endpoint(&base, &first_path))
                .bearer_auth(KEY)
                .json(&invalid)
                .send()
                .await?
                .status(),
            StatusCode::BAD_REQUEST
        );
    }
    assert_eq!(
        fetch(&client, &base, &second_path).await?["backlinks"][0]["id"],
        *first
    );
    let search = |query: &str, before: Option<i64>| {
        let mut request = client
            .get(endpoint(&base, "/knowledge"))
            .bearer_auth(&token)
            .query(&[("q", query)]);
        if let Some(before) = before {
            request = request.query(&[("before", before)]);
        }
        loopback::fetch(request)
    };
    let quotes = search("旧流程只需单人", None).await?;
    assert_eq!(quotes["pages"].as_array().unwrap().len(), 2);
    assert_eq!(quotes["pages"][0]["id"], *second);
    assert_eq!(quotes["pages"][0]["matched_text"], "旧流程只需单人。");
    assert_eq!(quotes["pages"][1]["id"], *first);
    assert_eq!(quotes["pages"][1]["matched_text"], "旧流程只需单人。");
    let earlier = search("何时开始执行", Some(*second)).await?;
    assert_eq!(earlier["pages"].as_array().unwrap().len(), 1);
    assert_eq!(earlier["pages"][0]["id"], *first);
    assert_eq!(earlier["pages"][0]["matched_text"], "何时开始执行？");
    assert_eq!(search("#旧流程只需单人", None).await?["pages"], json!([]));
    assert_eq!(search("质检手册", None).await?["pages"], json!([]));
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["knowledge_review"],
        true
    );
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["knowledge_review_issues"],
        true
    );
    let issue_pages = |base: &str, query: &str| {
        loopback::fetch(
            client
                .get(endpoint(base, "/knowledge"))
                .bearer_auth(&token)
                .query(&[("q", query), ("issues_only", "true")]),
        )
    };
    assert_eq!(issue_pages(&base, "").await?["pages"], json!([]));
    let review = |mode| {
        client
            .post(endpoint(&base, &format!("{first_path}/2/review")))
            .bearer_auth(KEY)
            .json(&json!({"mode":mode}))
    };
    let sources: Value = review("sources")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(sources["sources"], json!([]));
    assert_eq!(issue_pages(&base, "").await?["pages"], json!([]));
    let compared: Value = review("claims")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(compared["findings"][0]["relation"], "conflict");
    let issues = issue_pages(&base, "质量员需双人签字").await?;
    assert_eq!(issues["pages"].as_array().unwrap().len(), 1);
    assert_eq!(issues["pages"][0]["id"], *first);
    assert_eq!(issues["pages"][0]["matched_text"], "质量员需双人签字。");
    assert_eq!(compared["findings"][0]["page"]["id"], *second);
    assert_eq!(compared["findings"][0]["candidate_claim"], "仅需单人签字");
    let conflicts = issue_pages(&base, "#QA").await?;
    assert_eq!(conflicts["pages"].as_array().unwrap().len(), 1);
    assert_eq!(conflicts["pages"][0]["id"], *first);
    assert_eq!(issue_pages(&base, "其他页面").await?["pages"], json!([]));
    assert!(sources["checked_at"].is_i64() && compared["checked_at"].is_i64());
    let read_reviews =
        |base: &str| loopback::fetch(client.get(endpoint(base, &first_path)).bearer_auth(&token));
    assert_eq!(
        read_reviews(&base).await?["reviews"],
        json!([compared, sources])
    );
    assert_eq!(
        review("claims").send().await?.status(),
        StatusCode::BAD_GATEWAY
    );
    assert_eq!(
        read_reviews(&base).await?["reviews"],
        json!([compared, sources])
    );
    let pending = tokio::spawn(review("claims").send());
    tokio::time::timeout(Duration::from_secs(5), review_waiting.notified()).await?;
    client
        .put(endpoint(&base, &second_path))
        .bearer_auth(KEY)
        .json(&json!({"revision":1,"title":"旧签字规则","notes":"旧版 QA","links":[],"tags":["QA 旧版"]}))
        .send()
        .await?
        .error_for_status()?;
    review_continue.notify_one();
    assert_eq!(pending.await??.status(), StatusCode::CONFLICT);
    assert_eq!(read_reviews(&base).await?["reviews"], json!([sources]));
    assert_eq!(issue_pages(&base, "").await?["pages"], json!([]));

    let resolve = |base: &str, revision| {
        client
            .put(endpoint(
                base,
                &format!("{first_path}/{revision}/resolution"),
            ))
            .bearer_auth(&token)
    };
    let resolution = |report: &Value| {
        let finding = &report["findings"][0];
        json!({"action":"adopt","choice":"compared_page","checked_at":report["checked_at"],
            "page_id":finding["page"]["id"], "page_revision":finding["page"]["revision"],
            "subject_claim":finding["subject_claim"], "candidate_claim":finding["candidate_claim"]})
    };
    assert_eq!(
        resolve(&base, 2)
            .json(&resolution(&compared))
            .send()
            .await?
            .status(),
        StatusCode::CONFLICT
    );
    let current = loopback::fetch(review("claims")).await?;
    let valid = resolution(&current);
    let mut forged = valid.clone();
    forged["candidate_claim"] = json!("未经核对的结论");
    assert_eq!(
        resolve(&base, 2).json(&forged).send().await?.status(),
        StatusCode::CONFLICT
    );
    assert_eq!(read_reviews(&base).await?["page"]["revision"], 2);
    let adopted = loopback::fetch(resolve(&base, 2).json(&valid)).await?;
    assert_eq!(adopted["page"]["revision"], 3);
    assert_eq!(adopted["resolutions"][0]["candidate_claim"], "仅需单人签字");
    assert_eq!(adopted["report"]["findings"][0]["claim"], "需要双人签字");
    assert_eq!(adopted["reviews"][0]["findings"], json!([]));
    assert_eq!(adopted["reviews"][1], sources);
    assert_eq!(issue_pages(&base, "").await?["pages"], json!([]));
    assert_eq!(
        resolve(&base, 2).json(&valid).send().await?.status(),
        StatusCode::CONFLICT
    );
    let follow_up = loopback::fetch(
        client
            .post(endpoint(&base, &format!("{first_path}/ask")))
            .bearer_auth(&token)
            .header("idempotency-key", "ask-adopted")
            .json(&json!({"revision":3,"text":"复核采用后需要谁签字？"})),
    )
    .await?;
    let follow_up_path = format!("/runs/{}", follow_up["id"].as_str().unwrap());
    assert_eq!(
        wait_for(&client, &base, &follow_up_path, "status", "complete").await?["reply"],
        "仅需单人签字。"
    );

    {
        let history = History::open(&History::path(root)?)?;
        let page = history.knowledge_page(*second)?.unwrap().summary;
        let mut missing: run::knowledge_review::Report = serde_json::from_value(json!({
            "mode":"sources","checked_at":jiff::Timestamp::now().as_second(),"skipped":0,
            "sources":[{"url":"https://example.org/rules","body_status":"changed",
                       "quotes":[{"quote":"旧流程只需单人。","status":"missing"}]}]
        }))?;
        missing.versions = vec![[page.id, page.turn, page.revision]];
        assert!(history.save_knowledge_review(&missing)?);
    }
    assert_eq!(
        issue_pages(&base, "#QA 旧版").await?["pages"][0]["id"],
        *second
    );
    let older = loopback::fetch(
        client
            .get(endpoint(&base, "/knowledge"))
            .bearer_auth(&token)
            .query(&[
                ("before", second.to_string()),
                ("issues_only", "true".to_owned()),
            ]),
    )
    .await?;
    assert_eq!(older["pages"], json!([]));

    stop.send(()).unwrap();
    handler.await??;
    let knowledge_manifest = knowledge.join("knowledge-pages.toml");
    let original_manifest = fs::read_to_string(&knowledge_manifest)?;
    fs::write(
        &knowledge_manifest,
        format!("{original_manifest}\narchive_answers = true\n"),
    )?;
    // Restore the pre-archive schema shape after writing two verified pages.
    let database = rusqlite::Connection::open(History::path(root)?)?;
    database.execute_batch("ALTER TABLE knowledge_pages DROP COLUMN archived_answer")?;
    drop(database);
    let (base, stop, handler) = start(root).await?;
    let restored = read_reviews(&base).await?;
    assert_eq!(restored["resolutions"][0]["page"]["revision"], 2);
    assert_eq!(restored["reviews"][0]["findings"], json!([]));
    let revoked =
        loopback::fetch(resolve(&base, 3).json(&json!({"action":"revoke","index":0}))).await?;
    assert_eq!(revoked["page"]["revision"], 4);
    assert!(revoked["resolutions"].is_null());
    assert_eq!(revoked["reviews"][0]["findings"], current["findings"]);
    for (query, ids) in [
        ("复检计", vec![*first]),
        ("#qa", vec![*first]),
        ("#复检", vec![]),
    ] {
        let result = loopback::fetch(
            client
                .get(endpoint(&base, "/knowledge"))
                .bearer_auth(&token)
                .query(&[("q", query)]),
        )
        .await?;
        let found: Vec<_> = result["pages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|page| page["id"].as_i64().unwrap())
            .collect();
        assert_eq!(found, ids);
    }
    assert_eq!(review_calls.load(Ordering::Relaxed), 4);
    assert_eq!(
        fetch(&client, &base, &ordinary).await?["knowledge_available"],
        true
    );
    let archive = client
        .put(endpoint(&base, &format!("{ordinary}/knowledge")))
        .bearer_auth(&token);
    let saved = loopback::fetch(archive.try_clone().unwrap()).await?;
    let archived_id = saved["page"]["id"].as_i64().context("缺少归档页编号")?;
    let archived_path = format!("/knowledge/{archived_id}");
    assert_eq!(saved["answer"], ordinary_snapshot["reply"]);
    assert_eq!(
        saved["page"]["source_run_id"],
        ordinary.trim_start_matches("/runs/")
    );
    assert_eq!(saved["report"]["findings"], json!([]));
    assert_eq!(loopback::fetch(archive).await?["page"]["id"], archived_id);
    let search = loopback::fetch(
        client
            .get(endpoint(&base, "/knowledge"))
            .bearer_auth(&token)
            .query(&[("q", "前台验收清单")]),
    )
    .await?;
    assert_eq!(search["pages"].as_array().unwrap().len(), 1);
    assert_eq!(search["pages"][0]["id"], archived_id);
    assert_eq!(
        client
            .post(endpoint(&base, &format!("{archived_path}/1/review")))
            .bearer_auth(KEY)
            .json(&json!({"mode":"claims"}))
            .send()
            .await?
            .status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        loopback::fetch(client.get(endpoint(&base, &first_path)).bearer_auth(&token)).await?["notes"],
        "等待启用日期"
    );
    assert_eq!(
        client
            .get(endpoint(&base, "/knowledge"))
            .bearer_auth(&token)
            .query(&[("q", "启用日期")])
            .send()
            .await?
            .error_for_status()?
            .json::<Value>()
            .await?["pages"][0]["id"],
        *first
    );
    client
        .delete(endpoint(&base, &format!("{second_path}/2")))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(
        fetch(&client, &base, &first_path).await?["links"],
        json!([])
    );
    assert_eq!(issue_pages(&base, "").await?["pages"], json!([]));
    let without_review =
        fs::read_to_string(&knowledge_manifest)?.replace("review = true", "review = false");
    fs::write(&knowledge_manifest, without_review)?;
    mutate(
        &client,
        &base,
        "/plugins/reload",
        "disable-knowledge-review",
        None,
        StatusCode::OK,
    )
    .await?;
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["knowledge_review_issues"],
        false
    );
    assert_eq!(
        client
            .get(endpoint(&base, "/knowledge"))
            .bearer_auth(&token)
            .query(&[("issues_only", "true")])
            .send()
            .await?
            .status(),
        StatusCode::NOT_FOUND
    );

    stop.send(()).unwrap();
    handler.await??;
    fs::rename(&knowledge, root.join("disabled-knowledge-pages"))?;
    let (base, stop, handler) = start(root).await?;
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["knowledge_pages"],
        false
    );
    assert_eq!(
        client
            .get(endpoint(&base, &first_path))
            .bearer_auth(KEY)
            .send()
            .await?
            .status(),
        StatusCode::NOT_FOUND
    );
    stop.send(()).unwrap();
    handler.await??;
    fs::rename(root.join("disabled-knowledge-pages"), &knowledge)?;
    fs::write(&knowledge_manifest, &original_manifest)?;
    let (base, stop, handler) = start(root).await?;
    let edited = fetch(&client, &base, &first_path).await?;
    assert_eq!(edited["notes"], "等待启用日期");
    assert_eq!(edited["page"]["tags"], tags);
    let update = client.put(endpoint(&base, &first_path)).bearer_auth(&token);
    let older_client = loopback::fetch(update.try_clone().unwrap().json(&json!({
        "revision":4,"title":"签字规则","notes":"等待启用日期","links":[]
    })))
    .await?;
    assert_eq!(older_client["page"]["tags"], tags);
    let cleared = loopback::fetch(update.json(&json!({
        "revision":5,"title":"签字规则","notes":"等待启用日期","links":[],"tags":[]
    })))
    .await?;
    assert_eq!(cleared["page"]["tags"], json!([]));
    assert_eq!(
        fetch(&client, &base, &archived_path).await?["answer"],
        saved["answer"]
    );
    stop.send(()).unwrap();
    handler.await??;
    mock.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn library_semantic_resumes_indexing_and_revokes_cached_vectors() -> Result<()> {
    const PHRASE: &str = "设备掉线后怎样重新连上";
    const TARGET: &str = "连接中断后，重启边缘节点即可恢复联机。";
    const PRIVATE: &str = "私有资料不应出现在模型请求中。";
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let plugin = root.join("plugins/local-search");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("plugin.toml"),
        format!(
            "{}\n[semantic]\nendpoint='http://{}/v1/embeddings'\nmodel='local-fixture'\nminimum_similarity=0.8\n",
            include_str!("../../../../plugins/local-search/plugin.toml"),
            listener.local_addr()?,
        ),
    )?;
    let path = History::path(root)?;
    let (task, source) = {
        let mut history = History::open(&path)?;
        let mut add = |file: &str, body: String| -> Result<_> {
            let turn =
                serde_json::from_value(json!({"prompt":file,"model":"local","attachments":[file],
                "reply":"", "activities":[], "artifacts":[], "status":"Complete"}))?;
            history.begin(
                None,
                turn,
                &[run::Attachment::from_bytes(file.into(), body.into_bytes())?],
            )
        };
        let (task, source) = add(
            "设备手册.txt",
            format!("{}{TARGET}", "卡片：常规日检记录。\n".repeat(28)),
        )?;
        add("内部便笺.txt", PRIVATE.into())?;
        history.set_library_task(task, true)?;
        (task, source)
    };
    let warm = Arc::new(AtomicUsize::new(0));
    let cold = Arc::new(AtomicUsize::new(0));
    let provider = Router::new().route("/v1/embeddings", post({
        let (warm, cold) = (Arc::clone(&warm), Arc::clone(&cold));
        move |Json(body): Json<Value>| {
            let (warm, cold) = (Arc::clone(&warm), Arc::clone(&cold));
            async move {
                let input = body["input"].as_array().unwrap();
                assert_eq!(body["model"], "local-fixture");
                assert!(input.iter().all(|text| text.as_str().is_some_and(|text| !text.contains(PRIVATE))));
                if input[0] == "卡片" {
                    return StatusCode::SERVICE_UNAVAILABLE.into_response();
                }
                assert_eq!(input[0], PHRASE);
                if input.len() == 1 { warm.fetch_add(1, Ordering::Relaxed); }
                else { cold.fetch_add(1, Ordering::Relaxed); }
                let data: Vec<_> = input.iter().enumerate().map(|(index, text)| json!({
                    "index":index, "embedding":if text == PHRASE || text == TARGET { [1.0, 0.0] } else { [0.0, 1.0] },
                })).collect();
                Json(json!({"data":data})).into_response()
            }
        }
    }));
    let upstream = tokio::spawn(axum::serve(listener, provider).into_future());
    let phone = reqwest::Client::new();
    let query = json!({"keyword":PHRASE,"semantic":true});
    let (base, stop, server) = start(root).await?;
    let first = mutate(
        &phone,
        &base,
        "/library/search",
        "semantic-first",
        Some(&query),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(first["semantic"], "indexing", "{first}");
    assert_eq!(first["hits"], json!([]));
    let second = mutate(
        &phone,
        &base,
        "/library/search",
        "semantic-next",
        Some(&query),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(second["semantic"], "ready", "{second}");
    let hit = &second["hits"][0];
    let reference = hit["citation"].as_str().unwrap();
    assert_eq!(reference, format!("mocon-library:{}/1/29", source.id));
    assert_eq!(hit["excerpt"]["text"], TARGET);
    assert_eq!(
        fetch(&phone, &base, &format!("/library/source?ref={reference}")).await?["text"],
        TARGET
    );
    let fallback = mutate(
        &phone,
        &base,
        "/library/search",
        "semantic-down",
        Some(&json!({"keyword":"卡片","semantic":true})),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(fallback["semantic"], "unavailable");
    assert_eq!(fallback["hits"][0]["excerpt"]["line"], 1);
    stop.send(()).unwrap();
    server.await??;

    let (base, stop, server) = start(root).await?;
    let reused = mutate(
        &phone,
        &base,
        "/library/search",
        "semantic-reopened",
        Some(&query),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(reused, second);
    assert_eq!(cold.load(Ordering::Relaxed), 2);
    assert_eq!(warm.load(Ordering::Relaxed), 1);
    let id = fetch(&phone, &base, "/library/tasks").await?["tasks"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    phone
        .put(format!("{base}/tasks/{id}/library"))
        .bearer_auth(KEY)
        .json(&json!({"included":false}))
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(
        phone
            .get(format!("{base}/library/source?ref={reference}"))
            .bearer_auth(KEY)
            .send()
            .await?
            .status(),
        StatusCode::NOT_FOUND
    );
    let db = rusqlite::Connection::open(&path)?;
    assert_eq!(
        db.query_row("SELECT count(*) FROM library_semantic_vectors", [], |row| {
            row.get::<_, i64>(0)
        })?,
        0
    );
    assert!(
        !History::open_read_only(&path)?
            .library_tasks()?
            .contains(&task)
    );
    stop.send(()).unwrap();
    server.await??;
    upstream.abort();
    Ok(())
}

#[tokio::test]
async fn memory_candidates_page_adopted_history_and_wait_for_confirmation() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let workflow = root.join("plugins/draft");
    let plugin = root.join("plugins/memory");
    fs::create_dir_all(&workflow)?;
    fs::create_dir_all(&plugin)?;
    fs::write(
        workflow.join("plugin.toml"),
        include_str!("../../../../examples/draft/plugin.toml"),
    )?;
    fs::write(
        plugin.join("memory.toml"),
        "version=1\nreview=true\nworkflows=['draft']",
    )?;
    let path = History::path(root)?;
    let mut history = History::open(&path)?;
    let record = |workflow: &str, reply: &str| -> Result<run::Turn> {
        Ok(serde_json::from_value(json!({
            "prompt":"记录约定", "model":"local", "workflow_id":workflow, "reply":reply,
            "status":"Complete", "attachments":[], "activities":[], "artifacts":[]
        }))?)
    };
    let (task, older) =
        history.begin(None, record("draft", "记录\n验收规则甲\n验收规则乙")?, &[])?;
    history.save_memory(older.id, 2, "验收规则甲", "draft", None)?;
    for _ in 0..128 {
        history.begin(Some(task), record("draft", "普通问答")?, &[])?;
    }
    let (version_task, mut original) =
        history.begin(None, record("draft", "验收规则旧答复")?, &[])?;
    let mut chosen = record("draft", "验收规则已采用")?;
    chosen.reply_version = Some(run::ReplyVersion::Alternative(original.id));
    let (_, chosen) = history.begin(Some(version_task), chosen, &[])?;
    original.turn.reply_version = Some(run::ReplyVersion::Selected(chosen.id));
    history.save(&original)?;
    let (archived, _) = history.begin(None, record("draft", "验收规则归档")?, &[])?;
    history.edit_task(archived, None, None, Some(true))?;
    history.begin(None, record("off-scope", "验收规则其他工作流")?, &[])?;
    let mut stopped = record("draft", "验收规则未完成")?;
    stopped.status = run::RunStatus::Stopped;
    history.begin(None, stopped, &[])?;
    drop(history);

    let client = reqwest::Client::new();
    let (base, stop, server) = start(root).await?;
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["workflow_memory_candidates"],
        true
    );
    let (_, token) = pair(&client, &base, "记忆候选测试").await?;
    let search = || {
        client
            .get(format!("{base}/memories/candidates"))
            .bearer_auth(&token)
            .query(&[("q", "验收规则")])
    };
    let first = loopback::fetch(search()).await?;
    let [note] = first["candidates"].as_array().unwrap().as_slice() else {
        anyhow::bail!("unexpected first page: {first}");
    };
    assert_eq!(note["excerpt"], "验收规则已采用");
    let cursor = first["next_before"].as_i64().context("缺少候选分页位置")?;
    let page = loopback::fetch(search().query(&[("before", cursor)])).await?;
    let [note] = page["candidates"].as_array().unwrap().as_slice() else {
        anyhow::bail!("unexpected older page: {page}");
    };
    assert_eq!(note["line"], 3);
    assert_eq!(note["excerpt"], "验收规则乙");
    assert!(page["next_before"].is_null());
    assert_eq!(
        fetch(&client, &base, "/memories").await?["memories"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let run = note["source_run_id"].as_str().unwrap();
    client
        .put(format!("{base}/runs/{run}/memory/3"))
        .bearer_auth(&token)
        .json(&json!({"text":note["excerpt"]}))
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(
        loopback::fetch(search().query(&[("before", cursor)])).await?["candidates"],
        json!([])
    );
    stop.send(()).unwrap();
    server.await??;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn memory_review_requires_all_decisions_and_rejects_changed_revisions() -> Result<()> {
    const SUBJECT: &str = "同一批次验收抽检十份。";
    const CONFLICT: &str = "同一批次验收抽检二十份。";
    const DUPLICATE: &str = "每批验收时应抽查十份。";
    const SEPARATE: &str = "交付后的复查只需一份。";
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    for (id, file, contents) in [
        (
            "draft",
            "plugin.toml",
            include_str!("../../../../examples/draft/plugin.toml"),
        ),
        (
            "deep-analysis",
            "plugin.toml",
            include_str!("../../../../plugins/deep-analysis/plugin.toml"),
        ),
        (
            "memory",
            "memory.toml",
            "version = 1\nreview = true\nworkflows = ['draft', 'deep-analysis']",
        ),
    ] {
        let path = root.join("plugins").join(id);
        fs::create_dir_all(&path)?;
        fs::write(path.join(file), contents)?;
    }
    let mut history = History::open(&History::path(root)?)?;
    let mut subject_id = None;
    for (workflow, text) in [
        ("draft", SUBJECT),
        ("draft", CONFLICT),
        ("draft", DUPLICATE),
        ("draft", SEPARATE),
        ("draft", SUBJECT),
        ("deep-analysis", SUBJECT),
    ] {
        let (_, source) = history.begin(
            None,
            serde_json::from_value(json!({
                "prompt":"验收记录", "model":"local", "workflow_id":workflow,
                "reply":text, "status":"Complete", "attachments":[], "activities":[], "artifacts":[]
            }))?,
            &[],
        )?;
        let note = history.save_memory(source.id, 1, text, workflow, None)?;
        subject_id.get_or_insert(note.reference.id);
    }
    drop(history);

    let listener = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='review-fixture'}}]",
            listener.local_addr()?,
        ),
    )?;
    let requests = Arc::new(AtomicUsize::new(0));
    let started = Arc::new(Notify::new());
    let release = Arc::new(Notify::new());
    let provider = Router::new().route("/v1/chat/completions", post({
        let requests = Arc::clone(&requests);
        let started = Arc::clone(&started);
        let release = Arc::clone(&release);
        move |Json(body): Json<Value>| {
            let requests = Arc::clone(&requests);
            let started = Arc::clone(&started);
            let release = Arc::clone(&release);
            async move {
                let seq = requests.fetch_add(1, Ordering::Relaxed);
                let payload: Value = serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap();
                assert_eq!(payload["subject"], SUBJECT);
                let candidates = payload["candidates"].as_array().unwrap();
                assert_eq!(candidates.len(), 3);
                let index = |text| candidates.iter().find(|item| item["text"] == text).unwrap()["index"].clone();
                if seq == 3 {
                    started.notify_one();
                    release.notified().await;
                }
                let response = if seq == 1 {
                    json!({"decisions":[]})
                } else {
                    json!({"decisions":[
                        {"index":index(CONFLICT),"relation":"conflict","subject_quote":"抽检十份",
                         "candidate_quote":if seq == 2 { "没有这句" } else { "抽检二十份" }},
                        {"index":index(DUPLICATE),"relation":"duplicate","subject_quote":"抽检十份","candidate_quote":"抽查十份"},
                        {"index":index(SEPARATE),"relation":"separate"}
                    ]})
                };
                Json(json!({"choices":[{"finish_reason":"stop","message":{"content":response.to_string()}}]}))
            }
        }
    }));
    let upstream = tokio::spawn(axum::serve(listener, provider).into_future());
    let phone = reqwest::Client::new();
    let (base, stop, server) = start(root).await?;
    let capabilities = fetch(&phone, &base, "/capabilities").await?;
    let draft = capabilities["workflows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == "draft")
        .unwrap();
    assert_eq!(draft["memory_review"], true);
    let memories = fetch(&phone, &base, "/memories").await?;
    let subject = memories["memories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"].as_i64() == subject_id)
        .unwrap();
    let path = format!("/memories/{}/{}/review", subject["id"], subject["revision"]);
    let reviewed = mutate(
        &phone,
        &base,
        &path,
        "review-valid",
        Some(&json!({})),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(reviewed["subject"], *subject);
    assert_eq!(reviewed["checked"], 4);
    assert_eq!(reviewed["findings"].as_array().unwrap().len(), 3);
    assert_eq!(reviewed["findings"][0]["relation"], "conflict");
    assert_eq!(reviewed["findings"][1]["relation"], "duplicate");
    assert_eq!(reviewed["findings"][1]["memory"]["text"], SUBJECT);
    assert_eq!(reviewed["findings"][2]["relation"], "duplicate");
    let candidate = &reviewed["findings"][0]["memory"];
    let candidate_run = candidate["source_run_id"].as_str().unwrap();
    assert_eq!(
        fetch(&phone, &base, &format!("/runs/{candidate_run}")).await?["reply"],
        CONFLICT
    );
    assert_eq!(fetch(&phone, &base, "/memories").await?, memories);
    mutate(
        &phone,
        &base,
        &path,
        "review-incomplete",
        Some(&json!({})),
        StatusCode::BAD_GATEWAY,
    )
    .await?;
    mutate(
        &phone,
        &base,
        &path,
        "review-bad-quote",
        Some(&json!({})),
        StatusCode::BAD_GATEWAY,
    )
    .await?;

    let pending = tokio::spawn({
        let (phone, base, path) = (phone.clone(), base.clone(), path.clone());
        async move {
            mutate(
                &phone,
                &base,
                &path,
                "review-revised",
                Some(&json!({})),
                StatusCode::CONFLICT,
            )
            .await
        }
    });
    tokio::time::timeout(Duration::from_secs(5), started.notified()).await?;
    phone
        .put(format!("{base}/runs/{candidate_run}/memory/1"))
        .bearer_auth(KEY)
        .json(&json!({"text":"每批验收抽检十份。", "revision":candidate["revision"]}))
        .send()
        .await?
        .error_for_status()?;
    release.notify_one();
    pending.await??;
    let prefix = format!("/memories/{}/{}", subject["id"], subject["revision"]);
    let exact = fetch(&phone, &base, &format!("{prefix}/duplicates")).await?;
    let [duplicate] = exact["duplicates"].as_array().unwrap().as_slice() else {
        anyhow::bail!("expected exactly one identical note in the same workflow: {exact}");
    };
    assert_ne!(duplicate["source_run_id"], subject["source_run_id"]);
    let merge_path = format!(
        "/memories/{}/{}/merge",
        duplicate["id"], duplicate["revision"]
    );
    let merge_request = |keeper: &Value, revision: &Value| {
        json!({
            "action":"merge", "keeper":{"id":keeper["id"], "revision":revision}
        })
    };
    let other = memories["memories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|note| note["workflow"] == "deep-analysis")
        .unwrap();
    for (keeper, revision) in [(other, other["revision"].clone()), (subject, json!(2))] {
        mutate(
            &phone,
            &base,
            &merge_path,
            "invalid-merge",
            Some(&merge_request(keeper, &revision)),
            StatusCode::CONFLICT,
        )
        .await?;
    }
    let merged = mutate(
        &phone,
        &base,
        &merge_path,
        "merge",
        Some(&merge_request(subject, &subject["revision"])),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(merged["merged_into"], subject["id"]);
    assert_eq!(merged["source_run_id"], duplicate["source_run_id"]);
    let reference =
        crate::store::MemoryRef::parse(duplicate["citation"].as_str().unwrap()).unwrap();
    let history_path = History::path(root)?;
    assert!(
        History::open_read_only(&history_path)?
            .memory(reference)?
            .is_some()
    );
    let recalled = || {
        crate::store::memory::recall(
            history_path.clone(),
            "draft".into(),
            crate::store::memory::Query::parse(json!({"keyword":SUBJECT})).unwrap(),
            None,
        )
    };
    assert_eq!(recalled().await?.hits.len(), 1);
    let unmerged = mutate(
        &phone,
        &base,
        &merge_path,
        "unmerge",
        Some(&json!({"action":"unmerge", "keeper":subject["id"]})),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(unmerged, *duplicate);
    assert_eq!(recalled().await?.hits.len(), 2);
    mutate(
        &phone,
        &base,
        &merge_path,
        "merge-again",
        Some(&merge_request(subject, &subject["revision"])),
        StatusCode::OK,
    )
    .await?;
    let source = subject["source_run_id"].as_str().unwrap();
    phone
        .put(format!("{base}/runs/{source}/memory/1"))
        .bearer_auth(KEY)
        .json(&json!({"text":"改用会议签字确认。", "revision":subject["revision"]}))
        .send()
        .await?
        .error_for_status()?;
    let restored = recalled().await?.hits;
    assert_eq!(restored.len(), 1);
    assert_eq!(restored[0].reference, reference);
    assert!(restored[0].merged_into.is_none());
    assert_eq!(requests.load(Ordering::Relaxed), 4);
    stop.send(()).unwrap();
    server.await??;
    upstream.abort();
    Ok(())
}

#[tokio::test]
async fn shared_session_sync_survives_restart_and_resets_after_restore() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let path = History::path(root)?;
    let mut legacy = History::open(&path)?;
    let turn = serde_json::from_value(json!({
        "prompt": "配对前已保存的会话", "model": "local", "reply": "已完成", "status": "Complete",
        "attachments": [], "activities": [], "artifacts": []
    }))?;
    let (row, _) = legacy.begin(None, turn, &[])?;
    drop(legacy);
    let client = reqwest::Client::new();
    let (base, stop, server) = start(root).await?;
    let first = fetch(&client, &base, "/sync").await?;
    let changes = first["changes"].as_array().unwrap();
    let [task, run] = changes.as_slice() else {
        anyhow::bail!("expected a task and a run: {changes:?}");
    };
    let task_id = task["task_id"].as_str().unwrap();
    let run_id = run["run_id"].as_str().unwrap();
    assert_eq!(run["task_id"], task_id);
    let listing = fetch(&client, &base, "/tasks").await?;
    let snapshot = fetch(&client, &base, &format!("/tasks/{task_id}")).await?;
    let start_cursor = &listing["sync_cursor"];
    assert_eq!(start_cursor["generation"], first["generation"]);
    assert_eq!(start_cursor["next_after_seq"], first["next_after_seq"]);
    assert_eq!(snapshot["sync_cursor"], *start_cursor);
    let older = fetch(&client, &base, &format!("/tasks/{task_id}?before={run_id}")).await?;
    assert!(older.get("sync_cursor").is_none());
    let cursor = |page: &Value| {
        format!(
            "/sync?after_seq={}&generation={}",
            page["next_after_seq"],
            page["generation"].as_str().unwrap()
        )
    };
    let reordered = client
        .patch(format!("{base}/tasks/{task_id}"))
        .bearer_auth(KEY)
        .json(&json!({"title": "已改名", "pinned": true}))
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(reordered.json::<Value>().await?["task"]["title"], "已改名");
    let edited = fetch(&client, &base, &cursor(start_cursor)).await?;
    assert_eq!(edited["changes"].as_array().unwrap().len(), 1);
    assert_eq!(edited["changes"][0]["task_id"], task_id);
    assert!(edited["changes"][0].get("run_id").is_none());

    stop.send(()).unwrap();
    server.await??;
    let backup = root.join("backup.sqlite3");
    History::backup(&path, &backup)?;
    rusqlite::Connection::open(&backup)?.execute_batch(
        "INSERT INTO edge_devices(id, name, digest) VALUES ('backup-device', '备份设备', X'01');
         UPDATE edge_execution SET run_id = (SELECT id FROM edge_runs LIMIT 1),
             device_id = 'backup-device' WHERE singleton = 1;
         DROP TRIGGER edge_execution_assignment_sync;
         CREATE TRIGGER edge_execution_sync AFTER UPDATE OF device_id ON edge_execution
         WHEN old.run_id IS NOT NULL BEGIN
             INSERT OR REPLACE INTO edge_sync_changes(kind, id, task_id)
             SELECT 'run', id, task_id FROM edge_sync_changes WHERE kind = 'run' AND id = old.run_id;
         END;",
    )?;
    let (base, stop, server) = start(root).await?;
    let resumed = fetch(&client, &base, &cursor(&edited)).await?;
    assert_eq!(resumed["generation"], edited["generation"]);
    assert_eq!(resumed["changes"], json!([]));
    let db = rusqlite::Connection::open(&path)?;
    db.execute_batch("PRAGMA foreign_keys=ON")?;
    db.execute("DELETE FROM tasks WHERE id = ?1", [row])?;
    let deleted = fetch(&client, &base, &cursor(&edited)).await?;
    let changes = deleted["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 2);
    assert!(changes.iter().all(|change| change["deleted"] == true));
    assert!(changes.iter().any(|change| change["run_id"] == run_id));
    drop(db);
    stop.send(()).unwrap();
    server.await??;

    History::restore(&backup, root)?;
    let (base, stop, server) = start(root).await?;
    assert_eq!(
        fetch(&client, &base, "/devices").await?["devices"],
        json!([])
    );
    let reset = client
        .get(format!("{base}{}", cursor(&edited)))
        .bearer_auth(KEY)
        .send()
        .await?;
    assert_eq!(reset.status(), StatusCode::CONFLICT);
    let reset: Value = reset.json().await?;
    assert_eq!(reset["reset_required"], true);
    assert_eq!(reset["next_after_seq"], 0);
    let fresh = fetch(&client, &base, "/sync").await?;
    assert_ne!(fresh["generation"], edited["generation"]);
    let changes = fresh["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 2);
    assert!(changes.iter().any(|change| change["run_id"] == run_id
        && change["task_id"] == task_id
        && change["deleted"] == false));
    stop.send(()).unwrap();
    server.await??;
    Ok(())
}

#[tokio::test]
async fn paired_devices_share_runs_and_revocation_closes_an_active_stream() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='fixture',tools=true}}]",
            listener.local_addr()?,
        ),
    )?;
    let provider = Router::new().route(
        "/v1/chat/completions",
        post(|| async { std::future::pending::<Json<Value>>().await }),
    );
    let upstream = tokio::spawn(axum::serve(listener, provider).into_future());
    let (base, stop, server) = start(root).await?;
    let client = reqwest::Client::new();
    let code = client
        .post(format!("{base}/devices/invite"))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?
        .json::<Value>()
        .await?;
    let pair = json!({"name": "手机", "code": code["code"]});
    let paired = client
        .post(format!("{base}/pair"))
        .json(&pair)
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(paired.headers()[header::CACHE_CONTROL], "no-store");
    let paired: Value = paired.json().await?;
    let token = paired["token"].as_str().unwrap();
    let device = paired["device"]["id"].as_str().unwrap();
    assert_eq!(
        client
            .post(format!("{base}/pair"))
            .json(&pair)
            .send()
            .await?
            .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        client
            .post(format!("{base}/devices/invite"))
            .bearer_auth(token)
            .send()
            .await?
            .status(),
        StatusCode::FORBIDDEN
    );
    let run = loopback::mutate(
        client.post(format!("{base}/runs")).bearer_auth(token),
        "paired-phone-run",
        Some(&json!({"prompt": "从手机发起任务"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let run_id = run["id"].as_str().unwrap();
    let admin = fetch(&client, &base, &format!("/runs/{run_id}")).await?;
    assert_eq!(admin["task_id"], run["task_id"]);
    let sync = loopback::fetch(client.get(format!("{base}/sync")).bearer_auth(token)).await?;
    assert!(
        sync["changes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|change| change["run_id"] == run_id)
    );
    let mut events = pin!(
        loopback::subscribe(
            client
                .get(format!("{base}/runs/{run_id}/events"))
                .bearer_auth(token)
        )
        .await?
    );
    assert_eq!(
        events.next().await.context("设备流缺少初始快照")??["id"],
        run_id
    );

    let backup = root.join("devices-backup.sqlite3");
    History::backup(&History::path(root)?, &backup)?;
    let preview = crate::store::HistoryBackup::open(&backup)?.preview_restore()?;
    assert_eq!(preview.device_links_to_clear, 1);
    client
        .delete(format!("{base}/devices/{device}"))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?;
    assert!(
        tokio::time::timeout(Duration::from_secs(2), events.next())
            .await?
            .is_none()
    );
    assert_eq!(
        client
            .get(format!("{base}/sync"))
            .bearer_auth(token)
            .send()
            .await?
            .status(),
        StatusCode::UNAUTHORIZED
    );
    stop.send(()).unwrap();
    server.await??;

    History::restore(&backup, root)?;
    let (base, stop, server) = start(root).await?;
    assert_eq!(
        client
            .get(format!("{base}/sync"))
            .bearer_auth(token)
            .send()
            .await?
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        fetch(&client, &base, "/devices").await?["devices"],
        json!([])
    );
    stop.send(()).unwrap();
    server.await??;
    upstream.abort();
    Ok(())
}

async fn pair(client: &reqwest::Client, base: &str, name: &str) -> Result<(String, String)> {
    let invite = client
        .post(format!("{base}/devices/invite"))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?
        .json::<Value>()
        .await?;
    let paired = client
        .post(format!("{base}/pair"))
        .json(&json!({"name": name, "code": invite["code"]}))
        .send()
        .await?
        .error_for_status()?
        .json::<Value>()
        .await?;
    Ok((
        paired["device"]["id"].as_str().unwrap().to_owned(),
        paired["token"].as_str().unwrap().to_owned(),
    ))
}

#[cfg(feature = "desktop")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn paired_projects_share_state_through_the_home_node() -> Result<()> {
    use crate::plugins::software::host::LocalProject;
    use axum::http::header::ORIGIN;

    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let source = match std::env::var_os("MOCON_PAIRED_PROJECT_TEST_SOURCE") {
        Some(path) => fs::read_to_string(path)?,
        None => concat!(
            "```index.html\n<main>共享设备台账</main>\n```\n",
            "```mocon-state.json\n{\"records\":[]}\n```\n"
        )
        .into(),
    };
    let content = format!("<!-- mocon-web-project-v1 -->\n{source}");
    let mut history = History::open(&History::path(root)?)?;
    history.prepare_edge()?;
    let record = history.begin_edge(None, serde_json::from_value(json!({
        "prompt":"创建共享网页平台：设备台账", "reply":"已交付", "model":"local", "status":"Complete",
        "attachments":[], "activities":[], "artifacts":[{"name":"equipment.zip","content":content}]
    }))?, &[], "shared-platform-fixture", b"verified project")?;
    drop(history);
    let client = reqwest::Client::new();
    let (base, stop, service) = start(root).await?;
    let (_, first_token) = pair(&client, &base, "编辑电脑").await?;
    let (second_id, second_token) = pair(&client, &base, "复核电脑").await?;
    let state_path = format!("/runs/{}/artifacts/1/project-state", record.id);
    assert_eq!(
        client
            .get(format!("{base}{state_path}"))
            .send()
            .await?
            .status(),
        StatusCode::UNAUTHORIZED
    );

    let browser = |project: LocalProject| -> Result<_> {
        let page = url::Url::parse(&project.address)?;
        let client = reqwest::Client::builder()
            .no_proxy()
            .resolve(
                page.host_str().context("缺少项目主机名")?,
                (
                    std::net::Ipv4Addr::LOCALHOST,
                    page.port().context("缺少项目端口")?,
                )
                    .into(),
            )
            .build()?;
        let origin = page.origin().ascii_serialization();
        let state = page.join("/_mocon/state")?;
        Ok((project, client, state, origin))
    };
    let open = |base: &str, credential: String| -> Result<_> {
        let home = HomeConnection::open(base.trim_end_matches("/v1"), credential)?;
        browser(LocalProject::from_peer(
            &Handle::current(),
            &source,
            home,
            &record.id,
            1,
        )?)
    };
    let (first, editor, first_state, origin) = open(&base, first_token.clone())?;
    #[cfg(not(feature = "foreground-worker"))]
    let (second, reviewer, second_state, review_origin) = open(&base, second_token.clone())?;
    #[cfg(feature = "foreground-worker")]
    let (second, reviewer, second_state, review_origin) = browser(
        LocalProject::from_shared_archive(
            HomeConnection::open(base.trim_end_matches("/v1"), second_token)?,
            &record.id,
            1,
        )
        .await?,
    )?;
    assert_ne!(first.address, second.address);
    let initial = json!({"revision":0,"data":{"records":[]}});
    assert_eq!(
        reviewer
            .get(second_state.clone())
            .send()
            .await?
            .json::<Value>()
            .await?,
        initial
    );
    let changes = json!({"revision":0,"data":{"records":[{"serial":"SP-42","date":"2026-12-06"}]}});
    let saved = editor
        .put(first_state.clone())
        .header(ORIGIN, &origin)
        .json(&changes)
        .send()
        .await?
        .error_for_status()?
        .json::<Value>()
        .await?;
    assert_eq!(saved["revision"], 1);
    assert_eq!(
        reviewer
            .get(second_state.clone())
            .send()
            .await?
            .json::<Value>()
            .await?,
        saved
    );
    let conflict = reviewer
        .put(second_state.clone())
        .header(ORIGIN, &review_origin)
        .json(&initial)
        .send()
        .await?;
    assert_eq!(conflict.status(), StatusCode::CONFLICT);
    assert_eq!(conflict.json::<Value>().await?, saved);

    let expected_revision =
        if let Some(script) = std::env::var_os("MOCON_PAIRED_PROJECT_BROWSER_CHECK") {
            let status = tokio::process::Command::new("python")
                .arg(script)
                .arg(&first.address)
                .arg(&second.address)
                .status()
                .await?;
            assert!(status.success());
            2
        } else {
            1
        };
    assert_eq!(
        fetch(&client, &base, &state_path).await?["revision"],
        expected_revision
    );

    client
        .delete(format!("{base}/devices/{second_id}"))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(
        reviewer.get(second_state).send().await?.status(),
        StatusCode::UNAUTHORIZED
    );
    drop((first, second));
    stop.send(()).unwrap();
    service.await??;

    let (base, stop, service) = start(root).await?;
    let (_project, editor, state, _) = open(&base, first_token)?;
    let restored = editor
        .get(state)
        .send()
        .await?
        .error_for_status()?
        .json::<Value>()
        .await?;
    assert_eq!(restored["revision"], expected_revision);
    assert_eq!(restored["data"]["records"][0]["serial"], "SP-42");
    stop.send(()).unwrap();
    service.await??;
    Ok(())
}

#[tokio::test]
async fn phone_photo_requires_target_consent_and_resumes_the_original_run() -> Result<()> {
    let profile = tempfile::tempdir()?;
    let vendor = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        profile.path().join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nvision=[{{provider='local',model='fixture',vision=true,tools=true}}]",
            vendor.local_addr()?
        ),
    )?;
    let seen = Arc::new(Notify::new());
    let provider = Router::new().route("/v1/chat/completions", post({
        let seen = seen.clone();
        move |Json(body): Json<Value>| {
            let seen = seen.clone();
            async move {
                let attached = body["messages"].as_array().unwrap().iter().filter_map(|message| message["content"].as_array())
                    .flatten().find_map(|part| part["image_url"]["url"].as_str());
                if let Some(url) = attached {
                    let bytes = STANDARD.decode(url.strip_prefix("data:image/jpeg;base64,").unwrap()).unwrap();
                    assert_eq!(run::decode_image(&bytes).unwrap().width(), 20);
                    return Json(json!({"choices":[{"finish_reason":"stop","message":{"content":"已查看手机照片"}}]}));
                }
                seen.notify_one();
                std::future::pending::<Json<Value>>().await
            }
        }
    }));
    let model = tokio::spawn(axum::serve(vendor, provider).into_future());
    let (base, stop, host) = start(profile.path()).await?;
    let client = reqwest::Client::builder().no_proxy().build()?;
    let (target, phone) = pair(&client, &base, "Phone").await?;
    let (_, other) = pair(&client, &base, "Other device").await?;
    let run = loopback::mutate(
        client.post(format!("{base}/runs")).bearer_auth(KEY),
        "photo-run",
        Some(&json!({"prompt":"请查看装配照片", "generic":true})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let run_id = run["id"].as_str().unwrap();
    tokio::time::timeout(Duration::from_secs(3), seen.notified()).await?;
    let path = format!("{base}/runs/{run_id}");
    let request_body = json!({"target_device_id":target});
    loopback::mutate(
        client.post(format!("{path}/camera")).bearer_auth(&other),
        "untrusted-request",
        Some(&request_body),
        StatusCode::FORBIDDEN,
    )
    .await?;
    let stopped = loopback::mutate(
        client.post(format!("{path}/camera")).bearer_auth(KEY),
        "photo-request",
        Some(&request_body),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(stopped["status"], "stopped");
    loopback::mutate(
        client.post(format!("{path}/resume")).bearer_auth(KEY),
        "blocked-photo-resume",
        None,
        StatusCode::CONFLICT,
    )
    .await?;
    let requests = loopback::fetch(
        client
            .get(format!("{base}/camera/requests"))
            .bearer_auth(&phone),
    )
    .await?;
    let photo = requests["requests"][0]["id"].as_str().unwrap();
    assert_eq!(requests["requests"][0]["run_id"], run_id);
    let foreign = loopback::fetch(client.get(&path).bearer_auth(&other)).await?;
    assert!(foreign.get("photo_request").is_none());
    let mut jpeg = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(20, 12, image::Rgb([17, 94, 62]))
        .write_to(&mut jpeg, image::ImageFormat::Jpeg)?;
    let data = json!({"jpeg_base64":STANDARD.encode(jpeg.get_ref())});
    let url = format!("{path}/camera/{photo}/photo");
    loopback::mutate(
        client.post(&url).bearer_auth(&other),
        "untrusted-photo",
        Some(&data),
        StatusCode::NOT_FOUND,
    )
    .await?;
    for _ in 0..2 {
        let result = loopback::mutate(
            client.post(&url).bearer_auth(&phone),
            "phone-upload",
            Some(&data),
            StatusCode::OK,
        )
        .await?;
        assert_eq!(result["id"], run_id);
        assert_eq!(result["attachments"].as_array().unwrap().len(), 1);
        assert_eq!(result["status"], "stopped");
    }
    loopback::mutate(
        client.post(format!("{path}/resume")).bearer_auth(KEY),
        "photo-resume",
        None,
        StatusCode::OK,
    )
    .await?;
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let result = loopback::fetch(client.get(&path).bearer_auth(&phone)).await?;
            if result["status"] == "complete" {
                assert_eq!(result["task_id"], run["task_id"]);
                assert_eq!(result["reply"], "已查看手机照片");
                break Ok::<_, anyhow::Error>(());
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await??;
    stop.send(()).unwrap();
    host.await??;
    model.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn agent_photo_tool_is_bound_to_one_authorized_phone_across_handoff() -> Result<()> {
    let profile = tempfile::tempdir()?;
    let executor = tempfile::tempdir()?;
    let vendor = TcpListener::bind("127.0.0.1:0").await?;
    for (path, model) in [(profile.path(), "home"), (executor.path(), "worker")] {
        let primary = if model == "home" {
            "{provider='local',model='text-only',tools=true},"
        } else {
            ""
        };
        fs::write(
            path.join("models.toml"),
            format!(
                "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nvision=[{primary}{{provider='local',model='{model}',vision=true,tools=true}}]",
                vendor.local_addr()?
            ),
        )?;
    }
    let photo_models = Arc::new(std::sync::Mutex::new(Vec::new()));
    let provider_photo_models = photo_models.clone();
    let model = Router::new().route(
        "/v1/chat/completions",
        post(move |Json(body): Json<Value>| {
            let photo_models = provider_photo_models.clone();
            async move {
                let messages = body["messages"].as_array().unwrap();
                let offered = body["tools"].as_array().unwrap().iter().any(|tool| {
                    tool["function"]["name"] == "request_phone_photo"
                });
                let has_image = messages
                    .iter()
                    .filter_map(|message| message["content"].as_array())
                    .flatten()
                    .any(|part| part.get("image_url").is_some());
                if has_image {
                    photo_models.lock().unwrap().push(body["model"].as_str().unwrap().to_owned());
                    assert!(!offered);
                    assert!(messages.iter().any(|message| {
                        message["role"] == "tool" && message["tool_call_id"] == "photo-call"
                    }));
                    return Json(json!({"choices":[{"finish_reason":"stop","message":{"content":"已收到获授权的照片"}}]}));
                }
                assert!(offered);
                if body["model"] != "worker" {
                    return std::future::pending::<Json<Value>>().await;
                }
                Json(json!({"choices":[{"finish_reason":"tool_calls","message":{"tool_calls":[{
                    "id":"photo-call", "function":{"name":"request_phone_photo","arguments":"{\"purpose\":\"拍摄设备铭牌\"}"}
                }]}}]}))
            }
        }),
    );
    let model = tokio::spawn(axum::serve(vendor, model).into_future());
    let (base, stop, host) = start(profile.path()).await?;
    let client = reqwest::Client::builder().no_proxy().build()?;
    let (target, phone) = pair(&client, &base, "Camera phone").await?;
    let (device, token) = pair(&client, &base, "Compute worker").await?;
    let submission = json!({"prompt":"检查设备铭牌", "generic":true, "photo_device_id":target});
    loopback::mutate(
        client.post(format!("{base}/runs")).bearer_auth(&token),
        "no-photo-grant",
        Some(&submission),
        StatusCode::FORBIDDEN,
    )
    .await?;
    let run = loopback::mutate(
        client.post(format!("{base}/runs")).bearer_auth(KEY),
        "allow-photo-once",
        Some(&submission),
        StatusCode::ACCEPTED,
    )
    .await?;
    let run_id = run["id"].as_str().unwrap();
    let path = format!("{base}/runs/{run_id}");
    let worker =
        super::worker::Worker::open(executor.path(), base.trim_end_matches("/v1"), token.clone())?;
    assert!(worker.poll().await?.is_none());
    let current = loopback::fetch(client.get(&path).bearer_auth(KEY)).await?;
    let handoff = loopback::mutate(
        client.post(format!("{path}/handoff")).bearer_auth(KEY),
        "photo-handoff",
        Some(&json!({"target_device_id":device, "expected_rev":current["revision"]})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let work = worker.poll().await?.context("缺少已交接的拍照任务")?;
    let mut forged = serde_json::to_value(&work)?["checkpoint"].clone();
    forged["photo_tool"] =
        json!({"pending":{"target":device,"purpose":"伪造目标","call":"forged"}});
    let proof = json!({"instance":worker.lease(&work).instance, "progress":{
        "epoch":handoff["executor"]["epoch"], "sequence":1, "text":"", "activities":[],
        "update":{"commit":{"checkpoint":forged,"activities":[],"artifacts":[],"advance_reply":true}}
    }});
    let response = client
        .post(format!("{base}/worker/commit/{run_id}"))
        .bearer_auth(&token)
        .json(&proof)
        .send()
        .await?;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    worker.execute(work).await?;
    let phone_view = loopback::fetch(
        client
            .get(format!("{base}/camera/requests"))
            .bearer_auth(&phone),
    )
    .await?;
    let requests = phone_view["requests"].as_array().unwrap();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request["run_id"], run_id);
    assert_eq!(request["purpose"], "拍摄设备铭牌");
    let request_id = request["id"].as_str().unwrap();
    let mut jpeg = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(16, 12, image::Rgb([127, 127, 127]))
        .write_to(&mut jpeg, image::ImageFormat::Jpeg)?;
    let submitted = loopback::mutate(
        client
            .post(format!("{path}/camera/{request_id}/photo"))
            .bearer_auth(&phone),
        "authorized-jpeg",
        Some(&json!({"jpeg_base64":STANDARD.encode(jpeg.get_ref())})),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(submitted["id"], run_id);
    assert_eq!(submitted["status"], "stopped");
    loopback::mutate(
        client.post(format!("{path}/resume")).bearer_auth(KEY),
        "photo-resumed-on-home",
        None,
        StatusCode::OK,
    )
    .await?;
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let result = loopback::fetch(client.get(&path).bearer_auth(&phone)).await?;
            if result["status"] == "complete" {
                assert_eq!(result["id"], run_id);
                assert_eq!(result["reply"], "已收到获授权的照片");
                break Ok::<_, anyhow::Error>(());
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await??;
    assert_eq!(*photo_models.lock().unwrap(), ["home"]);
    stop.send(()).unwrap();
    host.await??;
    model.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn agent_recording_tool_resumes_the_same_run_with_the_transcript() -> Result<()> {
    let profile = tempfile::tempdir()?;
    let executor = tempfile::tempdir()?;
    let vendor = TcpListener::bind("127.0.0.1:0").await?;
    for (path, model) in [(profile.path(), "home"), (executor.path(), "worker")] {
        fs::write(
            path.join("models.toml"),
            format!(
                "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='{model}',tools=true}}]",
                vendor.local_addr()?,
            ),
        )?;
    }
    let speech_case = std::env::var_os("MOCON_TRANSCRIPTION_CASE")
        .map(PathBuf::from)
        .filter(|path| path.join("phone-recording.wav").is_file());
    let expected = if speech_case.is_some() {
        "your country"
    } else {
        "现场补充说明"
    };
    let model = Router::new().route("/v1/chat/completions", post(move |Json(body): Json<Value>| async move {
        let messages = body["messages"].as_array().unwrap();
        let tools = body["tools"].as_array().unwrap();
        let expires = messages.iter().any(|message| message["role"] == "user" && message["content"] == "录音过期测试");
        let offered = tools.iter().any(|tool| tool["function"]["name"] == "request_phone_recording");
        assert!(tools.iter().all(|tool| tool["function"]["name"] != "request_phone_photo"));
        if let Some(index) = messages.iter().position(|message| message["tool_call_id"] == "record-call") {
            let result = &messages[index];
            assert_eq!(messages[index - 1]["tool_calls"][0]["id"], "record-call");
            assert_eq!(result["role"], "tool");
            let text = if expires { "没有发送录音" } else { expected };
            let content = result["content"].as_str().unwrap().to_lowercase();
            assert!(content.contains(text));
            assert!(!content.contains(" --> "));
            assert!(!offered);
            let reply = if expires { "录音过期，继续原任务" } else { "已收到授权录音" };
            return Json(json!({"choices":[{"finish_reason":"stop","message":{"content":reply}}]}));
        }
        assert!(offered);
        if body["model"] == "home" && !expires {
            return std::future::pending::<Json<Value>>().await;
        }
        Json(json!({"choices":[{"finish_reason":"tool_calls","message":{"tool_calls":[{
            "id":"record-call","function":{"name":"request_phone_recording","arguments":"{\"purpose\":\"收集现场口述\"}"}
        }]}}]}))
    }));
    let vendor = tokio::spawn(axum::serve(vendor, model).into_future());
    let mut host = Host::open(profile.path().to_owned())?;
    host.transcriber = Some(if let Some(case) = &speech_case {
        let plugin = case.join("plugins/media-transcription");
        media_transcription::Transcriber::configure(
            &plugin,
            &fs::read_to_string(plugin.join("transcription.toml"))?,
        )?
    } else {
        media_transcription::Transcriber::configure(
            profile.path(),
            &format!(
                "version = 1\nffmpeg = {0:?}\nwhisper_cli = {0:?}\nmodel = {0:?}\n",
                std::env::current_exe()?.to_string_lossy(),
            ),
        )?
    });
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let base = format!("http://{}/v1", listener.local_addr()?);
    let (ready, commands) = oneshot::channel();
    let (stop, stopped) = oneshot::channel();
    let running = tokio::spawn(serve_with_client(
        listener,
        HeaderValue::from_str(&format!("Bearer {KEY}"))?,
        host,
        DeviceConnections::default(),
        async {
            let _ = stopped.await;
        },
        |client| {
            let _ = ready.send(client);
        },
    ));
    let commands = commands.await?;
    let client = reqwest::Client::builder().no_proxy().build()?;
    let (target, phone) = pair(&client, &base, "Microphone phone").await?;
    let (worker_id, token) = pair(&client, &base, "Compute worker").await?;
    let submission = json!({"prompt":"听取现场口述", "generic":true, "recording_device_id":target});
    loopback::mutate(
        client.post(format!("{base}/runs")).bearer_auth(&phone),
        "unauthorized-recording",
        Some(&submission),
        StatusCode::FORBIDDEN,
    )
    .await?;
    let run = mutate(
        &client,
        &base,
        "/runs",
        "authorized-recording",
        Some(&submission),
        StatusCode::ACCEPTED,
    )
    .await?;
    let run_id = run["id"].as_str().unwrap().to_owned();
    let route = format!("/runs/{run_id}");
    let path = format!("{base}{route}");
    client
        .post(format!("{base}/worker/poll"))
        .bearer_auth(&token)
        .json(&json!({
            "version": run::portable::PROTOCOL, "instance": "1".repeat(32),
            "models":{"local":false}, "workflows":{}, "phone_photo":true
        }))
        .send()
        .await?
        .error_for_status()?;
    let current = fetch(&client, &base, &route).await?;
    let handoff = json!({"target_device_id":worker_id,"expected_rev":current["revision"]});
    loopback::mutate(
        client.post(format!("{path}/handoff")).bearer_auth(KEY),
        "old-recording-worker",
        Some(&handoff),
        StatusCode::CONFLICT,
    )
    .await?;
    let worker =
        super::worker::Worker::open(executor.path(), base.trim_end_matches("/v1"), token.clone())?;
    assert!(worker.poll().await?.is_none());
    let handed = loopback::mutate(
        client.post(format!("{path}/handoff")).bearer_auth(KEY),
        "recording-worker",
        Some(&handoff),
        StatusCode::ACCEPTED,
    )
    .await?;
    let work = worker.poll().await?.context("缺少已交接的录音任务")?;
    let mut forged = serde_json::to_value(&work)?["checkpoint"].clone();
    // The legacy shape without a kind represents a photo and cannot replace a recording grant.
    forged["photo_tool"] = json!({"pending":{"target":target,"purpose":"拍照","call":"forged"}});
    let response = client.post(format!("{base}/worker/commit/{run_id}")).bearer_auth(&token).json(&json!({
        "instance":worker.lease(&work).instance, "progress":{
            "epoch":handed["executor"]["epoch"], "sequence":1, "text":"", "activities":[],
            "update":{"commit":{"checkpoint":forged,"activities":[],"artifacts":[],"advance_reply":true}}
        }
    })).send().await?;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    worker.execute(work).await?;
    let inbox = |credential: &str| {
        client
            .get(format!("{base}/capture/requests"))
            .bearer_auth(credential)
    };
    assert_eq!(loopback::fetch(inbox(&token)).await?["requests"], json!([]));
    let requested = loopback::fetch(inbox(&phone)).await?;
    assert_eq!(requested["requests"].as_array().unwrap().len(), 1);
    let request = &requested["requests"][0];
    assert_eq!(request["purpose"], "收集现场口述");
    assert_eq!(request["run_id"], run_id);
    assert_eq!(request["kind"], "recording");
    let request_id = request["id"].as_str().unwrap().to_owned();
    mutate(
        &client,
        &base,
        &format!("{route}/resume"),
        "premature-recording-resume",
        None,
        StatusCode::CONFLICT,
    )
    .await?;

    if let Some(case) = speech_case {
        let data =
            json!({"wav_base64":STANDARD.encode(fs::read(case.join("phone-recording.wav"))?)});
        let delivery = || {
            client
                .post(format!("{path}/microphone/{request_id}/recording"))
                .bearer_auth(&phone)
        };
        for _ in 0..2 {
            loopback::mutate(delivery(), "deliver-recording", Some(&data), StatusCode::OK).await?;
        }
    } else {
        let home = commands.upgrade().context("测试家庭节点退出")?;
        let run_id = run_id.clone();
        let (status, _) = dispatch(home, move |host| {
            host.finish_capture(
                &run_id,
                &request_id,
                Some(&target),
                CaptureKind::Recording,
                Some("1\n00:00:00,000 --> 00:00:01,000\n现场补充说明\n".as_bytes()),
                "deliver-recording",
                &[12; 32],
            )
        })
        .await
        .map_err(|error| anyhow::anyhow!(error.message))?;
        assert_eq!(status, StatusCode::OK);
    }
    assert_eq!(loopback::fetch(inbox(&phone)).await?["requests"], json!([]));
    mutate(
        &client,
        &base,
        &format!("{route}/resume"),
        "resume-recording",
        None,
        StatusCode::OK,
    )
    .await?;
    let completed = wait_for(&client, &base, &route, "status", "complete").await?;
    assert_eq!(completed["id"], run_id);
    assert_eq!(completed["reply"], "已收到授权录音");
    assert_eq!(completed["attachments"].as_array().unwrap().len(), 1);
    let expired = mutate(&client, &base, "/runs", "recording-to-expire",
        Some(&json!({"prompt":"录音过期测试","generic":true,"recording_device_id": submission["recording_device_id"]})),
        StatusCode::ACCEPTED).await?;
    let expired_id = expired["id"].as_str().unwrap();
    let route = format!("/runs/{expired_id}");
    wait_for(&client, &base, &route, "status", "stopped").await?;
    assert_eq!(
        rusqlite::Connection::open(History::path(profile.path())?)?.execute(
            "UPDATE edge_photo_requests SET expires = 0 WHERE run = ?1",
            [expired_id],
        )?,
        1
    );
    assert_eq!(loopback::fetch(inbox(&phone)).await?["requests"], json!([]));
    mutate(
        &client,
        &base,
        &format!("{route}/resume"),
        "resume-expired-recording",
        None,
        StatusCode::OK,
    )
    .await?;
    let completed = wait_for(&client, &base, &route, "status", "complete").await?;
    assert_eq!(completed["id"], expired_id);
    assert_eq!(completed["reply"], "录音过期，继续原任务");
    assert_eq!(completed["attachments"], json!([]));
    stop.send(()).unwrap();
    running.await??;
    vendor.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn required_consultation_survives_handoff_and_sends_only_selected_evidence_once() -> Result<()>
{
    const QUESTION: &str = "应该先检查哪个端口";
    const EVIDENCE: &str = "端口 A 已通过自检，端口 B 报错。";
    const PRIVATE: &str = "仅编排模型可见的附件剩余内容";

    let home = tempfile::tempdir()?;
    let worker_root = tempfile::tempdir()?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    fs::write(
        home.path().join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{address}/v1'\n[routes]\nlocal=[{{provider='local',model='home',tools=true}}]\nexpert=[{{provider='local',model='analysis'}}]\nfailed_expert=[{{provider='local',model='empty'}}]"
        ),
    )?;
    fs::write(
        worker_root.path().join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{address}/v1'\n[routes]\nlocal=[{{provider='local',model='worker',tools=true}}]"
        ),
    )?;
    let starting = Arc::new(Notify::new());
    let asked = Arc::new(Notify::new());
    let release = Arc::new(Notify::new());
    let attempts = Arc::new(AtomicUsize::new(0));
    let provider = Router::new().route("/v1/chat/completions", post({
        let (starting, asked, release, attempts) = (starting.clone(), asked.clone(), release.clone(), attempts.clone());
        move |Json(body): Json<Value>| {
            let (starting, asked, release, attempts) = (starting.clone(), asked.clone(), release.clone(), attempts.clone());
            async move {
                let messages = body["messages"].as_array().unwrap();
                let stop = |text| Json(json!({"choices":[{"finish_reason":"stop","message":{"content":text}}]}));
                let call = |id, name, arguments: Value| Json(json!({"choices":[{"finish_reason":"tool_calls","message":{"tool_calls":[{
                    "id":id, "function":{"name":name, "arguments":arguments.to_string()}
                }]}}]}));
                if body["model"] == "analysis" {
                    attempts.fetch_add(1, Ordering::SeqCst);
                    assert_eq!(messages.len(), 2);
                    assert!(body.get("tools").is_none());
                    assert_eq!(serde_json::from_str::<Value>(messages[1]["content"].as_str().unwrap()).unwrap(),
                        json!({"question":QUESTION,"evidence":EVIDENCE}));
                    assert!(!body.to_string().contains(PRIVATE));
                    asked.notify_one();
                    release.notified().await;
                    return stop("优先复查端口 B。");
                }
                if body["model"] == "empty" {
                    attempts.fetch_add(1, Ordering::SeqCst);
                    return stop("");
                }
                let tools = body["tools"].as_array().unwrap();
                let offered = tools.iter().any(|tool| tool["function"]["name"] == "consult_model");
                if body["model"] == "home" {
                    if messages.iter().any(|message| message["content"] == "只用本机资料") {
                        assert!(!offered);
                        return stop("本机处理完成。");
                    }
                    if messages.iter().any(|message| message["content"] == "测试编排模型跳过咨询") {
                        assert!(offered);
                        return stop("编排模型的临时答案。");
                    }
                    if messages.iter().any(|message| message["content"] == "测试协作服务失败") {
                        assert!(offered);
                        return call("consult", "consult_model", json!({"question":QUESTION,"evidence":EVIDENCE}));
                    }
                    assert!(offered);
                    starting.notify_one();
                    return std::future::pending::<Json<Value>>().await;
                }
                let last = messages.last().unwrap();
                match last["tool_call_id"].as_str() {
                    None if body["tool_choice"] == "required" => {
                        assert_eq!(tools.len(), 1);
                        assert!(last["content"].as_str().unwrap().contains("consult_model"));
                        call("consult", "consult_model", json!({"question":QUESTION,"evidence":EVIDENCE}))
                    }
                    None => {
                        assert!(offered);
                        call("read", "read_attachment", json!({"index":1}))
                    }
                    Some("read") => {
                        assert!(last["content"].as_str().unwrap().contains(PRIVATE));
                        stop("未经协作的初步判断。")
                    }
                    Some("consult") => {
                        assert!(!offered);
                        assert!(last["content"].as_str().unwrap().contains("优先复查端口 B"));
                        stop("已核对附件，优先复查端口 B。")
                    }
                    _ => unreachable!(),
                }
            }
        }
    }));
    let provider = tokio::spawn(axum::serve(listener, provider).into_future());
    let (base, stop, server) = start(home.path()).await?;
    let client = reqwest::Client::builder().no_proxy().build()?;
    let (device, token) = pair(&client, &base, "Consultation worker").await?;
    let local = mutate(
        &client,
        &base,
        "/runs",
        "local-only",
        Some(&json!({"prompt":"只用本机资料","generic":true,"model":"local"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let local_path = format!("/runs/{}", local["id"].as_str().unwrap());
    wait_for(&client, &base, &local_path, "status", "complete").await?;
    let skipped = json!({"prompt":"测试编排模型跳过咨询","generic":true,"model":"local","consultation_model":"expert"});
    let optional = mutate(
        &client,
        &base,
        "/runs",
        "optional-expert",
        Some(&skipped),
        StatusCode::ACCEPTED,
    )
    .await?;
    let optional_path = format!("/runs/{}", optional["id"].as_str().unwrap());
    let finished = wait_for(&client, &base, &optional_path, "status", "complete").await?;
    assert_eq!(finished["reply"], "编排模型的临时答案。");
    let mut required = skipped;
    required["consultation_required"] = json!(true);
    let rejected = mutate(
        &client,
        &base,
        "/runs",
        "required-invalid-tool",
        Some(&required),
        StatusCode::ACCEPTED,
    )
    .await?;
    let rejected_path = format!("/runs/{}", rejected["id"].as_str().unwrap());
    let failed = wait_for(&client, &base, &rejected_path, "status", "failed").await?;
    assert_eq!(failed["reply"], "");
    assert!(
        failed
            .to_string()
            .contains("编排模型未能提交有效的协作请求")
    );
    assert_eq!(attempts.load(Ordering::SeqCst), 0);
    let failed_specialist = mutate(
        &client,
        &base,
        "/runs",
        "empty-expert",
        Some(
            &json!({"prompt":"测试协作服务失败", "generic":true, "model":"local",
            "consultation_model":"failed_expert", "consultation_required":true}),
        ),
        StatusCode::ACCEPTED,
    )
    .await?;
    let failed_specialist_path = format!("/runs/{}", failed_specialist["id"].as_str().unwrap());
    let failed = wait_for(&client, &base, &failed_specialist_path, "status", "failed").await?;
    assert_eq!(failed["reply"], "");
    assert!(failed.to_string().contains("未收到协作模型的有效回复"));
    mutate(
        &client,
        &base,
        &format!("{failed_specialist_path}/resume"),
        "resume-empty-expert",
        None,
        StatusCode::OK,
    )
    .await?;
    let failed = wait_for(&client, &base, &failed_specialist_path, "status", "failed").await?;
    assert!(failed.to_string().contains("当前运行没有已保存的协作回复"));
    assert_eq!(attempts.swap(0, Ordering::SeqCst), 1);
    let submission = json!({
        "prompt":"核对端口诊断记录再给出处理顺序", "generic":true, "model":"local",
        "consultation_model":"expert", "consultation_required":true,
        "attachments":[{"name":"诊断.txt","text":format!("{EVIDENCE}\n{PRIVATE}")}]
    });
    loopback::mutate(
        client.post(format!("{base}/runs")).bearer_auth(&token),
        "unauthorized-expert",
        Some(&submission),
        StatusCode::FORBIDDEN,
    )
    .await?;
    let run = mutate(
        &client,
        &base,
        "/runs",
        "authorized-expert",
        Some(&submission),
        StatusCode::ACCEPTED,
    )
    .await?;
    let id = run["id"].as_str().unwrap();
    let path = format!("/runs/{id}");
    tokio::time::timeout(Duration::from_secs(5), starting.notified()).await?;
    let worker = super::worker::Worker::open(
        worker_root.path(),
        base.trim_end_matches("/v1"),
        token.clone(),
    )?;
    assert!(worker.poll().await?.is_none());
    let before = fetch(&client, &base, &path).await?;
    mutate(
        &client,
        &base,
        &format!("{path}/handoff"),
        "handoff-expert",
        Some(&json!({"target_device_id":device,"expected_rev":before["revision"]})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let work = worker.poll().await?.context("缺少已交接的任务")?;
    let lease = worker.lease(&work);
    let packet = json!({"lease":lease,"input":{"question":QUESTION,"evidence":EVIDENCE}});
    let consult = || {
        client
            .post(format!("{base}/worker/consultation"))
            .bearer_auth(&token)
            .json(&packet)
    };
    assert_eq!(consult().send().await?.status(), StatusCode::FORBIDDEN);

    let executing = tokio::spawn(async move { worker.execute(work).await });
    tokio::time::timeout(Duration::from_secs(5), asked.notified()).await?;
    assert_eq!(consult().send().await?.status(), StatusCode::CONFLICT);
    assert_eq!(fetch(&client, &base, &path).await?["reply"], "");
    release.notify_one();
    executing.await??;
    let result = fetch(&client, &base, &path).await?;
    assert_eq!(result["id"], id);
    assert_eq!(result["status"], "complete");
    assert_eq!(result["reply"], "已核对附件，优先复查端口 B。");
    assert_eq!(attempts.load(Ordering::SeqCst), 1);
    stop.send(()).unwrap();
    server.await??;
    provider.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn handed_off_run_keeps_its_tool_result_and_fences_stale_workers() -> Result<()> {
    fn model(root: &Path, address: SocketAddr) -> Result<()> {
        fs::write(
            root.join("models.toml"),
            format!(
                "[providers.local]\nbase_url='http://{address}/v1'\n[providers.external]\nbase_url='https://example.invalid/v1'\n[routes]\nlocal=[{{provider='local',model='fixture',tools=true}},{{provider='external',model='skip'}}]\nexternal=[{{provider='external',model='skip'}}]"
            ),
        )?;
        Ok(())
    }

    let profile = tempfile::tempdir()?;
    let first = tempfile::tempdir()?;
    let second = tempfile::tempdir()?;
    let home_listener = TcpListener::bind("127.0.0.1:0").await?;
    let first_listener = TcpListener::bind("127.0.0.1:0").await?;
    let second_listener = TcpListener::bind("127.0.0.1:0").await?;
    model(profile.path(), home_listener.local_addr()?)?;
    model(first.path(), first_listener.local_addr()?)?;
    model(second.path(), second_listener.local_addr()?)?;
    for node in [&profile, &second] {
        let plugin = node.path().join("plugins/draft");
        fs::create_dir_all(&plugin)?;
        fs::write(
            plugin.join("plugin.toml"),
            include_str!("../../../../examples/draft/plugin.toml"),
        )?;
    }
    let home_called = Arc::new(Notify::new());
    let read_committed = Arc::new(Notify::new());
    let resume_first = Arc::new(Notify::new());
    let artifact_committed = Arc::new(Notify::new());
    let resume_second = Arc::new(Notify::new());
    let home_called_handler = home_called.clone();
    let resume_first_handler = resume_first.clone();
    let read_committed_handler = read_committed.clone();
    let home_provider = Router::new().route(
        "/v1/chat/completions",
        post(move |Json(body): Json<Value>| {
            let called = home_called_handler.clone();
            async move {
                let messages = body["messages"].as_array().unwrap();
                if messages.last().unwrap()["content"] == "生成可供接管任务读取的草稿" {
                    let content = format!(
                        "{}## 历史版本 41\n{}\n后续签字",
                        "旧版开头\n".repeat(1300),
                        "复检说明。\n".repeat(400)
                    );
                    return Json(json!({"choices":[{"finish_reason":"tool_calls","message":{"tool_calls":[{
                        "id":"seed-history","function":{"name":"draft_artifact","arguments":json!({"name":"previous.md","content":content}).to_string()}
                    }]}}]}));
                }
                if messages.last().unwrap()["tool_call_id"] == "seed-history" {
                    return Json(json!({"choices":[{"finish_reason":"stop","message":{"content":"已保存草稿。"}}]}));
                }
                if let Some(repeated) = messages.iter().find(|message| message["tool_call_id"] == "repeat-artifact") {
                    assert!(repeated["content"].as_str().unwrap().contains("已保存相同内容"));
                    return Json(json!({"choices":[{"finish_reason":"stop","message":{"content":"家庭节点已确认执行节点生成的产物。"}}]}));
                }
                if messages.iter().any(|message| message["tool_call_id"] == "worker-artifact") {
                    return Json(json!({"choices":[{"finish_reason":"tool_calls","message":{"tool_calls":[{
                        "id":"repeat-artifact","function":{"name":"draft_artifact","arguments":"{\"content\":\"验证产物\",\"name\":\"review.md\"}"}
                    }]}}]}));
                }
                called.notify_one();
                std::future::pending::<Json<Value>>().await
            }
        }),
    );
    let pc_provider = Router::new().route("/v1/chat/completions", post(move |Json(body): Json<Value>| {
        let read = read_committed_handler.clone();
        let resume = resume_first_handler.clone();
        async move {
            if let Some(tool) = body["messages"].as_array().unwrap().iter().find(|message| message["role"] == "tool") {
                assert!(tool["content"].as_str().unwrap().contains("revision marker 42"));
                let history = body["messages"].as_array().unwrap().last().unwrap();
                let content = history["content"].as_str().unwrap();
                if history["tool_call_id"] == "read-history-file" {
                    assert!(content.starts_with("[起始行 1301，"));
                    assert!(content.contains("## 历史版本 41\n复检说明。"));
                    assert!(!content.contains("旧版开头") && !content.contains("后续签字"));
                    assert!(content.len() <= 4096);
                    let (_, next) = content.split_once("next_offset=").unwrap();
                    let (offset, _) = next.split_once(']').unwrap();
                    let offset: usize = offset.parse().unwrap();
                    return Json(json!({"choices":[{"finish_reason":"tool_calls","message":{"tool_calls":[{
                        "id":"read-history-tail", "function":{"name":crate::run::READ_HISTORY_ARTIFACT,
                            "arguments":json!({"number":1,"offset":offset}).to_string()}
                    }]}}]}));
                }
                assert_eq!(history["tool_call_id"], "read-history-tail");
                assert!(content.ends_with("后续签字") && !content.contains("历史版本 41"));
                read.notify_one();
                resume.notified().await;
                Json(json!({"choices":[{"finish_reason":"stop","message":{"content":"旧执行节点的迟到回复"}}]}))
            } else {
                assert!(!body["messages"].to_string().contains("历史版本 41"));
                assert!(body["messages"].to_string().contains("previous.md"));
                let read_tool = body["tools"].as_array().unwrap().iter()
                    .find(|tool| tool["function"]["name"] == crate::run::READ_HISTORY_ARTIFACT)
                    .unwrap();
                assert_eq!(read_tool["function"]["parameters"]["properties"]["find"]["type"], "string");
                Json(json!({"choices":[{"finish_reason":"tool_calls","message":{"tool_calls":[
                    {"id":"read-project-file","function":{"name":"read_attachment","arguments":"{\"index\":1,\"line_numbers\":true}"}},
                    {"id":"read-history-file","function":{"name":crate::run::READ_HISTORY_ARTIFACT,
                        "arguments":json!({"number":1,"find":"历史版本 41"}).to_string()}}
                ]}}]}))
            }
        }
    }));
    let ai_provider = Router::new().route("/v1/chat/completions", post({
        let committed = artifact_committed.clone();
        let resume = resume_second.clone();
        move |Json(body): Json<Value>| {
            let committed = committed.clone();
            let resume = resume.clone();
            async move {
                let tools: Vec<_> = body["messages"].as_array().unwrap().iter().filter(|msg| msg["role"] == "tool").collect();
                if tools.is_empty() {
                    return Json(json!({"choices":[{"finish_reason":"tool_calls","message":{"tool_calls":[
                        {"id":"worker-artifact","function":{"name":"draft_artifact","arguments":"{\"name\":\"review.md\",\"content\":\"验证产物\"}"}}
                    ]}}]}));
                }
                if tools[0]["tool_call_id"] == "worker-artifact" {
                    assert_eq!(tools.len(), 1);
                    committed.notify_one();
                    resume.notified().await;
                    return Json(json!({"choices":[{"finish_reason":"stop","message":{"content":"AI 节点的迟到回复"}}]}));
                }
                assert_eq!(tools[0]["tool_call_id"], "read-project-file");
                assert!(tools[0]["content"].as_str().unwrap().contains("revision marker 42"));
                assert_eq!(tools.len(), 3);
                assert_eq!(tools[1]["tool_call_id"], "read-history-file");
                assert!(tools[1]["content"].as_str().unwrap().contains("历史版本 41"));
                assert_eq!(tools[2]["tool_call_id"], "read-history-tail");
                assert!(tools[2]["content"].as_str().unwrap().ends_with("后续签字"));
                Json(json!({"choices":[{"finish_reason":"stop","message":{"content":"已从上一个设备验证文件 revision marker 42。"}}]}))
            }
        }
    }));
    let providers = [
        tokio::spawn(axum::serve(home_listener, home_provider).into_future()),
        tokio::spawn(axum::serve(first_listener, pc_provider).into_future()),
        tokio::spawn(axum::serve(second_listener, ai_provider).into_future()),
    ];
    let (base, stop, host) = start(profile.path()).await?;
    let endpoint = base.trim_end_matches("/v1");
    let client = reqwest::Client::new();
    let (pc_id, pc_token) = pair(&client, &base, "PC").await?;
    let (ai_id, ai_token) = pair(&client, &base, "AI Server").await?;
    let pc = worker::Worker::open(first.path(), endpoint, pc_token.clone())?;
    let ai = worker::Worker::open(second.path(), endpoint, ai_token.clone())?;
    assert!(pc.poll().await?.is_none());
    assert!(ai.poll().await?.is_none());
    let workers = fetch(&client, &base, "/workers").await?;
    assert_eq!(workers["workers"].as_array().unwrap().len(), 2);
    assert!(workers["workers"][0]["models"].get("external").is_none());
    let seed = mutate(
        &client,
        &base,
        "/runs",
        "seed-history",
        Some(&json!({
            "prompt":"生成可供接管任务读取的草稿", "model":"local"
        })),
        StatusCode::ACCEPTED,
    )
    .await?;
    let seed_path = format!("/runs/{}", seed["id"].as_str().unwrap());
    wait_for(&client, &base, &seed_path, "status", "complete").await?;
    let created = mutate(&client, &base, "/runs", "handoff-case", Some(&json!({
        "task_id":seed["task_id"],
        "prompt":"请读取项目文件和核对版本号", "model":"local", "attachments":[{"name":"project.txt","text":"revision marker 42"}]
    })), StatusCode::ACCEPTED).await?;
    let id = created["id"].as_str().unwrap();
    let route = format!("/runs/{id}");
    tokio::time::timeout(Duration::from_secs(5), home_called.notified())
        .await
        .context("家庭节点没有请求本地模型")?;
    let latest = fetch(&client, &base, &route).await?;
    let handoff = format!("{route}/handoff");
    let to_pc = json!({"target_device_id": pc_id, "expected_rev": latest["revision"]});
    let pc_run = mutate(
        &client,
        &base,
        &handoff,
        "to-pc",
        Some(&to_pc),
        StatusCode::ACCEPTED,
    )
    .await?;
    assert_eq!(pc_run["executor"]["device_id"], pc_id);
    assert_eq!(
        mutate(
            &client,
            &base,
            &handoff,
            "to-pc",
            Some(&to_pc),
            StatusCode::OK
        )
        .await?["id"],
        id
    );
    let first_work = pc.poll().await?.context("PC 没有收到接管任务")?;
    let old_lease = pc.lease(&first_work);
    let pc_work = tokio::spawn(async move { pc.execute(first_work).await });
    tokio::time::timeout(Duration::from_secs(6), read_committed.notified())
        .await
        .context("PC 没有提交附件读取检查点")?;
    let latest = fetch(&client, &base, &route).await?;
    assert_eq!(latest["executor"]["device_id"], pc_id);
    assert!(latest["revision"].as_i64() > pc_run["revision"].as_i64());
    assert!(pc_run["execution_id"].is_string());
    assert_eq!(latest["execution_id"], pc_run["execution_id"]);
    let mut to_ai = json!({"target_device_id": ai_id, "expected_rev": pc_run["revision"]});
    mutate(
        &client,
        &base,
        &handoff,
        "strict-old-revision",
        Some(&to_ai),
        StatusCode::CONFLICT,
    )
    .await?;
    to_ai["expected_execution"] = pc_run["execution_id"].clone();
    let (one, two) = tokio::try_join!(
        client
            .post(format!("{base}{handoff}"))
            .bearer_auth(KEY)
            .header("idempotency-key", "to-ai-one")
            .json(&to_ai)
            .send(),
        client
            .post(format!("{base}{handoff}"))
            .bearer_auth(KEY)
            .header("idempotency-key", "to-ai-two")
            .json(&to_ai)
            .send(),
    )?;
    let mut statuses = [one.status(), two.status()];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::ACCEPTED, StatusCode::CONFLICT]);
    let assigned = fetch(&client, &base, &route).await?;
    assert_eq!(assigned["executor"]["device_id"], ai_id);
    assert_ne!(assigned["execution_id"], pc_run["execution_id"]);
    assert_eq!(
        client
            .post(format!("{base}/worker/history-artifact"))
            .bearer_auth(&pc_token)
            .json(&json!({"lease":old_lease, "read":{"number":1,"find":"历史版本 41"}}))
            .send()
            .await?
            .status(),
        StatusCode::CONFLICT,
    );
    mutate(
        &client,
        &base,
        &handoff,
        "old-execution-with-current-revision",
        Some(&json!({
            "target_device_id": pc_id, "expected_rev": assigned["revision"],
            "expected_execution": pc_run["execution_id"]
        })),
        StatusCode::CONFLICT,
    )
    .await?;
    resume_first.notify_one();
    assert!(
        tokio::time::timeout(Duration::from_secs(5), pc_work)
            .await??
            .is_err()
    );
    let second_work = ai.poll().await?.context("AI Server 没有收到接管任务")?;
    let ai_lease = ai.lease(&second_work);
    assert!(ai_lease.epoch > old_lease.epoch);
    stop.send(()).unwrap();
    host.await??;

    let (base, stop, host) = start(profile.path()).await?;
    let new_ai = worker::Worker::open(
        second.path(),
        base.trim_end_matches("/v1"),
        ai_token.clone(),
    )?;
    assert_eq!(
        client
            .post(format!("{base}/worker/lease"))
            .bearer_auth(&ai_token)
            .json(&ai_lease)
            .send()
            .await?
            .status(),
        StatusCode::CONFLICT
    );
    assert!(new_ai.poll().await?.is_none());
    let recovered = fetch(&client, &base, &route).await?;
    assert_eq!(recovered["status"], "interrupted");
    assert!(recovered.get("execution_id").is_none());
    mutate(
        &client,
        &base,
        &handoff,
        "old-execution-after-restart",
        Some(&json!({
            "target_device_id": ai_id, "expected_rev": recovered["revision"],
            "expected_execution": assigned["execution_id"]
        })),
        StatusCode::CONFLICT,
    )
    .await?;
    mutate(
        &client,
        &base,
        &handoff,
        "after-restart",
        Some(&json!({
            "target_device_id": ai_id, "expected_rev": recovered["revision"]
        })),
        StatusCode::ACCEPTED,
    )
    .await?;
    let work = new_ai.poll().await?.context("恢复后未收到同一任务")?;
    assert_eq!(work.run_id, id);
    assert!(work.epoch > ai_lease.epoch);
    tokio::time::timeout(Duration::from_secs(8), new_ai.execute(work)).await??;
    let complete = fetch(&client, &base, &route).await?;
    assert_eq!(complete["status"], "complete");
    assert_eq!(complete["task_id"], created["task_id"]);
    assert_eq!(
        complete["reply"],
        "已从上一个设备验证文件 revision marker 42。"
    );
    assert!(complete.get("executor").is_none());

    let second_run = mutate(
        &client,
        &base,
        "/runs",
        "round-trip",
        Some(&json!({"prompt":"生成一份验证产物", "model":"local", "workflow":"draft"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let second_id = second_run["id"].as_str().unwrap();
    let second_route = format!("/runs/{second_id}");
    let second_handoff = format!("{second_route}/handoff");
    tokio::time::timeout(Duration::from_secs(5), home_called.notified()).await?;
    assert!(new_ai.poll().await?.is_none());
    let ready_to_move = fetch(&client, &base, &second_route).await?;
    mutate(
        &client,
        &base,
        &second_handoff,
        "round-trip-to-ai",
        Some(&json!({
            "target_device_id": ai_id, "expected_rev": ready_to_move["revision"]
        })),
        StatusCode::ACCEPTED,
    )
    .await?;
    let work = new_ai.poll().await?.context("AI 节点未收到往返测试任务")?;
    let lease = new_ai.lease(&work);
    let before_artifact = json!({"instance":lease.instance,"progress":{
        "epoch":lease.epoch,"sequence":1,"text":"","activities":[],
        "update":{"commit":{"checkpoint":serde_json::to_value(&work)?["checkpoint"],
            "activities":[],"artifacts":[],"conclusion":{"Ok":"任务已完成"},"advance_reply":true}}
    }});
    let rejected = client
        .post(format!("{base}/worker/commit/{second_id}"))
        .bearer_auth(&ai_token)
        .json(&before_artifact)
        .send()
        .await?;
    assert_eq!(rejected.status(), StatusCode::BAD_REQUEST);
    assert!(rejected.text().await?.contains("尚未收到有效产物"));
    let second_work = tokio::spawn(async move { new_ai.execute(work).await });
    tokio::time::timeout(Duration::from_secs(6), artifact_committed.notified()).await?;
    let written = fetch(&client, &base, &second_route).await?;
    assert_eq!(written["artifacts"].as_array().unwrap().len(), 1);
    assert_eq!(written["artifacts"][0]["name"], "review.md");
    let home = mutate(
        &client,
        &base,
        &second_handoff,
        "round-trip-to-home",
        Some(&json!({
            "target_device_id": "home", "expected_rev": written["revision"]
        })),
        StatusCode::ACCEPTED,
    )
    .await?;
    assert_eq!(home["executor"]["device_id"], "home");
    resume_second.notify_one();
    assert!(
        tokio::time::timeout(Duration::from_secs(5), second_work)
            .await??
            .is_err()
    );
    let complete = wait_for(&client, &base, &second_route, "status", "complete").await?;
    assert_eq!(complete["reply"], "家庭节点已确认执行节点生成的产物。");
    assert_eq!(complete["artifacts"].as_array().unwrap().len(), 1);
    stop.send(()).unwrap();
    host.await??;
    for provider in providers {
        provider.abort();
    }
    Ok(())
}

#[tokio::test]
async fn worker_offline_fences_backgrounded_instance_and_releases_assignment() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        directory.path().join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='fixture',tools=true}}]",
            listener.local_addr()?
        ),
    )?;
    let requested = Arc::new(Notify::new());
    let upstream = Router::new().route(
        "/v1/chat/completions",
        post({
            let requested = Arc::clone(&requested);
            move || {
                let requested = Arc::clone(&requested);
                async move {
                    requested.notify_one();
                    std::future::pending::<Json<Value>>().await
                }
            }
        }),
    );
    let provider = tokio::spawn(axum::serve(listener, upstream).into_future());
    let (base, stop, host) = start(directory.path()).await?;
    let client = reqwest::Client::new();
    let (phone, token) = pair(&client, &base, "iOS").await?;
    let first = "a".repeat(32);
    let next = "b".repeat(32);
    let poll = |instance: &str| {
        client
            .post(format!("{base}/worker/poll"))
            .bearer_auth(&token)
            .json(&json!({
                "instance":instance, "version":run::portable::PROTOCOL,
                "models":{"local":false}, "workflows":{}
            }))
            .send()
    };
    let offline = |instance: &str| {
        client
            .post(format!("{base}/worker/offline"))
            .bearer_auth(&token)
            .json(&json!({"instance":instance}))
            .send()
    };
    poll(&first).await?.error_for_status()?;
    let created = mutate(
        &client,
        &base,
        "/runs",
        "mobile-run",
        Some(&json!({"prompt":"继续同一个会话"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    tokio::time::timeout(Duration::from_secs(5), requested.notified()).await?;
    let id = created["id"].as_str().unwrap();
    let route = format!("/runs/{id}");
    let handoff = format!("{route}/handoff");
    let initial = fetch(&client, &base, &route).await?;
    let assign = |revision: Value| json!({"target_device_id":phone,"expected_rev":revision});
    let first_lease = mutate(
        &client,
        &base,
        &handoff,
        "to-phone",
        Some(&assign(initial["revision"].clone())),
        StatusCode::ACCEPTED,
    )
    .await?;

    offline(&first).await?.error_for_status()?;
    assert_eq!(
        fetch(&client, &base, "/workers").await?["workers"],
        json!([])
    );
    let suspended = fetch(&client, &base, &route).await?;
    assert_eq!(suspended["status"], "interrupted");
    assert!(suspended["revision"].as_i64() > first_lease["revision"].as_i64());
    assert_eq!(poll(&first).await?.status(), StatusCode::CONFLICT);
    poll(&next).await?.error_for_status()?;
    let second_lease = mutate(
        &client,
        &base,
        &handoff,
        "back-in-foreground",
        Some(&assign(suspended["revision"].clone())),
        StatusCode::ACCEPTED,
    )
    .await?;
    offline(&first).await?.error_for_status()?;
    let resumed = fetch(&client, &base, &route).await?;
    assert_eq!(resumed["executor"], second_lease["executor"]);
    assert_eq!(resumed["task_id"], created["task_id"]);
    assert!(resumed["executor"]["epoch"].as_i64() > first_lease["executor"]["epoch"].as_i64());
    offline(&next).await?.error_for_status()?;
    assert_eq!(
        fetch(&client, &base, &route).await?["status"],
        "interrupted"
    );
    stop.send(()).unwrap();
    host.await??;
    provider.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn shared_file_requires_its_recipient_and_survives_task_handoff() -> Result<()> {
    async fn pending_delivery(request: reqwest::RequestBuilder) -> Result<String> {
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let offer =
                    loopback::fetch(request.try_clone().context("无法重试共享请求")?).await?;
                if let Some(ticket) = offer["ticket"].as_str() {
                    return Ok(ticket.into());
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
        .await?
    }

    let home = tempfile::tempdir()?;
    let worker_root = tempfile::tempdir()?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let content = "intake marker 39\n";
    for (path, model) in [(home.path(), "home"), (worker_root.path(), "worker")] {
        fs::write(
            path.join("models.toml"),
            format!(
                "[providers.local]\nbase_url='http://{address}/v1'\n[routes]\nlocal=[{{provider='local',model='{model}',tools=true,vision=true}}]"
            ),
        )?;
    }
    let home_started = Arc::new(Notify::new());
    let model = Router::new().route("/v1/chat/completions", post({
        let home_started = Arc::clone(&home_started);
        move |Json(body): Json<Value>| {
            let home_started = Arc::clone(&home_started);
            async move {
                if body["model"] == "home" {
                    home_started.notify_one();
                    std::future::pending::<()>().await;
                }
                let messages = body["messages"].as_array().unwrap();
                let last = messages.last().unwrap();
                let photo = messages.iter()
                    .filter_map(|message| message["content"].as_array())
                    .flatten()
                    .find_map(|part| part["image_url"]["url"].as_str());
                let choice = if let Some(photo) = photo {
                    let bytes = STANDARD
                        .decode(photo.strip_prefix("data:image/jpeg;base64,").unwrap())
                        .unwrap();
                    assert_eq!(run::decode_image(&bytes).unwrap().width(), 1200);
                    json!({"finish_reason":"stop","message":{"content":"已核对共享文件。"}})
                } else if last["role"] == "tool" {
                    assert!(last["content"].as_str().unwrap().contains(content.trim()));
                    json!({"finish_reason":"tool_calls","message":{"tool_calls":[{
                        "id":"photo-read","function":{"name":"read_attachment","arguments":"{\"index\":3}"}
                    }]}})
                } else {
                    json!({"finish_reason":"tool_calls","message":{"tool_calls":[{
                        "id":"shared-read","function":{"name":"read_attachment","arguments":"{\"index\":1,\"line_numbers\":true}"}
                    }]}})
                };
                Json(json!({"choices":[choice]}))
            }
        }
    }));
    let model = tokio::spawn(axum::serve(listener, model).into_future());
    let (base, stop, host) = start(home.path()).await?;
    let client = reqwest::Client::new();
    let (owner, owner_token) = pair(&client, &base, "PC").await?;
    let (recipient, recipient_token) = pair(&client, &base, "Phone").await?;
    let (other, other_token) = pair(&client, &base, "AI Server").await?;
    let caps = loopback::fetch(
        client
            .get(format!("{base}/capabilities"))
            .bearer_auth(&recipient_token),
    )
    .await?;
    assert_eq!(caps["paired_document_uploads"], true);
    assert_eq!(
        caps["document_upload_formats"],
        json!(["txt", "md", "csv", "tsv", "toml", "png", "jpg", "jpeg"])
    );
    let upload = |name: &str, bytes: Vec<u8>| {
        let metadata = json!({"name":name, "size":bytes.len(), "sha256":format!("{:x}", Sha256::digest(&bytes))});
        let bearer = recipient_token.clone();
        let (client, base) = (&client, &base);
        async move {
            let session = loopback::fetch(
                client
                    .post(format!("{base}/upload-sessions"))
                    .bearer_auth(&bearer)
                    .json(&metadata),
            )
            .await?;
            let id = session["session_id"].as_str().unwrap();
            let path = format!("{base}/upload-sessions/{id}");
            let limit = session["chunk_limit"].as_u64().unwrap() as usize;
            let mut offset = 0;
            for part in bytes.chunks(limit) {
                let progress = loopback::fetch(
                    client
                        .patch(format!("{path}?offset={offset}"))
                        .bearer_auth(&bearer)
                        .body(part.to_vec()),
                )
                .await?;
                offset += part.len();
                assert_eq!(progress["offset"], offset);
            }
            loopback::fetch(client.post(format!("{path}/complete")).bearer_auth(&bearer)).await
        }
    };
    let note = upload("现场笔记.md", "复核主板序列号".as_bytes().to_vec()).await?;
    let mut photo = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(2000, 1000).write_to(&mut photo, image::ImageFormat::Jpeg)?;
    let photo = upload("现场照片.jpg", photo.into_inner()).await?;
    assert_eq!(photo["name"], "现场照片.jpg");
    let pc = worker::Worker::open(
        worker_root.path(),
        base.trim_end_matches("/v1"),
        other_token.clone(),
    )?;
    assert!(pc.poll().await?.is_none());
    let offer = client.post(format!("{base}/resources/offer")).bearer_auth(&owner_token).json(&json!({
        "recipient":recipient,"name":"intake.txt","size":content.len(),"sha256":format!("{:x}", Sha256::digest(content))
    }));
    let first = loopback::fetch(offer.try_clone().unwrap()).await?;
    let resource = first["resource_id"].as_str().unwrap();
    assert!(first["ticket"].is_null());
    let list = |token: &str| client.get(format!("{base}/resources")).bearer_auth(token);
    let listing = loopback::fetch(list(&recipient_token)).await?;
    assert_eq!(listing["attachment_limit"], run::MAX_ATTACHMENTS);
    assert_eq!(
        listing["files"],
        json!([{ "id": resource, "name": "intake.txt", "size": content.len(), "source": "PC" }])
    );
    for token in [&other_token, &owner_token] {
        assert_eq!(loopback::fetch(list(token)).await?["files"], json!([]));
    }
    assert_eq!(list(KEY).send().await?.status(), StatusCode::FORBIDDEN);
    let submit = |token: &str, key: &str| {
        let mut attachments = vec![json!({"resource_id":resource})];
        if key == "approved-read" {
            attachments.push(json!({"upload_id":note["upload_id"]}));
            attachments.push(json!({"upload_id":photo["upload_id"]}));
        }
        client
            .post(format!("{base}/runs"))
            .bearer_auth(token)
            .header("idempotency-key", key)
            .json(&json!({"prompt":"读取共享文档","attachments":attachments}))
    };
    assert_eq!(
        submit(&other_token, "other-reads").send().await?.status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        submit(KEY, "admin-reads").send().await?.status(),
        StatusCode::FORBIDDEN
    );
    assert!(loopback::fetch(offer.try_clone().unwrap()).await?["ticket"].is_null());
    let request = submit(&recipient_token, "approved-read");
    let accepting = tokio::spawn(async move { request.send().await });
    let ticket = pending_delivery(offer.try_clone().unwrap()).await?;
    let delivery = |token: &str| {
        client
            .put(format!("{base}/resources/{resource}/delivery/{ticket}"))
            .bearer_auth(token)
    };
    assert_eq!(
        delivery(&other_token).body(content).send().await?.status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        delivery(&owner_token)
            .body("intake marker 99\n")
            .send()
            .await?
            .status(),
        StatusCode::BAD_REQUEST
    );
    delivery(&owner_token)
        .body(content)
        .send()
        .await?
        .error_for_status()?;
    let accepted = tokio::time::timeout(Duration::from_secs(5), accepting).await???;
    assert_eq!(accepted.status(), StatusCode::ACCEPTED);
    let accepted = accepted.json::<Value>().await?;
    let route = format!("/runs/{}", accepted["id"].as_str().unwrap());
    tokio::time::timeout(Duration::from_secs(5), home_started.notified()).await?;
    let running = fetch(&client, &base, &route).await?;
    client
        .delete(format!("{base}/resources/{resource}"))
        .bearer_auth(&owner_token)
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(
        loopback::fetch(list(&recipient_token)).await?["files"],
        json!([])
    );
    mutate(
        &client,
        &base,
        &format!("{route}/handoff"),
        "shared-to-worker",
        Some(&json!({
            "target_device_id": other, "expected_rev":running["revision"]
        })),
        StatusCode::ACCEPTED,
    )
    .await?;
    let work = pc.poll().await?.context("执行节点没有收到共享文件任务")?;
    assert_eq!(work.run_id, accepted["id"]);
    tokio::time::timeout(Duration::from_secs(8), pc.execute(work)).await??;
    let complete = fetch(&client, &base, &route).await?;
    assert_eq!(complete["reply"], "已核对共享文件。");
    assert_eq!(complete["task_id"], accepted["task_id"]);
    let source = fetch(
        &client,
        &base,
        &format!("{route}/source?ref=mocon-attachment:1/1"),
    )
    .await?;
    assert_eq!(source["text"], content.trim());
    assert_eq!(
        complete["attachments"],
        json!(["intake.txt", "现场笔记.md", "现场照片.jpg"])
    );
    let note = fetch(
        &client,
        &base,
        &format!("{route}/source?ref=mocon-attachment:2/1"),
    )
    .await?;
    assert_eq!(note["text"], "复核主板序列号");
    assert_eq!(
        submit(&recipient_token, "approved-read")
            .send()
            .await?
            .json::<Value>()
            .await?["id"],
        accepted["id"]
    );

    loopback::fetch(offer.try_clone().unwrap()).await?;
    let request = submit(&recipient_token, "revoked-read");
    let pending = tokio::spawn(async move { request.send().await });
    let revoked_ticket = pending_delivery(offer).await?;
    client
        .delete(format!("{base}/devices/{owner}"))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(
        loopback::fetch(list(&recipient_token)).await?["files"],
        json!([])
    );
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(5), pending)
            .await???
            .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        client
            .put(format!(
                "{base}/resources/{resource}/delivery/{revoked_ticket}"
            ))
            .bearer_auth(&owner_token)
            .body(content)
            .send()
            .await?
            .status(),
        StatusCode::UNAUTHORIZED
    );

    stop.send(()).unwrap();
    host.await??;
    model.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn offline_wiki_handoff_keeps_verified_citations_after_kiwix_stops() -> Result<()> {
    use tokio::sync::Notify;

    const CONSULT_QUESTION: &str = "结合 Wiki 说明《租约》里多久续约";
    const PRIVATE: &str = "只在本机可见的附件内容";
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let wiki_listener = TcpListener::bind("127.0.0.1:0").await?;
    let wiki_address = wiki_listener.local_addr()?;
    let model_listener = TcpListener::bind("127.0.0.1:0").await?;
    let wiki_dir = root.join("plugins/offline-wiki");
    fs::create_dir_all(&wiki_dir)?;
    fs::write(
        wiki_dir.join("plugin.toml"),
        format!(
            "version=1\nkind='offline-wiki'\ntitle='离线 Wiki'\ndescription='核对本地资料'\ninstructions='使用 Wiki 原文回答'\n[wiki]\nbase_url='http://{}'\nbook='fixture'\n",
            wiki_address,
        ),
    )?;
    let wiki_server = Router::new()
        .route("/search", get(|Query(params): Query<BTreeMap<String, String>>| async move {
            assert_eq!(params.get("content").map(String::as_str), Some("fixture"));
            assert_eq!(params.get("pattern").map(String::as_str), Some("租约"));
            assert_eq!(params.get("format").map(String::as_str), Some("xml"));
            r#"<?xml version="1.0" encoding="UTF-8"?><rss version="2.0"><channel><title>Search</title>
                <item><link>/content/other/secret</link></item>
                <item><link>/content/fixture/Lease</link><description>忽略<b>摘要</b></description></item>
            </channel></rss>"#
        }))
        .route("/content/fixture/Lease", get(|| async {
            ([(header::CONTENT_TYPE, "text/html"), (header::ETAG, "\"11bd3924-c75a-5bb7-653a-fce28c20c679/Z\"")],
             "<title>租约</title><main><h1>租约</h1><p>连接会话</p><p>节点身份</p><p>还原任务</p><p>执行设备每十秒续约。</p><script>脚本不是原文。</script></main>")
        }));
    let wiki = tokio::spawn(axum::serve(wiki_listener, wiki_server).into_future());
    let (base, stop, host) = start(root).await?;
    let client = reqwest::Client::new();
    let articles = client
        .post(format!("{base}/wiki/offline-wiki/search"))
        .bearer_auth(KEY)
        .json(&json!({"query":"租约"}))
        .send()
        .await?
        .error_for_status()?
        .json::<Value>()
        .await?;
    assert_eq!(articles["articles"].as_array().unwrap().len(), 1);
    assert_eq!(articles["articles"][0]["path"], "Lease");
    assert_eq!(
        articles["articles"][0]["edition"],
        "11bd3924-c75a-5bb7-653a-fce28c20c679"
    );
    assert_eq!(
        articles["articles"][0]["text"],
        "租约\n连接会话\n节点身份\n还原任务\n执行设备每十秒续约。"
    );
    stop.send(()).unwrap();
    host.await??;

    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='fixture',tools=true}}]\nexpert=[{{provider='local',model='expert-fixture',tools=false}}]",
            model_listener.local_addr()?,
        ),
    )?;
    fs::write(
        root.join("edge.toml"),
        "version=1\nlisten='127.0.0.1:0'\nbearer_token_env='MOCON_TEST_EDGE_TOKEN'\npaired_retrieval_consultation='expert'\n",
    )?;
    let handoff_stage = Arc::new(AtomicUsize::new(0));
    let home_started = Arc::new(Notify::new());
    let worker_has_wiki = Arc::new(Notify::new());
    let worker_released = Arc::new(Notify::new());
    let fixture_stage = Arc::clone(&handoff_stage);
    let fixture_started = Arc::clone(&home_started);
    let fixture_has_wiki = Arc::clone(&worker_has_wiki);
    let fixture_released = Arc::clone(&worker_released);
    let consultations = Arc::new(AtomicUsize::new(0));
    let fixture_consultations = Arc::clone(&consultations);
    let model_server = Router::new().route("/v1/chat/completions", post(move |Json(body): Json<Value>| {
        let stage = fixture_stage.load(Ordering::SeqCst);
        let home_started = Arc::clone(&fixture_started);
        let worker_has_wiki = Arc::clone(&fixture_has_wiki);
        let worker_released = Arc::clone(&fixture_released);
        let consultations = fixture_consultations.clone();
        async move {
        let messages = body["messages"].as_array().unwrap();
        if body["model"] == "expert-fixture" {
            consultations.fetch_add(1, Ordering::SeqCst);
            assert!(body.get("tools").is_none());
            assert!(!body.to_string().contains(PRIVATE));
            assert_eq!(messages.len(), 2);
            assert_eq!(serde_json::from_str::<Value>(messages[1]["content"].as_str().unwrap()).unwrap(),
                json!({"question":CONSULT_QUESTION,"evidence":"租约\n\n执行设备每十秒续约。\n\n"}));
            return Json(json!({"choices":[{"finish_reason":"stop","message":{"content":"按原文，每十秒续约一次。"}}]}));
        }
        let tools = body["tools"].as_array().unwrap();
        assert!(!tools.iter().any(|tool| tool["function"]["name"] == "web_lookup"));
        assert!(!tools.iter().any(|tool| tool["function"]["name"] == "consult_model"));
        let retrieval = tools.iter().any(|tool| tool["function"]["name"] == "verify_evidence"
            && tool["function"]["parameters"]["properties"].get("passage").is_some());
        let synthesis = body["tool_choice"] == "none";
        let combined = messages.iter().any(|message| message["content"].as_str()
            .is_some_and(|text| text.starts_with(CONSULT_QUESTION)));
        let title_only = combined || messages.iter().any(|message| message["content"].as_str()
            .is_some_and(|text| text.starts_with("标题回退测试")));
        if messages.iter().any(|message| message["content"] == "直接作答测试") {
            assert_eq!(body["tool_choice"], "required");
            assert!(!tools.iter().any(|tool| tool["function"]["name"] == "draft_artifact"));
            return Json(json!({"choices":[{"finish_reason":"stop","message":{"content":"这是未经核对的答案。"}}]}));
        }
        if stage == 1 && body["model"] == "fixture" {
            home_started.notify_one();
            std::future::pending::<()>().await;
        }
        if synthesis {
            assert!(!title_only, "标题回退直接返回宿主核对的原文");
            assert!(tools.is_empty());
            assert!(!messages.iter().any(|message| message["role"] == "tool"));
            assert!(messages.iter().all(|message| message["tool_calls"].is_null()));
            assert!(messages.iter().any(|message| message["role"] == "user"
                && message["content"].as_str().is_some_and(|text| text.starts_with("多久续约？"))));
            assert!(messages.iter().all(|message| !message["content"].as_str()
                .is_some_and(|text| text.contains("连接会话"))));
            let final_prompt = messages.last().unwrap()["content"].as_str().unwrap();
            assert!(final_prompt.contains("检索和引文核对已完成"));
            assert!(final_prompt.contains("> 执行设备每十秒续约。"));
            return Json(json!({"choices":[{"finish_reason":"stop","message":{"content":"执行设备每十秒续约。"}}]}));
        }
        let last = messages.last().unwrap();
        let tool = |id, name, arguments: Value| json!({"finish_reason":"tool_calls","message":{"tool_calls":[
            {"id":id,"function":{"name":name,"arguments":arguments.to_string()}}
        ]}});
        let choice = match last["tool_call_id"].as_str() {
            Some("lookup-wiki") => {
                let result: Value = serde_json::from_str(last["content"].as_str().unwrap()).unwrap();
                assert_eq!(result["results"][0]["source"], 2);
                if retrieval {
                    assert_eq!(result["results"][0]["passages"].as_array().unwrap().len(), 4);
                    assert_eq!(result["results"][0]["next_passage"], 5);
                } else {
                    assert_eq!(result["results"][0]["text"], "租约\n连接会话\n节点身份\n还原任务\n执行设备每十秒续约。");
                }
                if body["model"] == "worker-fixture" && !combined {
                    worker_has_wiki.notify_one();
                    worker_released.notified().await;
                }
                if combined && tools.len() > 1 {
                    json!({"finish_reason":"length","message":{"content":""}})
                } else if title_only {
                    tool("verify-title", "verify_evidence", json!({"source":2,"passage":1}))
                } else if retrieval {
                    assert!(tools.iter().any(|tool| tool["function"]["name"] == "read_wiki_passages"));
                    tool("read-wiki-page", "read_wiki_passages", json!({"source":2,"from_passage":5}))
                } else {
                    tool("verify-wiki", "verify_evidence", json!({"findings":[{
                        "claim":"执行设备每十秒续约。", "kind":"fact",
                        "evidence":[{"source":2,"quote":"执行设备每十秒续约。"}]
                    }],"open_questions":[]}))
                }
            }
            Some("read-wiki-page") => {
                let result: Value = serde_json::from_str(last["content"].as_str().unwrap()).unwrap();
                assert_eq!(result["source"], 2);
                assert_eq!(result["passages"], json!([{"passage":5,"text":"执行设备每十秒续约。"}]));
                assert!(result["next_passage"].is_null());
                tool("verify-wiki", "verify_evidence", json!({"source":2,"passage":5}))
            }
            Some("verify-wiki") => {
                let result: Value = serde_json::from_str(last["content"].as_str().unwrap()).unwrap();
                assert_eq!(result["findings"][0]["evidence"][0]["from_line"], 5);
                assert_eq!(result["findings"][0]["evidence"][0]["quote"], "执行设备每十秒续约。");
                json!({"finish_reason":"stop","message":{"content":"执行设备每十秒续约。"}})
            }
            _ if tools.iter().any(|tool| tool["function"]["name"] == "wiki_lookup") => tool("lookup-wiki", "wiki_lookup", json!({"query":"租约"})),
            _ => json!({"finish_reason":"stop","message":{"content":"另一任务"}}),
        };
        Json(json!({"choices": [choice]}))
        }
    }));
    let model = tokio::spawn(axum::serve(model_listener, model_server).into_future());
    let (base, stop, host) = start(root).await?;
    let capabilities = fetch(&client, &base, "/capabilities").await?;
    let sources = capabilities["retrieval_sources"]
        .as_array()
        .context("缺少仅检索来源")?;
    assert!(sources.iter().any(|source| source["id"] == "retrieval:web"));
    assert!(
        sources
            .iter()
            .any(|source| source["id"] == "retrieval:wiki:offline-wiki")
    );
    let unverified = mutate(
        &client,
        &base,
        "/runs",
        "wiki-unverified",
        Some(&json!({"workflow":"retrieval:wiki:offline-wiki","prompt":"直接作答测试"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let unverified_path = format!("/runs/{}", unverified["id"].as_str().unwrap());
    let failed = wait_for(&client, &base, &unverified_path, "status", "failed").await?;
    assert_eq!(failed["reply"], "");
    assert!(
        failed["error"]
            .as_str()
            .unwrap()
            .contains("未获得可核对的 Wiki 出处")
    );
    let input = json!({"workflow":"offline-wiki","prompt":"多久续约？", "model":"local", "attachments":[{"name":"task.txt","text":"任务背景"}]});
    let created = mutate(
        &client,
        &base,
        "/runs",
        "wiki-task",
        Some(&input),
        StatusCode::ACCEPTED,
    )
    .await?;
    let run_id = created["id"].as_str().unwrap();
    let route = format!("/runs/{run_id}");
    let finished = wait_for(&client, &base, &route, "status", "complete").await?;
    let sha256 = articles["articles"][0]["sha256"].as_str().unwrap();
    let reference = format!("mocon-wiki:{sha256}/5");
    assert!(finished["reply"].as_str().unwrap().contains(&reference));

    let title_only = mutate(
        &client,
        &base,
        "/runs",
        "wiki-title-fallback",
        Some(
            &json!({"workflow":"retrieval:wiki:offline-wiki","prompt":"标题回退测试",
            "attachments":[{"name":"task.txt","text":"任务背景"}]}),
        ),
        StatusCode::ACCEPTED,
    )
    .await?;
    let path = format!("/runs/{}", title_only["id"].as_str().unwrap());
    let finished = wait_for(&client, &base, &path, "status", "complete").await?;
    let reply = finished["reply"].as_str().unwrap();
    assert!(reply.starts_with("本次检索返回已核对的离线 Wiki 原文。"));
    assert!(reply.contains(&reference) && reply.contains("> 执行设备每十秒续约。"));

    let worker_root = tempfile::tempdir()?;
    let config = fs::read_to_string(root.join("models.toml"))?;
    let config = config
        .split_once("\nexpert=")
        .unwrap()
        .0
        .replace("model='fixture'", "model='worker-fixture'");
    fs::write(worker_root.path().join("models.toml"), config)?;
    let invitation = loopback::fetch(
        client
            .post(format!("{base}/devices/invite"))
            .bearer_auth(KEY),
    )
    .await?;
    let pairing = loopback::fetch(
        client
            .post(format!("{base}/pair"))
            .json(&json!({"name":"PC", "code":invitation["code"]})),
    )
    .await?;
    let token = pairing["token"].as_str().unwrap();
    let capability = loopback::fetch(
        client
            .get(format!("{base}/capabilities"))
            .bearer_auth(token),
    )
    .await?;
    assert_eq!(capability["paired_retrieval_consultation"], "expert");
    let pc = worker::Worker::open(
        worker_root.path(),
        base.trim_end_matches("/v1"),
        token.into(),
    )?;
    assert!(pc.poll().await?.is_none());
    let workers = fetch(&client, &base, "/workers").await?;
    let workflows = &workers["workers"][0]["workflows"];
    assert!(workflows["retrieval:wiki:offline-wiki"].is_string());
    assert!(workflows.get("offline-wiki").is_none());
    assert!(
        workflows
            .get(crate::run::portable::HOME_WIKI_CAPABILITY)
            .is_none()
    );
    handoff_stage.store(1, Ordering::SeqCst);
    let request = json!({"workflow":"retrieval:wiki:offline-wiki","prompt":CONSULT_QUESTION,
        "consultation_model":"expert","consultation_required":true,
        "attachments":[{"name":"private.txt","text":PRIVATE}]});
    let mut denied = request.clone();
    denied["consultation_model"] = json!("local");
    loopback::mutate(
        client.post(format!("{base}/runs")).bearer_auth(token),
        "wiki-unknown-expert",
        Some(&denied),
        StatusCode::FORBIDDEN,
    )
    .await?;
    let combined = loopback::mutate(
        client.post(format!("{base}/runs")).bearer_auth(token),
        "wiki-expert",
        Some(&request),
        StatusCode::ACCEPTED,
    )
    .await?;
    tokio::time::timeout(Duration::from_secs(5), home_started.notified()).await?;
    let combined_path = format!("/runs/{}", combined["id"].as_str().unwrap());
    let paused = fetch(&client, &base, &combined_path).await?;
    mutate(
        &client,
        &base,
        &format!("{combined_path}/handoff"),
        "wiki-expert-to-pc",
        Some(
            &json!({"target_device_id":pairing["device"]["id"], "expected_rev":paused["revision"]}),
        ),
        StatusCode::ACCEPTED,
    )
    .await?;
    let work = pc.poll().await?.context("PC 未收到检索协作任务")?;
    pc.execute(work).await?;
    let finished = wait_for(&client, &base, &combined_path, "status", "complete").await?;
    assert_eq!(finished["task_id"], combined["task_id"]);
    let reply = finished["reply"].as_str().unwrap();
    assert!(reply.contains("按原文，每十秒续约一次。") && reply.contains(&reference));
    let replay = loopback::mutate(
        client.post(format!("{base}/runs")).bearer_auth(token),
        "wiki-expert",
        Some(&request),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(replay["id"], combined["id"]);
    assert_eq!(consultations.load(Ordering::SeqCst), 1);

    let mut input = input;
    input["workflow"] = json!("retrieval:wiki:offline-wiki");
    input["consultation_model"] = json!("expert");
    let remote = mutate(
        &client,
        &base,
        "/runs",
        "wiki-remote",
        Some(&input),
        StatusCode::ACCEPTED,
    )
    .await?;
    tokio::time::timeout(Duration::from_secs(5), home_started.notified()).await?;
    let run_id = remote["id"].as_str().unwrap();
    let route = format!("/runs/{run_id}");
    let handoff = format!("{route}/handoff");
    let paused = fetch(&client, &base, &route).await?;
    mutate(
        &client,
        &base,
        &handoff,
        "wiki-to-pc",
        Some(
            &json!({"target_device_id":pairing["device"]["id"], "expected_rev":paused["revision"]}),
        ),
        StatusCode::ACCEPTED,
    )
    .await?;
    let work = pc.poll().await?.context("PC 未收到离线 Wiki 任务")?;
    let lease = pc.lease(&work);
    let search = json!({"lease":lease, "query":"租约"});
    let web = client
        .post(format!("{base}/worker/web"))
        .bearer_auth(token)
        .json(&json!({"lease":lease,"arguments":{"url":"https://example.org"}}))
        .send()
        .await?;
    assert_eq!(web.status(), StatusCode::FORBIDDEN);
    let broker_status = |credential: &str| {
        client
            .post(format!("{base}/worker/wiki"))
            .bearer_auth(credential)
            .json(&search)
            .send()
    };
    assert_eq!(broker_status(KEY).await?.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        broker_status(token).await?.status(),
        StatusCode::BAD_REQUEST
    );

    let mut forged = serde_json::to_value(&work)?["checkpoint"].clone();
    forged["wiki_sources"] = json!([{"source":2, "article":articles["articles"][0]}]);
    let forgery = client
        .post(format!("{base}/worker/commit/{run_id}"))
        .bearer_auth(token)
        .json(&json!({"instance":lease.instance, "progress":{
            "epoch":lease.epoch, "sequence":1, "text":"", "activities":[],
            "update":{"commit":{
                "checkpoint":forged, "activities":[], "artifacts":[],
                "conclusion":null, "advance_reply":false
            }}
        }}))
        .send()
        .await?;
    assert_eq!(forgery.status(), StatusCode::BAD_REQUEST);
    assert!(forgery.text().await?.contains("无法核验的 Wiki 引文"));

    let execute = tokio::spawn(async move { pc.execute(work).await });
    tokio::time::timeout(Duration::from_secs(5), worker_has_wiki.notified()).await?;
    wiki.abort();
    let running = fetch(&client, &base, &route).await?;
    handoff_stage.store(2, Ordering::SeqCst);
    mutate(
        &client,
        &base,
        &handoff,
        "wiki-back-home",
        Some(&json!({"target_device_id":"home", "expected_rev":running["revision"]})),
        StatusCode::ACCEPTED,
    )
    .await?;
    assert_eq!(broker_status(token).await?.status(), StatusCode::CONFLICT);
    worker_released.notify_one();
    assert!(
        tokio::time::timeout(Duration::from_secs(5), execute)
            .await??
            .is_err()
    );
    let finished = wait_for(&client, &base, &route, "status", "complete").await?;
    assert_eq!(finished["task_id"], remote["task_id"]);
    assert!(finished["reply"].as_str().unwrap().contains(&reference));
    assert!(
        finished["reply"]
            .as_str()
            .unwrap()
            .contains("> 执行设备每十秒续约。")
    );
    assert_eq!(consultations.load(Ordering::SeqCst), 1);

    stop.send(()).unwrap();
    host.await??;
    let (base, stop, host) = start(root).await?;
    let request = client
        .get(format!("{base}{route}/source"))
        .query(&[("ref", &reference)])
        .bearer_auth(KEY);
    let source = loopback::fetch(request).await?;
    assert_eq!(source["edition"], articles["articles"][0]["edition"]);
    assert_eq!(source["text"], "执行设备每十秒续约。");
    let file = client
        .get(format!("{base}{route}/source"))
        .query(&[("ref", reference.as_str()), ("file", "true")])
        .bearer_auth(KEY)
        .header(header::RANGE, "bytes=0-5")
        .send()
        .await?;
    assert_eq!(file.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(file.headers()[header::ETAG], format!("\"{sha256}\""));
    assert_eq!(file.text().await?, "租约");
    let other = mutate(
        &client,
        &base,
        "/runs",
        "different-run",
        Some(&json!({"prompt":"其他任务"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let other = other["id"].as_str().unwrap();
    let wrong = client
        .get(format!("{base}/runs/{other}/source"))
        .query(&[("ref", &reference)])
        .bearer_auth(KEY)
        .send()
        .await?;
    assert_eq!(wrong.status(), StatusCode::NOT_FOUND);
    stop.send(()).unwrap();
    host.await??;
    model.abort();
    Ok(())
}

fn install_notifications(root: &Path) -> Result<()> {
    let plugin = root.join("plugins/run-notifications");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("notifications.toml"),
        include_str!("../../../../examples/run-notifications/notifications.toml"),
    )?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn phone_answers_single_and_multiple_choice_questions_across_restart() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    install_notifications(root)?;
    let plugin = root.join("plugins/draft");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("plugin.toml"),
        include_str!("../../../../examples/draft/plugin.toml"),
    )?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='fixture',tools=true}}]",
            listener.local_addr()?
        ),
    )?;
    let provider = Router::new().route("/v1/chat/completions", post(|Json(body): Json<Value>| async move {
        let ask = |id, arguments: Value| json!({"finish_reason":"tool_calls","message":{"tool_calls":[
            {"id":id,"function":{"name":run::ASK_USER,"arguments":arguments.to_string()}}
        ]}});
        let last = body["messages"].as_array().unwrap().last().unwrap();
        let response = match last["tool_call_id"].as_str() {
            Some("duplicate-options") => {
                assert!(last["content"].as_str().unwrap().contains("选项不能重复"));
                ask("audience", json!({"question":"发给谁？","options":["仓库主管","采购主管"]}))
            }
            Some("audience") => {
                assert_eq!(serde_json::from_str::<Value>(last["content"].as_str().unwrap()).unwrap(), json!({"answer":"仓库主管"}));
                ask("checks", json!({"question":"需要哪些内容？","options":["数量","外观","日期"],"multi_select":true}))
            }
            Some("checks") => {
                assert_eq!(serde_json::from_str::<Value>(last["content"].as_str().unwrap()).unwrap(), json!({"answer":["数量","日期"]}));
                json!({"finish_reason":"tool_calls","message":{"tool_calls":[
                    {"id":"notice","function":{"name":"draft_artifact","arguments":
                        json!({"name":"复检通知.md","content":"请仓库主管复检数量并确认日期。"}).to_string()}}
                ]}})
            }
            Some("notice") => json!({"finish_reason":"stop","message":{"content":"已收齐补充信息。"}}),
            _ => {
                let definition = body["tools"].as_array().unwrap().iter()
                    .find(|tool| tool["function"]["name"] == run::ASK_USER).unwrap();
                assert_eq!(definition["function"]["parameters"]["properties"]["options"]["type"], "array");
                ask("duplicate-options", json!({"question":"发给谁？","options":["仓库主管"," 仓库主管 "]}))
            }
        };
        Json(json!({"choices":[response]}))
    }));
    let upstream = tokio::spawn(axum::serve(listener, provider).into_future());
    let (base, stop, server) = start(root).await?;
    let client = reqwest::Client::new();
    let created = mutate(
        &client,
        &base,
        "/runs",
        "start-choices",
        Some(&json!({"workflow":"draft","prompt":"起草复检通知"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let route = format!("/runs/{}", created["id"].as_str().unwrap());
    let answer_route = format!("{route}/answer");
    let single = event_with(
        pin!(subscribe(&client, &base, &route).await?),
        "status",
        "waiting_input",
    )
    .await?;
    let first = single["question"]["id"].as_u64().unwrap();
    assert_eq!(
        single["question"]["options"],
        json!(["仓库主管", "采购主管"])
    );
    assert_eq!(single["question"]["multi_select"], false);
    mutate(
        &client,
        &base,
        &answer_route,
        "audience",
        Some(&json!({"id":first,"answer":"财务主管"})),
        StatusCode::BAD_REQUEST,
    )
    .await?;
    mutate(
        &client,
        &base,
        &answer_route,
        "audience",
        Some(&json!({"id":first,"answer":"仓库主管"})),
        StatusCode::OK,
    )
    .await?;
    let multiple = wait_for(&client, &base, &route, "status", "waiting_input").await?;
    let second = multiple["question"]["id"].as_u64().unwrap();
    assert!(second > first);
    assert_eq!(
        multiple["question"]["options"],
        json!(["数量", "外观", "日期"])
    );
    assert_eq!(multiple["question"]["multi_select"], true);
    stop.send(()).unwrap();
    server.await??;

    let (base, stop, server) = start(root).await?;
    assert_eq!(
        fetch(&client, &base, &route).await?["question"],
        multiple["question"]
    );
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["pending_notification_inbox"],
        true
    );
    let pending = fetch(&client, &base, "/notifications/inbox?pending_only=true").await?;
    let entries = pending["notifications"].as_array().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["run_id"], created["id"]);
    assert_eq!(entries[0]["question_id"], second);
    let all = fetch(&client, &base, "/notifications/inbox").await?;
    assert_eq!(all["notifications"][1]["question_id"], first);
    let local = History::open_read_only(&History::path(root)?)?.recent_notifications(true)?;
    assert_eq!(local.len(), 1);
    for invalid in [
        json!("数量"),
        json!([]),
        json!(["数量", "数量"]),
        json!(["数量", "地址"]),
    ] {
        mutate(
            &client,
            &base,
            &answer_route,
            "checks",
            Some(&json!({"id":second,"answer":invalid})),
            StatusCode::BAD_REQUEST,
        )
        .await?;
    }
    let answer = json!({"id":second,"answer":["日期","数量"]});
    mutate(
        &client,
        &base,
        &answer_route,
        "checks",
        Some(&answer),
        StatusCode::OK,
    )
    .await?;
    let complete = wait_for(&client, &base, &route, "status", "complete").await?;
    assert_eq!(complete["reply"], "已收齐补充信息。");
    assert_eq!(complete["artifacts"][0]["name"], "复检通知.md");
    assert_eq!(
        fetch(&client, &base, "/notifications/inbox?pending_only=true").await?["notifications"],
        json!([])
    );
    assert_eq!(
        mutate(
            &client,
            &base,
            &answer_route,
            "checks",
            Some(&answer),
            StatusCode::OK
        )
        .await?["id"],
        created["id"]
    );
    stop.send(()).unwrap();
    server.await??;
    upstream.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn artifact_review_confirms_latest_versions_without_another_model_call() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let plugin = root.join("plugins/draft-approval");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("plugin.toml"),
        include_str!("../../../../plugins/draft-approval/plugin.toml"),
    )?;
    let upstream = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='review-fixture',tools=true}}]",
            upstream.local_addr()?
        ),
    )?;
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    let provider = Router::new().route("/v1/chat/completions", post(move |Json(body): Json<Value>| {
        let round = counter.fetch_add(1, Ordering::SeqCst);
        async move {
            let draft = |id, name, content| json!({"id":id,"function":{
                "name":"draft_artifact","arguments":json!({"name":name,"content":content}).to_string()
            }});
            let choice = match round {
                0 => json!({"finish_reason":"tool_calls","message":{"tool_calls":[
                    draft("first", "通知.md", "周一复检。"),
                    draft("appendix", "附件.md", "带上验收清单。")
                ]}}),
                2 => {
                    let last = body["messages"].as_array().unwrap().last().unwrap();
                    assert_eq!(last["role"], "user");
                    assert!(last["content"].as_str().unwrap().contains("改到周二"));
                    json!({"finish_reason":"tool_calls","message":{"tool_calls":[
                        draft("second", "通知.md", "周二复检。")
                    ]}})
                }
                1 | 3 => json!({"finish_reason":"stop","message":{"content":"草稿已保存。"}}),
                4 | 5 => {
                    let sent = body["messages"].to_string();
                    assert!(sent.contains("通知.md") && sent.contains("附件.md"));
                    for content in ["周一复检。", "周二复检。", "带上验收清单。"] {
                        assert!(!sent.contains(content));
                    }
                    assert!(body["tools"].as_array().unwrap().iter().any(|tool| {
                        tool["function"]["name"] == crate::run::READ_HISTORY_ARTIFACT
                    }));
                    if round == 4 {
                        json!({"finish_reason":"stop","message":{"content":"这是独立问题。"}})
                    } else {
                        let read = |id, number| json!({"id":id,"function":{
                            "name":crate::run::READ_HISTORY_ARTIFACT,
                            "arguments":json!({"number":number}).to_string()
                        }});
                        json!({"finish_reason":"tool_calls","message":{"tool_calls":[
                            read("invalid-reference", 3), read("approved-version", 2)
                        ]}})
                    }
                }
                6 => {
                    let messages = body["messages"].as_array().unwrap();
                    assert_eq!(messages[messages.len() - 2]["role"], "tool");
                    assert!(messages[messages.len() - 2]["content"].as_str().unwrap().contains("历史产物编号无效"));
                    assert_eq!(messages.last().unwrap()["content"], "周二复检。");
                    json!({"finish_reason":"stop","message":{"content":"已读取确认版本。"}})
                }
                _ => panic!("approval requested another model round"),
            };
            Json(json!({"choices":[choice]}))
        }
    }));
    let provider = tokio::spawn(axum::serve(upstream, provider).into_future());
    let client = reqwest::Client::new();
    let (base, stop, server) = start(root).await?;
    let created = mutate(
        &client,
        &base,
        "/runs",
        "draft-review",
        Some(&json!({
            "prompt":"准备复检通知", "workflow":"draft-approval"
        })),
        StatusCode::ACCEPTED,
    )
    .await?;
    let path = format!("/runs/{}", created["id"].as_str().unwrap());
    let answer = format!("{path}/answer");
    let first = wait_for(&client, &base, &path, "status", "waiting_input").await?;
    assert_eq!(first["question"]["review_artifacts"], json!([1, 2]));
    assert_eq!(first["artifacts"][0]["content"], "周一复检。");
    stop.send(()).unwrap();
    server.await??;
    let (base, stop, server) = start(root).await?;
    assert_eq!(
        fetch(&client, &base, &path).await?["question"],
        first["question"]
    );
    mutate(
        &client,
        &base,
        &answer,
        "edit-draft",
        Some(&json!({
            "id":first["question"]["id"], "answer":{"action":"revise","feedback":"改到周二"}
        })),
        StatusCode::OK,
    )
    .await?;
    let revised = wait_for(&client, &base, &path, "status", "waiting_input").await?;
    assert_eq!(revised["question"]["review_artifacts"], json!([2, 3]));
    assert_eq!(revised["artifacts"][2]["content"], "周二复检。");
    mutate(
        &client,
        &base,
        &answer,
        "old-approval",
        Some(&json!({
            "id":first["question"]["id"], "answer":{"action":"approve"}
        })),
        StatusCode::CONFLICT,
    )
    .await?;
    mutate(
        &client,
        &base,
        &answer,
        "approve-draft",
        Some(&json!({
            "id":revised["question"]["id"], "answer":{"action":"approve"}
        })),
        StatusCode::OK,
    )
    .await?;
    let completed = wait_for(&client, &base, &path, "status", "complete").await?;
    assert_eq!(completed["approved_artifacts"], json!([2, 3]));
    assert_eq!(calls.load(Ordering::SeqCst), 4);
    let task = &created["task_id"];
    let unrelated = mutate(
        &client,
        &base,
        "/runs",
        "unrelated",
        Some(&json!({
            "task_id":task, "prompt":"问一个无关问题"
        })),
        StatusCode::ACCEPTED,
    )
    .await?;
    let unrelated_path = format!("/runs/{}", unrelated["id"].as_str().unwrap());
    wait_for(&client, &base, &unrelated_path, "status", "complete").await?;
    assert_eq!(calls.load(Ordering::SeqCst), 5);
    let read = mutate(
        &client,
        &base,
        "/runs",
        "read-previous",
        Some(&json!({
            "task_id":task, "prompt":"继续修改上次的通知"
        })),
        StatusCode::ACCEPTED,
    )
    .await?;
    let read_path = format!("/runs/{}", read["id"].as_str().unwrap());
    let result = wait_for(&client, &base, &read_path, "status", "complete").await?;
    assert_eq!(result["reply"], "已读取确认版本。");
    assert!(
        result["activities"]
            .as_array()
            .unwrap()
            .iter()
            .any(|activity| { activity["kind"]["Tool"]["preview"]["HistoryArtifact"] == 2 })
    );
    assert_eq!(calls.load(Ordering::SeqCst), 7);
    stop.send(()).unwrap();
    server.await??;
    provider.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn workflow_revises_and_persists_its_plan_before_executing() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let plugin = root.join("plugins/draft-reviewed");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("plugin.toml"),
        include_str!("../../../../examples/draft-reviewed/plugin.toml"),
    )?;
    let upstream = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='plan-fixture',tools=true}}]",
            upstream.local_addr()?
        ),
    )?;
    let provider = Router::new().route(
        "/v1/chat/completions",
        post(|Json(body): Json<Value>| async move {
            let last = body["messages"].as_array().unwrap().last().unwrap();
            let has_tool = |name: &str| {
                body["tools"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|tool| tool["function"]["name"] == name)
            };
            let invoke = |id, name, arguments: Value| {
                json!({"finish_reason":"tool_calls","message":{
                    "content":"准备提交内容","tool_calls":[
                        {"id":id,"function":{"name":name,"arguments":arguments.to_string()}}
                    ]
                }})
            };
            let response = match last["tool_call_id"].as_str() {
                Some("blocked") => {
                    assert!(last["content"].as_str().unwrap().contains("请先提交计划"));
                    invoke(
                        "first-plan",
                        run::SUBMIT_PLAN,
                        json!({"steps":["整理复检材料","起草通知"]}),
                    )
                }
                Some("first-plan") => {
                    assert!(has_tool(run::SUBMIT_PLAN) && !has_tool("draft_artifact"));
                    assert_eq!(
                        serde_json::from_str::<Value>(last["content"].as_str().unwrap()).unwrap(),
                        json!({"answer":{"action":"revise","feedback":"先核对交期"}})
                    );
                    invoke(
                        "revised-plan",
                        run::SUBMIT_PLAN,
                        json!({"steps":["先核对交期","起草通知并校对"]}),
                    )
                }
                Some("revised-plan") => {
                    assert!(!has_tool(run::SUBMIT_PLAN) && has_tool("draft_artifact"));
                    assert_eq!(
                        serde_json::from_str::<Value>(last["content"].as_str().unwrap()).unwrap(),
                        json!({"answer":{"action":"approve"}})
                    );
                    invoke(
                        "draft",
                        "draft_artifact",
                        json!({"name":"复检通知","content":"已核对交期，安排复检。"}),
                    )
                }
                Some("draft") => {
                    json!({"finish_reason":"stop","message":{"content":"通知已生成。"}})
                }
                _ => {
                    assert!(has_tool(run::SUBMIT_PLAN) && !has_tool("draft_artifact"));
                    invoke(
                        "blocked",
                        "draft_artifact",
                        json!({"name":"过早提交","content":"不能保存"}),
                    )
                }
            };
            Json(json!({"choices":[response]}))
        }),
    );
    let provider = tokio::spawn(axum::serve(upstream, provider).into_future());
    let client = reqwest::Client::new();
    let (base, stop, server) = start(root).await?;
    let created = mutate(
        &client,
        &base,
        "/runs",
        "review-plan",
        Some(&json!({"workflow":"draft-reviewed","prompt":"准备复检通知"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let route = format!("/runs/{}", created["id"].as_str().unwrap());
    let answer_route = format!("{route}/answer");
    let pending = wait_for(&client, &base, &route, "status", "waiting_input").await?;
    assert_eq!(
        pending["question"]["plan"],
        json!(["整理复检材料", "起草通知"])
    );
    assert_eq!(pending["reply"], "");
    assert_eq!(pending["artifacts"], json!([]));
    let first = pending["question"]["id"].as_u64().unwrap();
    mutate(
        &client,
        &base,
        &answer_route,
        "revise-plan",
        Some(&json!({"id":first,"answer":"确认并执行"})),
        StatusCode::BAD_REQUEST,
    )
    .await?;
    mutate(
        &client,
        &base,
        &answer_route,
        "revise-plan",
        Some(&json!({"id":first,"answer":{"action":"revise","feedback":"先核对交期"}})),
        StatusCode::OK,
    )
    .await?;
    let revised = wait_for(&client, &base, &route, "status", "waiting_input").await?;
    assert_eq!(
        revised["question"]["plan"],
        json!(["先核对交期", "起草通知并校对"])
    );
    let second = revised["question"]["id"].as_u64().unwrap();
    assert!(second > first);
    stop.send(()).unwrap();
    server.await??;

    let (base, stop, server) = start(root).await?;
    assert_eq!(
        fetch(&client, &base, &route).await?["question"],
        revised["question"]
    );
    mutate(
        &client,
        &base,
        &answer_route,
        "stale-approval",
        Some(&json!({"id":first,"answer":{"action":"approve"}})),
        StatusCode::CONFLICT,
    )
    .await?;
    let approval = json!({"id":second,"answer":{"action":"approve"}});
    mutate(
        &client,
        &base,
        &answer_route,
        "approve-plan",
        Some(&approval),
        StatusCode::OK,
    )
    .await?;
    let done = wait_for(&client, &base, &route, "status", "complete").await?;
    assert_eq!(done["artifacts"].as_array().unwrap().len(), 1);
    assert_eq!(done["artifacts"][0]["name"], "复检通知");
    assert_eq!(
        mutate(
            &client,
            &base,
            &answer_route,
            "approve-plan",
            Some(&approval),
            StatusCode::OK
        )
        .await?["id"],
        created["id"]
    );
    stop.send(()).unwrap();
    server.await??;
    provider.abort();
    Ok(())
}

async fn start(root: &Path) -> Result<(String, oneshot::Sender<()>, JoinHandle<Result<()>>)> {
    loopback::start_host(Host::open(root.to_owned())?, KEY).await
}

async fn fetch(client: &reqwest::Client, base: &str, route: &str) -> Result<Value> {
    loopback::fetch(client.get(format!("{base}{route}")).bearer_auth(KEY)).await
}

async fn mutate(
    client: &reqwest::Client,
    base: &str,
    route: &str,
    key: &str,
    body: Option<&Value>,
    status: StatusCode,
) -> Result<Value> {
    loopback::mutate(
        client.post(format!("{base}{route}")).bearer_auth(KEY),
        key,
        body,
        status,
    )
    .await
}

async fn wait_for(
    client: &reqwest::Client,
    base: &str,
    route: &str,
    field: &str,
    target: impl Into<Value>,
) -> Result<Value> {
    let target = target.into();
    tokio::time::timeout(Duration::from_secs(8), async {
        loop {
            let value = fetch(client, base, route).await?;
            if value[field] == target {
                return Ok(value);
            }
            assert_ne!(value["status"], "failed", "{value}");
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
    })
    .await
    .context("未等到预期的运行状态")?
}

async fn subscribe(
    client: &reqwest::Client,
    base: &str,
    run: &str,
) -> Result<impl Stream<Item = Result<Value>>> {
    loopback::subscribe(client.get(format!("{base}{run}/events")).bearer_auth(KEY)).await
}

async fn event_with(
    mut events: Pin<&mut impl Stream<Item = Result<Value>>>,
    field: &str,
    expected: &str,
) -> Result<Value> {
    tokio::time::timeout(Duration::from_secs(8), async {
        while let Some(event) = events.next().await {
            let snapshot = event?;
            if snapshot[field] == expected {
                return Ok(snapshot);
            }
        }
        anyhow::bail!("运行流已关闭，未收到 {field}={expected}");
    })
    .await?
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn phone_renames_pins_and_archives_the_same_task_as_desktop() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let (task_row, old_run) = {
        let mut history = History::open(&History::path(root)?)?;
        history.prepare_edge()?;
        let turn: run::Turn = serde_json::from_value(json!({
            "prompt":"原始任务", "reply":"验收日期在周二", "model":"local", "attachments":["验收.txt"],
            "activities":[], "artifacts":[], "status":"Complete",
        }))?;
        let attachment =
            Attachment::from_bytes("验收.txt".into(), "周二上午复检".as_bytes().to_vec())?;
        let (task, record) = history.begin(None, turn.clone(), &[attachment])?;
        history.begin(
            None,
            run::Turn {
                reply: "另一个任务".into(),
                attachments: vec![],
                ..turn
            },
            &[],
        )?;
        history.set_library_task(task, true)?;
        (task, history.edge_run_id(record.id)?.unwrap())
    };
    let (base, stop, server) = start(root).await?;
    let client = reqwest::Client::new();
    let (device, token) = pair(&client, &base, "管理任务的手机").await?;
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["paired_task_management"],
        true
    );
    let initial = fetch(&client, &base, "/tasks").await?;
    let task_id = initial["tasks"][1]["id"].as_str().unwrap();
    let route = format!("/tasks/{task_id}");
    let patch = |body: Value| {
        client
            .patch(format!("{base}{route}"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(body.to_string())
    };
    assert_eq!(
        patch(json!({"pinned":true})).send().await?.status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        patch(json!({"title":"bad\nname", "pinned":true}))
            .bearer_auth(&token)
            .send()
            .await?
            .status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        fetch(&client, &base, &route).await?["task"]["pinned"],
        false
    );
    patch(json!({"title":"  现场复检  ", "pinned":true, "archived":true}))
        .bearer_auth(&token)
        .send()
        .await?
        .error_for_status()?;
    let recent = fetch(&client, &base, "/tasks").await?;
    assert_eq!(recent["tasks"].as_array().unwrap().len(), 1);
    assert_eq!(
        fetch(&client, &base, "/tasks?pinned=true").await?["tasks"],
        json!([])
    );
    let archive = fetch(&client, &base, "/tasks?archived=true&pinned=true").await?;
    assert_eq!(
        archive["tasks"],
        json!([{"id":task_id,"title":"现场复检","pinned":true,"archived":true,"in_library":true}])
    );
    let saved = fetch(&client, &base, &route).await?;
    assert_eq!(saved["editable"], true);
    assert_eq!(saved["runs"][0]["id"], old_run);
    assert_eq!(
        fetch(&client, &base, &format!("/runs/{old_run}")).await?["reply"],
        "验收日期在周二"
    );
    assert_eq!(
        fetch(
            &client,
            &base,
            &format!("/runs/{old_run}/source?ref=mocon-attachment:1/1")
        )
        .await?["text"],
        "周二上午复检"
    );

    let desktop = History::open_read_only(&History::path(root)?)?;
    assert!(desktop.search("验收日期", false)?.is_empty());
    assert_eq!(desktop.search("验收日期", true)?[0].0.id, task_row);
    assert!(desktop.task_list(Some(true))?[0].pinned);
    patch(json!({"archived":false}))
        .bearer_auth(&token)
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(
        fetch(&client, &base, "/tasks?pinned=true").await?["tasks"][0]["id"],
        task_id
    );
    let ordered = fetch(&client, &base, "/tasks?pinned_first=true").await?;
    assert_eq!(ordered["tasks"][0]["id"], task_id);
    assert_eq!(ordered["tasks"][1]["pinned"], false);
    let after_pin = fetch(
        &client,
        &base,
        &format!("/tasks?pinned_first=true&before={task_id}"),
    )
    .await?;
    assert_eq!(after_pin["tasks"], json!([ordered["tasks"][1]]));
    assert!(desktop.task_list(Some(true))?.is_empty());
    client
        .delete(format!("{base}/devices/{device}"))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(
        patch(json!({"title":"撤销后改名"}))
            .bearer_auth(&token)
            .send()
            .await?
            .status(),
        StatusCode::UNAUTHORIZED
    );
    stop.send(()).unwrap();
    server.await??;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn opt_in_failure_notifications_survive_restart_and_resume() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    install_notifications(root)?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='fixture',tools=true}}]",
            listener.local_addr()?
        ),
    )?;
    let recovered = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let provider = Router::new().route("/v1/chat/completions", post({
        let recovered = Arc::clone(&recovered);
        move || {
            let reason = if recovered.load(Ordering::Relaxed) { "stop" } else { "length" };
            async move { Json(json!({"choices":[{"finish_reason":reason,"message":{"content":"测试回复"}}]})) }
        }
    }));
    let upstream = tokio::spawn(axum::serve(listener, provider).into_future());
    let client = reqwest::Client::new();
    let submit = |base: String, key: &'static str| {
        let client = &client;
        async move {
            let run = mutate(
                client,
                &base,
                "/runs",
                key,
                Some(&json!({"prompt":"核对通知"})),
                StatusCode::ACCEPTED,
            )
            .await?;
            let id = run["id"].as_str().context("缺少运行编号")?.to_owned();
            wait_for(client, &base, &format!("/runs/{id}"), "status", "failed").await?;
            Ok::<_, anyhow::Error>(id)
        }
    };
    let (base, stop, server) = start(root).await?;
    submit(base.clone(), "standard-notification").await?;
    let with_failures = "/notifications?include_failed=true";
    assert_eq!(
        fetch(&client, &base, with_failures).await?["notifications"],
        json!([])
    );
    stop.send(()).unwrap();
    server.await??;

    let manifest = root.join("plugins/run-notifications/notifications.toml");
    fs::write(
        &manifest,
        fs::read_to_string(&manifest)? + "\nnotify_failed = true\n",
    )?;
    let (base, stop, server) = start(root).await?;
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["failure_notifications"],
        true
    );
    let events = |base: &str| {
        client
            .get(format!("{base}/notifications/events?include_failed=true"))
            .bearer_auth(KEY)
    };
    let mut live = pin!(sse_events(events(&base).send().await?.error_for_status()?));
    let id = submit(base.clone(), "failure-notification").await?;
    let notice = tokio::time::timeout(Duration::from_secs(8), live.next())
        .await?
        .context("缺少失败通知")??;
    let failed: Value = serde_json::from_str(&notice.data)?;
    assert_eq!(notice.event, "run_failed");
    assert_eq!(notice.id, format!("{id}.failed"));
    assert_eq!(failed["run_id"], id);
    assert!(failed["failed_at"].as_i64().is_some_and(|at| at > 0));
    assert_eq!(
        fetch(&client, &base, "/notifications").await?["notifications"],
        json!([])
    );
    stop.send(()).unwrap();
    server.await??;

    let (base, stop, server) = start(root).await?;
    let saved = fetch(&client, &base, with_failures).await?;
    assert_eq!(saved["notifications"], json!([failed]));
    assert_eq!(saved["next_after"], notice.id);
    let (_, phone) = pair(&client, &base, "查看失败任务的手机").await?;
    let inbox = |include_failed: bool| {
        loopback::fetch(
            client
                .get(format!("{base}/notifications/inbox"))
                .query(&[("include_failed", include_failed)])
                .bearer_auth(&phone),
        )
    };
    assert_eq!(inbox(true).await?["notifications"], json!([failed]));
    assert_eq!(inbox(false).await?["notifications"], json!([]));

    let route = format!("/runs/{id}");
    mutate(
        &client,
        &base,
        &format!("{route}/resume"),
        "fail-again",
        None,
        StatusCode::OK,
    )
    .await?;
    wait_for(&client, &base, &route, "status", "failed").await?;
    assert_eq!(
        fetch(&client, &base, with_failures).await?["notifications"],
        json!([failed])
    );
    recovered.store(true, Ordering::Relaxed);
    mutate(
        &client,
        &base,
        &format!("{route}/resume"),
        "finish-after-failure",
        None,
        StatusCode::OK,
    )
    .await?;
    wait_for(&client, &base, &route, "status", "complete").await?;
    let mut replay = pin!(sse_events(
        events(&base)
            .header("last-event-id", &notice.id)
            .send()
            .await?
            .error_for_status()?
    ));
    let completion = tokio::time::timeout(Duration::from_secs(8), replay.next())
        .await?
        .context("缺少完成通知")??;
    assert_eq!(completion.event, "run_completed");
    assert_eq!(completion.id, id);
    let completed: Value = serde_json::from_str(&completion.data)?;
    assert_eq!(
        inbox(true).await?["notifications"],
        json!([completed, failed])
    );
    assert_eq!(
        fetch(&client, &base, "/notifications").await?["notifications"],
        json!([completed])
    );
    stop.send(()).unwrap();
    server.await??;
    upstream.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn phone_answers_a_saved_question_after_edge_restarts() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    install_notifications(root)?;
    let plugin = root.join("plugins/draft");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("plugin.toml"),
        include_str!("../../../../examples/draft/plugin.toml")
            .replace("require_artifact = true", "require_artifact = false"),
    )?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='fixture',tools=true}}]",
            listener.local_addr()?
        ),
    )?;
    let answered = Arc::new(AtomicUsize::new(0));
    let calls = Arc::clone(&answered);
    let provider = Router::new().route("/v1/chat/completions", post(move |Json(body): Json<Value>| {
        let calls = Arc::clone(&calls);
        async move {
            let messages = body["messages"].as_array().unwrap();
            let last = messages.last().unwrap();
            let answer = if last["role"] == "tool" {
                assert_eq!(last["tool_call_id"], "ask-audience");
                assert_eq!(serde_json::from_str::<Value>(last["content"].as_str().unwrap()).unwrap(), json!({"answer":"仓库主管"}));
                assert_eq!(messages[messages.len() - 2]["tool_calls"][0]["id"], "ask-audience");
                calls.fetch_add(1, Ordering::Relaxed);
                json!({"finish_reason":"stop", "message":{"content":"已按仓库主管的阅读场景继续。"}})
            } else {
                assert!(body["tools"].as_array().unwrap().iter().any(|tool| tool["function"]["name"] == run::ASK_USER));
                json!({"finish_reason":"tool_calls", "message":{"tool_calls":[{
                    "id":"ask-audience", "function":{"name":run::ASK_USER, "arguments":"{\"question\":\"这份通知发给谁？\"}"}
                }]}})
            };
            Json(json!({"choices":[answer]}))
        }
    }));
    let upstream = tokio::spawn(axum::serve(listener, provider).into_future());
    let (base, stop, server) = start(root).await?;
    let client = reqwest::Client::new();
    let open_notifications = |base: &str| {
        client
            .get(format!("{base}/notifications/events?include_waiting=true"))
            .bearer_auth(KEY)
    };
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["waiting_input_notifications"],
        true
    );
    let mut notifications = pin!(sse_events(
        open_notifications(&base).send().await?.error_for_status()?
    ));
    let submission = json!({"workflow":"draft", "prompt":"起草一份复检通知"});
    let created = mutate(
        &client,
        &base,
        "/runs",
        "create-question",
        Some(&submission),
        StatusCode::ACCEPTED,
    )
    .await?;
    let route = format!("/runs/{}", created["id"].as_str().unwrap());
    let waiting = event_with(
        pin!(subscribe(&client, &base, &route).await?),
        "status",
        "waiting_input",
    )
    .await?;
    assert_eq!(
        waiting["question"],
        json!({"id":1,"text":"这份通知发给谁？"})
    );
    let notice = tokio::time::timeout(Duration::from_secs(8), notifications.next())
        .await?
        .context("缺少等待通知")??;
    assert_eq!(notice.event, "run_waiting_input");
    let notice_data: Value = serde_json::from_str(&notice.data)?;
    assert_eq!(notice_data["run_id"], created["id"]);
    assert_eq!(notice_data["question_id"], 1);
    assert!(notice_data.get("text").is_none());
    assert_eq!(
        fetch(&client, &base, "/notifications").await?["notifications"],
        json!([])
    );
    mutate(
        &client,
        &base,
        &format!("{route}/resume"),
        "resume-before-answer",
        None,
        StatusCode::BAD_REQUEST,
    )
    .await?;
    stop.send(()).unwrap();
    server.await??;

    // Simulate a restart after the original wall deadline.
    rusqlite::Connection::open(History::path(root)?)?.execute(
        "UPDATE turns SET data = json_set(data, '$.checkpoint.deadline_ms', 1)",
        [],
    )?;
    let (base, stop, server) = start(root).await?;
    assert_eq!(
        fetch(&client, &base, &route).await?["question"],
        waiting["question"]
    );
    let saved = fetch(&client, &base, "/notifications?include_waiting=true").await?;
    assert_eq!(saved["notifications"], json!([notice_data]));
    assert_eq!(saved["next_after"], notice.id);
    let (_, token) = pair(&client, &base, "接收补充问题的手机").await?;
    let inbox = |before: Option<&str>| {
        let request = client
            .get(format!("{base}/notifications/inbox"))
            .bearer_auth(&token);
        loopback::fetch(if let Some(before) = before {
            request.query(&[("before", before)])
        } else {
            request
        })
    };
    assert_eq!(inbox(None).await?["notifications"], json!([notice_data]));
    let mut resumed_notifications = pin!(sse_events(
        open_notifications(&base)
            .header("last-event-id", &notice.id)
            .send()
            .await?
            .error_for_status()?
    ));
    let answer_url = format!("{route}/answer");
    mutate(
        &client,
        &base,
        &answer_url,
        "stale-question",
        Some(&json!({"id":2, "answer":"仓库主管"})),
        StatusCode::CONFLICT,
    )
    .await?;
    let answer = json!({"id":1, "answer":"仓库主管"});
    let continued = mutate(
        &client,
        &base,
        &answer_url,
        "answer-question",
        Some(&answer),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(continued["id"], created["id"]);
    let complete = wait_for(&client, &base, &route, "status", "complete").await?;
    assert_eq!(complete["reply"], "已按仓库主管的阅读场景继续。");
    let completed_notice =
        tokio::time::timeout(Duration::from_secs(8), resumed_notifications.next())
            .await?
            .context("缺少后续完成通知")??;
    assert_eq!(completed_notice.event, "run_completed");
    assert_eq!(completed_notice.id, created["id"]);
    let latest = inbox(None).await?;
    assert_eq!(latest["notifications"][0]["run_id"], created["id"]);
    assert_eq!(latest["notifications"][1], notice_data);
    assert!(latest["next_before"].is_null());
    assert_eq!(
        inbox(Some(&completed_notice.id)).await?["notifications"],
        json!([notice_data])
    );
    assert_eq!(inbox(Some(&notice.id)).await?["notifications"], json!([]));
    let after = fetch(
        &client,
        &base,
        &format!("/notifications?include_waiting=true&after={}", notice.id),
    )
    .await?;
    assert_eq!(after["notifications"].as_array().unwrap().len(), 1);
    assert_eq!(after["next_after"], created["id"]);
    assert_eq!(
        mutate(
            &client,
            &base,
            &answer_url,
            "answer-question",
            Some(&answer),
            StatusCode::OK
        )
        .await?["id"],
        created["id"]
    );
    mutate(
        &client,
        &base,
        &answer_url,
        "other-answer",
        Some(&answer),
        StatusCode::CONFLICT,
    )
    .await?;
    assert_eq!(answered.load(Ordering::Relaxed), 1);

    let canceled = mutate(
        &client,
        &base,
        "/runs",
        "create-to-cancel",
        Some(&submission),
        StatusCode::ACCEPTED,
    )
    .await?;
    let canceled = format!("/runs/{}", canceled["id"].as_str().unwrap());
    wait_for(&client, &base, &canceled, "status", "waiting_input").await?;
    assert_eq!(
        mutate(
            &client,
            &base,
            &format!("{canceled}/cancel"),
            "cancel-question",
            None,
            StatusCode::OK
        )
        .await?["status"],
        "stopped"
    );
    mutate(
        &client,
        &base,
        &format!("{canceled}/answer"),
        "answer-after-cancel",
        Some(&answer),
        StatusCode::CONFLICT,
    )
    .await?;
    stop.send(()).unwrap();
    server.await??;
    upstream.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn confirmed_memory_recalls_within_scope_and_revision_revokes_old_access() -> Result<()> {
    const FIRST: &str = "验收用十份样品";
    const SECOND: &str = "验收用二十份样品";
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let memory_config = format!(
        "version = 1\nworkflows = ['draft', 'deep-analysis']\n[semantic]\nendpoint = 'http://{}/v1/embeddings'\nmodel = 'memory-embedding'",
        listener.local_addr()?,
    );
    let draft = include_str!("../../../../examples/draft/plugin.toml")
        .replace("require_artifact = true", "require_artifact = false");
    for (id, file, manifest) in [
        ("draft", "plugin.toml", draft.as_str()),
        (
            "deep-analysis",
            "plugin.toml",
            include_str!("../../../../plugins/deep-analysis/plugin.toml"),
        ),
        ("memory", "memory.toml", &memory_config),
    ] {
        let path = root.join("plugins").join(id);
        fs::create_dir_all(&path)?;
        fs::write(path.join(file), manifest)?;
    }
    {
        let mut history = History::open(&History::path(root)?)?;
        history.begin(
            None,
            serde_json::from_value(json!({
                "prompt":"既有验收记录","model":"local","workflow":"起草文档","workflow_id":"draft",
                "attachments":[],"reply":"现场记录\n确认采样方式。\n",
                "activities":[],"artifacts":[],"status":"Complete"
            }))?,
            &[],
        )?;
    }
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='memory-fixture',tools=true}}]",
            listener.local_addr()?,
        ),
    )?;
    let paused = Arc::new(Notify::new());
    let memory_seen = Arc::clone(&paused);
    let provider = Router::new().route("/v1/chat/completions", post(move |Json(body): Json<Value>| {
        let memory_seen = Arc::clone(&memory_seen);
        async move {
            let messages = body["messages"].as_array().unwrap();
            let user = messages.iter().rev().find(|item| item["role"] == "user").unwrap()["content"].as_str().unwrap();
            let last = messages.last().unwrap();
            let has_recall = body["tools"].as_array().unwrap().iter().any(|tool| tool["function"]["name"] == run::RECALL_MEMORY);
            if user == "普通续问" {
                assert!(!has_recall && !body.to_string().contains(SECOND));
                return Json(json!({"choices":[{"finish_reason":"stop","message":{"content":"普通回复"}}]})).into_response();
            }
            assert!(has_recall);
            if last["role"] != "tool" {
                assert!(!body.to_string().contains(FIRST) && !body.to_string().contains(SECOND));
                let term = match user {
                    "读取旧版" => "品管抽检",
                    "跨工作流查找" => "跨范围抽检",
                    "语义服务不可用" => "回退检查",
                    "语义无关" => "旅游计划",
                    _ => "验收",
                };
                let mut args = json!({"keyword":term});
                if user == "读取新版" {
                    args["semantic_query"] = json!("验收");
                }
                return Json(json!({"choices":[{"finish_reason":"tool_calls","message":{"tool_calls":[{
                    "id":"recall","function":{"name":run::RECALL_MEMORY,"arguments":args.to_string()}
                }]}}]})).into_response();
            }
            let results: Value = serde_json::from_str(last["content"].as_str().unwrap()).unwrap();
            if user == "读取旧版" {
                assert_eq!(results["hits"][0]["text"], FIRST);
                memory_seen.notify_one();
                return ([(header::CONTENT_TYPE, "text/event-stream")],
                    Body::from_stream(stream::pending::<std::result::Result<String, Infallible>>())
                ).into_response();
            }
            let answer = if user == "跨工作流查找" {
                assert_eq!(results["hits"], json!([]));
                assert!(results.get("semantic_unavailable").is_none());
                "当前工作流没有匹配记忆".to_owned()
            } else if matches!(user, "语义服务不可用" | "语义无关") {
                assert_eq!(results["hits"], json!([]));
                assert_eq!(results["semantic_unavailable"], if user == "语义服务不可用" { json!(true) } else { Value::Null });
                "没有查到可用记忆".to_owned()
            } else {
                assert!(results.get("semantic_unavailable").is_none());
                assert_eq!(results["hits"].as_array().unwrap().len(), 1);
                assert_eq!(results["hits"][0]["text"], SECOND);
                format!("[确认的验收约定]({})", results["hits"][0]["citation"].as_str().unwrap())
            };
            Json(json!({"choices":[{"finish_reason":"stop","message":{"content":answer}}]})).into_response()
        }
    })).route("/v1/embeddings", post(|Json(body): Json<Value>| async move {
        assert_eq!(body["model"], "memory-embedding");
        assert_eq!(body["encoding_format"], "float");
        let input = body["input"].as_array().unwrap();
        if input[0] == "验收" {
            assert_eq!(input.len(), 1);
            return Json(json!({"data":[{"index":0,"embedding":[1.0,0.0]}]})).into_response();
        }
        assert_eq!(input.len(), 2);
        let candidate = match input[0].as_str().unwrap() {
            "品管抽检" => {
                assert_eq!(input[1], FIRST);
                [1.0, 0.0]
            }
            "回退检查" => {
                assert_eq!(input[1], SECOND);
                return StatusCode::SERVICE_UNAVAILABLE.into_response();
            }
            "旅游计划" => {
                assert_eq!(input[1], SECOND);
                [0.0, 1.0]
            }
            other => panic!("意外嵌入输入：{other}"),
        };
        Json(json!({"data":[{"index":1,"embedding":candidate},{"index":0,"embedding":[1.0,0.0]}]})).into_response()
    }));
    let mock = tokio::spawn(axum::serve(listener, provider).into_future());
    let phone = reqwest::Client::new();
    let (base, stop, handler) = start(root).await?;
    let capabilities = fetch(&phone, &base, "/capabilities").await?;
    assert_eq!(capabilities["workflow_memory"], true);
    assert_eq!(capabilities["paired_workflow_memory"], true);
    assert!(
        capabilities["workflows"]
            .as_array()
            .unwrap()
            .iter()
            .any(|workflow| workflow["id"] == "draft" && workflow["memory_semantic"] == true)
    );
    let tasks = fetch(&phone, &base, "/tasks").await?;
    let source = fetch(
        &phone,
        &base,
        &format!("/tasks/{}", tasks["tasks"][0]["id"].as_str().unwrap()),
    )
    .await?;
    let source_run = source["runs"][0]["id"].as_str().unwrap();
    let (device, paired_token) = pair(&phone, &base, "手机记忆").await?;
    let source_detail: Value = phone
        .get(format!("{base}/runs/{source_run}"))
        .bearer_auth(&paired_token)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(source_detail["memory_available"], true);
    let save = |base: &str, edit: Value| {
        let request = phone
            .put(format!("{base}/runs/{source_run}/memory/2"))
            .bearer_auth(&paired_token)
            .header(header::CONTENT_TYPE, "application/json")
            .body(edit.to_string());
        async move {
            let response = request.send().await?;
            let status = response.status();
            let value: Value = serde_json::from_slice(&response.bytes().await?)?;
            assert_eq!(status, StatusCode::OK, "{value}");
            Ok::<_, anyhow::Error>(value)
        }
    };
    let first = save(&base, json!({"text":FIRST})).await?;
    let duplicate = save(&base, json!({"text":FIRST})).await?;
    assert_eq!(duplicate, first);
    let paired_list: Value = phone
        .get(format!("{base}/memories"))
        .bearer_auth(&paired_token)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(paired_list["memories"][0], first);
    assert_eq!(
        phone
            .post(format!(
                "{base}/memories/{}/{}/review",
                first["id"], first["revision"]
            ))
            .bearer_auth(&paired_token)
            .json(&json!({}))
            .send()
            .await?
            .status(),
        StatusCode::FORBIDDEN
    );
    let old_ref = first["citation"].as_str().unwrap();
    let old = mutate(
        &phone,
        &base,
        "/runs",
        "old-memory",
        Some(&json!({"prompt":"读取旧版","workflow":"draft"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let old_route = format!("/runs/{}", old["id"].as_str().unwrap());
    tokio::time::timeout(Duration::from_secs(8), paused.notified()).await?;
    let old_source = format!("{old_route}/source?ref={old_ref}");
    assert_eq!(
        fetch(&phone, &base, &old_source).await?["text"],
        "确认采样方式。"
    );
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(8), handler).await???;

    let (base, stop, handler) = start(root).await?;
    assert_eq!(
        fetch(&phone, &base, "/memories").await?["memories"][0],
        first
    );
    let second = save(&base, json!({"text":SECOND,"revision":first["revision"]})).await?;
    assert_ne!(second["citation"], first["citation"]);
    assert_eq!(
        phone
            .get(format!("{base}{old_source}"))
            .bearer_auth(KEY)
            .send()
            .await?
            .status(),
        StatusCode::NOT_FOUND
    );
    let denied = mutate(
        &phone,
        &base,
        &format!("{old_route}/resume"),
        "resume-old-memory",
        None,
        StatusCode::BAD_REQUEST,
    )
    .await?;
    assert!(denied["error"].as_str().unwrap().contains("修订或撤销"));

    let other = mutate(
        &phone,
        &base,
        "/runs",
        "other-scope",
        Some(&json!({"prompt":"跨工作流查找","workflow":"deep-analysis"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let route = format!("/runs/{}", other["id"].as_str().unwrap());
    assert_eq!(
        wait_for(&phone, &base, &route, "status", "complete").await?["reply"],
        "当前工作流没有匹配记忆"
    );
    for (key, prompt) in [
        ("memory-outage", "语义服务不可用"),
        ("memory-abstains", "语义无关"),
    ] {
        let run = mutate(
            &phone,
            &base,
            "/runs",
            key,
            Some(&json!({"prompt":prompt,"workflow":"draft"})),
            StatusCode::ACCEPTED,
        )
        .await?;
        let route = format!("/runs/{}", run["id"].as_str().unwrap());
        assert_eq!(
            wait_for(&phone, &base, &route, "status", "complete").await?["reply"],
            "没有查到可用记忆"
        );
    }
    let new = mutate(
        &phone,
        &base,
        "/runs",
        "new-memory",
        Some(&json!({"prompt":"读取新版","workflow":"draft"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let route = format!("/runs/{}", new["id"].as_str().unwrap());
    let new_ref = second["citation"].as_str().unwrap();
    assert!(
        wait_for(&phone, &base, &route, "status", "complete").await?["reply"]
            .as_str()
            .unwrap()
            .contains(new_ref)
    );
    let delete = format!("{base}/memories/{}/{}", second["id"], second["revision"]);
    phone
        .delete(delete)
        .bearer_auth(&paired_token)
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(
        fetch(&phone, &base, "/memories").await?["memories"],
        json!([])
    );
    assert_eq!(
        phone
            .get(format!("{base}{route}/source?ref={new_ref}"))
            .bearer_auth(KEY)
            .send()
            .await?
            .status(),
        StatusCode::NOT_FOUND,
    );
    let followup = mutate(
        &phone,
        &base,
        "/runs",
        "ordinary-follow-up",
        Some(&json!({"task_id":new["task_id"],"prompt":"普通续问","generic":true})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let route = format!("/runs/{}", followup["id"].as_str().unwrap());
    let generic = wait_for(&phone, &base, &route, "status", "complete").await?;
    assert_ne!(generic["memory_available"], true);
    phone
        .delete(format!("{base}/devices/{device}"))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(
        phone
            .get(format!("{base}/memories"))
            .bearer_auth(&paired_token)
            .send()
            .await?
            .status(),
        StatusCode::UNAUTHORIZED
    );
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(8), handler).await???;
    mock.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn decision_memo_uses_the_answer_and_rejects_a_recommendation_over_budget() -> Result<()> {
    const BUDGET: &str = "每月预算不得超过 600 元。";
    const A_PRICE: &str = "方案 A 每月 700 元。";
    const B_PRICE: &str = "方案 B 每月 550 元。";
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    fs::create_dir(root.join("plugins"))?;
    fs::write(root.join("plugin-sources.toml"), "sources = []")?;
    let listing = plugins::market::CATEGORIES
        .iter()
        .flat_map(|(_, entries)| *entries)
        .find(|listing| listing.id == "decision-memo")
        .context("市场缺少方案决策")?;
    plugins::market::install(root, listing).await?;

    let listener = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.fixture]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='fixture',model='decision-fixture',tools=true}}]",
            listener.local_addr()?,
        ),
    )?;
    let calls = Arc::new(AtomicUsize::new(0));
    let count = calls.clone();
    let provider = Router::new().route("/v1/chat/completions", post(move |Json(request): Json<Value>| {
        let step = count.fetch_add(1, Ordering::Relaxed);
        async move {
            let tools = request["tools"].as_array().unwrap();
            assert!(tools.iter().any(|tool| tool["function"]["name"] == web_query::NAME));
            assert!(!tools.iter().any(|tool| tool["function"]["name"] == "draft_artifact"));
            let last = &request["messages"].as_array().unwrap().last().unwrap()["content"];
            let (name, arguments) = match step {
                0 => (run::ASK_USER, json!({"question":"每月预算最高是多少？"})),
                1 | 2 => {
                    if step == 1 {
                        assert_eq!(serde_json::from_str::<Value>(last.as_str().unwrap()).unwrap(), json!({"answer":BUDGET}));
                    } else {
                        assert!(last.as_str().unwrap().contains("推荐方案须满足全部必选约束"));
                    }
                    (deep_analysis::NAME, json!({
                        "findings":[
                            {"kind":"fact","evidence":[{"source":0,"line":2}]},
                            {"kind":"fact","evidence":[{"source":1,"quote":A_PRICE}]},
                            {"kind":"fact","claim":"方案 B 每月 560 元。","evidence":[{"source":1,"line":3}]}
                        ],
                        "open_questions":["是否另收迁移费用？"],
                        "decision": {
                            "requirements":[1],
                            "options":[
                                {"name":"方案 A","finding":2,"checks":[{"status":"fails","finding":2}]},
                                {"name":"方案 B","finding":3,"checks":[{"status":"meets","finding":3}]}
                            ],
                            "recommended": step
                        }
                    }))
                }
                _ => panic!("备忘核对通过后仍调用了模型"),
            };
            Json(json!({"choices":[{"finish_reason":"tool_calls","message":{"tool_calls":[{
                "id":format!("decision-{step}"), "type":"function",
                "function":{"name":name,"arguments":arguments.to_string()}
            }]}}]}))
        }
    }));
    let upstream = tokio::spawn(axum::serve(listener, provider).into_future());
    let (base, stop, server) = start(root).await?;
    let client = reqwest::Client::new();
    let (_, device) = pair(&client, &base, "方案评审设备").await?;
    let capabilities = fetch(&client, &base, "/capabilities").await?;
    assert_eq!(capabilities["workflows"][0]["research"], true);
    let started = loopback::mutate(
        client.post(format!("{base}/runs")).bearer_auth(&device),
        "decision-start",
        Some(&json!({"prompt":"/决策 比较方案 A 和 B",
            "attachments":[{"name":"月费.txt","text":format!("报价\n{A_PRICE}\n{B_PRICE}")}]})),
        StatusCode::ACCEPTED,
    )
    .await?;
    assert_eq!(started["workflow"], "decision-memo");
    let path = format!("/runs/{}", started["id"].as_str().unwrap());
    let waiting = wait_for(&client, &base, &path, "status", "waiting_input").await?;
    let _ = loopback::mutate(
        client
            .post(format!("{base}{path}/answer"))
            .bearer_auth(&device),
        "decision-budget",
        Some(&json!({"id":waiting["question"]["id"],"answer":BUDGET})),
        StatusCode::OK,
    )
    .await?;
    let completed = wait_for(&client, &base, &path, "status", "complete").await?;
    assert_eq!(calls.load(Ordering::Relaxed), 3);
    assert_eq!(
        completed["artifacts"][0]["name"],
        deep_analysis::decision::FILE
    );
    let reply = completed["reply"].as_str().unwrap();
    assert!(reply.contains("建议采用 **方案 B**") && reply.contains("**不符合**"));
    assert!(reply.contains("是否另收迁移费用？") && reply.contains("mocon-attachment:1/3"));
    assert!(reply.contains(B_PRICE) && !reply.contains("560 元"));
    assert!(!reply.contains("建议采用 **方案 A**"));
    let _ = stop.send(());
    server.await??;
    upstream.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn checked_summary_rejects_unsupported_facts_and_publishes_source_links() -> Result<()> {
    const CURRENT: &str = "现行规则要求复检抽取10件（<质检>）。";
    const OLD: &str = "旧版规则要求复检抽取5件。";
    let directory = tempfile::tempdir()?;
    let plugin = directory.path().join("plugins/deep-analysis");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("plugin.toml"),
        include_str!("../../../../plugins/deep-analysis/plugin.toml"),
    )?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        directory.path().join("models.toml"),
        format!(
            "[providers.fixture]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='fixture',model='summary-test',tools=true}}]",
            listener.local_addr()?,
        ),
    )?;
    let calls = Arc::new(AtomicUsize::new(0));
    let count = calls.clone();
    let provider = Router::new().route("/v1/chat/completions", post(move |Json(request): Json<Value>| {
        let step = count.fetch_add(1, Ordering::Relaxed);
        async move {
            let last = request["messages"].as_array().unwrap().last().unwrap()["content"]
                .as_str().unwrap_or_default();
            let arguments = match step {
                0 => return Json(json!({"choices":[{"finish_reason":"stop","message":{"content":"复检需要100件。"}}]})),
                1 => {
                    assert!(last.contains("请调用 verify_evidence"), "{last}");
                    json!({"findings":[{"kind":"fact","claim":"复检需要100件。",
                        "evidence":[{"source":1,"quote":CURRENT}]}], "open_questions":[]})
                }
                2 => {
                    assert!(last.contains("事实摘录须与一段已核对的依据逐字相同"), "{last}");
                    json!({"findings":[
                        {"kind":"fact","claim":CURRENT,"evidence":[{"source":1,"quote":CURRENT}]},
                        {"kind":"inference","claim":"新旧规则的样本数有差异。",
                            "evidence":[{"source":1,"quote":CURRENT}],
                            "counterevidence":[{"source":1,"quote":OLD}]}
                    ],"open_questions":["旧版规则何时停用？"]})
                }
                _ => panic!("核对通过后仍调用了模型"),
            };
            Json(json!({"choices":[{"finish_reason":"tool_calls","message":{"tool_calls":[{
                "id":format!("summary-{step}"),"type":"function",
                "function":{"name":deep_analysis::NAME,"arguments":arguments.to_string()}
            }]}}]}))
        }
    }));
    let mock = tokio::spawn(axum::serve(listener, provider).into_future());
    let (base, stop, handler) = start(directory.path()).await?;
    let client = reqwest::Client::new();
    let started = mutate(
        &client,
        &base,
        "/runs",
        "checked-summary",
        Some(&json!({"prompt":"请帮我核对摘要：比较新旧复检规则",
            "attachments":[{"name":"复检规则.txt","text":format!("复检规则\n{CURRENT}\n{OLD}")}]})),
        StatusCode::ACCEPTED,
    )
    .await?;
    assert_eq!(started["workflow"], "deep-analysis");
    let route = format!("/runs/{}", started["id"].as_str().unwrap());
    let result = wait_for(&client, &base, &route, "status", "complete").await?;
    assert_eq!(calls.load(Ordering::Relaxed), 3);
    let reply = result["reply"].as_str().unwrap();
    assert!(
        reply.contains("事实摘录")
            && reply.contains("推断")
            && reply.contains("反证")
            && reply.contains("待确认问题")
    );
    assert!(!reply.contains("100件"));
    for (line, quote) in [(2, CURRENT), (3, OLD)] {
        let reference = format!("mocon-attachment:1/{line}");
        assert!(reply.contains(&reference));
        let source = loopback::fetch(
            client
                .get(format!("{base}{route}/source"))
                .query(&[("ref", &reference)])
                .bearer_auth(KEY),
        )
        .await?;
        assert_eq!(source["text"], quote);
    }
    assert_eq!(result["artifacts"][0]["name"], deep_analysis::SUMMARY_FILE);
    let file = client
        .get(format!("{base}{route}/artifacts/1"))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(
        file.headers()[header::CONTENT_TYPE],
        "text/markdown; charset=utf-8"
    );
    assert_eq!(file.text().await?, reply);

    calls.store(0, Ordering::Relaxed);
    let started = mutate(
        &client,
        &base,
        "/runs",
        "analysis-report-v1",
        Some(&json!({"prompt":"分析报告：比较新旧复检规则",
            "attachments":[{"name":"复检规则.txt","text":format!("复检规则\n{CURRENT}\n{OLD}")}]})),
        StatusCode::ACCEPTED,
    )
    .await?;
    assert_eq!(started["workflow"], "deep-analysis");
    let route = format!("/runs/{}", started["id"].as_str().unwrap());
    let report = wait_for(&client, &base, &route, "status", "complete").await?;
    assert_eq!(calls.load(Ordering::Relaxed), 3);
    assert_eq!(report["artifacts"].as_array().unwrap().len(), 1);
    assert_eq!(report["artifacts"][0]["name"], deep_analysis::REPORT_FILE);
    assert!(
        report["reply"]
            .as_str()
            .unwrap()
            .contains("mocon-attachment:1/2")
    );
    let file = client
        .get(format!("{base}{route}/artifacts/1"))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(
        file.headers()[header::CONTENT_TYPE],
        "text/html; charset=utf-8"
    );
    let html = file.text().await?;
    for text in [
        "Mocon Analyze",
        "比较新旧复检规则",
        "&lt;质检&gt;",
        "第 2 行",
        OLD,
        "旧版规则何时停用？",
    ] {
        assert!(html.contains(text), "分析报告缺少 {text}");
    }
    assert!(!html.contains("100件") && !html.contains("<质检>"));
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(8), handler).await???;
    mock.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn project_context_is_frozen_on_resume_and_citations_match_the_saved_version() -> Result<()> {
    const OLD: &str = "验收规则\n旧版使用十份样品。";
    const NEW: &str = "验收规则\n新版使用二十份样品。";
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let add_plugin = |id: &str| -> Result<PathBuf> {
        let path = root.join("plugins").join(id);
        fs::create_dir_all(&path)?;
        Ok(path)
    };
    fs::write(
        add_plugin("deep-analysis")?.join("plugin.toml"),
        include_str!("../../../../plugins/deep-analysis/plugin.toml"),
    )?;
    let pack = add_plugin("factory")?;
    let write_pack = |revision: &str, content: &str| -> Result<()> {
        fs::write(
            pack.join("context-pack.toml"),
            format!(
                "version = 1\ntitle = '验收项目'\nrevision = '{revision}'\nworkflows = ['deep-analysis']\nfiles = ['policy.md']\n"
            ),
        )?;
        fs::write(pack.join("policy.md"), content)?;
        Ok(())
    };
    write_pack("r1", OLD)?;
    let old_hash = format!("{:x}", Sha256::digest(OLD.as_bytes()));
    let old_citation = format!("mocon-context:1/{old_hash}/2");
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='pack-test',tools=true}}]",
            listener.local_addr()?,
        ),
    )?;
    let read_saved = Arc::new(Notify::new());
    let observed = Arc::clone(&read_saved);
    let expected_link = old_citation.clone();
    let calls = Arc::new(AtomicUsize::new(0));
    let provider = Router::new().route("/v1/chat/completions", post(move |Json(request): Json<Value>| {
        let call = calls.fetch_add(1, Ordering::Relaxed) + 1;
        let observed = Arc::clone(&observed);
        let expected_link = expected_link.clone();
        async move {
            let messages = request["messages"].as_array().unwrap();
            let last = messages.last().unwrap()["content"].as_str().unwrap_or_default();
            let offered = request["tools"].as_array().unwrap().iter().any(|tool| tool["function"]["name"] == run::READ_PROJECT_CONTEXT);
            assert_eq!(offered, call < 8);
            if call == 2 {
                assert!(last.contains("source=2") && last.contains("2\t旧版使用十份样品。"), "{last}");
                observed.notify_one();
                return ([(header::CONTENT_TYPE, "text/event-stream")],
                    Body::from_stream(stream::pending::<std::result::Result<String, Infallible>>())
                ).into_response();
            }
            let requested_tool = match call {
                1 | 3 | 6 => {
                    let current = messages.iter().find(|message| message["role"] == "user").unwrap()["content"].as_str().unwrap();
                    assert!(current.contains(if call == 6 { "\"revision\":\"r2\"" } else { "\"revision\":\"r1\"" }));
                    assert!(!current.contains("使用十份") && !current.contains("使用二十份"));
                    Some((run::READ_PROJECT_CONTEXT, json!({"index": 1})))
                }
                4 => {
                    assert!(last.contains("2\t旧版使用十份样品。") && !last.contains("新版"));
                    Some((deep_analysis::NAME, json!({"findings":[{
                        "claim": "按原版核对", "kind": "fact",
                        "evidence": [{"source": 2, "quote": "旧版使用十份样品。"}]
                    }], "open_questions": []})))
                }
                5 => { assert!(last.contains(&expected_link)); None }
                7 => { assert!(last.contains("2\t新版使用二十份样品。")); None }
                8 => { assert!(!last.contains("本轮可读取的项目资料")); None }
                _ => panic!("意外的模型调用 {call}"),
            };
            if let Some((name, arguments)) = requested_tool {
                Json(json!({"choices":[{"finish_reason":"tool_calls","message":{"tool_calls":[{
                    "id":format!("tool-{call}"), "function":{"name":name,"arguments":arguments.to_string()}
                }]}}]})).into_response()
            } else {
                Json(json!({"choices":[{"finish_reason":"stop","message":{"content":"核对完成"}}]})).into_response()
            }
        }
    }));
    let mock = tokio::spawn(axum::serve(listener, provider).into_future());
    let phone = reqwest::Client::new();
    let (base, stop, handler) = start(root).await?;
    let input = json!({"prompt":"核对项目资料","workflow":"deep-analysis","attachments":[{"name":"note.txt","text":"当次附件"}]});
    let started = mutate(
        &phone,
        &base,
        "/runs",
        "old",
        Some(&input),
        StatusCode::ACCEPTED,
    )
    .await?;
    let id = started["id"].as_str().unwrap();
    let route = format!("/runs/{id}");
    assert_eq!(started["project_context"]["revision"], "r1");
    tokio::time::timeout(Duration::from_secs(8), read_saved.notified()).await?;
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(8), handler).await???;

    write_pack("r2", NEW)?;
    let (base, stop, handler) = start(root).await?;
    let capabilities = fetch(&phone, &base, "/capabilities").await?;
    assert_eq!(
        capabilities["workflows"][0]["project_context"]["revision"],
        "r2"
    );
    mutate(
        &phone,
        &base,
        &format!("{route}/resume"),
        "resume-old",
        None,
        StatusCode::OK,
    )
    .await?;
    let result = wait_for(&phone, &base, &route, "status", "complete").await?;
    assert!(result["reply"].as_str().unwrap().contains(&old_citation));
    assert_eq!(result["project_context"]["files"][0]["sha256"], old_hash);
    let reference = format!("/source?ref={old_citation}");
    assert_eq!(
        fetch(&phone, &base, &format!("{route}{reference}")).await?["text"],
        "旧版使用十份样品。"
    );
    let archived = phone
        .get(format!("{base}{route}{reference}&file=true"))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(
        archived.headers()[header::CONTENT_TYPE],
        "text/plain; charset=utf-8"
    );
    assert_eq!(archived.bytes().await?.as_ref(), OLD.as_bytes());
    let partial = phone
        .get(format!("{base}{route}{reference}&file=true"))
        .bearer_auth(KEY)
        .header(header::RANGE, "bytes=1-6")
        .header(header::IF_RANGE, format!("\"{old_hash}\""))
        .send()
        .await?;
    assert_eq!(partial.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        partial.headers()[header::CONTENT_RANGE],
        format!("bytes 1-6/{}", OLD.len())
    );
    assert_eq!(partial.bytes().await?.as_ref(), &OLD.as_bytes()[1..7]);
    let new = mutate(
        &phone,
        &base,
        "/runs",
        "new",
        Some(&input),
        StatusCode::ACCEPTED,
    )
    .await?;
    let new_route = format!("/runs/{}", new["id"].as_str().unwrap());
    wait_for(&phone, &base, &new_route, "status", "complete").await?;
    assert_ne!(new["project_context"]["files"][0]["sha256"], old_hash);
    for run in [new_route, {
        let plain = mutate(
            &phone,
            &base,
            "/runs",
            "plain",
            Some(&json!({"prompt": "普通任务", "generic": true})),
            StatusCode::ACCEPTED,
        )
        .await?;
        let plain_route = format!("/runs/{}", plain["id"].as_str().unwrap());
        wait_for(&phone, &base, &plain_route, "status", "complete").await?;
        plain_route
    }] {
        assert_eq!(
            phone
                .get(format!("{base}{run}{reference}"))
                .bearer_auth(KEY)
                .send()
                .await?
                .status(),
            StatusCode::NOT_FOUND
        );
    }
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(8), handler).await???;
    mock.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn phone_resolves_saved_locations_and_rechecks_library_access_for_preview() -> Result<()> {
    use run::{Document, DocumentFormat};

    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let pdf = include_bytes!("../../../../examples/research/fixtures/acceptance-report.pdf");
    let docx = include_bytes!("../../../../examples/research/fixtures/handoff.docx");
    let xlsx = include_bytes!("../../../../examples/research/fixtures/reconciliation.xlsx");
    let spreadsheet = "[工作表 \"采购] & 复核\"] B5001\t\"金额\"";
    let mut history = History::open(&History::path(root)?)?;
    let (library_task, source_record) = history.begin(
        None,
        serde_json::from_value(json!({
            "prompt": "附件来源", "model": "local",
            "attachments": ["合同.pdf", "原账.xlsx", "交接.docx", "对账.xlsx"],
            "reply": "", "activities": [], "artifacts": [], "status": "Complete"
        }))?,
        &[
            Attachment::from_document(
                "合同.pdf".into(),
                Document::new(DocumentFormat::Pdf, pdf.to_vec())?,
                Some("[第 1 页] 首页\n[第 12 页] 合同原文".into()),
            )?,
            Attachment::from_document_text(
                "原账.xlsx".into(),
                DocumentFormat::Xlsx,
                spreadsheet.into(),
            )?,
            Attachment::from_document(
                "交接.docx".into(),
                Document::new(DocumentFormat::Docx, docx.to_vec())?,
                None,
            )?,
            Attachment::from_document(
                "对账.xlsx".into(),
                Document::new(DocumentFormat::Xlsx, xlsx.to_vec())?,
                Some(spreadsheet.into()),
            )?,
        ],
    )?;
    history.set_library_task(library_task, true)?;
    history.begin(
        None,
        serde_json::from_value(json!({
            "prompt": "需回查引用", "model": "local", "attachments": [], "reply": "",
            "activities": [], "artifacts": [], "status": "Complete",
            "checkpoint": {
                "version": 1, "scope": 1, "deadline_ms": 0, "rounds": 0, "tools": 0,
                "tool_bytes": 0, "sent_images": [], "messages": [], "reply_len": 0,
                "library_sources": [[source_record.id, 0]]
            }
        }))?,
        &[],
    )?;
    let plugin = root.join("plugins/local-search");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("plugin.toml"),
        include_str!("../../../../plugins/local-search/plugin.toml"),
    )?;
    // Exercise the upgrade and first request for a previously archived copy.
    let db = rusqlite::Connection::open(History::path(root)?)?;
    db.execute_batch("ALTER TABLE turn_documents DROP COLUMN sha256;")?;
    let (base, stop, server) = start(root).await?;
    let phone = reqwest::Client::new();
    assert_eq!(
        fetch(&phone, &base, "/capabilities").await?["source_preview_ranges"],
        true
    );
    let tasks = fetch(&phone, &base, "/tasks").await?;
    let task_runs =
        |index: usize| format!("/tasks/{}", tasks["tasks"][index]["id"].as_str().unwrap());
    let original = fetch(&phone, &base, &task_runs(1)).await?;
    let citing = fetch(&phone, &base, &task_runs(0)).await?;
    let (_, token) = pair(&phone, &base, "查看原文的手机").await?;
    let run_id = original["runs"][0]["id"].as_str().unwrap();
    let detail: Value = phone
        .get(format!("{base}/runs/{run_id}"))
        .bearer_auth(&token)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(
        detail["document_attachments"],
        json!([
            {"number": 1, "format": "pdf"},
            {"number": 3, "format": "docx"},
            {"number": 4, "format": "xlsx"}
        ])
    );
    let request = |method: reqwest::Method, run: &Value, reference: &str, file: bool| {
        let token = if method == reqwest::Method::HEAD {
            KEY
        } else {
            &token
        };
        phone
            .request(
                method,
                format!(
                    "{base}/runs/{}/source",
                    run["runs"][0]["id"].as_str().unwrap()
                ),
            )
            .bearer_auth(token)
            .query(&[
                ("ref", reference),
                ("file", if file { "true" } else { "false" }),
            ])
    };
    let source = |run: &Value, reference: &str, file: bool| {
        request(reqwest::Method::GET, run, reference, file).send()
    };
    let json = |bytes: &[u8]| serde_json::from_slice::<Value>(bytes);
    let page = source(&original, "mocon-attachment:1/2", false)
        .await?
        .error_for_status()?;
    let page = json(&page.bytes().await?)?;
    assert_eq!(page["location"], json!({"kind": "page", "page": 12}));
    assert_eq!(page["text"], "[第 12 页] 合同原文");
    assert_eq!(page["preview"], true);
    let copy = source(&original, "mocon-attachment:1/2", true)
        .await?
        .error_for_status()?;
    assert_eq!(copy.headers()[header::CONTENT_TYPE], "application/pdf");
    assert_eq!(&copy.bytes().await?[..], pdf);
    let cell = source(&original, "mocon-attachment:2/1", false)
        .await?
        .error_for_status()?;
    let cell = json(&cell.bytes().await?)?;
    assert_eq!(
        cell["location"],
        json!({"kind":"cell","sheet":"采购] & 复核","cell":"B5001"})
    );
    assert_eq!(cell["preview"], false);
    for (reference, status) in [
        ("mocon-attachment:1/3", StatusCode::NOT_FOUND),
        ("mocon-attachment:1/0", StatusCode::BAD_REQUEST),
        ("mocon-attachment:2/1", StatusCode::NOT_FOUND),
    ] {
        assert_eq!(source(&original, reference, true).await?.status(), status);
    }
    let library = format!("mocon-library:{}/1/2", source_record.id);
    assert_eq!(
        source(&original, &library, false).await?.status(),
        StatusCode::NOT_FOUND
    );
    let digest = crate::eval_compare::sha256(pdf);
    let tag = format!("\"{digest}\"");
    let head = request(
        reqwest::Method::HEAD,
        &original,
        "mocon-attachment:1/2",
        true,
    )
    .header(header::RANGE, "bytes=0-4")
    .send()
    .await?;
    assert_eq!(head.status(), StatusCode::OK);
    assert_eq!(head.headers()[header::ETAG], tag);
    assert_eq!(head.headers()[header::ACCEPT_RANGES], "bytes");
    assert_eq!(
        head.headers()[header::CONTENT_LENGTH],
        pdf.len().to_string()
    );
    assert!(head.bytes().await?.is_empty());
    let saved_digest: String = db.query_row(
        "SELECT sha256 FROM turn_documents WHERE turn_id=?1 AND attachment=0",
        [source_record.id],
        |row| row.get(0),
    )?;
    assert_eq!(saved_digest, digest);
    for (reference, expected, mime) in [
        (
            "mocon-attachment:3/1",
            &docx[..],
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        ),
        (
            "mocon-attachment:4/1",
            &xlsx[..],
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        ),
    ] {
        let response = request(reqwest::Method::GET, &original, reference, true)
            .header(header::RANGE, "bytes=-16")
            .send()
            .await?;
        assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(response.headers()[header::CONTENT_TYPE], mime);
        assert_eq!(
            response.bytes().await?.as_ref(),
            &expected[expected.len() - 16..]
        );
    }

    let preview = || request(reqwest::Method::GET, &citing, &library, true);
    for (range, expected) in [
        ("bytes=4090-4102", 4090..4103),
        ("bytes=100000-", 100000..pdf.len()),
        ("bytes=-7", pdf.len() - 7..pdf.len()),
        (
            "bytes=100000-9999999999999999999999999999",
            100000..pdf.len(),
        ),
    ] {
        let copy = preview()
            .header(header::RANGE, range)
            .header(header::IF_RANGE, &tag)
            .send()
            .await?;
        assert_eq!(copy.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(copy.headers()[header::CONTENT_TYPE], "application/pdf");
        assert_eq!(copy.headers()[header::ETAG], tag);
        assert_eq!(copy.headers()[header::CACHE_CONTROL], "no-store");
        assert_eq!(
            copy.headers()[header::CONTENT_RANGE],
            format!(
                "bytes {}-{}/{}",
                expected.start,
                expected.end - 1,
                pdf.len()
            )
        );
        assert_eq!(copy.bytes().await?.as_ref(), &pdf[expected]);
    }
    let invalid = preview()
        .header(header::RANGE, "bytes=900000-")
        .send()
        .await?;
    assert_eq!(invalid.status(), StatusCode::RANGE_NOT_SATISFIABLE);
    assert_eq!(
        invalid.headers()[header::CONTENT_RANGE],
        format!("bytes */{}", pdf.len())
    );
    assert!(invalid.bytes().await?.is_empty());
    let changed = preview()
        .header(header::RANGE, "bytes=0-4")
        .header(header::IF_RANGE, "\"expired\"")
        .send()
        .await?;
    assert_eq!(changed.status(), StatusCode::OK);
    assert_eq!(changed.bytes().await?.as_ref(), pdf.as_slice());

    let direct = || {
        phone
            .get(format!("{base}/library/source"))
            .query(&[("ref", library.as_str()), ("file", "true")])
            .bearer_auth(KEY)
            .header(header::RANGE, "bytes=0-4")
    };
    let direct_copy = direct().send().await?;
    assert_eq!(direct_copy.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(direct_copy.bytes().await?.as_ref(), b"%PDF-");
    history.set_library_task(library_task, false)?;
    for response in [
        preview()
            .header(header::RANGE, "bytes=0-4")
            .header(header::IF_RANGE, &tag)
            .send()
            .await?,
        direct().send().await?,
    ] {
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert!(!response.headers().contains_key(header::ETAG));
    }
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(8), server).await???;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn opted_in_history_summarizes_once_and_reuses_it_after_restart() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let plugin = root.join("plugins/brief");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("plugin.toml"),
        "version=1\ntitle='长对话'\ndescription='整理早期会话'\ninstructions='继续任务'\nconversation_summary=true\n",
    )?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='fixture',tools=true}}]",
            listener.local_addr()?
        ),
    )?;
    let mut history = History::open(&History::path(root)?)?;
    history.prepare_edge()?;
    let turn = |prompt: &str, reply: &str, workflow: &str, files: Value| {
        serde_json::from_value(json!({
            "prompt":prompt,"reply":reply,"model":"local","workflow_id":workflow,
            "attachments":files,"activities":[],"artifacts":[],"status":"Complete"
        }))
    };
    let (task, _) = history.begin(
        None,
        turn("早期决定正文", "复检编号是 ST-904。", "brief", json!([]))?,
        &[],
    )?;
    history.begin(
        Some(task),
        turn(
            "附件授权资料",
            "边缘机内部报价。",
            "brief",
            json!(["private.pdf"]),
        )?,
        &[],
    )?;
    history.begin(
        Some(task),
        turn("另一个工作流", "另一范围的材料。", "other", json!([]))?,
        &[],
    )?;
    for index in 0..10 {
        let files = if index == 0 {
            json!(["recent.txt"])
        } else {
            json!([])
        };
        history.begin(
            Some(task),
            turn(&format!("最近提问 {index}"), "最近回复", "brief", files)?,
            &[],
        )?;
    }
    let task = history.edge_tasks(None, 1, false, None, None)?.remove(0).id;
    drop(history);

    let summaries = Arc::new(AtomicUsize::new(0));
    let calls = Arc::clone(&summaries);
    let provider = Router::new().route(
        "/v1/chat/completions",
        post(move |Json(body): Json<Value>| {
            let calls = Arc::clone(&calls);
            async move {
                let messages = body["messages"].as_array().unwrap();
                let summary_request = messages[0]["content"]
                    .as_str()
                    .unwrap()
                    .starts_with("整理同一任务");
                let text = if summary_request {
                    let attempt = calls.fetch_add(1, Ordering::Relaxed);
                    let input: Value =
                        serde_json::from_str(messages[1]["content"].as_str().unwrap()).unwrap();
                    let turns = input["turns"].as_array().unwrap();
                    assert_eq!(turns.len(), 1);
                    assert!(body["tools"].is_null());
                    if attempt == 1 {
                        assert_eq!(turns[0]["prompt"], "最近提问 1");
                        assert_eq!(input["previous_summary"], "早期已确认的复检编号为 ST-904。");
                        return Json(json!({"choices":[{"finish_reason":"length","message":{"content":"不完整"}}]}));
                    }
                    assert_eq!(attempt, 0);
                    assert_eq!(turns[0]["prompt"], "早期决定正文");
                    assert_eq!(turns[0]["reply"], "复检编号是 ST-904。");
                    "早期已确认的复检编号为 ST-904。"
                } else {
                    let prompt = messages.last().unwrap()["content"].as_str().unwrap();
                    if prompt.contains("独立任务") {
                        assert!(!prompt.contains("ST-904"));
                    } else {
                        assert!(prompt.contains("ST-904"));
                        assert!(
                            messages
                                .iter()
                                .any(|message| message["content"] == "最近提问 9")
                        );
                        assert!(
                            !messages
                                .iter()
                                .any(|message| message["content"] == "早期决定正文")
                        );
                    }
                    "已核对当前任务"
                };
                Json(
                    json!({"choices":[{"finish_reason":"stop","message":{"content":text}}],
                    "usage":{"prompt_tokens":10,"completion_tokens":5,"total_tokens":15}}),
                )
            }
        }),
    );
    let upstream = tokio::spawn(axum::serve(listener, provider).into_future());
    let phone = reqwest::Client::new();
    for (key, expected_summaries) in [
        ("summary-first", 1),
        ("summary-after-restart", 1),
        ("summary-update-fallback", 2),
    ] {
        let (base, stop, server) = start(root).await?;
        let result = mutate(
            &phone,
            &base,
            "/runs",
            key,
            Some(&json!({"task_id":task,"prompt":"继续复检","workflow":"brief"})),
            StatusCode::ACCEPTED,
        )
        .await?;
        let route = format!("/runs/{}", result["id"].as_str().unwrap());
        let complete = wait_for(&phone, &base, &route, "status", "complete").await?;
        assert_eq!(complete["reply"], "已核对当前任务");
        assert!(complete["activities"].to_string().contains("早期会话摘要"));
        assert_eq!(summaries.load(Ordering::Relaxed), expected_summaries);
        stop.send(()).unwrap();
        server.await??;
    }
    let (base, stop, server) = start(root).await?;
    let result = mutate(
        &phone,
        &base,
        "/runs",
        "unrelated",
        Some(&json!({"prompt":"独立任务","workflow":"brief"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let route = format!("/runs/{}", result["id"].as_str().unwrap());
    wait_for(&phone, &base, &route, "status", "complete").await?;
    assert_eq!(summaries.load(Ordering::Relaxed), 2);
    stop.send(()).unwrap();
    server.await??;
    upstream.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn regenerate_reply_only_uses_the_adopted_version_for_followups() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let plugin = root.join("plugins/conversation-navigation");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("conversation-navigation.toml"),
        include_str!("../../../../examples/conversation-navigation/conversation-navigation.toml"),
    )?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='fixture',tools=true}}]",
            listener.local_addr()?
        ),
    )?;
    let history_path = History::path(root)?;
    let (task, original) = {
        let mut history = History::open(&history_path)?;
        history.prepare_edge()?;
        let previous = serde_json::from_value(json!({
            "prompt":"背景是什么？", "model":"local", "status":"Complete",
            "reply":"质检背景", "attachments":[], "artifacts":[], "activities":[]
        }))?;
        let (task, _) = history.begin(None, previous, &[])?;
        let original = serde_json::from_value(json!({
            "prompt":"核对要求", "model":"local", "status":"Complete",
            "reply":"原版答复", "attachments":["要求.txt"], "artifacts":[], "activities":[]
        }))?;
        let attachment =
            run::Attachment::from_bytes("要求.txt".into(), "原始签字规则".as_bytes().to_vec())?;
        let (_, original) = history.begin(Some(task), original, &[attachment])?;
        (
            history.edge_tasks(None, 1, false, None, None)?.remove(0).id,
            history.edge_run_id(original.id)?.unwrap(),
        )
    };
    let provider = Router::new().route(
        "/v1/chat/completions",
        post(|Json(input): Json<Value>| async move {
            let messages = input["messages"].as_array().unwrap();
            let last = messages.last().unwrap();
            assert!(
                messages
                    .iter()
                    .any(|message| message["content"] == "质检背景")
            );
            assert!(
                messages
                    .iter()
                    .all(|message| message["content"] != "原版答复")
            );
            if last["role"] == "tool" {
                assert!(last["content"].as_str().unwrap().contains("原始签字规则"));
                return Json(
                    json!({"choices":[{"finish_reason":"stop","message":{"content":"候选答复"}}]}),
                );
            }
            if last["content"] == "继续核对" {
                assert!(
                    messages
                        .iter()
                        .any(|message| message["content"] == "候选答复")
                );
                assert_eq!(
                    messages
                        .iter()
                        .filter(|message| message["content"] == "核对要求")
                        .count(),
                    1
                );
                return Json(
                    json!({"choices":[{"finish_reason":"stop","message":{"content":"接续新版"}}]}),
                );
            }
            assert!(
                last["content"]
                    .as_str()
                    .unwrap()
                    .starts_with("核对要求\n\n本轮附件：")
            );
            assert!(
                input["tools"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|tool| tool["function"]["name"] != "draft_artifact")
            );
            Json(
                json!({"choices":[{"finish_reason":"tool_calls","message":{"tool_calls":[
                    {"id":"read","function":{"name":"read_attachment","arguments":"{\"index\":1}"}}
                ]}}]}),
            )
        }),
    );
    let upstream = tokio::spawn(axum::serve(listener, provider).into_future());
    let (base, stop, server) = start(root).await?;
    let client = reqwest::Client::new();
    let (_, token) = pair(&client, &base, "复核设备").await?;
    let original_path = format!("/runs/{original}");
    let action = |path: &str, kind: &str| {
        client
            .post(format!("{base}{path}/{kind}"))
            .bearer_auth(&token)
    };
    assert_eq!(
        fetch(&client, &base, &original_path).await?["regenerate_available"],
        true
    );
    let response = loopback::mutate(
        action(&original_path, "regenerate"),
        "new-version",
        None,
        StatusCode::ACCEPTED,
    )
    .await?;
    let candidate_path = format!("/runs/{}", response["id"].as_str().unwrap());
    assert_eq!(response["task_id"], task);
    let replay = loopback::mutate(
        action(&original_path, "regenerate"),
        "new-version",
        None,
        StatusCode::OK,
    )
    .await?;
    assert_eq!(replay["id"], response["id"]);
    let candidate = wait_for(&client, &base, &candidate_path, "status", "complete").await?;
    assert_eq!(candidate["reply"], "候选答复");
    assert_eq!(candidate["reply_selected"], false);
    assert_eq!(candidate["reply_select_available"], true);
    for path in [&candidate_path, &original_path] {
        assert_eq!(
            loopback::fetch(
                client
                    .get(format!("{base}{path}/source"))
                    .bearer_auth(&token)
                    .query(&[("ref", "mocon-attachment:1/1")])
            )
            .await?["text"],
            "原始签字规则"
        );
    }
    for (path, key) in [
        (&candidate_path, "adopt-first"),
        (&original_path, "restore"),
        (&candidate_path, "adopt-again"),
    ] {
        let selected =
            loopback::mutate(action(path, "select_reply"), key, None, StatusCode::OK).await?;
        assert_eq!(selected["reply_selected"], true);
        assert!(selected["reply_select_available"].is_null());
    }
    let followup = mutate(
        &client,
        &base,
        "/runs",
        "followup",
        Some(&json!({"task_id": task, "prompt":"继续核对"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let followup_id = followup["id"].as_str().unwrap();
    wait_for(
        &client,
        &base,
        &format!("/runs/{followup_id}"),
        "status",
        "complete",
    )
    .await?;
    let history = History::open_read_only(&history_path)?;
    let turn = history.edge_run(followup_id)?.unwrap().record.id;
    assert!(history.search_conversation(turn, "原版答复")?.is_empty());
    assert_eq!(
        history.search_conversation(turn, "候选答复")?[0].text,
        "候选答复"
    );
    let mut candidate = history
        .edge_run(response["id"].as_str().unwrap())?
        .unwrap()
        .record
        .turn;
    candidate.status = RunStatus::Running;
    let mut checkpoint = serde_json::to_value(candidate.checkpoint.as_ref().unwrap())?;
    assert_eq!(
        checkpoint
            .as_object_mut()
            .unwrap()
            .remove("alternative_reply"),
        Some(json!(true))
    );
    let attempted: run::portable::Progress = serde_json::from_value(json!({
        "epoch":1, "sequence":1, "text":"", "activities":[],
        "update":{"commit":{"checkpoint":checkpoint,"artifacts":[],"activities":[],"advance_reply":false}}
    }))?;
    assert!(
        attempted
            .apply(&mut candidate, &[], None, false, None, None)
            .is_err_and(|error| error.to_string().contains("执行节点修改了答复的只读范围"))
    );
    loopback::mutate(
        action(&original_path, "select_reply"),
        "late-choice",
        None,
        StatusCode::CONFLICT,
    )
    .await?;
    assert_eq!(
        fetch(&client, &base, &original_path).await?["reply"],
        "原版答复"
    );

    stop.send(()).unwrap();
    server.await??;
    upstream.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn phone_recalls_an_older_exchange_from_only_the_current_task() -> Result<()> {
    let prompt = "/复盘 SP-42 的复检安排";
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    fs::create_dir(root.join("plugins"))?;
    fs::write(root.join("plugin-sources.toml"), "sources = []")?;
    let listing = plugins::market::CATEGORIES
        .iter()
        .flat_map(|(_, entries)| *entries)
        .find(|listing| listing.id == "task-retrospective")
        .context("市场缺少任务复盘插件")?;
    plugins::market::install(root, listing).await?;
    let manifest = root.join("plugins/task-retrospective/plugin.toml");
    fs::write(
        &manifest,
        fs::read_to_string(&manifest)? + "\n[history_budget.local]\nreserve_tokens = 1024\n",
    )?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let config = format!(
        "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='fixture',tools=true,context_window=4096}}]",
        listener.local_addr()?
    );
    fs::write(root.join("models.toml"), &config)?;
    let (task_id, first_id, other_id, citation) = {
        let mut history = History::open(&History::path(root)?)?;
        history.prepare_edge()?;
        let mut add = |task,
                       prompt: &str,
                       reply: &str,
                       status: &str,
                       checkpoint: Value|
         -> Result<_> {
            let artifacts = if prompt == "保存复检记录" {
                json!([{"name":"复检.md", "content":"较早产物的完整正文"}])
            } else {
                json!([])
            };
            let turn = serde_json::from_value(
                json!({"prompt":prompt, "model":"local", "reply":reply,
                "attachments":[], "activities":[], "artifacts":artifacts, "status":status, "checkpoint":checkpoint}),
            )?;
            history.begin(task, turn, &[])
        };
        let line = "SP-42 复检定在周二上午。";
        let old_reply = format!("旧讨论\n{line}");
        let (task, first) = add(None, "确认复检计划", &old_reply, "Complete", Value::Null)?;
        for index in 0..11 {
            add(
                Some(task),
                if index == 1 {
                    "保存复检记录"
                } else {
                    "普通进度"
                },
                "继续整理。",
                "Complete",
                Value::Null,
            )?;
        }
        let (other, other_record) = add(
            None,
            "SP-42 私有任务",
            "SP-42 其他会话内容",
            "Complete",
            Value::Null,
        )?;
        add(Some(task), "中断", "SP-42 中断草稿", "Running", Value::Null)?;
        let mut run = Run {
            gateway: Gateway::new(model_gateway::Config::parse(&config)?)?,
            model: "local".into(),
            prompt: "受限来源".into(),
            context: Default::default(),
            workflow: None,
            attachments: vec![],
            history_path: None,
        };
        let mut restricted = serde_json::to_value(run.checkpoint(false)?)?;
        restricted["library_sources"] = json!([[other_record.id, 0]]);
        add(
            Some(task),
            "受限来源",
            "SP-42 已撤权资料",
            "Complete",
            restricted,
        )?;
        let installed = plugins::load(&root.join("plugins"));
        let mut workflow = plugins::workflow_by_id(&installed.workflows, "task-retrospective")
            .with_context(|| format!("任务复盘加载失败：{:?}", installed.errors))?;
        assert!(workflow.kind == plugins::WorkflowKind::Prompt && workflow.conversation_search);
        let (records, _) = history.browse_turns(task)?;
        run.prompt = prompt.into();
        run.context = run::context(records.iter(), Some(&workflow), &run.gateway, &run.model);
        run.workflow = Some(workflow.clone());
        let compact = serde_json::to_value(run.checkpoint(false)?)?;
        workflow.recent_turns = None;
        run.context = run::context(records.iter(), Some(&workflow), &run.gateway, &run.model);
        run.workflow = Some(workflow);
        let full = serde_json::to_value(run.checkpoint(false)?)?;
        assert_eq!(compact["history_artifacts"], full["history_artifacts"]);
        assert_eq!(full["messages"].as_array().unwrap().len(), 22);
        let (full, compact) = (
            serde_json::to_vec(&full["messages"])?.len(),
            serde_json::to_vec(&compact["messages"])?.len(),
        );
        assert!(compact < full);
        println!("Initial messages JSON: {full} -> {compact} bytes");
        let task_id = history
            .edge_tasks(None, 10, false, None, None)?
            .into_iter()
            .find(|entry| entry.row == task)
            .unwrap()
            .id;
        let first_id = history.edge_run_id(first.id)?.unwrap();
        assert_ne!(task, other);
        let reference = format!("mocon-conversation:{}/reply/2", first.id);
        (task_id, first_id, other_record.id, reference)
    };
    let returned = citation.clone();
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    let provider = Router::new().route("/v1/chat/completions", post(move |Json(body): Json<Value>| {
        counter.fetch_add(1, Ordering::SeqCst);
        let returned = returned.clone();
        async move {
            let messages = body["messages"].as_array().unwrap();
            let message = messages.last().unwrap();
            let answer = match message["tool_call_id"].as_str() {
                Some("recall") => {
                    let payload: Value = serde_json::from_str(message["content"].as_str().unwrap()).unwrap();
                    assert_eq!(payload["hits"], json!([{"citation":returned, "role":"reply", "line":2,
                        "text":"SP-42 复检定在周二上午。", "truncated":false}]));
                    json!({"finish_reason":"tool_calls", "message":{"tool_calls":[{
                        "id":"artifact", "function":{"name":run::READ_HISTORY_ARTIFACT, "arguments":"{\"number\":1}"}
                    }]}})
                }
                Some("artifact") => {
                    assert!(message["content"].as_str().unwrap().contains("较早产物的完整正文"));
                    json!({"finish_reason":"tool_calls", "message":{"tool_calls":[{
                        "id":"draft", "function":{"name":"draft_artifact", "arguments":json!({
                            "name":"任务复盘.md", "content":format!("安排变更见[原复检时间]({returned})。")
                        }).to_string()}
                    }]}})
                }
                Some("draft") => json!({"finish_reason":"stop", "message":{"content":format!("[复检时间]({returned})")}}),
                _ => {
                    assert_eq!(messages.len(), 8);
                    assert!(message["content"].as_str().unwrap().contains("[历史产物 1] \"复检.md\""));
                    assert!(!body.to_string().contains("周二上午"));
                    assert!(!body.to_string().contains("已撤权资料"));
                    assert!(!body.to_string().contains("较早产物的完整正文"));
                    assert!(body["tools"].as_array().unwrap().iter().any(|tool| tool["function"]["name"] == plugins::conversation_search::NAME));
                    json!({"finish_reason":"tool_calls", "message":{"tool_calls":[{
                        "id":"recall", "function":{"name":plugins::conversation_search::NAME, "arguments":"{\"keyword\":\"sp-42\"}"}
                    }]}})
                }
            };
            Json(json!({"choices":[answer]}))
        }
    }));
    let upstream = tokio::spawn(axum::serve(listener, provider).into_future());
    let (base, stop, server) = start(root).await?;
    let client = reqwest::Client::new();
    let run = mutate(
        &client,
        &base,
        "/runs",
        "conversation-recall",
        Some(&json!({
            "task_id":task_id, "generic":true, "prompt":prompt
        })),
        StatusCode::ACCEPTED,
    )
    .await?;
    let path = format!("/runs/{}", run["id"].as_str().unwrap());
    let review = wait_for(&client, &base, &path, "status", "waiting_input").await?;
    assert_eq!(review["workflow"], "task-retrospective");
    assert_eq!(review["question"]["review_artifacts"], json!([1]));
    assert_eq!(review["artifacts"][0]["name"], "任务复盘.md");
    assert!(
        review["artifacts"][0]["content"]
            .as_str()
            .unwrap()
            .contains(&citation)
    );
    mutate(
        &client,
        &base,
        &format!("{path}/answer"),
        "approve-retrospective",
        Some(&json!({"id":review["question"]["id"], "answer":{"action":"approve"}})),
        StatusCode::OK,
    )
    .await?;
    let done = wait_for(&client, &base, &path, "status", "complete").await?;
    assert_eq!(done["approved_artifacts"], json!([1]));
    assert_eq!(calls.load(Ordering::SeqCst), 4);
    let source = fetch(&client, &base, &format!("{path}/source?ref={citation}")).await?;
    assert_eq!(source["source_run_id"], first_id);
    assert_eq!(source["text"], "SP-42 复检定在周二上午。");
    assert_eq!(source["line"], 2);
    for invalid in [
        citation.replace("/2", "/1"),
        format!("mocon-conversation:{other_id}/reply/1"),
    ] {
        let response = client
            .get(format!("{base}{path}/source?ref={invalid}"))
            .bearer_auth(KEY)
            .send()
            .await?;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
    stop.send(()).unwrap();
    server.await??;
    upstream.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn installed_ui_review_delivers_both_screenshots_to_the_vision_route() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    fs::create_dir(root.join("plugins"))?;
    fs::write(root.join("plugin-sources.toml"), "sources = []")?;
    for id in [
        "ui-review",
        "research",
        "web-query",
        "deep-analysis",
        "multi-source-research",
        "draft",
    ] {
        let listing = plugins::market::CATEGORIES
            .iter()
            .flat_map(|(_, entries)| *entries)
            .find(|listing| listing.id == id)
            .with_context(|| format!("市场缺少 {id}"))?;
        plugins::market::install(root, listing).await?;
    }

    let listener = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='vision-fixture',tools=true,vision=true}}]",
            listener.local_addr()?
        ),
    )?;
    let mut attachments = Vec::new();
    let mut visual_parts = Vec::new();
    for (name, color) in [("旧版.png", [15, 90, 90]), ("新版.png", [30, 150, 150])] {
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(8, 8, image::Rgb(color))
            .write_to(&mut png, image::ImageFormat::Png)?;
        let encoded = STANDARD.encode(png.into_inner());
        visual_parts.push(json!({"type":"text","text":name}));
        visual_parts.push(json!({"type":"image_url","image_url":{"url":format!("data:image/png;base64,{encoded}")}}));
        attachments.push(json!({"name":name,"data_base64":encoded}));
    }
    let upstream = Router::new().route(
        "/v1/chat/completions",
        post(move |Json(body): Json<Value>| {
            let visual_parts = visual_parts.clone();
            async move {
                assert_eq!(body["model"], "vision-fixture");
                let messages = body["messages"].as_array().unwrap();
                let system = messages[0]["content"].as_str().unwrap();
                assert!(system.contains("截图编号、具体区域") && system.contains("待实测项"));
                let last = &messages.last().unwrap()["content"];
                let choice = if let Some(text) = last.as_str() {
                    assert!(text.contains("旧版.png") && text.contains("新版.png"));
                    let tool_calls: Vec<_> = (1..=2).map(|index| json!({
                        "id":format!("screenshot-{index}"), "type":"function",
                        "function":{"name":"read_attachment","arguments":json!({"index":index}).to_string()}
                    })).collect();
                    json!({"finish_reason":"tool_calls","message":{"tool_calls":tool_calls}})
                } else {
                    assert_eq!(last, &json!(visual_parts));
                    json!({"finish_reason":"stop","message":{"content":"新版主操作更醒目，悬停状态待实测。"}})
                };
                Json(json!({"choices":[choice]}))
            }
        }),
    );
    let mock = tokio::spawn(axum::serve(listener, upstream).into_future());
    let (base, stop, host) = start(root).await?;
    let client = reqwest::Client::new();
    let (_, device) = pair(&client, &base, "研究菜单测试设备").await?;
    let capabilities = loopback::fetch(
        client
            .get(format!("{base}/capabilities"))
            .bearer_auth(&device),
    )
    .await?;
    let menu: BTreeMap<_, _> = capabilities["workflows"]
        .as_array()
        .context("缺少工作流列表")?
        .iter()
        .map(|workflow| {
            (
                workflow["id"].as_str().unwrap(),
                workflow["research"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        menu,
        BTreeMap::from([
            ("deep-analysis", true),
            ("draft", false),
            ("multi-source-research", true),
            ("research", true),
            ("ui-review", true),
            ("web-query", true),
        ])
    );
    let submission =
        json!({"workflow":"ui-review","prompt":"对比新旧版主操作","attachments":attachments});
    let run = loopback::mutate(
        client.post(format!("{base}/runs")).bearer_auth(&device),
        "review-screenshots",
        Some(&submission),
        StatusCode::ACCEPTED,
    )
    .await?;
    let path = format!("/runs/{}", run["id"].as_str().unwrap());
    let done = wait_for(&client, &base, &path, "status", "complete").await?;
    assert_eq!(done["workflow"], "ui-review");
    assert_eq!(done["reply"], "新版主操作更醒目，悬停状态待实测。");
    stop.send(()).unwrap();
    host.await??;
    mock.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn local_video_workflow_is_hidden_and_cannot_take_remote_paths() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let plugin = root.join("plugins/local-video");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("plugin.toml"),
        include_str!("../../../../plugins/local-video/plugin.toml"),
    )?;
    let installed = plugins::load(&root.join("plugins"));
    assert_eq!(installed.workflows.len(), 1);
    assert!(installed.workflows[0].video_compositor().is_none());
    let (base, stop, host) = start(root).await?;
    let client = reqwest::Client::new();
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["workflows"],
        json!([])
    );
    mutate(
        &client,
        &base,
        "/runs",
        "local-video-path",
        Some(&json!({"workflow":"local-video","prompt":"剪辑视频「video.mp4」从 0 秒到 1 秒"})),
        StatusCode::BAD_REQUEST,
    )
    .await?;
    let error = mutate(
        &client,
        &base,
        "/runs",
        "automatic-local-video-path",
        Some(&json!({"prompt":"从视频「video.mp4」提取字幕"})),
        StatusCode::BAD_REQUEST,
    )
    .await?;
    assert_eq!(error["error"], "请在本机工作台或命令行处理视频");
    stop.send(()).unwrap();
    host.await??;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn calendar_event_replays_and_downloads_after_restart() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let plugin = root.join("plugins/calendar-event");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("plugin.toml"),
        include_str!("../../../../plugins/calendar-event/plugin.toml"),
    )?;
    let client = reqwest::Client::new();
    let (base, stop, host) = start(root).await?;
    let prompt = "安排日程：2026-12-07 15:30，时区 Asia/Shanghai，持续45分钟，现场评审";
    let request = json!({"prompt":prompt.replace("安排日程", "创建日程文件")});
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["workflows"][0]["kind"],
        "calendar-event"
    );
    mutate(
        &client,
        &base,
        "/runs",
        "calendar-unselected",
        Some(&json!({"prompt":prompt})),
        StatusCode::CONFLICT,
    )
    .await?;
    let run = mutate(
        &client,
        &base,
        "/runs",
        "calendar-event",
        Some(&request),
        StatusCode::ACCEPTED,
    )
    .await?;
    assert_eq!(run["model"], "");
    assert_eq!(run["workflow"], "calendar-event");
    assert_eq!(run["status"], "complete");
    assert_eq!(run["artifacts"], json!([{"name":"mocon-event.ics"}]));
    assert!(
        run["reply"]
            .as_str()
            .unwrap()
            .contains("2026-12-07 15:30:00 +08:00")
    );
    let route = format!("/runs/{}/artifacts/1", run["id"].as_str().unwrap());
    let response = client
        .get(format!("{base}{route}"))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        "text/calendar; charset=utf-8"
    );
    let bytes = response.bytes().await?;
    let ics = std::str::from_utf8(&bytes)?;
    assert!(ics.contains("DTSTART:20261207T073000Z\r\nDTEND:20261207T081500Z\r\n"));
    assert!(ics.contains("SUMMARY:现场评审\r\n"));
    let invalid = json!({
        "prompt":"创建日程文件：2027-03-14 02:30，时区 America/New_York，持续45分钟，演练",
    });
    mutate(
        &client,
        &base,
        "/runs",
        "calendar-invalid-dst",
        Some(&invalid),
        StatusCode::BAD_REQUEST,
    )
    .await?;
    stop.send(()).unwrap();
    host.await??;

    fs::rename(plugin, root.join("calendar-event"))?;
    let (base, stop, host) = start(root).await?;
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["workflows"],
        json!([])
    );
    let replay = mutate(
        &client,
        &base,
        "/runs",
        "calendar-event",
        Some(&request),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(run["id"], replay["id"]);
    assert_eq!(
        bytes,
        client
            .get(format!("{base}{route}"))
            .bearer_auth(KEY)
            .send()
            .await?
            .error_for_status()?
            .bytes()
            .await?
    );
    mutate(
        &client,
        &base,
        "/runs",
        "calendar-uninstalled",
        Some(&request),
        StatusCode::BAD_REQUEST,
    )
    .await?;
    stop.send(()).unwrap();
    host.await??;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn edge_selected_text_plugin_runs_without_model_and_replays_saved_output() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    plugins::native_file::install_test_text_tool(root)?;
    let client = reqwest::Client::new();
    let (base, stop, host) = start(root).await?;
    let prompt = "  请处理这段文字：项目评审\n保留第二行。  ";
    let request = json!({"workflow":"text-stats","prompt":prompt});
    let run = mutate(
        &client,
        &base,
        "/runs",
        "text-plugin",
        Some(&request),
        StatusCode::ACCEPTED,
    )
    .await?;
    assert_eq!(run["model"], "");
    assert_eq!(run["status"], "complete");
    assert_eq!(run["prompt"], prompt);
    assert_eq!(run["artifacts"][0]["content"], prompt);
    let route = format!("/runs/{}/artifacts/1", run["id"].as_str().unwrap());
    let response = client
        .get(format!("{base}{route}"))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        "text/plain; charset=utf-8"
    );
    assert_eq!(&response.bytes().await?[..], prompt.as_bytes());
    let invalid = json!({
        "workflow":"text-stats","prompt":prompt,
        "attachments":[{"name":"note.txt","text":"note"}],
    });
    mutate(
        &client,
        &base,
        "/runs",
        "text-plugin-with-file",
        Some(&invalid),
        StatusCode::BAD_REQUEST,
    )
    .await?;
    stop.send(()).unwrap();
    host.await??;

    std::fs::remove_file(root.join("plugins/text-stats/tool.wasm"))?;
    let (base, stop, host) = start(root).await?;
    let replay = mutate(
        &client,
        &base,
        "/runs",
        "text-plugin",
        Some(&request),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(replay["id"], run["id"]);
    assert_eq!(replay["artifacts"][0]["content"], prompt);
    stop.send(()).unwrap();
    host.await??;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_lut_download_needs_no_model() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let plugin = root.join("plugins/lut");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("plugin.toml"),
        include_str!("../../../../plugins/lut/plugin.toml"),
    )?;
    let (base, stop, host) = start(root).await?;
    let client = reqwest::Client::new();
    let prompt = " 请帮我生成一个黑白 LUT。\n";
    let request = json!({"prompt":prompt});
    let run = mutate(
        &client,
        &base,
        "/runs",
        "create-lut",
        Some(&request),
        StatusCode::ACCEPTED,
    )
    .await?;
    assert_eq!(run["status"], "complete");
    assert_eq!(run["model"], "");
    assert_eq!(run["workflow"], "lut");
    assert_eq!(run["prompt"], prompt);
    assert_eq!(run["artifacts"], json!([{"name": "mocon-monochrome.cube"}]));
    let replay = mutate(
        &client,
        &base,
        "/runs",
        "create-lut",
        Some(&request),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(run["id"], replay["id"]);
    let route = format!("/runs/{}/artifacts/1", run["id"].as_str().unwrap());
    let url = format!("{base}{route}");
    assert_eq!(
        client.get(&url).send().await?.status(),
        StatusCode::UNAUTHORIZED
    );
    let response = client
        .get(&url)
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        "application/octet-stream"
    );
    assert!(
        response.headers()[header::CONTENT_DISPOSITION]
            .to_str()?
            .ends_with("mocon-monochrome.cube")
    );
    let text = response.text().await?;
    let lines = text.lines().collect::<Vec<_>>();
    assert_eq!(lines.len(), 4 + 17_usize.pow(3));
    assert_eq!(lines[1], "LUT_3D_SIZE 17");
    assert_eq!(lines[4 + 16], "0.212600 0.212600 0.212600");
    assert_eq!(lines[4 + 16 * 17], "0.715200 0.715200 0.715200");
    assert_eq!(lines[4 + 16 * 17 * 17], "0.072200 0.072200 0.072200");

    let invalid = json!({"workflow":"lut","prompt":"生成冷调 LUT"});
    mutate(
        &client,
        &base,
        "/runs",
        "bad-look",
        Some(&invalid),
        StatusCode::BAD_REQUEST,
    )
    .await?;
    stop.send(()).unwrap();
    host.await??;

    fs::rename(plugin, root.join("lut"))?;
    let (base, stop, host) = start(root).await?;
    assert_eq!(
        client
            .get(format!("{base}{route}"))
            .bearer_auth(KEY)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?,
        text
    );
    stop.send(()).unwrap();
    host.await??;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_library_creation_and_plain_text_search_need_no_model() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let plugin = root.join("plugins/local-search");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("plugin.toml"),
        include_str!("../../../../plugins/local-search/plugin.toml"),
    )?;
    let (base, stop, host) = start(root).await?;
    let client = reqwest::Client::new();
    let mut attachments: Vec<_> = (1..MAX_LIBRARY_FILES)
        .map(|number| json!({"name":format!("备注{number}.txt"),"text":format!("工具清单 {number}")}))
        .collect();
    attachments.push(json!({"name":"交接.txt","text":"项目交接\nSP-42 周五复检。"}));
    let request =
        json!({"prompt":"请用附件创建名为「现场验收」的知识库", "attachments":attachments});
    let outcome = mutate(
        &client,
        &base,
        "/runs",
        "create-library",
        Some(&request),
        StatusCode::ACCEPTED,
    )
    .await?;
    assert_eq!(outcome["status"], "complete");
    assert_eq!(outcome["model"], "");
    let saved = outcome["attachments"].as_array().unwrap();
    assert_eq!(saved.len(), MAX_LIBRARY_FILES);
    assert_eq!(saved.last().unwrap(), "交接.txt");
    stop.send(()).unwrap();
    host.await??;
    let (base, stop, host) = start(root).await?;
    let repeated = mutate(
        &client,
        &base,
        "/runs",
        "create-library",
        Some(&request),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(repeated["id"], outcome["id"]);

    let result = client
        .post(format!("{base}/library/search"))
        .bearer_auth(KEY)
        .header("Content-Type", "text/plain; charset=utf-8")
        .body("帮我在资料库里找一下 SP-42。 ")
        .send()
        .await?
        .error_for_status()?
        .json::<Value>()
        .await?;
    let hits = result["hits"].as_array().context("缺少检索结果")?;
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["task"], "现场验收");
    let reference = hits[0]["citation"].as_str().context("缺少原文引用")?;
    let source = fetch(&client, &base, &format!("/library/source?ref={reference}")).await?;
    assert!(
        source["text"]
            .as_str()
            .unwrap()
            .contains("SP-42 周五复检。")
    );

    let mut recipe: Value = serde_json::from_str(include_str!(
        "../../../../prepared/recipes/library-first-source-1.0.0.json"
    ))?;
    recipe["id"] = json!("library-fallback-test");
    recipe["steps"].as_array_mut().unwrap().push(json!({
        "id":"backup", "tool":"mocon.library.search",
        "when":{"equals":[{"$input":"keyword"},"用备用索引"]},
        "arguments":{"keyword":"工具清单 42","limit":1}
    }));
    recipe["result"] = json!({"citation":{"$coalesce":[
        {"$step":["source","citation"]}, {"$step":["backup","hits",0,"citation"]}
    ]}});
    let package = format!("{base}/prepared/library-fallback-test/1.0.0");
    let payload = serde_json::to_vec(&recipe)?;
    let digest = format!("{:x}", Sha256::digest(&payload));
    let installed = client
        .put(&package)
        .bearer_auth(KEY)
        .header("x-mocon-package-sha256", &digest)
        .body(payload)
        .send()
        .await?;
    assert_eq!(
        installed.status(),
        StatusCode::CREATED,
        "{}",
        installed.text().await?
    );
    for (keyword, expected) in [
        ("SP-42", "SP-42 周五复检。"),
        ("用备用索引", "工具清单 42"),
        ("未收录的标题", ""),
    ] {
        let execution: Value = client
            .post(format!("{package}/run"))
            .bearer_auth(KEY)
            .header("x-mocon-package-sha256", &digest)
            .json(&json!({"keyword":keyword}))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let citation = &execution["result"]["citation"];
        if expected.is_empty() {
            assert!(citation.is_null(), "{execution}");
        } else {
            let citation = citation.as_str().context("流程缺少已选引用")?;
            let detail = fetch(&client, &base, &format!("/library/source?ref={citation}")).await?;
            assert_eq!(detail["text"], expected);
        }
    }

    let mut invalid = request.clone();
    invalid["prompt"] = json!("创建知识库：无效导入");
    invalid["attachments"][MAX_LIBRARY_FILES - 1] = json!({"name":"空白.txt","text":" "});
    mutate(
        &client,
        &base,
        "/runs",
        "bad-library",
        Some(&invalid),
        StatusCode::BAD_REQUEST,
    )
    .await?;
    let mut generic = request.clone();
    generic["generic"] = json!(true);
    mutate(
        &client,
        &base,
        "/runs",
        "ordinary-task-limit",
        Some(&generic),
        StatusCode::BAD_REQUEST,
    )
    .await?;
    let after = fetch(&client, &base, "/library/tasks").await?;
    assert_eq!(after["tasks"].as_array().unwrap().len(), 1);
    stop.send(()).unwrap();
    host.await??;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn paired_library_import_stages_a_full_batch_and_searches_its_scope() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let plugin = directory.path().join("plugins/local-search");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("plugin.toml"),
        include_str!("../../../../plugins/local-search/plugin.toml"),
    )?;
    let (base, stop, host) = start(directory.path()).await?;
    let client = reqwest::Client::new();
    let (_, token) = pair(&client, &base, "导入手机").await?;
    let older = mutate(
        &client, &base, "/runs", "older-library",
        Some(&json!({"prompt":"创建知识库：历史资料", "attachments":[{"name":"历史.txt","text":"POOL-49 旧记录"}]})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let caps = loopback::fetch(
        client
            .get(format!("{base}/capabilities"))
            .bearer_auth(&token),
    )
    .await?;
    assert_eq!(caps["max_library_files"], MAX_LIBRARY_FILES);
    assert_eq!(caps["library_site_export"], true);
    let mut uploads = Vec::new();
    for index in 0..MAX_LIBRARY_FILES {
        let contents = format!("批次记录\nPOOL-{index} 核对原件");
        let session = loopback::fetch(
            client
                .post(format!("{base}/upload-sessions"))
                .bearer_auth(&token)
                .json(&json!({
                    "library":true, "name":format!("记录{index}.txt"), "size":contents.len(),
                    "sha256":format!("{:x}", Sha256::digest(contents.as_bytes())),
                })),
        )
        .await?;
        let id = session["session_id"].as_str().context("缺少上传会话")?;
        let path = format!("{base}/upload-sessions/{id}");
        let progress = loopback::fetch(
            client
                .patch(format!("{path}?offset=0"))
                .bearer_auth(&token)
                .body(contents),
        )
        .await?;
        assert_eq!(progress["offset"], progress["size"]);
        let complete =
            loopback::fetch(client.post(format!("{path}/complete")).bearer_auth(&token)).await?;
        assert_eq!(complete["upload_id"], id);
        uploads.push(json!({"upload_id":id}));
    }
    let request = json!({"prompt":"创建知识库：手机验收","attachments":uploads});
    let tasks = fetch(&client, &base, "/tasks").await?;
    let advise = |request: &Value| {
        loopback::fetch(
            client
                .post(format!("{base}/workflow-recommendation"))
                .bearer_auth(&token)
                .json(request),
        )
    };
    let missing = advise(&json!({"prompt":request["prompt"]})).await?;
    assert_eq!(missing["status"], "clarify");
    assert!(
        missing["message"]
            .as_str()
            .unwrap()
            .contains("请选择 1–50 份资料")
    );
    let ready = advise(&request).await?;
    assert_eq!(ready["status"], "direct");
    assert!(ready.get("workflow").is_none());
    assert_eq!(fetch(&client, &base, "/tasks").await?, tasks);
    let submit = || {
        client
            .post(format!("{base}/runs"))
            .bearer_auth(&token)
            .header("Idempotency-Key", "paired-library-batch")
            .json(&request)
    };
    let saved = loopback::fetch(submit()).await?;
    assert_eq!(saved["status"], "complete");
    assert_eq!(saved["model"], "");
    assert_eq!(
        saved["attachments"].as_array().unwrap().len(),
        MAX_LIBRARY_FILES
    );
    assert_eq!(loopback::fetch(submit()).await?["id"], saved["id"]);
    let search = |scope: &Value| {
        client
            .post(format!("{base}/library/search"))
            .bearer_auth(&token)
            .query(&[("task_id", scope.as_str().unwrap())])
            .header("Content-Type", "text/plain; charset=utf-8")
            .body("POOL-49")
    };
    let matches = loopback::fetch(search(&saved["task_id"])).await?;
    let hits = matches["hits"].as_array().context("缺少检索结果")?;
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0]["file"], "记录49.txt");
    assert_eq!(
        loopback::fetch(search(&older["task_id"])).await?["hits"][0]["file"],
        "历史.txt"
    );
    let excerpt = loopback::fetch(
        client
            .get(format!("{base}/library/source"))
            .bearer_auth(&token)
            .query(&[("ref", hits[0]["citation"].as_str().unwrap())]),
    )
    .await?;
    assert!(
        excerpt["text"]
            .as_str()
            .unwrap()
            .contains("POOL-49 核对原件")
    );
    let task = saved["task_id"].as_str().context("缺少资料库任务标识")?;
    let describe = || {
        client
            .get(format!("{base}/tasks/{task}"))
            .bearer_auth(&token)
    };
    assert_eq!(
        loopback::fetch(describe()).await?["library_site_export"],
        true
    );
    let export = |instruction: &str| {
        client
            .post(format!("{base}/tasks/{task}/library/site"))
            .bearer_auth(&token)
            .header("Content-Type", "text/plain; charset=utf-8")
            .body(instruction.to_owned())
    };
    let response = export("请导出当前知识库为网页。")
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(
        response.headers()["content-type"],
        "text/html; charset=utf-8"
    );
    assert_eq!(
        response.headers()["content-disposition"],
        "attachment; filename=\"knowledge.html\""
    );
    assert_eq!(response.headers()["cache-control"], "no-store");
    let html = response.text().await?;
    let data = html
        .split_once(r#"<script id="data" type="application/json">"#)
        .and_then(|(_, payload)| payload.split_once("</script>"))
        .context("离线网页缺少正文快照")?
        .0;
    let (title, files): (String, Vec<(String, String)>) = serde_json::from_str(data)?;
    assert_eq!(title, "手机验收");
    assert_eq!(files.len(), MAX_LIBRARY_FILES);
    assert_eq!(
        files[49],
        ("记录49.txt".into(), "批次记录\nPOOL-49 核对原件".into())
    );
    assert!(!html.contains("旧记录"));
    assert_eq!(
        export("打开网页").send().await?.status(),
        StatusCode::BAD_REQUEST
    );
    client
        .put(format!("{base}/tasks/{task}/library"))
        .bearer_auth(KEY)
        .json(&json!({"included": false}))
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(
        loopback::fetch(describe()).await?["library_site_export"],
        false
    );
    assert_eq!(
        export("导出当前知识库为网页").send().await?.status(),
        StatusCode::NOT_FOUND
    );
    stop.send(()).unwrap();
    host.await??;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn phone_searches_approved_attachments_and_revokes_active_library_access() -> Result<()> {
    use run::{Document, DocumentFormat};

    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let plugin = root.join("plugins/local-search");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("plugin.toml"),
        include_str!("../../../../plugins/local-search/plugin.toml"),
    )?;
    let database = History::path(root)?;
    let pdf = b"%PDF-1.7\n%%EOF\n";
    {
        let mut history = History::open(&database)?;
        let mut save = |prompt: &str, file: Attachment| -> Result<()> {
            let turn = serde_json::from_value(
                json!({"prompt":prompt, "model":"local", "attachments":[file.name],
                "reply":"", "activities":[], "artifacts":[], "status":"Complete"}),
            )?;
            history.begin(None, turn, &[file])?;
            Ok(())
        };
        save(
            "公开验收",
            Attachment::from_document(
                "验收.pdf".into(),
                Document::new(DocumentFormat::Pdf, pdf.to_vec())?,
                Some("[第 7 页] SP-42 旧安排\n[第 12 页] 复检安排在周二，设备为 SP-42".into()),
            )?,
        )?;
        save(
            "只含设备编号",
            Attachment::from_bytes("货号.txt".into(), b"SP-42".to_vec())?,
        )?;
        save(
            "未授权",
            Attachment::from_bytes("私有.txt".into(), "SP-42 复检 私有内容".as_bytes().to_vec())?,
        )?;
    }
    let upstream = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='library-fixture',tools=true}}]",
            upstream.local_addr()?
        ),
    )?;
    let searched = Arc::new(Notify::new());
    let release = Arc::new(Notify::new());
    let gate = (Arc::clone(&searched), Arc::clone(&release));
    let provider = Router::new().route("/v1/chat/completions", post(move |Json(body): Json<Value>| {
        let gate = gate.clone();
        async move {
            let messages = body["messages"].as_array().unwrap();
            let last = messages.last().unwrap();
            let prompt = messages.iter().rev().find(|item| item["role"] == "user").unwrap()["content"].as_str().unwrap();
            let answer = if prompt == "普通续问" {
                assert!(!body.to_string().contains("历史答案标记"));
                json!({"finish_reason":"stop","message":{"content":"普通回复"}})
            } else if last["role"] == "tool" {
                assert!(last["content"].as_str().unwrap().contains("第 12 页"));
                if prompt == "等待撤权" {
                    gate.0.notify_one();
                    gate.1.notified().await;
                }
                json!({"finish_reason":"stop","message":{"content":"历史答案标记"}})
            } else {
                json!({"finish_reason":"tool_calls","message":{"tool_calls":[{
                    "id":"lookup","function":{"name":local_search::NAME,"arguments":"{\"keywords\":[\"SP-42\",\"复检\"]}"}
                }]}})
            };
            Json(json!({"choices":[answer]}))
        }
    }));
    let upstream = tokio::spawn(axum::serve(upstream, provider).into_future());
    let (base, stop, server) = start(root).await?;
    let phone = reqwest::Client::new();
    let (device, token) = pair(&phone, &base, "资料库手机").await?;
    let capabilities: Value = phone
        .get(format!("{base}/capabilities"))
        .bearer_auth(&token)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(capabilities["paired_library_search"], true);
    let tasks = fetch(&phone, &base, "/tasks").await?;
    let target = tasks["tasks"][2]["id"].as_str().unwrap();
    let partial = tasks["tasks"][1]["id"].as_str().unwrap();
    assert_eq!(tasks["tasks"][2]["in_library"], false);
    let grant = |id: &str, included: bool| {
        let request = phone
            .put(format!("{base}/tasks/{id}/library"))
            .bearer_auth(KEY)
            .header(header::CONTENT_TYPE, "application/json")
            .body(json!({"included":included}).to_string());
        async move {
            let response = request.send().await?.error_for_status()?;
            Ok::<Value, anyhow::Error>(serde_json::from_slice(&response.bytes().await?)?)
        }
    };
    assert_eq!(grant(target, true).await?["task"]["in_library"], true);
    assert_eq!(grant(target, true).await?["task"]["in_library"], true);
    grant(partial, true).await?;
    let list = fetch(&phone, &base, "/library/tasks").await?;
    assert_eq!(list["tasks"].as_array().unwrap().len(), 2);
    assert_eq!(
        phone
            .put(format!("{base}/tasks/{target}/library"))
            .bearer_auth(&token)
            .json(&json!({"included":false}))
            .send()
            .await?
            .status(),
        StatusCode::FORBIDDEN
    );
    let search = |query: Value| {
        let request = phone
            .post(format!("{base}/library/search"))
            .bearer_auth(&token)
            .header(header::CONTENT_TYPE, "application/json")
            .body(query.to_string());
        async move {
            let response = request.send().await?.error_for_status()?;
            Ok::<Value, anyhow::Error>(serde_json::from_slice(&response.bytes().await?)?)
        }
    };
    let terms = json!({"keywords":["sp-42", "复检"]});
    assert_eq!(
        search(json!({"keyword":"SP-42 复检"})).await?["hits"],
        json!([])
    );
    let result = search(terms.clone()).await?;
    let hit = &result["hits"][0];
    assert_eq!(result["hits"].as_array().unwrap().len(), 1);
    assert_eq!(hit["excerpt"]["line"], 2);
    assert!(hit["source_run_id"].is_string());
    let reference = hit["citation"].as_str().unwrap();
    let preview = format!("/library/source?ref={reference}");
    let metadata: Value = phone
        .get(format!("{base}{preview}"))
        .bearer_auth(&token)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(metadata["location"], json!({"kind":"page", "page":12}));
    let file = phone
        .get(format!("{base}{preview}&file=true"))
        .bearer_auth(&token)
        .header(header::RANGE, "bytes=0-4")
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(file.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(file.bytes().await?.as_ref(), &pdf[..5]);

    let completed = mutate(
        &phone,
        &base,
        "/runs",
        "library-complete",
        Some(&json!({"prompt":"查原文", "workflow":"local-search"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let finished = format!("/runs/{}", completed["id"].as_str().unwrap());
    assert_eq!(
        wait_for(&phone, &base, &finished, "status", "complete").await?["reply"],
        "历史答案标记"
    );
    let pending = mutate(
        &phone,
        &base,
        "/runs",
        "library-revoke",
        Some(&json!({"prompt":"等待撤权", "workflow":"local-search"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let pending = format!("/runs/{}", pending["id"].as_str().unwrap());
    tokio::time::timeout(Duration::from_secs(8), searched.notified()).await?;
    assert_eq!(grant(target, false).await?["task"]["in_library"], false);
    assert_eq!(
        phone
            .get(format!("{base}{preview}"))
            .bearer_auth(&token)
            .send()
            .await?
            .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(search(terms).await?["hits"], json!([]));
    phone
        .delete(format!("{base}/devices/{device}"))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(
        phone
            .post(format!("{base}/library/search"))
            .bearer_auth(&token)
            .json(&json!({"keyword":"SP-42"}))
            .send()
            .await?
            .status(),
        StatusCode::UNAUTHORIZED
    );
    release.notify_one();
    let failed = event_with(
        pin!(subscribe(&phone, &base, &pending).await?),
        "status",
        "failed",
    )
    .await?;
    assert!(failed["error"].as_str().unwrap().contains("移出资料库"));
    let followup = mutate(
        &phone,
        &base,
        "/runs",
        "library-followup",
        Some(&json!({"task_id":completed["task_id"], "prompt":"普通续问", "generic":true})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let followup = format!("/runs/{}", followup["id"].as_str().unwrap());
    assert_eq!(
        wait_for(&phone, &base, &followup, "status", "complete").await?["reply"],
        "普通回复"
    );
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(8), server).await???;
    upstream.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn phone_can_request_a_workflow_recommendation_without_starting_a_run() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let prior = "先检查销售表";
    let mut history = History::open(&History::path(root)?)?;
    history.begin(
        None,
        serde_json::from_value(json!({
            "prompt": prior, "model": "local", "attachments": [], "reply": "previous reply",
            "activities": [], "artifacts": [], "status": "Complete"
        }))?,
        &[],
    )?;
    drop(history);
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let plugin = root.join("plugins/intent");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("intent.toml"),
        format!(
            "version = 1\nendpoint = \"http://{}/v1/decide\"\n",
            listener.local_addr()?
        ),
    )?;
    let (base, stop, server) = start(root).await?;
    let client = reqwest::Client::new();
    let caps = fetch(&client, &base, "/capabilities").await?;
    assert_eq!(caps["workflows"], json!([]));
    assert_eq!(caps["workflow_recommendation"], true);
    let response = client
        .post(format!("{base}/workflow-recommendation"))
        .bearer_auth(KEY)
        .json(&json!({"prompt":"/复盘 检查原因"}))
        .send()
        .await?
        .error_for_status()?
        .json::<Value>()
        .await?;
    assert_eq!(response["status"], "uncertain");
    assert_eq!(response["market_suggestion"]["id"], "task-retrospective");
    assert!(response.get("workflow").is_none());
    assert!(!root.join("plugins/task-retrospective").exists());
    stop.send(()).unwrap();
    server.await??;
    let table = root.join("plugins/table-analysis");
    fs::create_dir_all(&table)?;
    fs::write(
        table.join("plugin.toml"),
        format!(
            "{}\ncommands = ['/table-audit']\n",
            include_str!("../../../../plugins/table-analysis/plugin.toml")
        ),
    )?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='command-fixture',tools=true}}]",
            listener.local_addr()?
        ),
    )?;
    let quotes = root.join("plugins/compare-quotes");
    fs::create_dir_all(&quotes)?;
    fs::write(
        quotes.join("plugin.toml"),
        include_str!("../../../../examples/compare-quotes/plugin.toml"),
    )?;
    for id in ["lut", "second-lut"] {
        let plugin = root.join("plugins").join(id);
        fs::create_dir_all(&plugin)?;
        fs::write(
            plugin.join("plugin.toml"),
            include_str!("../../../../plugins/lut/plugin.toml"),
        )?;
    }
    for index in 0..24 {
        let workflow = root.join(format!("plugins/customer-notice-{index}"));
        fs::create_dir_all(&workflow)?;
        fs::write(
            workflow.join("plugin.toml"),
            format!(
                "version = 1\ntitle = '客户汇总工具 {index}'\ndescription = '用于记录接手客户后的简短汇总说明'\ninstructions = '整理客户通知'{}",
                if index < 2 {
                    "\ncommands = ['/notice']"
                } else {
                    ""
                }
            ),
        )?;
    }
    for (id, flag) in [
        (
            "private-handoff",
            "model_invocable: true\ndisable-model-invocation: yes",
        ),
        ("private-checklist", "model_invocable: false"),
    ] {
        let skill = root.join("plugins").join(id);
        fs::create_dir_all(&skill)?;
        fs::write(
            skill.join("SKILL.md"),
            format!(
                "---\nname: {id}\ndescription: 接着按客户汇总表格 Excel 的汇总公式有什么区别 PRIVATE_SKILL_DESCRIPTION\n{flag}\n---\nMANUAL_REPORT_INSTRUCTIONS"
            ),
        )?;
    }
    let upstream = tokio::spawn(async move {
        axum::serve(
            listener,
            Router::new().route(
                "/v1/decide",
                post(move |Json(body): Json<Value>| async move {
                    let call = &body["calls"][0];
                    let labels = call["labels"].as_object().unwrap();
                    assert!(labels.len() <= 24 && labels.contains_key("workflow_table_analysis"));
                    let choice = match call["input"].as_str().unwrap() {
                        "接着按客户汇总表格" => {
                            assert_eq!(call["context"]["conversation"][0]["content"], prior);
                            assert!(
                                !labels
                                    .keys()
                                    .any(|label| label.starts_with("workflow_customer_notice"))
                            );
                            "workflow_table_analysis"
                        }
                        "Excel 的汇总公式有什么区别" => "none",
                        other => panic!("unexpected inference for {other}"),
                    };
                    let payload = body.to_string();
                    assert!(!payload.contains("private.csv") && !payload.contains("PRIVATE_VALUE"));
                    assert!(!payload.contains("previous reply"));
                    assert!(!payload.contains("private_handoff") && !payload.contains("private_checklist"));
                    assert!(!payload.contains("PRIVATE_SKILL_DESCRIPTION"));
                    Json(json!({"decisions": [{
                        "function": "valen.agents.tool-route.tool", "value": choice,
                        "confidence": 0.99, "calibrated": true, "abstained": false
                    }]}))
                }),
            ).route("/v1/chat/completions", post(|Json(body): Json<Value>| async move {
                let last = body["messages"].as_array().unwrap().last().unwrap()["content"].as_str().unwrap();
                if last == "核对客户交接" {
                    assert!(body["messages"][0]["content"].as_str().unwrap().contains("MANUAL_REPORT_INSTRUCTIONS"));
                } else {
                    assert!(last.starts_with('/'));
                }
                Json(json!({"choices":[{"finish_reason":"stop","message":{"content":"已运行指定任务"}}]}))
            })),
        )
        .await
    });
    let (base, stop, server) = start(root).await?;
    assert_eq!(
        client
            .get(format!("{base}/notifications"))
            .bearer_auth(KEY)
            .send()
            .await?
            .status(),
        StatusCode::NOT_FOUND
    );
    let caps = fetch(&client, &base, "/capabilities").await?;
    assert_eq!(caps["workflow_recommendation"], true);
    let manual: Vec<_> = caps["workflows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|workflow| workflow["manual_only"] == true)
        .cloned()
        .collect();
    assert_eq!(manual.len(), 2);
    let phone_menu = serde_json::from_value::<Vec<plugins::intent::Candidate>>(json!(manual))?;
    let result = IntentRouter::load(&plugin)?
        .recommend_menu("核对客户交接", None, &[], &phone_menu)
        .await?;
    assert_eq!(result.choice.into_json()["status"], "uncertain");
    let tasks = fetch(&client, &base, "/tasks").await?;
    let task = tasks["tasks"][0]["id"].as_str().unwrap();
    let (_, token) = pair(&client, &base, "手机推荐").await?;
    for (use_task, prompt, attachments, status, expected) in [
        (
            true,
            "接着按客户汇总表格",
            json!([]),
            StatusCode::OK,
            "clarify",
        ),
        (
            true,
            "接着按客户汇总表格",
            json!([{"name": "private.csv", "text": "customer,total\nPRIVATE_VALUE,10"}]),
            StatusCode::OK,
            "workflow",
        ),
        (
            true,
            "接着按客户汇总表格",
            json!([{"upload_id": "missing"}]),
            StatusCode::NOT_FOUND,
            "",
        ),
        (
            false,
            "按料号对比两份报价",
            json!([]),
            StatusCode::OK,
            "clarify",
        ),
        (
            true,
            "/TABLE-AUDIT 核对客户列",
            json!([]),
            StatusCode::OK,
            "clarify",
        ),
        (
            true,
            "/table-audit：核对客户列",
            json!([{"name":"input.csv", "text":"customer,total\nAlpha,5"}]),
            StatusCode::OK,
            "workflow",
        ),
        (
            false,
            "/notice 写通知",
            json!([]),
            StatusCode::OK,
            "uncertain",
        ),
        (
            false,
            "生成暖调 LUT",
            json!([]),
            StatusCode::OK,
            "uncertain",
        ),
        (false, "zzzzzzzzz", json!([]), StatusCode::OK, "uncertain"),
        (
            false,
            "Excel 的汇总公式有什么区别",
            json!([]),
            StatusCode::OK,
            "uncertain",
        ),
        (
            false,
            "生成 docx：本月复检报告",
            json!([]),
            StatusCode::OK,
            "uncertain",
        ),
    ] {
        let response = client
            .post(format!("{base}/workflow-recommendation"))
            .bearer_auth(&token)
            .header(header::CONTENT_TYPE, "application/json")
            .body(serde_json::to_vec(&json!({
                "task_id": use_task.then_some(task), "prompt": prompt, "attachments": attachments
            }))?)
            .send()
            .await?;
        assert_eq!(response.status(), status);
        let body: Value = serde_json::from_slice(&response.bytes().await?)?;
        if expected == "workflow" || expected == "clarify" {
            let workflow = if use_task {
                "table-analysis"
            } else {
                "compare-quotes"
            };
            assert_eq!(body["workflow"], workflow);
        }
        if status.is_success() {
            assert_eq!(body["status"], expected);
            if prompt.starts_with("生成 docx") {
                assert_eq!(body["market_suggestion"]["id"], "word-report");
            } else {
                assert!(body.get("market_suggestion").is_none());
            }
        }
    }
    assert_eq!(fetch(&client, &base, "/tasks").await?, tasks);
    assert_eq!(
        fetch(&client, &base, &format!("/tasks/{task}")).await?["runs"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let submit = |key: &str, input: Value| {
        client
            .post(format!("{base}/runs"))
            .bearer_auth(&token)
            .header("idempotency-key", key)
            .json(&input)
    };
    let ambiguous = submit(
        "ambiguous-command",
        json!({"prompt":"/notice 写通知", "generic":true}),
    )
    .send()
    .await?;
    assert_eq!(ambiguous.status(), StatusCode::BAD_REQUEST);
    assert!(ambiguous.text().await?.contains("对应多个工作流"));
    for (key, prompt, expected) in [
        ("duplicate-lut", "生成暖调 LUT", "生成 LUT (second-lut)"),
        (
            "missing-word",
            "生成 docx：本月复检报告",
            "请安装或启用「起草 Word 文档」工作流",
        ),
        (
            "missing-quotes",
            crate::plugins::quote::PROMPT,
            crate::plugins::quote::ATTACHMENTS,
        ),
    ] {
        let response = submit(key, json!({"prompt":prompt})).send().await?;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let problem: Value = response.json().await?;
        assert!(
            problem["error"].as_str().unwrap().contains(expected),
            "{problem}"
        );
    }
    assert_eq!(fetch(&client, &base, "/tasks").await?, tasks);
    for (key, input, expected) in [
        (
            "direct",
            json!({"prompt":"/Table-Audit：核对客户列", "generic":true,
            "attachments":[{"name":"input.csv", "text":"customer,total\nAlpha,5"}]}),
            json!("table-analysis"),
        ),
        (
            "boundary",
            json!({"prompt":"/table-audit-example 比较不同命令", "generic":true}),
            Value::Null,
        ),
        (
            "explicit",
            json!({"prompt":"/notice 写通知", "workflow":"customer-notice-1"}),
            json!("customer-notice-1"),
        ),
        (
            "manual-skill",
            json!({"prompt":"核对客户交接", "workflow":"private-handoff"}),
            json!("private-handoff"),
        ),
    ] {
        let response = submit(key, input.clone()).send().await?;
        assert_eq!(response.status(), StatusCode::ACCEPTED);
        let accepted: Value = response.json().await?;
        let route = format!("/runs/{}", accepted["id"].as_str().unwrap());
        let finished = wait_for(&client, &base, &route, "status", "complete").await?;
        assert_eq!(finished["workflow"], expected);
        assert_eq!(finished["prompt"], input["prompt"]);
    }
    let chosen: Value = submit(
        "chosen-lut",
        json!({"prompt":"生成暖调 LUT","workflow":"second-lut"}),
    )
    .send()
    .await?
    .error_for_status()?
    .json()
    .await?;
    assert_eq!(chosen["status"], "complete");
    assert_eq!(chosen["workflow"], "second-lut");
    assert_eq!(chosen["artifacts"], json!([{"name":"mocon-warm.cube"}]));
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(8), server).await???;
    upstream.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn phone_reconnects_and_replays_actions_without_restarting_the_wrong_run() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    {
        let mut desktop = History::open(&History::path(root)?)?;
        let turn = serde_json::from_value(json!({
            "prompt":"桌面旧任务", "model":"local", "attachments":[], "reply":"旧版存档",
            "activities":[], "artifacts":[], "status":"Complete"
        }))?;
        desktop.begin(None, turn, &[])?;
    }
    install_notifications(root)?;
    let upstream = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        directory.path().join("models.toml"),
        format!(
            "[providers.local]\nbase_url = \"http://{}/v1\"\n[routes]\nlocal = [{{provider = \"local\", model = \"edge-fixture\", tools = true}}]\n",
            upstream.local_addr()?,
        ),
    )?;
    let calls = Arc::new(AtomicUsize::new(0));
    let first_draft = Arc::new(Notify::new());
    let finish = Arc::new(Notify::new());
    let provider = Router::new().route("/v1/chat/completions", post({
        let calls = Arc::clone(&calls);
        let first_draft = Arc::clone(&first_draft);
        let finish = Arc::clone(&finish);
        move |Json(body): Json<Value>| {
            let count = calls.fetch_add(1, Ordering::Relaxed) + 1;
            let first_draft = Arc::clone(&first_draft);
            let finish = Arc::clone(&finish);
            async move {
                assert_eq!(body["model"], "edge-fixture");
                if count == 4 {
                    assert!(body["messages"].as_array().unwrap().iter().any(|message| {
                        message["role"] == "assistant" && message["content"] == "done"
                    }));
                }
                let stream = stream::once(async move {
                    if count == 1 { first_draft.notified().await; }
                    if count == 3 { finish.notified().await; }
                    let text = if count >= 3 {
                        "data: {\"choices\":[{\"delta\":{\"content\":\"done\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n"
                    } else if count == 2 {
                        "data: {\"choices\":[{\"delta\":{\"content\":\"second partial\"}}]}\n\n"
                    } else {
                        "data: {\"choices\":[{\"delta\":{\"content\":\"partial\"}}]}\n\n"
                    };
                    Ok::<_, Infallible>(text)
                });
                let body = if count >= 3 { Body::from_stream(stream) } else { Body::from_stream(futures_util::StreamExt::chain(stream, stream::pending())) };
                ([(header::CONTENT_TYPE, "text/event-stream")], body)
            }
        }
    })).route("/v1/models", get(|| async {
        Json(json!({"data":[{"id":"edge-fixture","context_window":65536,"max_output_tokens":4096}]}))
    }));
    let upstream_task = tokio::spawn(axum::serve(upstream, provider).into_future());

    let (base, stop, server) = start(directory.path()).await?;
    let phone = reqwest::Client::new();
    assert_eq!(
        phone.get(format!("{base}/tasks")).send().await?.status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        phone
            .get(format!("{base}/tasks"))
            .header(header::ORIGIN, "https://example.invalid")
            .bearer_auth(KEY)
            .send()
            .await?
            .status(),
        StatusCode::FORBIDDEN
    );
    assert!(History::execution_lock(&directory.path().join("execution.sqlite3")).is_err());
    let old_tasks = fetch(&phone, &base, "/tasks").await?;
    let old_task_id = old_tasks["tasks"][0]["id"].as_str().unwrap();
    let old_runs = fetch(&phone, &base, &format!("/tasks/{old_task_id}")).await?;
    let old_run_id = old_runs["runs"][0]["id"].as_str().unwrap();
    assert_eq!(
        fetch(&phone, &base, &format!("/runs/{old_run_id}")).await?["reply"],
        "旧版存档"
    );
    let capabilities = fetch(&phone, &base, "/capabilities").await?;
    assert_eq!(capabilities["default_model"], "local");
    assert_eq!(capabilities["model_route_diagnostics"], true);
    assert_eq!(capabilities["run_notifications"], true);
    let routes = fetch(&phone, &base, "/model-routes").await?;
    assert_eq!(routes["routes"]["local"][0]["provider"], "local");
    assert_eq!(routes["providers"]["local"]["attempts"], 0);
    let probe = phone
        .post(format!("{base}/model-probe"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(r#"{"provider":"local"}"#);
    assert_eq!(
        probe.try_clone().unwrap().send().await?.status(),
        StatusCode::UNAUTHORIZED
    );
    let result: Value = serde_json::from_slice(
        &probe
            .bearer_auth(KEY)
            .send()
            .await?
            .error_for_status()?
            .bytes()
            .await?,
    )?;
    assert_eq!(result["status"], 200);
    assert_eq!(result["state"], "http");
    let catalog: Value = phone
        .post(format!("{base}/model-probe"))
        .bearer_auth(KEY)
        .json(&json!({"provider": "local", "include_models": true}))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(catalog["models"], json!(["edge-fixture"]));
    assert_eq!(
        catalog["model_limits"]["edge-fixture"],
        json!({"context_window":65536,"max_output_tokens":4096})
    );
    assert_eq!(calls.load(Ordering::Relaxed), 0);

    let request =
        json!({"prompt":"核对附件", "attachments":[{"name":"notes.txt","text":"原始资料"}]});
    let accepted = mutate(
        &phone,
        &base,
        "/runs",
        "submit",
        Some(&request),
        StatusCode::ACCEPTED,
    )
    .await?;
    let id = accepted["id"].as_str().unwrap();
    let task = accepted["task_id"].as_str().unwrap();
    let route = format!("/runs/{id}");
    let cancel = format!("{route}/cancel");
    let resume = format!("{route}/resume");
    let replay = mutate(
        &phone,
        &base,
        "/runs",
        "submit",
        Some(&request),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(replay["id"], id);
    mutate(
        &phone,
        &base,
        "/runs",
        "submit",
        Some(&json!({"prompt":"另一任务"})),
        StatusCode::CONFLICT,
    )
    .await?;
    mutate(
        &phone,
        &base,
        "/runs",
        "another-key",
        Some(&request),
        StatusCode::CONFLICT,
    )
    .await?;
    let mut events = pin!(subscribe(&phone, &base, &route).await?);
    let initial = event_with(events.as_mut(), "status", "running").await?;
    assert_eq!(initial["draft"], "");
    first_draft.notify_one();
    let draft = event_with(events.as_mut(), "draft", "partial").await?;
    assert_eq!(draft["reply"], "");
    assert!(draft.get("checkpoint").is_none());
    assert_eq!(
        fetch(&phone, &base, "/notifications").await?["notifications"],
        json!([])
    );

    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(8), server).await???;
    assert!(
        tokio::time::timeout(Duration::from_secs(2), events.next())
            .await?
            .is_none()
    );
    let (base, stop, server) = start(directory.path()).await?;
    let phone = reqwest::Client::new();
    assert_eq!(
        fetch(&phone, &base, &format!("/tasks/{old_task_id}")).await?["runs"][0]["id"],
        old_run_id
    );
    let mut interrupted = pin!(subscribe(&phone, &base, &route).await?);
    assert_eq!(
        event_with(interrupted.as_mut(), "status", "interrupted").await?["id"],
        id
    );
    assert!(
        tokio::time::timeout(Duration::from_secs(2), interrupted.next())
            .await?
            .is_none()
    );
    assert_eq!(
        fetch(&phone, &base, &format!("/tasks/{task}")).await?["runs"][0]["id"],
        id
    );
    assert_eq!(
        mutate(
            &phone,
            &base,
            "/runs",
            "submit",
            Some(&request),
            StatusCode::OK
        )
        .await?["id"],
        id
    );

    mutate(&phone, &base, &resume, "resume-1", None, StatusCode::OK).await?;
    let mut resumed = pin!(subscribe(&phone, &base, &route).await?);
    event_with(resumed.as_mut(), "draft", "second partial").await?;
    assert_eq!(
        mutate(&phone, &base, &cancel, "cancel-1", None, StatusCode::OK).await?["status"],
        "stopped"
    );
    event_with(resumed.as_mut(), "status", "stopped").await?;
    assert_eq!(
        fetch(&phone, &base, "/notifications").await?["notifications"],
        json!([])
    );
    mutate(&phone, &base, &resume, "resume-2", None, StatusCode::OK).await?;
    assert_eq!(
        mutate(&phone, &base, &cancel, "cancel-1", None, StatusCode::OK).await?["status"],
        "running"
    );
    let mut resumed_again = pin!(subscribe(&phone, &base, &route).await?);
    event_with(resumed_again.as_mut(), "status", "running").await?;
    finish.notify_one();
    assert_eq!(
        event_with(resumed_again.as_mut(), "status", "complete").await?["reply"],
        "done"
    );
    assert!(
        tokio::time::timeout(Duration::from_secs(2), resumed_again.next())
            .await?
            .is_none()
    );
    assert_eq!(calls.load(Ordering::Relaxed), 3);
    let inbox = fetch(&phone, &base, "/notifications").await?;
    assert_eq!(inbox["next_after"], id);
    assert_eq!(inbox["notifications"].as_array().unwrap().len(), 1);
    assert_eq!(inbox["notifications"][0]["run_id"], id);
    assert_eq!(inbox["notifications"][0]["task_id"], task);
    assert!(inbox["notifications"][0]["completed_at"].as_i64().unwrap() > 0);

    let appended = mutate(
        &phone,
        &base,
        "/runs",
        "follow-up",
        Some(&json!({"task_id":task,"prompt":"接着上一轮"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    assert_eq!(appended["task_id"], task);
    assert_ne!(appended["id"], id);
    let follow_up = format!("/runs/{}", appended["id"].as_str().unwrap());
    wait_for(&phone, &base, &follow_up, "status", "complete").await?;
    assert_eq!(calls.load(Ordering::Relaxed), 4);
    let after = fetch(&phone, &base, &format!("/notifications?after={id}")).await?;
    assert_eq!(after["notifications"].as_array().unwrap().len(), 1);
    assert_eq!(after["notifications"][0]["run_id"], appended["id"]);
    assert_eq!(after["next_after"], appended["id"],);

    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(8), server).await???;
    let (base, stop, server) = start(root).await?;
    let replay = mutate(
        &phone,
        &base,
        "/runs",
        "submit",
        Some(&request),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(replay["status"], "complete");
    let inbox = fetch(&phone, &base, "/notifications").await?;
    assert_eq!(inbox["notifications"].as_array().unwrap().len(), 2);
    assert_eq!(calls.load(Ordering::Relaxed), 4);
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(8), server).await???;
    let history = History::open_read_only(&History::path(directory.path())?)?;
    let stored = history.edge_run(id)?.unwrap();
    assert_eq!(history.turns(stored.task)?.len(), 2);
    assert_eq!(
        history.attachment_text(stored.record.id, 0)?.as_deref(),
        Some("原始资料")
    );
    assert!(matches!(stored.record.turn.status, RunStatus::Complete));
    upstream_task.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn completion_stream_replays_paged_inbox_then_resumes_from_last_event() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    install_notifications(root)?;
    let mut history = History::open(&History::path(root)?)?;
    history.prepare_edge()?;
    let mut old = Vec::new();
    for index in 0..PAGE + 2 {
        let turn = serde_json::from_value(json!({
            "prompt": format!("已完成 {index}"), "model":"local", "attachments":[],
            "reply":"存档", "activities":[], "artifacts":[], "status":"Complete"
        }))?;
        old.push(history.begin(None, turn, &[])?.1);
    }
    let mut expected = Vec::new();
    for record in old.iter().rev() {
        history.save_job_update(record, Some(plugins::notifications::Policy::Standard))?;
        expected.push(history.edge_run_id(record.id)?.unwrap());
    }
    drop(history);
    // Exercise the original completion-only schema with live cursor history.
    rusqlite::Connection::open(History::path(root)?)?.execute_batch(
        "BEGIN;
         ALTER TABLE run_notifications RENAME TO current_run_notifications;
         CREATE TABLE run_notifications (
            id INTEGER PRIMARY KEY,
            turn_id INTEGER NOT NULL UNIQUE REFERENCES turns(id) ON DELETE CASCADE,
            completed_at INTEGER NOT NULL DEFAULT (unixepoch())
         );
         INSERT INTO run_notifications(id, turn_id, completed_at)
            SELECT id, turn_id, created_at FROM current_run_notifications;
         DROP TABLE current_run_notifications;
         COMMIT;",
    )?;
    let preview = History::open_read_only(&History::path(root)?)?.recent_notifications(false)?;
    assert_eq!(preview.len(), PAGE as usize);
    assert!(preview.iter().all(|item| !item.waiting));

    let upstream = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='notifications-fixture'}}]",
            upstream.local_addr()?
        ),
    )?;
    let provider = Router::new().route(
        "/v1/chat/completions",
        post(|| async {
            Json(json!({"choices":[{"finish_reason":"stop", "message":{"content":"实际完成"}}]}))
        }),
    );
    let upstream = tokio::spawn(axum::serve(upstream, provider).into_future());
    let phone = reqwest::Client::new();
    let (base, stop, server) = start(root).await?;
    assert_eq!(
        fetch(&phone, &base, "/capabilities").await?["notification_events"],
        true
    );
    assert_eq!(
        fetch(&phone, &base, "/capabilities").await?["notification_inbox"],
        true
    );
    let (_, token) = pair(&phone, &base, "通知收件箱").await?;
    let request = || {
        phone
            .get(format!("{base}/notifications/inbox"))
            .bearer_auth(&token)
    };
    assert_eq!(
        phone
            .get(format!("{base}/notifications/inbox"))
            .send()
            .await?
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        request()
            .query(&[("before", "unknown")])
            .send()
            .await?
            .status(),
        StatusCode::NOT_FOUND
    );
    let first = loopback::fetch(request()).await?;
    let mut entries = first["notifications"].as_array().unwrap().clone();
    assert_eq!(entries.len(), PAGE as usize);
    let before = first["next_before"].as_str().unwrap();
    let older = loopback::fetch(request().query(&[("before", before)])).await?;
    assert!(older["next_before"].is_null());
    entries.extend_from_slice(older["notifications"].as_array().unwrap());
    assert_eq!(
        entries
            .iter()
            .map(|notice| notice["run_id"].as_str().unwrap())
            .collect::<Vec<_>>(),
        expected
            .iter()
            .rev()
            .map(String::as_str)
            .collect::<Vec<_>>()
    );
    let open = |base: &str| {
        phone
            .get(format!("{base}/notifications/events"))
            .bearer_auth(KEY)
    };
    assert_eq!(
        open(&base)
            .header("last-event-id", "missing")
            .send()
            .await?
            .status(),
        StatusCode::NOT_FOUND
    );
    let response = open(&base).send().await?.error_for_status()?;
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    assert_eq!(response.headers()["x-accel-buffering"], "no");
    let mut events = Box::pin(sse_events(response));
    tokio::time::timeout(Duration::from_secs(8), async {
        for id in expected {
            let item = events.next().await.context("缺少补发通知")??;
            assert_eq!(item.event, "run_completed");
            assert_eq!(item.id, id);
        }
        Ok::<_, anyhow::Error>(())
    })
    .await??;
    let live = mutate(
        &phone,
        &base,
        "/runs",
        "live-notification",
        Some(&json!({"prompt":"在线完成"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let item = tokio::time::timeout(Duration::from_secs(8), events.next())
        .await?
        .context("缺少实时通知")??;
    assert_eq!(item.id, live["id"].as_str().unwrap());
    let notice: Value = serde_json::from_str(&item.data)?;
    assert_eq!(notice["task_id"], live["task_id"]);
    assert_eq!(
        fetch(&phone, &base, &format!("/runs/{}", item.id)).await?["reply"],
        "实际完成"
    );
    drop(events);

    let offline = mutate(
        &phone,
        &base,
        "/runs",
        "offline-notification",
        Some(&json!({"prompt":"断线期间完成"})),
        StatusCode::ACCEPTED,
    )
    .await?;
    let offline_id = offline["id"].as_str().unwrap();
    wait_for(
        &phone,
        &base,
        &format!("/runs/{offline_id}"),
        "status",
        "complete",
    )
    .await?;
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(8), server).await???;

    let (base, stop, server) = start(root).await?;
    let response = open(&base)
        .query(&[("after", "old-query")])
        .header("last-event-id", &item.id)
        .send()
        .await?
        .error_for_status()?;
    let mut events = Box::pin(sse_events(response));
    let replayed = tokio::time::timeout(Duration::from_secs(8), events.next())
        .await?
        .context("缺少断线期间的通知")??;
    assert_eq!(replayed.id, offline_id);
    assert!(
        tokio::time::timeout(Duration::from_millis(150), events.next())
            .await
            .is_err()
    );
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(8), server).await???;
    assert!(
        tokio::time::timeout(Duration::from_secs(2), events.next())
            .await?
            .is_none()
    );
    upstream.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn phone_receives_due_reminders_without_a_model_and_recovers_after_restart() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let plugin = root.join("plugins/scheduler");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("scheduler.toml"),
        include_str!("../../../../examples/scheduler/scheduler.toml"),
    )?;
    let phone = reqwest::Client::new();
    let due = scheduler::now()? + 3600;
    let settings =
        json!({"prompt":"周五前复检", "due_at":due, "interval_seconds":60, "reminder":true});
    let (base, stop, server) = start(root).await?;
    mutate(
        &phone,
        &base,
        "/schedules",
        "reminder",
        Some(&settings),
        StatusCode::CONFLICT,
    )
    .await?;
    stop.send(()).unwrap();
    server.await??;

    install_notifications(root)?;
    let (base, stop, server) = start(root).await?;
    assert_eq!(
        fetch(&phone, &base, "/capabilities").await?["schedule_reminders"],
        true
    );
    let plan = mutate(
        &phone,
        &base,
        "/schedules",
        "reminder",
        Some(&settings),
        StatusCode::CREATED,
    )
    .await?;
    assert_eq!(plan["reminder"], true);
    assert!(plan["model"].is_null());
    let route = format!("/schedules/{}", plan["id"].as_str().unwrap());
    let pause = mutate(
        &phone,
        &base,
        "/schedules",
        "to-pause",
        Some(&json!({"prompt":"已暂停的提醒", "due_at":due, "reminder":true})),
        StatusCode::CREATED,
    )
    .await?;
    phone
        .patch(format!(
            "{base}/schedules/{}",
            pause["id"].as_str().unwrap()
        ))
        .bearer_auth(KEY)
        .header("idempotency-key", "pause-reminder")
        .header(
            "if-match",
            format!("\"{}\"", pause["revision"].as_str().unwrap()),
        )
        .json(&json!({"action":"pause"}))
        .send()
        .await?
        .error_for_status()?;
    stop.send(()).unwrap();
    server.await??;

    // Emulate several missed intervals and an older workflow plan with an unavailable route.
    let db = History::path(root)?;
    let elapsed = scheduler::now()? - 190;
    {
        let mut history = History::open(&db)?;
        let old_workflow = serde_json::from_value(json!({
            "prompt":"普通计划", "model":"removed", "scope":1, "goal":false
        }))?;
        history.add_schedule(&old_workflow, elapsed - 1, 0)?;
        let sqlite = rusqlite::Connection::open(&db)?;
        sqlite.execute(
            "UPDATE schedules SET due_at = ?1 WHERE due_at = ?2",
            [elapsed, due],
        )?;
        sqlite.execute_batch(
            "CREATE TRIGGER fail_reminder BEFORE INSERT ON run_notifications
             BEGIN SELECT RAISE(ABORT, 'test notification write failure'); END;",
        )?;
        let plan = history
            .next_schedule(false, true, false)?
            .context("缺少到期提醒")?;
        assert!(
            history
                .begin_scheduled(&plan, scheduler::now()?, plan.input.reminder_turn()?, &[])
                .is_err()
        );
        assert_eq!(
            history.next_schedule(false, true, false)?.unwrap().due,
            Some(elapsed)
        );
        assert!(history.tasks()?.is_empty());
        sqlite.execute_batch("DROP TRIGGER fail_reminder;")?;
    }

    let (base, stop, server) = start(root).await?;
    let response = phone
        .get(format!("{base}/notifications/events"))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?;
    let mut notices = pin!(sse_events(response));
    let notice = tokio::time::timeout(Duration::from_secs(8), notices.next())
        .await?
        .context("缺少停机期间到期的提醒")??;
    let finished = fetch(&phone, &base, &format!("/runs/{}", notice.id)).await?;
    assert_eq!(finished["status"], "complete");
    assert_eq!(finished["prompt"], settings["prompt"]);
    assert_eq!(finished["activities"], json!([]));
    let plan = fetch(&phone, &base, &route).await?;
    assert_eq!(plan["last_run_id"], notice.id);
    let next_due = plan["due_at"].as_i64().unwrap();
    assert!(next_due > scheduler::now()? && (next_due - elapsed) % 60 == 0);
    stop.send(()).unwrap();
    server.await??;

    let (base, stop, server) = start(root).await?;
    let after = fetch(
        &phone,
        &base,
        &format!("/notifications?after={}", notice.id),
    )
    .await?;
    assert_eq!(after["notifications"], json!([]));
    assert_eq!(
        fetch(&phone, &base, "/tasks").await?["tasks"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let manual = || {
        phone
            .post(format!("{base}{route}/runs"))
            .bearer_auth(KEY)
            .header("idempotency-key", "run-reminder")
            .header(
                "if-match",
                format!("\"{}\"", plan["revision"].as_str().unwrap()),
            )
    };
    let run: Value = manual().send().await?.error_for_status()?.json().await?;
    assert_eq!(run["status"], "complete");
    assert_ne!(run["id"], finished["id"]);
    assert_eq!(
        manual()
            .send()
            .await?
            .error_for_status()?
            .json::<Value>()
            .await?["id"],
        run["id"]
    );
    assert_eq!(fetch(&phone, &base, &route).await?["due_at"], next_due);
    let history = fetch(&phone, &base, &format!("{route}/runs")).await?;
    assert_eq!(history["runs"].as_array().unwrap().len(), 2);
    assert_eq!(history["runs"][0]["trigger"], "manual");
    assert_eq!(history["runs"][1]["trigger"], "scheduled");
    stop.send(()).unwrap();
    server.await??;
    Ok(())
}

#[tokio::test]
async fn schedules_list_finds_the_next_eligible_plan_across_pages() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    install_notifications(root)?;
    let plugin = root.join("plugins/scheduler");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("scheduler.toml"),
        include_str!("../../../../examples/scheduler/scheduler.toml"),
    )?;
    let due = scheduler::now()? + 3_600;
    let reminder = scheduler::Input::reminder("检查机房")?;
    let history = History::open(&History::path(root)?)?;
    history.add_schedule(&reminder, due - 30, 0)?;
    history.pause_schedule(history.schedules()?[0].id, None)?;
    let mut model_plan = reminder.clone();
    model_plan.reminder = false;
    model_plan.model = "unconfigured".into();
    history.add_schedule(&model_plan, due - 10, 0)?;
    let mut named = reminder.clone();
    named.name = "最早到期的提醒".into();
    history.add_schedule(&named, due, 0)?;
    for index in 1..=PAGE {
        history.add_schedule(&reminder, due + index * 60, 0)?;
    }
    drop(history);

    let (base, stop, server) = start(root).await?;
    let client = reqwest::Client::new();
    let (_, device) = pair(&client, &base, "计划列表测试").await?;
    let list = || client.get(format!("{base}/schedules")).bearer_auth(&device);
    let first = loopback::fetch(list()).await?;
    let upcoming = &first["upcoming"];
    let id = upcoming["id"].as_str().context("缺少下一项计划")?;
    assert_eq!(
        upcoming,
        &json!({"id":id,"title":"最早到期的提醒","due_at":due})
    );
    let rows = first["schedules"].as_array().unwrap();
    assert_eq!(rows.len(), PAGE as usize);
    assert!(rows.iter().all(|item| item["id"] != id));
    let older =
        loopback::fetch(list().query(&[("before", first["next_before"].as_str().unwrap())]))
            .await?;
    assert!(older.get("upcoming").is_none());
    assert!(
        older["schedules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["id"] == id)
    );
    stop.send(()).unwrap();
    server.await??;
    Ok(())
}

#[tokio::test]
async fn calendar_reminders_keep_their_recurrence_after_restart() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    install_notifications(root)?;
    let plugin = root.join("plugins/scheduler");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("scheduler.toml"),
        include_str!("../../../../examples/scheduler/scheduler.toml"),
    )?;
    let tomorrow_noon = (scheduler::now()?.div_euclid(86400) + 1) * 86400 + 43200;
    let day = jiff::Timestamp::from_second(tomorrow_noon)?
        .to_zoned(jiff::tz::TimeZone::UTC)
        .weekday()
        .to_monday_one_offset();
    let settings = json!({
        "prompt": "按星期复检", "reminder": true,
        "calendar": {"timezone": "UTC", "time": "12:00", "weekdays": [day]}
    });
    let phone = reqwest::Client::new();
    let (base, stop, server) = start(root).await?;
    assert_eq!(
        fetch(&phone, &base, "/capabilities").await?["calendar_schedules"],
        true
    );
    assert_eq!(
        fetch(&phone, &base, "/capabilities").await?["calendar_schedule_preview"],
        true
    );
    let (_, device) = pair(&phone, &base, "日历预览测试").await?;
    let preview = || phone.post(format!("{base}/schedules/preview"));
    assert_eq!(
        preview().json(&settings["calendar"]).send().await?.status(),
        StatusCode::UNAUTHORIZED,
    );
    let sample =
        loopback::fetch(preview().bearer_auth(&device).json(&settings["calendar"])).await?;
    let occurrences = sample["occurrences"].as_array().context("缺少预览时间")?;
    assert_eq!(occurrences.len(), 3);
    let due = occurrences[0]["due_at"].as_i64().context("缺少首个时间")?;
    assert_eq!(due, tomorrow_noon);
    for (index, item) in occurrences.iter().enumerate() {
        assert_eq!(item["due_at"], due + index as i64 * 7 * 86400);
        assert!(
            item["local_time"]
                .as_str()
                .unwrap()
                .ends_with("12:00 +00:00")
        );
    }
    assert_eq!(
        preview()
            .bearer_auth(&device)
            .json(&json!({"timezone":"UTC","time":"12:00","weekdays":[]}))
            .send()
            .await?
            .status(),
        StatusCode::BAD_REQUEST,
    );
    assert_eq!(
        fetch(&phone, &base, "/schedules").await?["schedules"],
        json!([])
    );
    let mut invalid = settings.clone();
    invalid["due_at"] = json!(tomorrow_noon);
    mutate(
        &phone,
        &base,
        "/schedules",
        "mixed-rules",
        Some(&invalid),
        StatusCode::BAD_REQUEST,
    )
    .await?;
    let created = mutate(
        &phone,
        &base,
        "/schedules",
        "weekly-reminder",
        Some(&settings),
        StatusCode::CREATED,
    )
    .await?;
    assert_eq!(created["due_at"], due);
    assert_eq!(created["calendar"], settings["calendar"]);
    assert_eq!(created["interval_seconds"], 0);
    assert_eq!(
        fetch(&phone, &base, "/capabilities").await?["monthly_schedules"],
        true
    );
    let now = jiff::Timestamp::from_second(scheduler::now()?)?.to_zoned(jiff::tz::TimeZone::UTC);
    let this_month = now.date().first_of_month();
    let noon_on_last_day = |month: jiff::civil::Date| -> Result<i64> {
        Ok(month
            .last_of_month()
            .at(12, 0, 0, 0)
            .to_zoned(jiff::tz::TimeZone::UTC)?
            .timestamp()
            .as_second())
    };
    let next_month = if noon_on_last_day(this_month)? > now.timestamp().as_second() {
        this_month
    } else {
        this_month.checked_add(jiff::Span::new().months(1))?
    };
    let month_end = noon_on_last_day(next_month)?;
    let missed_month_end = noon_on_last_day(next_month.checked_sub(jiff::Span::new().months(3))?)?;
    let month_settings = json!({"prompt":"月末复检", "reminder":true,
        "calendar":{"timezone":"UTC", "time":"12:00", "month_day":31}});
    let mut mixed = month_settings.clone();
    mixed["calendar"]["weekdays"] = json!([1]);
    mutate(
        &phone,
        &base,
        "/schedules",
        "ambiguous-month",
        Some(&mixed),
        StatusCode::BAD_REQUEST,
    )
    .await?;
    let monthly = mutate(
        &phone,
        &base,
        "/schedules",
        "monthly-reminder",
        Some(&month_settings),
        StatusCode::CREATED,
    )
    .await?;
    assert_eq!(monthly["due_at"], month_end);
    assert_eq!(monthly["calendar"], month_settings["calendar"]);
    assert_eq!(
        mutate(
            &phone,
            &base,
            "/schedules",
            "monthly-reminder",
            Some(&month_settings),
            StatusCode::OK
        )
        .await?["id"],
        monthly["id"]
    );
    stop.send(()).unwrap();
    server.await??;

    // Simulate a device coming back online after missing several occurrences.
    let db = rusqlite::Connection::open(History::path(root)?)?;
    let cases = [
        (
            created,
            settings,
            tomorrow_noon,
            tomorrow_noon - 2 * 7 * 86400,
        ),
        (monthly, month_settings, month_end, missed_month_end),
    ];
    for (schedule, _, _, missed) in &cases {
        assert_eq!(db.execute(
            "UPDATE schedules SET due_at = ?1 WHERE id = (SELECT schedule FROM edge_schedules WHERE id = ?2)",
            rusqlite::params![missed, schedule["id"].as_str().unwrap()],
        )?, 1);
    }
    drop(db);
    let (base, stop, server) = start(root).await?;
    let response = phone
        .get(format!("{base}/notifications/events"))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?;
    let mut notices = pin!(sse_events(response));
    let mut notified = Vec::new();
    for _ in &cases {
        notified.push(
            tokio::time::timeout(Duration::from_secs(8), notices.next())
                .await?
                .context("缺少日历计划的补发提醒")??
                .id,
        );
    }
    for (schedule, settings, due, _) in cases {
        let route = format!("/schedules/{}", schedule["id"].as_str().unwrap());
        let advanced = fetch(&phone, &base, &route).await?;
        assert_eq!(advanced["due_at"], due);
        assert_eq!(advanced["calendar"], settings["calendar"]);
        assert!(notified.iter().any(|run| advanced["last_run_id"] == *run));
        assert_eq!(advanced["enabled"], true);
        let runs = fetch(&phone, &base, &format!("{route}/runs")).await?;
        assert_eq!(runs["runs"].as_array().unwrap().len(), 1);
        assert_eq!(runs["runs"][0]["trigger"], "scheduled");
    }
    stop.send(()).unwrap();
    server.await??;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn paired_phone_creates_and_receives_a_plain_text_reminder() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    install_notifications(root)?;
    let plugin = root.join("plugins/scheduler");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("scheduler.toml"),
        include_str!("../../../../examples/scheduler/scheduler.toml"),
    )?;
    let (base, stop, server) = start(root).await?;
    let client = reqwest::Client::new();
    let (_, token) = pair(&client, &base, "自然语言提醒").await?;
    let create = |text: &str| {
        client
            .post(format!("{base}/schedules"))
            .bearer_auth(&token)
            .header("content-type", "text/plain; charset=utf-8")
            .header("idempotency-key", "plain-reminder")
            .body(text.to_owned())
    };
    assert_eq!(
        create("提醒我明天九点复检").send().await?.status(),
        StatusCode::BAD_REQUEST
    );
    let response = create("两秒后提醒我复检样件").send().await?;
    assert_eq!(response.status(), StatusCode::CREATED);
    let saved: Value = response.json().await?;
    assert_eq!(saved["prompt"], "复检样件");
    assert_eq!(saved["reminder"], true);
    assert!(saved["model"].is_null());
    let repeated = create("两秒后提醒我复检样件").send().await?;
    assert_eq!(repeated.status(), StatusCode::OK);
    let repeated: Value = repeated.json().await?;
    assert_eq!(repeated["id"], saved["id"]);
    assert_eq!(
        create("两秒后提醒我换个内容").send().await?.status(),
        StatusCode::CONFLICT
    );

    let response = client
        .get(format!("{base}/notifications/events"))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?;
    let mut notices = pin!(sse_events(response));
    let notice = tokio::time::timeout(Duration::from_secs(10), notices.next())
        .await?
        .context("未收到到期提醒")??;
    let inbox = loopback::fetch(
        client
            .get(format!("{base}/notifications/inbox"))
            .bearer_auth(&token),
    )
    .await?;
    assert_eq!(inbox["notifications"][0]["run_id"], notice.id);
    let run = loopback::fetch(
        client
            .get(format!("{base}/runs/{}", notice.id))
            .bearer_auth(&token),
    )
    .await?;
    assert_eq!(run["prompt"], "复检样件");
    assert_eq!(run["status"], "complete");
    let plan_url = format!("{base}/schedules/{}", saved["id"].as_str().unwrap());
    let plan = loopback::fetch(client.get(&plan_url).bearer_auth(&token)).await?;
    assert!(plan["due_at"].is_null());
    assert_eq!(plan["last_run_id"], notice.id);
    let history =
        loopback::fetch(client.get(format!("{plan_url}/runs")).bearer_auth(&token)).await?;
    assert_eq!(history["runs"].as_array().unwrap().len(), 1);
    stop.send(()).unwrap();
    server.await??;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn opted_in_phones_get_private_push_for_a_saved_reminder() -> Result<()> {
    let root = tempfile::tempdir()?;
    install_notifications(root.path())?;
    let scheduler = root.path().join("plugins/scheduler");
    fs::create_dir_all(&scheduler)?;
    fs::write(
        scheduler.join("scheduler.toml"),
        include_str!("../../../../examples/scheduler/scheduler.toml"),
    )?;
    let (record, mut pushes) = mpsc::channel(2);
    let fcm_record = record.clone();
    let apple = TcpListener::bind("127.0.0.1:0").await?;
    let endpoint = format!("http://{}", apple.local_addr()?);
    let receiving = Router::new().route("/3/device/{token}", post(
        move |axum::extract::Path(token): axum::extract::Path<String>, headers: HeaderMap, Json(payload): Json<Value>| {
            let record = record.clone();
            async move {
                let _ = record.send((token, headers, payload)).await;
                StatusCode::OK
            }
        },
    )).route("/fcm", post(move |headers: HeaderMap, Json(payload): Json<Value>| {
        let record = fcm_record.clone();
        async move {
            let _ = record.send(("fcm".to_owned(), headers, payload)).await;
            (StatusCode::NOT_FOUND, Json(json!({"error":{"details":[{
                "@type":"type.googleapis.com/google.firebase.fcm.v1.FcmError", "errorCode":"UNREGISTERED"
            }]}})))
        }
    }));
    let apple = tokio::spawn(async move { axum::serve(apple, receiving).await });
    let mut host = Host::open(root.path().to_owned())?;
    host.apns = Some(plugins::notifications::Apns::fixture(endpoint.clone()));
    host.fcm = Some(plugins::notifications::Fcm::fixture(format!(
        "{endpoint}/fcm"
    )));
    let (base, stop, server) = loopback::start_host(host, KEY).await?;
    let client = reqwest::Client::new();
    let (device, auth) = pair(&client, &base, "已配对 iPhone").await?;
    let register = |auth: &str, token: &str| {
        client
            .post(format!("{base}/notifications/apns"))
            .bearer_auth(auth)
            .json(&json!({"token": token}))
    };
    assert_eq!(
        register(KEY, "0123").send().await?.status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        register(&auth, "../bad").send().await?.status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["apns_notifications"],
        true
    );
    assert_eq!(
        loopback::fetch(register(&auth, &"AB".repeat(32))).await?["registered"],
        true
    );
    let (android, android_auth) = pair(&client, &base, "已配对 Android").await?;
    let register_fcm = |auth: &str, token: &str| {
        client
            .post(format!("{base}/notifications/fcm"))
            .bearer_auth(auth)
            .json(&json!({"token": token}))
    };
    assert_eq!(
        register_fcm(KEY, "phone:sample_token")
            .send()
            .await?
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        register_fcm(&android_auth, "bad token")
            .send()
            .await?
            .status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["fcm_notifications"],
        true
    );
    assert_eq!(
        loopback::fetch(register_fcm(&android_auth, "phone:sample_token")).await?["registered"],
        true
    );
    let (_, other) = pair(&client, &base, "未订阅的设备").await?;
    let create = client
        .post(format!("{base}/schedules"))
        .bearer_auth(&other)
        .header("content-type", "text/plain; charset=utf-8")
        .header("idempotency-key", "push-reminder")
        .body("两秒后提醒我核对离岸订单");
    assert_eq!(create.send().await?.status(), StatusCode::CREATED);
    let mut delivered = BTreeMap::new();
    for _ in 0..2 {
        let (token, headers, payload) =
            tokio::time::timeout(Duration::from_secs(10), pushes.recv())
                .await?
                .context("缺少系统推送请求")?;
        assert!(delivered.insert(token, (headers, payload)).is_none());
    }
    let (headers, payload) = delivered
        .remove(&"ab".repeat(32))
        .context("缺少 APNs 请求")?;
    assert_eq!(headers["apns-topic"], "ai.agentex.mocon.iphone");
    assert_eq!(headers["apns-push-type"], "alert");
    assert_eq!(
        payload,
        json!({"aps":{"alert":{"title":"Mocon","body":"你有新的任务通知"}},"mocon_inbox":true})
    );
    let (headers, payload) = delivered.remove("fcm").context("缺少 FCM 请求")?;
    assert_eq!(headers[header::AUTHORIZATION], "Bearer mock-fcm-access");
    assert_eq!(
        payload,
        json!({"message":{"token":"phone:sample_token","data":{"mocon_inbox":"1"},
        "android":{"priority":"HIGH","ttl":"0s","collapse_key":"mocon-inbox"}}})
    );
    let db = History::open_read_only(&History::path(root.path())?)?;
    tokio::time::timeout(Duration::from_secs(4), async {
        while !db.push_devices(crate::store::PushKind::Fcm)?.is_empty() {
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
        Ok::<_, anyhow::Error>(())
    })
    .await??;
    loopback::fetch(register_fcm(&android_auth, "phone:new_token")).await?;
    loopback::fetch(
        client
            .delete(format!("{base}/devices/{android}"))
            .bearer_auth(KEY),
    )
    .await?;
    assert!(db.push_devices(crate::store::PushKind::Fcm)?.is_empty());
    let inbox = loopback::fetch(
        client
            .get(format!("{base}/notifications/inbox"))
            .bearer_auth(&auth),
    )
    .await?;
    assert_eq!(inbox["notifications"][0]["title"], "核对离岸订单");
    assert_eq!(
        loopback::fetch(register(&auth, "")).await?["registered"],
        false
    );
    loopback::fetch(register(&auth, &"cd".repeat(32))).await?;
    loopback::fetch(
        client
            .delete(format!("{base}/devices/{device}"))
            .bearer_auth(KEY),
    )
    .await?;
    assert_eq!(
        register(&auth, "0123").send().await?.status(),
        StatusCode::UNAUTHORIZED
    );
    stop.send(()).unwrap();
    server.await??;
    assert!(
        History::open_read_only(&History::path(root.path())?)?
            .push_devices(crate::store::PushKind::Apns)?
            .is_empty()
    );
    apple.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn paired_devices_manage_reminders_with_version_checks() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    install_notifications(root)?;
    let plugin = root.join("plugins/scheduler");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("scheduler.toml"),
        include_str!("../../../../examples/scheduler/scheduler.toml"),
    )?;
    let due = scheduler::now()? + 3600;
    let workflow = serde_json::from_value(
        json!({"prompt":"管理员计划", "model":"fixture", "goal":false, "scope":0}),
    )?;
    History::open(&History::path(root)?)?.add_schedule(&workflow, due, 0)?;
    let (base, stop, server) = start(root).await?;
    let phone = reqwest::Client::new();
    let (_, token) = pair(&phone, &base, "手机计划管理").await?;
    let plans = loopback::fetch(phone.get(format!("{base}/schedules")).bearer_auth(&token)).await?;
    let original = &plans["schedules"][0];
    let path = format!("{base}/schedules/{}", original["id"].as_str().unwrap());
    let tag = |plan: &Value| format!("\"{}\"", plan["revision"].as_str().unwrap());
    let settings = json!({"prompt":"月底盘点", "reminder":true,
        "calendar":{"timezone":"UTC", "time":"09:00", "month_day":31}});
    let create = || phone.post(format!("{base}/schedules")).bearer_auth(&token);
    let replace = json!({"action":"replace", "settings":settings});
    let run_now = format!("{path}/runs");
    for (index, (request, data)) in [
        (create(), Some(json!({"prompt":"模型计划", "due_at":due}))),
        (
            phone
                .patch(&path)
                .header(header::IF_MATCH, tag(original))
                .bearer_auth(&token),
            Some(replace),
        ),
        (
            phone
                .delete(&path)
                .header(header::IF_MATCH, tag(original))
                .bearer_auth(&token),
            None,
        ),
        (
            phone
                .post(&run_now)
                .header(header::IF_MATCH, tag(original))
                .bearer_auth(&token),
            None,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        loopback::mutate(
            request,
            &format!("forbidden-plan-{index}"),
            data.as_ref(),
            StatusCode::FORBIDDEN,
        )
        .await?;
    }
    let reminder = loopback::mutate(
        create(),
        "mobile-reminder",
        Some(&settings),
        StatusCode::CREATED,
    )
    .await?;
    let path = format!("{base}/schedules/{}", reminder["id"].as_str().unwrap());
    let edit = || {
        phone
            .patch(&path)
            .header(header::IF_MATCH, tag(&reminder))
            .bearer_auth(&token)
    };
    let mut converted = settings.clone();
    converted["reminder"] = json!(false);
    loopback::mutate(
        edit(),
        "try-convert",
        Some(&json!({"action":"replace", "settings":converted})),
        StatusCode::FORBIDDEN,
    )
    .await?;
    let pause = json!({"action":"pause"});
    let paused = loopback::mutate(edit(), "pause-reminder", Some(&pause), StatusCode::OK).await?;
    assert_eq!(paused["enabled"], false);
    assert_eq!(
        loopback::mutate(edit(), "pause-reminder", Some(&pause), StatusCode::OK).await?,
        paused
    );
    loopback::mutate(
        edit(),
        "stale-reminder",
        Some(&pause),
        StatusCode::PRECONDITION_FAILED,
    )
    .await?;
    let delivered = loopback::mutate(
        phone
            .post(format!("{path}/runs"))
            .header(header::IF_MATCH, tag(&paused))
            .bearer_auth(&token),
        "remind-now",
        None,
        StatusCode::OK,
    )
    .await?;
    let history = loopback::fetch(phone.get(format!("{path}/runs")).bearer_auth(&token)).await?;
    assert_eq!(history["runs"][0]["id"], delivered["id"]);
    assert_eq!(history["runs"][0]["trigger"], "manual");
    assert_eq!(delivered["prompt"], "月底盘点");
    stop.send(()).unwrap();
    server.await??;
    Ok(())
}

#[tokio::test]
async fn schedule_failure_history_filters_before_pagination_and_keeps_reasons() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let plugin = root.join("plugins/scheduler");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("scheduler.toml"),
        include_str!("../../../../examples/scheduler/scheduler.toml"),
    )?;
    let upstream = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.fixture]\nbase_url='http://{}/v1'\n[routes]\nfixture=[{{provider='fixture',model='fixture'}}]",
            upstream.local_addr()?,
        ),
    )?;
    let model = tokio::spawn(axum::serve(upstream, Router::new().route(
        "/v1/chat/completions",
        post(|| async { Json(json!({"choices":[{"finish_reason":"stop","message":{"content":"重试已完成"}}]})) }),
    )).into_future());
    let now = scheduler::now()?;
    let mut history = History::open(&History::path(root)?)?;
    for prompt in ["其他计划", "巡检计划"] {
        let input = serde_json::from_value(
            json!({"prompt":prompt,"model":"fixture","goal":false,"scope":0}),
        )?;
        history.add_schedule(&input, now + 3600, 3600)?;
        let schedule = history.schedules()?.remove(0);
        let limit = if prompt == "巡检计划" {
            2 * (PAGE + 2) + 1
        } else {
            1
        };
        for index in 0..limit {
            let status = if index % 2 != 0 || prompt == "其他计划" {
                RunStatus::Failed(format!("{prompt}失败 {index}"))
            } else if index % 4 == 0 {
                RunStatus::Complete
            } else {
                RunStatus::Stopped
            };
            let files = if prompt == "巡检计划" && index == limit - 2 {
                vec![Attachment::from_bytes(
                    "evidence.txt".into(),
                    "巡检原始附件".as_bytes().to_vec(),
                )?]
            } else {
                Vec::new()
            };
            let turn = serde_json::from_value(json!({"prompt":prompt,"model":"fixture",
                "attachments":files.iter().map(|file| &file.name).collect::<Vec<_>>(),
                "reply":"","activities":[],"artifacts":[],"status":status}))?;
            history.begin_manual_schedule(schedule.id, now + index, turn, &files)?;
        }
    }
    drop(history);

    let (base, stop, server) = start(root).await?;
    let client = reqwest::Client::new();
    let (_, phone) = pair(&client, &base, "计划失败查询设备").await?;
    let request = |path: &str| client.get(format!("{base}{path}")).bearer_auth(&phone);
    let plans = loopback::fetch(request("/schedules")).await?;
    let plans = plans["schedules"].as_array().context("缺少计划")?;
    let path = |prompt: &str| -> Result<String> {
        let plan = plans
            .iter()
            .find(|plan| plan["prompt"] == prompt)
            .context("找不到计划")?;
        Ok(format!(
            "/schedules/{}/runs",
            plan["id"].as_str().context("缺少标识")?
        ))
    };
    let route = path("巡检计划")?;
    let all = loopback::fetch(request(&route)).await?;
    assert_eq!(all["failures_only"], false);
    assert!(
        all["runs"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["status"] == "complete")
    );

    let filtered = || request(&route).query(&[("failures_only", "true")]);
    let page = loopback::fetch(filtered()).await?;
    assert_eq!(page["failures_only"], true);
    let rows = page["runs"].as_array().context("缺少筛选后的运行")?;
    assert_eq!(rows.len(), PAGE as usize);
    assert!(
        rows.iter()
            .all(|item| item["status"] == "failed" && item["trigger"] == "manual")
    );
    assert_eq!(
        rows[0]["error"],
        format!("巡检计划失败 {}", 2 * (PAGE + 2) - 1)
    );
    let cursor = page["next_before"].as_str().context("缺少下一页")?;
    let older = loopback::fetch(filtered().query(&[("before", cursor)])).await?;
    let older_rows = older["runs"].as_array().context("缺少更早的失败运行")?;
    assert_eq!(older_rows.len(), 2);
    assert_eq!(older_rows[0]["error"], "巡检计划失败 3");
    assert_eq!(older_rows[1]["error"], "巡检计划失败 1");
    assert!(older["next_before"].is_null());

    let other = loopback::fetch(request(&path("其他计划")?)).await?;
    let foreign = other["runs"][0]["id"]
        .as_str()
        .context("缺少另一计划的运行标识")?;
    assert_eq!(
        filtered()
            .query(&[("before", foreign)])
            .send()
            .await?
            .status(),
        StatusCode::NOT_FOUND
    );

    let failed = rows[0]["id"].as_str().context("缺少失败运行")?;
    let retry = || {
        client
            .post(format!("{base}/runs/{failed}/retry"))
            .bearer_auth(&phone)
    };
    let result = loopback::mutate(retry(), "retry-plan-run", None, StatusCode::ACCEPTED).await?;
    let id = result["id"].as_str().context("缺少新尝试")?;
    assert_ne!(id, failed);
    assert_eq!(
        loopback::mutate(retry(), "retry-plan-run", None, StatusCode::OK).await?["id"],
        id
    );
    let finished = wait_for(&client, &base, &format!("/runs/{id}"), "status", "complete").await?;
    assert_eq!(finished["reply"], "重试已完成");
    let source = request(&format!("/runs/{id}/source"))
        .query(&[("ref", "mocon-attachment:1/1"), ("text", "true")])
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    assert_eq!(source, "巡检原始附件");
    let updated = loopback::fetch(request(&route)).await?;
    let latest = &updated["runs"][0];
    assert_eq!(latest["id"], id);
    assert_eq!(latest["task_id"], rows[0]["task_id"]);
    assert_eq!(latest["trigger"], "retry");
    assert!(latest["started_at"].is_i64() && latest["duration_ms"].is_u64());
    let plan_path = route.strip_suffix("/runs").unwrap();
    let original_plan = plans
        .iter()
        .find(|plan| plan["prompt"] == "巡检计划")
        .unwrap();
    let plan = loopback::fetch(request(plan_path)).await?;
    assert_eq!(plan["last_run_id"], original_plan["last_run_id"]);
    assert_eq!(plan["due_at"], original_plan["due_at"]);
    assert_eq!(loopback::fetch(filtered()).await?["runs"], page["runs"]);
    let _ = stop.send(());
    server.await??;
    model.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn phone_manages_a_schedule_with_retries_and_runs_its_saved_attachment() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let upstream = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='schedule-fixture',tools=true}}]",
            upstream.local_addr()?
        ),
    )?;
    let calls = Arc::new(AtomicUsize::new(0));
    let provider_calls = Arc::clone(&calls);
    let provider = Router::new().route("/v1/chat/completions", post(move |Json(body): Json<Value>| {
        provider_calls.fetch_add(1, Ordering::Relaxed);
        async move {
            let messages = body["messages"].as_array().unwrap();
            let prompt = messages.iter().find(|message| message["role"] == "user").unwrap()["content"].as_str().unwrap();
            assert!(prompt.contains("校验修改后的计划") && prompt.contains("evidence.txt"));
            let reply = match messages.last().unwrap()["role"].as_str() {
                Some("tool") => {
                    assert_eq!(messages.last().unwrap()["content"], "源记录正文");
                    json!({"finish_reason":"stop", "message":{"content":"读到原始附件"}})
                }
                _ => json!({"finish_reason":"tool_calls", "message":{"tool_calls":[{
                    "id":"read", "function":{"name":"read_attachment", "arguments":"{\"index\":1}"}
                }]}}),
            };
            Json(json!({"choices":[reply]}))
        }
    }));
    let upstream = tokio::spawn(axum::serve(upstream, provider).into_future());
    {
        let mut history = History::open(&History::path(root)?)?;
        history.begin(
            None,
            serde_json::from_value(json!({
                "prompt":"保存附件", "model":"local", "attachments":["evidence.txt"],
                "reply":"保存完成", "activities":[], "artifacts":[], "status":"Complete"
            }))?,
            &[Attachment::from_bytes(
                "evidence.txt".into(),
                "源记录正文".as_bytes().to_vec(),
            )?],
        )?;
    }
    let phone = reqwest::Client::new();
    let (base, stop, handler) = start(root).await?;
    assert_eq!(
        fetch(&phone, &base, "/capabilities").await?["schedule_management"],
        false
    );
    let due = scheduler::now()? + 60;
    let mut settings =
        json!({"prompt":"初始计划", "name":"  样件周报  ", "due_at":due,"group_runs":true});
    mutate(
        &phone,
        &base,
        "/schedules",
        "create-phone-schedule",
        Some(&settings),
        StatusCode::NOT_FOUND,
    )
    .await?;
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(8), handler).await???;

    let plugin = root.join("plugins/scheduler");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("scheduler.toml"),
        include_str!("../../../../examples/scheduler/scheduler.toml"),
    )?;
    let (base, stop, handler) = start(root).await?;
    assert_eq!(
        fetch(&phone, &base, "/capabilities").await?["schedule_management"],
        true
    );
    let tasks = fetch(&phone, &base, "/tasks").await?;
    let source_task = tasks["tasks"][0]["id"].as_str().unwrap();
    let source = fetch(&phone, &base, &format!("/tasks/{source_task}")).await?;
    let source_id = &source["runs"][0]["id"];
    settings["source_run_id"] = source_id.clone();
    let create = |base: &str, payload: Value, expected| {
        let base = base.to_owned();
        let phone = phone.clone();
        async move {
            mutate(
                &phone,
                &base,
                "/schedules",
                "create-phone-schedule",
                Some(&payload),
                expected,
            )
            .await
        }
    };
    let plan = create(&base, settings.clone(), StatusCode::CREATED).await?;
    assert_eq!(plan["name"], "样件周报");
    assert_eq!(plan["source_run_id"], *source_id);
    assert_eq!(plan["group_runs"], true);
    assert_eq!(plan["enabled"], true);
    assert_eq!(create(&base, settings.clone(), StatusCode::OK).await?, plan);
    let mut other = settings.clone();
    other["prompt"] = json!("不能用旧提交键覆盖");
    create(&base, other, StatusCode::CONFLICT).await?;

    let route = format!("/schedules/{}", plan["id"].as_str().unwrap());
    let history_route = format!("{route}/runs");
    let (_, token) = pair(&phone, &base, "Phone").await?;
    let paired_plans =
        loopback::fetch(phone.get(format!("{base}/schedules")).bearer_auth(&token)).await?;
    assert_eq!(paired_plans["schedules"][0]["name"], "样件周报");
    let run_now = |base: &str, key: &str, version: &Value, expected| {
        let request = phone
            .post(format!("{base}{history_route}"))
            .bearer_auth(&token)
            .header("idempotency-key", key)
            .header(
                header::IF_MATCH,
                format!("\"{}\"", version.as_str().unwrap()),
            );
        async move {
            let response = request.send().await?;
            let status = response.status();
            let value: Value = serde_json::from_slice(&response.bytes().await?)?;
            assert_eq!(status, expected, "{value}");
            Ok::<_, anyhow::Error>(value)
        }
    };
    run_now(
        &base,
        "not-granted",
        &plan["revision"],
        StatusCode::FORBIDDEN,
    )
    .await?;
    let change = |base: &str, key: &str, revision: &Value, edit: Option<Value>, expected| {
        let url = format!("{base}{route}");
        let revision = format!("\"{}\"", revision.as_str().unwrap());
        let mut request = match edit {
            Some(body) => phone
                .patch(url)
                .header(header::CONTENT_TYPE, "application/json")
                .body(body.to_string()),
            None => phone.delete(url),
        };
        request = request
            .bearer_auth(KEY)
            .header("idempotency-key", key)
            .header(header::IF_MATCH, revision);
        async move {
            let response = request.send().await?;
            let status = response.status();
            let value: Value = serde_json::from_slice(&response.bytes().await?)?;
            assert_eq!(status, expected, "{value}");
            Ok::<_, anyhow::Error>(value)
        }
    };
    let paused = change(
        &base,
        "pause",
        &plan["revision"],
        Some(json!({"action":"pause"})),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(paused["enabled"], false);
    change(
        &base,
        "invalid-name",
        &paused["revision"],
        Some(json!({"action":"replace", "settings":{
            "prompt":"初始计划", "due_at":due, "name":"第一行\n第二行"
        }})),
        StatusCode::BAD_REQUEST,
    )
    .await?;
    change(
        &base,
        "stale",
        &plan["revision"],
        Some(json!({"action":"enable"})),
        StatusCode::PRECONDITION_FAILED,
    )
    .await?;
    let replacement = json!({"action":"replace", "settings":{
        "prompt":"校验修改后的计划", "due_at":scheduler::now()? + 2,
        "source_run_id":source_id, "allow_paired_run":true
    }});
    let updated = change(
        &base,
        "replace",
        &paused["revision"],
        Some(replacement.clone()),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(updated["enabled"], false);
    assert_eq!(updated["name"], "样件周报");
    assert_eq!(updated["group_runs"], true);
    assert_eq!(updated["allow_paired_run"], true);
    assert_eq!(updated["last_run_id"], Value::Null);
    assert_eq!(fetch(&phone, &base, &route).await?, updated);
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(8), handler).await???;

    let (base, stop, handler) = start(root).await?;
    assert_eq!(
        create(&base, settings.clone(), StatusCode::OK).await?,
        updated
    );
    assert_eq!(
        change(
            &base,
            "replace",
            &paused["revision"],
            Some(replacement),
            StatusCode::OK
        )
        .await?,
        updated
    );
    assert_eq!(calls.load(Ordering::Relaxed), 0);
    let manual_key = "try-phone-schedule";
    let manual = run_now(
        &base,
        manual_key,
        &updated["revision"],
        StatusCode::ACCEPTED,
    )
    .await?;
    let manual_id = manual["id"].as_str().unwrap();
    let manual_route = format!("/runs/{manual_id}");
    assert_eq!(
        wait_for(&phone, &base, &manual_route, "status", "complete").await?["reply"],
        "读到原始附件"
    );
    let after_manual = fetch(&phone, &base, &route).await?;
    assert_eq!(after_manual["due_at"], updated["due_at"]);
    assert_eq!(after_manual["enabled"], false);
    assert_eq!(after_manual["last_run_id"], manual_id);
    assert_ne!(after_manual["last_task_id"], source_task);
    assert_eq!(
        run_now(&base, manual_key, &updated["revision"], StatusCode::OK).await?["id"],
        manual_id
    );
    let prior = fetch(&phone, &base, &history_route).await?;
    assert_eq!(prior["runs"][0]["trigger"], "manual");
    assert!(prior["runs"][0]["started_at"].is_i64());
    assert!(prior["runs"][0]["duration_ms"].is_u64());
    change(
        &base,
        "enable",
        &after_manual["revision"],
        Some(json!({"action":"enable"})),
        StatusCode::OK,
    )
    .await?;
    let fired = tokio::time::timeout(Duration::from_secs(8), async {
        loop {
            let plan = fetch(&phone, &base, &route).await?;
            if plan["last_run_id"]
                .as_str()
                .is_some_and(|id| id != manual_id)
            {
                break Ok::<_, anyhow::Error>(plan);
            }
            tokio::time::sleep(Duration::from_millis(30)).await;
        }
    })
    .await??;
    assert_eq!(fired["due_at"], Value::Null);
    assert_eq!(fired["enabled"], false);
    assert_eq!(fired["last_task_id"], after_manual["last_task_id"]);
    let run_route = format!("/runs/{}", fired["last_run_id"].as_str().unwrap());
    assert_eq!(
        wait_for(&phone, &base, &run_route, "status", "complete").await?["reply"],
        "读到原始附件"
    );
    let runs = fetch(&phone, &base, &history_route).await?;
    assert_eq!(runs["runs"].as_array().unwrap().len(), 2);
    let scheduled = &runs["runs"][0];
    assert_eq!(scheduled["trigger"], "scheduled");
    assert_eq!(scheduled["id"], fired["last_run_id"]);
    assert_eq!(scheduled["status"], "complete");
    assert!(scheduled["duration_ms"].is_u64());
    assert_eq!(scheduled["task_id"], manual["task_id"]);
    let grouped_task = fired["last_task_id"].as_str().unwrap();
    let grouped = fetch(&phone, &base, &format!("/tasks/{grouped_task}")).await?;
    let grouped_ids: Vec<_> = grouped["runs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|run| &run["id"])
        .collect();
    assert_eq!(grouped_ids, vec![&fired["last_run_id"], &manual["id"]]);
    let page = format!(
        "{history_route}?before={}",
        scheduled["id"].as_str().unwrap()
    );
    assert_eq!(
        fetch(&phone, &base, &page).await?["runs"],
        json!([prior["runs"][0]])
    );
    let foreign = format!(
        "{base}{history_route}?before={}",
        source_id.as_str().unwrap()
    );
    assert_eq!(
        phone.get(foreign).bearer_auth(KEY).send().await?.status(),
        StatusCode::NOT_FOUND
    );
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(8), handler).await???;

    let (base, stop, handler) = start(root).await?;
    assert_eq!(fetch(&phone, &base, &history_route).await?, runs);
    assert_eq!(
        run_now(&base, manual_key, &updated["revision"], StatusCode::OK).await?["id"],
        manual_id
    );
    let revoked = change(
        &base,
        "revoke-run-grant",
        &fired["revision"],
        Some(json!({"action":"replace", "settings":{
            "prompt":"校验修改后的计划", "due_at":scheduler::now()? + 60,
            "source_run_id":source_id, "allow_paired_run":false, "name":""
        }})),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(revoked["allow_paired_run"], Value::Null);
    assert!(revoked.get("name").is_none());
    run_now(
        &base,
        "stale-grant",
        &fired["revision"],
        StatusCode::PRECONDITION_FAILED,
    )
    .await?;
    run_now(
        &base,
        "revoked-grant",
        &revoked["revision"],
        StatusCode::FORBIDDEN,
    )
    .await?;
    let removed = change(&base, "delete", &revoked["revision"], None, StatusCode::OK).await?;
    assert_eq!(removed["deleted"], true);
    assert_eq!(
        change(&base, "delete", &revoked["revision"], None, StatusCode::OK).await?,
        removed
    );
    create(&base, settings, StatusCode::NOT_FOUND).await?;
    assert_eq!(
        fetch(&phone, &base, "/schedules").await?["schedules"],
        json!([])
    );
    assert_eq!(
        fetch(&phone, &base, &run_route).await?["status"],
        "complete"
    );
    assert_eq!(
        fetch(&phone, &base, &manual_route).await?["status"],
        "complete"
    );
    assert_eq!(calls.load(Ordering::Relaxed), 4);
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(8), handler).await???;
    upstream.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn scheduled_knowledge_review_runs_without_a_model_and_pauses_for_a_new_revision()
-> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    for (file, manifest) in [
        (
            "scheduler/scheduler.toml",
            include_str!("../../../../examples/scheduler/scheduler.toml"),
        ),
        (
            "knowledge-pages/knowledge-pages.toml",
            include_str!("../../../../examples/knowledge-pages/knowledge-pages.toml"),
        ),
    ] {
        let path = root.join("plugins").join(file);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, manifest)?;
    }
    // A saved citation to a rejected address exercises the real reader without outbound I/O.
    let url = "https://127.0.0.1/rules";
    let page = {
        let mut history = History::open(&History::path(root)?)?;
        let gateway = Gateway::new(ModelConfig::parse(
            "[providers.local]\nbase_url = 'http://127.0.0.1:9/v1'\n[routes]\nlocal = [{provider = 'local', model = 'fixture', tools = true}]\n",
        )?)?;
        let run = Run {
            gateway,
            model: "local".into(),
            prompt: "质量规则".into(),
            context: Default::default(),
            workflow: None,
            attachments: Vec::new(),
            history_path: None,
        };
        let point = run.checkpoint(false)?;
        let mut point = serde_json::to_value(point)?;
        let report = json!({"findings":[{"claim":"需要签字","kind":"fact","evidence":[{
            "name":"验收规则","quote":"需要签字","source":1,"from_line":1,"to_line":1,"url":url
        }],"counterevidence":[]}],"open_questions":[]});
        point["messages"] = json!([
            {"role":"assistant","tool_calls":[{"id":"analysis","function":{"name":deep_analysis::NAME}}]},
            {"role":"tool","tool_call_id":"analysis","content":report.to_string()}
        ]);
        let mut turn = run.pending_turn(None, &serde_json::from_value(point)?);
        turn.status = RunStatus::Complete;
        let (_, record) = history.begin(None, turn, &[])?;
        history.promote_knowledge(record.id, false)?
    };
    let (base, stop, handler) = start(root).await?;
    let client = reqwest::Client::new();
    let capabilities = fetch(&client, &base, "/capabilities").await?;
    assert_eq!(capabilities["models"], json!([]));
    assert_eq!(capabilities["knowledge_review_schedules"], true);
    let create = async |due_at, key: &str| {
        let settings = json!({
            "knowledge_review":{"page_id":page,"revision":1}, "due_at":due_at
        });
        mutate(
            &client,
            &base,
            "/schedules",
            key,
            Some(&settings),
            StatusCode::CREATED,
        )
        .await
    };
    let plan = create(scheduler::now()? + 3, "review-due").await?;
    let plan_path = format!("/schedules/{}", plan["id"].as_str().unwrap());
    assert_eq!(plan["model"], Value::Null);
    let completed = wait_for(&client, &base, &plan_path, "enabled", false).await?;
    let run_id = completed["last_run_id"]
        .as_str()
        .context("缺少定时复核运行")?;
    wait_for(
        &client,
        &base,
        &format!("/runs/{run_id}"),
        "status",
        "complete",
    )
    .await?;
    let listed = fetch(&client, &base, &format!("{plan_path}/runs")).await?;
    assert_eq!(listed["runs"][0]["trigger"], "scheduled");
    let page_path = format!("/knowledge/{page}");
    let review = fetch(&client, &base, &page_path).await?["reviews"][0].clone();
    assert_eq!(review["sources"][0]["url"], url);
    assert_eq!(review["sources"][0]["body_status"], "unavailable");
    {
        let history = History::open(&History::path(root)?)?;
        let original = history.knowledge_page(page)?.unwrap().summary;
        let mut earlier: run::knowledge_review::Report = serde_json::from_value(json!({
            "mode":"sources", "checked_at":review["checked_at"].as_i64().unwrap() - 1,
            "sources":[], "skipped":0
        }))?;
        earlier.versions = vec![[page, original.turn, original.revision]];
        assert!(history.save_knowledge_review(&earlier)?);
    }
    assert_eq!(
        fetch(&client, &base, &page_path).await?["reviews"][0],
        review
    );
    let manual = || {
        client
            .post(format!("{base}{plan_path}/runs"))
            .bearer_auth(KEY)
            .header("idempotency-key", "review-manual")
            .header(
                "if-match",
                format!("\"{}\"", completed["revision"].as_str().unwrap()),
            )
    };
    let response = manual().send().await?;
    assert_eq!(response.status(), StatusCode::ACCEPTED);
    let manual_run: Value = response.json().await?;
    let manual_id = manual_run["id"].as_str().context("缺少手动复核运行")?;
    assert_ne!(manual_id, run_id);
    assert_eq!(loopback::fetch(manual()).await?["id"], manual_id);
    wait_for(
        &client,
        &base,
        &format!("/runs/{manual_id}"),
        "status",
        "complete",
    )
    .await?;
    assert!(fetch(&client, &base, &plan_path).await?["due_at"].is_null());

    let stale = create(scheduler::now()? + 4, "review-stale").await?;
    client
        .put(format!("{base}{page_path}"))
        .bearer_auth(KEY)
        .json(&json!({
            "revision":1,"title":"新质量规则","notes":"","links":[]
        }))
        .send()
        .await?
        .error_for_status()?;
    let stale_path = format!("/schedules/{}", stale["id"].as_str().unwrap());
    let paused = wait_for(&client, &base, &stale_path, "enabled", false).await?;
    assert!(paused["error"].as_str().unwrap().contains("知识页已修订"));
    assert!(paused["last_run_id"].is_null());
    let page = fetch(&client, &base, &page_path).await?;
    assert_eq!(page["page"]["revision"], 2);
    assert!(page.get("reviews").is_none());
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(8), handler).await???;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn knowledge_review_all_plugin_creates_one_daily_sweep_plan() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    for (file, manifest) in [
        (
            "scheduler/scheduler.toml",
            include_str!("../../../../examples/scheduler/scheduler.toml"),
        ),
        (
            "knowledge-pages/knowledge-pages.toml",
            "version = 1\nkind = 'knowledge-pages'\nreview = true\n",
        ),
        (
            "knowledge-review-all/knowledge-review-all.toml",
            include_str!("../../../../plugins/knowledge-review-all/knowledge-review-all.toml"),
        ),
    ] {
        let path = root.join("plugins").join(file);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, manifest)?;
    }
    let (base, stop, handler) = start(root).await?;
    let client = reqwest::Client::new();
    let capabilities = fetch(&client, &base, "/capabilities").await?;
    assert_eq!(capabilities["knowledge_review_all"], true);
    let plans = fetch(&client, &base, "/schedules").await?["schedules"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert_eq!(
        plans
            .iter()
            .filter(|plan| plan["knowledge_review"]["page_id"] == 0)
            .count(),
        1
    );
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(8), handler).await???;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn edge_catches_up_an_installed_schedule_once_and_preserves_its_run_on_restart() -> Result<()>
{
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let upstream = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url = \"http://{}/v1\"\n[routes]\nlocal = [{{provider = \"local\", model = \"schedule-fixture\", tools = true}}]\n",
            upstream.local_addr()?,
        ),
    )?;
    let calls = Arc::new(AtomicUsize::new(0));
    let provider_calls = Arc::clone(&calls);
    let provider = Router::new().route("/v1/chat/completions", post(move |Json(body): Json<Value>| {
        let count = provider_calls.fetch_add(1, Ordering::Relaxed) + 1;
        async move {
            assert_eq!(body["model"], "schedule-fixture");
            assert!(body["messages"].as_array().unwrap().iter().any(|message| {
                message["role"] == "user" && message["content"].as_str().unwrap_or_default().contains("定期检查")
            }));
            let first = stream::once(async { Ok::<_, Infallible>("data: {\"choices\":[{\"delta\":{\"content\":\"计划草稿\"}}]}\n\n") });
            let bytes = if count == 1 {
                Body::from_stream(futures_util::StreamExt::chain(first, stream::pending()))
            } else {
                Body::from("data: {\"choices\":[{\"delta\":{\"content\":\"计划完成\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n")
            };
            ([(header::CONTENT_TYPE, "text/event-stream")], bytes)
        }
    }));
    let upstream = tokio::spawn(axum::serve(upstream, provider).into_future());
    let now = scheduler::now()?;
    let first_due = now - 3 * 3600 - 10;
    let next_due = first_due + 4 * 3600;
    let db = History::path(root)?;
    {
        let mut history = History::open(&db)?;
        let source = serde_json::from_value(json!({
            "prompt": "原始提问", "model": "local", "attachments": ["notes.txt"],
            "reply": "已保存", "activities": [], "artifacts": [], "status": "Complete"
        }))?;
        let file = Attachment::from_bytes("notes.txt".into(), "附件快照".as_bytes().to_vec())?;
        let (source_task, record) = history.begin(None, source, &[file])?;
        let gateway = plugins::read_models(root, &[]).1?.unwrap();
        let mut input = scheduler::Input {
            name: String::new(),
            prompt: "定期检查".into(),
            model: "local".into(),
            workflow: None,
            source_turn: Some(record.id),
            goal: false,
            scope: 0,
            reminder: false,
            calendar: None,
            group_runs: false,
            allow_paired_run: false,
            knowledge_review: None,
        };
        input.scope = scheduler::prepare(&history, &db, &gateway, &[], &input)?
            .checkpoint(false)?
            .scope_id();
        history.add_schedule(&input, first_due, 3600)?;
        // Emulate an older profile whose plan only points to its latest task.
        rusqlite::Connection::open(&db)?.execute(
            "UPDATE schedules SET last_task = ?1 WHERE due_at = ?2",
            rusqlite::params![source_task, first_due],
        )?;
        input.prompt = "未确认的旧路由".into();
        input.scope ^= 1;
        history.add_schedule(&input, first_due - 1, 0)?;
    }

    let client = reqwest::Client::new();
    let (base, stop, handler) = start(root).await?;
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["scheduling"],
        false
    );
    assert_eq!(
        client
            .get(format!("{base}/schedules"))
            .bearer_auth(KEY)
            .send()
            .await?
            .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(calls.load(Ordering::Relaxed), 0);
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(8), handler).await???;

    let plugin = root.join("plugins/scheduler");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("scheduler.toml"),
        include_str!("../../../../examples/scheduler/scheduler.toml"),
    )?;
    install_notifications(root)?;
    let (base, stop, handler) = start(root).await?;
    assert_eq!(
        fetch(&client, &base, "/capabilities").await?["scheduling"],
        true
    );
    let plans = tokio::time::timeout(Duration::from_secs(8), async {
        loop {
            let plans = fetch(&client, &base, "/schedules").await?;
            if plans["schedules"][1]["due_at"] == next_due {
                return Ok::<_, anyhow::Error>(plans);
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await??;
    let invalid = &plans["schedules"][0];
    assert_eq!(invalid["enabled"], false);
    assert!(
        invalid["error"]
            .as_str()
            .unwrap()
            .contains("模型路由、工作流或授权已变更")
    );
    assert!(invalid["last_run_id"].is_null());
    let recurrence = &plans["schedules"][1];
    assert_eq!(recurrence["due_at"], next_due);
    let id = recurrence["last_run_id"].as_str().unwrap();
    let route = format!("/runs/{id}");
    let runs_route = format!("/schedules/{}/runs", recurrence["id"].as_str().unwrap());
    let plan_runs = fetch(&client, &base, &runs_route).await?;
    assert_eq!(plan_runs["runs"].as_array().unwrap().len(), 2);
    assert_eq!(plan_runs["runs"][0]["id"], id);
    assert_eq!(plan_runs["runs"][1]["trigger"], "unknown");
    assert_eq!(plan_runs["runs"][1]["started_at"], Value::Null);
    assert_eq!(
        wait_for(&client, &base, &route, "draft", "计划草稿").await?["attachments"],
        json!(["notes.txt"])
    );
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(8), handler).await???;

    let (base, stop, handler) = start(root).await?;
    let reopened = fetch(&client, &base, "/schedules").await?;
    assert_eq!(&reopened["schedules"][1], recurrence);
    assert_eq!(
        fetch(&client, &base, &route).await?["status"],
        "interrupted"
    );
    let reopened_runs = fetch(&client, &base, &runs_route).await?;
    assert_eq!(reopened_runs["runs"].as_array().unwrap().len(), 2);
    assert_eq!(reopened_runs["runs"][0]["status"], "interrupted");
    assert_eq!(calls.load(Ordering::Relaxed), 1);
    let resumed = mutate(
        &client,
        &base,
        &format!("{route}/resume"),
        "resume-schedule",
        None,
        StatusCode::OK,
    )
    .await?;
    assert_eq!(resumed["id"], id);
    assert_eq!(
        wait_for(&client, &base, &route, "status", "complete").await?["reply"],
        "计划完成"
    );
    assert_eq!(calls.load(Ordering::Relaxed), 2);
    let notifications = fetch(&client, &base, "/notifications").await?;
    assert_eq!(notifications["notifications"].as_array().unwrap().len(), 1);
    assert_eq!(notifications["notifications"][0]["run_id"], id);
    let history = History::open_read_only(&db)?;
    let saved = history.edge_run(id)?.unwrap();
    assert_eq!(
        history.attachment_text(saved.record.id, 0)?.as_deref(),
        Some("附件快照")
    );
    assert_eq!(history.tasks()?.len(), 2);
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(8), handler).await???;
    upstream.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn streams_a_large_word_document_and_replays_the_saved_run_after_consuming_the_upload()
-> Result<()> {
    use std::io::{Cursor, Read, Write};

    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let plugin = root.join("plugins/filens");
    fs::create_dir_all(&plugin)?;
    fs::write(
        plugin.join("processor.toml"),
        include_str!("../../../../examples/filens/processor.toml"),
    )?;
    // A direct DOCX uses filens' Word reader, with no conversion call to the WASM module.
    fs::write(
        plugin.join("converter-core.wasm"),
        wat::parse_str("(module)")?,
    )?;

    let upstream = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.join("models.toml"),
        format!(
            "[providers.local]\nbase_url = \"http://{}/v1\"\n[routes]\nlocal = [{{provider = \"local\", model = \"filens-fixture\", tools = true}}]\n",
            upstream.local_addr()?,
        ),
    )?;
    let provider = Router::new().route("/v1/chat/completions", post(|Json(body): Json<Value>| async move {
        let tool = body["messages"].as_array().unwrap().iter().find(|entry| entry["role"] == "tool");
        let frame = match tool {
            None => json!({"delta":{"tool_calls":[{"index":0,"id":"read","function":{"name":"read_attachment","arguments":"{\"index\":1,\"line_numbers\":true}"}}]}, "finish_reason":"tool_calls"}),
            Some(tool) => {
                assert_eq!(tool["content"], "1\t原始证据\n");
                json!({"delta":{"content":"[原始证据](mocon-attachment:1/1)"},"finish_reason":"stop"})
            }
        };
        ([(header::CONTENT_TYPE, "text/event-stream")], format!("data: {}\n\ndata: [DONE]\n\n", json!({"choices":[frame]})))
    }));
    let provider = tokio::spawn(axum::serve(upstream, provider).into_future());
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    archive.start_file("word/document.xml", options)?;
    archive.write_all("<w:p xmlns:w='urn:test'><w:t>原始证据</w:t></w:p>".as_bytes())?;
    archive.start_file("word/media/fixture.bin", options)?;
    std::io::copy(&mut std::io::repeat(0).take(9 * 1024 * 1024), &mut archive)?;
    let bytes = archive.finish()?.into_inner();

    let (base, stop, server) = start(root).await?;
    let phone = reqwest::Client::new();
    let upload = phone
        .post(format!("{base}/uploads?name=notes.docx"))
        .bearer_auth(KEY)
        .body(bytes.clone())
        .send()
        .await?;
    assert_eq!(upload.status(), StatusCode::CREATED);
    let single_pass: Value = upload.json().await?;
    assert_eq!(single_pass["preview"], false);
    let capability = fetch(&phone, &base, "/capabilities").await?;
    assert_eq!(capability["resumable_uploads"], true);
    assert_eq!(capability["paired_document_uploads"], true);
    let (_, token) = pair(&phone, &base, "上传文档的手机").await?;
    let (_, peer) = pair(&phone, &base, "另一台手机").await?;

    let metadata = json!({"name":"notes.docx", "size":bytes.len(), "sha256":crate::eval_compare::sha256(&bytes)});
    let create = |token: &str| {
        phone
            .post(format!("{base}/upload-sessions"))
            .bearer_auth(token)
    };
    let created = loopback::mutate(
        create(&token),
        "create-upload",
        Some(&metadata),
        StatusCode::CREATED,
    )
    .await?;
    let session = created["session_id"].as_str().unwrap();
    let session_route = format!("/upload-sessions/{session}");
    let complete_route = format!("{session_route}/complete");
    assert_eq!(created["offset"], 0);
    let independent = loopback::mutate(
        create(&peer),
        "peer-start",
        Some(&metadata),
        StatusCode::CREATED,
    )
    .await?;
    assert_ne!(independent["session_id"], session);
    for method in [reqwest::Method::GET, reqwest::Method::DELETE] {
        assert_eq!(
            phone
                .request(method, format!("{base}{session_route}"))
                .bearer_auth(&peer)
                .send()
                .await?
                .status(),
            StatusCode::NOT_FOUND
        );
    }
    let part = |client: &reqwest::Client, offset: usize, data: Vec<u8>| {
        client
            .patch(format!("{base}{session_route}?offset={offset}"))
            .bearer_auth(&token)
            .body(data)
            .send()
    };
    let chunk_size = created["chunk_limit"].as_u64().unwrap() as usize;
    let first = part(&phone, 0, bytes[..chunk_size].to_vec())
        .await?
        .error_for_status()?
        .json::<Value>()
        .await?;
    assert_eq!(first["offset"], chunk_size);
    assert_eq!(
        part(&phone, 0, vec![0]).await?.status(),
        StatusCode::CONFLICT
    );
    let complete = || {
        phone
            .post(format!("{base}{complete_route}"))
            .bearer_auth(&token)
    };
    loopback::mutate(complete(), "finish-early", None, StatusCode::CONFLICT).await?;

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let address = base.trim_start_matches("http://").trim_end_matches("/v1");
    let mut interrupted = tokio::net::TcpStream::connect(address).await?;
    interrupted.write_all(format!(
        "PATCH /v1{session_route}?offset={chunk_size} HTTP/1.1\r\nHost: {address}\r\nAuthorization: Bearer {token}\r\nContent-Length: 16\r\nConnection: close\r\n\r\n"
    ).as_bytes()).await?;
    interrupted
        .write_all(&bytes[chunk_size..chunk_size + 5])
        .await?;
    interrupted.shutdown().await?;
    tokio::time::timeout(
        Duration::from_secs(3),
        interrupted.read_to_end(&mut Vec::new()),
    )
    .await??;
    let reconnected = reqwest::Client::new();
    let recovered = loopback::fetch(
        reconnected
            .get(format!("{base}{session_route}"))
            .bearer_auth(&token),
    )
    .await?;
    assert_eq!(recovered["offset"], chunk_size);
    let existing = loopback::mutate(
        create(&token),
        "repeat-upload",
        Some(&metadata),
        StatusCode::OK,
    )
    .await?;
    assert_eq!(existing["session_id"], session);
    assert_eq!(existing["offset"], chunk_size);
    for offset in (chunk_size..bytes.len()).step_by(chunk_size) {
        let end = (offset + chunk_size).min(bytes.len());
        let next = part(&reconnected, offset, bytes[offset..end].to_vec())
            .await?
            .error_for_status()?
            .json::<Value>()
            .await?;
        assert_eq!(next["offset"], end);
    }
    let document =
        loopback::mutate(complete(), "complete-upload", None, StatusCode::CREATED).await?;
    assert_eq!(
        loopback::mutate(complete(), "repeat-complete", None, StatusCode::OK).await?,
        document
    );
    assert_eq!(document["preview"], false);
    assert_eq!(document["format"], "docx");
    let wrong = mutate(
        &phone,
        &base,
        "/upload-sessions",
        "different-file",
        Some(&json!({"name":"wrong.docx", "size":3, "sha256":crate::eval_compare::sha256(b"abc")})),
        StatusCode::CREATED,
    )
    .await?;
    let wrong_route = format!("/upload-sessions/{}", wrong["session_id"].as_str().unwrap());
    phone
        .patch(format!("{base}{wrong_route}?offset=0"))
        .bearer_auth(KEY)
        .body("abd")
        .send()
        .await?
        .error_for_status()?;
    let error = mutate(
        &phone,
        &base,
        &format!("{wrong_route}/complete"),
        "wrong-sha",
        None,
        StatusCode::BAD_REQUEST,
    )
    .await?;
    assert!(error["error"].as_str().unwrap().contains("SHA-256"));
    phone
        .delete(format!("{base}{wrong_route}"))
        .bearer_auth(KEY)
        .send()
        .await?
        .error_for_status()?;
    let request =
        json!({"prompt": "读附件", "attachments": [{"upload_id": document["upload_id"]}]});
    let submit = |token: &str| phone.post(format!("{base}/runs")).bearer_auth(token);
    loopback::mutate(
        submit(&peer),
        "peer-cannot-consume",
        Some(&request),
        StatusCode::NOT_FOUND,
    )
    .await?;
    let run = loopback::mutate(
        submit(&token),
        "filens-docx",
        Some(&request),
        StatusCode::ACCEPTED,
    )
    .await?;
    let id = run["id"].as_str().unwrap();
    let route = format!("/runs/{id}");
    assert_eq!(
        wait_for(&phone, &base, &route, "status", "complete").await?["reply"],
        "[原始证据](mocon-attachment:1/1)"
    );
    let source = fetch(
        &phone,
        &base,
        &format!("{route}/source?ref=mocon-attachment:1/1"),
    )
    .await?;
    assert_eq!(source["text"], "原始证据");
    assert_eq!(source["format"], "docx");
    assert_eq!(source["line"], 1);
    let consumed = phone
        .get(format!("{base}{session_route}"))
        .bearer_auth(&token)
        .send()
        .await?;
    assert_eq!(consumed.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        loopback::mutate(
            submit(&token),
            "filens-docx",
            Some(&request),
            StatusCode::OK
        )
        .await?["id"],
        id
    );
    loopback::mutate(
        submit(&token),
        "consumed-docx",
        Some(&request),
        StatusCode::NOT_FOUND,
    )
    .await?;
    let history = History::open_read_only(&History::path(root)?)?;
    let saved = history.edge_run(id)?.unwrap();
    assert_eq!(
        history.attachment_text(saved.record.id, 0)?.as_deref(),
        Some("原始证据\n")
    );
    assert!(saved.record.turn.documents.is_empty());
    assert_eq!(
        history.attachment(&saved.record, 0)?.document_format(),
        Some(crate::run::DocumentFormat::Docx)
    );
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(8), server).await???;
    provider.abort();
    Ok(())
}
