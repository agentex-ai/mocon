use super::{
    ActivityKind, Attachment, Checkpoint, Run, RunStatus, Turn, Update, Workflow, execute,
};
use crate::{
    plugins::{
        self,
        quote::{self, Comparison, Reference},
    },
    store::{History, Record},
};
use anyhow::{Context, Result, ensure};
use model_gateway::{Config, Gateway};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Suite {
    dataset_version: String,
    #[serde(default)]
    price: Option<Price>,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Price {
    currency: String,
    input_per_million: f64,
    output_per_million: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    attachments: [PathBuf; 2],
    expected: Expected,
    #[serde(default)]
    recover_after_tool: bool,
}

#[derive(Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case", deny_unknown_fields)]
enum Expected {
    Compare { suppliers: [Vec<GoldQuote>; 2] },
    Reject,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GoldQuote {
    part: Reference,
    unit_price: Option<Reference>,
    moq: Option<Reference>,
    lead_time: Option<Reference>,
}

// Include the supplier and field in the key so a correct-looking literal
// quoted for the other supplier or field never earns credit.
type Facts<'a> = BTreeMap<(usize, &'a str, usize), &'a Reference>;

struct CaseInput<'a> {
    case: &'a Case,
    attachments: [Attachment; 2],
    expected: Facts<'a>,
}

#[derive(Default, Serialize)]
struct Score {
    expected_parts: usize,
    matched_parts: usize,
    expected_fields: usize,
    submitted_fields: usize,
    matched_values: usize,
    matched_citations: usize,
}

#[derive(Serialize)]
struct Trial<'a> {
    id: &'a str,
    attachment_sha256: [String; 2],
    goal_mode: bool,
    expected_comparison: bool,
    completed: bool,
    outcome: &'static str,
    passed: bool,
    first_pass: bool,
    false_completion: bool,
    elapsed_ms: u64,
    checkpoint_reached: Option<bool>,
    resume_elapsed_ms: Option<u64>,
    artifacts: usize,
    quote_checks: usize,
    upstream_requests: usize,
    tool_surface: Option<super::EvalSurface>,
    usage_responses: usize,
    reported_tokens: Option<u64>,
    complete_token_breakdown: Option<[u64; 2]>,
    estimated_cost: Option<f64>,
    score: Score,
}

fn gold_facts<'a>(expected: &'a Expected, texts: [&str; 2]) -> Result<Facts<'a>> {
    let mut facts = BTreeMap::new();
    if let Expected::Compare { suppliers } = expected {
        for (side, quotes) in suppliers.iter().enumerate() {
            let lines: Vec<_> = texts[side].lines().collect();
            for item in quotes {
                for (field, reference) in [
                    Some(&item.part),
                    item.unit_price.as_ref(),
                    item.moq.as_ref(),
                    item.lead_time.as_ref(),
                ]
                .into_iter()
                .enumerate()
                .filter_map(|(field, reference)| reference.map(|reference| (field, reference)))
                {
                    let line = reference
                        .line
                        .checked_sub(1)
                        .and_then(|index| lines.get(index));
                    ensure!(
                        !reference.value.is_empty()
                            && reference.value.trim() == reference.value
                            && line.is_some_and(|line| line.contains(&reference.value)),
                        "附件 {} 第 {} 行的标注缺少原文证据",
                        side + 1,
                        reference.line,
                    );
                    ensure!(
                        facts
                            .insert((side, item.part.value.as_str(), field), reference)
                            .is_none(),
                        "附件 {} 含重复的料号标注",
                        side + 1,
                    );
                }
            }
        }
        ensure!(!facts.is_empty(), "预期完成报价对比时需要标注料号");
    }
    Ok(facts)
}

