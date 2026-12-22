use super::{
    App,
    Draft,
    PreviewSource,
    eval_comparison,
    heading,
    patch_preview,
};
use crate::{
    eval_compare::sha256,
    plugins::market::{self, SkillOrigin, SkillPreview, SkillVersionChange, inspection::Inspection},
    run::{Artifact, Attachment, RunStatus, Turn, skill_eval},
    store::{History, SkillReviewCandidate},
};
use anyhow::{Context, Result, ensure};
use eframe::egui::{self, RichText};
use model_gateway::Gateway;
use serde_json::Value;
use std::{
    ops::Range,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tokio::{
    runtime::Runtime,
    sync::{oneshot, watch},
    task::JoinHandle,
};

const CANDIDATE_PAGE: usize = 12;

pub(super) struct VersionHistory {
    pub(super) skill: String,
    pub(super) changes: Vec<SkillVersionChange>,
}

impl VersionHistory {
    pub(super) fn show(&self, ctx: &egui::Context) -> bool {
        egui::Modal::new(egui::Id::new("skill-version-history"))
            .show(ctx, |ui| {
                let viewport = ctx.content_rect();
                ui.set_width((viewport.width() - 64.0).clamp(180.0, 580.0));
                ui.horizontal_wrapped(|ui| {
                    ui.label(heading(&format!("技能变更历史 · {}", self.skill), 20.0));
                    if ui.button("关闭").clicked() {
                        ui.close();
                    }
                });
                if self.changes.is_empty() {
                    ui.label("暂无已记录的版本切换。");
                }
                egui::ScrollArea::vertical()
                    .max_height((viewport.height() - 140.0).max(100.0))
                    .show(ui, |ui| {
                        let timezone = jiff::tz::TimeZone::system();
                        for (index, change) in self.changes.iter().enumerate().rev() {
                            let time = jiff::Timestamp::from_second(change.at)
                                .map(|time| {
                                    time.to_zoned(timezone.clone())
                                        .strftime("%Y-%m-%d %H:%M:%S")
                                        .to_string()
                                })
                                .unwrap_or_else(|_| change.at.to_string());
                            let action = if change.rollback {
                                "切换到上一版"
                            } else {
                                "采用新版"
                            };
                            egui::CollapsingHeader::new(format!(
                                "{action} · {time} · {} → {}",
                                &change.from[..8],
                                &change.to[..8],
                            ))
                            .id_salt((&self.skill, index))
                            .show(ui, |ui| {
                                for (label, digest) in [("切换前", &change.from), ("切换后", &change.to)]
                                {
                                    ui.label(label);
                                    ui.add(
                                        egui::Label::new(RichText::new(digest).monospace())
                                            .wrap()
                                            .selectable(true),
                                    );
                                }
                                if change.evaluated {
                                    ui.label("采用时关联了评测报告");
                                }
                                if let Some(turn) = change.retrospective_turn {
                                    ui.label(format!("复盘来源 · 运行 #{turn}"));
                                }
                            });
                        }
                    });
            })
            .should_close()
    }
}

pub(super) enum CandidatePage {
    Loading(oneshot::Receiver<Result<Vec<SkillReviewCandidate>>>),
    Ready(Result<Vec<SkillReviewCandidate>>),
}

impl CandidatePage {
    pub(super) fn load(
        runtime: &Runtime,
        path: PathBuf,
        ctx: &egui::Context,
        before: Option<i64>,
    ) -> Self {
        let (tx, rx) = oneshot::channel();
        let wake = ctx.clone();
        runtime.spawn_blocking(move || {
            let result = History::open_read_only(&path).and_then(|history| {
                history.skill_review_candidates(before, CANDIDATE_PAGE as i64 + 1)
            });
            let _ = tx.send(result);
            wake.request_repaint();
        });
        Self::Loading(rx)
    }
}

pub(super) struct Confirmation {
    pub(super) preview: Arc<SkillPreview>,
    pub(super) update: bool,
    pub(super) review: Option<Review>,
    pub(super) inspection: Option<Result<Inspection>>,
}

pub(super) fn show_inspection(ui: &mut egui::Ui, inspection: &Result<Inspection>) {
    let report = match inspection {
        Ok(report) => report,
        Err(error) => {
            ui.label(RichText::new(format!("技能能力审阅失败。{error:#}")).color(crate::ui::theme::red()));
            return;
        }
    };
    ui.collapsing(
        format!(
            "技能能力审阅 · {} 项预制操作 · {} 处 Shell 代码块",
            report.operations.len(),
            report.shell_blocks_total
        ),
        |ui| {
            ui.label(format!("已核对 {} 份文本中的顶层围栏代码块", report.text_files_checked));
            for operation in &report.operations {
                ui.monospace(&operation.name);
                for binding in &operation.mcp_bindings {
                    ui.label(format!("需要本机只读 MCP 绑定 {binding}"));
                }
            }
            for block in &report.shell_blocks {
                ui.monospace(format!("{}:{} · {}", block.file, block.line, block.language));
            }
            if report.shell_blocks_total > report.shell_blocks.len() {
                ui.label(format!("显示前 {} 处位置", report.shell_blocks.len()));
            }
        },
    );
}

pub(super) struct Review {
    pub(super) baseline: Arc<SkillPreview>,
    pub(super) origin: Option<SkillOrigin>,
    diff: Option<patch_preview::Patch>,
    references: Vec<(&'static str, String)>,
    archive_changed: bool,
    pub(super) comparison: eval_comparison::Dialog,
    dataset: Option<PathBuf>,
    data_root: PathBuf,
    datasets: Vec<skill_eval::SavedDataset>,
    dataset_import: Option<JoinHandle<Result<skill_eval::SavedDataset>>>,
    dataset_error: Option<String>,
    model: String,
    evaluation: Option<Evaluation>,
    stopped: bool,
}

struct Evaluation {
    job: JoinHandle<Result<Value>>,
    progress: watch::Receiver<Option<(&'static str, usize, usize)>>,
}

impl Drop for Evaluation {
    fn drop(&mut self) {
        self.job.abort();
    }
}

impl Review {
    pub(super) fn new(data: &Path, preview: &SkillPreview) -> Result<Self> {
        Self::with_baseline(data, SkillPreview::installed(data, &preview.id)?, preview)
    }

    fn with_baseline(data: &Path, installed: SkillPreview, preview: &SkillPreview) -> Result<Self> {
        ensure!(
            installed.sha256 != preview.sha256,
            "所选内容与当前技能版本相同"
        );
        let mut references = Vec::new();
        for (name, digest) in &preview.reference_hashes {
            match installed.reference_hashes.get(name) {
                Some(previous) if previous != digest => references.push(("修改", name.clone())),
                None => references.push(("新增", name.clone())),
                _ => {}
            }
        }
        for name in installed.reference_hashes.keys() {
            if !preview.reference_hashes.contains_key(name) {
                references.push(("移除", name.clone()));
            }
        }
        let diff = patch_preview::Patch::skill_change(installed.document(), preview.document());
        let archive_changed = preview.archive_changed(&installed);
        let (datasets, dataset_error) = match skill_eval::saved_datasets(data) {
            Ok(datasets) => (datasets, None),
            Err(error) => (Vec::new(), Some(format!("{error:#}"))),
        };
        Ok(Self {
            baseline: Arc::new(installed),
            origin: None,
            diff,
            references,
            archive_changed,
            comparison: eval_comparison::Dialog::default(),
            dataset: None,
            data_root: data.to_owned(),
            datasets,
            dataset_import: None,
            dataset_error,
            model: String::new(),
            evaluation: None,
            stopped: false,
        })
    }

    pub(super) fn pending(&self) -> bool {
        self.evaluation.is_some() || self.comparison.pending() || self.dataset_import.is_some()
    }

    pub(super) fn poll(&mut self, runtime: &Runtime) {
        self.comparison.poll();
        if self
            .dataset_import
            .as_ref()
            .is_some_and(|job| job.is_finished())
        {
            let job = self.dataset_import.take().expect("finished dataset import");
            match runtime
                .block_on(job)
                .context("样本保存任务中止")
                .and_then(|result| result)
            {
                Ok(dataset) => {
                    self.dataset = Some(dataset.path.clone());
                    if !self.datasets.iter().any(|known| known.id == dataset.id) {
                        self.datasets.push(dataset);
                    }
                }
                Err(error) => self.dataset_error = Some(format!("{error:#}")),
            }
        }
        if self
            .evaluation
            .as_ref()
            .is_some_and(|run| run.job.is_finished())
        {
            let mut run = self.evaluation.take().expect("finished evaluation");
            self.comparison.result = Some(
                runtime
                    .block_on(&mut run.job)
                    .context("技能评测已中止")
                    .and_then(|result| result),
            );
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        runtime: &Runtime,
        candidate: &Arc<SkillPreview>,
        gateway: Option<&Gateway>,
    ) {
        if self.evaluation.is_some() || self.dataset_import.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        if self.origin.is_some() {
            ui.label(RichText::new("来源于已确认的任务复盘").color(crate::ui::theme::muted()));
        }
        if let Some(diff) = &mut self.diff {
            egui::CollapsingHeader::new("SKILL.md 变更")
                .default_open(true)
                .show(ui, |ui| {
                    ui.allocate_ui(egui::vec2(ui.available_width(), 176.0), |ui| diff.show(ui));
                });
        } else {
            ui.label(RichText::new("SKILL.md 正文相同").color(crate::ui::theme::muted()));
        }
        if !self.references.is_empty() {
            ui.collapsing(
                format!("可读参考文件变更 · {}", self.references.len()),
                |ui| {
                    for (action, file) in &self.references {
                        ui.label(format!("{action} · {file}"));
                    }
                },
            );
        }
        if self.archive_changed {
            ui.label(RichText::new("Skill ZIP 包有变更").color(crate::ui::theme::muted()));
        }
        egui::CollapsingHeader::new("评测技能版本")
            .default_open(true)
            .show(ui, |ui| {
                self.evaluation_controls(ui, runtime, candidate, gateway)
            });
        ui.collapsing("关联已有评测报告", |ui| {
            ui.add_enabled_ui(
                self.evaluation.is_none() && self.dataset_import.is_none(),
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("复制旧版指纹").clicked() {
                            ui.ctx().copy_text(self.baseline.sha256.clone());
                        }
                        if ui.button("复制候选指纹").clicked() {
                            ui.ctx().copy_text(candidate.sha256.clone());
                        }
                    });
                    self.comparison.controls(
                        ui,
                        runtime,
                        Some((&self.baseline.sha256, &candidate.sha256)),
                    );
                },
            );
        });
        self.comparison.show_result(ui);
    }

    fn evaluation_controls(
        &mut self,
        ui: &mut egui::Ui,
        runtime: &Runtime,
        candidate: &Arc<SkillPreview>,
        gateway: Option<&Gateway>,
    ) {
        if let Some(run) = &self.evaluation {
            let progress = *run.progress.borrow();
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                if let Some((version, done, total)) = progress {
                    ui.label(format!("正在评测{version} · 已完成 {done}/{total}"));
                } else {
                    ui.label("正在读取样本和附件…");
                }
                if ui.button("停止评测").clicked() {
                    self.evaluation = None;
                    self.stopped = true;
                }
            });
            return;
        }
        if self.stopped {
            ui.label(RichText::new("评测已停止").color(crate::ui::theme::muted()));
        }
        let models: Vec<_> = gateway
            .into_iter()
            .flat_map(|gateway| {
                gateway.routes().iter().filter_map(|(alias, targets)| {
                    (targets.len() == 1 && gateway.can_chat(alias, false)).then_some(alias.as_str())
                })
            })
            .collect();
        if self.dataset_import.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("正在保存样本版本…");
            });
        }
        ui.add_enabled_ui(!self.pending(), |ui| {
            self.show_datasets(ui, runtime);
            ui.horizontal_wrapped(|ui| {
                let label = ui.label("评测模型");
                egui::ComboBox::from_id_salt("skill-eval-model")
                    .selected_text(if self.model.is_empty() {
                        "请选择模型"
                    } else {
                        &self.model
                    })
                    .show_ui(ui, |ui| {
                        for alias in &models {
                            ui.selectable_value(&mut self.model, (*alias).to_owned(), *alias);
                        }
                    })
                    .response
                    .labelled_by(label.id);
            });
            if models.is_empty() {
                ui.label(
                    RichText::new("请在模型设置中配置仅有一个上游且支持工具的对话模型")
                        .color(crate::ui::theme::muted()),
                );
            } else {
                ui.label(
                    RichText::new("两版使用同一份样本及附件，内容会发送给所选模型。").color(crate::ui::theme::muted()),
                );
            }
            let ready = self.dataset.is_some() && models.contains(&self.model.as_str());
            if ui
                .add_enabled(ready, egui::Button::new("评测两版"))
                .clicked()
                && let (Some(dataset), Some(gateway)) = (self.dataset.clone(), gateway)
            {
                self.start_evaluation(
                    runtime,
                    candidate.clone(),
                    dataset,
                    gateway.clone(),
                    self.model.clone(),
                );
                ui.ctx().request_repaint();
            }
        });
    }

    fn show_datasets(&mut self, ui: &mut egui::Ui, runtime: &Runtime) {
        ui.horizontal_wrapped(|ui| {
            if ui.button("选择样本清单").clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .set_title("选择技能评测样本清单")
                    .add_filter("JSON", &["json"])
                    .pick_file()
            {
                self.dataset = Some(path);
                self.dataset_error = None;
            }
            if let Some(path) = &self.dataset
                && !self.datasets.iter().any(|entry| entry.path == *path)
            {
                ui.label(
                    path.file_name()
                        .unwrap_or(path.as_os_str())
                        .to_string_lossy(),
                )
                .on_hover_text(path.display().to_string());
                if ui.button("保存为样本版本").clicked() {
                    self.dataset_error = None;
                    let (data, source) = (self.data_root.clone(), path.clone());
                    self.dataset_import = Some(
                        runtime.spawn_blocking(move || skill_eval::import_dataset(&data, &source)),
                    );
                    ui.ctx().request_repaint();
                }
            }
        });
        if !self.datasets.is_empty() {
            let label_for = |entry: &skill_eval::SavedDataset| {
                format!(
                    "{} · {} 条 · {}",
                    entry.version,
                    entry.cases,
                    &entry.id[..8]
                )
            };
            ui.horizontal_wrapped(|ui| {
                let label = ui.label("本机样本版本");
                let selected = self
                    .datasets
                    .iter()
                    .find(|entry| self.dataset.as_ref() == Some(&entry.path));
                egui::ComboBox::from_id_salt("skill-eval-dataset")
                    .selected_text(selected.map_or_else(|| "选择已保存的版本".into(), label_for))
                    .show_ui(ui, |ui| {
                        for entry in &self.datasets {
                            if ui
                                .selectable_label(
                                    self.dataset.as_ref() == Some(&entry.path),
                                    label_for(entry),
                                )
                                .clicked()
                            {
                                self.dataset = Some(entry.path.clone());
                                self.dataset_error = None;
                                ui.close();
                            }
                        }
                    })
                    .response
                    .labelled_by(label.id);
                if let Some(selected) = selected
                    && ui.button("复制版本路径").clicked()
                {
                    ui.ctx().copy_text(selected.path.display().to_string());
                }
            });
        }
        if let Some(error) = &self.dataset_error {
            ui.label(RichText::new(error).color(crate::ui::theme::red()));
        }
    }

    fn start_evaluation(
        &mut self,
        runtime: &Runtime,
        candidate: Arc<SkillPreview>,
        dataset: PathBuf,
        gateway: Gateway,
        model: String,
    ) {
        let baseline = self.baseline.clone();
        let (sender, progress) = watch::channel(None);
        let job = runtime.spawn(async move {
            skill_eval::compare_versions(
                &baseline,
                &candidate,
                &dataset,
                &gateway,
                &model,
                |version, done, total| {
                    sender.send_replace(Some((version, done, total)));
                },
            )
            .await
        });
        self.comparison.result = None;
        self.evaluation = Some(Evaluation { job, progress });
        self.stopped = false;
    }
}

