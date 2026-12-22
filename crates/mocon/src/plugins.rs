use crate::run::{Attachment, DocumentFormat};
use anyhow::{Context, Result, ensure};
use model_gateway::{
    Config as ModelConfig, Gateway, Generation, ModelPlugin, validate_upstream_diagnostics_plugin,
    validate_usage_plugin,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
};
use url::{Host, Url};
use wasmi::{Config, Engine, Linker, Module, Store, StoreLimitsBuilder};

pub(crate) mod cad_plate;
pub(crate) mod calendar_event;
pub(crate) mod cli;
pub(crate) mod code_patch;
pub(crate) mod code_verification;
pub(crate) mod code_writeback;
pub(crate) mod context_cache;
pub(crate) mod context_pack;
pub(crate) mod conversation_search;
mod download;
pub(crate) mod embedding;
mod filens;
pub(crate) mod history_backup;
pub(crate) mod intent;
pub(crate) mod interactive_table;
pub(crate) mod investment_review;
pub(crate) mod knowledge;
pub(crate) mod library_site;
pub(crate) mod local_command;
pub(crate) mod local_video;
pub(crate) mod lut;
pub(crate) mod mail;
pub mod market;
mod mcp;
mod memory;
pub(crate) use memory::eval as memory_eval;
pub(crate) mod native_file;
pub(super) mod notifications;
pub(crate) mod ocr;
pub(crate) mod office;
pub(crate) mod organize_files;
pub(crate) mod pcb_board;
pub(crate) mod pdf_forms;
pub(crate) mod pdf_report;
pub(crate) mod presentation;
mod process;
pub(crate) mod prompt_guard;
pub mod quote;
pub(crate) mod reply_autoplay;
pub(crate) mod run_diagnostics;
pub(crate) mod run_queue;
pub(crate) mod scheduler;
pub(crate) mod screenplay;
pub(crate) mod short_film;
pub(crate) mod skill_pdf;
pub(crate) mod software;
pub(crate) mod structured_form;
pub(crate) mod system_calendar;
pub(crate) mod system_contacts;
pub(crate) mod video;
pub(crate) mod voice_wake;
pub(crate) mod web_action;
pub(crate) mod web_capture;
pub(crate) mod web_search;
pub(crate) mod webhook;
pub(crate) mod wiki;
#[cfg(windows)]
pub(crate) mod window_action;
pub(crate) mod word_report;
pub(crate) mod workbook;
pub(crate) mod workflow_inbox;
pub use filens::{Filens, MAX_CONVERTER_PACKAGE};
pub(crate) use mcp::McpToolRejected;
pub use mcp::{McpServer, McpSession, McpTool};

pub const MODEL_SAMPLE: &str = include_str!("../../model-gateway/model-gateway.example.toml");

#[cfg(any(windows, target_os = "macos"))]
pub(crate) mod quick_connect;

#[cfg(feature = "desktop")]
pub(crate) fn model_gateway(
    root: &Path,
    config: ModelConfig,
    plugins: &[ModelPlugin],
) -> Result<Gateway> {
    Gateway::new(model_config(root, config, plugins)?)
}

fn model_config(root: &Path, config: ModelConfig, plugins: &[ModelPlugin]) -> Result<ModelConfig> {
    let config = config
        .with_model_plugins(plugins)
        .with_usage_plugin(root)
        .with_upstream_diagnostics_plugin(root);
    #[cfg(any(windows, target_os = "macos"))]
    let config = quick_connect::with_saved_credentials(root, config, plugins);
    config.with_provider_maintenance_plugin(root)
}

pub fn read_models(root: &Path, plugins: &[ModelPlugin]) -> (String, Result<Option<Gateway>>) {
    let (source, config) = read_model_config(root, plugins);
    (
        source,
        config.and_then(|config| config.map(Gateway::new).transpose()),
    )
}

#[cfg(feature = "desktop")]
pub(crate) fn save_provider_maintenance(
    root: &Path,
    gateway: &Gateway,
    expected: &std::collections::BTreeSet<String>,
    paused: std::collections::BTreeSet<String>,
) -> Result<Gateway> {
    use model_gateway::provider_maintenance;
    use toml_edit::{Array, DocumentMut, Item, Value};

    let directory = root.join("plugins/provider-maintenance");
    ensure!(
        context_pack::plain_directory(&directory.symlink_metadata()?),
        "供应商维护插件目录须为普通目录"
    );
    let (source, current) =
        provider_maintenance::read_active(root)?.context("供应商维护插件已停用，请重新加载插件")?;
    ensure!(
        &current == expected && gateway.paused_providers() == expected,
        "供应商维护设置已变更，请重新加载插件"
    );

    let mut document = source.parse::<DocumentMut>()?;
    let names = document
        .entry("paused")
        .or_insert(Item::Value(Value::Array(Array::new())))
        .as_array_mut()
        .context("暂停列表须为数组")?;
    for index in (0..names.len()).rev() {
        if names
            .get(index)
            .and_then(Value::as_str)
            .is_some_and(|name| !paused.contains(name))
        {
            names.remove(index);
        }
    }
    for name in paused.difference(&current) {
        names.push(name.as_str());
    }
    let updated = document.to_string();
    let next = gateway.with_paused_providers(provider_maintenance::parse(&updated)?)?;
    // ponytail: Mocon serializes its settings writes. Recheck manual edits before replacing the file.
    ensure!(
        provider_maintenance::read_active(root)? == Some((source, current)),
        "供应商维护设置已变更，请重新加载插件"
    );
    crate::store::atomic_write(
        &directory.join(provider_maintenance::MANIFEST),
        updated.as_bytes(),
    )?;
    Ok(next)
}

pub(crate) fn read_model_config(
    root: &Path,
    plugins: &[ModelPlugin],
) -> (String, Result<Option<ModelConfig>>) {
    match fs::read_to_string(root.join("models.toml")) {
        Ok(source) => {
            let config =
                ModelConfig::parse(&source).and_then(|config| model_config(root, config, plugins));
            (source, config.map(Some))
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            let config = model_config(root, ModelConfig::default(), plugins)
                .map(|config| (!plugins.is_empty()).then_some(config));
            (MODEL_SAMPLE.into(), config)
        }
        Err(err) => (String::new(), Err(err).context("无法读取 models.toml")),
    }
}

#[derive(Clone, Copy, Default, Deserialize, Serialize, Hash, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum WorkflowKind {
    // Keep established discriminants for stored workflow fingerprints.
    #[default]
    Prompt,
    TextTool,
    QuoteComparison,
    WebLookup,
    DeepAnalysis,
    MultiSourceResearch,
    OfflineWiki,
    LocalSearch,
    TableAnalysis,
    ConversationSearch,
    ImageGeneration,
    WordReport,
    WordReplace,
    Workbook,
    Presentation,
    VideoComposition,
    Software,
    CodePatch,
    CalendarEvent,
    Lut,
    VideoGeneration,
    CadPlate,
    PcbBoard,
    LibrarySite,
    LocalVideo,
    WebAccessibility,
    PdfForm,
    PdfReport,
    Screenplay,
    WebFormInspection,
    WebFormPrefill,
    InteractiveTable,
    ExcelEdit,
    StructuredForm,
    InvestmentReview,
    DecisionMemo,
}

impl WorkflowKind {
    pub(crate) fn original_format(self) -> Option<DocumentFormat> {
        match self {
            Self::WordReplace => Some(DocumentFormat::Docx),
            Self::ExcelEdit => Some(DocumentFormat::Xlsx),
            _ => None,
        }
    }

    pub(crate) fn attachment_issue(self, files: &[Attachment]) -> Option<String> {
        if let Some(format) = self.original_format() {
            let accepted = Attachment::single_document(files, format).is_some()
                && (format != DocumentFormat::Xlsx
                    || Path::new(&files[0].name)
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("xlsx")));
            return (!accepted).then(|| {
                let action = if files.is_empty() {
                    "请添加"
                } else {
                    "请只保留"
                };
                format!("{action}一份可读取的 .{} 原件", format.extension())
            });
        }
        let issue = match self {
            Self::QuoteComparison if quote::text_sources(files).is_err() => quote::ATTACHMENTS,
            Self::TableAnalysis if !files.iter().any(|file| file.table_format().is_some()) => {
                "请附加 CSV、TSV 或已提取正文的 Excel 表格。"
            }
            Self::InvestmentReview => {
                return (!matches!(files, [file] if file.table_format() == Some(table_analysis::Format::Csv)))
                    .then(|| "请附加一份首列为 date 的 CSV 报价表".into());
            }
            Self::PdfForm if Attachment::single_document(files, DocumentFormat::Pdf).is_none() => {
                "请添加一份保留预览原件的 PDF 附件"
            }
            Self::LibrarySite => {
                return library_site::source_files(files)
                    .err()
                    .map(|error| error.to_string());
            }
            kind if !files.is_empty()
                && (kind.is_native_file() || kind == Self::ImageGeneration) =>
            {
                "请移除附件，只提交文字请求"
            }
            _ => return None,
        };
        Some(issue.into())
    }

    pub(crate) fn page_inspection_tool(self) -> Option<&'static str> {
        match self {
            Self::WebAccessibility => Some(web_query::ACCESSIBILITY),
            Self::WebFormInspection => Some(web_query::FORM_FIELDS),
            _ => None,
        }
    }

    pub(crate) fn is_native_file(self) -> bool {
        matches!(
            self,
            Self::TextTool
                | Self::CalendarEvent
                | Self::CadPlate
                | Self::PcbBoard
                | Self::LibrarySite
                | Self::Lut
                | Self::WordReplace
                | Self::ExcelEdit
                | Self::LocalVideo
                | Self::InvestmentReview
        )
    }

    fn generation(self) -> Option<Generation> {
        match self {
            Self::ImageGeneration => Some(Generation::Image),
            Self::VideoGeneration => Some(Generation::Video),
            _ => None,
        }
    }
}