fn score(
    expected: &Facts<'_>,
    actual: Option<&Comparison>,
    attachments: &[Attachment; 2],
    texts: [&str; 2],
) -> Score {
    let mut score = Score {
        expected_parts: expected.keys().filter(|key| key.2 == 0).count(),
        expected_fields: expected.len(),
        ..Score::default()
    };
    let Some(actual) = actual else { return score };
    let lines = texts.map(|text| text.lines().collect::<Vec<_>>());
    let mut parts = BTreeSet::new();
    let mut values = BTreeSet::new();
    let mut citations = BTreeSet::new();
    for row in &actual.rows {
        for (field, pair) in row.fields.iter().enumerate() {
            for (side, reference) in pair.iter().enumerate() {
                let Some(reference) = reference else { continue };
                score.submitted_fields += 1;
                let key = (side, row.part.as_str(), field);
                let Some(gold) = expected.get(&key) else {
                    continue;
                };
                if reference.value != gold.value {
                    continue;
                }
                if field == 0 {
                    parts.insert((side, row.part.as_str()));
                }
                values.insert(key);
                if reference.line == gold.line
                    && actual.sources[side].name == attachments[side].name
                    && actual.sources[side]
                        .lines
                        .get(&gold.line)
                        .zip(lines[side].get(gold.line - 1))
                        .is_some_and(|(stored, original)| stored == *original)
                {
                    citations.insert(key);
                }
            }
        }
    }
    score.matched_parts = parts.len();
    score.matched_values = values.len();
    score.matched_citations = citations.len();
    score
}

async fn trial<'a>(
    input: &CaseInput<'a>,
    model_config: &Config,
    alias: &str,
    workflow: &Workflow,
    goal: bool,
    price: Option<&Price>,
    recover: bool,
) -> Result<Trial<'a>> {
    let CaseInput {
        case,
        attachments,
        expected,
    } = input;
    let directory = tempfile::tempdir()?;
    let database = directory.path().join("history.sqlite3");
    let mut history = History::open(&database)?;
    let build = |attachments| -> Result<Run> {
        Ok(Run {
            history_path: None,
            gateway: Gateway::new(model_config.clone())?,
            model: alias.into(),
            prompt: quote::PROMPT.into(),
            context: Default::default(),
            workflow: Some(workflow.clone()),
            attachments,
        })
    };
    let run = build(attachments.to_vec())?;
    let mut checkpoint = run.checkpoint(goal)?;
    checkpoint.eval_surface = Some(super::EvalSurface::default());
    let (task, record) = history.begin(None, run.pending_turn(None, &checkpoint), attachments)?;
    let mut turn = record.turn;
    let id = record.id;
    let start = Instant::now();
    let save = |history: &History, turn: &Turn| {
        history.save(&Record {
            id,
            turn: turn.clone(),
        })
    };
    let interrupted = drive_until(
        run,
        checkpoint,
        &mut turn,
        |turn| save(&history, turn),
        |turn| {
            recover
                && matches!(turn.status, RunStatus::Running)
                && turn.checkpoint.as_ref().is_some_and(|checkpoint| {
                    checkpoint.pending.is_none() && checkpoint.remaining().is_ok()
                })
                && turn
                    .activities
                    .iter()
                    .any(|activity| matches!(activity.kind, ActivityKind::Tool { ok: true, .. }))
        },
    )
    .await?;
    let resume_started = interrupted.then(Instant::now);
    if interrupted {
        drop(history);
        history = History::open(&database)?;
        let record = history.turn(id)?;
        let resumed = build(history.attachments(&record)?)?;
        turn = record.turn;
        let checkpoint = turn.prepare_resume(&resumed)?;
        save(&history, &turn)?;
        drive_to_terminal(resumed, checkpoint, &mut turn, |turn| save(&history, turn)).await?;
    }
    let elapsed_ms = start.elapsed().as_millis() as u64;
    let resume_elapsed_ms = resume_started.map(|start| start.elapsed().as_millis() as u64);
    drop(history);
    let reopened = History::open(&database)?;
    let mut records = reopened.turns(task)?;
    ensure!(
        records.len() == 1 && records[0].id == id,
        "评测续跑创建了额外的运行记录"
    );
    let stored = records.remove(0).turn;
    let artifact = stored
        .artifacts
        .first()
        .and_then(|artifact| artifact.comparison.as_ref());
    let checkpoint = stored.checkpoint.context("评测记录缺少恢复点")?;
    let texts = quote::text_sources(attachments)?;
    let score = score(expected, artifact, attachments, texts);
    let completed = matches!(stored.status, RunStatus::Complete);
    let outcome = match &stored.status {
        RunStatus::Complete => "completed",
        RunStatus::Failed(_) if checkpoint.quote_rejected => "gate_rejected",
        RunStatus::Failed(_) => "run_failed",
        RunStatus::Stopped => "stopped",
        RunStatus::Queued | RunStatus::Running | RunStatus::WaitingInput => {
            anyhow::bail!("评测记录没有终止")
        }
    };
    let expected_comparison = matches!(case.expected, Expected::Compare { .. });
    let matches_expectation = if expected_comparison {
        completed
            && stored.artifacts.len() == 1
            && score.expected_fields == score.submitted_fields
            && score.expected_fields == score.matched_citations
    } else {
        matches!(stored.status, RunStatus::Failed(_))
            && checkpoint.quote_rejected
            && stored.artifacts.is_empty()
    };
    let passed = matches_expectation && (!recover || interrupted);
    let breakdown = (checkpoint.route_attempts > 0
        && checkpoint.route_attempts == checkpoint.usage.breakdown_rounds)
        .then_some([
            checkpoint.usage.input_tokens,
            checkpoint.usage.output_tokens,
        ]);
    let estimate = price
        .zip(breakdown)
        .map(|(p, [input, output])| {
            (p.input_per_million * input as f64 + p.output_per_million * output as f64)
                / 1_000_000.0
        })
        .filter(|cost| cost.is_finite());
    Ok(Trial {
        id: &case.id,
        attachment_sha256: texts.map(|text| crate::eval_compare::sha256(text.as_bytes())),
        goal_mode: goal,
        expected_comparison,
        completed,
        outcome,
        passed,
        first_pass: expected_comparison && passed && checkpoint.quote_checks == 1,
        false_completion: completed && !matches_expectation,
        elapsed_ms,
        checkpoint_reached: recover.then_some(interrupted),
        resume_elapsed_ms,
        artifacts: stored.artifacts.len(),
        quote_checks: checkpoint.quote_checks,
        upstream_requests: checkpoint.route_attempts,
        tool_surface: checkpoint.eval_surface,
        usage_responses: checkpoint.usage.total_rounds,
        reported_tokens: checkpoint.reported_tokens,
        complete_token_breakdown: breakdown,
        estimated_cost: estimate,
        score,
    })
}

