use super::Draft;
use crate::run::{
    Attachment, Document, DocumentFormat, MAX_ATTACHMENTS, MAX_DOCUMENT_PREVIEW, MAX_IMAGE,
    MAX_LOCAL_TEXT,
};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const SAVE_INTERVAL: Duration = Duration::from_millis(450);
const DB_WAIT: Duration = Duration::from_millis(150);

type Key = Option<i64>;

struct Change {
    key: Key,
    draft: Option<Draft>,
    replace_files: bool,
}

pub(super) struct State {
    pub(super) enabled: bool,
    path: PathBuf,
    // A visited key needs a baseline even after its draft has been sent or cleared.
    saved: BTreeMap<Key, Option<Draft>>,
    next_save: Option<Instant>,
    job: Option<JoinHandle<Result<Vec<Change>>>>,
}

impl Draft {
    pub(super) fn has_content(&self) -> bool {
        !self.text.is_empty() || !self.attachments.is_empty()
    }

    fn same_files(&self, other: &Self) -> bool {
        self.attachments
            .iter()
            .map(|file| file.id)
            .eq(other.attachments.iter().map(|file| file.id))
    }

    fn same_text(&self, other: &Self) -> bool {
        self.text == other.text
            && self.workflow == other.workflow
            && self.generic == other.generic
            && self.goal == other.goal
    }
}

impl State {
    pub(super) fn new(history: &Path, enabled: bool) -> Self {
        Self {
            enabled,
            path: history.with_extension("drafts.sqlite3"),
            saved: BTreeMap::new(),
            next_save: None,
            job: None,
        }
    }

    pub(super) fn load(&mut self, key: Key) -> Result<Option<Draft>> {
        if !self.enabled || self.saved.contains_key(&key) {
            return Ok(None);
        }
        // ponytail: reopen only the selected draft. Move cold attachment loads to the
        // background if native previews make switching tasks slow.
        let draft = if self.path.try_exists()? {
            read(&self.path, key)?
        } else {
            None
        };
        self.saved.insert(key, draft.clone());
        Ok(draft)
    }

    fn changes<'a>(
        &'a self,
        selected: Key,
        draft: &'a Draft,
        drafts: &'a BTreeMap<Key, Draft>,
    ) -> impl Iterator<Item = (Key, Option<&'a Draft>, bool)> {
        let present = std::iter::once((selected, draft))
            .chain(
                drafts
                    .iter()
                    .filter_map(move |(&key, draft)| (key != selected).then_some((key, draft))),
            )
            .map(|(key, draft)| (key, draft.has_content().then_some(draft)));
        let removed = self.saved.keys().filter_map(move |&key| {
            (key != selected && !drafts.contains_key(&key)).then_some((key, None))
        });
        present.chain(removed).filter_map(move |(key, current)| {
            let previous = self.saved.get(&key).and_then(Option::as_ref);
            match (previous, current) {
                (Some(previous), Some(current)) => {
                    let changed_files = !previous.same_files(current);
                    (changed_files || !previous.same_text(current)).then_some((
                        key,
                        Some(current),
                        changed_files,
                    ))
                }
                (None, None) => None,
                _ => Some((key, current, true)),
            }
        })
    }

    fn batch(&self, selected: Key, draft: &Draft, drafts: &BTreeMap<Key, Draft>) -> Vec<Change> {
        self.changes(selected, draft, drafts)
            .map(|(key, draft, replace_files)| Change {
                key,
                draft: draft.cloned(),
                replace_files,
            })
            .collect()
    }

    fn mark_saved(&mut self, changes: Vec<Change>) {
        self.saved
            .extend(changes.into_iter().map(|change| (change.key, change.draft)));
    }

    fn finish_save(&mut self) -> Result<()> {
        if let Some(job) = self.job.take() {
            let saved = job
                .join()
                .map_err(|_| anyhow::anyhow!("草稿保存线程已中断"))??;
            self.mark_saved(saved);
        }
        Ok(())
    }

    pub(super) fn poll(
        &mut self,
        selected: Key,
        draft: &Draft,
        drafts: &BTreeMap<Key, Draft>,
    ) -> Result<Option<Duration>> {
        if let Some(job) = &self.job {
            if !job.is_finished() {
                return Ok(Some(SAVE_INTERVAL));
            }
            self.finish_save()?;
        }
        if !self.enabled {
            self.next_save = None;
            return Ok(None);
        }
        let (dirty, removed) = {
            let mut changes = self.changes(selected, draft, drafts);
            let first = changes.next();
            let removed = first.is_some_and(|(_, draft, _)| draft.is_none())
                || changes.any(|(_, draft, _)| draft.is_none());
            (first.is_some(), removed)
        };
        if !dirty {
            self.next_save = None;
            return Ok(None);
        }

        let now = Instant::now();
        let due = *self.next_save.get_or_insert(now + SAVE_INTERVAL);
        if !removed && now < due {
            return Ok(Some(due - now));
        }
        self.next_save = None;
        let path = self.path.clone();
        let batch = self.batch(selected, draft, drafts);
        self.job = Some(thread::Builder::new().spawn(move || {
            write(&path, &batch)?;
            Ok(batch)
        })?);
        Ok(Some(SAVE_INTERVAL))
    }

    pub(super) fn flush(
        &mut self,
        selected: Key,
        draft: &Draft,
        drafts: &BTreeMap<Key, Draft>,
    ) -> Result<()> {
        self.finish_save()?;
        if self.enabled {
            let batch = self.batch(selected, draft, drafts);
            if !batch.is_empty() {
                write(&self.path, &batch)?;
                self.mark_saved(batch);
            }
        }
        Ok(())
    }
}