#[derive(Clone)]
pub struct Workflow {
    pub id: String,
    pub(crate) skill_revision: Option<String>,
    pub(crate) manual_only: bool,
    pub title: String,
    pub description: String,
    pub(crate) commands: Vec<String>,
    pub instructions: String,
    pub ask_user: bool,
    pub plan_review: bool,
    pub(crate) artifact_review: bool,
    pub(crate) require_artifact: bool,
    pub(crate) reply_only: bool,
    pub(crate) conversation_summary: bool,
    pub(crate) conversation_search: bool,
    pub(crate) prompt_guard: bool,
    pub(crate) compact_attachment_reads: bool,
    pub(crate) bounded_attachment_reads: bool,
    pub(crate) recent_turns: Option<usize>,
    pub(crate) history_budget: BTreeMap<String, HistoryBudget>,
    pub tool: Option<(String, Arc<[u8]>)>,
    pub mcp_tool: Option<McpTool>,
    pub mcp_server: Option<McpServer>,
    pub kind: WorkflowKind,
    pub web_renderer: Option<Arc<web_query::Renderer>>,
    pub(crate) web_search: Option<McpServer>,
    pub(crate) wiki: Option<wiki::Wiki>,
    pub(crate) context_pack: Option<Arc<context_pack::Pack>>,
    pub(crate) memory: bool,
    pub(crate) semantic_memory: Option<Arc<embedding::Semantic>>,
    pub(crate) memory_review: bool,
    pub(crate) library_semantic: Option<Arc<embedding::Semantic>>,
    pub(crate) video: Option<video::Renderer>,
    pub(crate) pdf_forms: Option<pdf_forms::Backend>,
    pub(crate) prepared_pdf: Option<skill_pdf::Bridge>,
    pub(crate) prepared_operations: Vec<Arc<crate::edge::prepared::SkillOperation>>,
}

impl Workflow {
    pub(crate) fn supports_reply_versions(&self) -> bool {
        self.reply_only
            && !self.memory
            && self.tool.is_none()
            && self.mcp_tool.is_none()
            && self.mcp_server.is_none()
    }

    pub(crate) fn video_compositor(&self) -> Option<&video::Renderer> {
        self.video
            .as_ref()
            .filter(|_| self.kind == WorkflowKind::VideoComposition)
    }

    pub fn compares_quotes(&self) -> bool {
        self.kind == WorkflowKind::QuoteComparison
    }

    pub(crate) fn generation(&self) -> Option<Generation> {
        self.kind.generation()
    }

    pub(crate) fn requires_artifact(&self) -> bool {
        self.require_artifact
            || self.artifact_review
            || matches!(
                self.kind,
                WorkflowKind::WordReport
                    | WorkflowKind::Screenplay
                    | WorkflowKind::Workbook
                    | WorkflowKind::Presentation
                    | WorkflowKind::Software
                    | WorkflowKind::CodePatch
                    | WorkflowKind::VideoComposition
                    | WorkflowKind::PdfReport
                    | WorkflowKind::InteractiveTable
            )
    }

    pub(crate) fn retrieval_only(&self) -> bool {
        self.id.starts_with("retrieval:")
    }

    pub(crate) fn in_research_menu(&self) -> bool {
        match self.kind {
            WorkflowKind::WebLookup
            | WorkflowKind::DeepAnalysis
            | WorkflowKind::MultiSourceResearch
            | WorkflowKind::DecisionMemo => true,
            WorkflowKind::WebAccessibility => self.web_renderer.is_some(),
            // ponytail: these bundled prompt workflows already have stable IDs.
            WorkflowKind::Prompt => matches!(self.id.as_str(), "research" | "ui-review"),
            _ => false,
        }
    }

    pub(crate) fn retrieves_public_web(&self) -> bool {
        self.retrieval_only() && self.kind == WorkflowKind::MultiSourceResearch
    }

    pub(crate) fn retrieves_home_wiki(&self) -> bool {
        self.kind == WorkflowKind::OfflineWiki && self.id.starts_with("retrieval:wiki:")
    }
}

fn web_retrieval_workflow() -> Workflow {
    Workflow {
        id: "retrieval:web".into(),
        skill_revision: None,
        manual_only: false,
        title: "仅检索 · 公开网页".into(),
        description: "由家庭节点读取公开网页，使用本机模型作答。".into(),
        commands: Vec::new(),
        instructions: "先用 web_lookup 搜索公开信息或读取用户给的网址。只把检索所需的公开搜索词发送到网页搜索服务，省略私密备注和本地资料。搜索摘要用于找线索。打开正文后用 verify_evidence 核对逐字引文，引用实际返回的 source。证据不足时说明缺口。".into(),
        ask_user: false,
        plan_review: false,
        artifact_review: false,
        require_artifact: false,
        reply_only: false,
        conversation_summary: false,
        conversation_search: false,
        prompt_guard: false,
        compact_attachment_reads: false,
        bounded_attachment_reads: false,
        recent_turns: None,
        history_budget: BTreeMap::new(),
        tool: None,
        mcp_tool: None,
        mcp_server: None,
        kind: WorkflowKind::MultiSourceResearch,
        web_renderer: None,
        web_search: None,
        wiki: None,
        context_pack: None,
        memory: false,
        semantic_memory: None,
        memory_review: false,
        library_semantic: None,
        video: None,
        pdf_forms: None,
        prepared_pdf: None,
        prepared_operations: Vec::new(),
    }
}

pub(crate) fn home_wiki_workflow(id: &str) -> Workflow {
    Workflow {
        id: id.into(),
        title: "仅检索 · 离线 Wiki".into(),
        description: "由家庭节点查询离线 Wiki，使用本机模型作答。".into(),
        instructions: "先用 wiki_lookup 查询离线文集。用 verify_evidence 核对结论和逐字引文，source 使用 wiki_lookup 返回的编号。基于原文回答，证据不足时说明缺口。".into(),
        kind: WorkflowKind::OfflineWiki,
        ..web_retrieval_workflow()
    }
}

pub(crate) fn worker_home_wiki(id: &str) -> Option<Workflow> {
    id.strip_prefix("retrieval:wiki:")
        .filter(|source| valid_plugin_id(source))
        .map(|_| home_wiki_workflow(id))
}

pub(crate) fn retrieval_workflows(workflows: &[Workflow]) -> impl Iterator<Item = Workflow> + '_ {
    let prompt_guard = workflows.iter().any(|workflow| workflow.prompt_guard);
    let web = Workflow {
        web_search: workflows
            .iter()
            .find_map(|workflow| workflow.web_search.clone()),
        web_renderer: workflows
            .iter()
            .filter(|workflow| {
                matches!(
                    workflow.kind,
                    WorkflowKind::WebLookup | WorkflowKind::MultiSourceResearch
                )
            })
            .filter_map(|workflow| workflow.web_renderer.as_ref())
            .find(|renderer| renderer.fallback_on_empty_html())
            .cloned(),
        prompt_guard,
        ..web_retrieval_workflow()
    };
    std::iter::once(web).chain(workflows.iter().filter_map(|workflow| {
        let wiki = workflow.wiki.clone()?;
        Some(Workflow {
            title: format!("仅检索 · {}", workflow.title),
            wiki: Some(wiki),
            prompt_guard: workflow.prompt_guard,
            ..home_wiki_workflow(&format!("retrieval:wiki:{}", workflow.id))
        })
    }))
}

pub(crate) fn workflow_by_id(workflows: &[Workflow], id: &str) -> Option<Workflow> {
    if id.starts_with("retrieval:") {
        retrieval_workflows(workflows).find(|workflow| workflow.id == id)
    } else {
        workflows.iter().find(|workflow| workflow.id == id).cloned()
    }
}

pub(crate) fn automation_references(data: &Path, id: &str) -> Result<Vec<String>> {
    ensure!(valid_plugin_id(id), "无效的工作流标识");
    let retrieval = format!("retrieval:wiki:{id}");
    let uses_workflow = |workflow: Option<&str>| matches!(workflow, Some(value) if value == id || value == retrieval);
    let installed = load(&data.join("plugins"));
    let mut references: Vec<_> = installed
        .webhooks
        .iter()
        .filter(|hook| hook.enabled && uses_workflow(hook.workflow.as_deref()))
        .map(|hook| format!("Webhook · {}", hook.name))
        .chain(
            installed
                .workflow_inboxes
                .iter()
                .filter(|inbox| uses_workflow(inbox.workflow.as_deref()))
                .map(|inbox| format!("收件箱 · {}", inbox.directory.display())),
        )
        .collect();
    if installed.scheduler {
        let path = crate::store::History::path(data)?;
        if path.try_exists()? {
            let history = crate::store::History::open_read_only(&path)?;
            references.extend(history.schedule_workflow_references(id, &retrieval)?);
        }
    }
    references.sort_unstable();
    Ok(references)
}

fn matching_workflow_kind(prompt: &str, attachments: &[Attachment]) -> Option<WorkflowKind> {
    let prompt = prompt.trim();
    if prompt == quote::PROMPT {
        return Some(WorkflowKind::QuoteComparison);
    }
    if software::requested_project(prompt) || software::requested_script(prompt) {
        return Some(WorkflowKind::Software);
    }
    if deep_analysis::requested_web_summary(prompt) {
        return Some(WorkflowKind::MultiSourceResearch);
    }
    if deep_analysis::requested_summary(prompt) || deep_analysis::requested_report(prompt) {
        return Some(WorkflowKind::DeepAnalysis);
    }
    if library_site::title(prompt).is_some() {
        return Some(WorkflowKind::LibrarySite);
    }
    if office::requested_excel_edit(prompt) {
        return Some(WorkflowKind::ExcelEdit);
    }
    if let Some(kind) = native_file::requested_workflow(prompt) {
        return Some(kind);
    }
    if attachments.iter().any(|file| {
        file.document
            .as_ref()
            .is_some_and(|doc| doc.format == DocumentFormat::Docx)
    }) && office::requested_word_replace(prompt)
    {
        return Some(WorkflowKind::WordReplace);
    }
    if pdf_forms::direct_instruction(prompt).is_some() {
        return Some(WorkflowKind::PdfForm);
    }
    // ponytail: recognize explicit task prefixes only. Evaluate natural phrasing with the intent model.
    let (command, detail) = prompt.split_once(['：', ':'])?;
    if detail.trim().is_empty() {
        return None;
    }
    let command = command.trim();
    let command = command.strip_prefix('请').unwrap_or(command).trim_start();
    let plate_command = command.strip_prefix("帮我").unwrap_or(command).trim_start();
    if cad_plate::command(plate_command) {
        return Some(WorkflowKind::CadPlate);
    }
    if pcb_board::command(plate_command) {
        return Some(WorkflowKind::PcbBoard);
    }
    match command.to_ascii_lowercase().as_str() {
        "写剧本" | "创作剧本" | "写短剧剧本" => Some(WorkflowKind::Screenplay),
        "起草 word 文档" | "生成 word 文档" | "生成 docx" | "生成 .docx" => {
            Some(WorkflowKind::WordReport)
        }
        "制作 excel 工作簿" | "生成 excel 表格" | "生成 xlsx" | "生成 .xlsx" => {
            Some(WorkflowKind::Workbook)
        }
        "制作 powerpoint 演示" | "生成 pptx" | "生成 .pptx" => {
            Some(WorkflowKind::Presentation)
        }
        "搜索资料库" | "检索本地资料" => Some(WorkflowKind::LocalSearch),
        _ => None,
    }
}

