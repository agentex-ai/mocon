use super::{Digest, History, Sha256, Task, params};
use anyhow::{Context, Result, ensure};
use rusqlite::{
    Connection, OptionalExtension, params_from_iter,
    types::{ToSqlOutput, ValueRef},
};
use std::{collections::BTreeMap, fs, io::Read, path::Path};

pub(crate) struct HistoryBackup {
    identity: same_file::Handle,
    history: History,
}

#[derive(serde::Serialize)]
pub(crate) struct RestoreSummary {
    pub(crate) tasks: i64,
    pub(crate) runs: i64,
    pub(crate) schedules_to_pause: i64,
    pub(crate) queued_runs_to_stop: i64,
    pub(crate) device_links_to_clear: i64,
}

impl History {
    pub(crate) fn restore_task(source: &Path, root: &Path, task: i64) -> Result<i64> {
        HistoryBackup::open(source)?.restore_task(root, task, None)
    }

    #[cfg(feature = "desktop")]
    pub(crate) fn branch_before(
        &self,
        source: i64,
        before: i64,
    ) -> Result<(i64, super::Record, Vec<crate::run::Attachment>)> {
        let tx = rusqlite::Transaction::new_unchecked(
            &self.0,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        let (task, selected, _) = Self::copy_task_before(&tx, source, before)?;
        let attachments = self.attachments(&selected)?;
        tx.commit()?;
        Ok((task, selected, attachments))
    }

    pub(super) fn copy_task_before(
        tx: &rusqlite::Transaction<'_>,
        source: i64,
        before: i64,
    ) -> Result<(i64, super::Record, i64)> {
        use crate::run::{RunStatus, Turn};

        let (title, prompt): (String, String) = tx
            .query_row(
                "SELECT tasks.title, turns.data FROM tasks JOIN turns ON turns.task_id = tasks.id
                 WHERE tasks.id = ?1 AND turns.id = ?2",
                params![source, before],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?
            .context("原任务中找不到该提问")?;
        let selected = super::Record {
            id: before,
            turn: serde_json::from_str(&prompt)?,
        };
        ensure!(
            matches!(
                selected.turn.status,
                RunStatus::Complete | RunStatus::Stopped | RunStatus::Failed(_)
            ),
            "请等这一轮结束后再编辑为新任务"
        );
        let earlier = tx
            .prepare(
                "SELECT id FROM turns WHERE task_id = ?1 AND id < ?2
               AND json_extract(data, '$.status') = 'Complete' ORDER BY id",
            )?
            .query_map(
                params![source, selected.turn.reply_original(before)],
                |row| row.get::<_, i64>(0),
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        let title: String = title.chars().take(88).collect();
        tx.execute(
            "INSERT INTO tasks(title) VALUES (?1)",
            [format!("{title} · 分支")],
        )?;
        let task = tx.last_insert_rowid();
        let ids = allocate_turn_ids(tx, task, earlier)?;
        copy_payloads(tx, tx, &ids)?;
        let mut read = tx.prepare("SELECT data FROM turns WHERE id = ?1")?;
        for (&old, &id) in &ids {
            let data: String = read.query_row([old], |row| row.get(0))?;
            let mut record = super::Record {
                id,
                turn: serde_json::from_str::<Turn>(&data)?,
            };
            record.turn.recover_history(&ids);
            History::write_turn(tx, &record)?;
        }
        Ok((
            task,
            selected,
            ids.last_key_value().map_or(0, |(_, id)| *id),
        ))
    }
}

impl HistoryBackup {
    pub(crate) fn open(source: &Path) -> Result<Self> {
        ensure!(source.metadata()?.is_file(), "请选择普通的 SQLite 备份文件");
        let identity = same_file::Handle::from_path(source)?;
        let history = History::open_read_only(source)?;
        ensure!(
            identity == same_file::Handle::from_path(source)?,
            "备份文件已更换，请重新打开"
        );
        // Keep the same SQLite snapshot from preview through recovery.
        history.0.execute_batch("BEGIN")?;
        Ok(Self { identity, history })
    }

    pub(crate) fn tasks(&self) -> Result<Vec<Task>> {
        self.history.tasks()
    }

    pub(crate) fn preview_restore(&self) -> Result<RestoreSummary> {
        self.history.verify_snapshot()?;
        let db = &self.history.0;
        let count = |sql: &str| -> Result<i64> { Ok(db.query_row(sql, [], |row| row.get(0))?) };
        let optional_count = |table: &str, sql: &str| -> Result<i64> {
            let exists = db
                .prepare("SELECT 1 FROM main.sqlite_schema WHERE type = 'table' AND name = ?1")?
                .exists([table])?;
            if exists { count(sql) } else { Ok(0) }
        };
        Ok(RestoreSummary {
            tasks: count("SELECT count(*) FROM main.tasks")?,
            runs: count("SELECT count(*) FROM main.turns")?,
            schedules_to_pause: optional_count(
                "schedules",
                "SELECT count(*) FROM main.schedules WHERE enabled = 1",
            )?,
            queued_runs_to_stop: optional_count(
                "edge_run_queue",
                "SELECT count(*) FROM main.turns WHERE id IN (SELECT turn FROM main.edge_run_queue)
                 AND json_extract(data, '$.status') = 'Queued'",
            )?,
            device_links_to_clear: optional_count(
                "edge_devices",
                "SELECT count(*) FROM main.edge_devices",
            )?,
        })
    }

    pub(crate) fn restore_history(self, root: &Path, lock: Option<&Connection>) -> Result<()> {
        let _lock = lock
            .is_none()
            .then(|| History::execution_lock(&root.join("execution.sqlite3")))
            .transpose()
            .context("无法取得历史恢复锁，请先退出使用该数据目录的桌面或边缘服务")?;
        self.history.restore_snapshot(root)
    }

    pub(crate) fn restore_task(
        self,
        root: &Path,
        task: i64,
        lock: Option<&Connection>,
    ) -> Result<i64> {
        self.history.verify_snapshot()?;
        let read = &self.history.0;
        let title: String = read
            .query_row("SELECT title FROM tasks WHERE id = ?1", [task], |row| {
                row.get(0)
            })
            .optional()?
            .context("备份中没有这个任务")?;
        let old_turns = read
            .prepare("SELECT id FROM turns WHERE task_id = ?1 ORDER BY id")?
            .query_map([task], |row| row.get::<_, i64>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        let _lock = if lock.is_none() {
            fs::create_dir_all(root)?;
            Some(
                History::execution_lock(&root.join("execution.sqlite3"))
                    .context("请先退出使用该数据目录的桌面或边缘服务")?,
            )
        } else {
            None
        };
        let path = History::path(root)?;
        if path.try_exists()? {
            ensure!(
                self.identity != same_file::Handle::from_path(&path)?,
                "请选择备份文件，当前历史库正在作为恢复目标"
            );
        }
        let mut history = History::open(&path)?;
        let write = history.0.transaction()?;
        write.execute("INSERT INTO tasks(title) VALUES (?1)", [title])?;
        let task = write.last_insert_rowid();

        let ids = allocate_turn_ids(&write, task, old_turns)?;
        copy_payloads(read, &write, &ids)?;
        for (&old, &id) in &ids {
            let mut record = self.history.turn(old)?;
            record.id = id;
            verify_payloads(&write, &record)?;
            record.turn.recover_history(&ids);
            History::write_turn(&write, &record)?;
        }
        write.commit()?;
        Ok(task)
    }
}

#[test]
fn restore_previous_copies_the_selected_history_and_revokes_its_old_devices() -> Result<()> {
    use super::RestorePoint;

    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let original_path = History::path(root)?;
    let mut original = History::open(&original_path)?;
    original.prepare_edge()?;
    original.0.execute_batch(
        "INSERT INTO tasks(title) VALUES ('原历史');
         INSERT INTO edge_devices(id, name, digest) VALUES ('old-device', '旧设备', X'01');",
    )?;
    let selected_backup = root.join("selected.sqlite3");
    History::open(&selected_backup)?
        .0
        .execute("INSERT INTO tasks(title) VALUES ('备份历史')", [])?;
    let active = root.join("history.active");
    let legacy = root.join("restored-legacy.sqlite3");
    History::backup(&selected_backup, &legacy)?;
    fs::write(&active, b"restored-legacy.sqlite3")?;
    assert!(
        matches!(History::restore_point(root)?, Some(RestorePoint::Original(path)) if path == original_path)
    );
    fs::remove_file(&active)?;
    assert!(History::restore_point(root)?.is_none());

    History::restore(&selected_backup, root)?;
    let first_restore = History::path(root)?;
    let point = History::restore_point(root)?.context("没有找到恢复前的历史")?;
    assert!(matches!(&point, RestorePoint::Previous(path) if *path == original_path));
    assert_eq!(
        HistoryBackup::open(point.path())?
            .preview_restore()?
            .device_links_to_clear,
        1
    );
    assert_eq!(History::path(root)?, first_restore);
    let lock = History::execution_lock(&root.join("execution.sqlite3"))?;
    assert!(History::restore_previous(root).is_err());
    drop(lock);

    History::restore_previous(root)?;
    let rollback = History::path(root)?;
    assert_ne!(rollback, original_path);
    let restored = History::open_read_only(&rollback)?;
    assert_eq!(restored.tasks()?[0].title, "原历史");
    assert_eq!(restored.edge_devices()?.len(), 0);
    assert_eq!(original.edge_devices()?.len(), 1);
    assert!(
        matches!(History::restore_point(root)?, Some(RestorePoint::Previous(path)) if path == first_restore)
    );

    drop(restored);
    fs::remove_file(&rollback)?;
    assert!(History::path(root).is_err());
    History::restore_previous(root)?;
    let reopened = History::open_read_only(&History::path(root)?)?;
    assert_eq!(reopened.tasks()?[0].title, "备份历史");
    Ok(())
}

fn allocate_turn_ids(
    db: &Connection,
    task: i64,
    old_turns: impl IntoIterator<Item = i64>,
) -> Result<BTreeMap<i64, i64>> {
    // Assign all IDs inside the transaction before rewriting any references.
    let mut ids = BTreeMap::new();
    let mut insert = db.prepare("INSERT INTO turns(task_id, data) VALUES (?1, '')")?;
    for old in old_turns {
        insert.execute([task])?;
        ids.insert(old, db.last_insert_rowid());
    }
    Ok(ids)
}

fn copy_payloads(source: &Connection, target: &Connection, ids: &BTreeMap<i64, i64>) -> Result<()> {
    let has_digest: bool = source.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('turn_documents') WHERE name = 'sha256')",
        [],
        |row| row.get(0),
    )?;
    for (table, columns, select, values) in [
        (
            "turn_images",
            "attachment, data",
            "attachment, data",
            "?2, ?3",
        ),
        (
            "turn_texts",
            "attachment, content",
            "attachment, content",
            "?2, ?3",
        ),
        (
            "turn_documents",
            "attachment, format, data, sha256",
            if has_digest {
                "attachment, format, data, sha256"
            } else {
                "attachment, format, data, NULL"
            },
            "?2, ?3, ?4, ?5",
        ),
        (
            "turn_artifact_images",
            "artifact, data",
            "artifact, data",
            "?2, ?3",
        ),
    ] {
        let exists: bool = source.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name=?1)",
            [table],
            |row| row.get(0),
        )?;
        if !exists {
            continue;
        }
        if std::ptr::eq(source, target) {
            // A branch can copy its payloads inside SQLite without materializing blobs in Rust.
            let mut copy = target.prepare(&format!(
                "INSERT INTO {table}(turn_id, {columns})
                 SELECT ?2, {select} FROM {table} WHERE turn_id = ?1"
            ))?;
            for (&old, &new) in ids {
                copy.execute(params![old, new])?;
            }
            continue;
        }
        let mut read = source.prepare(&format!("SELECT {select} FROM {table} WHERE turn_id=?1"))?;
        let mut insert = target.prepare(&format!(
            "INSERT INTO {table}(turn_id, {columns}) VALUES (?1, {values})"
        ))?;
        let count = read.column_count();
        // ponytail: keep one row at a time. Stream with blob_open if media exceeds memory budgets.
        for (&old, &new) in ids {
            let mut rows = read.query([old])?;
            while let Some(row) = rows.next()? {
                let mut values = Vec::with_capacity(count + 1);
                values.push(ValueRef::Integer(new));
                for column in 0..count {
                    values.push(row.get_ref(column)?);
                }
                insert.execute(params_from_iter(
                    values.into_iter().map(ToSqlOutput::Borrowed),
                ))?;
            }
        }
    }
    Ok(())
}

