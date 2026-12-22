//! Live Out-of-Process MCP (`Model Context Protocol`) `stdio` Client Host (`McpStdioHost`).
//!
//! Spawns any external MCP `stdio` server process, completes the official JSON-RPC 2.0
//! `initialize` + `notifications/initialized` + `tools/list` handshake, automatically wraps
//! multi-field MCP tools in [`McpSingleStringBridge`] so 0.8B–4B local models can invoke them
//! via a single natural-language string, and mounts them onto [`Kernel`] as scoped effects.

use crate::McpSingleStringBridge;
use anyhow::{Context, Result, bail, ensure};
use mocon_kernel::{Kernel, PluginManifest, PluginTier};
use mocon_protocol::{JsonRpcRequest, JsonRpcResponse};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    process::Stdio,
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, BufWriter},
    process::{Child, ChildStdin, ChildStdout, Command},
    sync::Mutex,
};

struct McpProcessIo {
    child: Child,
    stdin: BufWriter<ChildStdin>,
    stdout: BufReader<ChildStdout>,
}

/// Active out-of-process MCP `stdio` server session mounted onto `mocon-kernel`.
pub struct McpStdioHost {
    plugin_id: String,
    next_id: AtomicU64,
    timeout: Duration,
    bridges: BTreeMap<String, McpSingleStringBridge>,
    io: Mutex<McpProcessIo>,
}

impl McpStdioHost {
    /// Spawns an external MCP `stdio` server, performs MCP initialization & tool discovery,
    /// wraps discovered tools with [`McpSingleStringBridge`], and mounts onto `kernel`.
    pub async fn spawn_and_mount(
        kernel: &Kernel,
        server_slug: &str,
        program: &str,
        args: &[&str],
        env_whitelist: &[(&str, &str)],
        timeout: Duration,
    ) -> Result<Self> {
        let clean_slug: String = server_slug
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect();
        let plugin_id = format!("mcp-{}", clean_slug.trim_matches('-'));

        let mut cmd = Command::new(program);
        cmd.args(args)
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);

        for key in [
            "PATH",
            "SystemRoot",
            "PATHEXT",
            "HOME",
            "USERPROFILE",
            "TEMP",
            "TMP",
        ] {
            if let Ok(val) = std::env::var(key) {
                cmd.env(key, val);
            }
        }
        for (k, v) in env_whitelist {
            cmd.env(k, v);
        }

        let mut child = cmd
            .spawn()
            .with_context(|| format!("failed to spawn MCP stdio server '{program}'"))?;
        let stdin = BufWriter::new(child.stdin.take().context("missing MCP child stdin")?);
        let stdout = BufReader::new(child.stdout.take().context("missing MCP child stdout")?);

        let mut host = Self {
            plugin_id: plugin_id.clone(),
            next_id: AtomicU64::new(1),
            timeout,
            bridges: BTreeMap::new(),
            io: Mutex::new(McpProcessIo {
                child,
                stdin,
                stdout,
            }),
        };

        // 1. Official MCP `initialize` handshake
        let init_res = host
            .rpc_call(
                "initialize",
                Some(json!({
                    "protocolVersion": "2024-11-05",
                    "capabilities": {},
                    "clientInfo": { "name": "mocon-byoc", "version": "0.1.0" }
                })),
            )
            .await?;
        let server_title = init_res
            .get("serverInfo")
            .and_then(|s| s.get("name"))
            .and_then(Value::as_str)
            .unwrap_or(server_slug)
            .to_owned();
        let server_version = init_res
            .get("serverInfo")
            .and_then(|s| s.get("version"))
            .and_then(Value::as_str)
            .unwrap_or("0.1.0")
            .to_owned();

        // 2. Send `notifications/initialized`
        host.send_notification("notifications/initialized", json!({}))
            .await?;

        // 3. Discover `tools/list` and wrap in `McpSingleStringBridge`
        let tools_res = host.rpc_call("tools/list", Some(json!({}))).await?;
        let raw_tools = tools_res
            .get("tools")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        let mut bridges = BTreeMap::new();
        for t in raw_tools {
            let Some(name) = t.get("name").and_then(Value::as_str) else {
                continue;
            };
            let desc = t
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("External MCP tool");
            let schema = t
                .get("inputSchema")
                .or_else(|| t.get("input_schema"))
                .cloned()
                .unwrap_or_else(|| json!({ "type": "object", "properties": {} }));
            let primary_field = infer_primary_string_field(&schema);
            let bridge = McpSingleStringBridge::wrap(name, desc, primary_field, schema);
            bridges.insert(name.to_owned(), bridge);
        }

        let manifest = PluginManifest {
            id: plugin_id.clone(),
            title: format!("MCP Server · {server_title}"),
            version: server_version,
            tier: PluginTier::JsonRpcDaemon,
            permissions: BTreeSet::from(["proc:mcp-stdio".to_owned()]),
        };

