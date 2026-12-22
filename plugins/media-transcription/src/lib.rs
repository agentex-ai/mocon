use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use std::{
    env,
    fmt::Write as _,
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    ops::RangeInclusive,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

const MAX_SOURCE: u64 = 512 * 1024 * 1024;
const MAX_SECONDS: u64 = 15 * 60;
const PCM_BYTES_PER_SECOND: u64 = 16_000 * 2;
const WHISPER_TICK_MS: u64 = 20;
const MAX_WAV: u64 = MAX_SECONDS * PCM_BYTES_PER_SECOND + 4096;
const MAX_SUBTITLES: u64 = 1024 * 1024;
const MAX_FRAME: u64 = 16 * 1024 * 1024;
const MAX_CLIP: u64 = 32 * 1024 * 1024;
const MAX_CLIP_REPORT: u64 = 4 * 1024 * 1024;
const MAX_LUT: u64 = 8 * 1024 * 1024;

mod montage;
pub use montage::{EDIT_RATE, assemble_clips};
mod subtitles;
pub use subtitles::{SubtitleSelection, extract_subtitles};
mod subtitle_mux;
pub use subtitle_mux::attach_subtitles;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    ffmpeg: PathBuf,
    whisper_cli: PathBuf,
    model: PathBuf,
    #[serde(default = "auto")]
    language: String,
}

fn auto() -> String {
    "auto".into()
}

#[derive(Clone)]
pub struct Transcriber {
    ffmpeg: PathBuf,
    whisper: PathBuf,
    model: PathBuf,
    language: String,
}

impl Transcriber {
    pub fn configure(root: &Path, manifest: &str) -> Result<Self> {
        let manifest: Manifest = toml::from_str(manifest)?;
        ensure!(manifest.version == 1, "音视频插件版本不受支持");
        ensure!(
            manifest.language == "auto"
                || ((2..=3).contains(&manifest.language.len())
                    && manifest
                        .language
                        .bytes()
                        .all(|byte| byte.is_ascii_lowercase())),
            "转录语言须为 auto 或小写语言代码"
        );
        let model = root
            .join(manifest.model)
            .canonicalize()
            .context("找不到配置的 Whisper 模型")?;
        ensure!(model.metadata()?.is_file(), "Whisper 模型须为普通文件");
        Ok(Self {
            ffmpeg: program(root, manifest.ffmpeg).context("找不到可执行的 FFmpeg")?,
            whisper: program(root, manifest.whisper_cli).context("找不到可执行的 whisper-cli")?,
            model,
            language: manifest.language,
        })
    }

    pub fn supports(path: &Path) -> bool {
        demuxer(path).is_some()
    }

    pub fn transcribe(&self, media: &Path, cancel: &AtomicBool) -> Result<String> {
        let format = demuxer(media).context("不支持此音视频格式")?;
        let media = media.canonicalize().context("找不到所选文件")?;
        let metadata = media.metadata()?;
        ensure!(
            metadata.is_file() && metadata.len() <= MAX_SOURCE,
            "音视频须为 512 MiB 以内的普通文件"
        );
        let mut decode = Command::new(&self.ffmpeg);
        decode.args([
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-xerror",
            "-protocol_whitelist",
            "file",
            "-f",
            format,
        ]);
        if format == "mov" {
            decode.args(["-enable_drefs", "0"]);
        }
        decode.arg("-i").arg(&media);
        self.decode_and_transcribe(decode, false, cancel)
    }

    pub fn transcribe_video(&self, media: &Path, cancel: &AtomicBool) -> Result<String> {
        let media = media.canonicalize().context("找不到所选视频")?;
        let original = media.metadata()?;
        let mut decode = video_command(Path::new(""), &self.ffmpeg, &media, None)?;
        decode.args([
            "-copyts",
            "-start_at_zero",
            "-af",
            "aresample=16000:async=1:first_pts=0",
        ]);
        let text = self.decode_and_transcribe(decode, true, cancel)?;
        let current = media.metadata()?;
        ensure!(
            current.len() == original.len() && current.modified().ok() == original.modified().ok(),
            "视频在转录时发生变化，请重新选择文件"
        );
        Ok(text)
    }

