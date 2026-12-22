use super::{Checkpoint, WikiEvidence, research_pages, tool_results};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::ops::Range;

const WIKI_PASSAGES_PER_PAGE: usize = 4;
pub(super) const READ_WIKI_PASSAGES: &str = "read_wiki_passages";

fn passages(text: &str) -> impl Iterator<Item = Range<usize>> + '_ {
    // ponytail: split extracted text at sentence boundaries or 240 characters.
    // Preserve the original byte offsets. Add language-aware segmentation if
    // real retrieval samples need finer boundaries.
    let mut start = 0;
    let mut chars = 0;
    text.char_indices().filter_map(move |(offset, ch)| {
        chars += 1;
        let end = offset + ch.len_utf8();
        let sentence_end = matches!(ch, '\n' | '。' | '！' | '？')
            || (matches!(ch, '.' | '!' | '?') && text[end..].starts_with(char::is_whitespace));
        if !sentence_end && chars < 240 && end != text.len() {
            return None;
        }
        chars = 0;
        let raw_start = std::mem::replace(&mut start, end);
        let raw = &text[raw_start..end];
        let leading = raw.trim_start();
        let quote = leading.trim_end();
        let offset = raw_start + raw.len() - leading.len();
        (!quote.is_empty()).then_some(offset..offset + quote.len())
    })
}

pub(super) fn present_passages(messages: &mut [Value]) {
    fn replace_text(source: &mut Value) {
        let Some(text) = source["text"].as_str() else {
            return;
        };
        let numbered: Vec<_> = passages(text)
            .enumerate()
            .map(|(index, range)| json!({"passage":index + 1, "text": &text[range]}))
            .collect();
        if let Some(fields) = source.as_object_mut() {
            fields.remove("text");
            fields.insert("passages".into(), json!(numbered));
        }
    }

    if let Some(system) = messages
        .first_mut()
        .filter(|message| message["role"] == "system")
        && let Some(content) = system["content"].as_str()
    {
        system["content"] = json!(format!(
            "{content}\n用 verify_evidence 核对时，填资料中 source 和 passages 里最相关的 passage 两个数字。宿主会取出对应的原文。"
        ));
    }
    for message in messages
        .iter_mut()
        .filter(|message| message["role"] == "tool")
    {
        let Some(mut result) = message["content"]
            .as_str()
            .and_then(|text| serde_json::from_str::<Value>(text).ok())
        else {
            continue;
        };
        if result["kind"] == "page" && result["source"].is_u64() {
            replace_text(&mut result);
        } else if let Some(hits) = result.get_mut("results").and_then(Value::as_array_mut) {
            for hit in hits
                .iter_mut()
                .filter(|hit| hit["source"].is_u64() && hit["book"].is_string())
            {
                if let Some(fields) = hit.as_object_mut()
                    && let Some(Value::String(text)) = fields.remove("text")
                {
                    let (page, next) = wiki_passage_page(&text, 0);
                    fields.insert("passages".into(), json!(page));
                    fields.insert("next_passage".into(), json!(next));
                }
            }
        } else {
            continue;
        }
        // Only the model-facing copy is numbered. Keep the original retrieval
        // payload in the durable checkpoint and in the household lease receipt.
        message["content"] = json!(result.to_string());
    }
}

