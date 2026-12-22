use super::{CaseKey, Kind, Report, p95, sha256};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::Path};

pub(super) struct Budget {
    fingerprint: String,
    policy: Policy,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    version: u8,
    max_p95_elapsed_ms: Option<u64>,
    max_p95_increase_percent: Option<f64>,
    quote: Option<QuoteBudget>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct QuoteBudget {
    max_requests_per_trial: Option<u64>,
    max_tool_schema_bytes: Option<u64>,
    max_cost_per_correct_comparison: Option<f64>,
    currency: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
struct Group {
    #[serde(skip_serializing_if = "Option::is_none")]
    goal_mode: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    recovery: Option<bool>,
}

impl Budget {
    pub(super) fn load(path: &Path) -> Result<Self> {
        let source = fs::read_to_string(path).context("无法读取评测预算清单")?;
        Self::parse(&source)
    }

    fn parse(source: &str) -> Result<Self> {
        let policy: Policy = toml::from_str(source).context("评测预算清单格式无效")?;
        ensure!(policy.version == 1, "不支持的评测预算清单版本");
        ensure!(
            policy.max_p95_elapsed_ms.is_some()
                || policy.max_p95_increase_percent.is_some()
                || policy.quote.is_some(),
            "请至少设置一项评测预算"
        );
        if let Some(percent) = policy.max_p95_increase_percent {
            ensure!(
                percent.is_finite() && percent >= 0.0,
                "P95 允许增幅必须为非负有限值"
            );
        }
        if let Some(quote) = &policy.quote {
            ensure!(
                quote.max_requests_per_trial.is_some()
                    || quote.max_tool_schema_bytes.is_some()
                    || quote.max_cost_per_correct_comparison.is_some(),
                "请至少设置一项报价预算"
            );
            if let Some(amount) = quote.max_cost_per_correct_comparison {
                ensure!(
                    amount.is_finite() && amount >= 0.0,
                    "每份正确报价的费用上限必须为非负有限值"
                );
                ensure!(
                    quote.currency.as_deref().is_some_and(|code| code.len() == 3
                        && code.bytes().all(|byte| byte.is_ascii_uppercase())),
                    "报价费用预算需要三个大写字母组成的币种代码"
                );
            } else {
                ensure!(quote.currency.is_none(), "币种仅用于报价费用预算");
            }
        }
        Ok(Self {
            fingerprint: sha256(source.as_bytes()),
            policy,
        })
    }

    pub(super) fn evaluate<'a>(
        &self,
        baseline: &Report,
        candidate: &Report,
        rows: impl Iterator<Item = (&'a CaseKey<'a>, &'a Value, &'a Value)>,
    ) -> Result<Value> {
        ensure!(
            baseline.kind == Kind::Quote || self.policy.quote.is_none(),
            "[quote] 预算只适用于报价报告"
        );
        let mut groups: BTreeMap<Group, (Vec<&Value>, Vec<&Value>)> = BTreeMap::new();
        for (key, previous, next) in rows {
            let (before, after) = groups
                .entry(Group {
                    goal_mode: key.goal_mode,
                    recovery: key.recovery,
                })
                .or_default();
            before.push(previous);
            after.push(next);
        }
        let mut checks = Vec::new();
        for (group, (before, after)) in groups {
            let latency = |rows: &[&Value]| measure(rows, "/elapsed_ms", p95);
            let old = latency(&before);
            let new = latency(&after);
            if let Some(limit) = self.policy.max_p95_elapsed_ms {
                checks.push(check(group, "p95_elapsed_ms", old, new, new, limit));
            }
            if let Some(limit) = self.policy.max_p95_increase_percent {
                let change = old.zip(new).map(|(old, new)| {
                    if old > 0 {
                        (i128::from(new) - i128::from(old)) as f64 * 100.0 / old as f64
                    } else if new == 0 {
                        0.0
                    } else {
                        f64::INFINITY
                    }
                });
                checks.push(check(
                    group,
                    "p95_increase_percent",
                    old,
                    new,
                    change,
                    limit,
                ));
            }
            if let Some(quote) = &self.policy.quote {
                for (name, field, cap) in [
                    (
                        "max_requests_per_trial",
                        "/upstream_requests",
                        quote.max_requests_per_trial,
                    ),
                    (
                        "max_tool_schema_bytes",
                        "/tool_surface/schema_bytes",
                        quote.max_tool_schema_bytes,
                    ),
                ] {
                    if let Some(limit) = cap {
                        let max = |rows: &[&Value]| {
                            measure(rows, field, |values| values.into_iter().max())
                        };
                        let next = max(&after);
                        checks.push(check(group, name, max(&before), next, next, limit));
                    }
                }
                if let Some(limit) = quote.max_cost_per_correct_comparison {
                    let currency = quote.currency.as_deref().context("缺少报价费用预算币种")?;
                    let old = cost(baseline, &before, currency);
                    let next = cost(candidate, &after, currency);
                    let mut check =
                        check(group, "cost_per_correct_comparison", old, next, next, limit);
                    check["currency"] = json!(currency);
                    checks.push(check);
                }
            }
        }
        let passed = checks.iter().all(|check| check["status"] == "passed");
        Ok(json!({"policy_sha256": self.fingerprint, "passed":passed, "checks":checks}))
    }
}

fn measure(
    rows: &[&Value],
    field: &str,
    reduce: impl FnOnce(Vec<u64>) -> Option<u64>,
) -> Option<u64> {
    let values = rows
        .iter()
        .map(|row| row.pointer(field)?.as_u64())
        .collect::<Option<Vec<_>>>()?;
    reduce(values)
}

fn cost(report: &Report, rows: &[&Value], currency: &str) -> Option<f64> {
    if !report.body["price_currency"]
        .as_str()?
        .trim()
        .eq_ignore_ascii_case(currency)
    {
        return None;
    }
    let (amount, count) = rows.iter().try_fold((0.0, 0_u64), |(total, count), row| {
        let amount = row["estimated_cost"]
            .as_f64()
            .filter(|amount| amount.is_finite() && *amount >= 0.0)?;
        let correct = row["passed"].as_bool()? && row["expected_comparison"].as_bool()?;
        Some((total + amount, count + u64::from(correct)))
    })?;
    (count > 0 && amount.is_finite()).then(|| amount / count as f64)
}

fn check<T: Serialize, U: Serialize + PartialOrd + Copy>(
    group: Group,
    metric: &str,
    baseline: Option<T>,
    candidate: Option<T>,
    actual: Option<U>,
    limit: U,
) -> Value {
    let status = match actual {
        Some(value) if value <= limit => "passed",
        Some(_) => "over_budget",
        None => "insufficient_data",
    };
    json!({"group":group,"metric":metric,"status":status,"baseline":baseline,"candidate":candidate,"actual":actual,"limit":limit})
}

#[test]
fn budget_gates_paired_metrics_without_masking_missing_evidence() -> Result<()> {
    use super::compare;

    let gate = Budget::parse(
        "version = 1\nmax_p95_elapsed_ms = 600\nmax_p95_increase_percent = 20\n[quote]\nmax_requests_per_trial = 8\nmax_tool_schema_bytes = 1500\nmax_cost_per_correct_comparison = 0.02\ncurrency = 'CNY'",
    )?;
    let trial = |goal, recovery, ms, cost, requests, schema_bytes| {
        json!({
            "id":"a", "goal_mode":goal, "checkpoint_reached":recovery,
            "elapsed_ms":ms,"attachment_sha256":[sha256(b"left"),sha256(b"right")],
            "expected_comparison":true,"passed":true,"false_completion":false,
            "estimated_cost":cost,"upstream_requests":requests,"tool_surface":{"schema_bytes":schema_bytes}
        })
    };
    let quote = |cases| Report {
        kind: Kind::Quote,
        body: json!({"dataset_sha256":sha256(b"quotes"),
        "price_currency":"CNY", "summary":[{"p95_elapsed_ms":0}], "cases":cases}),
    };
    let baseline = quote([
        trial(false, None, 100, 0.01, 3, 1200),
        trial(true, None, 200, 0.01, 3, 1200),
        trial(false, Some(true), 500, 0.01, 4, 1200),
    ]);
    let mut candidate = quote([
        trial(false, Some(true), 500, 0.01, 9, 1600),
        trial(false, None, 130, 0.04, 3, 1200),
        trial(true, None, 210, 0.01, 3, 1200),
    ]);
    assert_eq!(compare(&baseline, &baseline, Some(&gate))?["passed"], true);
    assert_eq!(compare(&baseline, &candidate, None)?["passed"], true);
    let gated = compare(&baseline, &candidate, Some(&gate))?;
    assert_eq!(gated["passed"], false);
    assert_eq!(gated["regressions"], json!([]));
    let excess: Vec<_> = gated["budget"]["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|check| check["status"] == "over_budget")
        .collect();
    assert_eq!(excess.len(), 4);
    assert_eq!(excess[0]["metric"], "p95_increase_percent");
    assert_eq!(excess[0]["candidate"], 130.0);
    assert_eq!(excess[1]["metric"], "cost_per_correct_comparison");
    assert_eq!(excess[2]["group"]["recovery"], true);
    assert_eq!(excess[2]["metric"], "max_requests_per_trial");
    assert_eq!(excess[3]["metric"], "max_tool_schema_bytes");
    candidate.body["cases"][0]["tool_surface"] = Value::Null;
    candidate.body["price_currency"] = json!("USD");
    let report = compare(&baseline, &candidate, Some(&gate))?;
    let checks = report["budget"]["checks"].as_array().unwrap();
    assert_eq!(
        checks
            .iter()
            .filter(|check| check["metric"] == "cost_per_correct_comparison"
                && check["status"] == "insufficient_data")
            .count(),
        3
    );
    assert!(
        checks
            .iter()
            .any(|check| check["metric"] == "max_tool_schema_bytes"
                && check["status"] == "insufficient_data")
    );

    let intent = |ms: u64| Report {
        kind: Kind::Intent,
        body: json!({"dataset_sha256":sha256(b"intent"),
        "metrics":{"cases":1},"results":[{"id":"a","expected":"generic","actual":"generic","elapsed_ms":ms}]}),
    };
    let latency = Budget::parse("version=1\nmax_p95_increase_percent=20")?;
    assert_eq!(
        compare(&intent(0), &intent(1), Some(&latency))?["budget"]["checks"][0]["status"],
        "over_budget"
    );
    let mut missing = intent(1);
    missing.body["results"][0]["elapsed_ms"] = Value::Null;
    assert_eq!(
        compare(&intent(1), &missing, Some(&latency))?["budget"]["checks"][0]["status"],
        "insufficient_data"
    );
    assert!(compare(&intent(0), &intent(1), Some(&gate)).is_err());
    let exact = 1_u64 << 53;
    let limit = Budget::parse(&format!("version=1\nmax_p95_elapsed_ms={exact}"))?;
    assert_eq!(
        compare(&intent(exact), &intent(exact + 1), Some(&limit))?["budget"]["checks"][0]["status"],
        "over_budget"
    );
    Ok(())
}
