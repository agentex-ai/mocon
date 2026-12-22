//! Developer Plugin Ecosystem Toolchain & Signed Marketplace Loader (`mocon-plugin-market`).
//!
//! Provides:
//! 1. Unified on-disk `mocon-plugin.toml` package manifest across Declarative, WASM, and JSON-RPC tiers
//! 2. Static security, path-safety & permission trust-level auditing (`TrustLevel`) + canonical SHA-256 digest
//! 3. Atomic installation with `--sha256` lock verification and 32-revision instant rollback
//! 4. `scaffold_plugin` generator for 1-command developer onboarding (`declarative`, `wasm-wat`, `python-rpc`, `ts-rpc`)
//! 5. Seed Marketplace Catalog of official BYOC / Homelab / FinOps / HITL starter packages

use anyhow::{Context, Result, bail, ensure};
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD as BASE64_STANDARD, URL_SAFE_NO_PAD},
};
use mocon_harness::{WasmSandboxLimits, WasmTextToolPlugin, execute_wasm_text_tool};
use mocon_kernel::{Kernel, PluginManifest, PluginTier};
use mocon_sdk::{
    export_go_sdk_stub, export_openrpc_schema, export_python_sdk_stub, export_typescript_sdk_dts,
    export_wit_world_spec, mount_plugin,
};
use ring::{
    rand::SystemRandom,
    signature::{ED25519, Ed25519KeyPair, KeyPair as _, UnparsedPublicKey},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Component, Path, PathBuf},
};

const MAX_MANIFEST_BYTES: u64 = 16 * 1024;
const MAX_ROLLBACK_REVISIONS: usize = 32;

/// Security trust classification computed by [`audit_plugin_dir`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PluginTrustLevel {
    /// Pure declarative `SKILL.md` or fuel/memory-capped `.wasm` requesting zero host OS permissions.
    Level1Sandboxed,
    /// Cryptographically Ed25519-signed package verified against a valid signature envelope.
    Level2SignedVerified,
    /// Out-of-process JSON-RPC daemon or capability-requesting package requiring explicit user permission consent.
    Level2PermissionGated,
}

/// Ed25519 publisher signing keypair (`mocon-plugin keygen`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublisherSigningKeypair {
    pub publisher_id: String,
    pub public_key_b64: String,
    pub pkcs8_der_b64: String,
}

/// Trusted publisher public key entry stored in the Marketplace keyring.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrustedPublisherKey {
    pub publisher_id: String,
    pub public_key_b64: String,
}

/// Detached cryptographic Ed25519 signature (`mocon-signature.json`) covering `mocon-pkg-v1:{id}:{version}:{package_sha256}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginSignatureEnvelope {
    pub publisher_id: String,
    pub algorithm: String,
    pub public_key_b64: String,
    pub package_sha256: String,
    pub signature_b64: String,
}

/// Smoke-test report returned by `mocon-plugin test <dir>` before publishing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginSmokeTestReport {
    pub plugin_id: String,
    pub tier: PluginTier,
    pub audit_passed: bool,
    pub signature_verified: Option<bool>,
    pub kernel_mount_passed: bool,
    pub wasm_smoke_output: Option<String>,
    pub wasm_fuel_consumed: Option<u64>,
}

/// Self-contained distributable `.mocon-pkg.json` bundle produced by `mocon-plugin publish`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishedPluginBundle {
    pub format_version: u32,
    pub manifest: PackageToml,
    pub package_sha256: String,
    pub signature: Option<PluginSignatureEnvelope>,
    /// Relative path -> base64 file bytes (excluding `mocon-signature.json`, which is carried in `signature`).
    pub files_b64: BTreeMap<String, String>,
}

/// Optional commercial plugin pricing & creator revenue-share terms (§7.2 Phase 3 Marketplace 1.0).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommercialPluginPricing {
    pub price_usd_cents: u64,
    pub creator_publisher_id: String,
    /// Basis points paid to plugin creator (default `8500` = 85% creator / 15% marketplace).
    #[serde(default = "default_creator_share_bps")]
    pub creator_share_bps: u16,
}

fn default_creator_share_bps() -> u16 {
    8_500
}

/// Deterministic creator vs. marketplace settlement split for a paid commercial plugin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommercialRevenueSplit {
    pub gross_usd_cents: u64,
    pub creator_share_bps: u16,
    pub creator_payout_cents: u64,
    pub marketplace_fee_cents: u64,
}

/// Computes exact creator payout and marketplace fee cents (`creator_payout + marketplace_fee == gross`).
pub fn compute_commercial_revenue_split(
    pricing: &CommercialPluginPricing,
) -> Result<CommercialRevenueSplit> {
    ensure!(
        pricing.creator_share_bps <= 10_000,
        "creator_share_bps ({}) cannot exceed 10000 (100%)",
        pricing.creator_share_bps
    );
    let creator_payout_cents =
        ((pricing.price_usd_cents as u128 * pricing.creator_share_bps as u128) / 10_000) as u64;
    let marketplace_fee_cents = pricing.price_usd_cents.saturating_sub(creator_payout_cents);
    Ok(CommercialRevenueSplit {
        gross_usd_cents: pricing.price_usd_cents,
        creator_share_bps: pricing.creator_share_bps,
        creator_payout_cents,
        marketplace_fee_cents,
    })
}

/// Mullvad-style 100% Accountless Ed25519-signed commercial plugin license voucher (`mplic_<claims>.<sig>`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnonymousPluginLicenseClaims {
    pub anonymous_voucher_id: String,
    pub plugin_id: String,
    pub publisher_id: String,
    pub price_usd_cents: u64,
    pub creator_share_bps: u16,
    pub expires_at_epoch_secs: u64,
}

/// Issues an offline-verifiable `mplic_<base64url_claims>.<base64url_ed25519_sig>` voucher signed by `pkcs8_der_b64`.
pub fn issue_anonymous_plugin_license_token(
    pkcs8_der_b64: &str,
    claims: &AnonymousPluginLicenseClaims,
) -> Result<String> {
    let pkcs8 = BASE64_STANDARD
        .decode(pkcs8_der_b64.trim())
        .context("invalid base64 Ed25519 PKCS#8 private key")?;
    let kp = Ed25519KeyPair::from_pkcs8(&pkcs8)
        .map_err(|_| anyhow::anyhow!("invalid Ed25519 PKCS#8 keypair"))?;
    let claims_bytes = serde_json::to_vec(claims)?;
    let claims_b64 = URL_SAFE_NO_PAD.encode(&claims_bytes);
    let signing_input = format!("mocon-plugin-license-v1.{claims_b64}");
    let sig = kp.sign(signing_input.as_bytes());
    let sig_b64 = URL_SAFE_NO_PAD.encode(sig.as_ref());
    Ok(format!("mplic_{claims_b64}.{sig_b64}"))
}

/// Offline Ed25519 verifier for `mplic_...` anonymous commercial plugin license vouchers.
pub fn verify_anonymous_plugin_license_token(
    token: &str,
    trusted_pubkey_b64: &str,
    now_epoch_secs: u64,
) -> Result<(AnonymousPluginLicenseClaims, CommercialRevenueSplit)> {
    let stripped = token
        .trim()
        .strip_prefix("mplic_")
        .context("commercial plugin license token must start with 'mplic_'")?;
    let (claims_b64, sig_b64) = stripped
        .split_once('.')
        .context("malformed 'mplic_' license token")?;
    let pub_bytes = BASE64_STANDARD
        .decode(trusted_pubkey_b64.trim())
        .context("invalid base64 trusted publisher Ed25519 public key")?;
    let sig_bytes = URL_SAFE_NO_PAD
        .decode(sig_b64.trim_end_matches('='))
        .context("invalid base64url Ed25519 signature in mplic_ token")?;
    let signing_input = format!("mocon-plugin-license-v1.{claims_b64}");
    UnparsedPublicKey::new(&ED25519, &pub_bytes)
        .verify(signing_input.as_bytes(), &sig_bytes)
        .map_err(|_| anyhow::anyhow!("Ed25519 signature verification failed on mplic_ license"))?;

    let claims_raw = URL_SAFE_NO_PAD
        .decode(claims_b64.trim_end_matches('='))
        .context("invalid base64url claims in mplic_ token")?;
    let claims: AnonymousPluginLicenseClaims =
        serde_json::from_slice(&claims_raw).context("invalid license claims JSON")?;
    ensure!(
        claims.expires_at_epoch_secs > now_epoch_secs,
        "commercial plugin license voucher '{}' expired at {}",
        claims.anonymous_voucher_id,
        claims.expires_at_epoch_secs
    );
    let split = compute_commercial_revenue_split(&CommercialPluginPricing {
        price_usd_cents: claims.price_usd_cents,
        creator_publisher_id: claims.publisher_id.clone(),
        creator_share_bps: claims.creator_share_bps,
    })?;
    Ok((claims, split))
}

/// On-disk `mocon-plugin.toml` package specification.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageToml {
    pub id: String,
    pub title: String,
    pub version: String,
    pub description: String,
    pub tier: PluginTier,
    #[serde(default)]
    pub permissions: BTreeSet<String>,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub entrypoint: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub single_string_tool: Option<String>,
    #[serde(default)]
    pub commercial: Option<CommercialPluginPricing>,
}

