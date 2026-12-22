//! OpenZiti-Inspired Pure-Rust "Dark Hub" Outbound-Only Reverse WS/WSS Multiplexed Tunnel.
//!
//! Enables a Home NAS / Homelab BYOC Hub to operate with **zero inbound listening ports** exposed
//! to the Internet or LAN router (no port forwarding, no public IP, no UPnP, no external `cloudflared`
//! binary dependency):
//! 1. The Dark Hub initiates a single outbound `ws://` or `wss://` connection (supporting native root CAs
//!    or cryptographic X.509 `sha256:<64-hex>` certificate pinning) to a Mocon Edge Relay (`mocon-daemon`).
//! 2. Authenticates via time-bounded `HMAC-SHA256` challenge-response without transmitting `tunnel_secret`
//!    in cleartext.
//! 3. Multiplexes concurrent requests over the persistent outbound WebSocket, including **Zero-Plaintext
//!    `ChaCha20-Poly1305` E2EE envelopes** (`E2eeRequest` / `E2eeResponse`) where the Cloud Edge Relay
//!    never holds the `cluster_e2ee_key_b64` workspace key.

use crate::{
    EncryptedRelayEnvelope, ShortCodePairRequest, ShortCodePairSealedResponse,
    open_e2ee_relay_envelope, random_token, seal_e2ee_relay_envelope, sha256_hex,
};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use futures_util::{SinkExt, StreamExt};
use mocon_protocol::{JsonRpcRequest, JsonRpcResponse};
use rustls::{
    ClientConfig, DigitallySignedStruct, Error as RustlsError, RootCertStore, SignatureScheme,
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    crypto::{ring as rustls_ring, verify_tls12_signature, verify_tls13_signature},
};
use rustls_pki_types::{CertificateDer, ServerName, UnixTime};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    future::Future,
    io,
    pin::Pin,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    task::{Context as TaskContext, Poll},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use subtle::ConstantTimeEq;
use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    net::TcpStream,
    sync::{mpsc, oneshot, watch},
};
use tokio_rustls::{TlsConnector, client::TlsStream};
use tokio_tungstenite::{WebSocketStream, tungstenite::Message};
use url::Url;

/// Wire frames multiplexed across a Dark Hub outbound WebSocket tunnel.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "frame", rename_all = "snake_case")]
pub enum DarkTunnelFrame {
    Register {
        cluster_id: String,
        hub_cert_fingerprint: String,
        ts_epoch_secs: u64,
        nonce: String,
        auth_hmac_hex: String,
    },
    Registered {
        cluster_id: String,
        public_ingress_url: String,
    },
    Error {
        message: String,
    },
    RpcRequest {
        request_id: String,
        rpc: JsonRpcRequest,
    },
    RpcResponse {
        request_id: String,
        rpc: JsonRpcResponse,
    },
    E2eeRequest {
        request_id: String,
        envelope: EncryptedRelayEnvelope,
    },
    E2eeResponse {
        request_id: String,
        envelope: EncryptedRelayEnvelope,
    },
    E2eeError {
        request_id: String,
        message: String,
    },
    RegisterRendezvous {
        rendezvous_tag: String,
        expires_at_epoch_secs: u64,
    },
    Ping {
        ts_epoch_secs: u64,
    },
    Pong {
        ts_epoch_secs: u64,
    },
}

/// Summary of an active Dark Hub reverse tunnel registered on an Edge Relay daemon.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectedDarkClusterInfo {
    pub cluster_id: String,
    pub hub_cert_fingerprint: String,
    pub public_ingress_url: String,
    pub connected_at_epoch_secs: u64,
    pub forwarded_requests: u64,
}

type PendingRpcMap = Arc<Mutex<BTreeMap<String, oneshot::Sender<JsonRpcResponse>>>>;
type PendingE2eeMap =
    Arc<Mutex<BTreeMap<String, oneshot::Sender<std::result::Result<EncryptedRelayEnvelope, String>>>>>;

#[derive(Clone)]
struct ActiveDarkTunnelSession {
    session_id: u64,
    cluster_id: String,
    hub_cert_fingerprint: String,
    public_ingress_url: String,
    connected_at_epoch_secs: u64,
    tx: mpsc::UnboundedSender<DarkTunnelFrame>,
    pending_rpc: PendingRpcMap,
    pending_e2ee: PendingE2eeMap,
    forwarded_requests: Arc<AtomicU64>,
}

#[derive(Clone, Debug)]
struct EphemeralRendezvousSlot {
    cluster_id: String,
    expires_at_epoch_secs: u64,
    failed_attempts: u8,
}

/// Blind-multiplexing Edge Relay registry accepting outbound Dark Hub WS/WSS connections.
#[derive(Clone, Default)]
pub struct DarkRelayEdgeHub {
    authorized_clusters: Arc<Mutex<BTreeMap<String, String>>>,
    active_sessions: Arc<Mutex<BTreeMap<String, ActiveDarkTunnelSession>>>,
    /// Pure in-memory (RAM-only, burn-after-reading) 6-digit blinded rendezvous routing table.
    rendezvous_slots: Arc<Mutex<BTreeMap<String, EphemeralRendezvousSlot>>>,
    next_session_id: Arc<AtomicU64>,
}

impl DarkRelayEdgeHub {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers or rotates the shared tunnel secret authorizing `cluster_id` to attach an outbound Dark Hub tunnel.
    pub fn authorize_cluster(&self, cluster_id: &str, tunnel_secret: &str) -> Result<()> {
        ensure!(!cluster_id.trim().is_empty(), "cluster_id cannot be empty");
        ensure!(
            tunnel_secret.trim().len() >= 8,
            "dark tunnel secret must be at least 8 characters"
        );
        let mut guard = self
            .authorized_clusters
            .lock()
            .expect("authorized_clusters lock");
        guard.insert(cluster_id.trim().to_owned(), tunnel_secret.trim().to_owned());
        Ok(())
    }

