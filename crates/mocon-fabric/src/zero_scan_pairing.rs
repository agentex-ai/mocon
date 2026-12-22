//! Accountless Zero-Scan Pairing Suite (`mocon-fabric::zero_scan_pairing`):
//!
//! 1. **L1 · Same-Machine Zero-Click Bootstrap (`local-bootstrap.json`, Unix `0600`)**:
//!    Enables `mocon-tui`, `mocon-desktop-tray`, and local Coding Agents on the same host
//!    to auto-pin X.509 fingerprints and workspace E2EE keys with 0 user input.
//! 2. **L2 · 6-Digit Short-Code TLS X.509 Channel-Bound SAS (`NNN-NNN`, e.g. `482-915`)**:
//!    Combines ephemeral **X25519 ECDH** (true forward secrecy) + `60,000`-round
//!    `PBKDF2-HMAC-SHA256(short_code)` + TLS leaf X.509 certificate fingerprint channel binding,
//!    with global **3-attempt anti-brute-force burn**, silently pinning the 64-hex X.509
//!    fingerprint and provisioning the `ChaCha20-Poly1305` workspace key upon verification.
//! 3. **L3 · Cross-Net Blind Relay Rendezvous (`SHA-256` blinded tag, RAM-only, burn-after-reading)**:
//!    Lets remote devices pair across `DarkHubReverseTunnel` by entering only the 6-digit code
//!    without typing any home URL, cluster ID, or X.509 hex string.

use crate::{DeviceRole, PairedDevice, random_token, sha256_hex};
use anyhow::{Context, Result, ensure};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs,
    num::NonZeroU32,
    path::{Path, PathBuf},
};

const SAS_PBKDF2_ITERATIONS: u32 = 60_000;
pub const DEFAULT_SHORT_CODE_MAX_ATTEMPTS: u8 = 3;

/// Same-host zero-click bootstrap file (`~/.mocon/local-bootstrap.json`, Unix `0600` mode).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalBootstrapCredential {
    pub gateway_url: String,
    pub cluster_id: String,
    pub hub_cert_fingerprint: String,
    pub device_id: String,
    pub device_bearer_token: String,
    pub cluster_e2ee_key_b64: String,
    pub updated_epoch_secs: u64,
}

/// Returns the canonical `<home_dir>/.mocon/local-bootstrap.json` path.
pub fn local_bootstrap_path(home_dir: &Path) -> PathBuf {
    home_dir.join(".mocon").join("local-bootstrap.json")
}

/// Atomically writes [`LocalBootstrapCredential`] with owner-only (`0600` on Unix) permissions.
pub fn write_local_bootstrap_file(
    home_dir: &Path,
    cred: &LocalBootstrapCredential,
) -> Result<PathBuf> {
    let dir = home_dir.join(".mocon");
    fs::create_dir_all(&dir).context("failed to create .mocon bootstrap directory")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
    }

    let final_path = dir.join("local-bootstrap.json");
    let tmp_path = dir.join("local-bootstrap.json.tmp");
    let payload = serde_json::to_vec_pretty(cred)?;

    {
        use std::io::Write;
        let mut opts = fs::OpenOptions::new();
        opts.create(true).write(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut file = opts
            .open(&tmp_path)
            .context("failed to open temp local-bootstrap.json")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(fs::Permissions::from_mode(0o600))?;
        }
        file.write_all(&payload)?;
        file.sync_all()?;
    }

    fs::rename(&tmp_path, &final_path).context("failed to commit local-bootstrap.json")?;
    Ok(final_path)
}

/// Reads `<home_dir>/.mocon/local-bootstrap.json` for zero-click local pairing.
pub fn read_local_bootstrap_file(home_dir: &Path) -> Result<LocalBootstrapCredential> {
    let path = local_bootstrap_path(home_dir);
    let bytes = fs::read(&path)
        .with_context(|| format!("local bootstrap file not found at {}", path.display()))?;
    serde_json::from_slice(&bytes).context("invalid local-bootstrap.json format")
}

