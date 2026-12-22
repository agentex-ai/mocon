//! Magpie-inspired 1-Click External Agent Wiring Engine (`mocon-agent-wiring`).
//!
//! Atomically wires external AI coding agents (Claude Code, Codex CLI, Gemini CLI, DSH,
//! Cursor, Zed, OpenClaw, Cline) to Mocon's local BYOC gateway endpoint using isolated
//! Scoped Virtual Keys, supporting comment-preserving TOML surgical edits and keeping
//! lossless backups so `unwire` restores byte-for-byte original configuration files.

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
};

const TOML_BEGIN_MARKER: &str = "# --- BEGIN MOCON BYOC WIRING ---";
const TOML_END_MARKER: &str = "# --- END MOCON BYOC WIRING ---";

/// External coding agents supported for 1-click gateway wiring.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExternalAgentKind {
    ClaudeCode,
    CodexCli,
    GeminiCli,
    DshHarness,
    CursorIde,
    ZedEditor,
    OpenClaw,
    Cline,
}

impl ExternalAgentKind {
    pub const ALL: &[Self] = &[
        Self::ClaudeCode,
        Self::CodexCli,
        Self::GeminiCli,
        Self::DshHarness,
        Self::CursorIde,
        Self::ZedEditor,
        Self::OpenClaw,
        Self::Cline,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude-code",
            Self::CodexCli => "codex-cli",
            Self::GeminiCli => "gemini-cli",
            Self::DshHarness => "dsh-harness",
            Self::CursorIde => "cursor-ide",
            Self::ZedEditor => "zed-editor",
            Self::OpenClaw => "openclaw",
            Self::Cline => "cline",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::ClaudeCode => "Claude Code",
            Self::CodexCli => "Codex CLI",
            Self::GeminiCli => "Gemini CLI",
            Self::DshHarness => "DeepSeek Harness (DSH)",
            Self::CursorIde => "Cursor IDE",
            Self::ZedEditor => "Zed Editor (ACP)",
            Self::OpenClaw => "OpenClaw Agent",
            Self::Cline => "Cline (VS Code)",
        }
    }

    pub fn default_virtual_key_id(self) -> &'static str {
        match self {
            Self::ClaudeCode => "mk_claude_code",
            Self::CodexCli => "mk_codex_cli",
            Self::GeminiCli => "mk_gemini_cli",
            Self::DshHarness => "mk_dsh_harness",
            Self::CursorIde => "mk_cursor_ide",
            Self::ZedEditor => "mk_zed_editor",
            Self::OpenClaw => "mk_openclaw",
            Self::Cline => "mk_cline",
        }
    }

    pub fn relative_config_path(self) -> &'static str {
        match self {
            Self::ClaudeCode => ".claude/settings.json",
            Self::CodexCli => ".codex/config.toml",
            Self::GeminiCli => ".gemini/mocon-gateway.json",
            Self::DshHarness => ".dsh/gateway.json",
            Self::CursorIde => ".cursor/mocon-gateway.json",
            Self::ZedEditor => ".config/zed/settings.json",
            Self::OpenClaw => ".openclaw/config.json",
            Self::Cline => ".cline/settings.json",
        }
    }

    pub fn config_format(self) -> &'static str {
        match self {
            Self::CodexCli => "toml",
            _ => "json",
        }
    }

    pub fn binary_candidates(self) -> &'static [&'static str] {
        match self {
            Self::ClaudeCode => &["claude"],
            Self::CodexCli => &["codex"],
            Self::GeminiCli => &["gemini"],
            Self::DshHarness => &["dsh"],
            Self::CursorIde => &["cursor"],
            Self::ZedEditor => &["zed"],
            Self::OpenClaw => &["openclaw"],
            Self::Cline => &["code", "codium"],
        }
    }

    pub fn env_export_snippet(self, gateway_base_url: &str, virtual_key_id: &str) -> String {
        let base = gateway_base_url.trim_end_matches('/');
        match self {
            Self::ClaudeCode => format!(
                "export ANTHROPIC_BASE_URL=\"{base}\" ANTHROPIC_AUTH_TOKEN=\"{virtual_key_id}\""
            ),
            Self::CodexCli => format!(
                "export OPENAI_BASE_URL=\"{base}/v1\" MOCON_CODEX_API_KEY=\"{virtual_key_id}\" OPENAI_API_KEY=\"{virtual_key_id}\""
            ),
            Self::GeminiCli => format!(
                "export GOOGLE_GEMINI_BASE_URL=\"{base}\" GEMINI_API_KEY=\"{virtual_key_id}\""
            ),
            _ => format!(
                "export OPENAI_BASE_URL=\"{base}/v1\" OPENAI_API_KEY=\"{virtual_key_id}\""
            ),
        }
    }

    pub fn parse(slug: &str) -> Result<Self> {
        match slug.trim() {
            "claude-code" | "claude" => Ok(Self::ClaudeCode),
            "codex-cli" | "codex" => Ok(Self::CodexCli),
            "gemini-cli" | "gemini" => Ok(Self::GeminiCli),
            "dsh-harness" | "dsh" => Ok(Self::DshHarness),
            "cursor-ide" | "cursor" => Ok(Self::CursorIde),
            "zed-editor" | "zed" => Ok(Self::ZedEditor),
            "openclaw" => Ok(Self::OpenClaw),
            "cline" | "cline-vscode" => Ok(Self::Cline),
            other => bail!("unsupported external agent '{other}'"),
        }
    }
}

