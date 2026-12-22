use super::{Installed, Workflow, WorkflowKind};
use crate::run;
use anyhow::{Context, Result, ensure};
use media_transcription::{SubtitleSelection, Transcriber};
use sha2::{Digest, Sha256};
use std::{
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

const FRAME_EXAMPLE: &str = "请输入「从视频「活动录像.mp4」截取第 00:03.500 的画面」";
const CLIP_EXAMPLE: &str = "请输入「剪辑视频「活动录像.mp4」从 00:03.500 到 00:06.000」";
const CLIP_LUT_EXAMPLE: &str = "请在结束时间后写「，应用 LUT「暖调.cube」」";
const SUBTITLE_EXAMPLE: &str =
    "请输入类似“从视频「活动录像.mp4」提取字幕”的指令，可指定第 2 条字幕或中文字幕";
const TRANSCRIPTION_EXAMPLE: &str = "请输入“从视频「活动录像.mp4」转录音轨生成字幕”";
const ATTACH_SUBTITLE_EXAMPLE: &str = "请输入“为视频「活动录像.mp4」添加字幕文件「对白.srt」”";
#[cfg(feature = "desktop")]
pub(crate) const WORKFLOW_CHOICE: &str =
    "请启用「本机视频剪辑」插件。有多份清单时，请在工作流菜单中指定一份。";
#[cfg(feature = "desktop")]
pub(crate) const MKV_MIME: &str = "video/x-matroska";

#[derive(Clone, Copy)]
pub(crate) enum Kind {
    Frame,
    Clip,
    Subtitles,
    Transcription,
    #[cfg(feature = "desktop")]
    SubtitleAddition,
}

pub(crate) fn is_local_run(turn: &run::Turn) -> bool {
    // Older turns record the action title without a workflow ID.
    turn.model.is_empty()
        && matches!(
            turn.workflow.as_deref(),
            Some("截取视频帧" | "剪辑视频" | "提取字幕" | "转录字幕" | "添加字幕轨")
        )
}

pub(super) fn instruction_body(text: &str) -> &str {
    let text = text.trim();
    let text = text.strip_prefix('请').unwrap_or(text).trim_start();
    text.strip_prefix("帮我").unwrap_or(text).trim_start()
}

fn video_parts(instruction: &str) -> Option<(&str, &str)> {
    let (source, action) = instruction_body(instruction)
        .strip_prefix("从视频「")?
        .split_once('」')?;
    let action = action.trim().trim_end_matches(['。', '！', '!']).trim_end();
    let action =
        action.trim_start_matches(|ch: char| ch.is_whitespace() || matches!(ch, '，' | ','));
    Some((source, action))
}

fn frame_parts(instruction: &str) -> Option<(&str, &str)> {
    let (source, action) = video_parts(instruction)?;
    let time = action
        .strip_prefix("截取")
        .or_else(|| action.strip_prefix("提取"))?;
    Some((source, time))
}

#[cfg(feature = "desktop")]
pub(crate) fn detect(instruction: &str) -> Option<Kind> {
    if instruction_body(instruction).starts_with("剪辑视频「") {
        return Some(Kind::Clip);
    }
    if subtitle_parts(instruction).is_some() {
        return Some(Kind::Subtitles);
    }
    if transcription_parts(instruction).is_some() {
        return Some(Kind::Transcription);
    }
    if subtitle_addition(instruction).is_ok_and(|request| request.is_some()) {
        return Some(Kind::SubtitleAddition);
    }
    frame_parts(instruction)
        .is_some_and(|(_, time)| {
            let time = time.trim_start();
            time.starts_with('第') || time.starts_with(|ch: char| ch.is_ascii_digit())
        })
        .then_some(Kind::Frame)
}

pub(crate) fn direct_request(instruction: &str) -> bool {
    let text = instruction_body(instruction);
    if text.starts_with("从视频「") {
        frame_request(instruction).is_ok()
            || subtitle_request(instruction).is_ok()
            || transcription_parts(instruction).is_some_and(|source| source_path(source).is_ok())
    } else if text.starts_with("剪辑视频「") {
        clip_selection(instruction).is_ok()
    } else {
        subtitle_addition(instruction).is_ok_and(|request| request.is_some())
    }
}

fn timestamp(text: &str) -> Option<u64> {
    let number = |part: &str| {
        part.bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| part.parse::<u64>().ok())
            .flatten()
    };
    let (clock, fraction) = text.split_once('.').unwrap_or((text, ""));
    let mut fields = clock.rsplit(':');
    let seconds = number(fields.next()?)?;
    let whole = if let Some(minutes) = fields.next() {
        let minutes = number(minutes)?;
        if seconds >= 60 {
            return None;
        }
        let hours = if let Some(hours) = fields.next() {
            if fields.next().is_some() || minutes >= 60 {
                return None;
            }
            number(hours)?
        } else {
            0
        };
        hours
            .checked_mul(60)?
            .checked_add(minutes)?
            .checked_mul(60)?
            .checked_add(seconds)?
    } else {
        seconds
    };
    let ms = match fraction.len() {
        0 if !text.contains('.') => 0,
        1..=3 => number(fraction)? * 10u64.pow(3 - fraction.len() as u32),
        _ => return None,
    };
    whole.checked_mul(1000)?.checked_add(ms)
}

