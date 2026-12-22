//! Magpie-inspired 3-tier hybrid compute & subscription waterfall router,
//! scoped virtual keys, sticky prompt-cache affinity, and visual routing replay ledger.

use anyhow::{Context, Result, bail, ensure};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use mocon_protocol::{ComputeLocation, ModelCapabilities, RoutingProfile};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::Arc,
};

/// Extension Slot Contract (`RoutingPolicySlot`): Custom developer-authored candidate scoring & veto policy.
pub trait RoutingPolicyEvaluator: Send + Sync {
    fn policy_id(&self) -> &str;

    /// Evaluates an eligible candidate member.
    /// Returns `Ok(priority_bonus)` (higher bonus sorts earlier) or `Err(veto_reason)` to exclude it.
    fn evaluate_candidate(
        &self,
        member: &PoolMember,
        req: &RouteRequest<'_>,
    ) -> std::result::Result<i64, String>;
}

/// Built-in pluggable `RoutingPolicySlot` implementation prioritizing zero-marginal-cost Homelab/NAS
/// nodes for background & batch workloads (optionally blocking paid BYOK overflow).
#[derive(Clone, Debug)]
pub struct HomelabBatchRoutingPolicy {
    pub id: String,
    pub block_paid_byok: bool,
    pub homelab_priority_bonus: i64,
}

impl Default for HomelabBatchRoutingPolicy {
    fn default() -> Self {
        Self {
            id: "off-peak-homelab-batch".to_owned(),
            block_paid_byok: true,
            homelab_priority_bonus: 10_000,
        }
    }
}

impl RoutingPolicyEvaluator for HomelabBatchRoutingPolicy {
    fn policy_id(&self) -> &str {
        &self.id
    }

    fn evaluate_candidate(
        &self,
        member: &PoolMember,
        _req: &RouteRequest<'_>,
    ) -> std::result::Result<i64, String> {
        if self.block_paid_byok && member.tier == PoolTier::PayPerTokenByok {
            return Err("blocked paid BYOK overflow during Homelab batch window".to_owned());
        }
        if member.tier == PoolTier::LocalZeroCost {
            Ok(self.homelab_priority_bonus)
        } else {
            Ok(0)
        }
    }
}

/// BYOC Cluster Commercial Subscription Tiers (`Free` / `Pro $12` / `Advanced $24` / `Team $79+`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ClusterPlanTier {
    #[default]
    Free,
    Pro,
    Advanced,
    Team,
}

/// Controls whether commercial cluster tier gates are informational (self-hosted MIT open-core default)
/// or strictly enforced (managed SaaS / commercial cluster workspace).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EntitlementEnforcementMode {
    #[default]
    OpenCorePermissive,
    CommercialStrict,
}

/// Ed25519 issuer keypair used to sign Mullvad-style accountless [`AnonymousEntitlementClaims`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntitlementIssuerKeypair {
    pub issuer_id: String,
    pub public_key_b64: String,
    pub pkcs8_der_b64: String,
}

/// Built-in official `agentex.cc` Ed25519 root issuer identity & 32-byte public key.
/// Embedded in the binary so local DB tampering or untrusted keys cannot forge Hub licenses.
pub const OFFICIAL_AGENTEX_LICENSE_ISSUER_ID: &str = "agentex.cc-official-v1";
pub const OFFICIAL_AGENTEX_LICENSE_PUBKEY_B64: &str =
    "R5WIV8OTh9Mc7IEqXbHPMmr0M3rnD13gHEUT72Qccys";

/// Zero-identity Mullvad-style anonymous subscription claims (`ment_<claims_b64>.<ed25519_sig_b64>`).
/// Carries tier/seat/bandwidth quota, optional Hub node binding (bare-metal/VM/container safe), & expiration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnonymousEntitlementClaims {
    /// Random 16-digit voucher or license ID formatted `"NNNN-NNNN-NNNN-NNNN"` or `"LIC-..."`.
    pub anonymous_voucher_id: String,
    pub issuer_id: String,
    pub tier: ClusterPlanTier,
    pub included_seats: u32,
    pub monthly_relay_bandwidth_gib: u32,
    pub issued_at_epoch_secs: u64,
    pub expires_at_epoch_secs: u64,
    #[serde(default)]
    pub hub_fingerprint: Option<String>,
    #[serde(default)]
    pub endpoint_id_base58: Option<String>,
    #[serde(default)]
    pub hub_name: Option<String>,
    #[serde(default)]
    pub environment_type: Option<String>,
    #[serde(default)]
    pub activation_seq: Option<u64>,
}

/// Offline `.agentex-license` file downloaded from `agentex.cc` and imported into an Agentex Hub.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubOfflineLicenseFile {
    pub format: String,
    #[serde(default)]
    pub license_id: Option<String>,
    #[serde(default)]
    pub tier: Option<ClusterPlanTier>,
    #[serde(default)]
    pub hub_fingerprint: Option<String>,
    #[serde(default)]
    pub environment_type: Option<String>,
    #[serde(default)]
    pub activation_seq: Option<u64>,
    pub token: String,
}

fn generate_16digit_voucher_id() -> Result<String> {
    let mut parts = Vec::with_capacity(4);
    for _ in 0..4 {
        let mut buf = [0u8; 4];
        getrandom::fill(&mut buf).map_err(|e| anyhow::anyhow!("RNG failure: {e}"))?;
        let val = u32::from_le_bytes(buf) % 10_000;
        parts.push(format!("{val:04}"));
    }
    Ok(parts.join("-"))
}

/// Generates an Ed25519 signing keypair for issuing offline-verifiable anonymous entitlement tokens.
pub fn generate_entitlement_issuer_keypair(
    issuer_id: impl Into<String>,
) -> Result<EntitlementIssuerKeypair> {
    use ring::{
        rand::SystemRandom,
        signature::{Ed25519KeyPair, KeyPair as _},
    };
    let rng = SystemRandom::new();
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng)
        .map_err(|_| anyhow::anyhow!("Ed25519 issuer keygen failed"))?;
    let kp = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref())
        .map_err(|_| anyhow::anyhow!("Ed25519 PKCS#8 parse failed"))?;
    Ok(EntitlementIssuerKeypair {
        issuer_id: issuer_id.into(),
        public_key_b64: URL_SAFE_NO_PAD.encode(kp.public_key().as_ref()),
        pkcs8_der_b64: URL_SAFE_NO_PAD.encode(pkcs8.as_ref()),
    })
}

/// Issues an Ed25519-signed accountless entitlement token (`ment_<claims_b64>.<sig_b64>`).
pub fn issue_anonymous_entitlement_token(
    issuer: &EntitlementIssuerKeypair,
    tier: ClusterPlanTier,
    included_seats: u32,
    monthly_relay_bandwidth_gib: u32,
    now_epoch_secs: u64,
    valid_days: u64,
) -> Result<(String, AnonymousEntitlementClaims)> {
    use ring::signature::Ed25519KeyPair;
    let pkcs8_bytes = URL_SAFE_NO_PAD
        .decode(issuer.pkcs8_der_b64.trim_end_matches('='))
        .context("invalid issuer pkcs8_der_b64")?;
    let kp = Ed25519KeyPair::from_pkcs8(&pkcs8_bytes)
        .map_err(|_| anyhow::anyhow!("invalid Ed25519 issuer private key"))?;

    let claims = AnonymousEntitlementClaims {
        anonymous_voucher_id: generate_16digit_voucher_id()?,
        issuer_id: issuer.issuer_id.clone(),
        tier,
        included_seats: included_seats.max(1),
        monthly_relay_bandwidth_gib,
        issued_at_epoch_secs: now_epoch_secs,
        expires_at_epoch_secs: now_epoch_secs.saturating_add(valid_days.max(1).saturating_mul(86_400)),
        hub_fingerprint: None,
        endpoint_id_base58: None,
        hub_name: None,
        environment_type: None,
        activation_seq: None,
    };
    let claims_b64 = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims)?);
    let signing_msg = format!("mocon-anon-entitlement-v1.{claims_b64}");
    let sig = kp.sign(signing_msg.as_bytes());
    let token = format!("ment_{claims_b64}.{}", URL_SAFE_NO_PAD.encode(sig.as_ref()));
    Ok((token, claims))
}