    fn decode_and_transcribe(
        &self,
        mut decode: Command,
        check_video_timeline: bool,
        cancel: &AtomicBool,
    ) -> Result<String> {
        let directory = tempfile::tempdir()?;
        let directory = directory.path();
        let wave = directory.join("audio.wav");
        decode
            .args([
                "-map",
                "0:a:0",
                "-map_metadata",
                "-1",
                "-map_chapters",
                "-1",
                "-t",
            ])
            .arg((MAX_SECONDS + 1).to_string())
            .args(["-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le", "-f", "wav"])
            .arg(&wave);
        run(
            &mut decode,
            "读取音轨",
            directory,
            Duration::from_secs(60),
            cancel,
        )?;
        ensure!(
            wave.metadata()?.len() <= MAX_WAV,
            "音轨超过 15 分钟，请拆成短片段"
        );
        let bounds = if check_video_timeline {
            pcm_bounds(&wave)?
        } else {
            0..=(MAX_SECONDS + 1) * 1000
        };

        let output = directory.join("captions");
        let mut whisper = Command::new(&self.whisper);
        whisper
            .arg("-m")
            .arg(&self.model)
            .arg("-f")
            .arg(&wave)
            .args(["-osrt", "-np", "-l"])
            .arg(&self.language)
            .arg("-of")
            .arg(&output);
        if *bounds.start() > 0 {
            whisper.arg("-ot").arg(bounds.start().to_string());
        }
        run(
            &mut whisper,
            "本机转录",
            directory,
            Duration::from_secs(300),
            cancel,
        )?;
        subtitles::read_srt(&output.with_extension("srt"), bounds)
    }
}

fn pcm_bounds(wave: &Path) -> Result<RangeInclusive<u64>> {
    let mut file = File::open(wave)?;
    let length = file.metadata()?.len();
    let mut header = [0; 12];
    file.read_exact(&mut header)?;
    ensure!(
        &header[..4] == b"RIFF"
            && &header[8..] == b"WAVE"
            && u64::from(u32::from_le_bytes(header[4..8].try_into()?)) + 8 == length,
        "无法核对提取音轨的时长"
    );
    let mut position = 12;
    while position + 8 <= length {
        let mut chunk = [0; 8];
        file.read_exact(&mut chunk)?;
        let size = u64::from(u32::from_le_bytes(chunk[4..].try_into()?));
        position += 8 + size + size % 2;
        ensure!(position <= length, "提取的音轨文件不完整");
        if &chunk[..4] == b"data" {
            ensure!(size > 0 && size % 2 == 0, "没有可转录的音轨采样");
            ensure!(
                size <= MAX_SECONDS * PCM_BYTES_PER_SECOND,
                "音轨超过 15 分钟，请拆成短片段"
            );
            let tick_bytes = PCM_BYTES_PER_SECOND * WHISPER_TICK_MS / 1000;
            let mut remaining = size;
            let mut buffer = [0; 8192];
            while remaining > 0 {
                let count = remaining.min(buffer.len() as u64) as usize;
                let samples = &mut buffer[..count];
                file.read_exact(samples)?;
                if let Some(first) = samples.chunks_exact(2).position(|sample| sample != [0, 0]) {
                    let first_byte = size - remaining + first as u64 * 2;
                    let start = first_byte / tick_bytes * WHISPER_TICK_MS;
                    let end = size.div_ceil(tick_bytes) * WHISPER_TICK_MS;
                    return Ok(start..=end);
                }
                remaining -= count as u64;
            }
            bail!("音轨全程静音，没有可转录的字幕");
        }
        file.seek(SeekFrom::Start(position))?;
    }
    bail!("提取的音轨缺少采样数据")
}