/// Complete static audit report produced before installing or updating any plugin package.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginAuditReport {
    pub manifest: PackageToml,
    pub package_sha256: String,
    pub trust_level: PluginTrustLevel,
    pub files: Vec<String>,
    pub warnings: Vec<String>,
    #[serde(default)]
    pub signature: Option<PluginSignatureEnvelope>,
    #[serde(default)]
    pub signature_valid: bool,
}

/// Summary returned when migrating legacy Mocon `plugins/*` (`plugin.toml` / `<name>.toml`) packages.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LegacyMigrationSummary {
    pub migrated_count: usize,
    pub plugin_ids: Vec<String>,
}

#[derive(Deserialize)]
struct LegacyPluginToml {
    #[serde(default)]
    version: Option<u32>,
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    instructions: Option<String>,
}
/// Curated seed listing in the official Mocon BYOC Marketplace catalog.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketplaceSeedEntry {
    pub id: &'static str,
    pub title: &'static str,
    pub category: &'static str,
    pub tier: PluginTier,
    pub summary: &'static str,
    pub template_kind: &'static str,
}

/// Self-hosted Team Private Plugin Registry Feed (§7.1 Team Tier & §7.2 Phase 2).
/// Serves SHA-256-locked and optionally Ed25519-signed [`PublishedPluginBundle`] packages.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrivatePluginRegistryFeed {
    pub format_version: u32,
    pub registry_id: String,
    pub generated_at_epoch_secs: u64,
    pub trusted_publishers: Vec<TrustedPublisherKey>,
    pub packages: Vec<PublishedPluginBundle>,
}

pub const SEED_CATALOG: &[MarketplaceSeedEntry] = &[
    MarketplaceSeedEntry {
        id: "claude-codex-quota-guard",
        title: "Claude Code & Codex Subscription Quota Guard",
        category: "Magpie FinOps",
        tier: PluginTier::Declarative,
        summary: "1-click takeover pack preventing Claude Pro/Max & Codex 5h/monthly allowance exhaustion with automatic local failover.",
        template_kind: "declarative",
    },
    MarketplaceSeedEntry {
        id: "homelab-smart-patrol",
        title: "Homelab NAS & Disk SMART Patrol",
        category: "Homelab & Storage",
        tier: PluginTier::Declarative,
        summary: "Inspects NAS ZFS/RAID scrub logs & SMART thresholds with OutcomeGate citation checks.",
        template_kind: "declarative",
    },
    MarketplaceSeedEntry {
        id: "coding-plan-quota-probe",
        title: "Coding Plan Subscription Quota Adapter",
        category: "Magpie FinOps",
        tier: PluginTier::JsonRpcDaemon,
        summary: "Out-of-process JSON-RPC 2.0 QuotaAdapter template polling periodic Coding Plan reset windows.",
        template_kind: "python-rpc",
    },
    MarketplaceSeedEntry {
        id: "code-patch-gate",
        title: "Isolated Git Patch & Test Verifier",
        category: "Developer Workflows",
        tier: PluginTier::Declarative,
        summary: "Binds Git commit snapshots to sandboxed test runs and Goal Mode Ralph-Loop auto-repair.",
        template_kind: "declarative",
    },
    MarketplaceSeedEntry {
        id: "im-webhook-hitl",
        title: "Feishu / Slack / Telegram HITL Approval Bridge",
        category: "Security & HITL",
        tier: PluginTier::JsonRpcDaemon,
        summary: "Forwards Lease-Detached HITL approval tickets to team IM channels via JSON-RPC 2.0.",
        template_kind: "ts-rpc",
    },
    MarketplaceSeedEntry {
        id: "log-scrubber-wasm",
        title: "Sandboxed Log Normalizer (WASM)",
        category: "WASM Text Tools",
        tier: PluginTier::WasmComponent,
        summary: "Fuel-bounded WebAssembly text-tool template compatible with Mocon single-string NL bridge.",
        template_kind: "wasm-wat",
    },
];

/// Audits a plugin directory on disk, validating manifest constraints, path safety,
/// permission scopes, trust rating, and deterministic multi-file SHA-256 package digest.
pub fn audit_plugin_dir(dir: &Path) -> Result<PluginAuditReport> {
    ensure!(
        dir.is_dir(),
        "plugin path '{}' is not a directory",
        dir.display()
    );
    let manifest_path = dir.join("mocon-plugin.toml");
    ensure!(
        manifest_path.is_file(),
        "missing mocon-plugin.toml in '{}'",
        dir.display()
    );
    let meta = fs::symlink_metadata(&manifest_path)?;
    ensure!(
        meta.is_file() && meta.len() <= MAX_MANIFEST_BYTES,
        "mocon-plugin.toml must be a regular file <= 16 KiB"
    );

    let raw_toml = fs::read_to_string(&manifest_path)?;
    let pkg: PackageToml =
        toml::from_str(&raw_toml).context("failed to parse mocon-plugin.toml")?;

    // Validate core manifest ID & version rules via mocon-kernel
    PluginManifest {
        id: pkg.id.clone(),
        title: pkg.title.clone(),
        version: pkg.version.clone(),
        tier: pkg.tier,
        permissions: pkg.permissions.clone(),
    }
    .validate()?;

    if let Some(ep) = &pkg.entrypoint {
        ensure_safe_relative_path(ep)?;
    }

    // Collect and sort all relative files deterministically for reproducible SHA-256 digest
    // (`mocon-signature.json` is excluded from the content hash so signing never mutates `package_sha256`).
    let mut file_blobs: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    collect_files_recursive(dir, dir, &mut file_blobs)?;
    let raw_sig_bytes = file_blobs.remove("mocon-signature.json");

    let mut hasher = Sha256::new();
    for (rel, bytes) in &file_blobs {
        hasher.update(rel.as_bytes());
        hasher.update([0u8]);
        hasher.update((bytes.len() as u64).to_le_bytes());
        hasher.update(bytes);
    }
    let package_sha256 = hex_encode(&hasher.finalize());

    let mut warnings = Vec::new();
    for perm in &pkg.permissions {
        if perm.ends_with(":*") {
            warnings.push(format!(
                "broad wildcard permission requested: '{perm}' (review carefully)"
            ));
        }
    }
    if pkg.tier == PluginTier::JsonRpcDaemon && pkg.entrypoint.is_none() {
        bail!("json-rpc-daemon plugin '{}' must specify `entrypoint`", pkg.id);
    }
    if pkg.tier == PluginTier::WasmComponent {
        let ep = pkg.entrypoint.as_deref().unwrap_or("tool.wasm");
        ensure!(
            file_blobs.contains_key(ep),
            "wasm-component plugin '{}' missing WASM binary '{}'",
            pkg.id,
            ep
        );
    }

    let mut signature: Option<PluginSignatureEnvelope> = None;
    let mut signature_valid = false;
    if let Some(sig_bytes) = raw_sig_bytes {
        match serde_json::from_slice::<PluginSignatureEnvelope>(&sig_bytes) {
            Ok(env) => {
                signature_valid = verify_signature_envelope(&pkg.id, &pkg.version, &package_sha256, &env, None).is_ok();
                if !signature_valid {
                    warnings.push("mocon-signature.json present but Ed25519 verification failed!".to_owned());
                }
                signature = Some(env);
            }
            Err(e) => {
                warnings.push(format!("invalid mocon-signature.json format: {e}"));
            }
        }
    }

    let trust_level = if matches!(pkg.tier, PluginTier::Declarative | PluginTier::WasmComponent)
        && pkg.permissions.is_empty()
    {
        PluginTrustLevel::Level1Sandboxed
    } else if signature_valid {
        PluginTrustLevel::Level2SignedVerified
    } else {
        PluginTrustLevel::Level2PermissionGated
    };

    Ok(PluginAuditReport {
        manifest: pkg,
        package_sha256,
        trust_level,
        files: file_blobs.keys().cloned().collect(),
        warnings,
        signature,
        signature_valid,
    })
}

fn canonical_signing_message(plugin_id: &str, version: &str, package_sha256: &str) -> String {
    format!("mocon-pkg-v1:{plugin_id}:{version}:{package_sha256}")
}

/// Generates a fresh Ed25519 publisher signing keypair (`mocon-plugin keygen`).
pub fn generate_publisher_keypair(publisher_id: &str) -> Result<PublisherSigningKeypair> {
    ensure!(
        !publisher_id.trim().is_empty(),
        "publisher_id cannot be empty"
    );
    let rng = SystemRandom::new();
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng)
        .map_err(|_| anyhow::anyhow!("failed to generate Ed25519 PKCS#8 keypair"))?;
    let kp = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref())
        .map_err(|_| anyhow::anyhow!("failed to parse generated Ed25519 keypair"))?;
    Ok(PublisherSigningKeypair {
        publisher_id: publisher_id.trim().to_owned(),
        public_key_b64: BASE64_STANDARD.encode(kp.public_key().as_ref()),
        pkcs8_der_b64: BASE64_STANDARD.encode(pkcs8.as_ref()),
    })
}

