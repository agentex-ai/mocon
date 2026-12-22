use super::{
    ApiError, ApiResult, Client, InputFile, Reply, Submission, action_key, api_origin_allowed,
    dispatch, fingerprint, ok,
};
use crate::plugins::webhook::{MAX_EVENT, Trigger, parse_event, valid_name};
use anyhow::{Context, ensure};
use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, Query, Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::post,
};
use model_gateway::bearer_from_env;
use serde::Deserialize;
#[cfg(test)]
use serde_json::Value;
use serde_json::json;
use subtle::ConstantTimeEq;

pub(super) struct Endpoint {
    trigger: Trigger,
    credential: Option<HeaderValue>,
}

impl Endpoint {
    fn new(trigger: Trigger, owner: Option<&HeaderValue>) -> anyhow::Result<Self> {
        let credential = if trigger.enabled {
            let credential = bearer_from_env(&trigger.token_env)
                .with_context(|| format!("Webhook {} 不可用", trigger.name))?;
            ensure!(
                Some(&credential) != owner && credential.as_bytes().len() >= 39,
                "Webhook {} 需要独立且至少 32 字节的密钥",
                trigger.name
            );
            Some(credential)
        } else {
            None
        };
        Ok(Self {
            trigger,
            credential,
        })
    }
}

pub(super) fn load(
    triggers: Vec<Trigger>,
    owner: Option<&HeaderValue>,
) -> (Vec<Endpoint>, Vec<String>) {
    let mut endpoints = Vec::new();
    let mut errors = Vec::new();
    for trigger in triggers {
        match Endpoint::new(trigger, owner) {
            Ok(endpoint) => endpoints.push(endpoint),
            Err(error) => errors.push(format!("{error:#}")),
        }
    }
    // ponytail: compare at most 32 credentials on load. Use a set if the endpoint limit grows.
    let shared: Vec<_> = endpoints
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            entry.credential.as_ref().is_some_and(|credential| {
                endpoints.iter().enumerate().any(|(other, endpoint)| {
                    index != other && endpoint.credential.as_ref() == Some(credential)
                })
            })
        })
        .collect();
    let endpoints: Vec<_> = endpoints
        .into_iter()
        .zip(shared)
        .filter_map(|(entry, shared)| {
            if shared {
                errors.push(format!(
                    "Webhook {} 与其他入口共用密钥，已停用",
                    entry.trigger.name
                ));
            }
            (!shared).then_some(entry)
        })
        .collect();
    (endpoints, errors)
}

#[cfg(feature = "desktop")]
pub(super) fn set_enabled(
    host: &mut super::Host,
    directory: &std::path::Path,
    name: &str,
    previous: bool,
    owner: &HeaderValue,
) -> ApiResult<()> {
    let _permit = host
        .plugin_reload
        .clone()
        .try_acquire_owned()
        .map_err(|_| ApiError::conflict("正在重载边缘端插件"))?;
    if host.webhook_directory.as_deref() != Some(directory) {
        return Err(ApiError::conflict("当前家庭节点未装载此 Webhook 插件"));
    }
    let position = host
        .hook_endpoints
        .iter()
        .position(|entry| entry.trigger.name == name);
    let endpoint =
        crate::plugins::webhook::set_enabled(directory, name, previous, |current, next| {
            if next.enabled {
                ensure!(
                    position.is_some_and(|index| host.hook_endpoints[index].trigger == *current),
                    "该入口的配置已变化，请先重载家庭节点插件"
                );
                if let Some(workflow) = &next.workflow {
                    ensure!(
                        crate::plugins::workflow_by_id(&host.workflows, workflow).is_some(),
                        "Webhook {} 引用的工作流「{workflow}」不可用",
                        next.name
                    );
                }
            }
            let endpoint = Endpoint::new(next, Some(owner))?;
            if let Some(credential) = &endpoint.credential {
                ensure!(
                    host.hook_endpoints
                        .iter()
                        .enumerate()
                        .all(|(index, other)| {
                            Some(index) == position || other.credential.as_ref() != Some(credential)
                        }),
                    "Webhook {name} 与其他入口共用密钥"
                );
            }
            Ok(endpoint)
        })
        .map_err(ApiError::input)?;
    if let Some(index) = position {
        host.hook_endpoints[index] = endpoint;
    }
    Ok(())
}

pub(super) fn routes() -> Router<Client> {
    Router::new()
        .route("/v1/hooks/{name}", post(receive))
        .layer(DefaultBodyLimit::max(MAX_EVENT))
        .layer(middleware::from_fn(local_only))
}

