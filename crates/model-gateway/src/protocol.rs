use anyhow::{Context, Result, bail};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

mod response;
pub use response::ChatDecoder;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ChatProtocol {
    #[default]
    OpenaiChat,
    OpenaiResponses,
    AnthropicMessages,
    Gemini,
}

impl ChatProtocol {
    pub fn name(self) -> &'static str {
        match self {
            Self::OpenaiChat => "openai-chat",
            Self::OpenaiResponses => "openai-responses",
            Self::AnthropicMessages => "anthropic-messages",
            Self::Gemini => "gemini",
        }
    }

    pub(crate) fn key_header(self) -> &'static str {
        match self {
            Self::OpenaiChat | Self::OpenaiResponses => "authorization",
            Self::AnthropicMessages => "x-api-key",
            Self::Gemini => "x-goog-api-key",
        }
    }

    pub(crate) fn chat_url(self, base: &Url, model: &str, stream: bool) -> Result<Url> {
        Ok(match self {
            Self::OpenaiChat => base.join("chat/completions")?,
            Self::OpenaiResponses => base.join("responses")?,
            Self::AnthropicMessages => base.join("messages")?,
            Self::Gemini => {
                let mut url = base.clone();
                let name = model.strip_prefix("models/").unwrap_or(model);
                let method = if stream { "streamGenerateContent" } else { "generateContent" };
                url.path_segments_mut()
                    .expect("validated API URL")
                    .pop_if_empty()
                    .push("models")
                    .push(&format!("{name}:{method}"));
                if stream {
                    url.query_pairs_mut().append_pair("alt", "sse");
                }
                url
            }
        })
    }

    // The desktop uses Chat Completions messages for tools, checkpoints and fallbacks.
    pub(crate) fn chat_request(
        self,
        base: &Url,
        provider: &str,
        model: &str,
        body: &Value,
        desktop: bool,
    ) -> Result<(Url, Value)> {
        if self == Self::OpenaiChat {
            let mut body = body.clone();
            if let Some(messages) = body["messages"].as_array_mut() {
                for message in messages.iter_mut().filter_map(Value::as_object_mut) {
                    message.remove("_mocon_replay");
                }
            }
            return Ok((self.chat_url(base, model, false)?, body));
        }
        let messages = body["messages"]
            .as_array()
            .context("模型请求缺少 messages")?;
        let tools = body["tools"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        let stream = body["stream"].as_bool().unwrap_or(false);
        let max_tokens = body["max_completion_tokens"]
            .as_u64()
            .or(body["max_tokens"].as_u64());
        let reasoning_effort = body["reasoning_effort"]
            .as_str()
            .filter(|value| !value.is_empty());
        let replay = |message: &Value| {
            let state = &message["_mocon_replay"];
            (desktop
                && state["provider"] == provider
                && state["model"] == model
                && state["protocol"] == self.name())
            .then(|| state["payload"].clone())
        };
        let request = match self {
            Self::OpenaiChat => unreachable!(),
            Self::OpenaiResponses => responses_request(
                messages,
                tools,
                model,
                stream,
                max_tokens,
                reasoning_effort,
                replay,
            )?,
            Self::AnthropicMessages => anthropic_request(messages, tools, model, stream, max_tokens.unwrap_or(4096))?,
            Self::Gemini => gemini_request(messages, tools, max_tokens, replay)?,
        };
        Ok((self.chat_url(base, model, stream)?, request))
    }
}

enum Part<'a> {
    Text(&'a str),
    Image(&'a str),
}

fn parts(content: &Value) -> Result<Vec<Part<'_>>> {
    match content {
        Value::Null => Ok(vec![]),
        Value::String(text) => Ok((!text.is_empty())
            .then_some(Part::Text(text))
            .into_iter()
            .collect()),
        Value::Array(parts) => parts
            .iter()
            .map(|part| match part["type"].as_str() {
                Some("text") => Ok(Part::Text(
                    part["text"].as_str().context("模型内容缺少文本")?,
                )),
                Some("image_url") => Ok(Part::Image(
                    part["image_url"]["url"]
                        .as_str()
                        .context("模型内容缺少图像地址")?,
                )),
                _ => bail!("不支持的模型内容类型"),
            })
            .collect(),
        _ => bail!("不支持的模型消息内容"),
    }
}

fn image_data(url: &str) -> Result<Option<(&str, &str)>> {
    url.strip_prefix("data:")
        .map(|data| {
            data.split_once(";base64,")
                .context("图像须为 Base64 数据 URL")
        })
        .transpose()
}

