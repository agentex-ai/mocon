//! Ecosystem bridges:
//! 1. `McpSingleStringBridge` — Wraps multi-field external MCP tools into Mocon's
//!    high-pass-rate single-string natural-language `tool-bridge` for 0.8B–4B local models.
//! 2. `DshHookBridge` — Mounts DSH / Claude Code / Codex declarative `hooks.json` policy rules
//!    directly onto `mocon-kernel`'s `HookPoint::AgentPreTool`.

use anyhow::{Context, Result};
use mocon_kernel::{HookInterceptor, HookPoint, PluginManifest, PluginScope, PluginTier};
use mocon_protocol::{HookDecision, RiskLevel};
use mocon_sdk::MoconPlugin;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::{collections::BTreeSet, sync::Arc};

/// Wraps a multi-field MCP tool schema into a single-string `{"text": "..."}` adapter
/// and reconstructs typed JSON arguments deterministically.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct McpSingleStringBridge {
    pub tool_name: String,
    pub description: String,
    pub primary_text_field: String,
    pub original_schema: Value,
}

impl McpSingleStringBridge {
    pub fn wrap(
        tool_name: impl Into<String>,
        description: impl Into<String>,
        primary_text_field: impl Into<String>,
        original_schema: Value,
    ) -> Self {
        Self {
            tool_name: tool_name.into(),
            description: description.into(),
            primary_text_field: primary_text_field.into(),
            original_schema,
        }
    }

    /// Single-string schema exposed to small on-device / Homelab orchestration models.
    pub fn exposed_single_string_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "text": {
                    "type": "string",
                    "description": format!("{} (支持一句自然语言或 key=value 条件)", self.description)
                }
            },
            "required": ["text"]
        })
    }

    /// Parses a single natural-language string (e.g. `"搜索验收期限，最多5条 lang=zh"`)
    /// into validated structured MCP arguments (`{"query": "搜索验收期限", "limit": 5, "lang": "zh"}`).
    pub fn parse_natural_call(&self, raw_text: &str) -> Result<Value> {
        let props = self
            .original_schema
            .get("properties")
            .and_then(Value::as_object);

        let mut extracted = Map::new();
        let mut free_words = Vec::new();

        for segment in raw_text
            .split(|c: char| c.is_whitespace() || matches!(c, '，' | ',' | '；' | ';'))
            .filter(|s| !s.is_empty())
        {
            // 1. Explicit `key=value` or `key:value` matching declared schema property
            if let Some((k, v)) = segment.split_once('=').or_else(|| segment.split_once(':')) {
                let key = k.trim();
                let val_str = v.trim();
                if props.is_some_and(|p| p.contains_key(key)) {
                    let coerced = coerce_by_schema(props.and_then(|p| p.get(key)), val_str);
                    extracted.insert(key.to_owned(), coerced);
                    continue;
                }
            }

            // 2. Common Chinese / English limit phrases (`最多5条`, `top 5`, `前10个`)
            if let Some(num) = parse_limit_phrase(segment)
                && let Some(limit_key) = find_integer_limit_key(props)
            {
                extracted.insert(limit_key, Value::from(num));
                continue;
            }

            free_words.push(segment);
        }

        let primary_query = free_words.join(" ").trim().to_owned();
        if !primary_query.is_empty() || !extracted.contains_key(&self.primary_text_field) {
            extracted.insert(self.primary_text_field.clone(), Value::String(primary_query));
        }

        Ok(Value::Object(extracted))
    }
}

fn coerce_by_schema(prop_schema: Option<&Value>, raw: &str) -> Value {
    let kind = prop_schema
        .and_then(|s| s.get("type"))
        .and_then(Value::as_str)
        .unwrap_or("string");
    match kind {
        "integer" => raw
            .parse::<i64>()
            .map(Value::from)
            .unwrap_or_else(|_| Value::String(raw.to_owned())),
        "number" => raw
            .parse::<f64>()
            .map(Value::from)
            .unwrap_or_else(|_| Value::String(raw.to_owned())),
        "boolean" => match raw.to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" => Value::Bool(true),
            "false" | "0" | "no" => Value::Bool(false),
            _ => Value::String(raw.to_owned()),
        },
        _ => Value::String(raw.to_owned()),
    }
}

