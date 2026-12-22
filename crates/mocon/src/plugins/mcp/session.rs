use super::{
    client, host, resolved_endpoint, response_result, result_text, rpc_result, stdio, successful,
    validate_env, validate_tool_name,
};
use anyhow::{Context, Result, ensure};
use model_gateway::Gateway;
use reqwest::{
    Client,
    header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    hash::{Hash, Hasher},
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

const PROTOCOLS: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];
const SESSION_ID: &str = "mcp-session-id";
const PROTOCOL_VERSION: &str = "mcp-protocol-version";

#[derive(Debug)]
pub(crate) struct McpToolRejected;

impl std::fmt::Display for McpToolRejected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MCP 能力调用失败")
    }
}

impl std::error::Error for McpToolRejected {}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct McpServer {
    #[serde(default)]
    endpoint: String,
    endpoint_env: Option<String>,
    api_key_env: Option<String>,
    bearer_token_env: Option<String>,
    tools: Vec<String>,
    stdio: Option<stdio::Config>,
    #[serde(skip)]
    broker: Option<Arc<host::Broker>>,
}

pub struct McpSession {
    transport: Transport,
    next_id: u64,
    tools: BTreeMap<String, Value>,
    prepared_contracts: BTreeMap<String, Value>,
    broker: Option<Arc<host::Broker>>,
    gateway: Option<Gateway>,
}

enum Transport {
    Http(Http),
    Stdio(Option<stdio::Connection>),
}

impl Drop for Transport {
    fn drop(&mut self) {
        if let Self::Stdio(connection) = self
            && let Some(connection) = connection.take()
        {
            connection.close();
        }
    }
}

struct Http {
    client: Client,
    endpoint: String,
    headers: HeaderMap,
}

impl Hash for McpServer {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Preserve the settings fingerprint of existing HTTP checkpoints.
        self.endpoint.hash(state);
        self.endpoint_env.hash(state);
        self.api_key_env.hash(state);
        self.bearer_token_env.hash(state);
        self.tools.hash(state);
        if let Some(stdio) = &self.stdio {
            stdio.hash(state);
        }
        if let Some(broker) = &self.broker {
            broker.hash(state);
        }
    }
}

impl McpServer {
    pub(in crate::plugins) fn parallel_search(
        endpoint: &str,
        bearer_token_env: Option<String>,
    ) -> Result<Self> {
        validate_env(bearer_token_env.as_deref())?;
        Ok(Self {
            endpoint: resolved_endpoint(endpoint, None)?,
            endpoint_env: None,
            api_key_env: None,
            bearer_token_env,
            tools: vec!["web_search".into()],
            stdio: None,
            broker: None,
        })
    }

    pub(in crate::plugins) fn has_search_credentials(&self) -> bool {
        self.bearer_token_env
            .as_ref()
            .is_none_or(|name| std::env::var(name).is_ok_and(|value| !value.trim().is_empty()))
    }

    pub(in crate::plugins) fn drj_search(&self) -> Option<Self> {
        (self.is_stdio()
            && self
                .tools
                .iter()
                .any(|tool| matches!(tool.as_str(), "web_task" | "web_search")))
        .then(|| Self {
            tools: vec!["web_search".into(), "web_read".into()],
            broker: None,
            ..self.clone()
        })
    }

    pub(super) fn set_broker(&mut self, broker: Arc<host::Broker>) {
        if self.stdio.is_some() {
            self.broker = Some(broker);
        }
    }

    pub(crate) fn hash_capability_routes(&self, gateway: &Gateway, hash: &mut impl Hasher) {
        if let Some(broker) = &self.broker {
            broker.hash_routes(gateway, hash);
        }
    }

