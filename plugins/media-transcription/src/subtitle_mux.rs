use super::{MAX_SOURCE, run, seconds, subtitles, timestamp, video_command};
use anyhow::{Context, Result, ensure};
use std::{
    fs::{self, File},
    io::Read,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

const MAX_PACKET_REPORT: u64 = 32 * 1024 * 1024;

pub fn attach_subtitles(
    root: &Path,
    ffmpeg: &Path,
    media: &Path,
    captions: &Path,
    output: &Path,
    cancel: &AtomicBool,
) -> Result<()> {
    let media = media.canonicalize().context("找不到所选视频")?;
    let original = media.metadata()?;
    ensure!(
        captions
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("srt"))
            && captions
                .metadata()
                .with_context(|| format!("无法读取字幕文件「{}」", captions.display()))?
                .is_file(),
        "请选择一份 UTF-8 SRT 字幕文件"
    );
    let directory = tempfile::tempdir()?;
    let directory = directory.path();
    let before = packet_report(root, ffmpeg, &media, true, directory, cancel)?;
    let source_streams = streams(&before)?;
    let video_end = source_streams
        .iter()
        .filter(|stream| stream.kind == "video")
        .flat_map(|stream| &stream.packets)
        .map(|packet| packet.end)
        .max()
        .filter(|&end| end > 0)
        .context("无法核对画面时长")? as u64;
    // Shift every track together when the source has a negative presentation timestamp.
    // Matroska can clamp a negative AAC priming packet to zero.
    let offset = source_streams
        .iter()
        .flat_map(|stream| &stream.packets)
        .map(|packet| packet.start)
        .min()
        .unwrap_or_default()
        .min(0)
        .unsigned_abs();
    let source_captions = subtitles::read_srt(captions, 0..=video_end)
        .with_context(|| format!("无法按 {video_end} 毫秒的画面时长核对所选字幕"))?;
    let track = subtitles::track_count(root, ffmpeg, &media, directory, cancel)? + 1;
    let snapshot = directory.join("source.srt");
    fs::write(&snapshot, &source_captions)?;

    let mut mux = video_command(root, ffmpeg, &media, None)?;
    mux.args(["-y", "-copyts", "-start_at_zero", "-f", "srt", "-i"])
        .arg(&snapshot)
        .args([
            "-map",
            "0:v",
            "-map",
            "0:a?",
            "-map",
            "0:s?",
            "-map",
            "0:t?",
            "-map",
            "1:0",
            "-c",
            "copy",
            "-avoid_negative_ts",
            "disabled",
            "-output_ts_offset",
        ])
        .arg(seconds(offset))
        .arg("-fs")
        .arg((MAX_SOURCE + 1).to_string())
        .args(["-f", "matroska"])
        .arg(output);
    run(
        &mut mux,
        "添加字幕轨",
        directory,
        Duration::from_secs(90),
        cancel,
    )?;
    ensure!(
        output.metadata()?.len() <= MAX_SOURCE,
        "带字幕的视频超过 512 MiB"
    );

    let after = packet_report(root, ffmpeg, output, false, directory, cancel)?;
    let shift = verify_packets(&source_streams, &streams(&after)?)?;
    ensure!(
        subtitles::track_count(root, ffmpeg, output, directory, cancel)? == track,
        "副本的字幕轨数量不符"
    );
    let pasted = subtitles::read_track(root, ffmpeg, output, track, "copy", directory, cancel)?;
    verify_captions(&source_captions, &pasted, shift)?;
    let current = media.metadata()?;
    ensure!(
        current.len() == original.len() && current.modified().ok() == original.modified().ok(),
        "视频在封装时发生变化，请重新选择文件"
    );
    ensure!(!cancel.load(Ordering::Relaxed), "已停止添加字幕轨");
    Ok(())
}

