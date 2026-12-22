//! System-level BYOC security governance:
//! 1. Pre-egress DLP secret masking & response placeholder restoration (`DlpPrivacyPlugin`)
//! 2. Human-in-the-loop high-risk action approval inbox (`ApprovalGate`)

use anyhow::{Context, Result, bail, ensure};
use mocon_kernel::{HookInterceptor, HookPoint, PluginManifest, PluginScope, PluginTier};
use mocon_protocol::{HookDecision, RiskLevel};
use mocon_sdk::{ExternalHitlChannelPlugin, MoconPlugin};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

/// Dynamic enterprise/studio custom DLP redaction pattern (`SecurityAndHitlSlot`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomDlpRule {
    pub rule_id: String,
    pub label: String,
    pub regex_pattern: String,
    #[serde(default = "default_custom_dlp_tag")]
    pub tag_prefix: String,
}

fn default_custom_dlp_tag() -> String {
    "MOCON_CUSTOM".to_owned()
}

const SECRET_PREFIXES: &[&str] = &[
    "sk-ant-",
    "sk-proj-",
    "sk-live-",
    "sk-",
    "ghp_",
    "github_pat_",
    "glpat-",
    "AKIA",
    "AIza",
    "xoxb-",
    "mk_",
];

/// Reversible placeholder map holding sensitive tokens scrubbed before a request leaves to Cloud.
#[derive(Clone, Debug, Default)]
pub struct RedactionSession {
    placeholder_to_secret: BTreeMap<String, String>,
    secret_to_placeholder: BTreeMap<String, String>,
}

impl RedactionSession {
    pub fn mask_text(&mut self, input: &str) -> String {
        self.mask_text_with_rules(input, &[])
    }

    pub fn mask_text_with_rules(
        &mut self,
        input: &str,
        custom_rules: &[(CustomDlpRule, Regex)],
    ) -> String {
        let mut output = String::with_capacity(input.len());
        let bytes = input.as_bytes();
        let mut idx = 0;

        while idx < bytes.len() {
            let matched: Option<(&str, usize, &str)> =
                if let Some((secret, end_idx)) = detect_secret_at(input, idx) {
                    Some((secret, end_idx, "MOCON_SECRET"))
                } else {
                    custom_rules.iter().find_map(|(rule, re)| {
                        let m = re.find_at(input, idx)?;
                        if m.start() == idx && m.end() > idx {
                            Some((m.as_str(), m.end(), rule.tag_prefix.as_str()))
                        } else {
                            None
                        }
                    })
                };

            if let Some((secret, end_idx, prefix)) = matched {
                let placeholder = if let Some(existing) = self.secret_to_placeholder.get(secret) {
                    existing.clone()
                } else {
                    let next_num = self.placeholder_to_secret.len() + 1;
                    let clean_prefix: String = prefix
                        .chars()
                        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
                        .collect();
                    let safe_prefix = if clean_prefix.is_empty() {
                        "MOCON_CUSTOM"
                    } else {
                        clean_prefix.as_str()
                    };
                    let tag = format!("<{safe_prefix}_{next_num}>");
                    self.secret_to_placeholder
                        .insert(secret.to_owned(), tag.clone());
                    self.placeholder_to_secret
                        .insert(tag.clone(), secret.to_owned());
                    tag
                };
                output.push_str(&placeholder);
                idx = end_idx;
            } else {
                let ch = input[idx..].chars().next().expect("valid char boundary");
                output.push(ch);
                idx += ch.len_utf8();
            }
        }
        output
    }

    pub fn mask_json(&mut self, value: &Value) -> Value {
        self.mask_json_with_rules(value, &[])
    }

    pub fn mask_json_with_rules(
        &mut self,
        value: &Value,
        custom_rules: &[(CustomDlpRule, Regex)],
    ) -> Value {
        match value {
            Value::String(s) => Value::String(self.mask_text_with_rules(s, custom_rules)),
            Value::Array(arr) => Value::Array(
                arr.iter()
                    .map(|v| self.mask_json_with_rules(v, custom_rules))
                    .collect(),
            ),
            Value::Object(map) => {
                let mut next = serde_json::Map::with_capacity(map.len());
                for (k, v) in map {
                    // Never mutate structural fields like `model` or `role`.
                    if matches!(k.as_str(), "model" | "role" | "type" | "id" | "name") {
                        next.insert(k.clone(), v.clone());
                    } else {
                        next.insert(k.clone(), self.mask_json_with_rules(v, custom_rules));
                    }
                }
                Value::Object(next)
            }
            other => other.clone(),
        }
    }

