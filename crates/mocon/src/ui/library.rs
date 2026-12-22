use super::{
    App,
    AttachmentImport,
    AttachmentImportState,
    DETAIL_SIZE,
    ImportTarget,
    Page,
    PreviewSource,
    RichText,
    Ui,
    card,
    egui,
    import_files,
};
use crate::{
    plugins::{Filens, WorkflowKind, library_site},
    run::{Attachment, library_folder_files},
    store::{
        MAX_LIBRARY_BYTES, MAX_LIBRARY_FILES, atomic_write,
        library_semantic::{self, Query, Results, Status},
    },
};
use anyhow::Result;
use local_search::Reference;
use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::task::JoinHandle;

pub(super) enum Picker {
    Files,
    Folder,
    Export(i64),
}

fn create_instruction(name: Option<&OsStr>) -> String {
    let title = name.unwrap_or_default().to_string_lossy();
    let title: String = title
        .trim()
        .chars()
        .filter(|ch| !ch.is_control())
        .take(96)
        .collect();
    let title = if title.trim().is_empty() {
        "新知识库"
    } else {
        title.trim()
    };
    format!("创建知识库：{title}")
}

fn folder_files(root: &Path) -> Result<Vec<PathBuf>> {
    library_folder_files(root, |path| Filens::format(path).is_some())
}

#[derive(Default)]
pub(super) struct State {
    text: String,
    all_terms: bool,
    semantic: bool,
    task: Option<i64>,
    pending: Option<JoinHandle<Result<Results>>>,
    saving: Option<JoinHandle<Result<i64>>>,
    results: Option<Results>,
}

impl App {
    pub(super) fn library_instruction(&self) -> Option<&str> {
        if self.draft.generic || self.draft.workflow.is_some() {
            return None;
        }
        crate::plugins::library_title(&self.draft.text).map(|_| self.draft.text.trim())
    }

    pub(super) fn library_enabled(&self) -> bool {
        self.workflows
            .iter()
            .any(|workflow| workflow.kind == WorkflowKind::LocalSearch)
    }

    pub(super) fn prune_library_previews(&mut self) -> bool {
        let enabled = self.library_enabled();
        let history = &self.history;
        self.previews
            .prune_library(|record| enabled && history.library_granted(record).unwrap_or(false))
    }

    pub(super) fn set_library_membership(&mut self, task: i64, included: bool) {
        if self.execution_lock.is_none() || !self.library_enabled() {
            return;
        }
        match self.history.set_library_task(task, included) {
            Ok(()) => {
                if !included {
                    self.prune_library_previews();
                    if self.library.task == Some(task) {
                        self.library.task = None;
                        self.library.results = None;
                    }
                }
                self.notice = Some((
                    if included {
                        "任务附件已加入资料库"
                    } else {
                        "已移出资料库"
                    }
                    .into(),
                    false,
                ));
            }
            Err(error) => self.fail("更新资料库失败", error),
        }
    }

    pub(super) fn can_write_library(&self) -> bool {
        self.library_enabled()
            && self.job.is_none()
            && self.pending_save.is_none()
            && self.restore.is_none()
            && self.library.saving.is_none()
            && (self.execution_lock.is_some() || self.devices.local_home().is_some())
    }

    pub(super) fn pick_library_input(&mut self, window: &eframe::Frame, picker: Picker) {
        let dialog = rfd::FileDialog::new().set_parent(window);
        match picker {
            Picker::Files => {
                if let Some(paths) = dialog.set_title("选择要建立知识库的文件").pick_files()
                {
                    self.import_library_files(paths);
                }
            }
            Picker::Folder => {
                if let Some(path) = dialog
                    .set_title("选择要建立知识库的资料文件夹")
                    .pick_folder()
                {
                    self.import_library_folder(path);
                }
            }
            Picker::Export(task) => {
                let path = dialog
                    .set_title("导出知识库网页")
                    .set_file_name("knowledge.html")
                    .add_filter("HTML 网页", &["html"])
                    .save_file();
                if let Some(path) = path {
                    let saved = library_site::export_html(&self.history, task)
                        .and_then(|html| atomic_write(&path, html.as_bytes()));
                    match saved {
                        Ok(()) => {
                            self.notice =
                                Some((format!("知识库网页已保存到 {}", path.display()), false))
                        }
                        Err(error) => self.fail("无法导出知识库网页", error),
                    }
                }
            }
        }
    }