fn source_path(source: &str) -> Result<&Path> {
    ensure!(
        !source.trim().is_empty()
            && !source.contains('「')
            && !source.chars().any(char::is_control),
        "请在引号内提供一个视频文件路径"
    );
    Ok(Path::new(source))
}

fn time_point(time: &str) -> Result<u64> {
    let time = time.trim();
    let time = time.strip_prefix('第').unwrap_or(time).trim_start();
    let time = if let Some(seconds) = time.strip_suffix('秒') {
        ensure!(!seconds.contains(':'), "秒数与时分秒格式请选择一种");
        seconds.trim_end()
    } else {
        ensure!(time.contains(':'), "请写成 00:03.500 或 3.5 秒");
        time
    };
    timestamp(time).context("视频时间点无效，请写成 00:03.500 或 3.5 秒")
}

fn frame_request(instruction: &str) -> Result<(&Path, u64)> {
    let (source, time) = frame_parts(instruction).context(FRAME_EXAMPLE)?;
    let time = time.trim().trim_end_matches(['。', '！', '!']).trim_end();
    let time = time
        .strip_suffix("的画面")
        .or_else(|| time.strip_suffix("画面"))
        .context(FRAME_EXAMPLE)?;
    Ok((source_path(source)?, time_point(time)?))
}

fn subtitle_parts(instruction: &str) -> Option<(&str, &str)> {
    let (source, action) = video_parts(instruction)?;
    let qualifier = action
        .strip_prefix("提取")
        .or_else(|| action.strip_prefix("导出"))?;
    let qualifier = qualifier
        .strip_suffix("字幕")
        .or_else(|| qualifier.strip_suffix("字幕轨"))?
        .trim();
    Some((source, qualifier))
}

fn transcription_parts(instruction: &str) -> Option<&str> {
    let (source, action) = video_parts(instruction)?;
    matches!(
        action,
        "转录音轨生成字幕" | "转录音轨为字幕" | "把音轨转成字幕"
    )
    .then_some(source)
}

fn subtitle_addition(instruction: &str) -> Result<Option<(&Path, &Path)>> {
    let text = instruction_body(instruction);
    let Some(text) = text
        .strip_prefix("为视频「")
        .or_else(|| text.strip_prefix("给视频「"))
    else {
        return Ok(None);
    };
    let (source, action) = text.split_once('」').context(ATTACH_SUBTITLE_EXAMPLE)?;
    let action =
        action.trim_start_matches(|ch: char| ch.is_whitespace() || matches!(ch, '，' | ','));
    let (captions, rest) = action
        .strip_prefix("添加字幕文件「")
        .or_else(|| action.strip_prefix("添加字幕「"))
        .and_then(|text| text.split_once('」'))
        .context(ATTACH_SUBTITLE_EXAMPLE)?;
    ensure!(
        rest.trim()
            .trim_end_matches(['。', '！', '!'])
            .trim()
            .is_empty(),
        "{ATTACH_SUBTITLE_EXAMPLE}"
    );
    Ok(Some((
        source_path(source)?,
        source_path(captions).context("请提供字幕文件路径")?,
    )))
}

