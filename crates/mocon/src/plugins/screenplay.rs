use crate::run::Artifact;
use anyhow::{Context, Result, ensure};
use std::path::Path;

pub(crate) const EXTENSION: &str = "fountain";

pub(crate) fn file_content(artifact: &Artifact) -> Option<&str> {
    is_script(&artifact.name).then_some(())?;
    artifact.text_file()
}

fn is_script(name: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case(EXTENSION))
}

fn scene_heading(line: &str) -> bool {
    if let Some(title) = line.strip_prefix('.') {
        return title.chars().next().is_some_and(char::is_alphanumeric);
    }
    let line = line.to_ascii_uppercase();
    ["INT./EXT", "INT/EXT", "I/E", "INT", "EXT", "EST"]
        .iter()
        .find_map(|prefix| line.strip_prefix(prefix)?.strip_prefix(['.', ' ']))
        .is_some_and(|title| !title.trim().is_empty())
}

fn visible(text: &str) -> Result<String> {
    // Keep source line numbers so a format error points to the submitted text.
    let mut tail = text;
    let mut readable = String::with_capacity(text.len());
    while let Some(start) = tail
        .as_bytes()
        .windows(2)
        .position(|pair| pair == b"/*" || pair == b"[[")
    {
        let close = if &tail[start..start + 2] == "/*" {
            "*/"
        } else {
            "]]"
        };
        let (hidden, rest) = tail[start + 2..]
            .split_once(close)
            .context("剧本含未闭合的注释")?;
        readable.push_str(&tail[..start]);
        readable.push(' ');
        readable.extend(hidden.chars().filter(|&ch| ch == '\n'));
        tail = rest;
    }
    readable.push_str(tail);
    Ok(readable)
}

pub(crate) fn validate(name: &str, text: &str) -> Result<usize> {
    ensure!(is_script(name), "剧本文件名须以 .fountain 结尾");
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let opening = text.trim_start();
    ensure!(
        !opening.starts_with("```") && !opening.starts_with("~~~"),
        "请直接提交 Fountain 正文"
    );
    ensure!(
        text.chars()
            .all(|ch| !ch.is_control() || matches!(ch, '\r' | '\n' | '\t')),
        "剧本含无效控制字符"
    );
    let readable = visible(text)?;
    let lines: Vec<_> = readable.lines().enumerate().collect();
    let mut scenes = 0;
    let mut current_scene = None;
    let mut has_content = false;
    for block in lines
        .split(|(_, line)| line.trim().is_empty())
        .filter(|block| !block.is_empty())
    {
        let (index, first) = block[0];
        if scene_heading(first) {
            let line = index + 1;
            ensure!(block.len() == 1, "第 {line} 行场景标题后需要空一行");
            if let Some(previous) = current_scene {
                ensure!(has_content, "第 {previous} 行的场景需要动作或对白");
            }
            scenes += 1;
            current_scene = Some(line);
            has_content = false;
        } else if current_scene.is_some() {
            if let Some(character) = first.strip_prefix('@') {
                let line = index + 1;
                ensure!(
                    !character.trim().is_empty()
                        && block[1..].iter().any(|(_, text)| {
                            let line = text.trim();
                            !(line.starts_with('(') && line.ends_with(')'))
                        }),
                    "第 {line} 行的角色名后需要紧接对白"
                );
                has_content = true;
            } else if !first.starts_with(['#', '='])
                && !(first.starts_with('>') && !first.trim_end().ends_with('<'))
                && !first.trim_end().ends_with("TO:")
                && block
                    .iter()
                    .any(|(_, line)| !line.trim_start_matches('!').trim().is_empty())
            {
                has_content = true;
            }
        }
    }
    let last = current_scene.context("剧本需要独立场景标题，例如「INT. 档案室 - 夜」")?;
    ensure!(has_content, "第 {last} 行的场景需要动作或对白");
    Ok(scenes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screenplay_requires_visible_scenes_with_story_content() -> Result<()> {
        let script = "Title: 夜班电台\r\n\r\n.内景 旧电台 - 夜\r\n\r\n@林舟\r\n(低声)\r\n终于接通了。\r\n\r\nEXT. 街口 - 黎明\r\n\r\n一盏路灯熄灭。";
        assert_eq!(validate("夜班.FOUNTAIN", script)?, 2);
        for invalid in [
            "这是一个普通段落。",
            "/*\nINT. 电台 - 夜\n\n一盏灯闪烁。\n*/",
            "INT. 电台 - 夜\n动作紧贴场景标题。\n",
            "INT. 电台 - 夜\n\n===\n",
            "INT. 电台 - 夜\n\n@林舟\n(低声)\n",
            "```fountain\n\nINT. 电台 - 夜\n\n灯灭。\n```",
        ] {
            assert!(validate("夜班.fountain", invalid).is_err(), "{invalid}");
        }
        assert!(validate("夜班.md", script).is_err());
        Ok(())
    }
}
