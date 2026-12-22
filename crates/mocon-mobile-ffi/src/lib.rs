//! Cross-platform Mobile (iOS Swift / Android JNI) & Lightweight Thin-Terminal
//! C-ABI Client Bridge (`mocon-mobile-ffi`).
//!
//! Provides both:
//! 1. Safe Rust [`MobileByocClient`] for native mobile/embedded shells
//! 2. Panic-safe `extern "C"` exports (`mocon_ffi_rpc_call`, `mocon_ffi_free_string`)
//!    enabling any thin terminal or mobile app to pair, inspect cluster state, execute 3A
//!    task handoffs, and respond to Lease-Detached HITL approvals / camera captures.

use anyhow::{Context, Result, bail, ensure};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use mocon_fabric::{
    DeviceRole, KnockPollStatus, KnockTicket, LocalBootstrapCredential,
    PreparedPeerKnockHandshake, ShortCodePairSealedResponse, ShortCodePairedSecret,
    prepare_peer_knock_handshake, prepare_short_code_handshake, read_local_bootstrap_file,
};
use mocon_protocol::{JsonRpcRequest, JsonRpcResponse};
use reqwest::Client;
use rustls::{
    DigitallySignedStruct, Error as RustlsError, SignatureScheme,
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    crypto::{ring as rustls_ring, verify_tls12_signature, verify_tls13_signature},
};
use rustls_pki_types::{CertificateDer, ServerName, UnixTime};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    ffi::{CStr, CString},
    os::raw::c_char,
    sync::Arc,
    time::Duration,
};
use subtle::ConstantTimeEq;
use url::Url;

/// Parsed `mocon://pair?hub=...&cluster=...&code=...&fp=sha256:<64-hex>` QR pairing payload.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingQrPayload {
    pub hub_url: String,
    pub cluster_id: String,
    pub invite_code: String,
    pub cert_sha256_fingerprint: Option<String>,
}

impl PairingQrPayload {
    pub fn parse(qr_uri: &str) -> Result<Self> {
        let parsed = Url::parse(qr_uri.trim()).context("invalid pairing QR URI")?;
        ensure!(
            parsed.scheme() == "mocon" && parsed.host_str() == Some("pair"),
            "pairing URI must start with mocon://pair"
        );
        let mut hub_url = None;
        let mut cluster_id = None;
        let mut invite_code = None;
        let mut fp = None;
        for (k, v) in parsed.query_pairs() {
            match k.as_ref() {
                "ep" | "hub" | "gateway" if !v.trim().is_empty() => hub_url = Some(v.into_owned()),
                "cluster" => cluster_id = Some(v.into_owned()),
                "code" => invite_code = Some(v.into_owned()),
                "fp" if !v.trim().is_empty() => fp = Some(v.into_owned()),
                _ => {}
            }
        }
        Ok(Self {
            hub_url: hub_url.context("missing 'ep' or 'hub' parameter in pairing URI")?,
            cluster_id: cluster_id.unwrap_or_else(|| "home-cluster".to_owned()),
            invite_code: invite_code.context("missing 'code' parameter in pairing URI")?,
            cert_sha256_fingerprint: fp,
        })
    }
}

fn decode_sha256_fingerprint(fp: &str) -> Result<[u8; 32]> {
    let hex_str = fp
        .trim()
        .strip_prefix("sha256:")
        .unwrap_or(fp.trim());
    ensure!(
        hex_str.len() == 64,
        "X.509 SHA-256 fingerprint must be 64 hex chars (got {})",
        hex_str.len()
    );
    let mut out = [0u8; 32];
    for (i, chunk) in hex_str.as_bytes().chunks_exact(2).enumerate() {
        let s = std::str::from_utf8(chunk).context("non-UTF8 hex fingerprint")?;
        out[i] = u8::from_str_radix(s, 16).context("invalid hex digit in X.509 fingerprint")?;
    }
    Ok(out)
}

/// Cryptographic X.509 DER SHA-256 fingerprint TLS verifier (`rustls::ServerCertVerifier`).
///
/// Guarantees:
/// 1. Constant-time SHA-256 equality between the server's presented leaf X.509 DER certificate
///    and the `fp=sha256:<64-hex>` scanned out-of-band from the QR code (blocks MITM certificates!).
/// 2. Full `ring` cryptographic verification of the TLS 1.2 / TLS 1.3 handshake signature,
///    proving the peer possesses the matching private key across any LAN, mDNS, or Tailscale IP.
#[derive(Debug)]
struct FingerprintPinningCertVerifier {
    expected_sha256: [u8; 32],
    provider: Arc<rustls::crypto::CryptoProvider>,
}

impl FingerprintPinningCertVerifier {
    fn new(expected_sha256: [u8; 32]) -> Self {
        Self {
            expected_sha256,
            provider: Arc::new(rustls_ring::default_provider()),
        }
    }
}

