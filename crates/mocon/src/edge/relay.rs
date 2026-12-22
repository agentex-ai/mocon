use super::{ApiError, ApiResult, Client, devices, dispatch, lan, pairing};
use anyhow::{Context, Result, ensure};
use axum::{
    Json,
    extract::{DefaultBodyLimit, State},
    http::{HeaderValue, StatusCode},
    routing::{MethodRouter, post},
};
use axum_server::tls_rustls::RustlsConfig;
use futures_util::{SinkExt, StreamExt, future::ready};
use rustls::pki_types::ServerName;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs, io,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    path::{Path, PathBuf},
    sync::{
        Arc, Weak,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use subtle::ConstantTimeEq;
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, copy_bidirectional},
    net::{TcpListener, TcpStream},
    sync::{Mutex, Semaphore, mpsc, oneshot},
    task::JoinSet,
    time::{Instant, interval, sleep, timeout, timeout_at},
};
use tokio_rustls::{TlsAcceptor, TlsConnector};
use tokio_tungstenite::{
    WebSocketStream, accept_hdr_async_with_config, client_async_with_config,
    tungstenite::{
        Message,
        handshake::server::{ErrorResponse, Request, Response},
        protocol::WebSocketConfig,
    },
};
use tokio_util::io::{CopyToBytes, SinkWriter, StreamReader};
use url::{Host, Url};

const CONFIG: &str = "relay-connection.json";
const PORT: u16 = 9443;
const POOL: usize = 8;
const HANDSHAKE: Duration = Duration::from_secs(5);
const PING: u8 = 0;
const OPEN: u8 = 1;
const HOME_PREFACE: u8 = 0;
const TLS_HANDSHAKE: u8 = 22;
const SERVICE_HOMES: usize = 32;
const HOMES_PER_IP: usize = 4;
const MAX_HELLO: usize = 16 * 1024;
const TUNNEL_PATH: &str = "/v1/tunnel";
pub(super) const ENABLE_PATH: &str = "/v1/relay/enable";
pub(super) const URL_HEADER: &str = "mocon-relay";
pub(super) const PIN_HEADER: &str = "mocon-relay-pin";

#[derive(Clone, Deserialize, Serialize)]
pub(super) struct Site {
    pub url: Url,
    pub fingerprint: String,
}

impl Site {
    pub(super) fn advertised(url: &str, fingerprint: &str) -> Option<Self> {
        if url.len() > 1024
            || fingerprint.len() != 64
            || !fingerprint.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return None;
        }
        let url = Url::parse(url).ok().filter(valid_endpoint)?;
        Some(Self {
            url,
            fingerprint: fingerprint.to_owned(),
        })
    }
}

#[derive(Clone, Deserialize, Serialize)]
struct Setup {
    url: Url,
    pin: String,
    token: String,
    #[serde(default)]
    single_port: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    service: Option<Url>,
}

pub(super) struct Home {
    pub listener: std::net::TcpListener,
    pub tls: RustlsConfig,
    pub site: Site,
    pub bridge: Bridge,
}

pub(super) struct Bridge {
    setup: Setup,
    connector: TlsConnector,
    target: SocketAddr,
}

trait RelayIo: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> RelayIo for T {}
type Tunnel = Box<dyn RelayIo>;

fn hostname(url: &Url) -> &str {
    url.host_str().unwrap_or_default().trim_matches(['[', ']'])
}

fn public_url(host: &str, port: u16) -> Result<Url> {
    let mut url = Url::parse(&format!("https://{host}/"))?;
    ensure!(
        url.port().is_none() && valid_endpoint(&url),
        "中继需要公网主机名或 IPv4 地址"
    );
    ensure!(port != 0, "中继端口无效");
    url.set_port(Some(port))
        .map_err(|()| anyhow::anyhow!("中继端口无效"))?;
    Ok(url)
}

fn valid_endpoint(url: &Url) -> bool {
    url.scheme() == "https"
        && matches!(url.host(), Some(Host::Domain(_) | Host::Ipv4(_)))
        && url.username().is_empty()
        && url.password().is_none()
        && url.path() == "/"
        && url.query().is_none()
        && url.fragment().is_none()
        && url.port() != Some(0)
}

fn valid_service(url: &Url) -> bool {
    valid_endpoint(url)
        && url.domain().is_some_and(|host| {
            host.len() <= 200 && !host.ends_with('.') && ServerName::try_from(host).is_ok()
        })
}

fn home_label(token: &[u8]) -> String {
    // The routing label identifies the tunnel without revealing its registration secret.
    format!("{:x}", Sha256::digest(token))[..32].to_owned()
}

fn service_home_url(service: &Url, token: &[u8]) -> Result<Url> {
    ensure!(valid_service(service), "接入服务需要 DNS 主机名");
    let mut home = service.clone();
    home.set_host(Some(&format!(
        "{}.{}",
        home_label(token),
        hostname(service)
    )))?;
    Ok(home)
}

impl Setup {
    fn connector(&self) -> Result<TlsConnector> {
        ensure!(
            valid_endpoint(&self.url)
                && devices::valid_secret(&self.token)
                && (self.single_port || self.url.port() != Some(u16::MAX)),
            "中继配置无效"
        );
        if let Some(service) = &self.service {
            ensure!(
                self.single_port && self.url == service_home_url(service, self.token.as_bytes())?,
                "接入服务的工作区地址无效"
            );
        }
        let mut tls = pairing::pinned_tls(&self.pin)?;
        if self.service.is_some() {
            tls.alpn_protocols = vec![b"http/1.1".to_vec()];
        }
        Ok(TlsConnector::from(Arc::new(tls)))
    }
}

pub(crate) fn service_invite() -> Option<String> {
    std::env::var("MOCON_RELAY_SERVICE")
        .ok()
        .or_else(|| option_env!("MOCON_RELAY_SERVICE").map(str::to_owned))
        .filter(|link| !link.is_empty())
}

pub(crate) fn service_setup(root: &Path) -> Result<Option<String>> {
    if read_setup(root)?.is_some() {
        return Ok(None);
    }
    Ok(Some(service_invite().context("此构建未配置异地接入服务")?))
}

pub(crate) fn join(root: &Path) -> Result<()> {
    let link = pairing::prompt_link("粘贴中继配置链接后按 Enter： ")?;
    super::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(save_setup(root, &link))?;
    println!("已保存中继配置。运行 mocon --connect 启用设备连接。");
    Ok(())
}

fn resolve_setup(root: &Path, link: &str) -> Result<Setup> {
    ensure!(link.len() <= 2048, "中继配置链接过长");
    let link = Url::parse(link.trim()).context("需要 Mocon 中继配置链接")?;
    ensure!(
        link.scheme() == "mocon"
            && matches!(link.host_str(), Some("relay" | "service"))
            && link.path().is_empty()
            && link.username().is_empty()
            && link.password().is_none()
            && link.port().is_none()
            && link.fragment().is_none(),
        "需要 Mocon 中继配置链接"
    );
    let options: Vec<_> = link.query_pairs().collect();
    let single_port = options.len() == 4
        && options
            .iter()
            .any(|(key, value)| key == "v" && value == "2");
    let value = |key| -> Result<String> {
        let mut matches = options.iter().filter(|(name, _)| name == key);
        let (_, value) = matches.next().context("中继配置链接缺少字段")?;
        ensure!(matches.next().is_none(), "中继配置链接含有重复字段");
        Ok(value.to_string())
    };
    let url = Url::parse(&value("url")?)?;
    let pin = value("pin")?;
    let setup = if link.host_str() == Some("service") {
        ensure!(
            options.len() == 2 && valid_service(&url),
            "接入服务配置无效"
        );
        match read_setup(root)? {
            Some(saved) => {
                ensure!(
                    saved.service.as_ref() == Some(&url) && saved.pin == pin,
                    "此工作区已有其他中继配置"
                );
                saved
            }
            None => {
                let token = devices::secret().map_err(|error| anyhow::anyhow!(error.message))?;
                Setup {
                    url: service_home_url(&url, token.as_bytes())?,
                    pin,
                    token,
                    single_port: true,
                    service: Some(url),
                }
            }
        }
    } else {
        ensure!(options.len() == 3 || single_port, "中继配置链接字段无效");
        Setup {
            url,
            pin,
            token: value("key")?,
            single_port,
            service: None,
        }
    };
    Ok(setup)
}