fn write(path: &Path, batch: &[Change]) -> Result<()> {
    let mut db = Connection::open(path)?;
    db.busy_timeout(DB_WAIT)?;
    db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;
    let tx = db.transaction()?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS drafts (
             task INTEGER PRIMARY KEY, prompt TEXT NOT NULL, workflow TEXT,
             generic INTEGER NOT NULL, goal INTEGER NOT NULL
         );
         CREATE TABLE IF NOT EXISTS draft_files (
             task INTEGER NOT NULL REFERENCES drafts(task) ON DELETE CASCADE,
             position INTEGER NOT NULL, name TEXT NOT NULL, format TEXT,
             text TEXT, image BLOB, document BLOB, PRIMARY KEY(task, position)
         );",
    )?;
    for change in batch {
        let key = change.key.unwrap_or(0);
        let Some(draft) = &change.draft else {
            tx.execute("DELETE FROM drafts WHERE task = ?", [key])?;
            continue;
        };
        tx.execute(
            "INSERT INTO drafts VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT(task) DO UPDATE SET
             prompt = excluded.prompt, workflow = excluded.workflow,
             generic = excluded.generic, goal = excluded.goal",
            params![key, draft.text, draft.workflow, draft.generic, draft.goal],
        )?;
        if change.replace_files {
            tx.execute("DELETE FROM draft_files WHERE task = ?", [key])?;
            for (position, file) in draft.attachments.iter().enumerate() {
                tx.execute(
                    "INSERT INTO draft_files VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        key,
                        i64::try_from(position)?,
                        file.name,
                        file.document_format().map(DocumentFormat::extension),
                        file.text(),
                        file.image(),
                        file.document
                            .as_ref()
                            .map(|document| document.bytes.as_ref()),
                    ],
                )?;
            }
        }
    }
    tx.commit()?;
    Ok(())
}

