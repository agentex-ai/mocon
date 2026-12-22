use super::{card, heading, primary};
use crate::plugins::system_calendar::{self, Outcome, Request};
use eframe::egui::{Context, RichText, ScrollArea, TextEdit, Ui};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::{runtime::Runtime, task::JoinHandle};

struct Work {
    handle: JoinHandle<anyhow::Result<Outcome>>,
    cancel: Arc<AtomicBool>,
    creating: bool,
}

pub(super) struct State {
    pub(super) enabled: bool,
    day: String,
    draft: String,
    outcome: Option<anyhow::Result<Outcome>>,
    work: Option<Work>,
}

impl State {
    pub(super) fn new(enabled: bool) -> Self {
        Self {
            enabled,
            day: "今天".into(),
            draft: String::new(),
            outcome: None,
            work: None,
        }
    }

    pub(super) fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            if let Some(work) = &self.work {
                work.cancel.store(true, Ordering::Release);
            }
            self.day = "今天".into();
            self.draft.clear();
            self.outcome = None;
        }
    }

    pub(super) fn poll(&mut self, ctx: &Context, runtime: &Runtime) {
        let Some(work) = &self.work else { return };
        if !work.handle.is_finished() {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        let Work {
            handle,
            cancel,
            creating,
        } = self.work.take().unwrap();
        let result = runtime
            .block_on(handle)
            .map_err(anyhow::Error::from)
            .and_then(|value| value);
        if self.enabled && !cancel.load(Ordering::Acquire) {
            if creating && result.is_ok() {
                self.draft.clear();
            }
            self.outcome = Some(result);
        }
    }

    fn start(&mut self, ui: &Ui, runtime: &Runtime, request: Request) {
        let creating = matches!(&request, Request::Create(_));
        let cancel = Arc::new(AtomicBool::new(false));
        let running = Arc::clone(&cancel);
        self.outcome = None;
        self.work = Some(Work {
            handle: runtime.spawn_blocking(move || system_calendar::execute(request, &running)),
            cancel,
            creating,
        });
        ui.ctx().request_repaint();
    }

    pub(super) fn show(&mut self, ui: &mut Ui, runtime: &Runtime) {
        ScrollArea::vertical().show(ui, |ui| {
            ui.label(heading("系统日历", 24.0));
            ui.add_space(12.0);
            card(ui, |ui| {
                ui.add_enabled_ui(self.work.is_none(), |ui| {
                    let date = ui.label(heading("查询日期", 15.0));
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            TextEdit::singleline(&mut self.day)
                                .hint_text("今天、明天、本周、下周或 YYYY-MM-DD")
                                .desired_width(235.0)
                                .char_limit(16),
                        )
                        .labelled_by(date.id);
                        if ui
                            .add_enabled(!self.day.trim().is_empty(), primary("查看日程", 96.0))
                            .clicked()
                        {
                            self.start(ui, runtime, Request::Query(self.day.clone()));
                        }
                    });
                });
            });
            ui.add_space(8.0);
            card(ui, |ui| {
                ui.add_enabled_ui(self.work.is_none(), |ui| {
                    let label = ui.label(heading("登记到默认日历", 15.0));
                    ui.add(
                        TextEdit::multiline(&mut self.draft)
                            .hint_text("安排日程：明天下午3点，持续45分钟，项目评审")
                            .desired_width(f32::INFINITY)
                            .desired_rows(2)
                            .char_limit(1024),
                    )
                    .labelled_by(label.id);
                    if ui
                        .add_enabled(!self.draft.trim().is_empty(), primary("登记日程", 96.0))
                        .clicked()
                    {
                        self.start(ui, runtime, Request::Create(self.draft.clone()));
                    }
                });
            });
            ui.add_space(8.0);
            if let Some(work) = &self.work {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(if work.creating {
                        "正在等待系统日历登记"
                    } else {
                        "正在等待系统日历查询"
                    });
                });
            }
            match &self.outcome {
                Some(Ok(outcome)) => card(ui, |ui| {
                    ui.label(heading(&outcome.heading, 15.0));
                    for (title, details) in &outcome.events {
                        ui.separator();
                        ui.label(title);
                        ui.label(RichText::new(details).color(crate::ui::theme::muted()));
                    }
                }),
                Some(Err(error)) => {
                    ui.label(RichText::new(format!("{error:#}")).color(crate::ui::theme::red()));
                }
                None => {}
            }
        });
    }
}
