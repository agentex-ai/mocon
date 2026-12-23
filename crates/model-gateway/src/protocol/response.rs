use super::ChatProtocol;
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

pub struct ChatDecoder {
    protocol: ChatProtocol,
    calls: BTreeMap<u64, (usize, bool)>,
    gemini_calls: usize,
    text_received: bool,
    stop: Option<String>,
    input_tokens: Option<u64>,
    output_tokens: Option<u64>,
    replay: Value,
}

impl ChatDecoder {
    pub fn new(protocol: ChatProtocol) -> Self {
        Self {
            protocol,
            calls: BTreeMap::new(),
            gemini_calls: 0,
            text_received: false,
            stop: None,
            input_tokens: None,
            output_tokens: None,
            replay: Value::Null,
        }
    }

    pub fn finish(self) -> Option<Value> {
        (!self.replay.is_null() && (self.protocol != ChatProtocol::Gemini || self.gemini_calls > 0))
            .then_some(self.replay)
    }

    pub fn decode(&mut self, body: Value, stream: bool) -> Result<Option<Value>> {
        if self.protocol == ChatProtocol::OpenaiChat
            || body.get("error").is_some_and(Value::is_object)
        {
            return Ok(Some(body));
        }
        let mut delta = json!({});
        let mut usage = Value::Null;
        let stop = match self.protocol {
            ChatProtocol::OpenaiChat => unreachable!(),
            ChatProtocol::OpenaiResponses => {
                self.responses(&body, stream, &mut delta, &mut usage)?
            }
            ChatProtocol::AnthropicMessages => {
                self.anthropic(&body, stream, &mut delta, &mut usage)?
            }
            ChatProtocol::Gemini => self.gemini(&body, &mut delta, &mut usage)?,
        };
        if stop.is_none() && delta.as_object().is_some_and(Map::is_empty) && usage.is_null() {
            return Ok(None);
        }
        let field = if stream { "delta" } else { "message" };
        let mut packet = json!({"choices":[{"index":0, (field):delta, "finish_reason":stop}]});
        if !usage.is_null() {
            packet["usage"] = usage;
        }
        Ok(Some(packet))
    }

    fn tool(
        &mut self,
        delta: &mut Value,
        key: u64,
        id: &Value,
        name: &Value,
        arguments: Option<&str>,
    ) -> Result<()> {
        if self.calls.contains_key(&key) {
            return Ok(());
        }
        let id = id
            .as_str()
            .filter(|id| !id.is_empty())
            .context("模型工具缺少调用编号")?;
        let name = name
            .as_str()
            .filter(|name| !name.is_empty())
            .context("模型工具缺少名称")?;
        let index = self.calls.len();
        self.calls.insert(key, (index, arguments.is_some()));
        let mut call = json!({"index":index, "id":id, "type":"function", "function":{"name":name}});
        if let Some(arguments) = arguments {
            call["function"]["arguments"] = json!(arguments);
        }
        push_call(delta, call);
        Ok(())
    }

    fn tool_args(
        &mut self,
        delta: &mut Value,
        key: u64,
        arguments: &str,
        complete: bool,
    ) -> Result<()> {
        let (index, received) = self
            .calls
            .get_mut(&key)
            .context("收到未开始的工具调用参数")?;
        if complete && *received || arguments.is_empty() {
            return Ok(());
        }
        *received = true;
        push_call(
            delta,
            json!({"index":index, "function":{"arguments":arguments}}),
        );
        Ok(())
    }

    fn responses(
        &mut self,
        body: &Value,
        stream: bool,
        delta: &mut Value,
        usage: &mut Value,
    ) -> Result<Option<String>> {
        let complete = if stream {
            match body["type"].as_str().unwrap_or_default() {
                "response.output_text.delta" => {
                    let text = body["delta"].as_str().context("Responses 文本片段无效")?;
                    self.text_received |= !text.is_empty();
                    delta["content"] = json!(text);
                }
                "response.reasoning_summary_text.delta" => {
                    delta["reasoning_content"] = body["delta"].clone()
                }
                "response.refusal.delta" => bail!("模型拒绝生成结果"),
                "response.output_item.added" if body["item"]["type"] == "function_call" => {
                    let item = &body["item"];
                    self.tool(
                        delta,
                        position(body, "output_index")?,
                        &item["call_id"],
                        &item["name"],
                        None,
                    )?;
                }
                "response.function_call_arguments.delta" => {
                    let fragment = body["delta"]
                        .as_str()
                        .context("Responses 工具参数片段无效")?;
                    self.tool_args(delta, position(body, "output_index")?, fragment, false)?;
                }
                "response.output_item.done" if body["item"]["type"] == "function_call" => {
                    let item = &body["item"];
                    let key = position(body, "output_index")?;
                    self.tool(delta, key, &item["call_id"], &item["name"], None)?;
                    self.tool_args(
                        delta,
                        key,
                        item["arguments"].as_str().unwrap_or_default(),
                        true,
                    )?;
                }
                "response.completed" => {
                    return self.responses_complete(&body["response"], delta, usage);
                }
                "response.incomplete" | "response.failed" | "error" => {
                    let message = body["response"]["error"]["message"]
                        .as_str()
                        .or(body["message"].as_str());
                    bail!(
                        "Responses 请求未完成：{}",
                        message.unwrap_or("上游报告失败")
                    );
                }
                _ => {}
            }
            false
        } else {
            true
        };
        if complete {
            self.responses_complete(body, delta, usage)
        } else {
            Ok(None)
        }
    }

