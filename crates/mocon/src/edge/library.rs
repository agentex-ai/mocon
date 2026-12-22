use super::{ApiError, ApiResult, Client, Cursor, Host, Reply, devices, dispatch, ok, source};
use crate::{
    plugins::{WorkflowKind, library_site, wiki},
    run::Attachment,
    store::{EdgeRun, History, library_semantic},
};
use axum::{
    Extension, Json, Router,
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub(super) fn routes() -> Router<Client> {
    Router::new()
        .route("/v1/library/tasks", get(tasks))
        .route("/v1/tasks/{id}/library", put(set_task))
        .route(
            "/v1/tasks/{id}/library/site",
            post(export_site).layer(axum::extract::DefaultBodyLimit::max(4096)),
        )
        .route(
            "/v1/library/search",
            post(search).layer(axum::extract::DefaultBodyLimit::max(4096)),
        )
        .route("/v1/library/source", get(source::library))
        .route(
            "/v1/wiki/{id}/search",
            post(search_wiki).layer(axum::extract::DefaultBodyLimit::max(4096)),
        )
}

async fn export_site(
    State(client): State<Client>,
    device: Option<Extension<devices::Session>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Response> {
    let plain = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("text/plain"));
    if !plain {
        return Err(ApiError::new(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "导出指令需要 text/plain",
        ));
    }
    let instruction =
        std::str::from_utf8(&body).map_err(|_| ApiError::bad("导出指令需要 UTF-8"))?;
    if !library_site::is_current_export(instruction) {
        return Err(ApiError::bad("请输入「导出当前知识库为网页」"));
    }
    dispatch(client, move |host| {
        devices::require_current(device)?;
        host.require_library()?;
        let task = host.task_ref(&id)?;
        if !task.in_library {
            return Err(ApiError::new(StatusCode::NOT_FOUND, "此任务未加入资料库"));
        }
        let html = library_site::export_html(&host.history, task.row).map_err(ApiError::input)?;
        Ok((
            [
                (header::CONTENT_TYPE, "text/html; charset=utf-8"),
                (
                    header::CONTENT_DISPOSITION,
                    "attachment; filename=\"knowledge.html\"",
                ),
                (header::CACHE_CONTROL, "no-store"),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            ],
            html,
        )
            .into_response())
    })
    .await
}

async fn search_wiki(
    State(client): State<Client>,
    Path(id): Path<String>,
    Json(query): Json<wiki::Query>,
) -> Reply {
    let (wiki, _permit) = dispatch(client, move |host| {
        let wiki = host
            .workflows
            .iter()
            .find(|workflow| workflow.id == id)
            .and_then(|workflow| workflow.wiki.clone())
            .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "未配置该离线 Wiki 工作流"))?;
        let permit = Arc::clone(&host.library_query)
            .try_acquire_owned()
            .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "边缘端正在检索资料"))?;
        Ok((wiki, permit))
    })
    .await?;
    let articles = wiki.lookup(&query.query).await.map_err(ApiError::input)?;
    ok(json!({"articles": articles}))
}

async fn tasks(State(client): State<Client>, Query(cursor): Query<Cursor>) -> Reply {
    dispatch(client, move |host| {
        host.require_library()?;
        host.list(cursor.before, true, None, None, false)
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Membership {
    included: bool,
}

async fn set_task(
    State(client): State<Client>,
    Path(id): Path<String>,
    Json(request): Json<Membership>,
) -> Reply {
    dispatch(client, move |host| {
        host.require_library()?;
        let mut task = host.task_ref(&id)?;
        host.history.set_library_task(task.row, request.included)?;
        task.in_library = request.included;
        ok(json!({"task": task}))
    })
    .await
}

async fn search(
    State(client): State<Client>,
    device: Option<Extension<devices::Session>>,
    Query(scope): Query<SearchScope>,
    headers: HeaderMap,
    body: Bytes,
) -> Reply {
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.split(';').next().unwrap_or_default().trim());
    let query = if content_type.is_some_and(|value| value.eq_ignore_ascii_case("text/plain")) {
        let text = std::str::from_utf8(&body).map_err(|_| ApiError::bad("查询文本需要 UTF-8"))?;
        library_semantic::Query::from_text(text, 5).map_err(ApiError::input)?
    } else {
        let request = serde_json::from_slice(&body)
            .map_err(|error| ApiError::bad(format!("资料检索请求无效：{error}")))?;
        library_semantic::Query::parse(request).map_err(ApiError::input)?
    };
    ok(search_value(client, device, query, scope.task_id).await?)
}

#[derive(Deserialize)]
struct SearchScope {
    task_id: Option<String>,
}

pub(super) async fn search_value(
    client: Client,
    device: Option<Extension<devices::Session>>,
    mut query: library_semantic::Query,
    task_id: Option<String>,
) -> ApiResult<Value> {
    let allow_semantic = query.semantic;
    let caller = device.clone();
    let (path, backend, _permit, query) = dispatch(client.clone(), move |host| {
        devices::require_current(caller)?;
        host.require_library()?;
        if let Some(id) = task_id {
            let task = host.task_ref(&id)?;
            if !task.in_library {
                return Err(ApiError::new(StatusCode::NOT_FOUND, "此任务未加入资料库"));
            }
            query.task = Some(task.row);
        }
        let backend = host
            .workflows
            .iter()
            .find_map(|workflow| workflow.library_semantic.clone());
        if allow_semantic && backend.is_none() {
            return Err(ApiError::bad("本地资料检索未配置语义后端"));
        }
        let permit = Arc::clone(&host.library_query)
            .try_acquire_owned()
            .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "边缘端正在检索资料库"))?;
        Ok((host.path.clone(), backend, permit, query))
    })
    .await?;
    let results = library_semantic::search(path, query, backend).await?;
    dispatch(client, move |host| {
        devices::require_current(device)?;
        search_response(&host.history, results, |record| {
            host.history.edge_run_id(record)
        })
    })
    .await
}

pub(super) fn search_response(
    history: &History,
    results: library_semantic::Results,
    mut source_run: impl FnMut(i64) -> anyhow::Result<Option<String>>,
) -> ApiResult<Value> {
    let mut authorized = Vec::new();
    for hit in results.hits {
        // The search reads a SQLite snapshot. Check live grants for each result.
        if history.library_granted(hit.reference.record)? {
            authorized.push(json!({
                "task": hit.task, "file": hit.file, "citation": hit.reference.uri(), "excerpt": hit.excerpt,
                "source_run_id": source_run(hit.reference.record)?,
            }));
        }
    }
    let mut response = json!({"hits": authorized, "truncated": results.truncated});
    if let Some(status) = results.semantic {
        response["semantic"] = json!(status);
    }
    Ok(response)
}

impl Host {
    pub(super) fn create_library(
        &mut self,
        instruction: &str,
        attachments: &[Attachment],
        key: &str,
        digest: &[u8],
    ) -> ApiResult<EdgeRun> {
        self.require_library()?;
        self.available()?;
        let run = self
            .history
            .create_edge_library(instruction, attachments, key, digest)
            .map_err(|error| {
                if error.is::<rusqlite::Error>() {
                    error.into()
                } else {
                    ApiError::input(error)
                }
            })?;
        self.updates.send_replace(());
        Ok(run)
    }

    pub(super) fn library_enabled(&self) -> bool {
        self.workflows
            .iter()
            .any(|workflow| workflow.kind == WorkflowKind::LocalSearch)
    }

    pub(super) fn require_library(&self) -> ApiResult<()> {
        self.library_enabled()
            .then_some(())
            .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "本地资料检索插件未启用"))
    }
}
