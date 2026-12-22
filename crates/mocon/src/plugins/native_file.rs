use super::{
    Workflow, WorkflowKind, cad_plate, calendar_event, investment_review, library_site, lut,
    office, pcb_board, pdf_forms, transform, video,
};
use crate::run::{
    self, Activity, ActivityKind, Artifact, Attachment, DocumentFormat, RunStatus, ToolPreview,
    Turn,
};
use anyhow::{Context, Result, ensure};
use std::{
    io::Write,
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};

pub(crate) const TEXT_RESULT: &str = "plugin-result.txt";

pub(super) fn requested_workflow(prompt: &str) -> Option<WorkflowKind> {
    if office::word_instruction(prompt).is_some()
        || office::word_template_instruction(prompt).is_some()
    {
        Some(WorkflowKind::WordReplace)
    } else if calendar_event::requested_file(prompt) {
        Some(WorkflowKind::CalendarEvent)
    } else if lut::requested_look(prompt).is_some() {
        Some(WorkflowKind::Lut)
    } else if video::slideshow_instruction(prompt).is_some() {
        Some(WorkflowKind::VideoComposition)
    } else if investment_review::requested(prompt) {
        Some(WorkflowKind::InvestmentReview)
    } else {
        None
    }
}

pub(crate) enum Kind {
    Lut(String),
    Calendar(String),
    CadPlate(String),
    PcbBoard(String),
    LibrarySite(String),
    WordReplace(String),
    ExcelEdit(String),
    InvestmentReview(String),
    PdfForm(String, Option<pdf_forms::Backend>),
    Slideshow(String, video::Renderer),
    TextTool {
        id: String,
        title: String,
        wasm: Arc<[u8]>,
    },
}

impl Kind {
    pub(crate) fn for_instruction(workflow: &Workflow, instruction: &str) -> Option<Self> {
        if pdf_forms::direct_instruction(instruction).is_some() {
            return (workflow.kind == WorkflowKind::PdfForm)
                .then(|| Self::PdfForm(workflow.id.clone(), workflow.pdf_forms.clone()));
        }
        if video::slideshow_instruction(instruction).is_some() {
            return workflow
                .video_compositor()
                .map(|renderer| Self::Slideshow(workflow.id.clone(), renderer.clone()));
        }
        Self::from_workflow(workflow)
    }

    pub(crate) fn from_workflow(workflow: &Workflow) -> Option<Self> {
        Some(match workflow.kind {
            WorkflowKind::Lut => Self::Lut(workflow.id.clone()),
            WorkflowKind::CalendarEvent => Self::Calendar(workflow.id.clone()),
            WorkflowKind::CadPlate => Self::CadPlate(workflow.id.clone()),
            WorkflowKind::PcbBoard => Self::PcbBoard(workflow.id.clone()),
            WorkflowKind::LibrarySite => Self::LibrarySite(workflow.id.clone()),
            WorkflowKind::WordReplace => Self::WordReplace(workflow.id.clone()),
            WorkflowKind::ExcelEdit => Self::ExcelEdit(workflow.id.clone()),
            WorkflowKind::InvestmentReview => Self::InvestmentReview(workflow.id.clone()),
            WorkflowKind::TextTool => Self::TextTool {
                id: workflow.id.clone(),
                title: workflow.title.clone(),
                wasm: workflow.tool.as_ref()?.1.clone(),
            },
            _ => return None,
        })
    }

    pub(crate) fn workflow_id(&self) -> &str {
        match self {
            Self::Lut(id)
            | Self::Calendar(id)
            | Self::CadPlate(id)
            | Self::PcbBoard(id)
            | Self::LibrarySite(id)
            | Self::WordReplace(id)
            | Self::ExcelEdit(id)
            | Self::InvestmentReview(id)
            | Self::PdfForm(id, _)
            | Self::Slideshow(id, _)
            | Self::TextTool { id, .. } => id,
        }
    }

