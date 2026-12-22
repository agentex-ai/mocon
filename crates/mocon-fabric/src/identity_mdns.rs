//! Cryptographic X.509 Hub Identity Pinning (`rcgen`), Scannable SVG & Terminal QR Codes (`qrcode`),
//! and Zero-Config LAN mDNS / DNS-SD (`_mocon-byoc._tcp.local.`) Service Discovery (`mdns-sd`).

use anyhow::{Context, Result};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use qrcode::{Color, QrCode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, net::SocketAddr, time::Duration};

pub const BYOC_MDNS_SERVICE: &str = "_mocon-byoc._tcp.local.";

/// Self-signed X.509 ECDSA P-256 certificate & SHA-256 DER fingerprint pinning a Mocon BYOC Hub.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubTlsIdentity {
    pub cert_der_b64: String,
    pub key_der_b64: String,
    pub sha256_fingerprint: String,
}

impl HubTlsIdentity {
    /// Generates a fresh ECDSA P-256 self-signed X.509 certificate covering `subject_alt_names`
    /// and computes its canonical `sha256:<64-hex>` DER fingerprint for invite pinning.
    pub fn generate_self_signed(mut subject_alt_names: Vec<String>) -> Result<Self> {
        if !subject_alt_names.iter().any(|s| s == "localhost") {
            subject_alt_names.push("localhost".to_owned());
        }
        if !subject_alt_names.iter().any(|s| s == "127.0.0.1") {
            subject_alt_names.push("127.0.0.1".to_owned());
        }
        let certified = rcgen::generate_simple_self_signed(subject_alt_names)
            .context("failed to generate self-signed X.509 hub certificate")?;
        let der_bytes: &[u8] = certified.cert.der().as_ref();
        let digest = Sha256::digest(der_bytes);
        let mut hex_fp = String::with_capacity(64);
        for b in digest {
            use std::fmt::Write as _;
            let _ = write!(&mut hex_fp, "{b:02x}");
        }
        Ok(Self {
            cert_der_b64: STANDARD.encode(der_bytes),
            key_der_b64: STANDARD.encode(certified.signing_key.serialize_der()),
            sha256_fingerprint: format!("sha256:{hex_fp}"),
        })
    }
}

/// Renders a `mocon://pair?...` URI into both:
/// 1. Compact half-block UTF-8 Unicode art (`qr_unicode`) for `mocon-tui` & SSH terminals
/// 2. Crisp vector `<svg>` (`qr_svg`) for Web Console & Desktop Tray HUD pairing modals
pub fn render_pairing_qr(uri: &str) -> Result<(String, String)> {
    let qr = QrCode::new(uri.as_bytes()).context("failed to encode pairing QR payload")?;
    let w = qr.width();
    let quiet = 2usize;
    let total = w + quiet * 2;

    let is_dark = |x: usize, y: usize| -> bool {
        if x < quiet || y < quiet || x >= quiet + w || y >= quiet + w {
            false
        } else {
            qr[(x - quiet, y - quiet)] == Color::Dark
        }
    };

    // 1. Half-block Unicode (`▀`, `▄`, `█`, ` `)
    let mut unicode = String::new();
    let mut y = 0;
    while y < total {
        for x in 0..total {
            let top = is_dark(x, y);
            let bot = if y + 1 < total { is_dark(x, y + 1) } else { false };
            let ch = match (top, bot) {
                (true, true) => '█',
                (true, false) => '▀',
                (false, true) => '▄',
                (false, false) => ' ',
            };
            unicode.push(ch);
        }
        unicode.push('\n');
        y += 2;
    }

    // 2. Vector SVG path
    let mut path_d = String::new();
    for py in 0..total {
        for px in 0..total {
            if is_dark(px, py) {
                use std::fmt::Write as _;
                let _ = write!(&mut path_d, "M{px},{py}h1v1h-1z");
            }
        }
    }
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {total} {total}\" shape-rendering=\"crispEdges\">\
         <rect width=\"{total}\" height=\"{total}\" fill=\"#08130f\"/>\
         <path d=\"{path_d}\" fill=\"#7be0a7\"/>\
         </svg>"
    );

    Ok((unicode, svg))
}