pub fn extract_frame(
    root: &Path,
    ffmpeg: &Path,
    media: &Path,
    offset_ms: u64,
    cancel: &AtomicBool,
) -> Result<Vec<u8>> {
    let mut decode = video_command(root, ffmpeg, media, Some(offset_ms))?;
    let directory = tempfile::tempdir()?;
    let frame = directory.path().join("frame.png");
    decode
        .args([
            "-map",
            "0:V:0",
            "-frames:v",
            "1",
            "-map_metadata",
            "-1",
            "-vf",
            "scale=w='min(4096,iw)':h='min(4096,ih)':force_original_aspect_ratio=decrease",
            "-c:v",
            "png",
            "-f",
            "image2",
            "-update",
            "1",
        ])
        .arg(&frame);
    run(
        &mut decode,
        "截取视频帧",
        directory.path(),
        Duration::from_secs(25),
        cancel,
    )?;
    let mut bytes = Vec::new();
    File::open(frame)
        .context("该时间点及之后没有可读取的视频帧")?
        .take(MAX_FRAME + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        !bytes.is_empty() && bytes.len() as u64 <= MAX_FRAME,
        "截取的 PNG 为空或超过 16 MiB"
    );
    Ok(bytes)
}

pub fn trim_clip(
    root: &Path,
    ffmpeg: &Path,
    media: &Path,
    start_ms: u64,
    end_ms: u64,
    cancel: &AtomicBool,
) -> Result<(Vec<u8>, u64)> {
    encode_clip(root, ffmpeg, media, start_ms, end_ms, None, cancel)
}

pub fn trim_clip_with_lut(
    root: &Path,
    ffmpeg: &Path,
    media: &Path,
    start_ms: u64,
    end_ms: u64,
    lut: &Path,
    cancel: &AtomicBool,
) -> Result<(Vec<u8>, u64)> {
    encode_clip(root, ffmpeg, media, start_ms, end_ms, Some(lut), cancel)
}

fn encode_clip(
    root: &Path,
    ffmpeg: &Path,
    media: &Path,
    start_ms: u64,
    end_ms: u64,
    lut: Option<&Path>,
    cancel: &AtomicBool,
) -> Result<(Vec<u8>, u64)> {
    let duration_ms = end_ms
        .checked_sub(start_ms)
        .filter(|duration| (1..=60_000).contains(duration))
        .context("结束时间须晚于开始时间，剪辑片段最长为 60 秒")?;
    let mut encode = video_command(root, ffmpeg, media, Some(start_ms))?;
    let directory = tempfile::tempdir()?;
    let clip = directory.path().join("clip.mp4");
    let mut filter = String::from(
        "scale=w='min(4096,iw)':h='min(4096,ih)':force_original_aspect_ratio=decrease,scale=w='max(2,trunc(iw/2)*2)':h='max(2,trunc(ih/2)*2)'",
    );
    let stage = if let Some(path) = lut {
        ensure!(
            path.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("cube")),
            "请选择 .cube LUT 文件"
        );
        let path = local_disk_path(path).context("找不到所选 LUT")?;
        let metadata = path.metadata()?;
        ensure!(
            metadata.is_file() && (1..=MAX_LUT).contains(&metadata.len()),
            "LUT 须为 8 MiB 以内的普通文件"
        );
        let mut raw = String::new();
        File::open(path)?
            .take(MAX_LUT + 1)
            .read_to_string(&mut raw)
            .context("LUT 须为 UTF-8 文本")?;
        ensure!(raw.len() as u64 <= MAX_LUT, "LUT 超过 8 MiB");
        // A fixed relative filename keeps the user's path out of FFmpeg's filter grammar.
        fs::write(directory.path().join("grade.cube"), normalized_cube(&raw)?)?;
        filter.push_str(",lut3d=file=grade.cube:interp=tetrahedral");
        "剪辑并应用 LUT"
    } else {
        "剪辑视频"
    };
    encode
        .arg("-t")
        .arg(seconds(duration_ms))
        .args([
            "-map",
            "0:V:0",
            "-map",
            "0:a:0?",
            "-map_metadata",
            "-1",
            "-map_chapters",
            "-1",
            "-vf",
            &filter,
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-preset",
            "veryfast",
            "-crf",
            "20",
            "-threads",
            "2",
            "-vsync",
            "0",
            "-enc_time_base:v",
            "1:1000",
            "-bf",
            "0",
            "-c:a",
            "aac",
            "-b:a",
            "160k",
            "-movflags",
            "+faststart",
            "-fs",
        ])
        .arg(MAX_CLIP.to_string())
        .arg(&clip);
    run(
        &mut encode,
        stage,
        directory.path(),
        Duration::from_secs(120),
        cancel,
    )?;
    ensure!(clip.metadata()?.len() < MAX_CLIP, "剪辑片段超过 32 MiB");

    let actual = clip_duration(
        encode.get_program(),
        &clip,
        directory.path(),
        duration_ms,
        cancel,
    )?;
    let mut bytes = Vec::new();
    File::open(clip)?
        .take(MAX_CLIP + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= MAX_CLIP && bytes.get(4..8) == Some(b"ftyp"),
        "剪辑工具未返回有效 MP4"
    );
    Ok((bytes, actual))
}

