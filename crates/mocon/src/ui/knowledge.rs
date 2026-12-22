use super::egui::{self, RichText, TextEdit, Ui};
use super::{App, Citation, Page, card, heading, settings};
use crate::{
    plugins::{
        knowledge::{Options, Plugin, Question, question_model},
        wiki,
    },
    run::{
        self,
        knowledge_review::{BodyStatus, Checks, ClaimCheck, Mode, Report, Review, SourceStatus},
        memory_review::Relation,
    },
    store::{
        History,
        knowledge::{Edit, Evidence, Page as KnowledgePage, ResolutionChoice, ResolutionEdit, Summary},
    },
};
use std::{path::Path, time::Duration};
use tokio::{runtime::Runtime, task::JoinHandle};

#[derive(Default)]
pub(super) struct State {
    query: String,
    issues_only: bool,
    before: Option<i64>,
    active: Option<i64>,
    editor: Option<Editor>,
    confirming_remove: Option<i64>,
    question: Option<(i64, String)>,
    review: Option<JoinHandle<anyhow::Result<Report>>>,
    resolution_preview: Option<(i64, i64, ClaimCheck)>,
    resolution_save: Option<JoinHandle<anyhow::Result<()>>>,
    pages: Option<(PageQuery, PageLoad)>,
    config: Option<JoinHandle<anyhow::Result<Plugin>>>,
}

#[derive(Clone, PartialEq, Eq)]
struct PageQuery {
    query: String,
    before: Option<i64>,
    issues_only: bool,
    version: i64,
}

enum PageLoad {
    Loading(JoinHandle<anyhow::Result<Vec<Summary>>>),
    Ready(anyhow::Result<Vec<Summary>>),
}

impl State {
    pub(super) fn options(&self, ui: &mut Ui, previous: Options, writable: bool) -> Option<Options> {
        let mut options = previous;
        let editable = writable && self.config.is_none();
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled(editable, egui::Checkbox::new(&mut options.review, "启用知识页复核"));
            ui.add_enabled(
                editable,
                egui::Checkbox::new(&mut options.archive_answers, "允许归档普通答复"),
            );
            if self.config.is_some() {
                ui.spinner();
            }
        });
        (editable && options != previous).then_some(options)
    }

    pub(super) fn clear_review(&mut self) {
        if let Some(task) = self.review.take() {
            task.abort();
        }
    }

    pub(super) fn disable_review(&mut self) {
        self.clear_review();
        self.resolution_preview = None;
        if std::mem::take(&mut self.issues_only) {
            self.before = None;
        }
    }

    fn pages(
        &mut self,
        ui: &mut Ui,
        runtime: &Runtime,
        path: &Path,
        key: PageQuery,
    ) -> Option<&anyhow::Result<Vec<Summary>>> {
        if let Some((_, PageLoad::Loading(task))) = &self.pages
            && !task.is_finished()
        {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
            return None;
        }
        if self.pages.as_ref().is_none_or(|(old, _)| old != &key) {
            let path = path.to_owned();
            let query = key.clone();
            let task = runtime.spawn_blocking(move || {
                History::open_read_only(&path)?.knowledge_pages(
                    &query.query, query.before, 21, query.issues_only,
                )
            });
            self.pages = Some((key, PageLoad::Loading(task)));
            ui.ctx().request_repaint_after(Duration::from_millis(100));
            return None;
        }
        let (_, load) = self.pages.as_mut().unwrap();
        if let PageLoad::Loading(task) = load {
            *load = PageLoad::Ready(
                runtime.block_on(task).map_err(anyhow::Error::from).and_then(|result| result),
            );
        }
        match load {
            PageLoad::Ready(result) => Some(result),
            PageLoad::Loading(_) => None,
        }
    }
}

struct Editor {
    revision: i64,
    title: String,
    notes: String,
    tags: String,
    links: Vec<Summary>,
    find: String,
}

