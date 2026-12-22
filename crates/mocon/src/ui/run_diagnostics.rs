use super::{CONTROL_SIZE, DETAIL_SIZE, RichText, RunLink, Ui, egui, heading};
use crate::{
    plugins::{McpServer, run_diagnostics as diagnostics},
    run::{Activity, ActivityKind},
    store::{History, WorkflowRuns, WorkflowRunsQuery},
};
use model_gateway::{ProviderStats, UpstreamFailure};
use std::{path::Path, time::Duration};
use tokio::{runtime::Runtime, task::JoinHandle};

pub(super) struct McpProbe {
    pub(super) workflow: String,
    result: McpProbeResult,
}

enum McpProbeResult {
    Waiting(JoinHandle<Result<diagnostics::McpCheck, String>>),
    Ready(Result<diagnostics::McpCheck, String>),
}

impl McpProbe {
    pub(super) fn start(runtime: &Runtime, workflow: String, server: McpServer) -> Self {
        let task = runtime.spawn(async move { diagnostics::check_mcp(&server).await });
        Self {
            workflow,
            result: McpProbeResult::Waiting(task),
        }
    }

    pub(super) fn running(&self) -> bool {
        matches!(self.result, McpProbeResult::Waiting(_))
    }

    pub(super) fn poll(&mut self, runtime: &Runtime, ctx: &egui::Context) {
        if let McpProbeResult::Waiting(task) = &mut self.result {
            if task.is_finished() {
                self.result = McpProbeResult::Ready(
                    runtime
                        .block_on(task)
                        .unwrap_or_else(|_| Err("MCP 连接检查未完成".into())),
                );
            } else {
                ctx.request_repaint_after(Duration::from_millis(80));
            }
        }
    }

    pub(super) fn show(&self, ui: &mut Ui) {
        match &self.result {
            McpProbeResult::Waiting(_) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("正在读取 MCP 工具目录…").color(crate::ui::theme::muted()));
                });
            }
            McpProbeResult::Ready(Ok(report)) => {
                ui.label(
                    RichText::new(format!(
                        "MCP 连接通过 · {} ms · {}",
                        report.elapsed_ms,
                        report.tools.join("、"),
                    ))
                    .color(crate::ui::theme::muted()),
                );
            }
            McpProbeResult::Ready(Err(error)) => {
                ui.colored_label(crate::ui::theme::red(), error);
            }
        }
    }
}

impl Drop for McpProbe {
    fn drop(&mut self) {
        if let McpProbeResult::Waiting(task) = &self.result {
            task.abort();
        }
    }
}

pub(super) struct AutomationReferences {
    pub(super) workflow: String,
    pending: Option<JoinHandle<anyhow::Result<Vec<String>>>>,
    rows: Vec<String>,
}

impl AutomationReferences {
    pub(super) fn button(ui: &mut Ui, title: &str) -> bool {
        let button = ui.small_button("查看自动化引用");
        button.widget_info(|| egui::WidgetInfo::labeled(
            egui::WidgetType::Button, button.enabled(), format!("查看 {title} 的自动化引用"),
        ));
        button.clicked()
    }

    pub(super) fn start(root: std::path::PathBuf, workflow: String, runtime: &Runtime) -> Self {
        let id = workflow.clone();
        Self {
            workflow,
            pending: Some(runtime.spawn_blocking(move || crate::plugins::automation_references(&root, &id))),
            rows: Vec::new(),
        }
    }

    pub(super) fn show(&mut self, ui: &mut Ui, runtime: &Runtime) {
        if let Some(task) = &self.pending {
            if !task.is_finished() {
                ui.spinner();
                ui.ctx().request_repaint_after(Duration::from_millis(100));
                return;
            }
            let task = self.pending.take().unwrap();
            let result = runtime.block_on(task).map_err(anyhow::Error::from).and_then(|rows| rows);
            self.rows = match result {
                Ok(rows) if rows.is_empty() => vec!["已保存的配置中没有启用的自动化入口引用此工作流。".into()],
                Ok(rows) => rows,
                Err(error) => vec![format!("无法读取自动化引用：{error:#}")],
            };
        }
        for row in &self.rows {
            ui.label(row);
        }
    }
}