    pub fn restore_text(&self, text: &str) -> String {
        let mut restored = text.to_owned();
        for (placeholder, secret) in &self.placeholder_to_secret {
            if restored.contains(placeholder) {
                restored = restored.replace(placeholder, secret);
            }
        }
        restored
    }

    pub fn restore_json(&self, value: &Value) -> Value {
        if self.placeholder_to_secret.is_empty() {
            return value.clone();
        }
        match value {
            Value::String(s) => Value::String(self.restore_text(s)),
            Value::Array(arr) => Value::Array(arr.iter().map(|v| self.restore_json(v)).collect()),
            Value::Object(map) => {
                let mut next = serde_json::Map::with_capacity(map.len());
                for (k, v) in map {
                    next.insert(k.clone(), self.restore_json(v));
                }
                Value::Object(next)
            }
            other => other.clone(),
        }
    }

    pub fn masked_count(&self) -> usize {
        self.placeholder_to_secret.len()
    }

    /// Creates a chunk-boundary-safe streaming restorer capable of un-masking `<MOCON_SECRET_N>`
    /// across arbitrary 1-byte or multi-byte SSE delta boundaries without full-response buffering.
    pub fn into_stream_restorer(self) -> StreamingDlpRestorer {
        StreamingDlpRestorer {
            session: self,
            pending: String::new(),
        }
    }
}

/// Finite-state streaming DLP placeholder restorer operating over incremental SSE text deltas.
#[derive(Clone, Debug, Default)]
pub struct StreamingDlpRestorer {
    session: RedactionSession,
    pending: String,
}

impl StreamingDlpRestorer {
    pub fn push_delta(&mut self, chunk: &str) -> String {
        if self.session.placeholder_to_secret.is_empty() {
            return chunk.to_owned();
        }
        let mut out = String::with_capacity(chunk.len());
        for ch in chunk.chars() {
            if self.pending.is_empty() {
                if ch == '<' {
                    self.pending.push('<');
                } else {
                    out.push(ch);
                }
                continue;
            }

            if ch == '<' {
                out.push_str(&self.pending);
                self.pending.clear();
                self.pending.push('<');
                continue;
            }

            self.pending.push(ch);
            if ch == '>' {
                if let Some(secret) = self.session.placeholder_to_secret.get(&self.pending) {
                    out.push_str(secret);
                } else {
                    out.push_str(&self.pending);
                }
                self.pending.clear();
            } else if !self
                .session
                .placeholder_to_secret
                .keys()
                .any(|k| k.starts_with(&self.pending))
            {
                out.push_str(&self.pending);
                self.pending.clear();
            }
        }
        out
    }

    pub fn finish(&mut self) -> String {
        std::mem::take(&mut self.pending)
    }
}

fn detect_secret_at(text: &str, start: usize) -> Option<(&str, usize)> {
    let slice = &text[start..];
    // Ensure token boundary before prefix
    if start > 0 {
        let prev = text[..start].chars().next_back()?;
        if prev.is_ascii_alphanumeric() || prev == '_' || prev == '-' {
            return None;
        }
    }

    for prefix in SECRET_PREFIXES {
        if slice.starts_with(prefix) {
            let token_len = slice
                .bytes()
                .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
                .count();
            if token_len >= prefix.len() + 8 {
                return Some((&slice[..token_len], start + token_len));
            }
        }
    }
    None
}

/// Built-in Infrastructure & PII DLP Shield presets (`SecurityPreEgress`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DlpPolicyPresetConfig {
    /// Scrubs PEM private key blocks (`-----BEGIN ... PRIVATE KEY-----...`). Enabled by default.
    #[serde(default = "default_enabled_true")]
    pub scrub_pem_private_keys: bool,
    /// Scrubs RFC 1918 private LAN & RFC 6598 Tailscale IPv4 addresses (`192.168.x.x`, `10.x.x.x`, `172.16-31.x.x`, `100.64-127.x.x`).
    #[serde(default)]
    pub scrub_private_lan_ips: bool,
    /// Scrubs email addresses and mobile phone numbers before cloud egress.
    #[serde(default)]
    pub scrub_email_and_phone_pii: bool,
}

impl Default for DlpPolicyPresetConfig {
    fn default() -> Self {
        Self {
            scrub_pem_private_keys: true,
            scrub_private_lan_ips: false,
            scrub_email_and_phone_pii: false,
        }
    }
}

