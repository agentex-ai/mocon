use super::{heading};
use eframe::egui::{self, RichText, Ui};
use serde_json::Value;
use std::path::PathBuf;
use tokio::{runtime::Runtime, sync::oneshot};

mod batch;
pub(super) use batch::BatchDialog;

#[derive(Default)]
pub(super) struct Dialog {
    pub(super) baseline: Option<PathBuf>,
    pub(super) candidate: Option<PathBuf>,
    pub(super) budget: Option<PathBuf>,
    pending: Option<oneshot::Receiver<anyhow::Result<Value>>>,
    pub(super) result: Option<anyhow::Result<Value>>,
    saved_skill: Option<String>,
}

impl Dialog {
    pub(super) fn saved(skill: String, report: Value) -> Self {
        Self {
            saved_skill: Some(skill),
            result: Some(Ok(report)),
            ..Self::default()
        }
    }

    pub(super) fn pending(&self) -> bool {
        self.pending.is_some()
    }

    pub(super) fn poll(&mut self) {
        if let Some(pending) = &mut self.pending {
            let result = match pending.try_recv() {
                Ok(result) => Some(result),
                Err(oneshot::error::TryRecvError::Empty) => None,
                Err(oneshot::error::TryRecvError::Closed) => {
                    Some(Err(anyhow::anyhow!("比较任务已中止")))
                }
            };
            if let Some(result) = result {
                self.pending = None;
                self.result = Some(result);
            }
        }
    }

    pub(super) fn show(&mut self, ctx: &egui::Context, runtime: &Runtime) -> bool {
        self.poll();
        egui::Modal::new(egui::Id::new("eval-comparison"))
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
                    let title = self.saved_skill.as_ref().map_or_else(
                        || "评测报告对照".into(),
                        |name| format!("技能评测 · {name}"),
                    );
                    ui.label(heading(&title, 20.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("关闭").clicked() {
                            ui.close();
                        }
                    });
                });
                egui::ScrollArea::vertical()
                    .max_height((viewport.height() - 108.0).max(120.0))
                    .show(ui, |ui| self.contents(ui, runtime, None));
            })
            .should_close()
    }

    pub(super) fn contents(
        &mut self,
        ui: &mut Ui,
        runtime: &Runtime,
        versions: Option<(&str, &str)>,
    ) {
        self.controls(ui, runtime, versions);
        self.show_result(ui);
    }

    pub(super) fn controls(
        &mut self,
        ui: &mut Ui,
        runtime: &Runtime,
        versions: Option<(&str, &str)>,
    ) {
        if self.saved_skill.is_none() {
            ui.add_enabled_ui(!self.pending(), |ui| {
                let baseline = choose_file(ui, &mut self.baseline, "选择基线报告", false);
                let candidate = choose_file(ui, &mut self.candidate, "选择候选报告", false);
                let budget = choose_file(ui, &mut self.budget, "选择预算清单", true);
                if baseline || candidate || budget {
                    self.result = None;
                }
            });
            let reports = self.baseline.as_ref().zip(self.candidate.as_ref());
            let action = if self.pending() {
                "正在对照…"
            } else {
                "对照报告"
            };
            if ui
                .add_enabled(
                    reports.is_some() && !self.pending(),
                    egui::Button::new(action),
                )
                .clicked()
                && let Some((baseline, candidate)) = reports
            {
                let (baseline, candidate, budget) =
                    (baseline.clone(), candidate.clone(), self.budget.clone());
                let versions = versions.map(|(base, next)| (base.to_owned(), next.to_owned()));
                let (sender, receiver) = oneshot::channel();
                let repaint = ui.ctx().clone();
                runtime.spawn_blocking(move || {
                    let result = match versions {
                        Some((base, next)) => crate::eval_compare::compare_skill_report_files(
                            &baseline,
                            &candidate,
                            budget.as_deref(),
                            (&base, &next),
                        ),
                        None => crate::eval_compare::compare_report_files(
                            &baseline,
                            &candidate,
                            budget.as_deref(),
                        ),
                    };
                    let _ = sender.send(result);
                    repaint.request_repaint();
                });
                self.result = None;
                self.pending = Some(receiver);
            }
        }
    }

    pub(super) fn show_result(&self, ui: &mut Ui) {
        match &self.result {
            Some(Ok(report)) => show_report(ui, report),
            Some(Err(error)) => {
                ui.label(RichText::new(format!("评测对照失败 · {error:#}")).color(crate::ui::theme::red()));
            }
            None => {}
        }
    }
}

fn choose_file(ui: &mut Ui, file: &mut Option<PathBuf>, label: &str, budget: bool) -> bool {
    ui.horizontal_wrapped(|ui| {
        let mut changed = false;
        if ui.button(label).clicked() {
            let dialog = rfd::FileDialog::new().set_title(label);
            let dialog = if budget {
                dialog.add_filter("TOML", &["toml"])
            } else {
                dialog
            };
            if let Some(path) = dialog.pick_file() {
                *file = Some(path);
                changed = true;
            }
        }
        if let Some(path) = file {
            ui.label(
                path.file_name()
                    .unwrap_or(path.as_os_str())
                    .to_string_lossy(),
            )
            .on_hover_text(path.display().to_string());
            if budget && ui.button("移除预算清单").clicked() {
                *file = None;
                changed = true;
            }
        } else if budget {
            ui.label(RichText::new("可选").color(crate::ui::theme::muted()));
        }
        changed
    })
    .inner
}