pub(super) fn retrospective_artifact(turn: &Turn, index: usize) -> Option<&Artifact> {
    let artifact = turn.artifacts.get(index)?;
    (turn.workflow_id.as_deref() == Some("task-retrospective")
        && turn.approved_artifacts().contains(&(index + 1))
        && artifact.name.ends_with(".md")
        && artifact.document.is_none()
        && artifact.image.is_none()
        && artifact.video.is_none()
        && !artifact.content.trim().is_empty())
    .then_some(artifact)
}

fn read_retrospective(history: &History, turn: i64, index: usize) -> Result<Artifact> {
    let record = history.turn(turn)?;
    retrospective_artifact(&record.turn, index)
        .cloned()
        .context("来源必须是已确认交付的任务复盘")
}

pub(super) fn verify_origin(history: &History, origin: &SkillOrigin) -> Result<()> {
    let artifact = read_retrospective(history, origin.turn, origin.artifact)?;
    ensure!(
        sha256(artifact.content.as_bytes()) == origin.sha256
            && artifact
                .content
                .get(origin.bytes.clone())
                .is_some_and(|text| !text.trim().is_empty()),
        "复盘出处已变化或不可用"
    );
    Ok(())
}

pub(super) struct Suggestion {
    turn: i64,
    index: usize,
    artifact: Artifact,
    selected: Option<Range<usize>>,
    baseline: Option<SkillPreview>,
    before: String,
    after: String,
    error: Option<String>,
}

