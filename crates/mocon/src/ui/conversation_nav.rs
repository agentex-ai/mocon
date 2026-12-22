use super::{App, Draft, Page, heading};
use crate::{
    run::{ReplyVersion, Run, RunOptions, RunStatus},
    store::{History, Record},
};
use anyhow::{Context, Result, ensure};
use eframe::egui::{self, Align, Color32, Frame, Id, Layout, RichText};
use std::{thread, time::Duration};

pub(super) struct Dialog {
    opener: Option<Id>,
    query: String,
    focus_search: bool,
    matches: Option<Vec<usize>>,
    turn_count: usize,
}

pub(super) struct Branch {
    source: i64,
    worker: thread::JoinHandle<Result<(i64, Draft)>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ReplyAction {
    Regenerate,
    Select,
}

impl App {
    pub(super) fn reply_version_controls(&self, record: &Record) -> (bool, bool, bool) {
        if !self.conversation_navigation
            || !record.turn.available_in_history()
            || record.turn.reply.trim().is_empty()
        {
            return (false, false, false);
        }
        let original = record.turn.reply_original(record.id);
        let Some(latest) = self
            .turns
            .last()
            .filter(|latest| latest.turn.reply_original(latest.id) == original)
        else {
            return (false, false, false);
        };
        let Some(source) = self.turns.iter().find(|source| source.id == original) else {
            return (false, false, false);
        };
        let writable = self.execution_lock.is_some() || self.devices.can_control();
        let can_start =
            self.devices.can_start() || self.execution_lock.is_some() && self.job.is_none();
        let regenerate = writable
            && can_start
            && self.pending_save.is_none()
            && self
                .gateway
                .as_ref()
                .is_some_and(|gateway| source.turn.can_regenerate(&self.workflows, gateway));
        let selected = source.turn.selected_reply(original) == record.id;
        (
            regenerate,
            writable && !selected,
            selected && latest.id != original,
        )
    }

    pub(super) fn change_reply_version(
        &mut self,
        ctx: &egui::Context,
        index: usize,
        action: ReplyAction,
    ) {
        let (Some(task), Some(record)) = (self.selected, self.turns.get(index)) else {
            return;
        };
        let (regenerate, adopt, _) = self.reply_version_controls(record);
        if (action == ReplyAction::Regenerate && !regenerate)
            || (action == ReplyAction::Select && !adopt)
        {
            return;
        }
        if self.devices.sharing() {
            let desktop_action = match action {
                ReplyAction::Regenerate => crate::edge::DesktopAction::Regenerate,
                ReplyAction::Select => crate::edge::DesktopAction::SelectReply,
            };
            self.control_shared(ctx, record.id, desktop_action);
            return;
        }
        let selected = record.id;
        let previous = self
            .history
            .latest_reply_original(task, record)
            .map(|previous| previous.map(|(original, _)| original.into_owned()));
        let result = (|| -> Result<()> {
            let mut original = previous?.context("只能操作最近一轮提问的答复版本")?;
            if action == ReplyAction::Select {
                original.turn.reply_version =
                    (original.id != selected).then_some(ReplyVersion::Selected(selected));
                self.history.save(&original)?;
                self.sync_turn(&original);
                return Ok(());
            }
            let gateway = self.gateway.as_ref().context("请先配置模型路由")?;
            ensure!(
                original.turn.can_regenerate(&self.workflows, gateway),
                "这轮答复无法重新回答"
            );
            let run = Run::from_record(
                gateway,
                &self.workflows,
                &self.history,
                self.history_path.clone(),
                &original,
                &self.turns,
            )?;
            self.launch_run(
                ctx,
                run,
                None,
                RunOptions {
                    alternative_of: Some(original.id),
                    ..Default::default()
                },
                false,
            )
        })();
        if let Err(error) = result {
            self.fail("无法更新答复版本", error);
        }
    }

    pub(super) fn can_edit_history_prompt(&self, status: &RunStatus) -> bool {
        self.conversation_navigation
            && self.selected.is_some()
            && self.execution_lock.is_some()
            && self.history_branch.is_none()
            && self.job.is_none()
            && self.pending_save.is_none()
            && self.restore.is_none()
            && !self.restored
            && (!self.devices.sharing() || self.devices.can_control())
            && matches!(
                status,
                RunStatus::Complete | RunStatus::Stopped | RunStatus::Failed(_)
            )
    }

