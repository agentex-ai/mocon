use super::local_video::{clip_request, installed_workflow, instruction_body};
use anyhow::{Context, Result, bail, ensure};
use media_transcription::{EDIT_RATE, assemble_clips};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

const EXAMPLE: &str =
    "请首行写“拼接竖屏短剧「片名」”，后续每行写一个选区，如“剪辑视频「素材.mp4」从 0 秒到 2 秒”";

struct Request<'a> {
    title: &'a str,
    portrait: bool,
    cuts: Vec<(PathBuf, u64, u64)>,
}

fn parse<'a>(instruction: &'a str, directory: &Path) -> Result<Request<'a>> {
    ensure!(
        instruction.len() <= crate::run::MAX_PROMPT,
        "短剧请求超过 16 KiB"
    );
    let mut lines = instruction_body(instruction).lines();
    let header = lines.next().context(EXAMPLE)?.trim_end();
    let (portrait, name) = if let Some(name) = header.strip_prefix("拼接横屏短剧") {
        (false, name)
    } else if let Some(name) = header
        .strip_prefix("拼接竖屏短剧")
        .or_else(|| header.strip_prefix("拼接短剧"))
    {
        (true, name)
    } else {
        bail!("{EXAMPLE}");
    };
    let title = name
        .trim()
        .trim_end_matches(['：', ':'])
        .trim_end()
        .strip_prefix('「')
        .and_then(|name| name.strip_suffix('」'))
        .map(str::trim)
        .filter(|name| {
            !name.is_empty() && !name.contains(['「', '」']) && !name.chars().any(char::is_control)
        })
        .context(EXAMPLE)?;
    let cuts = lines
        .filter(|line| !line.trim().is_empty())
        .enumerate()
        .map(|(index, line)| {
            let (source, start, end) =
                clip_request(line).with_context(|| format!("第 {} 个视频选区无效", index + 1))?;
            Ok((directory.join(source), start, end))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Request {
        title,
        portrait,
        cuts,
    })
}

fn timeline(title: &str, parts: &[(String, u64)]) -> Value {
    let time = |value| json!({"OTIO_SCHEMA": "RationalTime.1", "value": value, "rate": EDIT_RATE});
    let clips: Vec<_> = parts
        .iter()
        .enumerate()
        .map(|(index, (media, frames))| {
            let range = json!({
                "OTIO_SCHEMA": "TimeRange.1",
                "start_time": time(0),
                "duration": time(*frames),
            });
            json!({
                "OTIO_SCHEMA": "Clip.1",
                "name": format!("场次 {}", index + 1),
                "source_range": range,
                "media_reference": {
                    "OTIO_SCHEMA": "ExternalReference.1",
                    "target_url": media,
                    "available_range": range,
                },
            })
        })
        .collect();
    let track =
        |kind| json!({"OTIO_SCHEMA": "Track.1", "kind": kind, "name": kind, "children": clips});
    json!({
        "OTIO_SCHEMA": "Timeline.1",
        "name": title,
        "tracks": {
            "OTIO_SCHEMA": "Stack.1",
            "children": [track("Video"), track("Audio")],
        },
    })
}

pub(crate) fn save(instruction: &str, plugins: &Path, directory: &Path) -> Result<PathBuf> {
    let request = parse(instruction, directory)?;
    let installed = super::load(plugins);
    let workflow = installed_workflow(&installed)?;
    let backend = workflow
        .video
        .as_ref()
        .context("本机视频插件缺少 FFmpeg 配置")?;
    let root = plugins.join(&workflow.id);
    // ponytail: a retry rebuilds the short film in a fresh staging directory. Reuse verified
    // cuts if retrying long projects becomes costly.
    let (staging, export, parts) = backend.with_ffmpeg(backend.ffmpeg(), |ffmpeg| {
        let staging = tempfile::Builder::new()
            .prefix("short-film-")
            .rand_bytes(12)
            .suffix(".tmp")
            .tempdir_in(directory)?;
        let export = staging.path().join("export");
        fs::create_dir(&export)?;
        let parts = assemble_clips(
            &root,
            ffmpeg,
            &request.cuts,
            request.portrait,
            staging.path(),
            &export,
        )?;
        Ok((staging, export, parts))
    })?;
    fs::write(
        export.join("timeline.otio"),
        serde_json::to_vec_pretty(&timeline(request.title, &parts))?,
    )?;
    let output = staging.path().with_extension("");
    ensure!(!output.try_exists()?, "短剧输出目录已存在");
    fs::rename(export, &output).context("无法发布短剧成片和剪辑工程")?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_and_timeline_preserve_order_and_duration() -> Result<()> {
        let prompt = "请帮我拼接横屏短剧「夜班电台」：\r\n剪辑视频「场 次一.mov」从 1 秒到 3 秒\r\n\r\n剪辑视频「场次二.mp4」从 00:03.200 到 4 秒";
        let directory = Path::new("footage");
        let request = parse(prompt, directory)?;
        assert_eq!(request.title, "夜班电台");
        assert!(!request.portrait);
        assert_eq!(
            request.cuts,
            [
                (directory.join("场 次一.mov"), 1000, 3000),
                (directory.join("场次二.mp4"), 3200, 4000),
            ]
        );
        assert!(parse(&format!("{prompt}\n再发到网上"), directory).is_err());
        let project = timeline(
            request.title,
            &[
                ("media/scene-01.mov".into(), 50),
                ("media/scene-02.mov".into(), 20),
            ],
        );
        let tracks = project["tracks"]["children"].as_array().unwrap();
        assert_eq!(tracks[0]["kind"], "Video");
        assert_eq!(tracks[1]["kind"], "Audio");
        assert_eq!(tracks[0]["children"], tracks[1]["children"]);
        assert_eq!(
            tracks[0]["children"][1]["source_range"]["duration"]["value"],
            20
        );
        assert_eq!(
            tracks[0]["children"][1]["media_reference"]["target_url"],
            "media/scene-02.mov"
        );
        Ok(())
    }
}
