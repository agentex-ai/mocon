//! Mobile Shared Workspace (`/v1/{capabilities,node-health,sync,tasks,runs,notifications,workers}`)
//! and Responsive Zero-Scan Mobile Web App (`GET /mobile`) bridging Android (`EdgeClient`),
//! iOS (`Workspace`), and Mobile Safari directly onto `mocon-daemon`.

use super::*;
use std::sync::OnceLock;
use std::time::Instant;

const MOBILE_PWA_HTML: &str = include_str!("mobile_pwa.html");

static DAEMON_BOOT_INSTANT: OnceLock<Instant> = OnceLock::new();

pub(crate) fn init_boot_clock() {
    let _ = DAEMON_BOOT_INSTANT.get_or_init(Instant::now);
}

fn uptime_secs() -> u64 {
    DAEMON_BOOT_INSTANT
        .get_or_init(Instant::now)
        .elapsed()
        .as_secs()
}

pub(crate) fn hex32_from_str(seed: &str) -> String {
    mocon_fabric::sha256_hex(seed.as_bytes())[..32].to_owned()
}

fn random_hex32() -> String {
    mocon_fabric::random_hex32()
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct SharedMobileTask {
    pub id: String,
    pub title: String,
    pub pinned: bool,
    pub archived: bool,
    pub created_at: u64,
    pub updated_at: u64,
    pub run_ids: Vec<String>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct SharedMobileRun {
    pub id: String,
    pub task_id: String,
    pub prompt: String,
    pub workflow: String,
    pub status: String,
    pub reply: String,
    pub reply_preview: String,
    pub created_by_device: String,
    pub started_at: u64,
    pub completed_at: u64,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct MobileSyncEntry {
    pub seq: u64,
    pub task_id: String,
    pub run_id: Option<String>,
    pub deleted: bool,
}

fn current_sync_cursor(svc: &DaemonService) -> (String, u64, Vec<MobileSyncEntry>) {
    let generation = hex32_from_str(&format!("gen|{}", svc.hub_identity.sha256_fingerprint));
    let mut entries = svc
        .store
        .load_bucket_entities::<MobileSyncEntry>("mobile_sync_log")
        .unwrap_or_default();
    entries.sort_by_key(|e| e.seq);
    let max_seq = entries.last().map(|e| e.seq).unwrap_or(0);
    (generation, max_seq, entries)
}

fn append_sync_change(svc: &DaemonService, task_id: &str, run_id: Option<&str>, deleted: bool) {
    let (_, max_seq, _) = current_sync_cursor(svc);
    let next_seq = max_seq + 1;
    let entry = MobileSyncEntry {
        seq: next_seq,
        task_id: task_id.to_owned(),
        run_id: run_id.map(str::to_owned),
        deleted,
    };
    let key = format!("{next_seq:012}");
    let _ = svc
        .store
        .save_bucket_entity("mobile_sync_log", &key, &entry);
}

pub(crate) async fn serve_mobile_pwa() -> Html<&'static str> {
    Html(MOBILE_PWA_HTML)
}

pub(crate) async fn handle_edge_capabilities(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authenticate_paired_device(&svc, &headers).await {
        return resp;
    }
    (
        StatusCode::OK,
        Json(json!({
            "task_search": true,
            "node_health": true,
            "notification_inbox": true,
            "pending_notification_inbox": true,
            "failure_notifications": true,
            "workflows": [
                { "id": "general", "title": "General BYOC Task" },
                { "id": "rag-hybrid", "title": "Private NAS RAG Search" }
            ],
            "image_models": [],
            "video_models": [],
            "retrieval_sources": [],
            "max_attachments": 4
        })),
    )
        .into_response()
}

pub(crate) async fn handle_edge_node_health(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authenticate_paired_device(&svc, &headers).await {
        return resp;
    }
    let has_members = !svc.inner.lock().await.billing.members().is_empty();
    let uptime = uptime_secs();
    (
        StatusCode::OK,
        Json(json!({
            "execution": "idle",
            "uptime_seconds": uptime,
            "queued_runs": 0,
            "queue_limit": 16,
            "default_chat_configured": true,
            "byoc_pool_members_online": has_members,
            "recent_samples": [
                {
                    "uptime_seconds": uptime,
                    "process_cpu_percent": 0.8
                }
            ]
        })),
    )
        .into_response()
}

pub(crate) async fn handle_edge_sync(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    AxumQuery(q): AxumQuery<BTreeMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authenticate_paired_device(&svc, &headers).await {
        return resp;
    }
    let (generation, max_seq, entries) = current_sync_cursor(&svc);
    if let Some(req_gen) = q.get("generation")
        && req_gen != &generation
    {
        return (
            StatusCode::CONFLICT,
            Json(json!({ "error": "sync generation changed", "generation": generation })),
        )
            .into_response();
    }
    let after_seq = q
        .get("after_seq")
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(0);
    let changes: Vec<Value> = entries
        .into_iter()
        .filter(|e| e.seq > after_seq)
        .map(|e| {
            json!({
                "seq": e.seq,
                "task_id": e.task_id,
                "run_id": e.run_id,
                "deleted": e.deleted,
            })
        })
        .collect();
    (
        StatusCode::OK,
        Json(json!({
            "changes": changes,
            "next_after_seq": max_seq,
            "has_more": false,
        })),
    )
        .into_response()
}

pub(crate) async fn handle_edge_tasks_list(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    AxumQuery(q): AxumQuery<BTreeMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authenticate_paired_device(&svc, &headers).await {
        return resp;
    }
    let want_pinned = q.get("pinned").map(|v| v == "true").unwrap_or(false);
    let want_archived = q.get("archived").map(|v| v == "true").unwrap_or(false);
    let pinned_first = q.get("pinned_first").map(|v| v == "true").unwrap_or(false);
    let search_q = q
        .get("q")
        .or_else(|| q.get("query"))
        .map(|s| s.trim().to_lowercase())
        .unwrap_or_default();

    let mut tasks = svc
        .store
        .load_bucket_entities::<SharedMobileTask>("mobile_shared_tasks")
        .unwrap_or_default();
    let runs_map: BTreeMap<String, SharedMobileRun> = svc
        .store
        .load_bucket_entities::<SharedMobileRun>("mobile_shared_runs")
        .unwrap_or_default()
        .into_iter()
        .map(|r| (r.id.clone(), r))
        .collect();

    tasks.retain(|t| {
        if want_archived {
            t.archived
        } else if want_pinned {
            t.pinned && !t.archived
        } else {
            !t.archived
        }
    });

    if pinned_first {
        tasks.sort_by(|a, b| {
            b.pinned
                .cmp(&a.pinned)
                .then_with(|| b.updated_at.cmp(&a.updated_at))
        });
    } else {
        tasks.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    }

    let mut out_tasks = Vec::new();
    for t in tasks {
        let mut matched_run_id: Option<String> = None;
        if !search_q.is_empty() {
            let title_match = t.title.to_lowercase().contains(&search_q);
            if !title_match {
                for rid in &t.run_ids {
                    if let Some(r) = runs_map.get(rid)
                        && (r.prompt.to_lowercase().contains(&search_q)
                            || r.reply.to_lowercase().contains(&search_q))
                    {
                        matched_run_id = Some(r.id.clone());
                        break;
                    }
                }
                if matched_run_id.is_none() {
                    continue;
                }
            }
        }
        let latest_reply = t
            .run_ids
            .first()
            .and_then(|rid| runs_map.get(rid))
            .map(|r| r.reply_preview.clone());
        out_tasks.push(json!({
            "id": t.id,
            "title": t.title,
            "pinned": t.pinned,
            "archived": t.archived,
            "matched_run_id": matched_run_id,
            "latest_reply": latest_reply,
        }));
    }

    let (generation, max_seq, _) = current_sync_cursor(&svc);
    (
        StatusCode::OK,
        Json(json!({
            "tasks": out_tasks,
            "next_before": Value::Null,
            "sync_cursor": {
                "generation": generation,
                "next_after_seq": max_seq,
            }
        })),
    )
        .into_response()
}

pub(crate) async fn handle_edge_task_get(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    AxumPath(task_id): AxumPath<String>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authenticate_paired_device(&svc, &headers).await {
        return resp;
    }
    let tasks = svc
        .store
        .load_bucket_entities::<SharedMobileTask>("mobile_shared_tasks")
        .unwrap_or_default();
    let Some(task) = tasks.into_iter().find(|t| t.id == task_id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "task not found" })),
        )
            .into_response();
    };
    let runs_map: BTreeMap<String, SharedMobileRun> = svc
        .store
        .load_bucket_entities::<SharedMobileRun>("mobile_shared_runs")
        .unwrap_or_default()
        .into_iter()
        .map(|r| (r.id.clone(), r))
        .collect();

    let runs_json: Vec<Value> = task
        .run_ids
        .iter()
        .filter_map(|rid| runs_map.get(rid))
        .map(|r| {
            json!({
                "id": r.id,
                "task_id": r.task_id,
                "prompt": r.prompt,
                "status": r.status,
                "reply": r.reply,
                "reply_preview": r.reply_preview,
                "started_at": r.started_at,
                "completed_at": r.completed_at,
                "executor": { "device_id": "home" },
            })
        })
        .collect();

    let (generation, max_seq, _) = current_sync_cursor(&svc);
    (
        StatusCode::OK,
        Json(json!({
            "task": {
                "id": task.id,
                "title": task.title,
                "pinned": task.pinned,
                "archived": task.archived,
            },
            "editable": true,
            "runs": runs_json,
            "next_before": Value::Null,
            "sync_cursor": {
                "generation": generation,
                "next_after_seq": max_seq,
            }
        })),
    )
        .into_response()
}