fn normalized_cube(text: &str) -> Result<String> {
    let mut size: usize = 0;
    let mut rows = 0;
    let mut output = String::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.split_once('#').map_or(line, |(value, _)| value).trim();
        let mut fields = line.split_whitespace();
        match fields.next() {
            None => continue,
            Some("TITLE") if rows == 0 => continue,
            Some("LUT_3D_SIZE") if size == 0 => {
                size = fields
                    .next()
                    .and_then(|size| size.parse::<usize>().ok())
                    .filter(|size| (2..=65).contains(size) && fields.next().is_none())
                    .context("3D LUT 格点尺寸须为 2–65")?;
                writeln!(output, "LUT_3D_SIZE {size}")?;
            }
            Some("DOMAIN_MIN") if rows == 0 => {
                ensure!(cube_row(fields)? == [0.0; 3], "3D LUT 输入域须从 0 开始");
            }
            Some("DOMAIN_MAX") if rows == 0 => {
                ensure!(cube_row(fields)? == [1.0; 3], "3D LUT 输入域须以 1 结束");
            }
            Some("LUT_3D_INPUT_RANGE") if rows == 0 => {
                let bounds = [
                    fields.next().and_then(|bound| bound.parse::<f32>().ok()),
                    fields.next().and_then(|bound| bound.parse::<f32>().ok()),
                ];
                ensure!(
                    bounds == [Some(0.0), Some(1.0)] && fields.next().is_none(),
                    "3D LUT 输入域须为 0–1"
                );
            }
            Some(first) => {
                ensure!(size > 0 && rows < size.pow(3), "3D LUT 格点数量与尺寸不符");
                let [red, green, blue] = cube_row(std::iter::once(first).chain(fields))?;
                ensure!(
                    [red, green, blue]
                        .iter()
                        .all(|value| (0.0..=1.0).contains(value)),
                    "3D LUT 输出 RGB 须为 0–1"
                );
                writeln!(output, "{red:e} {green:e} {blue:e}")?;
                rows += 1;
            }
        }
    }
    ensure!(size > 0 && rows == size.pow(3), "3D LUT 格点数量与尺寸不符");
    Ok(output)
}

fn cube_row<'a>(mut fields: impl Iterator<Item = &'a str>) -> Result<[f32; 3]> {
    const INVALID: &str = "3D LUT 的每个格点须包含三个有限 RGB 数值";
    let mut channel = || {
        fields
            .next()
            .and_then(|value| value.parse::<f32>().ok())
            .filter(|value| value.is_finite())
            .context(INVALID)
    };
    let rgb = [channel()?, channel()?, channel()?];
    ensure!(fields.next().is_none(), "{INVALID}");
    Ok(rgb)
}

pub fn clip_duration(
    ffmpeg: &std::ffi::OsStr,
    clip: &Path,
    directory: &Path,
    duration_ms: u64,
    cancel: &AtomicBool,
) -> Result<u64> {
    let mut probe = Command::new(ffmpeg);
    let report = directory.join("frames.txt");
    probe
        .args([
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-xerror",
            "-protocol_whitelist",
            "file",
            "-f",
            "mov",
            "-enable_drefs",
            "0",
            "-i",
        ])
        .arg(clip)
        .args(["-map", "0:V:0", "-c", "copy", "-f", "framecrc"])
        .arg(&report);
    run(
        &mut probe,
        "核对剪辑时长",
        directory,
        Duration::from_secs(20),
        cancel,
    )?;
    let mut frames = String::new();
    File::open(report)?
        .take(MAX_CLIP_REPORT + 1)
        .read_to_string(&mut frames)?;
    ensure!(
        frames.len() as u64 <= MAX_CLIP_REPORT,
        "剪辑核对报告超出大小限制"
    );
    verified_clip_duration(&frames, duration_ms)
}

