use super::{super::*, Validation};
use crate::plugins::{code_writeback, context_pack};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Confirmation {
    expected_rev: i64,
    base_commit: String,
    patch_sha256: String,
    destination: String,
    confirm: bool,
}

#[derive(Deserialize, Serialize)]
struct Receipt {
    base_commit: String,
    patch_sha256: String,
    destination_sha256: String,
    paths: Vec<String>,
    state: code_writeback::State,
}

struct Candidate {
    revision: i64,
    pack: context_pack::Pack,
    name: String,
    patch: String,
    sha256: String,
    receipt: Option<Receipt>,
    checkout: Option<PathBuf>,
}

fn digest(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}

fn receipt_name(number: usize) -> String {
    format!("patch-writeback-{number}.json")
}

fn candidate(host: &Host, id: &str, number: usize) -> ApiResult<Candidate> {
    let index = number.checked_sub(1).ok_or_else(ApiError::missing)?;
    let run = host.run(id)?;
    let turn = &run.record.turn;
    if turn.is_restored() {
        return Err(ApiError::conflict(
            "从备份恢复的补丁可查看，请重新运行后再写回",
        ));
    }
    if !matches!(turn.status, RunStatus::Complete) {
        return Err(ApiError::conflict("请等待代码补丁任务完成"));
    }
    let pack = turn
        .project_context()
        .filter(|pack| pack.is_git())
        .ok_or_else(|| ApiError::bad("任务缺少 Git 文件快照"))?;
    let patch = turn
        .artifacts
        .get(index)
        .filter(|file| file.name.ends_with(".patch"))
        .ok_or_else(ApiError::missing)?;
    let text = patch.text_file().ok_or_else(ApiError::missing)?;
    let name = receipt_name(number);
    let receipt = turn
        .artifacts
        .iter()
        .find(|file| file.name == name)
        .map(|file| serde_json::from_str::<Receipt>(&file.content).context("无法读取写回记录"))
        .transpose()?;
    let sha256 = digest(text);
    let checkout = if let Some(receipt) = &receipt {
        if receipt.base_commit != pack.revision || receipt.patch_sha256 != sha256 {
            return Err(ApiError::conflict("已有写回记录与补丁不一致"));
        }
        None
    } else {
        if turn.artifacts.len() >= run::MAX_ARTIFACTS {
            return Err(ApiError::conflict("此运行的产物已达上限，无法保存写回记录"));
        }
        let workflow = turn.workflow_id.as_deref().ok_or_else(ApiError::missing)?;
        Some(
            context_pack::writeback_repository(&host.root.join("plugins"), pack, workflow)
                .map_err(ApiError::input)?,
        )
    };
    Ok(Candidate {
        revision: run.revision,
        pack: pack.clone(),
        name: patch.name.clone(),
        patch: text.to_owned(),
        sha256,
        receipt,
        checkout,
    })
}

pub(super) async fn preview(
    State(state): State<Validation>,
    Path((id, number)): Path<(String, usize)>,
) -> Reply {
    let selected = dispatch(state.client, move |host| candidate(host, &id, number)).await?;
    if let Some(receipt) = selected.receipt {
        return ok(json!({"recorded":true,"receipt":receipt}));
    }
    let checkout = selected.checkout.context("缺少配置的仓库")?;
    tokio::task::spawn_blocking(move || {
        let inspected = code_writeback::check(
            &checkout,
            &selected.pack,
            &selected.name,
            &selected.patch,
            None,
        )
        .map_err(|error| ApiError::conflict(format!("{error:#}")))?;
        ok(json!({
            "expected_rev":selected.revision, "base_commit":selected.pack.revision,
            "patch_sha256":selected.sha256, "destination":inspected.destination,
            "paths":inspected.paths, "state":inspected.state,
        }))
    })
    .await
    .context("补丁预览意外中止")?
}

pub(super) async fn confirm(
    State(state): State<Validation>,
    Path((id, number)): Path<(String, usize)>,
    Json(input): Json<Confirmation>,
) -> Reply {
    if !input.confirm {
        return Err(ApiError::bad("需要管理员明确确认补丁写回"));
    }
    let permit = state
        .active
        .try_acquire_owned()
        .map_err(|_| ApiError::conflict("家庭节点正在验证或写回补丁"))?;
    let selected = dispatch(state.client.clone(), {
        let id = id.clone();
        move |host| candidate(host, &id, number)
    })
    .await?;
    if input.base_commit != selected.pack.revision || input.patch_sha256 != selected.sha256 {
        return Err(ApiError::conflict("Git 基线或补丁已变更，请重新预览"));
    }
    let destination_sha256 = digest(&input.destination);
    if let Some(receipt) = selected.receipt {
        if receipt.destination_sha256 != destination_sha256 {
            return Err(ApiError::conflict("工作区位置与已有写回记录不一致"));
        }
        return ok(json!({"replayed":true,"receipt":receipt}));
    }
    if input.expected_rev != selected.revision {
        return Err(ApiError::conflict("运行已更新，请重新预览"));
    }
    let checkout = selected.checkout.context("缺少配置的仓库")?;
    tokio::spawn(async move {
        let _permit = permit;
        let receipt = tokio::task::spawn_blocking(move || {
            let inspected = code_writeback::check(
                &checkout,
                &selected.pack,
                &selected.name,
                &selected.patch,
                Some(&input.destination),
            )
            .map_err(|error| ApiError::conflict(format!("{error:#}")))?;
            Ok::<_, ApiError>(Receipt {
                base_commit: selected.pack.revision,
                patch_sha256: selected.sha256,
                destination_sha256,
                paths: inspected.paths,
                state: inspected.state,
            })
        })
        .await
        .context("补丁写回意外中止")??;
        dispatch(state.client, move |host| {
            let mut run = host.run(&id)?;
            let original = run
                .record
                .turn
                .artifacts
                .get(number - 1)
                .and_then(run::Artifact::text_file);
            if !matches!(run.record.turn.status, RunStatus::Complete)
                || original.map(digest).as_deref() != Some(receipt.patch_sha256.as_str())
                || run.record.turn.artifacts.len() >= run::MAX_ARTIFACTS
            {
                return Err(ApiError::conflict(
                    "工作区操作已完成，运行发生变化，请重新预览以核对结果",
                ));
            }
            run.record.turn.artifacts.push(run::Artifact {
                name: receipt_name(number),
                content: serde_json::to_string_pretty(&receipt).context("无法保存写回记录")?,
                comparison: None,
                image: None,
                video: None,
                document: None,
                template: None,
            });
            host.history.save(&run.record)?;
            host.updates.send_replace(());
            ok(json!({"replayed":false,"receipt":receipt}))
        })
        .await
    })
    .await
    .context("补丁写回未能结束")?
}