    /// Immediately revokes a retired `cluster_id` / `endpoint_id_base58` and drops any active reverse tunnel session.
    pub fn revoke_cluster(&self, cluster_id: &str) {
        let key = cluster_id.trim();
        self.authorized_clusters
            .lock()
            .expect("authorized_clusters lock")
            .remove(key);
        self.active_sessions
            .lock()
            .expect("active_sessions lock")
            .remove(key);
    }

    /// Returns whether `cluster_id` / `endpoint_id_base58` currently has an active outbound tunnel attached.
    pub fn is_cluster_online(&self, cluster_id: &str) -> bool {
        self.active_sessions
            .lock()
            .expect("active_sessions lock")
            .contains_key(cluster_id.trim())
    }

    /// Verifies a cluster bearer secret in constant time (used for direct authenticated RPC forwarding).
    pub fn verify_cluster_bearer(&self, cluster_id: &str, provided_secret: &str) -> bool {
        let expected = {
            let guard = self
                .authorized_clusters
                .lock()
                .expect("authorized_clusters lock");
            guard.get(cluster_id.trim()).cloned()
        };
        let Some(expected_secret) = expected else {
            return false;
        };
        let expected_hash = sha256_hex(expected_secret.as_bytes());
        let candidate_hash = sha256_hex(provided_secret.trim().as_bytes());
        bool::from(expected_hash.as_bytes().ct_eq(candidate_hash.as_bytes()))
    }

    pub fn list_active_tunnels(&self) -> Vec<ConnectedDarkClusterInfo> {
        let guard = self.active_sessions.lock().expect("active_sessions lock");
        guard
            .values()
            .map(|s| ConnectedDarkClusterInfo {
                cluster_id: s.cluster_id.clone(),
                hub_cert_fingerprint: s.hub_cert_fingerprint.clone(),
                public_ingress_url: s.public_ingress_url.clone(),
                connected_at_epoch_secs: s.connected_at_epoch_secs,
                forwarded_requests: s.forwarded_requests.load(Ordering::Relaxed),
            })
            .collect()
    }

    /// Authenticates an incoming WebSocket stream via `HMAC-SHA256` challenge framing and runs
    /// the bidirectional request/response multiplexer until the Dark Hub disconnects.
    pub async fn accept_stream<S>(&self, mut ws: WebSocketStream<S>, edge_base_url: String) -> Result<()>
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        let first_msg = tokio::time::timeout(Duration::from_secs(10), ws.next())
            .await
            .context("timed out waiting for Dark Hub Register frame")?
            .context("WebSocket closed before Register frame")?
            .context("WebSocket read error during Register handshake")?;

        let reg_frame: DarkTunnelFrame = match first_msg {
            Message::Text(txt) => {
                serde_json::from_str(txt.as_str()).context("invalid DarkTunnelFrame JSON")?
            }
            Message::Binary(bin) => {
                serde_json::from_slice(&bin).context("invalid binary DarkTunnelFrame JSON")?
            }
            other => bail!("unexpected initial WebSocket message: {other:?}"),
        };

        let (cluster_id, hub_cert_fingerprint, ts_epoch_secs, nonce, auth_hmac_hex) = match reg_frame
        {
            DarkTunnelFrame::Register {
                cluster_id,
                hub_cert_fingerprint,
                ts_epoch_secs,
                nonce,
                auth_hmac_hex,
            } => (
                cluster_id,
                hub_cert_fingerprint,
                ts_epoch_secs,
                nonce,
                auth_hmac_hex,
            ),
            _ => {
                let _ = send_ws_frame(
                    &mut ws,
                    &DarkTunnelFrame::Error {
                        message: "expected initial Register frame".to_owned(),
                    },
                )
                .await;
                bail!("expected initial Register frame");
            }
        };

        let now = unix_epoch_secs();
        if now.abs_diff(ts_epoch_secs) > 300 {
            let _ = send_ws_frame(
                &mut ws,
                &DarkTunnelFrame::Error {
                    message: "Register timestamp outside 300s replay window".to_owned(),
                },
            )
            .await;
            bail!("Register timestamp outside 300s replay window");
        }

        let secret_opt = {
            let guard = self
                .authorized_clusters
                .lock()
                .expect("authorized_clusters lock");
            guard.get(cluster_id.trim()).cloned()
        };
        let Some(secret) = secret_opt else {
            let _ = send_ws_frame(
                &mut ws,
                &DarkTunnelFrame::Error {
                    message: format!("cluster '{}' is not authorized on this Edge Relay", cluster_id),
                },
            )
            .await;
            bail!("unauthorized cluster '{}'", cluster_id);
        };

        let expected_hmac = compute_register_hmac_hex(
            &secret,
            &cluster_id,
            &hub_cert_fingerprint,
            ts_epoch_secs,
            &nonce,
        );
        let hmac_ok: bool = expected_hmac
            .as_bytes()
            .ct_eq(auth_hmac_hex.trim().as_bytes())
            .into();
        if !hmac_ok {
            let _ = send_ws_frame(
                &mut ws,
                &DarkTunnelFrame::Error {
                    message: "Dark Hub HMAC-SHA256 authentication failed".to_owned(),
                },
            )
            .await;
            bail!("Dark Hub HMAC-SHA256 authentication failed for '{}'", cluster_id);
        }

        let public_ingress_url = if crate::is_canonical_endpoint_id_base58(&cluster_id) {
            format!("{}/{}", edge_base_url.trim_end_matches('/'), cluster_id)
        } else {
            format!(
                "{}/v1/dark-tunnel/cluster/{}",
                edge_base_url.trim_end_matches('/'),
                cluster_id
            )
        };
        send_ws_frame(
            &mut ws,
            &DarkTunnelFrame::Registered {
                cluster_id: cluster_id.clone(),
                public_ingress_url: public_ingress_url.clone(),
            },
        )
        .await?;

        let (tx, mut rx) = mpsc::unbounded_channel::<DarkTunnelFrame>();
        let pending_rpc: PendingRpcMap = Arc::new(Mutex::new(BTreeMap::new()));
        let pending_e2ee: PendingE2eeMap = Arc::new(Mutex::new(BTreeMap::new()));
        let session_id = self.next_session_id.fetch_add(1, Ordering::Relaxed) + 1;

