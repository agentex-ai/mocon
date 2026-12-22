use anyhow::{Context, Result, ensure};
use axum::{
    Extension, Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Query, Request, State, rejection::JsonRejection},
    http::{HeaderValue, StatusCode, header, uri::Authority},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use bytes::Bytes;
use eventsource_stream::Eventsource;
use futures_util::{StreamExt, stream};
use model_gateway::{
    ChatDecoder, ChatProtocol, Config, Endpoint, Gateway, ProbeRequest, ProviderRace, TokenUsage,
    UsageQuery, UsageRangeError, UsageRecorder, VerifyModel, bearer_from_env, is_event_stream,
    verification_plugin_enabled,
};
use serde_json::{Value, json};
use std::{
    net::{IpAddr, SocketAddr},
    path::{Path, PathBuf},
    sync::Arc,
};
use subtle::ConstantTimeEq;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let usage = "model-gateway <config.toml> [127.0.0.1:8787]";
    let path = args.next().context(usage)?;
    if path == "--help" || path == "-h" {
        println!("{usage}");
        return Ok(());
    }
    let addr: SocketAddr = args
        .next()
        .map(|address| address.to_string_lossy().parse())
        .transpose()?
        .unwrap_or_else(|| SocketAddr::from(([127, 0, 0, 1], 8787)));
    ensure!(args.next().is_none(), "{usage}");
    ensure!(addr.ip().is_loopback(), "模型代理只监听回环地址");
    let path = PathBuf::from(path);
    let (config, plugin_errors) = Config::load_file(&path)?;
    for error in plugin_errors {
        eprintln!("{error}");
    }
    let auth = config
        .client_key_env
        .as_deref()
        .map(bearer_from_env)
        .transpose()?;
    let gateway = Gateway::new(config)?;
    let race = ProviderRace::load(&path, &gateway).unwrap_or_else(|error| {
        eprintln!("供应商竞速插件：{error:#}");
        ProviderRace::default()
    });
    let verification = verification_plugin_enabled(path.parent().unwrap_or_else(|| Path::new(".")))
        .unwrap_or_else(|error| {
            eprintln!("模型验证插件：{error:#}");
            false
        });
    let router = if verification {
        Router::new().route(
            "/v1/model-verification",
            post(verify_model).layer(DefaultBodyLimit::max(1024)),
        )
    } else {
        Router::new()
    };
    let router = router
        .route("/v1/models", get(models))
        .route("/v1/model-probe", post(probe_provider))
        .route(
            "/v1/chat/completions",
            post(chat).layer(Extension(Arc::new(race))),
        )
        .route("/v1/responses", post(responses))
        .route("/v1/embeddings", post(embeddings))
        .route("/v1/images/generations", post(images))
        .route("/healthz", get(|| async { Json(json!({"status": "ok"})) }))
        .route("/stats", get(stats))
        .route("/usage", get(model_usage))
        .layer(DefaultBodyLimit::max(4 * 1024 * 1024))
        .layer(middleware::from_fn_with_state(auth, local_client))
        .with_state(gateway);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    println!("http://{}", listener.local_addr()?);
    axum::serve(listener, router).await?;
    Ok(())
}