async fn check_setup(root: &Path, link: &str) -> Result<Setup> {
    let setup = resolve_setup(root, link)?;
    let connector = setup.connector()?;
    connect(&setup, &connector)
        .await?
        .context("中继拒绝了配置链接中的密钥")?;
    Ok(setup)
}

fn read_setup(root: &Path) -> Result<Option<Setup>> {
    match fs::read(root.join(CONFIG)) {
        Ok(raw) => Ok(Some(serde_json::from_slice(&raw).context("中继配置无效")?)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).context("无法读取中继配置"),
    }
}

fn write_setup(root: &Path, setup: &Setup) -> Result<()> {
    fs::create_dir_all(root)?;
    crate::store::atomic_write(&root.join(CONFIG), &serde_json::to_vec(setup)?)
}

pub(super) async fn save_setup(root: &Path, link: &str) -> Result<()> {
    write_setup(root, &check_setup(root, link).await?)
}

pub(super) fn enable_route(
    root: PathBuf,
    activate: Option<oneshot::Sender<Home>>,
) -> MethodRouter<Client> {
    let activation = Arc::new(Mutex::new(activate));
    post(
        move |State(client): State<Client>, Json(link): Json<String>| async move {
            let mut activation = activation.lock_owned().await;
            if activation.is_none() {
                return Err(ApiError::new(
                    StatusCode::CONFLICT,
                    "此家庭节点已配置异地访问",
                ));
            }
            let setup = check_setup(&root, &link)
                .await
                .map_err(|error| ApiError::bad(format!("{error:#}")))?;
            let home = Home::bind(&root, setup.clone()).await?;
            dispatch(client, move |host| -> ApiResult<StatusCode> {
                write_setup(&root, &setup)?;
                host.relay_site = Some(home.site.clone());
                let _ = activation.take().unwrap().send(home);
                Ok(StatusCode::NO_CONTENT)
            })
            .await
        },
    )
    .layer(DefaultBodyLimit::max(4096))
}

pub(super) async fn enable_at(
    address: SocketAddr,
    authorization: HeaderValue,
    link: &str,
) -> Result<()> {
    let response = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(HANDSHAKE * 2 + Duration::from_secs(2))
        .build()?
        .post(format!("http://{address}{ENABLE_PATH}"))
        .header("authorization", authorization)
        .json(link)
        .send()
        .await
        .context("无法连接本机家庭节点")?;
    if response.status() == StatusCode::NO_CONTENT {
        return Ok(());
    }
    let status = response.status();
    if response.content_length().is_some_and(|size| size <= 4096)
        && let Ok(body) = response.json::<serde_json::Value>().await
        && let Some(message) = body["error"].as_str()
    {
        anyhow::bail!("{message}");
    }
    anyhow::bail!("家庭节点未确认启用异地访问（{status}）");
}

pub(crate) fn launch(root: PathBuf, host: &str, port: Option<u16>, managed: bool) -> Result<()> {
    let url = public_url(host, port.unwrap_or(if managed { 443 } else { PORT }))?;
    ensure!(!managed || valid_service(&url), "接入服务需要 DNS 主机名");
    let port = url.port_or_known_default().unwrap_or(PORT);
    super::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async move {
            let public = TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).await?;
            fs::create_dir_all(&root)?;
            let identity = if managed {
                "relay-service-identity.json"
            } else {
                "relay-control-identity.json"
            };
            let (tls, pin) = lan::device_tls(&root, identity, hostname(&url)).await?;
            let acceptor = TlsAcceptor::from(tls.get_inner());
            #[cfg(feature = "webrtc")]
            tokio::spawn(async move {
                let serve = async {
                    let socket = tokio::net::UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port)).await?;
                    super::rtc::serve_stun(socket).await
                };
                if let Err(error) = serve.await {
                    eprintln!("无法提供 WebRTC 地址发现，TCP 中继仍可使用：{error:#}");
                }
            });
            tokio::select! {
                result = async {
                    if managed {
                        println!("MOCON_RELAY_SERVICE={}", service_link(&url, &pin)?);
                        serve_service(&public, acceptor, hostname(&url)).await
                    } else {
                        let token = self_hosted_key(&root)?;
                        let link = setup_link(&url, &pin, &token)?;
                        println!(
                            "中继配置链接。仅交给家庭节点管理员，可在桌面端「连接设备」中粘贴，或运行 mocon --connect --relay。\n{link}"
                        );
                        serve(public, acceptor, token).await
                    }
                } => result,
                result = tokio::signal::ctrl_c() => Ok(result?),
            }
        })
}

fn self_hosted_key(root: &Path) -> Result<String> {
    let secret = root.join("relay.key");
    let token = match fs::read_to_string(&secret) {
        Ok(token) => token,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let token = devices::secret().map_err(|error| anyhow::anyhow!(error.message))?;
            crate::store::atomic_write(&secret, token.as_bytes())?;
            token
        }
        Err(error) => return Err(error).context("无法读取中继密钥"),
    };
    ensure!(devices::valid_secret(&token), "中继密钥无效");
    Ok(token)
}

fn service_link(url: &Url, pin: &str) -> Result<Url> {
    let mut link = Url::parse("mocon://service")?;
    link.query_pairs_mut()
        .append_pair("url", url.as_str())
        .append_pair("pin", pin);
    Ok(link)
}

fn setup_link(url: &Url, pin: &str, token: &str) -> Result<Url> {
    let mut link = Url::parse("mocon://relay")?;
    link.query_pairs_mut()
        .append_pair("url", url.as_str())
        .append_pair("pin", pin)
        .append_pair("key", token)
        .append_pair("v", "2");
    Ok(link)
}

struct Incoming {
    stream: TcpStream,
    expires: Instant,
    prefix: Vec<u8>,
}

struct ConnectedTunnel<'a>(&'a AtomicUsize);

impl Drop for ConnectedTunnel<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

async fn signal(tunnel: &mut (impl AsyncWrite + Unpin), message: u8) -> std::io::Result<()> {
    tunnel.write_u8(message).await?;
    tunnel.flush().await
}

async fn serve(public: TcpListener, acceptor: TlsAcceptor, token: String) -> Result<()> {
    let (send, receive) = mpsc::channel::<Incoming>(POOL * 2);
    let receive = Arc::new(Mutex::new(receive));
    let token = Arc::new(token);
    let mut sockets = JoinSet::new();
    loop {
        tokio::select! {
            public = public.accept() => {
                let (stream, _) = public?;
                if sockets.len() < POOL * 4 {
                    sockets.spawn(classify(stream, send.clone(), acceptor.clone(), token.clone(), receive.clone()));
                }
            }
            _ = sockets.join_next(), if !sockets.is_empty() => {}
        }
    }
}

