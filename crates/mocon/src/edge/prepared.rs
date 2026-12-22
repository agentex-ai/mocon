use super::{ApiError, ApiResult, Client, Reply, devices, dispatch, library, ok, source};
use crate::plugins::Workflow;
use anyhow::{Context, Result, ensure};
use axum::{
    Extension, Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post, put},
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{ErrorKind, Read, Write},
    path::PathBuf,
    sync::Arc,
};

#[path = "prepared/command.rs"]
mod command;
#[path = "prepared/external.rs"]
mod external;

pub(crate) const MAX_PACKAGE: usize = 64 * 1024;
const SHA_HEADER: &str = "x-mocon-package-sha256";
const MAX_VALUE: usize = 120 * 1024;

pub(super) fn routes() -> Router<Client> {
    Router::new()
        .route("/v1/prepared", get(list))
        .route("/v1/prepared/mcp/{id}/contract", get(external::contract))
        .route(
            "/v1/prepared/{id}/{version}",
            put(install).layer(DefaultBodyLimit::max(MAX_PACKAGE)),
        )
        .route(
            "/v1/prepared/{id}/{version}/run",
            post(run).layer(DefaultBodyLimit::max(MAX_PACKAGE)),
        )
        .route(
            "/v1/prepared/{id}/{version}/command",
            post(run_command).layer(DefaultBodyLimit::max(16 * 1024)),
        )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Package {
    format: u8,
    pub id: String,
    pub version: String,
    pub title: String,
    pub description: String,
    pub inputs: BTreeMap<String, Input>,
    #[serde(default)]
    pub commands: Vec<String>,
    pub write_step: Option<String>,
    steps: Vec<Step>,
    result: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SkillIndex {
    format: u8,
    verification: Option<String>,
    packages: Vec<SkillEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SkillEntry {
    id: String,
    version: String,
    path: String,
    sha256: String,
    clock_input: Option<String>,
    request_input: Option<String>,
    #[serde(rename = "description")]
    _description: Option<String>,
}

pub(crate) struct SkillOperation {
    pub package: Package,
    pub sha256: String,
    pub clock_input: Option<String>,
    pub request_input: Option<String>,
}

pub(crate) fn skill_operations(
    index: &[u8],
    mut read: impl FnMut(&str) -> Result<Vec<u8>>,
) -> Result<Vec<Arc<SkillOperation>>> {
    let Unique(index) = serde_json::from_slice(index)?;
    let index: SkillIndex = serde_json::from_value(index)?;
    ensure!(
        index.format == 1
            && matches!(
                index.verification.as_deref(),
                None | Some("generated-probes")
            )
            && (1..=32).contains(&index.packages.len()),
        "无效的 Skill 预制操作索引"
    );
    let mut names = BTreeSet::new();
    let single = index.packages.len() == 1;
    let mut operations = Vec::with_capacity(index.packages.len());
    for entry in index.packages {
        ensure!(
            valid_id(&entry.id)
                && valid_version(&entry.version)
                && valid_sha(&entry.sha256)
                && names.insert(entry.id.replace('-', "_"))
                && entry.path == format!("packages/{}-{}.json", entry.id, entry.version),
            "无效或重复的 Skill 预制操作"
        );
        let bytes = read(&entry.path)?;
        let digest = format!("{:x}", Sha256::digest(&bytes));
        ensure!(
            digest.eq_ignore_ascii_case(&entry.sha256),
            "Skill 预制操作的 SHA-256 不符"
        );
        let package = Package::decode(&bytes, Some((&entry.id, &entry.version)))?;
        ensure!(
            package.write_step.is_none()
                && package
                    .steps
                    .iter()
                    .all(|step| external::valid_id(&step.tool)),
            "导入的 Skill 仅可使用本机已授权的只读 MCP 能力"
        );
        ensure!(
            entry
                .clock_input
                .as_ref()
                .is_none_or(
                    |name| package.inputs.get(name).is_some_and(|input| matches!(
                        input.kind,
                        Kind::String
                    ) && input
                        .value(&json!("23:55")))
                ),
            "Skill 的 clock_input 须指向可接收 HH:MM 的输入字段"
        );
        ensure!(
            entry.request_input.as_ref().is_none_or(|name| single
                && entry.clock_input.is_none()
                && package.inputs.len() == 1
                && package
                    .inputs
                    .get(name)
                    .is_some_and(
                        |input| matches!(input.kind, Kind::String) && input.max_length.is_some()
                    )),
            "Skill 的 request_input 须是唯一操作中唯一的有界文本输入"
        );
        operations.push(Arc::new(SkillOperation {
            package,
            sha256: digest,
            clock_input: entry.clock_input,
            request_input: entry.request_input,
        }));
    }
    Ok(operations)
}

impl SkillOperation {
    pub(crate) fn name(&self) -> String {
        format!("skill_{}", self.package.id.replace('-', "_"))
    }

    pub(crate) fn required_bindings(&self) -> impl Iterator<Item = &str> {
        self.package.steps.iter().map(|step| step.tool.as_str())
    }

    pub(crate) fn bind(
        &self,
        root: &std::path::Path,
        workflows: &[Workflow],
        clock: Option<&str>,
        prompt: &str,
    ) -> Result<BoundSkillOperation<'_>> {
        let original = self
            .request_input
            .as_ref()
            .map(|name| {
                ensure!(
                    self.package.inputs[name].value(&json!(prompt)),
                    "本轮原话超出 Skill 的单行文本输入限制"
                );
                Ok::<_, anyhow::Error>(prompt.to_owned())
            })
            .transpose()?;
        let calls = self
            .package
            .external_calls(root, workflows, false)
            .map_err(|error| anyhow::anyhow!(error.message))?;
        ensure!(calls.all_read_only(), "Skill 预制操作要求本机只读绑定");
        Ok(BoundSkillOperation {
            operation: self,
            calls,
            original,
            clock: self
                .clock_input
                .as_ref()
                .zip(clock)
                .map(|(name, value)| (name.clone(), value.to_owned())),
        })
    }
}

pub(crate) struct BoundSkillOperation<'a> {
    pub operation: &'a SkillOperation,
    calls: external::Calls,
    clock: Option<(String, String)>,
    original: Option<String>,
}

const DIRECT_REPLY: &str = "direct_reply";

impl BoundSkillOperation<'_> {
    fn supports_direct_reply(&self) -> bool {
        self.original.is_none() && !self.operation.package.inputs.contains_key(DIRECT_REPLY)
    }

    pub(crate) fn tool(&self) -> Result<Value> {
        let package = &self.operation.package;
        let mut properties = serde_json::to_value(&package.inputs)?;
        let fields = properties
            .as_object_mut()
            .context("预制操作输入定义须为对象")?;
        let mut description = package.description.clone();
        if let Some(name) = &self.operation.request_input {
            fields.remove(name);
            description.push_str(" 宿主传入本轮用户原话。");
        }
        if let Some((name, value)) = &self.clock {
            fields.remove(name);
            description.push_str(&format!(" 本轮时刻由宿主从原请求读取为 {value}。"));
        }
        let required: Vec<String> = fields.keys().cloned().collect();
        if self.supports_direct_reply() {
            fields.insert(
                DIRECT_REPLY.into(),
                json!({"type":"boolean",
                "description":"该操作的实际结果足以回答整个请求时传 true，由宿主直接显示结果。"}),
            );
        }
        let required: Vec<_> = required.iter().map(String::as_str).collect();
        Ok(crate::run::function(
            &self.operation.name(),
            &description,
            properties,
            &required,
        ))
    }

    pub(crate) fn wants_direct_reply(&self, arguments: &str) -> bool {
        serde_json::from_str::<Value>(arguments).is_ok_and(|value| {
            if self.original.is_some() {
                value
                    .as_object()
                    .is_some_and(|arguments| arguments.is_empty())
            } else {
                self.supports_direct_reply() && value[DIRECT_REPLY] == true
            }
        })
    }

    pub(crate) async fn run(&mut self, arguments: &str) -> Result<Value> {
        self.calls.reset();
        let Unique(raw) = serde_json::from_str(arguments)?;
        let Value::Object(mut inputs) = raw else {
            anyhow::bail!("预制操作输入须为对象");
        };
        if let (Some(name), Some(prompt)) = (&self.operation.request_input, &self.original) {
            ensure!(inputs.is_empty(), "宿主已带入本轮原话");
            inputs.insert(name.clone(), json!(prompt));
        }
        if self.supports_direct_reply()
            && let Some(value) = inputs.remove(DIRECT_REPLY)
        {
            ensure!(value.is_boolean(), "direct_reply 须为布尔值");
        }
        if let Some((name, value)) = &self.clock {
            inputs.insert(name.clone(), json!(value));
        }
        execute(
            &self.operation.package,
            &inputs,
            &mut Target::Skill,
            &mut self.calls,
        )
        .await
        .map_err(|error| anyhow::anyhow!(error.message))
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Input {
    #[serde(rename = "type")]
    pub kind: Kind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_length: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minimum: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maximum: Option<i64>,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Kind {
    String,
    Integer,
    Boolean,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    id: String,
    tool: String,
    schema_sha256: Option<String>,
    response: Option<ResponseFormat>,
    arguments: Map<String, Value>,
    when: Option<Condition>,
    on_error: Option<OnError>,
    #[serde(default)]
    each: Map<String, Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Condition {
    Equals([Value; 2]),
    Present(Value),
}

impl Condition {
    fn validate(&self, inputs: &BTreeMap<String, Input>, previous: &BTreeSet<&str>) -> Result<()> {
        match self {
            Self::Equals(values) => {
                for value in values {
                    ensure!(
                        condition_scalar(value)
                            || value.get("$input").is_some()
                            || value.get("$step").is_some(),
                        "相等条件只接受常量或输入、前序结果引用"
                    );
                    check_binding(value, inputs, previous, false, 0)?;
                }
            }
            Self::Present(reference) => {
                ensure!(reference.get("$step").is_some(), "有值条件需要引用前序步骤");
                check_binding(reference, inputs, previous, false, 0)?;
            }
        }
        Ok(())
    }

    fn matches(&self, inputs: &Map<String, Value>, outputs: &Map<String, Value>) -> Result<bool> {
        match self {
            Self::Equals([left, right]) => {
                let left = resolve(left, inputs, outputs, &Value::Null)?;
                let right = resolve(right, inputs, outputs, &Value::Null)?;
                ensure!(
                    condition_scalar(&left) && condition_scalar(&right),
                    "相等条件只比较字符串、整数、布尔值或 null"
                );
                Ok(left == right)
            }
            Self::Present(reference) => {
                Ok(step_value(&reference["$step"], outputs)?.is_some_and(|value| !value.is_null()))
            }
        }
    }
}

fn condition_scalar(value: &Value) -> bool {
    matches!(value, Value::Null | Value::Bool(_) | Value::String(_))
        || value.is_i64()
        || value.is_u64()
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum ResponseFormat {
    Text,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum OnError {
    Continue,
}

impl Step {
    fn validate_tool(&self) -> Result<()> {
        let fields: &[&str] = match self.tool.as_str() {
            "mocon.library.search" => &["keyword", "limit"],
            "mocon.library.source" => &["citation"],
            id if external::valid_id(id) => {
                ensure!(
                    self.schema_sha256.as_deref().is_some_and(valid_sha),
                    "外部 MCP 步骤需要固定工具契约摘要"
                );
                ensure!(
                    self.arguments.keys().all(|field| {
                        field
                            .as_bytes()
                            .first()
                            .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
                            && field.len() <= 80
                            && field
                                .bytes()
                                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
                    }),
                    "MCP 参数字段名无效"
                );
                return Ok(());
            }
            _ => anyhow::bail!("预制包使用了不支持的能力 ID"),
        };
        ensure!(
            self.schema_sha256.is_none() && self.response.is_none(),
            "内置能力使用 Mocon 自带的契约"
        );
        ensure!(self.on_error.is_none(), "失败后继续只适用于只读 MCP 步骤");
        ensure!(
            self.arguments.len() == fields.len()
                && fields.iter().all(|name| self.arguments.contains_key(*name)),
            "工具参数字段与本机能力不符"
        );
        Ok(())
    }
}

fn valid_sha(sha: &str) -> bool {
    sha.len() == 64 && sha.bytes().all(|byte| byte.is_ascii_hexdigit())
}
fn valid_id(id: &str) -> bool {
    id.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && id.len() <= 48
        && id
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'-' | b'_'))
}

fn valid_version(version: &str) -> bool {
    version.len() <= 64
        && version.split('.').count() == 3
        && version
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
}

impl Input {
    fn validate(&self) -> Result<()> {
        let bounds = self.minimum.is_some() || self.maximum.is_some();
        let valid = match self.kind {
            Kind::String => !bounds && (1..=2000).contains(&self.max_length.unwrap_or(120)),
            Kind::Integer => {
                self.max_length.is_none()
                    && self.minimum.unwrap_or(i64::MIN) <= self.maximum.unwrap_or(i64::MAX)
            }
            Kind::Boolean => !bounds && self.max_length.is_none(),
        };
        ensure!(valid, "无效的输入限制");
        Ok(())
    }

    pub(crate) fn value(&self, value: &Value) -> bool {
        match self.kind {
            Kind::String => value.as_str().is_some_and(|value| {
                value == value.trim()
                    && (1..=self.max_length.unwrap_or(120)).contains(&value.chars().count())
                    && value
                        .chars()
                        .all(|ch| !ch.is_control() && (ch == ' ' || !ch.is_whitespace()))
            }),
            Kind::Integer => value.as_i64().is_some_and(|value| {
                (self.minimum.unwrap_or(i64::MIN)..=self.maximum.unwrap_or(i64::MAX))
                    .contains(&value)
            }),
            Kind::Boolean => value.is_boolean(),
        }
    }
}

impl Package {
    fn decode(body: &[u8], expected: Option<(&str, &str)>) -> Result<Self> {
        let Unique(raw) = serde_json::from_slice(body)?;
        if let Some(inputs) = raw["inputs"].as_object() {
            for input in inputs.values().filter_map(Value::as_object) {
                ensure!(!input.values().any(Value::is_null), "输入定义不接受 null");
            }
        }
        if let Some(steps) = raw["steps"].as_array() {
            for step in steps {
                ensure!(
                    step.get("schema_sha256") != Some(&Value::Null),
                    "工具契约摘要需要文本"
                );
                ensure!(
                    step.get("response") != Some(&Value::Null),
                    "调用返回格式须为文本"
                );
                ensure!(step.get("when") != Some(&Value::Null), "步骤条件须为对象");
                ensure!(
                    step.get("on_error") != Some(&Value::Null),
                    "步骤失败处理须为文本"
                );
                if let Some(each) = step.get("each") {
                    ensure!(
                        each.as_object().is_some_and(|each| !each.is_empty()),
                        "逐项执行需要前序列表"
                    );
                }
            }
        }
        let raw_commands = raw.get("commands").is_some();
        ensure!(
            raw.get("write_step") != Some(&Value::Null),
            "写入步骤 ID 须为文本"
        );
        let package: Self = serde_json::from_value(raw)?;
        ensure!(
            package.format == 1
                && expected
                    .is_none_or(|(id, version)| package.id == id && package.version == version)
                && valid_id(&package.id)
                && valid_version(&package.version),
            "预制包格式、ID 或版本与请求不符"
        );
        for text in [&package.title, &package.description] {
            ensure!(
                (1..=240).contains(&text.trim().chars().count()),
                "无效的预制包说明"
            );
        }
        ensure!(
            package.inputs.len() <= 8 && (1..=8).contains(&package.steps.len()),
            "预制包字段或步骤过多"
        );
        if let Some(id) = &package.write_step {
            ensure!(
                package.steps.last().is_some_and(|step| {
                    step.id == *id
                        && external::valid_id(&step.tool)
                        && step.each.is_empty()
                        && step.on_error.is_none()
                }),
                "写入步骤须为最后一项独立的 MCP 调用，其失败须结束流程"
            );
        }
        for (id, input) in &package.inputs {
            ensure!(valid_id(id), "输入字段名无效");
            input.validate()?;
        }
        if raw_commands {
            command::validate(&package)?;
        }
        let mut previous = BTreeSet::new();
        for step in &package.steps {
            ensure!(
                valid_id(&step.id) && !previous.contains(step.id.as_str()),
                "步骤 ID 无效或重复"
            );
            step.validate_tool()?;
            if let Some(condition) = &step.when {
                condition.validate(&package.inputs, &previous)?;
            }
            let each = !step.each.is_empty();
            if each {
                ensure!(
                    step.each.len() == 1 && step.each.contains_key("$step"),
                    "逐项执行需要前序列表"
                );
                check_binding(
                    &Value::Object(step.each.clone()),
                    &package.inputs,
                    &previous,
                    false,
                    0,
                )?;
            }
            for value in step.arguments.values() {
                check_binding(value, &package.inputs, &previous, each, 0)?;
            }
            previous.insert(step.id.as_str());
        }
        check_binding(&package.result, &package.inputs, &previous, false, 0)?;
        Ok(package)
    }

    fn descriptor(&self, sha256: &str) -> Value {
        let mut descriptor = json!({
            "format": self.format, "id": self.id, "version": self.version,
            "title": self.title, "description": self.description, "sha256": sha256,
            "inputs": self.inputs, "tools": self.steps.iter().map(|step| &step.tool).collect::<BTreeSet<_>>()
        });
        if !self.commands.is_empty() {
            descriptor["commands"] = json!(self.commands);
        }
        if let Some(id) = &self.write_step {
            descriptor["write_step"] = json!(id);
        }
        descriptor
    }

    fn external_calls(
        &self,
        root: &std::path::Path,
        workflows: &[Workflow],
        paired: bool,
    ) -> ApiResult<external::Calls> {
        let ids: Vec<_> = self
            .steps
            .iter()
            .filter(|step| step.schema_sha256.is_some())
            .map(|step| step.tool.as_str())
            .collect();
        if paired && !ids.is_empty() {
            return Err(ApiError::new(
                StatusCode::FORBIDDEN,
                "外部 MCP 预制包须由本机管理员运行",
            ));
        }
        external::Calls::load(root, workflows, &ids)
    }
}

// Reject shadowed fields so the portable and native runners read the same bytes.
struct Unique(Value);

impl<'de> Deserialize<'de> for Unique {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        use serde::de::{Error, MapAccess, SeqAccess, Visitor};

        struct Json;

        impl<'de> Visitor<'de> for Json {
            type Value = Unique;

            fn expecting(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                output.write_str("预制包 JSON")
            }
            fn visit_unit<E: Error>(self) -> std::result::Result<Unique, E> {
                Ok(Unique(Value::Null))
            }
            fn visit_bool<E: Error>(self, v: bool) -> std::result::Result<Unique, E> {
                Ok(Unique(json!(v)))
            }
            fn visit_i64<E: Error>(self, v: i64) -> std::result::Result<Unique, E> {
                Ok(Unique(json!(v)))
            }
            fn visit_u64<E: Error>(self, v: u64) -> std::result::Result<Unique, E> {
                Ok(Unique(json!(v)))
            }
            fn visit_str<E: Error>(self, v: &str) -> std::result::Result<Unique, E> {
                Ok(Unique(json!(v)))
            }

            fn visit_seq<A: SeqAccess<'de>>(
                self,
                mut entries: A,
            ) -> std::result::Result<Unique, A::Error> {
                let mut values = Vec::new();
                while let Some(Unique(value)) = entries.next_element()? {
                    values.push(value);
                }
                Ok(Unique(Value::Array(values)))
            }

            fn visit_map<A: MapAccess<'de>>(
                self,
                mut entries: A,
            ) -> std::result::Result<Unique, A::Error> {
                let mut values = Map::new();
                while let Some((key, Unique(value))) = entries.next_entry()? {
                    if values.insert(key, value).is_some() {
                        return Err(A::Error::custom("JSON 内有重复字段"));
                    }
                }
                Ok(Unique(Value::Object(values)))
            }
        }

        deserializer.deserialize_any(Json)
    }
}

fn check_binding(
    value: &Value,
    inputs: &BTreeMap<String, Input>,
    previous: &BTreeSet<&str>,
    item: bool,
    depth: usize,
) -> Result<()> {
    ensure!(depth < 12, "参数嵌套超过 12 层");
    match value {
        Value::Object(fields) if fields.keys().any(|name| name.starts_with('$')) => {
            ensure!(fields.len() == 1, "引用对象只能包含一种引用");
            let (kind, path) = fields.iter().next().context("引用为空")?;
            if kind == "$input" {
                ensure!(
                    path.as_str().is_some_and(|name| inputs.contains_key(name)),
                    "引用了未声明的输入"
                );
                return Ok(());
            }
            let parts = path.as_array().context("引用路径须为数组")?;
            if kind == "$coalesce" {
                ensure!(
                    (2..=8).contains(&parts.len()),
                    "$coalesce 需要 2–8 个前序引用"
                );
                for choice in parts {
                    ensure!(
                        choice.get("$step").is_some(),
                        "$coalesce 只接受前序步骤引用"
                    );
                    check_binding(choice, inputs, previous, item, depth + 1)?;
                }
                return Ok(());
            }
            match kind.as_str() {
                "$step" => ensure!(
                    parts
                        .first()
                        .and_then(Value::as_str)
                        .is_some_and(|name| previous.contains(name)),
                    "只能读取已定义的前序步骤"
                ),
                "$item" => ensure!(item, "只能在逐项执行时引用当前项"),
                _ => anyhow::bail!("未知的引用类型"),
            }
            ensure!(
                parts
                    .iter()
                    .all(|part| part.is_string() || part.as_u64().is_some()),
                "引用路径无效"
            );
        }
        Value::Array(values) => {
            for value in values {
                check_binding(value, inputs, previous, item, depth + 1)?;
            }
        }
        Value::Object(fields) => {
            for value in fields.values() {
                check_binding(value, inputs, previous, item, depth + 1)?;
            }
        }
        Value::Number(number) => ensure!(number.is_i64() || number.is_u64(), "数字常量须为整数"),
        _ => {}
    }
    Ok(())
}

fn resolve(
    value: &Value,
    inputs: &Map<String, Value>,
    outputs: &Map<String, Value>,
    item: &Value,
) -> Result<Value> {
    bind(value, inputs, outputs, item, &mut ValueBudget(MAX_VALUE))
}

struct ValueBudget(usize);

impl Write for ValueBudget {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0 = self.0.checked_sub(bytes.len()).ok_or_else(|| {
            std::io::Error::new(ErrorKind::InvalidData, "预制流程绑定结果超出 120 KiB")
        })?;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn bounded_copy(value: &Value, budget: &mut ValueBudget) -> Result<Value> {
    // ponytail: measure each resolved binding before cloning, so repeated references stay bounded.
    serde_json::to_writer(budget, value)?;
    Ok(value.clone())
}

fn path_value<'a>(mut current: &'a Value, path: &[Value]) -> Option<&'a Value> {
    for part in path {
        current = if let Some(key) = part.as_str() {
            current.get(key)?
        } else {
            let index = usize::try_from(part.as_u64()?).ok()?;
            current.get(index)?
        };
    }
    Some(current)
}