impl Suggestion {
    fn new(history: &History, turn: i64, index: usize) -> Result<Self> {
        Ok(Self {
            turn,
            index,
            artifact: read_retrospective(history, turn, index)?,
            selected: None,
            baseline: None,
            before: String::new(),
            after: String::new(),
            error: None,
        })
    }

    fn use_selection(&mut self, range: Range<usize>) {
        self.after = self.artifact.content[range.clone()].trim().to_owned();
        self.selected = Some(range);
    }

    fn propose(&mut self, history: &History, data: &Path, inspect: bool) -> Result<Confirmation> {
        let baseline = self.baseline.as_ref().context("请选择要改进的技能")?;
        let origin = SkillOrigin {
            baseline: baseline.sha256.clone(),
            turn: self.turn,
            artifact: self.index,
            sha256: sha256(self.artifact.content.as_bytes()),
            bytes: self.selected.clone().context("请选择复盘中的一段原文")?,
        };
        verify_origin(history, &origin)?;
        let preview = baseline.revise_instructions(&self.before, &self.after)?;
        let mut review = Review::with_baseline(
            data,
            self.baseline.take().expect("selected skill"),
            &preview,
        )?;
        review.origin = Some(origin);
        Ok(Confirmation {
            inspection: inspect.then(|| preview.inspect_details()),
            preview: Arc::new(preview),
            update: true,
            review: Some(review),
        })
    }
}

impl App {
    pub(super) fn skill_retrospective_enabled(&self) -> bool {
        self.eval_comparison_enabled
            && self.execution_lock.is_some()
            && self.workflows.iter().any(|workflow| {
                workflow.id == "task-retrospective"
                    && workflow.conversation_search
                    && workflow.artifact_review
            })
    }