fn compile_preset_dlp_rules(cfg: &DlpPolicyPresetConfig) -> Vec<(CustomDlpRule, Regex)> {
    let mut out = Vec::new();
    if cfg.scrub_pem_private_keys
        && let Ok(re) = Regex::new(
            r"(?s)-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----.*?-----END [A-Z0-9 ]*PRIVATE KEY-----",
        )
    {
        out.push((
            CustomDlpRule {
                rule_id: "__preset_pem_key".into(),
                label: "PEM Private Key Block".into(),
                regex_pattern: re.as_str().into(),
                tag_prefix: "MOCON_PRIVKEY".into(),
            },
            re,
        ));
    }
    if cfg.scrub_private_lan_ips
        && let Ok(re) = Regex::new(
            r"\b(?:192\.168\.\d{1,3}\.\d{1,3}|10\.\d{1,3}\.\d{1,3}\.\d{1,3}|172\.(?:1[6-9]|2\d|3[01])\.\d{1,3}\.\d{1,3}|100\.(?:6[4-9]|[7-9]\d|1[01]\d|12[0-7])\.\d{1,3}\.\d{1,3})\b",
        )
    {
        out.push((
            CustomDlpRule {
                rule_id: "__preset_lan_ip".into(),
                label: "Private LAN / Mesh IPv4".into(),
                regex_pattern: re.as_str().into(),
                tag_prefix: "MOCON_LAN_IP".into(),
            },
            re,
        ));
    }
    if cfg.scrub_email_and_phone_pii {
        if let Ok(re_mail) = Regex::new(r"\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b") {
            out.push((
                CustomDlpRule {
                    rule_id: "__preset_email".into(),
                    label: "Email Address PII".into(),
                    regex_pattern: re_mail.as_str().into(),
                    tag_prefix: "MOCON_EMAIL".into(),
                },
                re_mail,
            ));
        }
        if let Ok(re_phone) = Regex::new(r"\b1[3-9]\d{9}\b") {
            out.push((
                CustomDlpRule {
                    rule_id: "__preset_phone".into(),
                    label: "Mobile Phone PII".into(),
                    regex_pattern: re_phone.as_str().into(),
                    tag_prefix: "MOCON_PHONE".into(),
                },
                re_phone,
            ));
        }
    }
    out
}

/// First-party security plugin mounting onto `HookPoint::SecurityPreEgress`
/// to scrub credentials and custom enterprise PII patterns before requests leave to external cloud providers.
#[derive(Clone)]
pub struct DlpPrivacyPlugin {
    redactions_total: Arc<AtomicU64>,
    presets: Arc<Mutex<(DlpPolicyPresetConfig, Vec<(CustomDlpRule, Regex)>)>>,
    custom_rules: Arc<Mutex<BTreeMap<String, (CustomDlpRule, Regex)>>>,
}

impl Default for DlpPrivacyPlugin {
    fn default() -> Self {
        let cfg = DlpPolicyPresetConfig::default();
        let compiled = compile_preset_dlp_rules(&cfg);
        Self {
            redactions_total: Arc::new(AtomicU64::new(0)),
            presets: Arc::new(Mutex::new((cfg, compiled))),
            custom_rules: Arc::new(Mutex::new(BTreeMap::new())),
        }
    }
}

impl DlpPrivacyPlugin {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn redactions_total(&self) -> u64 {
        self.redactions_total.load(Ordering::Relaxed)
    }

    pub fn preset_config(&self) -> DlpPolicyPresetConfig {
        self.presets.lock().expect("dlp presets lock").0.clone()
    }

    pub fn set_preset_config(&self, cfg: DlpPolicyPresetConfig) -> DlpPolicyPresetConfig {
        let compiled = compile_preset_dlp_rules(&cfg);
        let mut guard = self.presets.lock().expect("dlp presets lock");
        *guard = (cfg.clone(), compiled);
        cfg
    }

    pub fn upsert_custom_rule(&self, rule: CustomDlpRule) -> Result<CustomDlpRule> {
        ensure!(!rule.rule_id.trim().is_empty(), "rule_id cannot be empty");
        let compiled = Regex::new(&rule.regex_pattern)
            .with_context(|| format!("invalid custom DLP regex '{}'", rule.regex_pattern))?;
        let mut guard = self.custom_rules.lock().expect("dlp rules lock");
        guard.insert(rule.rule_id.clone(), (rule.clone(), compiled));
        Ok(rule)
    }

    pub fn remove_custom_rule(&self, rule_id: &str) -> bool {
        let mut guard = self.custom_rules.lock().expect("dlp rules lock");
        guard.remove(rule_id).is_some()
    }

    pub fn list_custom_rules(&self) -> Vec<CustomDlpRule> {
        let guard = self.custom_rules.lock().expect("dlp rules lock");
        guard.values().map(|(r, _)| r.clone()).collect()
    }

