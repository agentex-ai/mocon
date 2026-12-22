use crate::{ChatCompletion, ChatProtocol, Gateway, read_chat_completion};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    io::{ErrorKind, Read},
    path::Path,
    time::{Duration, Instant},
};

pub fn verification_plugin_enabled(root: &Path) -> Result<bool> {
    let directory = root.join("plugins/model-verification");
    match directory.symlink_metadata() {
        Ok(info) => ensure!(info.is_dir(), "模型验证插件目录须为普通目录"),
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error).context("无法读取模型验证插件目录"),
    }
    match directory.join(".mocon-disabled").symlink_metadata() {
        Ok(_) => return Ok(false),
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(error).context("无法检查模型验证插件启用状态"),
    }
    validate_manifest(&directory)?;
    Ok(true)
}

pub fn validate_manifest(directory: &Path) -> Result<()> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Manifest {
        version: u8,
        kind: String,
    }

    let path = directory.join("model-verification.toml");
    ensure!(
        path.symlink_metadata()?.is_file(),
        "模型验证清单须为普通文件"
    );
    let mut source = String::new();
    fs::File::open(path)?
        .take(1025)
        .read_to_string(&mut source)?;
    ensure!(source.len() <= 1024, "模型验证清单超过 1 KiB");
    let manifest: Manifest = toml::from_str(&source)?;
    ensure!(
        manifest.version == 1 && manifest.kind == "model-verification",
        "不支持的模型验证清单"
    );
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VerifyModel {
    pub route: String,
    #[serde(default)]
    pub index: usize,
}

#[derive(Serialize)]
pub struct ModelVerification {
    pub provider: String,
    pub model: String,
    pub protocol: ChatProtocol,
    pub request_url: String,
    pub chat: VerificationStage,
    pub tools: Option<VerificationStage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<EndpointSuggestion>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alternative: Option<ProtocolVerification>,
}

#[derive(Serialize)]
pub struct ProtocolVerification {
    pub protocol: ChatProtocol,
    pub request_url: String,
    pub chat: VerificationStage,
}

#[derive(Serialize)]
pub struct EndpointSuggestion {
    pub base_url: String,
    pub protocol: ChatProtocol,
}

#[derive(Serialize)]
pub struct VerificationStage {
    pub elapsed_ms: u64,
    pub http_status: Option<u16>,
    pub error: Option<String>,
}

impl VerificationStage {
    fn record(started: Instant, http_status: Option<u16>, result: Result<()>) -> Self {
        Self {
            elapsed_ms: started.elapsed().as_millis() as u64,
            http_status,
            error: result.err().map(|error| error.to_string()),
        }
    }
}

fn endpoint_suggestion(base: &reqwest::Url, status: Option<u16>) -> Option<EndpointSuggestion> {
    if !matches!(status, Some(404 | 405)) {
        return None;
    }
    let address = base.as_str().trim_end_matches('/');
    let (root, protocol) = [
        ("/chat/completions", ChatProtocol::OpenaiChat),
        ("/responses", ChatProtocol::OpenaiResponses),
        ("/messages", ChatProtocol::AnthropicMessages),
    ]
    .into_iter()
    .find_map(|(suffix, protocol)| {
        address.strip_suffix(suffix)
            .filter(|_| base.path().trim_end_matches('/').ends_with(suffix))
            .map(|root| (root, protocol))
    })?;
    Some(EndpointSuggestion { base_url: format!("{root}/"), protocol })
}

impl Gateway {
    pub async fn verify_model(&self, alias: &str, index: usize) -> Option<ModelVerification> {
        let protocol = self.chat_target_protocol(alias, index)?;
        let target = &self.routes()[alias][index];
        let base = &self.0.providers[&target.provider].base_url;
        let request_url = protocol.chat_url(base, &target.model, true).ok()?.to_string();
        let chat = self.probe_model_chat(alias, index, protocol).await;
        let tools = if chat.error.is_none() && target.tools.unwrap_or(index == 0) {
            let started = Instant::now();
            let mut http_status = None;
            let result = self.probe_model_tools(alias, index, &mut http_status).await;
            Some(VerificationStage::record(started, http_status, result))
        } else {
            None
        };
        let mut suggestion = endpoint_suggestion(base, chat.http_status);
        // ponytail: try one OpenAI sibling on the same API root using the same bearer format.
        // Different credential formats or roots need a separately configured target.
        let alternate_protocol = match protocol {
            ChatProtocol::OpenaiChat => Some(ChatProtocol::OpenaiResponses),
            ChatProtocol::OpenaiResponses => Some(ChatProtocol::OpenaiChat),
            _ => None,
        };
        let alternative = if suggestion.is_none()
            && matches!(chat.http_status, Some(400 | 404 | 405 | 422 | 501))
            && let Some(protocol) = alternate_protocol
            && let Ok(url) = protocol.chat_url(base, &target.model, true)
        {
            let chat = self.probe_model_chat(alias, index, protocol).await;
            if chat.error.is_none() {
                suggestion = Some(EndpointSuggestion {
                    base_url: base.to_string(),
                    protocol,
                });
            }
            Some(ProtocolVerification {
                protocol,
                request_url: url.to_string(),
                chat,
            })
        } else {
            None
        };
        Some(ModelVerification {
            provider: target.provider.clone(),
            model: target.model.clone(),
            protocol,
            request_url,
            suggestion,
            chat,
            tools,
            alternative,
        })
    }

