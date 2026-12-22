//! BYOC Multi-Cluster Device Graph, Cryptographic One-Time Pairing, and Pluggable
//! LAN / Tailscale / ZeroTier Mesh Transport Discovery (`mocon-fabric`).

pub mod dark_tunnel;
pub mod distribution_and_turn;
pub mod identity_mdns;
pub mod zero_scan_pairing;

use anyhow::{Result, bail, ensure};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use mocon_kernel::{PluginManifest, PluginScope, PluginTier};
use mocon_protocol::{ComputeNodeDescriptor, HardwareTelemetry};
use mocon_sdk::{MoconPlugin, TransportAdapterPlugin};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    net::IpAddr,
};
use subtle::ConstantTimeEq;

pub use dark_tunnel::{
    ConnectedDarkClusterInfo, DarkHubOutboundConfig, DarkHubOutboundHandle, DarkHubOutboundStatus,
    DarkRelayEdgeHub, DarkTunnelFrame, connect_dark_hub_outbound,
};
pub use distribution_and_turn::{
    AgentexSubdomainTopology, CoturnAuthMode, DistributionSharePublicView, DistributionShareRecord,
    HubPublicEndpointPublicView, HubPublicEndpointRecord, RELAY_MAX_RANGE_BYTES,
    RELAY_MIN_RANGE_BYTES, SMALL_FILE_INLINE_MAX_BYTES, SelfHostedDeployBundle,
    SelfHostedRelayTurnConfig, SelfHostedRelayTurnPublicView, VerifiedDistributionRange,
    build_agentex_distribution_url, build_agentex_hub_endpoint_url, crc32_hex, crc32_ieee,
    decode_base58, encode_base58, generate_endpoint_id_base58,
    generate_self_hosted_relay_coturn_bundle, generate_share_id_base58,
    hub_id_base58_from_fingerprint, is_canonical_endpoint_id_base58, is_canonical_share_id_base58,
    sanitize_distribution_link, validate_distribution_path,
};
pub use identity_mdns::{
    BYOC_MDNS_SERVICE, DiscoveredMdnsHub, HubTlsIdentity, auto_discover_lan_byoc_endpoints,
    browse_mdns_byoc_hubs, render_pairing_qr,
};
pub use zero_scan_pairing::{
    DEFAULT_SHORT_CODE_MAX_ATTEMPTS, KnockJoinRequest, KnockPollStatus, KnockTicket,
    LocalBootstrapCredential, PendingKnockSummary, PreparedPeerKnockHandshake,
    PreparedShortCodeHandshake, ShortCodeInvite, ShortCodePairRequest,
    ShortCodePairSealedResponse, ShortCodePairedSecret, compute_knock_visual_phrase,
    compute_rendezvous_tag, generate_6digit_short_code, local_bootstrap_path,
    normalize_short_code, prepare_peer_knock_handshake, prepare_short_code_handshake,
    read_local_bootstrap_file, write_local_bootstrap_file,
};
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub use identity_mdns::MdnsByocAnnouncement;

/// Form factor / deployment role of a paired node in the user's Device Graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DeviceRole {
    Desktop,
    HomelabServer,
    Nas,
    GpuWorkstation,
    MobileAndroid,
    MobileIos,
    ReferenceCylinderHub,
}

/// Billing & logical cluster unit (e.g. `home-cluster`, `work-cluster`, `studio-team`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceCluster {
    pub cluster_id: String,
    pub display_name: String,
    pub tier_plan: String,
    pub relay_endpoint: Option<String>,
}

/// Multi-path E2EE reachability routes advertised for a paired device.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceRoutes {
    pub lan_endpoints: Vec<String>,
    pub mesh_endpoints: Vec<String>,
    pub relay_endpoints: Vec<String>,
}

/// Persistent node entry in the BYOC Device Graph.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairedDevice {
    pub device_id: String,
    pub cluster_id: String,
    pub display_name: String,
    pub role: DeviceRole,
    /// Dynamic capability IDs (e.g. `rag.nas.homelab-vault`, `sensor.camera`, `sandbox.bwrap`, `model.qwen3.5`).
    pub capabilities: BTreeSet<String>,
    pub hardware: HardwareTelemetry,
    pub routes: DeviceRoutes,
    pub token_sha256_hex: String,
    pub revoked: bool,
    pub last_seen_epoch_secs: u64,
}

impl PairedDevice {
    pub fn supports_all(&self, required_capabilities: &BTreeSet<String>) -> bool {
        !self.revoked && required_capabilities.is_subset(&self.capabilities)
    }
}

/// Short-lived one-time pairing invitation (`mocon://pair?...` / scannable QR payload).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingInvite {
    pub invite_code: String,
    pub cluster_id: String,
    pub hub_cert_fingerprint: String,
    pub endpoints: Vec<String>,
    pub expires_at_epoch_secs: u64,
    #[serde(default)]
    pub pairing_uri: String,
    #[serde(default)]
    pub qr_unicode: String,
    #[serde(default)]
    pub qr_svg: String,
}

/// Result returned once to the joining device upon consuming a [`PairingInvite`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairedSessionCredential {
    pub device_id: String,
    pub cluster_id: String,
    pub device_bearer_token: String,
    pub hub_endpoints: Vec<String>,
}

/// Authenticated peer-cluster federation link (`home-cluster` <-> `work-cluster`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FederationLink {
    pub peer_cluster_id: String,
    pub peer_gateway_url: String,
    pub secret_sha256_hex: String,
}

/// Payload exchanged during cross-cluster compute pool & device graph federation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FederatedClusterExport {
    pub cluster_id: String,
    pub gateway_url: String,
    pub compute_nodes: Vec<ComputeNodeDescriptor>,
    pub devices: Vec<PairedDevice>,
}

/// Zero-plaintext E2EE ciphertext envelope forwarded through Mocon's official or self-hosted Relay.
/// The relay validates device bearer tokens and base64 ciphertext framing without holding decryption keys.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncryptedRelayEnvelope {
    pub envelope_id: String,
    pub sender_device_id: String,
    pub target_device_id: String,
    pub ephemeral_pubkey_b64: String,
    pub nonce_b64: String,
    pub ciphertext_b64: String,
    pub created_epoch_secs: u64,
}

#[derive(Clone, Debug)]
enum KnockRecordState {
    Pending,
    Approved {
        decided_by_device_id: String,
        sealed: ShortCodePairSealedResponse,
    },
    Denied {
        decided_by_device_id: String,
    },
}

#[derive(Clone, Debug)]
struct KnockRecord {
    knock_id: String,
    cluster_id: String,
    hub_cert_fingerprint: String,
    endpoints: Vec<String>,
    visual_phrase: String,
    expires_at_epoch_secs: u64,
    request: KnockJoinRequest,
    state: KnockRecordState,
}

/// Stateful multi-cluster Device Graph, E2EE Relay Mailbox, & cryptographic pairing registry.
pub struct DeviceGraph {
    clusters: BTreeMap<String, DeviceCluster>,
    devices: BTreeMap<String, PairedDevice>,
    pending_invites: BTreeMap<String, PairingInvite>,
    pending_short_codes: BTreeMap<String, ShortCodeInvite>,
    pending_knocks: BTreeMap<String, KnockRecord>,
    cluster_e2ee_key_b64: String,
    federation_links: BTreeMap<String, FederationLink>,
    inbound_federation_secret_sha256: Option<String>,
    relay_mailboxes: BTreeMap<String, Vec<EncryptedRelayEnvelope>>,
    webrtc_mailboxes: BTreeMap<String, Vec<WebRtcSignalMessage>>,
    next_seq: u64,
}

impl Default for DeviceGraph {
    fn default() -> Self {
        let mut g = Self {
            clusters: BTreeMap::new(),
            devices: BTreeMap::new(),
            pending_invites: BTreeMap::new(),
            pending_short_codes: BTreeMap::new(),
            pending_knocks: BTreeMap::new(),
            cluster_e2ee_key_b64: generate_cluster_e2ee_key_b64().unwrap_or_default(),
            federation_links: BTreeMap::new(),
            inbound_federation_secret_sha256: None,
            relay_mailboxes: BTreeMap::new(),
            webrtc_mailboxes: BTreeMap::new(),
            next_seq: 1,
        };
        g.upsert_cluster(DeviceCluster {
            cluster_id: "home-cluster".to_owned(),
            display_name: "家庭集群 (NAS + 主机 + 终端)".to_owned(),
            tier_plan: "pro".to_owned(),
            relay_endpoint: None,
        });
        g
    }
}

