use super::{service_endpoint, validate_env};
use anyhow::{Context, Result, bail, ensure};
use eventsource_stream::Eventsource;
use futures_util::StreamExt;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::{collections::BTreeMap, time::Duration};

mod host;
mod session;
mod stdio;
pub(super) use host::attach as attach_grants;
pub(crate) use session::McpToolRejected;
pub use session::{McpServer, McpSession};

#[derive(Clone, Deserialize, Hash)]
#[serde(deny_unknown_fields)]
pub struct McpTool {
    pub name: String,
    pub description: String,
    endpoint: String,
    endpoint_env: Option<String>,
    api_key_env: Option<String>,
    parameters: BTreeMap<String, Parameter>,
}

#[derive(Clone, Deserialize, Hash)]
#[serde(deny_unknown_fields)]
struct Parameter {
    #[serde(rename = "type")]
    kind: ParameterType,
    description: String,
    #[serde(default)]
    required: bool,
}

#[derive(Clone, Copy, Deserialize, Hash)]
#[serde(rename_all = "kebab-case")]
enum ParameterType {
    String,
    StringArray,
}

fn valid_name(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

fn validate_tool_name(name: &str, reserved: Option<&str>) -> Result<()> {
    ensure!(valid_name(name), "MCP 工具名无效");
    ensure!(
        reserved != Some(name)
            && !matches!(
                name,
                "read_attachment"
                    | crate::run::READ_PROJECT_CONTEXT
                    | crate::run::READ_HISTORY_ARTIFACT
                    | crate::run::RECALL_MEMORY
                    | crate::run::SUBMIT_PLAN
                    | "draft_artifact"
                    | "compare_quotes"
                    | "plugin_transform"
                    | web_query::NAME
                    | deep_analysis::NAME
                    | local_search::NAME
                    | local_search::READ
                    | table_analysis::NAME
            ),
        "MCP 工具名与宿主工具冲突"
    );
    Ok(())
}

fn resolved_endpoint(value: &str, variable: Option<&str>) -> Result<String> {
    validate_env(variable)?;
    let default = service_endpoint(value)?;
    match variable.and_then(|name| std::env::var(name).ok()) {
        Some(value) if !value.trim().is_empty() => Ok(service_endpoint(value.trim())?.into()),
        _ => Ok(default.into()),
    }
}

fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .build()?)
}

impl McpTool {
    pub(super) fn validate(mut self, reserved: Option<&str>) -> Result<Self> {
        validate_tool_name(&self.name, reserved)?;
        ensure!(!self.description.trim().is_empty(), "MCP 工具缺少说明");
        for (name, parameter) in &self.parameters {
            ensure!(
                valid_name(name) && !parameter.description.trim().is_empty(),
                "MCP 参数 {name} 的定义无效"
            );
        }
        validate_env(self.api_key_env.as_deref())?;
        self.endpoint = resolved_endpoint(&self.endpoint, self.endpoint_env.as_deref())?;
        Ok(self)
    }

    pub fn properties(&self) -> Value {
        Value::Object(self.parameters.iter().map(|(name, parameter)| {
            let schema = match parameter.kind {
                ParameterType::String => json!({"type": "string", "description": parameter.description}),
                ParameterType::StringArray => json!({"type": "array", "items": {"type": "string"}, "description": parameter.description}),
            };
            (name.clone(), schema)
        }).collect())
    }

    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    pub fn required(&self) -> Vec<&str> {
        self.parameters
            .iter()
            .filter(|(_, parameter)| parameter.required)
            .map(|(name, _)| name.as_str())
            .collect()
    }

    fn arguments(&self, args: &Value) -> Result<Value> {
        let args = args.as_object().context("MCP 参数须为 JSON 对象")?;
        let mut output = Map::new();
        for (name, value) in args {
            let param = self
                .parameters
                .get(name)
                .with_context(|| format!("MCP 参数 {name} 未声明"))?;
            let text = |value: &Value| {
                value
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .with_context(|| format!("MCP 参数 {name} 需要非空文本"))
            };
            let value = match param.kind {
                ParameterType::String => Value::String(text(value)?),
                ParameterType::StringArray => json!(
                    value
                        .as_array()
                        .with_context(|| format!("MCP 参数 {name} 需要文本数组"))?
                        .iter()
                        .map(text)
                        .collect::<Result<Vec<_>>>()?
                ),
            };
            output.insert(name.clone(), value);
        }
        for name in self.required() {
            ensure!(output.contains_key(name), "MCP 缺少必填参数 {name}");
        }
        Ok(Value::Object(output))
    }

    pub async fn call(&self, args: &Value, remaining: Duration) -> Result<String> {
        let request = serde_json::to_vec(&json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": { "name": self.name, "arguments": self.arguments(args)? }
        }))?;
        ensure!(request.len() <= 64 * 1024, "MCP 请求超过 64 KiB");
        let mut url = service_endpoint(&self.endpoint)?;
        url.query_pairs_mut().append_pair("session_id", "mocon");
        let mut request = client()?
            .post(url)
            .timeout(remaining.min(Duration::from_secs(180)))
            .header("Content-Type", "application/json")
            .body(request);
        if let Some(key) = self
            .api_key_env
            .as_ref()
            .and_then(|name| std::env::var(name).ok())
            && !key.trim().is_empty()
        {
            request = request.header("X-API-Key", key.trim());
        }
        result_text(&response_result(request.send().await?, 1).await?)
    }
}