async fn classify(
    mut stream: TcpStream,
    devices: mpsc::Sender<Incoming>,
    acceptor: TlsAcceptor,
    token: Arc<String>,
    requests: Arc<Mutex<mpsc::Receiver<Incoming>>>,
) -> Result<()> {
    // Leave a device's TLS ClientHello in the socket, including its first byte.
    let expires = Instant::now() + HANDSHAKE;
    let mut first = [0];
    if timeout_at(expires, stream.peek(&mut first)).await?? == 1 {
        match first[0] {
            HOME_PREFACE => {
                stream.read_u8().await?;
                serve_home(stream, acceptor, token, requests).await?;
            }
            TLS_HANDSHAKE => {
                let _ = devices.try_send(Incoming {
                    stream,
                    expires,
                    prefix: Vec::new(),
                });
            }
            _ => {}
        }
    }
    Ok(())
}

struct ServiceHome {
    address: IpAddr,
    devices: mpsc::Sender<Incoming>,
    requests: Mutex<mpsc::Receiver<Incoming>>,
    channels: Semaphore,
}

type ServiceHomes = Mutex<HashMap<String, Weak<ServiceHome>>>;

async fn serve_service(public: &TcpListener, acceptor: TlsAcceptor, host: &str) -> Result<()> {
    let homes = Arc::new(ServiceHomes::default());
    let suffix = Arc::<str>::from(format!(".{host}"));
    let mut sockets = JoinSet::new();
    loop {
        tokio::select! {
            accepted = public.accept() => {
                let (stream, peer) = accepted?;
                // ponytail: fixed limits for one service process. Shard the listener before
                // increasing the number of workspaces beyond this pool.
                if sockets.len() < SERVICE_HOMES * POOL * 4 {
                    sockets.spawn(service_socket(
                        stream, peer.ip(), acceptor.clone(), homes.clone(), suffix.clone(),
                    ));
                }
            }
            _ = sockets.join_next(), if !sockets.is_empty() => {}
        }
    }
}

async fn service_socket(
    mut stream: TcpStream,
    peer: IpAddr,
    acceptor: TlsAcceptor,
    homes: Arc<ServiceHomes>,
    suffix: Arc<str>,
) -> Result<()> {
    let expires = Instant::now() + HANDSHAKE;
    let mut first = [0];
    if timeout_at(expires, stream.peek(&mut first)).await?? == 0 {
        return Ok(());
    }
    match first[0] {
        HOME_PREFACE => {
            timeout_at(expires, stream.read_u8()).await??;
            let tunnel = timeout_at(expires, acceptor.accept(stream)).await??;
            serve_service_home(tunnel, peer, &homes).await?;
        }
        TLS_HANDSHAKE => {
            let (name, prefix) = timeout_at(expires, read_device_hello(&mut stream)).await??;
            if name == suffix[1..] {
                let (reader, writer) = tokio::io::split(stream);
                let transport = tokio::io::join(io::Cursor::new(prefix).chain(reader), writer);
                let tunnel = timeout_at(expires, accept_service_ws(transport, &acceptor)).await??;
                return serve_service_home(tunnel, peer, &homes).await;
            }
            let label = name
                .strip_suffix(suffix.as_ref())
                .context("无效的工作区域名")?;
            let home = homes.lock().await.get(label).and_then(Weak::upgrade);
            if let Some(home) = home {
                let _ = home.devices.try_send(Incoming {
                    stream,
                    expires,
                    prefix,
                });
            }
        }
        _ => {}
    }
    Ok(())
}

async fn serve_service_home(
    mut tunnel: impl RelayIo,
    peer: IpAddr,
    homes: &ServiceHomes,
) -> Result<()> {
    let mut key = [0; 43];
    timeout(HANDSHAKE, tunnel.read_exact(&mut key)).await??;
    let home = if std::str::from_utf8(&key).is_ok_and(devices::valid_secret) {
        register_home(homes, home_label(&key), peer).await
    } else {
        None
    };
    if let Some(home) = home
        && let Ok(_permit) = home.channels.try_acquire()
    {
        timeout(HANDSHAKE, signal(&mut tunnel, 1)).await??;
        return serve_tunnel(tunnel, &home.requests).await;
    }
    timeout(HANDSHAKE, signal(&mut tunnel, 0)).await??;
    Ok(())
}

async fn accept_service_ws(
    transport: impl RelayIo,
    acceptor: &TlsAcceptor,
) -> Result<impl RelayIo> {
    let tls = acceptor.accept(transport).await?;
    let socket = accept_hdr_async_with_config(
        tls,
        |request: &Request, response: Response| {
            if request.uri().path() == TUNNEL_PATH && request.uri().query().is_none() {
                return Ok(response);
            }
            let mut rejected = ErrorResponse::new(None);
            *rejected.status_mut() = StatusCode::NOT_FOUND;
            Err(rejected)
        },
        Some(ws_config()),
    )
    .await?;
    Ok(ws_bytes(socket))
}

fn ws_config() -> WebSocketConfig {
    WebSocketConfig::default()
        .write_buffer_size(MAX_HELLO)
        .max_write_buffer_size(128 * 1024)
        .max_message_size(Some(64 * 1024))
        .max_frame_size(Some(64 * 1024))
}

fn ws_bytes(socket: WebSocketStream<impl RelayIo>) -> impl RelayIo {
    let (send, receive) = socket.split();
    let receive = StreamReader::new(receive.filter_map(|message| {
        ready(match message {
            Ok(Message::Binary(bytes)) => Some(Ok(bytes)),
            Ok(Message::Ping(_) | Message::Pong(_) | Message::Close(_)) => None,
            Ok(_) => Some(Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "需要 WebSocket 二进制消息",
            ))),
            Err(error) => Some(Err(io::Error::other(error))),
        })
    }));
    let send = send
        .sink_map_err(io::Error::other)
        .with(|bytes| ready(Ok::<_, io::Error>(Message::Binary(bytes))));
    let writer = SinkWriter::new(CopyToBytes::new(send));
    tokio::io::join(receive, writer)
}

async fn register_home(
    homes: &ServiceHomes,
    label: String,
    address: IpAddr,
) -> Option<Arc<ServiceHome>> {
    let mut homes = homes.lock().await;
    if let Some(home) = homes.get(&label).and_then(Weak::upgrade) {
        return Some(home);
    }
    homes.retain(|_, home| home.strong_count() != 0);
    if homes.len() >= SERVICE_HOMES
        || homes
            .values()
            .filter_map(Weak::upgrade)
            .filter(|home| home.address == address)
            .count()
            >= HOMES_PER_IP
    {
        return None;
    }
    let (devices, requests) = mpsc::channel(POOL * 2);
    let home = Arc::new(ServiceHome {
        address,
        devices,
        requests: Mutex::new(requests),
        channels: Semaphore::new(POOL * 2),
    });
    homes.insert(label, Arc::downgrade(&home));
    Some(home)
}

async fn read_device_hello(stream: &mut TcpStream) -> Result<(String, Vec<u8>)> {
    // Preserve the exact ClientHello for the household's TLS handshake.
    let mut parser = rustls::server::Acceptor::default();
    let mut prefix = Vec::new();
    let mut bytes = [0; 2048];
    loop {
        let count = stream.read(&mut bytes).await?;
        ensure!(
            count > 0 && prefix.len() + count <= MAX_HELLO,
            "无效的 TLS ClientHello"
        );
        prefix.extend_from_slice(&bytes[..count]);
        let mut unread = &bytes[..count];
        while !unread.is_empty() {
            ensure!(parser.read_tls(&mut unread)? > 0, "无效的 TLS ClientHello");
            if let Some(accepted) = parser.accept().map_err(|(error, _)| error)? {
                let name = accepted
                    .client_hello()
                    .server_name()
                    .context("设备连接需要工作区域名")?
                    .to_owned();
                return Ok((name, prefix));
            }
        }
    }
}