/// Offline-verifies an Ed25519-signed `ment_...` anonymous entitlement token against `trusted_issuer_pubkey_b64`.
pub fn verify_anonymous_entitlement_token(
    token: &str,
    trusted_issuer_pubkey_b64: &str,
    now_epoch_secs: u64,
) -> Result<AnonymousEntitlementClaims> {
    use ring::signature::{ED25519, UnparsedPublicKey};
    let body = token
        .trim()
        .strip_prefix("ment_")
        .context("anonymous entitlement token must start with 'ment_'")?;
    let (claims_b64, sig_b64) = body
        .split_once('.')
        .context("malformed anonymous entitlement token (expected 'ment_<claims>.<sig>')")?;

    let pubkey_bytes = URL_SAFE_NO_PAD
        .decode(trusted_issuer_pubkey_b64.trim().trim_end_matches('='))
        .context("invalid base64url trusted_issuer_pubkey_b64")?;
    let sig_bytes = URL_SAFE_NO_PAD
        .decode(sig_b64.trim_end_matches('='))
        .context("invalid base64url token signature")?;

    let signing_msg = format!("mocon-anon-entitlement-v1.{claims_b64}");
    let verifier = UnparsedPublicKey::new(&ED25519, pubkey_bytes);
    verifier
        .verify(signing_msg.as_bytes(), &sig_bytes)
        .map_err(|_| anyhow::anyhow!("Ed25519 signature verification failed on anonymous entitlement token"))?;

    let claims_bytes = URL_SAFE_NO_PAD
        .decode(claims_b64.trim_end_matches('='))
        .context("invalid base64url claims payload")?;
    let claims: AnonymousEntitlementClaims =
        serde_json::from_slice(&claims_bytes).context("invalid AnonymousEntitlementClaims JSON")?;
    ensure!(
        now_epoch_secs <= claims.expires_at_epoch_secs,
        "anonymous entitlement token '{}' expired at epoch {}",
        claims.anonymous_voucher_id,
        claims.expires_at_epoch_secs
    );
    Ok(claims)
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClusterEntitlementConfig {
    pub tier: ClusterPlanTier,
    pub enforcement: EntitlementEnforcementMode,
    #[serde(default = "default_seat_count")]
    pub active_seats: u32,
    #[serde(default)]
    pub trusted_issuer_pubkey_b64: Option<String>,
    #[serde(default)]
    pub active_anonymous_claims: Option<AnonymousEntitlementClaims>,
    #[serde(default)]
    pub active_license_token: Option<String>,
    #[serde(default)]
    pub last_activation_seq: u64,
}

fn default_seat_count() -> u32 {
    1
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClusterEntitlementSummary {
    pub tier: ClusterPlanTier,
    pub enforcement: EntitlementEnforcementMode,
    pub monthly_price_usd: u32,
    pub max_clusters: u32,
    pub included_seats: u32,
    pub active_seats: u32,
    pub zero_config_e2ee_relay: bool,
    pub mobile_push_approval: bool,
    pub multi_cluster_federation: bool,
    pub cloud_dlp_egress_gateway: bool,
    pub scheduled_and_webhook_automation: bool,
    pub team_rbac_and_quorum: bool,
    #[serde(default)]
    pub accountless_anonymous_voucher_id: Option<String>,
    #[serde(default)]
    pub entitlement_expires_at_epoch_secs: Option<u64>,
    #[serde(default)]
    pub monthly_relay_bandwidth_gib: u32,
}

impl ClusterEntitlementConfig {
    /// Verifies and activates a Mullvad-style Ed25519-signed anonymous entitlement token (`ment_...`)
    /// without linking any email, phone number, or personal account!
    pub fn activate_anonymous_token(
        &mut self,
        token: &str,
        now_epoch_secs: u64,
    ) -> Result<AnonymousEntitlementClaims> {
        let issuer_pk = self
            .trusted_issuer_pubkey_b64
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(OFFICIAL_AGENTEX_LICENSE_PUBKEY_B64);
        let claims = verify_anonymous_entitlement_token(token, issuer_pk, now_epoch_secs)?;
        self.tier = claims.tier;
        self.active_seats = self.active_seats.max(1);
        self.active_anonymous_claims = Some(claims.clone());
        self.active_license_token = Some(token.trim().to_owned());
        Ok(claims)
    }

    /// Hardened offline `.agentex-license` file activation:
    /// 1. Verifies Ed25519 signature against the built-in official `agentex.cc` public key
    ///    (or explicitly configured test/self-hosted issuer key).
    /// 2. Enforces Hub node fingerprint binding (persisted in `<data_dir>` so VMs & containers work).
    /// 3. Enforces monotonic `activation_seq` to prevent replaying older revoked/replaced files.
    pub fn activate_license_file_for_hub(
        &mut self,
        raw_file_or_token: &str,
        current_hub_fingerprint: &str,
        now_epoch_secs: u64,
    ) -> Result<AnonymousEntitlementClaims> {
        let trimmed = raw_file_or_token.trim();
        let token = if trimmed.starts_with('{') {
            let parsed: HubOfflineLicenseFile =
                serde_json::from_str(trimmed).context("invalid .agentex-license JSON file")?;
            ensure!(
                parsed.format == "agentex-hub-license-v1",
                "unsupported .agentex-license format '{}'",
                parsed.format
            );
            parsed.token
        } else {
            trimmed.to_owned()
        };

        let issuer_pk = self
            .trusted_issuer_pubkey_b64
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(OFFICIAL_AGENTEX_LICENSE_PUBKEY_B64);
        let claims = verify_anonymous_entitlement_token(&token, issuer_pk, now_epoch_secs)?;

        if let Some(ref bound_fp) = claims.hub_fingerprint
            && !bound_fp.trim().is_empty()
        {
            ensure!(
                bound_fp.trim() == current_hub_fingerprint.trim(),
                "this .agentex-license file is bound to another Hub node ('{}'), not this Hub ('{}'). Please re-activate on agentex.cc for this Hub.",
                bound_fp.trim(),
                current_hub_fingerprint.trim()
            );
        }

        if let Some(seq) = claims.activation_seq
            && let Some(prev) = &self.active_anonymous_claims
            && prev.anonymous_voucher_id == claims.anonymous_voucher_id
        {
            ensure!(
                seq >= self.last_activation_seq,
                "stale .agentex-license replay blocked (activation_seq {seq} < {})",
                self.last_activation_seq
            );
        }

        if let Some(seq) = claims.activation_seq {
            self.last_activation_seq = seq;
        }
        self.tier = claims.tier;
        self.active_seats = self.active_seats.max(1);
        self.active_anonymous_claims = Some(claims.clone());
        self.active_license_token = Some(token);
        Ok(claims)
    }

    /// Startup & runtime anti-tampering check: re-verifies the persisted Ed25519 signature & node binding.
    /// If SQLite `cluster_plan` was manually edited to elevate `tier` without a valid signature, resets to `Free`.
    pub fn verify_persisted_license_integrity(
        &mut self,
        current_hub_fingerprint: &str,
        now_epoch_secs: u64,
    ) -> bool {
        if self.tier == ClusterPlanTier::Free {
            return true;
        }
        let Some(ref token) = self.active_license_token else {
            if self.enforcement == EntitlementEnforcementMode::CommercialStrict {
                self.tier = ClusterPlanTier::Free;
                self.active_anonymous_claims = None;
                return false;
            }
            return true;
        };
        let issuer_pk = self
            .trusted_issuer_pubkey_b64
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(OFFICIAL_AGENTEX_LICENSE_PUBKEY_B64);
        match verify_anonymous_entitlement_token(token, issuer_pk, now_epoch_secs) {
            Ok(claims) => {
                if let Some(ref bound_fp) = claims.hub_fingerprint
                    && !bound_fp.trim().is_empty()
                    && bound_fp.trim() != current_hub_fingerprint.trim()
                {
                    self.tier = ClusterPlanTier::Free;
                    self.active_anonymous_claims = None;
                    return false;
                }
                self.tier = claims.tier;
                self.active_anonymous_claims = Some(claims);
                true
            }
            Err(_) => {
                self.tier = ClusterPlanTier::Free;
                self.active_anonymous_claims = None;
                false
            }
        }
    }

    pub fn summary(&self) -> ClusterEntitlementSummary {
        let voucher_id = self
            .active_anonymous_claims
            .as_ref()
            .map(|c| c.anonymous_voucher_id.clone());
        let expires_at = self
            .active_anonymous_claims
            .as_ref()
            .map(|c| c.expires_at_epoch_secs);
        let custom_bw = self
            .active_anonymous_claims
            .as_ref()
            .map(|c| c.monthly_relay_bandwidth_gib);
        let custom_seats = self
            .active_anonymous_claims
            .as_ref()
            .map(|c| c.included_seats);

        match self.tier {
            ClusterPlanTier::Free => ClusterEntitlementSummary {
                tier: self.tier,
                enforcement: self.enforcement,
                monthly_price_usd: 0,
                max_clusters: 1,
                included_seats: 1,
                active_seats: self.active_seats.max(1),
                zero_config_e2ee_relay: false,
                mobile_push_approval: false,
                multi_cluster_federation: false,
                cloud_dlp_egress_gateway: false,
                scheduled_and_webhook_automation: false,
                team_rbac_and_quorum: false,
                accountless_anonymous_voucher_id: voucher_id,
                entitlement_expires_at_epoch_secs: expires_at,
                monthly_relay_bandwidth_gib: custom_bw.unwrap_or(0),
            },
            ClusterPlanTier::Pro => ClusterEntitlementSummary {
                tier: self.tier,
                enforcement: self.enforcement,
                monthly_price_usd: 12,
                max_clusters: 1,
                included_seats: custom_seats.unwrap_or(1),
                active_seats: self.active_seats.max(1),
                zero_config_e2ee_relay: true,
                mobile_push_approval: true,
                multi_cluster_federation: false,
                cloud_dlp_egress_gateway: false,
                scheduled_and_webhook_automation: false,
                team_rbac_and_quorum: false,
                accountless_anonymous_voucher_id: voucher_id,
                entitlement_expires_at_epoch_secs: expires_at,
                monthly_relay_bandwidth_gib: custom_bw.unwrap_or(50),
            },
            ClusterPlanTier::Advanced => ClusterEntitlementSummary {
                tier: self.tier,
                enforcement: self.enforcement,
                monthly_price_usd: 24,
                max_clusters: 4,
                included_seats: custom_seats.unwrap_or(1),
                active_seats: self.active_seats.max(1),
                zero_config_e2ee_relay: true,
                mobile_push_approval: true,
                multi_cluster_federation: true,
                cloud_dlp_egress_gateway: true,
                scheduled_and_webhook_automation: true,
                team_rbac_and_quorum: false,
                accountless_anonymous_voucher_id: voucher_id,
                entitlement_expires_at_epoch_secs: expires_at,
                monthly_relay_bandwidth_gib: custom_bw.unwrap_or(200),
            },
            ClusterPlanTier::Team => ClusterEntitlementSummary {
                tier: self.tier,
                enforcement: self.enforcement,
                monthly_price_usd: 79,
                max_clusters: 16,
                included_seats: custom_seats.unwrap_or(5),
                active_seats: self.active_seats.max(1),
                zero_config_e2ee_relay: true,
                mobile_push_approval: true,
                multi_cluster_federation: true,
                cloud_dlp_egress_gateway: true,
                scheduled_and_webhook_automation: true,
                team_rbac_and_quorum: true,
                accountless_anonymous_voucher_id: voucher_id,
                entitlement_expires_at_epoch_secs: expires_at,
                monthly_relay_bandwidth_gib: custom_bw.unwrap_or(1024),
            },
        }
    }

    /// Checks whether a capability requiring `required_tier` is permitted under the active mode.
    pub fn check_tier_gate(&self, feature_name: &str, required_tier: ClusterPlanTier) -> Result<()> {
        if self.enforcement == EntitlementEnforcementMode::OpenCorePermissive
            || self.tier >= required_tier
        {
            return Ok(());
        }
        bail!(
            "feature '{feature_name}' requires {:?} cluster plan or higher (current plan: {:?} under strict commercial enforcement)",
            required_tier,
            self.tier
        )
    }

    /// Time-aware tier check enforcing expiration on activated anonymous entitlement tokens.
    pub fn check_tier_gate_at(
        &self,
        feature_name: &str,
        required_tier: ClusterPlanTier,
        now_epoch_secs: u64,
    ) -> Result<()> {
        if self.enforcement == EntitlementEnforcementMode::OpenCorePermissive {
            return Ok(());
        }
        if let Some(claims) = &self.active_anonymous_claims
            && now_epoch_secs > claims.expires_at_epoch_secs
        {
            bail!(
                "anonymous entitlement voucher '{}' expired at epoch {}",
                claims.anonymous_voucher_id,
                claims.expires_at_epoch_secs
            );
        }
        self.check_tier_gate(feature_name, required_tier)
    }
}

/// Three-tier economic waterfall hierarchy for BYOC resource pooling.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PoolTier {
    /// Tier 1: Zero marginal token cost user hardware (Homelab GPU, AI PC, Mac, NAS, phone).
    LocalZeroCost,
    /// Tier 2: Pre-paid periodic allowance (Claude Pro/Max, Coding Plans, Copilot, etc.).
    SubscriptionAllowance,
    /// Tier 3: Elastic pay-per-token API key (BYOK).
    PayPerTokenByok,
}

/// Periodic quota allowance window tracked for Tier 2 subscription members.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuotaWindow {
    pub used_units: u64,
    pub limit_units: u64,
    /// Unix epoch timestamp when this subscription window resets.
    pub reset_at_epoch_secs: u64,
}