    pub(super) fn skill_candidates_window(&mut self, ctx: &egui::Context) {
        if !self.skill_retrospective_enabled() {
            self.skill_candidates = None;
        }
        let Some(mut page) = self.skill_candidates.take() else {
            return;
        };
        if let CandidatePage::Loading(rx) = &mut page {
            match rx.try_recv() {
                Ok(result) => page = CandidatePage::Ready(result),
                Err(oneshot::error::TryRecvError::Empty) => {}
                Err(oneshot::error::TryRecvError::Closed) => {
                    page = CandidatePage::Ready(Err(anyhow::anyhow!("历史读取已中止")));
                }
            }
        }
        let mut next = None;
        let mut prepare = None;
        let mut open_run = None;
        let close = egui::Modal::new(egui::Id::new("skill-review-candidates"))
            .show(ctx, |ui| {
                let viewport = ctx.content_rect();
                ui.set_width((viewport.width() - 64.0).clamp(180.0, 580.0));
                ui.horizontal_wrapped(|ui| {
                    ui.label(heading("技能复盘候选", 20.0));
                    if !matches!(page, CandidatePage::Loading(_))
                        && ui.button("刷新到最新").clicked()
                    {
                        next = Some(None);
                    }
                    if ui.button("关闭").clicked() {
                        ui.close();
                    }
                });
                match &page {
                    CandidatePage::Loading(_) => {
                        ui.label("正在读取已保存的运行…");
                    }
                    CandidatePage::Ready(Err(error)) => {
                        ui.colored_label(crate::ui::theme::red(), format!("读取复盘候选失败。{error:#}"));
                    }
                    CandidatePage::Ready(Ok(rows)) if rows.is_empty() => {
                        ui.label("暂无失败记录或可对照的同版本完成记录。");
                    }
                    CandidatePage::Ready(Ok(rows)) => {
                        egui::ScrollArea::vertical()
                            .max_height((viewport.height() - 140.0).max(100.0))
                            .show(ui, |ui| {
                                for item in rows.iter().take(CANDIDATE_PAGE) {
                                    ui.push_id(item.source.turn, |ui| {
                                        ui.separator();
                                        let (label, action) = if item.comparison.is_some() {
                                            ("完成记录对照", "准备对照复盘")
                                        } else {
                                            ("运行失败", "准备失败复盘")
                                        };
                                        ui.strong(format!("{} · {label}", item.skill));
                                        ui.horizontal_wrapped(|ui| {
                                            for source in std::iter::once(&item.source)
                                                .chain(&item.comparison)
                                            {
                                                if ui
                                                    .link(format!(
                                                        "{} · #{}",
                                                        source.title, source.turn
                                                    ))
                                                    .clicked()
                                                {
                                                    open_run = Some((source.task, source.turn));
                                                }
                                            }
                                            if ui.button(action).clicked() {
                                                prepare = Some(item);
                                            }
                                        });
                                    });
                                }
                                if rows.len() > CANDIDATE_PAGE && ui.button("更早的候选").clicked()
                                {
                                    next = Some(Some(rows[CANDIDATE_PAGE - 1].source.turn));
                                }
                            });
                    }
                }
            })
            .should_close();
        if let Some(candidate) = prepare {
            if let Err(error) = self.prepare_skill_candidate(candidate) {
                self.fail("无法准备技能复盘", error);
            }
        } else if let Some((task, turn)) = open_run {
            self.open_saved_run(task, turn);
        } else if !close {
            self.skill_candidates = Some(match next {
                Some(before) => {
                    CandidatePage::load(&self.runtime, self.history_path.clone(), ctx, before)
                }
                None => page,
            });
        }
    }

    fn prepare_skill_candidate(&mut self, candidate: &SkillReviewCandidate) -> Result<()> {
        let source = &candidate.source;
        ensure!(self.skill_retrospective_enabled(), "技能复盘插件已不可用");
        ensure!(self.attachment_import.is_none(), "请先完成当前附件读取");
        ensure!(
            !self.history.archived(source.task)?,
            "原任务已归档，请刷新候选"
        );
        let record = self.history.turn(source.turn)?;
        let version = record
            .turn
            .checkpoint
            .as_ref()
            .and_then(|point| point.skill_revision.as_deref());
        ensure!(
            record.turn.workflow_id.as_deref() == Some(&candidate.skill)
                && version == Some(&candidate.revision),
            "原运行的技能版本已变更，请刷新候选"
        );
        self.open_saved_run(source.task, source.turn);
        ensure!(self.selected == Some(source.task), "无法打开原任务");
        match &candidate.comparison {
            Some(other) => self.prepare_skill_success_review_with(source.turn, Some(other.turn)),
            None => self.prepare_skill_failure_review(source.turn),
        }
    }

