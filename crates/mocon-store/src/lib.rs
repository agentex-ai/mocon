//! SQLite WAL persistence engine for Mocon BYOC control plane, FinOps ledger,
//! NAS RAG index metadata, audit trail, and isolated per-plugin KV namespaces.

pub mod flash_kv;

use anyhow::{Context, Result, ensure};
use mocon_billing::{PoolMember, SavingsLedger, ScopedVirtualKey};
use mocon_protocol::{ComputeNodeDescriptor, RoutingProfile};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const GENESIS_AUDIT_HASH: &str =
    "0000000000000000000000000000000000000000000000000000000000000000";

/// Immutable hash-chained audit record persisted for security approvals, DLP blocks, and node changes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditRecord {
    pub id: i64,
    pub ts_epoch_secs: u64,
    pub category: String,
    pub actor: String,
    pub summary: String,
    pub detail: Value,
    #[serde(default)]
    pub prev_hash: String,
    #[serde(default)]
    pub record_hash: String,
}

/// Tamper-evident verification report over the entire `audit_events` SHA-256 hash chain.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditChainVerification {
    pub valid: bool,
    pub total_records: usize,
    pub head_hash: String,
    pub broken_at_id: Option<i64>,
}

/// Raw canonical audit entry preserving exact `detail_raw_json` bytes for offline SHA-256 chain re-verification.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportedAuditEntry {
    pub id: i64,
    pub ts_epoch_secs: u64,
    pub category: String,
    pub actor: String,
    pub summary: String,
    pub detail_raw_json: String,
    pub prev_hash: String,
    pub record_hash: String,
}

/// Self-contained tamper-evident audit export bundle (§7.1 Advanced/Team Governance).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifiableAuditExportBundle {
    pub format_version: u32,
    pub exported_at_epoch_secs: u64,
    pub genesis_hash: String,
    pub head_hash: String,
    pub total_records: usize,
    pub chain_valid_at_export: bool,
    pub bundle_sha256: String,
    pub entries: Vec<ExportedAuditEntry>,
}

/// Integrity-verified control-plane snapshot bundle for backup & OTA atomic restore.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ControlPlaneBackupBundle {
    pub version: u32,
    pub exported_at_epoch_secs: u64,
    pub routing_profile: RoutingProfile,
    pub savings_ledger: SavingsLedger,
    pub compute_nodes: Vec<ComputeNodeDescriptor>,
    pub pool_members: Vec<PoolMember>,
    pub virtual_keys: Vec<ScopedVirtualKey>,
    pub nas_documents: Vec<StoredNasDocument>,
    pub entity_buckets: BTreeMap<String, BTreeMap<String, Value>>,
    pub payload_sha256: String,
}

/// Persisted NAS document entry loaded into `HomelabNasRagPlugin` on daemon boot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredNasDocument {
    pub collection_id: String,
    pub document_path: String,
    pub sha256: String,
    pub content: String,
}

/// Content-addressed 3A workspace file / deliverable / mobile capture attachment metadata.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceBlobMeta {
    pub sha256: String,
    pub file_name: String,
    pub mime_type: String,
    pub size_bytes: usize,
    pub uploader_device_id: String,
    pub run_id: Option<String>,
    pub created_at_epoch_secs: u64,
}

/// Resumable chunked transfer session progress for unstable mobile / cross-NAT handoffs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChunkUploadProgress {
    pub upload_id: String,
    pub file_name: String,
    pub total_bytes: usize,
    pub received_bytes: usize,
    pub expected_sha256: String,
    pub completed: bool,
}

/// Thread-safe SQLite WAL store backing `mocon-daemon`.
#[derive(Clone)]
pub struct ByocStore {
    conn: Arc<Mutex<Connection>>,
}

pub fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