impl QuotaWindow {
    pub fn has_remaining(&self, now_epoch_secs: u64) -> bool {
        now_epoch_secs >= self.reset_at_epoch_secs || self.used_units < self.limit_units
    }

    /// Remaining utilization ratio in basis points (`0..=10000`).
    pub fn remaining_bps(&self, now_epoch_secs: u64) -> u32 {
        if now_epoch_secs >= self.reset_at_epoch_secs || self.limit_units == 0 {
            return 10_000;
        }
        let rem = self.limit_units.saturating_sub(self.used_units);
        ((rem.saturating_mul(10_000)) / self.limit_units) as u32
    }
}

/// Registered compute node, subscription account, or BYOK endpoint in the hybrid pool.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PoolMember {
    pub member_id: String,
    pub model: String,
    pub tier: PoolTier,
    pub location: ComputeLocation,
    pub capabilities: ModelCapabilities,
    pub healthy: bool,
    pub cooldown_until_epoch_secs: Option<u64>,
    pub latency_ttft_ms: u64,
    /// Estimated cost per 1M combined tokens in micro-USD (`1_000_000` = $1.00). `0` for local/sub.
    pub estimated_cost_micros_per_1m: u64,
    /// Optional reference BYOK market price in micro-USD per 1M tokens used to compute savings.
    pub benchmark_market_micros_per_1m: u64,
    pub quota_window: Option<QuotaWindow>,
}

impl PoolMember {
    pub fn is_available_at(&self, now_epoch_secs: u64) -> bool {
        if !self.healthy {
            return false;
        }
        if self
            .cooldown_until_epoch_secs
            .is_some_and(|until| now_epoch_secs < until)
        {
            return false;
        }
        if let Some(window) = &self.quota_window
            && !window.has_remaining(now_epoch_secs)
        {
            return false;
        }
        true
    }
}

/// Scoped virtual gateway key issued per external agent (Claude Code, Codex, Cursor) or team member.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScopedVirtualKey {
    pub key_id: String,
    pub label: String,
    pub daily_budget_micros: Option<u64>,
    pub spent_today_micros: u64,
    #[serde(default)]
    pub monthly_budget_micros: Option<u64>,
    #[serde(default)]
    pub spent_month_micros: u64,
    pub force_privacy_strict: bool,
    /// Optional model allowlist (exact names or trailing `*` prefix wildcards, e.g. `"qwen*"`).
    /// Empty means all pool models are allowed.
    #[serde(default)]
    pub allowed_models: BTreeSet<String>,
    /// Optional owning Team RBAC member ID for per-member FinOps cost attribution.
    #[serde(default)]
    pub owner_member_id: Option<String>,
}

impl ScopedVirtualKey {
    pub fn allows_model(&self, model_name: &str) -> bool {
        if self.allowed_models.is_empty() {
            return true;
        }
        let lower_model = model_name.to_ascii_lowercase();
        self.allowed_models.iter().any(|pattern| {
            let p = pattern.trim().to_ascii_lowercase();
            if p == "*" {
                true
            } else if let Some(prefix) = p.strip_suffix('*') {
                lower_model.starts_with(prefix)
            } else {
                lower_model == p
            }
        })
    }

    pub fn is_byok_budget_exhausted(&self) -> bool {
        let daily_hit = self
            .daily_budget_micros
            .is_some_and(|cap| self.spent_today_micros >= cap);
        let monthly_hit = self
            .monthly_budget_micros
            .is_some_and(|cap| self.spent_month_micros >= cap);
        daily_hit || monthly_hit
    }
}

/// Aggregated FinOps accounting metrics for a single dimension (Agent/VirtualKey, Model, Tier, or Team Member).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinOpsBucketStats {
    pub requests: u64,
    pub ordinary_tokens: u64,
    pub cached_tokens: u64,
    pub byok_spend_micros: u64,
    pub saved_micros: u64,
}

/// Multi-dimensional FinOps analytics report (`billing.analytics_report` & Console FinOps breakdown).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinOpsAnalyticsReport {
    pub ledger: SavingsLedger,
    pub by_virtual_key: BTreeMap<String, FinOpsBucketStats>,
    pub by_model: BTreeMap<String, FinOpsBucketStats>,
    pub by_tier: BTreeMap<String, FinOpsBucketStats>,
    pub by_team_member: BTreeMap<String, FinOpsBucketStats>,
}

