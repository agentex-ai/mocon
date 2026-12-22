use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    env, fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

#[path = "eval_batch.rs"]
mod batch;
#[cfg(feature = "desktop")]
pub(crate) use batch::{BatchProgress, run_batch_observed};
#[cfg(test)]
pub(crate) use batch::run_batch;
#[path = "eval_budget.rs"]
mod budget;
#[path = "eval_release.rs"]
mod release;
pub(crate) use batch::{batch_from_env, freeze_skill_input};
pub(crate) use release::release_from_env;

pub(crate) fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub(crate) fn p95(mut times: Vec<u64>) -> Option<u64> {
    times.sort_unstable();
    times
        .len()
        .checked_mul(95)
        .map(|len| len.div_ceil(100))
        .and_then(|rank| rank.checked_sub(1))
        .and_then(|index| times.get(index))
        .copied()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Intent,
    Document,
    Quote,
    Skill,
}

#[derive(Deserialize, Serialize)]
struct Evaluation {
    candidate_id: String,
    run_id: String,
    completed_unix_ms: u64,
}

pub(crate) fn validate_candidate_id(id: &str) -> Result<()> {
    ensure!(
        (1..=200).contains(&id.len()) && id.trim() == id && !id.chars().any(char::is_control),
        "发布候选标识无效"
    );
    Ok(())
}

impl Evaluation {
    fn validate(&self) -> Result<()> {
        validate_candidate_id(&self.candidate_id)?;
        ensure!(
            self.run_id.len() == 32 && self.run_id.bytes().all(|byte| byte.is_ascii_hexdigit()),
            "评测运行标识无效"
        );
        ensure!(self.completed_unix_ms > 0, "评测完成时间无效");
        Ok(())
    }
}

pub(crate) fn stamp_report(report: &mut Value) -> Result<()> {
    let candidate_id = match env::var("MOCON_EVAL_CANDIDATE_ID") {
        Ok(id) => id,
        Err(env::VarError::NotPresent) => return Ok(()),
        Err(error) => return Err(error).context("发布候选标识需要 UTF-8"),
    };
    stamp_report_for(report, &candidate_id)
}

pub(crate) fn stamp_report_for(report: &mut Value, candidate_id: &str) -> Result<()> {
    validate_candidate_id(candidate_id)?;
    let mut random = [0; 16];
    getrandom::fill(&mut random)
        .map_err(|error| anyhow::anyhow!("无法生成评测运行标识：{error}"))?;
    let evaluation = Evaluation {
        candidate_id: candidate_id.to_owned(),
        run_id: random.iter().map(|byte| format!("{byte:02x}")).collect(),
        completed_unix_ms: u64::try_from(
            SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis(),
        )?,
    };
    report["evaluation"] = serde_json::to_value(evaluation)?;
    Ok(())
}

struct Report {
    kind: Kind,
    body: Value,
}

fn parse_report(log: &str) -> Result<Report> {
    let mut reports = log.lines().filter_map(|line| {
        let line = line.trim().trim_start_matches('\u{feff}');
        [
            (Kind::Intent, "MOCON_INTENT_EVAL_JSON="),
            (Kind::Document, "MOCON_DOCUMENT_EVAL_JSON="),
            (Kind::Quote, "MOCON_QUOTE_EVAL_JSON="),
            (Kind::Skill, "MOCON_SKILL_EVAL_JSON="),
        ]
        .into_iter()
        .find_map(|(kind, prefix)| line.strip_prefix(prefix).map(|body| (kind, body)))
    });
    let (kind, json) = reports.next().context("文件中缺少 Mocon 评测报告")?;
    ensure!(reports.next().is_none(), "每个文件应只包含一份评测报告");
    let body = serde_json::from_str(json).context("评测报告 JSON 无效")?;
    Ok(Report { kind, body })
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
struct CaseKey<'a> {
    id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    goal_mode: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    recovery: Option<bool>,
}

fn hash(value: &Value) -> Option<&str> {
    value.as_str().filter(|digest| valid_digest(digest))
}

pub(crate) fn valid_digest(digest: &str) -> bool {
    digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
}

impl Report {
    fn loaded_skill(&self) -> Result<(&str, &str)> {
        let skill = &self.body["loaded_skill"];
        let id = skill["id"]
            .as_str()
            .filter(|id| !id.is_empty())
            .context("技能报告缺少技能标识")?;
        let digest = hash(&skill["sha256"]).context("技能报告缺少已加载的技能指纹")?;
        Ok((id, digest))
    }