pub(crate) fn save_subtitles(
    instruction: &str,
    plugins: &Path,
    directory: &Path,
) -> Result<PathBuf> {
    ensure!(instruction.len() <= run::MAX_PROMPT, "视频请求超过 16 KiB");
    let Some((video, captions)) = subtitle_addition(instruction)? else {
        return Kind::subtitles(instruction).save(instruction, plugins, directory);
    };
    let installed = super::load(plugins);
    let (root, backend) = video_backend(plugins, Some(installed_workflow(&installed)?))?;
    let pending = subtitle_video(
        &root,
        backend,
        &directory.join(video),
        &directory.join(captions),
        Some(directory),
        &AtomicBool::new(false),
    )?;
    std::fs::OpenOptions::new()
        .write(true)
        .open(&pending)?
        .sync_all()?;
    let filename = pending
        .file_name()
        .context("缺少视频文件名")?
        .to_string_lossy();
    let published = directory.join(filename.trim_start_matches('.'));
    pending
        .persist_noclobber(&published)
        .context("无法保存带字幕的视频")?;
    Ok(published)
}

fn subtitle_video(
    root: &Path,
    backend: &super::video::Renderer,
    video: &Path,
    captions: &Path,
    directory: Option<&Path>,
    cancel: &AtomicBool,
) -> Result<tempfile::TempPath> {
    backend.with_ffmpeg(backend.subtitle_ffmpeg(), |ffmpeg| {
        let mut builder = tempfile::Builder::new();
        builder.prefix(".video-subtitled-").suffix(".mkv");
        let pending = match directory {
            Some(directory) => builder.tempfile_in(directory)?,
            None => builder.tempfile()?,
        }
        .into_temp_path();
        media_transcription::attach_subtitles(root, ffmpeg, video, captions, &pending, cancel)?;
        Ok(pending)
    })
}

fn subtitle_request(instruction: &str) -> Result<(&Path, SubtitleSelection<'_>)> {
    let (source, qualifier) = subtitle_parts(instruction).context(SUBTITLE_EXAMPLE)?;
    let selection = if qualifier.is_empty() || qualifier == "内嵌" {
        SubtitleSelection::Single
    } else if let Some(number) = qualifier
        .strip_prefix('第')
        .and_then(|text| text.strip_suffix(['条', '个']))
    {
        let number = number
            .trim()
            .parse::<usize>()
            .ok()
            .filter(|&number| number > 0)
            .context("字幕轨序号从 1 开始")?;
        SubtitleSelection::Number(number)
    } else {
        let language = match qualifier {
            "中文" | "汉语" => "zh",
            "英文" | "英语" => "en",
            "日文" | "日语" => "ja",
            "韩文" | "韩语" => "ko",
            _ => qualifier
                .strip_prefix("语言为")
                .context(SUBTITLE_EXAMPLE)?
                .trim_end_matches('的')
                .trim(),
        };
        ensure!(
            (2..=32).contains(&language.len())
                && language.split('-').all(|part| {
                    !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_alphanumeric())
                }),
            "请填写语言代码，例如 zho 或 eng"
        );
        SubtitleSelection::Language(language)
    };
    Ok((source_path(source)?, selection))
}

fn local_path(source: &Path, directory: Option<&Path>) -> Result<PathBuf> {
    if let Some(directory) = directory {
        return Ok(directory.join(source));
    }
    ensure!(source.is_absolute(), "请在桌面请求中填写文件的绝对路径");
    Ok(source.to_owned())
}

