use super::{App, Page, RunLink, Ui, card, egui, heading, primary, settings};
use crate::{
    edge,
    run::{Run, RunOptions},
    store::{CaptureKind, EdgeAuditAction, EdgeAuditPage, EdgeAuditQuery, History},
};
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    future::Future,
    io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tokio::{runtime::Runtime, sync::oneshot, task::JoinHandle};

const SHARING: &str = "desktop-sharing";

#[derive(Default)]
pub(super) struct State {
    relay_setup: String,
    home: Option<Home>,
    exit_requested: bool,
    audit_enabled: bool,
    audit_filters: AuditFilters,
    audit: Option<AuditView>,
}

#[derive(Default)]
struct AuditFilters {
    action: Option<EdgeAuditAction>,
    from_date: String,
    to_date: String,
}

impl AuditFilters {
    fn query(&self, zone: &jiff::tz::TimeZone) -> Result<EdgeAuditQuery> {
        let bound = |text: &str, end: bool| -> Result<Option<i64>> {
            let text = text.trim();
            if text.is_empty() {
                return Ok(None);
            }
            let date = text.parse::<jiff::civil::Date>()?;
            ensure!(date.to_string() == text, "日期格式须为 YYYY-MM-DD");
            let date = if end { date.tomorrow()? } else { date };
            Ok(Some(date.to_zoned(zone.clone())?.timestamp().as_second()))
        };
        let query = EdgeAuditQuery {
            action: self.action,
            from: bound(&self.from_date, false).context("开始日期无效")?,
            until: bound(&self.to_date, true).context("结束日期无效")?,
            ..EdgeAuditQuery::default()
        };
        query.validate().map_err(anyhow::Error::msg)?;
        Ok(query)
    }
}

enum AuditView {
    Editing,
    Loading(JoinHandle<Result<(EdgeAuditQuery, EdgeAuditPage)>>),
    Ready(Result<(EdgeAuditQuery, EdgeAuditPage)>),
}

impl State {
    pub(super) fn configure_audit(&mut self, enabled: bool) {
        self.audit_enabled = enabled;
        self.audit = None;
    }

    pub(super) fn sharing(&self) -> bool {
        self.home.is_some()
    }

    pub(super) fn branch_host(&self) -> Option<edge::DesktopHome> {
        self.home.as_ref().filter(|home| home.stop.is_some() && home.request.is_none())?
            .source.clone()
    }

    pub(super) fn can_start(&self) -> bool {
        self.home.as_ref().is_some_and(|home| {
            home.stop.is_some() && home.request.is_none() && home.view.can_start
        })
    }

    pub(super) fn can_queue(&self) -> bool {
        self.home.as_ref().is_some_and(|home| {
            home.stop.is_some() && home.request.is_none() && home.view.can_queue
        })
    }

    pub(super) fn can_control(&self) -> bool {
        self.home.as_ref().is_some_and(|home| {
            home.stop.is_some() && home.request.is_none() && home.source.is_some()
        })
    }

    pub(super) fn view(&self) -> Option<&edge::DesktopView> {
        self.home.as_ref().map(|home| &home.view)
    }

    pub(super) fn local_home(&self) -> Option<edge::DesktopHome> {
        self.home
            .as_ref()
            .filter(|home| home.stop.is_some())?
            .source
            .clone()
    }
}

struct Home {
    access: edge::DeviceAccess,
    service: JoinHandle<Result<()>>,
    stop: Option<oneshot::Sender<()>>,
    startup: oneshot::Receiver<(edge::DesktopHome, edge::DeviceInvite)>,
    source: Option<edge::DesktopHome>,
    refresh: Option<JoinHandle<Result<edge::DeviceInvite>>>,
    enabling_relay: bool,
    invite: Option<(edge::DeviceInvite, egui::TextureHandle)>,
    next_invite_check: Instant,
    view: edge::DesktopView,
    next_view: Instant,
    view_request: Option<JoinHandle<Result<edge::DesktopView>>>,
    request: Option<(JoinHandle<Result<Option<RunLink>>>, Option<SentDraft>)>,
    data_version: Option<i64>,
}

struct SentDraft {
    selected: Option<i64>,
    text: String,
    attachments: Vec<u64>,
    capture: Option<(CaptureKind, String)>,
    consultation: Option<String>,
    autoplay: bool,
}

impl Home {
    fn stop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
    }

    fn share_file(&mut self, runtime: &Runtime, path: PathBuf, recipient: String) {
        let source = self.source.as_ref().unwrap().clone();
        self.request = Some((
            runtime.spawn(async move { source.share_file(path, recipient).await.map(|()| None) }),
            None,
        ));
    }
}

impl App {
    pub(super) fn open_devices(&mut self) {
        self.page = Page::Devices;
        if !self.devices.sharing() {
            self.start_devices(edge::DeviceAccess::Automatic);
        }
    }

    pub(super) fn restore_device_sharing(&mut self) {
        let Ok(mode) = fs::read(self.root.join(SHARING)) else {
            return;
        };
        let access = match mode.as_slice() {
            b"auto" => edge::DeviceAccess::Automatic,
            b"lan" => edge::DeviceAccess::Configured,
            b"mesh" => edge::DeviceAccess::Mesh,
            _ => return,
        };
        self.start_devices(access);
    }

    fn can_open_devices(&self) -> bool {
        self.execution_lock.is_some() && self.can_restore() && self.attachment_import.is_none()
    }

