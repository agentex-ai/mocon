use super::{
    App,
    Citation,
    DETAIL_SIZE,
    PreviewSource,
    RichText,
    Ui,
    card,
    egui,
    quiet_action,
    settings,
};
use crate::{
    run::{RunStatus, Turn, memory_review::{self, Report}},
    store::{History, Memory, MemoryRef, Record, memory::Candidates},
};
use anyhow::{Context, Result};
use std::time::Duration;
use tokio::task::JoinHandle;

pub(super) enum ReviewState {
    Running(JoinHandle<Result<memory_review::Report>>),
    Ready(Report, bool),
}

#[derive(Default)]
pub(super) struct CandidateSearch {
    phrase: String,
    before: Option<i64>,
    page: Option<Result<Candidates>>,
    request: Option<JoinHandle<Result<Candidates>>>,
}

pub(super) struct Editor {
    turn: i64,
    workflow: String,
    reply: String,
    line: usize,
    text: String,
    existing: Option<MemoryRef>,
}

impl App {
    fn memory_scope_enabled(&self, id: &str) -> bool {
        self.memory
            && self
                .workflows
                .iter()
                .any(|workflow| workflow.id == id && workflow.memory)
    }

    pub(super) fn memory_scope_for<'a>(&self, turn: &'a Turn) -> Option<&'a str> {
        turn.workflow_id
            .as_deref()
            .filter(|id| self.memory_scope_enabled(id))
    }

    pub(super) fn can_remember(&self, turn: &Turn) -> bool {
        matches!(turn.status, RunStatus::Complete)
            && !turn.reply.trim().is_empty()
            && turn
                .workflow_id
                .as_deref()
                .is_some_and(|id| self.memory_scope_enabled(id))
    }

    fn prepare_memory_editor(&self, turn: i64, existing: Option<&Memory>) -> Result<Editor> {
        let record = self.history.turn(turn)?;
        anyhow::ensure!(
            self.can_remember(&record.turn),
            "来源工作流未启用记忆或运行未完成"
        );
        let line = match existing {
            Some(note) => note.line,
            None => {
                record
                    .turn
                    .reply
                    .lines()
                    .position(|line| !line.trim().is_empty())
                    .context("这次运行没有可引用的正文")?
                    + 1
            }
        };
        Ok(Editor {
            turn,
            workflow: record.turn.workflow_id.context("来源工作流已不可用")?,
            reply: record.turn.reply,
            line,
            text: existing.map_or_else(String::new, |note| note.text.clone()),
            existing: existing.map(|note| note.reference),
        })
    }

    pub(super) fn start_memory_editor(&mut self, turn: i64) {
        match self.prepare_memory_editor(turn, None) {
            Ok(editor) => self.memory_editor = Some(editor),
            Err(err) => self.fail("无法保存工作流记忆", err),
        }
    }

    pub(super) fn show_memory_editor(&mut self, ctx: &egui::Context) {
        let Some(mut editor) = self.memory_editor.take() else {
            return;
        };
        let mut open = true;
        let mut save = false;
        let mut cancel = false;
        egui::Window::new("确认工作流记忆")
            .id(egui::Id::new("memory-editor"))
            .open(&mut open)
            .collapsible(false)
            .default_width(440.0)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(format!("适用于 {}", self.workflow_name(&editor.workflow)))
                        .color(crate::ui::theme::muted()),
                );
                ui.horizontal(|ui| {
                    ui.label("来源行");
                    ui.add_enabled(
                        editor.existing.is_none(),
                        egui::DragValue::new(&mut editor.line)
                            .range(1..=editor.reply.lines().count().max(1)),
                    );
                });
                let original =
                    local_search::line_range(&editor.reply, editor.line.saturating_sub(1))
                        .map_or("", |range| &editor.reply[range]);
                let excerpt: String = original.chars().take(500).collect();
                ui.label(RichText::new(&excerpt).color(crate::ui::theme::muted()));
                if ui.button("用选中行填写").clicked() {
                    editor.text.clone_from(&excerpt);
                }
                ui.add(
                    egui::TextEdit::multiline(&mut editor.text)
                        .char_limit(500)
                        .desired_width(f32::INFINITY)
                        .desired_rows(4)
                        .hint_text("写下以后可以复用的约定或经验"),
                );
                ui.horizontal(|ui| {
                    save = ui
                        .add_enabled(
                            self.execution_lock.is_some()
                                && !original.trim().is_empty()
                                && !editor.text.trim().is_empty(),
                            egui::Button::new("确认保存"),
                        )
                        .clicked();
                    cancel = ui.button("取消").clicked();
                });
            });
        if !open || cancel {
            return;
        }
        if save {
            match self.history.save_memory(
                editor.turn,
                editor.line,
                &editor.text,
                &editor.workflow,
                editor.existing.map(|note| note.revision),
            ) {
                Ok(_) => {
                    if let Some(Ok(page)) = &mut self.memory_search.page {
                        page.entries.retain(|note| note.turn != editor.turn || note.line != editor.line);
                    }
                    if let Some(previous) = editor.existing {
                        self.previews
                            .prune_memories(|reference| reference != previous);
                    }
                    self.notice = Some(("工作流记忆已保存".into(), false));
                    return;
                }
                Err(err) => self.fail("无法保存工作流记忆", err),
            }
        }
        self.memory_editor = Some(editor);
    }

    pub(super) fn show_memories(&mut self, ui: &mut Ui) {
        settings(ui, |ui| {
            if self.workflows.iter().any(|workflow| workflow.memory_review) {
                egui::CollapsingHeader::new("从历史查找记忆")
                    .show(ui, |ui| self.show_memory_candidates(ui));
            }
            self.show_memory_review(ui);
            match self.history.memories(self.memory_before) {
                Ok(mut memories) => {
                    let older = memories.len() > 20;
                    memories.truncate(20);
                    if memories.is_empty() {
                        ui.label(RichText::new("从已完成的回复中保存一条工作流记忆").color(crate::ui::theme::muted()));
                    }
                    for note in &memories {
                        card(ui, |ui| {
                            ui.label(&note.text);
                            ui.label(
                                RichText::new(self.workflow_name(&note.workflow))
                                    .size(DETAIL_SIZE)
                                    .color(crate::ui::theme::muted()),
                            );
                            ui.horizontal_wrapped(|ui| {
                                if quiet_action(ui, "查看来源").clicked() {
                                    self.open_saved_run(note.task, note.turn);
                                    self.open_memory_source(ui.ctx(), note);
                                }
                                let review_enabled = self.workflows.iter().any(|workflow| {
                                    workflow.id == note.workflow && workflow.memory_review
                                });
                                if review_enabled && !matches!(self.memory_review, Some(ReviewState::Running(_)))
                                    && quiet_action(ui, "查找同文").clicked()
                                {
                                    match self.history.memory(note.reference)
                                        .and_then(|subject| Report::identical(&self.history, subject.context("记忆已更新")?))
                                    {
                                        Ok(report) => {
                                            self.memory_review = Some(ReviewState::Ready(report, true));
                                            ui.ctx().request_repaint();
                                        }
                                        Err(error) => self.fail("无法查找同文记忆", error),
                                    }
                                }
                                if review_enabled && ui
                                    .add_enabled(
                                        !self.restored
                                            && self.restore.is_none()
                                            && self.gateway.is_some()
                                            && !matches!(
                                                self.memory_review,
                                                Some(ReviewState::Running(_))
                                            ),
                                        egui::Button::new("核对冲突"),
                                    )
                                    .on_hover_text(format!(
                                        "用 {} 核对这条和同工作流最近 {} 条已确认记忆",
                                        self.model,
                                        memory_review::CANDIDATES,
                                    ))
                                    .clicked()
                                {
                                    if let Err(err) = self.start_memory_review(note.reference) {
                                        self.fail("无法复核记忆", err);
                                    }
                                }
                                let writable = self.execution_lock.is_some();
                                if let Some(keeper) = note.merged_into {
                                    ui.label(RichText::new("已合并").color(crate::ui::theme::muted()));
                                    if ui.add_enabled(writable, egui::Button::new("解除合并")).clicked() {
                                        match self.history.unmerge_memory(note.reference, keeper) {
                                            Ok(()) => {
                                                self.clear_memory_review();
                                                self.notice = Some(("已恢复这条记忆的独立召回".into(), false));
                                            }
                                            Err(error) => self.fail("无法解除合并", error),
                                        }
                                    }
                                }
                                if ui
                                    .add_enabled(
                                        writable && self.memory_scope_enabled(&note.workflow),
                                        egui::Button::new("修订"),
                                    )
                                    .clicked()
                                {
                                    self.edit_saved_memory(note);
                                }
                                if ui
                                    .add_enabled(writable, egui::Button::new("撤销"))
                                    .clicked()
                                {
                                    match self.history.revoke_memory(note.reference) {
                                        Ok(()) => self.previews.prune_memories(|reference| {
                                            reference != note.reference
                                        }),
                                        Err(err) => self.fail("无法撤销记忆", err),
                                    }
                                }
                            });
                        });
                        ui.add_space(7.0);
                    }
                    ui.horizontal(|ui| {
                        if self.memory_before.is_some() && ui.button("返回最新").clicked() {
                            self.memory_before = None;
                        }
                        if older && ui.button("更早的记忆").clicked() {
                            self.memory_before = memories.last().map(|note| note.reference.id);
                        }
                    });
                }
                Err(err) => {
                    ui.label(RichText::new(format!("无法读取工作流记忆：{err:#}")).color(crate::ui::theme::red()));
                }
            }
        });
    }

    fn show_memory_candidates(&mut self, ui: &mut Ui) {
        let search = &mut self.memory_search;
        if search.request.as_ref().is_some_and(JoinHandle::is_finished) {
            search.page = Some(self.runtime.block_on(search.request.take().unwrap())
                .map_err(anyhow::Error::from).and_then(|result| result));
        }
        let pending = search.request.is_some();
        let mut submit = None;
        ui.horizontal(|ui| {
            let field = ui.add_enabled(!pending, egui::TextEdit::singleline(&mut search.phrase)
                .hint_text("输入回复中的原文短语").char_limit(96));
            if field.changed() {
                search.page = None;
                search.before = None;
            }
            let can_search = !pending && !search.phrase.trim().is_empty();
            if ui.add_enabled(can_search, egui::Button::new("查找")).clicked()
                || (can_search && field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)))
            {
                submit = Some(None);
            }
        });
        let mut open = None;
        let mut candidate = None;
        if pending {
            ui.spinner();
        } else if let Some(page) = &search.page {
            match page {
                Ok(page) => {
                    if page.entries.is_empty() {
                        ui.label(RichText::new("这一页没有可保存的匹配片段").color(crate::ui::theme::muted()));
                    }
                    for note in &page.entries {
                        ui.label(&note.excerpt);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(format!("{} · 第 {} 行", note.title, note.line))
                                .size(DETAIL_SIZE).color(crate::ui::theme::muted()));
                            if quiet_action(ui, "查看原回复").clicked() {
                                open = Some((note.task, note.turn));
                            }
                            if ui.add_enabled(self.execution_lock.is_some(), egui::Button::new("保存为记忆…")).clicked() {
                                candidate = Some((note.turn, note.line, note.excerpt.trim().to_owned()));
                            }
                        });
                    }
                    ui.horizontal(|ui| {
                        if search.before.is_some() && quiet_action(ui, "返回最新").clicked() {
                            submit = Some(None);
                        }
                        if let Some(cursor) = page.next_before && quiet_action(ui, "查找更早的回复").clicked() {
                            submit = Some(Some(cursor));
                        }
                    });
                }
                Err(error) => { ui.colored_label(crate::ui::theme::red(), error.to_string()); }
            }
        }
        if let Some(before) = submit {
            let phrase = search.phrase.clone();
            let path = self.history_path.clone();
            let workflows = self.workflows.iter().filter(|workflow| workflow.memory_review)
                .map(|workflow| workflow.id.clone()).collect::<Vec<_>>();
            let ctx = ui.ctx().clone();
            search.before = before;
            search.page = None;
            search.request = Some(self.runtime.spawn_blocking(move || {
                let result = History::open_read_only(&path)
                    .and_then(|history| history.memory_candidates(&workflows, &phrase, before));
                ctx.request_repaint();
                result
            }));
        } else if let Some((task, turn)) = open {
            self.open_saved_run(task, turn);
        } else if let Some(note) = candidate {
            self.open_memory_candidate(note);
        }
    }

    fn open_memory_candidate(&mut self, (turn, line, excerpt): (i64, usize, String)) {
        let editor = self.prepare_memory_editor(turn, None).and_then(|mut editor| {
            let original = local_search::line_range(&editor.reply, line - 1)
                .context("来源行已变化，请重新查找")?;
            anyhow::ensure!(editor.reply[original].contains(&excerpt), "来源行已变化，请重新查找");
            editor.line = line;
            editor.text = excerpt;
            Ok(editor)
        });
        match editor {
            Ok(editor) => self.memory_editor = Some(editor),
            Err(error) => self.fail("无法打开记忆候选", error),
        }
    }

    fn edit_saved_memory(&mut self, note: &Memory) {
        match self.prepare_memory_editor(note.turn, Some(note)) {
            Ok(editor) => self.memory_editor = Some(editor),
            Err(err) => self.fail("无法修订记忆", err),
        }
    }

    fn start_memory_review(&mut self, reference: MemoryRef) -> Result<()> {
        let gateway = self.gateway.clone().context("复核需要可用的模型配置")?;
        let subject = self
            .history
            .memory(reference)?
            .context("记忆已修订或撤销，请重新选择")?;
        let review = memory_review::Review::prepare(&self.history, subject)?;
        let model = self.model.clone();
        self.memory_review = Some(ReviewState::Running(
            self.runtime
                .spawn(async move { review.run(&gateway, &model).await }),
        ));
        Ok(())
    }

    pub(super) fn clear_memory_review(&mut self) {
        if let Some(ReviewState::Running(handle)) = self.memory_review.take() {
            handle.abort();
        }
    }

    fn show_memory_review(&mut self, ui: &mut Ui) {
        let Some(state) = self.memory_review.take() else {
            return;
        };
        let (mut report, scroll_to_report) = match state {
            ReviewState::Running(handle) if handle.is_finished() => {
                match self
                    .runtime
                    .block_on(handle)
                    .map_err(anyhow::Error::from)
                    .and_then(|result| result)
                {
                    Ok(report) => (report, true),
                    Err(error) => {
                        self.fail("记忆复核失败", error);
                        return;
                    }
                }
            }
            ReviewState::Running(handle) => {
                if !ui
                    .horizontal(|ui| {
                        ui.label("正在核对同工作流的记忆…");
                        quiet_action(ui, "取消").clicked()
                    })
                    .inner
                {
                    self.memory_review = Some(ReviewState::Running(handle));
                    ui.ctx().request_repaint_after(Duration::from_millis(100));
                } else {
                    handle.abort();
                }
                return;
            }
            ReviewState::Ready(report, scroll) => (report, scroll),
        };
        match report.current(&self.history) {
            Ok(true) => {}
            Ok(false) => {
                self.notice = Some(("被核对的记忆已更新，请重新复核".into(), false));
                return;
            }
            Err(error) => {
                self.fail("无法读取复核结果", error);
                return;
            }
        }
        if scroll_to_report {
            ui.scroll_to_cursor(Some(egui::Align::TOP));
        }
        let mut close = false;
        card(ui, |ui| {
            close = ui
                .horizontal(|ui| {
                    ui.strong(format!("记忆复核 · {} 条结果", report.findings.len()));
                    quiet_action(ui, "关闭").clicked()
                })
                .inner;
            ui.label(&report.subject.text);
            self.review_source_actions(ui, &report.subject);
            if report.findings.is_empty() {
                ui.label(RichText::new("未发现明确重复或冲突").color(crate::ui::theme::muted()));
            }
            for finding in &mut report.findings {
                let identical = finding.candidate.text == report.subject.text;
                ui.separator();
                ui.strong(match finding.relation {
                    memory_review::Relation::Duplicate if identical => "同文重复",
                    memory_review::Relation::Duplicate => "疑似重复",
                    memory_review::Relation::Conflict => "疑似冲突",
                });
                ui.label(&finding.candidate.text);
                self.review_source_actions(ui, &finding.candidate);
                if identical && let Some(keeper) = finding.candidate.merged_into {
                    ui.label(RichText::new(if keeper == report.subject.reference.id {
                        "已合并到本条"
                    } else {
                        "已合并到其他条目"
                    }).color(crate::ui::theme::muted()));
                } else if identical
                    && report.subject.merged_into.is_none()
                    && self.execution_lock.is_some()
                    && quiet_action(ui, "合并到当前条目")
                        .on_hover_text("召回时保留当前条目，两条的原文和旧引用仍可查看")
                        .clicked()
                {
                    match self.history.merge_memory(finding.candidate.reference, report.subject.reference) {
                        Ok(()) => {
                            finding.candidate.merged_into = Some(report.subject.reference.id);
                            self.notice = Some(("记忆已合并".into(), false));
                        }
                        Err(error) => self.fail("无法合并记忆", error),
                    }
                }
            }
        });
        ui.add_space(7.0);
        if !close {
            self.memory_review = Some(ReviewState::Ready(report, false));
        }
    }

    fn review_source_actions(&mut self, ui: &mut Ui, note: &Memory) {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!("{} · 第 {} 行", note.title, note.line))
                    .size(DETAIL_SIZE)
                    .color(crate::ui::theme::muted()),
            );
            if quiet_action(ui, "查看来源").clicked() {
                self.open_saved_run(note.task, note.turn);
                self.open_memory_source(ui.ctx(), note);
            }
            if self.execution_lock.is_some() && quiet_action(ui, "修订").clicked() {
                self.edit_saved_memory(note);
            }
        });
    }

    fn workflow_name<'a>(&'a self, id: &'a str) -> &'a str {
        self.workflows
            .iter()
            .find(|workflow| workflow.id == id)
            .map_or(id, |workflow| workflow.title.as_str())
    }

    pub(super) fn open_memory_citation(
        &mut self,
        ctx: &egui::Context,
        record: i64,
        reference: MemoryRef,
    ) {
        let note = self
            .turns
            .iter()
            .find(|turn| turn.id == record)
            .context("找不到引用所属的运行")
            .and_then(|turn| {
                memory_for_turn(
                    &self.history,
                    turn,
                    self.memory_scope_for(&turn.turn),
                    reference,
                )
            })
            .and_then(|memory| memory.context("此记忆已停用、修订或撤销"));
        match note {
            Ok(note) => self.open_memory_source(ctx, &note),
            Err(err) => {
                self.previews.prune_memories(|shown| shown != reference);
                self.fail("无法打开记忆来源", err);
            }
        }
    }

    fn open_memory_source(&mut self, ctx: &egui::Context, note: &Memory) {
        let source = PreviewSource::Memory(note.reference);
        if let Some(line) = note.line.checked_sub(1)
            && self.open_preview(ctx, source)
            && let Err(err) = self.previews.jump_to(source, line)
        {
            self.fail("无法定位记忆来源", err);
        }
    }
}

