use anyhow::Result;
use rusqlite::{Connection, OpenFlags, TransactionBehavior, params};
use std::{
    collections::BTreeSet,
    path::Path,
    time::{Duration, Instant},
};

const BATCH_BYTES: i64 = 8 * 1024 * 1024;

const INDEX_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS library_index_sources (
        id INTEGER PRIMARY KEY,
        turn_id INTEGER NOT NULL,
        attachment INTEGER NOT NULL,
        UNIQUE(turn_id, attachment),
        FOREIGN KEY(turn_id, attachment) REFERENCES turn_texts(turn_id, attachment) ON DELETE CASCADE
    );
    CREATE VIRTUAL TABLE IF NOT EXISTS library_trigrams USING fts5(
        text, content='', contentless_delete=1, detail=none, tokenize='trigram case_sensitive 1'
    );
    CREATE TRIGGER IF NOT EXISTS library_index_add AFTER INSERT ON library_index_sources BEGIN
        INSERT INTO library_trigrams(rowid, text)
        SELECT new.id, lower(content) FROM turn_texts
        WHERE turn_id = new.turn_id AND attachment = new.attachment;
    END;
    CREATE TRIGGER IF NOT EXISTS library_index_drop AFTER DELETE ON library_index_sources BEGIN
        DELETE FROM library_trigrams WHERE rowid = old.id;
    END;
    CREATE TRIGGER IF NOT EXISTS library_index_revoke AFTER DELETE ON library_tasks BEGIN
        DELETE FROM library_index_sources
        WHERE turn_id IN (SELECT id FROM turns WHERE task_id = old.task_id);
    END;
    CREATE TRIGGER IF NOT EXISTS library_index_invalidate AFTER UPDATE OF content ON turn_texts BEGIN
        DELETE FROM library_index_sources
        WHERE turn_id = old.turn_id AND attachment = old.attachment;
    END;
";

const UNINDEXED: &str = "
    FROM library_tasks
    JOIN turns ON turns.task_id = library_tasks.task_id
    JOIN turn_texts AS txt ON txt.turn_id = turns.id
    LEFT JOIN library_index_sources AS indexed USING (turn_id, attachment)
    WHERE indexed.id IS NULL
";

pub(super) fn candidate_query() -> String {
    format!(
        "SELECT indexed.turn_id, indexed.attachment
         FROM library_trigrams JOIN library_index_sources AS indexed ON indexed.id = library_trigrams.rowid
         WHERE library_trigrams MATCH ?4
         UNION ALL SELECT txt.turn_id, txt.attachment {UNINDEXED}"
    )
}

pub(super) fn expression(terms: &[String]) -> Option<String> {
    let mut grams = BTreeSet::new();
    for term in terms {
        let first: String = term.chars().take(3).collect();
        if first.chars().count() == 3 {
            grams.insert(first);
            let last = term.char_indices().rev().nth(2)?.0;
            grams.insert(term[last..].into());
        }
    }
    (!grams.is_empty()).then(|| {
        grams
            .into_iter()
            .map(|gram| format!("\"{}\"", gram.replace('"', "\"\"")))
            .collect::<Vec<_>>()
            .join(" AND ")
    })
}

pub(super) fn prepare(path: &Path, reader: &Connection) -> bool {
    let exists = reader
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE name = 'library_index_sources')",
            [],
            |row| row.get::<_, bool>(0),
        )
        .unwrap_or(false);
    let missing = !exists
        || reader
            .query_row(
                &format!("SELECT EXISTS(SELECT 1 {UNINDEXED} AND octet_length(txt.content) <= ?1)"),
                [BATCH_BYTES],
                |row| row.get::<_, bool>(0),
            )
            .unwrap_or(false);
    let prepared = missing && index_missing(path, exists).is_ok();
    exists || prepared
}

