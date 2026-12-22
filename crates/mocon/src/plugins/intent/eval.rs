use super::Choice;
use crate::{
    plugins,
    run::{Attachment, MAX_ATTACHMENTS, MAX_PROMPT},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeSet, env, fs, path::PathBuf, time::Instant};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Suite {
    version: String,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    prompt: String,
    previous: Option<String>,
    expected: String,
    #[serde(default)]
    attachments: Vec<File>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    name: String,
    text: String,
}

#[derive(Serialize)]
struct Observation {
    id: String,
    expected: String,
    actual: String,
    fixed_rule: bool,
    model_workflows: Option<usize>,
    elapsed_ms: u128,
}

fn summarize(rows: &[Observation]) -> Value {
    let offered =
        |row: &Observation| row.actual == "generic" || row.actual.starts_with("workflow:");
    let count = |label: &str| rows.iter().filter(|row| row.actual == label).count();
    let mut inference_ms: Vec<_> = rows
        .iter()
        .filter(|row| row.model_workflows != Some(0))
        .map(|row| row.elapsed_ms)
        .collect();
    let percentile = |samples: &[u128], rank: usize| {
        samples
            .len()
            .checked_sub(1)
            .map(|_| samples[(samples.len() * rank).div_ceil(100) - 1])
    };
    let first = inference_ms.first().copied();
    let warm = inference_ms.get_mut(1..).unwrap_or_default();
    warm.sort_unstable();
    let warm_p50 = percentile(warm, 50);
    let warm_p95 = percentile(warm, 95);
    inference_ms.sort_unstable();
    json!({
        "cases": rows.len(),
        "correct": rows.iter().filter(|row| row.actual == row.expected).count(),
        "offered": rows.iter().filter(|row| offered(row)).count(),
        "wrong_offers": rows.iter().filter(|row| offered(row) && row.actual != row.expected).count(),
        "uncertain": count("uncertain"),
        "errors": count("error"),
        "inference_p50_ms": percentile(&inference_ms, 50),
        "inference_p95_ms": percentile(&inference_ms, 95),
        "inference_first_ms": first,
        "inference_warm_p50_ms": warm_p50,
        "inference_warm_p95_ms": warm_p95
    })
}

pub(crate) async fn evaluate() -> Result<()> {
    let dataset = PathBuf::from(
        env::var_os("MOCON_INTENT_EVAL_DATASET").context("请指定 MOCON_INTENT_EVAL_DATASET")?,
    );
    let plugin_root = PathBuf::from(
        env::var_os("MOCON_INTENT_EVAL_PLUGINS").context("请指定 MOCON_INTENT_EVAL_PLUGINS")?,
    );
    let mut report = report(&dataset, &plugin_root).await?;
    crate::eval_compare::stamp_report(&mut report)?;
    println!("MOCON_INTENT_EVAL_JSON={report}");
    ensure!(
        report["metrics"]["errors"] == 0,
        "推荐服务出现错误，请检查上面的失败样本"
    );
    Ok(())
}