fn text(content: &Value) -> Result<String> {
    parts(content)?
        .into_iter()
        .map(|part| match part {
            Part::Text(text) => Ok(text),
            Part::Image(_) => bail!("此消息类型需要文本内容"),
        })
        .collect::<Result<Vec<_>>>()
        .map(|parts| parts.join("\n"))
}

fn calls(message: &Value) -> impl Iterator<Item = &Value> {
    message["tool_calls"].as_array().into_iter().flatten()
}

fn arguments(call: &Value) -> Result<Value> {
    let arguments = call["function"]["arguments"]
        .as_str()
        .context("工具调用缺少参数")?;
    let object: Value = serde_json::from_str(arguments).context("工具调用参数无效")?;
    anyhow::ensure!(object.is_object(), "工具调用参数须为对象");
    Ok(object)
}

fn responses_request(
    messages: &[Value],
    tools: &[Value],
    model: &str,
    stream: bool,
    max_tokens: Option<u64>,
    reasoning_effort: Option<&str>,
    replay: impl Fn(&Value) -> Option<Value>,
) -> Result<Value> {
    let mut input = Vec::new();
    for message in messages {
        let role = message["role"].as_str().context("模型消息缺少角色")?;
        if role == "tool" {
            input.push(json!({"type":"function_call_output", "call_id":message["tool_call_id"], "output":text(&message["content"])?}));
            continue;
        }
        if let Some(Value::Array(output)) = replay(message) {
            input.extend(output);
            continue;
        }
        if let Some(content) = message["content"]
            .as_str()
            .filter(|value| !value.is_empty())
        {
            input.push(json!({"role":role, "content":content}));
        } else {
            let content = parts(&message["content"])?
                .into_iter()
                .map(|part| match part {
                    Part::Text(text) => json!({"type":"input_text", "text":text}),
                    Part::Image(url) => {
                        json!({"type":"input_image", "image_url":url, "detail":"auto"})
                    }
                })
                .collect::<Vec<_>>();
            if !content.is_empty() {
                input.push(json!({"role":role, "content":content}));
            }
        }
        for call in calls(message) {
            input.push(json!({"type":"function_call", "call_id":call["id"], "name":call["function"]["name"], "arguments":call["function"]["arguments"]}));
        }
    }
    let mut body = json!({"model":model, "input":input, "stream":stream, "store":false, "include":["reasoning.encrypted_content"]});
    if let Some(cache_key) = responses_prompt_cache_key(messages) {
        body["prompt_cache_key"] = json!(cache_key);
    }
    if !tools.is_empty() {
        body["tools"] = Value::Array(tools.iter().map(|tool| {
            let function = &tool["function"];
            json!({"type":"function", "name":function["name"], "description":function["description"], "parameters":function["parameters"], "strict":false})
        }).collect());
    }
    if let Some(limit) = max_tokens {
        body["max_output_tokens"] = json!(limit);
    }
    if let Some(effort) = reasoning_effort {
        body["reasoning"] = json!({"effort": effort});
    }
    Ok(body)
}

fn responses_prompt_cache_key(messages: &[Value]) -> Option<String> {
    // Deterministic 64-bit FNV-1a hash of the system/developer prefix for OpenAI Responses prefix caching.
    let mut hash: u64 = 0xcbf29ce484222325;
    let mut saw_system = false;
    for message in messages {
        let Some(role) = message["role"].as_str() else {
            continue;
        };
        if role != "system" && role != "developer" {
            continue;
        }
        if let Ok(content) = text(&message["content"])
            && !content.is_empty()
        {
            saw_system = true;
            for byte in content.as_bytes() {
                hash ^= u64::from(*byte);
                hash = hash.wrapping_mul(0x100000001b3);
            }
            hash ^= 0xff;
            hash = hash.wrapping_mul(0x100000001b3);
        }
    }
    saw_system.then(|| format!("mocon-{hash:016x}"))
}

fn push_message(messages: &mut Vec<Value>, role: &str, key: &str, blocks: Vec<Value>) {
    if blocks.is_empty() {
        return;
    }
    if let Some(previous) = messages
        .last_mut()
        .filter(|message| message["role"] == role)
    {
        previous[key]
            .as_array_mut()
            .expect("generated message")
            .extend(blocks);
    } else {
        messages.push(json!({"role":role, (key): blocks}));
    }
}

