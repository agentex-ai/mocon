//! `agentex.cc` Distribution Links (inspired by `share-front` P2P/Relay receiver protocol)
//! and Self-Hosted Authenticated Relay + `coturn` (Password / HMAC) Configuration.
//!
//! Key security & determinism guarantees:
//! 1. **Fragment-Only Secrets (`#p=...`)**: Share/join passwords live strictly in the URL fragment,
//!    never in HTTP query parameters sent to `agentex.cc` or signaling Workers. Any incoming `?p=`
//!    or `?password=` query parameter is deterministically stripped and migrated to `#p=`.
//! 2. **Hub-Side End-to-End Verification**: Passwords are verified only on the `Agentex` Hub using
//!    `PBKDF2-HMAC-SHA256` (100,000 rounds) + constant-time comparison (`subtle::ConstantTimeEq`).
//! 3. **Bounded Range & Checksum Integrity**: Files/deliverables carry both `SHA-256` and IEEE `CRC-32`,
//!    with `<= 16 KiB` small-file inline metadata and `64 KiB ..= 4 MiB` verified range reads.
//! 4. **Authenticated Self-Hosted Relay & `coturn`**: Supports both `coturn` `use-auth-secret`
//!    (`HMAC-SHA1` time-limited credentials) and `lt-cred-mech` (static `username + password`),
//!    plus time-bounded `HMAC-SHA256` authentication on the self-hosted blind relay.

use crate::{random_hex32, sha256_hex};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::num::NonZeroU32;
use subtle::ConstantTimeEq;
use url::Url;

const BASE58_ALPHABET: &[u8; 58] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";

/// `share-front` small-file inline threshold (`16 KiB`).
pub const SMALL_FILE_INLINE_MAX_BYTES: usize = 16 * 1024;
/// `share-front` minimum adaptive relay range (`64 KiB`).
pub const RELAY_MIN_RANGE_BYTES: usize = 64 * 1024;
/// `share-front` maximum adaptive direct/relay range (`4 MiB`).
pub const RELAY_MAX_RANGE_BYTES: usize = 4 * 1024 * 1024;

const PBKDF2_ITERATIONS: u32 = 100_000;

/// Encodes arbitrary bytes into Bitcoin / `share-front` Base58.
pub fn encode_base58(input: &[u8]) -> String {
    if input.is_empty() {
        return String::new();
    }
    let mut zeros = 0usize;
    while zeros < input.len() && input[zeros] == 0 {
        zeros += 1;
    }
    let mut digits = Vec::with_capacity((input.len() * 138 / 100) + 1);
    for &byte in &input[zeros..] {
        let mut carry = byte as u32;
        for d in &mut digits {
            carry += (*d as u32) << 8;
            *d = (carry % 58) as u8;
            carry /= 58;
        }
        while carry > 0 {
            digits.push((carry % 58) as u8);
            carry /= 58;
        }
    }
    let mut out = String::with_capacity(zeros + digits.len());
    for _ in 0..zeros {
        out.push('1');
    }
    for &d in digits.iter().rev() {
        out.push(BASE58_ALPHABET[d as usize] as char);
    }
    out
}

/// Decodes a Bitcoin / `share-front` Base58 string back into raw bytes.
pub fn decode_base58(s: &str) -> Result<Vec<u8>> {
    if s.is_empty() {
        return Ok(Vec::new());
    }
    let mut zeros = 0usize;
    for ch in s.bytes() {
        if ch == b'1' {
            zeros += 1;
        } else {
            break;
        }
    }
    let mut b256 = Vec::with_capacity((s.len() * 733 / 1000) + 1);
    for ch in s.bytes().skip(zeros) {
        let Some(val) = BASE58_ALPHABET.iter().position(|&c| c == ch) else {
            bail!("invalid Base58 character '{}'", ch as char);
        };
        let mut carry = val as u32;
        for byte in &mut b256 {
            carry += (*byte as u32) * 58;
            *byte = (carry & 0xff) as u8;
            carry >>= 8;
        }
        while carry > 0 {
            b256.push((carry & 0xff) as u8);
            carry >>= 8;
        }
    }
    let mut out = vec![0u8; zeros];
    for &b in b256.iter().rev() {
        out.push(b);
    }
    Ok(out)
}

/// Deterministically computes a compact Base58 Hub ID (16-byte SHA-256 prefix) from the Hub's X.509 fingerprint.
pub fn hub_id_base58_from_fingerprint(hub_cert_fingerprint: &str) -> String {
    let digest = Sha256::digest(hub_cert_fingerprint.trim().as_bytes());
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    if bytes[0] == 0 {
        bytes[0] = 1;
    }
    encode_base58(&bytes)
}

/// Generates a rotatable 128-bit (16-byte) canonical Base58 public Hub endpoint ID (`21..=22` chars, zero `/s/` prefix).
pub fn generate_endpoint_id_base58() -> Result<String> {
    let mut buf = [0u8; 16];
    getrandom::fill(&mut buf).map_err(|e| anyhow::anyhow!("RNG failure: {e}"))?;
    if buf[0] == 0 {
        buf[0] = 1;
    }
    Ok(encode_base58(&buf))
}