impl ServerCertVerifier for FingerprintPinningCertVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> std::result::Result<ServerCertVerified, RustlsError> {
        let actual_digest = Sha256::digest(end_entity.as_ref());
        let matches: bool = actual_digest
            .as_slice()
            .ct_eq(&self.expected_sha256)
            .into();
        if !matches {
            return Err(RustlsError::General(
                "X.509 certificate SHA-256 fingerprint mismatch against pinned QR identity".into(),
            ));
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, RustlsError> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, RustlsError> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// Ephemeral TLS verifier used exclusively during the initial 6-digit SAS channel-binding probe:
/// cryptographically verifies the server's TLS 1.2/1.3 handshake signature while capturing its exact
/// leaf X.509 DER `sha256:<64-hex>` digest so `prepare_short_code_handshake` binds it against MITM!
#[derive(Debug)]
struct CertificateCapturingVerifier {
    captured_sha256_fp: Arc<std::sync::Mutex<Option<String>>>,
    provider: Arc<rustls::crypto::CryptoProvider>,
}

impl CertificateCapturingVerifier {
    fn new(captured_sha256_fp: Arc<std::sync::Mutex<Option<String>>>) -> Self {
        Self {
            captured_sha256_fp,
            provider: Arc::new(rustls_ring::default_provider()),
        }
    }
}

impl ServerCertVerifier for CertificateCapturingVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> std::result::Result<ServerCertVerified, RustlsError> {
        let digest = Sha256::digest(end_entity.as_ref());
        let mut hex = String::with_capacity(71);
        hex.push_str("sha256:");
        for b in digest {
            use std::fmt::Write as _;
            let _ = write!(&mut hex, "{b:02x}");
        }
        *self.captured_sha256_fp.lock().expect("captured_fp lock") = Some(hex);
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, RustlsError> {
        verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, RustlsError> {
        verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

fn parse_device_role(role: &str) -> Result<DeviceRole> {
    serde_json::from_value(Value::String(role.trim().to_owned()))
        .with_context(|| format!("invalid DeviceRole '{role}'"))
}

/// Safe high-level BYOC workspace client usable by iOS, Android, and embedded Rust shells.
#[derive(Clone)]
pub struct MobileByocClient {
    rpc_url: String,
    http: Client,
}

impl MobileByocClient {
    /// Returns the underlying `reqwest::Client` (preserving X.509 certificate pinning when constructed via [`Self::new_pinned`]).
    pub fn http_client(&self) -> &Client {
        &self.http
    }

    pub fn new(gateway_base_url: &str) -> Result<Self> {
        let http = Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(15))
            .user_agent("mocon-mobile-ffi/0.1")
            .build()
            .context("failed to build mobile HTTP client")?;
        Ok(Self {
            rpc_url: format!("{}/rpc", gateway_base_url.trim_end_matches('/')),
            http,
        })
    }

    /// Constructs a certificate-pinned HTTPS BYOC client verifying the Hub's exact X.509 DER
    /// `sha256:<64-hex>` fingerprint during the TLS handshake.
    pub fn new_pinned(gateway_base_url: &str, expected_sha256_fp: &str) -> Result<Self> {
        let expected = decode_sha256_fingerprint(expected_sha256_fp)?;
        let provider = Arc::new(rustls_ring::default_provider());
        let tls_cfg = rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .context("failed to configure TLS versions")?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(FingerprintPinningCertVerifier::new(
                expected,
            )))
            .with_no_client_auth();

        let http = Client::builder()
            .no_proxy()
            .use_preconfigured_tls(tls_cfg)
            .timeout(Duration::from_secs(15))
            .user_agent("mocon-mobile-ffi/0.1-pinned")
            .build()
            .context("failed to build certificate-pinned HTTPS mobile client")?;
        Ok(Self {
            rpc_url: format!("{}/rpc", gateway_base_url.trim_end_matches('/')),
            http,
        })
    }

    /// Parses a scanned `mocon://pair?...` QR code URI, establishes a certificate-pinned TLS session
    /// (when `https://` + `fp=sha256:...` are present), and completes one-time device pairing!
    pub async fn pair_from_qr_uri(
        qr_uri: &str,
        display_name: &str,
        role: &str,
        capabilities: &[&str],
    ) -> Result<(Self, Value)> {
        let qr = PairingQrPayload::parse(qr_uri)?;
        let client = if qr.hub_url.starts_with("https://") {
            let fp = qr
                .cert_sha256_fingerprint
                .as_deref()
                .context("HTTPS pairing URI missing required 'fp=sha256:...' certificate pin")?;
            Self::new_pinned(&qr.hub_url, fp)?
        } else {
            Self::new(&qr.hub_url)?
        };
        let paired = client
            .pair_device(&qr.invite_code, display_name, role, capabilities)
            .await?;
        Ok((client, paired))
    }

    /// L1 · Zero-Click Same-Host Bootstrap: reads `<home_dir>/.mocon/local-bootstrap.json` (`0600` private file)
    /// and returns an automatically X.509-pinned client + local owner credentials with 0 user input!
    pub fn from_local_bootstrap(
        home_dir: &std::path::Path,
    ) -> Result<(Self, LocalBootstrapCredential)> {
        let cred = read_local_bootstrap_file(home_dir)?;
        let client = if cred.gateway_url.starts_with("https://") {
            Self::new_pinned(&cred.gateway_url, &cred.hub_cert_fingerprint)?
        } else {
            Self::new(&cred.gateway_url)?
        };
        Ok((client, cred))
    }

    /// L2 · Zero-Scan Direct LAN / mDNS / Tailscale 6-Digit Pairing (`NNN-NNN`, e.g. `"482-915"`):
    /// observes the Hub's actual TLS X.509 leaf certificate on the wire, executes the forward-secret
    /// `X25519 + 60,000-round PBKDF2-HMAC-SHA256` channel-bound handshake, and silently pins the
    /// verified 64-hex X.509 fingerprint upon `ChaCha20-Poly1305` unsealing!
    pub async fn pair_with_short_code(
        hub_url: &str,
        short_code: &str,
        display_name: &str,
        role: &str,
        capabilities: &[&str],
    ) -> Result<(Self, ShortCodePairedSecret)> {
        let base = hub_url.trim().trim_end_matches('/');
        let parsed_role = parse_device_role(role)?;
        let caps_set = capabilities.iter().map(|s| (*s).to_owned()).collect();

        if base.starts_with("https://") {
            let captured_fp = Arc::new(std::sync::Mutex::new(None));
            let provider = Arc::new(rustls_ring::default_provider());
            let tls_cfg = rustls::ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .context("failed to configure TLS versions")?
                .dangerous()
                .with_custom_certificate_verifier(Arc::new(CertificateCapturingVerifier::new(
                    captured_fp.clone(),
                )))
                .with_no_client_auth();

            let probe_http = Client::builder()
                .no_proxy()
                .use_preconfigured_tls(tls_cfg)
                .timeout(Duration::from_secs(12))
                .user_agent("mocon-mobile-ffi/0.1-sas-probe")
                .build()?;

            let hello_resp = probe_http
                .get(format!("{base}/v1/pair/hello"))
                .send()
                .await
                .context("failed to reach Hub /v1/pair/hello over TLS")?;
            if !hello_resp.status().is_success() {
                bail!("Hub /v1/pair/hello returned HTTP {}", hello_resp.status());
            }

            let observed_fp = captured_fp
                .lock()
                .expect("captured_fp lock")
                .clone()
                .context("failed to capture peer X.509 certificate during TLS handshake")?;

            let handshake = prepare_short_code_handshake(
                short_code,
                Some(observed_fp),
                display_name,
                parsed_role,
                caps_set,
            )?;

            let pair_resp = probe_http
                .post(format!("{base}/v1/pair/short-code"))
                .json(&handshake.request)
                .send()
                .await
                .context("failed to POST 6-digit SAS pairing handshake")?;
            if !pair_resp.status().is_success() {
                let st = pair_resp.status();
                let txt = pair_resp.text().await.unwrap_or_default();
                bail!("6-digit pairing rejected (HTTP {st}): {txt}");
            }
            let sealed: ShortCodePairSealedResponse = pair_resp.json().await?;
            let secret = handshake.unseal_response(&sealed)?;
            let pinned_client = Self::new_pinned(base, &secret.hub_cert_fingerprint)?;
            Ok((pinned_client, secret))
        } else {
            let plain_http = Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(12))
                .build()?;
            let handshake = prepare_short_code_handshake(
                short_code,
                None,
                display_name,
                parsed_role,
                caps_set,
            )?;
            let pair_resp = plain_http
                .post(format!("{base}/v1/pair/short-code"))
                .json(&handshake.request)
                .send()
                .await?;
            if !pair_resp.status().is_success() {
                let st = pair_resp.status();
                let txt = pair_resp.text().await.unwrap_or_default();
                bail!("6-digit pairing rejected (HTTP {st}): {txt}");
            }
            let sealed: ShortCodePairSealedResponse = pair_resp.json().await?;
            let secret = handshake.unseal_response(&sealed)?;
            Ok((Self::new(base)?, secret))
        }
    }

    /// L3 · Cross-Net Blind Edge Relay 6-Digit Rendezvous Pairing (`NNN-NNN`, e.g. `"739-402"`):
    /// connects ONLY to the Edge Relay (requiring no home IP, no cluster ID, and no QR code),
    /// unsealing the Home Dark Hub's forward-secret `X25519 + ChaCha20-Poly1305` credentials & E2EE key!
    pub async fn pair_via_relay_short_code(
        relay_url: &str,
        relay_cert_sha256_pin: Option<&str>,
        short_code: &str,
        display_name: &str,
        role: &str,
        capabilities: &[&str],
    ) -> Result<(Self, ShortCodePairedSecret)> {
        let base = relay_url.trim().trim_end_matches('/');
        let relay_client = match relay_cert_sha256_pin.map(str::trim).filter(|s| !s.is_empty()) {
            Some(pin) => Self::new_pinned(base, pin)?,
            None => Self::new(base)?,
        };
        let parsed_role = parse_device_role(role)?;
        let caps_set = capabilities.iter().map(|s| (*s).to_owned()).collect();
        let handshake = prepare_short_code_handshake(
            short_code,
            None,
            display_name,
            parsed_role,
            caps_set,
        )?;
        let resp = relay_client
            .http
            .post(format!("{base}/v1/dark-tunnel/rendezvous/pair"))
            .json(&handshake.request)
            .send()
            .await
            .context("failed to reach Edge Relay /v1/dark-tunnel/rendezvous/pair")?;
        if !resp.status().is_success() {
            let st = resp.status();
            let txt = resp.text().await.unwrap_or_default();
            bail!("Relay 6-digit rendezvous rejected (HTTP {st}): {txt}");
        }
        let sealed: ShortCodePairSealedResponse = resp.json().await?;
        let secret = handshake.unseal_response(&sealed)?;
        Ok((relay_client, secret))
    }

    /// L4 · Zero-Code Peer-Assisted Knock (Step 1): submits an X25519 + TLS leaf channel-bound
    /// knock request to `hub_url` with 0 code typing and 0 QR scanning, awaiting 1-tap approval
    /// on any already-paired phone/desktop in the cluster!
    pub async fn submit_peer_knock(
        hub_url: &str,
        display_name: &str,
        role: &str,
        capabilities: &[&str],
    ) -> Result<(KnockTicket, PreparedPeerKnockHandshake)> {
        let base = hub_url.trim().trim_end_matches('/');
        let parsed_role = parse_device_role(role)?;
        let caps_set = capabilities.iter().map(|s| (*s).to_owned()).collect();

        if base.starts_with("https://") {
            let captured_fp = Arc::new(std::sync::Mutex::new(None));
            let provider = Arc::new(rustls_ring::default_provider());
            let tls_cfg = rustls::ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .context("failed to configure TLS versions")?
                .dangerous()
                .with_custom_certificate_verifier(Arc::new(CertificateCapturingVerifier::new(
                    captured_fp.clone(),
                )))
                .with_no_client_auth();
            let probe_http = Client::builder()
                .no_proxy()
                .use_preconfigured_tls(tls_cfg)
                .timeout(Duration::from_secs(12))
                .build()?;

            let hello = probe_http.get(format!("{base}/v1/pair/hello")).send().await?;
            if !hello.status().is_success() {
                bail!("Hub /v1/pair/hello HTTP {}", hello.status());
            }
            let obs_fp = captured_fp
                .lock()
                .expect("captured_fp lock")
                .clone()
                .context("failed to capture Hub TLS X.509 certificate")?;

            let handshake =
                prepare_peer_knock_handshake(Some(obs_fp), display_name, parsed_role, caps_set)?;
            let resp = probe_http
                .post(format!("{base}/v1/pair/knock"))
                .json(&handshake.request)
                .send()
                .await?;
            if !resp.status().is_success() {
                let st = resp.status();
                let txt = resp.text().await.unwrap_or_default();
                bail!("peer knock rejected (HTTP {st}): {txt}");
            }
            let ticket: KnockTicket = resp.json().await?;
            ensure!(
                ticket.visual_phrase == handshake.expected_visual_phrase,
                "TLS MITM detected on peer knock: Hub visual phrase '{}' != client observed '{}'",
                ticket.visual_phrase,
                handshake.expected_visual_phrase
            );
            Ok((ticket, handshake))
        } else {
            let plain_http = Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(12))
                .build()?;
            let handshake =
                prepare_peer_knock_handshake(None, display_name, parsed_role, caps_set)?;
            let resp = plain_http
                .post(format!("{base}/v1/pair/knock"))
                .json(&handshake.request)
                .send()
                .await?;
            if !resp.status().is_success() {
                let st = resp.status();
                let txt = resp.text().await.unwrap_or_default();
                bail!("peer knock rejected (HTTP {st}): {txt}");
            }
            let ticket: KnockTicket = resp.json().await?;
            Ok((ticket, handshake))
        }
    }

    /// L4 · Zero-Code Peer-Assisted Knock (Step 2): polls `/v1/pair/knock/{knock_id}` until an
    /// already-paired device approves, unsealing the forward-secret `X25519 + ChaCha20-Poly1305`
    /// credentials and silently pinning the Hub's X.509 fingerprint!
    pub async fn await_peer_knock_approval(
        hub_url: &str,
        ticket: &KnockTicket,
        handshake: PreparedPeerKnockHandshake,
        timeout: Duration,
    ) -> Result<(Self, ShortCodePairedSecret)> {
        let base = hub_url.trim().trim_end_matches('/');
        let poll_http = if base.starts_with("https://") {
            let captured_fp = Arc::new(std::sync::Mutex::new(None));
            let provider = Arc::new(rustls_ring::default_provider());
            let tls_cfg = rustls::ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()?
                .dangerous()
                .with_custom_certificate_verifier(Arc::new(CertificateCapturingVerifier::new(
                    captured_fp,
                )))
                .with_no_client_auth();
            Client::builder()
                .no_proxy()
                .use_preconfigured_tls(tls_cfg)
                .timeout(Duration::from_secs(10))
                .build()?
        } else {
            Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(10))
                .build()?
        };

        let deadline = tokio::time::Instant::now() + timeout;
        loop {
            let resp = poll_http
                .get(format!("{base}/v1/pair/knock/{}", ticket.knock_id))
                .send()
                .await?;
            if !resp.status().is_success() {
                let st = resp.status();
                let txt = resp.text().await.unwrap_or_default();
                bail!("knock poll failed (HTTP {st}): {txt}");
            }
            let status: KnockPollStatus = resp.json().await?;
            match status {
                KnockPollStatus::Pending { .. } => {
                    if tokio::time::Instant::now() >= deadline {
                        bail!("timed out waiting for peer device to approve knock");
                    }
                    tokio::time::sleep(Duration::from_millis(60)).await;
                }
                KnockPollStatus::Denied {
                    decided_by_device_id,
                } => {
                    bail!("peer device '{}' denied knock request", decided_by_device_id);
                }
                KnockPollStatus::Approved { sealed, .. } => {
                    let secret = handshake.unseal_approved_response(&ticket.knock_id, &sealed)?;
                    let client = if base.starts_with("https://") {
                        Self::new_pinned(base, &secret.hub_cert_fingerprint)?
                    } else {
                        Self::new(base)?
                    };
                    return Ok((client, secret));
                }
            }
        }
    }