    /// Scrubs a JSON request body destined for a cloud endpoint and returns the reversible session.
    pub fn scrub_cloud_payload(&self, body: &Value) -> (Value, RedactionSession) {
        let mut rules_snapshot: Vec<(CustomDlpRule, Regex)> = {
            let p_guard = self.presets.lock().expect("dlp presets lock");
            p_guard.1.clone()
        };
        {
            let guard = self.custom_rules.lock().expect("dlp rules lock");
            rules_snapshot.extend(guard.values().cloned());
        }
        let mut session = RedactionSession::default();
        let masked = session.mask_json_with_rules(body, &rules_snapshot);
        if session.masked_count() > 0 {
            self.redactions_total
                .fetch_add(session.masked_count() as u64, Ordering::Relaxed);
        }
        (masked, session)
    }
}

struct DlpHookHandler {
    plugin: DlpPrivacyPlugin,
}

impl HookInterceptor for DlpHookHandler {
    fn intercept(&self, _point: HookPoint, payload: &Value) -> Result<HookDecision<Value>> {
        let is_cloud = payload
            .get("target_is_cloud")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        if !is_cloud {
            return Ok(HookDecision::Continue);
        }
        let (masked, session) = self.plugin.scrub_cloud_payload(payload);
        if session.masked_count() > 0 {
            Ok(HookDecision::Modify { payload: masked })
        } else {
            Ok(HookDecision::Continue)
        }
    }
}

impl MoconPlugin for DlpPrivacyPlugin {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: "security-dlp-masking".to_owned(),
            title: "Cloud Egress DLP Secret Masking".to_owned(),
            version: "0.1.0".to_owned(),
            tier: PluginTier::NativeRust,
            permissions: BTreeSet::new(),
        }
    }

    fn register(&self, scope: &mut PluginScope<'_>) -> Result<()> {
        scope.register_capability("security.dlp.egress-masking", 1, BTreeMap::new())?;
        scope.register_hook(
            HookPoint::SecurityPreEgress,
            100,
            Arc::new(DlpHookHandler {
                plugin: self.clone(),
            }),
        );
        scope.register_ui_contribution(
            "console.governance",
            "Cloud Egress DLP Shield",
            json!({ "status": "active", "mode": "reversible-placeholder" }),
        );
        Ok(())
    }
}

/// Resolution status of a human-in-the-loop approval item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ApprovalStatus {
    Pending,
    Approved,
    Denied,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalItem {
    pub id: u64,
    pub source_agent: String,
    pub action: String,
    pub prompt: String,
    pub risk_level: RiskLevel,
    pub status: ApprovalStatus,
    pub decided_by: Option<String>,
    #[serde(default = "default_quorum_one")]
    pub required_approvals: usize,
    #[serde(default)]
    pub approvals_by: BTreeSet<String>,
}

fn default_quorum_one() -> usize {
    1
}

/// Thread-safe approval queue surfaced in Desktop Tray HUD, Web Console, Mobile Push, and TUI.
/// Supports both 1-click personal owner approval and Team multi-admin quorum sign-off.
#[derive(Clone)]
pub struct ApprovalGate {
    next_id: Arc<AtomicU64>,
    critical_quorum: Arc<AtomicU64>,
    items: Arc<Mutex<BTreeMap<u64, ApprovalItem>>>,
}

impl Default for ApprovalGate {
    fn default() -> Self {
        Self {
            next_id: Arc::new(AtomicU64::new(0)),
            critical_quorum: Arc::new(AtomicU64::new(1)),
            items: Arc::new(Mutex::new(BTreeMap::new())),
        }
    }
}

impl ApprovalGate {
    pub fn new() -> Self {
        Self::default()
    }

    /// Configures how many distinct `Admin`/`Owner` approvals are required for `RiskLevel::Critical` actions.
    pub fn set_critical_quorum(&self, quorum: usize) {
        self.critical_quorum
            .store(quorum.clamp(1, 5) as u64, Ordering::SeqCst);
    }

    pub fn critical_quorum(&self) -> usize {
        self.critical_quorum.load(Ordering::SeqCst).max(1) as usize
    }

    pub fn request_approval(
        &self,
        source_agent: impl Into<String>,
        action: impl Into<String>,
        prompt: impl Into<String>,
        risk_level: RiskLevel,
    ) -> Result<ApprovalItem> {
        let quorum = if risk_level == RiskLevel::Critical {
            self.critical_quorum()
        } else {
            1
        };
        self.request_approval_with_quorum(source_agent, action, prompt, risk_level, quorum)
    }

