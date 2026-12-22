use super::native_file;
use crate::{
    run::{self, Artifact, Attachment, Turn},
    store::{History, MAX_LIBRARY_FILES},
};
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    time::Instant,
};

const NAME: &str = "mocon-library.html";
const MARKER: &str = "mocon-library-site-v1\n";
const TEMPLATE: &str = include_str!("../../../../plugins/library-site/page.html");
const MAX_TEXT: usize = 2 * 1024 * 1024;
const FOLDER_EXAMPLE: &str = "请输入「从文件夹「资料」创建名为「设备验收」的知识库网页」";

fn instruction_body(instruction: &str) -> &str {
    let instruction = instruction.trim();
    let instruction = instruction
        .strip_prefix('请')
        .unwrap_or(instruction)
        .trim_start();
    instruction
        .strip_prefix("帮我")
        .unwrap_or(instruction)
        .trim_start()
}

pub(crate) fn title(instruction: &str) -> Option<&str> {
    let instruction = instruction_body(instruction);
    if let Some(title) = instruction.strip_prefix("用附件创建名为").and_then(|text| {
        text.trim_end_matches(['。', '！', '.'])
            .strip_suffix("的知识库网页")
    }) {
        let title = title.trim();
        return title
            .strip_prefix('「')
            .and_then(|text| text.strip_suffix('」'))
            .or_else(|| {
                title
                    .strip_prefix('“')
                    .and_then(|text| text.strip_suffix('”'))
            });
    }
    let (command, title) = instruction
        .split_once(['：', ':'])
        .unwrap_or((instruction, ""));
    matches!(
        command.trim_end(),
        "创建知识库网页" | "把附件做成知识库网页" | "生成知识库网页"
    )
    .then(|| title.trim())
}

pub(crate) fn export_title(instruction: &str) -> Option<&str> {
    let (command, title) = instruction_body(instruction).split_once(['：', ':'])?;
    let title = title.trim();
    (command.trim_end() == "导出知识库网页").then(|| {
        title
            .strip_prefix('「')
            .and_then(|name| name.strip_suffix('」'))
            .unwrap_or(title)
    })
}

pub(crate) fn is_current_export(instruction: &str) -> bool {
    matches!(
        instruction_body(instruction)
            .trim_end_matches(['。', '！', '!'])
            .trim_end(),
        "导出当前知识库为网页" | "导出知识库网页"
    )
}

fn requested_title(instruction: &str) -> Result<&str> {
    ensure!(
        instruction.len() <= run::MAX_PROMPT,
        "知识库网页请求超过 16 KiB"
    );
    let title = title(instruction).context("请输入「创建知识库网页：设备验收」")?;
    validate_title(title)?;
    Ok(title)
}

fn validate_title(title: &str) -> Result<()> {
    ensure!(
        !title.trim().is_empty()
            && title.chars().count() <= 96
            && !title.chars().any(char::is_control),
        "网页标题需要 1–96 个可显示字符"
    );
    Ok(())
}

pub(super) fn source_files(files: &[Attachment]) -> Result<Vec<(&str, &str)>> {
    sources(files, run::MAX_ATTACHMENTS)
}

fn sources(files: &[Attachment], limit: usize) -> Result<Vec<(&str, &str)>> {
    ensure!(!files.is_empty(), "请添加至少一份有可检索正文的资料");
    let sources = files
        .iter()
        .map(|file| {
            let text = file
                .text()
                .with_context(|| format!("「{}」没有可检索的正文", file.name))?;
            Ok((file.name.as_str(), text))
        })
        .collect::<Result<Vec<_>>>()?;
    validate_sources(&sources, limit)?;
    Ok(sources)
}

fn validate_sources(sources: &[(&str, &str)], limit: usize) -> Result<()> {
    ensure!(
        (1..=limit).contains(&sources.len()),
        "请选择 1–{limit} 份资料"
    );
    ensure!(
        sources.iter().map(|(_, text)| text.len()).sum::<usize>() <= MAX_TEXT,
        "知识库网页的正文合计不能超过 2 MiB"
    );
    for (name, text) in sources {
        ensure!(!text.trim().is_empty(), "「{name}」没有可检索的正文");
    }
    Ok(())
}

fn render(title: &str, sources: &[(&str, &str)]) -> Result<String> {
    // JSON text stays inside its inert script element, even if a source contains HTML tags.
    let data = serde_json::to_string(&(title, sources))?.replace('<', "\\u003c");
    Ok(TEMPLATE.replacen("__MOCON_DATA__", &data, 1))
}

