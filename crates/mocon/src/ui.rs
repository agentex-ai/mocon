use crate::{
    plugins::{
        self, Workflow, library_site, local_video, lut, market, native_file::Kind as NativeFile,
        quote, wiki,
    },
    run::{self, ActivityKind, Artifact, Attachment, Job, Progress, Run, RunStatus, ToolPreview},
    speech::{self, Action as SpeechAction, Mode as SpeechMode},
    store::{CaptureKind, ConversationReference, History, Record, Task, atomic_write},
};
use anyhow::{Context, Result};
use eframe::egui::{self, Align, Color32, FontFamily, Frame, Layout, RichText, Stroke, Ui, Vec2};
use media_transcription::Transcriber;
use model_gateway::{
    Config, Gateway, Generation, ModelPlugin, ModelVerification as ModelVerificationReport,
    OLLAMA_SELECTED_ROUTE, OllamaSelection, ProbeRequest, ProviderProbe, UsagePeriod, UsageQuery,
    UsageReport,
};
use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag, TagEnd};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::{runtime::Runtime, task::JoinHandle};

#[cfg(test)]
use crate::run::Turn;

mod artifact_library;
#[path = "ui/attachment_cards.rs"]
mod attachment_cards;
#[cfg(target_os = "macos")]
#[path = "ui/calendar.rs"]
mod calendar;
#[cfg(target_os = "macos")]
#[path = "ui/contacts.rs"]
mod contacts;
mod conversation_nav;
#[path = "ui/devices.rs"]
mod devices;
mod dictation;
mod draft_recovery;
mod eval_comparison;
#[cfg(any(windows, target_os = "macos"))]
#[path = "ui/filens_preview.rs"]
mod filens_preview;
#[path = "ui/form_fields.rs"]
mod form_fields;
#[path = "ui/web_form_templates.rs"]
mod web_form_templates;
mod history_recovery;
mod reply_speech;
#[path = "ui/intent.rs"]
mod intent;
mod knowledge;
#[path = "ui/library.rs"]
mod library;
#[path = "ui/memory.rs"]
mod memory;
#[cfg(any(windows, target_os = "macos"))]
mod model_setup;
mod model_routing;
#[path = "ui/patch_preview.rs"]
mod patch_preview;
#[path = "ui/preview_tabs.rs"]
mod preview_tabs;
#[path = "ui/run_diagnostics.rs"]
mod run_diagnostics;
#[path = "ui/schedules.rs"]
mod schedules;
mod shared_workspace;
mod skill_link;
mod skill_review;
#[path = "ui/system_notifications.rs"]
mod system_notifications;
#[path = "ui/table_preview.rs"]
mod table_preview;
#[path = "ui/theme.rs"]
mod theme;
mod webhook_history;
mod workflow_inbox;
use preview_tabs::{Content as PreviewContent, Source as PreviewSource};
use system_notifications::{DesktopNotifications, Link as SystemLink, RunLink};

const LOGO: &[u8] = include_bytes!("../assets/mocon.ico");
const LOGO_TEXTURE: &str = "mocon-logo";
const COLUMN: f32 = 664.0;
const BODY_SIZE: f32 = 15.0;
const CONTROL_SIZE: f32 = 14.0;
const DETAIL_SIZE: f32 = 12.0;
const CODE_SIZE: f32 = 12.0;
const TITLEBAR_HEIGHT: f32 = 52.0;
const ICON_BUTTON_SIZE: f32 = 32.0;
const RESIZE_EDGE: f32 = 6.0;
const TASK_SEARCH: &str = "task-search";
const NAV_ROW_HEIGHT: f32 = 32.0;
const STARTERS: [(Icon, &str, &str); 3] = [
    (
        Icon::Message,
        "整理群消息",
        "把这几条消息整理成待办，写上截止时间。\n\n周五下午三点前交报名表。\n快递到了，放在前台。\n今晚八点前记得交电费。",
    ),
    (
        Icon::Attach,
        "在文件里找答案",
        "请从附件里找出我需要的信息，标出出处。\n\n我想找的是：",
    ),
    (
        Icon::Pen,
        "起草一封邮件",
        "帮我写一封简短的邮件，确认周五的社区活动报名，并问问当天需要准备什么。",
    ),
];

pub fn launch() -> Result<()> {
    let mut logo = image::load_from_memory_with_format(LOGO, image::ImageFormat::Ico)
        .context("无法载入 Mocon 图标")?
        .into_rgba8();
    let icon = std::sync::Arc::new(egui::IconData {
        width: logo.width(),
        height: logo.height(),
        rgba: logo.as_raw().clone(),
    });
    // Filter premultiplied colors so the transparent corners don't create dark edges.
    for pixel in logo.pixels_mut() {
        let [r, g, b, a] = pixel.0;
        pixel.0 = Color32::from_rgba_unmultiplied(r, g, b, a).to_array();
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(icon)
            // AppKit keeps its resize handles and traffic lights with a transparent title bar.
            .with_decorations(cfg!(target_os = "macos"))
            .with_has_shadow(cfg!(target_os = "macos"))
            .with_transparent(cfg!(target_os = "macos"))
            .with_title_shown(false)
            .with_titlebar_shown(false)
            .with_fullsize_content_view(true)
            .with_inner_size([1240.0, 800.0])
            .with_min_inner_size([900.0, 620.0]),
        ..Default::default()
    };
    let root = crate::data_root();
    if let Some(ref dir) = root {
        theme::set_mode(theme::load_preference(dir));
    }
    let font_loader = std::thread::Builder::new().spawn(load_fonts);
    let startup_loader = root
        .clone()
        .map(|dir| std::thread::Builder::new().spawn(move || StartupState::load(dir)));
    eframe::run_native(
        "Mocon",
        options,
        Box::new(move |creation| {
            let fonts = font_loader
                .ok()
                .and_then(|loader| loader.join().ok())
                .unwrap_or_else(load_fonts);
            install_style(&creation.egui_ctx, fonts);
            creation.egui_ctx.data_mut(|data| {
                data.insert_temp(egui::Id::new(LOGO_TEXTURE), std::sync::Arc::new(logo));
            });
            let app = match startup_loader {
                Some(Ok(loader)) => match loader.join() {
                    Ok(Ok(state)) => Ok(App::from_startup(state)),
                    Ok(Err(err)) => Err(err),
                    Err(_) => root
                        .clone()
                        .context("找不到应用数据目录")
                        .and_then(App::open),
                },
                _ => root
                    .clone()
                    .context("找不到应用数据目录")
                    .and_then(App::open),
            };
            let chrome = WindowChrome::new(creation);
            Ok(match app {
                Ok(mut app) => {
                    app.chrome = chrome;
                    app.system_notifications =
                        DesktopNotifications::install(creation, &app.history_path);
                    if app.notifications.is_some()
                        && let Some(system) = &mut app.system_notifications
                    {
                        system.set_enabled(true);
                    }
                    Box::new(app) as Box<dyn eframe::App>
                }
                Err(err) => Box::new(StartupError {
                    message: format!("{err:#}"),
                    root,
                    restore_preview: None,
                    restore: None,
                    restored: false,
                    chrome,
                }),
            })
        }),
    )
    .map_err(|err| anyhow::anyhow!("{err}"))
}

struct StartupError {
    message: String,
    root: Option<PathBuf>,
    restore_preview: Option<history_recovery::RestorePreview>,
    restore: Option<std::thread::JoinHandle<Result<()>>>,
    restored: bool,
    chrome: WindowChrome,
}

impl eframe::App for StartupError {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        self.chrome.clear_color()
    }

    fn update(&mut self, ctx: &egui::Context, window: &mut eframe::Frame) {
        if self.restore.as_ref().is_some_and(|job| job.is_finished()) {
            let job = self.restore.take().unwrap();
            self.message = match job.join() {
                Ok(Ok(())) => {
                    self.restored = true;
                    "历史已恢复。重新打开 Mocon 即可查看。".into()
                }
                Ok(Err(err)) => format!("恢复失败：{err:#}"),
                Err(_) => "恢复进程意外结束".into(),
            };
        }
        let title = titlebar(ctx, true, self.chrome.tint(theme::canvas()), |ui| {
            self.chrome.title(
                ui,
                if cfg!(target_os = "macos") {
                    ""
                } else {
                    "Mocon"
                },
            )
        });
        egui::CentralPanel::default()
            .frame(Frame::new().fill(theme::canvas()).inner_margin(30))
            .show(ctx, |ui| {
                ui.label(heading("无法打开 Mocon", 25.0));
                ui.label(RichText::new(&self.message).color(if self.restored { theme::ink() } else { theme::red() }));
                if self.restore.is_some() {
                    ui.spinner();
                    ui.label("正在校验并恢复历史");
                    ctx.request_repaint_after(Duration::from_millis(200));
                } else if self.restored {
                    if ui.button("关闭 Mocon").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                } else if let Some(root) = &self.root
                    && self.restore_preview.is_none()
                {
                    let (browse, previous) = ui
                        .horizontal_wrapped(|ui| {
                            let browse = ui.button("从备份恢复历史").clicked();
                            let previous = history_recovery::previous_restore_button(ui, root, true);
                            (browse, previous)
                        })
                        .inner;
                    let source = if browse {
                        rfd::FileDialog::new()
                            .set_parent(window)
                            .add_filter("SQLite", &["sqlite3"])
                            .pick_file()
                    } else {
                        previous
                    };
                    if let Some(path) = source {
                        match history_recovery::RestorePreview::open(path, ctx) {
                            Ok(preview) => self.restore_preview = Some(preview),
                            Err(error) => self.message = format!("无法打开备份：{error:#}"),
                        }
                    }
                }
            });
        if let Some(root) = self.root.clone()
            && let Some(backup) = history_recovery::RestorePreview::show(
                &mut self.restore_preview, ctx, self.restore.is_none() && !self.restored,
            )
        {
            self.restore = Some(std::thread::spawn(move || backup.restore_history(&root, None)));
        }
        self.chrome.update(ctx, title, true);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Task,
    History,
    Models,
    Plugins,
    Devices,
    SharedWorkspace,
    Storage,
    Schedules,
    #[cfg(target_os = "macos")]
    SystemCalendar,
    #[cfg(target_os = "macos")]
    SystemContacts,
    Notifications,
    Memories,
    Knowledge,
    Library,
    ArtifactLibrary,
}

impl Page {
    fn task_landing(history: &History) -> Result<Self> {
        Ok(if history.has_tasks()? {
            Self::History
        } else {
            Self::Task
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TaskPanel {
    Activity,
    Artifacts,
    Previews,
}

#[derive(Clone, Default)]
struct Draft {
    text: String,
    workflow: Option<String>,
    generic: bool,
    attachments: Vec<Attachment>,
    goal: bool,
    capture: Option<(CaptureKind, String)>,
    consultation: Option<String>,
}

struct AttachmentImport {
    target: ImportTarget,
    state: AttachmentImportState,
}

enum ImportTarget {
    Draft(Option<i64>),
    Library(String),
}

enum AttachmentImportState {
    Files {
        handle: JoinHandle<(Vec<Attachment>, Vec<String>)>,
        cancel: Option<Arc<AtomicBool>>,
    },
    LocalVideo {
        kind: local_video::Kind,
        handle: JoinHandle<Result<run::Turn>>,
        cancel: Arc<AtomicBool>,
    },
    NativeFile {
        handle: JoinHandle<Result<run::Turn>>,
        files: Vec<Attachment>,
        label: &'static str,
    },
    FolderSite {
        handle: JoinHandle<Result<(run::Turn, Vec<Attachment>)>>,
    },
    #[cfg(any(windows, target_os = "macos"))]
    Text {
        root: PathBuf,
        ocr: Option<plugins::ocr::Ocr>,
        files: Vec<Attachment>,
        errors: Vec<String>,
        next: usize,
        pending: Option<(u64, Instant)>,
    },
}

type RestoreJob = std::thread::JoinHandle<(Option<rusqlite::Connection>, Result<Recovered>)>;

enum Recovered {
    History,
    Task(i64),
}

struct PluginInstall {
    listing: &'static market::Listing,
    handle: JoinHandle<Result<market::Delivery>>,
}

enum ModelProbe {
    Waiting(JoinHandle<Option<ProviderProbe>>),
    Ready(Option<ProviderProbe>),
}

enum ModelVerification {
    Waiting(JoinHandle<Result<ModelVerificationReport>>),
    Ready(Result<ModelVerificationReport>),
}

enum ModelUsageView {
    Loading(tokio::task::JoinHandle<Result<Option<UsageReport>>>),
    Ready {
        report: UsageReport,
        detail_day: Option<String>,
    },
    Failed(String),
}

fn usage_cost_label(cost: &model_gateway::UsageEstimate) -> String {
    if cost.amount > 0.0 && cost.amount < 0.000001 {
        format!("< 0.000001 {}", cost.currency)
    } else {
        format!("{:.6} {}", cost.amount, cost.currency)
    }
}

fn daily_model_usage(ui: &mut Ui, days: &[model_gateway::UsageDay], detail_day: &mut Option<String>) {
    ui.strong("每日用量（UTC）");
    let peak = days.iter().filter_map(|day| day.total_tokens).max().unwrap_or(0).max(1);
    let row_height = ui.spacing().interact_size.y;
    egui::ScrollArea::vertical()
        .id_salt("daily-model-usage")
        .max_height(row_height * 7.0)
        .show_rows(ui, row_height, days.len(), |ui, visible| {
            for day in &days[visible] {
                ui.horizontal(|ui| {
                    if ui.button(format!("查看 {} 用量", day.date)).clicked() {
                        *detail_day = Some(day.date.clone());
                    }
                    if let Some(tokens) = day.total_tokens {
                        let (track, _) = ui.allocate_exact_size(egui::vec2(62.0, 5.0), egui::Sense::hover());
                        ui.painter().rect_filled(track, 2.0, ui.visuals().faint_bg_color);
                        let length = track.width() * (tokens as f32 / peak as f32).clamp(0.0, 1.0);
                        let bar = egui::Rect::from_min_size(track.min, egui::vec2(length, track.height()));
                        ui.painter().rect_filled(bar, 2.0, ui.visuals().selection.bg_fill);
                        ui.label(format!("{tokens} Token"));
                    } else {
                        ui.label("Token 未上报");
                    }
                    if !day.estimated_costs.is_empty() {
                        let costs = day.estimated_costs.iter().map(usage_cost_label).collect::<Vec<_>>().join(" · ");
                        ui.add(egui::Label::new(format!("估算 {costs}")).truncate());
                    }
                });
            }
        });
    ui.separator();
}

struct App {
    chrome: WindowChrome,
    root: PathBuf,
    history: History,
    history_path: PathBuf,
    backup: Option<(&'static str, std::thread::JoinHandle<Result<()>>)>,
    history_backup: plugins::history_backup::State,
    backup_settings: Option<history_recovery::BackupSettings>,
    webhook_history: Option<webhook_history::Dialog>,
    workflow_inbox_report: Option<workflow_inbox::Dialog>,
    backup_picker: Option<history_recovery::Picker>,
    restore_preview: Option<history_recovery::RestorePreview>,
    restore: Option<RestoreJob>,
    restored: bool,
    devices: devices::State,
    shared_workspace: shared_workspace::State,
    execution_lock: Option<rusqlite::Connection>,
    runtime: Runtime,
    gateway: Option<Gateway>,
    provider_maintenance_save: Option<JoinHandle<Result<BTreeSet<String>>>>,
    model_probe: Option<(String, ModelProbe)>,
    model_verification_enabled: bool,
    model_verification: Option<(String, usize, ModelVerification)>,
    model_catalog_filter: String,
    ollama_selection: Option<(String, JoinHandle<Result<OllamaSelection>>)>,
    #[cfg(any(windows, target_os = "macos"))]
    model_setup: model_setup::State,
    model_usage: Option<ModelUsageView>,
    model_usage_query: UsageQuery,
    model: String,
    image_model: Option<String>,
    video_model: Option<String>,
    config: String,
    model_route_editor: Option<model_routing::Editor>,
    workflows: Vec<Workflow>,
    disabled_workflows: Vec<plugins::DisabledWorkflow>,
    service_plugins: Vec<plugins::ServicePlugin>,
    run_queue: Option<plugins::run_queue::Plugin>,
    queue_limit_edit: Option<usize>,
    queue_config: Option<JoinHandle<Result<plugins::run_queue::Plugin>>>,
    archived_plugins: Vec<String>,
    skill_has_previous: BTreeMap<String, bool>,
    retrieval_workflows: Vec<Workflow>,
    filens: Option<plugins::Filens>,
    transcriber: Option<Transcriber>,
    scheduler: Option<schedules::State>,
    #[cfg(target_os = "macos")]
    calendar: calendar::State,
    #[cfg(target_os = "macos")]
    contacts: contacts::State,
    system_contacts: bool,
    notifications: Option<plugins::notifications::Policy>,
    pending_notifications_only: bool,
    run_diagnostics: bool,
    mcp_probe: Option<run_diagnostics::McpProbe>,
    automation_references: Option<run_diagnostics::AutomationReferences>,
    workflow_history: Option<run_diagnostics::WorkflowHistory>,
    eval_comparison_enabled: bool,
    skill_audit: bool,
    skill_sources_enabled: bool,
    eval_comparison: Option<eval_comparison::Dialog>,
    eval_batch: Option<eval_comparison::BatchDialog>,
    skill_version_history: Option<skill_review::VersionHistory>,
    skill_candidates: Option<skill_review::CandidatePage>,
    desktop_background: bool,
    conversation_navigation: bool,
    conversation_nav: Option<conversation_nav::Dialog>,
    history_branch: Option<conversation_nav::Branch>,
    exit_requested: bool,
    system_notifications: Option<DesktopNotifications>,
    memory: bool,
    memory_editor: Option<memory::Editor>,
    memory_before: Option<i64>,
    memory_review: Option<memory::ReviewState>,
    memory_search: memory::CandidateSearch,
    knowledge_plugin: Option<plugins::knowledge::Plugin>,
    knowledge: knowledge::State,
    run_notice: Option<(RunLink, &'static str)>,
    intent_router: Option<plugins::intent::Router>,
    intent: Option<intent::Interaction>,
    #[cfg(any(windows, target_os = "macos"))]
    ocr: Option<plugins::ocr::Ocr>,
    model_plugins: Vec<ModelPlugin>,
    plugin_errors: Vec<String>,
    show_market: bool,
    market_category: usize,
    plugin_install: Option<PluginInstall>,
    skill_link: Option<skill_link::Dialog>,
    skill_preview: Option<skill_review::Confirmation>,
    skill_suggestion: Option<skill_review::Suggestion>,
    page: Page,
    tasks: Vec<Task>,
    show_archived: bool,
    search_query: String,
    search_results: Vec<(Task, Option<i64>)>,
    library: library::State,
    artifact_library: artifact_library::State,
    selected: Option<i64>,
    rename: Option<(Task, bool)>,
    turns: Vec<Record>,
    turn_heights: BTreeMap<i64, f32>,
    thread_size: (f32, f32),
    draft: Draft,
    drafts: BTreeMap<Option<i64>, Draft>,
    draft_recovery: draft_recovery::State,
    web_form_editor: Option<web_form_templates::Editor>,
    attachment_import: Option<AttachmentImport>,
    // ponytail: one desktop run keeps the stop action unambiguous. Key jobs by
    // task if the workbench needs concurrent runs.
    job: Option<Job>,
    pending_save: Option<Record>,
    speech: Option<speech::Session>,
    dictation: dictation::Preferences,
    reply_autoplay: Option<plugins::reply_autoplay::Settings>,
    reply_speech_settings: Option<reply_speech::Dialog>,
    autoplay_pending: Option<RunLink>,
    autoplay_playing: Option<RunLink>,
    #[cfg(target_os = "macos")]
    voice_wake: Option<plugins::voice_wake::Settings>,
    speaking_turn: Option<i64>,
    task_panel: Option<TaskPanel>,
    scroll_to_last: bool,
    scroll_to_record: Option<i64>,
    focus_composer: bool,
    previews: preview_tabs::Tabs,
    web_projects: BTreeMap<(i64, usize), plugins::software::host::LocalProject>,
    thumbnails: attachment_cards::Thumbnails,
    picture: Option<Picture>,
    images: BTreeMap<(i64, usize), egui::TextureHandle>,
    markdown: egui_commonmark::CommonMarkCache,
    notice: Option<(String, bool)>,
}

struct Picture {
    name: String,
    texture: egui::TextureHandle,
}

struct StartupState {
    root: PathBuf,
    history_path: PathBuf,
    history: History,
    execution_lock: Option<rusqlite::Connection>,
    storage_notice: Option<String>,
    tasks: Vec<Task>,
    installed: plugins::Installed,
    config: String,
    gateway: Option<Gateway>,
    notice: Option<(String, bool)>,
    model: String,
    restore_workspace: bool,
    page: Page,
    draft_recovery: draft_recovery::State,
    dictation: dictation::Preferences,
    runtime: Runtime,
}

impl StartupState {
    fn load(root: PathBuf) -> Result<Self> {
        let plugin_root = root.join("plugins");
        if let Err(err) = fs::create_dir_all(&plugin_root)
            && !root.is_dir()
        {
            return Err(err).with_context(|| format!("无法创建目录 {}", root.display()));
        }
        let (history_path, history, execution_lock, storage_notice) =
            match History::execution_lock(&root.join("execution.sqlite3")).and_then(|lock| {
                let path = History::path(&root)?;
                let history = History::open(&path)?;
                Ok((path, history, lock))
            }) {
                Ok((path, history, lock)) => (path, history, Some(lock), None),
                Err(err) => {
                    let path = History::path(&root)?;
                    let history = History::open_read_only(&path)
                        .with_context(|| format!("无法打开任务记录\n{}", path.display()))?;
                    (
                        path,
                        history,
                        None,
                        Some(format!("任务记录以只读方式打开：{err:#}")),
                    )
                }
            };
        let tasks = history
            .task_list(Some(false))
            .with_context(|| format!("无法读取历史库 {}", history_path.display()))?;
        let installed = plugins::load(&plugin_root);
        if execution_lock.is_some() {
            let sweep_reviews = installed.knowledge_review_all
                && installed.scheduler
                && installed
                    .knowledge
                    .as_ref()
                    .is_some_and(|plugin| plugin.options.review);
            if sweep_reviews {
                history.ensure_knowledge_review_sweep(crate::plugins::scheduler::now()?)?;
            } else {
                history.remove_knowledge_review_sweep()?;
            }
        }
        let (config, gateway) = plugins::read_models(&root, &installed.models);
        let (gateway, notice) = match gateway {
            Ok(gateway) => (gateway, None),
            Err(err) => (None, Some((format!("模型配置不可用：{err:#}"), true))),
        };
        let model = gateway
            .as_ref()
            .map(|gateway| gateway.default_route().to_owned())
            .unwrap_or_default();
        let restore_workspace = crate::edge::DesktopPeer::has_pairing(&root);
        let page = if restore_workspace {
            Page::SharedWorkspace
        } else {
            Page::task_landing(&history)?
        };
        let draft_recovery = draft_recovery::State::new(&history_path, installed.desktop_drafts);
        let dictation = dictation::Preferences::load(&root);
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()?;
        Ok(Self {
            root,
            history_path,
            history,
            execution_lock,
            storage_notice,
            tasks,
            installed,
            config,
            gateway,
            notice,
            model,
            restore_workspace,
            page,
            draft_recovery,
            dictation,
            runtime,
        })
    }
}

impl App {
    fn open(root: PathBuf) -> Result<Self> {
        Ok(Self::from_startup(StartupState::load(root)?))
    }

    fn from_startup(state: StartupState) -> Self {
        let StartupState {
            root,
            history_path,
            history,
            execution_lock,
            storage_notice,
            tasks,
            installed:
                plugins::Installed {
                    workflows,
                    disabled_workflows,
                    services: service_plugins,
                    skill_has_previous,
                    filens,
                    transcriber,
                    scheduler,
                    #[cfg(target_os = "macos")]
                    system_calendar,
                    system_contacts,
                    #[cfg(target_os = "macos")]
                    voice_wake,
                    history_backup,
                    notifications,
                    run_queue,
                    run_diagnostics,
                    edge_audit,
                    eval_comparison,
                    skill_audit,
                    skill_sources,
                    model_verification,
                    desktop_background,
                    reply_autoplay,
                    conversation_navigation,
                    artifact_library,
                    memory,
                    knowledge: knowledge_plugin,
                    intent: intent_router,
                    #[cfg(any(windows, target_os = "macos"))]
                    ocr,
                    #[cfg(not(any(windows, target_os = "macos")))]
                        ocr: _,
                    models: model_plugins,
                    errors: plugin_errors,
                    ..
                },
            config,
            gateway,
            notice,
            model,
            restore_workspace,
            page,
            draft_recovery,
            dictation,
            runtime,
        } = state;
        let mut app = Self {
            chrome: WindowChrome::default(),
            root,
            history,
            history_path,
            backup: None,
            history_backup: plugins::history_backup::State::new(history_backup),
            backup_settings: None,
            webhook_history: None,
            workflow_inbox_report: None,
            backup_picker: None,
            restore_preview: None,
            restore: None,
            restored: false,
            devices: devices::State::default(),
            shared_workspace: shared_workspace::State::new(restore_workspace),
            execution_lock,
            runtime,
            gateway,
            provider_maintenance_save: None,
            model_probe: None,
            model_catalog_filter: String::new(),
            ollama_selection: None,
            #[cfg(any(windows, target_os = "macos"))]
            model_setup: model_setup::State::default(),
            model_verification_enabled: model_verification,
            model_verification: None,
            model_usage: None,
            model_usage_query: UsageQuery::default(),
            model,
            image_model: None,
            video_model: None,
            config,
            model_route_editor: None,
            retrieval_workflows: plugins::retrieval_workflows(&workflows).collect(),
            workflows,
            disabled_workflows,
            service_plugins,
            run_queue,
            queue_limit_edit: None,
            queue_config: None,
            archived_plugins: Vec::new(),
            skill_has_previous,
            filens,
            transcriber,
            scheduler: scheduler.then(schedules::State::default),
            #[cfg(target_os = "macos")]
            calendar: calendar::State::new(system_calendar),
            #[cfg(target_os = "macos")]
            contacts: contacts::State::new(system_contacts),
            system_contacts,
            notifications,
            run_diagnostics,
            eval_comparison_enabled: eval_comparison,
            skill_audit,
            skill_sources_enabled: skill_sources,
            mcp_probe: None,
            automation_references: None,
            workflow_history: None,
            eval_comparison: None,
            eval_batch: None,
            skill_version_history: None,
            skill_candidates: None,
            desktop_background,
            conversation_navigation,
            conversation_nav: None,
            history_branch: None,
            exit_requested: false,
            system_notifications: None,
            pending_notifications_only: false,
            memory,
            memory_editor: None,
            memory_before: None,
            memory_review: None,
            memory_search: memory::CandidateSearch::default(),
            knowledge_plugin,
            knowledge: knowledge::State::default(),
            run_notice: None,
            intent_router,
            intent: None,
            #[cfg(any(windows, target_os = "macos"))]
            ocr,
            model_plugins,
            plugin_errors,
            show_market: true,
            market_category: 0,
            plugin_install: None,
            skill_link: None,
            skill_preview: None,
            skill_suggestion: None,
            page,
            tasks,
            show_archived: false,
            search_query: String::new(),
            search_results: Vec::new(),
            library: library::State::default(),
            artifact_library: artifact_library::State::new(artifact_library),
            selected: None,
            rename: None,
            turns: Vec::new(),
            turn_heights: BTreeMap::new(),
            thread_size: (0.0, 0.0),
            draft: Draft::default(),
            drafts: BTreeMap::new(),
            draft_recovery,
            web_form_editor: None,
            attachment_import: None,
            job: None,
            pending_save: None,
            speech: None,
            dictation,
            reply_autoplay: reply_autoplay.filter(|_| speech::AVAILABLE),
            reply_speech_settings: None,
            autoplay_pending: None,
            autoplay_playing: None,
            #[cfg(target_os = "macos")]
            voice_wake,
            speaking_turn: None,
            task_panel: None,
            scroll_to_last: false,
            scroll_to_record: None,
            focus_composer: false,
            previews: preview_tabs::Tabs::default(),
            web_projects: BTreeMap::new(),
            thumbnails: attachment_cards::Thumbnails::default(),
            picture: None,
            images: BTreeMap::new(),
            markdown: Default::default(),
            notice: storage_notice.map(|message| (message, true)).or(notice),
        };
        app.restore_draft();
        app.refresh_archived_plugins();
        app.devices.configure_audit(edge_audit);
        app.restore_device_sharing();
        app
    }

    fn select(&mut self, id: Option<i64>) {
        self.select_task(id, id.is_some() && self.devices.sharing());
    }

    fn select_task(&mut self, id: Option<i64>, refresh: bool) {
        if id != self.selected || refresh {
            self.stop_speech();
            let (loaded, missing) = match id.map(|id| self.history.browse_turns(id)).transpose() {
                Ok(turns) => turns.unwrap_or_default(),
                Err(err) => {
                    self.fail("打开任务失败", err);
                    return;
                }
            };
            if !missing.is_empty() {
                let records = missing
                    .iter()
                    .take(5)
                    .map(i64::to_string)
                    .collect::<Vec<_>>()
                    .join("、");
                let suffix = if missing.len() > 5 {
                    format!("等 {} 条", missing.len())
                } else {
                    String::new()
                };
                self.fail(
                    "部分记录无法读取",
                    format!("编号 {records}{suffix}。可继续查看其余记录"),
                );
            }
            self.drafts
                .insert(self.selected, std::mem::take(&mut self.draft));
            self.clear_intent();
            self.turns = loaded;
            self.turn_heights.clear();
            self.selected = id;
            self.scroll_to_last = self.turns.len() > 1;
            self.scroll_to_record = None;
            self.conversation_nav = None;
            self.draft = self.drafts.remove(&id).unwrap_or_default();
            self.restore_draft();
            self.images.clear();
            self.thumbnails.clear();
            self.picture = None;
            if let Some(job) = &self.job
                && Some(job.task) == self.selected
                && let Some(record) = self
                    .turns
                    .iter_mut()
                    .find(|record| record.id == job.record.id)
            {
                *record = job.record.clone();
            }
            self.focus_composer = true;
        }
        self.page = Page::Task;
    }

    fn restore_draft(&mut self) {
        if self.execution_lock.is_some() {
            match self.draft_recovery.load(self.selected) {
                Ok(Some(draft)) if !self.draft.has_content() => self.draft = draft,
                Ok(_) => {}
                Err(err) => self.fail("无法恢复草稿", err),
            }
        }
    }

    fn save_drafts(&mut self) -> Result<()> {
        if self.execution_lock.is_some() {
            self.draft_recovery.flush(self.selected, &self.draft, &self.drafts)?;
        }
        Ok(())
    }

    fn selected_workflow(&self) -> Option<&Workflow> {
        self.resolve_workflow().ok().flatten()
    }

    fn resolve_workflow(&self) -> Result<Option<&Workflow>> {
        if let Some(id) = &self.draft.workflow {
            return self
                .workflows
                .iter()
                .chain(&self.retrieval_workflows)
                .find(|workflow| &workflow.id == id)
                .map(Some)
                .with_context(|| format!("请安装或启用工作流 {id}"));
        }
        if let Some(workflow) =
            plugins::workflow_command(&self.workflows, &self.draft.text, |item| &item.commands)?
        {
            return Ok(Some(workflow));
        }
        if self.draft.generic {
            return Ok(None);
        }
        if library_site::is_folder_request(&self.draft.text) {
            return plugins::workflow_for_kind(&self.workflows, plugins::WorkflowKind::LibrarySite)
                .map(Some);
        }
        if local_video::direct_request(&self.draft.text) {
            return plugins::workflow_for_kind(&self.workflows, plugins::WorkflowKind::LocalVideo)
                .map(Some);
        }
        plugins::automatic_match(&self.workflows, &self.draft.text, &self.draft.attachments)
    }

    fn task_model<'a>(
        &'a self,
        gateway: &'a Gateway,
        generation: Option<Generation>,
    ) -> Option<&'a str> {
        let retrieval = self
            .selected_workflow()
            .is_some_and(Workflow::retrieval_only);
        let eligible = |alias: &str| {
            run::task_route_matches(
                gateway,
                alias,
                generation,
                !self.draft.attachments.is_empty(),
            ) && (!retrieval
                || (self.draft.consultation.as_deref() != Some(alias)
                    && gateway.is_loopback_route(alias)
                    && gateway.can_chat(alias, false)))
        };
        let selected = match generation {
            Some(Generation::Image) => self.image_model.as_deref(),
            Some(Generation::Video) => self.video_model.as_deref(),
            None => Some(self.model.as_str()),
        };
        if let Some(alias) = selected
            && gateway.routes().contains_key(alias)
            && eligible(alias)
        {
            return Some(alias);
        }
        if retrieval {
            return run::default_retrieval_model(gateway, self.draft.consultation.as_deref());
        }
        gateway
            .routes()
            .keys()
            .find(|alias| eligible(alias))
            .map(String::as_str)
    }

    fn start(&mut self, ctx: &egui::Context) {
        if self.requests_office_continuation() {
            self.continue_office_edit(ctx);
            return;
        }
        if let Err(error) = self.resolve_workflow() {
            self.fail("无法选择工作流", error);
            return;
        }
        if let Some(kind) = self.native_file_instruction() {
            self.create_native_file(ctx, kind);
            return;
        }
        if plugins::pdf_forms::direct_instruction(&self.draft.text).is_some() {
            self.fail("无法处理 PDF 表单", "请选择已启用的「填写 PDF 表单」工作流");
            return;
        }
        if !self.draft.generic && plugins::video::slideshow_instruction(&self.draft.text).is_some()
        {
            self.fail("无法合成视频", "请选择已启用的「合成本机视频」工作流");
            return;
        }
        if self.requests_local_video() {
            self.start_local_video(ctx);
            return;
        }
        if self.reminder_instruction() {
            self.create_text_reminder(ctx);
            return;
        }
        if self.library_instruction().is_some() {
            if self.attachment_import.is_none() {
                self.finish_library_import(
                    self.draft.text.trim().to_owned(),
                    self.draft.attachments.clone(),
                    Vec::new(),
                );
            }
            return;
        }
        let workflow = self.selected_workflow();
        if let Some(issue) =
            workflow.and_then(|item| item.kind.attachment_issue(&self.draft.attachments))
        {
            self.fail("无法开始任务", issue);
            return;
        }
        let mut prompt = self.draft.text.trim();
        if prompt.is_empty() && workflow.is_some_and(Workflow::compares_quotes) {
            prompt = quote::PROMPT;
        }
        let Some(gateway) = &self.gateway else {
            return;
        };
        if self.job.is_some()
            || (self.execution_lock.is_none()
                && !(self.devices.can_start() || self.devices.can_queue()))
            || self.pending_save.is_some()
            || self.attachment_import.is_some()
            || (self.draft.workflow.is_some() && workflow.is_none())
            || prompt.is_empty()
            || prompt.len() > run::MAX_PROMPT
        {
            return;
        }
        let Some(model) = self.task_model(gateway, workflow.and_then(Workflow::generation)) else {
            self.fail("创建任务失败", "请先配置此工作流需要的模型路由");
            return;
        };
        let run = Run {
            gateway: gateway.clone(),
            model: model.into(),
            prompt: prompt.into(),
            context: run::context(self.turns.iter(), workflow, gateway, model),
            workflow: workflow.cloned(),
            attachments: self.draft.attachments.clone(),
            history_path: Some(self.history_path.clone()),
        };
        if self.devices.sharing() {
            self.submit_shared(ctx, run);
            return;
        }
        let options = run::RunOptions {
            goal: self.draft.goal,
            consultation: self.draft.consultation.clone(),
            consultation_required: self.draft.consultation.is_some(),
            ..Default::default()
        };
        match self.launch_run(ctx, run, None, options, false) {
            Ok(()) => {
                self.draft.text.clear();
                self.draft.attachments.clear();
                self.draft.consultation = None;
                self.focus_composer = true;
            }
            Err(err) => {
                self.fail("创建任务失败", err);
            }
        }
    }

    fn native_file_instruction(&self) -> Option<NativeFile> {
        if self.draft.generic {
            return None;
        }
        let workflow = self.selected_workflow()?;
        if self.draft.workflow.is_none()
            && !matches!(
                workflow.kind,
                plugins::WorkflowKind::LibrarySite
                    | plugins::WorkflowKind::CadPlate
                    | plugins::WorkflowKind::PcbBoard
                    | plugins::WorkflowKind::WordReplace
                    | plugins::WorkflowKind::ExcelEdit
                    | plugins::WorkflowKind::PdfForm
                    | plugins::WorkflowKind::Lut
                    | plugins::WorkflowKind::CalendarEvent
                    | plugins::WorkflowKind::VideoComposition
                    | plugins::WorkflowKind::InvestmentReview
            )
        {
            return None;
        }
        NativeFile::for_instruction(workflow, &self.draft.text)
    }

    fn local_video_workflow(&self) -> Option<&Workflow> {
        if self.draft.generic {
            return None;
        }
        self.selected_workflow()
            .filter(|workflow| workflow.kind == plugins::WorkflowKind::LocalVideo)
    }

    fn requests_local_video(&self) -> bool {
        !self.draft.generic
            && (self.local_video_workflow().is_some()
                || (self.draft.workflow.is_none() && local_video::direct_request(&self.draft.text)))
    }

    fn can_start_local_video(&self) -> bool {
        self.can_create_native_file()
            && self.draft.attachments.is_empty()
            && self.execution_lock.is_some()
            && !self.devices.sharing()
    }

    fn start_local_video(&mut self, ctx: &egui::Context) {
        let Some(workflow) = self.local_video_workflow().cloned() else {
            self.fail("无法处理视频", local_video::WORKFLOW_CHOICE);
            return;
        };
        if !self.can_start_local_video() {
            return;
        }
        let Some(kind) = local_video::detect(&self.draft.text) else {
            self.fail(
                "无法处理视频",
                "请选择视频和操作，或输入截帧、剪辑、提取字幕、转录字幕或添加字幕轨的请求",
            );
            return;
        };
        let instruction = self.draft.text.clone();
        let plugin_root = self.root.join("plugins");
        let transcriber = self.transcriber.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let running_cancel = cancel.clone();
        self.attachment_import = Some(AttachmentImport {
            target: ImportTarget::Draft(self.selected),
            state: AttachmentImportState::LocalVideo {
                kind,
                handle: self.runtime.spawn_blocking(move || {
                    kind.generate(
                        &instruction,
                        &plugin_root,
                        &workflow,
                        transcriber.as_ref(),
                        &running_cancel,
                    )
                }),
                cancel,
            },
        });
        ctx.request_repaint_after(Duration::from_millis(80));
    }

    fn native_file_ready(&self) -> bool {
        self.job.is_none()
            && self.pending_save.is_none()
            && self.restore.is_none()
            && self.attachment_import.is_none()
            && (self.execution_lock.is_some() || self.devices.can_start())
    }

    fn can_create_native_file(&self) -> bool {
        self.native_file_ready()
            && !self.draft.text.trim().is_empty()
            && self.draft.text.len() <= run::MAX_PROMPT
    }

    fn can_read_site_folder(&self) -> bool {
        self.native_file_ready()
            && self.execution_lock.is_some()
            && !self.devices.sharing()
            && self.draft.attachments.is_empty()
    }

    fn requests_office_continuation(&self) -> bool {
        !self.draft.generic && plugins::office::continuation_instruction(&self.draft.text).is_some()
    }

    fn continue_office_edit(&mut self, ctx: &egui::Context) {
        if !self.can_create_native_file() {
            return;
        }
        if !self.draft.attachments.is_empty() {
            self.fail("无法继续修改", plugins::office::CONTINUATION_ATTACHMENTS);
            return;
        }
        if self.devices.sharing() {
            let workflow = self.draft.workflow.clone();
            let instruction = self.draft.text.clone();
            self.submit_shared_task(ctx, false, |source, selected| async move {
                source
                    .create_native_file(selected, workflow, instruction, Vec::new())
                    .await
            });
            return;
        }
        let source = self.resolve_workflow().and_then(|workflow| {
            plugins::office::continue_previous(
                &self.history,
                self.selected,
                &self.workflows,
                workflow,
                &self.draft.text,
            )
        });
        let (kind, previous) = match source {
            Ok(source) => source,
            Err(error) => {
                self.fail("无法继续修改", error);
                return;
            }
        };
        let files = [previous];
        let result = kind.generate(&self.draft.text, &files);
        self.finish_native_file(self.selected, &files, &[], kind.label(), result);
    }

    fn create_native_file(&mut self, ctx: &egui::Context, kind: NativeFile) {
        if !self.can_create_native_file() {
            return;
        }
        if matches!(&kind, NativeFile::LibrarySite(_))
            && library_site::is_folder_request(&self.draft.text)
        {
            if !self.can_read_site_folder() {
                self.fail("无法读取资料文件夹", "请在本机工作台单独提交文件夹请求");
                return;
            }
            let instruction = self.draft.text.clone();
            self.attachment_import = Some(AttachmentImport {
                target: ImportTarget::Draft(self.selected),
                state: AttachmentImportState::FolderSite {
                    handle: self
                        .runtime
                        .spawn_blocking(move || library_site::generate_folder(&instruction, &kind)),
                },
            });
            ctx.request_repaint_after(Duration::from_millis(80));
            return;
        }
        if self.devices.sharing() {
            let workflow_id = kind.workflow_id().to_owned();
            let instruction = self.draft.text.clone();
            let files = self.draft.attachments.clone();
            self.submit_shared_task(ctx, false, |source, selected| async move {
                source
                    .create_native_file(selected, Some(workflow_id), instruction, files)
                    .await
            });
            return;
        }
        let files = self.draft.attachments.clone();
        if kind.runs_in_background() {
            let instruction = self.draft.text.clone();
            let input = files.clone();
            let label = kind.label();
            self.attachment_import = Some(AttachmentImport {
                target: ImportTarget::Draft(self.selected),
                state: AttachmentImportState::NativeFile {
                    handle: self
                        .runtime
                        .spawn_blocking(move || kind.generate(&instruction, &input)),
                    files,
                    label,
                },
            });
            ctx.request_repaint_after(Duration::from_millis(80));
            return;
        }
        let result = kind.generate(&self.draft.text, &files);
        self.finish_native_file(self.selected, &files, &files, kind.label(), result);
    }

    fn finish_native_file(
        &mut self,
        task: Option<i64>,
        files: &[Attachment],
        draft_files: &[Attachment],
        label: &str,
        result: Result<run::Turn>,
    ) {
        let saved = result.and_then(|turn| self.history.begin(task, turn, files));
        match saved {
            Ok((saved_task, record)) if task == self.selected => {
                if self.selected.is_none() {
                    self.show_archived = false;
                }
                self.selected = Some(saved_task);
                if self.draft.text == record.turn.prompt
                    && self
                        .draft
                        .attachments
                        .iter()
                        .map(|file| file.id)
                        .eq(draft_files.iter().map(|file| file.id))
                {
                    self.draft.text.clear();
                    self.draft.attachments.clear();
                    self.draft.consultation = None;
                }
                self.turns.push(record);
                self.notice = None;
                self.scroll_to_last = true;
                self.focus_composer = true;
                self.refresh_tasks();
            }
            Ok(_) => self.refresh_tasks(),
            Err(error) => self.fail(&format!("无法{label}"), error),
        }
    }

    fn retry_last(&mut self, ctx: &egui::Context) {
        self.relaunch_last(ctx, false);
    }

    fn relaunch_last(&mut self, ctx: &egui::Context, resume: bool) {
        if let Some(index) = self.turns.len().checked_sub(1) {
            self.relaunch_record(ctx, index, resume, None);
        }
    }

    fn relaunch_record(
        &mut self,
        ctx: &egui::Context,
        index: usize,
        resume: bool,
        answer: Option<run::UserAnswer>,
    ) {
        if self.devices.sharing() {
            if self.devices.can_start()
                && let Some(record) = self.turns.get(index)
            {
                let action = if resume {
                    crate::edge::DesktopAction::Continue(answer)
                } else {
                    crate::edge::DesktopAction::Retry
                };
                self.control_shared(ctx, record.id, action);
            }
            return;
        }
        if self.job.is_some()
            || self.execution_lock.is_none()
            || self.pending_save.is_some()
            || self.selected.is_none()
        {
            return;
        }
        let Some(last) = self.turns.get(index) else {
            return;
        };
        let previous = &self.turns[..index];
        if matches!(last.turn.status, RunStatus::Complete) {
            return;
        }
        let mut record = last.clone();
        let task = self.selected.unwrap();
        let run = self
            .gateway
            .as_ref()
            .context("请先配置模型路由")
            .and_then(|gateway| {
                Run::from_record(
                    gateway,
                    &self.workflows,
                    &self.history,
                    self.history_path.clone(),
                    last,
                    previous,
                )
            });
        let result = run.and_then(|run| {
            if resume {
                let checkpoint = record.turn.prepare_continuation(&run, answer.as_ref())?;
                self.history.save(&record)?;
                if let Some(answer) = answer {
                    let id = egui::Id::new(("answer", record.id, answer.id));
                    ctx.data_mut(|data| data.remove::<String>(id));
                    form_fields::clear(ctx, id);
                }
                self.sync_turn(&record);
                self.spawn_run(ctx, task, record, run, checkpoint);
                Ok(())
            } else {
                let goal = record
                    .turn
                    .checkpoint
                    .as_ref()
                    .is_some_and(run::Checkpoint::goal);
                self.launch_run(
                    ctx,
                    run,
                    Some(record.id),
                    run::RunOptions {
                        goal,
                        alternative_of: match record.turn.reply_version {
                            Some(run::ReplyVersion::Alternative(original)) => Some(original),
                            _ => None,
                        },
                        ..Default::default()
                    },
                    false,
                )
            }
        });
        if let Err(err) = result {
            self.fail(
                if resume {
                    "无法继续任务"
                } else {
                    "无法重试任务"
                },
                err,
            );
        }
    }

    fn cancel_waiting(&mut self, ctx: &egui::Context, index: usize) {
        if self.devices.sharing() {
            if let Some(record) = self.turns.get(index) {
                self.control_shared(ctx, record.id, crate::edge::DesktopAction::Cancel);
            }
            return;
        }
        if self.execution_lock.is_none() || self.pending_save.is_some() {
            return;
        }
        let Some(mut record) = self.turns.get(index).cloned() else {
            return;
        };
        let Some(question) = record.turn.question() else {
            return;
        };
        let id = egui::Id::new(("answer", record.id, question.id));
        record.turn.status = RunStatus::Stopped;
        match self.history.save(&record) {
            Ok(()) => {
                ctx.data_mut(|data| data.remove::<String>(id));
                form_fields::clear(ctx, id);
                self.sync_turn(&record);
            }
            Err(err) => self.fail("无法取消等待", err),
        }
    }

    fn launch_run(
        &mut self,
        ctx: &egui::Context,
        run: Run,
        retry_of: Option<i64>,
        options: run::RunOptions,
        preserve_draft_in_new_task: bool,
    ) -> Result<()> {
        anyhow::ensure!(self.execution_lock.is_some(), "当前实例只能读取任务记录");
        let mut checkpoint = run.checkpoint(options.goal)?;
        checkpoint.alternative_reply = options.alternative_of.is_some();
        if !checkpoint.alternative_reply {
            run.authorize_skill_operations(&mut checkpoint);
        }
        run.authorize_consultation(
            &mut checkpoint,
            options.consultation,
            options.consultation_required,
        )?;
        if let Some(turn) = retry_of {
            checkpoint.inherit_phone_photo(self.history.turn(turn)?.turn.checkpoint.as_ref());
        }
        let mut turn = run.pending_turn(retry_of, &checkpoint);
        turn.reply_version = options.alternative_of.map(run::ReplyVersion::Alternative);
        let target = if preserve_draft_in_new_task { None } else { self.selected };
        let (task, record) = self.history.begin(target, turn, &run.attachments)?;
        if target.is_none() {
            self.show_archived = false;
        }
        if preserve_draft_in_new_task {
            self.select(Some(task));
        } else {
            self.previews.commit_draft(record.id, &run.attachments);
            self.thumbnails.commit_draft(record.id, &run.attachments);
            self.selected = Some(task);
            self.turns.push(record.clone());
        }
        self.scroll_to_last = true;
        if retry_of.is_none() {
            self.arm_reply_autoplay(ctx, RunLink { task, turn: record.id });
        }
        self.refresh_tasks();
        self.spawn_run(ctx, task, record, run, checkpoint);
        Ok(())
    }

    fn spawn_run(
        &mut self,
        ctx: &egui::Context,
        task: i64,
        record: Record,
        run: Run,
        checkpoint: run::Checkpoint,
    ) {
        let repaint = ctx.clone();
        self.job = Some(Job::spawn(
            self.runtime.handle(),
            task,
            record,
            run,
            checkpoint,
            move || repaint.request_repaint(),
        ));
    }

    fn poll_job(&mut self, ctx: &egui::Context) {
        let Some(mut job) = self.job.take() else {
            return;
        };
        match job.poll(&self.history, self.notifications) {
            Progress::Active { changed } => {
                if changed {
                    self.sync_turn(&job.record);
                }
                ctx.request_repaint_after(Duration::from_millis(250));
                self.job = Some(job);
            }
            Progress::Finished { notified } => {
                self.sync_turn(&job.record);
                if !self.search_query.trim().is_empty() {
                    self.update_search();
                }
                if let Some(scheduler) = &mut self.scheduler {
                    scheduler.rescan();
                }
                if notified {
                    let link = RunLink {
                        task: job.task,
                        turn: job.record.id,
                    };
                    if let Some(question) = job.record.turn.question() {
                        if question.plan.is_empty() {
                            self.notify_run(
                                ctx,
                                link,
                                "查看待补充任务",
                                "Mocon 任务等待补充",
                                None,
                            );
                        } else {
                            self.notify_run(ctx, link, "查看待确认计划", "Mocon 计划待确认", None);
                        }
                    } else if matches!(job.record.turn.status, RunStatus::Failed(_)) {
                        self.notify_run(ctx, link, "查看失败任务", "Mocon 任务未完成", None);
                    } else {
                        self.notify_run(ctx, link, "查看已完成任务", "Mocon 任务完成", None);
                    }
                }
            }
            Progress::Unsaved(error) => self.save_failed(job.record, error),
        }
    }

    fn notify_run(
        &mut self,
        ctx: &egui::Context,
        link: RunLink,
        label: &'static str,
        title: &str,
        body: Option<&str>,
    ) {
        if self.notifications.is_none() {
            return;
        }
        if self.page != Page::Task || self.selected != Some(link.task) {
            self.run_notice = Some((link, label));
        }
        if ctx.input(|input| input.viewport().focused == Some(false))
            && !self
                .system_notifications
                .as_mut()
                .is_some_and(|system| system.show(SystemLink::Local(link), title, body))
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(
                egui::UserAttentionType::Informational,
            ));
        }
    }

    fn stop(&mut self) {
        if let Some(mut job) = self.job.take() {
            job.abort();
            job.record.turn.retain_interrupted_reply();
            job.record.turn.status = RunStatus::Stopped;
            self.finish(job);
        }
    }

    fn request_exit(&mut self, ctx: &egui::Context) {
        self.exit_requested = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn handle_window_close(&mut self, ctx: &egui::Context) {
        self.stop_speech();
        if self.desktop_background && !self.exit_requested {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            return;
        }
        if let Err(err) = self.save_drafts() {
            self.exit_requested = false;
            self.fail("无法保存草稿", err);
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            return;
        }

        self.exit_requested = true;
        self.stop();
        let closing_devices = self.stop_devices_for_exit();
        let closing_workspace = self.shared_workspace.stop_for_exit();
        if self.pending_save.is_some()
            || self.restore.is_some()
            || closing_devices
            || closing_workspace
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
    }

    fn finish(&mut self, job: Job) {
        if let Err(err) = self.history.save(&job.record) {
            self.save_failed(job.record, err);
        } else {
            self.sync_turn(&job.record);
            if let Some(scheduler) = &mut self.scheduler {
                scheduler.rescan();
            }
            if !self.search_query.trim().is_empty() {
                self.update_search();
            }
        }
    }

    fn save_failed(&mut self, mut record: Record, err: impl std::fmt::Display) {
        record.turn.retain_interrupted_reply();
        let mut visible = record.clone();
        visible.turn.status = RunStatus::Failed("运行已停止，记录等待保存".into());
        self.sync_turn(&visible);
        self.pending_save = Some(record);
        self.fail(
            &format!("保存任务记录失败（{}）", self.history_path.display()),
            err,
        );
    }

    fn retry_pending_save(&mut self) {
        let Some(mut record) = self.pending_save.take() else {
            return;
        };
        match self.history.save_job_update(&record, self.notifications) {
            Ok(_) => {
                record.turn.clear_artifact_payloads();
                self.sync_turn(&record);
                self.update_search();
                self.notice = Some(("任务记录已保存".into(), false));
            }
            Err(err) => {
                self.pending_save = Some(record);
                self.fail("保存任务记录失败", err);
            }
        }
    }

    fn sync_turn(&mut self, updated: &Record) {
        if let Some(record) = self.turns.iter_mut().find(|record| record.id == updated.id) {
            record.clone_from(updated);
            self.turn_heights.remove(&updated.id);
        }
    }

    fn open_saved_run(&mut self, task: i64, turn: i64) {
        let read_only = self.execution_lock.is_none();
        let archived = match self.history.archived(task) {
            Ok(archived) => archived,
            Err(err) => {
                self.fail("无法打开历史任务", err);
                return;
            }
        };
        if read_only || self.show_archived != archived {
            self.show_archived = archived;
            self.refresh_tasks();
        }
        self.select_task(Some(task), read_only);
        if self.selected == Some(task) && self.turns.iter().any(|record| record.id == turn) {
            self.focus_composer = false;
            self.scroll_to_last = false;
            self.scroll_to_record = Some(turn);
            if self
                .run_notice
                .is_some_and(|(link, _)| link == (RunLink { task, turn }))
            {
                self.run_notice = None;
            }
        }
    }

    fn open_system_notification(&mut self, ctx: &egui::Context, link: RunLink) {
        if self.notifications.is_some()
            && self
                .history
                .has_run_notification(link.task, link.turn)
                .is_ok_and(|present| present)
        {
            self.open_saved_run(link.task, link.turn);
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
    }

    fn show_notifications(&mut self, ui: &mut Ui) {
        settings(ui, |ui| {
            ui.checkbox(&mut self.pending_notifications_only, "只看待处理");
            match self.history.recent_notifications(self.pending_notifications_only) {
                Ok(notifications) if notifications.is_empty() => {
                    let empty = if self.pending_notifications_only {
                        "没有待处理的任务"
                    } else {
                        "还没有任务通知"
                    };
                    ui.label(RichText::new(empty).color(theme::muted()));
                }
                Ok(notifications) => {
                    for item in notifications {
                        let status = if self.pending_notifications_only {
                            "待处理"
                        } else if item.failed {
                            "运行失败"
                        } else if item.waiting {
                            "等待补充"
                        } else {
                            "已完成"
                        };
                        if notification_row(ui, &item.title, status, &item.created_at) {
                            self.open_saved_run(item.task, item.turn);
                            ui.ctx().request_repaint();
                        }
                    }
                }
                Err(err) => {
                    ui.label(RichText::new(format!("无法读取任务通知：{err:#}")).color(theme::red()));
                }
            }
        });
    }

    fn refresh_tasks(&mut self) {
        match self.history.task_list(Some(self.show_archived)) {
            Ok(tasks) => {
                self.tasks = tasks;
                if !self.search_query.trim().is_empty() {
                    self.update_search();
                }
            }
            Err(err) => self.fail("刷新任务列表失败", err),
        }
    }

    fn update_search(&mut self) {
        let query = self.search_query.trim();
        if query.is_empty() {
            self.search_results.clear();
            return;
        }
        match self.history.search(query, self.show_archived) {
            Ok(results) => self.search_results = results,
            Err(err) => {
                self.search_results.clear();
                self.fail("搜索历史失败", err);
            }
        }
    }

    fn show_task_archive(&mut self, archived: bool) {
        if self.show_archived != archived {
            self.show_archived = archived;
            self.select(None);
            self.refresh_tasks();
        }
    }

    fn archive_task(&mut self, task: i64) {
        if self.execution_lock.is_none() {
            return;
        }
        let archived = !self.show_archived;
        match self.history.edit_task(task, None, None, Some(archived)) {
            Ok(()) => {
                self.select(None);
                self.refresh_tasks();
                self.notice = Some((
                    if archived {
                        "任务已归档"
                    } else {
                        "任务已恢复"
                    }
                    .into(),
                    false,
                ));
            }
            Err(err) => self.fail("无法更新任务归档状态", err),
        }
    }

    fn fail(&mut self, message: &str, error: impl std::fmt::Display) {
        self.notice = Some((format!("{message}：{error:#}"), true));
    }

    fn start_speech(&mut self, action: SpeechAction, turn: Option<i64>) {
        if self.speech.is_some() {
            return;
        }
        match speech::Session::start(action) {
            Ok(session) => {
                self.speech = Some(session);
                self.speaking_turn = turn;
            }
            Err(err) => self.fail("无法使用系统语音", err),
        }
    }

    fn stop_speech(&self) {
        if let Some(speech) = &self.speech {
            speech.stop();
        }
    }

    fn start_reply_speech(&mut self, text: String, turn: i64) {
        let settings = self.reply_autoplay.clone().unwrap_or_default();
        self.start_speech(SpeechAction::Read(text, settings), Some(turn));
    }

    fn autoplays_reply(&self) -> bool {
        self.reply_autoplay.as_ref().is_some_and(|settings| settings.autoplay)
    }

    fn reply_is_visible(&self, ctx: &egui::Context, link: RunLink) -> bool {
        self.page == Page::Task && self.selected == Some(link.task) && reply_window_focused(ctx)
    }

    fn arm_reply_autoplay(&mut self, ctx: &egui::Context, link: RunLink) {
        self.autoplay_pending =
            (self.autoplays_reply() && self.reply_is_visible(ctx, link)).then_some(link);
    }

    fn take_autoplay_reply(&mut self, ctx: &egui::Context) -> Option<(RunLink, String)> {
        let link = self.autoplay_pending?;
        if !self.autoplays_reply() || !self.reply_is_visible(ctx, link) {
            self.autoplay_pending = None;
            return None;
        }
        let turn = &self.turns.iter().find(|record| record.id == link.turn)?.turn;
        if matches!(turn.status, RunStatus::Queued | RunStatus::Running | RunStatus::WaitingInput) {
            return None;
        }
        self.autoplay_pending = None;
        (matches!(turn.status, RunStatus::Complete) && self.speech.is_none() && !turn.reply.trim().is_empty())
            .then(|| (link, turn.reply.clone()))
    }

    fn poll_reply_autoplay(&mut self, ctx: &egui::Context) {
        if self
            .autoplay_playing
            .is_some_and(|link| !self.autoplays_reply() || !self.reply_is_visible(ctx, link))
        {
            self.stop_speech();
            self.autoplay_playing = None;
        }
        if let Some((link, text)) = self.take_autoplay_reply(ctx) {
            self.start_reply_speech(text, link.turn);
            self.autoplay_playing = self.speech.is_some().then_some(link);
        }
    }

    #[cfg(target_os = "macos")]
    fn wake_listening(&self) -> bool {
        self.speech
            .as_ref()
            .is_some_and(|session| session.mode == SpeechMode::Wake)
    }

    fn poll_speech(&mut self, ctx: &egui::Context) {
        let Some(speech) = &self.speech else {
            return;
        };
        #[cfg(target_os = "macos")]
        let wake = speech.mode == SpeechMode::Wake;
        #[cfg(target_os = "macos")]
        if wake && (self.page != Page::Task || !self.draft.text.trim().is_empty()) {
            speech.stop();
        }
        let Some(result) = speech.poll() else {
            ctx.request_repaint_after(Duration::from_millis(90));
            return;
        };
        let preview = speech.mode == SpeechMode::Playback && self.speaking_turn.is_none();
        self.speech = None;
        self.speaking_turn = None;
        self.autoplay_playing = None;
        match result {
            Ok(Some(text)) => {
                let separator = if self.draft.text.ends_with(char::is_whitespace)
                    || self.draft.text.is_empty()
                {
                    ""
                } else {
                    " "
                };
                if self.draft.text.len() + separator.len() + text.len() > run::MAX_PROMPT {
                    self.fail("无法填入听写", "任务输入超过 16 KiB");
                    return;
                }
                self.draft.text.push_str(separator);
                self.draft.text.push_str(&text);
                self.focus_composer = true;
                #[cfg(target_os = "macos")]
                if wake {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
            }
            Ok(None) => {}
            Err(err) => {
                if preview && let Some(dialog) = &mut self.reply_speech_settings {
                    dialog.error = Some(format!("试听失败：{err:#}"));
                } else {
                    self.fail("系统语音", err);
                }
            }
        }
    }

    fn set_gateway(&mut self, gateway: Option<Gateway>) {
        if let Some(gateway) = &gateway
            && !gateway.routes().contains_key(&self.model)
        {
            self.model = gateway.default_route().into();
        }
        if let Some((_, ModelProbe::Waiting(handle))) = self.model_probe.take() {
            handle.abort();
        }
        self.clear_model_verification();
        if let Some((_, handle)) = self.ollama_selection.take() {
            handle.abort();
        }
        self.model_usage = None;
        self.clear_memory_review();
        self.gateway = gateway;
        if let Some(scheduler) = &mut self.scheduler {
            scheduler.rescan();
        }
    }

    fn reload_plugins(&mut self) {
        let plugins::Installed {
            workflows,
            disabled_workflows,
            services,
            skill_has_previous,
            filens,
            transcriber,
            scheduler,
            #[cfg(target_os = "macos")]
            system_calendar,
            system_contacts,
            #[cfg(target_os = "macos")]
            voice_wake,
            history_backup,
            notifications,
            run_queue,
            run_diagnostics,
            edge_audit,
            eval_comparison,
            skill_audit,
            skill_sources,
            model_verification,
            desktop_background,
            reply_autoplay,
            desktop_drafts,
            conversation_navigation,
            artifact_library,
            memory,
            knowledge: knowledge_plugin,
            knowledge_review_all,
            intent,
            #[cfg(any(windows, target_os = "macos"))]
            ocr,
            #[cfg(not(any(windows, target_os = "macos")))]
                ocr: _,
            models,
            model_usage,
            upstream_diagnostics,
            errors,
            ..
        } = plugins::load(&self.root.join("plugins"));
        if self.execution_lock.is_some() {
            let sweep_reviews = knowledge_review_all
                && scheduler
                && knowledge_plugin
                    .as_ref()
                    .is_some_and(|plugin| plugin.options.review);
            let result = if sweep_reviews {
                crate::plugins::scheduler::now().and_then(|now| {
                    self.history.ensure_knowledge_review_sweep(now)
                })
            } else {
                self.history.remove_knowledge_review_sweep()
            };
            if let Err(error) = result {
                self.fail("知识页巡检插件", error);
            }
        }
        self.clear_memory_review();
        self.memory_search = memory::CandidateSearch::default();
        self.webhook_history = None;
        self.workflow_inbox_report = None;
        self.retrieval_workflows = plugins::retrieval_workflows(&workflows).collect();
        self.workflows = workflows;
        self.disabled_workflows = disabled_workflows;
        self.service_plugins = services;
        self.run_queue = run_queue;
        self.queue_limit_edit = None;
        self.skill_has_previous = skill_has_previous;
        if !self.library_enabled() {
            self.library = library::State::default();
            self.previews.prune_library(|_| false);
            if self.page == Page::Library {
                self.page = Page::Plugins;
            }
        }
        self.filens = filens;
        self.transcriber = transcriber;
        self.system_contacts = system_contacts;
        self.history_backup.configure(history_backup);
        self.run_diagnostics = run_diagnostics;
        self.devices.configure_audit(edge_audit);
        self.mcp_probe = None;
        self.automation_references = None;
        self.workflow_history = None;
        self.eval_comparison_enabled = eval_comparison;
        self.skill_audit = skill_audit;
        self.skill_sources_enabled = skill_sources;
        self.model_verification_enabled = model_verification;
        if !model_verification {
            self.clear_model_verification();
        }
        if !eval_comparison {
            self.eval_comparison = None;
            self.eval_batch = None;
            self.skill_version_history = None;
            self.skill_candidates = None;
            self.skill_suggestion = None;
            if self
                .skill_preview
                .as_ref()
                .is_some_and(|preview| preview.review.is_some())
            {
                self.skill_preview = None;
            }
        }
        self.desktop_background = desktop_background;
        self.reply_autoplay = reply_autoplay.filter(|_| speech::AVAILABLE);
        self.conversation_navigation = conversation_navigation;
        if self.artifact_library.enabled != artifact_library {
            self.artifact_library = artifact_library::State::new(artifact_library);
            if !artifact_library && self.page == Page::ArtifactLibrary {
                self.page = Page::Plugins;
                self.task_panel = None;
            }
        }
        if self.draft_recovery.enabled != desktop_drafts {
            self.draft_recovery.enabled = desktop_drafts;
            self.restore_draft();
        }
        #[cfg(target_os = "macos")]
        {
            self.calendar.set_enabled(system_calendar);
            if !system_calendar && self.page == Page::SystemCalendar {
                self.page = Page::Plugins;
            }
            self.contacts.set_enabled(system_contacts);
            if !system_contacts && self.page == Page::SystemContacts {
                self.page = Page::Plugins;
            }
            if self.voice_wake != voice_wake && self.wake_listening() {
                self.stop_speech();
            }
            self.voice_wake = voice_wake;
        }
        self.clear_intent();
        self.intent_router = intent;
        if self.notifications.is_some() != notifications.is_some()
            && let Some(system) = &mut self.system_notifications
        {
            system.set_enabled(notifications.is_some());
        }
        self.notifications = notifications;
        self.memory = memory;
        self.apply_knowledge_plugin(knowledge_plugin);
        if !memory {
            self.memory_editor = None;
            self.previews.prune_memories(|_| false);
            if self.page == Page::Memories {
                self.page = Page::Plugins;
            }
        }
        if notifications.is_none() {
            self.run_notice = None;
            if self.page == Page::Notifications {
                self.page = Page::Plugins;
            }
        }
        if scheduler {
            self.scheduler
                .get_or_insert_with(schedules::State::default)
                .rescan();
        } else {
            self.scheduler = None;
            if self.page == Page::Schedules {
                self.page = Page::Plugins;
            }
        }
        #[cfg(any(windows, target_os = "macos"))]
        {
            self.ocr = ocr;
        }
        self.plugin_errors = errors;
        self.refresh_archived_plugins();
        self.thumbnails.clear();
        if models != self.model_plugins
            || self
                .gateway
                .as_ref()
                .is_none_or(|gateway| {
                    gateway.usage_enabled() != model_usage
                        || gateway.upstream_diagnostics_enabled() != upstream_diagnostics
                })
        {
            let (_, gateway) = plugins::read_models(&self.root, &models);
            self.model_plugins = models;
            match gateway {
                Ok(gateway) => self.set_gateway(gateway),
                Err(err) => {
                    self.set_gateway(None);
                    self.plugin_errors.push(format!("模型配置不可用：{err:#}"));
                }
            }
        } else if let Some(gateway) = self.gateway.as_ref() {
            let policy = model_gateway::provider_maintenance::read_active(&self.root)
                .map(|manifest| manifest.map(|(_, paused)| paused).unwrap_or_default());
            match policy.and_then(|paused| gateway.with_paused_providers(paused)) {
                Ok(gateway) => self.gateway = Some(gateway),
                Err(error) => self.plugin_errors.push(format!("供应商维护：{error:#}")),
            }
        }
    }

    fn save_config(&mut self) {
        if self.execution_lock.is_none() {
            self.fail("无法保存模型配置", "当前实例以只读方式打开");
            return;
        }
        let result = Config::parse(&self.config)
            .and_then(|config| plugins::model_gateway(&self.root, config, &self.model_plugins))
            .and_then(|gateway| {
                atomic_write(&self.root.join("models.toml"), self.config.as_bytes())
                    .context("写入配置失败")?;
                Ok(gateway)
            });
        match result {
            Ok(gateway) => {
                let first_chat = self.gateway.is_none()
                    && gateway
                        .routes()
                        .keys()
                        .any(|alias| gateway.can_chat_text(alias));
                self.set_gateway(Some(gateway));
                self.notice = Some(("模型配置已保存".into(), false));
                if first_chat && self.page == Page::Models {
                    self.page = Page::Task;
                    self.focus_composer = true;
                }
            }
            Err(err) => self.fail("无法保存模型配置", err),
        }
    }

    fn new_task(&mut self) {
        self.show_task_archive(false);
        self.select(None);
        self.focus_composer = true;
    }

    fn open_history(&mut self) {
        self.stop_speech();
        if self.devices.sharing() {
            self.refresh_tasks();
        }
        self.page = Page::History;
    }

    fn open_tasks(&mut self) {
        match Page::task_landing(&self.history) {
            Ok(Page::History) => self.open_history(),
            Ok(page) => self.page = page,
            Err(err) => self.fail("无法读取任务记录", err),
        }
    }

    fn sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("sidebar")
            .exact_width(90.0)
            .resizable(false)
            .show_separator_line(true)
            .frame(
                Frame::new()
                    .fill(self.chrome.tint(theme::rail()))
                    .inner_margin(egui::Margin::symmetric(8, 12)),
            )
            .show(ctx, |ui| {
                if cfg!(target_os = "macos") {
                    ui.add_space(24.0);
                }
                let website = ui
                    .with_layout(Layout::top_down(Align::Center), |ui| {
                        brand(ui, 35.0);
                        ui.add(
                            egui::Label::new(heading("Mocon", 14.0).color(theme::rail_ink()))
                                .selectable(false),
                        );
                    })
                    .response
                    .interact(egui::Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("打开 Mocon 官网");
                website.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Link,
                        ui.is_enabled(),
                        "打开 Mocon 官网",
                    )
                });
                if website.has_focus() {
                    ui.painter().rect_stroke(
                        website.rect.expand(3.0),
                        8,
                        Stroke::new(2.0, theme::rail_selected()),
                        egui::StrokeKind::Inside,
                    );
                }
                if website.clicked() {
                    ctx.open_url(egui::OpenUrl::new_tab("https://mocon.cc/"));
                }
                ui.add_space(16.0);
                ui.with_layout(Layout::top_down(Align::Center), |ui| {
                    let tasks = matches!(self.page, Page::Task | Page::History);
                    if rail_button(ui, Icon::Pen, "任务", tasks).clicked() {
                        self.open_tasks();
                    }
                    if rail_button(ui, Icon::Link, "连接设备", self.page == Page::Devices).clicked()
                    {
                        self.stop_speech();
                        self.page = Page::Devices;
                    }
                    if self.shared_workspace.connected() {
                        let shared = rail_button(
                            ui,
                            Icon::Message,
                            "共享工作区",
                            self.page == Page::SharedWorkspace,
                        );
                        let dot_pos = egui::pos2(shared.rect.center().x + 11.0, shared.rect.top() + 11.0);
                        ui.painter().circle(
                            dot_pos,
                            3.5,
                            theme::online(),
                            Stroke::new(1.5, theme::rail()),
                        );
                        if shared.clicked() {
                            self.stop_speech();
                            self.page = Page::SharedWorkspace;
                        }
                    }
                });
                ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                    let settings =
                        matches!(self.page, Page::Models | Page::Plugins | Page::Storage);
                    let pages = [
                        (Page::Schedules, "计划任务", self.scheduler.is_some()),
                        #[cfg(target_os = "macos")]
                        (Page::SystemCalendar, "系统日历", self.calendar.enabled),
                        #[cfg(target_os = "macos")]
                        (Page::SystemContacts, "系统联系人", self.contacts.enabled),
                        (Page::Notifications, "通知", self.notifications.is_some()),
                        (Page::Memories, "记忆", self.memory),
                        (Page::Knowledge, "知识页", self.knowledge_plugin.is_some()),
                        (Page::Library, "资料库", self.library_enabled()),
                        (Page::ArtifactLibrary, "产物库", self.artifact_library.enabled),
                    ];
                    let show_more = speech::AVAILABLE
                        || self.desktop_background
                        || pages.iter().any(|(_, _, visible)| *visible);
                    #[cfg(target_os = "macos")]
                    let show_more = show_more || self.voice_wake.is_some();
                    if show_more {
                        let more = !settings
                            && !matches!(
                                self.page,
                                Page::Task | Page::History | Page::Devices | Page::SharedWorkspace
                            );
                        let menu = rail_button(ui, Icon::More, "更多", more);
                        egui::Popup::menu(&menu).width(156.0).gap(6.0).show(|ui| {
                            for (page, label, visible) in pages {
                                if visible && ui.button(label).clicked() {
                                    self.stop_speech();
                                    if page == Page::Memories {
                                        self.memory_before = None;
                                    }
                                    if page == Page::Library && self.page != page {
                                        self.task_panel = None;
                                    }
                                    if page == Page::ArtifactLibrary {
                                        self.open_artifact_library();
                                    } else {
                                        self.page = page;
                                    }
                                    ui.close();
                                }
                            }
                            if speech::AVAILABLE && ui.button("听写语言").clicked() {
                                self.open_dictation_languages(ctx);
                                ui.close();
                            }
                            #[cfg(target_os = "macos")]
                            if let Some(settings) = &self.voice_wake {
                                let stop = self.wake_listening();
                                let ready = self.page == Page::Task
                                    && self.speech.is_none()
                                    && self.draft.text.trim().is_empty();
                                let label = if stop {
                                    "停止语音唤醒"
                                } else {
                                    "开始语音唤醒"
                                };
                                if ui
                                    .add_enabled(stop || ready, egui::Button::new(label))
                                    .on_disabled_hover_text("打开空草稿后可开始语音唤醒")
                                    .clicked()
                                {
                                    if stop {
                                        self.stop_speech();
                                    } else {
                                        self.start_speech(
                                            SpeechAction::Wake(settings.clone()),
                                            None,
                                        );
                                    }
                                    ui.close();
                                }
                            }
                            if self.desktop_background && ui.button("退出应用").clicked() {
                                self.request_exit(ctx);
                                ui.close();
                            }
                        });
                    }
                    if rail_button(ui, Icon::Settings, "设置", settings).clicked() && !settings {
                        self.stop_speech();
                        self.page = Page::Models;
                    }
                    let next_mode = theme::mode().toggle();
                    let theme_icon = if theme::is_dark() { Icon::Sun } else { Icon::Moon };
                    if rail_button(ui, theme_icon, next_mode.label(), false)
                        .on_hover_text("切换浅色 / 深色外观")
                        .clicked()
                    {
                        theme::set_mode(next_mode);
                        theme::save_preference(&self.root, next_mode);
                        theme::apply_visuals(ctx);
                        ctx.request_repaint();
                    }
                });
            });
    }

    fn section_tabs(&mut self, ctx: &egui::Context) {
        // ponytail: group the existing pages without a second navigation state.
        if !matches!(self.page, Page::Models | Page::Plugins | Page::Storage) {
            return;
        }
        egui::TopBottomPanel::top("section-tabs")
            .frame(
                Frame::new()
                    .fill(self.chrome.tint(theme::canvas()))
                    .inner_margin(egui::Margin::symmetric(18, 4)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for (page, label) in [
                        (Page::Models, "模型"),
                        (Page::Plugins, "插件"),
                        (Page::Storage, "本地数据"),
                    ] {
                        if ui.selectable_label(self.page == page, label).clicked() {
                            self.page = page;
                            ctx.request_repaint();
                        }
                    }
                });
            });
    }

    fn task_history(&mut self, ui: &mut Ui) {
        ui.with_layout(Layout::top_down(Align::Center), |ui| {
            let size = egui::vec2(ui.available_width().min(748.0), ui.available_height());
            ui.allocate_ui_with_layout(size, Layout::top_down(Align::Min), |ui| {
                ui.set_width(size.x);
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label(heading("历史任务", 30.0));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(egui::Button::new("新任务").min_size(egui::vec2(82.0, 32.0)))
                            .clicked()
                        {
                            self.new_task();
                        }
                    });
                });
                ui.add_space(10.0);
                let search_focus = ui.memory(|memory| memory.has_focus(egui::Id::new(TASK_SEARCH)));
                let search_changed = Frame::new()
                    .fill(theme::paper())
                    .stroke(Stroke::new(
                        1.0,
                        if search_focus { theme::accent() } else { theme::input_line() },
                    ))
                    .corner_radius(7)
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                            draw_icon(ui, Icon::Search, rect.center(), theme::muted());
                            let spare = if self.search_query.is_empty() {
                                0.0
                            } else {
                                26.0
                            };
                            let search = ui.add(
                                egui::TextEdit::singleline(&mut self.search_query)
                                    .id(egui::Id::new(TASK_SEARCH))
                                    .frame(false)
                                    .hint_text(RichText::new("搜索任务、回复或文件").color(theme::muted()))
                                    .char_limit(160)
                                    .desired_width((ui.available_width() - spare).max(30.0)),
                            );
                            let mut changed = search.changed();
                            if spare > 0.0
                                && ui
                                    .add(egui::Button::new("×").small())
                                    .on_hover_text("清空搜索")
                                    .clicked()
                            {
                                self.search_query.clear();
                                search.request_focus();
                                changed = true;
                            }
                            changed
                        })
                        .inner
                    })
                    .inner;
                if search_changed {
                    self.update_search();
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    for (archived, label) in [(false, "任务"), (true, "归档")] {
                        if ui
                            .selectable_label(self.show_archived == archived, label)
                            .clicked()
                        {
                            self.show_task_archive(archived);
                            self.page = Page::History;
                        }
                    }
                });
                ui.add_space(8.0);
                let available = ui.available_height();
                let mut select = None;
                let has_query = !self.search_query.trim().is_empty();
                let (count, pinned) = if has_query {
                    (self.search_results.len(), 0)
                } else {
                    (
                        self.tasks.len(),
                        self.tasks.partition_point(|task| task.pinned),
                    )
                };
                let recent_header = (pinned > 0 && pinned < count).then_some(pinned + 1);
                let row_count =
                    count + 1 + usize::from(recent_header.is_some() || (has_query && count == 0));
                // ponytail: headings share the single-line task height so egui can skip off-screen rows.
                egui::ScrollArea::vertical()
                    .id_salt("tasks")
                    .max_height(available)
                    .auto_shrink([false, false])
                    .show_rows(ui, NAV_ROW_HEIGHT, row_count, |ui, rows| {
                        ui.set_width(ui.available_width().max(1.0));
                        for row in rows {
                            let label = match row {
                                0 if has_query => Some("搜索结果"),
                                0 if pinned > 0 => Some("已置顶"),
                                0 if self.show_archived && count == 0 => Some("暂无归档任务"),
                                0 if self.show_archived => Some("归档任务"),
                                0 if count > 0 => Some("最近任务"),
                                0 => Some("暂无任务"),
                                _ if count == 0 => Some("未找到相关任务"),
                                _ if recent_header == Some(row) && self.show_archived => {
                                    Some("其他归档任务")
                                }
                                _ if recent_header == Some(row) => Some("最近任务"),
                                _ => None,
                            };
                            if let Some(label) = label {
                                ui.allocate_ui_with_layout(
                                    egui::vec2(ui.available_width(), NAV_ROW_HEIGHT),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        ui.set_min_height(NAV_ROW_HEIGHT);
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(label).size(DETAIL_SIZE).color(theme::muted()),
                                            )
                                            .truncate(),
                                        );
                                    },
                                );
                                continue;
                            }
                            let index = row
                                - 1
                                - usize::from(recent_header.is_some_and(|header| row > header));
                            let (task, matched) = if has_query {
                                let (task, matched) = &self.search_results[index];
                                (task, *matched)
                            } else {
                                (&self.tasks[index], None)
                            };
                            let running = self.job.as_ref().is_some_and(|job| job.task == task.id)
                                || self
                                    .devices
                                    .view()
                                    .and_then(|view| view.active)
                                    .is_some_and(|(id, _)| id == task.id);
                            let title = running.then(|| format!("•  {}", task.title));
                            let active = self.selected == Some(task.id);
                            let response = ui.push_id(task.id, |ui| {
                                history_row(ui, title.as_deref().unwrap_or(&task.title), active)
                                    .on_hover_text(&task.title)
                            });
                            if response.inner.clicked() {
                                select = Some((task.id, matched));
                            }
                        }
                    });
                if let Some((task, matched)) = select {
                    self.select(Some(task));
                    if matched.is_some() {
                        self.scroll_to_last = false;
                        self.scroll_to_record = matched;
                    }
                    ui.ctx().request_repaint();
                }
            });
        });
    }

    fn header(
        &mut self,
        ctx: &egui::Context,
        show_window_controls: bool,
    ) -> (egui::Rect, preview_tabs::Output) {
        let mut preview_actions = preview_tabs::Output::default();
        let image_ocr = self.image_ocr_available();
        let title = titlebar(ctx, show_window_controls, self.chrome.tint(theme::canvas()), |ui| {
            if self.page == Page::Task {
                let task = self
                    .selected
                    .and_then(|id| self.tasks.iter().find(|task| task.id == id))
                    .cloned();
                if task.is_some() || !self.previews.is_empty() {
                    let menu = icon_button(ui, Icon::More, "任务操作", true, None);
                    egui::Popup::menu(&menu).show(|ui| {
                        if self.can_open_conversation_nav()
                            && ui.button("会话导航").clicked()
                        {
                            self.open_conversation_nav(ui.ctx(), Some(menu.id));
                            ui.close();
                        }
                        for (panel, label, enabled) in [
                            (TaskPanel::Activity, "运行记录", task.is_some()),
                            (TaskPanel::Artifacts, "任务产物", task.is_some()),
                            (
                                TaskPanel::Previews,
                                "文件预览",
                                self.task_panel != Some(TaskPanel::Previews)
                                    && !self.previews.is_empty(),
                            ),
                        ] {
                            if enabled {
                                let selected = self.task_panel == Some(panel);
                                if ui.selectable_label(selected, label).clicked() {
                                    self.task_panel = (!selected).then_some(panel);
                                    ui.close();
                                }
                            }
                        }
                        if self.task_panel == Some(TaskPanel::Previews) {
                            self.previews
                                .active_menu(ui, &mut preview_actions, image_ocr);
                        }
                        let Some(task) = &task else {
                            return;
                        };
                        ui.separator();
                        let pin_label = if task.pinned {
                            "取消置顶"
                        } else {
                            "置顶任务"
                        };
                        if ui
                            .add_enabled(
                                self.execution_lock.is_some(),
                                egui::Button::new(pin_label),
                            )
                            .clicked()
                        {
                            match self.history.pin(task.id, !task.pinned) {
                                Ok(()) => self.refresh_tasks(),
                                Err(err) => self.fail("更新置顶状态失败", err),
                            }
                            ui.close();
                        }
                        let archive_label = if self.show_archived {
                            "从归档恢复"
                        } else {
                            "归档任务"
                        };
                        if ui
                            .add_enabled(
                                self.execution_lock.is_some(),
                                egui::Button::new(archive_label),
                            )
                            .clicked()
                        {
                            self.archive_task(task.id);
                            ui.close();
                        }
                        if self.execution_lock.is_some()
                            && self.library_enabled()
                            && let Ok(library) = self.history.library_tasks()
                        {
                            let included = library.contains(&task.id);
                            let label = if included {
                                "移出资料库"
                            } else {
                                "将任务附件加入资料库"
                            };
                            if ui
                                .add_enabled(self.job.is_none(), egui::Button::new(label))
                                .on_hover_text("资料检索工作流可以将命中的附件正文提供给所选模型")
                                .clicked()
                            {
                                self.set_library_membership(task.id, !included);
                                ui.close();
                            }
                        }
                        if ui
                            .add_enabled(
                                self.execution_lock.is_some(),
                                egui::Button::new("重命名任务"),
                            )
                            .clicked()
                        {
                            self.rename = Some((task.clone(), true));
                            ui.close();
                        }
                    });
                }
                self.model_picker(ui);
                self.chrome.title(
                    ui,
                    task.as_ref().map_or("工作台", |task| task.title.as_str()),
                )
            } else {
                if self.page == Page::SharedWorkspace
                    && !self.shared_workspace.preview_open
                    && !self.shared_workspace.previews.is_empty()
                    && icon_button(ui, Icon::File(""), "展开文件预览", true, None).clicked()
                {
                    self.shared_workspace.preview_open = true;
                }
                if self.job.is_some()
                    && icon_button(ui, Icon::Stop, "停止任务", true, Some(theme::tint())).clicked()
                {
                    self.stop();
                }
                self.chrome.title(
                    ui,
                    match self.page {
                        Page::History => "任务",
                        Page::Models | Page::Plugins | Page::Storage => "设置",
                        Page::Devices => "连接设备",
                        Page::SharedWorkspace => "共享工作区",
                        Page::Schedules => "计划任务",
                        #[cfg(target_os = "macos")]
                        Page::SystemCalendar => "系统日历",
                        #[cfg(target_os = "macos")]
                        Page::SystemContacts => "系统联系人",
                        Page::Notifications => "通知",
                        Page::Memories => "记忆",
                        Page::Knowledge => "知识页",
                        Page::Library => "资料库",
                        Page::ArtifactLibrary => "产物库",
                        Page::Task => "工作台",
                    },
                )
            }
        });
        (title, preview_actions)
    }

    fn composer_panel(&mut self, ctx: &egui::Context, window: &eframe::Frame) {
        let available = ctx.available_rect();
        let panel = egui::TopBottomPanel::bottom("composer")
            .default_height(147.0)
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(theme::canvas())
                    .inner_margin(egui::Margin::symmetric(18, 18)),
            )
            .show(ctx, |ui| {
                ui.with_layout(Layout::top_down(Align::Center), |ui| {
                    narrow(ui, COLUMN, |ui| self.composer(ui, window));
                });
            });
        if (panel.response.rect.bottom() - available.bottom()).abs() > 0.5
            && panel.response.rect.height() < available.height()
        {
            ctx.request_repaint();
        }
    }

    fn empty_state(&mut self, ui: &mut Ui, window: &eframe::Frame) {
        let breathing_room = (ui.available_height() * 0.13).clamp(24.0, 94.0);
        egui::ScrollArea::vertical()
            .id_salt("start-workspace")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.with_layout(Layout::top_down(Align::Center), |ui| {
                    ui.add_space(12.0);
                    narrow(ui, 1100.0, |ui| {
                        Frame::new()
                            .fill(theme::workspace())
                            .stroke(Stroke::new(1.0, theme::line()))
                            .shadow(theme::card_shadow())
                            .corner_radius(24)
                            .inner_margin(if ui.available_width() < 790.0 { 24 } else { 36 })
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.add_space(breathing_room);
                                ui.horizontal(|ui| {
                                    brand(ui, 42.0);
                                    ui.add_space(6.0);
                                    ui.vertical(|ui| {
                                        ui.label(heading("开始新任务", 32.0));
                                        ui.label(
                                            RichText::new("写下想做的事，或拖入文件。")
                                                .size(BODY_SIZE)
                                                .color(theme::muted()),
                                        );
                                    });
                                });
                                ui.add_space(18.0);
                                if ui.available_width() >= 660.0 {
                                    let composer_width = ui.available_width() - 240.0;
                                    ui.horizontal_top(|ui| {
                                        ui.spacing_mut().item_spacing.x = 20.0;
                                        narrow(ui, composer_width, |ui| self.composer(ui, window));
                                        ui.vertical(|ui| self.starter_examples(ui));
                                    });
                                } else {
                                    self.composer(ui, window);
                                    ui.add_space(12.0);
                                    self.starter_examples(ui);
                                }
                                ui.add_space(breathing_room);
                            });
                    });
                });
            });
    }

    fn starter_examples(&mut self, ui: &mut Ui) {
        ui.label(heading("从一个例子开始", CONTROL_SIZE));
        ui.add_space(6.0);
        for (icon, label, prompt) in STARTERS {
            let response = ui
                .scope(|ui| {
                    ui.spacing_mut().button_padding.x = 42.0;
                    ui.add(
                        egui::Button::new(label)
                            .min_size([ui.available_width(), 43.0].into())
                            .corner_radius(10)
                            .frame_when_inactive(false),
                    )
                })
                .inner;
            let center = egui::pos2(response.rect.left() + 18.0, response.rect.center().y);
            ui.painter().rect_filled(
                egui::Rect::from_center_size(center, Vec2::splat(30.0)),
                9,
                theme::tint(),
            );
            draw_icon(ui, icon, center, theme::accent());
            draw_icon(
                ui,
                Icon::Chevron,
                egui::pos2(response.rect.right() - 12.0, center.y),
                theme::muted(),
            );
            if response.clicked() {
                self.use_starter(prompt);
                ui.ctx().request_repaint();
            }
        }
    }

    fn use_starter(&mut self, prompt: &str) {
        let draft = &mut self.draft.text;
        if draft.trim().is_empty()
            || STARTERS
                .iter()
                .any(|(_, _, example)| draft.as_str() == *example)
        {
            *draft = prompt.to_owned();
        } else {
            draft.push_str("\n\n");
            draft.push_str(prompt);
        }
        self.clear_intent();
        self.focus_composer = true;
    }

    fn patch_preview_enabled(&self) -> bool {
        self.workflows
            .iter()
            .any(|workflow| workflow.kind == plugins::WorkflowKind::CodePatch)
    }

    fn thread(&mut self, ui: &mut Ui) -> Option<(i64, usize)> {
        let mut read = None;
        let mut preview = None;
        let mut video_export = None;
        let mut citation = None;
        let mut retry = false;
        let mut resume = None;
        let mut answer = None;
        let mut cancel_question = None;
        let mut shared_action = None;
        let mut reuse = None;
        let mut edit_history = None;
        let mut reply_action = None;
        let mut remember = None;
        let mut save_knowledge = None;
        let mut skill_suggestion = None;
        let mut failed_skill = None;
        let mut completed_skill = None;
        let mut inspected_form = None;
        let mut form_correction = None;
        let scroll_to_last = std::mem::take(&mut self.scroll_to_last);
        let scroll_to_record = self.scroll_to_record.take();
        let active_run = self
            .job
            .as_ref()
            .filter(|job| Some(job.task) == self.selected)
            .map(|job| job.record.id)
            .or_else(|| {
                self.devices
                    .view()?
                    .active
                    .filter(|(task, _)| Some(*task) == self.selected)
                    .map(|(_, turn)| turn)
            });
        let shared_can_start = self.devices.can_start();
        let shared_can_control = self.devices.can_control();
        let patch_previews = self.patch_preview_enabled();
        egui::ScrollArea::vertical()
            .id_salt(("thread", self.selected))
            .stick_to_bottom(active_run.is_some())
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.with_layout(Layout::top_down(Align::Center), |ui| {
                    narrow(ui, COLUMN, |ui| {
                        let size = (ui.available_width(), ui.ctx().pixels_per_point());
                        if self.thread_size != size {
                            self.turn_heights.clear();
                            self.thread_size = size;
                        }
                        let clip = ui.clip_rect();
                        for (index, record) in self.turns.iter().enumerate() {
                            let turn = &record.turn;
                            let memory_scope = self.memory_scope_for(turn);
                            let top = ui.next_widget_position().y;
                            if scroll_to_record != Some(record.id)
                                && let Some(&height) = self.turn_heights.get(&record.id)
                                && (top >= clip.bottom() || top + height <= clip.top())
                            {
                                ui.allocate_space(egui::vec2(0.0, height));
                                continue;
                            }
                            let parent = &mut *ui;
                            let mut row_ui = parent.new_child(egui::UiBuilder::new().id(parent.id().with(record.id)));
                            let ui = &mut row_ui;
                            if index > 0 {
                                ui.add_space(22.0);
                                ui.separator();
                            }
                            ui.add_space(10.0);
                            if scroll_to_record == Some(record.id) {
                                ui.scroll_to_cursor_animation(Some(Align::TOP), egui::style::ScrollAnimation::none());
                            }
                            ui.with_layout(Layout::top_down(Align::Max), |ui| {
                                let limit = ui.available_width() * 0.84;
                                Frame::new()
                                    .fill(theme::surface())
                                    .stroke(Stroke::new(1.0, theme::line()))
                                    .inner_margin(egui::Margin::symmetric(17, 12))
                                    .corner_radius(20)
                                    .show(ui, |ui| {
                                        ui.set_max_width(limit);
                                        ui.add(
                                            egui::Label::new(RichText::new(&turn.prompt).size(BODY_SIZE))
                                                .wrap()
                                                .halign(Align::Min)
                                                .selectable(true)
                                        );
                                        if !turn.attachments.is_empty() {
                                            ui.horizontal_wrapped(|ui| {
                                                for (index, name) in turn.attachments.iter().enumerate() {
                                                    let source = PreviewSource::Attachment(record.id, index);
                                                    let media = self.thumbnails.media.get(&source).and_then(Option::as_ref);
                                                    let has_layout = turn.documents.contains(&index);
                                                    let render = has_layout && attachment_cards::use_renderer(name);
                                                    let preview_only = render && !self.history.has_attachment_text(record.id, index).unwrap_or(false);
                                                    let card = attachment_cards::show(ui, name, media, has_layout, preview_only, false);
                                                    if card.open.clicked() {
                                                        preview = Some(source);
                                                    }
                                                    if ui.is_rect_visible(card.open.rect) && !self.thumbnails.media.contains_key(&source) {
                                                        if render && self.filens.as_ref().is_some_and(plugins::Filens::has_thumbnails) {
                                                            #[cfg(any(windows, target_os = "macos"))]
                                                            self.thumbnails.request(source);
                                                        } else {
                                                            let media = if turn.images.contains(&index) {
                                                                self.history.image(record.id, index).and_then(|data| image_texture(ui.ctx(), name, &data, 160))
                                                                    .ok().map(attachment_cards::Media::Texture)
                                                            } else if render {
                                                                None
                                                            } else {
                                                                turn.documents.contains(&index).then(|| self.history.document(record.id, index).ok())
                                                                    .flatten().and_then(|document| attachment_cards::office_cover(ui.ctx(), name, &document))
                                                                    .or_else(|| self.history.attachment_text(record.id, index).ok().flatten().as_deref()
                                                                        .and_then(attachment_cards::excerpt))
                                                            };
                                                            if media.is_some() { ui.ctx().request_repaint(); }
                                                            self.thumbnails.media.insert(source, media);
                                                        }
                                                    }
                                                }
                                            });
                                        }
                                    });
                                });
                            ui.add_space(22.0);
                            ui.horizontal_wrapped(|ui| {
                                brand(ui, 24.0);
                                ui.label(heading("Mocon", CONTROL_SIZE));
                                if !turn.model.is_empty() {
                                    ui.label(RichText::new(&turn.model).color(theme::muted()).size(DETAIL_SIZE));
                                }
                                if let Some(workflow) = &turn.workflow {
                                    ui.label(RichText::new(workflow).color(theme::muted()).size(DETAIL_SIZE));
                                }
                                if turn.retry_of.is_some() {
                                    ui.label(RichText::new("重试").color(theme::muted()).size(DETAIL_SIZE));
                                }
                            });
                            ui.add_space(5.0);
                            if let Some(pack) = turn.project_context() {
                                let label = if pack.is_skill() { "技能参考" } else { "项目资料" };
                                let title = format!("{label} · {} · {}", pack.title, pack.revision);
                                disclosure(ui, (record.id, "project-context"), &title, true, |ui| {
                                    for (file_index, file) in pack.files.iter().enumerate() {
                                        if quiet_action(ui, &file.name).on_hover_text(&file.sha256).clicked() {
                                            preview = Some(PreviewSource::Project(record.id, file_index));
                                        }
                                    }
                                });
                            }
                            let mut reply_start = 0;
                            for (offset, rows, count) in tool_groups(&turn.reply, &turn.activities) {
                                if let Some(source) = render_markdown(ui, &mut self.markdown, &turn.reply[reply_start..offset]) {
                                    citation = Some((record.id, source));
                                }
                                reply_start = offset;
                                let first = rows.start;
                                show_tool_group(ui, (record.id, "reads", first), count, |ui| {
                                    for activity_index in rows {
                                        let activity = &turn.activities[activity_index];
                                        let ActivityKind::Tool { title, ok, preview: tool_preview } = &activity.kind else { continue; };
                                        if let Some(ToolPreview::Artifact(index)) = tool_preview
                                            && let Some(artifact) = turn.artifacts.get(*index)
                                        {
                                            if patch_previews && *ok && patch_preview::supports(artifact) {
                                                if patch_preview::open_button(ui, &artifact.name).clicked() {
                                                    preview = Some(PreviewSource::Artifact(record.id, *index));
                                                }
                                                continue;
                                            }
                                            if artifact.comparison.is_some()
                                                || artifact.is_web_form_report()
                                                || artifact.name == plugins::interactive_table::NAME
                                            {
                                                let clicked = if artifact.comparison.is_some() {
                                                    ui.add(primary("查看报价对比", 112.0)).clicked()
                                                } else {
                                                    quiet_action(ui, title).clicked()
                                                };
                                                if clicked {
                                                    preview = Some(PreviewSource::Artifact(record.id, *index));
                                                }
                                                continue;
                                            }
                                        }
                                        disclosure(ui, (record.id, activity_index), title, *ok, |ui| {
                                            match tool_preview {
                                                Some(ToolPreview::Text(text)) => {
                                                    if let Some(index) = read_attachment_index(activity, &turn.attachments)
                                                        && quiet_action(ui, "在侧栏打开附件").clicked()
                                                    {
                                                        preview = Some(PreviewSource::Attachment(record.id, index));
                                                    }
                                                    preview_text(ui, text);
                                                }
                                                Some(ToolPreview::HistoryArtifact(number)) => {
                                                    if let Some(source) = turn.history_artifact(*number)
                                                        && quiet_action(ui, "在侧栏打开").clicked()
                                                    {
                                                        preview = Some(PreviewSource::Artifact(source.turn, source.index));
                                                    }
                                                }
                                                Some(ToolPreview::WebSnapshot { title, url, text, .. }) => {
                                                    let label = if title.is_empty() { url } else { title };
                                                    if url::Url::parse(url).is_ok_and(|url| matches!(url.scheme(), "http" | "https")) {
                                                        ui.hyperlink_to(label, url);
                                                    }
                                                    if quiet_action(ui, "查看网页截图").clicked() {
                                                        preview = Some(PreviewSource::WebSnapshot(record.id, activity_index));
                                                    }
                                                    preview_text(ui, text);
                                                }
                                                Some(ToolPreview::LibraryHits(hits)) => {
                                                    if hits.is_empty() {
                                                        ui.label(RichText::new("未找到匹配资料").color(theme::muted()));
                                                    }
                                                    for hit in hits {
                                                        let location = hit.excerpt.location.clone().unwrap_or_else(|| format!("第 {} 行", hit.excerpt.line));
                                                        let label = format!("{} · {} · {location}", hit.task, hit.file);
                                                        if quiet_action(ui, &label).clicked() {
                                                            citation = Some((record.id, Citation::Library(hit.reference)));
                                                        }
                                                        ui.label(RichText::new(&hit.excerpt.text).color(theme::muted()));
                                                    }
                                                }
                                                Some(ToolPreview::MemoryHits(hits)) => {
                                                    memory::show_hits(ui, &self.history, record, memory_scope, hits, &mut citation);
                                                }
                                                Some(ToolPreview::ConversationHits(hits)) => {
                                                    if hits.is_empty() {
                                                        ui.label(RichText::new("未找到匹配问答").color(theme::muted()));
                                                    }
                                                    for hit in hits {
                                                        let label = format!("{} · 第 {} 行", hit.reference.title(), hit.reference.line);
                                                        if quiet_action(ui, &label).clicked() {
                                                            citation = Some((record.id, Citation::Conversation(hit.reference)));
                                                        }
                                                        ui.label(RichText::new(&hit.text).color(theme::muted()));
                                                    }
                                                }
                                                Some(ToolPreview::Image(index)) => {
                                                    match load_preview(ui.ctx(), &self.history, &mut self.images, (record.id, *index)) {
                                                        Ok(texture) => {
                                                            let width = ui.available_width().min(510.0);
                                                            let height = (ui.ctx().content_rect().height() * 0.29).min(260.0);
                                                            let name = turn.attachments.get(*index).map(String::as_str).unwrap_or("图片附件");
                                                            let response = ui.add(egui::Image::new(&texture).max_size([width, height].into())
                                                                .corner_radius(8).alt_text(name).sense(egui::Sense::click()));
                                                            if response.on_hover_text("在侧栏打开").clicked()
                                                                || quiet_action(ui, "在侧栏打开").clicked() {
                                                                preview = Some(PreviewSource::Attachment(record.id, *index));
                                                            }
                                                        }
                                                        Err(err) => { ui.label(RichText::new(format!("{err:#}")).color(theme::red())); }
                                                    }
                                                }
                                                Some(ToolPreview::Artifact(index)) => {
                                                    if let Some(artifact) = turn.artifacts.get(*index) {
                                                        preview_artifact(ui, artifact);
                                                        if quiet_action(ui, if artifact.video.is_some() { "播放视频" } else { "打开产物" }).clicked() {
                                                            preview = Some(PreviewSource::Artifact(record.id, *index));
                                                        }
                                                        if artifact.video.is_some() && quiet_action(ui, "保存视频").clicked() {
                                                            video_export = Some((record.id, *index));
                                                        }
                                                    }
                                                }
                                                None => { ui.label(RichText::new(if *ok { "工具已完成" } else { "工具执行失败" }).color(theme::muted())); }
                                            }
                                        });
                                    }
                                });
                            }
                            if let Some(source) = render_markdown(ui, &mut self.markdown, &turn.reply[reply_start..]) {
                                citation = Some((record.id, source));
                            }
                            if !turn.interrupted_reply.is_empty() {
                                disclosure(ui, (record.id, "interrupted"), "中断时的草稿", true, |ui| {
                                    preview_text(ui, &turn.interrupted_reply);
                                });
                            }
                            for (index, artifact) in turn.artifacts.iter().enumerate() {
                                if turn.activities.iter().any(|activity| matches!(
                                    activity.kind, ActivityKind::Tool { preview: Some(ToolPreview::Artifact(found)), .. } if found == index
                                )) { continue; }
                                if patch_previews && patch_preview::supports(artifact) {
                                    if patch_preview::open_button(ui, &artifact.name).clicked() {
                                        preview = Some(PreviewSource::Artifact(record.id, index));
                                    }
                                    continue;
                                }
                                disclosure(ui, (record.id, "artifact", index), &format!("产物 {}", artifact.name), true, |ui| {
                                    preview_artifact(ui, artifact);
                                    if quiet_action(ui, if artifact.video.is_some() { "播放视频" } else { "打开产物" }).clicked() {
                                        preview = Some(PreviewSource::Artifact(record.id, index));
                                    }
                                    if artifact.video.is_some() && quiet_action(ui, "保存视频").clicked() {
                                        video_export = Some((record.id, index));
                                    }
                                });
                            }
                            let pending = turn.checkpoint.as_ref().and_then(run::Checkpoint::pending_step);
                            let view = self.devices.view();
                            use crate::store::CaptureKind;
                            let capture = view.and_then(|view| view.captures.iter().find(|request| request.turn == record.id));
                            if let Some(request) = capture {
                                ui.horizontal(|ui| {
                                    let action = match request.kind { CaptureKind::Photo => "拍照", CaptureKind::Recording => "录音" };
                                    ui.label(format!("等待 {} {action}", request.device_name));
                                    if ui.add_enabled(shared_can_control, egui::Button::new(format!("取消{action}请求"))).clicked() {
                                        shared_action = Some((record.id, crate::edge::DesktopAction::CancelCapture(request.id.clone(), request.kind)));
                                    }
                                });
                            } else { match &turn.status {
                                RunStatus::Queued => {
                                    ui.horizontal(|ui| {
                                        let label = view.and_then(|view| view.queue_wait.iter().find(|(turn, _)| *turn == record.id))
                                            .map_or_else(|| "排队中".into(), |(_, wait)| wait.label());
                                        ui.label(RichText::new(label).color(theme::muted()));
                                        if shared_can_control && quiet_action(ui, "取消排队").clicked() {
                                            shared_action = Some((record.id, crate::edge::DesktopAction::Cancel));
                                        }
                                    });
                                }
                                RunStatus::Running if active_run == Some(record.id) => {
                                    ui.horizontal(|ui| {
                                        ui.spinner();
                                        ui.label(RichText::new(pending.as_ref().map_or_else(
                                            || "进行中".into(), |step| format!("正在处理{step}")
                                        )).color(theme::muted()));
                                        if let Some((_, executor)) = self.devices.view().and_then(|view| view.executor.as_ref()) {
                                            ui.label(RichText::new(executor).color(theme::muted()));
                                        }
                                    });
                                }
                                RunStatus::Running => {
                                    ui.label(RichText::new(pending.as_ref().map_or_else(
                                        || "上次运行未完成".into(), |step| format!("上次运行中断于{step}")
                                    )).color(theme::muted()));
                                }
                                RunStatus::Stopped => {
                                    ui.label(RichText::new("已停止").color(theme::muted()));
                                }
                                RunStatus::WaitingInput => {
                                    if let Some(question) = turn.question() {
                                        ui.label(heading(&question.text, CONTROL_SIZE));
                                        if let Some(numbers) = &question.review_artifacts {
                                            for index in numbers.iter().filter_map(|number| number.checked_sub(1)) {
                                                if let Some(artifact) = turn.artifacts.get(index)
                                                    && quiet_action(ui, &format!("预览 {}", artifact.name)).clicked()
                                                {
                                                    preview = Some(PreviewSource::Artifact(record.id, index));
                                                }
                                            }
                                        }
                                        let writable = (self.execution_lock.is_some() && self.pending_save.is_none()) || shared_can_control;
                                        let ready = shared_can_start || (self.execution_lock.is_some() && writable && self.gateway.is_some() && self.job.is_none());
                                        let id = egui::Id::new(("answer", record.id, question.id));
                                        let (value, cancel) = question_actions(ui, id, question, ready, writable);
                                        if let Some(value) = value {
                                            answer = Some((index, run::UserAnswer { id: question.id, answer: value }));
                                        }
                                        if cancel {
                                            cancel_question = Some(index);
                                        }
                                    }
                                }
                                RunStatus::Failed(err) => {
                                    Frame::new().fill(theme::error_surface())
                                        .inner_margin(egui::Margin::symmetric(12, 8)).corner_radius(8)
                                        .show(ui, |ui| { ui.label(RichText::new(err).color(theme::red())); });
                                    if self.failed_skill(turn).is_some() && ui.add_enabled(
                                        !self.draft.has_content() && self.attachment_import.is_none(),
                                        egui::Button::new("复盘这次失败"),
                                    ).on_disabled_hover_text("请先处理当前草稿或文档读取").clicked() {
                                        failed_skill = Some(record.id);
                                    }
                                }
                                RunStatus::Complete => {
                                    if let Some(evidence) = turn.form_correction()
                                        && self.form_correction_action(ui, evidence, turn.workflow_id.as_deref())
                                    {
                                        form_correction = Some(index);
                                    }
                                    if let Some(source) = turn.form_template_source()
                                        && let Some(form) = self.inspected_form_action(ui, source)
                                    {
                                        inspected_form = Some((index, form));
                                    }
                                    if self.can_compare_skill_run(turn) && ui.add_enabled(
                                        !self.draft.has_content() && self.attachment_import.is_none(),
                                        egui::Button::new("对照成功经验"),
                                    ).on_hover_text("准备本次与另一项任务的同版本记录，供核对后复盘")
                                        .on_disabled_hover_text("请先处理当前草稿或文档读取").clicked() {
                                        completed_skill = Some(record.id);
                                    }
                                    for index in turn.approved_artifacts().iter().filter_map(|number| number.checked_sub(1)) {
                                        if let Some(artifact) = turn.artifacts.get(index) {
                                            ui.horizontal_wrapped(|ui| {
                                                if quiet_action(ui, &format!("已确认 · {}", artifact.name)).clicked() {
                                                    preview = Some(PreviewSource::Artifact(record.id, index));
                                                }
                                                if self.eval_comparison_enabled && self.execution_lock.is_some()
                                                    && !self.skill_has_previous.is_empty()
                                                    && skill_review::retrospective_artifact(turn, index).is_some()
                                                    && quiet_action(ui, "用复盘改进技能").clicked()
                                                {
                                                    skill_suggestion = Some((record.id, index));
                                                }
                                            });
                                        }
                                    }
                                }
                            } }
                            if capture.is_none() && self.job.is_none() && active_run != Some(record.id) &&
                                !matches!(turn.status, RunStatus::Queued | RunStatus::Complete | RunStatus::WaitingInput) {
                                if let Some(step) = &pending
                                    && !matches!(turn.status, RunStatus::Running) {
                                    ui.label(RichText::new(format!("未提交步骤 · {step}")).color(theme::muted()));
                                }
                                let writable = self.gateway.is_some() && ((self.execution_lock.is_some() && self.pending_save.is_none()) || shared_can_start);
                                ui.horizontal(|ui| {
                                    if let Some(checkpoint) = &turn.checkpoint {
                                        let remaining = checkpoint.resume_budget();
                                        if ui.add_enabled(writable && remaining.is_ok(), egui::Button::new("继续运行"))
                                            .on_hover_text("从最后保存的步骤继续，沿用原预算")
                                            .on_disabled_hover_text(remaining.err().map(|err| err.to_string()).unwrap_or_else(|| "当前无法启动任务".into()))
                                            .clicked() {
                                            resume = Some(index);
                                        }
                                    }
                                    if index + 1 == self.turns.len() {
                                        retry = ui.add_enabled(writable,
                                            egui::Button::new(RichText::new("重新运行").color(theme::accent()))
                                                .fill(theme::paper()).stroke(Stroke::new(1.0, theme::line())).corner_radius(7))
                                            .on_hover_text("使用原提问、模型和附件，保留这次运行记录")
                                            .clicked();
                                    }
                                });
                            }
                            if capture.is_none() && shared_can_control
                                && (active_run == Some(record.id) || shared_can_start)
                                && !matches!(turn.status, RunStatus::Queued | RunStatus::Complete | RunStatus::WaitingInput)
                                && turn.checkpoint.as_ref().is_some_and(|checkpoint| checkpoint.resume_budget().is_ok())
                                && let Some(view) = view
                                && (!view.workers.is_empty()
                                    || view.executor.as_ref().is_some_and(|(id, _)| id != "home"))
                            {
                                let current = view.executor.as_ref().map(|(id, _)| id.as_str());
                                ui.menu_button("交给设备", |ui| {
                                    for (id, name) in std::iter::once(("home", "家庭节点"))
                                        .chain(view.workers.iter().map(|(id, name)| (id.as_str(), name.as_str())))
                                        .filter(|(id, _)| Some(*id) != current)
                                    {
                                        if ui.button(name).clicked() {
                                            shared_action = Some((record.id, crate::edge::DesktopAction::Handoff(id.to_owned())));
                                            ui.close();
                                        }
                                    }
                                });
                            }
                            if capture.is_none() && shared_can_control
                                && !matches!(turn.status, RunStatus::Queued | RunStatus::Complete | RunStatus::WaitingInput)
                                && turn.checkpoint.as_ref().is_some_and(|checkpoint| checkpoint.resume_budget().is_ok())
                                && turn.attachments.len() < run::MAX_ATTACHMENTS
                                && let Some(view) = view && !view.devices.is_empty()
                            {
                                let vision = self.gateway.as_ref().is_some_and(|gateway| gateway.can_chat_vision(&turn.model));
                                for (kind, title, available) in [
                                    (CaptureKind::Photo, "请手机拍照", vision),
                                    (CaptureKind::Recording, "请手机录音", view.recording),
                                ] {
                                    if !available { continue; }
                                    ui.menu_button(title, |ui| {
                                        for (id, name) in &view.devices {
                                            if ui.button(name).clicked() {
                                                shared_action = Some((record.id, crate::edge::DesktopAction::RequestCapture(id.clone(), kind)));
                                                ui.close();
                                            }
                                        }
                                    });
                                }
                            }
                            if !matches!(turn.status, RunStatus::Running if active_run == Some(record.id)) {
                                ui.add_space(3.0);
                                ui.horizontal(|ui| {
                                    if !turn.reply.is_empty()
                                        && icon_button(ui, Icon::Copy, "复制回复", true, None).clicked() {
                                        ui.ctx().copy_text(turn.reply.clone());
                                    }
                                    if self.can_remember(turn)
                                        && icon_button(ui, Icon::Bookmark, "保存为工作流记忆",
                                            self.execution_lock.is_some(), None).clicked()
                                    {
                                        remember = Some(record.id);
                                    }
                                    if self.knowledge_plugin.as_ref().is_some_and(|plugin|
                                        crate::store::knowledge::can_promote(turn, plugin.options.archive_answers))
                                        && icon_button(ui, Icon::File(""), "保存为知识页",
                                            self.execution_lock.is_some(), None).clicked()
                                    {
                                        save_knowledge = Some(record.id);
                                    }
                                    if speech::AVAILABLE && !turn.reply.is_empty() {
                                        let playing = self.speaking_turn == Some(record.id);
                                        let label = if playing { "停止朗读" } else { "朗读" };
                                        let icon = if playing { Icon::Stop } else { Icon::Speaker };
                                        if icon_button(ui, icon, label, self.speech.is_none() || playing, playing.then_some(theme::tint())).clicked() {
                                            if playing { self.stop_speech(); }
                                            else { read = Some((record.id, turn.reply.clone())); }
                                        }
                                    }
                                    let draft_empty = self.draft.text.trim().is_empty() && self.draft.attachments.is_empty()
                                        && self.attachment_import.is_none();
                                    let edit = self.can_edit_history_prompt(&turn.status);
                                    let (regenerate, adopt, selected_reply) = self.reply_version_controls(record);
                                    if edit || regenerate || adopt {
                                        let button = icon_button(ui, Icon::Reuse, "提问操作", true, None);
                                        egui::Popup::menu(&button).show(|ui| {
                                            if ui.add_enabled(draft_empty, egui::Button::new("复用提问"))
                                                .on_disabled_hover_text("请先发送或清空当前草稿").clicked()
                                            {
                                                reuse = Some(index);
                                                ui.close();
                                            }
                                            if edit && ui.button("编辑为新任务").clicked() {
                                                edit_history = Some(index);
                                                ui.close();
                                            }
                                            for (show, label, action) in [
                                                (regenerate, "重新回答", conversation_nav::ReplyAction::Regenerate),
                                                (adopt, "用此答复继续", conversation_nav::ReplyAction::Select),
                                            ] {
                                                if show && ui.button(label).clicked() {
                                                    reply_action = Some((index, action));
                                                    ui.close();
                                                }
                                            }
                                        });
                                    } else if icon_button(ui, Icon::Reuse, "复用提问", draft_empty, None)
                                        .on_disabled_hover_text("请先发送或清空当前草稿").clicked()
                                    {
                                        reuse = Some(index);
                                    }
                                    if selected_reply {
                                        ui.label(RichText::new("用于续问").size(DETAIL_SIZE).color(theme::muted()));
                                    }
                                });
                            }
                            ui.add_space(7.0);
                            let rect = ui.min_rect();
                            parent.advance_cursor_after_rect(rect);
                            // ponytail: cache static heights. Live replies and expandable tool
                            // output need fresh layout until their height can be tracked separately.
                            if matches!(turn.status, RunStatus::Complete)
                                && turn.attachments.is_empty()
                                && turn.artifacts.is_empty()
                                && turn.interrupted_reply.is_empty()
                                && !turn.reply.contains("![")
                                && !turn.activities.iter().any(|activity| matches!(activity.kind, ActivityKind::Tool { .. }))
                            {
                                self.turn_heights.insert(record.id, rect.height());
                            }
                        }
                        if scroll_to_last {
                            ui.scroll_to_cursor_animation(Some(Align::BOTTOM), egui::style::ScrollAnimation::none());
                        }
                    });
                });
            });
        if let Some((id, text)) = read {
            self.start_reply_speech(text, id);
            ui.ctx().request_repaint();
        }
        if let Some((index, answer)) = answer {
            self.relaunch_record(ui.ctx(), index, true, Some(answer));
        } else if let Some(index) = cancel_question {
            self.cancel_waiting(ui.ctx(), index);
        } else if let Some(index) = resume {
            self.relaunch_record(ui.ctx(), index, true, None);
        } else if retry {
            self.retry_last(ui.ctx());
        }
        if let Some((turn, action)) = shared_action {
            self.control_shared(ui.ctx(), turn, action);
        }
        if let Some((record, source)) = citation {
            self.open_citation(ui.ctx(), record, source);
        } else if let Some(source) = preview {
            self.open_preview(ui.ctx(), source);
        }
        if let Some(index) = reuse {
            self.reuse_prompt(index);
        }
        if let Some(index) = edit_history {
            self.edit_history_prompt(ui.ctx(), index);
        }
        if let Some((index, action)) = reply_action {
            self.change_reply_version(ui.ctx(), index, action);
        }
        if let Some((index, form)) = inspected_form
            && let Err(error) = self.start_inspected_form(index, form)
        {
            self.fail("无法从字段新建模板", error);
        }
        if let Some(index) = form_correction && let Err(error) = self.start_form_correction(index) {
            self.fail("无法修正表单字段", error);
        }
        if let Some(record) = remember {
            self.start_memory_editor(record);
        }
        if let Some(record) = save_knowledge {
            self.save_knowledge(record);
        }
        if let Some((turn, artifact)) = skill_suggestion {
            self.start_skill_suggestion(turn, artifact);
        }
        if let Some(turn) = failed_skill
            && let Err(error) = self.prepare_skill_failure_review(turn)
        {
            self.fail("无法准备技能复盘", error);
        }
        if let Some(turn) = completed_skill
            && let Err(error) = self.prepare_skill_success_review(turn)
        {
            self.fail("无法准备成功经验对照", error);
        }
        video_export
    }

    fn save_video(&mut self, window: &eframe::Frame, turn: i64, index: usize) {
        let result = (|| -> Result<_> {
            let record = self.history.turn(turn)?;
            let artifact = record.turn.artifacts.get(index).context("找不到视频产物")?;
            let video = artifact.video.as_ref().context("找不到视频产物")?;
            let bytes = self.history.artifact_blob(turn, index, 0..video.length)?;
            let filter = if video.mime == local_video::MKV_MIME {
                ("MKV", "mkv")
            } else {
                ("MP4", "mp4")
            };
            Ok((artifact.name.clone(), filter, bytes))
        })();
        match result {
            Ok((name, filter, bytes)) => {
                self.save_preview_file(window, &name, "保存视频", Some(filter), &bytes)
            }
            Err(error) => self.fail("无法保存视频", error),
        }
    }

    fn reuse_prompt(&mut self, index: usize) {
        if !self.draft.text.trim().is_empty()
            || !self.draft.attachments.is_empty()
            || self.attachment_import.is_some()
        {
            return;
        }
        let record = &self.turns[index];
        let workflow_id = record.turn.workflow_id.as_ref();
        let prefill = workflow_id.filter(|id| {
            self.workflows.iter().any(|workflow| {
                &workflow.id == *id && workflow.kind == plugins::WorkflowKind::WebFormPrefill
            })
        });
        if prefill.is_none()
            && (workflow_id.is_some_and(|id| id == "web-form-prefill")
                || record
                    .turn
                    .artifacts
                    .iter()
                    .any(Artifact::is_web_form_prefill))
        {
            self.fail("无法复用提问", "请先安装原来的网页表单预填工作流");
            return;
        }
        match self.history.attachments(record) {
            Ok(attachments) => {
                if let Some(id) = prefill {
                    self.draft.workflow = Some(id.clone());
                    self.draft.generic = false;
                    self.draft.goal = false;
                    self.draft.consultation = None;
                }
                self.draft.text.clone_from(&record.turn.prompt);
                self.prepare_attachments(
                    ImportTarget::Draft(self.selected),
                    attachments,
                    Vec::new(),
                );
            }
            Err(err) => self.fail("无法复用提问", err),
        }
    }

    fn composer(&mut self, ui: &mut Ui, window: &eframe::Frame) {
        let mut preview = None;
        let dictating = self
            .speech
            .as_ref()
            .is_some_and(|speech| speech.mode != SpeechMode::Playback);
        #[cfg(target_os = "macos")]
        let wake = self.wake_listening();
        let dropping = ui.input(|input| !input.raw.hovered_files.is_empty());
        let edit_id = ui.make_persistent_id("composer-edit");
        let focus = ui.memory(|memory| memory.has_focus(edit_id));
        let new_task = self.turns.is_empty();
        let original_format = self
            .native_file_instruction()
            .and_then(|kind| kind.original_format());
        let attachment_limit = if original_format.is_some() {
            1
        } else {
            run::MAX_ATTACHMENTS
        };
        let can_attach =
            self.draft.attachments.len() < attachment_limit && self.attachment_import.is_none();
        let local_video = self.local_video_workflow().is_some();
        let form_prefill = self
            .selected_workflow()
            .is_some_and(|workflow| workflow.kind == plugins::WorkflowKind::WebFormPrefill);
        let site = self
            .selected_workflow()
            .is_some_and(|workflow| workflow.kind == plugins::WorkflowKind::LibrarySite);
        Frame::new()
            .fill(theme::paper())
            .stroke(Stroke::new(
                if dropping || focus { 1.5 } else { 1.0 },
                if dropping || focus {
                    theme::accent()
                } else {
                    theme::input_line()
                },
            ))
            .shadow(theme::composer_shadow())
            .corner_radius(20)
            .inner_margin(egui::Margin::symmetric(16, 13))
            .show(ui, |ui| {
                let edit = egui::ScrollArea::vertical()
                    .id_salt("draft-text")
                    .min_scrolled_height(if new_task { 112.0 } else { 64.0 })
                    .max_height(if new_task { 132.0 } else { 106.0 })
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut self.draft.text)
                                .id(edit_id)
                                .desired_rows(if new_task { 5 } else { 2 })
                                .desired_width(f32::INFINITY)
                                .frame(false)
                                .font(egui::FontId::proportional(BODY_SIZE))
                                .hint_text(
                                    RichText::new(if new_task {
                                        "想让 Mocon 帮你做什么？"
                                    } else {
                                        "输入跟进问题…"
                                    })
                                    .color(theme::muted()),
                                ),
                        )
                    })
                    .inner;
                if self.focus_composer {
                    edit.request_focus();
                    self.focus_composer = false;
                }
                #[cfg(target_os = "macos")]
                if wake && edit.changed() {
                    self.stop_speech();
                }
                let enter = edit.has_focus()
                    && ui.input(|input| {
                        input.modifiers.command && input.key_pressed(egui::Key::Enter)
                    });
                if !self.draft.attachments.is_empty() {
                    let mut remove = None;
                    ui.horizontal_wrapped(|ui| {
                        for (index, attachment) in self.draft.attachments.iter().enumerate() {
                            let source = PreviewSource::Draft(attachment.id);
                            let media = self.thumbnails.media.get(&source).and_then(Option::as_ref);
                            let card = attachment_cards::show(
                                ui,
                                &attachment.name,
                                media,
                                attachment.document.is_some(),
                                attachment.document.is_some() && attachment.text().is_none(),
                                true,
                            );
                            if card.remove {
                                remove = Some(index);
                            } else if card.open.clicked() {
                                preview = Some(source);
                            }
                            if ui.is_rect_visible(card.open.rect)
                                && !self.thumbnails.media.contains_key(&source)
                            {
                                if attachment.document.is_some()
                                    && attachment_cards::use_renderer(&attachment.name)
                                    && self
                                        .filens
                                        .as_ref()
                                        .is_some_and(plugins::Filens::has_thumbnails)
                                {
                                    #[cfg(any(windows, target_os = "macos"))]
                                    self.thumbnails.request(source);
                                } else {
                                    let media = if let Some(bytes) = attachment.image() {
                                        image_texture(ui.ctx(), &attachment.name, bytes, 160)
                                            .ok()
                                            .map(attachment_cards::Media::Texture)
                                    } else {
                                        attachment
                                            .document
                                            .as_ref()
                                            .and_then(|document| {
                                                attachment_cards::office_cover(
                                                    ui.ctx(),
                                                    &attachment.name,
                                                    document,
                                                )
                                            })
                                            .or_else(|| {
                                                attachment
                                                    .text()
                                                    .and_then(attachment_cards::excerpt)
                                            })
                                    };
                                    if media.is_some() {
                                        ui.ctx().request_repaint();
                                    }
                                    self.thumbnails.media.insert(source, media);
                                }
                            }
                        }
                    });
                    if let Some(index) = remove {
                        let attachment = self.draft.attachments.remove(index);
                        self.thumbnails
                            .media
                            .remove(&PreviewSource::Draft(attachment.id));
                    }
                }
                ui.add_space(3.0);
                let narrow_toolbar = ui.available_width() < 420.0;
                ui.horizontal(|ui| {
                    if local_video {
                        let can_pick = self.draft.attachments.is_empty()
                            && self.draft.text.trim().is_empty()
                            && self.attachment_import.is_none()
                            && !self.devices.sharing();
                        ui.add_enabled_ui(can_pick, |ui| {
                            ui.menu_button("选择视频", |ui| {
                                for kind in [
                                    local_video::Kind::Clip,
                                    local_video::Kind::Frame,
                                    local_video::Kind::Subtitles,
                                    local_video::Kind::Transcription,
                                    local_video::Kind::SubtitleAddition,
                                ] {
                                    if matches!(kind, local_video::Kind::Transcription)
                                        && self.transcriber.is_none()
                                    {
                                        continue;
                                    }
                                    if ui.button(kind.label()).clicked() {
                                        ui.close();
                                        self.pick_local_video(window, kind);
                                    }
                                }
                            });
                        });
                    } else if icon_button(ui, Icon::Attach, "添加文件", can_attach, None)
                        .on_hover_text(if let Some(format) = original_format {
                            format!("添加一份 .{} 原件", format.extension())
                        } else if self
                            .filens
                            .as_ref()
                            .and_then(plugins::Filens::preview_root)
                            .is_some()
                        {
                            "附加文本、图片、Word、WPS、ODT、RTF、PDF 或 Excel".into()
                        } else if self.filens.is_some() {
                            "附加文本、图片、Word、WPS、ODT 或 RTF 文档".into()
                        } else {
                            "附加 UTF-8 文本、PNG 或 JPEG 图片".into()
                        })
                        .clicked()
                    {
                        self.attach(window);
                    }
                    if site
                        && ui
                            .add_enabled(
                                self.can_read_site_folder()
                                    && !dictating
                                    && (self.draft.text.trim().is_empty()
                                        || library_site::title(&self.draft.text).is_some()),
                                egui::Button::new("选择资料文件夹").frame_when_inactive(false),
                            )
                            .clicked()
                    {
                        self.pick_site_folder(window, ui.ctx());
                    }
                    if form_prefill {
                        self.show_form_templates(ui, window);
                    } else if !local_video
                        && original_format.is_none()
                        && icon_button(ui, Icon::Image, "粘贴图片", can_attach, None)
                            .on_hover_text("把剪贴板图片附加到本轮")
                            .clicked()
                    {
                        self.paste_image();
                    }
                    if speech::AVAILABLE {
                        let label = if dictating {
                            "停止听写"
                        } else {
                            "语音输入"
                        };
                        #[cfg(target_os = "macos")]
                        let label = if wake { "停止语音唤醒" } else { label };
                        if icon_button(
                            ui,
                            Icon::Microphone,
                            label,
                            self.speech.is_none() || dictating,
                            dictating.then_some(theme::tint()),
                        )
                        .clicked()
                        {
                            if dictating {
                                self.stop_speech();
                            } else {
                                self.start_speech(
                                    SpeechAction::Dictate(self.dictation.selected.clone()),
                                    None,
                                );
                            }
                            ui.ctx().request_repaint();
                        }
                    }
                    if !self.workflows.is_empty()
                        || self.draft.workflow.is_some()
                        || self.intent_router.is_some()
                    {
                        let fallback = if let Some(id) = self.draft.workflow.as_deref() {
                            let id = id.strip_prefix("retrieval:wiki:").unwrap_or(id);
                            if self
                                .disabled_workflows
                                .iter()
                                .any(|workflow| workflow.id == id)
                            {
                                "工作流已停用"
                            } else {
                                "插件未安装"
                            }
                        } else if self.draft.generic {
                            "通用任务"
                        } else {
                            "自动选择"
                        };
                        let title = self
                            .selected_workflow()
                            .map_or(fallback, |workflow| workflow.title.as_str())
                            .to_owned();
                        let picker = egui::ComboBox::from_id_salt("workflow")
                            .width(86.0)
                            .wrap_mode(egui::TextWrapMode::Truncate)
                            .selected_text(&title)
                            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_label(
                                        self.draft.workflow.is_none() && !self.draft.generic,
                                        "自动选择",
                                    )
                                    .clicked()
                                {
                                    self.draft.workflow = None;
                                    self.draft.generic = false;
                                    ui.close();
                                }
                                if ui
                                    .selectable_label(self.draft.generic, "通用任务")
                                    .clicked()
                                {
                                    self.draft.workflow = None;
                                    self.draft.generic = true;
                                    ui.close();
                                }
                                if self.intent_router.is_some()
                                    && ui
                                        .add_enabled(
                                            self.can_recommend(),
                                            egui::Button::new("推荐工作流"),
                                        )
                                        .on_hover_text(
                                            "先查本机目录，需要判断时使用已配置的推荐服务",
                                        )
                                        .clicked()
                                {
                                    self.recommend_workflow(ui.ctx());
                                    ui.close();
                                }
                                let choose = |ui: &mut Ui, research| {
                                    self.workflows.iter().filter(|workflow| {
                                        workflow.in_research_menu() == research
                                    }).find_map(|workflow| {
                                        let mut hint = format!("{}\n{}", workflow.description, workflow.id);
                                        if !workflow.commands.is_empty() {
                                            hint.push('\n');
                                            hint.push_str(&workflow.commands.join("、"));
                                        }
                                        ui.selectable_label(
                                            self.draft.workflow.as_deref() == Some(workflow.id.as_str()),
                                            &workflow.title,
                                        )
                                        .on_hover_text(hint)
                                        .clicked()
                                        .then(|| workflow.id.clone())
                                    })
                                };
                                let research = if self.workflows.iter().any(Workflow::in_research_menu) {
                                    egui::CollapsingHeader::new("研究")
                                        .show(ui, |ui| choose(ui, true))
                                        .body_returned
                                        .flatten()
                                } else {
                                    None
                                };
                                if let Some(id) = research.or_else(|| choose(ui, false)) {
                                    self.draft.workflow = Some(id);
                                    self.draft.generic = false;
                                    ui.close();
                                }
                            });
                        picker.response.widget_info(|| {
                            let mut info = egui::WidgetInfo::labeled(
                                egui::WidgetType::ComboBox,
                                picker.response.enabled(),
                                "工作流",
                            );
                            info.current_text_value = Some(title.clone());
                            info
                        });
                    }
                    if !narrow_toolbar {
                        self.composer_actions(ui, enter, dictating);
                    }
                });
                if narrow_toolbar {
                    self.composer_actions(ui, enter, dictating);
                }
            });
        if let Some(source) = preview {
            self.open_preview(ui.ctx(), source);
        }
        self.show_intent(ui);
        if let Some(pack) = self
            .selected_workflow()
            .and_then(|workflow| workflow.context_pack.as_ref())
        {
            ui.label(
                RichText::new(format!("项目资料 · {} · {}", pack.title, pack.revision))
                    .color(theme::muted())
                    .size(DETAIL_SIZE),
            )
            .on_hover_text("所选模型可在本轮按需读取这份项目资料");
        }
        if dictating {
            use std::borrow::Cow;
            let label = Cow::Borrowed("正在听写，停顿后填入输入框");
            #[cfg(target_os = "macos")]
            let label = match self
                .speech
                .as_ref()
                .filter(|_| wake)
                .map(speech::Session::wake_stage)
            {
                Some(speech::WakeStage::Starting) => Cow::Borrowed("正在准备语音唤醒"),
                Some(speech::WakeStage::Waiting) => {
                    self.voice_wake.as_ref().map_or(label, |wake| {
                        Cow::Owned(format!("等待唤醒词「{}」", wake.trigger))
                    })
                }
                Some(speech::WakeStage::Listening) => Cow::Borrowed("已唤醒，请说一句指令"),
                Some(speech::WakeStage::Stopping) => Cow::Borrowed("正在停止语音唤醒"),
                None => label,
            };
            ui.label(RichText::new(label).color(theme::accent()).size(DETAIL_SIZE));
        }
        if dropping {
            ui.label(
                RichText::new("松开以附加文件")
                    .color(theme::accent())
                    .size(DETAIL_SIZE),
            );
        }
        if let Some(import) = &self.attachment_import {
            ui.horizontal(|ui| {
                ui.spinner();
                if let AttachmentImportState::LocalVideo { kind, cancel, .. } = &import.state {
                    let stopping = cancel.load(Ordering::Relaxed);
                    ui.label(if stopping {
                        "正在停止视频处理".into()
                    } else {
                        format!("正在{}", kind.label())
                    });
                    if ui
                        .add_enabled(!stopping, egui::Button::new("停止视频处理"))
                        .clicked()
                    {
                        cancel.store(true, Ordering::Relaxed);
                    }
                } else if let AttachmentImportState::NativeFile { label, .. } = &import.state {
                    ui.label(format!("正在{label}"));
                } else if matches!(&import.state, AttachmentImportState::FolderSite { .. }) {
                    ui.label("正在读取资料文件夹");
                } else if let AttachmentImportState::Files {
                    cancel: Some(cancel),
                    ..
                } = &import.state
                {
                    let stopping = cancel.load(Ordering::Relaxed);
                    ui.label(
                        RichText::new(if stopping {
                            "正在停止转录"
                        } else {
                            "正在处理音视频"
                        })
                        .size(DETAIL_SIZE)
                        .color(theme::muted()),
                    );
                    if ui
                        .add_enabled(!stopping, egui::Button::new("停止转录"))
                        .clicked()
                    {
                        cancel.store(true, Ordering::Relaxed);
                    }
                } else {
                    ui.label(RichText::new("正在读取附件").size(DETAIL_SIZE).color(theme::muted()));
                }
            });
        }
        match self.resolve_workflow() {
            Ok(Some(workflow)) => {
                if site && library_site::is_folder_request(&self.draft.text) {
                    if !self.draft.attachments.is_empty() || self.devices.sharing() {
                        ui.label("请在本机工作台单独提交文件夹请求");
                    }
                } else if workflow.kind != plugins::WorkflowKind::LocalVideo
                    && let Some(issue) = workflow.kind.attachment_issue(&self.draft.attachments)
                {
                    ui.label(RichText::new(issue).color(theme::muted()).size(DETAIL_SIZE));
                }
            }
            Ok(None) => {}
            Err(issue) => {
                ui.label(
                    RichText::new(issue.to_string())
                        .color(theme::muted())
                        .size(DETAIL_SIZE),
                );
            }
        }
        if self.library_instruction().is_some() {
            if !self.library_enabled() {
                ui.label("请安装「本地资料检索」以创建知识库。");
            } else if self.draft.attachments.is_empty() {
                ui.label("请附加要纳入知识库的文件。");
            }
        }
        if self.reminder_instruction() && (self.scheduler.is_none() || self.notifications.is_none())
        {
            ui.label("请启用「计划任务」和「任务通知」以设置提醒。");
        }
        if self.requests_local_video() {
            if self.devices.sharing() {
                ui.label("视频处理可在本机工作台或命令行运行。");
            } else if !self.draft.attachments.is_empty() {
                ui.label("请单独提交视频请求，在原文中填写视频绝对路径。");
            } else if self.draft.text.contains("到 结束时间") {
                ui.label("把「结束时间」换成时间点，例如 5 秒或 00:05.000。");
            }
        }
        if self.draft.text.trim().len() > run::MAX_PROMPT {
            ui.label(
                RichText::new("任务输入超过 16 KiB")
                    .color(theme::red())
                    .size(DETAIL_SIZE),
            );
        }
    }

    fn composer_actions(&mut self, ui: &mut Ui, submit_key: bool, dictating: bool) {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let shared = self
                .devices
                .view()
                .and_then(|view| view.active)
                .filter(|(task, _)| Some(*task) == self.selected);
            if let Some((_, turn)) = shared {
                if icon_button(
                    ui,
                    Icon::Stop,
                    "停止任务",
                    self.devices.can_control(),
                    Some(theme::tint()),
                )
                .clicked()
                {
                    self.control_shared(ui.ctx(), turn, crate::edge::DesktopAction::Cancel);
                }
            } else if self.job.is_some() {
                if icon_button(ui, Icon::Stop, "停止任务", true, Some(theme::tint())).clicked() {
                    self.stop();
                }
            } else if self.requests_office_continuation() {
                let ready = self.can_create_native_file() && !dictating;
                if ui.add_enabled(ready, primary("继续修改", 96.0)).clicked()
                    || (ready && submit_key)
                {
                    self.start(ui.ctx());
                }
            } else if self.requests_local_video() {
                let label = local_video::detect(&self.draft.text)
                    .map_or("处理视频", local_video::Kind::label);
                let ready = self.local_video_workflow().is_some()
                    && self.can_start_local_video()
                    && !dictating;
                if ui.add_enabled(ready, primary(label, 104.0)).clicked() || (ready && submit_key) {
                    self.start(ui.ctx());
                }
            } else if let Some(kind) = self.native_file_instruction() {
                let has_input = if matches!(&kind, NativeFile::LibrarySite(_))
                    && library_site::is_folder_request(&self.draft.text)
                {
                    self.can_read_site_folder()
                } else {
                    kind.accepts(&self.draft.attachments)
                };
                let ready = self.can_create_native_file() && has_input && !dictating;
                if ui.add_enabled(ready, primary(kind.label(), 96.0)).clicked()
                    || (ready && submit_key)
                {
                    self.start(ui.ctx());
                }
            } else if self.reminder_instruction() {
                let ready = self.can_create_text_reminder() && !dictating;
                if ui.add_enabled(ready, primary("设置提醒", 92.0)).clicked()
                    || (ready && submit_key)
                {
                    self.start(ui.ctx());
                }
            } else if self.library_instruction().is_some() {
                let ready = self.can_write_library()
                    && self.attachment_import.is_none()
                    && !self.draft.attachments.is_empty()
                    && !dictating;
                if ui
                    .add_enabled(ready, primary("创建知识库", 104.0))
                    .clicked()
                    || (ready && submit_key)
                {
                    self.start(ui.ctx());
                }
            } else if self.gateway.is_some() {
                let resolution = self.resolve_workflow();
                let workflow = resolution.as_ref().ok().copied().flatten();
                let has_input = workflow.is_none_or(|item| {
                    item.kind
                        .attachment_issue(&self.draft.attachments)
                        .is_none()
                }) && (!self.draft.text.trim().is_empty()
                    || workflow.is_some_and(Workflow::compares_quotes));
                let queue = self.devices.can_queue();
                let ready = (self.execution_lock.is_some() || self.devices.can_start() || queue)
                    && resolution.is_ok()
                    && has_input
                    && self.draft.text.trim().len() <= run::MAX_PROMPT
                    && self.pending_save.is_none()
                    && self.attachment_import.is_none()
                    && !dictating;
                let send = if ready {
                    ui.add(primary(if queue { "排队" } else { "运行" }, 70.0))
                } else {
                    ui.scope(|ui| {
                        ui.visuals_mut().disabled_alpha = 1.0;
                        ui.add_enabled(
                            false,
                            egui::Button::new(RichText::new("运行").color(theme::muted()))
                                .fill(theme::surface())
                                .corner_radius(16)
                                .min_size([70.0, 34.0].into()),
                        )
                    })
                    .inner
                }
                .on_hover_text("Ctrl / ⌘ + Enter");
                if send.clicked() || (ready && submit_key) {
                    self.start(ui.ctx());
                }
                self.capture_permission(ui);
                self.route_picker(ui);
                let mut coding_profile =
                    crate::run::HarnessProfile::from_env() == crate::run::HarnessProfile::Coding;
                if ui
                    .checkbox(&mut coding_profile, "Coding 档位")
                    .on_hover_text(
                        "开启 Coding Harness 档位：64 轮 / 160 次工具 / 2 MiB 工具文本 / 长轨迹自动压缩 / 32 处代码补丁",
                    )
                    .changed()
                {
                    crate::run::HarnessProfile::set_runtime_override(Some(if coding_profile {
                        crate::run::HarnessProfile::Coding
                    } else {
                        crate::run::HarnessProfile::Standard
                    }));
                }
                if self
                    .selected_workflow()
                    .is_some_and(Workflow::compares_quotes)
                {
                    ui.checkbox(&mut self.draft.goal, "Goal Mode")
                        .on_hover_text("报价验收失败时自动尝试修复，最多两次");
                }
            }
            if self.gateway.is_none()
                && self.resolve_workflow().is_ok()
                && self.library_instruction().is_none()
                && !self.reminder_instruction()
                && !self.requests_local_video()
                && !self.requests_office_continuation()
                && self.native_file_instruction().is_none()
                && ui.add(primary("配置模型", 96.0)).clicked()
            {
                self.stop_speech();
                self.page = Page::Models;
                ui.ctx().request_repaint();
            }
        });
    }

    fn route_picker(&mut self, ui: &mut Ui) {
        let Some(gateway) = &self.gateway else {
            return;
        };
        let primary = self
            .task_model(gateway, None)
            .filter(|alias| gateway.is_loopback_route(alias))
            .filter(|_| {
                !self.selected_workflow().is_some_and(|workflow| {
                    workflow.generation().is_some() || workflow.compares_quotes()
                })
            });
        let choices: Vec<_> = primary
            .into_iter()
            .flat_map(|primary| {
                gateway
                    .routes()
                    .keys()
                    .filter(move |alias| alias.as_str() != primary && gateway.can_chat_text(alias))
                    .cloned()
            })
            .collect();
        let retrieval = self
            .draft
            .workflow
            .as_deref()
            .is_some_and(|id| id.starts_with("retrieval:"));
        let local = run::default_retrieval_model(gateway, None).is_some();
        if !local && self.draft.consultation.is_none() && !retrieval {
            return;
        }
        let selected = if retrieval {
            let source = self
                .selected_workflow()
                .map_or("资料源不可用", |workflow| workflow.title.as_str());
            if let Some(alias) = &self.draft.consultation {
                format!("{} + {alias}", source.trim_start_matches("仅检索 · "))
            } else {
                source.to_owned()
            }
        } else if let Some(alias) = &self.draft.consultation {
            format!("协作：{alias}")
        } else {
            "资料与模型".into()
        };
        egui::ComboBox::from_id_salt("research-or-consultation")
            .width(110.0)
            .wrap_mode(egui::TextWrapMode::Truncate)
            .selected_text(selected)
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(
                        !retrieval && self.draft.consultation.is_none(),
                        "按任务默认",
                    )
                    .clicked()
                {
                    if retrieval {
                        self.draft.workflow = None;
                    }
                    self.draft.consultation = None;
                    ui.close();
                }
                for workflow in self.retrieval_workflows.iter().filter(|_| local) {
                    let selected = self.draft.workflow.as_deref() == Some(workflow.id.as_str());
                    let detail =
                        if workflow.retrieves_public_web()
                            && !plugins::web_search::available(workflow.web_search.as_ref())
                        {
                            "当前可读取公开网址。按关键词搜索需要配置搜索服务。"
                        } else {
                            &workflow.description
                        };
                    if ui
                        .selectable_label(selected, &workflow.title)
                        .on_hover_text(detail)
                        .clicked()
                    {
                        self.draft.workflow = Some(workflow.id.clone());
                        self.draft.generic = false;
                        self.draft.capture = None;
                        self.draft.consultation = None;
                        ui.close();
                    }
                }
                for alias in choices {
                    let selected = self.draft.consultation.as_deref() == Some(alias.as_str());
                    let label = if retrieval {
                        format!("检索后使用 · {alias}")
                    } else {
                        format!("使用协作模型 · {alias}")
                    };
                    let detail = if retrieval {
                        "向所选模型发送本次问题和已核对的原文摘录。附件和历史会话留在本机编排环节。"
                    } else {
                        "向所选模型发送一个子问题和必要片段，收到建议后再作答。"
                    };
                    if ui
                        .selectable_label(selected, label)
                        .on_hover_text(detail)
                        .clicked()
                    {
                        self.draft.consultation = (!selected).then_some(alias);
                        ui.close();
                    }
                }
            });
    }

    fn model_picker(&mut self, ui: &mut Ui) {
        let Some(gateway) = &self.gateway else {
            return;
        };
        let workflow = self.selected_workflow();
        let generation = workflow.and_then(Workflow::generation);
        let retrieval = workflow.is_some_and(Workflow::retrieval_only);
        let selected = self
            .task_model(gateway, generation)
            .unwrap_or("请选择模型")
            .to_owned();
        let picker = egui::ComboBox::from_id_salt("model")
            .width(98.0)
            .wrap_mode(egui::TextWrapMode::Truncate)
            .selected_text(&selected)
            .show_ui(ui, |ui| {
                for model in gateway.routes().keys().filter(|model| {
                    run::task_route_matches(
                        gateway,
                        model,
                        generation,
                        !self.draft.attachments.is_empty(),
                    ) && (!retrieval
                        || (self.draft.consultation.as_deref() != Some(model.as_str())
                            && gateway.is_loopback_route(model)
                            && gateway.can_chat(model, false)))
                }) {
                    if ui.selectable_label(model == &selected, model).clicked() {
                        match generation {
                            Some(Generation::Image) => self.image_model = Some(model.clone()),
                            Some(Generation::Video) => self.video_model = Some(model.clone()),
                            None => self.model.clone_from(model),
                        }
                        ui.close();
                    }
                }
            });
        picker.response.widget_info(|| {
            let mut info = egui::WidgetInfo::labeled(
                egui::WidgetType::ComboBox,
                picker.response.enabled(),
                "模型",
            );
            info.current_text_value = Some(selected.clone());
            info
        });
    }

    fn attach(&mut self, window: &eframe::Frame) {
        let dialog = rfd::FileDialog::new()
            .set_parent(window)
            .set_title("选择本轮可读的文件");
        let paths = if let Some(format) = self
            .native_file_instruction()
            .and_then(|kind| kind.original_format())
        {
            dialog
                .add_filter(
                    format.extension().to_ascii_uppercase(),
                    &[format.extension()],
                )
                .pick_file()
                .map(|path| vec![path])
        } else {
            dialog.pick_files()
        };
        if let Some(paths) = paths {
            self.attach_paths(paths);
        }
    }

    fn attach_paths(&mut self, paths: Vec<PathBuf>) {
        self.import_attachments(paths, ImportTarget::Draft(self.selected));
    }

    fn pick_site_folder(&mut self, window: &eframe::Frame, ctx: &egui::Context) {
        let Some(folder) = rfd::FileDialog::new()
            .set_parent(window)
            .set_title("选择要生成知识库网页的资料文件夹")
            .pick_folder()
        else {
            return;
        };
        let folder_title: String = folder
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .chars()
            .filter(|ch| !ch.is_control())
            .take(96)
            .collect();
        let title = library_site::title(&self.draft.text)
            .filter(|title| !title.is_empty())
            .unwrap_or_else(|| match folder_title.trim() {
                "" => "资料",
                name => name,
            });
        match library_site::folder_prompt(&folder, title) {
            Ok(prompt) => {
                self.draft.text = prompt;
                self.start(ctx);
            }
            Err(error) => self.fail("无法创建知识库网页", error),
        }
    }

    fn pick_local_video(&mut self, window: &eframe::Frame, kind: local_video::Kind) {
        let Some(path) = rfd::FileDialog::new()
            .set_parent(window)
            .set_title(kind.label())
            .add_filter("视频", &["mp4", "mov", "mkv", "webm"])
            .pick_file()
        else {
            return;
        };
        let captions = if matches!(kind, local_video::Kind::SubtitleAddition) {
            let Some(captions) = rfd::FileDialog::new()
                .set_parent(window)
                .set_title("选择 SRT 字幕")
                .add_filter("SRT 字幕", &["srt"])
                .pick_file()
            else {
                return;
            };
            Some(captions)
        } else {
            None
        };
        match kind.draft(&path, captions.as_deref()) {
            Ok(prompt) => {
                self.draft.text = prompt;
                self.focus_composer = true;
                self.clear_intent();
            }
            Err(error) => self.fail("无法选择视频", error),
        }
    }

    fn import_attachments(&mut self, paths: Vec<PathBuf>, target: ImportTarget) {
        if paths.is_empty() {
            return;
        }
        if self.attachment_import.is_some() {
            self.notice = Some(("请等当前文档读取完成后再添加文件".into(), true));
            return;
        }
        if matches!(target, ImportTarget::Draft(_)) && self.local_video_workflow().is_some() {
            self.notice = Some(("请用「选择视频」选择处理操作和所需文件。".into(), false));
            return;
        }
        let (slots, byte_limit) = match &target {
            ImportTarget::Draft(_) => (
                run::MAX_ATTACHMENTS.saturating_sub(self.draft.attachments.len()),
                usize::MAX,
            ),
            ImportTarget::Library(_) => (
                crate::store::MAX_LIBRARY_FILES,
                crate::store::MAX_LIBRARY_BYTES,
            ),
        };
        let filens = self.filens.clone();
        let transcriber = self.transcriber.clone();
        let original_format = matches!(target, ImportTarget::Draft(_))
            .then(|| {
                self.native_file_instruction()
                    .and_then(|kind| kind.original_format())
                    .or_else(|| {
                        let [path] = paths.as_slice() else {
                            return None;
                        };
                        (!self.draft.generic
                            && self.draft.workflow.is_none()
                            && self.draft.attachments.is_empty()
                            && filens.is_none()
                            && path
                                .extension()
                                .is_some_and(|ext| ext.eq_ignore_ascii_case("docx"))
                            && self.workflows.iter().any(|workflow| {
                                workflow.kind == plugins::WorkflowKind::WordReplace
                            }))
                        .then_some(run::DocumentFormat::Docx)
                    })
            })
            .flatten();
        if let Some(format) = original_format
            && (paths.len() != 1 || !self.draft.attachments.is_empty())
        {
            self.notice = Some((
                format!("请只添加一份要修改的 .{} 原件", format.extension()),
                true,
            ));
            return;
        }
        let video_audio = matches!(target, ImportTarget::Draft(_))
            && self
                .selected_workflow()
                .is_some_and(|workflow| workflow.video_compositor().is_some());
        let cancel = (transcriber.is_some()
            && paths.iter().any(|path| Transcriber::supports(path)))
        .then(|| Arc::new(AtomicBool::new(false)));
        let running_cancel = cancel.clone();
        self.attachment_import = Some(AttachmentImport {
            target,
            state: AttachmentImportState::Files {
                handle: self.runtime.spawn_blocking(move || {
                    if let Some(format) = original_format {
                        let path = &paths[0];
                        let name = path.file_name().context("附件需要文件名");
                        return match name.and_then(|name| {
                            Attachment::from_document(
                                name.to_string_lossy().into_owned(),
                                plugins::office::read_original(path, format)?,
                                None,
                            )
                        }) {
                            Ok(file) => (vec![file], Vec::new()),
                            Err(error) => (Vec::new(), vec![format!("{error:#}")]),
                        };
                    }
                    import_files(
                        paths,
                        slots,
                        byte_limit,
                        filens.as_ref(),
                        transcriber.as_ref(),
                        video_audio,
                        running_cancel.as_deref(),
                    )
                }),
                cancel,
            },
        });
    }

    fn poll_attachments(&mut self, ctx: &egui::Context) {
        if let Some(AttachmentImport {
            state: AttachmentImportState::NativeFile { handle, .. },
            ..
        }) = &self.attachment_import
        {
            if !handle.is_finished() {
                ctx.request_repaint_after(Duration::from_millis(80));
                return;
            }
            let Some(AttachmentImport {
                target: ImportTarget::Draft(task),
                state:
                    AttachmentImportState::NativeFile {
                        handle,
                        files,
                        label,
                    },
            }) = self.attachment_import.take()
            else {
                unreachable!()
            };
            let result = self
                .runtime
                .block_on(handle)
                .map_err(anyhow::Error::from)
                .and_then(|result| result);
            self.finish_native_file(task, &files, &files, label, result);
            return;
        }
        if let Some(AttachmentImport {
            state: AttachmentImportState::FolderSite { handle },
            ..
        }) = &self.attachment_import
        {
            if !handle.is_finished() {
                ctx.request_repaint_after(Duration::from_millis(80));
                return;
            }
            let Some(AttachmentImport {
                target: ImportTarget::Draft(task),
                state: AttachmentImportState::FolderSite { handle },
            }) = self.attachment_import.take()
            else {
                unreachable!()
            };
            match self
                .runtime
                .block_on(handle)
                .map_err(anyhow::Error::from)
                .and_then(|result| result)
            {
                Ok((turn, files)) => {
                    self.finish_native_file(task, &files, &[], "创建知识库网页", Ok(turn));
                }
                Err(error) => self.fail("无法创建知识库网页", error),
            }
            return;
        }
        if let Some(AttachmentImport {
            state: AttachmentImportState::LocalVideo { handle, .. },
            ..
        }) = &self.attachment_import
        {
            if handle.is_finished() {
                self.finish_local_video(ctx);
            } else {
                ctx.request_repaint_after(Duration::from_millis(80));
            }
            return;
        }
        let Some(AttachmentImport {
            state: AttachmentImportState::Files { handle, .. },
            ..
        }) = &self.attachment_import
        else {
            return;
        };
        if !handle.is_finished() {
            ctx.request_repaint_after(Duration::from_millis(80));
            return;
        }
        let Some(AttachmentImport {
            target,
            state: AttachmentImportState::Files { handle, cancel },
        }) = self.attachment_import.take()
        else {
            unreachable!();
        };
        match self.runtime.block_on(handle) {
            Ok(_)
                if matches!(target, ImportTarget::Library(_))
                    && cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) =>
            {
                self.notice = Some(("已停止导入资料".into(), false));
            }
            Ok((files, errors)) => self.prepare_attachments(target, files, errors),
            Err(err) => self.fail("读取附件失败", err),
        }
    }

    fn finish_local_video(&mut self, ctx: &egui::Context) {
        let Some(AttachmentImport {
            target: ImportTarget::Draft(task),
            state:
                AttachmentImportState::LocalVideo {
                    kind,
                    handle,
                    cancel,
                },
        }) = self.attachment_import.take()
        else {
            return;
        };
        let result = self
            .runtime
            .block_on(handle)
            .map_err(anyhow::Error::from)
            .and_then(|result| result);
        if cancel.load(Ordering::Relaxed) {
            self.notice = Some(("已停止视频处理".into(), false));
            return;
        }
        match result.and_then(|turn| self.history.begin(task, turn, &[])) {
            Ok((saved_task, record)) => {
                if task == self.selected {
                    if self.draft.text == record.turn.prompt {
                        self.draft.text.clear();
                    }
                    if self.selected.is_none() {
                        self.show_archived = false;
                    }
                    self.selected = Some(saved_task);
                    let preview = matches!(
                        kind,
                        local_video::Kind::Frame
                            | local_video::Kind::Subtitles
                            | local_video::Kind::Transcription
                    )
                    .then_some(PreviewSource::Artifact(record.id, 0));
                    self.turns.push(record);
                    self.scroll_to_last = true;
                    if let Some(source) = preview {
                        self.open_preview(ctx, source);
                    }
                }
                self.refresh_tasks();
                self.notice = Some(("结果已保存到任务记录".into(), false));
            }
            Err(err) => self.fail(&format!("无法{}", kind.label()), err),
        }
    }

    fn finish_attachments(
        &mut self,
        target: ImportTarget,
        files: Vec<Attachment>,
        errors: Vec<String>,
    ) {
        let task = match target {
            ImportTarget::Draft(task) => task,
            ImportTarget::Library(title) => {
                self.finish_library_import(title, files, errors);
                return;
            }
        };
        let draft = if task == self.selected {
            self.focus_composer = self.page == Page::Task;
            &mut self.draft
        } else {
            self.drafts.entry(task).or_default()
        };
        draft.attachments.extend(files);
        if !errors.is_empty() {
            self.notice = Some((errors.join("\n"), true));
        }
    }

    fn prepare_attachments(
        &mut self,
        target: ImportTarget,
        files: Vec<Attachment>,
        errors: Vec<String>,
    ) {
        #[cfg(any(windows, target_os = "macos"))]
        if !(matches!(target, ImportTarget::Draft(task) if task == self.selected)
            && matches!(
                self.native_file_instruction(),
                Some(NativeFile::PdfForm(..))
            ))
            && let Some(root) = self.attachment_text_root()
            && files.iter().any(|file| document_needs_text(file).is_some())
        {
            self.attachment_import = Some(AttachmentImport {
                target,
                state: AttachmentImportState::Text {
                    root: root.to_path_buf(),
                    ocr: self.ocr.clone(),
                    files,
                    errors,
                    next: 0,
                    pending: None,
                },
            });
            return;
        }
        self.finish_attachments(target, files, errors);
    }

    #[cfg(any(windows, target_os = "macos"))]
    fn attachment_text_root(&self) -> Option<&Path> {
        self.filens
            .as_ref()?
            .preview_root()
            .filter(|root| root.join("text.html").is_file())
    }

    #[cfg(any(windows, target_os = "macos"))]
    fn poll_attachment_text(&mut self, ctx: &egui::Context, window: &eframe::Frame) -> bool {
        let Some(AttachmentImport {
            target,
            state:
                AttachmentImportState::Text {
                    root,
                    ocr,
                    files,
                    errors,
                    next,
                    pending,
                },
        }) = &mut self.attachment_import
        else {
            return false;
        };
        // The native view handles only one document at a time.
        if let Some((source, ..)) = self.thumbnails.pending.take() {
            self.thumbnails.queue.push_front(source);
        }
        if let Some((id, started)) = *pending {
            let timeout = if ocr.is_some()
                && files[*next]
                    .document
                    .as_ref()
                    .is_some_and(|document| document.format == run::DocumentFormat::Pdf)
            {
                75
            } else {
                15
            };
            let result = if let Some(text) = self
                .previews
                .viewer
                .take_text()
                .filter(|text| text.id == id)
            {
                text.result
            } else if started.elapsed() >= Duration::from_secs(timeout) {
                Err("提取正文超时".into())
            } else {
                ctx.request_repaint_after(Duration::from_millis(80));
                return true;
            };
            let remaining_bytes = if matches!(target, ImportTarget::Library(_)) {
                crate::store::MAX_LIBRARY_BYTES
                    .saturating_sub(files.iter().map(Attachment::storage_bytes).sum::<usize>())
            } else {
                usize::MAX
            };
            let file = &mut files[*next];
            *pending = None;
            *next += 1;
            match result {
                Ok(Some(text)) => {
                    let document = file
                        .document
                        .as_ref()
                        .expect("text job has a document")
                        .clone();
                    match Attachment::from_document(file.name.clone(), document, Some(text)) {
                        Ok(readable)
                            if readable
                                .storage_bytes()
                                .saturating_sub(file.storage_bytes())
                                <= remaining_bytes =>
                        {
                            *file = readable;
                        }
                        Ok(_) => {
                            errors.push("知识库导入的正文和预览超过 80 MiB".into());
                            *next = files.len();
                        }
                        Err(err) => errors.push(format!("{}：{err:#}", file.name)),
                    }
                }
                Ok(None) => {}
                Err(error) => errors.push(format!("{}：{error}，已保留版式预览", file.name)),
            }
        }
        while let Some(file) = files.get(*next) {
            if let Some(document) = document_needs_text(file) {
                let mut file_to_read = filens_preview::PreviewFile::new(root, document.clone());
                if document.format == run::DocumentFormat::Pdf {
                    file_to_read.ocr = ocr.clone();
                }
                if let Some(id) = self.previews.viewer.start_text(window, file_to_read) {
                    *pending = Some((id, Instant::now()));
                    ctx.request_repaint_after(Duration::from_millis(80));
                    return true;
                }
                errors.push(format!("{}：无法启动正文读取，已保留版式预览", file.name));
            }
            *next += 1;
        }
        let Some(AttachmentImport {
            target,
            state: AttachmentImportState::Text { files, errors, .. },
        }) = self.attachment_import.take()
        else {
            unreachable!();
        };
        self.previews.viewer.finish_text();
        self.finish_attachments(target, files, errors);
        ctx.request_repaint();
        false
    }

    fn receive_file_drops(&mut self, ctx: &egui::Context) {
        if self.page == Page::Task && self.picture.is_none() && self.rename.is_none() {
            let paths = ctx
                .input_mut(|input| std::mem::take(&mut input.raw.dropped_files))
                .into_iter()
                .filter_map(|file| file.path)
                .collect();
            self.attach_paths(paths);
        }
    }

    fn paste_image(&mut self) {
        if self.draft.attachments.len() >= run::MAX_ATTACHMENTS || self.attachment_import.is_some()
        {
            return;
        }
        let result = (|| {
            let mut clipboard = arboard::Clipboard::new().context("无法访问系统剪贴板")?;
            let image = clipboard.get_image().context("剪贴板没有可读取的图片")?;
            let number = (1..=run::MAX_ATTACHMENTS)
                .find(|number| {
                    let prefix = format!("剪贴板图片 {number}.");
                    !self
                        .draft
                        .attachments
                        .iter()
                        .any(|file| file.name.starts_with(&prefix))
                })
                .context("附件数量已达上限")?;
            Attachment::from_clipboard(number, image.width, image.height, image.bytes.into_owned())
        })();
        match result {
            Ok(attachment) => {
                self.draft.attachments.push(attachment);
                self.focus_composer = true;
            }
            Err(err) => self.fail("粘贴图片失败", err),
        }
    }

    fn task_details(&mut self, ctx: &egui::Context) {
        let Some(panel) = self.task_panel else { return };
        if self.page != Page::Task || self.selected.is_none() || panel == TaskPanel::Previews {
            return;
        }
        let mut preview = None;
        egui::SidePanel::right("activity")
            .exact_width(264.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(theme::paper())
                    .stroke(Stroke::new(1.0, theme::line()))
                    .inner_margin(15),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let label = if panel == TaskPanel::Activity {
                        "运行记录"
                    } else {
                        "任务产物"
                    };
                    ui.label(heading(label, 16.0));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, Icon::Close, "关闭侧栏", true, None).clicked() {
                            self.task_panel = None;
                        }
                    });
                });
                ui.separator();
                if panel == TaskPanel::Artifacts {
                    egui::ScrollArea::vertical()
                        .id_salt("artifacts")
                        .show(ui, |ui| {
                            let mut any = false;
                            for (source, artifact) in self.turns.iter().rev().flat_map(|record| {
                                record.turn.artifacts.iter().enumerate().map(
                                    move |(index, artifact)| {
                                        (PreviewSource::Artifact(record.id, index), artifact)
                                    },
                                )
                            }) {
                                any = true;
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(&artifact.name).color(theme::accent()),
                                        )
                                        .min_size([ui.available_width(), 34.0].into())
                                        .truncate(),
                                    )
                                    .on_hover_text(&artifact.name)
                                    .clicked()
                                {
                                    preview = Some(source);
                                }
                            }
                            if !any {
                                ui.label(RichText::new("这个任务还没有生成产物。").color(theme::muted()));
                            }
                        });
                    return;
                }
                if self.turns.is_empty() {
                    ui.label(RichText::new("任务运行后显示模型和工具记录。").color(theme::muted()));
                }
                egui::ScrollArea::vertical()
                    .id_salt("activities")
                    .show(ui, |ui| {
                        for (index, record) in self.turns.iter().enumerate().rev() {
                            let title: String = record
                                .turn
                                .prompt
                                .split_whitespace()
                                .collect::<Vec<_>>()
                                .join(" ")
                                .chars()
                                .take(25)
                                .collect();
                            egui::CollapsingHeader::new(disclosure_title(ui, RichText::new(title)))
                                .id_salt(record.id)
                                .default_open(index + 1 == self.turns.len())
                                .show(ui, |ui| {
                                    if let Some(checkpoint) = &record.turn.checkpoint {
                                        ui.label(
                                            RichText::new(format!(
                                                "运行 #{} · {}",
                                                record.id,
                                                checkpoint.summary()
                                            ))
                                            .color(theme::muted())
                                            .size(DETAIL_SIZE),
                                        );
                                    }
                                    if self.run_diagnostics {
                                        ui.push_id(record.id, |ui| run_diagnostics::show(ui, &record.turn.activities));
                                        return;
                                    }
                                    if record.turn.activities.is_empty() {
                                        ui.label(RichText::new("暂无模型或工具记录").color(theme::muted()));
                                    }
                                    for entry in &record.turn.activities {
                                        run_diagnostics::activity(ui, entry, None);
                                    }
                                });
                        }
                    });
            });
        if let Some(source) = preview {
            self.open_preview(ctx, source);
        }
    }

    fn models(&mut self, ui: &mut Ui) {
        if let Some((_, _, verification)) = &mut self.model_verification
            && let ModelVerification::Waiting(handle) = verification
        {
            if handle.is_finished() {
                *verification = ModelVerification::Ready(
                    self.runtime
                        .block_on(handle)
                        .context("模型验证未完成")
                        .and_then(|result| result),
                );
            } else {
                ui.ctx().request_repaint_after(Duration::from_millis(80));
            }
        }
        if let Some((_, probe)) = &mut self.model_probe
            && let ModelProbe::Waiting(handle) = probe
        {
            if handle.is_finished() {
                *probe = ModelProbe::Ready(self.runtime.block_on(handle).ok().flatten());
            } else {
                ui.ctx().request_repaint_after(Duration::from_millis(80));
            }
        }
        settings(ui, |ui| {
            let mut catalog_provider = None;
            let mut edit_route = None;
            let mut verify_target = None;
            let mut cancel_verification = false;
            let mut maintenance_change = None;
            let needs_setup = self.gateway.is_none();
            let (title, help) = if needs_setup {
                ("连接模型", "连接一个模型后，就可以开始任务。")
            } else {
                (
                    "模型路由",
                    "任务使用模型别名。上游连接失败、限流或服务异常时，按配置顺序切换。",
                )
            };
            ui.label(heading(title, 24.0));
            ui.label(RichText::new(help).color(theme::muted()));
            if needs_setup && quiet_action(ui, "浏览模型插件").clicked() {
                self.page = Page::Plugins;
                self.show_market = true;
                self.market_category = 0;
                ui.ctx().request_repaint();
                return;
            }
            ui.add_space(13.0);
            #[cfg(any(windows, target_os = "macos"))]
            {
                self.show_model_setup(ui);
                ui.add_space(13.0);
            }
            if let Some(gateway) = &self.gateway {
                let stats = gateway.stats();
                if self.service_plugins.iter().any(|plugin| {
                    plugin.id == "provider-maintenance"
                        && plugin.manifest == model_gateway::provider_maintenance::MANIFEST
                        && plugin.enabled
                }) {
                    egui::CollapsingHeader::new(heading("供应商维护", 16.0)).show(ui, |ui| {
                        let saving = self.provider_maintenance_save.is_some();
                        let writable = !saving
                            && (self.execution_lock.is_some() || self.devices.local_home().is_some());
                        ui.label(RichText::new("暂停后，新请求会跳过该供应商。").color(theme::muted()));
                        if saving {
                            ui.label(RichText::new("正在保存维护设置…").color(theme::muted()));
                        }
                        for (name, status) in &stats {
                            ui.push_id(name, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(name);
                                    if status.paused {
                                        ui.label(RichText::new("维护暂停").color(theme::muted()));
                                    }
                                    let label = if status.paused { "恢复" } else { "暂停" };
                                    if ui.add_enabled(writable, egui::Button::new(label)
                                        .min_size([0.0, 32.0].into())).clicked()
                                    {
                                        maintenance_change = Some((name.clone(), !status.paused));
                                    }
                                });
                            });
                        }
                    });
                    ui.add_space(7.0);
                }
                for (alias, targets) in gateway.routes() {
                    card(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(heading(alias, 16.0));
                            if alias == gateway.default_route() {
                                ui.label(RichText::new("默认").color(theme::muted()));
                            }
                            if gateway.generation(alias).is_none() && self.execution_lock.is_some()
                                && quiet_action(ui, "编辑路由").clicked()
                            {
                                edit_route = Some(alias.clone());
                            }
                        });
                        for (index, target) in targets.iter().enumerate() {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(format!(
                                    "{}. {} / {}",
                                    index + 1,
                                    target.provider,
                                    target.model
                                ));
                                let entry = &stats[&target.provider];
                                if let Some(location) = entry.location {
                                    let label = match location {
                                        model_gateway::ProviderLocation::Local => "本地推理",
                                        model_gateway::ProviderLocation::Cloud => "云端推理",
                                    };
                                    ui.label(RichText::new(label).color(theme::muted()).size(DETAIL_SIZE));
                                }
                                if entry.paused {
                                    ui.label(RichText::new("维护暂停").color(theme::muted()).size(DETAIL_SIZE));
                                }
                                if let Some(failure) = entry.last_failure {
                                    ui.label(
                                        RichText::new(format!(
                                            "最近一次请求 · {}",
                                            run_diagnostics::failure_label(failure)
                                        ))
                                        .color(theme::red())
                                        .size(DETAIL_SIZE),
                                    );
                                }
                                if self.run_diagnostics {
                                    run_diagnostics::provider_availability(
                                        ui,
                                        entry,
                                        target.generation().is_none(),
                                    );
                                }
                                if entry.attempts > 0 {
                                    let status = entry
                                        .last_status
                                        .map(|status| format!("HTTP {status}"))
                                        .unwrap_or_else(|| "连接失败".into());
                                    ui.label(
                                        RichText::new(format!(
                                            "{status} · {} ms · {}/{} 次收到成功状态",
                                            entry.last_latency_ms, entry.headers_ok, entry.attempts
                                        ))
                                        .color(theme::muted())
                                        .size(DETAIL_SIZE),
                                    );
                                }
                                let checking = self.ollama_selection.is_some()
                                    || matches!(
                                        self.model_probe,
                                        Some((_, ModelProbe::Waiting(_)))
                                    );
                                if ui
                                    .add_enabled(
                                        !checking,
                                        egui::Button::new("查看模型").min_size([0.0, 32.0].into()),
                                    )
                                    .clicked()
                                {
                                    catalog_provider = Some(target.provider.clone());
                                }
                                if self.model_verification_enabled && target.generation().is_none()
                                {
                                    let current = self.model_verification.as_ref().and_then(
                                        |(route, row, state)| {
                                            (route == alias && *row == index).then_some(state)
                                        },
                                    );
                                    if matches!(current, Some(ModelVerification::Waiting(_))) {
                                        cancel_verification =
                                            quiet_action(ui, "取消验证").clicked();
                                    } else if ui
                                        .add_enabled(
                                            !matches!(
                                                self.model_verification,
                                                Some((_, _, ModelVerification::Waiting(_)))
                                            ),
                                            egui::Button::new("验证模型")
                                                .min_size([0.0, 32.0].into()),
                                        )
                                        .on_hover_text("向此上游发送最多三条示例请求，必要时试用另一种 OpenAI 协议")
                                        .clicked()
                                    {
                                        verify_target = Some((alias.clone(), index));
                                    }
                                }
                                if let Some((provider, probe)) = &self.model_probe
                                    && provider == &target.provider
                                {
                                    let status = match probe {
                                        ModelProbe::Waiting(_) => "正在读取模型列表…".into(),
                                        ModelProbe::Ready(Some(
                                            ProviderProbe::Http { status, latency_ms }
                                            | ProviderProbe::Catalog {
                                                status, latency_ms, ..
                                            },
                                        )) => {
                                            format!("模型列表 HTTP {status} · {latency_ms} ms")
                                        }
                                        ModelProbe::Ready(Some(
                                            ProviderProbe::InvalidCatalog { status, .. },
                                        )) => {
                                            format!("模型列表无法读取 · HTTP {status}")
                                        }
                                        ModelProbe::Ready(Some(ProviderProbe::InvalidCursor)) => {
                                            "模型列表页码无效".into()
                                        }
                                        ModelProbe::Ready(Some(
                                            ProviderProbe::CredentialsUnavailable,
                                        )) => "供应商凭据不可用".into(),
                                        ModelProbe::Ready(Some(ProviderProbe::Timeout)) => {
                                            "检测超时".into()
                                        }
                                        ModelProbe::Ready(Some(
                                            ProviderProbe::ConnectionFailed,
                                        )) => "连接失败".into(),
                                        ModelProbe::Ready(None) => "检测未完成".into(),
                                    };
                                    ui.label(RichText::new(status).color(theme::muted()).size(DETAIL_SIZE));
                                }
                            });
                            if let Some((route, row, verification)) = &self.model_verification
                                && route == alias
                                && *row == index
                            {
                                ui.horizontal_wrapped(|ui| match verification {
                                    ModelVerification::Waiting(_) => {
                                        ui.spinner();
                                        ui.label(RichText::new("正在验证模型…").color(theme::muted()));
                                    }
                                    ModelVerification::Ready(Err(error)) => {
                                        ui.label(RichText::new(error.to_string()).color(theme::red()));
                                    }
                                    ModelVerification::Ready(Ok(report)) => {
                                        ui.label(
                                            RichText::new(report.protocol.name())
                                                .color(theme::muted())
                                                .size(DETAIL_SIZE),
                                        );
                                        for (name, stage) in
                                            std::iter::once(("对话", &report.chat))
                                                .chain(report.tools.as_ref().map(|tools| ("工具", tools)))
                                                .chain(report.alternative.as_ref().map(|alternative| {
                                                    (alternative.protocol.name(), &alternative.chat)
                                                }))
                                        {
                                            let (status, color) = stage.error.as_deref()
                                                .map_or(("通过", theme::accent()), |error| (error, theme::red()));
                                            let http = stage.http_status.filter(|code| (200..300).contains(code))
                                                .map_or_else(String::new, |code| format!(" · HTTP {code}"));
                                            ui.label(
                                                RichText::new(format!(
                                                    "{name} · {status}{http} · {} ms",
                                                    stage.elapsed_ms
                                                ))
                                                .color(color)
                                                .size(DETAIL_SIZE),
                                            );
                                        }
                                        if report.tools.is_none() {
                                            let detail = if report.chat.error.is_none() {
                                                "工具未启用"
                                            } else {
                                                "工具未测"
                                            };
                                            ui.label(
                                                RichText::new(detail)
                                                    .color(theme::muted())
                                                    .size(DETAIL_SIZE),
                                            );
                                        }
                                    }
                                });
                                if let ModelVerification::Ready(Ok(report)) = verification {
                                    ui.label(RichText::new(&report.request_url).color(theme::muted()).size(DETAIL_SIZE));
                                    if let Some(alternative) = &report.alternative {
                                        ui.label(RichText::new(&alternative.request_url).color(theme::muted()).size(DETAIL_SIZE));
                                    }
                                    if let Some(suggestion) = &report.suggestion {
                                        let detail = if report.alternative.is_some() {
                                            format!("{} 对话验证通过。可切换协议后验证工具。", suggestion.protocol.name())
                                        } else {
                                            format!("建议 API 根地址 {} · 协议 {}", suggestion.base_url, suggestion.protocol.name())
                                        };
                                        ui.label(RichText::new(detail).size(DETAIL_SIZE));
                                    }
                                }
                            }
                        }
                    });
                    ui.add_space(7.0);
                }
            }
            if let Some((provider, pause)) = maintenance_change {
                self.configure_provider_maintenance(ui.ctx(), provider, pause);
            }
            if let Some(provider) = catalog_provider {
                self.model_catalog_filter.clear();
                self.request_model_catalog(ui.ctx(), provider, None);
            }
            if let Some(alias) = edit_route {
                self.start_model_route_editor(&alias);
            }
            if cancel_verification {
                self.clear_model_verification();
            }
            if let Some((alias, index)) = verify_target {
                self.start_model_verification(ui.ctx(), alias, index);
            }
            self.show_provider_catalog(ui);
            self.show_model_usage(ui);
            let mut editor = |ui: &mut Ui| {
                ui.label(RichText::new("自定义路由可引用模型插件，例如 plugin/ollama，也可以用 protocol 指定直连协议。API 密钥通过 api_key_env 引用环境变量。").color(theme::muted()));
                ui.add_space(4.0);
                ui.add(
                    egui::TextEdit::multiline(&mut self.config)
                        .code_editor()
                        .desired_rows(16)
                        .desired_width(f32::INFINITY),
                );
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(self.execution_lock.is_some(), primary("保存配置", 93.0))
                        .clicked()
                    {
                        self.save_config();
                    }
                    if ui.button("复制配置路径").clicked() {
                        ui.ctx()
                            .copy_text(self.root.join("models.toml").display().to_string());
                    }
                });
            };
            if needs_setup && !cfg!(any(windows, target_os = "macos")) {
                editor(ui);
            } else {
                egui::CollapsingHeader::new(heading("高级配置", 16.0)).show(ui, editor);
            }
        });
    }

    fn start_model_verification(&mut self, ctx: &egui::Context, alias: String, index: usize) {
        let Some(gateway) = self.gateway.clone().filter(|gateway| {
            self.model_verification_enabled && gateway.chat_target_protocol(&alias, index).is_some()
        }) else {
            return;
        };
        self.clear_model_verification();
        let route = alias.clone();
        let job = self.runtime.spawn(async move {
            gateway
                .verify_model(&route, index)
                .await
                .context("找不到待验证的对话模型")
        });
        self.model_verification = Some((alias, index, ModelVerification::Waiting(job)));
        ctx.request_repaint();
    }

    fn clear_model_verification(&mut self) {
        if let Some((_, _, ModelVerification::Waiting(job))) = self.model_verification.take() {
            job.abort();
        }
    }

    fn request_model_catalog(
        &mut self,
        context: &egui::Context,
        provider: String,
        cursor: Option<String>,
    ) {
        let Some(gateway) = self.gateway.clone() else {
            return;
        };
        let input = ProbeRequest {
            provider: provider.clone(),
            include_models: true,
            cursor,
        };
        let handle = self
            .runtime
            .spawn(async move { gateway.inspect_provider(&input).await });
        self.model_probe = Some((provider, ModelProbe::Waiting(handle)));
        context.request_repaint();
    }

    fn show_provider_catalog(&mut self, ui: &mut Ui) {
        let Some((
            provider,
            ModelProbe::Ready(Some(ProviderProbe::Catalog {
                models,
                model_limits,
                next_cursor,
                ..
            })),
        )) = &self.model_probe
        else {
            return;
        };
        let can_use_ollama = provider == "plugin/ollama"
            && self.execution_lock.is_some()
            && self
                .model_plugins
                .iter()
                .any(ModelPlugin::supports_ollama_selection);
        let mut next = None;
        let mut selected = None;
        let mut catalog_route = None;
        card(ui, |ui| {
            ui.strong(format!("上游模型 · {provider}"));
            if let Some((model, _)) = &self.ollama_selection {
                ui.label(format!("正在核对 {model} 的模型能力…"));
            }
            if models.is_empty() {
                ui.label("上游没有返回模型 ID");
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.label("筛选本页");
                    ui.text_edit_singleline(&mut self.model_catalog_filter);
                });
                let filter = self.model_catalog_filter.trim().to_lowercase();
                let visible: Vec<_> = models
                    .iter()
                    .filter(|model| filter.is_empty() || model.to_lowercase().contains(&filter))
                    .collect();
                if visible.is_empty() {
                    ui.label("本页没有匹配的模型");
                }
                let row_height = if model_limits.is_empty() { 28.0 } else { 44.0 };
                egui::ScrollArea::vertical()
                    .id_salt(("provider-models", provider))
                    .max_height(188.0)
                    .show_rows(ui, row_height, visible.len(), |ui, range| {
                        for model in &visible[range] {
                            ui.horizontal(|ui| {
                                ui.set_min_height(row_height);
                                if can_use_ollama
                                    && ui
                                        .add_enabled(
                                            self.ollama_selection.is_none(),
                                            egui::Button::new("使用").min_size([48.0, 28.0].into()),
                                        )
                                        .clicked()
                                {
                                    selected = Some((*model).clone());
                                }
                                if self.execution_lock.is_some()
                                    && ui.add_sized([66.0, 28.0], egui::Button::new("添加路由")).clicked()
                                {
                                    catalog_route = Some((
                                        provider.clone(),
                                        (*model).clone(),
                                        model_limits.get(*model).and_then(|limits| limits.context_window),
                                    ));
                                }
                                if ui
                                    .add_sized([60.0, 28.0], egui::Button::new("复制 ID"))
                                    .on_hover_text(model.as_str())
                                    .clicked()
                                {
                                    ui.ctx().copy_text((*model).clone());
                                    self.notice = Some(("已复制模型 ID".into(), false));
                                }
                                ui.vertical(|ui| {
                                    ui.add(egui::Label::new(model.as_str()).truncate())
                                        .on_hover_text(model.as_str());
                                    if let Some(limits) = model_limits.get(*model) {
                                        let summary = [
                                            ("上下文", limits.context_window),
                                            ("最大输入", limits.max_input_tokens),
                                            ("最大输出", limits.max_output_tokens),
                                        ]
                                        .into_iter()
                                        .filter_map(|(label, count)| {
                                            count.map(|count| format!("{label} {count}"))
                                        })
                                        .collect::<Vec<_>>()
                                        .join(" · ");
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&summary)
                                                    .color(theme::muted())
                                                    .size(DETAIL_SIZE),
                                            )
                                            .truncate(),
                                        )
                                        .on_hover_text(summary);
                                    }
                                });
                            });
                        }
                    });
            }
            if let Some(cursor) = next_cursor
                && ui.button("下一页").clicked()
            {
                next = Some((provider.clone(), cursor.clone()));
            }
        });
        ui.add_space(7.0);
        if let Some(model) = selected {
            self.start_ollama_selection(ui.ctx(), model);
        }
        if let Some((provider, model, window)) = catalog_route {
            self.start_catalog_route_editor(provider, model, window);
        }
        if let Some((provider, cursor)) = next {
            self.request_model_catalog(ui.ctx(), provider, Some(cursor));
        }
    }

    fn start_ollama_selection(&mut self, ctx: &egui::Context, model: String) {
        let Some(gateway) = self.gateway.clone() else {
            return;
        };
        let id = model.clone();
        let handle = self
            .runtime
            .spawn(async move { gateway.inspect_ollama_model(&id).await });
        self.ollama_selection = Some((model, handle));
        ctx.request_repaint();
    }

    fn poll_ollama_selection(&mut self, ctx: &egui::Context) {
        let Some((_, handle)) = &self.ollama_selection else {
            return;
        };
        if !handle.is_finished() {
            ctx.request_repaint_after(Duration::from_millis(80));
            return;
        }
        let (_, handle) = self.ollama_selection.take().unwrap();
        let result = self
            .runtime
            .block_on(handle)
            .context("核对模型时执行中断")
            .and_then(|result| result)
            .and_then(|selection| self.use_ollama_selection(&selection));
        match result {
            Ok(()) => self.notice = Some(("已选用本机 Ollama 模型".into(), false)),
            Err(error) => self.fail("无法使用该 Ollama 模型", error),
        }
    }

    fn use_ollama_selection(&mut self, selection: &OllamaSelection) -> Result<()> {
        anyhow::ensure!(self.execution_lock.is_some(), "当前实例以只读方式打开");
        let directory = self.root.join("plugins/ollama");
        anyhow::ensure!(
            directory.symlink_metadata()?.is_dir(),
            "Ollama 插件目录须为普通目录"
        );
        let mut plugin = ModelPlugin::load(&directory)?.context("Ollama 插件已移除")?;
        plugin.set_ollama_selection(selection)?;
        let mut models = self.model_plugins.clone();
        let installed = models
            .iter_mut()
            .find(|model| model.id() == "ollama")
            .context("请重新加载 Ollama 插件")?;
        *installed = plugin;
        let (_, gateway) = plugins::read_models(&self.root, &models);
        let gateway = gateway?.context("无法加载模型路由")?;
        anyhow::ensure!(
            gateway
                .routes()
                .get(OLLAMA_SELECTED_ROUTE)
                .is_some_and(|targets| {
                    matches!(targets.as_slice(), [target] if target.provider == "plugin/ollama"
                    && target.model == selection.model && target.tools == Some(true)
                    && target.vision == Some(selection.vision) && target.generation().is_none())
                }),
            "ollama/local 已有自定义路由，请先调整该路由"
        );
        let path = directory.join(OllamaSelection::FILE);
        match path.symlink_metadata() {
            Ok(metadata) => anyhow::ensure!(metadata.is_file(), "Ollama 模型选择须保存为普通文件"),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        atomic_write(&path, &serde_json::to_vec(selection)?)?;
        self.model_plugins = models;
        self.model = OLLAMA_SELECTED_ROUTE.into();
        self.set_gateway(Some(gateway));
        Ok(())
    }

    fn show_model_usage(&mut self, ui: &mut Ui) {
        let Some(gateway) = self
            .gateway
            .as_ref()
            .filter(|gateway| gateway.usage_enabled())
            .cloned()
        else {
            return;
        };
        if matches!(&self.model_usage, Some(ModelUsageView::Loading(task)) if task.is_finished())
            && let Some(ModelUsageView::Loading(task)) = self.model_usage.take()
        {
            match self
                .runtime
                .block_on(task)
                .map_err(anyhow::Error::from)
                .and_then(|result| result)
            {
                Ok(Some(report)) => {
                    self.model_usage = Some(ModelUsageView::Ready {
                        report,
                        detail_day: None,
                    });
                }
                Ok(None) => {}
                Err(error) => self.model_usage = Some(ModelUsageView::Failed(error.to_string())),
            }
        }
        let loading = matches!(self.model_usage, Some(ModelUsageView::Loading(_)));
        let query = &mut self.model_usage_query;
        let previous = (query.period, query.daily, query.spikes);
        let label = |period| match period {
            UsagePeriod::All => "全部",
            UsagePeriod::Today => "今天（UTC）",
            UsagePeriod::Week => "近 7 天（UTC）",
            UsagePeriod::Month => "近 30 天（UTC）",
            UsagePeriod::Custom => "自选日期（UTC）",
        };
        let (refresh, dates_edited) = ui
            .add_enabled_ui(!loading, |ui| {
                ui.horizontal_wrapped(|ui| {
                    egui::ComboBox::from_label("统计范围")
                        .selected_text(label(query.period))
                        .show_ui(ui, |ui| {
                            for period in [
                                UsagePeriod::All,
                                UsagePeriod::Today,
                                UsagePeriod::Week,
                                UsagePeriod::Month,
                                UsagePeriod::Custom,
                            ] {
                                ui.selectable_value(&mut query.period, period, label(period));
                            }
                        });
                    ui.add_enabled_ui(!query.spikes, |ui| {
                        ui.checkbox(&mut query.daily, "按日查看（UTC）");
                    });
                    ui.checkbox(&mut query.spikes, "用量峰值（UTC）");
                });
                let field = |ui: &mut Ui, name: &str, input: &mut String, hint: &str| {
                    ui.horizontal(|ui| {
                        let label = ui.label(name);
                        ui.add(
                            egui::TextEdit::singleline(input)
                                .desired_width(108.0)
                                .hint_text(hint),
                        )
                        .labelled_by(label.id)
                    })
                    .inner
                };
                let (dates_edited, dates_blurred) = if query.period == UsagePeriod::Custom {
                    ui.horizontal_wrapped(|ui| {
                        let from = field(ui, "开始日期", &mut query.from, "YYYY-MM-DD");
                        let to = field(ui, "结束日期", &mut query.to, "YYYY-MM-DD");
                        (
                            from.changed() || to.changed(),
                            from.lost_focus() || to.lost_focus(),
                        )
                    })
                    .inner
                } else {
                    (false, false)
                };
                let refresh = ui
                    .horizontal_wrapped(|ui| {
                        let provider = field(ui, "供应商", &mut query.provider, "全部");
                        let model = field(ui, "上游模型", &mut query.model, "全部");
                        let action = if self.model_usage.is_some() {
                            "刷新"
                        } else {
                            "查看模型用量"
                        };
                        ui.button(action).clicked()
                            || (dates_blurred || provider.lost_focus() || model.lost_focus())
                                && ui.input(|input| input.key_pressed(egui::Key::Enter))
                    })
                    .inner;
                (refresh, dates_edited)
            })
            .inner;
        let custom = query.period == UsagePeriod::Custom;
        if custom && (dates_edited || query.period != previous.0) {
            self.model_usage = None;
        }
        if refresh
            || (query.period, query.daily, query.spikes) != previous
                && (!custom || self.model_usage.is_some())
        {
            let mut query = query.clone();
            query.daily |= query.spikes;
            if !custom {
                query.from.clear();
                query.to.clear();
            }
            let wake = ui.ctx().clone();
            self.model_usage = Some(ModelUsageView::Loading(self.runtime.spawn_blocking(
                move || {
                    let report = gateway.usage_report(query);
                    wake.request_repaint();
                    report
                },
            )));
        }
        if matches!(self.model_usage, Some(ModelUsageView::Loading(_))) {
            ui.spinner();
        }
        if let Some(ModelUsageView::Failed(error)) = &self.model_usage {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        if let Some(ModelUsageView::Ready { report, detail_day }) = &mut self.model_usage {
            card(ui, |ui| {
                if !report.available {
                    ui.label(if report.write_errors > 0 {
                        "本机用量库不可用"
                    } else {
                        "正在打开本机用量库"
                    });
                } else if report.models.is_empty() {
                    ui.label("当前范围内暂无匹配的用量记录");
                } else if let Some(day) = detail_day.as_deref() {
                    let back = ui.horizontal_wrapped(|ui| {
                        ui.strong(format!("{day} 用量明细（UTC）"));
                        ui.button(if report.spikes.is_some() { "返回峰值列表" } else { "返回按日用量" }).clicked()
                    }).inner;
                    if back {
                        *detail_day = None;
                    }
                } else if let Some(spikes) = &report.spikes {
                    if spikes.is_empty() {
                        ui.label("当前范围内没有达到阈值的峰值");
                    } else {
                        for spike in spikes {
                            ui.horizontal_wrapped(|ui| {
                                if ui.button(format!("查看 {} 明细", spike.date)).clicked() {
                                    *detail_day = Some(spike.date.clone());
                                }
                                ui.label(format!(
                                    "{} Token · 基线 {:.0} · {:.2} 倍",
                                    spike.total_tokens, spike.baseline_tokens, spike.ratio
                                ));
                            });
                        }
                    }
                } else if let Some(days) = &report.days && !days.is_empty() {
                    daily_model_usage(ui, days, detail_day);
                }
                let day = detail_day.as_deref();
                let rows = report.models.iter().filter(|row| {
                    day.map_or(report.spikes.is_none(), |day| row.date.as_deref() == Some(day))
                });
                if day.is_some() {
                    let mut providers = BTreeMap::<&str, i64>::new();
                    for row in rows.clone() {
                        if let Some(tokens) = row.total_tokens {
                            let total = providers.entry(&row.provider).or_default();
                            *total = total.saturating_add(tokens);
                        }
                    }
                    ui.horizontal_wrapped(|ui| {
                        for (provider, total) in providers {
                            ui.label(format!("{provider} · {total} Token"));
                        }
                    });
                    ui.separator();
                }
                let tokens =
                    |count: Option<i64>| count.map_or_else(|| "—".into(), |n| n.to_string());
                let mut last_date = None;
                for row in rows {
                    if query.daily && day.is_none() {
                        let date = row.date.as_deref().unwrap_or("日期未知的旧记录");
                        if last_date != Some(date) {
                            if last_date.is_some() {
                                ui.separator();
                            }
                            ui.heading(date);
                            last_date = Some(date);
                        }
                    }
                    ui.strong(format!(
                        "{} / {} · {}",
                        row.provider, row.model, row.operation
                    ));
                    ui.label(format!(
                        "输入 {} · 输出 {} · 总计 {} Token",
                        tokens(row.input_tokens),
                        tokens(row.output_tokens),
                        tokens(row.total_tokens)
                    ));
                    if row.cache_read_tokens.is_some() || row.cache_write_tokens.is_some() {
                        ui.label(format!(
                            "缓存读取 {} · 缓存写入 {} Token",
                            tokens(row.cache_read_tokens),
                            tokens(row.cache_write_tokens)
                        ));
                    }
                    let cache_reports = row.cache_hits.saturating_add(row.cache_misses);
                    if cache_reports > 0 {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(format!(
                                "缓存命中 {:.1}%（{}/{} 次已上报）",
                                100.0 * row.cache_hits as f64 / cache_reports as f64,
                                row.cache_hits,
                                cache_reports,
                            ));
                            if row.cache_sample_input_tokens > 0 {
                                ui.label(format!(
                                    "输入复用 {:.1}%（{}/{} Token）",
                                    100.0 * row.cache_sample_read_tokens as f64
                                        / row.cache_sample_input_tokens as f64,
                                    row.cache_sample_read_tokens,
                                    row.cache_sample_input_tokens,
                                ));
                            }
                        });
                    }
                    if row.first_text_samples > 0 {
                        ui.label(format!(
                            "首段正文平均 {:.0} ms（{} 次）",
                            row.first_text_total_ms as f64 / row.first_text_samples as f64,
                            row.first_text_samples,
                        ));
                    }
                    if let Some(estimate) = &row.estimated_cost {
                        ui.label(format!("已记录用量估算 {}", usage_cost_label(estimate)));
                    }
                    ui.label(
                        RichText::new(format!(
                            "{}/{} 次返回用量 · {} 次中断",
                            row.with_usage, row.responses, row.interrupted
                        ))
                        .color(theme::muted()),
                    );
                }
                if report.pending > 0 || report.dropped > 0 || report.write_errors > 0 {
                    ui.label(
                        RichText::new(format!(
                            "{} 条待写入 · {} 条已丢弃 · {} 次写入异常",
                            report.pending, report.dropped, report.write_errors
                        ))
                        .color(theme::muted()),
                    );
                }
            });
        }
    }

    fn can_restore(&self) -> bool {
        self.job.is_none()
            && self.history_branch.is_none()
            && self.attachment_import.is_none()
            && !self.devices.sharing()
            && self.pending_save.is_none()
            && self.backup.is_none()
            && !self.history_backup.running()
            && self.restore.is_none()
            && !self.restored
    }

    fn restore_history(&mut self, backup: crate::store::HistoryBackup) -> Result<()> {
        self.start_restore(move |root, lock| {
            backup.restore_history(root, lock)?;
            Ok(Recovered::History)
        })
    }

    fn start_restore(
        &mut self,
        restore: impl FnOnce(&Path, Option<&rusqlite::Connection>) -> Result<Recovered>
        + Send
        + 'static,
    ) -> Result<()> {
        anyhow::ensure!(self.can_restore(), "请等待当前工作结束后再恢复任务历史");
        let root = self.root.clone();
        let lock = self.execution_lock.take();
        self.restore = Some(
            std::thread::Builder::new()
                .spawn(move || {
                    let result = restore(&root, lock.as_ref());
                    (lock, result)
                })
                .context("无法启动历史恢复")?,
        );
        Ok(())
    }

    fn poll_storage(&mut self, ctx: &egui::Context) {
        self.poll_backup_picker(ctx);
        if self
            .backup
            .as_ref()
            .is_some_and(|(_, job)| job.is_finished())
        {
            let (action, job) = self.backup.take().unwrap();
            match job.join() {
                Ok(Ok(())) => self.notice = Some((format!("{action}成功"), false)),
                Ok(Err(err)) => self.fail(&format!("{action}失败"), err),
                Err(_) => self.fail(&format!("{action}失败"), "后台任务意外结束"),
            }
        }
        if self.restore.as_ref().is_some_and(|job| job.is_finished()) {
            match self.restore.take().unwrap().join() {
                Ok((_lock, Ok(Recovered::History))) => {
                    self.clear_memory_review();
                    self.memory_search = memory::CandidateSearch::default();
                    self.web_projects.clear();
                    self.restored = true;
                    self.notice = Some(("任务历史已恢复。重新打开 Mocon 即可查看。".into(), false));
                }
                Ok((lock, Ok(Recovered::Task(id)))) => {
                    self.execution_lock = lock;
                    self.show_archived = false;
                    self.search_query.clear();
                    self.search_results.clear();
                    self.refresh_tasks();
                    self.select(Some(id));
                    self.notice = Some((format!("已恢复为新任务 {id}"), false));
                }
                Ok((lock, Err(err))) => {
                    self.execution_lock = lock;
                    self.fail("恢复任务历史失败", err);
                }
                Err(_) => self.fail("恢复任务历史失败", "恢复进程意外结束"),
            }
        }
        if self.backup.is_some() || self.restore.is_some() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        let can_start = self.execution_lock.is_some()
            && self.backup.is_none()
            && self.restore.is_none()
            && !self.restored;
        if let Some(delay) = self.history_backup.poll(&self.history_path, can_start) {
            ctx.request_repaint_after(delay);
        }
    }

    fn storage(&mut self, ui: &mut Ui, window: &eframe::Frame) {
        settings(ui, |ui| {
            if speech::AVAILABLE {
                ui.label(heading("听写", 24.0));
                if ui.button("听写语言").clicked() {
                    self.open_dictation_languages(ui.ctx());
                }
                ui.add_space(12.0);
            }
            ui.label(heading("本地数据", 24.0));
            ui.label(self.history_path.display().to_string());
            if self.restored {
                ui.label("备份已恢复。重新打开 Mocon 后会使用恢复的历史。");
                return;
            }
            if self.restore.is_some() {
                ui.spinner();
                ui.label("正在校验并恢复历史");
                return;
            }
            if self.execution_lock.is_none() {
                ui.label("当前实例以只读方式打开");
            }
            if self.history_backup.enabled() {
                ui.label("自动历史备份已启用");
                if let Some(path) = &self.history_backup.latest {
                    ui.label(path.display().to_string());
                }
                if let Some(error) = &self.history_backup.error {
                    ui.label(RichText::new(error).color(theme::red()));
                }
            }
            let backup_directory = self
                .history_backup
                .latest
                .as_deref()
                .and_then(Path::parent)
                .unwrap_or(&self.root);
            if let Some((action, _)) = self.backup.as_ref() {
                ui.spinner();
                ui.label(format!("正在{action}"));
            } else if self.history_backup.running() {
                ui.spinner();
                ui.label("正在创建并校验备份");
            } else {
                let create = ui.button("备份任务历史").clicked();
                let verify = ui.button("校验备份").clicked();
                if create || verify {
                    let dialog = rfd::FileDialog::new().set_parent(window);
                    let (action, path) = if create {
                        (
                            "备份任务历史",
                            dialog
                                .set_title("为任务历史备份选择新文件")
                                .set_file_name("mocon-history.sqlite3")
                                .save_file(),
                        )
                    } else {
                        (
                            "校验备份",
                            dialog
                                .set_title("选择要校验的任务历史备份")
                                .set_directory(backup_directory)
                                .add_filter("SQLite", &["sqlite3"])
                                .pick_file(),
                        )
                    };
                    if let Some(path) = path {
                        let source = self.history_path.clone();
                        let ctx = ui.ctx().clone();
                        let job = std::thread::spawn(move || {
                            let result = if create {
                                History::backup(&source, &path)
                            } else {
                                History::verify_backup(&path)
                            };
                            ctx.request_repaint();
                            result.with_context(|| path.display().to_string())
                        });
                        self.backup = Some((action, job));
                    }
                }
            }
            let ready = self.can_restore() && self.backup_picker.is_none() && self.restore_preview.is_none();
            let (task, whole, previous) = ui
                .horizontal_wrapped(|ui| {
                    let task = ui
                        .add_enabled(ready && self.execution_lock.is_some(), egui::Button::new("恢复单个任务…"))
                        .on_disabled_hover_text("需要在可写实例中恢复，请先结束当前工作")
                        .clicked();
                    let whole = ui
                        .add_enabled(ready, egui::Button::new("从备份恢复历史"))
                        .on_hover_text("校验备份并在下次打开时使用该副本，当前历史文件会保留")
                        .on_disabled_hover_text("请等待当前工作结束后再恢复")
                        .clicked();
                    let previous = history_recovery::previous_restore_button(ui, &self.root, ready);
                    (task, whole, previous)
                })
                .inner;
            let source = if task || whole {
                rfd::FileDialog::new()
                    .set_parent(window)
                    .set_title("选择任务历史备份")
                    .set_directory(backup_directory)
                    .add_filter("SQLite", &["sqlite3"])
                    .pick_file()
            } else {
                previous
            };
            if let Some(source) = source {
                let result = if task {
                    self.open_backup_picker(source, ui.ctx())
                } else {
                    history_recovery::RestorePreview::open(source, ui.ctx())
                        .map(|preview| self.restore_preview = Some(preview))
                };
                if let Err(err) = result {
                    self.fail("无法打开备份", err);
                }
            }
        });
    }

    fn poll_plugin_install(&mut self, ctx: &egui::Context) {
        let Some(install) = &self.plugin_install else {
            return;
        };
        if !install.handle.is_finished() {
            ctx.request_repaint_after(Duration::from_millis(80));
            return;
        }
        let install = self.plugin_install.take().unwrap();
        let title = install.listing.title;
        match self.runtime.block_on(install.handle) {
            Ok(Ok(delivery)) => {
                self.reload_plugins();
                let message = match delivery {
                    market::Delivery::Downloaded(source) => {
                        format!("已从 {source} 下载并安装「{title}」")
                    }
                    market::Delivery::Bundled => format!("已安装应用随附的「{title}」"),
                };
                self.notice = Some((message, false));
            }
            Ok(Err(err)) => self.fail(&format!("无法安装「{title}」"), err),
            Err(err) => self.fail(&format!("无法安装「{title}」"), err),
        }
    }

    fn start_plugin_install(&mut self, listing: &'static market::Listing) {
        if self.execution_lock.is_none() || self.plugin_install.is_some() {
            return;
        }
        let root = self.root.clone();
        let handle = self
            .runtime
            .spawn(async move { market::install(&root, listing).await });
        self.plugin_install = Some(PluginInstall { listing, handle });
    }

    fn market_rows(&mut self, ui: &mut Ui, listings: &'static [market::Listing]) {
        for listing in listings {
            ui.horizontal(|ui| {
                let text_width = (ui.available_width() - 105.0).max(0.0);
                ui.vertical(|ui| {
                    ui.set_width(text_width);
                    ui.label(heading(listing.title, 16.0));
                    ui.add(
                        egui::Label::new(RichText::new(listing.description).color(theme::muted())).wrap(),
                    );
                });
                let service = self
                    .service_plugins
                    .iter()
                    .find(|item| item.id == listing.id);
                let installed = self.workflows.iter().any(|plugin| plugin.id == listing.id)
                    || self
                        .model_plugins
                        .iter()
                        .any(|plugin| plugin.id() == listing.id)
                    || service.is_some();
                if service.is_some_and(|item| !item.enabled)
                    || self
                        .disabled_workflows
                        .iter()
                        .any(|workflow| workflow.id == listing.id)
                {
                    ui.label(RichText::new("已停用").color(theme::muted()));
                } else if installed {
                    ui.label(RichText::new("已安装").color(theme::muted()));
                } else if self
                    .plugin_install
                    .as_ref()
                    .is_some_and(|job| job.listing.id == listing.id)
                {
                    ui.spinner();
                    ui.label("安装中");
                } else {
                    let install = ui.add_enabled(
                        self.execution_lock.is_some() && self.plugin_install.is_none(),
                        primary("安装", 86.0),
                    );
                    install.widget_info(|| {
                        egui::WidgetInfo::labeled(
                            egui::WidgetType::Button,
                            install.enabled(),
                            format!("安装{}", listing.title),
                        )
                    });
                    if install.clicked() {
                        self.start_plugin_install(listing);
                    }
                }
            });
            ui.add_space(5.0);
            ui.separator();
            ui.add_space(5.0);
        }
    }

    fn plugin_page(&mut self, ui: &mut Ui) {
        if let Some(probe) = &mut self.mcp_probe {
            probe.poll(&self.runtime, ui.ctx());
        }
        settings(ui, |ui| {
            ui.label(heading("插件", 24.0));
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.show_market, true, "插件市场");
                ui.selectable_value(&mut self.show_market, false, "已安装");
                let import = ui
                    .add_enabled_ui(self.execution_lock.is_some(), |ui| {
                        ui.menu_button("导入 Skill…", |ui| {
                            if ui.button("从文件导入…").clicked() {
                                ui.close();
                                return Some(false);
                            }
                            if ui.button("从 GitHub 导入…").clicked() {
                                ui.close();
                                return Some(true);
                            }
                            None
                        })
                        .inner
                        .flatten()
                    })
                    .inner;
                match import {
                    Some(false) => self.pick_skill(None),
                    Some(true) => self.open_skill_link(None),
                    None => {}
                }
            });
            ui.add_space(12.0);
            if self.show_market {
                ui.horizontal_wrapped(|ui| {
                    for (index, (title, _)) in market::CATEGORIES.iter().enumerate() {
                        ui.selectable_value(&mut self.market_category, index, *title);
                    }
                });
                ui.add_space(8.0);
                self.market_rows(ui, market::CATEGORIES[self.market_category].1);
                return;
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("复制插件目录").clicked() {
                    ui.ctx()
                        .copy_text(self.root.join("plugins").display().to_string());
                }
                if ui.add_enabled(self.queue_config.is_none() && self.provider_maintenance_save.is_none(),
                    egui::Button::new("重新加载")).clicked() {
                    self.reload_plugins();
                }
                if ui.button("复制下载源配置路径").clicked() {
                    ui.ctx()
                        .copy_text(self.root.join("plugin-sources.toml").display().to_string());
                }
            });
            ui.add_space(10.0);
            for plugin in &self.model_plugins {
                card(ui, |ui| {
                    ui.label(heading(&plugin.title, 16.0));
                    ui.label(
                        RichText::new(format!(
                            "{} · {}",
                            plugin.provider_id(),
                            plugin.protocol_name()
                        ))
                        .color(theme::muted()),
                    );
                    ui.label(RichText::new(plugin.base_url()).color(theme::muted()));
                });
                ui.add_space(7.0);
            }
            let editable = self.execution_lock.is_some();
            let movable = editable
                && self.job.is_none()
                && self.plugin_install.is_none()
                && self.attachment_import.is_none();
            let mut change = None;
            let mut version_change = None;
            let mut history_turns_change = None;
            let mut knowledge_change = None;
            let settings_writable = editable || self.devices.local_home().is_some();
            let mut backup_settings = None;
            let mut queue_limit_change = None;
            let mut reply_speech_settings = None;
            let mut webhook_history = None;
            let mut workflow_inbox_report = None;
            let mut move_plugin = None;
            let mut reference_workflow = None;
            let mut history_workflow = None;
            let skill_candidates_enabled = self.skill_retrospective_enabled();
            for plugin in &self.service_plugins {
                ui.push_id(&plugin.id, |ui| {
                    card(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(heading(plugin.title, 16.0));
                            if !plugin.enabled {
                                ui.label(RichText::new("已停用").color(theme::muted()));
                            }
                            if plugin_enable_button(ui, plugin.title, !plugin.enabled, editable) {
                                change = Some((plugin.id.clone(), !plugin.enabled));
                            }
                            if plugin_move_button(ui, plugin.title, false, movable) {
                                move_plugin = Some((plugin.id.clone(), false));
                            }
                            if plugin.manifest == "history-backup.toml"
                                && ui
                                    .add_enabled(editable, egui::Button::new("备份设置"))
                                    .clicked()
                            {
                                backup_settings = Some(plugin.id.clone());
                            }
                            if plugin.manifest == "reply-autoplay.toml"
                                && plugin.enabled
                                && speech::AVAILABLE
                                && ui.add_enabled(editable, egui::Button::new("朗读设置")).clicked()
                            {
                                reply_speech_settings = Some(plugin.id.clone());
                            }
                            if plugin.manifest == "webhook.toml"
                                && plugin.enabled
                                && ui.button("运行记录").clicked()
                            {
                                webhook_history = Some(plugin.id.clone());
                            }
                            if plugin.manifest == "workflow-inbox.toml" && plugin.enabled
                                && ui.add_enabled(self.devices.local_home().is_some(),
                                    egui::Button::new("查看导入状态"))
                                    .on_disabled_hover_text("开启本机共享后可查看导入状态")
                                    .clicked()
                            {
                                workflow_inbox_report = Some(plugin.id.clone());
                            }
                            if plugin.manifest == "eval-comparison.toml"
                                && plugin.enabled
                                && self.eval_comparison_enabled
                            {
                                if ui.button("打开评测对照").clicked() {
                                    self.eval_comparison = Some(eval_comparison::Dialog::default());
                                }
                                if ui.button("批量评测").clicked() {
                                    self.eval_batch.get_or_insert_with(Default::default).open = true;
                                }
                                if skill_candidates_enabled && ui.button("技能复盘候选").clicked()
                                {
                                    self.skill_candidates =
                                        Some(skill_review::CandidatePage::load(
                                            &self.runtime,
                                            self.history_path.clone(),
                                            ui.ctx(),
                                            None,
                                        ));
                                }
                            }
                            #[cfg(target_os = "macos")]
                            match plugin.manifest {
                                "system-calendar.toml"
                                    if plugin.enabled && self.calendar.enabled =>
                                {
                                    if ui.button("打开系统日历").clicked() {
                                        self.page = Page::SystemCalendar;
                                    }
                                }
                                "system-contacts.toml"
                                    if plugin.enabled && self.contacts.enabled =>
                                {
                                    if ui.button("打开系统联系人").clicked() {
                                        self.page = Page::SystemContacts;
                                    }
                                }
                                _ => {}
                            }
                        });
                        if let Some(queue) = self.run_queue.as_ref().filter(|queue| {
                            plugin.manifest == "run-queue.toml" && plugin.enabled
                                && queue.directory.file_name().is_some_and(|id| id == plugin.id.as_str())
                        }) {
                            let saving = self.queue_config.is_some();
                            let writable = settings_writable && !saving;
                            let limit = self.queue_limit_edit.get_or_insert(queue.max_pending);
                            ui.horizontal_wrapped(|ui| {
                                let label = ui.label("最多等待任务数");
                                ui.add_enabled(writable, egui::DragValue::new(limit)
                                    .range(1..=plugins::run_queue::MAX_PENDING))
                                    .labelled_by(label.id);
                                if ui.add_enabled(writable && *limit != queue.max_pending,
                                    egui::Button::new("保存等待上限")).clicked()
                                {
                                    queue_limit_change = Some(*limit);
                                }
                                if saving {
                                    ui.spinner();
                                }
                            });
                        }
                        if plugin.enabled {
                            let description = match plugin.manifest {
                                "model-usage.toml" => "在「模型设置」按时间查看本机用量。",
                                "provider-maintenance.toml" => "在「模型 → 供应商维护」暂停或恢复供应商。",
                                "history-backup.toml" => "备份状态和恢复入口在「本地数据」。",
                                "desktop-background.toml" => "关闭窗口时最小化，退出入口在侧边栏「更多」。",
                                "reply-autoplay.toml" => "设置系统声音、语速及前台会话自动朗读。",
                                "run-queue.toml" => "家庭节点使用此上限接收新的等待任务。",
                                "webhook.toml" | "workflow-inbox.toml" => {
                                    "家庭节点重启或重新开启共享后应用。"
                                }
                                "notifications.toml" => "从左侧「通知」打开已完成的运行。",
                                "intent.toml" => "在输入区的「工作流」菜单中使用。",
                                "ocr.toml" => "扫描 PDF 自动识别。图片可在预览菜单中提取文字。",
                                "transcription.toml" => "附加音视频即可在本机转成带时间戳的字幕。",
                                "web-render.toml" => "网页检索和多来源研究可读取动态正文和截图。",
                                "parallel-search.toml" => "网页检索和多来源研究使用 Parallel Search 的公开搜索结果。",
                                "processor.toml"
                                    if self
                                        .filens
                                        .as_ref()
                                        .and_then(plugins::Filens::preview_root)
                                        .is_some() =>
                                {
                                    "可预览 PDF、Word 和 Excel。"
                                }
                                "processor.toml" if self.filens.is_some() => {
                                    "本机提取 Word、WPS、ODT 和 RTF 文档正文。"
                                }
                                _ => "",
                            };
                            if !description.is_empty() {
                                ui.label(RichText::new(description).color(theme::muted()));
                            }
                            if let Some(knowledge) = self.knowledge_plugin.as_ref().filter(|config| {
                                config.directory.file_name().and_then(|name| name.to_str()) == Some(plugin.id.as_str())
                            }) {
                                knowledge_change = self.knowledge.options(ui, knowledge.options, settings_writable);
                            }
                            #[cfg(target_os = "macos")]
                            if plugin.manifest == "voice-wake.toml"
                                && let Some(settings) = &self.voice_wake
                            {
                                ui.label(
                                    RichText::new(format!(
                                        "唤醒词「{}」 · 从任务的「更多」菜单开启",
                                        settings.trigger
                                    ))
                                    .color(theme::muted()),
                                );
                            }
                        }
                    });
                });
                ui.add_space(7.0);
            }
            if self.filens.is_none()
                && !self
                    .service_plugins
                    .iter()
                    .any(|plugin| plugin.manifest == "processor.toml")
            {
                card(ui, |ui| {
                    ui.label(heading("filens", 16.0));
                    ui.label(
                        RichText::new("在插件目录放入 filens 的 processor.toml 和 converter-core.wasm，再重新加载。")
                            .color(theme::muted()),
                    );
                });
                ui.add_space(7.0);
            }
            for workflow in &self.workflows {
                card(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(heading(&workflow.title, 16.0));
                        if workflow.manual_only {
                            ui.label(RichText::new("仅手动选择").color(theme::muted()).size(DETAIL_SIZE));
                        }
                        if workflow.tool.is_some() {
                            ui.label(RichText::new("包含文本工具").color(theme::muted()).size(DETAIL_SIZE));
                        }
                        if let Some(tool) = &workflow.mcp_tool {
                            ui.label(
                                RichText::new(format!("MCP · {}", tool.name))
                                    .color(theme::muted())
                                    .size(DETAIL_SIZE),
                            )
                            .on_hover_text(tool.endpoint());
                        }
                        if let Some(server) = &workflow.mcp_server {
                            ui.label(
                                RichText::new(format!("MCP · {} 个已选工具", server.tools().len()))
                                    .color(theme::muted())
                                    .size(DETAIL_SIZE),
                            )
                            .on_hover_text(format!(
                                "{}\n{}",
                                server.location(),
                                server.tools().join("、")
                            ));
                            if self.run_diagnostics {
                                let running =
                                    self.mcp_probe.as_ref().filter(|probe| probe.running());
                                if running.is_some_and(|probe| probe.workflow == workflow.id) {
                                    if ui.button("取消检查").clicked() {
                                        self.mcp_probe = None;
                                    }
                                } else {
                                    let check = ui
                                        .add_enabled(
                                            editable && running.is_none(),
                                            egui::Button::new("检查 MCP 连接"),
                                        )
                                        .on_hover_text(if server.is_stdio() {
                                            "启动已配置的本机程序并读取工具目录"
                                        } else {
                                            "连接已配置的 MCP 服务并读取工具目录"
                                        });
                                    check.widget_info(|| {
                                        egui::WidgetInfo::labeled(
                                            egui::WidgetType::Button,
                                            check.enabled(),
                                            format!("检查 {} 的 MCP 连接", workflow.title),
                                        )
                                    });
                                    if check.clicked() {
                                        self.mcp_probe = Some(run_diagnostics::McpProbe::start(
                                            &self.runtime,
                                            workflow.id.clone(),
                                            server.clone(),
                                        ));
                                        ui.ctx().request_repaint();
                                    }
                                }
                            }
                        }
                        if plugin_enable_button(ui, &workflow.title, false, editable) {
                            change = Some((workflow.id.clone(), false));
                        }
                        if self.run_diagnostics && run_diagnostics::AutomationReferences::button(ui, &workflow.title) {
                            reference_workflow = Some(workflow.id.clone());
                        }
                        if self.run_diagnostics && run_diagnostics::WorkflowHistory::button(ui, &workflow.title) {
                            history_workflow = Some((workflow.id.clone(), workflow.title.clone()));
                        }
                        if plugin_move_button(ui, &workflow.title, false, movable) {
                            move_plugin = Some((workflow.id.clone(), false));
                        }
                        if let Some(&has_previous) = self.skill_has_previous.get(&workflow.id)
                            && let Some(action) = skill_version_menu(
                                ui,
                                &workflow.title,
                                has_previous,
                                editable,
                                self.eval_comparison_enabled,
                                (&self.root, &workflow.id),
                            )
                        {
                            version_change = Some((workflow.id.clone(), action));
                        }
                    });
                    ui.label(RichText::new(&workflow.description).color(theme::muted()));
                    if let Some(report) = &mut self.automation_references
                        && report.workflow == workflow.id
                    {
                        report.show(ui, &self.runtime);
                    }
                    if let Some(probe) = &self.mcp_probe
                        && probe.workflow == workflow.id
                    {
                        probe.show(ui);
                    }
                    if workflow.conversation_search {
                        let mut turns = workflow.recent_turns;
                        ui.horizontal_wrapped(|ui| {
                            let label = ui.label("近期问答上限");
                            ui.add_enabled_ui(editable, |ui| {
                                let default = format!("默认（{} 轮）", run::HISTORY_TURNS);
                                let current =
                                    turns.map_or_else(|| default.clone(), |n| format!("{n} 轮"));
                                egui::ComboBox::from_id_salt(("recent-turns", &workflow.id))
                                    .selected_text(current)
                                    .show_ui(ui, |ui| {
                                        if ui.selectable_value(&mut turns, None, default).clicked()
                                        {
                                            ui.close();
                                        }
                                        for n in 1..=run::HISTORY_TURNS {
                                            if ui
                                                .selectable_value(
                                                    &mut turns,
                                                    Some(n),
                                                    format!("{n} 轮"),
                                                )
                                                .clicked()
                                            {
                                                ui.close();
                                            }
                                        }
                                    })
                                    .response
                                    .labelled_by(label.id);
                            });
                            if self.devices.sharing() {
                                ui.label(RichText::new("结束共享后可修改").color(theme::muted()));
                            }
                        });
                        if editable && turns != workflow.recent_turns {
                            history_turns_change =
                                Some((workflow.id.clone(), workflow.recent_turns, turns));
                        }
                    }
                });
                ui.add_space(7.0);
            }
            for workflow in &self.disabled_workflows {
                card(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(heading(&workflow.title, 16.0));
                        ui.label(RichText::new("已停用").color(theme::muted()));
                        if plugin_enable_button(ui, &workflow.title, true, editable) {
                            change = Some((workflow.id.clone(), true));
                        }
                        if self.run_diagnostics && run_diagnostics::AutomationReferences::button(ui, &workflow.title) {
                            reference_workflow = Some(workflow.id.clone());
                        }
                        if self.run_diagnostics && run_diagnostics::WorkflowHistory::button(ui, &workflow.title) {
                            history_workflow = Some((workflow.id.clone(), workflow.title.clone()));
                        }
                        if plugin_move_button(ui, &workflow.title, false, movable) {
                            move_plugin = Some((workflow.id.clone(), false));
                        }
                        if let Some(&has_previous) = self.skill_has_previous.get(&workflow.id)
                            && let Some(action) = skill_version_menu(
                                ui,
                                &workflow.title,
                                has_previous,
                                editable,
                                self.eval_comparison_enabled,
                                (&self.root, &workflow.id),
                            )
                        {
                            version_change = Some((workflow.id.clone(), action));
                        }
                    });
                    if let Some(report) = &mut self.automation_references
                        && report.workflow == workflow.id
                    {
                        report.show(ui, &self.runtime);
                    }
                });
                ui.add_space(7.0);
            }
            if let Some(id) = reference_workflow {
                self.automation_references = Some(run_diagnostics::AutomationReferences::start(
                    self.root.clone(), id, &self.runtime,
                ));
                ui.ctx().request_repaint();
            }
            if let Some((id, title)) = history_workflow {
                self.workflow_history = Some(run_diagnostics::WorkflowHistory::start(
                    &self.history_path, id, title, &self.runtime,
                ));
            }
            if !self.archived_plugins.is_empty() {
                egui::CollapsingHeader::new("已移出的插件").show(ui, |ui| {
                    for id in &self.archived_plugins {
                        ui.push_id(id, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(id);
                                if plugin_move_button(ui, id, true, movable) {
                                    move_plugin = Some((id.clone(), true));
                                }
                            });
                        });
                    }
                });
            }
            if let Some((id, enabled)) = change {
                let action = if enabled { "启用" } else { "停用" };
                match plugins::set_plugin_enabled(&self.root.join("plugins"), &id, enabled) {
                    Ok(()) => self.plugins_changed(format!("已{action}插件「{id}」")),
                    Err(error) => self.fail(&format!("无法{action}插件"), error),
                }
            }
            if let Some((id, action)) = version_change {
                self.change_skill_version(ui.ctx(), &id, action);
            }
            if let Some(id) = backup_settings {
                self.open_backup_settings(&id);
            }
            if let Some(limit) = queue_limit_change {
                self.configure_queue_limit(ui.ctx(), limit);
            }
            if let Some(id) = reply_speech_settings {
                self.open_reply_speech_settings(ui.ctx(), &id);
            }
            if let Some(id) = webhook_history {
                self.open_webhook_history(ui.ctx(), &id);
            }
            if let Some(id) = workflow_inbox_report {
                self.open_workflow_inbox_report(ui.ctx(), id, None);
            }
            if let Some((id, restore)) = move_plugin {
                let action = if restore { "恢复" } else { "移出" };
                match plugins::move_package(&self.root, &id, restore) {
                    Ok(()) => self.plugins_changed(format!("已{action}插件「{id}」")),
                    Err(error) => self.fail(&format!("无法{action}插件"), error),
                }
            }
            if let Some((id, previous, turns)) = history_turns_change {
                match plugins::save_conversation_history_turns(
                    &self.root.join("plugins"),
                    &id,
                    previous,
                    turns,
                ) {
                    Ok(()) => {
                        self.plugins_changed("已保存近期问答上限，新运行将使用此设置。".into())
                    }
                    Err(error) => self.fail("无法保存近期问答上限", error),
                }
            }
            if let Some(options) = knowledge_change {
                self.configure_knowledge(ui.ctx(), options);
            }
            for err in &self.plugin_errors {
                ui.label(RichText::new(err).color(theme::red()));
            }
        });
        if let Some(dialog) = &mut self.eval_comparison
            && dialog.show(ui.ctx(), &self.runtime)
        {
            self.eval_comparison = None;
        }
        if let Some(dialog) = &mut self.eval_batch {
            dialog.show(ui.ctx(), &self.runtime);
        }
        if let Some(history) = &self.skill_version_history
            && history.show(ui.ctx())
        {
            self.skill_version_history = None;
        }
        self.backup_settings_window(ui.ctx());
        self.reply_speech_settings_window(ui.ctx());
        self.webhook_history_window(ui.ctx());
        self.workflow_inbox_report_window(ui.ctx());
        if let Some(history) = &mut self.workflow_history {
            let (open, target) = history.show(ui.ctx(), &self.history_path, &self.runtime);
            if !open || target.is_some() {
                self.workflow_history = None;
            }
            if let Some(target) = target {
                self.open_saved_run(target.task, target.turn);
            }
        }
        self.skill_candidates_window(ui.ctx());
    }

    fn configure_queue_limit(&mut self, ctx: &egui::Context, limit: usize) {
        let Some(mut queue) = self.run_queue.clone() else {
            return;
        };
        if let Some(home) = self.devices.local_home() {
            self.queue_config = Some(self.runtime.spawn(async move {
                home.configure_run_queue(queue, limit).await
            }));
            ctx.request_repaint();
        } else if self.execution_lock.is_some() {
            let result = queue.save(limit).map(|()| queue);
            self.finish_queue_limit(result);
        }
    }

    fn poll_queue_limit(&mut self, ctx: &egui::Context) {
        let Some(task) = &self.queue_config else { return };
        if task.is_finished() {
            let task = self.queue_config.take().unwrap();
            let result = self.runtime.block_on(task).map_err(anyhow::Error::from).and_then(|result| result);
            self.finish_queue_limit(result);
        } else {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn finish_queue_limit(&mut self, result: Result<plugins::run_queue::Plugin>) {
        match result {
            Ok(queue) => {
                self.run_queue = Some(queue);
                self.queue_limit_edit = None;
                self.notice = Some(("已保存任务排队上限".into(), false));
            }
            Err(error) => self.fail("无法保存任务排队上限", error),
        }
    }

    fn refresh_archived_plugins(&mut self) {
        self.archived_plugins = plugins::archived(&self.root).unwrap_or_else(|error| {
            self.plugin_errors
                .push(format!("无法读取已移出的插件：{error:#}"));
            Vec::new()
        });
    }

    fn plugins_changed(&mut self, mut notice: String) {
        self.reload_plugins();
        if self.devices.sharing() {
            notice.push_str("。重新开启共享后，配对设备会使用新设置。");
        }
        self.notice = Some((notice, false));
    }

    fn pick_skill(&mut self, expected: Option<&str>) {
        let Some(source) = rfd::FileDialog::new()
            .set_title("选择技能文件")
            .add_filter("Skill（SKILL.md / ZIP）", &["md", "zip"])
            .pick_file()
        else {
            return;
        };
        match market::inspect_skill(&source) {
            Ok(preview) if expected.is_none_or(|id| id == preview.id) => {
                self.present_skill_preview(preview, expected.is_some());
            }
            Ok(_) => self.fail("无法预览技能", "请选择同名技能的新版本"),
            Err(error) => self.fail("无法预览技能", error),
        }
    }

    fn present_skill_preview(&mut self, preview: market::SkillPreview, update: bool) {
        let review = (update && self.eval_comparison_enabled)
            .then(|| skill_review::Review::new(&self.root, &preview))
            .transpose();
        match review {
            Ok(review) => {
                self.skill_preview = Some(skill_review::Confirmation {
                    inspection: self.skill_audit.then(|| preview.inspect_details()),
                    preview: Arc::new(preview),
                    update,
                    review,
                })
            }
            Err(error) => self.fail("无法审阅技能", error),
        }
    }

    fn skill_preview_window(&mut self, ctx: &egui::Context) {
        if self.execution_lock.is_none() {
            self.skill_preview = None;
        }
        let Some(skill_review::Confirmation {
            preview,
            update,
            review,
            inspection,
        }) = self.skill_preview.as_mut()
        else {
            return;
        };
        let action = if *update { "更新" } else { "导入" };
        if let Some(review) = review {
            review.poll(&self.runtime);
        }
        let modal = egui::Modal::new(egui::Id::new("skill-preview"));
        let opened = ctx.memory(|memory| memory.top_modal_layer() != Some(modal.area.layer()));
        let dialog = modal
            .backdrop_color(Color32::from_black_alpha(88))
            .frame(Frame::new().fill(theme::paper()).corner_radius(14).inner_margin(20))
            .show(ctx, |ui| {
                let width = if review.is_some() {
                    640.0_f32
                } else {
                    430.0_f32
                };
                ui.set_width(width.min(ctx.content_rect().width() - 60.0));
                ui.label(heading(&format!("{action}技能 · {}", preview.id), 20.0));
                ui.label(&preview.description);
                if preview.manual_only {
                    ui.label(RichText::new("仅手动选择").color(theme::muted()));
                }
                if let Some(github) = &preview.github {
                    let source = &github.source;
                    ui.add(egui::Label::new(RichText::new(source).color(theme::muted())).truncate())
                        .on_hover_text(source);
                }
                ui.add_space(8.0);
                egui::ScrollArea::vertical()
                    .max_height(
                        (ctx.content_rect().height() - 200.0)
                            .clamp(100.0, if review.is_some() { 540.0 } else { 310.0 }),
                    )
                    .show(ui, |ui| {
                        if let Some(review) = review {
                            review.show(ui, &self.runtime, preview, self.gateway.as_ref());
                        }
                        if !preview.references.is_empty() {
                            ui.collapsing(
                                format!("参考文件 · {}", preview.references.len()),
                                |ui| {
                                    for name in &preview.references {
                                        ui.label(name);
                                    }
                                },
                            );
                        }
                        if let Some(inspection) = inspection {
                            skill_review::show_inspection(ui, inspection);
                        } else if !preview.prepared_operations.is_empty() {
                            ui.label("预制操作需本机授权");
                            for name in &preview.prepared_operations {
                                ui.monospace(name);
                            }
                        }
                        if preview.pdf_bridge {
                            ui.label("PDF 桥接 · 查看页数、提取正文、合并");
                        }
                        ui.collapsing("SKILL.md", |ui| {
                            ui.add(
                                egui::Label::new(RichText::new(preview.document()).monospace())
                                    .wrap(),
                            );
                        });
                    });
                ui.add_space(8.0);
                let compared = review
                    .as_ref()
                    .and_then(|review| review.comparison.result.as_ref())
                    .and_then(|result| result.as_ref().ok());
                if compared.is_some_and(|report| report["passed"] != true) {
                    ui.label(RichText::new("评测有回退或预算未通过").color(theme::red()));
                }
                let confirm_label = if compared.is_some() {
                    "更新并关联评测"
                } else if review.as_ref().is_some_and(|review| {
                    review.comparison.baseline.is_some() || review.comparison.candidate.is_some()
                }) {
                    "仅更新技能"
                } else {
                    action
                };
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let confirm = ui.add_enabled(
                        review
                            .as_ref()
                            .is_none_or(|review| !review.pending()),
                        primary(confirm_label, 86.0),
                    );
                    let cancel = ui.button("取消");
                    if opened {
                        cancel.request_focus();
                    }
                    (confirm.clicked(), cancel.clicked())
                })
                .inner
            });
        if dialog.inner.0 {
            let confirmation = self.skill_preview.as_ref().expect("displayed skill preview");
            let preview = &confirmation.preview;
            let review = &confirmation.review;
            let result = if let Some(review) = review {
                let report = review
                    .comparison
                    .result
                    .as_ref()
                    .and_then(|report| report.as_ref().ok());
                let origin = review.origin.as_ref();
                (|| {
                    if let Some(origin) = origin {
                        skill_review::verify_origin(&self.history, origin)?;
                    }
                    preview.apply_reviewed(&self.root, &review.baseline.sha256, report, origin)
                })()
            } else {
                preview.apply(&self.root, confirmation.update)
            };
            match result {
                Ok(()) => {
                    let notice = format!("已{action}技能「{}」", preview.id);
                    self.skill_preview = None;
                    self.show_market = false;
                    self.plugins_changed(notice);
                }
                Err(error) => self.fail(&format!("无法{action}技能"), error),
            }
        } else if dialog.inner.1 || dialog.should_close() {
            self.skill_preview = None;
        }
    }

    fn change_skill_version(&mut self, ctx: &egui::Context, id: &str, action: SkillVersionAction) {
        match action {
            SkillVersionAction::Update => self.pick_skill(Some(id)),
            SkillVersionAction::Github => self.open_skill_link(Some(id)),
            SkillVersionAction::Rollback => match market::rollback_skill(&self.root, id) {
                Ok(()) => self.plugins_changed(format!("已将技能「{id}」切换到上一版")),
                Err(error) => self.fail("无法切换技能版本", error),
            },
            SkillVersionAction::Review => match market::installed_skill_review(&self.root, id) {
                Ok(Some(report)) => {
                    self.eval_comparison =
                        Some(eval_comparison::Dialog::saved(id.to_owned(), report))
                }
                Ok(None) => self.notice = Some(("当前版本暂无关联评测".into(), false)),
                Err(error) => self.fail("无法打开技能评测", error),
            },
            SkillVersionAction::Origin => self.show_saved_skill_origin(ctx, id),
            SkillVersionAction::History => match market::installed_skill_history(&self.root, id) {
                Ok(changes) => self.skill_version_history = Some(skill_review::VersionHistory {
                    skill: id.to_owned(),
                    changes,
                }),
                Err(error) => self.fail("无法打开技能变更历史", error),
            },
        }
    }

    fn attach_history_file(&mut self, turn: i64, index: usize) {
        if self.attachment_import.is_some() {
            self.notice = Some(("请等当前文档读取完成后再添加文件".into(), true));
            return;
        }
        if self.draft.attachments.len() >= run::MAX_ATTACHMENTS {
            self.notice = Some(("每轮最多选 5 个文件".into(), true));
            return;
        }
        match self
            .history
            .turn(turn)
            .and_then(|record| self.history.attachment(&record, index))
        {
            Ok(file) if file.text().is_some() || file.image().is_some() || file.wav().is_some() => {
                self.draft.attachments.push(file);
                self.focus_composer = true;
            }
            Ok(file) => {
                #[cfg(any(windows, target_os = "macos"))]
                if document_needs_text(&file).is_some() && self.attachment_text_root().is_some() {
                    self.prepare_attachments(
                        ImportTarget::Draft(self.selected),
                        vec![file],
                        Vec::new(),
                    );
                    return;
                }
                let _ = file;
                self.fail("无法添加附件", "这个文件只提供版式预览");
            }
            Err(err) => self.fail("无法添加附件", err),
        }
    }

    fn image_ocr_available(&self) -> bool {
        #[cfg(any(windows, target_os = "macos"))]
        return self.ocr.is_some();
        #[cfg(not(any(windows, target_os = "macos")))]
        false
    }

    #[cfg(any(windows, target_os = "macos"))]
    fn recognize_picture(&mut self, source: PreviewSource) {
        let result = (|| -> Result<_> {
            anyhow::ensure!(self.attachment_import.is_none(), "请等当前附件读取完成");
            anyhow::ensure!(
                self.draft.attachments.len() < run::MAX_ATTACHMENTS,
                "每轮最多选 5 个文件"
            );
            let ocr = self.ocr.clone().context("请先安装本机文字识别插件")?;
            let (name, bytes) = match source {
                PreviewSource::Draft(id) => {
                    let file = self
                        .draft
                        .attachments
                        .iter()
                        .find(|file| file.id == id)
                        .context("找不到草稿图片")?;
                    (
                        file.name.clone(),
                        file.image().context("附件不是图片")?.to_vec(),
                    )
                }
                PreviewSource::Attachment(turn, index) => {
                    let record = self
                        .turns
                        .iter()
                        .find(|record| record.id == turn)
                        .context("找不到原对话")?;
                    let name = record
                        .turn
                        .attachments
                        .get(index)
                        .context("找不到原图片")?
                        .clone();
                    (name, self.history.image(turn, index)?)
                }
                PreviewSource::Artifact(..)
                | PreviewSource::Library(..)
                | PreviewSource::Project(..)
                | PreviewSource::Wiki(..)
                | PreviewSource::WebPage(..)
                | PreviewSource::Memory(..)
                | PreviewSource::WebSnapshot(..)
                | PreviewSource::SharedAttachment(..)
                | PreviewSource::SharedArtifact(..)
                | PreviewSource::SharedCitation(..) => {
                    anyhow::bail!("请选择图片附件")
                }
            };
            Ok((ocr, name, bytes))
        })();
        let (ocr, name, bytes) = match result {
            Ok(input) => input,
            Err(error) => {
                self.fail("无法识别图片", error);
                return;
            }
        };
        self.attachment_import = Some(AttachmentImport {
            target: ImportTarget::Draft(self.selected),
            state: AttachmentImportState::Files {
                cancel: None,
                handle: self.runtime.spawn_blocking(move || {
                    let result = (|| {
                        let text = ocr.recognize(&bytes, &ocr.reserve()?)?;
                        anyhow::ensure!(!text.is_empty(), "没有识别到文字");
                        Attachment::from_bytes(format!("{name}.txt"), text.into_bytes())
                    })();
                    match result {
                        Ok(file) => (vec![file], Vec::new()),
                        Err(error) => (Vec::new(), vec![format!("{name}：{error:#}")]),
                    }
                }),
            },
        });
    }

    fn apply_preview_actions(
        &mut self,
        ctx: &egui::Context,
        window: &eframe::Frame,
        output: &mut preview_tabs::Output,
    ) {
        if output.hidden && self.task_panel == Some(TaskPanel::Previews) {
            self.task_panel = None;
        }
        if let Some((turn, index)) = output.attach.take() {
            self.attach_history_file(turn, index);
        }
        if let Some(excerpt) = output.excerpt.take() {
            if self.draft.attachments.len() >= run::MAX_ATTACHMENTS || self.attachment_import.is_some() {
                self.fail("无法添加原文片段", "请等当前读取结束，并为片段留出一个附件位置");
            } else {
                match Attachment::from_bytes(excerpt.name, excerpt.text.into_bytes()) {
                    Ok(file) => {
                        self.draft.attachments.push(file);
                        self.page = Page::Task;
                        self.focus_composer = true;
                    }
                    Err(error) => self.fail("无法添加原文片段", error),
                }
            }
        }
        let open_html = output.html_open.take();
        if let Some((turn, index)) = open_html.or_else(|| output.html_export.take()) {
            let result = self.history.turn(turn).and_then(|record| {
                let artifact = record
                    .turn
                    .artifacts
                    .get(index)
                    .context("找不到网页产物")?;
                let (html, label, folder) = if let Some(source) = artifact.analysis_report_source() {
                    (deep_analysis::report_html(source)?, "保存分析报告", "analysis-reports")
                } else {
                    let title = plugins::library_site::file_title(artifact).context("找不到知识库网页")?;
                    let html = plugins::library_site::file_html(title, &record.turn.attachments,
                        |index, name| self.history.text_attachment(turn, index, name))?;
                    (html, "保存知识库网页", "library-sites")
                };
                if open_html.is_some() {
                    plugins::office::open_local_copy(
                        &self.root.join(folder),
                        turn,
                        index,
                        &artifact.name,
                        html.as_bytes(),
                    )
                } else {
                    self.save_preview_file(
                        window,
                        &artifact.name,
                        label,
                        Some(("HTML", "html")),
                        html.as_bytes(),
                    );
                    Ok(())
                }
            });
            if let Err(error) = result {
                self.fail("无法打开或保存网页产物", error);
            }
        }
        if let Some((turn, index)) = output.project_open.take() {
            match self.open_web_project(turn, index) {
                Ok(address) => ctx.open_url(egui::OpenUrl::new_tab(address)),
                Err(error) => self.fail("无法启动网页项目", error),
            }
        }
        if let Some((name, content)) = output.text_export.take() {
            if let Some(source) = plugins::software::saved_source(&name, &content) {
                match plugins::software::archive(source) {
                    Ok(zip) => self.save_preview_file(
                        window,
                        &name,
                        "保存项目 ZIP",
                        Some(("ZIP", "zip")),
                        &zip,
                    ),
                    Err(error) => self.fail("无法保存项目 ZIP", error),
                }
            } else {
                let (title, filter) = match attachment_cards::extension(&name).as_str() {
                    "CUBE" => ("保存 LUT 文件", Some(("3D LUT", "cube"))),
                    "ICS" => ("保存日历文件", Some(("iCalendar", "ics"))),
                    "DXF" => ("保存 DXF", Some(("DXF", "dxf"))),
                    "KICAD_PCB" => ("保存 KiCad 板框", Some(("KiCad PCB", "kicad_pcb"))),
                    "FOUNTAIN" => ("保存 Fountain 剧本", Some(("Fountain", "fountain"))),
                    "SRT" => ("保存字幕文件", Some(("SubRip 字幕", "srt"))),
                    "TXT" => ("保存文本结果", Some(("文本", "txt"))),
                    _ => ("保存产物文件", None),
                };
                self.save_preview_file(window, &name, title, filter, content.as_bytes());
            }
        }
        if let Some((turn, index)) = output.web_snapshot_export.take() {
            match self
                .history
                .turn(turn)
                .and_then(|record| Ok(web_snapshot(&record, index)?.1))
            {
                Ok(jpeg) => self.save_preview_file(
                    window,
                    "web-screenshot.jpg",
                    "保存网页截图",
                    Some(("JPEG", "jpg")),
                    &jpeg,
                ),
                Err(error) => self.fail("无法保存网页截图", error),
            }
        }
        if let Some((turn, index)) = output.image_export.take() {
            let result = (|| -> Result<_> {
                let record = self.history.turn(turn)?;
                let artifact = record.turn.artifacts.get(index).context("找不到图片产物")?;
                let image = artifact.image.as_ref().context("找不到图片产物")?;
                let filter = if image.mime == "image/png" {
                    ("PNG", "png")
                } else {
                    ("JPEG", "jpg")
                };
                let bytes = self.history.artifact_blob(turn, index, 0..image.length)?;
                Ok((artifact.name.clone(), filter, bytes))
            })();
            match result {
                Ok((name, filter, bytes)) => {
                    self.save_preview_file(window, &name, "保存图片", Some(filter), &bytes);
                }
                Err(error) => self.fail("无法保存图片", error),
            }
        }
        let export = output.document_export.take();
        if let Some((turn, index)) = export.or_else(|| output.document_editor.take()) {
            let result = self.history.turn(turn).and_then(|record| {
                let artifact = record.turn.artifacts.get(index).context("找不到文档产物")?;
                let document = artifact
                    .document(
                        |attachment| self.history.document(turn, attachment),
                        |attachment| self.history.image(turn, attachment),
                    )?
                    .context("找不到文档产物")?;
                if export.is_some() {
                    self.save_preview_file(
                        window,
                        &artifact.name,
                        "保存文档",
                        Some(("Office", document.format.extension())),
                        &document.bytes,
                    );
                    Ok(())
                } else {
                    plugins::office::open_editor(&self.root, turn, index, &artifact.name, &document)
                }
            });
            if let Err(error) = result {
                let message = if export.is_some() {
                    "无法保存文档"
                } else {
                    "无法打开编辑副本"
                };
                self.fail(message, error);
            }
        }
        #[cfg(any(windows, target_os = "macos"))]
        if let Some(source) = output.image_ocr.take() {
            self.recognize_picture(source);
        }
        if output.picture.is_some() {
            self.picture = output.picture.take();
        }
    }

    fn open_web_project(&mut self, turn: i64, index: usize) -> Result<String> {
        let key = (turn, index);
        if let Some(project) = self.web_projects.get(&key) {
            return Ok(project.address.clone());
        }
        let record = self.history.turn(turn)?;
        let artifact = record.turn.artifacts.get(index).context("找不到网页项目")?;
        let source = plugins::software::saved_source(&artifact.name, &artifact.content)
            .context("找不到已验收的网页项目源码")?;
        let project = plugins::software::host::LocalProject::from_source(
            self.runtime.handle(),
            source,
            &self.root,
        )?;
        let address = project.address.clone();
        self.web_projects.insert(key, project);
        Ok(address)
    }

    fn save_preview_file(
        &mut self,
        window: &eframe::Frame,
        name: &str,
        title: &str,
        filter: Option<(&str, &str)>,
        bytes: &[u8],
    ) {
        let mut dialog = rfd::FileDialog::new()
            .set_parent(window)
            .set_title(title)
            .set_file_name(name);
        if let Some((name, extension)) = filter {
            dialog = dialog.add_filter(name, &[extension]);
        }
        if let Some(path) = dialog.save_file() {
            match atomic_write(&path, bytes) {
                Ok(()) => self.notice = Some((format!("文件已保存到 {}", path.display()), false)),
                Err(error) => self.fail("无法保存文件", error),
            }
        }
    }

    fn open_citation(&mut self, ctx: &egui::Context, record: i64, citation: Citation) {
        let (source, line) = match citation {
            Citation::Attachment(index, line) => (PreviewSource::Attachment(record, index), line),
            Citation::Memory(reference) => {
                self.open_memory_citation(ctx, record, reference);
                return;
            }
            Citation::Conversation(reference) => {
                if reference.record < record
                    && self.turns.iter().any(|source| {
                        source.id == reference.record && source.turn.available_in_history()
                    })
                    && self
                        .turns
                        .iter()
                        .find(|source| source.id == record)
                        .is_some_and(|source| source.turn.conversation_hit(reference).is_some())
                {
                    self.scroll_to_last = false;
                    self.scroll_to_record = Some(reference.record);
                    ctx.request_repaint();
                } else {
                    self.fail("无法打开引用", "本轮检索未返回此问答来源");
                }
                return;
            }
            Citation::Project(reference) => {
                if !self
                    .turns
                    .iter()
                    .find(|turn| turn.id == record)
                    .is_some_and(|turn| turn.turn.project_source(&reference).is_some())
                {
                    self.fail("无法打开引用", "此引用与该次运行的项目资料版本不符");
                    return;
                }
                (
                    PreviewSource::Project(record, reference.index),
                    reference.line,
                )
            }
            Citation::Wiki(reference) => {
                let Some((index, _)) = self
                    .turns
                    .iter()
                    .find(|turn| turn.id == record)
                    .and_then(|turn| turn.turn.wiki_source(&reference.sha256))
                else {
                    self.fail("无法打开引用", "本轮没有保存这篇 Wiki 原文");
                    return;
                };
                (PreviewSource::Wiki(record, index), reference.line)
            }
            Citation::WebPage(reference) => {
                if !self
                    .turns
                    .iter()
                    .find(|turn| turn.id == record)
                    .is_some_and(|turn| turn.turn.web_source(&reference).is_some())
                {
                    self.fail("无法打开引用", "本轮没有保存这个版本的网页原文");
                    return;
                }
                (
                    PreviewSource::WebPage(record, reference.index),
                    reference.line,
                )
            }
            Citation::Library(reference) => {
                let known = self
                    .turns
                    .iter()
                    .find(|turn| turn.id == record)
                    .and_then(|turn| turn.turn.checkpoint.as_ref())
                    .is_some_and(|checkpoint| checkpoint.knows_library_source(reference));
                if !known {
                    self.fail("无法打开引用", "本轮检索未返回此资料来源");
                    return;
                }
                (
                    PreviewSource::Library(reference.record, reference.index),
                    reference.line,
                )
            }
        };
        if self.open_preview(ctx, source)
            && let Err(error) = self.previews.jump_to(source, line)
        {
            self.fail("无法定位引用", error);
        }
    }

    fn open_preview(&mut self, ctx: &egui::Context, source: PreviewSource) -> bool {
        let mut delivered = None;
        if let PreviewSource::Artifact(turn, index) = source {
            let from_library = self.page == Page::ArtifactLibrary;
            let stored = if from_library {
                let file = crate::store::artifacts::ArtifactCursor { turn, index };
                match self.history.delivered_artifact(file) {
                    Ok(artifact) => Some(artifact),
                    Err(error) => {
                        self.fail("无法打开产物", error);
                        return false;
                    }
                }
            } else {
                self.history
                    .turn(turn)
                    .ok()
                    .and_then(|record| record.turn.artifacts.into_iter().nth(index))
            };
            if let Some(artifact) = &stored
                && let Some(video) = &artifact.video
            {
                let result = self
                    .history
                    .artifact_blob(turn, index, 0..video.length)
                    .and_then(|bytes| {
                        plugins::office::open_local_copy(
                            &self.root.join("videos"),
                            turn,
                            index,
                            &artifact.name,
                            &bytes,
                        )
                    });
                if let Err(error) = result {
                    self.fail("无法播放视频", error);
                    return false;
                }
                return true;
            }
            if from_library {
                delivered = stored;
            }
        }
        if let PreviewSource::Library(record, _) = source {
            if !self.library_enabled() {
                self.fail("无法打开资料", "请先启用本地资料检索插件");
                return false;
            }
            match self.history.library_granted(record) {
                Ok(true) => {}
                result => {
                    let history = &self.history;
                    self.previews
                        .prune_library(|record| history.library_granted(record).unwrap_or(false));
                    self.fail(
                        "无法打开资料",
                        result.err().map_or_else(
                            || "来源任务已移出资料库".into(),
                            |err| format!("{err:#}"),
                        ),
                    );
                    return false;
                }
            }
        }
        if !self.previews.activate(source) {
            match self.load_preview_tab(ctx, source, delivered) {
                Ok(tab) => self.previews.push(tab),
                Err(err) => {
                    self.fail("无法预览文件", err);
                    return false;
                }
            }
        }
        self.task_panel = Some(TaskPanel::Previews);
        ctx.request_repaint();
        true
    }

    fn load_preview_tab(
        &self,
        ctx: &egui::Context,
        source: PreviewSource,
        delivered: Option<Artifact>,
    ) -> Result<preview_tabs::Tab> {
        let record = |id| {
            self.turns
                .iter()
                .find(|record| record.id == id)
                .context("找不到原对话")
        };
        let mut editable = false;
        let (name, content) = match source {
            PreviewSource::Draft(id) => {
                let file = self
                    .draft
                    .attachments
                    .iter()
                    .find(|file| file.id == id)
                    .context("找不到草稿附件")?;
                let content = if let Some(document) = &file.document {
                    self.document_content(
                        &file.name,
                        document.clone(),
                        file.text().map(str::to_owned),
                    )?
                } else if let Some(bytes) = file.image() {
                    PreviewContent::Image(image_texture(ctx, &file.name, bytes, 4096)?)
                } else {
                    PreviewContent::Text(Artifact {
                        name: file.name.clone(),
                        content: file.text().unwrap_or_default().to_owned(),
                        comparison: None,
                        image: None,
                        video: None,
                        document: None,
                        template: None,
                    })
                };
                (file.name.clone(), content)
            }
            PreviewSource::Attachment(id, index) | PreviewSource::Library(id, index) => {
                let archived;
                let turn = if matches!(source, PreviewSource::Library(..)) {
                    archived = self.history.turn(id)?;
                    &archived.turn
                } else {
                    &record(id)?.turn
                };
                let name = turn
                    .attachments
                    .get(index)
                    .context("找不到历史附件")?
                    .clone();
                let content = if turn.documents.contains(&index) {
                    self.document_content(
                        &name,
                        self.history.document(id, index)?,
                        self.history.attachment_text(id, index)?,
                    )?
                } else if turn.images.contains(&index) {
                    PreviewContent::Image(image_texture(
                        ctx,
                        &name,
                        &self.history.image(id, index)?,
                        4096,
                    )?)
                } else {
                    PreviewContent::Text(Artifact {
                        name: name.clone(),
                        content: self.history.text_attachment(id, index, &name)?,
                        comparison: None,
                        image: None,
                        video: None,
                        document: None,
                        template: None,
                    })
                };
                (name, content)
            }
            PreviewSource::Artifact(id, index) => {
                let artifact = match delivered {
                    Some(artifact) => artifact,
                    None => record(id)?
                        .turn
                        .artifacts
                        .get(index)
                        .context("找不到任务产物")?
                        .clone(),
                };
                let mut name = artifact.name.clone();
                let content = if let Some(table) =
                    plugins::interactive_table::Table::from_artifact(&artifact)
                {
                    name.clone_from(&table.title);
                    PreviewContent::Table(table_preview::TablePreview::new(table))
                } else if let Some(image) = &artifact.image {
                    let bytes = self.history.artifact_blob(id, index, 0..image.length)?;
                    let bitmap = run::decode_generated_image(&bytes)?;
                    PreviewContent::Image(bitmap_texture(ctx, &name, bitmap, 4096))
                } else if let Some(document) =
                    self.history.artifact_document(id, index, &artifact)?
                {
                    editable = document.format != run::DocumentFormat::Pdf;
                    self.document_content(
                        &name,
                        document,
                        Some(artifact.plain_content()?.into_owned()),
                    )?
                } else {
                    PreviewContent::Text(artifact)
                };
                (name, content)
            }
            PreviewSource::Project(id, index) => {
                let file = record(id)?
                    .turn
                    .project_context()
                    .and_then(|pack| pack.files.get(index))
                    .context("找不到本轮保存的项目资料")?;
                let content = PreviewContent::Text(Artifact {
                    name: file.name.clone(),
                    content: file.text.clone(),
                    comparison: None,
                    image: None,
                    video: None,
                    document: None,
                    template: None,
                });
                (file.name.clone(), content)
            }
            PreviewSource::Wiki(id, index) => {
                let article = record(id)?
                    .turn
                    .wiki_article(index)
                    .context("找不到本轮保存的 Wiki 原文")?;
                let name = article.title.clone();
                (
                    name.clone(),
                    PreviewContent::Text(Artifact {
                        name,
                        content: article.text.clone(),
                        comparison: None,
                        image: None,
                        video: None,
                        document: None,
                        template: None,
                    }),
                )
            }
            PreviewSource::WebPage(id, index) => {
                let page = record(id)?
                    .turn
                    .saved_web_page(index)
                    .context("找不到本轮保存的网页")?;
                let url = page["url"].as_str().context("网页缺少网址")?;
                let name = page["title"]
                    .as_str()
                    .filter(|title| !title.is_empty())
                    .unwrap_or(url);
                let text = page["text"].as_str().context("网页缺少已保存的正文")?;
                (
                    name.to_owned(),
                    PreviewContent::Text(Artifact {
                        name: name.to_owned(),
                        content: text.to_owned(),
                        comparison: None,
                        image: None,
                        video: None,
                        document: None,
                        template: None,
                    }),
                )
            }
            PreviewSource::Memory(reference) => {
                let memory = self
                    .history
                    .memory(reference)?
                    .context("记忆已修订或撤销")?;
                let text = self.history.turn(memory.turn)?.turn.reply;
                let name = memory.title;
                let content = PreviewContent::Text(Artifact {
                    name: name.clone(),
                    content: text,
                    comparison: None,
                    image: None,
                    video: None,
                    document: None,
                    template: None,
                });
                (name, content)
            }
            PreviewSource::WebSnapshot(id, index) => {
                let (title, jpeg) = web_snapshot(record(id)?, index)?;
                let name = if title.is_empty() {
                    "网页截图"
                } else {
                    title
                }
                .to_owned();
                let content = PreviewContent::Image(image_texture(ctx, &name, &jpeg, 1024)?);
                (name, content)
            }
            PreviewSource::SharedAttachment(..)
            | PreviewSource::SharedArtifact(..)
            | PreviewSource::SharedCitation(..) => {
                anyhow::bail!("请在共享工作区打开此文件")
            }
        };
        let mut tab = preview_tabs::Tab::new(source, name, content);
        tab.editable = editable;
        Ok(tab)
    }

    fn document_content(
        &self,
        name: &str,
        document: run::Document,
        text: Option<String>,
    ) -> Result<PreviewContent> {
        let text = text.map(|content| Artifact {
            name: format!("{name}.txt"),
            content,
            comparison: None,
            image: None,
            video: None,
            document: None,
            template: None,
        });
        #[cfg(any(windows, target_os = "macos"))]
        if let Some(root) = self
            .filens
            .as_ref()
            .and_then(|filens| filens.preview_for(document.format))
        {
            return Ok(PreviewContent::Document {
                file: filens_preview::PreviewFile::new(root, document),
                text,
                plain: false,
            });
        }
        let _ = document;
        text.map(PreviewContent::Text)
            .context("请在「插件」中启用 filens 文档预览")
    }

    #[cfg(any(windows, target_os = "macos"))]
    fn poll_thumbnails(
        &mut self,
        ctx: &egui::Context,
        window: &eframe::Frame,
        idle: bool,
        previewing: bool,
    ) {
        let result = self.previews.viewer.take_thumbnail();
        if let Some((source, id, started)) = self.thumbnails.pending {
            if let Some(result) = result.filter(|result| result.id == id) {
                let media = result
                    .png
                    .and_then(|png| image_texture(ctx, "filens-thumbnail", &png, 192).ok())
                    .map(attachment_cards::Media::Texture);
                self.thumbnails.media.insert(source, media);
                self.thumbnails.pending = None;
                ctx.request_repaint();
            } else if previewing {
                self.thumbnails.queue.push_front(source);
                self.thumbnails.pending = None;
            } else if started.elapsed() >= Duration::from_secs(6) {
                self.thumbnails.media.insert(source, None);
                self.thumbnails.pending = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(90));
                return;
            }
        }
        if !idle {
            self.previews.viewer.finish_thumbnail();
            return;
        }
        while let Some(source) = self.thumbnails.queue.pop_front() {
            let document = match source {
                PreviewSource::Draft(id) => self
                    .draft
                    .attachments
                    .iter()
                    .find(|file| file.id == id)
                    .and_then(|file| file.document.clone()),
                PreviewSource::Attachment(turn, index) => self.history.document(turn, index).ok(),
                PreviewSource::Artifact(..)
                | PreviewSource::Library(..)
                | PreviewSource::Project(..)
                | PreviewSource::Wiki(..)
                | PreviewSource::WebPage(..)
                | PreviewSource::Memory(..)
                | PreviewSource::WebSnapshot(..)
                | PreviewSource::SharedAttachment(..)
                | PreviewSource::SharedArtifact(..)
                | PreviewSource::SharedCitation(..) => None,
            };
            let root = self
                .filens
                .as_ref()
                .filter(|filens| filens.has_thumbnails())
                .and_then(plugins::Filens::preview_root);
            if let (Some(root), Some(document)) = (root, document)
                && let Some(id) = self
                    .previews
                    .viewer
                    .start_thumbnail(window, filens_preview::PreviewFile::new(root, document))
            {
                self.thumbnails.pending = Some((source, id, Instant::now()));
                ctx.request_repaint_after(Duration::from_millis(90));
                return;
            }
            self.thumbnails.media.insert(source, None);
        }
        self.previews.viewer.finish_thumbnail();
    }

    fn picture_window(&mut self, ctx: &egui::Context) {
        let Some(picture) = &self.picture else {
            return;
        };
        let max = ctx.content_rect().size() - egui::vec2(92.0, 142.0);
        let original = picture.texture.size_vec2() / ctx.pixels_per_point();
        let scale = (max.x / original.x).min(max.y / original.y).min(1.0);
        let size = original * scale;
        let popup = egui::Modal::new(egui::Id::new("picture-preview"))
            .backdrop_color(Color32::from_black_alpha(117))
            .frame(Frame::new().fill(theme::paper()).corner_radius(14).inner_margin(12))
            .show(ctx, |ui| {
                ui.set_width(size.x.max(190.0));
                let header = ui.horizontal(|ui| {
                    ui.add_sized(
                        [ui.available_width() - 66.0, 30.0],
                        egui::Label::new(heading(&picture.name, 14.0)).truncate(),
                    );
                    ui.button("关闭").clicked()
                });
                ui.add_space(5.0);
                ui.vertical_centered(|ui| {
                    ui.add(
                        egui::Image::new(&picture.texture)
                            .fit_to_exact_size(size)
                            .corner_radius(7),
                    );
                });
                header.inner
            });
        if popup.inner || popup.should_close() {
            self.picture = None;
        }
    }

    fn rename_window(&mut self, ctx: &egui::Context) {
        if self.execution_lock.is_none() {
            self.rename = None;
        }
        let Some((task, focus)) = self.rename.as_mut() else {
            return;
        };
        let dialog = egui::Modal::new(egui::Id::new("rename-task"))
            .backdrop_color(Color32::from_black_alpha(88))
            .frame(Frame::new().fill(theme::paper()).corner_radius(14).inner_margin(20))
            .show(ctx, |ui| {
                ui.set_width(350.0_f32.min(ctx.content_rect().width() - 60.0));
                ui.label(heading("重命名任务", 20.0));
                ui.add_space(8.0);
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut task.title)
                        .hint_text("任务名称")
                        .char_limit(96)
                        .desired_width(f32::INFINITY),
                );
                if std::mem::take(focus) {
                    edit.request_focus();
                }
                let enter = (edit.has_focus() || edit.lost_focus())
                    && ui.input(|input| input.key_pressed(egui::Key::Enter));
                ui.add_space(7.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let valid =
                        !task.title.trim().is_empty() && !task.title.chars().any(char::is_control);
                    let save = ui.add_enabled(valid, primary("保存名称", 86.0)).clicked()
                        || (valid && enter);
                    (save, ui.button("取消").clicked())
                })
                .inner
            });
        if dialog.inner.0 {
            let result = self.history.rename(task.id, &task.title);
            self.rename = None;
            match result {
                Ok(()) => self.refresh_tasks(),
                Err(err) => self.fail("重命名失败", err),
            }
        } else if dialog.inner.1 || dialog.should_close() {
            self.rename = None;
        }
    }
}

impl eframe::App for App {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.eval_batch = None;
        if let Err(err) = self.save_drafts() {
            eprintln!("无法保存草稿：{err:#}");
        }
        self.stop_speech();
        #[cfg(target_os = "macos")]
        self.calendar.set_enabled(false);
        if let Some(AttachmentImport {
            state:
                AttachmentImportState::Files {
                    cancel: Some(cancel),
                    ..
                }
                | AttachmentImportState::LocalVideo { cancel, .. },
            ..
        }) = &self.attachment_import
        {
            cancel.store(true, Ordering::Relaxed);
        }
    }

    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        self.chrome.clear_color()
    }

    fn update(&mut self, ctx: &egui::Context, window: &mut eframe::Frame) {
        self.poll_storage(ctx);
        self.poll_devices(ctx);
        let was_connected = self.shared_workspace.connected();
        self.shared_workspace.poll(
            ctx,
            &self.runtime,
            &self.root,
            self.page == Page::SharedWorkspace,
        );
        if self.page == Page::Devices && !was_connected && self.shared_workspace.connected() {
            self.page = Page::SharedWorkspace;
        } else if self.page == Page::SharedWorkspace && !self.shared_workspace.has_workspace() {
            self.page = Page::Devices;
        }
        self.poll_plugin_install(ctx);
        self.poll_ollama_selection(ctx);
        #[cfg(target_os = "macos")]
        self.calendar.poll(ctx, &self.runtime);
        #[cfg(target_os = "macos")]
        self.contacts.poll(ctx, &self.runtime);
        self.poll_job(ctx);
        let native_notices = self.notifications.is_some() && self.system_notifications.is_some();
        if let Some((link, title, body)) =
            self.shared_workspace
                .poll_native_notice(&self.runtime, ctx, native_notices)
            && ctx.input(|input| input.viewport().focused == Some(false))
            && !self
                .system_notifications
                .as_mut()
                .is_some_and(|system| system.show(SystemLink::Shared(link), title, Some(&body)))
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(
                egui::UserAttentionType::Informational,
            ));
        }
        if let Some(link) = self
            .system_notifications
            .as_ref()
            .and_then(DesktopNotifications::take_activation)
        {
            match link {
                SystemLink::Local(link) => self.open_system_notification(ctx, link),
                SystemLink::Shared(link) => {
                    if native_notices && self.shared_workspace.open_shared_notification(link) {
                        self.page = Page::SharedWorkspace;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    }
                }
            }
        }
        self.poll_speech(ctx);
        self.poll_reply_autoplay(ctx);
        self.receive_file_drops(ctx);
        self.poll_attachments(ctx);
        self.poll_library_save(ctx);
        self.poll_reminder_save(ctx);
        self.poll_shared_schedule_request(ctx);
        self.poll_history_branch(ctx);
        self.poll_knowledge_options(ctx);
        self.poll_knowledge_resolution(ctx);
        self.poll_queue_limit(ctx);
        self.poll_provider_maintenance(ctx);
        if self.picture.is_none()
            && self.rename.is_none()
            && self.conversation_nav.is_none()
            && self.backup_picker.is_none()
            && self.skill_link.is_none()
            && self.skill_preview.is_none()
            && self.skill_suggestion.is_none()
            && self.model_route_editor.is_none()
            && self.web_form_editor.is_none()
            && self.dictation.dialog.is_none()
        {
            if ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::N)) {
                self.new_task();
            }
            if self.can_open_conversation_nav()
                && ctx.input_mut(|input| {
                    input.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::K)
                })
            {
                self.open_conversation_nav(ctx, None);
            } else if ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::K)) {
                self.open_history();
                self.focus_composer = false;
                ctx.memory_mut(|memory| memory.request_focus(egui::Id::new(TASK_SEARCH)));
            }
        }
        if ctx.input(|input| input.viewport().close_requested()) {
            self.handle_window_close(ctx);
        } else {
            self.poll_schedules(ctx);
        }
        self.sidebar(ctx);
        if self.page != Page::Task {
            self.clear_intent();
        }
        let image_ocr = self.image_ocr_available();
        let patch_previews = self.patch_preview_enabled();
        let preview_visible = matches!(
            self.page,
            Page::Task | Page::Library | Page::ArtifactLibrary
        ) && self.task_panel == Some(TaskPanel::Previews);
        if preview_visible && self.prune_library_previews() {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        if preview_visible && self.previews.is_empty() {
            self.task_panel = None;
        }
        let shared_panel = self.page == Page::SharedWorkspace
            && self.shared_workspace.preview_open
            && !self.shared_workspace.previews.is_empty();
        let mut preview_panel = if shared_panel {
            Some(self.shared_workspace.previews.show(
                ctx,
                &mut self.markdown,
                self.chrome.tint(theme::canvas()),
                false,
                patch_previews,
            ))
        } else {
            (preview_visible && !self.previews.is_empty()).then(|| {
                self.previews.show(
                    ctx,
                    &mut self.markdown,
                    self.chrome.tint(theme::canvas()),
                    image_ocr,
                    patch_previews,
                )
            })
        };
        let (title, mut header_actions) = self.header(ctx, preview_panel.is_none());
        self.section_tabs(ctx);
        self.apply_preview_actions(ctx, window, &mut header_actions);
        if preview_panel.is_none() {
            self.task_details(ctx);
        }
        if let Some(output) = &mut preview_panel {
            if shared_panel {
                if output.hidden {
                    self.shared_workspace.preview_open = false;
                }
                if let Some(picture) = output.picture.take() {
                    self.picture = Some(picture);
                }
                if let Some(excerpt) = output.excerpt.take() {
                    self.shared_workspace.add_excerpt(excerpt);
                }
            } else {
                self.apply_preview_actions(ctx, window, output);
            }
        }
        if self.notice.is_some() || self.pending_save.is_some() || self.run_notice.is_some() {
            egui::TopBottomPanel::bottom("notice")
                .frame(Frame::new().fill(theme::tint()).inner_margin(10))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        if self.pending_save.is_some() && ui.button("重试保存").clicked() {
                            self.retry_pending_save();
                        }
                        if self.pending_save.is_some()
                            && ui.button("退出并保留上次保存的进度").clicked()
                        {
                            self.pending_save = None;
                            self.request_exit(ctx);
                        }
                        if let Some((message, is_error)) = &self.notice {
                            if ui.small_button("关闭提示").clicked() {
                                self.notice = None;
                            } else {
                                ui.label(RichText::new(message).color(if *is_error {
                                    theme::red()
                                } else {
                                    theme::accent()
                                }));
                            }
                        }
                        if let Some((link, label)) = self.run_notice {
                            if ui.button(label).clicked() {
                                self.open_saved_run(link.task, link.turn);
                                ctx.request_repaint();
                            } else if icon_button(ui, Icon::Close, "关闭任务提示", true, None)
                                .clicked()
                            {
                                self.run_notice = None;
                            }
                        }
                    });
                });
        }
        if self.page == Page::Task && !self.turns.is_empty() {
            self.composer_panel(ctx, window);
        }
        egui::CentralPanel::default()
            .frame(Frame::new().fill(theme::canvas()).inner_margin(18))
            .show(ctx, |ui| match self.page {
                Page::Task if self.turns.is_empty() => {
                    ui.with_layout(Layout::top_down(Align::Center), |ui| {
                        self.empty_state(ui, window)
                    });
                }
                Page::Task => {
                    if let Some((turn, index)) = self.thread(ui) {
                        self.save_video(window, turn, index);
                    }
                }
                Page::History => self.task_history(ui),
                Page::Models => self.models(ui),
                Page::Plugins => self.plugin_page(ui),
                Page::Devices => self.show_devices(ui),
                Page::SharedWorkspace => {
                    self.shared_workspace.show(
                        ui, &self.runtime, &self.root, self.filens.as_ref(), &mut self.markdown,
                    )
                }
                Page::Storage => self.storage(ui, window),
                Page::Schedules => self.show_schedules(ui),
                #[cfg(target_os = "macos")]
                Page::SystemCalendar => self.calendar.show(ui, &self.runtime),
                #[cfg(target_os = "macos")]
                Page::SystemContacts => self.contacts.show(ui, &self.runtime),
                Page::Notifications => self.show_notifications(ui),
                Page::Memories => self.show_memories(ui),
                Page::Knowledge => self.show_knowledge(ui),
                Page::ArtifactLibrary => self.show_artifact_library(ui),
                Page::Library => {
                    if let Some(picker) = self.show_library(ui) {
                        self.pick_library_input(window, picker);
                    }
                }
            });
        self.picture_window(ctx);
        self.rename_window(ctx);
        self.show_conversation_nav(ctx);
        self.skill_link_window(ctx);
        self.show_skill_suggestion(ctx);
        self.skill_preview_window(ctx);
        self.show_model_route_editor(ctx);
        self.show_form_template_editor(ctx);
        self.backup_picker_window(ctx);
        let writable = self.can_restore();
        if let Some(backup) = history_recovery::RestorePreview::show(&mut self.restore_preview, ctx, writable)
            && let Err(error) = self.restore_history(backup)
        {
            self.fail("无法恢复历史", error);
        }
        self.show_memory_editor(ctx);
        self.show_dictation_languages(ctx);
        #[cfg(any(windows, target_os = "macos"))]
        if !self.poll_attachment_text(ctx, window) {
            let can_show = self.picture.is_none()
                && self.rename.is_none()
                && self.conversation_nav.is_none()
                && self.memory_editor.is_none()
                && self.backup_picker.is_none()
                && self.skill_link.is_none()
                && self.skill_preview.is_none()
                && self.skill_suggestion.is_none()
                && self.model_route_editor.is_none()
                && self.dictation.dialog.is_none()
                && !egui::Popup::is_any_open(ctx);
            let placement = preview_panel.and_then(|output| output.document);
            let local_placement = placement.filter(|_| {
                can_show
                    && !shared_panel
                    && matches!(self.page, Page::Task | Page::Library | Page::ArtifactLibrary)
                    && self.task_panel == Some(TaskPanel::Previews)
            });
            self.previews.sync_webviews(ctx, window, local_placement);
            let shared_placement = placement.filter(|_| {
                can_show
                    && shared_panel
                    && self.page == Page::SharedWorkspace
                    && self.shared_workspace.preview_open
            });
            self.shared_workspace
                .previews
                .sync_webviews(ctx, window, shared_placement);
            let idle = self.page == Page::Task
                && self.picture.is_none()
                && self.rename.is_none()
                && self.memory_editor.is_none()
                && self.dictation.dialog.is_none()
                && !egui::Popup::is_any_open(ctx)
                && placement.is_none();
            self.poll_thumbnails(ctx, window, idle, local_placement.is_some());
        }
        if self.execution_lock.is_some() {
            match self.draft_recovery.poll(self.selected, &self.draft, &self.drafts) {
                Ok(Some(delay)) => ctx.request_repaint_after(delay),
                Ok(None) => {}
                Err(err) => {
                    self.fail("无法保存草稿", err);
                    ctx.request_repaint_after(Duration::from_secs(1));
                }
            }
        }
        self.chrome
            .update(ctx, title, self.picture.is_none() && self.rename.is_none());
    }
}

fn question_actions(
    ui: &mut Ui,
    id: egui::Id,
    question: &run::Question,
    ready: bool,
    writable: bool,
) -> (Option<run::Answer>, bool) {
    let artifact_review = question.review_artifacts.is_some();
    let review = !question.plan.is_empty() || artifact_review;
    let input = ui
        .add_enabled_ui(ready, |ui| {
            if review {
                for (step, text) in question.plan.iter().enumerate() {
                    ui.label(format!("{}. {text}", step + 1));
                }
                question_text(ui, id, "输入修改意见")
                    .map(|feedback| run::Answer::Review(run::PlanReview::Revise { feedback }))
            } else {
                question_input(ui, id, question)
            }
        })
        .inner;
    ui.horizontal(|ui| {
        let approve = review
            && ui
                .add_enabled(
                    ready,
                    egui::Button::new(if artifact_review {
                        "确认交付"
                    } else {
                        "确认并执行"
                    }),
                )
                .clicked();
        let label = if review {
            "要求调整"
        } else if !question.fields.is_empty() {
            "提交表单"
        } else {
            "回答并继续"
        };
        let send = ui
            .add_enabled(ready && input.is_some(), egui::Button::new(label))
            .clicked();
        let cancel = ui
            .add_enabled(writable, egui::Button::new("取消等待"))
            .clicked();
        let answer = if approve {
            Some(run::Answer::Review(run::PlanReview::Approve))
        } else {
            send.then_some(input).flatten()
        };
        (answer, cancel)
    })
    .inner
}

fn question_text(ui: &mut Ui, id: egui::Id, hint: &str) -> Option<String> {
    let mut text = ui
        .data(|data| data.get_temp::<String>(id))
        .unwrap_or_default();
    let edit = ui.add(
        egui::TextEdit::multiline(&mut text)
            .id_salt(id)
            .desired_rows(2)
            .desired_width(f32::INFINITY)
            .hint_text(hint),
    );
    if edit.changed() {
        ui.data_mut(|data| data.insert_temp(id, text.clone()));
    }
    (!text.trim().is_empty() && text.trim().len() <= run::MAX_PROMPT).then_some(text)
}

fn question_input(ui: &mut Ui, id: egui::Id, question: &run::Question) -> Option<run::Answer> {
    if !question.fields.is_empty() {
        return form_fields::input(ui, id, &question.fields).map(run::Answer::Form);
    }
    if question.options.is_empty() {
        return question_text(ui, id, "输入补充信息").map(run::Answer::Text);
    }
    if question.multi_select {
        let mut selected = ui
            .data(|data| data.get_temp::<Vec<usize>>(id))
            .unwrap_or_default();
        for (index, option) in question.options.iter().enumerate() {
            let mut checked = selected.contains(&index);
            if ui.checkbox(&mut checked, option).changed() {
                if checked {
                    selected.push(index);
                } else {
                    selected.retain(|&value| value != index);
                }
                ui.data_mut(|data| data.insert_temp(id, selected.clone()));
            }
        }
        let values: Vec<_> = question
            .options
            .iter()
            .enumerate()
            .filter(|(index, _)| selected.contains(index))
            .map(|(_, option)| option.clone())
            .collect();
        return (!values.is_empty()).then_some(run::Answer::Choices(values));
    }
    let mut index = ui.data(|data| data.get_temp::<usize>(id));
    for (candidate, option) in question.options.iter().enumerate() {
        if ui
            .radio_value(&mut index, Some(candidate), option)
            .changed()
        {
            ui.data_mut(|data| data.insert_temp(id, candidate));
        }
    }
    index
        .and_then(|index| question.options.get(index))
        .cloned()
        .map(run::Answer::Text)
}

#[cfg(any(windows, target_os = "macos"))]
fn document_needs_text(file: &Attachment) -> Option<&run::Document> {
    file.document
        .as_ref()
        .filter(|document| file.text().is_none() && document.format.has_source_locations())
}

fn import_files(
    paths: Vec<PathBuf>,
    slots: usize,
    mut remaining_bytes: usize,
    filens: Option<&plugins::Filens>,
    transcriber: Option<&Transcriber>,
    video_audio: bool,
    cancel: Option<&AtomicBool>,
) -> (Vec<Attachment>, Vec<String>) {
    let mut files = Vec::new();
    let mut errors = Vec::new();
    for path in paths {
        if cancel.is_some_and(|cancel| cancel.load(Ordering::Relaxed)) {
            break;
        }
        if files.len() >= slots {
            errors.push(format!("本次最多可再选 {slots} 个文件"));
            break;
        }
        let file = if video_audio && plugins::video::is_wav(&path) {
            std::fs::File::open(&path)
                .map_err(anyhow::Error::from)
                .and_then(|input| {
                    let name = path
                        .file_name()
                        .context("WAV 附件需要文件名")?
                        .to_string_lossy();
                    Attachment::from_wav(name.into_owned(), input)
                })
        } else if Transcriber::supports(&path) {
            transcriber
                .zip(cancel)
                .context("请在「插件」中启用音视频转录")
                .and_then(|(transcriber, cancel)| {
                    let name = path.with_extension("srt");
                    let name = name
                        .file_name()
                        .context("音视频附件需要文件名")?
                        .to_string_lossy();
                    Attachment::from_bytes(
                        name.into_owned(),
                        transcriber.transcribe(&path, cancel)?.into_bytes(),
                    )
                })
        } else {
            match (filens, plugins::Filens::format(&path)) {
                (Some(filens), Some(source)) => filens.import(&path, &source),
                (None, Some(_)) => {
                    Attachment::read(&path).context("可通过「插件」启用 filens 文档处理")
                }
                _ => Attachment::read(&path),
            }
        };
        match file {
            Ok(file) => {
                let Some(remaining) = remaining_bytes.checked_sub(file.storage_bytes()) else {
                    errors.push("知识库导入的正文和预览超过 80 MiB".into());
                    break;
                };
                remaining_bytes = remaining;
                files.push(file);
            }
            Err(err) => errors.push(format!("{}：{err:#}", path.display())),
        }
    }
    (files, errors)
}

fn narrow(ui: &mut Ui, max: f32, content: impl FnOnce(&mut Ui)) {
    let width = ui.available_width().min(max);
    ui.allocate_ui_with_layout([width, 0.0].into(), Layout::top_down(Align::Min), |ui| {
        ui.set_width(width);
        content(ui);
    });
}

enum Citation {
    Attachment(usize, usize),
    Library(local_search::Reference),
    Project(run::SnapshotCitation),
    WebPage(run::SnapshotCitation),
    Wiki(wiki::Reference),
    Memory(crate::store::MemoryRef),
    Conversation(ConversationReference),
}

fn render_markdown(
    ui: &mut Ui,
    cache: &mut egui_commonmark::CommonMarkCache,
    text: &str,
) -> Option<Citation> {
    render_markdown_link(ui, cache, text).map(|(citation, _)| citation)
}

fn render_markdown_link(
    ui: &mut Ui,
    cache: &mut egui_commonmark::CommonMarkCache,
    text: &str,
) -> Option<(Citation, String)> {
    if text.trim().is_empty() {
        return None;
    }
    if !text.contains("```") && !text.contains("~~~") {
        return markdown_prose(ui, cache, text);
    }
    let mut citation = None;
    let mut from = 0;
    let mut depth = 0;
    let mut fence = None;
    for (event, span) in Parser::new(text).into_offset_iter() {
        match event {
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(language))) if depth == 0 => {
                fence = Some((span.start, language, String::new()));
                depth += 1;
            }
            Event::Start(_) => depth += 1,
            Event::End(TagEnd::CodeBlock) => {
                if let Some((start, language, code)) = fence.take() {
                    citation = markdown_prose(ui, cache, &text[from..start]).or(citation);
                    let language = language.split_whitespace().next().unwrap_or("纯文本");
                    code_block(ui, language, &code);
                    from = span.end;
                }
                depth -= 1;
            }
            Event::End(_) => depth -= 1,
            Event::Text(chunk) => {
                if let Some((_, _, code)) = &mut fence {
                    code.push_str(&chunk);
                }
            }
            _ => {}
        }
    }
    markdown_prose(ui, cache, &text[from..]).or(citation)
}

fn markdown_prose(
    ui: &mut Ui,
    cache: &mut egui_commonmark::CommonMarkCache,
    text: &str,
) -> Option<(Citation, String)> {
    let text = text.trim_matches('\n');
    if text.is_empty() {
        return None;
    }
    if !text.contains(['\n', '*', '_', '#', '[', ']', '<', '>', '~', '`'])
        && !text.starts_with(['-', '+', ' '])
        && !text.as_bytes().first().is_some_and(u8::is_ascii_digit)
    {
        let mut layout = egui::text::LayoutJob::simple(
            text.into(),
            egui::FontId::proportional(BODY_SIZE),
            theme::ink(),
            ui.available_width(),
        );
        layout.sections[0].format.line_height = Some(22.5);
        ui.add(egui::Label::new(layout).wrap().selectable(true));
        return None;
    }
    ui.scope(|ui| {
        let styles = &mut ui.style_mut().text_styles;
        styles.insert(egui::TextStyle::Body, egui::FontId::proportional(BODY_SIZE));
        styles.insert(
            egui::TextStyle::Heading,
            egui::FontId::new(21.0, FontFamily::Name("heading".into())),
        );
        ui.spacing_mut().item_spacing.y = 8.0;
        let start = ui.ctx().output(|output| output.commands.len());
        egui_commonmark::CommonMarkViewer::new()
            .explicit_image_uri_scheme(true)
            .render_html_fn(Some(&|ui, html| {
                ui.label(html);
            }))
            .show(ui, cache, text);
        ui.ctx().output_mut(|output| {
            let mut citation = None;
            for index in (start..output.commands.len()).rev() {
                if let egui::OutputCommand::OpenUrl(link) = &output.commands[index]
                    && !url::Url::parse(&link.url)
                        .is_ok_and(|url| matches!(url.scheme(), "https" | "http"))
                {
                    citation = citation.or_else(|| {
                        run::attachment_citation(&link.url)
                            .map(|(index, line)| Citation::Attachment(index, line))
                            .or_else(|| {
                                local_search::Reference::parse(&link.url).map(Citation::Library)
                            })
                            .or_else(|| run::project_citation(&link.url).map(Citation::Project))
                            .or_else(|| wiki::Reference::parse(&link.url).map(Citation::Wiki))
                            .or_else(|| run::web_citation(&link.url).map(Citation::WebPage))
                            .or_else(|| {
                                crate::store::MemoryRef::parse(&link.url).map(Citation::Memory)
                            })
                            .or_else(|| {
                                ConversationReference::parse(&link.url).map(Citation::Conversation)
                            })
                            .map(|citation| (citation, link.url.clone()))
                    });
                    output.commands.remove(index);
                }
            }
            citation
        })
    })
    .inner
}

fn code_block(ui: &mut Ui, language: &str, code: &str) {
    ui.add_space(3.0);
    Frame::new()
        .fill(theme::surface())
        .stroke(Stroke::new(1.0, theme::line()))
        .corner_radius(9)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            Frame::new()
                .inner_margin(egui::Margin::symmetric(12, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(language)
                                    .monospace()
                                    .size(DETAIL_SIZE)
                                    .color(theme::muted()),
                            )
                            .truncate(),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if quiet_action(ui, "复制代码").clicked() {
                                ui.ctx().copy_text(code.to_owned());
                            }
                        });
                    });
                });
            ui.separator();
            Frame::new()
                .inner_margin(egui::Margin::symmetric(12, 7))
                .show(ui, |ui| {
                    egui::ScrollArea::both()
                        .max_height(250.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            let mut layout = egui::text::LayoutJob::simple(
                                code.trim_end_matches('\n').into(),
                                egui::FontId::monospace(CODE_SIZE),
                                theme::ink(),
                                f32::INFINITY,
                            );
                            layout.sections[0].format.line_height = Some(18.0);
                            ui.add(
                                egui::Label::new(layout)
                                    .wrap_mode(egui::TextWrapMode::Extend)
                                    .selectable(true),
                            );
                        });
                });
        });
    ui.add_space(4.0);
}

fn quote_table(ui: &mut Ui, comparison: &quote::Comparison) {
    if let Some(acceptance) = &comparison.acceptance {
        ui.label(
            RichText::new(acceptance.summary())
                .color(theme::muted())
                .size(DETAIL_SIZE),
        );
    }
    ui.label(
        RichText::new("点击料号或报价查看对应原文行。")
            .color(theme::muted())
            .size(DETAIL_SIZE),
    );
    ui.add_space(6.0);
    egui::Grid::new("quote-comparison")
        .spacing([10.0, 5.0])
        .striped(true)
        .show(ui, |ui| {
            ui.label(heading("料号", CONTROL_SIZE));
            ui.label(heading("字段", CONTROL_SIZE));
            for (side, source) in comparison.sources.iter().enumerate() {
                let name = format!("{}  {}", side + 1, source.name);
                ui.add_sized(
                    [150.0, 24.0],
                    egui::Label::new(heading(&name, CONTROL_SIZE)).truncate(),
                )
                .on_hover_text(&name);
            }
            ui.label(heading("结果", CONTROL_SIZE));
            ui.end_row();
            for row in &comparison.rows {
                for (index, (field, pair)) in quote::FIELDS.into_iter().zip(&row.fields).enumerate()
                {
                    let part = if index == 0 { row.part.as_str() } else { "" };
                    ui.add_sized(
                        [92.0, 24.0],
                        egui::Label::new(heading(part, CONTROL_SIZE)).truncate(),
                    )
                    .on_hover_text(part);
                    ui.label(RichText::new(field).size(CONTROL_SIZE));
                    for (reference, source) in pair.iter().zip(&comparison.sources) {
                        if let Some(reference) = reference {
                            let button = egui::Button::new(
                                RichText::new(&reference.value)
                                    .size(CONTROL_SIZE)
                                    .color(theme::accent())
                                    .underline(),
                            )
                            .truncate()
                            .frame_when_inactive(false);
                            let response = ui.add_sized([150.0, 24.0], button).on_hover_text(
                                format!("{}，第 {} 行", reference.value, reference.line),
                            );
                            egui::Popup::from_toggle_button_response(&response).show(|ui| {
                                ui.set_width(320.0);
                                ui.label(heading(&source.name, CONTROL_SIZE));
                                ui.label(
                                    RichText::new(format!("第 {} 行", reference.line))
                                        .color(theme::muted())
                                        .size(DETAIL_SIZE),
                                );
                                if let Some(original) = source.lines.get(&reference.line) {
                                    preview_text(ui, original);
                                }
                            });
                        } else {
                            ui.label(
                                RichText::new(quote::MISSING)
                                    .size(CONTROL_SIZE)
                                    .color(theme::muted()),
                            );
                        }
                    }
                    let status = quote::status(pair);
                    let color = if status == "有差异" { theme::red() } else { theme::muted() };
                    ui.label(RichText::new(status).size(CONTROL_SIZE).color(color));
                    ui.end_row();
                }
            }
        });
}

fn tool_reply_offset(reply: &str, start: usize, offset: Option<usize>) -> usize {
    offset
        .filter(|&offset| offset >= start && reply.is_char_boundary(offset))
        .unwrap_or(reply.len())
}

fn tool_groups<'a>(
    reply: &'a str,
    activities: &'a [run::Activity],
) -> impl Iterator<Item = (usize, std::ops::Range<usize>, usize)> + 'a {
    let mut offset = 0;
    run::tool_groups(activities).map(move |(rows, count)| {
        offset = tool_reply_offset(reply, offset, activities[rows.start].reply_offset);
        (offset, rows, count)
    })
}

fn read_attachment_index(activity: &run::Activity, attachments: &[String]) -> Option<usize> {
    let ActivityKind::Tool {
        ok: true,
        title,
        preview: Some(ToolPreview::Text(_)),
    } = &activity.kind
    else {
        return None;
    };
    if let Some(index) = activity.attachment_read {
        return attachments.get(index).map(|_| index);
    }
    let name = title.strip_prefix("读取 ")?;
    let mut matches = attachments
        .iter()
        .enumerate()
        .filter(|(_, file)| *file == name);
    let (index, _) = matches.next()?;
    matches.next().is_none().then_some(index)
}

fn show_tool_group(
    ui: &mut Ui,
    id: impl std::hash::Hash,
    count: usize,
    show: impl FnOnce(&mut Ui),
) {
    if count == 1 {
        show(ui);
    } else {
        disclosure(ui, id, &format!("读取资料 · {count} 次"), true, show);
    }
}

fn reply_window_focused(ctx: &egui::Context) -> bool {
    ctx.input(|input| {
        input.viewport().focused != Some(false) && input.viewport().minimized != Some(true)
    })
}

fn disclosure(
    ui: &mut Ui,
    id: impl std::hash::Hash,
    title: &str,
    ok: bool,
    show: impl FnOnce(&mut Ui),
) {
    let text = if ok {
        title.to_owned()
    } else {
        format!("{title} · 失败")
    };
    ui.scope(|ui| {
        ui.visuals_mut().widgets.inactive.weak_bg_fill = theme::surface();
        ui.spacing_mut().button_padding.x = 9.0;
        ui.spacing_mut().interact_size.y = 28.0;
        let label = RichText::new(text)
            .size(DETAIL_SIZE)
            .color(if ok { theme::muted() } else { theme::red() });
        egui::CollapsingHeader::new(disclosure_title(ui, label))
            .id_salt(id)
            .show_background(true)
            .icon(|ui, openness, response| {
                let point = response.rect.center();
                let rotation =
                    egui::emath::Rot2::from_angle(openness * std::f32::consts::FRAC_PI_2);
                let chevron = [
                    egui::vec2(-2.0, -3.5),
                    egui::vec2(1.5, 0.0),
                    egui::vec2(-2.0, 3.5),
                ]
                .map(|offset| point + rotation * offset);
                ui.painter()
                    .add(egui::Shape::line(chevron.to_vec(), Stroke::new(1.3, theme::muted())));
            })
            .show(ui, |ui| {
                ui.add_space(3.0);
                show(ui);
                ui.add_space(4.0);
            });
    });
}

fn disclosure_title(ui: &Ui, label: RichText) -> std::sync::Arc<egui::Galley> {
    let width =
        (ui.available_width() - ui.spacing().indent - ui.spacing().button_padding.x).max(1.0);
    egui::WidgetText::from(label).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        width,
        egui::TextStyle::Button,
    )
}

fn preview_artifact(ui: &mut Ui, artifact: &Artifact) {
    if lut::file_content(artifact).is_none()
        && artifact.analysis_report_source().is_none()
        && !matches!(
            artifact.document,
            Some(
                run::ArtifactDocument::Docx
                    | run::ArtifactDocument::Xlsx
                    | run::ArtifactDocument::Pptx
            )
        )
    {
        preview_text(ui, &artifact.content);
    }
}

fn preview_text(ui: &mut Ui, text: &str) {
    Frame::new()
        .fill(theme::surface())
        .corner_radius(8)
        .inner_margin(10)
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .max_height(180.0)
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(RichText::new(text).size(DETAIL_SIZE))
                            .wrap()
                            .selectable(true),
                    );
                });
        });
}

fn load_preview(
    ctx: &egui::Context,
    history: &History,
    cache: &mut BTreeMap<(i64, usize), egui::TextureHandle>,
    key: (i64, usize),
) -> Result<egui::TextureHandle> {
    if let Some(image) = cache.get(&key) {
        return Ok(image.clone());
    }
    let texture = image_texture(
        ctx,
        &format!("image-{}-{}", key.0, key.1),
        &history.image(key.0, key.1)?,
        1200,
    )?;
    // ponytail: keep a small per-thread texture cache. Use an LRU if users routinely
    // keep many previews open within a single task.
    if cache.len() == 12 {
        cache.pop_first();
    }
    cache.insert(key, texture.clone());
    Ok(texture)
}

fn web_snapshot(record: &Record, index: usize) -> Result<(&str, Vec<u8>)> {
    let activity = record
        .turn
        .activities
        .get(index)
        .context("找不到网页截图")?;
    let ActivityKind::Tool {
        preview: Some(ToolPreview::WebSnapshot { title, jpeg, .. }),
        ..
    } = &activity.kind
    else {
        anyhow::bail!("找不到网页截图");
    };
    Ok((title, web_query::decode_screenshot(jpeg)?))
}

fn image_texture(
    ctx: &egui::Context,
    name: &str,
    bytes: &[u8],
    limit: u32,
) -> Result<egui::TextureHandle> {
    let image = run::decode_image(bytes)?;
    Ok(bitmap_texture(ctx, name, image, limit))
}

fn bitmap_texture(
    ctx: &egui::Context,
    name: &str,
    image: image::DynamicImage,
    limit: u32,
) -> egui::TextureHandle {
    let limit = ctx
        .input(|input| input.max_texture_side)
        .min(limit as usize) as u32;
    let image = if image.width() > limit || image.height() > limit {
        image.thumbnail(limit, limit)
    } else {
        image
    }
    .into_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
    ctx.load_texture(name, color, egui::TextureOptions::LINEAR)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Json, Router, extract::State, routing::post};

    #[test]
    #[cfg(any(windows, target_os = "macos"))]
    fn reply_autoplay_only_consumes_the_new_visible_completed_reply() -> Result<()> {
        let root = tempfile::tempdir()?;
        let plugin = root.path().join("plugins/reply-autoplay");
        fs::create_dir_all(&plugin)?;
        fs::write(
            plugin.join("reply-autoplay.toml"),
            include_str!("../../../examples/reply-autoplay/reply-autoplay.toml"),
        )?;
        let mut app = App::open(root.path().into())?;
        let old: run::Turn = serde_json::from_value(serde_json::json!({
            "prompt":"旧任务", "model":"local", "reply":"旧回复",
            "attachments":[], "artifacts":[], "activities":[], "status":"Complete"
        }))?;
        let (task, _) = app.history.begin(None, old.clone(), &[])?;
        let mut next = old;
        next.status = RunStatus::Running;
        next.reply = "草稿".into();
        let (_, record) = app.history.begin(Some(task), next, &[])?;
        app.select_task(Some(task), true);
        let link = RunLink { task, turn: record.id };
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            assert!(app.autoplays_reply());
            assert!(app.take_autoplay_reply(ctx).is_none());
            app.arm_reply_autoplay(ctx, link);
            assert!(app.take_autoplay_reply(ctx).is_none());
            let turn = &mut app.turns.last_mut().unwrap().turn;
            turn.status = RunStatus::Complete;
            turn.reply = "已保存的回复".into();
            assert_eq!(app.take_autoplay_reply(ctx), Some((link, "已保存的回复".into())));
            assert!(app.take_autoplay_reply(ctx).is_none());
            app.arm_reply_autoplay(ctx, link);
            app.page = Page::History;
            assert!(app.take_autoplay_reply(ctx).is_none());
            app.page = Page::Task;
            assert!(app.take_autoplay_reply(ctx).is_none());
            app.reply_autoplay.as_mut().unwrap().autoplay = false;
            app.arm_reply_autoplay(ctx, link);
            assert!(app.take_autoplay_reply(ctx).is_none());
        });
        Ok(())
    }

    #[test]
    fn desktop_background_minimizes_on_close_and_allows_explicit_exit() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let plugin = directory.path().join("plugins/desktop-background");
        fs::create_dir_all(&plugin)?;
        fs::write(
            plugin.join("desktop-background.toml"),
            include_str!("../../../examples/desktop-background/desktop-background.toml"),
        )?;
        let mut app = App::open(directory.path().into())?;
        assert!(app.desktop_background);
        let ctx = egui::Context::default();
        let minimized = ctx.run(Default::default(), |ctx| app.handle_window_close(ctx));
        let commands = &minimized.viewport_output[&egui::ViewportId::ROOT].commands;
        assert!(
            commands
                .iter()
                .any(|command| matches!(command, egui::ViewportCommand::CancelClose))
        );
        assert!(
            commands
                .iter()
                .any(|command| matches!(command, egui::ViewportCommand::Minimized(true)))
        );
        assert!(!app.exit_requested);

        let requested = ctx.run(Default::default(), |ctx| app.request_exit(ctx));
        assert!(
            requested.viewport_output[&egui::ViewportId::ROOT]
                .commands
                .iter()
                .any(|command| matches!(command, egui::ViewportCommand::Close))
        );
        let closing = ctx.run(Default::default(), |ctx| app.handle_window_close(ctx));
        assert!(closing.viewport_output[&egui::ViewportId::ROOT].commands.is_empty());
        Ok(())
    }

    #[test]
    #[ignore = "set MOCON_TRANSCRIPTION_CASE to a configured media case directory"]
    fn installed_transcriber_imports_audio_and_video() -> Result<()> {
        let root = PathBuf::from(
            std::env::var_os("MOCON_TRANSCRIPTION_CASE")
                .context("请设置 MOCON_TRANSCRIPTION_CASE")?,
        );
        let installed = plugins::load(&root.join("plugins"));
        assert!(installed.errors.is_empty(), "{:?}", installed.errors);
        let cancel = AtomicBool::new(false);
        let transcriber = installed
            .transcriber
            .as_ref()
            .context("音视频转录插件未加载")?;
        let (files, errors) = import_files(
            vec![root.join("jfk.wav"), root.join("speech-video.mp4")],
            2,
            usize::MAX,
            None,
            Some(transcriber),
            false,
            Some(&cancel),
        );
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(
            files
                .iter()
                .map(|file| file.name.as_str())
                .collect::<Vec<_>>(),
            ["jfk.srt", "speech-video.srt"]
        );
        for file in files {
            let subtitles = file.text().context("转录附件没有正文")?;
            assert!(subtitles.contains(" --> "));
            assert!(
                subtitles
                    .to_ascii_lowercase()
                    .contains("ask not what your country")
            );
            println!("{}\n{}", file.name, subtitles);
        }
        cancel.store(true, Ordering::Relaxed);
        assert!(
            transcriber
                .transcribe(&root.join("jfk.wav"), &cancel)
                .unwrap_err()
                .to_string()
                .contains("已停止")
        );

        let profile = tempfile::tempdir()?;
        let video_plugin = profile.path().join("plugins/local-video");
        fs::create_dir_all(&video_plugin)?;
        fs::write(
            video_plugin.join("plugin.toml"),
            include_str!("../../../plugins/local-video/plugin.toml"),
        )?;
        let video = root.join("speech-video.mp4").canonicalize()?;
        let mut app = App::open(profile.path().into())?;
        app.transcriber = Some(transcriber.clone());
        app.draft.text = local_video::Kind::Transcription.draft(&video, None)?;
        let ctx = egui::Context::default();
        app.start(&ctx);
        let deadline = Instant::now() + Duration::from_secs(30);
        while app.attachment_import.is_some() && Instant::now() < deadline {
            app.poll_attachments(&ctx);
            std::thread::sleep(Duration::from_millis(15));
        }
        assert!(
            app.attachment_import.is_none() && !app.previews.is_empty(),
            "{:?}",
            app.notice
        );
        let saved = app.turns.last().context("未保存转录字幕任务")?.id;
        drop(app);
        let app = App::open(profile.path().into())?;
        let record = app.history.turn(saved)?;
        let artifact = &record.turn.artifacts[0];
        assert_eq!(artifact.name, "video-transcription.srt");
        assert!(
            artifact
                .content
                .to_ascii_lowercase()
                .contains("ask not what your country")
        );
        assert!(local_video::is_local_run(&record.turn));
        Ok(())
    }
    use serde_json::{Value, json};

    #[test]
    fn desktop_native_files_require_workflow_and_remain_readable_after_uninstall() -> Result<()> {
        let root = tempfile::tempdir()?;
        let mut app = App::open(root.path().into())?;
        assert!(app.gateway.is_none());
        let prompt = "请帮我生成一个暖色调 LUT 滤镜！";
        app.draft.text = prompt.into();
        let ctx = egui::Context::default();
        assert!(app.native_file_instruction().is_none());
        assert_eq!(
            app.resolve_workflow().err().unwrap().to_string(),
            "请安装或启用「生成 LUT」工作流"
        );
        fs::write(root.path().join("plugin-sources.toml"), "sources = []")?;
        for id in ["lut", "calendar-event", "cad-plate", "pcb-board"] {
            let listing = market::CATEGORIES
                .iter()
                .flat_map(|(_, listings)| listings.iter())
                .find(|listing| listing.id == id)
                .unwrap();
            assert!(matches!(
                app.runtime
                    .block_on(market::install(root.path(), listing))?,
                market::Delivery::Bundled
            ));
        }
        app.reload_plugins();
        app.draft.generic = true;
        app.start(&ctx);
        assert_eq!(app.draft.text, prompt);
        assert!(app.turns.is_empty());

        app.draft.generic = false;
        app.start(&ctx);
        assert!(app.draft.text.is_empty());
        let record = app.history.turn(app.turns[0].id)?;
        let lut = record.id;
        assert_eq!(record.turn.prompt, prompt);
        assert_eq!(record.turn.workflow_id.as_deref(), Some("lut"));
        assert!(matches!(record.turn.status, RunStatus::Complete));
        let artifact = &record.turn.artifacts[0];
        assert_eq!(artifact.name, "mocon-warm.cube");
        assert_eq!(artifact.content.lines().nth(1), Some("LUT_3D_SIZE 17"));
        let prompt = "请创建日程文件：2026-12-07 15:30，时区 Asia/Shanghai，持续45分钟，现场评审";
        app.draft.text = prompt.into();
        app.start(&ctx);
        assert!(app.draft.text.is_empty());
        let record = app.history.turn(app.turns[1].id)?;
        assert_eq!(record.turn.prompt, prompt);
        assert_eq!(record.turn.workflow_id.as_deref(), Some("calendar-event"));
        assert!(matches!(record.turn.status, RunStatus::Complete));
        let artifact = &record.turn.artifacts[0];
        assert_eq!(artifact.name, "mocon-event.ics");
        assert!(artifact.content.contains("DTSTART:20261207T073000Z"));
        let calendar = record.id;

        let prompt = "请帮我生成矩形板 DXF：120×80 mm，四角圆角半径 6 mm，四角孔直径 5 mm，孔中心距边 10 mm，矩形开窗 18×9 mm，开窗距左边 31.5 mm，开窗距下边 14.75 mm";
        app.draft.text = prompt.into();
        app.draft.workflow = None;
        app.start(&ctx);
        assert!(app.draft.text.is_empty());
        let record = app.history.turn(app.turns[2].id)?;
        assert_eq!(record.turn.prompt, prompt);
        assert_eq!(record.turn.workflow_id.as_deref(), Some("cad-plate"));
        assert!(matches!(record.turn.status, RunStatus::Complete));
        let artifact = &record.turn.artifacts[0];
        assert_eq!(artifact.name, "mocon-plate.dxf");
        assert_eq!(artifact.content.matches("0\r\nCIRCLE\r\n").count(), 4);
        assert!(artifact.content.contains("8\r\nCUTOUTS\r\n"));
        let cad = record.id;

        let prompt = "生成 KiCad 板框：96.125×60 mm，板厚 1.2 mm，圆角半径 6 mm，四角孔直径 3.2 mm，孔中心距相邻边 6.1 mm，矩形开窗 18×9 mm，开窗距左边 31.5 mm，开窗距下边 14.75 mm";
        app.draft.text = prompt.into();
        app.draft.workflow = None;
        app.start(&ctx);
        assert!(app.draft.text.is_empty());
        let record = app.history.turn(app.turns[3].id)?;
        assert_eq!(record.turn.prompt, prompt);
        assert_eq!(record.turn.workflow_id.as_deref(), Some("pcb-board"));
        assert!(matches!(record.turn.status, RunStatus::Complete));
        let artifact = &record.turn.artifacts[0];
        assert_eq!(artifact.name, "mocon-board.kicad_pcb");
        assert_eq!(artifact.content.matches("np_thru_hole circle").count(), 4);
        assert_eq!(artifact.content.matches("(gr_arc ").count(), 4);

        for id in ["lut", "calendar-event", "cad-plate", "pcb-board"] {
            fs::rename(root.path().join("plugins").join(id), root.path().join(id))?;
        }
        app.reload_plugins();
        assert!(app.workflows.is_empty());
        assert!(app.open_preview(&ctx, PreviewSource::Artifact(lut, 0)));
        assert!(app.open_preview(&ctx, PreviewSource::Artifact(calendar, 0)));
        assert!(app.open_preview(&ctx, PreviewSource::Artifact(cad, 0)));
        assert!(app.open_preview(&ctx, PreviewSource::Artifact(record.id, 0)));
        Ok(())
    }

    #[test]
    fn desktop_builds_an_offline_knowledge_site_from_the_original_request() -> Result<()> {
        let root = tempfile::tempdir()?;
        let plugin = root.path().join("plugins/library-site");
        fs::create_dir_all(&plugin)?;
        fs::write(
            plugin.join("plugin.toml"),
            include_str!("../../../plugins/library-site/plugin.toml"),
        )?;
        let mut app = App::open(root.path().into())?;
        assert!(app.gateway.is_none());
        let prompt = "  请用附件创建名为「设备验收」的知识库网页。  ";
        let note = "SP-42\n复检时间为周五。";
        let html_text = "样件备注</script><b>原文标记</b>";
        app.draft.text = "创建知识库网页".into();
        app.draft.attachments = vec![
            Attachment::from_bytes("计划.md".into(), note.as_bytes().to_vec())?,
            Attachment::from_bytes("备注.txt".into(), html_text.as_bytes().to_vec())?,
        ];
        let ctx = egui::Context::default();
        app.start(&ctx);
        assert!(app.turns.is_empty());
        assert!(
            app.notice
                .as_ref()
                .is_some_and(|(text, _)| text.contains("网页标题"))
        );
        app.draft.text = prompt.into();
        app.start(&ctx);
        assert!(app.draft.text.is_empty());
        let record = app.history.turn(app.turns[0].id)?;
        assert_eq!(record.turn.prompt, prompt);
        assert_eq!(record.turn.workflow_id.as_deref(), Some("library-site"));
        assert!(matches!(record.turn.status, RunStatus::Complete));
        fs::rename(plugin, root.path().join("removed-library-site"))?;
        app.reload_plugins();
        assert!(app.open_preview(&ctx, PreviewSource::Artifact(record.id, 0)));
        let artifact = &record.turn.artifacts[0];
        let title = plugins::library_site::file_title(artifact).context("缺少知识库网页")?;
        assert_eq!(title, "设备验收");
        let html =
            plugins::library_site::file_html(title, &record.turn.attachments, |index, name| {
                app.history.text_attachment(record.id, index, name)
            })?;
        assert!(html.contains(r#"["计划.md","SP-42\n复检时间为周五。"]"#));
        assert!(html.contains(r#"样件备注\u003c/script>\u003cb>"#));
        assert!(!html.contains(html_text));
        Ok(())
    }

    #[test]
    fn desktop_folder_site_keeps_all_sources_in_history() -> Result<()> {
        let root = tempfile::tempdir()?;
        let plugin = root.path().join("plugins/library-site");
        fs::create_dir_all(&plugin)?;
        fs::write(
            plugin.join("plugin.toml"),
            include_str!("../../../plugins/library-site/plugin.toml"),
        )?;
        let folder = root.path().join("资料 文件夹");
        for year in ["2025", "2026"] {
            fs::create_dir_all(folder.join(year))?;
            fs::write(
                folder.join(year).join("复检.md"),
                format!("计划\nSP-42 {year}"),
            )?;
        }
        for index in 0..48 {
            fs::write(folder.join(format!("资料-{index:02}.txt")), "值班记录")?;
        }
        let invalid = folder.join("资料-47.txt");
        fs::write(&invalid, [0xff])?;
        let mut app = App::open(root.path().into())?;
        assert!(app.gateway.is_none());
        let ctx = egui::Context::default();
        let prompt = library_site::folder_prompt(&folder, "设备验收")?;
        let wait = |app: &mut App| {
            let deadline = Instant::now() + Duration::from_secs(10);
            while app.attachment_import.is_some() && Instant::now() < deadline {
                app.poll_attachments(&ctx);
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(app.attachment_import.is_none());
        };
        app.draft.text = prompt.clone();
        app.start(&ctx);
        wait(&mut app);
        assert!(app.turns.is_empty());
        assert!(
            app.notice
                .as_ref()
                .is_some_and(|(message, _)| message.contains("资料-47.txt"))
        );

        fs::write(invalid, "值班记录")?;
        app.start(&ctx);
        app.draft.text = "继续写一份验收报告".into();
        wait(&mut app);
        assert_eq!(app.draft.text, "继续写一份验收报告");
        let record = app.turns.last().context("未保存知识库网页")?;
        assert_eq!(record.turn.prompt, prompt);
        assert_eq!(record.turn.workflow_id.as_deref(), Some("library-site"));
        assert!(record.turn.model.is_empty());
        let id = record.id;
        drop(app);

        fs::rename(folder, root.path().join("已移走的资料"))?;
        fs::rename(plugin, root.path().join("已卸载的网页插件"))?;
        let app = App::open(root.path().into())?;
        let record = app.history.turn(id)?;
        assert_eq!(record.turn.attachments.len(), 50);
        let title =
            library_site::file_title(&record.turn.artifacts[0]).context("未保存网页标题")?;
        let html = library_site::file_html(title, &record.turn.attachments, |index, name| {
            app.history.text_attachment(id, index, name)
        })?;
        assert!(html.contains(r#"["2025/复检.md","计划\nSP-42 2025"]"#));
        assert!(html.contains(r#"["2026/复检.md","计划\nSP-42 2026"]"#));
        assert!(html.contains(r#"["资料-47.txt","值班记录"]"#));
        if let Some(path) = std::env::var_os("MOCON_FOLDER_SITE_TEST_EXPORT") {
            std::io::Write::write_all(&mut fs::File::create_new(path)?, html.as_bytes())?;
        }
        Ok(())
    }

    #[test]
    fn desktop_replaces_word_text_in_a_copy_after_disambiguation() -> Result<()> {
        use std::io::{Cursor, Read};

        let root = tempfile::tempdir()?;
        let plugin = root.path().join("plugins/word-replace");
        fs::create_dir_all(&plugin)?;
        fs::write(
            plugin.join("plugin.toml"),
            include_str!("../../../plugins/word-replace/plugin.toml"),
        )?;
        let original = plugins::word_report::build(
            "# 验收\n\n阶段 **初**稿\n\n前次：终稿\n\n客户：{{客户}}\n\n| 状态 | 部门 |\n| --- | --- |\n| 初稿 | 部门待定 |",
            |_| anyhow::bail!("文档不含图片"),
        )?;
        let path = root.path().join("验收.docx");
        fs::write(&path, &original)?;
        let mut app = App::open(root.path().into())?;
        assert!(app.gateway.is_none() && app.filens.is_none());
        app.draft.workflow = Some("word-replace".into());
        let ctx = egui::Context::default();
        app.import_attachments(vec![path.clone()], ImportTarget::Draft(None));
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.attachment_import.is_some() && Instant::now() < deadline {
            app.poll_attachments(&ctx);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(app.draft.attachments.len(), 1);
        let ambiguous = "请把「初稿」改为「终稿」";
        app.draft.text = ambiguous.into();
        app.start(&ctx);
        assert!(app.turns.is_empty());
        assert_eq!(app.draft.text, ambiguous);
        assert!(
            app.notice
                .as_ref()
                .is_some_and(|(text, _)| text.contains("匹配到多处"))
        );

        for (instruction, message) in [
            ("把所有「初稿」改为「终稿」；把所有「稿」改为「项」", "重叠"),
            (
                "把所有「初稿」改为「终稿」；把「未填项目」改为「已填」",
                "未填项目",
            ),
        ] {
            app.draft.text = instruction.into();
            app.start(&ctx);
            assert!(app.turns.is_empty());
            assert_eq!(app.draft.text, instruction);
            assert_eq!(app.draft.attachments.len(), 1);
            assert!(
                app.notice
                    .as_ref()
                    .is_some_and(|(text, _)| text.contains(message))
            );
        }

        let prompt = "请把正文里的所有「初稿」改为「终稿 & 审阅」；把「终稿」改为「归档」；把「部门待定」改为「质量组，验收」。";
        app.draft.text = prompt.into();
        app.start(&ctx);
        assert!(app.draft.attachments.is_empty());
        let record = app.history.turn(app.turns[0].id)?;
        assert_eq!(record.turn.prompt, prompt);
        assert!(record.turn.reply.contains("已替换 4 处"));
        assert!(matches!(record.turn.status, RunStatus::Complete));
        let artifact = &record.turn.artifacts[0];
        assert_eq!(artifact.name, "mocon-edited.docx");

        let task = app.selected.context("未打开 Word 任务")?;
        let continuation = "请在上一版上：把所有「终稿 & 审阅」改为「交付版」";
        app.draft.workflow = None;
        app.draft.text = continuation.into();
        app.start(&ctx);
        assert_eq!(app.selected, Some(task));
        assert!(app.draft.text.is_empty() && app.draft.attachments.is_empty());
        let next = app.history.turn(app.turns[1].id)?;
        assert_eq!(next.turn.prompt, continuation);
        assert_eq!(next.turn.workflow_id.as_deref(), Some("word-replace"));

        let fill = "在上一版上：填写 Word 模板：把「客户」填为「青墨」";
        app.draft.text = fill.into();
        app.start(&ctx);
        let filled = app.history.turn(app.turns[2].id)?;
        assert_eq!(filled.turn.prompt, fill);
        assert_eq!(filled.turn.artifacts[0].name, "mocon-filled.docx");

        app.select_task(None, false);
        app.draft.text = continuation.into();
        app.start(&ctx);
        assert!(app.selected.is_none() && app.turns.is_empty());
        assert_eq!(app.draft.text, continuation);
        assert!(
            app.notice
                .as_ref()
                .unwrap()
                .0
                .contains("请打开交付了上一版")
        );

        fs::rename(plugin, root.path().join("removed-word-replace"))?;
        app.reload_plugins();
        assert!(app.workflows.is_empty());
        app.select_task(Some(task), false);
        assert!(app.open_preview(&ctx, PreviewSource::Artifact(record.id, 0)));
        let edited = artifact
            .document(
                |index| app.history.document(record.id, index),
                |_| anyhow::bail!("文档不含图片"),
            )?
            .context("缺少 Word 副本")?;
        let mut updated = zip::ZipArchive::new(Cursor::new(edited.bytes))?;
        let mut source = zip::ZipArchive::new(Cursor::new(&original))?;
        let mut before = String::new();
        source
            .by_name("word/document.xml")?
            .read_to_string(&mut before)?;
        assert!(before.contains(">初</w:t>") && before.contains(">稿</w:t>"));
        let mut after = String::new();
        updated
            .by_name("word/document.xml")?
            .read_to_string(&mut after)?;
        assert_eq!(after.matches("终稿 &amp; 审阅").count(), 2);
        assert!(after.contains("前次：归档") && after.contains("质量组，验收"));
        assert!(after.contains("<w:tbl>") && after.contains("<w:b/>"));
        let latest = app
            .history
            .artifact_document(next.id, 0, &next.turn.artifacts[0])?
            .context("缺少续改后的 Word 副本")?;
        let mut latest = zip::ZipArchive::new(Cursor::new(latest.bytes))?;
        let mut body = String::new();
        latest
            .by_name("word/document.xml")?
            .read_to_string(&mut body)?;
        assert_eq!(body.matches("交付版").count(), 2);
        assert!(body.contains("前次：归档") && body.contains("质量组，验收"));
        assert!(!body.contains("终稿 &amp; 审阅"));
        let document = app
            .history
            .artifact_document(filled.id, 0, &filled.turn.artifacts[0])?
            .context("缺少填写后的 Word 副本")?;
        let mut filled_body = String::new();
        zip::ZipArchive::new(Cursor::new(document.bytes))?
            .by_name("word/document.xml")?
            .read_to_string(&mut filled_body)?;
        assert_eq!(filled_body, body.replace("{{客户}}", "青墨"));
        assert_eq!(fs::read(path)?, original);
        Ok(())
    }

    #[test]
    #[ignore = "needs filens PDF.js and an AcroForm fixture"]
    fn desktop_direct_pdf_form_runs_without_model_and_keeps_later_draft_edits() -> Result<()> {
        let root = PathBuf::from(std::env::var("MOCON_PDF_FORM_APP_HOME")?);
        let original = PathBuf::from(std::env::var("MOCON_PDF_FORM_APP_ORIGINAL")?);
        let mut app = App::open(root)?;
        assert!(app.gateway.is_none());
        let ctx = egui::Context::default();
        let prompt =
            "PDF 表单：填写「公司」为「青墨，制造」；勾选「已确认」；选择「方案」为「标准版」";
        app.draft.text = prompt.into();
        assert!(matches!(
            app.native_file_instruction(),
            Some(NativeFile::PdfForm(..))
        ));
        app.attach_paths(vec![original]);
        let deadline = Instant::now() + Duration::from_secs(30);
        while app.attachment_import.is_some() && Instant::now() < deadline {
            app.poll_attachments(&ctx);
            std::thread::sleep(Duration::from_millis(15));
        }
        assert_eq!(app.draft.attachments.len(), 1);
        assert!(app.draft.attachments[0].document.is_some());
        app.start(&ctx);
        assert!(app.turns.is_empty());
        assert!(matches!(
            app.attachment_import.as_ref().map(|import| &import.state),
            Some(AttachmentImportState::NativeFile { .. })
        ));
        app.draft.text = "下一条任务的草稿".into();
        while app.attachment_import.is_some() && Instant::now() < deadline {
            app.poll_attachments(&ctx);
            std::thread::sleep(Duration::from_millis(15));
        }
        assert_eq!(app.draft.text, "下一条任务的草稿");
        let record = app.turns.last().context("PDF 产物未落盘")?;
        assert!(matches!(record.turn.status, RunStatus::Complete));
        assert_eq!(record.turn.prompt, prompt);
        assert!(record.turn.model.is_empty());
        let media = record.turn.artifacts[0].pdf().context("缺少 PDF 产物")?;
        let bytes = app.history.artifact_blob(record.id, 0, 0..media.length)?;
        assert!(bytes.starts_with(b"%PDF-"));
        assert_eq!(
            app.history.document(record.id, 0)?.format,
            run::DocumentFormat::Pdf
        );
        Ok(())
    }

    #[test]
    #[ignore = "needs FFmpeg and a two-color video fixture"]
    fn desktop_extracts_a_video_frame_and_reopens_the_saved_png() -> Result<()> {
        let ffmpeg = std::env::var("MOCON_FRAME_TEST_FFMPEG")?;
        let video = std::env::var("MOCON_FRAME_TEST_VIDEO")?;
        let root = tempfile::tempdir()?;
        let mut app = App::open(root.path().into())?;
        assert!(app.gateway.is_none());
        let prompt = format!("从视频「{video}」截取第 1.55 秒的画面");
        app.draft.text = prompt.clone();
        let ctx = egui::Context::default();
        app.start(&ctx);
        assert!(app.attachment_import.is_none());
        assert!(
            local_video::Kind::Frame
                .save(&prompt, &root.path().join("plugins"), root.path())
                .is_err()
        );

        fs::write(root.path().join("plugin-sources.toml"), "sources = []")?;
        let listing = market::CATEGORIES
            .iter()
            .flat_map(|(_, listings)| listings.iter())
            .find(|listing| listing.id == "local-video")
            .unwrap();
        assert!(matches!(
            app.runtime
                .block_on(market::install(root.path(), listing))?,
            market::Delivery::Bundled
        ));
        let plugin = root.path().join("plugins/local-video");
        let manifest = plugin.join("plugin.toml");
        let primary = std::env::var("MOCON_VIDEO_TEST_PRIMARY_FFMPEG").ok();
        let configured = primary.as_deref().unwrap_or(&ffmpeg);
        let mut raw = fs::read_to_string(&manifest)?
            .replace("ffmpeg = \"ffmpeg\"", &format!("ffmpeg = {configured:?}"));
        if primary.is_some() {
            raw.push_str(&format!("\nfallback_ffmpeg = {ffmpeg:?}\n"));
        }
        if let Ok(subtitle_ffmpeg) = std::env::var("MOCON_SUBTITLE_TEST_FFMPEG") {
            raw.push_str(&format!("\nsubtitle_ffmpeg = {subtitle_ffmpeg:?}\n"));
        }
        fs::write(&manifest, raw)?;
        app.reload_plugins();
        app.draft.generic = true;
        app.start(&ctx);
        assert!(
            app.attachment_import.is_none(),
            "ordinary chat triggered a local video run"
        );
        assert_eq!(app.draft.text, prompt);
        app.draft.generic = false;
        let picked = local_video::Kind::Frame.draft(Path::new(&video), None)?;
        assert!(matches!(
            local_video::detect(&picked),
            Some(local_video::Kind::Frame)
        ));
        app.start(&ctx);
        let deadline = Instant::now() + Duration::from_secs(30);
        while app.attachment_import.is_some() && Instant::now() < deadline {
            app.poll_attachments(&ctx);
            std::thread::sleep(Duration::from_millis(15));
        }
        assert!(app.attachment_import.is_none());
        assert!(app.draft.text.is_empty(), "{:?}", app.notice);
        assert!(!app.previews.is_empty());
        let record = &app.turns[0];
        let id = record.id;
        assert_eq!(record.turn.prompt, prompt);
        assert_eq!(record.turn.workflow_id.as_deref(), Some("local-video"));
        assert!(!record.turn.available_in_history());
        assert!(matches!(record.turn.status, RunStatus::Complete));
        let frame_task = app.selected.context("截帧任务未打开")?;
        drop(app);

        let mut app = App::open(root.path().into())?;
        let record = app.history.turn(id)?;
        let artifact = &record.turn.artifacts[0];
        assert_eq!(artifact.name, "video-frame-1550ms.png");
        let media = artifact.image.as_ref().unwrap();
        let png = app.history.artifact_blob(id, 0, 0..media.length)?;
        let decoded = run::decode_generated_image(&png)?.to_rgb8();
        assert_eq!(decoded.dimensions(), (160, 90));
        let [red, _, blue] = decoded.get_pixel(80, 45).0;
        assert!(red < 30 && blue > 200, "incorrect frame color {red}/{blue}");

        app.draft.text = format!("剪辑视频「{video}」从 0.550 秒到 1.650 秒");
        app.start(&ctx);
        let deadline = Instant::now() + Duration::from_secs(30);
        while app.attachment_import.is_some() && Instant::now() < deadline {
            app.poll_attachments(&ctx);
            std::thread::sleep(Duration::from_millis(15));
        }
        assert!(app.attachment_import.is_none());
        assert!(app.draft.text.is_empty(), "{:?}", app.notice);
        let record = app.history.turn(app.turns.last().unwrap().id)?;
        assert!(matches!(record.turn.status, RunStatus::Complete));
        let artifact = &record.turn.artifacts[0];
        assert_eq!(artifact.name, "video-clip-550-1650ms.mp4");
        let duration: f64 = artifact
            .content
            .split_once("画面时长 ")
            .unwrap()
            .1
            .strip_suffix(" 秒")
            .unwrap()
            .parse()?;
        assert!((duration - 1.1).abs() < 0.101, "{duration}");
        let clip = artifact.video.as_ref().unwrap();
        let bytes = app.history.artifact_blob(record.id, 0, 0..clip.length)?;
        assert_eq!(bytes.get(4..8), Some(b"ftyp".as_slice()));
        let saved = local_video::Kind::Clip.save(
            &record.turn.prompt,
            &root.path().join("plugins"),
            root.path(),
        )?;
        assert_eq!(fs::read(saved)?.get(4..8), Some(b"ftyp".as_slice()));

        let lut = root.path().join("灰色, 比较 #1.cube");
        fs::write(
            &lut,
            format!("LUT_3D_SIZE 2\n{}", "0.5 0.5 0.5\n".repeat(8)),
        )?;
        app.draft.text = format!(
            "剪辑视频「{video}」从 0.550 秒到 1.650 秒，应用 LUT「{}」",
            lut.display()
        );
        app.start(&ctx);
        let deadline = Instant::now() + Duration::from_secs(30);
        while app.attachment_import.is_some() && Instant::now() < deadline {
            app.poll_attachments(&ctx);
            std::thread::sleep(Duration::from_millis(15));
        }
        assert!(app.draft.text.is_empty(), "{:?}", app.notice);
        let record = app.history.turn(app.turns.last().unwrap().id)?;
        assert!(matches!(record.turn.status, RunStatus::Complete) && record.turn.model.is_empty());
        let artifact = &record.turn.artifacts[0];
        assert_eq!(artifact.name, "video-graded-550-1650ms.mp4");
        let graded = root.path().join("graded.mp4");
        let media = artifact.video.as_ref().context("未保存调色片段")?;
        fs::write(
            &graded,
            app.history.artifact_blob(record.id, 0, 0..media.length)?,
        )?;
        let frame = media_transcription::extract_frame(
            root.path(),
            Path::new(&ffmpeg),
            &graded,
            300,
            &AtomicBool::new(false),
        )?;
        let rgb = run::decode_generated_image(&frame)?
            .to_rgb8()
            .get_pixel(80, 45)
            .0;
        assert!(
            rgb.iter().all(|channel| (110..=145).contains(channel)),
            "{rgb:?}"
        );

        let subtitles = root.path().join("source.srt");
        let captioned = root.path().join("captioned.mkv");
        let expected = "1\n00:00:00,120 --> 00:00:00,840\n请核对第二场\n\n";
        fs::write(&subtitles, expected)?;
        let prompt =
            local_video::Kind::SubtitleAddition.draft(Path::new(&video), Some(&subtitles))?;
        app.draft.text = prompt.clone();
        app.start(&ctx);
        let deadline = Instant::now() + Duration::from_secs(30);
        while app.attachment_import.is_some() && Instant::now() < deadline {
            app.poll_attachments(&ctx);
            std::thread::sleep(Duration::from_millis(15));
        }
        assert!(app.draft.text.is_empty(), "{:?}", app.notice);
        let mux_id = app.turns.last().unwrap().id;
        let mux = app.history.turn(mux_id)?;
        assert_eq!(mux.turn.prompt, prompt);
        assert!(matches!(mux.turn.status, RunStatus::Complete));
        assert!(local_video::is_local_run(&mux.turn));
        let artifact = &mux.turn.artifacts[0];
        assert_eq!(artifact.name, "video-subtitled.mkv");
        let media = artifact.video.as_ref().context("未保存 MKV 视频")?;
        assert_eq!(media.mime, local_video::MKV_MIME);
        let mkv = app.history.artifact_blob(mux_id, 0, 0..media.length)?;
        assert_eq!(mkv.get(..4), Some(b"\x1a\x45\xdf\xa3".as_slice()));
        fs::write(&captioned, &mkv)?;

        app.draft.text = local_video::Kind::Subtitles.draft(&captioned, None)?;
        app.start(&ctx);
        let deadline = Instant::now() + Duration::from_secs(30);
        while app.attachment_import.is_some() && Instant::now() < deadline {
            app.poll_attachments(&ctx);
            std::thread::sleep(Duration::from_millis(15));
        }
        assert!(app.draft.text.is_empty(), "{:?}", app.notice);
        let subtitle_id = app.turns.last().unwrap().id;
        let subtitle_task = app.selected.context("字幕任务未打开")?;
        assert!(!app.turns.last().unwrap().turn.available_in_history());
        fs::rename(plugin, root.path().join("disabled-local-video"))?;
        drop(app);
        let mut app = App::open(root.path().into())?;
        assert!(app.local_video_workflow().is_none());
        assert_eq!(app.history.artifact_blob(mux_id, 0, 0..mkv.len())?, mkv);
        let record = app.history.turn(subtitle_id)?;
        assert_eq!(record.turn.artifacts[0].name, "video-subtitles-track-1.srt");
        assert_eq!(
            record.turn.artifacts[0].content.trim_end(),
            expected.trim_end()
        );
        app.select_task(Some(subtitle_task), false);
        assert!(
            app.open_preview(&ctx, PreviewSource::Artifact(subtitle_id, 0)),
            "{:?}",
            app.notice
        );
        app.select_task(Some(frame_task), false);
        assert!(app.open_preview(&ctx, PreviewSource::Artifact(id, 0)));
        Ok(())
    }

    pub(super) fn click_plugin_action(ctx: &egui::Context, app: &mut App, label: &str) -> Result<()> {
        let mut frame = |events| {
            ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.plugin_page(ui));
                },
            )
        };
        let (target, _) = frame(Vec::new())
            .platform_output
            .accesskit_update
            .unwrap()
            .nodes
            .into_iter()
            .filter(|(_, node)| {
                node.label() == Some(label)
                    || (node.role() == egui::accesskit::Role::ComboBox
                        && node.value() == Some(label))
            })
            .max_by_key(|(_, node)| node.role() == egui::accesskit::Role::ComboBox)
            .with_context(|| format!("缺少操作 {label}"))?;
        frame(vec![egui::Event::AccessKitActionRequest(
            egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click,
                target,
                data: None,
            },
        )]);
        Ok(())
    }

    #[test]
    fn desktop_workflow_history_opens_the_saved_run_from_a_disabled_workflow() -> Result<()> {
        let root = tempfile::tempdir()?;
        let plugins_dir = root.path().join("plugins");
        let workflow = plugins_dir.join("web-query");
        let diagnostics = plugins_dir.join("run-diagnostics");
        fs::create_dir_all(&workflow)?;
        fs::create_dir_all(&diagnostics)?;
        fs::write(workflow.join("plugin.toml"), include_str!("../../../plugins/web-query/plugin.toml"))?;
        fs::write(diagnostics.join("run-diagnostics.toml"), "version=1\nkind='run-diagnostics'\n")?;
        plugins::set_plugin_enabled(&plugins_dir, "web-query", false)?;
        let mut app = App::open(root.path().into())?;
        let turn = serde_json::from_value(serde_json::json!({
            "prompt":"查阅运行原文", "model":"local", "workflow_id":"web-query", "reply":"",
            "activities":[], "artifacts":[], "attachments":[], "status":{"Failed":"测试异常"}
        }))?;
        let (task, saved) = app.history.begin(None, turn, &[])?;
        app.history.edit_task(task, None, None, Some(true))?;
        app.show_market = false;
        app.page = Page::Plugins;
        let ctx = egui::Context::default();
        install_style(&ctx, load_fonts());
        ctx.enable_accesskit();
        click_plugin_action(&ctx, &mut app, "查看 网页检索 的运行历史")?;
        let deadline = Instant::now() + Duration::from_secs(5);
        while click_plugin_action(&ctx, &mut app, "查阅运行原文").is_err() {
            anyhow::ensure!(Instant::now() < deadline, "没有加载工作流历史");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(app.page == Page::Task && app.show_archived && app.workflow_history.is_none());
        assert_eq!(app.selected, Some(task));
        assert_eq!(app.scroll_to_record, Some(saved.id));
        Ok(())
    }

    #[test]
    fn desktop_workflow_inbox_shows_failures_and_opens_import_history() -> Result<()> {
        let root = tempfile::tempdir()?;
        let incoming = root.path().join("incoming");
        let plugin = root.path().join("plugins/workflow-inbox");
        fs::create_dir_all(&incoming)?;
        fs::create_dir_all(&plugin)?;
        fs::write(incoming.join("不是 UTF-8.txt"), [255])?;
        fs::write(plugin.join("workflow-inbox.toml"),
            include_str!("../../../examples/workflow-inbox/workflow-inbox.toml")
                .replace("\"C:/Mocon/Inbox\"", &serde_json::to_string(&incoming)?))?;
        fs::write(root.path().join("edge.toml"),
            "version = 1\nlisten = '127.0.0.1:0'\nbearer_token_env = 'MOCON_TEST_INBOX_DESKTOP_TOKEN'\n")?;
        fs::write(root.path().join("desktop-sharing"), b"lan")?;
        let installed = plugins::load(&root.path().join("plugins"));
        let scope = installed.workflow_inboxes[0].event_scope();
        let saved = {
            let mut history = History::open(&History::path(root.path())?)?;
            history.prepare_edge()?;
            let turn = serde_json::from_value(serde_json::json!({
                "prompt":"整理来件", "model":"local", "reply":"已整理",
                "activities":[], "artifacts":[], "attachments":["归档.txt"], "status":"Complete"
            }))?;
            history.begin_edge(None, turn, &[], &format!("{scope}:saved"), &[0; 32])?
        };
        let mut app = App::open(root.path().into())?;
        app.show_market = false;
        app.page = Page::Plugins;
        let ctx = egui::Context::default();
        install_style(&ctx, load_fonts());
        ctx.enable_accesskit();
        let deadline = Instant::now() + Duration::from_secs(10);
        let home = loop {
            app.poll_devices(&ctx);
            if let Some(home) = app.devices.local_home() { break home; }
            anyhow::ensure!(Instant::now() < deadline, "家庭节点未启动：{:?}", app.notice);
            std::thread::sleep(Duration::from_millis(20));
        };
        loop {
            let (report, _) = app.runtime.block_on(home.workflow_inbox_report("workflow-inbox".into(), None))?;
            if matches!(report, crate::edge::WorkflowInboxReport::Ready { failed: 1, .. }) { break; }
            anyhow::ensure!(Instant::now() < deadline, "没有收到文件的解析错误");
            std::thread::sleep(Duration::from_millis(50));
        }
        click_plugin_action(&ctx, &mut app, "查看导入状态")?;
        loop {
            let frame = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.plugin_page(ui));
            });
            let has_error = frame.platform_output.accesskit_update.is_some_and(|update| {
                update.nodes.iter().any(|(_, node)| {
                    node.label().or_else(|| node.value()).is_some_and(|text| text.contains("文本附件须为 UTF-8"))
                })
            });
            if has_error { break; }
            anyhow::ensure!(Instant::now() < deadline, "桌面未显示解析错误");
            std::thread::sleep(Duration::from_millis(20));
        }
        click_plugin_action(&ctx, &mut app, "归档.txt")?;
        assert!(app.page == Page::Task && app.workflow_inbox_report.is_none());
        assert_eq!(app.selected, Some(saved.task));
        assert_eq!(app.scroll_to_record, Some(saved.record.id));
        app.stop_devices_for_exit();
        while app.devices.sharing() {
            anyhow::ensure!(Instant::now() < deadline, "桌面托管的家庭节点未退出");
            app.poll_devices(&ctx);
            std::thread::sleep(Duration::from_millis(20));
        }
        Ok(())
    }

    #[test]
    fn desktop_webhook_history_opens_the_original_run_from_an_older_page() -> Result<()> {
        let root = tempfile::tempdir()?;
        let plugin = root.path().join("plugins/workflow-webhook");
        fs::create_dir_all(&plugin)?;
        let manifest = plugin.join("webhook.toml");
        let config = "version = 1\nkind = 'workflow-webhook'\ntriggers = [{name = 'intake', enabled = true, token_env = 'MOCON_TEST_HOOK', prompt = '检查事件', match = { '/type' = 'invoice.paid' }}] # 入口备注\n";
        fs::write(&manifest, config)?;
        let upstream = std::net::TcpListener::bind("127.0.0.1:0")?;
        upstream.set_nonblocking(true)?;
        fs::write(root.path().join("models.toml"), format!(
            "[providers.test]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='test',model='upstream',tools=true}}]\n",
            upstream.local_addr()?,
        ))?;
        let mut app = App::open(root.path().into())?;
        app.runtime.spawn(async move {
            let listener = tokio::net::TcpListener::from_std(upstream).unwrap();
            let server = Router::new()
                .route("/v1/chat/completions", post(mock_retry))
                .with_state("saved attachment");
            axum::serve(listener, server).await.unwrap();
        });
        let empty = app.history.edge_webhook_page("intake", None, false)?;
        assert!(empty.runs.is_empty() && empty.next_before.is_none());
        app.history.prepare_edge()?;
        let turn: run::Turn = serde_json::from_value(serde_json::json!({
            "prompt":"Webhook 检查", "model":"local", "reply":"初次接收",
            "activities":[], "artifacts":[], "attachments":[], "status":"Complete"
        }))?;
        let mut failed = turn.clone();
        failed.status = run::RunStatus::Failed("初次运行失败".into());
        let original = app
            .history
            .begin_edge(None, failed.clone(), &[], "webhook:intake:first", &[0; 32])?;
        let title = "首条 Webhook 任务";
        app.history.rename(original.task, title)?;
        let mut stopped = turn.clone();
        stopped.status = run::RunStatus::Stopped;
        let unresolved = app.history.begin_edge(None, stopped, &[], "webhook:intake:unresolved", &[0; 32])?;
        let unresolved_title = "待处理 Webhook 任务";
        app.history.rename(unresolved.task, unresolved_title)?;
        for number in 0..20 {
            app.history.begin_edge(
                None,
                turn.clone(),
                &[],
                &format!("webhook:intake:{number}"),
                &[0; 32],
            )?;
        }
        let mut retry = turn.clone();
        retry.status = run::RunStatus::Failed("首次重试失败".into());
        retry.retry_of = Some(original.record.id);
        let (_, first_retry) = app.history.begin(Some(original.task), retry, &[])?;
        let mut latest = turn.clone();
        latest.retry_of = Some(first_retry.id);
        let (_, latest) = app.history.begin(Some(original.task), latest, &[])?;
        let mut alternative = turn;
        alternative.status = run::RunStatus::Failed("候选答复失败".into());
        alternative.retry_of = Some(latest.id);
        alternative.reply_version = Some(run::ReplyVersion::Alternative(latest.id));
        app.history.begin(Some(original.task), alternative, &[])?;
        failed.retry_of = Some(unresolved.record.id);
        let (_, unresolved_retry) = app.history.begin(Some(unresolved.task), failed, &[])?;
        app.show_market = false;
        app.page = Page::Plugins;
        let ctx = egui::Context::default();
        install_style(&ctx, load_fonts());
        ctx.enable_accesskit();
        click_plugin_action(&ctx, &mut app, "运行记录")?;
        click_plugin_action(&ctx, &mut app, "测试筛选条件")?;
        click_plugin_action(&ctx, &mut app, "检查事件")?;
        let frame = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| app.plugin_page(ui));
        });
        assert!(frame.platform_output.accesskit_update.unwrap().nodes.iter().any(|(_, node)| {
            node.label().or_else(|| node.value()) == Some("未匹配字段 · /type")
        }));
        click_plugin_action(&ctx, &mut app, "测试筛选条件")?;
        click_plugin_action(&ctx, &mut app, "暂停入口")?;
        assert_eq!(fs::read_to_string(&manifest)?, config.replace("enabled = true", "enabled = false"));
        click_plugin_action(&ctx, &mut app, "恢复入口")?;
        assert_eq!(fs::read_to_string(manifest)?, config);
        let click_when_loaded = |app: &mut App, label: &str| -> Result<()> {
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                match click_plugin_action(&ctx, app, label) {
                    Ok(()) => return Ok(()),
                    Err(_) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(15)),
                    Err(error) => return Err(error),
                }
            }
        };
        click_when_loaded(&mut app, "更早的记录")?;
        click_when_loaded(&mut app, title)?;
        assert!(app.page == Page::Task && app.webhook_history.is_none());
        assert_eq!(app.selected, Some(original.task));
        assert_eq!(app.scroll_to_record, Some(original.record.id));

        click_plugin_action(&ctx, &mut app, "运行记录")?;
        click_when_loaded(&mut app, "更早的记录")?;
        click_when_loaded(&mut app, &format!("打开「{title}」的最近重试（已完成）"))?;
        assert!(app.page == Page::Task && app.webhook_history.is_none());
        assert_eq!(app.selected, Some(original.task));
        assert_eq!(app.scroll_to_record, Some(latest.id));
        assert!(app.history.require_failed_automation_attempt("webhook:intake", original.record.id, first_retry.id).is_err());

        let failures = app.history.edge_webhook_page("intake", None, true)?;
        assert_eq!(failures.runs.iter().map(|run| run.turn).collect::<Vec<_>>(), [unresolved.record.id]);
        click_plugin_action(&ctx, &mut app, "运行记录")?;
        click_when_loaded(&mut app, "只看失败")?;
        click_when_loaded(&mut app, &format!("打开「{unresolved_title}」的最近重试（失败）"))?;
        assert_eq!(app.selected, Some(unresolved.task));
        assert_eq!(app.scroll_to_record, Some(unresolved_retry.id));

        let saved = Attachment::from_bytes("event.json".into(), b"saved attachment".to_vec())?;
        let (_, failed) = app.history.begin(Some(unresolved.task), serde_json::from_value(serde_json::json!({
            "prompt":"Summarize notes", "model":"local", "reply":"",
            "activities":[], "artifacts":[], "attachments":["event.json"],
            "status":{"Failed":"测试失败"}, "retry_of":unresolved_retry.id
        }))?, &[saved])?;
        click_plugin_action(&ctx, &mut app, "运行记录")?;
        click_when_loaded(&mut app, "只看失败")?;
        click_when_loaded(&mut app, &format!("重新运行「{unresolved_title}」"))?;
        assert!(app.job.is_some(), "{:?}", app.notice);
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.job.is_some() && Instant::now() < deadline {
            app.poll_job(&ctx);
            std::thread::sleep(Duration::from_millis(20));
        }
        let current = app.history.edge_webhook_page("intake", Some(unresolved.record.id + 1), false)?;
        let row = &current.runs[0];
        assert_eq!(row.turn, unresolved.record.id);
        let retried = row.latest_retry.as_ref().unwrap();
        assert!(matches!(retried.status, run::RunStatus::Complete), "{:?}", retried.status);
        let result = app.history.turn(retried.turn)?;
        assert_eq!(result.turn.retry_of, Some(failed.id));
        assert_eq!(result.turn.reply, "retry finished");
        assert_eq!(result.turn.attachments, ["event.json"]);
        Ok(())
    }

    #[test]
    fn desktop_toggles_an_installed_background_service() -> Result<()> {
        let root = tempfile::tempdir()?;
        let plugin = root.path().join("plugins/home-backups");
        fs::create_dir_all(&plugin)?;
        let config = include_str!("../../../examples/history-backup/history-backup.toml")
            .replace("keep = 3", "keep = 3 # 保留此备注");
        let manifest = plugin.join("history-backup.toml");
        fs::write(&manifest, &config)?;
        let mut app = App::open(root.path().into())?;
        app.show_market = false;
        let ctx = egui::Context::default();
        install_style(&ctx, load_fonts());
        ctx.enable_accesskit();

        assert!(app.history_backup.enabled());
        click_plugin_action(&ctx, &mut app, "停用自动历史备份")?;
        assert!(!app.history_backup.enabled());
        assert!(
            plugins::load(&root.path().join("plugins"))
                .errors
                .is_empty()
        );
        assert!(plugin.join(".mocon-disabled").is_file());
        click_plugin_action(&ctx, &mut app, "启用自动历史备份")?;
        assert!(app.history_backup.enabled());
        assert_eq!(fs::read_to_string(&manifest)?, config);
        assert!(!plugin.join(".mocon-disabled").exists());
        click_plugin_action(&ctx, &mut app, "备份设置")?;
        let destination = root.path().join("snapshot-target");
        fs::create_dir(&destination)?;
        let settings = app.backup_settings.as_mut().context("缺少备份设置")?;
        settings.hours = "0".into();
        click_plugin_action(&ctx, &mut app, "保存备份设置")?;
        assert_eq!(fs::read_to_string(&manifest)?, config);
        let settings = app
            .backup_settings
            .as_mut()
            .context("无效输入后表单已关闭")?;
        settings.hours = "6".into();
        settings.keep = "5".into();
        settings.directory = Some(destination.clone());
        click_plugin_action(&ctx, &mut app, "保存备份设置")?;
        assert!(app.backup_settings.is_none());
        let saved = fs::read_to_string(&manifest)?;
        assert!(saved.contains("interval_hours = 6"));
        assert!(saved.contains("keep = 5 # 保留此备注"));

        let turn = serde_json::from_value(serde_json::json!({
            "prompt": "验证备份", "model": "local", "reply": "完成",
            "activities": [], "artifacts": [], "attachments": [], "status": "Complete"
        }))?;
        app.history.begin(None, turn, &[])?;
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.history_backup.latest.is_none() && Instant::now() < deadline {
            app.poll_storage(&ctx);
            std::thread::sleep(Duration::from_millis(10));
        }
        let backup = app
            .history_backup
            .latest
            .as_ref()
            .context("没有生成自动备份")?;
        assert!(backup.starts_with(destination) && backup.is_file());

        click_plugin_action(&ctx, &mut app, "备份设置")?;
        app.backup_settings.as_mut().context("缺少备份设置")?.hours = "8".into();
        let external = saved.replace("keep = 5", "keep = 4");
        fs::write(&manifest, &external)?;
        click_plugin_action(&ctx, &mut app, "保存备份设置")?;
        assert!(app.backup_settings.is_some());
        assert_eq!(fs::read_to_string(&manifest)?, external);
        Ok(())
    }

    #[test]
    fn desktop_provider_catalog_adds_a_route_with_advertised_limits() -> Result<()> {
        use model_gateway::CatalogModelLimits;
        use std::num::NonZeroU32;

        let root = tempfile::tempdir()?;
        let models_file = root.path().join("models.toml");
        fs::write(&models_file, "# 原有路由\n[providers.local]\nbase_url='http://127.0.0.1:8787/v1'\n[routes]\nlocal=[{provider='local',model='current'}]\n")?;
        let plugin = root.path().join("plugins/vendor-fixture");
        fs::create_dir_all(&plugin)?;
        fs::write(plugin.join("model.toml"),
            "version = 1\ntitle = 'Fixture'\nbase_url='http://127.0.0.1:8788/v1'\n[models.previous]\nmodel='previous'\n")?;
        let mut app = App::open(root.path().into())?;
        app.model_probe = Some((
            "plugin/vendor-fixture".into(),
            ModelProbe::Ready(Some(ProviderProbe::Catalog {
                status: 200,
                latency_ms: 1,
                models: vec!["fixture-model".into()],
                model_limits: BTreeMap::from([(
                    "fixture-model".into(),
                    CatalogModelLimits {
                        context_window: NonZeroU32::new(128_000),
                        max_input_tokens: NonZeroU32::new(120_000),
                        max_output_tokens: NonZeroU32::new(4_096),
                    },
                )]),
                next_cursor: Some("next-page".into()),
            })),
        ));
        let ctx = egui::Context::default();
        install_style(&ctx, load_fonts());
        ctx.enable_accesskit();
        let frame = |app: &mut App, events| {
            ctx.run(egui::RawInput { events, ..Default::default() }, |ctx| {
                if app.model_route_editor.is_some() {
                    app.show_model_route_editor(ctx);
                } else {
                    egui::CentralPanel::default().show(ctx, |ui| app.show_provider_catalog(ui));
                }
            })
        };
        let output = frame(&mut app, vec![]);
        let nodes = output.platform_output.accesskit_update.unwrap().nodes;
        for label in [
            "fixture-model",
            "上下文 128000 · 最大输入 120000 · 最大输出 4096",
            "添加路由",
            "下一页",
        ] {
            assert!(
                nodes
                    .iter()
                    .any(|(_, node)| node.label().or_else(|| node.value()) == Some(label)),
                "{label}"
            );
        }
        let click = |app: &mut App, label: &str| -> Result<()> {
            let target = frame(app, vec![]).platform_output.accesskit_update
                .context("缺少模型目录的可访问节点")?.nodes.into_iter()
                .find_map(|(id, node)| (node.label() == Some(label)).then_some(id))
                .with_context(|| format!("缺少模型操作：{label}"))?;
            frame(app, vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click,
                target,
                data: None,
            })]);
            Ok(())
        };
        click(&mut app, "添加路由")?;
        assert!(app.model_route_editor.is_some());
        click(&mut app, "工具调用")?;
        click(&mut app, "保存路由")?;
        assert!(app.model_route_editor.is_none(), "模型路由未保存");
        assert!(fs::read_to_string(&models_file)?.contains("# 原有路由"));
        let (config, errors) = model_gateway::Config::load_file(&models_file)?;
        assert!(errors.is_empty(), "{errors:?}");
        let independent = model_gateway::Gateway::new(config)?;
        assert_eq!(independent.default_route(), "local");
        let target = &independent.routes()["fixture-model"][0];
        assert_eq!(target.provider, "plugin/vendor-fixture");
        assert_eq!(target.model, "fixture-model");
        assert_eq!(target.tools, Some(true));
        assert_eq!(target.vision, Some(false));
        assert_eq!(target.context_window, NonZeroU32::new(128_000));
        assert_eq!(app.gateway.as_ref().unwrap().routes()["fixture-model"], [target.clone()]);
        Ok(())
    }

    #[test]
    fn desktop_model_usage_submits_custom_date_range() -> Result<()> {
        let root = tempfile::tempdir()?;
        let plugin = root.path().join("plugins/model-usage");
        fs::create_dir_all(&plugin)?;
        fs::write(
            plugin.join("model-usage.toml"),
            include_str!("../../../examples/model-usage/model-usage.toml"),
        )?;
        fs::write(
            root.path().join("models.toml"),
            "[providers.local]\nbase_url='http://127.0.0.1:8787/v1'\n[routes]\nlocal=[{provider='local',model='fixture'}]",
        )?;
        let mut app = App::open(root.path().into())?;
        app.model_usage_query.period = UsagePeriod::Custom;
        app.model_usage_query.from = "2024-02-29".into();
        app.model_usage_query.to = "2024-02-29".into();
        let ctx = egui::Context::default();
        install_style(&ctx, load_fonts());
        ctx.enable_accesskit();
        let frame = |app: &mut App, events| {
            ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.show_model_usage(ui));
                },
            )
        };
        let click = |app: &mut App, label| -> Result<()> {
            let (target, _) = frame(app, Vec::new())
                .platform_output
                .accesskit_update
                .unwrap()
                .nodes
                .into_iter()
                .find(|(_, node)| node.label() == Some(label))
                .with_context(|| format!("缺少用量操作 {label}"))?;
            frame(
                app,
                vec![egui::Event::AccessKitActionRequest(
                    egui::accesskit::ActionRequest {
                        action: egui::accesskit::Action::Click,
                        target,
                        data: None,
                    },
                )],
            );
            Ok(())
        };
        click(&mut app, "查看模型用量")?;
        let Some(ModelUsageView::Loading(task)) = app.model_usage.take() else {
            anyhow::bail!("桌面未开始读取用量");
        };
        let report = app
            .runtime
            .block_on(task)??
            .context("未启用模型用量插件")?;
        assert_eq!(
            (report.from.as_str(), report.to.as_str()),
            ("2024-02-29", "2024-02-29")
        );

        let gateway = app.gateway.as_ref().context("缺少模型代理")?;
        let start = std::time::Instant::now();
        while !gateway.usage()?.is_some_and(|report| report.available) {
            anyhow::ensure!(start.elapsed() < Duration::from_secs(3), "用量库未打开");
            std::thread::sleep(Duration::from_millis(10));
        }
        let db = rusqlite::Connection::open(root.path().join("model-usage.sqlite3"))?;
        for (date, provider, tokens) in [
            ("2024-02-25", "local", 20_000),
            ("2024-02-26", "local", 20_000),
            ("2024-02-27", "local", 20_000),
            ("2024-02-29", "local", 60_000),
            ("2024-02-29", "other", 10_000),
        ] {
            db.execute(
                "INSERT INTO usage_daily
                    (utc_day, provider, model, operation, responses, with_usage, interrupted, total_tokens)
                 VALUES (unixepoch(?1)/86400, ?2, 'fixture', 'chat/completions', 1, 1, 0, ?3)",
                rusqlite::params![date, provider, tokens],
            )?;
        }
        db.execute(
            "UPDATE usage_daily SET responses = 3, cache_read_tokens = 30,
                cache_hits = 1, cache_misses = 1, cache_sample_read_tokens = 30, cache_sample_input_tokens = 120,
                first_text_samples = 2, first_text_total_ms = 80
             WHERE provider = 'local' AND utc_day = unixepoch('2024-02-29') / 86400",
            [],
        )?;
        app.model_usage_query.from = "2024-02-25".into();
        app.model_usage_query.spikes = true;
        click(&mut app, "查看模型用量")?;
        let start = std::time::Instant::now();
        while matches!(&app.model_usage, Some(ModelUsageView::Loading(task)) if !task.is_finished())
        {
            anyhow::ensure!(start.elapsed() < Duration::from_secs(3), "峰值报告未完成");
            std::thread::sleep(Duration::from_millis(10));
        }
        click(&mut app, "查看 2024-02-29 明细")?;
        let details = frame(&mut app, Vec::new())
            .platform_output
            .accesskit_update
            .unwrap()
            .nodes;
        for label in [
            "local · 60000 Token",
            "other / fixture · chat/completions",
            "缓存命中 50.0%（1/2 次已上报）",
            "输入复用 25.0%（30/120 Token）",
            "首段正文平均 40 ms（2 次）",
        ] {
            assert!(
                details
                    .iter()
                    .any(|(_, node)| node.label().or_else(|| node.value()) == Some(label)),
                "{label}"
            );
        }
        click(&mut app, "返回峰值列表")?;
        assert!(matches!(
            app.model_usage,
            Some(ModelUsageView::Ready { detail_day: None, .. })
        ));
        assert_eq!(app.model_usage_query.from, "2024-02-25");

        app.model_usage_query.spikes = false;
        app.model_usage_query.daily = true;
        let report = app.gateway.as_ref().unwrap()
            .usage_report(app.model_usage_query.clone())?.context("缺少按日报告")?;
        assert_eq!(report.days.as_ref().unwrap()[0].total_tokens, Some(70_000));
        app.model_usage = Some(ModelUsageView::Ready { report, detail_day: None });
        click(&mut app, "查看 2024-02-29 用量")?;
        assert!(matches!(&app.model_usage,
            Some(ModelUsageView::Ready { detail_day: Some(day), .. }) if day == "2024-02-29"));
        click(&mut app, "返回按日用量")?;
        assert!(matches!(app.model_usage, Some(ModelUsageView::Ready { detail_day: None, .. })));
        Ok(())
    }

    #[test]
    fn desktop_model_diagnostics_explain_route_skips_passively() -> Result<()> {
        use axum::{
            Router, extract::Path as RoutePath, http::StatusCode, response::IntoResponse,
            routing::post,
        };
        use std::sync::atomic::AtomicUsize;

        let root = tempfile::tempdir()?;
        let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
        listener.set_nonblocking(true)?;
        let address = listener.local_addr()?;
        fs::write(
            root.path().join("models.toml"),
            format!(
                r#"
            [providers.missing]
            base_url = "http://{address}/missing/v1"
            api_key_env = "MOCON_TEST_ROUTE_DIAGNOSTICS_UNSET_KEY"
            [providers.primary]
            base_url = "http://{address}/primary/v1"
            [providers.primary.circuit_breaker]
            failures = 1
            cooldown_seconds = 90
            [providers.backup]
            base_url = "http://{address}/backup/v1"
            [routes]
            example = [
                {{provider="missing",model="a",tools=true}},
                {{provider="primary",model="b",tools=true}},
                {{provider="backup",model="c",tools=true}},
            ]
        "#
            ),
        )?;
        let mut app = App::open(root.path().into())?;
        let calls = Arc::new(AtomicUsize::new(0));
        let received = calls.clone();
        let upstream = Router::new().route(
            "/{provider}/v1/chat/completions",
            post(move |RoutePath(provider): RoutePath<String>| {
                let received = received.clone();
                async move {
                    received.fetch_add(1, Ordering::Relaxed);
                    match provider.as_str() {
                        "primary" => (StatusCode::SERVICE_UNAVAILABLE, [("retry-after", "120")])
                            .into_response(),
                        "backup" => StatusCode::OK.into_response(),
                        _ => panic!("unexpected upstream {provider}"),
                    }
                }
            }),
        );
        let server = app.runtime.spawn(async move {
            axum::serve(tokio::net::TcpListener::from_std(listener)?, upstream).await
        });
        let gateway = app.gateway.clone().context("缺少模型代理")?;
        let request = || {
            app.runtime
                .block_on(gateway.request_chat(
                    serde_json::json!({"model":"example"}),
                    false,
                    None,
                    |_| async { Ok(()) },
                ))
                .map_err(|error| anyhow::anyhow!(error.message))
        };
        let first = request()?;
        assert_eq!(first.attempts.len(), 2);
        assert_eq!(first.attempts[0].provider, "primary");
        assert_eq!(first.attempts[1].provider, "backup");
        let next = request()?;
        assert_eq!(next.attempts.len(), 1);
        assert_eq!(next.attempts[0].provider, "backup");
        assert_eq!(calls.load(Ordering::Relaxed), 3);
        let ctx = egui::Context::default();
        install_style(&ctx, load_fonts());
        ctx.enable_accesskit();
        let labels = |app: &mut App| -> Result<Vec<String>> {
            let output = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.models(ui));
            });
            Ok(output
                .platform_output
                .accesskit_update
                .context("缺少模型设置界面")?
                .nodes
                .iter()
                .filter_map(|(_, node)| node.label().or_else(|| node.value()).map(str::to_owned))
                .collect())
        };
        let indicators = ["供应商凭据不可用", "请求退避", "熔断中"];
        let off = labels(&mut app)?;
        assert!(
            !off.iter()
                .any(|text| indicators.iter().any(|indicator| text.contains(indicator)))
        );
        plugins::cli::launch(
            root.path(),
            ["install", "run-diagnostics"]
                .map(std::ffi::OsString::from)
                .into_iter(),
        )?;
        app.reload_plugins();
        let on = labels(&mut app)?;
        assert!(
            indicators
                .iter()
                .all(|indicator| on.iter().any(|text| text.contains(indicator))),
            "{on:?}"
        );
        assert_eq!(calls.load(Ordering::Relaxed), 3);
        server.abort();
        Ok(())
    }

    #[test]
    fn desktop_checks_only_declared_mcp_tools_without_running_them() -> Result<()> {
        use axum::{
            Json, Router,
            http::{HeaderMap, StatusCode},
            response::IntoResponse,
            routing::post,
        };
        use std::sync::atomic::AtomicUsize;

        let root = tempfile::tempdir()?;
        let mut app = App::open(root.path().into())?;
        let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
        listener.set_nonblocking(true)?;
        let endpoint = format!("http://{}/mcp", listener.local_addr()?);
        let mode = Arc::new(AtomicUsize::new(0));
        let requests = Arc::new(AtomicUsize::new(0));
        let closed = Arc::new(AtomicUsize::new(0));
        let (server_mode, server_requests, server_closed) =
            (mode.clone(), requests.clone(), closed.clone());
        let router = Router::new().route("/mcp", post(move |headers: HeaderMap, Json(body): Json<serde_json::Value>| {
            let mode = server_mode.clone();
            let requests = server_requests.clone();
            async move {
                let method = body["method"].as_str().unwrap();
                if method == "initialize" {
                    assert_eq!(body["params"]["capabilities"], serde_json::json!({}));
                    return ([("mcp-session-id", "fixture-session")], Json(serde_json::json!({
                        "jsonrpc": "2.0", "id": body["id"], "result": {
                            "protocolVersion": "2025-11-25", "capabilities": {"tools": {}}
                        }
                    }))).into_response();
                }
                assert_eq!(headers["mcp-session-id"], "fixture-session");
                assert_eq!(headers["mcp-protocol-version"], "2025-11-25");
                if method == "notifications/initialized" {
                    return StatusCode::ACCEPTED.into_response();
                }
                assert_eq!(method, "tools/list");
                requests.fetch_add(1, Ordering::Relaxed);
                let mode = mode.load(Ordering::Relaxed);
                let mut response = serde_json::json!({"jsonrpc":"2.0", "id":body["id"]});
                if mode == 2 {
                    response["error"] = serde_json::json!({"code":-32000, "message":"raw upstream details"});
                } else {
                    let mut tools = vec![serde_json::json!({
                        "name": "unused_tool", "inputSchema": {"type":"object"}
                    })];
                    if mode == 0 {
                        tools.push(serde_json::json!({
                            "name": "lookup_term", "inputSchema": {"type":"object"}
                        }));
                    }
                    response["result"] = serde_json::json!({"tools":tools});
                }
                Json(response).into_response()
            }
        }).delete(move |headers: HeaderMap| {
            let closed = server_closed.clone();
            async move {
                assert_eq!(headers["mcp-session-id"], "fixture-session");
                closed.fetch_add(1, Ordering::Relaxed);
                StatusCode::NO_CONTENT
            }
        }));
        let server = app.runtime.spawn(async move {
            axum::serve(tokio::net::TcpListener::from_std(listener)?, router).await
        });
        let workflow = root.path().join("plugins/term-check");
        fs::create_dir(&workflow)?;
        fs::write(
            workflow.join("plugin.toml"),
            format!(
                "version=1\ntitle='词条查询'\ndescription='查询词条'\ninstructions='查询术语'\n[mcp_server]\nendpoint={endpoint:?}\ntools=['lookup_term']\n"
            ),
        )?;
        app.show_market = false;
        app.reload_plugins();
        let ctx = egui::Context::default();
        install_style(&ctx, load_fonts());
        ctx.enable_accesskit();
        let action = "检查 词条查询 的 MCP 连接";
        assert!(click_plugin_action(&ctx, &mut app, action).is_err());
        plugins::cli::launch(
            root.path(),
            ["install", "run-diagnostics"]
                .map(std::ffi::OsString::from)
                .into_iter(),
        )?;
        app.reload_plugins();

        for (scenario, expected) in [
            (0, "MCP 连接通过"),
            (1, "MCP 服务未提供已选工具 lookup_term"),
            (2, "MCP 服务拒绝请求（错误码 -32000）"),
        ] {
            mode.store(scenario, Ordering::Relaxed);
            click_plugin_action(&ctx, &mut app, action)?;
            let deadline = Instant::now() + Duration::from_secs(3);
            let output = loop {
                let output = ctx.run(egui::RawInput::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.plugin_page(ui));
                });
                if app.mcp_probe.as_ref().is_some_and(|probe| !probe.running()) {
                    break output;
                }
                anyhow::ensure!(Instant::now() < deadline, "连接检查未返回");
                std::thread::sleep(Duration::from_millis(10));
            };
            let tree = output
                .platform_output
                .accesskit_update
                .context("缺少检查结果界面")?;
            let labels = tree
                .nodes
                .iter()
                .filter_map(|(_, node)| node.label().or_else(|| node.value()))
                .collect::<Vec<_>>();
            assert!(
                labels.iter().any(|label| label.contains(expected)),
                "{labels:?}"
            );
            if scenario == 0 {
                assert!(labels.iter().any(|label| label.contains("lookup_term")));
            }
            assert!(!labels.iter().any(
                |label| label.contains("raw upstream details") || label.contains("unused_tool")
            ));
        }
        let deadline = Instant::now() + Duration::from_secs(2);
        while closed.load(Ordering::Relaxed) < 3 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(requests.load(Ordering::Relaxed), 3);
        assert_eq!(closed.load(Ordering::Relaxed), 3);
        assert!(app.history.tasks()?.is_empty());
        app.reload_plugins();
        assert!(app.mcp_probe.is_none());
        server.abort();
        Ok(())
    }

    #[test]
    fn desktop_archives_and_restores_the_full_skill_package() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let root = directory.path();
        let id = "document-check";
        let installed = root.join("plugins").join(id);
        let archived = root.join("plugin-archive").join(id);
        fs::create_dir_all(installed.join("references"))?;
        let old =
            "---\nname: document-check\ndescription: Check a report\n---\nRead the old report.\n";
        let next = old.replace("the old report", "the candidate report");
        fs::write(installed.join("SKILL.md"), old)?;
        fs::write(installed.join("references/notes.md"), "# Kept notes")?;
        fs::create_dir(root.join("candidate"))?;
        let incoming = root.join("candidate/SKILL.md");
        fs::write(&incoming, &next)?;
        market::update_skill(root, Some(id), &incoming)?;
        plugins::set_plugin_enabled(&root.join("plugins"), id, false)?;

        let command =
            |verb| plugins::cli::launch(root, [verb, id].into_iter().map(std::ffi::OsString::from));
        let mut app = App::open(root.into())?;
        app.show_market = false;
        let ctx = egui::Context::default();
        install_style(&ctx, load_fonts());
        ctx.enable_accesskit();
        ctx.style_mut(|style| style.animation_time = 0.0);
        click_plugin_action(&ctx, &mut app, "移出document-check")?;
        assert!(app.disabled_workflows.is_empty());
        assert_eq!(app.archived_plugins, [id]);
        assert!(!installed.exists());
        assert!(archived.join(".mocon-disabled").is_file());
        assert_eq!(
            fs::read_to_string(archived.join("references/notes.md"))?,
            "# Kept notes"
        );
        assert!(command("restore").is_err());

        drop(app);
        command("restore")?;
        command("archive")?;
        let mut app = App::open(root.into())?;
        app.show_market = false;
        assert_eq!(app.archived_plugins, [id]);
        // An independently installed package with the same ID owns the active slot.
        fs::create_dir(&installed)?;
        fs::write(installed.join("SKILL.md"), old)?;
        click_plugin_action(&ctx, &mut app, "已移出的插件")?;
        click_plugin_action(&ctx, &mut app, "恢复document-check")?;
        assert_eq!(fs::read_to_string(installed.join("SKILL.md"))?, old);
        assert!(archived.exists());
        fs::rename(&installed, root.join("conflicting-package"))?;
        click_plugin_action(&ctx, &mut app, "恢复document-check")?;
        assert!(app.archived_plugins.is_empty());
        assert!(!archived.exists());
        assert!(
            app.disabled_workflows
                .iter()
                .any(|workflow| workflow.id == id)
        );
        assert!(app.skill_has_previous[id]);
        assert_eq!(market::SkillPreview::installed(root, id)?.document(), next);
        Ok(())
    }

    #[test]
    fn skill_review_preserves_declared_evidence_for_the_reviewed_pair() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let root = directory.path();
        plugins::cli::launch(
            root,
            ["install", "eval-comparison"]
                .into_iter()
                .map(std::ffi::OsString::from),
        )?;
        let old = "---\nname: document-check\ndescription: Check a report\n---\nRead the old report.\nKeep its page numbers.\n";
        let next = old.replace("the old report", "the candidate report");
        let installed = root.join("plugins/document-check");
        let incoming = root.join("candidate");
        fs::create_dir(&installed)?;
        fs::create_dir(&incoming)?;
        let original = installed.join("SKILL.md");
        let source = incoming.join("SKILL.md");
        fs::write(&original, old)?;
        fs::write(&source, &next)?;

        let mut app = App::open(root.into())?;
        app.present_skill_preview(market::inspect_skill(&source)?, true);
        let confirmation = app.skill_preview.as_mut().context("缺少技能确认窗口")?;
        let review = confirmation.review.as_mut().context("缺少技能审阅")?;
        let baseline = root.join("baseline.log");
        let candidate = root.join("candidate.log");
        let log = |id: &str, run: char, passed: bool| {
            let report = serde_json::json!({
                "evaluation": {"candidate_id":id,"run_id":run.to_string().repeat(32),"completed_unix_ms":1},
                "dataset_sha256":crate::eval_compare::sha256(b"dataset"),
                "cases":1,"passed":usize::from(passed),
                "results":[{"id":"citation","passed":passed,"run_status":"complete",
                    "attachment_sha256":[crate::eval_compare::sha256(b"input")]}]
            });
            format!("MOCON_DOCUMENT_EVAL_JSON={report}\n")
        };
        fs::write(&baseline, log(&review.baseline.sha256, 'a', true))?;
        fs::write(&candidate, log(&review.baseline.sha256, 'b', false))?;
        let versions = (
            review.baseline.sha256.as_str(),
            confirmation.preview.sha256.as_str(),
        );
        assert!(
            crate::eval_compare::compare_skill_report_files(&baseline, &candidate, None, versions)
                .is_err()
        );
        fs::write(&candidate, log(versions.1, 'b', false))?;
        let result =
            crate::eval_compare::compare_skill_report_files(&baseline, &candidate, None, versions)?;
        assert_eq!(result["regressions"][0]["case"]["id"], "citation");
        fs::write(&original, old.replace("page numbers", "timestamps"))?;
        assert!(
            confirmation
                .preview
                .apply_reviewed(root, versions.0, Some(&result), None)
                .is_err()
        );
        fs::write(&original, old)?;
        review.comparison.result = Some(Ok(result));

        let ctx = egui::Context::default();
        install_style(&ctx, load_fonts());
        ctx.enable_accesskit();
        let mut frame = |events| {
            ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| app.skill_preview_window(ctx),
            )
        };
        let nodes = frame(vec![])
            .platform_output
            .accesskit_update
            .unwrap()
            .nodes;
        let target = nodes
            .iter()
            .find(|(_, node)| node.label() == Some("更新并关联评测"))
            .context("缺少更新确认动作")?
            .0;
        assert!(nodes.iter().any(|(_, node)| {
            node.label()
                .into_iter()
                .chain(node.value())
                .any(|value| value.contains("SKILL.md 变更"))
        }));
        frame(vec![egui::Event::AccessKitActionRequest(
            egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click,
                target,
                data: None,
            },
        )]);
        assert!(app.skill_preview.is_none());
        app.change_skill_version(&ctx, "document-check", SkillVersionAction::Review);
        let saved = app
            .eval_comparison
            .as_ref()
            .and_then(|dialog| dialog.result.as_ref())
            .and_then(|report| report.as_ref().ok())
            .context("缺少重新打开的评测记录")?;
        assert_eq!(
            saved["skill_versions"]["candidate"]["run_id"],
            "b".repeat(32)
        );
        assert_eq!(
            market::SkillPreview::installed(root, "document-check")?.document(),
            next
        );
        market::rollback_skill(root, "document-check")?;
        assert!(market::installed_skill_review(root, "document-check")?.is_none());
        app.change_skill_version(&ctx, "document-check", SkillVersionAction::History);
        let history = app
            .skill_version_history
            .as_ref()
            .context("缺少技能变更历史")?;
        assert_eq!(history.changes.len(), 2);
        assert!(history.changes[0].evaluated && history.changes[1].rollback);
        assert_eq!(history.changes[0].to, history.changes[1].from);
        let frame = ctx.run(Default::default(), |ctx| {
            history.show(ctx);
        });
        let nodes = frame.platform_output.accesskit_update.unwrap().nodes;
        for action in ["采用新版", "切换到上一版"] {
            assert!(nodes.iter().any(|(_, node)| {
                node.label().or_else(|| node.value()).is_some_and(|label| label.contains(action))
            }), "历史缺少{action}");
        }
        Ok(())
    }

    #[test]
    fn desktop_eval_comparison_installs_and_displays_core_report_results() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let root = directory.path();
        plugins::cli::launch(
            root,
            ["install", "eval-comparison"]
                .into_iter()
                .map(std::ffi::OsString::from),
        )?;
        let save = |name: &str, passed: bool, elapsed: u64| -> Result<PathBuf> {
            let output = root.join(name);
            let report = serde_json::json!({
                "dataset_sha256": crate::eval_compare::sha256(b"document-eval"),
                "cases": 1, "passed": u64::from(passed),
                "results": [{"id": "sample-2026", "elapsed_ms": elapsed, "passed": passed,
                    "run_status": "complete", "attachment_sha256": [crate::eval_compare::sha256(b"fixture")],
                    "broken_links": u64::from(!passed), "wrong_links": 0}]
            });
            fs::write(&output, format!("MOCON_DOCUMENT_EVAL_JSON={report}\n"))?;
            Ok(output)
        };
        let baseline = save("baseline.log", true, 100)?;
        let candidate = save("candidate.log", false, 200)?;
        let budget = root.join("budget.toml");
        fs::write(&budget, "version = 1\nmax_p95_elapsed_ms = 150\n")?;

        let mut app = App::open(root.into())?;
        app.show_market = false;
        let ctx = egui::Context::default();
        install_style(&ctx, load_fonts());
        ctx.enable_accesskit();
        click_plugin_action(&ctx, &mut app, "打开评测对照")?;
        let dialog = app.eval_comparison.as_mut().context("缺少评测对照面板")?;
        dialog.baseline = Some(baseline);
        dialog.candidate = Some(candidate);
        dialog.budget = Some(budget);
        click_plugin_action(&ctx, &mut app, "对照报告")?;

        let deadline = Instant::now() + Duration::from_secs(5);
        let mut labels = Vec::new();
        while Instant::now() < deadline {
            let output = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.plugin_page(ui));
            });
            if app
                .eval_comparison
                .as_ref()
                .is_some_and(|dialog| dialog.result.is_some())
            {
                labels = output
                    .platform_output
                    .accesskit_update
                    .unwrap()
                    .nodes
                    .into_iter()
                    .filter_map(|(_, node)| node.label().or_else(|| node.value()).map(str::to_owned))
                    .collect();
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let report = app
            .eval_comparison
            .as_mut()
            .unwrap()
            .result
            .take()
            .context("评测对照未返回")??;
        assert_eq!(
            report["case_counts"],
            serde_json::json!({"baseline_passed":1,"candidate_passed":0,"total":1})
        );
        assert_eq!(report["budget"]["checks"][0]["status"], "over_budget");
        assert!(labels.iter().any(|label| label.contains("发现回退")), "{labels:?}");
        assert!(labels.iter().any(|label| label.contains("断链增加")), "{labels:?}");
        assert!(labels.iter().any(|label| label.contains("超标")), "{labels:?}");

        app.eval_comparison = None;
        click_plugin_action(&ctx, &mut app, "批量评测")?;
        assert!(app.eval_batch.as_ref().is_some_and(|dialog| dialog.open));
        click_plugin_action(&ctx, &mut app, "关闭")?;
        assert!(app.eval_batch.as_ref().is_some_and(|dialog| !dialog.open));
        click_plugin_action(&ctx, &mut app, "批量评测")?;
        assert!(app.eval_batch.as_ref().is_some_and(|dialog| dialog.open));
        app.eval_comparison = Some(eval_comparison::Dialog::default());
        plugins::set_plugin_enabled(&root.join("plugins"), "eval-comparison", false)?;
        app.reload_plugins();
        assert!(app.eval_comparison.is_none() && app.eval_batch.is_none() && !app.eval_comparison_enabled);
        Ok(())
    }

    #[test]
    fn desktop_configures_an_installed_workflow_without_overwriting_other_fields() -> Result<()> {
        let root = tempfile::tempdir()?;
        let plugins_root = root.path().join("plugins");
        let id = "conversation-search";
        let plugin = plugins_root.join(id);
        fs::create_dir_all(&plugin)?;
        let path = plugin.join("plugin.toml");
        let manifest = include_str!("../../../plugins/conversation-search/plugin.toml")
            .replace("\r\n", "\n")
            .replace("recent_turns = 3", "recent_turns = 3 # 历史窗口")
            + "\n# 本机路由\n[history_budget.local]\nreserve_tokens = 1024\n";
        fs::write(&path, &manifest)?;
        let mut app = App::open(root.path().into())?;
        app.show_market = false;
        let ctx = egui::Context::default();
        install_style(&ctx, load_fonts());
        ctx.enable_accesskit();

        click_plugin_action(&ctx, &mut app, "3 轮")?;
        click_plugin_action(&ctx, &mut app, "6 轮")?;
        let saved = manifest.replace("recent_turns = 3", "recent_turns = 6");
        assert_eq!(fs::read_to_string(&path)?, saved);
        assert_eq!(
            plugins::workflow_by_id(&app.workflows, id)
                .unwrap()
                .recent_turns,
            Some(6)
        );

        let external = saved.replace("recent_turns = 6", "recent_turns = 7");
        fs::write(&path, &external)?;
        click_plugin_action(&ctx, &mut app, "6 轮")?;
        click_plugin_action(&ctx, &mut app, "5 轮")?;
        assert!(
            app.notice
                .as_ref()
                .is_some_and(|(text, error)| *error && text.contains("清单已修改"))
        );
        assert_eq!(fs::read_to_string(&path)?, external);
        assert!(
            plugins::save_conversation_history_turns(&plugins_root, id, Some(7), Some(0)).is_err()
        );
        assert_eq!(fs::read_to_string(&path)?, external);

        click_plugin_action(&ctx, &mut app, "重新加载")?;
        click_plugin_action(&ctx, &mut app, "7 轮")?;
        click_plugin_action(&ctx, &mut app, "默认（10 轮）")?;
        assert_eq!(
            fs::read_to_string(&path)?,
            external.replace("recent_turns = 7 # 历史窗口\n", "")
        );
        assert_eq!(
            plugins::workflow_by_id(&app.workflows, id)
                .unwrap()
                .recent_turns,
            None
        );
        Ok(())
    }

    #[test]
    fn desktop_provider_maintenance_applies_locally_and_to_the_shared_gateway() -> Result<()> {
        const KEY: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let profile = tempfile::tempdir()?;
        let root = profile.path();
        let directory = root.join("plugins/provider-maintenance");
        fs::create_dir_all(&directory)?;
        let manifest = directory.join("provider-maintenance.toml");
        let original = "version = 1\nkind = 'provider-maintenance'\npaused = [] # 保留注释\n";
        fs::write(&manifest, original)?;
        fs::write(root.join("models.toml"), "[providers.primary]\nbase_url='http://127.0.0.1:1/v1'\n\
            [providers.backup]\nbase_url='http://127.0.0.1:1/v1'\n\
            [routes]\nassistant=[{provider='primary',model='test'}, {provider='backup',model='test'}]\n")?;
        let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
        let address = listener.local_addr()?;
        drop(listener);
        fs::write(root.join("edge.toml"), format!("version=1\nlisten='{address}'\n\
            bearer_token_env='MOCON_TEST_MAINTENANCE_EDGE_TOKEN'\n"))?;
        fs::write(root.join("edge-admin.token"), KEY)?;

        let mut app = App::open(root.into())?;
        let ctx = egui::Context::default();
        app.configure_provider_maintenance(&ctx, "primary".into(), true);
        assert!(app.gateway.as_ref().unwrap().stats()["primary"].paused);
        assert!(fs::read_to_string(&manifest)?.contains("# 保留注释"));

        fs::write(&manifest, original)?;
        app.configure_provider_maintenance(&ctx, "backup".into(), true);
        assert!(app.notice.as_ref().is_some_and(|(note, error)| *error && note.contains("重新加载")));
        assert_eq!(fs::read_to_string(&manifest)?, original);
        app.reload_plugins();
        assert!(!app.gateway.as_ref().unwrap().stats()["primary"].paused);

        app.open_devices();
        let wait = |app: &mut App, ready: fn(&App) -> bool| -> Result<()> {
            let deadline = Instant::now() + Duration::from_secs(8);
            while !ready(app) {
                anyhow::ensure!(Instant::now() < deadline, "等待家庭节点：{:?}", app.notice);
                app.poll_devices(&ctx);
                app.poll_provider_maintenance(&ctx);
                std::thread::sleep(Duration::from_millis(10));
            }
            Ok(())
        };
        wait(&mut app, |app| app.devices.local_home().is_some())?;
        let client = reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(4)).build()?;
        let read_routes = || async {
            client.get(format!("http://{address}/v1/model-routes")).bearer_auth(KEY)
                .send().await?.error_for_status()?.json::<serde_json::Value>().await
        };
        for pause in [true, false] {
            app.configure_provider_maintenance(&ctx, "primary".into(), pause);
            wait(&mut app, |app| app.provider_maintenance_save.is_none())?;
            assert_eq!(app.gateway.as_ref().unwrap().stats()["primary"].paused, pause);
            let routes = app.runtime.block_on(read_routes())?;
            assert_eq!(routes["providers"]["primary"]["paused"].as_bool().unwrap_or(false), pause);
            assert_eq!(routes["routes"]["assistant"][0]["provider"], "primary");
        }
        app.stop_devices_for_exit();
        wait(&mut app, |app| !app.devices.sharing())?;
        assert_eq!(fs::read_to_string(&manifest)?, original);
        Ok(())
    }

    #[test]
    fn desktop_changes_live_queue_limit_without_reordering_pending_runs() -> Result<()> {
        use axum::{Json, Router, routing::post};
        use reqwest::StatusCode;
        use serde_json::{Value, json};
        use std::sync::Arc;
        use tokio::sync::Notify;

        const KEY: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let profile = tempfile::tempdir()?;
        let root = profile.path();
        let queue = root.join("plugins/local-queue");
        fs::create_dir_all(&queue)?;
        let manifest = queue.join("run-queue.toml");
        let original = "version = 1\nkind = 'run-queue'\nmax_pending = 2 # 家庭节点\n";
        fs::write(&manifest, original)?;
        let local = std::net::TcpListener::bind("127.0.0.1:0")?;
        let address = local.local_addr()?;
        drop(local);
        fs::write(root.join("edge.toml"), format!("version = 1\nlisten = '{address}'\nbearer_token_env = 'MOCON_TEST_QUEUE_EDGE_TOKEN'\n"))?;
        fs::write(root.join("edge-admin.token"), KEY)?;
        let upstream = std::net::TcpListener::bind("127.0.0.1:0")?;
        upstream.set_nonblocking(true)?;
        fs::write(root.join("models.toml"), format!(
            "[providers.local]\nbase_url = 'http://{}/v1'\n[routes]\nlocal = [{{provider = 'local', model = 'fixture'}}]\n",
            upstream.local_addr()?,
        ))?;
        let mut app = App::open(root.into())?;
        app.show_market = false;
        let ctx = egui::Context::default();
        install_style(&ctx, load_fonts());
        ctx.enable_accesskit();
        app.queue_limit_edit = Some(3);
        click_plugin_action(&ctx, &mut app, "保存等待上限")?;
        assert_eq!(fs::read_to_string(&manifest)?, original.replace("= 2", "= 3"));

        let release = Arc::new(Notify::new());
        let gate = release.clone();
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        let upstream_seen = seen.clone();
        let router = Router::new().route("/v1/chat/completions", post(move |Json(body): Json<Value>| {
            let gate = gate.clone();
            let upstream_seen = upstream_seen.clone();
            async move {
                let prompt = body["messages"].as_array().unwrap().last().unwrap()["content"].as_str().unwrap();
                upstream_seen.lock().unwrap().push(prompt.to_owned());
                if prompt == "占用执行槽" {
                    gate.notified().await;
                }
                Json(json!({"choices":[{"finish_reason":"stop","message":{"content":"已完成"}}]}))
            }
        }));
        let server = app.runtime.spawn(async move {
            axum::serve(tokio::net::TcpListener::from_std(upstream)?, router).await
        });
        app.open_devices();
        let wait = |app: &mut App, ready: fn(&App) -> bool| -> Result<()> {
            let deadline = Instant::now() + Duration::from_secs(8);
            while !ready(app) {
                anyhow::ensure!(Instant::now() < deadline, "等待家庭节点配置：{:?}", app.notice);
                app.poll_devices(&ctx);
                app.poll_queue_limit(&ctx);
                std::thread::sleep(Duration::from_millis(10));
            }
            Ok(())
        };
        wait(&mut app, |app| app.devices.local_home().is_some())?;
        let client = reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(4)).build()?;
        let base = format!("http://{address}/v1/runs");
        let submit = async |prompt: &str, key: &str| -> reqwest::Result<(StatusCode, Value)> {
            let reply = client.post(&base).bearer_auth(KEY).header("idempotency-key", key)
                .json(&json!({"prompt":prompt,"generic":true})).send().await?;
            Ok((reply.status(), reply.json().await?))
        };
        let (status, active) = app.runtime.block_on(submit("占用执行槽", "active"))?;
        assert_eq!(status, StatusCode::ACCEPTED);
        assert!(active.get("queue_wait").is_none());
        let (status, first) = app.runtime.block_on(submit("第一项", "first"))?;
        assert_eq!(status, StatusCode::ACCEPTED);
        assert_eq!(first["queue_wait"]["position"], 1);
        let (status, second) = app.runtime.block_on(submit("第二项", "second"))?;
        assert_eq!(status, StatusCode::ACCEPTED);
        assert_eq!(second["queue_wait"]["position"], 2);

        app.queue_limit_edit = Some(1);
        click_plugin_action(&ctx, &mut app, "保存等待上限")?;
        wait(&mut app, |app| app.queue_config.is_none())?;
        assert_eq!(fs::read_to_string(&manifest)?, original.replace("= 2", "= 1"));
        let (status, full) = app.runtime.block_on(submit("第三项", "overflow"))?;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(full["error"], "任务队列已满");

        fs::write(&manifest, original)?;
        app.queue_limit_edit = Some(4);
        click_plugin_action(&ctx, &mut app, "保存等待上限")?;
        wait(&mut app, |app| app.queue_config.is_none())?;
        assert!(app.notice.as_ref().is_some_and(|(note, error)| *error && note.contains("清单已修改")));
        assert_eq!(fs::read_to_string(&manifest)?, original);
        assert_eq!(app.queue_limit_edit, Some(4));
        assert_eq!(app.runtime.block_on(submit("第四项", "still-full"))?.0, StatusCode::CONFLICT);

        release.notify_one();
        let second_url = format!("{base}/{}", second["id"].as_str().unwrap());
        app.runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(8), async {
                loop {
                    let reply: Value = client.get(&second_url).bearer_auth(KEY).send().await?
                        .error_for_status()?.json().await?;
                    if reply["status"] == "complete" {
                        break Ok::<_, reqwest::Error>(());
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            }).await??;
            Ok::<_, anyhow::Error>(())
        })?;
        assert_eq!(*seen.lock().unwrap(), ["占用执行槽", "第一项", "第二项"]);
        app.stop_devices_for_exit();
        wait(&mut app, |app| !app.devices.sharing())?;
        server.abort();
        Ok(())
    }

    #[test]
    fn desktop_configures_knowledge_pages_while_shared() -> Result<()> {
        let profile = tempfile::tempdir()?;
        let root = profile.path();
        let plugin = root.join("plugins/local-knowledge");
        fs::create_dir_all(&plugin)?;
        let manifest = plugin.join("knowledge-pages.toml");
        let original = "version = 1\nkind = \"knowledge-pages\"\nreview = true # 保留复核注释\n";
        fs::write(&manifest, original)?;
        let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
        let address = listener.local_addr()?;
        drop(listener);
        fs::write(root.join("edge.toml"), format!(
            "version = 1\nlisten = '{address}'\nbearer_token_env = 'MOCON_TEST_EDGE_TOKEN'\n"
        ))?;
        let mut app = App::open(root.into())?;
        app.show_market = false;
        let turn = serde_json::from_value(serde_json::json!({
            "prompt":"质检清单", "model":"local", "reply":"使用最新版质检清单。",
            "status":"Complete", "attachments":[], "activities":[], "artifacts":[]
        }))?;
        let (_, saved) = app.history.begin(None, turn, &[])?;
        let ctx = egui::Context::default();
        install_style(&ctx, load_fonts());
        ctx.enable_accesskit();
        click_plugin_action(&ctx, &mut app, "启用知识页复核")?;
        assert_eq!(fs::read_to_string(&manifest)?, original.replace("review = true", "review = false"));

        app.open_devices();
        let wait = |app: &mut App, ready: fn(&App) -> bool| -> Result<()> {
            let until = Instant::now() + Duration::from_secs(8);
            while !ready(app) {
                anyhow::ensure!(Instant::now() < until, "知识页设置未生效：{:?}", app.notice);
                app.poll_devices(&ctx);
                app.poll_knowledge_options(&ctx);
                std::thread::sleep(Duration::from_millis(10));
            }
            Ok(())
        };
        wait(&mut app, |app| app.devices.local_home().is_some())?;
        let invite = app.runtime.block_on(app.devices.local_home().unwrap().invite(None))?;
        let code = invite.link.query_pairs().find(|(key, _)| key == "code").context("配对码缺失")?.1;
        let client = reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(4)).build()?;
        let base = format!("http://{address}/v1");
        let pair: serde_json::Value = app.runtime.block_on(async {
            client.post(format!("{base}/pair")).json(&serde_json::json!({"code": code, "name": "测试手机"}))
                .send().await?.error_for_status()?.json().await
        })?;
        let token = pair["token"].as_str().context("配对凭据缺失")?;
        let run = app.history.edge_run_id(saved.id)?.context("缺少共享运行标识")?;
        let fetch = |runtime: &tokio::runtime::Runtime, path: &str| -> Result<serde_json::Value> {
            Ok(runtime.block_on(async {
                client.get(format!("{base}{path}")).bearer_auth(token)
                    .send().await?.error_for_status()?.json().await
            })?)
        };
        assert_eq!(fetch(&app.runtime, "/capabilities")?["knowledge_review"], false);
        assert!(fetch(&app.runtime, &format!("/runs/{run}"))?["knowledge_available"].is_null());

        fs::write(&manifest, original)?;
        click_plugin_action(&ctx, &mut app, "允许归档普通答复")?;
        wait(&mut app, |app| app.notice.as_ref().is_some_and(|(text, error)| *error && text.contains("清单已修改")))?;
        assert_eq!(fs::read_to_string(&manifest)?, original);
        click_plugin_action(&ctx, &mut app, "重新加载")?;
        click_plugin_action(&ctx, &mut app, "允许归档普通答复")?;
        wait(&mut app, |app| app.knowledge_plugin.as_ref().is_some_and(|plugin| plugin.options.archive_answers))?;
        assert_eq!(fs::read_to_string(manifest)?, format!("{original}archive_answers = true\n"));
        assert!(app.execution_lock.is_none());
        assert_eq!(fetch(&app.runtime, "/capabilities")?["knowledge_review_issues"], true);
        assert_eq!(fetch(&app.runtime, &format!("/runs/{run}"))?["knowledge_available"], true);
        let page: serde_json::Value = app.runtime.block_on(async {
            client.put(format!("{base}/runs/{run}/knowledge")).bearer_auth(token)
                .send().await?.error_for_status()?.json().await
        })?;
        assert_eq!(page["answer"], "使用最新版质检清单。");
        app.stop_devices_for_exit();
        wait(&mut app, |app| !app.devices.sharing())?;
        Ok(())
    }

    #[test]
    fn desktop_selected_text_plugin_runs_on_original_text() -> Result<()> {
        let root = tempfile::tempdir()?;
        plugins::native_file::install_test_text_tool(root.path())?;
        let mut app = App::open(root.path().into())?;
        assert!(app.gateway.is_none());
        app.show_market = false;
        app.draft.workflow = Some("text-stats".into());
        let prompt = "  请处理这段文字：设计评审\n保留第二行。  ";
        app.draft.text = prompt.into();
        let ctx = egui::Context::default();
        install_style(&ctx, load_fonts());
        ctx.enable_accesskit();
        let title = app
            .selected_workflow()
            .context("缺少测试工作流")?
            .title
            .clone();
        click_plugin_action(&ctx, &mut app, &format!("停用{title}"))?;
        assert!(app.selected_workflow().is_none());
        assert!(
            plugins::run_text_tool(&root.path().join("plugins"), "text-stats", prompt)
                .is_err_and(|error| error.to_string() == "工作流已停用")
        );
        app.start(&ctx);
        assert!(app.turns.is_empty());
        assert_eq!(app.draft.text, prompt);
        click_plugin_action(&ctx, &mut app, &format!("启用{title}"))?;
        app.start(&ctx);
        let record = app.history.turn(app.turns[0].id)?;
        assert!(app.draft.text.is_empty());
        assert_eq!(record.turn.prompt, prompt);
        assert_eq!(record.turn.workflow_id.as_deref(), Some("text-stats"));
        assert!(matches!(record.turn.status, RunStatus::Complete));
        let artifact = &record.turn.artifacts[0];
        assert_eq!(artifact.name, plugins::native_file::TEXT_RESULT);
        assert_eq!(artifact.content, prompt);
        app.open_preview(&ctx, PreviewSource::Artifact(record.id, 0));
        assert!(!app.previews.is_empty());
        Ok(())
    }

    #[test]
    fn first_saved_chat_model_returns_to_the_existing_draft() -> Result<()> {
        let root = tempfile::tempdir()?;
        let mut app = App::open(root.path().into())?;
        app.page = Page::Models;
        app.draft.text = "第一条消息".into();

        app.save_config();

        assert!(app.page == Page::Task && app.focus_composer);
        assert_eq!(app.draft.text, "第一条消息");
        assert_eq!(app.model, "local");
        app.page = Page::Models;
        app.save_config();
        assert!(app.page == Page::Models);
        Ok(())
    }

    #[test]
    fn model_plugin_reload_adds_a_working_task_route_and_removes_it() -> Result<()> {
        let root = tempfile::tempdir()?;
        let mut app = App::open(root.path().into())?;
        assert!(app.gateway.is_none());

        let upstream = std::net::TcpListener::bind("127.0.0.1:0")?;
        upstream.set_nonblocking(true)?;
        let sample = include_str!("../../../examples/ollama/model.toml");
        let manifest = sample.replace("127.0.0.1:11434", &upstream.local_addr()?.to_string());
        let plugin = root.path().join("plugins/ollama");
        fs::create_dir(&plugin)?;
        fs::write(plugin.join("model.toml"), &manifest)?;
        let invalid = root.path().join("plugins/invalid");
        fs::create_dir(&invalid)?;
        fs::write(
            invalid.join("model.toml"),
            sample.replace("http://", "file://"),
        )?;
        app.reload_plugins();
        assert_eq!(app.plugin_errors.len(), 1);
        assert_eq!(app.model, "ollama/qwen");
        assert_eq!(app.model_plugins.len(), 1);
        assert!(app.workflows.is_empty());

        app.runtime.spawn(async move {
            let router = Router::new()
                .route("/api/show", post(|Json(body): Json<Value>| async move {
                    let capabilities = match body["model"].as_str() {
                        Some("embed-only") => json!(["embedding"]),
                        Some("local-vision:2b") => json!(["completion", "tools", "vision"]),
                        model => panic!("unexpected model query {model:?}"),
                    };
                    Json(json!({"capabilities": capabilities}))
                }))
                .route("/v1/chat/completions", post(|Json(body): Json<Value>| async move {
                    let answer = match body["model"].as_str() {
                        Some("qwen3.5:4b") => "收到",
                        Some("local-vision:2b") => "已切换",
                        model => panic!("unexpected routed model {model:?}"),
                    };
                    assert_eq!(body["stream"], true);
                    let event = json!({"choices":[{"delta":{"content":answer},"finish_reason":"stop"}]});
                    ([("content-type", "text/event-stream")], format!("data: {event}\n\ndata: [DONE]\n\n"))
                }));
            let listener = tokio::net::TcpListener::from_std(upstream).unwrap();
            axum::serve(listener, router).await.unwrap();
        });
        app.draft.text = "测试模型插件".into();
        let ctx = egui::Context::default();
        app.start(&ctx);
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.job.is_some() && Instant::now() < deadline {
            app.poll_job(&ctx);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(app.job.is_none());
        let turns = app.history.turns(app.selected.context("任务未启动")?)?;
        assert_eq!(turns[0].turn.reply, "收到");
        assert_eq!(turns[0].turn.model, "ollama/qwen");

        for model in ["embed-only", "local-vision:2b"] {
            app.start_ollama_selection(&ctx, model.into());
            let deadline = Instant::now() + Duration::from_secs(5);
            while app.ollama_selection.is_some() && Instant::now() < deadline {
                app.poll_ollama_selection(&ctx);
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(app.ollama_selection.is_none());
            if model == "embed-only" {
                assert!(!plugin.join(OllamaSelection::FILE).exists());
            }
        }
        assert_eq!(app.model, OLLAMA_SELECTED_ROUTE);
        assert_eq!(fs::read_to_string(plugin.join("model.toml"))?, manifest);
        assert!(!root.path().join("models.toml").exists());
        app.draft.text = "测试切换后的模型".into();
        app.start(&ctx);
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.job.is_some() && Instant::now() < deadline {
            app.poll_job(&ctx);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(app.job.is_none());
        let turns = app
            .history
            .turns(app.selected.context("切换后未启动任务")?)?;
        let latest = turns.last().context("切换后缺少任务记录")?;
        assert_eq!(latest.turn.reply, "已切换");
        assert_eq!(latest.turn.model, OLLAMA_SELECTED_ROUTE);

        app.config = plugins::MODEL_SAMPLE.replace("\nlocal = [", "\nz-local = [");
        app.save_config();
        assert!(
            app.gateway
                .as_ref()
                .unwrap()
                .routes()
                .contains_key("z-local")
        );
        let reopened = App::open(root.path().into())?;
        assert_eq!(reopened.model, "z-local");
        let target = &reopened.gateway.as_ref().unwrap().routes()[OLLAMA_SELECTED_ROUTE][0];
        assert_eq!(target.model, "local-vision:2b");
        assert_eq!(target.tools, Some(true));
        assert_eq!(target.vision, Some(true));
        let response = reopened
            .runtime
            .block_on(reopened.gateway.as_ref().unwrap().request(
                model_gateway::Endpoint::Chat,
                json!({"model": OLLAMA_SELECTED_ROUTE, "stream": true}),
            ))
            .map_err(|error| anyhow::anyhow!(error.message))?;
        assert!(
            reopened
                .runtime
                .block_on(response.response.text())?
                .contains("已切换")
        );
        assert!(
            reopened
                .gateway
                .as_ref()
                .unwrap()
                .routes()
                .contains_key("ollama/qwen")
        );
        fs::remove_file(plugin.join("model.toml"))?;
        fs::remove_file(plugin.join(OllamaSelection::FILE))?;
        fs::remove_dir(plugin)?;
        app.reload_plugins();
        assert_eq!(app.model, "z-local");
        assert_eq!(app.gateway.as_ref().unwrap().routes().len(), 1);
        assert!(app.model_plugins.is_empty());
        Ok(())
    }

    #[test]
    fn brand_uses_screen_pixels_when_the_display_scale_changes() {
        let ctx = egui::Context::default();
        let source_id = egui::Id::new(LOGO_TEXTURE);
        let cache_id = source_id.with(24.0_f32.to_bits());
        let logo = image::load_from_memory(LOGO).unwrap().into_rgba8();
        ctx.data_mut(|data| data.insert_temp(source_id, std::sync::Arc::new(logo)));

        for (scale, pixels) in [(1.0, 24), (2.0, 48)] {
            ctx.set_pixels_per_point(scale);
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| brand(ui, 24.0));
            });
            let (width, texture) = ctx
                .data(|data| data.get_temp::<(u32, egui::TextureHandle)>(cache_id))
                .unwrap();
            assert_eq!(width, pixels);
            assert_eq!(texture.size(), [pixels as usize; 2]);
        }
    }

    #[test]
    fn completed_run_notification_is_atomic_and_opens_the_original_turn() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("plugins/run-notifications");
        fs::create_dir_all(&path)?;
        fs::write(
            path.join("notifications.toml"),
            include_str!("../../../examples/run-notifications/notifications.toml"),
        )?;
        let mut app = App::open(directory.path().into())?;
        assert!(app.notifications.is_some());
        let turn: Turn = serde_json::from_value(serde_json::json!({
            "prompt": "后台任务", "model": "local", "attachments": [], "reply": "",
            "activities": [], "artifacts": [], "status": "Running"
        }))?;
        let (task, mut original) = app.history.begin(None, turn.clone(), &[])?;
        let (_, later) = app.history.begin(Some(task), turn, &[])?;
        original.turn.status = RunStatus::Complete;

        let db = rusqlite::Connection::open(&app.history_path)?;
        db.execute_batch(
            "CREATE TRIGGER fail_notification BEFORE INSERT ON run_notifications
             BEGIN SELECT RAISE(ABORT, 'notification test failure'); END;",
        )?;
        assert!(
            app.history
                .save_job_update(&original, app.notifications)
                .is_err()
        );
        assert!(matches!(
            app.history.turn(original.id)?.turn.status,
            RunStatus::Running
        ));
        assert!(app.history.recent_notifications(false)?.is_empty());
        db.execute_batch("DROP TRIGGER fail_notification")?;

        app.history.save_job_update(&original, app.notifications)?;
        app.history.save_job_update(&original, app.notifications)?;
        let notifications = app.history.recent_notifications(false)?;
        assert_eq!(notifications.len(), 1);
        let item = &notifications[0];
        assert_ne!(item.turn, later.id);
        let _edge_lock = app.execution_lock.take();
        assert!(app.tasks.is_empty());
        let ctx = egui::Context::default();
        app.open_system_notification(
            &ctx,
            RunLink {
                task: item.task,
                turn: later.id,
            },
        );
        assert_ne!(app.scroll_to_record, Some(later.id));
        app.open_system_notification(
            &ctx,
            RunLink {
                task: item.task,
                turn: item.turn,
            },
        );
        assert_eq!(app.selected, Some(task));
        assert_eq!(app.scroll_to_record, Some(original.id));
        assert!(app.tasks.iter().any(|item| item.id == task));
        Ok(())
    }

    #[test]
    fn tasks_open_history_until_new_task_is_chosen() -> Result<()> {
        let root = tempfile::tempdir()?;
        let mut app = App::open(root.path().into())?;
        assert!(app.page == Page::Task);
        let turn: Turn = serde_json::from_value(serde_json::json!({
            "prompt": "复检计划", "model": "local", "attachments": [], "reply": "周二复检",
            "activities": [], "artifacts": [], "status": "Complete"
        }))?;
        let (task, _) = app.history.begin(None, turn, &[])?;
        app.select(Some(task));
        app.open_tasks();
        assert!(app.page == Page::History);
        assert_eq!(app.selected, Some(task));
        app.new_task();
        assert!(app.page == Page::Task);
        assert!(app.selected.is_none());
        app.history.edit_task(task, None, None, Some(true))?;
        drop(app);
        let app = App::open(root.path().into())?;
        assert!(app.page == Page::History);
        assert!(app.tasks.is_empty());
        Ok(())
    }

    #[test]
    fn archive_view_hides_and_restores_tasks_without_losing_their_history() -> Result<()> {
        let root = tempfile::tempdir()?;
        let mut app = App::open(root.path().into())?;
        let turn: Turn = serde_json::from_value(serde_json::json!({
            "prompt": "复检计划", "model": "local", "attachments": [], "reply": "周二复检",
            "activities": [], "artifacts": [], "status": "Complete"
        }))?;
        let (task, original) = app.history.begin(None, turn, &[])?;
        app.select_task(Some(task), false);
        app.archive_task(task);
        assert!(app.tasks.is_empty());
        app.open_saved_run(task, original.id);
        assert!(app.show_archived);
        assert_eq!(app.scroll_to_record, Some(original.id));
        assert_eq!(app.turns[0].turn.reply, "周二复检");
        app.archive_task(task);
        assert!(app.tasks.is_empty());
        app.show_task_archive(false);
        assert_eq!(app.tasks[0].id, task);

        let path = app.history_path.clone();
        drop(app);
        // Read-only opening also works when an older database lacks the archive table.
        rusqlite::Connection::open(&path)?.execute("DROP TABLE archived_tasks", [])?;
        let legacy = History::open_read_only(&path)?;
        assert_eq!(legacy.task_list(Some(false))?[0].id, task);
        assert!(legacy.task_list(Some(true))?.is_empty());
        Ok(())
    }

    #[test]
    fn conversation_citation_scrolls_to_the_saved_source() -> Result<()> {
        let root = tempfile::tempdir()?;
        let mut app = App::open(root.path().into())?;
        let turn: Turn = serde_json::from_value(serde_json::json!({
            "prompt": "之前的决定", "model": "local", "attachments": [], "reply": "周二复检",
            "activities": [], "artifacts": [], "status": "Complete"
        }))?;
        let (task, original) = app.history.begin(None, turn.clone(), &[])?;
        let reference = ConversationReference {
            record: original.id,
            reply: true,
            line: 1,
        };
        let mut followup = turn;
        followup.activities.push(run::Activity {
            elapsed_ms: 0,
            reply_offset: None,
            attachment_read: None,
            kind: ActivityKind::Tool {
                title: "回查本段对话".into(),
                ok: true,
                preview: Some(ToolPreview::ConversationHits(vec![
                    crate::store::ConversationHit {
                        reference,
                        text: "周二复检".into(),
                        truncated: false,
                    },
                ])),
            },
        });
        let (_, current) = app.history.begin(Some(task), followup, &[])?;
        app.select_task(Some(task), false);
        let ctx = egui::Context::default();
        app.open_citation(
            &ctx,
            current.id,
            Citation::Conversation(ConversationReference {
                line: 2,
                ..reference
            }),
        );
        assert_eq!(app.scroll_to_record, None);
        app.open_citation(&ctx, current.id, Citation::Conversation(reference));
        assert_eq!(app.scroll_to_record, Some(original.id));
        assert!(!app.scroll_to_last);
        Ok(())
    }

    #[test]
    fn desktop_navigation_groups_pages_and_history_only_builds_visible_tasks() -> Result<()> {
        let root = tempfile::tempdir()?;
        let mut app = App::open(root.path().into())?;
        app.draft.text = "未发送的草稿".into();
        let turn: Turn = serde_json::from_value(serde_json::json!({
            "prompt": "Task 1", "model": "local", "attachments": [], "reply": "完成",
            "activities": [], "artifacts": [], "status": "Complete"
        }))?;
        app.history.begin(None, turn, &[])?;
        app.tasks = (1..=1000)
            .map(|id| Task {
                id,
                title: format!("Task {id}"),
                pinned: id == 1,
            })
            .collect();
        let ctx = egui::Context::default();
        install_style(&ctx, load_fonts());
        let logo = image::load_from_memory(LOGO)?.into_rgba8();
        ctx.data_mut(|data| {
            data.insert_temp(egui::Id::new(LOGO_TEXTURE), std::sync::Arc::new(logo))
        });
        ctx.enable_accesskit();
        let frame = |app: &mut App, events| {
            let output = ctx
                .run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(900.0, 620.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        app.sidebar(ctx);
                        app.section_tabs(ctx);
                        if app.page == Page::History {
                            egui::CentralPanel::default().show(ctx, |ui| app.task_history(ui));
                        } else if app.page == Page::Devices {
                            egui::CentralPanel::default().show(ctx, |ui| app.show_devices(ui));
                        }
                    },
                )
                .platform_output;
            (output.accesskit_update.unwrap().nodes, output.commands)
        };
        let click = |app: &mut App, label| -> Result<_> {
            let (target, node) = frame(app, vec![])
                .0
                .into_iter()
                .find(|(_, node)| node.label() == Some(label))
                .with_context(|| format!("未显示 {label}"))?;
            assert!(node.bounds().context("导航缺少位置")?.y1 <= 620.0);
            Ok(frame(
                app,
                vec![egui::Event::AccessKitActionRequest(
                    egui::accesskit::ActionRequest {
                        action: egui::accesskit::Action::Click,
                        target,
                        data: None,
                    },
                )],
            ))
        };
        let (nodes, _) = frame(&mut app, vec![]);
        assert!(nodes.iter().all(|(_, node)| node.label() != Some("更多")));
        let logo = nodes
            .iter()
            .find(|(_, node)| {
                node.role() == egui::accesskit::Role::Link
                    && node.label() == Some("打开 Mocon 官网")
            })
            .and_then(|(_, node)| node.bounds())
            .context("官网链接缺少位置")?;
        let pos = egui::pos2(((logo.x0 + logo.x1) / 2.0) as f32, (logo.y0 + 8.0) as f32);
        let pointer = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(
            &mut app,
            vec![egui::Event::PointerMoved(pos), pointer(true)],
        );
        let (_, commands) = frame(&mut app, vec![pointer(false)]);
        assert!(commands.iter().any(|command| {
            matches!(command, egui::OutputCommand::OpenUrl(link) if link.url == "https://mocon.cc/")
        }));
        app.memory = true;
        let (nodes, _) = click(&mut app, "更多")?;
        assert!(nodes.iter().any(|(_, node)| node.label() == Some("记忆")));
        assert!(nodes.iter().all(|(_, node)| {
            !matches!(
                node.label(),
                Some("预制流程" | "插件" | "本地数据" | "模型设置")
            )
        }));
        click(&mut app, "更多")?;
        click(&mut app, "设置")?;
        assert!(app.page == Page::Models);
        click(&mut app, "插件")?;
        assert!(app.page == Page::Plugins);
        click(&mut app, "本地数据")?;
        assert!(app.page == Page::Storage);
        click(&mut app, "模型")?;
        assert!(app.page == Page::Models);

        let (nodes, _) = click(&mut app, "任务")?;
        assert!(app.page == Page::History);
        assert!(nodes.iter().any(|(_, node)| node.label() == Some("Task 1")));
        assert!(nodes.iter().any(|(_, node)| node.label() == Some("Task 2")));
        assert!(
            !nodes
                .iter()
                .any(|(_, node)| node.label() == Some("Task 1000"))
        );

        app.search_query = "Task 1000".into();
        app.search_results = vec![(app.tasks[999].clone(), Some(42))];
        click(&mut app, "Task 1000")?;
        assert!(app.page == Page::Task);
        assert_eq!(app.selected, Some(1000));
        assert_eq!(app.scroll_to_record, Some(42));
        assert!(
            frame(&mut app, vec![])
                .0
                .iter()
                .all(|(_, node)| node.label() != Some("粘贴加入"))
        );
        click(&mut app, "任务")?;
        click(&mut app, "新任务")?;
        assert!(app.page == Page::Task);
        assert_eq!(app.selected, None);
        assert_eq!(app.draft.text, "未发送的草稿");
        let (nodes, _) = click(&mut app, "连接设备")?;
        assert!(app.page == Page::Devices);
        assert!(!app.devices.sharing());
        for label in ["粘贴加入", "开启共享并生成邀请"] {
            assert!(nodes.iter().any(|(_, node)| node.label() == Some(label)));
        }
        Ok(())
    }

    #[test]
    fn changing_task_examples_keeps_a_user_edited_draft() -> Result<()> {
        let root = tempfile::tempdir()?;
        let mut app = App::open(root.path().into())?;
        let first = STARTERS[0].2;
        let second = STARTERS[1].2;
        app.use_starter(first);
        app.use_starter(second);
        assert_eq!(app.draft.text, second);
        app.draft.text.push_str(" 重启步骤");
        let edited = app.draft.text.clone();
        app.use_starter(first);
        assert_eq!(app.draft.text, format!("{edited}\n\n{first}"));
        assert!(app.focus_composer);
        Ok(())
    }

    #[test]
    fn waiting_question_controls_support_native_accessibility_actions() -> Result<()> {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let frame = |question: &run::Question, events| {
            let mut answer = None;
            let output = ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let id = egui::Id::new(question.id);
                        answer = if question.plan.is_empty() {
                            question_input(ui, id, question)
                        } else {
                            question_actions(ui, id, question, true, true).0
                        };
                    });
                },
            );
            (
                output.platform_output.accesskit_update.unwrap().nodes,
                serde_json::to_value(answer).unwrap(),
            )
        };
        for multi_select in [false, true] {
            let question: run::Question = serde_json::from_value(serde_json::json!({
                "id": if multi_select {2} else {1}, "text":"核对什么？",
                "options":["数量","日期"], "multi_select":multi_select,
                "call":"check", "remaining_ms":1000,
            }))?;
            let (nodes, selected) = frame(&question, vec![]);
            assert!(selected.is_null());
            let click = |label| -> Result<egui::Event> {
                let (target, _) = nodes
                    .iter()
                    .find(|(_, node)| node.label() == Some(label))
                    .context("选项未出现在无障碍树")?;
                Ok(egui::Event::AccessKitActionRequest(
                    egui::accesskit::ActionRequest {
                        action: egui::accesskit::Action::Click,
                        target: *target,
                        data: None,
                    },
                ))
            };
            frame(&question, vec![click("数量")?]);
            let (_, selected) = frame(&question, vec![click("日期")?]);
            let expected = if multi_select {
                serde_json::json!(["数量", "日期"])
            } else {
                serde_json::json!("日期")
            };
            assert_eq!(selected, expected);
        }
        let question: run::Question = serde_json::from_value(serde_json::json!({
            "id":3, "text":"确认执行计划", "plan":["核对原件","生成正文"],
            "call":"plan", "remaining_ms":1000,
        }))?;
        let (nodes, initial) = frame(&question, vec![]);
        assert!(initial.is_null());
        assert!(
            nodes
                .iter()
                .any(|(_, node)| node.value() == Some("1. 核对原件"))
        );
        let (target, _) = nodes
            .into_iter()
            .find(|(_, node)| node.label() == Some("确认并执行"))
            .context("缺少计划确认按钮")?;
        let (_, selected) = frame(
            &question,
            vec![egui::Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    action: egui::accesskit::Action::Click,
                    target,
                    data: None,
                },
            )],
        );
        assert_eq!(selected, serde_json::json!({"action":"approve"}));
        Ok(())
    }

    #[test]
    fn thread_reuses_offscreen_layout_and_jumps_to_a_saved_turn() -> Result<()> {
        let root = tempfile::tempdir()?;
        let mut app = App::open(root.path().into())?;
        let turn = Turn {
            prompt: String::new(),
            model: "test".into(),
            workflow: None,
            workflow_id: None,
            retry_of: None,
            reply_version: None,
            attachments: Vec::new(),
            images: Vec::new(),
            documents: Vec::new(),
            reply: "Example reply with enough text to wrap. ".repeat(30),
            activities: Vec::new(),
            artifacts: Vec::new(),
            status: RunStatus::Complete,
            checkpoint: None,
            interrupted_reply: String::new(),
        };
        app.turns = (1..=24)
            .map(|id| Record {
                id,
                turn: Turn {
                    prompt: format!("Question {id}"),
                    ..turn.clone()
                },
            })
            .collect();
        let ctx = egui::Context::default();
        install_style(&ctx, load_fonts());
        ctx.enable_accesskit();
        let frame = |app: &mut App, width: f32| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 600.0),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| app.thread(ui));
                },
            )
            .platform_output
            .accesskit_update
            .unwrap()
            .nodes
        };
        assert!(
            frame(&mut app, 900.0)
                .iter()
                .any(|(_, node)| node.value() == Some("Question 24"))
        );
        assert_eq!(app.turn_heights.len(), 24);
        let height = app.turn_heights[&1];
        assert!(
            !frame(&mut app, 900.0)
                .iter()
                .any(|(_, node)| node.value() == Some("Question 24"))
        );
        frame(&mut app, 500.0);
        assert!(app.turn_heights[&1] > height);
        app.scroll_to_record = Some(24);
        frame(&mut app, 500.0);
        frame(&mut app, 500.0);
        assert!(
            frame(&mut app, 500.0)
                .iter()
                .any(|(_, node)| node.value() == Some("Question 24"))
        );
        Ok(())
    }

    #[test]
    #[ignore = "add a built filens converter-core.wasm through MOCON_FILENS_CORE"]
    fn installed_filens_converts_rtf_to_text() -> Result<()> {
        let core = std::env::var_os("MOCON_FILENS_CORE").context("需要 filens WASM 路径")?;
        let dir = tempfile::tempdir()?;
        let plugin = dir.path().join("plugins/filens");
        fs::create_dir_all(&plugin)?;
        fs::write(
            plugin.join("processor.toml"),
            include_str!("../../../examples/filens/processor.toml"),
        )?;
        fs::copy(core, plugin.join("converter-core.wasm"))?;
        let path = dir.path().join("notes.rtf");
        fs::write(&path, br"{\rtf1\ansi Release notes\par Check backups\par}")?;
        let mut app = App::open(dir.path().into())?;
        assert!(app.plugin_errors.is_empty(), "{:?}", app.plugin_errors);
        app.attach_paths(vec![path]);
        let ctx = egui::Context::default();
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.attachment_import.is_some() && Instant::now() < deadline {
            app.poll_attachments(&ctx);
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(app.notice.is_none(), "{:?}", app.notice);
        let attachment = app.draft.attachments.first().context("文档导入未完成")?;
        assert_eq!(attachment.name, "notes.rtf");
        let text = attachment.text().context("没有提取到正文")?;
        assert!(
            text.contains("Release notes") && text.contains("Check backups"),
            "{text}"
        );
        let original_preview = attachment.document.as_ref().context("缺少版式副本")?;
        let record = Turn {
            prompt: "检查发布记录".into(),
            model: "local".into(),
            workflow: None,
            workflow_id: None,
            retry_of: None,
            reply_version: None,
            attachments: vec![attachment.name.clone()],
            images: vec![],
            documents: vec![],
            reply: String::new(),
            activities: vec![],
            artifacts: vec![],
            status: RunStatus::Complete,
            checkpoint: None,
            interrupted_reply: String::new(),
        };
        let (task, _) = app.history.begin(None, record, &app.draft.attachments)?;
        let reopened = History::open(&dir.path().join("history.sqlite3"))?;
        let record = reopened.turns(task)?.pop().context("缺少任务记录")?;
        let restored = reopened
            .attachments(&record)?
            .pop()
            .context("缺少附件副本")?;
        let preview = restored.document.as_ref().context("历史版式不可用")?;
        assert_eq!(preview.format, run::DocumentFormat::Docx);
        assert_eq!(preview.bytes, original_preview.bytes);
        assert_eq!(restored.text(), Some(text));
        Ok(())
    }

    #[test]
    fn resize_edges_leave_content_draggable_and_clickable() {
        use egui::viewport::ResizeDirection as Direction;

        let rect = egui::Rect::from_min_size(egui::pos2(5.0, 10.0), [900.0, 620.0].into());
        assert!(resize_edge(rect, egui::pos2(270.0, 27.0)).is_none());
        assert!(resize_edge(rect, egui::pos2(910.0, 300.0)).is_none());
        assert_eq!(
            resize_edge(rect, egui::pos2(6.0, 11.0)).unwrap().0,
            Direction::NorthWest
        );
        assert_eq!(
            resize_edge(rect, egui::pos2(903.0, 308.0)).unwrap().0,
            Direction::East
        );
        assert_eq!(
            resize_edge(rect, egui::pos2(902.0, 627.0)).unwrap().0,
            Direction::SouthEast
        );
    }

    #[test]
    fn drop_is_consumed_once_into_the_current_draft() -> Result<()> {
        let root = tempfile::tempdir()?;
        let file = root.path().join("notes.txt");
        let body = "会议记录\n".repeat(4_096);
        fs::write(&file, &body)?;
        let mut app = App::open(root.path().join("workspace"))?;
        let input = egui::RawInput {
            dropped_files: vec![egui::DroppedFile {
                path: Some(file),
                ..Default::default()
            }],
            ..Default::default()
        };
        let ctx = egui::Context::default();
        let _ = ctx.run(input, |ctx| {
            app.receive_file_drops(ctx);
            app.receive_file_drops(ctx);
        });
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.attachment_import.is_some() && Instant::now() < deadline {
            app.poll_attachments(&ctx);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(app.draft.attachments.len(), 1);
        assert_eq!(app.draft.attachments[0].name, "notes.txt");
        assert_eq!(app.draft.attachments[0].text(), Some(body.as_str()));
        assert!(app.turns.is_empty());
        Ok(())
    }

    #[test]
    fn failed_task_can_retry_and_reuse_saved_attachments() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let upstream = std::net::TcpListener::bind("127.0.0.1:0")?;
        upstream.set_nonblocking(true)?;
        fs::write(
            dir.path().join("models.toml"),
            format!(
                r#"
            [providers.test]
            base_url = "http://{}/v1"
            [routes]
            original = [{{provider = "test", model = "upstream"}}]
            other = [{{provider = "test", model = "fallback"}}]
        "#,
                upstream.local_addr()?
            ),
        )?;
        let file = dir.path().join("notes.txt");
        fs::write(&file, "saved attachment")?;
        let mut app = App::open(dir.path().into())?;
        let server = Router::new()
            .route("/v1/chat/completions", post(mock_retry))
            .with_state("saved attachment");
        app.runtime.spawn(async move {
            let listener = tokio::net::TcpListener::from_std(upstream).unwrap();
            axum::serve(listener, server).await.unwrap();
        });
        let attachment = Attachment::read(&file)?;
        let (task_id, record) = app.history.begin(
            None,
            Turn {
                prompt: "Summarize notes".into(),
                model: "original".into(),
                workflow: None,
                workflow_id: None,
                retry_of: None,
                reply_version: None,
                attachments: vec![attachment.name.clone()],
                images: vec![],
                documents: vec![],
                reply: String::new(),
                activities: vec![],
                artifacts: vec![],
                status: RunStatus::Failed("no route earlier".into()),
                checkpoint: None,
                interrupted_reply: String::new(),
            },
            &[attachment],
        )?;
        fs::remove_file(file)?;
        app.select(Some(task_id));
        app.model = "other".into();
        app.draft.text = "unfinished draft".into();
        let ctx = egui::Context::default();
        app.retry_last(&ctx);
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.job.is_some() && Instant::now() < deadline {
            app.poll_job(&ctx);
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(app.job.is_none());
        assert_eq!(app.draft.text, "unfinished draft");
        app.reuse_prompt(0);
        assert_eq!(app.draft.text, "unfinished draft");
        app.draft.text.clear();
        app.reuse_prompt(0);
        assert_eq!(app.draft.text, "Summarize notes");
        assert_eq!(app.draft.attachments[0].text(), Some("saved attachment"));
        assert_eq!(app.turns.len(), 2);
        assert_eq!(app.turns[1].turn.retry_of, Some(record.id));
        assert!(matches!(app.turns[0].turn.status, RunStatus::Failed(_)));
        assert!(matches!(app.turns[1].turn.status, RunStatus::Complete));
        app.history.rename(task_id, "Release notes")?;
        assert!(app.history.rename(task_id, "bad\nname").is_err());
        let (other_task, _) =
            app.history
                .begin(None, record.turn.clone(), &app.draft.attachments)?;
        app.history.pin(task_id, true)?;
        let history = History::open(&dir.path().join("history.sqlite3"))?;
        let tasks = history.tasks()?;
        assert!(tasks[0].pinned);
        assert_eq!(tasks[0].title, "Release notes");
        assert_eq!(history.search("Summarize", false)?[0].0.id, task_id);
        for query in ["NOTES.TXT", "saved attachment"] {
            let matches = history.search(query, false)?;
            assert_eq!(matches[0].0.id, task_id);
            assert_eq!(matches[0].1, Some(app.turns[1].id));
        }
        history.pin(task_id, false)?;
        assert_eq!(history.tasks()?[0].id, other_task);
        let turns = history.turns(task_id)?;
        assert_eq!(turns[1].turn.attachments, ["notes.txt"]);
        assert_eq!(turns[1].turn.reply, "retry finished");
        app.select(None);
        app.draft.text = "继续询问这份资料".into();
        app.attach_history_file(record.id, 0);
        assert_eq!(app.draft.text, "继续询问这份资料");
        assert_eq!(app.draft.attachments[0].text(), Some("saved attachment"));
        app.select(Some(task_id));
        let saved = dir.path().join("backup.sqlite3");
        let attachment = app.history.attachments(&app.turns[1])?.remove(0);
        let mut archived = app.turns[1].clone();
        archived.turn.artifacts.push(Artifact {
            name: "已保存.md".into(),
            content: "历史产物".into(),
            comparison: None,
            image: None,
            video: None,
            document: None,
            template: None,
        });
        app.history.save(&archived)?;
        let mut reader = App::open(dir.path().into())?;
        assert!(reader.execution_lock.is_none());
        reader.select(Some(task_id));
        reader.start(&ctx);
        assert!(reader.job.is_none());
        assert_eq!(
            reader.history.attachments(&archived)?[0].text(),
            attachment.text()
        );
        assert_eq!(reader.turns[1].turn.artifacts[0].content, "历史产物");
        History::backup(&reader.history_path, &saved)?;
        assert!(History::backup(&reader.history_path, &saved).is_err());
        assert!(History::restore(&saved, dir.path()).is_err());
        drop(reader);
        drop(app);
        assert!(App::open(dir.path().into())?.execution_lock.is_some());
        let damaged = tempfile::tempdir()?;
        let sqlite = damaged.path().join("history.sqlite3");
        fs::write(&sqlite, b"damaged sqlite file")?;
        assert!(App::open(damaged.path().into()).is_err());
        assert!(History::restore(&sqlite, damaged.path()).is_err());
        History::restore(&saved, damaged.path())?;
        let mut recovered = App::open(damaged.path().into())?;
        recovered.select(Some(task_id));
        assert!(recovered.execution_lock.is_some());
        assert_eq!(fs::read(&sqlite)?, b"damaged sqlite file");
        assert_eq!(recovered.turns[1].turn.artifacts[0].content, "历史产物");
        Ok(())
    }

    #[test]
    fn explicit_intent_beats_automatic_routing_and_ambiguous_plugins() -> Result<()> {
        let root = tempfile::tempdir()?;
        let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
        fs::write(
            root.path().join("models.toml"),
            format!(
                "[providers.local]\nbase_url='http://{}/v1'\n[routes]\nlocal=[{{provider='local',model='fixture',tools=true}}]\n",
                listener.local_addr()?,
            ),
        )?;
        let install = |name: &str| -> Result<()> {
            let path = root.path().join("plugins").join(name);
            fs::create_dir_all(&path)?;
            fs::write(
                path.join("plugin.toml"),
                include_str!("../../../examples/compare-quotes/plugin.toml"),
            )?;
            Ok(())
        };
        install("compare-quotes")?;
        let mut app = App::open(root.path().into())?;
        app.draft.text = quote::PROMPT.into();
        let ctx = egui::Context::default();
        assert!(app.gateway.is_some());
        assert_eq!(app.selected_workflow().unwrap().id, "compare-quotes");
        app.start(&ctx);
        assert!(app.job.is_none());
        assert!(app.notice.as_ref().unwrap().0.contains(quote::ATTACHMENTS));
        app.draft.generic = true;
        assert!(app.selected_workflow().is_none());
        install("second-quotes")?;
        app.reload_plugins();
        app.draft.generic = false;
        assert!(app.selected_workflow().is_none());
        app.start(&ctx);
        assert!(app.job.is_none());
        let issue = &app.notice.as_ref().unwrap().0;
        assert!(issue.contains("对应多个工作流") && issue.contains("second-quotes"));
        assert_eq!(app.draft.text, quote::PROMPT);
        app.draft.workflow = Some("second-quotes".into());
        assert_eq!(app.selected_workflow().unwrap().id, "second-quotes");
        Ok(())
    }

    #[test]
    fn unreadable_turn_preserves_search_and_access_to_other_artifacts() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let mut app = App::open(directory.path().into())?;
        let writer = rusqlite::Connection::open(&app.history_path)?;
        writer.execute("INSERT INTO tasks(id, title) VALUES (1, '报价')", [])?;
        let saved = json!({
            "prompt": "核对报价", "model": "test", "workflow": null, "attachments": [],
            "reply": "已核对", "activities": [], "status": "Complete",
            "artifacts": [{"name": "核对结果.md", "content": "固定价格"}]
        })
        .to_string();
        writer.execute(
            "INSERT INTO turns(id, task_id, data) VALUES (1, 1, ?1)",
            [saved.as_str()],
        )?;
        let backup = directory.path().join("verified.sqlite3");
        History::backup(&app.history_path, &backup)?;
        writer.execute(
            "INSERT INTO turns(id, task_id, data) VALUES (2, 1, ?1)",
            ["{损坏"],
        )?;
        app.refresh_tasks();
        app.select(Some(1));
        assert_eq!(app.turns.len(), 1);
        assert_eq!(app.turns[0].turn.artifacts[0].content, "固定价格");
        assert!(matches!(&app.notice, Some((message, true)) if message.contains("编号 2")));
        assert_eq!(app.history.search("固定价格", false)?[0].1, Some(1));
        assert!(app.history.turns(1).is_err());

        let old_path = app.history_path.clone();
        assert!(crate::store::HistoryBackup::open(&old_path)?.preview_restore().is_err());
        assert!(app.execution_lock.is_some());
        let backup_writer = rusqlite::Connection::open(&backup)?;
        backup_writer.pragma_update(None, "journal_mode", "WAL")?;
        let ctx = egui::Context::default();
        install_style(&ctx, load_fonts());
        ctx.enable_accesskit();
        app.restore_preview = Some(history_recovery::RestorePreview::open(backup, &ctx)?);
        let frame = |app: &mut App, events| -> Result<egui::FullOutput> {
            let mut selected = None;
            let output = ctx.run(egui::RawInput { events, ..Default::default() }, |ctx| {
                let writable = app.can_restore();
                selected = history_recovery::RestorePreview::show(&mut app.restore_preview, ctx, writable);
            });
            if let Some(backup) = selected {
                app.restore_history(backup)?;
            }
            Ok(output)
        };
        let deadline = Instant::now() + Duration::from_secs(5);
        let confirm = loop {
            let nodes = frame(&mut app, Vec::new())?.platform_output.accesskit_update.unwrap().nodes;
            if nodes.iter().any(|(_, node)| node.label().or_else(|| node.value()) == Some("1 项任务 · 1 条运行记录")) {
                break nodes.iter().find(|(_, node)| node.label() == Some("确认恢复历史"))
                    .context("找不到恢复确认")?.0;
            }
            anyhow::ensure!(Instant::now() < deadline, "备份恢复预览未就绪");
            std::thread::sleep(Duration::from_millis(10));
        };
        assert!(app.restore.is_none());
        assert_eq!(History::path(directory.path())?, old_path);
        backup_writer.execute("UPDATE tasks SET title = '预览后才写入'", [])?;
        frame(&mut app, vec![egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action: egui::accesskit::Action::Click,
            target: confirm,
            data: None,
        })])?;
        assert!(app.restore.is_some() && app.execution_lock.is_none());
        assert!(App::open(directory.path().into())?.execution_lock.is_none());
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.restore.is_some() && Instant::now() < deadline {
            app.poll_storage(&ctx);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(app.restore.is_none() && app.restored, "{:?}", app.notice);
        let original: String =
            writer.query_row("SELECT data FROM turns WHERE id = 2", [], |row| row.get(0))?;
        assert_eq!(original, "{损坏");
        let mut reopened = App::open(directory.path().into())?;
        assert_ne!(reopened.history_path, old_path);
        assert!(reopened.execution_lock.is_some());
        assert_eq!(reopened.tasks[0].title, "报价");
        reopened.select(Some(1));
        assert_eq!(reopened.turns.len(), 1);
        assert_eq!(reopened.turns[0].turn.artifacts[0].content, "固定价格");
        Ok(())
    }

    #[test]
    fn busy_history_blocks_dispatch_and_offline_resume_keeps_saved_input() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
        let address = listener.local_addr()?;
        drop(listener);
        fs::write(
            dir.path().join("models.toml"),
            format!(
                "[providers.test]\nbase_url = \"http://{address}/v1\"\n[routes]\ntest = [{{provider = \"test\", model = \"offline\"}}]"
            ),
        )?;
        let mut app = App::open(dir.path().into())?;
        app.draft.text = "保留已提交的输入".into();
        let ctx = egui::Context::default();
        app.start(&ctx);
        let writer = rusqlite::Connection::open(&app.history_path)?;
        writer.execute_batch("BEGIN IMMEDIATE")?;
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.job.is_some() && Instant::now() < deadline {
            app.poll_job(&ctx);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(app.pending_save.is_some());
        assert_eq!(app.gateway.as_ref().unwrap().stats()["test"].attempts, 0);
        let task = app.selected.unwrap();
        assert!(matches!(
            app.history.turns(task)?[0].turn.status,
            RunStatus::Running
        ));
        writer.execute_batch("ROLLBACK")?;
        app.retry_pending_save();
        assert!(app.pending_save.is_none());
        app.relaunch_last(&ctx, true);
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.job.is_some() && Instant::now() < deadline {
            app.poll_job(&ctx);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(app.job.is_none());
        assert_eq!(app.gateway.as_ref().unwrap().stats()["test"].attempts, 2);
        let stored = app.history.turns(task)?;
        assert_eq!(stored.len(), 1);
        assert!(
            matches!(&stored[0].turn.status, RunStatus::Failed(cause) if cause.contains("连接失败"))
        );
        assert_eq!(stored[0].turn.prompt, "保留已提交的输入");
        app.relaunch_last(&ctx, true);
        app.page = Page::Storage;
        install_style(&ctx, load_fonts());
        ctx.enable_accesskit();
        let header = ctx.run(Default::default(), |ctx| {
            app.header(ctx, true);
        });
        let stop = header
            .platform_output
            .accesskit_update
            .and_then(|tree| {
                tree.nodes
                    .into_iter()
                    .find_map(|(id, node)| (node.label() == Some("停止任务")).then_some(id))
            })
            .context("本地数据页未提供停止任务按钮")?;
        let input = egui::RawInput {
            events: vec![egui::Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    action: egui::accesskit::Action::Click,
                    target: stop,
                    data: None,
                },
            )],
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            app.header(ctx, true);
        });
        assert!(app.job.is_none());
        assert!(matches!(
            app.history.turns(task)?[0].turn.status,
            RunStatus::Stopped
        ));
        Ok(())
    }

    #[test]
    fn forced_exit_before_model_headers_resumes_with_saved_input() -> Result<()> {
        const PROFILE: &str = "MOCON_TEST_DISPATCH_PROFILE_82CA";
        const LIMIT: Duration = Duration::from_secs(12);
        let ctx = egui::Context::default();
        if let Some(profile) = std::env::var_os(PROFILE) {
            let mut app = App::open(profile.into())?;
            app.draft.text = "整理交付日期".into();
            app.draft.workflow = Some("test-transform".into());
            app.draft.attachments.push(Attachment::from_bytes(
                "notes.txt".into(),
                b"2026-12-31".to_vec(),
            )?);
            app.start(&ctx);
            let until = Instant::now() + LIMIT;
            while app.job.is_some() && Instant::now() < until {
                app.poll_job(&ctx);
                std::thread::sleep(Duration::from_millis(10));
            }
            anyhow::bail!("测试进程在收到强制退出信号前结束");
        }

        let dir = tempfile::tempdir()?;
        let plugin = dir.path().join("plugins/test-transform");
        fs::create_dir_all(&plugin)?;
        fs::write(
            plugin.join("plugin.toml"),
            r#"
version = 1
title = "测试转换"
description = "检查工具失败后的执行"
instructions = "如有必要，可用转换工具。"
tool_description = "转换文本"
"#,
        )?;
        fs::write(
            plugin.join("tool.wasm"),
            wat::parse_str(
                r#"(module
            (memory (export "memory") 1)
            (func (export "buffer") (result i32) i32.const 16)
            (func (export "run") (param i32) (result i32)
                (loop br 0) i32.const 0))"#,
            )?,
        )?;

        let runtime = tokio::runtime::Runtime::new()?;
        let listener = runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))?;
        let address = listener.local_addr()?;
        fs::write(
            dir.path().join("models.toml"),
            format!(
                r#"
[providers.test]
base_url = "http://{address}/v1"
[providers.backup]
base_url = "http://{address}/v1"
[routes]
test = [{{provider = "test", model = "fake"}}, {{provider = "backup", model = "fallback", tools = true}}]
"#,
            ),
        )?;
        let (requests, observed) = std::sync::mpsc::sync_channel(1);
        runtime.spawn(async move {
            let received = std::sync::atomic::AtomicUsize::new(0);
            let router = Router::new().route("/v1/chat/completions", post({
                let received = std::sync::Arc::new(received);
                move |Json(body): Json<Value>| {
                    let count = received.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let requests = requests.clone();
                    async move {
                        if count == 0 {
                            assert_eq!(body["model"], "fake");
                            requests.send(()).unwrap();
                            return std::future::pending::<Json<Value>>().await;
                        }
                        assert_eq!(body["model"], "fallback");
                        let last = body["messages"].as_array().unwrap().last().unwrap();
                        let (name, args) = match count {
                            1 => ("plugin_transform", json!({"text": "sample"})),
                            2 => {
                                assert!(last["content"].as_str().unwrap().contains("工具失败"));
                                ("read_attachment", json!({"index": 1}))
                            }
                            3 => {
                                assert_eq!(last["content"], "2026-12-31");
                                ("draft_artifact", json!({"name": "交付.md", "content": "2026-12-31"}))
                            }
                            _ => {
                                assert_eq!(last["tool_call_id"], "3");
                                return Json(json!({"choices": [{
                                    "message": {"content": "已整理日期。"}, "finish_reason": "stop"
                                }]}));
                            }
                        };
                        Json(json!({"choices": [{
                            "message": {"tool_calls": [{"id": count.to_string(), "type": "function",
                                "function": {"name": name, "arguments": args.to_string()}
                            }]}, "finish_reason": "tool_calls"
                        }]}))
                    }
                }
            }));
            axum::serve(listener, router).await.unwrap();
        });

        let mut child = std::process::Command::new(std::env::current_exe()?)
            .args([
                "--exact",
                "ui::tests::forced_exit_before_model_headers_resumes_with_saved_input",
            ])
            .env(PROFILE, dir.path())
            .stdout(std::process::Stdio::null())
            .spawn()?;
        let dispatched = observed.recv_timeout(LIMIT);
        let killed = child.kill();
        let status = child.wait()?;
        dispatched.context("模拟服务未收到首次请求")?;
        killed?;
        assert!(!status.success());

        let recovery_started = Instant::now();
        let mut reopened = App::open(dir.path().into())?;
        assert!(reopened.execution_lock.is_some());
        reopened.select(Some(reopened.tasks[0].id));
        let original = &reopened.turns[0];
        assert!(matches!(original.turn.status, RunStatus::Running));
        assert!(
            original
                .turn
                .checkpoint
                .as_ref()
                .unwrap()
                .summary()
                .contains("路由请求 1/12")
        );
        assert_eq!(
            original
                .turn
                .checkpoint
                .as_ref()
                .unwrap()
                .pending_step()
                .as_deref(),
            Some("模型请求 test / fake")
        );
        let id = original.id;
        reopened.relaunch_last(&ctx, true);
        let until = Instant::now() + LIMIT;
        while reopened.job.is_some() && Instant::now() < until {
            reopened.poll_job(&ctx);
            std::thread::sleep(Duration::from_millis(10));
        }
        let stored = reopened.history.turns(reopened.selected.unwrap())?;
        assert_eq!(stored.len(), 1);
        let record = &stored[0];
        assert_eq!(record.id, id);
        assert!(matches!(record.turn.status, RunStatus::Complete));
        assert_eq!(record.turn.artifacts.len(), 1);
        assert_eq!(record.turn.artifacts[0].content, "2026-12-31");
        assert!(
            record
                .turn
                .checkpoint
                .as_ref()
                .unwrap()
                .pending_step()
                .is_none()
        );
        assert!(
            record
                .turn
                .activities
                .iter()
                .any(|event| matches!(event.kind, ActivityKind::Tool { ok: false, .. }))
        );
        assert!(
            record
                .turn
                .checkpoint
                .as_ref()
                .unwrap()
                .summary()
                .contains("路由请求 5/12")
        );
        println!(
            "recovery_ms={:.1}",
            recovery_started.elapsed().as_secs_f64() * 1000.0
        );
        Ok(())
    }

    async fn mock_retry(
        State(expected): State<&'static str>,
        Json(body): Json<Value>,
    ) -> Json<Value> {
        assert_eq!(body["model"], "upstream");
        let messages = body["messages"].as_array().unwrap();
        let last = messages.last().unwrap();
        if last["role"] == "tool" {
            assert_eq!(last["content"], expected);
            return Json(
                json!({"choices": [{"message": {"content": "retry finished"}, "finish_reason": "stop"}]}),
            );
        }
        assert!(
            last["content"]
                .as_str()
                .unwrap()
                .starts_with("Summarize notes")
        );
        Json(json!({"choices": [{"message": {
            "tool_calls": [{"id": "read", "type": "function", "function": {
                "name": "read_attachment", "arguments": "{\"index\":1}"
            }}]
        }, "finish_reason": "tool_calls"}]}))
    }
}

fn settings(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.with_layout(Layout::top_down(Align::Center), |ui| {
                narrow(ui, 748.0, |ui| {
                    ui.add_space(12.0);
                    content(ui);
                })
            });
        });
}

fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(theme::paper())
        .stroke(Stroke::new(1.0, theme::line()))
        .shadow(theme::card_shadow())
        .corner_radius(14)
        .inner_margin(14)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

fn notification_row(ui: &mut Ui, title: &str, status: &str, time: &str) -> bool {
    let mut open = false;
    card(ui, |ui| {
        open = ui.button(title).on_hover_text("打开本次运行").clicked();
        ui.label(
            RichText::new(format!("{status} · {time}"))
                .size(DETAIL_SIZE)
                .color(theme::muted()),
        );
    });
    ui.add_space(7.0);
    open
}

fn history_row(ui: &mut Ui, text: &str, selected: bool) -> egui::Response {
    let text = RichText::new(text)
        .size(CONTROL_SIZE)
        .color(if selected { theme::accent() } else { theme::ink() });
    let mut button = egui::Button::new(text)
        .stroke(Stroke::NONE)
        .frame_when_inactive(selected)
        .wrap_mode(egui::TextWrapMode::Truncate)
        .min_size([ui.available_width(), NAV_ROW_HEIGHT].into())
        .corner_radius(7);
    if selected {
        button = button.fill(theme::tint());
    }
    let response = ui.add(button);
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect,
            7,
            Stroke::new(2.0, theme::accent()),
            egui::StrokeKind::Inside,
        );
    }
    response
}

fn quiet_action(ui: &mut Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).size(DETAIL_SIZE).color(theme::muted()))
            .min_size([0.0, 25.0].into()),
    )
}

fn plugin_enable_button(ui: &mut Ui, title: &str, enable: bool, editable: bool) -> bool {
    let label = if enable { "启用" } else { "停用" };
    let button = ui.add_enabled(editable, egui::Button::new(label));
    button.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            button.enabled(),
            format!("{label}{title}"),
        )
    });
    button.clicked()
}

fn plugin_move_button(ui: &mut Ui, title: &str, restore: bool, movable: bool) -> bool {
    let label = if restore { "恢复" } else { "移出" };
    let button = ui
        .add_enabled(movable, egui::Button::new(label).small())
        .on_disabled_hover_text("可在空闲的本机主实例中操作");
    button.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            button.enabled(),
            format!("{label}{title}"),
        )
    });
    button.clicked()
}

enum SkillVersionAction {
    Update,
    Github,
    Rollback,
    Review,
    Origin,
    History,
}

fn skill_version_menu(
    ui: &mut Ui,
    title: &str,
    has_previous: bool,
    editable: bool,
    eval_enabled: bool,
    skill: (&Path, &str),
) -> Option<SkillVersionAction> {
    let show_history = eval_enabled && has_previous;
    ui.add_enabled_ui(editable || show_history, |ui| {
        let menu = ui.menu_button("版本", |ui| {
            if ui
                .add_enabled(editable, egui::Button::new("更新技能…"))
                .clicked()
            {
                ui.close();
                return Some(SkillVersionAction::Update);
            }
            if ui
                .add_enabled(editable, egui::Button::new("GitHub 来源与更新…"))
                .clicked()
            {
                ui.close();
                return Some(SkillVersionAction::Github);
            }
            if show_history {
                if ui
                    .add_enabled(editable, egui::Button::new("查看本版评测"))
                    .clicked()
                {
                    ui.close();
                    return Some(SkillVersionAction::Review);
                }
                if editable
                    && market::installed_skill_origin(skill.0, skill.1).ok().flatten().is_some()
                    && ui.button("查看本版复盘出处").clicked()
                {
                    ui.close();
                    return Some(SkillVersionAction::Origin);
                }
                if ui.button("查看变更历史").clicked() {
                    ui.close();
                    return Some(SkillVersionAction::History);
                }
            }
            if ui
                .add_enabled(editable && has_previous, egui::Button::new("切换到上一版"))
                .clicked()
            {
                ui.close();
                return Some(SkillVersionAction::Rollback);
            }
            None
        });
        menu.response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::Button,
                menu.response.enabled(),
                format!("{title}版本"),
            )
        });
        menu.inner.flatten()
    })
    .inner
}

fn rail_button(ui: &mut Ui, icon: Icon, label: &str, selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size([66.0, 60.0].into(), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    if selected {
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_description("当前入口"));
    }
    let center = egui::pos2(rect.center().x, rect.top() + 19.0);
    if selected || response.hovered() || response.is_pointer_button_down_on() {
        ui.painter().rect_filled(
            egui::Rect::from_center_size(center, [54.0, 32.0].into()),
            16,
            if selected { theme::rail_selected() } else { theme::rail_hover() },
        );
    }
    if selected {
        let bar = egui::Rect::from_center_size(
            egui::pos2(rect.left() + 2.0, center.y),
            [3.0, 19.0].into(),
        );
        ui.painter().rect_filled(bar, 2, theme::accent());
    }
    let color = if selected { theme::accent() } else { theme::rail_muted() };
    draw_icon(ui, icon, center, color);
    ui.painter().text(
        egui::pos2(rect.center().x, rect.top() + 46.0),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::proportional(13.0),
        if selected { theme::rail_ink() } else { theme::rail_muted() },
    );
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            12,
            Stroke::new(2.0, theme::rail_selected()),
            egui::StrokeKind::Inside,
        );
    }
    response
}

fn brand(ui: &mut Ui, size: f32) {
    let ctx = ui.ctx();
    let scale = ctx.pixels_per_point();
    let pixels = (size * scale).round().max(1.0) as u32;
    let source_id = egui::Id::new(LOGO_TEXTURE);
    let cache_id = source_id.with(size.to_bits());
    let cached = ctx.data(|data| data.get_temp::<(u32, egui::TextureHandle)>(cache_id));
    let texture = if let Some((_, texture)) = cached.filter(|(width, _)| *width == pixels) {
        texture
    } else {
        let Some(logo) =
            ctx.data(|data| data.get_temp::<std::sync::Arc<image::RgbaImage>>(source_id))
        else {
            return;
        };
        let mut bitmap = image::imageops::resize(&*logo, pixels, pixels, image::imageops::Lanczos3);
        if pixels <= 48 {
            let sharpened = image::imageops::unsharpen(&bitmap, 0.65, 3);
            for (pixel, detail) in bitmap.pixels_mut().zip(sharpened.pixels()) {
                if pixel.0[3] == u8::MAX {
                    pixel.0[..3].copy_from_slice(&detail.0[..3]);
                }
            }
        }
        let texture = ctx.load_texture(
            LOGO_TEXTURE,
            egui::ColorImage::from_rgba_premultiplied([pixels as usize; 2], bitmap.as_raw()),
            egui::TextureOptions::LINEAR,
        );
        ctx.data_mut(|data| data.insert_temp(cache_id, (pixels, texture.clone())));
        texture
    };
    ui.add(egui::Image::new(&texture).fit_to_exact_size(Vec2::splat(pixels as f32 / scale)));
}

fn titlebar(
    ctx: &egui::Context,
    show_window_controls: bool,
    fill: Color32,
    content: impl FnOnce(&mut Ui) -> egui::Rect,
) -> egui::Rect {
    egui::TopBottomPanel::top("header")
        .exact_height(TITLEBAR_HEIGHT)
        .show_separator_line(true)
        .frame(
            Frame::new()
                .fill(fill)
                .inner_margin(egui::Margin::symmetric(12, 0)),
        )
        .show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if show_window_controls {
                        window_controls(ui);
                    }
                    content(ui)
                })
                .inner
            })
            .inner
        })
        .inner
}

fn window_controls(ui: &mut Ui) {
    use egui::ViewportCommand as Command;

    if cfg!(target_os = "macos") {
        return;
    }
    let close = ui
        .scope(|ui| {
            ui.visuals_mut().widgets.hovered.weak_bg_fill = theme::error_surface();
            icon_button(ui, Icon::Close, "关闭窗口", true, None)
        })
        .inner;
    if close.clicked() {
        ui.ctx().send_viewport_cmd(Command::Close);
    }
    let maximized = ui.input(|input| input.viewport().maximized == Some(true));
    let (icon, label) = if maximized {
        (Icon::Restore, "还原窗口")
    } else {
        (Icon::Maximize, "最大化窗口")
    };
    if icon_button(ui, icon, label, true, None).clicked() {
        ui.ctx().send_viewport_cmd(Command::Maximized(!maximized));
    }
    if icon_button(ui, Icon::Minimize, "最小化窗口", true, None).clicked() {
        ui.ctx().send_viewport_cmd(Command::Minimized(true));
    }
}

#[derive(Default)]
struct WindowChrome {
    #[cfg(windows)]
    native: Option<native_chrome::HitTest>,
    #[cfg(target_os = "macos")]
    vibrant: bool,
}

impl WindowChrome {
    fn new(creation: &eframe::CreationContext<'_>) -> Self {
        #[cfg(not(any(windows, target_os = "macos")))]
        let _ = creation;
        Self {
            #[cfg(windows)]
            native: native_chrome::HitTest::install(creation),
            #[cfg(target_os = "macos")]
            vibrant: mac_chrome::install_vibrancy(creation).is_some(),
        }
    }

    fn tint(&self, color: Color32) -> Color32 {
        #[cfg(target_os = "macos")]
        if self.vibrant {
            return Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 160);
        }
        color
    }

    fn clear_color(&self) -> [f32; 4] {
        #[cfg(target_os = "macos")]
        if self.vibrant {
            return [0.0; 4];
        }
        theme::canvas().to_normalized_gamma_f32()
    }

    fn title(&self, ui: &mut Ui, title: &str) -> egui::Rect {
        let (rect, _) = ui.allocate_exact_size(
            [
                ui.available_width().max(0.0),
                TITLEBAR_HEIGHT - 2.0 * RESIZE_EDGE,
            ]
            .into(),
            egui::Sense::hover(),
        );
        if !title.is_empty() {
            let mut title_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(rect.shrink2([9.0, 0.0].into()))
                    .layout(Layout::left_to_right(Align::Center)),
            );
            title_ui.add(
                egui::Label::new(heading(title, BODY_SIZE))
                    .selectable(false)
                    .truncate(),
            );
        }
        self.drag_zone(ui, rect, "header-title")
    }

    fn drag_zone(&self, ui: &Ui, rect: egui::Rect, id: &str) -> egui::Rect {
        #[cfg(windows)]
        if self.native.is_some() {
            return rect.intersect(ui.clip_rect());
        }
        drag_window(ui, rect, id);
        rect
    }

    fn update(&self, ctx: &egui::Context, title: egui::Rect, active: bool) {
        #[cfg(not(target_os = "macos"))]
        if ctx.input(|input| {
            let viewport = input.viewport();
            viewport.fullscreen != Some(true) && viewport.maximized != Some(true)
        }) {
            ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("window-edge"),
            ))
            .rect_stroke(
                ctx.viewport_rect(),
                0.0,
                Stroke::new(ctx.pixels_per_point().recip(), theme::line()),
                egui::StrokeKind::Inside,
            );
        }
        #[cfg(windows)]
        if let Some(hit_test) = &self.native {
            hit_test.update(ctx, title, active);
            return;
        }
        let _ = title;
        if active && !cfg!(target_os = "macos") {
            resize_window(ctx);
        }
    }
}

#[cfg(target_os = "macos")]
mod mac_chrome {
    use objc2::{MainThreadMarker, define_class, msg_send, rc::Retained};
    use objc2_app_kit::{
        NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAutoresizingMaskOptions,
        NSView, NSVisualEffectBlendingMode, NSVisualEffectMaterial, NSVisualEffectView,
        NSWindowOrderingMode,
    };
    use objc2_foundation::NSPoint;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    define_class!(
        #[unsafe(super(NSVisualEffectView))]
        #[thread_kind = objc2::MainThreadOnly]
        struct WindowBackdrop;

        impl WindowBackdrop {
            #[unsafe(method(hitTest:))]
            fn hit_test(&self, _point: NSPoint) -> *mut NSView {
                std::ptr::null_mut()
            }
        }
    );

    pub(super) fn install_vibrancy(creation: &eframe::CreationContext<'_>) -> Option<()> {
        let mtm = MainThreadMarker::new()?;
        let RawWindowHandle::AppKit(window) = creation.window_handle().ok()?.as_raw() else {
            return None;
        };
        // The creation context still owns this AppKit view and we are on the main thread.
        let content = unsafe { window.ns_view.cast::<NSView>().as_ref() };
        let backdrop: Retained<WindowBackdrop> =
            unsafe { msg_send![mtm.alloc::<WindowBackdrop>(), initWithFrame: content.bounds()] };
        backdrop.setMaterial(NSVisualEffectMaterial::Sidebar);
        backdrop.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
        if let Some(appearance) = NSAppearance::appearanceNamed(unsafe { NSAppearanceNameAqua }) {
            backdrop.setAppearance(Some(&appearance));
        }
        backdrop.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        content.addSubview_positioned_relativeTo(&backdrop, NSWindowOrderingMode::Below, None);
        Some(())
    }
}

fn drag_window(ui: &Ui, rect: egui::Rect, id: &str) {
    let drag = ui.interact(
        rect,
        ui.make_persistent_id(id),
        egui::Sense::click_and_drag(),
    );
    if drag.double_clicked_by(egui::PointerButton::Primary) {
        let maximized = ui.input(|input| input.viewport().maximized == Some(true));
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    } else if drag.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
}

fn resize_window(ctx: &egui::Context) {
    let hit = ctx.input(|input| {
        let viewport = input.viewport();
        if viewport.maximized == Some(true) || viewport.fullscreen == Some(true) {
            return None;
        }
        let (direction, cursor) = resize_edge(input.viewport_rect(), input.pointer.hover_pos()?)?;
        Some((
            direction,
            cursor,
            input.pointer.button_pressed(egui::PointerButton::Primary),
        ))
    });
    if let Some((direction, cursor, pressed)) = hit {
        ctx.set_cursor_icon(cursor);
        if pressed {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(direction));
        }
    }
}

fn resize_edge(
    rect: egui::Rect,
    pointer: egui::Pos2,
) -> Option<(egui::viewport::ResizeDirection, egui::CursorIcon)> {
    use egui::{CursorIcon as Cursor, viewport::ResizeDirection as Direction};

    if !rect.contains(pointer) {
        return None;
    }
    let x = i8::from(pointer.x > rect.right() - RESIZE_EDGE)
        - i8::from(pointer.x < rect.left() + RESIZE_EDGE);
    let y = i8::from(pointer.y > rect.bottom() - RESIZE_EDGE)
        - i8::from(pointer.y < rect.top() + RESIZE_EDGE);
    Some(match (x, y) {
        (-1, -1) => (Direction::NorthWest, Cursor::ResizeNwSe),
        (1, -1) => (Direction::NorthEast, Cursor::ResizeNeSw),
        (-1, 1) => (Direction::SouthWest, Cursor::ResizeNeSw),
        (1, 1) => (Direction::SouthEast, Cursor::ResizeNwSe),
        (-1, _) => (Direction::West, Cursor::ResizeHorizontal),
        (1, _) => (Direction::East, Cursor::ResizeHorizontal),
        (_, -1) => (Direction::North, Cursor::ResizeVertical),
        (_, 1) => (Direction::South, Cursor::ResizeVertical),
        _ => return None,
    })
}

#[cfg(windows)]
mod native_chrome {
    use super::{egui, resize_edge};
    use egui::viewport::ResizeDirection as Direction;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::{cell::Cell, rc::Rc};
    use windows::Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::ScreenToClient,
        UI::{
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::{
                DefWindowProcW, GetClientRect, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION,
                HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, IsZoomed, WM_NCDESTROY,
                WM_NCHITTEST, WM_NCLBUTTONDOWN,
            },
        },
    };

    #[derive(Clone, Copy)]
    struct Layout {
        title: egui::Rect,
        pixels_per_point: f32,
    }

    type Regions = Cell<Option<Layout>>;

    pub(super) struct HitTest(Rc<Regions>);

    impl HitTest {
        pub(super) fn install(creation: &eframe::CreationContext<'_>) -> Option<Self> {
            let RawWindowHandle::Win32(handle) = creation.window_handle().ok()?.as_raw() else {
                return None;
            };
            let window = HWND(handle.hwnd.get() as *mut _);
            let regions = Rc::new(Cell::new(None));
            // The UI thread and the HWND each own a reference. The callback releases
            // the window's reference at destruction, even if the app has already dropped.
            let state = Rc::into_raw(Rc::clone(&regions));
            if !unsafe { SetWindowSubclass(window, Some(window_proc), 0, state as usize) }.as_bool()
            {
                drop(unsafe { Rc::from_raw(state) });
                return None;
            }
            Some(Self(regions))
        }

        pub(super) fn update(&self, ctx: &egui::Context, title: egui::Rect, active: bool) {
            let fullscreen = ctx.input(|input| input.viewport().fullscreen == Some(true));
            self.0.set((active && !fullscreen).then(|| Layout {
                title,
                pixels_per_point: ctx.pixels_per_point(),
            }));
        }
    }

    unsafe extern "system" fn window_proc(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        id: usize,
        data: usize,
    ) -> LRESULT {
        let state = data as *const Regions;
        match message {
            WM_NCHITTEST => {
                // Copy the geometry on the UI thread so this callback never locks egui.
                if let Some(layout) = unsafe { (*state).get() }
                    && let Some(hit) = hit_test(window, lparam, layout)
                {
                    return LRESULT(hit as isize);
                }
            }
            WM_NCLBUTTONDOWN if wparam.0 == HTCAPTION as usize => {
                // Winit posts a dummy mouse move here that interrupts caption dragging.
                return unsafe { DefWindowProcW(window, message, wparam, lparam) };
            }
            WM_NCDESTROY => {
                if unsafe { RemoveWindowSubclass(window, Some(window_proc), id) }.as_bool() {
                    drop(unsafe { Rc::from_raw(state) });
                }
            }
            _ => {}
        }
        unsafe { DefSubclassProc(window, message, wparam, lparam) }
    }

    fn hit_test(window: HWND, position: LPARAM, layout: Layout) -> Option<u32> {
        // WM_NCHITTEST encodes signed screen coordinates, including secondary monitors.
        let mut point = POINT {
            x: position.0 as i16 as i32,
            y: (position.0 >> 16) as i16 as i32,
        };
        let mut client = RECT::default();
        if !unsafe { ScreenToClient(window, &mut point) }.as_bool()
            || unsafe { GetClientRect(window, &mut client) }.is_err()
        {
            return None;
        }
        let scale = layout.pixels_per_point;
        let pointer = egui::pos2(point.x as f32 / scale, point.y as f32 / scale);
        let bounds = egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(client.right as f32 / scale, client.bottom as f32 / scale),
        );
        if !unsafe { IsZoomed(window) }.as_bool()
            && let Some((direction, _)) = resize_edge(bounds, pointer)
        {
            return Some(match direction {
                Direction::NorthWest => HTTOPLEFT,
                Direction::NorthEast => HTTOPRIGHT,
                Direction::SouthWest => HTBOTTOMLEFT,
                Direction::SouthEast => HTBOTTOMRIGHT,
                Direction::West => HTLEFT,
                Direction::East => HTRIGHT,
                Direction::North => HTTOP,
                Direction::South => HTBOTTOM,
            });
        }
        layout.title.contains(pointer).then_some(HTCAPTION)
    }
}

#[derive(Clone, Copy)]
enum Icon {
    Settings,
    Message,
    Pen,
    Chevron,
    Attach,
    Link,
    Search,
    Image,
    Copy,
    Speaker,
    Reuse,
    Bookmark,
    File(&'static str),
    Microphone,
    Stop,
    More,
    Minimize,
    Maximize,
    Restore,
    Close,
    CollapsePreview,
    Sun,
    Moon,
}

fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    enabled: bool,
    fill: Option<Color32>,
) -> egui::Response {
    let response = ui
        .scope(|ui| {
            let widgets = &mut ui.visuals_mut().widgets;
            widgets.inactive.weak_bg_fill = fill.unwrap_or(theme::paper());
            if let Some(fill) = fill {
                widgets.inactive.bg_stroke.color = fill;
                widgets.hovered.weak_bg_fill = fill.lerp_to_gamma(theme::ink(), 0.10);
                widgets.active.weak_bg_fill = fill.lerp_to_gamma(theme::ink(), 0.18);
            }
            ui.add_enabled(
                enabled,
                egui::Button::new("")
                    .frame_when_inactive(fill.is_some())
                    .min_size(Vec2::splat(ICON_BUTTON_SIZE))
                    .corner_radius(7),
            )
        })
        .inner;
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled && ui.is_enabled(), label)
    });
    let color = if fill == Some(theme::accent()) {
        theme::action_ink()
    } else if fill.is_some() {
        theme::accent()
    } else {
        theme::muted()
    };
    let color = if response.enabled() {
        color
    } else {
        ui.visuals().weak_text_color()
    };
    draw_icon(ui, icon, response.rect.center(), color);
    response.on_hover_text(label)
}

fn draw_icon(ui: &Ui, icon: Icon, center: egui::Pos2, color: Color32) {
    let stroke = Stroke::new(1.5, color);
    let line = |points: &[[f32; 2]]| {
        ui.painter().add(egui::Shape::line(
            points
                .iter()
                .map(|[x, y]| center + egui::vec2(*x, *y))
                .collect(),
            stroke,
        ));
    };
    let outline = |width, height, radius| {
        ui.painter().rect_stroke(
            egui::Rect::from_center_size(center, Vec2::new(width, height)),
            radius,
            stroke,
            egui::StrokeKind::Middle,
        );
    };
    match icon {
        Icon::Link => {
            line(&[
                [-2.0, -3.0],
                [1.0, -6.0],
                [4.0, -6.0],
                [6.0, -4.0],
                [6.0, -1.0],
                [3.0, 2.0],
            ]);
            line(&[
                [-3.0, -2.0],
                [-6.0, 1.0],
                [-6.0, 4.0],
                [-4.0, 6.0],
                [-1.0, 6.0],
                [2.0, 3.0],
            ]);
            line(&[[-2.5, 2.5], [2.5, -2.5]]);
        }
        Icon::Settings => {
            for (y, x) in [(-5.0, -3.0), (0.0, 3.0), (5.0, -1.0)] {
                line(&[[-7.0, y], [7.0, y]]);
                ui.painter()
                    .circle_filled(center + egui::vec2(x, y), 1.9, color);
            }
        }
        Icon::Message => line(&[
            [-7.0, -5.0],
            [7.0, -5.0],
            [7.0, 4.0],
            [-2.0, 4.0],
            [-7.0, 7.0],
            [-7.0, -5.0],
        ]),
        Icon::Pen => line(&[
            [-6.0, 6.0],
            [-5.0, 2.0],
            [4.0, -7.0],
            [7.0, -4.0],
            [-2.0, 5.0],
            [-6.0, 6.0],
        ]),
        Icon::Chevron => line(&[[-2.0, -4.0], [2.0, 0.0], [-2.0, 4.0]]),
        Icon::Minimize => line(&[[-5.0, 2.5], [5.0, 2.5]]),
        Icon::Maximize => {
            outline(9.5, 9.5, 0.5);
        }
        Icon::Restore => {
            line(&[[-1.0, -5.5], [5.5, -5.5], [5.5, 1.0]]);
            line(&[
                [-5.0, -2.2],
                [2.2, -2.2],
                [2.2, 5.0],
                [-5.0, 5.0],
                [-5.0, -2.2],
            ]);
        }
        Icon::Close => {
            line(&[[-4.0, -4.0], [4.0, 4.0]]);
            line(&[[4.0, -4.0], [-4.0, 4.0]]);
        }
        Icon::CollapsePreview => {
            outline(14.0, 12.0, 2.0);
            line(&[[2.5, -5.5], [2.5, 5.5]]);
            line(&[[-3.5, -2.5], [-1.0, 0.0], [-3.5, 2.5]]);
        }
        Icon::Search => {
            ui.painter()
                .circle_stroke(center - egui::vec2(1.4, 1.4), 4.4, stroke);
            line(&[[1.8, 1.8], [5.6, 5.6]]);
        }
        Icon::More => {
            for x in [-4.0, 0.0, 4.0] {
                ui.painter()
                    .circle_filled(center + egui::vec2(x, 0.0), 1.0, color);
            }
        }
        Icon::Image => {
            outline(13., 13., 2.);
            line(&[[-3., 3.], [0.2, -0.5], [3.5, 3.]]);
            ui.painter()
                .circle_filled(center + egui::vec2(-2.5, -2.8), 0.9, color);
        }
        Icon::Copy => {
            ui.painter().rect_stroke(
                egui::Rect::from_center_size(center + egui::vec2(2.0, 2.0), Vec2::splat(9.0)),
                1.5,
                stroke,
                egui::StrokeKind::Middle,
            );
            line(&[[-6.5, 2.5], [-6.5, -5.0], [-5.0, -6.5], [2.5, -6.5]]);
        }
        Icon::Speaker => {
            line(&[
                [-7.0, -2.0],
                [-4.0, -2.0],
                [0.0, -5.5],
                [0.0, 5.5],
                [-4.0, 2.0],
                [-7.0, 2.0],
                [-7.0, -2.0],
            ]);
            line(&[[2.5, -2.8], [3.8, -1.4], [3.8, 1.4], [2.5, 2.8]]);
            line(&[[4.7, -5.0], [6.8, -2.5], [6.8, 2.5], [4.7, 5.0]]);
        }
        Icon::Reuse => {
            line(&[
                [-6.0, -1.5],
                [2.5, -1.5],
                [5.5, 0.0],
                [6.5, 2.5],
                [6.5, 5.0],
            ]);
            line(&[[-2.0, -5.5], [-6.0, -1.5], [-2.0, 2.5]]);
        }
        Icon::Bookmark => line(&[
            [-4.5, -6.0],
            [4.5, -6.0],
            [4.5, 6.0],
            [0.0, 3.0],
            [-4.5, 6.0],
            [-4.5, -6.0],
        ]),
        Icon::File(kind) => {
            line(&[
                [3.0, -9.0],
                [-8.0, -9.0],
                [-8.0, 9.0],
                [8.0, 9.0],
                [8.0, -4.0],
                [3.0, -9.0],
                [3.0, -4.0],
                [8.0, -4.0],
            ]);
            ui.painter().text(
                center + egui::vec2(0.0, 3.0),
                egui::Align2::CENTER_CENTER,
                kind,
                egui::FontId::proportional(6.7),
                color,
            );
        }
        Icon::Attach => line(&[
            [3., -3.],
            [-3., 3.],
            [-4., 2.],
            [2., -4.],
            [4., -4.],
            [6., -2.],
            [6., 0.],
            [-1., 7.],
            [-4., 7.],
            [-7., 4.],
            [-7., 1.],
            [-1., -5.],
        ]),
        Icon::Microphone => {
            ui.painter().rect_stroke(
                egui::Rect::from_center_size(center - egui::vec2(0., 2.5), Vec2::new(5., 10.)),
                2.5,
                stroke,
                egui::StrokeKind::Middle,
            );
            line(&[
                [-5.5, -1.],
                [-5.5, 2.],
                [-3.5, 5.],
                [3.5, 5.],
                [5.5, 2.],
                [5.5, -1.],
            ]);
            line(&[[0., 5.], [0., 8.]]);
            line(&[[-2.5, 8.], [2.5, 8.]]);
        }
        Icon::Stop => {
            ui.painter().rect_filled(
                egui::Rect::from_center_size(center, Vec2::splat(9.)),
                2,
                color,
            );
        }
        Icon::Sun => {
            ui.painter().circle_stroke(center, 3.6, stroke);
            for angle in 0..8 {
                let rad = (angle as f32) * std::f32::consts::FRAC_PI_4;
                let (s, c) = rad.sin_cos();
                line(&[[c * 5.8, s * 5.8], [c * 7.8, s * 7.8]]);
            }
        }
        Icon::Moon => {
            let mut pts = Vec::with_capacity(14);
            for step in 0..=12 {
                let rad = -0.75 + (step as f32) * (4.15 / 12.0);
                pts.push([rad.cos() * 6.5, rad.sin() * 6.5]);
            }
            line(&pts);
            let mut inner = Vec::with_capacity(10);
            for step in 0..=8 {
                let rad = 3.4 - (step as f32) * (3.0 / 8.0);
                inner.push([2.3 + rad.cos() * 5.0, -1.6 + rad.sin() * 5.0]);
            }
            line(&inner);
        }
    }
}

fn primary(text: &str, width: f32) -> impl egui::Widget + '_ {
    move |ui: &mut Ui| {
        let bg = theme::action_bg();
        let response = ui
            .scope(|ui| {
                let widgets = &mut ui.visuals_mut().widgets;
                widgets.inactive.weak_bg_fill = bg;
                widgets.hovered.weak_bg_fill = bg.lerp_to_gamma(theme::accent(), 0.18);
                widgets.active.weak_bg_fill = bg.lerp_to_gamma(theme::accent(), 0.30);
                ui.add(
                    egui::Button::new(RichText::new(text).color(theme::action_ink()))
                        .stroke(Stroke::NONE)
                        .corner_radius(18)
                        .min_size([width, 34.0].into()),
                )
            })
            .inner;
        if response.has_focus() {
            ui.painter().rect_stroke(
                response.rect.expand(2.0),
                20,
                Stroke::new(2.0, theme::accent()),
                egui::StrokeKind::Outside,
            );
        }
        response
    }
}

fn heading(text: &str, size: f32) -> RichText {
    RichText::new(text)
        .family(FontFamily::Name("heading".into()))
        .size(size)
        .color(theme::ink())
}

fn load_fonts() -> egui::FontDefinitions {
    const SYSTEM_PATHS: &[&str] = &["C:/Windows/Fonts/segoeui.ttf"];
    const BOLD_PATHS: &[&str] = &["C:/Windows/Fonts/seguisb.ttf"];
    const CJK_PATHS: &[&str] = &[
        "C:/Windows/Fonts/msyh.ttc",
        "/System/Library/Fonts/PingFang.ttc",
        "/System/Library/AssetsV2/com_apple_MobileAsset_Font7/Assets/PingFang.ttc",
        "/System/Library/Fonts/Hiragino Sans GB.ttc",
        "/System/Library/Fonts/Supplemental/Songti.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    ];
    const CJK_BOLD_PATHS: &[&str] = &["C:/Windows/Fonts/msyhbd.ttc"];

    let read_first = |paths: &[&str]| paths.iter().find_map(|path| fs::read(Path::new(path)).ok());
    let (system_data, bold_data, cjk_data, cjk_bold_data) = std::thread::scope(|scope| {
        let system = scope.spawn(|| read_first(SYSTEM_PATHS));
        let bold = scope.spawn(|| read_first(BOLD_PATHS));
        let cjk = scope.spawn(|| read_first(CJK_PATHS));
        let cjk_bold = read_first(CJK_BOLD_PATHS);
        (
            system.join().ok().flatten(),
            bold.join().ok().flatten(),
            cjk.join().ok().flatten(),
            cjk_bold,
        )
    });

    let mut fonts = egui::FontDefinitions::default();
    let mut insert = |key: &str, data: Option<Vec<u8>>| {
        data.map(|bytes| {
            fonts
                .font_data
                .insert(key.to_owned(), egui::FontData::from_owned(bytes).into());
            key.to_owned()
        })
    };
    let system = insert("system", system_data);
    let bold = insert("system-bold", bold_data);
    let cjk = insert("cjk", cjk_data);
    let cjk_bold = insert("cjk-bold", cjk_bold_data);
    let proportional = fonts.families.get_mut(&FontFamily::Proportional).unwrap();
    if let Some(system) = system {
        proportional.retain(|name| name != "Ubuntu-Light");
        fonts.font_data.remove("Ubuntu-Light");
        proportional.insert(0, system);
    }
    if let Some(cjk) = &cjk {
        proportional.push(cjk.clone());
    }
    let mut title = proportional.clone();
    if let Some(bold) = bold {
        title.insert(0, bold);
    }
    if let Some(bold) = cjk_bold {
        title.insert(1, bold);
    }
    fonts
        .families
        .insert(FontFamily::Name("heading".into()), title);
    if let Some(cjk) = cjk {
        fonts
            .families
            .get_mut(&FontFamily::Monospace)
            .unwrap()
            .push(cjk);
    }
    fonts
}

fn install_style(ctx: &egui::Context, fonts: egui::FontDefinitions) {
    ctx.set_fonts(fonts);
    theme::apply_visuals(ctx);
}