pub(crate) fn library_title(prompt: &str) -> Option<&str> {
    let prompt = prompt.trim();
    let prompt = prompt.strip_prefix('请').unwrap_or(prompt).trim_start();
    if let Some(title) = prompt
        .strip_prefix("用附件创建名为")
        .and_then(|text| text.trim_end_matches(['。', '.']).strip_suffix("的知识库"))
        .map(str::trim)
    {
        return title
            .strip_prefix('「')
            .and_then(|text| text.strip_suffix('」'))
            .or_else(|| {
                title
                    .strip_prefix('“')
                    .and_then(|text| text.strip_suffix('”'))
            });
    }
    let (command, title) = prompt.split_once(['：', ':'])?;
    matches!(
        command.trim_end(),
        "创建知识库" | "新建知识库" | "把附件建成知识库"
    )
    .then(|| title.trim())
}

pub(crate) fn automatic_match<'a>(
    workflows: &'a [Workflow],
    prompt: &str,
    attachments: &[Attachment],
) -> Result<Option<&'a Workflow>> {
    matching_workflow_kind(prompt, attachments)
        .map(|kind| workflow_for_kind(workflows, kind))
        .transpose()
}

pub(crate) fn workflow_for_kind(workflows: &[Workflow], kind: WorkflowKind) -> Result<&Workflow> {
    let mut candidates = workflows.iter().filter(|workflow| workflow.kind == kind);
    let first = candidates.next().with_context(|| {
        market::bundled_workflow_title(kind).map_or_else(
            || "请启用支持此请求的工作流".into(),
            |title| format!("请安装或启用「{title}」工作流"),
        )
    })?;
    if let Some(second) = candidates.next() {
        let names = [first, second]
            .into_iter()
            .chain(candidates)
            .map(|workflow| format!("{} ({})", workflow.title, workflow.id))
            .collect::<Vec<_>>()
            .join("、");
        anyhow::bail!("这条请求对应多个工作流，请从 {names} 中选择一项");
    }
    Ok(first)
}

pub(crate) fn workflow_command<'a, T>(
    workflows: &'a [T],
    prompt: &str,
    commands: impl Fn(&T) -> &[String],
) -> Result<Option<&'a T>> {
    let prompt = prompt.trim_start();
    if !prompt.starts_with('/') {
        return Ok(None);
    }
    let name = prompt
        .split(|ch: char| ch.is_whitespace() || matches!(ch, ':' | '：'))
        .next()
        .unwrap_or_default();
    let mut matches = workflows.iter().filter(|item| {
        commands(item)
            .iter()
            .any(|command| command.eq_ignore_ascii_case(name))
    });
    let first = matches.next();
    ensure!(
        matches.next().is_none(),
        "指令 {name} 对应多个工作流，请手动选择"
    );
    Ok(first)
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HistoryBudget {
    pub(crate) context_window: Option<usize>,
    pub(crate) reserve_tokens: usize,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    #[serde(default)]
    kind: WorkflowKind,
    title: String,
    description: String,
    #[serde(default)]
    commands: Vec<String>,
    #[serde(skip)]
    manual_only: bool,
    instructions: String,
    #[serde(default)]
    ask_user: bool,
    #[serde(default)]
    plan_review: bool,
    #[serde(default)]
    artifact_review: bool,
    #[serde(default)]
    require_artifact: bool,
    #[serde(default)]
    reply_only: bool,
    #[serde(default)]
    conversation_summary: bool,
    #[serde(default)]
    conversation_search: bool,
    #[serde(default)]
    compact_attachment_reads: bool,
    #[serde(default)]
    bounded_attachment_reads: bool,
    recent_turns: Option<usize>,
    #[serde(default)]
    history_budget: BTreeMap<String, HistoryBudget>,
    tool_description: Option<String>,
    mcp_tool: Option<McpTool>,
    mcp_server: Option<McpServer>,
    wiki: Option<wiki::Wiki>,
    semantic: Option<embedding::SemanticConfig>,
    video: Option<video::Renderer>,
}

#[derive(Default)]
pub struct Installed {
    pub workflows: Vec<Workflow>,
    #[cfg(feature = "desktop")]
    pub(crate) disabled_workflows: Vec<DisabledWorkflow>,
    #[cfg(feature = "desktop")]
    pub(crate) services: Vec<ServicePlugin>,
    #[cfg(feature = "desktop")]
    pub(crate) skill_has_previous: BTreeMap<String, bool>,
    pub(crate) web_renderer: Option<Arc<web_query::Renderer>>,
    pub filens: Option<Filens>,
    pub transcriber: Option<media_transcription::Transcriber>,
    pub scheduler: bool,
    pub(crate) system_calendar: bool,
    pub(crate) system_contacts: bool,
    pub(crate) voice_wake: Option<voice_wake::Settings>,
    pub(crate) history_backup: Option<history_backup::Policy>,
    pub(crate) notifications: Option<notifications::Policy>,
    pub(crate) apns: Option<notifications::Apns>,
    pub(crate) fcm: Option<notifications::Fcm>,
    pub(crate) run_diagnostics: bool,
    pub(crate) node_history: bool,
    pub(crate) edge_audit: bool,
    pub(crate) eval_comparison: bool,
    pub(crate) skill_audit: bool,
    pub(crate) skill_sources: bool,
    pub(crate) model_verification: bool,
    pub(crate) desktop_background: bool,
    pub(crate) reply_autoplay: Option<reply_autoplay::Settings>,
    pub(crate) desktop_drafts: bool,
    pub(crate) conversation_navigation: bool,
    pub(crate) artifact_library: bool,
    pub(crate) webhooks: Vec<webhook::Trigger>,
    #[cfg(feature = "desktop")]
    pub(crate) webhook_directory: Option<std::path::PathBuf>,
    pub(crate) workflow_inboxes: Vec<workflow_inbox::Inbox>,
    pub(crate) run_queue: Option<run_queue::Plugin>,
    pub memory: bool,
    pub(crate) knowledge: Option<knowledge::Plugin>,
    pub(crate) knowledge_review_all: bool,
    pub(crate) reflection_review: bool,
    pub(crate) runtime_metrics: bool,
    pub(crate) companion_monitor: bool,
    pub(crate) context_cache: bool,
    pub(crate) context_cache_persistent: bool,
    pub intent: Option<intent::Router>,
    pub ocr: Option<ocr::Ocr>,
    pub models: Vec<ModelPlugin>,
    pub model_usage: bool,
    pub(crate) prompt_guard: bool,
    pub upstream_diagnostics: bool,
    pub errors: Vec<String>,
}

#[cfg(feature = "desktop")]
pub(crate) struct DisabledWorkflow {
    pub(crate) id: String,
    pub(crate) title: String,
}

#[cfg(feature = "desktop")]
pub(crate) struct ServicePlugin {
    pub(crate) id: String,
    pub(crate) manifest: &'static str,
    pub(crate) title: &'static str,
    pub(crate) enabled: bool,
}

const PLUGIN_DISABLED: &str = ".mocon-disabled";
const PLUGIN_ARCHIVE: &str = "plugin-archive";
const WORKFLOW_MANIFEST_LIMIT: u64 = 16 * 1024;
const SERVICE_MANIFESTS: &[(&str, &str)] = &[
    ("model-usage.toml", "模型用量"),
    ("prompt-guard.toml", "外部内容安全标记"),
    ("upstream-diagnostics.toml", "上游错误诊断"),
    ("provider-maintenance.toml", "供应商维护"),
    ("provider-race.toml", "供应商竞速"),
    (knowledge::MANIFEST, "知识页"),
    ("knowledge-review-all.toml", "知识页全库巡检"),
    ("reflection-review.toml", "运行后改进候选"),
    ("runtime-metrics.toml", "运行时指标"),
    ("companion-monitor.toml", "Companion 监控"),
    ("context-cache.toml", "上下文缓存"),
    ("history-backup.toml", "自动历史备份"),
    ("system-calendar.toml", "系统日历"),
    ("system-contacts.toml", "系统联系人"),
    ("voice-wake.toml", "语音唤醒"),
    ("memory.toml", "工作流记忆"),
    ("context-pack.toml", "项目资料包"),
    ("web-render.toml", "公开网页渲染"),
    ("parallel-search.toml", "Parallel 网页搜索"),
    ("notifications.toml", "任务通知"),
    ("run-diagnostics.toml", "运行诊断"),
    ("edge-audit.toml", "设备授权历史"),
    ("eval-comparison.toml", "评测报告对照"),
    ("skill-audit.toml", "技能能力审阅"),
    ("skill-sources.toml", "GitHub 技能来源"),
    ("model-verification.toml", "模型验证"),
    ("desktop-background.toml", "后台运行"),
    ("reply-autoplay.toml", "自动朗读回复"),
    ("desktop-drafts.toml", "草稿恢复"),
    ("conversation-navigation.toml", "会话导航"),
    ("artifact-library.toml", "产物库"),
    ("webhook.toml", "工作流 Webhook"),
    ("run-queue.toml", "任务排队"),
    ("workflow-inbox.toml", "工作流收件箱"),
    ("intent.toml", "工作流推荐"),
    ("scheduler.toml", "计划任务"),
    ("organize-files.toml", "按扩展名整理文件"),
    ("web-action.toml", "操作公开网页"),
    ("window-action.toml", "操作 Windows 窗口"),
    ("transcription.toml", "本机音视频转录"),
    ("ocr.toml", "本机文字识别"),
    ("processor.toml", "filens"),
];

fn load_switch(path: &Path, manifest: &str, kind: &str) -> Result<()> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Manifest {
        version: u8,
        kind: String,
    }

    let bytes = plugin_file(&path.join(manifest), 1024)?;
    let options: Manifest = toml::from_str(std::str::from_utf8(&bytes)?)?;
    ensure!(
        options.version == 1 && options.kind == kind,
        "不支持的插件清单 {manifest}"
    );
    Ok(())
}

fn service_manifest(path: &Path) -> Option<(&'static str, &'static str)> {
    SERVICE_MANIFESTS
        .iter()
        .copied()
        .find(|(manifest, _)| path.join(manifest).exists())
}

fn package_manifest(path: &Path) -> Option<&'static str> {
    let service = service_manifest(path).map(|(manifest, _)| manifest);
    if service.is_none_or(|manifest| manifest == "processor.toml")
        && path.join("model.toml").exists()
    {
        return Some("model.toml");
    }
    service.or_else(|| {
        if path.join("plugin.toml").exists() {
            Some("plugin.toml")
        } else if path.join("SKILL.md").exists() {
            Some("SKILL.md")
        } else {
            let skill = market::active_skill_directory(path).ok()?.join("SKILL.md");
            skill.exists().then_some("SKILL.md")
        }
    })
}

fn plugin_disabled(path: &Path) -> Result<bool> {
    match path.join(PLUGIN_DISABLED).symlink_metadata() {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error).context("无法检查插件启用状态"),
    }
}