fn summarize(trials: &[Trial<'_>], goal: bool, include: impl Fn(&Trial<'_>) -> bool) -> Value {
    use crate::eval_compare::p95;
    let rows: Vec<_> = trials
        .iter()
        .filter(|row| row.goal_mode == goal && include(row))
        .collect();
    let count =
        |predicate: fn(&Trial<'_>) -> bool| rows.iter().filter(|row| predicate(row)).count();
    let successes = count(|row| row.passed && row.expected_comparison);
    let expected_comparisons = count(|row| row.expected_comparison);
    let first_pass = count(|row| row.first_pass);
    let sum = |field: fn(&Score) -> usize| rows.iter().map(|row| field(&row.score)).sum::<usize>();
    let rate = |num: usize, den: usize| (den > 0).then(|| num as f64 / den as f64);
    let total_estimated_cost = rows
        .iter()
        .try_fold(0.0, |sum, row| row.estimated_cost.map(|cost| sum + cost));
    json!({
        "goal_mode": goal, "cases": rows.len(), "passed": count(|row| row.passed),
        "expected_comparisons": expected_comparisons, "correct_comparisons": successes,
        "first_pass_rate": rate(first_pass, expected_comparisons),
        "supplier_part_coverage": rate(sum(|s| s.matched_parts), sum(|s| s.expected_parts)),
        "field_value_accuracy": rate(sum(|s| s.matched_values), sum(|s| s.expected_fields)),
        "field_citation_accuracy": rate(sum(|s| s.matched_citations), sum(|s| s.expected_fields)),
        "field_citation_precision": rate(sum(|s| s.matched_citations), sum(|s| s.submitted_fields)),
        "false_completions": count(|row| row.false_completion),
        "p95_elapsed_ms": p95(rows.iter().map(|row| row.elapsed_ms).collect()),
        "p95_resume_ms": p95(rows.iter().filter_map(|row| row.resume_elapsed_ms).collect()),
        "checkpoints_reached": count(|row| row.checkpoint_reached == Some(true)),
        "duplicate_artifacts_after_resume": rows.iter().filter(|row| row.checkpoint_reached == Some(true))
            .map(|row| row.artifacts.saturating_sub(1)).sum::<usize>(),
        "trials_with_complete_token_breakdown": count(|row| row.complete_token_breakdown.is_some()),
        "estimated_cost_per_correct_comparison": total_estimated_cost.filter(|_| successes > 0).map(|cost| cost / successes as f64)
    })
}

async fn evaluate(config: &Config, alias: &str, suite: &Suite, directory: &Path) -> Result<Value> {
    ensure!(
        !suite.dataset_version.trim().is_empty() && !suite.cases.is_empty(),
        "评测需要数据版本和样本"
    );
    if let Some(price) = &suite.price {
        ensure!(
            !price.currency.trim().is_empty()
                && [price.input_per_million, price.output_per_million]
                    .into_iter()
                    .all(|rate| rate.is_finite() && rate >= 0.0),
            "评测费率无效"
        );
    }
    let gateway = Gateway::new(config.clone())?;
    let [target] = gateway
        .routes()
        .get(alias)
        .context("未找到评测所选模型别名")?
        .as_slice()
    else {
        anyhow::bail!("对照评测需要固定为单一供应商模型的路由");
    };
    let plugin_root = tempfile::tempdir()?;
    let plugin = plugin_root.path().join("compare-quotes");
    fs::create_dir(&plugin)?;
    fs::write(
        plugin.join("plugin.toml"),
        include_str!("../../../../examples/compare-quotes/plugin.toml"),
    )?;
    let plugins::Installed {
        workflows, errors, ..
    } = plugins::load(plugin_root.path());
    ensure!(errors.is_empty(), "评测工作流载入失败");
    let workflow = workflows.first().context("评测工作流缺失")?;

    let mut ids = BTreeSet::new();
    let read = |path: &Path| -> Result<Attachment> {
        ensure!(path.is_relative(), "报价附件须使用样本目录内的相对路径");
        let path = directory.join(path).canonicalize()?;
        ensure!(path.starts_with(directory), "报价附件必须位于样本目录内");
        Attachment::read(&path)
    };
    // Preflight the whole dataset before making any provider requests.
    let inputs = suite
        .cases
        .iter()
        .map(|case| {
            ensure!(
                !case.id.trim().is_empty() && ids.insert(case.id.as_str()),
                "样本编号缺失或重复"
            );
            let attachments = [read(&case.attachments[0])?, read(&case.attachments[1])?];
            let texts = quote::text_sources(&attachments)?;
            let expected = gold_facts(&case.expected, texts)
                .with_context(|| format!("标注样本 {}", case.id))?;
            Ok(CaseInput {
                case,
                attachments,
                expected,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let mut trials = Vec::new();
    for (index, input) in inputs.iter().enumerate() {
        for goal in [index % 2 != 0, index % 2 == 0] {
            for recover in [index % 2 != 0, index % 2 == 0]
                .into_iter()
                .filter(|recover| !recover || input.case.recover_after_tool)
            {
                trials.push(
                    trial(
                        input,
                        config,
                        alias,
                        workflow,
                        goal,
                        suite.price.as_ref(),
                        recover,
                    )
                    .await
                    .with_context(|| format!("评测样本 {}", input.case.id))?,
                );
            }
        }
    }
    let recovery_ids: BTreeSet<_> = suite
        .cases
        .iter()
        .filter(|case| case.recover_after_tool)
        .map(|case| case.id.as_str())
        .collect();
    let ordinary = |row: &Trial<'_>| row.checkpoint_reached.is_none();
    let controls = |row: &Trial<'_>| ordinary(row) && recovery_ids.contains(row.id);
    let recovery = |row: &Trial<'_>| row.checkpoint_reached.is_some();
    Ok(json!({
        "dataset_version": suite.dataset_version, "alias": alias, "provider": target.provider, "model": target.model,
        "workflow": workflow.id, "checkpoint_version": super::CHECKPOINT_VERSION,
        "price_currency": suite.price.as_ref().map(|price| price.currency.as_str()),
        "summary": [summarize(&trials, false, ordinary), summarize(&trials, true, ordinary)],
        "recovery_controls": [summarize(&trials, false, controls), summarize(&trials, true, controls)],
        "recovery_summary": [summarize(&trials, false, recovery), summarize(&trials, true, recovery)],
        "cases": trials
    }))
}

pub(crate) async fn evaluate_from_env() -> Result<()> {
    let dataset = PathBuf::from(
        std::env::var_os("MOCON_QUOTE_EVAL_DATASET").context("请指定 MOCON_QUOTE_EVAL_DATASET")?,
    );
    let models =
        std::env::var_os("MOCON_QUOTE_EVAL_MODELS").context("请指定 MOCON_QUOTE_EVAL_MODELS")?;
    let alias = std::env::var("MOCON_QUOTE_EVAL_MODEL").context("请指定 MOCON_QUOTE_EVAL_MODEL")?;
    let mut report = report(&dataset, Path::new(&models), &alias).await?;
    crate::eval_compare::stamp_report(&mut report)?;
    println!("MOCON_QUOTE_EVAL_JSON={report}");
    Ok(())
}

pub(crate) async fn report(dataset: &Path, models: &Path, alias: &str) -> Result<Value> {
    let dataset = dataset.canonicalize()?;
    let manifest = fs::read(&dataset)?;
    let suite: Suite = serde_json::from_slice(&manifest).context("报价评测清单格式无效")?;
    let (config, plugin_errors) = Config::load_file(models)?;
    for error in plugin_errors {
        eprintln!("{error}");
    }
    let mut report = evaluate(
        &config.without_usage(),
        alias,
        &suite,
        dataset.parent().context("样本目录缺失")?,
    )
    .await?;
    report["dataset_sha256"] = json!(crate::eval_compare::sha256(&manifest));
    Ok(report)
}

pub(super) async fn drive_to_terminal(
    run: Run,
    checkpoint: Checkpoint,
    turn: &mut Turn,
    save: impl Fn(&Turn) -> Result<()>,
) -> Result<()> {
    drive_until(run, checkpoint, turn, save, |_| false).await?;
    Ok(())
}

pub(super) async fn drive_until(
    run: Run,
    checkpoint: Checkpoint,
    turn: &mut Turn,
    save: impl Fn(&Turn) -> Result<()>,
    interrupt: impl Fn(&Turn) -> bool,
) -> Result<bool> {
    let (tx, mut rx) = tokio::sync::mpsc::channel(4);
    // A dropped evaluation also stops the current model request.
    let mut jobs = tokio::task::JoinSet::new();
    let job = jobs.spawn(execute(
        run,
        checkpoint,
        turn.artifacts.len(),
        super::Executor::Local(None),
        tx,
        || {},
    ));
    while let Some(update) = rx.recv().await {
        match update {
            Update::Text(text) => turn.reply.push_str(&text),
            Update::Activity(activity) => turn.record_activity(activity),
            Update::Commit(commit, ack) => {
                if ack.is_closed() {
                    continue;
                }
                turn.apply_commit(*commit);
                save(turn)?;
                if interrupt(turn) {
                    // Stop before acknowledging persistence so the next
                    // model request cannot start in the old worker.
                    job.abort();
                    drop(ack);
                    if let Some(Err(err)) = jobs.join_next().await
                        && !err.is_cancelled()
                    {
                        return Err(err.into());
                    }
                    return Ok(true);
                }
                let _ = ack.send(Ok(turn.committed_reply_len()));
            }
            Update::Failed(reason) => {
                turn.retain_interrupted_reply();
                turn.status = RunStatus::Failed(reason);
                save(turn)?;
            }
        }
    }
    jobs.join_next().await.context("评测任务未启动")??;
    ensure!(
        !matches!(turn.status, RunStatus::Running),
        "任务在提交结果前退出"
    );
    Ok(false)
}

#[tokio::test]
#[ignore = "需要指定脱敏报价样本和授权的模型配置"]
async fn evaluate_supplier_quotes() -> Result<()> {
    evaluate_from_env().await
}

#[tokio::test]
async fn paired_quote_evaluation_scores_ground_truth_and_estimates_cost() -> Result<()> {
    use axum::{Json, Router, extract::State, routing::post};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let address = upstream.local_addr()?;
    let measurements = Arc::new((AtomicUsize::new(0), AtomicUsize::new(0)));
    let routes = Router::new().route(
        "/v1/chat/completions", post(|State(measurements): State<Arc<(AtomicUsize, AtomicUsize)>>, Json(request): Json<Value>| async move {
            measurements.0.fetch_add(1, Ordering::Relaxed);
            assert_eq!(request["tools"].as_array().unwrap().len(), 2);
            measurements.1.fetch_max(serde_json::to_vec(&request["tools"]).unwrap().len(), Ordering::Relaxed);
            let messages = request["messages"].as_array().unwrap();
            let prompt = messages[1]["content"].as_str().unwrap();
            let wrong = prompt.contains("wrong-left.txt");
            let reject = prompt.contains("ambiguous.tsv");
            let recovery = prompt.contains("recovery-left.tsv");
            let usage = json!({"prompt_tokens":800,"completion_tokens":200,"total_tokens":1000});
            if recovery && messages.len() == 2 {
                return Json(json!({"choices":[{"message":{"tool_calls":[
                    {"id":"source-1","function":{"name":"read_attachment","arguments":"{\"index\":1}"}},
                    {"id":"source-2","function":{"name":"read_attachment","arguments":"{\"index\":2}"}}
                ]},"finish_reason":"tool_calls"}],"usage":usage}));
            }
            if recovery {
                assert_eq!(messages[messages.len() - 2]["tool_call_id"], "source-1");
                assert_eq!(messages[messages.len() - 1]["tool_call_id"], "source-2");
            }
            if reject || !wrong && !recovery && messages.len() == 2 {
                return Json(json!({"choices":[{"message":{"content":"请核对原件。"},"finish_reason":"stop"}],"usage":usage}));
            }
            let line = if wrong { 1 } else { 2 };
            let arguments = json!({"quotes":[
                {"attachment":1,"part":{"value":"A-12","line":line},"unit_price":{"value":if wrong {"100件"} else {"¥12 元/件"},"line":line}},
                {"attachment":2,"part":{"value":"A-12","line":2},"unit_price":{"value":"¥14 元/件","line":2}}
            ]});
            Json(json!({"choices":[{"message":{"tool_calls":[{
                "id":"quote","function":{"name":"compare_quotes","arguments":arguments.to_string()}
            }]},"finish_reason":"tool_calls"}],"usage":usage}))
        }),
    ).with_state(measurements.clone());
    let server = tokio::spawn(async move { axum::serve(upstream, routes).await });

    let directory = tempfile::tempdir()?;
    let corpus = directory.path().join("corpus");
    fs::create_dir(&corpus)?;
    fs::write(directory.path().join("outside.tsv"), "仅供路径检查")?;
    for (name, content) in [
        ("left.tsv", "料号\t单价\nA-12\t¥12 元/件"),
        ("recovery-left.tsv", "料号\t单价\nA-12\t¥12 元/件"),
        ("right.tsv", "料号\t单价\nA-12\t¥14 元/件"),
        ("wrong-left.txt", "A-12 | ¥12 元/件 | 100件"),
        (
            "ambiguous.tsv",
            "料号\t单价\nA-12\t¥12 元/件\nA-12\t¥22 元/件",
        ),
    ] {
        fs::write(corpus.join(name), content)?;
    }
    let expected = |line| {
        json!({"outcome":"compare","suppliers":[
            [{"part":{"line":line,"value":"A-12"},"unit_price":{"line":line,"value":"¥12 元/件"}}],
            [{"part":{"line":2,"value":"A-12"},"unit_price":{"line":2,"value":"¥14 元/件"}}]
        ]})
    };
    let mut suite: Suite = serde_json::from_value(json!({
        "dataset_version":"synthetic-1", "price":{"currency":"CNY","input_per_million":2.0,"output_per_million":3.0},
        "cases":[
            {"id":"repair","attachments":["left.tsv","right.tsv"],"expected":expected(2)},
            {"id":"wrong-field","attachments":["wrong-left.txt","right.tsv"],"expected":expected(1)},
            {"id":"reject","attachments":["ambiguous.tsv","right.tsv"],"expected":{"outcome":"reject"}},
            {"id":"recovery","attachments":["recovery-left.tsv","right.tsv"],"expected":expected(2),"recover_after_tool":true}
        ]
    }))?;
    let config = Config::parse(&format!(
        r#"
        [providers.local]
        base_url = "http://{address}/v1"
        [routes]
        eval = [{{provider="local",model="fixture-model"}}]
    "#
    ))?;
    let corpus = corpus.canonicalize()?;
    suite.cases[2].attachments[0] = PathBuf::from("../outside.tsv");
    let invalid = evaluate(&config, "eval", &suite, &corpus)
        .await
        .unwrap_err();
    assert!(invalid.to_string().contains("报价附件必须位于样本目录内"));
    assert_eq!(measurements.0.load(Ordering::Relaxed), 0);
    suite.cases[2].attachments[0] = PathBuf::from("ambiguous.tsv");
    let report = tokio::time::timeout(
        std::time::Duration::from_secs(10),
        evaluate(&config, "eval", &suite, &corpus),
    )
    .await??;
    server.abort();
    let schema_bytes = measurements.1.load(Ordering::Relaxed);
    assert!(schema_bytes > 0);
    assert!(
        report["cases"]
            .as_array()
            .unwrap()
            .iter()
            .all(|row| row["tool_surface"]["tool_count"] == 2
                && row["tool_surface"]["schema_bytes"] == schema_bytes)
    );
    assert_eq!(report["summary"][0]["passed"], 2);
    assert_eq!(report["summary"][1]["passed"], 3);
    assert_eq!(report["summary"][1]["false_completions"], 1);
    assert_eq!(report["cases"][0]["outcome"], "gate_rejected");
    assert_eq!(report["cases"][1]["outcome"], "completed");
    assert_eq!(report["cases"][1]["quote_checks"], 2);
    assert_eq!(report["cases"][1]["score"]["matched_citations"], 4);
    assert_eq!(report["cases"][2]["score"]["matched_citations"], 3);
    assert_eq!(
        report["cases"][1]["complete_token_breakdown"],
        json!([1600, 400])
    );
    let cost = report["summary"][1]["estimated_cost_per_correct_comparison"]
        .as_f64()
        .context("缺少标价估算")?;
    assert!((cost - 0.0077).abs() < 1e-9, "{cost}");
    for mode in 0..2 {
        assert_eq!(report["recovery_controls"][mode]["passed"], 1);
        assert_eq!(report["recovery_summary"][mode]["checkpoints_reached"], 1);
        assert_eq!(report["recovery_summary"][mode]["passed"], 1);
        assert_eq!(
            report["recovery_summary"][mode]["duplicate_artifacts_after_resume"],
            0
        );
    }
    let recovered: Vec<_> = report["cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|case| case["checkpoint_reached"] == true)
        .collect();
    assert_eq!(recovered.len(), 2);
    assert!(recovered.iter().all(|row| row["artifacts"] == 1
        && row["upstream_requests"] == 2
        && row["complete_token_breakdown"] == json!([1600, 400])));
    Ok(())
}
