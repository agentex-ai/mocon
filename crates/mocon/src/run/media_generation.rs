use super::*;
use model_gateway::{GenerationTaskStatus, accepted_task};
use sha2::{Digest, Sha256};

pub(crate) const MAX_GENERATED_IMAGE: usize = 16 * 1024 * 1024;
const MAX_IMAGE_RESPONSE: usize = MAX_GENERATED_IMAGE.div_ceil(3) * 4 + 64 * 1024;

pub(crate) fn decode_generated_image(bytes: &[u8]) -> Result<image::DynamicImage> {
    ensure!(bytes.len() <= MAX_GENERATED_IMAGE, "生成的图片超过 16 MiB");
    decode_png_or_jpeg(bytes)
}

impl Run {
    pub(super) fn video_image(&self) -> Result<Option<(&'static str, &[u8])>> {
        match (
            self.gateway.video_input(&self.model),
            self.attachments.as_slice(),
        ) {
            (Some(VideoInput::Text), []) => Ok(None),
            (Some(VideoInput::Image), [file]) => {
                let bytes = file.image().context("图生视频需要一张 PNG 或 JPEG 首帧")?;
                let mime = attachment_image_mime(bytes).context("首帧格式无效")?;
                Ok(Some((mime, bytes)))
            }
            (Some(VideoInput::Text), _) => bail!("文生视频只接收文本"),
            _ => bail!("图生视频需要一张 PNG 或 JPEG 首帧"),
        }
    }

    pub(super) async fn generate_media<F: Fn() + Sync>(
        self,
        kind: Generation,
        mut checkpoint: Checkpoint,
        artifact_count: usize,
        reporter: &Reporter<F>,
    ) -> Result<()> {
        if checkpoint.has_generation_task() {
            return self.poll_submitted_media(kind, checkpoint, reporter).await;
        }
        ensure!(
            checkpoint.pending.is_none() && checkpoint.route_attempts == 0 && artifact_count == 0,
            "这次运行已提交生成请求，请使用「重新运行」再次生成"
        );
        let label = kind.label();
        let instructions = &self
            .workflow
            .as_ref()
            .with_context(|| format!("{label}生成插件不可用"))?
            .instructions;
        let mut body = json!({
            "model": self.model,
            "prompt": format!("{}\n\n{}", self.prompt, instructions),
            "n": 1,
        });
        if kind == Generation::Video
            && let Some((mime, bytes)) = self.video_image()?
        {
            body["image"] = format!("data:{mime};base64,{}", STANDARD.encode(bytes)).into();
        }
        let reserve = |target: &model_gateway::Target| {
            checkpoint.rounds = 1;
            checkpoint.route_attempts = 1;
            checkpoint.pending = Some(PendingStep::GenerationRequest {
                kind,
                provider: target.provider.clone(),
                model: target.model.clone(),
            });
            let reservation = Commit {
                checkpoint: checkpoint.clone(),
                artifacts: vec![],
                activities: vec![reporter.event(ActivityKind::Tool {
                    title: format!("正在生成{label}"),
                    ok: true,
                    preview: None,
                })],
                conclusion: None,
                advance_reply: false,
            };
            async move {
                reporter
                    .commit(reservation)
                    .await
                    .map(drop)
                    .map_err(|error| format!("{error:#}"))
            }
        };
        let request = match kind {
            Generation::Image => self.gateway.request_image(body, reserve).await,
            Generation::Video => self.gateway.request_video(body, reserve).await,
        };
        let routed = match request {
            Ok(routed) => routed,
            Err(error) => {
                reporter.route(error.attempts).await?;
                bail!("{}", error.message);
            }
        };
        reporter.route(routed.attempts).await?;
        if self.gateway.is_async_generation_route(&self.model, kind) {
            let id = accepted_task(routed.response, kind).await?;
            let Some(PendingStep::GenerationRequest {
                provider, model, ..
            }) = checkpoint.pending.take()
            else {
                bail!("{label}任务缺少已提交的路由");
            };
            checkpoint.pending = Some(PendingStep::GenerationTask {
                kind,
                provider,
                model,
                id,
                accepted_ms: epoch_ms()?,
                phase: GenerationPhase::Queued,
            });
            reporter
                .commit(Commit {
                    checkpoint: checkpoint.clone(),
                    artifacts: vec![],
                    activities: vec![reporter.event(ActivityKind::Tool {
                        title: format!("供应商已受理{label}任务"),
                        ok: true,
                        preview: None,
                    })],
                    conclusion: None,
                    advance_reply: false,
                })
                .await?;
            if let Some(recorder) = routed.usage {
                recorder.finish(Usage::default());
            }
            return self.poll_submitted_media(kind, checkpoint, reporter).await;
        }
        ensure!(kind == Generation::Image, "视频模型需要异步任务接口");
        let mut response = routed
            .response
            .error_for_status()
            .context("图片生成服务未接受请求")?;
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.context("图片响应中断")? {
            ensure!(
                body.len().saturating_add(chunk.len()) <= MAX_IMAGE_RESPONSE,
                "图片响应过大"
            );
            body.extend_from_slice(&chunk);
        }
        let (artifact, usage) = tokio::task::spawn_blocking(move || decode_result(&body)).await??;
        if let Some(recorder) = routed.usage {
            recorder.finish(usage);
        }
        self.finish_media(kind, checkpoint, artifact, usage, reporter)
            .await
    }

