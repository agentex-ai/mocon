//! Bidirectional Multi-Protocol Translation for Mocon BYOC Gateway.
//!
//! Enables external agents wired via `mocon-agent-wiring` — such as **Claude Code**
//! (`POST /v1/messages` Anthropic Messages schema) and **Codex CLI** (`POST /v1/responses`
//! OpenAI Responses schema) — to seamlessly execute on local Homelab Ollama / vLLM / llama.cpp
//! compute nodes or fail over across heterogeneous subscription & BYOK providers.

use anyhow::{Context, Result};
use serde_json::{Value, json};

/// Translates an Anthropic `POST /v1/messages` request payload into unified OpenAI Chat Completions JSON.
pub fn anthropic_messages_to_openai_chat(req: &Value) -> Result<Value> {
    let model = req
        .get("model")
        .and_then(Value::as_str)
        .unwrap_or("auto")
        .to_owned();
    let max_tokens = req.get("max_tokens").and_then(Value::as_u64).unwrap_or(4096);

    let mut out_messages = Vec::new();

    if let Some(sys) = req.get("system") {
        let sys_text = match sys {
            Value::String(s) => s.clone(),
            Value::Array(blocks) => blocks
                .iter()
                .filter_map(|b| b.get("text").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join("\n"),
            _ => String::new(),
        };
        if !sys_text.is_empty() {
            out_messages.push(json!({ "role": "system", "content": sys_text }));
        }
    }

    let in_messages = req
        .get("messages")
        .and_then(Value::as_array)
        .context("Anthropic request missing 'messages' array")?;

    for msg in in_messages {
        let role = msg.get("role").and_then(Value::as_str).unwrap_or("user");
        match msg.get("content") {
            Some(Value::String(text)) => {
                out_messages.push(json!({ "role": role, "content": text }));
            }
            Some(Value::Array(blocks)) => {
                let mut text_parts = Vec::new();
                let mut tool_calls = Vec::new();
                for block in blocks {
                    match block.get("type").and_then(Value::as_str) {
                        Some("text") => {
                            if let Some(t) = block.get("text").and_then(Value::as_str) {
                                text_parts.push(t);
                            }
                        }
                        Some("tool_use") => {
                            let id = block.get("id").and_then(Value::as_str).unwrap_or("call_1");
                            let name = block.get("name").and_then(Value::as_str).unwrap_or("tool");
                            let input = block.get("input").cloned().unwrap_or_else(|| json!({}));
                            tool_calls.push(json!({
                                "id": id,
                                "type": "function",
                                "function": {
                                    "name": name,
                                    "arguments": serde_json::to_string(&input).unwrap_or_else(|_| "{}".into())
                                }
                            }));
                        }
                        Some("tool_result") => {
                            let call_id = block
                                .get("tool_use_id")
                                .and_then(Value::as_str)
                                .unwrap_or("call_1");
                            let content_str = match block.get("content") {
                                Some(Value::String(s)) => s.clone(),
                                Some(other) => other.to_string(),
                                None => String::new(),
                            };
                            out_messages.push(json!({
                                "role": "tool",
                                "tool_call_id": call_id,
                                "content": content_str
                            }));
                        }
                        _ => {}
                    }
                }
                if !tool_calls.is_empty() {
                    out_messages.push(json!({
                        "role": "assistant",
                        "content": text_parts.join("\n"),
                        "tool_calls": tool_calls
                    }));
                } else if !text_parts.is_empty() {
                    out_messages.push(json!({
                        "role": role,
                        "content": text_parts.join("\n")
                    }));
                }
            }
            _ => {}
        }
    }

    let mut chat_req = json!({
        "model": model,
        "messages": out_messages,
        "max_tokens": max_tokens,
        "stream": false
    });

    if let Some(tools) = req.get("tools").and_then(Value::as_array)
        && !tools.is_empty()
    {
        let mapped_tools: Vec<Value> = tools
            .iter()
            .map(|t| {
                json!({
                    "type": "function",
                    "function": {
                        "name": t.get("name").and_then(Value::as_str).unwrap_or("tool"),
                        "description": t.get("description").and_then(Value::as_str).unwrap_or(""),
                        "parameters": t.get("input_schema").cloned().unwrap_or_else(|| json!({"type": "object"}))
                    }
                })
            })
            .collect();
        chat_req["tools"] = Value::Array(mapped_tools);
    }

    Ok(chat_req)
}

/// Translates an OpenAI Chat Completions JSON response back into Anthropic Messages schema.
pub fn openai_chat_to_anthropic_messages(resp: &Value, requested_model: &str) -> Value {
    let choice_msg = &resp["choices"][0]["message"];
    let mut content_blocks = Vec::new();

    if let Some(text) = choice_msg.get("content").and_then(Value::as_str)
        && !text.is_empty()
    {
        content_blocks.push(json!({ "type": "text", "text": text }));
    }

    let mut has_tool_use = false;
    if let Some(calls) = choice_msg.get("tool_calls").and_then(Value::as_array) {
        for call in calls {
            has_tool_use = true;
            let id = call.get("id").and_then(Value::as_str).unwrap_or("toolu_1");
            let name = call["function"]["name"].as_str().unwrap_or("tool");
            let args_raw = call["function"]["arguments"].as_str().unwrap_or("{}");
            let input: Value = serde_json::from_str(args_raw).unwrap_or_else(|_| json!({}));
            content_blocks.push(json!({
                "type": "tool_use",
                "id": id,
                "name": name,
                "input": input
            }));
        }
    }

    if content_blocks.is_empty() {
        content_blocks.push(json!({ "type": "text", "text": "" }));
    }

    let input_tokens = resp["usage"]["prompt_tokens"].as_u64().unwrap_or(0);
    let output_tokens = resp["usage"]["completion_tokens"].as_u64().unwrap_or(0);

    json!({
        "id": resp.get("id").and_then(Value::as_str).unwrap_or("msg_mocon_byoc"),
        "type": "message",
        "role": "assistant",
        "model": requested_model,
        "content": content_blocks,
        "stop_reason": if has_tool_use { "tool_use" } else { "end_turn" },
        "stop_sequence": Value::Null,
        "usage": {
            "input_tokens": input_tokens,
            "output_tokens": output_tokens
        }
    })
}

/// Translates an OpenAI `POST /v1/responses` request (used by Codex CLI) into unified Chat Completions JSON.
pub fn openai_responses_to_openai_chat(req: &Value) -> Result<Value> {
    let model = req
        .get("model")
        .and_then(Value::as_str)
        .unwrap_or("auto")
        .to_owned();
    let mut messages = Vec::new();

    if let Some(inst) = req.get("instructions").and_then(Value::as_str)
        && !inst.is_empty()
    {
        messages.push(json!({ "role": "system", "content": inst }));
    }

    match req.get("input") {
        Some(Value::String(s)) => {
            messages.push(json!({ "role": "user", "content": s }));
        }
        Some(Value::Array(items)) => {
            for item in items {
                if item.get("type").and_then(Value::as_str) == Some("function_call_output") {
                    messages.push(json!({
                        "role": "tool",
                        "tool_call_id": item.get("call_id").and_then(Value::as_str).unwrap_or("call_1"),
                        "content": item.get("output").and_then(Value::as_str).unwrap_or("")
                    }));
                    continue;
                }
                let role = item.get("role").and_then(Value::as_str).unwrap_or("user");
                let text = match item.get("content") {
                    Some(Value::String(s)) => s.clone(),
                    Some(Value::Array(parts)) => parts
                        .iter()
                        .filter_map(|p| p.get("text").and_then(Value::as_str))
                        .collect::<Vec<_>>()
                        .join("\n"),
                    _ => String::new(),
                };
                if !text.is_empty() {
                    messages.push(json!({ "role": role, "content": text }));
                }
            }
        }
        _ => {
            messages.push(json!({ "role": "user", "content": "" }));
        }
    }

    let mut chat_req = json!({
        "model": model,
        "messages": messages,
        "stream": false
    });
    if let Some(max_tok) = req.get("max_output_tokens").and_then(Value::as_u64) {
        chat_req["max_tokens"] = Value::from(max_tok);
    }
    if let Some(tools) = req.get("tools").and_then(Value::as_array)
        && !tools.is_empty()
    {
        let mapped: Vec<Value> = tools
            .iter()
            .map(|t| {
                if t.get("function").is_some() {
                    t.clone()
                } else {
                    json!({
                        "type": "function",
                        "function": {
                            "name": t.get("name").and_then(Value::as_str).unwrap_or("tool"),
                            "description": t.get("description").and_then(Value::as_str).unwrap_or(""),
                            "parameters": t.get("parameters").cloned().unwrap_or_else(|| json!({"type": "object"}))
                        }
                    })
                }
            })
            .collect();
        chat_req["tools"] = Value::Array(mapped);
    }
    Ok(chat_req)
}

/// Translates an OpenAI Chat Completions JSON response back into OpenAI `/v1/responses` schema.
pub fn openai_chat_to_openai_responses(resp: &Value, requested_model: &str) -> Value {
    let choice_msg = &resp["choices"][0]["message"];
    let text = choice_msg
        .get("content")
        .and_then(Value::as_str)
        .unwrap_or("");
    let mut output_items = Vec::new();

    if !text.is_empty() || choice_msg.get("tool_calls").is_none() {
        output_items.push(json!({
            "type": "message",
            "role": "assistant",
            "status": "completed",
            "content": [{
                "type": "output_text",
                "text": text,
                "annotations": []
            }]
        }));
    }

    if let Some(calls) = choice_msg.get("tool_calls").and_then(Value::as_array) {
        for call in calls {
            output_items.push(json!({
                "type": "function_call",
                "call_id": call.get("id").and_then(Value::as_str).unwrap_or("call_1"),
                "name": call["function"]["name"].as_str().unwrap_or("tool"),
                "arguments": call["function"]["arguments"].as_str().unwrap_or("{}")
            }));
        }
    }

    let in_tok = resp["usage"]["prompt_tokens"].as_u64().unwrap_or(0);
    let out_tok = resp["usage"]["completion_tokens"].as_u64().unwrap_or(0);

    json!({
        "id": resp.get("id").and_then(Value::as_str).unwrap_or("resp_mocon_byoc"),
        "object": "response",
        "status": "completed",
        "model": requested_model,
        "output": output_items,
        "output_text": text,
        "usage": {
            "input_tokens": in_tok,
            "output_tokens": out_tok,
            "total_tokens": in_tok + out_tok
        }
    })
}

/// Converts a completed OpenAI Chat Completions JSON payload (already DLP-restored) into
/// canonical OpenAI `text/event-stream` (`data: ...\n\n` + `data: [DONE]\n\n`) SSE frames
/// so streaming clients (`stream: true`) receive valid chunked deltas and tool calls.
pub fn openai_chat_to_sse_frames(resp: &Value, model: &str) -> Vec<(Option<&'static str>, String)> {
    let id = resp
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("chatcmpl_mocon_byoc");
    let msg = &resp["choices"][0]["message"];
    let mut frames = Vec::new();

    // 1. Role announcement delta
    frames.push((
        None,
        json!({
            "id": id,
            "object": "chat.completion.chunk",
            "model": model,
            "choices": [{
                "index": 0,
                "delta": { "role": "assistant" },
                "finish_reason": Value::Null
            }]
        })
        .to_string(),
    ));

    // 2. Content delta chunks
    if let Some(text) = msg.get("content").and_then(Value::as_str)
        && !text.is_empty()
    {
        frames.push((
            None,
            json!({
                "id": id,
                "object": "chat.completion.chunk",
                "model": model,
                "choices": [{
                    "index": 0,
                    "delta": { "content": text },
                    "finish_reason": Value::Null
                }]
            })
            .to_string(),
        ));
    }

    // 3. Tool call deltas if present
    let has_tools = if let Some(calls) = msg.get("tool_calls").and_then(Value::as_array)
        && !calls.is_empty()
    {
        let indexed_calls: Vec<Value> = calls
            .iter()
            .enumerate()
            .map(|(idx, c)| {
                let mut obj = c.clone();
                obj["index"] = Value::from(idx);
                obj
            })
            .collect();
        frames.push((
            None,
            json!({
                "id": id,
                "object": "chat.completion.chunk",
                "model": model,
                "choices": [{
                    "index": 0,
                    "delta": { "tool_calls": indexed_calls },
                    "finish_reason": Value::Null
                }]
            })
            .to_string(),
        ));
        true
    } else {
        false
    };

    // 4. Final finish_reason + usage frame + `[DONE]`
    frames.push((
        None,
        json!({
            "id": id,
            "object": "chat.completion.chunk",
            "model": model,
            "choices": [{
                "index": 0,
                "delta": {},
                "finish_reason": if has_tools { "tool_calls" } else { "stop" }
            }],
            "usage": resp.get("usage").cloned().unwrap_or_else(|| json!({}))
        })
        .to_string(),
    ));
    frames.push((None, "[DONE]".to_owned()));
    frames
}

/// Converts a completed OpenAI Chat Completions JSON payload into official Anthropic Messages SSE
/// events (`message_start`, `content_block_start`, `content_block_delta`, `content_block_stop`,
/// `message_delta`, `message_stop`) expected by Claude Code when `"stream": true`.
pub fn openai_chat_to_anthropic_sse_frames(
    resp: &Value,
    requested_model: &str,
) -> Vec<(Option<&'static str>, String)> {
    let anth = openai_chat_to_anthropic_messages(resp, requested_model);
    let msg_id = anth["id"].as_str().unwrap_or("msg_mocon_byoc");
    let in_tok = anth["usage"]["input_tokens"].as_u64().unwrap_or(0);
    let out_tok = anth["usage"]["output_tokens"].as_u64().unwrap_or(0);
    let stop_reason = anth["stop_reason"].as_str().unwrap_or("end_turn");

    let mut frames = Vec::new();
    frames.push((
        Some("message_start"),
        json!({
            "type": "message_start",
            "message": {
                "id": msg_id,
                "type": "message",
                "role": "assistant",
                "model": requested_model,
                "content": [],
                "stop_reason": Value::Null,
                "stop_sequence": Value::Null,
                "usage": { "input_tokens": in_tok, "output_tokens": 0 }
            }
        })
        .to_string(),
    ));

    if let Some(blocks) = anth["content"].as_array() {
        for (idx, block) in blocks.iter().enumerate() {
            match block.get("type").and_then(Value::as_str) {
                Some("text") => {
                    let text = block.get("text").and_then(Value::as_str).unwrap_or("");
                    frames.push((
                        Some("content_block_start"),
                        json!({
                            "type": "content_block_start",
                            "index": idx,
                            "content_block": { "type": "text", "text": "" }
                        })
                        .to_string(),
                    ));
                    frames.push((
                        Some("content_block_delta"),
                        json!({
                            "type": "content_block_delta",
                            "index": idx,
                            "delta": { "type": "text_delta", "text": text }
                        })
                        .to_string(),
                    ));
                    frames.push((
                        Some("content_block_stop"),
                        json!({ "type": "content_block_stop", "index": idx }).to_string(),
                    ));
                }
                Some("tool_use") => {
                    let tid = block.get("id").and_then(Value::as_str).unwrap_or("toolu_1");
                    let name = block.get("name").and_then(Value::as_str).unwrap_or("tool");
                    let input_json = serde_json::to_string(&block["input"]).unwrap_or_else(|_| "{}".into());
                    frames.push((
                        Some("content_block_start"),
                        json!({
                            "type": "content_block_start",
                            "index": idx,
                            "content_block": { "type": "tool_use", "id": tid, "name": name, "input": {} }
                        })
                        .to_string(),
                    ));
                    frames.push((
                        Some("content_block_delta"),
                        json!({
                            "type": "content_block_delta",
                            "index": idx,
                            "delta": { "type": "input_json_delta", "partial_json": input_json }
                        })
                        .to_string(),
                    ));
                    frames.push((
                        Some("content_block_stop"),
                        json!({ "type": "content_block_stop", "index": idx }).to_string(),
                    ));
                }
                _ => {}
            }
        }
    }

    frames.push((
        Some("message_delta"),
        json!({
            "type": "message_delta",
            "delta": { "stop_reason": stop_reason, "stop_sequence": Value::Null },
            "usage": { "output_tokens": out_tok }
        })
        .to_string(),
    ));
    frames.push((
        Some("message_stop"),
        json!({ "type": "message_stop" }).to_string(),
    ));
    frames
}

/// Converts a completed OpenAI Chat Completions JSON payload into OpenAI `/v1/responses` SSE events
/// (`response.created`, `response.output_text.delta`, `response.completed`) for Codex CLI streaming.
pub fn openai_chat_to_responses_sse_frames(
    resp: &Value,
    requested_model: &str,
) -> Vec<(Option<&'static str>, String)> {
    let full = openai_chat_to_openai_responses(resp, requested_model);
    let out_text = full["output_text"].as_str().unwrap_or("");
    let mut frames = Vec::new();

    frames.push((
        Some("response.created"),
        json!({
            "type": "response.created",
            "response": {
                "id": full["id"],
                "object": "response",
                "status": "in_progress",
                "model": requested_model
            }
        })
        .to_string(),
    ));
    if !out_text.is_empty() {
        frames.push((
            Some("response.output_text.delta"),
            json!({
                "type": "response.output_text.delta",
                "output_index": 0,
                "content_index": 0,
                "delta": out_text
            })
            .to_string(),
        ));
    }
    frames.push((
        Some("response.completed"),
        json!({
            "type": "response.completed",
            "response": full
        })
        .to_string(),
    ));
    frames
}

/// Translates a Google Gemini `generateContent` / `streamGenerateContent` request body
/// (`POST /v1beta/models/{model}:generateContent`) into unified OpenAI Chat Completions JSON.
pub fn gemini_generate_to_openai_chat(req: &Value, model_hint: &str) -> Result<Value> {
    let mut messages = Vec::new();

    if let Some(sys) = req
        .get("systemInstruction")
        .or_else(|| req.get("system_instruction"))
        && let Some(parts) = sys.get("parts").and_then(Value::as_array)
    {
        let sys_text: String = parts
            .iter()
            .filter_map(|p| p.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n");
        if !sys_text.is_empty() {
            messages.push(json!({ "role": "system", "content": sys_text }));
        }
    }

    let contents = req
        .get("contents")
        .and_then(Value::as_array)
        .context("Gemini generateContent request missing 'contents' array")?;

    for (c_idx, item) in contents.iter().enumerate() {
        let raw_role = item.get("role").and_then(Value::as_str).unwrap_or("user");
        let role = if raw_role == "model" {
            "assistant"
        } else {
            "user"
        };
        let parts = item
            .get("parts")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        let mut text_segments = Vec::new();
        let mut tool_calls = Vec::new();

        for (p_idx, part) in parts.iter().enumerate() {
            if let Some(t) = part.get("text").and_then(Value::as_str) {
                text_segments.push(t);
            }
            if let Some(fc) = part.get("functionCall") {
                let name = fc.get("name").and_then(Value::as_str).unwrap_or("tool");
                let args = fc.get("args").cloned().unwrap_or_else(|| json!({}));
                tool_calls.push(json!({
                    "id": format!("gem_call_{c_idx}_{p_idx}"),
                    "type": "function",
                    "function": {
                        "name": name,
                        "arguments": serde_json::to_string(&args).unwrap_or_else(|_| "{}".into())
                    }
                }));
            }
            if let Some(fr) = part.get("functionResponse") {
                let name = fr.get("name").and_then(Value::as_str).unwrap_or("tool");
                let resp_obj = fr.get("response").cloned().unwrap_or_else(|| json!({}));
                messages.push(json!({
                    "role": "tool",
                    "tool_call_id": format!("gem_resp_{name}_{c_idx}"),
                    "content": resp_obj.to_string()
                }));
            }
        }

        if !tool_calls.is_empty() {
            messages.push(json!({
                "role": "assistant",
                "content": text_segments.join("\n"),
                "tool_calls": tool_calls
            }));
        } else if !text_segments.is_empty() {
            messages.push(json!({
                "role": role,
                "content": text_segments.join("\n")
            }));
        }
    }

    let mut chat_req = json!({
        "model": if model_hint.is_empty() { "auto" } else { model_hint },
        "messages": messages,
        "stream": false
    });

    if let Some(max_tok) = req
        .get("generationConfig")
        .and_then(|g| g.get("maxOutputTokens"))
        .and_then(Value::as_u64)
    {
        chat_req["max_tokens"] = Value::from(max_tok);
    }

    if let Some(tool_groups) = req.get("tools").and_then(Value::as_array) {
        let mut mapped_tools = Vec::new();
        for group in tool_groups {
            if let Some(decls) = group
                .get("functionDeclarations")
                .and_then(Value::as_array)
            {
                for d in decls {
                    mapped_tools.push(json!({
                        "type": "function",
                        "function": {
                            "name": d.get("name").and_then(Value::as_str).unwrap_or("tool"),
                            "description": d.get("description").and_then(Value::as_str).unwrap_or(""),
                            "parameters": d.get("parameters").cloned().unwrap_or_else(|| json!({"type": "object"}))
                        }
                    }));
                }
            }
        }
        if !mapped_tools.is_empty() {
            chat_req["tools"] = Value::Array(mapped_tools);
        }
    }

    Ok(chat_req)
}

/// Translates an OpenAI Chat Completions JSON payload back into Gemini `GenerateContentResponse`.
pub fn openai_chat_to_gemini_generate(resp: &Value, requested_model: &str) -> Value {
    let msg = &resp["choices"][0]["message"];
    let mut parts = Vec::new();

    if let Some(text) = msg.get("content").and_then(Value::as_str)
        && !text.is_empty()
    {
        parts.push(json!({ "text": text }));
    }

    if let Some(calls) = msg.get("tool_calls").and_then(Value::as_array) {
        for call in calls {
            let name = call["function"]["name"].as_str().unwrap_or("tool");
            let raw_args = call["function"]["arguments"].as_str().unwrap_or("{}");
            let args: Value = serde_json::from_str(raw_args).unwrap_or_else(|_| json!({}));
            parts.push(json!({
                "functionCall": {
                    "name": name,
                    "args": args
                }
            }));
        }
    }

    if parts.is_empty() {
        parts.push(json!({ "text": "" }));
    }

    let in_tok = resp["usage"]["prompt_tokens"].as_u64().unwrap_or(0);
    let out_tok = resp["usage"]["completion_tokens"].as_u64().unwrap_or(0);

    json!({
        "candidates": [{
            "content": {
                "role": "model",
                "parts": parts
            },
            "finishReason": "STOP",
            "index": 0
        }],
        "usageMetadata": {
            "promptTokenCount": in_tok,
            "candidatesTokenCount": out_tok,
            "totalTokenCount": in_tok + out_tok
        },
        "modelVersion": requested_model
    })
}

/// Converts a completed OpenAI Chat Completions JSON payload into Gemini `:streamGenerateContent?alt=sse`
/// event frames (`data: <GenerateContentResponse>\n\n`).
pub fn openai_chat_to_gemini_sse_frames(
    resp: &Value,
    requested_model: &str,
) -> Vec<(Option<&'static str>, String)> {
    let gem = openai_chat_to_gemini_generate(resp, requested_model);
    vec![(None, gem.to_string())]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_anthropic_messages_and_openai_responses_translations() -> Result<()> {
        let anth_req = json!({
            "model": "claude-sonnet-4",
            "system": "You are a helpful coding agent.",
            "max_tokens": 1024,
            "messages": [{"role": "user", "content": "Run echo"}],
            "tools": [{
                "name": "echo_tool",
                "description": "Echo string",
                "input_schema": {"type": "object", "properties": {"text": {"type": "string"}}}
            }]
        });
        let chat_req = anthropic_messages_to_openai_chat(&anth_req)?;
        assert_eq!(chat_req["messages"][0]["role"], "system");
        assert_eq!(chat_req["tools"][0]["function"]["name"], "echo_tool");

        let upstream_chat_resp = json!({
            "id": "chatcmpl_1",
            "choices": [{
                "message": {
                    "role": "assistant",
                    "content": "Calling tool",
                    "tool_calls": [{
                        "id": "toolu_abc",
                        "type": "function",
                        "function": {"name": "echo_tool", "arguments": "{\"text\":\"hi\"}"}
                    }]
                }
            }],
            "usage": {"prompt_tokens": 20, "completion_tokens": 10}
        });
        let anth_resp = openai_chat_to_anthropic_messages(&upstream_chat_resp, "claude-sonnet-4");
        assert_eq!(anth_resp["stop_reason"], "tool_use");
        assert_eq!(anth_resp["content"][1]["type"], "tool_use");
        assert_eq!(anth_resp["content"][1]["input"]["text"], "hi");

        let codex_req = json!({
            "model": "gpt-5-codex",
            "instructions": "Be concise",
            "input": "Fix main.rs"
        });
        let codex_chat = openai_responses_to_openai_chat(&codex_req)?;
        assert_eq!(codex_chat["messages"][1]["content"], "Fix main.rs");
        let codex_resp = openai_chat_to_openai_responses(&upstream_chat_resp, "gpt-5-codex");
        assert_eq!(codex_resp["output_text"], "Calling tool");
        Ok(())
    }
}