async fn serve_home(
    stream: TcpStream,
    acceptor: TlsAcceptor,
    token: Arc<String>,
    requests: Arc<Mutex<mpsc::Receiver<Incoming>>>,
) -> Result<()> {
    let (mut tunnel, key) = read_home(stream, &acceptor).await?;
    let accepted = bool::from(key.as_slice().ct_eq(token.as_bytes()));
    timeout(HANDSHAKE, signal(&mut tunnel, u8::from(accepted))).await??;
    ensure!(accepted, "中继拒绝连接");
    serve_tunnel(tunnel, &requests).await
}

async fn read_home(
    stream: TcpStream,
    acceptor: &TlsAcceptor,
) -> Result<(tokio_rustls::server::TlsStream<TcpStream>, [u8; 43])> {
    timeout(HANDSHAKE, async {
        let mut tunnel = acceptor.accept(stream).await?;
        let mut key = [0; 43];
        tunnel.read_exact(&mut key).await?;
        Ok((tunnel, key))
    })
    .await?
}

async fn serve_tunnel(
    mut tunnel: impl RelayIo,
    requests: &Mutex<mpsc::Receiver<Incoming>>,
) -> Result<()> {
    let mut keepalive = interval(Duration::from_secs(15));
    let mut unsolicited = [0];
    loop {
        tokio::select! {
            biased;
            idle = tunnel.read(&mut unsolicited) => {
                ensure!(idle? == 0, "家庭节点发送了未请求的中继数据");
                return Ok(());
            }
            next = async { requests.lock().await.recv().await } => {
                let Some(mut incoming) = next else { return Ok(()) };
                if incoming.expires <= Instant::now() { continue; }
                timeout(HANDSHAKE, async {
                    signal(&mut tunnel, OPEN).await?;
                    ensure!(tunnel.read_u8().await? == OPEN, "家庭节点未打开设备接入");
                    tunnel.write_all(&incoming.prefix).await?;
                    tunnel.flush().await?;
                    Ok::<_, anyhow::Error>(())
                }).await??;
                copy_bidirectional(&mut incoming.stream, &mut tunnel).await?;
                return Ok(());
            }
            _ = keepalive.tick() => {
                timeout(HANDSHAKE, async {
                    signal(&mut tunnel, PING).await?;
                    ensure!(tunnel.read_u8().await? == PING, "家庭节点未响应中继心跳");
                    Ok::<_, anyhow::Error>(())
                }).await??;
            }
        }
    }
}

impl Home {
    pub async fn open(root: &Path, default_service: Option<&str>) -> Result<Option<Self>> {
        if let Some(setup) = read_setup(root)? {
            return Ok(Some(Self::bind(root, setup).await?));
        }
        let Some(link) = default_service else {
            return Ok(None);
        };
        let setup = match resolve_setup(root, link) {
            Ok(setup) if setup.service.is_some() => setup,
            _ => {
                eprintln!("预置异地接入服务配置无效");
                return Ok(None);
            }
        };
        // ponytail: publish the pinned entry immediately. Bridge::run retries startup in the background.
        let home = match Self::bind(root, setup.clone()).await {
            Ok(home) => home,
            Err(error) => {
                eprintln!("无法使用预置异地接入服务：{error:#}");
                return Ok(None);
            }
        };
        write_setup(root, &setup)?;
        Ok(Some(home))
    }

    async fn bind(root: &Path, setup: Setup) -> Result<Self> {
        let connector = setup.connector()?;
        let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        listener.set_nonblocking(true)?;
        let target = listener.local_addr()?;
        let (tls, fingerprint) =
            lan::device_tls(root, "relay-home-identity.json", hostname(&setup.url)).await?;
        let site = Site {
            url: setup.url.clone(),
            fingerprint,
        };
        Ok(Self {
            listener,
            tls,
            site,
            bridge: Bridge {
                setup,
                connector,
                target,
            },
        })
    }
}

async fn connect(setup: &Setup, connector: &TlsConnector) -> Result<Option<Tunnel>> {
    if let Some(service) = &setup.service {
        match connect_ws(setup, service, connector).await {
            Ok(tunnel) => return Ok(tunnel),
            Err(ws_error) => {
                return connect_at(setup, connector, true)
                    .await
                    .with_context(|| format!("WSS 接入失败：{ws_error:#}"));
            }
        }
    }
    if setup.single_port {
        return connect_at(setup, connector, true).await;
    }
    // Old tickets still work when the relay upgrades first.
    let legacy = Box::pin(connect_at(setup, connector, false));
    let shared = Box::pin(connect_at(setup, connector, true));
    Ok(futures_util::future::select_ok([legacy, shared]).await?.0)
}

async fn connect_ws(
    setup: &Setup,
    service: &Url,
    connector: &TlsConnector,
) -> Result<Option<Tunnel>> {
    let mut url = service.join(TUNNEL_PATH)?;
    url.set_scheme("wss")
        .map_err(|()| anyhow::anyhow!("WSS 接入地址无效"))?;
    timeout(HANDSHAKE, async {
        let host = hostname(service);
        let stream =
            TcpStream::connect((host, service.port_or_known_default().unwrap_or(443))).await?;
        let tls = connector
            .connect(ServerName::try_from(host.to_owned())?, stream)
            .await?;
        let (socket, _) = client_async_with_config(url.as_str(), tls, Some(ws_config())).await?;
        send_home_key(ws_bytes(socket), &setup.token).await
    })
    .await
    .context("连接 WSS 接入服务超时")?
}

async fn connect_at(
    setup: &Setup,
    connector: &TlsConnector,
    single_port: bool,
) -> Result<Option<Tunnel>> {
    timeout(HANDSHAKE, async {
        let control = setup.service.as_ref().unwrap_or(&setup.url);
        let host = hostname(control);
        let port = control.port_or_known_default().unwrap_or(PORT) + u16::from(!single_port);
        let mut stream = TcpStream::connect((host, port)).await?;
        if single_port {
            stream.write_u8(HOME_PREFACE).await?;
        }
        let tunnel = connector
            .connect(ServerName::try_from(host.to_owned())?, stream)
            .await?;
        send_home_key(tunnel, &setup.token).await
    })
    .await
    .context("连接中继超时")?
}

async fn send_home_key(mut tunnel: impl RelayIo + 'static, token: &str) -> Result<Option<Tunnel>> {
    tunnel.write_all(token.as_bytes()).await?;
    tunnel.flush().await?;
    Ok((tunnel.read_u8().await? == 1).then(|| Box::new(tunnel) as Tunnel))
}

impl Bridge {
    pub async fn run(self, connected: Arc<AtomicUsize>) {
        // ponytail: a fixed pool for one home node. Add multiplexing when it needs more simultaneous connections.
        let bridge = Arc::new(self);
        let mut channels = JoinSet::new();
        for _ in 0..POOL {
            let bridge = bridge.clone();
            let connected = connected.clone();
            channels.spawn(async move {
                loop {
                    match connect(&bridge.setup, &bridge.connector).await {
                        Ok(Some(tunnel)) => {
                            let previous = connected.fetch_add(1, Ordering::Relaxed);
                            let active = ConnectedTunnel(&connected);
                            if previous == 0 {
                                println!("Mocon relay connected");
                            }
                            let result = bridge.connect_device(tunnel).await;
                            drop(active);
                            if result.is_err() {
                                sleep(Duration::from_secs(2)).await;
                            }
                        }
                        Ok(None) if bridge.setup.service.is_none() => return,
                        Ok(None) => sleep(Duration::from_secs(2)).await,
                        Err(_) => sleep(Duration::from_secs(2)).await,
                    }
                }
            });
        }
        while channels.join_next().await.is_some() {}
    }

    async fn connect_device(&self, mut tunnel: Tunnel) -> Result<()> {
        loop {
            match timeout(Duration::from_secs(30), tunnel.read_u8()).await?? {
                PING => signal(&mut tunnel, PING).await?,
                OPEN => break,
                _ => anyhow::bail!("中继信令无效"),
            }
        }
        let mut device_api = TcpStream::connect(self.target).await?;
        signal(&mut tunnel, OPEN).await?;
        copy_bidirectional(&mut tunnel, &mut device_api).await?;
        Ok(())
    }
}

