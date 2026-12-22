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
            Self::OpenaiResponses => responses_request(messages, tools, model, stream, max_tokens, replay)?,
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
    if !tools.is_empty() {
        body["tools"] = Value::Array(tools.iter().map(|tool| {
            let function = &tool["function"];
            json!({"type":"function", "name":function["name"], "description":function["description"], "parameters":function["parameters"], "strict":false})
        }).collect());
    }
    if let Some(limit) = max_tokens {
        body["max_output_tokens"] = json!(limit);
    }
    Ok(body)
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
    if !system.is_empty() {
        body["system"] = json!(system.join("\n\n"));
    }
    if !tools.is_empty() {
        body["tools"] = Value::Array(tools.iter().map(|tool| {
            let f = &tool["function"];
            json!({"name":f["name"], "description":f["description"], "input_schema":f["parameters"]})
        }).collect());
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