impl DeviceGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn upsert_cluster(&mut self, cluster: DeviceCluster) {
        self.clusters.insert(cluster.cluster_id.clone(), cluster);
    }

    pub fn clusters(&self) -> Vec<DeviceCluster> {
        self.clusters.values().cloned().collect()
    }

    pub fn upsert_device(&mut self, device: PairedDevice) {
        self.devices.insert(device.device_id.clone(), device);
    }

    pub fn get_device(&self, device_id: &str) -> Option<&PairedDevice> {
        self.devices.get(device_id)
    }

    pub fn devices(&self) -> Vec<PairedDevice> {
        self.devices.values().cloned().collect()
    }

    pub fn cluster_e2ee_key_b64(&self) -> &str {
        &self.cluster_e2ee_key_b64
    }

    pub fn set_cluster_e2ee_key_b64(&mut self, key_b64: String) {
        if !key_b64.trim().is_empty() {
            self.cluster_e2ee_key_b64 = key_b64.trim().to_owned();
        }
    }

    /// Ensures the local host device entry (`dev-hub-local`) has an active owner bearer token
    /// (storing only its SHA-256 hash in `DeviceGraph`, returning the raw token for `local-bootstrap.json`).
    pub fn ensure_local_owner_token(
        &mut self,
        device_id: &str,
        existing_raw_token: Option<String>,
        now_epoch_secs: u64,
    ) -> Result<String> {
        let raw_token = match existing_raw_token.filter(|s| !s.trim().is_empty()) {
            Some(tok) => tok,
            None => random_token("mdev_local", 24)?,
        };
        let digest = sha256_hex(raw_token.trim().as_bytes());
        if let Some(dev) = self.devices.get_mut(device_id) {
            dev.token_sha256_hex = digest;
            dev.revoked = false;
            dev.last_seen_epoch_secs = now_epoch_secs;
        }
        Ok(raw_token)
    }

    /// Generates a 6-digit short pairing code (`NNN-NNN`, e.g. `"482-915"`) with 3-strike burn protection.
    pub fn create_short_code_invite(
        &mut self,
        cluster_id: &str,
        hub_cert_fingerprint: impl Into<String>,
        endpoints: Vec<String>,
        now_epoch_secs: u64,
        ttl_secs: u64,
    ) -> Result<ShortCodeInvite> {
        ensure!(
            self.clusters.contains_key(cluster_id),
            "cluster '{}' does not exist",
            cluster_id
        );
        self.pending_short_codes
            .retain(|_, inv| now_epoch_secs <= inv.expires_at_epoch_secs);

        let short_code = generate_6digit_short_code()?;
        let rendezvous_tag = compute_rendezvous_tag(&short_code)?;
        let invite = ShortCodeInvite {
            short_code,
            rendezvous_tag: rendezvous_tag.clone(),
            cluster_id: cluster_id.to_owned(),
            hub_cert_fingerprint: hub_cert_fingerprint.into(),
            endpoints,
            expires_at_epoch_secs: now_epoch_secs.saturating_add(ttl_secs.clamp(30, 600)),
            failed_attempts: 0,
            max_attempts: DEFAULT_SHORT_CODE_MAX_ATTEMPTS,
            relay_rendezvous_registered: false,
        };
        self.pending_short_codes
            .insert(rendezvous_tag, invite.clone());
        Ok(invite)
    }

    pub fn active_short_code_invites(&self, now_epoch_secs: u64) -> Vec<ShortCodeInvite> {
        self.pending_short_codes
            .values()
            .filter(|inv| {
                now_epoch_secs <= inv.expires_at_epoch_secs
                    && inv.failed_attempts < inv.max_attempts
            })
            .cloned()
            .collect()
    }

    fn burn_short_code_strike(&mut self) {
        for inv in self.pending_short_codes.values_mut() {
            inv.failed_attempts = inv.failed_attempts.saturating_add(1);
        }
        self.pending_short_codes
            .retain(|_, inv| inv.failed_attempts < inv.max_attempts);
    }

    /// Verifies a 6-digit X25519 + PBKDF2-HMAC-SHA256 channel-bound pairing request (burning active
    /// codes after 3 failed attempts), registers the device, and returns a forward-secret
    /// `ChaCha20-Poly1305` sealed response containing the X.509 pin & workspace E2EE key!
    pub fn complete_short_code_pairing(
        &mut self,
        req: ShortCodePairRequest,
        routes: DeviceRoutes,
        now_epoch_secs: u64,
    ) -> Result<(PairedDevice, ShortCodePairSealedResponse)> {
        use crate::zero_scan_pairing::{
            compute_client_proof_hmac_hex, derive_combined_x25519_sas_aead_key,
            derive_sas_pbkdf2_key,
        };
        use ring::aead::{Aad, Nonce};

        self.pending_short_codes
            .retain(|_, inv| now_epoch_secs <= inv.expires_at_epoch_secs);
        ensure!(
            !self.pending_short_codes.is_empty(),
            "no active 6-digit pairing code (expired or burned)"
        );

        let matched_tag = self
            .pending_short_codes
            .keys()
            .find(|tag| {
                bool::from(
                    tag.as_bytes()
                        .ct_eq(req.rendezvous_tag.trim().as_bytes()),
                )
            })
            .cloned();

        let Some(tag_key) = matched_tag else {
            self.burn_short_code_strike();
            bail!("invalid 6-digit pairing code (codes auto-burn after 3 failed attempts)");
        };

        let invite = self
            .pending_short_codes
            .get(&tag_key)
            .cloned()
            .expect("matched tag exists");
        let digits = normalize_short_code(&invite.short_code)?;
        let sas_key = derive_sas_pbkdf2_key(&digits, &req.client_nonce);

        let channel_binding_label = match req.channel_mode.as_str() {
            "tls-x509" => format!("tls-x509|{}", invite.hub_cert_fingerprint),
            "relay-e2ee" => "relay-e2ee".to_owned(),
            _ => {
                self.burn_short_code_strike();
                bail!("unsupported short-code channel_mode '{}'", req.channel_mode);
            }
        };

        let expected_hmac = compute_client_proof_hmac_hex(
            &sas_key,
            &channel_binding_label,
            &req.client_nonce,
            &req.client_x25519_pk_b64,
            &req.display_name,
        );
        let proof_ok: bool = expected_hmac
            .as_bytes()
            .ct_eq(req.client_proof_hmac_hex.trim().as_bytes())
            .into();
        if !proof_ok {
            self.burn_short_code_strike();
            bail!(
                "TLS X.509 channel-binding verification failed (possible MITM certificate substitution or bad proof)"
            );
        }

        // Consume one-time short code immediately upon valid proof!
        self.pending_short_codes.remove(&tag_key);

        let client_pk_bytes = URL_SAFE_NO_PAD
            .decode(req.client_x25519_pk_b64.trim_end_matches('='))
            .map_err(|_| anyhow::anyhow!("invalid client_x25519_pk_b64"))?;
        ensure!(
            client_pk_bytes.len() == 32,
            "client X25519 public key must be 32 bytes"
        );

        let rng = ring::rand::SystemRandom::new();
        let hub_sk = ring::agreement::EphemeralPrivateKey::generate(&ring::agreement::X25519, &rng)
            .map_err(|_| anyhow::anyhow!("Hub X25519 keygen failed"))?;
        let hub_pk = hub_sk
            .compute_public_key()
            .map_err(|_| anyhow::anyhow!("Hub X25519 pubkey failed"))?;
        let hub_x25519_pk_b64 = URL_SAFE_NO_PAD.encode(hub_pk.as_ref());

        let peer_pk =
            ring::agreement::UnparsedPublicKey::new(&ring::agreement::X25519, client_pk_bytes);
        let aead_key = ring::agreement::agree_ephemeral(hub_sk, &peer_pk, |ecdh_secret| {
            derive_combined_x25519_sas_aead_key(ecdh_secret, &sas_key, &req.client_nonce)
        })
        .map_err(|_| anyhow::anyhow!("Hub X25519 ECDH agreement failed"))??;

        let seq = self.next_seq;
        self.next_seq += 1;
        let device_id = format!("dev-{}-{seq:04}", invite.cluster_id);
        let raw_bearer = random_token("mdev", 24)?;
        let token_sha256_hex = sha256_hex(raw_bearer.as_bytes());

        let device = PairedDevice {
            device_id: device_id.clone(),
            cluster_id: invite.cluster_id.clone(),
            display_name: req.display_name,
            role: req.role,
            capabilities: req.capabilities,
            hardware: HardwareTelemetry::default(),
            routes,
            token_sha256_hex,
            revoked: false,
            last_seen_epoch_secs: now_epoch_secs,
        };
        self.devices.insert(device_id.clone(), device.clone());

        let secret_payload = ShortCodePairedSecret {
            device: device.clone(),
            device_id,
            cluster_id: invite.cluster_id,
            device_bearer_token: raw_bearer,
            hub_cert_fingerprint: invite.hub_cert_fingerprint,
            cluster_e2ee_key_b64: self.cluster_e2ee_key_b64.clone(),
            hub_endpoints: invite.endpoints,
        };
        let mut in_out = serde_json::to_vec(&secret_payload)?;
        let mut nonce_bytes = [0u8; 12];
        getrandom::fill(&mut nonce_bytes).map_err(|e| anyhow::anyhow!("RNG failure: {e}"))?;
        let aad_str = format!("mocon-sas-seal-v1|{channel_binding_label}|{}", req.client_nonce);
        aead_key
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce_bytes),
                Aad::from(aad_str.as_bytes()),
                &mut in_out,
            )
            .map_err(|_| anyhow::anyhow!("ChaCha20-Poly1305 seal failed"))?;

        Ok((
            device,
            ShortCodePairSealedResponse {
                hub_x25519_pk_b64,
                nonce_b64: URL_SAFE_NO_PAD.encode(nonce_bytes),
                ciphertext_b64: URL_SAFE_NO_PAD.encode(in_out),
            },
        ))
    }

    /// Submits an L4 zero-code peer-assisted knock request awaiting 1-tap approval from any already-paired device.
    pub fn submit_knock_request(
        &mut self,
        cluster_id: &str,
        hub_cert_fingerprint: impl Into<String>,
        endpoints: Vec<String>,
        req: KnockJoinRequest,
        now_epoch_secs: u64,
        ttl_secs: u64,
    ) -> Result<KnockTicket> {
        ensure!(
            self.clusters.contains_key(cluster_id),
            "cluster '{}' does not exist",
            cluster_id
        );
        let client_pk_bytes = URL_SAFE_NO_PAD
            .decode(req.client_x25519_pk_b64.trim_end_matches('='))
            .map_err(|_| anyhow::anyhow!("invalid client_x25519_pk_b64"))?;
        ensure!(
            client_pk_bytes.len() == 32,
            "client X25519 public key must be 32 bytes"
        );

        self.pending_knocks
            .retain(|_, k| now_epoch_secs <= k.expires_at_epoch_secs);
        if self.pending_knocks.len() >= 16
            && let Some(oldest) = self.pending_knocks.keys().next().cloned()
        {
            self.pending_knocks.remove(&oldest);
        }

        let hub_fp = hub_cert_fingerprint.into();
        let channel_binding_label = match req.channel_mode.as_str() {
            "tls-x509" => format!("tls-x509|{hub_fp}"),
            "relay-e2ee" => "relay-e2ee".to_owned(),
            other => bail!("unsupported knock channel_mode '{other}'"),
        };
        let visual_phrase =
            compute_knock_visual_phrase(&req.client_x25519_pk_b64, &channel_binding_label);
        let knock_id = random_token("knk", 12)?;
        let expires_at_epoch_secs = now_epoch_secs.saturating_add(ttl_secs.clamp(30, 600));

        self.pending_knocks.insert(
            knock_id.clone(),
            KnockRecord {
                knock_id: knock_id.clone(),
                cluster_id: cluster_id.to_owned(),
                hub_cert_fingerprint: hub_fp,
                endpoints,
                visual_phrase: visual_phrase.clone(),
                expires_at_epoch_secs,
                request: req,
                state: KnockRecordState::Pending,
            },
        );
        Ok(KnockTicket {
            knock_id,
            cluster_id: cluster_id.to_owned(),
            visual_phrase,
            expires_at_epoch_secs,
        })
    }

    pub fn list_pending_knocks(&self, now_epoch_secs: u64) -> Vec<PendingKnockSummary> {
        self.pending_knocks
            .values()
            .filter(|k| {
                now_epoch_secs <= k.expires_at_epoch_secs
                    && matches!(k.state, KnockRecordState::Pending)
            })
            .map(|k| PendingKnockSummary {
                knock_id: k.knock_id.clone(),
                cluster_id: k.cluster_id.clone(),
                display_name: k.request.display_name.clone(),
                role: k.request.role,
                capabilities: k.request.capabilities.clone(),
                visual_phrase: k.visual_phrase.clone(),
                expires_at_epoch_secs: k.expires_at_epoch_secs,
            })
            .collect()
    }

    /// Approves or denies a pending knock from an already-paired, non-revoked introducer device.
    pub fn decide_knock_request(
        &mut self,
        knock_id: &str,
        approver_device_id: &str,
        approve: bool,
        routes: DeviceRoutes,
        now_epoch_secs: u64,
    ) -> Result<Option<PairedDevice>> {
        use crate::zero_scan_pairing::derive_knock_x25519_aead_key;
        use ring::aead::{Aad, Nonce};

        let Some(approver) = self.devices.get(approver_device_id) else {
            bail!("unknown introducer device '{}'", approver_device_id);
        };
        ensure!(
            !approver.revoked,
            "introducer device '{}' is revoked and cannot approve new devices",
            approver_device_id
        );

        let Some(rec) = self.pending_knocks.get(knock_id).cloned() else {
            bail!("knock request '{}' not found or expired", knock_id);
        };
        ensure!(
            now_epoch_secs <= rec.expires_at_epoch_secs,
            "knock request '{}' has expired",
            knock_id
        );
        ensure!(
            matches!(rec.state, KnockRecordState::Pending),
            "knock request '{}' has already been decided",
            knock_id
        );

        if !approve {
            if let Some(mut_rec) = self.pending_knocks.get_mut(knock_id) {
                mut_rec.state = KnockRecordState::Denied {
                    decided_by_device_id: approver_device_id.to_owned(),
                };
            }
            return Ok(None);
        }

        let client_pk_bytes = URL_SAFE_NO_PAD
            .decode(rec.request.client_x25519_pk_b64.trim_end_matches('='))
            .map_err(|_| anyhow::anyhow!("invalid client_x25519_pk_b64"))?;
        let channel_binding_label = if rec.request.channel_mode == "tls-x509" {
            format!("tls-x509|{}", rec.hub_cert_fingerprint)
        } else {
            "relay-e2ee".to_owned()
        };

        let rng = ring::rand::SystemRandom::new();
        let hub_sk = ring::agreement::EphemeralPrivateKey::generate(&ring::agreement::X25519, &rng)
            .map_err(|_| anyhow::anyhow!("Hub X25519 keygen failed"))?;
        let hub_pk = hub_sk
            .compute_public_key()
            .map_err(|_| anyhow::anyhow!("Hub X25519 pubkey failed"))?;
        let hub_x25519_pk_b64 = URL_SAFE_NO_PAD.encode(hub_pk.as_ref());

        let peer_pk =
            ring::agreement::UnparsedPublicKey::new(&ring::agreement::X25519, client_pk_bytes);
        let aead_key = ring::agreement::agree_ephemeral(hub_sk, &peer_pk, |ecdh_secret| {
            derive_knock_x25519_aead_key(ecdh_secret, &channel_binding_label, knock_id)
        })
        .map_err(|_| anyhow::anyhow!("Hub X25519 ECDH agreement failed"))??;

        let seq = self.next_seq;
        self.next_seq += 1;
        let device_id = format!("dev-{}-{seq:04}", rec.cluster_id);
        let raw_bearer = random_token("mdev", 24)?;
        let token_sha256_hex = sha256_hex(raw_bearer.as_bytes());

        let device = PairedDevice {
            device_id: device_id.clone(),
            cluster_id: rec.cluster_id.clone(),
            display_name: rec.request.display_name.clone(),
            role: rec.request.role,
            capabilities: rec.request.capabilities.clone(),
            hardware: HardwareTelemetry::default(),
            routes,
            token_sha256_hex,
            revoked: false,
            last_seen_epoch_secs: now_epoch_secs,
        };
        self.devices.insert(device_id.clone(), device.clone());

        let secret_payload = ShortCodePairedSecret {
            device: device.clone(),
            device_id,
            cluster_id: rec.cluster_id,
            device_bearer_token: raw_bearer,
            hub_cert_fingerprint: rec.hub_cert_fingerprint,
            cluster_e2ee_key_b64: self.cluster_e2ee_key_b64.clone(),
            hub_endpoints: rec.endpoints,
        };
        let mut in_out = serde_json::to_vec(&secret_payload)?;
        let mut nonce_bytes = [0u8; 12];
        getrandom::fill(&mut nonce_bytes).map_err(|e| anyhow::anyhow!("RNG failure: {e}"))?;
        let aad_str = format!("mocon-knock-seal-v1|{channel_binding_label}|{knock_id}");
        aead_key
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce_bytes),
                Aad::from(aad_str.as_bytes()),
                &mut in_out,
            )
            .map_err(|_| anyhow::anyhow!("ChaCha20-Poly1305 seal failed"))?;

        let sealed = ShortCodePairSealedResponse {
            hub_x25519_pk_b64,
            nonce_b64: URL_SAFE_NO_PAD.encode(nonce_bytes),
            ciphertext_b64: URL_SAFE_NO_PAD.encode(in_out),
        };
        if let Some(mut_rec) = self.pending_knocks.get_mut(knock_id) {
            mut_rec.state = KnockRecordState::Approved {
                decided_by_device_id: approver_device_id.to_owned(),
                sealed,
            };
        }
        Ok(Some(device))
    }

    /// Polls the status of a knock request, burning the sealed credential envelope immediately upon retrieval!
    pub fn poll_knock_status(
        &mut self,
        knock_id: &str,
        now_epoch_secs: u64,
    ) -> Result<KnockPollStatus> {
        let Some(rec) = self.pending_knocks.get(knock_id).cloned() else {
            bail!("knock request '{}' not found or already retrieved", knock_id);
        };
        ensure!(
            now_epoch_secs <= rec.expires_at_epoch_secs,
            "knock request '{}' has expired",
            knock_id
        );
        match rec.state {
            KnockRecordState::Pending => Ok(KnockPollStatus::Pending {
                visual_phrase: rec.visual_phrase,
                expires_at_epoch_secs: rec.expires_at_epoch_secs,
            }),
            KnockRecordState::Denied {
                decided_by_device_id,
            } => {
                self.pending_knocks.remove(knock_id);
                Ok(KnockPollStatus::Denied {
                    decided_by_device_id,
                })
            }
            KnockRecordState::Approved {
                decided_by_device_id,
                sealed,
            } => {
                // Burn-after-reading: purge sealed envelope from memory once delivered!
                self.pending_knocks.remove(knock_id);
                Ok(KnockPollStatus::Approved {
                    decided_by_device_id,
                    sealed,
                })
            }
        }
    }

    /// Generates a cryptographically random one-time pairing invite valid for `ttl_secs`.
    pub fn create_invite(
        &mut self,
        cluster_id: &str,
        hub_cert_fingerprint: impl Into<String>,
        endpoints: Vec<String>,
        now_epoch_secs: u64,
        ttl_secs: u64,
    ) -> Result<PairingInvite> {
        ensure!(
            self.clusters.contains_key(cluster_id),
            "cluster '{}' does not exist",
            cluster_id
        );
        let invite_code = random_token("inv", 18)?;
        let hub_fp = hub_cert_fingerprint.into();
        let primary_ep = endpoints.first().cloned().unwrap_or_default();
        let pairing_uri = format!(
            "mocon://pair?cluster={cluster_id}&code={invite_code}&fp={hub_fp}&ep={primary_ep}"
        );
        let (qr_unicode, qr_svg) =
            render_pairing_qr(&pairing_uri).unwrap_or_else(|_| (String::new(), String::new()));

        let invite = PairingInvite {
            invite_code: invite_code.clone(),
            cluster_id: cluster_id.to_owned(),
            hub_cert_fingerprint: hub_fp,
            endpoints,
            expires_at_epoch_secs: now_epoch_secs.saturating_add(ttl_secs),
            pairing_uri,
            qr_unicode,
            qr_svg,
        };
        self.pending_invites.insert(invite_code, invite.clone());
        Ok(invite)
    }

    /// Consumes a one-time invite, registers the joining device in the Device Graph,
    /// and issues an independent device bearer token (storing only its SHA-256 digest).
    pub fn complete_pairing(
        &mut self,
        invite_code: &str,
        display_name: impl Into<String>,
        role: DeviceRole,
        capabilities: BTreeSet<String>,
        routes: DeviceRoutes,
        now_epoch_secs: u64,
    ) -> Result<(PairedDevice, PairedSessionCredential)> {
        let Some(invite) = self.pending_invites.remove(invite_code) else {
            bail!("pairing invite is invalid or already consumed");
        };
        if now_epoch_secs > invite.expires_at_epoch_secs {
            bail!("pairing invite has expired");
        }

        let seq = self.next_seq;
        self.next_seq += 1;
        let device_id = format!("dev-{}-{seq:04}", invite.cluster_id);
        let raw_bearer = random_token("mdev", 24)?;
        let token_sha256_hex = sha256_hex(raw_bearer.as_bytes());

        let device = PairedDevice {
            device_id: device_id.clone(),
            cluster_id: invite.cluster_id.clone(),
            display_name: display_name.into(),
            role,
            capabilities,
            hardware: HardwareTelemetry::default(),
            routes,
            token_sha256_hex,
            revoked: false,
            last_seen_epoch_secs: now_epoch_secs,
        };
        self.devices.insert(device_id.clone(), device.clone());

        let cred = PairedSessionCredential {
            device_id,
            cluster_id: invite.cluster_id,
            device_bearer_token: raw_bearer,
            hub_endpoints: invite.endpoints,
        };
        Ok((device, cred))
    }

    /// Authenticates a device bearer token in constant time and updates `last_seen_epoch_secs`.
    pub fn authenticate_device(
        &mut self,
        bearer_token: &str,
        now_epoch_secs: u64,
    ) -> Option<&PairedDevice> {
        let candidate_hash = sha256_hex(bearer_token.trim().as_bytes());
        let matched_id = self
            .devices
            .values()
            .find(|dev| {
                !dev.revoked
                    && bool::from(
                        dev.token_sha256_hex
                            .as_bytes()
                            .ct_eq(candidate_hash.as_bytes()),
                    )
            })
            .map(|d| d.device_id.clone())?;

        if let Some(dev) = self.devices.get_mut(&matched_id) {
            dev.last_seen_epoch_secs = now_epoch_secs;
        }
        self.devices.get(&matched_id)
    }

    /// Immediately revokes a paired device across LAN, Mesh, and Relay paths.
    pub fn revoke_device(&mut self, device_id: &str) -> Result<PairedDevice> {
        let Some(dev) = self.devices.get_mut(device_id) else {
            bail!("device '{}' not found", device_id);
        };
        dev.revoked = true;
        Ok(dev.clone())
    }

    /// Configures the shared secret required for peer clusters to pull federated compute nodes.
    pub fn set_inbound_federation_secret(&mut self, raw_secret: &str) -> Result<()> {
        ensure!(
            raw_secret.trim().len() >= 8,
            "federation secret must be at least 8 characters"
        );
        self.inbound_federation_secret_sha256 = Some(sha256_hex(raw_secret.trim().as_bytes()));
        Ok(())
    }

    /// Verifies an incoming peer cluster federation token in constant time.
    pub fn verify_inbound_federation_secret(&self, provided: &str) -> bool {
        let Some(expected) = &self.inbound_federation_secret_sha256 else {
            return false;
        };
        let cand = sha256_hex(provided.trim().as_bytes());
        bool::from(expected.as_bytes().ct_eq(cand.as_bytes()))
    }

    pub fn upsert_federation_link(
        &mut self,
        peer_cluster_id: impl Into<String>,
        peer_gateway_url: impl Into<String>,
        raw_secret: &str,
    ) -> FederationLink {
        let peer_cluster_id = peer_cluster_id.into();
        let link = FederationLink {
            peer_cluster_id: peer_cluster_id.clone(),
            peer_gateway_url: peer_gateway_url.into(),
            secret_sha256_hex: sha256_hex(raw_secret.trim().as_bytes()),
        };
        self.federation_links
            .insert(peer_cluster_id, link.clone());
        link
    }

    pub fn restore_federation_link(&mut self, link: FederationLink) {
        self.federation_links
            .insert(link.peer_cluster_id.clone(), link);
    }

    pub fn federation_links(&self) -> Vec<FederationLink> {
        self.federation_links.values().cloned().collect()
    }

    /// Validates and queues an opaque E2EE ciphertext envelope into `target_device_id`'s relay mailbox.
    /// Rejects non-base64 or empty cryptographic fields so the relay strictly carries E2EE ciphertext.
    pub fn enqueue_encrypted_envelope(&mut self, mut env: EncryptedRelayEnvelope) -> Result<EncryptedRelayEnvelope> {
        let Some(sender) = self.devices.get(&env.sender_device_id) else {
            bail!("unknown sender device '{}'", env.sender_device_id);
        };
        ensure!(!sender.revoked, "sender device '{}' is revoked", env.sender_device_id);

        let Some(target) = self.devices.get(&env.target_device_id) else {
            bail!("unknown target device '{}'", env.target_device_id);
        };
        ensure!(!target.revoked, "target device '{}' is revoked", env.target_device_id);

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
            "E2EE ciphertext_b64 must include AEAD authentication tag (>=16 bytes)"
        );

        if env.envelope_id.trim().is_empty() {
            env.envelope_id = random_token("env", 12)?;
        }
        let inbox = self
            .relay_mailboxes
            .entry(env.target_device_id.clone())
            .or_default();
        if inbox.len() >= 128 {
            inbox.remove(0);
        }
        inbox.push(env.clone());
        Ok(env)
    }

    /// Drains all queued E2EE ciphertext envelopes addressed to `target_device_id`.
    pub fn drain_relay_mailbox(&mut self, target_device_id: &str) -> Vec<EncryptedRelayEnvelope> {
        self.relay_mailboxes
            .remove(target_device_id)
            .unwrap_or_default()
    }

    pub fn relay_pending_count(&self) -> usize {
        self.relay_mailboxes.values().map(Vec::len).sum()
    }

    /// Queues an authenticated WebRTC SDP Offer / Answer / ICE Candidate signal between paired devices.
    pub fn enqueue_webrtc_signal(
        &mut self,
        mut msg: WebRtcSignalMessage,
    ) -> Result<WebRtcSignalMessage> {
        let Some(sender) = self.devices.get(&msg.sender_device_id) else {
            bail!("unknown sender device '{}'", msg.sender_device_id);
        };
        ensure!(
            !sender.revoked,
            "sender device '{}' is revoked",
            msg.sender_device_id
        );
        let Some(target) = self.devices.get(&msg.target_device_id) else {
            bail!("unknown target device '{}'", msg.target_device_id);
        };
        ensure!(
            !target.revoked,
            "target device '{}' is revoked",
            msg.target_device_id
        );
        ensure!(
            matches!(
                msg.signal_kind.as_str(),
                "offer" | "answer" | "ice-candidate"
            ),
            "signal_kind must be 'offer', 'answer', or 'ice-candidate'"
        );
        if msg.signal_id.trim().is_empty() {
            msg.signal_id = random_token("sig", 10)?;
        }
        let inbox = self
            .webrtc_mailboxes
            .entry(msg.target_device_id.clone())
            .or_default();
        if inbox.len() >= 128 {
            inbox.remove(0);
        }
        inbox.push(msg.clone());
        Ok(msg)
    }

    pub fn drain_webrtc_signals(&mut self, target_device_id: &str) -> Vec<WebRtcSignalMessage> {
        self.webrtc_mailboxes
            .remove(target_device_id)
            .unwrap_or_default()
    }
}

