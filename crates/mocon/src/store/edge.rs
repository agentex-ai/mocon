use super::{
    Attachment, CURRENT_NOTIFICATION_QUESTION, Digest, Document, DocumentFormat,
    FAILED_NOTIFICATION_ID, History, OptionalExtension, Record, Result, Sha256, Transaction, Turn,
    params,
};
use anyhow::{Context, ensure};
use rusqlite::blob::Blob;
use serde::{Deserialize, Serialize};
use std::{borrow::Cow, path::Path};

#[derive(Serialize)]
pub struct EdgeTask {
    #[serde(skip)]
    pub row: i64,
    pub id: String,
    pub title: String,
    pub in_library: bool,
    pub pinned: bool,
    pub archived: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matched_run_id: Option<String>,
}

pub struct EdgeRun {
    pub task: i64,
    pub task_id: String,
    pub id: String,
    pub revision: i64,
    pub record: Record,
}

pub(crate) struct AutomationRun {
    pub turn: i64,
    #[cfg(feature = "desktop")]
    pub task: i64,
    #[cfg(feature = "desktop")]
    pub title: String,
    pub run_id: String,
    pub task_id: String,
    pub accepted_at: Option<i64>,
    pub sample: bool,
    pub attachment_name: Option<String>,
    pub status: crate::run::RunStatus,
    pub latest_retry: Option<AutomationRetry>,
}

#[cfg(feature = "desktop")]
impl AutomationRun {
    pub(crate) fn failed_attempt(&self) -> Option<i64> {
        let (turn, status) = self.latest_retry.as_ref()
            .map_or((self.turn, &self.status), |retry| (retry.turn, &retry.status));
        matches!(status, crate::run::RunStatus::Failed(_)).then_some(turn)
    }
}

pub(crate) struct AutomationRetry {
    pub turn: i64,
    pub run_id: Option<String>,
    pub status: crate::run::RunStatus,
}

#[derive(Default)]
pub(crate) struct AutomationPage {
    pub runs: Vec<AutomationRun>,
    pub next_before: Option<i64>,
    #[cfg(feature = "desktop")]
    pub scope: String,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WorkflowRunsQuery {
    pub before: Option<i64>,
    #[serde(default)]
    pub failures_only: bool,
}

pub(crate) struct WorkflowRun {
    pub turn: i64,
    #[cfg(feature = "desktop")]
    pub task: i64,
    pub title: String,
    pub model: String,
    pub status: crate::run::RunStatus,
    pub retry: bool,
    pub trigger: Option<String>,
    pub started_at: Option<i64>,
    pub completed_at: Option<i64>,
    pub duration_ms: Option<u64>,
}

pub(crate) struct WorkflowRuns {
    pub runs: Vec<WorkflowRun>,
    pub next_before: Option<i64>,
}

pub(crate) struct ReflectionCandidate {
    pub turn: i64,
    pub run_id: String,
    pub task_id: String,
    pub title: String,
    pub workflow: String,
    pub revision: Option<String>,
    pub failure: String,
    pub successful_runs: i64,
}

pub(crate) struct ReflectionCandidates {
    pub candidates: Vec<ReflectionCandidate>,
    pub next_before: Option<i64>,
}

pub(crate) struct RuntimeMetrics {
    pub total: i64,
    pub complete: i64,
    pub failed: i64,
    pub stopped: i64,
    pub waiting_input: i64,
    pub queued: i64,
    pub running: i64,
    pub duration_samples: i64,
    pub average_duration_ms: Option<i64>,
    pub p95_duration_ms: Option<i64>,
}

pub(crate) struct CompanionSession {
    pub turn: i64,
    pub run_id: String,
    pub task_id: String,
    pub title: String,
    pub workflow: Option<String>,
    pub model: String,
    pub status: crate::run::RunStatus,
    pub started_at: Option<i64>,
    pub completed_at: Option<i64>,
    pub duration_ms: Option<u64>,
    pub activity_count: i64,
}

pub(crate) struct CompanionSessions {
    pub sessions: Vec<CompanionSession>,
    pub next_before: Option<i64>,
}

#[derive(Serialize)]
pub(crate) struct EdgeNotification {
    #[serde(skip)]
    pub sequence: i64,
    run_id: String,
    task_id: String,
    title: String,
    #[serde(flatten)]
    kind: NotificationKind,
}

#[derive(Clone, Copy, Deserialize, Hash, Serialize)]
#[serde(untagged)]
pub(crate) enum NotificationKind {
    Completed { completed_at: i64 },
    Waiting { question_id: i64, created_at: i64 },
    Failed { failed_at: i64 },
}

impl EdgeNotification {
    pub(crate) fn cursor(&self) -> Cow<'_, str> {
        self.kind.cursor(&self.run_id)
    }

    pub(crate) fn event(&self) -> &'static str {
        match self.kind {
            NotificationKind::Completed { .. } => "run_completed",
            NotificationKind::Waiting { .. } => "run_waiting_input",
            NotificationKind::Failed { .. } => "run_failed",
        }
    }
}

impl NotificationKind {
    pub(crate) fn cursor(self, run: &str) -> Cow<'_, str> {
        match self {
            Self::Completed { .. } => Cow::Borrowed(run),
            Self::Waiting { question_id, .. } => Cow::Owned(format!("{run}.{question_id}")),
            Self::Failed { .. } => Cow::Owned(format!("{run}.failed")),
        }
    }
}

