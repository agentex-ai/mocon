use super::{card, heading, primary, quiet_action};
use crate::plugins::system_contacts::{self, Contact, Draft, Outcome, Request};
use eframe::egui::{CollapsingHeader, Context, RichText, ScrollArea, TextEdit, Ui};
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
}

#[derive(Default)]
pub(super) struct State {
    pub(super) enabled: bool,
    query: String,
    draft: Draft,
    result: Option<anyhow::Result<Outcome>>,
    work: Option<Work>,
}

impl State {
    pub(super) fn new(enabled: bool) -> Self {
        Self {
            enabled,
            ..Self::default()
        }
    }

    pub(super) fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            if let Some(work) = &self.work {
                work.cancel.store(true, Ordering::Release);
            }
            self.query.clear();
            self.draft = Draft::default();
            self.result = None;
        }
    }

    pub(super) fn poll(&mut self, ctx: &Context, runtime: &Runtime) {
        let Some(work) = &self.work else { return };
        if !work.handle.is_finished() {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        let work = self.work.take().unwrap();
        let result = runtime
            .block_on(work.handle)
            .map_err(anyhow::Error::from)
            .and_then(|result| result);
        if self.enabled && !work.cancel.load(Ordering::Acquire) {
            if matches!(result, Ok(Outcome::Created)) {
                self.draft = Draft::default();
            }
            self.result = Some(result);
        }
    }

    fn start(&mut self, ui: &Ui, runtime: &Runtime, request: Request) {
        let cancel = Arc::new(AtomicBool::new(false));
        let running = cancel.clone();
        self.result = None;
        self.work = Some(Work {
            handle: runtime.spawn_blocking(move || system_contacts::execute(request, &running)),
            cancel,
        });
        ui.ctx().request_repaint();
    }

    pub(super) fn show(&mut self, ui: &mut Ui, runtime: &Runtime) {
        ScrollArea::vertical().show(ui, |ui| {
            card(ui, |ui| {
                ui.add_enabled_ui(self.work.is_none(), |ui| {
                    let label = ui.label(heading("姓名、邮箱或电话", 15.0));
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            TextEdit::singleline(&mut self.query)
                                .desired_width(254.0)
                                .char_limit(120),
                        )
                        .labelled_by(label.id);
                        if ui
                            .add_enabled(!self.query.trim().is_empty(), primary("搜索", 64.0))
                            .clicked()
                        {
                            self.start(ui, runtime, Request::Search(self.query.clone()));
                        }
                    });
                });
            });
            ui.add_space(8.0);
            if self.work.is_some() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("正在等待系统通讯录");
                });
            }
            match &self.result {
                Some(Ok(Outcome::Found { contacts, .. })) if contacts.is_empty() => {
                    ui.label("没有找到联系人。可试试姓名或完整电话号码。");
                }
                Some(Ok(Outcome::Found { contacts, more })) => card(ui, |ui| {
                    for (index, contact) in contacts.iter().enumerate() {
                        contact_row(ui, index, contact);
                    }
                    if *more {
                        ui.label(RichText::new("仅显示前 50 条，请缩小搜索范围。").color(crate::ui::theme::muted()));
                    }
                }),
                Some(Ok(Outcome::Created)) => {
                    ui.label("已添加到系统通讯录。");
                }
                Some(Err(error)) => {
                    ui.label(RichText::new(format!("{error:#}")).color(crate::ui::theme::red()));
                }
                None => {}
            }
            ui.add_space(8.0);
            card(ui, |ui| {
                CollapsingHeader::new("新建联系人").show(ui, |ui| {
                    ui.add_enabled_ui(self.work.is_none(), |ui| {
                        for (label, value) in [
                            ("姓", &mut self.draft.family),
                            ("名", &mut self.draft.given),
                            ("电话", &mut self.draft.phone),
                            ("邮箱", &mut self.draft.email),
                        ] {
                            ui.horizontal_wrapped(|ui| {
                                let label = ui.label(label);
                                ui.add(
                                    TextEdit::singleline(value)
                                        .desired_width(218.0)
                                        .char_limit(120),
                                )
                                .labelled_by(label.id);
                            });
                        }
                        let ready = !self.draft.given.trim().is_empty()
                            || !self.draft.family.trim().is_empty();
                        if ui
                            .add_enabled(ready, primary("添加联系人", 102.0))
                            .clicked()
                        {
                            self.start(ui, runtime, Request::Create(self.draft.clone()));
                        }
                    });
                });
            });
        });
    }
}

fn contact_row(ui: &mut Ui, index: usize, contact: &Contact) {
    let title = if !contact.name.is_empty() {
        &contact.name
    } else if !contact.organization.is_empty() {
        &contact.organization
    } else {
        "未命名联系人"
    };
    CollapsingHeader::new(title).id_salt(index).show(ui, |ui| {
        if !contact.organization.is_empty() && contact.organization != title {
            ui.label(RichText::new(&contact.organization).color(crate::ui::theme::muted()));
        }
        for (label, values) in [("电话", &contact.phones), ("邮箱", &contact.emails)] {
            for value in values {
                ui.horizontal_wrapped(|ui| {
                    ui.label(value);
                    if quiet_action(ui, &format!("复制{label}")).clicked() {
                        ui.ctx().copy_text(value.clone());
                    }
                });
            }
        }
        if contact.phones.is_empty() && contact.emails.is_empty() {
            ui.label(RichText::new("此联系人未填写电话或邮箱。").color(crate::ui::theme::muted()));
        }
    });
}