fn verify_payloads(db: &Connection, record: &super::Record) -> Result<()> {
    let mut text = db.prepare_cached(
        "SELECT EXISTS(SELECT 1 FROM turn_texts WHERE turn_id=?1 AND attachment=?2)",
    )?;
    for (index, name) in record.turn.attachments.iter().enumerate() {
        if !record.turn.images.contains(&index) && !record.turn.documents.contains(&index) {
            let present: bool =
                text.query_row(params![record.id, i64::try_from(index)?], |row| row.get(0))?;
            ensure!(present, "备份缺少附件「{name}」的正文");
        }
    }
    for (table, digest, indexes) in [
        ("turn_images", "NULL", record.turn.images.as_slice()),
        ("turn_documents", "sha256", record.turn.documents.as_slice()),
    ] {
        let mut statement = db.prepare_cached(&format!(
            "SELECT rowid, length(data), {digest} FROM {table} WHERE turn_id=?1 AND attachment=?2"
        ))?;
        for &index in indexes {
            let name = record
                .turn
                .attachments
                .get(index)
                .context("备份附件编号无效")?;
            let (rowid, _, digest): (i64, i64, Option<String>) = statement
                .query_row(params![record.id, i64::try_from(index)?], |row| {
                    Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                })
                .optional()?
                .filter(|(_, length, _)| *length > 0)
                .with_context(|| format!("备份缺少附件「{name}」的预览副本"))?;
            if let Some(digest) = digest {
                verify_digest(db, table, rowid, &digest)
                    .with_context(|| format!("附件「{name}」校验失败"))?;
            }
        }
    }
    let mut statement = db.prepare_cached(
        "SELECT rowid, length(data) FROM turn_artifact_images WHERE turn_id=?1 AND artifact=?2",
    )?;
    for (index, artifact) in record.turn.artifacts.iter().enumerate() {
        if let Some(binary) = artifact.binary() {
            let expected = i64::try_from(binary.length)?;
            let (rowid, _): (i64, i64) = statement
                .query_row(params![record.id, i64::try_from(index)?], |row| {
                    Ok((row.get(0)?, row.get(1)?))
                })
                .optional()?
                .filter(|(_, length)| *length == expected)
                .with_context(|| format!("备份缺少产物「{}」的完整文件", artifact.name))?;
            verify_digest(db, "turn_artifact_images", rowid, &binary.sha256)
                .with_context(|| format!("产物「{}」校验失败", artifact.name))?;
        }
    }
    Ok(())
}

fn verify_digest(db: &Connection, table: &str, rowid: i64, digest: &str) -> Result<()> {
    let mut blob = db.blob_open("main", table, "data", rowid, true)?;
    let mut hash = Sha256::new();
    let mut data = [0; 64 * 1024];
    loop {
        let len = blob.read(&mut data)?;
        if len == 0 {
            break;
        }
        hash.update(&data[..len]);
    }
    ensure!(
        format!("{:x}", hash.finalize()).eq_ignore_ascii_case(digest),
        "SHA-256 不匹配"
    );
    Ok(())
}
