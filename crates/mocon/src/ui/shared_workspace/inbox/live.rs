use super::{Inbox, Notice, Page};
use crate::{edge::DesktopPeer, run::portable::read_reply, ui::egui};
use anyhow::{Context, Result, ensure};
use eventsource_stream::Eventsource;
use futures_util::{StreamExt, stream};
use reqwest::{Method, StatusCode};
use std::time::{Duration, Instant};
use tokio::{runtime::Runtime, sync::watch, task::JoinHandle};

pub(in crate::ui::shared_workspace) struct Feed {
    job: JoinHandle<()>,
    latest: watch::Receiver<Option<Notice>>,
}

impl Feed {
    pub(in crate::ui::shared_workspace) fn start(
        runtime: &Runtime,
        ctx: egui::Context,
        peer: DesktopPeer,
    ) -> Self {
        // ponytail: the OS banner shows the latest event during a burst. The inbox retains the full history.
        let (sender, latest) = watch::channel(None);
        let job = runtime.spawn(follow(peer, move |notice| {
            sender.send_replace(Some(notice));
            ctx.request_repaint();
        }));
        Self { job, latest }
    }

    pub(in crate::ui::shared_workspace) fn latest(&mut self) -> Option<Notice> {
        self.latest.has_changed().ok().filter(|changed| *changed)?;
        self.latest.borrow_and_update().clone()
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        self.job.abort();
    }
}

pub(super) async fn baseline(peer: &DesktopPeer) -> Result<Option<String>> {
    let path = Page {
        before: None,
        include_failed: true,
        pending_only: false,
    }
    .path();
    let response = peer
        .connection
        .send(Method::GET, &path, |request| request)
        .await?;
    let page: Inbox = read_reply(response, 64 * 1024).await?;
    Ok(page
        .notifications
        .first()
        .map(|notice| notice.kind.cursor(&notice.run_id.0).into_owned()))
}

async fn follow(peer: DesktopPeer, mut notify: impl FnMut(Notice)) {
    let mut cursor = None;
    let mut initialized = false;
    let mut delay = Duration::from_secs(1);
    loop {
        let started = Instant::now();
        let prior = cursor.clone();
        let result = async {
            if !initialized {
                cursor = baseline(&peer).await?;
                initialized = true;
            }
            subscribe(&peer, &mut cursor, &mut notify).await
        }
        .await;
        if let Err(error) = result {
            match error
                .downcast_ref::<reqwest::Error>()
                .and_then(reqwest::Error::status)
            {
                Some(StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) => return,
                Some(StatusCode::NOT_FOUND) => initialized = false,
                _ => {}
            }
        }
        if prior != cursor || started.elapsed() >= Duration::from_secs(15) {
            delay = Duration::from_secs(1);
        }
        tokio::time::sleep(delay).await;
        delay = (delay * 2).min(Duration::from_secs(30));
    }
}

pub(super) async fn subscribe(
    peer: &DesktopPeer,
    cursor: &mut Option<String>,
    mut notify: impl FnMut(Notice),
) -> Result<()> {
    let response = tokio::time::timeout(
        Duration::from_secs(12),
        peer.connection.send(
            Method::GET,
            "v1/notifications/events?include_waiting=true&include_failed=true",
            |request| {
                // Reconnect periodically so a silent route can be replaced by another paired transport.
                let request = request.timeout(Duration::from_secs(90));
                match cursor.as_deref() {
                    Some(id) => request.header("Last-Event-ID", id),
                    None => request,
                }
            },
        ),
    )
    .await??
    .error_for_status()?;
    let chunks = stream::try_unfold(response, |mut response| async {
        response
            .chunk()
            .await
            .map(|part| part.map(|part| (part, response)))
    });
    let mut events = Box::pin(chunks.eventsource());
    while let Some(event) = events.next().await {
        let event = event.context("通知流已中断")?;
        ensure!(event.data.len() <= 16 * 1024, "任务通知过大");
        let notice: Notice = serde_json::from_str(&event.data)?;
        ensure!(
            notice.kind.cursor(&notice.run_id.0) == event.id,
            "任务通知游标不匹配"
        );
        if cursor.as_deref() != Some(&event.id) {
            *cursor = Some(event.id);
            notify(notice);
        }
    }
    Ok(())
}
