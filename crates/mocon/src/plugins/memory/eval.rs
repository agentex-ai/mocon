use crate::store::{History, Memory, memory};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::PathBuf, time::Instant};

#[derive(Deserialize)]
struct Fixture {
    memory: Vec<(String, String)>,
    update: (String, String),
    revoke: String,
    other_workflow: String,
    semantic_queries: BTreeMap<String, String>,
    cases: Vec<(String, String, Vec<String>)>,
}

fn confirm(history: &mut History, name: &str, workflow: &str, text: &str) -> Result<Memory> {
    let (_, source) = history.begin(
        None,
        serde_json::from_value(json!({
            "prompt": name, "model": "fixture", "workflow_id": workflow,
            "reply": format!("已核对的现场记录\n{text}"), "status": "Complete",
            "attachments": [], "activities": [], "artifacts": [],
        }))?,
        &[],
    )?;
    history.save_memory(source.id, 2, text, workflow, None)
}

pub(crate) async fn evaluate() -> Result<()> {
    let config = PathBuf::from(
        std::env::var_os("MOCON_MEMORY_EVAL_CONFIG")
            .context("请指定含 memory.toml 的评测目录 MOCON_MEMORY_EVAL_CONFIG")?,
    );
    let backend = super::load(&config)?
        .semantic
        .context("评测须配置 [semantic]")?;
    let (_, model, _) = backend.identity();
    let baseline = std::env::var_os("MOCON_MEMORY_EVAL_BASELINE").is_some();
    let fixture: Fixture = match std::env::var_os("MOCON_MEMORY_EVAL_FIXTURE") {
        Some(path) => {
            serde_json::from_slice(&std::fs::read(path).context("无法读取记忆评测样本")?)?
        }
        None => serde_json::from_str(include_str!(
            "../../../../../examples/workflow-memory/eval.json"
        ))?,
    };
    ensure!(!fixture.cases.is_empty(), "记忆评测须有查询用例");
    let tmp = tempfile::tempdir()?;
    let path = History::path(tmp.path())?;
    let mut history = History::open(&path)?;
    let workflow = "draft";
    let mut by_name = BTreeMap::new();
    for (name, text) in &fixture.memory {
        ensure!(
            !by_name.contains_key(name.as_str()),
            "评测记忆编号重复：{name}"
        );
        by_name.insert(name.as_str(), confirm(&mut history, name, workflow, text)?);
    }
    let outside = confirm(&mut history, "other", "another", &fixture.other_workflow)?;
    let search = |keyword: &str, semantic: Option<&str>| {
        let mut args = json!({"keyword": keyword, "limit": 5});
        if let Some(phrase) = semantic {
            args["semantic_query"] = json!(phrase);
        }
        let query = memory::Query::parse(args);
        let path = path.clone();
        let backend = &*backend;
        async move { memory::recall(path, workflow.into(), query?, Some(backend)).await }
    };
    let start = Instant::now();
    let warmup = search("初次语义索引", None).await?;
    let index_ms = start.elapsed().as_millis();
    ensure!(
        !warmup.unavailable && !warmup.indexing,
        "评测资料索引未完成，请检查嵌入服务"
    );

    let (updated_name, updated_text) = &fixture.update;
    let previous = by_name
        .get(updated_name.as_str())
        .context("评测修订目标不存在")?;
    let revised = history.save_memory(
        previous.turn,
        previous.line,
        updated_text,
        workflow,
        Some(previous.reference.revision),
    )?;
    let old = previous.reference;
    by_name.insert(updated_name, revised);
    let revoked = by_name
        .remove(fixture.revoke.as_str())
        .context("评测撤销目标不存在")?
        .reference;
    history.revoke_memory(revoked)?;
    ensure!(
        history.memory(old)?.is_none() && history.memory(revoked)?.is_none(),
        "失效记忆仍可读取"
    );

    let mut rows = Vec::new();
    let mut timings = Vec::new();
    let mut positive = 0;
    let mut hit1 = 0;
    let mut hit5 = 0;
    let mut evidence = 0;
    let mut found = 0;
    let mut returned = 0;
    let mut negatives = 0;
    let mut abstained = 0;
    let mut mixed_found = 0;
    let mut mixed_evidence = 0;
    for (category, keyword, expected) in fixture.cases {
        ensure!(
            expected
                .iter()
                .enumerate()
                .all(|(index, name)| by_name.contains_key(name.as_str())
                    && !expected[..index].contains(name)),
            "期望证据包含未知或重复的记忆编号：{keyword}"
        );
        let semantic = fixture
            .semantic_queries
            .get(&keyword)
            .map(String::as_str)
            .filter(|_| !baseline);
        let start = Instant::now();
        let result = search(&keyword, semantic).await?;
        let elapsed = start.elapsed().as_millis();
        timings.push(elapsed);
        ensure!(
            !result.unavailable && !result.indexing,
            "评测查询失败：{keyword}"
        );
        let mut actual = Vec::new();
        for hit in result.hits {
            ensure!(
                hit.reference != old
                    && hit.reference != revoked
                    && hit.reference != outside.reference,
                "返回了失效或跨工作流的记忆：{keyword}"
            );
            let name = by_name
                .iter()
                .find_map(|(name, note)| (note.reference == hit.reference).then_some(*name))
                .context("召回了未知记忆")?;
            let source = history.memory(hit.reference)?.context("引用已失效")?;
            let original = history.turn(source.turn)?.turn.reply;
            let original_line = original
                .lines()
                .nth(source.line - 1)
                .context("引用无法定位到原文")?;
            ensure!(
                source.workflow == workflow
                    && source.text == hit.text
                    && source.line == hit.line
                    && fixture
                        .memory
                        .iter()
                        .any(|(key, text)| key == name && text == original_line)
                    && !actual.contains(&name),
                "引用不一致或重复：{keyword}"
            );
            actual.push(name);
        }
        let matched = expected
            .iter()
            .filter(|name| actual.contains(&name.as_str()))
            .count();
        if expected.is_empty() {
            negatives += 1;
            abstained += usize::from(actual.is_empty());
        } else {
            positive += 1;
            hit1 += usize::from(
                actual
                    .first()
                    .is_some_and(|first| expected.iter().any(|item| item == first)),
            );
            hit5 += usize::from(matched > 0);
            evidence += expected.len();
            found += matched;
        }
        if category == "mixed" {
            mixed_evidence += expected.len();
            mixed_found += matched;
        }
        returned += actual.len();
        rows.push(json!({"category": category, "keyword": keyword, "semantic_query": semantic, "expected": expected, "actual": actual, "ms": elapsed}));
    }
    timings.sort_unstable();
    let report: Value = json!({
        "mode": if baseline { "baseline" } else { "hybrid" },
        "model": model, "minimum_similarity": backend.minimum_similarity(), "index_ms": index_ms,
        "cases": rows.len(), "hit_at_1": [hit1, positive], "hit_at_5": [hit5, positive],
        "evidence_recall_at_5": [found, evidence], "mixed_evidence_recall_at_5": [mixed_found, mixed_evidence],
        "precision": [found, returned], "evidence_f1_at_5": [2 * found, returned + evidence],
        "abstention": [abstained, negatives],
        "query_p50_ms": timings[(timings.len() - 1) / 2],
        "query_p95_ms": timings[(timings.len() * 95).div_ceil(100) - 1],
        "rows": rows,
    });
    println!("MOCON_MEMORY_EVAL_JSON={report}");
    Ok(())
}