fn memory_for_turn(
    history: &History,
    turn: &Record,
    scope: Option<&str>,
    reference: MemoryRef,
) -> Result<Option<Memory>> {
    let Some(scope) = scope else { return Ok(None) };
    if !turn
        .turn
        .checkpoint
        .as_ref()
        .is_some_and(|checkpoint| checkpoint.knows_memory(reference))
    {
        return Ok(None);
    }
    Ok(history
        .memory(reference)?
        .filter(|note| note.workflow == scope))
}

pub(super) fn show_hits(
    ui: &mut Ui,
    history: &History,
    record: &Record,
    scope: Option<&str>,
    hits: &[MemoryRef],
    citation: &mut Option<(i64, Citation)>,
) {
    if hits.is_empty() {
        ui.label(RichText::new("没有匹配的已确认记忆").color(crate::ui::theme::muted()));
    }
    for &reference in hits {
        match memory_for_turn(history, record, scope, reference) {
            Ok(Some(note)) => {
                if quiet_action(ui, &note.title).clicked() {
                    *citation = Some((record.id, Citation::Memory(reference)));
                }
                ui.label(RichText::new(note.text).color(crate::ui::theme::muted()));
            }
            Ok(None) => {
                ui.label(RichText::new("此记忆已停用、修订或撤销").color(crate::ui::theme::muted()));
            }
            Err(err) => {
                ui.label(RichText::new(format!("无法读取记忆：{err:#}")).color(crate::ui::theme::red()));
            }
        }
    }
}
