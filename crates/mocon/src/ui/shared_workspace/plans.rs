use super::{Destination, Id, Method, Mutation, Run, State, Target, Ui, egui};
use crate::{
    plugins::scheduler::{Calendar, reminder_label},
    ui::{
        heading, history_row,
        schedules::{calendar_label, duration_label, interval_label, short_prompt},
    },
};
use anyhow::Result;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::runtime::Runtime;

#[derive(Deserialize)]
pub(super) struct Plans {
    schedules: Vec<Plan>,
    next_before: Option<Id>,
    upcoming: Option<Upcoming>,
}

#[derive(Deserialize)]
struct Upcoming {
    id: Id,
    title: String,
    due_at: i64,
}

#[derive(Deserialize)]
pub(super) struct Plan {
    pub(super) id: Id,
    revision: String,
    prompt: String,
    name: Option<String>,
    due_at: Option<i64>,
    interval_seconds: i64,
    calendar: Option<Calendar>,
    enabled: bool,
    error: Option<String>,
    #[serde(default)]
    reminder: bool,
    #[serde(default)]
    allow_paired_run: bool,
}

#[derive(Deserialize)]
pub(super) struct Runs {
    runs: Vec<PlanRun>,
    next_before: Option<Id>,
    failures_only: Option<bool>,
}

#[derive(Deserialize)]
struct PlanRun {
    #[serde(flatten)]
    run: Run,
    task_id: Id,
    started_at: Option<i64>,
    duration_ms: Option<u64>,
    trigger: String,
    error: Option<String>,
}

pub(super) enum Draft {
    Reminder {
        revision: Option<String>,
        instruction: String,
    },
    Remove(String),
}

impl Plan {
    fn path(&self) -> String {
        format!("v1/schedules/{}", self.id.0)
    }

    fn timing(&self) -> String {
        let Some(due) = self.due_at else {
            return "单次计划已触发".into();
        };
        let status = if self.enabled { "下次" } else { "已暂停" };
        let due = reminder_label(due).unwrap_or_else(|_| "时间无效".into());
        format!("{status} · {due}")
    }
}

impl Mutation {
    fn schedule(
        method: Method,
        path: String,
        revision: Option<String>,
        body: Value,
        destination: Destination,
    ) -> Result<Self> {
        let mut mutation = Self::new(path, body, None)?;
        mutation.method = method;
        mutation.revision = revision;
        mutation.destination = destination;
        Ok(mutation)
    }
}

impl State {
    pub(super) fn show_plans(&mut self, ui: &mut Ui, runtime: &Runtime, plans: &Plans) {
        ui.label(heading("家庭节点计划", 21.0));
        if let Some(plan) = &plans.upcoming
            && let Ok(due) = reminder_label(plan.due_at)
            && ui.link(format!("下一项 · {} · {due}", plan.title)).clicked()
        {
            self.navigate(Target::Plan(plan.id.clone(), None, false));
        }
        if self.capabilities.schedule_reminders {
            if self.plan_draft.is_none() && ui.button("新建提醒").clicked() {
                self.plan_draft = Some(Draft::Reminder {
                    revision: None,
                    instruction: String::new(),
                });
            }
            self.show_plan_draft(ui, runtime, None);
        }
        if plans.schedules.is_empty() {
            ui.label("还没有计划。");
        }
        for plan in plans.schedules.iter().filter(|plan| {
            plans.upcoming.as_ref().is_none_or(|upcoming| upcoming.id != plan.id)
        }) {
            ui.push_id(&plan.id.0, |ui| {
                let name = plan.name.clone().unwrap_or_else(|| short_prompt(&plan.prompt));
                let title = format!("{name} · {}", plan.timing());
                if history_row(ui, &title, false).clicked() {
                    self.navigate(Target::Plan(plan.id.clone(), None, false));
                }
            });
        }
        if let Some(before) = &plans.next_before
            && ui.button("更早的计划").clicked()
        {
            self.navigate(Target::Plans(Some(before.clone())));
        }
    }

