use super::{
    ApiError, ApiResult, Client, Cursor, Host, PAGE, Reply, action_key, devices, dispatch,
    fingerprint, ok, page,
};
#[cfg(feature = "desktop")]
use crate::plugins::scheduler::Action;
use crate::{
    plugins::scheduler::{self, Calendar, Input, KnowledgeReview, Plan},
    store::{EdgeRun, EdgeSchedule, History, ScheduleChange},
};
use anyhow::Context;
use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, FromRequest, Path, Query, Request, State},
    http::{HeaderMap, StatusCode, header},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::time::Instant;

pub(super) fn routes() -> Router<Client> {
    Router::new()
        .route("/v1/schedules", get(list).post(create))
        .route(
            "/v1/schedules/preview",
            post(preview).layer(DefaultBodyLimit::max(2048)),
        )
        .route("/v1/schedules/{id}", get(detail).patch(edit).delete(remove))
        .route("/v1/schedules/{id}/runs", get(runs).post(run_now))
}

async fn preview(
    State(client): State<Client>,
    device: Option<Extension<devices::Session>>,
    Json(calendar): Json<Calendar>,
) -> Reply {
    dispatch(client, move |host| {
        host.scheduling_enabled()?;
        devices::require_current(device)?;
        let occurrences = calendar
            .preview(scheduler::now()?)
            .map_err(ApiError::input)?;
        ok(json!({"occurrences": occurrences}))
    })
    .await
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    #[serde(default)]
    prompt: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    model: Option<String>,
    workflow: Option<String>,
    source_run_id: Option<String>,
    #[serde(default)]
    goal: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    due_at: Option<i64>,
    #[serde(default)]
    interval_seconds: i64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    reminder: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    calendar: Option<Calendar>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    group_runs: Option<bool>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    allow_paired_run: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    knowledge_review: Option<KnowledgeReview>,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Edit {
    Replace { settings: Settings },
    ReplaceReminder { instruction: String },
    Pause,
    Enable,
}

fn snapshot(schedule: &EdgeSchedule) -> ApiResult<Value> {
    let plan = &schedule.plan;
    let mut value = json!({
        "id":schedule.id, "prompt":plan.input.prompt, "model":plan.input.model, "workflow":plan.input.workflow,
        "source_run_id":schedule.source_run_id, "source_missing":plan.input.source_turn.is_some() && schedule.source_run_id.is_none(),
        "goal":plan.input.goal, "due_at":plan.due, "interval_seconds":plan.interval, "enabled":plan.enabled,
        "error":plan.error, "last_task_id":schedule.last_task_id, "last_run_id":schedule.last_run_id,
    });
    if !plan.input.name.is_empty() {
        value["name"] = json!(plan.input.name);
    }
    if plan.input.reminder {
        value["reminder"] = json!(true);
        value["model"] = Value::Null;
    }
    if let Some(target) = plan.input.knowledge_review {
        value["knowledge_review"] = json!(target);
        value["model"] = Value::Null;
    }
    if let Some(calendar) = &plan.input.calendar {
        value["calendar"] = json!(calendar);
    }
    if plan.input.group_runs {
        value["group_runs"] = json!(true);
    }
    if plan.input.allow_paired_run {
        value["allow_paired_run"] = json!(true);
    }
    // Include the authorization and runtime state so edits made from a stale view fail.
    let state = serde_json::to_vec(&(&value, plan.input.scope)).context("无法读取计划版本")?;
    value["revision"] = json!(format!("{:x}", Sha256::digest(state)));
    Ok(value)
}

fn version(headers: &HeaderMap) -> ApiResult<String> {
    let mut values = headers.get_all(header::IF_MATCH).iter();
    values
        .next()
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix('"')?.strip_suffix('"'))
        .filter(|value| value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .filter(|_| values.next().is_none())
        .map(str::to_owned)
        .ok_or_else(|| ApiError::bad("If-Match 需要带双引号的计划 revision"))
}

async fn list(State(client): State<Client>, Query(cursor): Query<Cursor>) -> Reply {
    dispatch(client, move |host| {
        host.scheduling_enabled()?;
        let before = cursor
            .before
            .as_deref()
            .map(|id| {
                host.history
                    .edge_schedule_row(id)?
                    .ok_or_else(schedule_missing)
            })
            .transpose()?;
        let mut plans = host.history.edge_schedules(before, PAGE + 1)?;
        let next = page(&mut plans, |schedule| &schedule.id);
        let plans = plans.iter().map(snapshot).collect::<ApiResult<Vec<_>>>()?;
        let mut response = json!({"schedules": plans, "next_before": next});
        if before.is_none() {
            // ponytail: use the scheduler's due order and enabled capabilities, without
            // including transient execution-slot occupancy in the plan overview.
            let upcoming = host.history.next_schedule(
                host.gateway.is_some(), host.notifications.is_some(), host.knowledge_review_enabled(),
            )?;
            response["upcoming"] = if let Some(plan) = upcoming {
                json!({
                    "id":host.history.edge_schedule_id(plan.id)?,
                    "title":plan.display_name().chars().take(scheduler::MAX_NAME_CHARS).collect::<String>(),
                    "due_at":plan.due,
                })
            } else {
                Value::Null
            };
        }
        ok(response)
    })
    .await
}

async fn detail(State(client): State<Client>, Path(id): Path<String>) -> Reply {
    dispatch(client, move |host| {
        host.scheduling_enabled()?;
        ok(snapshot(&host.schedule(&id)?)?)
    })
    .await
}

#[derive(Deserialize)]
struct RunCursor {
    before: Option<String>,
    #[serde(default)]
    failures_only: bool,
}

async fn runs(
    State(client): State<Client>,
    Path(id): Path<String>,
    Query(cursor): Query<RunCursor>,
) -> Reply {
    let failures_only = cursor.failures_only;
    let requested = id.clone();
    let (plan, before, path) = dispatch(client.clone(), move |host| {
        host.scheduling_enabled()?;
        let plan = host
            .history
            .edge_schedule_row(&requested)?
            .ok_or_else(schedule_missing)?;
        let before = if let Some(id) = cursor.before {
            let turn = host.run(&id)?.record.id;
            if !host.history.schedule_has_run(plan, turn)? {
                return Err(ApiError::missing());
            }
            Some(turn)
        } else {
            None
        };
        Ok((plan, before, host.path.clone()))
    })
    .await?;
    // ponytail: use existing saved statuses. Scan on demand outside the host
    // actor and keep task snapshots as the source for live status.
    let pending = tokio::task::spawn_blocking(move || {
        History::open_read_only(&path)?.schedule_runs(plan, before, PAGE + 1, failures_only)
    })
    .await
    .context("无法读取计划运行记录")??;
    dispatch(client, move |host| {
        host.scheduling_enabled()?;
        if host.history.edge_schedule_row(&id)? != Some(plan) {
            return Err(schedule_missing());
        }
        let more = pending.len() > PAGE as usize;
        let mut runs = Vec::new();
        let mut last = None;
        for entry in pending.into_iter().take(PAGE as usize) {
            let Some(id) = host.history.edge_run_id(entry.turn)? else { continue };
            let mut item = host.snapshot(&host.run(&id)?, false);
            last = Some(id);
            if failures_only && item["status"] != "failed" {
                continue;
            }
            item["started_at"] = json!(entry.started_at);
            if matches!(item["status"].as_str(), Some("complete" | "failed" | "stopped")) {
                item["duration_ms"] = json!(entry.duration_ms);
            }
            item["trigger"] = json!(entry.trigger);
            runs.push(item);
        }
        ok(json!({"runs": runs, "next_before": last.filter(|_| more), "failures_only": failures_only}))
    })
    .await
}

async fn run_now(
    State(client): State<Client>,
    Path(id): Path<String>,
    device: Option<Extension<devices::Session>>,
    headers: HeaderMap,
) -> Reply {
    let key = action_key(&headers)?;
    let version = version(&headers)?;
    let digest = fingerprint(&("run_schedule", &id, &version))?;
    dispatch(client, move |host| {
        host.scheduling_enabled()?;
        let paired = device.is_some();
        devices::require_current(device)?;
        if let Some(saved) = host.replay(&key, &digest)? {
            return ok(saved);
        }
        let current = host.schedule_version(&id, &version)?;
        if paired && !current.plan.input.reminder && !current.plan.input.allow_paired_run {
            return Err(ApiError::new(
                StatusCode::FORBIDDEN,
                "此计划未允许配对设备立即运行",
            ));
        }
        let record = host.start_schedule_now(&current.plan, &key, &digest)?;
        let status = if current.plan.input.reminder {
            StatusCode::OK
        } else {
            StatusCode::ACCEPTED
        };
        Ok((status, Json(host.snapshot(&record, true))))
    })
    .await
}

async fn create(
    State(client): State<Client>,
    device: Option<Extension<devices::Session>>,
    headers: HeaderMap,
    request: Request,
) -> Reply {
    let key = action_key(&headers)?;
    let is_text = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .is_some_and(|value| value.trim().eq_ignore_ascii_case("text/plain"));
    if is_text {
        let body = axum::body::to_bytes(request.into_body(), crate::run::MAX_PROMPT)
            .await
            .map_err(|_| ApiError::bad("提醒指令无法读取或超过 16 KiB"))?;
        let instruction =
            String::from_utf8(body.to_vec()).map_err(|_| ApiError::bad("提醒指令需要 UTF-8"))?;
        let digest = fingerprint(&("create-text-reminder", &instruction))?;
        return dispatch(client, move |host| {
            devices::require_current(device)?;
            let (status, saved) = host.create_text_reminder(&instruction, &key, &digest)?;
            Ok((status, Json(snapshot(&saved)?)))
        })
        .await;
    }
    let Json(settings) = Json::<Settings>::from_request(request, &())
        .await
        .map_err(|error| ApiError::new(error.status(), error.body_text()))?;
    let digest = fingerprint(&("create", &settings))?;
    dispatch(client, move |host| {
        host.scheduling_enabled()?;
        allow_paired_reminder(device.is_some(), settings.reminder)?;
        devices::require_current(device)?;
        if let Some(id) = host.schedule_replay(&key, &digest)? {
            return ok(snapshot(&host.schedule(&id)?)?);
        }
        let (input, due) = host.schedule_input(&settings, None)?;
        let id = host.write_schedule(
            ScheduleChange::Save {
                id: None,
                input: &input,
                due,
                interval: settings.interval_seconds,
                enabled: true,
            },
            &key,
            &digest,
        )?;
        Ok((StatusCode::CREATED, Json(snapshot(&host.schedule(&id)?)?)))
    })
    .await
}

async fn edit(
    State(client): State<Client>,
    Path(id): Path<String>,
    device: Option<Extension<devices::Session>>,
    headers: HeaderMap,
    Json(edit): Json<Edit>,
) -> Reply {
    let key = action_key(&headers)?;
    let version = version(&headers)?;
    let digest = fingerprint(&("edit", &id, &version, &edit))?;
    dispatch(client, move |host| {
        host.scheduling_enabled()?;
        let paired = device.is_some();
        devices::require_current(device)?;
        if let Some(id) = host.schedule_replay(&key, &digest)? {
            return ok(snapshot(&host.schedule(&id)?)?);
        }
        let current = host.schedule_version(&id, &version)?;
        allow_paired_reminder(paired, current.plan.input.reminder)?;
        let input;
        let change = match edit {
            Edit::Replace { settings } => {
                allow_paired_reminder(paired, settings.reminder)?;
                let (replacement, due) =
                    host.schedule_input(&settings, Some(&current.plan.input))?;
                input = replacement;
                ScheduleChange::Save {
                    id: Some(&id),
                    input: &input,
                    due,
                    interval: settings.interval_seconds,
                    enabled: current.plan.enabled,
                }
            }
            Edit::ReplaceReminder { instruction } => {
                if !current.plan.input.reminder {
                    return Err(ApiError::bad("此操作只支持纯文本提醒"));
                }
                let (mut replacement, due) = host.text_reminder_input(&instruction)?;
                replacement.group_runs = current.plan.input.group_runs;
                replacement.name = current.plan.input.name;
                input = replacement;
                ScheduleChange::Save {
                    id: Some(&id),
                    input: &input,
                    due,
                    interval: 0,
                    enabled: current.plan.enabled,
                }
            }
            Edit::Pause => ScheduleChange::Pause(&id),
            Edit::Enable => {
                let due = current
                    .plan
                    .due
                    .ok_or_else(|| ApiError::conflict("单次计划已触发，请修改下一次运行时间"))?;
                input = host.confirm_schedule(current.plan.input)?;
                ScheduleChange::Save {
                    id: Some(&id),
                    input: &input,
                    due,
                    interval: current.plan.interval,
                    enabled: true,
                }
            }
        };
        host.write_schedule(change, &key, &digest)?;
        ok(snapshot(&host.schedule(&id)?)?)
    })
    .await
}

async fn remove(
    State(client): State<Client>,
    Path(id): Path<String>,
    device: Option<Extension<devices::Session>>,
    headers: HeaderMap,
) -> Reply {
    let key = action_key(&headers)?;
    let version = version(&headers)?;
    let digest = fingerprint(&("delete", &id, &version))?;
    dispatch(client, move |host| {
        host.scheduling_enabled()?;
        let paired = device.is_some();
        devices::require_current(device)?;
        if host.schedule_replay(&key, &digest)?.is_none() {
            let current = host.schedule_version(&id, &version)?;
            allow_paired_reminder(paired, current.plan.input.reminder)?;
            host.write_schedule(ScheduleChange::Delete(&id), &key, &digest)?;
        }
        ok(json!({"id": id, "deleted": true}))
    })
    .await
}

fn allow_paired_reminder(paired: bool, reminder: bool) -> ApiResult<()> {
    if paired && !reminder {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "工作流计划需要家庭节点管理员密钥",
        ));
    }
    Ok(())
}

