use super::{ATTACHMENT_PAGE_BYTES, HISTORY_TURNS, attachment_page};
use super::{
    ActivityKind, Artifact, Checkpoint, ReplyVersion, RunStatus, ToolPreview, Turn, plugins,
    text_boundary,
};
use crate::store::{History, Record};
use anyhow::{Context, Result};
use model_gateway::Gateway;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    borrow::{Borrow, Cow},
    collections::BTreeMap,
    ops::Range,
};

impl Turn {
    pub(crate) fn recover_history(&mut self, ids: &BTreeMap<i64, i64>) {
        self.retry_of = self.retry_of.and_then(|id| ids.get(&id).copied());
        self.reply_version = match self.reply_version {
            Some(ReplyVersion::Alternative(id)) => {
                ids.get(&id).copied().map(ReplyVersion::Alternative)
            }
            Some(ReplyVersion::Selected(id)) => ids.get(&id).copied().map(ReplyVersion::Selected),
            None => None,
        };
        if matches!(
            self.status,
            RunStatus::Running | RunStatus::Queued | RunStatus::WaitingInput
        ) {
            self.retain_interrupted_reply();
            self.status = RunStatus::Stopped;
        }
        let edits = remap_conversation_links(&mut self.reply, ids);
        remap_conversation_links(&mut self.interrupted_reply, ids);
        for activity in &mut self.activities {
            if let Some(offset) = &mut activity.reply_offset {
                *offset = remapped_offset(*offset, &edits);
            }
            if let ActivityKind::Tool {
                preview: Some(ToolPreview::ConversationHits(hits)),
                ..
            } = &mut activity.kind
            {
                hits.retain_mut(|hit| {
                    let Some(&record) = ids.get(&hit.reference.record) else {
                        return false;
                    };
                    hit.reference.record = record;
                    true
                });
            }
        }
        if let Some(point) = &mut self.checkpoint {
            point.restored = true;
            point.reply_len = remapped_offset(point.reply_len, &edits).min(self.reply.len());
            point.pending = None;
            point.question = None;
            point.capture_tool = None;
            point.consultation = None;
            point.conversation_summary = None;
            for source in &mut point.history_artifacts {
                // An unavailable source keeps its slot so later previews retain their numbers.
                source.turn = ids.get(&source.turn).copied().unwrap_or(0);
            }
        }
    }

    pub(crate) fn reply_original(&self, id: i64) -> i64 {
        match self.reply_version {
            Some(ReplyVersion::Alternative(original)) => original,
            _ => id,
        }
    }

    pub(crate) fn selected_reply(&self, id: i64) -> i64 {
        match self.reply_version {
            Some(ReplyVersion::Selected(selected)) => selected,
            _ => id,
        }
    }

    pub(crate) fn can_regenerate(
        &self,
        workflows: &[plugins::Workflow],
        gateway: &Gateway,
    ) -> bool {
        self.available_in_history()
            && !self.reply.trim().is_empty()
            && self.artifacts.is_empty()
            && gateway.can_chat(&self.model, !self.images.is_empty())
            && match self.workflow_id.as_deref() {
                None => self.workflow.is_none(),
                Some(id) => workflows
                    .iter()
                    .find(|workflow| workflow.id == id)
                    .is_some_and(plugins::Workflow::supports_reply_versions),
            }
    }
}

pub(crate) struct ReplyHistory<T>(BTreeMap<i64, T>);

impl<T: Borrow<Record>> ReplyHistory<T> {
    pub(crate) fn new() -> Self {
        Self(BTreeMap::new())
    }

    pub(crate) fn chosen(&mut self, item: T) -> Option<T> {
        let record = item.borrow();
        if !record.turn.available_in_history() {
            return None;
        }
        // ponytail: scan in reverse and retain completed alternatives until their original.
        let chosen = match record.turn.reply_version {
            Some(ReplyVersion::Alternative(_)) => {
                self.0.insert(record.id, item);
                return None;
            }
            Some(ReplyVersion::Selected(selected)) => Some(
                self.0
                    .remove(&selected)
                    .filter(|candidate| {
                        candidate.borrow().turn.reply_version
                            == Some(ReplyVersion::Alternative(record.id))
                    })
                    .unwrap_or(item),
            ),
            None => Some(item),
        };
        self.0.clear();
        chosen
    }
}
fn remap_conversation_links(
    text: &mut String,
    ids: &BTreeMap<i64, i64>,
) -> Vec<(Range<usize>, usize)> {
    const PREFIX: &str = "mocon-conversation:";
    let mut edits = Vec::new();
    let mut rewritten = String::new();
    let mut previous = 0;
    for (position, _) in text.match_indices(PREFIX) {
        let start = position + PREFIX.len();
        let digits = text[start..].bytes().take_while(u8::is_ascii_digit).count();
        let end = start + digits;
        if text.as_bytes().get(end) != Some(&b'/') {
            continue;
        }
        let Ok(id) = text[start..end].parse::<i64>() else {
            continue;
        };
        let replacement = ids.get(&id).copied().unwrap_or(0).to_string();
        rewritten.push_str(&text[previous..start]);
        rewritten.push_str(&replacement);
        previous = end;
        edits.push((start..end, replacement.len()));
    }
    if !edits.is_empty() {
        rewritten.push_str(&text[previous..]);
        *text = rewritten;
    }
    edits
}

