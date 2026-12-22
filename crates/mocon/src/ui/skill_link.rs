use super::{
    Align,
    App,
    Color32,
    Frame,
    Layout,
    RichText,
    egui,
    heading,
    market,
    primary,
};
use anyhow::{Context, Result};
use market::github_sources::{self, Catalogs};
use std::{collections::BTreeSet, path::Path, time::Duration};
use tokio::{runtime::Runtime, task::JoinHandle};

pub(super) struct Dialog {
    url: String,
    expected: Option<String>,
    installed: Option<(String, String)>,
    job: Option<JoinHandle<Result<Read>>>,
    catalogs: Catalogs,
    browsed_saved: bool,
    sources: Option<Result<BTreeSet<String>>>,
    search: String,
    error: Option<String>,
}

enum Read {
    Skill(Box<market::SkillPreview>),
    Catalogs { entries: Catalogs, saved: bool },
}

#[derive(Clone, Copy)]
enum Request {
    Preview,
    Browse,
    BrowseSaved,
    Select(usize, usize),
    SaveSource,
    RemoveSource,
}

impl Dialog {
    fn source_controls(&mut self, ui: &mut egui::Ui, waiting: bool) -> Option<Request> {
        let sources = match self.sources.as_ref()? {
            Ok(sources) => sources,
            Err(error) => {
                ui.colored_label(crate::ui::theme::red(), format!("无法读取已保存来源 · {error:#}"));
                return None;
            }
        };
        if sources.is_empty() {
            return None;
        }
        let current = github_sources::url(&self.url)
            .ok()
            .filter(|link| sources.contains(link));
        ui.add_enabled_ui(!waiting, |ui| {
            ui.horizontal_wrapped(|ui| {
                let mut chosen = None;
                egui::ComboBox::from_id_salt("saved-github-source")
                    .selected_text(current.as_deref().map_or("已保存来源", source_label))
                    .show_ui(ui, |ui| {
                        for link in sources {
                            if ui
                                .selectable_label(
                                    current.as_ref() == Some(link),
                                    source_label(link),
                                )
                                .clicked()
                            {
                                chosen = Some(link.clone());
                            }
                        }
                    });
                if let Some(link) = chosen {
                    self.url = link;
                    self.catalogs.clear();
                    self.error = None;
                }
                if current.is_some() && ui.button("移除此来源").clicked() {
                    return Some(Request::RemoveSource);
                }
                ui.button("浏览已保存来源")
                    .clicked()
                    .then_some(Request::BrowseSaved)
            })
            .inner
        })
        .inner
    }