/// Pending 6-digit short-code invitation (`NNN-NNN`, e.g. `482-915`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortCodeInvite {
    /// Human-friendly `"482-915"` display format.
    pub short_code: String,
    /// Blinded SHA-256 routing/matching tag (`sha256("mocon-rendezvous-tag-v1|<6-digits>")`).
    pub rendezvous_tag: String,
    pub cluster_id: String,
    pub hub_cert_fingerprint: String,
    pub endpoints: Vec<String>,
    pub expires_at_epoch_secs: u64,
    pub failed_attempts: u8,
    pub max_attempts: u8,
    /// True if simultaneously registered in an active Dark Hub Edge Relay's RAM rendezvous map.
    #[serde(default)]
    pub relay_rendezvous_registered: bool,
}

/// Client -> Hub (or Client -> Blind Edge Relay -> Dark Hub) 6-digit pairing request.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShortCodePairRequest {
    pub rendezvous_tag: String,
    pub client_nonce: String,
    pub client_x25519_pk_b64: String,
    /// `"tls-x509"` (direct HTTPS leaf cert channel binding) or `"relay-e2ee"` (cross-net Dark Hub relay).
    pub channel_mode: String,
    pub client_proof_hmac_hex: String,
    pub display_name: String,
    pub role: DeviceRole,
    pub capabilities: BTreeSet<String>,
}

/// Forward-secret `ChaCha20-Poly1305` sealed pairing response returned by the Hub.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShortCodePairSealedResponse {
    pub hub_x25519_pk_b64: String,
    pub nonce_b64: String,
    pub ciphertext_b64: String,
}

/// Decrypted credentials delivered to the joining device upon 6-digit SAS verification.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortCodePairedSecret {
    pub device: PairedDevice,
    pub device_id: String,
    pub cluster_id: String,
    pub device_bearer_token: String,
    /// Cryptographically verified X.509 `sha256:<64-hex>` Hub certificate fingerprint (auto-pinned by client!).
    pub hub_cert_fingerprint: String,
    /// Workspace 256-bit `ChaCha20-Poly1305` E2EE key (never visible to any Edge Relay).
    pub cluster_e2ee_key_b64: String,
    pub hub_endpoints: Vec<String>,
}

/// Client-side ephemeral state awaiting [`ShortCodePairSealedResponse`].
pub struct PreparedShortCodeHandshake {
    pub request: ShortCodePairRequest,
    normalized_digits: String,
    channel_binding_label: String,
    observed_tls_cert_fp: Option<String>,
    client_private_key: ring::agreement::EphemeralPrivateKey,
}

/// Generates an unbiased uniform 6-digit pairing code formatted as `"NNN-NNN"` (e.g. `"482-915"`).
pub fn generate_6digit_short_code() -> Result<String> {
    // 4_294_000_000 is the largest multiple of 1_000_000 <= u32::MAX (eliminates modulo bias).
    const LIMIT: u32 = 4_294_000_000;
    loop {
        let mut buf = [0u8; 4];
        getrandom::fill(&mut buf).map_err(|e| anyhow::anyhow!("RNG failure: {e}"))?;
        let val = u32::from_le_bytes(buf);
        if val < LIMIT {
            let code = val % 1_000_000;
            return Ok(format!("{:03}-{:03}", code / 1_000, code % 1_000));
        }
    }
}

/// Normalizes `"482-915"` or `" 482 915 "` into `"482915"`.
pub fn normalize_short_code(raw: &str) -> Result<String> {
    let digits: String = raw
        .chars()
        .filter(|c| !c.is_ascii_whitespace() && *c != '-')
        .collect();
    ensure!(
        digits.len() == 6 && digits.chars().all(|c| c.is_ascii_digit()),
        "short pairing code must be 6 digits (e.g. '482-915')"
    );
    Ok(digits)
}

/// Computes the one-way blinded SHA-256 routing tag for a 6-digit code.
pub fn compute_rendezvous_tag(raw_short_code: &str) -> Result<String> {
    let digits = normalize_short_code(raw_short_code)?;
    Ok(sha256_hex(
        format!("mocon-rendezvous-tag-v1|{digits}").as_bytes(),
    ))
}

