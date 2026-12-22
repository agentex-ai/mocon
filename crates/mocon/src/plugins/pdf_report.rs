use crate::run::{Attachment, DocumentFormat, pdf_text_line};
use anyhow::{Context, Result, bail, ensure};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd, html};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    iter::once,
    path::Path,
};

pub(crate) const TOOL: &str = "compose_pdf";
const STYLE: &str = r#"
@page { size: A4; margin: 20mm 19mm; }
body { font-family: 'Microsoft YaHei', 'PingFang SC', 'Noto Sans CJK SC', system-ui, sans-serif;
  font-size: 10.5pt; line-height: 1.55; color: #182733; overflow-wrap: anywhere; }
h1 { font-size: 22pt; margin: 0 0 5mm; }
h2 { font-size: 14pt; margin: 5mm 0 2mm; }
h1, h2, h3, h4, h5, h6 { break-after: avoid; }
p, pre, ul, ol, blockquote { margin: 2mm 0; }
.source-line, pre { white-space: pre-wrap; }
.source-line { margin: 0.8mm 0; }
blockquote { border-inline-start: 1mm solid #c6dad9; padding-inline-start: 3mm; }
pre { padding: 2mm; background: #f4f6f7; }
table { border-collapse: collapse; width: 100%; margin: 3mm 0; }
th, td { border: 0.25mm solid #cfd9de; padding: 1.25mm 2mm; }
th { background: #eef4f4; }
tr { break-inside: avoid; }
a { color: #21666a; }
"#;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Request {
    pub(crate) name: String,
    title: Option<String>,
    content: Option<String>,
    attachment: Option<usize>,
    pages: Option<Vec<u32>>,
}

pub(crate) fn properties() -> Value {
    json!({
        "name":{"type":"string","description":"以 .pdf 结尾的文件名。"},
        "title":{"type":"string","description":"可选的版面标题。"},
        "content":{"type":"string","description":"新建 PDF 的 Markdown 正文。与 attachment 二选一。"},
        "attachment":{"type":"integer","minimum":1,"description":"重排本轮 PDF 附件的编号。与 content 二选一。"},
        "pages":{"type":"array","items":{"type":"integer","minimum":1},"description":"重排时按输出顺序列原页码。省略则使用已读取的全部正文页。"}
    })
}

impl Request {
    pub(crate) fn prepare(&self, attachments: &[Attachment]) -> Result<(String, String)> {
        let label = match self.title.as_deref().map(str::trim) {
            Some(title) => title,
            None => Path::new(&self.name)
                .file_stem()
                .and_then(|name| name.to_str())
                .unwrap_or("文档"),
        };
        ensure!(
            !label.is_empty() && label.chars().count() <= 160,
            "PDF 标题须为 1–160 字"
        );
        let mut output = String::from(
            "<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><title>",
        );
        text(&mut output, label);
        output.push_str("</title><style>");
        output.push_str(STYLE);
        output.push_str("</style></head><body>");
        if self.title.is_some() || self.attachment.is_some() {
            output.push_str("<h1>");
            text(&mut output, label);
            output.push_str("</h1>");
        }
        let summary = match (&self.content, self.attachment, self.pages.as_deref()) {
            (Some(content), None, None) => {
                ensure!(!content.trim().is_empty(), "请输入 PDF 正文");
                ensure!(
                    content.len() <= 4 * 1024 * 1024,
                    "新建 PDF 的正文超过排版预算"
                );
                markdown(&mut output, content);
                format!("{label} · PDF 文档")
            }
            (None, Some(index), pages) => {
                let source = index
                    .checked_sub(1)
                    .and_then(|index| attachments.get(index))
                    .filter(|attachment| attachment.document_format() == Some(DocumentFormat::Pdf))
                    .context("请选择本轮的 PDF 附件")?;
                let count = reflow(
                    &mut output,
                    source
                        .text()
                        .context("此 PDF 没有可排版的正文，请先提取文字或做 OCR")?,
                    pages,
                )?;
                format!(
                    "从 {} 重排 {count} 个有正文的原页，保留原页码。",
                    source.name
                )
            }
            _ => bail!("请提供新建正文，或者指定一份要重排的 PDF 附件"),
        };
        output.push_str("</body></html>");
        Ok((output, summary))
    }
}

fn text(output: &mut String, value: &str) {
    html::push_html(output, once(Event::Text(value.into())));
}

fn markdown(output: &mut String, content: &str) {
    let parser = Parser::new_ext(
        content,
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH,
    );
    let mut link = false;
    html::push_html(
        output,
        parser.filter_map(|event| match event {
            Event::Html(raw) | Event::InlineHtml(raw) => Some(Event::Text(raw)),
            Event::Start(Tag::Image { .. }) | Event::End(TagEnd::Image) => None,
            Event::Start(Tag::Link { ref dest_url, .. }) => {
                link = url::Url::parse(dest_url).is_ok_and(|url| {
                    matches!(url.scheme(), "https" | "http")
                        && url.username().is_empty()
                        && url.password().is_none()
                });
                link.then_some(event)
            }
            Event::End(TagEnd::Link) => link.then_some(event),
            _ => Some(event),
        }),
    );
}

fn reflow(output: &mut String, content: &str, pages: Option<&[u32]>) -> Result<usize> {
    let mut source = BTreeMap::<u32, Vec<&str>>::new();
    let mut incomplete_at = None;
    for line in content.lines() {
        if let Some((page, line)) = pdf_text_line(line) {
            source.entry(page).or_default().push(line);
        } else if line == "[正文达到本地处理预算，后续内容省略]" {
            incomplete_at = incomplete_at
                .or_else(|| source.last_key_value().map(|(page, _)| *page))
                .or(Some(1));
        } else if let Some(rest) = line.strip_prefix("[扫描页识别停在第 ") {
            incomplete_at = rest
                .split_once(" 页")
                .and_then(|(page, _)| page.parse().ok())
                .or(Some(1));
        } else {
            ensure!(
                line.trim().is_empty(),
                "PDF 正文缺少原页码，请用 filens 重新导入"
            );
        }
    }
    ensure!(!source.is_empty(), "PDF 没有可重排的正文页");
    let all: Vec<_>;
    let pages = match pages {
        Some(pages) => pages,
        None => {
            ensure!(
                incomplete_at.is_none(),
                "原件正文读取不完整，请指定已完整读取的原页"
            );
            all = source.keys().copied().collect();
            &all
        }
    };
    ensure!(!pages.is_empty(), "请选择至少一个原页");
    let mut seen = BTreeSet::new();
    for &page in pages {
        ensure!(seen.insert(page), "原页 {page} 重复");
        ensure!(
            incomplete_at.is_none_or(|cutoff| page < cutoff),
            "原页 {page} 的正文尚未读全"
        );
        let lines = source
            .get(&page)
            .with_context(|| format!("原页 {page} 没有可用正文"))?;
        write!(output, "<section><h2>原第 {page} 页</h2>")?;
        for line in lines {
            output.push_str("<p class=\"source-line\">");
            text(output, line);
            output.push_str("</p>");
        }
        output.push_str("</section>");
    }
    Ok(pages.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reflow_uses_the_selected_original_pages_and_escapes_document_text() -> Result<()> {
        let original = Attachment::from_document_text(
            "资料.pdf".into(),
            DocumentFormat::Pdf,
            "[第 1 页] 甲 <乙>\n[第 2 页] 丙 & 丁\n[第 3 页] 正文片段\n[正文达到本地处理预算，后续内容省略]".into(),
        )?;
        let request = |pages: &[u32]| {
            serde_json::from_value::<Request>(json!({
                "name":"排版.pdf", "attachment":1, "pages":pages
            }))
        };
        let attached = std::slice::from_ref(&original);
        let (html, summary) = request(&[2, 1])?.prepare(attached)?;
        let second = html.find("原第 2 页").unwrap();
        assert!(second < html.find("原第 1 页").unwrap());
        assert!(html.contains("甲 &lt;乙&gt;") && html.contains("丙 &amp; 丁"));
        assert!(summary.contains("重排 2 个"));
        assert!(request(&[3])?.prepare(attached).is_err());
        assert!(request(&[1, 1])?.prepare(attached).is_err());

        let request: Request = serde_json::from_value(json!({
            "name":"新建.pdf", "content":"# 标题\n\n<script>alert(1)</script>\n\n![图注](https://example.com/img.png)\n\n[打开](javascript:alert)"
        }))?;
        let (html, _) = request.prepare(&[])?;
        assert!(
            html.contains("<h1>标题</h1>")
                && html.contains("&lt;script&gt;")
                && html.contains("图注")
        );
        assert!(
            !html.contains("<script")
                && !html.contains("<img")
                && !html.contains("href=\"javascript:")
        );
        Ok(())
    }
}
