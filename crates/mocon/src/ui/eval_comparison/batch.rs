use super::{heading};
use crate::eval_compare::{BatchProgress, run_batch_observed};
use anyhow::{Context, Result, ensure};
use eframe::egui::{self, RichText, Ui};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use tokio::{
    runtime::Runtime,
    sync::{oneshot, watch},
};

#[derive(Default)]
pub(in crate::ui) struct BatchDialog {
    pub(in crate::ui) open: bool,
    manifest: Option<PathBuf>,
    archive: Option<PathBuf>,
    pending: Option<Pending>,
    result: Option<Result<Value>>,
}

struct Pending {
    result: oneshot::Receiver<Result<Value>>,
    progress: watch::Receiver<Option<BatchProgress>>,
    stop: Arc<AtomicBool>,
    executing: bool,
}

impl Drop for Pending {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl BatchDialog {
    fn start(&mut self, ui: &Ui, runtime: &Runtime, archive: PathBuf, manifest: Option<PathBuf>) {
        let executing = manifest.is_some();
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = stop.clone();
        let (updates, progress) = watch::channel(None);
        let (send, result) = oneshot::channel();
        let repaint = ui.ctx().clone();
        let handle = runtime.handle().clone();
        // ponytail: keep synchronous snapshot copies off the UI runtime's workers and shutdown path.
        let worker = std::thread::Builder::new()
            .name("mocon-eval-batch".into())
            .spawn(move || {
                let work = || -> Result<Value> {
                    let Some(path) = manifest else {
                        return read_assessment(&archive);
                    };
                    let path = path.canonicalize().context("找不到批次清单")?;
                    let source = fs::read_to_string(&path).context("无法读取批次清单")?;
                    let parent = path.parent().context("找不到批次清单目录")?;
                    handle.block_on(run_batch_observed(&source, parent, &archive, |progress| {
                        if cancel.load(Ordering::Relaxed) {
                            return false;
                        }
                        let _ = updates.send(Some(progress));
                        repaint.request_repaint();
                        true
                    }))
                };
                let _ = send.send(work());
                repaint.request_repaint();
            });
        match worker {
            Ok(_) => {
                self.result = None;
                self.pending = Some(Pending {
                    result,
                    progress,
                    stop,
                    executing,
                });
            }
            Err(error) => self.result = Some(Err(error).context("无法启动评测线程")),
        }
    }

    pub(in crate::ui) fn show(&mut self, ctx: &egui::Context, runtime: &Runtime) {
        if !self.open {
            return;
        }
        if let Some(job) = &mut self.pending {
            self.result = match job.result.try_recv() {
                Ok(result) => Some(result),
                Err(oneshot::error::TryRecvError::Empty) => None,
                Err(oneshot::error::TryRecvError::Closed) => {
                    Some(Err(anyhow::anyhow!("批次操作已中断")))
                }
            };
            if self.result.is_some() {
                self.pending = None;
            }
        }
        let modal = egui::Modal::new(egui::Id::new("eval-batch"))
            .frame(
                egui::Frame::new()
                    .fill(crate::ui::theme::paper())
                    .inner_margin(20)
                    .corner_radius(14),
            )
            .show(ctx, |ui| {
                let viewport = ctx.content_rect();
                ui.set_width((viewport.width() - 64.0).clamp(180.0, 640.0));
                ui.horizontal_wrapped(|ui| {
                    ui.label(heading("批量评测", 20.0));
                    if ui.button("关闭").clicked() {
                        ui.close();
                    }
                });
                egui::ScrollArea::vertical()
                    .max_height((viewport.height() - 130.0).max(120.0))
                    .show(ui, |ui| self.contents(ui, runtime));
            });
        if modal.should_close() {
            self.open = false;
        }
    }