        let session = ActiveDarkTunnelSession {
            session_id,
            cluster_id: cluster_id.clone(),
            hub_cert_fingerprint,
            public_ingress_url,
            connected_at_epoch_secs: now,
            tx: tx.clone(),
            pending_rpc: pending_rpc.clone(),
            pending_e2ee: pending_e2ee.clone(),
            forwarded_requests: Arc::new(AtomicU64::new(0)),
        };

        {
            let mut guard = self.active_sessions.lock().expect("active_sessions lock");
            guard.insert(cluster_id.clone(), session);
        }

        let (mut ws_sink, mut ws_stream) = ws.split();
        let writer_task = tokio::spawn(async move {
            while let Some(frame) = rx.recv().await {
                let Ok(txt) = serde_json::to_string(&frame) else {
                    continue;
                };
                if ws_sink.send(Message::Text(txt.into())).await.is_err() {
                    break;
                }
            }
            let _ = ws_sink.close().await;
        });

        while let Some(msg_res) = ws_stream.next().await {
            let Ok(msg) = msg_res else {
                break;
            };
            let frame_opt: Option<DarkTunnelFrame> = match msg {
                Message::Text(txt) => serde_json::from_str(txt.as_str()).ok(),
                Message::Binary(bin) => serde_json::from_slice(&bin).ok(),
                Message::Close(_) => break,
                _ => None,
            };
            let Some(frame) = frame_opt else {
                continue;
            };
            match frame {
                DarkTunnelFrame::RpcResponse { request_id, rpc } => {
                    let waiter = pending_rpc
                        .lock()
                        .expect("pending_rpc lock")
                        .remove(&request_id);
                    if let Some(sender) = waiter {
                        let _ = sender.send(rpc);
                    }
                }
                DarkTunnelFrame::E2eeResponse {
                    request_id,
                    envelope,
                } => {
                    let waiter = pending_e2ee
                        .lock()
                        .expect("pending_e2ee lock")
                        .remove(&request_id);
                    if let Some(sender) = waiter {
                        let _ = sender.send(Ok(envelope));
                    }
                }
                DarkTunnelFrame::E2eeError {
                    request_id,
                    message,
                } => {
                    let waiter = pending_e2ee
                        .lock()
                        .expect("pending_e2ee lock")
                        .remove(&request_id);
                    if let Some(sender) = waiter {
                        let _ = sender.send(Err(message));
                    }
                }
                DarkTunnelFrame::RegisterRendezvous {
                    rendezvous_tag,
                    expires_at_epoch_secs,
                } => {
                    self.register_ephemeral_rendezvous(
                        &rendezvous_tag,
                        &cluster_id,
                        expires_at_epoch_secs,
                    );
                }
                DarkTunnelFrame::Ping { ts_epoch_secs } => {
                    let _ = tx.send(DarkTunnelFrame::Pong { ts_epoch_secs });
                }
                _ => {}
            }
        }