fn step_value<'a>(reference: &Value, outputs: &'a Map<String, Value>) -> Result<Option<&'a Value>> {
    let path = reference.as_array().context("无效的前序引用")?;
    let (id, rest) = path.split_first().context("前序引用缺少步骤 ID")?;
    let value = outputs
        .get(id.as_str().context("前序 ID 无效")?)
        .context("前序步骤尚无结果")?;
    Ok(path_value(value, rest))
}

fn bind(
    value: &Value,
    inputs: &Map<String, Value>,
    outputs: &Map<String, Value>,
    item: &Value,
    budget: &mut ValueBudget,
) -> Result<Value> {
    let Value::Object(fields) = value else {
        return if let Value::Array(values) = value {
            budget.write_all(b"[]")?;
            Ok(Value::Array(
                values
                    .iter()
                    .map(|value| {
                        budget.write_all(b",")?;
                        bind(value, inputs, outputs, item, budget)
                    })
                    .collect::<Result<_>>()?,
            ))
        } else {
            bounded_copy(value, budget)
        };
    };
    if let Some(input) = fields.get("$input") {
        return bounded_copy(&inputs[input.as_str().context("无效的输入引用")?], budget);
    }
    if let Some(choices) = fields.get("$coalesce") {
        // ponytail: select from existing step results. Branching still happens in `when`.
        for choice in choices.as_array().context("无效的 $coalesce 引用")? {
            if let Some(value) =
                step_value(&choice["$step"], outputs)?.filter(|value| !value.is_null())
            {
                return bounded_copy(value, budget);
            }
        }
        return bounded_copy(&Value::Null, budget);
    }
    let value = if let Some(step) = fields.get("$step") {
        step_value(step, outputs)?
    } else if let Some(path) = fields.get("$item") {
        path_value(item, path.as_array().context("无效的逐项引用")?)
    } else {
        return Ok(Value::Object(bind_fields(
            fields, inputs, outputs, item, budget,
        )?));
    };
    bounded_copy(value.context("工具结果缺少预制流程所需字段")?, budget)
}

