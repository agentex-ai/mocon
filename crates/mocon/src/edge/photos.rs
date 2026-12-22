use super::*;
use crate::store::{CaptureKind, PhotoRequest};
use std::sync::atomic::{AtomicBool, Ordering};

const MAX_RECORDING: usize = 44 + 15 * 16_000 * 2;
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct RequestCapture {
    target_device_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Photo {
    jpeg_base64: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recording {
    wav_base64: String,
}

struct CancelTranscription(Arc<AtomicBool>);

impl Drop for CancelTranscription {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

pub(super) fn routes() -> Router<Client> {
    Router::new()
        .route("/v1/capture/requests", get(list))
        .route(
            "/v1/camera/requests",
            get(list).layer(Extension(CaptureKind::Photo)),
        )
        .route(
            "/v1/runs/{id}/camera",
            post(request)
                .layer::<_, std::convert::Infallible>(Extension(CaptureKind::Photo))
                .layer(DefaultBodyLimit::max(1024)),
        )
        .route(
            "/v1/runs/{id}/microphone",
            post(request)
                .layer::<_, std::convert::Infallible>(Extension(CaptureKind::Recording))
                .layer(DefaultBodyLimit::max(1024)),
        )
        .route(
            "/v1/runs/{id}/camera/{request}/photo",
            post(deliver).layer(DefaultBodyLimit::max(run::MAX_IMAGE.div_ceil(3) * 4 + 128)),
        )
        .route(
            "/v1/runs/{id}/camera/{request}/cancel",
            post(cancel).layer(Extension(CaptureKind::Photo)),
        )
        .route(
            "/v1/runs/{id}/microphone/{request}/cancel",
            post(cancel).layer(Extension(CaptureKind::Recording)),
        )
        .route(
            "/v1/runs/{id}/microphone/{request}/recording",
            post(deliver_recording)
                .layer::<_, std::convert::Infallible>(DefaultBodyLimit::max(
                    MAX_RECORDING.div_ceil(3) * 4 + 128,
                ))
                .layer(Extension(Arc::new(Semaphore::new(1)))),
        )
}

async fn list(
    State(client): State<Client>,
    Extension(device): Extension<devices::Session>,
    kind: Option<Extension<CaptureKind>>,
) -> Reply {
    dispatch(client, move |host| {
        device.require_current()?;
        ok(json!({"requests": host.history.capture_requests(&device.id, kind.map(|Extension(kind)| kind))?}))
    })
    .await
}

async fn request(
    State(client): State<Client>,
    Path(id): Path<String>,
    Extension(kind): Extension<CaptureKind>,
    headers: HeaderMap,
    Json(request): Json<RequestCapture>,
) -> Reply {
    let key = action_key(&headers)?;
    let operation = if kind == CaptureKind::Photo {
        "camera-request"
    } else {
        "microphone-request"
    };
    let digest = fingerprint(&(operation, &id, &request))?;
    dispatch(client, move |host| {
        host.request_capture(&id, &request.target_device_id, kind, &key, &digest)
    })
    .await
}

async fn cancel(
    State(client): State<Client>,
    Path((run_id, id)): Path<(String, String)>,
    Extension(kind): Extension<CaptureKind>,
    device: Option<Extension<devices::Session>>,
    headers: HeaderMap,
) -> Reply {
    let key = action_key(&headers)?;
    let owner = device.as_ref().map(|session| session.id.as_str());
    let operation = if kind == CaptureKind::Photo {
        "camera-cancel"
    } else {
        "microphone-cancel"
    };
    let digest = fingerprint(&(operation, &run_id, &id, owner))?;
    dispatch(client, move |host| {
        devices::require_current(device.clone())?;
        host.finish_capture(
            &run_id,
            &id,
            device.as_ref().map(|session| session.id.as_str()),
            kind,
            None,
            &key,
            &digest,
        )
    })
    .await
}

async fn deliver(
    State(client): State<Client>,
    Path((run_id, id)): Path<(String, String)>,
    Extension(device): Extension<devices::Session>,
    headers: HeaderMap,
    Json(photo): Json<Photo>,
) -> Reply {
    let key = action_key(&headers)?;
    let bytes = STANDARD
        .decode(photo.jpeg_base64)
        .map_err(|_| ApiError::bad("照片的 Base64 编码无效"))?;
    if bytes.len() > run::MAX_IMAGE {
        return Err(ApiError::bad("照片超过 1 MiB"));
    }
    let digest = fingerprint(&(
        "camera-photo",
        &run_id,
        &id,
        &device.id,
        format!("{:x}", Sha256::digest(&bytes)),
    ))?;
    if let Some(saved) = dispatch(client.clone(), {
        let (run_id, id, device, key) = (run_id.clone(), id.clone(), device.clone(), key.clone());
        move |host| {
            device.require_current()?;
            if let Some(saved) = host.replay(&key, &digest)? {
                return Ok(Some(saved));
            }
            host.find_capture(&run_id, &id, Some(&device.id), CaptureKind::Photo)?;
            Ok(None)
        }
    })
    .await?
    {
        return ok(saved);
    }
    let bytes = tokio::task::spawn_blocking(move || {
        ensure!(
            image::guess_format(&bytes)? == image::ImageFormat::Jpeg,
            "照片须使用 JPEG"
        );
        run::decode_image(&bytes)?;
        Ok::<_, anyhow::Error>(bytes)
    })
    .await
    .context("无法处理手机照片")?
    .map_err(ApiError::input)?;
    dispatch(client, move |host| {
        device.require_current()?;
        host.finish_capture(
            &run_id,
            &id,
            Some(&device.id),
            CaptureKind::Photo,
            Some(&bytes),
            &key,
            &digest,
        )
    })
    .await
}

fn validate_wave(bytes: &[u8]) -> Result<()> {
    ensure!(
        (46..=MAX_RECORDING).contains(&bytes.len()) && bytes.len() % 2 == 0,
        "须发送最长 15 秒的录音"
    );
    let word = |start| u16::from_le_bytes(bytes[start..start + 2].try_into().unwrap());
    let quad = |start| u32::from_le_bytes(bytes[start..start + 4].try_into().unwrap());
    ensure!(
        &bytes[..4] == b"RIFF"
            && quad(4) as usize == bytes.len() - 8
            && &bytes[8..16] == b"WAVEfmt "
            && quad(16) == 16
            && word(20) == 1
            && word(22) == 1
            && quad(24) == 16_000
            && quad(28) == 32_000
            && word(32) == 2
            && word(34) == 16
            && &bytes[36..40] == b"data"
            && quad(40) as usize == bytes.len() - 44,
        "录音须为 16 kHz 单声道 16-bit PCM WAV"
    );
    Ok(())
}

async fn deliver_recording(
    State(client): State<Client>,
    Path((run_id, id)): Path<(String, String)>,
    Extension(device): Extension<devices::Session>,
    Extension(slot): Extension<Arc<Semaphore>>,
    headers: HeaderMap,
    Json(recording): Json<Recording>,
) -> Reply {
    let key = action_key(&headers)?;
    let bytes = STANDARD
        .decode(recording.wav_base64)
        .map_err(|_| ApiError::bad("录音的 Base64 编码无效"))?;
    validate_wave(&bytes).map_err(ApiError::input)?;
    let audio_digest: [u8; 32] = Sha256::digest(&bytes).into();
    let digest = fingerprint(&(
        "microphone-recording",
        &run_id,
        &id,
        &device.id,
        audio_digest,
    ))?;
    let (saved, transcriber) = dispatch(client.clone(), {
        let (run_id, id, device, key) = (run_id.clone(), id.clone(), device.clone(), key.clone());
        move |host| {
            device.require_current()?;
            if let Some(saved) = host.replay(&key, &digest)? {
                return Ok((Some(saved), None));
            }
            host.find_capture(&run_id, &id, Some(&device.id), CaptureKind::Recording)?;
            Ok((None, host.transcriber.clone()))
        }
    })
    .await?;
    if let Some(saved) = saved {
        return ok(saved);
    }
    let transcriber = transcriber
        .context("家庭节点未配置本机音频转录")
        .map_err(ApiError::input)?;
    let permit = slot.try_acquire_owned().map_err(|_| {
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "正在处理另一段录音，请重试",
        )
    })?;
    let cancel = CancelTranscription(Arc::new(AtomicBool::new(false)));
    let flag = cancel.0.clone();
    let work = tokio::task::spawn_blocking(move || {
        use std::io::Write;
        let _permit = permit;
        let mut file = tempfile::Builder::new().suffix(".wav").tempfile()?;
        file.write_all(&bytes)?;
        let transcript = transcriber.transcribe(file.path(), &flag)?;
        ensure!(
            transcript.len() <= run::MAX_PHONE_TRANSCRIPT && !transcript.contains('\0'),
            "录音转录过长或包含无效内容"
        );
        Ok::<_, anyhow::Error>(transcript)
    });
    let transcript = tokio::time::timeout(Duration::from_secs(80), work)
        .await
        .map_err(|_| ApiError::new(StatusCode::SERVICE_UNAVAILABLE, "本机录音转录超时，请重试"))?
        .context("无法读取本机转录结果")?
        .map_err(|error| ApiError::bad(format!("录音转录失败：{error:#}")))?;
    dispatch(client, move |host| {
        device.require_current()?;
        host.finish_capture(
            &run_id,
            &id,
            Some(&device.id),
            CaptureKind::Recording,
            Some(transcript.as_bytes()),
            &key,
            &digest,
        )
    })
    .await
}

impl Host {
    pub(super) fn require_no_capture(&self, id: &str) -> ApiResult<()> {
        if self.history.photo_request(id)?.is_some() {
            return Err(ApiError::conflict("正在等待手机采集，请先完成或取消请求"));
        }
        Ok(())
    }

    pub(super) fn request_capture(
        &mut self,
        id: &str,
        target: &str,
        kind: CaptureKind,
        key: &str,
        digest: &[u8],
    ) -> Reply {
        if let Some(saved) = self.replay(key, digest)? {
            return ok(saved);
        }
        self.poll();
        self.require_no_capture(id)?;
        if !self
            .history
            .edge_devices()?
            .iter()
            .any(|device| device.id == target)
        {
            return Err(ApiError::missing());
        }
        let mut stored = self.run(id)?;
        if kind == CaptureKind::Recording && self.transcriber.is_none() {
            return Err(ApiError::bad("家庭节点需要配置本机音频转录"));
        }
        if kind == CaptureKind::Photo && !self.gateway()?.can_chat_vision(&stored.record.turn.model)
        {
            return Err(ApiError::bad("此任务需要支持图片的对话模型"));
        }
        if stored.record.turn.attachments.len() >= run::MAX_ATTACHMENTS
            || self
                .pending_save
                .as_ref()
                .is_some_and(|record| record.id == stored.record.id)
        {
            return Err(ApiError::conflict("附件数量已达上限或记录正在等待保存"));
        }
        stored
            .record
            .turn
            .pause_for_capture()
            .map_err(ApiError::input)?;
        let purpose = stored
            .record
            .turn
            .prompt
            .chars()
            .filter(|ch| !ch.is_control())
            .take(160)
            .collect::<String>();
        self.history
            .begin_photo_request(&stored, target, &purpose, kind, key, digest)?;
        self.forget_worker_run(id);
        if self
            .job
            .as_ref()
            .is_some_and(|job| job.record.id == stored.record.id)
            && let Some(job) = self.job.take()
        {
            job.abort();
        }
        self.updates.send_replace(());
        ok(self.snapshot(&self.run(id)?, true))
    }

    fn find_capture(
        &self,
        run: &str,
        id: &str,
        target: Option<&str>,
        kind: CaptureKind,
    ) -> ApiResult<PhotoRequest> {
        self.history
            .photo_request(run)?
            .filter(|request| {
                request.id == id
                    && request.kind == kind
                    && target.is_none_or(|target| request.target == target)
            })
            .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "采集请求已失效或不属于此设备"))
    }

    pub(super) fn finish_capture(
        &mut self,
        id: &str,
        photo: &str,
        target: Option<&str>,
        kind: CaptureKind,
        bytes: Option<&[u8]>,
        key: &str,
        digest: &[u8],
    ) -> Reply {
        if let Some(saved) = self.replay(key, digest)? {
            return ok(saved);
        }
        let request = self.find_capture(id, photo, target, kind)?;
        let mut stored = self.run(id)?;
        let id_prefix = &request.id[..8];
        let turn = &mut stored.record.turn;
        match (kind, bytes) {
            (CaptureKind::Photo, Some(_)) => turn
                .add_phone_photo(format!("phone-photo-{id_prefix}.jpg"))
                .map_err(ApiError::input)?,
            (CaptureKind::Recording, Some(bytes)) => {
                let transcript = std::str::from_utf8(bytes).context("录音转录不是 UTF-8")?;
                turn.add_phone_recording(format!("phone-recording-{id_prefix}.srt"), transcript)
                    .map_err(ApiError::input)?;
            }
            (_, None) => turn.cancel_phone_capture(kind),
        }
        if !self
            .history
            .finish_photo_request(&request, &stored.record, bytes, key, digest)?
        {
            return Err(ApiError::missing());
        }
        self.updates.send_replace(());
        ok(self.snapshot(&self.run(id)?, true))
    }
}