fn packet_report(
    root: &Path,
    ffmpeg: &Path,
    media: &Path,
    normalize_source: bool,
    directory: &Path,
    cancel: &AtomicBool,
) -> Result<String> {
    let mut probe = video_command(root, ffmpeg, media, None)?;
    let path = directory.join("packets.framehash");
    probe.args(["-y", "-copyts"]);
    if normalize_source {
        probe.arg("-start_at_zero");
    }
    probe
        .args([
            "-map",
            "0:V",
            "-map",
            "0:a?",
            "-c",
            "copy",
            "-f",
            "framehash",
            "-hash",
            "sha256",
            "-avoid_negative_ts",
            "disabled",
            "-fs",
        ])
        .arg(MAX_PACKET_REPORT.to_string())
        .arg(&path);
    run(
        &mut probe,
        "核对视频和音轨",
        directory,
        Duration::from_secs(90),
        cancel,
    )?;
    let mut report = String::new();
    File::open(path)?
        .take(MAX_PACKET_REPORT)
        .read_to_string(&mut report)?;
    ensure!(
        (report.len() as u64) < MAX_PACKET_REPORT,
        "媒体核对报告超过 32 MiB"
    );
    Ok(report)
}

#[derive(Default)]
struct Stream<'a> {
    time_base: (i64, i64),
    kind: &'a str,
    codec: &'a str,
    packets: Vec<Packet<'a>>,
}

struct Packet<'a> {
    start: i64,
    end: i64,
    size: &'a str,
    hash: &'a str,
}

fn millis(ticks: i64, (numerator, denominator): (i64, i64)) -> Result<i64> {
    ensure!(numerator > 0 && denominator > 0, "媒体报告时间基准无效");
    let ticks = i128::from(ticks) * i128::from(numerator) * 1000;
    let divisor = i128::from(denominator);
    Ok(i64::try_from((ticks + divisor / 2).div_euclid(divisor))?)
}

fn streams(report: &str) -> Result<Vec<Stream<'_>>> {
    let mut streams: Vec<Stream<'_>> = Vec::new();
    for line in report.lines() {
        if let Some(header) = line.strip_prefix('#') {
            let Some((field, rest)) = header.split_once(' ') else {
                continue;
            };
            if !matches!(field, "tb" | "media_type" | "codec_id") {
                continue;
            }
            let (index, value) = rest.split_once(": ").context("媒体轨道报告无效")?;
            let index: usize = index.parse()?;
            ensure!(index <= streams.len(), "媒体轨道编号不连续");
            if index == streams.len() {
                streams.push(Stream::default());
            }
            let stream = &mut streams[index];
            match field {
                "tb" => {
                    let (n, d) = value.split_once('/').context("媒体报告缺少时间基准")?;
                    stream.time_base = (n.parse()?, d.parse()?);
                }
                "media_type" => stream.kind = value,
                _ => stream.codec = value,
            }
            continue;
        }
        let mut fields = line.split(',').map(str::trim);
        let index: usize = fields.next().context("媒体报告缺少轨道编号")?.parse()?;
        let stream = streams.get_mut(index).context("媒体报告引用了未知轨道")?;
        let pts: i64 = fields.nth(1).context("媒体报告缺少时间戳")?.parse()?;
        let duration: i64 = fields.next().context("媒体报告缺少时长")?.parse()?;
        let size = fields.next().context("媒体报告缺少数据大小")?;
        let hash = fields.next().context("媒体报告缺少数据摘要")?;
        ensure!(
            hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()),
            "媒体报告的数据摘要无效"
        );
        let start = millis(pts, stream.time_base)?;
        let end = millis(
            pts.checked_add(duration).context("媒体时长超出范围")?,
            stream.time_base,
        )?;
        stream.packets.push(Packet {
            start,
            end,
            size,
            hash,
        });
    }
    Ok(streams)
}

