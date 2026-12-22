use super::download;
use crate::edge::prepared::{self, SkillOperation};
use anyhow::{Context, Result, ensure};
use model_gateway::ModelPlugin;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs,
    io::{Cursor, ErrorKind, Read},
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
};

mod github;
pub(crate) use github::GithubSkill;
#[cfg(feature = "desktop")]
pub(crate) use github::sources as github_sources;

const STAGING_PREFIX: &str = ".market-";
const LIMIT: usize = 16 * 1024;
const SKILL_STATE: &str = ".mocon-skill-versions.json";
const SKILL_VERSIONS: &str = ".mocon-skill-versions";
const SKILL_HISTORY_LIMIT: usize = 32;
const SKILL_ARCHIVE: &str = ".mocon-skill.zip";
const SKILL_ARCHIVE_LIMIT: u64 = 4 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub struct Listing {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    path: &'static str,
    bundled: &'static str,
}

impl Listing {
    pub(super) fn bundled(&self) -> &'static str {
        self.bundled
    }
}

fn bundled_workflows() -> &'static [(&'static Listing, super::Manifest)] {
    static WORKFLOWS: OnceLock<Vec<(&Listing, super::Manifest)>> = OnceLock::new();
    WORKFLOWS.get_or_init(|| {
        CATEGORIES
            .iter()
            .flat_map(|(_, listings)| *listings)
            .filter(|listing| listing.path.ends_with("/plugin.toml"))
            .filter_map(|listing| {
                toml::from_str(listing.bundled)
                    .ok()
                    .map(|manifest| (listing, manifest))
            })
            .collect()
    })
}

pub(super) fn bundled_workflow_title(kind: super::WorkflowKind) -> Option<&'static str> {
    let mut matches = bundled_workflows()
        .iter()
        .filter(|(_, manifest)| manifest.kind == kind);
    let (listing, _) = matches.next()?;
    matches.next().is_none().then_some(listing.title)
}

pub(super) fn suggest_workflow(
    data: &Path,
    prompt: &str,
    kind: Option<super::WorkflowKind>,
    installed: &[super::Workflow],
) -> Option<&'static Listing> {
    let workflows = bundled_workflows();
    let (listing, _) = if prompt.trim_start().starts_with('/') {
        if !matches!(
            super::workflow_command(installed, prompt, |item| &item.commands),
            Ok(None)
        ) {
            return None;
        }
        super::workflow_command(workflows, prompt, |(_, manifest)| &manifest.commands).ok()??
    } else {
        if kind.is_some_and(|kind| installed.iter().any(|workflow| workflow.kind == kind)) {
            return None;
        }
        // ponytail: match an explicit task type or a full catalog title. Measure
        // missed requests before adding a separate search model for the catalog.
        let mut matches = workflows.iter().filter(|(listing, manifest)| {
            kind.map_or_else(
                || prompt.contains(listing.title) || prompt.contains(&manifest.title),
                |kind| kind == manifest.kind,
            )
        });
        matches.next().filter(|_| matches.next().is_none())?
    };
    data.join("plugins")
        .join(listing.id)
        .symlink_metadata()
        .is_err_and(|error| error.kind() == ErrorKind::NotFound)
        .then_some(*listing)
}

macro_rules! listing {
    ($id:literal, $title:literal, $description:literal, $path:literal) => {
        Listing {
            id: $id,
            title: $title,
            description: $description,
            path: $path,
            bundled: include_str!(concat!("../../../../", $path)),
        }
    };
}

