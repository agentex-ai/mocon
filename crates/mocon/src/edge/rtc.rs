use super::{ApiError, Client, Reply, devices, ok};
use anyhow::{Context, Result, ensure};
use axum::{
    Extension, Json, Router,
    body::Bytes,
    extract::DefaultBodyLimit,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{Arc, Mutex, Weak},
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpStream, UdpSocket},
    sync::{Semaphore, oneshot, watch},
    time::{Instant, sleep, timeout},
};
use url::Url;
use webrtc::{
    api::{APIBuilder, setting_engine::SettingEngine},
    data::data_channel::DataChannel,
    data_channel::RTCDataChannel,
    ice::{
        mdns::MulticastDnsMode,
        network_type::NetworkType,
        url::{ProtoType, SchemeType, Url as IceUrl},
    },
    ice_transport::ice_server::RTCIceServer,
    peer_connection::{
        RTCPeerConnection, configuration::RTCConfiguration,
        peer_connection_state::RTCPeerConnectionState as PeerState,
        policy::ice_transport_policy::RTCIceTransportPolicy,
        sdp::session_description::RTCSessionDescription,
    },
    stun::{
        fingerprint::FINGERPRINT,
        message::{BINDING_REQUEST, BINDING_SUCCESS, Message},
        xoraddr::XorMappedAddress,
    },
    turn::auth::generate_long_term_credentials,
};

#[path = "rtc/client.rs"]
mod client;
#[cfg(test)]
pub(super) use client::ClientRoute;
#[cfg(feature = "foreground-worker")]
pub(crate) use client::ProxyInfo;
pub(super) use client::Upgrade;