    fn contents(&mut self, ui: &mut Ui, runtime: &Runtime) {
        ui.add_enabled_ui(self.pending.is_none(), |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button("选择批次清单").clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("TOML", &["toml"])
                        .pick_file()
                {
                    self.manifest = Some(path);
                    self.result = None;
                }
                if let Some(path) = &self.manifest {
                    ui.label(path.display().to_string());
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button("选择归档目录").clicked()
                    && let Some(path) = rfd::FileDialog::new().pick_folder()
                {
                    self.archive = Some(path);
                    self.result = None;
                }
                if let Some(path) = &self.archive {
                    ui.label(path.display().to_string());
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        self.manifest.is_some() && self.archive.is_some(),
                        egui::Button::new("运行或继续批次"),
                    )
                    .clicked()
                    && let Some(archive) = self.archive.clone()
                {
                    self.start(ui, runtime, archive, self.manifest.clone());
                }
                if ui
                    .add_enabled(
                        self.archive.is_some() && self.pending.is_none(),
                        egui::Button::new("读取归档结果"),
                    )
                    .clicked()
                    && let Some(archive) = self.archive.clone()
                {
                    self.start(ui, runtime, archive, None);
                }
            });
        });
        if let Some(job) = &self.pending {
            ui.separator();
            if let Some(progress) = &*job.progress.borrow() {
                ui.label(format!(
                    "第 {}/{} 轮 · {}",
                    progress.round,
                    progress.rounds,
                    lane_title(progress.lane)
                ));
            } else {
                ui.label(if job.executing {
                    "正在准备批次…"
                } else {
                    "正在读取归档…"
                });
            }
            if job.executing {
                if job.stop.load(Ordering::Relaxed) {
                    ui.label("本项保存后停止。");
                } else if ui.button("本项结束后停止").clicked() {
                    job.stop.store(true, Ordering::Relaxed);
                }
            }
        }
        match &self.result {
            Some(Ok(result)) => show_assessment(ui, result),
            Some(Err(error)) => {
                ui.colored_label(crate::ui::theme::red(), format!("{error:#}"));
            }
            None => {}
        }
    }
}

fn read_assessment(archive: &Path) -> Result<Value> {
    let path = archive.join("release.json");
    ensure!(
        path.symlink_metadata()
            .context("归档还没有发布验收结果")?
            .is_file(),
        "发布验收结果须为普通文件"
    );
    let report: Value = serde_json::from_reader(std::io::BufReader::new(fs::File::open(path)?))?;
    ensure!(
        report["ready"].is_boolean()
            && report["candidate_id"].is_string()
            && report["lanes"].is_object(),
        "发布验收结果格式无效"
    );
    Ok(json!({"release":report}))
}

fn lane_title(lane: &str) -> &str {
    match lane {
        "intent" => "意图识别",
        "document" => "文档阅读",
        "quote" => "报价",
        "skill" => "技能",
        _ => lane,
    }
}

fn show_assessment(ui: &mut Ui, summary: &Value) {
    let release = &summary["release"];
    let status = if release["ready"] == true {
        "通过发布验收"
    } else {
        "待通过发布验收"
    };
    ui.separator();
    ui.strong(format!(
        "{} · {status}",
        release["candidate_id"].as_str().unwrap_or_default()
    ));
    if summary["interrupted"] == true {
        ui.label(RichText::new("批次已停止，可从此归档继续。").color(crate::ui::theme::muted()));
    }
    if let Some(evaluated) = summary["evaluated_this_time"].as_u64() {
        ui.label(format!("本次执行 {evaluated} 项"));
    }
    if let Some(lanes) = release["lanes"].as_object() {
        for (name, lane) in lanes {
            ui.collapsing(
                format!(
                    "{} · 连续通过 {}/{}",
                    lane_title(name),
                    lane["consecutive_passes"],
                    lane["required_consecutive_runs"]
                ),
                |ui| {
                    for (index, assessment) in lane["assessments"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .enumerate()
                    {
                        let status = match assessment["status"].as_str().unwrap_or_default() {
                            "passed" => "通过",
                            "comparison_failed" => "对照未通过",
                            "missing_comparison" => "缺少对照结果",
                            "missing_evidence" => "缺少运行证据",
                            "missing_budget" => "缺少预算检查",
                            "below_pass_percent" => "未达到通过率",
                            _ => "状态未知",
                        };
                        ui.horizontal_wrapped(|ui| {
                            ui.label(format!("第 {} 轮 · {status}", index + 1));
                            if let Some(rate) = assessment["pass_percent"].as_f64() {
                                ui.label(format!("{rate:.1}%"));
                            }
                            if assessment["scope_changed"] == true {
                                ui.label(RichText::new("评测依据变化").color(crate::ui::theme::muted()));
                            }
                        });
                    }
                },
            );
        }
    }
}
