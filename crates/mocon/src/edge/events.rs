use super::{ApiResult, Client, dispatch};
use axum::{
    Router,
    extract::{Path, State},
    http::HeaderName,
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
    routing::get,
};
use futures_util::{StreamExt, stream};
use serde_json::Value;
use std::{convert::Infallible, time::Duration};
use tokio::sync::watch;

pub(super) fn routes(stopping: watch::Receiver<()>) -> Router<Client> {
    Router::new().route(
        "/v1/runs/{id}/events",
        get(move |State(client), Path(id)| subscribe(client, id, stopping.clone())),
    )
}

async fn subscribe(
    client: Client,
    id: String,
    stopping: watch::Receiver<()>,
) -> ApiResult<Response> {
    let run_id = id.clone();
    let (initial, updates) = dispatch(client.clone(), move |host| {
        let run = host.run(&run_id)?;
        Ok((host.snapshot(&run, true), host.updates.subscribe()))
    })
    .await?;
    let first = snapshot_event(&initial);
    let rest = stream::unfold(
        watching(&initial).then_some((client, id, stopping, updates, initial)),
        |state| async move {
            let (client, id, mut stopping, mut updates, previous) = state?;
            let next = tokio::select! {
                _ = stopping.changed() => return None,
                next = next_snapshot(&client, &id, &mut updates, &previous) => next?,
            };
            let event = snapshot_event(&next);
            let state = watching(&next).then_some((client, id, stopping, updates, next));
            Some((event, state))
        },
    );
    let events = stream::once(async move { first }).chain(rest);
    Ok((
        [(HeaderName::from_static("x-accel-buffering"), "no")],
        Sse::new(events).keep_alive(KeepAlive::new().interval(Duration::from_secs(15))),
    )
        .into_response())
}

fn watching(snapshot: &Value) -> bool {
    matches!(snapshot["status"].as_str(), Some("running" | "queued"))
        || snapshot["persistence_pending"] == true
}

fn snapshot_event(snapshot: &Value) -> Result<Event, Infallible> {
    Ok(Event::default()
        .event("snapshot")
        .data(snapshot.to_string()))
}

async fn next_snapshot(
    client: &Client,
    id: &str,
    updates: &mut watch::Receiver<()>,
    previous: &Value,
) -> Option<Value> {
    loop {
        updates.changed().await.ok()?;
        // ponytail: replace the full snapshot at most ten times a second. Use deltas
        // if measurements on mobile networks show the growing draft dominates traffic.
        tokio::time::sleep(Duration::from_millis(100)).await;
        updates.borrow_and_update();
        let id = id.to_owned();
        let snapshot = dispatch(client.clone(), move |host| {
            Ok(host.snapshot(&host.run(&id)?, true))
        })
        .await
        .ok()?;
        if &snapshot != previous {
            return Some(snapshot);
        }
    }
}