fn anthropic_request(
    messages: &[Value],
    tools: &[Value],
    model: &str,
    stream: bool,
    max_tokens: u64,
) -> Result<Value> {
    let mut system = Vec::new();
    let mut history = Vec::new();
    for message in messages {
        let role = message["role"].as_str().context("模型消息缺少角色")?;
        let content = &message["content"];
        match role {
            "system" | "developer" => {
                system.push(text(content)?);
                continue;
            }
            "tool" => {
                push_message(
                    &mut history,
                    "user",
                    "content",
                    vec![
                        json!({"type":"tool_result", "tool_use_id":message["tool_call_id"], "content":text(content)?}),
                    ],
                );
                continue;
            }
            "assistant" | "user" => {}
            _ => bail!("Anthropic 消息角色无效"),
        }
        let mut blocks = Vec::new();
        for part in parts(content)? {
            blocks.push(match part {
                Part::Text(text) => json!({"type":"text", "text":text}),
                Part::Image(url) => {
                    let source = match image_data(url)? {
                        Some((mime, data)) => {
                            json!({"type":"base64", "media_type":mime, "data":data})
                        }
                        None => json!({"type":"url", "url":url}),
                    };
                    json!({"type":"image", "source":source})
                }
            });
        }
        for call in calls(message) {
            blocks.push(json!({"type":"tool_use", "id":call["id"], "name":call["function"]["name"], "input":arguments(call)?}));
        }
        push_message(&mut history, role, "content", blocks);
    }
    let mut body =
        json!({"model":model, "messages":history, "max_tokens":max_tokens, "stream":stream});
    let joined_system = system
        .into_iter()
        .filter(|entry| !entry.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    if !joined_system.is_empty() {
        body["system"] = json!([{
            "type": "text",
            "text": joined_system,
            "cache_control": {"type": "ephemeral"}
        }]);
    }
    if !tools.is_empty() {
        let mut tool_defs: Vec<Value> = tools
            .iter()
            .map(|tool| {
                let f = &tool["function"];
                json!({"name":f["name"], "description":f["description"], "input_schema":f["parameters"]})
            })
            .collect();
        if let Some(last_tool) = tool_defs.last_mut().and_then(Value::as_object_mut) {
            last_tool.insert("cache_control".to_owned(), json!({"type": "ephemeral"}));
        }
        body["tools"] = Value::Array(tool_defs);
    }
    // Place an ephemeral cache breakpoint on the latest user/tool_result content block
    // so multi-turn agent loops reuse the entire conversation prefix.
    if let Some(messages) = body["messages"].as_array_mut()
        && let Some(last_user) = messages
            .iter_mut()
            .rev()
            .find(|message| message["role"] == "user")
        && let Some(last_block) = last_user["content"]
            .as_array_mut()
            .and_then(|blocks| blocks.last_mut())
            .and_then(Value::as_object_mut)
    {
        last_block.insert("cache_control".to_owned(), json!({"type": "ephemeral"}));
    }
    Ok(body)
}

fn gemini_request(
    messages: &[Value],
    tools: &[Value],
    max_tokens: Option<u64>,
    replay: impl Fn(&Value) -> Option<Value>,
) -> Result<Value> {
    let mut system = Vec::new();
    let mut history = Vec::new();
    let mut active_calls = BTreeMap::new();
    for message in messages {
        let role = message["role"].as_str().context("模型消息缺少角色")?;
        let content = &message["content"];
        match role {
            "system" | "developer" => {
                system.push(text(content)?);
                continue;
            }
            "tool" => {
                let id = message["tool_call_id"]
                    .as_str()
                    .context("Gemini 工具结果缺少调用编号")?;
                let (name, vendor_id): &(&Value, Option<Value>) = active_calls
                    .get(id)
                    .context("Gemini 工具结果没有匹配的调用")?;
                let mut function = json!({"name":name, "response":{"result":text(content)?}});
                if let Some(id) = vendor_id {
                    function["id"] = id.clone();
                }
                push_message(
                    &mut history,
                    "user",
                    "parts",
                    vec![json!({"functionResponse":function})],
                );
                continue;
            }
            "assistant" | "user" => active_calls.clear(),
            _ => bail!("Gemini 消息角色无效"),
        }
        let native = replay(message).unwrap_or_default();
        let native_parts = native["parts"].as_array();
        let mut blocks = if let Some(parts) = native_parts {
            parts.clone()
        } else {
            parts(content)?
                .into_iter()
                .map(|part| {
                    Ok(match part {
                        Part::Text(text) => json!({"text":text}),
                        Part::Image(url) => match image_data(url)? {
                            Some((mime, data)) => {
                                json!({"inlineData":{"mimeType":mime, "data":data}})
                            }
                            None => json!({"fileData":{"fileUri":url}}),
                        },
                    })
                })
                .collect::<Result<Vec<_>>>()?
        };
        for call in calls(message) {
            let id = call["id"].as_str().context("Gemini 工具调用缺少编号")?;
            let name = &call["function"]["name"];
            let vendor_id = native["ids"].get(id).cloned();
            if native_parts.is_none() {
                blocks.push(json!({"functionCall":{"name":name, "args":arguments(call)?}}));
            }
            active_calls.insert(id, (name, vendor_id));
        }
        let role = if role == "assistant" { "model" } else { "user" };
        push_message(&mut history, role, "parts", blocks);
    }
    let mut body = json!({"contents":history});
    if !system.is_empty() {
        body["systemInstruction"] = json!({"parts":[{"text":system.join("\n\n")}]});
    }
    if !tools.is_empty() {
        let declarations = tools.iter().map(|tool| {
            let f = &tool["function"];
            json!({"name":f["name"], "description":f["description"], "parametersJsonSchema":f["parameters"]})
        }).collect::<Vec<_>>();
        body["tools"] = json!([{"functionDeclarations":declarations}]);
    }
    if let Some(limit) = max_tokens {
        body["generationConfig"] = json!({"maxOutputTokens":limit});
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anthropic_request_attaches_ephemeral_cache_breakpoints() {
        let messages = vec![
            json!({"role": "system", "content": "You are a coding agent."}),
            json!({"role": "user", "content": "Fix the bug"}),
            json!({
                "role": "assistant",
                "content": "Checking files",
                "tool_calls": [{
                    "id": "call_1",
                    "type": "function",
                    "function": {"name": "read_file", "arguments": "{\"path\":\"src/lib.rs\"}"}
                }]
            }),
            json!({"role": "tool", "tool_call_id": "call_1", "content": "fn main() {}"}),
        ];
        let tools = vec![
            json!({"type": "function", "function": {"name": "read_file", "description": "Read", "parameters": {"type": "object"}}}),
            json!({"type": "function", "function": {"name": "run_test", "description": "Test", "parameters": {"type": "object"}}}),
        ];

        let body = anthropic_request(&messages, &tools, "claude-sonnet-4-6", true, 8192).unwrap();

        assert_eq!(
            body["system"],
            json!([{
                "type": "text",
                "text": "You are a coding agent.",
                "cache_control": {"type": "ephemeral"}
            }])
        );
        assert!(body["tools"][0].get("cache_control").is_none());
        assert_eq!(
            body["tools"][1]["cache_control"],
            json!({"type": "ephemeral"})
        );
        assert!(body["messages"][0]["content"][0].get("cache_control").is_none());
        assert_eq!(
            body["messages"][2]["content"][0]["cache_control"],
            json!({"type": "ephemeral"})
        );
    }

    #[test]
    fn anthropic_request_skips_empty_system_blocks() {
        let messages = vec![
            json!({"role": "system", "content": ""}),
            json!({"role": "user", "content": "hello"}),
        ];

        let body = anthropic_request(&messages, &[], "claude-sonnet-4-6", false, 1024).unwrap();
        assert!(body.get("system").is_none());
        assert_eq!(
            body["messages"][0]["content"][0]["cache_control"],
            json!({"type": "ephemeral"})
        );
    }

    #[test]
    fn responses_request_attaches_stable_prompt_cache_key() {
        let messages = vec![
            json!({"role": "system", "content": "You are Mocon Coding Harness."}),
            json!({"role": "user", "content": "Run tests"}),
        ];
        let b1 = responses_request(&messages, &[], "gpt-5.4", true, None, None, |_| None).unwrap();
        let b2 = responses_request(&messages, &[], "gpt-5.4", true, None, None, |_| None).unwrap();
        let key1 = b1["prompt_cache_key"].as_str().unwrap();
        let key2 = b2["prompt_cache_key"].as_str().unwrap();
        assert!(key1.starts_with("mocon-"));
        assert_eq!(key1, key2);
    }

    #[test]
    fn responses_request_forwards_reasoning_effort() {
        let messages = vec![json!({"role": "user", "content": "Plan the fix"})];
        let body =
            responses_request(&messages, &[], "gpt-5.4", true, Some(4096), Some("high"), |_| {
                None
            })
            .unwrap();
        assert_eq!(body["reasoning"], json!({"effort": "high"}));
        assert_eq!(body["max_output_tokens"], json!(4096));
    }
}
