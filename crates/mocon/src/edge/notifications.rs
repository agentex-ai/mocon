use super::{ApiError, ApiResult, Client, Command, Host, PAGE, Reply, devices, dispatch, ok};
use crate::{
    plugins::notifications::{Apns, Fcm},
    store::{EdgeNotification, PushKind},
};
use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, Query, State},
    http::{HeaderMap, HeaderName, StatusCode},
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
    routing::{get, post},
};
use futures_util::{StreamExt, stream};
use serde::Deserialize;
use serde_json::json;
use std::{borrow::Cow, convert::Infallible, time::Duration, vec::IntoIter};
use tokio::sync::{mpsc, watch};

pub(super) fn routes(stopping: watch::Receiver<()>) -> Router<Client> {
    Router::new()
        .route("/v1/notifications", get(list))
        .route("/v1/notifications/inbox", get(inbox))
        .route(
            "/v1/notifications/apns",
            post(|State(client), Extension(device), Json(input)| {
                registration(client, device, input, PushKind::Apns)
            })
            .layer(DefaultBodyLimit::max(1024)),
        )
        .route(
            "/v1/notifications/fcm",
            post(|State(client), Extension(device), Json(input)| {
                registration(client, device, input, PushKind::Fcm)
            })
            .layer(DefaultBodyLimit::max(4096)),
        )
        .route(
            "/v1/notifications/events",
            get(move |State(client), Query(cursor), headers| {
                subscribe(client, cursor, headers, stopping.clone())
            }),
        )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Registration {
    token: String,
}

async fn registration(
    client: Client,
    device: devices::Session,
    input: Registration,
    kind: PushKind,
) -> Reply {
    let token = match kind {
        PushKind::Apns
            if input.token.len() <= 512
                && input.token.len() % 2 == 0
                && input.token.bytes().all(|byte| byte.is_ascii_hexdigit()) =>
        {
            input.token.to_ascii_lowercase()
        }
        PushKind::Fcm
            if input.token.len() <= 2048
                && input
                    .token
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b":_-".contains(&byte)) =>
        {
            input.token
        }
        _ => return Err(ApiError::bad("设备推送令牌无效")),
    };
    let token = (!token.is_empty()).then_some(token);
    dispatch(client, move |host| {
        device.require_current()?;
        let enabled = match kind {
            PushKind::Apns => host.apns.is_some(),
            PushKind::Fcm => host.fcm.is_some(),
        };
        if token.is_some() && (host.notifications.is_none() || !enabled) {
            return Err(ApiError::new(
                StatusCode::NOT_FOUND,
                "家庭节点未启用对应的系统推送",
            ));
        }
        host.history
            .set_push_token(kind, &device.id, token.as_deref())?;
        ok(json!({"registered": token.is_some()}))
    })
    .await
}

#[derive(Clone)]
enum Provider {
    Apns(Apns),
    Fcm(Fcm),
}

pub(super) async fn deliver_push(
    client: mpsc::WeakSender<Command>,
    mut updates: watch::Receiver<()>,
) {
    // ponytail: coalesce arrivals while a batch is in flight. The SQLite inbox is the durable record.
    while updates.changed().await.is_ok() {
        let Some(client) = client.upgrade() else {
            break;
        };
        let batch = dispatch(client.clone(), |host| {
            let mut batch = Vec::new();
            for (kind, provider) in [
                (PushKind::Apns, host.apns.clone().map(Provider::Apns)),
                (PushKind::Fcm, host.fcm.clone().map(Provider::Fcm)),
            ] {
                if let Some(provider) = provider {
                    batch.extend(
                        host.history
                            .push_devices(kind)?
                            .into_iter()
                            .map(|(device, token)| (kind, provider.clone(), device, token)),
                    );
                }
            }
            Ok(batch)
        })
        .await;
        let Ok(devices) = batch else {
            continue;
        };
        let mut expired = stream::iter(devices)
            .map(|(kind, provider, device, token)| async move {
                let expired = match provider {
                    Provider::Apns(sender) => sender.deliver(&token).await,
                    Provider::Fcm(sender) => sender.deliver(&token).await,
                };
                expired.then_some((kind, device, token))
            })
            .buffer_unordered(4);
        while let Some(result) = expired.next().await {
            if let Some((kind, device, token)) = result {
                let _ = dispatch(client.clone(), move |host| {
                    Ok(host.history.discard_push_token(kind, &device, &token)?)
                })
                .await;
            }
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cursor {
    after: Option<String>,
    #[serde(default)]
    include_waiting: bool,
    #[serde(default)]
    include_failed: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InboxCursor {
    before: Option<String>,
    #[serde(default)]
    include_failed: bool,
    #[serde(default)]
    pending_only: bool,
}

fn notification_sequence(
    host: &Host,
    cursor: Option<&str>,
    include_waiting: bool,
    include_failed: bool,
) -> ApiResult<Option<i64>> {
    if host.notifications.is_none() {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "任务通知插件未启用"));
    }
    match cursor {
        Some(id) => host
            .history
            .notification_cursor(id, include_waiting, include_failed)?
            .map(Some)
            .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "通知游标已失效")),
        None => Ok(None),
    }
}