pub(super) struct WorkflowHistory {
    workflow: String,
    title: String,
    filter: WorkflowRunsQuery,
    page: WorkflowPage,
}

fn workflow_trigger_label(trigger: &str) -> &'static str {
    match trigger {
        "scheduled" => "定时",
        "webhook" => "Webhook",
        "file_change" => "文件",
        "retry" => "重跑",
        _ => "手动",
    }
}

fn workflow_time_label(seconds: i64) -> Option<String> {
    Some(
        jiff::Timestamp::from_second(seconds)
            .ok()?
            .to_zoned(jiff::tz::TimeZone::system())
            .strftime("%m-%d %H:%M")
            .to_string(),
    )
}

enum WorkflowPage {
    Loading(JoinHandle<anyhow::Result<WorkflowRuns>>),
    Ready(anyhow::Result<WorkflowRuns>),
}

impl WorkflowPage {
    fn load(path: &Path, workflow: &str, filter: WorkflowRunsQuery, runtime: &Runtime) -> Self {
        let (path, workflow) = (path.to_owned(), workflow.to_owned());
        Self::Loading(runtime.spawn_blocking(move || {
            History::open_read_only(&path)?.workflow_runs(&workflow, filter)
        }))
    }
}

impl WorkflowHistory {
    pub(super) fn button(ui: &mut Ui, title: &str) -> bool {
        let button = ui.small_button("查看运行历史");
        button.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                button.enabled(),
                format!("查看 {title} 的运行历史"),
            )
        });
        button.clicked()
    }

    pub(super) fn start(path: &Path, workflow: String, title: String, runtime: &Runtime) -> Self {
        let filter = WorkflowRunsQuery::default();
        let page = WorkflowPage::load(path, &workflow, filter, runtime);
        Self {
            workflow,
            title,
            filter,
            page,
        }
    }

    pub(super) fn show(
        &mut self,
        ctx: &egui::Context,
        path: &Path,
        runtime: &Runtime,
    ) -> (bool, Option<RunLink>) {
        if let WorkflowPage::Loading(task) = &mut self.page {
            if task.is_finished() {
                self.page = WorkflowPage::Ready(
                    runtime
                        .block_on(task)
                        .map_err(anyhow::Error::from)
                        .and_then(|page| page),
                );
            } else {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
        let mut open = true;
        let mut target = None;
        let mut load = false;
        egui::Window::new("工作流运行历史")
            .open(&mut open)
            .collapsible(false)
            .default_width(440.0)
            .show(ctx, |ui| {
                ui.label(heading(&self.title, CONTROL_SIZE));
                ui.horizontal(|ui| {
                    load = ui.checkbox(&mut self.filter.failures_only, "只看失败").changed();
                    let label = if self.filter.before.is_some() {
                        "回到最新"
                    } else {
                        "刷新"
                    };
                    load |= ui
                        .add_enabled(matches!(self.page, WorkflowPage::Ready(_)), egui::Button::new(label))
                        .clicked();
                });
                if load {
                    self.filter.before = None;
                    return;
                }
                match &self.page {
                    WorkflowPage::Loading(_) => {
                        ui.spinner();
                    }
                    WorkflowPage::Ready(Err(error)) => {
                        ui.colored_label(ui.visuals().error_fg_color, format!("无法读取运行历史：{error:#}"));
                    }
                    WorkflowPage::Ready(Ok(page)) if page.runs.is_empty() => {
                        ui.label(if self.filter.failures_only {
                            "没有失败的运行"
                        } else {
                            "没有运行记录"
                        });
                    }
                    WorkflowPage::Ready(Ok(page)) => {
                        egui::ScrollArea::vertical()
                            .id_salt((&self.workflow, self.filter.before, self.filter.failures_only))
                            .max_height((ctx.content_rect().height() - 160.0).clamp(120.0, 440.0))
                            .show(ui, |ui| {
                                for run in &page.runs {
                                    ui.horizontal_wrapped(|ui| {
                                        if ui.link(&run.title).clicked() {
                                            target = Some(RunLink {
                                                task: run.task,
                                                turn: run.turn,
                                            });
                                        }
                                        let status = super::webhook_history::status_label(&run.status);
                                        ui.label(RichText::new(status).color(crate::ui::theme::muted()));
                                        if run.retry {
                                            ui.label(RichText::new("重跑").color(crate::ui::theme::muted()));
                                        }
                                        if let Some(trigger) = &run.trigger {
                                            ui.label(RichText::new(workflow_trigger_label(trigger)).color(crate::ui::theme::muted()));
                                        }
                                        if let Some(started_at) = run.started_at.and_then(workflow_time_label) {
                                            ui.label(RichText::new(started_at).color(crate::ui::theme::muted()));
                                        }
                                        if let Some(duration_ms) = run.duration_ms {
                                            let duration = if duration_ms < 1000 {
                                                format!("{duration_ms} ms")
                                            } else {
                                                format!("{:.1} s", duration_ms as f64 / 1000.0)
                                            };
                                            ui.label(RichText::new(duration).color(crate::ui::theme::muted()));
                                        }
                                        ui.label(RichText::new(&run.model).color(crate::ui::theme::muted()));
                                    });
                                }
                            });
                        if let Some(cursor) = page.next_before
                            && ui.button("更早的记录").clicked()
                        {
                            self.filter.before = Some(cursor);
                            load = true;
                        }
                    }
                }
            });
        if open && load {
            self.page = WorkflowPage::load(path, &self.workflow, self.filter, runtime);
            ctx.request_repaint();
        }
        (open, target)
    }
}

pub(super) fn failure_label(failure: UpstreamFailure) -> &'static str {
    match failure {
        UpstreamFailure::ContextTooLong => "上下文超长",
        UpstreamFailure::QuotaExhausted => "额度耗尽",
        UpstreamFailure::RateLimited => "上游请求受限",
        UpstreamFailure::Authentication => "凭据或访问权限异常",
        UpstreamFailure::Timeout => "上游超时",
        UpstreamFailure::ConnectionFailed => "连接失败",
        UpstreamFailure::Unavailable => "上游服务异常",
    }
}