pub(crate) fn set_plugin_enabled(root: &Path, id: &str, enabled: bool) -> Result<()> {
    ensure!(valid_plugin_id(id), "无效的插件标识");
    let directory = root.join(id);
    ensure!(
        context_pack::plain_directory(&directory.symlink_metadata().context("找不到插件目录")?),
        "插件须使用普通目录"
    );
    let manifest = package_manifest(&directory).context("找不到工作流或服务插件清单")?;
    ensure!(manifest != "model.toml", "模型供应商连接通过模型配置管理");
    let marker = directory.join(PLUGIN_DISABLED);
    if enabled {
        if service_manifest(&directory).is_none() {
            load_one(&directory)?;
        }
        match std::fs::remove_file(marker) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error).context("无法移除插件停用标记"),
        }
    } else {
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(marker)
        {
            Ok(_) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
            Err(error) => Err(error).context("无法保存插件停用状态"),
        }
    }
}

pub(crate) fn archived(data: &Path) -> Result<Vec<String>> {
    let directory = data.join(PLUGIN_ARCHIVE);
    match directory.symlink_metadata() {
        Ok(metadata) => ensure!(
            context_pack::plain_directory(&metadata),
            "插件归档须使用普通目录"
        ),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    }
    let mut ids = Vec::new();
    for entry in directory.read_dir()? {
        let entry = entry?;
        if let Some(id) = entry.file_name().to_str().filter(|id| valid_plugin_id(id))
            && context_pack::plain_directory(&entry.path().symlink_metadata()?)
            && package_manifest(&entry.path()).is_some_and(|name| name != "model.toml")
        {
            ids.push(id.to_owned());
        }
    }
    ids.sort_unstable();
    Ok(ids)
}

pub(crate) fn move_package(data: &Path, id: &str, restore: bool) -> Result<()> {
    ensure!(valid_plugin_id(id), "无效的插件标识");
    let data = data.canonicalize()?;
    let active = data.join("plugins");
    let archive = data.join(PLUGIN_ARCHIVE);
    let (source, destination) = if restore {
        (&archive, &active)
    } else {
        (&active, &archive)
    };
    ensure!(
        context_pack::plain_directory(&source.symlink_metadata()?),
        "插件须使用普通目录"
    );
    let package = source.join(id);
    ensure!(
        context_pack::plain_directory(&package.symlink_metadata().context("找不到插件目录")?),
        "插件须使用普通目录"
    );
    let manifest = package_manifest(&package).context("找不到工作流或服务插件清单")?;
    ensure!(manifest != "model.toml", "模型供应商连接通过模型配置管理");
    match fs::create_dir(destination) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error).context("无法创建插件目录"),
    }
    ensure!(
        context_pack::plain_directory(&destination.symlink_metadata()?),
        "目标须使用普通目录"
    );
    let target = destination.join(id);
    // ponytail: keep one archived package per ID. The execution lock serializes
    // moves and a same-name destination is refused so both packages can be kept.
    market::vacant_target(&target)?;
    fs::rename(package, &target).with_context(|| format!("无法移至 {}", target.display()))
}