fn resolve_fields(
    fields: &Map<String, Value>,
    inputs: &Map<String, Value>,
    outputs: &Map<String, Value>,
    item: &Value,
) -> Result<Map<String, Value>> {
    bind_fields(fields, inputs, outputs, item, &mut ValueBudget(MAX_VALUE))
}

fn bind_fields(
    fields: &Map<String, Value>,
    inputs: &Map<String, Value>,
    outputs: &Map<String, Value>,
    item: &Value,
    budget: &mut ValueBudget,
) -> Result<Map<String, Value>> {
    budget.write_all(b"{}")?;
    fields
        .iter()
        .map(|(key, value)| {
            serde_json::to_writer(&mut *budget, key)?;
            budget.write_all(b":,")?;
            Ok((key.clone(), bind(value, inputs, outputs, item, budget)?))
        })
        .collect()
}

fn verified_sha(header: &HeaderMap) -> ApiResult<String> {
    header
        .get(SHA_HEADER)
        .and_then(|value| value.to_str().ok())
        .filter(|sha| valid_sha(sha))
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| ApiError::bad("请用 X-Mocon-Package-Sha256 固定预制包摘要"))
}

fn package_file(root: &std::path::Path, id: &str, version: &str) -> ApiResult<PathBuf> {
    if !valid_id(id) || !valid_version(version) {
        return Err(ApiError::bad("无效的预制包 ID 或版本"));
    }
    Ok(package_dir(root)?.join(format!("{id}-{version}.json")))
}

