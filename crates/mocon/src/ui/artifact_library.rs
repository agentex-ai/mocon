use super::{App, Page, PreviewSource, RichText, Ui, egui, narrow};
use crate::store::{
    History,
    artifacts::{ArtifactCursor, Entry, Page as ArtifactPage},
};
use anyhow::Result;
use std::time::Duration;
use tokio::task::JoinHandle;

pub(super) struct State {
    pub(super) enabled: bool,
    input: String,
    query: String,
    focus: bool,
    rows: Vec<Entry>,
    next: Option<ArtifactCursor>,
    error: Option<String>,
    pending: Option<JoinHandle<Result<ArtifactPage>>>,
}

impl State {
    pub(super) fn new(enabled: bool) -> Self {
        Self {
            enabled,
            input: String::new(),
            query: String::new(),
            focus: false,
            rows: Vec::new(),
            next: None,
            error: None,
            pending: None,
        }
    }
}

impl App {
    pub(super) fn open_artifact_library(&mut self) {
        if self.page == Page::ArtifactLibrary {
            return;
        }
        self.page = Page::ArtifactLibrary;
        self.task_panel = None;
        self.artifact_library.focus = true;
        self.query_artifact_library(false);
    }

    fn query_artifact_library(&mut self, more: bool) {
        let library = &mut self.artifact_library;
        if library.pending.is_some() {
            return;
        }
        if !more {
            library.rows.clear();
            library.next = None;
            library.query = library.input.trim().to_owned();
        }
        library.error = None;
        let query = library.query.clone();
        let cursor = library.next;
        let path = self.history_path.clone();
        library.pending = Some(self.runtime.spawn_blocking(move || {
            History::open_read_only(&path)?.delivered_artifacts(&query, cursor)
        }));
    }

