use super::{History, index_writer};
use crate::plugins::embedding::{Semantic, cosine};
use anyhow::{Context, Result, ensure};
use local_search::{Hit, Reference};
use rusqlite::{Connection, TransactionBehavior, params};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

const CHUNK_BYTES: usize = 1200;
const BATCH: usize = 24;

const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS library_semantic_vectors (
        turn_id INTEGER NOT NULL,
        attachment INTEGER NOT NULL,
        model_key TEXT NOT NULL,
        end_byte INTEGER NOT NULL,
        anchor_byte INTEGER NOT NULL,
        vector BLOB,
        PRIMARY KEY (turn_id, attachment, model_key, end_byte),
        FOREIGN KEY(turn_id, attachment) REFERENCES turn_texts(turn_id, attachment) ON DELETE CASCADE
    );
    CREATE INDEX IF NOT EXISTS library_semantic_by_model ON library_semantic_vectors(model_key);
    CREATE TRIGGER IF NOT EXISTS library_semantic_revoke AFTER DELETE ON library_tasks BEGIN
        DELETE FROM library_semantic_vectors
        WHERE turn_id IN (SELECT id FROM turns WHERE task_id = old.task_id);
    END;
    CREATE TRIGGER IF NOT EXISTS library_semantic_invalidate AFTER UPDATE OF content ON turn_texts BEGIN
        DELETE FROM library_semantic_vectors
        WHERE turn_id = old.turn_id AND attachment = old.attachment;
    END;
";

const PENDING: &str = "
    WITH sources AS MATERIALIZED (
        SELECT txt.rowid AS source, txt.turn_id, txt.attachment,
            octet_length(txt.content) AS bytes,
            coalesce((SELECT max(end_byte) FROM library_semantic_vectors AS v
                WHERE v.turn_id = txt.turn_id AND v.attachment = txt.attachment AND v.model_key = ?1), 0) AS cursor
        FROM library_tasks JOIN turns ON turns.task_id = library_tasks.task_id
        JOIN turn_texts AS txt ON txt.turn_id = turns.id
        WHERE (?2 IS NULL OR turns.task_id = ?2)
    )
    SELECT source, turn_id, attachment, bytes, cursor FROM sources WHERE cursor < bytes
";

pub(crate) struct Query {
    literal: local_search::Query,
    pub semantic: bool,
    pub task: Option<i64>,
}

impl Query {
    pub(crate) fn from_text(text: &str, limit: usize) -> Result<Self> {
        let text = text.trim();
        let semantic_phrase = text
            .strip_prefix("按含义检索：")
            .or_else(|| text.strip_prefix("按含义检索:"));
        let literal = local_search::Query::from_text(semantic_phrase.unwrap_or(text), limit)?;
        ensure!(
            semantic_phrase.is_none() || literal.terms().len() == 1,
            "按含义检索需要一段查询文本"
        );
        Ok(Self {
            literal,
            semantic: semantic_phrase.is_some(),
            task: None,
        })
    }

