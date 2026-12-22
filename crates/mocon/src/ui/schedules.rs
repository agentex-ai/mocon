use super::{App, Page, RichText, Run, RunLink, Ui, card, egui, heading, run};
use crate::{
    plugins::scheduler::{self, Action, Calendar, Input, KnowledgeReview, Plan},
    store::{History, ScheduleRun, knowledge::Summary},
};
use anyhow::{Context, Result, ensure};
use std::time::{Duration, Instant};
use tokio::task::JoinHandle;

const INTERVALS: [(i64, &str); 4] = [
    (0, "运行一次"),
    (3600, "每小时"),
    (86400, "每 24 小时"),
    (604800, "每 7 天"),
];
const RUN_PAGE: i64 = 10;
const WEEKDAYS: [&str; 7] = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];

#[derive(Default)]
pub(super) struct State {
    form: Option<Form>,
    editing: Option<Edit>,
    next_check: Option<Instant>,
    runs: Option<RunHistory>,
    reminder_save: Option<ReminderSave>,
    shared_request: Option<SharedRequest>,
}

struct ReminderSave {
    task: Option<i64>,
    instruction: String,
    pending: JoinHandle<Result<String>>,
}

enum SharedChange {
    Add,
    Edit,
    Act(Action, i64),
}

struct SharedRequest {
    change: SharedChange,
    pending: JoinHandle<Result<Option<(i64, i64)>>>,
}

struct RunHistory {
    schedule: i64,
    before: Option<i64>,
    failures_only: bool,
    page: RunPage,
}

enum RunPage {
    Unread,
    Reading(JoinHandle<Result<Vec<ScheduleRun>>>),
    Ready(Result<Vec<ScheduleRun>>),
}

impl State {
    pub(super) fn rescan(&mut self) {
        self.next_check = None;
    }
}

struct Form {
    input: Input,
    time: String,
    interval: i64,
}

struct Edit {
    previous: Plan,
    form: Form,
}

impl App {
    pub(super) fn reminder_instruction(&self) -> bool {
        !self.draft.generic
            && self.draft.workflow.is_none()
            && scheduler::is_reminder_instruction(&self.draft.text)
    }

    pub(super) fn can_create_text_reminder(&self) -> bool {
        self.notifications.is_some()
            && self
                .scheduler
                .as_ref()
                .is_some_and(|state| state.reminder_save.is_none())
            && (self.can_write_schedules() || self.devices.local_home().is_some())
    }