    fn import_library_files(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() || !self.can_write_library() {
            return;
        }
        if paths.len() > MAX_LIBRARY_FILES {
            self.fail(
                "无法创建知识库",
                format!("一次最多导入 {MAX_LIBRARY_FILES} 份资料"),
            );
            return;
        }
        let instruction = create_instruction(paths[0].file_stem());
        self.import_attachments(paths, ImportTarget::Library(instruction));
    }

    fn import_library_folder(&mut self, folder: PathBuf) {
        if self.attachment_import.is_some() || !self.can_write_library() {
            return;
        }
        let target = ImportTarget::Library(create_instruction(folder.file_name()));
        let filens = self.filens.clone();
        let handle = self.runtime.spawn_blocking(move || {
            let paths = match folder_files(&folder) {
                Ok(paths) => paths,
                Err(error) => return (Vec::new(), vec![format!("{error:#}")]),
            };
            let (mut files, errors) = import_files(
                paths.clone(),
                MAX_LIBRARY_FILES,
                MAX_LIBRARY_BYTES,
                filens.as_ref(),
                None,
                false,
                None,
            );
            if errors.is_empty() {
                for (path, file) in paths.iter().zip(&mut files) {
                    file.name = path
                        .strip_prefix(&folder)
                        .expect("folder member")
                        .to_string_lossy()
                        .replace(std::path::MAIN_SEPARATOR, "/");
                }
            }
            (files, errors)
        });
        self.attachment_import = Some(AttachmentImport {
            target,
            state: AttachmentImportState::Files {
                handle,
                cancel: None,
            },
        });
    }

    pub(super) fn finish_library_import(
        &mut self,
        instruction: String,
        files: Vec<Attachment>,
        errors: Vec<String>,
    ) {
        if !errors.is_empty() {
            self.fail("无法创建知识库", errors.join("\n"));
        } else if !self.can_write_library() {
            self.fail("无法创建知识库", "资料库当前不可写");
        } else if self.execution_lock.is_some() {
            match self.history.create_library(&instruction, &files) {
                Ok(task) => self.library_created(task),
                Err(error) => self.fail("无法创建知识库", error),
            }
        } else if let Some(host) = self.devices.local_home() {
            self.library.saving = Some(
                self.runtime
                    .spawn(async move { host.import_library(instruction, files).await }),
            );
        }
    }

    fn library_created(&mut self, task: i64) {
        if let Some(query) = self.library.pending.take() {
            query.abort();
        }
        self.library.task = Some(task);
        self.library.text.clear();
        self.library.results = None;
        self.refresh_tasks();
        self.page = Page::Library;
        self.task_panel = None;
        self.notice = Some(("知识库已创建，可以开始检索".into(), false));
    }

