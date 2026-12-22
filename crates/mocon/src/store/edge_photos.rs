use super::{History, OptionalExtension, Record, Result, Transaction, edge, params};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CaptureKind {
    #[default]
    Photo,
    Recording,
}

impl CaptureKind {
    pub(crate) fn is_photo(&self) -> bool {
        *self == Self::Photo
    }

    fn name(self) -> &'static str {
        match self {
            Self::Photo => "photo",
            Self::Recording => "recording",
        }
    }
}

#[derive(Serialize)]
pub(crate) struct PhotoRequest {
    pub id: String,
    pub run_id: String,
    pub task_id: String,
    pub title: String,
    pub purpose: String,
    pub target: String,
    pub device_name: String,
    pub kind: CaptureKind,
    #[cfg(feature = "desktop")]
    #[serde(skip)]
    pub turn: i64,
}

pub(super) fn prepare(tx: &Transaction<'_>) -> Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS edge_photo_requests (
            id TEXT PRIMARY KEY DEFAULT (lower(hex(randomblob(16)))),
            run TEXT NOT NULL UNIQUE REFERENCES edge_runs(id) ON DELETE CASCADE,
            target TEXT NOT NULL REFERENCES edge_devices(id) ON DELETE CASCADE,
            purpose TEXT NOT NULL,
            expires INTEGER NOT NULL,
            kind TEXT NOT NULL DEFAULT 'photo' CHECK(kind IN ('photo', 'recording'))
        )",
    )?;
    let has_kind: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('edge_photo_requests') WHERE name = 'kind')",
        [],
        |row| row.get(0),
    )?;
    if !has_kind {
        tx.execute_batch("ALTER TABLE edge_photo_requests ADD COLUMN kind TEXT NOT NULL DEFAULT 'photo' CHECK(kind IN ('photo', 'recording'))")?;
    }
    Ok(())
}

const REQUESTS: &str = "SELECT p.id, p.run, edge_tasks.id, tasks.title, p.purpose, p.target, edge_devices.name, turns.id, p.kind
    FROM edge_photo_requests AS p
    JOIN edge_runs ON edge_runs.id = p.run
    JOIN turns ON turns.id = edge_runs.turn
    JOIN tasks ON tasks.id = turns.task_id
    JOIN edge_tasks ON edge_tasks.task = tasks.id
    JOIN edge_devices ON edge_devices.id = p.target
    WHERE p.expires > unixepoch()";

fn request(row: &rusqlite::Row<'_>) -> rusqlite::Result<PhotoRequest> {
    Ok(PhotoRequest {
        id: row.get(0)?,
        run_id: row.get(1)?,
        task_id: row.get(2)?,
        title: row.get(3)?,
        purpose: row.get(4)?,
        target: row.get(5)?,
        device_name: row.get(6)?,
        kind: match row.get::<_, String>(8)?.as_str() {
            "photo" => CaptureKind::Photo,
            "recording" => CaptureKind::Recording,
            _ => return Err(rusqlite::Error::InvalidQuery),
        },
        #[cfg(feature = "desktop")]
        turn: row.get(7)?,
    })
}

pub(super) fn save_tool_request(tx: &Transaction<'_>, record: &Record) -> Result<()> {
    let Some((target, purpose, kind)) = record.turn.pending_capture() else {
        return Ok(());
    };
    tx.execute(
        "DELETE FROM edge_photo_requests WHERE expires <= unixepoch()",
        [],
    )?;
    tx.execute(
        "INSERT INTO edge_photo_requests(run, target, purpose, expires, kind)
         SELECT edge_runs.id, edge_devices.id, ?3, unixepoch() + 900, ?4
         FROM edge_runs CROSS JOIN edge_devices WHERE edge_runs.turn = ?1 AND edge_devices.id = ?2
         ON CONFLICT(run) DO NOTHING",
        params![record.id, target, purpose, kind.name()],
    )?;
    Ok(())
}

impl History {
    pub(crate) fn capture_requests(
        &self,
        target: &str,
        kind: Option<CaptureKind>,
    ) -> Result<Vec<PhotoRequest>> {
        let mut query = self.0.prepare_cached(&format!(
            "{REQUESTS} AND p.target = ?1 AND (?2 IS NULL OR p.kind = ?2) ORDER BY p.expires DESC LIMIT 20"
        ))?;
        Ok(query
            .query_map(params![target, kind.map(CaptureKind::name)], request)?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn photo_request(&self, run: &str) -> Result<Option<PhotoRequest>> {
        Ok(self
            .0
            .prepare_cached(&format!("{REQUESTS} AND p.run = ?"))?
            .query_row([run], request)
            .optional()?)
    }

    #[cfg(feature = "desktop")]
    pub(crate) fn task_photos(&self, task: i64) -> Result<Vec<PhotoRequest>> {
        let mut query = self
            .0
            .prepare_cached(&format!("{REQUESTS} AND tasks.id = ?"))?;
        Ok(query
            .query_map([task], request)?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn begin_photo_request(
        &mut self,
        run: &super::EdgeRun,
        target: &str,
        purpose: &str,
        kind: CaptureKind,
        key: &str,
        digest: &[u8],
    ) -> Result<()> {
        let tx = self.0.transaction()?;
        tx.execute(
            "DELETE FROM edge_photo_requests WHERE expires <= unixepoch()",
            [],
        )?;
        tx.execute(
            "INSERT INTO edge_photo_requests(run, target, purpose, expires, kind) VALUES (?, ?, ?, unixepoch() + 900, ?)",
            params![run.id, target, purpose, kind.name()],
        )?;
        Self::write_turn(&tx, &run.record)?;
        Self::invalidate_edge_execution(&tx, &run.id)?;
        edge::remember(&tx, key, digest, &run.id)?;
        tx.commit()?;
        Ok(())
    }

    pub(crate) fn finish_photo_request(
        &mut self,
        request: &PhotoRequest,
        record: &Record,
        bytes: Option<&[u8]>,
        key: &str,
        digest: &[u8],
    ) -> Result<bool> {
        let tx = self.0.transaction()?;
        if tx.execute(
            "DELETE FROM edge_photo_requests WHERE id = ? AND expires > unixepoch()",
            [&request.id],
        )? == 0
        {
            return Ok(false);
        }
        if let Some(bytes) = bytes {
            let attachment = i64::try_from(record.turn.attachments.len() - 1)?;
            match request.kind {
                CaptureKind::Photo => tx.execute(
                    "INSERT INTO turn_images(turn_id, attachment, data) VALUES (?, ?, ?)",
                    params![record.id, attachment, bytes],
                )?,
                CaptureKind::Recording => tx.execute(
                    "INSERT INTO turn_texts(turn_id, attachment, content) VALUES (?, ?, ?)",
                    params![record.id, attachment, std::str::from_utf8(bytes)?],
                )?,
            };
        }
        Self::write_turn(&tx, record)?;
        edge::remember(&tx, key, digest, &request.run_id)?;
        tx.commit()?;
        Ok(true)
    }
}