fn remapped_offset(offset: usize, edits: &[(Range<usize>, usize)]) -> usize {
    let delta = edits
        .iter()
        .take_while(|(span, _)| span.start < offset)
        .map(|(span, length)| {
            let consumed = offset.min(span.end) - span.start;
            let replacement = if offset >= span.end {
                *length
            } else {
                consumed.min(*length)
            };
            replacement as isize - consumed as isize
        })
        .sum();
    offset.saturating_add_signed(delta)
}

#[derive(Default)]
pub struct HistoryContext {
    pub(super) messages: Vec<Value>,
    pub(super) artifacts: Vec<ArtifactRef>,
    pub(super) older_artifact_labels: String,
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct ArtifactRef {
    pub(crate) turn: i64,
    pub(crate) index: usize,
    pub(crate) name: String,
}

impl ArtifactRef {
    fn readable(artifact: &Artifact) -> bool {
        !artifact.content.trim().is_empty()
            && artifact.image.is_none()
            && artifact.video.is_none()
            && plugins::lut::file_content(artifact).is_none()
            && plugins::calendar_event::file_content(artifact).is_none()
            && !artifact.is_web_form_report()
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ArtifactRead {
    pub(crate) number: usize,
    #[serde(default)]
    pub(crate) offset: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) find: Option<String>,
}

impl ArtifactRead {
    pub(crate) fn page(&self, checkpoint: &Checkpoint, history: &History) -> Result<String> {
        let source = checkpoint
            .history_artifact(self.number)
            .context("历史产物编号无效")?;
        let record = history.turn(source.turn)?;
        let artifact = record
            .turn
            .artifacts
            .get(source.index)
            .filter(|artifact| {
                record.turn.available_in_history()
                    && artifact.name == source.name
                    && ArtifactRef::readable(artifact)
                    && (!record.turn.has_artifact_review()
                        || record
                            .turn
                            .approved_artifacts()
                            .contains(&(source.index + 1)))
            })
            .context("本轮不能读取这份历史产物")?;
        // ponytail: keep matches short, use the ordinary next offset when more context is needed.
        let page_limit = if self.find.is_some() {
            4 * 1024
        } else {
            ATTACHMENT_PAGE_BYTES
        };
        attachment_page(
            &artifact.content,
            self.offset..artifact.content.len(),
            self.find.as_deref(),
            checkpoint
                .limits()
                .max_tool_text
                .saturating_sub(checkpoint.tool_bytes)
                .min(page_limit),
            false,
            None,
        )
    }
}

pub(super) fn compact_attachment_reads(messages: &mut [Value]) {
    // ponytail: retain two recent batches and reuse the original read_attachment call to reread a page.
    let Some((recent, _)) = messages
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, message)| message["role"] == "assistant" && message["tool_calls"].is_array())
        .nth(1)
    else {
        return;
    };
    let mut calls = None;
    for message in &mut messages[..recent] {
        if message["role"] != "tool" {
            calls = message["tool_calls"].as_array();
        } else if calls.is_some_and(|calls| {
            calls.iter().any(|call| {
                call["id"] == message["tool_call_id"]
                    && call["function"]["name"] == "read_attachment"
            })
        }) && let Some(page) = message["content"].as_str()
            && page.len() > 4 * 1024
            && !page.starts_with("工具失败：")
        {
            let prefix = &page[..super::text_boundary(page, 512)];
            message["content"] = json!(format!(
                "{prefix}\n\n[较早的附件正文仅展示开头。需要这段原文的后续内容时，用原参数重新调用 read_attachment。]"
            ));
        }
    }
}