#[cfg(test)]
#[tokio::test]
async fn managed_wss_keeps_two_workspaces_separate_after_restart() -> Result<()> {
    use super::{Host, worker::home_client};

    let service_dir = tempfile::tempdir()?;
    let listener = Arc::new(TcpListener::bind("127.0.0.1:0").await?);
    let target = listener.local_addr()?;
    let gateway = TcpListener::bind("127.0.0.1:0").await?;
    let address = gateway.local_addr()?;
    // The only public path accepts TLS from its first byte and has no UDP endpoint.
    let gateway = tokio::spawn(async move {
        while let Ok((mut stream, _)) = gateway.accept().await {
            tokio::spawn(async move {
                let mut first = [0];
                if stream.peek(&mut first).await? == 1 && first[0] == TLS_HANDSHAKE {
                    let mut service = TcpStream::connect(target).await?;
                    copy_bidirectional(&mut stream, &mut service).await?;
                }
                Ok::<_, io::Error>(())
            });
        }
    });
    let url = public_url("localhost", address.port())?;
    let (tls, pin) = lan::device_tls(service_dir.path(), "service.json", hostname(&url)).await?;
    let link = service_link(&url, &pin)?;
    let start_service = || {
        let listener = listener.clone();
        let acceptor = TlsAcceptor::from(tls.get_inner());
        tokio::spawn(async move { serve_service(&listener, acceptor, "localhost").await })
    };
    let first_root = tempfile::tempdir()?;
    let first_home = timeout(
        Duration::from_secs(2),
        Home::open(first_root.path(), Some(link.as_str())),
    )
    .await??
    .context("接入服务离线时仍应生成异地入口")?;
    let first_site = first_home.site.clone();
    drop(first_home);
    let service = start_service();
    let wrong_control = service_link(&url, &"00".repeat(32))?;
    let mut peers = Vec::new();
    let mut connections = Vec::new();
    for (name, root) in [
        ("First phone", first_root),
        ("Second phone", tempfile::tempdir()?),
    ] {
        if read_setup(root.path())?.is_none() {
            assert!(
                save_setup(root.path(), wrong_control.as_str())
                    .await
                    .is_err()
            );
            assert!(read_setup(root.path())?.is_none());
            save_setup(root.path(), link.as_str()).await?;
        }
        let saved = read_setup(root.path())?.unwrap();
        save_setup(root.path(), link.as_str()).await?;
        assert_eq!(read_setup(root.path())?.unwrap().token, saved.token);
        let home = Home::open(root.path(), None).await?.unwrap();
        let site = home.site.clone();
        let mut host = Host::open(root.path().to_owned())?;
        let connected = host.relay_connections.clone();
        assert_eq!(connected.load(Ordering::Relaxed), 0);
        let (code, _) = host
            .new_device_invite()
            .map_err(|error| anyhow::anyhow!(error.message))?;
        let local = TcpListener::bind("127.0.0.1:0").await?;
        let (stop, stopped) = oneshot::channel();
        let running = tokio::spawn(super::serve(
            local,
            HeaderValue::from_static("Bearer managed-relay-test-owner-key"),
            host,
            None,
            Some(home),
            async {
                let _ = stopped.await;
            },
        ));
        let client = home_client()
            .use_preconfigured_tls(pairing::pinned_tls(&site.fingerprint)?)
            .resolve(hostname(&site.url), address)
            .build()?;
        let api = site.url.join("v1/capabilities")?;
        timeout(Duration::from_secs(5), async {
            loop {
                if client
                    .get(api.clone())
                    .send()
                    .await
                    .is_ok_and(|response| response.status() == StatusCode::UNAUTHORIZED)
                {
                    return;
                }
                sleep(Duration::from_millis(25)).await;
            }
        })
        .await?;
        assert_ne!(connected.load(Ordering::Relaxed), 0);
        connections.push(connected);
        let paired: serde_json::Value = client
            .post(site.url.join("v1/pair")?)
            .json(&serde_json::json!({"name": name, "code": code}))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let token = paired["token"].as_str().context("需要设备凭据")?.to_owned();
        peers.push((root, stop, running, site, client, api, token));
    }
    let (_, _, _, first, _, _, first_token) = &peers[0];
    let (_, _, _, second, client, api, second_token) = &peers[1];
    assert_eq!(first.url, first_site.url);
    assert_eq!(first.fingerprint, first_site.fingerprint);
    assert_ne!(first.url, second.url);
    assert_ne!(first.fingerprint, second.fingerprint);
    assert_eq!(
        client
            .get(api.clone())
            .bearer_auth(first_token)
            .send()
            .await?
            .status(),
        StatusCode::UNAUTHORIZED
    );
    client
        .get(api.clone())
        .bearer_auth(second_token)
        .send()
        .await?
        .error_for_status()?;
    let wrong_pin = home_client()
        .use_preconfigured_tls(pairing::pinned_tls(&first.fingerprint)?)
        .resolve(hostname(&second.url), address)
        .build()?;
    assert!(wrong_pin.get(api.clone()).send().await.is_err());
    service.abort();
    assert!(service.await.unwrap_err().is_cancelled());
    timeout(Duration::from_secs(5), async {
        while connections
            .iter()
            .any(|count| count.load(Ordering::Relaxed) != 0)
        {
            sleep(Duration::from_millis(25)).await;
        }
    })
    .await?;
    let service = start_service();
    for (_, _, _, _, client, api, token) in &peers {
        timeout(Duration::from_secs(8), async {
            loop {
                if client
                    .get(api.clone())
                    .bearer_auth(token)
                    .send()
                    .await
                    .is_ok_and(|response| response.status() == StatusCode::OK)
                {
                    return;
                }
                sleep(Duration::from_millis(25)).await;
            }
        })
        .await?;
    }
    assert!(
        connections
            .iter()
            .all(|count| count.load(Ordering::Relaxed) != 0)
    );
    for (_root, stop, running, _, _, _, _) in peers {
        stop.send(()).unwrap();
        running.await??;
    }
    service.abort();
    gateway.abort();
    Ok(())
}