    fn catalog_rows(&mut self, ui: &mut egui::Ui, waiting: bool) -> Option<Request> {
        if self.catalogs.is_empty() {
            return None;
        }
        let mut request = None;
        if !self.browsed_saved
            && let [(source, Ok(catalog))] = self.catalogs.as_slice()
        {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!(
                    "{} 份技能 · 提交 {}",
                    catalog.paths.len(),
                    &catalog.commit[..12]
                ));
                let can_save = self
                    .sources
                    .as_ref()
                    .and_then(|sources| sources.as_ref().ok())
                    .is_some_and(|sources| !sources.contains(source));
                if can_save
                    && ui
                        .add_enabled(!waiting, egui::Button::new("保存来源"))
                        .clicked()
                {
                    request = Some(Request::SaveSource);
                }
            });
        }
        for (source, catalog) in &self.catalogs {
            if let Err(error) = catalog {
                ui.colored_label(crate::ui::theme::red(), format!("{} · {error:#}", source_label(source)));
            }
        }
        let count: usize = self
            .catalogs
            .iter()
            .filter_map(|(_, catalog)| catalog.as_ref().ok())
            .map(|catalog| catalog.paths.len())
            .sum();
        if count == 0 {
            if self.catalogs.iter().any(|(_, catalog)| catalog.is_ok()) {
                ui.label("已读取的目录没有技能。");
            }
            return request;
        }
        let label = ui.label(if self.browsed_saved {
            "按路径或来源筛选"
        } else {
            "按目录路径筛选"
        });
        ui.text_edit_singleline(&mut self.search)
            .labelled_by(label.id);
        let query = self.search.trim().to_lowercase();
        let mut matches = Vec::new();
        for (catalog_index, (source, catalog)) in self.catalogs.iter().enumerate() {
            let Ok(catalog) = catalog else {
                continue;
            };
            let source = source_label(source);
            let matches_source = self.browsed_saved && source.to_lowercase().contains(&query);
            for (index, path) in catalog.paths.iter().enumerate() {
                let name = if path.is_empty() {
                    "当前目录"
                } else {
                    path.as_str()
                };
                if matches_source || name.to_lowercase().contains(&query) {
                    matches.push((catalog_index, index, name, source, &catalog.commit));
                }
            }
        }
        if matches.is_empty() {
            ui.label("没有匹配的技能目录。");
        }
        let row_height = ui.spacing().interact_size.y;
        egui::ScrollArea::vertical()
            .max_height((ui.ctx().content_rect().height() * 0.35).clamp(90.0, 260.0))
            .show_rows(ui, row_height, matches.len(), |ui, range| {
                for &(catalog, index, name, source, commit) in &matches[range] {
                    let label = if self.browsed_saved {
                        format!("{name} · {source}")
                    } else {
                        name.to_owned()
                    };
                    if ui
                        .add_enabled(!waiting, egui::Button::new(label).truncate())
                        .on_hover_text(format!("{source}\n{name}\n{commit}"))
                        .clicked()
                    {
                        request = Some(Request::Select(catalog, index));
                    }
                }
            });
        request
    }

    fn request(
        &mut self,
        request: Request,
        ctx: &egui::Context,
        runtime: &Runtime,
        root: &Path,
    ) -> Result<()> {
        let ctx = ctx.clone();
        let job = match request {
            Request::SaveSource | Request::RemoveSource => {
                let save = matches!(request, Request::SaveSource);
                let link = if save {
                    let Some((link, Ok(_))) = self.catalogs.first() else {
                        anyhow::bail!("请先浏览要保存的来源");
                    };
                    link.clone()
                } else {
                    github_sources::url(&self.url)?
                };
                self.sources = Some(Ok(github_sources::change(root, &link, save)?));
                if !save {
                    self.catalogs.retain(|(source, _)| source != &link);
                }
                return Ok(());
            }
            Request::Browse | Request::BrowseSaved => {
                let saved = matches!(request, Request::BrowseSaved);
                let links = if saved {
                    self.sources
                        .as_ref()
                        .and_then(|sources| sources.as_ref().ok())
                        .context("无法读取已保存来源")?
                        .iter()
                        .cloned()
                        .collect()
                } else {
                    vec![github_sources::url(&self.url)?]
                };
                runtime.spawn(async move {
                    let result = github_sources::browse(links)
                        .await
                        .map(|entries| Read::Catalogs { entries, saved });
                    ctx.request_repaint();
                    result
                })
            }
            Request::Preview | Request::Select(_, _) => {
                let source = match request {
                    Request::Select(catalog, index) => self
                        .catalogs
                        .get(catalog)
                        .and_then(|(_, catalog)| catalog.as_ref().ok())
                        .context("没有浏览结果")?
                        .select(index)?,
                    _ => market::GithubSkill::parse(&self.url)?,
                };
                runtime.spawn(async move {
                    let result = source
                        .preview()
                        .await
                        .map(|preview| Read::Skill(Box::new(preview)));
                    ctx.request_repaint();
                    result
                })
            }
        };
        self.job = Some(job);
        Ok(())
    }
}

fn source_label(link: &str) -> &str {
    link.strip_prefix("https://github.com/").unwrap_or(link)
}

impl App {
    pub(super) fn open_skill_link(&mut self, expected: Option<&str>) {
        if self.execution_lock.is_some() && self.skill_link.is_none() {
            let installed =
                expected.and_then(|id| market::SkillPreview::installed(&self.root, id).ok());
            let mut url = String::new();
            let installed = installed.and_then(|preview| {
                preview.github.map(|github| {
                    url = github
                        .update_source
                        .unwrap_or_else(|| github.source.clone());
                    (github.source, preview.sha256)
                })
            });
            self.skill_link = Some(Dialog {
                url,
                expected: expected.map(str::to_owned),
                installed,
                job: None,
                catalogs: Vec::new(),
                browsed_saved: false,
                sources: (self.skill_sources_enabled && expected.is_none())
                    .then(|| github_sources::load(&self.root)),
                search: String::new(),
                error: None,
            });
        }
    }

