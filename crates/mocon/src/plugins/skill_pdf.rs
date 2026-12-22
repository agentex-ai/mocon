use super::{plugin_file, process};
use crate::run::{Attachment, Document, DocumentFormat, MAX_DOCUMENT_PREVIEW};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs,
    io::{Seek, Write},
    process::Command,
    time::{Duration, Instant},
};

pub(super) const SCRIPT: &[u8] =
    include_bytes!("../../../../prepared/skill-bridges/pdf/scripts/mocon_pdf.py");
pub(super) const REQUEST_SCRIPT: &[u8] =
    include_bytes!("../../../../prepared/skill-bridges/pdf/scripts/mocon_pdf_request.py");
pub(crate) const REQUEST: &str = "prepared_pdf_request";
pub(crate) const PAGES: &str = "prepared_pdf_pages";
pub(crate) const TEXT: &str = "prepared_pdf_text";
pub(crate) const MERGE: &str = "prepared_pdf_merge";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Bridge {
    Classic,
    Sentence,
}

pub(crate) fn direct_reply(prompt: &str) -> bool {
    let prompt = prompt.to_lowercase();
    ![
        "总结", "概括", "翻译", "提炼", "分析", "解释", "解读", "回答", "summari", "translat",
        "explain", "analy",
    ]
    .iter()
    .any(|word| prompt.contains(word))
}

pub(crate) fn display(value: &Value) -> String {
    if value["attachments"].is_array() {
        return "已合并所选 PDF，文件见本轮产物。".into();
    }
    let mut reply = if let Some(pages) = value["pages"].as_u64() {
        format!("共 {pages} 页。")
    } else if let Some(counts) = value["pages"].as_object() {
        counts
            .iter()
            .map(|(name, pages)| {
                let label: String = name
                    .chars()
                    .filter(|ch| !ch.is_control() && *ch != '`')
                    .collect();
                format!("- `{label}` · {pages} 页")
            })
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        String::new()
    };
    if let Some(text) = value["text"].as_str() {
        if !reply.is_empty() {
            reply.push_str("\n\n");
        }
        if text.trim().is_empty() {
            reply.push_str("所选页面没有可提取的文字。");
        } else {
            reply.push_str(
                &text
                    .trim_end_matches(['\r', '\n', '\u{c}'])
                    .lines()
                    .map(|line| format!("    {}", line.replace('\u{c}', "")))
                    .collect::<Vec<_>>()
                    .join("\n"),
            );
        }
    }
    reply
}

fn python(folder: &std::path::Path, script: &str) -> Command {
    let executable = std::env::var_os("MOCON_SKILL_PYTHON").unwrap_or_else(|| {
        if cfg!(windows) {
            "python.exe"
        } else {
            "python3"
        }
        .into()
    });
    let mut command = Command::new(executable);
    command
        .current_dir(folder)
        .args(["-I", "-X", "utf8"])
        .arg(folder.join(script));
    command
}

pub(crate) async fn run_request(
    prompt: &str,
    arguments: Value,
    files: &[Attachment],
    timeout: Duration,
) -> Result<(String, Option<Vec<u8>>)> {
    ensure!(
        arguments
            .as_object()
            .is_some_and(|object| object.is_empty()),
        "宿主已带入本轮原话"
    );
    ensure!(
        prompt.len() <= 16_384 && !prompt.trim().is_empty(),
        "PDF 请求无效"
    );
    let prompt = prompt.to_owned();
    let inputs = attachments(files)
        .into_iter()
        .map(|(index, document)| (index, files[index - 1].name.clone(), document.bytes.clone()))
        .collect::<Vec<_>>();
    ensure!(!inputs.is_empty(), "请添加本轮的 PDF 附件");
    tokio::task::spawn_blocking(move || {
        let folder = tempfile::tempdir()?;
        let directory = folder.path();
        fs::write(directory.join("mocon_pdf.py"), SCRIPT)?;
        fs::write(directory.join("mocon_pdf_request.py"), REQUEST_SCRIPT)?;
        let target = directory.join("merged.pdf");
        let mut command = python(directory, "mocon_pdf_request.py");
        command.arg("--output").arg(&target);
        let mut paths = Vec::with_capacity(inputs.len());
        for (index, label, bytes) in inputs {
            let path = directory.join(format!("{index}.pdf"));
            fs::write(&path, bytes)?;
            command
                .arg(format!("--label={label}"))
                .arg(format!("--number={index}"));
            paths.push(path);
        }
        command.args(paths);
        let mut input = tempfile::tempfile()?;
        input.write_all(prompt.as_bytes())?;
        input.rewind()?;
        let output = process::read(
            &mut command,
            &input,
            "PDF 请求",
            Instant::now() + timeout.min(Duration::from_secs(30)),
            48 * 1024,
        )?;
        ensure!(output.status.success(), "{}", output.stderr.trim());
        let value =
            serde_json::from_slice::<Value>(&output.bytes).context("PDF 桥接返回无效结果")?;
        let artifact = value
            .get("attachments")
            .map(|_| plugin_file(&target, MAX_DOCUMENT_PREVIEW))
            .transpose()?;
        Ok((value.to_string(), artifact))
    })
    .await?
}