/// Verifies that `s` is a canonical 16-byte Base58 Hub endpoint ID (`16..=22` chars, matching `share-front` `parseLink`).
pub fn is_canonical_endpoint_id_base58(s: &str) -> bool {
    if !(16..=22).contains(&s.len()) {
        return false;
    }
    let Ok(decoded) = decode_base58(s) else {
        return false;
    };
    decoded.len() == 16 && encode_base58(&decoded) == s
}

/// Generates a compact `share-front`-exact 8-byte Base58 share ID (`10..=11` chars, 64 bits of entropy).
pub fn generate_share_id_base58() -> Result<String> {
    let mut buf = [0u8; 8];
    getrandom::fill(&mut buf).map_err(|e| anyhow::anyhow!("RNG failure: {e}"))?;
    if buf[0] == 0 {
        buf[0] = 1;
    }
    Ok(encode_base58(&buf))
}

/// Verifies that `s` is a canonical 8-byte Base58 share ID (`8..=11` chars, matching `share-front` `parseLink`).
pub fn is_canonical_share_id_base58(s: &str) -> bool {
    if !(8..=11).contains(&s.len()) {
        return false;
    }
    let Ok(decoded) = decode_base58(s) else {
        return false;
    };
    decoded.len() == 8 && encode_base58(&decoded) == s
}

/// Deterministic IEEE 802.3 CRC-32 checksum matching `share-front/src/p2p/sdk/v1/crc32.js`.
pub fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

pub fn crc32_hex(bytes: &[u8]) -> String {
    format!("{:08x}", crc32_ieee(bytes))
}

/// Validates an archive / deliverable relative path following `share-front/src/p2p/sdk/v1/paths.js`.
pub fn validate_distribution_path(path: &str) -> Result<String> {
    ensure!(!path.is_empty() && path.len() <= 4096, "unsafe archive path length");
    let clean = path.trim_matches('/');
    ensure!(!clean.is_empty(), "unsafe empty archive path");
    for seg in clean.split('/') {
        ensure!(
            !seg.is_empty() && seg != "." && seg != "..",
            "unsafe traversal segment in '{path}'"
        );
        ensure!(
            seg.len() <= 255 && !seg.ends_with('.') && !seg.ends_with(' '),
            "unsafe trailing character or segment length in '{path}'"
        );
        for ch in seg.chars() {
            ensure!(
                !ch.is_control()
                    && !matches!(
                        ch,
                        '<' | '>' | ':' | '"' | '|' | '?' | '*' | '\\'
                            | '\u{202a}'..='\u{202e}'
                            | '\u{2066}'..='\u{2069}'
                    ),
                "unsafe character in archive path '{path}'"
            );
        }
        let stem = seg.split('.').next().unwrap_or("").to_ascii_lowercase();
        ensure!(
            !matches!(
                stem.as_str(),
                "con" | "prn" | "aux" | "nul"
                    | "com1" | "com2" | "com3" | "com4" | "com5" | "com6" | "com7" | "com8" | "com9"
                    | "lpt1" | "lpt2" | "lpt3" | "lpt4" | "lpt5" | "lpt6" | "lpt7" | "lpt8" | "lpt9"
            ),
            "reserved Windows device name in archive path '{path}'"
        );
    }
    Ok(clean.to_owned())
}

fn percent_encode_fragment_val(raw: &str) -> String {
    url::form_urlencoded::byte_serialize(raw.as_bytes()).collect()
}

/// Constructs a clean root-level per-Hub public forwarding endpoint URL (`https://agentex.cc/{endpoint_id_base58}`).
pub fn build_agentex_hub_endpoint_url(origin: &str, endpoint_id_base58: &str) -> Result<String> {
    ensure!(
        is_canonical_endpoint_id_base58(endpoint_id_base58),
        "endpoint_id_base58 '{}' must be canonical 16-byte Base58",
        endpoint_id_base58
    );
    let base = origin.trim_end_matches('/');
    let parsed =
        Url::parse(&format!("{base}/{endpoint_id_base58}")).context("invalid endpoint origin URL")?;
    Ok(parsed.to_string())
}

/// Constructs an `agentex.cc` distribution or pairing link keeping the password strictly inside `#p=...`.
/// When `route_prefix` is empty (`""`), produces root-level `https://agentex.cc/{endpoint_id}/{share_id}#p=...`
/// matching `share-front` `parseLink` with zero `/s/` path prefix.
pub fn build_agentex_distribution_url(
    origin: &str,
    route_prefix: &str,
    hub_id_base58: &str,
    share_id: &str,
    password: Option<&str>,
) -> Result<String> {
    let base = origin.trim_end_matches('/');
    let prefix = route_prefix.trim_matches('/');
    let raw = if prefix.is_empty() {
        format!("{base}/{hub_id_base58}/{share_id}")
    } else {
        format!("{base}/{prefix}/{hub_id_base58}/{share_id}")
    };
    let mut parsed = Url::parse(&raw).context("invalid distribution origin URL")?;
    if let Some(pw) = password.filter(|s| !s.is_empty()) {
        parsed.set_fragment(Some(&format!("p={}", percent_encode_fragment_val(pw))));
    }
    Ok(parsed.to_string())
}