    pub(super) fn skill_link_window(&mut self, ctx: &egui::Context) {
        if self.execution_lock.is_none() {
            self.close_skill_link();
            return;
        }
        let Some(state) = self.skill_link.as_mut() else {
            return;
        };
        if !self.skill_sources_enabled {
            state.sources = None;
        }
        if state.job.as_ref().is_some_and(JoinHandle::is_finished) {
            let job = state.job.take().expect("completed download");
            match self.runtime.block_on(job) {
                Ok(Ok(Read::Skill(preview)))
                    if state.expected.as_ref().is_none_or(|id| id == &preview.id) =>
                {
                    let update = state.expected.is_some();
                    self.skill_link = None;
                    self.present_skill_preview(*preview, update);
                    return;
                }
                Ok(Ok(Read::Catalogs { entries, saved })) => {
                    state.catalogs = entries;
                    state.browsed_saved = saved;
                    state.search.clear();
                }
                Ok(Ok(Read::Skill(_))) => state.error = Some("请选择同名技能的新版本".into()),
                Ok(Err(error)) => state.error = Some(format!("{error:#}")),
                Err(_) => state.error = Some("下载任务意外结束".into()),
            }
        }
        let waiting = state.job.is_some();
        if waiting {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        let modal = egui::Modal::new(egui::Id::new("github-skill-link"));
        let opened = ctx.memory(|memory| memory.top_modal_layer() != Some(modal.area.layer()));
        let dialog = modal
            .backdrop_color(Color32::from_black_alpha(88))
            .frame(Frame::new().fill(crate::ui::theme::paper()).corner_radius(14).inner_margin(20))
            .show(ctx, |ui| {
                ui.set_width(430.0_f32.min(ctx.content_rect().width() - 60.0));
                let title = if state.expected.is_some() {
                    "GitHub 来源与更新"
                } else {
                    "从 GitHub 导入技能"
                };
                ui.label(heading(title, 20.0));
                ui.add_space(8.0);
                if let Some((source, digest)) = &state.installed {
                    ui.horizontal_wrapped(|ui| {
                        ui.hyperlink_to("打开本版来源", source)
                            .on_hover_text(source);
                        ui.monospace(&digest[..12])
                            .on_hover_text(format!("SHA-256 {digest}"));
                    });
                    ui.add_space(6.0);
                }
                let label = ui.label("GitHub 技能链接");
                let input = ui
                    .add_enabled(
                        !waiting,
                        egui::TextEdit::singleline(&mut state.url)
                            .hint_text("GitHub 仓库、目录、SKILL.md 或 Mocon Skill ZIP")
                            .char_limit(2048)
                            .desired_width(f32::INFINITY),
                    )
                    .labelled_by(label.id);
                if opened {
                    input.request_focus();
                }
                if input.changed() {
                    state.error = None;
                    state.catalogs.clear();
                }
                let source_request = state.source_controls(ui, waiting);
                if waiting {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("正在读取 GitHub");
                    });
                }
                if let Some(error) = &state.error {
                    ui.label(RichText::new(error).color(crate::ui::theme::red()));
                }
                let catalog_request = state.catalog_rows(ui, waiting);
                ui.add_space(8.0);
                let ready = !waiting && !state.url.trim().is_empty();
                let enter =
                    input.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let preview = ui.add_enabled(ready, primary("读取预览", 92.0));
                    let browse = state.expected.is_none()
                        && ui
                            .add_enabled(ready, egui::Button::new("浏览技能"))
                            .clicked();
                    let request = if browse {
                        Some(Request::Browse)
                    } else if preview.clicked() || ready && enter {
                        Some(Request::Preview)
                    } else {
                        source_request.or(catalog_request)
                    };
                    (request, ui.button("取消").clicked())
                })
                .inner
            });
        if dialog.inner.1 || dialog.should_close() {
            self.close_skill_link();
        } else if let Some(request) = dialog.inner.0 {
            state.error = None;
            if let Err(error) = state.request(request, ctx, &self.runtime, &self.root) {
                state.error = Some(format!("{error:#}"));
            }
        }
    }

    fn close_skill_link(&mut self) {
        if let Some(job) = self.skill_link.take().and_then(|state| state.job) {
            job.abort();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{install_style, load_fonts};
    use std::{fs, time::Instant};

    #[test]
    fn desktop_github_skill_dialog_installs_only_after_confirmation() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let profile = temp.path().join("profile");
        crate::plugins::cli::launch(
            &profile,
            ["install", "skill-sources"].map(Into::into).into_iter(),
        )?;
        let sources = github_sources::change(&profile, "https://github.com/example/skills", true)?;
        let mut app = App::open(profile)?;
        let ctx = egui::Context::default();
        install_style(&ctx, load_fonts());
        ctx.enable_accesskit();
        app.open_skill_link(None);
        let state = app.skill_link.as_ref().context("缺少 GitHub 导入窗口")?;
        assert_eq!(
            state
                .sources
                .as_ref()
                .and_then(|sources| sources.as_ref().ok()),
            Some(&sources)
        );

        let click =
            |app: &mut App, label: &str, render: fn(&mut App, &egui::Context)| -> Result<()> {
                let mut frame = |events| {
                    ctx.run(
                        egui::RawInput {
                            events,
                            ..Default::default()
                        },
                        |ctx| render(app, ctx),
                    )
                };
                frame(Vec::new());
                let target = frame(Vec::new())
                    .platform_output
                    .accesskit_update
                    .context("缺少技能弹窗的无障碍记录")?
                    .nodes
                    .into_iter()
                    .find_map(|(id, node)| (node.label() == Some(label)).then_some(id))
                    .with_context(|| format!("缺少操作 {label}"))?;
                frame(vec![egui::Event::AccessKitActionRequest(
                    egui::accesskit::ActionRequest {
                        action: egui::accesskit::Action::Click,
                        target,
                        data: None,
                    },
                )]);
                Ok(())
            };
        app.skill_link.as_mut().unwrap().url = "https://example.org/note/SKILL.md".into();
        click(&mut app, "读取预览", App::skill_link_window)?;
        let state = app.skill_link.as_mut().unwrap();
        assert!(
            state
                .error
                .as_ref()
                .is_some_and(|error| error.contains("GitHub"))
        );
        assert!(state.job.is_none());

        let source = temp.path().join("SKILL.md");
        let document = "---\nname: note\ndescription: Organize notes\n---\nReviewed instructions.";
        fs::write(&source, document)?;
        let mut preview = market::inspect_skill(&source)?;
        let source_url = format!(
            "https://github.com/example/skills/tree/{}/note",
            "a".repeat(40)
        );
        let update_url = "https://github.com/example/skills/tree/main/note";
        preview.github = Some(market::GithubSource {
            source: source_url.clone(),
            update_source: Some(update_url.into()),
        });
        state.job = Some(
            app.runtime
                .spawn(async move { Ok(Read::Skill(Box::new(preview))) }),
        );
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.skill_preview.is_none() && Instant::now() < deadline {
            let _ = ctx.run(Default::default(), |ctx| app.skill_link_window(ctx));
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(app.skill_preview.is_some());
        let installed = app.root.join("plugins/note/SKILL.md");
        assert!(!installed.exists());
        fs::write(&source, b"changed after preview")?;
        click(&mut app, "导入", App::skill_preview_window)?;
        assert_eq!(fs::read_to_string(installed)?, document);
        assert_eq!(app.workflows[0].id, "note");
        app.open_skill_link(Some("note"));
        let state = app.skill_link.as_ref().context("缺少 GitHub 更新窗口")?;
        assert_eq!(state.url, update_url);
        assert!(state.sources.is_none());
        assert_eq!(
            state.installed.as_ref().map(|(source, _)| source),
            Some(&source_url)
        );
        Ok(())
    }
}