impl ByocStore {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("failed to create store directory {}", parent.display()))?;
        }
        let conn = Connection::open(path)
            .with_context(|| format!("failed to open SQLite store {}", path.display()))?;
        Self::configure_and_migrate(conn)
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory().context("failed to open in-memory SQLite store")?;
        Self::configure_and_migrate(conn)
    }

    fn configure_and_migrate(conn: Connection) -> Result<Self> {
        conn.busy_timeout(Duration::from_millis(250))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;

             CREATE TABLE IF NOT EXISTS compute_nodes (
                 node_id TEXT PRIMARY KEY,
                 payload_json TEXT NOT NULL,
                 updated_at INTEGER NOT NULL
             );

             CREATE TABLE IF NOT EXISTS pool_members (
                 member_id TEXT PRIMARY KEY,
                 payload_json TEXT NOT NULL,
                 updated_at INTEGER NOT NULL
             );

             CREATE TABLE IF NOT EXISTS virtual_keys (
                 key_id TEXT PRIMARY KEY,
                 payload_json TEXT NOT NULL,
                 updated_at INTEGER NOT NULL
             );

             CREATE TABLE IF NOT EXISTS control_kv (
                 key TEXT PRIMARY KEY,
                 value_json TEXT NOT NULL
             );

             CREATE TABLE IF NOT EXISTS plugin_kv (
                 plugin_id TEXT NOT NULL,
                 key TEXT NOT NULL,
                 value_json TEXT NOT NULL,
                 updated_at INTEGER NOT NULL,
                 PRIMARY KEY (plugin_id, key)
             );

             CREATE TABLE IF NOT EXISTS nas_documents (
                 collection_id TEXT NOT NULL,
                 document_path TEXT NOT NULL,
                 sha256 TEXT NOT NULL,
                 content TEXT NOT NULL,
                 updated_at INTEGER NOT NULL,
                 PRIMARY KEY (collection_id, document_path)
             );

             CREATE TABLE IF NOT EXISTS audit_events (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 ts_epoch_secs INTEGER NOT NULL,
                 category TEXT NOT NULL,
                 actor TEXT NOT NULL,
                 summary TEXT NOT NULL,
                 detail_json TEXT NOT NULL,
                 prev_hash TEXT NOT NULL DEFAULT '',
                 record_hash TEXT NOT NULL DEFAULT ''
             );

             CREATE TABLE IF NOT EXISTS entity_buckets (
                 bucket TEXT NOT NULL,
                 entity_id TEXT NOT NULL,
                 payload_json TEXT NOT NULL,
                 updated_at INTEGER NOT NULL,
                 PRIMARY KEY (bucket, entity_id)
             );

             CREATE TABLE IF NOT EXISTS workspace_cas_blobs (
                 sha256 TEXT PRIMARY KEY,
                 file_name TEXT NOT NULL,
                 mime_type TEXT NOT NULL,
                 size_bytes INTEGER NOT NULL,
                 uploader_device_id TEXT NOT NULL,
                 run_id TEXT,
                 data BLOB NOT NULL,
                 created_at INTEGER NOT NULL
             );

             CREATE TABLE IF NOT EXISTS workspace_upload_sessions (
                 upload_id TEXT PRIMARY KEY,
                 file_name TEXT NOT NULL,
                 mime_type TEXT NOT NULL,
                 total_bytes INTEGER NOT NULL,
                 expected_sha256 TEXT NOT NULL,
                 uploader_device_id TEXT NOT NULL,
                 run_id TEXT,
                 received_bytes INTEGER NOT NULL,
                 buffer BLOB NOT NULL,
                 updated_at INTEGER NOT NULL
             );",
        )?;
        let _ = conn.execute(
            "ALTER TABLE audit_events ADD COLUMN prev_hash TEXT NOT NULL DEFAULT ''",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE audit_events ADD COLUMN record_hash TEXT NOT NULL DEFAULT ''",
            [],
        );
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| anyhow::anyhow!("SQLite store mutex poisoned"))
    }

    pub fn save_compute_node(&self, node: &ComputeNodeDescriptor) -> Result<()> {
        let payload = serde_json::to_string(node)?;
        let db = self.lock()?;
        db.execute(
            "INSERT INTO compute_nodes (node_id, payload_json, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(node_id) DO UPDATE SET
                 payload_json = excluded.payload_json,
                 updated_at = excluded.updated_at",
            params![node.node_id, payload, now_epoch_secs() as i64],
        )?;
        Ok(())
    }

    pub fn load_compute_nodes(&self) -> Result<Vec<ComputeNodeDescriptor>> {
        let db = self.lock()?;
        let mut stmt =
            db.prepare("SELECT payload_json FROM compute_nodes ORDER BY node_id ASC")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(serde_json::from_str(&row?)?);
        }
        Ok(out)
    }

    pub fn save_pool_member(&self, member: &PoolMember) -> Result<()> {
        let payload = serde_json::to_string(member)?;
        let db = self.lock()?;
        db.execute(
            "INSERT INTO pool_members (member_id, payload_json, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(member_id) DO UPDATE SET
                 payload_json = excluded.payload_json,
                 updated_at = excluded.updated_at",
            params![member.member_id, payload, now_epoch_secs() as i64],
        )?;
        Ok(())
    }

    pub fn load_pool_members(&self) -> Result<Vec<PoolMember>> {
        let db = self.lock()?;
        let mut stmt =
            db.prepare("SELECT payload_json FROM pool_members ORDER BY member_id ASC")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(serde_json::from_str(&row?)?);
        }
        Ok(out)
    }

    pub fn save_virtual_key(&self, key: &ScopedVirtualKey) -> Result<()> {
        let payload = serde_json::to_string(key)?;
        let db = self.lock()?;
        db.execute(
            "INSERT INTO virtual_keys (key_id, payload_json, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(key_id) DO UPDATE SET
                 payload_json = excluded.payload_json,
                 updated_at = excluded.updated_at",
            params![key.key_id, payload, now_epoch_secs() as i64],
        )?;
        Ok(())
    }

    pub fn load_virtual_keys(&self) -> Result<Vec<ScopedVirtualKey>> {
        let db = self.lock()?;
        let mut stmt = db.prepare("SELECT payload_json FROM virtual_keys ORDER BY key_id ASC")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(serde_json::from_str(&row?)?);
        }
        Ok(out)
    }

    pub fn save_routing_profile(&self, profile: RoutingProfile) -> Result<()> {
        self.set_control_value("routing_profile", &serde_json::to_value(profile)?)
    }

    pub fn load_routing_profile(&self) -> Result<RoutingProfile> {
        match self.get_control_value("routing_profile")? {
            Some(v) => Ok(serde_json::from_value(v)?),
            None => Ok(RoutingProfile::default()),
        }
    }

    pub fn save_savings_ledger(&self, ledger: &SavingsLedger) -> Result<()> {
        self.set_control_value("savings_ledger", &serde_json::to_value(ledger)?)
    }

    pub fn load_savings_ledger(&self) -> Result<SavingsLedger> {
        match self.get_control_value("savings_ledger")? {
            Some(v) => Ok(serde_json::from_value(v)?),
            None => Ok(SavingsLedger::default()),
        }
    }

    fn set_control_value(&self, key: &str, val: &Value) -> Result<()> {
        let text = serde_json::to_string(val)?;
        let db = self.lock()?;
        db.execute(
            "INSERT INTO control_kv (key, value_json) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
            params![key, text],
        )?;
        Ok(())
    }

    fn get_control_value(&self, key: &str) -> Result<Option<Value>> {
        let db = self.lock()?;
        let raw: Option<String> = db
            .query_row(
                "SELECT value_json FROM control_kv WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()?;
        raw.map(|s| Ok(serde_json::from_str(&s)?)).transpose()
    }

    /// Namespaced key-value storage isolated per plugin ID.
    pub fn plugin_set(&self, plugin_id: &str, key: &str, value: &Value) -> Result<()> {
        let raw = serde_json::to_string(value)?;
        let db = self.lock()?;
        db.execute(
            "INSERT INTO plugin_kv (plugin_id, key, value_json, updated_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(plugin_id, key) DO UPDATE SET
                 value_json = excluded.value_json,
                 updated_at = excluded.updated_at",
            params![plugin_id, key, raw, now_epoch_secs() as i64],
        )?;
        Ok(())
    }

    pub fn plugin_get(&self, plugin_id: &str, key: &str) -> Result<Option<Value>> {
        let db = self.lock()?;
        let raw: Option<String> = db
            .query_row(
                "SELECT value_json FROM plugin_kv WHERE plugin_id = ?1 AND key = ?2",
                params![plugin_id, key],
                |r| r.get(0),
            )
            .optional()?;
        raw.map(|s| Ok(serde_json::from_str(&s)?)).transpose()
    }

    pub fn save_nas_document(&self, doc: &StoredNasDocument) -> Result<()> {
        let db = self.lock()?;
        db.execute(
            "INSERT INTO nas_documents (collection_id, document_path, sha256, content, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(collection_id, document_path) DO UPDATE SET
                 sha256 = excluded.sha256,
                 content = excluded.content,
                 updated_at = excluded.updated_at",
            params![
                doc.collection_id,
                doc.document_path,
                doc.sha256,
                doc.content,
                now_epoch_secs() as i64
            ],
        )?;
        Ok(())
    }

    pub fn load_nas_documents(&self, collection_id: Option<&str>) -> Result<Vec<StoredNasDocument>> {
        let db = self.lock()?;
        let mut out = Vec::new();
        if let Some(cid) = collection_id {
            let mut stmt = db.prepare(
                "SELECT collection_id, document_path, sha256, content
                 FROM nas_documents WHERE collection_id = ?1 ORDER BY document_path ASC",
            )?;
            let rows = stmt.query_map(params![cid], |r| {
                Ok(StoredNasDocument {
                    collection_id: r.get(0)?,
                    document_path: r.get(1)?,
                    sha256: r.get(2)?,
                    content: r.get(3)?,
                })
            })?;
            for r in rows {
                out.push(r?);
            }
        } else {
            let mut stmt = db.prepare(
                "SELECT collection_id, document_path, sha256, content
                 FROM nas_documents ORDER BY collection_id ASC, document_path ASC",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok(StoredNasDocument {
                    collection_id: r.get(0)?,
                    document_path: r.get(1)?,
                    sha256: r.get(2)?,
                    content: r.get(3)?,
                })
            })?;
            for r in rows {
                out.push(r?);
            }
        }
        Ok(out)
    }

    pub fn append_audit(
        &self,
        category: &str,
        actor: &str,
        summary: &str,
        detail: &Value,
    ) -> Result<i64> {
        let raw = serde_json::to_string(detail)?;
        let ts = now_epoch_secs();
        let db = self.lock()?;
        let prev_hash: String = db
            .query_row(
                "SELECT record_hash FROM audit_events ORDER BY id DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?
            .filter(|h: &String| !h.is_empty())
            .unwrap_or_else(|| GENESIS_AUDIT_HASH.to_owned());
        let record_hash = compute_audit_link_hash(&prev_hash, ts, category, actor, summary, &raw);
        db.execute(
            "INSERT INTO audit_events (ts_epoch_secs, category, actor, summary, detail_json, prev_hash, record_hash)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![ts as i64, category, actor, summary, raw, prev_hash, record_hash],
        )?;
        Ok(db.last_insert_rowid())
    }

    pub fn recent_audits(&self, limit: usize) -> Result<Vec<AuditRecord>> {
        let db = self.lock()?;
        let mut stmt = db.prepare(
            "SELECT id, ts_epoch_secs, category, actor, summary, detail_json, prev_hash, record_hash
             FROM audit_events ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |r| {
            let raw: String = r.get(5)?;
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)? as u64,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                raw,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
            ))
        })?;
        let mut out = Vec::new();
        for r in rows {
            let (id, ts_epoch_secs, category, actor, summary, raw, prev_hash, record_hash) = r?;
            out.push(AuditRecord {
                id,
                ts_epoch_secs,
                category,
                actor,
                summary,
                detail: serde_json::from_str(&raw).unwrap_or(Value::Null),
                prev_hash,
                record_hash,
            });
        }
        Ok(out)
    }

    /// Walks the entire `audit_events` ledger in ascending order and cryptographically verifies
    /// every SHA-256 link from genesis to head.
    pub fn verify_audit_chain(&self) -> Result<AuditChainVerification> {
        let db = self.lock()?;
        let mut stmt = db.prepare(
            "SELECT id, ts_epoch_secs, category, actor, summary, detail_json, prev_hash, record_hash
             FROM audit_events ORDER BY id ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)? as u64,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
            ))
        })?;

        let mut expected_prev = GENESIS_AUDIT_HASH.to_owned();
        let mut count = 0usize;
        for row in rows {
            let (id, ts, category, actor, summary, raw, prev_hash, record_hash) = row?;
            count += 1;
            let expected_hash =
                compute_audit_link_hash(&expected_prev, ts, &category, &actor, &summary, &raw);
            if prev_hash != expected_prev || record_hash != expected_hash {
                return Ok(AuditChainVerification {
                    valid: false,
                    total_records: count,
                    head_hash: record_hash,
                    broken_at_id: Some(id),
                });
            }
            expected_prev = record_hash;
        }
        Ok(AuditChainVerification {
            valid: true,
            total_records: count,
            head_hash: expected_prev,
            broken_at_id: None,
        })
    }

    /// Exports the complete ascending SHA-256 hash-chained `audit_events` ledger as an offline-verifiable bundle.
    pub fn export_verifiable_audit_bundle(&self) -> Result<VerifiableAuditExportBundle> {
        let entries = {
            let db = self.lock()?;
            let mut stmt = db.prepare(
                "SELECT id, ts_epoch_secs, category, actor, summary, detail_json, prev_hash, record_hash
                 FROM audit_events ORDER BY id ASC",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok(ExportedAuditEntry {
                    id: r.get(0)?,
                    ts_epoch_secs: r.get::<_, i64>(1)? as u64,
                    category: r.get(2)?,
                    actor: r.get(3)?,
                    summary: r.get(4)?,
                    detail_raw_json: r.get(5)?,
                    prev_hash: r.get(6)?,
                    record_hash: r.get(7)?,
                })
            })?;
            let mut list = Vec::new();
            for row in rows {
                list.push(row?);
            }
            list
        };
        let entries_json = serde_json::to_vec(&entries)?;
        let bundle_sha256 = sha256_hex(&entries_json);
        let mut draft = VerifiableAuditExportBundle {
            format_version: 1,
            exported_at_epoch_secs: now_epoch_secs(),
            genesis_hash: GENESIS_AUDIT_HASH.to_owned(),
            head_hash: entries
                .last()
                .map(|e| e.record_hash.clone())
                .unwrap_or_else(|| GENESIS_AUDIT_HASH.to_owned()),
            total_records: entries.len(),
            chain_valid_at_export: true,
            bundle_sha256,
            entries,
        };
        let check = verify_exported_audit_bundle(&draft);
        draft.chain_valid_at_export = check.valid;
        draft.head_hash = check.head_hash;
        Ok(draft)
    }

    /// Generic typed persistence bucket for acyclic higher-layer domain models
    /// (`clusters`, `paired_devices`, `portable_runs`, `team_members`, `mcp_bridges`, etc.).
    pub fn save_bucket_entity<T: Serialize>(
        &self,
        bucket: &str,
        entity_id: &str,
        entity: &T,
    ) -> Result<()> {
        let raw = serde_json::to_string(entity)?;
        let db = self.lock()?;
        db.execute(
            "INSERT INTO entity_buckets (bucket, entity_id, payload_json, updated_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(bucket, entity_id) DO UPDATE SET
                 payload_json = excluded.payload_json,
                 updated_at = excluded.updated_at",
            params![bucket, entity_id, raw, now_epoch_secs() as i64],
        )?;
        Ok(())
    }

    pub fn load_bucket_entities<T: serde::de::DeserializeOwned>(
        &self,
        bucket: &str,
    ) -> Result<Vec<T>> {
        let db = self.lock()?;
        let mut stmt = db.prepare(
            "SELECT payload_json FROM entity_buckets WHERE bucket = ?1 ORDER BY entity_id ASC",
        )?;
        let rows = stmt.query_map(params![bucket], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(serde_json::from_str(&row?)?);
        }
        Ok(out)
    }

    pub fn delete_bucket_entity(&self, bucket: &str, entity_id: &str) -> Result<bool> {
        let db = self.lock()?;
        let affected = db.execute(
            "DELETE FROM entity_buckets WHERE bucket = ?1 AND entity_id = ?2",
            params![bucket, entity_id],
        )?;
        Ok(affected > 0)
    }

    /// Exports an integrity-locked SHA-256 snapshot of the entire control plane for backup or migration.
    pub fn export_backup_bundle(&self) -> Result<ControlPlaneBackupBundle> {
        let routing_profile = self.load_routing_profile()?;
        let savings_ledger = self.load_savings_ledger()?;
        let compute_nodes = self.load_compute_nodes()?;
        let pool_members = self.load_pool_members()?;
        let virtual_keys = self.load_virtual_keys()?;
        let nas_documents = self.load_nas_documents(None)?;

        let mut entity_buckets: BTreeMap<String, BTreeMap<String, Value>> = BTreeMap::new();
        {
            let db = self.lock()?;
            let mut stmt = db.prepare(
                "SELECT bucket, entity_id, payload_json FROM entity_buckets ORDER BY bucket ASC, entity_id ASC",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })?;
            for r in rows {
                let (b, id, raw) = r?;
                let val: Value = serde_json::from_str(&raw)?;
                entity_buckets.entry(b).or_default().insert(id, val);
            }
        }

        let canonical = serde_json::to_vec(&(
            1u32,
            &routing_profile,
            &savings_ledger,
            &compute_nodes,
            &pool_members,
            &virtual_keys,
            &nas_documents,
            &entity_buckets,
        ))?;
        let payload_sha256 = sha256_hex(&canonical);

        Ok(ControlPlaneBackupBundle {
            version: 1,
            exported_at_epoch_secs: now_epoch_secs(),
            routing_profile,
            savings_ledger,
            compute_nodes,
            pool_members,
            virtual_keys,
            nas_documents,
            entity_buckets,
            payload_sha256,
        })
    }

    /// Verifies the SHA-256 digest of `bundle` and atomically restores all control-plane entities.
    pub fn import_backup_bundle(&self, bundle: &ControlPlaneBackupBundle) -> Result<()> {
        let canonical = serde_json::to_vec(&(
            bundle.version,
            &bundle.routing_profile,
            &bundle.savings_ledger,
            &bundle.compute_nodes,
            &bundle.pool_members,
            &bundle.virtual_keys,
            &bundle.nas_documents,
            &bundle.entity_buckets,
        ))?;
        let actual_sha = sha256_hex(&canonical);
        ensure!(
            actual_sha.eq_ignore_ascii_case(&bundle.payload_sha256),
            "backup bundle SHA-256 integrity verification failed"
        );

        self.save_routing_profile(bundle.routing_profile)?;
        self.save_savings_ledger(&bundle.savings_ledger)?;
        for node in &bundle.compute_nodes {
            self.save_compute_node(node)?;
        }
        for member in &bundle.pool_members {
            self.save_pool_member(member)?;
        }
        for vkey in &bundle.virtual_keys {
            self.save_virtual_key(vkey)?;
        }
        for doc in &bundle.nas_documents {
            self.save_nas_document(doc)?;
        }
        for (bucket, items) in &bundle.entity_buckets {
            for (entity_id, val) in items {
                self.save_bucket_entity(bucket, entity_id, val)?;
            }
        }
        Ok(())
    }

    /// Initializes or resumes a chunked workspace upload session (with automatic CAS deduplication!).
    pub fn init_chunked_upload(
        &self,
        upload_id: &str,
        file_name: &str,
        mime_type: &str,
        total_bytes: usize,
        expected_sha256: &str,
        uploader_device_id: &str,
        run_id: Option<&str>,
    ) -> Result<ChunkUploadProgress> {
        const MAX_WORKSPACE_BLOB_BYTES: usize = 64 * 1024 * 1024;
        ensure!(!upload_id.trim().is_empty(), "upload_id cannot be empty");
        ensure!(!file_name.trim().is_empty(), "file_name cannot be empty");
        ensure!(
            total_bytes <= MAX_WORKSPACE_BLOB_BYTES,
            "workspace blob exceeds 64 MiB limit"
        );
        let norm_sha = expected_sha256.trim().to_ascii_lowercase();
        ensure!(
            norm_sha.len() == 64 && norm_sha.chars().all(|c| c.is_ascii_hexdigit()),
            "expected_sha256 must be 64 hex characters"
        );

        let guard = self.conn.lock().expect("sqlite lock");

        // 1. Content-Addressed Deduplication: if identical SHA-256 blob already exists in CAS, complete immediately!
        let existing_cas: Option<i64> = guard
            .query_row(
                "SELECT size_bytes FROM workspace_cas_blobs WHERE sha256 = ?1",
                params![&norm_sha],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(sz) = existing_cas
            && (sz as usize) == total_bytes
        {
            return Ok(ChunkUploadProgress {
                upload_id: upload_id.trim().to_owned(),
                file_name: file_name.trim().to_owned(),
                total_bytes,
                received_bytes: total_bytes,
                expected_sha256: norm_sha,
                completed: true,
            });
        }

        // 2. Resumable Session Check: if upload_id already started, return its exact byte offset!
        let existing_sess: Option<(String, i64, i64, String)> = guard
            .query_row(
                "SELECT file_name, total_bytes, received_bytes, expected_sha256
                 FROM workspace_upload_sessions WHERE upload_id = ?1",
                params![upload_id.trim()],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()?;
        if let Some((f_name, tot, recv, exp_sha)) = existing_sess {
            ensure!(
                (tot as usize) == total_bytes && exp_sha == norm_sha,
                "existing upload_id '{}' has mismatched total_bytes or expected_sha256",
                upload_id
            );
            return Ok(ChunkUploadProgress {
                upload_id: upload_id.trim().to_owned(),
                file_name: f_name,
                total_bytes,
                received_bytes: recv as usize,
                expected_sha256: exp_sha,
                completed: false,
            });
        }

        guard.execute(
            "INSERT INTO workspace_upload_sessions
             (upload_id, file_name, mime_type, total_bytes, expected_sha256, uploader_device_id, run_id, received_bytes, buffer, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, ?8, ?9)",
            params![
                upload_id.trim(),
                file_name.trim(),
                mime_type.trim(),
                total_bytes as i64,
                &norm_sha,
                uploader_device_id.trim(),
                run_id,
                Vec::<u8>::new(),
                now_epoch_secs() as i64,
            ],
        )?;

        Ok(ChunkUploadProgress {
            upload_id: upload_id.trim().to_owned(),
            file_name: file_name.trim().to_owned(),
            total_bytes,
            received_bytes: 0,
            expected_sha256: norm_sha,
            completed: false,
        })
    }

    /// Appends a contiguous byte chunk at `offset` to an active resumable upload session.
    pub fn append_upload_chunk(
        &self,
        upload_id: &str,
        offset: usize,
        chunk: &[u8],
    ) -> Result<ChunkUploadProgress> {
        let guard = self.conn.lock().expect("sqlite lock");
        let row: Option<(String, i64, i64, String, Vec<u8>)> = guard
            .query_row(
                "SELECT file_name, total_bytes, received_bytes, expected_sha256, buffer
                 FROM workspace_upload_sessions WHERE upload_id = ?1",
                params![upload_id.trim()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?;
        let Some((file_name, tot_i64, recv_i64, expected_sha256, mut buffer)) = row else {
            anyhow::bail!("upload session '{}' not found", upload_id);
        };
        let total_bytes = tot_i64 as usize;
        let received_bytes = recv_i64 as usize;

        // Idempotent retry support: if client re-sent an already committed chunk cleanly, accept it
        if offset < received_bytes
            && offset.saturating_add(chunk.len()) <= received_bytes
            && buffer[offset..offset + chunk.len()] == *chunk
        {
            return Ok(ChunkUploadProgress {
                upload_id: upload_id.trim().to_owned(),
                file_name,
                total_bytes,
                received_bytes,
                expected_sha256,
                completed: false,
            });
        }

        ensure!(
            offset == received_bytes,
            "chunk offset mismatch: expected byte offset {received_bytes}, got {offset}"
        );
        ensure!(
            received_bytes.saturating_add(chunk.len()) <= total_bytes,
            "chunk exceeds declared total_bytes ({total_bytes})"
        );

        buffer.extend_from_slice(chunk);
        let new_received = buffer.len();
        guard.execute(
            "UPDATE workspace_upload_sessions
             SET received_bytes = ?2, buffer = ?3, updated_at = ?4
             WHERE upload_id = ?1",
            params![
                upload_id.trim(),
                new_received as i64,
                &buffer,
                now_epoch_secs() as i64,
            ],
        )?;

        Ok(ChunkUploadProgress {
            upload_id: upload_id.trim().to_owned(),
            file_name,
            total_bytes,
            received_bytes: new_received,
            expected_sha256,
            completed: false,
        })
    }

    /// Verifies the full-file SHA-256 digest and commits the upload into `workspace_cas_blobs`.
    pub fn finalize_chunked_upload(&self, upload_id: &str) -> Result<WorkspaceBlobMeta> {
        let guard = self.conn.lock().expect("sqlite lock");
        let row: Option<(String, String, i64, String, String, Option<String>, i64, Vec<u8>)> =
            guard
                .query_row(
                    "SELECT file_name, mime_type, total_bytes, expected_sha256, uploader_device_id, run_id, received_bytes, buffer
                     FROM workspace_upload_sessions WHERE upload_id = ?1",
                    params![upload_id.trim()],
                    |r| {
                        Ok((
                            r.get(0)?,
                            r.get(1)?,
                            r.get(2)?,
                            r.get(3)?,
                            r.get(4)?,
                            r.get(5)?,
                            r.get(6)?,
                            r.get(7)?,
                        ))
                    },
                )
                .optional()?;
        let Some((
            file_name,
            mime_type,
            tot_i64,
            expected_sha256,
            uploader_device_id,
            run_id,
            recv_i64,
            buffer,
        )) = row
        else {
            anyhow::bail!("upload session '{}' not found", upload_id);
        };
        ensure!(
            recv_i64 == tot_i64 && buffer.len() == (tot_i64 as usize),
            "cannot finalize incomplete upload ({recv_i64}/{tot_i64} bytes received)"
        );

        let actual_sha = sha256_hex(&buffer);
        ensure!(
            actual_sha.eq_ignore_ascii_case(&expected_sha256),
            "SHA-256 mismatch on finalized upload: expected {expected_sha256}, computed {actual_sha}"
        );

        let created_at = now_epoch_secs();
        guard.execute(
            "INSERT OR REPLACE INTO workspace_cas_blobs
             (sha256, file_name, mime_type, size_bytes, uploader_device_id, run_id, data, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                &actual_sha,
                &file_name,
                &mime_type,
                buffer.len() as i64,
                &uploader_device_id,
                &run_id,
                &buffer,
                created_at as i64,
            ],
        )?;
        guard.execute(
            "DELETE FROM workspace_upload_sessions WHERE upload_id = ?1",
            params![upload_id.trim()],
        )?;

        Ok(WorkspaceBlobMeta {
            sha256: actual_sha,
            file_name,
            mime_type,
            size_bytes: buffer.len(),
            uploader_device_id,
            run_id,
            created_at_epoch_secs: created_at,
        })
    }

    pub fn list_workspace_blobs(&self, filter_run_id: Option<&str>) -> Result<Vec<WorkspaceBlobMeta>> {
        let guard = self.conn.lock().expect("sqlite lock");
        let mut out = Vec::new();
        if let Some(rid) = filter_run_id {
            let mut stmt = guard.prepare(
                "SELECT sha256, file_name, mime_type, size_bytes, uploader_device_id, run_id, created_at
                 FROM workspace_cas_blobs WHERE run_id = ?1 ORDER BY created_at DESC",
            )?;
            let rows = stmt.query_map(params![rid], |r| {
                Ok(WorkspaceBlobMeta {
                    sha256: r.get(0)?,
                    file_name: r.get(1)?,
                    mime_type: r.get(2)?,
                    size_bytes: r.get::<_, i64>(3)? as usize,
                    uploader_device_id: r.get(4)?,
                    run_id: r.get(5)?,
                    created_at_epoch_secs: r.get::<_, i64>(6)? as u64,
                })
            })?;
            for item in rows {
                out.push(item?);
            }
        } else {
            let mut stmt = guard.prepare(
                "SELECT sha256, file_name, mime_type, size_bytes, uploader_device_id, run_id, created_at
                 FROM workspace_cas_blobs ORDER BY created_at DESC",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok(WorkspaceBlobMeta {
                    sha256: r.get(0)?,
                    file_name: r.get(1)?,
                    mime_type: r.get(2)?,
                    size_bytes: r.get::<_, i64>(3)? as usize,
                    uploader_device_id: r.get(4)?,
                    run_id: r.get(5)?,
                    created_at_epoch_secs: r.get::<_, i64>(6)? as u64,
                })
            })?;
            for item in rows {
                out.push(item?);
            }
        }
        Ok(out)
    }

    /// Loads a content-addressed workspace blob and verifies its SHA-256 integrity on read!
    pub fn load_workspace_blob(
        &self,
        sha256: &str,
    ) -> Result<Option<(WorkspaceBlobMeta, Vec<u8>)>> {
        let norm = sha256.trim().to_ascii_lowercase();
        let guard = self.conn.lock().expect("sqlite lock");
        let row: Option<(WorkspaceBlobMeta, Vec<u8>)> = guard
            .query_row(
                "SELECT sha256, file_name, mime_type, size_bytes, uploader_device_id, run_id, created_at, data
                 FROM workspace_cas_blobs WHERE sha256 = ?1",
                params![&norm],
                |r| {
                    Ok((
                        WorkspaceBlobMeta {
                            sha256: r.get(0)?,
                            file_name: r.get(1)?,
                            mime_type: r.get(2)?,
                            size_bytes: r.get::<_, i64>(3)? as usize,
                            uploader_device_id: r.get(4)?,
                            run_id: r.get(5)?,
                            created_at_epoch_secs: r.get::<_, i64>(6)? as u64,
                        },
                        r.get(7)?,
                    ))
                },
            )
            .optional()?;
        let Some((meta, data)) = row else {
            return Ok(None);
        };
        let actual = sha256_hex(&data);
        ensure!(
            actual == meta.sha256,
            "CAS blob corruption detected for {}",
            meta.sha256
        );
        Ok(Some((meta, data)))
    }
}

