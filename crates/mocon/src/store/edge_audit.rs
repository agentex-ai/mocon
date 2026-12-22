use super::{History, Result, Transaction, params};
use serde::{Deserialize, Serialize};

const PAGE: usize = 20;
const RETAIN: i64 = 1000;

#[derive(Clone, Copy, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum EdgeAuditAction {
    Paired,
    Revoked,
    ConfigReloaded,
}

impl EdgeAuditAction {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Paired => "paired",
            Self::Revoked => "revoked",
            Self::ConfigReloaded => "config_reloaded",
        }
    }
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EdgeAuditQuery {
    pub before: Option<i64>,
    pub action: Option<EdgeAuditAction>,
    pub from: Option<i64>,
    pub until: Option<i64>,
}

impl EdgeAuditQuery {
    pub(crate) fn validate(&self) -> std::result::Result<(), &'static str> {
        if self.before.is_some_and(|before| before <= 0) {
            return Err("无效的授权历史游标");
        }
        if self
            .from
            .zip(self.until)
            .is_some_and(|(from, until)| from >= until)
        {
            return Err("结束时间须晚于开始时间");
        }
        Ok(())
    }
}

#[derive(Serialize)]
pub(crate) struct EdgeAuditEvent {
    pub id: i64,
    pub created_at: i64,
    pub action: String,
    pub device_id: Option<String>,
    pub device_name: Option<String>,
}

#[derive(Default, Serialize)]
pub(crate) struct EdgeAuditPage {
    pub events: Vec<EdgeAuditEvent>,
    pub next_before: Option<i64>,
}

pub(super) fn prepare(tx: &Transaction<'_>) -> Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS edge_audit (
            id INTEGER PRIMARY KEY,
            created_at INTEGER NOT NULL DEFAULT (unixepoch()),
            action TEXT NOT NULL,
            device_id TEXT,
            device_name TEXT
        );",
    )?;
    Ok(())
}

impl History {
    pub(crate) fn record_edge_audit(
        &mut self,
        action: EdgeAuditAction,
        device: Option<(&str, &str)>,
    ) -> Result<()> {
        let tx = self.0.transaction()?;
        let (id, name) = device.unzip();
        tx.execute(
            "INSERT INTO edge_audit(action, device_id, device_name) VALUES (?1, ?2, ?3)",
            params![action.name(), id, name],
        )?;
        // ponytail: keep the latest 1,000 events and prune on these infrequent writes.
        tx.execute(
            "DELETE FROM edge_audit WHERE id <= (
                SELECT id FROM edge_audit ORDER BY id DESC LIMIT 1 OFFSET ?1
            )",
            [RETAIN],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub(crate) fn edge_audit(&self, filter: EdgeAuditQuery) -> Result<EdgeAuditPage> {
        if !self
            .0
            .prepare("SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'edge_audit'")?
            .exists([])?
        {
            return Ok(EdgeAuditPage::default());
        }
        let mut query = self.0.prepare(
            "SELECT id, created_at, action, device_id, device_name FROM edge_audit
             WHERE (?1 IS NULL OR id < ?1) AND (?2 IS NULL OR action = ?2)
                 AND (?3 IS NULL OR created_at >= ?3) AND (?4 IS NULL OR created_at < ?4)
             ORDER BY id DESC LIMIT ?5",
        )?;
        let mut events = query
            .query_map(
                params![
                    filter.before,
                    filter.action.map(EdgeAuditAction::name),
                    filter.from,
                    filter.until,
                    PAGE as i64 + 1
                ],
                |row| {
                    Ok(EdgeAuditEvent {
                        id: row.get(0)?,
                        created_at: row.get(1)?,
                        action: row.get(2)?,
                        device_id: row.get(3)?,
                        device_name: row.get(4)?,
                    })
                },
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let next_before = if events.len() > PAGE {
            events.truncate(PAGE);
            events.last().map(|event| event.id)
        } else {
            None
        };
        Ok(EdgeAuditPage {
            events,
            next_before,
        })
    }
}
