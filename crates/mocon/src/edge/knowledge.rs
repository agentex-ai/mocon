#[cfg(feature = "desktop")]
use super::DesktopHome;
use super::{
    ApiError, ApiResult, Client, Host, PAGE, Reply, action_key, devices, dispatch, fingerprint, ok,
};
#[cfg(feature = "desktop")]
use crate::plugins::knowledge::{Options, Plugin};
use crate::{
    plugins::knowledge::{Question, question_model},
    run::knowledge_review::{Mode, Review},
    store::{
        EdgeRun, History,
        knowledge::{Edit, Page, ResolutionEdit, Summary},
    },
};
use anyhow::Context;
use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{delete, get, post, put},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub(super) fn routes() -> Router<Client> {
    Router::new()
        .route("/v1/knowledge", get(list))
        .route("/v1/knowledge/{id}", get(detail).put(edit))
        .route(
            "/v1/knowledge/{id}/ask",
            post(ask).layer(axum::extract::DefaultBodyLimit::max(
                6 * crate::run::MAX_PROMPT + 1024,
            )),
        )
        .route("/v1/knowledge/{id}/{revision}", delete(remove))
        .route(
            "/v1/knowledge/{id}/{revision}/resolution",
            put(resolve).layer(axum::extract::DefaultBodyLimit::max(64 * 1024)),
        )
        .route(
            "/v1/knowledge/{id}/{revision}/review",
            post(review).layer(axum::extract::DefaultBodyLimit::max(2048)),
        )
        .route("/v1/runs/{id}/knowledge", put(promote))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Filter {
    #[serde(default)]
    q: String,
    before: Option<i64>,
    #[serde(default)]
    issues_only: bool,
}

fn enabled(host: &Host) -> ApiResult<()> {
    if host.knowledge_plugin.is_none() {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "知识页插件未启用"));
    }
    Ok(())
}

impl Host {
    pub(super) fn knowledge_review_enabled(&self) -> bool {
        self.knowledge_plugin
            .as_ref()
            .is_some_and(|plugin| plugin.options.review)
    }
}

fn summary(history: &History, item: &Summary) -> ApiResult<Value> {
    let mut result = json!({"id":item.id,"title":item.title,"revision":item.revision,"updated_at":item.updated_at,"tags":item.tags,
        "source_run_id":history.edge_run_id(item.turn)?.context("无法找到知识页来源运行")?});
    if let Some(text) = &item.matched_text {
        result["matched_text"] = json!(text);
    }
    Ok(result)
}

fn page(host: &Host, id: i64) -> ApiResult<Value> {
    let Page {
        summary: item,
        notes,
        report,
        answer,
        links,
        backlinks,
        resolutions,
    } = host
        .history
        .knowledge_page(id)?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "知识页不存在"))?;
    let ask_available = host
        .gateway
        .as_ref()
        .is_some_and(|gateway| question_model(gateway, None).is_some());
    let mut value = json!({"page":summary(&host.history, &item)?,"notes":notes,"report":report,"links":links,"backlinks":backlinks,
        "ask_available":ask_available});
    if let Some(answer) = answer {
        value["answer"] = json!(answer);
    } else if host.knowledge_review_enabled() {
        value["resolution_available"] = json!(true);
        let reviews = host.history.knowledge_reviews(id)?;
        if !reviews.is_empty() {
            value["reviews"] = serde_json::to_value(reviews).context("无法返回已保存的复核结果")?;
        }
    }
    if !resolutions.is_empty() {
        value["resolutions"] = json!(resolutions);
    }
    Ok(value)
}

async fn ask(
    State(client): State<Client>,
    Path(id): Path<i64>,
    device: Option<Extension<devices::Session>>,
    headers: HeaderMap,
    Json(question): Json<Question>,
) -> Reply {
    let key = action_key(&headers)?;
    let owner = device.as_ref().map(|session| session.id.clone());
    let digest = fingerprint(&("knowledge-question", &owner, id, &question))?;
    dispatch(client, move |host| {
        enabled(host)?;
        devices::require_current(device)?;
        if let Some(snapshot) = host.replay(&key, &digest)? {
            return ok(snapshot);
        }
        let run = submit_question(host, id, question, &key, &digest, owner.as_deref())?;
        Ok((StatusCode::ACCEPTED, Json(host.snapshot(&run, true))))
    })
    .await
}