        writer_task.abort();
        {
            let mut guard = self.active_sessions.lock().expect("active_sessions lock");
            if guard
                .get(&cluster_id)
                .is_some_and(|cur| cur.session_id == session_id)
            {
                guard.remove(&cluster_id);
            }
        }
        pending_rpc.lock().expect("pending_rpc lock").clear();
        pending_e2ee.lock().expect("pending_e2ee lock").clear();
        Ok(())
    }

    /// Multiplexes an authenticated JSON-RPC call down `cluster_id`'s active outbound Dark Hub tunnel.
    pub async fn forward_rpc(
        &self,
        cluster_id: &str,
        rpc: JsonRpcRequest,
        timeout: Duration,
    ) -> Result<JsonRpcResponse> {
        let session = {
            let guard = self.active_sessions.lock().expect("active_sessions lock");
            guard
                .get(cluster_id.trim())
                .cloned()
                .with_context(|| format!("Dark Hub cluster '{}' has no active outbound tunnel", cluster_id))?
        };

        let request_id = random_token("drpc", 12)?;
        let (tx_wait, rx_wait) = oneshot::channel();
        {
            session
                .pending_rpc
                .lock()
                .expect("pending_rpc lock")
                .insert(request_id.clone(), tx_wait);
        }

        if session
            .tx
            .send(DarkTunnelFrame::RpcRequest {
                request_id: request_id.clone(),
                rpc,
            })
            .is_err()
        {
            session
                .pending_rpc
                .lock()
                .expect("pending_rpc lock")
                .remove(&request_id);
            bail!("Dark Hub tunnel for '{}' closed while dispatching RPC", cluster_id);
        }
        session.forwarded_requests.fetch_add(1, Ordering::Relaxed);

        match tokio::time::timeout(timeout, rx_wait).await {
            Ok(Ok(resp)) => Ok(resp),
            Ok(Err(_)) => bail!("Dark Hub tunnel disconnected before responding"),
            Err(_) => {
                session
                    .pending_rpc
                    .lock()
                    .expect("pending_rpc lock")
                    .remove(&request_id);
                bail!("timed out waiting for Dark Hub RPC response");
            }
        }
    }

    /// Blindly multiplexes a `ChaCha20-Poly1305` [`EncryptedRelayEnvelope`] down `cluster_id`'s
    /// outbound Dark Hub tunnel without possessing or inspecting any plaintext or E2EE keys.
    pub async fn forward_e2ee(
        &self,
        cluster_id: &str,
        mut envelope: EncryptedRelayEnvelope,
        timeout: Duration,
    ) -> Result<EncryptedRelayEnvelope> {
        validate_ciphertext_framing(&envelope)?;
        if envelope.envelope_id.trim().is_empty() {
            envelope.envelope_id = random_token("denv", 12)?;
        }

        let session = {
            let guard = self.active_sessions.lock().expect("active_sessions lock");
            guard
                .get(cluster_id.trim())
                .cloned()
                .with_context(|| format!("Dark Hub cluster '{}' has no active outbound tunnel", cluster_id))?
        };

        let request_id = random_token("de2e", 12)?;
        let (tx_wait, rx_wait) = oneshot::channel();
        {
            session
                .pending_e2ee
                .lock()
                .expect("pending_e2ee lock")
                .insert(request_id.clone(), tx_wait);
        }

        if session
            .tx
            .send(DarkTunnelFrame::E2eeRequest {
                request_id: request_id.clone(),
                envelope,
            })
            .is_err()
        {
            session
                .pending_e2ee
                .lock()
                .expect("pending_e2ee lock")
                .remove(&request_id);
            bail!(
                "Dark Hub tunnel for '{}' closed while dispatching E2EE envelope",
                cluster_id
            );
        }
        session.forwarded_requests.fetch_add(1, Ordering::Relaxed);

        match tokio::time::timeout(timeout, rx_wait).await {
            Ok(Ok(Ok(resp_env))) => {
                validate_ciphertext_framing(&resp_env)?;
                Ok(resp_env)
            }
            Ok(Ok(Err(hub_err))) => bail!("Dark Hub E2EE rejection: {hub_err}"),
            Ok(Err(_)) => bail!("Dark Hub tunnel disconnected before E2EE response"),
            Err(_) => {
                session
                    .pending_e2ee
                    .lock()
                    .expect("pending_e2ee lock")
                    .remove(&request_id);
                bail!("timed out waiting for Dark Hub E2EE response");
            }
        }
    }

    /// Registers a 5-minute RAM-only (never persisted to disk!) blinded 6-digit rendezvous tag.
    pub fn register_ephemeral_rendezvous(
        &self,
        rendezvous_tag: &str,
        cluster_id: &str,
        expires_at_epoch_secs: u64,
    ) {
        let trimmed = rendezvous_tag.trim();
        if trimmed.len() != 64 || cluster_id.trim().is_empty() {
            return;
        }
        let now = unix_epoch_secs();
        let capped_exp = expires_at_epoch_secs.min(now.saturating_add(600));
        let mut guard = self.rendezvous_slots.lock().expect("rendezvous_slots lock");
        guard.retain(|_, slot| now <= slot.expires_at_epoch_secs && slot.failed_attempts < 3);
        if guard.len() >= 1024
            && let Some(first_key) = guard.keys().next().cloned()
        {
            guard.remove(&first_key);
        }
        guard.insert(
            trimmed.to_owned(),
            EphemeralRendezvousSlot {
                cluster_id: cluster_id.trim().to_owned(),
                expires_at_epoch_secs: capped_exp,
                failed_attempts: 0,
            },
        );
    }

    pub fn active_rendezvous_count(&self) -> usize {
        let now = unix_epoch_secs();
        let mut guard = self.rendezvous_slots.lock().expect("rendezvous_slots lock");
        guard.retain(|_, slot| now <= slot.expires_at_epoch_secs && slot.failed_attempts < 3);
        guard.len()
    }

    /// Blindly routes a 6-digit X25519 + SAS [`ShortCodePairRequest`] to the matching Dark Hub
    /// using the RAM-only `rendezvous_tag`, burning the RAM entry immediately upon success or 3 failures!
    pub async fn forward_rendezvous_pair(
        &self,
        req: ShortCodePairRequest,
        timeout: Duration,
    ) -> Result<ShortCodePairSealedResponse> {
        let now = unix_epoch_secs();
        let tag = req.rendezvous_tag.trim().to_owned();
        let cluster_id = {
            let mut guard = self.rendezvous_slots.lock().expect("rendezvous_slots lock");
            guard.retain(|_, slot| now <= slot.expires_at_epoch_secs && slot.failed_attempts < 3);
            guard
                .get(&tag)
                .map(|slot| slot.cluster_id.clone())
                .context(
                    "6-digit short code not found on Edge Relay (expired, unknown, or burned)",
                )?
        };

        let rpc = JsonRpcRequest::new(
            serde_json::json!("rv-pair"),
            "fabric.pair.complete_short_code",
            Some(serde_json::to_value(&req)?),
        );
        let rpc_resp = self.forward_rpc(&cluster_id, rpc, timeout).await?;

        if let Some(err) = rpc_resp.error {
            let mut guard = self.rendezvous_slots.lock().expect("rendezvous_slots lock");
            if let Some(slot) = guard.get_mut(&tag) {
                slot.failed_attempts = slot.failed_attempts.saturating_add(1);
                if slot.failed_attempts >= 3 {
                    guard.remove(&tag);
                }
            }
            bail!("Dark Hub rejected 6-digit pairing: {}", err.message);
        }

        // Burn-after-reading: purge RAM slot immediately!
        self.rendezvous_slots
            .lock()
            .expect("rendezvous_slots lock")
            .remove(&tag);

        let val = rpc_resp
            .result
            .context("missing sealed pairing response from Dark Hub")?;
        let sealed: ShortCodePairSealedResponse = serde_json::from_value(val)
            .context("invalid ShortCodePairSealedResponse from Dark Hub")?;
        Ok(sealed)
    }
}

/// Outbound connection configuration for a Home NAS / Homelab Dark Hub (0 inbound ports required).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DarkHubOutboundConfig {
    /// Edge Relay URL (`wss://relay.example.com`, `https://relay.example.com`, or `ws://...`).
    pub relay_url: String,
    pub cluster_id: String,
    pub tunnel_secret: String,
    pub hub_cert_fingerprint: String,
    /// Workspace 256-bit base64url E2EE key kept strictly on user-owned devices (never sent to Edge Relay).
    pub cluster_e2ee_key_b64: Option<String>,
    /// Optional X.509 `sha256:<64-hex>` leaf certificate pin for self-hosted TLS Edge Relays.
    pub relay_cert_sha256_pin: Option<String>,
}

/// Live telemetry snapshot of a Dark Hub's outbound reverse tunnel.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DarkHubOutboundStatus {
    pub connected: bool,
    pub relay_ws_url: Option<String>,
    pub cluster_id: Option<String>,
    pub public_ingress_url: Option<String>,
    pub e2ee_enabled: bool,
    pub tls_cert_pinned: bool,
    pub serviced_requests: u64,
    pub last_error: Option<String>,
}