/// Live status of an external agent's configuration relative to Mocon's local BYOC gateway.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentWiringStatus {
    pub agent: ExternalAgentKind,
    pub display_name: String,
    pub config_path: String,
    pub config_format: String,
    pub config_exists: bool,
    pub installed_on_host: bool,
    pub wired_to_mocon: bool,
    #[serde(default)]
    pub drifted: bool,
    pub virtual_key_id: String,
    pub gateway_url: String,
    pub env_export_snippet: String,
}

/// Manages reversible configuration wiring rooted at a user home directory.
#[derive(Clone)]
pub struct AgentWiringManager {
    home_dir: PathBuf,
}

impl AgentWiringManager {
    pub fn new(home_dir: impl Into<PathBuf>) -> Self {
        Self {
            home_dir: home_dir.into(),
        }
    }

    pub fn config_path(&self, agent: ExternalAgentKind) -> PathBuf {
        self.home_dir.join(agent.relative_config_path())
    }

    fn backup_path(&self, agent: ExternalAgentKind) -> PathBuf {
        let mut p = self.config_path(agent).into_os_string();
        p.push(".mocon-backup");
        PathBuf::from(p)
    }

    fn marker_created_path(&self, agent: ExternalAgentKind) -> PathBuf {
        let mut p = self.config_path(agent).into_os_string();
        p.push(".mocon-created");
        PathBuf::from(p)
    }

    fn guardian_state_path(&self) -> PathBuf {
        self.home_dir.join(".mocon-wiring-guardian.json")
    }

    fn load_guardian_state(&self) -> BTreeMap<String, String> {
        fs::read_to_string(self.guardian_state_path())
            .ok()
            .and_then(|s| serde_json::from_str::<BTreeMap<String, String>>(&s).ok())
            .unwrap_or_default()
    }