pub(crate) fn derive_sas_pbkdf2_key(normalized_digits: &str, client_nonce: &str) -> [u8; 32] {
    let salt = format!("mocon-sas-pbkdf2-v1|{client_nonce}");
    let mut out = [0u8; 32];
    ring::pbkdf2::derive(
        ring::pbkdf2::PBKDF2_HMAC_SHA256,
        NonZeroU32::new(SAS_PBKDF2_ITERATIONS).expect("non-zero iterations"),
        salt.as_bytes(),
        normalized_digits.as_bytes(),
        &mut out,
    );
    out
}

pub(crate) fn compute_client_proof_hmac_hex(
    sas_key: &[u8; 32],
    channel_binding_label: &str,
    client_nonce: &str,
    client_x25519_pk_b64: &str,
    display_name: &str,
) -> String {
    let msg = format!(
        "mocon-sas-client-v1|{channel_binding_label}|{client_nonce}|{client_x25519_pk_b64}|{display_name}"
    );
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, sas_key);
    let tag = ring::hmac::sign(&key, msg.as_bytes());
    let mut hex = String::with_capacity(64);
    for b in tag.as_ref() {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

struct SasAeadKeyLen;

impl ring::hkdf::KeyType for SasAeadKeyLen {
    fn len(&self) -> usize {
        32
    }
}

pub(crate) fn derive_combined_x25519_sas_aead_key(
    ecdh_shared_secret: &[u8],
    sas_key: &[u8; 32],
    client_nonce: &str,
) -> Result<ring::aead::LessSafeKey> {
    use ring::{
        aead::{CHACHA20_POLY1305, LessSafeKey, UnboundKey},
        hkdf::{HKDF_SHA256, Salt},
    };
    let mut ikm = Vec::with_capacity(ecdh_shared_secret.len() + sas_key.len());
    ikm.extend_from_slice(ecdh_shared_secret);
    ikm.extend_from_slice(sas_key);

    let salt = Salt::new(HKDF_SHA256, client_nonce.as_bytes());
    let prk = salt.extract(&ikm);
    let okm = prk
        .expand(&[b"mocon-sas-x25519-aead-v1"], SasAeadKeyLen)
        .map_err(|_| anyhow::anyhow!("HKDF expand failed"))?;
    let mut raw_key = [0u8; 32];
    okm.fill(&mut raw_key)
        .map_err(|_| anyhow::anyhow!("HKDF fill failed"))?;
    let unbound = UnboundKey::new(&CHACHA20_POLY1305, &raw_key)
        .map_err(|_| anyhow::anyhow!("ChaCha20-Poly1305 init failed"))?;
    Ok(LessSafeKey::new(unbound))
}

/// Builds a forward-secret X25519 + 6-digit SAS pairing request on the joining device.
///
/// - Pass `observed_tls_cert_fp = Some("sha256:<64-hex>")` when connecting directly to a Hub over HTTPS
///   so the Hub's actual presented X.509 leaf certificate is cryptographically channel-bound!
/// - Pass `observed_tls_cert_fp = None` when pairing across an untrusted Blind Edge Relay or plain HTTP dev port.
pub fn prepare_short_code_handshake(
    raw_short_code: &str,
    observed_tls_cert_fp: Option<String>,
    display_name: impl Into<String>,
    role: DeviceRole,
    capabilities: BTreeSet<String>,
) -> Result<PreparedShortCodeHandshake> {
    let normalized_digits = normalize_short_code(raw_short_code)?;
    let rendezvous_tag = compute_rendezvous_tag(&normalized_digits)?;
    let client_nonce = random_token("scn", 16)?;
    let display_name = display_name.into();

    let rng = ring::rand::SystemRandom::new();
    let client_private_key =
        ring::agreement::EphemeralPrivateKey::generate(&ring::agreement::X25519, &rng)
            .map_err(|_| anyhow::anyhow!("X25519 keygen failed"))?;
    let client_pub = client_private_key
        .compute_public_key()
        .map_err(|_| anyhow::anyhow!("X25519 pubkey compute failed"))?;
    let client_x25519_pk_b64 = URL_SAFE_NO_PAD.encode(client_pub.as_ref());

    let (channel_mode, channel_binding_label) = match observed_tls_cert_fp
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(fp) => ("tls-x509".to_owned(), format!("tls-x509|{fp}")),
        None => ("relay-e2ee".to_owned(), "relay-e2ee".to_owned()),
    };

    let sas_key = derive_sas_pbkdf2_key(&normalized_digits, &client_nonce);
    let client_proof_hmac_hex = compute_client_proof_hmac_hex(
        &sas_key,
        &channel_binding_label,
        &client_nonce,
        &client_x25519_pk_b64,
        &display_name,
    );

    let request = ShortCodePairRequest {
        rendezvous_tag,
        client_nonce,
        client_x25519_pk_b64,
        channel_mode,
        client_proof_hmac_hex,
        display_name,
        role,
        capabilities,
    };

    Ok(PreparedShortCodeHandshake {
        request,
        normalized_digits,
        channel_binding_label,
        observed_tls_cert_fp,
        client_private_key,
    })
}