fn relation_map(ui: &mut Ui, page: &KnowledgePage) -> Option<i64> {
    let rows = page.links.len().max(page.backlinks.len());
    if rows == 0 {
        return None;
    }
    let mut selected = None;
    card(ui, |ui| {
        ui.strong("关联知识页");
        ui.add_space(6.0);
        // ponytail: use a list where there is too little space to show the link directions clearly.
        if ui.available_width() < 490.0 || rows > 6 {
            for (direction, links) in [("引用本页", &page.backlinks), ("本页引用", &page.links)] {
                if !links.is_empty() {
                    ui.label(RichText::new(direction).color(crate::ui::theme::muted()));
                    ui.horizontal_wrapped(|ui| {
                        for link in links {
                            if ui.button(&link.title).clicked() {
                                selected = Some(link.id);
                            }
                        }
                    });
                }
            }
            return;
        }
        ui.scope(|ui| {
            const NODE_HEIGHT: f32 = 34.0;
            ui.spacing_mut().item_spacing = egui::vec2(26.0, 6.0);
            let (incoming, center, outgoing) = ui.columns(3, |columns| {
                let mut nodes = |ui: &mut Ui, direction, links: &[Summary]| {
                    let mut rects = Vec::with_capacity(links.len());
                    if !links.is_empty() {
                        ui.label(RichText::new(direction).color(crate::ui::theme::muted()));
                    }
                    for link in links {
                        let button = ui.add(
                            egui::Button::new(&link.title)
                                .truncate()
                                .min_size(egui::vec2(ui.available_width(), NODE_HEIGHT)),
                        );
                        button.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::WidgetType::Button,
                                true,
                                format!("{direction} · {}", link.title),
                            )
                        });
                        rects.push(button.rect);
                        if button.on_hover_text(&link.title).clicked() {
                            selected = Some(link.id);
                        }
                    }
                    rects
                };
                let incoming = nodes(&mut columns[0], "引用本页", &page.backlinks);
                let center = &mut columns[1];
                center.label(RichText::new("当前页").color(crate::ui::theme::muted()));
                center.add_space((rows - 1) as f32 * (NODE_HEIGHT + 6.0) * 0.5);
                let center = egui::Frame::new()
                    .fill(crate::ui::theme::tint())
                    .corner_radius(7)
                    .inner_margin(8)
                    .show(center, |ui| {
                        ui.set_width(ui.available_width());
                        ui.add(
                            egui::Label::new(RichText::new(&page.summary.title).strong().color(crate::ui::theme::accent()))
                                .truncate(),
                        )
                        .on_hover_text(&page.summary.title);
                    })
                    .response
                    .rect;
                let outgoing = nodes(&mut columns[2], "本页引用", &page.links);
                (incoming, center, outgoing)
            });
            for (from, to) in incoming
                .into_iter()
                .map(|node| (node, center))
                .chain(outgoing.into_iter().map(|node| (center, node)))
            {
                let start = from.right_center() + egui::vec2(2.0, 0.0);
                let end = to.left_center() - egui::vec2(2.0, 0.0);
                let middle = (start.x + end.x) * 0.5;
                let painter = ui.painter();
                painter.line(
                    vec![start, egui::pos2(middle, start.y), egui::pos2(middle, end.y), end],
                    egui::Stroke::new(1.0, crate::ui::theme::line()),
                );
                painter.line(
                    vec![end - egui::vec2(5.0, 3.0), end, end - egui::vec2(5.0, -3.0)],
                    egui::Stroke::new(1.0, crate::ui::theme::muted()),
                );
            }
        });
    });
    selected
}

impl App {
    pub(super) fn apply_knowledge_plugin(&mut self, plugin: Option<Plugin>) {
        self.knowledge_plugin = plugin;
        if !self.knowledge_review_enabled() {
            self.knowledge.disable_review();
        }
        if self.knowledge_plugin.is_none() {
            self.knowledge = Default::default();
            if self.page == Page::Knowledge {
                self.page = Page::Plugins;
            }
        }
    }

    pub(super) fn knowledge_review_enabled(&self) -> bool {
        self.knowledge_plugin
            .as_ref()
            .is_some_and(|plugin| plugin.options.review)
    }

    pub(super) fn configure_knowledge(&mut self, ctx: &egui::Context, options: Options) {
        let Some(mut plugin) = self.knowledge_plugin.clone() else {
            return;
        };
        if let Some(home) = self.devices.local_home() {
            self.knowledge.config = Some(self.runtime.spawn(async move {
                home.configure_knowledge(plugin, options).await
            }));
            ctx.request_repaint_after(Duration::from_millis(100));
        } else if self.execution_lock.is_some() {
            let result = plugin.save(options).map(|()| plugin);
            self.finish_knowledge_options(result);
        }
    }

