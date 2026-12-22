use super::{Settings, relay};
use anyhow::{Context, Result, ensure};
use axum::http::HeaderValue;
use axum_server::tls_rustls::RustlsConfig;
use rcgen::generate_simple_self_signed;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    net::{Ipv4Addr, SocketAddr, TcpListener, UdpSocket},
    path::{Path, PathBuf},
    time::Duration,
};
use url::Url;

pub(super) const URL_HEADER: &str = "mocon-lan";
pub(super) const PIN_HEADER: &str = "mocon-lan-pin";

pub(super) fn advertised(url: &str, fingerprint: &str) -> Option<relay::Site> {
    let site = relay::Site::advertised(url, fingerprint)?;
    match site.url.host() {
        Some(url::Host::Ipv4(ip))
            if ip.is_private() || ip.is_link_local() || cfg!(test) && ip.is_loopback() =>
        {
            Some(site)
        }
        _ => None,
    }
}

pub(super) struct Lan {
    pub listener: TcpListener,
    pub tls: RustlsConfig,
    pub site: Site,
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    announcement: Option<super::lan_discovery::Announcement>,
}

#[derive(Clone, Deserialize, Serialize)]
pub(super) struct Site {
    pub address: SocketAddr,
    pub fingerprint: String,
}

#[derive(Deserialize, Serialize)]
struct Identity {
    #[serde(alias = "ip")]
    name: String,
    cert: Vec<u8>,
    key: Vec<u8>,
}

fn lan_ip() -> Result<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    // UDP connect selects the local interface without sending any traffic.
    let default = socket
        .connect((Ipv4Addr::new(1, 1, 1, 1), 53))
        .ok()
        .and_then(|_| socket.local_addr().ok())
        .map(|local| local.ip());
    if_addrs::get_if_addrs()?
        .into_iter()
        .filter(|interface| interface.is_oper_up() && !interface.is_p2p())
        .filter_map(|interface| match interface.addr {
            if_addrs::IfAddr::V4(address)
                if (address.ip.is_private() || address.ip.is_link_local())
                    && !is_mesh(&interface.name, address.ip) =>
            {
                Some(address)
            }
            _ => None,
        })
        .max_by_key(|address| {
            (
                address.ip.is_private(),
                default == Some(std::net::IpAddr::V4(address.ip)),
                u32::from(address.netmask).count_ones(),
            )
        })
        .map(|address| address.ip)
        .context("没有可用的局域网 IPv4 地址")
}

fn is_mesh(name: &str, ip: Ipv4Addr) -> bool {
    let name = name.to_ascii_lowercase();
    let [first, second, ..] = ip.octets();
    if name.starts_with("tailscale") {
        return first == 100 && (64..=127).contains(&second);
    }
    ip.is_private()
        && (name.starts_with("zerotier")
            || name.strip_prefix("zt").is_some_and(|id| {
                id.len() == 8 && id.bytes().all(|byte| byte.is_ascii_alphanumeric())
            }))
}

fn mesh_ip() -> Result<Option<Ipv4Addr>> {
    // ponytail: use one existing IPv4 overlay. Add more candidates if multi-network demand warrants it.
    Ok(if_addrs::get_if_addrs()?
        .into_iter()
        .filter(|interface| interface.is_oper_up())
        .filter_map(|interface| match interface.ip() {
            std::net::IpAddr::V4(ip) if is_mesh(&interface.name, ip) => Some(ip),
            _ => None,
        })
        .min_by_key(|ip| (ip.octets()[0] != 100, *ip)))
}

impl Lan {
    pub async fn open(root: &Path, port: u16) -> Result<Self> {
        let local = Self::bind(root, lan_ip()?, port).await?;
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        return Ok(local.announce());
        #[cfg(any(target_os = "ios", target_os = "android"))]
        Ok(local)
    }

    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub(super) fn announce(mut self) -> Self {
        match super::lan_discovery::Announcement::start(self.site.address, &self.site.fingerprint) {
            Ok(announcement) => self.announcement = Some(announcement),
            Err(error) => eprintln!("无法广播 Mocon 局域网入口：{error:#}"),
        }
        self
    }

    pub(super) async fn bind(root: &Path, ip: Ipv4Addr, port: u16) -> Result<Self> {
        Self::bind_identity(root, ip, port, "lan-identity.json").await
    }

    pub(super) async fn mesh(root: &Path, port: u16) -> Result<Option<Self>> {
        let Some(ip) = mesh_ip()? else {
            return Ok(None);
        };
        Self::bind_identity(root, ip, port, "mesh-identity.json")
            .await
            .map(Some)
    }

