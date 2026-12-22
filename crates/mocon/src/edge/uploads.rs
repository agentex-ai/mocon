use super::{ApiError, ApiResult, Client, Filens, Host, Ocr, Reply, devices, dispatch, ok};
use crate::{
    plugins::{MAX_CONVERTER_PACKAGE, office, video},
    run::{
        Attachment, DocumentFormat, LOCAL_TEXT_EXTENSIONS, MAX_ATTACHMENTS, MAX_DOCUMENT_PREVIEW,
        MAX_LOCAL_TEXT,
    },
    store::{MAX_LIBRARY_BYTES, MAX_LIBRARY_FILES},
};
use anyhow::Context;
use axum::{
    Extension, Json, Router,
    body::{BodyDataStream, Bytes},
    extract::{Path, Query, Request, State},
    http::StatusCode,
    routing::{delete, get, post},
};
use futures_util::StreamExt;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{Read as _, Seek as _, SeekFrom, Write as _},
    path::Path as FilePath,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncSeekExt, AsyncWriteExt},
    sync::{Mutex, OwnedMutexGuard, Semaphore},
};

const UPLOAD_TTL: Duration = Duration::from_secs(30 * 60);
const CHUNK_LIMIT: usize = 4 * 1024 * 1024;
const IMAGE_FORMATS: &[&str] = &["png", "jpg", "jpeg"];

pub(super) fn basic_formats() -> impl Iterator<Item = &'static str> {
    LOCAL_TEXT_EXTENSIONS.iter().chain(IMAGE_FORMATS).copied()
}

pub(super) fn library_formats(filens: Option<&Filens>) -> impl Iterator<Item = &'static str> + '_ {
    LOCAL_TEXT_EXTENSIONS
        .iter()
        .copied()
        .chain(filens.into_iter().flat_map(Filens::edge_formats))
}

#[derive(Clone)]
pub(super) struct Uploads {
    pub(super) client: Client,
    filens: Option<Filens>,
    ocr: Option<Ocr>,
    video_audio: bool,
    native_originals: Vec<DocumentFormat>,
    pub(super) readers: Arc<Semaphore>,
}

impl Uploads {
    pub(super) async fn current(client: Client) -> ApiResult<Self> {
        dispatch(client.clone(), move |host| Ok(Self::new(client, host))).await
    }

    fn new(client: Client, host: &Host) -> Self {
        Self {
            client,
            filens: host.filens.clone(),
            ocr: host.ocr.clone(),
            video_audio: host
                .workflows
                .iter()
                .any(|workflow| workflow.video_compositor().is_some()),
            native_originals: host.native_original_uploads().collect(),
            readers: Arc::clone(&host.upload_readers),
        }
    }

    fn native_format(&self, extension: &str) -> Option<DocumentFormat> {
        self.native_originals
            .iter()
            .copied()
            .find(|format| format.extension() == extension)
    }
}

pub(super) struct PendingUpload {
    pub attachment: Attachment,
    pub owner: Option<String>,
    pub library: bool,
    created: Instant,
}

pub(super) type Sessions = BTreeMap<String, UploadEntry>;

pub(super) struct UploadEntry {
    owner: Option<String>,
    library: bool,
    session: Arc<Mutex<UploadSession>>,
}

struct UploadSession {
    input: Option<File>,
    name: String,
    size: u64,
    sha256: String,
    offset: u64,
    updated: Instant,
    result: Option<Value>,
}

impl UploadSession {
    fn snapshot(&self, id: &str) -> Value {
        json!({
            "session_id":id, "offset":self.offset, "size":self.size, "chunk_limit":CHUNK_LIMIT,
            "upload":self.result, "expires_in":UPLOAD_TTL.saturating_sub(self.updated.elapsed()).as_secs()
        })
    }
}

pub(super) fn prune_sessions(sessions: &mut Sessions) {
    sessions.retain(|_, session| {
        session
            .session
            .try_lock()
            .map_or(true, |session| session.updated.elapsed() < UPLOAD_TTL)
    });
}

impl PendingUpload {
    pub fn expired(&self) -> bool {
        self.created.elapsed() >= UPLOAD_TTL
    }
}

