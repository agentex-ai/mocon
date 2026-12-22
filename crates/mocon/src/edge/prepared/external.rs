use super::super::{ApiError, ApiResult, Client, Reply, devices, dispatch, ok};
use crate::plugins::{McpServer, McpSession, McpToolRejected, Workflow};
use anyhow::Context;
use axum::{
    Extension,
    extract::{Path, State},
    http::StatusCode,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, btree_map::Entry},
    io::ErrorKind,
    time::{Duration, Instant},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bindings {
    version: u8,
    bindings: BTreeMap<String, Binding>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    workflow: String,
    tool: String,
    read_only: Option<bool>,
    allow_idempotent_write: Option<bool>,
}

pub(super) fn valid_id(value: &str) -> bool {
    value.len() <= 80
        && value
            .strip_prefix("mcp.")
            .is_some_and(|name| !name.is_empty() && name.split('.').all(super::valid_id))
}

pub(super) struct Calls {
    bindings: BTreeMap<String, (Binding, McpServer)>,
    sessions: BTreeMap<String, McpSession>,
    deadline: Option<Instant>,
}

impl Calls {
    pub(super) fn all_read_only(&self) -> bool {
        self.bindings
            .values()
            .all(|(binding, _)| binding.read_only == Some(true))
    }

    pub(super) fn reset(&mut self) {
        self.sessions.clear();
        self.deadline = None;
    }

    pub(super) fn load(
        root: &std::path::Path,
        workflows: &[Workflow],
        ids: &[&str],
    ) -> ApiResult<Self> {
        let mut bindings = BTreeMap::new();
        if !ids.is_empty() {
            let bytes = super::read_package(&root.join("prepared-mcp.toml")).map_err(|error| {
                if error
                    .downcast_ref::<std::io::Error>()
                    .is_some_and(|io| io.kind() == ErrorKind::NotFound)
                {
                    ApiError::bad("本机尚未配置 prepared-mcp.toml")
                } else {
                    error.into()
                }
            })?;
            let text = std::str::from_utf8(&bytes).context("MCP 能力配置须为 UTF-8")?;
            let mut settings: Bindings =
                toml::from_str(text).context("无法读取预制 MCP 能力绑定")?;
            if settings.version != 1 {
                return Err(ApiError::bad("不支持的预制 MCP 能力配置版本"));
            }
            for id in ids {
                if bindings.contains_key(*id) {
                    continue;
                }
                let binding = settings
                    .bindings
                    .remove(*id)
                    .filter(|item| {
                        matches!(
                            (item.read_only, item.allow_idempotent_write),
                            (Some(true), None) | (None, Some(true))
                        )
                    })
                    .ok_or_else(|| ApiError::bad(format!("本机尚未授权 MCP 能力 {id}")))?;
                let server = workflows
                    .iter()
                    .find(|workflow| workflow.id == binding.workflow)
                    .and_then(|workflow| workflow.mcp_server.as_ref())
                    .filter(|server| server.tools().contains(&binding.tool))
                    .ok_or_else(|| {
                        ApiError::bad(format!("能力 {id} 须指向已安装工作流允许的 MCP 工具"))
                    })?
                    .clone();
                if binding.allow_idempotent_write == Some(true) && !server.is_stdio() {
                    return Err(ApiError::bad("预制写入仅支持本机 stdio MCP"));
                }
                bindings.insert((*id).to_owned(), (binding, server));
            }
        }
        Ok(Self {
            bindings,
            sessions: BTreeMap::new(),
            deadline: None,
        })
    }

    fn remaining(&self) -> Duration {
        self.deadline
            .unwrap_or_else(Instant::now)
            .saturating_duration_since(Instant::now())
    }