/// Signs a plugin directory with an Ed25519 PKCS#8 keypair and writes `mocon-signature.json`.
pub fn sign_plugin_dir(
    dir: &Path,
    publisher_id: &str,
    pkcs8_der_b64: &str,
) -> Result<PluginSignatureEnvelope> {
    let report = audit_plugin_dir(dir)?;
    let pkcs8_bytes = BASE64_STANDARD
        .decode(pkcs8_der_b64.trim())
        .context("invalid base64 Ed25519 PKCS#8 private key")?;
    let kp = Ed25519KeyPair::from_pkcs8(&pkcs8_bytes)
        .map_err(|_| anyhow::anyhow!("invalid Ed25519 PKCS#8 private key DER"))?;
    let msg = canonical_signing_message(
        &report.manifest.id,
        &report.manifest.version,
        &report.package_sha256,
    );
    let sig = kp.sign(msg.as_bytes());
    let env = PluginSignatureEnvelope {
        publisher_id: publisher_id.trim().to_owned(),
        algorithm: "ed25519".to_owned(),
        public_key_b64: BASE64_STANDARD.encode(kp.public_key().as_ref()),
        package_sha256: report.package_sha256,
        signature_b64: BASE64_STANDARD.encode(sig.as_ref()),
    };
    fs::write(
        dir.join("mocon-signature.json"),
        serde_json::to_string_pretty(&env)?,
    )?;
    Ok(env)
}

pub fn verify_signature_envelope(
    plugin_id: &str,
    version: &str,
    actual_sha256: &str,
    env: &PluginSignatureEnvelope,
    expected_pubkey_b64: Option<&str>,
) -> Result<()> {
    ensure!(
        env.algorithm.eq_ignore_ascii_case("ed25519"),
        "unsupported signature algorithm '{}'",
        env.algorithm
    );
    ensure!(
        env.package_sha256.eq_ignore_ascii_case(actual_sha256),
        "signature SHA-256 ({}) does not match package content SHA-256 ({actual_sha256})",
        env.package_sha256
    );
    if let Some(exp_pk) = expected_pubkey_b64 {
        ensure!(
            env.public_key_b64.trim() == exp_pk.trim(),
            "publisher public key mismatch against trusted keyring"
        );
    }
    let pub_bytes = BASE64_STANDARD
        .decode(env.public_key_b64.trim())
        .context("invalid base64 Ed25519 public key")?;
    let sig_bytes = BASE64_STANDARD
        .decode(env.signature_b64.trim())
        .context("invalid base64 Ed25519 signature")?;
    let msg = canonical_signing_message(plugin_id, version, actual_sha256);
    UnparsedPublicKey::new(&ED25519, &pub_bytes)
        .verify(msg.as_bytes(), &sig_bytes)
        .map_err(|_| anyhow::anyhow!("Ed25519 cryptographic signature verification failed"))?;
    Ok(())
}

/// Verifies `mocon-signature.json` inside `dir` against the live multi-file SHA-256 digest.
pub fn verify_plugin_dir_signature(
    dir: &Path,
    expected_pubkey_b64: Option<&str>,
) -> Result<PluginSignatureEnvelope> {
    let report = audit_plugin_dir(dir)?;
    let env = report
        .signature
        .context("plugin directory does not contain mocon-signature.json")?;
    verify_signature_envelope(
        &report.manifest.id,
        &report.manifest.version,
        &report.package_sha256,
        &env,
        expected_pubkey_b64,
    )?;
    Ok(env)
}

/// Runs automated pre-publish validation & sandbox execution smoke tests (`mocon-plugin test <dir>`).
pub fn test_plugin_dir(dir: &Path) -> Result<PluginSmokeTestReport> {
    let report = audit_plugin_dir(dir)?;
    let signature_verified = report.signature.as_ref().map(|_| report.signature_valid);
    if signature_verified == Some(false) {
        bail!("plugin contains an invalid Ed25519 signature");
    }

    let mut wasm_smoke_output = None;
    let mut wasm_fuel_consumed = None;
    if report.manifest.tier == PluginTier::WasmComponent {
        let ep = report.manifest.entrypoint.as_deref().unwrap_or("tool.wasm");
        let wasm_bytes = fs::read(dir.join(ep))?;
        let exec =
            execute_wasm_text_tool(&wasm_bytes, "mocon-smoke-input", WasmSandboxLimits::default())?;
        wasm_smoke_output = Some(exec.output);
        wasm_fuel_consumed = Some(exec.fuel_consumed);
    } else if report.manifest.tier == PluginTier::Declarative {
        let skill_path = dir.join("SKILL.md");
        ensure!(
            skill_path.is_file(),
            "declarative plugin '{}' should include SKILL.md",
            report.manifest.id
        );
    }

    // Verify clean mount & scoped-effects unmount on an isolated test Kernel
    let tmp = std::env::temp_dir().join(format!("mocon-plug-test-{}", report.manifest.id));
    if tmp.exists() {
        let _ = fs::remove_dir_all(&tmp);
    }
    let mgr = PluginRegistryManager::new(&tmp)?;
    mgr.install_from_dir(dir, Some(&report.package_sha256))?;
    let test_kernel = Kernel::new();
    mgr.mount_installed_onto_kernel(&test_kernel, &report.manifest.id)?;
    test_kernel.unmount(&report.manifest.id)?;
    let _ = fs::remove_dir_all(&tmp);

    Ok(PluginSmokeTestReport {
        plugin_id: report.manifest.id,
        tier: report.manifest.tier,
        audit_passed: true,
        signature_verified,
        kernel_mount_passed: true,
        wasm_smoke_output,
        wasm_fuel_consumed,
    })
}

/// Packages a plugin directory into a self-contained `.mocon-pkg.json` Marketplace bundle (`mocon-plugin publish`).
pub fn publish_plugin_bundle(
    dir: &Path,
    out_bundle_path: Option<&Path>,
) -> Result<PublishedPluginBundle> {
    let report = audit_plugin_dir(dir)?;
    if report.signature.is_some() && !report.signature_valid {
        bail!("refusing to publish package with invalid Ed25519 signature");
    }
    let mut raw_files = BTreeMap::new();
    collect_files_recursive(dir, dir, &mut raw_files)?;
    raw_files.remove("mocon-signature.json");

    let files_b64: BTreeMap<String, String> = raw_files
        .into_iter()
        .map(|(k, v)| (k, BASE64_STANDARD.encode(v)))
        .collect();

    let bundle = PublishedPluginBundle {
        format_version: 1,
        manifest: report.manifest,
        package_sha256: report.package_sha256,
        signature: report.signature,
        files_b64,
    };
    if let Some(out) = out_bundle_path {
        if let Some(parent) = out.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        fs::write(out, serde_json::to_string_pretty(&bundle)?)?;
    }
    Ok(bundle)
}

/// Converts a standalone `SKILL.md` folder (or single `SKILL.md` file with optional YAML frontmatter)
/// into a canonical Level-1 verified Mocon plugin directory (`mocon-plugin import-skill`).
pub fn import_skill_markdown(
    skill_source: &Path,
    target_dir: &Path,
    override_id: Option<&str>,
) -> Result<PluginAuditReport> {
    let skill_file = if skill_source.is_dir() {
        skill_source.join("SKILL.md")
    } else {
        skill_source.to_path_buf()
    };
    ensure!(
        skill_file.is_file(),
        "SKILL.md not found at '{}'",
        skill_file.display()
    );
    let raw_md = fs::read_to_string(&skill_file)?;

    // Parse optional YAML frontmatter (`---\nname: ...\ndescription: ...\n---`)
    let mut parsed_name: Option<String> = None;
    let mut parsed_desc: Option<String> = None;
    if let Some(rest) = raw_md.strip_prefix("---")
        && let Some((front, _body)) = rest.split_once("\n---")
    {
        for line in front.lines() {
            if let Some((k, v)) = line.split_once(':') {
                let key = k.trim();
                let val = v.trim().trim_matches('"').trim_matches('\'');
                if key == "name" && !val.is_empty() {
                    parsed_name = Some(val.to_owned());
                } else if key == "description" && !val.is_empty() {
                    parsed_desc = Some(val.to_owned());
                }
            }
        }
    }

    let fallback_folder = skill_source
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("imported-skill");
    let raw_id = override_id
        .or(parsed_name.as_deref())
        .unwrap_or(fallback_folder);
    let clean_id = {
        let s = sanitize_plugin_id(raw_id);
        if s.is_empty() {
            "imported-skill".to_owned()
        } else {
            s
        }
    };
    let title = parsed_name.unwrap_or_else(|| clean_id.clone());
    let description = parsed_desc
        .unwrap_or_else(|| format!("Imported SKILL.md declarative workflow ({clean_id})"));

    fs::create_dir_all(target_dir)?;
    let pkg = PackageToml {
        id: clean_id.clone(),
        title,
        version: "0.1.0".to_owned(),
        description,
        tier: PluginTier::Declarative,
        permissions: BTreeSet::new(),
        capabilities: vec![format!("skill.{clean_id}")],
        entrypoint: None,
        args: Vec::new(),
        single_string_tool: Some(clean_id.replace('-', "_")),
        commercial: None,
    };
    fs::write(
        target_dir.join("mocon-plugin.toml"),
        toml::to_string_pretty(&pkg)?,
    )?;
    fs::write(target_dir.join("SKILL.md"), raw_md)?;
    audit_plugin_dir(target_dir)
}

