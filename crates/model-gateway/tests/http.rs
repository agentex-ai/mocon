#![cfg(feature = "server")]

use anyhow::{Context, Result, ensure};
use axum::{
    Json, Router,
    body::Body,
    extract::{Path, Query},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, post},
};
use bytes::Bytes;
use futures_util::{StreamExt, stream};
use model_gateway::{Config, Endpoint, Gateway, ProviderRace};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

const SSE: &str = "data: {\"choices\":[{\"delta\":{\"content\":\"流式\"}}]}\n\ndata: [DONE]\n\n";

#[test]
fn provider_locations_follow_manifests_and_preserve_loopback_checks() -> Result<()> {
    let config = Config::parse(r#"
[providers.embedded]
base_url = "http://127.0.0.1:19000/v1"
[providers.lan]
base_url = "http://192.0.2.10/v1"
location = "local"
[providers.unknown]
base_url = "https://example.invalid/v1"
[routes]
on-device = [{provider="embedded",model="local"}]
lan-only = [{provider="lan",model="network"}]
"#)?;
    let cloud = model_gateway::ModelPlugin::parse("cloud", r#"
version = 1
title = "Cloud"
base_url = "https://example.invalid/v1"
location = "cloud"
[models.chat]
model = "test"
"#)?;
    let config = config.with_model_plugins(&[cloud]);
    let gateway = Gateway::new(config.clone())?;
    let stats = serde_json::to_value(gateway.stats())?;
    assert_eq!(stats["embedded"]["location"], "local");
    assert_eq!(stats["lan"]["location"], "local");
    assert_eq!(stats["plugin/cloud"]["location"], "cloud");
    assert!(stats["unknown"].get("location").is_none());
    assert!(gateway.is_loopback_route("on-device"));
    assert!(!gateway.is_loopback_route("lan-only"));
    let restricted = Gateway::new_loopback(config)?;
    assert_eq!(restricted.routes().keys().map(String::as_str).collect::<Vec<_>>(), ["on-device"]);
    Ok(())
}

#[tokio::test]
async fn provider_maintenance_skips_new_requests_and_preserves_order() -> Result<()> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let fixture = Router::new()
        .route("/v1/chat/completions", post(|Json(body): Json<Value>| async move { Json(body) }))
        .route("/v1/models", get(|| async { Json(json!({"data":[{"id":"fast"}]})) }))
        .route("/tasks/job-1", get(|| async { Json(json!({"output":{"task_id":"job-1","task_status":"RUNNING"}})) }));
    let upstream = tokio::spawn(axum::serve(listener, fixture).into_future());
    let root = tempfile::tempdir()?;
    let file = root.path().join("models.toml");
    std::fs::write(&file, format!(r#"
[providers.primary]
base_url = "http://{address}/v1"
[providers.backup]
base_url = "http://{address}/v1"
[providers.media]
base_url = "http://{address}/"
media_protocol = "dashscope-wan"
[routes]
assistant = [{{provider="primary",model="fast"}}, {{provider="backup",model="spare",tools=true}}]
primary-only = [{{provider="primary",model="fast"}}]
picture = [{{provider="media", model="picture", image_generation=true}}]
"#))?;
    let plugin = root.path().join("plugins/provider-maintenance");
    std::fs::create_dir_all(&plugin)?;
    let maintenance = plugin.join("provider-maintenance.toml");
    let base = "version=1\nkind='provider-maintenance'\n";
    std::fs::write(&maintenance, format!("{base}paused=['primary','media']\n"))?;
    let race = root.path().join("plugins/provider-race");
    std::fs::create_dir_all(&race)?;
    std::fs::write(race.join("provider-race.toml"), "version=1\nkind='provider-race'\n[routes]\nassistant=30000\n")?;
    let load = || -> Result<Gateway> {
        let (config, warnings) = Config::load_file(&file)?;
        assert!(warnings.is_empty(), "{warnings:?}");
        Gateway::new(config)
    };
    let gateway = load()?;
    let body = json!({"model":"assistant","messages":[{"role":"user","content":"fixture"}]});
    let routed = gateway.request_chat(body.clone(), false, None, |_| async { Ok(()) })
        .await.map_err(|error| anyhow::anyhow!("{error:?}"))?;
    assert_eq!(routed.attempts[0].provider, "backup");
    let raced = ProviderRace::load(&file, &gateway)?.request(&gateway, body.clone())
        .await.map_err(|error| anyhow::anyhow!("{error:?}"))?;
    assert_eq!(raced.attempts.len(), 1);
    assert_eq!(raced.attempts[0].provider, "backup");
    assert!(gateway.stats()["primary"].paused);
    assert_eq!(gateway.stats()["primary"].attempts, 0);
    assert_eq!(gateway.routes()["assistant"][0].provider, "primary");
    assert!(!gateway.can_chat_text("primary-only"));
    assert!(matches!(gateway.probe_provider("primary").await,
        Some(model_gateway::ProviderProbe::Http { status: 200, .. })));

    let no_route = gateway.request(Endpoint::Embeddings, json!({"model":"primary-only","input":"test"})).await.err();
    assert!(no_route.is_some_and(|error| error.status == 503 && error.attempts.is_empty()));
    let no_image = gateway.request_image(json!({"model":"picture","prompt":"test"}), |_| async { Ok(()) }).await.err();
    assert!(no_image.is_some_and(|error| error.status == 503 && error.attempts.is_empty()));
    assert!(matches!(gateway.poll_image_task("picture", "job-1").await?, model_gateway::ImageTaskStatus::Running));

    std::fs::write(&maintenance, format!("{base}paused=['unknown']\n"))?;
    assert!(load().is_err_and(|error| error.to_string().contains("unknown")));
    std::fs::write(&maintenance, format!("{base}paused=[]\n"))?;
    assert!(load()?.paused_providers().is_empty());
    let resumed = gateway.with_paused_providers(Default::default())?;
    assert_eq!(resumed.stats()["backup"].attempts, gateway.stats()["backup"].attempts);
    let routed = resumed.request(Endpoint::Chat, body.clone()).await.map_err(|error| anyhow::anyhow!("{error:?}"))?;
    assert_eq!(routed.attempts[0].provider, "primary");
    assert!(!resumed.stats()["primary"].paused);
    let existing_run = gateway.request(Endpoint::Chat, body).await.map_err(|error| anyhow::anyhow!("{error:?}"))?;
    assert_eq!(existing_run.attempts[0].provider, "backup");
    upstream.abort();
    Ok(())
}

#[tokio::test]
async fn context_rejection_uses_only_declared_wider_chat_targets() -> Result<()> {
    let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let address = upstream.local_addr()?;
    let fixture = Router::new().route(
        "/v1/chat/completions",
        post(|Json(body): Json<Value>| async move {
            let model = body["model"].as_str().unwrap_or_default();
            match model {
                "small" | "medium" => (
                    StatusCode::BAD_REQUEST,
                    Json(json!({"error":{"code":"context_length_exceeded","model":model}})),
                )
                    .into_response(),
                "invalid" => (
                    StatusCode::BAD_REQUEST,
                    Json(json!({"error":{"code":"invalid_request"}})),
                )
                    .into_response(),
                "busy" => StatusCode::SERVICE_UNAVAILABLE.into_response(),
                "large" => ([("content-type", "text/event-stream")], SSE).into_response(),
                _ => panic!("unexpected fallback model {model}"),
            }
        }),
    );
    let upstream = tokio::spawn(axum::serve(upstream, fixture).into_future());
    let root = tempfile::tempdir()?;
    let config_path = root.path().join("models.toml");
    let source = format!(
        r#"
[providers.primary]
base_url = "http://{address}/v1"
[providers.backup]
base_url = "http://{address}/v1"
[routes]
full = [
  {{provider="primary",model="small",context_window=4096,tools=true}},
  {{provider="backup",model="unknown",tools=true}},
  {{provider="backup",model="equal",context_window=4096,tools=true}},
  {{provider="backup",model="text-only",context_window=65536,tools=false}},
  {{provider="backup",model="medium",context_window=16384,tools=true}},
  {{provider="primary",model="intermediate",context_window=8192,tools=true}},
  {{provider="backup",model="large",context_window=65536,tools=true}},
]
unavailable = [
  {{provider="primary",model="small",context_window=4096}},
  {{provider="backup",model="busy",context_window=65536}},
]
invalid = [
  {{provider="primary",model="invalid",context_window=4096}},
  {{provider="backup",model="large",context_window=65536}},
]
hedged = [
  {{provider="primary",model="small",context_window=4096}},
  {{provider="backup",model="large",context_window=65536}},
]
"#
    );
    let body = |alias| json!({"model":alias,"stream":true,"messages":[{"role":"user","content":"fixture"}]});
    let off = Gateway::new(Config::parse(&source)?)?;
    let routed = off
        .request(Endpoint::Chat, body("hedged"))
        .await
        .map_err(|error| anyhow::anyhow!("{error:?}"))?;
    assert_eq!(routed.response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(routed.attempts.len(), 1);

    std::fs::write(&config_path, source)?;
    let diagnostics = root.path().join("plugins/upstream-diagnostics");
    std::fs::create_dir_all(&diagnostics)?;
    std::fs::write(
        diagnostics.join("upstream-diagnostics.toml"),
        include_str!("../../../plugins/upstream-diagnostics/upstream-diagnostics.toml"),
    )?;
    let (config, errors) = Config::load_file(&config_path)?;
    assert!(errors.is_empty());
    let gateway = Gateway::new(config)?;
    let routed = gateway
        .request_chat(body("full"), false, None, |_| async { Ok(()) })
        .await
        .map_err(|error| anyhow::anyhow!("{error:?}"))?;
    let models: Vec<_> = routed
        .attempts
        .iter()
        .map(|attempt| attempt.model.as_str())
        .collect();
    assert_eq!(models, ["small", "medium", "large"]);
    assert_eq!(routed.response.text().await?, SSE);

    let routed = gateway
        .request(Endpoint::Chat, body("unavailable"))
        .await
        .map_err(|error| anyhow::anyhow!("{error:?}"))?;
    assert_eq!(routed.attempts.len(), 2);
    assert_eq!(routed.attempts[1].status, Some(503));
    assert_eq!(routed.response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(
        routed.response.json::<Value>().await?["error"]["model"],
        "small"
    );
    let invalid = gateway
        .request(Endpoint::Chat, body("invalid"))
        .await
        .map_err(|error| anyhow::anyhow!("{error:?}"))?;
    assert_eq!(invalid.response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(invalid.attempts.len(), 1);

    let racing = root.path().join("plugins/provider-race");
    std::fs::create_dir_all(&racing)?;
    std::fs::write(
        racing.join("provider-race.toml"),
        "version=1\nkind='provider-race'\n[routes]\nhedged=3000\n",
    )?;
    let race = ProviderRace::load(&config_path, &gateway)?;
    let routed = race
        .request(&gateway, body("hedged"))
        .await
        .map_err(|error| anyhow::anyhow!("{error:?}"))?;
    assert_eq!(routed.attempts.len(), 2);
    assert_eq!(routed.attempts[0].model, "small");
    assert_eq!(routed.attempts[1].model, "large");
    assert_eq!(routed.response.status(), StatusCode::OK);
    upstream.abort();
    Ok(())
}

#[tokio::test]
async fn optional_upstream_diagnostics_classifies_errors_and_preserves_failure_bodies() -> Result<()>
{
    const QUOTA: &str =
        r#"{"error":{"code":"insufficient_quota","message":"private-upstream-detail"}}"#;
    const RATE: &str = r#"{"error":{"code":"rate_limit_exceeded"}}"#;
    const CONTEXT: &str = r#"{"error":{"code":"context_length_exceeded"}}"#;
    let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let address = upstream.local_addr()?;
    let release = Arc::new(tokio::sync::Notify::new());
    let gate = Arc::clone(&release);
    let fixture = Router::new()
        .route("/primary/chat/completions", post(move |Json(body): Json<Value>| {
            let gate = gate.clone();
            async move {
                let json = [("content-type", "application/json")];
                match body["messages"][0]["content"].as_str() {
                    Some("quota" | "rate") => (
                        StatusCode::TOO_MANY_REQUESTS,
                        [("content-type", "application/json"), ("retry-after", "0")],
                        if body["messages"][0]["content"] == "quota" { QUOTA } else { RATE },
                    ).into_response(),
                    Some("context") => (StatusCode::BAD_REQUEST, json, CONTEXT).into_response(),
                    Some("large") => (
                        StatusCode::BAD_REQUEST,
                        Json(json!({"error":{"code":"context_length_exceeded","message":"x".repeat(17*1024)}})),
                    ).into_response(),
                    Some("slow") => {
                        let chunks = stream::iter([Ok::<_, std::io::Error>(Bytes::from_static(&CONTEXT.as_bytes()[..10]))])
                            .chain(stream::once(async move {
                                gate.notified().await;
                                Ok(Bytes::from_static(&CONTEXT.as_bytes()[10..]))
                            }));
                        (StatusCode::BAD_REQUEST, json, Body::from_stream(chunks)).into_response()
                    }
                    _ => ([("content-type", "text/event-stream")], SSE).into_response(),
                }
            }
        }))
        .route("/standby/chat/completions", post(|| async {
            ([("content-type", "text/event-stream")], SSE)
        }));
    let upstream = tokio::spawn(axum::serve(upstream, fixture).into_future());
    let root = tempfile::tempdir()?;
    let config = root.path().join("models.toml");
    std::fs::write(
        &config,
        format!(
            r#"
[providers.primary]
base_url = "http://{address}/primary"
[providers.standby]
base_url = "http://{address}/standby"
[routes]
chat = [{{provider="primary",model="one"}}]
hedged = [{{provider="primary",model="one"}},{{provider="standby",model="two"}}]
"#
        ),
    )?;
    let plugin = root.path().join("plugins/upstream-diagnostics");
    std::fs::create_dir_all(&plugin)?;
    std::fs::write(
        plugin.join("upstream-diagnostics.toml"),
        include_str!("../../../plugins/upstream-diagnostics/upstream-diagnostics.toml"),
    )?;
    let disabled = plugin.join(".mocon-disabled");
    std::fs::write(&disabled, "")?;
    let race = root.path().join("plugins/provider-race");
    std::fs::create_dir_all(&race)?;
    std::fs::write(
        race.join("provider-race.toml"),
        "version=1\nkind='provider-race'\n[routes]\nhedged=250\n",
    )?;
    let start = || async {
        let mut child = Process(
            Command::new(env!("CARGO_BIN_EXE_model-gateway"))
                .arg(&config)
                .arg("127.0.0.1:0")
                .stdout(Stdio::piped())
                .spawn()?,
        );
        let stdout = child.0.stdout.take().context("missing gateway stdout")?;
        let base = tokio::time::timeout(
            Duration::from_secs(10),
            tokio::task::spawn_blocking(move || BufReader::new(stdout).lines().next().transpose()),
        )
        .await???
        .context("gateway did not start")?;
        Ok::<_, anyhow::Error>((child, base))
    };
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()?;
    let post = |base: &str, model: &str, text: &str| {
        client
            .post(format!("{base}/v1/chat/completions"))
            .json(&json!({"model":model,"stream":true,"messages":[{"role":"user","content":text}]}))
    };
    let stats = |base: &str| client.get(format!("{base}/stats"));
    let (child, base) = start().await?;
    assert_eq!(
        post(&base, "chat", "quota").send().await?.text().await?,
        QUOTA
    );
    let off: Value = stats(&base)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(off["primary"]["last_status"], 429);
    assert!(off["primary"].get("last_failure").is_none());
    drop(child);
    std::fs::remove_file(disabled)?;
    let (_child, base) = start().await?;
    for (prompt, body, status, failure) in [
        (
            "quota",
            QUOTA,
            StatusCode::TOO_MANY_REQUESTS,
            "quota_exhausted",
        ),
        ("rate", RATE, StatusCode::TOO_MANY_REQUESTS, "rate_limited"),
        (
            "context",
            CONTEXT,
            StatusCode::BAD_REQUEST,
            "context_too_long",
        ),
    ] {
        let response = post(&base, "chat", prompt).send().await?;
        assert_eq!(response.status(), status);
        if status == StatusCode::TOO_MANY_REQUESTS {
            assert_eq!(response.headers()["retry-after"], "0");
        }
        assert_eq!(response.text().await?, body);
        let report: Value = stats(&base)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        assert_eq!(report["primary"]["last_failure"], failure);
        assert!(!report.to_string().contains("private-upstream-detail"));
    }
    let slow = post(&base, "chat", "slow").send().await?;
    assert_eq!(slow.status(), StatusCode::BAD_REQUEST);
    release.notify_one();
    assert_eq!(slow.text().await?, CONTEXT);
    let report: Value = stats(&base)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert!(report["primary"].get("last_failure").is_none());
    let large = post(&base, "chat", "large").send().await?;
    assert_eq!(large.status(), StatusCode::BAD_REQUEST);
    let large: Value = large.json().await?;
    assert_eq!(large["error"]["message"].as_str().unwrap().len(), 17 * 1024);
    let report: Value = stats(&base)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert!(report["primary"].get("last_failure").is_none());

    assert_eq!(
        post(&base, "hedged", "quota")
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?,
        SSE
    );
    let report: Value = stats(&base)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(report["primary"]["last_failure"], "quota_exhausted");
    assert!(report["standby"].get("last_failure").is_none());
    post(&base, "chat", "ok").send().await?.error_for_status()?;
    let report: Value = stats(&base)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert!(report["primary"].get("last_failure").is_none());
    upstream.abort();
    Ok(())
}

#[tokio::test]
async fn standalone_provider_race_only_dispatches_a_standby_for_slow_plain_chat() -> Result<()> {
    const STANDBY_SSE: &str = ": keepalive\r\n\r\ndata: {\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\r\n\r\ndata: {\"choices\":[{\"delta\":{\"content\":\"来自备选\"}}]}\r\n\r\ndata: [DONE]\r\n\r\n";
    const REFUSAL_SSE: &str =
        "data: {\"choices\":[{\"delta\":{\"refusal\":\"refused\"}}]}\n\ndata: [DONE]\n\n";
    let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let address = upstream.local_addr()?;
    let standby_calls = Arc::new(AtomicUsize::new(0));
    let fixture_calls = standby_calls.clone();
    let entered = Arc::new(tokio::sync::Notify::new());
    let fixture_entered = entered.clone();
    let routes = Router::new()
        .route(
            "/primary/chat/completions",
            post(|Json(body): Json<Value>| async move {
                match body["messages"][0]["content"].as_str() {
                    Some("slow" | "cancel both") => std::future::pending::<()>().await,
                    Some("stall after headers") => {
                        let heartbeat = Bytes::from_static(b": keepalive\n\nevent: ping\ndata: ping\n\ndata: {\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\n");
                        let chunks = stream::iter([Ok::<_, std::io::Error>(heartbeat)]).chain(stream::pending());
                        return ([("content-type", "text/event-stream")], Body::from_stream(chunks)).into_response();
                    }
                    Some("empty stream") => {
                        return ([("content-type", "text/event-stream")], "data: [DONE]\n\n").into_response();
                    }
                    Some("refusal") => {
                        return ([("content-type", "text/event-stream")], REFUSAL_SSE).into_response();
                    }
                    Some("tool request" | "ordinary") => {
                        tokio::time::sleep(Duration::from_millis(500)).await
                    }
                    Some("invalid") => return StatusCode::BAD_REQUEST.into_response(),
                    Some("failed") => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
                    _ => {}
                }
                ([("content-type", "text/event-stream")], SSE).into_response()
            }),
        )
        .route(
            "/standby/chat/completions",
            post(move |Json(body): Json<Value>| {
                let calls = fixture_calls.clone();
                let entered = fixture_entered.clone();
                async move {
                    calls.fetch_add(1, Ordering::Relaxed);
                    if body["messages"][0]["content"] == "cancel both" {
                        entered.notify_one();
                        std::future::pending::<()>().await;
                    }
                    let bytes = STANDBY_SSE.as_bytes();
                    let split = STANDBY_SSE.find('来').unwrap() + 1;
                    let chunks = stream::iter([
                        Ok::<_, std::io::Error>(Bytes::from_static(&bytes[..split])),
                        Ok(Bytes::from_static(&bytes[split..])),
                    ]);
                    ([("content-type", "text/event-stream; charset=utf-8")], Body::from_stream(chunks))
                }
            }),
        );
    let upstream = tokio::spawn(async move { axum::serve(upstream, routes).await });
    let fixture = tempfile::tempdir()?;
    let config = fixture.path().join("models.toml");
    std::fs::write(
        &config,
        format!(
            r#"
[providers.primary]
base_url = "http://{address}/primary"
[providers.standby]
base_url = "http://{address}/standby"
[routes]
hedged = [{{provider="primary",model="one"}},{{provider="standby",model="two"}}]
ordinary = [{{provider="primary",model="one"}},{{provider="standby",model="two"}}]
"#
        ),
    )?;
    let plugin = fixture.path().join("plugins/provider-race");
    std::fs::create_dir_all(&plugin)?;
    std::fs::write(
        plugin.join("provider-race.toml"),
        "version = 1\nkind = 'provider-race'\n[routes]\nhedged = 250\n",
    )?;
    let mut child = Process(
        Command::new(env!("CARGO_BIN_EXE_model-gateway"))
            .arg(&config)
            .arg("127.0.0.1:0")
            .stdout(Stdio::piped())
            .spawn()?,
    );
    let stdout = child.0.stdout.take().context("missing gateway stdout")?;
    let base = tokio::time::timeout(
        Duration::from_secs(10),
        tokio::task::spawn_blocking(move || BufReader::new(stdout).lines().next().transpose()),
    )
    .await???
    .context("gateway failed to start")?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()?;
    let chat = |alias: &str, text: &str| json!({"model":alias,"stream":true,"messages":[{"role":"user","content":text}]});
    let post = |request: Value| {
        client
            .post(format!("{base}/v1/chat/completions"))
            .json(&request)
    };

    assert_eq!(
        post(chat("hedged", "quick"))
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?,
        SSE
    );
    assert_eq!(
        post(chat("hedged", "invalid")).send().await?.status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        post(chat("ordinary", "ordinary"))
            .send()
            .await?
            .text()
            .await?,
        SSE
    );
    let mut tool = chat("hedged", "tool request");
    tool["tools"] = json!([{"type":"function","function":{"name":"fixture"}}]);
    assert_eq!(post(tool).send().await?.text().await?, SSE);
    assert_eq!(
        post(chat("hedged", "refusal")).send().await?.text().await?,
        REFUSAL_SSE
    );
    assert_eq!(standby_calls.load(Ordering::Relaxed), 0);
    for prompt in ["slow", "failed", "stall after headers", "empty stream"] {
        let response = post(chat("hedged", prompt))
            .send()
            .await?
            .error_for_status()?;
        assert_eq!(
            response.bytes().await?.as_ref(),
            STANDBY_SSE.as_bytes(),
            "{prompt}"
        );
    }
    assert_eq!(standby_calls.load(Ordering::Relaxed), 4);
    let stats: Value = client
        .get(format!("{base}/stats"))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(stats["primary"]["attempts"], 9);
    assert_eq!(stats["primary"]["headers_ok"], 6);
    assert_eq!(stats["primary"]["race_cancelled"], 2);
    assert_eq!(stats["standby"]["attempts"], 4);

    let (local_config, _) = Config::load_file(&config)?;
    let gateway = Gateway::new(local_config)?;
    let race = ProviderRace::load(&config, &gateway)?;
    tokio::time::timeout(Duration::from_secs(5), async {
        tokio::select! {
            _ = entered.notified() => Ok(()),
            _ = race.request(&gateway, chat("hedged", "cancel both")) => anyhow::bail!("race returned before cancellation"),
        }
    }).await??;
    for provider in ["primary", "standby"] {
        let stats = &gateway.stats()[provider];
        assert_eq!(stats.attempts, 1);
        assert_eq!(stats.race_cancelled, 1);
        assert!(stats.last_status.is_none());
    }
    upstream.abort();
    Ok(())
}

#[tokio::test]
async fn model_plugin_circuit_skips_failed_upstream_and_allows_one_recovery_probe() -> Result<()> {
    let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let address = upstream.local_addr()?;
    let calls = Arc::new(AtomicUsize::new(0));
    let entered = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    let routes = Router::new()
        .route(
            "/backup/chat/completions",
            post(|| async { StatusCode::OK }),
        )
        .route(
            "/primary/chat/completions",
            post({
                let (calls, entered, release) = (calls.clone(), entered.clone(), release.clone());
                move || {
                    let (calls, entered, release) =
                        (calls.clone(), entered.clone(), release.clone());
                    async move {
                        match calls.fetch_add(1, Ordering::Relaxed) {
                            0 | 1 => StatusCode::SERVICE_UNAVAILABLE,
                            2 => {
                                entered.notify_one();
                                release.notified().await;
                                StatusCode::OK
                            }
                            _ => StatusCode::OK,
                        }
                    }
                }
            }),
        );
    let server = tokio::spawn(async move { axum::serve(upstream, routes).await });

    let fixture = tempfile::tempdir()?;
    let config = fixture.path().join("models.toml");
    let plugin = fixture.path().join("plugins/primary");
    std::fs::create_dir_all(&plugin)?;
    std::fs::write(
        plugin.join("model.toml"),
        format!(
            r#"
version = 1
title = "Primary"
base_url = "http://{address}/primary"
[models.chat]
model = "one"
tools = true
[circuit_breaker]
failures = 2
cooldown_seconds = 1
"#
        ),
    )?;
    std::fs::write(
        &config,
        format!(
            r#"
[providers.backup]
base_url = "http://{address}/backup"
[routes]
mixed = [{{provider="plugin/primary",model="one"}},{{provider="backup",model="two",tools=true}}]
"#
        ),
    )?;
    let (config, errors) = Config::load_file(&config)?;
    assert!(errors.is_empty(), "{errors:?}");
    let gateway = Gateway::new(config)?;
    let request = |route| gateway.request(Endpoint::Chat, json!({"model":route}));
    for _ in 0..2 {
        let routed = request("mixed")
            .await
            .map_err(|err| anyhow::anyhow!(err.message))?;
        assert_eq!(routed.attempts.len(), 2);
        assert_eq!(routed.response.status(), StatusCode::OK);
    }
    let circuit = || {
        gateway.stats()["plugin/primary"]
            .circuit_breaker
            .clone()
            .unwrap()
    };
    assert_eq!(circuit().state, "open");
    let fallback = gateway
        .request_chat(json!({"model":"mixed"}), false, None, |target| {
            assert_eq!(target.provider, "backup");
            async { Ok(()) }
        })
        .await
        .map_err(|err| anyhow::anyhow!(err.message))?;
    assert_eq!(fallback.attempts.len(), 1);
    let blocked = request("primary/chat")
        .await
        .err()
        .context("circuit should reject")?;
    assert_eq!(blocked.status, 503);
    assert!(blocked.attempts.is_empty());

    tokio::time::sleep(Duration::from_secs(1)).await;
    let limited = gateway
        .request_chat(json!({"model":"primary/chat"}), false, None, |_| async {
            Err("budget exhausted".into())
        })
        .await
        .err()
        .context("reservation should reject")?;
    assert_eq!(limited.message, "budget exhausted");
    assert_eq!(circuit().state, "half_open");
    assert!(!circuit().probing);
    let probe = gateway.clone();
    let probe = tokio::spawn(async move {
        probe
            .request(Endpoint::Chat, json!({"model":"mixed"}))
            .await
    });
    tokio::time::timeout(Duration::from_secs(5), entered.notified()).await?;
    assert_eq!(circuit().state, "half_open");
    assert!(circuit().probing);
    let concurrent = request("mixed")
        .await
        .map_err(|err| anyhow::anyhow!(err.message))?;
    assert_eq!(concurrent.attempts.len(), 1);
    assert_eq!(concurrent.attempts[0].provider, "backup");
    release.notify_one();
    let recovered = probe.await?.map_err(|err| anyhow::anyhow!(err.message))?;
    assert_eq!(recovered.attempts[0].provider, "plugin/primary");
    assert_eq!(circuit().state, "closed");
    assert!(!circuit().probing);
    assert_eq!(circuit().consecutive_failures, 0);
    assert_eq!(calls.load(Ordering::Relaxed), 3);
    server.abort();
    Ok(())
}

#[tokio::test]
async fn desktop_tries_ready_routes_beyond_skipped_entries_within_request_budget() -> Result<()> {
    let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let address = upstream.local_addr()?;
    let flaky_attempts = Arc::new(AtomicUsize::new(0));
    let routes = Router::new().route(
        "/{provider}/chat/completions",
        post(move |Path(provider): Path<String>| {
            let flaky_attempts = flaky_attempts.clone();
            async move {
                match provider.as_str() {
                    "limited" => {
                        (StatusCode::SERVICE_UNAVAILABLE, [("retry-after", "120")]).into_response()
                    }
                    "busy" => StatusCode::SERVICE_UNAVAILABLE.into_response(),
                    "ready" => StatusCode::OK.into_response(),
                    "flaky" if flaky_attempts.fetch_add(1, Ordering::Relaxed) == 0 => {
                        (StatusCode::SERVICE_UNAVAILABLE, [("retry-after", "0")]).into_response()
                    }
                    "flaky" => StatusCode::OK.into_response(),
                    provider => panic!("unexpected provider {provider}"),
                }
            }
        }),
    );
    let server = tokio::spawn(async move { axum::serve(upstream, routes).await });
    let config = format!(
        r#"
[providers.limited]
base_url = "http://{address}/limited"
[providers.busy]
base_url = "http://{address}/busy"
[providers.ready]
base_url = "http://{address}/ready"
[providers.flaky]
base_url = "http://{address}/flaky"
[providers.unconfigured]
base_url = "http://{address}/unconfigured"
api_key_env = "invalid-env-name"
[routes]
available = [
  {{provider="unconfigured",model="unconfigured"}},
  {{provider="limited",model="limited",tools=true}},
  {{provider="limited",model="limited-backup-a",tools=true}},
  {{provider="limited",model="limited-backup-b",tools=true}},
  {{provider="ready",model="ready",tools=true}},
]
bounded = [
  {{provider="busy",model="one"}},
  {{provider="busy",model="two",tools=true}},
  {{provider="busy",model="three",tools=true}},
  {{provider="busy",model="four",tools=true}},
  {{provider="ready",model="ready",tools=true}},
]
retry = [
  {{provider="flaky",model="retryable"}},
  {{provider="unconfigured",model="unconfigured",tools=true}},
]
cooldown = [
  {{provider="unconfigured",model="unconfigured"}},
  {{provider="limited",model="limited",tools=true}},
]
stream = [
  {{provider="ready",model="ready"}},
  {{provider="busy",model="without-explicit-tools"}},
  {{provider="flaky",model="flaky",tools=true}},
]
"#
    );
    let gateway = Gateway::new(Config::parse(&config)?)?;
    let request = |route: &str| {
        let body = json!({"model": route});
        gateway.request_chat(body, false, None, |_| async { Ok(()) })
    };
    let ready = tokio::time::timeout(Duration::from_secs(5), request("available"))
        .await?
        .map_err(|err| anyhow::anyhow!("{}", err.message))?;
    assert_eq!(ready.response.status(), StatusCode::OK);
    assert_eq!(
        ready
            .attempts
            .iter()
            .map(|a| a.provider.as_str())
            .collect::<Vec<_>>(),
        ["limited", "ready"]
    );
    let cooling = request("cooldown")
        .await
        .err()
        .context("cooldown should report a wait")?;
    assert_eq!(cooling.status, 429);
    assert!(cooling.attempts.is_empty());
    let stats = gateway.stats();
    assert!((1..=120_000).contains(&stats["limited"].backoff_ms.unwrap()));
    assert!(stats["unconfigured"].credentials_unavailable);
    assert!(stats["ready"].backoff_ms.is_none());
    let bounded = request("bounded")
        .await
        .map_err(|err| anyhow::anyhow!("{}", err.message))?;
    assert_eq!(bounded.response.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(bounded.attempts.len(), 4);
    assert!(
        bounded
            .attempts
            .iter()
            .all(|attempt| attempt.provider == "busy")
    );
    let retried = request("retry")
        .await
        .map_err(|err| anyhow::anyhow!("{}", err.message))?;
    assert_eq!(retried.response.status(), StatusCode::OK);
    assert_eq!(
        retried
            .attempts
            .iter()
            .map(|a| a.provider.as_str())
            .collect::<Vec<_>>(),
        ["flaky", "flaky"]
    );
    let initial = request("stream")
        .await
        .map_err(|err| anyhow::anyhow!("{}", err.message))?;
    assert_eq!(initial.attempts[0].provider, "ready");
    gateway.report_stream_stall(&initial.attempts[0].provider);
    let continued = request("stream")
        .await
        .map_err(|err| anyhow::anyhow!("{}", err.message))?;
    assert_eq!(continued.response.status(), StatusCode::OK);
    assert_eq!(continued.attempts.len(), 1);
    assert_eq!(continued.attempts[0].provider, "flaky");

    let restarted = Gateway::new(Config::parse(&config)?)?;
    for (images, expected) in [(false, "flaky"), (true, "ready")] {
        let resumed = restarted
            .request_chat(
                json!({"model":"stream"}),
                images,
                Some("ready"),
                |_| async { Ok(()) },
            )
            .await
            .map_err(|err| anyhow::anyhow!("{}", err.message))?;
        assert_eq!(resumed.attempts.len(), 1);
        assert_eq!(resumed.attempts[0].provider, expected);
    }
    server.abort();
    Ok(())
}

struct Process(Child);

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[tokio::test]
async fn standalone_model_verification_checks_the_selected_native_tool_round_trip() -> Result<()> {
    let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let address = upstream.local_addr()?;
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = calls.clone();
    let fixture = Router::new().route("/v1/messages", post(move |headers: HeaderMap, Json(body): Json<Value>| {
        seen.fetch_add(1, Ordering::Relaxed);
        async move {
            assert_eq!(headers["x-api-key"], "fixture-upstream-key");
            if body["model"] == "rejected" {
                return (StatusCode::UNAUTHORIZED, "private upstream body").into_response();
            }
            assert_eq!(body["model"], "native-fixture");
            assert_eq!(body["stream"], true);
            let (mut frames, reason) = if body["tools"].is_null() {
                (vec![json!({"type":"content_block_delta","delta":{"type":"text_delta","text":"Hello"}})], "end_turn")
            } else if body["messages"].as_array().unwrap().len() == 1 {
                assert_eq!(body["tools"][0]["name"], "mocon_probe");
                (vec![
                    json!({"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":"call_fixture","name":"mocon_probe","input":{}}}),
                    json!({"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{"}}),
                    json!({"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"}"}}),
                ], "tool_use")
            } else {
                let receipt = &body["messages"][2]["content"][0];
                assert_eq!(receipt["type"], "tool_result");
                assert_eq!(receipt["tool_use_id"], "call_fixture");
                let code = receipt["content"].as_str().unwrap();
                assert!(code.starts_with("MOCON-"));
                (vec![json!({"type":"content_block_delta","delta":{"type":"text_delta","text":code}})], "end_turn")
            };
            frames.extend([
                json!({"type":"message_delta","delta":{"stop_reason":reason}}),
                json!({"type":"message_stop"}),
            ]);
            let body: String = frames.into_iter().map(|packet| format!("data: {packet}\r\n\r\n")).collect();
            ([("content-type", "text/event-stream")], body).into_response()
        }
    }))
    .route("/v1/chat/completions", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
        assert_eq!(headers["authorization"], "Bearer fixture-upstream-key");
        assert_eq!(body["stream"], true);
        assert_eq!(body["messages"][0]["role"], "user");
        assert!(body.get("tools").is_none());
        match body["model"].as_str().unwrap() {
            "responses-only" => StatusCode::BAD_REQUEST.into_response(),
            "wrong-response" => StatusCode::NOT_FOUND.into_response(),
            "chat-only" => ([("content-type", "text/event-stream")], SSE).into_response(),
            "rejected" => StatusCode::UNAUTHORIZED.into_response(),
            model => panic!("unexpected Chat Completions probe for {model}"),
        }
    }))
    .route("/v1/responses", post(|headers: HeaderMap, Json(body): Json<Value>| async move {
        assert_eq!(headers["authorization"], "Bearer fixture-upstream-key");
        assert_eq!(body["stream"], true);
        assert_eq!(body["input"][0]["role"], "user");
        assert!(body.get("tools").is_none());
        match body["model"].as_str().unwrap() {
            "responses-only" => ([("content-type", "text/event-stream")], concat!(
                "data: {\"type\":\"response.output_text.delta\",\"delta\":\"Hello\"}\n\n",
                "data: {\"type\":\"response.completed\",\"response\":{\"status\":\"completed\",\"output\":[],\"usage\":{\"input_tokens\":8,\"output_tokens\":1,\"total_tokens\":9}}}\n\n",
            )).into_response(),
            "chat-only" => StatusCode::METHOD_NOT_ALLOWED.into_response(),
            "wrong-response" => ([("content-type", "text/html")], "<html>not an API</html>").into_response(),
            model => panic!("unexpected Responses probe for {model}"),
        }
    }));
    let server = tokio::spawn(axum::serve(upstream, fixture).into_future());
    let root = tempfile::tempdir()?;
    let config = root.path().join("models.toml");
    std::fs::write(
        &config,
        format!(
            r#"
client_key_env = "MOCON_VERIFY_FIXTURE_CLIENT"
[providers.native]
base_url = "http://{address}/v1"
protocol = "anthropic-messages"
api_key_env = "MOCON_VERIFY_FIXTURE_UPSTREAM"
[providers.bad-root]
base_url = "http://{address}/v1/messages"
[providers.openai]
base_url = "http://{address}/v1"
api_key_env = "MOCON_VERIFY_FIXTURE_UPSTREAM"
[providers.responses]
base_url = "http://{address}/v1"
protocol = "openai-responses"
api_key_env = "MOCON_VERIFY_FIXTURE_UPSTREAM"
[routes]
local = [{{provider="native",model="rejected"}},{{provider="native",model="native-fixture",tools=true}}]
bad-root = [{{provider="bad-root",model="native-fixture"}}]
openai = [{{provider="openai",model="responses-only"}},{{provider="openai",model="wrong-response"}},{{provider="openai",model="rejected"}}]
responses = [{{provider="responses",model="chat-only"}}]
"#
        ),
    )?;
    let plugin = root.path().join("plugins/model-verification");
    std::fs::create_dir_all(&plugin)?;
    std::fs::write(
        plugin.join("model-verification.toml"),
        include_str!("../../../plugins/model-verification/model-verification.toml"),
    )?;
    let usage_plugin = root.path().join("plugins/model-usage");
    std::fs::create_dir_all(&usage_plugin)?;
    std::fs::write(usage_plugin.join("model-usage.toml"), "version=1\nkind='model-usage'\n")?;
    let disabled = plugin.join(".mocon-disabled");
    std::fs::write(&disabled, "")?;
    let start = || async {
        let mut process = Process(
            Command::new(env!("CARGO_BIN_EXE_model-gateway"))
                .arg(&config)
                .arg("127.0.0.1:0")
                .env("MOCON_VERIFY_FIXTURE_CLIENT", "fixture-client-key")
                .env("MOCON_VERIFY_FIXTURE_UPSTREAM", "fixture-upstream-key")
                .stdout(Stdio::piped())
                .spawn()?,
        );
        let stdout = process.0.stdout.take().context("missing gateway stdout")?;
        let base = tokio::time::timeout(
            Duration::from_secs(12),
            tokio::task::spawn_blocking(move || BufReader::new(stdout).lines().next().transpose()),
        )
        .await???
        .context("gateway did not start")?;
        Ok::<_, anyhow::Error>((process, base))
    };
    let client = reqwest::Client::new();
    let verify = |base: &str, index| {
        client
            .post(format!("{base}/v1/model-verification"))
            .json(&json!({"route":"local","index":index}))
    };
    let (process, base) = start().await?;
    assert_eq!(
        verify(&base, 1)
            .bearer_auth("fixture-client-key")
            .send()
            .await?
            .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(calls.load(Ordering::Relaxed), 0);
    drop(process);
    std::fs::remove_file(disabled)?;
    let (_process, base) = start().await?;
    assert_eq!(
        verify(&base, 1).send().await?.status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        verify(&base, 2)
            .bearer_auth("fixture-client-key")
            .send()
            .await?
            .status(),
        StatusCode::NOT_FOUND
    );
    let report: Value = verify(&base, 1)
        .bearer_auth("fixture-client-key")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(report["provider"], "native");
    assert_eq!(report["model"], "native-fixture");
    assert_eq!(report["protocol"], "anthropic-messages");
    assert_eq!(report["request_url"], format!("http://{address}/v1/messages"));
    assert_eq!(report["chat"]["http_status"], 200);
    assert_eq!(report["tools"]["http_status"], 200);
    assert_eq!(report["chat"]["error"], Value::Null);
    assert_eq!(report["tools"]["error"], Value::Null);
    assert!(report["chat"]["elapsed_ms"].is_u64());
    assert!(report["tools"]["elapsed_ms"].is_u64());
    assert_eq!(calls.load(Ordering::Relaxed), 3);
    let failed: Value = verify(&base, 0)
        .bearer_auth("fixture-client-key")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(
        failed["chat"]["error"],
        "HTTP 401 · 平台拒绝了令牌或模型权限"
    );
    assert_eq!(failed["tools"], Value::Null);
    assert_eq!(failed["chat"]["http_status"], 401);
    assert!(failed.get("suggestion").is_none());
    let wrong_endpoint: Value = client.post(format!("{base}/v1/model-verification"))
        .bearer_auth("fixture-client-key")
        .json(&json!({"route":"bad-root"}))
        .send().await?.error_for_status()?.json().await?;
    assert_eq!(wrong_endpoint["request_url"], format!("http://{address}/v1/messages/chat/completions"));
    assert_eq!(wrong_endpoint["chat"]["http_status"], 404);
    assert_eq!(wrong_endpoint["suggestion"], json!({
        "base_url":format!("http://{address}/v1/"), "protocol":"anthropic-messages"
    }));
    assert_eq!(wrong_endpoint["tools"], Value::Null);
    assert!(wrong_endpoint.get("alternative").is_none());
    assert_eq!(calls.load(Ordering::Relaxed), 4);
    let diagnose = async |route: &str, index: usize| {
        client.post(format!("{base}/v1/model-verification"))
            .bearer_auth("fixture-client-key")
            .json(&json!({"route":route,"index":index}))
            .send().await?.error_for_status()?.json::<Value>().await
    };
    for (route, status, protocol, operation) in [
        ("openai", 400, "openai-responses", "responses"),
        ("responses", 405, "openai-chat", "chat/completions"),
    ] {
        let report = diagnose(route, 0).await?;
        assert_eq!(report["chat"]["http_status"], status);
        assert_eq!(report["tools"], Value::Null);
        assert_eq!(report["alternative"]["protocol"], protocol);
        assert_eq!(report["alternative"]["request_url"], format!("http://{address}/v1/{operation}"));
        assert_eq!(report["alternative"]["chat"]["http_status"], 200);
        assert_eq!(report["alternative"]["chat"]["error"], Value::Null, "{report}");
        assert!(report["alternative"]["chat"]["elapsed_ms"].is_u64());
        assert_eq!(report["suggestion"], json!({
            "base_url": format!("http://{address}/v1/"), "protocol": protocol
        }));
    }
    let wrong_response = diagnose("openai", 1).await?;
    assert_eq!(wrong_response["chat"]["http_status"], 404);
    assert_eq!(wrong_response["alternative"]["chat"]["http_status"], 200);
    assert!(wrong_response["alternative"]["chat"]["error"].is_string());
    assert!(wrong_response.get("suggestion").is_none());
    let rejected = diagnose("openai", 2).await?;
    assert_eq!(rejected["chat"]["http_status"], 401);
    assert!(rejected.get("alternative").is_none());
    let stats: Value = client
        .get(format!("{base}/stats"))
        .bearer_auth("fixture-client-key")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(stats["native"]["attempts"], 0);
    assert_eq!(stats["openai"]["attempts"], 0);
    assert_eq!(stats["responses"]["attempts"], 0);
    let usage: Value = client.get(format!("{base}/usage"))
        .bearer_auth("fixture-client-key")
        .send().await?.error_for_status()?.json().await?;
    assert_eq!(usage["models"], json!([]));
    server.abort();
    Ok(())
}

#[tokio::test]
async fn optional_usage_plugin_preserves_bodies_and_keeps_counts_across_restart() -> Result<()> {
    const RAW: &str = concat!(
        "data: {\"choices\":[{\"delta\":{\"content\":\"正文\"},\"finish_reason\":\"stop\"}]}\r\n\r\n",
        "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":8,\"completion_tokens\":3,\"total_tokens\":11,\"prompt_tokens_details\":{\"cached_tokens\":6}}}\r\n\r\n",
        "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":8,\"completion_tokens\":3,\"total_tokens\":11,\"prompt_tokens_details\":{\"cached_tokens\":6}}}\r\n\r\n",
        "data: [DONE]\r\n\r\n",
    );
    const STALLED: &str = "data: {\"choices\":[{\"delta\":{\"content\":\"草稿\"}}]}\n\n";
    let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let address = upstream.local_addr()?;
    let provider = Router::new()
        .route("/v1/chat/completions", post(|Json(body): Json<Value>| async move {
            assert!(body.get("stream_options").is_none());
            let text = match body["case"].as_str() {
                Some("stalled") => STALLED,
                Some("unknown") => SSE,
                _ => RAW,
            };
            ([("content-type", "text/event-stream")], text)
        }))
        .route("/v1/embeddings", post(|| async {
            Json(json!({"data":[],"usage":{"prompt_tokens":7,"total_tokens":7}}))
        }))
        .route("/v1/messages", post(|| async {
            ([("content-type", "text/event-stream")], concat!(
                "data: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":12,\"cache_read_input_tokens\":0,\"cache_creation_input_tokens\":8}}}\n\n",
                "data: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"原生\"}}\n\n",
                "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":4}}\n\n",
                "data: {\"type\":\"message_stop\"}\n\n",
            ))
        }));
    let upstream = tokio::spawn(async move { axum::serve(upstream, provider).await });
    let fixture = tempfile::tempdir()?;
    let config = fixture.path().join("models.toml");
    let plugin = fixture.path().join("plugins/model-usage");
    std::fs::create_dir_all(&plugin)?;
    let manifest = plugin.join("model-usage.toml");
    std::fs::write(
        &config,
        format!(
            r#"
[providers.local]
base_url = "http://{address}/v1"
[providers.native]
base_url = "http://{address}/v1"
protocol = "anthropic-messages"
[routes]
chat = [{{provider="local",model="raw"}}]
native = [{{provider="native",model="adapted"}}]
pressure = [{{provider="local",model="pressure"}}]
"#
        ),
    )?;
    let start = || async {
        let mut process = Process(
            Command::new(env!("CARGO_BIN_EXE_model-gateway"))
                .arg(&config)
                .arg("127.0.0.1:0")
                .stdout(Stdio::piped())
                .spawn()?,
        );
        let stdout = process.0.stdout.take().context("missing gateway stdout")?;
        let base = tokio::time::timeout(
            Duration::from_secs(12),
            tokio::task::spawn_blocking(move || BufReader::new(stdout).lines().next().transpose()),
        )
        .await???
        .context("gateway did not start")?;
        Ok::<_, anyhow::Error>((process, base))
    };
    let client = reqwest::Client::new();
    let (disabled, base) = start().await?;
    let body = client
        .post(format!("{base}/v1/chat/completions"))
        .json(&json!({"model":"chat","stream":true}))
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    assert_eq!(body, RAW);
    assert!(!fixture.path().join("model-usage.sqlite3").exists());
    drop(disabled);

    let database = fixture.path().join("model-usage.sqlite3");
    rusqlite::Connection::open(&database)?.execute_batch(
        "PRAGMA application_id = 0x4d4f5553;
         CREATE TABLE usage (
            provider TEXT NOT NULL, model TEXT NOT NULL, operation TEXT NOT NULL,
            responses INTEGER NOT NULL, with_usage INTEGER NOT NULL, interrupted INTEGER NOT NULL,
            input_tokens INTEGER, output_tokens INTEGER, total_tokens INTEGER,
            updated_at INTEGER NOT NULL DEFAULT (unixepoch()),
            PRIMARY KEY (provider, model, operation)
         );
         INSERT INTO usage VALUES ('local', 'raw', 'embeddings', 1, 1, 0, 4, NULL, 4, 100);",
    )?;
    std::fs::write(
        &manifest,
        include_str!("../../../examples/model-usage/model-usage.toml"),
    )?;
    let (process, base) = start().await?;
    for (case, expected) in [("counted", RAW), ("unknown", SSE), ("stalled", STALLED)] {
        let received = client
            .post(format!("{base}/v1/chat/completions"))
            .json(&json!({"model":"chat","case":case,"stream":true}))
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;
        assert_eq!(received, expected);
    }
    let embed: Value = client
        .post(format!("{base}/v1/embeddings"))
        .json(&json!({"model":"chat","input":"练习"}))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(embed["usage"]["prompt_tokens"], 7);
    let native = client
        .post(format!("{base}/v1/chat/completions"))
        .json(
            &json!({"model":"native","stream":true,"messages":[{"role":"user","content":"简答"}]}),
        )
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    assert!(
        native.contains("原生") && native.ends_with("data: [DONE]\n\n"),
        "{native}"
    );

    let report = |base: &str| client.get(format!("{base}/usage"));
    let saved: Value = tokio::time::timeout(Duration::from_secs(8), async {
        loop {
            let current: Value = report(&base)
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?;
            if current["pending"] == 0
                && current["models"]
                    .as_array()
                    .is_some_and(|rows| rows.len() == 3)
                && current["models"][1]["responses"] == 2
            {
                break Ok::<_, anyhow::Error>(current);
            }
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
    })
    .await??;
    let raw = &saved["models"][0];
    assert_eq!(raw["responses"], 2);
    assert_eq!(raw["with_usage"], 1);
    assert_eq!(raw["interrupted"], 1);
    assert_eq!(raw["total_tokens"], 11);
    assert_eq!(raw["cache_read_tokens"], 6);
    assert_eq!(raw["cache_write_tokens"], Value::Null);
    assert_eq!(raw["cache_hits"], 1);
    assert_eq!(raw["cache_misses"], 0);
    assert_eq!(raw["cache_sample_read_tokens"], 6);
    assert_eq!(raw["cache_sample_input_tokens"], 8);
    assert_eq!(raw["first_text_samples"], 2);
    assert!(raw["first_text_total_ms"].as_i64().is_some_and(|ms| ms >= 0));
    assert_eq!(saved["models"][1]["total_tokens"], 11);
    assert_eq!(saved["models"][1]["output_tokens"], Value::Null);
    assert_eq!(saved["models"][1]["cache_read_tokens"], Value::Null);
    assert_eq!(saved["models"][1]["cache_hits"], 0);
    assert_eq!(saved["models"][1]["cache_misses"], 0);
    assert_eq!(saved["models"][1]["cache_sample_input_tokens"], 0);
    assert_eq!(saved["models"][1]["first_text_samples"], 0);
    assert_eq!(saved["models"][2]["input_tokens"], 12);
    assert_eq!(saved["models"][2]["output_tokens"], 4);
    assert_eq!(saved["models"][2]["cache_read_tokens"], 0);
    assert_eq!(saved["models"][2]["cache_write_tokens"], 8);
    assert_eq!(saved["models"][2]["cache_hits"], 0);
    assert_eq!(saved["models"][2]["cache_misses"], 1);
    assert_eq!(saved["models"][2]["cache_sample_read_tokens"], 0);
    assert_eq!(saved["models"][2]["cache_sample_input_tokens"], 20);
    assert_eq!(saved["models"][2]["first_text_samples"], 1);
    drop(process);
    let (process, base) = start().await?;
    let persisted: Value = tokio::time::timeout(Duration::from_secs(8), async {
        loop {
            let current: Value = report(&base)
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?;
            if current["available"] == true {
                break Ok::<_, anyhow::Error>(current);
            }
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
    })
    .await??;
    assert_eq!(persisted["models"], saved["models"]);
    assert_eq!(persisted["period"], "all");
    assert!(persisted.get("days").is_none());
    assert!(persisted["models"][0].get("date").is_none());
    assert!(raw.get("estimated_cost").is_none());

    let rates = r#"
[[rates]]
provider = "local"
model = "raw"
operation = "chat/completions"
currency = "USD"
input_per_million = 2.0
output_per_million = 5.0
cache_read_per_million = 0.5

[[rates]]
provider = "native"
model = "adapted"
operation = "chat/completions"
currency = "CNY"
input_per_million = 2.0
output_per_million = 5.0
cache_input_separate = true
cache_write_per_million = 3.0
"#;
    let priced_manifest = format!("version=1\nkind=\"model-usage\"\n{rates}");
    std::fs::write(&manifest, &priced_manifest)?;
    let priced: Value = report(&base)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    for (index, amount, currency) in [(0, 0.000022, "USD"), (2, 0.000068, "CNY")] {
        let estimate = &priced["models"][index]["estimated_cost"];
        assert_eq!(estimate["currency"], currency);
        assert!((estimate["amount"].as_f64().unwrap() - amount).abs() < 1e-12);
    }
    assert!(priced["models"][1].get("estimated_cost").is_none());
    let priced_daily: Value = report(&base)
        .query(&[("period", "today"), ("daily", "true")])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(priced_daily["days"][0]["total_tokens"],
        18 + priced["models"][2]["total_tokens"].as_i64().unwrap_or(0));
    let costs = priced_daily["days"][0]["estimated_costs"].as_array().unwrap();
    assert_eq!(costs.len(), 2);
    for (cost, (currency, amount)) in costs.iter().zip([("CNY", 0.000068), ("USD", 0.000022)]) {
        assert_eq!(cost["currency"], currency);
        assert!((cost["amount"].as_f64().unwrap() - amount).abs() < 1e-12);
    }
    std::fs::write(&manifest, "version=1\nkind=\"model-usage\"\n")?;
    let unpriced: Value = report(&base)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(unpriced["models"], persisted["models"]);

    let db = rusqlite::Connection::open(&database)?;
    let (today, two_days_ago): (String, String) =
        db.query_row("SELECT date('now'), date('now', '-2 days')", [], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?;
    for (days_ago, tokens) in [(2, 3), (12, 5), (35, 7)] {
        let missed = days_ago == 2;
        db.execute(
            "INSERT INTO usage_daily
               (utc_day, provider, model, operation, responses, with_usage, interrupted, total_tokens,
                cache_read_tokens, cache_misses, cache_sample_input_tokens)
             VALUES (unixepoch() / 86400 - ?1, 'local', 'raw', ?2, 1, 1, 0, ?3, ?4, ?5, ?6)",
            rusqlite::params![days_ago, raw["operation"].as_str(), tokens,
                missed.then_some(0), missed, if missed { 2 } else { 0 }],
        )?;
    }
    drop(db);
    for (period, chat, embeddings) in [
        ("today", 11, 7),
        ("7d", 14, 7),
        ("30d", 19, 7),
        ("all", 26, 11),
    ] {
        let window: Value = report(&base)
            .query(&[("period", period)])
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        assert_eq!(window["period"], period);
        assert_eq!(window["models"][0]["total_tokens"], chat);
        assert_eq!(window["models"][0]["cache_read_tokens"], 6);
        assert_eq!(window["models"][0]["cache_hits"], 1);
        assert_eq!(
            window["models"][0]["cache_misses"],
            i64::from(period != "today")
        );
        assert_eq!(window["models"][0]["cache_sample_read_tokens"], 6);
        assert_eq!(
            window["models"][0]["cache_sample_input_tokens"],
            if period == "today" { 8 } else { 10 }
        );
        assert_eq!(window["models"][1]["total_tokens"], embeddings);
        assert_eq!(window["models"][1]["output_tokens"], Value::Null);
    }
    let daily: Value = report(&base)
        .query(&[("provider", "local"), ("model", "raw"), ("daily", "true")])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let rows = daily["models"].as_array().context("missing daily usage")?;
    assert_eq!(rows.len(), 6);
    assert_eq!(rows[0]["date"], today);
    assert_eq!(rows[0]["total_tokens"], 11);
    assert_eq!(rows[1]["date"], today);
    assert_eq!(rows[1]["total_tokens"], 7);
    assert_eq!(rows[2]["date"], two_days_ago);
    assert_eq!(rows[2]["total_tokens"], 3);
    assert_eq!(daily["days"].as_array().unwrap().len(), 4);
    assert_eq!(daily["days"][0], json!({"date":today,"total_tokens":18,"estimated_costs":[]}));
    assert_eq!(rows[2]["input_tokens"], Value::Null);
    assert_eq!(rows[2]["first_text_samples"], 0);
    assert!(rows[5].get("date").is_none());
    assert_eq!(rows[5]["operation"], "embeddings");
    assert_eq!(rows[5]["total_tokens"], 4);
    assert_eq!(rows[5]["first_text_samples"], 0);
    let custom: Value = report(&base)
        .query(&[
            ("period", "custom"),
            ("from", &two_days_ago),
            ("to", &today),
            ("provider", "local"),
            ("model", "raw"),
            ("daily", "true"),
        ])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(custom["period"], "custom");
    assert_eq!(custom["from"], two_days_ago);
    assert_eq!(custom["to"], today);
    assert_eq!(custom["models"], json!(rows[..3]));
    assert_eq!(custom["days"], json!([
        {"date":today, "total_tokens":18, "estimated_costs":[]},
        {"date":two_days_ago, "total_tokens":3, "estimated_costs":[]},
    ]));
    let single: Value = report(&base)
        .query(&[
            ("period", "custom"),
            ("from", &two_days_ago),
            ("to", &two_days_ago),
        ])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(single["models"].as_array().unwrap().len(), 1);
    assert_eq!(single["models"][0]["total_tokens"], 3);
    for (period, from, to) in [
        ("custom", "2025-02-29", "2025-03-01"),
        ("custom", "2024-03-01", "2024-02-29"),
        ("custom", "2024-02-29", ""),
        ("today", "2024-02-29", "2024-02-29"),
    ] {
        assert_eq!(
            report(&base)
                .query(&[("period", period), ("from", from), ("to", to)])
                .send()
                .await?
                .status(),
            StatusCode::BAD_REQUEST
        );
    }
    let unmatched: Value = report(&base)
        .query(&[("provider", "local"), ("model", "adapted")])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(unmatched["models"], json!([]));
    {
        let db = rusqlite::Connection::open(&database)?;
        for (day, provider, model, tokens) in [
            ("2000-02-01", "peak", "alpha", Some(10_000)),
            ("2000-02-02", "peak", "alpha", None),
            ("2000-02-03", "peak", "alpha", Some(20_000)),
            ("2000-02-04", "peak", "alpha", Some(30_000)),
            ("2000-02-06", "peak", "alpha", Some(40_000)),
            ("2000-02-06", "peak", "beta", Some(20_000)),
            ("2000-02-06", "other", "beta", Some(15_000)),
        ] {
            db.execute(
                "INSERT INTO usage_daily
                    (utc_day, provider, model, operation, responses, with_usage, interrupted, total_tokens)
                 VALUES (unixepoch(?1)/86400, ?2, ?3, 'chat/completions', 1, ?4 IS NOT NULL, 0, ?4)",
                rusqlite::params![day, provider, model, tokens],
            )?;
        }
    }
    let february = |spikes: &str, daily: &str| {
        report(&base).query(&[
            ("period", "custom"),
            ("from", "2000-02-01"),
            ("to", "2000-02-06"),
            ("spikes", spikes),
            ("daily", daily),
        ])
    };
    let ungrouped: Value = february("true", "false")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let ordinary: Value = february("false", "false")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert!(ordinary.get("spikes").is_none());
    assert_eq!(ungrouped["models"], ordinary["models"]);
    assert_eq!(
        ungrouped["spikes"],
        json!([{"date":"2000-02-06","total_tokens":75000,
        "baseline_tokens":20000.0,"ratio":3.75}])
    );
    let filtered: Value = february("true", "true")
        .query(&[("provider", "peak")])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(filtered["spikes"][0]["total_tokens"], 60_000);
    assert_eq!(filtered["spikes"][0]["ratio"], 3.0);
    assert_eq!(filtered["days"][0]["total_tokens"], 60_000);
    assert!(filtered["days"].as_array().unwrap().iter().any(|day| day["date"] == "2000-02-02" && day["total_tokens"].is_null()));
    assert_eq!(filtered["models"][0]["date"], "2000-02-06");
    assert_eq!(filtered["models"][0]["model"], "alpha");
    assert_eq!(filtered["models"][1]["model"], "beta");
    let below_floor: Value = february("true", "false")
        .query(&[("provider", "peak"), ("model", "alpha")])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(below_floor["spikes"], json!([]));
    assert_eq!(
        report(&base)
            .query(&[("period", "bogus")])
            .send()
            .await?
            .status(),
        StatusCode::BAD_REQUEST
    );

    let locked = rusqlite::Connection::open(database)?;
    locked.execute_batch("BEGIN IMMEDIATE")?;
    let requests = (0..20).map(|_| async {
        let body = client
            .post(format!("{base}/v1/chat/completions"))
            .json(&json!({"model":"pressure","stream":true}))
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;
        assert_eq!(body, RAW);
        Ok::<_, anyhow::Error>(())
    });
    for result in tokio::time::timeout(
        Duration::from_secs(5),
        futures_util::future::join_all(requests),
    )
    .await?
    {
        result?;
    }
    let limited: Value = report(&base)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert!(limited["dropped"].as_u64().unwrap() > 0, "{limited}");
    locked.execute_batch("ROLLBACK")?;
    drop(locked);
    std::fs::write(&manifest, &priced_manifest)?;
    let priced_body = client
        .post(format!("{base}/v1/chat/completions"))
        .json(&json!({"model":"chat","stream":true}))
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    assert_eq!(priced_body, RAW);
    drop(process);
    std::fs::remove_file(manifest)?;
    let (_process, base) = start().await?;
    assert_eq!(report(&base).send().await?.status(), StatusCode::NOT_FOUND);
    upstream.abort();
    Ok(())
}

#[tokio::test]
async fn direct_protocols_use_their_own_authentication_and_gateway_chat_format() -> Result<()> {
    let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let address = upstream.local_addr()?;
    let router = Router::new().route("/v1/{*operation}", post(
        |Path(operation): Path<String>, headers: HeaderMap, Json(body): Json<Value>| async move {
            match operation.as_str() {
                "chat/completions" => {
                    assert_eq!(headers["authorization"], "Bearer direct-key");
                    Json(json!({"choices":[{"message":{"content":"chat"},"finish_reason":"stop"}]})).into_response()
                }
                "responses" => {
                    assert_eq!(headers["authorization"], "Bearer direct-key");
                    assert_eq!(body["input"][0]["content"], "你好");
                    Json(json!({"status":"completed","output":[{"type":"message","content":[{"type":"output_text","text":"responses"}]}],"usage":{"input_tokens":7,"output_tokens":4,"input_tokens_details":{"cached_tokens":3}}})).into_response()
                }
                "messages" => {
                    assert_eq!(headers["x-api-key"], "direct-key");
                    assert_eq!(headers["anthropic-version"], "2023-06-01");
                    ([ ("content-type", "text/event-stream") ], concat!(
                        "data: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":12,\"cache_read_input_tokens\":2}}}\n\n",
                        "data: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"messages\"}}\n\n",
                        "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":4}}\n\n",
                        "data: {\"type\":\"message_stop\"}\n\n",
                    )).into_response()
                }
                "models/fixture:generateContent" => {
                    assert_eq!(headers["x-goog-api-key"], "direct-key");
                    Json(json!({"candidates":[{"content":{"parts":[{"text":"gemini"}]},"finishReason":"STOP"}],"usageMetadata":{"promptTokenCount":8,"candidatesTokenCount":2,"cachedContentTokenCount":5}})).into_response()
                }
                operation => panic!("unexpected native operation {operation}"),
            }
        }
    )).route("/v1/models", get(|headers: HeaderMap, Query(query): Query<BTreeMap<String, String>>| async move {
        let (parameter, key, next_field) = if headers.contains_key("x-goog-api-key") {
            assert_eq!(headers["x-goog-api-key"], "direct-key");
            ("pageToken", "models", "nextPageToken")
        } else if headers.contains_key("x-api-key") {
            assert_eq!(headers["x-api-key"], "direct-key");
            assert_eq!(headers["anthropic-version"], "2023-06-01");
            ("after_id", "data", "last_id")
        } else {
            assert_eq!(headers["authorization"], "Bearer direct-key");
            ("after", "data", "last_id")
        };
        let first = query.is_empty();
        if !first {
            assert_eq!(query.get(parameter).map(String::as_str), Some("cursor+/%"));
        }
        let id = if first { "fixture" } else { "next-model" };
        let bare = if key == "models" {
            json!({"name":format!("models/{id}")})
        } else {
            json!({"id":id})
        };
        let fields = match (parameter, first) {
            ("pageToken", true) => json!({"inputTokenLimit":1048576,"outputTokenLimit":8192}),
            ("after_id", true) => json!({"max_input_tokens":200000,"max_tokens":8192}),
            ("after", true) => json!({"context_length":128000,"top_provider":{"max_completion_tokens":4096}}),
            ("after", false) => json!({"max_model_len":65536,"max_output_tokens":0,"max_output":-3}),
            _ => json!({"context_window":4294967296u64,"inputTokenLimit":0,"outputTokenLimit":"unknown","max_tokens":-1}),
        };
        let mut entry = bare.clone();
        entry.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
        let mut response = json!({});
        response[key] = json!([bare, entry]);
        if first {
            response[next_field] = json!("cursor+/%");
            response["has_more"] = json!(true);
        }
        Json(response)
    }));
    let server = tokio::spawn(async move { axum::serve(upstream, router).await });
    let data = tempfile::tempdir()?;
    let config = data.path().join("models.toml");
    std::fs::write(
        &config,
        r#"
[routes]
messages-race = [{provider="plugin/messages",model="fixture"},{provider="plugin/chat",model="fixture"}]
"#,
    )?;
    let race = data.path().join("plugins/provider-race");
    std::fs::create_dir_all(&race)?;
    std::fs::write(
        race.join("provider-race.toml"),
        "version=1\nkind='provider-race'\n[routes]\nmessages-race=750\n",
    )?;
    let usage = data.path().join("plugins/model-usage");
    std::fs::create_dir_all(&usage)?;
    std::fs::write(
        usage.join("model-usage.toml"),
        include_str!("../../../examples/model-usage/model-usage.toml"),
    )?;
    let plugins = [
        ("chat", "openai-chat"),
        ("responses", "openai-responses"),
        ("messages", "anthropic-messages"),
        ("gemini", "gemini"),
    ];
    for (name, protocol) in plugins {
        let dir = data.path().join("plugins").join(name);
        std::fs::create_dir_all(&dir)?;
        std::fs::write(
            dir.join("model.toml"),
            format!(
                "version=1\ntitle='{name}'\nprotocol='{protocol}'\nbase_url='http://{address}/v1'\napi_key_env='MOCON_DIRECT_TEST_KEY'\n[models.test]\nmodel='fixture'\ntools=true"
            ),
        )?;
    }
    let mut child = Process(
        Command::new(env!("CARGO_BIN_EXE_model-gateway"))
            .arg(&config)
            .arg("127.0.0.1:0")
            .env("MOCON_DIRECT_TEST_KEY", "direct-key")
            .stdout(Stdio::piped())
            .spawn()?,
    );
    let stdout = child.0.stdout.take().context("missing gateway stdout")?;
    let base = tokio::time::timeout(
        Duration::from_secs(15),
        tokio::task::spawn_blocking(move || BufReader::new(stdout).lines().next().transpose()),
    )
    .await???
    .context("gateway failed to start")?;
    let client = reqwest::Client::new();
    for (name, limits, next_limits) in [
        (
            "chat",
            json!({"context_window":128000,"max_output_tokens":4096}),
            json!({"context_window":65536}),
        ),
        (
            "messages",
            json!({"max_input_tokens":200000,"max_output_tokens":8192}),
            Value::Null,
        ),
        (
            "gemini",
            json!({"max_input_tokens":1048576,"max_output_tokens":8192}),
            Value::Null,
        ),
    ] {
        for (cursor, id, next, limits) in [
            (Value::Null, "fixture", json!("cursor+/%"), limits),
            (json!("cursor+/%"), "next-model", Value::Null, next_limits),
        ] {
            let catalog: Value = client
                .post(format!("{base}/v1/model-probe"))
                .json(&json!({"provider":format!("plugin/{name}"),"include_models":true,"cursor":cursor}))
                .send().await?.error_for_status()?.json().await?;
            assert_eq!(catalog["state"], "catalog");
            assert_eq!(catalog["models"], json!([id]));
            assert_eq!(catalog["next_cursor"], next);
            if limits.is_null() {
                assert!(catalog.get("model_limits").is_none());
            } else {
                assert_eq!(catalog["model_limits"], json!({(id): limits}));
            }
        }
    }
    for (name, _) in plugins {
        let model = if name == "messages" {
            "messages-race".into()
        } else {
            format!("{name}/test")
        };
        let response = client.post(format!("{base}/v1/chat/completions"))
            .json(&json!({"model":model,"messages":[{"role":"user","content":"你好"}],"stream":name == "messages"}))
            .send().await?.error_for_status()?;
        if name == "messages" {
            let events = response.text().await?;
            assert_eq!(events.matches("\"content\":\"messages\"").count(), 1);
            assert!(events.ends_with("data: [DONE]\n\n"));
        } else {
            let result: Value = response.json().await?;
            assert_eq!(result["choices"][0]["message"]["content"], name);
            assert!(result["usage"].get("cache_read_tokens").is_none());
        }
    }
    let report: Value = tokio::time::timeout(Duration::from_secs(8), async {
        loop {
            let report: Value = client
                .get(format!("{base}/usage"))
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?;
            if report["models"]
                .as_array()
                .is_some_and(|rows| rows.len() == 4)
            {
                break Ok::<_, anyhow::Error>(report);
            }
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
    })
    .await??;
    for (provider, tokens) in [
        ("plugin/gemini", 5),
        ("plugin/responses", 3),
        ("plugin/messages", 2),
    ] {
        let row = report["models"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["provider"] == provider)
            .unwrap();
        assert_eq!(row["cache_read_tokens"], tokens);
        assert_eq!(row["cache_write_tokens"], Value::Null);
    }
    server.abort();
    Ok(())
}

#[tokio::test]
async fn gateway_routes_authenticated_clients_and_preserves_upstream_body() -> Result<()> {
    let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let address = upstream.local_addr()?;
    tokio::spawn(async {
        let router = Router::new()
            .route("/primary/v1/{*endpoint}", post(primary))
            .route("/backup/v1/{*endpoint}", post(backup))
            .route(
                "/backup/v1/images/generations",
                post(|headers: HeaderMap, Json(body): Json<Value>| async move {
                    assert_eq!(headers["authorization"], "Bearer provider-test-token");
                    assert_eq!(body, json!({"model":"draw-fixture","prompt":"draw"}));
                    Json(json!({"data":[{"b64_json":"fixture"}]}))
                }),
            )
            .route(
                "/primary/v1/models",
                get(|| async { StatusCode::SERVICE_UNAVAILABLE }),
            )
            .route(
                "/backup/v1/models",
                get(|headers: HeaderMap| async move {
                    assert_eq!(headers["authorization"], "Bearer provider-test-token");
                    StatusCode::OK
                }),
            );
        axum::serve(upstream, router).await.unwrap();
    });
    let dir = tempfile::tempdir()?;
    let config = dir.path().join("gateway.toml");
    let plugin = dir.path().join("plugins/backup");
    std::fs::create_dir_all(&plugin)?;
    std::fs::write(
        plugin.join("model.toml"),
        format!(
            r#"
version = 1
title = "Backup"
base_url = "http://{address}/backup/v1/"
api_key_env = "MOCON_TEST_UPSTREAM"
[models.chat]
model = "two"
tools = true
[models.draw]
model = "draw-fixture"
image_generation = true
"#
        ),
    )?;
    std::fs::write(
        &config,
        format!(
            r#"
client_key_env = "MOCON_TEST_CLIENT"
[providers.primary]
base_url = "http://{address}/primary/v1"
[providers.missing]
base_url = "http://{address}/backup/v1"
api_key_env = "MOCON_TEST_MISSING_PROBE_KEY"
[providers.secondary]
base_url = "http://{address}/primary/v1"
[routes]
assistant = [
    {{ provider = "primary", model = "one" }},
    {{ provider = "plugin/backup", model = "two" }},
]
"primary/limited" = [{{ provider = "primary", model = "one" }}]
"secondary/limited" = [{{ provider = "secondary", model = "one" }}]
"primary/blocked" = [{{ provider = "primary", model = "one" }}, {{ provider = "secondary", model = "one" }}]
"#
        ),
    )?;
    let mut child = Process(
        Command::new(env!("CARGO_BIN_EXE_model-gateway"))
            .arg(config)
            .arg("127.0.0.1:0")
            .env("MOCON_TEST_CLIENT", "client-test-token")
            .env("MOCON_TEST_UPSTREAM", "provider-test-token")
            .env_remove("MOCON_TEST_MISSING_PROBE_KEY")
            .stdout(Stdio::piped())
            .spawn()?,
    );
    let stdout = child.0.stdout.take().context("missing gateway stdout")?;
    let base = tokio::time::timeout(
        Duration::from_secs(15),
        tokio::task::spawn_blocking(move || BufReader::new(stdout).lines().next().transpose()),
    )
    .await???
    .context("gateway failed to start")?;
    ensure!(
        base.starts_with("http://127.0.0.1:"),
        "unexpected address: {base}"
    );

    let client = reqwest::Client::new();
    assert_eq!(
        client
            .get(format!("{base}/v1/models"))
            .send()
            .await?
            .status(),
        401
    );
    let get = |path: &str| {
        client
            .get(format!("{base}{path}"))
            .bearer_auth("client-test-token")
    };
    assert_eq!(
        get("/healthz")
            .header("origin", "https://example.com")
            .send()
            .await?
            .status(),
        403
    );
    assert_eq!(
        get("/healthz")
            .header("host", "example.com")
            .send()
            .await?
            .status(),
        403
    );
    let list: Value = get("/v1/models")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(list["data"][0]["id"], "assistant");
    assert_eq!(list["data"][1]["id"], "backup/chat");
    let post = |path: &str, request: Value| {
        client
            .post(format!("{base}{path}"))
            .bearer_auth("client-test-token")
            .json(&request)
    };
    for (provider, status) in [("primary", 503), ("plugin/backup", 200)] {
        let probe: Value = post("/v1/model-probe", json!({"provider":provider}))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        assert_eq!(probe["state"], "http");
        assert_eq!(probe["status"], status);
        assert!(probe["latency_ms"].is_u64());
    }
    let probe: Value = post("/v1/model-probe", json!({"provider":"missing"}))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(probe, json!({"state":"credentials_unavailable"}));
    assert_eq!(
        post("/v1/model-probe", json!({"provider":"unknown"}))
            .send()
            .await?
            .status(),
        404
    );
    assert_eq!(
        post("/v1/chat/completions", json!({"model":"absent"}))
            .send()
            .await?
            .status(),
        404
    );
    assert_eq!(
        post(
            "/v1/chat/completions",
            json!({"model":"assistant","invalid":true})
        )
        .send()
        .await?
        .status(),
        400
    );
    let chat = post(
        "/v1/chat/completions",
        json!({"model":"assistant","stream":true}),
    )
    .send()
    .await?
    .error_for_status()?;
    assert_eq!(chat.headers()["content-type"], "text/event-stream");
    assert_eq!(chat.text().await?, SSE);
    for endpoint in ["embeddings", "responses"] {
        let result: Value = post(
            &format!("/v1/{endpoint}"),
            json!({"model":"assistant","input":"payload"}),
        )
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
        assert_eq!(
            result,
            json!({"endpoint":endpoint,"model":"two","input":"payload"})
        );
    }
    let image: Value = post(
        "/v1/images/generations",
        json!({"model":"backup/draw", "prompt":"draw"}),
    )
    .send()
    .await?
    .error_for_status()?
    .json()
    .await?;
    assert_eq!(image, json!({"data":[{"b64_json":"fixture"}]}));
    for (path, alias) in [
        ("/v1/chat/completions", "backup/draw"),
        ("/v1/images/generations", "assistant"),
    ] {
        assert_eq!(
            post(path, json!({"model":alias})).send().await?.status(),
            422
        );
    }
    let stats: Value = get("/stats")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(stats["primary"]["attempts"], 4);
    assert_eq!(stats["plugin/backup"]["headers_ok"], 4);

    let limited = post(
        "/v1/chat/completions",
        json!({"model":"primary/limited","hold":true}),
    )
    .send()
    .await?;
    assert_eq!(limited.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(limited.headers()["retry-after"], "120");
    let recovered = post(
        "/v1/responses",
        json!({"model":"assistant","input":"fallback"}),
    )
    .send()
    .await?
    .error_for_status()?
    .json::<Value>()
    .await?;
    assert_eq!(recovered["model"], "two");
    let limited = post(
        "/v1/chat/completions",
        json!({"model":"secondary/limited","hold_until":true}),
    )
    .send()
    .await?;
    assert_eq!(limited.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert!(httpdate::parse_http_date(limited.headers()["retry-after"].to_str()?).is_ok());

    let blocked = post(
        "/v1/embeddings",
        json!({"model":"primary/blocked","input":"quota"}),
    )
    .send()
    .await?;
    assert_eq!(blocked.status(), StatusCode::TOO_MANY_REQUESTS);
    let wait = blocked.headers()["retry-after"].to_str()?.parse::<u64>()?;
    assert!(
        (1..=40).contains(&wait),
        "expected the earliest cooldown, got {wait}s"
    );
    let rejected: Value = blocked.json().await?;
    assert!(
        rejected["error"]["message"]
            .as_str()
            .unwrap()
            .contains("退避")
    );
    let stats: Value = get("/stats")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    assert_eq!(stats["primary"]["attempts"], 5);
    assert_eq!(stats["secondary"]["attempts"], 1);
    assert_eq!(stats["plugin/backup"]["headers_ok"], 5);
    assert!(
        stats["primary"]["backoff_ms"].as_u64().unwrap()
            > stats["secondary"]["backoff_ms"].as_u64().unwrap()
    );
    Ok(())
}

async fn primary(Json(body): Json<Value>) -> impl IntoResponse {
    assert_eq!(body["model"], "one");
    if body["invalid"] == true {
        return StatusCode::BAD_REQUEST.into_response();
    }
    if body["hold_until"] == true {
        let deadline =
            httpdate::fmt_http_date(std::time::SystemTime::now() + Duration::from_secs(40));
        return (StatusCode::SERVICE_UNAVAILABLE, [("retry-after", deadline)]).into_response();
    }
    let delay = if body["hold"] == true { "120" } else { "0" };
    (StatusCode::TOO_MANY_REQUESTS, [("retry-after", delay)]).into_response()
}

async fn backup(
    Path(endpoint): Path<String>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    assert_eq!(body["model"], "two");
    assert_eq!(headers["authorization"], "Bearer provider-test-token");
    if endpoint == "chat/completions" {
        return ([("content-type", "text/event-stream")], SSE).into_response();
    }
    Json(json!({"endpoint":endpoint,"model":body["model"],"input":body["input"]})).into_response()
}