/// Generates a fresh 256-bit base64url Cluster E2EE Workspace Key (shared only among paired user devices,
/// never uploaded to any external relay).
pub fn generate_cluster_e2ee_key_b64() -> Result<String> {
    let mut key = [0u8; 32];
    getrandom::fill(&mut key).map_err(|e| anyhow::anyhow!("RNG failure: {e}"))?;
    Ok(URL_SAFE_NO_PAD.encode(key))
}

struct RelayAeadKeyLen;

impl ring::hkdf::KeyType for RelayAeadKeyLen {
    fn len(&self) -> usize {
        32
    }
}

fn derive_relay_chacha_key(
    cluster_key_b64: &str,
    per_envelope_salt: &[u8],
) -> Result<ring::aead::LessSafeKey> {
    use ring::{
        aead::{CHACHA20_POLY1305, LessSafeKey, UnboundKey},
        hkdf::{HKDF_SHA256, Salt},
    };
    let ikm = URL_SAFE_NO_PAD
        .decode(cluster_key_b64.trim().trim_end_matches('='))
        .map_err(|_| anyhow::anyhow!("invalid base64url cluster E2EE key"))?;
    ensure!(ikm.len() == 32, "cluster E2EE key must be 32 bytes (256-bit)");

    let salt = Salt::new(HKDF_SHA256, per_envelope_salt);
    let prk = salt.extract(&ikm);
    let okm = prk
        .expand(&[b"mocon-relay-e2ee-v1"], RelayAeadKeyLen)
        .map_err(|_| anyhow::anyhow!("HKDF expand failure"))?;
    let mut raw_key = [0u8; 32];
    okm.fill(&mut raw_key)
        .map_err(|_| anyhow::anyhow!("HKDF fill failure"))?;
    let unbound = UnboundKey::new(&CHACHA20_POLY1305, &raw_key)
        .map_err(|_| anyhow::anyhow!("ChaCha20-Poly1305 key init failed"))?;
    Ok(LessSafeKey::new(unbound))
}