pub const CATEGORIES: &[(&str, &[Listing])] = &[
    (
        "模型接入",
        &[
            listing!(
                "ollama",
                "Ollama",
                "连接本机 Ollama。需要先启动 Ollama 并下载模型。",
                "examples/ollama/model.toml"
            ),
            listing!(
                "loopedqwen",
                "Looped Qwen",
                "Connect to the loopedqwen service. Start its MLX-Serve or vLLM service first.",
                "examples/loopedqwen/model.toml"
            ),
            listing!(
                "modelscope",
                "魔搭 ModelScope",
                "在模型设置中连接魔搭，或通过 MODELSCOPE_API_KEY 接入。",
                "examples/modelscope/model.toml"
            ),
            listing!(
                "bigmodel",
                "智谱 BigModel",
                "在模型设置中连接智谱，或通过 BIGMODEL_API_KEY 接入。",
                "examples/bigmodel/model.toml"
            ),
            listing!(
                "deepseek",
                "DeepSeek",
                "连接 DeepSeek 云端模型。需要设置 DEEPSEEK_API_KEY。",
                "examples/deepseek/model.toml"
            ),
            listing!(
                "openai",
                "OpenAI Chat Completions",
                "连接 OpenAI 或兼容 Chat Completions 的服务。",
                "examples/openai/model.toml"
            ),
            listing!(
                "openai-responses",
                "OpenAI Responses",
                "通过 Responses API 连接 OpenAI 模型。",
                "examples/openai-responses/model.toml"
            ),
            listing!(
                "anthropic",
                "Anthropic Messages",
                "通过 Messages API 直连 Claude。",
                "examples/anthropic/model.toml"
            ),
            listing!(
                "gemini",
                "Gemini GenerateContent",
                "通过 Google Gemini 原生接口连接模型。",
                "examples/gemini/model.toml"
            ),
            listing!(
                "model-usage",
                "模型用量",
                "在后台记录本机各模型返回的 Token 用量。",
                "examples/model-usage/model-usage.toml"
            ),
            listing!(
                "upstream-diagnostics",
                "上游错误诊断",
                "从失败响应识别额度、限流和上下文异常。",
                "plugins/upstream-diagnostics/upstream-diagnostics.toml"
            ),
            listing!(
                "provider-maintenance",
                "供应商维护",
                "按供应商暂停新请求，恢复后沿用原有主备顺序。",
                "plugins/provider-maintenance/provider-maintenance.toml"
            ),
            listing!(
                "provider-race",
                "供应商竞速",
                "对独立模型代理指定的纯文本路由，主用响应慢时启动备选。",
                "plugins/provider-race/provider-race.toml"
            ),
            listing!(
                "openai-image",
                "OpenAI 图片生成",
                "连接 GPT Image。需要设置 OPENAI_API_KEY。",
                "examples/openai-image/model.toml"
            ),
            listing!(
                "dashscope-wan",
                "百炼万相图片生成",
                "连接百炼万相，支持中断后继续查询。需要设置 DASHSCOPE_API_KEY。",
                "examples/dashscope-wan/model.toml"
            ),
            listing!(
                "dashscope-video",
                "百炼万相视频生成",
                "连接百炼文生视频和图生视频模型。需要设置 DASHSCOPE_API_KEY。",
                "examples/dashscope-video/model.toml"
            ),
        ],
    ),
    (
        "工作流",
        &[
            listing!(
                "research",
                "梳理资料",
                "从附件中提炼结论，列出依据和待确认的问题。",
                "examples/research/plugin.toml"
            ),
            listing!(
                "draft",
                "起草文档",
                "把对话整理成可查看和复制的文档。",
                "examples/draft/plugin.toml"
            ),
            listing!(
                "draft-reviewed",
                "先确认再起草",
                "先确认文档结构和核对步骤，再生成正文。",
                "examples/draft-reviewed/plugin.toml"
            ),
            listing!(
                "draft-approval",
                "起草并确认交付",
                "先预览草稿，可退回修改，确认后完成任务。",
                "plugins/draft-approval/plugin.toml"
            ),
            listing!(
                "word-report",
                "起草 Word 文档",
                "生成可预览和继续编辑的 Word 文档。",
                "plugins/word-report/plugin.toml"
            ),
            listing!(
                "word-replace",
                "替换 Word 文字",
                "按文字请求修改一份 Word 原件，生成可编辑副本。",
                "plugins/word-replace/plugin.toml"
            ),
            listing!(
                "excel-edit",
                "修改 Excel 单元格",
                "按工作表名批量修改单元格或矩形范围，回读后交付可编辑副本。",
                "plugins/excel-edit/plugin.toml"
            ),
            listing!(
                "pdf-form",
                "填写 PDF 表单",
                "列出表单字段并填写一份 PDF 副本，需要 filens 边缘组件。",
                "plugins/pdf-form/plugin.toml"
            ),
            listing!(
                "pdf-report",
                "PDF 排版",
                "新建 PDF 或重排已有 PDF 的正文，复用公开网页渲染组件。",
                "plugins/pdf-report/plugin.toml"
            ),
            listing!(
                "workbook",
                "制作 Excel 工作簿",
                "把数据和计算结果放进可编辑的 Excel 工作表。",
                "plugins/workbook/plugin.toml"
            ),
            listing!(
                "presentation",
                "制作 PowerPoint 演示",
                "把资料整理成可预览、编辑的幻灯片和演讲备注。",
                "plugins/presentation/plugin.toml"
            ),
            listing!(
                "video-composition",
                "合成本机视频",
                "用图片、分层动画和可选 WAV 音轨制作 MP4，需要 FFmpeg。",
                "plugins/video-composition/plugin.toml"
            ),
            listing!(
                "local-video",
                "本机视频剪辑",
                "截帧、剪辑本机视频、提取字幕、转录对白或添加字幕轨。",
                "plugins/local-video/plugin.toml"
            ),
            listing!(
                "calendar-event",
                "创建日程文件",
                "从文字描述生成可导入日历的 .ics 文件。",
                "plugins/calendar-event/plugin.toml"
            ),
            listing!(
                "lut",
                "生成 LUT",
                "生成暖调或黑白的 3D LUT 调色文件。",
                "plugins/lut/plugin.toml"
            ),
            listing!(
                "investment-review",
                "投资复盘与回测",
                "从 CSV 对照历史价格与回撤，或回测均线策略并导出逐笔成交和每日权益。",
                "plugins/investment-review/plugin.toml"
            ),
            listing!(
                "cad-plate",
                "生成板件 DXF",
                "从毫米尺寸生成可编辑的板件图，支持四角圆角、安装孔和矩形开窗。",
                "plugins/cad-plate/plugin.toml"
            ),
            listing!(
                "pcb-board",
                "生成 KiCad 板框",
                "按毫米尺寸生成可编辑的双层 KiCad 板框，支持圆角、矩形开窗和非金属化安装孔。",
                "plugins/pcb-board/plugin.toml"
            ),
            listing!(
                "image-generation",
                "生成图片",
                "将描述交给图片模型，结果保存在任务中。",
                "examples/image-generation/plugin.toml"
            ),
            listing!(
                "screenplay",
                "创作剧本",
                "根据角色、场次和情节要求交付可编辑剧本。",
                "plugins/screenplay/plugin.toml"
            ),
            listing!(
                "ui-review",
                "界面截图评审",
                "检查界面层级、可读性和操作入口，也可以对比两个版本。",
                "plugins/ui-review/plugin.toml"
            ),
            listing!(
                "code-patch",
                "代码补丁",
                "为已授权的 Git 文件生成可核对的补丁，并按文件查看改动。",
                "plugins/code-patch/plugin.toml"
            ),
            listing!(
                "video-generation",
                "生成视频",
                "用文字描述和可选首帧图片生成短视频。",
                "plugins/video-generation/plugin.toml"
            ),
            listing!(
                "web-query",
                "网页检索",
                "搜索公开网页并返回可核对的来源。",
                "plugins/web-query/plugin.toml"
            ),
            listing!(
                "web-accessibility",
                "网页无障碍检查",
                "用公开网页渲染插件核对标题、地标和控件名称。",
                "plugins/web-accessibility/plugin.toml"
            ),
            listing!(
                "web-form-inspection",
                "识别网页表单",
                "核对可见字段、必填状态和下拉选项，复用公开网页渲染组件。",
                "plugins/web-form-inspection/plugin.toml"
            ),
            listing!(
                "web-form-prefill",
                "网页表单预填",
                "用可复用的 TOML 模板匹配公开网页的文本字段，生成待填清单。",
                "plugins/web-form-prefill/plugin.toml"
            ),
            listing!(
                "interactive-table",
                "交互式表格",
                "把本轮资料整理成可以筛选和排序的任务结果。",
                "plugins/interactive-table/plugin.toml"
            ),
            listing!(
                "structured-form",
                "结构化表单",
                "一次填写多个字段，提交后继续原任务。",
                "plugins/structured-form/plugin.toml"
            ),
            listing!(
                "deep-analysis",
                "深度分析",
                "核对所选附件里的原文引文与行号。",
                "plugins/deep-analysis/plugin.toml"
            ),
            listing!(
                "multi-source-research",
                "多来源研究",
                "串联网页检索和附件取证，核对支持证据及反证。",
                "plugins/multi-source-research/plugin.toml"
            ),
            listing!(
                "decision-memo",
                "方案决策",
                "逐项核对候选方案的必选条件，保存带原文依据的决策备忘。",
                "plugins/decision-memo/plugin.toml"
            ),
            listing!(
                "local-search",
                "本地资料检索",
                "跨任务查找所选资料库的原文和出处。",
                "plugins/local-search/plugin.toml"
            ),
            listing!(
                "library-site",
                "创建知识库网页",
                "生成可离线搜索并回查原文的 HTML 文件。",
                "plugins/library-site/plugin.toml"
            ),
            listing!(
                "conversation-search",
                "回查本段对话",
                "查找当前任务早先的决定、约定和回答。",
                "plugins/conversation-search/plugin.toml"
            ),
            listing!(
                "conversation-reply",
                "对话答疑",
                "在对话中回答问题，按需查阅附件和历史产物。",
                "plugins/conversation-reply/plugin.toml"
            ),
            listing!(
                "task-retrospective",
                "任务复盘",
                "回查任务证据，整理可核对的经验和流程改进建议。",
                "plugins/task-retrospective/plugin.toml"
            ),
            listing!(
                "compare-quotes",
                "对比报价",
                "按料号对比两份文本报价，逐项查看出处。",
                "examples/compare-quotes/plugin.toml"
            ),
            listing!(
                "table-analysis",
                "表格计算与对账",
                "计算表格的分组汇总、重复键、差异和排名。",
                "plugins/table-analysis/plugin.toml"
            ),
        ],
    ),
    (
        "任务",
        &[
            listing!(
                "parallel-search",
                "Parallel 网页搜索",
                "为网页检索和多来源研究提供可选的 Parallel Search MCP 后端。",
                "plugins/parallel-search/parallel-search.toml"
            ),
            #[cfg(all(target_os = "macos", feature = "desktop"))]
            listing!(
                "system-calendar",
                "系统日历",
                "查看 macOS 日程并登记到系统默认日历。",
                "plugins/system-calendar/system-calendar.toml"
            ),
            listing!(
                "system-contacts",
                "系统联系人",
                "在配对手机选择联系人字段。macOS 桌面也可搜索和新建联系人。",
                "plugins/system-contacts/system-contacts.toml"
            ),
            #[cfg(all(target_os = "macos", feature = "desktop"))]
            listing!(
                "voice-wake",
                "语音唤醒",
                "用 macOS 本机语音识别唤醒任务框并填写草稿。",
                "plugins/voice-wake/voice-wake.toml"
            ),
            listing!(
                "knowledge-pages",
                "知识页",
                "保存已核对的研究结论，保留证据和原运行。",
                "examples/knowledge-pages/knowledge-pages.toml"
            ),
            listing!(
                "run-notifications",
                "任务通知",
                "运行等待补充或完成时提醒，点击打开原对话。",
                "examples/run-notifications/notifications.toml"
            ),
            #[cfg(feature = "desktop")]
            listing!(
                "desktop-background",
                "后台运行",
                "关闭窗口时最小化，让桌面继续当前任务和计划。通过「更多」退出应用。",
                "examples/desktop-background/desktop-background.toml"
            ),
            #[cfg(all(feature = "desktop", any(windows, target_os = "macos")))]
            listing!(
                "reply-autoplay",
                "自动朗读回复",
                "在前台会话中用系统语音朗读刚完成的回复。",
                "examples/reply-autoplay/reply-autoplay.toml"
            ),
            #[cfg(feature = "desktop")]
            listing!(
                "desktop-drafts",
                "草稿恢复",
                "重启后恢复本机任务的未发送文字和附件。",
                "examples/desktop-drafts/desktop-drafts.toml"
            ),
            #[cfg(feature = "desktop")]
            listing!(
                "conversation-navigation",
                "会话导航",
                "按提问找到当前会话中的某一轮，并直接跳转。",
                "examples/conversation-navigation/conversation-navigation.toml"
            ),
            #[cfg(feature = "desktop")]
            listing!(
                "artifact-library",
                "产物库",
                "跨任务查找和预览已交付的文件，并打开原任务。",
                "examples/artifact-library/artifact-library.toml"
            ),
            listing!(
                "run-diagnostics",
                "运行诊断",
                "按工作流查看运行历史，检查模型路由、工具异常和检查点计数。",
                "plugins/run-diagnostics/run-diagnostics.toml"
            ),
            listing!(
                "prompt-guard",
                "外部内容安全标记",
                "在模型读取外部资料时标记疑似提示注入文本，不修改原文也不增加模型请求。",
                "plugins/prompt-guard/prompt-guard.toml"
            ),
            listing!(
                "knowledge-review-all",
                "知识页全库巡检",
                "按计划逐页复核保存的网页引文，并复用现有版本校验和异常列表。",
                "plugins/knowledge-review-all/knowledge-review-all.toml"
            ),
            listing!(
                "reflection-review",
                "运行后改进候选",
                "按需列出带技能版本的失败运行和同工作流完成记录，供人工复盘。",
                "plugins/reflection-review/reflection-review.toml"
            ),
            listing!(
                "runtime-metrics",
                "运行时指标",
                "按需查看执行槽、队列和模型代理状态的轻量只读快照。",
                "plugins/runtime-metrics/runtime-metrics.toml"
            ),
            listing!(
                "companion-monitor",
                "Companion 监控",
                "按需查看运行会话、工具和模型步骤，以及由失败和等待状态派生的告警。",
                "plugins/companion-monitor/companion-monitor.toml"
            ),
            listing!(
                "context-cache",
                "上下文缓存",
                "为短期工作流上下文提供独立的有界缓存，不写入运行历史。",
                "plugins/context-cache/context-cache.toml"
            ),
            listing!(
                "edge-audit",
                "设备授权历史",
                "查看家庭节点的配对、撤销和配置重载记录。",
                "plugins/edge-audit/edge-audit.toml"
            ),
            #[cfg(feature = "desktop")]
            listing!(
                "eval-comparison",
                "评测报告对照",
                "评测技能版本，或对照已有报告查看回退、耗时和预算。",
                "plugins/eval-comparison/eval-comparison.toml"
            ),
            listing!(
                "skill-audit",
                "技能能力审阅",
                "导入前查看预制操作依赖的 MCP 能力和资料中的 Shell 代码块。",
                "plugins/skill-audit/skill-audit.toml"
            ),
            #[cfg(feature = "desktop")]
            listing!(
                "skill-sources",
                "GitHub 技能来源",
                "保存常用仓库或目录，并一起查找其中的技能。",
                "plugins/skill-sources/skill-sources.toml"
            ),
            #[cfg(feature = "desktop")]
            listing!(
                "model-verification",
                "模型验证",
                "验证指定上游的对话和工具调用，显示各阶段耗时。",
                "plugins/model-verification/model-verification.toml"
            ),
            listing!(
                "scheduler",
                "计划任务",
                "按指定时间重复运行工作流。与任务通知插件一起使用，也可创建纯文本提醒。",
                "examples/scheduler/scheduler.toml"
            ),
            listing!(
                "history-backup",
                "自动历史备份",
                "每天保存一份校验过的本地历史备份，保留最近三份。",
                "examples/history-backup/history-backup.toml"
            ),
            listing!(
                "run-queue",
                "任务排队",
                "家庭节点忙时保存手动对话任务，空闲后按提交顺序运行。",
                "examples/run-queue/run-queue.toml"
            ),
            listing!(
                "organize-files",
                "按扩展名整理文件",
                "在终端用 --organize-files 整理所选文件夹，并保留移动记录。",
                "plugins/organize-files/organize-files.toml"
            ),
            listing!(
                "web-action",
                "操作公开网页",
                "在终端打开具名链接、展开详情或提取图片。需要配置公开网页渲染。",
                "plugins/web-action/web-action.toml"
            ),
            #[cfg(windows)]
            listing!(
                "window-action",
                "操作 Windows 窗口",
                "在终端用 --window-action 检查窗口、读写文本框或调用具名控件。",
                "plugins/window-action/window-action.toml"
            ),
        ],
    ),
];

