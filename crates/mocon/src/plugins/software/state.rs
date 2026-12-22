use anyhow::{Context, Result, ensure};
use axum::http::StatusCode;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::{path::Path, sync::Mutex, time::Duration};

pub(super) const FILE: &str = "mocon-state.json";
pub(crate) const LIMIT: usize = 64 * 1024;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Snapshot {
    pub revision: i64,
    pub data: Map<String, Value>,
}

impl Snapshot {
    pub(crate) fn update_data(&self) -> Result<String, (StatusCode, &'static str)> {
        if !(0..i64::MAX).contains(&self.revision) {
            return Err((StatusCode::BAD_REQUEST, "版本号无效"));
        }
        let data = serde_json::to_string(&self.data)
            .map_err(|_| (StatusCode::BAD_REQUEST, "共享数据需要有效的 JSON 对象"))?;
        if data.len() > LIMIT {
            return Err((StatusCode::PAYLOAD_TOO_LARGE, "共享数据超过 64 KiB"));
        }
        Ok(data)
    }
}

pub(crate) struct Store(Mutex<Connection>);

impl Store {
    pub(crate) fn for_source(root: &Path, source: &str) -> Result<Option<Self>> {
        let files = super::files(source)?;
        files
            .get(FILE)
            .map(|initial| Self::open(root, &super::project_id(&files), initial))
            .transpose()
    }

    pub(super) fn open(root: &Path, project: &str, initial: &str) -> Result<Self> {
        let initial: Map<String, Value> =
            serde_json::from_str(initial).context("mocon-state.json 需要一个 JSON 对象")?;
        let initial = serde_json::to_string(&initial)?;
        let directory = root.join("web-project-data");
        std::fs::create_dir_all(&directory)?;
        let database = Connection::open(directory.join(format!("{project}.sqlite3")))?;
        database.busy_timeout(Duration::from_secs(2))?;
        database.execute_batch(
            "CREATE TABLE IF NOT EXISTS snapshot (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                revision INTEGER NOT NULL,
                data TEXT NOT NULL
            );",
        )?;
        database.execute(
            "INSERT OR IGNORE INTO snapshot (id, revision, data) VALUES (1, 0, ?1)",
            [&initial],
        )?;
        Ok(Self(Mutex::new(database)))
    }

    pub(crate) fn read(&self) -> Result<Snapshot> {
        let database = self
            .0
            .lock()
            .map_err(|_| anyhow::anyhow!("共享数据不可用"))?;
        let (revision, data): (i64, String) = database.query_row(
            "SELECT revision, data FROM snapshot WHERE id = 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        Ok(Snapshot {
            revision,
            data: serde_json::from_str(&data)?,
        })
    }

    pub(crate) fn update(
        &self,
        mut snapshot: Snapshot,
        data: &str,
    ) -> Result<(StatusCode, Snapshot)> {
        if let Some(revision) = self.write(snapshot.revision, data)? {
            snapshot.revision = revision;
            Ok((StatusCode::OK, snapshot))
        } else {
            Ok((StatusCode::CONFLICT, self.read()?))
        }
    }

    fn write(&self, revision: i64, data: &str) -> Result<Option<i64>> {
        ensure!(revision >= 0, "版本号无效");
        let next = revision.checked_add(1).context("版本号超出范围")?;
        let database = self
            .0
            .lock()
            .map_err(|_| anyhow::anyhow!("共享数据不可用"))?;
        let changed = database.execute(
            "UPDATE snapshot SET revision = ?1, data = ?2 WHERE id = 1 AND revision = ?3",
            rusqlite::params![next, data, revision],
        )?;
        Ok((changed == 1).then_some(next))
    }
}
