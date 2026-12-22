use super::{History, OptionalExtension, Result, RunStatus, index_writer, params};
use crate::plugins::embedding::{Semantic, cosine};
use anyhow::{Context, ensure};
use rusqlite::{Connection, Row, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    time::{Duration, Instant},
};

pub(crate) mod longmemeval;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub(crate) struct MemoryRef {
    pub id: i64,
    pub revision: i64,
}

impl MemoryRef {
    pub(crate) fn parse(uri: &str) -> Option<Self> {
        let (id, revision) = uri.strip_prefix("mocon-memory:")?.split_once('/')?;
        let positive = |part: &str| {
            if !part.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            part.parse::<i64>().ok().filter(|&value| value > 0)
        };
        Some(Self {
            id: positive(id)?,
            revision: positive(revision)?,
        })
    }

    pub(crate) fn uri(self) -> String {
        format!("mocon-memory:{}/{}", self.id, self.revision)
    }
}

#[derive(Serialize)]
pub(crate) struct Memory {
    pub reference: MemoryRef,
    pub workflow: String,
    pub turn: i64,
    pub task: i64,
    pub title: String,
    pub line: usize,
    pub text: String,
    pub updated_at: i64,
    pub merged_into: Option<i64>,
}

pub(crate) struct Candidate {
    pub turn: i64,
    #[cfg(feature = "desktop")]
    pub task: i64,
    pub title: String,
    pub workflow: String,
    pub line: usize,
    pub excerpt: String,
}

pub(crate) struct Candidates {
    pub entries: Vec<Candidate>,
    pub next_before: Option<i64>,
}

pub(crate) fn candidate_phrase(phrase: &str) -> Result<String> {
    let phrase = phrase.trim();
    ensure!(
        (1..=96).contains(&phrase.chars().count()) && !phrase.chars().any(char::is_control),
        "请输入 1–96 个字符的原文短语"
    );
    Ok(phrase.to_ascii_lowercase())
}

const COLUMNS: &str = "m.id, m.revision, m.workflow, m.turn_id, t.task_id, tasks.title,
    m.source_line, m.text, m.updated_at, merged.keeper";
const SOURCE: &str = "FROM run_memories AS m JOIN turns AS t ON t.id = m.turn_id
    JOIN tasks ON tasks.id = t.task_id LEFT JOIN run_memory_merges AS merged ON merged.member = m.id";

const VECTOR_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS run_memory_vectors (
        memory_id INTEGER PRIMARY KEY REFERENCES run_memories(id) ON DELETE CASCADE,
        revision INTEGER NOT NULL,
        model_key TEXT NOT NULL,
        vector BLOB NOT NULL
    );
    CREATE TRIGGER IF NOT EXISTS run_memory_vector_invalidate AFTER UPDATE OF revision, text ON run_memories BEGIN
        DELETE FROM run_memory_vectors WHERE memory_id = old.id;
    END;";

const UNCACHED: &str = "FROM run_memories AS m LEFT JOIN run_memory_vectors AS v
    ON v.memory_id = m.id AND v.revision = m.revision AND v.model_key = ?2
    WHERE m.workflow = ?1 AND v.memory_id IS NULL
      AND NOT EXISTS (SELECT 1 FROM run_memory_merges WHERE member = m.id)";
const INDEX_BATCH: usize = 32;
const QUERY_LIMIT: usize = 240;
// ponytail: use one cosine gap. Calibrate by model if score distributions diverge.
const MAX_SCORE_GAP: f64 = 0.10;

pub(crate) struct Query {
    literal: local_search::Query,
    semantic: Option<String>,
}

impl Query {
    pub(crate) fn parse(mut args: Value) -> Result<Self> {
        let semantic = args
            .as_object_mut()
            .and_then(|args| args.remove("semantic_query"))
            .map(|value| {
                let text = value.as_str().context("语义查询须为文本")?.trim();
                ensure!(
                    (1..=QUERY_LIMIT).contains(&text.chars().count())
                        && !text.chars().any(char::is_control),
                    "语义查询须为 1–{QUERY_LIMIT} 个字符，且不能换行"
                );
                Ok::<_, anyhow::Error>(text.to_owned())
            })
            .transpose()?;
        Ok(Self {
            literal: local_search::Query::parse(args)?,
            semantic,
        })
    }

    pub(crate) fn properties(semantic: bool) -> Value {
        let mut properties = local_search::properties();
        if semantic {
            properties["semantic_query"] = json!({"type": "string", "minLength": 1, "maxLength": QUERY_LIMIT,
                "description": "可选。用完整问题或同义表述查找关键词遗漏的记忆。仍须提供 keyword 或 keywords。"});
        }
        properties
    }
}