/// Compacts older tool outputs in long coding-harness trajectories while preserving
/// the two most recent assistant tool batches intact so the model retains active context.
pub(super) fn compact_long_trajectory(messages: &mut [Value], budget_bytes: usize) {
    let total_bytes: usize = messages
        .iter()
        .filter_map(|message| message["content"].as_str())
        .map(str::len)
        .sum();
    if total_bytes <= budget_bytes {
        return;
    }
    let Some((recent, _)) = messages
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, message)| message["role"] == "assistant" && message["tool_calls"].is_array())
        .nth(1)
    else {
        return;
    };
    for message in &mut messages[..recent] {
        if message["role"] != "tool" {
            continue;
        }
        let Some(content) = message["content"].as_str() else {
            continue;
        };
        if content.len() <= 2048 {
            continue;
        }
        let compacted = super::truncate_head_tail(content, 1024);
        message["content"] = json!(compacted);
    }
}

pub(crate) fn context<'a>(
    records: impl DoubleEndedIterator<Item = &'a Record>,
    workflow: Option<&plugins::Workflow>,
    gateway: &Gateway,
    model: &str,
) -> HistoryContext {
    // ponytail: allow one UTF-8 byte of history per available token. Use provider
    // token counts if this conservative estimate omits too much useful history.
    let max_history = super::RunLimits::from_env().max_history_context;
    let mut remaining = workflow
        .and_then(|workflow| workflow.history_budget.get(model))
        .map_or(max_history, |budget| {
            let window = budget.context_window.or_else(|| {
                // ponytail: None sorts before every declared window. An incomplete
                // route leaves history to search until an explicit window is set.
                gateway
                    .routes()
                    .get(model)?
                    .iter()
                    .map(|target| target.context_window)
                    .min()
                    .flatten()
                    .map(|window| window.get() as usize)
            });
            window
                .unwrap_or(0)
                .saturating_sub(budget.reserve_tokens)
                .min(max_history)
        });
    if remaining == 0 {
        return HistoryContext::default();
    }
    let recent_turns = workflow
        .and_then(|workflow| workflow.recent_turns)
        .unwrap_or(HISTORY_TURNS);
    let mut turns = Vec::new();
    let mut replies = ReplyHistory::new();
    for record in records
        .rev()
        .filter_map(|record| replies.chosen(record))
        .take(HISTORY_TURNS)
    {
        if turns.len() >= recent_turns {
            turns.push((record, Cow::Borrowed("")));
            continue;
        }
        let turn = &record.turn;
        let Some(limit) = remaining.checked_sub(turn.prompt.len()) else {
            break;
        };
        let answer: Cow<'_, str> = if turn.reply.len() <= limit {
            Cow::Borrowed(&turn.reply)
        } else {
            let marker = "\n[以上是历史回复的节选]";
            if !turns.is_empty() || limit < marker.len() {
                break;
            }
            let end = text_boundary(&turn.reply, limit - marker.len());
            format!("{}{marker}", &turn.reply[..end]).into()
        };
        remaining -= turn.prompt.len() + answer.len();
        turns.push((record, answer));
    }

    let mut artifacts = Vec::new();
    let mut older_artifact_labels = String::new();
    // ponytail: list files from at most ten completed turns. Older dialogue stays in search.
    for (position, (record, answer)) in turns.iter_mut().enumerate() {
        let turn = &record.turn;
        let latest;
        let numbers = if turn.has_artifact_review() {
            turn.approved_artifacts()
        } else {
            latest = turn.latest_artifact_numbers();
            &latest
        };
        for &number in numbers {
            let Some(artifact) = number
                .checked_sub(1)
                .and_then(|index| turn.artifacts.get(index))
            else {
                continue;
            };
            if !ArtifactRef::readable(artifact)
                || (artifact.name == deep_analysis::SUMMARY_FILE && artifact.content == turn.reply)
            {
                continue;
            }
            let label = format!(
                "\n[历史产物 {}] {}",
                artifacts.len() + 1,
                json!(artifact.name)
            );
            if label.len() <= remaining {
                remaining -= label.len();
                if position < recent_turns {
                    answer.to_mut().push_str(&label);
                } else {
                    older_artifact_labels.push_str(&label);
                }
                artifacts.push(ArtifactRef {
                    turn: record.id,
                    index: number - 1,
                    name: artifact.name.clone(),
                });
            }
        }
    }
    let messages = turns
        .into_iter()
        .take(recent_turns)
        .rev()
        .flat_map(|(record, answer)| {
            [
                json!({"role": "user", "content": record.turn.prompt}),
                json!({"role": "assistant", "content": answer}),
            ]
        })
        .collect();
    HistoryContext {
        messages,
        artifacts,
        older_artifact_labels,
    }
}