pub fn load(root: &Path) -> Installed {
    let mut installed = Installed::default();
    let mut web_renderer = None;
    let mut parallel_search = None;
    let mut memory_workflows = None;
    let mut inboxes = BTreeMap::new();
    let mut context_bindings = BTreeMap::new();
    let mut conflicting = BTreeSet::new();
    let dirs = match root.read_dir() {
        Ok(dirs) => dirs,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return installed,
        Err(err) => {
            installed.errors.push(format!("无法读取插件目录：{err}"));
            return installed;
        }
    };
    let mut paths = Vec::new();
    for entry in dirs {
        match entry.and_then(|entry| Ok((entry.file_type()?, entry.path()))) {
            Ok((kind, path)) if kind.is_dir() && !market::is_staging(&path) => paths.push(path),
            Ok(_) => {}
            Err(err) => installed.errors.push(format!("无法读取插件项：{err}")),
        }
    }
    paths.sort();
    for path in paths {
        let service = service_manifest(&path);
        if service.is_none_or(|(manifest, _)| manifest == "processor.toml") {
            match ModelPlugin::load(&path) {
                Ok(Some(plugin)) => {
                    installed.models.push(plugin);
                    continue;
                }
                Ok(None) => {}
                Err(err) => {
                    installed
                        .errors
                        .push(format!("{}：{err:#}", path.display()));
                    continue;
                }
            }
        }
        let disabled = match plugin_disabled(&path) {
            Ok(disabled) => disabled,
            Err(error) => {
                installed
                    .errors
                    .push(format!("{}：{error:#}", path.display()));
                continue;
            }
        };
        #[cfg(feature = "desktop")]
        if let Some((manifest, title)) = service
            && let Some(id) = path
                .file_name()
                .and_then(|name| name.to_str())
                .filter(|id| valid_plugin_id(id))
        {
            installed.services.push(ServicePlugin {
                id: id.into(),
                manifest,
                title,
                enabled: !disabled,
            });
        }
        if disabled && service.is_some() {
            continue;
        }
        let manifest = service.map_or("", |(manifest, _)| manifest);
        if let Some(command) = local_command::Kind::for_manifest(manifest) {
            if let Err(error) = command.load(&path) {
                installed
                    .errors
                    .push(format!("{}：{error:#}", path.display()));
            }
            continue;
        }
        if manifest == "provider-race.toml" {
            if let Err(error) = model_gateway::validate_provider_race_plugin(&path) {
                installed
                    .errors
                    .push(format!("{}：{error:#}", path.display()));
            }
            continue;
        }
        if manifest == "provider-maintenance.toml" {
            let validated = if path
                .file_name()
                .is_some_and(|name| name == "provider-maintenance")
            {
                model_gateway::validate_provider_maintenance_plugin(&path)
            } else {
                Err(anyhow::anyhow!(
                    "供应商维护插件目录名须为 provider-maintenance"
                ))
            };
            if let Err(error) = validated {
                installed
                    .errors
                    .push(format!("{}：{error:#}", path.display()));
            }
            continue;
        }
        if manifest == "model-usage.toml" {
            let validated = if path.file_name().is_some_and(|name| name == "model-usage") {
                validate_usage_plugin(&path)
            } else {
                Err(anyhow::anyhow!("模型用量插件目录名须为 model-usage"))
            };
            match validated {
                Ok(()) => installed.model_usage = true,
                Err(error) => installed
                    .errors
                    .push(format!("{}：{error:#}", path.display())),
            }
            continue;
        }
        if manifest == "prompt-guard.toml" {
            match load_switch(&path, manifest, "prompt-guard") {
                Ok(()) if !installed.prompt_guard => installed.prompt_guard = true,
                Ok(()) => installed
                    .errors
                    .push("只能启用一份外部内容安全标记插件".into()),
                Err(error) => installed
                    .errors
                    .push(format!("{}：{error:#}", path.display())),
            }
            continue;
        }
        if manifest == "upstream-diagnostics.toml" {
            let validated = if path
                .file_name()
                .is_some_and(|name| name == "upstream-diagnostics")
            {
                validate_upstream_diagnostics_plugin(&path)
            } else {
                Err(anyhow::anyhow!(
                    "上游错误诊断插件目录名须为 upstream-diagnostics"
                ))
            };
            match validated {
                Ok(()) => installed.upstream_diagnostics = true,
                Err(error) => installed
                    .errors
                    .push(format!("{}：{error:#}", path.display())),
            }
            continue;
        }
        if manifest == knowledge::MANIFEST {
            match knowledge::load(&path) {
                Ok(plugin) if installed.knowledge.is_none() => installed.knowledge = Some(plugin),
                Ok(_) => installed.errors.push("只能启用一份知识页插件".into()),
                Err(err) => installed
                    .errors
                    .push(format!("{}：{err:#}", path.display())),
            }
            continue;
        }
        if manifest == "knowledge-review-all.toml" {
            match load_switch(&path, manifest, "knowledge-review-all") {
                Ok(()) if !installed.knowledge_review_all => installed.knowledge_review_all = true,
                Ok(()) => installed
                    .errors
                    .push("只能启用一份知识页全库巡检插件".into()),
                Err(error) => installed
                    .errors
                    .push(format!("{}：{error:#}", path.display())),
            }
            continue;
        }
        if manifest == "reflection-review.toml" {
            match load_switch(&path, manifest, "reflection-review") {
                Ok(()) if !installed.reflection_review => installed.reflection_review = true,
                Ok(()) => installed
                    .errors
                    .push("只能启用一份运行后改进候选插件".into()),
                Err(error) => installed
                    .errors
                    .push(format!("{}：{error:#}", path.display())),
            }
            continue;
        }
        if manifest == "runtime-metrics.toml" {
            match load_switch(&path, manifest, "runtime-metrics") {
                Ok(()) if !installed.runtime_metrics => installed.runtime_metrics = true,
                Ok(()) => installed.errors.push("只能启用一份运行时指标插件".into()),
                Err(error) => installed
                    .errors
                    .push(format!("{}：{error:#}", path.display())),
            }
            continue;
        }
        if manifest == "companion-monitor.toml" {
            match load_switch(&path, manifest, "companion-monitor") {
                Ok(()) if !installed.companion_monitor => installed.companion_monitor = true,
                Ok(()) => installed
                    .errors
                    .push("只能启用一份 Companion 监控插件".into()),
                Err(error) => installed
                    .errors
                    .push(format!("{}：{error:#}", path.display())),
            }
            continue;
        }
        if manifest == "context-cache.toml" {
            match context_cache::load(&path) {
                Ok(config) if !installed.context_cache => {
                    installed.context_cache = true;
                    installed.context_cache_persistent = config.persistent;
                }
                Ok(_) => installed.errors.push("只能启用一份上下文缓存插件".into()),
                Err(error) => installed
                    .errors
                    .push(format!("{}：{error:#}", path.display())),
            }
            continue;
        }
        if manifest == "history-backup.toml" {
            match history_backup::load(&path) {
                Ok(policy) if installed.history_backup.is_none() => {
                    installed.history_backup = Some(policy)
                }
                Ok(_) => installed.errors.push("只能启用一份自动历史备份插件".into()),
                Err(err) => installed
                    .errors
                    .push(format!("{}：{err:#}", path.display())),
            }
            continue;
        }
        if manifest == "system-calendar.toml" {
            match system_calendar::load(&path) {
                Ok(()) => {
                    installed.system_calendar = cfg!(all(target_os = "macos", feature = "desktop"))
                }
                Err(err) => installed
                    .errors
                    .push(format!("{}：{err:#}", path.display())),
            }
            continue;
        }
        if manifest == "system-contacts.toml" {
            match system_contacts::load(&path) {
                Ok(()) => installed.system_contacts = true,
                Err(err) => installed
                    .errors
                    .push(format!("{}：{err:#}", path.display())),
            }
            continue;
        }
        if manifest == "voice-wake.toml" {
            match voice_wake::load(&path) {
                Ok(settings) if installed.voice_wake.is_none() => {
                    installed.voice_wake =
                        cfg!(all(target_os = "macos", feature = "desktop")).then_some(settings);
                }
                Ok(_) => installed.errors.push("只能启用一份语音唤醒插件".into()),
                Err(err) => installed
                    .errors
                    .push(format!("{}：{err:#}", path.display())),
            }
            continue;
        }
        if manifest == "memory.toml" {
            match memory::load(&path) {
                Ok(workflows) if memory_workflows.is_none() => memory_workflows = Some(workflows),
                Ok(_) => installed.errors.push("只能启用一份工作流记忆插件".into()),
                Err(err) => installed
                    .errors
                    .push(format!("{}：{err:#}", path.display())),
            }
            continue;
        }
        if manifest == "context-pack.toml" {
            match context_pack::Pack::load(&path) {
                Ok((pack, workflows)) => {
                    let pack = Arc::new(pack);
                    for workflow in workflows {
                        if context_bindings
                            .insert(workflow.clone(), Arc::clone(&pack))
                            .is_some()
                            && conflicting.insert(workflow.clone())
                        {
                            installed
                                .errors
                                .push(format!("工作流 {workflow} 同时绑定了多份项目资料包"));
                        }
                    }
                }
                Err(err) => installed
                    .errors
                    .push(format!("{}：{err:#}", path.display())),
            }
            continue;
        }
        if manifest == "web-render.toml" {
            match load_web_renderer(&path) {
                Ok(renderer) if web_renderer.is_none() => web_renderer = Some(Arc::new(renderer)),
                Ok(_) => installed.errors.push("只能启用一份网页渲染插件".into()),
                Err(err) => installed
                    .errors
                    .push(format!("{}：{err:#}", path.display())),
            }
            continue;
        }
        if manifest == "parallel-search.toml" {
            match web_search::load_parallel(&path) {
                Ok(search) if parallel_search.is_none() => parallel_search = Some(search),
                Ok(_) => installed
                    .errors
                    .push("只能启用一份 Parallel 网页搜索插件".into()),
                Err(err) => installed
                    .errors
                    .push(format!("{}：{err:#}", path.display())),
            }
            continue;
        }
        if manifest == "notifications.toml" {
            match notifications::load(&path) {
                Ok((policy, manifest)) if installed.notifications.is_none() => {
                    installed.notifications = Some(policy);
                    match manifest.apns.map(notifications::Apns::load).transpose() {
                        Ok(apns) => installed.apns = apns,
                        Err(error) => installed
                            .errors
                            .push(format!("{}：{error:#}", path.display())),
                    }
                    match manifest.fcm.map(notifications::Fcm::load).transpose() {
                        Ok(fcm) => installed.fcm = fcm,
                        Err(error) => installed
                            .errors
                            .push(format!("{}：{error:#}", path.display())),
                    }
                }
                Ok(_) => installed.errors.push("只能启用一份任务通知插件".into()),
                Err(err) => installed
                    .errors
                    .push(format!("{}：{err:#}", path.display())),
            }
            continue;
        }
        if manifest == "run-diagnostics.toml" {
            match run_diagnostics::load(&path) {
                Ok(node_history) if !installed.run_diagnostics => {
                    installed.run_diagnostics = true;
                    installed.node_history = node_history;
                }
                Ok(_) => installed.errors.push("只能启用一份运行诊断插件".into()),
                Err(err) => installed
                    .errors
                    .push(format!("{}：{err:#}", path.display())),
            }
            continue;
        }
        if manifest == "reply-autoplay.toml" {
            match reply_autoplay::load(&path) {
                Ok(settings) if installed.reply_autoplay.is_none() => {
                    installed.reply_autoplay = Some(settings)
                }
                Ok(_) => installed.errors.push("只能启用一份自动朗读回复插件".into()),
                Err(error) => installed
                    .errors
                    .push(format!("{}：{error:#}", path.display())),
            }
            continue;
        }
        let service_switch = match manifest {
            "edge-audit.toml" => Some((&mut installed.edge_audit, "edge-audit", "设备授权历史")),
            "eval-comparison.toml" => Some((
                &mut installed.eval_comparison,
                "eval-comparison",
                "评测报告对照",
            )),
            "skill-audit.toml" => Some((&mut installed.skill_audit, "skill-audit", "技能能力审阅")),
            "skill-sources.toml" => Some((
                &mut installed.skill_sources,
                "skill-sources",
                "GitHub 技能来源",
            )),
            "model-verification.toml" => Some((
                &mut installed.model_verification,
                "model-verification",
                "模型验证",
            )),
            "desktop-background.toml" => Some((
                &mut installed.desktop_background,
                "desktop-background",
                "后台运行",
            )),
            "desktop-drafts.toml" => {
                Some((&mut installed.desktop_drafts, "desktop-drafts", "草稿恢复"))
            }
            "conversation-navigation.toml" => Some((
                &mut installed.conversation_navigation,
                "conversation-navigation",
                "会话导航",
            )),
            "artifact-library.toml" => Some((
                &mut installed.artifact_library,
                "artifact-library",
                "产物库",
            )),
            _ => None,
        };
        if let Some((enabled, kind, title)) = service_switch {
            let result = if kind == "model-verification" {
                model_gateway::validate_model_verification_plugin(&path)
            } else {
                load_switch(&path, manifest, kind)
            };
            match result {
                Ok(()) if !*enabled => *enabled = true,
                Ok(()) => installed.errors.push(format!("只能启用一份{title}插件")),
                Err(err) => installed
                    .errors
                    .push(format!("{}：{err:#}", path.display())),
            }
            continue;
        }
        if manifest == "webhook.toml" {
            match webhook::load(&path) {
                Ok(triggers) if installed.webhooks.is_empty() => {
                    installed.webhooks = triggers;
                    #[cfg(feature = "desktop")]
                    {
                        installed.webhook_directory = Some(path);
                    }
                }
                Ok(_) => installed
                    .errors
                    .push("只能启用一份工作流 Webhook 插件".into()),
                Err(err) => installed
                    .errors
                    .push(format!("{}：{err:#}", path.display())),
            }
            continue;
        }
        if manifest == "run-queue.toml" {
            match run_queue::load(&path) {
                Ok(plugin) if installed.run_queue.is_none() => installed.run_queue = Some(plugin),
                Ok(_) => installed.errors.push("只能启用一份任务排队插件".into()),
                Err(err) => installed
                    .errors
                    .push(format!("{}：{err:#}", path.display())),
            }
            continue;
        }
        if manifest == "workflow-inbox.toml" {
            match workflow_inbox::load(&path) {
                Ok(inbox) => {
                    use std::collections::btree_map::Entry;
                    match inboxes.entry(inbox.directory.clone()) {
                        Entry::Vacant(entry) => {
                            entry.insert(Some(inbox));
                        }
                        Entry::Occupied(mut entry) => {
                            if entry.insert(None).is_some() {
                                installed.errors.push(format!(
                                    "收件目录有多份清单，已停用：{}",
                                    entry.key().display()
                                ));
                            }
                        }
                    }
                }
                Err(err) => installed
                    .errors
                    .push(format!("{}：{err:#}", path.display())),
            }
            continue;
        }
        if manifest == "intent.toml" {
            match intent::Router::load(&path) {
                Ok(router) if installed.intent.is_none() => installed.intent = Some(router),
                Ok(_) => installed.errors.push("只能启用一份工作流推荐插件".into()),
                Err(err) => installed
                    .errors
                    .push(format!("{}：{err:#}", path.display())),
            }
            continue;
        }
        if manifest == "scheduler.toml" {
            match scheduler::load(&path) {
                Ok(()) if !installed.scheduler => installed.scheduler = true,
                Ok(()) => installed.errors.push("只能启用一份计划任务插件".into()),
                Err(err) => installed
                    .errors
                    .push(format!("{}：{err:#}", path.display())),
            }
            continue;
        }
        if manifest == "transcription.toml" {
            let transcriber =
                plugin_file(&path.join("transcription.toml"), 4096).and_then(|manifest| {
                    media_transcription::Transcriber::configure(
                        &path,
                        std::str::from_utf8(&manifest)?,
                    )
                });
            match transcriber {
                Ok(transcriber) if installed.transcriber.is_none() => {
                    installed.transcriber = Some(transcriber)
                }
                Ok(_) => installed.errors.push("只能启用一份音视频转录插件".into()),
                Err(err) => installed
                    .errors
                    .push(format!("{}：{err:#}", path.display())),
            }
            continue;
        }
        if manifest == "ocr.toml" {
            match ocr::Ocr::load(&path) {
                Ok(ocr) if installed.ocr.is_none() => installed.ocr = Some(ocr),
                Ok(_) => installed.errors.push("只能启用一份 OCR 插件".into()),
                Err(err) => installed
                    .errors
                    .push(format!("{}：{err:#}", path.display())),
            }
            continue;
        }
        if manifest == "processor.toml" {
            match Filens::load(&path) {
                Ok(processor) if installed.filens.is_none() => installed.filens = Some(processor),
                Ok(_) => installed.errors.push("只能启用一份 filens 文件插件".into()),
                Err(err) => installed
                    .errors
                    .push(format!("{}：{err:#}", path.display())),
            }
            continue;
        }
        #[cfg(feature = "desktop")]
        if let Some(id) = path
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|id| valid_plugin_id(id))
            && let Some(has_previous) = market::skill_version_controls(&path)
        {
            installed
                .skill_has_previous
                .insert(id.to_owned(), has_previous);
        }
        if disabled {
            #[cfg(feature = "desktop")]
            if let Some(id) = path
                .file_name()
                .and_then(|name| name.to_str())
                .filter(|id| valid_plugin_id(id))
            {
                let title = workflow_manifest(&path, id)
                    .ok()
                    .map(|(manifest, _)| manifest.title)
                    .filter(|title| !title.trim().is_empty() && title.chars().count() <= 48)
                    .unwrap_or_else(|| id.to_owned());
                installed.disabled_workflows.push(DisabledWorkflow {
                    id: id.into(),
                    title,
                });
            }
            continue;
        }
        match load_one(&path) {
            Ok(entry) => installed.workflows.push(entry),
            Err(err) => installed
                .errors
                .push(format!("{}：{err:#}", path.display())),
        }
    }
    // DRJ is the primary public-web backend. Parallel remains an explicit
    // fallback for installations that do not ship the DRJ workflow.
    let search = installed
        .workflows
        .iter()
        .find_map(|workflow| {
            (workflow.id == "drj")
                .then(|| workflow.mcp_server.as_ref())
                .flatten()
                .and_then(McpServer::drj_search)
        })
        .or(parallel_search);
    if let Some(search) = search {
        for workflow in &mut installed.workflows {
            if matches!(
                workflow.kind,
                WorkflowKind::WebLookup
                    | WorkflowKind::MultiSourceResearch
                    | WorkflowKind::DecisionMemo
            ) {
                workflow.web_search = Some(search.clone());
            }
        }
    }
    if let Err(error) = mcp::attach_grants(root, &mut installed.workflows, web_renderer.as_ref()) {
        installed.errors.push(format!("MCP 能力授权：{error:#}"));
    }
    if let Some(renderer) = web_renderer {
        for workflow in &mut installed.workflows {
            if matches!(
                workflow.kind,
                WorkflowKind::WebLookup
                    | WorkflowKind::MultiSourceResearch
                    | WorkflowKind::DecisionMemo
                    | WorkflowKind::Software
                    | WorkflowKind::WebAccessibility
                    | WorkflowKind::PdfReport
                    | WorkflowKind::WebFormInspection
                    | WorkflowKind::WebFormPrefill
            ) {
                workflow.web_renderer = Some(Arc::clone(&renderer));
            }
        }
        installed.web_renderer = Some(renderer);
    }
    for workflow in &mut installed.workflows {
        if workflow.generation().is_some() {
            continue;
        }
        if workflow.kind == WorkflowKind::PdfForm {
            workflow.pdf_forms = installed.filens.as_ref().and_then(Filens::pdf_forms);
            continue;
        }
        if !conflicting.contains(&workflow.id)
            && let Some(project) = context_bindings.remove(&workflow.id)
        {
            if project.is_git() != (workflow.kind == WorkflowKind::CodePatch) {
                installed
                    .errors
                    .push(format!("{}：Git 快照只能绑定代码补丁工作流", workflow.id));
                continue;
            }
            workflow.context_pack = Some(if let Some(skill) = &workflow.context_pack {
                let mut combined = project.as_ref().clone();
                combined.files.extend(skill.files.iter().cloned());
                Arc::new(combined)
            } else {
                project
            });
        }
        if let Some(settings) = &memory_workflows
            && settings.workflows.contains(&workflow.id)
        {
            workflow.memory = true;
            workflow.semantic_memory = settings.semantic.clone();
            workflow.memory_review = settings.review;
        }
    }
    for workflow in &mut installed.workflows {
        workflow.prompt_guard = installed.prompt_guard;
    }
    installed.workflow_inboxes = inboxes.into_values().flatten().collect();
    installed.memory = memory_workflows.is_some();
    installed
}