    pub(crate) fn label(&self) -> &'static str {
        match self {
            Self::Lut(_) => "生成 LUT",
            Self::Calendar(_) => "创建日程",
            Self::CadPlate(_) => "生成板件 DXF",
            Self::PcbBoard(_) => "生成 KiCad 板框",
            Self::LibrarySite(_) => "创建知识库网页",
            Self::WordReplace(_) => "替换 Word 文字",
            Self::ExcelEdit(_) => "修改 Excel 单元格",
            Self::InvestmentReview(_) => "投资复盘与回测",
            Self::PdfForm(..) => "处理 PDF 表单",
            Self::Slideshow(..) => "合成视频",
            Self::TextTool { .. } => "运行插件",
        }
    }

    fn workflow_kind(&self) -> WorkflowKind {
        match self {
            Self::Lut(_) => WorkflowKind::Lut,
            Self::Calendar(_) => WorkflowKind::CalendarEvent,
            Self::CadPlate(_) => WorkflowKind::CadPlate,
            Self::PcbBoard(_) => WorkflowKind::PcbBoard,
            Self::LibrarySite(_) => WorkflowKind::LibrarySite,
            Self::WordReplace(_) => WorkflowKind::WordReplace,
            Self::ExcelEdit(_) => WorkflowKind::ExcelEdit,
            Self::InvestmentReview(_) => WorkflowKind::InvestmentReview,
            Self::PdfForm(..) => WorkflowKind::PdfForm,
            Self::Slideshow(..) => WorkflowKind::VideoComposition,
            Self::TextTool { .. } => WorkflowKind::TextTool,
        }
    }

    pub(crate) fn original_format(&self) -> Option<DocumentFormat> {
        if matches!(self, Self::PdfForm(..)) {
            Some(DocumentFormat::Pdf)
        } else {
            self.workflow_kind().original_format()
        }
    }

    pub(crate) fn accepts(&self, files: &[Attachment]) -> bool {
        self.workflow_kind().attachment_issue(files).is_none()
    }

    pub(crate) fn runs_in_background(&self) -> bool {
        matches!(self, Self::PdfForm(..) | Self::Slideshow(..))
    }

    pub(crate) fn generate(&self, instruction: &str, files: &[Attachment]) -> Result<Turn> {
        if let Some(issue) = self.workflow_kind().attachment_issue(files) {
            anyhow::bail!(issue);
        }
        match self {
            Self::Lut(_) => lut::generate(instruction, self),
            Self::Calendar(_) => calendar_event::generate(instruction, self),
            Self::CadPlate(_) => cad_plate::generate(instruction, self),
            Self::PcbBoard(_) => pcb_board::generate(instruction, self),
            Self::LibrarySite(_) => library_site::generate(instruction, files, self),
            Self::WordReplace(_) | Self::ExcelEdit(_) => {
                office::edit_original(instruction, &files[0], self)
            }
            Self::InvestmentReview(_) => investment_review::generate(instruction, &files[0], self),
            Self::PdfForm(_, backend) => pdf_forms::generate(
                self,
                backend
                    .as_ref()
                    .context("请先配置 filens 的 PDF 表单组件")?,
                &files[0],
                instruction,
            ),
            Self::Slideshow(_, renderer) => renderer.generate_slideshow(instruction, files, self),
            Self::TextTool { title, wasm, .. } => {
                let started = Instant::now();
                ensure!(
                    !instruction.trim().is_empty() && instruction.len() <= run::MAX_PROMPT,
                    "请输入不超过 16 KiB 的文本"
                );
                let content = transform(wasm, instruction)?;
                ensure!(!content.trim().is_empty(), "插件未返回文本结果");
                Ok(self.finish(
                    instruction,
                    TEXT_RESULT,
                    content,
                    format!("「{title}」已生成文本结果。"),
                    started,
                ))
            }
        }
    }

    pub(super) fn finish(
        &self,
        instruction: &str,
        name: &str,
        content: String,
        reply: String,
        started: Instant,
    ) -> Turn {
        let label = match self {
            Self::TextTool { title, .. } => title,
            _ => self.label(),
        };
        complete(
            instruction,
            label,
            Some(self.workflow_id()),
            Artifact {
                name: name.into(),
                content,
                comparison: None,
                image: None,
                video: None,
                document: None,
                template: None,
            },
            reply,
            started,
        )
    }
}

pub(super) fn complete(
    instruction: &str,
    label: &str,
    workflow: Option<&str>,
    artifact: Artifact,
    reply: String,
    started: Instant,
) -> Turn {
    Turn {
        prompt: instruction.into(),
        model: String::new(),
        workflow: Some(label.into()),
        workflow_id: workflow.map(str::to_owned),
        retry_of: None,
        reply_version: None,
        attachments: Vec::new(),
        images: Vec::new(),
        documents: Vec::new(),
        reply,
        activities: vec![Activity {
            elapsed_ms: started.elapsed().as_millis() as u64,
            attachment_read: None,
            kind: ActivityKind::Tool {
                title: label.into(),
                ok: true,
                preview: Some(ToolPreview::Artifact(0)),
            },
            reply_offset: None,
        }],
        artifacts: vec![artifact],
        status: RunStatus::Complete,
        checkpoint: None,
        interrupted_reply: String::new(),
    }
}

pub(super) fn save_file(
    directory: &Path,
    prefix: &str,
    extension: &str,
    bytes: &[u8],
) -> Result<PathBuf> {
    let mut file = tempfile::Builder::new()
        .prefix(prefix)
        .suffix(".tmp")
        .tempfile_in(directory)?;
    let output = file.path().with_extension(extension);
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist_noclobber(&output)
        .with_context(|| format!("无法保存 {extension} 文件"))?;
    Ok(output)
}

#[cfg(test)]
pub(crate) fn install_test_text_tool(root: &std::path::Path) -> Result<()> {
    let directory = root.join("plugins/text-stats");
    std::fs::create_dir_all(&directory)?;
    std::fs::write(
        directory.join("plugin.toml"),
        include_str!("../../../../examples/text-stats/plugin.toml"),
    )?;
    let wasm = wat::parse_str(
        r#"(module
            (memory (export "memory") 1)
            (func (export "buffer") (result i32) i32.const 16)
            (func (export "run") (param i32) (result i32)
                local.get 0))"#,
    )?;
    std::fs::write(directory.join("tool.wasm"), wasm)?;
    Ok(())
}