    pub(super) fn poll_library_save(&mut self, ctx: &egui::Context) {
        let Some(save) = &self.library.saving else {
            return;
        };
        if !save.is_finished() {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        let save = self.library.saving.take().unwrap();
        match self
            .runtime
            .block_on(save)
            .map_err(anyhow::Error::from)
            .and_then(|result| result)
        {
            Ok(task) => self.library_created(task),
            Err(error) => self.fail("无法创建知识库", error),
        }
    }

    fn start_library_search(&mut self) -> Result<()> {
        let text = self.library.text.trim();
        let backend = self
            .workflows
            .iter()
            .find_map(|workflow| workflow.library_semantic.clone());
        let semantic = self.library.semantic && backend.is_some();
        let mut query = if semantic {
            Query::from_text(&format!("按含义检索：{text}"), local_search::MAX_HITS)?
        } else if self.library.all_terms {
            Query::from_text(&format!("匹配全部词：{text}"), local_search::MAX_HITS)?
        } else {
            Query::from_text(text, local_search::MAX_HITS)?
        };
        query.task = self.library.task;
        self.library.results = None;
        let path = self.history_path.clone();
        self.library.pending = Some(
            self.runtime
                .spawn(library_semantic::search(path, query, backend)),
        );
        Ok(())
    }

    pub(super) fn show_library(&mut self, ui: &mut Ui) -> Option<Picker> {
        if self
            .library
            .pending
            .as_ref()
            .is_some_and(JoinHandle::is_finished)
        {
            let pending = self.library.pending.take().unwrap();
            match self
                .runtime
                .block_on(pending)
                .map_err(anyhow::Error::from)
                .and_then(|result| result)
            {
                Ok(results) => self.library.results = Some(results),
                Err(error) => self.fail("检索资料库失败", error),
            }
        }
        let tasks = match self.history.library_task_list() {
            Ok(tasks) => tasks,
            Err(error) => {
                ui.label(RichText::new(format!("无法读取资料库：{error:#}")).color(crate::ui::theme::red()));
                return None;
            }
        };
        let busy = self.library.pending.is_some();
        let semantic_available = self
            .workflows
            .iter()
            .any(|workflow| workflow.library_semantic.is_some());
        let mut reference = None;
        let mut open_task = None;
        let mut revoke = None;
        let mut create = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(
                    self.can_write_library() && self.attachment_import.is_none(),
                    |ui| {
                        for (picker, label) in [
                            (Picker::Files, "从文件创建知识库"),
                            (Picker::Folder, "从文件夹创建知识库"),
                        ] {
                            if ui.button(label).clicked() {
                                create = Some(picker);
                            }
                        }
                    },
                );
                if self.library.saving.is_some()
                    || self
                        .attachment_import
                        .as_ref()
                        .is_some_and(|job| matches!(job.target, ImportTarget::Library(_)))
                {
                    ui.spinner();
                    ui.label("正在创建知识库");
                }
            });
            if !tasks.is_empty() {
                let previous = self.library.task;
                let title = tasks
                    .iter()
                    .find(|task| Some(task.id) == previous)
                    .map(|task| task.title.as_str())
                    .unwrap_or(if previous.is_some() {
                        "资料已移出"
                    } else {
                        "全部授权资料"
                    });
                egui::ComboBox::from_id_salt("library-scope")
                    .selected_text(title)
                    .show_ui(ui, |ui| {
                        ui.add_enabled_ui(!busy, |ui| {
                            ui.selectable_value(&mut self.library.task, None, "全部授权资料");
                            for task in &tasks {
                                ui.selectable_value(
                                    &mut self.library.task,
                                    Some(task.id),
                                    &task.title,
                                );
                            }
                        });
                    });
                if previous != self.library.task {
                    self.library.results = None;
                }
                if let Some(task) = self.library.task
                    && tasks.iter().any(|item| item.id == task)
                    && ui.button("导出离线网页").clicked()
                {
                    create = Some(Picker::Export(task));
                }
            }
            let search = ui
                .horizontal_wrapped(|ui| {
                    let edit = ui.add_enabled(
                        !busy,
                        egui::TextEdit::singleline(&mut self.library.text)
                            .hint_text("搜索附件正文")
                            .desired_width((ui.available_width() - 76.0).max(90.0)),
                    );
                    let enter =
                        edit.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                    let ready = !busy && !self.library.text.trim().is_empty();
                    let search = ui.add_enabled(ready, egui::Button::new("检索")).clicked();
                    if edit.changed() {
                        self.library.results = None;
                    }
                    ready && (enter || search)
                })
                .inner;
            ui.horizontal_wrapped(|ui| {
                if semantic_available
                    && ui
                        .add_enabled(
                            !busy,
                            egui::Checkbox::new(&mut self.library.semantic, "按含义检索"),
                        )
                        .on_hover_text("用本机模型寻找用词不同的原文片段")
                        .changed()
                {
                    self.library.results = None;
                }
                if ui
                    .add_enabled(
                        !busy && !(semantic_available && self.library.semantic),
                        egui::Checkbox::new(&mut self.library.all_terms, "匹配全部词"),
                    )
                    .on_hover_text("用空格分隔，所有词须出现在同一份附件中")
                    .changed()
                {
                    self.library.results = None;
                }
            });
            if search && let Err(error) = self.start_library_search() {
                self.fail("无法开始检索", error);
            }
            ui.add_space(8.0);
            if self.library.pending.is_some() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("正在检索资料库");
                });
                ui.ctx().request_repaint_after(Duration::from_millis(100));
            } else if let Some(results) = &self.library.results {
                let mut found = false;
                for hit in &results.hits {
                    let Some(task) = tasks.iter().find(|task| task.id == hit.task_id) else {
                        continue;
                    };
                    found = true;
                    card(ui, |ui| {
                        if ui
                            .button(&hit.file)
                            .on_hover_text("在右侧打开命中原文")
                            .clicked()
                        {
                            reference = Some(hit.reference);
                        }
                        let location = hit
                            .excerpt
                            .location
                            .clone()
                            .unwrap_or_else(|| format!("正文第 {} 行", hit.excerpt.line));
                        ui.label(
                            RichText::new(format!("{} · {location}", task.title))
                                .size(DETAIL_SIZE)
                                .color(crate::ui::theme::muted()),
                        );
                        ui.label(&hit.excerpt.text);
                    });
                    ui.add_space(6.0);
                }
                if !found {
                    ui.label(RichText::new("没有匹配的已授权附件").color(crate::ui::theme::muted()));
                } else if results.truncated {
                    ui.label(
                        RichText::new("显示前 10 份附件，可用更具体的关键词缩小范围。")
                            .color(crate::ui::theme::muted()),
                    );
                }
                match results.semantic {
                    Some(Status::Indexing) => {
                        ui.label(
                            RichText::new("还有正文待索引，再次检索可继续建立索引").color(crate::ui::theme::muted()),
                        );
                    }
                    Some(Status::Unavailable) => {
                        ui.label(
                            RichText::new("语义检索暂不可用，已显示字面匹配结果").color(crate::ui::theme::muted()),
                        );
                    }
                    _ => {}
                }
            }
            ui.add_space(8.0);
            if tasks.is_empty() {
                ui.label(
                    RichText::new("在任务菜单中将附件加入资料库后，可在这里检索。").color(crate::ui::theme::muted()),
                );
            } else {
                egui::CollapsingHeader::new(format!("已授权任务 · {}", tasks.len()))
                    .id_salt("library-tasks")
                    .default_open(self.library.results.is_none() && self.library.pending.is_none())
                    .show(ui, |ui| {
                        for task in &tasks {
                            ui.push_id(task.id, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    if ui.button(&task.title).on_hover_text("打开任务").clicked()
                                    {
                                        open_task = Some(task.id);
                                    }
                                    if ui
                                        .add_enabled(
                                            self.execution_lock.is_some() && self.job.is_none(),
                                            egui::Button::new("移出资料库"),
                                        )
                                        .clicked()
                                    {
                                        revoke = Some(task.id);
                                    }
                                });
                            });
                        }
                    });
            }
        });
        if let Some(task) = revoke {
            self.set_library_membership(task, false);
            ui.ctx().request_repaint();
        }
        if let Some(reference) = reference {
            self.open_library_hit(ui.ctx(), reference);
        }
        if let Some(task) = open_task {
            match self.history.archived(task) {
                Ok(archived) => {
                    self.show_task_archive(archived);
                    self.select_task(Some(task), self.execution_lock.is_none());
                }
                Err(error) => self.fail("无法打开来源任务", error),
            }
        }
        if self.page == Page::Library && self.execution_lock.is_none() {
            ui.ctx().request_repaint_after(Duration::from_secs(1));
        }
        create
    }

    pub(super) fn open_library_hit(&mut self, ctx: &egui::Context, reference: Reference) {
        let source = PreviewSource::Library(reference.record, reference.index);
        if self.open_preview(ctx, source)
            && let Err(error) = self.previews.jump_to(source, reference.line)
        {
            self.fail("无法定位命中原文", error);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        run::{Attachment, Turn},
        store::History,
    };
    use anyhow::Context;
    use serde_json::json;
    use std::{fs, time::Instant};

    #[test]
    fn desktop_folder_import_publishes_searchable_relative_sources_together() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let plugin = directory.path().join("plugins/local-search");
        fs::create_dir_all(&plugin)?;
        fs::write(
            plugin.join("plugin.toml"),
            include_str!("../../../../plugins/local-search/plugin.toml"),
        )?;
        let folder = directory.path().join("现场资料.v1");
        for (year, text) in [("2025", "旧记录"), ("2026", "新版\nSP-42 已完成复检")] {
            fs::create_dir_all(folder.join(year))?;
            fs::write(folder.join(year).join("复检.TXT"), text)?;
        }
        fs::create_dir(folder.join(".归档"))?;
        fs::write(folder.join(".归档/隐藏.txt"), "SP-42 隐藏目录")?;
        fs::write(folder.join(".hidden.txt"), "SP-42 隐藏文件")?;
        fs::write(folder.join("照片.png"), "SP-42 附带图片")?;
        #[cfg(unix)]
        std::os::unix::fs::symlink(directory.path(), folder.join("外部目录"))?;

        let mut app = App::open(directory.path().into())?;
        let ctx = egui::Context::default();
        let import = |app: &mut App, path| {
            app.import_library_folder(path);
            let deadline = Instant::now() + Duration::from_secs(4);
            while app.attachment_import.is_some() && Instant::now() < deadline {
                app.poll_attachments(&ctx);
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(app.attachment_import.is_none());
        };
        import(&mut app, folder.clone());
        let task = app.library.task.context("桌面没有选中新知识库")?;
        let tasks = app.history.library_task_list()?;
        assert_eq!(tasks.len(), 1);
        assert_eq!(
            (tasks[0].id, tasks[0].title.as_str()),
            (task, "现场资料.v1")
        );
        let record = app
            .history
            .turns(task)?
            .pop()
            .context("知识库没有原文记录")?;
        assert_eq!(record.turn.attachments, ["2025/复检.TXT", "2026/复检.TXT"]);
        assert!(record.turn.model.is_empty());
        let query = local_search::Query::from_text("SP-42", local_search::MAX_HITS)?;
        let (hits, _) = History::search_library_in(&app.history_path, &query, Some(task))?;
        assert_eq!(hits.len(), 1);
        let reference = hits[0].reference;
        assert_eq!(
            (reference.record, reference.index, reference.line),
            (record.id, 1, 1)
        );
        assert_eq!(
            app.history.library_text(reference)?,
            "新版\nSP-42 已完成复检"
        );

        fs::write(folder.join("不可读.txt"), [0])?;
        import(&mut app, folder.clone());
        assert!(
            app.notice
                .as_ref()
                .is_some_and(|(text, error)| *error && text.contains("不可读.txt"))
        );
        assert_eq!(app.history.library_task_list()?.len(), 1);
        for index in 0..MAX_LIBRARY_FILES {
            fs::write(folder.join(format!("多余资料-{index}.md")), "正文")?;
        }
        assert!(
            folder_files(&folder)
                .unwrap_err()
                .to_string()
                .contains("50")
        );
        Ok(())
    }

    #[test]
    fn desktop_library_search_opens_authorized_original_and_drops_revoked_hits() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let plugin = directory.path().join("plugins/local-search");
        fs::create_dir_all(&plugin)?;
        fs::write(
            plugin.join("plugin.toml"),
            include_str!("../../../../plugins/local-search/plugin.toml"),
        )?;
        let mut app = App::open(directory.path().into())?;
        assert!(app.library_enabled() && app.gateway.is_none());
        let make_turn = |prompt, file| -> Result<Turn> {
            Ok(serde_json::from_value(json!({
                "prompt":prompt, "model":"local", "attachments":[file], "reply":"",
                "activities":[], "artifacts":[], "status":"Complete"
            }))?)
        };
        let first = directory.path().join("验收记录.txt");
        let second = directory.path().join("人员.txt");
        fs::write(&first, "记录\nSP-42 周五完成复检")?;
        fs::write(&second, "小组安排")?;
        app.page = Page::Library;
        let mut paths = vec![first, second];
        for number in 3..=7 {
            let path = directory.path().join(format!("第{number}份资料.txt"));
            fs::write(&path, format!("整批导入验收\nKB-{number} 原文"))?;
            paths.push(path);
        }
        app.import_library_files(paths);
        let ctx = egui::Context::default();
        let deadline = Instant::now() + Duration::from_secs(4);
        while app.attachment_import.is_some() && Instant::now() < deadline {
            app.poll_attachments(&ctx);
            std::thread::sleep(Duration::from_millis(10));
        }
        let allowed = app.library.task.expect("导入完毕后选中新知识库");
        let record = app
            .history
            .turns(allowed)?
            .pop()
            .expect("资料库包含原文记录");
        assert_eq!(record.turn.attachments.len(), 7);
        assert_eq!(&record.turn.attachments[..2], ["验收记录.txt", "人员.txt"]);
        assert_eq!(record.turn.attachments[6], "第7份资料.txt");
        assert_eq!(
            app.history.attachment_text(record.id, 6)?.as_deref(),
            Some("整批导入验收\nKB-7 原文")
        );
        assert!(app.draft.attachments.is_empty());
        app.history.create_library(
            "创建知识库：另一个资料库",
            &[Attachment::from_bytes(
                "较新资料.txt".into(),
                "SP-42 周日盘点".as_bytes().to_vec(),
            )?],
        )?;
        app.history.begin(
            None,
            make_turn("私有资料", "内部笔记.txt")?,
            &[Attachment::from_bytes(
                "内部笔记.txt".into(),
                "SP-42 另有安排".as_bytes().to_vec(),
            )?],
        )?;
        app.library.text = "请在资料库里找一下 SP-42。".into();
        ctx.enable_accesskit();
        let frame = |app: &mut App, events| {
            ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.show_library(ui));
                },
            )
            .platform_output
            .accesskit_update
            .unwrap()
            .nodes
        };
        let click = |node| {
            egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click,
                target: node,
                data: None,
            })
        };
        let (search, _) = frame(&mut app, vec![])
            .into_iter()
            .find(|(_, node)| node.label() == Some("检索"))
            .expect("资料库检索按钮");
        frame(&mut app, vec![click(search)]);
        let deadline = Instant::now() + Duration::from_secs(4);
        while app.library.pending.is_some() && Instant::now() < deadline {
            frame(&mut app, vec![]);
            std::thread::sleep(Duration::from_millis(10));
        }
        let hits = &app.library.results.as_ref().expect("资料库返回了结果").hits;
        assert_eq!(hits.len(), 1);
        assert_eq!(
            hits[0].reference,
            Reference {
                record: record.id,
                index: 0,
                line: 1
            }
        );
        let (hit, _) = frame(&mut app, vec![])
            .into_iter()
            .find(|(_, node)| node.label() == Some("验收记录.txt"))
            .expect("命中文件按钮");
        frame(&mut app, vec![click(hit)]);
        assert!(
            app.page == Page::Library && app.task_panel == Some(super::super::TaskPanel::Previews)
        );
        assert!(app.previews.activate(PreviewSource::Library(record.id, 0)));

        History::open(&app.history_path)?.set_library_task(allowed, false)?;
        assert!(!app.prune_library_previews() && app.previews.is_empty());
        let nodes = frame(&mut app, vec![]);
        assert!(
            !nodes
                .iter()
                .any(|(_, node)| node.label() == Some("验收记录.txt"))
        );
        assert!(!app.open_preview(&ctx, PreviewSource::Library(record.id, 0)));
        Ok(())
    }
}