/// Step-by-step decision record powering Magpie-style Visual Routing Replay in the Web Console.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CandidateTrace {
    pub member_id: String,
    pub outcome: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteSelection {
    pub selected_member_id: String,
    pub model: String,
    pub tier: PoolTier,
    pub sticky_hit: bool,
    #[serde(default)]
    pub fallback_member_ids: Vec<String>,
    pub replay_trace: Vec<CandidateTrace>,
}

/// Semantic error classification driving Magpie Smart Cooldown & zero-interruption failover.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum UpstreamFailureKind {
    /// HTTP 429 rate limit -> short seconds-level backoff.
    RateLimit429 { retry_after_secs: Option<u64> },
    /// Periodic subscription allowance exhausted -> sleep strictly until `reset_at_epoch_secs`.
    QuotaWindowExhausted,
    /// HTTP 402 / billing balance depleted -> mark member unhealthy until recharged.
    InsufficientCredits402,
    /// Request prompt exceeds member's context window -> skip for this request without global penalty.
    ContextWindowExceeded,
    /// Network timeout or HTTP 5xx -> brief 30s health cooldown.
    TransientUpstream5xx,
}

/// Classifies an upstream HTTP status code and error payload into [`UpstreamFailureKind`].
pub fn classify_upstream_error(
    http_status: u16,
    body_text: &str,
    retry_after_secs: Option<u64>,
) -> UpstreamFailureKind {
    let lower = body_text.to_ascii_lowercase();
    if lower.contains("context_length_exceeded")
        || lower.contains("maximum context length")
        || lower.contains("too many tokens")
    {
        return UpstreamFailureKind::ContextWindowExceeded;
    }
    if http_status == 402
        || lower.contains("insufficient_quota")
        || lower.contains("insufficient credits")
        || lower.contains("credit balance is too low")
    {
        return UpstreamFailureKind::InsufficientCredits402;
    }
    if lower.contains("usage_limit_reached")
        || lower.contains("window_exhausted")
        || lower.contains("plan limit")
    {
        return UpstreamFailureKind::QuotaWindowExhausted;
    }
    if http_status == 429 {
        return UpstreamFailureKind::RateLimit429 { retry_after_secs };
    }
    UpstreamFailureKind::TransientUpstream5xx
}

/// Parent-child subagent tree cost & savings rollup (`x-parent-run-id` attribution).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunAttributionRollup {
    pub root_run_id: String,
    pub child_sessions: BTreeSet<String>,
    pub total_requests: u64,
    pub local_tokens: u64,
    pub subscription_units: u64,
    pub byok_spend_micros: u64,
    pub total_saved_micros: u64,
}

/// Recorded live request routing trace surfaced in the Visual Routing Replay center.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveRouteReplayEntry {
    pub seq: u64,
    pub ts_epoch_secs: u64,
    pub virtual_key_id: Option<String>,
    pub parent_run_id: Option<String>,
    pub selected_member_id: String,
    pub model: String,
    pub tier: PoolTier,
    pub failover_attempts: u32,
    pub cached_tokens: u64,
    pub saved_micros: u64,
    pub replay_trace: Vec<CandidateTrace>,
}

/// Cumulative FinOps ledger tracking real spend vs money saved by local BYOC + subscription pooling + cache hits.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavingsLedger {
    pub actual_byok_spend_micros: u64,
    pub saved_by_local_compute_micros: u64,
    pub saved_by_subscription_pool_micros: u64,
    pub saved_by_prompt_cache_micros: u64,
}

impl SavingsLedger {
    pub fn total_saved_micros(&self) -> u64 {
        self.saved_by_local_compute_micros
            .saturating_add(self.saved_by_subscription_pool_micros)
            .saturating_add(self.saved_by_prompt_cache_micros)
    }
}

/// Request context evaluated by [`BillingRouter`].
pub struct RouteRequest<'a> {
    pub virtual_key_id: Option<&'a str>,
    pub session_id: Option<&'a str>,
    pub profile: RoutingProfile,
    pub required_capabilities: ModelCapabilities,
    pub now_epoch_secs: u64,
}

/// Stateful hybrid compute & subscription pool scheduler.
#[derive(Default)]
pub struct BillingRouter {
    members: BTreeMap<String, PoolMember>,
    virtual_keys: BTreeMap<String, ScopedVirtualKey>,
    sticky_sessions: BTreeMap<String, String>,
    ledger: SavingsLedger,
    run_attributions: BTreeMap<String, RunAttributionRollup>,
    recent_replays: VecDeque<LiveRouteReplayEntry>,
    next_replay_seq: u64,
    custom_policies: BTreeMap<String, Arc<dyn RoutingPolicyEvaluator>>,
    active_custom_policy: Option<String>,
    cluster_plan: ClusterEntitlementConfig,
    analytics_by_key: BTreeMap<String, FinOpsBucketStats>,
    analytics_by_model: BTreeMap<String, FinOpsBucketStats>,
    analytics_by_tier: BTreeMap<String, FinOpsBucketStats>,
    analytics_by_member: BTreeMap<String, FinOpsBucketStats>,
}

impl BillingRouter {
    pub fn new() -> Self {
        let mut router = Self::default();
        router.register_routing_policy(Arc::new(HomelabBatchRoutingPolicy::default()));
        router
    }

    pub fn register_routing_policy(&mut self, policy: Arc<dyn RoutingPolicyEvaluator>) {
        self.custom_policies
            .insert(policy.policy_id().to_owned(), policy);
    }

    pub fn list_routing_policies(&self) -> Vec<String> {
        self.custom_policies.keys().cloned().collect()
    }

    pub fn active_custom_policy(&self) -> Option<&str> {
        self.active_custom_policy.as_deref()
    }

    pub fn set_active_custom_policy(&mut self, policy_id: Option<&str>) -> Result<()> {
        match policy_id {
            None | Some("") => {
                self.active_custom_policy = None;
                Ok(())
            }
            Some(id) => {
                ensure!(
                    self.custom_policies.contains_key(id),
                    "unknown custom routing policy '{id}'"
                );
                self.active_custom_policy = Some(id.to_owned());
                Ok(())
            }
        }
    }

    pub fn cluster_plan(&self) -> &ClusterEntitlementConfig {
        &self.cluster_plan
    }

    pub fn set_cluster_plan(&mut self, mut plan: ClusterEntitlementConfig) {
        if plan.trusted_issuer_pubkey_b64.is_none() {
            plan.trusted_issuer_pubkey_b64 = self.cluster_plan.trusted_issuer_pubkey_b64.clone();
        }
        self.cluster_plan = plan;
    }

    pub fn set_trusted_entitlement_issuer(&mut self, pubkey_b64: impl Into<String>) {
        self.cluster_plan.trusted_issuer_pubkey_b64 = Some(pubkey_b64.into().trim().to_owned());
    }

    pub fn activate_anonymous_entitlement_token(
        &mut self,
        token: &str,
        now_epoch_secs: u64,
    ) -> Result<AnonymousEntitlementClaims> {
        self.cluster_plan
            .activate_anonymous_token(token, now_epoch_secs)
    }

    pub fn activate_license_file_for_hub(
        &mut self,
        raw_file_or_token: &str,
        current_hub_fingerprint: &str,
        now_epoch_secs: u64,
    ) -> Result<AnonymousEntitlementClaims> {
        self.cluster_plan.activate_license_file_for_hub(
            raw_file_or_token,
            current_hub_fingerprint,
            now_epoch_secs,
        )
    }

    pub fn verify_persisted_license_integrity(
        &mut self,
        current_hub_fingerprint: &str,
        now_epoch_secs: u64,
    ) -> bool {
        self.cluster_plan
            .verify_persisted_license_integrity(current_hub_fingerprint, now_epoch_secs)
    }

    pub fn upsert_member(&mut self, member: PoolMember) {
        self.members.insert(member.member_id.clone(), member);
    }

    pub fn upsert_virtual_key(&mut self, key: ScopedVirtualKey) {
        self.virtual_keys.insert(key.key_id.clone(), key);
    }

    pub fn ledger(&self) -> &SavingsLedger {
        &self.ledger
    }

    pub fn set_ledger(&mut self, ledger: SavingsLedger) {
        self.ledger = ledger;
    }

    pub fn members(&self) -> Vec<PoolMember> {
        self.members.values().cloned().collect()
    }

    pub fn get_member(&self, member_id: &str) -> Option<&PoolMember> {
        self.members.get(member_id)
    }

    pub fn virtual_keys(&self) -> Vec<ScopedVirtualKey> {
        self.virtual_keys.values().cloned().collect()
    }

    pub fn run_attributions(&self) -> Vec<RunAttributionRollup> {
        self.run_attributions.values().cloned().collect()
    }

    pub fn analytics_report(&self) -> FinOpsAnalyticsReport {
        FinOpsAnalyticsReport {
            ledger: self.ledger.clone(),
            by_virtual_key: self.analytics_by_key.clone(),
            by_model: self.analytics_by_model.clone(),
            by_tier: self.analytics_by_tier.clone(),
            by_team_member: self.analytics_by_member.clone(),
        }
    }