#[derive(Default)]
pub(crate) struct Recall {
    pub hits: Vec<Memory>,
    pub indexing: bool,
    pub unavailable: bool,
}

pub(crate) async fn recall(
    path: PathBuf,
    workflow: String,
    query: Query,
    backend: Option<&Semantic>,
) -> Result<Recall> {
    ensure!(
        query.semantic.is_none() || backend.is_some(),
        "当前工作流未配置语义记忆"
    );
    let (literal_path, scope) = (path.clone(), workflow.clone());
    let (hits, query) = tokio::task::spawn_blocking(move || {
        let history = History::open_read_only(&literal_path)?;
        Ok::<_, anyhow::Error>((recall_literal(&history.0, &scope, &query.literal)?, query))
    })
    .await??;
    let mut result = Recall {
        hits,
        ..Recall::default()
    };
    if result.hits.len() < query.literal.limit
        && (result.hits.is_empty() || query.semantic.is_some())
        && let Some(backend) = backend
    {
        match recall_embedded(path, workflow, query, backend).await {
            Ok((hits, indexing)) => {
                result.hits = hits;
                result.indexing = indexing;
            }
            Err(_) => result.unavailable = true,
        }
    }
    Ok(result)
}

async fn recall_embedded(
    path: PathBuf,
    workflow: String,
    query: Query,
    backend: &Semantic,
) -> Result<(Vec<Memory>, bool)> {
    let (endpoint, model, _) = backend.identity();
    let key = format!(
        "{:x}",
        Sha256::digest(format!("workflow-memory-v1\n{endpoint}\n{model}"))
    );
    let (index_path, scope, model_key) = (path.clone(), workflow.clone(), key.clone());
    let pending = tokio::task::spawn_blocking(move || {
        let mut db = index_writer(&index_path)?;
        if !db.prepare("SELECT 1 FROM run_memories WHERE workflow = ?1 LIMIT 1")?.exists([&scope])? {
            return Ok::<_, anyhow::Error>(None);
        }
        if !db.prepare("SELECT 1 FROM sqlite_schema WHERE name = 'run_memory_vectors'")?.exists([])? {
            let setup = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            setup.execute_batch(VECTOR_SCHEMA)?;
            setup.commit()?;
        }
        let mut query = db.prepare(&format!(
            "SELECT m.id, m.revision, m.text {UNCACHED} ORDER BY m.updated_at DESC, m.id DESC LIMIT {INDEX_BATCH}"
        ))?;
        Ok(Some(query.query_map(params![scope, model_key], |row| {
            Ok((MemoryRef { id: row.get(0)?, revision: row.get(1)? }, row.get::<_, String>(2)?))
        })?.collect::<rusqlite::Result<Vec<_>>>()?))
    }).await??;
    let Some(pending) = pending else {
        return Ok((Vec::new(), false));
    };
    let Query {
        literal: terms,
        semantic,
    } = query;
    let phrase = semantic.unwrap_or_else(|| terms.terms().join(" "));
    let input: Vec<_> = std::iter::once(phrase.as_str())
        .chain(pending.iter().map(|(_, text)| text.as_str()))
        .collect();
    let mut vectors = backend.embed(&input).await?.into_iter();
    let query = vectors.next().context("缺少查询向量")?;
    let threshold = backend.minimum_similarity();
    let hybrid_recall = backend.hybrid_recall;
    tokio::task::spawn_blocking(move || {
        let mut db = index_writer(&path)?;
        let bytes = i64::try_from(query.len() * 4)?;
        let incompatible = "FROM run_memory_vectors WHERE model_key = ?1 AND length(vector) != ?2
            AND memory_id IN (SELECT id FROM run_memories WHERE workflow = ?3)";
        if !pending.is_empty() || db.prepare(&format!("SELECT 1 {incompatible} LIMIT 1"))?.exists(params![key, bytes, workflow])? {
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            tx.execute(&format!("DELETE {incompatible}"), params![key, bytes, workflow])?;
            {
                let mut insert = tx.prepare("INSERT INTO run_memory_vectors (memory_id, revision, model_key, vector)
                    SELECT id, revision, ?5, ?6 FROM run_memories WHERE id = ?1 AND revision = ?2 AND workflow = ?3 AND text = ?4
                    ON CONFLICT(memory_id) DO UPDATE SET revision = excluded.revision, model_key = excluded.model_key, vector = excluded.vector")?;
                for ((reference, text), vector) in pending.into_iter().zip(vectors) {
                    let blob: Vec<_> = vector.into_iter().flat_map(f32::to_le_bytes).collect();
                    insert.execute(params![reference.id, reference.revision, workflow, text, key, blob])?;
                }
            }
            tx.commit()?;
        }
        let snapshot = db.transaction()?;
        let deadline = Instant::now() + Duration::from_secs(3);
        snapshot.progress_handler(1000, Some(move || Instant::now() >= deadline))?;
        let ranking = Ranking { threshold, deadline, hybrid_query: hybrid_recall.then_some(phrase.as_str()) };
        let hits = recall_ranked(&snapshot, &workflow, &terms, &key, &query, ranking)?;
        let indexing = snapshot.prepare(&format!("SELECT 1 {UNCACHED} LIMIT 1"))?.exists(params![workflow, key])?;
        Ok((hits, indexing))
    }).await?
}

#[derive(Clone, Copy)]
struct Ranking<'a> {
    threshold: f64,
    deadline: Instant,
    hybrid_query: Option<&'a str>,
}

