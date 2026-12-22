use crate::run::{Attachment, Document, DocumentFormat, RunStatus, Turn};
use anyhow::{Context, Result, ensure};
use rusqlite::{
    Connection, OpenFlags, OptionalExtension, Transaction,
    backup::{Backup, StepResult},
    params,
};
use sha2::{Digest, Sha256};

pub(crate) mod artifacts;
mod conversation;
mod edge;
mod edge_audit;
pub(crate) use edge_audit::{EdgeAuditAction, EdgeAuditQuery};
#[cfg(feature = "desktop")]
pub(crate) use edge_audit::EdgeAuditPage;
mod edge_devices;
pub(crate) use edge_devices::PushKind;
mod edge_execution;
mod edge_photos;
mod edge_sync;
pub(crate) mod knowledge;
mod library_index;
pub(crate) mod library_semantic;
pub(crate) mod memory;
mod recovery;
mod schedule;
pub(crate) use conversation::{ConversationHit, ConversationReference};
pub(crate) use edge::EdgeNotification;
#[cfg(feature = "desktop")]
pub(crate) use edge::NotificationKind;
pub use edge::{EdgeRun, EdgeTask};
pub(crate) use edge::{AutomationPage, AutomationRun};
#[cfg(feature = "desktop")]
pub(crate) use edge::WorkflowRuns;
pub(crate) use edge::WorkflowRunsQuery;
pub(crate) use edge::RuntimeMetrics;
pub(crate) use edge::CompanionSession;
pub(crate) use edge_execution::Assignment;
pub(crate) use edge_photos::{CaptureKind, PhotoRequest};
pub(crate) use memory::{Memory, MemoryRef};
pub(crate) use recovery::HistoryBackup;
#[cfg(feature = "desktop")]
pub(crate) use recovery::RestoreSummary;
pub(crate) use schedule::{EdgeSchedule, ScheduleChange, ScheduleRun};
use std::{
    fs,
    io::{Read as _, Write as _},
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

#[derive(Clone)]
pub struct Task {
    pub id: i64,
    pub title: String,
    pub pinned: bool,
}

pub(crate) fn task_title(title: &str) -> Result<&str> {
    let title = title.trim();
    ensure!(
        (1..=96).contains(&title.chars().count()) && !title.chars().any(char::is_control),
        "任务名称须为 1–96 个字符，且不能换行"
    );
    Ok(title)
}

#[derive(Clone)]
pub struct Record {
    pub id: i64,
    pub turn: Turn,
}

pub(crate) struct SkillReviewSource {
    pub task: i64,
    pub turn: i64,
    pub title: String,
}

pub(crate) struct SkillReviewCandidate {
    pub source: SkillReviewSource,
    pub skill: String,
    pub revision: String,
    pub comparison: Option<SkillReviewSource>,
}

pub(crate) struct RunNotification {
    pub task: i64,
    pub turn: i64,
    pub title: String,
    pub created_at: String,
    pub waiting: bool,
    pub failed: bool,
}

pub struct History(Connection);

pub(crate) const MAX_LIBRARY_FILES: usize = 50;
pub(crate) const MAX_LIBRARY_BYTES: usize = 80 * 1024 * 1024;

fn index_writer(path: &Path) -> Result<Connection> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    db.busy_timeout(Duration::from_millis(150))?;
    db.execute_batch("PRAGMA foreign_keys=ON")?;
    Ok(db)
}

// ponytail: keep the existing notification table. Question IDs are bounded by model rounds.
const FAILED_NOTIFICATION_ID: i64 = i64::MAX;
// ponytail: use the same on-demand text scan for desktop and Edge. Add an index
// if large histories make explicit searches slow.
const TASK_TEXT_MATCH: &str = "
    instr(lower(json_extract(readable.data, '$.prompt')), lower(?1)) > 0
    OR instr(lower(json_extract(readable.data, '$.reply')), lower(?1)) > 0
    OR EXISTS (
        SELECT 1 FROM json_each(readable.data, '$.attachments') AS attachment
        WHERE instr(lower(attachment.value), lower(?1)) > 0
    )
    OR EXISTS (
        SELECT 1 FROM turn_texts
        WHERE turn_texts.turn_id = readable.id
           AND instr(lower(turn_texts.content), lower(?1)) > 0
    )
    OR EXISTS (
        SELECT 1 FROM json_each(readable.data, '$.artifacts') AS artifact
        WHERE instr(lower(json_extract(readable.data, artifact.fullkey || '.name')), lower(?1)) > 0
           OR instr(lower(json_extract(readable.data, artifact.fullkey || '.content')), lower(?1)) > 0
    )";
// Zero identifies completion, the reserved maximum identifies failure, and other IDs identify questions.
const RUN_NOTIFICATIONS: &str = "
    CREATE TABLE IF NOT EXISTS run_notifications (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        turn_id INTEGER NOT NULL REFERENCES turns(id) ON DELETE CASCADE,
        question_id INTEGER NOT NULL DEFAULT 0 CHECK(question_id >= 0),
        created_at INTEGER NOT NULL DEFAULT (unixepoch()),
        UNIQUE(turn_id, question_id)
    );
";

// ponytail: reuse saved questions on demand. Index the active question if old inbox scans get expensive.
const CURRENT_NOTIFICATION_QUESTION: &str = "json_extract(turns.data, '$.status') = 'WaitingInput'
     AND json_extract(turns.data, '$.checkpoint.question.id') = n.question_id";

impl History {
    #[cfg(feature = "desktop")]
    pub(crate) fn data_version(&self) -> Result<i64> {
        Ok(self
            .0
            .query_row("PRAGMA data_version", [], |row| row.get(0))?)
    }

    fn restored_name(name: &str) -> bool {
        name.starts_with("restored-")
            && name.len() <= 96
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.'))
    }