pub(super) fn provider_availability(ui: &mut Ui, stats: &ProviderStats, chat: bool) {
    if stats.credentials_unavailable {
        ui.label(
            RichText::new("供应商凭据不可用")
                .color(crate::ui::theme::red())
                .size(DETAIL_SIZE),
        );
    }
    if chat && let Some(ms) = stats.backoff_ms {
        ui.label(
            RichText::new(format!("请求退避 · 约 {} 秒", ms.div_ceil(1000)))
                .color(crate::ui::theme::red())
                .size(DETAIL_SIZE),
        );
        ui.ctx()
            .request_repaint_after(Duration::from_millis(ms.min(1000)));
    }
    let Some(circuit) = &stats.circuit_breaker else {
        return;
    };
    let (status, tone) = match circuit.state {
        "open" => {
            let ms = circuit.retry_after_ms.max(1);
            ui.ctx()
                .request_repaint_after(Duration::from_millis(ms.min(1000)));
            (format!("熔断中 · 约 {} 秒后可探测", ms.div_ceil(1000)), crate::ui::theme::red())
        }
        "half_open" if circuit.probing => {
            ui.ctx().request_repaint_after(Duration::from_secs(1));
            ("正在恢复探测".into(), crate::ui::theme::muted())
        }
        "half_open" => ("等待恢复探测".into(), crate::ui::theme::muted()),
        _ if circuit.consecutive_failures > 0 => ("熔断监测中".into(), crate::ui::theme::muted()),
        _ => return,
    };
    ui.label(
        RichText::new(format!(
            "{status} · 连续失败 {} 次",
            circuit.consecutive_failures
        ))
        .color(tone)
        .size(DETAIL_SIZE),
    );
}

