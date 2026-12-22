use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::ops::Range;

pub const NAME: &str = "search_library";
pub const READ: &str = "read_library";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const MAX_HITS: usize = 10;
const MAX_TERMS: usize = 6;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    keyword: Option<String>,
    keywords: Option<Vec<String>>,
    #[serde(default = "default_limit")]
    limit: usize,
}

pub struct Query {
    terms: Vec<String>,
    pub limit: usize,
}

const fn default_limit() -> usize {
    5
}

impl Query {
    pub fn from_text(text: &str, limit: usize) -> Result<Self> {
        let text = text.trim();
        let (command, phrase) = text.split_once(['：', ':']).unwrap_or(("", text));
        let command = command.strip_prefix('请').unwrap_or(command).trim();
        let terms = match command {
            "匹配全部词" => phrase.split_whitespace().map(str::to_owned).collect(),
            "搜索资料库" | "检索本地资料" | "在资料库里找" => vec![phrase.into()],
            _ => {
                let phrase = [
                    "请在资料库里找一下",
                    "帮我在资料库里找一下",
                    "请在资料库里找",
                    "在资料库里查",
                ]
                .into_iter()
                .find_map(|prefix| text.strip_prefix(prefix))
                .map(|phrase| phrase.trim().trim_end_matches(['。', '？', '?']))
                .unwrap_or(text);
                vec![phrase.into()]
            }
        };
        Self::new(terms, limit)
    }

    pub fn parse(args: Value) -> Result<Self> {
        let request: Request = serde_json::from_value(args).context("资料检索参数无效")?;
        let terms = match (request.keyword, request.keywords) {
            (Some(term), None) => vec![term],
            (None, Some(terms)) => terms,
            _ => anyhow::bail!("请提供 keyword 或 keywords 其中一项"),
        };
        Self::new(terms, request.limit)
    }

    fn new(terms: Vec<String>, limit: usize) -> Result<Self> {
        ensure!(
            (1..=MAX_TERMS).contains(&terms.len()),
            "每次可搜索 1–6 个词"
        );
        let mut distinct = Vec::new();
        for term in terms {
            let term = term.trim().to_ascii_lowercase();
            ensure!(
                (1..=120).contains(&term.chars().count()) && !term.chars().any(char::is_control),
                "关键词须为 1–120 个字符，且不能换行"
            );
            if !distinct.contains(&term) {
                distinct.push(term);
            }
        }
        ensure!((1..=MAX_HITS).contains(&limit), "每次返回 1–10 条资料");
        // Prefer a more specific term for the excerpt when the terms occur on separate lines.
        distinct.sort_by_key(|term| std::cmp::Reverse(term.chars().count()));
        Ok(Self {
            terms: distinct,
            limit,
        })
    }

    pub fn terms(&self) -> &[String] {
        &self.terms
    }

    pub fn matching_excerpt(
        &self,
        text: &str,
        position: usize,
        format: Option<&str>,
    ) -> Option<Excerpt> {
        // ponytail: find the first line with every term among the returned attachments.
        // Fall back to the anchor when the evidence spans multiple lines.
        let shared_line = (self.terms.len() > 1)
            .then(|| {
                let mut chars = 0;
                text.split_inclusive('\n').find_map(|line| {
                    let offset = chars;
                    chars += line.chars().count();
                    let folded = line.to_ascii_lowercase();
                    let index = folded.find(&self.terms[0])?;
                    self.terms[1..]
                        .iter()
                        .all(|term| folded.contains(term))
                        .then(|| offset + line[..index].chars().count() + 1)
                })
            })
            .flatten();
        excerpt(text, shared_line.unwrap_or(position), format)
    }
}