    pub(super) fn capture_permission(&mut self, ui: &mut Ui) {
        let Some(view) = self.devices.view() else {
            return;
        };
        let Some(gateway) = &self.gateway else {
            return;
        };
        let Some(model) = self.task_model(gateway, None) else {
            return;
        };
        let photo = gateway.can_chat_vision(model);
        let recording = view.recording && gateway.can_chat(model, false);
        if view.devices.is_empty()
            || self.selected_workflow().is_some_and(|workflow| {
                workflow.compares_quotes()
                    || workflow.generation().is_some()
                    || workflow.retrieval_only()
            })
            || self.draft.attachments.len() >= crate::run::MAX_ATTACHMENTS
            || !(photo || recording)
        {
            return;
        }
        let selected = self.draft.capture.as_ref().and_then(|(kind, target)| {
            let label = match kind {
                CaptureKind::Photo if photo => "拍照",
                CaptureKind::Recording if recording => "录音",
                _ => return None,
            };
            let (_, name) = view.devices.iter().find(|(id, _)| id == target)?;
            Some(format!("{label} · {name}"))
        });
        egui::ComboBox::from_id_salt("run-capture-device")
            .width(134.0)
            .selected_text(selected.as_deref().unwrap_or("手机采集授权"))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.draft.capture, None, "关闭");
                for (id, name) in &view.devices {
                    if photo {
                        ui.selectable_value(
                            &mut self.draft.capture,
                            Some((CaptureKind::Photo, id.clone())),
                            format!("拍照 · {name}"),
                        );
                    }
                    if recording {
                        ui.selectable_value(
                            &mut self.draft.capture,
                            Some((CaptureKind::Recording, id.clone())),
                            format!("录音 · {name}"),
                        );
                    }
                }
            })
            .response
            .on_hover_text("本次运行可向所选手机发起一次采集请求");
    }

    fn start_devices(&mut self, access: edge::DeviceAccess) {
        if !self.can_open_devices() {
            return;
        }
        let Some(lock) = self.execution_lock.take() else {
            return;
        };
        let (ready, startup) = oneshot::channel();
        let (stop, shutdown) = oneshot::channel();
        let service = self.runtime.spawn(edge::desktop_home(
            self.root.clone(),
            lock,
            access,
            ready,
            shutdown,
        ));
        self.devices.home = Some(Home {
            access,
            service,
            stop: Some(stop),
            startup,
            source: None,
            refresh: None,
            enabling_relay: false,
            invite: None,
            next_invite_check: Instant::now(),
            view: edge::DesktopView::default(),
            next_view: Instant::now(),
            view_request: None,
            request: None,
            data_version: None,
        });
    }

    pub(super) fn stop_devices_for_exit(&mut self) -> bool {
        let Some(home) = &mut self.devices.home else {
            return false;
        };
        self.devices.exit_requested = true;
        if home.request.is_none() {
            home.stop();
        }
        true
    }

    pub(super) fn submit_shared(&mut self, ctx: &egui::Context, run: Run) {
        let capture = self.draft.capture.clone().filter(|(kind, target)| {
            run.allows_phone_capture(*kind)
                && self.devices.view().is_some_and(|view| {
                    (kind.is_photo() || view.recording)
                        && view.devices.iter().any(|(id, _)| id == target)
                })
        });
        let options = RunOptions {
            goal: self.draft.goal,
            capture,
            consultation: self.draft.consultation.clone(),
            consultation_required: self.draft.consultation.is_some(),
            allow_skill_operations: true,
            alternative_of: None,
        };
        self.submit_shared_task(ctx, true, |source, selected| async move {
            source.submit(selected, run, options).await
        });
    }

    pub(super) fn submit_shared_task<F>(
        &mut self,
        ctx: &egui::Context,
        allow_queue: bool,
        submit: impl FnOnce(edge::DesktopHome, Option<i64>) -> F,
    ) where
        F: Future<Output = Result<(i64, i64)>> + Send + 'static,
    {
        if !(self.devices.can_start() || allow_queue && self.devices.can_queue()) {
            return;
        }
        let autoplay = allow_queue && self.autoplays_reply() && super::reply_window_focused(ctx);
        let home = self.devices.home.as_mut().unwrap();
        let source = home.source.as_ref().unwrap().clone();
        let sent = SentDraft {
            selected: self.selected,
            text: self.draft.text.clone(),
            attachments: self.draft.attachments.iter().map(|file| file.id).collect(),
            capture: self.draft.capture.clone(),
            consultation: self.draft.consultation.clone(),
            autoplay,
        };
        let request = submit(source, sent.selected);
        home.request = Some((
            self.runtime.spawn(async move { request.await.map(|(task, turn)| Some(RunLink { task, turn })) }),
            Some(sent),
        ));
        ctx.request_repaint_after(Duration::from_millis(100));
    }

    pub(super) fn control_shared(
        &mut self,
        ctx: &egui::Context,
        turn: i64,
        action: edge::DesktopAction,
    ) {
        if !self.devices.can_control() {
            return;
        }
        let home = self.devices.home.as_mut().unwrap();
        let source = home.source.as_ref().unwrap().clone();
        home.request = Some((
            self.runtime
                .spawn(async move { source.act(turn, action).await.map(|()| None) }),
            None,
        ));
        ctx.request_repaint_after(Duration::from_millis(100));
    }

    pub(super) fn ask_shared_knowledge(
        &mut self,
        ctx: &egui::Context,
        id: i64,
        question: crate::plugins::knowledge::Question,
    ) {
        if !(self.devices.can_start() || self.devices.can_queue()) {
            return;
        }
        let home = self.devices.home.as_mut().unwrap();
        let source = home.source.as_ref().unwrap().clone();
        home.request = Some((
            self.runtime.spawn(async move {
                let (task, turn) = source.ask_knowledge(id, question).await?;
                Ok(Some(RunLink { task, turn }))
            }),
            None,
        ));
        ctx.request_repaint_after(Duration::from_millis(100));
    }

    fn poll_shared_runs(&mut self, ctx: &egui::Context) {
        let Some(home) = self.devices.home.as_mut() else {
            return;
        };
        let completed = home
            .request
            .as_ref()
            .is_some_and(|(request, _)| request.is_finished());
        if completed {
            let (request, sent) = home.request.take().unwrap();
            home.next_view = Instant::now();
            match self
                .runtime
                .block_on(request)
                .map_err(anyhow::Error::from)
                .and_then(|result| result)
            {
                Ok(Some(link)) if sent.is_none() => {
                    if self.page == Page::Knowledge {
                        self.open_saved_run(link.task, link.turn);
                    }
                }
                Ok(Some(link)) => {
                    let sent = sent.unwrap();
                    let current = self.selected == sent.selected;
                    let draft = if current {
                        Some(&mut self.draft)
                    } else {
                        self.drafts.get_mut(&sent.selected)
                    };
                    if let Some(draft) = draft {
                        if draft.capture == sent.capture {
                            draft.capture = None;
                        }
                        if draft.consultation == sent.consultation {
                            draft.consultation = None;
                        }
                        if draft.text == sent.text
                            && draft
                                .attachments
                                .iter()
                                .map(|file| file.id)
                                .eq(sent.attachments)
                        {
                            draft.text.clear();
                            draft.attachments.clear();
                        }
                    }
                    if current && self.page == Page::Task {
                        self.show_archived = false;
                        self.select_task(Some(link.task), true);
                        self.scroll_to_last = true;
                        if sent.autoplay {
                            self.arm_reply_autoplay(ctx, link);
                        }
                    }
                }
                Ok(None) => {}
                Err(error) => self.fail("共享操作失败", error),
            }
        }
        let home = self.devices.home.as_mut().unwrap();
        if self.devices.exit_requested && home.request.is_none() {
            home.stop();
        }
        if home
            .view_request
            .as_ref()
            .is_some_and(JoinHandle::is_finished)
        {
            let request = home.view_request.take().unwrap();
            if let Ok(Ok(view)) = self.runtime.block_on(request) {
                home.view = view;
            }
        }
        if home.stop.is_some() {
            let now = Instant::now();
            if home.view_request.is_none()
                && now >= home.next_view
                && let Some(source) = &home.source
            {
                let source = source.clone();
                let task = self.selected;
                home.view_request =
                    Some(self.runtime.spawn(async move { source.view(task).await }));
                home.next_view = now + Duration::from_millis(350);
            }
            // ponytail: refresh committed records only when SQLite reports a write. Load
            // individual changed turns when shared conversations exceed a local thread's budget.
            if let Ok(version) = self.history.data_version()
                && home.data_version != Some(version)
            {
                let records = self
                    .selected
                    .map(|task| self.history.browse_turns(task))
                    .transpose();
                if let Ok(records) = records {
                    if let Some((records, _)) = records {
                        self.turns = records;
                        self.turn_heights.clear();
                    }
                    home.data_version = Some(version);
                    self.refresh_tasks();
                }
            }
        }
        if matches!(self.page, Page::Task | Page::History) || completed {
            ctx.request_repaint_after(Duration::from_millis(150));
        }
    }

    pub(super) fn poll_devices(&mut self, ctx: &egui::Context) {
        let Some(home) = &mut self.devices.home else {
            return;
        };
        if home.service.is_finished() {
            let home = self.devices.home.take().unwrap();
            let service = self
                .runtime
                .block_on(home.service)
                .map_err(anyhow::Error::from)
                .and_then(|result| result);
            if self.devices.exit_requested {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            match History::execution_lock(&self.root.join("execution.sqlite3")) {
                Ok(lock) => self.execution_lock = Some(lock),
                Err(error) => self.fail("无法恢复桌面写入", error),
            }
            self.refresh_tasks();
            if let Err(error) = service {
                self.fail("无法开启设备连接", error);
            }
            return;
        }
        let mut started = false;
        let invite = if let Ok((source, invite)) = home.startup.try_recv() {
            started = true;
            home.source = Some(source);
            home.next_invite_check = Instant::now() + Duration::from_secs(1);
            Some(Ok(invite))
        } else if home.refresh.as_ref().is_some_and(JoinHandle::is_finished) {
            Some(
                self.runtime
                    .block_on(home.refresh.take().unwrap())
                    .map_err(anyhow::Error::from)
                    .and_then(|result| result),
            )
        } else {
            None
        };
        if let Some(invite) = invite {
            let enabling_relay = std::mem::take(&mut home.enabling_relay);
            match invite.and_then(|invite| {
                if home
                    .invite
                    .as_ref()
                    .is_some_and(|(shown, _)| shown.link == invite.link)
                {
                    return Ok(None);
                }
                qr_texture(ctx, invite).map(Some)
            }) {
                Ok(Some(invite)) => {
                    if invite.0.remote == edge::RemoteAccess::Relay {
                        self.devices.relay_setup.clear();
                    }
                    home.invite = Some(invite);
                }
                Ok(None) => {}
                Err(error) => {
                    home.next_invite_check = Instant::now() + Duration::from_secs(5);
                    let operation = if enabling_relay {
                        "无法启用异地访问"
                    } else {
                        "无法生成配对码"
                    };
                    self.fail(operation, error);
                }
            }
        }
        if started {
            let mode: &[u8] = match self.devices.home.as_ref().unwrap().access {
                edge::DeviceAccess::Automatic => b"auto",
                edge::DeviceAccess::Configured => b"lan",
                edge::DeviceAccess::Mesh => b"mesh",
            };
            let path = self.root.join(SHARING);
            if fs::read(&path).ok().as_deref() != Some(mode)
                && let Err(error) = crate::store::atomic_write(&path, mode)
            {
                self.fail("无法记住设备连接设置", error);
            }
        }
        let home = self.devices.home.as_mut().unwrap();
        if self.page == Page::Devices
            && home.stop.is_some()
            && home.refresh.is_none()
            && Instant::now() >= home.next_invite_check
            && let Some(source) = home.source.clone()
        {
            // ponytail: check the invite only while the pairing screen is open.
            let current = home.invite.as_ref().map(|(invite, _)| invite.clone());
            home.refresh = Some(
                self.runtime
                    .spawn(async move { source.invite(current).await }),
            );
            home.next_invite_check = Instant::now() + Duration::from_secs(1);
        }
        if self.page == Page::Devices || self.devices.exit_requested {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        self.poll_shared_runs(ctx);
    }

    fn show_device_audit(&mut self, ui: &mut Ui) {
        if matches!(&self.devices.audit, Some(AuditView::Loading(task)) if task.is_finished())
            && let Some(AuditView::Loading(task)) = self.devices.audit.take()
        {
            self.devices.audit = Some(AuditView::Ready(
                self.runtime
                    .block_on(task)
                    .map_err(anyhow::Error::from)
                    .and_then(|result| result),
            ));
        }
        let loading = matches!(self.devices.audit, Some(AuditView::Loading(_)));
        let zone = jiff::tz::TimeZone::system();
        let action_label = |action: &str| match action {
            "paired" => "设备配对",
            "revoked" => "撤销配对",
            "config_reloaded" => "配置重载",
            _ => "操作记录",
        };
        let filters = &mut self.devices.audit_filters;
        let (dates_changed, apply) = ui
            .add_enabled_ui(!loading, |ui| {
                let previous_action = filters.action;
                let selected_label = |action: Option<EdgeAuditAction>| {
                    action.map_or("全部操作", |action| action_label(action.name()))
                };
                egui::ComboBox::from_label("操作类型")
                    .selected_text(selected_label(filters.action))
                    .show_ui(ui, |ui| {
                        for action in [
                            None,
                            Some(EdgeAuditAction::Paired),
                            Some(EdgeAuditAction::Revoked),
                            Some(EdgeAuditAction::ConfigReloaded),
                        ] {
                            ui.selectable_value(
                                &mut filters.action,
                                action,
                                selected_label(action),
                            );
                        }
                    });
                ui.horizontal_wrapped(|ui| {
                    let mut edited = false;
                    let mut enter = false;
                    for (name, value) in [
                        ("开始日期", &mut filters.from_date),
                        ("结束日期", &mut filters.to_date),
                    ] {
                        ui.horizontal(|ui| {
                            let label = ui.label(name);
                            let response = ui
                                .add(
                                    egui::TextEdit::singleline(value)
                                        .hint_text("YYYY-MM-DD")
                                        .desired_width(108.0),
                                )
                                .labelled_by(label.id);
                            edited |= response.changed();
                            enter |= response.lost_focus()
                                && ui.input(|input| input.key_pressed(egui::Key::Enter));
                        });
                    }
                    let apply = ui.button("应用筛选").clicked();
                    if ui.button("清除筛选").clicked() {
                        *filters = AuditFilters::default();
                        return (false, true);
                    }
                    (edited, apply || enter || previous_action != filters.action)
                })
                .inner
            })
            .inner;
        if dates_changed {
            self.devices.audit = Some(AuditView::Editing);
        }
        if apply || self.devices.audit.is_none() {
            match filters.query(&zone) {
                Ok(query) => self.load_device_audit(ui.ctx(), query),
                Err(error) => self.devices.audit = Some(AuditView::Ready(Err(error))),
            }
        }
        let mut next = None;
        match &self.devices.audit {
            Some(AuditView::Editing) => {
                ui.label("应用筛选后查看记录");
            }
            Some(AuditView::Loading(_)) => {
                ui.spinner();
            }
            Some(AuditView::Ready(Ok((query, page)))) => {
                if page.events.is_empty() {
                    ui.label("当前筛选范围内没有设备授权记录");
                }
                for event in &page.events {
                    let date = jiff::Timestamp::from_second(event.created_at)
                        .map(|time| {
                            time.to_zoned(zone.clone())
                                .strftime("%Y-%m-%d %H:%M:%S")
                                .to_string()
                        })
                        .unwrap_or_else(|_| "时间无效".into());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(date);
                        ui.strong(action_label(&event.action));
                        if let Some(name) = &event.device_name {
                            ui.label(name)
                                .on_hover_text(event.device_id.as_deref().unwrap_or_default());
                        }
                    });
                }
                if let Some(before) = page.next_before
                    && ui.button("更早的记录").clicked()
                {
                    next = Some(EdgeAuditQuery {
                        before: Some(before),
                        ..*query
                    });
                }
            }
            Some(AuditView::Ready(Err(error))) => {
                ui.colored_label(ui.visuals().error_fg_color, format!("{error:#}"));
            }
            None => {}
        }
        if let Some(query) = next {
            self.load_device_audit(ui.ctx(), query);
        }
    }

    fn load_device_audit(&mut self, ctx: &egui::Context, query: EdgeAuditQuery) {
        let path = self.history_path.clone();
        let wake = ctx.clone();
        self.devices.audit = Some(AuditView::Loading(self.runtime.spawn_blocking(move || {
            let page = History::open_read_only(&path).and_then(|history| history.edge_audit(query));
            wake.request_repaint();
            Ok((query, page?))
        })));
    }

    pub(super) fn show_devices(&mut self, ui: &mut Ui) {
        settings(ui, |ui| {
            ui.label(heading("连接设备", 24.0));
            if self.devices.audit_enabled {
                ui.collapsing("设备授权历史", |ui| self.show_device_audit(ui));
            }
            if !self.shared_workspace.connected() {
                card(ui, |ui| self.shared_workspace.show_join(ui, &self.runtime, &self.root));
            }
            if let Some(home) = &mut self.devices.home {
                let Some(source) = home.source.clone().filter(|_| home.stop.is_some()) else {
                    ui.spinner();
                    ui.label(if home.stop.is_none() {
                        "正在关闭设备连接"
                    } else {
                        "正在开启设备连接"
                    });
                    return;
                };
                let remote = home
                    .invite
                    .as_ref()
                    .map_or(edge::RemoteAccess::None, |(invite, _)| invite.remote);
                card(ui, |ui| {
                    ui.strong("打开手机 Mocon，点扫码加入");
                    if let Some((invite, qr)) = &home.invite
                        && invite.expires_at > jiff::Timestamp::now().as_second()
                    {
                        ui.add(
                            egui::Image::new((qr.id(), qr.size_vec2()))
                                .alt_text("Mocon 一次性配对二维码"),
                        );
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("复制邀请").clicked() {
                                ui.ctx().copy_text(invite.link.to_string());
                            }
                            ui.label("给另一台电脑，或发到手机上打开。");
                        });
                        ui.label(match remote {
                            edge::RemoteAccess::None => "当前仅支持同一局域网",
                            edge::RemoteAccess::Mesh => "也可通过已加入的私有组网连接",
                            edge::RemoteAccess::Relay if home.view.relay_connected => {
                                "异地中继已连接"
                            }
                            edge::RemoteAccess::Relay
                                if invite.link.query_pairs().any(|(key, _)| key == "lan") =>
                            {
                                "异地中继连接中。同一局域网内可以先扫码。"
                            }
                            edge::RemoteAccess::Relay => "异地中继连接中，连通后可扫码。",
                        });
                    } else {
                        ui.spinner();
                    }
                    if !home.view.devices.is_empty() {
                        ui.label(format!("已配对 {} 台设备", home.view.devices.len()));
                    }
                });
                if !home.view.devices.is_empty() {
                    card(ui, |ui| {
                        ui.strong("共享文件");
                        ui.label("所选设备可在任务中添加文件。共享随 Mocon 关闭而结束。");
                        let mut chosen = None;
                        for (id, name) in &home.view.devices {
                            ui.push_id(id, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(name);
                                    if ui
                                        .add_enabled(
                                            home.request.is_none(),
                                            egui::Button::new("选择文件…"),
                                        )
                                        .clicked()
                                    {
                                        chosen = Some(id.clone());
                                    }
                                });
                                for share in home
                                    .view
                                    .file_shares
                                    .iter()
                                    .filter(|share| &share.recipient == id)
                                {
                                    ui.push_id(&share.id, |ui| {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(&share.name);
                                            if ui
                                                .add_enabled(
                                                    home.request.is_none(),
                                                    egui::Button::new("撤回"),
                                                )
                                                .clicked()
                                            {
                                                let (source, id) =
                                                    (source.clone(), share.id.clone());
                                                home.request = Some((
                                                    self.runtime.spawn(async move {
                                                        source
                                                            .withdraw_file(id)
                                                            .await
                                                            .map(|()| None)
                                                    }),
                                                    None,
                                                ));
                                            }
                                        });
                                    });
                                }
                            });
                        }
                        if let Some(recipient) = chosen
                            && let Some(path) =
                                rfd::FileDialog::new().set_title("选择共享文件").pick_file()
                        {
                            home.share_file(&self.runtime, path, recipient);
                        }
                    });
                }
                if remote != edge::RemoteAccess::Relay {
                    let mut link = None;
                    ui.collapsing("高级连接设置", |ui| {
                        ui.add_enabled(
                            !home.enabling_relay,
                            egui::TextEdit::singleline(&mut self.devices.relay_setup)
                                .password(true)
                                .char_limit(2048)
                                .hint_text("粘贴自托管中继配置链接")
                                .desired_width(f32::INFINITY),
                        );
                        let can_enable =
                            !home.enabling_relay && !self.devices.relay_setup.trim().is_empty();
                        if ui
                            .add_enabled(can_enable, egui::Button::new("启用自托管中继"))
                            .clicked()
                        {
                            link = Some(self.devices.relay_setup.trim().to_owned());
                        }
                    });
                    if let Some(link) = link {
                        if let Some(refresh) = home.refresh.take() {
                            refresh.abort();
                        }
                        home.enabling_relay = true;
                        home.refresh = Some(
                            self.runtime
                                .spawn(async move { source.enable_relay(&link).await }),
                        );
                    }
                    if home.enabling_relay {
                        ui.spinner();
                    }
                }
                ui.label("Mocon 打开时，已配对设备可访问此工作区。");
                if ui
                    .add_enabled(home.request.is_none(), egui::Button::new("停止共享"))
                    .clicked()
                {
                    match forget_sharing(&self.root) {
                        Ok(()) => home.stop(),
                        Err(error) => self.fail("无法关闭自动共享", error),
                    }
                }
                return;
            }
            let can_start = self.can_open_devices();
            card(ui, |ui| {
                ui.strong("邀请设备");
                ui.label("开启设备连接后，已配对的设备可访问这台电脑上的会话。");
                if ui
                    .add_enabled(can_start, primary("开启共享并生成邀请", 158.0))
                    .clicked()
                {
                    self.open_devices();
                }
            });
            if !can_start {
                ui.label("请等待当前任务或数据操作结束，并确认此窗口可写入任务记录。");
            }
            if self.root.join(SHARING).is_file()
                && ui.button("关闭自动共享").clicked()
                && let Err(error) = forget_sharing(&self.root)
            {
                self.fail("无法关闭自动共享", error);
            }
        });
    }
}