    pub(super) fn show_plan(&mut self, ui: &mut Ui, runtime: &Runtime, plan: &Plan, runs: &Runs) {
        ui.label(heading(plan.name.as_deref().unwrap_or(&plan.prompt), 21.0));
        if plan.name.is_some() {
            ui.label(&plan.prompt);
        }
        let repeat = plan.calendar.as_ref().map_or_else(
            || interval_label(plan.interval_seconds).into_owned(),
            calendar_label,
        );
        ui.label(egui::RichText::new(format!("{} · {repeat}", plan.timing())).color(crate::ui::theme::muted()));
        if let Some(error) = &plan.error {
            ui.colored_label(crate::ui::theme::red(), error);
        }
        if plan.reminder || plan.allow_paired_run {
            let ready = self.change.is_none() && self.retry.is_none() && self.plan_draft.is_none();
            ui.add_enabled_ui(ready, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let can_remind = self.capabilities.schedule_reminders;
                    let (can_run, action) = if plan.reminder {
                        (can_remind, "立即提醒")
                    } else {
                        (plan.allow_paired_run, "立即运行")
                    };
                    if can_run && ui.button(action).clicked() {
                        self.send_plan(
                            runtime,
                            Mutation::schedule(
                                Method::POST,
                                format!("{}/runs", plan.path()),
                                Some(plan.revision.clone()),
                                Value::Null,
                                Destination::Run,
                            ),
                        );
                    }
                    if !plan.reminder {
                        return;
                    }
                    if self.capabilities.text_reminder_edit && ui.button("修改提醒").clicked() {
                        self.plan_draft = Some(Draft::Reminder {
                            revision: Some(plan.revision.clone()),
                            instruction: String::new(),
                        });
                    }
                    if plan.due_at.is_some()
                        && (plan.enabled || can_remind)
                        && ui
                            .button(if plan.enabled { "暂停" } else { "启用" })
                            .clicked()
                    {
                        let action = if plan.enabled { "pause" } else { "enable" };
                        self.send_plan(
                            runtime,
                            Mutation::schedule(
                                Method::PATCH,
                                plan.path(),
                                Some(plan.revision.clone()),
                                json!({"action": action}),
                                Destination::Plan,
                            ),
                        );
                    }
                    if ui.button("删除提醒").clicked() {
                        self.plan_draft = Some(Draft::Remove(plan.revision.clone()));
                    }
                });
            });
            self.show_plan_draft(ui, runtime, Some(plan));
        }
        ui.separator();
        ui.strong("运行记录");
        let mut failures_only = runs.failures_only.unwrap_or(false);
        let older = matches!(self.target, Target::Plan(_, Some(_), _));
        ui.horizontal_wrapped(|ui| {
            if runs.failures_only.is_some() && ui.checkbox(&mut failures_only, "只看失败").changed() {
                self.navigate(Target::Plan(plan.id.clone(), None, failures_only));
            }
            if older && ui.small_button("返回最新").clicked() {
                self.navigate(Target::Plan(plan.id.clone(), None, failures_only));
            }
        });
        if runs.runs.is_empty() {
            ui.label(if failures_only { "此页没有失败的运行。" } else { "此页没有运行记录。" });
        }
        for entry in &runs.runs {
            ui.push_id(&entry.run.id.0, |ui| {
                let trigger = match entry.trigger.as_str() {
                    "scheduled" => "定时",
                    "manual" => "手动",
                    "retry" => "重试",
                    _ => "历史记录",
                };
                let mut title = format!("{trigger} · {}", entry.run.status());
                if let Some(time) = entry.started_at.and_then(|time| reminder_label(time).ok()) {
                    title.push_str(&format!(" · {time}"));
                }
                if let Some(ms) = entry.duration_ms {
                    let duration = duration_label(ms);
                    title.push_str(&format!(" · {duration}"));
                }
                if history_row(ui, &title, false).clicked() {
                    self.navigate(Target::Run(entry.task_id.clone(), entry.run.id.clone()));
                }
                if let Some(error) = &entry.error {
                    ui.add(egui::Label::new(egui::RichText::new(error).color(crate::ui::theme::red())).truncate());
                }
            });
        }
        if let Some(before) = &runs.next_before
            && ui.button("更早的运行").clicked()
        {
            self.navigate(Target::Plan(plan.id.clone(), Some(before.clone()), failures_only));
        }
    }

    fn show_plan_draft(&mut self, ui: &mut Ui, runtime: &Runtime, plan: Option<&Plan>) {
        let Some(draft) = &mut self.plan_draft else {
            return;
        };
        let mut mutation = None;
        let mut close = false;
        ui.add_enabled_ui(
            self.change.is_none() && self.retry.is_none(),
            |ui| match draft {
                Draft::Reminder {
                    revision,
                    instruction,
                } => {
                    ui.label("用一句话填写提醒内容和时间。未指定时区时使用家庭节点时区。");
                    let input = ui.add(
                        egui::TextEdit::singleline(instruction)
                            .hint_text("例如：10 分钟后提醒我开会")
                            .desired_width(340.0),
                    );
                    let stale = plan.is_some_and(|plan| revision.as_ref() != Some(&plan.revision));
                    if stale {
                        ui.label("计划已变化，请核对上方信息。");
                        if ui.button("按当前版本编辑").clicked() {
                            *revision = plan.map(|plan| plan.revision.clone());
                        }
                    }
                    let ready = ui.is_enabled() && !stale && !instruction.trim().is_empty();
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(ready, egui::Button::new("保存提醒"))
                            .clicked()
                            || (ready
                                && input.lost_focus()
                                && ui.input(|input| input.key_pressed(egui::Key::Enter)))
                        {
                            let text = instruction.trim();
                            let request = if let Some(plan) = plan {
                                Mutation::schedule(
                                    Method::PATCH,
                                    plan.path(),
                                    revision.clone(),
                                    json!({"action": "replace_reminder", "instruction": text}),
                                    Destination::Plan,
                                )
                            } else {
                                Mutation::schedule(
                                    Method::POST,
                                    "v1/schedules".into(),
                                    None,
                                    json!(text),
                                    Destination::Plan,
                                )
                            };
                            mutation = Some(request);
                        }
                        close = ui.button("取消").clicked();
                    });
                }
                Draft::Remove(revision) => {
                    if let Some(plan) = plan {
                        let unchanged = revision == &plan.revision;
                        ui.label(if unchanged {
                            "确认删除此提醒？"
                        } else {
                            "计划已变化，请重新确认。"
                        });
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(unchanged, egui::Button::new("确认删除"))
                                .clicked()
                            {
                                mutation = Some(Mutation::schedule(
                                    Method::DELETE,
                                    plan.path(),
                                    Some(revision.clone()),
                                    Value::Null,
                                    Destination::Plans,
                                ));
                            }
                            close = ui.button("取消").clicked();
                        });
                    }
                }
            },
        );
        if let Some(mutation) = mutation {
            self.send_plan(runtime, mutation);
        } else if close {
            self.plan_draft = None;
        }
    }

    fn send_plan(&mut self, runtime: &Runtime, mutation: Result<Mutation>) {
        match mutation {
            Ok(mutation) => self.send(runtime, mutation),
            Err(error) => self.error = Some(error.to_string()),
        }
    }
}