    pub fn recent_replays(&self) -> Vec<LiveRouteReplayEntry> {
        self.recent_replays.iter().cloned().collect()
    }

    /// Updates a member's periodic subscription quota window from an external `QuotaAdapter` probe.
    pub fn sync_quota_window(
        &mut self,
        member_id: &str,
        window: QuotaWindow,
        healthy: bool,
        now_epoch_secs: u64,
    ) -> Result<PoolMember> {
        let Some(member) = self.members.get_mut(member_id) else {
            bail!("unknown pool member '{member_id}'");
        };
        let exhausted = !window.has_remaining(now_epoch_secs);
        let reset_at = window.reset_at_epoch_secs;
        member.quota_window = Some(window);
        member.healthy = healthy;
        member.cooldown_until_epoch_secs = exhausted.then_some(reset_at);
        Ok(member.clone())
    }

    /// Updates live heartbeat health and measured ping/TTFT latency for a pool member,
    /// automatically clearing transient cooldowns when an offline node recovers!
    pub fn update_member_health(
        &mut self,
        member_id: &str,
        healthy: bool,
        measured_latency_ms: Option<u64>,
    ) -> Option<PoolMember> {
        let member = self.members.get_mut(member_id)?;
        let recovered = !member.healthy && healthy;
        member.healthy = healthy;
        if let Some(ms) = measured_latency_ms {
            member.latency_ttft_ms = ms.max(1);
        }
        if recovered {
            member.cooldown_until_epoch_secs = None;
        }
        Some(member.clone())
    }

    /// Applies Magpie Smart Cooldown semantics after an upstream failure so subsequent routing
    /// or immediate in-flight failover skips impaired members cleanly.
    pub fn apply_smart_cooldown(
        &mut self,
        member_id: &str,
        failure: UpstreamFailureKind,
        now_epoch_secs: u64,
    ) -> Option<PoolMember> {
        let member = self.members.get_mut(member_id)?;
        match failure {
            UpstreamFailureKind::RateLimit429 { retry_after_secs } => {
                let wait = retry_after_secs.unwrap_or(15).clamp(1, 3600);
                member.cooldown_until_epoch_secs = Some(now_epoch_secs.saturating_add(wait));
            }
            UpstreamFailureKind::QuotaWindowExhausted => {
                if let Some(win) = &mut member.quota_window {
                    win.used_units = win.limit_units;
                    member.cooldown_until_epoch_secs = Some(win.reset_at_epoch_secs);
                } else {
                    member.cooldown_until_epoch_secs = Some(now_epoch_secs.saturating_add(3600));
                }
            }
            UpstreamFailureKind::InsufficientCredits402 => {
                member.healthy = false;
            }
            UpstreamFailureKind::ContextWindowExceeded => {
                // Healthy for smaller prompts; caller excludes member for this oversized request only.
            }
            UpstreamFailureKind::TransientUpstream5xx => {
                member.cooldown_until_epoch_secs = Some(now_epoch_secs.saturating_add(30));
            }
        }
        Some(member.clone())
    }

    /// Selects the optimal pool member according to budget caps, privacy boundary,
    /// sticky prompt-cache affinity, and the active [`RoutingProfile`].
    pub fn select_route(&mut self, req: &RouteRequest<'_>) -> Result<RouteSelection> {
        self.select_route_excluding(req, &BTreeSet::new())
    }

    /// Selects the optimal pool member while excluding specific members that already failed in-flight.
    pub fn select_route_excluding(
        &mut self,
        req: &RouteRequest<'_>,
        excluded_members: &BTreeSet<String>,
    ) -> Result<RouteSelection> {
        let mut privacy_strict = req.profile == RoutingProfile::PrivacyStrict;
        let mut budget_exhausted_byok = false;
        let mut active_vkey: Option<ScopedVirtualKey> = None;

        if let Some(key_id) = req.virtual_key_id {
            let Some(vkey) = self.virtual_keys.get(key_id) else {
                bail!("unknown scoped virtual key '{}'", key_id);
            };
            if vkey.force_privacy_strict {
                privacy_strict = true;
            }
            if vkey.is_byok_budget_exhausted() {
                budget_exhausted_byok = true;
            }
            active_vkey = Some(vkey.clone());
        }

        let mut trace = Vec::new();

        // 1. Check sticky session affinity to preserve Prompt Cache & encrypted reasoning state.
        if let Some(session_id) = req.session_id
            && let Some(pinned_id) = self.sticky_sessions.get(session_id)
            && !excluded_members.contains(pinned_id)
            && let Some(member) = self.members.get(pinned_id)
        {
            let allowed = (!privacy_strict || member.location.is_user_owned_infrastructure())
                && (!budget_exhausted_byok || member.tier != PoolTier::PayPerTokenByok)
                && active_vkey
                    .as_ref()
                    .is_none_or(|vk| vk.allows_model(&member.model))
                && member.is_available_at(req.now_epoch_secs)
                && member.capabilities.satisfies(&req.required_capabilities);
            if allowed {
                trace.push(CandidateTrace {
                    member_id: member.member_id.clone(),
                    outcome: "selected (sticky prompt-cache affinity)".into(),
                });
                let fallbacks: Vec<String> = self
                    .members
                    .values()
                    .filter(|m| {
                        m.member_id != member.member_id
                            && !excluded_members.contains(&m.member_id)
                            && (!privacy_strict || m.location.is_user_owned_infrastructure())
                            && (!budget_exhausted_byok || m.tier != PoolTier::PayPerTokenByok)
                            && active_vkey
                                .as_ref()
                                .is_none_or(|vk| vk.allows_model(&m.model))
                            && m.is_available_at(req.now_epoch_secs)
                            && m.capabilities.satisfies(&req.required_capabilities)
                    })
                    .map(|m| m.member_id.clone())
                    .collect();
                return Ok(RouteSelection {
                    selected_member_id: member.member_id.clone(),
                    model: member.model.clone(),
                    tier: member.tier,
                    sticky_hit: true,
                    fallback_member_ids: fallbacks,
                    replay_trace: trace,
                });
            }
            trace.push(CandidateTrace {
                member_id: pinned_id.clone(),
                outcome: "skipped sticky target (unavailable, quota exhausted, or policy changed)"
                    .into(),
            });
        }

        let active_policy = self
            .active_custom_policy
            .as_ref()
            .and_then(|id| self.custom_policies.get(id))
            .cloned();

        // 2. Filter eligible candidates with explicit audit reasons for Visual Routing Replay.
        let mut eligible: Vec<(&PoolMember, i64)> = Vec::new();
        for member in self.members.values() {
            if excluded_members.contains(&member.member_id) {
                trace.push(CandidateTrace {
                    member_id: member.member_id.clone(),
                    outcome: "skipped (excluded after in-flight upstream failure)".into(),
                });
                continue;
            }
            if privacy_strict && !member.location.is_user_owned_infrastructure() {
                trace.push(CandidateTrace {
                    member_id: member.member_id.clone(),
                    outcome: "skipped (blocked by Privacy-Strict local boundary)".into(),
                });
                continue;
            }
            if let Some(vk) = &active_vkey
                && !vk.allows_model(&member.model)
            {
                trace.push(CandidateTrace {
                    member_id: member.member_id.clone(),
                    outcome: format!(
                        "skipped (model '{}' not permitted by virtual key '{}' allowlist)",
                        member.model, vk.key_id
                    ),
                });
                continue;
            }
            if budget_exhausted_byok && member.tier == PoolTier::PayPerTokenByok {
                trace.push(CandidateTrace {
                    member_id: member.member_id.clone(),
                    outcome: "skipped (scoped virtual key daily/monthly BYOK budget cap reached)"
                        .into(),
                });
                continue;
            }
            if !member.is_available_at(req.now_epoch_secs) {
                trace.push(CandidateTrace {
                    member_id: member.member_id.clone(),
                    outcome: "skipped (unhealthy, in cooldown, or subscription window exhausted)"
                        .into(),
                });
                continue;
            }
            if !member.capabilities.satisfies(&req.required_capabilities) {
                trace.push(CandidateTrace {
                    member_id: member.member_id.clone(),
                    outcome: "skipped (missing required capability or context window)".into(),
                });
                continue;
            }
            let mut policy_bonus = 0i64;
            if let Some(policy) = &active_policy {
                match policy.evaluate_candidate(member, req) {
                    Ok(bonus) => policy_bonus = bonus,
                    Err(reason) => {
                        trace.push(CandidateTrace {
                            member_id: member.member_id.clone(),
                            outcome: format!(
                                "skipped (vetoed by RoutingPolicySlot '{}': {reason})",
                                policy.policy_id()
                            ),
                        });
                        continue;
                    }
                }
            }
            eligible.push((member, policy_bonus));
        }

        ensure!(
            !eligible.is_empty(),
            "no available compute or subscription node satisfies request constraints"
        );

        // 3. Rank eligible members according to custom RoutingPolicySlot bonus + active RoutingProfile.
        eligible.sort_by(|(a, bonus_a), (b, bonus_b)| {
            bonus_b.cmp(bonus_a).then_with(|| match req.profile {
                RoutingProfile::LatencyRace => a
                    .latency_ttft_ms
                    .cmp(&b.latency_ttft_ms)
                    .then_with(|| a.tier.cmp(&b.tier)),
                RoutingProfile::MaxFrontier => b
                    .capabilities
                    .context_window
                    .unwrap_or(0)
                    .cmp(&a.capabilities.context_window.unwrap_or(0))
                    .then_with(|| a.latency_ttft_ms.cmp(&b.latency_ttft_ms)),
                RoutingProfile::PaceBalanced => a
                    .tier
                    .cmp(&b.tier)
                    .then_with(|| {
                        let rem_a = a
                            .quota_window
                            .as_ref()
                            .map_or(10_000, |w| w.remaining_bps(req.now_epoch_secs));
                        let rem_b = b
                            .quota_window
                            .as_ref()
                            .map_or(10_000, |w| w.remaining_bps(req.now_epoch_secs));
                        rem_b.cmp(&rem_a)
                    })
                    .then_with(|| a.latency_ttft_ms.cmp(&b.latency_ttft_ms)),
                RoutingProfile::PrivacyStrict | RoutingProfile::SaverWaterfall => {
                    // Local Zero-Cost -> Subscription Renewal-Soonest -> Cheapest BYOK
                    a.tier
                        .cmp(&b.tier)
                        .then_with(|| {
                            let reset_a = a
                                .quota_window
                                .as_ref()
                                .map_or(u64::MAX, |w| w.reset_at_epoch_secs);
                            let reset_b = b
                                .quota_window
                                .as_ref()
                                .map_or(u64::MAX, |w| w.reset_at_epoch_secs);
                            reset_a.cmp(&reset_b)
                        })
                        .then_with(|| {
                            a.estimated_cost_micros_per_1m
                                .cmp(&b.estimated_cost_micros_per_1m)
                        })
                        .then_with(|| a.latency_ttft_ms.cmp(&b.latency_ttft_ms))
                }
            })
        });

        let (chosen, chosen_bonus) = eligible[0];
        let selected_id = chosen.member_id.clone();
        let selected_model = chosen.model.clone();
        let selected_tier = chosen.tier;
        let fallback_member_ids: Vec<String> = eligible
            .iter()
            .skip(1)
            .map(|(m, _)| m.member_id.clone())
            .collect();
        let policy_note = if let Some(p) = &active_policy {
            format!(" + RoutingPolicySlot '{}' (bonus={chosen_bonus})", p.policy_id())
        } else {
            String::new()
        };
        trace.push(CandidateTrace {
            member_id: selected_id.clone(),
            outcome: format!("selected via {:?} policy{policy_note}", req.profile),
        });

        if let Some(session_id) = req.session_id {
            self.sticky_sessions
                .insert(session_id.to_owned(), selected_id.clone());
        }

        Ok(RouteSelection {
            selected_member_id: selected_id,
            model: selected_model,
            tier: selected_tier,
            sticky_hit: false,
            fallback_member_ids,
            replay_trace: trace,
        })
    }