pub(crate) async fn handle_edge_task_patch(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    AxumPath(task_id): AxumPath<String>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    if let Err(resp) = authenticate_paired_device(&svc, &headers).await {
        return resp;
    }
    let tasks = svc
        .store
        .load_bucket_entities::<SharedMobileTask>("mobile_shared_tasks")
        .unwrap_or_default();
    let Some(mut task) = tasks.into_iter().find(|t| t.id == task_id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "task not found" })),
        )
            .into_response();
    };
    if let Some(title) = body.get("title").and_then(Value::as_str) {
        let trimmed = title.trim();
        if !trimmed.is_empty() {
            task.title = trimmed.to_owned();
        }
    }
    if let Some(pinned) = body.get("pinned").and_then(Value::as_bool) {
        task.pinned = pinned;
    }
    if let Some(archived) = body.get("archived").and_then(Value::as_bool) {
        task.archived = archived;
    }
    task.updated_at = now_epoch_secs();
    let _ = svc
        .store
        .save_bucket_entity("mobile_shared_tasks", &task.id, &task);
    append_sync_change(&svc, &task.id, None, false);

    (
        StatusCode::OK,
        Json(json!({
            "id": task.id,
            "title": task.title,
            "pinned": task.pinned,
            "archived": task.archived,
        })),
    )
        .into_response()
}