const SIGNAL: &str = "v1/rtc";
const TURN_REPLY: &str = "application/vnd.mocon.turn+json";
const TURN_REPLY_BYTES: usize = 1024;
const CHANNEL: &str = "mocon-https";
const SIGNAL_BYTES: usize = 24 * 1024;
const GATHER: Duration = Duration::from_secs(4);
const CONNECT: Duration = Duration::from_secs(8);
const STREAMS: usize = 8;
const CHUNK: usize = 16 * 1024;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Signal {
    sdp: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TurnConfig {
    url: String,
    secret_env: String,
    #[serde(default)]
    relay_only: bool,
}

impl TurnConfig {
    pub(super) fn load(self) -> Result<Turn> {
        ensure!(
            !self.secret_env.is_empty()
                && self
                    .secret_env
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_'),
            "TURN 密钥环境变量名无效"
        );
        let secret = std::env::var(&self.secret_env).context("缺少 TURN 密钥环境变量")?;
        Turn::new(&self.url, secret, self.relay_only)
    }
}

pub(super) struct Turn {
    url: String,
    secret: String,
    relay_only: bool,
}

impl Turn {
    pub(super) fn new(url: &str, secret: String, relay_only: bool) -> Result<Self> {
        ensure!(
            (32..=1024).contains(&secret.len())
                && secret.bytes().all(|byte| byte.is_ascii_graphic()),
            "TURN 密钥须为至少 32 个可见 ASCII 字符"
        );
        Ok(Self {
            url: turn_url(url)?.to_string(),
            secret,
            relay_only,
        })
    }

    fn credentials(&self) -> Result<TurnCredentials> {
        // ponytail: issue coturn REST credentials with one lifetime for the household.
        // A deployment that needs per-device TURN quotas can add distinct username suffixes.
        let (username, password) =
            generate_long_term_credentials(&self.secret, Duration::from_secs(900))?;
        Ok(TurnCredentials {
            url: self.url.clone(),
            username,
            password,
            relay_only: self.relay_only,
        })
    }
}

fn turn_url(value: &str) -> Result<IceUrl> {
    ensure!(
        value.len() <= 256 && !value.contains(['@', '/', '#']) && value.trim() == value,
        "TURN 地址无效"
    );
    IceUrl::parse_url(value)
        .ok()
        .filter(|url| {
            url.scheme == SchemeType::Turn
                && url.proto == ProtoType::Udp
                && url.port != 0
                && !url.host.contains(':')
        })
        .context("TURN 需要 IPv4 或域名形式的 UDP 地址")
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct TurnCredentials {
    url: String,
    username: String,
    password: String,
    relay_only: bool,
}

impl TurnCredentials {
    fn ice_server(&self) -> Result<RTCIceServer> {
        let url = turn_url(&self.url)?;
        ensure!(
            self.username.parse::<u64>().is_ok()
                && self.password.len() == 28
                && self.password.bytes().all(|byte| byte.is_ascii_graphic()),
            "TURN 临时凭据无效"
        );
        Ok(RTCIceServer {
            urls: vec![url.to_string()],
            username: self.username.clone(),
            credential: self.password.clone(),
        })
    }
}

struct Peer {
    connection: Arc<RTCPeerConnection>,
    status: watch::Receiver<PeerState>,
}

impl Peer {
    async fn open(relay: &Url, turn: Option<&TurnCredentials>) -> Result<Self> {
        let host = relay.host_str().context("中继缺少主机名")?;
        let port = relay.port_or_known_default().context("中继缺少端口")?;
        let mut settings = SettingEngine::default();
        settings.detach_data_channels();
        settings.set_network_types(vec![NetworkType::Udp4]);
        settings.set_ice_multicast_dns_mode(MulticastDnsMode::Disabled);
        settings.set_ice_timeouts(
            Some(Duration::from_secs(5)),
            Some(Duration::from_secs(5)),
            Some(Duration::from_secs(2)),
        );
        #[cfg(test)]
        settings.set_include_loopback_candidate(true);
        let api = APIBuilder::new().with_setting_engine(settings).build();
        let relay_only = turn.is_some_and(|turn| turn.relay_only);
        let mut ice_servers = Vec::new();
        if !relay_only {
            ice_servers.push(RTCIceServer {
                urls: vec![format!("stun:{host}:{port}")],
                ..Default::default()
            });
        }
        if let Some(turn) = turn {
            ice_servers.push(turn.ice_server()?);
        }
        let connection = Arc::new(
            api.new_peer_connection(RTCConfiguration {
                ice_servers,
                ice_transport_policy: if relay_only {
                    RTCIceTransportPolicy::Relay
                } else {
                    RTCIceTransportPolicy::All
                },
                ..Default::default()
            })
            .await?,
        );
        let (changes, status) = watch::channel(connection.connection_state());
        connection.on_peer_connection_state_change(Box::new(move |state| {
            changes.send_replace(state);
            Box::pin(async {})
        }));
        Ok(Self { connection, status })
    }

    async fn local(&self, description: RTCSessionDescription) -> Result<Signal> {
        let mut gathered = self.connection.gathering_complete_promise().await;
        self.connection.set_local_description(description).await?;
        // Non-trickle SDP keeps signaling to one HTTP exchange. Use candidates already
        // gathered if the self-hosted UDP port is filtered.
        let _ = timeout(GATHER, gathered.recv()).await;
        let local = self
            .connection
            .local_description()
            .await
            .context("缺少本地 WebRTC 描述")?;
        validate_sdp(&local.sdp)?;
        Ok(Signal { sdp: local.sdp })
    }

    async fn interrupted(&mut self) {
        let _ = self
            .status
            .wait_for(|state| {
                matches!(
                    state,
                    PeerState::Disconnected | PeerState::Failed | PeerState::Closed
                )
            })
            .await;
    }
}

impl Drop for Peer {
    fn drop(&mut self) {
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            let connection = self.connection.clone();
            runtime.spawn(async move {
                let _ = connection.close().await;
            });
        }
    }
}

fn validate_sdp(sdp: &str) -> Result<()> {
    ensure!(sdp.len() <= SIGNAL_BYTES, "WebRTC 描述过长");
    let mut media = sdp.lines().filter(|line| line.starts_with("m="));
    ensure!(
        media
            .next()
            .is_some_and(|line| line.starts_with("m=application "))
            && media.next().is_none(),
        "仅支持一个设备数据通道"
    );
    ensure!(
        sdp.lines()
            .filter(|line| line.starts_with("a=candidate:"))
            .count()
            <= 24,
        "ICE 候选过多"
    );
    Ok(())
}

fn on_open(channel: &Arc<RTCDataChannel>) -> oneshot::Receiver<Arc<DataChannel>> {
    let (send, detach) = oneshot::channel();
    let weak = Arc::downgrade(channel);
    channel.on_open(Box::new(move || {
        Box::pin(async move {
            if let Some(channel) = weak.upgrade()
                && let Ok(stream) = channel.detach().await
            {
                if let Err(stream) = send.send(stream) {
                    let _ = stream.close().await;
                }
            }
        })
    }));
    detach
}

async fn pipe(socket: TcpStream, channel: Arc<DataChannel>) -> Result<()> {
    let (mut read, mut write) = socket.into_split();
    let outgoing = async {
        let mut frame = vec![0; CHUNK + 1];
        loop {
            let n = read.read(&mut frame[1..]).await?;
            // Keep SCTP buffering bounded even during an upload or a slow link.
            timeout(Duration::from_secs(10), async {
                while channel.buffered_amount() > 128 * 1024 {
                    sleep(Duration::from_millis(10)).await;
                }
            })
            .await?;
            frame[0] = u8::from(n == 0);
            channel
                .write(&Bytes::copy_from_slice(&frame[..n + 1]))
                .await?;
            if n == 0 {
                return Ok::<_, anyhow::Error>(());
            }
        }
    };
    let incoming = async {
        let mut frame = vec![0; CHUNK + 1];
        loop {
            let (n, string) = channel.read_data_channel(&mut frame).await?;
            ensure!(!string, "数据通道需要二进制帧");
            match &frame[..n] {
                [] | [1] => {
                    write.shutdown().await?;
                    return Ok::<_, anyhow::Error>(());
                }
                [0, data @ ..] if !data.is_empty() => write.write_all(data).await?,
                _ => anyhow::bail!("设备数据帧无效"),
            }
        }
    };
    let result = tokio::try_join!(outgoing, incoming);
    let _ = channel.close().await;
    result.map(|_| ())
}

#[derive(Clone)]
pub(super) struct Hub {
    target: SocketAddr,
    relay: Url,
    turn: Option<Arc<Turn>>,
    capacity: Arc<Semaphore>,
    devices: Arc<Mutex<HashMap<String, Weak<Semaphore>>>>,
    stopping: watch::Receiver<()>,
}

impl Hub {
    pub(super) fn routes(
        target: SocketAddr,
        relay: Url,
        turn: Option<Arc<Turn>>,
        stopping: watch::Receiver<()>,
    ) -> Router<Client> {
        debug_assert!(target.ip().is_loopback());
        Router::new()
            .route("/v1/rtc", get(support).post(offer))
            .layer(DefaultBodyLimit::max(SIGNAL_BYTES * 2))
            .layer(Extension(Self {
                target,
                relay,
                turn,
                stopping,
                capacity: Arc::new(Semaphore::new(8)),
                devices: Arc::new(Mutex::new(HashMap::new())),
            }))
    }
}

async fn support(
    Extension(hub): Extension<Hub>,
    Extension(device): Extension<devices::Session>,
    headers: HeaderMap,
) -> super::ApiResult<Response> {
    device.require_current()?;
    let cache = [(header::CACHE_CONTROL, "no-store")];
    if headers
        .get(header::ACCEPT)
        .is_some_and(|value| value == TURN_REPLY)
        && let Some(turn) = &hub.turn
    {
        let credentials = turn.credentials().map_err(ApiError::input)?;
        return Ok((cache, Json(credentials)).into_response());
    }
    Ok((StatusCode::NO_CONTENT, cache, ()).into_response())
}

async fn offer(
    Extension(hub): Extension<Hub>,
    Extension(mut device): Extension<devices::Session>,
    Json(input): Json<Signal>,
) -> Reply {
    device.require_current()?;
    validate_sdp(&input.sdp).map_err(ApiError::input)?;
    let offer =
        RTCSessionDescription::offer(input.sdp).map_err(|err| ApiError::bad(err.to_string()))?;
    let busy = || {
        ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "直连通道已满，可继续通过中继访问",
        )
    };
    let overall = hub
        .capacity
        .clone()
        .try_acquire_owned()
        .map_err(|_| busy())?;
    let limit = {
        let mut devices = hub.devices.lock().unwrap_or_else(|err| err.into_inner());
        devices.retain(|_, limit| limit.strong_count() != 0);
        let slot = devices.entry(device.id.clone()).or_default();
        slot.upgrade().unwrap_or_else(|| {
            let limit = Arc::new(Semaphore::new(2));
            *slot = Arc::downgrade(&limit);
            limit
        })
    };
    let per_device = limit.try_acquire_owned().map_err(|_| busy())?;
    let turn = hub.turn.as_deref().map(Turn::credentials).transpose()?;
    let mut peer = Peer::open(&hub.relay, turn.as_ref()).await?;
    let target = hub.target;
    let session = device.clone();
    let streams = Arc::new(Semaphore::new(STREAMS));
    peer.connection.on_data_channel(Box::new(move |channel| {
        let permit = if channel.label() == CHANNEL && session.require_current().is_ok() {
            streams.clone().try_acquire_owned().ok()
        } else {
            None
        };
        Box::pin(async move {
            if let Some(permit) = permit {
                let detached = on_open(&channel);
                tokio::spawn(async move {
                    let _permit = permit;
                    if let Ok(Ok(stream)) = timeout(CONNECT, detached).await {
                        match timeout(CONNECT, TcpStream::connect(target)).await {
                            Ok(Ok(socket)) => {
                                let _ = pipe(socket, stream).await;
                            }
                            _ => {
                                let _ = stream.close().await;
                            }
                        }
                    }
                });
            } else {
                tokio::spawn(async move {
                    let _ = channel.close().await;
                });
            }
        })
    }));
    let answer = async {
        peer.connection.set_remote_description(offer).await?;
        let answer = peer.connection.create_answer(None).await?;
        peer.local(answer).await
    }
    .await
    .map_err(|err| ApiError::bad(format!("无法协商 WebRTC：{err:#}")))?;
    device.require_current()?;
    let mut stopping = hub.stopping;
    tokio::spawn(async move {
        let (_overall, _per_device) = (overall, per_device);
        tokio::select! {
            _ = device.revoked() => {},
            _ = stopping.changed() => {},
            _ = async {
                if timeout(CONNECT, peer.status.wait_for(|state| *state == PeerState::Connected))
                    .await.is_ok_and(|result| result.is_ok())
                {
                    peer.interrupted().await;
                }
            } => {},
        }
        // Dropping the peer closes all channels on either revocation or shutdown.
    });
    ok(json!(answer))
}

pub(super) async fn serve_stun(socket: UdpSocket) -> Result<()> {
    let mut buffer = [0; 513];
    let mut window = Instant::now();
    let mut replies = 0;
    loop {
        let (size, address) = socket.recv_from(&mut buffer).await?;
        if !(20..=512).contains(&size)
            || size != 20 + u16::from_be_bytes([buffer[2], buffer[3]]) as usize
        {
            continue;
        }
        if window.elapsed() >= Duration::from_secs(1) {
            window = Instant::now();
            replies = 0;
        }
        if replies >= 256 {
            continue;
        }
        let mut request = Message {
            raw: buffer[..size].to_vec(),
            ..Message::new()
        };
        if request.decode().is_err() || request.typ != BINDING_REQUEST {
            continue;
        }
        let mut response = Message::new();
        response.build(&[
            Box::new(BINDING_SUCCESS),
            Box::new(request.transaction_id),
            Box::new(XorMappedAddress {
                ip: address.ip(),
                port: address.port(),
            }),
            Box::new(FINGERPRINT),
        ])?;
        replies += 1;
        let _ = socket.send_to(&response.raw, address).await;
    }
}