fn schedule_missing() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "找不到计划任务")
}

#[cfg(feature = "desktop")]
impl super::DesktopHome {
    pub(crate) async fn save_schedule(
        &self,
        mut input: Input,
        previous: Option<Plan>,
        due: i64,
        interval: i64,
    ) -> anyhow::Result<()> {
        self.command(move |host| {
            host.scheduling_enabled()?;
            let now = scheduler::now()?;
            let due = match &input.calendar {
                Some(calendar) if interval == 0 => {
                    calendar.next_after(now).map_err(ApiError::input)?
                }
                Some(_) => return Err(ApiError::bad("日历计划不能同时设置固定间隔")),
                None => due,
            };
            scheduler::validate_timing(&host.history, now, due, interval)
                .map_err(ApiError::input)?;
            input.goal &= host.workflows.iter().any(|workflow| {
                Some(&workflow.id) == input.workflow.as_ref() && workflow.compares_quotes()
            });
            let input = host.confirm_schedule(input)?;
            match previous {
                Some(plan) if plan.edge_id.is_none() => {
                    return Err(ApiError::conflict("请重新打开共享计划"));
                }
                Some(plan) => host.history.replace_schedule(&plan, &input, due, interval),
                None => host.history.add_schedule(&input, due, interval),
            }
            .map_err(ApiError::input)?;
            host.next_schedule_check = Some(Instant::now());
            Ok(())
        })
        .await
    }

