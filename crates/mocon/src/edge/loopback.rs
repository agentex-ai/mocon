use super::{Host, serve};
use anyhow::{Result, ensure};
use axum::http::{HeaderValue, StatusCode, header};
use eventsource_stream::Eventsource;
use futures_util::{Stream, StreamExt, stream};
use serde_json::Value;
use tokio::{net::TcpListener, sync::oneshot, task::JoinHandle};

pub(super) async fn start_host(
    host: Host,
    token: &str,
) -> Result<(String, oneshot::Sender<()>, JoinHandle<Result<()>>)> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let base = format!("http://{}/v1", listener.local_addr()?);
    let (stop, stopped) = oneshot::channel();
    let worker = tokio::spawn(serve(
        listener,
        HeaderValue::from_str(&format!("Bearer {token}"))?,
        host,
        None,
        None,
        async {
            let _ = stopped.await;
        },
    ));
    Ok((base, stop, worker))
}

pub(super) async fn fetch(request: reqwest::RequestBuilder) -> Result<Value> {
    let response = request.send().await?.error_for_status()?;
    ensure!(
        response
            .headers()
            .get(header::CACHE_CONTROL)
            .is_some_and(|v| v == "no-store"),
        "边缘服务响应缺少 no-store"
    );
    Ok(serde_json::from_slice(&response.bytes().await?)?)
}

pub(super) async fn mutate(
    request: reqwest::RequestBuilder,
    key: &str,
    body: Option<&Value>,
    status: StatusCode,
) -> Result<Value> {
    let mut request = request.header("idempotency-key", key);
    if let Some(body) = body {
        request = request
            .header(header::CONTENT_TYPE, "application/json")
            .body(serde_json::to_vec(body)?);
    }
    let response = request.send().await?;
    let actual = response.status();
    let value = serde_json::from_slice::<Value>(&response.bytes().await?)?;
    ensure!(
        actual == status,
        "边缘服务响应 {actual}，预期 {status}：{value}"
    );
    Ok(value)
}

pub(super) async fn subscribe(
    request: reqwest::RequestBuilder,
) -> Result<impl Stream<Item = Result<Value>>> {
    let response = request.send().await?.error_for_status()?;
    let headers = response.headers();
    ensure!(
        headers
            .get(header::CONTENT_TYPE)
            .is_some_and(|v| v == "text/event-stream")
            && headers
                .get(header::CACHE_CONTROL)
                .is_some_and(|v| v == "no-store"),
        "边缘服务响应缺少事件流响应头"
    );
    Ok(sse_events(response).map(|event| {
        let event = event?;
        ensure!(event.event == "snapshot", "边缘服务返回了非 snapshot 事件");
        Ok(serde_json::from_str(&event.data)?)
    }))
}

pub(super) fn sse_events(
    response: reqwest::Response,
) -> impl Stream<Item = Result<eventsource_stream::Event>> {
    stream::try_unfold(response, |mut response| async {
        response
            .chunk()
            .await
            .map(|part| part.map(|part| (part, response)))
    })
    .eventsource()
    .map(|event| Ok(event?))
}
