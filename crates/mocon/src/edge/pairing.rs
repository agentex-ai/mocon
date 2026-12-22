use super::{
    devices::valid_secret,
    worker::{Endpoint, HomeConnection, home_client, home_url},
};
use anyhow::{Context, Result, ensure};
use rustls::{
    CertificateError, ClientConfig, DigitallySignedStruct, Error, RootCertStore, SignatureScheme,
    client::{
        WebPkiServerVerifier,
        danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
        verify_server_cert_signed_by_trust_anchor,
    },
    crypto::{CryptoProvider, verify_tls12_signature, verify_tls13_signature},
    pki_types::{CertificateDer, ServerName, UnixTime},
    server::ParsedCertificate,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{self, BufRead, Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
};
use url::Url;

const PAIRING_FILE: &str = "paired-device.json";
const INVITATION_LIMIT: u64 = 2048;

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct Pairing {
    #[serde(flatten)]
    routes: Routes,
    token: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) device_id: Option<String>,
}

impl Pairing {
    #[cfg(feature = "foreground-worker")]
    pub(crate) fn connection(&self) -> Result<HomeConnection> {
        self.routes.connect(self.token.clone(), None)
    }

    #[cfg(feature = "foreground-worker")]
    pub(crate) fn updated(&self, connection: &HomeConnection) -> Option<Self> {
        let relay = connection.learned_relay();
        let lan = connection.learned_lan();
        if relay.is_none()
            && lan.as_ref().is_none_or(|site| {
                self.routes.lan.as_ref() == Some(&site.url)
                    && self.routes.lan_pin.as_deref() == Some(site.fingerprint.as_str())
            })
        {
            return None;
        }
        let mut pairing = self.clone();
        if let Some(site) = relay {
            pairing.routes.lan = Some(self.routes.home.clone());
            pairing.routes.lan_pin = self.routes.pin.clone();
            pairing.routes.home = site.url.clone();
            pairing.routes.pin = Some(site.fingerprint.clone());
        }
        if let Some(site) = lan {
            if relay.is_none() && self.routes.lan.is_none() {
                pairing.routes.home = site.url;
                pairing.routes.pin = Some(site.fingerprint);
            } else {
                pairing.routes.lan = Some(site.url);
                pairing.routes.lan_pin = Some(site.fingerprint);
            }
        }
        Some(pairing)
    }
}

#[derive(Clone, Deserialize, Serialize)]
pub(super) struct Routes {
    home: Url,
    pin: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lan: Option<Url>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lan_pin: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    local_only: bool,
}

impl Routes {
    fn endpoints(&self) -> Result<(Endpoint, Option<Endpoint>)> {
        let home = home_url(self.home.as_str())?;
        ensure!(
            !self.local_only || self.lan.is_none(),
            "仅局域网配对不能包含中继"
        );
        let lan = match (&self.lan, &self.lan_pin) {
            (None, None) => None,
            (Some(lan), Some(pin)) if self.pin.is_some() => {
                let lan = home_url(lan.as_str())?;
                ensure!(lan != home, "两个连接入口需要不同的地址");
                let client = client(&lan, Some(pin), true)?;
                Some(Endpoint { url: lan, client })
            }
            _ => anyhow::bail!("两条连接线路都需要证书指纹"),
        };
        let pinned_lan = self.lan.is_none()
            && self
                .pin
                .as_deref()
                .is_some_and(|pin| super::lan::advertised(home.as_str(), pin).is_some());
        let client = client(&home, self.pin.as_deref(), pinned_lan)?;
        Ok((Endpoint { url: home, client }, lan))
    }

    #[cfg(feature = "foreground-worker")]
    pub(super) fn connection(&self, token: String) -> Result<HomeConnection> {
        self.connect(token, None)
    }

    fn connect(&self, token: String, cache: Option<PathBuf>) -> Result<HomeConnection> {
        let (home, lan) = self.endpoints()?;
        let mut connection = HomeConnection::with_routes(home, lan, token)?;
        #[cfg(feature = "webrtc")]
        if !self.local_only
            && let Some(pin) = &self.pin
        {
            connection.enable_webrtc(pin.clone());
        }
        let recovery = self
            .lan
            .as_ref()
            .zip(self.lan_pin.as_deref())
            .or_else(|| self.pin.as_deref().map(|pin| (&self.home, pin)))
            .and_then(|(url, pin)| super::lan::advertised(url.as_str(), pin));
        if recovery.is_some() || (!self.local_only && self.pin.is_some()) {
            connection.enable_lan_updates(
                cache.as_ref().map(|path| path.with_extension("lan.json")),
                recovery,
            );
        }
        if !self.local_only
            && self.lan.is_none()
            && let Some(pin) = &self.pin
        {
            connection.enable_discovery(pin.clone(), cache);
        }
        Ok(connection)
    }
}