/// Seals `plaintext` using `ring` HKDF-SHA256 + `CHACHA20_POLY1305` AEAD with a fresh 32-byte
/// per-envelope salt and 12-byte nonce, binding `sender_device_id|target_device_id` as AAD.
pub fn seal_e2ee_relay_envelope(
    cluster_key_b64: &str,
    sender_device_id: &str,
    target_device_id: &str,
    plaintext: &[u8],
    now_epoch_secs: u64,
) -> Result<EncryptedRelayEnvelope> {
    use ring::aead::{Aad, Nonce};

    let mut per_msg_salt = [0u8; 32];
    let mut nonce_bytes = [0u8; 12];
    getrandom::fill(&mut per_msg_salt).map_err(|e| anyhow::anyhow!("RNG failure: {e}"))?;
    getrandom::fill(&mut nonce_bytes).map_err(|e| anyhow::anyhow!("RNG failure: {e}"))?;

    let key = derive_relay_chacha_key(cluster_key_b64, &per_msg_salt)?;
    let aad_str = format!("{sender_device_id}|{target_device_id}");
    let mut in_out = plaintext.to_vec();
    key.seal_in_place_append_tag(
        Nonce::assume_unique_for_key(nonce_bytes),
        Aad::from(aad_str.as_bytes()),
        &mut in_out,
    )
    .map_err(|_| anyhow::anyhow!("ChaCha20-Poly1305 AEAD seal failed"))?;

    Ok(EncryptedRelayEnvelope {
        envelope_id: random_token("env", 12)?,
        sender_device_id: sender_device_id.to_owned(),
        target_device_id: target_device_id.to_owned(),
        ephemeral_pubkey_b64: URL_SAFE_NO_PAD.encode(per_msg_salt),
        nonce_b64: URL_SAFE_NO_PAD.encode(nonce_bytes),
        ciphertext_b64: URL_SAFE_NO_PAD.encode(in_out),
        created_epoch_secs: now_epoch_secs,
    })
}