/// Mirrors `share-front/src/utils/sharePassword.ts`: extracts `#p=` (or legacy `?p=` / `?password=`),
/// and immediately strips any query-string password into `#p=...` so HTTP requests never leak it.
pub fn sanitize_distribution_link(raw_url: &str) -> Result<(String, Option<String>)> {
    let mut parsed = Url::parse(raw_url).context("invalid distribution link URL")?;
    let mut frag_pairs: Vec<(String, String)> = parsed
        .fragment()
        .map(|f| {
            url::form_urlencoded::parse(f.as_bytes())
                .into_owned()
                .collect()
        })
        .unwrap_or_default();

    let mut extracted_pw = frag_pairs
        .iter()
        .find(|(k, _)| k == "p" || k == "password")
        .map(|(_, v)| v.clone());

    let query_pairs: Vec<(String, String)> = parsed.query_pairs().into_owned().collect();
    let mut had_query_pw = false;
    let mut kept_query = Vec::new();
    for (k, v) in query_pairs {
        if k == "p" || k == "password" {
            had_query_pw = true;
            if extracted_pw.is_none() {
                extracted_pw = Some(v);
            }
        } else {
            kept_query.push((k, v));
        }
    }

    if had_query_pw {
        if kept_query.is_empty() {
            parsed.set_query(None);
        } else {
            let mut qp = parsed.query_pairs_mut();
            qp.clear();
            for (k, v) in kept_query {
                qp.append_pair(&k, &v);
            }
        }
        frag_pairs.retain(|(k, _)| k != "p" && k != "password");
        if let Some(ref pw) = extracted_pw {
            frag_pairs.push(("p".to_owned(), pw.clone()));
        }
        let encoded_frag = url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs(frag_pairs.iter().map(|(k, v)| (k.as_str(), v.as_str())))
            .finish();
        parsed.set_fragment(if encoded_frag.is_empty() {
            None
        } else {
            Some(&encoded_frag)
        });
    }

    Ok((parsed.to_string(), extracted_pw.filter(|s| !s.is_empty())))
}

fn derive_password_verifier_hex(password: &str, salt_hex: &str) -> String {
    let mut out = [0u8; 32];
    ring::pbkdf2::derive(
        ring::pbkdf2::PBKDF2_HMAC_SHA256,
        NonZeroU32::new(PBKDF2_ITERATIONS).expect("non-zero iterations"),
        salt_hex.as_bytes(),
        password.as_bytes(),
        &mut out,
    );
    let mut hex = String::with_capacity(64);
    for b in out {
        use std::fmt::Write as _;
        let _ = write!(hex, "{b:02x}");
    }
    hex
}

/// Persisted metadata for an `agentex.cc` deliverable / workspace share (password is salted & hashed).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DistributionShareRecord {
    pub share_id: String,
    pub hub_id_base58: String,
    pub title: String,
    pub file_name: String,
    pub mime_type: String,
    pub size_bytes: usize,
    pub sha256: String,
    pub crc32_hex: String,
    pub inline_small_file: bool,
    pub password_required: bool,
    pub password_salt_hex: String,
    pub password_verifier_hex: String,
    pub public_url_without_secret: String,
    pub created_epoch_secs: u64,
    pub expires_at_epoch_secs: u64,
    pub revoked: bool,
    /// Stored payload bytes (base64) for deterministic range verification & P2P/Relay transfer.
    pub content_b64: String,
}

/// Public summary of a distribution share safe to render in the UI (excludes `password_verifier_hex` & `content_b64`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DistributionSharePublicView {
    pub share_id: String,
    pub hub_id_base58: String,
    pub title: String,
    pub file_name: String,
    pub mime_type: String,
    pub size_bytes: usize,
    pub sha256: String,
    pub crc32_hex: String,
    pub inline_small_file: bool,
    pub password_required: bool,
    pub public_url_without_secret: String,
    pub created_epoch_secs: u64,
    pub expires_at_epoch_secs: u64,
    pub revoked: bool,
}

/// Verified byte-range chunk returned by `read_verified_range`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifiedDistributionRange {
    pub share_id: String,
    pub file_name: String,
    pub offset: usize,
    pub length: usize,
    pub total_size_bytes: usize,
    pub eof: bool,
    pub range_crc32_hex: String,
    pub total_crc32_hex: String,
    pub total_sha256: String,
    pub data_b64: String,
    pub utf8_preview: Option<String>,
}

