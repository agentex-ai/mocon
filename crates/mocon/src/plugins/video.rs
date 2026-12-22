use crate::run::Attachment;
use anyhow::{Context, Result, bail, ensure};
use image::{RgbaImage, imageops::FilterType};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::Duration,
};
use tokio::{io::AsyncWriteExt, sync::mpsc};

pub(crate) const TOOL: &str = "compose_video";
pub(crate) const MIME: &str = "video/mp4";
pub(crate) const MAX_WAV: usize = 8 * 1024 * 1024;
pub(crate) const MAX_VIDEO: usize = 32 * 1024 * 1024;
const MAX_DURATION: u32 = 45_000;
const MAX_LAYERS: usize = 12;

pub(crate) fn slideshow_instruction(text: &str) -> Option<(bool, &str)> {
    let text = text.trim();
    let text = text.strip_prefix('请').unwrap_or(text).trim_start();
    let text = text.strip_prefix("把本轮图片做成")?;
    text.strip_prefix("横屏视频")
        .map(|rest| (false, rest))
        .or_else(|| text.strip_prefix("竖屏视频").map(|rest| (true, rest)))
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Renderer {
    ffmpeg: PathBuf,
    subtitle_ffmpeg: Option<PathBuf>,
    fallback_ffmpeg: Option<PathBuf>,
}

impl Renderer {
    pub(super) fn ffmpeg(&self) -> &Path {
        &self.ffmpeg
    }

    pub(super) fn subtitle_ffmpeg(&self) -> &Path {
        self.subtitle_ffmpeg.as_deref().unwrap_or(&self.ffmpeg)
    }

    pub(super) fn with_ffmpeg<T>(
        &self,
        primary: &Path,
        mut process: impl FnMut(&Path) -> Result<T>,
    ) -> Result<T> {
        match process(primary) {
            Err(error) if error.is::<media_transcription::MissingFfmpegComponent>() => {
                let Some(fallback) = self
                    .fallback_ffmpeg
                    .as_deref()
                    .filter(|path| *path != primary)
                else {
                    return Err(error);
                };
                process(fallback).map_err(|fallback_error| {
                    anyhow::anyhow!("首选 FFmpeg：{error:#}\n备用 FFmpeg：{fallback_error:#}")
                })
            }
            result => result,
        }
    }

    pub(super) fn resolve(mut self, plugin: &Path) -> Result<Self> {
        ensure!(
            !self.ffmpeg.as_os_str().is_empty(),
            "请为视频插件配置 FFmpeg 程序"
        );
        ensure!(
            self.subtitle_ffmpeg
                .as_deref()
                .is_none_or(|path| !path.as_os_str().is_empty()),
            "subtitle_ffmpeg 需要有效的程序路径"
        );
        ensure!(
            self.fallback_ffmpeg
                .as_deref()
                .is_none_or(|path| !path.as_os_str().is_empty()),
            "fallback_ffmpeg 需要有效的程序路径"
        );
        if !self.ffmpeg.is_absolute()
            && self
                .ffmpeg
                .parent()
                .is_some_and(|p| !p.as_os_str().is_empty())
        {
            self.ffmpeg = plugin
                .join(self.ffmpeg)
                .canonicalize()
                .context("找不到插件的 FFmpeg 程序")?;
        }
        Ok(self)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Timeline {
    pub name: String,
    pub duration_ms: u32,
    #[serde(default = "default_width")]
    pub width: u32,
    #[serde(default = "default_height")]
    pub height: u32,
    #[serde(default = "default_fps")]
    fps: u32,
    layers: Vec<Layer>,
    audio: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Layer {
    attachment: usize,
    #[serde(default)]
    start_ms: u32,
    end_ms: Option<u32>,
    from: Option<Rect>,
    to: Option<Rect>,
    #[serde(default = "opaque")]
    opacity: f32,
    opacity_to: Option<f32>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Rect {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

fn default_width() -> u32 {
    1280
}
fn default_height() -> u32 {
    720
}
fn default_fps() -> u32 {
    24
}
fn opaque() -> f32 {
    1.0
}

pub(crate) fn properties() -> Value {
    let rect = json!({"type":"object","additionalProperties":false,"required":["x","y","width","height"],"properties":{
        "x":{"type":"integer"},"y":{"type":"integer"},"width":{"type":"integer","minimum":1},"height":{"type":"integer","minimum":1}
    }});
    json!({
        "name":{"type":"string","description":"以 .mp4 结尾的文件名。"},
        "duration_ms":{"type":"integer","minimum":1000,"maximum":MAX_DURATION},
        "width":{"type":"integer","minimum":160,"maximum":1920,"multipleOf":2,"default":1280},
        "height":{"type":"integer","minimum":160,"maximum":1920,"multipleOf":2,"default":720},
        "fps":{"type":"integer","enum":[12,24,30],"default":24},
        "audio":{"type":"integer","minimum":1,"description":"可选的本轮 WAV 音轨附件编号，从 1 开始。"},
        "layers":{"type":"array","minItems":1,"maxItems":MAX_LAYERS,"description":"图片从背景到前景排列。时间用毫秒，矩形用输出像素。图片等比适配矩形。","items":{
            "type":"object","additionalProperties":false,"required":["attachment"],"properties":{
                "attachment":{"type":"integer","minimum":1,"description":"本轮 PNG/JPEG 附件编号，从 1 开始。"},
                "start_ms":{"type":"integer","minimum":0},"end_ms":{"type":"integer","minimum":1},
                "from":rect,"to":rect,
                "opacity":{"type":"number","minimum":0,"maximum":1},"opacity_to":{"type":"number","minimum":0,"maximum":1}
            }
        }}
    })
}

impl Timeline {
    pub(crate) fn parse(args: Value, attachments: &[Attachment]) -> Result<Self> {
        let timeline: Self = serde_json::from_value(args).context("视频时间线参数无效")?;
        timeline.validate(attachments)
    }

    fn slideshow(instruction: &str, files: &[Attachment]) -> Result<Self> {
        const EXAMPLE: &str = "请按示例输入“把本轮图片做成横屏视频「巡检记录.mp4」，每张显示 2 秒”";
        let (portrait, text) = slideshow_instruction(instruction).context(EXAMPLE)?;
        let (name, timing) = text
            .trim_start()
            .strip_prefix('「')
            .and_then(|text| text.split_once('」'))
            .context(EXAMPLE)?;
        let seconds = timing
            .trim_start()
            .strip_prefix(['，', ','])
            .and_then(|text| text.trim().trim_end_matches('。').strip_prefix("每张显示"))
            .and_then(|text| text.strip_suffix('秒'))
            .and_then(|text| text.trim().parse::<u32>().ok())
            .filter(|seconds| (1..=MAX_DURATION / 1000).contains(seconds))
            .context("请用「每张显示 2 秒」指定每张图片的时长，允许 1–45 的整数秒")?;
        ensure!(
            files.len() <= crate::run::MAX_ATTACHMENTS,
            "本轮附件数量超出上限"
        );
        let length = seconds * 1000;
        let mut layers = Vec::new();
        let mut audio = None;
        for (index, file) in files.iter().enumerate() {
            if file.image().is_some() {
                let start_ms = layers.len() as u32 * length;
                layers.push(Layer {
                    attachment: index + 1,
                    start_ms,
                    end_ms: Some(start_ms + length),
                    from: None,
                    to: None,
                    opacity: 1.0,
                    opacity_to: None,
                });
            } else if file.wav().is_some() {
                ensure!(audio.is_none(), "请只保留一条 WAV 音轨");
                audio = Some(index + 1);
            } else {
                bail!("合成仅接收 PNG、JPEG 图片和一条可选的 PCM WAV 音轨");
            }
        }
        ensure!(!layers.is_empty(), "请附加至少一张 PNG 或 JPEG 图片");
        let (width, height) = if portrait { (720, 1280) } else { (1280, 720) };
        Self {
            name: name.into(),
            duration_ms: length * layers.len() as u32,
            width,
            height,
            fps: default_fps(),
            layers,
            audio,
        }
        .validate(files)
    }

    fn validate(self, attachments: &[Attachment]) -> Result<Self> {
        let timeline = self;
        let name = timeline.name.as_str();
        ensure!(
            name == name.trim()
                && (5..=128).contains(&name.chars().count())
                && name.ends_with(".mp4")
                && !name
                    .chars()
                    .any(|ch| ch.is_control() || r#"<>:"/\|?*"#.contains(ch)),
            "视频文件需要有效的 .mp4 文件名"
        );
        ensure!(
            (1000..=MAX_DURATION).contains(&timeline.duration_ms)
                && [timeline.width, timeline.height]
                    .into_iter()
                    .all(|side| (160..=1920).contains(&side) && side % 2 == 0)
                && timeline.width * timeline.height <= 1920 * 1080
                && [12, 24, 30].contains(&timeline.fps),
            "视频时长、分辨率或帧率超出本机合成范围"
        );
        ensure!(
            (1..=MAX_LAYERS).contains(&timeline.layers.len()),
            "视频至少需要一层图片"
        );
        for layer in &timeline.layers {
            let end = layer.end_ms.unwrap_or(timeline.duration_ms);
            ensure!(
                layer.start_ms < end && end <= timeline.duration_ms,
                "图片图层时间超出视频范围"
            );
            let end_alpha = layer.opacity_to.unwrap_or(layer.opacity);
            ensure!(
                [layer.opacity, end_alpha]
                    .into_iter()
                    .all(|n| (0.0..=1.0).contains(&n)),
                "图层透明度须为 0–1"
            );
            for rect in [layer.from, layer.to].into_iter().flatten() {
                ensure!(
                    rect.x.unsigned_abs() <= 3840
                        && rect.y.unsigned_abs() <= 3840
                        && (1..=1920).contains(&rect.width)
                        && (1..=1920).contains(&rect.height)
                        && rect.width * rect.height <= 1920 * 1080,
                    "图层位置或尺寸超出合成范围"
                );
            }
            attachment(attachments, layer.attachment)?
                .image()
                .context("图层须使用本轮 PNG/JPEG 附件")?;
        }
        if let Some(audio) = timeline.audio {
            attachment(attachments, audio)?
                .wav()
                .context("音轨须使用本轮 WAV 附件")?;
        }
        Ok(timeline)
    }
}

fn attachment(attachments: &[Attachment], number: usize) -> Result<&Attachment> {
    number
        .checked_sub(1)
        .and_then(|index| attachments.get(index))
        .context("找不到指定的本轮素材")
}

pub(crate) fn is_wav(name: &Path) -> bool {
    name.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("wav"))
}

pub(crate) fn wav(mut input: impl Read + Seek, size: usize) -> Result<bool> {
    if !(44..=MAX_WAV).contains(&size) {
        return Ok(false);
    }
    let mut header = [0; 12];
    input.read_exact(&mut header)?;
    if &header[..4] != b"RIFF" || &header[8..] != b"WAVE" {
        return Ok(false);
    }
    let end = u64::from(u32::from_le_bytes(header[4..8].try_into()?)) + 8;
    if end != size as u64 {
        return Ok(false);
    }
    let mut block = 0;
    let mut data = 0;
    let mut position = 12;
    for _ in 0..256 {
        if position == end {
            return Ok(block > 0 && data > 0 && data % block == 0);
        }
        if position + 8 > end {
            return Ok(false);
        }
        let mut chunk = [0; 8];
        input.read_exact(&mut chunk)?;
        let length = u64::from(u32::from_le_bytes(chunk[4..].try_into()?));
        position += 8 + length + length % 2;
        if position > end {
            return Ok(false);
        }
        match &chunk[..4] {
            b"fmt " if block == 0 && length >= 16 => {
                let mut fmt = [0; 16];
                input.read_exact(&mut fmt)?;
                let channels = u16::from_le_bytes(fmt[2..4].try_into()?);
                let rate = u32::from_le_bytes(fmt[4..8].try_into()?);
                let byte_rate = u32::from_le_bytes(fmt[8..12].try_into()?);
                let align = u16::from_le_bytes(fmt[12..14].try_into()?);
                let bits = u16::from_le_bytes(fmt[14..16].try_into()?);
                if &fmt[..2] != b"\x01\x00"
                    || !(1..=2).contains(&channels)
                    || !(8000..=96_000).contains(&rate)
                    || ![16, 24].contains(&bits)
                    || align != channels * (bits / 8)
                    || byte_rate != rate * u32::from(align)
                {
                    return Ok(false);
                }
                block = u64::from(align);
            }
            b"data" if data == 0 && block > 0 => data = length,
            b"fmt " | b"data" => return Ok(false),
            _ => {}
        }
        input.seek(SeekFrom::Start(position))?;
    }
    Ok(false)
}

impl Renderer {
    pub(super) fn generate_slideshow(
        &self,
        instruction: &str,
        files: &[Attachment],
        kind: &super::native_file::Kind,
    ) -> Result<crate::run::Turn> {
        let started = std::time::Instant::now();
        let timeline = Timeline::slideshow(instruction, files)?;
        let content = format!(
            "MP4 · {} × {} · {} 张图片 · {} 秒{}",
            timeline.width,
            timeline.height,
            timeline.layers.len(),
            timeline.duration_ms / 1000,
            if timeline.audio.is_some() {
                " · AAC 音轨"
            } else {
                ""
            }
        );
        let name = timeline.name.clone();
        let bytes = tokio::runtime::Handle::try_current()?.block_on(self.render(
            timeline,
            files.to_vec(),
            Duration::from_secs(120),
            true,
        ))?;
        Ok(super::native_file::complete(
            instruction,
            kind.label(),
            Some(kind.workflow_id()),
            super::local_video::media_artifact(name, content, MIME, bytes, true),
            "已按附件中的图片顺序合成并核对 MP4。".into(),
            started,
        ))
    }

    pub(crate) async fn render(
        &self,
        timeline: Timeline,
        attachments: Vec<Attachment>,
        budget: Duration,
        verify_duration: bool,
    ) -> Result<Vec<u8>> {
        tokio::time::timeout(budget, self.encode(timeline, attachments, verify_duration))
            .await
            .context("视频合成超时")?
    }

    async fn encode(
        &self,
        timeline: Timeline,
        attachments: Vec<Attachment>,
        verify_duration: bool,
    ) -> Result<Vec<u8>> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("clip.mp4");
        let diagnostics = dir.path().join("ffmpeg.log");
        let mut encoder = tokio::process::Command::new(&self.ffmpeg);
        encoder
            .args([
                "-nostdin",
                "-hide_banner",
                "-loglevel",
                "error",
                "-f",
                "rawvideo",
                "-pixel_format",
                "rgb24",
                "-video_size",
            ])
            .arg(format!("{}x{}", timeline.width, timeline.height))
            .arg("-framerate")
            .arg(timeline.fps.to_string())
            .args(["-i", "pipe:0"]);
        if let Some(track) = timeline.audio {
            let audio = dir.path().join("audio.wav");
            tokio::fs::write(
                &audio,
                attachment(&attachments, track)?
                    .wav()
                    .context("找不到音轨附件")?,
            )
            .await?;
            encoder
                .args(["-protocol_whitelist", "file", "-f", "wav", "-i"])
                .arg(audio)
                .args([
                    "-map", "0:v:0", "-map", "1:a:0", "-c:a", "aac", "-af", "apad",
                ]);
        }
        encoder
            .arg("-t")
            .arg(format!(
                "{}.{:03}",
                timeline.duration_ms / 1000,
                timeline.duration_ms % 1000
            ))
            .args([
                "-c:v",
                "libx264",
                "-preset",
                "fast",
                "-crf",
                "23",
                "-threads",
                "2",
                "-pix_fmt",
                "yuv420p",
                "-movflags",
                "+faststart",
                "-fs",
            ])
            .arg(MAX_VIDEO.to_string())
            .arg(&file)
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::from(File::create(&diagnostics)?))
            .kill_on_drop(true);
        for key in ["PATH", "SystemRoot", "WINDIR"] {
            if let Some(value) = std::env::var_os(key) {
                encoder.env(key, value);
            }
        }
        #[cfg(windows)]
        encoder.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        let mut child = encoder
            .spawn()
            .context("无法启动 FFmpeg，请检查视频插件配置")?;
        let mut input = child.stdin.take().context("无法传入视频画面")?;
        let duration_ms = u64::from(timeline.duration_ms);
        let (send, mut frames) = mpsc::channel(2);
        let producer = tokio::task::spawn_blocking(move || compose(timeline, attachments, send));
        let written = async {
            while let Some(frame) = frames.recv().await {
                input.write_all(&frame).await?;
            }
            input.shutdown().await
        }
        .await;
        drop(input);
        drop(frames);
        let status = child.wait().await?;
        let sent = producer.await??;
        if !status.success() {
            let mut message = Vec::new();
            File::open(diagnostics)?
                .take(2048)
                .read_to_end(&mut message)?;
            anyhow::bail!(
                "FFmpeg 视频编码失败：{}",
                String::from_utf8_lossy(&message).trim()
            );
        }
        written.context("视频编码提前结束")?;
        ensure!(sent, "视频帧未完整写入");
        ensure!(
            tokio::fs::metadata(&file).await?.len() < MAX_VIDEO as u64,
            "视频超出 32 MiB 合成预算"
        );
        let bytes = tokio::fs::read(&file).await?;
        ensure!(bytes.get(4..8) == Some(b"ftyp"), "FFmpeg 未生成有效的 MP4");
        if verify_duration {
            let ffmpeg = self.ffmpeg.clone();
            tokio::task::spawn_blocking(move || {
                let cancel = std::sync::atomic::AtomicBool::new(false);
                media_transcription::clip_duration(
                    ffmpeg.as_os_str(),
                    &file,
                    dir.path(),
                    duration_ms,
                    &cancel,
                )
            })
            .await??;
        }
        Ok(bytes)
    }
}

struct Visual {
    source: Arc<RgbaImage>,
    scaled: Option<RgbaImage>,
    boxed: Layer,
}

#[test]
fn slideshow_preserves_attachment_order_and_validates_the_request() -> Result<()> {
    let mut png = std::io::Cursor::new(Vec::new());
    RgbaImage::new(2, 2).write_to(&mut png, image::ImageFormat::Png)?;
    let bytes = png.into_inner();
    let mut files = vec![
        Attachment::from_bytes("02.png".into(), bytes.clone())?,
        Attachment::from_bytes("01.png".into(), bytes)?,
    ];
    let text = "请把本轮图片做成竖屏视频「巡检.mp4」，每张显示 2 秒。";
    let timeline = Timeline::slideshow(text, &files)?;
    assert_eq!(timeline.name, "巡检.mp4");
    assert_eq!(
        (timeline.width, timeline.height, timeline.duration_ms),
        (720, 1280, 4000)
    );
    assert_eq!(
        timeline
            .layers
            .iter()
            .map(|layer| (layer.attachment, layer.start_ms, layer.end_ms))
            .collect::<Vec<_>>(),
        [(1, 0, Some(2000)), (2, 2000, Some(4000))],
    );
    assert!(Timeline::slideshow(&text.replace("2 秒", "23 秒"), &files).is_err());
    assert!(Timeline::slideshow(&text.replace("。", "并加转场"), &files).is_err());
    assert!(Timeline::slideshow(text, &[]).is_err());
    files.push(Attachment::from_bytes(
        "other.txt".into(),
        b"notes".to_vec(),
    )?);
    assert!(Timeline::slideshow(text, &files).is_err());
    Ok(())
}

fn compose(
    timeline: Timeline,
    attachments: Vec<Attachment>,
    output: mpsc::Sender<Vec<u8>>,
) -> Result<bool> {
    let mut pictures = BTreeMap::new();
    let mut layers = Vec::new();
    for layer in timeline.layers {
        let picture = match pictures.entry(layer.attachment) {
            std::collections::btree_map::Entry::Occupied(picture) => Arc::clone(picture.get()),
            std::collections::btree_map::Entry::Vacant(slot) => {
                let bytes = attachment(&attachments, layer.attachment)?
                    .image()
                    .context("找不到图片附件")?;
                Arc::clone(slot.insert(Arc::new(crate::run::decode_image(bytes)?.into_rgba8())))
            }
        };
        layers.push(Visual {
            source: picture,
            scaled: None,
            boxed: layer,
        });
    }
    let canvas = Rect {
        x: 0,
        y: 0,
        width: timeline.width,
        height: timeline.height,
    };
    let frame_count = (timeline.duration_ms * timeline.fps).div_ceil(1000);
    for number in 0..frame_count {
        if output.is_closed() {
            return Ok(false);
        }
        let mut frame = vec![0; (canvas.width * canvas.height * 3) as usize];
        let time = number as f32 * 1000.0 / timeline.fps as f32;
        for visual in &mut layers {
            let layer = &visual.boxed;
            let end = layer.end_ms.unwrap_or(timeline.duration_ms) as f32;
            if time < layer.start_ms as f32 || time >= end {
                continue;
            }
            let progress = (time - layer.start_ms as f32) / (end - layer.start_ms as f32);
            let start = layer.from.unwrap_or(canvas);
            let end = layer.to.unwrap_or(start);
            let mix = |a: i32, b: i32| (a as f32 + (b - a) as f32 * progress).round() as i32;
            let width = mix(start.width as i32, end.width as i32) as u32;
            let height = mix(start.height as i32, end.height as i32) as u32;
            let (sw, sh) = visual.source.dimensions();
            let ratio = (width as f64 / sw as f64).min(height as f64 / sh as f64);
            let size = (
                (sw as f64 * ratio).round() as u32,
                (sh as f64 * ratio).round() as u32,
            );
            let size = (size.0.max(1), size.1.max(1));
            let x = mix(start.x, end.x) + ((width - size.0) / 2) as i32;
            let y = mix(start.y, end.y) + ((height - size.1) / 2) as i32;
            let end_alpha = layer.opacity_to.unwrap_or(layer.opacity);
            let alpha =
                ((layer.opacity + (end_alpha - layer.opacity) * progress) * 255.0).round() as u32;
            if alpha == 0
                || x >= canvas.width as i32
                || y >= canvas.height as i32
                || x + size.0 as i32 <= 0
                || y + size.1 as i32 <= 0
            {
                continue;
            }
            let scaled = if size == (sw, sh) {
                visual.source.as_ref()
            } else {
                // ponytail: cache each fitted image until its pixel dimensions change.
                if visual
                    .scaled
                    .as_ref()
                    .is_none_or(|picture| picture.dimensions() != size)
                {
                    visual.scaled = Some(image::imageops::resize(
                        visual.source.as_ref(),
                        size.0,
                        size.1,
                        FilterType::Triangle,
                    ));
                }
                visual.scaled.as_ref().unwrap()
            };
            composite(canvas, &mut frame, scaled, x, y, alpha);
        }
        if output.blocking_send(frame).is_err() {
            return Ok(false);
        }
    }
    Ok(true)
}

fn composite(canvas: Rect, frame: &mut [u8], picture: &RgbaImage, x: i32, y: i32, opacity: u32) {
    let left = x.max(0);
    let top = y.max(0);
    let right = (x + picture.width() as i32).min(canvas.width as i32);
    let bottom = (y + picture.height() as i32).min(canvas.height as i32);
    let width = (right - left) as usize;
    for row in top..bottom {
        let src = ((row - y) as usize * picture.width() as usize + (left - x) as usize) * 4;
        let dst = (row as usize * canvas.width as usize + left as usize) * 3;
        for (pixel, dest) in picture.as_raw()[src..src + width * 4]
            .chunks_exact(4)
            .zip(frame[dst..dst + width * 3].chunks_exact_mut(3))
        {
            let alpha = (u32::from(pixel[3]) * opacity + 127) / 255;
            if alpha == 255 {
                dest.copy_from_slice(&pixel[..3]);
            } else if alpha != 0 {
                for (value, color) in dest.iter_mut().zip(pixel) {
                    *value = ((u32::from(*color) * alpha + u32::from(*value) * (255 - alpha) + 127)
                        / 255) as u8;
                }
            }
        }
    }
}

#[test]
fn video_composite_respects_layer_time_and_opacity() -> Result<()> {
    let picture = |name: &str, color| -> Result<Attachment> {
        let mut png = std::io::Cursor::new(Vec::new());
        RgbaImage::from_pixel(160, 160, image::Rgba(color))
            .write_to(&mut png, image::ImageFormat::Png)?;
        Attachment::from_bytes(name.into(), png.into_inner())
    };
    let attachments = vec![
        picture("red.png", [255, 0, 0, 255])?,
        picture("green.png", [0, 255, 0, 255])?,
    ];
    let timeline = Timeline::parse(
        json!({
            "name":"preview.mp4","duration_ms":1000,"width":160,"height":160,"fps":12,
            "layers":[{"attachment":1},{"attachment":2,"start_ms":250,"end_ms":750,"opacity":0.0,"opacity_to":1.0}]
        }),
        &attachments,
    )?;
    let (send, mut output) = mpsc::channel(12);
    assert!(compose(timeline, attachments, send)?);
    let first_pixels: Vec<_> = std::iter::from_fn(|| {
        output
            .try_recv()
            .ok()
            .map(|frame| [frame[0], frame[1], frame[2]])
    })
    .collect();
    assert_eq!(first_pixels.len(), 12);
    assert_eq!(first_pixels[0], [255, 0, 0]);
    assert_eq!(first_pixels[3], [255, 0, 0]);
    assert_eq!(first_pixels[6], [127, 128, 0]);
    assert_eq!(first_pixels[9], [255, 0, 0]);
    Ok(())
}