/// Discovered Mocon BYOC Hub or AI Box advertised via LAN mDNS / DNS-SD.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveredMdnsHub {
    pub instance_name: String,
    pub cluster_id: String,
    pub cert_fingerprint: String,
    pub endpoints: Vec<String>,
}

/// RAII handle keeping `_mocon-byoc._tcp.local.` advertised on LAN until dropped.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub struct MdnsByocAnnouncement {
    daemon: mdns_sd::ServiceDaemon,
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
impl MdnsByocAnnouncement {
    pub fn start(
        address: SocketAddr,
        cluster_id: &str,
        cert_fingerprint: &str,
    ) -> Result<Self> {
        Self::start_with_scheme(address, cluster_id, cert_fingerprint, "http")
    }

    pub fn start_with_scheme(
        address: SocketAddr,
        cluster_id: &str,
        cert_fingerprint: &str,
        scheme: &str,
    ) -> Result<Self> {
        use mdns_sd::{IfKind, ServiceDaemon, ServiceInfo};

        let daemon = ServiceDaemon::new().context("failed to initialize mDNS ServiceDaemon")?;
        if !address.ip().is_unspecified() {
            let _ = daemon.disable_interface(IfKind::All);
            let _ = daemon.enable_interface(IfKind::Addr(address.ip()));
        }

        let short_fp: String = cert_fingerprint
            .strip_prefix("sha256:")
            .unwrap_or(cert_fingerprint)
            .chars()
            .take(12)
            .collect();
        let instance = format!("mocon-{cluster_id}-{short_fp}");
        let host_name = format!("{instance}.local.");
        let mut props = HashMap::new();
        props.insert("cluster".to_owned(), cluster_id.to_owned());
        props.insert("fp".to_owned(), cert_fingerprint.to_owned());
        props.insert("scheme".to_owned(), scheme.to_owned());

        let info = if address.ip().is_unspecified() {
            ServiceInfo::new(
                BYOC_MDNS_SERVICE,
                &instance,
                &host_name,
                "",
                address.port(),
                Some(props),
            )
            .context("failed to build auto-address mDNS ServiceInfo")?
            .enable_addr_auto()
        } else {
            ServiceInfo::new(
                BYOC_MDNS_SERVICE,
                &instance,
                &host_name,
                address.ip(),
                address.port(),
                Some(props),
            )
            .context("failed to build mDNS ServiceInfo")?
        };
        daemon
            .register(info)
            .context("failed to register BYOC mDNS service")?;
        Ok(Self { daemon })
    }
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
impl Drop for MdnsByocAnnouncement {
    fn drop(&mut self) {
        let _ = self.daemon.shutdown();
    }
}

/// Browses `_mocon-byoc._tcp.local.` for up to `timeout` and returns discovered LAN BYOC hubs.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub async fn browse_mdns_byoc_hubs(
    timeout: Duration,
    include_loopback: bool,
) -> Vec<DiscoveredMdnsHub> {
    use mdns_sd::{IfKind, ServiceDaemon, ServiceEvent};

    let Ok(daemon) = ServiceDaemon::new() else {
        return Vec::new();
    };
    if include_loopback {
        let _ = daemon.enable_interface(IfKind::Addr(std::net::Ipv4Addr::LOCALHOST.into()));
    }
    let Ok(receiver) = daemon.browse(BYOC_MDNS_SERVICE) else {
        let _ = daemon.shutdown();
        return Vec::new();
    };

    let mut found: HashMap<String, DiscoveredMdnsHub> = HashMap::new();
    let _ = tokio::time::timeout(timeout, async {
        while let Ok(event) = receiver.recv_async().await {
            if let ServiceEvent::ServiceResolved(info) = event {
                let cluster_id = info
                    .get_property_val_str("cluster")
                    .unwrap_or("home-cluster")
                    .to_owned();
                let fp = info
                    .get_property_val_str("fp")
                    .unwrap_or_default()
                    .to_owned();
                let scheme = info
                    .get_property_val_str("scheme")
                    .filter(|s| *s == "https" || *s == "http")
                    .unwrap_or("http");
                let port = info.get_port();
                let mut endpoints: Vec<String> = info
                    .get_addresses_v4()
                    .iter()
                    .filter(|ip| !ip.is_unspecified())
                    .map(|ip| format!("{scheme}://{ip}:{port}"))
                    .collect();
                endpoints.sort();
                if !endpoints.is_empty() {
                    found.insert(
                        info.get_fullname().to_owned(),
                        DiscoveredMdnsHub {
                            instance_name: info.get_fullname().to_owned(),
                            cluster_id,
                            cert_fingerprint: fp,
                            endpoints,
                        },
                    );
                }
            }
        }
    })
    .await;

    let _ = daemon.shutdown();
    let mut out: Vec<DiscoveredMdnsHub> = found.into_values().collect();
    out.sort_by(|a, b| a.instance_name.cmp(&b.instance_name));
    out
}

