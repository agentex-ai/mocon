use super::*;
use crate::plugins::code_verification::{self, Report};
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};

pub(crate) const PROTOCOL: u8 = 1;
pub(crate) const MAX_WIKI_REPLY: usize = MAX_TOOL_TEXT;
pub(crate) const MAX_REMOTE_REPLY: usize = 4 * 1024 * 1024;

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Heartbeat {
    pub run_id: String,
    pub epoch: i64,
    pub instance: String,
    #[serde(default)]
    pub release: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WikiRequest {
    pub lease: Heartbeat,
    pub query: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WebRequest {
    pub lease: Heartbeat,
    pub arguments: Value,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BrowserSessionRequest {
    pub lease: Heartbeat,
    pub arguments: Value,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HistoryArtifactRequest {
    pub lease: Heartbeat,
    pub read: history::ArtifactRead,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ConsultationRequest {
    pub lease: Heartbeat,
    pub input: consultation::Input,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PatchRequest {
    pub lease: Heartbeat,
    pub name: String,
    pub patch: String,
}

impl PatchRequest {
    pub(crate) fn validate(&self) -> Result<()> {
        artifact_name(Some(&self.name), None)?;
        ensure!(self.name.ends_with(".patch"), "请提交 .patch 文本补丁");
        validate_text_artifact(&self.patch)
    }
}

pub(crate) struct HomeTools {
    pub connection: crate::edge::HomeConnection,
    pub lease: Heartbeat,
    pub verify_code_patch: bool,
}

impl HomeTools {
    pub(super) async fn read_history_artifact(&self, read: history::ArtifactRead) -> Result<String> {
        let packet = HistoryArtifactRequest { lease: self.lease.clone(), read };
        let response = self.connection.send(reqwest::Method::POST, "v1/worker/history-artifact", |request| {
            request.timeout(Duration::from_secs(15)).json(&packet)
        }).await?;
        read_reply(response, 6 * ATTACHMENT_PAGE_BYTES + 64).await
    }

    pub(super) async fn verify_patch(&self, name: String, patch: String) -> Result<Report> {
        let packet = PatchRequest {
            lease: self.lease.clone(),
            name,
            patch,
        };
        let response = self
            .connection
            .send(reqwest::Method::POST, "v1/worker/verify-patch", |request| {
                request.timeout(Duration::from_secs(75)).json(&packet)
            })
            .await?;
        read_reply(response, 128 * 1024).await
    }

    pub(super) async fn web(&self, arguments: Value) -> Result<Value> {
        let packet = WebRequest {
            lease: self.lease.clone(),
            arguments,
        };
        let response = self
            .connection
            .send(reqwest::Method::POST, "v1/worker/web", |request| {
                request.timeout(Duration::from_secs(23)).json(&packet)
            })
            .await?;
        read_reply(response, MAX_TOOL_TEXT).await
    }

    pub(super) async fn browser_session(&self, arguments: Value) -> Result<Value> {
        let packet = BrowserSessionRequest {
            lease: self.lease.clone(),
            arguments,
        };
        let timeout = packet
            .arguments
            .get("timeout_ms")
            .and_then(Value::as_u64)
            .map(|milliseconds| Duration::from_millis(milliseconds.saturating_add(2_000)))
            .unwrap_or_else(|| Duration::from_secs(20));
        let response = self
            .connection
            .send(
                reqwest::Method::POST,
                "v1/worker/browser-session",
                |request| request.timeout(timeout).json(&packet),
            )
            .await?;
        read_reply(response, MAX_REMOTE_REPLY).await
    }

    pub(super) async fn lookup(&self, query: String) -> Result<Vec<wiki::Article>> {
        #[derive(Deserialize)]
        struct Search {
            articles: Vec<wiki::Article>,
        }
        let packet = WikiRequest {
            lease: self.lease.clone(),
            query,
        };
        let response = self
            .connection
            .send(reqwest::Method::POST, "v1/worker/wiki", |request| {
                request.timeout(Duration::from_secs(15)).json(&packet)
            })
            .await?;
        let search: Search = read_reply(response, MAX_WIKI_REPLY).await?;
        Ok(search.articles)
    }

    pub(super) async fn consult(&self, input: consultation::Input) -> Result<String> {
        #[derive(Deserialize)]
        struct Advice {
            advice: String,
        }
        let packet = ConsultationRequest {
            lease: self.lease.clone(),
            input,
        };
        let response = self
            .connection
            .send(reqwest::Method::POST, "v1/worker/consultation", |request| {
                request
                    .timeout(consultation::TIMEOUT + Duration::from_secs(5))
                    .json(&packet)
            })
            .await?;
        let result: Advice = read_reply(response, 6 * consultation::MAX_REPLY + 64).await?;
        ensure!(
            result.advice.len() <= consultation::MAX_REPLY,
            "协作模型回复过长"
        );
        Ok(result.advice)
    }
}

pub(crate) async fn read_reply<T: DeserializeOwned>(
    response: reqwest::Response,
    max: usize,
) -> Result<T> {
    read_json_body(response.error_for_status()?, max).await
}

#[cfg(any(feature = "desktop", feature = "foreground-worker"))]
pub(crate) fn run_source_path(run_id: &str, reference: &str) -> Result<String> {
    ensure!(
        run_id.len() == 32 && run_id.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "运行标识无效"
    );
    ensure!((1..=128).contains(&reference.len()), "原文引用无效");
    let mut query = url::form_urlencoded::Serializer::new(String::new());
    query.append_pair("ref", reference);
    Ok(format!("v1/runs/{run_id}/source?{}", query.finish()))
}

pub(crate) async fn read_json_body<T: DeserializeOwned>(
    mut response: reqwest::Response,
    max: usize,
) -> Result<T> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(
            bytes.len().saturating_add(chunk.len()) <= max,
            "家庭节点应答超过体积限制"
        );
        bytes.extend_from_slice(&chunk);
    }
    Ok(serde_json::from_slice(&bytes)?)
}

pub(crate) fn reserve_home_tool(checkpoint: &Checkpoint, used: usize) -> Result<usize> {
    checkpoint.remaining()?;
    let Some(PendingStep::Tools(reserved)) = checkpoint.pending else {
        bail!("运行没有等待派发的工具");
    };
    let used = used.max(checkpoint.tools.saturating_sub(reserved));
    ensure!(used < checkpoint.tools, "已用完本批工具调用额度");
    Ok(used + 1)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Work {
    pub run_id: String,
    pub epoch: i64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub verify_code_patch: bool,
    model: String,
    prompt: String,
    workflow: Option<(String, String)>,
    checkpoint: Checkpoint,
    artifact_count: usize,
    attachments: Vec<File>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    name: String,
    format: Option<String>,
    data_base64: String,
}

pub(crate) fn workflow_digest(workflow: &Workflow) -> Result<String> {
    ensure!(
        matches!(
            workflow.kind,
            WorkflowKind::Prompt
                | WorkflowKind::QuoteComparison
                | WorkflowKind::TableAnalysis
                | WorkflowKind::DeepAnalysis
                | WorkflowKind::CodePatch
                | WorkflowKind::OfflineWiki
        ) || workflow.retrieves_public_web(),
        "这个工作流依赖当前节点的服务或授权资源，暂时无法交接"
    );
    ensure!(
        workflow.tool.is_none()
            && workflow.mcp_tool.is_none()
            && workflow.mcp_server.is_none()
            && (workflow.web_renderer.is_none() || workflow.retrieves_public_web())
            && workflow.context_pack.as_deref().is_none_or(|pack| {
                pack.is_skill() || workflow.kind == WorkflowKind::CodePatch && pack.is_git()
            })
            && !workflow.memory
            && !workflow.conversation_search
            && !workflow.conversation_summary,
        "这个工作流依赖当前节点的服务或授权资源，暂时无法交接"
    );
    let fingerprint = serde_json::to_vec(&(
        PROTOCOL,
        &workflow.id,
        workflow.kind,
        &workflow.instructions,
        workflow.ask_user,
        workflow.plan_review,
        table_analysis::VERSION,
        deep_analysis::VERSION,
    ))?;
    let mut digest = Sha256::new();
    digest.update(fingerprint);
    if workflow.require_artifact {
        digest.update(b"require-artifact-v1");
    }
    if workflow.reply_only {
        digest.update(b"reply-only-v1");
    }
    if workflow.compact_attachment_reads {
        digest.update(b"compact-attachment-reads-v1");
    }
    if workflow.bounded_attachment_reads {
        digest.update(b"bounded-attachment-reads-v1");
    }
    if workflow.kind == WorkflowKind::CodePatch {
        digest.update(b"git-code-patch-v3");
    } else if workflow.context_pack.is_some() {
        digest.update(b"skill-references-v1");
    }
    if workflow.kind == WorkflowKind::DeepAnalysis {
        digest.update(b"checked-summary-v1");
    }
    if workflow.kind == WorkflowKind::OfflineWiki {
        digest.update(b"home-wiki");
        digest.update([wiki::VERSION]);
    }
    if workflow.retrieves_public_web() {
        digest.update(b"home-web");
        digest.update(web_query::VERSION);
    }
    if workflow.retrieval_only() {
        digest.update(b"retrieval-citation-v2");
    }
    Ok(format!("{:x}", digest.finalize()))
}

pub(crate) const HOME_WIKI_CAPABILITY: &str = "retrieval:wiki";

pub(crate) fn home_wiki_digest() -> Result<String> {
    workflow_digest(&plugins::home_wiki_workflow(HOME_WIKI_CAPABILITY))
}

fn portable_checkpoint(checkpoint: &Checkpoint) -> Result<()> {
    ensure!(
        checkpoint.version == CHECKPOINT_VERSION
            && checkpoint.library_sources.is_empty()
            && checkpoint.memory_sources.is_empty()
            && checkpoint
                .project_context
                .as_ref()
                .is_none_or(|pack| pack.is_skill() || pack.is_git())
            && checkpoint.mcp_catalog.is_none()
            && !checkpoint.allow_skill_operations
            && checkpoint.conversation_summary.is_none(),
        "检查点包含当前节点才能解析的资源"
    );
    Ok(())
}

impl Work {
    pub(crate) fn build(run_id: String, epoch: i64, turn: &Turn, run: &Run) -> Result<Self> {
        let checkpoint = turn.checkpoint.as_ref().context("这次运行没有恢复点")?;
        portable_checkpoint(checkpoint)?;
        let mut checkpoint = checkpoint.clone();
        checkpoint.home_web_search_dates = run.workflow.as_ref().is_some_and(|workflow| {
            workflow.retrieves_public_web()
                && plugins::web_search::supports_freshness(workflow.web_search.as_ref())
        });
        checkpoint.home_history_artifact_find = !checkpoint.history_artifacts.is_empty();
        let workflow = run
            .workflow
            .as_ref()
            .map(|workflow| {
                Ok::<_, anyhow::Error>((workflow.id.clone(), workflow_digest(workflow)?))
            })
            .transpose()?;
        let attachments = run
            .attachments
            .iter()
            .map(|file| {
                let bytes = file
                    .image()
                    .or_else(|| file.text().map(str::as_bytes))
                    .context("附件缺少可迁移的正文")?;
                Ok(File {
                    name: file.name.clone(),
                    format: file
                        .document_format()
                        .map(|format| format.extension().into()),
                    data_base64: STANDARD.encode(bytes),
                })
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            run_id,
            epoch,
            verify_code_patch: false,
            model: run.model.clone(),
            prompt: run.prompt.clone(),
            workflow,
            checkpoint,
            artifact_count: turn.artifacts.len(),
            attachments,
        })
    }

    pub(crate) fn start(
        self,
        gateway: &Gateway,
        workflows: &[Workflow],
    ) -> Result<(Run, Checkpoint, usize)> {
        portable_checkpoint(&self.checkpoint)?;
        ensure!(
            self.attachments.len() <= MAX_ATTACHMENTS,
            "附件数量超出限制"
        );
        let mut workflow = self
            .workflow
            .as_ref()
            .map(|(id, digest)| {
                let workflow = plugins::worker_home_wiki(id)
                    .or_else(|| plugins::workflow_by_id(workflows, id))
                    .context("目标设备缺少工作流")?;
                ensure!(
                    workflow_digest(&workflow)? == *digest,
                    "目标设备的工作流版本不同"
                );
                Ok::<_, anyhow::Error>(workflow)
            })
            .transpose()?;
        let project = self.checkpoint.project_context.as_ref();
        if let Some(workflow) = workflow.as_mut().filter(|workflow| workflow.kind == WorkflowKind::CodePatch) {
            let project = project.filter(|pack| pack.is_git()).context("代码补丁缺少已授权的快照")?;
            workflow.context_pack = Some(std::sync::Arc::new(project.clone()));
        } else {
            ensure!(
                project.is_none_or(Pack::is_skill)
                    && project.map(|pack| &pack.id)
                        == workflow.as_ref()
                            .and_then(|workflow| workflow.context_pack.as_ref())
                            .map(|pack| &pack.id),
                "技能参考资料与工作流不一致"
            );
        }
        let attachments: Vec<Attachment> = self
            .attachments
            .into_iter()
            .map(|file| {
                let bytes = STANDARD.decode(file.data_base64)?;
                if let Some(format) = file.format {
                    Attachment::from_document_text(
                        file.name,
                        DocumentFormat::parse(&format)?,
                        String::from_utf8(bytes)?,
                    )
                } else {
                    Attachment::from_bytes(file.name, bytes)
                }
            })
            .collect::<Result<_>>()?;
        ensure!(
            gateway.can_chat(
                &self.model,
                attachments.iter().any(|file| file.image().is_some())
            ),
            "目标设备缺少所需的本地模型能力"
        );
        self.checkpoint.remaining()?;
        Ok((
            Run {
                gateway: gateway.clone(),
                model: self.model,
                prompt: self.prompt,
                context: Default::default(),
                workflow,
                attachments,
                history_path: None,
            },
            self.checkpoint,
            self.artifact_count,
        ))
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Progress {
    pub epoch: i64,
    pub sequence: i64,
    pub text: String,
    pub activities: Vec<Activity>,
    pub update: Boundary,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Boundary {
    Commit(Box<Commit>),
    Failed(String),
}

impl Boundary {
    pub(crate) fn ends_run(&self) -> bool {
        match self {
            Self::Commit(commit) => {
                commit.conclusion.is_some()
                    || commit.checkpoint.question.is_some()
                    || commit.checkpoint.pending_capture().is_some()
            }
            Self::Failed(_) => true,
        }
    }
}

impl Progress {
    pub(crate) fn apply(
        self,
        turn: &mut Turn,
        wiki_articles: &[wiki::Article],
        consultation_reply: Option<&str>,
        retrieval_only: bool,
        web_pages: Option<&[Value]>,
        patch_reports: Option<&BTreeMap<String, Report>>,
    ) -> Result<()> {
        ensure!(
            matches!(turn.status, RunStatus::Running),
            "任务已经停止执行"
        );
        ensure!(
            self.text.len() <= MAX_REMOTE_REPLY && self.activities.len() <= 128,
            "更新超出限制"
        );
        let before = turn.checkpoint.as_ref().context("运行缺少检查点")?;
        let awaiting = before
            .consultation
            .as_ref()
            .is_some_and(consultation::Grant::awaiting);
        let needs_sources = retrieval_only && retrieval::references(before).is_none();
        ensure!(
            (!awaiting && !needs_sources) || self.text.is_empty(),
            "完成协作或证据核对前不能提交答复"
        );
        if let Boundary::Commit(commit) = &self.update {
            let after = &commit.checkpoint;
            portable_checkpoint(after)?;
            ensure!(
                before.alternative_reply == after.alternative_reply
                    && (!before.alternative_reply || commit.artifacts.is_empty()),
                "执行节点修改了答复的只读范围"
            );
            let capture_allowed = match (&before.capture_tool, &after.capture_tool) {
                (
                    Some(CaptureTool::Authorized {
                        target: granted,
                        kind: granted_kind,
                    }),
                    Some(CaptureTool::Pending {
                        target,
                        purpose,
                        call,
                        kind,
                    }),
                ) => {
                    granted == target
                        && granted_kind == kind
                        && after.has_capture_budget(*kind)
                        && valid_capture_purpose(purpose)
                        && !call.is_empty()
                        && call.len() <= 256
                        && !call.chars().any(char::is_control)
                        && commit.conclusion.is_none()
                        && after.question.is_none()
                        && turn.attachments.len() < MAX_ATTACHMENTS
                }
                (before, after) => before == after,
            };
            let consultation_allowed = before.consultation == after.consultation
                || (commit.conclusion.is_none()
                    && after.question.is_none()
                    && before
                        .consultation
                        .as_ref()
                        .zip(after.consultation.as_ref())
                        .is_some_and(|(prior, next)| {
                            (matches!(after.pending, Some(PendingStep::Tools(1)))
                                && before.tools.checked_add(1) == Some(after.tools)
                                && prior.newly_reserved_by(next))
                                || (after.pending.is_none()
                                    && before.tools == after.tools
                                    && (prior.newly_focused_by(next)
                                        || (consultation_reply.is_some()
                                            && matches!(
                                                before.pending,
                                                Some(PendingStep::Tools(1))
                                            )
                                            && prior.newly_completed_by(next))))
                        }));
            let added = after
                .wiki_sources
                .strip_prefix(before.wiki_sources.as_slice())
                .context("执行节点修改了已保存的 Wiki 引文")?;
            for (offset, source) in added.iter().enumerate() {
                ensure!(
                    source.source
                        == turn.attachments.len() + before.wiki_sources.len() + offset + 1
                        && wiki_articles.contains(&source.article)
                        && !before
                            .wiki_sources
                            .iter()
                            .chain(&added[..offset])
                            .any(|saved| { saved.article.sha256 == source.article.sha256 }),
                    "执行节点提交了无法核验的 Wiki 引文"
                );
            }
            if let Some(web_pages) = web_pages {
                let accepted: Vec<_> = research_pages(&before.messages).collect();
                let proposed: Vec<_> = research_pages(&after.messages).collect();
                let added = proposed
                    .strip_prefix(accepted.as_slice())
                    .context("已保存的网页原文发生变化")?;
                for (offset, page) in added.iter().enumerate() {
                    let mut payload = page.clone();
                    let source = payload
                        .as_object_mut()
                        .and_then(|page| page.remove("source"));
                    ensure!(
                        source == Some(json!(turn.attachments.len() + accepted.len() + offset + 1))
                            && web_pages.contains(&payload),
                        "网页原文必须来自本次租约的检索结果"
                    );
                }
            }
            if retrieval_only {
                ensure!(
                    web_pages.is_some() || research_pages(&after.messages).next().is_none(),
                    "本次检索未授权公开网页"
                );
                retrieval::validate_new_citations(before, after)?;
                if matches!(commit.conclusion, Some(Ok(_))) {
                    ensure!(
                        retrieval::references(after).is_some(),
                        "检索答复缺少已核对的引用"
                    );
                }
            }
            ensure!(
                after.retrieval_advice == before.retrieval_advice
                    || (retrieval_only
                        && before.retrieval_advice.is_none()
                        && before.reserved_consultation().is_some()
                        && after.retrieval_advice.as_deref().is_some_and(|advice| {
                            consultation_reply == Some(advice)
                        })),
                "执行节点提交了未经家庭节点收到的协作答复"
            );
            if before.require_artifact {
                if matches!(commit.conclusion, Some(Ok(_))) {
                    ensure!(
                        !turn.artifacts.is_empty() || !commit.artifacts.is_empty(),
                        "任务尚未收到有效产物"
                    );
                }
                if let Some(reports) = patch_reports {
                    validate_patch_reports(turn.artifacts.len(), &commit.artifacts, reports)?;
                } else {
                    for artifact in &commit.artifacts {
                        ensure!(
                            artifact.document.is_none()
                                && artifact.comparison.is_none()
                                && artifact.template.is_none(),
                            "任务需要文本产物"
                        );
                        artifact_name(Some(&artifact.name), None)?;
                        validate_text_artifact(&artifact.content)?;
                        if let Some(project) =
                            before.project_context.as_ref().filter(|pack| pack.is_git())
                        {
                            plugins::code_patch::validate(
                                project,
                                &artifact.name,
                                &artifact.content,
                            )?;
                        }
                    }
                }
            }
            ensure!(
                after.artifact_review == before.artifact_review,
                "产物审阅状态只能由家庭节点更新"
            );
            if let Some(question) = after.question.as_ref().filter(|question| question.review_artifacts.is_some()) {
                ensure!(
                    before.artifact_review.as_ref().is_some_and(|review| {
                        review.approved.is_empty() && turn.artifacts.len() + commit.artifacts.len() > review.floor
                    }) && commit.conclusion.is_none()
                        && question.plan.is_empty() && question.fields.is_empty() && question.options.is_empty(),
                    "产物审阅需要尚未确认的新草稿"
                );
            }
            if let Some(review) = &before.artifact_review {
                ensure!(
                    if review.approved.is_empty() {
                        !matches!(commit.conclusion, Some(Ok(_)))
                    } else {
                        commit.artifacts.is_empty()
                    },
                    "交付需要先确认对应的产物版本"
                );
            }
            ensure!(
                after.scope == before.scope
                    && capture_allowed
                    && consultation_allowed
                    && after.require_artifact == before.require_artifact
                    && after.history_artifacts == before.history_artifacts
                    && after.form_template == before.form_template
                    && (!before.artifact_reminded || after.artifact_reminded)
                    && ((!awaiting && !needs_sources) || !matches!(commit.conclusion, Some(Ok(_))))
                    && after.capture_pause_ms == before.capture_pause_ms
                    && after.phone_photo_attached == before.phone_photo_attached
                    && after.deadline_ms == before.deadline_ms
                    && after.resumes == before.resumes
                    && after.reply_len == before.reply_len
                    && after.project_context == before.project_context
                    && turn.artifacts.len().saturating_add(commit.artifacts.len()) <= MAX_ARTIFACTS
                    && commit
                        .artifacts
                        .iter()
                        .all(|artifact| artifact.binary().is_none())
                    && !matches!(
                        after.pending,
                        Some(
                            super::PendingStep::GenerationRequest { .. }
                                | super::PendingStep::GenerationTask { .. }
                        )
                    )
                    && (before.rounds..=before.limits().max_rounds).contains(&after.rounds)
                    && (before.route_attempts..=before.limits().max_route_attempts)
                        .contains(&after.route_attempts)
                    && (before.tools..=before.limits().max_tools).contains(&after.tools)
                    && (before.tool_bytes..=before.limits().max_tool_text)
                        .contains(&after.tool_bytes),
                "目标设备提交的检查点与现有运行不一致"
            );
        }
        turn.reply.push_str(&self.text);
        for activity in self.activities {
            turn.record_activity(activity);
        }
        match self.update {
            Boundary::Commit(commit) => turn.apply_commit(*commit),
            Boundary::Failed(error) => {
                turn.retain_interrupted_reply();
                turn.status = RunStatus::Failed(error);
            }
        }
        Ok(())
    }
}

fn validate_patch_reports(
    saved: usize,
    artifacts: &[Artifact],
    reports: &BTreeMap<String, Report>,
) -> Result<()> {
    let (pairs, remaining) = artifacts.as_chunks::<2>();
    ensure!(remaining.is_empty(), "补丁及家庭节点测试报告须同时提交");
    for (index, [patch, proof]) in pairs.iter().enumerate() {
        artifact_name(Some(&patch.name), None)?;
        ensure!(patch.name.ends_with(".patch"), "请提交 .patch 文本补丁");
        let text = patch.text_file().context("补丁须为文本")?;
        let report = reports
            .get(&code_verification::patch_digest(text))
            .filter(|report| report.passed)
            .context("补丁尚未通过家庭节点的项目测试")?;
        ensure!(
            patch.comparison.is_none()
                && patch.template.is_none()
                && proof.comparison.is_none()
                && proof.template.is_none()
                && proof.name == code_verification::artifact_name(saved + index * 2 + 1)
                && proof.text_file() == Some(report.text.as_str()),
            "补丁测试报告与家庭节点记录不一致"
        );
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn worker_cannot_commit_a_patch_with_a_forged_or_unrelated_report() -> Result<()> {
    let mut patch = code_verification::artifact(1, "tested patch".into());
    patch.name = "changes.patch".into();
    let digest = code_verification::patch_digest(&patch.content);
    let mut files = [
        patch,
        code_verification::artifact(3, "passed report".into()),
    ];
    let mut reports = BTreeMap::new();
    assert!(validate_patch_reports(2, &files, &reports).is_err());
    reports.insert(
        digest.clone(),
        Report { passed: false, text: files[1].content.clone() },
    );
    assert!(validate_patch_reports(2, &files, &reports).is_err());
    reports.get_mut(&digest).unwrap().passed = true;
    validate_patch_reports(2, &files, &reports)?;
    files[1].content.push_str(" forged");
    assert!(validate_patch_reports(2, &files, &reports).is_err());
    files[1].content.truncate("passed report".len());
    files[0].content.push_str(" modified");
    assert!(validate_patch_reports(2, &files, &reports).is_err());
    Ok(())
}
