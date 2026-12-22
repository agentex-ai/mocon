use super::*;
use crate::{
    plugins::{code_verification, context_pack},
    run::portable::PatchRequest,
};
use std::ops::ControlFlow;

#[path = "code_apply.rs"]
mod apply;
#[derive(Clone)]
struct Validation {
    client: Client,
    active: Arc<Semaphore>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Verify {
    artifact: usize,
    expected_rev: i64,
}

pub(super) fn routes(client: Client) -> Router<Client> {
    Router::new()
        .route("/v1/runs/{id}/verify-patch", post(verify))
        .route(
            "/v1/worker/verify-patch",
            post(verify_worker).layer(DefaultBodyLimit::max(6 * 24 * 1024 + 2048)),
        )
        .route(
            "/v1/runs/{id}/artifacts/{number}/writeback",
            get(apply::preview).post(apply::confirm),
        )
        .with_state(Validation {
            client,
            active: Arc::new(Semaphore::new(1)),
        })
}

async fn verify_worker(
    State(state): State<Validation>,
    Extension(device): Extension<devices::Session>,
    Json(input): Json<PatchRequest>,
) -> Reply {
    if input.lease.release {
        return Err(ApiError::bad("验证请求不能释放执行租约"));
    }
    input.validate().map_err(ApiError::input)?;
    let PatchRequest {
        lease: proof,
        name,
        patch,
    } = input;
    let digest = code_verification::patch_digest(&patch);
    let prepared = dispatch(state.client.clone(), {
        let (device, proof, digest) = (device.clone(), proof.clone(), digest.clone());
        move |host| {
            device.require_current()?;
            let lease = execution::Lease::current(&mut host.remote, &device.id, &proof)?;
            let reports = lease.patch_reports.as_ref().ok_or_else(|| {
                ApiError::new(StatusCode::FORBIDDEN, "本次执行未配置家庭节点项目测试")
            })?;
            if let Some(report) = reports.get(&digest) {
                return Ok(ControlFlow::Break(report.clone()));
            }
            let stored = host
                .history
                .edge_run(&proof.run_id)?
                .ok_or_else(ApiError::missing)?;
            let turn = &stored.record.turn;
            let checkpoint = turn.checkpoint.as_ref().ok_or_else(ApiError::missing)?;
            let project = turn.project_context().ok_or_else(ApiError::missing)?;
            let workflow = turn.workflow_id.as_deref().ok_or_else(ApiError::missing)?;
            let (repo, settings) =
                context_pack::verification(&host.root.join("plugins"), project, workflow)
                    .map_err(ApiError::input)?;
            let permit = state
                .active
                .try_acquire_owned()
                .map_err(|_| ApiError::conflict("家庭节点正在验证或写回补丁"))?;
            lease.reserve_tool(checkpoint)?;
            Ok(ControlFlow::Continue((
                project.clone(),
                repo,
                settings,
                permit,
            )))
        }
    })
    .await?;
    let (project, repo, settings, permit) = match prepared {
        ControlFlow::Break(report) => return ok(json!(report)),
        ControlFlow::Continue(prepared) => prepared,
    };
    // A dropped HTTP connection must not release the running test's permit.
    tokio::spawn(async move {
        let _permit = permit;
        let outcome = tokio::task::spawn_blocking(move || {
            code_verification::verify(&repo, &project, &name, &patch, settings)
        })
        .await
        .context("隔离测试意外中止")?;
        dispatch(state.client, move |host| {
            device.require_current()?;
            let lease = execution::Lease::current(&mut host.remote, &device.id, &proof)?;
            let reports = lease.patch_reports.as_mut().context("项目测试授权已失效")?;
            let report = match outcome {
                Ok(report) => {
                    reports.insert(digest, report.clone());
                    report
                }
                Err(error) => code_verification::Report {
                    passed: false,
                    text: format!("隔离项目测试未完成\n{error:#}"),
                },
            };
            ok(json!(report))
        })
        .await
    })
    .await
    .context("无法返回家庭节点项目测试结果")?
}

fn completed(host: &Host, id: &str, expected_rev: i64) -> ApiResult<EdgeRun> {
    let run = host.run(id)?;
    if run.revision != expected_rev || !matches!(run.record.turn.status, RunStatus::Complete) {
        return Err(ApiError::conflict("请刷新已完成的代码补丁任务后再验证"));
    }
    Ok(run)
}

async fn verify(
    State(state): State<Validation>,
    device: Option<Extension<devices::Session>>,
    Path(id): Path<String>,
    Json(input): Json<Verify>,
) -> Reply {
    let permit = state
        .active
        .try_acquire_owned()
        .map_err(|_| ApiError::conflict("家庭节点正在运行另一项隔离测试"))?;
    let index = input
        .artifact
        .checked_sub(1)
        .ok_or_else(ApiError::missing)?;
    let expected = input.expected_rev;
    let name = code_verification::artifact_name(input.artifact);
    let (project, patch_name, patch, repo, settings) = dispatch(state.client.clone(), {
        let (id, name, device) = (id.clone(), name.clone(), device.clone());
        move |host| {
            devices::require_current(device)?;
            let run = completed(host, &id, expected)?;
            let turn = &run.record.turn;
            let project = turn
                .project_context()
                .filter(|project| project.is_git())
                .ok_or_else(|| ApiError::bad("任务缺少 Git 文件快照"))?;
            let workflow = turn.workflow_id.as_deref().ok_or_else(ApiError::missing)?;
            let patch = turn
                .artifacts
                .get(index)
                .filter(|artifact| artifact.name.ends_with(".patch"))
                .ok_or_else(ApiError::missing)?;
            let text = patch.text_file().ok_or_else(ApiError::missing)?;
            if turn.artifacts.len() >= run::MAX_ARTIFACTS
                && !turn.artifacts.iter().any(|file| file.name == name)
            {
                return Err(ApiError::conflict("此运行的产物已达上限"));
            }
            let (repo, settings) =
                context_pack::verification(&host.root.join("plugins"), project, workflow)
                    .map_err(ApiError::input)?;
            Ok((
                project.clone(),
                patch.name.clone(),
                text.to_owned(),
                repo,
                settings,
            ))
        }
    })
    .await?;
    // Save the result even if the requesting device loses its HTTP connection.
    tokio::spawn(async move {
        let _permit = permit;
        let report = tokio::task::spawn_blocking(move || {
            code_verification::verify(&repo, &project, &patch_name, &patch, settings)
                .unwrap_or_else(|error| code_verification::Report {
                    passed: false,
                    text: format!("隔离项目测试未完成\n{error:#}"),
                })
        })
        .await
        .context("隔离测试意外中止")?;
        dispatch(state.client, move |host| {
            devices::require_current(device)?;
            let mut run = completed(host, &id, expected)?;
            let artifact = code_verification::artifact(input.artifact, report.text);
            let artifacts = &mut run.record.turn.artifacts;
            if let Some(saved) = artifacts
                .iter_mut()
                .find(|saved| saved.name == artifact.name)
            {
                *saved = artifact;
            } else {
                artifacts.push(artifact);
            }
            host.history.save(&run.record)?;
            host.updates.send_replace(());
            ok(json!({ "passed": report.passed, "run": host.snapshot(&host.run(&id)?, true) }))
        })
        .await
    })
    .await
    .context("隔离测试未能写回运行")?
}