    /// 3A Resumable Chunked Workspace Upload: automatically resumes from the Hub's recorded
    /// `received_bytes` offset (surviving mobile Wi-Fi <-> 5G handoffs) and commits by SHA-256 CAS!
    pub async fn upload_workspace_blob_chunked(
        &self,
        device_token: &str,
        upload_id: &str,
        file_name: &str,
        mime_type: &str,
        data: &[u8],
        chunk_size: usize,
        run_id: Option<&str>,
    ) -> Result<Value> {
        let base = self.rpc_url.trim_end_matches("/rpc");
        let digest = Sha256::digest(data);
        let mut sha_hex = String::with_capacity(64);
        for b in digest {
            use std::fmt::Write as _;
            let _ = write!(&mut sha_hex, "{b:02x}");
        }

        let init_resp = self
            .http
            .post(format!("{base}/v1/workspace/upload/init"))
            .bearer_auth(device_token)
            .json(&json!({
                "upload_id": upload_id,
                "file_name": file_name,
                "mime_type": mime_type,
                "total_bytes": data.len(),
                "expected_sha256": sha_hex,
                "run_id": run_id,
            }))
            .send()
            .await?;
        if !init_resp.status().is_success() {
            let st = init_resp.status();
            let txt = init_resp.text().await.unwrap_or_default();
            bail!("workspace upload init failed (HTTP {st}): {txt}");
        }
        let init_json: Value = init_resp.json().await?;
        if init_json["completed"].as_bool().unwrap_or(false) {
            return Ok(json!({
                "sha256": sha_hex,
                "deduplicated": true,
                "size_bytes": data.len(),
            }));
        }

        let step = chunk_size.max(256);
        let mut offset = init_json["received_bytes"].as_u64().unwrap_or(0) as usize;
        while offset < data.len() {
            let end = (offset + step).min(data.len());
            let chunk_b64 = URL_SAFE_NO_PAD.encode(&data[offset..end]);
            let ch_resp = self
                .http
                .post(format!("{base}/v1/workspace/upload/{upload_id}/chunk"))
                .bearer_auth(device_token)
                .json(&json!({
                    "offset": offset,
                    "chunk_b64": chunk_b64,
                }))
                .send()
                .await?;
            if !ch_resp.status().is_success() {
                let st = ch_resp.status();
                let txt = ch_resp.text().await.unwrap_or_default();
                bail!("workspace chunk upload at {offset} failed (HTTP {st}): {txt}");
            }
            let prog: Value = ch_resp.json().await?;
            offset = prog["received_bytes"].as_u64().unwrap_or(end as u64) as usize;
        }

        let fin_resp = self
            .http
            .post(format!("{base}/v1/workspace/upload/{upload_id}/complete"))
            .bearer_auth(device_token)
            .send()
            .await?;
        if !fin_resp.status().is_success() {
            let st = fin_resp.status();
            let txt = fin_resp.text().await.unwrap_or_default();
            bail!("workspace upload finalize failed (HTTP {st}): {txt}");
        }
        Ok(fin_resp.json().await?)
    }