fn index_missing(path: &Path, exists: bool) -> Result<()> {
    let mut db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    db.busy_timeout(Duration::from_millis(150))?;
    db.execute_batch("PRAGMA foreign_keys=ON")?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if !exists {
        tx.execute_batch(INDEX_SCHEMA)?;
    }
    let pending = {
        let mut query = tx.prepare(&format!(
            "SELECT txt.turn_id, txt.attachment, octet_length(txt.content)
             {UNINDEXED} AND octet_length(txt.content) <= ?1
             ORDER BY txt.turn_id DESC, txt.attachment LIMIT 16",
        ))?;
        let list = query.query_map([BATCH_BYTES], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })?;
        list.collect::<rusqlite::Result<Vec<_>>>()?
    };
    // ponytail: fill one batch per search and scan the unindexed rows. Scan
    // archived texts above the batch budget until background indexing is needed.
    let mut remaining = BATCH_BYTES;
    let deadline = Instant::now() + Duration::from_millis(300);
    for (turn, attachment, size) in pending {
        if size > remaining || Instant::now() >= deadline {
            break;
        }
        tx.execute(
            "INSERT INTO library_index_sources(turn_id, attachment) VALUES (?1, ?2)",
            params![turn, attachment],
        )?;
        remaining -= size;
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
#[test]
fn partial_index_preserves_literal_hits_and_live_grants() -> Result<()> {
    use crate::{
        run::Attachment,
        store::{History, Record},
    };
    use serde_json::json;

    fn add(history: &mut History, task: Option<i64>, body: &str) -> Result<(i64, Record)> {
        let turn = serde_json::from_value(json!({
            "prompt":"质量记录", "model":"local", "reply":"", "status":"Complete",
            "attachments":["notes.txt"], "activities":[], "artifacts":[]
        }))?;
        let attachment = Attachment::from_bytes("notes.txt".into(), body.as_bytes().to_vec())?;
        history.begin(task, turn, &[attachment])
    }

    let profile = tempfile::tempdir()?;
    let path = History::path(profile.path())?;
    let mut history = History::open(&path)?;
    let (task, original) = add(&mut history, None, "第一行\n原件的采购复检编号 Q-71。")?;
    for _ in 0..18 {
        add(
            &mut history,
            Some(task),
            "采购复查记录，重复文字不计入复检编号。",
        )?;
    }
    let (_, large) = add(&mut history, Some(task), "大附件仍可查找。")?;
    history.0.execute(
        "UPDATE turn_texts SET content = content || printf('%.*c', ?2, 'x') WHERE turn_id = ?1",
        params![large.id, BATCH_BYTES],
    )?;
    add(&mut history, None, "未授权的采购复检编号 Q-71。")?;
    history.set_library_task(task, true)?;
    let query = local_search::Query::parse(json!({"keyword":"采购复检编号"}))?;
    let short = local_search::Query::parse(json!({"keyword":"采购"}))?;
    assert!(expression(short.terms()).is_none());
    let grams = expression(query.terms()).unwrap();
    let find = |hits: Vec<local_search::Hit>| {
        hits.into_iter()
            .map(|hit| hit.reference.record)
            .collect::<Vec<_>>()
    };

    let (hits, _) = History::search_library(&path, &query)?;
    assert_eq!(hits[0].reference.line, 1);
    assert_eq!(find(hits), [original.id]);
    let indexed = |turn_id| {
        history.0.query_row(
            "SELECT EXISTS(SELECT 1 FROM library_index_sources WHERE turn_id = ?1)",
            [turn_id],
            |row| row.get::<_, bool>(0),
        )
    };
    assert!(!indexed(original.id)?);
    let (indexed_hits, _) = history.search_library_candidate(&query, Some(&grams), None)?;
    assert_eq!(find(indexed_hits), [original.id]);
    assert_eq!(
        find(History::search_library(&path, &query)?.0),
        [original.id]
    );
    assert!(indexed(original.id)?);
    assert!(!indexed(large.id)?);
    let large_query = local_search::Query::parse(json!({"keyword":"大附件仍可查找"}))?;
    assert_eq!(
        find(History::search_library(&path, &large_query)?.0),
        [large.id]
    );

    let (_, newer) = add(&mut history, Some(task), "复核采购复检编号 Q-71。")?;
    let (hits, _) = history.search_library_candidate(&query, Some(&grams), None)?;
    assert_eq!(find(hits), [newer.id, original.id]);
    history.set_library_task(task, false)?;
    assert!(!history.0.query_row(
        "SELECT EXISTS(SELECT 1 FROM library_index_sources)",
        [],
        |row| row.get::<_, bool>(0)
    )?);
    assert!(History::search_library(&path, &short)?.0.is_empty());
    assert!(History::search_library(&path, &query)?.0.is_empty());
    history.set_library_task(task, true)?;
    assert_eq!(
        find(History::search_library(&path, &query)?.0),
        [newer.id, original.id]
    );
    Ok(())
}