    async fn bind_identity(root: &Path, ip: Ipv4Addr, port: u16, file: &str) -> Result<Self> {
        let listener = TcpListener::bind((ip, port)).context("无法监听家庭节点的设备入口")?;
        listener.set_nonblocking(true)?;
        let address = listener.local_addr()?;
        let (tls, fingerprint) =
            load_device_tls(root, file, &ip.to_string(), file == "lan-identity.json").await?;
        Ok(Self {
            listener,
            tls,
            site: Site {
                address,
                fingerprint,
            },
            #[cfg(not(any(target_os = "ios", target_os = "android")))]
            announcement: None,
        })
    }
}

impl Site {
    pub(super) fn remote(&self) -> relay::Site {
        relay::Site {
            url: Url::parse(&format!("https://{}/", self.address)).expect("valid socket address"),
            fingerprint: self.fingerprint.clone(),
        }
    }
}

pub(super) async fn device_tls(
    root: &Path,
    file: &str,
    name: &str,
) -> Result<(RustlsConfig, String)> {
    load_device_tls(root, file, name, false).await
}

async fn load_device_tls(
    root: &Path,
    file: &str,
    name: &str,
    keep_identity: bool,
) -> Result<(RustlsConfig, String)> {
    let file = root.join(file);
    let existing = match fs::read(&file) {
        Ok(raw) => Some(serde_json::from_slice::<Identity>(&raw).context("证书文件无法读取")?),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error).context("无法打开证书文件"),
    };
    let identity = match existing {
        Some(identity) if keep_identity || identity.name == name => identity,
        _ => {
            let generated = generate_simple_self_signed([name.to_owned()])?;
            let identity = Identity {
                name: name.into(),
                cert: generated.cert.der().to_vec(),
                key: generated.signing_key.serialize_der(),
            };
            crate::store::atomic_write(&file, &serde_json::to_vec(&identity)?)
                .context("无法保存证书")?;
            identity
        }
    };
    let fingerprint = format!("{:x}", Sha256::digest(&identity.cert));
    let tls = RustlsConfig::from_der(vec![identity.cert], identity.key).await?;
    Ok((tls, fingerprint))
}

#[derive(Deserialize)]
struct Invite {
    code: String,
    lan: Option<Site>,
    relay: Option<relay::Site>,
    mesh: Option<relay::Site>,
}

pub(crate) fn invite_phone(root: PathBuf, endpoint: Option<&str>) -> Result<()> {
    let prefer_lan = endpoint == Some("--local");
    let configure_relay = endpoint == Some("--relay");
    let configure_service = endpoint == Some("--remote");
    let use_mesh = endpoint == Some("--mesh");
    let access = match endpoint {
        None => super::DeviceAccess::Automatic,
        Some("--mesh") => super::DeviceAccess::Mesh,
        _ => super::DeviceAccess::Configured,
    };
    let choose_setup = || {
        if configure_service {
            relay::service_setup(&root)
        } else {
            configure_relay
                .then(|| super::pairing::prompt_link("粘贴中继配置链接后按 Enter： "))
                .transpose()
        }
    };
    let endpoint = endpoint
        .filter(|_| !prefer_lan && !configure_relay && !configure_service && !use_mesh)
        .map(Url::parse)
        .transpose()?;
    if let Some(endpoint) = &endpoint {
        ensure!(
            endpoint.scheme() == "https"
                && endpoint.has_host()
                && endpoint.username().is_empty()
                && endpoint.password().is_none()
                && endpoint.query().is_none()
                && endpoint.fragment().is_none(),
            "邀请使用完整的 HTTPS 家庭节点地址"
        );
    }
    let settings = Settings::load(&root, true)?;
    if endpoint.is_none() {
        // ponytail: claim the same port the node will serve on, so no background service is needed.
        match TcpListener::bind(settings.listen) {
            Ok(listener) => {
                let setup = choose_setup()?;
                return super::start(root, settings, listener, true, prefer_lan, access, setup);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AddrInUse => {}
            Err(error) => return Err(error).context("无法监听家庭节点的管理端口"),
        }
    }
    let authorization = settings.owner(&root, false)?;
    let setup = choose_setup()?;
    let invite = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            if let Some(setup) = setup {
                relay::enable_at(settings.listen, authorization.clone(), &setup).await?;
            }
            current_invite(settings.listen, authorization).await
        })?;
    ensure!(
        !use_mesh || invite.mesh.is_some() || invite.relay.is_some(),
        "当前家庭节点仅提供局域网连接。启用现有组网后重新启动家庭节点。"
    );
    print_invite(
        &invite.code,
        invite.lan.as_ref(),
        endpoint,
        invite
            .relay
            .as_ref()
            .or(invite.mesh.as_ref())
            .filter(|_| !prefer_lan),
        prefer_lan,
    )
}

async fn current_invite(address: SocketAddr, authorization: HeaderValue) -> Result<Invite> {
    let response = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(4))
        .build()?
        .post(format!("http://{address}/v1/devices/invite"))
        .header("authorization", authorization)
        .send()
        .await
        .context("无法连接家庭节点")?;
    crate::run::portable::read_reply(response, 4096).await
}

