use super::{App, egui};
use crate::edge::WorkflowInboxReport as Report;
use crate::store::AutomationPage;
use anyhow::Result;
use std::time::Duration;
use tokio::task::JoinHandle;

pub(super) struct Dialog {
    id: String,
    state: State,
}

enum State {
    Loading(JoinHandle<Result<(Report, AutomationPage)>>),
    Ready(Result<(Report, AutomationPage)>),
}

impl App {
    pub(super) fn open_workflow_inbox_report(
        &mut self,
        ctx: &egui::Context,
        id: String,
        before: Option<i64>,
    ) {
        if let Some(home) = self.devices.local_home() {
            let requested = id.clone();
            let wake = ctx.clone();
            let request = self.runtime.spawn(async move {
                let result = home.workflow_inbox_report(requested, before).await;
                wake.request_repaint();
                result
            });
            self.workflow_inbox_report = Some(Dialog {
                id,
                state: State::Loading(request),
            });
        }
    }

    pub(super) fn workflow_inbox_report_window(&mut self, ctx: &egui::Context) {
        let can_retry = self.can_retry_automation();
        let Some(dialog) = &mut self.workflow_inbox_report else {
            return;
        };
        let hosted = self.devices.local_home().is_some();
        if let State::Loading(request) = &mut dialog.state {
            if request.is_finished() {
                dialog.state = State::Ready(
                    self.runtime
                        .block_on(request)
                        .map_err(anyhow::Error::from)
                        .and_then(|result| result),
                );
            } else {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
        let mut open = true;
        let mut refresh = false;
        let mut before = None;
        let mut target = None;
        egui::Window::new("收件箱导入状态")
            .open(&mut open)
            .default_width(450.0)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(&dialog.id);
                    refresh = ui
                        .add_enabled(
                            hosted && matches!(dialog.state, State::Ready(_)),
                            egui::Button::new("刷新"),
                        )
                        .clicked();
                });
                if !hosted {
                    ui.label("本机共享已关闭。");
                    return;
                }
                match &dialog.state {
                    State::Loading(_) => {
                        ui.spinner();
                    }
                    State::Ready(Err(error)) => {
                        ui.colored_label(ui.visuals().error_fg_color, error.to_string());
                    }
                    State::Ready(Ok((report, page))) => {
                        egui::ScrollArea::vertical()
                            .max_height((ctx.content_rect().height() - 170.0).clamp(120.0, 440.0))
                            .show(ui, |ui| {
                                scan_status(ui, report);
                                ui.separator();
                                ui.strong("导入历史");
                                if page.runs.is_empty() {
                                    ui.label("没有已受理的来件。");
                                } else {
                                    target = super::webhook_history::automation_rows(ui, page, true, can_retry);
                                }
                            });
                        if let Some(cursor) = page.next_before
                            && ui.button("更早的记录").clicked()
                        {
                            before = Some(cursor);
                        }
                    }
                }
            });
        if let Some(action) = target {
            self.workflow_inbox_report = None;
            self.act_on_automation(ctx, action);
        } else if !open {
            self.workflow_inbox_report = None;
        } else if refresh || before.is_some() {
            let id = dialog.id.clone();
            self.open_workflow_inbox_report(ctx, id, before);
        }
    }
}

fn scan_status(ui: &mut egui::Ui, report: &Report) {
    match report {
        Report::Scanning => {
            ui.label("正在等待首次扫描，稍后可刷新。");
        }
        Report::Unavailable => {
            ui.label("无法扫描收件目录。请检查目录是否存在，以及家庭节点是否有读取权限。");
        }
        Report::Ready { waiting, imported, failed, failures } => {
            ui.label(format!("等待导入 {waiting} · 已交给执行器 {imported} · 导入失败 {failed}"));
            for failure in failures {
                ui.separator();
                ui.strong(&failure.name);
                ui.label(&failure.reason);
                ui.label(if failure.retrying {
                    "家庭节点会自动重试"
                } else {
                    "修正或替换文件后会再次检查"
                });
            }
            if *failed > failures.len() {
                ui.label(format!("另有 {} 个失败文件，请查看服务日志。", failed - failures.len()));
            }
        }
    }
}