    pub(super) fn failed_skill<'a>(&self, turn: &'a Turn) -> Option<&'a str> {
        let id = turn.workflow_id.as_deref()?;
        (self.skill_retrospective_enabled()
            && matches!(turn.status, RunStatus::Failed(_))
            && (turn
                .checkpoint
                .as_ref()
                .is_some_and(|point| point.skill_revision.is_some())
                || self.skill_has_previous.contains_key(id)))
        .then_some(id)
    }

    pub(super) fn can_compare_skill_run(&self, turn: &Turn) -> bool {
        turn.completed_skill_reply().is_some() && self.skill_retrospective_enabled()
    }

    pub(super) fn prepare_skill_success_review(&mut self, turn: i64) -> Result<()> {
        self.prepare_skill_success_review_with(turn, None)
    }

    fn prepare_skill_success_review_with(&mut self, turn: i64, compare: Option<i64>) -> Result<()> {
        let task = self
            .selected
            .context("请打开一项包含已完成技能运行的任务")?;
        ensure!(
            self.history.source_task(turn)? == task,
            "原运行已不在当前任务中"
        );
        ensure!(
            !self.draft.has_content() && self.attachment_import.is_none(),
            "请先处理当前草稿或文档读取"
        );
        let saved = self.history.turn(turn)?;
        ensure!(
            self.can_compare_skill_run(&saved.turn),
            "完成记录或复盘插件已不可用"
        );
        let skill = saved.turn.workflow_id.as_deref().context("原技能不可用")?;
        let revision = saved
            .turn
            .checkpoint
            .as_ref()
            .and_then(|point| point.skill_revision.as_deref())
            .context("原运行缺少技能包指纹")?;
        let other = if let Some(id) = compare {
            let other_task = self.history.source_task(id)?;
            let record = self.history.turn(id)?;
            ensure!(
                other_task != task
                    && !self.history.archived(other_task)?
                    && record.turn.workflow_id.as_deref() == Some(skill)
                    && record
                        .turn
                        .checkpoint
                        .as_ref()
                        .and_then(|point| point.skill_revision.as_deref())
                        == Some(revision),
                "对照运行已变更，请刷新候选"
            );
            record
        } else {
            self.history
                .comparable_skill_run(task, skill, revision)?
                .context("暂无其他任务中可对照的同版本完成记录")?
        };
        let mut evidence = Vec::with_capacity(2);
        for record in [&saved, &other] {
            let reply = record
                .turn
                .completed_skill_reply()
                .context("完成记录已不可用")?;
            evidence.push(Attachment::from_bytes(
                format!("技能完成-{}.txt", record.id),
                format!(
                    "运行编号 {}\n技能 {skill}\n技能版本 {revision}\n模型路由 {}\n\n原提问\n{}\n\n已保存的回复\n{reply}",
                    record.id, record.turn.model, record.turn.prompt,
                ).into_bytes(),
            )?);
        }
        self.stage_skill_retrospective(
            format!("对照技能「{skill}」在两项任务中的完成记录。先用 read_attachment 按行号阅读两份附件，再核对哪些做法确实在两次运行中都出现，并有可验证的结果。每条经验分别引用两份附件的具体原文，写明适用条件和最小回归用例。证据不足时说明缺口，避免把单次做法写成通用指令。"),
            evidence,
        );
        Ok(())
    }

    pub(super) fn prepare_skill_failure_review(&mut self, turn: i64) -> Result<()> {
        ensure!(
            self.selected.is_some() && self.turns.iter().any(|record| record.id == turn),
            "原运行已不在当前任务中"
        );
        ensure!(
            !self.draft.has_content() && self.attachment_import.is_none(),
            "请先处理当前草稿或文档读取"
        );
        let record = self.history.turn(turn)?;
        let RunStatus::Failed(error) = &record.turn.status else {
            anyhow::bail!("这次运行已不是失败状态");
        };
        let skill = self
            .failed_skill(&record.turn)
            .context("失败记录或复盘插件已不可用")?;
        let revision = record
            .turn
            .checkpoint
            .as_ref()
            .and_then(|point| point.skill_revision.as_deref())
            .unwrap_or("原记录未保存版本，当前存在同名技能");
        // ponytail: use the visible failure and original prompt as the evidence attachment.
        // Add scoped tool evidence only when a review needs more than the saved failure.
        let evidence = Attachment::from_bytes(
            format!("技能失败-{turn}.txt"),
            format!(
                "运行编号 {turn}\n技能 {skill}\n技能版本 {revision}\n模型路由 {}\n\n原提问\n{}\n\n失败说明\n{error}",
                record.turn.model, record.turn.prompt,
            ).into_bytes(),
        )?;
        self.stage_skill_retrospective(
            format!(
                "复盘技能「{skill}」的失败运行 #{turn}。先读取本轮附带的失败记录并引用原文。区分已确认的失败与可能原因，给出可审阅的技能指令调整和一条回归用例。"
            ),
            vec![evidence],
        );
        Ok(())
    }

    fn stage_skill_retrospective(&mut self, text: String, attachments: Vec<Attachment>) {
        self.clear_intent();
        self.draft = Draft {
            text,
            workflow: Some("task-retrospective".into()),
            attachments,
            ..Draft::default()
        };
        self.focus_composer = true;
    }

    pub(super) fn start_skill_suggestion(&mut self, turn: i64, index: usize) {
        if !self.eval_comparison_enabled || self.execution_lock.is_none() {
            return;
        }
        match Suggestion::new(&self.history, turn, index) {
            Ok(suggestion) => self.skill_suggestion = Some(suggestion),
            Err(error) => self.fail("无法打开复盘建议", error),
        }
    }

    pub(super) fn show_skill_suggestion(&mut self, ctx: &egui::Context) {
        let Some(mut suggestion) = self.skill_suggestion.take() else {
            return;
        };
        if !self.eval_comparison_enabled || self.execution_lock.is_none() {
            return;
        }
        let dialog = egui::Modal::new(egui::Id::new("skill-suggestion"))
            .frame(
                egui::Frame::new()
                    .fill(crate::ui::theme::paper())
                    .corner_radius(14)
                    .inner_margin(20),
            )
            .show(ctx, |ui| {
                ui.set_width((ctx.content_rect().width() - 60.0).clamp(180.0, 620.0));
                ui.label(heading("从复盘改进技能", 20.0));
                egui::ScrollArea::vertical()
                    .max_height((ctx.content_rect().height() - 180.0).clamp(160.0, 530.0))
                    .show(ui, |ui| {
                        let label = ui.label("目标技能");
                        egui::ComboBox::from_id_salt("skill-suggestion-target")
                            .selected_text(
                                suggestion
                                    .baseline
                                    .as_ref()
                                    .map_or("请选择技能", |skill| skill.id.as_str()),
                            )
                            .show_ui(ui, |ui| {
                                for id in self.skill_has_previous.keys() {
                                    let selected = suggestion
                                        .baseline
                                        .as_ref()
                                        .is_some_and(|skill| &skill.id == id);
                                    if ui.selectable_label(selected, id).clicked() && !selected {
                                        match SkillPreview::installed(&self.root, id) {
                                            Ok(skill) => {
                                                suggestion.baseline = Some(skill);
                                                suggestion.before.clear();
                                                suggestion.error = None;
                                            }
                                            Err(error) => {
                                                suggestion.error = Some(format!("{error:#}"))
                                            }
                                        }
                                    }
                                }
                            })
                            .response
                            .labelled_by(label.id);
                        let label = ui.label(format!("复盘原文 · {}", suggestion.artifact.name));
                        let source = &suggestion.artifact.content;
                        let selection = egui::ScrollArea::vertical()
                            .max_height(138.0)
                            .show(ui, |ui| {
                                let output = egui::TextEdit::multiline(&mut source.as_str())
                                    .id(egui::Id::new((
                                        "skill-suggestion-source",
                                        suggestion.turn,
                                        suggestion.index,
                                    )))
                                    .desired_width(f32::INFINITY)
                                    .interactive(true)
                                    .show(ui);
                                output.response.labelled_by(label.id);
                                output.state.cursor.char_range().and_then(|cursor| {
                                    let [start, end] = cursor.sorted_cursors();
                                    let offset = |index| {
                                        source
                                            .char_indices()
                                            .nth(index)
                                            .map_or(source.len(), |(byte, _)| byte)
                                    };
                                    let range = offset(start.index)..offset(end.index);
                                    (!source[range.clone()].trim().is_empty()).then_some(range)
                                })
                            })
                            .inner;
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add_enabled(selection.is_some(), egui::Button::new("引用所选原文"))
                                .clicked()
                                && let Some(selection) = selection
                            {
                                suggestion.use_selection(selection);
                            }
                            if let Some(range) = &suggestion.selected {
                                let line = suggestion.artifact.content[..range.start]
                                    .bytes()
                                    .filter(|&byte| byte == b'\n')
                                    .count()
                                    + 1;
                                ui.label(
                                    RichText::new(format!("出处 · 第 {line} 行起")).color(crate::ui::theme::muted()),
                                );
                            }
                        });
                        let label = ui.label("要纳入的技能指令");
                        ui.add(
                            egui::TextEdit::multiline(&mut suggestion.after)
                                .desired_width(f32::INFINITY)
                                .desired_rows(3),
                        )
                        .labelled_by(label.id);
                        ui.collapsing("替换现有指令", |ui| {
                            if let Some(baseline) = &suggestion.baseline {
                                ui.collapsing("查看当前 SKILL.md", |ui| {
                                    let mut text = baseline.document();
                                    egui::ScrollArea::vertical()
                                        .max_height(116.0)
                                        .show(ui, |ui| {
                                            ui.add(
                                                egui::TextEdit::multiline(&mut text)
                                                    .desired_width(f32::INFINITY),
                                            );
                                        });
                                });
                            }
                            let label = ui.label("要替换的原文（留空则追加）");
                            ui.add(
                                egui::TextEdit::multiline(&mut suggestion.before)
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(2),
                            )
                            .labelled_by(label.id);
                        });
                        if let Some(error) = &suggestion.error {
                            ui.label(RichText::new(error).color(crate::ui::theme::red()));
                        }
                    });
                let ready = suggestion.selected.is_some()
                    && suggestion.baseline.is_some()
                    && !suggestion.after.trim().is_empty();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let review = ui
                        .add_enabled(ready, super::primary("审阅候选版本", 116.0))
                        .clicked();
                    (review, ui.button("取消").clicked())
                })
                .inner
            });
        if dialog.inner.0 {
            match suggestion.propose(&self.history, &self.root, self.skill_audit) {
                Ok(confirmation) => {
                    self.skill_preview = Some(confirmation);
                    return;
                }
                Err(error) => suggestion.error = Some(format!("{error:#}")),
            }
        } else if dialog.inner.1 || dialog.should_close() {
            return;
        }
        self.skill_suggestion = Some(suggestion);
    }

    pub(super) fn show_saved_skill_origin(&mut self, ctx: &egui::Context, id: &str) {
        let result = (|| -> Result<_> {
            let origin =
                market::installed_skill_origin(&self.root, id)?.context("本版没有复盘出处")?;
            SkillPreview::installed(&self.root, id)?;
            verify_origin(&self.history, &origin)?;
            let task = self.history.source_task(origin.turn)?;
            Ok((task, origin))
        })();
        match result {
            Ok((task, origin)) => {
                self.open_saved_run(task, origin.turn);
                let source = PreviewSource::Artifact(origin.turn, origin.artifact);
                if self.selected == Some(task)
                    && self.open_preview(ctx, source)
                    && let Err(error) = self.previews.highlight_text(source, origin.bytes)
                {
                    self.fail("无法定位复盘出处", error);
                }
            }
            Err(error) => self.fail("无法打开复盘出处", error),
        }
    }
}