fn show_report(ui: &mut Ui, report: &Value) {
    let regressions = report["regressions"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let improvements = report["improvements"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let passed = report["passed"] == true;
    let counts = &report["case_counts"];
    let outstanding =
        passed && report["kind"] == "skill" && counts["candidate_passed"] != counts["total"];
    let status = if outstanding {
        "仍有样本未通过"
    } else if passed {
        "对照通过"
    } else if regressions.is_empty() {
        "预算未通过"
    } else {
        "发现回退"
    };
    ui.separator();
    ui.label(heading(status, 18.0).color(if passed && !outstanding { crate::ui::theme::accent() } else { crate::ui::theme::red() }));
    let kind = match report["kind"].as_str() {
        Some("intent") => "工作流推荐",
        Some("document") => "文档阅读",
        Some("quote") => "报价验收",
        Some("skill") => "技能评测",
        _ => "评测",
    };
    ui.label(RichText::new(kind).color(crate::ui::theme::muted()));
    if report["skill_versions"]["source"] == "loaded_skill" {
        ui.label(RichText::new("版本指纹取自运行时加载的技能快照").color(crate::ui::theme::muted()));
    }
    let baseline = &report["baseline"];
    let candidate = &report["candidate"];
    egui::Grid::new("eval-comparison-metrics")
        .striped(true)
        .show(ui, |ui| {
            ui.label("指标");
            ui.label("基线");
            ui.label("候选");
            ui.end_row();
            ui.label("通过样本");
            ui.label(format!(
                "{} / {}",
                counts["baseline_passed"], counts["total"]
            ));
            ui.label(format!(
                "{} / {}",
                counts["candidate_passed"], counts["total"]
            ));
            ui.end_row();
            latency(
                ui,
                "推荐推理 P95",
                &baseline["inference_p95_ms"],
                &candidate["inference_p95_ms"],
            );
            latency(
                ui,
                "总耗时 P95",
                &baseline["p95_elapsed_ms"],
                &candidate["p95_elapsed_ms"],
            );
            for (field, mode) in [("runs", "正常执行"), ("recovery", "断点续跑")] {
                for goal in [false, true] {
                    let measurement = |metrics: &Value| {
                        metrics[field]
                            .as_array()
                            .and_then(|rows| rows.iter().find(|row| row["goal_mode"] == goal))
                            .map(|row| row["p95_elapsed_ms"].clone())
                            .unwrap_or_default()
                    };
                    let goal = if goal { "Goal 开" } else { "Goal 关" };
                    latency(
                        ui,
                        &format!("{mode} · {goal} P95"),
                        &measurement(baseline),
                        &measurement(candidate),
                    );
                }
            }
        });
    egui::CollapsingHeader::new(format!("回退样本 · {}", regressions.len()))
        .default_open(!regressions.is_empty())
        .show(ui, |ui| {
            for row in regressions {
                let reasons = row["reasons"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join("、");
                ui.label(format!("{} · {reasons}", case_label(&row["case"])));
                if let (Some(before), Some(after)) =
                    (row["baseline"].as_str(), row["candidate"].as_str())
                    && before != after
                {
                    ui.label(RichText::new(format!("{before} → {after}")).color(crate::ui::theme::muted()));
                }
            }
        });
    ui.collapsing(format!("改进样本 · {}", improvements.len()), |ui| {
        for row in improvements {
            ui.label(case_label(row));
        }
    });
    if let Some(checks) = report["budget"]["checks"].as_array() {
        egui::CollapsingHeader::new(format!("预算检查 · {}", checks.len()))
            .default_open(report["budget"]["passed"] != true)
            .show(ui, |ui| {
                for check in checks {
                    let metric = match check["metric"].as_str() {
                        Some("p95_elapsed_ms") => "总耗时 P95（ms）",
                        Some("p95_increase_percent") => "P95 增幅（%）",
                        Some("max_requests_per_trial") => "单次上游请求数",
                        Some("max_tool_schema_bytes") => "工具定义字节数",
                        Some("cost_per_correct_comparison") => "每份正确交付的费用",
                        _ => "预算项",
                    };
                    let status = match check["status"].as_str() {
                        Some("passed") => "通过",
                        Some("over_budget") => "超标",
                        _ => "缺少数据",
                    };
                    let actual = if check["actual"].is_null() && status == "超标" {
                        "超出可表示范围".into()
                    } else {
                        measure(&check["actual"], "")
                    };
                    ui.label(format!(
                        "{} · {metric} · {status}",
                        group_label(&check["group"])
                    ));
                    let unit = check["currency"].as_str().unwrap_or("");
                    ui.label(
                        RichText::new(format!(
                            "实测 {actual} {unit}  ·  上限 {} {unit}",
                            check["limit"]
                        ))
                        .color(crate::ui::theme::muted()),
                    );
                }
            });
    }
}

fn measure(value: &Value, unit: &str) -> String {
    value
        .as_number()
        .map_or_else(|| "—".into(), |number| format!("{number}{unit}"))
}

fn latency(ui: &mut Ui, label: &str, baseline: &Value, candidate: &Value) {
    if baseline.is_number() || candidate.is_number() {
        ui.label(label);
        ui.label(measure(baseline, " ms"));
        ui.label(measure(candidate, " ms"));
        ui.end_row();
    }
}

fn group_label(group: &Value) -> &'static str {
    match (group["goal_mode"].as_bool(), group["recovery"].as_bool()) {
        (Some(true), Some(true)) => "断点续跑 · Goal 开",
        (Some(false), Some(true)) => "断点续跑 · Goal 关",
        (Some(true), _) => "正常执行 · Goal 开",
        (Some(false), _) => "正常执行 · Goal 关",
        _ => "全部样本",
    }
}

fn case_label(case: &Value) -> String {
    let name = case["id"].as_str().unwrap_or("样本");
    if case["goal_mode"].is_null() {
        name.into()
    } else {
        format!("{name} · {}", group_label(case))
    }
}