fn recall_ranked(
    db: &Connection,
    workflow: &str,
    terms: &local_search::Query,
    key: &str,
    query: &[f32],
    ranking: Ranking<'_>,
) -> Result<Vec<Memory>> {
    let mut hits = recall_literal(db, workflow, terms)?;
    if hits.len() < terms.limit {
        for note in rank(db, workflow, key, query, terms.limit, &hits, ranking)? {
            if !hits.iter().any(|hit| hit.reference == note.reference) {
                hits.push(note);
                if hits.len() == terms.limit {
                    break;
                }
            }
        }
    }
    Ok(hits)
}

fn recall_literal(
    db: &Connection,
    workflow: &str,
    query: &local_search::Query,
) -> Result<Vec<Memory>> {
    // ponytail: scan confirmed notes in the current workflow. Add an index if
    // a production profile shows this scan dominating recall time.
    let mut statement = db.prepare(&format!(
        "SELECT {COLUMNS} {SOURCE} WHERE m.workflow = ?1
         AND merged.keeper IS NULL
         AND NOT EXISTS (SELECT 1 FROM json_each(?2) AS term WHERE instr(lower(m.text), term.value) = 0)
         ORDER BY m.id DESC LIMIT ?3"
    ))?;
    Ok(statement
        .query_map(
            params![
                workflow,
                serde_json::to_string(query.terms())?,
                i64::try_from(query.limit)?
            ],
            memory_row,
        )?
        .collect::<rusqlite::Result<_>>()?)
}

fn rank(
    db: &Connection,
    workflow: &str,
    key: &str,
    query: &[f32],
    limit: usize,
    literal: &[Memory],
    ranking: Ranking<'_>,
) -> Result<Vec<Memory>> {
    // ponytail: scan scoped vectors. Use a vector and text index if large workflows approach the deadline.
    let mut statement = db.prepare(&format!(
        "SELECT {COLUMNS}, v.vector {SOURCE} JOIN run_memory_vectors AS v
        ON v.memory_id = m.id AND v.revision = m.revision
        WHERE m.workflow = ?1 AND v.model_key = ?2 AND length(v.vector) = ?3 AND merged.keeper IS NULL"
    ))?;
    let mut rows = statement.query(params![workflow, key, i64::try_from(query.len() * 4)?])?;
    let mut best: Vec<(f64, Memory)> = Vec::new();
    while let Some(row) = rows.next()? {
        ensure!(Instant::now() < ranking.deadline, "语义记忆扫描超时");
        let vector = row
            .get_ref(10)?
            .as_blob()?
            .chunks_exact(4)
            .map(|value| f32::from_le_bytes([value[0], value[1], value[2], value[3]]));
        if let Some(score) = cosine(query, vector) {
            if ranking.hybrid_query.is_some() {
                best.push((score, memory_row(row)?));
                continue;
            }
            if score < ranking.threshold {
                continue;
            }
            let updated_at = row.get::<_, i64>(8)?;
            let id = row.get::<_, i64>(0)?;
            let position = best.partition_point(|(other, note)| {
                other
                    .total_cmp(&score)
                    .then_with(|| (note.updated_at, note.reference.id).cmp(&(updated_at, id)))
                    .is_ge()
            });
            if position < limit {
                if best.len() == limit {
                    best.pop();
                }
                best.insert(position, (score, memory_row(row)?));
            }
        }
    }
    if let Some(phrase) = ranking.hybrid_query {
        return rank_hybrid(best, phrase, literal, limit - literal.len(), ranking);
    }
    if let Some((highest, _)) = best.first() {
        let cutoff = highest - MAX_SCORE_GAP;
        best.retain(|(score, _)| *score >= cutoff);
    }
    Ok(best.into_iter().map(|(_, note)| note).collect())
}