impl History {
    pub(crate) fn companion_sessions(
        &self,
        before: Option<i64>,
        limit: i64,
    ) -> Result<CompanionSessions> {
        let mut query = self.0.prepare_cached(
            "SELECT t.id, edge_runs.id, edge_tasks.id, tasks.title,
                    json_extract(t.data, '$.workflow_id'), coalesce(json_extract(t.data, '$.model'), ''),
                    json_quote(json_extract(t.data, '$.status')),
                    timing.started_at_ms / 1000, timing.finished_at_ms / 1000,
                    CASE WHEN timing.finished_at_ms >= timing.started_at_ms
                         THEN timing.finished_at_ms - timing.started_at_ms END,
                    coalesce(json_array_length(json_extract(t.data, '$.activities')), 0)
             FROM turns AS t
             JOIN tasks ON tasks.id = t.task_id
             JOIN edge_tasks ON edge_tasks.task = t.task_id
             JOIN edge_runs ON edge_runs.turn = t.id
             LEFT JOIN edge_run_times AS timing ON timing.turn_id = t.id
             WHERE (?1 IS NULL OR t.id < ?1)
             ORDER BY t.id DESC LIMIT ?2",
        )?;
        let mut rows = query.query(params![before, limit + 1])?;
        let mut sessions = Vec::new();
        while let Some(row) = rows.next()? {
            sessions.push(CompanionSession {
                turn: row.get(0)?,
                run_id: row.get(1)?,
                task_id: row.get(2)?,
                title: row.get(3)?,
                workflow: row.get(4)?,
                model: row.get(5)?,
                status: serde_json::from_str(&row.get::<_, String>(6)?)
                    .context("无法读取 Companion 运行状态")?,
                started_at: row.get(7)?,
                completed_at: row.get(8)?,
                duration_ms: row
                    .get::<_, Option<i64>>(9)?
                    .and_then(|ms| u64::try_from(ms).ok()),
                activity_count: row.get(10)?,
            });
        }
        let next_before = (sessions.len() as i64 > limit).then(|| sessions[limit as usize - 1].turn);
        sessions.truncate(limit as usize);
        Ok(CompanionSessions { sessions, next_before })
    }

    pub(crate) fn runtime_metrics(&self) -> Result<RuntimeMetrics> {
        // ponytail: cap the on-demand scan. A future metrics store can retain longer windows.
        let mut query = self.0.prepare_cached(
            "SELECT CASE WHEN json_type(t.data, '$.status.Failed') IS 'text' THEN 'failed'
                    ELSE lower(json_extract(t.data, '$.status')) END,
                    CASE WHEN timing.finished_at_ms >= timing.started_at_ms
                         THEN timing.finished_at_ms - timing.started_at_ms END
             FROM turns AS t
             JOIN edge_runs ON edge_runs.turn = t.id
             LEFT JOIN edge_run_times AS timing ON timing.turn_id = t.id
             ORDER BY t.id DESC LIMIT 2048",
        )?;
        let mut rows = query.query([])?;
        let mut metrics = RuntimeMetrics {
            total: 0,
            complete: 0,
            failed: 0,
            stopped: 0,
            waiting_input: 0,
            queued: 0,
            running: 0,
            duration_samples: 0,
            average_duration_ms: None,
            p95_duration_ms: None,
        };
        let mut durations = Vec::new();
        while let Some(row) = rows.next()? {
            metrics.total += 1;
            match row.get::<_, Option<String>>(0)?.as_deref() {
                Some("complete") => metrics.complete += 1,
                Some("failed") => metrics.failed += 1,
                Some("stopped") => metrics.stopped += 1,
                Some("waitinginput") | Some("waiting_input") => metrics.waiting_input += 1,
                Some("queued") => metrics.queued += 1,
                Some("running") => metrics.running += 1,
                _ => {}
            }
            if let Some(duration) = row.get::<_, Option<i64>>(1)? {
                durations.push(duration.max(0));
            }
        }
        durations.sort_unstable();
        metrics.duration_samples = durations.len() as i64;
        if !durations.is_empty() {
            metrics.average_duration_ms = Some(durations.iter().sum::<i64>() / durations.len() as i64);
            let index = ((durations.len() - 1) * 95).div_ceil(100);
            metrics.p95_duration_ms = durations.get(index).copied();
        }
        Ok(metrics)
    }

    pub(crate) fn reflection_candidates(
        &self,
        before: Option<i64>,
        limit: i64,
    ) -> Result<ReflectionCandidates> {
        let mut query = self.0.prepare_cached(
            "SELECT t.id, edge_runs.id, edge_tasks.id, tasks.title,
                    json_extract(t.data, '$.workflow_id'),
                    json_extract(t.data, '$.checkpoint.skill_revision'),
                    json_extract(t.data, '$.status.Failed'),
                    (SELECT count(*) FROM turns AS completed
                     WHERE completed.id != t.id
                       AND json_extract(completed.data, '$.workflow_id') = json_extract(t.data, '$.workflow_id')
                       AND json_extract(completed.data, '$.status') = 'Complete')
             FROM turns AS t
             JOIN tasks ON tasks.id = t.task_id
             JOIN edge_runs ON edge_runs.turn = t.id
             JOIN edge_tasks ON edge_tasks.task = t.task_id
             WHERE json_type(t.data, '$.status.Failed') IS 'text'
               AND json_type(t.data, '$.workflow_id') IS 'text'
               AND (?1 IS NULL OR t.id < ?1)
               AND NOT EXISTS (SELECT 1 FROM archived_tasks WHERE task_id = t.task_id)
             ORDER BY t.id DESC LIMIT ?2",
        )?;
        let mut rows = query.query(params![before, limit + 1])?;
        let mut candidates = Vec::new();
        while let Some(row) = rows.next()? {
            candidates.push(ReflectionCandidate {
                turn: row.get(0)?,
                run_id: row.get(1)?,
                task_id: row.get(2)?,
                title: row.get(3)?,
                workflow: row.get(4)?,
                revision: row.get(5)?,
                failure: row.get(6)?,
                successful_runs: row.get(7)?,
            });
        }
        let next_before = (candidates.len() as i64 > limit)
            .then(|| candidates[limit as usize - 1].turn);
        candidates.truncate(limit as usize);
        Ok(ReflectionCandidates {
            candidates,
            next_before,
        })
    }