#[derive(Deserialize)]
struct Paired {
    device: Device,
    token: String,
}

#[derive(Deserialize)]
struct Device {
    id: String,
}

pub(crate) fn launch(root: &Path, name: Option<String>) -> Result<()> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(pair_prompt(root, name))
}

async fn pair_prompt(root: &Path, name: Option<String>) -> Result<()> {
    let name = name.unwrap_or_else(device_name);
    let invitation = prompt_link("粘贴 Mocon 邀请链接后按 Enter： ")?;
    let device = pair(root, &invitation, &name).await?;
    println!("配对成功。设备 ID：{device}");
    Ok(())
}

pub(super) fn device_name() -> String {
    let computer = env::var("COMPUTERNAME")
        .or_else(|_| env::var("HOSTNAME"))
        .or_else(|_| fs::read_to_string("/etc/hostname"))
        .unwrap_or_default();
    let name: String = computer
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(64)
        .collect();
    if name.is_empty() {
        format!("Mocon {}", env::consts::OS)
    } else {
        name
    }
}

pub(super) fn prompt_link(prompt: &str) -> Result<String> {
    print!("{prompt}");
    io::stdout().flush()?;
    let mut link = String::new();
    io::stdin()
        .lock()
        .take(INVITATION_LIMIT + 1)
        .read_line(&mut link)?;
    ensure!(link.len() as u64 <= INVITATION_LIMIT, "链接过长");
    ensure!(!link.trim().is_empty(), "未收到邀请或配置链接");
    Ok(link)
}

pub(super) async fn connect_cli(root: Option<&Path>) -> Result<HomeConnection> {
    if env::var_os("MOCON_WORKER_ENDPOINT").is_some() || env::var_os("MOCON_DEVICE_TOKEN").is_some()
    {
        return HomeConnection::open(
            &env::var("MOCON_WORKER_ENDPOINT").context("缺少 MOCON_WORKER_ENDPOINT")?,
            env::var("MOCON_DEVICE_TOKEN").context("缺少 MOCON_DEVICE_TOKEN")?,
        );
    }
    let default_root;
    let root = match root {
        Some(root) => root,
        None => {
            default_root = crate::data_root().context("找不到应用数据目录")?;
            &default_root
        }
    };
    if !root.join(PAIRING_FILE).try_exists()? {
        pair_prompt(root, None).await?;
    }
    saved_connection(root)
}

pub(super) fn saved_connection(root: &Path) -> Result<HomeConnection> {
    Ok(saved_device(root)?.0)
}

#[cfg(feature = "desktop")]
pub(super) fn has_saved(root: &Path) -> bool {
    root.join(PAIRING_FILE).is_file()
}

#[cfg(feature = "desktop")]
pub(super) fn forget(root: &Path) -> Result<()> {
    match fs::remove_file(root.join(PAIRING_FILE)) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error).context("无法移除配对记录"),
    }
}

pub(super) fn saved_device(root: &Path) -> Result<(HomeConnection, Option<String>)> {
    let data = match fs::read(root.join(PAIRING_FILE)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            anyhow::bail!("请运行 mocon --worker 并粘贴家庭节点的邀请链接");
        }
        data => data.context("无法读取设备配对")?,
    };
    let saved: Pairing = serde_json::from_slice(&data).context("设备配对文件无效")?;
    // Each credential owns its cache. A retiring client cannot restore or change a new pairing.
    let cache = root.join(format!(
        "paired-relay-{:x}.json",
        Sha256::digest(saved.token.as_bytes())
    ));
    Ok((
        saved.routes.connect(saved.token, Some(cache))?,
        saved.device_id,
    ))
}

pub(super) async fn pair(root: &Path, input: &str, name: &str) -> Result<String> {
    fs::create_dir_all(root).context("无法打开应用数据目录")?;
    let saved = exchange(input, name).await?;
    crate::store::atomic_write(&root.join(PAIRING_FILE), &serde_json::to_vec(&saved)?)
        .context("无法保存设备配对")?;
    saved.device_id.context("配对响应缺少设备 ID")
}