/// Audits and converts in-memory `SKILL.md` markdown content (e.g. fetched from a GitHub raw URL)
/// into a canonical Mocon plugin directory, verifying optional `--sha256` digest lock against either
/// the raw `SKILL.md` SHA-256 or the packaged multi-file SHA-256!
pub fn import_skill_markdown_from_str(
    raw_md: &str,
    target_dir: &Path,
    override_id: Option<&str>,
    expected_sha256: Option<&str>,
) -> Result<(String, PluginAuditReport)> {
    let raw_sha256 = hex_encode(&Sha256::digest(raw_md.as_bytes()));
    let tmp_skill_dir = target_dir.join(".raw-skill-src");
    fs::create_dir_all(&tmp_skill_dir)?;
    let skill_path = tmp_skill_dir.join("SKILL.md");
    fs::write(&skill_path, raw_md)?;
    let out_pkg_dir = target_dir.join("pkg");
    let report = import_skill_markdown(&skill_path, &out_pkg_dir, override_id)?;
    let _ = fs::remove_dir_all(&tmp_skill_dir);
    if let Some(exp) = expected_sha256.map(str::trim).filter(|s| !s.is_empty()) {
        ensure!(
            raw_sha256.eq_ignore_ascii_case(exp)
                || report.package_sha256.eq_ignore_ascii_case(exp),
            "remote SKILL.md SHA-256 lock mismatch: expected {exp}, got raw={raw_sha256} / pkg={}",
            report.package_sha256
        );
    }
    Ok((raw_sha256, report))
}

/// Scaffolds a ready-to-develop plugin project directory for external developers.
pub fn scaffold_plugin(target_dir: &Path, id: &str, template_kind: &str) -> Result<PluginAuditReport> {
    fs::create_dir_all(target_dir)
        .with_context(|| format!("failed to create '{}'", target_dir.display()))?;

    match template_kind {
        "declarative" => {
            let toml_text = format!(
                r#"id = "{id}"
title = "{id} Workflow"
version = "0.1.0"
description = "Declarative Mocon BYOC workflow skill with single-string tool bridge"
tier = "declarative"
capabilities = ["workflow.{id}"]
single_string_tool = "{tool_name}"
"#,
                tool_name = id.replace('-', "_")
            );
            let skill_md = format!(
                "# {id}\n\n## Instructions\n1. Retrieve verified local evidence first.\n2. Submit deliverable through Mocon `OutcomeGate` before completing.\n"
            );
            fs::write(target_dir.join("mocon-plugin.toml"), toml_text)?;
            fs::write(target_dir.join("SKILL.md"), skill_md)?;
        }

        "python-rpc" => {
            let toml_text = format!(
                r#"id = "{id}"
title = "{id} (Python JSON-RPC Plugin)"
version = "0.1.0"
description = "Out-of-process JSON-RPC 2.0 plugin compatible with Mocon & DSH"
tier = "json-rpc-daemon"
entrypoint = "plugin.py"
permissions = ["net:egress:https"]
capabilities = ["quota.adapter.{id}"]
"#
            );
            let py_script = format!(
                r#"#!/usr/bin/env python3
"""Mocon Tier-2 JSON-RPC 2.0 stdio daemon plugin template."""
import json, sys

for raw in sys.stdin:
    req = json.loads(raw)
    method = req.get("method")
    req_id = req.get("id")
    if method == "mocon.plugin.describe":
        result = {{
            "id": "{id}",
            "title": "{id} Python Daemon",
            "version": "0.1.0",
            "permissions": ["net:egress:https"],
            "capabilities": ["quota.adapter.{id}"],
            "tools": [{{
                "name": "{tool}",
                "description": "Query live quota or execute custom logic",
                "single_string_bridge": True,
                "input_schema": {{"type": "object", "properties": {{"text": {{"type": "string"}}}}}}
            }}]
        }}
    else:
        result = {{"ok": True, "echo_method": method, "params": req.get("params")}}
    sys.stdout.write(json.dumps({{"jsonrpc": "2.0", "id": req_id, "result": result}}) + "\n")
    sys.stdout.flush()
"#,
                tool = id.replace('-', "_")
            );
            fs::write(target_dir.join("mocon-plugin.toml"), toml_text)?;
            fs::write(target_dir.join("plugin.py"), py_script)?;
        }

        "ts-rpc" => {
            let toml_text = format!(
                r#"id = "{id}"
title = "{id} (TypeScript/Node JSON-RPC Plugin)"
version = "0.1.0"
description = "Out-of-process Node/TS JSON-RPC 2.0 HITL & tool plugin"
tier = "json-rpc-daemon"
entrypoint = "plugin.mjs"
permissions = ["net:egress:webhook"]
capabilities = ["hitl.channel.{id}"]
"#
            );
            let mjs_script = format!(
                r#"import readline from 'node:readline';

const rl = readline.createInterface({{ input: process.stdin, terminal: false }});
rl.on('line', (line) => {{
  const req = JSON.parse(line);
  const result = req.method === 'mocon.plugin.describe'
    ? {{
        id: '{id}',
        title: '{id} Node Daemon',
        version: '0.1.0',
        permissions: ['net:egress:webhook'],
        capabilities: ['hitl.channel.{id}'],
        tools: []
      }}
    : {{ delivered: true }};
  process.stdout.write(JSON.stringify({{ jsonrpc: '2.0', id: req.id, result }}) + '\n');
}});
"#
            );
            fs::write(target_dir.join("mocon-plugin.toml"), toml_text)?;
            fs::write(target_dir.join("plugin.mjs"), mjs_script)?;
        }

        "wasm-wat" => {
            let toml_text = format!(
                r#"id = "{id}"
title = "{id} (Sandboxed WASM Text Tool)"
version = "0.1.0"
description = "Fuel-bounded WebAssembly single-string text tool"
tier = "wasm-component"
entrypoint = "tool.wasm"
capabilities = ["wasm.tool.{id}"]
single_string_tool = "{tool_name}"
"#,
                tool_name = id.replace('-', "_")
            );
            let wat_source = r#"(module
  (memory (export "memory") 1)
  (func (export "buffer") (result i32)
    i32.const 64)
  (func (export "run") (param $len i32) (result i32)
    (local.get $len))
)
"#;
            let compiled_wasm =
                wat::parse_str(wat_source).context("failed to assemble template WAT")?;
            fs::write(target_dir.join("mocon-plugin.toml"), toml_text)?;
            fs::write(target_dir.join("tool.wat"), wat_source)?;
            fs::write(target_dir.join("tool.wasm"), compiled_wasm)?;
        }

        "go-rpc" => {
            let toml_text = format!(
                r#"id = "{id}"
title = "{id} (Go JSON-RPC 2.0 Plugin)"
version = "0.1.0"
description = "Out-of-process Go JSON-RPC 2.0 plugin daemon"
tier = "json-rpc-daemon"
entrypoint = "main.go"
permissions = ["net:egress:https"]
capabilities = ["tool.go.{id}"]
"#
            );
            let go_src = format!(
                r#"package main

import (
	"bufio"
	"encoding/json"
	"os"
)

func main() {{
	sc := bufio.NewScanner(os.Stdin)
	enc := json.NewEncoder(os.Stdout)
	for sc.Scan() {{
		var req map[string]any
		if err := json.Unmarshal(sc.Bytes(), &req); err != nil {{
			continue
		}}
		method, _ := req["method"].(string)
		var res any
		if method == "mocon.plugin.describe" {{
			res = map[string]any{{
				"id": "{id}",
				"title": "{id} Go Daemon",
				"version": "0.1.0",
				"permissions": []string{{"net:egress:https"}},
				"capabilities": []string{{"tool.go.{id}"}},
				"tools": []map[string]any{{{{
					"name": "{tool}",
					"description": "Execute Go JSON-RPC tool",
					"single_string_bridge": true,
					"input_schema": map[string]any{{"type": "object", "properties": map[string]any{{"text": map[string]any{{"type": "string"}}}}}},
				}}}},
			}}
		}} else {{
			res = map[string]any{{"ok": true, "method": method}}
		}}
		_ = enc.Encode(map[string]any{{"jsonrpc": "2.0", "id": req["id"], "result": res}})
	}}
}}
"#,
                tool = id.replace('-', "_")
            );
            fs::write(target_dir.join("mocon-plugin.toml"), toml_text)?;
            fs::write(target_dir.join("main.go"), go_src)?;
        }

        other => bail!(
            "unsupported template kind '{other}' (choose declarative | wasm-wat | python-rpc | ts-rpc | go-rpc)"
        ),
    }

    audit_plugin_dir(target_dir)
}

/// Manages installed plugin directories, SHA-256 lock verification, Ed25519 trusted publisher keyring,
/// explicit user permission grants, 32-version rollback history, and dynamic mounting into [`Kernel`].
#[derive(Clone)]
pub struct PluginRegistryManager {
    plugins_root: PathBuf,
    versions_root: PathBuf,
    keyring_file: PathBuf,
    permissions_file: PathBuf,
    licenses_file: PathBuf,
}