pub(crate) async fn report(
    dataset: &std::path::Path,
    plugin_root: &std::path::Path,
) -> Result<Value> {
    let manifest = fs::read(dataset)?;
    let suite: Suite = serde_json::from_slice(&manifest)?;
    let installed = plugins::load(plugin_root);
    ensure!(
        installed.errors.is_empty(),
        "插件加载失败：{}",
        installed.errors.join("\n")
    );
    let router = installed.intent.context("评测需要已启用的意图识别插件")?;
    let workflows = installed.workflows;
    ensure!(!workflows.is_empty(), "评测需要已安装的工作流");
    ensure!(
        !suite.version.trim().is_empty() && !suite.cases.is_empty(),
        "评测需要版本和样本"
    );

    let mut ids = BTreeSet::new();
    let samples = suite
        .cases
        .into_iter()
        .map(|case| {
            ensure!(
                !case.id.trim().is_empty() && ids.insert(case.id.clone()),
                "样本标识为空或重复：{}",
                case.id
            );
            ensure!(
                (1..=MAX_PROMPT).contains(&case.prompt.trim().len())
                    && case.attachments.len() <= MAX_ATTACHMENTS,
                "无效的提问或附件数量：{}",
                case.id
            );
            ensure!(
                matches!(
                    case.expected.as_str(),
                    "generic" | "clarify" | "needs_attachments" | "uncertain"
                ) || case
                    .expected
                    .strip_prefix("workflow:")
                    .is_some_and(|id| workflows.iter().any(|workflow| workflow.id == id)),
                "无效的预期结果：{}",
                case.id
            );
            let attachments = case
                .attachments
                .into_iter()
                .map(|file| Attachment::from_bytes(file.name, file.text.into_bytes()))
                .collect::<Result<Vec<_>>>()
                .with_context(|| format!("样本附件：{}", case.id))?;
            Ok((
                case.id,
                case.prompt,
                case.previous,
                case.expected,
                attachments,
            ))
        })
        .collect::<Result<Vec<_>>>()?;

    // ponytail: use the live plugin menu and a sequential pass. Repeat the same
    // suite with a changed manifest when comparing confidence thresholds.
    let mut rows = Vec::new();
    for (id, prompt, previous, expected, attachments) in samples {
        let prompt = prompt.trim();
        let start = Instant::now();
        let result = router
            .recommend(prompt, previous.as_deref(), &attachments, &workflows)
            .await;
        let elapsed_ms = start.elapsed().as_millis();
        let (actual, fixed_rule, model_workflows) = match result {
            Ok(result) => {
                let actual = match result.choice {
                    Choice::Workflow(id) => format!("workflow:{id}"),
                    Choice::Generic => "generic".into(),
                    Choice::Clarify => "clarify".into(),
                    Choice::NeedsAttachments { .. } => "needs_attachments".into(),
                    Choice::Uncertain | Choice::Install(_) => "uncertain".into(),
                };
                (actual, result.fixed_rule, Some(result.model_workflows))
            }
            Err(error) => {
                eprintln!("样本 {id} 推荐失败：{error:#}");
                ("error".into(), false, None)
            }
        };
        rows.push(Observation {
            id,
            expected,
            actual,
            fixed_rule,
            model_workflows,
            elapsed_ms,
        });
    }
    let metrics = summarize(&rows);
    Ok(json!({
        "version": suite.version,
        "dataset_sha256": crate::eval_compare::sha256(&manifest),
        "minimum_confidence": router.minimum_confidence,
        "workflows": workflows.iter().map(|workflow| &workflow.id).collect::<Vec<_>>(),
        "metrics": metrics,
        "results": rows
    }))
}

#[tokio::test]
#[ignore = "requires an installed intent plugin and a configured inference backend"]
async fn evaluate_workflow_recommendations() -> Result<()> {
    evaluate().await
}

#[test]
fn scoring_distinguishes_wrong_offers_and_abstentions() {
    let rows = [
        ("workflow:draft", "workflow:draft", true, Some(0), 0),
        ("clarify", "workflow:draft", false, Some(4), 240),
        ("workflow:draft", "uncertain", false, Some(4), 80),
        ("clarify", "error", false, None, 8000),
        ("clarify", "uncertain", false, Some(0), 1),
    ]
    .map(
        |(expected, actual, fixed_rule, model_workflows, elapsed_ms)| Observation {
            id: String::new(),
            expected: expected.into(),
            actual: actual.into(),
            fixed_rule,
            model_workflows,
            elapsed_ms,
        },
    );
    assert_eq!(
        summarize(&rows),
        json!({"cases":5, "correct":1, "offered":2, "wrong_offers":1,
        "uncertain":2, "errors":1, "inference_p50_ms":240, "inference_p95_ms":8000,
        "inference_first_ms":240, "inference_warm_p50_ms":80, "inference_warm_p95_ms":8000})
    );
}
