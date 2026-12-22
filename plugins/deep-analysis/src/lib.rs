use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
};

pub mod decision;
mod report;
pub use report::{REPORT_FILE, report_html, report_source, saved_report};

pub const NAME: &str = "verify_evidence";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const SUMMARY_FILE: &str = "核对摘要.md";

pub fn requested_summary(prompt: &str) -> bool {
    matches!(
        analysis_command(prompt),
        Some("核对摘要" | "核对总结" | "核对网页摘要")
    )
}

pub fn requested_web_summary(prompt: &str) -> bool {
    analysis_command(prompt) == Some("核对网页摘要")
}

pub fn requested_report(prompt: &str) -> bool {
    analysis_command(prompt) == Some("分析报告")
}

fn analysis_command(prompt: &str) -> Option<&str> {
    let (command, task) = prompt.split_once(['：', ':'])?;
    let command = command.trim();
    let command = command.strip_prefix('请').unwrap_or(command).trim_start();
    let command = command.strip_prefix("帮我").unwrap_or(command).trim_start();
    (!task.trim().is_empty()).then_some(command)
}

pub struct Source<'a> {
    pub name: &'a str,
    pub text: &'a str,
    pub url: Option<&'a str>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Analysis {
    findings: Vec<Finding>,
    open_questions: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Finding {
    claim: Option<String>,
    kind: Kind,
    evidence: Vec<Citation>,
    #[serde(default)]
    counterevidence: Vec<Citation>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Fact,
    Inference,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Citation {
    source: usize,
    quote: Option<String>,
    line: Option<usize>,
}

pub fn properties() -> Value {
    let citations = json!({"type":"array", "maxItems":5, "items":{
        "type":"object", "properties":{
            "source":{"type":"integer", "minimum":0, "description":"附件编号或网页、项目资料和 Wiki 工具返回的 source。0 表示用户任务正文。"},
            "quote":{"type":"string", "description":"逐字引文，保留原文标点。"}
        }, "required":["source", "quote"], "additionalProperties":false
    }});
    json!({
        "findings":{"type":"array", "maxItems":10, "items":{
            "type":"object", "properties":{
                "claim":{"type":"string"}, "kind":{"type":"string", "enum":["fact","inference"]},
                "evidence":citations, "counterevidence":citations
            }, "required":["claim","kind","evidence"], "additionalProperties":false
        }},
        "open_questions":{"type":"array", "maxItems":10, "items":{"type":"string"}}
    })
}

pub fn verify(args: Value, sources: &[Option<Source<'_>>]) -> Result<String> {
    verify_analysis(args, sources, EvidenceMode::Analysis)
}

pub fn verify_summary(args: Value, sources: &[Option<Source<'_>>]) -> Result<String> {
    verify_analysis(args, sources, EvidenceMode::Summary)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EvidenceMode {
    Analysis,
    Summary,
    Decision,
}

fn verify_analysis(
    args: Value,
    sources: &[Option<Source<'_>>],
    mode: EvidenceMode,
) -> Result<String> {
    let analysis: Analysis = serde_json::from_value(args).context("分析参数格式无效")?;
    ensure!(
        analysis.findings.len() <= 10 && analysis.open_questions.len() <= 10,
        "每次最多提交十条结论和十个待确认问题"
    );
    ensure!(
        !analysis.findings.is_empty() || !analysis.open_questions.is_empty(),
        "请至少提交一条结论或待确认问题"
    );
    let mut findings = Vec::new();
    for (index, finding) in analysis.findings.into_iter().enumerate() {
        ensure!(
            !finding.evidence.is_empty(),
            "第 {} 条结论须有原文引用",
            index + 1
        );
        let evidence = verify_citations(&finding.evidence, sources, mode)
            .with_context(|| format!("第 {} 条结论的依据", index + 1))?;
        // ponytail: the decision memo uses the already-verified quote as fact text.
        let claim = if mode == EvidenceMode::Decision && matches!(finding.kind, Kind::Fact) {
            evidence[0]["quote"].as_str().context("缺少已核对的引文")?
        } else {
            finding.claim.as_deref().context("缺少结论正文")?
        };
        ensure!(
            (1..=600).contains(&claim.trim().chars().count()),
            "结论须为 1–600 字"
        );
        if mode == EvidenceMode::Summary && matches!(finding.kind, Kind::Fact) {
            ensure!(
                evidence
                    .iter()
                    .any(|citation| citation["quote"] == claim.trim()),
                "第 {} 条事实摘录须与一段已核对的依据逐字相同",
                index + 1
            );
        }
        let counterevidence = verify_citations(&finding.counterevidence, sources, mode)
            .with_context(|| format!("第 {} 条结论的反证", index + 1))?;
        findings.push(json!({"claim":claim, "kind":finding.kind, "evidence":evidence, "counterevidence":counterevidence}));
    }
    for question in &analysis.open_questions {
        ensure!(
            (1..=300).contains(&question.trim().chars().count()),
            "待确认问题须为 1–300 字"
        );
    }
    let output = serde_json::to_string(
        &json!({"findings":findings, "open_questions":analysis.open_questions}),
    )?;
    ensure!(
        output.len() <= 24 * 1024,
        "分析结果超过 24 KiB，请减少结论或缩短引文"
    );
    Ok(output)
}

pub fn summary_markdown(verified: &str, attachment_count: usize) -> Result<String> {
    let report: Value = serde_json::from_str(verified)?;
    let mut output = "# 核对摘要\n\n".to_owned();
    append_findings(&mut output, &report, attachment_count)?;
    Ok(output)
}

fn append_findings(output: &mut String, report: &Value, attachment_count: usize) -> Result<()> {
    for (index, finding) in report["findings"]
        .as_array()
        .context("缺少已核对的结论")?
        .iter()
        .enumerate()
    {
        let kind = match finding["kind"].as_str() {
            Some("fact") => "事实摘录",
            Some("inference") => "推断",
            _ => anyhow::bail!("结论类型无效"),
        };
        let claim = finding["claim"].as_str().context("缺少结论正文")?.trim();
        writeln!(output, "{}. **{kind}** {}\n", index + 1, inline(claim))?;
        for (key, label) in [("evidence", "依据"), ("counterevidence", "反证")] {
            for cite in finding[key].as_array().context("缺少引文")? {
                let from = cite["from_line"].as_u64().context("缺少原文行号")?;
                let to = cite["to_line"].as_u64().context("缺少原文行号")?;
                let range = if from == to {
                    format!("第 {from} 行")
                } else {
                    format!("第 {from}–{to} 行")
                };
                let name = cite["name"].as_str().context("缺少来源名")?;
                let source = cite["source"].as_u64().context("缺少来源编号")?;
                let location = format!("{} · {range}", inline(name));
                let url = cite["url"].as_str();
                let link = if let Some(url) = url.filter(|url| {
                    !url.chars()
                        .any(|ch| ch.is_whitespace() || ch.is_control() || matches!(ch, '<' | '>'))
                        && [
                            "https://",
                            "http://",
                            "mocon-context:",
                            "mocon-wiki:",
                            "mocon-web:",
                        ]
                        .iter()
                        .any(|prefix| url.starts_with(prefix))
                }) {
                    Some(url.to_owned())
                } else if url.is_none() && (1..=attachment_count as u64).contains(&source) {
                    Some(format!("mocon-attachment:{source}/{from}"))
                } else {
                    None
                };
                if let Some(url) = link {
                    if url.starts_with("mocon-")
                        && url.split_once(':').is_some_and(|(_, target)| {
                            target
                                .bytes()
                                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'/')
                        })
                    {
                        writeln!(output, "    **{label}** [{location}]({url})\n")?;
                    } else {
                        writeln!(output, "    **{label}** [{location}](<{url}>)\n")?;
                    }
                } else {
                    writeln!(output, "    **{label}** {location}\n")?;
                }
                let quote = cite["quote"].as_str().context("缺少原文引文")?;
                if key == "counterevidence" || quote != claim {
                    for line in quote.lines() {
                        writeln!(output, "    > {}", escape_markdown(line))?;
                    }
                    output.push('\n');
                }
            }
        }
    }
    let questions = report["open_questions"]
        .as_array()
        .context("缺少待确认问题")?;
    if !questions.is_empty() {
        output.push_str("## 待确认问题\n\n");
        for question in questions {
            writeln!(
                output,
                "- {}",
                inline(question.as_str().context("待确认问题无效")?)
            )?;
        }
    }
    Ok(())
}

fn inline(text: &str) -> String {
    escape_markdown(&text.replace(['\r', '\n'], " "))
}

pub fn references(verified: &str) -> Option<String> {
    format_references(verified, false)
}

pub fn references_with_quotes(verified: &str) -> Option<String> {
    format_references(verified, true)
}

fn format_references(verified: &str, include_quotes: bool) -> Option<String> {
    let result: Value = serde_json::from_str(verified).ok()?;
    let mut sources = BTreeMap::<_, (BTreeSet<_>, BTreeSet<_>)>::new();
    for finding in result["findings"].as_array()? {
        for key in ["evidence", "counterevidence"] {
            for citation in finding[key].as_array()? {
                let source = (
                    citation["source"].as_u64()?,
                    citation["name"].as_str()?,
                    citation["url"].as_str(),
                );
                let lines = (
                    citation["from_line"].as_u64()?,
                    citation["to_line"].as_u64()?,
                );
                let (ranges, quotes) = sources.entry(source).or_default();
                ranges.insert(lines);
                if include_quotes {
                    quotes.insert(citation["quote"].as_str()?);
                }
            }
        }
    }
    if sources.is_empty() {
        return Some(String::new());
    }
    let mut output = "**已核对的出处**\n\n".to_owned();
    for ((_, name, url), (lines, quotes)) in sources {
        let escaped = escape_markdown(name);
        if let Some((file, hash, line)) = url.and_then(|url| {
            let (source, line) = url.rsplit_once('/')?;
            let (file, hash) = project_file(source)?;
            Some((file, hash, positive_number(line)?))
        }) {
            let _ = writeln!(
                output,
                "- [{escaped} · 第 {line} 行](mocon-context:{file}/{hash}/{line})"
            );
        } else if let Some((hash, line)) = url.and_then(|url| {
            let (source, line) = url.rsplit_once('/')?;
            Some((wiki_hash(source)?, positive_number(line)?))
        }) {
            let _ = writeln!(
                output,
                "- [{escaped} · 第 {line} 行](mocon-wiki:{hash}/{line})"
            );
        } else if let Some(url) = url.filter(|url| {
            (url.starts_with("https://") || url.starts_with("http://"))
                && !url
                    .chars()
                    .any(|ch| ch.is_whitespace() || ch.is_control() || matches!(ch, '<' | '>'))
        }) {
            let _ = writeln!(output, "- [{escaped}](<{url}>)");
        } else {
            let ranges: Vec<_> = lines
                .into_iter()
                .map(|(from, to)| {
                    if from == to {
                        format!("第 {from} 行")
                    } else {
                        format!("第 {from}–{to} 行")
                    }
                })
                .collect();
            let _ = writeln!(output, "- 「{escaped}」，{}", ranges.join("、"));
        }
        for quote in quotes {
            output.push('\n');
            for line in quote.lines() {
                let _ = writeln!(output, "  > {}", escape_markdown(line));
            }
            output.push('\n');
        }
    }
    Some(output)
}

fn escape_markdown(text: &str) -> String {
    let mut escaped = String::new();
    for ch in text.chars().filter(|ch| !ch.is_control()) {
        if matches!(
            ch,
            '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '&' | '~'
        ) {
            escaped.push('\\');
        }
        escaped.push(ch);
    }
    escaped
}

fn verify_citations(
    citations: &[Citation],
    sources: &[Option<Source<'_>>],
    mode: EvidenceMode,
) -> Result<Vec<Value>> {
    ensure!(citations.len() <= 5, "每项最多引用五段原文");
    citations
        .iter()
        .map(|citation| {
            let source = sources
                .get(citation.source)
                .and_then(Option::as_ref)
                .with_context(|| format!("没有可读取的来源 {}", citation.source))?;
            let (offset, quote) = if let Some(line) = citation.line {
                ensure!(
                    mode == EvidenceMode::Decision && citation.quote.is_none(),
                    "请选择行号或逐字引文中的一种"
                );
                let index = line.checked_sub(1).context("行号从 1 开始")?;
                let (start, text) = source
                    .text
                    .split_inclusive('\n')
                    .scan(0, |offset, part| {
                        let start = *offset;
                        *offset += part.len();
                        Some((start, part))
                    })
                    .nth(index)
                    .with_context(|| format!("来源 {} 没有第 {line} 行", citation.source))?;
                (start + text.len() - text.trim_start().len(), text.trim())
            } else {
                let quote = citation.quote.as_deref().context("缺少逐字引文")?.trim();
                let start = source
                    .text
                    .find(quote)
                    .with_context(|| format!("来源 {} 未找到引文", citation.source))?;
                (start, quote)
            };
            ensure!(
                (1..=300).contains(&quote.chars().count()),
                "引文须为 1–300 字"
            );
            Ok(citation_at(citation.source, source, offset, quote))
        })
        .collect()
}

pub fn verify_passage(
    number: usize,
    source: &Source<'_>,
    range: std::ops::Range<usize>,
) -> Result<String> {
    let quote = source.text.get(range.clone()).context("原文片段范围无效")?;
    ensure!(
        (1..=300).contains(&quote.chars().count()),
        "引文须为 1–300 字"
    );
    let citation = citation_at(number, source, range.start, quote);
    Ok(json!({
        "findings":[{"claim":quote,"kind":"fact","evidence":[citation],"counterevidence":[]}],
        "open_questions":[]
    })
    .to_string())
}

fn citation_at(number: usize, source: &Source<'_>, offset: usize, quote: &str) -> Value {
    let start = source.text.as_bytes()[..offset]
        .iter()
        .filter(|&&byte| byte == b'\n')
        .count()
        + 1;
    let end = start
        + quote
            .as_bytes()
            .iter()
            .filter(|&&byte| byte == b'\n')
            .count();
    let mut verified = json!({"source":number, "name":source.name, "from_line":start, "to_line":end, "quote":quote});
    if let Some(url) = source.url {
        verified["url"] = if let Some((file, hash)) = project_file(url) {
            json!(format!("mocon-context:{file}/{hash}/{start}"))
        } else if let Some(hash) = wiki_hash(url) {
            json!(format!("mocon-wiki:{hash}/{start}"))
        } else if url.starts_with("mocon-web:") {
            json!(format!("{url}/{start}"))
        } else {
            json!(url)
        };
    }
    verified
}

fn positive_number(value: &str) -> Option<usize> {
    value.parse::<usize>().ok().filter(|&number| number > 0)
}

fn project_file(uri: &str) -> Option<(usize, &str)> {
    let (file, hash) = uri.strip_prefix("mocon-context:")?.split_once('/')?;
    if hash.len() != 64 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some((positive_number(file)?, hash))
}

fn wiki_hash(uri: &str) -> Option<&str> {
    let hash = uri.strip_prefix("mocon-wiki:")?;
    (hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit())).then_some(hash)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cites_only_selected_sources_and_resolves_original_lines() -> Result<()> {
        let sources = [
            None,
            Some(Source {
                name: "调查.txt",
                text: "标题\r\n甲报告延期\r\n乙仍按期",
                url: None,
            }),
        ];
        let mut args = json!({"findings":[{"claim":"进度不一致", "kind":"inference",
            "evidence":[{"source":1,"quote":"甲报告延期"}],
            "counterevidence":[{"source":1,"quote":"乙仍按期"}]}], "open_questions":[]});
        let verified = verify(args.clone(), &sources)?;
        let result: Value = serde_json::from_str(&verified)?;
        assert_eq!(result["findings"][0]["counterevidence"][0]["from_line"], 3);
        assert!(
            references(&verified)
                .unwrap()
                .contains("调查.txt」，第 2 行、第 3 行")
        );
        args["findings"][0]["evidence"][0]["quote"] = json!("甲仍按期");
        assert!(verify(args.clone(), &sources).is_err());
        args["findings"][0]["evidence"][0] = json!({"source":2, "quote":"甲报告延期"});
        assert!(verify(args, &sources).is_err());
        Ok(())
    }
}