pub enum Delivery {
    Downloaded(String),
    Bundled,
}

pub(super) fn is_staging(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with(STAGING_PREFIX))
}

pub async fn install(data: &Path, listing: &Listing) -> Result<Delivery> {
    let root = data.join("plugins");
    vacant_target(&root.join(listing.id))?;
    let sources = download::sources(&data.join("plugin-sources.toml"))?;
    // ponytail: pin this catalog to the shipped manifests. Use a signed
    // catalog if publishing independent updates becomes necessary.
    let downloaded = download::fetch(&sources, listing.path, LIMIT, |bytes| {
        std::str::from_utf8(bytes).is_ok_and(|text| text.lines().eq(listing.bundled.lines()))
    })
    .await;
    let (contents, delivery) = match &downloaded {
        Ok((source, bytes)) => (bytes.as_slice(), Delivery::Downloaded((*source).into())),
        Err(_) => (listing.bundled.as_bytes(), Delivery::Bundled),
    };

    write_package(&root, listing, contents)?;
    Ok(delivery)
}

pub(super) fn install_bundled(data: &Path, listing: &Listing) -> Result<()> {
    write_package(&data.join("plugins"), listing, listing.bundled.as_bytes())
}

pub(super) fn vacant_target(target: &Path) -> Result<()> {
    match target.symlink_metadata() {
        Ok(_) => anyhow::bail!("已有同名插件目录：{}", target.display()),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err).context("无法检查插件安装目录"),
    }
}

fn write_package(root: &Path, listing: &Listing, contents: &[u8]) -> Result<()> {
    let target = root.join(listing.id);
    vacant_target(&target)?;
    let staging = tempfile::Builder::new()
        .prefix(STAGING_PREFIX)
        .tempdir_in(root)?;
    let package = staging.path().join(listing.id);
    fs::create_dir(&package)?;
    let manifest = listing
        .path
        .rsplit('/')
        .next()
        .expect("catalog manifest path");
    crate::store::atomic_write(&package.join(manifest), contents)?;
    match manifest {
        "model.toml" => {
            ModelPlugin::load(&package)?.context("模型插件缺少清单")?;
        }
        "notifications.toml" => {
            super::notifications::load(&package)?;
        }
        "run-diagnostics.toml" => {
            super::run_diagnostics::load(&package)?;
        }
        "parallel-search.toml" => {
            super::web_search::load_parallel(&package)?;
        }
        "edge-audit.toml" => super::load_switch(&package, manifest, "edge-audit")?,
        "prompt-guard.toml" => super::load_switch(&package, manifest, "prompt-guard")?,
        "knowledge-review-all.toml" => {
            super::load_switch(&package, manifest, "knowledge-review-all")?
        }
        "reflection-review.toml" => super::load_switch(&package, manifest, "reflection-review")?,
        "runtime-metrics.toml" => super::load_switch(&package, manifest, "runtime-metrics")?,
        "companion-monitor.toml" => super::load_switch(&package, manifest, "companion-monitor")?,
        "context-cache.toml" => {
            super::context_cache::load(&package)?;
        }
        "eval-comparison.toml" => super::load_switch(&package, manifest, "eval-comparison")?,
        "skill-audit.toml" => super::load_switch(&package, manifest, "skill-audit")?,
        "skill-sources.toml" => super::load_switch(&package, manifest, "skill-sources")?,
        "model-verification.toml" => model_gateway::validate_model_verification_plugin(&package)?,
        "desktop-background.toml" => super::load_switch(&package, manifest, "desktop-background")?,
        "reply-autoplay.toml" => {
            super::reply_autoplay::load(&package)?;
        }
        "desktop-drafts.toml" => super::load_switch(&package, manifest, "desktop-drafts")?,
        "conversation-navigation.toml" => {
            super::load_switch(&package, manifest, "conversation-navigation")?;
        }
        "artifact-library.toml" => super::load_switch(&package, manifest, "artifact-library")?,
        "model-usage.toml" => model_gateway::validate_usage_plugin(&package)?,
        "upstream-diagnostics.toml" => {
            model_gateway::validate_upstream_diagnostics_plugin(&package)?
        }
        "provider-maintenance.toml" => {
            model_gateway::validate_provider_maintenance_plugin(&package)?
        }
        "provider-race.toml" => model_gateway::validate_provider_race_plugin(&package)?,
        "knowledge-pages.toml" => {
            super::knowledge::load(&package)?;
        }
        "history-backup.toml" => {
            super::history_backup::load(&package)?;
        }
        "run-queue.toml" => {
            super::run_queue::load(&package)?;
        }
        "scheduler.toml" => super::scheduler::load(&package)?,
        "system-calendar.toml" => super::system_calendar::load(&package)?,
        "system-contacts.toml" => super::system_contacts::load(&package)?,
        "voice-wake.toml" => {
            super::voice_wake::load(&package)?;
        }
        _ => {
            if let Some(command) = super::local_command::Kind::for_manifest(manifest) {
                command.load(&package)?;
            } else {
                super::load_one(&package)?;
            }
        }
    }
    // A second installer cannot replace a directory containing a plugin.
    fs::rename(package, target).context("无法将插件移入安装目录")?;
    Ok(())
}