    fn save_guardian_state(&self, state: &BTreeMap<String, String>) -> Result<()> {
        let path = self.guardian_state_path();
        if state.is_empty() {
            if path.is_file() {
                let _ = fs::remove_file(&path);
            }
            return Ok(());
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let encoded = serde_json::to_vec_pretty(state)?;
        atomic_write_bytes(&path, &encoded)
    }

    pub fn inspect_all(&self, gateway_base_url: &str) -> Vec<AgentWiringStatus> {
        ExternalAgentKind::ALL
            .iter()
            .map(|&agent| self.inspect(agent, gateway_base_url))
            .collect()
    }

    pub fn inspect(&self, agent: ExternalAgentKind, gateway_base_url: &str) -> AgentWiringStatus {
        let path = self.config_path(agent);
        let exists = path.is_file();
        let parent_exists = path.parent().is_some_and(Path::is_dir);
        let installed = exists
            || (parent_exists && !self.marker_created_path(agent).exists())
            || any_binary_on_path(agent.binary_candidates());

        let (wired, active_vkey) = if !exists {
            (false, agent.default_virtual_key_id().to_owned())
        } else if agent == ExternalAgentKind::CodexCli {
            let content = fs::read_to_string(&path).unwrap_or_default();
            let is_wired = content.contains(TOML_BEGIN_MARKER)
                && content
                    .lines()
                    .any(|l| l.trim().starts_with("model_provider") && l.contains("\"mocon\""));
            let parsed_key = content
                .lines()
                .find_map(|line| {
                    line.trim()
                        .strip_prefix("# mocon_virtual_key = \"")
                        .and_then(|rest| rest.strip_suffix('"'))
                        .map(str::to_owned)
                })
                .unwrap_or_else(|| agent.default_virtual_key_id().to_owned());
            (is_wired, parsed_key)
        } else {
            match fs::read_to_string(&path)
                .ok()
                .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            {
                Some(v) => {
                    let is_wired =
                        v.get("_mocon_wired").and_then(Value::as_bool) == Some(true);
                    let key = extract_json_virtual_key(agent, &v)
                        .unwrap_or_else(|| agent.default_virtual_key_id().to_owned());
                    (is_wired, key)
                }
                None => (false, agent.default_virtual_key_id().to_owned()),
            }
        };

        let desired_vkey = self.load_guardian_state().remove(agent.slug());
        let drifted = desired_vkey.is_some() && !wired;
        let effective_vkey = if !wired {
            desired_vkey.unwrap_or(active_vkey)
        } else {
            active_vkey
        };

        AgentWiringStatus {
            agent,
            display_name: agent.display_name().to_owned(),
            config_path: path.display().to_string(),
            config_format: agent.config_format().to_owned(),
            config_exists: exists,
            installed_on_host: installed,
            wired_to_mocon: wired,
            drifted,
            env_export_snippet: agent.env_export_snippet(gateway_base_url, &effective_vkey),
            virtual_key_id: effective_vkey,
            gateway_url: gateway_base_url.to_owned(),
        }
    }

    /// Atomically wires `agent` to `gateway_base_url` with `virtual_key_id`, preserving a byte-exact backup.
    pub fn wire(
        &self,
        agent: ExternalAgentKind,
        gateway_base_url: &str,
        virtual_key_id: &str,
    ) -> Result<AgentWiringStatus> {
        let path = self.config_path(agent);
        let backup = self.backup_path(agent);
        let created_marker = self.marker_created_path(agent);

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("failed to create directory {}", parent.display()))?;
        }

        if agent == ExternalAgentKind::CodexCli {
            let existing_text = if path.is_file() {
                let raw = fs::read(&path)
                    .with_context(|| format!("failed to read existing {}", path.display()))?;
                if !backup.exists() && !created_marker.exists() {
                    atomic_write_bytes(&backup, &raw)?;
                }
                String::from_utf8_lossy(&raw).into_owned()
            } else {
                if !backup.exists() {
                    atomic_write_bytes(&created_marker, b"1")?;
                }
                String::new()
            };
            let updated_toml =
                wire_codex_config_toml(&existing_text, gateway_base_url, virtual_key_id);
            atomic_write_bytes(&path, updated_toml.as_bytes())?;

            // Companion JSON env manifest for wrapper scripts
            let env_companion = self.home_dir.join(".codex/mocon-env.json");
            let env_json = serde_json::to_vec_pretty(&json!({
                "_mocon_wired": true,
                "OPENAI_BASE_URL": format!("{}/v1", gateway_base_url.trim_end_matches('/')),
                "MOCON_CODEX_API_KEY": virtual_key_id,
                "OPENAI_API_KEY": virtual_key_id,
            }))?;
            atomic_write_bytes(&env_companion, &env_json)?;
            let mut guardian = self.load_guardian_state();
            guardian.insert(agent.slug().to_owned(), virtual_key_id.to_owned());
            self.save_guardian_state(&guardian)?;
            return Ok(self.inspect(agent, gateway_base_url));
        }