pub(super) fn routes() -> Router<Client> {
    Router::new()
        .route("/v1/uploads", post(upload))
        .route("/v1/upload-sessions", post(create_session))
        .route(
            "/v1/upload-sessions/{id}",
            get(progress).patch(append).delete(cancel_session),
        )
        .route("/v1/upload-sessions/{id}/complete", post(complete))
        .route("/v1/uploads/{id}", delete(discard))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileName {
    name: String,
}

pub(super) fn valid_name(name: &str) -> bool {
    !name.trim().is_empty()
        && name.chars().count() <= 256
        && !name
            .chars()
            .any(|c| c.is_control() || c == '/' || c == '\\')
        && !matches!(name, "." | "..")
}

pub(super) fn document_input(state: &Uploads, name: &str) -> ApiResult<String> {
    if !valid_name(name) {
        return Err(ApiError::bad("文档需要有效的文件名"));
    }
    let path = FilePath::new(name);
    let extension = path
        .extension()
        .and_then(|part| part.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if basic_formats().any(|format| format == extension) {
        return Ok(extension);
    }
    if state.video_audio && video::is_wav(path) {
        return Ok("wav".into());
    }
    if state.native_format(&extension).is_some() {
        return Ok(extension);
    }
    let filens = state
        .filens
        .as_ref()
        .context("未安装 filens 文件插件")
        .map_err(ApiError::input)?;
    Filens::format(path)
        .filter(|source| filens.edge_formats().any(|format| format == source))
        .ok_or_else(|| ApiError::bad("当前 filens 插件无法读取该文档格式"))
}

pub(super) fn import(
    state: &Uploads,
    name: String,
    input: File,
    format: &str,
) -> anyhow::Result<Attachment> {
    if IMAGE_FORMATS.contains(&format) || LOCAL_TEXT_EXTENSIONS.contains(&format) {
        let mut bytes = Vec::new();
        input
            .take(MAX_LOCAL_TEXT as u64 + 1)
            .read_to_end(&mut bytes)?;
        anyhow::ensure!(bytes.len() <= MAX_LOCAL_TEXT, "附件超过 8 MiB");
        if IMAGE_FORMATS.contains(&format) {
            let kind = if format == "png" {
                image::ImageFormat::Png
            } else {
                image::ImageFormat::Jpeg
            };
            return Attachment::from_uploaded_photo(name, &bytes, kind);
        }
        // Validate text before dispatching to the common parser, which also accepts images.
        std::str::from_utf8(&bytes).context("文本附件须为 UTF-8")?;
        return Attachment::from_bytes(name, bytes);
    }
    if format == "wav" {
        return Attachment::from_wav(name, input);
    }
    if let Some(format) = state.native_format(format) {
        return Attachment::from_document(name, office::read_original_bytes(input, format)?, None);
    }
    state
        .filens
        .as_ref()
        .context("未安装 filens 文件插件")?
        .import_edge(name, input, format, state.ocr.as_ref())
}

pub(super) fn upload_limit(state: &Uploads, format: &str, size: u64) -> ApiResult<()> {
    let (limit, reason) = if state.native_format(format).is_some() {
        (MAX_DOCUMENT_PREVIEW, "Office 原件超过 8 MiB")
    } else if IMAGE_FORMATS.contains(&format) || LOCAL_TEXT_EXTENSIONS.contains(&format) {
        (MAX_LOCAL_TEXT as u64, "附件超过 8 MiB")
    } else if format == "wav" {
        (video::MAX_WAV as u64, "WAV 音轨超过 8 MiB")
    } else {
        (
            MAX_CONVERTER_PACKAGE,
            "文档超过 filens 处理包上限（256 MiB）",
        )
    };
    if size > limit {
        return Err(ApiError::new(StatusCode::PAYLOAD_TOO_LARGE, reason));
    }
    Ok(())
}

pub(super) fn reader_permit(
    readers: &Arc<Semaphore>,
) -> ApiResult<tokio::sync::OwnedSemaphorePermit> {
    Arc::clone(readers)
        .try_acquire_owned()
        .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "边缘端正在读取其他文档"))
}