fn submit_question(
    host: &mut Host,
    id: i64,
    question: Question,
    key: &str,
    digest: &[u8],
    owner: Option<&str>,
) -> ApiResult<EdgeRun> {
    let queued = host.submission_will_queue(true)?;
    let run = question
        .prepare(&host.history, &host.path, host.gateway()?, id)
        .map_err(ApiError::input)?
        .ok_or_else(|| ApiError::conflict("知识页已变更或移除，请重新打开"))?;
    if queued {
        host.enqueue_run(None, run, Default::default(), key, digest, owner)
    } else {
        host.begin_run(None, run, None, Default::default(), key, digest)
    }
}

#[cfg(feature = "desktop")]
impl DesktopHome {
    pub(crate) async fn resolve_knowledge(
        &self,
        id: i64,
        revision: i64,
        edit: ResolutionEdit,
    ) -> anyhow::Result<()> {
        self.command(move |host| change_resolution(host, id, revision, edit))
            .await
    }

    pub(crate) async fn ask_knowledge(
        &self,
        id: i64,
        question: Question,
    ) -> anyhow::Result<(i64, i64)> {
        self.command(move |host| {
            enabled(host)?;
            let key = devices::secret()?;
            let digest = fingerprint(&("desktop-knowledge-question", &key))?;
            let run = submit_question(host, id, question, &key, &digest, None)?;
            Ok((run.task, run.record.id))
        })
        .await
    }

    pub(crate) async fn configure_knowledge(
        &self,
        mut expected: Plugin,
        options: Options,
    ) -> anyhow::Result<Plugin> {
        self.command(move |host| {
            let _reload = Arc::clone(&host.plugin_reload)
                .try_acquire_owned()
                .map_err(|_| ApiError::conflict("正在重新加载插件"))?;
            if !host
                .knowledge_plugin
                .as_ref()
                .is_some_and(|plugin| plugin.directory == expected.directory)
            {
                return Err(ApiError::conflict(
                    "知识页插件已变更，请先重新加载家庭节点的插件",
                ));
            }
            expected.save(options).map_err(ApiError::input)?;
            host.knowledge_plugin = Some(expected.clone());
            host.record_audit(crate::store::EdgeAuditAction::ConfigReloaded, None);
            Ok(expected)
        })
        .await
    }
}

async fn list(State(client): State<Client>, Query(filter): Query<Filter>) -> Reply {
    let issues_only = filter.issues_only;
    let path = dispatch(client, move |host| {
        enabled(host)?;
        if issues_only && !host.knowledge_review_enabled() {
            return Err(ApiError::new(StatusCode::NOT_FOUND, "知识页复核未启用"));
        }
        Ok(host.path.clone())
    })
    .await?;
    tokio::task::spawn_blocking(move || {
        let history = History::open_read_only(&path)?;
        let mut pages =
            history.knowledge_pages(&filter.q, filter.before, PAGE + 1, filter.issues_only)?;
        let has_more = pages.len() > PAGE as usize;
        pages.truncate(PAGE as usize);
        let next = pages.last().filter(|_| has_more).map(|page| page.id);
        let pages = pages
            .iter()
            .map(|item| summary(&history, item))
            .collect::<ApiResult<Vec<_>>>()?;
        ok(json!({"pages":pages,"next_before":next}))
    })
    .await
    .context("知识页搜索异常退出")?
}

async fn promote(
    State(client): State<Client>,
    Path(run_id): Path<String>,
    device: Option<Extension<devices::Session>>,
) -> Reply {
    dispatch(client, move |host| {
        let plugin = host
            .knowledge_plugin
            .as_ref()
            .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "知识页插件未启用"))?;
        devices::require_current(device)?;
        let turn = host.run(&run_id)?.record.id;
        let id = host
            .history
            .promote_knowledge(turn, plugin.options.archive_answers)
            .map_err(ApiError::input)?;
        ok(page(host, id)?)
    })
    .await
}

