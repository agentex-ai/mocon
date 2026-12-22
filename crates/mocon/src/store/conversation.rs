use super::{History, Record};
use crate::run::{
    ReplyHistory, Turn,
    summary::{MAX_SUMMARY_BYTES, SourceTurn, SummaryInput},
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub(crate) struct ConversationReference {
    pub record: i64,
    pub reply: bool,
    pub line: usize,
}

impl ConversationReference {
    pub(crate) fn parse(uri: &str) -> Option<Self> {
        let (record, rest) = uri.strip_prefix("mocon-conversation:")?.split_once('/')?;
        let (role, line) = rest.split_once('/')?;
        let record = record.parse().ok()?;
        let line = line.parse().ok()?;
        let reply = match role {
            "prompt" => false,
            "reply" => true,
            _ => return None,
        };
        (record > 0 && line > 0).then_some(Self {
            record,
            reply,
            line,
        })
    }

    pub(crate) fn role(self) -> &'static str {
        if self.reply { "reply" } else { "prompt" }
    }

    pub(crate) fn title(self) -> &'static str {
        if self.reply {
            "历史回复"
        } else {
            "历史提问"
        }
    }

    pub(crate) fn uri(self) -> String {
        format!(
            "mocon-conversation:{}/{}/{}",
            self.record,
            self.role(),
            self.line
        )
    }
}

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct ConversationHit {
    pub reference: ConversationReference,
    pub text: String,
    pub truncated: bool,
}

impl History {
    pub(crate) fn latest_reply_original<'a>(
        &self,
        task: i64,
        record: &'a Record,
    ) -> Result<Option<(Cow<'a, Record>, i64)>> {
        use rusqlite::OptionalExtension as _;
        let original = record.turn.reply_original(record.id);
        let latest: Option<(i64, i64)> = self.0.query_row(
            "SELECT id, CASE WHEN json_valid(data) THEN COALESCE(data ->> '$.reply_version.alternative', id)
                 ELSE id END FROM turns WHERE task_id = ?1 ORDER BY id DESC LIMIT 1",
            [task], |row| Ok((row.get(0)?, row.get(1)?)),
        ).optional()?;
        let Some((latest, _)) = latest.filter(|(_, group)| *group == original) else {
            return Ok(None);
        };
        let source = if original == record.id {
            Cow::Borrowed(record)
        } else {
            Cow::Owned(self.turn(original)?)
        };
        Ok(Some((source, latest)))
    }

    pub(crate) fn summary_inputs(
        &self,
        current: i64,
        mut recent: usize,
        workflow: &str,
        scope: u64,
    ) -> Result<SummaryInput> {
        let mut statement = self.0.prepare(
            "SELECT id, data FROM turns
             WHERE task_id = (SELECT task_id FROM turns WHERE id = ?1) AND id < ?1
             ORDER BY id DESC",
        )?;
        let original = self.turn(current)?.turn.reply_original(current);
        let mut rows = statement.query([original])?;
        let mut replies = ReplyHistory::new();
        let mut input = SummaryInput::default();
        let mut first_older = true;
        let mut remaining = 32 * 1024;
        while let Some(row) = rows.next()? {
            let id: i64 = row.get(0)?;
            let Ok(turn) = serde_json::from_str::<Turn>(row.get_ref(1)?.as_str()?) else {
                continue;
            };
            let Some(Record { id, turn }) = replies.chosen(Record { id, turn }) else {
                continue;
            };
            let usable = turn.workflow_id.as_deref() == Some(workflow)
                && turn.attachments.is_empty()
                && turn.project_context().is_none();
            if recent == 0 && first_older {
                first_older = false;
                if input
                    .previous
                    .as_ref()
                    .is_some_and(|summary| summary.through > id)
                {
                    input.previous = None;
                }
            }
            if recent == 0
                && input
                    .previous
                    .as_ref()
                    .is_some_and(|summary| summary.through >= id)
            {
                break;
            }
            if usable
                && input.previous.is_none()
                && let Some(checkpoint) = &turn.checkpoint
                && checkpoint.scope_id() == scope
                && let Some(summary) = &checkpoint.conversation_summary
                && (1..id).contains(&summary.through)
                && (1..=MAX_SUMMARY_BYTES).contains(&summary.text.len())
            {
                input.previous = Some(summary.clone());
            }
            if recent > 0 {
                recent -= 1;
                continue;
            }
            if !usable {
                continue;
            }
            // ponytail: bound the recent older excerpts. Full earlier turns
            // remain available through conversation search.
            let prompt = summary_excerpt(&turn.prompt);
            let reply = summary_excerpt(&turn.reply);
            let bytes = prompt.len() + reply.len();
            if bytes > remaining || input.turns.len() == 12 {
                break;
            }
            remaining -= bytes;
            input.turns.push(SourceTurn {
                id,
                prompt: prompt.into(),
                reply: reply.into(),
            });
        }
        if first_older {
            input.previous = None;
        }
        input.turns.reverse();
        Ok(input)
    }

    pub(crate) fn search_conversation(
        &self,
        current: i64,
        keyword: &str,
    ) -> Result<Vec<ConversationHit>> {
        let keyword = keyword.trim();
        ensure!(
            !keyword.is_empty() && keyword.chars().count() <= 96,
            "请输入 1–96 个字符的搜索短语"
        );
        let keyword = keyword.to_ascii_lowercase();
        // ponytail: stream this task's turns in reverse order. Use a per-task index if long histories make scans slow.
        let mut query = self.0.prepare(
            "SELECT id, data FROM turns
             WHERE task_id = (SELECT task_id FROM turns WHERE id = ?1) AND id < ?1
             ORDER BY id DESC",
        )?;
        let original = self.turn(current)?.turn.reply_original(current);
        let mut rows = query.query([original])?;
        let mut replies = ReplyHistory::new();
        let mut hits = Vec::new();
        while let Some(row) = rows.next()? {
            let record = row.get(0)?;
            let Ok(turn) = serde_json::from_str::<Turn>(row.get_ref(1)?.as_str()?) else {
                continue;
            };
            let Some(Record { id: record, turn }) = replies.chosen(Record { id: record, turn })
            else {
                continue;
            };
            for (reply, message) in [(false, &turn.prompt), (true, &turn.reply)] {
                if let Some((line, text, offset)) =
                    message.lines().enumerate().find_map(|(index, line)| {
                        Some((index + 1, line, line.to_ascii_lowercase().find(&keyword)?))
                    })
                {
                    let start = text[..offset]
                        .char_indices()
                        .rev()
                        .nth(79)
                        .map_or(0, |(start, _)| start);
                    let excerpt: String = text[start..].chars().take(384).collect();
                    hits.push(ConversationHit {
                        reference: ConversationReference {
                            record,
                            reply,
                            line,
                        },
                        truncated: excerpt.len() < text.len(),
                        text: excerpt,
                    });
                    if hits.len() == 6 {
                        return Ok(hits);
                    }
                }
            }
        }
        Ok(hits)
    }

    pub(crate) fn prior_conversation_turn(&self, current: i64, source: i64) -> Result<bool> {
        Ok(self.0.query_row(
            "SELECT EXISTS(SELECT 1 FROM turns WHERE id = ?2 AND id < ?1
             AND task_id = (SELECT task_id FROM turns WHERE id = ?1))",
            [current, source],
            |row| row.get(0),
        )?)
    }
}

fn summary_excerpt(text: &str) -> &str {
    let mut end = text.len().min(4 * 1024);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}