    async fn poll_submitted_media<F: Fn() + Sync>(
        &self,
        kind: Generation,
        mut checkpoint: Checkpoint,
        reporter: &Reporter<F>,
    ) -> Result<()> {
        let label = kind.label();
        let Some(PendingStep::GenerationTask {
            kind: saved_kind,
            id,
            provider,
            model,
            phase,
            ..
        }) = checkpoint.pending.as_ref()
        else {
            bail!("{label}任务缺少上游 ID");
        };
        ensure!(
            *saved_kind == kind
                && self.gateway.is_async_generation_route(&self.model, kind)
                && self.gateway.routes()[&self.model]
                    .first()
                    .is_some_and(|target| &target.provider == provider && &target.model == model),
            "{label}任务原路由不可用"
        );
        ensure!(
            !matches!(phase, GenerationPhase::Ended),
            "上游{label}任务已结束"
        );
        let id = id.clone();
        loop {
            let status = self
                .gateway
                .poll_generation_task(&self.model, kind, &id)
                .await?;
            let failure = match status {
                GenerationTaskStatus::Pending => None,
                GenerationTaskStatus::Running => {
                    if let Some(PendingStep::GenerationTask {
                        phase: phase @ GenerationPhase::Queued,
                        ..
                    }) = checkpoint.pending.as_mut()
                    {
                        *phase = GenerationPhase::Running;
                        reporter
                            .commit(Commit {
                                checkpoint: checkpoint.clone(),
                                artifacts: vec![],
                                activities: vec![],
                                conclusion: None,
                                advance_reply: false,
                            })
                            .await?;
                    }
                    None
                }
                GenerationTaskStatus::Complete { bytes, usage } => {
                    let artifact = tokio::task::spawn_blocking(move || match kind {
                        Generation::Image => image_artifact(bytes),
                        Generation::Video => video_artifact(bytes),
                    })
                    .await??;
                    return self
                        .finish_media(kind, checkpoint, artifact, usage, reporter)
                        .await;
                }
                GenerationTaskStatus::Failed => Some("失败"),
                GenerationTaskStatus::Cancelled => Some("已取消"),
                GenerationTaskStatus::Unknown => Some("不存在或已过期"),
            };
            if let Some(reason) = failure {
                if let Some(PendingStep::GenerationTask { phase, .. }) = checkpoint.pending.as_mut()
                {
                    *phase = GenerationPhase::Ended;
                }
                reporter
                    .commit(Commit {
                        checkpoint,
                        artifacts: vec![],
                        activities: vec![],
                        conclusion: Some(Err(format!("供应商报告{label}任务{reason}"))),
                        advance_reply: false,
                    })
                    .await?;
                return Ok(());
            }
            tokio::time::sleep(Duration::from_secs(10)).await;
        }
    }