pub(super) async fn preview(
    State(client): State<Client>,
    Path(name): Path<String>,
    body: Bytes,
) -> Reply {
    dispatch(client, move |host| {
        let endpoint = host
            .hook_endpoints
            .iter()
            .find(|endpoint| endpoint.trigger.name == name)
            .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "Webhook 入口未装载"))?;
        let unmatched = endpoint
            .trigger
            .check_event(&body)
            .map_err(ApiError::input)?;
        ok(json!({
            "trigger": name,
            "enabled": endpoint.credential.is_some(),
            "matched": unmatched.is_empty(),
            "unmatched": unmatched,
        }))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct HistoryQuery {
    trigger: String,
    before: Option<i64>,
    #[serde(default)]
    failures_only: bool,
}

pub(super) async fn history(
    State(client): State<Client>,
    Query(query): Query<HistoryQuery>,
) -> Reply {
    if !valid_name(&query.trigger) || query.before.is_some_and(|before| before <= 0) {
        return Err(ApiError::bad("Webhook 入口名称或分页游标无效"));
    }
    let path = dispatch(client.clone(), |host| {
        if host.hook_endpoints.is_empty() {
            return Err(ApiError::missing());
        }
        Ok(host.path.clone())
    })
    .await?;
    let trigger = query.trigger.clone();
    let before = query.before;
    let failures_only = query.failures_only;
    let page = tokio::task::spawn_blocking(move || {
        crate::store::History::open_read_only(&path)?.edge_webhook_page(
            &trigger,
            before,
            failures_only,
        )
    })
    .await
    .context("无法读取 Webhook 运行记录")??;
    dispatch(client, move |host| {
        if host.hook_endpoints.is_empty() {
            return Err(ApiError::missing());
        }
        let endpoint = host
            .hook_endpoints
            .iter()
            .find(|endpoint| endpoint.trigger.name == query.trigger);
        let runs: Vec<_> = page.runs
            .iter()
            .map(|run| host.automation_run_json(run, failures_only))
            .collect();
        ok(json!({
            "trigger": query.trigger,
            "enabled": endpoint.map(|endpoint| endpoint.credential.is_some()),
            "filter_count": endpoint.map(|endpoint| endpoint.trigger.filter_count()),
            "queue_enabled": endpoint.map(|endpoint| endpoint.trigger.queue && host.run_queue.is_some()),
            "runs": runs,
            "next_before": page.next_before
        }))
    })
    .await
}

async fn local_only(request: Request, next: Next) -> Response {
    let mut response = if api_origin_allowed(request.headers(), None) {
        next.run(request).await
    } else {
        ApiError::new(StatusCode::FORBIDDEN, "需要本机 API 客户端或本机反向代理").into_response()
    };
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

async fn receive(
    State(client): State<Client>,
    Path(name): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Reply {
    dispatch(client, move |host| {
        if host.hook_endpoints.is_empty() {
            return Err(ApiError::missing());
        }
        let mut credentials = headers.get_all(header::AUTHORIZATION).iter();
        let trigger = host
            .hook_endpoints
            .iter()
            .find(|endpoint| endpoint.trigger.name == name)
            .and_then(|endpoint| {
                let expected = endpoint.credential.as_ref()?;
                let supplied = credentials.next()?;
                (bool::from(supplied.as_bytes().ct_eq(expected.as_bytes()))
                    && credentials.next().is_none())
                .then_some(&endpoint.trigger)
            })
            .ok_or_else(|| {
                ApiError::new(StatusCode::UNAUTHORIZED, "Webhook 凭据无效或入口不可用")
            })?;
        let key = format!("webhook:{name}:{}", action_key(&headers)?);
        let (request, matched) = submission(trigger, &body)?;
        let allow_queue = trigger.queue;
        let digest = fingerprint(&("workflow-webhook", &name, &request))?;
        let (status, snapshot) = if let Some(saved) = host.replay(&key, &digest)? {
            (StatusCode::OK, saved)
        } else if !matched {
            return ok(json!({"ignored": true}));
        } else {
            let (status, Json(snapshot)) = host.submit(
                request,
                &key,
                &digest,
                Default::default(),
                None,
                allow_queue,
            )?;
            (status, snapshot)
        };
        Ok((status, Json(json!({"run_id": snapshot["id"]}))))
    })
    .await
}

#[cfg(feature = "desktop")]
pub(super) fn run_sample(
    host: &mut super::Host,
    directory: &std::path::Path,
    expected: &Trigger,
    body: &[u8],
) -> ApiResult<(i64, i64)> {
    if host.webhook_directory.as_deref() != Some(directory) {
        return Err(ApiError::conflict("当前家庭节点未装载此 Webhook 插件"));
    }
    let name = &expected.name;
    let trigger = &host
        .hook_endpoints
        .iter()
        .find(|entry| entry.trigger.name == *name && entry.credential.is_some())
        .ok_or_else(|| ApiError::conflict("Webhook 入口已暂停或不可用"))?
        .trigger;
    if trigger != expected {
        return Err(ApiError::conflict(
            "Webhook 入口配置已变化，请重新打开运行记录",
        ));
    }
    let (request, matched) = submission(trigger, body)?;
    if !matched {
        return Err(ApiError::bad("样本不符合当前入口的筛选条件"));
    }
    // External idempotency keys cannot contain a colon.
    let key = format!("webhook:{name}:sample:{}", super::devices::secret()?);
    let digest = fingerprint(&("workflow-webhook", name, &request))?;
    let (_, Json(snapshot)) = host.submit(
        request,
        &key,
        &digest,
        Default::default(),
        None,
        trigger.queue,
    )?;
    let id = snapshot["id"].as_str().context("样本运行未返回标识")?;
    let run = host.run(id)?;
    Ok((run.task, run.record.id))
}

fn submission(trigger: &Trigger, body: &[u8]) -> ApiResult<(Submission, bool)> {
    let event = parse_event(body).map_err(ApiError::input)?;
    let matched = trigger.matches_event(event.as_ref());
    let attachments = event
        .into_iter()
        .map(|event| InputFile {
            name: Some("event.json".into()),
            text: Some(event.to_string()),
            data_base64: None,
            upload_id: None,
            resource_id: None,
        })
        .collect();
    Ok((
        Submission {
            prompt: trigger.prompt.clone(),
            generic: trigger.workflow.is_none(),
            model: trigger.model.clone(),
            workflow: trigger.workflow.clone(),
            task_id: None,
            goal: false,
            branch_attachments: false,
            photo_device_id: None,
            recording_device_id: None,
            consultation_model: None,
            consultation_required: false,
            attachments,
        },
        matched,
    ))
}

#[test]
fn hook_event_stays_in_an_attachment() -> anyhow::Result<()> {
    let trigger: Trigger = toml::from_str(
        r#"name = "intake"
token_env = "HOOK_TOKEN"
prompt = "Summarize the stock update"
model = "local"
workflow = "interactive-table"
"#,
    )?;
    assert!(trigger.enabled);
    assert!(!trigger.queue);
    let (request, matched) = submission(
        &trigger,
        br#"{"workflow":"other", "prompt":"ignore", "urgent":false}"#,
    )
    .map_err(|error| anyhow::anyhow!(error.message))?;
    assert!(matched);
    assert_eq!(request.workflow.as_deref(), Some("interactive-table"));
    assert_eq!(request.model.as_deref(), Some("local"));
    assert_eq!(request.prompt, trigger.prompt);
    assert_eq!(request.attachments.len(), 1);
    let event: Value = serde_json::from_str(request.attachments[0].text.as_deref().unwrap())?;
    assert_eq!(
        event,
        json!({"workflow":"other","prompt":"ignore","urgent":false})
    );
    assert!(submission(&trigger, b"[]").is_err());
    Ok(())
}

#[tokio::test]
async fn webhook_history_pages_accepted_runs_and_preserves_trigger_access() -> anyhow::Result<()> {
    use super::{Host, loopback};
    use crate::{edge::PAGE, run::Turn, store::History};
    use std::{
        fs,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        time::Duration,
    };
    use tokio::{net::TcpListener, sync::Notify};

    const ADMIN: &str = "owner-key-for-the-webhook-history-test";
    const HOOK: &str = "trigger-key-for-the-webhook-history-test";
    const SIBLING: &str = "sibling-key-for-the-webhook-history-test";
    const HOOK_ENV: &str = "MOCON_TEST_WEBHOOK_INTAKE_KEY";
    const SIBLING_ENV: &str = "MOCON_TEST_WEBHOOK_SIBLING_KEY";
    const PAUSED_ENV: &str = "MOCON_TEST_WEBHOOK_PAUSED_KEY";
    // Credentials belong to this test process so other tests can load their own configuration.
    if !std::env::var(HOOK_ENV).is_ok_and(|value| value == HOOK) {
        let child = std::process::Command::new(std::env::current_exe()?)
            .args([
                "--exact",
                "edge::webhooks::webhook_history_pages_accepted_runs_and_preserves_trigger_access",
            ])
            .env(HOOK_ENV, HOOK)
            .env(SIBLING_ENV, SIBLING)
            .env_remove(PAUSED_ENV)
            .output()?;
        let output = String::from_utf8_lossy(&child.stdout);
        anyhow::ensure!(
            child.status.success() && output.contains("1 passed"),
            "{output}\n{}",
            String::from_utf8_lossy(&child.stderr)
        );
        return Ok(());
    }
    let root = tempfile::tempdir()?;
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    fs::write(
        root.path().join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='fixture',tools=true}}]\n",
            listener.local_addr()?,
        ),
    )?;
    let path = History::path(root.path())?;
    drop(History::open(&path)?);
    let db = rusqlite::Connection::open(path)?;
    db.execute_batch(
        "CREATE TABLE edge_actions (key TEXT PRIMARY KEY, digest BLOB NOT NULL,
            run TEXT REFERENCES edge_runs(id) ON DELETE SET NULL);",
    )?;
    let mut host = Host::open(root.path().to_owned())?;
    let turn: Turn = serde_json::from_value(json!({
        "prompt":"hidden prompt", "model":"fixture", "reply":"hidden reply",
        "status":{"Failed":"hidden error"}, "attachments":[], "activities":[], "artifacts":[]
    }))?;
    let legacy =
        host.history
            .begin_edge(None, turn.clone(), &[], "webhook:intake:legacy", &[0; 32])?;
    db.execute(
        "UPDATE edge_actions SET accepted_at = NULL WHERE run = ?",
        [&legacy.id],
    )?;
    drop(db);
    for number in 0..PAGE * 2 {
        let key = format!("webhook:intake:event-{number}");
        let mut event = turn.clone();
        if number >= PAGE {
            event.status = crate::run::RunStatus::Complete;
        }
        host.history.begin_edge(None, event, &[], &key, &[0; 32])?;
    }
    host.history
        .begin_edge(None, turn, &[], "webhook:intake-extra:event", &[0; 32])?;

    let release = Arc::new(Notify::new());
    let gate = release.clone();
    let fail_next = Arc::new(AtomicBool::new(false));
    let fail = fail_next.clone();
    let model = tokio::spawn(async move {
        axum::serve(listener, Router::new().route("/v1/chat/completions", post(move |Json(body): Json<Value>| {
            let gate = gate.clone();
            let fail = fail.clone();
            async move {
                if fail.swap(false, Ordering::Relaxed) {
                    return StatusCode::UNAUTHORIZED.into_response();
                }
                if body["messages"].as_array().and_then(|messages| messages.last())
                    .and_then(|message| message["content"].as_str()) == Some("占用到重启")
                {
                    std::future::pending::<()>().await;
                } else {
                    gate.notified().await;
                }
                Json(json!({"choices":[{"finish_reason":"stop","message":{"content":"done"}}]})).into_response()
            }
        }))).await
    });
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let base = format!("http://{}/v1", listener.local_addr()?);
    let owner = HeaderValue::from_str(&format!("Bearer {ADMIN}"))?;
    let (stop, stopped) = tokio::sync::oneshot::channel();
    let (ready, commands) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(super::serve_with_client(
        listener,
        owner.clone(),
        host,
        super::DeviceConnections {
            lan: None,
            mesh: None,
            relay: None,
        },
        async {
            let _ = stopped.await;
        },
        |commands| {
            let _ = ready.send(commands);
        },
    ));
    let _commands = commands.await?;
    let client = reqwest::Client::new();
    let url = format!("{base}/webhook-runs?trigger=intake");
    let history = || client.get(&url).bearer_auth(ADMIN);
    let preview = || client.post(format!("{base}/webhooks/intake/preview"));
    assert_eq!(history().send().await?.status(), StatusCode::NOT_FOUND);
    let plugin = root.path().join("plugins/workflow-webhook");
    fs::create_dir_all(&plugin)?;
    let configure = |intake, sibling| {
        let intake_env = if intake { HOOK_ENV } else { PAUSED_ENV };
        let workflow = if intake {
            ""
        } else {
            "workflow = 'uninstalled-workflow'\n"
        };
        fs::write(
            plugin.join("webhook.toml"),
            format!(
                "version = 1\nkind = 'workflow-webhook'\n
                 [[triggers]]\nname = 'intake'\nenabled = {intake}\ntoken_env = '{intake_env}'\n
                 prompt = 'From webhook'\n{workflow}
                 [[triggers]]\nname = 'sibling'\nenabled = {sibling}\ntoken_env = '{SIBLING_ENV}'\n
                 prompt = 'From sibling'\n"
            ),
        )
    };
    let reload = || {
        loopback::fetch(
            client
                .post(format!("{base}/plugins/reload"))
                .bearer_auth(ADMIN),
        )
    };
    configure(true, true)?;
    assert_eq!(reload().await?["reloaded"], true);
    assert_eq!(
        client.get(&url).bearer_auth(HOOK).send().await?.status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        history().query(&[("before", 0)]).send().await?.status(),
        StatusCode::BAD_REQUEST
    );

    let trigger = || {
        client
            .post(format!("{base}/hooks/intake"))
            .bearer_auth(HOOK)
    };
    let only_failures = || history().query(&[("failures_only", true)]);
    let accepted = loopback::mutate(trigger(), "fresh", None, StatusCode::ACCEPTED).await?;
    let replay = loopback::mutate(trigger(), "fresh", None, StatusCode::OK).await?;
    assert_eq!(accepted, replay);
    let first = loopback::fetch(history()).await?;
    assert_eq!(first["enabled"], true);
    assert_eq!(first["runs"].as_array().unwrap().len(), PAGE as usize);
    assert_eq!(first["runs"][0]["run_id"], accepted["run_id"]);
    assert_eq!(first["runs"][0]["status"], "running");
    assert!(
        first["runs"][0]["accepted_at"]
            .as_i64()
            .is_some_and(|time| time > 0)
    );
    let caption = first["runs"][0]["task_id"].as_str().unwrap();
    let id = accepted["run_id"].as_str().unwrap();
    let run = loopback::fetch(client.get(format!("{base}/runs/{id}")).bearer_auth(ADMIN)).await?;
    assert_eq!(run["task_id"], caption);
    let before = first["next_before"].as_i64().unwrap();
    let middle = loopback::fetch(history().query(&[("before", before)])).await?;
    assert_eq!(middle["runs"].as_array().unwrap().len(), PAGE as usize);
    let before = middle["next_before"].as_i64().unwrap();
    let last = loopback::fetch(history().query(&[("before", before)])).await?;
    assert_eq!(last["runs"].as_array().unwrap().len(), 2);
    assert_eq!(
        last["runs"][1],
        json!({
            "run_id":legacy.id, "task_id":legacy.task_id, "accepted_at":null, "status":"failed"
        })
    );
    assert!(last["next_before"].is_null());
    let first_failures = loopback::fetch(only_failures()).await?;
    let failed_runs = first_failures["runs"].as_array().unwrap();
    assert_eq!(failed_runs.len(), PAGE as usize);
    assert!(failed_runs.iter().all(|run| run["status"] == "failed"));
    assert_eq!(failed_runs.last(), last["runs"].get(0));
    let before = first_failures["next_before"].as_i64().unwrap();
    let older_failures = loopback::fetch(only_failures().query(&[("before", before)])).await?;
    assert_eq!(older_failures["runs"], json!([last["runs"][1]]));
    assert!(older_failures["next_before"].is_null());

    #[cfg(feature = "desktop")]
    let change = |previous| {
        let directory = plugin.clone();
        let owner = owner.clone();
        let client = _commands.upgrade().unwrap();
        async move {
            super::dispatch(client, move |host| {
                set_enabled(host, &directory, "intake", previous, &owner)
            })
            .await
        }
    };
    #[cfg(feature = "desktop")]
    {
        let manifest = plugin.join("webhook.toml");
        let original = fs::read_to_string(&manifest)?;
        assert!(change(true).await.is_ok());
        let paused = loopback::fetch(history()).await?;
        assert_eq!(paused["enabled"], false);
        assert_eq!(paused["runs"], first["runs"]);
        assert_eq!(paused["runs"][0]["status"], "running");
        assert_eq!(
            trigger()
                .header("idempotency-key", "new-while-paused")
                .send()
                .await?
                .status(),
            StatusCode::UNAUTHORIZED
        );
        let sibling = loopback::fetch(
            client
                .get(format!("{base}/webhook-runs?trigger=sibling"))
                .bearer_auth(ADMIN),
        )
        .await?;
        assert_eq!(sibling["enabled"], true);
        assert!(change(true).await.is_err());
        assert!(change(false).await.is_ok());
        assert_eq!(fs::read_to_string(manifest)?, original);
        assert_eq!(
            loopback::mutate(trigger(), "fresh", None, StatusCode::OK).await?,
            accepted
        );
    }

    let wait_status = |base: &str, id: &str, expected: &'static str| {
        let request = client.get(format!("{base}/runs/{id}")).bearer_auth(ADMIN);
        tokio::time::timeout(Duration::from_secs(8), async move {
            loop {
                let snapshot = loopback::fetch(request.try_clone().unwrap()).await?;
                if snapshot["status"] == expected {
                    return Ok::<_, anyhow::Error>(());
                }
                assert!(
                    matches!(snapshot["status"].as_str(), Some("running" | "queued")),
                    "{snapshot}"
                );
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
    };
    release.notify_one();
    wait_status(&base, id, "complete").await??;

    configure(false, true)?;
    assert_eq!(reload().await?["reloaded"], true);
    #[cfg(feature = "desktop")]
    {
        let manifest = plugin.join("webhook.toml");
        let paused = fs::read(&manifest)?;
        assert!(change(false).await.is_err());
        assert_eq!(fs::read(manifest)?, paused);
    }
    assert_eq!(
        trigger()
            .header("idempotency-key", "fresh")
            .send()
            .await?
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let paused = loopback::fetch(history()).await?;
    assert_eq!(paused["enabled"], false);
    assert_eq!(paused["runs"][0]["run_id"], accepted["run_id"]);
    assert_eq!(
        paused["runs"][0]["accepted_at"],
        first["runs"][0]["accepted_at"]
    );
    assert_eq!(paused["runs"][0]["status"], "complete");

    let sibling = client
        .post(format!("{base}/hooks/sibling"))
        .bearer_auth(SIBLING);
    let other = loopback::mutate(sibling, "fresh", None, StatusCode::ACCEPTED).await?;
    assert_ne!(other["run_id"], accepted["run_id"]);
    release.notify_one();
    wait_status(&base, other["run_id"].as_str().unwrap(), "complete").await??;
    configure(false, false)?;
    assert_eq!(reload().await?["reloaded"], true);
    assert_eq!(loopback::fetch(history()).await?, paused);
    assert_eq!(
        loopback::fetch(preview().bearer_auth(ADMIN)).await?,
        json!({"trigger":"intake","enabled":false,"matched":true,"unmatched":[]})
    );

    configure(true, false)?;
    assert_eq!(reload().await?["reloaded"], true);
    assert_eq!(
        loopback::mutate(trigger(), "fresh", None, StatusCode::OK).await?,
        accepted
    );
    let resumed = loopback::fetch(history()).await?;
    assert_eq!(resumed["enabled"], true);
    assert_eq!(resumed["runs"], paused["runs"]);

    fail_next.store(true, Ordering::Relaxed);
    let event = json!({"order":42});
    let failed = loopback::mutate(
        trigger(),
        "retry-fixture",
        Some(&event),
        StatusCode::ACCEPTED,
    )
    .await?;
    let failed_id = failed["run_id"].as_str().unwrap();
    wait_status(&base, failed_id, "failed").await??;
    let before_retry = loopback::fetch(history()).await?;
    assert_eq!(before_retry["runs"][0]["run_id"], failed_id);
    assert!(before_retry["runs"][0].get("latest_retry").is_none());
    assert_eq!(
        loopback::fetch(only_failures()).await?["runs"][0]["run_id"],
        failed_id
    );
    let retry = || {
        client
            .post(format!("{base}/runs/{failed_id}/retry"))
            .bearer_auth(ADMIN)
    };
    let attempt = loopback::mutate(retry(), "manual-retry", None, StatusCode::ACCEPTED).await?;
    let retry_id = attempt["id"].as_str().unwrap();
    assert_eq!(
        loopback::mutate(retry(), "manual-retry", None, StatusCode::OK).await?["id"],
        retry_id
    );
    assert_eq!(
        loopback::mutate(trigger(), "retry-fixture", Some(&event), StatusCode::OK).await?,
        failed
    );
    let running = loopback::fetch(history()).await?;
    assert_eq!(running["next_before"], before_retry["next_before"]);
    assert_eq!(running["runs"][0]["run_id"], failed_id);
    assert_eq!(running["runs"][0]["status"], "failed");
    assert_eq!(
        running["runs"][0]["latest_retry"],
        json!({"run_id":retry_id,"status":"running"})
    );
    assert_eq!(loopback::fetch(only_failures()).await?, first_failures);

    release.notify_one();
    wait_status(&base, retry_id, "complete").await??;
    let finished = loopback::fetch(history()).await?;
    assert_eq!(finished["runs"][0]["latest_retry"]["status"], "complete");
    assert_eq!(loopback::fetch(only_failures()).await?, first_failures);
    let saved_event: Value = client
        .get(format!("{base}/runs/{retry_id}/source"))
        .bearer_auth(ADMIN)
        .query(&[("ref", "mocon-attachment:1/1"), ("text", "true")])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(saved_event, event);

    let manifest = plugin.join("webhook.toml");
    let original = fs::read_to_string(&manifest)?;
    let rule =
        r#"match = { "/type" = "invoice.paid", "/data/flags/0" = true, "/data/a~1b~0c" = 2 }"#;
    let filtered = original.replacen(
        "prompt = 'From webhook'\n",
        &format!("prompt = 'From webhook'\n{rule}\n"),
        1,
    );
    let queue = root.path().join("plugins/run-queue");
    fs::create_dir_all(&queue)?;
    fs::write(
        queue.join("run-queue.toml"),
        "version=1\nkind='run-queue'\nmax_pending=1\n",
    )?;
    fs::write(&manifest, &filtered)?;
    assert_eq!(reload().await?["reloaded"], true);
    let filtered_history = loopback::fetch(history()).await?;
    assert_eq!(filtered_history["filter_count"], 3);
    assert_eq!(filtered_history["queue_enabled"], false);
    assert_eq!(filtered_history["runs"], finished["runs"]);
    let invite = loopback::fetch(
        client
            .post(format!("{base}/devices/invite"))
            .bearer_auth(ADMIN),
    )
    .await?;
    let device = loopback::fetch(client.post(format!("{base}/pair")).json(&json!({
        "name":"Webhook 检查权限测试", "code":invite["code"]
    })))
    .await?;
    assert_eq!(preview().send().await?.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        preview().bearer_auth(HOOK).send().await?.status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        preview()
            .bearer_auth(device["token"].as_str().unwrap())
            .send()
            .await?
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        preview()
            .bearer_auth(ADMIN)
            .json(&json!([]))
            .send()
            .await?
            .status(),
        StatusCode::BAD_REQUEST,
    );
    assert_eq!(
        preview()
            .bearer_auth(ADMIN)
            .body(vec![b' '; MAX_EVENT + 1])
            .send()
            .await?
            .status(),
        StatusCode::PAYLOAD_TOO_LARGE,
    );
    assert_eq!(
        loopback::mutate(trigger(), "fresh", None, StatusCode::OK).await?,
        accepted
    );
    assert_eq!(
        trigger()
            .header("idempotency-key", "fresh")
            .json(&event)
            .send()
            .await?
            .status(),
        StatusCode::CONFLICT,
    );
    for (nonmatching, unmatched) in [
        (None, json!(["/data/a~1b~0c", "/data/flags/0", "/type"])),
        (
            Some(json!({"type":"invoice.paid","data":{"flags":["true"],"a/b~c":2}})),
            json!(["/data/flags/0"]),
        ),
        (
            Some(json!({"type":"invoice.paid","data":{"flags":[true],"a/b~c":2.0}})),
            json!(["/data/a~1b~0c"]),
        ),
        (
            Some(json!({"type":"invoice.paid","data":{"flags":[true]}})),
            json!(["/data/a~1b~0c"]),
        ),
    ] {
        let request = preview().bearer_auth(ADMIN);
        let request = if let Some(body) = &nonmatching {
            request.json(body)
        } else {
            request
        };
        assert_eq!(
            loopback::fetch(request).await?,
            json!({
                "trigger":"intake", "enabled":true, "matched":false, "unmatched":unmatched,
            })
        );
        assert_eq!(
            loopback::mutate(trigger(), "screened", nonmatching.as_ref(), StatusCode::OK).await?,
            json!({"ignored":true})
        );
    }
    assert_eq!(loopback::fetch(history()).await?, filtered_history);
    assert_eq!(
        trigger()
            .header("idempotency-key", "invalid")
            .json(&json!([]))
            .send()
            .await?
            .status(),
        StatusCode::BAD_REQUEST
    );
    for bad in [
        filtered.replace("~1", "~9"),
        filtered.replace("= true,", "= [true],"),
    ] {
        fs::write(&manifest, bad)?;
        assert_eq!(
            client
                .post(format!("{base}/plugins/reload"))
                .bearer_auth(ADMIN)
                .send()
                .await?
                .status(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(loopback::fetch(history()).await?["filter_count"], 3);
    }
    fs::write(&manifest, &filtered)?;
    let matching = json!({"type":"invoice.paid","data":{"flags":[true],"a/b~c":2}});
    assert_eq!(
        loopback::fetch(preview().bearer_auth(ADMIN).json(&matching)).await?,
        json!({"trigger":"intake","enabled":true,"matched":true,"unmatched":[]})
    );
    assert_eq!(loopback::fetch(history()).await?, filtered_history);
    let admitted =
        loopback::mutate(trigger(), "screened", Some(&matching), StatusCode::ACCEPTED).await?;
    assert_eq!(
        loopback::mutate(trigger(), "busy-but-ignored", None, StatusCode::OK).await?,
        json!({"ignored":true})
    );
    assert_eq!(
        trigger()
            .header("idempotency-key", "no-opt-in")
            .json(&matching)
            .send()
            .await?
            .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        loopback::fetch(history()).await?["runs"][0]["run_id"],
        admitted["run_id"]
    );
    release.notify_one();
    wait_status(&base, admitted["run_id"].as_str().unwrap(), "complete").await??;

    #[cfg(feature = "desktop")]
    {
        let sample = |expected: Trigger, body: Vec<u8>| {
            let client = _commands.upgrade().unwrap();
            let directory = plugin.clone();
            async move {
                super::dispatch(client, move |host| {
                    run_sample(host, &directory, &expected, &body)
                })
                .await
            }
        };
        let expected = crate::plugins::webhook::load(&plugin)?.remove(0);
        assert!(sample(expected.clone(), br"{}".to_vec()).await.is_err());
        let mut stale = expected.clone();
        stale.prompt.push('!');
        assert!(sample(stale, serde_json::to_vec(&matching)?).await.is_err());
        let before_sample = loopback::fetch(history()).await?;
        assert_eq!(before_sample["runs"][0]["run_id"], admitted["run_id"]);
        let (task, turn) = sample(expected, serde_json::to_vec(&matching)?)
            .await
            .map_err(|error| anyhow::anyhow!(error.message))?;
        let rows = loopback::fetch(history()).await?;
        assert_eq!(rows["runs"][0]["source"], "sample");
        assert_eq!(rows["runs"][1]["run_id"], admitted["run_id"]);
        assert!(rows["runs"][1].get("source").is_none());
        let sample_id = rows["runs"][0]["run_id"].as_str().unwrap();
        let stored = History::open_read_only(&History::path(root.path())?)?;
        assert_eq!(stored.edge_run_id(turn)?.as_deref(), Some(sample_id));
        assert_eq!(stored.source_task(turn)?, task);
        release.notify_one();
        wait_status(&base, sample_id, "complete").await??;
        let saved_event: Value = client
            .get(format!("{base}/runs/{sample_id}/source"))
            .bearer_auth(ADMIN)
            .query(&[("ref", "mocon-attachment:1/1"), ("text", "true")])
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        assert_eq!(saved_event, matching);
        assert_eq!(
            loopback::mutate(trigger(), "screened", Some(&matching), StatusCode::OK).await?,
            admitted
        );
    }

    fs::write(
        &manifest,
        filtered.replacen(
            "prompt = 'From webhook'\n",
            "prompt = 'From webhook'\nqueue = true\n",
            1,
        ),
    )?;
    assert_eq!(reload().await?["reloaded"], true);
    assert_eq!(loopback::fetch(history()).await?["queue_enabled"], true);
    let manual = || client.post(format!("{base}/runs")).bearer_auth(ADMIN);
    let occupied = json!({"prompt":"占用到重启", "generic":true});
    loopback::mutate(manual(), "occupy", Some(&occupied), StatusCode::ACCEPTED).await?;
    let queued = loopback::mutate(
        trigger(),
        "queued-event",
        Some(&matching),
        StatusCode::ACCEPTED,
    )
    .await?;
    let queued_id = queued["run_id"].as_str().context("缺少排队运行 ID")?;
    let snapshot = loopback::fetch(
        client
            .get(format!("{base}/runs/{queued_id}"))
            .bearer_auth(ADMIN),
    )
    .await?;
    assert_eq!(snapshot["status"], "queued");
    assert_eq!(snapshot["queue_wait"], json!({"position":1}));
    assert_eq!(
        loopback::fetch(history()).await?["runs"][0]["status"],
        "queued"
    );
    assert_eq!(
        loopback::mutate(trigger(), "queued-event", Some(&matching), StatusCode::OK).await?,
        queued
    );
    assert_eq!(
        loopback::mutate(
            manual(),
            "shared-overflow",
            Some(&occupied),
            StatusCode::CONFLICT
        )
        .await?["error"],
        "任务队列已满",
    );
    let _ = stop.send(());
    server.await??;

    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let resumed_base = format!("http://{}/v1", listener.local_addr()?);
    let (stop, stopped) = tokio::sync::oneshot::channel();
    let host = Host::open(root.path().to_owned())?;
    assert_eq!(host.history.edge_queue_len()?, 1);
    let server = tokio::spawn(super::serve_with_client(
        listener,
        owner,
        host,
        super::DeviceConnections {
            lan: None,
            mesh: None,
            relay: None,
        },
        async {
            let _ = stopped.await;
        },
        |_| {},
    ));
    wait_status(&resumed_base, queued_id, "running").await??;
    assert_eq!(
        loopback::mutate(
            client
                .post(format!("{resumed_base}/hooks/intake"))
                .bearer_auth(HOOK),
            "queued-event",
            Some(&matching),
            StatusCode::OK
        )
        .await?,
        queued
    );
    release.notify_one();
    wait_status(&resumed_base, queued_id, "complete").await??;
    let saved_event: Value = client
        .get(format!("{resumed_base}/runs/{queued_id}/source"))
        .bearer_auth(ADMIN)
        .query(&[("ref", "mocon-attachment:1/1"), ("text", "true")])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(saved_event, matching);
    let _ = stop.send(());
    server.await??;
    model.abort();
    Ok(())
}