pub(super) fn clip_request(instruction: &str) -> Result<(&Path, u64, u64)> {
    let (source, start, end, lut) = clip_selection(instruction)?;
    ensure!(lut.is_none(), "短剧拼接请使用已完成调色的视频素材");
    Ok((source, start, end))
}

fn clip_selection(instruction: &str) -> Result<(&Path, u64, u64, Option<&Path>)> {
    let text = instruction_body(instruction)
        .strip_prefix("剪辑视频「")
        .context(CLIP_EXAMPLE)?;
    let (source, time) = text.split_once('」').context(CLIP_EXAMPLE)?;
    let time = time.trim().trim_end_matches(['。', '！', '!']).trim_end();
    let time = time.trim_start_matches(|ch: char| ch.is_whitespace() || matches!(ch, '，' | ','));
    let (start, end) = time
        .strip_prefix('从')
        .and_then(|range| range.split_once('到'))
        .context(CLIP_EXAMPLE)?;
    let (end, lut) = if let Some((end, request)) = end.split_once(['，', ',']) {
        let (path, tail) = request
            .trim_start()
            .strip_prefix("应用")
            .and_then(|text| text.trim_start().strip_prefix("LUT"))
            .and_then(|text| text.trim_start().strip_prefix('「'))
            .and_then(|text| text.split_once('」'))
            .context(CLIP_LUT_EXAMPLE)?;
        ensure!(tail.trim().is_empty(), "{CLIP_LUT_EXAMPLE}");
        (end, Some(source_path(path).context(CLIP_LUT_EXAMPLE)?))
    } else {
        (end, None)
    };
    Ok((
        source_path(source)?,
        time_point(start)?,
        time_point(end)?,
        lut,
    ))
}

fn seconds(milliseconds: u64) -> String {
    format!("{}.{:03}", milliseconds / 1000, milliseconds % 1000)
}

pub(super) fn installed_workflow(installed: &Installed) -> Result<&Workflow> {
    let mut workflows = installed
        .workflows
        .iter()
        .filter(|workflow| workflow.kind == WorkflowKind::LocalVideo);
    let workflow = workflows.next().context("请先安装「本机视频剪辑」插件")?;
    ensure!(
        workflows.next().is_none(),
        "命令行只使用一份本机视频剪辑插件清单"
    );
    Ok(workflow)
}

fn video_backend<'a>(
    plugins: &Path,
    workflow: Option<&'a Workflow>,
) -> Result<(PathBuf, &'a super::video::Renderer)> {
    let workflow = workflow.context("请先安装「本机视频剪辑」插件")?;
    let backend = workflow
        .video
        .as_ref()
        .context("本机视频插件缺少 FFmpeg 配置")?;
    Ok((plugins.join(&workflow.id), backend))
}

fn subtitle_artifact(name: String, content: String) -> run::Artifact {
    run::Artifact {
        name,
        content,
        image: None,
        video: None,
        comparison: None,
        document: None,
        template: None,
    }
}

impl Kind {
    pub(crate) fn subtitles(instruction: &str) -> Self {
        if transcription_parts(instruction).is_some() {
            Self::Transcription
        } else {
            Self::Subtitles
        }
    }

