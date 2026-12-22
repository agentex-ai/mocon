use super::{
    ApiError, ApiResult, Client, Host, Reply, devices, dispatch, ok, pairing, uploads,
    worker::HomeConnection,
};
use crate::run::{Attachment, MAX_ATTACHMENTS, MAX_LOCAL_TEXT};
use anyhow::{Context, Result, ensure};
use axum::{
    Extension, Json, Router,
    body::{Bytes, to_bytes},
    extract::{DefaultBodyLimit, Path, Request, State},
    http::StatusCode,
    routing::{delete, get, post, put},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    future::Future,
    io::Read,
    path::{Path as FilePath, PathBuf},
    time::{Duration, Instant},
};
use tokio::sync::oneshot;

const OFFER_TTL: Duration = Duration::from_secs(20);
const READ_TIMEOUT: Duration = Duration::from_secs(12);
pub(crate) const MAX_SHARES: usize = 32;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Offer {
    recipient: String,
    name: String,
    size: usize,
    sha256: String,
}

pub(super) struct Share {
    offer: Offer,
    origin: Origin,
    generation: String,
    seen: Instant,
    pending: Option<ReadRequest>,
}

enum Origin {
    Peer(String),
    // ponytail: keep desktop snapshots for this node session. Persist them if
    // sharing needs to survive a restart.
    #[cfg(feature = "desktop")]
    Desktop(Bytes),
}

#[cfg(feature = "desktop")]
pub(crate) struct DesktopFileShare {
    pub id: String,
    pub recipient: String,
    pub name: String,
}

struct ReadRequest {
    ticket: String,
    result: oneshot::Sender<Bytes>,
}

pub(super) struct Received {
    pub file: Attachment,
    pub generation: String,
}

#[derive(Deserialize)]
struct Offering {
    resource_id: String,
    ticket: Option<String>,
}

pub(super) fn routes() -> Router<Client> {
    Router::new()
        .route("/v1/resources", get(list))
        .route("/v1/resources/recipients", get(recipients))
        .route(
            "/v1/resources/offer",
            post(offer).layer(DefaultBodyLimit::max(4096)),
        )
        .route("/v1/resources/{id}/delivery/{ticket}", put(deliver))
        .route("/v1/resources/{id}", delete(withdraw))
}

async fn recipients(
    State(client): State<Client>,
    Extension(device): Extension<devices::Session>,
) -> Reply {
    dispatch(client, move |host| {
        device.require_current()?;
        let mut devices = host.history.edge_devices()?;
        devices.retain(|other| other.id != device.id);
        ok(json!({"devices": devices}))
    })
    .await
}

fn valid_hex(value: &str, len: usize) -> bool {
    value.len() == len
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn unavailable() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "共享文件不可用或未授权给此设备")
}

impl Share {
    pub(super) fn expired(&self) -> bool {
        match self.origin {
            Origin::Peer(_) => self.seen.elapsed() >= OFFER_TTL,
            #[cfg(feature = "desktop")]
            Origin::Desktop(_) => false,
        }
    }

    pub(super) fn involves(&self, device: &str) -> bool {
        self.owned_by(device) || self.offer.recipient == device
    }

    fn owned_by(&self, device: &str) -> bool {
        matches!(&self.origin, Origin::Peer(owner) if owner == device)
    }

    fn available_to(&self, device: &str) -> bool {
        self.offer.recipient == device && !self.expired()
    }
}

impl Host {
    pub(super) fn shared_file(&self, id: &str, recipient: &str) -> ApiResult<&Share> {
        self.file_shares
            .get(id)
            .filter(|share| share.available_to(recipient))
            .ok_or_else(unavailable)
    }