    fn responses_complete(
        &mut self,
        body: &Value,
        delta: &mut Value,
        usage: &mut Value,
    ) -> Result<Option<String>> {
        ensure!(body["status"] == "completed", "Responses 未返回完整结果");
        let output = body["output"].as_array().context("Responses 缺少输出")?;
        let mut text = String::new();
        for (key, item) in output.iter().enumerate() {
            match item["type"].as_str() {
                Some("function_call") => {
                    let key = key as u64;
                    self.tool(delta, key, &item["call_id"], &item["name"], None)?;
                    self.tool_args(
                        delta,
                        key,
                        item["arguments"]
                            .as_str()
                            .context("Responses 缺少工具结果参数")?,
                        true,
                    )?;
                }
                Some("message") => {
                    for part in item["content"].as_array().into_iter().flatten() {
                        ensure!(part["type"] != "refusal", "模型拒绝生成结果");
                        if part["type"] == "output_text" && !self.text_received {
                            text.push_str(part["text"].as_str().unwrap_or_default());
                        }
                    }
                }
                _ => {}
            }
        }
        if !text.is_empty() {
            delta["content"] = json!(text);
        }
        if !self.calls.is_empty() {
            self.replay = Value::Array(
                output
                    .iter()
                    .filter(|item| {
                        matches!(
                            item["type"].as_str(),
                            Some("reasoning" | "message" | "function_call")
                        )
                    })
                    .cloned()
                    .collect(),
            );
        }
        *usage = token_usage(
            &body["usage"],
            "input_tokens",
            "output_tokens",
            "total_tokens",
        );
        Ok(Some(
            if self.calls.is_empty() {
                "stop"
            } else {
                "tool_calls"
            }
            .into(),
        ))
    }

    fn anthropic(
        &mut self,
        body: &Value,
        stream: bool,
        delta: &mut Value,
        usage: &mut Value,
    ) -> Result<Option<String>> {
        if !stream {
            let content = body["content"]
                .as_array()
                .context("Anthropic 缺少回复内容")?;
            let mut text = String::new();
            for (key, block) in content.iter().enumerate() {
                match block["type"].as_str() {
                    Some("text") => text.push_str(block["text"].as_str().unwrap_or_default()),
                    Some("tool_use") => self.tool(
                        delta,
                        key as u64,
                        &block["id"],
                        &block["name"],
                        Some(&block["input"].to_string()),
                    )?,
                    _ => {}
                }
            }
            if !text.is_empty() {
                delta["content"] = json!(text);
            }
            *usage = token_usage(
                &body["usage"],
                "input_tokens",
                "output_tokens",
                "total_tokens",
            );
            return Ok(Some(anthropic_stop(&body["stop_reason"])?.into()));
        }
        match body["type"].as_str().unwrap_or_default() {
            "message_start" => {
                self.input_tokens = body["message"]["usage"]["input_tokens"].as_u64()
            }
            "content_block_start" => {
                let block = &body["content_block"];
                match block["type"].as_str() {
                    Some("tool_use") => {
                        let arguments = block["input"]
                            .as_object()
                            .filter(|args| !args.is_empty())
                            .map(|_| block["input"].to_string());
                        self.tool(
                            delta,
                            position(body, "index")?,
                            &block["id"],
                            &block["name"],
                            arguments.as_deref(),
                        )?;
                    }
                    Some("text") => delta["content"] = block["text"].clone(),
                    Some("thinking") => delta["reasoning_content"] = block["thinking"].clone(),
                    _ => {}
                }
            }
            "content_block_delta" => {
                let fragment = &body["delta"];
                match fragment["type"].as_str() {
                    Some("text_delta") => delta["content"] = fragment["text"].clone(),
                    Some("thinking_delta") => {
                        delta["reasoning_content"] = fragment["thinking"].clone()
                    }
                    Some("input_json_delta") => self.tool_args(
                        delta,
                        position(body, "index")?,
                        fragment["partial_json"]
                            .as_str()
                            .context("Anthropic 工具参数片段无效")?,
                        false,
                    )?,
                    _ => {}
                }
            }
            "content_block_stop" => {
                let key = position(body, "index")?;
                if self.calls.contains_key(&key) {
                    self.tool_args(delta, key, "{}", true)?;
                }
            }
            "message_delta" => {
                if body["delta"]["stop_reason"].is_string() {
                    self.stop = Some(anthropic_stop(&body["delta"]["stop_reason"])?.into());
                }
                self.output_tokens = body["usage"]["output_tokens"]
                    .as_u64()
                    .or(self.output_tokens);
                self.input_tokens = body["usage"]["input_tokens"].as_u64().or(self.input_tokens);
            }
            "message_stop" => {
                *usage = counts(self.input_tokens, self.output_tokens, None);
                return Ok(Some(
                    self.stop.take().context("Anthropic 回复缺少停止原因")?,
                ));
            }
            _ => {}
        }
        Ok(None)
    }