        let mut root_obj = if path.is_file() {
            let raw = fs::read(&path)
                .with_context(|| format!("failed to read existing {}", path.display()))?;
            // Only create backup if not already wired (prevents overwriting original backup!)
            if !backup.exists() && !created_marker.exists() {
                atomic_write_bytes(&backup, &raw)?;
            }
            serde_json::from_slice::<Value>(&raw).unwrap_or_else(|_| json!({}))
        } else {
            if !backup.exists() {
                atomic_write_bytes(&created_marker, b"1")?;
            }
            json!({})
        };

        if !root_obj.is_object() {
            root_obj = json!({});
        }
        let map = root_obj.as_object_mut().expect("object");
        map.insert("_mocon_wired".into(), Value::Bool(true));

        match agent {
            ExternalAgentKind::ClaudeCode => {
                let env_entry = map.entry("env").or_insert_with(|| json!({}));
                if !env_entry.is_object() {
                    *env_entry = json!({});
                }
                let env_map = env_entry.as_object_mut().expect("env object");
                env_map.insert(
                    "ANTHROPIC_BASE_URL".into(),
                    Value::String(gateway_base_url.to_owned()),
                );
                env_map.insert(
                    "OPENAI_BASE_URL".into(),
                    Value::String(format!("{}/v1", gateway_base_url.trim_end_matches('/'))),
                );
                env_map.insert(
                    "ANTHROPIC_AUTH_TOKEN".into(),
                    Value::String(virtual_key_id.to_owned()),
                );
            }
            ExternalAgentKind::CodexCli => unreachable!("handled via surgical TOML branch"),
            ExternalAgentKind::GeminiCli => {
                let base = gateway_base_url.trim_end_matches('/');
                map.insert("gatewayBaseUrl".into(), Value::String(base.to_owned()));
                map.insert(
                    "GOOGLE_GEMINI_BASE_URL".into(),
                    Value::String(base.to_owned()),
                );
                map.insert(
                    "GEMINI_API_KEY".into(),
                    Value::String(virtual_key_id.to_owned()),
                );
                map.insert("apiKey".into(), Value::String(virtual_key_id.to_owned()));
            }
            ExternalAgentKind::DshHarness => {
                map.insert(
                    "gateway".into(),
                    json!({
                        "baseUrl": format!("{}/v1", gateway_base_url.trim_end_matches('/')),
                        "apiKey": virtual_key_id,
                        "protocol": "openai-chat"
                    }),
                );
            }
            ExternalAgentKind::CursorIde => {
                map.insert(
                    "openaiBaseUrl".into(),
                    Value::String(format!("{}/v1", gateway_base_url.trim_end_matches('/'))),
                );
                map.insert(
                    "openaiApiKey".into(),
                    Value::String(virtual_key_id.to_owned()),
                );
            }
            ExternalAgentKind::ZedEditor => {
                let base_trimmed = gateway_base_url.trim_end_matches('/');
                let lm = map.entry("language_models").or_insert_with(|| json!({}));
                if !lm.is_object() {
                    *lm = json!({});
                }
                lm.as_object_mut().expect("object").insert(
                    "openai".into(),
                    json!({
                        "api_url": format!("{base_trimmed}/v1"),
                        "version": "1"
                    }),
                );
                let cs = map.entry("context_servers").or_insert_with(|| json!({}));
                if !cs.is_object() {
                    *cs = json!({});
                }
                cs.as_object_mut().expect("object").insert(
                    "mocon_byoc".into(),
                    json!({
                        "command": {
                            "path": "mocon",
                            "args": ["--mcp-server"],
                            "env": {
                                "MOCON_GATEWAY_URL": base_trimmed,
                                "MOCON_VIRTUAL_KEY": virtual_key_id
                            }
                        }
                    }),
                );
                let acp = map.entry("agent_servers").or_insert_with(|| json!({}));
                if !acp.is_object() {
                    *acp = json!({});
                }
                acp.as_object_mut().expect("object").insert(
                    "mocon_acp".into(),
                    json!({
                        "protocol": "acp-v1",
                        "gateway_url": format!("{base_trimmed}/v1"),
                        "api_key": virtual_key_id
                    }),
                );
                map.insert(
                    "_mocon_virtual_key".into(),
                    Value::String(virtual_key_id.to_owned()),
                );
            }
            ExternalAgentKind::OpenClaw => {
                map.insert(
                    "provider".into(),
                    json!({
                        "base_url": format!("{}/v1", gateway_base_url.trim_end_matches('/')),
                        "api_key": virtual_key_id
                    }),
                );
            }
            ExternalAgentKind::Cline => {
                map.insert("apiProvider".into(), Value::String("openai".to_owned()));
                map.insert(
                    "openAiBaseUrl".into(),
                    Value::String(format!("{}/v1", gateway_base_url.trim_end_matches('/'))),
                );
                map.insert(
                    "openAiApiKey".into(),
                    Value::String(virtual_key_id.to_owned()),
                );
                map.insert("openAiModelId".into(), Value::String("auto".to_owned()));
            }
        }