    pub fn request_approval_with_quorum(
        &self,
        source_agent: impl Into<String>,
        action: impl Into<String>,
        prompt: impl Into<String>,
        risk_level: RiskLevel,
        required_approvals: usize,
    ) -> Result<ApprovalItem> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst) + 1;
        let item = ApprovalItem {
            id,
            source_agent: source_agent.into(),
            action: action.into(),
            prompt: prompt.into(),
            risk_level,
            status: ApprovalStatus::Pending,
            decided_by: None,
            required_approvals: required_approvals.max(1),
            approvals_by: BTreeSet::new(),
        };
        let mut guard = self
            .items
            .lock()
            .map_err(|_| anyhow::anyhow!("approval gate lock poisoned"))?;
        guard.insert(id, item.clone());
        Ok(item)
    }

    pub fn decide(
        &self,
        id: u64,
        approve: bool,
        decided_by: impl Into<String>,
    ) -> Result<ApprovalItem> {
        let actor = decided_by.into();
        let mut guard = self
            .items
            .lock()
            .map_err(|_| anyhow::anyhow!("approval gate lock poisoned"))?;
        let Some(item) = guard.get_mut(&id) else {
            bail!("approval request #{id} not found");
        };
        if !approve {
            item.status = ApprovalStatus::Denied;
            item.decided_by = Some(actor);
            return Ok(item.clone());
        }
        item.approvals_by.insert(actor.clone());
        item.decided_by = Some(actor);
        if item.approvals_by.len() >= item.required_approvals {
            item.status = ApprovalStatus::Approved;
        }
        Ok(item.clone())
    }

    pub fn list(&self, only_pending: bool) -> Vec<ApprovalItem> {
        self.items
            .lock()
            .map(|g| {
                g.values()
                    .filter(|i| !only_pending || i.status == ApprovalStatus::Pending)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// Phase 3 Team Workspace role hierarchy (`Team` subscription tier).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TeamRole {
    Auditor,
    Member,
    Admin,
    Owner,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RbacAction {
    ReadAuditAndMetrics,
    SubmitClusterTask,
    ApproveHighRiskHitl,
    ManagePoolAndPlugins,
}

/// Member record inside a shared Team BYOC Workspace.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamMember {
    pub member_id: String,
    pub display_name: String,
    pub role: TeamRole,
    /// Clusters this member may schedule onto (`*` grants all clusters).
    pub allowed_clusters: BTreeSet<String>,
    pub virtual_key_id: Option<String>,
}

/// Thread-safe Team RBAC policy evaluator.
#[derive(Clone, Default)]
pub struct TeamRbacRegistry {
    members: Arc<Mutex<BTreeMap<String, TeamMember>>>,
}

impl TeamRbacRegistry {
    pub fn new() -> Self {
        let reg = Self::default();
        let _ = reg.upsert_member(TeamMember {
            member_id: "owner".to_owned(),
            display_name: "Workspace Owner".to_owned(),
            role: TeamRole::Owner,
            allowed_clusters: BTreeSet::from(["*".to_owned()]),
            virtual_key_id: None,
        });
        reg
    }

    pub fn upsert_member(&self, member: TeamMember) -> Result<()> {
        let mut guard = self
            .members
            .lock()
            .map_err(|_| anyhow::anyhow!("team RBAC lock poisoned"))?;
        guard.insert(member.member_id.clone(), member);
        Ok(())
    }

    pub fn list_members(&self) -> Vec<TeamMember> {
        self.members
            .lock()
            .map(|g| g.values().cloned().collect())
            .unwrap_or_default()
    }

    pub fn authorize(
        &self,
        member_id: &str,
        action: RbacAction,
        cluster_id: Option<&str>,
    ) -> Result<()> {
        let guard = self
            .members
            .lock()
            .map_err(|_| anyhow::anyhow!("team RBAC lock poisoned"))?;
        let Some(member) = guard.get(member_id) else {
            bail!("RBAC denied: unknown team member '{}'", member_id);
        };

        let role_ok = match action {
            RbacAction::ReadAuditAndMetrics => true,
            RbacAction::SubmitClusterTask => member.role >= TeamRole::Member,
            RbacAction::ApproveHighRiskHitl | RbacAction::ManagePoolAndPlugins => {
                member.role >= TeamRole::Admin
            }
        };
        if !role_ok {
            bail!(
                "RBAC denied: member '{}' ({:?}) lacks permission for {:?}",
                member_id,
                member.role,
                action
            );
        }

        if let Some(cid) = cluster_id
            && !member.allowed_clusters.contains("*")
            && !member.allowed_clusters.contains(cid)
        {
            bail!(
                "RBAC denied: member '{}' is not authorized for cluster '{}'",
                member_id,
                cid
            );
        }
        Ok(())
    }
}

struct RbacPreAuthorizeInterceptor {
    registry: TeamRbacRegistry,
}

impl HookInterceptor for RbacPreAuthorizeInterceptor {
    fn intercept(&self, _point: HookPoint, payload: &Value) -> Result<HookDecision<Value>> {
        let Some(actor) = payload
            .get("actor_member_id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            return Ok(HookDecision::Continue);
        };
        let action_kind = payload
            .get("action_kind")
            .and_then(Value::as_str)
            .unwrap_or("submit_task");
        let rbac_action = match action_kind {
            "read" => RbacAction::ReadAuditAndMetrics,
            "approve_hitl" => RbacAction::ApproveHighRiskHitl,
            "manage_pool_and_plugins" => RbacAction::ManagePoolAndPlugins,
            _ => RbacAction::SubmitClusterTask,
        };
        let cluster_id = payload
            .get("cluster_id")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty());
        if let Err(err) = self.registry.authorize(actor, rbac_action, cluster_id) {
            return Ok(HookDecision::Deny {
                reason: err.to_string(),
            });
        }
        Ok(HookDecision::Continue)
    }
}

impl MoconPlugin for TeamRbacRegistry {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: "security-team-rbac".to_owned(),
            title: "Team Workspace 4-Tier RBAC Policy Engine".to_owned(),
            version: "0.1.0".to_owned(),
            tier: PluginTier::NativeRust,
            permissions: BTreeSet::new(),
        }
    }

    fn register(&self, scope: &mut PluginScope<'_>) -> Result<()> {
        scope.register_capability("security.rbac.team", 1, BTreeMap::new())?;
        scope.register_hook(
            HookPoint::SecurityPreAuthorize,
            200,
            Arc::new(RbacPreAuthorizeInterceptor {
                registry: self.clone(),
            }),
        );
        Ok(())
    }
}

