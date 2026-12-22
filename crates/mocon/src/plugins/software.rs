use anyhow::{Context, Result, ensure};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    io::{Cursor, Write},
};
use zip::{ZipWriter, write::SimpleFileOptions};

pub(crate) mod host;
pub(crate) mod state;

const MARKER: &str = "<!-- mocon-web-project-v1 -->\n";
const MAX_FILES: usize = 12;
const MAX_SOURCE: usize = 24 * 1024;

fn project_id<K: AsRef<str>>(files: &BTreeMap<K, String>) -> String {
    let mut digest = Sha256::new();
    for (path, text) in files {
        for component in [path.as_ref(), text.as_str()] {
            digest.update((component.len() as u64).to_be_bytes());
            digest.update(component.as_bytes());
        }
    }
    format!("{:x}", digest.finalize())
}

pub(crate) fn requested_project(prompt: &str) -> bool {
    matches!(
        project_command(prompt),
        Some("多文件网页" | "网页项目" | "创建网页平台" | "创建共享网页平台")
    )
}

pub(crate) fn requested_shared_project(prompt: &str) -> bool {
    project_command(prompt) == Some("创建共享网页平台")
}

pub(crate) fn requested_script(prompt: &str) -> bool {
    project_command(prompt).is_some_and(|command| command.eq_ignore_ascii_case("JavaScript 小程序"))
}

fn project_command(prompt: &str) -> Option<&str> {
    let (command, task) = prompt.split_once(['：', ':'])?;
    let command = command.trim();
    let command = command.strip_prefix('请').unwrap_or(command).trim_start();
    let command = command.strip_prefix("帮我").unwrap_or(command).trim_start();
    (!task.trim().is_empty()).then_some(command)
}

pub(crate) fn is_project(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, extension)| extension.eq_ignore_ascii_case("zip"))
}

pub(crate) fn is_script(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, extension)| extension.eq_ignore_ascii_case("js"))
}

pub(crate) fn saved_source<'a>(name: &str, content: &'a str) -> Option<&'a str> {
    is_project(name).then_some(())?;
    content.strip_prefix(MARKER)
}

pub(crate) fn saved_shared_project(name: &str, content: &str) -> bool {
    saved_source(name, content)
        .and_then(|source| files(source).ok())
        .is_some_and(|files| files.contains_key(state::FILE))
}

pub(crate) async fn verify_project(
    renderer: &web_query::Renderer,
    content: &mut String,
    acceptance: Option<&web_query::WebAcceptance<'_>>,
    shared: bool,
) -> Result<()> {
    let files = files(content)?;
    let has_state = files.contains_key(state::FILE);
    ensure!(
        !shared || has_state,
        "共享网页平台需要 mocon-state.json 和可用的共享数据读写"
    );
    if has_state {
        let profile = tempfile::tempdir()?;
        let site = host::LocalProject::start(
            &tokio::runtime::Handle::current(),
            files
                .into_iter()
                .map(|(path, text)| (path.to_owned(), text))
                .collect(),
            0,
            Some(profile.path()),
        )?;
        renderer
            .verify_local_project(&site.address, acceptance)
            .await
            .context("本机项目服务已由宿主启动。请依据浏览器反馈修正源码")?;
    } else {
        renderer.verify_project(&files, acceptance).await?;
    }
    // ponytail: persist the verified text once and build the small ZIP on download.
    content.insert_str(0, MARKER);
    Ok(())
}

fn valid_stem(stem: &str) -> bool {
    !stem.is_empty()
        && stem.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_')
        })
        && !matches!(stem, "con" | "prn" | "aux" | "nul")
        && !matches!(
            stem.as_bytes(),
            [b'c', b'o', b'm', b'1'..=b'9'] | [b'l', b'p', b't', b'1'..=b'9']
        )
}

fn valid_path(path: &str) -> bool {
    let Some((path, suffix)) = path.rsplit_once('.') else {
        return false;
    };
    path.len() <= 96
        && matches!(suffix, "html" | "css" | "js" | "mjs" | "json")
        && path.split('/').all(valid_stem)
}

