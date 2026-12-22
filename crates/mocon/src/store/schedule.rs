use super::{History, Record};
use crate::{
    plugins::scheduler::{Input, KnowledgeReview, Plan},
    run::{Attachment, RunStatus, Turn},
};
use anyhow::{ensure, Context, Result};
use rusqlite::{params, types::Type, Connection, OptionalExtension, Row, Transaction};
use std::path::Path;

const SELECT: &str =
    "SELECT id, input, due_at, strftime('%Y-%m-%d %H:%M', due_at, 'unixepoch', 'localtime'),
    interval_seconds, enabled, last_task, error FROM schedules";

pub(super) fn prepare_timing(db: &Connection) -> Result<()> {
    // ponytail: time one wall-clock span per trigger. Measuring active time would need
    // separate segments for pauses, crashes, and execution on paired nodes.
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS schedule_run_times (
            turn_id INTEGER PRIMARY KEY REFERENCES schedule_runs(turn_id) ON DELETE CASCADE,
            started_at_ms INTEGER NOT NULL,
            finished_at_ms INTEGER
        );
        CREATE TRIGGER IF NOT EXISTS schedule_run_finish
        AFTER UPDATE OF data ON turns
        WHEN EXISTS (
            SELECT 1 FROM schedule_run_times
            WHERE turn_id = NEW.id AND (finished_at_ms IS NULL) = (
                json_extract(NEW.data, '$.status') IN ('Complete', 'Stopped')
                OR json_type(NEW.data, '$.status.Failed') IS 'text'
            )
        )
        BEGIN
            UPDATE schedule_run_times
            SET finished_at_ms = CASE WHEN finished_at_ms IS NULL
                THEN CAST(ROUND(unixepoch('subsec') * 1000) AS INTEGER) END
            WHERE turn_id = NEW.id;
        END;",
    )?;
    Ok(())
}

fn plan(row: &Row<'_>) -> rusqlite::Result<Plan> {
    let input: String = row.get(1)?;
    Ok(Plan {
        id: row.get(0)?,
        edge_id: None,
        input: serde_json::from_str(&input).map_err(|err| {
            rusqlite::Error::FromSqlConversionFailure(1, Type::Text, Box::new(err))
        })?,
        due: row.get(2)?,
        due_label: row.get(3)?,
        interval: row.get(4)?,
        enabled: row.get(5)?,
        last_task: row.get(6)?,
        error: row.get(7)?,
    })
}

fn shared_plan(row: &Row<'_>) -> rusqlite::Result<Plan> {
    let mut plan = plan(row)?;
    plan.edge_id = Some(row.get(8)?);
    Ok(plan)
}

fn ensure_current(db: &Connection, previous: &Plan) -> Result<()> {
    let current = db
        .query_row(&format!("{SELECT} WHERE id = ?1"), [previous.id], plan)
        .optional()?
        .context("计划已删除")?;
    if let Some(expected) = &previous.edge_id {
        let id: Option<String> = db
            .query_row(
                "SELECT id FROM edge_schedules WHERE schedule = ?1",
                [previous.id],
                |row| row.get(0),
            )
            .optional()?;
        ensure!(id.as_ref() == Some(expected), "计划已变更，请重新打开计划");
    }
    ensure!(
        current.input == previous.input
            && current.due == previous.due
            && current.interval == previous.interval
            && current.enabled == previous.enabled
            && current.last_task == previous.last_task
            && current.error == previous.error,
        "计划已变更，请重新打开计划"
    );
    Ok(())
}

pub struct EdgeSchedule {
    pub id: String,
    pub plan: Plan,
    pub last_task_id: Option<String>,
    pub last_run_id: Option<String>,
    pub source_run_id: Option<String>,
}

pub(crate) struct ScheduleRun {
    pub turn: i64,
    pub task: i64,
    pub trigger: String,
    pub started_at: Option<i64>,
    pub duration_ms: Option<u64>,
    pub status: Option<RunStatus>,
}