pub fn properties() -> Value {
    json!({
        "keyword": {"type":"string", "description":"按原文匹配一个词或连续短语。与 keywords 二选一。"},
        "keywords": {"type":"array", "items":{"type":"string"}, "minItems":1, "maxItems":MAX_TERMS,
            "description":"所有这些词或短语须出现在同一个来源中，可以分布在不同的行。与 keyword 二选一。"},
        "limit": {"type":"integer", "minimum":1, "maximum":MAX_HITS, "description":"返回的附件数，默认为 5。"}
    })
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Reference {
    pub record: i64,
    pub index: usize,
    pub line: usize,
}

impl Reference {
    pub fn parse(uri: &str) -> Option<Self> {
        let (record, rest) = uri.strip_prefix("mocon-library:")?.split_once('/')?;
        let (index, line) = rest.split_once('/')?;
        let number = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
        if !number(record) || !number(index) || !number(line) {
            return None;
        }
        let record = record.parse().ok()?;
        let index = index.parse::<usize>().ok()?.checked_sub(1)?;
        let line = line.parse::<usize>().ok()?.checked_sub(1)?;
        (record > 0).then_some(Self {
            record,
            index,
            line,
        })
    }

    pub fn uri(self) -> String {
        format!(
            "mocon-library:{}/{}/{}",
            self.record,
            self.index + 1,
            self.line + 1
        )
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadQuery {
    pub source: String,
    pub offset: Option<usize>,
}

pub fn read_properties() -> Value {
    json!({
        "source": {"type":"string", "description":"search_library 返回的 citation 原样传入。"},
        "offset": {"type":"integer", "minimum":0, "description":"UTF-8 字节偏移，续读时使用上次的 next_offset。省略时从命中行开始。"}
    })
}

pub fn line_range(text: &str, line: usize) -> Option<Range<usize>> {
    let mut lines = text.split_inclusive('\n');
    let start = lines.by_ref().take(line).map(str::len).sum::<usize>();
    let target = lines.next()?.trim_end_matches(['\r', '\n']);
    Some(start..start + target.len())
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Hit {
    pub task_id: i64,
    pub task: String,
    pub file: String,
    pub reference: Reference,
    pub excerpt: Excerpt,
}

impl Hit {
    pub fn tool_value(&self) -> Value {
        json!({
            "task_id":self.task_id, "task":self.task, "file":self.file,
            "record_id":self.reference.record, "attachment":self.reference.index + 1,
            "citation":self.reference.uri(), "excerpt":self.excerpt
        })
    }
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Excerpt {
    pub line: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previous_line: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_line: Option<String>,
}

/// `position` is the 1-based character offset of the keyword from the index.
pub fn excerpt(text: &str, position: usize, format: Option<&str>) -> Option<Excerpt> {
    let matched = text.char_indices().nth(position.checked_sub(1)?)?.0;
    excerpt_at(text, matched, format)
}

pub fn excerpt_at(text: &str, matched: usize, format: Option<&str>) -> Option<Excerpt> {
    if matched >= text.len() || !text.is_char_boundary(matched) {
        return None;
    }
    let start = text[..matched].rfind('\n').map_or(0, |index| index + 1);
    let end = text[matched..]
        .find('\n')
        .map_or(text.len(), |index| matched + index);
    let line = text.as_bytes()[..start]
        .iter()
        .filter(|&&byte| byte == b'\n')
        .count()
        + 1;
    let content = text[start..end].trim_end_matches('\r');
    let location = match format {
        Some("pdf" | "pptx") if content.starts_with("[第 ") => content
            .split_once(']')
            .filter(|(page, _)| page.len() <= 64)
            .map(|(page, _)| format!("{page}]")),
        Some("xlsx") if content.starts_with("[工作表 ") => content
            .split_once('\t')
            .filter(|(cell, _)| cell.len() <= 256)
            .map(|(cell, _)| cell.to_owned()),
        _ => None,
    };
    let left = text[start..matched]
        .char_indices()
        .rev()
        .nth(99)
        .map_or(start, |(index, _)| start + index);
    let right = text[matched..end]
        .char_indices()
        .nth(240)
        .map_or(end, |(index, _)| matched + index);
    let before = if left > start { "…" } else { "" };
    let after = if right < end { "…" } else { "" };
    let (previous_line, next_line) = if location.is_none() {
        let previous = text[..start]
            .strip_suffix('\n')
            .and_then(|prefix| prefix.rsplit('\n').next());
        let next = text[end..]
            .strip_prefix('\n')
            .and_then(|suffix| suffix.lines().next());
        let trim = |line: &str| line.trim_end_matches('\r').chars().take(160).collect();
        (previous.map(trim), next.map(trim))
    } else {
        (None, None)
    };
    Some(Excerpt {
        line,
        location,
        text: format!(
            "{before}{}{after}",
            text[left..right].trim_end_matches('\r')
        ),
        previous_line,
        next_line,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_unicode_excerpt_and_retains_origin() {
        let text = "第一段\r\n[第 17 页] 交期为两周\r\n";
        let position = text[..text.find("交期").unwrap()].chars().count() + 1;
        let hit = excerpt(text, position, Some("pdf")).unwrap();
        assert_eq!(hit.line, 2);
        assert_eq!(hit.location.as_deref(), Some("[第 17 页]"));
        assert_eq!(hit.text, "[第 17 页] 交期为两周");
        assert!(hit.previous_line.is_none());
        let slide = excerpt("[第 3 张幻灯片] 采购复检", 12, Some("pptx")).unwrap();
        assert_eq!(slide.location.as_deref(), Some("[第 3 张幻灯片]"));
        let plain = excerpt("缓存响应\n不得使用启发式\n已有明确有效期", 6, None).unwrap();
        assert_eq!(plain.next_line.as_deref(), Some("已有明确有效期"));
        assert!(Query::parse(json!({"keyword":"a","limit":11})).is_err());
        let query = Query::parse(json!({"keywords":["复检","SP-42","sp-42"]})).unwrap();
        assert_eq!(query.terms(), ["sp-42", "复检"]);
        let split = query
            .matching_excerpt("SP-42 在名册\n安排复检", 1, None)
            .unwrap();
        assert_eq!(split.line, 1);
        assert!(Query::parse(json!({"keyword":"a","keywords":["b"]})).is_err());
    }
}