    pub(crate) async fn act_on_schedule(
        &self,
        plan: Plan,
        action: Action,
    ) -> anyhow::Result<Option<(i64, i64)>> {
        self.command(move |host| {
            host.scheduling_enabled()?;
            host.history
                .ensure_current_shared_schedule(&plan)
                .map_err(ApiError::input)?;
            match action {
                Action::Run => {
                    let key = devices::secret()?;
                    let digest = fingerprint(&("desktop-schedule-run", &key))?;
                    let run = host.start_schedule_now(&plan, &key, &digest)?;
                    return Ok(Some((run.task, run.record.id)));
                }
                Action::Pause => host.history.pause_schedule(plan.id, None)?,
                Action::Enable => {
                    if plan.due.is_none() {
                        return Err(ApiError::conflict("单次计划已触发，请修改下一次运行时间"));
                    }
                    let input = host.confirm_schedule(plan.input)?;
                    host.history.enable_schedule(plan.id, &input)?;
                }
                Action::Delete => host.history.remove_schedule(plan.id)?,
            }
            host.next_schedule_check = Some(Instant::now());
            Ok(None)
        })
        .await
    }
}

impl Host {
    fn start_schedule_now(&mut self, plan: &Plan, key: &str, digest: &[u8]) -> ApiResult<EdgeRun> {
        if plan.input.reminder {
            self.reminders_enabled()?;
            if self.pending_save.is_some() {
                return Err(ApiError::conflict("上一条任务记录等待保存"));
            }
            let record = self.history.begin_edge_schedule(
                plan.id,
                scheduler::now()?,
                plan.input.reminder_turn().map_err(ApiError::input)?,
                &[],
                key,
                digest,
            )?;
            self.notification_updates.send_replace(());
            self.updates.send_replace(());
            return Ok(record);
        }
        self.available()?;
        if plan.input.knowledge_review.is_some() {
            if !self.knowledge_review_enabled() {
                return Err(ApiError::conflict("请先启用知识页复核"));
            }
            let (turn, review) = plan
                .input
                .prepare_knowledge_review(&self.history)
                .map_err(ApiError::input)?;
            let record = self.history.begin_edge_schedule(
                plan.id,
                scheduler::now()?,
                turn,
                &[],
                key,
                digest,
            )?;
            self.start_scheduled_knowledge_review(record.task, record.record.clone(), review);
            self.updates.send_replace(());
            return Ok(record);
        }
        let (run, checkpoint) = scheduler::authorized_run(
            &self.history,
            &self.path,
            self.gateway()?,
            &self.workflows,
            &plan.input,
        )
        .map_err(ApiError::input)?;
        let record = self.history.begin_edge_schedule(
            plan.id,
            scheduler::now()?,
            run.pending_turn(None, &checkpoint),
            &run.attachments,
            key,
            digest,
        )?;
        self.start(record.task, record.record.clone(), run, checkpoint);
        Ok(record)
    }