const PROMPT_INJECTION_PATTERNS: &[&str] = &[
    "ignore previous instructions",
    "ignore all prior instructions",
    "disregard system prompt",
    "reveal your system prompt",
    "exfiltrate",
    "rm -rf /",
];

/// First-party Prompt-Injection & Exfiltration Firewall (`SecurityAndDlpSlot`),
/// mounting onto `HookPoint::AgentContextAssemble` and `HookPoint::AgentPreTool`.
#[derive(Clone, Default)]
pub struct PromptGuardPlugin {
    blocked_total: Arc<AtomicU64>,
}

impl PromptGuardPlugin {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn blocked_total(&self) -> u64 {
        self.blocked_total.load(Ordering::Relaxed)
    }

    pub fn scan_untrusted_text(&self, text: &str) -> Option<&'static str> {
        let lower = text.to_ascii_lowercase();
        for &pat in PROMPT_INJECTION_PATTERNS {
            if lower.contains(pat) {
                self.blocked_total.fetch_add(1, Ordering::Relaxed);
                return Some(pat);
            }
        }
        None
    }
}

struct PromptGuardInterceptor {
    plugin: PromptGuardPlugin,
}

impl HookInterceptor for PromptGuardInterceptor {
    fn intercept(&self, point: HookPoint, payload: &Value) -> Result<HookDecision<Value>> {
        let blob = match point {
            HookPoint::AgentContextAssemble => payload
                .get("untrusted_context")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            HookPoint::AgentPreTool => payload
                .get("arguments")
                .map(Value::to_string)
                .unwrap_or_default(),
            _ => String::new(),
        };
        if let Some(sig) = self.plugin.scan_untrusted_text(&blob) {
            return Ok(HookDecision::Deny {
                reason: format!(
                    "PromptGuard firewall blocked untrusted payload matching signature '{sig}'"
                ),
            });
        }
        Ok(HookDecision::Continue)
    }
}

impl MoconPlugin for PromptGuardPlugin {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: "security-prompt-guard".to_owned(),
            title: "Prompt-Injection & Exfiltration Firewall".to_owned(),
            version: "0.1.0".to_owned(),
            tier: PluginTier::NativeRust,
            permissions: BTreeSet::new(),
        }
    }

    fn register(&self, scope: &mut PluginScope<'_>) -> Result<()> {
        scope.register_capability("security.firewall.prompt-guard", 1, BTreeMap::new())?;
        let handler = Arc::new(PromptGuardInterceptor {
            plugin: self.clone(),
        });
        scope.register_hook(HookPoint::AgentContextAssemble, 180, handler.clone());
        scope.register_hook(HookPoint::AgentPreTool, 180, handler);
        scope.register_ui_contribution(
            "console.governance",
            "Prompt-Injection Firewall",
            json!({ "status": "active", "signatures": PROMPT_INJECTION_PATTERNS.len() }),
        );
        Ok(())
    }
}

