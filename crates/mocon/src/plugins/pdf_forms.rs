use super::{
    native_file,
    office::{
        self,
        template::{edit_clauses, quoted},
    },
    process,
};
use crate::run::{
    Artifact, Attachment, Document, DocumentFormat, MAX_DOCUMENT_PREVIEW, MAX_PROMPT, Turn,
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fmt::Write as _,
    io::{Seek, Write},
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

pub(crate) const TOOL: &str = "fill_pdf_form";
pub(crate) const FIELD_CATALOG: &str = "pdf-form-fields.txt";
const SCRIPT: &str = include_str!("pdf_forms.mjs");
const TIMEOUT: Duration = Duration::from_secs(25);
const EXAMPLE: &str = "请输入『填写「公司」为「青墨」』『勾选「已确认」』或『选择「方案」为「标准版」』。也可输入「列出表单字段」";

pub(crate) fn direct_instruction(text: &str) -> Option<&str> {
    let (command, instruction) = text.trim().split_once(['：', ':'])?;
    let command = command.trim();
    let command = command.strip_prefix('请').unwrap_or(command).trim_start();
    (command.eq_ignore_ascii_case("PDF 表单") || command.eq_ignore_ascii_case("PDF表单"))
        .then_some(instruction.trim())
}

#[derive(Clone, Hash)]
pub(crate) struct Backend {
    directory: PathBuf,
    node: PathBuf,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Request {
    pub(crate) fields: Option<serde_json::Map<String, Value>>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "action", content = "value", rename_all = "snake_case")]
enum Edit {
    Text(String),
    Checkbox(bool),
    Choice(Vec<String>),
}

#[derive(Clone, Copy)]
enum Operation {
    Catalog,
    Fill,
    DirectFill,
}

fn instructions(text: &str) -> Result<Option<BTreeMap<String, Edit>>> {
    ensure!(text.len() <= MAX_PROMPT, "PDF 表单请求超过 16 KiB");
    let text = text.trim();
    let text = text.strip_prefix('请').unwrap_or(text).trim_start();
    let text = text.strip_prefix("帮我").unwrap_or(text).trim_start();
    let text = text.trim_end_matches(['。', '！', '!']).trim_end();
    if matches!(text, "列出表单字段" | "查看表单字段" | "列出 PDF 表单字段") {
        return Ok(None);
    }
    let mut edits = BTreeMap::new();
    for clause in edit_clauses(text) {
        let (name, edit) = parse_edit(clause.trim()).map_err(|error| {
            anyhow::anyhow!("第 {} 项 PDF 表单操作无效。{error}", edits.len() + 1)
        })?;
        ensure!(
            !name.trim().is_empty() && !name.chars().any(char::is_control),
            "请在引号内填写 PDF 字段全名"
        );
        ensure!(
            edits.insert(name.into(), edit).is_none(),
            "PDF 字段「{name}」出现多次，请只指定一次"
        );
    }
    Ok(Some(edits))
}

fn parse_edit(clause: &str) -> Result<(&str, Edit)> {
    if let Some((rest, value)) = clause
        .strip_prefix("取消勾选")
        .map(|text| (text, false))
        .or_else(|| clause.strip_prefix("勾选").map(|text| (text, true)))
    {
        let (name, end) = quoted(rest).context(EXAMPLE)?;
        ensure!(end.trim().is_empty(), "{EXAMPLE}");
        return Ok((name, Edit::Checkbox(value)));
    }

    if let Some(rest) = clause.strip_prefix("选择") {
        let (name, rest) = quoted(rest).context(EXAMPLE)?;
        let mut rest = rest.trim_start().strip_prefix('为').context(EXAMPLE)?;
        let mut choices = Vec::new();
        loop {
            let (choice, end) =
                quoted(rest).context("请选择用引号括起的选项，多个选项用「和」连接")?;
            choices.push(choice.into());
            let end = end.trim();
            if end.is_empty() {
                return Ok((name, Edit::Choice(choices)));
            }
            rest = end
                .strip_prefix(['和', '、'])
                .context("请选择用引号括起的选项，多个选项用「和」连接")?;
        }
    }

    let (rest, verb) = clause
        .strip_prefix("填写")
        .map(|text| (text, "为"))
        .or_else(|| clause.strip_prefix('把').map(|text| (text, "填为")))
        .context(EXAMPLE)?;
    let (name, rest) = quoted(rest).context(EXAMPLE)?;
    let (value, end) =
        quoted(rest.trim_start().strip_prefix(verb).context(EXAMPLE)?).context(EXAMPLE)?;
    ensure!(end.trim().is_empty(), "{EXAMPLE}");
    Ok((name, Edit::Text(value.into())))
}

impl Backend {
    pub(super) fn new(directory: &Path, node: &Path) -> Option<Self> {
        (directory.join("pdfjs/pdf.mjs").is_file()
            && directory.join("pdfjs/pdf.worker.mjs").is_file())
        .then(|| Self {
            directory: directory.to_path_buf(),
            node: node.to_path_buf(),
        })
    }

    pub(crate) fn process(
        &self,
        document: &Document,
        request: &Request,
        timeout: Duration,
    ) -> Result<Vec<u8>> {
        let operation = if request.fields.is_some() {
            Operation::Fill
        } else {
            Operation::Catalog
        };
        self.run(document, &request.fields, operation, timeout)
    }

    fn run(
        &self,
        document: &Document,
        request: &impl Serialize,
        operation: Operation,
        timeout: Duration,
    ) -> Result<Vec<u8>> {
        ensure!(
            document.format == DocumentFormat::Pdf,
            "请选择一份 PDF 原件"
        );
        let header = serde_json::to_vec(request)?;
        ensure!(
            header.len() <= MAX_PROMPT,
            "PDF 表单的本次填写内容超过 16 KiB"
        );
        let mut input = tempfile::tempfile()?;
        input.write_all(&header)?;
        input.write_all(b"\n")?;
        input.write_all(&document.bytes)?;
        input.rewind()?;
        let mut readable = std::ffi::OsString::from("--allow-fs-read=");
        readable.push(&self.directory);
        let mut command = Command::new(&self.node);
        command
            .current_dir(&self.directory)
            .args([
                "--experimental-permission",
                "--disable-proto=throw",
                "--max-old-space-size=384",
            ])
            .arg(readable)
            .args(["--input-type=module", "--eval", SCRIPT]);
        if matches!(operation, Operation::DirectFill) {
            command.args(["--", "typed-actions"]);
        }
        let filling = !matches!(operation, Operation::Catalog);
        let output = process::read(
            &mut command,
            &input,
            "PDF 表单组件",
            Instant::now() + timeout.min(TIMEOUT),
            if filling {
                MAX_DOCUMENT_PREVIEW as usize
            } else {
                48 * 1024
            },
        )?;
        if !output.status.success() {
            let reason = output
                .stderr
                .lines()
                .rev()
                .find_map(|line| line.strip_prefix("pdf-form: "));
            bail!(
                "{}",
                reason.unwrap_or("PDF 表单组件执行失败，请检查 filens 和 Node.js")
            );
        }
        if !filling {
            serde_json::from_slice::<Value>(&output.bytes)
                .context("PDF 表单组件返回了无效的字段目录")?;
        }
        Ok(output.bytes)
    }
}

#[derive(Deserialize)]
struct Catalog {
    can_fill: bool,
    fields: Vec<Field>,
}

#[derive(Deserialize)]
struct Field {
    name: String,
    #[serde(rename = "type")]
    kind: Option<String>,
    writable: bool,
    pages: Vec<usize>,
    options: Option<Vec<Choice>>,
    multiple: Option<bool>,
}

#[derive(Deserialize)]
struct Choice {
    label: Option<String>,
    value: Option<String>,
}

pub(crate) fn local(
    instruction: &str,
    path: &Path,
    backend: &Backend,
    directory: &Path,
) -> Result<String> {
    let document = office::read_original(path, DocumentFormat::Pdf)?;
    Ok(match direct_output(backend, &document, instruction)? {
        DirectOutput::Catalog { text, .. } => text,
        DirectOutput::Pdf { bytes, .. } => {
            let edited = Document::new(DocumentFormat::Pdf, bytes)?;
            native_file::save_file(directory, "pdf-filled-", "pdf", &edited.bytes)?
                .display()
                .to_string()
        }
    })
}

enum DirectOutput {
    Catalog { text: String, count: usize },
    Pdf { bytes: Vec<u8>, count: usize },
}

fn direct_output(
    backend: &Backend,
    document: &Document,
    instruction: &str,
) -> Result<DirectOutput> {
    let edits = instructions(instruction)?;
    let operation = if edits.is_some() {
        Operation::DirectFill
    } else {
        Operation::Catalog
    };
    let bytes = backend.run(document, &edits, operation, TIMEOUT)?;
    if let Some(edits) = edits {
        return Ok(DirectOutput::Pdf {
            bytes,
            count: edits.len(),
        });
    }

    let catalog: Catalog = serde_json::from_slice(&bytes).context("无法读取 PDF 表单字段目录")?;
    let mut text = String::new();
    let count = catalog.fields.len();
    for field in catalog.fields {
        let kind = match field.kind.as_deref() {
            Some("text") => "文本框",
            Some("checkbox") => "复选框",
            Some("radiobutton") => "单选按钮",
            Some("combobox") => "下拉框",
            Some("listbox") if field.multiple == Some(true) => "多选列表",
            Some("listbox") => "列表",
            _ => "其他类型",
        };
        let pages = field
            .pages
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join("、");
        let status = if catalog.can_fill && field.writable {
            "可填写"
        } else {
            "不可填写"
        };
        let _ = writeln!(
            text,
            "{:?} · {kind} · {status} · 页码 [{pages}]",
            field.name
        );
        for choice in field.options.into_iter().flatten() {
            if let Some(value) = choice.value {
                let _ = writeln!(
                    text,
                    "  {:?} · 导出值 {:?}",
                    choice.label.as_deref().unwrap_or(&value),
                    value
                );
            }
        }
    }
    Ok(DirectOutput::Catalog {
        text: text.trim_end().to_owned(),
        count,
    })
}

pub(super) fn generate(
    kind: &native_file::Kind,
    backend: &Backend,
    original: &Attachment,
    prompt: &str,
) -> Result<Turn> {
    let started = Instant::now();
    let document = original.document.as_ref().context("缺少 PDF 原件")?;
    let instruction = direct_instruction(prompt).context("请使用「PDF 表单：」开头提交指令")?;
    let mut turn = match direct_output(backend, document, instruction)? {
        DirectOutput::Catalog { text, count } => kind.finish(
            prompt,
            FIELD_CATALOG,
            text,
            format!("已列出 {count} 个 PDF 表单字段。"),
            started,
        ),
        DirectOutput::Pdf { bytes, count } => native_file::complete(
            prompt,
            kind.label(),
            Some(kind.workflow_id()),
            Artifact::from_pdf(
                "pdf-filled.pdf".into(),
                format!("已填写并回读核对 {count} 个字段。"),
                bytes,
            )?,
            format!("已填写并回读核对 {count} 个字段。可打开或保存 PDF 副本。"),
            started,
        ),
    };
    turn.attachments.push(original.name.clone());
    Ok(turn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_pdf_requests_preserve_values_and_require_explicit_fields() -> Result<()> {
        assert_eq!(
            direct_instruction("请 PDF 表单：列出表单字段。"),
            Some("列出表单字段。")
        );
        assert_eq!(
            direct_instruction("pdf表单: 填写「公司」为「青墨」"),
            Some("填写「公司」为「青墨」")
        );
        assert!(direct_instruction("请帮我分析这份 PDF 表单").is_none());
        assert!(instructions("请列出表单字段。")?.is_none());
        let edits = instructions(
            "请帮我填写「公司」为「青墨，制造」；勾选「已确认」；取消勾选「订阅」；选择「附件」为「照片」和「清单」。",
        )?.context("缺少填写操作")?;
        assert_eq!(edits.len(), 4);
        assert_eq!(edits["公司"], Edit::Text("青墨，制造".into()));
        assert_eq!(edits["已确认"], Edit::Checkbox(true));
        assert_eq!(edits["订阅"], Edit::Checkbox(false));
        assert_eq!(
            edits["附件"],
            Edit::Choice(vec!["照片".into(), "清单".into()])
        );
        assert!(instructions("勾选「已确认」；取消勾选「已确认」").is_err());
        assert!(instructions("填写「公司」为「青墨」；把成品发给同事").is_err());
        assert!(instructions("选择「附件」为「照片」或「清单」").is_err());
        Ok(())
    }
}