fn parse_limit_phrase(segment: &str) -> Option<u64> {
    let lower = segment.to_ascii_lowercase();
    for prefix in ["最多", "前", "limit", "top"] {
        if let Some(rest) = lower.strip_prefix(prefix) {
            let digits: String = rest
                .chars()
                .skip_while(|c| c.is_whitespace())
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if !digits.is_empty()
                && let Ok(n) = digits.parse::<u64>()
            {
                return Some(n);
            }
        }
    }
    None
}

fn find_integer_limit_key(props: Option<&Map<String, Value>>) -> Option<String> {
    let props = props?;
    for candidate in ["limit", "top_k", "max_results", "count"] {
        if props.contains_key(candidate) {
            return Some(candidate.to_owned());
        }
    }
    None
}

/// Declarative DSH / Claude Code / Codex-style pre-tool hook rule.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DshPreToolRule {
    pub id: String,
    /// Tool name prefix, `*` wildcard, or `|`-separated pattern list (e.g. `"Bash|Write|git_*"`).
    pub match_tool: String,
    #[serde(default)]
    pub deny_contains: Option<String>,
    #[serde(default)]
    pub approval_contains: Option<String>,
    #[serde(default)]
    pub modify_arguments: Map<String, Value>,
    #[serde(default = "default_high_risk")]
    pub risk_level: RiskLevel,
    #[serde(default = "default_hook_message")]
    pub message: String,
}

fn default_high_risk() -> RiskLevel {
    RiskLevel::High
}

fn default_hook_message() -> String {
    "Intercepted by DSH PreToolUse policy".to_owned()
}

fn matcher_hits_tool(pattern: &str, tool_name: &str) -> bool {
    let trimmed = pattern.trim();
    if trimmed.is_empty() || trimmed == "*" || trimmed == ".*" {
        return true;
    }
    for alt in trimmed.split('|') {
        let p = alt.trim();
        if p.is_empty() {
            continue;
        }
        if p == "*" || p.eq_ignore_ascii_case(tool_name) {
            return true;
        }
        if let Some(prefix) = p.strip_suffix('*')
            && tool_name
                .to_ascii_lowercase()
                .starts_with(&prefix.to_ascii_lowercase())
        {
            return true;
        }
        if tool_name
            .to_ascii_lowercase()
            .starts_with(&p.to_ascii_lowercase())
        {
            return true;
        }
    }
    false
}

/// Parses either a flat `Vec<DshPreToolRule>` JSON array OR an official Claude Code / Codex / DSH
/// `{"hooks": {"PreToolUse": [{"matcher": "Bash|Write", "hooks": [...]}]}}` document.
pub fn parse_dsh_or_claude_hooks_json(raw: &Value) -> Result<Vec<DshPreToolRule>> {
    if raw.is_array() {
        let rules: Vec<DshPreToolRule> =
            serde_json::from_value(raw.clone()).context("invalid DSH hooks.json rule array")?;
        return Ok(rules);
    }

    let hooks_obj = raw
        .get("hooks")
        .or(Some(raw))
        .and_then(Value::as_object)
        .context("hooks.json must be a rule array or an object containing 'hooks'")?;

    let mut out = Vec::new();
    let mut seq = 0usize;
    for section_key in ["PreToolUse", "pre_tool_use", "AgentPreTool"] {
        let Some(entries) = hooks_obj.get(section_key).and_then(Value::as_array) else {
            continue;
        };
        for entry in entries {
            let matcher = entry
                .get("matcher")
                .or_else(|| entry.get("match_tool"))
                .and_then(Value::as_str)
                .unwrap_or("*")
                .to_owned();
            if let Some(sub_hooks) = entry.get("hooks").and_then(Value::as_array) {
                for h in sub_hooks {
                    seq += 1;
                    let id = h
                        .get("id")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                        .unwrap_or_else(|| format!("hook-{seq:02}"));
                    let action = h
                        .get("action")
                        .or_else(|| h.get("decision"))
                        .and_then(Value::as_str)
                        .unwrap_or("deny")
                        .to_ascii_lowercase();
                    let needle = h
                        .get("contains")
                        .or_else(|| h.get("pattern"))
                        .and_then(Value::as_str)
                        .map(str::to_owned);
                    let deny_contains = h
                        .get("deny_contains")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                        .or_else(|| {
                            matches!(action.as_str(), "deny" | "block")
                                .then(|| needle.clone().unwrap_or_default())
                        });
                    let approval_contains = h
                        .get("approval_contains")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                        .or_else(|| {
                            matches!(action.as_str(), "ask" | "approve" | "require-approval")
                                .then(|| needle.clone().unwrap_or_default())
                        });
                    let modify_arguments = h
                        .get("modify_arguments")
                        .and_then(Value::as_object)
                        .cloned()
                        .unwrap_or_default();
                    let message = h
                        .get("message")
                        .or_else(|| h.get("reason"))
                        .or_else(|| h.get("command"))
                        .and_then(Value::as_str)
                        .unwrap_or("Intercepted by DSH hooks.json policy")
                        .to_owned();
                    let risk_level = h
                        .get("risk_level")
                        .cloned()
                        .and_then(|v| serde_json::from_value(v).ok())
                        .unwrap_or(RiskLevel::High);

                    out.push(DshPreToolRule {
                        id,
                        match_tool: matcher.clone(),
                        deny_contains,
                        approval_contains,
                        modify_arguments,
                        risk_level,
                        message,
                    });
                }
            } else if let Ok(direct_rule) = serde_json::from_value::<DshPreToolRule>(entry.clone())
            {
                out.push(direct_rule);
            }
        }
    }
    Ok(out)
}