fn video_start(streams: &[Stream<'_>]) -> Result<i64> {
    streams
        .iter()
        .filter(|stream| stream.kind == "video")
        .flat_map(|stream| &stream.packets)
        .map(|packet| packet.start)
        .min()
        .context("媒体报告缺少可播放的画面")
}

fn verify_packets(before: &[Stream<'_>], after: &[Stream<'_>]) -> Result<i64> {
    let shift = video_start(after)?
        .checked_sub(video_start(before)?)
        .context("媒体时间偏移超出范围")?;
    ensure!(before.len() == after.len(), "副本的音视频轨数量不符");
    for (index, (source, copied)) in before.iter().zip(after).enumerate() {
        ensure!(
            source.kind == copied.kind
                && source.codec == copied.codec
                && source.packets.len() == copied.packets.len(),
            "副本的第 {} 条音视频轨或数据包数量不符",
            index + 1
        );
        ensure!(
            source
                .packets
                .iter()
                .zip(&copied.packets)
                .all(|(left, right)| {
                    left.size == right.size
                        && left.hash == right.hash
                        && left
                            .start
                            .checked_add(shift)
                            .is_some_and(|pts| pts.abs_diff(right.start) <= 1)
                }),
            "副本的第 {} 条音视频轨数据或时间戳发生变化",
            index + 1
        );
    }
    Ok(shift)
}

fn cue(cue: &str) -> Result<(i64, i64, &str)> {
    let (_, rest) = cue.split_once('\n').context("缺少字幕序号")?;
    let (time, text) = rest.split_once('\n').context("缺少字幕文字")?;
    let (start, end) = time.split_once(" --> ").context("缺少字幕时间戳")?;
    let start = i64::try_from(timestamp(start).context("字幕开始时间无效")?)?;
    let end = i64::try_from(timestamp(end).context("字幕结束时间无效")?)?;
    Ok((start, end, text))
}

fn verify_captions(source: &str, copied: &str, shift: i64) -> Result<()> {
    let source = source.trim().split("\n\n");
    let copied = copied.trim().split("\n\n");
    ensure!(
        source.clone().count() == copied.clone().count(),
        "副本的字幕条目数量不符"
    );
    for (expected, actual) in source.zip(copied) {
        let (start, end, text) = cue(expected)?;
        let (actual_start, actual_end, actual_text) = cue(actual)?;
        ensure!(
            start
                .checked_add(shift)
                .is_some_and(|start| start.abs_diff(actual_start) <= 1)
                && end
                    .checked_add(shift)
                    .is_some_and(|end| end.abs_diff(actual_end) <= 1)
                && text
                    .lines()
                    .map(str::trim)
                    .eq(actual_text.lines().map(str::trim)),
            "副本的字幕正文或相对画面的时间戳发生变化"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifies_packet_content_and_subtitles_against_a_common_clock_shift() -> Result<()> {
        let hash = "0a".repeat(32);
        let source = format!(
            "#tb 0: 1/1000\n#media_type 0: video\n#codec_id 0: h264\n#tb 1: 1/16000\n#media_type 1: audio\n#codec_id 1: aac\n0, 0, 0, 100, 40, {hash}\n1, -1024, -1024, 1024, 50, {hash}\n"
        );
        let output = format!(
            "#tb 0: 1/1000\n#media_type 0: video\n#codec_id 0: h264\n#tb 1: 1/1000\n#media_type 1: audio\n#codec_id 1: aac\n1, 0, 0, 64, 50, {hash}\n0, 64, 64, 100, 40, {hash}\n"
        );
        let source = streams(&source)?;
        assert_eq!(verify_packets(&source, &streams(&output)?)?, 64);
        assert!(verify_packets(&source, &streams(&output.replace("1, 0, 0", "1, 3, 3"))?).is_err());
        assert!(
            verify_packets(&source, &streams(&output.replace(&hash, &"ff".repeat(32)))?).is_err()
        );
        let subtitles = "2\n00:00:00,010 --> 00:00:00,090\n 字幕正文\n\n";
        let remuxed = "1\n00:00:00,074 --> 00:00:00,154\n字幕正文\n\n";
        verify_captions(subtitles, remuxed, 64)?;
        assert!(verify_captions(subtitles, remuxed, 0).is_err());
        assert!(verify_captions(subtitles, &remuxed.replace("正文", "改写"), 64).is_err());
        Ok(())
    }
}