impl DistributionShareRecord {
    pub fn create(
        origin: &str,
        hub_cert_fingerprint: &str,
        title: String,
        file_name: &str,
        mime_type: String,
        raw_bytes: &[u8],
        password: Option<&str>,
        now_epoch_secs: u64,
        ttl_secs: u64,
    ) -> Result<(Self, String)> {
        let hub_id_base58 = hub_id_base58_from_fingerprint(hub_cert_fingerprint);
        Self::create_with_endpoint(
            origin,
            &hub_id_base58,
            title,
            file_name,
            mime_type,
            raw_bytes,
            password,
            now_epoch_secs,
            ttl_secs,
        )
    }

    /// Creates a root-level `https://agentex.cc/{endpoint_id_base58}/{share_id}#p=...` share bound to
    /// the Hub's active rotatable 16-byte Base58 public endpoint ID (zero `/s/` prefix).
    pub fn create_with_endpoint(
        origin: &str,
        endpoint_id_base58: &str,
        title: String,
        file_name: &str,
        mime_type: String,
        raw_bytes: &[u8],
        password: Option<&str>,
        now_epoch_secs: u64,
        ttl_secs: u64,
    ) -> Result<(Self, String)> {
        ensure!(
            is_canonical_endpoint_id_base58(endpoint_id_base58),
            "invalid 16-byte Base58 endpoint_id_base58 '{}'",
            endpoint_id_base58
        );
        let safe_name = validate_distribution_path(file_name)?;
        let hub_id_base58 = endpoint_id_base58.to_owned();
        let share_id = generate_share_id_base58()?;
        let sha256 = sha256_hex(raw_bytes);
        let crc_hex = crc32_hex(raw_bytes);
        let salt_hex = random_hex32();
        let clean_pw = password.map(str::trim).filter(|s| !s.is_empty());
        let verifier = match clean_pw {
            Some(pw) => derive_password_verifier_hex(pw, &salt_hex),
            None => String::new(),
        };
        let public_no_secret =
            build_agentex_distribution_url(origin, "", &hub_id_base58, &share_id, None)?;
        let full_fragment_url =
            build_agentex_distribution_url(origin, "", &hub_id_base58, &share_id, clean_pw)?;

        let rec = Self {
            share_id,
            hub_id_base58,
            title,
            file_name: safe_name,
            mime_type,
            size_bytes: raw_bytes.len(),
            sha256,
            crc32_hex: crc_hex,
            inline_small_file: raw_bytes.len() <= SMALL_FILE_INLINE_MAX_BYTES,
            password_required: clean_pw.is_some(),
            password_salt_hex: salt_hex,
            password_verifier_hex: verifier,
            public_url_without_secret: public_no_secret,
            created_epoch_secs: now_epoch_secs,
            expires_at_epoch_secs: now_epoch_secs.saturating_add(ttl_secs.max(60)),
            revoked: false,
            content_b64: BASE64_STANDARD.encode(raw_bytes),
        };
        Ok((rec, full_fragment_url))
    }

    pub fn public_view(&self) -> DistributionSharePublicView {
        DistributionSharePublicView {
            share_id: self.share_id.clone(),
            hub_id_base58: self.hub_id_base58.clone(),
            title: self.title.clone(),
            file_name: self.file_name.clone(),
            mime_type: self.mime_type.clone(),
            size_bytes: self.size_bytes,
            sha256: self.sha256.clone(),
            crc32_hex: self.crc32_hex.clone(),
            inline_small_file: self.inline_small_file,
            password_required: self.password_required,
            public_url_without_secret: self.public_url_without_secret.clone(),
            created_epoch_secs: self.created_epoch_secs,
            expires_at_epoch_secs: self.expires_at_epoch_secs,
            revoked: self.revoked,
        }
    }

    /// Verifies share state, expiry, and Hub-local password in constant time.
    pub fn verify_access(&self, supplied_password: Option<&str>, now_epoch_secs: u64) -> Result<()> {
        ensure!(!self.revoked, "distribution share '{}' has been revoked", self.share_id);
        ensure!(
            now_epoch_secs <= self.expires_at_epoch_secs,
            "distribution share '{}' has expired",
            self.share_id
        );
        if self.password_required {
            let pw = supplied_password
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .context("password required for this distribution link (#p=...)")?;
            let candidate = derive_password_verifier_hex(pw, &self.password_salt_hex);
            let ok = bool::from(
                candidate
                    .as_bytes()
                    .ct_eq(self.password_verifier_hex.as_bytes()),
            );
            ensure!(ok, "invalid distribution share password");
        }
        Ok(())
    }