fn wiki_passage_page(text: &str, start: usize) -> (Vec<Value>, Option<usize>) {
    let mut numbered = passages(text).enumerate().skip(start);
    let page = numbered
        .by_ref()
        .take(WIKI_PASSAGES_PER_PAGE)
        .map(|(index, range)| json!({"passage":index + 1, "text": &text[range]}))
        .collect();
    (page, numbered.next().map(|(index, _)| index + 1))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WikiPassages {
    source: usize,
    from_passage: usize,
}

pub(super) fn wiki_passages(arguments: Value, checkpoint: &Checkpoint) -> Result<String> {
    let page: WikiPassages =
        serde_json::from_value(arguments).context("请提供来源编号和起始片段编号")?;
    let source = checkpoint
        .wiki_sources
        .iter()
        .find(|item| item.source == page.source)
        .context("本次运行没有读取该 Wiki 来源")?;
    let start = page
        .from_passage
        .checked_sub(1)
        .context("原文片段编号从 1 开始")?;
    let (passages, next) = wiki_passage_page(&source.article.text, start);
    ensure!(!passages.is_empty(), "起始片段编号超出原文范围");
    Ok(json!({
        "source":source.source,
        "title":source.article.title,
        "passages":passages,
        "next_passage":next,
    })
    .to_string())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Citation {
    source: usize,
    passage: usize,
}

pub(super) fn verify(arguments: Value, checkpoint: &Checkpoint) -> Result<String> {
    let citation: Citation =
        serde_json::from_value(arguments).context("请提供来源编号和原文片段编号")?;
    let index = citation
        .passage
        .checked_sub(1)
        .context("原文片段编号从 1 开始")?;
    let wiki_link;
    let page;
    let source = if let Some(wiki) = checkpoint
        .wiki_sources
        .iter()
        .find(|wiki| wiki.source == citation.source)
    {
        wiki_link = format!("mocon-wiki:{}", wiki.article.sha256);
        deep_analysis::Source {
            name: &wiki.article.title,
            text: &wiki.article.text,
            url: Some(&wiki_link),
        }
    } else {
        page = research_pages(&checkpoint.messages)
            .find(|page| page["source"].as_u64() == Some(citation.source as u64))
            .with_context(|| format!("没有已读取的检索原文 {}", citation.source))?;
        let url = page["url"].as_str().context("网页缺少来源网址")?;
        deep_analysis::Source {
            name: page["title"]
                .as_str()
                .filter(|title| !title.is_empty())
                .unwrap_or(url),
            text: page["text"].as_str().context("网页缺少原文")?,
            url: Some(url),
        }
    };
    let range = passages(source.text).nth(index).with_context(|| {
        format!(
            "来源 {} 没有片段 {}，请使用原文中列出的编号",
            citation.source, citation.passage
        )
    })?;
    deep_analysis::verify_passage(citation.source, &source, range)
}

pub(super) fn validate_new_citations(before: &Checkpoint, after: &Checkpoint) -> Result<()> {
    let saved = tool_results(&before.messages, deep_analysis::NAME);
    for (call, result) in tool_results(&after.messages, deep_analysis::NAME) {
        if deep_analysis::references(result).is_none_or(|text| text.is_empty())
            || saved.contains(&(call, result))
        {
            continue;
        }
        let args = call["function"]["arguments"]
            .as_str()
            .context("引文缺少原文编号")?;
        ensure!(
            verify(serde_json::from_str(args)?, after)? == result,
            "执行节点提交了无法核对的检索引文"
        );
    }
    Ok(())
}

fn citations(findings: &[Value]) -> impl Iterator<Item = &Value> {
    findings
        .iter()
        .filter_map(|finding| finding["evidence"].as_array())
        .flatten()
}

pub(super) fn recover_named_wiki(
    checkpoint: &Checkpoint,
    question: &str,
) -> Result<Option<(String, String)>> {
    let mut named = checkpoint.wiki_sources.iter().filter(|wiki| {
        let title = &wiki.article.title;
        [
            format!("《{title}》"),
            format!("“{title}”"),
            format!("\"{title}\""),
        ]
        .iter()
        .any(|name| question.contains(name))
    });
    let Some(wiki) = named.next() else {
        return Ok(None);
    };
    if named.next().is_some() {
        return Ok(None);
    }
    let Some(index) = passages(&wiki.article.text)
        .position(|range| wiki.article.text[range] == wiki.article.title)
    else {
        return Ok(None);
    };
    let arguments = json!({"source":wiki.source,"passage":index + 1});
    let result = verify(arguments.clone(), checkpoint)?;
    Ok(Some((arguments.to_string(), result)))
}

fn wiki_lead(wiki: &WikiEvidence, findings: &[Value]) -> Option<usize> {
    let mut selected = citations(findings)
        .filter(|citation| citation["source"].as_u64() == Some(wiki.source as u64))
        .peekable();
    if selected.peek().is_none() || selected.any(|citation| citation["quote"] != wiki.article.title)
    {
        return None;
    }
    // ponytail: use the first declarative sentence after the title. Keep using the
    // numbered reader when the article lead does not answer the question.
    // Keep the model's exact quote and the original receipt used to verify remote checkpoints.
    passages(&wiki.article.text)
        .enumerate()
        .skip_while(|(_, range)| wiki.article.text[range.clone()] != wiki.article.title)
        .skip(1)
        .find(|(_, range)| {
            let sentence = &wiki.article.text[range.clone()];
            sentence.ends_with(['.', '。'])
                && sentence
                    .chars()
                    .filter(|ch| ch.is_alphabetic())
                    .nth(7)
                    .is_some()
        })
        .map(|(index, _)| index + 1)
}

pub(super) struct References {
    pub markdown: String,
    pub titles_only: bool,
    excerpts: Vec<String>,
}

impl References {
    pub(super) fn consultation(&self, question: &str) -> Result<super::consultation::Input> {
        super::consultation::Input::verified(question, self.excerpts.iter())
    }
}

pub(super) fn references(checkpoint: &Checkpoint) -> Option<References> {
    let mut findings: Vec<Value> = tool_results(&checkpoint.messages, deep_analysis::NAME)
        .into_iter()
        .filter_map(|(_, result)| serde_json::from_str::<Value>(result).ok())
        .filter_map(|mut result| {
            result
                .get_mut("findings")?
                .as_array_mut()
                .map(std::mem::take)
        })
        .flatten()
        .collect();
    if findings.is_empty() {
        return None;
    }
    let titles_only = citations(&findings).all(|citation| {
        checkpoint.wiki_sources.iter().any(|wiki| {
            citation["source"].as_u64() == Some(wiki.source as u64)
                && citation["quote"] == wiki.article.title
        })
    });
    for wiki in &checkpoint.wiki_sources {
        if let Some(passage) = wiki_lead(wiki, &findings)
            && let Ok(quote) = verify(json!({"source":wiki.source,"passage":passage}), checkpoint)
            && let Ok(mut result) = serde_json::from_str::<Value>(&quote)
            && let Some(verified) = result.get_mut("findings").and_then(Value::as_array_mut)
        {
            findings.append(verified);
        }
    }
    let excerpts = citations(&findings)
        .filter_map(|citation| citation["quote"].as_str().map(str::to_owned))
        .collect();
    let markdown = deep_analysis::references_with_quotes(&json!({"findings":findings}).to_string())
        .filter(|text| !text.is_empty())?;
    Some(References {
        markdown,
        titles_only,
        excerpts,
    })
}

#[cfg(test)]
mod tests {
    use super::{WikiEvidence, passages, wiki_lead};
    use serde_json::{Value, json};

    #[test]
    fn title_only_wiki_citation_adds_the_first_body_sentence() {
        let wiki: WikiEvidence = serde_json::from_value(json!({
            "source": 2,
            "article": {
                "sha256":"0".repeat(64), "book":"fixture", "edition":"fixture",
                "path":"Lease", "title":"租约", "truncated":false,
                "text":"保存工作区条目需要系统权限。\n租约\n一起了解租约！\n如何续约？\n执行设备每十秒续约。\n更多信息"
            }
        }))
        .unwrap();
        let title = json!({"evidence":[{"source":2,"quote":"租约"}]});
        let body = json!({"evidence":[{"source":2,"quote":"执行设备每十秒续约。"}]});
        assert_eq!(wiki_lead(&wiki, std::slice::from_ref(&title)), Some(5));
        assert_eq!(wiki_lead(&wiki, &[title, body]), None);
        assert_eq!(wiki_lead(&wiki, &[]), None);
    }

    #[test]
    fn numbered_passages_preserve_sentences_and_duplicate_offsets() {
        let source = "示例\nExample.com supports docs. Next!\nExample.com supports docs.\n最后一句";
        let spans: Vec<_> = passages(source).collect();
        assert_eq!(
            spans
                .iter()
                .map(|range| &source[range.clone()])
                .collect::<Vec<_>>(),
            [
                "示例",
                "Example.com supports docs.",
                "Next!",
                "Example.com supports docs.",
                "最后一句"
            ]
        );
        assert_eq!(spans[3].start, source.rfind("Example.com").unwrap());
        let selected = deep_analysis::verify_passage(
            1,
            &deep_analysis::Source {
                name: "fixture",
                text: source,
                url: None,
            },
            spans[3].clone(),
        )
        .unwrap();
        let result: Value = serde_json::from_str(&selected).unwrap();
        let citation = &result["findings"][0]["evidence"][0];
        assert_eq!(citation["quote"], "Example.com supports docs.");
        assert_eq!(citation["from_line"], 3);
    }
}
