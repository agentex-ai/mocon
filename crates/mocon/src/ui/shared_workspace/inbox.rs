use super::{Id, State, Target, Ui, egui, heading};
use crate::{
    store::NotificationKind as Kind,
    ui::{notification_row, system_notifications::SharedRunLink},
};
use jiff::{Timestamp, tz::TimeZone};
use serde::Deserialize;
use tokio::runtime::Runtime;

pub(super) mod live;

#[derive(Clone, Eq, PartialEq)]
pub(super) struct Page {
    pub(super) before: Option<String>,
    pub(super) include_failed: bool,
    pub(super) pending_only: bool,
}

impl Page {
    pub(super) fn path(&self) -> String {
        let mut query = url::form_urlencoded::Serializer::new(String::new());
        if let Some(before) = &self.before {
            query.append_pair("before", before);
        }
        query.append_pair(
            "include_failed",
            if self.include_failed { "true" } else { "false" },
        );
        if self.pending_only {
            query.append_pair("pending_only", "true");
        }
        format!("v1/notifications/inbox?{}", query.finish())
    }
}

#[derive(Deserialize)]
pub(super) struct Inbox {
    notifications: Vec<Notice>,
    next_before: Option<String>,
}

#[derive(Clone, Deserialize)]
pub(super) struct Notice {
    task_id: Id,
    run_id: Id,
    title: String,
    #[serde(flatten)]
    kind: Kind,
}

impl State {
    pub(in crate::ui) fn poll_native_notice(
        &mut self,
        runtime: &Runtime,
        ctx: &egui::Context,
        enabled: bool,
    ) -> Option<(SharedRunLink, &'static str, String)> {
        let Some(peer) = self.peer.as_ref().filter(|_| enabled && !self.exiting) else {
            self.notice_feed = None;
            if !enabled {
                self.pending_notice = None;
            }
            return None;
        };
        let notice = self
            .notice_feed
            .get_or_insert_with(|| live::Feed::start(runtime, ctx.clone(), peer.clone()))
            .latest()?;
        let link = SharedRunLink {
            device: u128::from_str_radix(&peer.device_id, 16).ok()?,
            task: u128::from_str_radix(&notice.task_id.0, 16).ok()?,
            run: u128::from_str_radix(&notice.run_id.0, 16).ok()?,
        };
        let title = match notice.kind {
            Kind::Completed { .. } => "Mocon 共享任务完成",
            Kind::Waiting { .. } => "Mocon 共享任务等待补充",
            Kind::Failed { .. } => "Mocon 共享任务未完成",
        };
        Some((link, title, notice.title))
    }

    pub(in crate::ui) fn open_shared_notification(&mut self, link: SharedRunLink) -> bool {
        if self.exiting {
            return false;
        }
        let Some(peer) = &self.peer else {
            if self.restore || self.joining.is_some() {
                self.pending_notice = Some(link);
                return true;
            }
            return false;
        };
        if u128::from_str_radix(&peer.device_id, 16).ok() != Some(link.device) {
            return false;
        }
        self.navigate(Target::NotificationRun {
            task: Id(format!("{:032x}", link.task)),
            run: Id(format!("{:032x}", link.run)),
            page: Page {
                before: None,
                include_failed: true,
                pending_only: false,
            },
        });
        true
    }

    pub(super) fn show_inbox(&mut self, ui: &mut Ui, inbox: &Inbox) {
        let Target::Notifications(page) = &self.target else {
            return;
        };
        ui.label(heading("任务通知", 21.0));
        let mut pending_only = page.pending_only;
        if self.capabilities.pending_notification_inbox
            && ui.checkbox(&mut pending_only, "只看待处理").changed()
        {
            self.navigate(Target::Notifications(Page {
                before: None,
                include_failed: page.include_failed,
                pending_only,
            }));
            return;
        }
        if inbox.notifications.is_empty() {
            ui.label(if pending_only {
                "没有待处理的任务"
            } else {
                "还没有任务通知"
            });
        }
        let zone = TimeZone::system();
        for notice in &inbox.notifications {
            let (status, time) = match notice.kind {
                Kind::Completed { completed_at } => ("已完成", completed_at),
                Kind::Waiting { created_at, .. } if pending_only => ("待处理", created_at),
                Kind::Waiting { created_at, .. } => ("等待补充", created_at),
                Kind::Failed { failed_at } => ("运行失败", failed_at),
            };
            let time = Timestamp::from_second(time)
                .map(|time| {
                    time.to_zoned(zone.clone())
                        .strftime("%Y-%m-%d %H:%M")
                        .to_string()
                })
                .unwrap_or_else(|_| "时间无效".into());
            let open = ui
                .push_id((&notice.run_id.0, &notice.kind), |ui| {
                    notification_row(ui, &notice.title, status, &time)
                })
                .inner;
            if open {
                self.navigate(Target::NotificationRun {
                    task: notice.task_id.clone(),
                    run: notice.run_id.clone(),
                    page: page.clone(),
                });
                return;
            }
        }
        if let Some(before) = &inbox.next_before
            && ui.button("更早的通知").clicked()
        {
            self.navigate(Target::Notifications(Page {
                before: Some(before.clone()),
                include_failed: page.include_failed,
                pending_only,
            }));
        }
    }
}