    /// Records completed token consumption, updates subscription quota / scoped key spend,
    /// attributes parent-child subagent call trees, and appends a live routing replay entry.
    pub fn record_usage(
        &mut self,
        member_id: &str,
        virtual_key_id: Option<&str>,
        ordinary_tokens: u64,
        cached_tokens: u64,
        subscription_units_consumed: u64,
    ) -> Result<u64> {
        self.record_usage_attributed(
            member_id,
            virtual_key_id,
            None,
            None,
            ordinary_tokens,
            cached_tokens,
            subscription_units_consumed,
            0,
            Vec::new(),
            0,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_usage_attributed(
        &mut self,
        member_id: &str,
        virtual_key_id: Option<&str>,
        parent_run_id: Option<&str>,
        child_session_id: Option<&str>,
        ordinary_tokens: u64,
        cached_tokens: u64,
        subscription_units_consumed: u64,
        failover_attempts: u32,
        replay_trace: Vec<CandidateTrace>,
        ts_epoch_secs: u64,
    ) -> Result<u64> {
        let Some(member) = self.members.get_mut(member_id) else {
            bail!("unknown pool member '{}'", member_id);
        };
        let member_model = member.model.clone();
        let member_tier = member.tier;

        let benchmark_ordinary =
            (ordinary_tokens.saturating_mul(member.benchmark_market_micros_per_1m)) / 1_000_000;
        let benchmark_cached_saved =
            (cached_tokens.saturating_mul(member.benchmark_market_micros_per_1m * 9 / 10))
                / 1_000_000;

        self.ledger.saved_by_prompt_cache_micros = self
            .ledger
            .saved_by_prompt_cache_micros
            .saturating_add(benchmark_cached_saved);

        let mut request_saved_micros = benchmark_cached_saved;
        let mut request_byok_spend = 0u64;

        match member.tier {
            PoolTier::LocalZeroCost => {
                self.ledger.saved_by_local_compute_micros = self
                    .ledger
                    .saved_by_local_compute_micros
                    .saturating_add(benchmark_ordinary);
                request_saved_micros = request_saved_micros.saturating_add(benchmark_ordinary);
            }
            PoolTier::SubscriptionAllowance => {
                if let Some(window) = &mut member.quota_window {
                    window.used_units = window
                        .used_units
                        .saturating_add(subscription_units_consumed);
                }
                self.ledger.saved_by_subscription_pool_micros = self
                    .ledger
                    .saved_by_subscription_pool_micros
                    .saturating_add(benchmark_ordinary);
                request_saved_micros = request_saved_micros.saturating_add(benchmark_ordinary);
            }
            PoolTier::PayPerTokenByok => {
                let actual = (ordinary_tokens.saturating_mul(member.estimated_cost_micros_per_1m))
                    / 1_000_000;
                request_byok_spend = actual;
                self.ledger.actual_byok_spend_micros =
                    self.ledger.actual_byok_spend_micros.saturating_add(actual);
                if let Some(key_id) = virtual_key_id
                    && let Some(vkey) = self.virtual_keys.get_mut(key_id)
                {
                    vkey.spent_today_micros = vkey.spent_today_micros.saturating_add(actual);
                    vkey.spent_month_micros = vkey.spent_month_micros.saturating_add(actual);
                }
            }
        }

        // Record multi-dimensional FinOps analytics buckets (by virtual key, model, tier, and team member)
        let key_bucket_name = virtual_key_id.unwrap_or("direct-local").to_owned();
        let owner_member_name = virtual_key_id
            .and_then(|kid| self.virtual_keys.get(kid))
            .and_then(|vk| vk.owner_member_id.clone())
            .unwrap_or_else(|| "owner".to_owned());
        let tier_bucket_name = format!("{member_tier:?}");

        for bucket in [
            self.analytics_by_key.entry(key_bucket_name).or_default(),
            self.analytics_by_model
                .entry(member_model.clone())
                .or_default(),
            self.analytics_by_tier.entry(tier_bucket_name).or_default(),
            self.analytics_by_member
                .entry(owner_member_name)
                .or_default(),
        ] {
            bucket.requests = bucket.requests.saturating_add(1);
            bucket.ordinary_tokens = bucket.ordinary_tokens.saturating_add(ordinary_tokens);
            bucket.cached_tokens = bucket.cached_tokens.saturating_add(cached_tokens);
            bucket.byok_spend_micros = bucket.byok_spend_micros.saturating_add(request_byok_spend);
            bucket.saved_micros = bucket.saved_micros.saturating_add(request_saved_micros);
        }

        if let Some(root_id) = parent_run_id.filter(|s| !s.trim().is_empty()) {
            let rollup = self
                .run_attributions
                .entry(root_id.to_owned())
                .or_insert_with(|| RunAttributionRollup {
                    root_run_id: root_id.to_owned(),
                    ..RunAttributionRollup::default()
                });
            rollup.total_requests = rollup.total_requests.saturating_add(1);
            if let Some(child) = child_session_id.filter(|s| !s.trim().is_empty()) {
                rollup.child_sessions.insert(child.to_owned());
            }
            if member_tier == PoolTier::LocalZeroCost {
                rollup.local_tokens = rollup
                    .local_tokens
                    .saturating_add(ordinary_tokens.saturating_add(cached_tokens));
            } else if member_tier == PoolTier::SubscriptionAllowance {
                rollup.subscription_units = rollup
                    .subscription_units
                    .saturating_add(subscription_units_consumed);
            }
            rollup.byok_spend_micros = rollup
                .byok_spend_micros
                .saturating_add(request_byok_spend);
            rollup.total_saved_micros = rollup
                .total_saved_micros
                .saturating_add(request_saved_micros);
        }

        if !replay_trace.is_empty() {
            self.next_replay_seq += 1;
            if self.recent_replays.len() >= 50 {
                self.recent_replays.pop_front();
            }
            self.recent_replays.push_back(LiveRouteReplayEntry {
                seq: self.next_replay_seq,
                ts_epoch_secs,
                virtual_key_id: virtual_key_id.map(str::to_owned),
                parent_run_id: parent_run_id.map(str::to_owned),
                selected_member_id: member_id.to_owned(),
                model: member_model,
                tier: member_tier,
                failover_attempts,
                cached_tokens,
                saved_micros: request_saved_micros,
                replay_trace,
            });
        }

        Ok(request_saved_micros)
    }
}

/// Declarative, serializable `RoutingPolicySlot` rule allowing users or plugins to register
/// custom cost, infrastructure, and off-peak UTC window scheduling policies at runtime.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeclarativeRoutingPolicy {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub block_paid_byok: bool,
    #[serde(default)]
    pub require_user_owned_infra: bool,
    #[serde(default)]
    pub max_cost_micros_per_1m: Option<u64>,
    /// Optional UTC hour window `(start_hour_0_23, end_hour_0_23)` during which Homelab gets extra priority
    /// and paid BYOK can be gated; outside this window only `max_cost_micros_per_1m` applies.
    #[serde(default)]
    pub active_utc_hours: Option<(u8, u8)>,
    #[serde(default = "default_homelab_bonus")]
    pub homelab_priority_bonus: i64,
    #[serde(default)]
    pub subscription_priority_bonus: i64,
}

fn default_homelab_bonus() -> i64 {
    8_000
}

impl DeclarativeRoutingPolicy {
    fn is_within_utc_window(&self, now_epoch_secs: u64) -> bool {
        let Some((start_h, end_h)) = self.active_utc_hours else {
            return true;
        };
        let hour = ((now_epoch_secs / 3600) % 24) as u8;
        if start_h <= end_h {
            hour >= start_h && hour <= end_h
        } else {
            // Wraps midnight (e.g. 22..=06 off-peak night window)
            hour >= start_h || hour <= end_h
        }
    }
}

impl RoutingPolicyEvaluator for DeclarativeRoutingPolicy {
    fn policy_id(&self) -> &str {
        &self.id
    }