impl PluginRegistryManager {
    pub fn new(data_root: &Path) -> Result<Self> {
        let plugins_root = data_root.join("plugins");
        let versions_root = data_root.join(".plugin-revisions");
        fs::create_dir_all(&plugins_root)?;
        fs::create_dir_all(&versions_root)?;
        Ok(Self {
            plugins_root,
            versions_root,
            keyring_file: data_root.join("trusted-publishers.json"),
            permissions_file: data_root.join("granted-permissions.json"),
            licenses_file: data_root.join("commercial-licenses.json"),
        })
    }

    pub fn list_active_commercial_licenses(
        &self,
    ) -> Result<BTreeMap<String, AnonymousPluginLicenseClaims>> {
        if !self.licenses_file.is_file() {
            return Ok(BTreeMap::new());
        }
        let raw = fs::read_to_string(&self.licenses_file)?;
        Ok(serde_json::from_str(&raw).unwrap_or_default())
    }

    /// Offline-verifies an Accountless `mplic_...` Ed25519 commercial plugin voucher against the
    /// trusted publisher keyring, computes creator/marketplace revenue split, and activates it locally.
    pub fn activate_commercial_license(
        &self,
        token: &str,
        now_epoch_secs: u64,
    ) -> Result<(AnonymousPluginLicenseClaims, CommercialRevenueSplit)> {
        let keyring = self.list_trusted_publishers()?;
        ensure!(
            !keyring.is_empty(),
            "no trusted publisher keys registered; trust the commercial plugin publisher's Ed25519 key first"
        );
        let mut last_err = None;
        for trusted in &keyring {
            match verify_anonymous_plugin_license_token(token, &trusted.public_key_b64, now_epoch_secs)
            {
                Ok((claims, split)) if claims.publisher_id == trusted.publisher_id => {
                    let mut all = self.list_active_commercial_licenses()?;
                    all.insert(claims.plugin_id.clone(), claims.clone());
                    fs::write(&self.licenses_file, serde_json::to_string_pretty(&all)?)?;
                    return Ok((claims, split));
                }
                Ok(_) => {
                    last_err = Some(anyhow::anyhow!(
                        "voucher publisher_id does not match signing public key owner"
                    ));
                }
                Err(e) => last_err = Some(e),
            }
        }
        Err(last_err.unwrap_or_else(|| anyhow::anyhow!("failed to verify mplic_ license voucher")))
    }

    pub fn trust_publisher_key(&self, publisher_id: &str, public_key_b64: &str) -> Result<TrustedPublisherKey> {
        let raw_pk = BASE64_STANDARD
            .decode(public_key_b64.trim())
            .context("invalid base64 Ed25519 public key")?;
        ensure!(raw_pk.len() == 32, "Ed25519 public key must be 32 bytes");
        let mut current = self.list_trusted_publishers()?;
        current.retain(|k| k.publisher_id != publisher_id.trim());
        let entry = TrustedPublisherKey {
            publisher_id: publisher_id.trim().to_owned(),
            public_key_b64: public_key_b64.trim().to_owned(),
        };
        current.push(entry.clone());
        current.sort_by(|a, b| a.publisher_id.cmp(&b.publisher_id));
        fs::write(&self.keyring_file, serde_json::to_string_pretty(&current)?)?;
        Ok(entry)
    }

    pub fn list_trusted_publishers(&self) -> Result<Vec<TrustedPublisherKey>> {
        if !self.keyring_file.is_file() {
            return Ok(Vec::new());
        }
        let raw = fs::read_to_string(&self.keyring_file)?;
        Ok(serde_json::from_str(&raw).unwrap_or_default())
    }

    /// Grants explicit user consent for OS permissions declared by a Tier-2 (`Level2PermissionGated`) plugin.
    pub fn grant_plugin_permissions(
        &self,
        plugin_id: &str,
        permissions: BTreeSet<String>,
    ) -> Result<BTreeSet<String>> {
        let mut map = self.list_all_granted_permissions()?;
        map.insert(plugin_id.to_owned(), permissions.clone());
        fs::write(&self.permissions_file, serde_json::to_string_pretty(&map)?)?;
        Ok(permissions)
    }

    pub fn list_all_granted_permissions(&self) -> Result<BTreeMap<String, BTreeSet<String>>> {
        if !self.permissions_file.is_file() {
            return Ok(BTreeMap::new());
        }
        let raw = fs::read_to_string(&self.permissions_file)?;
        Ok(serde_json::from_str(&raw).unwrap_or_default())
    }

    /// Verifies that all OS permissions declared in `report.manifest.permissions` have been
    /// explicitly granted by the user (or that the plugin is signed by a trusted publisher in the keyring).
    pub fn check_execution_consent(&self, report: &PluginAuditReport) -> Result<()> {
        if report.manifest.permissions.is_empty() {
            return Ok(());
        }
        if report.signature_valid
            && let Some(sig) = &report.signature
            && self.list_trusted_publishers()?.iter().any(|k| {
                k.publisher_id == sig.publisher_id && k.public_key_b64 == sig.public_key_b64
            })
        {
            return Ok(());
        }
        let all_grants = self.list_all_granted_permissions()?;
        let granted = all_grants.get(&report.manifest.id);
        for req_perm in &report.manifest.permissions {
            let ok = granted.is_some_and(|set| set.contains(req_perm) || set.contains("*"));
            ensure!(
                ok,
                "Tier-2 plugin '{}' requires unapproved permission '{}' — call `market.permissions.grant` or trust its Ed25519 publisher key first",
                report.manifest.id,
                req_perm
            );
        }
        Ok(())
    }

    /// Extracts, verifies Ed25519 signature & SHA-256 integrity, and atomically installs a `.mocon-pkg.json` bundle.
    pub fn install_bundle(
        &self,
        bundle: &PublishedPluginBundle,
        require_trusted_signature: bool,
    ) -> Result<PluginAuditReport> {
        if require_trusted_signature {
            let sig = bundle
                .signature
                .as_ref()
                .context("bundle is unsigned, but require_trusted_signature=true")?;
            let keyring = self.list_trusted_publishers()?;
            let trusted = keyring
                .iter()
                .find(|k| k.publisher_id == sig.publisher_id)
                .with_context(|| {
                    format!(
                        "publisher '{}' is not in trusted publisher keyring",
                        sig.publisher_id
                    )
                })?;
            verify_signature_envelope(
                &bundle.manifest.id,
                &bundle.manifest.version,
                &bundle.package_sha256,
                sig,
                Some(&trusted.public_key_b64),
            )?;
        } else if let Some(sig) = &bundle.signature {
            verify_signature_envelope(
                &bundle.manifest.id,
                &bundle.manifest.version,
                &bundle.package_sha256,
                sig,
                None,
            )?;
        }

        let staging = self
            .versions_root
            .join(format!(".bundle-staging-{}", bundle.manifest.id));
        if staging.exists() {
            let _ = fs::remove_dir_all(&staging);
        }
        fs::create_dir_all(&staging)?;

        for (rel_path, b64_data) in &bundle.files_b64 {
            ensure_safe_relative_path(rel_path)?;
            let raw = BASE64_STANDARD
                .decode(b64_data.trim())
                .with_context(|| format!("invalid base64 payload for '{rel_path}'"))?;
            let dst = staging.join(rel_path);
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(dst, raw)?;
        }
        if let Some(sig) = &bundle.signature {
            fs::write(
                staging.join("mocon-signature.json"),
                serde_json::to_string_pretty(sig)?,
            )?;
        }

        let installed = self.install_from_dir(&staging, Some(&bundle.package_sha256))?;
        let _ = fs::remove_dir_all(&staging);
        Ok(installed)
    }

    pub fn plugins_root(&self) -> &Path {
        &self.plugins_root
    }

    /// Audits `source_dir`, verifies optional `expected_sha256` lock, snapshots any previous
    /// installed version for instant rollback (up to 32 revisions), and installs atomically.
    pub fn install_from_dir(
        &self,
        source_dir: &Path,
        expected_sha256: Option<&str>,
    ) -> Result<PluginAuditReport> {
        let report = audit_plugin_dir(source_dir)?;
        if let Some(expected) = expected_sha256 {
            ensure!(
                report.package_sha256.eq_ignore_ascii_case(expected.trim()),
                "SHA-256 digest mismatch: expected {}, actual {}",
                expected.trim(),
                report.package_sha256
            );
        }

        let dest = self.plugins_root.join(&report.manifest.id);
        if dest.is_dir() {
            self.snapshot_for_rollback(&report.manifest.id, &dest)?;
            fs::remove_dir_all(&dest)?;
        }
        copy_dir_recursive(source_dir, &dest)?;
        Ok(report)
    }

    /// Scaffolds and installs one of the curated [`SEED_CATALOG`] starter packages in one step.
    pub fn install_seed_package(&self, seed_id: &str) -> Result<PluginAuditReport> {
        let Some(entry) = SEED_CATALOG.iter().find(|e| e.id == seed_id) else {
            bail!("unknown seed marketplace package '{seed_id}'");
        };
        let staging = self.versions_root.join(format!(".staging-{}", entry.id));
        if staging.exists() {
            let _ = fs::remove_dir_all(&staging);
        }
        let report = scaffold_plugin(&staging, entry.id, entry.template_kind)?;
        let installed = self.install_from_dir(&staging, Some(&report.package_sha256))?;
        let _ = fs::remove_dir_all(&staging);
        Ok(installed)
    }