pub(crate) async fn handle_edge_run_submit(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    let dev = match authenticate_paired_device(&svc, &headers).await {
        Ok(d) => d,
        Err(resp) => return resp,
    };
    let prompt = body
        .get("prompt")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    if prompt.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "prompt must not be empty" })),
        )
            .into_response();
    }
    let workflow = body
        .get("workflow")
        .and_then(Value::as_str)
        .unwrap_or("general")
        .to_owned();

    let now = now_epoch_secs();
    let existing_task_id = body
        .get("task_id")
        .and_then(Value::as_str)
        .filter(|id| id.len() == 32 && id.chars().all(|c| c.is_ascii_hexdigit()))
        .map(str::to_owned);

    let mut task = if let Some(ref tid) = existing_task_id {
        svc.store
            .load_bucket_entities::<SharedMobileTask>("mobile_shared_tasks")
            .unwrap_or_default()
            .into_iter()
            .find(|t| &t.id == tid)
            .unwrap_or_else(|| SharedMobileTask {
                id: tid.clone(),
                title: summarize_title(prompt),
                pinned: false,
                archived: false,
                created_at: now,
                updated_at: now,
                run_ids: Vec::new(),
            })
    } else {
        SharedMobileTask {
            id: random_hex32(),
            title: summarize_title(prompt),
            pinned: false,
            archived: false,
            created_at: now,
            updated_at: now,
            run_ids: Vec::new(),
        }
    };

    let reply = execute_mobile_prompt(&svc, &dev, &task.id, prompt, &workflow).await;
    let preview: String = reply.chars().take(220).collect();
    let run_id = random_hex32();
    let completed = now_epoch_secs();

    let run = SharedMobileRun {
        id: run_id.clone(),
        task_id: task.id.clone(),
        prompt: prompt.to_owned(),
        workflow,
        status: "complete".to_owned(),
        reply: reply.clone(),
        reply_preview: preview.clone(),
        created_by_device: dev.device_id.clone(),
        started_at: now,
        completed_at: completed,
    };

    task.run_ids.insert(0, run_id.clone());
    task.updated_at = completed;

    let _ = svc
        .store
        .save_bucket_entity("mobile_shared_runs", &run.id, &run);
    let _ = svc
        .store
        .save_bucket_entity("mobile_shared_tasks", &task.id, &task);
    append_sync_change(&svc, &task.id, None, false);
    append_sync_change(&svc, &task.id, Some(&run.id), false);

    let _ = svc.store.append_audit(
        "mobile-shared-run",
        &dev.device_id,
        &format!("Paired device '{}' submitted shared workspace run", dev.display_name),
        &json!({ "task_id": task.id, "run_id": run.id }),
    );

    (
        StatusCode::OK,
        Json(run_to_edge_json(&run)),
    )
        .into_response()
}