fn package_dir(root: &std::path::Path) -> ApiResult<PathBuf> {
    let dir = root.join("prepared");
    match dir.symlink_metadata() {
        Ok(meta) if !meta.is_dir() => Err(ApiError::bad("预制包目录须为普通目录")),
        Ok(_) => Ok(dir),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(dir),
        Err(error) => Err(anyhow::Error::from(error).into()),
    }
}

fn read_package(path: &std::path::Path) -> Result<Vec<u8>> {
    ensure!(path.symlink_metadata()?.is_file(), "预制包须为普通文件");
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(MAX_PACKAGE as u64 + 1)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= MAX_PACKAGE, "预制包超过 64 KiB");
    Ok(bytes)
}

pub(crate) struct Installed {
    pub package: Package,
    pub sha256: String,
}

fn persist(root: &std::path::Path, package: &Package, bytes: &[u8]) -> ApiResult<bool> {
    let path = package_file(root, &package.id, &package.version)?;
    let dir = path.parent().context("预制包目录无效")?;
    fs::create_dir_all(dir).context("无法创建预制包目录")?;
    let mut file = tempfile::NamedTempFile::new_in(dir).context("无法写入预制包")?;
    file.write_all(bytes).context("无法写入预制包")?;
    file.as_file().sync_all().context("无法同步预制包")?;
    match file.persist_noclobber(&path) {
        Ok(_) => Ok(true),
        Err(error) if error.error.kind() == ErrorKind::AlreadyExists => {
            if read_package(&path)? == bytes {
                Ok(false)
            } else {
                Err(ApiError::conflict("该版本已经安装，更新内容须使用新版本"))
            }
        }
        Err(error) => Err(anyhow::Error::new(error).context("无法提交预制包").into()),
    }
}

