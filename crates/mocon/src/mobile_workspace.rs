use crate::{
    edge::{HomeConnection, LocalHome, Pairing, pair_workspace},
    foreground::{MoconWorker, own_utf8, spawn_embedded_worker},
    plugins::{
        MAX_CONVERTER_PACKAGE,
        intent::{Candidate, Router as IntentRouter},
        software::host::LocalProject,
        video,
    },
    run::{
        DocumentFormat, MAX_DOCUMENT_PREVIEW, MAX_LOCAL_TEXT,
        portable::{read_reply, run_source_path},
    },
};
use anyhow::{Context, Result, ensure};
use reqwest::{Method, StatusCode, header};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    ffi::{CString, c_char},
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    ptr,
    sync::Mutex,
    time::Duration,
};
use tokio::runtime::{Builder, Runtime};

pub struct MoconWorkspace {
    project: Mutex<Option<LocalProject>>,
    runtime: Runtime,
    pairing: Pairing,
    connection: HomeConnection,
    local: Option<LocalHome>,
}

pub struct MoconIntent {
    router: IntentRouter,
    runtime: Runtime,
}

#[derive(Deserialize)]
struct DraftIntent {
    prompt: String,
    previous: Option<String>,
    workflows: Vec<Candidate>,
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_intent_open(directory: *const c_char) -> *mut MoconIntent {
    catch_unwind(AssertUnwindSafe(|| -> Option<MoconIntent> {
        // SAFETY: the caller keeps the NUL-terminated path valid for this call.
        let directory = unsafe { own_utf8(directory) }?;
        let runtime = runtime().ok()?;
        let router = IntentRouter::open_local_worker(Path::new(&directory)).ok()?;
        Some(MoconIntent { runtime, router })
    }))
    .ok()
    .flatten()
    .map_or(ptr::null_mut(), |intent| Box::into_raw(Box::new(intent)))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_intent_recommend(
    handle: *const MoconIntent,
    request: *const c_char,
) -> *mut c_char {
    reply(|| {
        // SAFETY: the client keeps the handle and request valid until this call returns.
        let intent = unsafe { handle.as_ref() }.context("Local recommendation is unavailable")?;
        let request = unsafe { own_utf8(request) }.context("Invalid recommendation request")?;
        ensure!(
            request.len() <= 128 * 1024,
            "Recommendation request is too large"
        );
        let request: DraftIntent = serde_json::from_str(&request)?;
        let prompt = request.prompt.trim();
        ensure!(
            !prompt.is_empty() && prompt.len() <= crate::run::MAX_PROMPT,
            "Invalid draft text"
        );
        let recommendation = intent.runtime.block_on(intent.router.recommend_menu(
            prompt,
            request.previous.as_deref(),
            &[],
            &request.workflows,
        ))?;
        Ok(recommendation.choice.into_json())
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_intent_close(handle: *mut MoconIntent) {
    if !handle.is_null() {
        // SAFETY: the client closes this handle once, after use.
        drop(unsafe { Box::from_raw(handle) });
    }
}

fn runtime() -> Result<Runtime> {
    Ok(Builder::new_current_thread().enable_all().build()?)
}

fn reply<T: Serialize>(run: impl FnOnce() -> Result<T>) -> *mut c_char {
    let output = match catch_unwind(AssertUnwindSafe(run)) {
        Ok(Ok(value)) => serde_json::to_string(&json!({ "data": value })),
        Ok(Err(error)) => {
            let status = error
                .downcast_ref::<reqwest::Error>()
                .and_then(reqwest::Error::status)
                .map(|status| status.as_u16());
            serde_json::to_string(&json!({ "error": error.to_string(), "status": status }))
        }
        Err(_) => Ok(r#"{"error":"Workspace operation failed"}"#.into()),
    };
    output
        .ok()
        .and_then(|json| CString::new(json).ok())
        .map_or(ptr::null_mut(), CString::into_raw)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_workspace_pair(
    invitation: *const c_char,
    name: *const c_char,
) -> *mut c_char {
    reply(|| {
        // SAFETY: the caller keeps the NUL-terminated arguments valid for this call.
        let invitation = unsafe { own_utf8(invitation) }.context("Invalid invitation")?;
        let name = unsafe { own_utf8(name) }.context("Invalid device name")?;
        runtime()?.block_on(pair_workspace(&invitation, &name))
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_workspace_open(pairing: *const c_char) -> *mut MoconWorkspace {
    catch_unwind(AssertUnwindSafe(|| -> Option<MoconWorkspace> {
        // SAFETY: the caller keeps the NUL-terminated pairing valid for this call.
        let pairing = unsafe { own_utf8(pairing) }?;
        if pairing.len() > 4096 {
            return None;
        }
        let pairing: Pairing = serde_json::from_str(&pairing).ok()?;
        let id = pairing.device_id.as_deref()?;
        if id.len() != 32 || !id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        // The workspace serves loopback previews and transport between native calls.
        let runtime = Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .ok()?;
        let connection = runtime.block_on(async { pairing.connection() }).ok()?;
        Some(MoconWorkspace {
            project: Mutex::new(None),
            runtime,
            pairing,
            connection,
            local: None,
        })
    }))
    .ok()
    .flatten()
    .map_or(ptr::null_mut(), |workspace| {
        Box::into_raw(Box::new(workspace))
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_workspace_open_local(
    directory: *const c_char,
) -> *mut MoconWorkspace {
    catch_unwind(AssertUnwindSafe(|| -> Option<*mut MoconWorkspace> {
        // SAFETY: the caller owns this NUL-terminated path for the duration of this call.
        let directory = unsafe { own_utf8(directory) }?;
        if directory.is_empty() {
            return None;
        }
        let token = LocalHome::token().ok()?;
        let home = LocalHome::start(PathBuf::from(directory), &token).ok()?;
        let credential = CString::new(
            json!({
                "home": format!("http://127.0.0.1:{}/", home.port),
                "local_only": true,
                "token": token,
                "device_id": "00000000000000000000000000000000",
            })
            .to_string(),
        )
        .ok()?;
        // SAFETY: the temporary credential stays live and the new handle has no callers yet.
        let handle = unsafe { mocon_workspace_open(credential.as_ptr()) };
        unsafe { handle.as_mut() }?.local = Some(home);
        Some(handle)
    }))
    .ok()
    .flatten()
    .unwrap_or(ptr::null_mut())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_workspace_set_local_model(
    handle: *mut MoconWorkspace,
    port: u16,
    bearer: *const c_char,
) -> bool {
    catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: the platform serializes calls to this handle.
        let Some(home) =
            (unsafe { handle.as_mut() }).and_then(|workspace| workspace.local.as_mut())
        else {
            return false;
        };
        let bearer = if port == 0 {
            String::new()
        } else {
            // SAFETY: the caller keeps the NUL-terminated string live during model setup.
            let Some(bearer) = (unsafe { own_utf8(bearer) }) else {
                return false;
            };
            bearer
        };
        home.model(port, &bearer).is_ok()
    }))
    .unwrap_or(false)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_workspace_request(
    handle: *const MoconWorkspace,
    path: *const c_char,
    body: *const c_char,
    idempotency_key: *const c_char,
) -> *mut c_char {
    reply(|| {
        // SAFETY: the client serializes workspace calls and keeps all arguments live.
        let workspace = unsafe { handle.as_ref() }.context("Workspace is disconnected")?;
        let path = unsafe { own_utf8(path) }.context("Invalid workspace path")?;
        ensure!(valid_workspace_path(&path), "Invalid workspace path");
        let update = if body.is_null() {
            None
        } else {
            let payload = unsafe { own_utf8(body) }.context("Invalid workspace request")?;
            let key = unsafe { own_utf8(idempotency_key) }.context("Missing action key")?;
            ensure!(
                payload.len() <= 2 * 1024 * 1024,
                "Workspace request is too large"
            );
            ensure!(valid_action_key(&key), "Invalid action key");
            Some((serde_json::from_str::<Value>(&payload)?, key))
        };
        let method = if update.is_some() {
            Method::POST
        } else {
            Method::GET
        };
        workspace.runtime.block_on(async {
            let response = workspace
                .connection
                .send(method, &path, |request| match &update {
                    Some((body, key)) => request.json(body).header("Idempotency-Key", key),
                    None => request,
                })
                .await?;
            read_reply::<Value>(response, 8 * 1024 * 1024).await
        })
    })
}

fn valid_workspace_path(path: &str) -> bool {
    let (route, query) = path.split_once('?').unwrap_or((path, ""));
    let allowed = |byte: u8| byte.is_ascii_alphanumeric() || b"/_?-=&".contains(&byte);
    path.starts_with("v1/")
        && path.len() <= 2048
        && route.bytes().all(allowed)
        && query
            .bytes()
            .all(|byte| allowed(byte) || b".%~".contains(&byte))
}

fn valid_action_key(key: &str) -> bool {
    (1..=128).contains(&key.len())
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_workspace_change_memory(
    handle: *const MoconWorkspace,
    path: *const c_char,
    body: *const c_char,
) -> *mut c_char {
    reply(|| {
        // SAFETY: the caller serializes workspace access and keeps the arguments alive.
        let workspace = unsafe { handle.as_ref() }.context("工作区未连接")?;
        let path = unsafe { own_utf8(path) }.context("记忆路径无效")?;
        let method = memory_operation(&path, !body.is_null())?;
        let payload = if body.is_null() {
            None
        } else {
            let data = unsafe { own_utf8(body) }.context("记忆内容无效")?;
            ensure!(data.len() <= 16 * 1024, "记忆请求过长");
            Some(serde_json::from_str::<Value>(&data)?)
        };
        write_workspace_entry(workspace, method, &path, payload)
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_workspace_search_knowledge(
    handle: *const MoconWorkspace,
    query: *const c_char,
    before: i64,
) -> *mut c_char {
    // SAFETY: the caller's workspace and query remain live for the forwarded call.
    unsafe { mocon_workspace_search_knowledge_filtered(handle, query, before, false) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_workspace_search_knowledge_filtered(
    handle: *const MoconWorkspace,
    query: *const c_char,
    before: i64,
    issues_only: bool,
) -> *mut c_char {
    reply(|| {
        // SAFETY: the caller serializes workspace access and keeps the arguments alive.
        let workspace = unsafe { handle.as_ref() }.context("工作区未连接")?;
        let query = unsafe { own_utf8(query) }.context("搜索词无效")?;
        let path = knowledge_search_path(&query, before, issues_only)?;
        workspace.runtime.block_on(async {
            let response = workspace
                .connection
                .send(Method::GET, &path, |request| request)
                .await?;
            read_reply::<Value>(response, 8 * 1024 * 1024).await
        })
    })
}

fn knowledge_search_path(query: &str, before: i64, issues_only: bool) -> Result<String> {
    ensure!(query.len() <= 4096 && before >= 0, "知识页搜索参数无效");
    let mut form = url::form_urlencoded::Serializer::new(String::new());
    form.append_pair("q", query);
    if before > 0 {
        form.append_pair("before", &before.to_string());
    }
    if issues_only {
        form.append_pair("issues_only", "true");
    }
    Ok(format!("v1/knowledge?{}", form.finish()))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_workspace_change_knowledge(
    handle: *const MoconWorkspace,
    path: *const c_char,
    body: *const c_char,
) -> *mut c_char {
    reply(|| {
        // SAFETY: the caller serializes workspace access and keeps the arguments alive.
        let workspace = unsafe { handle.as_ref() }.context("工作区未连接")?;
        let path = unsafe { own_utf8(path) }.context("知识页路径无效")?;
        ensure!(path.len() <= 64, "知识页路径无效");
        let payload = match path.split('/').collect::<Vec<_>>().as_slice() {
            ["v1", "runs", run, "knowledge"]
                if run.len() == 32
                    && run.bytes().all(|byte| byte.is_ascii_hexdigit())
                    && body.is_null() =>
            {
                None
            }
            ["v1", "knowledge", id]
                if id.bytes().all(|byte| byte.is_ascii_digit())
                    && id.parse::<i64>().is_ok_and(|id| id > 0) =>
            {
                let data = unsafe { own_utf8(body) }.context("知识页修订无效")?;
                ensure!(data.len() <= 2 * 1024 * 1024, "知识页修订过长");
                Some(serde_json::from_str::<Value>(&data)?)
            }
            ["v1", "knowledge", id, revision, "resolution"]
                if [id, revision].iter().all(|part| part.bytes().all(|byte| byte.is_ascii_digit())
                    && part.parse::<i64>().is_ok_and(|value| value > 0)) =>
            {
                let data = unsafe { own_utf8(body) }.context("复核结论无效")?;
                ensure!(data.len() <= 64 * 1024, "复核结论过长");
                Some(serde_json::from_str::<Value>(&data)?)
            }
            _ => anyhow::bail!("知识页路径无效"),
        };
        write_workspace_entry(workspace, Method::PUT, &path, payload)
    })
}

fn write_workspace_entry(
    workspace: &MoconWorkspace,
    method: Method,
    path: &str,
    payload: Option<Value>,
) -> Result<Value> {
    workspace.runtime.block_on(async {
        let response = workspace
            .connection
            .send(method, path, |request| match &payload {
                Some(payload) => request.json(payload),
                None => request,
            })
            .await?;
        if let Err(error) = response.error_for_status_ref()
            && response.content_length().is_some_and(|len| len <= 4096)
        {
            let message = response
                .json::<Value>()
                .await
                .ok()
                .and_then(|value| value["error"].as_str().map(str::to_owned));
            return match message {
                Some(message) => Err(error).context(message),
                None => Err(error.into()),
            };
        }
        read_reply::<Value>(response, 8 * 1024 * 1024).await
    })
}

fn memory_operation(path: &str, saving: bool) -> Result<Method> {
    ensure!(path.len() <= 100, "记忆路径无效");
    let positive = |value: &str| {
        value.bytes().all(|byte| byte.is_ascii_digit())
            && value.parse::<i64>().is_ok_and(|value| value > 0)
    };
    match (saving, path.split('/').collect::<Vec<_>>().as_slice()) {
        (true, ["v1", "runs", run, "memory", line])
            if run.len() == 32
                && run.bytes().all(|byte| byte.is_ascii_hexdigit())
                && positive(line) =>
        {
            Ok(Method::PUT)
        }
        (false, ["v1", "memories", id, revision]) if positive(id) && positive(revision) => {
            Ok(Method::DELETE)
        }
        _ => anyhow::bail!("记忆路径无效"),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_workspace_change_schedule(
    handle: *const MoconWorkspace,
    operation: *const c_char,
    schedule_id: *const c_char,
    revision: *const c_char,
    key: *const c_char,
    body: *const c_char,
) -> *mut c_char {
    reply(|| {
        // SAFETY: the caller serializes workspace access and keeps the UTF-8 arguments alive.
        let workspace = unsafe { handle.as_ref() }.context("工作区未连接")?;
        let operation = unsafe { own_utf8(operation) }.context("计划操作无效")?;
        let id = unsafe { own_utf8(schedule_id) }.context("计划标识无效")?;
        let revision = unsafe { own_utf8(revision) }.context("计划版本无效")?;
        let key = unsafe { own_utf8(key) }.context("缺少操作标识")?;
        let body = unsafe { own_utf8(body) }.context("计划设置无效")?;
        ensure!(valid_action_key(&key), "操作标识无效");
        let (method, path) = schedule_operation(&operation, &id, &revision)?;
        let payload = if matches!(operation.as_str(), "create" | "edit") {
            ensure!(body.len() <= 2 * 1024 * 1024, "计划设置过长");
            let value: Value = serde_json::from_str(&body)?;
            ensure!(value.is_object(), "需要计划设置对象");
            Some(value)
        } else {
            ensure!(body.is_empty(), "此计划操作无需正文");
            None
        };
        workspace.runtime.block_on(async {
            let response = workspace
                .connection
                .send(method, &path, |request| {
                    let mut request = request.header("Idempotency-Key", &key);
                    if !revision.is_empty() {
                        request = request.header(header::IF_MATCH, format!("\"{revision}\""));
                    }
                    if let Some(body) = &payload {
                        request = request.json(body);
                    }
                    request
                })
                .await?;
            read_reply::<Value>(response, 8 * 1024 * 1024).await
        })
    })
}

fn schedule_operation(operation: &str, id: &str, revision: &str) -> Result<(Method, String)> {
    if operation == "create" {
        ensure!(id.is_empty() && revision.is_empty(), "新计划无需标识和版本");
        return Ok((Method::POST, "v1/schedules".into()));
    }
    ensure!(
        id.len() == 32 && id.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "计划标识无效"
    );
    ensure!(
        revision.len() == 64 && revision.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "计划版本无效"
    );
    let path = format!("v1/schedules/{id}");
    match operation {
        "edit" => Ok((Method::PATCH, path)),
        "run" => Ok((Method::POST, format!("{path}/runs"))),
        "delete" => Ok((Method::DELETE, path)),
        _ => anyhow::bail!("计划操作无效"),
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_workspace_edit_task(
    handle: *const MoconWorkspace,
    task_id: *const c_char,
    change: *const c_char,
) -> *mut c_char {
    reply(|| {
        // SAFETY: the client keeps the workspace and UTF-8 arguments alive for this call.
        let workspace = unsafe { handle.as_ref() }.context("工作区未连接")?;
        let task_id = unsafe { own_utf8(task_id) }.context("无效的任务标识")?;
        ensure!(
            task_id.len() == 32 && task_id.bytes().all(|byte| byte.is_ascii_hexdigit()),
            "无效的任务标识"
        );
        let change = unsafe { own_utf8(change) }.context("无效的任务设置")?;
        ensure!(change.len() <= 4096, "任务设置过长");
        let change: Value = serde_json::from_str(&change)?;
        ensure!(change.is_object(), "需要任务设置对象");
        workspace.runtime.block_on(async {
            let response = workspace
                .connection
                .send(Method::PATCH, &format!("v1/tasks/{task_id}"), |req| {
                    req.json(&change)
                })
                .await?;
            read_reply::<Value>(response, 16 * 1024).await
        })
    })
}

#[derive(Deserialize)]
struct DocumentUpload {
    session_id: String,
    size: u64,
    offset: u64,
    chunk_limit: usize,
}

fn valid_upload_id(id: &str) -> bool {
    id.len() == 64 && id.bytes().all(|byte| byte.is_ascii_hexdigit())
}

async fn upload_document(
    connection: &HomeConnection,
    file: &Path,
    library: bool,
) -> Result<String> {
    let name = file
        .file_name()
        .and_then(|name| name.to_str())
        .context("文档缺少有效名称")?;
    let mut input = File::open(file).context("无法打开所选文档")?;
    let metadata = input.metadata()?;
    let size = metadata.len();
    ensure!(metadata.is_file() && size > 0, "请选择非空文档");
    ensure!(
        size <= MAX_CONVERTER_PACKAGE,
        "文档超过 filens 处理包上限（256 MiB）"
    );
    let mut digest = Sha256::new();
    let read = std::io::copy(&mut (&mut input).take(size + 1), &mut digest)?;
    ensure!(read == size, "文档在读取时已变更，请重新选择");
    let sha256 = format!("{:x}", digest.finalize());
    let mut request_body = json!({"name": name, "size": size, "sha256": sha256});
    if library {
        request_body["library"] = json!(true);
    }
    let response = connection
        .send(Method::POST, "v1/upload-sessions", |request| {
            request.json(&request_body)
        })
        .await?;
    let session: DocumentUpload = read_reply(response, 4096).await?;
    ensure!(
        valid_upload_id(&session.session_id)
            && session.size == size
            && session.offset <= size
            && session.chunk_limit > 0,
        "家庭节点返回了无效的上传进度"
    );
    let id = session.session_id;
    let path = format!("v1/upload-sessions/{id}");
    let mut offset = session.offset;
    let chunk_limit = session.chunk_limit.min(4 * 1024 * 1024);
    while offset < size {
        let len = chunk_limit.min((size - offset) as usize);
        let mut bytes = vec![0; len];
        input.seek(SeekFrom::Start(offset))?;
        input.read_exact(&mut bytes).context("无法读取文档分块")?;
        let bytes = axum::body::Bytes::from(bytes);
        let part = format!("{path}?offset={offset}");
        let result = async {
            let response = connection
                .send(Method::PATCH, &part, |request| {
                    request
                        .header(header::CONTENT_TYPE, "application/octet-stream")
                        .timeout(Duration::from_secs(30))
                        .body(bytes.clone())
                })
                .await?;
            read_reply::<DocumentUpload>(response, 4096).await
        }
        .await;
        let progress = match result {
            Ok(progress) => progress,
            Err(error) => {
                let status = error
                    .downcast_ref::<reqwest::Error>()
                    .and_then(reqwest::Error::status);
                if status.is_some_and(|status| {
                    status.is_client_error()
                        && status != StatusCode::CONFLICT
                        && status != StatusCode::REQUEST_TIMEOUT
                }) {
                    return Err(error);
                }
                // ponytail: recover a lost acknowledgement once. If the offset has not advanced,
                // selecting the same file again resumes the session from its confirmed offset.
                let response = connection
                    .send(Method::GET, &path, |request| request)
                    .await?;
                let progress: DocumentUpload = read_reply(response, 4096).await?;
                if progress.offset == offset {
                    return Err(error).context("文档上传中断，重新选择原文件可以继续上传");
                }
                progress
            }
        };
        ensure!(
            progress.session_id == id
                && progress.size == size
                && progress.offset > offset
                && progress.offset <= size,
            "家庭节点返回了无效的上传进度"
        );
        offset = progress.offset;
    }
    let response = connection
        .send(Method::POST, &format!("{path}/complete"), |request| {
            request.timeout(Duration::from_secs(120))
        })
        .await?;
    if response.status() == StatusCode::BAD_REQUEST
        || response.status() == StatusCode::UNPROCESSABLE_ENTITY
    {
        // Invalid bytes or a failed import cannot be repaired by resuming the same session.
        let _ = connection
            .send(Method::DELETE, &path, |request| request)
            .await;
    }
    let uploaded: Value = read_reply(response, 4096)
        .await
        .context("家庭节点无法读取所选文档")?;
    ensure!(
        uploaded["upload_id"].as_str() == Some(id.as_str()),
        "家庭节点返回了无效的附件标识"
    );
    Ok(id)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_workspace_upload_document(
    handle: *const MoconWorkspace,
    file: *const c_char,
) -> *mut c_char {
    // SAFETY: the client keeps the workspace and file path alive.
    unsafe { workspace_upload(handle, file, false) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_workspace_upload_library_document(
    handle: *const MoconWorkspace,
    file: *const c_char,
) -> *mut c_char {
    // SAFETY: the client keeps the workspace and file path alive.
    unsafe { workspace_upload(handle, file, true) }
}

unsafe fn workspace_upload(
    handle: *const MoconWorkspace,
    file: *const c_char,
    library: bool,
) -> *mut c_char {
    reply(|| {
        // SAFETY: the caller serializes workspace access and keeps the arguments alive.
        let workspace = unsafe { handle.as_ref() }.context("工作区未连接")?;
        let file = unsafe { own_utf8(file) }.context("文档路径无效")?;
        workspace.runtime.block_on(upload_document(
            &workspace.connection,
            Path::new(&file),
            library,
        ))
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_workspace_discard_document(
    handle: *const MoconWorkspace,
    upload_id: *const c_char,
) -> *mut c_char {
    reply(|| {
        // SAFETY: the caller serializes workspace access and keeps the arguments alive.
        let workspace = unsafe { handle.as_ref() }.context("工作区未连接")?;
        let id = unsafe { own_utf8(upload_id) }
            .filter(|id| valid_upload_id(id))
            .context("附件标识无效")?;
        workspace.runtime.block_on(async {
            let response = workspace
                .connection
                .send(
                    Method::DELETE,
                    &format!("v1/upload-sessions/{id}"),
                    |request| request,
                )
                .await?;
            read_reply::<Value>(response, 4096).await
        })
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_workspace_library_source(
    handle: *const MoconWorkspace,
    reference: *const c_char,
    preview_directory: *const c_char,
) -> *mut c_char {
    reply(|| {
        // SAFETY: the caller serializes workspace access and keeps the arguments alive.
        let workspace = unsafe { handle.as_ref() }.context("工作区未连接")?;
        let reference = unsafe { own_utf8(reference) }.context("资料库引用无效")?;
        ensure!(reference.len() <= 96, "资料库引用无效");
        let reference = local_search::Reference::parse(&reference).context("资料库引用无效")?;
        let path = format!("v1/library/source?ref={}", reference.uri());
        let preview = if preview_directory.is_null() {
            None
        } else {
            let directory = unsafe { own_utf8(preview_directory) }.context("预览目录无效")?;
            Some((directory, PreviewFormat::Document(DocumentFormat::Pdf)))
        };
        workspace
            .runtime
            .block_on(read_source(&workspace.connection, &path, preview))
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_workspace_run_source(
    handle: *const MoconWorkspace,
    run_id: *const c_char,
    reference: *const c_char,
    format: *const c_char,
    preview_directory: *const c_char,
) -> *mut c_char {
    reply(|| {
        // SAFETY: the caller serializes workspace access and keeps the arguments alive.
        let workspace = unsafe { handle.as_ref() }.context("工作区未连接")?;
        let run_id = unsafe { own_utf8(run_id) }.context("运行标识无效")?;
        let reference = unsafe { own_utf8(reference) }.context("原文引用无效")?;
        let path = run_source_path(&run_id, &reference)?;
        let preview = if preview_directory.is_null() {
            None
        } else {
            let directory = unsafe { own_utf8(preview_directory) }.context("预览目录无效")?;
            let format = unsafe { own_utf8(format) }.context("原文格式无效")?;
            let format = match format.as_str() {
                "text" => PreviewFormat::Text,
                "image" => PreviewFormat::Image,
                _ => PreviewFormat::Document(DocumentFormat::parse(&format)?),
            };
            Some((directory, format))
        };
        workspace
            .runtime
            .block_on(read_source(&workspace.connection, &path, preview))
    })
}

async fn read_source(
    home: &HomeConnection,
    path: &str,
    preview: Option<(String, PreviewFormat)>,
) -> Result<Value> {
    if let Some((directory, format)) = preview {
        ensure!(!directory.is_empty(), "预览目录无效");
        let file = download_preview(
            home,
            &format!("{path}&file=true"),
            Path::new(&directory),
            format,
        )
        .await?;
        return Ok(json!(file));
    }
    let response = home.send(Method::GET, path, |req| req).await?;
    read_reply(response, 64 * 1024).await
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_workspace_office_artifact(
    handle: *const MoconWorkspace,
    run_id: *const c_char,
    number: u32,
    format: *const c_char,
    preview_directory: *const c_char,
) -> *mut c_char {
    reply(|| {
        // SAFETY: the caller keeps the format string alive.
        let format = unsafe { own_utf8(format) }.context("产物格式无效")?;
        let format = DocumentFormat::parse(&format)?;
        ensure!(
            matches!(
                format,
                DocumentFormat::Pdf
                    | DocumentFormat::Docx
                    | DocumentFormat::Xlsx
                    | DocumentFormat::Pptx
            ),
            "此产物需要 PDF 或 Office 格式"
        );
        // SAFETY: the caller serializes workspace access and keeps the arguments alive.
        unsafe {
            artifact_preview(
                handle,
                run_id,
                number,
                preview_directory,
                PreviewFormat::Document(format),
            )
        }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_workspace_video_artifact(
    handle: *const MoconWorkspace,
    run_id: *const c_char,
    number: u32,
    preview_directory: *const c_char,
) -> *mut c_char {
    // SAFETY: the caller serializes workspace access and keeps the arguments alive.
    reply(|| unsafe {
        artifact_preview(
            handle,
            run_id,
            number,
            preview_directory,
            PreviewFormat::Video,
        )
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_workspace_open_project(
    handle: *const MoconWorkspace,
    run_id: *const c_char,
    number: u32,
) -> *mut c_char {
    reply(|| {
        // SAFETY: the client keeps the workspace and NUL-terminated run ID alive.
        let workspace = unsafe { handle.as_ref() }.context("工作区未连接")?;
        let run_id = unsafe { own_utf8(run_id) }.context("运行标识无效")?;
        let project = workspace
            .runtime
            .block_on(LocalProject::from_shared_archive(
                workspace.connection.clone(),
                &run_id,
                number,
            ))?;
        let address = project.address.clone();
        *workspace
            .project
            .lock()
            .map_err(|_| anyhow::anyhow!("无法打开网页项目"))? = Some(project);
        Ok(address)
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_workspace_close_project(
    handle: *const MoconWorkspace,
    address: *const c_char,
) {
    // SAFETY: the client keeps the workspace and NUL-terminated URL alive.
    if let (Some(workspace), Some(address)) = unsafe { (handle.as_ref(), own_utf8(address)) }
        && let Ok(mut current) = workspace.project.lock()
        && current
            .as_ref()
            .is_some_and(|project| project.address == address)
    {
        current.take();
    }
}

enum PreviewFormat {
    Document(DocumentFormat),
    Text,
    Image,
    Video,
}

unsafe fn artifact_preview(
    handle: *const MoconWorkspace,
    run_id: *const c_char,
    number: u32,
    preview_directory: *const c_char,
    format: PreviewFormat,
) -> Result<PathBuf> {
    // SAFETY: the public calls guarantee the workspace and strings are live for this call.
    let workspace = unsafe { handle.as_ref() }.context("工作区未连接")?;
    let run_id = unsafe { own_utf8(run_id) }.context("运行标识无效")?;
    ensure!(
        run_id.len() == 32 && run_id.bytes().all(|byte| byte.is_ascii_hexdigit()) && number > 0,
        "产物标识无效"
    );
    let directory = unsafe { own_utf8(preview_directory) }.context("预览目录无效")?;
    ensure!(!directory.is_empty(), "预览目录无效");
    workspace.runtime.block_on(download_preview(
        &workspace.connection,
        &format!("v1/runs/{run_id}/artifacts/{number}"),
        Path::new(&directory),
        format,
    ))
}

async fn download_preview(
    home: &HomeConnection,
    path: &str,
    directory: &Path,
    format: PreviewFormat,
) -> Result<PathBuf> {
    let (mime, extension, limit) = match format {
        PreviewFormat::Document(format) => {
            (format.mime(), format.extension(), MAX_DOCUMENT_PREVIEW)
        }
        PreviewFormat::Text => ("text/plain; charset=utf-8", "txt", MAX_LOCAL_TEXT as u64),
        PreviewFormat::Image => (
            "image/jpeg, image/png",
            "image",
            crate::run::MAX_IMAGE as u64,
        ),
        PreviewFormat::Video => (video::MIME, "mp4", video::MAX_VIDEO as u64),
    };
    let mut file = tempfile::Builder::new()
        .prefix("mocon-preview-")
        .suffix(&format!(".{extension}"))
        .tempfile_in(directory)?;
    let mut received = 0;
    let mut digest = Sha256::new();
    let mut identity: Option<(String, u64)> = None;
    // ponytail: resume once inside a single preview. A failed preview drops the temporary copy.
    for attempt in 0..2 {
        let mut response = home
            .send(Method::GET, path, |request| {
                let request = request
                    .header(header::ACCEPT, mime)
                    .header(header::RANGE, format!("bytes={received}-"));
                if let Some((tag, _)) = &identity {
                    request.header(header::IF_RANGE, tag)
                } else {
                    request
                }
            })
            .await?
            .error_for_status()?;
        ensure!(
            response.status() == StatusCode::PARTIAL_CONTENT
                && response
                    .headers()
                    .get(header::CONTENT_TYPE)
                    .is_some_and(|value| match format {
                        PreviewFormat::Image => value == "image/jpeg" || value == "image/png",
                        _ => value == mime,
                    }),
            "文件预览不可用或已变更"
        );
        let tag = response
            .headers()
            .get(header::ETAG)
            .context("文件缺少校验值")?
            .to_str()?
            .to_owned();
        let range = response
            .headers()
            .get(header::CONTENT_RANGE)
            .context("文件缺少下载范围")?
            .to_str()?;
        let total: u64 = range
            .rsplit_once('/')
            .context("文件下载范围无效")?
            .1
            .parse()?;
        ensure!(
            received < total
                && total <= limit
                && range == format!("bytes {received}-{}/{total}", total - 1),
            "文件下载范围无效"
        );
        if let Some((previous, size)) = &identity {
            ensure!(previous == &tag && *size == total, "文件已变更，请重新打开");
        }
        loop {
            let chunk = match response.chunk().await {
                Ok(Some(chunk)) => chunk,
                Ok(None) => break,
                Err(_) if attempt == 0 && received < total => break,
                Err(error) => return Err(error.into()),
            };
            received += chunk.len() as u64;
            ensure!(received <= total, "文件下载范围无效");
            digest.update(&chunk);
            file.write_all(&chunk)?;
        }
        if received == total {
            ensure!(
                tag == format!("\"{:x}\"", digest.finalize()),
                "文件校验失败"
            );
            return Ok(file.into_temp_path().keep()?);
        }
        identity = Some((tag, total));
    }
    anyhow::bail!("文件下载中断")
}

#[cfg(test)]
#[tokio::test]
async fn mobile_preview_resumes_and_discards_unverified_files() -> Result<()> {
    use axum::{
        Router, extract::Path as RoutePath, http::HeaderMap, response::IntoResponse, routing::get,
    };

    const PDF: &[u8] = b"%PDF-1.7\n%%EOF\n";
    const MP4: &[u8] = b"\0\0\0\x18ftypisom";
    const JPEG: &[u8] = b"\xff\xd8\xfffixture\xff\xd9";
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nfixture";
    const CUT: usize = 5;
    const TOKEN: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let routes = json!({"home": format!("http://{}", listener.local_addr()?)});
    let home = HomeConnection::open_with_routes(&routes.to_string(), TOKEN.into())?;
    let route = get(
        |RoutePath(case): RoutePath<String>, headers: HeaderMap| async move {
            assert_eq!(headers[header::AUTHORIZATION], format!("Bearer {TOKEN}"));
            let (payload, mime, accept) = if case.starts_with("video-") {
                (MP4, video::MIME, video::MIME)
            } else if case == "image-jpeg" {
                (JPEG, "image/jpeg", "image/jpeg, image/png")
            } else if case == "image-png" {
                (PNG, "image/png", "image/jpeg, image/png")
            } else {
                (PDF, "application/pdf", "application/pdf")
            };
            assert_eq!(headers[header::ACCEPT], accept);
            let tag = format!("\"{:x}\"", Sha256::digest(payload));
            let start = if headers[header::RANGE] == "bytes=0-" {
                assert!(!headers.contains_key(header::IF_RANGE));
                0
            } else {
                assert_eq!(headers[header::RANGE], format!("bytes={CUT}-"));
                assert_eq!(headers[header::IF_RANGE], tag);
                CUT
            };
            if start == CUT && case == "revoked" {
                return StatusCode::NOT_FOUND.into_response();
            }
            let mut data = if start == 0 {
                payload[..CUT].to_vec()
            } else {
                payload[CUT..].to_vec()
            };
            if start == CUT && case.ends_with("corrupted") {
                data[0] ^= 1;
            };
            (
                StatusCode::PARTIAL_CONTENT,
                [
                    (header::CONTENT_TYPE, mime.into()),
                    (header::ETAG, tag),
                    (
                        header::CONTENT_RANGE,
                        format!("bytes {start}-{}/{}", payload.len() - 1, payload.len()),
                    ),
                ],
                data,
            )
                .into_response()
        },
    );
    let server =
        tokio::spawn(axum::serve(listener, Router::new().route("/{case}", route)).into_future());
    let directory = tempfile::tempdir()?;
    let pdf = || PreviewFormat::Document(DocumentFormat::Pdf);
    let saved = download_preview(&home, "ok", directory.path(), pdf()).await?;
    assert_eq!(std::fs::read(&saved)?, PDF);
    std::fs::remove_file(saved)?;
    let revoked = download_preview(&home, "revoked", directory.path(), pdf())
        .await
        .unwrap_err();
    assert_eq!(
        revoked
            .downcast_ref::<reqwest::Error>()
            .and_then(reqwest::Error::status),
        Some(StatusCode::NOT_FOUND)
    );
    let corrupted = download_preview(&home, "corrupted", directory.path(), pdf())
        .await
        .unwrap_err();
    assert!(corrupted.to_string().contains("文件校验失败"));
    let saved = download_preview(&home, "video-ok", directory.path(), PreviewFormat::Video).await?;
    assert_eq!(saved.extension().and_then(|ext| ext.to_str()), Some("mp4"));
    assert_eq!(std::fs::read(&saved)?, MP4);
    std::fs::remove_file(saved)?;
    let corrupted = download_preview(
        &home,
        "video-corrupted",
        directory.path(),
        PreviewFormat::Video,
    )
    .await
    .unwrap_err();
    assert!(corrupted.to_string().contains("文件校验失败"));
    for (case, bytes) in [("image-jpeg", JPEG), ("image-png", PNG)] {
        let saved = download_preview(&home, case, directory.path(), PreviewFormat::Image).await?;
        assert_eq!(std::fs::read(&saved)?, bytes);
        std::fs::remove_file(saved)?;
    }
    assert_eq!(directory.path().read_dir()?.count(), 0);
    server.abort();
    Ok(())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_workspace_updated_pairing(
    handle: *const MoconWorkspace,
) -> *mut c_char {
    // SAFETY: the client serializes calls and keeps the workspace alive.
    let Some(workspace) = (unsafe { handle.as_ref() }) else {
        return ptr::null_mut();
    };
    let Some(pairing) = workspace.pairing.updated(&workspace.connection) else {
        return ptr::null_mut();
    };
    reply(|| Ok(pairing))
}

#[cfg(feature = "webrtc")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_workspace_relay_proxy(handle: *const MoconWorkspace) -> *mut c_char {
    // SAFETY: the caller serializes workspace access and keeps the handle alive.
    let proxy = catch_unwind(AssertUnwindSafe(|| {
        let workspace = unsafe { handle.as_ref() }?;
        workspace
            .runtime
            .block_on(workspace.connection.relay_proxy())
    }));
    match proxy {
        Ok(Some(proxy)) => reply(|| Ok(proxy)),
        _ => ptr::null_mut(),
    }
}

#[cfg(feature = "webrtc")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_workspace_relay_proxy_failed(
    handle: *const MoconWorkspace,
    port: u16,
) {
    // SAFETY: the caller keeps the handle alive and serializes workspace calls.
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if let Some(workspace) = unsafe { handle.as_ref() } {
            workspace
                .runtime
                .block_on(workspace.connection.relay_proxy_failed(port));
        }
    }));
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_workspace_start_worker(
    handle: *const MoconWorkspace,
    directory: *const c_char,
    port: u16,
    model: *const c_char,
    bearer: *const c_char,
) -> *mut MoconWorker {
    // SAFETY: the caller keeps the workspace and NUL-terminated inputs alive.
    let Some(workspace) = (unsafe { handle.as_ref() }) else {
        return ptr::null_mut();
    };
    let (Some(directory), Some(model), Some(bearer)) =
        (unsafe { (own_utf8(directory), own_utf8(model), own_utf8(bearer)) })
    else {
        return ptr::null_mut();
    };
    if directory.is_empty() {
        return ptr::null_mut();
    }
    // Build a separate connection pool on the worker thread, with the same device credential.
    let pairing = workspace
        .pairing
        .updated(&workspace.connection)
        .unwrap_or_else(|| workspace.pairing.clone());
    spawn_embedded_worker(directory, pairing, port, model, bearer)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_workspace_close(handle: *mut MoconWorkspace) {
    if !handle.is_null() {
        // SAFETY: close owns the handle and is serialized with workspace requests.
        let MoconWorkspace { runtime, .. } = *unsafe { Box::from_raw(handle) };
        runtime.shutdown_background();
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_workspace_free(value: *mut c_char) {
    if !value.is_null() {
        // SAFETY: this takes ownership of an allocation returned by the workspace API once.
        drop(unsafe { CString::from_raw(value) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn mobile_inbox_cursor_keeps_periods_in_the_query() {
        let run = "a".repeat(32);
        assert!(valid_workspace_path(&format!(
            "v1/notifications/inbox?before={run}.12"
        )));
        assert!(!valid_workspace_path(
            "v1/../notifications/inbox?before=1.2"
        ));
        assert!(!valid_workspace_path(
            "v1/notifications/inbox?before=1.2#other"
        ));
    }

    #[test]
    fn mobile_artifact_query_allows_encoded_keywords_only_after_the_route() -> Result<()> {
        let path = "v1/artifacts?q=%E9%AA%8C%E6%94%B6%20A%2BB%26C%23";
        assert!(valid_workspace_path(path));
        assert!(!valid_workspace_path("v1/%2e%2e/artifacts?q=files"));
        assert!(!valid_workspace_path("v1/artifacts?q=files#other"));
        let url = url::Url::parse("https://localhost/")?.join(path)?;
        assert_eq!(
            url.query_pairs()
                .next()
                .map(|(_, value)| value.into_owned())
                .as_deref(),
            Some("验收 A+B&C#")
        );
        Ok(())
    }

    #[test]
    fn mobile_knowledge_search_preserves_the_literal_query_and_cursor() -> Result<()> {
        let query = "签字 A+B & before=99";
        let path = knowledge_search_path(query, 25, true)?;
        let url = url::Url::parse("https://localhost/")?.join(&path)?;
        let mut params = url.query_pairs();
        let (name, value) = params.next().context("缺少搜索词")?;
        assert_eq!(name, "q");
        assert_eq!(value, query);
        let (name, value) = params.next().context("缺少分页游标")?;
        assert_eq!(name, "before");
        assert_eq!(value, "25");
        let (name, value) = params.next().context("缺少复核异常筛选")?;
        assert_eq!(name, "issues_only");
        assert_eq!(value, "true");
        assert!(params.next().is_none());
        assert!(!knowledge_search_path(query, 0, false)?.contains("issues_only"));
        assert!(knowledge_search_path(query, -1, false).is_err());
        Ok(())
    }

    #[test]
    fn mobile_memory_updates_require_a_reply_line_or_saved_revision() -> Result<()> {
        let run = "a".repeat(32);
        assert_eq!(
            memory_operation(&format!("v1/runs/{run}/memory/3"), true)?,
            Method::PUT
        );
        assert_eq!(memory_operation("v1/memories/12/4", false)?, Method::DELETE);
        assert!(memory_operation(&format!("v1/runs/{run}/memory/0"), true).is_err());
        assert!(memory_operation("v1/memories/12/4/review", true).is_err());
        assert!(memory_operation("v1/memories/12/4", true).is_err());
        Ok(())
    }

    #[test]
    fn mobile_schedule_actions_require_the_saved_version() -> Result<()> {
        let id = "a".repeat(32);
        let revision = "b".repeat(64);
        assert_eq!(
            schedule_operation("run", &id, &revision)?,
            (Method::POST, format!("v1/schedules/{id}/runs"))
        );
        assert_eq!(
            schedule_operation("create", "", "")?,
            (Method::POST, "v1/schedules".into())
        );
        assert!(schedule_operation("edit", &id, "").is_err());
        assert!(schedule_operation("delete", "../task", &revision).is_err());
        Ok(())
    }

    #[test]
    fn mobile_run_source_keeps_the_reference_in_one_query_parameter() -> Result<()> {
        let run = "a".repeat(32);
        let citation = "mocon-attachment:1/12&file=true";
        let path = run_source_path(&run, citation)?;
        let url = url::Url::parse("https://localhost/")?.join(&path)?;
        assert_eq!(url.path(), format!("/v1/runs/{run}/source"));
        let mut params = url.query_pairs();
        let (name, value) = params.next().context("缺少引用参数")?;
        assert_eq!(name, "ref");
        assert_eq!(value, citation);
        assert!(params.next().is_none());
        assert!(run_source_path("../other", citation).is_err());
        Ok(())
    }

    #[tokio::test]
    async fn mobile_document_recovers_a_lost_chunk_acknowledgement() -> Result<()> {
        use axum::{
            Json, Router,
            body::Bytes,
            extract::Query,
            http::HeaderMap,
            response::IntoResponse,
            routing::{get, post},
        };
        use std::{
            collections::HashMap,
            sync::{
                Arc,
                atomic::{AtomicUsize, Ordering},
            },
        };

        const DATA: &[u8] = b"original document";
        const CHUNK: usize = 4;
        const TOKEN: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        const ID: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        let snapshot = |offset| {
            Json(json!({"session_id":ID,"size":DATA.len(),"offset":offset,"chunk_limit":CHUNK}))
        };
        let written = Arc::new(AtomicUsize::new(0));
        let route = format!("/v1/upload-sessions/{ID}");
        let app = Router::new()
            .route(
                "/v1/upload-sessions",
                post(move |Json(body): Json<Value>| async move {
                    assert_eq!(body["name"], "evidence.docx");
                    assert_eq!(body["sha256"], format!("{:x}", Sha256::digest(DATA)));
                    snapshot(0)
                }),
            )
            .route(
                &route,
                get({
                    let written = written.clone();
                    move || async move { snapshot(written.load(Ordering::Relaxed)) }
                })
                .patch({
                    let written = written.clone();
                    move |Query(query): Query<HashMap<String, usize>>,
                          headers: HeaderMap,
                          bytes: Bytes| async move {
                        let offset = query["offset"];
                        let next = offset + bytes.len();
                        assert_eq!(headers[header::AUTHORIZATION], format!("Bearer {TOKEN}"));
                        assert_eq!(offset, written.load(Ordering::Relaxed));
                        assert_eq!(bytes.as_ref(), &DATA[offset..next]);
                        assert!(bytes.len() <= CHUNK);
                        written.store(next, Ordering::Relaxed);
                        if offset == 0 {
                            StatusCode::REQUEST_TIMEOUT.into_response()
                        } else {
                            snapshot(next).into_response()
                        }
                    }
                }),
            )
            .route(
                &format!("{route}/complete"),
                post(move || async move {
                    assert_eq!(written.load(Ordering::Relaxed), DATA.len());
                    Json(json!({"upload_id":ID}))
                }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let routes = json!({"home": format!("http://{}", listener.local_addr()?)});
        let home = HomeConnection::open_with_routes(&routes.to_string(), TOKEN.into())?;
        let server = tokio::spawn(axum::serve(listener, app).into_future());
        let fixture = tempfile::tempdir()?;
        let path = fixture.path().join("evidence.docx");
        fs::write(&path, DATA)?;
        assert_eq!(upload_document(&home, &path, false).await?, ID);
        server.abort();
        Ok(())
    }

    #[test]
    fn local_draft_keeps_the_quote_attachment_gate() -> Result<()> {
        let fixture = tempfile::tempdir()?;
        let directory = fixture.path();
        fs::write(
            directory.join("intent.toml"),
            "version=1\nbackend='libllama'\nprogram='placeholder'\nmodel='placeholder'\n",
        )?;
        fs::write(directory.join("placeholder"), "")?;
        fs::write(
            directory.join("tool-route.json"),
            serde_json::to_vec(&json!({
                "version":1, "instructions":"Select a workflow", "temperature":1,
                "weights":vec![vec![0.0; 1024]; 24]
            }))?,
        )?;
        let path = CString::new(directory.to_str().context("Expected a UTF-8 test path")?)?;
        let request = CString::new(json!({
            "prompt":crate::plugins::quote::PROMPT, "previous":"上一轮 🧾",
            "workflows":[{"id":"compare-quotes", "title":"比价", "description":"核对两份报价", "kind":"quote-comparison"}]
        }).to_string())?;
        // SAFETY: both C strings outlive their calls and each result is freed once.
        let value: Value = unsafe {
            let handle = mocon_intent_open(path.as_ptr());
            assert!(!handle.is_null());
            let result = mocon_intent_recommend(handle, request.as_ptr());
            mocon_intent_close(handle);
            let data = own_utf8(result);
            mocon_workspace_free(result);
            serde_json::from_str(&data.context("Missing recommendation response")?)?
        };
        assert_eq!(value["data"]["status"], "clarify");
        assert_eq!(value["data"]["message"], crate::plugins::quote::ATTACHMENTS);
        Ok(())
    }
}