pub(crate) async fn handle_edge_run_get(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    AxumPath(run_id): AxumPath<String>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authenticate_paired_device(&svc, &headers).await {
        return resp;
    }
    let runs = svc
        .store
        .load_bucket_entities::<SharedMobileRun>("mobile_shared_runs")
        .unwrap_or_default();
    let Some(run) = runs.into_iter().find(|r| r.id == run_id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "run not found" })),
        )
            .into_response();
    };
    (StatusCode::OK, Json(run_to_edge_json(&run))).into_response()
}

pub(crate) async fn handle_edge_notifications_inbox(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    AxumQuery(q): AxumQuery<BTreeMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authenticate_paired_device(&svc, &headers).await {
        return resp;
    }
    let pending_only = q.get("pending_only").map(|v| v == "true").unwrap_or(false);
    let mut notices = Vec::new();
    if !pending_only {
        let mut runs = svc
            .store
            .load_bucket_entities::<SharedMobileRun>("mobile_shared_runs")
            .unwrap_or_default();
        runs.sort_by(|a, b| b.completed_at.cmp(&a.completed_at));
        for r in runs.into_iter().take(20) {
            notices.push(json!({
                "run_id": r.id,
                "title": summarize_title(&r.prompt),
                "completed_at": r.completed_at,
            }));
        }
    }
    (
        StatusCode::OK,
        Json(json!({
            "notifications": notices,
            "next_before": Value::Null,
        })),
    )
        .into_response()
}

pub(crate) async fn handle_edge_capture_requests(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authenticate_paired_device(&svc, &headers).await {
        return resp;
    }
    (StatusCode::OK, Json(json!({ "requests": [] }))).into_response()
}

pub(crate) async fn handle_edge_workers(
    axum::extract::State(svc): axum::extract::State<DaemonService>,
    headers: HeaderMap,
) -> Response {
    if let Err(resp) = authenticate_paired_device(&svc, &headers).await {
        return resp;
    }
    let devices = svc.inner.lock().await.device_graph.devices();
    let workers: Vec<Value> = devices
        .into_iter()
        .filter(|d| !d.revoked)
        .map(|d| {
            json!({
                "id": hex32_from_str(&d.device_id),
                "raw_device_id": d.device_id,
                "name": d.display_name,
                "role": d.role,
            })
        })
        .collect();
    (StatusCode::OK, Json(json!({ "workers": workers }))).into_response()
}