        let formatted = serde_json::to_vec_pretty(&root_obj)?;
        atomic_write_bytes(&path, &formatted)?;
        let mut guardian = self.load_guardian_state();
        guardian.insert(agent.slug().to_owned(), virtual_key_id.to_owned());
        self.save_guardian_state(&guardian)?;
        Ok(self.inspect(agent, gateway_base_url))
    }

    /// Atomically restores the byte-for-byte original configuration prior to Mocon wiring.
    pub fn unwire(
        &self,
        agent: ExternalAgentKind,
        gateway_base_url: &str,
    ) -> Result<AgentWiringStatus> {
        let path = self.config_path(agent);
        let backup = self.backup_path(agent);
        let created_marker = self.marker_created_path(agent);

        if backup.is_file() {
            let original = fs::read(&backup)?;
            atomic_write_bytes(&path, &original)?;
            let _ = fs::remove_file(&backup);
        } else if created_marker.is_file() {
            if path.is_file() {
                let _ = fs::remove_file(&path);
            }
            let _ = fs::remove_file(&created_marker);
        }

        if agent == ExternalAgentKind::CodexCli {
            let env_companion = self.home_dir.join(".codex/mocon-env.json");
            if env_companion.is_file() {
                let _ = fs::remove_file(&env_companion);
            }
        }

        let mut guardian = self.load_guardian_state();
        guardian.remove(agent.slug());
        self.save_guardian_state(&guardian)?;

        Ok(self.inspect(agent, gateway_base_url))
    }

    /// Inspects all desired-wired agents tracked by the Config-Drift Guardian and atomically
    /// re-applies Mocon wiring to any configuration overwritten by external IDE auto-updates,
    /// without clobbering the original pre-Mocon `.mocon-backup`.
    pub fn heal_drifted(&self, gateway_base_url: &str) -> Result<Vec<AgentWiringStatus>> {
        let guardian = self.load_guardian_state();
        let mut healed = Vec::new();
        for (slug, desired_vkey) in guardian {
            let Ok(kind) = ExternalAgentKind::parse(&slug) else {
                continue;
            };
            let st = self.inspect(kind, gateway_base_url);
            if !st.wired_to_mocon {
                healed.push(self.wire(kind, gateway_base_url, &desired_vkey)?);
            }
        }
        Ok(healed)
    }
}