    pub(crate) fn parse(mut input: Value) -> Result<Self> {
        let object = input.as_object_mut().context("资料检索参数无效")?;
        if let Some(text) = object.remove("text") {
            ensure!(object.is_empty(), "text 需要单独提交");
            return Self::from_text(text.as_str().context("请提供一段查询文本")?, 5);
        }
        let semantic = object
            .remove("semantic")
            .map(serde_json::from_value)
            .transpose()?
            .unwrap_or(false);
        ensure!(
            !semantic || object.contains_key("keyword"),
            "语义检索需要一个 keyword 查询"
        );
        Ok(Self {
            literal: local_search::Query::parse(input)?,
            semantic,
            task: None,
        })
    }
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Status {
    Ready,
    Indexing,
    Unavailable,
}

pub(crate) struct Results {
    pub hits: Vec<Hit>,
    pub truncated: bool,
    pub semantic: Option<Status>,
}

pub(crate) async fn search(
    path: PathBuf,
    query: Query,
    backend: Option<Arc<Semantic>>,
) -> Result<Results> {
    ensure!(
        !query.semantic || backend.is_some(),
        "本地资料检索未配置语义后端"
    );
    let phrase = query.semantic.then(|| query.literal.terms()[0].clone());
    let limit = query.literal.limit;
    let task = query.task;
    let literal_path = path.clone();
    let (hits, truncated) = tokio::task::spawn_blocking(move || {
        if let Some(task) = task {
            History::search_library_in(&literal_path, &query.literal, Some(task))
        } else {
            History::search_library(&literal_path, &query.literal)
        }
    })
    .await??;
    let mut results = Results {
        hits,
        truncated,
        semantic: None,
    };
    if let (Some(phrase), Some(backend)) = (phrase, backend) {
        match expand(path, backend, &phrase, &results.hits, limit, task).await {
            Ok((new, more, pending)) => {
                results.hits.extend(new);
                results.truncated |= more;
                results.semantic = Some(if pending {
                    Status::Indexing
                } else {
                    Status::Ready
                });
            }
            Err(_) => results.semantic = Some(Status::Unavailable),
        }
    }
    Ok(results)
}

struct Chunk {
    turn: i64,
    attachment: i64,
    start: usize,
    text: String,
}

async fn expand(
    path: PathBuf,
    backend: Arc<Semantic>,
    phrase: &str,
    exact: &[Hit],
    limit: usize,
    task: Option<i64>,
) -> Result<(Vec<Hit>, bool, bool)> {
    let (endpoint, model, _) = backend.identity();
    let key = format!(
        "{:x}",
        Sha256::digest(format!("library-line-v1\n{endpoint}\n{model}"))
    );
    let chunks = {
        let (path, key) = (path.clone(), key.clone());
        tokio::task::spawn_blocking(move || pending(&path, &key, task)).await??
    };
    let input: Vec<_> = std::iter::once(phrase)
        .chain(
            chunks
                .iter()
                .map(|part| part.text.trim())
                .filter(|text| !text.is_empty()),
        )
        .collect();
    let mut vectors = backend.embed(&input).await?.into_iter();
    let query = vectors.next().context("缺少查询向量")?;
    let exact: Vec<_> = exact
        .iter()
        .map(|hit| (hit.reference.record, hit.reference.index as i64))
        .collect();
    let threshold = backend.minimum_similarity();
    tokio::task::spawn_blocking(move || {
        let mut db = index_writer(&path)?;
        publish(&mut db, &key, chunks, &mut vectors, query.len() * 4)?;
        let snapshot = db.transaction()?;
        let deadline = Instant::now() + Duration::from_secs(3);
        snapshot.progress_handler(1000, Some(move || Instant::now() >= deadline))?;
        let (hits, more) = rank(
            &snapshot,
            &key,
            &query,
            threshold,
            &exact,
            limit.saturating_sub(exact.len()),
            task,
            deadline,
        )?;
        let pending = snapshot
            .prepare(&format!("{PENDING} LIMIT 1"))?
            .exists(params![key, task])?;
        Ok((hits, more, pending))
    })
    .await?
}

fn pending(path: &Path, key: &str, task: Option<i64>) -> Result<Vec<Chunk>> {
    let mut db = index_writer(path)?;
    if !db
        .prepare("SELECT 1 FROM sqlite_schema WHERE name = 'library_semantic_vectors'")?
        .exists([])?
    {
        let setup = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        setup.execute_batch(SCHEMA)?;
        setup.commit()?;
    }
    let snapshot = db.transaction()?;
    let mut statement = snapshot.prepare(&format!(
        "{PENDING} ORDER BY turn_id DESC, attachment LIMIT {BATCH}"
    ))?;
    let docs = statement
        .query_map(params![key, task], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, i64>(4)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let per_doc = BATCH.div_ceil(docs.len().max(1));
    let mut batch = Vec::new();
    for (rowid, turn, attachment, bytes, cursor) in docs {
        if batch.len() == BATCH {
            break;
        }
        let cursor = usize::try_from(cursor)?;
        let bytes = usize::try_from(bytes)?;
        let data = snapshot.blob_open("main", "turn_texts", "content", rowid, true)?;
        let mut buffer = vec![0; (bytes - cursor).min(CHUNK_BYTES * per_doc + 4)];
        data.read_at_exact(&mut buffer, cursor)?;
        let text = std::str::from_utf8(&buffer).or_else(|err| {
            if err.error_len().is_none() && cursor + buffer.len() < bytes {
                std::str::from_utf8(&buffer[..err.valid_up_to()])
            } else {
                Err(err)
            }
        })?;
        let mut start = 0;
        for _ in 0..per_doc.min(BATCH - batch.len()) {
            let remaining = &text[start..];
            if remaining.is_empty() {
                break;
            }
            let mut end = remaining.len().min(CHUNK_BYTES);
            while !remaining.is_char_boundary(end) {
                end -= 1;
            }
            let end = remaining[..end]
                .find('\n')
                .map_or(end, |newline| newline + 1);
            batch.push(Chunk {
                turn,
                attachment,
                start: cursor + start,
                text: remaining[..end].to_owned(),
            });
            start += end;
        }
    }
    Ok(batch)
}

fn publish(
    db: &mut Connection,
    key: &str,
    chunks: Vec<Chunk>,
    vectors: &mut impl Iterator<Item = Vec<f32>>,
    dim_bytes: usize,
) -> Result<()> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if tx.prepare("SELECT 1 FROM library_semantic_vectors WHERE model_key = ?1 AND vector IS NOT NULL AND length(vector) != ?2 LIMIT 1")?
        .exists(params![key, i64::try_from(dim_bytes)?])? {
        tx.execute("DELETE FROM library_semantic_vectors WHERE model_key = ?1", [key])?;
    }
    {
        let mut insert = tx.prepare("
            INSERT INTO library_semantic_vectors (turn_id, attachment, model_key, end_byte, anchor_byte, vector)
            SELECT ?1, ?2, ?3, ?5, ?6, ?7
            WHERE coalesce((SELECT max(end_byte) FROM library_semantic_vectors WHERE turn_id = ?1 AND attachment = ?2 AND model_key = ?3), 0) = ?4
              AND EXISTS (SELECT 1 FROM turn_texts AS txt JOIN turns ON turns.id = txt.turn_id
                JOIN library_tasks ON library_tasks.task_id = turns.task_id
                WHERE txt.turn_id = ?1 AND txt.attachment = ?2
                  AND substr(CAST(txt.content AS BLOB), ?4 + 1, ?5 - ?4) = ?8)")?;
        for chunk in chunks {
            let trimmed = chunk.text.trim_start();
            let anchor = chunk.start + chunk.text.len() - trimmed.len();
            let vector = if trimmed.is_empty() {
                None
            } else {
                Some(
                    vectors
                        .next()
                        .context("缺少资料段落向量")?
                        .into_iter()
                        .flat_map(f32::to_le_bytes)
                        .collect::<Vec<_>>(),
                )
            };
            insert.execute(params![
                chunk.turn,
                chunk.attachment,
                key,
                i64::try_from(chunk.start)?,
                i64::try_from(chunk.start + chunk.text.len())?,
                i64::try_from(anchor)?,
                vector,
                chunk.text.as_bytes()
            ])?;
        }
    }
    tx.commit()?;
    Ok(())
}

fn rank(
    db: &Connection,
    key: &str,
    query: &[f32],
    threshold: f64,
    exact: &[(i64, i64)],
    limit: usize,
    task: Option<i64>,
    deadline: Instant,
) -> Result<(Vec<Hit>, bool)> {
    // ponytail: exact cosine scan over cached chunks. Add a vector index when real libraries outgrow this pass.
    let mut statement = db.prepare(
        "
        SELECT v.turn_id, v.attachment, v.anchor_byte, v.vector
        FROM library_semantic_vectors AS v JOIN turns ON turns.id = v.turn_id
        JOIN library_tasks ON library_tasks.task_id = turns.task_id
        WHERE v.model_key = ?1 AND length(v.vector) = ?2 AND (?3 IS NULL OR turns.task_id = ?3)",
    )?;
    let mut rows = statement.query(params![key, i64::try_from(query.len() * 4)?, task])?;
    let mut best: HashMap<(i64, i64), (f64, usize)> = HashMap::new();
    while let Some(row) = rows.next()? {
        ensure!(Instant::now() < deadline, "语义检索扫描超时");
        let id = (row.get(0)?, row.get(1)?);
        if exact.contains(&id) {
            continue;
        }
        let blob = row.get_ref(3)?.as_blob()?;
        let values = blob
            .chunks_exact(4)
            .map(|value| f32::from_le_bytes([value[0], value[1], value[2], value[3]]));
        if let Some(score) = cosine(query, values)
            && score >= threshold
        {
            let anchor = usize::try_from(row.get::<_, i64>(2)?)?;
            let entry = best.entry(id).or_insert((score, anchor));
            if score > entry.0 || (score == entry.0 && anchor < entry.1) {
                *entry = (score, anchor);
            }
        }
    }
    let mut ranked: Vec<_> = best.into_iter().collect();
    ranked.sort_unstable_by(|a, b| {
        b.1.0
            .total_cmp(&a.1.0)
            .then_with(|| b.0.0.cmp(&a.0.0))
            .then_with(|| a.0.1.cmp(&b.0.1))
    });
    let truncated = ranked.len() > limit;
    let mut source = db.prepare("
        SELECT tasks.id, tasks.title, json_extract(turns.data, '$.attachments[' || txt.attachment || ']'), txt.content, docs.format
        FROM turn_texts AS txt JOIN turns ON turns.id = txt.turn_id
        JOIN library_tasks ON library_tasks.task_id = turns.task_id
        JOIN tasks ON tasks.id = turns.task_id
        LEFT JOIN turn_documents AS docs ON docs.turn_id = txt.turn_id AND docs.attachment = txt.attachment
        WHERE txt.turn_id = ?1 AND txt.attachment = ?2 AND json_valid(turns.data) AND txt.attachment >= 0")?;
    let mut hits = Vec::new();
    for ((record, index), (_, anchor)) in ranked.into_iter().take(limit) {
        let mut rows = source.query(params![record, index])?;
        if let Some(row) = rows.next()?
            && let Some(file) = row.get::<_, Option<String>>(2)?
            && let Some(excerpt) = local_search::excerpt_at(
                row.get_ref(3)?.as_str()?,
                anchor,
                row.get::<_, Option<String>>(4)?.as_deref(),
            )
        {
            hits.push(Hit {
                task_id: row.get(0)?,
                task: row.get(1)?,
                file,
                reference: Reference {
                    record,
                    index: usize::try_from(index)?,
                    line: excerpt.line - 1,
                },
                excerpt,
            });
        }
    }
    Ok((hits, truncated))
}