    /// Downloads a shared 3A workspace blob from `/v1/workspace/blobs/{sha256}` and cryptographically
    /// verifies its SHA-256 content address end-to-end!
    pub async fn download_workspace_blob(
        &self,
        device_token: &str,
        expected_sha256: &str,
    ) -> Result<Vec<u8>> {
        let base = self.rpc_url.trim_end_matches("/rpc");
        let norm = expected_sha256.trim().to_ascii_lowercase();
        let resp = self
            .http
            .get(format!("{base}/v1/workspace/blobs/{norm}"))
            .bearer_auth(device_token)
            .send()
            .await?;
        if !resp.status().is_success() {
            bail!("workspace blob download HTTP {}", resp.status());
        }
        let bytes = resp.bytes().await?.to_vec();
        let digest = Sha256::digest(&bytes);
        let mut actual_hex = String::with_capacity(64);
        for b in digest {
            use std::fmt::Write as _;
            let _ = write!(&mut actual_hex, "{b:02x}");
        }
        ensure!(
            actual_hex == norm,
            "downloaded workspace blob SHA-256 mismatch (expected {norm}, got {actual_hex})"
        );
        Ok(bytes)
    }

    /// Polls `/v1/mobile/inbox` for pending Push Approvals and mobile camera/audio capture tickets.
    pub async fn poll_mobile_inbox(&self, device_token: &str) -> Result<Value> {
        let base = self.rpc_url.trim_end_matches("/rpc");
        let resp = self
            .http
            .get(format!("{base}/v1/mobile/inbox"))
            .bearer_auth(device_token)
            .send()
            .await?;
        if !resp.status().is_success() {
            bail!("mobile inbox HTTP {}", resp.status());
        }
        Ok(resp.json().await?)
    }

