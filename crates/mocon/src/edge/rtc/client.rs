use super::{
    CHANNEL, CONNECT, Peer, SIGNAL, SIGNAL_BYTES, STREAMS, Signal, TURN_REPLY, TURN_REPLY_BYTES,
    TurnCredentials, on_open, pipe, validate_sdp,
};
use crate::edge::{
    devices,
    pairing::pinned_tls,
    worker::{Endpoint, home_client},
};
use anyhow::{Context, Result, ensure};
use axum::http::uri::Authority;
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::{Proxy, StatusCode};
use std::{net::Ipv4Addr, sync::Arc, time::Duration};
use subtle::ConstantTimeEq;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::Mutex,
    task::{JoinHandle, JoinSet},
    time::{Instant, timeout},
};
use webrtc::{
    data::data_channel::DataChannel,
    peer_connection::sdp::session_description::RTCSessionDescription,
};

pub(in crate::edge) struct Upgrade {
    pin: String,
    state: Mutex<UpgradeState>,
}

#[derive(Default)]
struct UpgradeState {
    next: Option<Instant>,
    attempt: Option<JoinHandle<Result<Arc<ClientRoute>>>>,
    active: Option<Arc<ClientRoute>>,
}

impl Drop for UpgradeState {
    fn drop(&mut self) {
        if let Some(attempt) = &self.attempt {
            attempt.abort();
        }
    }
}

pub(in crate::edge) struct ClientRoute {
    pub endpoint: Endpoint,
    proxy: JoinHandle<()>,
    #[cfg(test)]
    pub relay_pair: bool,
    #[cfg(feature = "foreground-worker")]
    pub info: ProxyInfo,
}

#[cfg(feature = "foreground-worker")]
#[derive(serde::Serialize, Clone)]
pub(crate) struct ProxyInfo {
    port: u16,
    realm: String,
    password: String,
}

impl Drop for ClientRoute {
    fn drop(&mut self) {
        self.proxy.abort();
    }
}

#[cfg(test)]
impl ClientRoute {
    pub(in crate::edge) fn disconnect(&self) {
        self.proxy.abort();
    }

    pub(in crate::edge) fn disconnected(&self) -> bool {
        self.proxy.is_finished()
    }
}

impl Upgrade {
    pub(in crate::edge) fn new(pin: String) -> Self {
        Self {
            pin,
            state: Mutex::new(UpgradeState::default()),
        }
    }

    pub(in crate::edge) async fn route(
        &self,
        base: &Endpoint,
        token: &str,
    ) -> Option<Arc<ClientRoute>> {
        let mut state = self.state.lock().await;
        if state
            .active
            .as_ref()
            .is_some_and(|route| route.proxy.is_finished())
        {
            state.active = None;
            state.next = None;
        }
        if state.attempt.as_ref().is_some_and(JoinHandle::is_finished) {
            let attempt = state.attempt.take().unwrap();
            let finished = attempt.await;
            #[cfg(test)]
            if let Ok(Err(error)) = &finished {
                eprintln!("WebRTC 握手失败：{error:#}");
            }
            if let Ok(Ok(route)) = finished {
                state.active = Some(route);
            }
        }
        if state.active.is_none()
            && state.attempt.is_none()
            && state.next.is_none_or(|next| Instant::now() >= next)
        {
            // ponytail: one offer in flight per client. Use retry backoff if large deployments need it.
            state.next = Some(Instant::now() + Duration::from_secs(30));
            let (base, token, pin) = (base.clone(), token.to_owned(), self.pin.clone());
            state.attempt = Some(tokio::spawn(async move {
                timeout(Duration::from_secs(18), connect(base, &token, &pin)).await?
            }));
        }
        state.active.clone()
    }

    pub(in crate::edge) async fn failed(&self, route: &Arc<ClientRoute>) {
        let mut state = self.state.lock().await;
        if state
            .active
            .as_ref()
            .is_some_and(|active| Arc::ptr_eq(active, route))
        {
            state.active = None;
            state.next = Some(Instant::now() + Duration::from_secs(3));
        }
    }

    #[cfg(feature = "foreground-worker")]
    pub(in crate::edge) async fn failed_proxy(&self, port: u16) {
        let mut state = self.state.lock().await;
        if state
            .active
            .as_ref()
            .is_some_and(|route| route.info.port == port)
        {
            state.active = None;
            state.next = Some(Instant::now() + Duration::from_secs(3));
        }
    }
}