    fn cases(&self) -> Result<BTreeMap<CaseKey<'_>, &Value>> {
        let body = &self.body;
        let rows = body[if self.kind == Kind::Quote {
            "cases"
        } else {
            "results"
        }]
        .as_array()
        .filter(|rows| !rows.is_empty())
        .context("报告缺少逐样本结果")?;
        let count_matches = match self.kind {
            Kind::Intent => body["metrics"]["cases"] == rows.len(),
            Kind::Document | Kind::Skill => body["cases"] == rows.len(),
            Kind::Quote => true,
        };
        ensure!(count_matches, "报告的逐样本结果不完整");
        let mut cases = BTreeMap::new();
        for row in rows {
            let id = row["id"]
                .as_str()
                .filter(|id| !id.is_empty())
                .context("报告中的样本缺少 ID")?;
            let key = if self.kind == Kind::Quote {
                let goal = row["goal_mode"]
                    .as_bool()
                    .context("报价报告缺少 Goal Mode 标记")?;
                let recovery = row
                    .get("checkpoint_reached")
                    .context("报价报告缺少续跑标记")?;
                ensure!(
                    recovery.is_null() || recovery.is_boolean(),
                    "报价报告的续跑标记无效"
                );
                CaseKey {
                    id,
                    goal_mode: Some(goal),
                    recovery: Some(!recovery.is_null()),
                }
            } else {
                CaseKey {
                    id,
                    goal_mode: None,
                    recovery: None,
                }
            };
            if self.kind != Kind::Intent {
                ensure!(
                    row["attachment_sha256"].as_array().is_some_and(|values| {
                        (self.kind == Kind::Skill || !values.is_empty())
                            && values.iter().all(|value| hash(value).is_some())
                    }),
                    "样本 {id} 缺少附件指纹，请重新运行完整评测"
                );
            }
            ensure!(cases.insert(key, row).is_none(), "报告包含重复试验 {id}");
        }
        Ok(cases)
    }

    fn metrics(&self) -> Value {
        let body = &self.body;
        match self.kind {
            Kind::Intent => body["metrics"].clone(),
            Kind::Quote => json!({"runs":body["summary"], "recovery":body["recovery_summary"]}),
            Kind::Document | Kind::Skill => {
                let times: Vec<_> = body["results"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(|row| row["elapsed_ms"].as_u64())
                    .collect();
                let mut metrics = json!({"cases":body["cases"], "passed":body["passed"], "p95_elapsed_ms":p95(times)});
                if self.kind == Kind::Skill {
                    metrics["loaded_skill"] = body["loaded_skill"].clone();
                    if let Some(snapshot) = body.get("dataset_snapshot_sha256") {
                        metrics["dataset_snapshot_sha256"] = snapshot.clone();
                    }
                }
                metrics
            }
        }
    }
}

fn passed(kind: Kind, row: &Value) -> Result<bool> {
    match kind {
        Kind::Intent => {
            let expected = row["expected"].as_str().context("意图报告缺少预期结果")?;
            let actual = row["actual"].as_str().context("意图报告缺少实际结果")?;
            Ok(expected == actual)
        }
        Kind::Document | Kind::Quote | Kind::Skill => {
            row["passed"].as_bool().context("报告缺少样本验收结论")
        }
    }
}

fn wrong_offer(row: &Value) -> bool {
    row["actual"].as_str().is_some_and(|actual| {
        (actual == "generic" || actual.starts_with("workflow:")) && row["actual"] != row["expected"]
    })
}