    /// Responds to `/v1/mobile/respond` with a biometric push approval decision or camera capture receipt.
    pub async fn respond_mobile_inbox(&self, device_token: &str, body: Value) -> Result<Value> {
        let base = self.rpc_url.trim_end_matches("/rpc");
        let resp = self
            .http
            .post(format!("{base}/v1/mobile/respond"))
            .bearer_auth(device_token)
            .json(&body)
            .send()
            .await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let err_txt = resp.text().await.unwrap_or_default();
            bail!("mobile respond HTTP {status}: {err_txt}");
        }
        Ok(resp.json().await?)
    }

    pub async fn call_rpc(&self, method: &str, params: Value) -> Result<Value> {
        let req = JsonRpcRequest::new(json!(1), method, Some(params));
        let resp: JsonRpcResponse = self
            .http
            .post(&self.rpc_url)
            .json(&req)
            .send()
            .await?
            .json()
            .await?;
        if let Some(err) = resp.error {
            bail!("RPC error ({}): {}", err.code, err.message);
        }
        Ok(resp.result.unwrap_or(Value::Null))
    }

    /// Pairs a phone or thin terminal using a scanned one-time invite code.
    pub async fn pair_device(
        &self,
        invite_code: &str,
        display_name: &str,
        role: &str,
        capabilities: &[&str],
    ) -> Result<Value> {
        self.call_rpc(
            "fabric.device.pair",
            json!({
                "invite_code": invite_code,
                "display_name": display_name,
                "role": role,
                "capabilities": capabilities,
            }),
        )
        .await
    }

    /// Hands off an active 3A run to a paired compute node or back to the mobile device.
    pub async fn handoff_run(
        &self,
        run_id: &str,
        target_device_id: &str,
        expected_epoch: u64,
    ) -> Result<Value> {
        self.call_rpc(
            "harness.run.handoff",
            json!({
                "run_id": run_id,
                "target_device_id": target_device_id,
                "expected_epoch": expected_epoch,
            }),
        )
        .await
    }

    /// Submits a mobile Push Approval, clarification answer, or camera/audio capture receipt
    /// to wake up a Lease-Detached `WaitingHuman` run.
    pub async fn submit_hitl_response(
        &self,
        run_id: &str,
        resuming_device_id: &str,
        response: Value,
    ) -> Result<Value> {
        self.call_rpc(
            "harness.run.resume_hitl",
            json!({
                "run_id": run_id,
                "resuming_device_id": resuming_device_id,
                "response": response,
            }),
        )
        .await
    }

    /// Registers an iOS / Android on-device NPU small model (Apple Foundation Models / MLX / Gemini Nano / AICore)
    /// into the Hub's Tier-1 `LocalZeroCost` compute pool without opening any inbound port on the phone.
    pub async fn register_on_device_model(
        &self,
        device_token: &str,
        model_id: &str,
        context_window: u32,
        vision: bool,
    ) -> Result<Value> {
        let base = self.rpc_url.trim_end_matches("/rpc");
        let resp = self
            .http
            .post(format!("{base}/v1/mobile/compute/register"))
            .bearer_auth(device_token)
            .json(&json!({
                "model_id": model_id,
                "context_window": context_window,
                "vision": vision,
            }))
            .send()
            .await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let txt = resp.text().await.unwrap_or_default();
            bail!("mobile compute register HTTP {status}: {txt}");
        }
        Ok(resp.json().await?)
    }

    /// Drains pending pull-mode inference jobs dispatched to this mobile device by the Hub's Tier-1 router.
    pub async fn poll_edge_compute_jobs(&self, device_token: &str) -> Result<Vec<Value>> {
        let base = self.rpc_url.trim_end_matches("/rpc");
        let resp = self
            .http
            .get(format!("{base}/v1/mobile/compute/poll"))
            .bearer_auth(device_token)
            .send()
            .await?;
        if !resp.status().is_success() {
            bail!("mobile compute poll HTTP {}", resp.status());
        }
        let body: Value = resp.json().await?;
        Ok(body
            .get("jobs")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default())
    }

    /// Delivers the on-device NPU model completion back to the waiting Hub gateway request.
    pub async fn submit_edge_compute_reply(
        &self,
        device_token: &str,
        job_id: &str,
        reply_text: &str,
        prompt_tokens: u64,
        completion_tokens: u64,
    ) -> Result<Value> {
        let base = self.rpc_url.trim_end_matches("/rpc");
        let resp = self
            .http
            .post(format!("{base}/v1/mobile/compute/reply"))
            .bearer_auth(device_token)
            .json(&json!({
                "job_id": job_id,
                "content": reply_text,
                "prompt_tokens": prompt_tokens,
                "completion_tokens": completion_tokens,
            }))
            .send()
            .await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let txt = resp.text().await.unwrap_or_default();
            bail!("mobile compute reply HTTP {status}: {txt}");
        }
        Ok(resp.json().await?)
    }
}