    fn evaluate_candidate(
        &self,
        member: &PoolMember,
        req: &RouteRequest<'_>,
    ) -> std::result::Result<i64, String> {
        if let Some(max_cost) = self.max_cost_micros_per_1m
            && member.estimated_cost_micros_per_1m > max_cost
        {
            return Err(format!(
                "cost {} > policy max {} micros/1M",
                member.estimated_cost_micros_per_1m, max_cost
            ));
        }
        if !self.is_within_utc_window(req.now_epoch_secs) {
            return Ok(0);
        }
        if self.require_user_owned_infra && !member.location.is_user_owned_infrastructure() {
            return Err(format!(
                "policy '{}' restricts execution to user-owned BYOC hardware",
                self.id
            ));
        }
        if self.block_paid_byok && member.tier == PoolTier::PayPerTokenByok {
            return Err(format!(
                "policy '{}' vetoes paid BYOK overflow",
                self.id
            ));
        }
        match member.tier {
            PoolTier::LocalZeroCost => Ok(self.homelab_priority_bonus),
            PoolTier::SubscriptionAllowance => Ok(self.subscription_priority_bonus),
            PoolTier::PayPerTokenByok => Ok(0),
        }
    }
}

/// Official compliant Coding Plan, Subscription, and Unified BYOK provider preset descriptor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubscriptionPreset {
    pub preset_id: &'static str,
    pub display_name: &'static str,
    pub default_model: &'static str,
    pub tier: PoolTier,
    pub endpoint_url: &'static str,
    pub quota_http_url: Option<&'static str>,
    pub window_seconds: Option<u64>,
    pub default_limit_units: u64,
    pub context_window: u32,
    pub estimated_cost_micros_per_1m: u64,
    pub benchmark_market_micros_per_1m: u64,
}

pub const OFFICIAL_SUBSCRIPTION_PRESETS: &[SubscriptionPreset] = &[
    SubscriptionPreset {
        preset_id: "claude-code-max",
        display_name: "Claude Pro / Max (Anthropic Official API/OAuth)",
        default_model: "claude-sonnet-4-5",
        tier: PoolTier::SubscriptionAllowance,
        endpoint_url: "https://api.anthropic.com/v1/",
        quota_http_url: None,
        window_seconds: Some(5 * 3600), // 5-hour rolling reset window
        default_limit_units: 450,
        context_window: 200_000,
        estimated_cost_micros_per_1m: 0,
        benchmark_market_micros_per_1m: 6_000_000,
    },
    SubscriptionPreset {
        preset_id: "chatgpt-team-codex",
        display_name: "ChatGPT Plus / Team (OpenAI Responses)",
        default_model: "gpt-5",
        tier: PoolTier::SubscriptionAllowance,
        endpoint_url: "https://api.openai.com/v1/",
        quota_http_url: None,
        window_seconds: Some(3 * 3600), // 3-hour rolling reset window
        default_limit_units: 300,
        context_window: 200_000,
        estimated_cost_micros_per_1m: 0,
        benchmark_market_micros_per_1m: 5_000_000,
    },
    SubscriptionPreset {
        preset_id: "github-copilot",
        display_name: "GitHub Copilot Coding Subscription",
        default_model: "gpt-4.1",
        tier: PoolTier::SubscriptionAllowance,
        endpoint_url: "https://api.githubcopilot.com/",
        quota_http_url: None,
        window_seconds: Some(30 * 86_400), // Monthly allowance window
        default_limit_units: 1_500,
        context_window: 128_000,
        estimated_cost_micros_per_1m: 0,
        benchmark_market_micros_per_1m: 4_000_000,
    },
    SubscriptionPreset {
        preset_id: "glm-coding-plan",
        display_name: "GLM Coding Plan (Zhipu BigModel)",
        default_model: "glm-4.6",
        tier: PoolTier::SubscriptionAllowance,
        endpoint_url: "https://open.bigmodel.cn/api/paas/v4/",
        quota_http_url: None,
        window_seconds: Some(30 * 86_400),
        default_limit_units: 3_000,
        context_window: 128_000,
        estimated_cost_micros_per_1m: 0,
        benchmark_market_micros_per_1m: 2_500_000,
    },
    SubscriptionPreset {
        preset_id: "kimi-coding-plan",
        display_name: "Kimi Code Plan (Moonshot AI)",
        default_model: "kimi-k2-instruct",
        tier: PoolTier::SubscriptionAllowance,
        endpoint_url: "https://api.moonshot.cn/v1/",
        quota_http_url: None,
        window_seconds: Some(30 * 86_400),
        default_limit_units: 2_500,
        context_window: 128_000,
        estimated_cost_micros_per_1m: 0,
        benchmark_market_micros_per_1m: 2_800_000,
    },
    SubscriptionPreset {
        preset_id: "deepseek-api",
        display_name: "DeepSeek Official BYOK API",
        default_model: "deepseek-chat",
        tier: PoolTier::PayPerTokenByok,
        endpoint_url: "https://api.deepseek.com/v1/",
        quota_http_url: Some("https://api.deepseek.com/user/balance"),
        window_seconds: None,
        default_limit_units: 0,
        context_window: 128_000,
        estimated_cost_micros_per_1m: 600_000,
        benchmark_market_micros_per_1m: 3_000_000,
    },
    SubscriptionPreset {
        preset_id: "openrouter-hybrid",
        display_name: "OpenRouter Unified Credits / Subscription Pool",
        default_model: "anthropic/claude-sonnet-4.5",
        tier: PoolTier::SubscriptionAllowance,
        endpoint_url: "https://openrouter.ai/api/v1/",
        quota_http_url: Some("https://openrouter.ai/api/v1/auth/key"),
        window_seconds: Some(30 * 86_400),
        default_limit_units: 1_000,
        context_window: 200_000,
        estimated_cost_micros_per_1m: 0,
        benchmark_market_micros_per_1m: 5_000_000,
    },
];

pub fn find_subscription_preset(preset_id: &str) -> Option<&'static SubscriptionPreset> {
    OFFICIAL_SUBSCRIPTION_PRESETS
        .iter()
        .find(|p| p.preset_id.eq_ignore_ascii_case(preset_id.trim()))
}