/// Active outbound Dark Hub reverse tunnel handle held by a Home NAS / Homelab `DaemonService`.
pub struct DarkHubOutboundHandle {
    connected: Arc<AtomicBool>,
    serviced_requests: Arc<AtomicU64>,
    last_error: Arc<Mutex<Option<String>>>,
    relay_ws_url: String,
    cluster_id: String,
    public_ingress_url: String,
    e2ee_enabled: bool,
    tls_cert_pinned: bool,
    control_tx: mpsc::UnboundedSender<DarkTunnelFrame>,
    shutdown_tx: watch::Sender<bool>,
}

impl DarkHubOutboundHandle {
    /// Pushes a blinded 6-digit `rendezvous_tag` to the Edge Relay's 5-minute RAM routing table
    /// so remote phones/laptops can pair across NAT by typing only the 6-digit code!
    pub fn register_rendezvous(&self, rendezvous_tag: &str, expires_at_epoch_secs: u64) -> bool {
        if !self.connected.load(Ordering::Relaxed) {
            return false;
        }
        self.control_tx
            .send(DarkTunnelFrame::RegisterRendezvous {
                rendezvous_tag: rendezvous_tag.to_owned(),
                expires_at_epoch_secs,
            })
            .is_ok()
    }

    pub fn status(&self) -> DarkHubOutboundStatus {
        DarkHubOutboundStatus {
            connected: self.connected.load(Ordering::Relaxed),
            relay_ws_url: Some(self.relay_ws_url.clone()),
            cluster_id: Some(self.cluster_id.clone()),
            public_ingress_url: Some(self.public_ingress_url.clone()),
            e2ee_enabled: self.e2ee_enabled,
            tls_cert_pinned: self.tls_cert_pinned,
            serviced_requests: self.serviced_requests.load(Ordering::Relaxed),
            last_error: self.last_error.lock().expect("last_error lock").clone(),
        }
    }

    pub fn shutdown(&self) {
        self.connected.store(false, Ordering::Relaxed);
        let _ = self.shutdown_tx.send(true);
    }
}

impl Drop for DarkHubOutboundHandle {
    fn drop(&mut self) {
        let _ = self.shutdown_tx.send(true);
    }
}