    /// Scans a legacy Mocon `plugins/` directory (containing 60+ `plugin.toml` or `<folder>.toml` packages),
    /// converts each into a canonical SHA-256-audited zero-privilege Declarative plugin (`mocon-plugin.toml` + `SKILL.md`),
    /// installs it into the marketplace registry, and optionally hot-mounts it onto [`Kernel`].
    pub fn migrate_legacy_plugins_dir(
        &self,
        legacy_plugins_root: &Path,
        kernel: Option<&Kernel>,
    ) -> Result<LegacyMigrationSummary> {
        ensure!(
            legacy_plugins_root.is_dir(),
            "legacy plugins directory '{}' does not exist",
            legacy_plugins_root.display()
        );

        let mut subdirs: Vec<PathBuf> = fs::read_dir(legacy_plugins_root)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.is_dir())
            .collect();
        subdirs.sort();

        let mut migrated_ids = Vec::new();
        for dir in subdirs {
            let Some(folder_name) = dir.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            let candidate_toml = if dir.join("plugin.toml").is_file() {
                Some(dir.join("plugin.toml"))
            } else if dir.join(format!("{folder_name}.toml")).is_file() {
                Some(dir.join(format!("{folder_name}.toml")))
            } else {
                fs::read_dir(&dir)?
                    .filter_map(|e| e.ok().map(|e| e.path()))
                    .find(|p| {
                        p.is_file()
                            && p.extension().and_then(|x| x.to_str()) == Some("toml")
                            && p.file_name().and_then(|x| x.to_str()) != Some("Cargo.toml")
                    })
            };

            let raw_toml = match candidate_toml {
                Some(p) => fs::read_to_string(&p).unwrap_or_default(),
                None => String::new(),
            };
            let parsed: LegacyPluginToml = toml::from_str(&raw_toml).unwrap_or(LegacyPluginToml {
                version: Some(1),
                kind: Some(folder_name.to_owned()),
                title: None,
                description: None,
                instructions: None,
            });

            let raw_id = parsed.kind.as_deref().unwrap_or(folder_name);
            let sanitized_id = sanitize_plugin_id(raw_id);
            if sanitized_id.is_empty() {
                continue;
            }
            let title = parsed
                .title
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| format!("Mocon Skill · {sanitized_id}"));
            let description = parsed
                .description
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| format!("Migrated zero-privilege Mocon capability '{sanitized_id}'"));
            let instructions = parsed.instructions.unwrap_or_default();
            let ver_num = parsed.version.unwrap_or(1);

            let pkg = PackageToml {
                id: sanitized_id.clone(),
                title: title.clone(),
                version: format!("0.{ver_num}.0"),
                description: description.clone(),
                tier: PluginTier::Declarative,
                permissions: BTreeSet::new(),
                capabilities: vec![format!("legacy.skill.{sanitized_id}")],
                entrypoint: Some("SKILL.md".to_owned()),
                args: Vec::new(),
                single_string_tool: Some(format!("skill_{}", sanitized_id.replace('-', "_"))),
                commercial: None,
            };

            let staging = self
                .versions_root
                .join(format!(".staging-legacy-{sanitized_id}"));
            if staging.exists() {
                let _ = fs::remove_dir_all(&staging);
            }
            fs::create_dir_all(&staging)?;
            fs::write(
                staging.join("mocon-plugin.toml"),
                toml::to_string_pretty(&pkg)?,
            )?;
            fs::write(
                staging.join("SKILL.md"),
                format!("# {title}\n\n{description}\n\n## Instructions\n\n{instructions}\n"),
            )?;

            let audit = audit_plugin_dir(&staging)?;
            self.install_from_dir(&staging, Some(&audit.package_sha256))?;
            let _ = fs::remove_dir_all(&staging);

            if let Some(k) = kernel {
                self.mount_installed_onto_kernel(k, &sanitized_id)?;
            }
            migrated_ids.push(sanitized_id);
        }

        Ok(LegacyMigrationSummary {
            migrated_count: migrated_ids.len(),
            plugin_ids: migrated_ids,
        })
    }

    /// Rolls `plugin_id` back to its most recent snapshot revision.
    pub fn rollback(&self, plugin_id: &str) -> Result<PluginAuditReport> {
        let hist_dir = self.versions_root.join(plugin_id);
        ensure!(
            hist_dir.is_dir(),
            "no rollback revisions found for plugin '{}'",
            plugin_id
        );
        let mut revs: Vec<PathBuf> = fs::read_dir(&hist_dir)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.is_dir())
            .collect();
        revs.sort();
        let Some(latest_backup) = revs.pop() else {
            bail!("no rollback revisions available for plugin '{}'", plugin_id);
        };

        let dest = self.plugins_root.join(plugin_id);
        if dest.exists() {
            fs::remove_dir_all(&dest)?;
        }
        copy_dir_recursive(&latest_backup, &dest)?;
        fs::remove_dir_all(&latest_backup)?;
        audit_plugin_dir(&dest)
    }

    pub fn list_installed(&self) -> Result<Vec<PluginAuditReport>> {
        let mut out = Vec::new();
        if !self.plugins_root.is_dir() {
            return Ok(out);
        }
        for entry in fs::read_dir(&self.plugins_root)? {
            let path = entry?.path();
            if path.is_dir() && path.join("mocon-plugin.toml").is_file() {
                out.push(audit_plugin_dir(&path)?);
            }
        }
        out.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
        Ok(out)
    }

    /// Exports all installed plugins in this registry as a self-contained [`PrivatePluginRegistryFeed`]
    /// so a Team / Homelab Hub can host its own private plugin source for peer nodes.
    pub fn export_private_registry_feed(
        &self,
        registry_id: &str,
        generated_at_epoch_secs: u64,
    ) -> Result<PrivatePluginRegistryFeed> {
        let mut packages = Vec::new();
        if self.plugins_root.is_dir() {
            for entry in fs::read_dir(&self.plugins_root)? {
                let path = entry?.path();
                if path.is_dir() && path.join("mocon-plugin.toml").is_file() {
                    packages.push(publish_plugin_bundle(&path, None)?);
                }
            }
        }
        packages.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
        Ok(PrivatePluginRegistryFeed {
            format_version: 1,
            registry_id: registry_id.trim().to_owned(),
            generated_at_epoch_secs,
            trusted_publishers: self.list_trusted_publishers()?,
            packages,
        })
    }

    /// Mounts (or hot-reloads) an installed disk plugin onto [`Kernel`].
    pub fn mount_installed_onto_kernel(
        &self,
        kernel: &Kernel,
        plugin_id: &str,
    ) -> Result<PluginAuditReport> {
        let dir = self.plugins_root.join(plugin_id);
        let report = audit_plugin_dir(&dir)?;
        if let Some(ref pricing) = report.manifest.commercial
            && pricing.price_usd_cents > 0
        {
            let now_ts = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let licenses = self.list_active_commercial_licenses()?;
            let has_valid = licenses.get(plugin_id).is_some_and(|lic| {
                lic.publisher_id == pricing.creator_publisher_id
                    && lic.expires_at_epoch_secs > now_ts
            });
            ensure!(
                has_valid,
                "commercial plugin '{}' (${:.2}) requires an activated anonymous Ed25519 license voucher (`mplic_...`)",
                plugin_id,
                (pricing.price_usd_cents as f64) / 100.0
            );
        }
        let _ = kernel.unmount(plugin_id);

        match report.manifest.tier {
            PluginTier::WasmComponent => {
                let ep = report
                    .manifest
                    .entrypoint
                    .as_deref()
                    .unwrap_or("tool.wasm");
                let wasm_bytes = fs::read(dir.join(ep))?;
                let wasm_plugin = WasmTextToolPlugin::new(
                    &report.manifest.id,
                    &report.manifest.title,
                    &report.manifest.description,
                    wasm_bytes,
                );
                mount_plugin(kernel, &wasm_plugin)?;
            }
            PluginTier::Declarative | PluginTier::JsonRpcDaemon | PluginTier::NativeRust => {
                let manifest = PluginManifest {
                    id: report.manifest.id.clone(),
                    title: report.manifest.title.clone(),
                    version: report.manifest.version.clone(),
                    tier: report.manifest.tier,
                    permissions: report.manifest.permissions.clone(),
                };
                let caps = report.manifest.capabilities.clone();
                let tool_opt = report.manifest.single_string_tool.clone();
                let desc = report.manifest.description.clone();
                let pid = report.manifest.id.clone();

                kernel.mount_with(manifest, |scope| {
                    for cap in caps {
                        scope.register_capability(cap, 1, BTreeMap::new())?;
                    }
                    if let Some(tool_name) = tool_opt {
                        scope.register_tool(
                            tool_name,
                            desc.clone(),
                            true,
                            json!({
                                "type": "object",
                                "properties": { "text": { "type": "string" } },
                                "required": ["text"]
                            }),
                        )?;
                    }
                    scope.register_ui_contribution(
                        "console.market",
                        format!("Plugin · {pid}"),
                        json!({
                            "description": desc,
                            "sha256": report.package_sha256,
                            "trust_level": report.trust_level,
                        }),
                    );
                    Ok(())
                })?;
            }
        }
        Ok(report)
    }

    fn snapshot_for_rollback(&self, plugin_id: &str, current_dir: &Path) -> Result<()> {
        let hist_dir = self.versions_root.join(plugin_id);
        fs::create_dir_all(&hist_dir)?;
        let mut revs: Vec<PathBuf> = fs::read_dir(&hist_dir)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.is_dir())
            .collect();
        revs.sort();
        while revs.len() >= MAX_ROLLBACK_REVISIONS {
            let oldest = revs.remove(0);
            let _ = fs::remove_dir_all(oldest);
        }
        let next_idx = revs.len() + 1;
        let snap_path = hist_dir.join(format!("rev-{next_idx:04}"));
        copy_dir_recursive(current_dir, &snap_path)
    }
}