async fn next_frame(stream: &mut BodyDataStream) -> ApiResult<Option<Bytes>> {
    tokio::time::timeout(Duration::from_secs(30), stream.next())
        .await
        .map_err(|_| ApiError::new(StatusCode::REQUEST_TIMEOUT, "上传连接空闲超时"))?
        .transpose()
        .map_err(|_| ApiError::bad("读取上传数据失败"))
}

async fn upload(
    State(client): State<Client>,
    Query(FileName { name }): Query<FileName>,
    request: Request,
) -> Reply {
    let state = Uploads::current(client).await?;
    let format = document_input(&state, &name)?;
    let reader = reader_permit(&state.readers)?;
    let mut input = tokio::fs::File::from_std(tempfile::tempfile().context("无法暂存文档")?);
    let mut hash = Sha256::new();
    hash.update(name.as_bytes());
    hash.update([0]);
    let mut size = 0u64;
    let mut stream = request.into_body().into_data_stream();
    while let Some(chunk) = next_frame(&mut stream).await? {
        size += chunk.len() as u64;
        upload_limit(&state, &format, size)?;
        hash.update(&chunk);
        input.write_all(&chunk).await.context("无法暂存文档")?;
    }
    if size == 0 {
        return Err(ApiError::bad("上传的文档为空"));
    }
    input.flush().await.context("无法写完暂存的文档")?;
    input.rewind().await.context("无法读取暂存的文档")?;
    let id = format!("{:x}", hash.finalize());
    let input = input.into_std().await;
    let client = state.client.clone();
    let attachment = tokio::task::spawn_blocking(move || {
        let _reader = reader;
        import(&state, name, input, &format)
    })
    .await
    .context("附件读取意外结束")?
    .map_err(ApiError::input)?;
    dispatch(client, move |host| {
        Ok((
            StatusCode::CREATED,
            Json(stage(host, id, attachment, None, false)?),
        ))
    })
    .await
}

pub(super) fn stage(
    host: &mut Host,
    id: String,
    attachment: Attachment,
    owner: Option<String>,
    library: bool,
) -> ApiResult<Value> {
    host.staged_uploads.retain(|_, upload| !upload.expired());
    let other = host
        .staged_uploads
        .iter()
        .filter(|(key, upload)| key.as_str() != id.as_str() && upload.library == library)
        .map(|(_, upload)| &upload.attachment);
    let limit = if library {
        MAX_LIBRARY_FILES
    } else {
        MAX_ATTACHMENTS * 2
    };
    if other.clone().count() >= limit {
        return Err(ApiError::conflict("暂存的文档过多，请先提交或移除附件"));
    }
    if library {
        if attachment.text().is_none_or(|text| text.trim().is_empty()) {
            return Err(ApiError::bad(format!(
                "「{}」没有可检索的正文",
                attachment.name
            )));
        }
        let bytes = other.map(Attachment::storage_bytes).sum::<usize>();
        if bytes + attachment.storage_bytes() > MAX_LIBRARY_BYTES {
            return Err(ApiError::conflict("知识库暂存的正文和预览超过 80 MiB"));
        }
    }
    let reply = json!({"upload_id": id, "name": attachment.name,
        "format": attachment.document_format().map(crate::run::DocumentFormat::extension),
        "preview": attachment.document.is_some(), "expires_in": UPLOAD_TTL.as_secs()});
    host.staged_uploads.insert(
        id,
        PendingUpload {
            attachment,
            owner,
            library,
            created: Instant::now(),
        },
    );
    Ok(reply)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StartUpload {
    name: String,
    size: u64,
    sha256: String,
    #[serde(default)]
    library: bool,
}

async fn create_session(
    State(client): State<Client>,
    device: Option<Extension<devices::Session>>,
    Json(input): Json<StartUpload>,
) -> Reply {
    if input.size == 0 {
        return Err(ApiError::bad("上传的文档为空"));
    }
    if input.sha256.len() != 64 || !input.sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(ApiError::bad("sha256 需要 64 位十六进制字符"));
    }
    let sha256 = input.sha256.to_ascii_lowercase();
    let mut hash = Sha256::new();
    hash.update(b"upload-session\0");
    if input.library {
        hash.update(b"library\0");
    }
    let owner = device.as_ref().map(|session| session.id.clone());
    if let Some(owner) = &owner {
        hash.update(b"device\0");
        hash.update(owner.as_bytes());
        hash.update([0]);
    }
    hash.update(input.name.as_bytes());
    hash.update([0]);
    hash.update(input.size.to_le_bytes());
    hash.update(sha256.as_bytes());
    let id = format!("{:x}", hash.finalize());
    dispatch(client.clone(), move |host| {
        devices::require_current(device.clone())?;
        if input.library {
            host.require_library()?;
        }
        let mut state = Uploads::new(client, host);
        if input.library {
            state.native_originals.clear();
        }
        let format = document_input(&state, &input.name)?;
        if input.library && !library_formats(state.filens.as_ref()).any(|value| value == format) {
            return Err(ApiError::bad("该格式无法导入知识库正文"));
        }
        upload_limit(&state, &format, input.size)?;
        prune_sessions(&mut host.upload_sessions);
        if host.upload_sessions.contains_key(&id) {
            return ok(lock_session(host, &id, device.as_ref())?.snapshot(&id));
        }
        let same_kind = host
            .upload_sessions
            .values()
            .filter(|entry| entry.library == input.library);
        let limit = if input.library {
            MAX_LIBRARY_FILES
        } else {
            MAX_ATTACHMENTS
        };
        if same_kind.clone().count() >= limit
            || (input.library
                && same_kind
                    .filter(|entry| {
                        entry
                            .session
                            .try_lock()
                            .map_or(true, |session| session.input.is_some())
                    })
                    .count()
                    >= MAX_ATTACHMENTS)
        {
            return Err(ApiError::conflict("上传会话过多，请先提交或移除已有文档"));
        }
        let session = UploadSession {
            input: Some(tempfile::tempfile().context("无法暂存文档")?),
            name: input.name,
            size: input.size,
            sha256,
            offset: 0,
            updated: Instant::now(),
            result: None,
        };
        let reply = session.snapshot(&id);
        host.upload_sessions.insert(
            id,
            UploadEntry {
                owner,
                library: input.library,
                session: Arc::new(Mutex::new(session)),
            },
        );
        Ok((StatusCode::CREATED, Json(reply)))
    })
    .await
}