/// Establishes an outbound-only `ws://` or `wss://` reverse tunnel from a Dark Hub to an Edge Relay,
/// completes `HMAC-SHA256` registration synchronously, and spawns the concurrent E2EE/RPC multiplexer.
pub async fn connect_dark_hub_outbound<F, Fut>(
    cfg: DarkHubOutboundConfig,
    rpc_handler: F,
) -> Result<DarkHubOutboundHandle>
where
    F: Fn(JsonRpcRequest) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = JsonRpcResponse> + Send + 'static,
{
    ensure!(!cfg.cluster_id.trim().is_empty(), "cluster_id cannot be empty");
    ensure!(
        cfg.tunnel_secret.trim().len() >= 8,
        "tunnel_secret must be at least 8 characters"
    );

    let ws_url = normalize_dark_tunnel_ws_url(&cfg.relay_url)?;
    let parsed = Url::parse(&ws_url).context("invalid normalized WebSocket URL")?;
    let host = parsed
        .host_str()
        .context("relay_url missing hostname")?
        .to_owned();
    let is_tls = parsed.scheme() == "wss";
    let port = parsed.port_or_known_default().unwrap_or(if is_tls { 443 } else { 80 });

    let tcp = TcpStream::connect((host.as_str(), port))
        .await
        .with_context(|| format!("failed to connect outbound TCP to {host}:{port}"))?;
    let _ = tcp.set_nodelay(true);

    let tls_cert_pinned = cfg
        .relay_cert_sha256_pin
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty());

    let transport = if is_tls {
        let tls_cfg = build_outbound_tls_config(cfg.relay_cert_sha256_pin.as_deref())?;
        let connector = TlsConnector::from(Arc::new(tls_cfg));
        let server_name = ServerName::try_from(host.clone())
            .map_err(|_| anyhow::anyhow!("invalid TLS SNI server name '{host}'"))?;
        let tls_stream = connector
            .connect(server_name, tcp)
            .await
            .context("Dark Hub outbound WSS TLS handshake failed")?;
        DarkClientIo::Tls(Box::new(tls_stream))
    } else {
        DarkClientIo::Plain(tcp)
    };

    let (mut ws, _resp) = tokio_tungstenite::client_async(ws_url.as_str(), transport)
        .await
        .context("Dark Hub outbound WebSocket upgrade failed")?;

    let ts_epoch_secs = unix_epoch_secs();
    let nonce = random_token("dn", 12)?;
    let auth_hmac_hex = compute_register_hmac_hex(
        cfg.tunnel_secret.trim(),
        cfg.cluster_id.trim(),
        &cfg.hub_cert_fingerprint,
        ts_epoch_secs,
        &nonce,
    );

    send_ws_frame(
        &mut ws,
        &DarkTunnelFrame::Register {
            cluster_id: cfg.cluster_id.trim().to_owned(),
            hub_cert_fingerprint: cfg.hub_cert_fingerprint.clone(),
            ts_epoch_secs,
            nonce,
            auth_hmac_hex,
        },
    )
    .await?;

    let reply_msg = tokio::time::timeout(Duration::from_secs(10), ws.next())
        .await
        .context("timed out waiting for Edge Relay Registered acknowledgement")?
        .context("Edge Relay closed WebSocket during registration")?
        .context("WebSocket error awaiting Edge Relay registration")?;

    let reply_frame: DarkTunnelFrame = match reply_msg {
        Message::Text(txt) => {
            serde_json::from_str(txt.as_str()).context("invalid reply frame from Edge Relay")?
        }
        Message::Binary(bin) => {
            serde_json::from_slice(&bin).context("invalid binary reply frame from Edge Relay")?
        }
        other => bail!("unexpected WebSocket frame during registration: {other:?}"),
    };

    let public_ingress_url = match reply_frame {
        DarkTunnelFrame::Registered {
            public_ingress_url, ..
        } => public_ingress_url,
        DarkTunnelFrame::Error { message } => {
            bail!("Edge Relay rejected Dark Hub registration: {message}");
        }
        other => bail!("unexpected DarkTunnelFrame during registration: {other:?}"),
    };

    let connected = Arc::new(AtomicBool::new(true));
    let serviced_requests = Arc::new(AtomicU64::new(0));
    let last_error: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let (shutdown_tx, mut shutdown_rx) = watch::channel(false);
    let e2ee_key = cfg
        .cluster_e2ee_key_b64
        .as_ref()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
    let e2ee_enabled = e2ee_key.is_some();

    let handler = Arc::new(rpc_handler);
    let connected_bg = connected.clone();
    let serviced_bg = serviced_requests.clone();
    let err_bg = last_error.clone();
    let cluster_id_owned = cfg.cluster_id.trim().to_owned();
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<DarkTunnelFrame>();
    let control_tx = out_tx.clone();

    tokio::spawn(async move {
        let (mut ws_sink, mut ws_stream) = ws.split();

        let writer = tokio::spawn(async move {
            while let Some(frame) = out_rx.recv().await {
                let Ok(txt) = serde_json::to_string(&frame) else {
                    continue;
                };
                if ws_sink.send(Message::Text(txt.into())).await.is_err() {
                    break;
                }
            }
            let _ = ws_sink.close().await;
        });

        let mut keepalive = tokio::time::interval(Duration::from_secs(25));
        keepalive.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

        loop {
            tokio::select! {
                changed = shutdown_rx.changed() => {
                    if changed.is_err() || *shutdown_rx.borrow() {
                        break;
                    }
                }
                _ = keepalive.tick() => {
                    let _ = out_tx.send(DarkTunnelFrame::Ping {
                        ts_epoch_secs: unix_epoch_secs(),
                    });
                }
                maybe_msg = ws_stream.next() => {
                    let Some(msg_res) = maybe_msg else {
                        break;
                    };
                    let msg = match msg_res {
                        Ok(m) => m,
                        Err(e) => {
                            *err_bg.lock().expect("last_error lock") = Some(e.to_string());
                            break;
                        }
                    };
                    let frame_opt: Option<DarkTunnelFrame> = match msg {
                        Message::Text(txt) => serde_json::from_str(txt.as_str()).ok(),
                        Message::Binary(bin) => serde_json::from_slice(&bin).ok(),
                        Message::Close(_) => break,
                        _ => None,
                    };
                    let Some(frame) = frame_opt else {
                        continue;
                    };

                    match frame {
                        DarkTunnelFrame::RpcRequest { request_id, rpc } => {
                            let h = handler.clone();
                            let tx_reply = out_tx.clone();
                            let counter = serviced_bg.clone();
                            tokio::spawn(async move {
                                let resp = h(rpc).await;
                                counter.fetch_add(1, Ordering::Relaxed);
                                let _ = tx_reply.send(DarkTunnelFrame::RpcResponse {
                                    request_id,
                                    rpc: resp,
                                });
                            });
                        }
                        DarkTunnelFrame::E2eeRequest { request_id, envelope } => {
                            let h = handler.clone();
                            let tx_reply = out_tx.clone();
                            let counter = serviced_bg.clone();
                            let key_opt = e2ee_key.clone();
                            let hub_sender_id = format!("dark-hub-{}", cluster_id_owned);
                            tokio::spawn(async move {
                                let Some(key) = key_opt else {
                                    let _ = tx_reply.send(DarkTunnelFrame::E2eeError {
                                        request_id,
                                        message: "Dark Hub has no cluster_e2ee_key_b64 configured".to_owned(),
                                    });
                                    return;
                                };
                                let plain_bytes = match open_e2ee_relay_envelope(&key, &envelope) {
                                    Ok(b) => b,
                                    Err(e) => {
                                        let _ = tx_reply.send(DarkTunnelFrame::E2eeError {
                                            request_id,
                                            message: e.to_string(),
                                        });
                                        return;
                                    }
                                };
                                let rpc_req: JsonRpcRequest = match serde_json::from_slice(&plain_bytes) {
                                    Ok(r) => r,
                                    Err(e) => {
                                        let _ = tx_reply.send(DarkTunnelFrame::E2eeError {
                                            request_id,
                                            message: format!("decrypted E2EE payload is not valid JSON-RPC: {e}"),
                                        });
                                        return;
                                    }
                                };
                                let rpc_resp = h(rpc_req).await;
                                let resp_bytes = match serde_json::to_vec(&rpc_resp) {
                                    Ok(v) => v,
                                    Err(e) => {
                                        let _ = tx_reply.send(DarkTunnelFrame::E2eeError {
                                            request_id,
                                            message: e.to_string(),
                                        });
                                        return;
                                    }
                                };
                                let reply_sender = if envelope.target_device_id.trim().is_empty() {
                                    hub_sender_id.as_str()
                                } else {
                                    envelope.target_device_id.as_str()
                                };
                                match seal_e2ee_relay_envelope(
                                    &key,
                                    reply_sender,
                                    &envelope.sender_device_id,
                                    &resp_bytes,
                                    unix_epoch_secs(),
                                ) {
                                    Ok(resp_env) => {
                                        counter.fetch_add(1, Ordering::Relaxed);
                                        let _ = tx_reply.send(DarkTunnelFrame::E2eeResponse {
                                            request_id,
                                            envelope: resp_env,
                                        });
                                    }
                                    Err(e) => {
                                        let _ = tx_reply.send(DarkTunnelFrame::E2eeError {
                                            request_id,
                                            message: e.to_string(),
                                        });
                                    }
                                }
                            });
                        }
                        DarkTunnelFrame::Ping { ts_epoch_secs } => {
                            let _ = out_tx.send(DarkTunnelFrame::Pong { ts_epoch_secs });
                        }
                        _ => {}
                    }
                }
            }
        }

        connected_bg.store(false, Ordering::Relaxed);
        writer.abort();
    });

    Ok(DarkHubOutboundHandle {
        connected,
        serviced_requests,
        last_error,
        relay_ws_url: ws_url,
        cluster_id: cfg.cluster_id.trim().to_owned(),
        public_ingress_url,
        e2ee_enabled,
        tls_cert_pinned,
        control_tx,
        shutdown_tx,
    })
}