/// Authenticates and decrypts an [`EncryptedRelayEnvelope`] on the receiving paired device.
pub fn open_e2ee_relay_envelope(
    cluster_key_b64: &str,
    env: &EncryptedRelayEnvelope,
) -> Result<Vec<u8>> {
    use ring::aead::{Aad, Nonce};

    let salt = URL_SAFE_NO_PAD
        .decode(env.ephemeral_pubkey_b64.trim_end_matches('='))
        .map_err(|_| anyhow::anyhow!("invalid base64url envelope salt"))?;
    let raw_nonce = URL_SAFE_NO_PAD
        .decode(env.nonce_b64.trim_end_matches('='))
        .map_err(|_| anyhow::anyhow!("invalid base64url nonce"))?;
    let nonce_arr: [u8; 12] = raw_nonce
        .try_into()
        .map_err(|_| anyhow::anyhow!("ChaCha20-Poly1305 nonce must be 12 bytes"))?;
    let mut cipher_buf = URL_SAFE_NO_PAD
        .decode(env.ciphertext_b64.trim_end_matches('='))
        .map_err(|_| anyhow::anyhow!("invalid base64url ciphertext"))?;

    let key = derive_relay_chacha_key(cluster_key_b64, &salt)?;
    let aad_str = format!("{}|{}", env.sender_device_id, env.target_device_id);
    let plain = key
        .open_in_place(
            Nonce::assume_unique_for_key(nonce_arr),
            Aad::from(aad_str.as_bytes()),
            &mut cipher_buf,
        )
        .map_err(|_| anyhow::anyhow!("E2EE AEAD authentication failed (tampered or wrong key)"))?;
    Ok(plain.to_vec())
}