    /// Reads a bounded, checksum-verified byte range (`64 KiB ..= 4 MiB` max window) after Hub-side auth.
    pub fn read_verified_range(
        &self,
        supplied_password: Option<&str>,
        offset: usize,
        requested_max_bytes: usize,
        now_epoch_secs: u64,
    ) -> Result<VerifiedDistributionRange> {
        self.verify_access(supplied_password, now_epoch_secs)?;
        let raw = BASE64_STANDARD
            .decode(&self.content_b64)
            .context("corrupt stored share payload")?;
        ensure!(
            offset <= raw.len(),
            "range offset {offset} exceeds file size {}",
            raw.len()
        );
        let clamped_window = requested_max_bytes.clamp(1024, RELAY_MAX_RANGE_BYTES);
        let end = offset.saturating_add(clamped_window).min(raw.len());
        let slice = &raw[offset..end];
        let utf8_preview = if slice.len() <= SMALL_FILE_INLINE_MAX_BYTES {
            std::str::from_utf8(slice).ok().map(str::to_owned)
        } else {
            None
        };
        Ok(VerifiedDistributionRange {
            share_id: self.share_id.clone(),
            file_name: self.file_name.clone(),
            offset,
            length: slice.len(),
            total_size_bytes: raw.len(),
            eof: end >= raw.len(),
            range_crc32_hex: crc32_hex(slice),
            total_crc32_hex: self.crc32_hex.clone(),
            total_sha256: self.sha256.clone(),
            data_b64: BASE64_STANDARD.encode(slice),
            utf8_preview,
        })
    }
}

/// Subdomain isolation plan keeping `https://agentex.cc/{endpoint_id}` root paths 100% clean (zero `/s/`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentexSubdomainTopology {
    /// Root apex domain reserved for official homepage `/` and per-Hub Base58 root endpoints `/{endpoint_id}` & `/{endpoint_id}/{share_id}#p=...`.
    pub root_origin: String,
    /// Dedicated subdomain for self-hosted authenticated blind relay (`wss://relay.<domain>/v1/dark-tunnel/connect`).
    pub relay_wss_url: String,
    /// Dedicated subdomain for self-hosted authenticated `coturn` (`turn:turn.<domain>:3478?transport=udp`).
    pub turn_url: String,
    /// Dedicated subdomain for platform API, `agtx pro` device authorization, and webhooks (`https://api.<domain>`).
    pub api_origin: String,
    /// Dedicated subdomain for capability-pack registry and binary packages (`https://pkg.<domain>`).
    pub pkg_origin: String,
}

impl AgentexSubdomainTopology {
    pub fn from_root_origin(origin: &str) -> Self {
        let trimmed = origin.trim_end_matches('/');
        let (scheme, host_port) = match Url::parse(trimmed) {
            Ok(u) => {
                let sc = u.scheme().to_owned();
                let host = u.host_str().unwrap_or("agentex.cc").to_owned();
                let hp = match u.port() {
                    Some(p) => format!("{host}:{p}"),
                    None => host,
                };
                (sc, hp)
            }
            Err(_) => ("https".to_owned(), "agentex.cc".to_owned()),
        };
        let ws_scheme = if scheme == "http" { "ws" } else { "wss" };
        let bare_host = host_port.split(':').next().unwrap_or("agentex.cc");
        let is_ip_or_local = bare_host == "localhost" || bare_host.parse::<std::net::IpAddr>().is_ok();
        if is_ip_or_local {
            return Self {
                root_origin: trimmed.to_owned(),
                relay_wss_url: format!("{ws_scheme}://{host_port}/v1/dark-tunnel/connect"),
                turn_url: format!("turn:{bare_host}:3478?transport=udp"),
                api_origin: trimmed.to_owned(),
                pkg_origin: trimmed.to_owned(),
            };
        }
        Self {
            root_origin: format!("{scheme}://{host_port}"),
            relay_wss_url: format!("{ws_scheme}://relay.{host_port}/v1/dark-tunnel/connect"),
            turn_url: format!("turn:turn.{bare_host}:3478?transport=udp"),
            api_origin: format!("{scheme}://api.{host_port}"),
            pkg_origin: format!("{scheme}://pkg.{host_port}"),
        }
    }
}

/// Persisted rotatable public forwarding endpoint state for an `Agentex` Home Center Hub.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HubPublicEndpointRecord {
    pub endpoint_id_base58: String,
    pub edge_bearer_secret: String,
    pub created_epoch_secs: u64,
    pub rotated_at_epoch_secs: u64,
    pub rotation_count: u64,
}

/// Safe UI/RPC view of the Hub's root-level `https://agentex.cc/{endpoint_id}` forwarding endpoint (redacts `edge_bearer_secret`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubPublicEndpointPublicView {
    pub endpoint_id_base58: String,
    pub public_endpoint_url: String,
    pub e2ee_forward_url: String,
    pub rpc_forward_url: String,
    pub pair_forward_url: String,
    pub share_url_template: String,
    pub has_edge_bearer_secret: bool,
    pub created_epoch_secs: u64,
    pub rotated_at_epoch_secs: u64,
    pub rotation_count: u64,
    pub subdomains: AgentexSubdomainTopology,
}

impl HubPublicEndpointRecord {
    pub fn new_random(now_epoch_secs: u64) -> Result<Self> {
        Ok(Self {
            endpoint_id_base58: generate_endpoint_id_base58()?,
            edge_bearer_secret: format!("{}{}", random_hex32(), random_hex32()),
            created_epoch_secs: now_epoch_secs,
            rotated_at_epoch_secs: now_epoch_secs,
            rotation_count: 0,
        })
    }