/// Comment- and layout-preserving TOML editor for `~/.codex/config.toml`.
pub fn wire_codex_config_toml(
    existing: &str,
    gateway_base_url: &str,
    virtual_key_id: &str,
) -> String {
    let base_v1 = format!("{}/v1", gateway_base_url.trim_end_matches('/'));
    // 1. Strip any previous Mocon managed TOML block so re-wiring is idempotent.
    let mut cleaned_lines = Vec::new();
    let mut inside_managed_block = false;
    for line in existing.lines() {
        let trimmed = line.trim();
        if trimmed == TOML_BEGIN_MARKER {
            inside_managed_block = true;
            continue;
        }
        if trimmed == TOML_END_MARKER {
            inside_managed_block = false;
            continue;
        }
        if !inside_managed_block {
            cleaned_lines.push(line.to_owned());
        }
    }

    // 2. Surgically update or insert top-level `model_provider = "mocon"` before the first `[table]`,
    //    preserving all `#` user comments (including trailing inline comments on `model_provider`).
    let first_section_idx = cleaned_lines
        .iter()
        .position(|l| l.trim_start().starts_with('['))
        .unwrap_or(cleaned_lines.len());

    let mut replaced_top_key = false;
    for line in &mut cleaned_lines[..first_section_idx] {
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("model_provider")
            && rest.trim_start().starts_with('=')
        {
            let trailing_comment = line
                .find('#')
                .map(|idx| format!(" {}", line[idx..].trim_end()))
                .unwrap_or_default();
            *line = format!("model_provider = \"mocon\"{trailing_comment}");
            replaced_top_key = true;
            break;
        }
    }

    if !replaced_top_key {
        let insert_at = cleaned_lines[..first_section_idx]
            .iter()
            .position(|l| {
                let t = l.trim();
                !t.is_empty() && !t.starts_with('#')
            })
            .unwrap_or(first_section_idx);
        cleaned_lines.insert(insert_at, "model_provider = \"mocon\"".to_owned());
    }

    while cleaned_lines.last().is_some_and(|l| l.trim().is_empty()) {
        cleaned_lines.pop();
    }

    if !cleaned_lines.is_empty() {
        cleaned_lines.push(String::new());
    }
    cleaned_lines.push(TOML_BEGIN_MARKER.to_owned());
    cleaned_lines.push("[model_providers.mocon]".to_owned());
    cleaned_lines.push("name = \"Mocon BYOC Gateway\"".to_owned());
    cleaned_lines.push(format!("base_url = \"{base_v1}\""));
    cleaned_lines.push("env_key = \"MOCON_CODEX_API_KEY\"".to_owned());
    cleaned_lines.push("wire_api = \"responses\"".to_owned());
    cleaned_lines.push(format!("# mocon_virtual_key = \"{virtual_key_id}\""));
    cleaned_lines.push(TOML_END_MARKER.to_owned());
    cleaned_lines.push(String::new());

    cleaned_lines.join("\n")
}

fn extract_json_virtual_key(agent: ExternalAgentKind, v: &Value) -> Option<String> {
    let s = match agent {
        ExternalAgentKind::ClaudeCode => v.pointer("/env/ANTHROPIC_AUTH_TOKEN")?.as_str(),
        ExternalAgentKind::CodexCli => v.get("OPENAI_API_KEY")?.as_str(),
        ExternalAgentKind::GeminiCli => v.get("GEMINI_API_KEY")?.as_str(),
        ExternalAgentKind::DshHarness => v.pointer("/gateway/apiKey")?.as_str(),
        ExternalAgentKind::CursorIde => v.get("openaiApiKey")?.as_str(),
        ExternalAgentKind::ZedEditor => v.get("_mocon_virtual_key")?.as_str(),
        ExternalAgentKind::OpenClaw => v.pointer("/provider/api_key")?.as_str(),
        ExternalAgentKind::Cline => v.get("openAiApiKey")?.as_str(),
    }?;
    Some(s.to_owned())
}

fn any_binary_on_path(candidates: &[&str]) -> bool {
    let Some(path_var) = env::var_os("PATH") else {
        return false;
    };
    let exts: &[&str] = if cfg!(windows) {
        &["", ".exe", ".cmd", ".bat"]
    } else {
        &[""]
    };
    for dir in env::split_paths(&path_var) {
        for bin in candidates {
            for ext in exts {
                if dir.join(format!("{bin}{ext}")).is_file() {
                    return true;
                }
            }
        }
    }
    false
}