/// Tamper-evident `ChaCha20-Poly1305` encrypted control-plane & history backup envelope.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncryptedBackupEnvelope {
    pub format: String,
    pub key_mode: String,
    pub kdf_salt_b64: String,
    pub exported_at_epoch_secs: u64,
    pub envelope: EncryptedRelayEnvelope,
}

fn derive_backup_root_key_b64(
    cluster_key_b64: &str,
    passphrase: Option<&str>,
    kdf_salt: &[u8],
) -> Result<(String, &'static str)> {
    if let Some(pw) = passphrase.map(str::trim).filter(|s| !s.is_empty()) {
        let mut derived = [0u8; 32];
        ring::pbkdf2::derive(
            ring::pbkdf2::PBKDF2_HMAC_SHA256,
            std::num::NonZeroU32::new(60_000).expect("non-zero"),
            kdf_salt,
            pw.as_bytes(),
            &mut derived,
        );
        Ok((URL_SAFE_NO_PAD.encode(derived), "passphrase-pbkdf2"))
    } else {
        Ok((cluster_key_b64.to_owned(), "cluster-e2ee"))
    }
}

/// Encrypts serialized backup bytes with `HKDF-SHA256` + `ChaCha20-Poly1305` AEAD, keyed either by
/// the cluster's 256-bit E2EE workspace key or an explicit user passphrase (`60,000`-round PBKDF2).
pub fn seal_encrypted_backup_bytes(
    plaintext: &[u8],
    cluster_key_b64: &str,
    passphrase: Option<&str>,
    now_epoch_secs: u64,
) -> Result<EncryptedBackupEnvelope> {
    let mut kdf_salt = [0u8; 16];
    getrandom::fill(&mut kdf_salt).map_err(|e| anyhow::anyhow!("RNG failure: {e}"))?;
    let (eff_key_b64, key_mode) = derive_backup_root_key_b64(cluster_key_b64, passphrase, &kdf_salt)?;
    let env = seal_e2ee_relay_envelope(
        &eff_key_b64,
        "mocon-backup-v1",
        key_mode,
        plaintext,
        now_epoch_secs,
    )?;
    Ok(EncryptedBackupEnvelope {
        format: "mocon-enc-backup-v1".to_owned(),
        key_mode: key_mode.to_owned(),
        kdf_salt_b64: URL_SAFE_NO_PAD.encode(kdf_salt),
        exported_at_epoch_secs: now_epoch_secs,
        envelope: env,
    })
}

/// Authenticates and decrypts an [`EncryptedBackupEnvelope`].
pub fn open_encrypted_backup_bytes(
    enc: &EncryptedBackupEnvelope,
    cluster_key_b64: &str,
    passphrase: Option<&str>,
) -> Result<Vec<u8>> {
    ensure!(
        enc.format == "mocon-enc-backup-v1",
        "unsupported encrypted backup format '{}'",
        enc.format
    );
    let kdf_salt = URL_SAFE_NO_PAD
        .decode(enc.kdf_salt_b64.trim_end_matches('='))
        .map_err(|_| anyhow::anyhow!("invalid kdf_salt_b64 in encrypted backup"))?;
    let (eff_key_b64, _) = derive_backup_root_key_b64(cluster_key_b64, passphrase, &kdf_salt)?;
    open_e2ee_relay_envelope(&eff_key_b64, &enc.envelope)
}

fn random_token(prefix: &str, byte_len: usize) -> Result<String> {
    let mut buf = vec![0u8; byte_len];
    getrandom::fill(&mut buf).map_err(|e| anyhow::anyhow!("RNG failure: {e}"))?;
    Ok(format!("{prefix}_{}", URL_SAFE_NO_PAD.encode(&buf)))
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

pub fn random_hex32() -> String {
    let mut bytes = [0u8; 16];
    if getrandom::fill(&mut bytes).is_err() {
        return sha256_hex(b"mocon-fallback-random-hex32")[..32].to_owned();
    }
    let mut out = String::with_capacity(32);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Classification of discovered local & virtual overlay network interfaces.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredInterfaceEndpoint {
    pub interface_name: String,
    pub kind: &'static str,
    pub https_url: String,
}

/// Classification of an IPv4 interface into LAN, Tailscale, EasyTier, ZeroTier, WireGuard, or Public.
pub fn classify_interface_kind(iface_name: &str, v4: std::net::Ipv4Addr) -> &'static str {
    let lower_name = iface_name.to_ascii_lowercase();
    let oct = v4.octets();
    if lower_name.contains("easytier") || lower_name.contains("etun") {
        "easytier-mesh"
    } else if (oct[0] == 100 && (64..=127).contains(&oct[1]))
        || lower_name.contains("tailscale")
        || lower_name.contains("utun")
    {
        "tailscale-mesh"
    } else if lower_name.contains("zt") || lower_name.contains("zerotier") {
        "zerotier-mesh"
    } else if lower_name.contains("wg") || lower_name.contains("wireguard") {
        "wireguard-mesh"
    } else if v4.is_private() {
        "lan-direct"
    } else {
        "public-ipv4"
    }
}

/// Scans active OS network interfaces (`if-addrs`) to auto-discover LAN and
/// Tailscale / EasyTier / ZeroTier / WireGuard mesh endpoints without manual IP typing.
pub fn discover_local_and_mesh_interfaces(port: u16) -> Vec<DiscoveredInterfaceEndpoint> {
    let Ok(ifaces) = if_addrs::get_if_addrs() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for iface in ifaces {
        if iface.is_loopback() {
            continue;
        }
        let ip = iface.ip();
        match ip {
            IpAddr::V4(v4) => {
                if v4.is_link_local() {
                    continue;
                }
                let kind = classify_interface_kind(&iface.name, v4);
                out.push(DiscoveredInterfaceEndpoint {
                    interface_name: iface.name,
                    kind,
                    https_url: format!("https://{v4}:{port}/"),
                });
            }
            IpAddr::V6(_) => {}
        }
    }
    out
}

/// Remote peer node auto-discovered across a Tailscale or EasyTier virtual overlay mesh.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredMeshPeer {
    pub peer_hostname: String,
    pub mesh_kind: String,
    pub ipv4: String,
    pub online: bool,
    pub candidate_hub_url: String,
}

/// Deterministically parses `tailscale status --json` output into candidate BYOC mesh peer endpoints.
pub fn parse_tailscale_status_json(raw_json: &str, default_port: u16) -> Result<Vec<DiscoveredMeshPeer>> {
    let root: Value = serde_json::from_str(raw_json)
        .map_err(|e| anyhow::anyhow!("invalid tailscale status JSON: {e}"))?;
    let mut peers = Vec::new();
    if let Some(peer_map) = root.get("Peer").and_then(Value::as_object) {
        for (_key, entry) in peer_map {
            let hostname = entry
                .get("HostName")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .or_else(|| {
                    entry
                        .get("DNSName")
                        .and_then(Value::as_str)
                        .and_then(|d| d.split('.').next())
                })
                .unwrap_or("tailscale-peer")
                .to_owned();
            let online = entry
                .get("Online")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if let Some(ips) = entry.get("TailscaleIPs").and_then(Value::as_array) {
                for ip_val in ips {
                    if let Some(ip_str) = ip_val.as_str()
                        && ip_str.parse::<std::net::Ipv4Addr>().is_ok()
                    {
                        peers.push(DiscoveredMeshPeer {
                            peer_hostname: hostname.clone(),
                            mesh_kind: "tailscale-mesh".to_owned(),
                            ipv4: ip_str.to_owned(),
                            online,
                            candidate_hub_url: format!("https://{ip_str}:{default_port}"),
                        });
                    }
                }
            }
        }
    }
    peers.sort_by(|a, b| {
        a.peer_hostname
            .cmp(&b.peer_hostname)
            .then_with(|| a.ipv4.cmp(&b.ipv4))
    });
    Ok(peers)
}