    pub(crate) fn document_preview_formats(&self, turn: i64) -> Result<Vec<(i64, String)>> {
        let mut statement = self.0.prepare(
            "SELECT attachment, format FROM turn_documents WHERE turn_id = ?1 AND length(data) > 0
             AND format IN ('pdf', 'docx', 'xlsx', 'pptx') ORDER BY attachment",
        )?;
        let formats = statement
            .query_map([turn], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(formats)
    }

    pub(crate) fn document_preview(
        &self,
        turn: i64,
        index: usize,
    ) -> Result<(DocumentFormat, String, Blob<'_>)> {
        let (rowid, format, digest): (i64, String, Option<String>) = self
            .0
            .query_row(
                "SELECT rowid, format, sha256 FROM turn_documents
                 WHERE turn_id = ?1 AND attachment = ?2 AND length(data) > 0",
                params![turn, i64::try_from(index)?],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .context("缺少附件的预览副本")?;
        let format = DocumentFormat::parse(&format)?;
        let open = || {
            self.0
                .blob_open("main", "turn_documents", "data", rowid, true)
        };
        let mut data = open()?;
        let size = data.len();
        Document::validate(format, &mut data, size)?;
        if let Some(digest) = digest {
            ensure!(
                digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit()),
                "预览副本的散列无效"
            );
            return Ok((format, digest, data));
        }
        // ponytail: fill legacy digests on first preview instead of re-reading
        // the entire document archive when a profile opens.
        let mut hash = Sha256::new();
        let mut bytes = [0; 64 * 1024];
        for start in (0..size).step_by(bytes.len()) {
            let chunk = &mut bytes[..(size - start).min(64 * 1024)];
            data.read_at_exact(chunk, start)?;
            hash.update(chunk);
        }
        let digest = format!("{:x}", hash.finalize());
        drop(data);
        self.0.execute(
            "UPDATE turn_documents SET sha256 = ?1 WHERE rowid = ?2",
            params![digest, rowid],
        )?;
        Ok((format, digest, open()?))
    }

    pub fn prepare_edge(&mut self) -> Result<()> {
        let tx = self.0.transaction()?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS edge_tasks (
                task INTEGER PRIMARY KEY REFERENCES tasks(id) ON DELETE CASCADE,
                id TEXT NOT NULL UNIQUE DEFAULT (lower(hex(randomblob(16))))
            );
            CREATE TABLE IF NOT EXISTS edge_runs (
                turn INTEGER PRIMARY KEY REFERENCES turns(id) ON DELETE CASCADE,
                id TEXT NOT NULL UNIQUE DEFAULT (lower(hex(randomblob(16))))
            );
            CREATE TABLE IF NOT EXISTS edge_run_times (
                turn_id INTEGER PRIMARY KEY REFERENCES turns(id) ON DELETE CASCADE,
                started_at_ms INTEGER,
                finished_at_ms INTEGER
            );
            CREATE TABLE IF NOT EXISTS edge_actions (
                key TEXT PRIMARY KEY,
                digest BLOB NOT NULL,
                run TEXT REFERENCES edge_runs(id) ON DELETE SET NULL,
                accepted_at INTEGER
            );
            CREATE TABLE IF NOT EXISTS edge_task_branches (
                task INTEGER PRIMARY KEY REFERENCES tasks(id) ON DELETE CASCADE,
                source_turn INTEGER NOT NULL REFERENCES turns(id) ON DELETE CASCADE,
                through_turn INTEGER NOT NULL,
                attachment_count INTEGER NOT NULL,
                request_key BLOB NOT NULL UNIQUE
            );
            CREATE TABLE IF NOT EXISTS edge_run_queue (
                turn INTEGER PRIMARY KEY REFERENCES turns(id) ON DELETE CASCADE,
                device TEXT
            );
            CREATE TABLE IF NOT EXISTS edge_schedules (
                schedule INTEGER PRIMARY KEY REFERENCES schedules(id) ON DELETE CASCADE,
                id TEXT NOT NULL UNIQUE DEFAULT (lower(hex(randomblob(16))))
            );
            CREATE TABLE IF NOT EXISTS edge_schedule_actions (
                key TEXT PRIMARY KEY,
                digest BLOB NOT NULL,
                schedule TEXT NOT NULL
            );
            INSERT INTO edge_tasks(task) SELECT id FROM tasks WHERE id NOT IN (SELECT task FROM edge_tasks);
            INSERT INTO edge_runs(turn) SELECT id FROM turns WHERE id NOT IN (SELECT turn FROM edge_runs);
            INSERT OR IGNORE INTO edge_run_times(turn_id)
                SELECT turn FROM edge_runs;
            INSERT INTO edge_schedules(schedule) SELECT id FROM schedules WHERE id NOT IN (SELECT schedule FROM edge_schedules);
            CREATE TRIGGER IF NOT EXISTS edge_task_identity AFTER INSERT ON tasks BEGIN
                INSERT INTO edge_tasks(task) VALUES (NEW.id);
            END;
            CREATE TRIGGER IF NOT EXISTS edge_run_identity AFTER INSERT ON turns BEGIN
                INSERT INTO edge_runs(turn) VALUES (NEW.id);
            END;
            CREATE TRIGGER IF NOT EXISTS edge_run_timing AFTER INSERT ON edge_runs BEGIN
                INSERT OR IGNORE INTO edge_run_times(turn_id, started_at_ms, finished_at_ms)
                SELECT NEW.turn, clock.ms,
                    CASE WHEN json_extract(turns.data, '$.status') IN ('Complete', 'Stopped')
                              OR json_type(turns.data, '$.status.Failed') IS 'text'
                         THEN clock.ms END
                FROM turns, (SELECT CAST(ROUND(unixepoch('subsec') * 1000) AS INTEGER) AS ms) AS clock
                WHERE turns.id = NEW.turn;
            END;
            CREATE TRIGGER IF NOT EXISTS edge_run_timing_finish AFTER UPDATE OF data ON turns
            WHEN EXISTS (SELECT 1 FROM edge_run_times WHERE turn_id = NEW.id)
            BEGIN
                UPDATE edge_run_times
                SET finished_at_ms = CASE WHEN finished_at_ms IS NULL
                    AND (json_extract(NEW.data, '$.status') IN ('Complete', 'Stopped')
                         OR json_type(NEW.data, '$.status.Failed') IS 'text')
                    THEN CAST(ROUND(unixepoch('subsec') * 1000) AS INTEGER)
                    ELSE finished_at_ms END
                WHERE turn_id = NEW.id;
            END;
            CREATE TRIGGER IF NOT EXISTS edge_schedule_identity AFTER INSERT ON schedules BEGIN
                INSERT INTO edge_schedules(schedule) VALUES (NEW.id);
            END;",
        )?;
        let has_accepted_at = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('edge_actions') WHERE name = 'accepted_at')",
            [],
            |row| row.get::<_, bool>(0),
        )?;
        if !has_accepted_at {
            tx.execute_batch("ALTER TABLE edge_actions ADD COLUMN accepted_at INTEGER")?;
        }
        super::edge_sync::prepare(&tx)?;
        super::edge_devices::prepare(&tx)?;
        super::edge_audit::prepare(&tx)?;
        super::edge_execution::prepare(&tx)?;
        super::edge_photos::prepare(&tx)?;
        tx.commit()?;
        Ok(())
    }

    pub fn edge_task(&self, id: &str) -> Result<Option<EdgeTask>> {
        Ok(self
            .0
            .query_row(
                "SELECT tasks.id, edge_tasks.id, tasks.title, library_tasks.task_id IS NOT NULL,
                    pinned_tasks.task_id IS NOT NULL, archived_tasks.task_id IS NOT NULL
             FROM edge_tasks JOIN tasks ON tasks.id = edge_tasks.task
             LEFT JOIN library_tasks ON library_tasks.task_id = tasks.id
             LEFT JOIN pinned_tasks ON pinned_tasks.task_id = tasks.id
             LEFT JOIN archived_tasks ON archived_tasks.task_id = tasks.id WHERE edge_tasks.id = ?",
                [id],
                edge_task_row,
            )
            .optional()?)
    }

    pub fn edge_tasks(
        &self,
        before: Option<i64>,
        limit: i64,
        library_only: bool,
        archived: Option<bool>,
        pinned: Option<bool>,
    ) -> Result<Vec<EdgeTask>> {
        let mut query = self.0.prepare(
            "SELECT tasks.id, edge_tasks.id, tasks.title, library_tasks.task_id IS NOT NULL,
                pinned_tasks.task_id IS NOT NULL, archived_tasks.task_id IS NOT NULL
             FROM tasks JOIN edge_tasks ON tasks.id = edge_tasks.task
             LEFT JOIN library_tasks ON library_tasks.task_id = tasks.id
             LEFT JOIN pinned_tasks ON pinned_tasks.task_id = tasks.id
             LEFT JOIN archived_tasks ON archived_tasks.task_id = tasks.id
             WHERE (?1 IS NULL OR tasks.id < ?1) AND (NOT ?3 OR library_tasks.task_id IS NOT NULL)
                AND (?4 IS NULL OR (archived_tasks.task_id IS NOT NULL) = ?4)
                AND (?5 IS NULL OR (pinned_tasks.task_id IS NOT NULL) = ?5)
             ORDER BY tasks.id DESC LIMIT ?2",
        )?;
        Ok(query
            .query_map(
                params![before, limit, library_only, archived, pinned],
                edge_task_row,
            )?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn search_edge_tasks(
        &self,
        text: &str,
        before: Option<i64>,
        limit: i64,
        archived: Option<bool>,
        pinned: Option<bool>,
    ) -> Result<Vec<EdgeTask>> {
        let mut query = self.0.prepare(&format!(
            "WITH candidates AS (
                SELECT tasks.id AS task_row, edge_tasks.id AS id, tasks.title,
                    library_tasks.task_id IS NOT NULL AS in_library,
                    pinned_tasks.task_id IS NOT NULL AS pinned,
                    archived_tasks.task_id IS NOT NULL AS archived,
                    (SELECT edge_runs.id FROM turns AS readable
                     JOIN edge_runs ON edge_runs.turn = readable.id
                     WHERE readable.task_id = tasks.id
                       AND CASE WHEN json_valid(readable.data) THEN ({}) ELSE 0 END
                     ORDER BY readable.id DESC LIMIT 1) AS matched_run_id
                FROM tasks JOIN edge_tasks ON edge_tasks.task = tasks.id
                LEFT JOIN library_tasks ON library_tasks.task_id = tasks.id
                LEFT JOIN pinned_tasks ON pinned_tasks.task_id = tasks.id
                LEFT JOIN archived_tasks ON archived_tasks.task_id = tasks.id
                WHERE (?2 IS NULL OR tasks.id < ?2)
                  AND (?4 IS NULL OR (archived_tasks.task_id IS NOT NULL) = ?4)
                  AND (?5 IS NULL OR (pinned_tasks.task_id IS NOT NULL) = ?5)
            )
            SELECT * FROM candidates
            WHERE matched_run_id IS NOT NULL OR instr(lower(title), lower(?1)) > 0
            ORDER BY task_row DESC LIMIT ?3",
            super::TASK_TEXT_MATCH,
        ))?;
        Ok(query
            .query_map(params![text, before, limit, archived, pinned], |row| {
                let mut task = edge_task_row(row)?;
                task.matched_run_id = row.get(6)?;
                Ok(task)
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn edge_run(&self, id: &str) -> Result<Option<EdgeRun>> {
        self.0.query_row(
            "SELECT turns.task_id, edge_tasks.id, edge_runs.id, turns.id, turns.data, changes.seq
             FROM edge_runs JOIN turns ON turns.id = edge_runs.turn JOIN edge_tasks ON edge_tasks.task = turns.task_id
             JOIN edge_sync_changes AS changes ON changes.kind = 'run' AND changes.id = edge_runs.id
             WHERE edge_runs.id = ?",
            [id], edge_row,
        ).optional()?.map(parse_edge_row).transpose()
    }

    pub(crate) fn edge_run_id(&self, turn: i64) -> Result<Option<String>> {
        Ok(self
            .0
            .prepare_cached("SELECT id FROM edge_runs WHERE turn = ?1")?
            .query_row([turn], |row| row.get(0))
            .optional()?)
    }

    pub(crate) fn edge_run_row(&self, id: &str) -> Result<Option<i64>> {
        Ok(self
            .0
            .query_row("SELECT turn FROM edge_runs WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .optional()?)
    }

    pub fn edge_runs(&self, task: i64, before: Option<i64>, limit: i64) -> Result<Vec<EdgeRun>> {
        let mut query = self.0.prepare(
            "SELECT turns.task_id, edge_tasks.id, edge_runs.id, turns.id, turns.data, changes.seq
             FROM turns JOIN edge_tasks ON edge_tasks.task = turns.task_id JOIN edge_runs ON edge_runs.turn = turns.id
             JOIN edge_sync_changes AS changes ON changes.kind = 'run' AND changes.id = edge_runs.id
             WHERE turns.task_id = ?1 AND (?2 IS NULL OR turns.id < ?2) ORDER BY turns.id DESC LIMIT ?3",
        )?;
        query
            .query_map(params![task, before, limit], edge_row)?
            .map(|row| parse_edge_row(row?))
            .collect()
    }

    pub(crate) fn workflow_runs(&self, id: &str, filter: WorkflowRunsQuery) -> Result<WorkflowRuns> {
        const PAGE: usize = 20;
        for (name, schema) in [
            ("edge_runs", "turn INTEGER PRIMARY KEY, id TEXT NOT NULL"),
            ("edge_run_times", "turn_id INTEGER PRIMARY KEY, started_at_ms INTEGER, finished_at_ms INTEGER"),
            ("edge_actions", "run TEXT, key TEXT"),
            ("schedule_runs", "turn_id INTEGER PRIMARY KEY, trigger TEXT"),
        ] {
            let present: bool = self.0.query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = ?1)",
                [name],
                |row| row.get(0),
            )?;
            if !present {
                self.0.execute_batch(&format!("CREATE TEMP TABLE IF NOT EXISTS {name} ({schema})"))?;
            }
        }
        // ponytail: read the workflow ID and optional timing metadata on demand. Add a history index if large reports are slow.
        let mut query = self.0.prepare_cached(
            "SELECT t.id, t.task_id, tasks.title, coalesce(t.data ->> '$.model', ''),
                    json_quote(json_extract(t.data, '$.status')),
                    json_type(t.data, '$.retry_of') IS 'integer'
                      AND json_type(t.data, '$.reply_version.alternative') IS NULL,
                    CASE WHEN json_type(t.data, '$.retry_of') IS 'integer'
                               AND json_type(t.data, '$.reply_version.alternative') IS NULL THEN 'retry'
                         WHEN schedule.trigger IS NOT NULL THEN schedule.trigger
                         WHEN EXISTS (SELECT 1 FROM edge_actions AS action
                                      WHERE action.run = edge_runs.id AND action.key LIKE 'webhook:%')
                              THEN 'webhook'
                         WHEN EXISTS (SELECT 1 FROM edge_actions AS action
                                      WHERE action.run = edge_runs.id AND action.key LIKE 'workflow-inbox:%')
                              THEN 'file_change'
                         ELSE 'manual' END,
                    timing.started_at_ms / 1000,
                    timing.finished_at_ms / 1000,
                    CASE WHEN timing.finished_at_ms >= timing.started_at_ms
                         THEN timing.finished_at_ms - timing.started_at_ms END
             FROM turns AS t JOIN tasks ON tasks.id = t.task_id
             LEFT JOIN edge_runs ON edge_runs.turn = t.id
             LEFT JOIN edge_run_times AS timing ON timing.turn_id = t.id
             LEFT JOIN schedule_runs AS schedule ON schedule.turn_id = t.id
             WHERE t.id <= coalesce(?2 - 1, 9223372036854775807)
               AND CASE WHEN json_valid(t.data) THEN t.data ->> '$.workflow_id' = ?1
                 AND (NOT ?3 OR json_type(t.data, '$.status.Failed') IS 'text') END
             ORDER BY t.id DESC LIMIT ?4",
        )?;
        let mut rows = query.query(params![id, filter.before, filter.failures_only, (PAGE + 1) as i64])?;
        let mut runs = Vec::new();
        while let Some(row) = rows.next()? {
            runs.push(WorkflowRun {
                turn: row.get(0)?,
                #[cfg(feature = "desktop")]
                task: row.get(1)?,
                title: row.get(2)?,
                model: row.get(3)?,
                status: serde_json::from_str(&row.get::<_, String>(4)?)
                    .context("无法读取工作流运行状态")?,
                retry: row.get(5)?,
                trigger: row.get(6)?,
                started_at: row.get(7)?,
                completed_at: row.get(8)?,
                duration_ms: row.get::<_, Option<i64>>(9)?.and_then(|ms| u64::try_from(ms).ok()),
            });
        }
        let next_before = (runs.len() > PAGE).then(|| runs[PAGE - 1].turn);
        runs.truncate(PAGE);
        Ok(WorkflowRuns { runs, next_before })
    }

    pub(crate) fn edge_turn_outline(&self, task: i64, before: Option<i64>, text: &str, limit: i64) -> Result<Vec<(String, String)>> {
        // ponytail: a scoped scan of saved prompts, on demand. Index prompts if long threads make search slow.
        let mut query = self.0.prepare_cached(
            "WITH prompts AS (
                SELECT turns.id, edge_runs.id AS run, json_extract(turns.data, '$.prompt') AS prompt
                FROM turns JOIN edge_runs ON edge_runs.turn = turns.id
                WHERE turns.task_id = ?1 AND (?2 IS NULL OR turns.id < ?2)
            ), matches AS (
                SELECT *, instr(lower(prompt), lower(?3)) AS hit FROM prompts
            )
            SELECT run, CASE WHEN hit > 49 THEN '…' ELSE '' END || substr(prompt, max(1, hit - 48), 220)
            FROM matches WHERE hit > 0 ORDER BY id DESC LIMIT ?4",
        )?;
        Ok(query.query_map(params![task, before, text, limit], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn edge_branch(
        &mut self,
        source: &EdgeRun,
        key: &[u8],
        allow_new: bool,
    ) -> Result<Option<String>> {
        let tx = self.0.transaction()?;
        let existing: Option<(i64, String)> = tx
            .query_row(
                "SELECT b.source_turn, t.id FROM edge_task_branches b
             JOIN edge_tasks t ON t.task = b.task WHERE b.request_key = ?1",
                [key],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        if let Some((turn, id)) = existing {
            return Ok((turn == source.record.id).then_some(id));
        }
        if !allow_new {
            return Ok(None);
        }
        let (task, selected, through) = Self::copy_task_before(&tx, source.task, source.record.id)?;
        tx.execute(
            "INSERT INTO edge_task_branches(task, source_turn, through_turn, attachment_count, request_key)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![task, source.record.id, through, i64::try_from(selected.turn.attachments.len())?, key],
        )?;
        let id = tx.query_row("SELECT id FROM edge_tasks WHERE task = ?1", [task], |row| {
            row.get(0)
        })?;
        tx.commit()?;
        Ok(Some(id))
    }

    pub(crate) fn pending_branch_source(&self, task: i64) -> Result<Option<Record>> {
        let turn: Option<(i64, i64)> = self.0.query_row(
            "SELECT source_turn, attachment_count FROM edge_task_branches b WHERE task = ?1 AND NOT EXISTS
             (SELECT 1 FROM turns t WHERE t.task_id = b.task AND t.id > b.through_turn)",
            [task],
            |row| Ok((row.get(0)?, row.get(1)?)),
        ).optional()?;
        turn.map(|(id, count)| {
            let mut record = self.turn(id)?;
            let count = usize::try_from(count)?;
            // Capture can append files on resume. Existing payload indexes are immutable.
            ensure!(record.turn.attachments.len() >= count, "分支缺少原附件");
            record.turn.attachments.truncate(count);
            Ok(record)
        })
        .transpose()
    }

    pub(crate) fn notification_cursor(
        &self,
        cursor: &str,
        include_waiting: bool,
        include_failed: bool,
    ) -> Result<Option<i64>> {
        let (run_id, question_id) = match cursor.split_once('.') {
            Some((id, "failed")) if include_failed => (id, FAILED_NOTIFICATION_ID),
            Some((id, question)) if include_waiting => {
                let Ok(question) = question.parse::<i64>() else {
                    return Ok(None);
                };
                if !(1..FAILED_NOTIFICATION_ID).contains(&question) {
                    return Ok(None);
                }
                (id, question)
            }
            Some(_) => return Ok(None),
            None => (cursor, 0),
        };
        Ok(self.0.query_row(
            "SELECT n.id FROM run_notifications AS n JOIN edge_runs ON edge_runs.turn = n.turn_id
             WHERE edge_runs.id = ?1 AND n.question_id = ?2",
            params![run_id, question_id],
            |row| row.get(0),
        ).optional()?)
    }

    pub(crate) fn edge_notifications(
        &self,
        cursor: Option<i64>,
        limit: i64,
        include_waiting: bool,
        include_failed: bool,
        newest_first: bool,
        pending_only: bool,
    ) -> Result<Vec<EdgeNotification>> {
        let (cursor, relation, order) = match (newest_first, cursor) {
            (false, cursor) => (cursor.unwrap_or_default(), ">", "ASC"),
            (true, Some(before)) => (before, "<", "DESC"),
            (true, None) => (i64::MAX, "<=", "DESC"),
        };
        let mut query = self.0.prepare_cached(&format!(
            "SELECT n.id, edge_runs.id, edge_tasks.id, tasks.title, n.created_at, n.question_id
             FROM run_notifications AS n JOIN turns ON turns.id = n.turn_id
             JOIN edge_runs ON edge_runs.turn = n.turn_id
             JOIN tasks ON tasks.id = turns.task_id JOIN edge_tasks ON edge_tasks.task = tasks.id
             WHERE n.id {relation} ?1 AND (?3 OR n.question_id IN (0, ?5))
               AND (?4 OR n.question_id != ?5)
               AND CASE WHEN ?6 AND n.question_id NOT IN (0, ?5)
                   THEN ({CURRENT_NOTIFICATION_QUESTION}) ELSE NOT ?6 END
             ORDER BY n.id {order} LIMIT ?2",
        ))?;
        Ok(query
            .query_map(
                params![
                    cursor,
                    limit,
                    include_waiting,
                    include_failed,
                    FAILED_NOTIFICATION_ID,
                    pending_only,
                ],
                |row| {
                    let created_at = row.get(4)?;
                    let question_id = row.get(5)?;
                    Ok(EdgeNotification {
                        sequence: row.get(0)?,
                        run_id: row.get(1)?,
                        task_id: row.get(2)?,
                        title: row.get(3)?,
                        kind: match question_id {
                            0 => NotificationKind::Completed {
                                completed_at: created_at,
                            },
                            FAILED_NOTIFICATION_ID => NotificationKind::Failed {
                                failed_at: created_at,
                            },
                            _ => NotificationKind::Waiting {
                                question_id,
                                created_at,
                            },
                        },
                    })
                },
            )?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn edge_replay(&self, key: &str) -> Result<Option<(Vec<u8>, Option<String>)>> {
        Ok(self
            .0
            .query_row(
                "SELECT digest, run FROM edge_actions WHERE key = ?",
                [key],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?)
    }

    pub(crate) fn edge_inbox_seen(&self, key: &str, previous_key: &str) -> Result<bool> {
        if self.edge_replay(key)?.is_some() {
            return Ok(true);
        }
        if self.edge_replay(previous_key)?.is_none() {
            return Ok(false);
        }
        // ponytail: index old imports as they are seen again. Old keys contain no reversible directory identity.
        self.0.execute(
            "INSERT INTO edge_actions(key, digest, run, accepted_at)
             SELECT ?1, digest, run, accepted_at FROM edge_actions WHERE key = ?2
             ON CONFLICT(key) DO NOTHING",
            params![key, previous_key],
        )?;
        Ok(true)
    }

    pub(crate) fn edge_webhook_page(
        &self,
        trigger: &str,
        before: Option<i64>,
        failures_only: bool,
    ) -> Result<AutomationPage> {
        self.edge_automation_page(&format!("webhook:{trigger}"), before, failures_only)
    }

    pub(crate) fn edge_automation_page(
        &self,
        scope: &str,
        before: Option<i64>,
        failures_only: bool,
    ) -> Result<AutomationPage> {
        const PAGE: usize = 20;
        if !self
            .0
            .prepare_cached(
                "SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'edge_actions'",
            )?
            .exists([])?
        {
            return Ok(AutomationPage::default());
        }
        // ponytail: page before following retries for the default view. The optional
        // failure filter walks the trigger's older history before applying the limit.
        // Track the root event on each retry if large filtered histories become slow.
        let mut query = self.0.prepare_cached(
            "WITH RECURSIVE events(turn, run_id, accepted_at, sample) AS (
                SELECT r.turn, r.id, a.accepted_at, substr(a.key, length(?1) + 1, 7) = 'sample:'
                FROM edge_actions AS a JOIN edge_runs AS r ON r.id = a.run
                WHERE a.key >= ?1 AND a.key < ?2 AND (?3 IS NULL OR r.turn < ?3)
                ORDER BY r.turn DESC LIMIT CASE WHEN ?5 THEN -1 ELSE ?4 END
             ), attempts(event_turn, turn_id, task_id) AS (
                SELECT e.turn, e.turn, t.task_id FROM events AS e JOIN turns AS t ON t.id = e.turn
                UNION ALL
                SELECT parent.event_turn, child.id, child.task_id
                FROM attempts AS parent JOIN turns AS child
                    ON child.task_id = parent.task_id AND child.id > parent.turn_id
                WHERE json_type(child.data, '$.retry_of') IS 'integer'
                  AND json_extract(child.data, '$.retry_of') = parent.turn_id
                  AND json_type(child.data, '$.reply_version.alternative') IS NULL
             ), newest(event_turn, turn_id) AS (
                SELECT event_turn, max(turn_id) FROM attempts
                WHERE turn_id > event_turn GROUP BY event_turn
             )
             SELECT e.turn, e.run_id, et.id, e.accepted_at, json_quote(json_extract(t.data, '$.status')),
                    t.task_id, task.title, retry.id, retry_run.id,
                    json_quote(json_extract(retry.data, '$.status')), json_extract(t.data, '$.attachments[0]'),
                    e.sample
             FROM events AS e JOIN turns AS t ON t.id = e.turn JOIN edge_tasks et ON et.task = t.task_id
             JOIN tasks task ON task.id = t.task_id
             LEFT JOIN newest AS n ON n.event_turn = e.turn
             LEFT JOIN turns AS retry ON retry.id = n.turn_id
             LEFT JOIN edge_runs AS retry_run ON retry_run.turn = retry.id
             WHERE NOT ?5 OR json_type(COALESCE(retry.data, t.data), '$.status.Failed') IS 'text'
             ORDER BY e.turn DESC LIMIT ?4",
        )?;
        let bounds = (format!("{scope}:"), format!("{scope};"));
        let mut rows = query.query(params![
            bounds.0,
            bounds.1,
            before,
            PAGE as i64 + 1,
            failures_only,
        ])?;
        let mut runs = Vec::new();
        while let Some(row) = rows.next()? {
            let status = |column: usize| -> Result<crate::run::RunStatus> {
                serde_json::from_str(&row.get::<_, String>(column)?)
                    .context("无法读取自动化运行状态")
            };
            let latest_retry = if let Some(turn) = row.get(7)? {
                Some(AutomationRetry { turn, run_id: row.get(8)?, status: status(9)? })
            } else {
                None
            };
            runs.push(AutomationRun {
                turn: row.get(0)?,
                #[cfg(feature = "desktop")]
                task: row.get(5)?,
                #[cfg(feature = "desktop")]
                title: row.get(6)?,
                run_id: row.get(1)?,
                task_id: row.get(2)?,
                accepted_at: row.get(3)?,
                sample: row.get(11)?,
                attachment_name: row.get(10)?,
                status: status(4)?,
                latest_retry,
            });
        }
        let next_before = (runs.len() > PAGE).then(|| runs[PAGE - 1].turn);
        runs.truncate(PAGE);
        Ok(AutomationPage {
            runs,
            next_before,
            #[cfg(feature = "desktop")]
            scope: scope.into(),
        })
    }

    #[cfg(feature = "desktop")]
    pub(crate) fn require_failed_automation_attempt(
        &self,
        scope: &str,
        original: i64,
        expected: i64,
    ) -> Result<()> {
        // ponytail: reuse the bounded history query and just check the first row.
        let before = original.checked_add(1);
        let page = self.edge_automation_page(scope, before, false)?;
        ensure!(
            page.runs.first().is_some_and(|run| run.turn == original && run.failed_attempt() == Some(expected)),
            "自动化运行已更新，请打开最新记录"
        );
        Ok(())
    }

    pub fn begin_edge(
        &mut self,
        task: Option<i64>,
        turn: Turn,
        attachments: &[Attachment],
        key: &str,
        digest: &[u8],
    ) -> Result<EdgeRun> {
        let tx = self.0.transaction()?;
        let (task, record) = Self::insert_turn(&tx, task, turn, attachments)?;
        let run = remember_run(&tx, task, record, key, digest)?;
        tx.commit()?;
        Ok(run)
    }

    pub(crate) fn enqueue_edge(
        &mut self,
        task: Option<i64>,
        turn: Turn,
        attachments: &[Attachment],
        key: &str,
        digest: &[u8],
        device: Option<&str>,
    ) -> Result<EdgeRun> {
        let tx = self.0.transaction()?;
        let (task, record) = Self::insert_turn(&tx, task, turn, attachments)?;
        tx.execute(
            "INSERT INTO edge_run_queue(turn, device) VALUES (?1, ?2)",
            params![record.id, device],
        )?;
        let run = remember_run(&tx, task, record, key, digest)?;
        tx.commit()?;
        Ok(run)
    }

    pub(crate) fn edge_queue_len(&self) -> Result<usize> {
        let count: i64 = self
            .0
            .query_row("SELECT count(*) FROM edge_run_queue", [], |row| row.get(0))?;
        Ok(usize::try_from(count)?)
    }

    pub(crate) fn edge_queue_position(&self, turn: i64) -> Result<Option<i64>> {
        let mut query = self.0.prepare_cached(
            "SELECT (SELECT count(*) FROM edge_run_queue WHERE turn <= ?1)
             FROM edge_run_queue WHERE turn = ?1",
        )?;
        Ok(query.query_row([turn], |row| row.get(0)).optional()?)
    }

    #[cfg(feature = "desktop")]
    pub(crate) fn task_queue_positions(&self, task: i64) -> Result<Vec<(i64, i64)>> {
        // ponytail: the plugin allows at most 64 waiting runs, ranked in submission order.
        let mut query = self.0.prepare_cached(
            "SELECT q.turn, q.position FROM (
                SELECT turn, row_number() OVER (ORDER BY turn) AS position FROM edge_run_queue
             ) AS q JOIN turns t ON t.id = q.turn WHERE t.task_id = ?1",
        )?;
        Ok(query
            .query_map([task], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub(super) fn stop_restored_queue(path: &Path) -> Result<()> {
        let mut db = rusqlite::Connection::open(path)?;
        let tx = db.transaction()?;
        if tx
            .prepare(
                "SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'edge_run_queue'",
            )?
            .exists([])?
        {
            // A queued run in the backup may have already executed after the snapshot.
            tx.execute_batch(
                "UPDATE turns SET data = json_remove(json_set(data, '$.status', 'Stopped'), '$.checkpoint')
                 WHERE id IN (SELECT turn FROM edge_run_queue) AND json_extract(data, '$.status') = 'Queued';
                 DELETE FROM edge_run_queue;",
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub(crate) fn next_queued_edge(&self) -> Result<Option<(String, Option<String>)>> {
        Ok(self
            .0
            .query_row(
                "SELECT r.id, q.device FROM edge_run_queue q JOIN edge_runs r ON r.turn = q.turn
             ORDER BY q.turn LIMIT 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?)
    }

    pub(crate) fn take_queued_edge(
        &mut self,
        record: &Record,
        notifications: Option<crate::plugins::notifications::Policy>,
    ) -> Result<bool> {
        let tx = self.0.transaction()?;
        ensure!(
            tx.execute("DELETE FROM edge_run_queue WHERE turn = ?1", [record.id])? == 1,
            "任务已离开队列"
        );
        Self::write_turn(&tx, record)?;
        let notified = Self::job_notification(&record.turn, notifications)?
            .map(|id| Self::insert_notification(&tx, record.id, id))
            .transpose()?
            .unwrap_or(false);
        tx.commit()?;
        Ok(notified)
    }

    pub(crate) fn create_edge_library(
        &mut self,
        instruction: &str,
        attachments: &[Attachment],
        key: &str,
        digest: &[u8],
    ) -> Result<EdgeRun> {
        let tx = self.0.transaction()?;
        let (task, record) = Self::insert_library(&tx, instruction, attachments)?;
        let run = remember_run(&tx, task, record, key, digest)?;
        tx.commit()?;
        Ok(run)
    }

    pub(crate) fn begin_edge_schedule(
        &mut self,
        plan: i64,
        now: i64,
        turn: Turn,
        attachments: &[Attachment],
        key: &str,
        digest: &[u8],
    ) -> Result<EdgeRun> {
        let tx = self.0.transaction()?;
        let (task, record) = Self::insert_manual_schedule(&tx, plan, now, turn, attachments)?;
        let run = remember_run(&tx, task, record, key, digest)?;
        tx.commit()?;
        Ok(run)
    }

    pub fn accept_edge_action(
        &mut self,
        key: &str,
        digest: &[u8],
        id: &str,
        changed: Option<&Record>,
    ) -> Result<()> {
        let tx = self.0.transaction()?;
        if let Some(record) = changed {
            tx.execute("DELETE FROM edge_run_queue WHERE turn = ?1", [record.id])?;
            Self::write_turn(&tx, record)?;
            Self::invalidate_edge_execution(&tx, id)?;
        }
        remember(&tx, key, digest, id)?;
        tx.commit()?;
        Ok(())
    }

    pub(crate) fn select_edge_reply(&mut self, original: &Record, id: &str, key: &str, digest: &[u8]) -> Result<()> {
        let tx = self.0.transaction()?;
        Self::write_turn(&tx, original)?;
        remember(&tx, key, digest, id)?;
        tx.commit()?;
        Ok(())
    }
}

fn edge_task_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<EdgeTask> {
    Ok(EdgeTask {
        row: row.get(0)?,
        id: row.get(1)?,
        title: row.get(2)?,
        in_library: row.get(3)?,
        pinned: row.get(4)?,
        archived: row.get(5)?,
        matched_run_id: None,
    })
}

fn remember_run(
    tx: &Transaction<'_>,
    task: i64,
    record: Record,
    key: &str,
    digest: &[u8],
) -> Result<EdgeRun> {
    let id: String = tx.query_row(
        "SELECT id FROM edge_runs WHERE turn = ?1",
        [record.id],
        |row| row.get(0),
    )?;
    let task_id = tx.query_row("SELECT id FROM edge_tasks WHERE task = ?1", [task], |row| {
        row.get(0)
    })?;
    remember(tx, key, digest, &id)?;
    let revision = tx.query_row(
        "SELECT seq FROM edge_sync_changes WHERE kind = 'run' AND id = ?1",
        [&id],
        |row| row.get(0),
    )?;
    Ok(EdgeRun {
        task,
        task_id,
        id,
        revision,
        record,
    })
}

pub(super) fn remember(tx: &Transaction<'_>, key: &str, digest: &[u8], id: &str) -> Result<()> {
    tx.execute(
        "INSERT INTO edge_actions(key, digest, run, accepted_at)
         VALUES (?1, ?2, ?3, CASE WHEN substr(?1, 1, 8) = 'webhook:'
             OR substr(?1, 1, 15) = 'workflow-inbox:' THEN unixepoch() END)",
        params![key, digest, id],
    )?;
    Ok(())
}

type EdgeRow = (i64, String, String, i64, String, i64);

fn edge_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<EdgeRow> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
    ))
}

fn parse_edge_row((task, task_id, id, row, data, revision): EdgeRow) -> Result<EdgeRun> {
    let turn = serde_json::from_str(&data).with_context(|| format!("读取记录 {row} 失败"))?;
    Ok(EdgeRun {
        task,
        task_id,
        id,
        revision,
        record: Record { id: row, turn },
    })
}