    fn register_file(&mut self, input: Offer, origin: Origin) -> ApiResult<(String, &mut Share)> {
        let owner = match &origin {
            Origin::Peer(owner) => Some(owner),
            #[cfg(feature = "desktop")]
            Origin::Desktop(_) => None,
        };
        let id = format!(
            "{:x}",
            Sha256::digest(
                serde_json::to_vec(&("file-share-v1", owner, &input))
                    .context("无法计算共享文件标识")?
            )
        );
        self.file_shares.retain(|_, share| !share.expired());
        if !self.file_shares.contains_key(&id) {
            if !self
                .history
                .edge_devices()?
                .iter()
                .any(|item| item.id == input.recipient)
            {
                return Err(unavailable());
            }
            if self.file_shares.len() >= MAX_SHARES {
                return Err(ApiError::conflict("共享文件数已达上限"));
            }
            self.file_shares.insert(
                id.clone(),
                Share {
                    offer: input,
                    origin,
                    generation: devices::secret()?,
                    seen: Instant::now(),
                    pending: None,
                },
            );
        }
        let share = self.file_shares.get_mut(&id).ok_or_else(unavailable)?;
        share.seen = Instant::now();
        Ok((id, share))
    }

    #[cfg(feature = "desktop")]
    pub(super) fn desktop_file_shares(&self) -> Vec<DesktopFileShare> {
        self.file_shares
            .iter()
            .filter(|(_, share)| matches!(share.origin, Origin::Desktop(_)))
            .map(|(id, share)| DesktopFileShare {
                id: id.clone(),
                recipient: share.offer.recipient.clone(),
                name: share.offer.name.clone(),
            })
            .collect()
    }

    #[cfg(feature = "desktop")]
    fn withdraw_desktop_file(&mut self, id: &str) {
        if self
            .file_shares
            .get(id)
            .is_some_and(|share| matches!(share.origin, Origin::Desktop(_)))
        {
            self.file_shares.remove(id);
        }
    }
}

#[cfg(feature = "desktop")]
impl super::DesktopHome {
    pub(crate) async fn share_file(&self, path: PathBuf, recipient: String) -> Result<()> {
        let (offer, snapshot) = tokio::task::spawn_blocking(move || read_file(&path, recipient))
            .await
            .context("读取共享文件意外结束")??;
        self.command(move |host| {
            host.register_file(offer, Origin::Desktop(snapshot))?;
            Ok(())
        })
        .await
    }

    pub(crate) async fn withdraw_file(&self, id: String) -> Result<()> {
        self.command(move |host| {
            host.withdraw_desktop_file(&id);
            Ok(())
        })
        .await
    }
}

#[cfg(feature = "desktop")]
impl super::DesktopPeer {
    pub(crate) async fn share_file(
        &self,
        path: PathBuf,
        recipient: String,
        stopped: oneshot::Receiver<()>,
        online: tokio::sync::watch::Sender<bool>,
    ) -> Result<()> {
        let (offer, snapshot) = tokio::task::spawn_blocking(move || read_file(&path, recipient))
            .await
            .context("读取共享文件意外结束")??;
        publish(
            self.connection.clone(),
            offer,
            snapshot,
            async {
                let _ = stopped.await;
                Ok(())
            },
            |id| {
                online.send_if_modified(|value| {
                    let next = id.is_some();
                    let changed = *value != next;
                    *value = next;
                    changed
                });
            },
        )
        .await
    }
}

impl Received {
    pub(super) fn require_grant(&self, host: &Host, id: &str, recipient: &str) -> ApiResult<()> {
        if host.shared_file(id, recipient)?.generation == self.generation {
            Ok(())
        } else {
            Err(unavailable())
        }
    }
}

async fn list(
    State(client): State<Client>,
    Extension(device): Extension<devices::Session>,
) -> Reply {
    dispatch(client, move |host| {
        device.require_current()?;
        let devices = host.history.edge_devices()?;
        let files: Vec<_> = host
            .file_shares
            .iter()
            .filter(|(_, share)| share.available_to(&device.id))
            .filter_map(|(id, share)| {
                let source = match &share.origin {
                    Origin::Peer(owner) => &devices.iter().find(|item| &item.id == owner)?.name,
                    #[cfg(feature = "desktop")]
                    Origin::Desktop(_) => "家庭节点",
                };
                Some(json!({
                    "id": id,
                    "name": share.offer.name,
                    "size": share.offer.size,
                    "source": source,
                }))
            })
            .collect();
        ok(json!({ "files": files, "attachment_limit": MAX_ATTACHMENTS }))
    })
    .await
}