fn atomic_write_bytes(target: &Path, bytes: &[u8]) -> Result<()> {
    let mut tmp = target.as_os_str().to_owned();
    tmp.push(".mocon-tmp");
    let tmp_path = PathBuf::from(tmp);
    fs::write(&tmp_path, bytes)
        .with_context(|| format!("failed to write temp file {}", tmp_path.display()))?;
    if target.exists() {
        let _ = fs::remove_file(target);
    }
    fs::rename(&tmp_path, target)
        .with_context(|| format!("failed to rename temp file into {}", target.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wires_and_restores_byte_exact_existing_claude_code_settings() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mgr = AgentWiringManager::new(dir.path());
        let claude_path = mgr.config_path(ExternalAgentKind::ClaudeCode);
        fs::create_dir_all(claude_path.parent().unwrap())?;

        let original_bytes = b"{\n  \"theme\": \"dark\",\n  \"customFlag\": 42\n}\n";
        fs::write(&claude_path, original_bytes)?;

        let status = mgr.wire(
            ExternalAgentKind::ClaudeCode,
            "http://127.0.0.1:3425",
            "mk_claude_code",
        )?;
        assert!(status.wired_to_mocon);
        assert!(status.installed_on_host);

        let wired_json: Value = serde_json::from_slice(&fs::read(&claude_path)?)?;
        assert_eq!(wired_json["theme"], "dark");
        assert_eq!(
            wired_json["env"]["ANTHROPIC_AUTH_TOKEN"],
            "mk_claude_code"
        );

        // Re-wiring must NOT overwrite the original backup!
        let status_v2 = mgr.wire(
            ExternalAgentKind::ClaudeCode,
            "http://127.0.0.1:3425",
            "mk_claude_code_v2",
        )?;
        assert_eq!(status_v2.virtual_key_id, "mk_claude_code_v2");

        let after_unwire = mgr.unwire(ExternalAgentKind::ClaudeCode, "http://127.0.0.1:3425")?;
        assert!(!after_unwire.wired_to_mocon);
        assert_eq!(fs::read(&claude_path)?, original_bytes);
        Ok(())
    }

    #[test]
    fn wires_codex_toml_preserving_comments_and_restores_exact_bytes() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mgr = AgentWiringManager::new(dir.path());
        let codex_path = mgr.config_path(ExternalAgentKind::CodexCli);
        fs::create_dir_all(codex_path.parent().unwrap())?;

        let original_toml = "# User custom Codex config\nmodel = \"o3\" # keep favorite model\nmodel_provider = \"openai\" # inline note\n\n[sandbox]\nnetwork = false # strict local sandbox\n";
        fs::write(&codex_path, original_toml.as_bytes())?;

        let status = mgr.wire(
            ExternalAgentKind::CodexCli,
            "https://192.168.1.3:9443",
            "mk_codex_team",
        )?;
        assert!(status.wired_to_mocon);
        assert_eq!(status.config_format, "toml");
        assert_eq!(status.virtual_key_id, "mk_codex_team");

        let wired_text = fs::read_to_string(&codex_path)?;
        assert!(wired_text.contains("# User custom Codex config"));
        assert!(wired_text.contains("model = \"o3\" # keep favorite model"));
        assert!(wired_text.contains("model_provider = \"mocon\" # inline note"));
        assert!(wired_text.contains("network = false # strict local sandbox"));
        assert!(wired_text.contains("[model_providers.mocon]"));
        assert!(wired_text.contains("base_url = \"https://192.168.1.3:9443/v1\""));

        // Wire Cline as well
        let cline = mgr.wire(
            ExternalAgentKind::Cline,
            "https://192.168.1.3:9443",
            "mk_cline_custom",
        )?;
        assert!(cline.wired_to_mocon);
        assert_eq!(cline.virtual_key_id, "mk_cline_custom");

        // Unwire Codex restores exact original bytes including comments
        let unwired = mgr.unwire(ExternalAgentKind::CodexCli, "https://192.168.1.3:9443")?;
        assert!(!unwired.wired_to_mocon);
        assert_eq!(fs::read_to_string(&codex_path)?, original_toml);
        Ok(())
    }
}