fn checked_package(
    bytes: &[u8],
    expected: Option<(&str, &str)>,
    sha: &str,
    mismatch: ApiError,
) -> ApiResult<Package> {
    if !format!("{:x}", Sha256::digest(bytes)).eq_ignore_ascii_case(sha) {
        return Err(mismatch);
    }
    Package::decode(bytes, expected).map_err(ApiError::input)
}

fn installed_packages(root: &std::path::Path) -> ApiResult<Vec<Installed>> {
    let dir = package_dir(root)?;
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(anyhow::Error::from(error).into()),
    };
    let mut packages = Vec::new();
    for entry in entries {
        let entry = entry.context("无法读取预制包目录")?;
        let filename = entry.file_name();
        let Some((id, version)) = filename
            .to_str()
            .and_then(|name| name.strip_suffix(".json"))
            .and_then(|name| name.rsplit_once('-'))
        else {
            continue;
        };
        if !valid_id(id) || !valid_version(version) {
            continue;
        }
        let bytes = read_package(&entry.path())?;
        packages.push(Installed {
            package: Package::decode(&bytes, Some((id, version)))?,
            sha256: format!("{:x}", Sha256::digest(bytes)),
        });
    }
    packages.sort_by(|a, b| {
        (&a.package.id, &a.package.version).cmp(&(&b.package.id, &b.package.version))
    });
    Ok(packages)
}