fn run_ffi_async<F, Fut, T>(f: F) -> Result<T>
where
    F: FnOnce() -> Fut + Send + 'static,
    Fut: std::future::Future<Output = Result<T>>,
    T: Send + 'static,
{
    if tokio::runtime::Handle::try_current().is_ok() {
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            rt.block_on(f())
        })
        .join()
        .map_err(|_| anyhow::anyhow!("FFI worker thread panicked"))?
    } else {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        rt.block_on(f())
    }
}

fn execute_blocking_ffi_rpc(
    gateway_url: &str,
    method: &str,
    params_json: &str,
) -> Result<String> {
    let params: Value = if params_json.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(params_json).context("invalid params_json")?
    };
    let gw_owned = gateway_url.to_owned();
    let method_owned = method.to_owned();
    let res = run_ffi_async(move || async move {
        let client = MobileByocClient::new(&gw_owned)?;
        client.call_rpc(&method_owned, params).await
    })?;
    Ok(serde_json::to_string(&json!({ "ok": true, "result": res }))?)
}

/// C-ABI entrypoint for iOS (`Swift`), Android (`JNI`), and embedded C/C++ thin terminals.
///
/// Returns a newly allocated UTF-8 JSON C-string (`{"ok":true,"result":...}` or `{"ok":false,"error":...}`)
/// that MUST be freed by calling [`mocon_ffi_free_string`].
///
/// # Safety
/// `gateway_url`, `method`, and `params_json` must be valid null-terminated UTF-8 C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_ffi_rpc_call(
    gateway_url: *const c_char,
    method: *const c_char,
    params_json: *const c_char,
) -> *mut c_char {
    let outcome = std::panic::catch_unwind(|| -> Result<String> {
        anyhow::ensure!(!gateway_url.is_null() && !method.is_null(), "null FFI pointer");
        let gw = unsafe { CStr::from_ptr(gateway_url) }.to_str()?;
        let m = unsafe { CStr::from_ptr(method) }.to_str()?;
        let p = if params_json.is_null() {
            "{}"
        } else {
            unsafe { CStr::from_ptr(params_json) }.to_str()?
        };
        execute_blocking_ffi_rpc(gw, m, p)
    });

    let json_reply = match outcome {
        Ok(Ok(s)) => s,
        Ok(Err(err)) => json!({ "ok": false, "error": err.to_string() }).to_string(),
        Err(_) => json!({ "ok": false, "error": "FFI panic caught" }).to_string(),
    };

    CString::new(json_reply)
        .unwrap_or_else(|_| CString::new("{\"ok\":false}").expect("static cstring"))
        .into_raw()
}