#[cfg(any(target_os = "ios", target_os = "android"))]
pub async fn browse_mdns_byoc_hubs(
    _timeout: Duration,
    _include_loopback: bool,
) -> Vec<DiscoveredMdnsHub> {
    Vec::new()
}

/// Automatic Zero-URL LAN Hub resolver: tries `_mocon-byoc._tcp.local.` mDNS first,
/// then falls back to a fast concurrent `/24` private subnet TCP probe on port `9443`
/// when a router or Wi-Fi AP blocks UDP `5353` multicast.
pub async fn auto_discover_lan_byoc_endpoints(
    mdns_timeout: Duration,
    include_loopback: bool,
) -> Vec<String> {
    let mdns = browse_mdns_byoc_hubs(mdns_timeout, include_loopback).await;
    let mut urls: Vec<String> = mdns.into_iter().flat_map(|h| h.endpoints).collect();
    if !urls.is_empty() {
        urls.dedup();
        return urls;
    }

    let Ok(ifaces) = if_addrs::get_if_addrs() else {
        return Vec::new();
    };
    let mut prefixes: Vec<[u8; 3]> = Vec::new();
    let mut local_ips: Vec<std::net::Ipv4Addr> = Vec::new();
    for iface in ifaces {
        if iface.is_loopback() {
            continue;
        }
        if let std::net::IpAddr::V4(v4) = iface.ip() {
            let oct = v4.octets();
            let is_priv = oct[0] == 10
                || (oct[0] == 172 && (16..=31).contains(&oct[1]))
                || (oct[0] == 192 && oct[1] == 168);
            if !is_priv {
                continue;
            }
            local_ips.push(v4);
            let p = [oct[0], oct[1], oct[2]];
            if !prefixes.contains(&p) {
                if oct[0] == 192 && oct[1] == 168 {
                    prefixes.insert(0, p);
                } else {
                    prefixes.push(p);
                }
            }
        }
    }
    if prefixes.is_empty() {
        return Vec::new();
    }

    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(64));
    let mut handles = Vec::new();
    for p in prefixes.into_iter().take(2) {
        for host in 1u8..=254u8 {
            let ip = std::net::Ipv4Addr::new(p[0], p[1], p[2], host);
            if local_ips.contains(&ip) {
                continue;
            }
            let sem_cl = sem.clone();
            handles.push(tokio::spawn(async move {
                let Ok(_permit) = sem_cl.acquire_owned().await else {
                    return None;
                };
                let target = SocketAddr::new(std::net::IpAddr::V4(ip), 9443);
                if tokio::time::timeout(
                    Duration::from_millis(240),
                    tokio::net::TcpStream::connect(target),
                )
                .await
                .is_ok_and(|r| r.is_ok())
                {
                    Some(format!("https://{ip}:9443"))
                } else {
                    None
                }
            }));
        }
    }
    let mut probed = Vec::new();
    for h in handles {
        if let Ok(Some(u)) = h.await {
            probed.push(u);
        }
    }
    probed.sort();
    probed.dedup();
    probed
}