fn load_installed(
    root: &std::path::Path,
    id: &str,
    version: &str,
    sha: &str,
) -> ApiResult<Package> {
    let path = package_file(root, id, version)?;
    let bytes = read_package(&path).map_err(|error| {
        if error
            .downcast_ref::<std::io::Error>()
            .is_some_and(|io| io.kind() == ErrorKind::NotFound)
        {
            ApiError::new(StatusCode::NOT_FOUND, "预制包版本尚未安装")
        } else {
            error.into()
        }
    })?;
    checked_package(
        &bytes,
        Some((id, version)),
        sha,
        ApiError::conflict("已安装预制包与请求摘要不符"),
    )
}

async fn install(
    State(client): State<Client>,
    device: Option<Extension<devices::Session>>,
    Path((id, version)): Path<(String, String)>,
    headers: HeaderMap,
    bytes: Bytes,
) -> Reply {
    if device.is_some() {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "须由 Mocon 管理员安装预制包",
        ));
    }
    let sha = verified_sha(&headers)?;
    let package = checked_package(
        &bytes,
        Some((&id, &version)),
        &sha,
        ApiError::bad("预制包 SHA-256 与指定摘要不符"),
    )?;
    dispatch(client, move |host| {
        let status = if persist(&host.root, &package, &bytes)? {
            StatusCode::CREATED
        } else {
            StatusCode::OK
        };
        Ok((status, Json(package.descriptor(&sha))))
    })
    .await
}