    fn active_history_name(root: &Path) -> Result<Option<String>> {
        match fs::read_to_string(root.join("history.active")) {
            Ok(name) => {
                ensure!(Self::restored_name(&name), "历史恢复记录损坏");
                Ok(Some(name))
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(err).context("无法读取历史恢复记录"),
        }
    }

    pub fn path(root: &Path) -> Result<PathBuf> {
        let Some(name) = Self::active_history_name(root)? else {
            return Ok(root.join("history.sqlite3"));
        };
        let path = root.join(name);
        ensure!(path.is_file(), "无法找到恢复后的历史库 {}", path.display());
        Ok(path)
    }

    pub(crate) fn restore_point(root: &Path) -> Result<Option<RestorePoint>> {
        let Some(active) = Self::active_history_name(root)? else {
            return Ok(None);
        };
        let point = match fs::read_to_string(root.join(format!("{active}.previous"))) {
            Ok(previous) if previous.is_empty() => return Ok(None),
            Ok(previous) => {
                ensure!(
                    previous != active
                        && (previous == "history.sqlite3" || Self::restored_name(&previous)),
                    "恢复前历史记录损坏"
                );
                RestorePoint::Previous(root.join(previous))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                RestorePoint::Original(root.join("history.sqlite3"))
            }
            Err(error) => return Err(error).context("无法读取恢复前历史记录"),
        };
        match point.path().symlink_metadata() {
            Ok(metadata) => {
                ensure!(metadata.is_file(), "恢复前历史库须为普通文件");
                Ok(Some(point))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error).context("无法访问恢复前的历史库"),
        }
    }

    pub fn backup(source: &Path, destination: &Path) -> Result<()> {
        let directory = destination
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let file = Self::snapshot(source, directory)?;
        file.as_file().sync_all()?;
        file.persist_noclobber(destination)
            .context("无法保存备份，请选择一个新文件名")?;
        Ok(())
    }

    pub(crate) fn snapshot_nonempty(
        source: &Path,
        directory: &Path,
    ) -> Result<Option<tempfile::NamedTempFile>> {
        let file = Self::snapshot(source, directory)?;
        let has_history = {
            let snapshot = Self::open_read_only(file.path())?;
            snapshot.0.query_row(
                "SELECT EXISTS(SELECT 1 FROM tasks) OR EXISTS(SELECT 1 FROM schedules)",
                [],
                |row| row.get::<_, bool>(0),
            )?
        };
        Ok(has_history.then_some(file))
    }

    pub fn restore(source: &Path, root: &Path) -> Result<()> {
        HistoryBackup::open(source)?.restore_history(root, None)
    }

    pub(crate) fn restore_previous(root: &Path) -> Result<()> {
        let lock = Self::execution_lock(&root.join("execution.sqlite3"))
            .context("无法取得历史恢复锁，请先退出使用该数据目录的桌面或边缘服务")?;
        let point = Self::restore_point(root)?.context("没有可用的恢复前历史库")?;
        HistoryBackup::open(point.path())?.restore_history(root, Some(&lock))
    }

    fn restore_snapshot(&self, root: &Path) -> Result<()> {
        let previous = Self::path(root).ok().filter(|path| path.is_file());
        let file = self.copy_snapshot(root)?;
        Self::pause_restored_schedules(file.path())?;
        Self::stop_restored_queue(file.path())?;
        Self::reset_restored_edge_sync(file.path())?;
        Self::reset_restored_edge_devices(file.path())?;
        file.as_file().sync_all()?;
        let name = file
            .path()
            .file_name()
            .and_then(|name| name.to_str())
            .context("恢复库文件名无效")?
            .to_owned();
        // Keep the original database and its WAL together. Publish the new
        // database only after it has been copied, checked and synced.
        let (_, path) = file.keep().context("无法保留恢复后的历史库")?;
        let previous = previous
            .as_ref()
            .and_then(|path| path.file_name())
            .and_then(|name| name.to_str())
            .unwrap_or("");
        // ponytail: one sidecar per restored file keeps the prior pointer tied to that activation.
        atomic_write(&root.join(format!("{name}.previous")), previous.as_bytes())
            .context("无法保存恢复前的历史库位置")?;
        atomic_write(&root.join("history.active"), name.as_bytes())
            .with_context(|| format!("无法启用恢复库 {}", path.display()))
    }

    fn snapshot(source: &Path, directory: &Path) -> Result<tempfile::NamedTempFile> {
        Self::open_read_only(source)?.copy_snapshot(directory)
    }

    fn copy_snapshot(&self, directory: &Path) -> Result<tempfile::NamedTempFile> {
        let file = tempfile::Builder::new()
            .prefix("restored-")
            .suffix(".sqlite3")
            .tempfile_in(directory)?;
        {
            let mut destination = Connection::open(file.path())?;
            destination.busy_timeout(Duration::from_millis(150))?;
            let backup = Backup::new(&self.0, &mut destination)?;
            let deadline = Instant::now() + Duration::from_secs(60);
            loop {
                ensure!(Instant::now() < deadline, "备份超时，请稍后重试");
                match backup.step(128)? {
                    StepResult::Done => break,
                    StepResult::Busy | StepResult::Locked => {
                        thread::sleep(Duration::from_millis(50))
                    }
                    _ => {}
                }
            }
            drop(backup);
            destination.execute_batch("PRAGMA journal_mode=DELETE")?;
        }
        Self::verify_backup(file.path())?;
        Ok(file)
    }

    pub(crate) fn verify_backup(path: &Path) -> Result<()> {
        let snapshot = Self::open_read_only(path)?;
        let _read = snapshot.0.unchecked_transaction()?;
        snapshot.verify_snapshot()
    }

    fn verify_snapshot(&self) -> Result<()> {
        let db = &self.0;
        let integrity: String = db.query_row("PRAGMA integrity_check(1)", [], |row| row.get(0))?;
        ensure!(integrity == "ok", "历史库校验失败：{integrity}");
        let foreign_keys_ok = !db.prepare("PRAGMA foreign_key_check")?.exists([])?;
        ensure!(foreign_keys_ok, "历史库存在无效的任务或附件引用");
        self.tasks()?;
        let mut turns = db.prepare(
            "SELECT t.id, t.data, tasks.id IS NULL
             FROM main.turns AS t LEFT JOIN main.tasks ON tasks.id = t.task_id",
        )?;
        let mut rows = turns.query([])?;
        while let Some(row) = rows.next()? {
            let id: i64 = row.get(0)?;
            ensure!(!row.get::<_, bool>(2)?, "记录 {id} 缺少所属任务");
            let data: String = row.get(1).with_context(|| format!("无法读取记录 {id}"))?;
            ensure!(
                serde_json::from_str::<Turn>(&data).is_ok(),
                "无法读取记录 {id}"
            );
        }
        Ok(())
    }

    pub fn execution_lock(path: &Path) -> Result<Connection> {
        // ponytail: a separate SQLite lock keeps the history readable and releases
        // execution ownership when the process exits. Use run leases for multiple executors.
        let lock = Connection::open(path)?;
        lock.busy_timeout(Duration::ZERO)?;
        lock.execute_batch("BEGIN EXCLUSIVE")?;
        Ok(lock)
    }

    pub fn open(path: &Path) -> Result<Self> {
        let existing = match fs::File::open(path) {
            Ok(mut file) => {
                let mut header = [0u8; 100];
                file.read_exact(&mut header).context("历史库文件头不完整")?;
                ensure!(header.starts_with(b"SQLite format 3\0"), "历史库文件头无效");
                true
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => false,
            Err(err) => return Err(err.into()),
        };
        let db = Connection::open(path)?;
        db.busy_timeout(Duration::from_millis(150))?;
        if existing {
            let tables: i64 = db.query_row(
                "SELECT count(*) FROM sqlite_schema WHERE type='table' AND name IN ('tasks', 'turns')",
                [],
                |row| row.get(0),
            )?;
            ensure!(tables == 2, "历史库缺少必要的任务记录表");
        }
        db.execute_batch("PRAGMA synchronous=FULL; PRAGMA foreign_keys=ON;")?;
        const SCHEMA_VERSION: i64 = 1;
        if existing {
            let version: i64 = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
            if version == SCHEMA_VERSION {
                return Ok(Self(db));
            }
        }
        db.execute_batch(
            "
            PRAGMA journal_mode=WAL;
            BEGIN IMMEDIATE;
            CREATE TABLE IF NOT EXISTS tasks (
                id INTEGER PRIMARY KEY,
                title TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS turns (
                id INTEGER PRIMARY KEY,
                task_id INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
                data TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS pinned_tasks (
                task_id INTEGER PRIMARY KEY REFERENCES tasks(id) ON DELETE CASCADE
            );
            CREATE TABLE IF NOT EXISTS archived_tasks (
                task_id INTEGER PRIMARY KEY REFERENCES tasks(id) ON DELETE CASCADE
            );
            CREATE TABLE IF NOT EXISTS library_tasks (
                task_id INTEGER PRIMARY KEY REFERENCES tasks(id) ON DELETE CASCADE
            );
            CREATE TABLE IF NOT EXISTS run_memories (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                turn_id INTEGER NOT NULL REFERENCES turns(id) ON DELETE CASCADE,
                source_line INTEGER NOT NULL CHECK(source_line > 0),
                workflow TEXT NOT NULL,
                text TEXT NOT NULL,
                revision INTEGER NOT NULL DEFAULT 1,
                updated_at INTEGER NOT NULL DEFAULT (unixepoch()),
                UNIQUE(turn_id, source_line)
            );
            CREATE INDEX IF NOT EXISTS run_memories_by_workflow ON run_memories(workflow, id);
            CREATE TABLE IF NOT EXISTS run_memory_merges (
                member INTEGER PRIMARY KEY REFERENCES run_memories(id) ON DELETE CASCADE,
                keeper INTEGER NOT NULL REFERENCES run_memories(id) ON DELETE CASCADE,
                CHECK(member <> keeper)
            );
            CREATE INDEX IF NOT EXISTS run_memory_merges_by_keeper ON run_memory_merges(keeper);
            CREATE TRIGGER IF NOT EXISTS run_memory_merge_invalidate
            AFTER UPDATE OF revision, text ON run_memories BEGIN
                DELETE FROM run_memory_merges WHERE member = old.id OR keeper = old.id;
            END;
            CREATE TABLE IF NOT EXISTS schedules (
                id INTEGER PRIMARY KEY,
                input TEXT NOT NULL,
                due_at INTEGER,
                interval_seconds INTEGER NOT NULL CHECK(interval_seconds >= 0),
                enabled INTEGER NOT NULL CHECK(enabled IN (0, 1)),
                last_task INTEGER REFERENCES tasks(id) ON DELETE SET NULL,
                error TEXT
            );
            CREATE INDEX IF NOT EXISTS turns_by_task ON turns(task_id, id);
            CREATE TABLE IF NOT EXISTS schedule_runs (
                turn_id INTEGER PRIMARY KEY REFERENCES turns(id) ON DELETE CASCADE,
                schedule_id INTEGER NOT NULL REFERENCES schedules(id) ON DELETE CASCADE,
                trigger TEXT NOT NULL CHECK(trigger IN ('scheduled', 'manual', 'unknown')),
                started_at INTEGER
            );
            CREATE INDEX IF NOT EXISTS schedule_runs_by_plan ON schedule_runs(schedule_id, turn_id DESC);
            INSERT OR IGNORE INTO schedule_runs(turn_id, schedule_id, trigger)
                SELECT t.id, s.id, 'unknown' FROM schedules AS s JOIN turns AS t
                ON t.id = (SELECT min(id) FROM turns WHERE task_id = s.last_task);
            CREATE TABLE IF NOT EXISTS turn_images (
                turn_id INTEGER NOT NULL REFERENCES turns(id) ON DELETE CASCADE,
                attachment INTEGER NOT NULL,
                data BLOB NOT NULL,
                PRIMARY KEY (turn_id, attachment)
            );
            CREATE TABLE IF NOT EXISTS turn_artifact_images (
                turn_id INTEGER NOT NULL REFERENCES turns(id) ON DELETE CASCADE,
                artifact INTEGER NOT NULL,
                data BLOB NOT NULL,
                PRIMARY KEY (turn_id, artifact)
            );
            CREATE TABLE IF NOT EXISTS turn_texts (
                turn_id INTEGER NOT NULL REFERENCES turns(id) ON DELETE CASCADE,
                attachment INTEGER NOT NULL,
                content TEXT NOT NULL,
                PRIMARY KEY (turn_id, attachment)
            );
            CREATE TABLE IF NOT EXISTS turn_documents (
                turn_id INTEGER NOT NULL REFERENCES turns(id) ON DELETE CASCADE,
                attachment INTEGER NOT NULL,
                format TEXT NOT NULL,
                data BLOB NOT NULL,
                sha256 TEXT,
                PRIMARY KEY (turn_id, attachment)
            );
        ",
        )?;
        knowledge::prepare(&db)?;
        schedule::prepare_timing(&db)?;
        let has_preview_digest: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('turn_documents') WHERE name = 'sha256')",
            [],
            |row| row.get(0),
        )?;
        if !has_preview_digest {
            db.execute_batch("ALTER TABLE turn_documents ADD COLUMN sha256 TEXT;")?;
        }
        let legacy_notifications = Self::legacy_notifications(&db)?;
        if legacy_notifications {
            db.execute_batch("ALTER TABLE run_notifications RENAME TO old_run_notifications;")?;
        }
        db.execute_batch(RUN_NOTIFICATIONS)?;
        if legacy_notifications {
            db.execute_batch(
                "INSERT INTO run_notifications(id, turn_id, created_at)
                    SELECT id, turn_id, completed_at FROM old_run_notifications;
                 DROP TABLE old_run_notifications;",
            )?;
        }
        db.execute_batch("PRAGMA user_version = 1; COMMIT;")?;
        Ok(Self(db))
    }

    pub fn open_read_only(path: &Path) -> Result<Self> {
        let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        db.busy_timeout(Duration::from_millis(150))?;
        let (archive_exists, library_exists, memory_merges_exist): (bool, bool, bool) = db.query_row(
            "SELECT
                EXISTS(SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'archived_tasks'),
                EXISTS(SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'library_tasks'),
                EXISTS(SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'run_memory_merges')",
            [], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        if !archive_exists {
            db.execute_batch("CREATE TEMP TABLE archived_tasks (task_id INTEGER PRIMARY KEY)")?;
        }
        if !library_exists {
            db.execute_batch("CREATE TEMP TABLE library_tasks (task_id INTEGER PRIMARY KEY)")?;
        }
        if !memory_merges_exist {
            db.execute_batch("CREATE TEMP TABLE run_memory_merges (member INTEGER PRIMARY KEY, keeper INTEGER NOT NULL)")?;
        }
        if Self::legacy_notifications(&db)? {
            db.execute_batch(
                "CREATE TEMP VIEW run_notifications AS
                 SELECT id, turn_id, 0 AS question_id, completed_at AS created_at FROM main.run_notifications;",
            )?;
        }
        Ok(Self(db))
    }

    fn legacy_notifications(db: &Connection) -> Result<bool> {
        Ok(db.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('run_notifications') WHERE name = 'completed_at')",
            [],
            |row| row.get(0),
        )?)
    }

    pub fn tasks(&self) -> Result<Vec<Task>> {
        self.task_list(None)
    }

    pub fn task_list(&self, archived: Option<bool>) -> Result<Vec<Task>> {
        self.list_tasks(archived, false)
    }

    pub(crate) fn has_tasks(&self) -> Result<bool> {
        Ok(self
            .0
            .query_row("SELECT EXISTS(SELECT 1 FROM tasks)", [], |row| row.get(0))?)
    }

    pub(crate) fn library_task_list(&self) -> Result<Vec<Task>> {
        self.list_tasks(None, true)
    }

    fn list_tasks(&self, archived: Option<bool>, library_only: bool) -> Result<Vec<Task>> {
        let mut query = self.0.prepare_cached(
            "
            SELECT id, title, pinned_tasks.task_id IS NOT NULL AS pinned
            FROM tasks LEFT JOIN pinned_tasks ON pinned_tasks.task_id = tasks.id
            LEFT JOIN archived_tasks ON archived_tasks.task_id = tasks.id
            WHERE (?1 IS NULL OR (archived_tasks.task_id IS NOT NULL) = ?1)
                AND (NOT ?2 OR tasks.id IN (SELECT task_id FROM library_tasks))
            ORDER BY pinned DESC, (SELECT max(id) FROM turns WHERE task_id = tasks.id) DESC, id DESC
        ",
        )?;
        let rows = query.query_map(params![archived, library_only], |row| {
            Ok(Task {
                id: row.get(0)?,
                title: row.get(1)?,
                pinned: row.get(2)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn rename(&self, task: i64, title: &str) -> Result<()> {
        self.edit_task(task, Some(task_title(title)?), None, None)
    }

    pub fn pin(&self, task: i64, pinned: bool) -> Result<()> {
        self.edit_task(task, None, Some(pinned), None)
    }

    pub(crate) fn archived(&self, task: i64) -> Result<bool> {
        Ok(self.0.query_row(
            "SELECT EXISTS(SELECT 1 FROM archived_tasks WHERE task_id = ?)",
            [task],
            |row| row.get(0),
        )?)
    }

    pub(crate) fn edit_task(
        &self,
        task: i64,
        title: Option<&str>,
        pinned: Option<bool>,
        archived: Option<bool>,
    ) -> Result<()> {
        let tx = self.0.unchecked_transaction()?;
        if let Some(title) = title {
            let changed = tx.execute(
                "UPDATE tasks SET title = ? WHERE id = ?",
                params![title, task],
            )?;
            ensure!(changed == 1, "任务已不可用");
        }
        if let Some(pinned) = pinned {
            tx.execute(
                if pinned {
                    "INSERT OR IGNORE INTO pinned_tasks(task_id) VALUES (?1)"
                } else {
                    "DELETE FROM pinned_tasks WHERE task_id = ?1"
                },
                [task],
            )?;
        }
        if let Some(archived) = archived {
            tx.execute(
                if archived {
                    "INSERT OR IGNORE INTO archived_tasks(task_id) VALUES (?1)"
                } else {
                    "DELETE FROM archived_tasks WHERE task_id = ?1"
                },
                [task],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn library_tasks(&self) -> Result<Vec<i64>> {
        let mut statement = self
            .0
            .prepare("SELECT task_id FROM library_tasks ORDER BY task_id")?;
        let ids = statement.query_map([], |row| row.get(0))?;
        Ok(ids.collect::<rusqlite::Result<_>>()?)
    }

    pub fn set_library_task(&self, task: i64, included: bool) -> Result<()> {
        let sql = if included {
            "INSERT OR IGNORE INTO library_tasks(task_id) VALUES (?1)"
        } else {
            "DELETE FROM library_tasks WHERE task_id = ?1"
        };
        self.0.execute(sql, [task])?;
        Ok(())
    }

    #[cfg(feature = "desktop")]
    pub(crate) fn create_library(
        &mut self,
        instruction: &str,
        attachments: &[Attachment],
    ) -> Result<i64> {
        let tx = self.0.transaction()?;
        let (task, _) = Self::insert_library(&tx, instruction, attachments)?;
        tx.commit()?;
        Ok(task)
    }

    pub(crate) fn validate_library_input<'a>(
        instruction: &'a str,
        attachments: &[Attachment],
    ) -> Result<&'a str> {
        let title = task_title(
            crate::plugins::library_title(instruction).context("请说明要创建的知识库名称")?,
        )?;
        ensure!(
            (1..=MAX_LIBRARY_FILES).contains(&attachments.len()),
            "请选择 1–{MAX_LIBRARY_FILES} 份资料"
        );
        ensure!(
            attachments
                .iter()
                .map(Attachment::storage_bytes)
                .sum::<usize>()
                <= MAX_LIBRARY_BYTES,
            "知识库导入的正文和预览超过 80 MiB"
        );
        for file in attachments {
            ensure!(
                file.text().is_some_and(|text| !text.trim().is_empty()),
                "「{}」没有可检索的正文",
                file.name
            );
        }
        Ok(title)
    }

    fn insert_library(
        tx: &Transaction<'_>,
        instruction: &str,
        attachments: &[Attachment],
    ) -> Result<(i64, Record)> {
        let title = Self::validate_library_input(instruction, attachments)?;
        tx.execute("INSERT INTO tasks(title) VALUES (?)", [title])?;
        let task = tx.last_insert_rowid();
        let turn = Turn {
            prompt: instruction.trim().into(),
            model: String::new(),
            workflow: None,
            workflow_id: None,
            retry_of: None,
            reply_version: None,
            attachments: attachments.iter().map(|file| file.name.clone()).collect(),
            images: Vec::new(),
            documents: Vec::new(),
            reply: format!("已保存 {} 份可检索的资料。", attachments.len()),
            activities: Vec::new(),
            artifacts: Vec::new(),
            status: RunStatus::Complete,
            checkpoint: None,
            interrupted_reply: String::new(),
        };
        let result = Self::insert_turn(tx, Some(task), turn, attachments)?;
        tx.execute("INSERT INTO library_tasks(task_id) VALUES (?)", [task])?;
        Ok(result)
    }

    pub fn library_granted(&self, record: i64) -> Result<bool> {
        Ok(self.0.prepare_cached(
            "SELECT EXISTS (SELECT 1 FROM turns JOIN library_tasks USING (task_id) WHERE turns.id = ?)",
        )?.query_row([record], |row| row.get(0))?)
    }

    pub fn library_text(&self, reference: local_search::Reference) -> Result<String> {
        self.0
            .query_row(
                "SELECT txt.content FROM turn_texts AS txt
             JOIN turns ON turns.id = txt.turn_id
             JOIN library_tasks ON library_tasks.task_id = turns.task_id
             WHERE txt.turn_id = ?1 AND txt.attachment = ?2",
                params![reference.record, i64::try_from(reference.index)?],
                |row| row.get(0),
            )
            .optional()?
            .context("资料不可用或任务已移出资料库")
    }

    pub(crate) fn library_export_snapshot(
        &self,
        task: i64,
        max_text: usize,
    ) -> Result<(String, Vec<(String, String)>)> {
        let tx = self.0.unchecked_transaction()?;
        let title = tx
            .query_row(
                "SELECT tasks.title FROM tasks JOIN library_tasks ON library_tasks.task_id = tasks.id
                 WHERE tasks.id = ?",
                [task],
                |row| row.get(0),
            )
            .optional()?
            .context("任务未加入资料库")?;
        let sources = {
            let mut statement = tx.prepare_cached(
                "SELECT CASE WHEN json_valid(turns.data)
                        THEN json_extract(turns.data, '$.attachments[' || txt.attachment || ']') END,
                        CASE WHEN octet_length(txt.content) <= ?2 THEN txt.content END
                 FROM turns JOIN turn_texts AS txt ON txt.turn_id = turns.id
                 WHERE turns.task_id = ?1 AND txt.attachment >= 0 AND octet_length(txt.content) > 0
                 ORDER BY turns.id, txt.attachment LIMIT ?3",
            )?;
            let mut result = Vec::new();
            let mut bytes = 0;
            let mut count = 0;
            let mut rows = statement.query(params![
                task,
                i64::try_from(max_text)?,
                (MAX_LIBRARY_FILES + 1) as i64,
            ])?;
            while let Some(row) = rows.next()? {
                count += 1;
                ensure!(
                    count <= MAX_LIBRARY_FILES,
                    "网页最多可导出 {MAX_LIBRARY_FILES} 份资料"
                );
                let name: String = row.get::<_, Option<_>>(0)?.context("资料缺少原始文件名")?;
                let text = row
                    .get_ref(1)?
                    .as_str()
                    .context("知识库网页的正文合计不能超过 2 MiB")?;
                if text.trim().is_empty() {
                    continue;
                }
                bytes += text.len();
                ensure!(bytes <= max_text, "知识库网页的正文合计不能超过 2 MiB");
                result.push((name, text.to_owned()));
            }
            result
        };
        tx.commit()?;
        Ok((title, sources))
    }

    pub fn search_library(
        path: &Path,
        query: &local_search::Query,
    ) -> Result<(Vec<local_search::Hit>, bool)> {
        Self::search_library_in(path, query, None)
    }

    pub(crate) fn search_library_in(
        path: &Path,
        query: &local_search::Query,
        task: Option<i64>,
    ) -> Result<(Vec<local_search::Hit>, bool)> {
        let history = Self::open_read_only(path)?;
        let expression = library_index::expression(query.terms())
            .filter(|_| task.is_none() && library_index::prepare(path, &history.0));
        let deadline = Instant::now() + Duration::from_secs(3);
        history
            .0
            .progress_handler(1000, Some(move || Instant::now() >= deadline))?;
        if let Some(expression) = expression.as_deref()
            && let Ok(hits) = history.search_library_candidate(query, Some(expression), task)
        {
            return Ok(hits);
        }
        history.search_library_candidate(query, None, task)
    }

    fn search_library_candidate(
        &self,
        query: &local_search::Query,
        expression: Option<&str>,
        task: Option<i64>,
    ) -> Result<(Vec<local_search::Hit>, bool)> {
        let (candidates, from) = if expression.is_some() {
            (
                format!(
                    "WITH candidates AS MATERIALIZED ({}),",
                    library_index::candidate_query()
                ),
                "candidates JOIN turn_texts AS txt USING (turn_id, attachment)",
            )
        } else {
            ("WITH".into(), "turn_texts AS txt")
        };
        let scope = if task.is_some() {
            "turns.task_id = ?5"
        } else {
            "?5 IS NULL"
        };
        let mut statement = self.0.prepare(&format!("
            {candidates} matches AS (
                SELECT tasks.id AS task, tasks.title AS title, turns.id AS turn,
                    txt.attachment AS attachment, txt.content AS text,
                    CASE WHEN json_valid(turns.data) AND txt.attachment >= 0
                         THEN json_extract(turns.data, '$.attachments[' || txt.attachment || ']') END AS name,
                    docs.format AS format, instr(lower(txt.content), ?1) AS position
                FROM {from}
                JOIN turns ON txt.turn_id = turns.id
                JOIN library_tasks ON turns.task_id = library_tasks.task_id
                JOIN tasks ON tasks.id = library_tasks.task_id
                LEFT JOIN turn_documents AS docs ON docs.turn_id = turns.id AND docs.attachment = txt.attachment
                WHERE {scope}
            )
            SELECT task, title, turn, attachment, name, format, position, text FROM matches
            WHERE position > 0 AND typeof(name) = 'text'
                AND NOT EXISTS (SELECT 1 FROM json_each(?3) AS term WHERE instr(lower(matches.text), term.value) = 0)
            ORDER BY turn DESC, attachment
            LIMIT ?2
        "))?;
        let terms = query.terms();
        let remaining = serde_json::to_string(&terms[1..])?;
        let limit = i64::try_from(query.limit)? + 1;
        let mut rows = statement.query(params![terms[0], limit, remaining, expression, task])?;
        let mut hits = Vec::new();
        while let Some(row) = rows.next().context("查询资料库正文失败")? {
            let format = row.get::<_, Option<String>>(5)?;
            let position = usize::try_from(row.get::<_, i64>(6)?)?;
            let text = row.get_ref(7)?.as_str()?;
            let excerpt = query
                .matching_excerpt(text, position, format.as_deref())
                .context("资料库命中位置无效")?;
            hits.push(local_search::Hit {
                task_id: row.get(0)?,
                task: row.get(1)?,
                file: row.get(4)?,
                reference: local_search::Reference {
                    record: row.get(2)?,
                    index: usize::try_from(row.get::<_, i64>(3)?)?,
                    line: excerpt.line - 1,
                },
                excerpt,
            });
        }
        let truncated = hits.len() > query.limit;
        hits.truncate(query.limit);
        Ok((hits, truncated))
    }

    pub fn search(&self, text: &str, archived: bool) -> Result<Vec<(Task, Option<i64>)>> {
        let mut query = self.0.prepare(&format!("
            WITH readable AS (
                SELECT turns.id, turns.task_id, CASE WHEN json_valid(data) THEN data ELSE '{{}}' END AS data
                FROM turns LEFT JOIN archived_tasks ON archived_tasks.task_id = turns.task_id
                WHERE (archived_tasks.task_id IS NOT NULL) = ?2
            ), matches AS (
                SELECT task_id,
                    max(id) AS latest,
                    max(CASE WHEN {TASK_TEXT_MATCH} THEN id END) AS matched
                FROM readable
                GROUP BY task_id
            )
            SELECT tasks.id, tasks.title, pinned_tasks.task_id IS NOT NULL AS pinned, matches.matched
            FROM tasks LEFT JOIN matches ON tasks.id = matches.task_id
            LEFT JOIN pinned_tasks ON tasks.id = pinned_tasks.task_id
            LEFT JOIN archived_tasks ON archived_tasks.task_id = tasks.id
            WHERE (archived_tasks.task_id IS NOT NULL) = ?2
              AND (matches.matched IS NOT NULL OR instr(lower(tasks.title), lower(?1)) > 0)
            ORDER BY pinned DESC, matches.latest DESC, tasks.id DESC
        "))?;
        let rows = query.query_map(params![text, archived], |row| {
            Ok((
                Task {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    pinned: row.get(2)?,
                },
                row.get(3)?,
            ))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn turns(&self, task: i64) -> Result<Vec<Record>> {
        let (turns, missing) = self.browse_turns(task)?;
        ensure!(missing.is_empty(), "无法读取记录 {missing:?}");
        Ok(turns)
    }

    pub fn browse_turns(&self, task: i64) -> Result<(Vec<Record>, Vec<i64>)> {
        let mut query = self
            .0
            .prepare("SELECT id, data FROM turns WHERE task_id = ? ORDER BY id")?;
        let mut rows = query.query([task])?;
        let mut turns = Vec::new();
        let mut missing = Vec::new();
        while let Some(row) = rows.next()? {
            let id = row.get(0)?;
            let turn = row
                .get::<_, String>(1)
                .ok()
                .and_then(|data| serde_json::from_str(&data).ok());
            match turn {
                Some(turn) => turns.push(Record { id, turn }),
                None => missing.push(id),
            }
        }
        Ok((turns, missing))
    }

    pub fn turn(&self, id: i64) -> Result<Record> {
        let data: String = self
            .0
            .query_row("SELECT data FROM turns WHERE id = ?", [id], |row| {
                row.get(0)
            })
            .with_context(|| format!("找不到记录 {id}"))?;
        Ok(Record {
            id,
            turn: serde_json::from_str(&data).with_context(|| format!("读取记录 {id} 失败"))?,
        })
    }

    #[cfg(feature = "desktop")]
    pub(crate) fn source_task(&self, turn: i64) -> Result<i64> {
        Ok(self
            .0
            .query_row("SELECT task_id FROM turns WHERE id = ?1", [turn], |row| {
                row.get(0)
            })?)
    }

    #[cfg(feature = "desktop")]
    pub(crate) fn comparable_skill_run(
        &self,
        task: i64,
        skill: &str,
        revision: &str,
    ) -> Result<Option<Record>> {
        // ponytail: scan newest first on request. Index skill revisions if large histories make this slow.
        let mut query = self.0.prepare_cached(
            "SELECT t.id, t.data FROM turns AS t
             WHERE t.task_id <> ?1 AND NOT EXISTS (
                 SELECT 1 FROM archived_tasks AS archived WHERE archived.task_id = t.task_id
             ) AND CASE WHEN json_valid(t.data) THEN
                 t.data ->> '$.status' = 'Complete'
                 AND t.data ->> '$.workflow_id' = ?2
                 AND t.data ->> '$.checkpoint.skill_revision' = ?3
             END
             ORDER BY t.id DESC",
        )?;
        let mut rows = query.query(params![task, skill, revision])?;
        while let Some(row) = rows.next()? {
            let data = row.get_ref(1)?.as_str()?;
            if let Ok(turn) = serde_json::from_str::<Turn>(data)
                && turn.completed_skill_reply().is_some()
            {
                return Ok(Some(Record {
                    id: row.get(0)?,
                    turn,
                }));
            }
        }
        Ok(None)
    }

    pub(crate) fn skill_review_candidates(
        &self,
        before: Option<i64>,
        limit: i64,
    ) -> Result<Vec<SkillReviewCandidate>> {
        // ponytail: query history only when the plugin panel opens. Index these fields if large histories make the view slow.
        let mut query = self.0.prepare(
            "WITH eligible AS MATERIALIZED (
                 SELECT id, task_id, data ->> '$.workflow_id' AS skill,
                        data ->> '$.checkpoint.skill_revision' AS revision,
                        json_type(data, '$.status.Failed') IS 'text' AS failed
                 FROM turns WHERE NOT EXISTS (SELECT 1 FROM archived_tasks WHERE archived_tasks.task_id = turns.task_id)
                   AND CASE WHEN json_valid(data) THEN
                       json_type(data, '$.workflow_id') = 'text'
                       AND json_type(data, '$.checkpoint.skill_revision') = 'text'
                       AND (json_type(data, '$.status.Failed') = 'text'
                            OR (data ->> '$.status' = 'Complete' AND length(trim(data ->> '$.reply')) > 0
                                AND coalesce(json_array_length(data, '$.checkpoint.memory_sources'), 0) = 0
                                AND coalesce(json_array_length(data, '$.checkpoint.library_sources'), 0) = 0))
                   END
             ), per_task AS (
                 SELECT max(id) AS id, task_id, skill, revision FROM eligible WHERE NOT failed
                 GROUP BY task_id, skill, revision
             ), ranked AS (
                 SELECT *, row_number() OVER (PARTITION BY skill, revision ORDER BY id DESC) AS rank
                 FROM per_task
             ), candidates AS (
                 SELECT id, task_id, skill, revision, NULL AS other_id, NULL AS other_task FROM eligible WHERE failed
                 UNION ALL
                 SELECT a.id, a.task_id, a.skill, a.revision, b.id, b.task_id
                 FROM ranked a JOIN ranked b USING (skill, revision) WHERE a.rank = 1 AND b.rank = 2
             )
             SELECT c.id, c.task_id, t.title, c.skill, c.revision, c.other_id, c.other_task, other.title
             FROM candidates c JOIN tasks t ON t.id = c.task_id LEFT JOIN tasks other ON other.id = c.other_task
             WHERE (?1 IS NULL OR c.id < ?1) ORDER BY c.id DESC LIMIT ?2",
        )?;
        let mut rows = query.query(params![before, limit])?;
        let mut candidates = Vec::new();
        while let Some(row) = rows.next()? {
            let comparison = match row.get::<_, Option<i64>>(5)? {
                Some(turn) => Some(SkillReviewSource {
                    turn,
                    task: row.get(6)?,
                    title: row.get(7)?,
                }),
                None => None,
            };
            candidates.push(SkillReviewCandidate {
                source: SkillReviewSource {
                    turn: row.get(0)?,
                    task: row.get(1)?,
                    title: row.get(2)?,
                },
                skill: row.get(3)?,
                revision: row.get(4)?,
                comparison,
            });
        }
        Ok(candidates)
    }

    pub(crate) fn latest_turn(&self, task: i64) -> Result<Option<Record>> {
        let row = self
            .0
            .query_row(
                "SELECT id, data FROM turns WHERE task_id = ?1 ORDER BY id DESC LIMIT 1",
                [task],
                |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()?;
        row.map(|(id, data)| {
            Ok(Record {
                id,
                turn: serde_json::from_str(&data).with_context(|| format!("读取记录 {id} 失败"))?,
            })
        })
        .transpose()
    }

    pub fn begin(
        &mut self,
        task: Option<i64>,
        turn: Turn,
        attachments: &[Attachment],
    ) -> Result<(i64, Record)> {
        let tx = self.0.transaction()?;
        let result = Self::insert_turn(&tx, task, turn, attachments)?;
        tx.commit()?;
        Ok(result)
    }

    fn insert_turn(
        tx: &Transaction<'_>,
        task: Option<i64>,
        mut turn: Turn,
        attachments: &[Attachment],
    ) -> Result<(i64, Record)> {
        turn.images = attachments
            .iter()
            .enumerate()
            .filter_map(|(index, file)| file.image().map(|_| index))
            .collect();
        turn.documents = attachments
            .iter()
            .enumerate()
            .filter_map(|(index, file)| file.document.as_ref().map(|_| index))
            .collect();
        let task = match task {
            Some(id) => id,
            None => {
                let mut chars = turn.prompt.chars();
                let mut title: String = chars
                    .by_ref()
                    .take(32)
                    .map(|c| if c.is_whitespace() { ' ' } else { c })
                    .collect();
                if chars.next().is_some() {
                    title.push('…');
                }
                tx.execute("INSERT INTO tasks(title) VALUES (?)", [title])?;
                tx.last_insert_rowid()
            }
        };
        tx.execute(
            "INSERT INTO turns(task_id, data) VALUES (?, ?)",
            params![task, serde_json::to_string(&turn)?],
        )?;
        let id = tx.last_insert_rowid();
        Self::write_artifact_data(tx, id, Self::artifact_data(&turn))?;
        for &index in &turn.images {
            tx.execute(
                "INSERT INTO turn_images(turn_id, attachment, data) VALUES (?, ?, ?)",
                params![id, i64::try_from(index)?, attachments[index].image()],
            )?;
        }
        for (index, attachment) in attachments.iter().enumerate() {
            if let Some(text) = attachment.text() {
                tx.execute(
                    "INSERT INTO turn_texts(turn_id, attachment, content) VALUES (?, ?, ?)",
                    params![id, i64::try_from(index)?, text],
                )?;
            }
            if let Some(format) = attachment.document_format() {
                // An empty blob preserves the source format when only extracted text is retained.
                let preview = attachment
                    .document
                    .as_ref()
                    .map_or(&[][..], |document| document.bytes.as_ref());
                let digest =
                    (!preview.is_empty()).then(|| format!("{:x}", Sha256::digest(preview)));
                tx.execute(
                    "INSERT INTO turn_documents(turn_id, attachment, format, data, sha256) VALUES (?, ?, ?, ?, ?)",
                    params![id, i64::try_from(index)?, format.extension(), preview, digest],
                )?;
            }
        }
        let record = Record { id, turn };
        schedule::link_retry(tx, task, &record)?;
        Ok((task, record))
    }

    pub fn image(&self, turn: i64, index: usize) -> Result<Vec<u8>> {
        self.0
            .query_row(
                "SELECT data FROM turn_images WHERE turn_id = ? AND attachment = ?",
                params![turn, i64::try_from(index)?],
                |row| row.get(0),
            )
            .context("图片预览不可用")
    }

    pub fn text_attachment(&self, turn: i64, index: usize, name: &str) -> Result<String> {
        self.attachment_text(turn, index)?
            .with_context(|| format!("缺少附件「{name}」的正文副本"))
    }

    pub fn attachment_text(&self, turn: i64, index: usize) -> Result<Option<String>> {
        Ok(self
            .0
            .query_row(
                "SELECT content FROM turn_texts WHERE turn_id = ? AND attachment = ?",
                params![turn, i64::try_from(index)?],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub(crate) fn attachment_source(
        &self,
        turn: i64,
        index: usize,
    ) -> Result<Option<(String, Option<DocumentFormat>)>> {
        let source: Option<(String, Option<String>)> = self
            .0
            .query_row(
                "SELECT txt.content, docs.format FROM turn_texts AS txt
                 LEFT JOIN turn_documents AS docs ON docs.turn_id = txt.turn_id AND docs.attachment = txt.attachment
                 WHERE txt.turn_id = ?1 AND txt.attachment = ?2",
                params![turn, i64::try_from(index)?],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        source
            .map(|(text, format)| {
                Ok((
                    text,
                    format.as_deref().map(DocumentFormat::parse).transpose()?,
                ))
            })
            .transpose()
    }

    pub fn has_attachment_text(&self, turn: i64, index: usize) -> Result<bool> {
        Ok(self.0.query_row(
            "SELECT EXISTS (SELECT 1 FROM turn_texts WHERE turn_id = ? AND attachment = ? AND content <> '')",
            params![turn, i64::try_from(index)?],
            |row| row.get(0),
        )?)
    }

    pub fn document(&self, turn: i64, index: usize) -> Result<Document> {
        let (format, data): (String, Vec<u8>) = self
            .0
            .query_row(
                "SELECT format, data FROM turn_documents WHERE turn_id = ? AND attachment = ? AND length(data) > 0",
                params![turn, i64::try_from(index)?],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .context("缺少附件的预览副本")?;
        Document::new(DocumentFormat::parse(&format)?, data)
    }

    pub fn attachment(&self, record: &Record, index: usize) -> Result<Attachment> {
        let name = record
            .turn
            .attachments
            .get(index)
            .context("找不到历史附件")?;
        if record.turn.documents.contains(&index) {
            return Attachment::from_document(
                name.clone(),
                self.document(record.id, index)?,
                self.attachment_text(record.id, index)?,
            );
        }
        if record.turn.images.contains(&index) {
            return Attachment::from_bytes(name.clone(), self.image(record.id, index)?);
        }
        let (text, format) = self
            .attachment_source(record.id, index)?
            .context("缺少历史附件正文")?;
        if let Some(format) = format {
            Attachment::from_document_text(name.clone(), format, text)
        } else {
            Attachment::from_bytes(name.clone(), text.into_bytes())
        }
    }

    pub fn attachments(&self, record: &Record) -> Result<Vec<Attachment>> {
        (0..record.turn.attachments.len())
            .map(|index| self.attachment(record, index))
            .collect()
    }

    pub fn save(&self, record: &Record) -> Result<()> {
        self.save_job_update(record, None).map(drop)
    }

    pub(crate) fn save_job_update(
        &self,
        record: &Record,
        notifications: Option<crate::plugins::notifications::Policy>,
    ) -> Result<bool> {
        let notice = Self::job_notification(&record.turn, notifications)?;
        let mut media = Self::artifact_data(&record.turn).peekable();
        if notice.is_none() && media.peek().is_none() && record.turn.pending_capture().is_none() {
            Self::write_turn(&self.0, record)?;
            return Ok(false);
        }
        let tx = self.0.unchecked_transaction()?;
        Self::write_artifact_data(&tx, record.id, media)?;
        Self::write_turn(&tx, record)?;
        edge_photos::save_tool_request(&tx, record)?;
        let notified = notice
            .map(|id| Self::insert_notification(&tx, record.id, id))
            .transpose()?;
        tx.commit()?;
        Ok(notified.unwrap_or(false))
    }

    fn job_notification(
        turn: &Turn,
        notifications: Option<crate::plugins::notifications::Policy>,
    ) -> Result<Option<i64>> {
        let Some(policy) = notifications else {
            return Ok(None);
        };
        if let Some(question) = turn.question() {
            return Ok(Some(i64::try_from(question.id)?));
        }
        Ok(match turn.status {
            RunStatus::Complete => Some(0),
            RunStatus::Failed(_)
                if policy == crate::plugins::notifications::Policy::IncludeFailures =>
            {
                Some(FAILED_NOTIFICATION_ID)
            }
            _ => None,
        })
    }

    fn artifact_data(turn: &Turn) -> impl Iterator<Item = (usize, &[u8])> {
        turn.artifacts
            .iter()
            .enumerate()
            .filter_map(|(index, artifact)| {
                let payload = artifact.binary()?;
                Some((index, payload.data.as_deref()?))
            })
    }

    fn write_artifact_data<'a>(
        db: &Connection,
        turn: i64,
        media: impl Iterator<Item = (usize, &'a [u8])>,
    ) -> Result<()> {
        for (index, data) in media {
            // The original table name stays compatible with stored image artifacts.
            db.execute(
                "INSERT INTO turn_artifact_images(turn_id, artifact, data) VALUES (?1, ?2, ?3)
                 ON CONFLICT(turn_id, artifact) DO UPDATE SET data = excluded.data",
                params![turn, i64::try_from(index)?, data],
            )?;
        }
        Ok(())
    }

    pub(crate) fn artifact_document(
        &self,
        turn: i64,
        index: usize,
        artifact: &crate::run::Artifact,
    ) -> Result<Option<Document>> {
        if let Some(pdf) = artifact.pdf() {
            return Ok(Some(Document::new(
                DocumentFormat::Pdf,
                self.artifact_blob(turn, index, 0..pdf.length)?,
            )?));
        }
        artifact.document(
            |attachment| self.document(turn, attachment),
            |attachment| self.image(turn, attachment),
        )
    }

    pub(crate) fn artifact_blob(
        &self,
        turn: i64,
        index: usize,
        range: std::ops::Range<usize>,
    ) -> Result<Vec<u8>> {
        let row = self.0.query_row(
            "SELECT rowid FROM turn_artifact_images WHERE turn_id = ?1 AND artifact = ?2",
            params![turn, i64::try_from(index)?],
            |row| row.get(0),
        )?;
        let blob = self
            .0
            .blob_open("main", "turn_artifact_images", "data", row, true)?;
        ensure!(range.end <= blob.len(), "媒体产物的大小与历史记录不符");
        let mut bytes = vec![0; range.len()];
        blob.read_at_exact(&mut bytes, range.start)?;
        Ok(bytes)
    }

    fn insert_notification(db: &Connection, turn: i64, question_id: i64) -> Result<bool> {
        Ok(db.execute(
            "INSERT INTO run_notifications(turn_id, question_id) VALUES (?1, ?2)
             ON CONFLICT(turn_id, question_id) DO NOTHING",
            params![turn, question_id],
        )? == 1)
    }

    pub(crate) fn recent_notifications(&self, pending_only: bool) -> Result<Vec<RunNotification>> {
        let mut query = self.0.prepare_cached(&format!(
            "SELECT turns.task_id, turns.id, tasks.title,
                datetime(n.created_at, 'unixepoch', 'localtime'), n.question_id
             FROM run_notifications AS n JOIN turns ON turns.id = n.turn_id
             JOIN tasks ON tasks.id = turns.task_id
             WHERE CASE WHEN ?1 AND n.question_id NOT IN (0, ?2)
                   THEN ({CURRENT_NOTIFICATION_QUESTION}) ELSE NOT ?1 END
             ORDER BY n.id DESC LIMIT 20",
        ))?;
        Ok(query
            .query_map(params![pending_only, FAILED_NOTIFICATION_ID], |row| {
                let id = row.get::<_, i64>(4)?;
                Ok(RunNotification {
                    task: row.get(0)?,
                    turn: row.get(1)?,
                    title: row.get(2)?,
                    created_at: row.get(3)?,
                    waiting: id > 0 && id != FAILED_NOTIFICATION_ID,
                    failed: id == FAILED_NOTIFICATION_ID,
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn has_run_notification(&self, task: i64, turn: i64) -> Result<bool> {
        Ok(self
            .0
            .prepare_cached(
                "SELECT 1 FROM run_notifications AS n JOIN turns AS t ON t.id = n.turn_id
            WHERE t.task_id = ?1 AND t.id = ?2",
            )?
            .exists(params![task, turn])?)
    }

    fn write_turn(db: &Connection, record: &Record) -> Result<()> {
        let changed = db.execute(
            "UPDATE turns SET data = ? WHERE id = ?",
            params![serde_json::to_string(&record.turn)?, record.id],
        )?;
        ensure!(changed == 1, "记录 {} 已不可用", record.id);
        Ok(())
    }
}

pub(crate) enum RestorePoint {
    Previous(PathBuf),
    Original(PathBuf),
}

impl RestorePoint {
    pub(crate) fn path(&self) -> &Path {
        match self {
            Self::Previous(path) | Self::Original(path) => path,
        }
    }

    #[cfg(feature = "desktop")]
    pub(crate) fn label(&self) -> &'static str {
        match self {
            Self::Previous(_) => "恢复前的历史…",
            Self::Original(_) => "原始历史库…",
        }
    }
}

pub fn atomic_write(path: &Path, data: &[u8]) -> Result<()> {
    let dir = path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(data)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}