    /// Rotates `endpoint_id_base58` to a fresh 128-bit Base58 token, returning the retired `endpoint_id_base58`.
    pub fn rotate(&mut self, rotate_secret: bool, now_epoch_secs: u64) -> Result<String> {
        let old_id = self.endpoint_id_base58.clone();
        let mut next_id = generate_endpoint_id_base58()?;
        while next_id == old_id {
            next_id = generate_endpoint_id_base58()?;
        }
        self.endpoint_id_base58 = next_id;
        if rotate_secret {
            self.edge_bearer_secret = format!("{}{}", random_hex32(), random_hex32());
        }
        self.rotated_at_epoch_secs = now_epoch_secs;
        self.rotation_count = self.rotation_count.saturating_add(1);
        Ok(old_id)
    }

    pub fn verify_edge_bearer(&self, candidate: &str) -> bool {
        let a = sha256_hex(self.edge_bearer_secret.trim().as_bytes());
        let b = sha256_hex(candidate.trim().as_bytes());
        bool::from(a.as_bytes().ct_eq(b.as_bytes()))
    }

    pub fn public_view(&self, root_origin: &str) -> HubPublicEndpointPublicView {
        let base = root_origin.trim_end_matches('/');
        let root_ep = format!("{base}/{}", self.endpoint_id_base58);
        HubPublicEndpointPublicView {
            endpoint_id_base58: self.endpoint_id_base58.clone(),
            public_endpoint_url: root_ep.clone(),
            e2ee_forward_url: format!("{root_ep}/e2ee"),
            rpc_forward_url: format!("{root_ep}/rpc"),
            pair_forward_url: format!("{root_ep}/pair"),
            share_url_template: format!("{root_ep}/{{share_id}}#p=..."),
            has_edge_bearer_secret: !self.edge_bearer_secret.trim().is_empty(),
            created_epoch_secs: self.created_epoch_secs,
            rotated_at_epoch_secs: self.rotated_at_epoch_secs,
            rotation_count: self.rotation_count,
            subdomains: AgentexSubdomainTopology::from_root_origin(base),
        }
    }
}

/// Authentication mode for self-hosted `coturn` STUN/TURN servers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CoturnAuthMode {
    /// `coturn --use-auth-secret --static-auth-secret=<secret>` (`HMAC-SHA1` ephemeral `{expires}:{device_id}`).
    #[default]
    HmacSecret,
    /// `coturn --lt-cred-mech --user=<username>:<password>` (static long-term credentials).
    StaticPassword,
}

/// Unified persisted configuration for `agentex.cc` distribution + Self-Hosted Authenticated Relay & `coturn`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SelfHostedRelayTurnConfig {
    pub distribution_origin: String,
    pub relay_wss_url: Option<String>,
    pub relay_password: Option<String>,
    pub relay_cert_pin_sha256: Option<String>,
    pub coturn_urls: Vec<String>,
    pub coturn_realm: String,
    pub coturn_auth_mode: CoturnAuthMode,
    pub coturn_username: Option<String>,
    pub coturn_secret: Option<String>,
    pub include_public_stun_fallback: bool,
}

impl Default for SelfHostedRelayTurnConfig {
    fn default() -> Self {
        Self {
            distribution_origin: "https://agentex.cc".to_owned(),
            relay_wss_url: None,
            relay_password: None,
            relay_cert_pin_sha256: None,
            coturn_urls: Vec::new(),
            coturn_realm: "agentex.cc".to_owned(),
            coturn_auth_mode: CoturnAuthMode::HmacSecret,
            coturn_username: Some("agentex".to_owned()),
            coturn_secret: None,
            include_public_stun_fallback: true,
        }
    }
}

/// Redacted public status view of [`SelfHostedRelayTurnConfig`] (never leaks passwords or secrets).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHostedRelayTurnPublicView {
    pub distribution_origin: String,
    pub relay_wss_url: Option<String>,
    pub has_relay_password: bool,
    pub relay_cert_pin_sha256: Option<String>,
    pub coturn_urls: Vec<String>,
    pub coturn_realm: String,
    pub coturn_auth_mode: CoturnAuthMode,
    pub coturn_username: Option<String>,
    pub has_coturn_secret: bool,
    pub include_public_stun_fallback: bool,
}

