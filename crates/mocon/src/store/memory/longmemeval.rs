use super::{History, Ranking, VECTOR_SCHEMA, rank, recall_ranked};
use crate::{
    plugins::embedding::{DEFAULT_HYBRID_SCORE, DEFAULT_MINIMUM_SIMILARITY, cosine},
    run::Turn,
};
use anyhow::{Context, Result, ensure};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const WORKFLOW: &str = "longmemeval";
const K: usize = 5;

#[derive(Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Unit {
    Session,
    Memory,
}

#[derive(Deserialize, Serialize)]
struct Metadata {
    unit: Unit,
    dataset_sha256: String,
    embedding_model: String,
    max_tokens: usize,
    dimensions: usize,
    texts: usize,
}

#[derive(Deserialize)]
struct Case {
    id: String,
    kind: String,
    answer_sessions: Vec<String>,
    query: usize,
    candidates: Vec<(String, usize)>,
}

#[derive(Default, Serialize)]
struct Counts {
    questions: usize,
    any_at_5: usize,
    all_at_5: usize,
    empty: usize,
}

fn read_jsonl<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<Vec<T>> {
    BufReader::new(File::open(path)?)
        .lines()
        .enumerate()
        .map(|(index, line)| {
            serde_json::from_str(&line?)
                .with_context(|| format!("{}:{}", path.display(), index + 1))
        })
        .collect()
}

fn vector_at(bytes: &[u8], stride: usize, index: usize) -> Result<&[u8]> {
    index
        .checked_mul(stride)
        .and_then(|start| bytes.get(start..)?.get(..stride))
        .context("LongMemEval 向量索引越界")
}

fn values(vector: &[u8]) -> impl ExactSizeIterator<Item = f32> + '_ {
    vector
        .chunks_exact(4)
        .map(|value| f32::from_le_bytes([value[0], value[1], value[2], value[3]]))
}

fn record_score(
    totals: &mut BTreeMap<String, BTreeMap<&'static str, Counts>>,
    case: &Case,
    name: &'static str,
    hits: &[&str],
) {
    let matches = case
        .answer_sessions
        .iter()
        .filter(|id| hits.contains(&id.as_str()))
        .count();
    for group in ["all", &case.kind] {
        let score = totals
            .entry(group.into())
            .or_default()
            .entry(name)
            .or_default();
        score.questions += 1;
        score.any_at_5 += usize::from(matches > 0);
        score.all_at_5 += usize::from(matches == case.answer_sessions.len());
        score.empty += usize::from(hits.is_empty());
    }
}