#[cfg(test)]
#[tokio::test]
async fn one_pairing_uses_lan_then_relay_and_keeps_owner_routes_local() -> Result<()> {
    use axum::http::{HeaderValue, StatusCode};
    use reqwest::Method;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::sync::{oneshot, watch};

    let relay = tempfile::tempdir()?;
    let home = tempfile::tempdir()?;
    let client = tempfile::tempdir()?;
    let lan_only = tempfile::tempdir()?;
    let public = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let url = public_url("127.0.0.1", public.local_addr()?.port())?;
    let (tls, pin) = lan::device_tls(relay.path(), "control.json", hostname(&url)).await?;
    let token = devices::secret().map_err(|error| anyhow::anyhow!(error.message))?;
    let server = tokio::spawn(serve(
        public,
        TlsAcceptor::from(tls.get_inner()),
        token.clone(),
    ));
    let invalid = setup_link(&url, &pin, &"a".repeat(43))?;
    let ticket = setup_link(&url, &pin, &token)?;
    fs::write(
        home.path().join("models.toml"),
        "[providers.local]\nbase_url='http://127.0.0.1:1/v1'\n[routes]\nlocal=[{provider='local',model='test',tools=true}]\n",
    )?;
    let mut direct = lan::Lan::bind(home.path(), Ipv4Addr::LOCALHOST, 0).await?;
    let destination = direct.site.address;
    let lane = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    direct.site.address = lane.local_addr()?;
    let lan_site = direct.site.clone();
    let (enabled, mut online) = watch::channel(true);
    let (offline, disconnected) = oneshot::channel();
    let arrivals = Arc::new(AtomicUsize::new(0));
    let seen = arrivals.clone();
    let proxy = tokio::spawn(async move {
        let mut connections = JoinSet::new();
        let mut offline = Some(offline);
        loop {
            tokio::select! {
                result = online.changed() => {
                    if result.is_err() { break; }
                    if !*online.borrow_and_update() {
                        connections.shutdown().await;
                        if let Some(offline) = offline.take() { let _ = offline.send(()); }
                    }
                }
                Ok((mut inbound, _)) = lane.accept() => {
                    if *online.borrow() {
                        seen.fetch_add(1, Ordering::Relaxed);
                        connections.spawn(async move {
                            let mut home = TcpStream::connect(destination).await?;
                            copy_bidirectional(&mut inbound, &mut home).await
                        });
                    }
                }
                _ = connections.join_next(), if !connections.is_empty() => {}
            }
        }
    });
    let mut host = super::Host::open(home.path().to_owned())?;
    let task = crate::run::Run {
        gateway: host.gateway.as_ref().unwrap().clone(),
        model: "local".into(),
        prompt: "同一个租约跨线路继续".into(),
        context: Default::default(),
        workflow: None,
        attachments: Vec::new(),
        history_path: Some(host.path.clone()),
    };
    let checkpoint = task.checkpoint(false)?;
    let run = host.history.begin_edge(
        None,
        task.pending_turn(None, &checkpoint),
        &[],
        "route-test-run",
        &[1; 32],
    )?;
    let (local_code, _) = host
        .new_device_invite()
        .map_err(|error| anyhow::anyhow!(error.message))?;
    let (restricted_code, _) = host
        .new_device_invite()
        .map_err(|error| anyhow::anyhow!(error.message))?;
    let owner_token = "owner-secret-for-a-relayed-test-home";
    let owner = HeaderValue::from_str(&format!("Bearer {owner_token}"))?;
    let local = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let address = local.local_addr()?;
    let (stop, stopped) = oneshot::channel();
    let running = tokio::spawn(super::serve(
        local,
        owner.clone(),
        host,
        Some(direct),
        None,
        async {
            let _ = stopped.await;
        },
    ));
    let local_link = lan::invite_link(&local_code, Some(&lan_site), None, None)?;
    let device = pairing::pair(client.path(), local_link.as_str(), "Already paired").await?;
    let pairing_file = client.path().join("paired-device.json");
    let initial_credential = fs::read(&pairing_file)?;
    let original = pairing::saved_connection(client.path())?;
    let mut restricted = lan::invite_link(&restricted_code, Some(&lan_site), None, None)?;
    restricted.query_pairs_mut().append_pair("local", "1");
    pairing::pair(lan_only.path(), restricted.as_str(), "LAN only").await?;
    let restricted = pairing::saved_connection(lan_only.path())?;
    assert!(
        enable_at(address, owner.clone(), invalid.as_str())
            .await
            .is_err()
    );
    assert!(!home.path().join(CONFIG).exists());
    assert_eq!(
        original
            .send(Method::GET, "v1/capabilities", |request| request)
            .await?
            .status(),
        StatusCode::OK
    );
    assert!(original.learned_relay().is_none());
    enable_at(address, owner, ticket.as_str()).await?;
    let local_client = reqwest::Client::builder().no_proxy().build()?;
    let invite: serde_json::Value = local_client
        .post(format!("http://{address}/v1/devices/invite"))
        .bearer_auth(owner_token)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let site: Site = serde_json::from_value(invite["relay"].clone())?;
    let restored = Home::open(home.path(), None)
        .await?
        .context("中继配置未保存")?;
    assert!(restored.listener.local_addr()?.ip().is_loopback());
    assert_eq!(restored.site.fingerprint, site.fingerprint);
    assert_ne!(pin, site.fingerprint);
    let lan_url = Url::parse(&format!("https://{}/", lan_site.address))?;
    let anonymous = pairing::client(&lan_url, Some(&lan_site.fingerprint), true)?;
    let unauthenticated = anonymous
        .get(lan_url.join("v1/capabilities")?)
        .send()
        .await?;
    assert_eq!(unauthenticated.status(), StatusCode::UNAUTHORIZED);
    assert!(!unauthenticated.headers().contains_key(URL_HEADER));
    original
        .send(Method::GET, "v1/capabilities", |request| request)
        .await?
        .error_for_status()?;
    assert_eq!(
        original.learned_relay().unwrap().fingerprint,
        site.fingerprint
    );
    restricted
        .send(Method::GET, "v1/capabilities", |request| request)
        .await?
        .error_for_status()?;
    assert!(restricted.learned_relay().is_none());
    assert!(fs::read(pairing_file)? == initial_credential);
    let saved = pairing::saved_connection(client.path())?;
    assert_eq!(saved.learned_relay().unwrap().url, url);
    #[cfg(feature = "foreground-worker")]
    tokio::task::spawn_blocking(move || -> Result<()> {
        use crate::mobile_workspace::{
            mocon_workspace_close, mocon_workspace_free, mocon_workspace_open,
            mocon_workspace_request, mocon_workspace_updated_pairing,
        };
        use std::{
            ffi::{CStr, CString},
            ptr,
        };
        let initial = CString::new(initial_credential)?;
        // SAFETY: this test owns the input and uses the workspace serially on this thread.
        unsafe {
            let handle = mocon_workspace_open(initial.as_ptr());
            assert!(!handle.is_null());
            assert!(mocon_workspace_updated_pairing(handle).is_null());
            let response = mocon_workspace_request(
                handle,
                c"v1/capabilities".as_ptr(),
                ptr::null(),
                ptr::null(),
            );
            assert!(!response.is_null());
            mocon_workspace_free(response);
            let updated = mocon_workspace_updated_pairing(handle);
            assert!(!updated.is_null());
            let output = CStr::from_ptr(updated).to_bytes().to_vec();
            mocon_workspace_free(updated);
            mocon_workspace_close(handle);
            let old: serde_json::Value = serde_json::from_slice(initial.as_bytes())?;
            let json: serde_json::Value = serde_json::from_slice(&output)?;
            assert!(
                json["data"]["lan"] == old["home"] && json["data"]["device_id"] == old["device_id"]
            );
            assert!(json["data"]["token"] == old["token"]);
        }
        Ok(())
    })
    .await??;
    let devices = saved
        .send(Method::GET, "v1/capabilities", |request| request)
        .await?;
    assert_eq!(devices.status(), StatusCode::OK);
    let instance = "a".repeat(32);
    let ready = serde_json::json!({"version": crate::run::portable::PROTOCOL, "instance": instance, "models": {"local":false}, "workflows":{}});
    let _: serde_json::Value = saved.post("v1/worker/poll", &ready, 4096).await?;
    let assigned = local_client
        .post(format!("http://{address}/v1/runs/{}/handoff", run.id))
        .bearer_auth(owner_token)
        .header("idempotency-key", "route-test-handoff")
        .json(&serde_json::json!({"target_device_id":device,"expected_rev":run.revision}))
        .send()
        .await?
        .error_for_status()?
        .json::<serde_json::Value>()
        .await?;
    let opening: serde_json::Value = saved.post("v1/worker/poll", &ready, 64 * 1024).await?;
    assert_eq!(opening["work"]["run_id"], run.id);
    let epoch = assigned["executor"]["epoch"].as_i64().unwrap();
    let lease = crate::run::portable::Heartbeat {
        run_id: run.id.clone(),
        epoch,
        instance,
        release: false,
    };
    let _: serde_json::Value = saved.post("v1/worker/lease", &lease, 4096).await?;
    enabled.send(false)?;
    disconnected.await?;
    assert!(
        restricted
            .send(Method::GET, "v1/capabilities", |request| request)
            .await
            .is_err()
    );
    assert_eq!(
        saved
            .send(Method::GET, "v1/capabilities", |request| request)
            .await?
            .status(),
        StatusCode::OK
    );
    let _: serde_json::Value = saved.post("v1/worker/lease", &lease, 4096).await?;
    let listed = local_client
        .get(format!("http://{address}/v1/devices"))
        .bearer_auth(owner_token)
        .send()
        .await?
        .error_for_status()?
        .json::<serde_json::Value>()
        .await?;
    let paired = listed["devices"].as_array().unwrap();
    assert_eq!(paired.len(), 2);
    assert!(paired.iter().any(|paired| paired["id"] == device));
    let unauthorized = reqwest::Client::builder()
        .no_proxy()
        .timeout(HANDSHAKE)
        .use_preconfigured_tls(pairing::pinned_tls(&site.fingerprint)?)
        .build()?;
    let response = unauthorized
        .get(url.join("v1/devices")?)
        .bearer_auth(owner_token)
        .send()
        .await?;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    drop((devices, unauthorized, response));
    let count = arrivals.load(Ordering::Relaxed);
    enabled.send(true)?;
    server.abort();
    let _ = server.await;
    assert_eq!(
        saved
            .send(Method::GET, "v1/capabilities", |request| request)
            .await?
            .status(),
        StatusCode::OK
    );
    assert!(arrivals.load(Ordering::Relaxed) > count);
    let _: serde_json::Value = saved.post("v1/worker/lease", &lease, 4096).await?;
    drop(saved);
    stop.send(()).unwrap();
    timeout(Duration::from_secs(10), running).await???;
    proxy.abort();
    Ok(())
}