impl PreparedShortCodeHandshake {
    /// Completes X25519 ECDH + SAS `ChaCha20-Poly1305` decryption and verifies TLS certificate equality.
    pub fn unseal_response(
        self,
        resp: &ShortCodePairSealedResponse,
    ) -> Result<ShortCodePairedSecret> {
        use ring::aead::{Aad, Nonce};

        let hub_pk_bytes = URL_SAFE_NO_PAD
            .decode(resp.hub_x25519_pk_b64.trim_end_matches('='))
            .map_err(|_| anyhow::anyhow!("invalid hub_x25519_pk_b64"))?;
        ensure!(hub_pk_bytes.len() == 32, "X25519 public key must be 32 bytes");

        let raw_nonce = URL_SAFE_NO_PAD
            .decode(resp.nonce_b64.trim_end_matches('='))
            .map_err(|_| anyhow::anyhow!("invalid response nonce_b64"))?;
        let nonce_arr: [u8; 12] = raw_nonce
            .try_into()
            .map_err(|_| anyhow::anyhow!("nonce must be 12 bytes"))?;
        let mut cipher_buf = URL_SAFE_NO_PAD
            .decode(resp.ciphertext_b64.trim_end_matches('='))
            .map_err(|_| anyhow::anyhow!("invalid response ciphertext_b64"))?;

        let sas_key = derive_sas_pbkdf2_key(&self.normalized_digits, &self.request.client_nonce);
        let peer_pk = ring::agreement::UnparsedPublicKey::new(&ring::agreement::X25519, hub_pk_bytes);

        let aead_key = ring::agreement::agree_ephemeral(
            self.client_private_key,
            &peer_pk,
            |ecdh_secret| {
                derive_combined_x25519_sas_aead_key(
                    ecdh_secret,
                    &sas_key,
                    &self.request.client_nonce,
                )
            },
        )
        .map_err(|_| anyhow::anyhow!("X25519 ECDH agreement failed"))??;

        let aad_str = format!(
            "mocon-sas-seal-v1|{}|{}",
            self.channel_binding_label, self.request.client_nonce
        );
        let plain = aead_key
            .open_in_place(
                Nonce::assume_unique_for_key(nonce_arr),
                Aad::from(aad_str.as_bytes()),
                &mut cipher_buf,
            )
            .map_err(|_| {
                anyhow::anyhow!(
                    "6-digit SAS AEAD verification failed (MITM certificate mismatch or tampered response)"
                )
            })?;

        let secret: ShortCodePairedSecret =
            serde_json::from_slice(plain).context("invalid ShortCodePairedSecret JSON")?;

        if let Some(obs_fp) = self
            .observed_tls_cert_fp
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            ensure!(
                secret.hub_cert_fingerprint == obs_fp,
                "TLS leaf X.509 fingerprint mismatch against Hub's sealed identity"
            );
        }
        Ok(secret)
    }
}

const KNOCK_ADJECTIVES: [&str; 16] = [
    "jade", "amber", "frost", "coral", "cobalt", "silver", "cedar", "crimson", "golden", "indigo",
    "maple", "obsidian", "onyx", "pearl", "quartz", "velvet",
];
const KNOCK_NOUNS: [&str; 16] = [
    "falcon", "lotus", "tiger", "heron", "otter", "lynx", "phoenix", "crane", "orca", "badger",
    "comet", "glacier", "harbor", "lantern", "meadow", "summit",
];