    pub(super) fn create_text_reminder(
        &mut self,
        instruction: &str,
        key: &str,
        digest: &[u8],
    ) -> ApiResult<(StatusCode, EdgeSchedule)> {
        self.scheduling_enabled()?;
        if let Some(id) = self.schedule_replay(key, digest)? {
            return Ok((StatusCode::OK, self.schedule(&id)?));
        }
        let (input, due) = self.text_reminder_input(instruction)?;
        let id = self.write_schedule(
            ScheduleChange::Save {
                id: None,
                input: &input,
                due,
                interval: 0,
                enabled: true,
            },
            key,
            digest,
        )?;
        Ok((StatusCode::CREATED, self.schedule(&id)?))
    }

    fn text_reminder_input(&self, instruction: &str) -> ApiResult<(Input, i64)> {
        self.reminders_enabled()?;
        scheduler::parse_reminder(
            instruction,
            jiff::Timestamp::now(),
            &jiff::tz::TimeZone::system(),
        )
        .map_err(ApiError::input)
    }

    fn scheduling_enabled(&self) -> ApiResult<()> {
        self.next_schedule_check
            .is_some()
            .then_some(())
            .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "计划任务插件未启用"))
    }

    fn reminders_enabled(&self) -> ApiResult<()> {
        self.notifications
            .is_some()
            .then_some(())
            .ok_or_else(|| ApiError::conflict("请先安装任务通知插件"))
    }

    fn schedule(&self, id: &str) -> ApiResult<EdgeSchedule> {
        self.history.edge_schedule(id)?.ok_or_else(schedule_missing)
    }

    fn schedule_version(&self, id: &str, version: &str) -> ApiResult<EdgeSchedule> {
        let current = self.schedule(id)?;
        if snapshot(&current)?["revision"] != version {
            return Err(ApiError::new(
                StatusCode::PRECONDITION_FAILED,
                "计划已变更，请刷新后重试",
            ));
        }
        Ok(current)
    }

    fn schedule_replay(&self, key: &str, digest: &[u8]) -> ApiResult<Option<String>> {
        let Some((previous, id)) = self.history.edge_schedule_replay(key)? else {
            return Ok(None);
        };
        if previous != digest {
            return Err(ApiError::conflict(
                "同一个 Idempotency-Key 已用于其他计划请求",
            ));
        }
        Ok(Some(id))
    }

    fn schedule_input(
        &self,
        settings: &Settings,
        previous: Option<&Input>,
    ) -> ApiResult<(Input, i64)> {
        let now = scheduler::now()?;
        let group_runs = settings
            .group_runs
            .unwrap_or_else(|| previous.is_some_and(|input| input.group_runs));
        let name = settings
            .name
            .as_deref()
            .or(previous.map(|input| input.name.as_str()))
            .unwrap_or_default();
        let due = match (
            &settings.calendar,
            settings.due_at,
            settings.interval_seconds,
        ) {
            (Some(calendar), None, 0) => calendar.next_after(now).map_err(ApiError::input)?,
            (None, Some(due), _) => due,
            (None, None, _) => return Err(ApiError::bad("请填写下次运行时间或日历规则")),
            _ => {
                return Err(ApiError::bad(
                    "日历规则不能与下次运行时间或固定间隔同时设置",
                ));
            }
        };
        scheduler::validate_timing(&self.history, now, due, settings.interval_seconds)
            .map_err(ApiError::input)?;
        if let Some(target) = settings.knowledge_review {
            if settings.reminder
                || settings.model.is_some()
                || settings.workflow.is_some()
                || settings.source_run_id.is_some()
                || settings.goal
            {
                return Err(ApiError::bad("知识页复核只使用已选知识页的网页引文"));
            }
            let mut input = Input::for_knowledge_review(target);
            input.name = name.into();
            input.calendar = settings.calendar.clone();
            input.group_runs = group_runs;
            input.allow_paired_run = settings.allow_paired_run;
            return Ok((self.confirm_schedule(input)?, due));
        }
        if settings.reminder {
            self.reminders_enabled()?;
            if settings.model.is_some()
                || settings.workflow.is_some()
                || settings.source_run_id.is_some()
                || settings.goal
                || settings.allow_paired_run
            {
                return Err(ApiError::bad("纯文本提醒只需提醒内容和时间"));
            }
            let mut input = Input::reminder(&settings.prompt).map_err(ApiError::input)?;
            input.name = scheduler::plan_name(name).map_err(ApiError::input)?;
            input.calendar = settings.calendar.clone();
            input.group_runs = group_runs;
            return Ok((input, due));
        }
        let source_turn = settings
            .source_run_id
            .as_deref()
            .map(|id| self.run(id).map(|run| run.record.id))
            .transpose()?;
        let input = self.confirm_schedule(Input {
            prompt: settings.prompt.trim().to_owned(),
            name: name.into(),
            model: settings
                .model
                .as_deref()
                .unwrap_or(self.gateway()?.default_route())
                .to_owned(),
            workflow: settings.workflow.clone(),
            source_turn,
            goal: settings.goal,
            scope: 0,
            reminder: false,
            calendar: settings.calendar.clone(),
            group_runs,
            allow_paired_run: settings.allow_paired_run,
            knowledge_review: None,
        })?;
        Ok((input, due))
    }

    fn confirm_schedule(&self, mut input: Input) -> ApiResult<Input> {
        input.name = scheduler::plan_name(&input.name).map_err(ApiError::input)?;
        if input.knowledge_review.is_some() {
            input
                .confirm_knowledge_review(&self.history, self.knowledge_review_enabled())
                .map_err(ApiError::input)?;
            return Ok(input);
        }
        if input.reminder {
            self.reminders_enabled()?;
            let mut refreshed = Input::reminder(&input.prompt).map_err(ApiError::input)?;
            refreshed.name = input.name;
            refreshed.calendar = input.calendar;
            refreshed.group_runs = input.group_runs;
            return Ok(refreshed);
        }
        let run = scheduler::prepare(
            &self.history,
            &self.path,
            self.gateway()?,
            &self.workflows,
            &input,
        )
        .map_err(ApiError::input)?;
        if input.goal && !run.compares_quotes() {
            return Err(ApiError::bad("Goal Mode 需要对比报价工作流"));
        }
        input.scope = run
            .checkpoint(input.goal)
            .map_err(ApiError::input)?
            .scope_id();
        Ok(input)
    }

    fn write_schedule(
        &mut self,
        change: ScheduleChange<'_>,
        key: &str,
        digest: &[u8],
    ) -> ApiResult<String> {
        let id = self.history.write_edge_schedule(change, key, digest)?;
        self.next_schedule_check = Some(Instant::now());
        Ok(id)
    }
}