    pub(in crate::plugins) fn validate(
        mut self,
        root: &Path,
        reserved: Option<&str>,
    ) -> Result<Self> {
        ensure!(
            (1..=8).contains(&self.tools.len()),
            "MCP 服务须选定 1–8 个工具"
        );
        for name in &self.tools {
            validate_tool_name(name, reserved)?;
        }
        ensure!(
            self.tools.iter().collect::<BTreeSet<_>>().len() == self.tools.len(),
            "MCP 工具名称重复"
        );
        if let Some(stdio) = &mut self.stdio {
            ensure!(
                self.endpoint.is_empty()
                    && self.endpoint_env.is_none()
                    && self.api_key_env.is_none()
                    && self.bearer_token_env.is_none(),
                "MCP 服务须选择 HTTP 或 stdio"
            );
            stdio.configure(root)?;
        } else {
            ensure!(
                self.api_key_env.is_none() || self.bearer_token_env.is_none(),
                "MCP 服务只选择一种鉴权方式"
            );
            validate_env(self.api_key_env.as_deref())?;
            validate_env(self.bearer_token_env.as_deref())?;
            self.endpoint = resolved_endpoint(&self.endpoint, self.endpoint_env.as_deref())?;
        }
        Ok(self)
    }

    pub fn location(&self) -> Cow<'_, str> {
        self.stdio
            .as_ref()
            .map_or(Cow::Borrowed(self.endpoint.as_str()), |stdio| {
                stdio.program.to_string_lossy()
            })
    }

    pub fn tools(&self) -> &[String] {
        &self.tools
    }

    pub(crate) fn is_stdio(&self) -> bool {
        self.stdio.is_some()
    }

    pub async fn connect(&self, remaining: Duration) -> Result<McpSession> {
        self.connect_with_gateway(remaining, None).await
    }

    #[cfg(feature = "desktop")]
    pub(in crate::plugins) async fn check_connection(&self) -> Result<()> {
        let mut server = self.clone();
        server.broker = None;
        server.connect(Duration::from_secs(20)).await.map(drop)
    }

    pub(crate) async fn connect_prepared(&self, remaining: Duration) -> Result<McpSession> {
        let mut server = self.clone();
        server.broker = None;
        server.open(remaining, None, true).await
    }

    pub(crate) async fn connect_with_gateway(
        &self,
        remaining: Duration,
        gateway: Option<&Gateway>,
    ) -> Result<McpSession> {
        self.open(remaining, gateway, false).await
    }

    async fn open(
        &self,
        remaining: Duration,
        gateway: Option<&Gateway>,
        collect_contracts: bool,
    ) -> Result<McpSession> {
        ensure!(!remaining.is_zero(), "MCP 请求超时");
        let deadline = Instant::now() + remaining.min(Duration::from_secs(20));
        let timeout = || deadline.saturating_duration_since(Instant::now());
        let transport = match &self.stdio {
            Some(stdio) => Transport::Stdio(Some(stdio.spawn()?)),
            None => Transport::Http(Http::new(self)?),
        };
        let mut session = McpSession {
            transport,
            next_id: 2,
            tools: BTreeMap::new(),
            prepared_contracts: BTreeMap::new(),
            broker: self.broker.clone(),
            gateway: self.broker.as_ref().and(gateway).cloned(),
        };
        let capabilities = if session.broker.is_some() {
            json!({"experimental":{(host::EXTENSION):{"version":1}}})
        } else {
            json!({})
        };
        let reply = session
            .request(
                "initialize",
                Some(1),
                json!({
                    "protocolVersion": PROTOCOLS[0],
                    "capabilities": capabilities,
                    "clientInfo": {"name":"Mocon", "version":env!("CARGO_PKG_VERSION")},
                }),
                timeout(),
            )
            .await
            .context("无法初始化 MCP 会话")?;
        let protocol = PROTOCOLS
            .into_iter()
            .find(|&version| reply["protocolVersion"] == version)
            .context("MCP 服务和 Mocon 的协议版本不匹配")?;
        if let Transport::Http(http) = &mut session.transport {
            http.headers
                .insert(PROTOCOL_VERSION, HeaderValue::from_static(protocol));
        }
        ensure!(
            reply["capabilities"]["tools"].is_object(),
            "MCP 服务未声明工具能力"
        );
        session
            .request("notifications/initialized", None, json!({}), timeout())
            .await?;

        let mut query = json!({});
        let mut cursors = BTreeSet::new();
        for _ in 0..8 {
            let result = session.rpc("tools/list", query, timeout()).await?;
            for tool in result["tools"].as_array().context("MCP 工具目录无效")? {
                let Some(name) = tool["name"]
                    .as_str()
                    .filter(|name| self.tools.iter().any(|allowed| allowed == name))
                else {
                    continue;
                };
                ensure!(
                    tool["inputSchema"].is_object() && tool["inputSchema"]["type"] == "object",
                    "MCP 工具 {name} 的参数定义须为对象"
                );
                let definition = json!({"type":"function","function":{
                    "name": name, "description": tool["description"].as_str().unwrap_or(name),
                    "parameters": tool["inputSchema"]
                }});
                ensure!(
                    session.tools.insert(name.to_owned(), definition).is_none(),
                    "MCP 工具目录重复声明 {name}"
                );
                if collect_contracts {
                    let mut contract = json!({
                        "name": name,
                        "description": tool["description"].as_str().unwrap_or(name),
                        "inputSchema": tool["inputSchema"],
                    });
                    for key in ["outputSchema", "annotations"] {
                        if let Some(value) = tool.get(key) {
                            contract[key] = value.clone();
                        }
                    }
                    session.prepared_contracts.insert(name.to_owned(), contract);
                    ensure!(
                        serde_json::to_vec(&session.prepared_contracts)?.len() <= 64 * 1024,
                        "已选 MCP 工具契约超过 64 KiB"
                    );
                }
            }
            match result.get("nextCursor").filter(|value| !value.is_null()) {
                None => {
                    for name in &self.tools {
                        ensure!(
                            session.tools.contains_key(name),
                            "MCP 服务未提供已选工具 {name}"
                        );
                    }
                    ensure!(
                        serde_json::to_vec(&session.tools)?.len() <= 64 * 1024,
                        "已选 MCP 工具的目录超过 64 KiB"
                    );
                    return Ok(session);
                }
                Some(cursor) => {
                    let cursor = cursor
                        .as_str()
                        .filter(|cursor| (1..=4096).contains(&cursor.len()))
                        .context("MCP 工具目录的分页标识无效")?;
                    ensure!(
                        cursors.insert(cursor.to_owned()),
                        "MCP 工具目录重复返回相同分页标识"
                    );
                    query = json!({"cursor":cursor});
                }
            }
        }
        anyhow::bail!("MCP 工具目录超过 8 页")
    }
}