fn verified_clip_duration(frames: &str, requested_ms: u64) -> Result<u64> {
    const AV_PKT_FLAG_DISCARD: u32 = 0x0004;
    let timing = || -> Option<(u64, u64)> {
        let base = frames
            .lines()
            .find_map(|line| line.strip_prefix("#tb 0: "))?;
        let (numerator, denominator) = base.split_once('/')?;
        let numerator = numerator.parse::<u64>().ok()?.checked_mul(1000)?;
        let denominator = denominator.parse::<u64>().ok().filter(|value| *value > 0)?;
        let packet = |line: &str| -> Option<(u64, u64)> {
            let mut fields = line.split(',').skip(2);
            Some((
                fields.next()?.trim().parse().ok()?,
                fields.next()?.trim().parse().ok()?,
            ))
        };
        let mut packets = frames.lines().filter(|line| {
            line.starts_with("0,")
                && !line
                    .split(',')
                    .find_map(|field| {
                        u32::from_str_radix(field.trim().strip_prefix("F=0x")?, 16).ok()
                    })
                    .is_some_and(|flags| flags & AV_PKT_FLAG_DISCARD != 0)
        });
        let (start, first_frame) = packet(packets.next()?)?;
        let (last, last_frame) = packets
            .next_back()
            .map_or(Some((start, first_frame)), packet)?;
        let duration = last.checked_add(last_frame)?.checked_sub(start)?;
        let duration_ms = duration.checked_mul(numerator)?.div_ceil(denominator);
        let frame_ms = first_frame
            .max(last_frame)
            .checked_mul(numerator)?
            .div_ceil(denominator);
        (duration_ms > 0 && frame_ms > 0).then_some((duration_ms, frame_ms))
    };
    let (actual, frame) = timing().context("指定范围内没有可播放的视频画面")?;
    ensure!(
        actual.abs_diff(requested_ms) <= frame,
        "剪辑只读到 {actual} 毫秒的画面，与请求的 {requested_ms} 毫秒相差超过一个边界帧"
    );
    Ok(actual)
}

fn seconds(milliseconds: u64) -> String {
    format!("{}.{:03}", milliseconds / 1000, milliseconds % 1000)
}

fn video_command(
    root: &Path,
    ffmpeg: &Path,
    media: &Path,
    offset_ms: Option<u64>,
) -> Result<Command> {
    let format = match media
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("mp4" | "mov") => "mov",
        Some("mkv" | "webm") => "matroska",
        _ => bail!("请选择 MP4、MOV、MKV 或 WebM 视频文件"),
    };
    let media = local_disk_path(media).context("无法打开所选视频")?;
    let metadata = media.metadata()?;
    ensure!(
        metadata.is_file() && (1..=MAX_SOURCE).contains(&metadata.len()),
        "视频须为 512 MiB 以内的普通文件"
    );
    let ffmpeg = program(root, ffmpeg.to_owned()).context("找不到可执行的 FFmpeg")?;
    let mut decode = Command::new(ffmpeg);
    decode.args([
        "-nostdin",
        "-hide_banner",
        "-loglevel",
        "error",
        "-xerror",
        "-max_alloc",
        "134217728",
        "-max_pixels",
        "24000000",
        "-protocol_whitelist",
        "file",
        "-f",
        format,
    ]);
    if format == "mov" {
        decode.args(["-enable_drefs", "0"]);
    }
    if let Some(offset_ms) = offset_ms {
        decode.arg("-ss").arg(seconds(offset_ms));
    }
    decode.arg("-i").arg(media);
    Ok(decode)
}

fn local_disk_path(path: &Path) -> Result<PathBuf> {
    let path = path.canonicalize()?;
    #[cfg(windows)]
    ensure!(
        matches!(path.components().next(),
            Some(std::path::Component::Prefix(prefix)) if matches!(prefix.kind(),
                std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_))),
        "请选择本机磁盘上的文件"
    );
    Ok(path)
}

