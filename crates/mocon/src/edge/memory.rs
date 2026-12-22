use super::{ApiError, ApiResult, Client, Host, PAGE, Reply, devices, dispatch, ok};
use crate::{
    run::memory_review,
    store::{History, Memory, MemoryRef, memory::candidate_phrase},
};
use anyhow::Context;
use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{delete, get, post, put},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub(super) fn routes() -> Router<Client> {
    Router::new()
        .route("/v1/memories", get(list))
        .route("/v1/memories/candidates", get(candidates))
        .route("/v1/runs/{id}/memory/{line}", put(save))
        .route("/v1/memories/{id}/{revision}", delete(revoke))
        .route("/v1/memories/{id}/{revision}/duplicates", get(duplicates))
        .route(
            "/v1/memories/{id}/{revision}/merge",
            post(merge).layer(axum::extract::DefaultBodyLimit::max(1024)),
        )
        .route(
            "/v1/memories/{id}/{revision}/review",
            post(review).layer(axum::extract::DefaultBodyLimit::max(2048)),
        )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cursor {
    before: Option<i64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CandidateFilter {
    q: String,
    before: Option<i64>,
}

async fn candidates(
    State(client): State<Client>,
    Query(filter): Query<CandidateFilter>,
    device: Option<Extension<devices::Session>>,
) -> Reply {
    let phrase = candidate_phrase(&filter.q).map_err(ApiError::input)?;
    if filter.before.is_some_and(|id| id < 1) {
        return Err(ApiError::bad("无效的候选分页位置"));
    }
    let (path, workflows, _permit) = dispatch(client, move |host| {
        devices::require_current(device)?;
        enabled(host)?;
        let workflows = host
            .workflows
            .iter()
            .filter(|workflow| workflow.memory_review)
            .map(|workflow| workflow.id.clone())
            .collect::<Vec<_>>();
        if workflows.is_empty() {
            return Err(ApiError::new(StatusCode::NOT_FOUND, "工作流记忆复核未启用"));
        }
        let permit = Arc::clone(&host.library_query)
            .try_acquire_owned()
            .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "正在搜索资料或记忆"))?;
        Ok((host.path.clone(), workflows, permit))
    })
    .await?;
    tokio::task::spawn_blocking(move || {
        let history = History::open_read_only(&path)?;
        let page = history.memory_candidates(&workflows, &phrase, filter.before)?;
        let entries = page
            .entries
            .iter()
            .map(|note| {
                let run = history
                    .edge_run_id(note.turn)?
                    .context("无法找到候选的原运行")?;
                Ok(json!({
                    "source_run_id":run, "source_task":note.title, "workflow":note.workflow,
                    "line":note.line, "excerpt":note.excerpt,
                }))
            })
            .collect::<ApiResult<Vec<_>>>()?;
        ok(json!({"candidates":entries,"next_before":page.next_before}))
    })
    .await
    .context("记忆候选搜索异常退出")?
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    text: String,
    revision: Option<i64>,
}

fn enabled(host: &Host) -> ApiResult<()> {
    if !host.memory {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "工作流记忆插件未启用"));
    }
    Ok(())
}

fn item(host: &Host, note: &Memory) -> ApiResult<Value> {
    let run_id = host
        .history
        .edge_run_id(note.turn)?
        .context("无法找到记忆来源运行")?;
    let mut result = json!({
        "id": note.reference.id, "revision": note.reference.revision,
        "workflow": note.workflow, "source_run_id": run_id, "source_task": note.title,
        "line": note.line, "text": note.text, "updated_at": note.updated_at,
        "citation": note.reference.uri(),
    });
    if let Some(keeper) = note.merged_into {
        result["merged_into"] = json!(keeper);
    }
    Ok(result)
}

async fn list(
    State(client): State<Client>,
    Query(cursor): Query<Cursor>,
    device: Option<Extension<devices::Session>>,
) -> Reply {
    dispatch(client, move |host| {
        devices::require_current(device)?;
        enabled(host)?;
        let mut records = host.history.memories(cursor.before)?;
        let more = records.len() as i64 > PAGE;
        records.truncate(PAGE as usize);
        let next = records
            .last()
            .filter(|_| more)
            .map(|note| note.reference.id);
        let memories = records
            .iter()
            .map(|note| item(host, note))
            .collect::<ApiResult<Vec<_>>>()?;
        ok(json!({"memories":memories, "next_before":next}))
    })
    .await
}