async fn list(State(client): State<Client>, Query(cursor): Query<Cursor>) -> Reply {
    dispatch(client, move |host| {
        let after = notification_sequence(
            host,
            cursor.after.as_deref(),
            cursor.include_waiting,
            cursor.include_failed,
        )?;
        let mut notifications = host.history.edge_notifications(
            after,
            PAGE + 1,
            cursor.include_waiting,
            cursor.include_failed,
            false,
            false,
        )?;
        let has_more = notifications.len() as i64 > PAGE;
        notifications.truncate(PAGE as usize);
        let next = notifications
            .last()
            .map(EdgeNotification::cursor)
            .or(cursor.after.as_deref().map(Cow::Borrowed));
        ok(json!({"notifications": notifications, "next_after": next, "has_more": has_more}))
    })
    .await
}

async fn inbox(State(client): State<Client>, Query(cursor): Query<InboxCursor>) -> Reply {
    dispatch(client, move |host| {
        let before =
            notification_sequence(host, cursor.before.as_deref(), true, cursor.include_failed)?;
        let mut notifications = host.history.edge_notifications(
            before,
            PAGE + 1,
            true,
            cursor.include_failed,
            true,
            cursor.pending_only,
        )?;
        let has_more = notifications.len() as i64 > PAGE;
        notifications.truncate(PAGE as usize);
        let next = notifications
            .last()
            .filter(|_| has_more)
            .map(EdgeNotification::cursor);
        ok(json!({"notifications": notifications, "next_before": next}))
    })
    .await
}

async fn subscribe(
    client: Client,
    cursor: Cursor,
    headers: HeaderMap,
    stopping: watch::Receiver<()>,
) -> ApiResult<Response> {
    let mut ids = headers.get_all("last-event-id").iter();
    let previous = ids
        .next()
        .map(|value| value.to_str())
        .transpose()
        .map_err(|_| ApiError::bad("Last-Event-ID 无效"))?;
    if ids.next().is_some() {
        return Err(ApiError::bad("只接受一个 Last-Event-ID"));
    }
    let include_waiting = cursor.include_waiting;
    let include_failed = cursor.include_failed;
    let cursor = previous
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .or(cursor.after);
    let (after, initial, updates) = dispatch(client.clone(), move |host| {
        let after =
            notification_sequence(host, cursor.as_deref(), include_waiting, include_failed)?;
        let initial = host.history.edge_notifications(
            after,
            PAGE,
            include_waiting,
            include_failed,
            false,
            false,
        )?;
        Ok((
            after.unwrap_or_default(),
            initial,
            host.notification_updates.subscribe(),
        ))
    })
    .await?;

    let state = Tail {
        client,
        stopping,
        updates,
        after,
        include_waiting,
        include_failed,
        more: initial.len() as i64 == PAGE,
        pending: initial.into_iter(),
    };
    let confirmed =
        stream::once(async { Ok::<_, Infallible>(Event::default().comment("connected")) });
    let events = confirmed.chain(stream::unfold(state, next_event));
    Ok((
        [(HeaderName::from_static("x-accel-buffering"), "no")],
        Sse::new(events).keep_alive(KeepAlive::new().interval(Duration::from_secs(15))),
    )
        .into_response())
}

struct Tail {
    client: Client,
    stopping: watch::Receiver<()>,
    updates: watch::Receiver<()>,
    after: i64,
    include_waiting: bool,
    include_failed: bool,
    more: bool,
    pending: IntoIter<EdgeNotification>,
}

async fn next_event(mut state: Tail) -> Option<(Result<Event, Infallible>, Tail)> {
    loop {
        if state.stopping.has_changed().is_err() {
            return None;
        }
        if let Some(item) = state.pending.next() {
            state.after = item.sequence;
            let event = Event::default()
                .event(item.event())
                .id(item.cursor())
                .json_data(item)
                .ok()?;
            return Some((Ok(event), state));
        }
        if !state.more {
            tokio::select! {
                _ = state.stopping.changed() => return None,
                changed = state.updates.changed() => changed.ok()?,
            }
        }
        // ponytail: the watch channel only wakes readers. SQLite supplies the ordered records.
        state.updates.borrow_and_update();
        let after = state.after;
        let include_waiting = state.include_waiting;
        let include_failed = state.include_failed;
        let pending = tokio::select! {
            _ = state.stopping.changed() => return None,
            page = dispatch(state.client.clone(), move |host| Ok(host.history.edge_notifications(Some(after), PAGE, include_waiting, include_failed, false, false)?)) => page.ok()?,
        };
        state.more = pending.len() as i64 == PAGE;
        state.pending = pending.into_iter();
    }
}
