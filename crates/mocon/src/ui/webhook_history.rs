use super::{App, RunLink, egui};
use crate::{
    plugins::webhook,
    run::RunStatus,
    store::{AutomationPage, History},
};
use anyhow::Result;
use std::path::PathBuf;
use tokio::{runtime::Runtime, task::JoinHandle};

pub(super) struct Dialog {
    directory: PathBuf,
    triggers: Vec<webhook::Trigger>,
    selected: usize,
    failures_only: bool,
    page: Page,
    change: Option<(usize, JoinHandle<Result<()>>)>,
    error: Option<anyhow::Error>,
    sample: String,
    preview: Option<Result<Vec<String>>>,
    sample_run: Option<JoinHandle<Result<(i64, i64)>>>,
}

enum Page {
    Loading(JoinHandle<Result<AutomationPage>>),
    Ready(Result<AutomationPage>),
}

pub(super) enum AutomationAction {
    Open(RunLink),
    Retry { run: RunLink, original: i64, scope: String },
}

impl Page {
    fn load(
        runtime: &Runtime,
        ctx: &egui::Context,
        path: PathBuf,
        trigger: String,
        before: Option<i64>,
        failures_only: bool,
    ) -> Self {
        let wake = ctx.clone();
        Self::Loading(runtime.spawn_blocking(move || {
            let page = History::open_read_only(&path)
                .and_then(|history| history.edge_webhook_page(&trigger, before, failures_only));
            wake.request_repaint();
            page
        }))
    }
}

impl App {
    pub(super) fn can_retry_automation(&self) -> bool {
        self.gateway.is_some() && if self.devices.sharing() {
            self.devices.can_start()
        } else {
            self.execution_lock.is_some() && self.job.is_none() && self.pending_save.is_none()
        }
    }

    pub(super) fn act_on_automation(&mut self, ctx: &egui::Context, action: AutomationAction) {
        match action {
            AutomationAction::Open(run) => self.open_saved_run(run.task, run.turn),
            AutomationAction::Retry { run, original, scope } => {
                if !self.can_retry_automation() {
                    return;
                }
                let shared = self.devices.sharing();
                if !shared {
                    if let Err(error) = self.history.require_failed_automation_attempt(&scope, original, run.turn) {
                        self.fail("无法重新运行", error);
                        return;
                    }
                    if self.selected == Some(run.task) {
                        self.select_task(Some(run.task), true);
                    }
                }
                self.open_saved_run(run.task, run.turn);
                if self.selected != Some(run.task) {
                    return;
                }
                if shared {
                    self.control_shared(ctx, run.turn, crate::edge::DesktopAction::RetryAutomation { scope, original });
                } else if let Some(index) = self.turns.iter().position(|record| record.id == run.turn) {
                    self.relaunch_record(ctx, index, false, None);
                }
            }
        }
    }

    pub(super) fn open_webhook_history(&mut self, ctx: &egui::Context, id: &str) {
        let directory = self.root.join("plugins").join(id);
        match webhook::load(&directory) {
            Ok(triggers) => {
                let page = Page::load(
                    &self.runtime,
                    ctx,
                    self.history_path.clone(),
                    triggers[0].name.clone(),
                    None,
                    false,
                );
                self.webhook_history = Some(Dialog {
                    directory,
                    triggers,
                    selected: 0,
                    failures_only: false,
                    page,
                    change: None,
                    error: None,
                    sample: String::new(),
                    preview: None,
                    sample_run: None,
                });
            }
            Err(error) => self.fail("无法读取 Webhook 入口", error),
        }
    }