    async fn finish_media<F: Fn() + Sync>(
        &self,
        kind: Generation,
        mut checkpoint: Checkpoint,
        artifact: Artifact,
        usage: Usage,
        reporter: &Reporter<F>,
    ) -> Result<()> {
        checkpoint.add_usage(usage);
        checkpoint.pending = None;
        reporter
            .commit(Commit {
                checkpoint,
                artifacts: vec![artifact],
                activities: vec![reporter.event(ActivityKind::Tool {
                    title: format!("已生成{}", kind.label()),
                    ok: true,
                    preview: Some(ToolPreview::Artifact(0)),
                })],
                conclusion: Some(Ok(format!("{}已生成。", kind.label()))),
                advance_reply: true,
            })
            .await?;
        Ok(())
    }
}

fn decode_result(body: &[u8]) -> Result<(Artifact, Usage)> {
    let response: Value = serde_json::from_slice(body).context("图片服务响应不是有效的 JSON")?;
    let images = response["data"]
        .as_array()
        .filter(|images| images.len() == 1)
        .context("图片服务须恰好返回一张图片")?;
    let encoded = images[0]["b64_json"]
        .as_str()
        .context("图片服务须返回 b64_json 图片")?;
    ensure!(
        encoded.len() <= MAX_GENERATED_IMAGE.div_ceil(3) * 4,
        "生成的图片超过 16 MiB"
    );
    let data = STANDARD.decode(encoded).context("图片 Base64 无效")?;
    Ok((image_artifact(data)?, Usage::from_json(&response["usage"])))
}

fn image_artifact(data: Vec<u8>) -> Result<Artifact> {
    let (mime, extension) = match attachment_image_mime(&data) {
        Some("image/png") => ("image/png", "png"),
        Some("image/jpeg") => ("image/jpeg", "jpg"),
        _ => bail!("图片服务须返回 PNG 或 JPEG"),
    };
    decode_generated_image(&data).context("生成的图片无法解码")?;
    Ok(Artifact {
        name: format!("生成图片.{extension}"),
        content: String::new(),
        comparison: None,
        image: Some(BinaryArtifact {
            mime: mime.into(),
            sha256: format!("{:x}", Sha256::digest(&data)),
            length: data.len(),
            data: Some(data.into()),
        }),
        video: None,
        document: None,
        template: None,
    })
}

fn video_artifact(data: Vec<u8>) -> Result<Artifact> {
    ensure!(
        data.len() <= video::MAX_VIDEO && data.get(4..8) == Some(b"ftyp"),
        "视频服务须返回 32 MiB 以内的 MP4"
    );
    // ponytail: check the complete container framing before handing decoding to the OS player.
    let mut contents = data.as_slice();
    let mut has_metadata = false;
    let mut has_media = false;
    while !contents.is_empty() {
        let header = contents.get(..8).context("生成的 MP4 不完整")?;
        let size = u32::from_be_bytes(header[..4].try_into()?);
        let (length, header_length) = match size {
            0 => (contents.len(), 8),
            1 => (
                usize::try_from(u64::from_be_bytes(
                    contents
                        .get(8..16)
                        .context("生成的 MP4 不完整")?
                        .try_into()?,
                ))?,
                16,
            ),
            size => (size as usize, 8),
        };
        ensure!(
            (header_length..=contents.len()).contains(&length),
            "生成的 MP4 不完整"
        );
        has_metadata |= &header[4..8] == b"moov" && length > header_length;
        has_media |= &header[4..8] == b"mdat" && length > header_length;
        contents = &contents[length..];
    }
    ensure!(has_metadata && has_media, "生成的 MP4 缺少影片数据");
    Ok(Artifact {
        name: "生成视频.mp4".into(),
        content: "MP4".into(),
        comparison: None,
        image: None,
        video: Some(BinaryArtifact {
            mime: video::MIME.into(),
            sha256: format!("{:x}", Sha256::digest(&data)),
            length: data.len(),
            data: Some(data.into()),
        }),
        document: None,
        template: None,
    })
}
