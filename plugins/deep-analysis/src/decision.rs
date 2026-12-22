use super::{EvidenceMode, Source, append_findings, inline, verify_analysis};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeSet, fmt::Write};

pub const FILE: &str = "方案决策.md";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Decision {
    requirements: Vec<usize>,
    options: Vec<OptionRow>,
    recommended: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OptionRow {
    name: String,
    finding: Option<usize>,
    checks: Vec<Check>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Check {
    status: Status,
    finding: Option<usize>,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Status {
    Meets,
    Fails,
    Unknown,
}

pub fn properties() -> Value {
    let mut properties = super::properties();
    let findings = &mut properties["findings"]["items"];
    findings["required"] = json!(["kind", "evidence"]);
    findings["properties"]["claim"]["description"] =
        json!("fact 省略，由宿主从首条引文生成。inference 填写推断。");
    for key in ["evidence", "counterevidence"] {
        let citation = &mut findings["properties"][key]["items"];
        citation["required"] = json!(["source"]);
        citation["properties"]["line"] = json!({"type":"integer", "minimum":1,
            "description":"使用原文行号时，只提交 source 和 line。"});
        citation["properties"]["quote"]["description"] =
            json!("整行太长或缺少行号时，提交 source 和一段逐字引文。");
    }
    let finding = json!({"type":["integer","null"], "minimum":1,
        "description":"已提交的 findings 中从 1 开始的序号。没有可核对依据时填 null。"});
    properties["decision"] = json!({
        "type":"object", "additionalProperties":false,
        "properties":{
            "requirements":{"type":"array", "maxItems":5, "uniqueItems":true,
                "items":{"type":"integer", "minimum":1},
                "description":"必选约束对应的 fact 序号，逐字引用用户任务正文或本轮附件。"},
            "options":{"type":"array", "minItems":2, "maxItems":4, "items":{
                "type":"object", "additionalProperties":false,
                "properties":{
                    "name":{"type":"string", "maxLength":80}, "finding":finding,
                    "checks":{"type":"array", "maxItems":5, "description":"按 requirements 的顺序逐项判断。", "items":{
                        "type":"object", "additionalProperties":false,
                        "properties":{"status":{"type":"string", "enum":["meets","fails","unknown"]}, "finding":finding},
                        "required":["status", "finding"]
                    }}
                },
                "required":["name", "finding", "checks"]
            }},
            "recommended":{"type":["integer","null"], "minimum":1,
                "description":"从 1 开始的候选方案序号。方案须有依据且所有必选约束已满足，否则填 null。"}
        },
        "required":["requirements", "options", "recommended"]
    });
    properties
}

pub fn verify(
    mut args: Value,
    sources: &[Option<Source<'_>>],
    attachment_count: usize,
) -> Result<(String, String)> {
    let decision: Decision = serde_json::from_value(
        args.as_object_mut()
            .and_then(|args| args.remove("decision"))
            .context("缺少方案比较")?,
    )
    .context("方案比较参数格式无效")?;
    let verified = verify_analysis(args, sources, EvidenceMode::Decision)?;
    let report: Value = serde_json::from_str(&verified)?;
    let findings = report["findings"].as_array().context("缺少已核对的依据")?;
    let finding = |index: usize| {
        index
            .checked_sub(1)
            .and_then(|index| findings.get(index))
            .with_context(|| format!("找不到已核对的依据 {index}"))
    };
    ensure!(
        (2..=4).contains(&decision.options.len()),
        "请提交 2–4 个候选方案"
    );
    ensure!(decision.requirements.len() <= 5, "最多核对五项必选约束");
    let mut requirements = Vec::new();
    let mut requirement_names = BTreeSet::new();
    for index in decision.requirements {
        let fact = finding(index)?;
        let claim = fact["claim"].as_str().context("缺少约束正文")?.trim();
        ensure!(
            fact["kind"] == "fact"
                && fact["evidence"].as_array().is_some_and(|citations| {
                    citations.iter().any(|cite| {
                        cite["quote"] == claim
                            && cite["source"]
                                .as_u64()
                                .is_some_and(|source| source <= attachment_count as u64)
                    })
                }),
            "必选约束 {index} 须逐字引用用户任务正文或本轮附件"
        );
        ensure!(requirement_names.insert(claim), "必选约束重复");
        requirements.push(claim);
    }
    let mut names = BTreeSet::new();
    for option in &decision.options {
        let name = option.name.trim();
        ensure!(
            (1..=80).contains(&name.chars().count()) && !name.chars().any(char::is_control),
            "候选方案名称须为一行 1–80 字"
        );
        ensure!(names.insert(name.to_lowercase()), "候选方案名称重复");
        ensure!(
            option.checks.len() == requirements.len(),
            "每个方案须逐项核对所有必选约束"
        );
        if let Some(index) = option.finding {
            finding(index)?;
        }
        for check in &option.checks {
            if let Some(index) = check.finding {
                finding(index)?;
            } else {
                ensure!(
                    check.status == Status::Unknown,
                    "确认符合或不符合约束时须提供依据"
                );
            }
        }
    }

    // ponytail: the model interprets evidence. A recommendation is gated on
    // checked constraints and evidence references, without numeric scores.
    let mut markdown = "# 方案决策\n\n".to_owned();
    if let Some(index) = decision.recommended {
        let option = index
            .checked_sub(1)
            .and_then(|index| decision.options.get(index))
            .context("推荐须指向已比较的候选方案")?;
        let basis = option.finding.context("推荐方案须提供整体依据")?;
        ensure!(
            option
                .checks
                .iter()
                .all(|check| check.status == Status::Meets),
            "推荐方案须满足全部必选约束。未满足或待确认时请选择其他方案或将 recommended 设为 null"
        );
        writeln!(
            markdown,
            "建议采用 **{}**（依据 {basis}）\n",
            inline(option.name.trim())
        )?;
    } else {
        markdown.push_str("暂不推荐方案。请结合下列依据和待确认问题判断。\n\n");
    }
    for option in &decision.options {
        writeln!(markdown, "## {}\n", inline(option.name.trim()))?;
        if let Some(index) = option.finding {
            let claim = finding(index)?["claim"]
                .as_str()
                .context("缺少方案依据正文")?;
            writeln!(markdown, "{}（依据 {index}）\n", inline(claim.trim()))?;
        }
        for (check, label) in option.checks.iter().zip(&requirements) {
            let status = match check.status {
                Status::Meets => "符合",
                Status::Fails => "不符合",
                Status::Unknown => "待确认",
            };
            write!(markdown, "- **{status}** · {}", inline(label))?;
            if let Some(index) = check.finding {
                write!(markdown, "（依据 {index}）")?;
            }
            markdown.push('\n');
        }
        markdown.push('\n');
    }
    markdown.push_str("## 原文依据\n\n");
    append_findings(&mut markdown, &report, attachment_count)?;
    Ok((verified, markdown))
}