#[cfg(all(test, feature = "webrtc"))]
#[tokio::test]
async fn paired_web_rtc_uses_direct_udp_and_falls_back_to_tcp() -> Result<()> {
    check_paired_web_rtc(None).await
}

#[cfg(test)]
#[tokio::test]
async fn pinned_relay_refreshes_lan_after_home_address_changes() -> Result<()> {
    use axum::http::HeaderValue;
    use reqwest::Method;
    use tokio::sync::oneshot;

    let root = tempfile::tempdir()?;
    let home = root.path().join("home");
    let peer = root.path().join("peer");
    let public = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let url = public_url("127.0.0.1", public.local_addr()?.port())?;
    let (tls, pin) = lan::device_tls(root.path(), "control.json", hostname(&url)).await?;
    let token = devices::secret().map_err(|error| anyhow::anyhow!(error.message))?;
    let ticket = setup_link(&url, &pin, &token)?;
    let transport = tokio::spawn(serve(public, TlsAcceptor::from(tls.get_inner()), token));
    save_setup(&home, ticket.as_str()).await?;

    let start = |host: super::Host, local: lan::Lan, remote: Home| async {
        let admin = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let (stop, stopped) = oneshot::channel();
        let running = tokio::spawn(super::serve(
            admin,
            HeaderValue::from_static("Bearer owner-secret-for-lan-refresh-test"),
            host,
            Some(local),
            Some(remote),
            async {
                let _ = stopped.await;
            },
        ));
        Ok::<_, anyhow::Error>((stop, running))
    };

    let old = lan::Lan::bind(&home, Ipv4Addr::LOCALHOST, 0).await?;
    let old_site = old.site.remote();
    let mut host = super::Host::open(home.clone())?;
    let (code, _) = host
        .new_device_invite()
        .map_err(|error| anyhow::anyhow!(error.message))?;
    let remote = Home::open(&home, None).await?.context("中继未启用")?;
    let invite = lan::invite_link(&code, Some(&old.site), None, Some(&remote.site))?;
    let (stop, running) = start(host, old, remote).await?;
    let device = pairing::pair(&peer, invite.as_str(), "Roaming peer").await?;
    let credential = fs::read(peer.join("paired-device.json"))?;
    let connection = pairing::saved_connection(&peer)?;
    let initial = connection
        .send(Method::GET, "v1/tasks", |request| request)
        .await?
        .error_for_status()?;
    assert_eq!(initial.url(), &old_site.url.join("v1/tasks")?);
    drop(initial);
    stop.send(()).unwrap();
    timeout(Duration::from_secs(10), running).await???;

    // Rotate the identity deliberately so the relay still has to deliver a new pin.
    fs::remove_file(home.join("lan-identity.json"))?;
    let new = lan::Lan::bind(&home, Ipv4Addr::new(127, 0, 0, 2), 0).await?;
    let new_site = new.site.remote();
    assert_ne!(new_site.fingerprint, old_site.fingerprint);
    let remote = Home::open(&home, None).await?.context("中继未启用")?;
    let remote_site = remote.site.clone();
    let (stop, running) = start(super::Host::open(home)?, new, remote).await?;
    let refreshed = timeout(Duration::from_secs(10), async {
        loop {
            if let Ok(response) = connection
                .send(Method::GET, "v1/tasks", |request| request)
                .await
                && response.status().is_success()
            {
                return response;
            }
            sleep(Duration::from_millis(100)).await;
        }
    })
    .await?;
    assert_eq!(refreshed.url(), &remote_site.url.join("v1/tasks")?);
    assert_eq!(
        refreshed.headers().get(lan::URL_HEADER).unwrap(),
        new_site.url.as_str()
    );
    drop(refreshed);
    let unauthenticated = pairing::client(&remote_site.url, Some(&remote_site.fingerprint), false)?
        .get(remote_site.url.join("v1/tasks")?)
        .send()
        .await?;
    assert_eq!(unauthenticated.status(), reqwest::StatusCode::UNAUTHORIZED);
    assert!(!unauthenticated.headers().contains_key(lan::URL_HEADER));
    drop(unauthenticated);
    transport.abort();
    let _ = transport.await;

    let restored = pairing::saved_device(&peer)?;
    assert_eq!(restored.1.as_deref(), Some(device.as_str()));
    assert_eq!(fs::read(peer.join("paired-device.json"))?, credential);
    for connection in [connection, restored.0] {
        let response = connection
            .send(Method::GET, "v1/tasks", |request| request)
            .await?
            .error_for_status()?;
        assert_eq!(response.url(), &new_site.url.join("v1/tasks")?);
        assert!(!response.headers().contains_key(lan::URL_HEADER));
    }
    stop.send(()).unwrap();
    timeout(Duration::from_secs(10), running).await???;
    Ok(())
}

#[cfg(all(test, feature = "webrtc"))]
#[tokio::test]
async fn paired_web_rtc_uses_turn_and_falls_back_to_tcp() -> Result<()> {
    use std::{net::IpAddr, sync::Arc};
    use webrtc::{
        turn::{
            auth::LongTermAuthHandler,
            relay::relay_static::RelayAddressGeneratorStatic,
            server::{
                Server,
                config::{ConnConfig, ServerConfig},
            },
        },
        util::vnet::net::Net,
    };

    let secret = devices::secret().map_err(|error| anyhow::anyhow!(error.message))?;
    let socket = tokio::net::UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    #[cfg(windows)]
    keep_turn_listener_open(&socket)?;
    let url = format!("turn:{}", socket.local_addr()?);
    let server = Server::new(ServerConfig {
        conn_configs: vec![ConnConfig {
            conn: Arc::new(socket),
            relay_addr_generator: Box::new(RelayAddressGeneratorStatic {
                relay_address: IpAddr::V4(Ipv4Addr::LOCALHOST),
                address: Ipv4Addr::LOCALHOST.to_string(),
                net: Arc::new(Net::new(None)),
            }),
        }],
        realm: "mocon-test".into(),
        auth_handler: Arc::new(LongTermAuthHandler::new(secret.clone())),
        channel_bind_timeout: Duration::from_secs(600),
        alloc_close_notify: None,
    })
    .await?;
    let config = super::rtc::Turn::new(&url, secret, true)?;
    let checked = check_paired_web_rtc(Some((config, &server))).await;
    server.close().await?;
    checked
}