pub(crate) fn export_html(history: &History, task: i64) -> Result<String> {
    let (title, sources) = history.library_export_snapshot(task, MAX_TEXT)?;
    let sources: Vec<_> = sources
        .iter()
        .map(|(name, text)| (name.as_str(), text.as_str()))
        .collect();
    validate_title(&title)?;
    validate_sources(&sources, MAX_LIBRARY_FILES)?;
    render(&title, &sources)
}

pub(crate) fn save_library(history: &History, title: &str, directory: &Path) -> Result<PathBuf> {
    validate_title(title)?;
    let tasks = history.library_task_list()?;
    let mut matching = tasks.iter().filter(|task| task.title == title);
    let task = matching.next().context("找不到同名的已授权知识库")?;
    ensure!(
        matching.next().is_none(),
        "有多份同名知识库，请在资料库中选择要导出的任务"
    );
    let html = export_html(history, task.id)?;
    native_file::save_file(directory, "knowledge-site-", "html", html.as_bytes())
}

pub(super) fn generate(
    instruction: &str,
    files: &[Attachment],
    kind: &native_file::Kind,
) -> Result<Turn> {
    let started = Instant::now();
    let title = requested_title(instruction)?;
    source_files(files)?;
    Ok(completed(instruction, title, files, kind, started))
}

fn completed(
    instruction: &str,
    title: &str,
    files: &[Attachment],
    kind: &native_file::Kind,
    started: Instant,
) -> Turn {
    // ponytail: keep the original attachments once and render the portable file on demand.
    let mut turn = kind.finish(
        instruction,
        NAME,
        format!("{MARKER}{title}"),
        format!(
            "已创建「{title}」，可在网页中搜索 {} 份资料并回查原文行。",
            files.len()
        ),
        started,
    );
    turn.attachments = files.iter().map(|file| file.name.clone()).collect();
    turn
}

pub(crate) fn file_title(artifact: &Artifact) -> Option<&str> {
    if artifact.name != NAME {
        return None;
    }
    artifact.text_file()?.strip_prefix(MARKER)
}

pub(crate) fn file_html(
    title: &str,
    names: &[String],
    mut load: impl FnMut(usize, &str) -> Result<String>,
) -> Result<String> {
    validate_title(title)?;
    let texts = names
        .iter()
        .enumerate()
        .map(|(index, name)| load(index, name))
        .collect::<Result<Vec<_>>>()?;
    let sources: Vec<_> = names
        .iter()
        .zip(&texts)
        .map(|(name, text)| (name.as_str(), text.as_str()))
        .collect();
    validate_sources(&sources, MAX_LIBRARY_FILES)?;
    render(title, &sources)
}

pub(crate) fn save(instruction: &str, files: &[Attachment], directory: &Path) -> Result<PathBuf> {
    let html = render(requested_title(instruction)?, &source_files(files)?)?;
    native_file::save_file(directory, "knowledge-site-", "html", html.as_bytes())
}

pub(crate) fn save_folder(instruction: &str, directory: &Path) -> Result<PathBuf> {
    let (folder, title) = folder_request(instruction)?;
    let files = read_folder(&directory.join(folder))?;
    let html = render(title, &sources(&files, MAX_LIBRARY_FILES)?)?;
    native_file::save_file(directory, "knowledge-site-", "html", html.as_bytes())
}

#[cfg(feature = "desktop")]
pub(crate) fn is_folder_request(instruction: &str) -> bool {
    let instruction = instruction_body(instruction);
    instruction.starts_with("从文件夹「") && instruction.contains("的知识库网页")
}

#[cfg(feature = "desktop")]
pub(crate) fn folder_prompt(folder: &Path, title: &str) -> Result<String> {
    let folder = folder.to_str().context("资料文件夹路径需要 UTF-8")?;
    let prompt = format!("从文件夹「{folder}」创建名为「{title}」的知识库网页");
    folder_request(&prompt)?;
    Ok(prompt)
}

#[cfg(feature = "desktop")]
pub(crate) fn generate_folder(
    instruction: &str,
    kind: &native_file::Kind,
) -> Result<(Turn, Vec<Attachment>)> {
    let started = Instant::now();
    let (folder, title) = folder_request(instruction)?;
    ensure!(folder.is_absolute(), "请使用资料文件夹的绝对路径");
    let files = read_folder(folder)?;
    sources(&files, MAX_LIBRARY_FILES)?;
    let turn = completed(instruction, title, &files, kind, started);
    Ok((turn, files))
}