/// Plugin mounting declarative DSH / Claude Code / Codex `hooks.json` rules onto `HookPoint::AgentPreTool`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DshHookBridgePlugin {
    bundle_id: String,
    rules: Vec<DshPreToolRule>,
}

impl DshHookBridgePlugin {
    pub fn from_json_str(bundle_id: impl Into<String>, hooks_json: &str) -> Result<Self> {
        let val: Value =
            serde_json::from_str(hooks_json).context("invalid JSON in DSH hooks.json")?;
        Self::from_json_value(bundle_id, &val)
    }

    pub fn from_json_value(bundle_id: impl Into<String>, raw: &Value) -> Result<Self> {
        let rules = parse_dsh_or_claude_hooks_json(raw)?;
        Ok(Self {
            bundle_id: bundle_id.into(),
            rules,
        })
    }

    pub fn bundle_id(&self) -> &str {
        &self.bundle_id
    }

    pub fn rules(&self) -> &[DshPreToolRule] {
        &self.rules
    }
}

struct DshRuleInterceptor {
    rules: Vec<DshPreToolRule>,
}

impl HookInterceptor for DshRuleInterceptor {
    fn intercept(&self, _point: HookPoint, payload: &Value) -> Result<HookDecision<Value>> {
        let tool_name = payload
            .get("tool")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let args_blob = payload
            .get("arguments")
            .map(Value::to_string)
            .unwrap_or_default();

        for rule in &self.rules {
            if !matcher_hits_tool(&rule.match_tool, tool_name) {
                continue;
            }
            if let Some(pat) = &rule.deny_contains
                && (pat.is_empty() || args_blob.contains(pat))
            {
                return Ok(HookDecision::Deny {
                    reason: format!("[DSH Hook {}] {}", rule.id, rule.message),
                });
            }
            if let Some(pat) = &rule.approval_contains
                && (pat.is_empty() || args_blob.contains(pat))
            {
                return Ok(HookDecision::RequireApproval {
                    prompt: format!("[DSH Hook {}] {}", rule.id, rule.message),
                    risk_level: rule.risk_level,
                });
            }
            if !rule.modify_arguments.is_empty() {
                let mut modified = payload.clone();
                if let Some(obj) = modified.as_object_mut() {
                    let args_entry = obj.entry("arguments").or_insert_with(|| json!({}));
                    if !args_entry.is_object() {
                        *args_entry = json!({});
                    }
                    if let Some(args_obj) = args_entry.as_object_mut() {
                        for (k, v) in &rule.modify_arguments {
                            args_obj.insert(k.clone(), v.clone());
                        }
                    }
                }
                return Ok(HookDecision::Modify { payload: modified });
            }
        }
        Ok(HookDecision::Continue)
    }
}

impl MoconPlugin for DshHookBridgePlugin {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: format!("dsh-hooks-{}", self.bundle_id),
            title: format!("DSH Hook Bridge ({})", self.bundle_id),
            version: "0.1.0".to_owned(),
            tier: PluginTier::Declarative,
            permissions: BTreeSet::new(),
        }
    }

    fn register(&self, scope: &mut PluginScope<'_>) -> Result<()> {
        scope.register_hook(
            HookPoint::AgentPreTool,
            150,
            Arc::new(DshRuleInterceptor {
                rules: self.rules.clone(),
            }),
        );
        Ok(())
    }
}