    fn gemini(
        &mut self,
        body: &Value,
        delta: &mut Value,
        usage: &mut Value,
    ) -> Result<Option<String>> {
        ensure!(
            body["promptFeedback"]["blockReason"].is_null(),
            "Gemini 拒绝处理请求"
        );
        let candidate = &body["candidates"][0];
        let mut text = String::new();
        let mut reasoning = String::new();
        for part in candidate["content"]["parts"]
            .as_array()
            .into_iter()
            .flatten()
        {
            if self.replay.is_null() {
                self.replay = json!({"parts":[], "ids":{}});
            }
            // The signature decorates a part, and Gemini requires the original
            // ordering when those parts are sent back with a tool result.
            self.replay["parts"]
                .as_array_mut()
                .expect("generated Gemini replay")
                .push(part.clone());
            if let Some(chunk) = part["text"].as_str() {
                if part["thought"] == true {
                    reasoning.push_str(chunk);
                } else {
                    text.push_str(chunk);
                }
            }
            if let Some(call) = part.get("functionCall") {
                let index = self.gemini_calls;
                self.gemini_calls += 1;
                let id = format!("mocon_gemini_{index}");
                let name = call["name"]
                    .as_str()
                    .filter(|name| !name.is_empty())
                    .context("Gemini 工具缺少名称")?;
                let args = call.get("args").cloned().unwrap_or_else(|| json!({}));
                ensure!(args.is_object(), "Gemini 工具参数无效");
                push_call(
                    delta,
                    json!({"index":index, "id":id, "type":"function", "function":{"name":name, "arguments":args.to_string()}}),
                );
                if let Some(vendor_id) = call.get("id").filter(|value| value.is_string()) {
                    self.replay["ids"][&id] = vendor_id.clone();
                }
            }
        }
        if !text.is_empty() {
            delta["content"] = json!(text);
        }
        if !reasoning.is_empty() {
            delta["reasoning_content"] = json!(reasoning);
        }
        let info = &body["usageMetadata"];
        let output = info["candidatesTokenCount"]
            .as_u64()
            .map(|tokens| tokens.saturating_add(info["thoughtsTokenCount"].as_u64().unwrap_or(0)));
        *usage = counts(
            info["promptTokenCount"].as_u64(),
            output,
            info["totalTokenCount"].as_u64(),
        );
        Ok(candidate["finishReason"].as_str().map(|reason| {
            match reason {
                "STOP" if self.gemini_calls > 0 => "tool_calls",
                "STOP" => "stop",
                "MAX_TOKENS" => "length",
                reason => reason,
            }
            .into()
        }))
    }
}

fn position(body: &Value, field: &str) -> Result<u64> {
    body[field].as_u64().context("模型流消息缺少位置编号")
}

fn anthropic_stop(reason: &Value) -> Result<&str> {
    Ok(
        match reason.as_str().context("Anthropic 回复缺少停止原因")? {
            "end_turn" | "stop_sequence" => "stop",
            "tool_use" => "tool_calls",
            "max_tokens" => "length",
            reason => reason,
        },
    )
}

fn push_call(delta: &mut Value, call: Value) {
    if let Some(calls) = delta["tool_calls"].as_array_mut() {
        calls.push(call);
    } else {
        delta["tool_calls"] = json!([call]);
    }
}

fn token_usage(body: &Value, input: &str, output: &str, total: &str) -> Value {
    let cached = body["prompt_tokens_details"]["cached_tokens"]
        .as_u64()
        .or_else(|| body["input_tokens_details"]["cached_tokens"].as_u64())
        .or_else(|| body["cache_read_input_tokens"].as_u64())
        .or_else(|| body["prompt_cache_hit_tokens"].as_u64());
    let mut obj = counts(
        body[input].as_u64(),
        body[output].as_u64(),
        body[total].as_u64(),
    );
    if let (Some(cached), Some(map)) = (cached, obj.as_object_mut()) {
        map.insert("cached_tokens".to_owned(), json!(cached));
    }
    obj
}

fn counts(input: Option<u64>, output: Option<u64>, total: Option<u64>) -> Value {
    if input.is_none() && output.is_none() && total.is_none() {
        return Value::Null;
    }
    let total = total.or_else(|| input.zip(output).map(|(a, b)| a.saturating_add(b)));
    json!({"prompt_tokens":input, "completion_tokens":output, "total_tokens":total})
}