#[cfg(all(test, feature = "webrtc", windows))]
fn keep_turn_listener_open(socket: &tokio::net::UdpSocket) -> std::io::Result<()> {
    use std::{ffi::c_void, io, os::windows::io::AsRawSocket, ptr::null_mut};

    #[link(name = "ws2_32")]
    unsafe extern "system" {
        fn WSAIoctl(
            socket: usize,
            control: u32,
            input: *const u32,
            input_len: u32,
            output: *mut c_void,
            output_len: u32,
            written: *mut u32,
            overlapped: *mut c_void,
            completion: *mut c_void,
        ) -> i32;
        fn WSAGetLastError() -> i32;
    }

    // ponytail: suppress Windows' UDP reset after the fixture replies to a just-closed allocation.
    const SIO_UDP_CONNRESET: u32 = 0x9800_000c;
    let reset = 0u32;
    let mut written = 0;
    // SAFETY: the socket stays open, and the synchronous call can use both live DWORDs.
    let result = unsafe {
        WSAIoctl(
            socket.as_raw_socket() as usize,
            SIO_UDP_CONNRESET,
            &reset,
            4,
            null_mut(),
            0,
            &mut written,
            null_mut(),
            null_mut(),
        )
    };
    if result != 0 {
        // SAFETY: reads the current thread's Winsock error after WSAIoctl failed.
        return Err(io::Error::from_raw_os_error(unsafe { WSAGetLastError() }));
    }
    Ok(())
}

#[cfg(all(test, feature = "webrtc"))]
async fn check_paired_web_rtc(
    turn: Option<(super::rtc::Turn, &webrtc::turn::server::Server)>,
) -> Result<()> {
    use super::rtc;
    use axum::http::HeaderValue;
    use reqwest::{Method, StatusCode, header};
    use tokio::{net::UdpSocket, sync::oneshot};
    use webrtc::stun::{
        agent::TransactionId,
        message::{BINDING_REQUEST, BINDING_SUCCESS, Getter, Message},
        xoraddr::XorMappedAddress,
    };

    let root = tempfile::tempdir()?;
    let home = root.path().join("home");
    let peer = root.path().join("peer");
    let public = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let address = public.local_addr()?;
    let stun = tokio::spawn(rtc::serve_stun(UdpSocket::bind(address).await?));
    let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let transaction = TransactionId([7; 12]);
    let mut binding = Message::new();
    binding.build(&[Box::new(BINDING_REQUEST), Box::new(transaction)])?;
    socket.send_to(&binding.raw, address).await?;
    let mut bytes = [0; 512];
    let (read, source) = timeout(HANDSHAKE, socket.recv_from(&mut bytes)).await??;
    assert_eq!(source, address);
    let mut reply = Message {
        raw: bytes[..read].to_vec(),
        ..Message::new()
    };
    reply.decode()?;
    assert_eq!(reply.typ, BINDING_SUCCESS);
    assert_eq!(reply.transaction_id, transaction);
    let mut mapped = XorMappedAddress::default();
    mapped.get_from(&reply)?;
    assert_eq!(
        SocketAddr::new(mapped.ip, mapped.port),
        socket.local_addr()?
    );

    let url = public_url("127.0.0.1", address.port())?;
    let (tls, pin) = lan::device_tls(root.path(), "control.json", hostname(&url)).await?;
    let token = devices::secret().map_err(|error| anyhow::anyhow!(error.message))?;
    let transport = tokio::spawn(serve(
        public,
        TlsAcceptor::from(tls.get_inner()),
        token.clone(),
    ));
    save_setup(&home, setup_link(&url, &pin, &token)?.as_str()).await?;
    let relay = Home::open(&home, None).await?.context("中继未启用")?;
    let site = relay.site.clone();
    let mut host = super::Host::open(home)?;
    let turn_server = turn.map(|(config, server)| {
        host.turn = Some(config);
        server
    });
    let (code, _) = host
        .new_device_invite()
        .map_err(|error| anyhow::anyhow!(error.message))?;
    let admin = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let admin_address = admin.local_addr()?;
    let admin_token = "owner-secret-for-webrtc-integration";
    let (stop, stopped) = oneshot::channel();
    let service = tokio::spawn(super::serve(
        admin,
        HeaderValue::from_str(&format!("Bearer {admin_token}"))?,
        host,
        None,
        Some(relay),
        async {
            let _ = stopped.await;
        },
    ));
    let invite = lan::invite_link(&code, None, None, Some(&site))?;
    let device = pairing::pair(&peer, invite.as_str(), "WebRTC test").await?;
    let unauthenticated = pairing::client(&url, Some(&site.fingerprint), false)?;
    assert_eq!(
        unauthenticated
            .get(url.join("v1/rtc")?)
            .header(header::ACCEPT, "application/vnd.mocon.turn+json")
            .send()
            .await?
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let connection = pairing::saved_connection(&peer)?;
    let legacy = connection
        .send(Method::GET, "v1/rtc", |request| request)
        .await?;
    assert_eq!(legacy.status(), StatusCode::NO_CONTENT);
    let supported = connection
        .send(Method::GET, "v1/rtc", |request| {
            request.header(header::ACCEPT, "application/vnd.mocon.turn+json")
        })
        .await?;
    if turn_server.is_some() {
        assert_eq!(supported.status(), StatusCode::OK);
        assert_eq!(
            supported.headers().get(header::CACHE_CONTROL).unwrap(),
            "no-store"
        );
        let offer: serde_json::Value = supported.json().await?;
        assert_eq!(offer["relay_only"], true);
        let expires = offer["username"]
            .as_str()
            .context("TURN username missing")?
            .parse::<u64>()?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs();
        assert!((now + 840..=now + 900).contains(&expires));
    } else {
        assert_eq!(supported.status(), StatusCode::NO_CONTENT);
    }
    let read_tasks = || connection.send(Method::GET, "v1/tasks", |request| request);
    let ready = || async {
        timeout(Duration::from_secs(22), async {
            loop {
                read_tasks().await?.error_for_status()?;
                if let Some(route) = connection.rtc_route().await {
                    return Ok::<_, anyhow::Error>(route);
                }
                sleep(Duration::from_millis(100)).await;
            }
        })
        .await
        .context("WebRTC 直连未就绪")?
    };

    let first = ready().await?;
    first.disconnect();
    timeout(HANDSHAKE, async {
        while !first.disconnected() {
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await?;
    assert_eq!(read_tasks().await?.status(), StatusCode::OK);
    let direct = ready().await?;
    assert_eq!(direct.relay_pair, turn_server.is_some());
    if let Some(server) = turn_server {
        assert!(server.get_allocations_info(None).await?.len() >= 2);
    }
    transport.abort();
    let _ = transport.await;
    assert!(
        unauthenticated
            .get(url.join("v1/rtc")?)
            .send()
            .await
            .is_err()
    );
    let reply: serde_json::Value =
        crate::run::portable::read_reply(read_tasks().await?, 4096).await?;
    assert!(reply["tasks"].is_array());

    reqwest::Client::builder()
        .no_proxy()
        .build()?
        .delete(format!("http://{admin_address}/v1/devices/{device}"))
        .bearer_auth(admin_token)
        .send()
        .await?
        .error_for_status()?;
    timeout(Duration::from_secs(12), async {
        while !direct.disconnected() {
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .context("撤销设备未关闭直连")?;
    stop.send(()).unwrap();
    timeout(Duration::from_secs(10), service).await???;
    stun.abort();
    Ok(())
}