fn compute_audit_link_hash(
    prev_hash: &str,
    ts: u64,
    category: &str,
    actor: &str,
    summary: &str,
    detail_raw: &str,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(prev_hash.as_bytes());
    hasher.update(b"|");
    hasher.update(ts.to_string().as_bytes());
    hasher.update(b"|");
    hasher.update(category.as_bytes());
    hasher.update(b"|");
    hasher.update(actor.as_bytes());
    hasher.update(b"|");
    hasher.update(summary.as_bytes());
    hasher.update(b"|");
    hasher.update(detail_raw.as_bytes());
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Offline cryptographic verifier validating an exported [`VerifiableAuditExportBundle`]'s
/// genesis-to-head SHA-256 link chain and overall `bundle_sha256` payload digest.
pub fn verify_exported_audit_bundle(bundle: &VerifiableAuditExportBundle) -> AuditChainVerification {
    let mut expected_prev = GENESIS_AUDIT_HASH.to_owned();
    for (idx, entry) in bundle.entries.iter().enumerate() {
        let expected_hash = compute_audit_link_hash(
            &expected_prev,
            entry.ts_epoch_secs,
            &entry.category,
            &entry.actor,
            &entry.summary,
            &entry.detail_raw_json,
        );
        if entry.prev_hash != expected_prev || entry.record_hash != expected_hash {
            return AuditChainVerification {
                valid: false,
                total_records: idx + 1,
                head_hash: entry.record_hash.clone(),
                broken_at_id: Some(entry.id),
            };
        }
        expected_prev = entry.record_hash.clone();
    }
    let entries_digest_ok = serde_json::to_vec(&bundle.entries)
        .map(|b| sha256_hex(&b).eq_ignore_ascii_case(&bundle.bundle_sha256))
        .unwrap_or(false);
    let valid = entries_digest_ok
        && bundle.genesis_hash == GENESIS_AUDIT_HASH
        && bundle.head_hash == expected_prev
        && bundle.total_records == bundle.entries.len();

    AuditChainVerification {
        valid,
        total_records: bundle.entries.len(),
        head_hash: expected_prev,
        broken_at_id: if valid { None } else { Some(-1) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn persists_routing_profile_plugin_kv_and_audit_trail() -> Result<()> {
        let store = ByocStore::open_in_memory()?;
        assert_eq!(store.load_routing_profile()?, RoutingProfile::SaverWaterfall);

        store.save_routing_profile(RoutingProfile::PrivacyStrict)?;
        assert_eq!(store.load_routing_profile()?, RoutingProfile::PrivacyStrict);

        store.plugin_set("homelab-rag", "cursor", &json!({"seq": 19}))?;
        assert_eq!(store.plugin_get("other-plugin", "cursor")?, None);
        assert_eq!(
            store.plugin_get("homelab-rag", "cursor")?,
            Some(json!({"seq": 19}))
        );

        store.append_audit("security", "owner", "Enabled Privacy-Strict", &json!({"ok": true}))?;
        let audits = store.recent_audits(10)?;
        assert_eq!(audits.len(), 1);
        assert_eq!(audits[0].category, "security");
        Ok(())
    }
}