async fn save(
    State(client): State<Client>,
    Path((id, line)): Path<(String, usize)>,
    device: Option<Extension<devices::Session>>,
    Json(edit): Json<Edit>,
) -> Reply {
    dispatch(client, move |host| {
        devices::require_current(device)?;
        enabled(host)?;
        let source = host.run(&id)?;
        let scope = source
            .record
            .turn
            .workflow_id
            .as_deref()
            .filter(|id| host.memory_scope(id))
            .ok_or_else(|| ApiError::bad("来源工作流未启用记忆"))?;
        let memory = host
            .history
            .save_memory(source.record.id, line, &edit.text, scope, edit.revision)
            .map_err(ApiError::input)?;
        ok(item(host, &memory)?)
    })
    .await
}

async fn revoke(
    State(client): State<Client>,
    Path((id, revision)): Path<(i64, i64)>,
    device: Option<Extension<devices::Session>>,
) -> Reply {
    dispatch(client, move |host| {
        devices::require_current(device)?;
        enabled(host)?;
        host.history
            .revoke_memory(MemoryRef { id, revision })
            .map_err(ApiError::input)?;
        ok(json!({"id":id, "revoked": true}))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReviewRequest {
    model: Option<String>,
}

fn review_subject(host: &Host, id: i64, revision: i64) -> ApiResult<Memory> {
    if id < 1 || revision < 1 {
        return Err(ApiError::bad("无效的记忆编号或版本"));
    }
    enabled(host)?;
    let subject = host
        .history
        .memory(MemoryRef { id, revision })?
        .ok_or_else(|| ApiError::conflict("记忆已修订或撤销，请刷新后复核"))?;
    if !host
        .workflows
        .iter()
        .any(|workflow| workflow.id == subject.workflow && workflow.memory_review)
    {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "此工作流未启用记忆复核",
        ));
    }
    Ok(subject)
}

async fn duplicates(State(client): State<Client>, Path((id, revision)): Path<(i64, i64)>) -> Reply {
    dispatch(client, move |host| {
        let subject = review_subject(host, id, revision)?;
        let notes = host.history.identical_memories(&subject)?;
        let matches = notes
            .iter()
            .map(|note| item(host, note))
            .collect::<ApiResult<Vec<_>>>()?;
        ok(json!({"subject": item(host, &subject)?, "duplicates": matches}))
    })
    .await
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Merge {
    Merge { keeper: MemoryRef },
    Unmerge { keeper: i64 },
}

async fn merge(
    State(client): State<Client>,
    Path((id, revision)): Path<(i64, i64)>,
    Json(action): Json<Merge>,
) -> Reply {
    dispatch(client, move |host| {
        let subject = review_subject(host, id, revision)?;
        match action {
            Merge::Merge { keeper } => host.history.merge_memory(subject.reference, keeper),
            Merge::Unmerge { keeper } => host.history.unmerge_memory(subject.reference, keeper),
        }
        .map_err(|error| ApiError::conflict(error.to_string()))?;
        let note = host
            .history
            .memory(subject.reference)?
            .context("无法读取记忆状态")?;
        ok(item(host, &note)?)
    })
    .await
}

async fn review(
    State(client): State<Client>,
    Path((id, revision)): Path<(i64, i64)>,
    Json(request): Json<ReviewRequest>,
) -> Reply {
    let (review, gateway, model, _permit) = dispatch(client.clone(), move |host| {
        let subject = review_subject(host, id, revision)?;
        let gateway = host.gateway.clone().ok_or_else(|| {
            ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "复核需要可用的模型配置")
        })?;
        let model = request
            .model
            .unwrap_or_else(|| gateway.default_route().into());
        if !gateway.routes().contains_key(&model) {
            return Err(ApiError::bad("复核模型别名不可用"));
        }
        let permit = Arc::clone(&host.library_query)
            .try_acquire_owned()
            .map_err(|_| {
                ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "正在复核记忆或检索资料")
            })?;
        Ok((
            memory_review::Review::prepare(&host.history, subject)?,
            gateway,
            model,
            permit,
        ))
    })
    .await?;
    let report = review
        .run(&gateway, &model)
        .await
        .map_err(|_| ApiError::new(StatusCode::BAD_GATEWAY, "复核模型不可用或结果无法核验"))?;
    dispatch(client, move |host| {
        if !report.current(&host.history)? {
            return Err(ApiError::conflict("复核期间记忆已修订或撤销，请重新复核"));
        }
        let findings = report.findings.iter().map(|finding| {
            Ok(json!({"memory":item(host, &finding.candidate)?, "relation":finding.relation}))
        }).collect::<ApiResult<Vec<_>>>()?;
        ok(json!({"subject": item(host, &report.subject)?, "checked":report.checked(), "findings":findings}))
    }).await
}

impl Host {
    pub(super) fn memory_scope(&self, id: &str) -> bool {
        self.memory
            && self
                .workflows
                .iter()
                .any(|workflow| workflow.memory && workflow.id == id)
    }
}