pub(super) fn print_invite(
    code: &str,
    site: Option<&Site>,
    endpoint: Option<Url>,
    remote: Option<&relay::Site>,
    local_only: bool,
) -> Result<()> {
    let mut link = invite_link(code, site, endpoint, remote)?;
    if local_only {
        link.query_pairs_mut().append_pair("local", "1");
    }
    let qr = qrcode::QrCode::new(link.as_str())?;
    let rendered = qr.render::<qrcode::render::unicode::Dense1x2>().build();
    println!(
        "{rendered}\n{link}\n手机扫码，或将链接粘贴到桌面的「共享工作区」。无界面执行节点首次运行 mocon --worker 时也可粘贴。邀请五分钟内有效，可使用一次。"
    );
    Ok(())
}

pub(super) fn invite_link(
    code: &str,
    site: Option<&Site>,
    endpoint: Option<Url>,
    remote: Option<&relay::Site>,
) -> Result<Url> {
    let include_lan = endpoint.is_none() && remote.is_some();
    let there = endpoint
        .or_else(|| remote.map(|remote| remote.url.clone()))
        .or_else(|| site.and_then(|site| Url::parse(&format!("https://{}/", site.address)).ok()))
        .context(
            "当前家庭节点未开放设备连接。请停止节点后运行 mocon --connect，或指定已有的 HTTPS 地址",
        )?;
    let mut link = Url::parse("mocon://pair")?;
    {
        let mut query = link.query_pairs_mut();
        query
            .append_pair("home", there.as_str())
            .append_pair("code", code);
        if let Some(remote) = remote.filter(|remote| remote.url == there) {
            query.append_pair("pin", &remote.fingerprint);
            if include_lan && let Some(site) = site {
                let direct = format!("https://{}/", site.address);
                if direct != there.as_str() {
                    query
                        .append_pair("lan", &direct)
                        .append_pair("lan_pin", &site.fingerprint);
                }
            }
        } else if let Some(site) = site
            && there.host_str() == Some(site.address.ip().to_string().as_str())
            && there.port_or_known_default() == Some(site.address.port())
        {
            query.append_pair("pin", &site.fingerprint);
        }
    }
    Ok(link)
}

#[cfg(test)]
#[tokio::test]
async fn pairing_on_pinned_tls_uses_device_auth_and_reuses_the_certificate() -> Result<()> {
    use super::{Host, pairing, serve};
    use axum::http::StatusCode;
    use reqwest::Method;
    use tokio::sync::oneshot;

    let root = tempfile::tempdir()?;
    let first = Lan::bind(root.path(), Ipv4Addr::LOCALHOST, 0).await?;
    let site = first.site.clone();
    drop(first);
    let lan = Lan::bind(root.path(), Ipv4Addr::LOCALHOST, 0).await?;
    assert_eq!(site.fingerprint, lan.site.fingerprint);
    let authority = lan.site.address;
    let identity: Identity =
        serde_json::from_slice(&fs::read(root.path().join("lan-identity.json"))?)?;
    let local_listener = TcpListener::bind("127.0.0.1:0")?;
    local_listener.set_nonblocking(true)?;
    let local = local_listener.local_addr()?;
    assert_eq!(
        TcpListener::bind(local).unwrap_err().kind(),
        std::io::ErrorKind::AddrInUse
    );
    let phone = format!("https://{authority}");
    let (stop, stopped) = oneshot::channel();
    let admin = "authority-secret-for-lan-integration-tests";
    let authorization = HeaderValue::from_str(&format!("Bearer {admin}"))?;
    let host = tokio::spawn(serve(
        tokio::net::TcpListener::from_std(local_listener)?,
        authorization.clone(),
        Host::open(root.path().to_owned())?,
        Some(lan),
        None,
        async {
            let _ = stopped.await;
        },
    ));
    let local_api = reqwest::Client::builder().no_proxy().build()?;
    let first_invite = current_invite(local, authorization.clone()).await?;
    let invite = current_invite(local, authorization).await?;
    assert_ne!(first_invite.code, invite.code);
    assert_eq!(invite.lan.as_ref().unwrap().fingerprint, site.fingerprint);
    let unpinned = local_api
        .post(format!("{phone}/v1/pair"))
        .json(&serde_json::json!({"name":"Test phone","code":invite.code}))
        .send()
        .await;
    assert!(unpinned.is_err());
    let trusted = reqwest::Client::builder()
        .no_proxy()
        .tls_built_in_root_certs(false)
        .add_root_certificate(reqwest::Certificate::from_der(&identity.cert)?)
        .build()?;
    assert_eq!(
        trusted
            .get(format!("{phone}/v1/capabilities"))
            .bearer_auth(admin)
            .send()
            .await?
            .status(),
        StatusCode::FORBIDDEN
    );
    let cli = tempfile::tempdir()?;
    let target = invite.lan.as_ref().unwrap();
    let wrong_site = Site {
        address: target.address,
        fingerprint: "00".repeat(32),
    };
    let wrong = invite_link(&invite.code, Some(&wrong_site), None, None)?;
    assert!(
        pairing::pair(cli.path(), wrong.as_str(), "Test PC")
            .await
            .is_err()
    );
    assert!(pairing::saved_connection(cli.path()).is_err());
    let link = invite_link(&invite.code, Some(target), None, None)?;
    let id = pairing::pair(cli.path(), link.as_str(), "Test PC").await?;
    assert_eq!(id.len(), 32);
    let replay = pairing::pair(cli.path(), link.as_str(), "Test PC")
        .await
        .unwrap_err();
    assert_eq!(
        replay
            .downcast_ref::<reqwest::Error>()
            .and_then(reqwest::Error::status),
        Some(StatusCode::CONFLICT)
    );
    let paired = pairing::saved_connection(cli.path())?;
    assert_eq!(
        paired
            .send(Method::GET, "v1/capabilities", |request| request)
            .await?
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        paired
            .send(Method::GET, "v1/devices", |request| request)
            .await?
            .status(),
        StatusCode::FORBIDDEN
    );
    stop.send(()).unwrap();
    host.await??;
    Ok(())
}

