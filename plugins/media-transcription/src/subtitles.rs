use super::{MAX_SUBTITLES, run, validate_subtitles, video_command};
use anyhow::{Context, Result, bail, ensure};
use std::{
    fs::File, io::Read, ops::RangeInclusive, path::Path, sync::atomic::AtomicBool, time::Duration,
};

#[derive(Clone, Copy)]
pub enum SubtitleSelection<'a> {
    Single,
    Number(usize),
    Language(&'a str),
}

pub fn extract_subtitles(
    root: &Path,
    ffmpeg: &Path,
    media: &Path,
    selection: SubtitleSelection<'_>,
    cancel: &AtomicBool,
) -> Result<(usize, String)> {
    let media = media.canonicalize().context("找不到所选视频")?;
    let original = media.metadata()?;
    let directory = tempfile::tempdir()?;
    let directory = directory.path();
    let report = track_report(root, ffmpeg, &media, directory, cancel)?;
    let track = select_track(&report, selection)?;
    let text = read_track(root, ffmpeg, &media, track, "srt", directory, cancel)?;
    let current = media.metadata()?;
    ensure!(
        current.len() == original.len() && current.modified().ok() == original.modified().ok(),
        "视频在导出时发生变化，请重新选择文件"
    );
    Ok((track, text))
}

pub(super) fn track_count(
    root: &Path,
    ffmpeg: &Path,
    media: &Path,
    directory: &Path,
    cancel: &AtomicBool,
) -> Result<usize> {
    Ok(track_tags(&track_report(root, ffmpeg, media, directory, cancel)?)?.len())
}

fn track_report(
    root: &Path,
    ffmpeg: &Path,
    media: &Path,
    directory: &Path,
    cancel: &AtomicBool,
) -> Result<String> {
    let mut probe = video_command(root, ffmpeg, media, None)?;
    let report = directory.join("subtitle-tracks.ffmeta");
    probe
        .args([
            "-y",
            "-map",
            "0:V:0",
            "-map",
            "0:s?",
            "-map_chapters",
            "-1",
            "-c",
            "copy",
            "-t",
            "0",
            "-f",
            "ffmetadata",
        ])
        .arg(&report);
    run(
        &mut probe,
        "读取视频字幕轨",
        directory,
        Duration::from_secs(20),
        cancel,
    )?;
    read_utf8(&report, "字幕轨清单")
}

pub(super) fn read_track(
    root: &Path,
    ffmpeg: &Path,
    media: &Path,
    track: usize,
    codec: &str,
    directory: &Path,
    cancel: &AtomicBool,
) -> Result<String> {
    let output = directory.join("captions.srt");
    let mut decode = video_command(root, ffmpeg, media, None)?;
    decode
        // Keep the source timestamps when the selected subtitle starts later than the video.
        .arg("-copyts")
        .arg("-map")
        .arg(format!("0:s:{}", track - 1))
        .args([
            "-map_metadata",
            "-1",
            "-map_chapters",
            "-1",
            "-c:s",
            codec,
            "-avoid_negative_ts",
            "disabled",
            "-fs",
        ])
        .arg((MAX_SUBTITLES + 1).to_string())
        .args(["-f", "srt"])
        .arg(&output);
    if let Err(error) = run(
        &mut decode,
        "导出视频字幕",
        directory,
        Duration::from_secs(60),
        cancel,
    ) {
        if error
            .to_string()
            .contains("text to text or bitmap to bitmap")
        {
            bail!("第 {track} 条是图像字幕轨，文字 SRT 需要先识别图像中的文字");
        }
        return Err(error);
    }
    read_srt(&output, 0..=u64::MAX)
}

pub(super) fn read_srt(path: &Path, bounds: RangeInclusive<u64>) -> Result<String> {
    let text = read_utf8(path, "字幕")?
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n");
    validate_subtitles(&text, bounds)?;
    Ok(text)
}

fn read_utf8(path: &Path, label: &str) -> Result<String> {
    let mut bytes = Vec::new();
    File::open(path)
        .with_context(|| format!("未生成{label}"))?
        .take(MAX_SUBTITLES + 1)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= MAX_SUBTITLES, "{label}超过 1 MiB");
    String::from_utf8(bytes).with_context(|| format!("{label}需要 UTF-8 编码"))
}