/// Computes a deterministic 2-word + 2-digit human-recognizable confirmation badge (e.g. `"jade-falcon-42"`)
/// bound to `client_x25519_pk_b64` and `channel_binding_label`.
pub fn compute_knock_visual_phrase(
    client_x25519_pk_b64: &str,
    channel_binding_label: &str,
) -> String {
    let hex = sha256_hex(
        format!("mocon-knock-visual-v1|{channel_binding_label}|{client_x25519_pk_b64}").as_bytes(),
    );
    let b0 = u8::from_str_radix(&hex[0..2], 16).unwrap_or(0) as usize;
    let b1 = u8::from_str_radix(&hex[2..4], 16).unwrap_or(0) as usize;
    let b2 = u8::from_str_radix(&hex[4..6], 16).unwrap_or(0) % 100;
    format!(
        "{}-{}-{b2:02}",
        KNOCK_ADJECTIVES[b0 % KNOCK_ADJECTIVES.len()],
        KNOCK_NOUNS[b1 % KNOCK_NOUNS.len()]
    )
}

/// L4 · Zero-Code Peer-Assisted Knock Request sent by a 3rd+ device requesting 1-tap approval
/// from any already-paired device in the user's cluster (zero account, zero QR, zero code typing).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct KnockJoinRequest {
    pub client_x25519_pk_b64: String,
    /// `"tls-x509"` or `"relay-e2ee"`.
    pub channel_mode: String,
    pub display_name: String,
    pub role: DeviceRole,
    pub capabilities: BTreeSet<String>,
}

/// Ticket returned immediately when a 3rd+ device knocks on a cluster Hub.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnockTicket {
    pub knock_id: String,
    pub cluster_id: String,
    pub visual_phrase: String,
    pub expires_at_epoch_secs: u64,
}

/// Summary displayed in `/v1/mobile/inbox` and Web Console for 1-tap peer approval.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingKnockSummary {
    pub knock_id: String,
    pub cluster_id: String,
    pub display_name: String,
    pub role: DeviceRole,
    pub capabilities: BTreeSet<String>,
    pub visual_phrase: String,
    pub expires_at_epoch_secs: u64,
}

/// Status returned when the knocking device polls `GET /v1/pair/knock/{knock_id}`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "kebab-case")]
pub enum KnockPollStatus {
    Pending {
        visual_phrase: String,
        expires_at_epoch_secs: u64,
    },
    Approved {
        decided_by_device_id: String,
        sealed: ShortCodePairSealedResponse,
    },
    Denied {
        decided_by_device_id: String,
    },
}

pub(crate) fn derive_knock_x25519_aead_key(
    ecdh_shared_secret: &[u8],
    channel_binding_label: &str,
    knock_id: &str,
) -> Result<ring::aead::LessSafeKey> {
    use ring::{
        aead::{CHACHA20_POLY1305, LessSafeKey, UnboundKey},
        hkdf::{HKDF_SHA256, Salt},
    };
    let salt_str = format!("{channel_binding_label}|{knock_id}");
    let salt = Salt::new(HKDF_SHA256, salt_str.as_bytes());
    let prk = salt.extract(ecdh_shared_secret);
    let okm = prk
        .expand(&[b"mocon-knock-x25519-aead-v1"], SasAeadKeyLen)
        .map_err(|_| anyhow::anyhow!("HKDF expand failed"))?;
    let mut raw_key = [0u8; 32];
    okm.fill(&mut raw_key)
        .map_err(|_| anyhow::anyhow!("HKDF fill failed"))?;
    let unbound = UnboundKey::new(&CHACHA20_POLY1305, &raw_key)
        .map_err(|_| anyhow::anyhow!("ChaCha20-Poly1305 init failed"))?;
    Ok(LessSafeKey::new(unbound))
}

/// Ephemeral client state held by a knocking 3rd+ device while waiting for 1-tap peer approval.
pub struct PreparedPeerKnockHandshake {
    pub request: KnockJoinRequest,
    pub expected_visual_phrase: String,
    channel_binding_label: String,
    observed_tls_cert_fp: Option<String>,
    client_private_key: ring::agreement::EphemeralPrivateKey,
}