fn folder_request(instruction: &str) -> Result<(&Path, &str)> {
    ensure!(
        instruction.len() <= run::MAX_PROMPT,
        "知识库网页请求超过 16 KiB"
    );
    let (folder, action) = instruction_body(instruction)
        .strip_prefix("从文件夹「")
        .and_then(|text| text.split_once('」'))
        .context(FOLDER_EXAMPLE)?;
    let title = action
        .trim()
        .trim_end_matches(['。', '！', '!'])
        .trim_end()
        .strip_prefix("创建名为「")
        .and_then(|text| text.strip_suffix("」的知识库网页"))
        .context(FOLDER_EXAMPLE)?;
    ensure!(!title.contains(['「', '」']), "{FOLDER_EXAMPLE}");
    validate_title(title)?;
    ensure!(
        !folder.trim().is_empty()
            && !folder.contains('「')
            && !folder.chars().any(char::is_control),
        "请在引号内提供一个资料文件夹路径"
    );

    Ok((Path::new(folder), title))
}

fn read_folder(folder: &Path) -> Result<Vec<Attachment>> {
    let paths = run::library_folder_files(folder, |_| false)?;
    let root = folder.canonicalize()?;
    let mut remaining = MAX_TEXT;
    let mut documents = Vec::with_capacity(paths.len());
    for path in paths {
        let name = path
            .strip_prefix(folder)?
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "/");
        let source = path
            .canonicalize()
            .with_context(|| format!("无法读取「{name}」"))?;
        ensure!(
            source.starts_with(&root) && source.metadata()?.is_file(),
            "「{name}」须是所选文件夹中的普通文件"
        );
        let mut bytes = Vec::new();
        let size = fs::File::open(source)
            .and_then(|file| file.take(remaining as u64 + 1).read_to_end(&mut bytes))
            .with_context(|| format!("无法读取「{name}」的正文"))?;
        ensure!(size <= remaining, "知识库网页的正文合计不能超过 2 MiB");
        remaining -= size;
        documents.push(Attachment::from_bytes(name, bytes)?);
    }
    Ok(documents)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_site_keeps_relative_sources_and_publishes_only_a_complete_batch() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let folder = directory.path().join("现场 资料");
        for year in ["2025", "2026"] {
            fs::create_dir_all(folder.join(year))?;
            fs::write(
                folder.join(year).join("复检.TXT"),
                format!("正文 {year}\nSP-42"),
            )?;
        }
        for index in 0..5 {
            fs::write(folder.join(format!("班组-{index}.md")), "值班说明")?;
        }
        fs::create_dir(folder.join(".内部"))?;
        fs::write(folder.join(".内部/备忘.txt"), "内部备忘")?;
        fs::write(folder.join("截图.png"), "附带图片")?;

        let instruction = "请帮我从文件夹「现场 资料」创建名为「设备验收」的知识库网页。";
        let path = save_folder(instruction, directory.path())?;
        let html = fs::read_to_string(path)?;
        let data = html
            .split_once("<script id=\"data\" type=\"application/json\">")
            .and_then(|(_, rest)| rest.split_once("</script>"))
            .context("缺少网页资料")?
            .0;
        let (title, sources): (String, Vec<(String, String)>) = serde_json::from_str(data)?;
        assert_eq!(title, "设备验收");
        assert_eq!(sources.len(), 7);
        assert_eq!(
            sources[0],
            ("2025/复检.TXT".into(), "正文 2025\nSP-42".into())
        );
        assert_eq!(
            sources[1],
            ("2026/复检.TXT".into(), "正文 2026\nSP-42".into())
        );

        fs::write(folder.join("非法.txt"), [0xff])?;
        assert!(
            save_folder(instruction, directory.path())
                .unwrap_err()
                .to_string()
                .contains("非法.txt")
        );
        assert!(save_folder(&format!("{instruction}再发送给同事"), directory.path()).is_err());

        let oversized = directory.path().join("多字节");
        fs::create_dir(&oversized)?;
        fs::write(
            oversized.join("正文.txt"),
            format!("a{}", "文".repeat(MAX_TEXT / 3 + 1)),
        )?;
        let oversized_request = "从文件夹「多字节」创建名为「设备验收」的知识库网页";
        assert!(
            save_folder(oversized_request, directory.path())
                .unwrap_err()
                .to_string()
                .contains("2 MiB")
        );
        let html_files = fs::read_dir(directory.path())?
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "html"))
            .count();
        assert_eq!(html_files, 1);
        Ok(())
    }
}