/// C-ABI QR-code pairing entrypoint verifying the Hub's X.509 `sha256:` certificate pin over TLS.
///
/// # Safety
/// `qr_uri`, `display_name`, and `role` must be valid null-terminated UTF-8 C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_ffi_pair_from_qr(
    qr_uri: *const c_char,
    display_name: *const c_char,
    role: *const c_char,
) -> *mut c_char {
    let outcome = std::panic::catch_unwind(|| -> Result<String> {
        ensure!(!qr_uri.is_null(), "null qr_uri FFI pointer");
        let uri_str = unsafe { CStr::from_ptr(qr_uri) }.to_str()?;
        let name_str = if display_name.is_null() {
            "Mobile Companion"
        } else {
            unsafe { CStr::from_ptr(display_name) }.to_str()?
        };
        let role_str = if role.is_null() {
            "mobile-ios"
        } else {
            unsafe { CStr::from_ptr(role) }.to_str()?
        };
        let uri_owned = uri_str.to_owned();
        let name_owned = name_str.to_owned();
        let role_owned = role_str.to_owned();
        let paired = run_ffi_async(move || async move {
            let (_client, paired) = MobileByocClient::pair_from_qr_uri(
                &uri_owned,
                &name_owned,
                &role_owned,
                &["push.approval", "camera.capture"],
            )
            .await?;
            Ok(paired)
        })?;
        Ok(serde_json::to_string(&json!({ "ok": true, "result": paired }))?)
    });

    let json_reply = match outcome {
        Ok(Ok(s)) => s,
        Ok(Err(err)) => json!({ "ok": false, "error": err.to_string() }).to_string(),
        Err(_) => json!({ "ok": false, "error": "FFI panic caught" }).to_string(),
    };
    CString::new(json_reply)
        .unwrap_or_else(|_| CString::new("{\"ok\":false}").expect("static cstring"))
        .into_raw()
}