        let bridges_for_mount: Vec<McpSingleStringBridge> = bridges.values().cloned().collect();
        let cap_id = format!("mcp.server.{}", clean_slug.trim_matches('-'));
        let _ = kernel.unmount(&plugin_id);
        kernel.mount_with(manifest, |scope| {
            scope.register_capability(cap_id, 1, BTreeMap::new())?;
            for b in &bridges_for_mount {
                scope.register_tool(
                    b.tool_name.clone(),
                    b.description.clone(),
                    true,
                    b.exposed_single_string_schema(),
                )?;
            }
            scope.register_ui_contribution(
                "console.market",
                format!("MCP Live Host · {server_title}"),
                json!({
                    "tools_bridged": bridges_for_mount.len(),
                    "bridge_mode": "single-string-nl-to-mcp"
                }),
            );
            Ok(())
        })?;

        host.bridges = bridges;
        Ok(host)
    }

    pub fn plugin_id(&self) -> &str {
        &self.plugin_id
    }

    pub fn owns_tool(&self, tool_name: &str) -> bool {
        self.bridges.contains_key(tool_name)
    }

    pub fn bridged_tool_names(&self) -> Vec<String> {
        self.bridges.keys().cloned().collect()
    }

    /// Invokes a bridged MCP tool, automatically expanding a single natural-language string
    /// (`{"text": "..."}`) into typed multi-field MCP arguments when needed.
    pub async fn call_tool(&self, tool_name: &str, args: &Value) -> Result<String> {
        let Some(bridge) = self.bridges.get(tool_name) else {
            bail!("MCP host '{}' does not own tool '{tool_name}'", self.plugin_id);
        };

        let structured_args = if let Some(obj) = args.as_object()
            && obj.len() == 1
            && let Some(raw_nl) = obj.get("text").and_then(Value::as_str)
            && !schema_has_sole_text_property(&bridge.original_schema)
        {
            bridge.parse_natural_call(raw_nl)?
        } else if let Some(raw_nl) = args.as_str() {
            bridge.parse_natural_call(raw_nl)?
        } else {
            args.clone()
        };

        let result = self
            .rpc_call(
                "tools/call",
                Some(json!({
                    "name": tool_name,
                    "arguments": structured_args
                })),
            )
            .await?;

        if let Some(content_arr) = result.get("content").and_then(Value::as_array) {
            let texts: Vec<&str> = content_arr
                .iter()
                .filter_map(|item| item.get("text").and_then(Value::as_str))
                .collect();
            if !texts.is_empty() {
                return Ok(texts.join("\n"));
            }
        }
        Ok(result.to_string())
    }

    pub async fn shutdown_shared(&self, kernel: &Kernel) -> Result<()> {
        let _ = kernel.unmount(&self.plugin_id);
        let mut guard = self.io.lock().await;
        let _ = guard.child.kill().await;
        Ok(())
    }

    async fn send_notification(&self, method: &str, params: Value) -> Result<()> {
        let mut line = serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params
        }))?;
        line.push('\n');
        let mut guard = self.io.lock().await;
        guard.stdin.write_all(line.as_bytes()).await?;
        guard.stdin.flush().await?;
        Ok(())
    }

    async fn rpc_call(&self, method: &str, params: Option<Value>) -> Result<Value> {
        let req_id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let req = JsonRpcRequest::new(Value::from(req_id), method, params);
        let mut line = serde_json::to_string(&req)?;
        line.push('\n');

        tokio::time::timeout(self.timeout, async {
            let mut guard = self.io.lock().await;
            guard.stdin.write_all(line.as_bytes()).await?;
            guard.stdin.flush().await?;

            loop {
                let mut resp_line = String::new();
                let read = guard.stdout.read_line(&mut resp_line).await?;
                ensure!(read > 0, "MCP stdio server closed stdout unexpectedly");
                let trimmed = resp_line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let raw_val: Value = serde_json::from_str(trimmed)
                    .context("malformed JSON line from MCP stdio server")?;
                // Skip asynchronous server notifications that lack `"id"`
                if raw_val.get("id").is_none() {
                    continue;
                }
                let resp: JsonRpcResponse = serde_json::from_value(raw_val)
                    .context("malformed JSON-RPC 2.0 response from MCP stdio server")?;
                if let Some(err) = resp.error {
                    bail!("MCP server error ({}): {}", err.code, err.message);
                }
                return Ok(resp.result.unwrap_or(Value::Null));
            }
        })
        .await
        .with_context(|| format!("MCP stdio call '{method}' timed out"))?
    }
}

fn infer_primary_string_field(schema: &Value) -> String {
    let Some(props) = schema.get("properties").and_then(Value::as_object) else {
        return "query".to_owned();
    };
    for preferred in ["query", "text", "input", "prompt", "keyword", "path"] {
        if props.contains_key(preferred) {
            return preferred.to_owned();
        }
    }
    for (k, v) in props {
        if v.get("type").and_then(Value::as_str) == Some("string") {
            return k.clone();
        }
    }
    props
        .keys()
        .next()
        .cloned()
        .unwrap_or_else(|| "query".to_owned())
}

fn schema_has_sole_text_property(schema: &Value) -> bool {
    schema
        .get("properties")
        .and_then(Value::as_object)
        .is_some_and(|p| p.len() == 1 && p.contains_key("text"))
}