async fn connect(base: Endpoint, token: &str, pin: &str) -> Result<Arc<ClientRoute>> {
    let signal_url = base.url.join(SIGNAL)?;
    let supported = base
        .client
        .get(signal_url.clone())
        .bearer_auth(token)
        .header(reqwest::header::ACCEPT, TURN_REPLY)
        .timeout(Duration::from_secs(3))
        .send()
        .await?;
    let turn = match supported.status() {
        StatusCode::NO_CONTENT => None,
        StatusCode::OK => Some(
            crate::run::portable::read_reply::<TurnCredentials>(supported, TURN_REPLY_BYTES)
                .await?,
        ),
        _ => anyhow::bail!("家庭节点未提供 WebRTC 信令"),
    };

    let peer = Peer::open(&base.url, turn.as_ref()).await?;
    let initial = peer.connection.create_data_channel(CHANNEL, None).await?;
    let first = on_open(&initial);
    let offer = peer
        .local(peer.connection.create_offer(None).await?)
        .await?;
    let response = base
        .client
        .post(signal_url)
        .bearer_auth(token)
        .json(&offer)
        .send()
        .await?;
    let answer: Signal = crate::run::portable::read_reply(response, SIGNAL_BYTES * 2).await?;
    validate_sdp(&answer.sdp)?;
    peer.connection
        .set_remote_description(RTCSessionDescription::answer(answer.sdp)?)
        .await?;
    let first = timeout(CONNECT, first).await??;

    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let key = devices::secret().map_err(|error| anyhow::anyhow!(error.message))?;
    let realm = devices::secret().map_err(|error| anyhow::anyhow!(error.message))?;
    let address = listener.local_addr()?;
    let credentials = format!("Basic {}", STANDARD.encode(format!("mocon:{key}")));
    let host = base
        .url
        .host_str()
        .context("家庭节点缺少主机名")?
        .to_owned();
    let port = base
        .url
        .port_or_known_default()
        .context("家庭节点缺少端口")?;
    let proxy = Proxy::https(format!("http://{address}"))?.basic_auth("mocon", &key);
    let client = home_client()
        .proxy(proxy)
        .use_preconfigured_tls(pinned_tls(pin)?)
        .build()?;
    #[cfg(test)]
    let relay_pair = {
        use webrtc::ice_transport::ice_candidate_type::RTCIceCandidateType::Relay;
        peer.connection
            .sctp()
            .transport()
            .ice_transport()
            .get_selected_candidate_pair()
            .await
            .is_some_and(|pair| pair.local.typ == Relay && pair.remote.typ == Relay)
    };
    let proxy = tokio::spawn(serve_proxy(
        peer,
        listener,
        (host, port),
        credentials,
        realm.clone(),
        first,
    ));
    let route = Arc::new(ClientRoute {
        endpoint: Endpoint {
            url: base.url,
            client,
        },
        proxy,
        #[cfg(test)]
        relay_pair,
        #[cfg(feature = "foreground-worker")]
        info: ProxyInfo {
            port: address.port(),
            realm,
            password: key,
        },
    });
    // Probe the actual tunneled HTTPS endpoint using the same certificate pin and device token.
    let response = route
        .endpoint
        .client
        .get(route.endpoint.url.join("v1/capabilities")?)
        .timeout(Duration::from_secs(3))
        .bearer_auth(token)
        .send()
        .await?;
    ensure!(
        response.status().is_success(),
        "WebRTC 路径无法验证家庭节点"
    );
    Ok(route)
}