    pub(super) fn edit_history_prompt(&mut self, ctx: &egui::Context, index: usize) {
        let (Some(source), Some(record)) = (self.selected, self.turns.get(index)) else {
            return;
        };
        if !self.can_edit_history_prompt(&record.turn.status) {
            return;
        }
        let path = self.history_path.clone();
        let host = self.devices.branch_host();
        let runtime = self.runtime.handle().clone();
        let before = record.id;
        let repaint = ctx.clone();
        match thread::Builder::new()
            .name("mocon-task-branch".into())
            .spawn(move || {
                let result = (|| {
                    let (task, selected, attachments) = if let Some(host) = host {
                        runtime.block_on(host.branch_before(source, before))?
                    } else {
                        History::open(&path)?.branch_before(source, before)?
                    };
                    Ok((
                        task,
                        Draft {
                            text: selected.turn.prompt,
                            generic: selected.turn.workflow_id.is_none(),
                            workflow: selected.turn.workflow_id,
                            attachments,
                            ..Draft::default()
                        },
                    ))
                })();
                repaint.request_repaint();
                result
            }) {
            Ok(worker) => {
                self.history_branch = Some(Branch { source, worker });
                self.notice = Some(("正在准备新任务…".into(), false));
                ctx.request_repaint_after(Duration::from_millis(80));
            }
            Err(error) => self.fail("无法创建新任务", error),
        }
    }

    pub(super) fn poll_history_branch(&mut self, ctx: &egui::Context) {
        let Some(branch) = &self.history_branch else {
            return;
        };
        if !branch.worker.is_finished() {
            ctx.request_repaint_after(Duration::from_millis(80));
            return;
        }
        let Branch { source, worker } = self.history_branch.take().unwrap();
        match worker.join() {
            Ok(Ok((task, draft))) => {
                self.drafts.insert(Some(task), draft);
                self.refresh_tasks();
                if self.page == Page::Task && self.selected == Some(source) {
                    self.select(Some(task));
                    self.notice = Some(("已创建新任务，可以编辑提问并发送。".into(), false));
                } else {
                    self.notice = Some(("已创建新任务，可以从历史打开。".into(), false));
                }
            }
            Ok(Err(error)) => self.fail("无法创建新任务", error),
            Err(_) => self.fail("无法创建新任务", "后台线程已退出"),
        }
    }

    pub(super) fn can_open_conversation_nav(&self) -> bool {
        self.conversation_navigation
            && self.page == Page::Task
            && self.selected.is_some()
            && self.turns.len() > 1
    }

    pub(super) fn open_conversation_nav(&mut self, ctx: &egui::Context, opener: Option<Id>) {
        self.conversation_nav = Some(Dialog {
            opener: opener.or_else(|| ctx.memory(egui::Memory::focused)),
            query: String::new(),
            focus_search: true,
            matches: None,
            turn_count: self.turns.len(),
        });
    }