fn read(path: &Path, key: Key) -> Result<Option<Draft>> {
    let mut db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.busy_timeout(DB_WAIT)?;
    let tx = db.transaction()?;
    let initialized = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'drafts')",
        [],
        |row| row.get::<_, bool>(0),
    )?;
    if !initialized {
        return Ok(None);
    }
    let key = key.unwrap_or(0);
    let Some(mut draft) = tx
        .query_row(
            "SELECT prompt, workflow, generic, goal FROM drafts WHERE task = ?",
            [key],
            |row| {
                Ok(Draft {
                    text: row.get(0)?,
                    workflow: row.get(1)?,
                    generic: row.get(2)?,
                    goal: row.get(3)?,
                    ..Draft::default()
                })
            },
        )
        .optional()?
    else {
        return Ok(None);
    };
    let mut files = tx.prepare(
        "SELECT name, format, text, image, document
         FROM draft_files WHERE task = ? ORDER BY position LIMIT ?",
    )?;
    let mut rows = files.query(params![key, i64::try_from(MAX_ATTACHMENTS + 1)?])?;
    while let Some(row) = rows.next()? {
        ensure!(
            draft.attachments.len() < MAX_ATTACHMENTS,
            "草稿附件数量超限"
        );
        // Check existing attachment budgets before copying SQLite blobs.
        ensure!(
            row.get_ref(2)?
                .as_str_or_null()?
                .is_none_or(|text| text.len() <= MAX_LOCAL_TEXT)
                && row
                    .get_ref(3)?
                    .as_blob_or_null()?
                    .is_none_or(|image| image.len() <= MAX_IMAGE)
                && row
                    .get_ref(4)?
                    .as_blob_or_null()?
                    .is_none_or(|doc| doc.len() as u64 <= MAX_DOCUMENT_PREVIEW),
            "草稿附件超过本地读取预算"
        );
        let name: String = row.get(0)?;
        let format = row
            .get::<_, Option<String>>(1)?
            .as_deref()
            .map(DocumentFormat::parse)
            .transpose()?;
        let text: Option<String> = row.get(2)?;
        let file = match (
            row.get::<_, Option<Vec<u8>>>(3)?,
            row.get::<_, Option<Vec<u8>>>(4)?,
            format,
        ) {
            (Some(image), None, None) if text.is_none() => Attachment::from_bytes(name, image),
            (None, Some(bytes), Some(format)) => {
                Attachment::from_document(name, Document::new(format, bytes)?, text)
            }
            (None, None, Some(format)) => {
                Attachment::from_document_text(name, format, text.context("缺少草稿附件正文")?)
            }
            (None, None, None) => {
                Attachment::from_bytes(name, text.context("缺少草稿附件正文")?.into_bytes())
            }
            _ => anyhow::bail!("草稿附件类型记录损坏"),
        }?;
        draft.attachments.push(file);
    }
    Ok(Some(draft))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{run::Turn, ui::App};
    use std::{fs, io::Cursor};

    #[test]
    fn local_composer_recovers_only_unsent_drafts_and_keeps_attachment_bytes() -> Result<()> {
        let root = tempfile::tempdir()?;
        let mut app = App::open(root.path().into())?;
        app.draft.text = "未开启恢复".into();
        app.save_drafts()?;
        let db_path = app.draft_recovery.path.clone();
        assert!(!db_path.exists());

        let plugin = root.path().join("plugins/desktop-drafts");
        fs::create_dir_all(&plugin)?;
        fs::write(
            plugin.join("desktop-drafts.toml"),
            include_str!("../../../../examples/desktop-drafts/desktop-drafts.toml"),
        )?;
        app.reload_plugins();
        assert!(app.draft_recovery.enabled);
        let completed = |prompt: &str| -> Result<Turn> {
            Ok(serde_json::from_value(serde_json::json!({
                "prompt": prompt, "model": "local", "attachments": [], "reply": "已完成",
                "activities": [], "artifacts": [], "status": "Complete"
            }))?)
        };
        let (task, _) = app.history.begin(None, completed("已有任务")?, &[])?;
        app.draft.text = "新任务草稿".into();
        app.select(Some(task));
        app.draft.text = "第一版问题".into();
        app.draft.workflow = Some("conversation-reply".into());
        app.draft.consultation = Some("authority-scope".into());

        let mut png = Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(2, 2).write_to(&mut png, image::ImageFormat::Png)?;
        let png = png.into_inner();
        let pdf = "%PDF-1.7\n测试 PDF".as_bytes().to_vec();
        app.draft.attachments = vec![
            Attachment::from_bytes("图片.png".into(), png.clone())?,
            Attachment::from_document(
                "记录.pdf".into(),
                Document::new(DocumentFormat::Pdf, pdf.clone())?,
                Some("试样 K7 周二复检".into()),
            )?,
            Attachment::from_document_text(
                "数据.xlsx".into(),
                DocumentFormat::Xlsx,
                "数量\t2".into(),
            )?,
        ];
        app.save_drafts()?;

        let db = Connection::open(&db_path)?;
        db.execute_batch(
            "CREATE TRIGGER retain_files BEFORE DELETE ON draft_files
             BEGIN SELECT RAISE(ABORT, 'unexpected attachment rewrite'); END;",
        )?;
        app.draft.text = "修订后的问题".into();
        app.draft_recovery.next_save = Some(Instant::now());
        app.draft_recovery
            .poll(app.selected, &app.draft, &app.drafts)?;
        assert!(app.draft_recovery.job.is_some());
        app.draft_recovery.finish_save()?;
        db.execute_batch("DROP TRIGGER retain_files;")?;
        drop(db);
        drop(app);

        let mut app = App::open(root.path().into())?;
        assert_eq!(app.draft.text, "新任务草稿");
        app.select(Some(task));
        assert_eq!(app.draft.text, "修订后的问题");
        assert_eq!(app.draft.workflow.as_deref(), Some("conversation-reply"));
        assert!(app.draft.consultation.is_none());
        let files = &app.draft.attachments;
        assert_eq!(files[0].image(), Some(png.as_slice()));
        assert_eq!(
            files[1].document.as_ref().unwrap().bytes.as_ref(),
            pdf.as_slice()
        );
        assert_eq!(files[1].text(), Some("试样 K7 周二复检"));
        assert_eq!(files[2].document_format(), Some(DocumentFormat::Xlsx));
        assert_eq!(files[2].text(), Some("数量\t2"));

        app.new_task();
        app.finish_native_file(None, &[], &[], "保存", completed("新任务草稿"));
        assert!(app.selected.is_some() && !app.draft.has_content());
        let ctx = eframe::egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| app.handle_window_close(ctx));
        drop(app);

        let mut app = App::open(root.path().into())?;
        assert!(!app.draft.has_content());
        app.select(Some(task));
        assert_eq!(app.draft.text, "修订后的问题");
        Ok(())
    }
}