/// Deterministically parses `easytier-cli peer -o json` output into candidate BYOC mesh peer endpoints.
pub fn parse_easytier_peers_json(raw_json: &str, default_port: u16) -> Result<Vec<DiscoveredMeshPeer>> {
    let root: Value = serde_json::from_str(raw_json)
        .map_err(|e| anyhow::anyhow!("invalid easytier peer JSON: {e}"))?;
    let list = root
        .as_array()
        .or_else(|| root.get("peers").and_then(Value::as_array));
    let mut peers = Vec::new();
    if let Some(items) = list {
        for item in items {
            let raw_ip = item
                .get("ipv4")
                .or_else(|| item.get("cidr"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let ipv4_str = raw_ip.split('/').next().unwrap_or("").trim();
            if ipv4_str.is_empty() || ipv4_str.parse::<std::net::Ipv4Addr>().is_err() {
                continue;
            }
            let hostname = item
                .get("hostname")
                .or_else(|| item.get("host_name"))
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("easytier-peer")
                .to_owned();
            let cost = item.get("cost").and_then(Value::as_str).unwrap_or("p2p");
            peers.push(DiscoveredMeshPeer {
                peer_hostname: hostname,
                mesh_kind: "easytier-mesh".to_owned(),
                ipv4: ipv4_str.to_owned(),
                online: cost != "offline",
                candidate_hub_url: format!("https://{ipv4_str}:{default_port}"),
            });
        }
    }
    peers.sort_by(|a, b| {
        a.peer_hostname
            .cmp(&b.peer_hostname)
            .then_with(|| a.ipv4.cmp(&b.ipv4))
    });
    Ok(peers)
}

/// Queries local `tailscale status --json` and `easytier-cli peer -o json` (when installed)
/// to auto-discover cross-subnet BYOC peers without central accounts or manual IP entry.
pub fn discover_overlay_mesh_peers(default_port: u16) -> Vec<DiscoveredMeshPeer> {
    let mut combined = Vec::new();
    let mut ts_cmd = std::process::Command::new("tailscale");
    ts_cmd.args(["status", "--json"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        ts_cmd.creation_flags(0x0800_0000);
    }
    if let Ok(out) = ts_cmd.output()
        && out.status.success()
        && let Ok(txt) = String::from_utf8(out.stdout)
        && let Ok(parsed) = parse_tailscale_status_json(&txt, default_port)
    {
        combined.extend(parsed);
    }

    let mut et_cmd = std::process::Command::new("easytier-cli");
    et_cmd.args(["peer", "-o", "json"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        et_cmd.creation_flags(0x0800_0000);
    }
    if let Ok(out) = et_cmd.output()
        && out.status.success()
        && let Ok(txt) = String::from_utf8(out.stdout)
        && let Ok(parsed) = parse_easytier_peers_json(&txt, default_port)
    {
        combined.extend(parsed);
    }
    combined
}

/// First-party `TransportAdapterSlot` plugin publishing LAN & Tailscale/ZeroTier mesh routes.
#[derive(Clone)]
pub struct LanAndMeshTransportPlugin {
    port: u16,
}

impl LanAndMeshTransportPlugin {
    pub fn new(port: u16) -> Self {
        Self { port }
    }
}

impl MoconPlugin for LanAndMeshTransportPlugin {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: "fabric-lan-mesh-discovery".to_owned(),
            title: "LAN & Tailscale/ZeroTier Mesh Auto-Discovery".to_owned(),
            version: "0.1.0".to_owned(),
            tier: PluginTier::NativeRust,
            permissions: BTreeSet::from(["net:inspect-interfaces".to_owned()]),
        }
    }

    fn register(&self, scope: &mut PluginScope<'_>) -> Result<()> {
        let discovered = discover_local_and_mesh_interfaces(self.port);
        scope.register_capability("fabric.transport.mesh-discovery", 1, BTreeMap::new())?;
        scope.register_ui_contribution(
            "console.pool",
            "LAN & Mesh Network Routes",
            json!({
                "port": self.port,
                "routes_detected": discovered.len(),
                "endpoints": discovered,
            }),
        );
        Ok(())
    }
}

impl TransportAdapterPlugin for LanAndMeshTransportPlugin {
    fn adapter_name(&self) -> &str {
        "lan-tailscale-zerotier"
    }

    fn discover_https_endpoints(&self) -> Result<Vec<String>> {
        Ok(discover_local_and_mesh_interfaces(self.port)
            .into_iter()
            .map(|e| e.https_url)
            .collect())
    }
}

/// Configured external ingress tunnel (`TransportAdapterSlot`: Cloudflare Tunnel, FRP, WireGuard Ingress, or Custom HTTPS).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalTunnelEndpoint {
    pub tunnel_id: String,
    pub provider: String,
    pub public_https_url: String,
    #[serde(default = "default_tunnel_enabled")]
    pub enabled: bool,
}

fn default_tunnel_enabled() -> bool {
    true
}

/// Pluggable `TransportAdapterSlot` connector managing Cloudflare Tunnel (`cloudflared`),
/// FRP (`frpc`), and custom reverse-proxy public HTTPS endpoints for cross-NAT mobile & cluster access.
#[derive(Clone, Default)]
pub struct ExternalTunnelTransportPlugin {
    tunnels: std::sync::Arc<std::sync::Mutex<BTreeMap<String, ExternalTunnelEndpoint>>>,
}

impl ExternalTunnelTransportPlugin {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn upsert_tunnel(&self, mut ep: ExternalTunnelEndpoint) -> Result<ExternalTunnelEndpoint> {
        ensure!(!ep.tunnel_id.trim().is_empty(), "tunnel_id cannot be empty");
        ensure!(
            ep.public_https_url.starts_with("https://")
                || ep.public_https_url.starts_with("http://"),
            "public_https_url must start with https:// or http://"
        );
        ep.public_https_url = ep.public_https_url.trim_end_matches('/').to_owned();
        let mut guard = self.tunnels.lock().expect("tunnels lock");
        guard.insert(ep.tunnel_id.clone(), ep.clone());
        Ok(ep)
    }

    pub fn remove_tunnel(&self, tunnel_id: &str) -> bool {
        let mut guard = self.tunnels.lock().expect("tunnels lock");
        guard.remove(tunnel_id).is_some()
    }

    pub fn list_tunnels(&self) -> Vec<ExternalTunnelEndpoint> {
        let guard = self.tunnels.lock().expect("tunnels lock");
        guard.values().cloned().collect()
    }
}

impl MoconPlugin for ExternalTunnelTransportPlugin {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: "fabric-external-tunnels".to_owned(),
            title: "Cloudflare Tunnel & FRP Ingress Transport Adapter".to_owned(),
            version: "0.1.0".to_owned(),
            tier: PluginTier::NativeRust,
            permissions: BTreeSet::from(["net:ingress:tunnel".to_owned()]),
        }
    }

    fn register(&self, scope: &mut PluginScope<'_>) -> Result<()> {
        scope.register_capability("fabric.transport.external-tunnels", 1, BTreeMap::new())?;
        scope.register_ui_contribution(
            "console.pool",
            "Cloudflare Tunnel & FRP Cross-NAT Connectors",
            json!({
                "providers": ["cloudflare-tunnel", "frp-adapter", "wireguard-gateway", "custom-https"]
            }),
        );
        Ok(())
    }
}

impl TransportAdapterPlugin for ExternalTunnelTransportPlugin {
    fn adapter_name(&self) -> &str {
        "cloudflare-frp-tunnel-adapter"
    }

    fn discover_https_endpoints(&self) -> Result<Vec<String>> {
        Ok(self
            .list_tunnels()
            .into_iter()
            .filter(|t| t.enabled)
            .map(|t| t.public_https_url)
            .collect())
    }
}