#[test]
fn desktop_compares_independent_completed_runs_of_the_same_skill_revision() -> Result<()> {
    use super::{install_style, load_fonts};
    use crate::{plugins, run::Run};

    let directory = tempfile::tempdir()?;
    let root = directory.path();
    for plugin in ["task-retrospective", "eval-comparison"] {
        plugins::cli::launch(
            root,
            ["install", plugin]
                .map(std::ffi::OsString::from)
                .into_iter(),
        )?;
    }
    let skill = root.join("plugins/check");
    std::fs::create_dir_all(&skill)?;
    std::fs::write(
        skill.join("SKILL.md"),
        "---\nname: check\ndescription: Verify a reading\n---\n按原文核对。\n",
    )?;
    let mut app = App::open(root.into())?;
    let run = Run {
        gateway: Gateway::new(model_gateway::Config::parse(
            "[providers.fixture]\nbase_url='http://127.0.0.1:9/v1'\n[routes]\nfixture=[{provider='fixture',model='fixture',tools=true}]",
        )?)?,
        model: "fixture".into(),
        prompt: "现场甲的复检".into(),
        workflow: plugins::workflow_by_id(&app.workflows, "check"),
        context: Default::default(),
        attachments: Vec::new(),
        history_path: None,
    };
    let point = run.checkpoint(false)?;
    let mut complete = run.pending_turn(None, &point);
    complete.status = RunStatus::Complete;
    complete.reply = "核对现场甲的签收单后通过。".into();
    let (task, anchor) = app.history.begin(None, complete.clone(), &[])?;
    let (_, same_task) = app.history.begin(Some(task), complete.clone(), &[])?;
    app.select_task(Some(task), false);
    assert!(app.prepare_skill_success_review(anchor.id).is_err());
    assert!(!app.draft.has_content());

    complete.prompt = "现场乙的复检".into();
    complete.reply = "核对现场乙的签收单后通过。".into();
    let (_, other) = app.history.begin(None, complete.clone(), &[])?;
    let (archived, _) = app.history.begin(None, complete.clone(), &[])?;
    app.history.edit_task(archived, None, None, Some(true))?;
    let mut failed = complete.clone();
    failed.status = RunStatus::Failed("失败".into());
    let (_, failure) = app.history.begin(None, failed, &[])?;
    let mut other_version = complete.clone();
    other_version.checkpoint.as_mut().unwrap().skill_revision = Some("different".into());
    app.history.begin(None, other_version, &[])?;
    let mut private = serde_json::to_value(&complete)?;
    private["checkpoint"]["library_sources"] = serde_json::json!([[1, 0]]);
    app.history
        .begin(None, serde_json::from_value(private)?, &[])?;

    let ctx = egui::Context::default();
    install_style(&ctx, load_fonts());
    ctx.enable_accesskit();
    app.scroll_to_record = Some(anchor.id);
    let frame = |app: &mut App, events| {
        ctx.run(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.thread(ui));
            },
        )
    };
    let button = frame(&mut app, vec![])
        .platform_output
        .accesskit_update
        .unwrap()
        .nodes
        .into_iter()
        .find(|(_, node)| node.label() == Some("对照成功经验"))
        .context("缺少成功经验对照入口")?
        .0;
    frame(
        &mut app,
        vec![egui::Event::AccessKitActionRequest(
            egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click,
                target: button,
                data: None,
            },
        )],
    );
    assert_eq!(
        app.selected_workflow().map(|workflow| workflow.id.as_str()),
        Some("task-retrospective")
    );
    assert_eq!(app.history.turns(task)?.len(), 2);
    assert_eq!(app.draft.attachments.len(), 2);
    assert!([anchor.id, same_task.id].into_iter().any(|id| {
        app.draft.attachments[0].name == format!("技能完成-{id}.txt")
    }));
    assert_eq!(
        app.draft.attachments[1].name,
        format!("技能完成-{}.txt", other.id)
    );
    assert!(
        app.draft.attachments[1]
            .text()
            .unwrap()
            .contains(&complete.reply)
    );
    assert!(app.draft.text.contains("每条经验分别引用两份附件"));

    let history = History::open_read_only(&app.history_path)?;
    let candidates = history.skill_review_candidates(None, 12)?;
    assert_eq!(candidates.len(), 2);
    assert_eq!(candidates[0].source.turn, failure.id);
    assert!(candidates[0].comparison.is_none());
    let pair = &candidates[1];
    assert_eq!(pair.source.turn, other.id);
    assert_eq!(pair.comparison.as_ref().unwrap().turn, same_task.id);
    let older = history.skill_review_candidates(Some(failure.id), 1)?;
    assert_eq!(older[0].source.turn, pair.source.turn);
    app.show_market = false;
    super::tests::click_plugin_action(&ctx, &mut app, "技能复盘候选")?;
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        if super::tests::click_plugin_action(&ctx, &mut app, "准备失败复盘").is_ok() {
            break;
        }
        ensure!(
            std::time::Instant::now() < deadline,
            "未显示可操作的复盘候选"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(
        app.draft.attachments[0].name,
        format!("技能失败-{}.txt", failure.id)
    );
    // The draft prepared before opening the list still belongs to the original task.
    assert_eq!(app.drafts[&Some(task)].attachments.len(), 2);
    let (_, newer) = app.history.begin(None, complete, &[])?;
    assert!(
        history
            .skill_review_candidates(None, 12)?
            .iter()
            .any(|row| row.source.turn == newer.id)
    );
    app.drafts.entry(Some(pair.source.task)).or_default().text = "先保留这条草稿".into();
    assert!(app.prepare_skill_candidate(pair).is_err());
    assert_eq!(app.draft.text, "先保留这条草稿");
    app.draft = Draft::default();
    app.prepare_skill_candidate(pair)?;
    assert_eq!(
        app.draft.attachments[0].name,
        format!("技能完成-{}.txt", other.id)
    );
    assert_eq!(
        app.draft.attachments[1].name,
        format!("技能完成-{}.txt", same_task.id)
    );
    assert_eq!(app.history.turns(pair.source.task)?.len(), 1);
    app.history.edit_task(task, None, None, Some(true))?;
    app.draft = Draft::default();
    assert!(app.prepare_skill_candidate(pair).is_err());
    assert!(!app.draft.has_content());
    Ok(())
}