    pub(super) fn poll_knowledge_options(&mut self, ctx: &egui::Context) {
        let Some(config) = &self.knowledge.config else {
            return;
        };
        if !config.is_finished() {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        let config = self.knowledge.config.take().unwrap();
        let result = self
            .runtime
            .block_on(config)
            .map_err(anyhow::Error::from)
            .and_then(|result| result);
        self.finish_knowledge_options(result);
    }

    fn finish_knowledge_options(&mut self, result: anyhow::Result<Plugin>) {
        match result {
            Ok(plugin) => {
                self.apply_knowledge_plugin(Some(plugin));
                self.notice = Some(("已保存知识页设置".into(), false));
            }
            Err(error) => self.fail("无法保存知识页设置", error),
        }
    }

    pub(super) fn save_knowledge(&mut self, record: i64) {
        let Some(plugin) = &self.knowledge_plugin else {
            return;
        };
        match self
            .history
            .promote_knowledge(record, plugin.options.archive_answers)
        {
            Ok(id) => {
                self.page = Page::Knowledge;
                self.open_knowledge(Some(id));
                self.notice = Some(("知识页已保存".into(), false));
            }
            Err(error) => self.fail("无法保存知识页", error),
        }
    }

    pub(super) fn open_knowledge(&mut self, id: Option<i64>) {
        self.knowledge.clear_review();
        self.knowledge.pages = None;
        self.knowledge.active = id;
        self.knowledge.editor = None;
        self.knowledge.confirming_remove = None;
        self.knowledge.question = None;
        self.knowledge.resolution_preview = None;
    }

    pub(super) fn show_knowledge(&mut self, ui: &mut Ui) {
        settings(ui, |ui| {
            if let Some(id) = self.knowledge.active {
                if self.knowledge.editor.is_none() && ui.button("知识页列表").clicked() {
                    self.open_knowledge(None);
                    return;
                }
                match self.history.knowledge_page(id) {
                    Ok(Some(page)) => self.show_knowledge_page(ui, page),
                    Ok(None) => {
                        ui.label("此知识页已移除");
                    }
                    Err(error) => {
                        ui.label(RichText::new(format!("无法读取知识页 · {error:#}")).color(crate::ui::theme::red()));
                    }
                }
            } else {
                let label = ui.label("搜索知识页");
                if ui
                    .text_edit_singleline(&mut self.knowledge.query)
                    .labelled_by(label.id)
                    .changed()
                {
                    self.knowledge.before = None;
                }
                if self.knowledge_review_enabled()
                    && ui.checkbox(&mut self.knowledge.issues_only, "只看复核异常").changed()
                {
                    self.knowledge.before = None;
                }
                let issues_only = self.knowledge_review_enabled() && self.knowledge.issues_only;
                let version = match self.history.data_version() {
                    Ok(version) => version,
                    Err(error) => {
                        ui.label(RichText::new(format!("无法读取知识页 · {error:#}")).color(crate::ui::theme::red()));
                        return;
                    }
                };
                let mut before = self.knowledge.before;
                let no_query = self.knowledge.query.trim().is_empty();
                let mut open = None;
                let key = PageQuery {
                    query: self.knowledge.query.trim().to_owned(),
                    before,
                    issues_only,
                    version,
                };
                let Some(result) = self.knowledge.pages(ui, &self.runtime, &self.history_path, key) else {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("正在搜索知识页…");
                    });
                    return;
                };
                match result {
                    Ok(rows) => {
                        if rows.is_empty() {
                            ui.label(
                                RichText::new(if issues_only {
                                    "没有匹配的复核异常。关闭筛选可查看所有知识页。"
                                } else if no_query {
                                    if self.knowledge_plugin.as_ref().is_some_and(|plugin| plugin.options.archive_answers) {
                                        "可从对话的回复操作保存知识页"
                                    } else {
                                        "可从已核对的研究回复保存知识页"
                                    }
                                } else {
                                    "没有匹配的知识页"
                                })
                                .color(crate::ui::theme::muted()),
                            );
                        }
                        for item in rows.iter().take(20) {
                            ui.horizontal_wrapped(|ui| {
                                if ui.button(&item.title).clicked() {
                                    open = Some(item.id);
                                }
                                if !item.tags.is_empty() {
                                    ui.label(RichText::new(item.tags.join(" · ")).color(crate::ui::theme::muted()));
                                }
                            });
                            if let Some(text) = &item.matched_text {
                                ui.label(RichText::new(text).color(crate::ui::theme::muted()));
                            }
                        }
                        ui.horizontal(|ui| {
                            if rows.len() > 20 && ui.button("更早的知识页").clicked() {
                                before = Some(rows[19].id);
                            }
                            if before.is_some() && ui.button("回到最新").clicked()
                            {
                                before = None;
                            }
                        });
                    }
                    Err(error) => {
                        ui.label(RichText::new(format!("无法读取知识页 · {error:#}")).color(crate::ui::theme::red()));
                        if ui.button("重试").clicked() {
                            self.knowledge.pages = None;
                        }
                    }
                }
                self.knowledge.before = before;
                if let Some(id) = open {
                    self.open_knowledge(Some(id));
                }
            }
        });
    }

    fn show_knowledge_page(&mut self, ui: &mut Ui, page: KnowledgePage) {
        let id = page.summary.id;
        if self.knowledge.editor.is_some() {
            self.show_knowledge_editor(ui, id);
            return;
        }
        ui.label(heading(&page.summary.title, 22.0));
        let tag = ui
            .horizontal_wrapped(|ui| {
                let mut selected = None;
                for tag in &page.summary.tags {
                    if ui.button(format!("#{tag}")).clicked() {
                        selected = Some(tag);
                    }
                }
                selected
            })
            .inner;
        if let Some(tag) = tag {
            self.knowledge.query = format!("#{tag}");
            self.knowledge.before = None;
            self.open_knowledge(None);
            return;
        }
        let writable = self.execution_lock.is_some();
        let model = self.gateway.as_ref().and_then(|gateway| {
            question_model(gateway, Some(&self.model)).or_else(|| question_model(gateway, None))
        }).map(str::to_owned);
        let can_ask = model.is_some()
            && (self.devices.can_start() || self.devices.can_queue()
                || writable && self.job.is_none() && self.pending_save.is_none());
        let mut open_source = None;
        let mut review = None;
        ui.horizontal_wrapped(|ui| {
            if ui.button("打开原运行").clicked() {
                open_source = Some(None);
            }
            if model.is_some() && ui.button("基于此页提问").clicked() {
                self.knowledge.question = Some((page.summary.revision, String::new()));
            }
            if ui
                .add_enabled(writable, egui::Button::new("编辑"))
                .clicked()
            {
                self.knowledge.confirming_remove = None;
                self.knowledge.editor = Some(Editor {
                    revision: page.summary.revision,
                    title: page.summary.title.clone(),
                    notes: page.notes.clone(),
                    tags: page.summary.tags.join("，"),
                    links: page.links.clone(),
                    find: String::new(),
                });
            }
            if let Some(revision) = self.knowledge.confirming_remove {
                if ui
                    .add_enabled(writable, egui::Button::new("确认移除知识页"))
                    .clicked()
                {
                    match self.history.remove_knowledge(id, revision) {
                        Ok(true) => self.open_knowledge(None),
                        Ok(false) => self.fail("无法移除知识页", "知识页已变更，请重新打开"),
                        Err(error) => self.fail("无法移除知识页", error),
                    }
                }
                if ui.button("取消").clicked() {
                    self.knowledge.confirming_remove = None;
                }
            } else if ui
                .add_enabled(writable, egui::Button::new("移除"))
                .clicked()
            {
                self.knowledge.confirming_remove = Some(page.summary.revision);
            }
        });
        if let Some((revision, text)) = &mut self.knowledge.question {
            if *revision != page.summary.revision {
                self.knowledge.question = None;
                self.fail("请重新提问", "知识页已更新");
            } else {
                let label = ui.label("问题");
                ui.add(TextEdit::multiline(text).desired_rows(2).desired_width(f32::INFINITY))
                    .labelled_by(label.id);
                let (send, cancel) = ui.horizontal(|ui| {
                    (ui.add_enabled(can_ask && !text.trim().is_empty(), egui::Button::new("发送")).clicked(),
                     ui.button("取消").clicked())
                }).inner;
                if send {
                    let question = Question { revision: *revision, text: text.clone(), model };
                    if self.devices.sharing() {
                        self.ask_shared_knowledge(ui.ctx(), id, question);
                    } else {
                        let started = (|| {
                            let gateway = self.gateway.as_ref().ok_or_else(|| anyhow::anyhow!("请先配置模型"))?;
                            let run = question.prepare(&self.history, &self.history_path, gateway, id)?
                                .ok_or_else(|| anyhow::anyhow!("知识页已变更或移除，请重新打开"))?;
                            self.launch_run(ui.ctx(), run, None, Default::default(), true)
                        })();
                        match started {
                            Ok(()) => self.knowledge.question = None,
                            Err(error) => self.fail("无法提交知识页提问", error),
                        }
                    }
                } else if cancel {
                    self.knowledge.question = None;
                }
                if self.page != Page::Knowledge {
                    return;
                }
            }
        }
        if self.knowledge_review_enabled() && page.answer.is_none() {
            let checking = self.knowledge.review.is_some();
            let mut schedule = false;
            ui.horizontal_wrapped(|ui| {
                if page.has_web_sources() {
                    if ui
                        .add_enabled(writable && !checking, egui::Button::new("复核网页引文"))
                        .clicked()
                    {
                        review = Some(Mode::Sources);
                    }
                    if self.scheduler.is_some() {
                        schedule = ui.add_enabled(
                            writable || self.devices.local_home().is_some(),
                            egui::Button::new("定时复核"),
                        ).clicked();
                    }
                }
                let label = if self.model.is_empty() {
                    "核对页面结论".into()
                } else {
                    format!("用 {} 核对页面结论", self.model)
                };
                if ui
                    .add_enabled(writable && !checking, egui::Button::new(label))
                    .on_hover_text("优先与关联页和同名页对照。相异结论交给所选模型核对。")
                    .clicked()
                {
                    review = Some(Mode::Claims);
                }
            });
            if schedule {
                self.open_knowledge_review_schedule(&page.summary);
                return;
            }
            self.show_knowledge_reviews(ui, &page.summary);
            self.show_resolution_preview(ui, &page.summary);
        }
        self.show_knowledge_resolutions(ui, &page);
        if !page.notes.is_empty() {
            card(ui, |ui| {
                ui.strong("备注");
                ui.label(&page.notes);
            });
        }
        if let Some(related) = relation_map(ui, &page) {
            self.open_knowledge(Some(related));
            ui.ctx().request_repaint();
            return;
        }
        if let Some(answer) = &page.answer {
            card(ui, |ui| {
                ui.strong("原答复");
                if let Some(reference) = super::render_markdown(ui, &mut self.markdown, answer) {
                    open_source = Some(Some(reference));
                }
            });
        }
        for (index, finding) in page.report.findings.iter().enumerate() {
            ui.push_id(index, |ui| {
                card(ui, |ui| {
                    ui.strong(&finding.claim);
                    if finding.kind == "inference" {
                        ui.label(RichText::new("推断").color(crate::ui::theme::muted()));
                    }
                    for (label, evidence) in [
                        ("依据", &finding.evidence),
                        ("反证", &finding.counterevidence),
                    ] {
                        if !evidence.is_empty() {
                            egui::CollapsingHeader::new(format!("{label} · {}", evidence.len()))
                                .show(ui, |ui| {
                                    for item in evidence {
                                        if let Some(reference) = evidence_row(ui, item) {
                                            open_source = Some(Some(reference));
                                        }
                                    }
                                });
                        }
                    }
                })
            });
        }
        if !page.report.open_questions.is_empty() {
            ui.strong("待确认");
            for question in &page.report.open_questions {
                ui.label(question);
            }
        }
        if let Some(reference) = open_source {
            match self.history.source_task(page.summary.turn) {
                Ok(task) => {
                    self.open_saved_run(task, page.summary.turn);
                    if let Some(citation) = reference {
                        self.open_citation(ui.ctx(), page.summary.turn, citation);
                    }
                }
                Err(error) => self.fail("无法打开原运行", error),
            }
        }
        if let Some(mode) = review {
            self.start_knowledge_review(ui.ctx(), page, mode);
        }
    }

    fn start_knowledge_review(&mut self, ctx: &egui::Context, page: KnowledgePage, mode: Mode) {
        match Review::prepare(&self.history, page, mode) {
            Ok(review) => {
                let model = match mode {
                    Mode::Sources => None,
                    Mode::Claims => self.gateway.clone().map(|gateway| {
                        let model = if gateway.routes().contains_key(&self.model) {
                            self.model.clone()
                        } else {
                            gateway.default_route().into()
                        };
                        (gateway, model)
                    }),
                };
                let wake = ctx.clone();
                self.knowledge.review = Some(self.runtime.spawn(async move {
                    let result = review.run(model).await;
                    wake.request_repaint();
                    result
                }));
            }
            Err(error) => self.fail("无法开始知识页复核", error),
        }
    }

    fn show_knowledge_reviews(&mut self, ui: &mut Ui, page: &Summary) {
        let id = page.id;
        if self
            .knowledge
            .review
            .as_ref()
            .is_some_and(JoinHandle::is_finished)
            && let Some(task) = self.knowledge.review.take()
        {
            match self
                .runtime
                .block_on(task)
                .map_err(anyhow::Error::from)
                .and_then(|result| result)
                .and_then(|report| self.history.save_knowledge_review(&report))
            {
                Ok(true) => self.notice = Some(("复核结果已保存".into(), false)),
                Ok(false) => self.fail("复核结果已过期", "知识页已修改或移除，请重新复核"),
                Err(error) => self.fail("知识页复核失败", error),
            }
        }
        if self.knowledge.review.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("正在复核知识页");
                if ui.button("取消复核").clicked() {
                    self.knowledge.clear_review();
                }
            });
        }
        let reports = match self.history.knowledge_reviews(id) {
            Ok(reports) => reports,
            Err(error) => {
                ui.label(RichText::new(format!("无法读取复核结果 · {error:#}")).color(crate::ui::theme::red()));
                return;
            }
        };
        let mut target = None;
        let editable = self.can_resolve_knowledge();
        for report in &reports {
            let title = match report.result {
                Checks::Sources { .. } => "最近网页引文复核",
                Checks::Claims { .. } => "最近结论对照",
            };
            egui::CollapsingHeader::new(title)
                .id_salt((id, report.mode()))
                .show(ui, |ui| {
                    if let Ok(time) = jiff::Timestamp::from_second(report.checked_at) {
                        ui.label(
                            time.to_zoned(jiff::tz::TimeZone::system())
                                .strftime("%Y-%m-%d %H:%M")
                                .to_string(),
                        );
                    }
                    match &report.result {
                        Checks::Sources { sources, skipped } => {
                            ui.label(format!("检查了 {} 个网页来源", sources.len()));
                            if *skipped > 0 {
                                ui.label(format!("还有 {skipped} 个来源待复核"));
                            }
                            for source in sources {
                                let status = match source.body_status {
                                    BodyStatus::Unchanged => "正文与存档一致",
                                    BodyStatus::Changed => "正文与存档有差异",
                                    BodyStatus::Inconclusive => "正文暂无法完整对照",
                                    BodyStatus::Unavailable => "网页不可读",
                                };
                                ui.horizontal_wrapped(|ui| {
                                    if url::Url::parse(&source.url)
                                        .is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
                                    {
                                        ui.hyperlink_to(&source.url, &source.url);
                                    }
                                    ui.label(status);
                                });
                                for check in &source.quotes {
                                    let status = match check.status {
                                        SourceStatus::Present => "仍可找到原引文",
                                        SourceStatus::Missing => "完整正文中未找到原引文",
                                        SourceStatus::Inconclusive => "正文不完整，待人工确认",
                                        SourceStatus::Unavailable => "网页不可读",
                                    };
                                    ui.label(format!("{status} · {}", check.quote));
                                }
                            }
                        }
                        Checks::Claims { checked, findings } => {
                            ui.label(format!("对照了 {checked} 个知识页"));
                            if findings.is_empty() {
                                ui.label("没有待处理的重复或冲突线索");
                            }
                            for item in findings {
                                ui.separator();
                                if ui.button(&item.page.title).clicked() {
                                    target = Some(item.page.id);
                                }
                                ui.strong(match item.relation {
                                    Relation::Duplicate => "结论可能重复",
                                    Relation::Conflict => "结论可能冲突",
                                });
                                ui.label(format!("本页 · {}", item.subject_claim));
                                ui.label(format!("对照页 · {}", item.candidate_claim));
                                if matches!(item.relation, Relation::Conflict)
                                    && ui.add_enabled(editable, egui::Button::new("比较并选用结论")).clicked()
                                {
                                    self.knowledge.resolution_preview = Some((page.revision, report.checked_at, item.clone()));
                                }
                            }
                        }
                    }
                });
        }
        if let Some(id) = target {
            self.open_knowledge(Some(id));
        }
    }

    fn can_resolve_knowledge(&self) -> bool {
        self.knowledge_review_enabled() && self.knowledge.resolution_save.is_none()
            && (self.execution_lock.is_some() || self.devices.local_home().is_some())
    }

    fn show_resolution_preview(&mut self, ui: &mut Ui, page: &Summary) {
        let Some((revision, checked_at, check)) = self.knowledge.resolution_preview.as_ref() else { return };
        let editable = self.can_resolve_knowledge() && *revision == page.revision;
        let mut edit = None;
        let mut cancel = false;
        card(ui, |ui| {
            ui.label(heading("选用复核结论", 16.0));
            ui.label(format!("本页 · {}", check.subject_claim));
            ui.label(format!("{} · {}", check.page.title, check.candidate_claim));
            if *revision != page.revision {
                ui.label(RichText::new("本页已更新，请重新打开冲突比较。").color(crate::ui::theme::red()));
            }
            ui.horizontal_wrapped(|ui| {
                for (label, choice) in [("采用本页结论", ResolutionChoice::ThisPage),
                    ("采用对照页结论", ResolutionChoice::ComparedPage)]
                {
                    if ui.add_enabled(editable, egui::Button::new(label)).clicked() {
                        edit = Some(ResolutionEdit::Adopt {
                            checked_at: *checked_at,
                            page_id: check.page.id,
                            page_revision: check.page.revision,
                            subject_claim: check.subject_claim.clone(),
                            candidate_claim: check.candidate_claim.clone(),
                            choice,
                        });
                    }
                }
                cancel = ui.button("取消").clicked();
            });
        });
        if let Some(edit) = edit {
            self.save_knowledge_resolution(ui.ctx(), page, edit);
        } else if cancel {
            self.knowledge.resolution_preview = None;
        }
    }

    fn show_knowledge_resolutions(&mut self, ui: &mut Ui, page: &KnowledgePage) {
        if self.knowledge.resolution_save.is_some() {
            ui.label(RichText::new("正在保存复核结论…").color(crate::ui::theme::muted()));
        }
        if page.resolutions.is_empty() {
            return;
        }
        let mut edit = None;
        let mut source = None;
        card(ui, |ui| {
            ui.label(heading("已复核结论", 16.0));
            for (index, item) in page.resolutions.iter().enumerate() {
                ui.push_id(index, |ui| {
                    ui.strong(item.conclusion());
                    ui.label(format!("原结论 · {}", item.subject_claim));
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(format!("{} · 修订 {}", item.page.title, item.page.revision)).clicked() {
                            source = Some(item.page.id);
                        }
                        if ui.add_enabled(self.can_resolve_knowledge(), egui::Button::new("撤销采用")).clicked() {
                            edit = Some(ResolutionEdit::Revoke { index });
                        }
                    });
                });
            }
        });
        if let Some(edit) = edit {
            self.save_knowledge_resolution(ui.ctx(), &page.summary, edit);
        } else if let Some(id) = source {
            self.open_knowledge(Some(id));
        }
    }

    fn save_knowledge_resolution(&mut self, ctx: &egui::Context, page: &Summary, edit: ResolutionEdit) {
        if !self.can_resolve_knowledge() {
            return;
        }
        let (id, revision) = (page.id, page.revision);
        if let Some(home) = self.devices.local_home() {
            self.knowledge.resolution_save = Some(self.runtime.spawn(async move {
                home.resolve_knowledge(id, revision, edit).await
            }));
            ctx.request_repaint_after(Duration::from_millis(100));
        } else {
            let result = self.history.resolve_knowledge(id, revision, edit).and_then(|saved| {
                anyhow::ensure!(saved, "知识页或冲突复核已变更，请刷新后重试");
                Ok(())
            });
            self.finish_knowledge_resolution(result);
        }
    }

    pub(super) fn poll_knowledge_resolution(&mut self, ctx: &egui::Context) {
        let Some(task) = &self.knowledge.resolution_save else { return };
        if !task.is_finished() {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        let task = self.knowledge.resolution_save.take().unwrap();
        let result = self.runtime.block_on(task).map_err(anyhow::Error::from).and_then(|result| result);
        self.finish_knowledge_resolution(result);
    }

    fn finish_knowledge_resolution(&mut self, result: anyhow::Result<()>) {
        match result {
            Ok(()) => {
                self.knowledge.resolution_preview = None;
                self.knowledge.pages = None;
                self.notice = Some(("复核结论已更新".into(), false));
            }
            Err(error) => self.fail("无法更新复核结论", error),
        }
    }

    fn show_knowledge_editor(&mut self, ui: &mut Ui, id: i64) {
        let editor = self
            .knowledge
            .editor
            .as_mut()
            .expect("knowledge editor is open");
        let title = ui.label("标题");
        ui.text_edit_singleline(&mut editor.title)
            .labelled_by(title.id);
        let notes = ui.label("备注");
        ui.add(
            TextEdit::multiline(&mut editor.notes)
                .desired_rows(5)
                .desired_width(f32::INFINITY),
        )
        .labelled_by(notes.id);
        let tags = ui.label("标签（用逗号分隔）");
        ui.text_edit_singleline(&mut editor.tags)
            .labelled_by(tags.id);
        let label = ui.label("查找可关联的知识页");
        ui.text_edit_singleline(&mut editor.find)
            .labelled_by(label.id);
        ui.horizontal_wrapped(|ui| {
            editor
                .links
                .retain(|link| !ui.button(format!("移除关联 · {}", link.title)).clicked())
        });
        if !editor.find.trim().is_empty() {
            match self.history.knowledge_pages(&editor.find, None, 10, false) {
                Ok(rows) => {
                    for item in rows {
                        if item.id != id
                            && !editor.links.iter().any(|link| link.id == item.id)
                            && ui.button(format!("关联 · {}", item.title)).clicked()
                        {
                            editor.links.push(item);
                        }
                    }
                }
                Err(error) => {
                    ui.label(RichText::new(format!("无法搜索关联页 · {error:#}")).color(crate::ui::theme::red()));
                }
            }
        }
        let (save, cancel) = ui
            .horizontal(|ui| {
                (
                    ui.add_enabled(self.execution_lock.is_some(), egui::Button::new("保存修改"))
                        .clicked(),
                    ui.button("取消").clicked(),
                )
            })
            .inner;
        if save {
            let edit = Edit {
                revision: editor.revision,
                title: editor.title.clone(),
                notes: editor.notes.clone(),
                tags: Some(
                    editor
                        .tags
                        .split([',', '，'])
                        .map(str::trim)
                        .filter(|tag| !tag.is_empty())
                        .map(str::to_owned)
                        .collect(),
                ),
                links: editor.links.iter().map(|link| link.id).collect(),
            };
            match self.history.edit_knowledge(id, &edit) {
                Ok(true) => {
                    self.knowledge.editor = None;
                    self.notice = Some(("知识页已更新".into(), false));
                }
                Ok(false) => self.fail("无法保存知识页", "知识页已变更，请重新打开"),
                Err(error) => self.fail("无法保存知识页", error),
            }
        } else if cancel {
            self.knowledge.editor = None;
        }
    }
}