fn load_web_renderer(path: &Path) -> Result<web_query::Renderer> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Manifest {
        version: u8,
        kind: String,
        browser: PathBuf,
        node: Option<PathBuf>,
        #[serde(default)]
        fallback_on_empty_html: bool,
    }
    let bytes = plugin_file(&path.join("web-render.toml"), 4096)?;
    let manifest: Manifest = toml::from_str(std::str::from_utf8(&bytes)?)?;
    ensure!(
        manifest.version == 1 && manifest.kind == "web-render",
        "不支持的网页渲染插件清单"
    );
    Ok(web_query::Renderer::new(
        std::path::absolute(path)?,
        manifest.browser,
        manifest.node.unwrap_or_else(|| "node".into()),
    )?
    .with_fallback_on_empty_html(manifest.fallback_on_empty_html))
}

pub(crate) fn valid_plugin_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 48
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

const SKILL_LIMIT: u64 = 64 * 1024;

fn parse_skill(source: &[u8]) -> Result<Manifest> {
    #[derive(Deserialize)]
    struct Metadata {
        name: String,
        description: String,
        model_invocable: Option<yaml_serde::Value>,
        #[serde(rename = "disable-model-invocation")]
        disable_model_invocation: Option<yaml_serde::Value>,
    }

    let source = std::str::from_utf8(source)?.trim_start_matches('\u{feff}');
    let mut lines = source.split_inclusive('\n');
    let delimiter = |line: &str| line.trim_end_matches(['\r', '\n']) == "---";
    ensure!(
        lines.next().is_some_and(delimiter),
        "SKILL.md 缺少 YAML 头部"
    );
    let metadata: String = lines.by_ref().take_while(|line| !delimiter(line)).collect();
    ensure!(
        metadata.len() <= 8 * 1024,
        "SKILL.md 的 YAML 头部超过 8 KiB"
    );
    let instructions: String = lines.collect();
    let instructions = instructions.trim();
    ensure!(!instructions.is_empty(), "SKILL.md 缺少 Markdown 正文");
    let Metadata {
        name,
        description,
        model_invocable,
        disable_model_invocation,
    } = yaml_serde::from_str(&metadata).context("无法读取 SKILL.md 的 YAML 头部")?;
    let flag = |key: &str, value: Option<yaml_serde::Value>| {
        value
            .map(|value| {
                let boolean = match value {
                    yaml_serde::Value::Bool(flag) => Some(flag),
                    yaml_serde::Value::String(text) => {
                        match text.trim().to_ascii_lowercase().as_str() {
                            "true" | "yes" | "1" => Some(true),
                            "false" | "no" | "0" => Some(false),
                            _ => None,
                        }
                    }
                    _ => match value.as_u64() {
                        Some(0) => Some(false),
                        Some(1) => Some(true),
                        _ => None,
                    },
                };
                boolean.with_context(|| format!("SKILL.md 的 {key} 须为布尔值"))
            })
            .transpose()
    };
    let model_invocable = flag("model_invocable", model_invocable)?.unwrap_or(true);
    let disable_model_invocation =
        flag("disable-model-invocation", disable_model_invocation)?.unwrap_or(false);
    ensure!(
        valid_plugin_id(&name),
        "SKILL.md 的 name 须为 1–48 位小写字母、数字或连字符"
    );
    ensure!(
        !description.trim().is_empty(),
        "SKILL.md 的 description 不能为空"
    );
    // ponytail: a skill is one prompt workflow. Add declared resources if a real
    // workflow needs more than its instructions and the existing attachment tools.
    Ok(Manifest {
        version: 1,
        manual_only: disable_model_invocation || !model_invocable,
        title: name,
        description: description
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(160)
            .collect(),
        instructions: instructions.into(),
        ..Manifest::default()
    })
}

fn workflow_manifest(path: &Path, id: &str) -> Result<(Manifest, Option<(PathBuf, Vec<u8>)>)> {
    match plugin_file(&path.join("plugin.toml"), WORKFLOW_MANIFEST_LIMIT) {
        Ok(raw) => Ok((toml::from_str(std::str::from_utf8(&raw)?)?, None)),
        Err(error)
            if error
                .downcast_ref::<std::io::Error>()
                .is_some_and(|error| error.kind() == std::io::ErrorKind::NotFound) =>
        {
            let directory = market::active_skill_directory(path)?;
            let document = plugin_file(&directory.join("SKILL.md"), SKILL_LIMIT)?;
            let skill = parse_skill(&document)?;
            ensure!(skill.title == id, "SKILL.md 的 name 须与插件目录名一致");
            Ok((skill, Some((directory, document))))
        }
        Err(error) => Err(error),
    }
}

fn load_one(path: &Path) -> Result<Workflow> {
    let id = path
        .file_name()
        .and_then(|name| name.to_str())
        .context("无效的插件标识")?;
    ensure!(
        valid_plugin_id(id),
        "插件目录名须使用小写字母、数字或连字符"
    );
    let (manifest, skill_directory) = workflow_manifest(path, id)?;
    workflow_from_manifest(path, id, manifest, skill_directory)
}

#[cfg(feature = "desktop")]
pub(crate) fn save_conversation_history_turns(
    root: &Path,
    id: &str,
    previous: Option<usize>,
    turns: Option<usize>,
) -> Result<()> {
    ensure!(valid_plugin_id(id), "无效的插件标识");
    let directory = root.join(id);
    ensure!(
        context_pack::plain_directory(&directory.symlink_metadata()?),
        "插件须使用普通目录"
    );
    let path = directory.join("plugin.toml");
    let source = plugin_file(&path, WORKFLOW_MANIFEST_LIMIT)?;
    let source_text = std::str::from_utf8(&source)?;
    let current: Manifest = toml::from_str(source_text)?;
    ensure!(
        current.conversation_search || current.kind == WorkflowKind::ConversationSearch,
        "当前工作流未启用会话回查"
    );
    ensure!(
        current.recent_turns == previous,
        "清单已修改，请先重新加载插件"
    );
    if turns == previous {
        return Ok(());
    }

    let mut document = source_text.parse::<toml_edit::DocumentMut>()?;
    if let Some(turns) = turns {
        let mut value = toml_edit::Value::from(i64::try_from(turns)?);
        if let Some(old) = document
            .get("recent_turns")
            .and_then(toml_edit::Item::as_value)
        {
            *value.decor_mut() = old.decor().clone();
        }
        document["recent_turns"] = toml_edit::Item::Value(value);
    } else {
        document.remove("recent_turns");
    }
    let updated = document.to_string();
    ensure!(
        updated.len() as u64 <= WORKFLOW_MANIFEST_LIMIT,
        "插件文件超过大小上限"
    );
    workflow_from_manifest(&directory, id, toml::from_str(&updated)?, None)?;
    // ponytail: desktop edits hold the execution lock. Recheck the input to catch
    // external edits made during validation, then publish the change atomically.
    ensure!(
        plugin_file(&path, WORKFLOW_MANIFEST_LIMIT)? == source,
        "清单已修改，请先重新加载插件"
    );
    crate::store::atomic_write(&path, updated.as_bytes())
}