async fn offer(
    State(client): State<Client>,
    Extension(device): Extension<devices::Session>,
    Json(input): Json<Offer>,
) -> Reply {
    if !valid_hex(&input.recipient, 32)
        || !uploads::valid_name(&input.name)
        || !(1..=MAX_LOCAL_TEXT).contains(&input.size)
        || !valid_hex(&input.sha256, 64)
    {
        return Err(ApiError::bad(
            "共享需要接收设备、有效文件名、字节数和 SHA-256",
        ));
    }
    dispatch(client, move |host| {
        device.require_current()?;
        let (id, share) = host.register_file(input, Origin::Peer(device.id))?;
        let ticket = share
            .pending
            .as_ref()
            .filter(|read| !read.result.is_closed())
            .map(|read| read.ticket.as_str());
        ok(json!({"resource_id":id, "ticket":ticket}))
    })
    .await
}

async fn withdraw(
    State(client): State<Client>,
    Extension(device): Extension<devices::Session>,
    Path(id): Path<String>,
) -> Reply {
    dispatch(client, move |host| {
        device.require_current()?;
        if host
            .file_shares
            .get(&id)
            .is_some_and(|share| share.owned_by(&device.id))
        {
            host.file_shares.remove(&id);
        }
        ok(json!({ "resource_id": id }))
    })
    .await
}

impl Share {
    fn has_read(&self, owner: &str, ticket: &str) -> bool {
        self.owned_by(owner)
            && !self.expired()
            && self
                .pending
                .as_ref()
                .is_some_and(|read| read.ticket == ticket && !read.result.is_closed())
    }
}

async fn deliver(
    State(client): State<Client>,
    Extension(device): Extension<devices::Session>,
    Path((id, ticket)): Path<(String, String)>,
    request: Request,
) -> Reply {
    let (size, sha256) = dispatch(client.clone(), {
        let (device, id, ticket) = (device.clone(), id.clone(), ticket.clone());
        move |host| {
            device.require_current()?;
            let share = host
                .file_shares
                .get(&id)
                .filter(|share| share.has_read(&device.id, &ticket))
                .ok_or_else(unavailable)?;
            Ok((share.offer.size, share.offer.sha256.clone()))
        }
    })
    .await?;
    let body = tokio::time::timeout(READ_TIMEOUT, to_bytes(request.into_body(), size))
        .await
        .map_err(|_| ApiError::new(StatusCode::REQUEST_TIMEOUT, "共享文件传输超时"))?
        .map_err(|_| ApiError::bad("共享文件传输中断或超出预期大小"))?;
    if body.len() != size || format!("{:x}", Sha256::digest(&body)) != sha256 {
        return Err(ApiError::bad("共享文件大小或 SHA-256 与授权时的版本不符"));
    }
    dispatch(client, move |host| {
        device.require_current()?;
        let read = host
            .file_shares
            .get_mut(&id)
            .filter(|share| share.has_read(&device.id, &ticket))
            .and_then(|share| share.pending.take())
            .ok_or_else(unavailable)?;
        read.result.send(body).map_err(|_| unavailable())?;
        ok(json!({ "resource_id": id }))
    })
    .await
}

pub(super) async fn fetch(
    client: Client,
    device: devices::Session,
    id: String,
) -> ApiResult<Received> {
    let (receive, name, generation) = dispatch(client, move |host| {
        device.require_current()?;
        let share = host
            .file_shares
            .get_mut(&id)
            .filter(|share| share.available_to(&device.id))
            .ok_or_else(unavailable)?;
        // ponytail: one pending read per publication. Fan out the same verified
        // payload if concurrent submissions for one publication become common.
        if share
            .pending
            .as_ref()
            .is_some_and(|read| !read.result.is_closed())
        {
            return Err(ApiError::conflict("此文件正在传输，请重试"));
        }
        let (send, receive) = oneshot::channel();
        match &share.origin {
            #[cfg(feature = "desktop")]
            Origin::Desktop(snapshot) => send.send(snapshot.clone()).map_err(|_| unavailable())?,
            Origin::Peer(_) => {
                share.pending = Some(ReadRequest {
                    ticket: devices::secret()?,
                    result: send,
                });
            }
        }
        Ok((receive, share.offer.name.clone(), share.generation.clone()))
    })
    .await?;
    let bytes = tokio::time::timeout(READ_TIMEOUT, receive)
        .await
        .map_err(|_| ApiError::new(StatusCode::GATEWAY_TIMEOUT, "源设备未及时发送共享文件"))?
        .map_err(|_| unavailable())?;
    let file = tokio::task::spawn_blocking(move || Attachment::from_bytes(name, bytes.to_vec()))
        .await
        .context("处理共享附件意外结束")?
        .map_err(ApiError::input)?;
    Ok(Received { file, generation })
}