#[test]
fn approved_retrospective_updates_zip_skill_and_reopens_its_verified_source() -> Result<()> {
    use super::{SkillVersionAction, install_style, load_fonts};
    use crate::{plugins, run::Run};
    use serde_json::json;
    use std::{
        fs,
        io::{Read, Write},
    };

    let directory = tempfile::tempdir()?;
    let root = directory.path();
    for plugin in ["task-retrospective", "eval-comparison"] {
        plugins::cli::launch(
            root,
            ["install", plugin]
                .map(std::ffi::OsString::from)
                .into_iter(),
        )?;
    }
    let original =
        "---\r\nname: check\r\ndescription: Verify a reading\r\n---\r\n每次复检都填旧日期。\r\n";
    let archive = root.join("check.zip");
    let mut zip = zip::ZipWriter::new(fs::File::create(&archive)?);
    for (name, bytes) in [
        ("check/SKILL.md", original.as_bytes()),
        ("check/references/limits.md", "保留限值说明".as_bytes()),
        ("check/assets/icon.bin", &[1, 2, 255]),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())?;
        zip.write_all(bytes)?;
    }
    zip.finish()?;
    let before = market::inspect_skill(&archive)?;
    before.apply(root, false)?;
    let mut app = App::open(root.into())?;
    let mut run = Run {
        gateway: Gateway::new(model_gateway::Config::parse(
            "[providers.fixture]\nbase_url='http://127.0.0.1:9/v1'\n[routes]\nfixture=[{provider='fixture',model='fixture',tools=true}]",
        )?)?,
        model: "fixture".into(),
        prompt: "核对本次复检日期".into(),
        workflow: plugins::workflow_by_id(&app.workflows, "check"),
        context: Default::default(),
        attachments: Vec::new(),
        history_path: None,
    };
    let checkpoint = run.checkpoint(false)?;
    let mut failed = run.pending_turn(None, &checkpoint);
    failed.status = RunStatus::Failed("沿用了去年的日期".into());
    let (task, failure) = app.history.begin(None, failed, &[])?;
    app.select_task(Some(task), false);
    app.draft.text = "保留这条草稿".into();
    assert!(app.prepare_skill_failure_review(failure.id).is_err());
    assert_eq!(app.draft.text, "保留这条草稿");
    app.draft.text.clear();

    let ctx = egui::Context::default();
    install_style(&ctx, load_fonts());
    ctx.enable_accesskit();
    let click = |label, output: egui::FullOutput| -> Result<_> {
        let target = output
            .platform_output
            .accesskit_update
            .context("缺少无障碍节点")?
            .nodes
            .into_iter()
            .find(|(_, node)| node.label() == Some(label))
            .with_context(|| format!("缺少按钮 {label}"))?
            .0;
        Ok(vec![egui::Event::AccessKitActionRequest(
            egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click,
                target,
                data: None,
            },
        )])
    };
    let render_thread = |app: &mut App, events| {
        ctx.run(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.thread(ui));
            },
        )
    };
    let review = click("复盘这次失败", render_thread(&mut app, vec![]))?;
    render_thread(&mut app, review);
    assert_eq!(
        app.selected_workflow().map(|workflow| workflow.id.as_str()),
        Some("task-retrospective")
    );
    let evidence = app.draft.attachments[0].text().context("缺少失败原文")?;
    assert!(evidence.contains(&before.sha256));
    assert!(evidence.contains("核对本次复检日期") && evidence.contains("沿用了去年的日期"));
    assert_eq!(app.history.turns(task)?.len(), 1);
    run.prompt.clone_from(&app.draft.text);
    run.workflow = app.selected_workflow().cloned();
    run.attachments = app.draft.attachments.clone();
    let exact = "从原件核对复检日期。";
    let source = format!("# 复盘\n\n{exact}\n需附原文出处。\n");
    let mut checkpoint = serde_json::to_value(run.checkpoint(false)?)?;
    checkpoint["artifact_review"]["approved"] = json!([2]);
    let turn: Turn = serde_json::from_value(json!({
        "prompt":run.prompt, "model":"fixture", "workflow_id":"task-retrospective",
        "reply":"完成", "status":"Complete", "attachments":[run.attachments[0].name], "activities":[],
        "checkpoint":checkpoint, "artifacts":[{"name":"任务复盘.md","content":"未确认版本"},
            {"name":"任务复盘.md","content":source}]
    }))?;
    let (_, record) = app.history.begin(Some(task), turn, &run.attachments)?;
    app.turns.push(record.clone());
    assert!(Suggestion::new(&app.history, record.id, 0).is_err());
    app.start_skill_suggestion(record.id, 1);
    let suggestion = app
        .skill_suggestion
        .as_mut()
        .context("缺少复盘候选编辑器")?;
    let start = source.find(exact).unwrap();
    suggestion.baseline = Some(SkillPreview::installed(root, "check")?);
    suggestion.before = "每次复检都填旧日期。".into();

    let frame = |app: &mut App, events| {
        ctx.run(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                app.show_skill_suggestion(ctx);
                app.skill_preview_window(ctx);
            },
        )
    };
    let editor = egui::Id::new(("skill-suggestion-source", record.id, 1_usize));
    frame(&mut app, vec![]);
    let mut state = egui::TextEdit::load_state(&ctx, editor).context("找不到复盘原文输入框")?;
    let start_char = source[..start].chars().count();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(start_char),
            egui::text::CCursor::new(start_char + exact.chars().count()),
        )));
    state.store(&ctx, editor);
    let select = click("引用所选原文", frame(&mut app, vec![]))?;
    frame(&mut app, select);
    assert_eq!(app.skill_suggestion.as_ref().unwrap().after, exact);
    let preview = click("审阅候选版本", frame(&mut app, vec![]))?;
    frame(&mut app, preview);
    let candidate = app.skill_preview.as_ref().context("缺少技能版本审阅")?;
    assert!(candidate.review.as_ref().unwrap().origin.is_some());
    assert_eq!(
        candidate.preview.document(),
        original.replace("每次复检都填旧日期。", exact)
    );
    assert_eq!(
        SkillPreview::installed(root, "check")?.sha256,
        before.sha256
    );

    let mut changed = record.clone();
    changed.turn.artifacts[1].content.push_str("来源已被更改");
    app.history.save(&changed)?;
    let confirm = click("更新", frame(&mut app, vec![]))?;
    frame(&mut app, confirm);
    assert_eq!(
        SkillPreview::installed(root, "check")?.sha256,
        before.sha256
    );
    app.history.save(&record)?;
    let confirm = click("更新", frame(&mut app, vec![]))?;
    frame(&mut app, confirm);
    let installed = SkillPreview::installed(root, "check")?;
    assert_eq!(installed.reference_hashes, before.reference_hashes);
    let folder = root
        .join("plugins/check/.mocon-skill-versions")
        .join(&installed.sha256);
    let mut retained = zip::ZipArchive::new(fs::File::open(folder.join(".mocon-skill.zip"))?)?;
    let mut bytes = Vec::new();
    retained
        .by_name("check/assets/icon.bin")?
        .read_to_end(&mut bytes)?;
    assert_eq!(bytes, [1, 2, 255]);
    let origin = market::installed_skill_origin(root, "check")?.context("缺少复盘出处")?;
    assert_eq!(origin.baseline, before.sha256);
    assert_eq!(&source[origin.bytes], exact);
    app.change_skill_version(&ctx, "check", SkillVersionAction::Origin);
    assert_eq!(app.selected, Some(task));
    assert!(app.previews.activate(PreviewSource::Artifact(record.id, 1)));
    market::rollback_skill(root, "check")?;
    assert!(market::installed_skill_origin(root, "check")?.is_none());
    market::rollback_skill(root, "check")?;
    assert!(market::installed_skill_origin(root, "check")?.is_some());
    Ok(())
}