async fn local_client(
    State(auth): State<Option<HeaderValue>>,
    req: Request,
    next: Next,
) -> Response {
    let valid_host = req
        .headers()
        .get(header::HOST)
        .and_then(|host| host.to_str().ok())
        .and_then(|host| host.parse::<Authority>().ok())
        .is_some_and(|host| {
            let host = host.host();
            host.eq_ignore_ascii_case("localhost")
                || host
                    .trim_start_matches('[')
                    .trim_end_matches(']')
                    .parse::<IpAddr>()
                    .is_ok_and(|addr| addr.is_loopback())
        });
    if !valid_host || req.headers().contains_key(header::ORIGIN) {
        return error(StatusCode::FORBIDDEN, "需要本地 API 客户端");
    }
    if let Some(auth) = auth {
        let matches = req
            .headers()
            .get(header::AUTHORIZATION)
            .is_some_and(|value| bool::from(value.as_bytes().ct_eq(auth.as_bytes())));
        if !matches {
            return error(StatusCode::UNAUTHORIZED, "缺少有效的客户端凭据");
        }
    }
    let mut response = next.run(req).await;
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

async fn models(State(gateway): State<Gateway>) -> Json<Value> {
    let data: Vec<_> = gateway
        .routes()
        .keys()
        .map(|id| json!({"id": id, "object": "model", "created": 0, "owned_by": "mocon"}))
        .collect();
    Json(json!({"object": "list", "data": data}))
}

async fn stats(State(gateway): State<Gateway>) -> Json<Value> {
    Json(json!(gateway.stats()))
}

async fn model_usage(State(gateway): State<Gateway>, Query(query): Query<UsageQuery>) -> Response {
    match tokio::task::spawn_blocking(move || gateway.usage_report(query)).await {
        Ok(Ok(Some(report))) => Json(report).into_response(),
        Ok(Ok(None)) => error(StatusCode::NOT_FOUND, "模型用量插件未启用"),
        Ok(Err(cause)) if cause.is::<UsageRangeError>() => {
            error(StatusCode::BAD_REQUEST, &cause.to_string())
        }
        _ => error(StatusCode::SERVICE_UNAVAILABLE, "无法读取本机模型用量库"),
    }
}

async fn probe_provider(
    State(gateway): State<Gateway>,
    Json(input): Json<ProbeRequest>,
) -> Response {
    match gateway.inspect_provider(&input).await {
        Some(probe) => Json(probe).into_response(),
        None => error(StatusCode::NOT_FOUND, "供应商未配置"),
    }
}

async fn verify_model(State(gateway): State<Gateway>, Json(input): Json<VerifyModel>) -> Response {
    match gateway.verify_model(&input.route, input.index).await {
        Some(report) => Json(report).into_response(),
        None => error(StatusCode::NOT_FOUND, "找不到待验证的对话模型"),
    }
}

async fn chat(
    State(gateway): State<Gateway>,
    Extension(race): Extension<Arc<ProviderRace>>,
    body: Result<Json<Value>, JsonRejection>,
) -> Response {
    forward(gateway, Endpoint::Chat, body, Some(&race)).await
}

async fn responses(
    State(gateway): State<Gateway>,
    body: Result<Json<Value>, JsonRejection>,
) -> Response {
    forward(gateway, Endpoint::Responses, body, None).await
}

async fn embeddings(
    State(gateway): State<Gateway>,
    body: Result<Json<Value>, JsonRejection>,
) -> Response {
    forward(gateway, Endpoint::Embeddings, body, None).await
}

async fn images(
    State(gateway): State<Gateway>,
    body: Result<Json<Value>, JsonRejection>,
) -> Response {
    forward(gateway, Endpoint::Images, body, None).await
}

async fn forward(
    gateway: Gateway,
    endpoint: Endpoint,
    body: Result<Json<Value>, JsonRejection>,
    race: Option<&ProviderRace>,
) -> Response {
    let Json(body) = match body {
        Ok(body) => body,
        Err(err) => return error(err.status(), &err.body_text()),
    };
    let model = body["model"].as_str().unwrap_or_default().to_owned();
    let result = match race {
        Some(race) => race.request(&gateway, body).await,
        None => gateway.request(endpoint, body).await,
    };
    let routed = match result {
        Ok(routed) => routed,
        Err(err) => {
            let mut response = error(StatusCode::from_u16(err.status).unwrap(), &err.message);
            if let Some(seconds) = err.retry_after_seconds {
                response
                    .headers_mut()
                    .insert(header::RETRY_AFTER, HeaderValue::from(seconds));
            }
            return response;
        }
    };
    let response = routed.response;
    if routed.protocol != ChatProtocol::OpenaiChat && response.status().is_success() {
        return native_chat_response(
            response,
            routed.protocol,
            model,
            routed.usage,
            routed.stream_prefix,
        )
        .await;
    }
    let mut outgoing = Response::builder().status(response.status());
    for name in [header::CONTENT_TYPE, header::RETRY_AFTER] {
        if let Some(value) = response.headers().get(&name) {
            outgoing = outgoing.header(name, value);
        }
    }
    let sse = is_event_stream(&response);
    let chunks =
        stream::iter(routed.stream_prefix.into_iter().map(Ok)).chain(response.bytes_stream());
    let body = match routed.usage {
        Some(recorder) => Body::from_stream(recorder.observe_raw(chunks, sse)),
        None => Body::from_stream(chunks),
    };
    outgoing.body(body).unwrap()
}

async fn native_chat_response(
    mut response: model_gateway::Response,
    protocol: ChatProtocol,
    model: String,
    mut recorder: Option<UsageRecorder>,
    prefix: Vec<Bytes>,
) -> Response {
    const LIMIT: usize = 4 * 1024 * 1024;
    let sse = is_event_stream(&response);
    let status = response.status();
    let decoder = ChatDecoder::new(protocol);
    let metadata = (
        format!(
            "chatcmpl-{:x}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ),
        model,
    );
    if sse {
        let mut bytes = 0;
        let chunks = stream::iter(prefix.into_iter().map(Ok))
            .chain(response.bytes_stream())
            .map(move |chunk| -> Result<_> {
                let chunk = chunk?;
                bytes += chunk.len();
                ensure!(bytes <= LIMIT, "模型流超过 4 MiB");
                Ok(chunk)
            });
        let events = Box::pin(chunks.eventsource());
        let frames = stream::try_unfold(
            (
                events,
                decoder,
                metadata,
                false,
                false,
                recorder,
                TokenUsage::default(),
            ),
            move |(mut events, mut decoder, metadata, started, done, mut recorder, mut usage)| async move {
                if done {
                    return Ok::<_, anyhow::Error>(None);
                }
                while let Some(event) = events.next().await {
                    let event = event?;
                    if event.data == "[DONE]" {
                        break;
                    }
                    let data = serde_json::from_str(&event.data)?;
                    if let Some(recorder) = &mut recorder {
                        recorder.observe_cache(protocol, &data);
                    }
                    let Some(mut packet) = decoder.decode(data, true)? else {
                        continue;
                    };
                    let finished = packet["choices"][0]["finish_reason"].is_string();
                    let failed = packet["error"].is_object();
                    if let Some(recorder) = &mut recorder {
                        if !failed && let Some(text) = packet["choices"][0]["delta"]["content"].as_str() {
                            recorder.observe_text(text);
                        }
                        usage.update(TokenUsage::from_json(&packet["usage"]));
                    }
                    if finished && !failed && let Some(recorder) = recorder.take() {
                        recorder.finish(usage);
                    }
                    if !failed {
                        chat_metadata(&mut packet, &metadata, true);
                        if !started {
                            packet["choices"][0]["delta"]["role"] = json!("assistant");
                        }
                    }
                    let marker = if finished { "data: [DONE]\n\n" } else { "" };
                    return Ok(Some((
                        format!("data: {packet}\n\n{marker}"),
                        (
                            events,
                            decoder,
                            metadata,
                            true,
                            finished || failed,
                            recorder,
                            usage,
                        ),
                    )));
                }
                anyhow::bail!("模型流在完成前断开")
            },
        );
        return Response::builder()
            .status(status)
            .header(header::CONTENT_TYPE, "text/event-stream")
            .body(Body::from_stream(frames))
            .unwrap();
    }
    let parsed = async {
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            ensure!(chunk.len() <= LIMIT - bytes.len(), "模型响应超过大小上限");
            bytes.extend_from_slice(&chunk);
        }
        let data = serde_json::from_slice(&bytes)?;
        if let Some(recorder) = &mut recorder {
            recorder.observe_cache(protocol, &data);
        }
        let mut packet = { decoder }
            .decode(data, false)?
            .context("模型回复缺少内容")?;
        ensure!(
            packet["choices"][0]["finish_reason"].is_string(),
            "模型回复未完成"
        );
        chat_metadata(&mut packet, &metadata, false);
        packet["choices"][0]["message"]["role"] = json!("assistant");
        Ok::<_, anyhow::Error>(packet)
    }
    .await;
    match parsed {
        Ok(packet) => {
            if let Some(recorder) = recorder.take() {
                recorder.finish(TokenUsage::from_json(&packet["usage"]));
            }
            (status, Json(packet)).into_response()
        }
        Err(err) => error(StatusCode::BAD_GATEWAY, &err.to_string()),
    }
}

fn chat_metadata(packet: &mut Value, (id, model): &(String, String), stream: bool) {
    packet["id"] = json!(id);
    packet["model"] = json!(model);
    packet["object"] = json!(if stream {
        "chat.completion.chunk"
    } else {
        "chat.completion"
    });
    packet["created"] = json!(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    );
}

fn error(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({"error": {"message": message}}))).into_response()
}