pub(crate) enum ScheduleChange<'a> {
    Save {
        id: Option<&'a str>,
        input: &'a Input,
        due: i64,
        interval: i64,
        enabled: bool,
    },
    Pause(&'a str),
    Delete(&'a str),
}

const EDGE_SELECT: &str = "SELECT s.*, edge_schedules.id, edge_tasks.id,
    (SELECT edge_runs.id FROM schedule_runs AS r JOIN turns ON turns.id = r.turn_id
     JOIN edge_runs ON edge_runs.turn = r.turn_id WHERE r.schedule_id = s.id
     AND turns.task_id = s.last_task AND json_type(turns.data, '$.retry_of') IS NOT 'integer'
     ORDER BY r.turn_id DESC LIMIT 1),
    (SELECT id FROM edge_runs WHERE turn = json_extract(s.input, '$.source_turn'))";
const SCHEDULE_ID_JOIN: &str = "JOIN edge_schedules ON edge_schedules.schedule = s.id";

// ponytail: recover older, unlinked retries on demand through the same-task index.
// If very large histories make this scan costly, backfill the retry links once.
const PLAN_RUNS: &str = "WITH RECURSIVE plan_runs(turn_id, task_id, trigger, started_at) AS (
    SELECT r.turn_id, t.task_id,
        CASE WHEN json_type(t.data, '$.retry_of') IS 'integer' THEN 'retry' ELSE r.trigger END,
        r.started_at
    FROM schedule_runs AS r JOIN turns AS t ON t.id = r.turn_id
    WHERE r.schedule_id = ?1
    UNION ALL
    SELECT child.id, child.task_id, 'retry', NULL
    FROM plan_runs AS parent JOIN turns AS child
        ON child.task_id = parent.task_id AND child.id > parent.turn_id
    WHERE json_type(child.data, '$.retry_of') IS 'integer'
      AND json_extract(child.data, '$.retry_of') = parent.turn_id
      AND json_type(child.data, '$.reply_version.alternative') IS NULL
      AND NOT EXISTS (SELECT 1 FROM schedule_runs AS r WHERE r.turn_id = child.id)
)";

fn edge_plan(row: &Row<'_>) -> rusqlite::Result<EdgeSchedule> {
    Ok(EdgeSchedule {
        id: row.get(8)?,
        plan: shared_plan(row)?,
        last_task_id: row.get(9)?,
        last_run_id: row.get(10)?,
        source_run_id: row.get(11)?,
    })
}

