mod excel_cell;
pub(crate) mod template;

use super::{Workflow, WorkflowKind, native_file};
use crate::run::{
    self, Artifact, ArtifactDocument, Attachment, Document, DocumentFormat, RunStatus, Turn,
};
use crate::store::{History, Record};
use anyhow::{Context, Result, ensure};
use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    time::Instant,
};

pub(crate) const CONTINUATION_ATTACHMENTS: &str = "继续修改上一版时，请移除本轮新增的附件";
pub(crate) const WORD_TEMPLATE_COMMAND: &str = "填写 Word 模板";

pub(crate) fn continuation_instruction(prompt: &str) -> Option<&str> {
    let prompt = prompt.trim();
    let prompt = prompt.strip_prefix('请').unwrap_or(prompt).trim_start();
    let prompt = prompt.strip_prefix("帮我").unwrap_or(prompt).trim_start();
    let (command, detail) = prompt.split_once(['：', ':'])?;
    matches!(command.trim_end(), "在上一版上" | "在上一版上继续修改").then(|| detail.trim())
}

pub(crate) fn continue_previous(
    history: &History,
    task: Option<i64>,
    workflows: &[Workflow],
    selected: Option<&Workflow>,
    instruction: &str,
) -> Result<(native_file::Kind, Attachment)> {
    let (workflow, record, index) =
        continuation_target(history, task, workflows, selected, instruction)?;
    let kind = native_file::Kind::from_workflow(workflow).context("文件编辑工作流不可用")?;
    let artifact = &record.turn.artifacts[index];
    let document = history
        .artifact_document(record.id, index, artifact)?
        .context("无法读取上一版 Office 文件")?;
    let source = Attachment::from_document(artifact.name.clone(), document, None)?;
    Ok((kind, source))
}

pub(crate) fn continuation_target<'a>(
    history: &History,
    task: Option<i64>,
    workflows: &'a [Workflow],
    selected: Option<&'a Workflow>,
    instruction: &str,
) -> Result<(&'a Workflow, Record, usize)> {
    ensure!(
        continuation_instruction(instruction).is_some_and(|detail| !detail.is_empty()),
        "请写明要替换的文字、要填写的模板字段或要修改的单元格"
    );
    let task = task.context("请打开交付了上一版 Word 或 Excel 文件的任务")?;
    let record = history
        .latest_turn(task)?
        .context("当前任务还没有上一轮交付")?;
    ensure!(
        matches!(record.turn.status, RunStatus::Complete),
        "当前任务的上一轮尚未完成交付"
    );
    let mut documents = record
        .turn
        .artifacts
        .iter()
        .enumerate()
        .filter_map(|(index, item)| {
            let kind = match item.document {
                Some(ArtifactDocument::Docx) => WorkflowKind::WordReplace,
                Some(ArtifactDocument::Xlsx) => WorkflowKind::ExcelEdit,
                _ => return None,
            };
            Some((index, kind))
        });
    let (index, kind) = documents
        .next()
        .context("上一轮没有可继续修改的 Word 或 Excel 文件")?;
    ensure!(
        documents.next().is_none(),
        "上一轮有多份 Word 或 Excel 文件，请附加要继续修改的一份"
    );
    let workflow = if let Some(selected) = selected {
        ensure!(
            selected.kind == kind,
            "请选择与上一版文件格式相符的编辑工作流"
        );
        selected
    } else if let Some(previous) = workflows.iter().find(|workflow| {
        workflow.kind == kind && record.turn.workflow_id.as_deref() == Some(workflow.id.as_str())
    }) {
        previous
    } else {
        super::workflow_for_kind(workflows, kind)?
    };
    Ok((workflow, record, index))
}

pub(super) fn edit_original(
    instruction: &str,
    file: &Attachment,
    kind: &native_file::Kind,
) -> Result<Turn> {
    let started = Instant::now();
    let source = file.document.as_ref().context("缺少 Office 原件")?;
    let detail = continuation_instruction(instruction).unwrap_or(instruction);
    let fill = source.format == DocumentFormat::Docx && word_template_instruction(detail).is_some();
    let edit = parse_edit(detail, source.format)?;
    let (_, count) = edit.build_with_count(source, source.format)?;
    let (name, format, reply) = match source.format {
        DocumentFormat::Xlsx => (
            "mocon-edited.xlsx",
            ArtifactDocument::Xlsx,
            format!(
                "已回读核对 {count} 个单元格。生成了可编辑的 Excel 副本。\n\n{}",
                edit.preview()
            ),
        ),
        DocumentFormat::Docx if fill => (
            "mocon-filled.docx",
            ArtifactDocument::Docx,
            format!("已填写并回读核对 {count} 处占位符，生成可编辑的 Word 副本。"),
        ),
        _ => (
            "mocon-edited.docx",
            ArtifactDocument::Docx,
            format!("已替换 {count} 处文字并回读核对，生成可编辑的 Word 副本。"),
        ),
    };
    let mut turn = native_file::complete(
        instruction,
        if fill {
            WORD_TEMPLATE_COMMAND
        } else {
            kind.label()
        },
        Some(kind.workflow_id()),
        Artifact {
            name: name.into(),
            content: edit.preview(),
            comparison: None,
            image: None,
            video: None,
            document: Some(format),
            template: Some(edit),
        },
        reply,
        started,
    );
    turn.attachments.push(file.name.clone());
    Ok(turn)
}