fn successful(response: &reqwest::Response) -> Result<()> {
    ensure!(
        response.status().is_success(),
        "MCP 服务返回 HTTP {}",
        response.status()
    );
    Ok(())
}

const MAX_RESPONSE: usize = 128 * 1024;

fn notification(value: &Value) -> bool {
    value["jsonrpc"] == "2.0" && value.get("id").is_none() && value["method"].is_string()
}

#[derive(Debug)]
struct RpcReplyError {
    #[cfg(feature = "desktop")]
    code: Option<i64>,
    message: String,
}

impl std::fmt::Display for RpcReplyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "MCP 服务报告错误：{}", self.message)
    }
}

impl std::error::Error for RpcReplyError {}

#[cfg(feature = "desktop")]
pub(super) fn probe_error(error: anyhow::Error) -> String {
    if let Some(rpc) = error.downcast_ref::<RpcReplyError>() {
        return rpc.code.map_or_else(
            || "MCP 服务拒绝请求".into(),
            |code| format!("MCP 服务拒绝请求（错误码 {code}）"),
        );
    }
    if let Some(transport) = error.downcast_ref::<reqwest::Error>() {
        return if transport.is_timeout() {
            "MCP 请求超时"
        } else if transport.is_connect() {
            "无法连接 MCP 服务"
        } else {
            "MCP 响应传输失败"
        }
        .into();
    }
    format!("{error:#}")
}

async fn response_result(mut response: reqwest::Response, id: u64) -> Result<Value> {
    successful(&response)?;
    let sse = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| {
            value
                .split(';')
                .next()
                .is_some_and(|mime| mime.trim().eq_ignore_ascii_case("text/event-stream"))
        });
    if sse {
        let mut received = 0;
        let chunks = response.bytes_stream().map(|chunk| -> Result<_> {
            let chunk = chunk?;
            ensure!(
                chunk.len() <= MAX_RESPONSE - received,
                "MCP 响应超过 128 KiB"
            );
            received += chunk.len();
            Ok(chunk)
        });
        let mut events = Box::pin(chunks.eventsource());
        while let Some(event) = events.next().await {
            let event = event.map_err(|error| anyhow::anyhow!("MCP SSE 响应无效：{error}"))?;
            let value: Value =
                serde_json::from_str(&event.data).context("MCP SSE 事件需要是 JSON")?;
            if notification(&value) {
                continue;
            }
            return rpc_result(value, id);
        }
        bail!("MCP SSE 流结束前未收到响应");
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(
            chunk.len() <= MAX_RESPONSE - bytes.len(),
            "MCP 响应超过 128 KiB"
        );
        bytes.extend_from_slice(&chunk);
    }
    rpc_result(
        serde_json::from_slice(&bytes).context("MCP 响应需要是 JSON")?,
        id,
    )
}

fn rpc_result(mut reply: Value, id: u64) -> Result<Value> {
    ensure!(
        reply["jsonrpc"] == "2.0" && reply["id"] == id,
        "MCP 响应标识不匹配"
    );
    if let Some(error) = reply.get("error") {
        return Err(RpcReplyError {
            #[cfg(feature = "desktop")]
            code: error["code"].as_i64(),
            message: error["message"]
                .as_str()
                .unwrap_or("未提供说明")
                .chars()
                .take(256)
                .collect(),
        }
        .into());
    }
    reply
        .as_object_mut()
        .and_then(|reply| reply.remove("result"))
        .context("MCP 响应缺少结果")
}

fn result_text(result: &Value) -> Result<String> {
    let mut body = String::new();
    for item in result["content"].as_array().into_iter().flatten() {
        if item["type"] != "text" {
            continue;
        }
        let Some(text) = item["text"]
            .as_str()
            .map(str::trim)
            .filter(|text| !text.is_empty())
        else {
            continue;
        };
        if !body.is_empty() {
            body.push('\n');
        }
        body.push_str(text);
        ensure!(body.len() <= 48 * 1024, "MCP 工具文本超过 48 KiB");
    }
    if result["isError"].as_bool() == Some(true) {
        bail!(
            "MCP 工具失败：{}",
            if body.is_empty() {
                "未提供说明".to_owned()
            } else {
                body.chars().take(256).collect::<String>()
            }
        );
    }
    if body.is_empty()
        && let Some(structured) = result
            .get("structuredContent")
            .filter(|value| value.is_object())
    {
        body = structured.to_string();
    }
    ensure!(!body.is_empty(), "MCP 响应没有可读文本");
    ensure!(body.len() <= 48 * 1024, "MCP 工具文本超过 48 KiB");
    Ok(body)
}