async fn detail(State(client): State<Client>, Path(id): Path<i64>) -> Reply {
    dispatch(client, move |host| {
        enabled(host)?;
        ok(page(host, id)?)
    })
    .await
}

fn conflict() -> ApiError {
    ApiError::new(StatusCode::CONFLICT, "知识页已变更或移除，请刷新后重试")
}

async fn edit(
    State(client): State<Client>,
    Path(id): Path<i64>,
    device: Option<Extension<devices::Session>>,
    Json(input): Json<Edit>,
) -> Reply {
    dispatch(client, move |host| {
        enabled(host)?;
        devices::require_current(device)?;
        if !host
            .history
            .edit_knowledge(id, &input)
            .map_err(ApiError::input)?
        {
            return Err(conflict());
        }
        ok(page(host, id)?)
    })
    .await
}

async fn remove(State(client): State<Client>, Path((id, revision)): Path<(i64, i64)>) -> Reply {
    dispatch(client, move |host| {
        enabled(host)?;
        if !host.history.remove_knowledge(id, revision)? {
            return Err(conflict());
        }
        ok(json!({"id":id,"removed":true}))
    })
    .await
}

fn change_resolution(host: &Host, id: i64, revision: i64, edit: ResolutionEdit) -> ApiResult<()> {
    if !host.knowledge_review_enabled() {
        return Err(ApiError::new(StatusCode::NOT_FOUND, "知识页复核未启用"));
    }
    if !host.history.resolve_knowledge(id, revision, edit)? {
        return Err(ApiError::conflict("知识页或冲突复核已变更，请刷新后重试"));
    }
    Ok(())
}

async fn resolve(
    State(client): State<Client>,
    Path((id, revision)): Path<(i64, i64)>,
    device: Option<Extension<devices::Session>>,
    Json(input): Json<ResolutionEdit>,
) -> Reply {
    dispatch(client, move |host| {
        devices::require_current(device)?;
        change_resolution(host, id, revision, input)?;
        ok(page(host, id)?)
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReviewRequest {
    mode: Mode,
    model: Option<String>,
}

async fn review(
    State(client): State<Client>,
    Path((id, revision)): Path<(i64, i64)>,
    Json(input): Json<ReviewRequest>,
) -> Reply {
    let (review, model, _permit) = dispatch(client.clone(), move |host| {
        if !host.knowledge_review_enabled() {
            return Err(ApiError::new(StatusCode::NOT_FOUND, "知识页复核未启用"));
        }
        let page = host
            .history
            .knowledge_page(id)?
            .filter(|page| page.summary.revision == revision)
            .ok_or_else(conflict)?;
        if page.answer.is_some() {
            return Err(ApiError::bad("结论复核适用于保存了原文依据的知识页"));
        }
        let model = match input.mode {
            Mode::Sources => None,
            Mode::Claims => match &host.gateway {
                Some(gateway) => {
                    let model = input
                        .model
                        .unwrap_or_else(|| gateway.default_route().into());
                    if !gateway.routes().contains_key(&model) {
                        return Err(ApiError::bad("复核模型别名不可用"));
                    }
                    Some((gateway.clone(), model))
                }
                None if input.model.is_some() => return Err(ApiError::bad("复核模型别名不可用")),
                None => None,
            },
        };
        let permit = Arc::clone(&host.library_query)
            .try_acquire_owned()
            .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "正在复核或检索资料"))?;
        Ok((
            Review::prepare(&host.history, page, input.mode)?,
            model,
            permit,
        ))
    })
    .await?;
    let report = review
        .run(model)
        .await
        .map_err(|_| ApiError::new(StatusCode::BAD_GATEWAY, "复核模型不可用或结果无法核验"))?;
    dispatch(client, move |host| {
        if !host.history.save_knowledge_review(&report)? {
            return Err(conflict());
        }
        let saved = host
            .history
            .knowledge_reviews(id)?
            .into_iter()
            .find(|saved| saved.mode() == report.mode())
            .ok_or_else(conflict)?;
        ok(serde_json::to_value(saved).context("无法返回知识页复核结果")?)
    })
    .await
}