async fn list(State(client): State<Client>, device: Option<Extension<devices::Session>>) -> Reply {
    dispatch(client, move |host| {
        devices::require_current(device)?;
        let packages: Vec<_> = installed_packages(&host.root)?
            .iter()
            .map(|entry| entry.package.descriptor(&entry.sha256))
            .collect();
        ok(json!({"packages": packages}))
    })
    .await
}

async fn run(
    State(client): State<Client>,
    device: Option<Extension<devices::Session>>,
    Path(package): Path<(String, String)>,
    headers: HeaderMap,
    Json(Unique(inputs)): Json<Unique>,
) -> Reply {
    run_installed(
        client,
        device,
        package,
        verified_sha(&headers)?,
        RunInput::Fields(inputs),
    )
    .await
}

async fn run_command(
    State(client): State<Client>,
    device: Option<Extension<devices::Session>>,
    Path(package): Path<(String, String)>,
    headers: HeaderMap,
    text: String,
) -> Reply {
    run_installed(
        client,
        device,
        package,
        verified_sha(&headers)?,
        RunInput::Command(text),
    )
    .await
}

enum RunInput {
    Fields(Value),
    Command(String),
}

async fn run_installed(
    client: Client,
    device: Option<Extension<devices::Session>>,
    (id, version): (String, String),
    sha: String,
    inputs: RunInput,
) -> Reply {
    let requested = sha.clone();
    let caller = device.clone();
    let (package, mut external) = dispatch(client.clone(), move |host| {
        let paired = caller.is_some();
        devices::require_current(caller)?;
        let package = load_installed(&host.root, &id, &version, &sha)?;
        let bindings = package.external_calls(&host.root, &host.workflows, paired)?;
        Ok((package, bindings))
    })
    .await?;
    let inputs = match inputs {
        RunInput::Fields(Value::Object(fields)) => fields,
        RunInput::Fields(_) => return Err(ApiError::bad("预制包输入须为对象")),
        RunInput::Command(text) => command::inputs(&package, &text)
            .map_err(ApiError::input)?
            .ok_or_else(|| ApiError::bad("命令与该版本的句式或输入约束不符"))?,
    };
    let result = execute(
        &package,
        &inputs,
        &mut Target::Edge(&client, &device),
        &mut external,
    )
    .await?;
    ok(json!({"id": package.id, "version": package.version, "sha256": requested, "result": result}))
}