    pub(super) async fn inspect(
        &mut self,
        id: &str,
        expected_write: Option<bool>,
    ) -> ApiResult<(String, &Value)> {
        let (binding, server) = self
            .bindings
            .get(id)
            .ok_or_else(|| ApiError::bad("未绑定的 MCP 能力"))?;
        let write = binding.allow_idempotent_write == Some(true);
        if expected_write.is_some_and(|expected| expected != write) {
            return Err(ApiError::bad("流程声明的写入步骤与本机授权不一致"));
        }
        self.deadline
            .get_or_insert_with(|| Instant::now() + Duration::from_secs(20));
        let remaining = self.remaining();
        let session = match self.sessions.entry(binding.workflow.clone()) {
            Entry::Occupied(slot) => slot.into_mut(),
            Entry::Vacant(slot) => slot.insert(
                server
                    .connect_prepared(remaining)
                    .await
                    .context("无法建立预制 MCP 会话")?,
            ),
        };
        let descriptor = session
            .prepared_contract(&binding.tool)
            .ok_or_else(|| ApiError::bad("MCP 工具契约缺失"))?;
        let hints = &descriptor["annotations"];
        if descriptor
            .get("annotations")
            .is_some_and(|value| !value.is_object())
        {
            return Err(ApiError::bad("MCP 工具注解须为对象"));
        }
        if write {
            if hints["readOnlyHint"] != false
                || hints["idempotentHint"] != true
                || hints["destructiveHint"] != false
                || hints["openWorldHint"] != false
            {
                return Err(ApiError::bad("写入工具须声明本地、非破坏性且幂等"));
            }
        } else if hints["readOnlyHint"] == false || hints["destructiveHint"] == true {
            return Err(ApiError::bad("MCP 工具声明与本机只读绑定冲突"));
        }
        let digest = format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(descriptor).context("无法序列化 MCP 工具契约")?)
        );
        Ok((digest, descriptor))
    }

    pub(super) async fn invoke(
        &mut self,
        id: &str,
        arguments: Map<String, Value>,
        text_response: bool,
        continue_on_error: bool,
    ) -> ApiResult<Value> {
        let (binding, _) = self
            .bindings
            .get(id)
            .ok_or_else(|| ApiError::bad("未绑定的 MCP 能力"))?;
        let remaining = self.remaining();
        let session = self
            .sessions
            .get_mut(&binding.workflow)
            .ok_or_else(|| ApiError::bad("MCP 契约尚未检查"))?;
        let schema = &session
            .prepared_contract(&binding.tool)
            .ok_or_else(|| ApiError::bad("MCP 工具契约缺失"))?["inputSchema"];
        let properties = schema["properties"].as_object();
        let required = schema["required"].as_array();
        if !arguments
            .keys()
            .all(|name| properties.is_some_and(|properties| properties.contains_key(name)))
            || required.is_some_and(|items| {
                !items.iter().all(|item| {
                    item.as_str()
                        .is_some_and(|name| arguments.contains_key(name))
                })
            })
        {
            return Err(ApiError::bad("预制参数与 MCP 工具字段契约不符"));
        }
        match session
            .call_prepared(
                &binding.tool,
                &Value::Object(arguments),
                remaining,
                text_response,
            )
            .await
        {
            Ok(value) if continue_on_error => Ok(json!({"ok":true,"value":value})),
            Err(error) if continue_on_error && error.is::<McpToolRejected>() => {
                Ok(json!({"ok":false,"error":"tool_rejected"}))
            }
            result => result.context("预制 MCP 工具执行失败").map_err(Into::into),
        }
    }
}

pub(super) async fn contract(
    State(client): State<Client>,
    device: Option<Extension<devices::Session>>,
    Path(id): Path<String>,
) -> Reply {
    if device.is_some() {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "须由管理员检查外部 MCP 工具契约",
        ));
    }
    if !valid_id(&id) {
        return Err(ApiError::bad("无效的 MCP 能力 ID"));
    }
    let lookup = id.clone();
    let mut calls = dispatch(client, move |host| {
        Calls::load(&host.root, &host.workflows, &[&lookup])
    })
    .await?;
    let (schema_sha256, tool) = calls.inspect(&id, None).await?;
    ok(json!({"capability": id, "schema_sha256": schema_sha256, "tool": tool}))
}