fn workflow_from_manifest(
    path: &Path,
    id: &str,
    manifest: Manifest,
    skill_directory: Option<(PathBuf, Vec<u8>)>,
) -> Result<Workflow> {
    let (skill_revision, references, prepared_pdf, prepared_operations) =
        if let Some((directory, document)) = skill_directory {
            let (revision, references, bridge, operations) =
                market::skill_context(&directory, id, &document)?;
            (Some(revision), references, bridge, operations)
        } else {
            (None, None, None, Vec::new())
        };
    ensure!(manifest.version == 1, "不支持的插件版本");
    ensure!(
        !manifest.title.trim().is_empty() && manifest.title.chars().count() <= 48,
        "插件标题须为 1–48 个字符"
    );
    ensure!(
        !manifest.description.trim().is_empty() && manifest.description.chars().count() <= 160,
        "插件说明须为 1–160 个字符"
    );
    ensure!(
        !manifest.instructions.trim().is_empty(),
        "插件任务指令不能为空"
    );
    let mut commands = BTreeSet::new();
    ensure!(
        manifest.commands.len() <= 8
            && manifest.commands.iter().all(|alias| {
                alias.strip_prefix('/').is_some_and(|name| {
                    (1..=48).contains(&name.chars().count())
                        && name
                            .chars()
                            .all(|ch| ch.is_alphanumeric() || matches!(ch, '-' | '_'))
                }) && commands.insert(alias.to_ascii_lowercase())
            }),
        "最多可声明 8 个斜杠指令，名称须唯一且由字母、数字、连字符或下划线组成"
    );
    ensure!(
        manifest.commands.is_empty() || !manifest.kind.is_native_file(),
        "直接处理本机文件的工作流使用其原有指令格式"
    );
    ensure!(
        !manifest.require_artifact || manifest.kind == WorkflowKind::Prompt,
        "仅普通工作流可声明 require_artifact"
    );
    ensure!(
        !manifest.reply_only
            || (matches!(
                manifest.kind,
                WorkflowKind::Prompt | WorkflowKind::ConversationSearch
            ) && !manifest.require_artifact
                && !manifest.artifact_review),
        "reply_only 仅适用于无需生成或审阅产物的普通和会话回查工作流"
    );
    ensure!(
        !manifest.artifact_review
            || matches!(
                manifest.kind,
                WorkflowKind::Prompt | WorkflowKind::ConversationSearch
            ),
        "仅普通和会话回查工作流可声明 artifact_review"
    );
    ensure!(
        manifest.kind != WorkflowKind::StructuredForm || manifest.ask_user,
        "结构化表单须启用 ask_user"
    );
    ensure!(
        !manifest.kind.is_native_file()
            || (manifest.tool_description.is_some() == (manifest.kind == WorkflowKind::TextTool)
                && !manifest.ask_user
                && !manifest.plan_review
                && !manifest.conversation_summary),
        "本机文件工作流只处理本轮文本，仅 text-tool 需要 tool_description"
    );
    ensure!(
        manifest.kind.generation().is_none()
            || (!manifest.ask_user
                && !manifest.plan_review
                && !manifest.conversation_summary
                && manifest.tool_description.is_none()),
        "媒体生成工作流不使用模型工具、计划确认或历史摘要"
    );
    ensure!(
        !manifest.conversation_summary || manifest.kind != WorkflowKind::QuoteComparison,
        "对比报价工作流使用本轮附件，不能装入历史摘要"
    );
    ensure!(
        !manifest.compact_attachment_reads || manifest.kind == WorkflowKind::Prompt,
        "仅普通工作流可声明 compact_attachment_reads"
    );
    ensure!(
        !manifest.bounded_attachment_reads || manifest.kind == WorkflowKind::Prompt,
        "仅普通工作流可声明 bounded_attachment_reads"
    );
    let conversation_search =
        manifest.conversation_search || manifest.kind == WorkflowKind::ConversationSearch;
    ensure!(
        !conversation_search
            || (!manifest.kind.is_native_file()
                && manifest.kind.generation().is_none()
                && manifest.kind.page_inspection_tool().is_none()
                && !matches!(
                    manifest.kind,
                    WorkflowKind::QuoteComparison
                        | WorkflowKind::WebFormPrefill
                        | WorkflowKind::PdfForm
                )),
        "会话回查需要支持读取历史的模型工作流"
    );
    if let Some(turns) = manifest.recent_turns {
        ensure!(
            conversation_search && (1..=crate::run::HISTORY_TURNS).contains(&turns),
            "recent_turns 需要启用会话回查，须为 1–{}",
            crate::run::HISTORY_TURNS
        );
    }
    ensure!(
        manifest.history_budget.is_empty() || conversation_search,
        "history_budget 需要启用会话回查"
    );
    for (alias, budget) in &manifest.history_budget {
        ensure!(
            !alias.trim().is_empty() && alias.len() <= 128 && !alias.chars().any(char::is_control),
            "history_budget 需要有效的模型路由别名"
        );
        ensure!(
            budget.reserve_tokens > 0
                && budget
                    .context_window
                    .is_none_or(|window| budget.reserve_tokens < window),
            "history_budget.{alias} 的 reserve_tokens 须大于 0，显式设置 context_window 时须小于它"
        );
    }
    ensure!(
        (manifest.kind.page_inspection_tool().is_none()
            && manifest.kind != WorkflowKind::WebFormPrefill)
            || (!manifest.ask_user
                && !manifest.plan_review
                && !manifest.conversation_summary
                && manifest.tool_description.is_none()),
        "网页检查只读取本轮指定网页"
    );
    ensure!(
        manifest.kind != WorkflowKind::OfflineWiki || manifest.wiki.is_some(),
        "离线 Wiki 工作流需要 [wiki] 配置"
    );
    ensure!(
        manifest.wiki.is_none()
            || matches!(
                manifest.kind,
                WorkflowKind::OfflineWiki | WorkflowKind::MultiSourceResearch
            ),
        "只有离线 Wiki 和多来源研究工作流可配置 [wiki]"
    );
    ensure!(
        manifest.semantic.is_none() || manifest.kind == WorkflowKind::LocalSearch,
        "只有本地资料检索工作流可配置 [semantic]"
    );
    let declares_mcp = manifest.mcp_tool.is_some() || manifest.mcp_server.is_some();
    let reserved_mcp_name = conversation_search.then_some(conversation_search::NAME);
    ensure!(
        matches!(
            manifest.kind,
            WorkflowKind::VideoComposition | WorkflowKind::LocalVideo
        ) == manifest.video.is_some(),
        "视频合成和本机视频工作流需要 [video] 配置"
    );
    ensure!(
        !declares_mcp
            || (manifest.kind == WorkflowKind::Prompt
                && manifest.tool_description.is_none()
                && !(manifest.mcp_tool.is_some() && manifest.mcp_server.is_some())),
        "仅普通工作流可声明 MCP 工具，且每个工作流只声明一种工具"
    );
    let tool = manifest
        .tool_description
        .map(|description| -> Result<_> {
            ensure!(
                !description.trim().is_empty() && description.chars().count() <= 256,
                "工具说明须为 1–256 个字符"
            );
            let bytes = plugin_file(&path.join("tool.wasm"), 256 * 1024)?;
            Ok((description, Arc::from(bytes)))
        })
        .transpose()?;
    Ok(Workflow {
        id: id.into(),
        skill_revision,
        manual_only: manifest.manual_only,
        title: manifest.title,
        description: manifest.description,
        commands: manifest.commands,
        instructions: if prepared_pdf == Some(skill_pdf::Bridge::Classic) {
            "处理用户本轮上传的 PDF。查页数、提取正文、合并时调用对应的 prepared_pdf 工具。多个文件用本轮附件编号标明所选文件和顺序。报告实际结果。查阅其它 PDF 流程时使用技能资料。".into()
        } else {
            manifest.instructions
        },
        ask_user: manifest.ask_user,
        plan_review: manifest.plan_review,
        artifact_review: manifest.artifact_review,
        require_artifact: manifest.require_artifact,
        reply_only: manifest.reply_only,
        conversation_summary: manifest.conversation_summary,
        conversation_search,
        prompt_guard: false,
        compact_attachment_reads: manifest.compact_attachment_reads,
        bounded_attachment_reads: manifest.bounded_attachment_reads,
        recent_turns: manifest.recent_turns,
        history_budget: manifest.history_budget,
        tool,
        mcp_tool: manifest
            .mcp_tool
            .map(|tool| tool.validate(reserved_mcp_name))
            .transpose()?,
        mcp_server: manifest
            .mcp_server
            .map(|server| server.validate(path, reserved_mcp_name))
            .transpose()?,
        kind: manifest.kind,
        web_renderer: None,
        web_search: None,
        wiki: manifest.wiki.map(wiki::Wiki::validate).transpose()?,
        context_pack: references.map(Arc::new),
        memory: false,
        semantic_memory: None,
        memory_review: false,
        library_semantic: manifest
            .semantic
            .map(|config| embedding::Semantic::new(config, false))
            .transpose()?
            .map(Arc::new),
        video: manifest
            .video
            .map(|settings| settings.resolve(path))
            .transpose()?,
        pdf_forms: None,
        prepared_pdf,
        prepared_operations,
    })
}

fn service_endpoint(value: &str) -> Result<Url> {
    let url = Url::parse(value)?;
    let loopback = match url.host() {
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        _ => false,
    };
    ensure!(
        (url.scheme() == "https" || (url.scheme() == "http" && loopback))
            && url.has_host()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none(),
        "服务地址须使用 HTTPS 或字面回环 IP 的 HTTP，地址不能包含凭据、查询或片段"
    );
    Ok(url)
}

fn validate_env(name: Option<&str>) -> Result<()> {
    if let Some(name) = name {
        ensure!(
            !name.is_empty()
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_'),
            "服务环境变量名无效"
        );
    }
    Ok(())
}

fn plugin_file(path: &Path, limit: u64) -> Result<Vec<u8>> {
    ensure!(path.symlink_metadata()?.is_file(), "插件包只接受普通文件");
    let mut data = Vec::new();
    fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut data)?;
    ensure!(data.len() as u64 <= limit, "插件文件超过大小上限");
    Ok(data)
}

pub fn transform(wasm: &[u8], input: &str) -> Result<String> {
    const LIMIT: usize = 16 * 1024;
    ensure!(input.len() <= LIMIT, "插件输入超过 16 KiB");
    let mut config = Config::default();
    config.consume_fuel(true);
    let engine = Engine::new(&config);
    let module = Module::new(&engine, wasm)?;
    // ponytail: a fresh instance per call keeps plugins stateless. Reuse compiled
    // modules if repetitive calls make validation measurable.
    let mut store = Store::new(
        &engine,
        StoreLimitsBuilder::new()
            .memory_size(1024 * 1024)
            .memories(1)
            .tables(1)
            .table_elements(256)
            .instances(1)
            .build(),
    );
    store.limiter(|limits| limits);
    store.set_fuel(2_000_000)?;
    let instance = Linker::new(&engine)
        .instantiate(&mut store, &module)?
        .start(&mut store)?;
    let memory = instance
        .get_memory(&store, "memory")
        .context("插件缺少 memory")?;
    let buffer = instance.get_typed_func::<(), i32>(&store, "buffer")?;
    let run = instance.get_typed_func::<i32, i32>(&store, "run")?;
    let offset = usize::try_from(buffer.call(&mut store, ())?)?;
    memory.write(&mut store, offset, input.as_bytes())?;
    let length = run.call(&mut store, input.len() as i32)?;
    ensure!(length >= 0, "插件无法处理这段文本");
    let length = length as usize;
    ensure!(length <= LIMIT, "插件输出超过 16 KiB");
    let mut output = vec![0; length];
    memory.read(&store, offset, &mut output)?;
    Ok(String::from_utf8(output)?)
}

