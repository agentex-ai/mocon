use super::{
    Align,
    App,
    Color32,
    Frame,
    Layout,
    Recovered,
    Task,
    egui,
    heading,
    primary,
};
use crate::{
    plugins::history_backup,
    store::{History, HistoryBackup, RestoreSummary},
};
use anyhow::{Context, Result, ensure};
use std::{
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

pub(super) fn previous_restore_button(
    ui: &mut egui::Ui,
    root: &Path,
    ready: bool,
) -> Option<PathBuf> {
    let point = History::restore_point(root).ok().flatten()?;
    ui.add_enabled(ready, egui::Button::new(point.label()))
        .on_hover_text(point.path().display().to_string())
        .clicked()
        .then(|| point.path().to_owned())
}

pub(super) enum Picker {
    Loading(thread::JoinHandle<Result<(HistoryBackup, Vec<Task>)>>),
    Ready {
        backup: HistoryBackup,
        tasks: Vec<Task>,
        selected: Option<i64>,
    },
}

type CheckedRestore = Result<(HistoryBackup, RestoreSummary)>;

pub(super) struct RestorePreview {
    source: PathBuf,
    loading: Option<thread::JoinHandle<CheckedRestore>>,
    checked: Option<CheckedRestore>,
}

impl RestorePreview {
    pub(super) fn open(source: PathBuf, ctx: &egui::Context) -> Result<Self> {
        let ctx = ctx.clone();
        let path = source.clone();
        let loading = thread::Builder::new()
            .spawn(move || {
                let checked = HistoryBackup::open(&path).and_then(|backup| {
                    let summary = backup.preview_restore()?;
                    Ok((backup, summary))
                });
                ctx.request_repaint();
                checked
            })
            .context("无法启动备份校验")?;
        Ok(Self {
            source,
            loading: Some(loading),
            checked: None,
        })
    }

    pub(super) fn show(
        slot: &mut Option<Self>,
        ctx: &egui::Context,
        writable: bool,
    ) -> Option<HistoryBackup> {
        let preview = slot.as_mut()?;
        if preview
            .loading
            .as_ref()
            .is_some_and(|job| job.is_finished())
        {
            let job = preview.loading.take().expect("finished backup check");
            preview.checked = Some(
                job.join()
                    .unwrap_or_else(|_| Err(anyhow::anyhow!("备份校验意外结束"))),
            );
        }
        if preview.loading.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        let modal = egui::Modal::new(egui::Id::new("history-restore-preview"));
        let opened = ctx.memory(|memory| memory.top_modal_layer() != Some(modal.area.layer()));
        let dialog = modal
            .backdrop_color(Color32::from_black_alpha(88))
            .frame(Frame::new().fill(crate::ui::theme::paper()).corner_radius(14).inner_margin(20))
            .show(ctx, |ui| {
                ui.set_width((ctx.content_rect().width() - 60.0).clamp(220.0, 440.0));
                ui.label(heading("恢复历史预览", 20.0));
                ui.label(preview.source.display().to_string());
                let confirmable = match &preview.checked {
                    Some(Ok((_, report))) => {
                        ui.strong(format!(
                            "{} 项任务 · {} 条运行记录",
                            report.tasks, report.runs
                        ));
                        if report.schedules_to_pause > 0 {
                            ui.label(format!("{} 项计划将暂停", report.schedules_to_pause));
                        }
                        if report.queued_runs_to_stop > 0 {
                            ui.label(format!("{} 条排队运行将停止", report.queued_runs_to_stop));
                        }
                        if report.device_links_to_clear > 0 {
                            ui.label(format!(
                                "备份中的 {} 个设备配对将清除",
                                report.device_links_to_clear
                            ));
                        }
                        ui.label(
                            "当前历史文件会保留。重开 Mocon 后使用恢复副本，共享设备需要重新配对。",
                        );
                        writable
                    }
                    Some(Err(error)) => {
                        ui.colored_label(crate::ui::theme::red(), format!("备份校验失败 · {error:#}"));
                        false
                    }
                    None => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("正在校验备份");
                        });
                        false
                    }
                };
                ui.add_space(8.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let restore = ui.add_enabled(confirmable, primary("确认恢复历史", 110.0));
                    let cancel = ui.button("取消");
                    if opened {
                        cancel.request_focus();
                    }
                    (restore.clicked(), cancel.clicked())
                })
                .inner
            });
        if dialog.inner.0 {
            return slot.take()?.checked?.ok().map(|(backup, _)| backup);
        }
        if dialog.inner.1 || dialog.should_close() {
            *slot = None;
        }
        None
    }
}

