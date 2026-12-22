use super::{Evaluation, Kind, sha256, valid_digest, validate_candidate_id};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    candidate_id: String,
    #[serde(default = "consecutive_default")]
    required_consecutive_runs: usize,
    lanes: BTreeMap<Kind, Lane>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Lane {
    reports: Vec<PathBuf>,
    #[serde(default = "pass_percent_default")]
    minimum_pass_percent: f64,
    #[serde(default)]
    require_budget: bool,
}

fn consecutive_default() -> usize {
    2
}
fn pass_percent_default() -> f64 {
    100.0
}

#[derive(Deserialize)]
struct Comparison {
    kind: Kind,
    passed: bool,
    regressions: Vec<Value>,
    evidence: Option<Evidence>,
    budget: Option<Budget>,
}

#[derive(Deserialize)]
struct Evidence {
    evaluation: Evaluation,
    dataset_sha256: String,
    baseline_sha256: String,
    candidate_sha256: String,
    passed_cases: usize,
    total_cases: usize,
}

#[derive(Deserialize)]
struct Budget {
    policy_sha256: String,
    passed: bool,
    checks: Vec<BudgetCheck>,
}

#[derive(Deserialize)]
struct BudgetCheck {
    status: BudgetStatus,
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum BudgetStatus {
    Passed,
    OverBudget,
    InsufficientData,
}

fn load_comparison(path: &Path) -> Result<Option<Comparison>> {
    let raw = match fs::read_to_string(path) {
        Ok(raw) => raw,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let mut rows = raw.lines().filter_map(|line| {
        line.trim()
            .trim_start_matches('\u{feff}')
            .strip_prefix("MOCON_EVAL_COMPARISON_JSON=")
    });
    let Some(body) = rows.next() else {
        return Ok(None);
    };
    ensure!(rows.next().is_none(), "每个文件应只包含一份评测对照报告");
    let report: Comparison = serde_json::from_str(body).context("对照报告格式无效")?;
    if let Some(budget) = &report.budget {
        ensure!(
            valid_digest(&budget.policy_sha256) && !budget.checks.is_empty(),
            "对照报告缺少预算检查证据"
        );
        ensure!(
            budget.passed
                == budget
                    .checks
                    .iter()
                    .all(|check| check.status == BudgetStatus::Passed),
            "对照报告的预算结论不一致"
        );
    }
    ensure!(
        report.passed
            == (report.regressions.is_empty()
                && report.budget.as_ref().is_none_or(|budget| budget.passed)),
        "对照报告的通过结论不一致"
    );
    Ok(Some(report))
}

pub(super) fn evaluate(source: &str, directory: &Path) -> Result<Value> {
    let manifest: Manifest = toml::from_str(source).context("发布验收清单格式无效")?;
    ensure!(manifest.version == 1, "不支持的发布验收清单版本");
    validate_candidate_id(&manifest.candidate_id)?;
    let required = manifest.required_consecutive_runs;
    ensure!(
        required > 0 && !manifest.lanes.is_empty(),
        "发布验收需要必需评测和正整数连续通过次数"
    );
    let mut used_runs = BTreeSet::new();
    let mut lanes = BTreeMap::new();
    let mut ready = true;
    for (kind, lane) in manifest.lanes {
        ensure!(
            (0.0..=100.0).contains(&lane.minimum_pass_percent),
            "评测 {kind:?} 的通过率门槛须为 0–100"
        );
        let mut streak = 0;
        let mut previous_time = 0;
        let mut scope = None;
        let mut assessments = Vec::new();
        for path in lane.reports {
            let current = load_comparison(&directory.join(&path))
                .with_context(|| format!("评测 {kind:?} 的报告 {} 无效", path.display()))?;
            let Some(report) = current else {
                streak = 0;
                assessments.push(json!({"report":path,"status":"missing_comparison"}));
                continue;
            };
            ensure!(
                report.kind == kind,
                "对照报告 {} 与评测 {kind:?} 类型不符",
                path.display()
            );
            let Some(evidence) = report.evidence else {
                streak = 0;
                assessments.push(json!({"report":path,"status":"missing_evidence"}));
                continue;
            };
            evidence
                .evaluation
                .validate()
                .with_context(|| format!("报告 {} 的运行信息无效", path.display()))?;
            ensure!(
                evidence.evaluation.candidate_id == manifest.candidate_id,
                "对照报告 {} 属于另一发布候选",
                path.display()
            );
            ensure!(
                [
                    &evidence.dataset_sha256,
                    &evidence.baseline_sha256,
                    &evidence.candidate_sha256
                ]
                .into_iter()
                .all(|digest| valid_digest(digest)),
                "对照报告 {} 缺少输入指纹",
                path.display()
            );
            ensure!(
                evidence.total_cases > 0 && evidence.passed_cases <= evidence.total_cases,
                "对照报告 {} 的样本计数无效",
                path.display()
            );
            let at = evidence.evaluation.completed_unix_ms;
            ensure!(
                at >= previous_time,
                "评测 {kind:?} 的报告须按完成时间从早到晚排列"
            );
            previous_time = at;
            ensure!(
                used_runs.insert(evidence.evaluation.run_id.to_ascii_lowercase()),
                "发布清单重复使用评测运行 {}",
                evidence.evaluation.run_id
            );
            let current_scope = (
                evidence.dataset_sha256.clone(),
                evidence.baseline_sha256.clone(),
                report
                    .budget
                    .as_ref()
                    .map(|budget| budget.policy_sha256.clone()),
            );
            let scope_changed = scope.as_ref().is_some_and(|old| old != &current_scope);
            scope = Some(current_scope);
            if scope_changed {
                streak = 0;
            }
            let quality = evidence.passed_cases as f64 * 100.0 / evidence.total_cases as f64;
            let status = if !report.passed {
                "comparison_failed"
            } else if lane.require_budget && report.budget.is_none() {
                "missing_budget"
            } else if quality < lane.minimum_pass_percent {
                "below_pass_percent"
            } else {
                "passed"
            };
            streak = if status == "passed" { streak + 1 } else { 0 };
            assessments.push(json!({"report":path,"evaluation":evidence.evaluation,"status":status,
                "scope_changed":scope_changed,"pass_percent":quality,"passed_cases":evidence.passed_cases,"total_cases":evidence.total_cases,
                "dataset_sha256":evidence.dataset_sha256,"baseline_sha256":evidence.baseline_sha256,
                "candidate_sha256":evidence.candidate_sha256,"budget_sha256":report.budget.map(|budget| budget.policy_sha256)}));
        }
        ready &= streak >= required;
        lanes.insert(
            kind,
            json!({"ready":streak >= required,"consecutive_passes":streak,
            "required_consecutive_runs":required,"minimum_pass_percent":lane.minimum_pass_percent,
            "require_budget":lane.require_budget,"assessments":assessments}),
        );
    }
    Ok(
        json!({"candidate_id":manifest.candidate_id,"manifest_sha256":sha256(source.as_bytes()),
        "ready":ready,"required_consecutive_runs":required,"lanes":lanes}),
    )
}

pub(crate) fn release_from_env() -> Result<()> {
    let path =
        PathBuf::from(env::var_os("MOCON_EVAL_RELEASE").context("请指定 MOCON_EVAL_RELEASE")?)
            .canonicalize()?;
    let source = fs::read_to_string(&path).context("无法读取发布验收清单")?;
    let report = evaluate(&source, path.parent().context("找不到发布验收目录")?)?;
    println!("MOCON_EVAL_RELEASE_JSON={report}");
    ensure!(report["ready"] == true, "候选尚未通过发布验收");
    Ok(())
}

#[test]
fn release_requires_fresh_consecutive_evidence_for_every_lane() -> Result<()> {
    use super::{Report, budget, compare};

    let fixture = tempfile::tempdir()?;
    let directory = fixture.path();
    let policy_path = directory.join("budget.toml");
    fs::write(&policy_path, "version=1\nmax_p95_elapsed_ms=300")?;
    let budget = budget::Budget::load(&policy_path)?;
    let intent = |actual| Report {
        kind: Kind::Intent,
        body: json!({"dataset_sha256":sha256(b"intent"),
        "metrics":{"cases":1},"results":[{"id":"a","expected":"generic","actual":actual,"elapsed_ms":10}]}),
    };
    let document = || Report {
        kind: Kind::Document,
        body: json!({"dataset_sha256":sha256(b"documents"),
        "cases":1,"passed":1,"results":[{"id":"a","passed":true,"elapsed_ms":100,
            "attachment_sha256":[sha256(b"attachment")] }]}),
    };
    let save = |name, id, mut candidate: Report, baseline: Report, gate| -> Result<()> {
        candidate.body["evaluation"] = json!({"candidate_id":"build-a", "run_id":format!("{id:032x}"), "completed_unix_ms":id});
        let output = compare(&baseline, &candidate, gate)?;
        fs::write(
            directory.join(name),
            format!("\u{feff}MOCON_EVAL_COMPARISON_JSON={output}\n"),
        )?;
        Ok(())
    };
    save(
        "intent-1.log",
        1,
        intent("generic"),
        intent("generic"),
        None,
    )?;
    save(
        "intent-2.log",
        2,
        intent("generic"),
        intent("generic"),
        None,
    )?;
    save("document-1.log", 3, document(), document(), Some(&budget))?;
    save("document-2.log", 4, document(), document(), Some(&budget))?;
    let run = |intents, documents| {
        evaluate(
            &format!(
                "version=1\ncandidate_id='build-a'\n[lanes.intent]\nreports={intents}\n[lanes.document]\nreports={documents}\nrequire_budget=true\n"
            ),
            directory,
        )
    };
    let intents = "['intent-1.log','intent-2.log']";
    let documents = "['document-1.log','document-2.log']";
    assert_eq!(run(intents, documents)?["ready"], true);
    let missing = run("['intent-1.log','intent-2.log','missing.log']", documents)?;
    assert_eq!(missing["ready"], false);
    assert_eq!(missing["lanes"]["intent"]["consecutive_passes"], 0);
    assert_eq!(
        missing["lanes"]["intent"]["assessments"][2]["status"],
        "missing_comparison"
    );
    save(
        "intent-3.log",
        5,
        intent("uncertain"),
        intent("generic"),
        None,
    )?;
    let regression = run("['intent-1.log','intent-2.log','intent-3.log']", documents)?;
    assert_eq!(regression["lanes"]["intent"]["consecutive_passes"], 0);
    save(
        "intent-4.log",
        6,
        intent("generic"),
        intent("generic"),
        None,
    )?;
    save(
        "intent-5.log",
        7,
        intent("generic"),
        intent("generic"),
        None,
    )?;
    assert_eq!(
        run("['intent-3.log','intent-4.log','intent-5.log']", documents)?["ready"],
        true
    );

    let mut changed_baseline = intent("generic");
    changed_baseline.body["baseline_label"] = json!("new");
    save(
        "new-baseline.log",
        8,
        intent("generic"),
        changed_baseline,
        None,
    )?;
    let changed = run(
        "['intent-1.log','intent-2.log','new-baseline.log']",
        documents,
    )?;
    assert_eq!(changed["lanes"]["intent"]["consecutive_passes"], 1);
    assert_eq!(
        changed["lanes"]["intent"]["assessments"][2]["scope_changed"],
        true
    );
    save("no-budget.log", 9, document(), document(), None)?;
    let no_budget = run(
        intents,
        "['document-1.log','document-2.log','no-budget.log']",
    )?;
    assert_eq!(
        no_budget["lanes"]["document"]["assessments"][2]["status"],
        "missing_budget"
    );
    assert_eq!(no_budget["ready"], false);
    save(
        "poorer-baseline.log",
        10,
        intent("uncertain"),
        intent("uncertain"),
        None,
    )?;
    let low_quality = run(
        "['intent-1.log','intent-2.log','poorer-baseline.log']",
        documents,
    )?;
    assert_eq!(
        low_quality["lanes"]["intent"]["assessments"][2]["status"],
        "below_pass_percent"
    );
    assert_eq!(low_quality["ready"], false);

    fs::copy(
        directory.join("intent-1.log"),
        directory.join("intent-copy.log"),
    )?;
    assert!(
        run("['intent-1.log','intent-copy.log']", documents)
            .unwrap_err()
            .to_string()
            .contains("重复使用")
    );
    assert!(
        run("['intent-2.log','intent-1.log']", documents)
            .unwrap_err()
            .to_string()
            .contains("完成时间")
    );
    let foreign = fs::read_to_string(directory.join("intent-2.log"))?.replace("build-a", "build-b");
    fs::write(directory.join("foreign.log"), foreign)?;
    assert!(
        run("['intent-1.log','foreign.log']", documents)
            .unwrap_err()
            .to_string()
            .contains("另一发布候选")
    );
    Ok(())
}