pub(crate) async fn exchange(input: &str, name: &str) -> Result<Pairing> {
    ensure!(input.len() as u64 <= INVITATION_LIMIT, "邀请链接过长");
    let invitation = Url::parse(input.trim()).context("需要 Mocon 邀请链接")?;
    ensure!(
        invitation.scheme() == "mocon"
            && invitation.host_str() == Some("pair")
            && invitation.username().is_empty()
            && invitation.password().is_none()
            && invitation.port().is_none()
            && invitation.path().is_empty()
            && invitation.fragment().is_none(),
        "需要 Mocon 邀请链接"
    );
    let (mut home, mut code, mut pin, mut lan, mut lan_pin, mut local) =
        (None, None, None, None, None, None);
    for (key, value) in invitation.query_pairs() {
        let field = match key.as_ref() {
            "home" => &mut home,
            "code" => &mut code,
            "pin" => &mut pin,
            "lan" => &mut lan,
            "lan_pin" => &mut lan_pin,
            "local" => &mut local,
            _ => anyhow::bail!("邀请链接含有未知字段"),
        };
        ensure!(
            field.replace(value.into_owned()).is_none(),
            "邀请链接含有重复字段"
        );
    }
    let code = code
        .filter(|code| valid_secret(code))
        .context("邀请码无效")?;
    ensure!(
        local.as_deref().is_none_or(|value| value == "1"),
        "仅局域网邀请标记无效"
    );
    let routes = Routes {
        home: home_url(home.as_deref().context("邀请缺少家庭节点地址")?)?,
        pin,
        lan: lan.as_deref().map(home_url).transpose()?,
        lan_pin,
        local_only: local.is_some(),
    };
    ensure!(
        routes.home.scheme() == "https",
        "邀请链接需要 HTTPS 家庭节点地址"
    );
    let (home, lan) = routes.endpoints()?;
    let try_pair = |site: &Endpoint| -> Result<reqwest::RequestBuilder> {
        Ok(site
            .client
            .post(site.url.join("v1/pair")?)
            .json(&serde_json::json!({"name":name,"code":code})))
    };
    let response = if let Some(lan) = &lan
        && lan.reachable().await
    {
        match try_pair(lan)?.send().await {
            Err(error) if error.is_connect() => try_pair(&home)?.send().await,
            result => result,
        }
    } else {
        try_pair(&home)?.send().await
    }
    .context("无法连接邀请中的家庭节点")?;
    let paired: Paired = crate::run::portable::read_reply(response, 4096).await?;
    ensure!(valid_secret(&paired.token), "家庭节点返回了无效设备密钥");
    ensure!(
        paired.device.id.len() == 32
            && paired
                .device
                .id
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit()),
        "家庭节点返回了无效设备 ID"
    );
    Ok(Pairing {
        routes,
        token: paired.token,
        device_id: Some(paired.device.id),
    })
}

pub(super) fn client(home: &Url, pin: Option<&str>, lan: bool) -> Result<reqwest::Client> {
    let mut builder = home_client();
    if lan {
        builder = builder.connect_timeout(std::time::Duration::from_millis(900));
    }
    if let Some(pin) = pin {
        ensure!(home.scheme() == "https", "证书指纹仅用于 HTTPS");
        let pinned_lan = lan && super::lan::advertised(home.as_str(), pin).is_some();
        builder = builder.use_preconfigured_tls(pin_config(pin, pinned_lan)?);
    }
    Ok(builder.build()?)
}

pub(super) fn pinned_tls(pin: &str) -> Result<ClientConfig> {
    pin_config(pin, false)
}

fn pin_config(pin: &str, pinned_lan: bool) -> Result<ClientConfig> {
    ensure!(
        pin.len() == 64 && pin.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "证书指纹无效"
    );
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    Ok(ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(PinnedCert {
            pin: pin.to_ascii_lowercase(),
            provider,
            pinned_lan,
        }))
        .with_no_client_auth())
}

#[derive(Debug)]
struct PinnedCert {
    pin: String,
    provider: Arc<CryptoProvider>,
    pinned_lan: bool,
}

impl ServerCertVerifier for PinnedCert {
    fn verify_server_cert(
        &self,
        cert: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        name: &ServerName<'_>,
        ocsp: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        if format!("{:x}", Sha256::digest(cert.as_ref())) != self.pin {
            return Err(CertificateError::ApplicationVerificationFailure.into());
        }
        // ponytail: use the matched self-signed certificate as the only root and let WebPKI check it.
        let mut roots = RootCertStore::empty();
        roots.add(cert.clone())?;
        if self.pinned_lan {
            // The existing certificate remains the LAN identity when a private address changes.
            verify_server_cert_signed_by_trust_anchor(
                &ParsedCertificate::try_from(cert)?,
                &roots,
                intermediates,
                now,
                self.provider.signature_verification_algorithms.all,
            )?;
            return Ok(ServerCertVerified::assertion());
        }
        WebPkiServerVerifier::builder_with_provider(Arc::new(roots), self.provider.clone())
            .build()
            .map_err(|_| Error::InvalidCertificate(CertificateError::BadEncoding))?
            .verify_server_cert(cert, intermediates, name, ocsp, now)
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls12_signature(
            message,
            cert,
            signature,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature(
            message,
            cert,
            signature,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}