impl SelfHostedRelayTurnConfig {
    pub fn public_view(&self) -> SelfHostedRelayTurnPublicView {
        SelfHostedRelayTurnPublicView {
            distribution_origin: self.distribution_origin.clone(),
            relay_wss_url: self.relay_wss_url.clone(),
            has_relay_password: self
                .relay_password
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty()),
            relay_cert_pin_sha256: self.relay_cert_pin_sha256.clone(),
            coturn_urls: self.coturn_urls.clone(),
            coturn_realm: self.coturn_realm.clone(),
            coturn_auth_mode: self.coturn_auth_mode,
            coturn_username: self.coturn_username.clone(),
            has_coturn_secret: self
                .coturn_secret
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty()),
            include_public_stun_fallback: self.include_public_stun_fallback,
        }
    }

    /// Generates W3C `RTCIceServer` entries honoring either `coturn` `HMAC-SHA1` (`use-auth-secret`)
    /// or static `lt-cred-mech` (`username + password`), plus optional public STUN fallback.
    pub fn build_ice_servers(
        &self,
        device_id: &str,
        now_epoch_secs: u64,
        ttl_secs: u64,
    ) -> Vec<crate::IceServerDescriptor> {
        let mut servers = Vec::new();
        if self.include_public_stun_fallback {
            servers.push(crate::IceServerDescriptor {
                urls: vec![
                    "stun:stun.cloudflare.com:3478".to_owned(),
                    "stun:stun.l.google.com:19302".to_owned(),
                ],
                username: None,
                credential: None,
            });
        }
        if !self.coturn_urls.is_empty() {
            match (
                self.coturn_auth_mode,
                self.coturn_secret.as_deref().map(str::trim).filter(|s| !s.is_empty()),
            ) {
                (CoturnAuthMode::HmacSecret, Some(secret)) => {
                    let expires = now_epoch_secs.saturating_add(ttl_secs.max(60));
                    let username = format!("{expires}:{device_id}");
                    let key = ring::hmac::Key::new(
                        ring::hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY,
                        secret.as_bytes(),
                    );
                    let tag = ring::hmac::sign(&key, username.as_bytes());
                    let credential = BASE64_STANDARD.encode(tag.as_ref());
                    servers.push(crate::IceServerDescriptor {
                        urls: self.coturn_urls.clone(),
                        username: Some(username),
                        credential: Some(credential),
                    });
                }
                (CoturnAuthMode::StaticPassword, Some(password)) => {
                    let user = self
                        .coturn_username
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .unwrap_or("agentex");
                    servers.push(crate::IceServerDescriptor {
                        urls: self.coturn_urls.clone(),
                        username: Some(user.to_owned()),
                        credential: Some(password.to_owned()),
                    });
                }
                (_, None) => {
                    // Pure STUN-only self-hosted entry if no TURN secret configured yet
                    servers.push(crate::IceServerDescriptor {
                        urls: self.coturn_urls.clone(),
                        username: None,
                        credential: None,
                    });
                }
            }
        }
        servers
    }
}

/// Ready-to-deploy hardened configuration bundle for self-hosted `coturn` + authenticated `Agentex` Relay.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHostedDeployBundle {
    pub coturn_turnserver_conf: String,
    pub docker_compose_yaml: String,
}