pub fn prepare_peer_knock_handshake(
    observed_tls_cert_fp: Option<String>,
    display_name: impl Into<String>,
    role: DeviceRole,
    capabilities: BTreeSet<String>,
) -> Result<PreparedPeerKnockHandshake> {
    let rng = ring::rand::SystemRandom::new();
    let client_private_key =
        ring::agreement::EphemeralPrivateKey::generate(&ring::agreement::X25519, &rng)
            .map_err(|_| anyhow::anyhow!("X25519 keygen failed"))?;
    let client_pub = client_private_key
        .compute_public_key()
        .map_err(|_| anyhow::anyhow!("X25519 pubkey failed"))?;
    let client_x25519_pk_b64 = URL_SAFE_NO_PAD.encode(client_pub.as_ref());

    let (channel_mode, channel_binding_label) = match observed_tls_cert_fp
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(fp) => ("tls-x509".to_owned(), format!("tls-x509|{fp}")),
        None => ("relay-e2ee".to_owned(), "relay-e2ee".to_owned()),
    };
    let expected_visual_phrase =
        compute_knock_visual_phrase(&client_x25519_pk_b64, &channel_binding_label);

    Ok(PreparedPeerKnockHandshake {
        request: KnockJoinRequest {
            client_x25519_pk_b64,
            channel_mode,
            display_name: display_name.into(),
            role,
            capabilities,
        },
        expected_visual_phrase,
        channel_binding_label,
        observed_tls_cert_fp,
        client_private_key,
    })
}

impl PreparedPeerKnockHandshake {
    /// Decrypts the peer-approved forward-secret `X25519 + ChaCha20-Poly1305` credentials and verifies TLS certificate identity!
    pub fn unseal_approved_response(
        self,
        knock_id: &str,
        resp: &ShortCodePairSealedResponse,
    ) -> Result<ShortCodePairedSecret> {
        use ring::aead::{Aad, Nonce};

        let hub_pk_bytes = URL_SAFE_NO_PAD
            .decode(resp.hub_x25519_pk_b64.trim_end_matches('='))
            .map_err(|_| anyhow::anyhow!("invalid hub_x25519_pk_b64"))?;
        ensure!(hub_pk_bytes.len() == 32, "X25519 public key must be 32 bytes");

        let raw_nonce = URL_SAFE_NO_PAD
            .decode(resp.nonce_b64.trim_end_matches('='))
            .map_err(|_| anyhow::anyhow!("invalid nonce_b64"))?;
        let nonce_arr: [u8; 12] = raw_nonce
            .try_into()
            .map_err(|_| anyhow::anyhow!("nonce must be 12 bytes"))?;
        let mut cipher_buf = URL_SAFE_NO_PAD
            .decode(resp.ciphertext_b64.trim_end_matches('='))
            .map_err(|_| anyhow::anyhow!("invalid ciphertext_b64"))?;

        let peer_pk =
            ring::agreement::UnparsedPublicKey::new(&ring::agreement::X25519, hub_pk_bytes);
        let aead_key =
            ring::agreement::agree_ephemeral(self.client_private_key, &peer_pk, |ecdh_secret| {
                derive_knock_x25519_aead_key(ecdh_secret, &self.channel_binding_label, knock_id)
            })
            .map_err(|_| anyhow::anyhow!("X25519 ECDH agreement failed"))??;

        let aad_str = format!("mocon-knock-seal-v1|{}|{knock_id}", self.channel_binding_label);
        let plain = aead_key
            .open_in_place(
                Nonce::assume_unique_for_key(nonce_arr),
                Aad::from(aad_str.as_bytes()),
                &mut cipher_buf,
            )
            .map_err(|_| {
                anyhow::anyhow!(
                    "Peer-knock AEAD verification failed (TLS MITM certificate mismatch or tampered response)"
                )
            })?;

        let secret: ShortCodePairedSecret =
            serde_json::from_slice(plain).context("invalid ShortCodePairedSecret JSON")?;
        if let Some(obs_fp) = self
            .observed_tls_cert_fp
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            ensure!(
                secret.hub_cert_fingerprint == obs_fp,
                "TLS leaf X.509 fingerprint mismatch on peer-approved knock"
            );
        }
        Ok(secret)
    }
}