async fn serve_proxy(
    mut peer: Peer,
    listener: TcpListener,
    authority: (String, u16),
    credentials: String,
    realm: String,
    initial: Arc<DataChannel>,
) {
    let mut streams = JoinSet::new();
    let first = Arc::new(Mutex::new(Some(initial)));
    let credentials = Arc::new(credentials);
    let realm = Arc::new(realm);
    let authority = Arc::new(authority);
    loop {
        tokio::select! {
            biased;
            _ = peer.interrupted() => break,
            _ = streams.join_next(), if !streams.is_empty() => {},
            accepted = listener.accept() => {
                let Ok((mut socket, _)) = accepted else { break };
                if streams.len() >= STREAMS { continue; }
                let (pc, first, authority, credentials, realm) = (
                    peer.connection.clone(), first.clone(), authority.clone(), credentials.clone(), realm.clone(),
                );
                streams.spawn(async move {
                    let authorized = timeout(
                        Duration::from_secs(2),
                        accept_proxy(&mut socket, &authority, &credentials, &realm),
                    ).await;
                    if !matches!(authorized, Ok(Ok(()))) {
                        return;
                    }
                    let spare = first.lock().await.take();
                    let stream = match spare {
                        Some(stream) => stream,
                        None => {
                            let Ok(channel) = pc.create_data_channel(CHANNEL, None).await else { return };
                            match timeout(Duration::from_secs(2), on_open(&channel)).await {
                                Ok(Ok(stream)) => stream,
                                _ => {
                                    let _ = channel.close().await;
                                    return;
                                }
                            }
                        }
                    };
                    if socket.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n").await.is_ok() {
                        let _ = pipe(socket, stream).await;
                    } else {
                        let _ = stream.close().await;
                    }
                });
            }
        }
    }
}

async fn accept_proxy(
    socket: &mut TcpStream,
    expected: &(String, u16),
    credentials: &str,
    realm: &str,
) -> Result<()> {
    if read_connect(socket, expected, credentials).await? {
        return Ok(());
    }
    // Android may retry CONNECT on this socket after answering the challenge.
    socket.write_all(format!(
        "HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Basic realm=\"{realm}\"\r\nContent-Length: 0\r\n\r\n"
    ).as_bytes()).await?;
    ensure!(
        read_connect(socket, expected, credentials).await?,
        "本地代理授权无效"
    );
    Ok(())
}

async fn read_connect(
    socket: &mut TcpStream,
    expected: &(String, u16),
    credentials: &str,
) -> Result<bool> {
    let mut raw = Vec::with_capacity(512);
    while !raw.ends_with(b"\r\n\r\n") {
        ensure!(raw.len() < 2048, "本地代理请求头过长");
        raw.push(socket.read_u8().await?);
    }
    let mut lines = std::str::from_utf8(&raw)?.lines();
    let mut request = lines.next().context("缺少代理请求")?.split_whitespace();
    ensure!(
        request.next() == Some("CONNECT"),
        "本地代理仅接入设备 HTTPS"
    );
    let authority: Authority = request.next().context("缺少代理目标")?.parse()?;
    ensure!(
        authority.host().eq_ignore_ascii_case(&expected.0)
            && authority.port_u16().unwrap_or(443) == expected.1
            && request.next() == Some("HTTP/1.1")
            && request.next().is_none(),
        "本地代理目标无效"
    );
    Ok(lines
        .filter_map(|line| line.split_once(':'))
        .any(|(name, value)| {
            name.eq_ignore_ascii_case("proxy-authorization")
                && bool::from(value.trim().as_bytes().ct_eq(credentials.as_bytes()))
        }))
}

#[cfg(test)]
#[tokio::test]
async fn connect_can_answer_a_proxy_challenge_on_the_same_socket() -> Result<()> {
    use tokio::io::{AsyncBufReadExt, BufReader};

    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let address = listener.local_addr()?;
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await?;
        accept_proxy(
            &mut socket,
            &("home.test".into(), 443),
            "Basic test",
            "fixture",
        )
        .await
    });
    let mut socket = BufReader::new(TcpStream::connect(address).await?);
    socket
        .get_mut()
        .write_all(b"CONNECT home.test:443 HTTP/1.1\r\n\r\n")
        .await?;
    let (mut line, mut challenge) = (String::new(), String::new());
    timeout(Duration::from_secs(2), async {
        loop {
            ensure!(
                socket.read_line(&mut line).await? > 0,
                "proxy closed during challenge"
            );
            if line == "\r\n" {
                break;
            }
            challenge.push_str(&line);
            line.clear();
        }
        Ok::<(), anyhow::Error>(())
    })
    .await??;
    assert!(challenge.starts_with("HTTP/1.1 407 "));
    assert!(challenge.contains("Proxy-Authenticate: Basic realm=\"fixture\"\r\n"));
    socket
        .get_mut()
        .write_all(b"CONNECT home.test:443 HTTP/1.1\r\nProxy-Authorization: Basic test\r\n\r\n")
        .await?;
    timeout(Duration::from_secs(2), server).await???;
    Ok(())
}