fn compare(
    baseline: &Report,
    candidate: &Report,
    budget: Option<&budget::Budget>,
) -> Result<Value> {
    let kind = baseline.kind;
    ensure!(kind == candidate.kind, "基线和候选属于不同评测");
    if kind == Kind::Skill {
        ensure!(
            baseline.loaded_skill()?.0 == candidate.loaded_skill()?.0,
            "基线与候选加载了不同技能"
        );
    }
    let source =
        hash(&baseline.body["dataset_sha256"]).context("基线缺少清单指纹，请重新运行评测")?;
    let target =
        hash(&candidate.body["dataset_sha256"]).context("候选缺少清单指纹，请重新运行评测")?;
    ensure!(source == target, "基线与候选的数据集清单内容不同");
    let before = baseline.cases()?;
    let after = candidate.cases()?;
    ensure!(
        before.keys().eq(after.keys()),
        "基线与候选的样本或运行模式不同"
    );

    let mut regressions = Vec::new();
    let mut improvements = Vec::new();
    let mut baseline_passed_cases = 0;
    let mut passed_cases = 0;
    for (key, &prior) in &before {
        let next = after[key];
        ensure!(
            prior["attachment_sha256"] == next["attachment_sha256"],
            "样本 {} 的附件内容变化",
            key.id
        );
        let prior_passed = passed(kind, prior)?;
        let next_passed = passed(kind, next)?;
        baseline_passed_cases += usize::from(prior_passed);
        passed_cases += usize::from(next_passed);
        let mut reasons = Vec::new();
        if prior_passed && !next_passed {
            reasons.push("此前通过的样本未通过");
        }
        match kind {
            Kind::Intent => {
                ensure!(
                    prior["expected"] == next["expected"],
                    "样本 {} 的标注变化",
                    key.id
                );
                if next["actual"] == "error" {
                    reasons.push("推荐服务异常");
                }
                if !wrong_offer(prior) && wrong_offer(next) {
                    reasons.push("新增错误推荐");
                }
            }
            Kind::Quote
                if prior["false_completion"] == false && next["false_completion"] == true =>
            {
                reasons.push("未验收的报价误报完成");
            }
            Kind::Document => {
                for (field, reason) in [("broken_links", "断链增加"), ("wrong_links", "错链增加")]
                {
                    if let (Some(old), Some(new)) = (prior[field].as_u64(), next[field].as_u64())
                        && new > old
                    {
                        reasons.push(reason);
                    }
                }
            }
            Kind::Skill => {
                if prior_passed && !next_passed {
                    for (check, message) in [
                        ("reply", "回复与标注不同"),
                        ("artifacts", "交付文件与标注不同"),
                    ] {
                        if next["failed_checks"]
                            .as_array()
                            .is_some_and(|checks| checks.iter().any(|actual| actual == check))
                        {
                            reasons.push(message);
                        }
                    }
                }
            }
            Kind::Quote => {}
        }
        if !reasons.is_empty() {
            let status = match kind {
                Kind::Intent => "actual",
                Kind::Document | Kind::Skill => "run_status",
                Kind::Quote => "outcome",
            };
            regressions.push(json!({"case":key,"baseline":prior[status],"candidate":next[status],"reasons":reasons}));
        } else if !prior_passed && next_passed {
            improvements.push(key);
        }
    }
    let mut result = json!({"kind":kind,"passed":regressions.is_empty(),"regressions":regressions,"improvements":improvements,
        "case_counts":{"baseline_passed":baseline_passed_cases,"candidate_passed":passed_cases,"total":after.len()},
        "baseline":baseline.metrics(),"candidate":candidate.metrics()});
    if let Some(evaluation) = candidate.body.get("evaluation") {
        let evaluation: Evaluation =
            serde_json::from_value(evaluation.clone()).context("候选评测的运行信息无效")?;
        evaluation.validate()?;
        result["evidence"] = json!({"evaluation":evaluation,"dataset_sha256":target,
            "baseline_sha256":sha256(&serde_json::to_vec(&baseline.body)?),
            "candidate_sha256":sha256(&serde_json::to_vec(&candidate.body)?),
            "passed_cases":passed_cases,"total_cases":after.len()});
    }
    if let Some(budget) = budget {
        let report = budget.evaluate(
            baseline,
            candidate,
            before.iter().map(|(key, &prior)| (key, prior, after[key])),
        )?;
        result["passed"] = json!(regressions.is_empty() && report["passed"] == true);
        result["budget"] = report;
    }
    Ok(result)
}

pub(crate) fn compare_report_files(
    baseline: &Path,
    candidate: &Path,
    budget: Option<&Path>,
) -> Result<Value> {
    compare_selected_reports(baseline, candidate, budget, None)
}

#[cfg(feature = "desktop")]
pub(crate) fn compare_skill_report_files(
    baseline: &Path,
    candidate: &Path,
    budget: Option<&Path>,
    versions: (&str, &str),
) -> Result<Value> {
    compare_selected_reports(baseline, candidate, budget, Some(versions))
}

#[cfg(feature = "desktop")]
pub(crate) fn compare_skill_runs(
    baseline: Value,
    candidate: Value,
    versions: (&str, &str),
) -> Result<Value> {
    compare_loaded_reports(
        &Report {
            kind: Kind::Skill,
            body: baseline,
        },
        &Report {
            kind: Kind::Skill,
            body: candidate,
        },
        None,
        Some(versions),
    )
}

fn compare_selected_reports(
    baseline: &Path,
    candidate: &Path,
    budget: Option<&Path>,
    versions: Option<(&str, &str)>,
) -> Result<Value> {
    let load = |path: &Path, label: &str| -> Result<Report> {
        let text = fs::read_to_string(path).with_context(|| format!("无法读取{label}"))?;
        parse_report(&text).with_context(|| format!("无法解析{label}"))
    };
    let baseline = load(baseline, "基线报告")?;
    let candidate = load(candidate, "候选报告")?;
    let budget = budget.map(budget::Budget::load).transpose()?;
    compare_loaded_reports(&baseline, &candidate, budget.as_ref(), versions)
}