fn parse_edit(instruction: &str, format: DocumentFormat) -> Result<template::Edit> {
    match format {
        DocumentFormat::Xlsx => template::Edit::edit_excel(instruction),
        DocumentFormat::Docx => match word_template_instruction(instruction) {
            Some(detail) => template::Edit::fill_word(detail),
            None => template::Edit::replace_word(instruction),
        },
        _ => anyhow::bail!("此格式不支持修改原件"),
    }
}

pub(super) fn requested_excel_edit(instruction: &str) -> bool {
    excel_cell::Edits::parse_instructions(instruction).is_ok()
}

pub(crate) fn word_instruction(prompt: &str) -> Option<&str> {
    let (command, detail) = prompt.trim().split_once(['：', ':'])?;
    let command = command.trim();
    let command = command.strip_prefix('请').unwrap_or(command).trim_start();
    let detail = detail.trim();
    (!detail.is_empty()
        && (command.eq_ignore_ascii_case("Word 替换")
            || command.eq_ignore_ascii_case("替换 Word 文字")))
    .then_some(detail)
}

pub(super) fn requested_word_replace(instruction: &str) -> bool {
    template::Edit::replace_word(instruction).is_ok()
}

pub(crate) fn word_template_instruction(prompt: &str) -> Option<&str> {
    let (command, detail) = prompt.trim().split_once(['：', ':'])?;
    let command = command.trim();
    let command = command.strip_prefix('请').unwrap_or(command).trim_start();
    let command = command.strip_prefix("帮我").unwrap_or(command).trim_start();
    command
        .eq_ignore_ascii_case(WORD_TEMPLATE_COMMAND)
        .then(|| detail.trim())
}

pub(crate) fn save_original_edit(
    instruction: &str,
    path: &Path,
    directory: &Path,
    format: DocumentFormat,
) -> Result<PathBuf> {
    let edit = parse_edit(instruction, format)?;
    let document = edit.build(&read_original(path, format)?, format)?;
    let prefix = match format {
        DocumentFormat::Xlsx => "excel-edited-",
        DocumentFormat::Docx if word_template_instruction(instruction).is_some() => "word-filled-",
        _ => "word-edited-",
    };
    native_file::save_file(directory, prefix, format.extension(), &document.bytes)
}

pub(crate) fn read_original(path: &Path, format: DocumentFormat) -> Result<Document> {
    ensure!(
        path.extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(format.extension()))
            && path.metadata()?.is_file(),
        "请提供一份 .{} 普通文件",
        format.extension()
    );
    read_original_bytes(File::open(path)?, format)
}

pub(crate) fn read_original_bytes(input: impl Read, format: DocumentFormat) -> Result<Document> {
    let mut bytes = Vec::new();
    input
        .take(run::MAX_DOCUMENT_PREVIEW + 1)
        .read_to_end(&mut bytes)?;
    Document::new(format, bytes)
}

#[cfg(feature = "desktop")]
pub(crate) fn open_editor(
    root: &std::path::Path,
    turn: i64,
    index: usize,
    name: &str,
    document: &crate::run::Document,
) -> anyhow::Result<()> {
    use crate::run::DocumentFormat;
    // ponytail: keep one working copy per original. The task retains its original preview.
    let dir = root.join(match document.format {
        DocumentFormat::Docx => "word-documents",
        DocumentFormat::Xlsx => "workbooks",
        DocumentFormat::Pptx => "presentations",
        _ => anyhow::bail!("此产物无法创建编辑副本"),
    });
    open_local_copy(&dir, turn, index, name, &document.bytes)
}

#[cfg(feature = "desktop")]
pub(crate) fn open_local_copy(
    root: &std::path::Path,
    turn: i64,
    index: usize,
    name: &str,
    bytes: &[u8],
) -> anyhow::Result<()> {
    use sha2::{Digest, Sha256};
    use std::{
        fs,
        io::{ErrorKind, Write as _},
    };
    let dir = root.join(format!("{turn}-{index}-{:x}", Sha256::digest(bytes)));
    fs::create_dir_all(&dir)?;
    let name = name.replace(
        |ch: char| ch.is_control() || "<>:\"/\\|?*".contains(ch),
        "_",
    );
    let path = dir.join(format!("Mocon - {name}"));
    if !path.is_file() {
        let mut file = tempfile::NamedTempFile::new_in(&dir)?;
        file.write_all(bytes)?;
        file.as_file().sync_all()?;
        if let Err(error) = file.persist_noclobber(&path)
            && (error.error.kind() != ErrorKind::AlreadyExists || !path.is_file())
        {
            return Err(error.into());
        }
    }

    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::{
            Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
            core::{PCWSTR, w},
        };
        let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let result = unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                PCWSTR(path.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        anyhow::ensure!(
            result.0 as isize > 32,
            "系统无法打开文件（{}）",
            result.0 as isize
        );
    }
    #[cfg(not(windows))]
    {
        let opener = if cfg!(target_os = "macos") {
            "/usr/bin/open"
        } else {
            "xdg-open"
        };
        anyhow::ensure!(
            std::process::Command::new(opener)
                .arg(path)
                .status()?
                .success(),
            "系统无法打开文件"
        );
    }
    Ok(())
}
