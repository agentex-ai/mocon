use anyhow::{Result, ensure};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

const MANIFEST_LIMIT: u64 = 128 * 1024;
pub(crate) const MAX_EVENT: usize = 16 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    kind: String,
    triggers: Vec<Trigger>,
}

#[derive(Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Trigger {
    pub name: String,
    #[serde(default = "enabled_by_default")]
    pub enabled: bool,
    pub token_env: String,
    pub prompt: String,
    pub model: Option<String>,
    pub workflow: Option<String>,
    #[serde(default)]
    pub queue: bool,
    #[serde(default, rename = "match")]
    match_fields: BTreeMap<String, Value>,
}

impl Trigger {
    pub(crate) fn filter_count(&self) -> usize {
        self.match_fields.len()
    }

    pub(crate) fn matches_event(&self, event: Option<&Value>) -> bool {
        self.unmatched_fields(event).next().is_none()
    }

    pub(crate) fn check_event(&self, body: &[u8]) -> Result<Vec<String>> {
        let event = parse_event(body)?;
        Ok(self
            .unmatched_fields(event.as_ref())
            .map(str::to_owned)
            .collect())
    }

    fn unmatched_fields<'a>(&'a self, event: Option<&'a Value>) -> impl Iterator<Item = &'a str> {
        // ponytail: exact JSON Pointer matches cover event admission without an expression interpreter.
        self.match_fields
            .iter()
            .filter_map(move |(pointer, expected)| {
                (event.and_then(|body| body.pointer(pointer)) != Some(expected))
                    .then_some(pointer.as_str())
            })
    }
}

pub(crate) fn parse_event(body: &[u8]) -> Result<Option<Value>> {
    ensure!(body.len() <= MAX_EVENT, "Webhook 事件超过 16 KiB");
    if body.is_empty() {
        return Ok(None);
    }
    let fields = serde_json::from_slice::<serde_json::Map<String, Value>>(body)
        .map_err(|_| anyhow::anyhow!("Webhook 事件需要有效的 JSON 对象"))?;
    Ok(Some(Value::Object(fields)))
}

fn enabled_by_default() -> bool {
    true
}

pub(crate) fn valid_name(name: &str) -> bool {
    (1..=48).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

pub(crate) fn load(path: &Path) -> Result<Vec<Trigger>> {
    let bytes = super::plugin_file(&path.join("webhook.toml"), MANIFEST_LIMIT)?;
    parse(std::str::from_utf8(&bytes)?)
}

fn parse(source: &str) -> Result<Vec<Trigger>> {
    let manifest: Manifest = toml::from_str(source)?;
    ensure!(
        manifest.version == 1 && manifest.kind == "workflow-webhook",
        "不支持的 Webhook 插件清单"
    );
    ensure!(
        (1..=32).contains(&manifest.triggers.len()),
        "Webhook 插件须配置 1 到 32 个入口"
    );
    let mut names = BTreeSet::new();
    let mut variables = BTreeSet::new();
    for trigger in &manifest.triggers {
        ensure!(
            valid_name(&trigger.name) && names.insert(&trigger.name),
            "Webhook 入口名称须唯一，由小写字母、数字或连字符组成"
        );
        ensure!(
            (1..=128).contains(&trigger.token_env.len())
                && trigger
                    .token_env
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
                && variables.insert(&trigger.token_env),
            "每个 Webhook 须配置独立的凭据环境变量"
        );
        ensure!(
            !trigger.prompt.trim().is_empty() && trigger.prompt.len() <= crate::run::MAX_PROMPT,
            "Webhook 任务描述缺失或过长"
        );
        ensure!(
            trigger
                .workflow
                .as_ref()
                .is_none_or(|value| !value.trim().is_empty())
                && trigger
                    .model
                    .as_ref()
                    .is_none_or(|value| !value.trim().is_empty()),
            "Webhook 的工作流和模型别名须非空"
        );
        for (pointer, expected) in &trigger.match_fields {
            ensure!(
                pointer.starts_with('/')
                    && pointer
                        .split('~')
                        .skip(1)
                        .all(|escape| escape.starts_with(['0', '1'])),
                "Webhook {} 的筛选路径须为非空 JSON Pointer（/ 开头，转义使用 ~0 或 ~1）",
                trigger.name
            );
            ensure!(
                matches!(
                    expected,
                    Value::String(_) | Value::Number(_) | Value::Bool(_)
                ),
                "Webhook {} 的筛选值须为字符串、数字或布尔值",
                trigger.name
            );
        }
    }
    Ok(manifest.triggers)
}

#[cfg(feature = "desktop")]
pub(crate) fn set_enabled<T>(
    directory: &Path,
    name: &str,
    previous: bool,
    validate: impl FnOnce(&Trigger, Trigger) -> Result<T>,
) -> Result<T> {
    use anyhow::Context;

    ensure!(
        super::context_pack::plain_directory(&directory.symlink_metadata()?)
            && !super::plugin_disabled(directory)?,
        "工作流 Webhook 插件已不可用"
    );
    let path = directory.join("webhook.toml");
    let source = super::plugin_file(&path, MANIFEST_LIMIT)?;
    let source_text = std::str::from_utf8(&source)?;
    let current = parse(source_text)?;
    let (index, trigger) = current
        .iter()
        .enumerate()
        .find(|(_, trigger)| trigger.name == name)
        .context("Webhook 入口已不存在")?;
    ensure!(
        trigger.enabled == previous,
        "入口状态已修改，请重新打开运行记录"
    );

    let mut document = source_text.parse::<toml_edit::DocumentMut>()?;
    let item = &mut document["triggers"][index]["enabled"];
    let mut value = toml_edit::Value::from(!previous);
    if let Some(old) = item.as_value() {
        *value.decor_mut() = old.decor().clone();
    }
    *item = toml_edit::Item::Value(value);
    let updated = document.to_string();
    ensure!(
        updated.len() as u64 <= MANIFEST_LIMIT,
        "Webhook 清单超过大小上限"
    );
    let next = parse(&updated)?.remove(index);
    let value = validate(trigger, next)?;
    ensure!(
        super::plugin_file(&path, MANIFEST_LIMIT)? == source,
        "Webhook 清单已修改，请重试"
    );
    crate::store::atomic_write(&path, updated.as_bytes())?;
    Ok(value)
}