pub(crate) fn run_text_tool(root: &Path, id: &str, text: &str) -> Result<String> {
    ensure!(valid_plugin_id(id), "插件标识无效");
    let path = root.join(id);
    ensure!(path.symlink_metadata()?.is_dir(), "插件目录无效");
    ensure!(!plugin_disabled(&path)?, "工作流已停用");
    let (_, wasm) = load_one(&path)?.tool.context("此插件未声明本机文本工具")?;
    transform(&wasm, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automation_references_lists_enabled_entries_even_for_a_missing_workflow()
    -> anyhow::Result<()> {
        use crate::{plugins, store::History};
        use std::fs;

        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let inbox = root.join("incoming");
        fs::create_dir(&inbox)?;
        let install = |id: &str, file: &str, manifest: &str| -> anyhow::Result<()> {
            let path = root.join("plugins").join(id);
            fs::create_dir_all(&path)?;
            fs::write(path.join(file), manifest)?;
            Ok(())
        };
        install("scheduler", "scheduler.toml", "version=1\nkind='scheduler'")?;
        install(
            "inbox",
            "workflow-inbox.toml",
            &format!(
                "version=1\nkind='workflow-inbox'\ndirectory={}\nextensions=['txt']\nprompt='read'\nworkflow='intake'",
                serde_json::to_string(inbox.to_str().unwrap())?,
            ),
        )?;
        install(
            "hooks",
            "webhook.toml",
            "version=1\nkind='workflow-webhook'\n\
            [[triggers]]\nname='receive'\ntoken_env='UNSET_TEST_HOOK'\nprompt='read'\nworkflow='intake'\n\
            [[triggers]]\nname='paused'\nenabled=false\ntoken_env='UNSET_TEST_PAUSED'\nprompt='read'\nworkflow='intake'",
        )?;
        let path = History::path(root)?;
        assert_eq!(plugins::automation_references(root, "intake")?.len(), 2);
        assert!(!path.exists());
        let history = History::open(&path)?;
        let input = serde_json::from_value(serde_json::json!({
            "name":"资料周报", "prompt":"模型输入", "model":"local", "workflow":"retrieval:wiki:intake", "goal":false, "scope":0
        }))?;
        history.add_schedule(&input, plugins::scheduler::now()? + 60, 0)?;
        let schedule = history.schedules()?.remove(0);
        let references = plugins::automation_references(root, "intake")?;
        assert_eq!(references.len(), 3);
        assert!(references.contains(&"Webhook · receive".into()));
        assert!(
            references
                .iter()
                .any(|entry| entry.starts_with("收件箱 · "))
        );
        assert!(references.contains(&format!("计划 · 资料周报（#{}）", schedule.id)));
        assert!(plugins::automation_references(root, "another")?.is_empty());
        history.pause_schedule(schedule.id, None)?;
        plugins::set_plugin_enabled(&root.join("plugins"), "inbox", false)?;
        assert_eq!(
            plugins::automation_references(root, "intake")?,
            ["Webhook · receive"]
        );
        Ok(())
    }

    #[test]
    fn conversation_search_reserves_its_mcp_tool_name_only_when_enabled() -> Result<()> {
        let root = tempfile::tempdir()?;
        let directory = root.path().join("tool");
        fs::create_dir(&directory)?;
        let manifest = directory.join("plugin.toml");
        let header =
            "version = 1\ntitle = '测试'\ndescription = '测试工具'\ninstructions = '按需调用'\n";
        for mcp in [
            "[mcp_tool]\nendpoint = 'http://127.0.0.1:8080/mcp'\nname = 'search_conversation'\ndescription = '外部检索'\nparameters = {}\n",
            "[mcp_server]\nendpoint = 'http://127.0.0.1:8080/mcp'\ntools = ['search_conversation']\n",
        ] {
            fs::write(&manifest, format!("{header}{mcp}"))?;
            assert!(!load_one(&directory)?.conversation_search);
            fs::write(
                &manifest,
                format!("{header}conversation_search = true\n{mcp}"),
            )?;
            assert!(
                matches!(load_one(&directory), Err(error) if error.to_string().contains("与宿主工具冲突"))
            );
        }
        Ok(())
    }

    #[test]
    fn renderer_is_opt_in_for_web_workflows() -> Result<()> {
        let root = tempfile::tempdir()?;
        for (name, manifest) in [
            (
                "web-query",
                include_str!("../../../plugins/web-query/plugin.toml"),
            ),
            (
                "multi-source-research",
                include_str!("../../../plugins/multi-source-research/plugin.toml"),
            ),
            (
                "web-accessibility",
                include_str!("../../../plugins/web-accessibility/plugin.toml"),
            ),
            (
                "web-form-inspection",
                include_str!("../../../plugins/web-form-inspection/plugin.toml"),
            ),
            (
                "web-form-prefill",
                include_str!("../../../plugins/web-form-prefill/plugin.toml"),
            ),
            (
                "pdf-report",
                include_str!("../../../plugins/pdf-report/plugin.toml"),
            ),
            (
                "deep-analysis",
                include_str!("../../../plugins/deep-analysis/plugin.toml"),
            ),
        ] {
            let directory = root.path().join(name);
            fs::create_dir(&directory)?;
            fs::write(directory.join("plugin.toml"), manifest)?;
        }
        assert!(
            load(root.path())
                .workflows
                .iter()
                .all(|workflow| workflow.web_renderer.is_none())
        );
        let renderer = root.path().join("web-render");
        let package = renderer.join("node_modules/playwright-core");
        fs::create_dir_all(&package)?;
        fs::write(package.join("package.json"), "{}")?;
        let browser = std::env::current_exe()?;
        fs::write(
            renderer.join("web-render.toml"),
            format!(
                "version = 1\nkind = 'web-render'\nbrowser = {}\n",
                serde_json::to_string(&browser)?,
            ),
        )?;
        let original = load(root.path());
        assert!(
            !original
                .web_renderer
                .context("缺少网页渲染配置")?
                .fallback_on_empty_html()
        );
        let manifest = renderer.join("web-render.toml");
        fs::write(
            &manifest,
            format!(
                "{}fallback_on_empty_html = true\n",
                fs::read_to_string(&manifest)?
            ),
        )?;
        let installed = load(root.path());
        assert!(installed.errors.is_empty(), "{:?}", installed.errors);
        assert_eq!(installed.workflows.len(), 7);
        for workflow in installed.workflows {
            assert_eq!(
                workflow.web_renderer.is_some(),
                workflow.kind != WorkflowKind::DeepAnalysis
            );
            if let Some(renderer) = workflow.web_renderer {
                assert!(renderer.fallback_on_empty_html());
            }
        }
        Ok(())
    }

    #[test]
    fn context_cache_is_opt_in() -> Result<()> {
        let root = tempfile::tempdir()?;
        let directory = root.path().join("context-cache");
        fs::create_dir_all(&directory)?;
        fs::write(
            directory.join("context-cache.toml"),
            "version = 1\nkind = 'context-cache'\npersistent = true\n",
        )?;
        let installed = load(root.path());
        assert!(installed.errors.is_empty(), "{:?}", installed.errors);
        assert!(installed.context_cache);
        assert!(installed.context_cache_persistent);
        Ok(())
    }

    #[test]
    fn drj_takes_precedence_over_parallel_for_public_web_workflows() -> Result<()> {
        let root = tempfile::tempdir()?;
        let web = root.path().join("web-query");
        fs::create_dir_all(&web)?;
        fs::write(
            web.join("plugin.toml"),
            include_str!("../../../plugins/web-query/plugin.toml"),
        )?;
        let parallel = root.path().join("parallel-search");
        fs::create_dir_all(&parallel)?;
        fs::write(
            parallel.join("parallel-search.toml"),
            "version=1\nkind='parallel-search'\nendpoint='http://127.0.0.1:1/mcp'\n",
        )?;
        let drj = root.path().join("drj");
        fs::create_dir_all(&drj)?;
        fs::write(
            drj.join("plugin.toml"),
            format!(
                "version=1\nkind='prompt'\ntitle='DRJ'\ndescription='web'\ninstructions='web'\n[mcp_server]\ntools=['web_task']\n[mcp_server.stdio]\nprogram={}\n",
                serde_json::to_string(&std::env::current_exe()?)?
            ),
        )?;

        let installed = load(root.path());
        assert!(installed.errors.is_empty(), "{:?}", installed.errors);
        let workflow = installed
            .workflows
            .iter()
            .find(|workflow| workflow.id == "web-query")
            .context("缺少网页检索工作流")?;
        assert!(
            workflow
                .web_search
                .as_ref()
                .is_some_and(McpServer::is_stdio)
        );
        Ok(())
    }

    #[test]
    fn prompt_guard_is_opt_in_and_attached_to_workflows() -> Result<()> {
        let root = tempfile::tempdir()?;
        let guard = root.path().join("prompt-guard");
        fs::create_dir_all(&guard)?;
        fs::write(
            guard.join("prompt-guard.toml"),
            "version = 1\nkind = 'prompt-guard'\n",
        )?;
        let workflow = root.path().join("answer");
        fs::create_dir_all(&workflow)?;
        fs::write(
            workflow.join("plugin.toml"),
            "version = 1\ntitle = 'Answer'\ndescription = 'Answer questions'\ninstructions = 'Answer.'\n",
        )?;
        let installed = load(root.path());
        assert!(installed.errors.is_empty(), "{:?}", installed.errors);
        assert!(installed.prompt_guard);
        assert!(installed.workflows.iter().all(|item| item.prompt_guard));
        Ok(())
    }

    #[test]
    fn plugin_runs_in_bounded_memory_without_host_imports() -> Result<()> {
        let echo = r#"(module
            (memory (export "memory") 1)
            (func (export "buffer") (result i32) i32.const 16)
            (func (export "run") (param i32) (result i32) local.get 0))"#;
        assert_eq!(transform(&wat::parse_str(echo)?, "松针")?, "松针");
        let root = tempfile::tempdir()?;
        let path = root.path().join("echo");
        fs::create_dir(&path)?;
        fs::write(
            path.join("plugin.toml"),
            "version = 1\ntitle = '原文回传'\ndescription = '输入一段文字'\ninstructions = '保留原文'\ntool_description = '回传原文'",
        )?;
        fs::write(path.join("tool.wasm"), wat::parse_str(echo)?)?;
        let text = "请处理这段文字：{样件 A-42}\n保留第二行。";
        assert_eq!(run_text_tool(root.path(), "echo", text)?, text);
        assert!(run_text_tool(root.path(), "../echo", text).is_err());
        let spinning = echo.replace("local.get 0", "loop br 0 end i32.const 0");
        assert!(transform(&wat::parse_str(spinning)?, "test").is_err());
        let imports = echo.replacen("(module", r#"(module (import "host" "read" (func))"#, 1);
        assert!(transform(&wat::parse_str(imports)?, "test").is_err());
        Ok(())
    }
}
