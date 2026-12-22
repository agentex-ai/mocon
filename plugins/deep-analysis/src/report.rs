use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::fmt::Write;

pub const REPORT_FILE: &str = "分析报告.html";
const PREFIX: &str = "mocon-blue-analyze-v1\n";
const CSS: &str = include_str!("blue-v1.css");

pub fn report_source(prompt: &str, verified: &str) -> Result<String> {
    let topic = if super::requested_report(prompt) {
        prompt
            .split_once(['：', ':'])
            .map_or(prompt, |(_, task)| task)
    } else {
        prompt
    };
    let title: String = topic
        .trim()
        .lines()
        .next()
        .unwrap_or("分析报告")
        .chars()
        .take(96)
        .collect();
    let analysis: Value = serde_json::from_str(verified)?;
    Ok(format!(
        "{PREFIX}{}",
        json!({"title":title,"analysis":analysis})
    ))
}

pub fn saved_report(source: &str) -> Option<&str> {
    source.strip_prefix(PREFIX)
}

pub fn report_html(source: &str) -> Result<String> {
    let data: Value = serde_json::from_str(source)?;
    let title = escape(data["title"].as_str().context("分析报告缺少标题")?);
    let findings = data["analysis"]["findings"]
        .as_array()
        .context("分析报告缺少结论")?;
    let questions = data["analysis"]["open_questions"]
        .as_array()
        .context("分析报告缺少待确认问题")?;
    let subtitle = findings
        .first()
        .and_then(|finding| finding["claim"].as_str())
        .unwrap_or("现有资料留下了待确认的问题。");
    let citations = findings
        .iter()
        .flat_map(|finding| [&finding["evidence"], &finding["counterevidence"]])
        .filter_map(Value::as_array)
        .map(Vec::len)
        .sum::<usize>();
    let mut html = format!(
        r#"<!doctype html>
<html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title><style>{CSS}
.analysis-report {{ overflow-wrap: anywhere; }}
.analysis-report [id] {{ scroll-margin-top: 4rem; }}
.analysis-report blockquote p {{ white-space: pre-wrap; }}
@media (prefers-reduced-motion: reduce) {{ html {{ scroll-behavior: auto; }} }}
</style></head><body class="analysis-report">
<header class="hero"><span class="badge">Mocon Analyze</span><h1>{title}</h1><p class="subtitle">{}</p><div class="meta-row">"#,
        escape(subtitle)
    );
    for (label, count) in [
        ("分析结论", findings.len()),
        ("已核对引文", citations),
        ("待确认问题", questions.len()),
    ] {
        write!(
            html,
            r#"<div class="meta-item"><span class="num">{count}</span><span class="label">{label}</span></div>"#
        )?;
    }
    html.push_str(
        r#"</div></header><nav class="toc" aria-label="报告目录"><div class="toc-inner">"#,
    );
    if !findings.is_empty() {
        html.push_str(r##"<a href="#findings">结论与证据</a>"##);
    }
    if !questions.is_empty() {
        html.push_str(r##"<a href="#questions">待确认问题</a>"##);
    }
    html.push_str(r#"</div></nav><main class="container">"#);
    if !findings.is_empty() {
        html.push_str(r#"<section class="section" id="findings"><div class="section-header"><h2>结论与证据</h2></div>"#);
        for finding in findings {
            let claim = escape(finding["claim"].as_str().context("分析报告缺少结论正文")?);
            let kind = match finding["kind"].as_str() {
                Some("fact") => "事实",
                Some("inference") => "推断",
                _ => anyhow::bail!("分析报告的结论类型无效"),
            };
            write!(
                html,
                r#"<article class="card"><h3>{claim}</h3><p>{kind}</p>"#
            )?;
            for (key, label, color) in [
                ("evidence", "依据", "green"),
                ("counterevidence", "反证", "orange"),
            ] {
                for citation in finding[key].as_array().context("分析报告缺少引文")? {
                    let name = escape(citation["name"].as_str().context("分析报告缺少来源名")?);
                    let from = citation["from_line"]
                        .as_u64()
                        .context("分析报告缺少原文行号")?;
                    let to = citation["to_line"]
                        .as_u64()
                        .context("分析报告缺少原文行号")?;
                    let range = if from == to {
                        from.to_string()
                    } else {
                        format!("{from}–{to}")
                    };
                    let quote = escape(citation["quote"].as_str().context("分析报告缺少原文引文")?);
                    write!(
                        html,
                        r#"<blockquote class="insight-box {color}"><strong>{label}</strong><p>{quote}</p><footer>{name} · 第 {range} 行</footer></blockquote>"#
                    )?;
                }
            }
            html.push_str("</article>");
        }
        html.push_str("</section>");
    }
    if !questions.is_empty() {
        html.push_str(r#"<section class="section" id="questions"><div class="section-header"><h2>待确认问题</h2></div><ul class="card">"#);
        for question in questions {
            write!(
                html,
                "<li>{}</li>",
                escape(question.as_str().context("待确认问题无效")?)
            )?;
        }
        html.push_str("</ul></section>");
    }
    html.push_str(
        r#"</main><footer class="footer">Mocon Analyze</footer></body></html>"#,
    );
    Ok(html)
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