pub(super) fn show(ui: &mut Ui, activities: &[Activity]) {
    if activities.is_empty() {
        ui.label(RichText::new("暂无模型或工具记录").color(crate::ui::theme::muted()));
        return;
    }
    let counts = diagnostics::counts(activities);
    ui.label(
        RichText::new(format!(
            "模型 {} 次，响应异常 {} 次\n工具 {} 条，失败 {} 条",
            counts.model_attempts,
            counts.model_without_http + counts.model_http_errors,
            counts.tool_events,
            counts.tool_errors,
        ))
        .color(crate::ui::theme::muted())
        .size(DETAIL_SIZE),
    );
    let id = ui.make_persistent_id("diagnostics-page");
    let mut filter = ui
        .ctx()
        .data(|data| data.get_temp::<diagnostics::Query>(id))
        .unwrap_or_default();
    let toolbar = ui.horizontal_wrapped(|ui| {
        if ui.checkbox(&mut filter.failures_only, "只看失败").changed() {
            filter.before = None;
        }
        if filter.before.is_some() && ui.button("回到最新").clicked() {
            filter.before = None;
        }
    });
    let page = diagnostics::page(activities, filter);
    if page.steps.is_empty() {
        ui.label(
            RichText::new(if filter.failures_only {
                "没有失败步骤"
            } else {
                "没有更早的步骤"
            })
            .color(crate::ui::theme::muted()),
        );
    }
    for (number, entry) in page.steps {
        activity(ui, entry, Some(number));
    }
    if let Some(before) = page.next_before
        && ui.button("更早的步骤").clicked()
    {
        filter.before = Some(before);
        toolbar.response.scroll_to_me(Some(super::egui::Align::Min));
    }
    ui.ctx().data_mut(|data| data.insert_temp(id, filter));
}

pub(super) fn activity(ui: &mut Ui, entry: &Activity, number: Option<usize>) {
    let step_heading = |name: &str| match number {
        Some(number) => heading(&format!("{number}. {name}"), CONTROL_SIZE),
        None => heading(name, CONTROL_SIZE),
    };
    let tone = if diagnostics::failed(entry) && number.is_some() {
        crate::ui::theme::red()
    } else {
        crate::ui::theme::muted()
    };
    match &entry.kind {
        ActivityKind::Route {
            provider,
            model,
            status,
            latency_ms,
            failure,
        } => {
            ui.label(step_heading(provider));
            ui.label(RichText::new(model).size(DETAIL_SIZE).color(crate::ui::theme::muted()));
            let status = match (status, failure) {
                (Some(status), Some(failure)) => {
                    format!("HTTP {status} · {}", failure_label(*failure))
                }
                (Some(status), None) => format!("HTTP {status}"),
                (None, Some(failure)) => failure_label(*failure).to_owned(),
                (None, None) => "连接失败".into(),
            };
            ui.label(
                RichText::new(format!("{status} · {latency_ms} ms"))
                    .size(DETAIL_SIZE)
                    .color(tone),
            );
        }
        ActivityKind::Tool { title, ok, .. } => {
            ui.label(step_heading(title));
            ui.label(
                RichText::new(format!(
                    "{} · +{:.1} 秒",
                    if *ok { "完成" } else { "失败" },
                    entry.elapsed_ms as f64 / 1000.0,
                ))
                .size(DETAIL_SIZE)
                .color(if *ok { crate::ui::theme::muted() } else { crate::ui::theme::red() }),
            );
        }
    }
    ui.add_space(6.0);
}