fn normalize_dark_tunnel_ws_url(raw: &str) -> Result<String> {
    let mut parsed = Url::parse(raw.trim()).context("invalid relay_url")?;
    match parsed.scheme() {
        "http" => {
            let _ = parsed.set_scheme("ws");
        }
        "https" => {
            let _ = parsed.set_scheme("wss");
        }
        "ws" | "wss" => {}
        other => bail!("unsupported relay_url scheme '{other}' (expected ws, wss, http, or https)"),
    }
    if parsed.path().is_empty() || parsed.path() == "/" {
        parsed.set_path("/v1/dark-tunnel/connect");
    }
    Ok(parsed.to_string())
}

fn compute_register_hmac_hex(
    secret: &str,
    cluster_id: &str,
    hub_cert_fingerprint: &str,
    ts_epoch_secs: u64,
    nonce: &str,
) -> String {
    let payload = format!(
        "mocon-dark-hub-v1|{cluster_id}|{hub_cert_fingerprint}|{ts_epoch_secs}|{nonce}"
    );
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, secret.as_bytes());
    let tag = ring::hmac::sign(&key, payload.as_bytes());
    let mut out = String::with_capacity(64);
    for b in tag.as_ref() {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn validate_ciphertext_framing(env: &EncryptedRelayEnvelope) -> Result<()> {
    let nonce_bytes = URL_SAFE_NO_PAD
        .decode(env.nonce_b64.trim_end_matches('='))
        .map_err(|_| anyhow::anyhow!("invalid base64url nonce_b64"))?;
    ensure!(nonce_bytes.len() >= 12, "E2EE nonce must be at least 12 bytes");

    let pubkey_bytes = URL_SAFE_NO_PAD
        .decode(env.ephemeral_pubkey_b64.trim_end_matches('='))
        .map_err(|_| anyhow::anyhow!("invalid base64url ephemeral_pubkey_b64"))?;
    ensure!(pubkey_bytes.len() >= 16, "ephemeral_pubkey_b64 too short");

    let cipher_bytes = URL_SAFE_NO_PAD
        .decode(env.ciphertext_b64.trim_end_matches('='))
        .map_err(|_| anyhow::anyhow!("invalid base64url ciphertext_b64"))?;
    ensure!(
        cipher_bytes.len() >= 16,
        "E2EE ciphertext_b64 must include 16-byte ChaCha20-Poly1305 AEAD tag"
    );
    Ok(())
}

async fn send_ws_frame<S>(ws: &mut WebSocketStream<S>, frame: &DarkTunnelFrame) -> Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let txt = serde_json::to_string(frame)?;
    ws.send(Message::Text(txt.into()))
        .await
        .context("failed to send DarkTunnelFrame over WebSocket")
}

fn unix_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

enum DarkClientIo {
    Plain(TcpStream),
    Tls(Box<TlsStream<TcpStream>>),
}

impl AsyncRead for DarkClientIo {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut TaskContext<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Plain(s) => Pin::new(s).poll_read(cx, buf),
            Self::Tls(s) => Pin::new(s.as_mut()).poll_read(cx, buf),
        }
    }
}

impl AsyncWrite for DarkClientIo {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut TaskContext<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            Self::Plain(s) => Pin::new(s).poll_write(cx, buf),
            Self::Tls(s) => Pin::new(s.as_mut()).poll_write(cx, buf),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut TaskContext<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Plain(s) => Pin::new(s).poll_flush(cx),
            Self::Tls(s) => Pin::new(s.as_mut()).poll_flush(cx),
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut TaskContext<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Self::Plain(s) => Pin::new(s).poll_shutdown(cx),
            Self::Tls(s) => Pin::new(s.as_mut()).poll_shutdown(cx),
        }
    }
}

fn decode_sha256_pin(fp: &str) -> Result<[u8; 32]> {
    let hex_str = fp.trim().strip_prefix("sha256:").unwrap_or(fp.trim());
    ensure!(
        hex_str.len() == 64,
        "X.509 SHA-256 fingerprint pin must be 64 hex chars (got {})",
        hex_str.len()
    );
    let mut out = [u8::default(); 32];
    for (i, chunk) in hex_str.as_bytes().chunks_exact(2).enumerate() {
        let s = std::str::from_utf8(chunk).context("non-UTF8 hex fingerprint")?;
        out[i] = u8::from_str_radix(s, 16).context("invalid hex digit in X.509 fingerprint")?;
    }
    Ok(out)
}

#[derive(Debug)]
struct DarkRelayCertPinVerifier {
    expected_sha256: [u8; 32],
    provider: Arc<rustls::crypto::CryptoProvider>,
}