fn summarize_title(prompt: &str) -> String {
    let first_line = prompt.lines().next().unwrap_or("Shared Task").trim();
    let mut s: String = first_line.chars().take(42).collect();
    if first_line.chars().count() > 42 {
        s.push('…');
    }
    if s.is_empty() {
        "Shared Task".to_owned()
    } else {
        s
    }
}

fn run_to_edge_json(run: &SharedMobileRun) -> Value {
    json!({
        "id": run.id,
        "task_id": run.task_id,
        "prompt": run.prompt,
        "workflow": run.workflow,
        "status": run.status,
        "reply": run.reply,
        "reply_preview": run.reply_preview,
        "started_at": run.started_at,
        "completed_at": run.completed_at,
        "executor": { "device_id": "home" },
        "activities": [],
        "artifacts": [],
    })
}

async fn execute_mobile_prompt(
    svc: &DaemonService,
    dev: &PairedDevice,
    task_id: &str,
    prompt: &str,
    workflow: &str,
) -> String {
    let rag_hits = svc
        .nas_rag
        .search(&mocon_protocol::RagQuery {
            collection_id: "homelab-vault".to_owned(),
            query: prompt.to_owned(),
            top_k: 3,
            privacy_strict: false,
        })
        .unwrap_or_default();
    let has_pool_members = !svc.inner.lock().await.billing.members().is_empty();

    if workflow != "rag-hybrid" && has_pool_members {
        let mut sys_ctx = String::from("You are running on the user's private Mocon BYOC Hub.");
        if !rag_hits.is_empty() {
            sys_ctx.push_str("\nVerified private NAS knowledge excerpts:\n");
            for hit in &rag_hits {
                sys_ctx.push_str(&format!(
                    "- {} (lines {}-{}): {}\n",
                    hit.document_path, hit.line_start, hit.line_end, hit.verbatim_excerpt
                ));
            }
        }
        let chat_req = json!({
            "model": "auto",
            "messages": [
                { "role": "system", "content": sys_ctx },
                { "role": "user", "content": prompt }
            ]
        });
        if let Ok((_, payload, sel)) = svc
            .execute_routed_chat(None, Some(task_id), None, chat_req)
            .await
            && let Some(text) = payload
                .pointer("/choices/0/message/content")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
        {
            return format!(
                "{text}\n\n— Routed via BYOC {:?} (`{}`)",
                sel.tier, sel.selected_member_id
            );
        }
    }

    let (device_count, plan_tier) = {
        let guard = svc.inner.lock().await;
        let devs = guard
            .device_graph
            .devices()
            .into_iter()
            .filter(|d| !d.revoked)
            .count();
        let tier = format!("{:?}", guard.billing.cluster_plan().tier);
        (devs, tier)
    };

    let mut out = format!(
        "[Mocon BYOC Hub · Cluster `home-cluster` · Plan `{plan_tier}`]\nSubmitted by `{}` (`{}`)\nPrompt: {prompt}\n",
        dev.display_name, dev.device_id
    );
    if !rag_hits.is_empty() {
        out.push_str("\nPrivate NAS Vault Citations:\n");
        for hit in &rag_hits {
            let short_sha: String = hit.content_sha256.chars().take(12).collect();
            out.push_str(&format!(
                "• {} (L{}-L{}, sha256:{}): {}\n",
                hit.document_path, hit.line_start, hit.line_end, short_sha, hit.verbatim_excerpt
            ));
        }
    } else {
        out.push_str(&format!(
            "\nHub Status: {device_count} active paired device(s), TLS X.509 pinned (`{}`). Add a local Ollama/vLLM or cloud upstream via `compute.probe_and_register` to enable live model generation.",
            &svc.hub_identity.sha256_fingerprint[..23]
        ));
    }
    out
}
