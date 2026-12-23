use crate::{
    ChatDecoder, ChatProtocol, Response, TokenUsage as Usage, UsageRecorder, is_event_stream,
};
use anyhow::{Context, Result, bail, ensure};
use eventsource_stream::{EventStreamError, Eventsource};
use futures_util::StreamExt;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    future::Future,
    time::Duration,
};

const MAX_RESPONSE: usize = 4 * 1024 * 1024;
const MAX_TEXT: usize = 64 * 1024;
const MAX_TOOL_CALLS: usize = 16;

#[derive(Default)]
pub struct ChatCompletion {
    pub text: String,
    pub reasoning: String,
    pub calls: BTreeMap<usize, ToolCall>,
    done: bool,
    expects_calls: bool,
    pub usage: Option<Usage>,
    pub replay: Option<Value>,
}

#[derive(Debug)]
pub struct ModelStreamStalled;

impl std::fmt::Display for ModelStreamStalled {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("模型流等待新内容超时")
    }
}

impl std::error::Error for ModelStreamStalled {}

#[derive(Debug)]
pub struct ModelOutputLength;

impl std::fmt::Display for ModelOutputLength {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("模型提前结束：length")
    }
}

impl std::error::Error for ModelOutputLength {}

#[derive(Default)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: String,
}

impl ToolCall {
    pub fn as_message(&self) -> Value {
        json!({"id": self.id, "type": "function", "function": {"name": self.name, "arguments": self.arguments}})
    }
}

#[derive(Deserialize)]
struct Packet {
    #[serde(default)]
    choices: Vec<Choice>,
    error: Option<Value>,
    usage: Option<Value>,
}

#[derive(Deserialize)]
struct Choice {
    delta: Option<Delta>,
    message: Option<Delta>,
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct Delta {
    content: Option<String>,
    reasoning_content: Option<String>,
    tool_calls: Option<Vec<ToolDelta>>,
}

#[derive(Deserialize)]
struct ToolDelta {
    index: Option<usize>,
    id: Option<String>,
    function: Option<FunctionDelta>,
}

#[derive(Deserialize)]
struct FunctionDelta {
    name: Option<String>,
    arguments: Option<String>,
}

impl ChatCompletion {
    fn progress_bytes(&self) -> usize {
        self.text.len()
            + self.reasoning.len()
            + self
                .calls
                .values()
                .map(|call| call.id.len() + call.name.len() + call.arguments.len())
                .sum::<usize>()
    }