fn program(root: &Path, mut name: PathBuf) -> Result<PathBuf> {
    ensure!(!name.as_os_str().is_empty(), "未配置程序路径");
    if cfg!(windows) {
        if name.extension().is_none() {
            name.set_extension("exe");
        }
        ensure!(
            name.extension()
                .and_then(|value| value.to_str())
                .is_some_and(|value| value.eq_ignore_ascii_case("exe")),
            "Windows 程序须为 .exe"
        );
    }
    let configured = root.join(&name);
    if configured.is_file() {
        return Ok(configured.canonicalize()?);
    }
    if name.file_name() == Some(name.as_os_str())
        && let Some(paths) = env::var_os("PATH")
    {
        for directory in env::split_paths(&paths).filter(|path| path.is_absolute()) {
            let candidate = directory.join(&name);
            if candidate.is_file() {
                return Ok(candidate.canonicalize()?);
            }
        }
    }
    bail!("找不到 {}，请检查插件清单里的路径", name.display());
}

fn demuxer(path: &Path) -> Option<&'static str> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "wav" => Some("wav"),
        "mp3" => Some("mp3"),
        "aac" => Some("aac"),
        "flac" => Some("flac"),
        "ogg" | "opus" => Some("ogg"),
        "mp4" | "m4a" | "mov" => Some("mov"),
        "mkv" | "webm" => Some("matroska"),
        _ => None,
    }
}

#[derive(Debug)]
pub struct MissingFfmpegComponent(String);

impl std::fmt::Display for MissingFfmpegComponent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for MissingFfmpegComponent {}

fn missing_ffmpeg_component(detail: &str) -> bool {
    // ponytail: FFmpeg can return EINVAL for a missing component. Recognize explicit diagnostics
    // from supported builds and add another signature only with a reproduced error.
    detail.lines().any(|line| {
        let mut message = line.trim_start();
        while let Some((_, suffix)) = message
            .strip_prefix('[')
            .and_then(|tag| tag.split_once("] "))
        {
            message = suffix.trim_start();
        }
        [
            "Unknown decoder ",
            "Unknown encoder ",
            "Decoding requested, but no decoder found for:",
            "No such filter:",
            "Unknown input format:",
        ]
        .iter()
        .any(|prefix| message.starts_with(prefix))
            // Subtitle verification and frame export use options registered by these muxers.
            || matches!(message, "Unrecognized option 'hash'." | "Unrecognized option 'update'.")
            || (message.starts_with("Decoder ") && message.contains("not found for input stream"))
            || (message.starts_with("Requested output format ")
                && (message.ends_with(" is not known.")
                    || message.ends_with(" is not a suitable output format")))
    })
}

fn run(
    command: &mut Command,
    stage: &str,
    directory: &Path,
    timeout: Duration,
    cancel: &AtomicBool,
) -> Result<()> {
    ensure!(!cancel.load(Ordering::Relaxed), "已停止{stage}");
    let log = directory.join("stderr.txt");
    if command.get_current_dir().is_none() {
        command.current_dir(directory);
    }
    command
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::from(File::create(&log)?));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        for key in ["SystemRoot", "WINDIR", "TEMP", "TMP"] {
            if let Some(value) = env::var_os(key) {
                command.env(key, value);
            }
        }
    }
    let start = Instant::now();
    let mut child = command
        .spawn()
        .with_context(|| format!("无法启动{stage}"))?;
    let status = loop {
        if cancel.load(Ordering::Relaxed) {
            break Err(anyhow::anyhow!("已停止{stage}"));
        }
        if start.elapsed() >= timeout {
            break Err(anyhow::anyhow!("{stage}超时"));
        }
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) => thread::sleep(Duration::from_millis(50)),
            Err(err) => break Err(err.into()),
        }
    };
    if status.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let status = status?;
    if !status.success() {
        let mut detail = Vec::new();
        File::open(log)?.take(1024).read_to_end(&mut detail)?;
        let detail = String::from_utf8_lossy(&detail);
        let message = format!("{stage}失败（{status}）{}", detail.trim());
        if missing_ffmpeg_component(&detail) {
            return Err(MissingFfmpegComponent(message).into());
        }
        bail!(message);
    }
    Ok(())
}