#[test]
fn desktop_skill_evaluation_runs_both_snapshots_and_saves_the_review() -> Result<()> {
    use super::{App, install_style, load_fonts};
    use crate::plugins::{cli, market};
    use axum::{Json, Router, routing::post};
    use serde_json::json;
    use std::{fs, time::Instant};

    let directory = tempfile::tempdir()?;
    let root = directory.path();
    cli::launch(
        root,
        ["install", "eval-comparison"]
            .map(std::ffi::OsString::from)
            .into_iter(),
    )?;
    let installed = root.join("plugins/check/SKILL.md");
    let incoming = root.join("candidate/SKILL.md");
    fs::create_dir_all(installed.parent().unwrap())?;
    fs::create_dir_all(incoming.parent().unwrap())?;
    let old = "---\nname: check\ndescription: Check a reading\n---\nAnswer BASELINE.\n";
    let next = old.replace("BASELINE", "CANDIDATE");
    fs::write(&installed, old)?;
    fs::write(&incoming, &next)?;
    let dataset = root.join("samples.json");
    fs::write(&dataset, br#"{"dataset_version":"1","cases":[{"id":"reading","prompt":"Use this original sample.","expected":{"reply":"BASELINE"}}]}"#)?;

    let mut app = App::open(root.into())?;
    let border = app
        .runtime
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))?;
    let address = border.local_addr()?;
    let change_during_run = dataset.clone();
    let upstream = Router::new().route(
        "/v1/chat/completions",
        post(move |Json(request): Json<Value>| {
            let dataset = change_during_run.clone();
            async move {
                let messages = &request["messages"];
                assert_eq!(messages[1]["content"], "Use this original sample.");
                let system = messages[0]["content"].as_str().unwrap();
                let answer = if system.contains("Answer BASELINE.") {
                    fs::write(dataset, "changed after the first request").unwrap();
                    "BASELINE"
                } else {
                    assert!(system.contains("Answer CANDIDATE."));
                    "CANDIDATE"
                };
                Json(json!({"choices":[{"message":{"content":answer},"finish_reason":"stop"}]}))
            }
        }),
    );
    let server = app
        .runtime
        .spawn(async move { axum::serve(border, upstream).await });
    let models = root.join("models.toml");
    fs::write(
        &models,
        format!(
            "[providers.test]\nbase_url='http://{address}/v1'\n[routes]\neval=[{{provider='test',model='test',tools=true}}]\n"
        ),
    )?;
    let (config, errors) = model_gateway::Config::load_file(&models)?;
    assert!(errors.is_empty());
    app.set_gateway(Some(Gateway::new(config)?));
    let preview = market::inspect_skill(&incoming)?;
    let fingerprint = preview.sha256.clone();
    app.present_skill_preview(preview, true);
    fs::write(&incoming, "candidate source replaced after preview")?;
    let review = app
        .skill_preview
        .as_mut()
        .and_then(|item| item.review.as_mut())
        .context("缺少审阅入口")?;
    review.dataset = Some(dataset.clone());
    review.model = "eval".to_owned();

    let ctx = egui::Context::default();
    install_style(&ctx, load_fonts());
    ctx.enable_accesskit();
    let frame = |app: &mut App, events| {
        ctx.run(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ctx| app.skill_preview_window(ctx),
        )
    };
    let click = |label, output: egui::FullOutput| -> Result<_> {
        let target = output
            .platform_output
            .accesskit_update
            .context("缺少无障碍节点")?
            .nodes
            .into_iter()
            .find(|(_, node)| node.label() == Some(label))
            .context("缺少评测按钮")?
            .0;
        Ok(vec![egui::Event::AccessKitActionRequest(
            egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click,
                target,
                data: None,
            },
        )])
    };
    let save = click("保存为样本版本", frame(&mut app, vec![]))?;
    frame(&mut app, save);
    let deadline = Instant::now() + Duration::from_secs(7);
    let snapshot = loop {
        frame(&mut app, vec![]);
        let review = app
            .skill_preview
            .as_ref()
            .and_then(|item| item.review.as_ref())
            .context("缺少审阅入口")?;
        if let Some(version) = review.datasets.first() {
            assert_eq!(review.dataset.as_ref(), Some(&version.path));
            break version.id.clone();
        }
        ensure!(
            review.dataset_import.is_some() && Instant::now() < deadline,
            "未保存本机样本版本：{:?}",
            review.dataset_error
        );
        std::thread::sleep(Duration::from_millis(10));
    };
    fs::write(dataset, "changed after saving")?;
    let begin = click("评测两版", frame(&mut app, vec![]))?;
    frame(&mut app, begin);
    let deadline = Instant::now() + Duration::from_secs(7);
    loop {
        frame(&mut app, vec![]);
        let review = app
            .skill_preview
            .as_ref()
            .and_then(|item| item.review.as_ref())
            .context("缺少审阅入口")?;
        if let Some(result) = &review.comparison.result {
            let report = result
                .as_ref()
                .map_err(|error| anyhow::anyhow!("{error:#}"))?;
            assert_eq!(report["regressions"][0]["case"]["id"], "reading");
            assert_eq!(report["skill_versions"]["source"], "loaded_skill");
            assert_eq!(report["candidate"]["dataset_snapshot_sha256"], snapshot);
            assert_eq!(
                report["skill_versions"]["candidate"]["version_sha256"],
                fingerprint
            );
            break;
        }
        ensure!(
            review.pending() && Instant::now() < deadline,
            "桌面技能评测未完成"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(fs::read_to_string(&installed)?, old);
    ctx.enable_accesskit();
    let update = click("更新并关联评测", frame(&mut app, vec![]))?;
    frame(&mut app, update);
    assert_eq!(
        market::SkillPreview::installed(root, "check")?.document(),
        next
    );
    let saved = market::installed_skill_review(root, "check")?.context("缺少已保存的评测")?;
    assert_eq!(
        saved["skill_versions"]["candidate"]["version_sha256"],
        fingerprint
    );
    server.abort();
    Ok(())
}