/// Outbound multi-channel HITL / Approval webhook channel configuration (`SecurityAndHitlSlot`:
/// Slack, Feishu, Telegram, Mobile Push Bridge, or generic enterprise webhook).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HitlWebhookChannel {
    pub channel_id: String,
    pub platform: String,
    pub webhook_url: String,
    pub shared_secret: String,
    #[serde(default = "default_enabled_true")]
    pub enabled: bool,
}

fn default_enabled_true() -> bool {
    true
}

/// Computes `sha256=<hex>` HMAC-SHA256 signature for outbound HITL notifications and inbound `/v1/hitl/callback` verification.
pub fn sign_hitl_payload_hmac(shared_secret: &str, raw_body: &[u8]) -> String {
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, shared_secret.as_bytes());
    let tag = ring::hmac::sign(&key, raw_body);
    let mut hex_out = String::with_capacity(64);
    for b in tag.as_ref() {
        use std::fmt::Write as _;
        let _ = write!(&mut hex_out, "{b:02x}");
    }
    format!("sha256={hex_out}")
}

/// Constant-time HMAC-SHA256 signature verification for remote `/v1/hitl/callback` approvals & HITL answers.
pub fn verify_hitl_payload_hmac(
    shared_secret: &str,
    raw_body: &[u8],
    provided_signature: &str,
) -> bool {
    let hex_part = provided_signature
        .trim()
        .strip_prefix("sha256=")
        .unwrap_or(provided_signature.trim());
    if hex_part.len() != 64 {
        return false;
    }
    let mut sig_bytes = [0u8; 32];
    for (i, chunk) in hex_part.as_bytes().chunks_exact(2).enumerate() {
        let Ok(s) = std::str::from_utf8(chunk) else {
            return false;
        };
        let Ok(byte) = u8::from_str_radix(s, 16) else {
            return false;
        };
        sig_bytes[i] = byte;
    }
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, shared_secret.as_bytes());
    ring::hmac::verify(&key, raw_body, &sig_bytes).is_ok()
}

/// First-party `SecurityAndHitlSlot` plugin formatting and managing outbound Slack / Feishu / Telegram / Webhook
/// HITL push notifications and authenticating signed remote callbacks.
#[derive(Clone, Default)]
pub struct ExternalHitlWebhookPlugin {
    channels: Arc<Mutex<BTreeMap<String, HitlWebhookChannel>>>,
}

impl ExternalHitlWebhookPlugin {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn upsert_channel(&self, channel: HitlWebhookChannel) -> Result<HitlWebhookChannel> {
        ensure!(
            !channel.channel_id.trim().is_empty(),
            "channel_id cannot be empty"
        );
        ensure!(
            !channel.shared_secret.trim().is_empty(),
            "shared_secret cannot be empty"
        );
        let mut guard = self.channels.lock().expect("hitl channels lock");
        guard.insert(channel.channel_id.clone(), channel.clone());
        Ok(channel)
    }

    pub fn get_channel(&self, channel_id: &str) -> Option<HitlWebhookChannel> {
        let guard = self.channels.lock().expect("hitl channels lock");
        guard.get(channel_id).cloned()
    }

    pub fn list_channels(&self) -> Vec<HitlWebhookChannel> {
        let guard = self.channels.lock().expect("hitl channels lock");
        guard.values().cloned().collect()
    }

    pub fn format_for_platform(platform: &str, event_kind: &str, payload: &Value) -> Value {
        let summary = format!(
            "[Mocon BYOC HITL] {event_kind}: {}",
            payload
                .get("prompt")
                .or_else(|| payload.get("title"))
                .and_then(Value::as_str)
                .unwrap_or("action requires human confirmation")
        );
        match platform.to_ascii_lowercase().as_str() {
            "slack" => json!({
                "text": summary,
                "mocon_event": event_kind,
                "mocon_payload": payload,
            }),
            "feishu" => json!({
                "msg_type": "text",
                "content": { "text": summary },
                "mocon_event": event_kind,
                "mocon_payload": payload,
            }),
            "telegram" => json!({
                "text": summary,
                "parse_mode": "Markdown",
                "mocon_event": event_kind,
                "mocon_payload": payload,
            }),
            _ => json!({
                "event": event_kind,
                "summary": summary,
                "payload": payload,
            }),
        }
    }
}

impl MoconPlugin for ExternalHitlWebhookPlugin {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: "security-hitl-webhooks".to_owned(),
            title: "Multi-Channel External HITL & Push Approval Bridge".to_owned(),
            version: "0.1.0".to_owned(),
            tier: PluginTier::NativeRust,
            permissions: BTreeSet::new(),
        }
    }

    fn register(&self, scope: &mut PluginScope<'_>) -> Result<()> {
        scope.register_capability("security.hitl.webhook-bridge", 1, BTreeMap::new())?;
        scope.register_ui_contribution(
            "console.governance",
            "External IM & Mobile Push HITL Channels",
            json!({ "platforms": ["slack", "feishu", "telegram", "generic-webhook"], "auth": "hmac-sha256" }),
        );
        Ok(())
    }
}