fn compare_loaded_reports(
    baseline: &Report,
    candidate: &Report,
    budget: Option<&budget::Budget>,
    versions: Option<(&str, &str)>,
) -> Result<Value> {
    let review = versions
        .map(|(previous, current)| -> Result<_> {
            let stamp =
                |report: &Report, label: &str, digest: &str| -> Result<(Evaluation, String)> {
                    let evaluation: Evaluation =
                        serde_json::from_value(report.body["evaluation"].clone())
                            .with_context(|| format!("{label}缺少技能版本标识"))?;
                    evaluation.validate()?;
                    let version = if report.kind == Kind::Skill {
                        report.loaded_skill()?.1.to_owned()
                    } else {
                        evaluation.candidate_id.clone()
                    };
                    ensure!(version == digest, "{label}的技能版本指纹不匹配");
                    Ok((evaluation, version))
                };
            let (base, base_version) = stamp(baseline, "基线报告", previous)?;
            let (next, next_version) = stamp(candidate, "候选报告", current)?;
            ensure!(base.run_id != next.run_id, "基线和候选需要两次独立评测");
            let mut old = serde_json::to_value(base)?;
            let mut new = serde_json::to_value(next)?;
            old["version_sha256"] = json!(base_version);
            new["version_sha256"] = json!(next_version);
            let source = if baseline.kind == Kind::Skill && candidate.kind == Kind::Skill {
                "loaded_skill"
            } else {
                "declared"
            };
            Ok(json!({"baseline":old,"candidate":new,"source":source}))
        })
        .transpose()?;
    let mut result = compare(baseline, candidate, budget)?;
    if let Some(review) = review {
        result["skill_versions"] = review;
    }
    Ok(result)
}

pub(crate) fn compare_from_env() -> Result<()> {
    let baseline = env::var_os("MOCON_EVAL_BASELINE").context("请指定 MOCON_EVAL_BASELINE")?;
    let candidate = env::var_os("MOCON_EVAL_CANDIDATE").context("请指定 MOCON_EVAL_CANDIDATE")?;
    let budget = env::var_os("MOCON_EVAL_BUDGET");
    let result = compare_report_files(
        Path::new(&baseline),
        Path::new(&candidate),
        budget.as_deref().map(Path::new),
    )?;
    println!("MOCON_EVAL_COMPARISON_JSON={result}");
    if result["regressions"]
        .as_array()
        .is_some_and(|rows| !rows.is_empty())
    {
        bail!("候选评测出现回退");
    }
    ensure!(result["passed"] == true, "候选评测超出预算或缺少测量数据");
    Ok(())
}

#[test]
#[ignore = "requires saved Mocon baseline and candidate reports"]
fn compare_saved_reports() -> Result<()> {
    compare_from_env()
}

#[test]
fn checks_case_identity_and_rejects_uncompensated_regressions() -> Result<()> {
    let quote = |rows| -> Result<Report> {
        let body = json!({"dataset_sha256":sha256(b"suite"), "cases":rows});
        parse_report(&format!(
            "\u{feff}running 1 test\nMOCON_QUOTE_EVAL_JSON={body}\n"
        ))
    };
    let row = |goal, passed, outcome| {
        json!({"id":"part-a", "goal_mode":goal, "checkpoint_reached":null,
        "attachment_sha256":[sha256(b"left"), sha256(b"right")], "passed":passed,
        "false_completion":false, "outcome":outcome})
    };
    let baseline = quote([
        row(false, true, "completed"),
        row(true, false, "run_failed"),
    ])?;
    let mut candidate = quote([
        row(true, true, "completed"),
        row(false, false, "run_failed"),
    ])?;
    let comparison = compare(&baseline, &candidate, None)?;
    assert_eq!(comparison["passed"], false);
    assert_eq!(comparison["regressions"][0]["case"]["goal_mode"], false);
    assert_eq!(comparison["improvements"][0]["goal_mode"], true);
    candidate.body["cases"][0]["attachment_sha256"][0] = json!(sha256(b"changed"));
    assert!(
        compare(&baseline, &candidate, None)
            .unwrap_err()
            .to_string()
            .contains("附件内容变化")
    );

    let document = |broken_links| -> Result<Report> {
        let body = json!({"dataset_sha256":sha256(b"documents"),"cases":1,"passed":0,
            "results":[{"id":"pdf","passed":false,"run_status":"complete","broken_links":broken_links,
                "wrong_links":0,"attachment_sha256":[sha256(b"attachment")],"elapsed_ms":10}]});
        parse_report(&format!("MOCON_DOCUMENT_EVAL_JSON={body}"))
    };
    let result = compare(&document(0)?, &document(1)?, None)?;
    assert_eq!(result["regressions"][0]["reasons"], json!(["断链增加"]));
    Ok(())
}