    fn push(&mut self, packet: Packet) -> Result<Option<String>> {
        if let Some(usage) = packet.usage {
            let parsed = Usage::from_json(&usage);
            if parsed.prompt_tokens.is_some()
                || parsed.completion_tokens.is_some()
                || parsed.total_tokens.is_some()
                || parsed.cached_tokens.is_some()
            {
                self.usage = Some(parsed);
            }
        }
        if self.done {
            return Ok(None);
        }
        if let Some(error) = packet.error {
            let message: String = error["message"]
                .as_str()
                .unwrap_or("未知错误")
                .chars()
                .take(300)
                .collect();
            bail!("模型流返回错误：{message}");
        }
        let Some(choice) = packet.choices.into_iter().next() else {
            return Ok(None);
        };
        if let Some(reason) = choice.finish_reason {
            if reason == "length" {
                return Err(ModelOutputLength.into());
            }
            ensure!(
                matches!(reason.as_str(), "stop" | "tool_calls"),
                "模型提前结束：{reason}"
            );
            self.done = true;
            self.expects_calls = reason == "tool_calls";
        }
        let Some(delta) = choice.delta.or(choice.message) else {
            return Ok(None);
        };
        if let Some(text) = &delta.content {
            self.text.push_str(text);
            ensure!(self.text.len() <= MAX_TEXT, "本轮答复超过 64 KiB");
        }
        if let Some(reasoning) = delta.reasoning_content {
            self.reasoning.push_str(&reasoning);
            ensure!(self.reasoning.len() <= MAX_TEXT, "本轮推理超过 64 KiB");
        }
        for (ordinal, fragment) in delta.tool_calls.unwrap_or_default().into_iter().enumerate() {
            let index = fragment.index.unwrap_or(ordinal);
            ensure!(index < MAX_TOOL_CALLS, "工具调用编号超出范围");
            let call = self.calls.entry(index).or_default();
            if let Some(id) = fragment.id {
                ensure!(call.id.is_empty() || call.id == id, "工具调用编号发生变化");
                call.id = id;
            }
            if let Some(function) = fragment.function {
                if let Some(name) = function.name {
                    ensure!(
                        call.name.is_empty() || call.name == name,
                        "工具调用名称发生变化"
                    );
                    call.name = name;
                }
                if let Some(arguments) = function.arguments {
                    call.arguments.push_str(&arguments);
                }
            }
            ensure!(call.arguments.len() <= 64 * 1024, "工具调用参数超过上限");
        }
        Ok(delta.content.filter(|text| !text.is_empty()))
    }
}

pub async fn read_chat_completion<F: Future<Output = Result<()>>>(
    response: Response,
    protocol: ChatProtocol,
    mut usage_recorder: Option<UsageRecorder>,
    progress_timeout: Duration,
    mut on_text: impl FnMut(String) -> F,
) -> Result<ChatCompletion> {
    let sse = is_event_stream(&response);
    let mut completion = ChatCompletion::default();
    let mut decoder = ChatDecoder::new(protocol);
    if sse {
        let mut total = 0;
        let mut event_boundary = false;
        let mut line_has_bytes = false;
        let mut previous_cr = false;
        let chunks = response.bytes_stream().map(move |chunk| {
            let chunk = match chunk {
                Err(err) if err.is_timeout() => return Err(ModelStreamStalled.into()),
                chunk => chunk.context("接收模型流失败")?,
            };
            total += chunk.len();
            ensure!(total <= MAX_RESPONSE, "模型流超过 4 MiB");
            // SSE carries the last event ID forward. Reset it at each frame
            // so a data-only frame cannot be mistaken for an identified replay.
            let mut framed = Vec::with_capacity(chunk.len());
            for &byte in &chunk {
                if previous_cr && byte == b'\n' {
                    previous_cr = false;
                    framed.push(byte);
                    continue;
                }
                if event_boundary {
                    framed.extend_from_slice(b"id:\n");
                    event_boundary = false;
                }
                previous_cr = byte == b'\r';
                if matches!(byte, b'\r' | b'\n') {
                    event_boundary = !line_has_bytes;
                    line_has_bytes = false;
                } else {
                    line_has_bytes = true;
                }
                framed.push(byte);
            }
            Ok::<_, anyhow::Error>(framed)
        });
        let mut events = Box::pin(chunks.eventsource());
        let mut seen = BTreeSet::new();
        let mut event_count = 0;
        let mut grace = None;
        let mut progress_deadline = tokio::time::Instant::now() + progress_timeout;
        loop {
            let event =
                match tokio::time::timeout_at(grace.unwrap_or(progress_deadline), events.next())
                    .await
                {
                    Ok(event) => event,
                    Err(_) if completion.done => break,
                    Err(_) => return Err(ModelStreamStalled.into()),
                };
            let Some(event) = event else { break };
            let event = match event {
                Ok(event) => event,
                Err(_) if completion.done => break,
                Err(EventStreamError::Transport(err)) => return Err(err.context("模型流中断")),
                Err(err) => bail!("模型流中断：{err}"),
            };
            event_count += 1;
            ensure!(event_count <= 8192, "模型事件数超过上限");
            if !event.id.is_empty() && !seen.insert((event.id, event.data.clone())) {
                continue;
            }
            if event.data == "[DONE]" {
                if protocol == ChatProtocol::OpenaiChat {
                    completion.done = true;
                }
                break;
            }
            let data = match serde_json::from_str(&event.data) {
                Ok(packet) => packet,
                Err(_) if completion.done => break,
                Err(err) => return Err(err).context("无法读取模型流消息"),
            };
            if let Some(recorder) = &mut usage_recorder {
                recorder.observe_cache(protocol, &data);
            }
            let Some(packet) = decoder.decode(data, true)? else {
                continue;
            };
            let packet = serde_json::from_value(packet).context("无法读取模型流消息")?;
            let before = completion.progress_bytes();
            if let Some(text) = completion.push(packet)? {
                if let Some(recorder) = &mut usage_recorder {
                    recorder.observe_text(&text);
                }
                on_text(text).await?;
            }
            if completion.done {
                grace.get_or_insert_with(|| {
                    tokio::time::Instant::now() + Duration::from_millis(200)
                });
            } else if completion.progress_bytes() > before {
                progress_deadline = tokio::time::Instant::now() + progress_timeout;
            }
        }
        ensure!(completion.done, "模型流在完成前断开");
    } else {
        let body = response_body(response, MAX_RESPONSE).await?;
        let data = serde_json::from_slice(&body).context("无法读取模型答复")?;
        if let Some(recorder) = &mut usage_recorder {
            recorder.observe_cache(protocol, &data);
        }
        let packet = decoder.decode(data, false)?.context("模型回复缺少内容")?;
        let packet = serde_json::from_value(packet).context("无法读取模型答复")?;
        if let Some(text) = completion.push(packet)? {
            on_text(text).await?;
        }
        ensure!(
            protocol == ChatProtocol::OpenaiChat || completion.done,
            "模型回复未完成"
        );
    }
    completion.replay = decoder.finish();
    let mut ids = BTreeSet::new();
    ensure!(
        (!completion.expects_calls || !completion.calls.is_empty())
            && completion.calls.values().all(|call| !call.id.is_empty()
                && ids.insert(&call.id)
                && !call.name.is_empty()
                && serde_json::from_str::<Value>(&call.arguments)
                    .is_ok_and(|args| args.is_object())),
        "模型返回了不完整或重复的工具调用"
    );
    if let Some(recorder) = usage_recorder {
        recorder.finish(completion.usage.unwrap_or_default());
    }
    Ok(completion)
}

pub async fn response_body(mut response: Response, limit: usize) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    loop {
        let chunk = match response.chunk().await {
            Err(err) if err.is_timeout() => return Err(ModelStreamStalled.into()),
            chunk => chunk?,
        };
        let Some(chunk) = chunk else { break };
        ensure!(bytes.len() + chunk.len() <= limit, "模型响应超过大小上限");
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}