#[cfg(test)]
#[test]
fn phone_recording_is_targeted_and_attaches_the_transcript_once() -> Result<()> {
    let root = tempfile::tempdir()?;
    fs::write(
        root.path().join("models.toml"),
        "[providers.local]\nbase_url='http://127.0.0.1:1/v1'\n[routes]\nlocal=[{provider='local',model='fixture',tools=true}]\n",
    )?;
    let mut host = Host::open(root.path().to_owned())?;
    let executable = std::env::current_exe()?;
    let manifest = format!(
        "version = 1\nffmpeg = {0:?}\nwhisper_cli = {0:?}\nmodel = {0:?}\n",
        executable.to_string_lossy(),
    );
    host.transcriber = Some(media_transcription::Transcriber::configure(
        root.path(),
        &manifest,
    )?);
    let api = |error: ApiError| anyhow::anyhow!(error.message);
    let (code, _) = host.new_device_invite().map_err(api)?;
    let device = host
        .history
        .edge_pair(&Sha256::digest(code.as_bytes()), "Phone", &[7; 32])?
        .unwrap();
    let input = run::Run {
        gateway: host.gateway().map_err(api)?.clone(),
        model: "local".into(),
        prompt: "请使用手机录音里的补充说明".into(),
        context: Default::default(),
        workflow: None,
        attachments: Vec::new(),
        history_path: Some(host.path.clone()),
    };
    let checkpoint = input.checkpoint(false)?;
    let id = host
        .history
        .begin_edge(
            None,
            input.pending_turn(None, &checkpoint),
            &[],
            "recording-input",
            &[3; 32],
        )?
        .id;
    drop(
        host.request_capture(
            &id,
            &device.id,
            CaptureKind::Recording,
            "recording-request",
            &[4; 32],
        )
        .map_err(api)?,
    );
    assert!(
        host.history
            .capture_requests(&device.id, Some(CaptureKind::Photo))?
            .is_empty()
    );
    let request = host
        .history
        .capture_requests(&device.id, None)?
        .pop()
        .unwrap();
    assert!(
        host.find_capture(&id, &request.id, Some("other"), CaptureKind::Recording)
            .is_err()
    );
    assert!(
        host.find_capture(&id, &request.id, Some(&device.id), CaptureKind::Photo)
            .is_err()
    );
    assert!(host.require_no_capture(&id).is_err());
    for _ in 0..2 {
        drop(
            host.finish_capture(
                &id,
                &request.id,
                Some(&device.id),
                CaptureKind::Recording,
                Some("现场补充说明".as_bytes()),
                "recording-delivery",
                &[5; 32],
            )
            .map_err(api)?,
        );
    }
    host.require_no_capture(&id).map_err(api)?;
    let saved = host.run(&id).map_err(api)?;
    assert!(matches!(saved.record.turn.status, run::RunStatus::Stopped));
    assert_eq!(saved.record.turn.attachments.len(), 1);
    assert_eq!(
        host.history.attachment_text(saved.record.id, 0)?.as_deref(),
        Some("现场补充说明")
    );
    Ok(())
}