pub fn install_skill(data: &Path, source: &Path) -> Result<String> {
    let (id, skill) = SkillPackage::read(source)?;
    install_skill_package(data, &id, &skill, None)?;
    Ok(id)
}

fn install_skill_package(
    data: &Path,
    id: &str,
    skill: &SkillPackage,
    github: Option<&GithubSource>,
) -> Result<()> {
    let root = data.join("plugins");
    let target = root.join(id);
    let add_references = match target.symlink_metadata() {
        Ok(metadata) => {
            ensure!(
                skill.archive.is_none()
                    && skill.references.is_some()
                    && super::context_pack::plain_directory(&metadata)
                    && read_skill_versions(&target)?.is_none()
                    && !target.join(SKILL_ARCHIVE).try_exists()?
                    && super::plugin_file(&target.join("SKILL.md"), super::SKILL_LIMIT)
                        .is_ok_and(|original| original == skill.document)
                    && target
                        .join("references")
                        .symlink_metadata()
                        .is_err_and(|error| error.kind() == ErrorKind::NotFound),
                "已有同名插件目录：{id}"
            );
            true
        }
        Err(err) if err.kind() == ErrorKind::NotFound => false,
        Err(err) => return Err(err).context("无法检查插件安装目录"),
    };
    let staging = tempfile::Builder::new()
        .prefix(STAGING_PREFIX)
        .tempdir_in(&root)?;
    let package = staging.path().join(id);
    fs::create_dir(&package)?;
    skill.write(&package)?;
    if add_references {
        fs::rename(package.join("references"), target.join("references"))
            .context("无法补齐已安装技能的参考资料")?;
    } else {
        if let Some(github) = github {
            save_github_source(&package, &skill.digest(), github)?;
        }
        fs::rename(package, target).context("无法将技能移入插件目录")?;
    }
    Ok(())
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct GithubSource {
    pub(crate) source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) update_source: Option<String>,
}

#[derive(Deserialize)]
struct SavedGithubSource {
    sha256: String,
    github: GithubSource,
}

const SKILL_GITHUB: &str = ".mocon-skill-github.json";

fn read_github_source(directory: &Path, digest: &str) -> Option<GithubSource> {
    let bytes = super::plugin_file(&directory.join(SKILL_GITHUB), 16 * 1024).ok()?;
    let saved: SavedGithubSource = serde_json::from_slice(&bytes).ok()?;
    if saved.sha256 != digest {
        return None;
    }
    GithubSkill::parse(&saved.github.source).ok()?;
    if let Some(update) = &saved.github.update_source {
        GithubSkill::parse(update).ok()?;
    }
    Some(saved.github)
}

fn save_github_source(directory: &Path, digest: &str, github: &GithubSource) -> Result<()> {
    crate::store::atomic_write(
        &directory.join(SKILL_GITHUB),
        &serde_json::to_vec(&serde_json::json!({"sha256": digest, "github": github}))?,
    )
}

pub(crate) mod inspection;

#[derive(Serialize)]
pub(crate) struct SkillPreview {
    pub id: String,
    pub description: String,
    pub manual_only: bool,
    pub sha256: String,
    pub references: Vec<String>,
    pub prepared_operations: Vec<String>,
    pub pdf_bridge: bool,
    #[serde(flatten)]
    pub(crate) github: Option<GithubSource>,
    #[cfg(feature = "desktop")]
    #[serde(skip)]
    pub(crate) reference_hashes: std::collections::BTreeMap<String, String>,
    #[serde(skip)]
    package: SkillPackage,
}

pub(crate) fn inspect_skill(source: &Path) -> Result<SkillPreview> {
    let (id, package) = SkillPackage::read(source)?;
    preview_skill(id, package, None)
}

fn preview_skill(
    id: String,
    package: SkillPackage,
    github: Option<GithubSource>,
) -> Result<SkillPreview> {
    let (references, pdf_bridge) = match &package.archive {
        Some(raw) => {
            let mut archive = SkillArchive::read(raw)?;
            (archive.references()?, archive.pdf_bridge().is_some())
        }
        None => (None, false),
    };
    let text_references = references.as_ref().or(package.references.as_ref());
    let manifest = super::parse_skill(&package.document)?;
    Ok(SkillPreview {
        id,
        description: manifest.description,
        manual_only: manifest.manual_only,
        sha256: package.digest(),
        references: text_references
            .into_iter()
            .flat_map(|pack| &pack.files)
            .map(|file| file.name.clone())
            .collect(),
        prepared_operations: package.operations.iter().map(|op| op.name()).collect(),
        pdf_bridge,
        github,
        #[cfg(feature = "desktop")]
        reference_hashes: text_references
            .into_iter()
            .flat_map(|pack| &pack.files)
            .map(|file| (file.name.clone(), file.sha256.clone()))
            .collect(),
        package,
    })
}

impl SkillPreview {
    pub(crate) fn apply(&self, data: &Path, update: bool) -> Result<()> {
        // ponytail: keep the bounded package in memory so confirmation installs the reviewed bytes.
        if update {
            update_skill_package(data, self, None, None, None)
        } else {
            install_skill_package(data, &self.id, &self.package, self.github.as_ref())
        }
    }
}

#[cfg(feature = "desktop")]
impl SkillPreview {
    pub(crate) fn document(&self) -> &str {
        std::str::from_utf8(&self.package.document).expect("validated SKILL.md")
    }

    pub(crate) fn installed(data: &Path, id: &str) -> Result<Self> {
        let package = installed_skill(data, id)?;
        let state = read_skill_versions(&package)?;
        let (installed, digest) = current_skill(&package, id, state.as_ref())?;
        let directory = active_skill_directory(&package)?;
        preview_skill(
            id.into(),
            installed,
            read_github_source(&directory, &digest),
        )
    }

    pub(crate) fn archive_changed(&self, baseline: &Self) -> bool {
        self.package.archive != baseline.package.archive
    }