    #[cfg(feature = "desktop")]
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Frame => "截取视频帧",
            Self::Clip => "剪辑视频",
            Self::Subtitles => "提取字幕",
            Self::Transcription => "转录字幕",
            Self::SubtitleAddition => "添加字幕轨",
        }
    }

    #[cfg(feature = "desktop")]
    pub(crate) fn draft(self, source: &Path, captions: Option<&Path>) -> Result<String> {
        fn quoted_path(path: &Path) -> Result<&str> {
            let text = path.to_str().context("文件路径需要 UTF-8")?;
            ensure!(
                !text.trim().is_empty()
                    && !text.contains(['「', '」'])
                    && !text.chars().any(char::is_control),
                "无法在指令中引用该文件路径"
            );
            Ok(text)
        }
        let source = quoted_path(source)?;
        Ok(match self {
            Self::Frame => format!("从视频「{source}」截取第 00:00.000 的画面"),
            Self::Clip => format!("剪辑视频「{source}」从 00:00.000 到 结束时间"),
            Self::Subtitles => format!("从视频「{source}」提取字幕"),
            Self::Transcription => format!("从视频「{source}」转录音轨生成字幕"),
            Self::SubtitleAddition => {
                let captions = quoted_path(captions.context("请选择 SRT 字幕文件")?)?;
                format!("为视频「{source}」添加字幕文件「{captions}」")
            }
        })
    }

    fn artifact(
        self,
        instruction: &str,
        plugins: &Path,
        workflow: Option<&Workflow>,
        transcriber: Option<&Transcriber>,
        directory: Option<&Path>,
        cancel: &AtomicBool,
    ) -> Result<run::Artifact> {
        ensure!(instruction.len() <= run::MAX_PROMPT, "视频请求超过 16 KiB");
        let (source, start, end, lut) = match self {
            Self::Frame => {
                let (source, time) = frame_request(instruction)?;
                (source, time, None, None)
            }
            Self::Clip => {
                let (source, start, end, lut) = clip_selection(instruction)?;
                (source, start, Some(end), lut)
            }
            Self::Subtitles => {
                let (source, selection) = subtitle_request(instruction)?;
                let source = local_path(source, directory)?;
                let (root, backend) = video_backend(plugins, workflow)?;
                let (track, content) =
                    backend.with_ffmpeg(backend.subtitle_ffmpeg(), |ffmpeg| {
                        media_transcription::extract_subtitles(
                            &root, ffmpeg, &source, selection, cancel,
                        )
                    })?;
                return Ok(subtitle_artifact(
                    format!("video-subtitles-track-{track}.srt"),
                    content,
                ));
            }
            Self::Transcription => {
                let source = transcription_parts(instruction).context(TRANSCRIPTION_EXAMPLE)?;
                let source = local_path(source_path(source)?, directory)?;
                let transcriber = transcriber
                    .context("请先配置「本机音视频转录」的 FFmpeg、whisper-cli 和模型")?;
                let content = transcriber.transcribe_video(&source, cancel)?;
                return Ok(subtitle_artifact("video-transcription.srt".into(), content));
            }
            #[cfg(feature = "desktop")]
            Self::SubtitleAddition => {
                let (video, captions) =
                    subtitle_addition(instruction)?.context(ATTACH_SUBTITLE_EXAMPLE)?;
                let (root, backend) = video_backend(plugins, workflow)?;
                let output = subtitle_video(
                    &root,
                    backend,
                    &local_path(video, directory)?,
                    &local_path(captions, directory)?,
                    None,
                    cancel,
                )?;
                // ponytail: reuse the desktop video blob limit; larger results use the file-based CLI.
                ensure!(
                    output.metadata()?.len() <= super::video::MAX_VIDEO as u64,
                    "带字幕的视频超过桌面产物上限 32 MiB，请用 mocon --video-subtitles 保存"
                );
                return Ok(media_artifact(
                    "video-subtitled.mkv".into(),
                    "MKV · 含可开关的字幕轨".into(),
                    MKV_MIME,
                    std::fs::read(&output)?,
                    true,
                ));
            }
        };
        let (root, backend) = video_backend(plugins, workflow)?;
        let source = local_path(source, directory)?;
        let (name, content, mime, bytes) = if let Some(end) = end {
            let (name, grade, (bytes, actual)) = if let Some(lut) = lut {
                let lut = local_path(lut, directory)?;
                (
                    format!("video-graded-{start}-{end}ms.mp4"),
                    " · 已应用 3D LUT",
                    backend.with_ffmpeg(backend.ffmpeg(), |ffmpeg| {
                        media_transcription::trim_clip_with_lut(
                            &root, ffmpeg, &source, start, end, &lut, cancel,
                        )
                    })?,
                )
            } else {
                (
                    format!("video-clip-{start}-{end}ms.mp4"),
                    "",
                    backend.with_ffmpeg(backend.ffmpeg(), |ffmpeg| {
                        media_transcription::trim_clip(&root, ffmpeg, &source, start, end, cancel)
                    })?,
                )
            };
            (
                name,
                format!(
                    "MP4 · 选区 {}–{} 秒 · 画面时长 {} 秒{grade}",
                    seconds(start),
                    seconds(end),
                    seconds(actual)
                ),
                super::video::MIME,
                bytes,
            )
        } else {
            let bytes = backend.with_ffmpeg(backend.ffmpeg(), |ffmpeg| {
                media_transcription::extract_frame(&root, ffmpeg, &source, start, cancel)
            })?;
            ensure!(
                bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
                "截帧工具未返回 PNG"
            );
            let image = run::decode_generated_image(&bytes).context("无法打开截取的 PNG")?;
            (
                format!("video-frame-{start}ms.png"),
                format!("PNG · {} × {}", image.width(), image.height()),
                "image/png",
                bytes,
            )
        };
        Ok(media_artifact(name, content, mime, bytes, end.is_some()))
    }

    pub(crate) fn save(
        self,
        instruction: &str,
        plugins: &Path,
        directory: &Path,
    ) -> Result<PathBuf> {
        let installed = super::load(plugins);
        let workflow = if matches!(self, Self::Transcription) {
            None
        } else {
            Some(installed_workflow(&installed)?)
        };
        let artifact = self.artifact(
            instruction,
            plugins,
            workflow,
            installed.transcriber.as_ref(),
            Some(directory),
            &AtomicBool::new(false),
        )?;
        let (stem, extension) = artifact
            .name
            .rsplit_once('.')
            .context("视频产物缺少扩展名")?;
        let bytes = artifact
            .binary()
            .and_then(|media| media.data.as_deref())
            .or_else(|| artifact.text_file().map(str::as_bytes))
            .context("视频产物没有内容")?;
        let mut temporary = tempfile::Builder::new()
            .prefix(&format!("{stem}-"))
            .rand_bytes(12)
            .suffix(".tmp")
            .tempfile_in(directory)?;
        let output = temporary.path().with_extension(extension);
        temporary.write_all(bytes)?;
        temporary.as_file().sync_all()?;
        temporary
            .persist_noclobber(&output)
            .context("无法保存视频产物")?;
        Ok(output)
    }

    #[cfg(feature = "desktop")]
    pub(crate) fn generate(
        self,
        instruction: &str,
        plugins: &Path,
        workflow: &Workflow,
        transcriber: Option<&Transcriber>,
        cancel: &AtomicBool,
    ) -> Result<run::Turn> {
        let started = std::time::Instant::now();
        let artifact = self.artifact(
            instruction,
            plugins,
            Some(workflow),
            transcriber,
            None,
            cancel,
        )?;
        let reply = match self {
            Self::Frame => "已截取符合时间点要求的第一帧。可预览或保存 PNG。",
            Self::Clip => "片段已生成，可播放 MP4。",
            Self::Subtitles => "已核对字幕时间轴，可预览或保存 SRT。",
            Self::Transcription => "已从第一条音轨生成字幕并核对时间轴，可预览或保存 SRT。",
            Self::SubtitleAddition => {
                "已添加可开关的字幕轨，并核对音视频数据和字幕时间。可播放或保存 MKV。"
            }
        };
        Ok(super::native_file::complete(
            instruction,
            self.label(),
            Some(&workflow.id),
            artifact,
            reply.into(),
            started,
        ))
    }
}