fn validate_subtitles(text: &str, bounds: RangeInclusive<u64>) -> Result<()> {
    ensure!(
        !text.trim().is_empty() && !text.contains('\0'),
        "没有可用的字幕文字"
    );
    let mut previous = *bounds.start();
    for cue in text.trim().split("\n\n") {
        let mut lines = cue.lines();
        ensure!(
            lines
                .next()
                .and_then(|line| line.trim().parse::<u32>().ok())
                .is_some(),
            "字幕序号无效"
        );
        let (from, to) = lines
            .next()
            .and_then(|line| line.split_once(" --> "))
            .context("字幕缺少时间戳")?;
        let from = timestamp(from).context("字幕开始时间无效")?;
        let to = timestamp(to).context("字幕结束时间无效")?;
        ensure!(
            previous <= from && from <= to && to <= *bounds.end(),
            "字幕时间顺序错误或超出允许范围"
        );
        ensure!(
            lines.any(|line| !line.trim().is_empty()),
            "字幕片段没有文字"
        );
        previous = from;
    }
    Ok(())
}

fn timestamp(text: &str) -> Option<u64> {
    let (time, milliseconds) = text.split_once(',')?;
    let (hours, rest) = time.split_once(':')?;
    let (minutes, seconds) = rest.split_once(':')?;
    let hours = hours.parse::<u64>().ok()?;
    let minutes = minutes.parse::<u64>().ok()?;
    let seconds = seconds.parse::<u64>().ok()?;
    let milliseconds = milliseconds.parse::<u64>().ok()?;
    if minutes >= 60 || seconds >= 60 || milliseconds >= 1000 {
        return None;
    }
    hours
        .checked_mul(60)?
        .checked_add(minutes)?
        .checked_mul(60)?
        .checked_add(seconds)?
        .checked_mul(1000)?
        .checked_add(milliseconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_explicit_missing_ffmpeg_components_allow_a_retry() {
        for diagnostic in [
            "[vist#0:0/ffv1 @ 0001] Decoding requested, but no decoder found for: ffv1",
            "Decoder (codec ffv1) not found for input stream #0:0",
            "Unknown encoder 'libx264'",
            "[AVFilterGraph @ 0002] No such filter: 'lut3d'",
            "Unknown input format: 'matroska'",
            "[AVFormatContext @ 0003] Requested output format 'framehash' is not known.",
            "[NULL @ 0004] Requested output format 'framehash' is not a suitable output format",
            "Unrecognized option 'hash'.",
            "Unrecognized option 'update'.",
        ] {
            assert!(missing_ffmpeg_component(diagnostic), "{diagnostic}");
        }
        for diagnostic in [
            "Error opening input: Invalid data found when processing input",
            "Stream map '0:V:0' matches no streams.",
            "[out#0/matroska @ 0001] Error writing trailer: No space left on device",
            "[avisynth @ 0002] Unable to open 'Unknown decoder mp4'",
            "pts (0) < dts (39) in stream 0",
        ] {
            assert!(!missing_ffmpeg_component(diagnostic), "{diagnostic}");
        }
    }

    #[test]
    fn cube_grid_is_normalized_for_ffmpeg_and_requires_exact_rows() -> Result<()> {
        let input = "DOMAIN_MIN 0 0 0\nTITLE \"Display\"\nDOMAIN_MAX 1 1 1\nLUT_3D_SIZE 2\n";
        let rows = "0.5 0.25 1\n".repeat(8);
        assert_eq!(
            normalized_cube(&format!("\u{feff}{input}{rows}"))?,
            format!("LUT_3D_SIZE 2\n{}", "5e-1 2.5e-1 1e0\n".repeat(8))
        );
        assert!(normalized_cube(&format!("{input}{rows}0 0 0\n")).is_err());
        assert!(normalized_cube(input).is_err());
        assert!(normalized_cube(&format!("{input}{}", rows.replace("0.5", "NaN"))).is_err());
        assert!(normalized_cube(&format!("{input}{}", rows.replace("0.5", "-1"))).is_err());
        assert!(
            normalized_cube(&format!(
                "{}{rows}",
                input.replace("DOMAIN_MAX 1 1 1", "DOMAIN_MAX 2 2 2")
            ))
            .is_err()
        );
        Ok(())
    }

    #[test]
    fn clip_checks_video_packet_timing_against_the_selection() -> Result<()> {
        let report = "#tb 0: 1/16000\n#media_type 0: video\n0, 0, 0, 1600, 80, 0x01\n0, 1600, 1600, 1600, 40, 0x02\n0, 3200, 3200, 1600, 40, 0x03, F=0x4\n";
        assert_eq!(verified_clip_duration(report, 205)?, 200);
        assert!(verified_clip_duration(report, 320).is_err());
        assert!(verified_clip_duration("#tb 0: 1/16000\n", 100).is_err());
        Ok(())
    }

    #[test]
    #[ignore = "requires FFmpeg with libx264 and AAC"]
    fn clip_preserves_audio_for_the_requested_duration() -> Result<()> {
        let ffmpeg = env::var("MOCON_FRAME_TEST_FFMPEG")?;
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("source.mp4");
        let cancel = AtomicBool::new(false);
        let mut fixture = Command::new(&ffmpeg);
        fixture
            .args([
                "-nostdin",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=black:size=160x90:rate=10:duration=3",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:sample_rate=48000:duration=3",
                "-c:v",
                "libx264",
                "-c:a",
                "aac",
            ])
            .arg(&source);
        run(
            &mut fixture,
            "创建剪辑样片",
            dir.path(),
            Duration::from_secs(15),
            &cancel,
        )?;
        let (bytes, video_ms) =
            trim_clip(dir.path(), Path::new(&ffmpeg), &source, 550, 2250, &cancel)?;
        assert!(video_ms.abs_diff(1700) <= 100, "{video_ms}");
        let movie = dir.path().join("checked.mp4");
        std::fs::write(&movie, bytes)?;
        let pcm = dir.path().join("checked.pcm");
        let mut decode = Command::new(ffmpeg);
        decode
            .args(["-nostdin", "-loglevel", "error", "-i"])
            .arg(movie)
            .args(["-map", "0:a:0", "-ac", "1", "-ar", "12000", "-f", "s16le"])
            .arg(&pcm);
        run(
            &mut decode,
            "核对剪辑音轨",
            dir.path(),
            Duration::from_secs(15),
            &cancel,
        )?;
        let audio_ms = pcm.metadata()?.len() * 1000 / 24_000;
        assert!(audio_ms.abs_diff(1700) <= 40, "{audio_ms}");
        Ok(())
    }

    #[test]
    fn validates_timed_subtitles_and_blocks_playlist_formats() -> Result<()> {
        let limit = (MAX_SECONDS + 1) * 1000;
        validate_subtitles(
            "1\n00:00:01,020 --> 00:00:02,600\n开场\n\n2\n00:00:02,600 --> 00:00:05,115\n第一项",
            0..=limit,
        )?;
        assert!(validate_subtitles("1\n00:00:02,000 --> 00:00:01,000\n开始", 0..=limit).is_err());
        assert!(validate_subtitles("1\n00:00:01,000 --> 00:20:10,000\n超时", 0..=limit).is_err());
        assert!(
            validate_subtitles("1\n00:00:00,040 --> 00:00:02,000\n起始静音", 20_000..=limit)
                .is_err()
        );
        validate_subtitles("1\n01:00:01,000 --> 01:00:02,000\n长视频", 0..=u64::MAX)?;
        assert!(Transcriber::supports(Path::new("sample.MP4")));
        assert!(!Transcriber::supports(Path::new("sample.m3u8")));
        let dir = tempfile::tempdir()?;
        let wave = dir.path().join("audio.wav");
        let mut file = b"RIFF\0\0\0\0WAVEJUNK\x03\0\0\0tag\0data".to_vec();
        file.extend(960u32.to_le_bytes());
        let data = file.len();
        file.resize(data + 960, 0);
        let length = (file.len() - 8) as u32;
        file[4..8].copy_from_slice(&length.to_le_bytes());
        std::fs::write(&wave, &file)?;
        assert!(pcm_bounds(&wave).is_err());
        file[data + 640] = 1;
        std::fs::write(&wave, &file)?;
        assert_eq!(pcm_bounds(&wave)?, 20..=40);
        file.pop();
        std::fs::write(&wave, &file)?;
        assert!(pcm_bounds(&wave).is_err());
        Ok(())
    }
}