pub(crate) fn source_from_files(input: &Value) -> Result<String> {
    let input = input.as_array().context("files 需要是项目文件数组")?;
    ensure!(
        (2..=MAX_FILES).contains(&input.len()),
        "项目须包含 2–{MAX_FILES} 个文件"
    );
    let mut project = BTreeMap::new();
    let mut size = 0;
    for file in input {
        ensure!(
            file.as_object().is_some_and(|object| object.len() == 2),
            "每个文件需要 path 和 content"
        );
        let path = file["path"].as_str().context("文件 path 需要是文本")?;
        let content = file["content"]
            .as_str()
            .context("文件 content 需要是文本")?;
        ensure!(valid_path(path), "项目文件路径无效：{path}");
        ensure!(!content.trim().is_empty(), "项目文件为空：{path}");
        ensure!(
            project.insert(path, content).is_none(),
            "项目文件路径重复：{path}"
        );
        size += content.len();
        ensure!(size <= MAX_SOURCE, "项目源码超过 24 KiB");
    }
    ensure!(
        project.contains_key("index.html"),
        "项目需要 index.html 作为入口"
    );

    // ponytail: keep the verified project representation readable by existing clients.
    let mut source = String::new();
    for (path, content) in project {
        let leading_ticks = content
            .lines()
            .map(|line| line.bytes().take_while(|&ch| ch == b'`').count());
        let fence = "`".repeat((leading_ticks.max().unwrap_or(0) + 1).max(3));
        source.push_str(&fence);
        source.push_str(path);
        source.push('\n');
        source.push_str(content);
        if !content.ends_with('\n') {
            source.push('\n');
        }
        source.push_str(&fence);
        source.push('\n');
    }
    ensure!(source.len() <= MAX_SOURCE, "项目源码超过 24 KiB");
    Ok(source)
}

fn files(source: &str) -> Result<BTreeMap<&str, String>> {
    ensure!(source.len() <= MAX_SOURCE, "项目源码超过 24 KiB");
    let mut lines = source.split_inclusive('\n');
    let mut files = BTreeMap::new();
    while let Some(header) = lines.find(|line| !line.trim().is_empty()) {
        let header = header.trim_end_matches(['\r', '\n']);
        let length = header.bytes().take_while(|&byte| byte == b'`').count();
        ensure!(length >= 3, "用代码围栏提交项目文件，并在首行填写相对路径");
        let (fence, path) = header.split_at(length);
        ensure!(valid_path(path), "项目文件路径无效：{path}");
        ensure!(files.len() < MAX_FILES, "项目最多包含 {MAX_FILES} 个文件");
        ensure!(!files.contains_key(path), "项目文件路径重复：{path}");
        let mut content = String::new();
        loop {
            let line = lines
                .next()
                .with_context(|| format!("缺少 {path} 的闭合围栏"))?;
            if line.trim_end_matches(['\r', '\n']) == fence {
                break;
            }
            content.push_str(line);
        }
        ensure!(!content.trim().is_empty(), "项目文件为空：{path}");
        files.insert(path, content);
    }
    ensure!(
        files.contains_key("index.html"),
        "项目需要 index.html 作为入口"
    );
    ensure!(files.len() >= 2, "项目至少需要两个文件");
    Ok(files)
}

pub(crate) fn archive(source: &str) -> Result<Vec<u8>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (path, content) in files(source)? {
        zip.start_file(path, options)?;
        zip.write_all(content.as_bytes())?;
    }
    Ok(zip.finish()?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn package_preserves_files_and_rejects_unsafe_or_incomplete_paths() -> Result<()> {
        let source = "```index.html\r\n<main>项目</main>\r\n```\n````assets/main.js\nconsole.log('```');\n````";
        let bytes = archive(source)?;
        assert_eq!(bytes, archive(source)?);
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
        for (name, expected) in [
            ("index.html", "<main>项目</main>\r\n"),
            ("assets/main.js", "console.log('```');\n"),
        ] {
            let mut text = String::new();
            zip.by_name(name)?.read_to_string(&mut text)?;
            assert_eq!(text, expected);
        }
        for invalid in ["../main.js", "assets\\main.js", "aux.js", "index.html"] {
            assert!(archive(&source.replace("assets/main.js", invalid)).is_err());
        }
        assert!(archive(source.trim_end_matches('`')).is_err());
        let structured = serde_json::json!([
            {"path":"assets/main.js","content":"const code = `\n```\n`;"},
            {"path":"index.html","content":"<main>项目</main>"}
        ]);
        let canonical = source_from_files(&structured)?;
        let mut reordered = structured.clone();
        reordered.as_array_mut().unwrap().reverse();
        assert_eq!(source_from_files(&reordered)?, canonical);
        assert_eq!(
            files(&canonical)?["assets/main.js"],
            "const code = `\n```\n`;\n"
        );
        for invalid in ["../main.js", "index.html", "main.js\n```index.html"] {
            let mut candidate = structured.clone();
            candidate[0]["path"] = invalid.into();
            assert!(source_from_files(&candidate).is_err());
        }
        Ok(())
    }
}