/// WebRTC ICE / STUN / TURN server descriptor returned to paired devices for P2P DataChannel negotiation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IceServerDescriptor {
    pub urls: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub credential: Option<String>,
}

/// Ephemeral WebRTC SDP Offer / Answer / ICE Candidate signaling frame routed between paired devices.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebRtcSignalMessage {
    pub signal_id: String,
    pub sender_device_id: String,
    pub target_device_id: String,
    /// `"offer"`, `"answer"`, or `"ice-candidate"`.
    pub signal_kind: String,
    pub payload: serde_json::Value,
    pub created_epoch_secs: u64,
}

/// Generates W3C WebRTC `RTCIceServer` entries including public STUN + RFC 5389 / `coturn`
/// time-limited `HMAC-SHA1` ephemeral TURN credentials (`username = "{expires}:{device_id}"`).
pub fn generate_webrtc_ice_servers(
    turn_urls: &[String],
    turn_shared_secret: Option<&str>,
    device_id: &str,
    now_epoch_secs: u64,
    ttl_secs: u64,
) -> Vec<IceServerDescriptor> {
    use base64::engine::general_purpose::STANDARD;
    let mut servers = vec![IceServerDescriptor {
        urls: vec![
            "stun:stun.cloudflare.com:3478".to_owned(),
            "stun:stun.l.google.com:19302".to_owned(),
        ],
        username: None,
        credential: None,
    }];

    if !turn_urls.is_empty()
        && let Some(secret) = turn_shared_secret
        && !secret.trim().is_empty()
    {
        let expires = now_epoch_secs.saturating_add(ttl_secs.max(60));
        let username = format!("{expires}:{device_id}");
        let key = ring::hmac::Key::new(
            ring::hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY,
            secret.as_bytes(),
        );
        let tag = ring::hmac::sign(&key, username.as_bytes());
        let credential = STANDARD.encode(tag.as_ref());
        servers.push(IceServerDescriptor {
            urls: turn_urls.to_vec(),
            username: Some(username),
            credential: Some(credential),
        });
    }
    servers
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_time_invite_pairs_authenticates_and_revokes_cleanly() -> Result<()> {
        let mut graph = DeviceGraph::new();
        let invite = graph.create_invite(
            "home-cluster",
            "sha256:abcdef012345",
            vec!["https://192.168.1.50:9443/".into()],
            1_000,
            300,
        )?;

        let caps = BTreeSet::from(["sensor.camera".to_owned(), "model.nano".to_owned()]);
        let (dev, cred) = graph.complete_pairing(
            &invite.invite_code,
            "Wei's Android Phone",
            DeviceRole::MobileAndroid,
            caps.clone(),
            DeviceRoutes::default(),
            1_100,
        )?;
        assert!(dev.supports_all(&caps));

        // Replay of one-time invite MUST fail
        assert!(
            graph
                .complete_pairing(
                    &invite.invite_code,
                    "Attacker",
                    DeviceRole::Desktop,
                    BTreeSet::new(),
                    DeviceRoutes::default(),
                    1_105
                )
                .is_err()
        );

        // Constant-time bearer authentication succeeds before revocation
        assert!(
            graph
                .authenticate_device(&cred.device_bearer_token, 1_200)
                .is_some()
        );

        // Revocation immediately blocks future auth and capability handoffs
        let revoked = graph.revoke_device(&dev.device_id)?;
        assert!(!revoked.supports_all(&caps));
        assert!(
            graph
                .authenticate_device(&cred.device_bearer_token, 1_210)
                .is_none()
        );
        Ok(())
    }
}

/// Default local OS-native IPC URI (`pipe://\\.\pipe\agentex-hub` on Windows,
/// `unix://<data_dir>/agentex.sock` on Unix) when running in Zero-Inbound-Port mode.
pub fn default_local_ipc_uri(data_dir: &std::path::Path) -> String {
    if let Ok(v) = std::env::var("AGENTEX_IPC").or_else(|_| std::env::var("MOCON_IPC")) {
        let t = v.trim();
        if !t.is_empty() {
            if t.starts_with("pipe://") || t.starts_with("unix://") {
                return t.to_owned();
            }
            if t.starts_with(r"\\.\pipe\") {
                return format!("pipe://{t}");
            }
            return format!("unix://{t}");
        }
    }
    if cfg!(windows) {
        let _ = data_dir;
        r"pipe://\\.\pipe\agentex-hub".to_owned()
    } else {
        format!("unix://{}", data_dir.join("agentex.sock").display())
    }
}

/// Minimal HTTP/1.1-over-IPC (Unix Domain Socket or Windows Named Pipe) JSON request helper
/// for lightweight CLI / TUI callers that do not pull in `hyper`.
pub async fn ipc_raw_http_json(
    ipc_uri: &str,
    http_method: &str,
    path: &str,
    json_body: Option<&serde_json::Value>,
) -> Result<serde_json::Value> {
    use anyhow::Context as _;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let body_bytes = match json_body {
        Some(v) => serde_json::to_vec(v)?,
        None => Vec::new(),
    };
    let req_head = if json_body.is_some() {
        format!(
            "{http_method} {path} HTTP/1.1\r\nHost: agentex.ipc\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body_bytes.len()
        )
    } else {
        format!(
            "{http_method} {path} HTTP/1.1\r\nHost: agentex.ipc\r\nConnection: close\r\n\r\n"
        )
    };

    let mut raw_resp = Vec::new();
    #[cfg(windows)]
    {
        let pipe_name = ipc_uri
            .strip_prefix("pipe://")
            .unwrap_or(ipc_uri)
            .to_owned();
        if !pipe_name.starts_with(r"\\.\pipe\") {
            bail!("expected Windows Named Pipe path ('\\\\.\\pipe\\...'), got '{ipc_uri}'");
        }
        let mut client = {
            let mut opened = None;
            for attempt in 0..40 {
                match tokio::net::windows::named_pipe::ClientOptions::new().open(&pipe_name) {
                    Ok(c) => {
                        opened = Some(c);
                        break;
                    }
                    Err(e) if matches!(e.raw_os_error(), Some(231) | Some(2)) && attempt < 39 => {
                        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                    }
                    Err(e) => {
                        return Err(e).with_context(|| {
                            format!("unable to open Windows Named Pipe '{pipe_name}'")
                        });
                    }
                }
            }
            opened.with_context(|| format!("timed out opening Named Pipe '{pipe_name}'"))?
        };
        client.write_all(req_head.as_bytes()).await?;
        if !body_bytes.is_empty() {
            client.write_all(&body_bytes).await?;
        }
        client.flush().await?;
        client.read_to_end(&mut raw_resp).await?;
    }

    #[cfg(unix)]
    {
        let sock_path = ipc_uri.strip_prefix("unix://").unwrap_or(ipc_uri);
        let mut stream = tokio::net::UnixStream::connect(sock_path)
            .await
            .with_context(|| format!("unable to connect to UDS '{sock_path}'"))?;
        stream.write_all(req_head.as_bytes()).await?;
        if !body_bytes.is_empty() {
            stream.write_all(&body_bytes).await?;
        }
        stream.flush().await?;
        stream.read_to_end(&mut raw_resp).await?;
    }

    let split_pos = raw_resp
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .context("malformed HTTP/1.1 response over local IPC")?;
    let headers_str = String::from_utf8_lossy(&raw_resp[..split_pos]);
    let body_slice = &raw_resp[split_pos + 4..];

    let decoded_body = if headers_str
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        decode_chunked_http_body(body_slice)
    } else {
        body_slice.to_vec()
    };
    serde_json::from_slice(&decoded_body).context("failed to parse JSON response over local IPC")
}

fn decode_chunked_http_body(mut src: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    while let Some(line_end) = src.windows(2).position(|w| w == b"\r\n") {
        let size_hex = String::from_utf8_lossy(&src[..line_end]);
        let size_clean = size_hex.split(';').next().unwrap_or("").trim();
        let Ok(chunk_len) = usize::from_str_radix(size_clean, 16) else {
            break;
        };
        src = &src[line_end + 2..];
        if chunk_len == 0 || src.len() < chunk_len {
            break;
        }
        out.extend_from_slice(&src[..chunk_len]);
        src = &src[chunk_len..];
        if src.starts_with(b"\r\n") {
            src = &src[2..];
        }
    }
    out
}
