use super::{EdgeRun, History, OptionalExtension, Record, Result, RunStatus, Transaction, params};
use std::time::Instant;

#[derive(Clone)]
pub(crate) struct Assignment {
    pub run_id: String,
    pub device_id: String,
    pub instance: String,
    pub epoch: i64,
}

pub(crate) struct Receipt {
    pub sequence: i64,
    pub digest: Option<Vec<u8>>,
    pub reply_len: usize,
    pub finished: bool,
}

pub(super) fn prepare(tx: &Transaction<'_>) -> Result<()> {
    // An explicit UPSERT keeps the next sequence even during a foreign-key cascade.
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS edge_execution (
            singleton INTEGER PRIMARY KEY CHECK(singleton = 1),
            epoch INTEGER NOT NULL DEFAULT 0,
            run_id TEXT REFERENCES edge_runs(id) ON DELETE SET NULL,
            device_id TEXT REFERENCES edge_devices(id) ON DELETE SET NULL,
            instance TEXT,
            sequence INTEGER NOT NULL DEFAULT 0,
            digest BLOB,
            reply_len INTEGER NOT NULL DEFAULT 0,
            finished INTEGER NOT NULL DEFAULT 0
        );
        INSERT OR IGNORE INTO edge_execution(singleton) VALUES (1);
        DROP TRIGGER IF EXISTS edge_execution_sync;
        CREATE TRIGGER IF NOT EXISTS edge_execution_assignment_sync
        AFTER UPDATE OF run_id, device_id ON edge_execution
        WHEN old.run_id IS NOT NULL AND (new.run_id IS NOT old.run_id OR new.device_id IS NOT old.device_id)
        BEGIN
            INSERT INTO edge_sync_changes(kind, id, task_id)
            SELECT 'run', id, task_id FROM edge_sync_changes
            WHERE kind = 'run' AND id = old.run_id AND deleted = 0
            ON CONFLICT(kind, id) DO UPDATE SET seq = excluded.seq;
        END;",
    )?;
    Ok(())
}

impl History {
    pub(crate) fn reset_edge_execution(&self) -> Result<()> {
        self.0.execute(
            "UPDATE edge_execution SET run_id = NULL, device_id = NULL, instance = NULL
             WHERE singleton = 1 AND run_id IS NOT NULL",
            [],
        )?;
        Ok(())
    }

    pub(super) fn invalidate_edge_execution(tx: &Transaction<'_>, id: &str) -> Result<()> {
        tx.execute(
            "UPDATE edge_execution SET run_id = NULL, device_id = NULL, instance = NULL
             WHERE singleton = 1 AND run_id = ?1",
            [id],
        )?;
        Ok(())
    }

    pub(crate) fn handoff_edge(
        &mut self,
        run: &EdgeRun,
        target: Option<(&str, &str)>,
        key: &str,
        digest: &[u8],
    ) -> Result<Option<i64>> {
        let tx = self.0.transaction()?;
        let revision = tx
            .query_row(
                "SELECT seq FROM edge_sync_changes WHERE kind = 'run' AND id = ?1 AND deleted = 0",
                [&run.id],
                |row| row.get::<_, i64>(0),
            )
            .optional()?;
        if revision != Some(run.revision) {
            return Ok(None);
        }
        Self::write_turn(&tx, &run.record)?;
        let (id, device, instance) = match target {
            Some((device, instance)) => (Some(run.id.as_str()), Some(device), Some(instance)),
            None => (None, None, None),
        };
        let epoch = tx.query_row(
            "UPDATE edge_execution SET epoch = epoch + 1, run_id = ?1, device_id = ?2, instance = ?3,
                sequence = 0, digest = NULL, reply_len = 0, finished = 0
             WHERE singleton = 1 RETURNING epoch",
            params![id, device, instance],
            |row| row.get(0),
        )?;
        super::edge::remember(&tx, key, digest, &run.id)?;
        tx.commit()?;
        Ok(Some(epoch))
    }

    pub(crate) fn edge_receipt(&self, lease: &Assignment) -> Result<Option<Receipt>> {
        Ok(self.0.query_row(
            "SELECT sequence, digest, reply_len, finished FROM edge_execution WHERE singleton = 1
             AND run_id = ?1 AND device_id = ?2 AND instance = ?3 AND epoch = ?4",
            params![lease.run_id, lease.device_id, lease.instance, lease.epoch],
            |row| Ok(Receipt {
                sequence: row.get(0)?,
                digest: row.get(1)?,
                reply_len: row.get::<_, u32>(2)? as usize,
                finished: row.get(3)?,
            }),
        ).optional()?)
    }

    pub(crate) fn save_edge_checkpoint(
        &mut self,
        lease: &Assignment,
        sequence: i64,
        digest: &[u8],
        record: &Record,
        notifications: Option<crate::plugins::notifications::Policy>,
        deadline: Instant,
    ) -> Result<Option<bool>> {
        let tx = self.0.transaction()?;
        let changed = tx.execute(
            "UPDATE edge_execution SET sequence = ?5, digest = ?6, reply_len = ?7, finished = ?8
             WHERE singleton = 1 AND run_id = ?1 AND device_id = ?2 AND instance = ?3 AND epoch = ?4
               AND sequence = ?5 - 1 AND finished = 0",
            params![
                lease.run_id,
                lease.device_id,
                lease.instance,
                lease.epoch,
                sequence,
                digest,
                i64::try_from(record.turn.committed_reply_len())?,
                !matches!(record.turn.status, RunStatus::Running)
            ],
        )?;
        if changed == 0 {
            return Ok(None);
        }
        Self::write_turn(&tx, record)?;
        super::edge_photos::save_tool_request(&tx, record)?;
        let notice = Self::job_notification(&record.turn, notifications)?;
        let notified = notice
            .map(|id| Self::insert_notification(&tx, record.id, id))
            .transpose()?;
        if Instant::now() >= deadline {
            return Ok(None);
        }
        tx.commit()?;
        Ok(Some(notified.unwrap_or(false)))
    }
}