/// Deterministically generates hardened `turnserver.conf` (blocking private-IP TURN relay SSRF)
/// and self-hosted `docker-compose.yml` matching [`SelfHostedRelayTurnConfig`].
pub fn generate_self_hosted_relay_coturn_bundle(
    cfg: &SelfHostedRelayTurnConfig,
    cluster_id: &str,
) -> SelfHostedDeployBundle {
    let realm = if cfg.coturn_realm.trim().is_empty() {
        "agentex.cc"
    } else {
        cfg.coturn_realm.trim()
    };
    let secret_placeholder = cfg
        .coturn_secret
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("<CHANGE_ME_COTURN_SECRET>");
    let auth_block = match cfg.coturn_auth_mode {
        CoturnAuthMode::HmacSecret => {
            format!("use-auth-secret\nstatic-auth-secret={secret_placeholder}")
        }
        CoturnAuthMode::StaticPassword => {
            let user = cfg
                .coturn_username
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("agentex");
            format!("lt-cred-mech\nuser={user}:{secret_placeholder}")
        }
    };
    let relay_pw = cfg
        .relay_password
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("<CHANGE_ME_RELAY_PASSWORD>");

    let coturn_turnserver_conf = format!(
        "# Agentex Self-Hosted Hardened coturn Configuration\n\
         listening-port=3478\n\
         tls-listening-port=5349\n\
         fingerprint\n\
         realm={realm}\n\
         {auth_block}\n\
         total-quota=200\n\
         stale-nonce=600\n\
         no-multicast-peers\n\
         no-cli\n\
         # Block TURN relay bounce into internal private subnets\n\
         denied-peer-ip=127.0.0.0-127.255.255.255\n\
         denied-peer-ip=10.0.0.0-10.255.255.255\n\
         denied-peer-ip=172.16.0.0-172.31.255.255\n\
         denied-peer-ip=192.168.0.0-192.168.255.255\n\
         denied-peer-ip=169.254.0.0-169.254.255.255\n"
    );

    let docker_compose_yaml = format!(
        "services:\n\
         \x20 agentex-relay:\n\
         \x20   image: ghcr.io/agentex-ai/agentex-hub:latest\n\
         \x20   container_name: agentex-blind-relay\n\
         \x20   restart: unless-stopped\n\
         \x20   command: [\"--listen\", \"0.0.0.0:9443\", \"--tls\"]\n\
         \x20   ports:\n\
         \x20     - \"9443:9443\"\n\
         \x20   environment:\n\
         \x20     - AGENTEX_RELAY_CLUSTER_ID={cluster_id}\n\
         \x20     - AGENTEX_RELAY_AUTH_SECRET={relay_pw}\n\
         \x20 coturn:\n\
         \x20   image: coturn/coturn:4.6.3-alpine\n\
         \x20   container_name: agentex-coturn\n\
         \x20   restart: unless-stopped\n\
         \x20   network_mode: host\n\
         \x20   volumes:\n\
         \x20     - ./turnserver.conf:/etc/coturn/turnserver.conf:ro\n"
    );

    SelfHostedDeployBundle {
        coturn_turnserver_conf,
        docker_compose_yaml,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base58_fragment_password_and_verified_range_match_share_front_discipline() -> Result<()> {
        let raw = b"Agentex deterministic deliverable payload";
        let b58 = encode_base58(raw);
        assert_eq!(decode_base58(&b58)?, raw);

        // Query password `?p=` MUST migrate to `#p=` fragment and vanish from HTTP query string
        let (clean_url, pw) = sanitize_distribution_link(
            "https://agentex.cc/4fK9mP2xQ7vB3nL8wZ1rT/8nR3vT7wZ9k?lang=zh&p=mySecret#view=grid",
        )?;
        let parsed_clean = Url::parse(&clean_url)?;
        assert_eq!(pw.as_deref(), Some("mySecret"));
        assert_eq!(parsed_clean.query(), Some("lang=zh"));
        assert_eq!(parsed_clean.fragment(), Some("view=grid&p=mySecret"));

        let mut ep = HubPublicEndpointRecord::new_random(1_000)?;
        assert!(is_canonical_endpoint_id_base58(&ep.endpoint_id_base58));
        let first_id = ep.endpoint_id_base58.clone();
        let view = ep.public_view("https://agentex.cc");
        assert_eq!(view.public_endpoint_url, format!("https://agentex.cc/{first_id}"));
        assert_eq!(
            view.subdomains.relay_wss_url,
            "wss://relay.agentex.cc/v1/dark-tunnel/connect"
        );
        assert_eq!(view.subdomains.api_origin, "https://api.agentex.cc");

        let retired = ep.rotate(true, 1_200)?;
        assert_eq!(retired, first_id);
        assert_ne!(ep.endpoint_id_base58, first_id);
        assert!(is_canonical_endpoint_id_base58(&ep.endpoint_id_base58));

        let (rec, full_link) = DistributionShareRecord::create_with_endpoint(
            "https://agentex.cc",
            &ep.endpoint_id_base58,
            "验收报告分发".into(),
            "reports/acceptance-v1.md",
            "text/markdown".into(),
            raw,
            Some("pass-9527"),
            1_000,
            3_600,
        )?;
        assert!(!full_link.contains("/s/"));
        assert!(full_link.starts_with(&format!("https://agentex.cc/{}/", ep.endpoint_id_base58)));
        assert!(is_canonical_share_id_base58(&rec.share_id));
        assert!(full_link.contains("#p=pass-9527"));
        assert!(!rec.public_url_without_secret.contains("pass-9527"));

        // Wrong password rejected in constant time; expired rejected
        assert!(rec.read_verified_range(Some("wrong"), 0, 65536, 1_100).is_err());
        assert!(rec.read_verified_range(Some("pass-9527"), 0, 65536, 9_999).is_err());

        // Correct password returns verified range + CRC32 + SHA256
        let chunk = rec.read_verified_range(Some("pass-9527"), 0, 65536, 1_100)?;
        assert_eq!(chunk.length, raw.len());
        assert!(chunk.eof);
        assert_eq!(chunk.range_crc32_hex, crc32_hex(raw));
        Ok(())
    }

    #[test]
    fn coturn_supports_both_hmac_secret_and_static_password_modes() {
        let mut cfg = SelfHostedRelayTurnConfig {
            coturn_urls: vec!["turn:turn.agentex.cc:3478?transport=udp".into()],
            coturn_auth_mode: CoturnAuthMode::HmacSecret,
            coturn_secret: Some("turn-secret-key".into()),
            include_public_stun_fallback: false,
            ..Default::default()
        };
        let ice_hmac = cfg.build_ice_servers("dev-phone-01", 2_000, 600);
        assert_eq!(ice_hmac.len(), 1);
        assert_eq!(ice_hmac[0].username.as_deref(), Some("2600:dev-phone-01"));
        assert!(ice_hmac[0].credential.is_some());

        cfg.coturn_auth_mode = CoturnAuthMode::StaticPassword;
        cfg.coturn_username = Some("family-node".into());
        cfg.coturn_secret = Some("static-pw-123".into());
        let ice_static = cfg.build_ice_servers("dev-phone-01", 2_000, 600);
        assert_eq!(ice_static[0].username.as_deref(), Some("family-node"));
        assert_eq!(ice_static[0].credential.as_deref(), Some("static-pw-123"));
    }
}