pub(super) struct BackupSettings {
    edit: history_backup::SettingsEdit,
    pub(super) hours: String,
    pub(super) keep: String,
    pub(super) directory: Option<PathBuf>,
    error: Option<String>,
}

impl App {
    pub(super) fn open_backup_settings(&mut self, id: &str) {
        if self.execution_lock.is_none() {
            return;
        }
        match history_backup::SettingsEdit::open(&self.root.join("plugins"), id) {
            Ok(edit) => {
                self.backup_settings = Some(BackupSettings {
                    hours: edit.original.interval_hours.to_string(),
                    keep: edit.original.keep.to_string(),
                    directory: edit.original.directory.clone(),
                    edit,
                    error: None,
                });
            }
            Err(error) => self.fail("无法打开备份设置", error),
        }
    }

    pub(super) fn backup_settings_window(&mut self, ctx: &egui::Context) {
        let Some(settings) = &mut self.backup_settings else {
            return;
        };
        let writable = self.execution_lock.is_some();
        let dialog = egui::Modal::new(egui::Id::new("history-backup-settings"))
            .backdrop_color(Color32::from_black_alpha(88))
            .frame(Frame::new().fill(crate::ui::theme::paper()).corner_radius(14).inner_margin(20))
            .show(ctx, |ui| {
                ui.set_width(440.0_f32.min(ctx.content_rect().width() - 60.0).max(220.0));
                ui.label(heading("自动历史备份设置", 20.0));
                ui.add_space(8.0);
                let candidate = ui
                    .add_enabled_ui(writable, |ui| {
                        let label = ui.label("检查间隔（小时）");
                        ui.add(
                            egui::TextEdit::singleline(&mut settings.hours).desired_width(110.0),
                        )
                        .labelled_by(label.id);
                        let hours = settings.hours.trim().parse::<u16>().ok().filter(|&n| n > 0);
                        if hours.is_none() {
                            ui.colored_label(crate::ui::theme::red(), "请输入 1–65535 小时。");
                        }
                        ui.add_space(6.0);
                        let label = ui.label("保留份数");
                        ui.add(egui::TextEdit::singleline(&mut settings.keep).desired_width(110.0))
                            .labelled_by(label.id);
                        let keep = settings
                            .keep
                            .trim()
                            .parse::<i64>()
                            .ok()
                            .and_then(|n| usize::try_from(n).ok())
                            .filter(|&n| n > 0);
                        if keep.is_none() {
                            ui.colored_label(crate::ui::theme::red(), "请输入有效的正整数。");
                        }
                        ui.add_space(6.0);
                        ui.label("备份目录");
                        let default = self.root.join("backups").join("history");
                        let directory = settings.directory.as_deref().unwrap_or(&default);
                        ui.add(
                            egui::Label::new(directory.display().to_string())
                                .wrap()
                                .selectable(true),
                        );
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("选择目录…").clicked()
                                && let Some(path) = rfd::FileDialog::new()
                                    .set_directory(
                                        settings.directory.as_deref().unwrap_or(&self.root),
                                    )
                                    .pick_folder()
                            {
                                settings.directory = Some(path);
                            }
                            if ui
                                .add_enabled(
                                    settings.directory.is_some(),
                                    egui::Button::new("使用默认目录"),
                                )
                                .clicked()
                            {
                                settings.directory = None;
                            }
                        });
                        hours
                            .zip(keep)
                            .map(|(interval_hours, keep)| history_backup::Policy {
                                interval_hours,
                                keep,
                                directory: settings.directory.clone(),
                            })
                    })
                    .inner;
                if let Some(error) = &settings.error {
                    ui.colored_label(crate::ui::theme::red(), error);
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let save = ui
                        .add_enabled(
                            writable
                                && candidate
                                    .as_ref()
                                    .is_some_and(|policy| *policy != settings.edit.original),
                            primary("保存备份设置", 120.0),
                        )
                        .clicked();
                    let cancel = ui.button("取消").clicked();
                    (candidate.filter(|_| save), cancel)
                })
                .inner
            });
        if let Some(policy) = dialog.inner.0 {
            match settings.edit.save(&policy) {
                Ok(()) => {
                    self.backup_settings = None;
                    self.plugins_changed("已保存备份设置，下次检查时生效。".into());
                }
                Err(error) => settings.error = Some(format!("{error:#}")),
            }
        } else if dialog.inner.1 || dialog.should_close() {
            self.backup_settings = None;
        }
    }

    pub(super) fn open_backup_picker(
        &mut self,
        source: PathBuf,
        ctx: &egui::Context,
    ) -> Result<()> {
        ensure!(
            self.can_restore() && self.execution_lock.is_some() && self.backup_picker.is_none(),
            "请在可写实例中结束当前工作后再打开备份"
        );
        let ctx = ctx.clone();
        let loading = thread::Builder::new()
            .spawn(move || {
                let result = HistoryBackup::open(&source)
                    .and_then(|backup| {
                        let tasks = backup.tasks()?;
                        Ok((backup, tasks))
                    })
                    .with_context(|| source.display().to_string());
                ctx.request_repaint();
                result
            })
            .context("无法启动备份读取")?;
        self.backup_picker = Some(Picker::Loading(loading));
        Ok(())
    }

    pub(super) fn poll_backup_picker(&mut self, ctx: &egui::Context) {
        let Some(Picker::Loading(job)) = &self.backup_picker else {
            return;
        };
        if !job.is_finished() {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        let Some(Picker::Loading(job)) = self.backup_picker.take() else {
            return;
        };
        match job.join() {
            Ok(Ok((backup, tasks))) => {
                self.backup_picker = Some(Picker::Ready {
                    backup,
                    tasks,
                    selected: None,
                });
            }
            Ok(Err(error)) => self.fail("无法读取备份", error),
            Err(_) => self.fail("无法读取备份", "读取任务意外结束"),
        }
    }

    pub(super) fn backup_picker_window(&mut self, ctx: &egui::Context) {
        let writable = self.can_restore() && self.execution_lock.is_some();
        let Some(picker) = self.backup_picker.as_mut() else {
            return;
        };
        let modal = egui::Modal::new(egui::Id::new("backup-task-picker"));
        let opened = ctx.memory(|memory| memory.top_modal_layer() != Some(modal.area.layer()));
        let dialog = modal
            .backdrop_color(Color32::from_black_alpha(88))
            .frame(Frame::new().fill(crate::ui::theme::paper()).corner_radius(14).inner_margin(20))
            .show(ctx, |ui| {
                ui.set_width(440.0_f32.min(ctx.content_rect().width() - 60.0));
                ui.label(heading("恢复单个任务", 20.0));
                ui.add_space(8.0);
                let mut choice = None;
                match picker {
                    Picker::Loading(_) => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("正在读取备份");
                        });
                    }
                    Picker::Ready {
                        tasks, selected, ..
                    } => {
                        if tasks.is_empty() {
                            ui.label("备份中没有任务");
                        } else {
                            ui.label("选择要恢复的任务。恢复后将在当前历史中打开新副本。");
                            ui.add_space(6.0);
                            egui::ScrollArea::vertical()
                                .max_height(
                                    (ctx.content_rect().height() - 240.0).clamp(90.0, 300.0),
                                )
                                .show_rows(ui, 36.0, tasks.len(), |ui, rows| {
                                    for task in &tasks[rows] {
                                        let label = format!("{} · #{}", task.title, task.id);
                                        let button = egui::Button::selectable(
                                            *selected == Some(task.id),
                                            &label,
                                        )
                                        .truncate();
                                        if ui
                                            .add_sized([ui.available_width(), 36.0], button)
                                            .on_hover_text(label)
                                            .clicked()
                                        {
                                            *selected = Some(task.id);
                                        }
                                    }
                                });
                        }
                        choice = *selected;
                    }
                }
                ui.add_space(8.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let restore = ui
                        .add_enabled(writable && choice.is_some(), primary("恢复所选任务", 110.0))
                        .on_disabled_hover_text("请选择任务并等待当前工作结束");
                    let cancel = ui.button("取消");
                    if opened {
                        cancel.request_focus();
                    }
                    (choice.filter(|_| restore.clicked()), cancel.clicked())
                })
                .inner
            });
        if let Some(task) = dialog.inner.0
            && let Some(Picker::Ready { backup, .. }) = self.backup_picker.take()
        {
            let result = self.start_restore(move |root, lock| {
                let lock = lock.context("当前实例以只读方式打开")?;
                backup
                    .restore_task(root, task, Some(lock))
                    .map(Recovered::Task)
            });
            if let Err(error) = result {
                self.fail("无法恢复所选任务", error);
            }
        } else if dialog.inner.1 || dialog.should_close() {
            self.backup_picker = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        run::{Attachment, Turn},
        store::History,
        ui::{Page, install_style, load_fonts},
    };
    use serde_json::json;
    use std::time::Instant;

    #[test]
    fn desktop_recovers_the_task_selected_from_a_backup() -> Result<()> {
        let files = tempfile::tempdir()?;
        let path = files.path().join("snapshot.sqlite3");
        let mut source = History::open(&path)?;
        let turn: Turn = serde_json::from_value(json!({
            "prompt":"待恢复任务", "model":"test", "attachments":["notes.txt"],
            "reply":"预览过的回复", "activities":[], "artifacts":[], "status":"Complete"
        }))?;
        let attachment = Attachment::from_bytes("notes.txt".into(), b"saved attachment".to_vec())?;
        let (source_id, mut old) =
            source.begin(None, turn.clone(), std::slice::from_ref(&attachment))?;
        let mut app = App::open(files.path().join("profile"))?;
        let (existing, _) = app.history.begin(None, turn, &[attachment])?;
        app.history.rename(existing, "当前任务")?;
        app.page = Page::Storage;
        let ctx = egui::Context::default();
        install_style(&ctx, load_fonts());
        ctx.enable_accesskit();
        app.open_backup_picker(path, &ctx)?;
        let deadline = Instant::now() + Duration::from_secs(5);
        while matches!(app.backup_picker, Some(Picker::Loading(_))) && Instant::now() < deadline {
            app.poll_storage(&ctx);
            thread::sleep(Duration::from_millis(10));
        }
        assert!(matches!(app.backup_picker, Some(Picker::Ready { .. })));
        assert_eq!(app.history.tasks()?.len(), 1);

        // A newer WAL commit must not replace the snapshot already shown by the picker.
        source.rename(source_id, "打开选择器之后的名称")?;
        old.turn.reply = "打开选择器之后的回复".into();
        source.save(&old)?;

        let _ = ctx.run(Default::default(), |ctx| app.backup_picker_window(ctx));
        for label in [format!("待恢复任务 · #{source_id}"), "恢复所选任务".into()] {
            let mut frame = |events| {
                ctx.run(
                    egui::RawInput {
                        events,
                        ..Default::default()
                    },
                    |ctx| app.backup_picker_window(ctx),
                )
            };
            let (target, _) = frame(Vec::new())
                .platform_output
                .accesskit_update
                .context("恢复对话框缺少无障碍树")?
                .nodes
                .into_iter()
                .find(|(_, node)| node.label() == Some(label.as_str()))
                .with_context(|| format!("缺少操作 {label}"))?;
            frame(vec![egui::Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    action: egui::accesskit::Action::Click,
                    target,
                    data: None,
                },
            )]);
        }
        assert!(app.restore.is_some());
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.restore.is_some() && Instant::now() < deadline {
            app.poll_storage(&ctx);
            thread::sleep(Duration::from_millis(10));
        }
        assert!(app.execution_lock.is_some());
        assert!(app.page == Page::Task);
        let recovered = app.selected.context("已恢复任务没有打开")?;
        assert_ne!(recovered, existing);
        assert_eq!(app.history.tasks()?.len(), 2);
        assert!(
            app.tasks
                .iter()
                .any(|task| task.id == recovered && task.title == "待恢复任务")
        );
        assert_eq!(app.turns[0].turn.reply, "预览过的回复");
        assert_eq!(
            app.history.attachment_text(app.turns[0].id, 0)?.as_deref(),
            Some("saved attachment")
        );
        Ok(())
    }
}