    pub(crate) fn revise_instructions(&self, before: &str, after: &str) -> Result<Self> {
        ensure!(!after.trim().is_empty(), "请填写要纳入的技能指令");
        let original = self.document();
        let header_end = original
            .split_inclusive('\n')
            .scan(0, |end, line| {
                *end += line.len();
                Some((line, *end))
            })
            .skip(1)
            .find_map(|(line, end)| (line.trim_end_matches(['\r', '\n']) == "---").then_some(end))
            .context("无法分离 SKILL.md 的 YAML 头部")?;
        let (header, body) = original.split_at(header_end);
        let newline = if header.ends_with("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let normalize = |text: &str| text.replace("\r\n", "\n").replace('\n', newline);
        let after = normalize(after);
        let content = if before.trim().is_empty() {
            format!(
                "{header}{}{newline}{newline}{}{newline}",
                body.trim_end_matches(['\r', '\n']),
                after.trim_end_matches(['\r', '\n'])
            )
        } else {
            let before = normalize(before);
            let start = body
                .find(&before)
                .context("SKILL.md 正文找不到要替换的原文")?;
            ensure!(
                body.rfind(&before) == Some(start),
                "要替换的原文在正文中出现多次"
            );
            format!(
                "{header}{}{after}{}",
                &body[..start],
                &body[start + before.len()..]
            )
        };
        ensure!(content != original, "技能正文没有变化");
        ensure!(
            content.len() as u64 <= super::SKILL_LIMIT,
            "更新后的 SKILL.md 超过大小上限"
        );
        let document = content.into_bytes();
        let package = if let Some(raw) = &self.package.archive {
            use std::io::Write as _;
            let mut archive = SkillArchive::read(raw)?;
            let mut updated = zip::ZipWriter::new(Cursor::new(Vec::new()));
            let entry = format!("{}/SKILL.md", self.id);
            // ponytail: replace SKILL.md and copy every other entry as compressed bytes.
            for index in 0..archive.zip.len() {
                let file = archive.zip.by_index_raw(index)?;
                if file.name() == entry {
                    updated.start_file(
                        &entry,
                        zip::write::SimpleFileOptions::default()
                            .compression_method(zip::CompressionMethod::Deflated),
                    )?;
                    updated.write_all(&document)?;
                } else {
                    updated.raw_copy_file(file)?;
                }
            }
            let bytes = updated.finish()?.into_inner();
            ensure!(
                bytes.len() as u64 <= SKILL_ARCHIVE_LIMIT,
                "更新后的 Skill ZIP 超过大小上限"
            );
            SkillPackage::zipped(bytes)?.1
        } else {
            SkillPackage {
                document,
                references: self.package.references.clone(),
                archive: None,
                operations: Vec::new(),
            }
        };
        preview_skill(self.id.clone(), package, None)
    }

    pub(crate) fn apply_reviewed(
        &self,
        data: &Path,
        baseline: &str,
        report: Option<&serde_json::Value>,
        origin: Option<&SkillOrigin>,
    ) -> Result<()> {
        update_skill_package(data, self, Some(baseline), report, origin)
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SkillOrigin {
    pub(crate) baseline: String,
    pub(crate) turn: i64,
    pub(crate) artifact: usize,
    pub(crate) sha256: String,
    pub(crate) bytes: std::ops::Range<usize>,
}

#[cfg(feature = "desktop")]
pub(crate) fn installed_skill_origin(data: &Path, id: &str) -> Result<Option<SkillOrigin>> {
    let package = installed_skill(data, id)?;
    let directory = active_skill_directory(&package)?;
    match super::plugin_file(&directory.join(".mocon-skill-origin.json"), 1024) {
        Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
        Err(error)
            if error
                .downcast_ref::<std::io::Error>()
                .is_some_and(|err| err.kind() == ErrorKind::NotFound) =>
        {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

struct SkillPackage {
    document: Vec<u8>,
    references: Option<super::context_pack::Pack>,
    archive: Option<Vec<u8>>,
    operations: Vec<Arc<SkillOperation>>,
}

impl SkillPackage {
    fn read(source: &Path) -> Result<(String, Self)> {
        if source
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
        {
            let raw = super::plugin_file(source, SKILL_ARCHIVE_LIMIT)?;
            return Self::zipped(raw);
        }
        ensure!(
            source.file_name().is_some_and(|name| name == "SKILL.md"),
            "请选择 SKILL.md 或整套 Skill ZIP"
        );
        let document = super::plugin_file(source, super::SKILL_LIMIT)?;
        let id = super::parse_skill(&document)?.title;
        let directory = source.parent().context("无法定位技能目录")?;
        let archive = saved_archive(directory)?;
        let (references, operations) = if let Some(raw) = &archive {
            let mut archive = SkillArchive::read(raw)?;
            ensure!(
                archive.document == document,
                "已安装的 Skill ZIP 与入口内容不符"
            );
            (None, archive.operations()?)
        } else {
            (
                super::context_pack::Pack::skill_references(directory, &id)?,
                Vec::new(),
            )
        };
        Ok((
            id,
            Self {
                document,
                references,
                archive,
                operations,
            },
        ))
    }

    fn zipped(raw: Vec<u8>) -> Result<(String, Self)> {
        let mut archive = SkillArchive::read(&raw)?;
        let operations = archive.operations()?;
        Ok((
            archive.id,
            Self {
                document: archive.document,
                references: None,
                archive: Some(raw),
                operations,
            },
        ))
    }

    fn digest(&self) -> String {
        skill_digest(
            &self.document,
            self.references.as_ref(),
            self.archive.as_deref(),
        )
    }

    fn write(&self, package: &Path) -> Result<()> {
        crate::store::atomic_write(&package.join("SKILL.md"), &self.document)?;
        if let Some(archive) = &self.archive {
            crate::store::atomic_write(&package.join(SKILL_ARCHIVE), archive)?;
        }
        if let Some(references) = &self.references {
            for file in &references.files {
                let destination = package.join(&file.name);
                fs::create_dir_all(destination.parent().expect("staged skill file"))?;
                crate::store::atomic_write(&destination, file.text.as_bytes())?;
            }
        }
        Ok(())
    }
}

struct SkillArchive<'a> {
    zip: zip::ZipArchive<Cursor<&'a [u8]>>,
    id: String,
    document: Vec<u8>,
}

impl<'a> SkillArchive<'a> {
    fn read(raw: &'a [u8]) -> Result<Self> {
        let mut zip = zip::ZipArchive::new(Cursor::new(raw)).context("无法读取 Skill ZIP")?;
        ensure!(
            zip.len() <= 2048
                && zip
                    .decompressed_size()
                    .is_some_and(|size| size <= 17 * 1024 * 1024),
            "Skill ZIP 解压后超过本地处理预算"
        );
        let mut paths = BTreeSet::new();
        let mut root = None;
        for index in 0..zip.len() {
            let entry = zip.by_index(index)?;
            let name = entry.name().trim_end_matches('/');
            let top = name
                .split('/')
                .next()
                .filter(|part| super::valid_plugin_id(part));
            ensure!(
                top.is_some()
                    && root.as_deref().is_none_or(|part| Some(part) == top)
                    && (entry.is_dir() || name.contains('/'))
                    && entry.enclosed_name().is_some()
                    && !entry.encrypted()
                    && !entry.is_symlink()
                    && name.split('/').all(|part| !matches!(part, "" | "." | ".."))
                    && !name
                        .chars()
                        .any(|ch| ch.is_control() || matches!(ch, '\\' | ':'))
                    && paths.insert(name.to_lowercase()),
                "Skill ZIP 需要一个根目录和安全、唯一的文件路径"
            );
            if root.is_none() {
                root = top.map(str::to_owned);
            }
        }
        let id = root.context("Skill ZIP 缺少根目录")?;
        let document = read_zip_bytes(
            &mut zip.by_name(&format!("{id}/SKILL.md"))?,
            super::SKILL_LIMIT,
        )?;
        ensure!(
            super::parse_skill(&document)?.title == id,
            "SKILL.md 的 name 须与 ZIP 根目录一致"
        );
        Ok(Self { zip, id, document })
    }

    fn references(&mut self) -> Result<Option<super::context_pack::Pack>> {
        let prefix = format!("{}/", self.id);
        let mut names = self
            .zip
            .file_names()
            .filter_map(|name| {
                let relative = name.strip_prefix(&prefix)?;
                (!relative.ends_with('/')
                    && relative != "SKILL.md"
                    && relative != "LICENSE.txt"
                    && Path::new(relative)
                        .extension()
                        .is_some_and(|ext| matches!(ext.to_str(), Some("md" | "txt"))))
                .then(|| (name.to_owned(), relative.to_owned()))
            })
            .collect::<Vec<_>>();
        names.sort_by(|a, b| {
            (!a.1.starts_with("MOCON-ORIGINAL"), &a.1)
                .cmp(&(!b.1.starts_with("MOCON-ORIGINAL"), &b.1))
        });
        let mut remaining = 128 * 1024;
        let mut texts = Vec::new();
        // ponytail: the complete archive stays on disk. Expose bounded UTF-8 references on demand.
        for (name, relative) in names.into_iter().take(64) {
            let mut entry = self.zip.by_name(&name)?;
            if entry.size() <= remaining {
                let bytes = read_zip_bytes(&mut entry, remaining)?;
                if let Ok(text) = String::from_utf8(bytes)
                    && !text.contains('\0')
                {
                    remaining -= text.len() as u64;
                    texts.push((relative, text));
                }
            }
        }
        Ok(super::context_pack::Pack::from_skill_texts(&self.id, texts))
    }

    fn pdf_bridge(&mut self) -> Option<super::skill_pdf::Bridge> {
        use super::skill_pdf::{Bridge, REQUEST_SCRIPT, SCRIPT};
        let mut matches = |path, script: &[u8]| {
            self.zip
                .by_name(path)
                .ok()
                .and_then(|mut entry| read_zip_bytes(&mut entry, script.len() as u64).ok())
                .is_some_and(|bytes| bytes == script)
        };
        if self.id != "pdf" || !matches("pdf/scripts/mocon_pdf.py", SCRIPT) {
            return None;
        }
        Some(
            if matches("pdf/scripts/mocon_pdf_request.py", REQUEST_SCRIPT) {
                Bridge::Sentence
            } else {
                Bridge::Classic
            },
        )
    }

    fn operations(&mut self) -> Result<Vec<Arc<SkillOperation>>> {
        let prefix = format!("{}/mocon-prepared/", self.id);
        let limit = prepared::MAX_PACKAGE as u64;
        let index = match self.zip.by_name(&format!("{prefix}index.json")) {
            Ok(mut file) => read_zip_bytes(&mut file, limit)?,
            Err(zip::result::ZipError::FileNotFound) => return Ok(Vec::new()),
            Err(error) => return Err(error.into()),
        };
        prepared::skill_operations(&index, |path| {
            read_zip_bytes(&mut self.zip.by_name(&format!("{prefix}{path}"))?, limit)
        })
    }
}

fn read_zip_bytes(
    entry: &mut zip::read::ZipFile<'_, Cursor<&[u8]>>,
    limit: u64,
) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    ensure!(
        entry.is_file() && entry.size() <= limit,
        "Skill ZIP 条目超过读取预算"
    );
    (&mut *entry).take(limit + 1).read_to_end(&mut data)?;
    ensure!(data.len() as u64 == entry.size(), "Skill ZIP 条目长度不符");
    Ok(data)
}

fn saved_archive(directory: &Path) -> Result<Option<Vec<u8>>> {
    match super::plugin_file(&directory.join(SKILL_ARCHIVE), SKILL_ARCHIVE_LIMIT) {
        Ok(raw) => Ok(Some(raw)),
        Err(error)
            if error
                .downcast_ref::<std::io::Error>()
                .is_some_and(|err| err.kind() == ErrorKind::NotFound) =>
        {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

fn skill_digest(
    document: &[u8],
    references: Option<&super::context_pack::Pack>,
    archive: Option<&[u8]>,
) -> String {
    let mut hash = Sha256::new();
    hash.update(Sha256::digest(document));
    if let Some(references) = references {
        for file in &references.files {
            hash.update(file.name.as_bytes());
            hash.update([0]);
            hash.update(file.sha256.as_bytes());
        }
    }
    if let Some(archive) = archive {
        hash.update(Sha256::digest(archive));
    }
    format!("{:x}", hash.finalize())
}

pub(super) fn skill_context(
    directory: &Path,
    id: &str,
    document: &[u8],
) -> Result<(
    String,
    Option<super::context_pack::Pack>,
    Option<super::skill_pdf::Bridge>,
    Vec<Arc<SkillOperation>>,
)> {
    let Some(raw) = saved_archive(directory)? else {
        let references = super::context_pack::Pack::skill_references(directory, id)?;
        let revision = skill_digest(document, references.as_ref(), None);
        return Ok((revision, references, None, Vec::new()));
    };
    let mut archive = SkillArchive::read(&raw)?;
    ensure!(
        archive.id == id && archive.document == document,
        "已安装的 Skill ZIP 与入口内容不符"
    );
    Ok((
        skill_digest(document, None, Some(&raw)),
        archive.references()?,
        archive.pdf_bridge(),
        archive.operations()?,
    ))
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SkillVersions {
    current: String,
    previous: String,
    #[serde(default)]
    history: Vec<SkillVersionChange>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SkillVersionChange {
    pub(crate) at: i64,
    pub(crate) from: String,
    pub(crate) to: String,
    pub(crate) rollback: bool,
    pub(crate) evaluated: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) retrospective_turn: Option<i64>,
}

impl SkillVersions {
    fn activate(
        mut self,
        package: &Path,
        rollback: bool,
        evaluated: bool,
        retrospective_turn: Option<i64>,
    ) -> Result<()> {
        // ponytail: retain the last 32 switches in the same atomic write as the active pointer.
        // Use a transactional journal if separate long-term audit retention is needed.
        if self.history.len() == SKILL_HISTORY_LIMIT {
            self.history.remove(0);
        }
        self.history.push(SkillVersionChange {
            at: jiff::Timestamp::now().as_second(),
            from: self.previous.clone(),
            to: self.current.clone(),
            rollback,
            evaluated,
            retrospective_turn,
        });
        crate::store::atomic_write(&package.join(SKILL_STATE), &serde_json::to_vec(&self)?)
    }
}

fn read_skill_versions(package: &Path) -> Result<Option<SkillVersions>> {
    let path = package.join(SKILL_STATE);
    match path.symlink_metadata() {
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error).context("无法读取技能版本记录"),
    }
    let state: SkillVersions = serde_json::from_slice(&super::plugin_file(&path, 16 * 1024)?)?;
    let valid = |id: &str| {
        id.len() == 64
            && id
                .bytes()
                .all(|ch| ch.is_ascii_digit() || (b'a'..=b'f').contains(&ch))
    };
    ensure!(
        valid(&state.current) && valid(&state.previous) && state.current != state.previous,
        "技能版本记录无效"
    );
    ensure!(
        state.history.len() <= SKILL_HISTORY_LIMIT
            && state.history.last().is_none_or(|change| {
                change.from == state.previous && change.to == state.current
            })
            && state.history.iter().all(|change| {
                valid(&change.from) && valid(&change.to) && change.from != change.to
            })
            && state
                .history
                .windows(2)
                .all(|pair| pair[0].to == pair[1].from),
        "技能版本变更历史无效"
    );
    Ok(Some(state))
}

fn skill_version_dir(package: &Path, revision: &str) -> Result<PathBuf> {
    let versions = package.join(SKILL_VERSIONS);
    let directory = versions.join(revision);
    ensure!(
        super::context_pack::plain_directory(&versions.symlink_metadata()?)
            && super::context_pack::plain_directory(&directory.symlink_metadata()?),
        "技能版本须为普通目录"
    );
    Ok(directory)
}

pub(super) fn active_skill_directory(package: &Path) -> Result<PathBuf> {
    match read_skill_versions(package)? {
        Some(state) => skill_version_dir(package, &state.current),
        None => Ok(package.to_owned()),
    }
}

#[cfg(feature = "desktop")]
pub(super) fn skill_version_controls(package: &Path) -> Option<bool> {
    if package.join("plugin.toml").try_exists().ok()? {
        return None;
    }
    let previous = read_skill_versions(package).ok()?.is_some();
    let original = package
        .join("SKILL.md")
        .symlink_metadata()
        .is_ok_and(|metadata| super::context_pack::plain_file(&metadata));
    (previous || original).then_some(previous)
}

fn installed_skill(data: &Path, id: &str) -> Result<PathBuf> {
    ensure!(super::valid_plugin_id(id), "无效的技能标识");
    let package = data.join("plugins").join(id);
    ensure!(
        super::context_pack::plain_directory(
            &package.symlink_metadata().context("请先导入该技能")?
        ) && !package.join("plugin.toml").try_exists()?,
        "请先导入同名 SKILL.md 技能"
    );
    Ok(package)
}

#[cfg(feature = "desktop")]
pub(crate) fn installed_skill_history(data: &Path, id: &str) -> Result<Vec<SkillVersionChange>> {
    let package = installed_skill(data, id)?;
    Ok(read_skill_versions(&package)?.map_or_else(Vec::new, |state| state.history))
}

fn check_saved_skill(package: &Path, id: &str, revision: &str) -> Result<()> {
    let directory = skill_version_dir(package, revision)?;
    let (name, skill) = SkillPackage::read(&directory.join("SKILL.md"))?;
    ensure!(
        name == id && skill.digest() == revision,
        "已保存的技能版本已变更，请核对文件后再操作"
    );
    Ok(())
}

fn save_skill_version(
    package: &Path,
    id: &str,
    revision: &str,
    skill: &SkillPackage,
    github: Option<&GithubSource>,
) -> Result<()> {
    let versions = package.join(SKILL_VERSIONS);
    fs::create_dir_all(&versions)?;
    ensure!(
        super::context_pack::plain_directory(&versions.symlink_metadata()?),
        "技能版本目录无效"
    );
    let destination = versions.join(revision);
    if destination.try_exists()? {
        check_saved_skill(package, id, revision)?;
        if let Some(github) = github
            && read_github_source(&destination, revision).is_none()
        {
            save_github_source(&destination, revision, github)?;
        }
        return Ok(());
    }
    let staging = tempfile::Builder::new()
        .prefix(STAGING_PREFIX)
        .tempdir_in(&versions)?;
    let folder = staging.path().join(revision);
    fs::create_dir(&folder)?;
    skill.write(&folder)?;
    if let Some(github) = github {
        save_github_source(&folder, revision, github)?;
    }
    fs::rename(folder, destination).context("无法保存技能版本")?;
    Ok(())
}

pub(crate) fn update_skill(data: &Path, expected: Option<&str>, source: &Path) -> Result<String> {
    let candidate = inspect_skill(source)?;
    ensure!(
        expected.is_none_or(|expected| expected == candidate.id),
        "请选择同名技能的新版本"
    );
    candidate.apply(data, true)?;
    Ok(candidate.id)
}

fn current_skill(
    package: &Path,
    id: &str,
    state: Option<&SkillVersions>,
) -> Result<(SkillPackage, String)> {
    let directory = match state {
        Some(state) => skill_version_dir(package, &state.current)?,
        None => package.to_owned(),
    };
    let (name, installed) = SkillPackage::read(&directory.join("SKILL.md"))?;
    let previous = installed.digest();
    ensure!(
        name == id && state.is_none_or(|state| state.current == previous),
        "当前技能版本已变更，请核对文件后再操作"
    );
    Ok((installed, previous))
}

fn check_review_versions(report: &serde_json::Value, previous: &str, current: &str) -> Result<()> {
    let pair = &report["skill_versions"];
    let version = |side: &str| {
        pair[side]
            .get("version_sha256")
            .unwrap_or(&pair[side]["candidate_id"])
            .as_str()
    };
    ensure!(
        version("baseline") == Some(previous) && version("candidate") == Some(current),
        "评测关联的技能版本已变化"
    );
    Ok(())
}

fn update_skill_package(
    data: &Path,
    candidate: &SkillPreview,
    expected: Option<&str>,
    report: Option<&serde_json::Value>,
    origin: Option<&SkillOrigin>,
) -> Result<()> {
    let id = &candidate.id;
    let package = installed_skill(data, id)?;
    let state = read_skill_versions(&package)?;
    let (installed, previous) = current_skill(&package, id, state.as_ref())?;
    ensure!(
        expected.is_none_or(|digest| digest == previous),
        "审阅后当前技能已变化，请重新打开预览"
    );
    let current = candidate.package.digest();
    ensure!(current != previous, "所选内容与当前技能版本相同");
    if let Some(report) = report {
        check_review_versions(report, &previous, &current)?;
    }
    if let Some(origin) = origin {
        ensure!(origin.baseline == previous, "技能改进所依据的版本已变化");
    }
    // ponytail: keep content-addressed copies. Add retention if large local catalogs accumulate revisions.
    let previous_source = read_github_source(&active_skill_directory(&package)?, &previous);
    save_skill_version(
        &package,
        id,
        &previous,
        &installed,
        previous_source.as_ref(),
    )?;
    save_skill_version(
        &package,
        id,
        &current,
        &candidate.package,
        candidate.github.as_ref(),
    )?;
    if let Some(report) = report {
        let path =
            skill_version_dir(&package, &current)?.join(format!(".mocon-eval-{previous}.json"));
        crate::store::atomic_write(&path, &serde_json::to_vec(report)?)?;
    }
    if let Some(origin) = origin {
        let path = skill_version_dir(&package, &current)?.join(".mocon-skill-origin.json");
        crate::store::atomic_write(&path, &serde_json::to_vec(origin)?)?;
    }
    if let Some(expected) = expected {
        let live = read_skill_versions(&package)?;
        let (_, digest) = current_skill(&package, id, live.as_ref())?;
        ensure!(digest == expected, "审阅后当前技能已变化，请重新打开预览");
    }
    SkillVersions {
        current,
        previous,
        history: state.map_or_else(Vec::new, |state| state.history),
    }
    .activate(
        &package,
        false,
        report.is_some(),
        origin.map(|origin| origin.turn),
    )
}

#[cfg(feature = "desktop")]
pub(crate) fn installed_skill_review(data: &Path, id: &str) -> Result<Option<serde_json::Value>> {
    let package = installed_skill(data, id)?;
    let Some(state) = read_skill_versions(&package)? else {
        return Ok(None);
    };
    let path = skill_version_dir(&package, &state.current)?
        .join(format!(".mocon-eval-{}.json", state.previous));
    match path.symlink_metadata() {
        Ok(metadata) => ensure!(
            super::context_pack::plain_file(&metadata),
            "技能评测记录须为普通文件"
        ),
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    }
    check_saved_skill(&package, id, &state.current)?;
    check_saved_skill(&package, id, &state.previous)?;
    let report = serde_json::from_reader(fs::File::open(path)?)?;
    check_review_versions(&report, &state.previous, &state.current)?;
    Ok(Some(report))
}

pub(crate) fn rollback_skill(data: &Path, id: &str) -> Result<()> {
    let package = installed_skill(data, id)?;
    let mut state = read_skill_versions(&package)?.context("这个技能还没有上一版")?;
    check_saved_skill(&package, id, &state.current)?;
    check_saved_skill(&package, id, &state.previous)?;
    std::mem::swap(&mut state.current, &mut state.previous);
    state.activate(&package, true, false, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Router, response::Redirect, routing::get};
    use std::io::Write;

    #[test]
    fn skill_zip_checks_prepared_operations_before_install_or_update() -> Result<()> {
        let data = tempfile::tempdir()?;
        let root = data.path();
        fs::create_dir(root.join("plugins"))?;
        let audit = CATEGORIES
            .iter()
            .flat_map(|(_, entries)| *entries)
            .find(|entry| entry.id == "skill-audit")
            .context("技能能力审阅未列在市场")?;
        install_bundled(root, audit)?;
        assert!(super::super::load(&root.join("plugins")).skill_audit);
        let input = root.join("time.zip");
        let recipe = include_bytes!(
            "../../../../prepared/skill-bridges/dotnet-timezone/mocon-prepared/packages/dotnet-utc-local-1.0.0.json"
        );
        let path = "packages/dotnet-utc-local-1.0.0.json";
        let make_zip = |bytes: &[u8]| -> Result<()> {
            let index = serde_json::to_vec(&serde_json::json!({"format": 1, "packages": [{
                "id": "dotnet-utc-local", "version": "1.0.0", "path": path, "clock_input": "time",
                "sha256": format!("{:x}", Sha256::digest(recipe)),
            }]}))?;
            let mut zip = zip::ZipWriter::new(fs::File::create(&input)?);
            for (name, content) in [
                ("time/SKILL.md".into(), b"---\nname: time\ndescription: Read time\n---\n````markdown\n```bash\nExample fence\n```\n````\n~~~pwsh\nWrite-Output 'clock'\n~~~".as_slice()),
                ("time/references/notes.md".into(), b"Check the supplied date.\n```bash\nprintf clock\n```".as_slice()),
                ("time/mocon-prepared/index.json".into(), index.as_slice()),
                (format!("time/mocon-prepared/{path}"), bytes),
            ] {
                zip.start_file(name, zip::write::SimpleFileOptions::default())?;
                zip.write_all(content)?;
            }
            zip.finish()?;
            Ok(())
        };
        make_zip(b"modified operation")?;
        assert!(inspect_skill(&input).is_err());
        assert!(install_skill(root, &input).is_err());
        let target = root.join("plugins/time");
        assert!(!target.exists());
        make_zip(recipe)?;
        let preview = inspect_skill(&input)?;
        assert_eq!(preview.prepared_operations, ["skill_dotnet_utc_local"]);
        let report = preview.inspect_details()?;
        assert_eq!(report.text_files_checked, 2);
        assert_eq!(
            report.operations[0].mcp_bindings,
            BTreeSet::from(["mcp.time.convert".to_owned()])
        );
        assert_eq!(report.shell_blocks_total, 2);
        assert_eq!(
            report
                .shell_blocks
                .iter()
                .map(|block| (block.file.as_str(), block.line, block.language.as_str()))
                .collect::<Vec<_>>(),
            [("SKILL.md", 10, "pwsh"), ("references/notes.md", 2, "bash")]
        );
        assert!(!target.exists());
        super::super::set_plugin_enabled(&root.join("plugins"), "skill-audit", false)?;
        assert!(!super::super::load(&root.join("plugins")).skill_audit);
        assert_eq!(install_skill(root, &input)?, "time");
        make_zip(b"modified operation")?;
        assert!(update_skill(root, Some("time"), &input).is_err());
        let workflow = super::super::load_one(&target)?;
        assert_eq!(workflow.prepared_operations.len(), 1);
        assert_eq!(
            workflow.prepared_operations[0].name(),
            "skill_dotnet_utc_local"
        );
        assert_eq!(
            workflow.prepared_operations[0].clock_input.as_deref(),
            Some("time")
        );
        Ok(())
    }

    #[test]
    fn skill_zip_install_updates_and_restores_the_complete_package() -> Result<()> {
        let data = tempfile::tempdir()?;
        let root = data.path();
        fs::create_dir(root.join("plugins"))?;
        let input = root.join("pdf-prepared.zip");
        let write_zip = |script: &[u8], path: &str| -> Result<()> {
            let mut archive = zip::ZipWriter::new(fs::File::create(&input)?);
            for (name, content) in [
                (
                    "pdf/SKILL.md",
                    b"---\nname: pdf\ndescription: Process PDFs\n---\nRead PDF instructions.\n"
                        .as_slice(),
                ),
                ("pdf/FORMS.md", b"Form instructions".as_slice()),
                ("pdf/scripts/mocon_pdf.py", script),
                (path, b"\0\xff".as_slice()),
            ] {
                archive.start_file(name, zip::write::SimpleFileOptions::default())?;
                archive.write_all(content)?;
            }
            archive.finish()?;
            Ok(())
        };
        write_zip(super::super::skill_pdf::SCRIPT, "pdf/../outside.bin")?;
        assert!(install_skill(root, &input).is_err());
        write_zip(super::super::skill_pdf::SCRIPT, "pdf/assets/sample.bin")?;
        let approved = fs::read(&input)?;
        let package = root.join("plugins/pdf");
        let preview = inspect_skill(&input)?;
        assert!(!package.exists());
        assert_eq!(preview.id, "pdf");
        assert_eq!(preview.references, ["FORMS.md"]);
        assert!(preview.pdf_bridge);
        write_zip(b"changed script", "pdf/assets/sample.bin")?;
        let updated = inspect_skill(&input)?;
        assert!(!updated.pdf_bridge);
        assert_ne!(updated.sha256, preview.sha256);
        preview.apply(root, false)?;
        assert_eq!(fs::read(package.join(SKILL_ARCHIVE))?, approved);
        assert!(install_skill(root, &input).is_err());
        let loaded = super::super::load_one(&package)?;
        assert_eq!(
            loaded.prepared_pdf,
            Some(super::super::skill_pdf::Bridge::Classic)
        );
        assert_eq!(loaded.context_pack.unwrap().files[0].name, "FORMS.md");
        write_zip(b"changed again", "pdf/assets/sample.bin")?;
        updated.apply(root, true)?;
        assert_eq!(
            inspect_skill(&active_skill_directory(&package)?.join("SKILL.md"))?.sha256,
            updated.sha256
        );
        assert!(super::super::load_one(&package)?.prepared_pdf.is_none());
        rollback_skill(root, "pdf")?;
        assert!(super::super::load_one(&package)?.prepared_pdf.is_some());
        assert_eq!(
            fs::read(active_skill_directory(&package)?.join(SKILL_ARCHIVE))?,
            approved
        );
        Ok(())
    }

    #[test]
    fn skill_versions_switch_instructions_and_references_together() -> Result<()> {
        let data = tempfile::tempdir()?;
        let root = data.path();
        fs::create_dir(root.join("plugins"))?;
        fs::create_dir(root.join("references"))?;
        let input = root.join("SKILL.md");
        let reference = root.join("references/outline.md");
        let write = |instructions: &str, ref_text: &str| -> Result<()> {
            fs::write(
                &input,
                format!("---\nname: notes\ndescription: Organize notes\n---\n{instructions}\n"),
            )?;
            fs::write(&reference, ref_text)?;
            Ok(())
        };
        let check = |instructions: &str, ref_text: &str| -> Result<()> {
            let loaded = super::super::load(&root.join("plugins"));
            let workflow = loaded.workflows.first().context("缺少已加载的测试技能")?;
            assert_eq!(workflow.instructions, instructions);
            assert_eq!(
                workflow.context_pack.as_ref().unwrap().files[0].text,
                ref_text
            );
            Ok(())
        };
        write("First instructions", "First reference")?;
        assert_eq!(install_skill(root, &input)?, "notes");
        let package = root.join("plugins/notes");
        let original = fs::read(package.join("SKILL.md"))?;
        write("Second instructions", "Second reference")?;
        assert!(update_skill(root, Some("different"), &input).is_err());
        assert_eq!(update_skill(root, Some("notes"), &input)?, "notes");
        assert_eq!(fs::read(package.join("SKILL.md"))?, original);
        check("Second instructions", "Second reference")?;
        rollback_skill(root, "notes")?;
        check("First instructions", "First reference")?;
        rollback_skill(root, "notes")?;
        let state_path = package.join(SKILL_STATE);
        let versions = read_skill_versions(&package)?.context("缺少版本信息")?;
        let changes = &versions.history;
        assert_eq!(changes.len(), 3);
        assert!(!changes[0].rollback && changes[1].rollback && changes[2].rollback);
        assert_eq!(changes[0].from, changes[1].to);
        assert_eq!(changes[0].to, changes[2].to);

        fs::write(
            &state_path,
            serde_json::to_vec(&serde_json::json!({
                "current": versions.current, "previous": versions.previous,
            }))?,
        )?;
        check("Second instructions", "Second reference")?;
        assert!(read_skill_versions(&package)?.unwrap().history.is_empty());
        for _ in 0..=SKILL_HISTORY_LIMIT {
            rollback_skill(root, "notes")?;
        }
        assert_eq!(
            read_skill_versions(&package)?.unwrap().history.len(),
            SKILL_HISTORY_LIMIT
        );
        let state = fs::read(&state_path)?;
        fs::write(
            active_skill_directory(&package)?.join("references/outline.md"),
            "Manual edit",
        )?;
        assert!(rollback_skill(root, "notes").is_err());
        assert_eq!(fs::read(state_path)?, state);
        Ok(())
    }

    #[tokio::test]
    async fn market_checks_each_source_and_preserves_local_plugins() -> Result<()> {
        let data = tempfile::tempdir()?;
        let root = data.path().join("plugins");
        fs::create_dir(&root)?;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let ollama = &CATEGORIES[0].1[0];
        let router = Router::new()
            .route(
                "/modelscope/examples/ollama/model.toml",
                get(|| async { "unexpected manifest" }),
            )
            .route(
                "/mirror/examples/ollama/model.toml",
                get(|| async { Redirect::temporary("/asset") }),
            )
            .route("/asset", get(|| async { ollama.bundled }));
        let server = tokio::spawn(async move { axum::serve(listener, router).await });
        fs::write(
            data.path().join("plugin-sources.toml"),
            format!(
                "[[sources]]\nname='GitHub'\nbase_url='http://{address}/github'\n[[sources]]\nname='ModelScope'\nbase_url='http://{address}/modelscope'\n[[sources]]\nname='Hugging Face'\nbase_url='http://{address}/mirror'"
            ),
        )?;
        for listing in CATEGORIES.iter().flat_map(|(_, entries)| *entries) {
            match install(data.path(), listing).await? {
                Delivery::Downloaded(source) => {
                    assert_eq!(listing.id, "ollama");
                    assert_eq!(source, "Hugging Face");
                }
                Delivery::Bundled => assert_ne!(listing.id, "ollama"),
            }
        }
        let installed = super::super::load(&root);
        assert!(installed.errors.is_empty(), "{:?}", installed.errors);
        assert!(installed.notifications.is_some());
        let providers = CATEGORIES[0]
            .1
            .iter()
            .filter(|entry| entry.path.ends_with("/model.toml"));
        assert_eq!(installed.models.len(), providers.clone().count());
        assert_eq!(installed.workflows.len(), CATEGORIES[1].1.len());
        for entry in providers {
            assert!(installed.models.iter().any(|model| model.id() == entry.id));
        }
        assert!(installed.model_usage);
        for entry in CATEGORIES[1].1 {
            assert!(
                installed
                    .workflows
                    .iter()
                    .any(|workflow| workflow.id == entry.id)
            );
        }
        let local = root.join("ollama/model.toml");
        fs::write(&local, "user configuration")?;
        assert!(install(data.path(), ollama).await.is_err());
        assert_eq!(fs::read_to_string(local)?, "user configuration");
        server.abort();
        Ok(())
    }
}