#[cfg(test)]
#[tokio::test]
async fn paired_desktop_manages_reminders_and_opens_the_original_run() -> Result<()> {
    use super::{TaskFilter, View};
    use crate::{edge::DesktopPeer, plugins};
    use anyhow::{Context, ensure};

    let home = tempfile::tempdir()?;
    let desktop = tempfile::tempdir()?;
    std::fs::create_dir(home.path().join("plugins"))?;
    std::fs::write(home.path().join("plugin-sources.toml"), "sources = []")?;
    for id in ["scheduler", "run-notifications"] {
        let listing = plugins::market::CATEGORIES
            .iter()
            .flat_map(|(_, listings)| *listings)
            .find(|listing| listing.id == id)
            .context("市场缺少计划所需插件")?;
        plugins::market::install(home.path(), listing).await?;
    }
    let ([invite, _], stop, service) = crate::edge::test_peer_home(home.path().into()).await?;
    let peer = DesktopPeer::connect(desktop.path(), Some(invite.link.into())).await?;
    let load = |target| View::load(&peer, target, TaskFilter::default());
    let View::Tasks(_, capabilities) = load(Target::default()).await? else {
        anyhow::bail!("无法读取家庭节点能力")
    };
    assert!(
        capabilities.paired_schedules
            && capabilities.schedule_reminders
            && capabilities.text_reminder_edit
    );

    let create = Mutation::schedule(
        Method::POST,
        "v1/schedules".into(),
        None,
        json!("10 分钟后提醒我开会"),
        Destination::Plan,
    )?;
    let Target::Plan(id, None, false) = create.send(peer.clone()).await? else {
        anyhow::bail!("未返回新计划")
    };
    assert!(matches!(create.send(peer.clone()).await?, Target::Plan(same, None, false) if same == id));
    let View::Plans(list) = load(Target::Plans(None)).await? else {
        anyhow::bail!("无法读取计划列表")
    };
    assert_eq!(list.schedules.len(), 1);
    let plan = &list.schedules[0];
    assert_eq!(plan.prompt, "开会");
    let stale = plan.revision.clone();
    let pause = Mutation::schedule(
        Method::PATCH,
        plan.path(),
        Some(stale.clone()),
        json!({"action":"pause"}),
        Destination::Plan,
    )?;
    assert!(matches!(pause.send(peer.clone()).await?, Target::Plan(same, None, false) if same == id));
    let edit = |revision: String| {
        Mutation::schedule(
            Method::PATCH,
            plan.path(),
            Some(revision),
            json!({"action":"replace_reminder", "instruction":"20 分钟后提醒我检查仪表"}),
            Destination::Plan,
        )
    };
    let error = edit(stale)?
        .send(peer.clone())
        .await
        .err()
        .context("旧版本竟然写入成功")?;
    assert_eq!(
        error
            .downcast_ref::<reqwest::Error>()
            .and_then(reqwest::Error::status),
        Some(reqwest::StatusCode::PRECONDITION_FAILED)
    );
    let View::Plan(paused, _) = load(Target::Plan(id.clone(), None, false)).await? else {
        anyhow::bail!("无法读取暂停后的计划")
    };
    edit(paused.revision.clone())?.send(peer.clone()).await?;
    let View::Plan(updated, _) = load(Target::Plan(id.clone(), None, false)).await? else {
        anyhow::bail!("无法读取修改后的提醒")
    };
    assert_eq!(updated.prompt, "检查仪表");
    assert!(!updated.enabled);
    assert!(updated.due_at > paused.due_at);

    let run = Mutation::schedule(
        Method::POST,
        format!("{}/runs", updated.path()),
        Some(updated.revision.clone()),
        Value::Null,
        Destination::Run,
    )?;
    let Target::Run(task, run_id) = run.send(peer.clone()).await? else {
        anyhow::bail!("立即提醒未返回运行")
    };
    assert!(
        matches!(run.send(peer.clone()).await?, Target::Run(same_task, same_run) if same_task == task && same_run == run_id)
    );
    let View::Plan(saved, history) = load(Target::Plan(id, None, false)).await? else {
        anyhow::bail!("无法读取运行记录")
    };
    assert_eq!(history.runs.len(), 1);
    assert!(history.runs[0].run.id == run_id && history.runs[0].task_id == task);
    assert_eq!(history.runs[0].trigger, "manual");
    assert_eq!(history.runs[0].duration_ms, Some(0));
    assert_eq!(saved.due_at, updated.due_at);
    let remove = Mutation::schedule(
        Method::DELETE,
        saved.path(),
        Some(saved.revision),
        Value::Null,
        Destination::Plans,
    )?;
    assert!(matches!(
        remove.send(peer.clone()).await?,
        Target::Plans(None)
    ));
    ensure!(
        matches!(load(Target::Run(task, run_id)).await?, View::Run(detail, _) if detail.run.prompt == "检查仪表"),
        "原运行无法打开"
    );

    stop.send(())
        .map_err(|_| anyhow::anyhow!("测试节点已停止"))?;
    service.await??;
    Ok(())
}