/// C-ABI Zero-Scan 6-Digit Short-Code Pairing entrypoint for iOS (`Swift`) and Android (`JNI`).
///
/// - When `via_relay == false`, pairs directly against `target_url` (e.g. mDNS-discovered LAN Hub)
///   with cryptographic TLS X.509 leaf certificate channel binding & silent fingerprint pinning.
/// - When `via_relay == true`, pairs across NAT via `target_url` Edge Relay's burn-after-reading
///   RAM rendezvous table using only the 6-digit `short_code`.
///
/// # Safety
/// Pointer arguments must be valid null-terminated UTF-8 C strings (or null for optional parameters).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_ffi_pair_with_short_code(
    target_url: *const c_char,
    short_code: *const c_char,
    display_name: *const c_char,
    role: *const c_char,
    via_relay: bool,
    relay_cert_pin: *const c_char,
) -> *mut c_char {
    let outcome = std::panic::catch_unwind(|| -> Result<String> {
        ensure!(
            !target_url.is_null() && !short_code.is_null(),
            "null target_url or short_code FFI pointer"
        );
        let url_owned = unsafe { CStr::from_ptr(target_url) }.to_str()?.to_owned();
        let code_owned = unsafe { CStr::from_ptr(short_code) }.to_str()?.to_owned();
        let name_owned = if display_name.is_null() {
            "Mobile Companion".to_owned()
        } else {
            unsafe { CStr::from_ptr(display_name) }.to_str()?.to_owned()
        };
        let role_owned = if role.is_null() {
            "mobile-ios".to_owned()
        } else {
            unsafe { CStr::from_ptr(role) }.to_str()?.to_owned()
        };
        let pin_owned = if relay_cert_pin.is_null() {
            None
        } else {
            let s = unsafe { CStr::from_ptr(relay_cert_pin) }.to_str()?.trim();
            (!s.is_empty()).then(|| s.to_owned())
        };

        let secret = run_ffi_async(move || async move {
            let (_client, secret) = if via_relay {
                MobileByocClient::pair_via_relay_short_code(
                    &url_owned,
                    pin_owned.as_deref(),
                    &code_owned,
                    &name_owned,
                    &role_owned,
                    &["push.approval", "camera.capture"],
                )
                .await?
            } else {
                MobileByocClient::pair_with_short_code(
                    &url_owned,
                    &code_owned,
                    &name_owned,
                    &role_owned,
                    &["push.approval", "camera.capture"],
                )
                .await?
            };
            Ok(secret)
        })?;
        Ok(serde_json::to_string(&json!({ "ok": true, "result": secret }))?)
    });

    let json_reply = match outcome {
        Ok(Ok(s)) => s,
        Ok(Err(err)) => json!({ "ok": false, "error": err.to_string() }).to_string(),
        Err(_) => json!({ "ok": false, "error": "FFI panic caught" }).to_string(),
    };
    CString::new(json_reply)
        .unwrap_or_else(|_| CString::new("{\"ok\":false}").expect("static cstring"))
        .into_raw()
}

/// C-ABI helper registering a mobile device's on-device NPU model into the Hub's Tier-1 `$0` pool.
///
/// # Safety
/// Pointer arguments must be valid null-terminated UTF-8 C strings (`cert_pin` may be null for plain HTTP/trusted CA).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_ffi_register_on_device_model(
    gateway_url: *const c_char,
    cert_pin: *const c_char,
    device_token: *const c_char,
    model_id: *const c_char,
    context_window: u32,
    vision: bool,
) -> *mut c_char {
    let outcome = std::panic::catch_unwind(|| -> Result<String> {
        ensure!(
            !gateway_url.is_null() && !device_token.is_null() && !model_id.is_null(),
            "null pointer passed to mocon_ffi_register_on_device_model"
        );
        let gw = unsafe { CStr::from_ptr(gateway_url) }.to_str()?.to_owned();
        let tok = unsafe { CStr::from_ptr(device_token) }.to_str()?.to_owned();
        let mdl = unsafe { CStr::from_ptr(model_id) }.to_str()?.to_owned();
        let pin = if cert_pin.is_null() {
            None
        } else {
            let s = unsafe { CStr::from_ptr(cert_pin) }.to_str()?.trim();
            (!s.is_empty()).then(|| s.to_owned())
        };
        let res = run_ffi_async(move || async move {
            let client = match pin.as_deref() {
                Some(fp) => MobileByocClient::new_pinned(&gw, fp)?,
                None => MobileByocClient::new(&gw)?,
            };
            client
                .register_on_device_model(&tok, &mdl, context_window, vision)
                .await
        })?;
        Ok(serde_json::to_string(&json!({ "ok": true, "result": res }))?)
    });
    let json_reply = match outcome {
        Ok(Ok(s)) => s,
        Ok(Err(err)) => json!({ "ok": false, "error": err.to_string() }).to_string(),
        Err(_) => json!({ "ok": false, "error": "FFI panic caught" }).to_string(),
    };
    CString::new(json_reply)
        .unwrap_or_else(|_| CString::new("{\"ok\":false}").expect("static cstring"))
        .into_raw()
}

/// Frees a C-string previously returned by [`mocon_ffi_rpc_call`], [`mocon_ffi_pair_from_qr`], or [`mocon_ffi_pair_with_short_code`].
///
/// # Safety
/// `ptr` must be either null or a pointer returned by [`mocon_ffi_rpc_call`] that has not yet been freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_ffi_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        unsafe {
            let _ = CString::from_raw(ptr);
        }
    }
}