fn forget_sharing(root: &Path) -> io::Result<()> {
    match fs::remove_file(root.join(SHARING)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

fn qr_texture(
    ctx: &egui::Context,
    invite: edge::DeviceInvite,
) -> Result<(edge::DeviceInvite, egui::TextureHandle)> {
    let qr = qrcode::QrCode::new(invite.link.as_str())?;
    let modules = qr.width() + 8;
    let scale = (264 / modules).max(1);
    let side = modules * scale;
    let mut image = egui::ColorImage::filled([side, side], egui::Color32::WHITE);
    for y in 0..qr.width() {
        for x in 0..qr.width() {
            if qr[(x, y)] == qrcode::Color::Dark {
                for row in (y + 4) * scale..(y + 5) * scale {
                    let start = row * side + (x + 4) * scale;
                    image.pixels[start..start + scale].fill(egui::Color32::BLACK);
                }
            }
        }
    }
    let texture = ctx.load_texture("device-invite", image, egui::TextureOptions::NEAREST);
    Ok((invite, texture))
}

#[cfg(test)]
#[test]
fn desktop_audit_filters_local_dates_and_keeps_them_on_the_next_page() -> Result<()> {
    use super::{install_style, load_fonts};

    let root = tempfile::tempdir()?;
    let mut app = App::open(root.path().into())?;
    app.history.prepare_edge()?;
    let filters = AuditFilters {
        action: Some(EdgeAuditAction::Revoked),
        from_date: "2024-03-10".into(),
        to_date: "2024-03-10".into(),
    };
    let dst = filters.query(&jiff::tz::TimeZone::get("America/New_York")?)?;
    assert_eq!(dst.until.unwrap() - dst.from.unwrap(), 23 * 3600);
    let local = filters.query(&jiff::tz::TimeZone::system())?;
    let from = local.from.unwrap();
    let until = local.until.unwrap();
    let db = rusqlite::Connection::open(&app.history_path)?;
    for (time, action) in (from..from + 21).map(|time| (time, "revoked")).chain([
        (from - 1, "revoked"),
        (until, "revoked"),
        (from, "paired"),
    ]) {
        db.execute(
            "INSERT INTO edge_audit(created_at, action) VALUES (?1, ?2)",
            rusqlite::params![time, action],
        )?;
    }
    app.devices.audit_filters = filters;
    let ctx = egui::Context::default();
    install_style(&ctx, load_fonts());
    ctx.enable_accesskit();
    let frame = |app: &mut App, events| {
        ctx.run(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.show_device_audit(ui));
            },
        )
    };
    let settled = |app: &mut App| -> Result<egui::FullOutput> {
        let start = Instant::now();
        while matches!(&app.devices.audit, Some(AuditView::Loading(task)) if !task.is_finished()) {
            ensure!(
                start.elapsed() < Duration::from_secs(3),
                "授权历史查询未完成"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(frame(app, vec![]))
    };
    frame(&mut app, vec![]);
    let output = settled(&mut app)?;
    let Some(AuditView::Ready(Ok((_, first)))) = &app.devices.audit else {
        anyhow::bail!("缺少首屏筛选结果");
    };
    assert_eq!(first.events.len(), 20);
    assert_eq!(first.events[0].created_at, from + 20);
    let target = output
        .platform_output
        .accesskit_update
        .unwrap()
        .nodes
        .into_iter()
        .find(|(_, node)| node.label() == Some("更早的记录"))
        .context("缺少下一页按钮")?
        .0;
    frame(
        &mut app,
        vec![egui::Event::AccessKitActionRequest(
            egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click,
                target,
                data: None,
            },
        )],
    );
    settled(&mut app)?;
    let Some(AuditView::Ready(Ok((query, second)))) = &app.devices.audit else {
        anyhow::bail!("缺少下一页筛选结果");
    };
    assert_eq!((query.from, query.until), (local.from, local.until));
    assert!(query.action == Some(EdgeAuditAction::Revoked));
    assert_eq!(second.events.len(), 1);
    assert_eq!(second.events[0].created_at, from);
    assert_eq!(second.events[0].action, "revoked");
    assert!(second.next_before.is_none());
    Ok(())
}

#[cfg(test)]
#[test]
fn desktop_and_worker_share_the_same_run() -> Result<()> {
    use axum::{Json, Router, routing::post};
    use serde_json::{Value, json};
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };

    #[track_caller]
    fn wait_for(app: &mut App, ready: impl Fn(&App) -> bool) {
        let ctx = egui::Context::default();
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while !ready(app) && std::time::Instant::now() < deadline {
            app.poll_devices(&ctx);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(ready(app));
    }

    fn shown_invite(app: &App) -> &edge::DeviceInvite {
        &app.devices
            .home
            .as_ref()
            .unwrap()
            .invite
            .as_ref()
            .unwrap()
            .0
    }
    let temp = tempfile::tempdir()?;
    let occupied = std::net::TcpListener::bind("127.0.0.1:0")?;
    let model = std::net::TcpListener::bind("127.0.0.1:0")?;
    model.set_nonblocking(true)?;
    std::fs::write(
        temp.path().join("models.toml"),
        format!(
            "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='smoke',tools=true}}]",
            model.local_addr()?,
        ),
    )?;
    let config = temp.path().join("edge.toml");
    std::fs::write(
        &config,
        format!(
            "version = 1\nlisten = {:?}\nbearer_token_env = \"MOCON_TEST_EDGE_TOKEN\"",
            occupied.local_addr()?.to_string()
        ),
    )?;
    let mut app = App::open(temp.path().to_owned())?;
    assert!(app.execution_lock.is_some());
    assert!(!app.devices.sharing());
    app.open_devices();
    assert!(app.execution_lock.is_none());
    wait_for(&mut app, |app| !app.devices.sharing());
    assert!(app.execution_lock.is_some());
    assert!(app.notice.take().is_some_and(|(_, error)| error));

    let address = occupied.local_addr()?;
    drop(occupied);
    std::fs::write(
        &config,
        format!("version = 1\nlisten = '{address}'\nbearer_token_env = 'MOCON_TEST_EDGE_TOKEN'"),
    )?;
    std::fs::write(
        temp.path().join("relay-connection.json"),
        serde_json::to_vec(&serde_json::json!({
            "url": "https://127.0.0.1:1/",
            "pin": "0".repeat(64),
            "token": "a".repeat(43),
        }))?,
    )?;
    let finish = Arc::new(AtomicBool::new(false));
    let model_finish = finish.clone();
    let model = app.runtime.spawn(async move {
        let listener = tokio::net::TcpListener::from_std(model).unwrap();
        let routes = Router::new().route("/v1/chat/completions", post(move || {
            let finish = model_finish.clone();
            async move {
                if !finish.load(Ordering::Relaxed) {
                    std::future::pending::<()>().await;
                }
                Json(json!({"choices":[{"finish_reason":"stop", "message":{"content":"回到同一会话"}}]}))
            }
        }));
        axum::serve(listener, routes).await.unwrap();
    });
    app.open_devices();
    wait_for(&mut app, |app| {
        app.devices
            .home
            .as_ref()
            .is_some_and(|home| home.invite.is_some())
    });
    let home = app.devices.home.as_ref().unwrap();
    let (first, texture) = home.invite.as_ref().unwrap();
    assert!(texture.size()[0] >= 128);
    let source = home.source.as_ref().unwrap();
    assert!(first.remote == edge::RemoteAccess::Relay);
    assert!(!app.runtime.block_on(source.view(None))?.relay_connected);
    let same = app.runtime.block_on(source.invite(Some(first.clone())))?;
    let first_link = first.link.clone();
    assert_eq!(first_link.scheme(), "mocon");
    assert_eq!(same.link, first_link);
    app.open_devices();
    assert_eq!(shown_invite(&app).link, first_link);
    let code = first_link
        .query_pairs()
        .find(|(key, _)| key == "code")
        .unwrap()
        .1
        .into_owned();
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(3))
        .build()?;
    let base = format!("http://{address}/v1");
    let paired: Value = app.runtime.block_on(async {
        client
            .post(format!("{base}/pair"))
            .json(&json!({"code": code, "name": "协作设备"}))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await
    })?;
    wait_for(&mut app, |app| shown_invite(app).link != first_link);
    let next_link = shown_invite(&app).link.clone();
    rusqlite::Connection::open(&app.history_path)?
        .execute("UPDATE edge_invites SET expires_at = 0", [])?;
    wait_for(&mut app, |app| shown_invite(app).link != next_link);
    app.page = Page::Task;
    let token = paired["token"].as_str().unwrap();
    let device = paired["device"]["id"].as_str().unwrap();
    let worker_poll = || {
        client
            .post(format!("{base}/worker/poll"))
            .bearer_auth(token)
            .json(&json!({
                "version": crate::run::portable::PROTOCOL, "instance": "a".repeat(32),
                "models": {"local": false}, "workflows": {},
            }))
    };
    let poll = || {
        app.runtime.block_on(async {
            worker_poll()
                .send()
                .await?
                .error_for_status()?
                .json::<Value>()
                .await
        })
    };
    assert!(poll()?["work"].is_null());
    wait_for(&mut app, |app| app.devices.can_start());
    let ctx = egui::Context::default();
    app.draft.text = "桌面发起，设备接管".into();
    app.draft
        .attachments
        .push(crate::run::Attachment::from_bytes(
            "handoff.txt".into(),
            b"shared attachment".to_vec(),
        )?);
    app.start(&ctx);
    wait_for(&mut app, |app| {
        app.selected.is_some() && app.turns.len() == 1 && !app.devices.can_start()
    });
    let task = app.selected.unwrap();
    let turn = app.turns[0].id;
    let run = app.history.edge_run_id(turn)?.unwrap();
    assert!(app.draft.text.is_empty());
    assert!(app.draft.attachments.is_empty());
    app.control_shared(&ctx, turn, edge::DesktopAction::Handoff(device.into()));
    wait_for(&mut app, |app| {
        app.devices
            .view()
            .unwrap()
            .executor
            .as_ref()
            .is_some_and(|(id, _)| id == device)
    });
    let work: Value = app
        .runtime
        .block_on(async { worker_poll().send().await?.error_for_status()?.json().await })?;
    assert_eq!(work["work"]["run_id"], run);
    assert_eq!(work["work"]["attachments"][0]["name"], "handoff.txt");
    assert_eq!(
        work["work"]["attachments"][0]["data_base64"],
        "c2hhcmVkIGF0dGFjaG1lbnQ="
    );
    finish.store(true, Ordering::Relaxed);
    app.control_shared(&ctx, turn, edge::DesktopAction::Handoff("home".into()));
    wait_for(&mut app, |app| {
        app.turns
            .first()
            .is_some_and(|record| record.turn.reply == "回到同一会话")
    });
    assert_eq!(app.selected, Some(task));
    assert_eq!(app.turns[0].id, turn);
    assert_eq!(
        app.history.edge_run_id(turn)?.as_deref(),
        Some(run.as_str())
    );
    let shared = temp.path().join("paired-notes.txt");
    fs::write(&shared, "immutable snapshot")?;
    app.devices
        .home
        .as_mut()
        .unwrap()
        .share_file(&app.runtime, shared.clone(), device.into());
    wait_for(&mut app, |app| {
        app.devices
            .view()
            .is_some_and(|view| view.file_shares.len() == 1)
    });
    fs::write(shared, "private edit")?;
    let resource = app.devices.view().unwrap().file_shares[0].id.clone();
    let invite = shown_invite(&app);
    let code = invite
        .link
        .query_pairs()
        .find(|(key, _)| key == "code")
        .unwrap()
        .1;
    let list = |token: &str| client.get(format!("{base}/resources")).bearer_auth(token);
    let revoke = |token: &str| {
        client
            .delete(format!("{base}/resources/{resource}"))
            .bearer_auth(token)
    };
    let followup: Value = app.runtime.block_on(async {
        let other: Value = client
            .post(format!("{base}/pair"))
            .json(&json!({"code": code, "name": "其他设备"}))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let other = other["token"].as_str().unwrap();
        assert_eq!(
            list(other)
                .send()
                .await?
                .error_for_status()?
                .json::<Value>()
                .await?["files"],
            json!([])
        );
        assert_eq!(
            client
                .post(format!("{base}/runs"))
                .bearer_auth(other)
                .header("idempotency-key", "wrong-file-recipient")
                .json(&json!({"prompt":"读取共享附件", "attachments":[{"resource_id":resource}]}))
                .send()
                .await?
                .status(),
            reqwest::StatusCode::NOT_FOUND,
        );
        revoke(token).send().await?.error_for_status()?;
        let listed: Value = list(token).send().await?.error_for_status()?.json().await?;
        assert_eq!(listed["files"][0]["id"], resource);
        assert_eq!(listed["files"][0]["name"], "paired-notes.txt");
        let snapshot: Value = client
            .get(format!("{base}/runs/{run}"))
            .bearer_auth(token)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        client
            .post(format!("{base}/runs"))
            .bearer_auth(token)
            .header("idempotency-key", "paired-followup")
            .json(&json!({
                "prompt":"设备跟进", "task_id": snapshot["task_id"], "generic":true,
                "attachments":[{"resource_id":resource}]
            }))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await
    })?;
    wait_for(&mut app, |app| {
        app.turns.len() == 2 && app.turns[1].turn.reply == "回到同一会话"
    });
    assert_eq!(app.selected, Some(task));
    assert_eq!(
        app.history.edge_run_id(app.turns[1].id)?.as_deref(),
        followup["id"].as_str()
    );
    let source = app.devices.local_home().unwrap();
    app.runtime
        .block_on(source.withdraw_file(resource.clone()))?;
    app.runtime.block_on(async {
        assert_eq!(
            list(token)
                .send()
                .await?
                .error_for_status()?
                .json::<Value>()
                .await?["files"],
            json!([])
        );
        let followup = followup["id"].as_str().unwrap();
        let citation: Value = client
            .get(format!("{base}/runs/{followup}/source"))
            .bearer_auth(token)
            .query(&[("ref", "mocon-attachment:1/1")])
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        assert_eq!(citation["text"], "immutable snapshot");
        Ok::<_, reqwest::Error>(())
    })?;
    assert!(app.execution_lock.is_none());
    app.devices.home.as_mut().unwrap().stop();
    wait_for(&mut app, |app| !app.devices.sharing());
    assert!(app.execution_lock.is_some());
    assert_eq!(fs::read(temp.path().join(SHARING))?, b"auto");
    model.abort();
    drop(app);

    let mut reopened = App::open(temp.path().to_owned())?;
    wait_for(&mut reopened, |app| {
        app.devices
            .home
            .as_ref()
            .is_some_and(|home| home.source.is_some())
    });
    reopened.runtime.block_on(async {
        client
            .get(format!("{base}/runs/{run}"))
            .bearer_auth(token)
            .send()
            .await?
            .error_for_status()
    })?;
    forget_sharing(temp.path())?;
    reopened.devices.home.as_mut().unwrap().stop();
    wait_for(&mut reopened, |app| !app.devices.sharing());
    drop(reopened);
    assert!(!App::open(temp.path().to_owned())?.devices.sharing());
    Ok(())
}