fn read_file(path: &FilePath, recipient: String) -> Result<(Offer, Bytes)> {
    ensure!(valid_hex(&recipient, 32), "请输入已配对的接收设备 ID");
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| uploads::valid_name(name))
        .context("请选择文件名有效的文件")?
        .to_owned();
    ensure!(path.metadata()?.is_file(), "请选择一个普通文件");
    let mut data = Vec::new();
    File::open(path)?
        .take(MAX_LOCAL_TEXT as u64 + 1)
        .read_to_end(&mut data)?;
    ensure!(
        (1..=MAX_LOCAL_TEXT).contains(&data.len()),
        "共享文件须为 1 字节至 8 MiB"
    );
    Attachment::from_bytes(name.clone(), data.clone())
        .context("当前共享支持 UTF-8 正文、PNG 或 JPEG")?;
    let offer = Offer {
        recipient,
        name,
        size: data.len(),
        sha256: format!("{:x}", Sha256::digest(&data)),
    };
    Ok((offer, data.into()))
}

pub(crate) fn launch(path: PathBuf, recipient: String) -> Result<()> {
    let (offer, data) = read_file(&path, recipient)?;
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let mut shown = None;
            publish(
                pairing::connect_cli(None).await?,
                offer,
                data,
                async { tokio::signal::ctrl_c().await.map_err(anyhow::Error::from) },
                |id| {
                    if let Some(id) = id
                        && shown.as_deref() != Some(id)
                    {
                        println!("resource_id: {id}");
                        shown = Some(id.to_owned());
                    }
                },
            )
            .await
        })
}

async fn publish(
    connection: HomeConnection,
    offer: Offer,
    data: Bytes,
    shutdown: impl Future<Output = Result<()>>,
    mut report: impl FnMut(Option<&str>),
) -> Result<()> {
    let mut id = None;
    tokio::pin!(shutdown);
    let serve = async {
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            let response: Result<Offering> =
                connection.post("v1/resources/offer", &offer, 2048).await;
            let response = match response {
                Ok(offer) => offer,
                Err(error) => {
                    report(None);
                    if error
                        .downcast_ref::<reqwest::Error>()
                        .and_then(reqwest::Error::status)
                        .is_some_and(|status| {
                            matches!(status.as_u16(), 400 | 401 | 403 | 404 | 422)
                        })
                    {
                        return Err(error).context("家庭节点拒绝了共享请求");
                    }
                    eprintln!("暂时无法更新共享：{error:#}");
                    continue;
                }
            };
            ensure!(
                valid_hex(&response.resource_id, 64),
                "家庭节点返回了无效文件标识"
            );
            if id.as_deref() != Some(response.resource_id.as_str()) {
                id = Some(response.resource_id.clone());
            }
            report(Some(&response.resource_id));
            if let Some(ticket) = response.ticket {
                ensure!(
                    devices::valid_secret(&ticket),
                    "家庭节点返回了无效的读取请求"
                );
                let path = format!("v1/resources/{}/delivery/{ticket}", response.resource_id);
                let response = connection
                    .send(reqwest::Method::PUT, &path, |request| {
                        request.body(data.clone())
                    })
                    .await;
                if let Err(error) = response.and_then(|response| Ok(response.error_for_status()?)) {
                    eprintln!("共享文件暂未送达：{error:#}");
                }
            }
        }
    };
    let result = tokio::select! {
        biased;
        result = &mut shutdown => result,
        result = serve => result,
    };
    if let Some(id) = id {
        let _ = connection
            .send(
                reqwest::Method::DELETE,
                &format!("v1/resources/{id}"),
                |request| request.timeout(Duration::from_secs(3)),
            )
            .await;
    }
    result
}