pub(crate) fn evaluate() -> Result<()> {
    let input = PathBuf::from(
        std::env::var_os("MOCON_LONGMEMEVAL_DIR").context("请指定 MOCON_LONGMEMEVAL_DIR")?,
    );
    let metadata: Metadata = serde_json::from_slice(&fs::read(input.join("metadata.json"))?)?;
    ensure!(
        (1..=4096).contains(&metadata.dimensions),
        "LongMemEval 向量维度无效"
    );
    let stride = metadata.dimensions * 4;
    let bytes = fs::read(input.join("vectors.f32"))?;
    let texts: Vec<String> = read_jsonl(&input.join("texts.jsonl"))?;
    ensure!(
        texts.len() == metadata.texts && metadata.texts.checked_mul(stride) == Some(bytes.len()),
        "LongMemEval 文本与向量数量不一致"
    );
    let cases: Vec<Case> = read_jsonl(&input.join("cases.jsonl"))?;
    ensure!(
        cases.len() == 500
            && cases
                .iter()
                .map(|case| &case.id)
                .collect::<BTreeSet<_>>()
                .len()
                == 500,
        "需要 500 道不同的 LongMemEval 题目"
    );

    let temporary = tempfile::tempdir()?;
    let mut history = History::open(&History::path(temporary.path())?)?;
    history.0.execute_batch("PRAGMA synchronous=OFF")?;
    history.0.execute_batch(VECTOR_SCHEMA)?;
    let mut totals = BTreeMap::new();
    let mut rows = Vec::with_capacity(cases.len());

    for (number, case) in cases.iter().enumerate() {
        ensure!(
            !case.answer_sessions.is_empty() && !case.candidates.is_empty(),
            "题目缺少会话：{}",
            case.id
        );
        // This History is private to the benchmark. Cascading deletes isolate each haystack.
        history.0.execute("DELETE FROM tasks", [])?;
        let question = texts.get(case.query).context("缺少查询文本")?;
        let query: Vec<_> = values(vector_at(&bytes, stride, case.query)?).collect();
        let mut tasks = BTreeMap::new();
        let mut sessions = BTreeMap::new();
        let mut vectors = Vec::new();
        let mut raw_scores = Vec::new();
        for (session, index) in &case.candidates {
            let passage = texts.get(*index).context("缺少候选文本")?;
            let turn: Turn = serde_json::from_value(json!({
                "prompt": case.id, "reply": passage, "model": "longmemeval", "workflow_id": WORKFLOW,
                "status": "Complete", "attachments": [], "activities": [], "artifacts": [],
            }))?;
            let (task_id, source) = history.begin(tasks.get(session).copied(), turn, &[])?;
            tasks.insert(session, task_id);
            let vector = vector_at(&bytes, stride, *index)?;
            let id = if metadata.unit == Unit::Session {
                // The published session baseline uses whole conversations. Only the
                // throwaway benchmark database permits records over 500 characters.
                history.0.execute("INSERT INTO run_memories(turn_id, source_line, workflow, text) VALUES (?1, 1, ?2, ?3)",
                    params![source.id, WORKFLOW, passage])?;
                raw_scores.push((
                    session.as_str(),
                    cosine(&query, values(vector)).context("无效的会话向量")?,
                ));
                history.0.last_insert_rowid()
            } else {
                history
                    .save_memory(source.id, 1, passage, WORKFLOW, None)?
                    .reference
                    .id
            };
            sessions.insert(id, session.as_str());
            vectors.push((id, vector));
        }
        let transaction = history.0.transaction()?;
        {
            let mut insert = transaction.prepare("INSERT INTO run_memory_vectors(memory_id, revision, model_key, vector) VALUES (?1, 1, ?2, ?3)")?;
            for (id, vector) in vectors {
                insert.execute(params![id, WORKFLOW, vector])?;
            }
        }
        transaction.commit()?;

        let terms = if metadata.unit == Unit::Memory {
            let keyword: String = question.chars().take(120).collect();
            Some(local_search::Query::parse(
                json!({"keyword": keyword, "limit": K}),
            )?)
        } else {
            None
        };
        let retrieve = |threshold, hybrid_query| -> Result<Vec<&str>> {
            let ranking = Ranking {
                threshold,
                deadline: Instant::now() + Duration::from_secs(3),
                hybrid_query,
            };
            let hits = if let Some(terms) = &terms {
                recall_ranked(&history.0, WORKFLOW, terms, WORKFLOW, &query, ranking)?
            } else {
                rank(&history.0, WORKFLOW, WORKFLOW, &query, K, &[], ranking)?
            };
            hits.iter()
                .map(|note| {
                    sessions
                        .get(&note.reference.id)
                        .copied()
                        .context("召回来源不在当前题目")
                })
                .collect()
        };
        let default = retrieve(DEFAULT_MINIMUM_SIMILARITY, None)?;
        let zero_floor = retrieve(0.0, None)?;
        record_score(&mut totals, case, "mocon_default", &default);
        record_score(&mut totals, case, "mocon_zero_floor", &zero_floor);
        let mut row = json!({"id":case.id,"kind":case.kind,"gold_sessions":case.answer_sessions,
            "mocon_default":default,"mocon_zero_floor":zero_floor,"indexed_records":case.candidates.len()});
        if metadata.unit == Unit::Memory {
            let hybrid = retrieve(DEFAULT_HYBRID_SCORE, Some(question))?;
            record_score(&mut totals, case, "mocon_hybrid", &hybrid);
            row["mocon_hybrid"] = json!(hybrid);
        }
        if metadata.unit == Unit::Session {
            raw_scores.sort_by(|left, right| right.1.total_cmp(&left.1));
            let raw: Vec<_> = raw_scores.iter().take(K).map(|(id, _)| *id).collect();
            record_score(&mut totals, case, "raw_cosine", &raw);
            row["raw_cosine"] = json!(raw);
        }
        rows.push(row);
        if (number + 1) % 50 == 0 {
            eprintln!("LongMemEval {}/{}", number + 1, cases.len());
        }
    }
    println!(
        "MOCON_LONGMEMEVAL_JSON={}",
        json!({"metadata":metadata,"default_minimum_similarity":DEFAULT_MINIMUM_SIMILARITY,
        "k":K,"summary":totals,"rows":rows})
    );
    Ok(())
}