    pub(super) fn create_text_reminder(&mut self, ctx: &egui::Context) {
        if !self.can_create_text_reminder() {
            self.fail(
                "无法设置提醒",
                "请启用计划任务与任务通知，并确认当前工作区可写",
            );
            return;
        }
        let instruction = self.draft.text.trim().to_owned();
        let selected = self.selected;
        if self.can_write_schedules() {
            let saved = scheduler::parse_reminder(
                &instruction,
                jiff::Timestamp::now(),
                &jiff::tz::TimeZone::system(),
            )
            .and_then(|(input, due)| {
                let label = scheduler::reminder_label(due)?;
                self.history.add_schedule(&input, due, 0)?;
                Ok(label)
            });
            self.finish_text_reminder(ctx, selected, &instruction, saved);
        } else if let Some(host) = self.devices.local_home() {
            let sent = instruction.clone();
            let pending = self
                .runtime
                .spawn(async move { host.create_reminder(sent).await });
            self.scheduler.as_mut().unwrap().reminder_save = Some(ReminderSave {
                task: selected,
                instruction,
                pending,
            });
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    pub(super) fn poll_reminder_save(&mut self, ctx: &egui::Context) {
        let Some(state) = self.scheduler.as_mut() else {
            return;
        };
        let Some(save) = &state.reminder_save else {
            return;
        };
        if !save.pending.is_finished() {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        let save = state.reminder_save.take().unwrap();
        let result = self
            .runtime
            .block_on(save.pending)
            .map_err(anyhow::Error::from)
            .and_then(|result| result);
        self.finish_text_reminder(ctx, save.task, &save.instruction, result);
    }

    pub(super) fn poll_shared_schedule_request(&mut self, ctx: &egui::Context) {
        let Some(state) = &mut self.scheduler else {
            return;
        };
        let Some(request) = &state.shared_request else {
            return;
        };
        if !request.pending.is_finished() {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        let request = state.shared_request.take().unwrap();
        let result = self
            .runtime
            .block_on(request.pending)
            .map_err(anyhow::Error::from)
            .and_then(|result| result);
        match result {
            Ok(run) => {
                let notice = match request.change {
                    SharedChange::Add => {
                        let _ = state.form.take_if(|form| form.input.knowledge_review.is_some());
                        "计划已添加"
                    }
                    SharedChange::Edit => {
                        state.editing = None;
                        "计划已更新"
                    }
                    SharedChange::Act(Action::Run, _) => "计划已触发",
                    SharedChange::Act(Action::Pause, _) => "计划已暂停",
                    SharedChange::Act(Action::Enable, _) => "计划已启用",
                    SharedChange::Act(Action::Delete, id) => {
                        let _ = state.runs.take_if(|view| view.schedule == id);
                        "计划已删除"
                    }
                };
                self.notice = Some((notice.into(), false));
                if let Some((task, turn)) = run {
                    if self.page == Page::Schedules {
                        self.open_saved_run(task, turn);
                    } else {
                        self.run_notice = Some((RunLink { task, turn }, notice));
                    }
                }
                ctx.request_repaint();
            }
            Err(error) => self.fail("计划操作失败", error),
        }
    }

    fn finish_text_reminder(
        &mut self,
        ctx: &egui::Context,
        task: Option<i64>,
        instruction: &str,
        saved: Result<String>,
    ) {
        match saved {
            Ok(label) => {
                if let Some(state) = &mut self.scheduler {
                    state.rescan();
                }
                if self.page == Page::Task
                    && self.selected == task
                    && self.draft.text.trim() == instruction
                {
                    self.draft.text.clear();
                    self.page = Page::Schedules;
                }
                self.notice = Some((format!("提醒已设置，下次触发于 {label}"), false));
                ctx.request_repaint();
            }
            Err(error) => self.fail("无法设置提醒", error),
        }
    }

    fn scheduled_run(&self, input: &Input) -> Result<Run> {
        let gateway = self.gateway.as_ref().context("请先配置模型路由")?;
        scheduler::prepare(
            &self.history,
            &self.history_path,
            gateway,
            &self.workflows,
            input,
        )
    }

    fn can_write_schedules(&self) -> bool {
        self.pending_save.is_none()
            && self.execution_lock.is_some()
            && self.restore.is_none()
            && !self.restored
    }

    fn can_start_schedule(&self, plan: &Plan) -> bool {
        self.can_write_schedules()
            && self.can_configure_schedule(&plan.input)
            && (plan.input.reminder || self.job.is_none())
    }

    fn can_configure_schedule(&self, input: &Input) -> bool {
        if input.knowledge_review.is_some() {
            self.knowledge_review_enabled()
        } else if input.reminder {
            self.notifications.is_some()
        } else {
            self.gateway.is_some()
        }
    }

    pub(super) fn poll_schedules(&mut self, ctx: &egui::Context) {
        if self.scheduler.is_none() || !self.can_write_schedules() {
            return;
        }
        let clock = Instant::now();
        let state = self.scheduler.as_mut().unwrap();
        if let Some(next) = state.next_check
            && next > clock
        {
            ctx.request_repaint_after(next - clock);
            return;
        }
        // Check the wall clock periodically so a sleeping desktop or clock adjustment is picked up.
        let delay = match self.run_due_schedule(ctx) {
            Ok(delay) => delay,
            Err(error) => {
                self.fail("检查计划任务失败", error);
                Duration::from_secs(15)
            }
        };
        self.scheduler.as_mut().unwrap().next_check = Some(clock + delay);
        ctx.request_repaint_after(delay);
    }

    fn run_schedule_now(&mut self, ctx: &egui::Context, plan: &Plan) -> Result<()> {
        ensure!(self.can_start_schedule(plan), "当前无法启动计划任务");
        if plan.input.reminder {
            let (task, record) = self.history.begin_manual_schedule(
                plan.id,
                scheduler::now()?,
                plan.input.reminder_turn()?,
                &[],
            )?;
            self.refresh_tasks();
            self.open_saved_run(task, record.id);
            return Ok(());
        }
        if plan.input.knowledge_review.is_some() {
            let (turn, review) = plan.input.prepare_knowledge_review(&self.history)?;
            let (task, record) = self.history.begin_manual_schedule(
                plan.id, scheduler::now()?, turn, &[],
            )?;
            let turn = record.id;
            self.spawn_scheduled_review(ctx, task, record, review);
            self.open_saved_run(task, turn);
            return Ok(());
        }
        let gateway = self.gateway.as_ref().context("请先配置模型路由")?;
        let (run, checkpoint) = scheduler::authorized_run(
            &self.history,
            &self.history_path,
            gateway,
            &self.workflows,
            &plan.input,
        )?;
        let (task, record) = self.history.begin_manual_schedule(
            plan.id,
            scheduler::now()?,
            run.pending_turn(None, &checkpoint),
            &run.attachments,
        )?;
        self.refresh_tasks();
        self.spawn_run(ctx, task, record, run, checkpoint);
        self.select(Some(task));
        Ok(())
    }

    fn act_on_schedule(
        &mut self,
        ctx: &egui::Context,
        state: &mut State,
        plan: &Plan,
        action: Action,
    ) -> Result<()> {
        ensure!(state.shared_request.is_none(), "正在处理计划操作");
        if let Some(home) = self.devices.local_home() {
            let id = plan.id;
            let plan = plan.clone();
            state.shared_request = Some(SharedRequest {
                change: SharedChange::Act(action, id),
                pending: self.runtime.spawn(async move { home.act_on_schedule(plan, action).await }),
            });
            ctx.request_repaint_after(Duration::from_millis(100));
            return Ok(());
        }
        ensure!(self.can_write_schedules(), "当前无法更新计划任务");
        match action {
            Action::Run => self.run_schedule_now(ctx, plan)?,
            Action::Pause => self.history.pause_schedule(plan.id, None)?,
            Action::Enable => {
                let input = self.confirm_schedule_input(&plan.input)?;
                self.history.enable_schedule(plan.id, &input)?;
            }
            Action::Delete => {
                self.history.remove_schedule(plan.id)?;
                let _ = state.runs.take_if(|view| view.schedule == plan.id);
            }
        }
        state.rescan();
        ctx.request_repaint();
        Ok(())
    }

    fn run_due_schedule(&mut self, ctx: &egui::Context) -> Result<Duration> {
        let reviews = self.job.is_none() && self.knowledge_review_enabled();
        match scheduler::start_due(
            &mut self.history,
            &self.history_path,
            self.gateway.as_ref().filter(|_| self.job.is_none()),
            &self.workflows,
            self.notifications.is_some(),
            reviews,
        )? {
            scheduler::Due::Wait(delay) => Ok(delay),
            scheduler::Due::Paused(error) => {
                self.fail("计划已暂停", error);
                Ok(Duration::from_secs(1))
            }
            scheduler::Due::Reminder { task, turn, text } => {
                self.refresh_tasks();
                self.notify_run(
                    ctx,
                    RunLink { task, turn },
                    "查看到期提醒",
                    "Mocon 到期提醒",
                    Some(&text),
                );
                Ok(Duration::from_secs(1))
            }
            scheduler::Due::Started(started) => {
                let scheduler::ScheduledRun {
                    task,
                    record,
                    run,
                    checkpoint,
                } = *started;
                self.refresh_tasks();
                self.spawn_run(ctx, task, record, run, checkpoint);
                Ok(Duration::from_secs(1))
            }
            scheduler::Due::KnowledgeReview { task, record, review } => {
                self.spawn_scheduled_review(ctx, task, record, review);
                Ok(Duration::from_secs(1))
            }
        }
    }

    fn spawn_scheduled_review(
        &mut self,
        ctx: &egui::Context,
        task: i64,
        record: super::Record,
        review: run::knowledge_review::Review,
    ) {
        self.refresh_tasks();
        let repaint = ctx.clone();
        self.job = Some(run::Job::spawn_knowledge_review(
            self.runtime.handle(), task, record, review, move || repaint.request_repaint(),
        ));
    }

    fn default_schedule_time(&self) -> String {
        scheduler::now()
            .and_then(|now| self.history.schedule_label(now + 3600))
            .unwrap_or_default()
    }

    fn schedule_form(&self) -> Form {
        Form {
            input: Input {
                prompt: self.draft.text.clone(),
                name: String::new(),
                model: self.model.clone(),
                workflow: self.selected_workflow().map(|workflow| workflow.id.clone()),
                source_turn: None,
                goal: self.draft.goal,
                scope: 0,
                reminder: false,
                calendar: None,
                group_runs: false,
                allow_paired_run: false,
                knowledge_review: None,
            },
            time: self.default_schedule_time(),
            interval: 0,
        }
    }

    pub(super) fn open_knowledge_review_schedule(&mut self, page: &Summary) {
        let time = self.default_schedule_time();
        if let Some(state) = &mut self.scheduler {
            let mut input = Input::for_knowledge_review(KnowledgeReview::selected(page));
            input.prompt = format!("复核网页引文 · {}", page.title);
            input.group_runs = true;
            state.form = Some(Form {
                input,
                time,
                interval: 86_400,
            });
            self.page = Page::Schedules;
        }
    }

    fn fill_schedule_from(&self, id: i64, form: &mut Form) -> Result<()> {
        let record = self
            .turns
            .iter()
            .find(|record| record.id == id)
            .context("找不到原提问")?;
        let turn = &record.turn;
        let workflow = if let Some(id) = &turn.workflow_id {
            Some(id.clone())
        } else if let Some(title) = &turn.workflow {
            Some(
                self.workflows
                    .iter()
                    .find(|workflow| &workflow.title == title)
                    .context("请先安装原工作流")?
                    .id
                    .clone(),
            )
        } else {
            None
        };
        form.input = Input {
            prompt: turn.prompt.clone(),
            name: std::mem::take(&mut form.input.name),
            model: turn.model.clone(),
            workflow,
            source_turn: Some(id),
            goal: turn.checkpoint.as_ref().is_some_and(run::Checkpoint::goal),
            scope: 0,
            reminder: false,
            calendar: form.input.calendar.take(),
            group_runs: form.input.group_runs,
            allow_paired_run: form.input.allow_paired_run,
            knowledge_review: None,
        };
        Ok(())
    }

    fn confirm_schedule_input(&self, input: &Input) -> Result<Input> {
        let name = scheduler::plan_name(&input.name)?;
        if input.knowledge_review.is_some() {
            let mut input = input.clone();
            input.name = name;
            input.confirm_knowledge_review(&self.history, self.knowledge_review_enabled())?;
            return Ok(input);
        }
        if input.reminder {
            ensure!(self.notifications.is_some(), "请先安装任务通知插件");
            let mut refreshed = Input::reminder(&input.prompt)?;
            refreshed.name = name;
            refreshed.calendar = input.calendar.clone();
            refreshed.group_runs = input.group_runs;
            return Ok(refreshed);
        }
        let run = self.scheduled_run(input)?;
        let mut input = input.clone();
        input.name = name;
        input.goal &= run.compares_quotes();
        input.scope = run.checkpoint(input.goal)?.scope_id();
        Ok(input)
    }

    fn save_schedule_form(
        &mut self,
        ctx: &egui::Context,
        state: &mut State,
        form: &Form,
        previous: Option<&Plan>,
    ) -> Result<bool> {
        ensure!(state.shared_request.is_none(), "正在处理计划操作");
        let home = if self.can_write_schedules() {
            None
        } else {
            Some(self.devices.local_home().context("当前无法保存计划任务")?)
        };
        let now = scheduler::now()?;
        let (due, interval) = if let Some(calendar) = &form.input.calendar {
            (calendar.next_after(now)?, 0)
        } else {
            let time = form.time.trim();
            let due = match previous
                .filter(|plan| plan.due_label.as_deref() == Some(time))
                .and_then(|plan| plan.due)
            {
                Some(due) => due,
                None => self.history.schedule_time(time)?,
            };
            (due, form.interval)
        };
        if let Some(home) = home {
            let input = form.input.clone();
            let previous = previous.cloned();
            state.shared_request = Some(SharedRequest {
                change: if previous.is_some() { SharedChange::Edit } else { SharedChange::Add },
                pending: self.runtime.spawn(async move {
                    home.save_schedule(input, previous, due, interval).await.map(|()| None)
                }),
            });
            ctx.request_repaint_after(Duration::from_millis(100));
            return Ok(false);
        }
        scheduler::validate_timing(&self.history, now, due, interval)?;
        let input = self.confirm_schedule_input(&form.input)?;
        match previous {
            Some(plan) => self.history.replace_schedule(plan, &input, due, interval),
            None => self.history.add_schedule(&input, due, interval),
        }?;
        Ok(true)
    }

    fn schedule_fields(&mut self, ui: &mut Ui, form: &mut Form, editing: bool) {
        let label = ui.label("名称（选填）");
        ui.add(
            egui::TextEdit::singleline(&mut form.input.name)
                .desired_width(f32::INFINITY)
                .hint_text("留空时显示提问")
                .char_limit(scheduler::MAX_NAME_CHARS),
        )
        .labelled_by(label.id);
        let knowledge = form.input.knowledge_review.is_some();
        if !knowledge {
            ui.add_enabled(
                self.notifications.is_some() || form.input.reminder,
                egui::Checkbox::new(&mut form.input.reminder, "纯文本提醒"),
            )
            .on_disabled_hover_text("安装任务通知插件后可创建提醒");
        }
        ui.checkbox(&mut form.input.group_runs, "将运行记录归入同一会话");
        if !form.input.reminder {
            ui.checkbox(&mut form.input.allow_paired_run, "允许配对设备立即运行");
        }
        if !form.input.reminder && !knowledge {
            ui.horizontal_wrapped(|ui| {
                let mut from = None;
                if !self.turns.is_empty() {
                    ui.menu_button("载入本任务提问", |ui| {
                        for record in self.turns.iter().rev() {
                            let label = short_prompt(&record.turn.prompt);
                            if ui.button(label).clicked() {
                                from = Some(record.id);
                                ui.close();
                            }
                        }
                    });
                }
                if let Some(id) = from
                    && let Err(error) = self.fill_schedule_from(id, form)
                {
                    self.fail("无法载入提问", error);
                }
                if form.input.source_turn.is_some() && ui.button("解除原附件关联").clicked()
                {
                    form.input.source_turn = None;
                }
            });
            if form.input.source_turn.is_none() && !self.draft.attachments.is_empty() {
                ui.label(
                    RichText::new("计划可以使用已保存提问的附件。请从上方载入原提问。")
                        .color(crate::ui::theme::muted()),
                );
            }
        }
        if let Some(target) = form.input.knowledge_review {
            ui.label(&form.input.prompt);
            ui.label(RichText::new(format!("知识页版本 {}", target.revision)).color(crate::ui::theme::muted()));
            if editing && ui.button("加载知识页当前版本").clicked() {
                match self.history.knowledge_page(target.page_id) {
                    Ok(Some(page)) if page.has_web_sources() => {
                        form.input.knowledge_review = Some(KnowledgeReview::selected(&page.summary));
                        form.input.prompt = format!("复核网页引文 · {}", page.summary.title);
                    }
                    Ok(_) => self.fail("无法加载知识页", "页面已移除或没有网页引文"),
                    Err(error) => self.fail("无法加载知识页", error),
                }
            }
        } else {
            let input_label = if form.input.reminder {
                "提醒内容"
            } else {
                "任务提问"
            };
            ui.add(
                egui::TextEdit::multiline(&mut form.input.prompt)
                    .desired_width(f32::INFINITY)
                    .desired_rows(3)
                    .hint_text(input_label)
                    .char_limit(run::MAX_PROMPT),
            )
            .on_hover_text(input_label);
        }
        let mut calendar_enabled = form.input.calendar.is_some();
        if ui.checkbox(&mut calendar_enabled, "按日历重复").changed() {
            form.input.calendar = calendar_enabled.then(|| Calendar {
                time: form.time.get(11..16).unwrap_or("09:00").to_owned(),
                timezone: scheduler::local_timezone(),
                weekdays: (1..=7).collect(),
                month_day: None,
            });
        }
        if let Some(calendar) = &mut form.input.calendar {
            ui.horizontal_wrapped(|ui| {
                ui.label("时间");
                ui.add(
                    egui::TextEdit::singleline(&mut calendar.time)
                        .desired_width(54.0)
                        .hint_text("HH:MM")
                        .char_limit(5),
                )
                .on_hover_text("所选时区的时间");
                ui.label("时区");
                ui.add(
                    egui::TextEdit::singleline(&mut calendar.timezone)
                        .desired_width(142.0)
                        .hint_text("Asia/Shanghai")
                        .char_limit(128),
                )
                .on_hover_text("IANA 时区");
            });
            ui.horizontal_wrapped(|ui| {
                let monthly = calendar.month_day.is_some();
                if ui.selectable_label(!monthly, "按星期").clicked() && monthly {
                    calendar.month_day = None;
                    calendar.weekdays = (1..=7).collect();
                }
                if ui.selectable_label(monthly, "按月").clicked() && !monthly {
                    calendar.month_day = Some(1);
                    calendar.weekdays.clear();
                }
            });
            if let Some(day) = calendar.month_day.as_mut() {
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::DragValue::new(day)
                            .range(1..=31)
                            .prefix("每月 ")
                            .suffix(" 日"),
                    );
                    if *day > 28 {
                        ui.label(RichText::new("短月在月末运行").color(crate::ui::theme::muted()));
                    }
                });
            } else {
                ui.horizontal_wrapped(|ui| {
                    for (day, label) in (1..=7).zip(WEEKDAYS) {
                        let mut selected = calendar.weekdays.contains(&day);
                        if ui.checkbox(&mut selected, label).changed() {
                            if selected {
                                calendar.weekdays.insert(day);
                            } else {
                                calendar.weekdays.remove(&day);
                            }
                        }
                    }
                });
            }
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.label(if editing {
                    "下次运行"
                } else {
                    "首次运行"
                });
                ui.add(
                    egui::TextEdit::singleline(&mut form.time)
                        .desired_width(142.0)
                        .hint_text("YYYY-MM-DD HH:MM")
                        .char_limit(16),
                )
                .on_hover_text("本机时间，格式 YYYY-MM-DD HH:MM");
                egui::ComboBox::from_id_salt("schedule-interval")
                    .selected_text(interval_label(form.interval))
                    .show_ui(ui, |ui| {
                        for (seconds, label) in INTERVALS {
                            ui.selectable_value(&mut form.interval, seconds, label);
                        }
                    });
                if form.interval > 0 {
                    ui.add(
                        egui::DragValue::new(&mut form.interval)
                            .range(1..=i64::MAX)
                            .suffix(" 秒"),
                    )
                    .on_hover_text("重复计划的触发间隔");
                }
            });
        }
        if let Some(calendar) = &form.input.calendar {
            egui::CollapsingHeader::new("预览触发时间").show(ui, |ui| {
                match scheduler::now().and_then(|now| calendar.preview(now)) {
                    Ok(occurrences) => {
                        for occurrence in occurrences {
                            ui.label(occurrence.local_time);
                        }
                    }
                    Err(error) => {
                        ui.colored_label(crate::ui::theme::red(), error.to_string());
                    }
                }
            });
        }
        if !form.input.reminder && !knowledge {
            ui.horizontal_wrapped(|ui| {
                ui.label("模型");
                egui::ComboBox::from_id_salt("schedule-model")
                    .selected_text(&form.input.model)
                    .show_ui(ui, |ui| {
                        if let Some(gateway) = &self.gateway {
                            for model in gateway.routes().keys() {
                                ui.selectable_value(&mut form.input.model, model.clone(), model);
                            }
                        }
                    });
                ui.label("工作流");
                let workflow = self
                    .workflows
                    .iter()
                    .find(|item| Some(&item.id) == form.input.workflow.as_ref());
                let title = workflow.map_or(
                    if form.input.workflow.is_some() {
                        "插件未安装"
                    } else {
                        "通用任务"
                    },
                    |workflow| &workflow.title,
                );
                egui::ComboBox::from_id_salt("schedule-workflow")
                    .selected_text(title)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut form.input.workflow, None, "通用任务");
                        for workflow in self
                            .workflows
                            .iter()
                            .filter(|workflow| !workflow.kind.is_native_file())
                        {
                            ui.selectable_value(
                                &mut form.input.workflow,
                                Some(workflow.id.clone()),
                                &workflow.title,
                            );
                        }
                    });
                if workflow.is_some_and(|workflow| workflow.compares_quotes()) {
                    ui.checkbox(&mut form.input.goal, "Goal Mode");
                }
            });
        }
    }

    pub(super) fn show_schedules(&mut self, ui: &mut Ui) {
        let Some(mut state) = self.scheduler.take() else {
            return;
        };
        let mut form = state.form.take().unwrap_or_else(|| self.schedule_form());
        let hosted = self.devices.local_home().is_some();
        let editable = state.shared_request.is_none()
            && (self.can_write_schedules() || hosted);
        let ctx = ui.ctx().clone();
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.label(heading("计划任务", 24.0));
            let mut jump_to = None;
            if let Ok(Some(plan)) = self.history.next_schedule(
                self.gateway.is_some(), self.notifications.is_some(), self.knowledge_review_enabled(),
            ) && let Some(due) = &plan.due_label
                && ui.link(format!("下一项 · {} · {due}", short_prompt(plan.display_name()))).clicked()
            {
                jump_to = Some(plan.id);
            }
            if state.shared_request.is_some() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("正在处理计划操作…");
                });
            }
            ui.add_space(8.0);
            card(ui, |ui| {
                let knowledge = form.input.knowledge_review.is_some();
                let title = if knowledge { "新建引文复核计划" } else { "新建计划" };
                ui.label(heading(title, 16.0));
                ui.add_enabled_ui(state.shared_request.is_none(), |ui| {
                    self.schedule_fields(ui, &mut form, false);
                });
                if ui
                    .add_enabled(
                        editable && self.can_configure_schedule(&form.input),
                        egui::Button::new("添加计划"),
                    )
                    .clicked()
                {
                    match self.save_schedule_form(&ctx, &mut state, &form, None) {
                        Ok(true) => {
                            state.rescan();
                            ctx.request_repaint();
                            self.notice = Some(("计划已添加".into(), false));
                            if knowledge {
                                form = self.schedule_form();
                            }
                        }
                        Ok(false) => {}
                        Err(error) => self.fail("无法添加计划", error),
                    }
                }
                if knowledge
                    && ui.add_enabled(
                        state.shared_request.is_none(),
                        egui::Button::new("取消新建复核计划"),
                    ).clicked()
                {
                    form = self.schedule_form();
                }
            });
            ui.add_space(10.0);
            let plans = if hosted {
                self.history.shared_schedules()
            } else {
                self.history.schedules()
            };
            match plans {
                Ok(plans) if plans.is_empty() => {
                    ui.label(RichText::new("还没有计划").color(crate::ui::theme::muted()));
                }
                Ok(plans) => {
                    if let Some(edit) = &state.editing
                        && !plans.iter().any(|plan| plan.id == edit.previous.id)
                    {
                        state.editing = None;
                    }
                    for plan in plans {
                        if jump_to == Some(plan.id) {
                            ui.scroll_to_cursor(Some(egui::Align::TOP));
                        }
                        self.show_schedule(ui, &mut state, plan, editable);
                        ui.add_space(7.0);
                    }
                }
                Err(error) => {
                    ui.label(RichText::new(format!("无法读取计划：{error:#}")).color(crate::ui::theme::red()));
                }
            }
        });
        state.form = Some(form);
        self.scheduler = Some(state);
    }

    fn show_schedule(
        &mut self,
        ui: &mut Ui,
        state: &mut State,
        plan: Plan,
        editable: bool,
    ) {
        if state
            .editing
            .as_ref()
            .is_some_and(|edit| edit.previous.id == plan.id)
        {
            let mut edit = state.editing.take().unwrap();
            if !self.edit_schedule_card(ui, state, &mut edit, editable) {
                state.editing = Some(edit);
            }
            return;
        }
        let mut editing = false;
        card(ui, |ui| {
            let title = if plan.input.name.is_empty() {
                short_prompt(&plan.input.prompt)
            } else {
                plan.input.name.clone()
            };
            ui.label(heading(&title, 16.0));
            let status = if plan.due.is_none() {
                "已触发"
            } else if plan.enabled {
                "待运行"
            } else {
                "已暂停"
            };
            let due = plan.due_label.as_deref().unwrap_or("—");
            let due_timezone = if plan.input.calendar.is_some() {
                "（本机）"
            } else {
                ""
            };
            let repeat = plan.input.calendar.as_ref().map_or_else(
                || interval_label(plan.interval),
                |calendar| calendar_label(calendar).into(),
            );
            ui.label(
                RichText::new(format!(
                    "{status} · {due}{due_timezone} · {} · {}",
                    repeat,
                    if plan.input.reminder {
                        "纯文本提醒"
                    } else if plan.input.knowledge_review.is_some() {
                        "知识页引文复核"
                    } else {
                        &plan.input.model
                    }
                ))
                .color(crate::ui::theme::muted()),
            );
            if let Some(error) = &plan.error {
                ui.label(RichText::new(error).color(crate::ui::theme::red()));
            }
            ui.horizontal_wrapped(|ui| {
                let can_run = self.can_start_schedule(&plan)
                    || if plan.input.reminder {
                        self.devices.sharing() && self.notifications.is_some()
                    } else if plan.input.knowledge_review.is_some() {
                        self.devices.local_home().is_some() && self.knowledge_review_enabled()
                    } else {
                        self.devices.can_start()
                    };
                if ui
                    .add_enabled(
                        editable && state.editing.is_none(),
                        egui::Button::new("编辑计划"),
                    )
                    .clicked()
                {
                    editing = true;
                }
                if ui
                    .add_enabled(
                        editable && can_run,
                        egui::Button::new(if plan.input.reminder {
                            "立即提醒"
                        } else {
                            "立即运行"
                        }),
                    )
                    .clicked()
                    && let Err(error) = self.act_on_schedule(ui.ctx(), state, &plan, Action::Run)
                {
                    self.fail("无法立即运行", error);
                }
                if let Some(target) = plan.input.knowledge_review
                    && self.knowledge_plugin.is_some()
                    && ui.button("打开知识页").clicked()
                {
                    self.open_knowledge(Some(target.page_id));
                }
                if plan.last_task.is_some() && ui.button("运行记录").clicked() {
                    state.runs = if state
                        .runs
                        .as_ref()
                        .is_some_and(|view| view.schedule == plan.id)
                    {
                        None
                    } else {
                        Some(RunHistory {
                            schedule: plan.id,
                            before: None,
                            failures_only: false,
                            page: RunPage::Unread,
                        })
                    };
                }
                if plan.input.group_runs
                    && let Some(task) = plan.last_task
                    && ui.button("打开结果会话").clicked()
                {
                    self.select(Some(task));
                }
                let action = if plan.enabled
                    && ui
                        .add_enabled(editable, egui::Button::new("暂停"))
                        .clicked()
                {
                    Some(Action::Pause)
                } else if !plan.enabled
                    && plan.due.is_some()
                    && ui
                        .add_enabled(
                            editable && self.can_configure_schedule(&plan.input),
                            egui::Button::new("确认并启用"),
                        )
                        .clicked()
                {
                    Some(Action::Enable)
                } else if ui
                    .add_enabled(editable, egui::Button::new("删除计划"))
                    .clicked()
                {
                    Some(Action::Delete)
                } else {
                    None
                };
                if let Some(action) = action
                    && let Err(error) = self.act_on_schedule(ui.ctx(), state, &plan, action)
                {
                    self.fail("无法更新计划", error);
                }
            });
            if let Some(view) = state.runs.as_mut().filter(|view| view.schedule == plan.id) {
                self.show_schedule_runs(ui, view);
            }
        });
        if editing {
            let form = Form {
                input: plan.input.clone(),
                time: plan
                    .due_label
                    .clone()
                    .unwrap_or_else(|| self.default_schedule_time()),
                interval: plan.interval,
            };
            state.editing = Some(Edit {
                previous: plan,
                form,
            });
            ui.ctx().request_repaint();
        }
    }

    fn edit_schedule_card(
        &mut self,
        ui: &mut Ui,
        state: &mut State,
        edit: &mut Edit,
        editable: bool,
    ) -> bool {
        let mut close = false;
        ui.push_id(("edit-schedule", edit.previous.id), |ui| {
            card(ui, |ui| {
                ui.label(heading("编辑计划", 16.0));
                ui.add_enabled_ui(state.shared_request.is_none(), |ui| {
                    self.schedule_fields(ui, &mut edit.form, true);
                });
                close = ui
                    .horizontal(|ui| {
                        if ui
                            .add_enabled(editable, egui::Button::new("保存修改"))
                            .clicked()
                        {
                            match self.save_schedule_form(
                                ui.ctx(), state, &edit.form, Some(&edit.previous),
                            ) {
                                Ok(true) => {
                                    state.rescan();
                                    ui.ctx().request_repaint();
                                    self.notice = Some(("计划已更新".into(), false));
                                    return true;
                                }
                                Ok(false) => {}
                                Err(error) => self.fail("无法更新计划", error),
                            }
                        }
                        ui.add_enabled(state.shared_request.is_none(), egui::Button::new("取消编辑"))
                            .clicked()
                    })
                    .inner;
            });
        });
        close
    }

    fn show_schedule_runs(&mut self, ui: &mut Ui, view: &mut RunHistory) {
        ui.horizontal_wrapped(|ui| {
            let ready = !matches!(view.page, RunPage::Reading(_));
            if ui.add_enabled(ready, egui::Checkbox::new(&mut view.failures_only, "只看失败")).changed() {
                view.before = None;
                view.page = RunPage::Unread;
            }
            if ui.add_enabled(ready, egui::Button::new("刷新").small()).clicked() {
                view.page = RunPage::Unread;
            }
        });
        if matches!(view.page, RunPage::Unread) {
            let path = self.history_path.clone();
            let (schedule, before, failures_only) = (view.schedule, view.before, view.failures_only);
            view.page = RunPage::Reading(self.runtime.spawn_blocking(move || {
                History::open_read_only(&path)?.schedule_runs(schedule, before, RUN_PAGE + 1, failures_only)
            }));
        }
        if matches!(&view.page, RunPage::Reading(task) if task.is_finished())
            && let RunPage::Reading(task) = std::mem::replace(&mut view.page, RunPage::Unread)
        {
            view.page = RunPage::Ready(self.runtime.block_on(task).context("读取运行记录已退出").and_then(|result| result));
        }
        let rows = match &view.page {
            RunPage::Ready(Ok(rows)) => rows,
            RunPage::Ready(Err(error)) => {
                ui.colored_label(crate::ui::theme::red(), format!("无法读取运行记录：{error:#}"));
                return;
            }
            _ => {
                ui.spinner();
                ui.ctx().request_repaint_after(Duration::from_millis(100));
                return;
            }
        };
        if rows.is_empty() {
            ui.label(if view.failures_only { "此页没有失败的运行。" } else { "此页没有运行记录。" });
        }
        let more = rows.len() as i64 > RUN_PAGE;
        let rows = &rows[..rows.len().min(RUN_PAGE as usize)];
        for entry in rows {
            let kind = match entry.trigger.as_str() {
                "scheduled" => "定时",
                "manual" => "手动",
                "retry" => "重试",
                _ => "旧记录",
            };
            let time = entry
                .started_at
                .and_then(|at| self.history.schedule_label(at).ok())
                .unwrap_or_else(|| "—".into());
            let status = match &entry.status {
                Some(run::RunStatus::Running)
                    if self
                        .job
                        .as_ref()
                        .is_some_and(|job| job.record.id == entry.turn) =>
                {
                    "运行中"
                }
                Some(run::RunStatus::Running) => "运行未完成",
                Some(run::RunStatus::Queued) => "排队中",
                Some(run::RunStatus::Complete) => "已完成",
                Some(run::RunStatus::Stopped) => "已停止",
                Some(run::RunStatus::WaitingInput) => "等待补充",
                Some(run::RunStatus::Failed(_)) => "失败",
                None => "无法读取",
            };
            ui.horizontal_wrapped(|ui| {
                let mut summary = format!("{time} · {kind} · {status}");
                if let Some(ms) = entry.duration_ms {
                    summary.push_str(&format!(" · {}", duration_label(ms)));
                }
                ui.label(RichText::new(summary).color(crate::ui::theme::muted()));
                if ui.small_button("打开运行").clicked() {
                    self.open_saved_run(entry.task, entry.turn);
                }
            });
            if let Some(run::RunStatus::Failed(error)) = &entry.status {
                ui.add(egui::Label::new(RichText::new(error).color(crate::ui::theme::red())).truncate());
            }
        }
        let oldest = rows.last().map(|entry| entry.turn);
        ui.horizontal(|ui| {
            if view.before.is_some() && ui.small_button("返回最新").clicked() {
                view.before = None;
                view.page = RunPage::Unread;
                ui.ctx().request_repaint();
            }
            if more && ui.small_button("更早").clicked() {
                view.before = oldest;
                view.page = RunPage::Unread;
                ui.ctx().request_repaint();
            }
        });
    }
}

