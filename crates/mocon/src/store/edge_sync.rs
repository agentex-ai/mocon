use super::{Connection, History, Result, Transaction, params};
use serde::Serialize;
use std::path::Path;

#[derive(Serialize)]
pub(crate) struct Change {
    seq: i64,
    task_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    run_id: Option<String>,
    deleted: bool,
}

#[derive(Serialize)]
pub(crate) struct Changes {
    generation: String,
    next_after_seq: i64,
    has_more: bool,
    reset_required: bool,
    changes: Vec<Change>,
}

#[derive(Serialize)]
pub(crate) struct SyncCursor {
    generation: String,
    next_after_seq: i64,
}

fn current_cursor(db: &Connection) -> Result<SyncCursor> {
    Ok(db.query_row(
        "SELECT generation, (SELECT coalesce(max(seq), 0) FROM edge_sync_changes)
         FROM edge_sync_state WHERE singleton = 1",
        [],
        |row| {
            Ok(SyncCursor {
                generation: row.get(0)?,
                next_after_seq: row.get(1)?,
            })
        },
    )?)
}

impl Changes {
    pub(crate) fn reset_required(&self) -> bool {
        self.reset_required
    }
}

pub(super) fn prepare(tx: &Transaction<'_>) -> Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS edge_sync_state (
            singleton INTEGER PRIMARY KEY CHECK(singleton = 1),
            generation TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS edge_sync_changes (
            seq INTEGER PRIMARY KEY AUTOINCREMENT,
            kind TEXT NOT NULL CHECK(kind IN ('task', 'run')),
            id TEXT NOT NULL,
            task_id TEXT NOT NULL,
            deleted INTEGER NOT NULL DEFAULT 0,
            UNIQUE(kind, id)
        );",
    )?;
    if tx.execute(
        "INSERT OR IGNORE INTO edge_sync_state VALUES (1, lower(hex(randomblob(16))))",
        [],
    )? == 1
    {
        tx.execute_batch(
            "INSERT INTO edge_sync_changes(kind, id, task_id)
            SELECT 'task', id, id FROM edge_tasks ORDER BY task;
            INSERT INTO edge_sync_changes(kind, id, task_id)
            SELECT 'run', edge_runs.id, edge_tasks.id FROM edge_runs
            JOIN turns ON turns.id = edge_runs.turn
            JOIN edge_tasks ON edge_tasks.task = turns.task_id ORDER BY edge_runs.turn;",
        )?;
    }
    // ponytail: keep the last invalidation per entity, including tombstones.
    // Add acknowledged retention only if deleted records dominate the table.
    tx.execute_batch(
        "CREATE TRIGGER IF NOT EXISTS edge_sync_task_insert AFTER INSERT ON edge_tasks BEGIN
            INSERT OR REPLACE INTO edge_sync_changes(kind, id, task_id)
            VALUES ('task', new.id, new.id);
        END;
        CREATE TRIGGER IF NOT EXISTS edge_sync_task_delete AFTER DELETE ON edge_tasks BEGIN
            INSERT OR REPLACE INTO edge_sync_changes(kind, id, task_id, deleted)
            VALUES ('task', old.id, old.id, 1);
        END;
        CREATE TRIGGER IF NOT EXISTS edge_sync_task_title AFTER UPDATE OF title ON tasks
        WHEN new.title IS NOT old.title BEGIN
            INSERT OR REPLACE INTO edge_sync_changes(kind, id, task_id)
            SELECT 'task', id, id FROM edge_tasks WHERE task = new.id;
        END;
        CREATE TRIGGER IF NOT EXISTS edge_sync_run_insert AFTER INSERT ON edge_runs BEGIN
            INSERT OR REPLACE INTO edge_sync_changes(kind, id, task_id)
            SELECT 'run', new.id, edge_tasks.id FROM turns
            JOIN edge_tasks ON edge_tasks.task = turns.task_id WHERE turns.id = new.turn;
        END;
        CREATE TRIGGER IF NOT EXISTS edge_sync_run_update AFTER UPDATE OF data ON turns
        WHEN new.data IS NOT old.data BEGIN
            INSERT OR REPLACE INTO edge_sync_changes(kind, id, task_id)
            SELECT 'run', edge_runs.id, edge_tasks.id FROM edge_runs
            JOIN edge_tasks ON edge_tasks.task = new.task_id WHERE edge_runs.turn = new.id;
        END;
        CREATE TRIGGER IF NOT EXISTS edge_sync_run_delete AFTER DELETE ON edge_runs BEGIN
            INSERT OR REPLACE INTO edge_sync_changes(kind, id, task_id, deleted)
            SELECT 'run', old.id, task_id, 1 FROM edge_sync_changes
            WHERE kind = 'run' AND id = old.id;
        END;",
    )?;
    for table in ["pinned_tasks", "archived_tasks", "library_tasks"] {
        for (event, row) in [("INSERT", "new"), ("DELETE", "old")] {
            tx.execute_batch(&format!(
                "CREATE TRIGGER IF NOT EXISTS edge_sync_{table}_{event} AFTER {event} ON {table} BEGIN
                    INSERT OR REPLACE INTO edge_sync_changes(kind, id, task_id)
                    SELECT 'task', id, id FROM edge_tasks WHERE task = {row}.task_id;
                END;"
            ))?;
        }
    }
    Ok(())
}

impl History {
    pub(crate) fn edge_sync_cursor(&self) -> Result<SyncCursor> {
        current_cursor(&self.0)
    }

    pub(crate) fn edge_changes(
        &self,
        after: i64,
        generation: Option<&str>,
        page_size: usize,
    ) -> Result<Changes> {
        let tx = self.0.unchecked_transaction()?;
        let SyncCursor {
            generation: current,
            next_after_seq: high,
        } = current_cursor(&tx)?;
        let reset = after > high || generation.is_some_and(|value| value != current);
        let mut changes = Vec::new();
        if !reset {
            let limit = i64::try_from(page_size.saturating_add(1))?;
            let mut query = tx.prepare(
                "SELECT seq, task_id, CASE kind WHEN 'run' THEN id END, deleted
                 FROM edge_sync_changes WHERE seq > ?1 ORDER BY seq LIMIT ?2",
            )?;
            changes = query
                .query_map(params![after, limit], |row| {
                    Ok(Change {
                        seq: row.get(0)?,
                        task_id: row.get(1)?,
                        run_id: row.get(2)?,
                        deleted: row.get(3)?,
                    })
                })?
                .collect::<rusqlite::Result<_>>()?;
        }
        let has_more = changes.len() > page_size;
        changes.truncate(page_size);
        let next = changes.last().map_or(after, |change| change.seq);
        Ok(Changes {
            generation: current,
            next_after_seq: if reset { 0 } else { next },
            has_more,
            reset_required: reset,
            changes,
        })
    }

    pub(super) fn reset_restored_edge_sync(path: &Path) -> Result<()> {
        let db = Connection::open(path)?;
        if db
            .prepare("SELECT 1 FROM sqlite_schema WHERE name = 'edge_sync_state'")?
            .exists([])?
        {
            db.execute(
                "UPDATE edge_sync_state SET generation = lower(hex(randomblob(16)))",
                [],
            )?;
        }
        Ok(())
    }
}