    pub(super) fn webhook_history_window(&mut self, ctx: &egui::Context) {
        let home = self.devices.local_home();
        let writable = home.is_some() || self.execution_lock.is_some();
        let can_retry = self.can_retry_automation();
        let Some(dialog) = &mut self.webhook_history else {
            return;
        };
        if dialog.sample_run.as_ref().is_some_and(JoinHandle::is_finished) {
            let handle = dialog.sample_run.take().unwrap();
            match self.runtime.block_on(handle).map_err(anyhow::Error::from).and_then(|result| result) {
                Ok((task, turn)) => {
                    self.webhook_history = None;
                    self.open_saved_run(task, turn);
                    return;
                }
                Err(error) => dialog.error = Some(error),
            }
        }
        if dialog
            .change
            .as_ref()
            .is_some_and(|(_, handle)| handle.is_finished())
        {
            let (index, handle) = dialog.change.take().unwrap();
            dialog.apply_change(
                index,
                self.runtime
                    .block_on(handle)
                    .map_err(anyhow::Error::from)
                    .and_then(|result| result),
            );
        }
        if let Page::Loading(request) = &mut dialog.page {
            if request.is_finished() {
                dialog.page = Page::Ready(
                    self.runtime
                        .block_on(request)
                        .map_err(anyhow::Error::from)
                        .and_then(|page| page),
                );
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
        let mut open = true;
        let mut task = None;
        let previous = dialog.selected;
        let previous_filter = dialog.failures_only;
        let mut refresh = false;
        let mut before = None;
        let mut toggle = false;
        egui::Window::new("Webhook 运行记录")
            .open(&mut open)
            .default_width(520.0)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    egui::ComboBox::from_id_salt("webhook-history-trigger")
                        .selected_text(&dialog.triggers[dialog.selected].name)
                        .show_ui(ui, |ui| {
                            for (index, trigger) in dialog.triggers.iter().enumerate() {
                                ui.selectable_value(&mut dialog.selected, index, &trigger.name);
                            }
                        });
                    let trigger = &dialog.triggers[dialog.selected];
                    ui.label(if trigger.enabled {
                        "清单已启用"
                    } else {
                        "清单已暂停"
                    });
                    if trigger.filter_count() > 0 {
                        ui.label(format!("事件筛选 · {} 项", trigger.filter_count()));
                    }
                    if trigger.queue {
                        ui.label("清单允许排队");
                    }
                    toggle = ui
                        .add_enabled(
                            writable && dialog.change.is_none() && dialog.sample_run.is_none(),
                            egui::Button::new(if trigger.enabled {
                                "暂停入口"
                            } else {
                                "恢复入口"
                            }),
                        )
                        .clicked();
                    if dialog.change.is_some() {
                        ui.spinner();
                    }
                    ui.checkbox(&mut dialog.failures_only, "只看失败")
                        .on_hover_text("按事件最近一次尝试的结果筛选");
                    refresh = ui
                        .add_enabled(
                            matches!(dialog.page, Page::Ready(_)),
                            egui::Button::new("刷新"),
                        )
                        .clicked();
                });
                if let Some(error) = &dialog.error {
                    ui.colored_label(ui.visuals().error_fg_color, format!("{error:#}"));
                }
                if previous != dialog.selected || previous_filter != dialog.failures_only {
                    return;
                }
                egui::CollapsingHeader::new("测试筛选条件").show(ui, |ui| {
                    let sample = egui::TextEdit::multiline(&mut dialog.sample)
                        .code_editor()
                        .char_limit(webhook::MAX_EVENT)
                        .desired_width(f32::INFINITY)
                        .desired_rows(3)
                        .hint_text("粘贴事件 JSON，留空表示无消息体");
                    if ui.add(sample).changed() {
                        dialog.preview = None;
                    }
                    if ui.button("检查事件").clicked() {
                        dialog.preview = Some(
                            dialog.triggers[dialog.selected].check_event(dialog.sample.as_bytes()),
                        );
                    }
                    match &dialog.preview {
                        Some(Ok(paths)) if paths.is_empty() => {
                            ui.label("符合清单筛选");
                        }
                        Some(Ok(paths)) => {
                            ui.label(format!("未匹配字段 · {}", paths.join("、")));
                        }
                        Some(Err(error)) => {
                            ui.colored_label(ui.visuals().error_fg_color, error.to_string());
                        }
                        None => {}
                    }
                    if let Some(home) = &home {
                        let trigger = &dialog.triggers[dialog.selected];
                        if ui.add_enabled(
                            trigger.enabled && dialog.change.is_none() && dialog.sample_run.is_none()
                                && matches!(&dialog.preview, Some(Ok(paths)) if paths.is_empty()),
                            egui::Button::new("运行样本"),
                        ).on_hover_text("按当前入口配置执行真实任务，并在历史中标记样本").clicked() {
                            let (home, directory, trigger, sample, wake) = (
                                home.clone(), dialog.directory.clone(), trigger.clone(),
                                dialog.sample.clone(), ctx.clone(),
                            );
                            dialog.error = None;
                            dialog.sample_run = Some(self.runtime.spawn(async move {
                                let result = home.run_webhook_sample(directory, trigger, sample).await;
                                wake.request_repaint();
                                result
                            }));
                        }
                        if dialog.sample_run.is_some() {
                            ui.spinner();
                        }
                    }
                });
                match &dialog.page {
                    Page::Loading(_) => {
                        ui.spinner();
                    }
                    Page::Ready(Err(error)) => {
                        ui.colored_label(ui.visuals().error_fg_color, format!("{error:#}"));
                    }
                    Page::Ready(Ok(page)) if page.runs.is_empty() => {
                        ui.label(if dialog.failures_only {
                            "这个入口没有符合筛选条件的失败事件。"
                        } else {
                            "这个入口还没有运行记录。"
                        });
                    }
                    Page::Ready(Ok(page)) => {
                        egui::ScrollArea::vertical()
                            .max_height((ctx.content_rect().height() - 170.0).clamp(120.0, 440.0))
                            .show(ui, |ui| {
                                task = automation_rows(ui, page, false, can_retry);
                            });
                        if let Some(cursor) = page.next_before
                            && ui.button("更早的记录").clicked()
                        {
                            before = Some(cursor);
                        }
                    }
                }
            });
        if let Some(action) = task {
            self.webhook_history = None;
            self.act_on_automation(ctx, action);
        } else if !open {
            self.webhook_history = None;
        } else {
            if previous != dialog.selected {
                dialog.error = None;
                dialog.preview = None;
            }
            if refresh || before.is_some() || previous != dialog.selected || previous_filter != dialog.failures_only {
                dialog.page = Page::load(
                    &self.runtime,
                    ctx,
                    self.history_path.clone(),
                    dialog.triggers[dialog.selected].name.clone(),
                    before,
                    dialog.failures_only,
                );
            }
            if toggle {
                let index = dialog.selected;
                let trigger = &dialog.triggers[index];
                let previous = trigger.enabled;
                dialog.error = None;
                if let Some(home) = home {
                    let (directory, name, previous, wake) = (
                        dialog.directory.clone(),
                        trigger.name.clone(),
                        previous,
                        ctx.clone(),
                    );
                    dialog.change = Some((
                        index,
                        self.runtime.spawn(async move {
                            let result = home.set_webhook_enabled(directory, name, previous).await;
                            wake.request_repaint();
                            result
                        }),
                    ));
                } else {
                    let result = webhook::set_enabled(&dialog.directory, &trigger.name, previous, |_, _| Ok(()));
                    dialog.apply_change(index, result);
                }
            }
        }
    }
}