#[cfg(test)]
#[tokio::test]
async fn existing_mesh_supports_the_same_invitation_and_device_credentials() -> Result<()> {
    use super::{DeviceConnections, Host, pairing, serve_with_client};
    use axum::http::StatusCode;
    use reqwest::Method;
    use tokio::sync::oneshot;

    assert!(is_mesh("Tailscale", "100.64.0.1".parse()?));
    assert!(is_mesh("zt123456ab", "10.30.1.2".parse()?));
    assert!(is_mesh("ZeroTier One", "192.168.190.3".parse()?));
    assert!(!is_mesh("Ethernet", "100.64.0.1".parse()?));
    assert!(!is_mesh("Tailscale", "100.128.0.1".parse()?));

    let root = tempfile::tempdir()?;
    let old_peer = tempfile::tempdir()?;
    let new_peer = tempfile::tempdir()?;
    let lan = Lan::bind(root.path(), Ipv4Addr::LOCALHOST, 0).await?;
    let mesh =
        Lan::bind_identity(root.path(), Ipv4Addr::LOCALHOST, 0, "mesh-identity.json").await?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let owner = HeaderValue::from_static("Bearer mesh-integration-test-owner-secret");
    let (stop, stopped) = oneshot::channel();
    let service = tokio::spawn(serve_with_client(
        listener,
        owner.clone(),
        Host::open(root.path().to_owned())?,
        DeviceConnections {
            lan: Some(lan),
            mesh: Some(mesh),
            relay: None,
        },
        async {
            let _ = stopped.await;
        },
        |_| {},
    ));
    let invite = current_invite(address, owner.clone()).await?;
    let site = invite.mesh.as_ref().context("需要组网入口")?;
    assert!(invite.relay.is_none());
    let original = invite_link(&invite.code, invite.lan.as_ref(), None, None)?;
    let device = pairing::pair(old_peer.path(), original.as_str(), "Already paired").await?;
    let original_connection = pairing::saved_connection(old_peer.path())?;
    original_connection
        .send(Method::GET, "v1/capabilities", |request| request)
        .await?
        .error_for_status()?;
    assert_eq!(original_connection.learned_relay().unwrap().url, site.url);
    assert_eq!(pairing::saved_device(old_peer.path())?.1, Some(device));

    let new_invite = current_invite(address, owner.clone()).await?;
    let link = invite_link(&new_invite.code, new_invite.lan.as_ref(), None, Some(site))?;
    assert!(
        link.query_pairs()
            .any(|(key, value)| key == "home" && value == site.url.as_str())
    );
    assert!(link.query_pairs().any(|(key, _)| key == "lan"));
    // Pair through the mesh as a device that is away from the local network.
    let mesh_only = invite_link(&new_invite.code, None, None, Some(site))?;
    pairing::pair(new_peer.path(), mesh_only.as_str(), "Away").await?;
    pairing::saved_connection(new_peer.path())?
        .send(Method::GET, "v1/capabilities", |request| request)
        .await?
        .error_for_status()?;
    assert_eq!(
        pairing::client(&site.url, Some(&site.fingerprint), false)?
            .get(site.url.join("v1/devices")?)
            .header("authorization", owner)
            .send()
            .await?
            .status(),
        StatusCode::FORBIDDEN
    );
    stop.send(()).unwrap();
    service.await??;
    Ok(())
}