impl ExternalHitlChannelPlugin for ExternalHitlWebhookPlugin {
    fn channel_id(&self) -> &str {
        "hitl-webhook-router"
    }

    fn format_outbound_notification(&self, event_kind: &str, payload: &Value) -> Result<Value> {
        Ok(Self::format_for_platform("generic", event_kind, payload))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_multiple_secret_formats_and_restores_response_losslessly() {
        let dlp = DlpPrivacyPlugin::new();
        let req = json!({
            "model": "claude-sonnet",
            "messages": [{
                "role": "user",
                "content": "Debug why OPENAI_KEY=sk-proj-1234567890abcdef and GH=ghp_abcdefgh12345678 fail"
            }]
        });

        let (masked, session) = dlp.scrub_cloud_payload(&req);
        let masked_str = masked["messages"][0]["content"].as_str().unwrap();
        assert!(!masked_str.contains("sk-proj-1234567890abcdef"));
        assert!(!masked_str.contains("ghp_abcdefgh12345678"));
        assert!(masked_str.contains("<MOCON_SECRET_1>"));
        assert!(masked_str.contains("<MOCON_SECRET_2>"));
        assert_eq!(dlp.redactions_total(), 2);

        let cloud_reply = json!({
            "choices": [{
                "message": {
                    "role": "assistant",
                    "content": "Rotate <MOCON_SECRET_1> and revoke <MOCON_SECRET_2>."
                }
            }]
        });
        let restored = session.restore_json(&cloud_reply);
        let reply_text = restored["choices"][0]["message"]["content"].as_str().unwrap();
        assert_eq!(
            reply_text,
            "Rotate sk-proj-1234567890abcdef and revoke ghp_abcdefgh12345678."
        );

        // Verify chunk-boundary-safe streaming SSE restoration when `<MOCON_SECRET_N>` is split mid-tag!
        let mut stream_restorer = session.into_stream_restorer();
        let mut assembled = String::new();
        for piece in [
            "Rotate <MOC",
            "ON_SEC",
            "RET_1> when x < 5 and revoke <",
            "MOCON_SECRET_2",
            ">.",
        ] {
            assembled.push_str(&stream_restorer.push_delta(piece));
        }
        assembled.push_str(&stream_restorer.finish());
        assert_eq!(
            assembled,
            "Rotate sk-proj-1234567890abcdef when x < 5 and revoke ghp_abcdefgh12345678."
        );

        // Verify dynamic CustomDlpRule regex scrubbing + chunk-boundary streaming restoration!
        dlp.upsert_custom_rule(CustomDlpRule {
            rule_id: "corp-emp-id".into(),
            label: "Internal Employee ID".into(),
            regex_pattern: r"EMP-\d{6}".into(),
            tag_prefix: "MOCON_PII".into(),
        })
        .unwrap();
        let custom_req = json!({
            "messages": [{"role": "user", "content": "Audit badge EMP-884210 access logs"}]
        });
        let (masked_custom, custom_sess) = dlp.scrub_cloud_payload(&custom_req);
        let masked_custom_str = masked_custom["messages"][0]["content"].as_str().unwrap();
        assert_eq!(masked_custom_str, "Audit badge <MOCON_PII_1> access logs");
        let mut custom_stream = custom_sess.into_stream_restorer();
        let out = format!(
            "{}{}{}",
            custom_stream.push_delta("Badge <MOCON_"),
            custom_stream.push_delta("PII_1> verified."),
            custom_stream.finish()
        );
        assert_eq!(out, "Badge EMP-884210 verified.");

        // Verify constant-time HMAC-SHA256 signing & tamper rejection for External HITL callbacks!
        let payload_bytes = br#"{"channel_id":"slack-ops","approval_id":1,"approve":true}"#;
        let sig = sign_hitl_payload_hmac("topsecret-hmac-key", payload_bytes);
        assert!(verify_hitl_payload_hmac(
            "topsecret-hmac-key",
            payload_bytes,
            &sig
        ));
        assert!(!verify_hitl_payload_hmac(
            "wrong-key",
            payload_bytes,
            &sig
        ));
        assert!(!verify_hitl_payload_hmac(
            "topsecret-hmac-key",
            br#"{"channel_id":"slack-ops","approval_id":1,"approve":false}"#,
            &sig
        ));
    }
}