fn credential(env: &str, prefix: &str) -> Result<HeaderValue> {
    let value = std::env::var(env).with_context(|| format!("MCP 鉴权需要环境变量 {env}"))?;
    ensure!(!value.trim().is_empty(), "MCP 鉴权环境变量 {env} 为空");
    HeaderValue::from_str(&format!("{prefix}{}", value.trim())).context("MCP 鉴权字段含无效字符")
}

impl McpSession {
    pub fn definitions(&self) -> Vec<Value> {
        self.tools.values().cloned().collect()
    }

    pub fn offers(&self, name: &str) -> bool {
        self.tools.contains_key(name)
    }

    pub(crate) fn prepared_contract(&self, name: &str) -> Option<&Value> {
        self.prepared_contracts.get(name)
    }

    pub async fn call(
        &mut self,
        name: &str,
        arguments: &Value,
        remaining: Duration,
    ) -> Result<String> {
        result_text(&self.call_value(name, arguments, remaining).await?)
    }

    pub(crate) async fn call_object(
        &mut self,
        name: &str,
        arguments: &Value,
        remaining: Duration,
    ) -> Result<Value> {
        let mut result = self.call_value(name, arguments, remaining).await?;
        ensure!(result["isError"] != true, McpToolRejected);
        if result["structuredContent"].is_object() {
            return Ok(result["structuredContent"].take());
        }
        Ok(serde_json::from_str(&result_text(&result)?)?)
    }

    pub(crate) async fn call_prepared(
        &mut self,
        name: &str,
        arguments: &Value,
        remaining: Duration,
        text_response: bool,
    ) -> Result<Value> {
        if !text_response {
            return self.call_object(name, arguments, remaining).await;
        }
        let result = self.call_value(name, arguments, remaining).await?;
        ensure!(result["isError"] != true, McpToolRejected);
        let content = result["content"]
            .as_array()
            .filter(|content| !content.is_empty())
            .context("MCP text 返回须包含纯文本内容块")?;
        let mut body = String::new();
        for (index, item) in content.iter().enumerate() {
            let text = item["text"]
                .as_str()
                .filter(|_| item["type"] == "text")
                .context("MCP text 返回须包含纯文本内容块")?;
            if index != 0 {
                body.push('\n');
            }
            body.push_str(text);
            ensure!(body.len() <= 48 * 1024, "MCP 工具文本超过 48 KiB");
        }
        Ok(Value::String(body))
    }