    pub(super) fn show_conversation_nav(&mut self, ctx: &egui::Context) {
        if !self.can_open_conversation_nav() {
            self.conversation_nav = None;
            return;
        }
        let Some(nav) = self.conversation_nav.as_mut() else {
            return;
        };
        let mut target = None;
        let viewport = ctx.content_rect();
        let modal_id = Id::new("conversation-navigation");
        let dialog = egui::Modal::new(modal_id)
            .area(egui::Modal::default_area(modal_id).anchor(
                egui::Align2::CENTER_TOP,
                egui::vec2(0.0, viewport.height() * 0.14),
            ))
            .backdrop_color(Color32::from_black_alpha(88))
            .frame(Frame::new().fill(crate::ui::theme::paper()).corner_radius(14).inner_margin(20))
            .show(ctx, |ui| {
                let width = (viewport.width() - 60.0).clamp(120.0, 460.0);
                ui.set_width(width);
                ui.horizontal(|ui| {
                    ui.label(heading("会话导航", 20.0));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if super::icon_button(ui, super::Icon::Close, "关闭会话导航", true, None)
                            .clicked()
                        {
                            ui.close();
                        }
                    });
                });
                let label = ui.label("筛选提问");
                let edit = ui
                    .add(
                        egui::TextEdit::singleline(&mut nav.query)
                            .desired_width(f32::INFINITY)
                            .char_limit(128),
                    )
                    .labelled_by(label.id);
                if std::mem::take(&mut nav.focus_search) {
                    edit.request_focus();
                }

                if edit.changed() || nav.turn_count != self.turns.len() {
                    nav.turn_count = self.turns.len();
                    let query = nav.query.trim().to_lowercase();
                    nav.matches = (!query.is_empty()).then(|| {
                        self.turns
                            .iter()
                            .enumerate()
                            .filter(|(_, record)| {
                                record.turn.prompt.to_lowercase().contains(&query)
                            })
                            .map(|(index, _)| index)
                            .collect()
                    });
                }
                let count = nav.matches.as_ref().map_or(self.turns.len(), Vec::len);
                let record_index = |row| nav.matches.as_ref().map_or(row, |matches| matches[row]);
                if count != 0
                    && (edit.has_focus() || edit.lost_focus())
                    && ui.input_mut(|input| {
                        input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                    })
                {
                    target = Some(self.turns[record_index(0)].id);
                }

                ui.add_space(5.0);
                let height = (viewport.height() * 0.5).clamp(120.0, 320.0);
                let mut list = egui::ScrollArea::vertical()
                    .id_salt("conversation-navigation-turns")
                    .max_height(height)
                    .auto_shrink([false, true]);
                if edit.changed() {
                    list = list.vertical_scroll_offset(0.0);
                }
                list.show_rows(ui, 32.0, count.max(1), |ui, visible| {
                    if count == 0 {
                        ui.label(RichText::new("没有匹配的提问").color(crate::ui::theme::muted()));
                        return;
                    }
                    for row in visible {
                        let index = record_index(row);
                        let record = &self.turns[index];
                        let prompt = record
                            .turn
                            .prompt
                            .split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" ");
                        let preview: String = prompt.chars().take(160).collect();
                        let caption = format!("第 {} 轮  {}", index + 1, preview);
                        if ui
                            .add(
                                egui::Button::new(&caption)
                                    .min_size(egui::vec2(ui.available_width(), 32.0))
                                    .truncate()
                                    .frame_when_inactive(false),
                            )
                            .on_hover_text(caption.trim_end())
                            .clicked()
                        {
                            target = Some(record.id);
                        }
                    }
                });
            });

        if target.is_some() || dialog.should_close() {
            if let Some(opener) = nav.opener {
                ctx.memory_mut(|memory| memory.request_focus(opener));
            }
            self.conversation_nav = None;
            if let Some(target) = target {
                self.scroll_to_record = Some(target);
                self.scroll_to_last = false;
                ctx.request_repaint();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::{Attachment, Turn};
    use anyhow::{Context, Result};
    use std::fs;

    #[test]
    fn conversation_navigation_filters_virtual_rows_and_jumps_with_enter() -> Result<()> {
        let root = tempfile::tempdir()?;
        let mut app = App::open(root.path().into())?;
        let mut turn: Turn = serde_json::from_value(serde_json::json!({
            "prompt": "Question 1", "model": "local", "attachments": [],
            "reply": "Saved answer", "activities": [], "artifacts": [], "status": "Complete"
        }))?;
        let (task, _) = app.history.begin(None, turn.clone(), &[])?;
        for index in 2..=80 {
            turn.prompt = if index == 77 {
                "Exact needle in an older question".into()
            } else {
                format!("Question {index}")
            };
            app.history.begin(Some(task), turn.clone(), &[])?;
        }
        app.select(Some(task));
        app.scroll_to_last = false;
        assert!(!app.can_open_conversation_nav());
        let plugin = root.path().join("plugins/conversation-navigation");
        fs::create_dir_all(&plugin)?;
        fs::write(
            plugin.join("conversation-navigation.toml"),
            include_str!(
                "../../../../examples/conversation-navigation/conversation-navigation.toml"
            ),
        )?;
        app.reload_plugins();
        assert!(app.can_open_conversation_nav());
        let target = app.turns[76].id;

        let ctx = egui::Context::default();
        super::super::install_style(&ctx, super::super::load_fonts());
        ctx.enable_accesskit();
        let frame = |app: &mut App, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(900.0, 620.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.thread(ui));
                    app.show_conversation_nav(ctx);
                },
            )
            .platform_output
            .accesskit_update
            .context("未生成无障碍树")
            .map(|update| update.nodes)
        };
        app.open_conversation_nav(&ctx, None);
        frame(&mut app, Vec::new())?;
        let nodes = frame(&mut app, Vec::new())?;
        assert!(
            nodes
                .iter()
                .any(|(_, node)| node.label() == Some("第 1 轮  Question 1"))
        );
        assert!(
            nodes
                .iter()
                .all(|(_, node)| node.label() != Some("第 80 轮  Question 80"))
        );
        let nodes = frame(&mut app, vec![egui::Event::Text("EXACT NEEDLE".into())])?;
        assert!(
            nodes.iter().any(
                |(_, node)| node.label() == Some("第 77 轮  Exact needle in an older question")
            )
        );
        assert!(
            nodes
                .iter()
                .all(|(_, node)| node.label() != Some("第 1 轮  Question 1"))
        );

        frame(
            &mut app,
            vec![egui::Event::Key {
                key: egui::Key::Enter,
                physical_key: Some(egui::Key::Enter),
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        )?;
        assert!(app.conversation_nav.is_none());
        assert_eq!(app.scroll_to_record, Some(target));
        // egui registers the jump, applies its offset, then lays out the new viewport.
        frame(&mut app, Vec::new())?;
        frame(&mut app, Vec::new())?;
        assert!(frame(&mut app, Vec::new())?.iter().any(|(_, node)| {
            node.value() == Some("Exact needle in an older question")
                && node
                    .bounds()
                    .is_some_and(|bounds| bounds.y0 >= 0.0 && bounds.y1 <= 620.0)
        }));
        Ok(())
    }

    #[test]
    fn editing_history_prompt_keeps_original_and_prepares_separate_draft() -> Result<()> {
        let root = tempfile::tempdir()?;
        let plugin = root.path().join("plugins/conversation-navigation");
        fs::create_dir_all(&plugin)?;
        fs::write(
            plugin.join("conversation-navigation.toml"),
            include_str!(
                "../../../../examples/conversation-navigation/conversation-navigation.toml"
            ),
        )?;
        let mut app = App::open(root.path().into())?;
        let note = Attachment::from_bytes("约定.txt".into(), "统一使用 kPa".as_bytes().to_vec())?;
        let mut turn: Turn = serde_json::from_value(serde_json::json!({
            "prompt":"记录约定", "model":"local", "attachments":["约定.txt"],
            "reply":"统一使用 kPa", "activities":[], "status":"Complete",
            "artifacts":[{"name":"约定.md","content":"统一使用 kPa"}]
        }))?;
        let (source, first) = app.history.begin(None, turn.clone(), &[note])?;
        turn.prompt = "再次确认".into();
        turn.reply = format!("[原约定](mocon-conversation:{}/reply/1)", first.id);
        turn.attachments.clear();
        turn.artifacts.clear();
        app.history.begin(Some(source), turn.clone(), &[])?;
        turn.status = RunStatus::Failed("网络中断".into());
        app.history.begin(Some(source), turn.clone(), &[])?;
        turn.status = RunStatus::Complete;
        turn.prompt = "检查本轮材料".into();
        turn.reply = "旧回答".into();
        turn.attachments.push("本轮.txt".into());
        let selected_file =
            Attachment::from_bytes("本轮.txt".into(), "实测 17.5 kPa".as_bytes().to_vec())?;
        let (_, selected) = app
            .history
            .begin(Some(source), turn.clone(), &[selected_file])?;
        turn.prompt = "后来才追加的要求".into();
        turn.attachments.clear();
        app.history.begin(Some(source), turn.clone(), &[])?;
        let (other, _) = app.history.begin(None, turn, &[])?;
        assert!(app.history.branch_before(other, selected.id).is_err());

        app.select(Some(source));
        app.draft.text = "原会话中的未发送草稿".into();
        let ctx = egui::Context::default();
        app.edit_history_prompt(&ctx, 3);
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while app.history_branch.is_some() {
            anyhow::ensure!(std::time::Instant::now() < deadline, "后台准备新任务超时");
            app.poll_history_branch(&ctx);
            thread::sleep(Duration::from_millis(10));
        }

        let branch = app.selected.context("没有打开新任务")?;
        assert_ne!(branch, source);
        assert_eq!(app.draft.text, "检查本轮材料");
        assert_eq!(app.draft.attachments[0].text(), Some("实测 17.5 kPa"));
        let copied = app.history.turns(branch)?;
        assert_eq!(copied.len(), 2);
        assert_eq!(copied[0].turn.artifacts[0].content, "统一使用 kPa");
        assert_eq!(
            app.history.attachment(&copied[0], 0)?.text(),
            Some("统一使用 kPa")
        );
        assert_eq!(
            copied[1].turn.reply,
            format!("[原约定](mocon-conversation:{}/reply/1)", copied[0].id)
        );
        assert_ne!(copied[0].id, first.id);
        assert_eq!(app.history.turns(source)?.len(), 5);
        assert_eq!(app.history.turn(selected.id)?.turn.reply, "旧回答");
        app.select(Some(source));
        assert_eq!(app.draft.text, "原会话中的未发送草稿");
        Ok(())
    }
}