    pub(super) fn show_artifact_library(&mut self, ui: &mut Ui) {
        if self
            .artifact_library
            .pending
            .as_ref()
            .is_some_and(JoinHandle::is_finished)
        {
            let job = self.artifact_library.pending.take().unwrap();
            match self
                .runtime
                .block_on(job)
                .map_err(anyhow::Error::from)
                .and_then(|result| result)
            {
                Ok(page) => {
                    self.artifact_library.rows.extend(page.rows);
                    self.artifact_library.next = page.next;
                }
                Err(err) => self.artifact_library.error = Some(format!("无法读取产物：{err:#}")),
            }
        }
        let mut preview = None;
        let mut origin = None;
        ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
            let height = ui.available_height();
            narrow(ui, 748.0, |ui| {
                ui.set_max_height(height);
                ui.add_space(12.0);
                let busy = self.artifact_library.pending.is_some();
                let search = ui
                    .horizontal(|ui| {
                        let label = ui.label("查找产物");
                        let edit = ui
                            .add(
                                egui::TextEdit::singleline(&mut self.artifact_library.input)
                                    .hint_text("文件名或任务标题")
                                    .desired_width((ui.available_width() - 64.0).max(32.0))
                                    .char_limit(128),
                            )
                            .labelled_by(label.id);
                        if std::mem::take(&mut self.artifact_library.focus) {
                            edit.request_focus();
                        }
                        let enter = (edit.has_focus() || edit.lost_focus())
                            && ui.input(|input| input.key_pressed(egui::Key::Enter));
                        ui.add_enabled(!busy, egui::Button::new("搜索")).clicked()
                            || (!busy && enter)
                    })
                    .inner;
                if search {
                    self.query_artifact_library(false);
                }

                ui.add_space(6.0);
                if let Some(error) = &self.artifact_library.error {
                    ui.label(RichText::new(error).color(crate::ui::theme::red()));
                }
                if self.artifact_library.pending.is_some() {
                    ui.ctx().request_repaint_after(Duration::from_millis(100));
                    if self.artifact_library.rows.is_empty() {
                        ui.label(RichText::new("正在查找产物…").color(crate::ui::theme::muted()));
                        return;
                    }
                }
                if self.artifact_library.rows.is_empty() {
                    if self.artifact_library.error.is_none() {
                        let text = if self.artifact_library.query.is_empty() {
                            "任务交付文件后，产物会显示在这里。"
                        } else {
                            "没有匹配的产物。可试试文件名的一部分。"
                        };
                        ui.label(RichText::new(text).color(crate::ui::theme::muted()));
                    }
                    return;
                }

                let more = self.artifact_library.next.is_some();
                let footer = if more { 38.0 } else { 0.0 };
                egui::ScrollArea::vertical()
                    .id_salt(("delivered-artifacts", self.artifact_library.query.as_str()))
                    .max_height((ui.available_height() - footer).max(36.0))
                    .show_rows(ui, 34.0, self.artifact_library.rows.len(), |ui, rows| {
                        for row in rows {
                            let entry = &self.artifact_library.rows[row];
                            ui.push_id((entry.file.turn, entry.file.index), |ui| {
                                ui.horizontal(|ui| {
                                    let gap = ui.spacing().item_spacing.x;
                                    let width = ui.available_width();
                                    let source_width = (width * 0.38).min(240.0);
                                    let button = |ui: &mut Ui, width: f32, text| {
                                        let size = egui::vec2(width.max(1.0), 34.0);
                                        ui.allocate_ui_with_layout(
                                            size,
                                            egui::Layout::top_down(egui::Align::Min)
                                                .with_main_align(egui::Align::Center),
                                            |ui| {
                                                ui.add(
                                                    egui::Button::new(text)
                                                        .min_size(size)
                                                        .truncate(),
                                                )
                                            },
                                        )
                                        .inner
                                    };
                                    if button(
                                        ui,
                                        width - source_width - gap,
                                        RichText::new(&entry.name),
                                    )
                                    .on_hover_text(&entry.name)
                                    .clicked()
                                    {
                                        preview = Some(entry.file);
                                    }
                                    let title = if entry.archived {
                                        format!("{}（归档）", entry.title)
                                    } else {
                                        entry.title.clone()
                                    };
                                    if button(ui, source_width, RichText::new(title).color(crate::ui::theme::muted()))
                                        .on_hover_text(format!("打开原任务 · {}", entry.title))
                                        .clicked()
                                    {
                                        origin = Some((entry.task, entry.file.turn));
                                    }
                                });
                            });
                        }
                    });
                if more
                    && ui
                        .add_enabled(
                            self.artifact_library.pending.is_none(),
                            egui::Button::new("显示更多"),
                        )
                        .clicked()
                {
                    self.query_artifact_library(true);
                }
            });
        });
        if let Some((task, turn)) = origin {
            self.open_saved_run(task, turn);
        } else if let Some(file) = preview {
            self.open_preview(ui.ctx(), PreviewSource::Artifact(file.turn, file.index));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        plugins,
        run::{Run, Turn},
    };
    use anyhow::Context;
    use model_gateway::{Config, Gateway};
    use serde_json::json;

    #[test]
    fn library_pages_saved_versions_and_previews_without_leaving_results() -> Result<()> {
        let root = tempfile::tempdir()?;
        let plugins_root = root.path().join("plugins");
        for (id, manifest, text) in [
            (
                "artifact-library",
                "artifact-library.toml",
                include_str!("../../../../examples/artifact-library/artifact-library.toml"),
            ),
            (
                "draft-approval",
                "plugin.toml",
                include_str!("../../../../plugins/draft-approval/plugin.toml"),
            ),
        ] {
            let dir = plugins_root.join(id);
            std::fs::create_dir_all(&dir)?;
            std::fs::write(dir.join(manifest), text)?;
        }
        let mut app = App::open(root.path().into())?;
        assert!(app.artifact_library.enabled);
        let turn = |prompt, status, artifacts| -> Result<Turn> {
            Ok(serde_json::from_value(json!({
                "prompt": prompt, "model": "local", "attachments": [],
                "reply": "完成", "activities": [], "artifacts": artifacts, "status": status
            }))?)
        };
        let (current, _) = app.history.begin(
            None,
            turn(
                "例行检查",
                "Complete",
                json!([
                    {"name":"checklist.md", "content":"检查表正文"}
                ]),
            )?,
            &[],
        )?;
        app.select(Some(current));

        let run = Run {
            gateway: Gateway::new(Config::parse(
                "[providers.local]\nbase_url = 'http://127.0.0.1:9/v1'\n[routes]\nlocal = [{provider='local', model='fixture', tools=true}]",
            )?)?,
            model: "local".into(),
            prompt: "归档的验收任务".into(),
            workflow: plugins::load(&plugins_root).workflows.into_iter().next(),
            context: Default::default(),
            attachments: Vec::new(),
            history_path: None,
        };
        let mut checkpoint = serde_json::to_value(run.checkpoint(false)?)?;
        checkpoint["artifact_review"]["approved"] = json!([2]);
        let mut reviewed = turn(
            "归档的验收任务",
            "Complete",
            json!([
                {"name":"验收.md", "content":"过期草稿"}, {"name":"验收.md", "content":"确认交付的原文"}
            ]),
        )?;
        reviewed.checkpoint = Some(serde_json::from_value(checkpoint)?);
        assert_eq!(reviewed.approved_artifacts(), &[2]);
        let (archived, record) = app.history.begin(None, reviewed, &[])?;
        app.history.edit_task(archived, None, None, Some(true))?;
        let target = ArtifactCursor {
            turn: record.id,
            index: 1,
        };
        app.history.begin(
            None,
            turn(
                "还在运行",
                "Running",
                json!([
                    {"name":"未交付.md", "content":"未完成"}
                ]),
            )?,
            &[],
        )?;
        let bulk: Vec<_> = (0..42)
            .map(|number| json!({"name":format!("批次 {number}.md"), "content":"批次结果"}))
            .collect();
        let (_, latest) =
            app.history
                .begin(None, turn("批量交付", "Complete", json!(bulk))?, &[])?;

        let first = app.history.delivered_artifacts("", None)?;
        assert_eq!(first.rows.len(), 40);
        assert_eq!(
            first.rows[0].file,
            ArtifactCursor {
                turn: latest.id,
                index: 0
            }
        );
        let next = first.next.context("缺少下一页")?;
        let second = app.history.delivered_artifacts("", Some(next))?;
        assert_eq!(second.rows.len(), 4);
        assert_eq!(
            second.rows[0].file,
            ArtifactCursor {
                turn: latest.id,
                index: 40
            }
        );
        assert_eq!(second.rows[2].file, target);
        assert!(second.rows[2].archived);
        assert!(second.next.is_none());
        assert_eq!(
            app.history
                .delivered_artifacts("CHECKLIST", None)?
                .rows
                .len(),
            1
        );
        assert!(
            app.history
                .delivered_artifacts("未交付", None)?
                .rows
                .is_empty()
        );
        assert!(
            app.history
                .delivered_artifact(ArtifactCursor { index: 0, ..target })
                .is_err()
        );

        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let frame = |app: &mut App, events| {
            ctx.run(
                egui::RawInput {
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(920.0, 620.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.show_artifact_library(ui));
                },
            )
            .platform_output
            .accesskit_update
            .context("没有可访问的产物按钮")
        };
        let click = |app: &mut App, label| -> Result<()> {
            let button = frame(app, Vec::new())?
                .nodes
                .into_iter()
                .find(|(_, node)| node.label() == Some(label))
                .map(|(id, _)| id)
                .context("没有找到产物库操作")?;
            frame(
                app,
                vec![egui::Event::AccessKitActionRequest(
                    egui::accesskit::ActionRequest {
                        action: egui::accesskit::Action::Click,
                        target: button,
                        data: None,
                    },
                )],
            )?;
            Ok(())
        };
        app.artifact_library.rows = first.rows;
        app.artifact_library.next = Some(next);
        assert!(
            frame(&mut app, Vec::new())?
                .nodes
                .iter()
                .any(|(_, node)| node.label() == Some("批次 7.md")),
            "产物列表应使用工作台的可用高度"
        );

        app.artifact_library.input = "归档的验收任务".into();
        app.open_artifact_library();
        let deadline = std::time::Instant::now() + Duration::from_secs(4);
        while app
            .artifact_library
            .pending
            .as_ref()
            .is_some_and(|job| !job.is_finished())
            && std::time::Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(10));
        }
        click(&mut app, "验收.md")?;
        assert!(app.page == Page::ArtifactLibrary);
        assert_eq!(app.selected, Some(current));
        assert!(
            app.previews
                .activate(PreviewSource::Artifact(target.turn, target.index))
        );
        click(&mut app, "归档的验收任务（归档）")?;
        assert!(app.page == Page::Task && app.show_archived);
        assert_eq!(app.selected, Some(archived));
        assert_eq!(app.scroll_to_record, Some(target.turn));
        Ok(())
    }
}