impl History {
    pub(crate) fn schedule_workflow_references(
        &self,
        id: &str,
        retrieval: &str,
    ) -> Result<Vec<String>> {
        if !self
            .0
            .prepare("SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'schedules'")?
            .exists([])?
        {
            return Ok(Vec::new());
        }
        // ponytail: direct JSON lookup on demand. Index the workflow field if schedules grow beyond local use.
        let mut query = self.0.prepare_cached(
            "SELECT id, json_extract(input, '$.name') FROM schedules
             WHERE enabled = 1 AND json_extract(input, '$.workflow') IN (?1, ?2) ORDER BY id",
        )?;
        Ok(query
            .query_map(params![id, retrieval], |row| {
                let id: i64 = row.get(0)?;
                let name: Option<String> = row.get(1)?;
                Ok(match name.filter(|name| !name.is_empty()) {
                    Some(name) => format!("计划 · {name}（#{id}）"),
                    None => format!("计划 · #{id}"),
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn schedule_runs(
        &self,
        id: i64,
        before: Option<i64>,
        limit: i64,
        failures_only: bool,
    ) -> Result<Vec<ScheduleRun>> {
        let has_timing: bool = self.0.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'schedule_run_times')",
            [],
            |row| row.get(0),
        )?;
        let duration = if has_timing {
            "(SELECT finished_at_ms - started_at_ms FROM schedule_run_times
              WHERE turn_id = r.turn_id AND finished_at_ms >= started_at_ms)"
        } else {
            "NULL"
        };
        let mut query = self.0.prepare_cached(&format!(
            "{PLAN_RUNS}
             SELECT t.id, t.task_id, r.trigger, r.started_at, json_quote(json_extract(t.data, '$.status')),
                {duration}
             FROM plan_runs AS r JOIN turns AS t ON t.id = r.turn_id
             WHERE (?2 IS NULL OR r.turn_id < ?2)
               AND (NOT ?4 OR json_type(t.data, '$.status.Failed') IS 'text')
             ORDER BY r.turn_id DESC LIMIT ?3",
        ))?;
        Ok(query
            .query_map(params![id, before, limit, failures_only], |row| {
                Ok(ScheduleRun {
                    turn: row.get(0)?,
                    task: row.get(1)?,
                    trigger: row.get(2)?,
                    started_at: row.get(3)?,
                    status: serde_json::from_str(&row.get::<_, String>(4)?).ok(),
                    duration_ms: row
                        .get::<_, Option<i64>>(5)?
                        .and_then(|ms| u64::try_from(ms).ok()),
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn schedule_has_run(&self, id: i64, turn: i64) -> Result<bool> {
        Ok(self
            .0
            .prepare_cached(&format!(
                "{PLAN_RUNS} SELECT 1 FROM plan_runs WHERE turn_id = ?2"
            ))?
            .exists(params![id, turn])?)
    }

    pub fn schedules(&self) -> Result<Vec<Plan>> {
        let mut statement = self
            .0
            .prepare_cached(&format!("{SELECT} ORDER BY id DESC"))?;
        Ok(statement
            .query_map([], plan)?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn shared_schedules(&self) -> Result<Vec<Plan>> {
        let mut statement = self.0.prepare_cached(&format!(
            "SELECT s.*, edge_schedules.id FROM ({SELECT}) s {SCHEDULE_ID_JOIN} ORDER BY s.id DESC"
        ))?;
        Ok(statement
            .query_map([], shared_plan)?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn edge_schedule_row(&self, id: &str) -> Result<Option<i64>> {
        Ok(self
            .0
            .query_row(
                "SELECT schedule FROM edge_schedules WHERE id = ?",
                [id],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub(crate) fn edge_schedule_id(&self, row: i64) -> Result<String> {
        Ok(self.0.query_row(
            "SELECT id FROM edge_schedules WHERE schedule = ?1",
            [row],
            |row| row.get(0),
        )?)
    }

    pub fn edge_schedules(&self, before: Option<i64>, limit: i64) -> Result<Vec<EdgeSchedule>> {
        let mut statement = self.0.prepare_cached(&format!(
            "{EDGE_SELECT} FROM ({SELECT}) s {SCHEDULE_ID_JOIN} LEFT JOIN edge_tasks ON edge_tasks.task = s.last_task
             WHERE ?1 IS NULL OR s.id < ?1 ORDER BY s.id DESC LIMIT ?2",
        ))?;
        Ok(statement
            .query_map(params![before, limit], edge_plan)?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn edge_schedule(&self, id: &str) -> Result<Option<EdgeSchedule>> {
        Ok(self
            .0
            .query_row(
                &format!(
                    "{EDGE_SELECT} FROM ({SELECT}) s {SCHEDULE_ID_JOIN} LEFT JOIN edge_tasks ON edge_tasks.task = s.last_task
                     WHERE edge_schedules.id = ?1"
                ),
                [id],
                edge_plan,
            )
            .optional()?)
    }

    pub(crate) fn edge_schedule_replay(&self, key: &str) -> Result<Option<(Vec<u8>, String)>> {
        Ok(self
            .0
            .query_row(
                "SELECT digest, schedule FROM edge_schedule_actions WHERE key = ?1",
                [key],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?)
    }

    pub(crate) fn write_edge_schedule(
        &mut self,
        change: ScheduleChange<'_>,
        key: &str,
        digest: &[u8],
    ) -> Result<String> {
        let tx = self.0.transaction()?;
        let row_for = |id: &str| -> rusqlite::Result<i64> {
            tx.query_row(
                "SELECT schedule FROM edge_schedules WHERE id = ?1",
                [id],
                |row| row.get(0),
            )
        };
        let id = match change {
            ScheduleChange::Save {
                id: None,
                input,
                due,
                interval,
                enabled,
            } => {
                let row = insert(&tx, input, due, interval, enabled)?;
                tx.query_row(
                    "SELECT id FROM edge_schedules WHERE schedule = ?1",
                    [row],
                    |row| row.get(0),
                )?
            }
            ScheduleChange::Save {
                id: Some(id),
                input,
                due,
                interval,
                enabled,
            } => {
                replace(&tx, row_for(id)?, input, due, interval, enabled)?;
                id.to_owned()
            }
            ScheduleChange::Pause(id) => {
                tx.execute(
                    "UPDATE schedules SET enabled = 0, error = NULL WHERE id = ?1",
                    [row_for(id)?],
                )?;
                id.to_owned()
            }
            ScheduleChange::Delete(id) => {
                tx.execute("DELETE FROM schedules WHERE id = ?1", [row_for(id)?])?;
                id.to_owned()
            }
        };
        // Keep receipts when a plan is deleted so a delayed retry cannot recreate it.
        tx.execute(
            "INSERT INTO edge_schedule_actions(key, digest, schedule) VALUES (?1, ?2, ?3)",
            params![key, digest, id],
        )?;
        tx.commit()?;
        Ok(id)
    }

    pub fn next_schedule(
        &self,
        workflows: bool,
        reminders: bool,
        reviews: bool,
    ) -> Result<Option<Plan>> {
        Ok(self
            .0
            .query_row(
                &format!(
                    "{SELECT} WHERE enabled = 1 AND due_at IS NOT NULL
                     AND CASE WHEN json_extract(input, '$.knowledge_review') IS NOT NULL THEN ?3
                              WHEN json_extract(input, '$.reminder') THEN ?2 ELSE ?1 END
                     ORDER BY due_at, id LIMIT 1"
                ),
                params![workflows, reminders, reviews],
                plan,
            )
            .optional()?)
    }

    pub fn schedule_time(&self, local: &str) -> Result<i64> {
        let (timestamp, round_trip): (Option<i64>, Option<String>) = self.0.query_row(
            "SELECT unixepoch(?1, 'utc'), strftime('%Y-%m-%d %H:%M', unixepoch(?1, 'utc'), 'unixepoch', 'localtime')",
            [local], |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        ensure!(
            round_trip.as_deref() == Some(local),
            "请填写有效的本机时间，格式 YYYY-MM-DD HH:MM"
        );
        timestamp.context("计划时间无效")
    }

    pub fn schedule_label(&self, timestamp: i64) -> Result<String> {
        Ok(self.0.query_row(
            "SELECT strftime('%Y-%m-%d %H:%M', ?1, 'unixepoch', 'localtime')",
            [timestamp],
            |row| row.get(0),
        )?)
    }

    pub fn add_schedule(&self, input: &Input, due: i64, interval: i64) -> Result<()> {
        insert(&self.0, input, due, interval, true)?;
        Ok(())
    }

    pub(crate) fn ensure_knowledge_review_sweep(&self, now: i64) -> Result<()> {
        let exists: bool = self.0.query_row(
            "SELECT EXISTS(
                SELECT 1 FROM schedules
                WHERE json_extract(input, '$.knowledge_review.page_id') = 0
            )",
            [],
            |row| row.get(0),
        )?;
        if !exists {
            let mut input = Input::for_knowledge_review(KnowledgeReview {
                page_id: 0,
                revision: 0,
            });
            input.name = "知识页全库巡检".into();
            input.prompt = "知识页全库巡检".into();
            input.group_runs = true;
            insert(&self.0, &input, now + 60, 86_400, true)?;
        }
        Ok(())
    }

    pub(crate) fn remove_knowledge_review_sweep(&self) -> Result<()> {
        self.0.execute(
            "DELETE FROM schedules WHERE json_extract(input, '$.knowledge_review.page_id') = 0",
            [],
        )?;
        Ok(())
    }

    pub(crate) fn ensure_current_shared_schedule(&self, previous: &Plan) -> Result<()> {
        ensure!(previous.edge_id.is_some(), "请重新打开共享计划");
        ensure_current(&self.0, previous)
    }

    pub(crate) fn replace_schedule(
        &mut self,
        previous: &Plan,
        input: &Input,
        due: i64,
        interval: i64,
    ) -> Result<()> {
        let tx = self
            .0
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        ensure_current(&tx, previous)?;
        replace(&tx, previous.id, input, due, interval, previous.enabled)?;
        tx.commit()?;
        Ok(())
    }

    pub fn pause_schedule(&self, id: i64, error: Option<&str>) -> Result<()> {
        self.0.execute(
            "UPDATE schedules SET enabled = 0, error = ?2 WHERE id = ?1",
            params![id, error],
        )?;
        Ok(())
    }

    pub fn enable_schedule(&self, id: i64, input: &Input) -> Result<()> {
        let changed = self.0.execute("UPDATE schedules SET enabled = 1, input = ?2, error = NULL WHERE id = ?1 AND due_at IS NOT NULL", params![id, serde_json::to_string(input)?])?;
        ensure!(changed == 1, "找不到尚未完成的计划");
        Ok(())
    }

    pub fn remove_schedule(&self, id: i64) -> Result<()> {
        self.0
            .execute("DELETE FROM schedules WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn begin_scheduled(
        &mut self,
        plan: &Plan,
        now: i64,
        turn: Turn,
        attachments: &[Attachment],
    ) -> Result<(i64, Record)> {
        let next = plan.advance(now)?;
        let tx = self.0.transaction()?;
        let existing = grouped_task(&tx, plan.id)?;
        let (task, record) = Self::insert_turn(&tx, existing, turn, attachments)?;
        let changed = tx.execute(
            "UPDATE schedules SET due_at = ?3, enabled = ?4, last_task = ?5, error = NULL
             WHERE id = ?1 AND due_at = ?2 AND enabled = 1",
            params![plan.id, plan.due, next, next.is_some(), task],
        )?;
        ensure!(changed == 1, "这个计划的到期记录已变更");
        link(&tx, plan.id, &record, "scheduled", now)?;
        tx.commit()?;
        Ok((task, record))
    }

    pub(crate) fn begin_manual_schedule(
        &mut self,
        plan: i64,
        now: i64,
        turn: Turn,
        attachments: &[Attachment],
    ) -> Result<(i64, Record)> {
        let tx = self.0.transaction()?;
        let started = Self::insert_manual_schedule(&tx, plan, now, turn, attachments)?;
        tx.commit()?;
        Ok(started)
    }

    pub(super) fn insert_manual_schedule(
        tx: &Transaction<'_>,
        plan: i64,
        now: i64,
        turn: Turn,
        attachments: &[Attachment],
    ) -> Result<(i64, Record)> {
        let existing = grouped_task(tx, plan)?;
        let (task, record) = Self::insert_turn(tx, existing, turn, attachments)?;
        let changed = tx.execute(
            "UPDATE schedules SET last_task = ?2 WHERE id = ?1",
            params![plan, task],
        )?;
        ensure!(changed == 1, "找不到计划任务");
        link(tx, plan, &record, "manual", now)?;
        Ok((task, record))
    }

    pub(super) fn pause_restored_schedules(path: &Path) -> Result<()> {
        let db = Connection::open(path)?;
        let exists: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'schedules')", [], |row| row.get(0))?;
        if exists {
            db.execute("UPDATE schedules SET enabled = 0, error = '恢复备份后，请确认是否重新启用' WHERE enabled = 1", [])?;
        }
        Ok(())
    }
}

pub(super) fn link_retry(tx: &Transaction<'_>, task: i64, record: &Record) -> Result<()> {
    let Some(previous) = record.turn.retry_of else {
        return Ok(());
    };
    if matches!(
        record.turn.reply_version,
        Some(crate::run::ReplyVersion::Alternative(_))
    ) {
        return Ok(());
    }
    let origin = tx
        .prepare_cached(
            "WITH RECURSIVE lineage(id) AS (
            SELECT id FROM turns WHERE id = ?1 AND task_id = ?2 AND id < ?3
            UNION ALL
            SELECT parent.id FROM lineage AS l JOIN turns AS child ON child.id = l.id
            JOIN turns AS parent ON parent.id = json_extract(child.data, '$.retry_of')
                AND parent.task_id = child.task_id AND parent.id < child.id
            WHERE json_type(child.data, '$.retry_of') IS 'integer'
              AND json_type(child.data, '$.reply_version.alternative') IS NULL
              AND NOT EXISTS (SELECT 1 FROM schedule_runs AS r WHERE r.turn_id = child.id)
        )
        SELECT r.schedule_id, r.trigger FROM lineage AS l
        JOIN schedule_runs AS r ON r.turn_id = l.id LIMIT 1",
        )?
        .query_row(params![previous, task, record.id], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })
        .optional()?;
    if let Some((plan, trigger)) = origin {
        link(
            tx,
            plan,
            record,
            &trigger,
            crate::plugins::scheduler::now()?,
        )?;
    }
    Ok(())
}

fn grouped_task(tx: &Transaction<'_>, schedule: i64) -> Result<Option<i64>> {
    // Legacy links can identify a run for display. Reusing a task requires a recorded trigger.
    Ok(tx
        .query_row(
            "SELECT s.last_task FROM schedules AS s
         WHERE s.id = ?1 AND json_extract(s.input, '$.group_runs') = 1
           AND EXISTS (SELECT 1 FROM schedule_runs AS r JOIN turns AS t ON t.id = r.turn_id
                       WHERE r.schedule_id = s.id AND t.task_id = s.last_task
                         AND r.trigger IN ('scheduled', 'manual'))",
            [schedule],
            |row| row.get(0),
        )
        .optional()?)
}

fn link(tx: &Transaction<'_>, plan: i64, record: &Record, trigger: &str, now: i64) -> Result<()> {
    tx.execute("INSERT INTO schedule_runs(turn_id, schedule_id, trigger, started_at) VALUES (?1, ?2, ?3, ?4)",
        params![record.id, plan, trigger, now])?;
    let finished = matches!(
        record.turn.status,
        RunStatus::Complete | RunStatus::Stopped | RunStatus::Failed(_)
    );
    tx.execute(
        "INSERT INTO schedule_run_times(turn_id, started_at_ms, finished_at_ms)
         SELECT ?1, ms, CASE WHEN ?2 THEN ms END
         FROM (SELECT CAST(ROUND(unixepoch('subsec') * 1000) AS INTEGER) AS ms)",
        params![record.id, finished],
    )?;
    if matches!(record.turn.status, RunStatus::Complete) {
        History::insert_notification(tx, record.id, 0)?;
    }
    Ok(())
}

fn insert(db: &Connection, input: &Input, due: i64, interval: i64, enabled: bool) -> Result<i64> {
    Ok(db.query_row("INSERT INTO schedules(input, due_at, interval_seconds, enabled) VALUES (?1, ?2, ?3, ?4) RETURNING id",
        params![serde_json::to_string(input)?, due, interval, enabled], |row| row.get(0))?)
}

fn replace(
    db: &Connection,
    id: i64,
    input: &Input,
    due: i64,
    interval: i64,
    enabled: bool,
) -> Result<()> {
    let changed = db.execute(
        "UPDATE schedules SET input = ?2, due_at = ?3, interval_seconds = ?4, enabled = ?5, error = NULL WHERE id = ?1",
        params![id, serde_json::to_string(input)?, due, interval, enabled],
    )?;
    ensure!(changed == 1, "找不到计划任务");
    Ok(())
}

#[test]
fn knowledge_review_sweep_schedule_is_idempotent_and_removable() -> Result<()> {
    let root = tempfile::tempdir()?;
    let path = History::path(root.path())?;
    let history = History::open(&path)?;
    let now = crate::plugins::scheduler::now()?;
    history.ensure_knowledge_review_sweep(now)?;
    history.ensure_knowledge_review_sweep(now)?;
    let plans = history.schedules()?;
    assert_eq!(
        plans
            .iter()
            .filter(|plan| plan
                .input
                .knowledge_review
                .is_some_and(|review| review.page_id == 0))
            .count(),
        1
    );
    history.remove_knowledge_review_sweep()?;
    assert!(history.schedules()?.into_iter().all(|plan| plan
        .input
        .knowledge_review
        .is_none_or(|review| review.page_id != 0)));
    Ok(())
}

#[test]
fn schedule_duration_keeps_the_first_trigger_and_updates_after_resume() -> Result<()> {
    let root = tempfile::tempdir()?;
    let path = History::path(root.path())?;
    let mut history = History::open(&path)?;
    let input = Input::reminder("检查仪表")?;
    let now = crate::plugins::scheduler::now()?;
    history.add_schedule(&input, now + 60, 0)?;
    let plan = history.schedules()?.remove(0).id;
    let mut turn = input.reminder_turn()?;
    turn.status = RunStatus::Running;
    let (task, mut run) = history.begin_manual_schedule(plan, now, turn, &[])?;
    let duration = |db: &History| -> Result<Option<u64>> {
        Ok(db.schedule_runs(plan, None, 1, false)?[0].duration_ms)
    };
    assert_eq!(duration(&history)?, None);
    history.0.execute(
        "UPDATE schedule_run_times SET started_at_ms = started_at_ms - 5000 WHERE turn_id = ?1",
        [run.id],
    )?;
    run.turn.status = RunStatus::Stopped;
    history.save(&run)?;
    assert!(duration(&history)?.is_some_and(|ms| ms >= 5000));
    history.0.execute(
        "UPDATE schedule_run_times SET finished_at_ms = started_at_ms + 100 WHERE turn_id = ?1",
        [run.id],
    )?;
    history.save(&run)?;
    assert_eq!(duration(&history)?, Some(100));
    run.turn.status = RunStatus::Running;
    history.save(&run)?;
    assert_eq!(duration(&history)?, None);
    run.turn.status = RunStatus::Failed("仪表不可用".into());
    history.save(&run)?;
    assert!(duration(&history)?.is_some_and(|ms| ms >= 5000));
    assert_eq!(
        duration(&History::open_read_only(&path)?)?,
        duration(&history)?
    );

    let mut retry = run.turn.clone();
    retry.retry_of = Some(run.id);
    let (_, legacy) = history.begin(Some(task), retry.clone(), &[])?;
    history
        .0
        .execute("DELETE FROM schedule_runs WHERE turn_id = ?1", [legacy.id])?;
    let read_only = History::open_read_only(&path)?;
    assert!(read_only.schedule_has_run(plan, legacy.id)?);
    let rows = read_only.schedule_runs(plan, None, 10, true)?;
    assert_eq!(rows[0].turn, legacy.id);
    assert_eq!(rows[0].trigger, "retry");
    assert_eq!(rows[0].started_at, None);
    assert_eq!(
        read_only.schedule_runs(plan, Some(legacy.id), 1, false)?[0].turn,
        run.id
    );
    drop(read_only);

    retry.retry_of = Some(legacy.id);
    retry.status = RunStatus::Running;
    let (_, mut fresh) = history.begin(Some(task), retry.clone(), &[])?;
    let (_, unrelated) = history.begin(None, retry, &[])?;
    assert!(!history.schedule_has_run(plan, unrelated.id)?);
    fresh.turn.status = RunStatus::Complete;
    history.save(&fresh)?;
    let rows = history.schedule_runs(plan, None, 10, false)?;
    assert_eq!(
        rows.iter().map(|row| row.turn).collect::<Vec<_>>(),
        [fresh.id, legacy.id, run.id]
    );
    assert_eq!((&rows[0].trigger[..], rows[0].task), ("retry", task));
    assert!(rows[0].started_at.is_some() && rows[0].duration_ms.is_some());
    assert_eq!(history.schedule_runs(plan, None, 10, true)?.len(), 2);

    history
        .0
        .execute_batch("DROP TRIGGER schedule_run_finish; DROP TABLE schedule_run_times;")?;
    drop(history);
    assert_eq!(duration(&History::open_read_only(&path)?)?, None);
    assert_eq!(duration(&History::open(&path)?)?, None);
    Ok(())
}
