use super::{clip_duration, program, run, seconds, video_command};
use anyhow::{Context, Result, ensure};
use std::{
    fmt::Write as _,
    fs::{self, File},
    io::Read as _,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::AtomicBool,
    time::Duration,
};

pub const EDIT_RATE: u64 = 25;
const FRAME_MS: u64 = 1000 / EDIT_RATE;
const MAX_OUTPUT: u64 = 128 * 1024 * 1024;

pub fn assemble_clips(
    plugin: &Path,
    ffmpeg: &Path,
    cuts: &[(PathBuf, u64, u64)],
    portrait: bool,
    work: &Path,
    output: &Path,
) -> Result<Vec<(String, u64)>> {
    ensure!((2..=8).contains(&cuts.len()), "短剧需要 2–8 个视频选区");
    let durations = cuts
        .iter()
        .enumerate()
        .map(|(index, (_, start, end))| {
            end.checked_sub(*start)
                .filter(|duration| (FRAME_MS..=60_000).contains(duration))
                .with_context(|| format!("第 {} 段选区须为 40 毫秒至 60 秒", index + 1))
        })
        .collect::<Result<Vec<_>>>()?;
    ensure!(
        durations.iter().sum::<u64>() <= 120_000,
        "短剧选区总时长至多 120 秒"
    );
    let ffmpeg = program(plugin, ffmpeg.to_owned())?;
    let cancel = AtomicBool::new(false);
    let (width, height) = if portrait { (720, 1280) } else { (1280, 720) };
    let filter = format!(
        "scale=w='max(2,trunc(min({width},{height}*dar)/2)*2)':h='max(2,trunc(min({height},{width}/dar)/2)*2)',setsar=1,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2,fps={EDIT_RATE}"
    );
    fs::create_dir(output.join("media"))?;
    let mut parts = Vec::with_capacity(cuts.len());
    let mut concat = String::from("ffconcat version 1.0\n");

    for (index, ((source, start, _), duration)) in cuts.iter().zip(durations).enumerate() {
        let duration_ms = ((duration + FRAME_MS / 2) / FRAME_MS) * FRAME_MS;
        let scratch = tempfile::tempdir_in(work)?;
        let raw = scratch.path().join("raw.mov");
        // Put a silent stream last. The remux selects the first track whether the source had audio or not.
        let mut encode = video_command(plugin, &ffmpeg, source, Some(*start))?;
        encode
            .args(["-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo", "-t"])
            .arg(seconds(duration_ms))
            .args([
                "-map",
                "0:V:0",
                "-map",
                "0:a:0?",
                "-map",
                "1:a:0",
                "-map_metadata",
                "-1",
                "-map_chapters",
                "-1",
                "-vf",
            ])
            .arg(&filter)
            .args([
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
                "-preset",
                "veryfast",
                "-crf",
                "20",
                "-bf",
                "0",
                "-threads",
                "2",
                "-video_track_timescale",
                "25000",
                "-af",
                "aresample=48000:first_pts=0,apad",
                "-c:a",
                "pcm_s16le",
                "-ar",
                "48000",
                "-ac",
                "2",
                "-fs",
            ])
            .arg((MAX_OUTPUT / 2).to_string())
            .arg(&raw);
        run(
            &mut encode,
            &format!("剪辑第 {} 段", index + 1),
            scratch.path(),
            Duration::from_secs(120),
            &cancel,
        )?;
        ensure!(
            raw.metadata()?.len() < MAX_OUTPUT / 2,
            "剪辑片段超过输出预算"
        );
        let actual = clip_duration(
            ffmpeg.as_os_str(),
            &raw,
            scratch.path(),
            duration_ms,
            &cancel,
        )?;
        ensure!(actual % FRAME_MS == 0, "剪辑片段没有对齐到帧");

        // ponytail: package selected ranges. Include the original footage if edits need longer handles.
        let relative = format!("media/scene-{:02}.mov", index + 1);
        let mut remux = Command::new(&ffmpeg);
        remux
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
            .arg(&raw)
            .args(["-map", "0:v:0", "-map", "0:a:0", "-t"])
            .arg(seconds(actual))
            .args(["-c", "copy", "-video_track_timescale", "25000"])
            .arg(output.join(&relative));
        run(
            &mut remux,
            "整理剪辑素材",
            scratch.path(),
            Duration::from_secs(20),
            &cancel,
        )?;
        writeln!(concat, "file '{relative}'\nduration {}", seconds(actual))?;
        parts.push((relative, actual / FRAME_MS));
    }

    let list = output.join("parts.ffconcat");
    fs::write(&list, concat)?;
    let movie = output.join("episode.mp4");
    let expected = parts.iter().map(|(_, frames)| frames).sum::<u64>() * FRAME_MS;
    let mut join = Command::new(&ffmpeg);
    // Older Windows FFmpeg resolves entries against its working directory for drive-letter paths.
    join.current_dir(output)
        .args([
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-xerror",
            "-protocol_whitelist",
            "file",
            "-f",
            "concat",
            "-safe",
            "1",
            "-i",
            "parts.ffconcat",
        ])
        .args([
            "-map",
            "0:v:0",
            "-map",
            "0:a:0",
            "-c:v",
            "copy",
            "-c:a",
            "aac",
            "-b:a",
            "160k",
            "-af",
            "aresample=async=1:first_pts=0",
            "-t",
        ])
        .arg(seconds(expected))
        .args(["-movflags", "+faststart", "-fs"])
        .arg(MAX_OUTPUT.to_string())
        .arg("episode.mp4");
    run(
        &mut join,
        "合成短剧",
        work,
        Duration::from_secs(60),
        &cancel,
    )?;
    ensure!(movie.metadata()?.len() < MAX_OUTPUT, "短剧超过输出预算");
    let actual = clip_duration(ffmpeg.as_os_str(), &movie, work, expected, &cancel)?;
    let mut header = [0; 8];
    File::open(movie)?.read_exact(&mut header)?;
    ensure!(
        actual == expected && &header[4..8] == b"ftyp",
        "成片与剪辑时间线不一致"
    );
    fs::remove_file(list)?;
    Ok(parts)
}