#[derive(Default)]
struct Tags<'a> {
    language: &'a str,
    title: &'a str,
}

fn track_tags(report: &str) -> Result<Vec<Tags<'_>>> {
    let mut lines = report.lines();
    ensure!(lines.next() == Some(";FFMETADATA1"), "未能识别字幕轨清单");
    let mut streams: Vec<Tags<'_>> = Vec::new();
    let mut continued = false;
    for line in lines {
        // FFmetadata escapes literal newlines with a backslash, including inside track titles.
        let escapes = line.bytes().rev().take_while(|&byte| byte == b'\\').count();
        let in_value = std::mem::replace(&mut continued, escapes % 2 == 1);
        if in_value || continued {
            continue;
        }
        if line == "[STREAM]" {
            streams.push(Tags::default());
        } else if let Some(tags) = streams.last_mut()
            && let Some((key, value)) = line.split_once('=')
        {
            match key {
                "language" => tags.language = value,
                "title" => tags.title = value,
                _ => {}
            }
        }
    }
    // The probe maps the first video stream followed by every subtitle stream, in source order.
    ensure!(!streams.is_empty(), "未能读取源视频的轨道");
    streams.remove(0);
    Ok(streams)
}

fn select_track(report: &str, selection: SubtitleSelection<'_>) -> Result<usize> {
    let tracks = track_tags(report)?;
    ensure!(!tracks.is_empty(), "此视频没有内嵌字幕轨");
    let mut matches = tracks.iter().enumerate().filter_map(|(index, tags)| {
        let number = index + 1;
        let matched = match &selection {
            SubtitleSelection::Single => true,
            SubtitleSelection::Number(requested) => number == *requested,
            SubtitleSelection::Language(requested) => matches_language(tags.language, requested),
        };
        matched.then_some(number)
    });
    let first = matches.next();
    if let Some(track) = first
        && matches.next().is_none()
    {
        return Ok(track);
    }
    let choices = tracks
        .iter()
        .take(12)
        .enumerate()
        .map(|(index, tags)| {
            let visible = |text: &str| {
                text.chars()
                    .filter(|ch| !ch.is_control())
                    .take(48)
                    .collect::<String>()
            };
            let language = if tags.language.is_empty() {
                "未标注语言".into()
            } else {
                visible(tags.language)
            };
            let title = if tags.title.is_empty() {
                String::new()
            } else {
                format!(" {}", visible(tags.title))
            };
            format!("第 {} 条（{language}{title}）", index + 1)
        })
        .collect::<Vec<_>>()
        .join("、");
    let reason = if first.is_some() {
        "有多条字幕轨符合请求"
    } else {
        "找不到指定的字幕轨"
    };
    bail!(
        "{reason}。请按序号指定，可用字幕轨共 {} 条。{choices}",
        tracks.len()
    )
}

fn matches_language(actual: &str, requested: &str) -> bool {
    let equivalent = |language: &str| match language {
        "zh" | "zho" | "chi" => "zh",
        "en" | "eng" => "en",
        "ja" | "jpn" => "ja",
        "ko" | "kor" => "ko",
        _ => "",
    };
    let actual = actual.trim().to_ascii_lowercase();
    let requested = requested.to_ascii_lowercase();
    let base = actual.split('-').next().unwrap_or_default();
    actual == requested
        || (!equivalent(&requested).is_empty() && equivalent(base) == equivalent(&requested))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracks_require_a_unique_match_and_ignore_fake_sections_in_metadata() -> Result<()> {
        let report = ";FFMETADATA1\n[STREAM]\n[STREAM]\nlanguage=zho\ntitle=Name\\\n[STREAM]\n[STREAM]\nlanguage=eng\n";
        assert!(select_track(report, SubtitleSelection::Single).is_err());
        assert_eq!(select_track(report, SubtitleSelection::Language("zh"))?, 1);
        assert_eq!(select_track(report, SubtitleSelection::Number(2))?, 2);
        assert!(select_track(report, SubtitleSelection::Number(3)).is_err());
        assert!(select_track(report, SubtitleSelection::Language("ja")).is_err());
        assert!(
            select_track(
                &format!("{report}[STREAM]\nlanguage=chi\n"),
                SubtitleSelection::Language("zh")
            )
            .is_err()
        );
        Ok(())
    }
}
