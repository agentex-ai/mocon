use super::{Connection, History, OptionalExtension, Result, Transaction, params};
use serde::Serialize;
use std::path::Path;

const MAX_DEVICES: i64 = 32;
const MAX_INVITES: i64 = 16;

#[derive(Serialize)]
pub(crate) struct Device {
    pub id: String,
    pub name: String,
}

pub(super) fn prepare(tx: &Transaction<'_>) -> Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS edge_invites (
            digest BLOB PRIMARY KEY,
            expires_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS edge_devices (
            id TEXT PRIMARY KEY DEFAULT (lower(hex(randomblob(16)))),
            name TEXT NOT NULL,
            digest BLOB NOT NULL UNIQUE
        );
        CREATE TABLE IF NOT EXISTS edge_apns (
            device TEXT PRIMARY KEY REFERENCES edge_devices(id) ON DELETE CASCADE,
            token TEXT NOT NULL UNIQUE
        );
        CREATE TABLE IF NOT EXISTS edge_fcm (
            device TEXT PRIMARY KEY REFERENCES edge_devices(id) ON DELETE CASCADE,
            token TEXT NOT NULL UNIQUE
        );",
    )?;
    Ok(())
}

impl History {
    pub(crate) fn edge_invite(&mut self, digest: &[u8]) -> Result<Option<i64>> {
        let tx = self.0.transaction()?;
        tx.execute(
            "DELETE FROM edge_invites WHERE expires_at <= unixepoch()",
            [],
        )?;
        let expiry = tx
            .query_row(
                "INSERT INTO edge_invites(digest, expires_at)
                 SELECT ?1, unixepoch() + 300 WHERE (SELECT count(*) FROM edge_invites) < ?2
                 RETURNING expires_at",
                params![digest, MAX_INVITES],
                |row| row.get(0),
            )
            .optional()?;
        tx.commit()?;
        Ok(expiry)
    }

    #[cfg(feature = "desktop")]
    pub(crate) fn edge_invite_available(&self, digest: &[u8]) -> Result<bool> {
        Ok(self
            .0
            .prepare_cached(
                "SELECT 1 FROM edge_invites WHERE digest = ?1 AND expires_at > unixepoch()",
            )?
            .exists([digest])?)
    }

    pub(crate) fn edge_pair(
        &mut self,
        invite: &[u8],
        name: &str,
        secret: &[u8],
    ) -> Result<Option<Device>> {
        let tx = self.0.transaction()?;
        let accepted = tx.execute(
            "DELETE FROM edge_invites WHERE digest = ?1 AND expires_at > unixepoch()
             AND (SELECT count(*) FROM edge_devices) < ?2",
            params![invite, MAX_DEVICES],
        )?;
        if accepted == 0 {
            return Ok(None);
        }
        let id = tx.query_row(
            "INSERT INTO edge_devices(name, digest) VALUES (?1, ?2) RETURNING id",
            params![name, secret],
            |row| row.get(0),
        )?;
        tx.commit()?;
        Ok(Some(Device {
            id,
            name: name.into(),
        }))
    }

    pub(crate) fn edge_devices(&self) -> Result<Vec<Device>> {
        let mut query = self
            .0
            .prepare("SELECT id, name FROM edge_devices ORDER BY rowid")?;
        let rows = query.query_map([], |row| {
            Ok(Device {
                id: row.get(0)?,
                name: row.get(1)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn edge_device(&self, digest: &[u8]) -> Result<Option<String>> {
        Ok(self
            .0
            .query_row(
                "SELECT id FROM edge_devices WHERE digest = ?1",
                [digest],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub(crate) fn revoke_edge_device(&mut self, id: &str) -> Result<Option<String>> {
        let tx = self.0.transaction()?;
        let name = tx
            .query_row(
                "DELETE FROM edge_devices WHERE id = ?1 RETURNING name",
                [id],
                |row| row.get(0),
            )
            .optional()?;
        tx.commit()?;
        Ok(name)
    }

    pub(crate) fn set_push_token(
        &mut self,
        kind: PushKind,
        device: &str,
        token: Option<&str>,
    ) -> Result<()> {
        let table = kind.table();
        let tx = self.0.transaction()?;
        tx.execute(
            &format!("DELETE FROM {table} WHERE device = ?1 OR token = ?2"),
            params![device, token],
        )?;
        if let Some(token) = token {
            tx.execute(
                &format!("INSERT INTO {table}(device, token) VALUES (?1, ?2)"),
                params![device, token],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub(crate) fn push_devices(&self, kind: PushKind) -> Result<Vec<(String, String)>> {
        let table = kind.table();
        let mut query = self
            .0
            .prepare_cached(&format!("SELECT device, token FROM {table}"))?;
        let rows = query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn discard_push_token(
        &self,
        kind: PushKind,
        device: &str,
        token: &str,
    ) -> Result<()> {
        let table = kind.table();
        self.0.execute(
            &format!("DELETE FROM {table} WHERE device = ?1 AND token = ?2"),
            params![device, token],
        )?;
        Ok(())
    }

    pub(super) fn reset_restored_edge_devices(path: &Path) -> Result<()> {
        let mut db = Connection::open(path)?;
        db.pragma_update(None, "foreign_keys", "ON")?;
        let tx = db.transaction()?;
        if tx
            .prepare("SELECT 1 FROM sqlite_schema WHERE name = 'edge_devices'")?
            .exists([])?
        {
            // A backup can contain a credential that the owner has since revoked.
            // Remove the legacy trigger before deleting credentials with assigned runs.
            tx.execute_batch(
                "DROP TRIGGER IF EXISTS edge_execution_sync;
                 DELETE FROM edge_invites;
                 DELETE FROM edge_devices;",
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub(crate) enum PushKind {
    Apns,
    Fcm,
}

impl PushKind {
    fn table(self) -> &'static str {
        match self {
            Self::Apns => "edge_apns",
            Self::Fcm => "edge_fcm",
        }
    }
}