impl ServerCertVerifier for DarkRelayCertPinVerifier {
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
                "Edge Relay X.509 certificate SHA-256 mismatch against pinned fingerprint".into(),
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

fn build_outbound_tls_config(cert_sha256_pin: Option<&str>) -> Result<ClientConfig> {
    let provider = Arc::new(rustls_ring::default_provider());
    if let Some(pin) = cert_sha256_pin.map(str::trim).filter(|s| !s.is_empty()) {
        let expected = decode_sha256_pin(pin)?;
        let verifier = DarkRelayCertPinVerifier {
            expected_sha256: expected,
            provider: provider.clone(),
        };
        let cfg = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .context("failed to set TLS versions")?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(verifier))
            .with_no_client_auth();
        Ok(cfg)
    } else {
        let mut roots = RootCertStore::empty();
        for cert in rustls_native_certs::load_native_certs().certs {
            let _ = roots.add(cert);
        }
        let cfg = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .context("failed to set TLS versions")?
            .with_root_certificates(roots)
            .with_no_client_auth();
        Ok(cfg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{HubTlsIdentity, generate_cluster_e2ee_key_b64};
    use serde_json::json;
    use tokio::net::TcpListener;
    use tokio_rustls::TlsAcceptor;

    #[tokio::test]
    async fn dark_hub_outbound_wss_pinned_and_blind_e2ee_multiplexing() -> Result<()> {
        let edge_tls = HubTlsIdentity::generate_self_signed(vec![
            "127.0.0.1".to_owned(),
            "localhost".to_owned(),
        ])?;
        let cert_der = base64::engine::general_purpose::STANDARD.decode(&edge_tls.cert_der_b64)?;
        let key_der = base64::engine::general_purpose::STANDARD.decode(&edge_tls.key_der_b64)?;
        let provider = Arc::new(rustls_ring::default_provider());
        let server_cfg = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()?
            .with_no_client_auth()
            .with_single_cert(
                vec![CertificateDer::from(cert_der)],
                rustls_pki_types::PrivateKeyDer::Pkcs8(key_der.into()),
            )?;
        let acceptor = TlsAcceptor::from(Arc::new(server_cfg));

        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        let edge_base_url = format!("https://{addr}");

        let edge_hub = DarkRelayEdgeHub::new();
        edge_hub.authorize_cluster("home-dark-nas", "super-secret-tunnel-token")?;

        let edge_bg = edge_hub.clone();
        let edge_base_bg = edge_base_url.clone();
        tokio::spawn(async move {
            while let Ok((tcp, _)) = listener.accept().await {
                let acc = acceptor.clone();
                let hub = edge_bg.clone();
                let base = edge_base_bg.clone();
                tokio::spawn(async move {
                    if let Ok(tls_stream) = acc.accept(tcp).await
                        && let Ok(ws) = tokio_tungstenite::accept_async(tls_stream).await
                    {
                        let _ = hub.accept_stream(ws, base).await;
                    }
                });
            }
        });

        let e2ee_key = generate_cluster_e2ee_key_b64()?;

        // 1. Mismatched X.509 certificate pin MUST fail TLS handshake
        let bad_pin_res = connect_dark_hub_outbound(
            DarkHubOutboundConfig {
                relay_url: edge_base_url.clone(),
                cluster_id: "home-dark-nas".to_owned(),
                tunnel_secret: "super-secret-tunnel-token".to_owned(),
                hub_cert_fingerprint: "sha256:homehub".to_owned(),
                cluster_e2ee_key_b64: Some(e2ee_key.clone()),
                relay_cert_sha256_pin: Some(
                    "sha256:0000000000000000000000000000000000000000000000000000000000000000"
                        .to_owned(),
                ),
            },
            |req| async move {
                JsonRpcResponse {
                    jsonrpc: "2.0".to_owned(),
                    id: req.id,
                    result: Some(json!({"ok": true})),
                    error: None,
                }
            },
        )
        .await;
        assert!(bad_pin_res.is_err());

        // 2. Wrong tunnel_secret MUST fail HMAC-SHA256 challenge-response
        let bad_secret_res = connect_dark_hub_outbound(
            DarkHubOutboundConfig {
                relay_url: edge_base_url.clone(),
                cluster_id: "home-dark-nas".to_owned(),
                tunnel_secret: "wrong-secret-token-123".to_owned(),
                hub_cert_fingerprint: "sha256:homehub".to_owned(),
                cluster_e2ee_key_b64: Some(e2ee_key.clone()),
                relay_cert_sha256_pin: Some(edge_tls.sha256_fingerprint.clone()),
            },
            |req| async move {
                JsonRpcResponse {
                    jsonrpc: "2.0".to_owned(),
                    id: req.id,
                    result: Some(json!({"ok": true})),
                    error: None,
                }
            },
        )
        .await;
        assert!(bad_secret_res.is_err());

        // 3. Valid X.509 pin + valid HMAC-SHA256 registers outbound Dark Hub (0 inbound ports on NAS!)
        let handle = connect_dark_hub_outbound(
            DarkHubOutboundConfig {
                relay_url: edge_base_url.clone(),
                cluster_id: "home-dark-nas".to_owned(),
                tunnel_secret: "super-secret-tunnel-token".to_owned(),
                hub_cert_fingerprint: "sha256:homehub".to_owned(),
                cluster_e2ee_key_b64: Some(e2ee_key.clone()),
                relay_cert_sha256_pin: Some(edge_tls.sha256_fingerprint.clone()),
            },
            |req| async move {
                JsonRpcResponse {
                    jsonrpc: "2.0".to_owned(),
                    id: req.id,
                    result: Some(json!({
                        "handled_by": "home-dark-nas-zero-inbound",
                        "echo_method": req.method,
                        "echo_params": req.params,
                    })),
                    error: None,
                }
            },
        )
        .await?;

        let st = handle.status();
        assert!(st.connected);
        assert!(st.e2ee_enabled);
        assert!(st.tls_cert_pinned);
        assert_eq!(edge_hub.list_active_tunnels().len(), 1);

        // 4. Remote mobile phone seals ChaCha20-Poly1305 RPC request; Edge Relay forwards blindly!
        let rpc_req = JsonRpcRequest::new(json!(42), "rag.query", Some(json!({"query": "BOM"})));
        let req_env = seal_e2ee_relay_envelope(
            &e2ee_key,
            "dev-phone-01",
            "dev-hub-local",
            &serde_json::to_vec(&rpc_req)?,
            unix_epoch_secs(),
        )?;

        let resp_env = edge_hub
            .forward_e2ee("home-dark-nas", req_env, Duration::from_secs(5))
            .await?;
        let decrypted_bytes = open_e2ee_relay_envelope(&e2ee_key, &resp_env)?;
        let rpc_resp: JsonRpcResponse = serde_json::from_slice(&decrypted_bytes)?;
        let res_val = rpc_resp.result.expect("expected result");
        assert_eq!(res_val["handled_by"], "home-dark-nas-zero-inbound");
        assert_eq!(res_val["echo_method"], "rag.query");

        handle.shutdown();
        Ok(())
    }
}