fn rank_hybrid(
    mut candidates: Vec<(f64, Memory)>,
    phrase: &str,
    literal: &[Memory],
    limit: usize,
    ranking: Ranking<'_>,
) -> Result<Vec<Memory>> {
    // ponytail: count ASCII words in the scoped notes at query time. Use a multilingual text index if broader lexical coverage or faster startup is needed.
    let separator = |ch: char| !ch.is_ascii_alphanumeric();
    let phrase = phrase.to_ascii_lowercase();
    let mut terms = HashMap::new();
    let mut document_freq = Vec::new();
    for word in phrase.split(separator).filter(|word| !word.is_empty()) {
        terms.entry(word).or_insert_with(|| {
            let index = document_freq.len();
            document_freq.push(0);
            index
        });
    }
    if !terms.is_empty() {
        let mut total_words = 0usize;
        let mut counts = Vec::with_capacity(candidates.len());
        for (_, note) in &candidates {
            ensure!(Instant::now() < ranking.deadline, "语义记忆扫描超时");
            let mut length = 0;
            let mut frequencies = vec![0; terms.len()];
            for word in note
                .text
                .to_ascii_lowercase()
                .split(separator)
                .filter(|word| !word.is_empty())
            {
                length += 1;
                if let Some(&index) = terms.get(word) {
                    frequencies[index] += 1;
                }
            }
            for (df, &tf) in document_freq.iter_mut().zip(&frequencies) {
                *df += usize::from(tf > 0);
            }
            counts.push((length, frequencies));
            total_words += length;
        }
        let size = candidates.len();
        let avg_length = total_words.max(1) as f64 / size.max(1) as f64;
        let idf: Vec<_> = document_freq
            .into_iter()
            .map(|df| (((size - df) as f64 + 0.5) / (df as f64 + 0.5)).ln_1p())
            .collect();
        let bm25: Vec<f64> = counts
            .into_iter()
            .map(|(length, frequencies)| {
                let length_penalty = 1.2 * (0.25 + 0.75 * length as f64 / avg_length);
                frequencies
                    .into_iter()
                    .zip(&idf)
                    .map(|(tf, idf)| idf * (tf as f64 * 2.2) / (tf as f64 + length_penalty))
                    .sum()
            })
            .collect();
        let scale = 0.20 / bm25.iter().copied().fold(1.0, f64::max);
        for ((score, _), lexical) in candidates.iter_mut().zip(bm25) {
            *score += scale * lexical;
        }
    }
    candidates.sort_unstable_by(|(left, a), (right, b)| {
        right
            .total_cmp(left)
            .then_with(|| (b.updated_at, b.reference.id).cmp(&(a.updated_at, a.reference.id)))
    });
    let mut sources: HashSet<_> = literal.iter().map(|note| note.task).collect();
    let mut hits = Vec::with_capacity(limit);
    let mut repeats = Vec::new();
    for (score, note) in candidates {
        ensure!(Instant::now() < ranking.deadline, "语义记忆扫描超时");
        if score < ranking.threshold {
            break;
        }
        if literal.iter().any(|hit| hit.reference == note.reference) {
            continue;
        }
        if sources.insert(note.task) {
            hits.push(note);
            if hits.len() == limit {
                break;
            }
        } else if repeats.len() < limit {
            repeats.push(note);
        }
    }
    hits.extend(repeats.into_iter().take(limit - hits.len()));
    Ok(hits)
}