fn lock_session(
    host: &Host,
    id: &str,
    device: Option<&Extension<devices::Session>>,
) -> ApiResult<OwnedMutexGuard<UploadSession>> {
    if let Some(device) = device {
        device.require_current()?;
    }
    let expired = || ApiError::new(StatusCode::NOT_FOUND, "上传会话不存在或已过期");
    let entry = host
        .upload_sessions
        .get(id)
        .filter(|entry| entry.owner.as_deref() == device.map(|session| session.id.as_str()))
        .ok_or_else(expired)?;
    let guard = Arc::clone(&entry.session)
        .try_lock_owned()
        .map_err(|_| ApiError::conflict("上传会话正在处理请求"))?;
    if guard.updated.elapsed() >= UPLOAD_TTL {
        return Err(expired());
    }
    Ok(guard)
}

async fn progress(
    State(client): State<Client>,
    Path(id): Path<String>,
    device: Option<Extension<devices::Session>>,
) -> Reply {
    dispatch(client, move |host| {
        ok(lock_session(host, &id, device.as_ref())?.snapshot(&id))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Offset {
    offset: u64,
}

async fn append(
    State(client): State<Client>,
    Path(id): Path<String>,
    Query(Offset { offset }): Query<Offset>,
    device: Option<Extension<devices::Session>>,
    request: Request,
) -> Reply {
    let (session, readers) = dispatch(client, {
        let id = id.clone();
        let device = device.clone();
        move |host| {
            Ok((
                lock_session(host, &id, device.as_ref())?,
                Arc::clone(&host.upload_readers),
            ))
        }
    })
    .await?;
    if session.input.is_none() || session.offset == session.size {
        return Err(ApiError::conflict("文档已传完"));
    }
    if offset != session.offset {
        return Err(ApiError::conflict(&format!(
            "上传偏移已变更，当前为 {}",
            session.offset
        )));
    }
    let permit = reader_permit(&readers)?;
    let limit = (session.size - session.offset).min(CHUNK_LIMIT as u64) as usize;
    let mut bytes = Vec::new();
    let mut stream = request.into_body().into_data_stream();
    while let Some(frame) = next_frame(&mut stream).await? {
        if frame.len() > limit - bytes.len() {
            return Err(ApiError::new(
                StatusCode::PAYLOAD_TOO_LARGE,
                "分块超过 4 MiB 或文档剩余空间",
            ));
        }
        bytes.extend_from_slice(&frame);
    }
    if bytes.is_empty() {
        return Err(ApiError::bad("上传分块为空"));
    }
    let snapshot = tokio::task::spawn_blocking(move || {
        devices::require_current(device)?;
        let _permit = permit;
        let mut session = session;
        let input = session.input.as_mut().context("文档已传完")?;
        // ponytail: buffer one small chunk and publish the offset after a complete
        // write. A retry overwrites any bytes left by a failed write.
        input
            .seek(SeekFrom::Start(offset))
            .context("无法定位暂存的文档")?;
        input.write_all(&bytes).context("无法写入文档分块")?;
        session.offset += bytes.len() as u64;
        session.updated = Instant::now();
        Ok::<_, ApiError>(session.snapshot(&id))
    })
    .await
    .context("写入分块意外结束")??;
    ok(snapshot)
}

async fn complete(
    State(client): State<Client>,
    Path(id): Path<String>,
    device: Option<Extension<devices::Session>>,
) -> Reply {
    let (session, library, mut state) = dispatch(client.clone(), {
        let id = id.clone();
        let device = device.clone();
        move |host| {
            let session = lock_session(host, &id, device.as_ref())?;
            Ok((
                session,
                host.upload_sessions[&id].library,
                Uploads::new(client, host),
            ))
        }
    })
    .await?;
    if let Some(reply) = &session.result {
        return ok(reply.clone());
    }
    if session.offset != session.size {
        return Err(ApiError::conflict("文档尚未传完"));
    }
    if library {
        state.native_originals.clear();
    }
    let format = document_input(&state, &session.name)?;
    let permit = reader_permit(&state.readers)?;
    let client = state.client.clone();
    let (mut session, attachment) = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let mut input = session
            .input
            .as_ref()
            .context("暂存文档不可用")?
            .try_clone()
            .context("无法读取暂存的文档")?;
        input.rewind().context("无法读取暂存的文档")?;
        let mut hash = Sha256::new();
        let size = std::io::copy(&mut input, &mut hash).context("无法校验暂存的文档")?;
        if size != session.size || format!("{:x}", hash.finalize()) != session.sha256 {
            return Err(ApiError::bad("文档 SHA-256 校验失败，请移除会话后重新上传"));
        }
        input.rewind().context("无法读取暂存的文档")?;
        let attachment =
            import(&state, session.name.clone(), input, &format).map_err(ApiError::input)?;
        Ok::<_, ApiError>((session, attachment))
    })
    .await
    .context("附件读取意外结束")??;
    dispatch(client, move |host| {
        let owner = device.as_ref().map(|session| session.id.clone());
        devices::require_current(device)?;
        let reply = stage(host, id, attachment, owner, library)?;
        session.input.take();
        session.result = Some(reply.clone());
        session.updated = Instant::now();
        Ok((StatusCode::CREATED, Json(reply)))
    })
    .await
}

async fn cancel_session(
    State(client): State<Client>,
    Path(id): Path<String>,
    device: Option<Extension<devices::Session>>,
) -> Reply {
    dispatch(client, move |host| {
        prune_sessions(&mut host.upload_sessions);
        if host.upload_sessions.contains_key(&id) {
            let session = lock_session(host, &id, device.as_ref())?;
            host.upload_sessions.remove(&id);
            if session.result.is_some() {
                host.staged_uploads.remove(&id);
            }
        }
        ok(json!({"session_id":id}))
    })
    .await
}

async fn discard(State(client): State<Client>, Path(id): Path<String>) -> Reply {
    dispatch(client, move |host| {
        if host
            .staged_uploads
            .get(&id)
            .is_some_and(|upload| upload.owner.is_none())
        {
            host.staged_uploads.remove(&id);
            host.upload_sessions.remove(&id);
        }
        ok(json!({"upload_id": id}))
    })
    .await
}