enum Target<'a> {
    Edge(&'a Client, &'a Option<Extension<devices::Session>>),
    Skill,
}

async fn execute(
    package: &Package,
    inputs: &Map<String, Value>,
    target: &mut Target<'_>,
    external: &mut external::Calls,
) -> ApiResult<Value> {
    if inputs.len() != package.inputs.len()
        || !package
            .inputs
            .iter()
            .all(|(name, spec)| inputs.get(name).is_some_and(|value| spec.value(value)))
    {
        return Err(ApiError::bad("输入字段或输入值与预制包定义不符"));
    }
    for step in &package.steps {
        if let Some(expected) = &step.schema_sha256 {
            let write = package.write_step.as_deref() == Some(step.id.as_str());
            let (current, _) = external.inspect(&step.tool, Some(write)).await?;
            if !expected.eq_ignore_ascii_case(&current) {
                return Err(ApiError::conflict(
                    "外部 MCP 工具契约已变更，请重新核对后发布新版本",
                ));
            }
        }
    }
    let mut outputs = Map::new();
    for step in &package.steps {
        if let Some(condition) = &step.when
            && !condition
                .matches(inputs, &outputs)
                .map_err(ApiError::input)?
        {
            outputs.insert(step.id.clone(), Value::Null);
            continue;
        }
        let output = if step.each.is_empty() {
            invoke(
                target,
                step,
                resolve_fields(&step.arguments, inputs, &outputs, &Value::Null)
                    .map_err(ApiError::input)?,
                external,
            )
            .await?
        } else {
            let values = resolve(
                &Value::Object(step.each.clone()),
                inputs,
                &outputs,
                &Value::Null,
            )
            .map_err(ApiError::input)?;
            let values = values
                .as_array()
                .filter(|items| items.len() <= 10)
                .ok_or_else(|| ApiError::bad("逐项执行需要不超过十项的列表"))?;
            let mut results = Vec::new();
            for item in values {
                let arguments = resolve_fields(&step.arguments, inputs, &outputs, item)
                    .map_err(ApiError::input)?;
                results.push(invoke(target, step, arguments, external).await?);
            }
            Value::Array(results)
        };
        outputs.insert(step.id.clone(), output);
    }
    resolve(&package.result, inputs, &outputs, &Value::Null).map_err(ApiError::input)
}

async fn invoke(
    target: &mut Target<'_>,
    step: &Step,
    arguments: Map<String, Value>,
    external: &mut external::Calls,
) -> ApiResult<Value> {
    match step.tool.as_str() {
        "mocon.library.search" => {
            let keyword = arguments["keyword"].as_str().filter(|word| {
                word == &word.trim()
                    && (1..=120).contains(&word.chars().count())
                    && word
                        .chars()
                        .all(|c| !c.is_control() && (c == ' ' || !c.is_whitespace()))
            });
            if keyword.is_none()
                || !arguments["limit"]
                    .as_u64()
                    .is_some_and(|n| (1..=10).contains(&n))
            {
                return Err(ApiError::bad("无效的预制检索参数"));
            }
            let query = crate::store::library_semantic::Query::parse(Value::Object(arguments))
                .map_err(ApiError::input)?;
            match target {
                Target::Skill => Err(ApiError::bad("Skill 预制操作仅支持只读 MCP")),
                Target::Edge(client, device) => {
                    library::search_value((*client).clone(), (*device).clone(), query, None).await
                }
            }
        }
        "mocon.library.source" => {
            let reference = arguments["citation"]
                .as_str()
                .and_then(|citation| {
                    local_search::Reference::parse(citation)
                        .filter(|reference| reference.uri() == citation)
                })
                .ok_or_else(|| ApiError::bad("原文回查需要资料库引用"))?;
            let mut value = match target {
                Target::Skill => return Err(ApiError::bad("Skill 预制操作仅支持只读 MCP")),
                Target::Edge(client, device) => {
                    source::library_line((*client).clone(), (*device).clone(), reference.uri())
                        .await?
                }
            };
            value["citation"] = json!(arguments["citation"]);
            Ok(value)
        }
        id => {
            external
                .invoke(
                    id,
                    arguments,
                    step.response.is_some(),
                    step.on_error.is_some(),
                )
                .await
        }
    }
}