    async fn probe_model_chat(
        &self,
        alias: &str,
        index: usize,
        protocol: ChatProtocol,
    ) -> VerificationStage {
        let started = Instant::now();
        let mut http_status = None;
        let result = self
            .send_model_probe(
                alias,
                index,
                protocol,
                &mut http_status,
                json!({
                    "stream": true, "max_tokens": 512,
                    "messages": [{"role": "user", "content": "Reply with a short greeting."}]
                }),
            )
            .await
            .and_then(|reply| {
                ensure!(
                    reply.calls.is_empty() && !reply.text.trim().is_empty(),
                    "模型未返回对话正文"
                );
                Ok(())
            });
        VerificationStage::record(started, http_status, result)
    }

    pub async fn verify_model_tools(&self, alias: &str, index: usize) -> Result<()> {
        self.probe_model_tools(alias, index, &mut None).await
    }

    async fn probe_model_tools(&self, alias: &str, index: usize, http_status: &mut Option<u16>) -> Result<()> {
        const TOOL: &str = "mocon_probe";
        let protocol = self
            .chat_target_protocol(alias, index)
            .context("找不到待验证的对话模型")?;
        let target = &self.routes()[alias][index];
        tokio::time::timeout(Duration::from_secs(32), async {
            let mut body = json!({
                "stream": true, "max_tokens": 512,
                "messages": [{
                    "role": "user",
                    "content": "Call mocon_probe once without arguments. Then reply with the exact code returned by the tool."
                }],
                "tools": [{"type": "function", "function": {
                    "name": TOOL, "description": "Check the model connection",
                    "parameters": {"type": "object", "properties": {}, "additionalProperties": false}
                }}]
            });
            let completion = self.send_model_probe(alias, index, protocol, http_status, body.clone()).await?;
            let mut calls = completion.calls.values();
            let call = calls.next().filter(|call| call.name == TOOL && calls.next().is_none())
                .context("模型没有返回测试工具调用，请检查模型是否支持工具")?;
            ensure!(
                serde_json::from_str::<serde_json::Map<String, Value>>(&call.arguments)?.is_empty(),
                "测试工具只接受空参数"
            );
            let mut assistant = json!({
                "role": "assistant", "content": completion.text, "tool_calls": [call.as_message()]
            });
            if !completion.reasoning.is_empty() {
                assistant["reasoning_content"] = json!(completion.reasoning);
            }
            if let Some(payload) = completion.replay {
                assistant["_mocon_replay"] = json!({
                    "provider": target.provider, "model": target.model,
                    "protocol": protocol.name(), "payload": payload
                });
            }
            let mut code = [0; 4];
            getrandom::fill(&mut code).map_err(|_| anyhow::anyhow!("无法生成验证口令"))?;
            let code = format!("MOCON-{:08X}", u32::from_be_bytes(code));
            body["messages"].as_array_mut().expect("probe messages").extend([
                assistant,
                json!({"role": "tool", "tool_call_id": call.id, "content": code}),
            ]);
            let result = self.send_model_probe(alias, index, protocol, http_status, body).await?;
            ensure!(result.calls.is_empty() && result.text.contains(&code), "模型未复述工具返回的验证口令");
            Ok(())
        })
        .await
        .context("连接测试超时，请稍后重试")?
    }

    async fn send_model_probe(
        &self,
        alias: &str,
        index: usize,
        protocol: ChatProtocol,
        http_status: &mut Option<u16>,
        body: Value,
    ) -> Result<ChatCompletion> {
        *http_status = None;
        let response = self
            .probe_chat_target_with_protocol(alias, index, Some(protocol), body)
            .await?;
        let status = response.status();
        *http_status = Some(status.as_u16());
        if !status.is_success() {
            let detail = match status.as_u16() {
                401 | 403 => "平台拒绝了令牌或模型权限",
                402 | 429 => "平台额度不足或请求太频繁",
                404 | 405 => "请检查上游的模型、API 根地址和协议",
                400 | 422 => "平台拒绝了请求参数",
                _ => "上游返回错误",
            };
            bail!("HTTP {} · {detail}", status.as_u16());
        }
        read_chat_completion(
            response,
            protocol,
            None,
            Duration::from_secs(14),
            |_| async { Ok(()) },
        )
        .await
        .map_err(|_| anyhow::anyhow!("验证响应不完整或超时"))
    }
}