pub(super) fn automation_rows(
    ui: &mut egui::Ui,
    page: &AutomationPage,
    show_filename: bool,
    can_retry: bool,
) -> Option<AutomationAction> {
    let zone = jiff::tz::TimeZone::system();
    let mut target = None;
    for run in &page.runs {
        ui.push_id(run.turn, |ui| {
            ui.horizontal_wrapped(|ui| {
                let label = if show_filename { run.attachment_name.as_deref().unwrap_or(&run.title) } else { &run.title };
                if ui.link(label).on_hover_text(&run.run_id).clicked() {
                    target = Some(AutomationAction::Open(RunLink { task: run.task, turn: run.turn }));
                }
                ui.label(status_label(&run.status));
                if run.sample {
                    ui.label("样本");
                }
                let date = run.accepted_at.and_then(|seconds| jiff::Timestamp::from_second(seconds).ok());
                ui.label(date.map_or_else(
                    || "无接收时间".into(),
                    |time| time.to_zoned(zone.clone()).strftime("%Y-%m-%d %H:%M:%S").to_string(),
                ));
                if let Some(retry) = &run.latest_retry {
                    let status = status_label(&retry.status);
                    let link = ui.link(format!("最近重试 · {status}"));
                    link.widget_info(|| egui::WidgetInfo::labeled(
                        egui::WidgetType::Link, link.enabled(), format!("打开「{label}」的最近重试（{status}）"),
                    ));
                    if link.clicked() {
                        target = Some(AutomationAction::Open(RunLink { task: run.task, turn: retry.turn }));
                    }
                }
                if let Some(turn) = run.failed_attempt() {
                    let button = ui.add_enabled(can_retry, egui::Button::new("重新运行"));
                    button.widget_info(|| egui::WidgetInfo::labeled(
                        egui::WidgetType::Button, button.enabled(), format!("重新运行「{label}」"),
                    ));
                    if button.clicked() {
                        target = Some(AutomationAction::Retry {
                            run: RunLink { task: run.task, turn },
                            original: run.turn,
                            scope: page.scope.clone(),
                        });
                    }
                }
            });
        });
    }
    target
}

pub(super) fn status_label(status: &RunStatus) -> &'static str {
    match status {
        RunStatus::Running => "上次保存时运行中",
        RunStatus::Queued => "排队中",
        RunStatus::Complete => "已完成",
        RunStatus::Stopped => "已停止",
        RunStatus::WaitingInput => "等用户补充",
        RunStatus::Failed(_) => "失败",
    }
}

impl Dialog {
    fn apply_change(&mut self, index: usize, result: Result<()>) {
        match result {
            Ok(()) => self.triggers[index].enabled = !self.triggers[index].enabled,
            Err(error) => self.error = Some(error),
        }
    }
}