#[cfg(test)]
#[test]
fn desktop_notification_inbox_pages_and_opens_the_saved_question() -> anyhow::Result<()> {
    use super::{DesktopPeer, Mutation, View, egui, json};
    use crate::{plugins::notifications::Policy, run::Turn, store::History};
    use anyhow::{Context as _, ensure};
    use axum::{Json, Router, routing::post};
    use std::{
        fs,
        time::{Duration, Instant},
    };
    use tokio::{net::TcpListener, runtime::Runtime};

    async fn next_notice(
        peer: &DesktopPeer,
        cursor: &mut Option<String>,
    ) -> anyhow::Result<Notice> {
        let (send, receive) = tokio::sync::oneshot::channel();
        let mut send = Some(send);
        let stream = live::subscribe(peer, cursor, move |notice| {
            if let Some(send) = send.take() {
                let _ = send.send(notice);
            }
        });
        tokio::select! {
            event = tokio::time::timeout(Duration::from_secs(8), receive) => Ok(event??),
            result = stream => {
                result?;
                anyhow::bail!("通知流在发出事件前已结束")
            }
        }
    }

    let runtime = Runtime::new()?;
    let home = tempfile::tempdir()?;
    let desktop = tempfile::tempdir()?;
    let plugins = home.path().join("plugins");
    fs::create_dir_all(plugins.join("run-notifications"))?;
    fs::write(
        plugins.join("run-notifications/notifications.toml"),
        "version=1\nkind='run-notifications'\nnotify_failed=true\n",
    )?;
    fs::create_dir_all(plugins.join("draft"))?;
    fs::write(
        plugins.join("draft/plugin.toml"),
        include_str!("../../../../../examples/draft/plugin.toml")
            .replace("require_artifact = true", "require_artifact = false"),
    )?;
    {
        let mut history = History::open(&History::path(home.path())?)?;
        history.prepare_edge()?;
        for index in 0..22 {
            let status = if index == 3 {
                json!({"Failed":"测试失败"})
            } else {
                json!("Complete")
            };
            let turn: Turn = serde_json::from_value(json!({
                "prompt": format!("已存档 {index}"), "model":"local", "attachments":[],
                "reply":"存档", "activities":[], "artifacts":[], "status":status,
            }))?;
            let (_, record) = history.begin(None, turn, &[])?;
            history.save_job_update(&record, Some(Policy::IncludeFailures))?;
        }
    }
    let listener = runtime.block_on(TcpListener::bind("127.0.0.1:0"))?;
    fs::write(
        home.path().join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='fixture',tools=true}}]",
            listener.local_addr()?,
        ),
    )?;
    let provider = Router::new().route("/v1/chat/completions", post(|Json(body): Json<serde_json::Value>| async move {
        let answer = if body["messages"].as_array().and_then(|messages| messages.last()).is_some_and(|last| last["role"] == "tool") {
            json!({"finish_reason":"stop", "message":{"content":"已保存补充内容"}})
        } else {
            json!({"finish_reason":"tool_calls", "message":{"tool_calls":[{
                "id":"ask-recipient", "function":{"name":crate::run::ASK_USER, "arguments":"{\"question\":\"通知发给谁？\"}"}
            }]}})
        };
        Json(json!({"choices":[answer]}))
    }));
    let upstream = runtime.spawn(async move { axum::serve(listener, provider).await });
    let ([invite, _], stop, service) =
        runtime.block_on(crate::edge::test_peer_home(home.path().into()))?;
    let peer = runtime.block_on(DesktopPeer::connect(
        desktop.path(),
        Some(invite.link.into()),
    ))?;
    let mut cursor = runtime.block_on(live::baseline(&peer))?;
    assert!(cursor.is_some());
    let Target::Run(task, run) = runtime.block_on(
        Mutation::new(
            "v1/runs".into(),
            json!({"workflow":"draft", "prompt":"起草复检通知"}),
            None,
        )?
        .send(peer.clone()),
    )?
    else {
        anyhow::bail!("缺少运行")
    };
    let waiting = runtime.block_on(next_notice(&peer, &mut cursor))?;
    assert!(waiting.run_id == run && waiting.task_id == task);
    assert!(matches!(waiting.kind, Kind::Waiting { question_id: 1, .. }));
    let mut state = State {
        peer: Some(peer.clone()),
        ..State::default()
    };
    let ctx = egui::Context::default();
    crate::ui::install_style(&ctx, crate::ui::load_fonts());
    ctx.enable_accesskit();
    let wait = |state: &mut State, ready: &dyn Fn(&State) -> bool| -> anyhow::Result<()> {
        let deadline = Instant::now() + Duration::from_secs(8);
        while !ready(state) && Instant::now() < deadline {
            state.poll(&ctx, &runtime, desktop.path(), true);
            std::thread::sleep(Duration::from_millis(10));
        }
        ensure!(
            ready(state),
            "共享工作区未就绪：{:?} {:?}",
            state.read_error,
            state.error
        );
        Ok(())
    };
    let click = |state: &mut State, label: &str| -> anyhow::Result<()> {
        let mut markdown = egui_commonmark::CommonMarkCache::default();
        let mut render = |ctx: &egui::Context| {
            egui::CentralPanel::default()
                .show(ctx, |ui| state.show(ui, &runtime, desktop.path(), None, &mut markdown));
        };
        let frame = ctx.run(Default::default(), &mut render);
        let target = frame
            .platform_output
            .accesskit_update
            .context("缺少界面节点")?
            .nodes
            .into_iter()
            .find_map(|(id, node)| (node.label() == Some(label)).then_some(id))
            .with_context(|| format!("找不到操作：{label}"))?;
        let _ = ctx.run(
            egui::RawInput {
                events: vec![egui::Event::AccessKitActionRequest(
                    egui::accesskit::ActionRequest {
                        action: egui::accesskit::Action::Click,
                        target,
                        data: None,
                    },
                )],
                ..Default::default()
            },
            &mut render,
        );
        Ok(())
    };
    state.navigate(Target::Run(task.clone(), run.clone()));
    wait(
        &mut state,
        &|state| matches!(&state.view, Some(View::Run(detail, _)) if detail.question.is_some()),
    )?;
    state.navigate(Target::default());
    wait(&mut state, &|state| state.capabilities.notification_inbox)?;
    click(&mut state, "任务通知")?;
    wait(&mut state, &|state| {
        matches!(state.view, Some(View::Notifications(_)))
    })?;
    let Some(View::Notifications(first)) = &state.view else {
        unreachable!()
    };
    assert_eq!(first.notifications.len(), 20);
    assert!(
        first.notifications[0].run_id == run
            && matches!(first.notifications[0].kind, Kind::Waiting { .. })
    );
    assert!(matches!(first.notifications[19].kind, Kind::Failed { .. }));
    assert!(
        first
            .next_before
            .as_deref()
            .is_some_and(|cursor| cursor.ends_with(".failed"))
    );

    click(&mut state, "更早的通知")?;
    wait(
        &mut state,
        &|state| matches!(&state.view, Some(View::Notifications(page)) if page.next_before.is_none()),
    )?;
    let Target::Notifications(previous) = state.target.clone() else {
        unreachable!()
    };
    click(&mut state, "已存档 2")?;
    wait(&mut state, &|state| {
        matches!(state.view, Some(View::Run(_, _)))
    })?;
    click(&mut state, "返回通知")?;
    assert!(state.target == Target::Notifications(previous));
    click(&mut state, "最新通知")?;
    wait(&mut state, &|state| {
        matches!(state.view, Some(View::Notifications(_)))
    })?;
    click(&mut state, "只看待处理")?;
    wait(&mut state, &|state| {
        matches!(&state.view, Some(View::Notifications(page)) if page.notifications.len() == 1)
    })?;
    assert!(matches!(&state.target, Target::Notifications(page) if page.pending_only));
    click(&mut state, "起草复检通知")?;
    wait(
        &mut state,
        &|state| matches!(&state.view, Some(View::Run(detail, _)) if detail.question.is_some()),
    )?;
    state.operate(
        &runtime,
        format!("v1/runs/{}/answer", run.0),
        json!({"id":1,"answer":"仓库主管"}),
        None,
    );
    wait(
        &mut state,
        &|state| matches!(&state.view, Some(View::Run(detail, _)) if detail.run.status == "complete"),
    )?;
    assert!(matches!(&state.target, Target::NotificationRun { run: same, .. } if *same == run));
    click(&mut state, "返回通知")?;
    wait(&mut state, &|state| {
        matches!(&state.view, Some(View::Notifications(page)) if page.notifications.is_empty())
    })?;
    assert!(matches!(&state.target, Target::Notifications(page) if page.pending_only));
    let completed = runtime.block_on(next_notice(&peer, &mut cursor))?;
    assert!(completed.run_id == run && matches!(completed.kind, Kind::Completed { .. }));
    let link = SharedRunLink {
        device: u128::from_str_radix(&peer.device_id, 16)?,
        task: u128::from_str_radix(&completed.task_id.0, 16)?,
        run: u128::from_str_radix(&completed.run_id.0, 16)?,
    };
    assert!(!state.open_shared_notification(SharedRunLink {
        device: link.device ^ 1,
        ..link
    }));
    assert!(state.open_shared_notification(link));
    wait(
        &mut state,
        &|state| matches!(&state.view, Some(View::Run(detail, _)) if detail.run.id == run),
    )?;
    click(&mut state, "返回通知")?;
    wait(&mut state, &|state| {
        matches!(&state.view, Some(View::Notifications(page))
        if page.notifications.first().is_some_and(|notice| notice.run_id == run && matches!(notice.kind, Kind::Completed { .. })) )
    })?;

    stop.send(()).unwrap();
    runtime.block_on(service)??;
    upstream.abort();
    Ok(())
}