pub(super) fn duration_label(ms: u64) -> String {
    if ms < 1000 {
        format!("{ms} 毫秒")
    } else {
        format!("{:.1} 秒", ms as f64 / 1000.0)
    }
}

pub(super) fn interval_label(seconds: i64) -> std::borrow::Cow<'static, str> {
    INTERVALS
        .iter()
        .find_map(|(interval, label)| (*interval == seconds).then_some(*label))
        .map(std::borrow::Cow::Borrowed)
        .unwrap_or_else(|| format!("每 {seconds} 秒").into())
}

pub(super) fn calendar_label(calendar: &Calendar) -> String {
    let days = if let Some(day) = calendar.month_day {
        format!("每月 {day} 日")
    } else if calendar.weekdays.len() == 7 {
        "每天".into()
    } else {
        (1..=7)
            .zip(WEEKDAYS)
            .filter_map(|(day, label)| calendar.weekdays.contains(&day).then_some(label))
            .collect::<Vec<_>>()
            .join("、")
    };
    format!("{days} {} {}", calendar.time, calendar.timezone)
}

pub(super) fn short_prompt(prompt: &str) -> String {
    let first = prompt.lines().next().unwrap_or_default();
    let mut chars = first.chars();
    let mut short: String = chars.by_ref().take(48).collect();
    if chars.next().is_some() || first.len() < prompt.len() {
        short.push('…');
    }
    short
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        run::{Attachment, RunStatus},
        store::History,
    };
    use axum::{Json, Router, routing::post};
    use serde_json::{Value, json};
    use std::{
        fs,
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
    };

    #[test]
    fn desktop_manages_a_workflow_plan_while_sharing() -> Result<()> {
        let profile = tempfile::tempdir()?;
        let root = profile.path();
        let model = std::net::TcpListener::bind("127.0.0.1:0")?;
        model.set_nonblocking(true)?;
        fs::create_dir_all(root.join("plugins/scheduler"))?;
        fs::write(
            root.join("plugins/scheduler/scheduler.toml"),
            include_str!("../../../../examples/scheduler/scheduler.toml"),
        )?;
        fs::write(
            root.join("edge.toml"),
            "version = 1\nlisten = '127.0.0.1:0'\nbearer_token_env = 'MOCON_TEST_EDGE_TOKEN'\n",
        )?;
        fs::write(
            root.join("models.toml"),
            format!(
                "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='fixture',tools=true}}]\n",
                model.local_addr()?,
            ),
        )?;
        fs::write(root.join("desktop-sharing"), b"lan")?;
        let mut app = App::open(root.into())?;
        app.page = Page::Schedules;
        let upstream = app.runtime.spawn(async move {
            let listener = tokio::net::TcpListener::from_std(model).unwrap();
            let router = Router::new().route("/v1/chat/completions", post(|| async {
                Json(json!({"choices":[{"finish_reason":"stop","message":{"content":"已生成周报"}}]}))
            }));
            axum::serve(listener, router).await.unwrap();
        });
        let ctx = egui::Context::default();
        super::super::install_style(&ctx, super::super::load_fonts());
        ctx.enable_accesskit();
        let wait = |app: &mut App, ready: fn(&App) -> bool| -> Result<()> {
            let deadline = Instant::now() + Duration::from_secs(8);
            while !ready(app) {
                ensure!(Instant::now() < deadline, "桌面托管的计划服务未完成操作");
                app.poll_devices(&ctx);
                app.poll_shared_schedule_request(&ctx);
                std::thread::sleep(Duration::from_millis(10));
            }
            Ok(())
        };
        wait(&mut app, |app| app.devices.local_home().is_some())?;
        assert!(app.execution_lock.is_none());
        app.draft.text = "样件周报".into();
        let frame = |app: &mut App, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1000.0, 900.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.show_schedules(ui));
                },
            ).platform_output.accesskit_update.unwrap().nodes
        };
        let click = |app: &mut App, label| -> Result<()> {
            let (target, _) = frame(app, vec![]).into_iter()
                .find(|(_, node)| node.label() == Some(label))
                .with_context(|| format!("找不到按钮 {label}"))?;
            frame(app, vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click, target, data: None,
            })]);
            Ok(())
        };
        let idle = |app: &App| app.scheduler.as_ref().unwrap().shared_request.is_none();
        click(&mut app, "添加计划")?;
        assert!(!idle(&app));
        wait(&mut app, idle)?;
        let original = app.history.shared_schedules()?.pop()
            .with_context(|| format!("共享期间未保存新计划：{:?}", app.notice))?;
        assert_eq!(original.input.prompt, "样件周报");
        assert!(!original.input.allow_paired_run);
        assert!(original.edge_id.is_some());

        click(&mut app, "编辑计划")?;
        let form = &mut app.scheduler.as_mut().unwrap().editing.as_mut().unwrap().form;
        form.input.allow_paired_run = true;
        form.input.name = " 工作日周报 ".into();
        click(&mut app, "保存修改")?;
        assert!(!idle(&app));
        wait(&mut app, idle)?;
        let updated = app.history.shared_schedules()?.remove(0);
        assert!(updated.input.allow_paired_run);
        assert_eq!(updated.input.name, "工作日周报");
        assert_eq!(
            (updated.id, updated.due, updated.enabled),
            (original.id, original.due, original.enabled),
        );

        click(&mut app, "编辑计划")?;
        let host = app.devices.local_home().context("保存计划后共享已退出")?;
        let mut newer = updated.input.clone();
        newer.prompt = "已经更新的周报".into();
        let due = updated.due.context("缺少下一次运行时间")?;
        let interval = updated.interval;
        app.runtime.block_on(host.save_schedule(newer, Some(updated), due, interval))?;
        click(&mut app, "保存修改")?;
        wait(&mut app, idle)?;
        assert!(app.scheduler.as_ref().unwrap().editing.is_some());
        assert!(app.notice.as_ref().is_some_and(|(message, error)|
            *error && message.contains("计划已变更")));
        assert_eq!(app.history.schedules()?.remove(0).input.prompt, "已经更新的周报");
        let stale = app.runtime.block_on(host.act_on_schedule(original.clone(), Action::Delete));
        assert!(stale.is_err_and(|error| error.to_string().contains("计划已变更")));

        click(&mut app, "取消编辑")?;
        click(&mut app, "暂停")?;
        assert!(!idle(&app));
        wait(&mut app, idle)?;
        assert!(!app.history.schedules()?.remove(0).enabled);

        wait(&mut app, |app| app.devices.can_start())?;
        click(&mut app, "立即运行")?;
        assert!(!idle(&app));
        wait(&mut app, idle)?;
        wait(&mut app, |app| {
            app.turns.iter().any(|record| {
                matches!(record.turn.status, RunStatus::Complete) && record.turn.reply == "已生成周报"
            })
        })?;
        let paused = app.history.schedules()?.remove(0);
        assert!(!paused.enabled);
        assert_eq!(paused.due, original.due);
        let runs = app.history.schedule_runs(paused.id, None, 10, false)?;
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].trigger, "manual");
        assert_eq!(app.selected, Some(runs[0].task));
        assert!(app.page == Page::Task);

        app.page = Page::Schedules;
        click(&mut app, "确认并启用")?;
        wait(&mut app, idle)?;
        let enabled = app.history.schedules()?.remove(0);
        assert!(enabled.enabled);
        assert_eq!(enabled.due, original.due);
        click(&mut app, "删除计划")?;
        wait(&mut app, idle)?;
        assert!(app.history.schedules()?.is_empty());
        assert_eq!(app.history.turn(runs[0].turn)?.turn.reply, "已生成周报");
        app.runtime.block_on(host.save_schedule(original.input.clone(), None, due, interval))?;
        let recreated = app.history.shared_schedules()?.remove(0);
        assert_eq!(recreated.id, original.id);
        assert_ne!(recreated.edge_id, original.edge_id);
        let stale = app.runtime.block_on(host.act_on_schedule(original, Action::Delete));
        assert!(stale.is_err_and(|error| error.to_string().contains("计划已变更")));
        assert_eq!(app.history.shared_schedules()?.remove(0).edge_id, recreated.edge_id);
        assert!(app.devices.local_home().is_some());
        app.stop_devices_for_exit();
        wait(&mut app, |app| !app.devices.sharing())?;
        upstream.abort();
        Ok(())
    }

    #[test]
    fn desktop_can_edit_a_reminder_in_place_and_reject_stale_changes() -> Result<()> {
        use super::super::Page;
        let root = tempfile::tempdir()?;
        for (name, manifest, content) in [
            (
                "scheduler",
                "scheduler.toml",
                include_str!("../../../../examples/scheduler/scheduler.toml"),
            ),
            (
                "run-notifications",
                "notifications.toml",
                include_str!("../../../../examples/run-notifications/notifications.toml"),
            ),
        ] {
            let plugin = root.path().join("plugins").join(name);
            fs::create_dir_all(&plugin)?;
            fs::write(plugin.join(manifest), content)?;
        }
        let mut app = App::open(root.path().into())?;
        app.page = Page::Schedules;
        let now = scheduler::now()?;
        // A plan entered through the edge API can have second-level precision.
        let due = (now + 3600) / 60 * 60 + 17;
        let input = Input::reminder("原提醒内容")?;
        app.history.add_schedule(&input, due, 60)?;
        let id = app.history.schedules()?.remove(0).id;
        let (_, original) =
            app.history
                .begin_manual_schedule(id, now, input.reminder_turn()?, &[])?;
        app.history.pause_schedule(id, None)?;

        let ctx = egui::Context::default();
        super::super::install_style(&ctx, super::super::load_fonts());
        ctx.enable_accesskit();
        let frame = |app: &mut App, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1000.0, 800.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.show_schedules(ui));
                },
            )
            .platform_output
            .accesskit_update
            .unwrap()
            .nodes
        };
        let create_calendar_checkbox = frame(&mut app, vec![])
            .into_iter()
            .find(|(_, node)| node.label() == Some("按日历重复"))
            .map(|(id, _)| id);
        let click = |app: &mut App, label| -> Result<()> {
            let (target, _) = frame(app, vec![])
                .into_iter()
                .find(|(id, node)| {
                    Some(*id) != create_calendar_checkbox && node.label() == Some(label)
                })
                .with_context(|| format!("找不到按钮 {label}"))?;
            frame(
                app,
                vec![egui::Event::AccessKitActionRequest(
                    egui::accesskit::ActionRequest {
                        action: egui::accesskit::Action::Click,
                        target,
                        data: None,
                    },
                )],
            );
            Ok(())
        };
        click(&mut app, "编辑计划")?;
        let edit = app
            .scheduler
            .as_mut()
            .unwrap()
            .editing
            .as_mut()
            .context("编辑表单未打开")?;
        assert_eq!(edit.form.input.prompt, "原提醒内容");
        edit.form.input.prompt = "更新后的提醒".into();
        edit.form.interval = 90;
        click(&mut app, "保存修改")?;
        assert!(app.scheduler.as_ref().unwrap().editing.is_none());
        let plan = app.history.schedules()?.remove(0);
        assert_eq!(plan.id, id);
        assert_eq!(plan.input.prompt, "更新后的提醒");
        assert_eq!(plan.due, Some(due));
        assert_eq!(plan.interval, 90);
        assert!(!plan.enabled);
        assert_eq!(
            app.history.schedule_runs(id, None, 10, false)?[0].turn,
            original.id
        );
        assert_eq!(app.history.turn(original.id)?.turn.prompt, "原提醒内容");

        click(&mut app, "编辑计划")?;
        let edit = app.scheduler.as_mut().unwrap().editing.as_mut().unwrap();
        edit.form.input.prompt = "过期表单的内容".into();
        app.history.enable_schedule(id, &plan.input)?;
        click(&mut app, "保存修改")?;
        assert!(app.scheduler.as_ref().unwrap().editing.is_some());
        assert!(
            app.notice
                .as_ref()
                .is_some_and(|(notice, error)| *error && notice.contains("计划已变更"))
        );
        let current = app.history.schedules()?.remove(0);
        assert!(current.enabled);
        assert_eq!(current.input.prompt, "更新后的提醒");
        assert_eq!(current.due, Some(due));

        click(&mut app, "取消编辑")?;
        click(&mut app, "编辑计划")?;
        let new_time = app.history.schedule_label(due + 3600)?;
        let new_due = app.history.schedule_time(&new_time)?;
        app.scheduler
            .as_mut()
            .unwrap()
            .editing
            .as_mut()
            .unwrap()
            .form
            .time = new_time;
        click(&mut app, "保存修改")?;
        app.history.prepare_edge()?;
        let synced = app.history.edge_schedules(None, 1)?.remove(0);
        assert_eq!(synced.plan.due, Some(new_due));
        assert_eq!(synced.plan.interval, 90);
        assert!(synced.plan.enabled);
        assert_eq!(
            app.history.schedule_runs(id, None, 10, false)?[0].turn,
            original.id
        );

        click(&mut app, "编辑计划")?;
        click(&mut app, "按日历重复")?;
        click(&mut app, "周六")?;
        let edit = app.scheduler.as_mut().unwrap().editing.as_mut().unwrap();
        let calendar = edit
            .form
            .input
            .calendar
            .as_mut()
            .context("未启用星期规则")?;
        assert!(!calendar.weekdays.contains(&6));
        calendar.time = "09:00".into();
        calendar.timezone = "Asia/Shanghai".into();
        let calendar = calendar.clone();
        click(&mut app, "保存修改")?;
        let saved = app.history.edge_schedules(None, 1)?.remove(0);
        assert_eq!(saved.plan.input.calendar, Some(calendar));
        assert_eq!(saved.plan.interval, 0);
        assert!(saved.plan.due.unwrap() > scheduler::now()?);
        assert_eq!(
            app.history.schedule_runs(id, None, 10, false)?[0].turn,
            original.id
        );
        click(&mut app, "编辑计划")?;
        click(&mut app, "按月")?;
        let calendar = app
            .scheduler
            .as_mut()
            .unwrap()
            .editing
            .as_mut()
            .unwrap()
            .form
            .input
            .calendar
            .as_mut()
            .context("未启用按月规则")?;
        assert!(calendar.weekdays.is_empty());
        assert_eq!(calendar.month_day, Some(1));
        calendar.month_day = Some(31);
        click(&mut app, "保存修改")?;
        let monthly = app.history.edge_schedules(None, 1)?.remove(0);
        assert_eq!(monthly.id, synced.id);
        let monthly = monthly.plan.input.calendar.unwrap();
        assert_eq!(monthly.month_day, Some(31));
        assert!(calendar_label(&monthly).starts_with("每月 31 日"));

        app.page = Page::Task;
        app.draft.text = "十分钟后提醒我检查样件".into();
        assert!(app.gateway.is_none());
        app.start(&ctx);
        assert!(app.page == Page::Schedules && app.draft.text.is_empty());
        let saved = app
            .history
            .schedules()?
            .into_iter()
            .find(|plan| plan.input.prompt == "检查样件")
            .context("自然语言提醒未登记")?;
        assert!(saved.enabled && saved.input.reminder && saved.interval == 0);
        assert!(saved.due.unwrap() > scheduler::now()?);
        Ok(())
    }

    #[test]
    fn scheduled_run_recovers_without_duplicate_and_keeps_saved_input() -> Result<()> {
        let root = tempfile::tempdir()?;
        let plugin = root.path().join("plugins/scheduler");
        fs::create_dir_all(&plugin)?;
        fs::write(
            plugin.join("scheduler.toml"),
            "version = 1\nkind = \"scheduler\"\n",
        )?;
        let notifications = root.path().join("plugins/run-notifications");
        fs::create_dir_all(&notifications)?;
        fs::write(
            notifications.join("notifications.toml"),
            include_str!("../../../../examples/run-notifications/notifications.toml"),
        )?;
        let runtime = tokio::runtime::Runtime::new()?;
        let listener = runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))?;
        let address = listener.local_addr()?;
        fs::write(
            root.path().join("models.toml"),
            format!(
                "[providers.fixture]\nbase_url = 'http://{address}/v1'\n[routes]\ntest = [{{provider='fixture', model='fixture', tools=true}}]"
            ),
        )?;
        let seen = Arc::new(AtomicUsize::new(0));
        let requests = Arc::clone(&seen);
        runtime.spawn(async move {
            let router = Router::new().route("/v1/chat/completions", post(move |Json(body): Json<Value>| {
                let requests = Arc::clone(&requests);
                async move {
                    requests.fetch_add(1, Ordering::Relaxed);
                    let last = body["messages"].as_array().unwrap().last().unwrap();
                    if last["role"] == "tool" {
                        assert_eq!(last["content"], "原附件的固定内容");
                        Json(json!({"choices":[{"finish_reason":"stop","message":{"content":"计划任务已读附件"}}]}))
                    } else {
                        Json(json!({"choices":[{"finish_reason":"tool_calls","message":{"tool_calls":[
                            {"id":"source","function":{"name":"read_attachment","arguments":"{\"index\":1}"}}
                        ]}}]}))
                    }
                }
            }));
            axum::serve(listener, router).await.unwrap();
        });

        let now = scheduler::now()?;
        let mut app = App::open(root.path().into())?;
        assert!(app.scheduler.is_some());
        assert!(app.history.schedule_time("2027-02-30 08:00").is_err());
        let mut input = app.schedule_form().input;
        input.prompt = "检查保存的提问附件".into();
        let mut run = app.scheduled_run(&input)?;
        run.attachments.push(Attachment::from_bytes(
            "notes.txt".into(),
            "原附件的固定内容".as_bytes().to_vec(),
        )?);
        let checkpoint = run.checkpoint(false)?;
        let mut turn = run.pending_turn(None, &checkpoint);
        turn.status = RunStatus::Complete;
        let (source_task, source) = app.history.begin(None, turn, &run.attachments)?;
        input.source_turn = Some(source.id);
        input.scope = checkpoint.scope_id();
        app.history.add_schedule(&input, now - 1, 0)?;
        let stale = app
            .history
            .next_schedule(true, false, false)?
            .context("找不到刚创建的计划")?;
        drop(app);

        let mut app = App::open(root.path().into())?;
        app.select(Some(source_task));
        let ctx = egui::Context::default();
        app.poll_schedules(&ctx);
        let task = app.job.as_ref().context("到期计划未触发")?.task;
        assert_ne!(task, source_task);
        assert_eq!(app.selected, Some(source_task));
        app.history
            .add_schedule(&Input::reminder("复检到期")?, now - 1, 0)?;
        app.scheduler.as_mut().unwrap().rescan();
        app.poll_schedules(&ctx);
        let (link, label) = app.run_notice.context("缺少桌面到期提醒")?;
        assert_eq!(label, "查看到期提醒");
        assert_eq!(app.history.turn(link.turn)?.turn.prompt, "复检到期");
        assert!(app.history.has_run_notification(link.task, link.turn)?);
        assert_eq!(app.job.as_ref().unwrap().task, task);
        assert_eq!(app.selected, Some(source_task));
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.job.is_some() && Instant::now() < deadline {
            app.poll_job(&ctx);
            std::thread::sleep(Duration::from_millis(15));
        }
        assert_eq!(app.history.turns(task)?[0].turn.reply, "计划任务已读附件");
        let plan = app
            .history
            .schedules()?
            .into_iter()
            .find(|plan| plan.id == stale.id)
            .context("缺少已运行的计划")?;
        assert_eq!(plan.last_task, Some(task));
        assert!(app.history.next_schedule(true, false, false)?.is_none());
        let turn = run.pending_turn(None, &checkpoint);
        assert!(
            app.history
                .begin_scheduled(&stale, now, turn, &run.attachments)
                .is_err()
        );
        assert_eq!(app.history.tasks()?.len(), 3);
        assert_eq!(seen.load(Ordering::Relaxed), 2);

        app.run_schedule_now(&ctx, &plan)?;
        let manual = app.selected.context("未打开手动运行的任务")?;
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.job.is_some() && Instant::now() < deadline {
            app.poll_job(&ctx);
            std::thread::sleep(Duration::from_millis(15));
        }
        assert_eq!(app.history.turns(manual)?[0].turn.reply, "计划任务已读附件");
        let records = app.history.schedule_runs(plan.id, None, 10, false)?;
        assert_eq!(records.len(), 2);
        assert_eq!(
            (records[0].task, records[0].trigger.as_str()),
            (manual, "manual")
        );
        assert_eq!(
            (records[1].task, records[1].trigger.as_str()),
            (task, "scheduled")
        );
        assert!(app.history.next_schedule(true, false, false)?.is_none());

        let mut changed = input.clone();
        changed.scope ^= 1;
        app.history.add_schedule(&changed, now - 1, 0)?;
        app.scheduler.as_mut().unwrap().rescan();
        app.poll_schedules(&ctx);
        assert!(app.job.is_none());
        assert!(app.history.next_schedule(true, false, false)?.is_none());
        assert!(
            app.history.schedules()?[0]
                .error
                .as_deref()
                .is_some_and(|error| error.contains("配置") || error.contains("已变更"))
        );

        app.history.add_schedule(&input, now - 7201, 3600)?;
        let recurring = app
            .history
            .next_schedule(true, false, false)?
            .context("找不到重复计划")?;
        assert_eq!(recurring.advance(now)?, Some(now + 3599));
        let backup = root.path().join("backup.sqlite3");
        History::backup(&app.history_path, &backup)?;
        let preview = crate::store::HistoryBackup::open(&backup)?.preview_restore()?;
        assert_eq!(preview.schedules_to_pause, app.history.schedules()?.iter().filter(|plan| plan.enabled).count() as i64);
        assert!(preview.schedules_to_pause > 0);
        let restored = tempfile::tempdir()?;
        History::restore(&backup, restored.path())?;
        let history = History::open(&History::path(restored.path())?)?;
        assert!(history.next_schedule(true, false, false)?.is_none());
        assert_eq!(history.schedules()?.len(), 4);
        assert!(history.has_run_notification(link.task, link.turn)?);
        assert_eq!(history.schedule_runs(plan.id, None, 10, false)?.len(), 2);
        Ok(())
    }
}