fn evidence_row(ui: &mut Ui, item: &Evidence) -> Option<Citation> {
    ui.label(&item.quote);
    let label = if item.from_line == item.to_line {
        format!("{} · 第 {} 行", item.name, item.from_line)
    } else {
        format!("{} · 第 {}–{} 行", item.name, item.from_line, item.to_line)
    };
    let citation = item.reference.as_deref().and_then(|reference| {
        run::attachment_citation(reference)
            .map(|(index, line)| Citation::Attachment(index, line))
            .or_else(|| run::project_citation(reference).map(Citation::Project))
            .or_else(|| wiki::Reference::parse(reference).map(Citation::Wiki))
    });
    if let Some(citation) = citation {
        if ui.link(label).clicked() {
            return Some(citation);
        }
    } else if let Some(url) = item.url.as_deref().filter(|raw| {
        url::Url::parse(raw).is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
    }) {
        ui.hyperlink_to(label, url);
    } else {
        ui.label(RichText::new(label).color(crate::ui::theme::muted()));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::{Context, Result};

    #[test]
    fn knowledge_relationship_nodes_open_the_correct_page_at_both_widths() -> Result<()> {
        let summary = |id, title: &str| Summary {
            id,
            turn: id,
            title: title.into(),
            revision: 1,
            updated_at: 0,
            tags: Vec::new(),
            matched_text: None,
        };
        let page = KnowledgePage {
            summary: summary(1, "验收结论"),
            notes: String::new(),
            report: Default::default(),
            answer: None,
            links: vec![summary(2, "原始记录")],
            backlinks: vec![summary(3, "复检周报")],
            resolutions: Vec::new(),
        };
        for (width, name) in [(720.0, "本页引用 · 原始记录"), (360.0, "原始记录")] {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            let frame = |events| {
                let mut opened = None;
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, 640.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            opened = relation_map(ui, &page);
                        });
                    },
                );
                (opened, output.platform_output.accesskit_update)
            };
            let (_, nodes) = frame(Vec::new());
            let nodes = nodes.context("未生成无障碍树")?.nodes;
            let (target, node) = nodes
                .iter()
                .find(|(_, node)| node.label() == Some(name))
                .context("关联页按钮不可用")?;
            assert_eq!(node.role(), egui::accesskit::Role::Button);
            if width > 490.0 {
                let incoming = nodes
                    .iter()
                    .find(|(_, node)| node.label() == Some("引用本页 · 复检周报"))
                    .context("缺少引用本页的节点")?;
                assert!(
                    incoming.1.bounds().context("缺少左列位置")?.x1
                        < node.bounds().context("缺少右列位置")?.x0
                );
            }
            let (opened, _) = frame(vec![egui::Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    action: egui::accesskit::Action::Click,
                    target: *target,
                    data: None,
                },
            )]);
            assert_eq!(opened, Some(2));
        }
        Ok(())
    }
}