fn ensure_safe_relative_path(rel: &str) -> Result<()> {
    let p = Path::new(rel);
    ensure!(!p.is_absolute(), "path '{rel}' must be relative");
    for comp in p.components() {
        ensure!(
            matches!(comp, Component::Normal(_)),
            "path '{rel}' contains disallowed traversal component"
        );
    }
    Ok(())
}

fn collect_files_recursive(
    root: &Path,
    current: &Path,
    out: &mut BTreeMap<String, Vec<u8>>,
) -> Result<()> {
    for entry in fs::read_dir(current)? {
        let entry = entry?;
        let meta = entry.metadata()?;
        let path = entry.path();
        if meta.is_dir() {
            collect_files_recursive(root, &path, out)?;
        } else if meta.is_file() {
            let rel = path
                .strip_prefix(root)?
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            out.insert(rel, fs::read(&path)?);
        }
    }
    Ok(())
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir_recursive(&path, &target)?;
        } else {
            fs::copy(&path, &target)?;
        }
    }
    Ok(())
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

fn sanitize_plugin_id(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if (ch == '-' || ch == '_') && !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
        if out.len() >= 48 {
            break;
        }
    }
    out.trim_matches('-').to_owned()
}

/// Shared CLI runner powering both `mocon-plugin <cmd>` and flagship `mocon --byoc-plugin <cmd>`.
pub fn run_plugin_cli_from_args(mut args: Vec<String>) -> Result<()> {
    let mut data_dir = std::env::var_os("MOCON_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(".mocon-byoc-data"));

    if let Some(pos) = args.iter().position(|a| a == "--data-dir") {
        if pos + 1 >= args.len() {
            bail!("--data-dir requires <PATH>");
        }
        data_dir = PathBuf::from(args.remove(pos + 1));
        args.remove(pos);
    }

    if args.is_empty() || matches!(args[0].as_str(), "--help" | "-h" | "help") {
        println!(
            "Usage: mocon-plugin [--data-dir <PATH>] <command>\n\
             Commands:\n  \
               catalog                                  List official BYOC seed marketplace packages\n  \
               init <id> [--kind declarative|wasm-wat|python-rpc|ts-rpc|go-rpc] [--out <DIR>]\n  \
               dev <dir> [--sample <TEXT>]              Audit, smoke-test & hot-stage plugin into local registry\n  \
               test <dir>                               Run sandbox & kernel mount smoke tests\n  \
               audit <dir>                              Audit manifest, permissions, Ed25519 sig & SHA-256\n  \
               keygen <publisher-id> [--out <FILE>]     Generate Ed25519 publisher signing keypair\n  \
               sign <dir> --key <FILE>                  Sign plugin directory with Ed25519 private key\n  \
               verify <dir> [--pubkey <B64>]            Verify plugin Ed25519 signature & SHA-256\n  \
               publish <dir> [--out <BUNDLE.json>]      Package signed distributable .mocon-pkg.json bundle\n  \
               install-bundle <BUNDLE.json> [--strict]  Verify & install a .mocon-pkg.json bundle\n  \
               import-skill <SKILL.md|DIR> [--out <D>]  Convert standalone SKILL.md into Level-1 plugin\n  \
               install <dir> [--sha256 <DIGEST>]        Atomically install package with rollback snapshot\n  \
               install-seed <seed-id>                   Install a starter package from official catalog\n  \
               migrate-legacy <legacy-plugins-dir>      Convert & install legacy Mocon plugins/* directory\n  \
               list                                     List installed packages\n  \
               rollback <id>                            Roll back package to previous snapshot revision"
        );
        return Ok(());
    }

    match args[0].as_str() {
        "migrate-legacy" => {
            let dir = args
                .get(1)
                .context("usage: mocon-plugin migrate-legacy <legacy-plugins-dir>")?;
            let mgr = PluginRegistryManager::new(&data_dir)?;
            let summary = mgr.migrate_legacy_plugins_dir(Path::new(dir), None)?;
            println!("{}", serde_json::to_string_pretty(&summary)?);
        }
        "catalog" => {
            println!("{}", serde_json::to_string_pretty(&SEED_CATALOG)?);
        }
        "init" => {
            let id = args.get(1).context("usage: mocon-plugin init <id>")?.clone();
            let mut kind = "declarative".to_owned();
            let mut out_dir = PathBuf::from(&id);
            let mut idx = 2;
            while idx < args.len() {
                match args[idx].as_str() {
                    "--kind" => {
                        kind = args.get(idx + 1).context("--kind requires value")?.clone();
                        idx += 2;
                    }
                    "--out" => {
                        out_dir = PathBuf::from(args.get(idx + 1).context("--out requires path")?);
                        idx += 2;
                    }
                    other => bail!("unknown flag '{other}'"),
                }
            }
            let report = scaffold_plugin(&out_dir, &id, &kind)?;
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        "test" => {
            let dir = args.get(1).context("usage: mocon-plugin test <dir>")?;
            let rep = test_plugin_dir(Path::new(dir))?;
            println!("{}", serde_json::to_string_pretty(&rep)?);
        }
        "dev" => {
            let dir = args
                .get(1)
                .context("usage: mocon-plugin dev <dir> [--sample <TEXT>]")?;
            let sample = if args.get(2).map(String::as_str) == Some("--sample") {
                Some(args.get(3).context("--sample requires <TEXT>")?.as_str())
            } else {
                None
            };
            let path = Path::new(dir);
            let audit = audit_plugin_dir(path)?;
            let mut smoke = test_plugin_dir(path)?;
            if let Some(sample_input) = sample
                && audit.manifest.tier == PluginTier::WasmComponent
            {
                let ep = audit
                    .manifest
                    .entrypoint
                    .as_deref()
                    .unwrap_or("tool.wasm");
                let wasm_bytes = fs::read(path.join(ep))?;
                let exec =
                    execute_wasm_text_tool(&wasm_bytes, sample_input, WasmSandboxLimits::default())?;
                smoke.wasm_smoke_output = Some(exec.output);
                smoke.wasm_fuel_consumed = Some(exec.fuel_consumed);
            }
            let mgr = PluginRegistryManager::new(&data_dir)?;
            let installed = mgr.install_from_dir(path, Some(&audit.package_sha256))?;
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "dev_ready": true,
                    "plugin_id": installed.manifest.id,
                    "package_sha256": installed.package_sha256,
                    "trust_level": installed.trust_level,
                    "smoke_test": smoke,
                }))?
            );
        }
        "audit" => {
            let dir = args.get(1).context("usage: mocon-plugin audit <dir>")?;
            let report = audit_plugin_dir(Path::new(dir))?;
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        "keygen" => {
            let pub_id = args
                .get(1)
                .context("usage: mocon-plugin keygen <publisher-id> [--out <FILE>]")?;
            let kp = generate_publisher_keypair(pub_id)?;
            let json_txt = serde_json::to_string_pretty(&kp)?;
            if args.get(2).map(String::as_str) == Some("--out") {
                let out_path = args.get(3).context("--out requires file path")?;
                fs::write(out_path, &json_txt)?;
            }
            println!("{json_txt}");
        }
        "sign" => {
            let dir = args
                .get(1)
                .context("usage: mocon-plugin sign <dir> --key <KEYPAIR.json>")?;
            ensure!(
                args.get(2).map(String::as_str) == Some("--key"),
                "usage: mocon-plugin sign <dir> --key <KEYPAIR.json>"
            );
            let key_file = args.get(3).context("--key requires file path")?;
            let kp: PublisherSigningKeypair = serde_json::from_str(&fs::read_to_string(key_file)?)?;
            let sig = sign_plugin_dir(Path::new(dir), &kp.publisher_id, &kp.pkcs8_der_b64)?;
            println!("{}", serde_json::to_string_pretty(&sig)?);
        }
        "verify" => {
            let dir = args
                .get(1)
                .context("usage: mocon-plugin verify <dir> [--pubkey <B64>]")?;
            let expected_pk = if args.get(2).map(String::as_str) == Some("--pubkey") {
                Some(args.get(3).context("--pubkey requires base64 key")?.as_str())
            } else {
                None
            };
            let sig = verify_plugin_dir_signature(Path::new(dir), expected_pk)?;
            println!("{}", serde_json::to_string_pretty(&sig)?);
        }
        "publish" => {
            let dir = args
                .get(1)
                .context("usage: mocon-plugin publish <dir> [--out <BUNDLE.json>]")?;
            let out_path = if args.get(2).map(String::as_str) == Some("--out") {
                Some(PathBuf::from(args.get(3).context("--out requires path")?))
            } else {
                None
            };
            let bundle = publish_plugin_bundle(Path::new(dir), out_path.as_deref())?;
            println!("{}", serde_json::to_string_pretty(&bundle)?);
        }
        "install-bundle" => {
            let bundle_file = args
                .get(1)
                .context("usage: mocon-plugin install-bundle <BUNDLE.json> [--strict]")?;
            let strict = args.iter().any(|a| a == "--strict");
            let bundle: PublishedPluginBundle =
                serde_json::from_str(&fs::read_to_string(bundle_file)?)?;
            let mgr = PluginRegistryManager::new(&data_dir)?;
            let rep = mgr.install_bundle(&bundle, strict)?;
            println!("{}", serde_json::to_string_pretty(&rep)?);
        }
        "import-skill" => {
            let src = args
                .get(1)
                .context("usage: mocon-plugin import-skill <SKILL.md|DIR> [--out <DIR>]")?;
            let out_dir = if args.get(2).map(String::as_str) == Some("--out") {
                PathBuf::from(args.get(3).context("--out requires path")?)
            } else {
                PathBuf::from("imported-skill-pkg")
            };
            let rep = import_skill_markdown(Path::new(src), &out_dir, None)?;
            println!("{}", serde_json::to_string_pretty(&rep)?);
        }
        "install" => {
            let dir = args.get(1).context("usage: mocon-plugin install <dir>")?;
            let sha = if args.get(2).map(String::as_str) == Some("--sha256") {
                Some(
                    args.get(3)
                        .context("--sha256 requires 64-char hex digest")?
                        .as_str(),
                )
            } else {
                None
            };
            let mgr = PluginRegistryManager::new(&data_dir)?;
            let report = mgr.install_from_dir(Path::new(dir), sha)?;
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        "install-seed" => {
            let seed_id = args
                .get(1)
                .context("usage: mocon-plugin install-seed <seed-id>")?;
            let mgr = PluginRegistryManager::new(&data_dir)?;
            let report = mgr.install_seed_package(seed_id)?;
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        "list" => {
            let mgr = PluginRegistryManager::new(&data_dir)?;
            println!("{}", serde_json::to_string_pretty(&mgr.list_installed()?)?);
        }
        "rollback" => {
            let id = args.get(1).context("usage: mocon-plugin rollback <id>")?;
            let mgr = PluginRegistryManager::new(&data_dir)?;
            let report = mgr.rollback(id)?;
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        "export-abi" => {
            let out_dir = if args.get(1).map(String::as_str) == Some("--out") {
                PathBuf::from(args.get(2).context("--out requires <dir>")?)
            } else {
                PathBuf::from("mocon-sdk-abi")
            };
            let files = export_sdk_abi_bundle(&out_dir)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "out_dir": out_dir.to_string_lossy(),
                    "generated_files": files,
                }))?
            );
        }
        other => bail!("unknown command '{other}' (try --help)"),
    }
    Ok(())
}