/// Instantiates a ready-to-route [`PoolMember`] and normalized upstream endpoint URL from an official preset.
pub fn instantiate_preset_member(
    preset_id: &str,
    account_alias: Option<&str>,
    model_override: Option<&str>,
    limit_units_override: Option<u64>,
    endpoint_override: Option<&str>,
    now_epoch_secs: u64,
) -> Result<(PoolMember, String, Option<String>)> {
    let preset = find_subscription_preset(preset_id)
        .with_context(|| format!("unknown subscription/coding-plan preset '{preset_id}'"))?;
    let alias_clean: String = account_alias
        .unwrap_or("primary")
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let member_id = format!("{}::{}", preset.preset_id, alias_clean.trim_matches('-'));
    let location = match preset.tier {
        PoolTier::LocalZeroCost => ComputeLocation::LanHomelab,
        PoolTier::SubscriptionAllowance => ComputeLocation::CloudSubscription,
        PoolTier::PayPerTokenByok => ComputeLocation::CloudByok,
    };
    let quota_window = preset.window_seconds.map(|win_secs| QuotaWindow {
        used_units: 0,
        limit_units: limit_units_override
            .unwrap_or(preset.default_limit_units)
            .max(1),
        reset_at_epoch_secs: now_epoch_secs.saturating_add(win_secs),
    });
    let mut raw_ep = endpoint_override
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(preset.endpoint_url)
        .trim()
        .to_owned();
    if !raw_ep.ends_with('/') {
        raw_ep.push('/');
    }
    let member = PoolMember {
        member_id,
        model: model_override
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(preset.default_model)
            .to_owned(),
        tier: preset.tier,
        location,
        capabilities: ModelCapabilities {
            chat: true,
            streaming: true,
            tool_calling: true,
            single_string_tool_bridge: true,
            vision: true,
            context_window: Some(preset.context_window),
            ..ModelCapabilities::default()
        },
        healthy: true,
        cooldown_until_epoch_secs: None,
        latency_ttft_ms: 260,
        estimated_cost_micros_per_1m: preset.estimated_cost_micros_per_1m,
        benchmark_market_micros_per_1m: preset.benchmark_market_micros_per_1m,
        quota_window,
    };
    Ok((
        member,
        raw_ep,
        preset.quota_http_url.map(str::to_owned),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat_caps(ctx: u32) -> ModelCapabilities {
        ModelCapabilities {
            chat: true,
            streaming: true,
            tool_calling: true,
            context_window: Some(ctx),
            ..ModelCapabilities::default()
        }
    }

    #[test]
    fn waterfall_prioritizes_local_then_soonest_renewing_subscription_then_byok() -> Result<()> {
        let mut router = BillingRouter::new();
        router.upsert_member(PoolMember {
            member_id: "homelab-rtx".into(),
            model: "qwen3.5:9b".into(),
            tier: PoolTier::LocalZeroCost,
            location: ComputeLocation::LanHomelab,
            capabilities: chat_caps(32_768),
            healthy: true,
            cooldown_until_epoch_secs: None,
            latency_ttft_ms: 85,
            estimated_cost_micros_per_1m: 0,
            benchmark_market_micros_per_1m: 3_000_000,
            quota_window: None,
        });
        router.upsert_member(PoolMember {
            member_id: "sub-monthly-late".into(),
            model: "claude-sonnet".into(),
            tier: PoolTier::SubscriptionAllowance,
            location: ComputeLocation::CloudSubscription,
            capabilities: chat_caps(200_000),
            healthy: true,
            cooldown_until_epoch_secs: None,
            latency_ttft_ms: 320,
            estimated_cost_micros_per_1m: 0,
            benchmark_market_micros_per_1m: 6_000_000,
            quota_window: Some(QuotaWindow {
                used_units: 10,
                limit_units: 100,
                reset_at_epoch_secs: 5_000,
            }),
        });
        router.upsert_member(PoolMember {
            member_id: "sub-5h-soon".into(),
            model: "claude-sonnet".into(),
            tier: PoolTier::SubscriptionAllowance,
            location: ComputeLocation::CloudSubscription,
            capabilities: chat_caps(200_000),
            healthy: true,
            cooldown_until_epoch_secs: None,
            latency_ttft_ms: 340,
            estimated_cost_micros_per_1m: 0,
            benchmark_market_micros_per_1m: 6_000_000,
            quota_window: Some(QuotaWindow {
                used_units: 80,
                limit_units: 100,
                reset_at_epoch_secs: 1_500,
            }),
        });
        router.upsert_member(PoolMember {
            member_id: "byok-openai".into(),
            model: "gpt-5".into(),
            tier: PoolTier::PayPerTokenByok,
            location: ComputeLocation::CloudByok,
            capabilities: chat_caps(200_000),
            healthy: true,
            cooldown_until_epoch_secs: None,
            latency_ttft_ms: 290,
            estimated_cost_micros_per_1m: 5_000_000,
            benchmark_market_micros_per_1m: 5_000_000,
            quota_window: None,
        });

        // Standard tool task fits 32K -> hits Tier 1 Homelab GPU at $0 marginal cost.
        let r1 = router.select_route(&RouteRequest {
            virtual_key_id: None,
            session_id: None,
            profile: RoutingProfile::SaverWaterfall,
            required_capabilities: chat_caps(16_384),
            now_epoch_secs: 1_000,
        })?;
        assert_eq!(r1.selected_member_id, "homelab-rtx");
        assert_eq!(r1.tier, PoolTier::LocalZeroCost);

        // 128K long-context task exceeds Homelab 32K -> spills to Tier 2 subscription renewing soonest!
        let r2 = router.select_route(&RouteRequest {
            virtual_key_id: None,
            session_id: Some("sess-long"),
            profile: RoutingProfile::SaverWaterfall,
            required_capabilities: chat_caps(128_000),
            now_epoch_secs: 1_000,
        })?;
        assert_eq!(r2.selected_member_id, "sub-5h-soon");

        // Privacy-Strict blocks cloud egress even for 128K if local can't satisfy -> returns error instead of leaking!
        let strict_err = router.select_route(&RouteRequest {
            virtual_key_id: None,
            session_id: None,
            profile: RoutingProfile::PrivacyStrict,
            required_capabilities: chat_caps(128_000),
            now_epoch_secs: 1_000,
        });
        assert!(strict_err.is_err());

        router.record_usage("homelab-rtx", None, 100_000, 0, 0)?;
        assert_eq!(router.ledger().saved_by_local_compute_micros, 300_000);

        // Smart cooldown: QuotaWindowExhausted sleeps sub-5h-soon until reset_at (1_500),
        // automatically failing over 128K requests to sub-monthly-late, then waking at 1_501!
        router.apply_smart_cooldown(
            "sub-5h-soon",
            UpstreamFailureKind::QuotaWindowExhausted,
            1_100,
        );
        let failover = router.select_route(&RouteRequest {
            virtual_key_id: None,
            session_id: Some("sess-long"),
            profile: RoutingProfile::SaverWaterfall,
            required_capabilities: chat_caps(128_000),
            now_epoch_secs: 1_200,
        })?;
        assert_eq!(failover.selected_member_id, "sub-monthly-late");

        // Parent-child subagent attribution rollup
        router.record_usage_attributed(
            "homelab-rtx",
            None,
            Some("run-root-01"),
            Some("subagent-a"),
            50_000,
            10_000,
            0,
            1,
            failover.replay_trace,
            1_205,
        )?;
        let rollups = router.run_attributions();
        assert_eq!(rollups.len(), 1);
        assert_eq!(rollups[0].root_run_id, "run-root-01");
        assert_eq!(rollups[0].local_tokens, 60_000);
        assert_eq!(router.recent_replays().len(), 1);

        // Verify RoutingPolicySlot (`off-peak-homelab-batch`) vetoes paid BYOK even under MaxFrontier!
        router.set_active_custom_policy(Some("off-peak-homelab-batch"))?;
        let batch_route = router.select_route(&RouteRequest {
            virtual_key_id: None,
            session_id: None,
            profile: RoutingProfile::MaxFrontier,
            required_capabilities: chat_caps(16_384),
            now_epoch_secs: 1_205,
        })?;
        assert_eq!(batch_route.selected_member_id, "homelab-rtx");

        // Verify ClusterPlanTier commercial entitlement gates
        router.set_cluster_plan(ClusterEntitlementConfig {
            tier: ClusterPlanTier::Free,
            enforcement: EntitlementEnforcementMode::CommercialStrict,
            active_seats: 1,
            ..ClusterEntitlementConfig::default()
        });
        assert!(
            router
                .cluster_plan()
                .check_tier_gate("multi-cluster-federation", ClusterPlanTier::Advanced)
                .is_err()
        );
        router.set_cluster_plan(ClusterEntitlementConfig {
            tier: ClusterPlanTier::Advanced,
            enforcement: EntitlementEnforcementMode::CommercialStrict,
            active_seats: 1,
            ..ClusterEntitlementConfig::default()
        });
        assert!(
            router
                .cluster_plan()
                .check_tier_gate("multi-cluster-federation", ClusterPlanTier::Advanced)
                .is_ok()
        );
        Ok(())
    }
}