    async fn call_value(
        &mut self,
        name: &str,
        arguments: &Value,
        remaining: Duration,
    ) -> Result<Value> {
        ensure!(self.offers(name), "未注册的 MCP 工具");
        ensure!(arguments.is_object(), "MCP 参数须为 JSON 对象");
        self.rpc(
            "tools/call",
            json!({"name":name,"arguments":arguments}),
            remaining.min(Duration::from_secs(300)),
        )
        .await
    }

    async fn rpc(&mut self, method: &str, params: Value, timeout: Duration) -> Result<Value> {
        let id = self.next_id;
        self.next_id += 1;
        self.request(method, Some(id), params, timeout).await
    }

    async fn request(
        &mut self,
        method: &str,
        id: Option<u64>,
        params: Value,
        timeout: Duration,
    ) -> Result<Value> {
        ensure!(!timeout.is_zero(), "MCP 请求超时");
        let mut body = json!({"jsonrpc":"2.0", "method":method, "params":params});
        if let Some(id) = id {
            body["id"] = json!(id);
        }
        let body = serde_json::to_vec(&body)?;
        ensure!(body.len() <= 64 * 1024, "MCP 请求超过 64 KiB");
        match &mut self.transport {
            Transport::Http(http) => http.post(body, id, timeout).await,
            Transport::Stdio(slot) => {
                // The request owns the child so timeout and cancellation end the
                // session before a delayed reply can be mistaken for a new one.
                let mut connection = slot.take().context("本机 MCP 会话已关闭")?;
                let broker = self
                    .broker
                    .as_deref()
                    .filter(|_| method == "tools/call")
                    .map(|broker| (broker, self.gateway.as_ref()));
                let reply = tokio::time::timeout(timeout, connection.request(body, id, broker))
                    .await
                    .context("本机 MCP 请求超时")??;
                *slot = Some(connection);
                match id {
                    Some(id) => rpc_result(reply, id),
                    None => Ok(reply),
                }
            }
        }
    }
}

impl Http {
    fn new(server: &McpServer) -> Result<Self> {
        let mut headers = HeaderMap::new();
        headers.insert(
            ACCEPT,
            HeaderValue::from_static("application/json, text/event-stream"),
        );
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        if let Some(name) = &server.api_key_env {
            headers.insert("x-api-key", credential(name, "")?);
        }
        if let Some(name) = &server.bearer_token_env {
            headers.insert(AUTHORIZATION, credential(name, "Bearer ")?);
        }
        Ok(Self {
            client: client()?,
            endpoint: server.endpoint.clone(),
            headers,
        })
    }

    async fn post(&mut self, body: Vec<u8>, id: Option<u64>, timeout: Duration) -> Result<Value> {
        let response = self
            .client
            .post(&self.endpoint)
            .headers(self.headers.clone())
            .timeout(timeout)
            .body(body)
            .send()
            .await?;
        successful(&response)?;
        if id == Some(1)
            && let Some(value) = response.headers().get(SESSION_ID)
        {
            let bytes = value.as_bytes();
            ensure!(
                (1..=256).contains(&bytes.len()) && bytes.iter().all(|b| (0x21..=0x7e).contains(b)),
                "MCP 会话标识无效"
            );
            self.headers.insert(SESSION_ID, value.clone());
        }
        match id {
            Some(id) => response_result(response, id).await,
            None => Ok(Value::Null),
        }
    }
}

impl Drop for Http {
    fn drop(&mut self) {
        if self.headers.contains_key(SESSION_ID)
            && let Ok(runtime) = tokio::runtime::Handle::try_current()
        {
            let request = self
                .client
                .delete(&self.endpoint)
                .headers(self.headers.clone())
                .timeout(Duration::from_secs(1));
            // Cleanup must also work when the desktop cancels the task future.
            runtime.spawn(async move {
                let _ = request.send().await;
            });
        }
    }
}