/// Exports Mocon's multi-language plugin ABI bundle (`mocon-plugin.wit`, `mocon-openrpc.json`,
/// `mocon_sdk.d.ts`, and `mocon_sdk.py`) into `out_dir`.
pub fn export_sdk_abi_bundle(out_dir: &Path) -> Result<Vec<String>> {
    fs::create_dir_all(out_dir)
        .with_context(|| format!("failed to create ABI export directory {}", out_dir.display()))?;
    fs::write(out_dir.join("mocon-plugin.wit"), export_wit_world_spec())?;
    fs::write(
        out_dir.join("mocon-openrpc.json"),
        serde_json::to_vec_pretty(&export_openrpc_schema())?,
    )?;
    fs::write(out_dir.join("mocon_sdk.d.ts"), export_typescript_sdk_dts())?;
    fs::write(out_dir.join("mocon_sdk.py"), export_python_sdk_stub())?;
    fs::write(out_dir.join("mocon_sdk.go"), export_go_sdk_stub())?;
    Ok(vec![
        "mocon-plugin.wit".to_owned(),
        "mocon-openrpc.json".to_owned(),
        "mocon_sdk.d.ts".to_owned(),
        "mocon_sdk.py".to_owned(),
        "mocon_sdk.go".to_owned(),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use mocon_harness::{WasmSandboxLimits, execute_wasm_text_tool};

    #[test]
    fn scaffolds_audits_installs_mounts_and_rolls_back_plugins() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let src_v1 = tmp.path().join("src-v1");
        let rep_v1 = scaffold_plugin(&src_v1, "demo-wasm", "wasm-wat")?;
        assert_eq!(rep_v1.trust_level, PluginTrustLevel::Level1Sandboxed);

        // Verify scaffolded WASM binary actually runs inside the fuel-capped sandbox!
        let wasm_bytes = fs::read(src_v1.join("tool.wasm"))?;
        let exec = execute_wasm_text_tool(&wasm_bytes, "hello-byoc", WasmSandboxLimits::default())?;
        assert_eq!(exec.output, "hello-byoc");

        let mgr = PluginRegistryManager::new(&tmp.path().join("data"))?;
        // Wrong SHA-256 lock MUST be rejected
        assert!(
            mgr.install_from_dir(&src_v1, Some("0000000000000000"))
                .is_err()
        );
        mgr.install_from_dir(&src_v1, Some(&rep_v1.package_sha256))?;

        let kernel = Kernel::new();
        mgr.mount_installed_onto_kernel(&kernel, "demo-wasm")?;
        assert_eq!(kernel.tools().len(), 1);

        // Install v2 update, then roll back to v1 and verify exact SHA-256 restoration!
        let src_v2 = tmp.path().join("src-v2");
        scaffold_plugin(&src_v2, "demo-wasm", "wasm-wat")?;
        let v2_toml = fs::read_to_string(src_v2.join("mocon-plugin.toml"))?
            .replace("version = \"0.1.0\"", "version = \"0.2.0\"");
        fs::write(src_v2.join("mocon-plugin.toml"), v2_toml)?;
        let rep_v2 = audit_plugin_dir(&src_v2)?;
        assert_ne!(rep_v1.package_sha256, rep_v2.package_sha256);

        mgr.install_from_dir(&src_v2, Some(&rep_v2.package_sha256))?;
        let rolled = mgr.rollback("demo-wasm")?;
        assert_eq!(rolled.manifest.version, "0.1.0");
        assert_eq!(rolled.package_sha256, rep_v1.package_sha256);

        // Verify Ed25519 keygen, package signing, smoke test, bundle publishing, tamper rejection & SKILL.md import!
        let rpc_dir = tmp.path().join("signed-rpc-pkg");
        scaffold_plugin(&rpc_dir, "quota-pro", "python-rpc")?;
        let kp = generate_publisher_keypair("mocon-official")?;
        let sig_env = sign_plugin_dir(&rpc_dir, &kp.publisher_id, &kp.pkcs8_der_b64)?;
        assert_eq!(sig_env.publisher_id, "mocon-official");

        let smoke = test_plugin_dir(&rpc_dir)?;
        assert!(smoke.audit_passed && smoke.kernel_mount_passed);
        assert_eq!(smoke.signature_verified, Some(true));

        let bundle = publish_plugin_bundle(&rpc_dir, None)?;
        // Strict install fails before trusting publisher key, succeeds once trusted!
        assert!(mgr.install_bundle(&bundle, true).is_err());
        mgr.trust_publisher_key("mocon-official", &kp.public_key_b64)?;
        let installed_signed = mgr.install_bundle(&bundle, true)?;
        assert_eq!(
            installed_signed.trust_level,
            PluginTrustLevel::Level2SignedVerified
        );

        // Tamper 1 byte in plugin.py -> Ed25519 verification MUST fail!
        fs::write(rpc_dir.join("plugin.py"), "# tampered!\n")?;
        assert!(verify_plugin_dir_signature(&rpc_dir, Some(&kp.public_key_b64)).is_err());

        // Verify standalone SKILL.md YAML frontmatter importer
        let raw_skill_dir = tmp.path().join("raw-skill");
        fs::create_dir_all(&raw_skill_dir)?;
        fs::write(
            raw_skill_dir.join("SKILL.md"),
            "---\nname: zfs-scrub-doctor\ndescription: Diagnose ZFS pool scrub & SMART anomalies\n---\n# ZFS Scrub Doctor\nCheck zpool status.\n",
        )?;
        let imported_dir = tmp.path().join("converted-skill");
        let imported_rep = import_skill_markdown(&raw_skill_dir, &imported_dir, None)?;
        assert_eq!(imported_rep.manifest.id, "zfs-scrub-doctor");
        assert_eq!(imported_rep.trust_level, PluginTrustLevel::Level1Sandboxed);
        Ok(())
    }
}