pub(crate) fn attachments(files: &[Attachment]) -> Vec<(usize, &Document)> {
    files
        .iter()
        .enumerate()
        .filter_map(|(index, file)| {
            file.document
                .as_ref()
                .filter(|doc| doc.format == DocumentFormat::Pdf)
                .map(|doc| (index + 1, doc))
        })
        .collect()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Read {
    attachment: Option<usize>,
    pages: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Merge {
    order: Option<Vec<usize>>,
}

pub(crate) async fn run(
    tool: &str,
    arguments: Value,
    files: &[Attachment],
    timeout: Duration,
) -> Result<(String, Option<Vec<u8>>)> {
    let available = attachments(files);
    let merge = tool == MERGE;
    let (order, pages) = if merge {
        let request: Merge = serde_json::from_value(arguments)?;
        let order = request
            .order
            .unwrap_or_else(|| available.iter().map(|(index, _)| *index).collect());
        ensure!(
            order.len() >= 2
                && order.len() <= available.len()
                && order.iter().collect::<BTreeSet<_>>().len() == order.len(),
            "合并需要按顺序指定至少两份不同的 PDF 附件"
        );
        (order, None)
    } else {
        let request: Read = serde_json::from_value(arguments)?;
        ensure!(
            tool == TEXT || request.pages.is_none(),
            "查页数时请省略页码范围"
        );
        ensure!(
            request
                .pages
                .as_ref()
                .is_none_or(|pages| pages.len() <= 64 && !pages.chars().any(char::is_control)),
            "页码范围无效"
        );
        let attachment = request
            .attachment
            .or_else(|| match available.as_slice() {
                [(index, _)] => Some(*index),
                _ => None,
            })
            .context("请选择本轮的一份 PDF 附件")?;
        (vec![attachment], request.pages)
    };
    let inputs = order
        .iter()
        .map(|index| {
            available
                .iter()
                .find(|(number, _)| number == index)
                .map(|(_, document)| document.bytes.clone())
                .context("请选择本轮的 PDF 附件")
        })
        .collect::<Result<Vec<_>>>()?;
    let operation = match tool {
        PAGES => "pages",
        TEXT => "text",
        MERGE => "merge",
        _ => anyhow::bail!("未知 PDF 桥接操作"),
    };
    tokio::task::spawn_blocking(move || {
        let folder = tempfile::tempdir()?;
        let script = folder.path().join("bridge.py");
        fs::write(&script, SCRIPT)?;
        let mut command = python(folder.path(), "bridge.py");
        command.arg(operation);
        for (index, bytes) in inputs.iter().enumerate() {
            let path = folder.path().join(format!("{index}.pdf"));
            fs::write(&path, bytes)?;
            command.arg(path);
        }
        if let Some(pages) = pages {
            command.arg(format!("--pages={pages}"));
        }
        let target = folder.path().join("merged.pdf");
        if merge {
            command.arg("--output").arg(&target);
        }
        let output = process::read(
            &mut command,
            &tempfile::tempfile()?,
            "预制 PDF 桥接",
            Instant::now() + timeout.min(Duration::from_secs(30)),
            48 * 1024,
        )?;
        ensure!(
            output.status.success(),
            "PDF 桥接失败。请检查 Python、Poppler 或 pypdf。{}",
            output.stderr.trim()
        );
        if merge {
            let bytes = plugin_file(&target, MAX_DOCUMENT_PREVIEW)?;
            return Ok((
                json!({"name": "合并.pdf", "attachments": order}).to_string(),
                Some(bytes),
            ));
        }
        let value =
            serde_json::from_slice::<Value>(&output.bytes).context("PDF 桥接返回无效结果")?;
        let result = if operation == "pages" {
            json!({"pages": value})
        } else {
            json!({"text": value})
        };
        Ok((result.to_string(), None))
    })
    .await?
}
