use crate::store::{ConversationHit, History};
use anyhow::{Context, Result};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::PathBuf;

pub(crate) const NAME: &str = "search_conversation";
pub(crate) const TITLE: &str = "回查本段对话";
pub(crate) const VERSION: &str = "conversation-search-v1";

pub(crate) fn definition() -> Value {
    crate::run::function(
        NAME,
        "按原文短语查找当前任务里较早的问答，返回原文片段和 citation。",
        json!({"keyword": {"type":"string", "minLength":1, "maxLength":96}}),
        &["keyword"],
    )
}

pub(crate) async fn search(
    path: PathBuf,
    record: i64,
    arguments: Value,
) -> Result<(String, Vec<ConversationHit>)> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Search {
        keyword: String,
    }

    let Search { keyword } = serde_json::from_value(arguments).context("会话检索参数无效")?;
    let hits = tokio::task::spawn_blocking(move || {
        History::open_read_only(&path)?.search_conversation(record, &keyword)
    })
    .await??;
    let values: Vec<_> = hits
        .iter()
        .map(|hit| {
            json!({
                "role": hit.reference.role(), "line": hit.reference.line,
                "text": hit.text, "truncated": hit.truncated,
                "citation": hit.reference.uri(),
            })
        })
        .collect();
    Ok((json!({"hits": values}).to_string(), hits))
}