impl History {
    pub(crate) fn memory_candidates(
        &self,
        workflows: &[String],
        phrase: &str,
        before: Option<i64>,
    ) -> Result<Candidates> {
        const PAGE: usize = 20;
        const SCAN: usize = 128;
        let phrase = candidate_phrase(phrase)?;
        ensure!(before.is_none_or(|id| id > 0), "无效的候选分页位置");
        // ponytail: scan a bounded page of existing turns. Add a search index if people need to jump across long histories.
        let mut query = self.0.prepare(
            "SELECT t.id, t.task_id, tasks.title,
                    CASE WHEN json_valid(t.data) THEN
                        CASE WHEN t.data ->> '$.status' = 'Complete'
                          AND t.data ->> '$.workflow_id' IN (SELECT value FROM json_each(?2))
                          AND instr(lower(t.data ->> '$.reply'), ?3) > 0
                        THEN t.data END
                    END
             FROM turns AS t JOIN tasks ON tasks.id = t.task_id
             LEFT JOIN archived_tasks ON archived_tasks.task_id = t.task_id
             WHERE t.id < coalesce(?1, 9223372036854775807) AND archived_tasks.task_id IS NULL
             ORDER BY t.id DESC LIMIT ?4",
        )?;
        let mut rows = query.query(params![before, serde_json::to_string(workflows)?, phrase, (SCAN + 1) as i64])?;
        let mut entries = Vec::new();
        let mut last = None;
        let mut saved_lines = self.0.prepare("SELECT source_line FROM run_memories WHERE turn_id = ?1")?;
        for scanned in 0..=SCAN {
            let Some(row) = rows.next()? else {
                return Ok(Candidates { entries, next_before: None });
            };
            if scanned == SCAN || entries.len() == PAGE {
                break;
            }
            let turn: i64 = row.get(0)?;
            last = Some(turn);
            let Some(data) = row.get_ref(3)?.as_str_or_null()? else { continue };
            let Ok(reply) = serde_json::from_str::<crate::run::Turn>(data) else { continue };
            if !reply.available_in_history() || reply.project_context().is_some() {
                continue;
            }
            match reply.reply_version {
                Some(crate::run::ReplyVersion::Selected(_)) => continue,
                Some(crate::run::ReplyVersion::Alternative(original))
                    if !self.0.query_row(
                        "SELECT EXISTS(SELECT 1 FROM turns WHERE id = ?1 AND task_id = ?2
                         AND CASE WHEN json_valid(data) THEN data ->> '$.reply_version.selected' = ?3 END)",
                        params![original, row.get::<_, i64>(1)?, turn], |row| row.get::<_, bool>(0),
                    )? => continue,
                _ => {}
            }
            let excluded = saved_lines.query_map([turn], |row| row.get::<_, u32>(0).map(|line| line as usize))?
                .collect::<rusqlite::Result<HashSet<_>>>()?;
            if let Some((line, excerpt)) = reply.reply.lines().enumerate().find_map(|(index, text)| {
                let offset = text.to_ascii_lowercase().find(&phrase)?;
                if excluded.contains(&(index + 1)) {
                    return None;
                }
                let start = text[..offset].char_indices().rev().nth(79).map_or(0, |(start, _)| start);
                let excerpt = text[start..].chars().take(500).collect::<String>();
                Some((index + 1, excerpt))
            }) {
                entries.push(Candidate {
                    turn,
                    #[cfg(feature = "desktop")]
                    task: row.get(1)?,
                    title: row.get(2)?,
                    workflow: reply.workflow_id.context("候选缺少工作流")?,
                    line,
                    excerpt,
                });
            }
        }
        Ok(Candidates { entries, next_before: last })
    }

    pub(crate) fn save_memory(
        &self,
        turn: i64,
        line: usize,
        text: &str,
        workflow: &str,
        revision: Option<i64>,
    ) -> Result<Memory> {
        let text = text.trim();
        ensure!(
            (1..=500).contains(&text.chars().count())
                && !text
                    .chars()
                    .any(|ch| ch.is_control() && !matches!(ch, '\n' | '\r' | '\t')),
            "记忆须为 1–500 个字符"
        );
        let record = self.turn(turn)?;
        ensure!(
            matches!(record.turn.status, RunStatus::Complete)
                && record.turn.workflow_id.as_deref() == Some(workflow),
            "请选择该工作流已完成的运行作为来源"
        );
        let range = local_search::line_range(
            &record.turn.reply,
            line.checked_sub(1).context("原文行号从 1 开始")?,
        )
        .context("找不到原文行")?;
        ensure!(
            !record.turn.reply[range].trim().is_empty(),
            "请选择非空的原文行"
        );
        let line = i64::try_from(line)?;
        let tx = self.0.unchecked_transaction()?;
        let existing = tx
            .query_row(
                &format!("SELECT {COLUMNS} {SOURCE} WHERE m.turn_id = ?1 AND m.source_line = ?2"),
                params![turn, line],
                memory_row,
            )
            .optional()?;
        if let Some(current) = existing {
            if current.text == text {
                return Ok(current);
            }
            ensure!(
                revision == Some(current.reference.revision),
                "该行已有记忆或版本已更新，请重新打开后编辑"
            );
            tx.execute(
                "UPDATE run_memories SET text = ?1, revision = revision + 1, updated_at = unixepoch() WHERE id = ?2",
                params![text, current.reference.id],
            )?;
        } else {
            ensure!(revision.is_none(), "记忆已撤销，请重新确认来源");
            tx.execute(
                "INSERT INTO run_memories(turn_id, source_line, workflow, text) VALUES (?1, ?2, ?3, ?4)",
                params![turn, line, workflow, text],
            )?;
        }
        let saved = tx.query_row(
            &format!("SELECT {COLUMNS} {SOURCE} WHERE m.turn_id = ?1 AND m.source_line = ?2"),
            params![turn, line],
            memory_row,
        )?;
        tx.commit()?;
        Ok(saved)
    }

    pub(crate) fn revoke_memory(&self, reference: MemoryRef) -> Result<()> {
        ensure!(
            reference.id > 0 && reference.revision > 0,
            "无效的记忆编号或版本"
        );
        let removed = self.0.execute(
            "DELETE FROM run_memories WHERE id = ?1 AND revision = ?2",
            params![reference.id, reference.revision],
        )?;
        ensure!(
            removed == 1
                || !self
                    .0
                    .prepare("SELECT 1 FROM run_memories WHERE id = ?1")?
                    .exists([reference.id])?,
            "记忆版本已更新，请重新打开后撤销"
        );
        Ok(())
    }

    pub(crate) fn memory(&self, reference: MemoryRef) -> Result<Option<Memory>> {
        Ok(self
            .0
            .query_row(
                &format!("SELECT {COLUMNS} {SOURCE} WHERE m.id = ?1 AND m.revision = ?2"),
                params![reference.id, reference.revision],
                memory_row,
            )
            .optional()?)
    }

    pub(crate) fn memories(&self, before: Option<i64>) -> Result<Vec<Memory>> {
        let mut query = self.0.prepare(&format!(
            "SELECT {COLUMNS} {SOURCE} WHERE (?1 IS NULL OR m.id < ?1) ORDER BY m.id DESC LIMIT 21"
        ))?;
        Ok(query
            .query_map([before], memory_row)?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn recent_memories(&self, workflow: &str) -> Result<Vec<Memory>> {
        let mut query = self.0.prepare(&format!(
            "SELECT {COLUMNS} {SOURCE} WHERE m.workflow = ?1 ORDER BY m.updated_at DESC, m.id DESC LIMIT 32"
        ))?;
        Ok(query
            .query_map([workflow], memory_row)?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn identical_memories(&self, note: &Memory) -> Result<Vec<Memory>> {
        // ponytail: scan this workflow on demand. Index the text if long histories make this slow.
        let mut query = self.0.prepare(&format!(
            "SELECT {COLUMNS} {SOURCE} WHERE m.workflow = ?1 AND m.text = ?2
             AND m.id <> ?3 ORDER BY m.id DESC LIMIT 20"
        ))?;
        Ok(query
            .query_map(params![note.workflow, note.text, note.reference.id], memory_row)?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn merge_memory(&self, member: MemoryRef, keeper: MemoryRef) -> Result<()> {
        // ponytail: keep a single level of merged notes so revisions and retrieval need one lookup.
        let changed = self.0.execute(
            "INSERT INTO run_memory_merges (member, keeper)
             SELECT member.id, keeper.id FROM run_memories AS member JOIN run_memories AS keeper
                ON member.workflow = keeper.workflow AND member.text = keeper.text
             WHERE member.id = ?1 AND member.revision = ?2 AND keeper.id = ?3 AND keeper.revision = ?4
               AND member.id <> keeper.id
               AND NOT EXISTS (SELECT 1 FROM run_memory_merges WHERE member IN (?1, ?3) OR keeper = ?1)",
            params![member.id, member.revision, keeper.id, keeper.revision],
        )?;
        ensure!(changed == 1, "只能合并同工作流、正文完全一致且版本有效的记忆。已合并的条目须先解除合并");
        Ok(())
    }

    pub(crate) fn unmerge_memory(&self, member: MemoryRef, keeper: i64) -> Result<()> {
        let changed = self.0.execute(
            "DELETE FROM run_memory_merges WHERE member = ?1 AND keeper = ?3
               AND EXISTS (SELECT 1 FROM run_memories WHERE id = ?1 AND revision = ?2)",
            params![member.id, member.revision, keeper],
        )?;
        ensure!(changed == 1, "记忆合并状态已变化，请刷新列表");
        Ok(())
    }

    pub(crate) fn memory_revisions_current(&self, references: &[MemoryRef]) -> Result<bool> {
        let count: i64 = self.0.query_row(
            "SELECT count(*) FROM json_each(?1) AS ref
             JOIN run_memories AS m ON m.id = json_extract(ref.value, '$.id')
                 AND m.revision = json_extract(ref.value, '$.revision')",
            [serde_json::to_string(references)?],
            |row| row.get(0),
        )?;
        Ok(count == i64::try_from(references.len())?)
    }
}

fn memory_row(row: &Row<'_>) -> rusqlite::Result<Memory> {
    Ok(Memory {
        reference: MemoryRef {
            id: row.get(0)?,
            revision: row.get(1)?,
        },
        workflow: row.get(2)?,
        turn: row.get(3)?,
        task: row.get(4)?,
        title: row.get(5)?,
        line: row.get::<_, u32>(6)? as usize,
        text: row.get(7)?,
        updated_at: row.get(8)?,
        merged_into: row.get(9)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Json, Router, routing::post};
    use std::{
        fs,
        sync::{Arc, Mutex},
    };
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn confirms_older_notes_and_reuses_only_current_scoped_vectors() -> Result<()> {
        const OLD: &str = "首批抽样留十件";
        const RELATED: &str = "首轮质检的样品须封存";
        const DISTRACTOR: &str = "抽样记录归档后由质量组签字";
        const EDITED: &str = "新规由现场负责人指定";
        const TERMS: &str = "验收抽取数量";
        const OTHER: &str = "其他工作流的保密要求";
        const ENGLISH_NOTE: &str = "Updated TOURNAMENT roster";
        const ENGLISH_QUERY: &str = "Which tournament roster applies?";
        let fixture = tempfile::tempdir()?;
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let requests = Arc::new(Mutex::new(Vec::new()));
        let observed = requests.clone();
        let api = Router::new().route(
            "/embeddings",
            post(move |Json(body): Json<Value>| {
                let observed = observed.clone();
                async move {
                    let input = body["input"].as_array().unwrap();
                    assert!(input.len() <= INDEX_BATCH + 1);
                    if input[0] == "十件" {
                        return (axum::http::StatusCode::SERVICE_UNAVAILABLE, Json(json!({})));
                    }
                    let data: Vec<_> = input
                        .iter()
                        .enumerate()
                        .map(|(index, value)| {
                            let text = value.as_str().unwrap();
                            assert_ne!(text, OTHER);
                            let vector = match text {
                                TERMS | OLD | ENGLISH_QUERY => [1, 0],
                                RELATED => [4, 1],
                                ENGLISH_NOTE => [5, 3],
                                DISTRACTOR => [4, 3],
                                _ => [0, 1],
                            };
                            json!({"index": index, "embedding": vector})
                        })
                        .collect();
                    observed.lock().unwrap().push(input.clone());
                    (axum::http::StatusCode::OK, Json(json!({"data":data})))
                }
            }),
        );
        let server = tokio::spawn(async move { axum::serve(listener, api).await });
        let plugins = fixture.path().join("plugins");
        fs::create_dir_all(plugins.join("draft"))?;
        fs::create_dir_all(plugins.join("memory"))?;
        fs::write(
            plugins.join("draft/plugin.toml"),
            include_str!("../../../../examples/draft/plugin.toml"),
        )?;
        fs::write(
            plugins.join("memory/memory.toml"),
            format!(
                "version = 1\nworkflows = ['draft']\n[semantic]\nendpoint = 'http://{address}/embeddings'\nmodel = 'fixture'"
            ),
        )?;
        let backend = || {
            let installed = crate::plugins::load(&plugins);
            assert!(installed.errors.is_empty(), "{:?}", installed.errors);
            installed
                .workflows
                .into_iter()
                .next()
                .unwrap()
                .semantic_memory
                .unwrap()
        };
        let path = History::path(fixture.path())?;
        let record = |workflow: &str, reply: String| {
            serde_json::from_value(json!({
                "prompt":"记忆资料", "model":"local", "workflow_id": workflow, "reply": reply,
                "attachments":[], "activities":[], "artifacts":[], "status":"Complete"
            }))
        };
        let mut history = History::open(&path)?;
        let reply = vec!["现场记录"; INDEX_BATCH + 3].join("\n");
        let (_, source) = history.begin(None, record("draft", reply)?, &[])?;
        let old = history.save_memory(source.id, 1, OLD, "draft", None)?;
        let related = history.save_memory(source.id, 2, RELATED, "draft", None)?;
        history.save_memory(source.id, 3, DISTRACTOR, "draft", None)?;
        for line in 4..=INDEX_BATCH + 3 {
            history.save_memory(source.id, line, &format!("其他安排 {line}"), "draft", None)?;
        }
        let (_, other) = history.begin(None, record("another", "独立工作流".into())?, &[])?;
        history.save_memory(other.id, 1, OTHER, "another", None)?;
        let search = |model: Arc<Semantic>, args| {
            let path = path.clone();
            async move { recall(path, "draft".into(), Query::parse(args)?, Some(&model)).await }
        };

        let first = search(backend(), json!({"keyword": TERMS})).await?;
        assert!(first.indexing && first.hits.is_empty() && !first.unavailable);
        let second = search(backend(), json!({"keyword": TERMS})).await?;
        assert!(!second.indexing && !second.unavailable);
        assert_eq!(second.hits[0].reference, old.reference);
        drop(history);

        let literal = search(backend(), json!({"keyword": OLD})).await?;
        assert_eq!(literal.hits.len(), 1);
        assert_eq!(literal.hits[0].reference, old.reference);
        let mixed = search(backend(), json!({"keyword": OLD, "semantic_query": TERMS})).await?;
        assert_eq!(
            mixed
                .hits
                .iter()
                .map(|hit| hit.reference)
                .collect::<Vec<_>>(),
            [old.reference, related.reference]
        );
        let fallback = search(backend(), json!({"keyword": OLD, "semantic_query": "十件"})).await?;
        assert!(fallback.unavailable);
        assert_eq!(fallback.hits.len(), 1);
        assert_eq!(fallback.hits[0].reference, old.reference);
        let warm = search(backend(), json!({"keyword": TERMS})).await?;
        assert_eq!(
            warm.hits
                .iter()
                .map(|hit| hit.reference)
                .collect::<Vec<_>>(),
            [old.reference, related.reference]
        );
        let mut history = History::open(&path)?;
        let changed =
            history.save_memory(source.id, 1, EDITED, "draft", Some(old.reference.revision))?;
        let revised = search(backend(), json!({"keyword": TERMS})).await?;
        assert!(!revised.unavailable && !revised.indexing);
        assert_eq!(revised.hits.len(), 1);
        assert_eq!(revised.hits[0].reference, related.reference);
        history.revoke_memory(changed.reference)?;
        assert!(
            !history
                .0
                .prepare("SELECT 1 FROM run_memory_vectors WHERE memory_id = ?1")?
                .exists([changed.reference.id])?
        );
        {
            let requests = requests.lock().unwrap();
            assert_eq!(
                requests.iter().map(Vec::len).collect::<Vec<_>>(),
                [33, 4, 1, 1, 2]
            );
            assert_eq!(requests[2], [json!(TERMS)]);
            assert_eq!(requests[3], [json!(TERMS)]);
            assert_eq!(requests[4], [json!(TERMS), json!(EDITED)]);
        }
        let manifest = plugins.join("memory/memory.toml");
        fs::write(
            &manifest,
            format!("hybrid_recall = true\n{}", fs::read_to_string(&manifest)?),
        )?;
        let (_, second_task) = history.begin(None, record("draft", ENGLISH_NOTE.into())?, &[])?;
        let english = history.save_memory(second_task.id, 1, ENGLISH_NOTE, "draft", None)?;
        let hybrid = search(
            backend(),
            json!({"keyword": "no match", "semantic_query": ENGLISH_QUERY, "limit": 3}),
        )
        .await?;
        assert!(!hybrid.unavailable && !hybrid.indexing);
        assert_eq!(hybrid.hits[0].reference, english.reference);
        assert_eq!(hybrid.hits[1].reference, related.reference);
        assert_eq!(hybrid.hits[2].text, DISTRACTOR);
        assert_eq!(
            requests.lock().unwrap()[5],
            [json!(ENGLISH_QUERY), json!(ENGLISH_NOTE)]
        );
        let (_, duplicate_source) = history.begin(None, record("draft", ENGLISH_NOTE.into())?, &[])?;
        let duplicate = history.save_memory(duplicate_source.id, 1, ENGLISH_NOTE, "draft", None)?;
        history.merge_memory(duplicate.reference, english.reference)?;
        let lookup = || search(backend(), json!({"keyword":"no match", "semantic_query":ENGLISH_QUERY}));
        let merged = lookup().await?;
        assert!(!merged.indexing);
        assert_eq!(merged.hits[0].reference, english.reference);
        assert!(!merged.hits.iter().any(|hit| hit.reference == duplicate.reference));
        assert_eq!(requests.lock().unwrap()[6], [json!(ENGLISH_QUERY)]);
        history.unmerge_memory(duplicate.reference, english.reference.id)?;
        assert!(lookup().await?.hits.iter().any(|hit| hit.reference == duplicate.reference));
        let legacy = fixture.path().join("legacy.sqlite3");
        History::backup(&path, &legacy)?;
        Connection::open(&legacy)?.execute_batch(
            "DROP TRIGGER run_memory_merge_invalidate; DROP TABLE run_memory_merges;",
        )?;
        assert!(History::open_read_only(&legacy)?.memory(duplicate.reference)?.is_some());
        History::open(&legacy)?.merge_memory(duplicate.reference, english.reference)?;
        server.abort();
        Ok(())
    }
}