pub(super) fn media_artifact(
    name: String,
    content: String,
    mime: &str,
    bytes: Vec<u8>,
    is_video: bool,
) -> run::Artifact {
    let media = run::BinaryArtifact {
        mime: mime.into(),
        sha256: format!("{:x}", Sha256::digest(&bytes)),
        length: bytes.len(),
        data: Some(bytes.into()),
    };
    let (image, video) = if is_video {
        (None, Some(media))
    } else {
        (Some(media), None)
    };
    run::Artifact {
        name,
        content,
        image,
        video,
        comparison: None,
        document: None,
        template: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_request_keeps_the_path_and_fractional_time() -> Result<()> {
        for prompt in [
            "请帮我从视频「活动 录像.mp4」截取第 00:03.050 的画面。",
            "从视频「活动 录像.mp4」提取第 3.05 秒的画面",
        ] {
            assert_eq!(frame_request(prompt)?, (Path::new("活动 录像.mp4"), 3050));
        }
        assert_eq!(timestamp("01:02:03.004"), Some(3_723_004));
        for invalid in [
            "00:61",
            "00:00.0001",
            "01:61:00",
            "-1",
            "1.",
            "999999999999999999:00",
        ] {
            assert!(timestamp(invalid).is_none(), "{invalid}");
        }
        assert!(frame_request("不要从视频「录像.mp4」截取第 1 秒的画面").is_err());
        assert_eq!(
            clip_request("请帮我剪辑视频「活动 录像.mp4」，从 2.050 秒到 00:03.500。")?,
            (Path::new("活动 录像.mp4"), 2050, 3500)
        );
        assert!(clip_request("从视频「活动 录像.mp4」截取第 2 秒的画面").is_err());
        let graded = "剪辑视频「短片.mp4」从 0 秒到 1.25 秒，应用 LUT「暖色，样张.cube」";
        assert_eq!(
            clip_selection(graded)?,
            (
                Path::new("短片.mp4"),
                0,
                1250,
                Some(Path::new("暖色，样张.cube"))
            )
        );
        assert!(clip_request(graded).is_err());
        let (path, selection) = subtitle_request("请从视频「活动 录像.mkv」导出第 2 条字幕轨。")?;
        assert_eq!(path, Path::new("活动 录像.mkv"));
        assert!(matches!(selection, SubtitleSelection::Number(2)));
        assert!(matches!(
            subtitle_request("从视频「活动 录像.mkv」提取中文字幕")?.1,
            SubtitleSelection::Language("zh")
        ));
        assert!(matches!(
            subtitle_request("从视频「活动 录像.mkv」提取语言为 eng 的字幕")?.1,
            SubtitleSelection::Language("eng")
        ));
        assert!(subtitle_request("从视频「活动 录像.mkv」提取第 0 条字幕").is_err());
        assert!(matches!(
            Kind::subtitles("请帮我从视频「活动 录像.mkv」，转录音轨生成字幕。"),
            Kind::Transcription
        ));
        assert!(matches!(
            Kind::subtitles("从视频「活动 录像.mkv」导出字幕"),
            Kind::Subtitles
        ));
        assert!(transcription_parts("从视频「活动 录像.mkv」转录音轨生成字幕，再翻译").is_none());
        assert_eq!(
            subtitle_addition("请为视频「短片.mkv」添加字幕文件「第一 段.srt」。")?,
            Some((Path::new("短片.mkv"), Path::new("第一 段.srt")))
        );
        assert!(
            subtitle_addition("给视频「短片.mkv」添加字幕文件「第一 段.srt」，发送出去").is_err()
        );
        for prompt in [
            "从视频「短片.mp4」截取第 1.55 秒的画面",
            "请剪辑视频「短片.mp4」从 0 秒到 1 秒",
            graded,
            "从视频「短片.mkv」导出第 2 条字幕轨",
            "从视频「短片.mkv」转录音轨生成字幕",
            "给视频「短片.mkv」添加字幕文件「对白.srt」",
        ] {
            assert!(direct_request(prompt), "{prompt}");
            assert!(
                !direct_request(&format!("{prompt}，再翻译成英文")),
                "{prompt}"
            );
            assert!(!direct_request(&format!("如何{prompt}？")), "{prompt}");
        }
        Ok(())
    }
}
