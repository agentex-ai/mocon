# Mocon 插件开发规范

本页适用于 Mocon 的 `version = 1` 插件。一个插件包是一个目录，清单放在目录根下。按用途选择对应的入口文件。

| 用途 | 入口文件 | 随包文件 |
| --- | --- | --- |
| 连接模型服务 | `model.toml` | 仅清单 |
| 添加工作流 | `plugin.toml` | 可附 `tool.wasm`，也可连接 HTTP 服务或本机进程提供的 MCP 工具。 |
| 添加文本技能 | `SKILL.md` | 可附 `references/` 中的 UTF-8 Markdown 和文本 |
| 接入 filens 文档转换 | `processor.toml` | `converter-core.wasm`，可选 `preview/` |
| 本机音视频转录 | `transcription.toml` | 配置 FFmpeg、`whisper-cli` 与本机模型路径 |
| 计划任务 | `scheduler.toml` | 仅清单 |
| 工作流 Webhook | `webhook.toml` | 仅清单，由边缘服务加载 |
| 自动朗读回复 | `reply-autoplay.toml` | 仅清单，由 Windows、macOS 桌面加载 |
| 工作流收件箱 | `workflow-inbox.toml` | 仅清单，由边缘服务加载 |
| 任务排队 | `run-queue.toml` | 仅清单，由边缘服务加载 |
| 任务通知 | `notifications.toml` | 仅清单 |
| 运行诊断 | `run-diagnostics.toml` | 仅清单 |
| 外部内容安全标记 | `prompt-guard.toml` | 仅清单，在模型读取外部资料时标记疑似提示注入文本 |
| 知识页全库巡检 | `knowledge-review-all.toml` | 仅清单，按日复用现有网页引文复核 |
| 运行后改进候选 | `reflection-review.toml` | 仅清单，按需列出失败运行和同工作流完成运行数量，供用户打开原运行复盘 |
| 运行时指标 | `runtime-metrics.toml` | 仅清单，按需生成最近运行、耗时和模型代理状态的只读快照 |
| Companion 监控 | `companion-monitor.toml` | 仅清单，按需查看运行会话、活动摘要和由失败或等待状态派生的告警 |
| 上下文缓存 | `context-cache.toml` | 仅清单，启用短期有界上下文缓存接口，可选本地磁盘二级层，不写入运行历史 |
| 设备授权历史 | `edge-audit.toml` | 仅清单，记录家庭节点的配对与管理操作 |
| 评测报告对照 | `eval-comparison.toml` | 仅清单，启用桌面技能评测、样本版本、报告对照、批量评测、版本变更历史及复盘建议审阅。与「任务复盘」一同启用时，可从已保存历史找失败记录与同版本对照，并准备复盘草稿。配对设备可通过技能复盘候选接口读取同一份只读候选列表。 |
| 技能能力审阅 | `skill-audit.toml` | 仅清单，补充导入和更新预览中的 MCP 依赖与 Shell 代码块位置 |
| GitHub 技能来源 | `skill-sources.toml` | 仅清单，启用桌面常用来源与跨仓库筛选 |
| 模型验证 | `model-verification.toml` | 仅清单，启用桌面、独立代理和家庭节点的逐上游验证 |
| 桌面后台运行 | `desktop-background.toml` | 仅清单 |
| 草稿恢复 | `desktop-drafts.toml` | 仅清单 |
| 会话导航 | `conversation-navigation.toml` | 仅清单 |
| 产物库 | `artifact-library.toml` | 仅清单 |
| 知识页 | `knowledge-pages.toml` | 仅清单 |
| 模型用量 | `model-usage.toml` | 仅清单 |
| 上游错误诊断 | `upstream-diagnostics.toml` | 仅清单，由共享模型网关加载 |
| 供应商维护 | `provider-maintenance.toml` | 仅清单，由共享模型网关加载 |
| 供应商竞速 | `provider-race.toml` | 仅清单，由独立模型代理加载 |
| 自动任务历史备份 | `history-backup.toml` | 仅清单 |
| macOS 系统日历 | `system-calendar.toml` | 仅清单，通过 EventKit 访问系统日历 |
| 系统联系人 | `system-contacts.toml` | 仅清单，启用 macOS 通讯录页面和配对手机的字段选择器 |
| macOS 语音唤醒 | `voice-wake.toml` | 仅清单，通过系统本机语音识别填写草稿 |
| 公开网页渲染 | `web-render.toml` | Node.js、Playwright Core 与本机 Chromium 浏览器，仅用于交互型网页验证 |
| Parallel 网页搜索 | `parallel-search.toml` | 仅清单，为已安装的网页检索工作流提供可选关键词降级后端 |
| 终端网页操作 | `web-action.toml` | 仅清单，复用已配置的公开网页渲染 |
| 项目资料包 | `context-pack.toml` | 同目录的 UTF-8 Markdown 或纯文本 |
| 工作流记忆 | `memory.toml` | 仅清单 |
| 工作流推荐 | `intent.toml` | 官方 VALEN 服务仅需清单。llama.cpp、ncnn 或本机 worker 后端附分类头，本机进程后端还需推理程序和模型。 |

`.toml` 清单使用 UTF-8 TOML，加载器会拒绝未知字段。模型和工作流以目录名作为插件 ID，允许 1–48 个 ASCII 小写字母、数字或连字符，例如 `local-model`。标题和工作流说明须包含非空白字符，长度按 Unicode 字符计数。模型和工作流 TOML 清单各限 16 KiB，filens 清单限 4 KiB。清单和 WASM 文件须为普通文件。

可选连接适配器用于发现已有组网或转发的入口，当前处于架构设计阶段。 [外部连接适配](edge-cloud-architecture.md#可选的外部连接适配)

## 模型插件

以下 `model.toml` 放在 `ollama/` 下。启动 Ollama 并下载 `qwen3.5:4b` 后，安装此插件即可在 Mocon 任务中选择 `ollama/qwen`。

```toml
version = 1
title = "Ollama"
base_url = "http://127.0.0.1:11434/v1"

[models.qwen]
model = "qwen3.5:4b"
tools = true
```

| 字段 | 要求 |
| --- | --- |
| `version` | 必填，整数 `1`。 |
| `title` | 必填，1–48 个字符，显示在插件页。 |
| `protocol` | 可选，默认 `openai-chat`。写对应协议名以直连服务。 |
| `base_url` | 必填，所选协议的 HTTP(S) API 根地址，须含域名或 IP 地址，且无凭据、查询参数或片段。 |
| `location` | 可选，`local` 表示本地或自管局域网推理，`cloud` 表示云端推理。也可写在 `models.toml` 的供应商段。省略时仅自动标记回环地址。 |
| `api_key_env` | 可选，Mocon 启动进程的环境变量名，使用 ASCII 字母、数字或下划线。请求头由所选协议决定。 |
| `[models.<别名>]` | 至少一项。别名遵循插件 ID 的字符和长度规则。 |
| `model` | 每项必填，填写服务端实际接受的模型名。 |
| `tools` | 布尔值，省略时为 `false`。桌面任务需要模型支持工具调用并声明 `true`。 |
| `vision` | 布尔值，省略时为 `false`。含图片的桌面任务还需要模型支持视觉并声明 `true`。 |
| `image_generation` | 可选布尔值。声明该模型用于图片生成。此类路由单独设置一个上游目标。 |
| `context_window` | 可选正整数，表示对话模型在推理服务上实际启用的上下文 Token 数。自动生成的别名保留此值。 |
| `video_generation` | 可选字符串。`text` 表示文生视频，`image` 表示接收一张首帧图片。每个别名对应一个上游目标。 |
| `media_protocol` | 可选，清单顶层字段。默认 `openai`，异步百炼万相使用 `dashscope-wan`。也可写在 `models.toml` 的供应商段，已有的 `image_protocol` 是同一字段的旧名。 |

桌面端会请求流式回复。使用云端服务时，请求所含的任务内容和附件数据会发给实际命中的服务。API 密钥保存在启动环境中。

「设置 → 模型」按上游顺位显示推理位置。模型代理也将位置提供给家庭节点的运行诊断。该标记用于展示。限本机执行的路径仍检查供应商地址是否为回环。 [模型路由诊断](edge-api.md#模型路由诊断)

| `protocol` | API 根地址示例 | 桌面端请求路径 | 鉴权头 | 市场示例 |
| --- | --- | --- | --- | --- |
| `openai-chat` | `https://api.openai.com/v1` | `chat/completions` | `Authorization: Bearer` | `openai/mini` |
| `openai-responses` | `https://api.openai.com/v1` | `responses` | `Authorization: Bearer` | `openai-responses/mini` |
| `anthropic-messages` | `https://api.anthropic.com/v1` | `messages` | `x-api-key` | `anthropic/sonnet` |
| `gemini` | `https://generativelanguage.googleapis.com/v1beta` | `models/<模型>:streamGenerateContent?alt=sse` | `x-goog-api-key` | `gemini/flash` |

`models.toml` 中直接声明的 `[providers.<名称>]` 也可填写 `protocol`。桌面端会在同一供应商和模型的工具往返中保留 Responses 的加密推理条目和 Gemini 的工具签名。

每个清单模型自动生成 `<插件 ID>/<别名>` 路由。`models.toml` 中显式声明的同名路由优先。配置自定义路由时，用 `provider = "plugin/<插件 ID>"` 引用接入，再填写服务端模型名和该路由目标的能力。以下配置假设已安装 Ollama 与 DeepSeek 插件，并显式允许在 Ollama 临时不可用时尝试 DeepSeek。

```toml
[routes]
assistant = [
  { provider = "plugin/ollama", model = "qwen3.5:4b", tools = true },
  { provider = "plugin/deepseek", model = "deepseek-chat", tools = true },
]
```

桌面可以从本机 Ollama 目录选用模型。Mocon 对已配置的回环地址调用 `/api/show`，要求模型声明 `completion` 和 `tools`，并用返回的 `vision` 能力配置 `ollama/local`。选择保存到插件目录的 `ollama-selection.json`，桌面、家庭节点与独立网关共用插件加载器。显式配置的同名路由优先。插件地址变化后，可重新查看目录并选用模型。 [Ollama 模型详情](https://docs.ollama.com/api-reference/show-model-details) · [使用指南](guide.md#连接模型)

### 上游熔断

在模型插件的 `model.toml` 加上可选的 `[circuit_breaker]`。直接写在 `models.toml` 的供应商使用 `[providers.<名称>.circuit_breaker]`。两个字段均为正整数。

```toml
[circuit_breaker]
failures = 3
cooldown_seconds = 30
```

网关在连接失败或收到响应头时更新计数。连接错误、HTTP 408 和 5xx 增加失败次数，其他 HTTP 响应会清零。达到阈值后跳过该供应商，继续按路由顺序尝试符合能力要求的备选。冷却结束时，由下一次实际调用占用一个恢复探测名额。探测沿用同一套判定，收到正常响应后恢复转发，遇到上述故障则重新冷却。冷却和探测期间没有可尝试的上游时返回 HTTP 503。

熔断状态由当前代理进程保存。独立代理的 `/stats` 与边缘端的 `/v1/model-routes` 可查看 `circuit_breaker.state`、`consecutive_failures`、`retry_after_ms`。状态值为 `closed`、`open` 和 `half_open`。 [模型路由诊断](edge-api.md#模型路由诊断)

上游返回 `429`，或在可切换的失败响应中提供 `Retry-After` 时，模型代理会记录同一供应商的退避时间。网关接受秒数和 HTTP 日期，`429` 缺省退避 400 毫秒。独立代理在退避期内跳过该上游，按原顺序尝试可用备选。若所有候选都在退避而本次无须向上游发请求，独立代理返回 `429`，并用 `Retry-After` 给出最早的重试时间。`/stats` 的 `backoff_ms` 显示剩余退避，`attempts` 统计实际发出的请求。 [独立模型代理](guide.md#独立模型代理)

### 上游错误诊断

用 `mocon --plugins install upstream-diagnostics` 安装，或将清单放入模型配置同目录的 `plugins/upstream-diagnostics/`。桌面重新加载插件，家庭节点可使用 `mocon --plugins reload`，独立网关在启动时读取清单。

网关从失败的 JSON 响应识别已知错误码。最多同时检查四个错误响应，每次解析最多 16 KiB，读取预算为 30 毫秒。超过预算时，已读字节与剩余响应一起交还调用方，诊断使用已知的 HTTP 状态。记录的是归因枚举。退避依据 HTTP 状态及 `Retry-After`。桌面模型设置显示各上游最近一次请求的原因，运行诊断可查看每步的历史原因。 [插件清单](../plugins/upstream-diagnostics/upstream-diagnostics.toml) · [诊断接口](edge-api.md#模型路由诊断)

#### 上下文超长时切换

启用同一插件后，可在 `models.toml` 为同一对话别名的目标声明实际启用的 `context_window`。例如已配置 `local` 和 `remote` 上游时，可以按下列方式声明窗口。

```toml
[routes]
assistant = [
  { provider = "local", model = "short-chat", context_window = 8192, tools = true },
  { provider = "remote", model = "long-chat", context_window = 65536, tools = true },
]
```

当对话上游以 HTTP 400、413 或 422 和明确的结构化错误码拒绝超长请求时，网关按别名顺序尝试声明窗口更大的目标。目标仍须符合任务的工具和图片要求以及当时的凭据、熔断和退避状态。后备暂不可用时返回最近一次明确的超长回复。竞速主用提前收到超长拒绝时，也可以立即启动满足窗口要求的备选。

### 供应商维护

用 `mocon --plugins install provider-maintenance` 安装，或将清单放入 `models.toml` 同目录的 `plugins/provider-maintenance/`。桌面从「设置 → 模型 → 供应商维护」暂停或恢复供应商，操作原子保存到清单。桌面正在托管共享时，由家庭节点保存并即时应用。新运行读取更新后的维护设置，正在执行的运行继续使用手上的配置。通过桌面暂停和恢复时，沿用现有模型别名、主备顺序、上游健康状态和用量记录。 [清单示例](../plugins/provider-maintenance/provider-maintenance.toml)

也可以手动编辑 `paused` 数组，例如 `paused = ["primary", "plugin/ollama"]`。桌面重新加载插件，独立家庭节点在执行槽空闲时运行 `mocon --plugins reload`，独立代理重启后采用配置。加载会校验清单和供应商名称。

加载该清单的网关会在新对话、向量嵌入和图片视频生成请求中跳过暂停的目标。竞速路由有暂停的目标时沿用普通路由选择。符合本次请求要求的供应商均暂停时返回 HTTP `503`。桌面已经启动的运行沿用启动时的网关配置。管理员可主动发起供应商探测和模型验证，已经提交的媒体任务可继续查询状态和取回结果。 [诊断接口](edge-api.md#模型路由诊断)

### 供应商竞速

在独立代理的 `models.toml` 同目录下安装 `plugins/provider-race/provider-race.toml`。若此目录就是 `MOCON_HOME`，可运行 `mocon --plugins install provider-race`。在清单的 `[routes]` 中填写对话别名及延迟毫秒数，例如 `assistant = 750`，随后重启独立代理。每个启用的别名配置两个不同供应商，延迟可填 0 到 30000 毫秒。 [清单](../plugins/provider-race/provider-race.toml)

独立代理对该别名的纯文本 Chat Completions 请求先发主用上游。流式对话等待首段非空正文，明确的拒绝和错误事件按原协议交付。超过清单中的延迟仍在等待有效帧时，启动备选。代理回放选中上游已读取的 SSE 字节，再继续传输该上游的流。每路最多检查 64 KiB 前缀，从收到响应头起最多等待 90 秒。非流式对话按首个 HTTP 2xx 响应头选择。主用提前返回可切换的错误时，立即请求备选。`/stats` 的 `race_cancelled` 记录已发出但被代理取消的候选，请求与实际响应头分别计入 `attempts` 和 `headers_ok`。上游可能仍对取消的请求计费，本机用量记录交给客户端的实际响应。 [独立模型代理](guide.md#独立模型代理)

### 模型验证

在 `plugins/model-verification/` 安装 `model-verification.toml`，声明 `version = 1` 和 `kind = "model-verification"`。桌面按路由逐个验证上游。独立代理以 `models.toml` 所在目录加载同一清单，家庭节点从自己的插件目录加载。两者的本机管理客户端都可以调用 `POST /v1/model-verification`。 [验证接口](edge-api.md#模型路由诊断)

验证复用 Rust 代理的供应商协议、凭据和流式答复解析。所选模型需要返回对话正文，再根据路由声明完成测试工具调用及回执复述。验证用独立请求，业务请求的用量、失败计数和熔断状态由正常转发路径维护。 [插件清单](../plugins/model-verification/model-verification.toml)

OpenAI Chat Completions 和 Responses 共用 Bearer 凭据。已配置的协议收到接口或参数错误时，插件可以在同一个 API 根地址用同一个模型试一次另一种协议。备选成功返回正文时，报告附带经实测的协议建议。权限、限流和连接类错误直接显示。 [验证结果格式](edge-api.md#模型路由诊断)

### 模型用量

在 `plugins/model-usage/` 安装 `model-usage.toml`，声明 `version = 1` 和 `kind = "model-usage"`。桌面、边缘服务和独立网关都使用本机执行目录下的 `model-usage.sqlite3`。独立网关以模型配置所在目录为起点。执行节点各自保存在本机，跨节点用量可通过各自的诊断接口查阅。

插件旁路观察模型回复中已有的 Token 字段，请求和响应仍按原协议转发。每个模型的统计按供应商、上游模型、操作及写入时的 UTC 日期聚合。SQLite 只保存计数、日期和更新时间。后台通过有界队列批量写入，队列满时丢弃该条统计。强制退出可能丢失待写记录，断电也可能丢失最近的写入。

缓存 Token 也按供应商上报值统计。OpenAI Chat Completions、Responses、DeepSeek 兼容接口和 Gemini 可记录缓存读取，Anthropic Messages 可同时记录缓存读取与写入。桌面显示有上报数据的缓存命中率、输入复用比例和样本数。统计在同一笔后台写入中更新。 [计算口径](edge-api.md#模型用量)

转发原始响应时，旁路最多保留四份在途或待解析响应，每份最多 2 MiB 和 4096 块。超过上限时立即释放采样名额，响应照常交付。流式采样只随现有块记录时间戳，后台识别首段正文、用量和完成状态。SQLite 保存耗时总和与样本数，正文只用于识别首段。需要查看时打开「设置 → 模型 → 查看模型用量」，或访问独立网关的 `/usage` 和边缘服务的 `/v1/model-usage`。 [插件清单](../examples/model-usage/model-usage.toml) · [边缘接口](edge-api.md#模型用量)

桌面与 API 可按供应商、上游模型和自选日期筛选，也可按 UTC 日查看。自选范围按 UTC 计算，包含起止日期。筛选、归组和费率计算都在打开报表时执行。

桌面「用量峰值」和 API 的 `spikes=true` 在读取报表时比较日用量与此前基线。桌面可从峰值列表查看当天的供应商、模型和操作明细。 [接口与阈值](edge-api.md#模型用量)

可在同一清单加入一条或多条 `[[rates]]`，按报表里的 `provider`、上游 `model` 和 `operation` 精确匹配。费率按每百万 Token 填写，`currency` 使用三字母货币代码。以下数字用于演示配置。

```toml
[[rates]]
provider = "example"
model = "example-chat"
operation = "chat/completions"
currency = "USD"
input_per_million = 2.0
output_per_million = 5.0
cache_read_per_million = 0.5
```

可分别设 `cache_read_per_million` 和 `cache_write_per_million`，省略时用普通输入费率。输入 Token 已含缓存量时，插件先扣掉缓存量，再按对应费率计算。对 Anthropic Messages 等单独上报缓存量的供应商，加 `cache_input_separate = true`。无需计费的方向可填 `0`，例如嵌入模型的输出。

打开或刷新报表时，插件用当前费率估算所选日期范围内已记录的 Token。费率变更也会重算旧用量。可用原有上报次数和中断数判断数据覆盖。缺少匹配的费率或必要的 Token 计数时，该行省略估算。 [Blue 模型费率](https://github.com/IceWhaleTech/ZimaOS-Blue/blob/1fdd70ac13bee2ecf7451d7b9f4cc3dfb2ebc1db/server/internal/providerpool/pricing_matcher.go)

## 工作流插件

以下清单可直接保存为 `meeting-notes/plugin.toml`。安装后，选择「整理会议纪要」，提交一段会议记录。在任务产物中查看生成的纪要。

```toml
version = 1
title = "整理会议纪要"
description = "从会议记录提取决定、待办和待确认事项。"
instructions = "整理用户提供的记录。有可读附件时先用 read_attachment 读取。只从材料提取负责人和截止时间，缺失内容标为待确认。用 draft_artifact 保存纪要。"
```

| 字段 | 要求 |
| --- | --- |
| `version` | 必填，整数 `1`。 |
| `title` | 必填，1–48 个字符，显示在任务选择器中。 |
| `description` | 必填，1–160 个字符，说明工作流的用途。 |
| `commands` | 可选，最多 8 条不同的斜杠指令，例如 `["/review-draft", "/审阅草稿"]`。斜杠后须为 1–48 个字母、数字、连字符或下划线。适用于接收对话文本的工作流。 |
| `instructions` | 必填，非空，写明输入、处理要求和交付内容。 |
| `kind` | 可选，默认 `prompt`。`text-tool` 直接把本轮文本交给 WASM 工具。`quote-comparison` 使用两份文本报价校验、交互表格和 Goal Mode。`web-lookup` 提供网页检索。`deep-analysis` 提供原文引文校验。`multi-source-research` 核对网页和附件引文。`offline-wiki` 检索离线 Wiki 并核对原文。`local-search` 检索加入资料库的任务附件。`conversation-search` 检索当前任务的历史问答。`table-analysis` 计算本轮表格。`software` 检查并交付单文件源码或静态网页项目。 |
| `ask_user` | 可选，默认 `false`。启用后工作流可保存一个待回答的问题，收到补充信息再继续原运行。 |
| `plan_review` | 可选，默认 `false`。启用后先在聊天中确认执行计划，再开放工作流的执行工具。 |
| `artifact_review` | 可选，默认 `false`，支持 `prompt` 和 `conversation-search`。产物保存后等待用户确认交付。 |
| `require_artifact` | 可选，仅用于 `prompt` 工作流，默认 `false`。启用后，当前运行至少保存一份有效文本产物才能完成。Word、Excel 和 PowerPoint 工作流默认要求有效文件。 |
| `reply_only` | 可选，用于 `prompt` 和 `conversation-search` 工作流，默认 `false`。启用后，宿主省略并拒绝通用 `draft_artifact` 调用，按需提供附件和历史产物的读取工具。需关闭 `require_artifact` 和 `artifact_review`。 |
| `conversation_summary` | 可选，默认 `false`。为长对话保留早期问答的摘要。 |
| `conversation_search` | 可选，默认 `false`。支持读取历史的模型工作流可启用原文回查。`kind = "conversation-search"` 自带此能力。 |
| `compact_attachment_reads` | 可选，仅用于 `prompt` 工作流，默认 `false`。缩短模型在同一次长任务中重复收到的早期附件正文。 |
| `bounded_attachment_reads` | 可选，仅用于 `prompt` 工作流，默认 `false`。允许模型在首次读取时指定所需行号和回执字节数。「梳理资料」已启用。 |
| `recent_turns` | 可选，需要启用会话回查，取值 1–10。省略时带入最多 10 个近期问答。市场自带清单设为 `3`。 |
| `[history_budget.<模型路由别名>]` | 可选，需要启用会话回查。按已选路由限制自动带入的历史。 |
| `tool_description` | 可选，1–256 个字符，声明同目录的 WASM 文本工具。 |
| `[mcp_server]` | 可选，仅用于 `prompt` 工作流。选择 HTTP 或 stdio 服务，并声明允许调用的工具。 |
| `[mcp_tool]` | 可选，仅用于 `prompt` 工作流。直接调用一个在清单中声明参数的 MCP 工具。 |

输入开头的斜杠指令可以用空白、半角或全角冒号接任务描述。ASCII 大小写等价。宿主按已安装的清单选择工作流，保留用户输入和附件。重名时请手动选择，手动指定的工作流优先。 [工作流用法](guide.md#确认草稿交付)

普通工作流可以通过 `draft_artifact` 保存文本产物。有可读附件时，宿主提供 `read_attachment`。正文每次读取最多返回 24 KiB。引用时传 `line_numbers: true` 取得正文行号，再用 `mocon-attachment:附件序号/正文行号` 回查，两个编号都从 `1` 开始。PDF、Excel 和报价对比默认带行号。下一段使用返回的 `next_offset` 作为同一附件的 `offset`。`find` 可从该位置按原文字面查找，下一次续读时省略 `find`。报价工作流通过 `compare_quotes` 提交源数据，由宿主对齐料号并核对引用。

设置 `compact_attachment_reads = true` 后，模型仍会收到最近两批完整工具结果。更早的 `read_attachment` 正文超过 4 KiB 时，模型请求保留开头最多 512 字节及回读提示，调用编号和原参数继续随请求发送。需要后文时，模型可沿用原参数重读。有足够的轮次和工具预算可重读时才启用裁剪。宿主持久化完整回执，并用该选项校验续跑和跨设备接管所用的工作流版本。 [梳理资料](guide.md#评测文档阅读与引用)

启用 `bounded_attachment_reads` 后，`read_attachment` 接受从 1 开始的 `start_line` 和包含末行的 `end_line`。指定行号会保留原始正文编号，`citation` 给出本次返回的第一条非空编号行的回查地址。用 `max_bytes` 限制单次回执大小，取值 512–24576，包含行号和分页信息。可把 `max_bytes` 与 `find` 一起使用。续读时以 `next_offset` 作为 `offset`，保留已选 `end_line` 和 `max_bytes`，省略 `start_line` 和 `find`。读完所选范围时，`next_offset` 返回 `null`。 [Blue 文件读取](https://github.com/IceWhaleTech/ZimaOS-Blue/blob/1fdd70ac13bee2ecf7451d7b9f4cc3dfb2ebc1db/server/internal/tools/builtin.go#L84) · [工作流示例](../examples/research/plugin.toml)

`local-search` 工作流先通过 `search_library` 取得命中摘要和 `citation`。工具接收一段 `text`，如「在资料库里找：验收期限」或「匹配全部词：样件 验收」。已安装的工作流仍可传 `keyword` 或 `keywords`。将 `citation` 原样传给 `read_library` 的 `source`，从命中行起读取最多 24 KiB。续读时使用上一段的 `next_offset`。回答中的 `mocon-library:记录编号/附件序号/正文行号` 指向本轮检索命中的文件，附件序号和行号从 1 开始。移出资料库后，宿主拒绝后续读取，并检查本轮已使用来源的授权。

首次查询包含至少三个字符的词或短语时，资料检索逐批为已授权正文填充本地 SQLite 三字索引。宿主按正文核对候选的匹配和位置。索引未建完的附件、超过单批索引预算的正文和一两个字的查询均可通过原文扫描命中。移出资料库时同步移除索引项。

`local-search` 可选配 `[semantic]`，声明 `endpoint`、`model` 和余弦相似度门槛 `minimum_similarity`，默认 0.60。接口使用带端口及路径的回环 IP HTTP 地址，支持 OpenAI 兼容嵌入批请求。使用单个 `keyword` 提问时加 `semantic: true`。宿主优先返回字面命中，再按相似度补充其他附件。每次查询分批对已授权正文生成向量，向量按模型和附件缓存，移出资料库会删除对应索引。支持用词不同的正文命中，引用沿用原文行和页码。响应的 `semantic` 表示 `ready`、`indexing` 或 `unavailable`。服务不可用时可用已有的字面命中。 [工作流清单](../plugins/local-search/plugin.toml)

在工作流清单顶层设置 `conversation_search = true` 可提供 `search_conversation`，以 `keyword` 匹配当前任务早先已完成的问答。一次最多返回 6 条片段，每条有 `citation`、提问或回复类型及原文行号。结果沿用普通续问的资料与记忆隔离规则。用 Markdown 链接保留 `citation`，桌面可以跳到原来的问答，边缘 API 可以取回片段及原运行标识。启用回查的运行由持有历史的节点执行。 [使用指南](guide.md#回查本段对话)

`recent_turns` 控制直接发送的近期问答数。省略的问答保存在当前任务内，需要时可用 `search_conversation` 回查。原上下文预算内的旧产物仍保留编号和文件名，可用 `read_history_artifact` 读取。通过手机访问时由家庭节点执行检索。 [工作流清单](../plugins/conversation-search/plugin.toml)

可为较小的模型窗口添加按路由生效的历史预算。`reserve_tokens` 为本轮提问、工具、可选摘要和回答留空间，须大于 0。省略 `context_window` 时，宿主从 `models.toml` 中选中别名的所有目标取最小声明窗口。

```toml
[history_budget."local-small"]
reserve_tokens = 3072
```

任一目标缺少窗口声明，或预留量达到窗口长度时，自动带入的问答和产物目录均为空，模型可按需回查较早的问答。也可在预算表显式设置 `context_window` 覆盖模型配置，取人工确认的最小窗口，且须大于 `reserve_tokens`。

宿主把差值按每 token 一个 UTF-8 字节估算历史正文和文件名的空间，同时受 48 KiB 和 `recent_turns` 约束。未配置预算的路由沿用当前的上下文设置。预算约束自动带入的历史，完整请求和后续工具结果由对应模型处理。调整当前路由的预算或窗口声明后，请重新发起旧运行。

「任务复盘」组合会话回查和产物审批，按用户指定的问题整理当前任务的事实、证据和改进建议。宿主保存 Markdown 草稿后暂停，可退回修改或确认交付。对技能的修改建议写在草稿里，由用户通过技能版本入口应用。 [任务复盘清单](../plugins/task-retrospective/plugin.toml)

#### 较早会话摘要

在工作流 `plugin.toml` 顶层设置 `conversation_summary = true` 可装入早期会话摘要。可用于桌面和边缘运行的普通工作流，报价工作流按当次附件验收。宿主从同一任务和同一工作流选择近期上下文以外的已完成问答，跳过带附件、项目资料包、资料库来源或工作流记忆的轮次。

每次补充最多选择 12 个较早轮次，每条提问和回答最多取 4 KiB，摘录合计最多 32 KiB。工作流使用当前选中的模型路由，最多额外发送一次摘要请求，预算 20 秒。生成的摘要最多 4 KiB，记录在运行恢复点里。同一任务、同一工作流及模型配置可复用摘要。有新增的较早内容时，模型根据已有摘要和新增片段更新。原始问答继续保存在任务里。 [使用指南](guide.md#回查本段对话)

启用 `ask_user` 的工作流可单独调用 `ask_user` 工具，传入一个 `question`，最多 480 字符。省略 `options` 时由用户自由填写。需要单选时传入 2–5 项互不重复的单行文本，每项最多 120 字符。多选再传 `multi_select = true`。宿主保存问题、选项、模型调用编号和剩余预算，随后暂停运行。工具结果中的 `answer` 为文本或单选字符串，多选时为按选项顺序排列的字符串数组。 [任务澄清](guide.md#任务澄清)

`kind = "structured-form"` 的工作流须启用 `ask_user`。此时工具接收 `question` 和 1–8 个 `fields`。每个字段声明唯一 `id`、可见 `label` 和 `kind`，并可设 `required = true`。`id` 以 ASCII 字母开头，最多 32 个字母、数字或下划线。`kind` 支持 `text`、`integer`、`boolean`、`select`。文字为最多 512 字节的单行文本，整数为有符号 64 位整数，单选字段须提供 2–8 个不同的 `options`。工具回执的 `answer.fields` 按字段 `id` 保存用户填写的原生类型值，选填空值省略。 [结构化表单清单](../plugins/structured-form/plugin.toml)

启用 `plan_review` 后，模型先单独用 `submit_plan` 提交 `steps`，包括 1–6 项单行文本，每项最多 240 字符。启用了 `ask_user` 的工作流也可以先澄清。计划确认、要求调整和之后的执行共享同一次运行的预算。要求调整时，宿主把用户反馈交给模型，由模型重新提交计划。 [先确认再起草清单](../examples/draft-reviewed/plugin.toml)

启用 `artifact_review` 后，宿主要求先实际保存产物。模型准备结束时，宿主冻结待审阅清单并暂停运行。每个文件名在清单中对应最后保存的版本。用户要求修改时，原运行接收反馈并等待保存至少一份新草稿。其他未修改的文件继续纳入审阅。同一次运行的旧版本保留在历史里。确认交付时宿主直接完成运行，记录用户批准的版本。这一步确认的是交付产物，工具执行沿用工作流原有的授权。 [起草并确认交付清单](../plugins/draft-approval/plugin.toml)

### 方案决策工作流

清单使用 `kind = "decision-memo"` 和 `ask_user = true`。`verify_evidence` 通过 `decision` 接收 2–4 个候选和最多 5 项必选条件。条件引用用户的原始要求、澄清答复或本轮附件。模型可按原文行号或逐字引文引用，宿主直接从核对过的首条引文生成事实摘录。每个候选按同一条件顺序提交判断，已确认的符合和不符合项均需关联已核对的依据。

模型负责判断资料与方案之间的关系。宿主检查引文、条件覆盖和推荐范围，只有已提交总体依据且所列条件均满足的候选才能被推荐。结果保存为带原文引用的 `方案决策.md`，复用任务原有预览。 [清单](../plugins/decision-memo/plugin.toml) · [使用指南](guide.md#方案决策)

### Word 文档工作流

工作流清单设置 `kind = "word-report"`。`draft_artifact` 接收 `.docx` 文件名和 Markdown 正文。宿主保存正文，按需生成支持段落、列表标记、粗体和斜体的可编辑 `.docx`。文档开头的一级标题使用 Word 的标题样式，其余标题保留三级深度。Markdown 管道表生成带浅蓝表头和交替底色的 Word 表格，分隔行决定列对齐，`\|` 表示单元格里的竖线，缺少的单元格留空。超出表头的内容会使整张表按原文保留。桌面用 filens 展示版式，或显示正文。边缘端可通过产物文件接口读取原件。 [插件清单](../plugins/word-report/plugin.toml) · [边缘产物接口](edge-api.md#实时任务)

网页来源可用 `[说明](https://example.com)` 写入原生超链接，在系统文档编辑器里打开。用 `![图像说明](mocon-attachment:2)` 可嵌入本轮第 2 个附件，支持 PNG 和 JPEG。历史产物从同一轮保存的附件读取图片，重复引用共用一个媒体部件。远程图片标记在文档里保留说明文字。 [使用指南](guide.md#插件)

选中 Word 工作流且任务保留了 `.docx` 原件时，`fill_docx_template` 接收从 1 开始的 `attachment` 编号，可列出 `{{字段名}}` 及其出现次数。再传入 `name` 与 `fields` 可填写单行文字，生成同版式副本。支持正文、表格、页眉、页脚、脚注和尾注，同一段中的占位符可以跨不同格式的文字。历史记录从原附件和填写值还原产物，边缘端的纯文本预览显示填写字段。

### 替换 Word 文字

`kind = "word-replace"` 接收用户的替换指令和一份 `.docx` 原件。Rust 宿主在本机按字面匹配正文，生成并校验副本后，在同一任务里保存原件快照和修改记录。多处命中需要在指令中明确「所有」或「全部」。卸载后仍可读取历史产物。 [插件清单](../plugins/word-replace/plugin.toml) · [使用指南](guide.md#替换-word-文字)

一条原始指令可包含最多 20 项字面替换。各项按原件定位并检查命中次数和重叠位置，全部通过后一次写入副本，再读回 Word 正文部件核对。历史中的单项修改记录继续按原格式读取。 [批量替换说明](guide.md#替换-word-文字)

同一插件也接收 `填写 Word 模板：把「客户」填为「青墨」` 和一份 DOCX 原件。宿主直接解析原始指令，按名称精确填写 `{{字段名}}`，最多 64 个字段，每个值为至多 2 KiB 的单行文字。复用 Word 模板引擎，在内存中生成副本，重新解压核对所有修改过的部件后才交付。历史沿用模板编辑记录，可重建文件并以该副本继续填写。 [使用指南](guide.md#填写-word-模板)

### Excel 工作簿工作流

工作流清单设置 `kind = "workbook"`。`draft_artifact` 接收 `.xlsx` 文件名和 `sheets` 数组，每张工作表包含 `name`、`headers` 和 `rows`。每行按表头顺序提供字符串、数字、布尔值或 `null`。工作表冻结首行并提供筛选，文本即使以等号开头也保留为文本。编号和超过 Excel 15 位有效数字精度的值用字符串提交。这一工作流也可以调用 `analyze_table` 汇总或对账。宿主保存结构化数据，按需生成工作簿。 [插件清单](../plugins/workbook/plugin.toml) · [边缘产物接口](edge-api.md#实时任务)

### 修改 Excel 单元格

`kind = "excel-edit"` 接收一段自然语言和一份原生 `.xlsx` 附件。Rust 宿主按原工作表名称、部件关系和 A1 地址或矩形范围定位。每张目标工作表扫描一遍定位，一次组装副本后再扫描一遍回读，全部核对通过后提交。任务保存原件快照和修改记录，可恢复范围结果、批量结果及旧版单单元格结果。可处理有显式行号和单元格地址的普通工作表，并可向空白位置写入。显式的「填入公式」可写入同表汇总公式，或更新已有的普通公式。数组和共享公式范围、编辑保护、签名及带宏的工作簿由系统编辑器处理。 [插件清单](../plugins/excel-edit/plugin.toml) · [使用指南](guide.md#修改-excel-单元格)

### PowerPoint 演示工作流

在 `MOCON_HOME/models.toml` 的 `[routes]` 下添加 `presentation-draft = [{ provider = "advanced", model = "你的高级模型名", tools = true }]`，`advanced` 取已配置的供应商名。在文件顶层将 `default_route` 设为日常模型的别名。Mocon 识别到独立的新建演示任务后，由宿主读取本轮文本资料，高级模型直接组织内容并提交完整幻灯片。文件校验和导出在 Mocon 完成。运行记录中的模型路由步骤显示实际调用的供应商和模型。

高级路由只接收本轮指令和材料。配置云端供应商时，当前文本附件正文会发给该服务。此流程适用于独立的文字请求和总计不超过 24 KiB 的可读文本附件。模板编辑、依赖前文或项目资料的任务、大资料、交互审批及显式协作继续使用原工作流。省略 `presentation-draft` 也使用原工作流。已选定的高级路由不可用时，任务报告路由错误。排队或续跑期间更改成稿路由后，须重新发起任务。

工作流清单设置 `kind = "presentation"`。`draft_artifact` 接收 `.pptx` 文件名和按放映顺序排列的 `slides` 数组。每张包含 `title`，也可包含 `bullets`、`notes`、`table` 或 `chart`。数据表通过 `headers` 和与表头等宽的文本 `rows` 输入。图表包含 `kind`、`categories` 和 `series`，类型包括柱状图 `column`、折线图 `line`、饼图 `pie` 和圆环图 `doughnut`。每个系列用 `name` 和 `values` 提供与分类逐项对应的数值。饼图使用一个系列，圆环图每个系列形成一环。占比图的数值为非负数，每组至少有一个正值。同一张幻灯片可放一个表格或一张图表。

新建演示使用 `editorial` 编辑风，主题随产物保存，应用于封面、正文、表格和图表。历史产物按已保存的主题渲染。16:9 演示文稿内置可复用的封面、正文、数据和章节版式。首张无表格或图表且最多有一条要点时使用封面版式，后续仅含标题的页使用章节版式。标题、要点、表格、图表和备注都可以编辑。图表的数据工作簿随 `.pptx` 保存，可在 PowerPoint 的「编辑数据」入口调整。 [插件清单](../plugins/presentation/plugin.toml) · [边缘产物接口](edge-api.md#实时任务)

当任务保留了 `.pptx` 附件原件时，工作流提供 `fill_pptx_template`。传入从 1 开始的 `attachment` 编号，可读取页数、`{{字段名}}` 及其出现次数。传入 `name` 和 `fields` 可填充单行文字，字段可以在文本框、表格或演讲备注中跨多个格式运行。用 `delete` 指定要删除的原页码，至少保留一页。用 `order` 按新放映顺序列出每个保留的原页码一次。用 `duplicate` 列出要复制的保留原页码，副本紧跟来源页，重复编号可生成多个副本。

传入 `inspect_slide` 可检查指定原页的图表数量、系列和数据点数。用 `chart_data` 更新已有分类图表，每项用 `slide` 和 `chart` 指定保留的原页码和页内图表编号，`chart` 默认是 1。可提供同样数量的文字 `categories`，也可按原顺序提供 `series`，用 `name` 或 `values` 更新系列，空对象保留该系列。数值数量须与原系列一致。图表样式沿用模板，图表预览和内嵌工作簿同步更新。共用图表部件、扩展图表、外部工作簿和公式单元格需在系统编辑器中处理。图表更新可与填字段、删页、重排和复制一起提交，复制页沿用更新后的数据。

重排保留原节归属，同一节的幻灯片须在新顺序中相邻。删除幻灯片会清理该页独占的备注、媒体、图表和数据工作簿，保留其他部件仍在引用的资源。指向待删页的跳转或自定义放映须先解除。复制保留来源页的节归属，备注、图表和内嵌数据工作簿可独立编辑，版式和图片共用。含审阅批注的幻灯片须先处理批注才能复制。历史记录从原附件与修改参数还原产物，边缘端纯文本预览显示填写字段和操作页码，版式预览使用完整的 `.pptx`。 [文件预览](guide.md#filens-文件插件)

### 本机视频剪辑工作流

安装 `kind = "local-video"`，在 `[video]` 中配置 `ffmpeg`。可选的 `subtitle_ffmpeg` 供提取内嵌文字字幕和添加字幕轨使用，路径可相对于插件目录。省略时使用 `ffmpeg`。桌面选择工作流后用系统文件选择器打开本机视频，填写截帧时间或剪辑范围。截帧结果为 PNG，剪辑结果为 H.264 MP4，结果存入本地任务。命令行同样读取此清单。文件处理入口只在本机桌面与命令行可用。 [插件清单](../plugins/local-video/plugin.toml) · [使用指南](guide.md#剪辑本机视频)

可选的 `fallback_ffmpeg` 支持绝对路径、相对于插件目录的路径以及系统 PATH 中的程序名。首选进程明确报告缺少编码器、解码器、滤镜或容器组件后，截帧、剪辑、字幕提取、添加字幕轨和短剧才会用备用进程重试一次。重试使用独立临时产物，并通过相同的内容和时长校验后发布。两次均失败时提供各自的错误，路径、输入和验收问题按原操作反馈。 [FFmpeg 配置](guide.md#截取视频帧)

剪辑指令可追加一份本机 3D `.cube`。宿主先核对 RGB 样本，将规范化的 LUT 暂存到处理目录，再以固定文件名交给 `lut3d`。用于调色的 FFmpeg 需包含该滤镜，以及剪辑所需的编解码和容器组件。 [剪辑并应用 LUT](guide.md#剪辑并应用-lut)

`mocon --short-film` 复用该插件的 FFmpeg，以一段多行自然语言字符串接收片名、画幅及有序选区。工具核对导出画面总时长与时间线一致，再一起发布 MP4、OpenTimelineIO 音视频轨和带相对路径的工程素材。 [拼接短剧](guide.md#拼接短剧)

`mocon --video-subtitles` 和桌面「提取字幕」处理同一段自然语言。宿主先获取 FFmpeg 的轨道清单，再按明确序号或唯一语言匹配转出 UTF-8 SRT。目标明确、时间戳及字幕正文通过校验后才保存，文件最大 1 MiB。成功结果随任务记录保存，卸载插件后仍可导出。 [提取视频字幕](guide.md#提取视频字幕)

同一命令也接收 `从视频「文件路径」转录音轨生成字幕`。这一操作复用本机转录插件，用容器时间轴对齐解码的第一条音轨，再按采样时长核对 Whisper 输出，容许最多一个时间戳刻度的舍入。桌面「转录字幕」与命令行调用同一实现。 [本机转录配置](#本机音视频转录)

`mocon --video-subtitles` 和桌面「添加字幕轨」接收 `为视频「文件路径」添加字幕文件「字幕路径」`，使用同一个流复制工具封装 MKV。宿主核对每条音视频轨的压缩数据和相对时间戳，并回读新增字幕。容器引起共同时间偏移时，字幕与画面按同一个偏移核对。验收通过后，命令行在当前目录发布文件，桌面将至多 32 MiB 的 MKV 写入本地任务记录。 [添加字幕轨](guide.md#给视频添加字幕轨)

在 Windows x64 用 MinGW 构建字幕专用的 FFmpeg 8.0.1 时，可用以下组件配置。`mov` 覆盖 MP4 和 MOV，`matroska` 覆盖 MKV 和 WebM。保留 H.264、MPEG-4 和 HEVC 解码器，用于探测画面尺寸和重排帧时间戳。扩展编解码器或容器时，用实际素材回归。

```sh
./configure --enable-small --disable-debug --disable-doc --disable-everything \
  --disable-autodetect --disable-network --disable-x86asm --disable-avdevice \
  --disable-ffplay --disable-ffprobe --enable-protocol=file \
  --enable-demuxer=mov,matroska,srt --enable-muxer=srt,matroska,ffmetadata,framehash \
  --enable-decoder=ass,movtext,subrip,webvtt,h264,mpeg4,hevc --enable-encoder=srt \
  --enable-parser=aac,av1,h264,hevc,mpeg4video,vp8,vp9 --extra-ldflags=-static
make
strip ffmpeg.exe
```

该构建为 3.25 MiB。实测两段含重排帧的 HEVC 素材（MKV、MP4）均能添加 SRT 字幕并回读。视频和音频沿用源轨的压缩数据。实际二进制的 `-encoders` 只列出 SRT。`-decoders` 列出 ASS、MOV text、SubRip 和 WebVTT 字幕解码器，H.264、HEVC、MPEG-4 视频解码器，以及 MPEG-4 构建间接启用的 H.263。用实际二进制的组件清单核对直接和间接依赖。

对同一段含重排帧的 HEVC MP4，缺少 HEVC 解码器的旧字幕构建会在逐包核对时报 DTS 错误，验收失败时没有发布 MKV。改用上述字幕构建，或省略 `subtitle_ffmpeg` 以使用有 HEVC 支持的通用 `ffmpeg`，两种配置均通过封装和字幕回读。

#### 截帧、剪辑与短剧的精简构建

使用 FFmpeg 8.0.1、MinGW 和 NASM。准备同一工具链可链接的 `libx264`、`libdav1d` 和 zlib 静态库，让 `pkg-config` 能找到 x264 与 dav1d 的 `.pc` 文件，必要时通过 `--extra-cflags` 和 `--extra-ldflags` 指定头文件和库目录。本构建使用 libx264，因此配置 GPL 组件。AV1 使用 dav1d 软解。

```sh
./configure --enable-small --disable-debug --disable-doc --disable-everything \
  --disable-autodetect --disable-network --disable-ffplay --disable-ffprobe \
  --enable-gpl --enable-libx264 --enable-libdav1d --enable-zlib \
  --pkg-config-flags=--static --extra-ldflags=-static \
  --enable-protocol=file --enable-indev=lavfi \
  --enable-demuxer=mov,matroska,concat --enable-muxer=mp4,mov,framecrc,image2 \
  --enable-decoder=h264,hevc,libdav1d,vp8,vp9,mpeg4,prores,mjpeg,aac,ac3,eac3,opus,vorbis,mp3,flac,alac,pcm_u8,pcm_s16le,pcm_s16be,pcm_s24le,pcm_s24be,pcm_f32le,pcm_f32be \
  --enable-encoder=libx264,aac,png,pcm_s16le \
  --enable-parser=aac,ac3,av1,h264,hevc,mjpeg,mpeg4video,mpegaudio,opus,vorbis,vp8,vp9 \
  --enable-bsf=h264_mp4toannexb --enable-filter=scale,setsar,pad,fps,aresample,apad,anullsrc,lut3d,transpose,hflip,vflip
make
strip ffmpeg.exe
```

将该程序配置给 `ffmpeg`，将字幕构建配置给 `subtitle_ffmpeg`。`framecrc` 用于回读剪辑时长。短剧通过 `lavfi` 和 `anullsrc` 产生 `pcm_u8` 静音输入，还会写入和回读 PCM 音频的中间 MOV。使用 `-decoders`、`-encoders`、`-formats` 和 `-filters` 检查构建的实际组件。

Windows x64 的实测构建为 11.08 MiB。H.264/AAC、HEVC、AV1/AAC、AV1/Opus 和 VP9/Opus 样本均通过截帧与剪辑回读，另验证了 LUT 画面、三段音轨和含无声片段的短剧。FFV1 素材明确报缺少解码器，任务未发布文件。将 `ffmpeg` 指向支持 FFV1 的通用构建后，同一指令通过。对同一段 1.7 秒调色剪辑，两套构建各交替运行五次，精简版和旧通用版的 CLI 端到端耗时中位数分别为 483 和 624 毫秒。

### 本机视频合成工作流

安装 `kind = "video-composition"`，在 `[video]` 中配置 `ffmpeg`。可填写 PATH 里的程序名、相对插件目录的路径或绝对路径。FFmpeg 需要提供 H.264 的 `libx264` 编码器和 AAC 编码器。桌面或家庭节点就地渲染，模型通过 `compose_video` 提交时间线和本轮附件编号。

按附件顺序播放图片时，可以直接提交一句自然语言。宿主解析片名、画幅及每张图片的秒数后，复用时间线渲染器。按这条路径发布成片时还会读取 MP4 的视频包核对实际时长，因此配置的 FFmpeg 还需提供 `mov` 解封装器和 `framecrc` 封装器。 [自然语言指令](guide.md#把图片合成视频)

`layers` 按从背景到前景排列，每层通过 `attachment` 引用 PNG 或 JPEG。可指定 `start_ms`、`end_ms`，以及位置和尺寸用像素表示的 `from`、`to` 矩形。图片等比适配矩形，动画在图层生效期间插值。用 `opacity` 和 `opacity_to` 控制淡入淡出。`audio` 可引用一份本轮 WAV，支持单声道或双声道 PCM 16/24 位。音轨跟随视频时长裁切或补静音。

视频为 H.264/AAC MP4，最长 45 秒，画布上限为 1920 × 1080 的像素总量，横竖屏均可。结果存入任务历史，桌面可以交给系统播放器，边缘产物接口支持按字节读取。 [插件清单](../plugins/video-composition/plugin.toml) · [边缘产物接口](edge-api.md#实时任务)

### 图片生成工作流

选装「生成图片」工作流与支持 `image_generation = true` 的模型插件，也可在 `models.toml` 的独立目标上声明该能力。工作流的 `kind` 为 `image-generation`，`instructions` 附在用户描述后一起提交。独立网关提供 `POST /v1/images/generations`，沿用模型别名和网关鉴权。

任务执行器支持一次生成一张 PNG 或 JPEG，验证后将原始字节存入本机历史库。单张结果最多 16 MiB、800 万像素，各边最多 4096 像素。OpenAI 兼容供应商须在同一请求里返回 `data[0].b64_json`。 [工作流清单](../examples/image-generation/plugin.toml) · [OpenAI 模型清单](../examples/openai-image/model.toml)

百炼万相使用 `image_protocol = "dashscope-wan"`，按 `wan2.6-t2i` 的异步协议提交，接收任务 ID 后保存到恢复点。轮询间隔为 10 秒，生成成功后从供应商的结果服务读取图片。请求提交计入模型用量，状态查询与图片下载沿用任务进度。 [百炼模型清单](../examples/dashscope-wan/model.toml) · [百炼接口](https://www.alibabacloud.com/help/en/model-studio/text-to-image-v2-api-reference)

### 视频生成工作流

同时安装 `kind = "video-generation"` 和百炼万相视频模型。网关配置两个别名，分别声明 `video_generation = "text"` 和 `video_generation = "image"`。选中工作流后直接提交文字，或加入一张 PNG、JPEG 作为首帧。网关以异步方式提交文字和首帧，默认请求 5 秒、720P。百炼按模型及视频时长计费。 [工作流清单](../plugins/video-generation/plugin.toml) · [模型清单](../examples/dashscope-video/model.toml)

宿主保存上游任务 ID，之后可以继续查询同一请求。下载的 MP4 上限为 32 MiB，校验后把文件原字节和 SHA-256 保存到任务历史。百炼账号若使用业务空间专属域名，将模型清单的 `base_url` 改为该业务空间的 API 根地址。 [文生视频接口](https://help.aliyun.com/zh/model-studio/text-to-video-api-reference) · [图生视频接口](https://help.aliyun.com/zh/model-studio/image-to-video-api-reference)

### SKILL.md 文本技能

在桌面「设置 → 插件」选择「导入 Skill…」，或在执行设备上把文件放入 `plugins/<name>/SKILL.md`。边缘端重启后通过 `GET /v1/capabilities` 列出技能，提交任务时用其 `name` 指定 `workflow`。同一目录含 `plugin.toml` 时按该清单加载。

`mocon --inspect-skill <文件或 GitHub 链接>` 可独立运行，在本机以 JSON 返回技能标识、说明、版本 SHA-256、可读参考文件、预制操作名和 PDF 桥接识别结果。桌面导入和更新预览保留已检查的内容，确认后应用这一份。预制操作运行时需要本机授权。 [Blue 技能包检查](https://github.com/IceWhaleTech/ZimaOS-Blue/blob/1fdd70ac13bee2ecf7451d7b9f4cc3dfb2ebc1db/server/internal/skillmarket/surface.go)

用 `mocon --plugins install skill-audit` 或插件市场启用「技能能力审阅」。桌面导入和更新预览会列出每项预制操作声明的 MCP 只读绑定，并标出 `SKILL.md` 和已读取的 UTF-8 参考资料中顶层 Shell 围栏代码块的文件、行号和语言。终端的 `--inspect-skill` 在 `inspection` 字段返回相同证据。报告包含已检查的文本份数和代码块总数，最多列出前 64 处位置。 [清单](../plugins/skill-audit/skill-audit.toml) · [Blue 扩展安装元数据](https://github.com/IceWhaleTech/ZimaOS-Blue/blob/1fdd70ac13bee2ecf7451d7b9f4cc3dfb2ebc1db/docs/guides/extensions.mdx#security-and-install-metadata)

GitHub 入口接受公开仓库的 `blob` 或 `raw.githubusercontent.com` 文件链接，也接受含 `SKILL.md` 的 `tree` 目录链接。分支名含斜杠时可使用提交永久链接。目录导入先解析具体提交，再读取 `SKILL.md`、同目录的文本及 `references/` 或 `reference/` 下的 Markdown 和纯文本。Mocon Skill ZIP 可携带已支持的预制操作与桥接组件。终端预览返回下载来源，目录来源带提交编号。执行 `mocon --install-skill <GitHub 链接> --sha256 <预览摘要>` 或 `mocon --update-skill <GitHub 链接> --sha256 <预览摘要>` 时，会重新下载并核对预览中的 `sha256`。 [Blue GitHub 技能链接](https://github.com/IceWhaleTech/ZimaOS-Blue/blob/1fdd70ac13bee2ecf7451d7b9f4cc3dfb2ebc1db/server/internal/skillbundle/github.go)

桌面「浏览技能」读取公开仓库或子目录在指定提交上的 Git 文件树。列表只收录普通 `SKILL.md` 文件所在的目录，预览只读取所选技能的正文及参考资料。即使分支在浏览和选择之间更新，预览仍使用列出目录时的提交，同时保存用于下次检查更新的原链接。目录太大时可改用更具体的子目录链接。 [导入操作](guide.md#插件)

`SKILL.md` 须为 UTF-8 普通文件，总大小最多 64 KiB。文件以 `---` 分隔的 YAML 头部开场，头部最多 8 KiB。`name` 是插件名，须与手工安装的目录名一致。`description` 用于工作流列表，折叠空白后最多显示 160 字符。分隔线之后的 Markdown 在选用该工作流时作为任务指令，工具权限沿用普通工作流。 [会议纪要技能](../examples/meeting-notes/SKILL.md)

在 YAML 头部设置 `disable-model-invocation: true` 或 `model_invocable: false`，可将技能设为「仅手动选择」。桌面和配对手机仍可从工作流菜单选用，边缘 API 可通过 `workflow` 指定标识。推荐模型只接收其余候选的名称与说明。两项冲突时以「仅手动选择」为准。`--inspect-skill` 和 `/v1/capabilities` 用 `manual_only` 显示实际状态。 [Blue 技能清单](https://github.com/IceWhaleTech/ZimaOS-Blue/blob/1fdd70ac13bee2ecf7451d7b9f4cc3dfb2ebc1db/server/internal/skillmanifest/manifest.go#L531) · [FreeHand 技能目录](https://github.com/microsoft/FreeHand/blob/main/src/freehand/session.py)

导入时一并复制同目录 `references/` 及其子目录中的 UTF-8 `.md`、`.txt` 普通文件，最多 64 份、共 128 KiB。首次更新版本之前，如果技能正文与所选文件完全相同且尚无 `references/`，重新导入会补齐参考资料。任务只把资料目录发给模型，用 `read_project_context` 读取需要的段落，并沿用 `mocon-context:` 引用及预览。任务保存当次参考原文，续跑和跨节点接管均使用该副本。

更新时核对新版的 `name`、指令和同目录参考资料。新旧两份内容按 SHA-256 保存到插件的 `.mocon-skill-versions/`，再一次性更新 `.mocon-skill-versions.json` 中的当前版、上一版和最近 32 次成功切换。历史记录包含时间、方向、两版指纹，以及更新时的评测关联标记和复盘运行编号。切换前会核对两版的内容，手动改过的版本须先核对原文件。桌面在卡片的「版本」菜单操作，无界面节点可在服务停止时运行 `mocon --update-skill <SKILL.md>` 或 `mocon --rollback-skill <技能标识>`。 [使用指南](guide.md#插件)

每个由 GitHub 导入的内容版本可保存一份来源记录，绑定该版本的 SHA-256。目录导入同时记录下载所用的固定提交和原始目录链接，单文件导入记录实际下载地址和内容摘要。桌面显示当前版本的来源，确认更新前仍可审阅下载结果。内容摘要相同的版本沿用已有的来源记录。

#### GitHub 技能来源

在插件市场安装「GitHub 技能来源」，或加载声明 `version = 1` 和 `kind = "skill-sources"` 的同名清单。用户浏览公开 GitHub 仓库或目录后可保存该来源。清单保存在本机数据目录的 `github-skill-sources.json`，重复的仓库链接合并，分支和子目录各自保留。跨来源查询由用户发起，按路径和来源筛选已读取的目录。每份目录继续绑定自己的提交，技能预览沿用来源和内容校验。 [插件清单](../plugins/skill-sources/skill-sources.toml) · [桌面操作](guide.md#插件)

启用「评测报告对照」后，桌面可在确认更新时查看差异、用同一份 JSON 样本和附件评测两版，或导入已有报告。技能评测使用实际加载的包指纹，其他评测使用调用方声明的评测标识。两个指纹须分别匹配已审阅的旧版和候选版，运行 ID 必须各自独立。比较仍核对样本清单、附件和执行模式。确认时会重查已安装版本。成功的关联将对照结果保存在对应的版本对下，版本菜单按当前版与上一版打开它。 [评测技能版本](guide.md#评测技能版本)

从已确认的「任务复盘」提出技能改动时，宿主只修改选定技能的 `SKILL.md` 正文，并保留 YAML 头部、参考文件和 ZIP 中其余条目。确认前重新核对来源产物、选中文字范围、内容指纹和当前技能版本。出处指针与所依据的技能指纹保存在对应版本的本机元数据中，运行时只加载技能正文和原有包资源。 [任务复盘](guide.md#任务复盘)

技能评测样本版本保存在数据目录的 `eval-samples/skill/<sha256>/`。指纹绑定原始清单、快照清单和实际读取的附件内容及文件名。桌面与 `mocon-eval` 共用校验，批次归档会进一步冻结选定版本的副本。两种入口都保留原始清单指纹，用于与已有报告对照。 [技能评测样本版本](guide.md#评测技能版本)

### 本机文件工作流

「按扩展名整理文件」使用 `organize-files.toml`，通过 `--organize-files` 在当前设备执行。清单使用 `version = 1` 和 `kind = "organize-files"`。可在市场安装或用 `mocon --plugins install organize-files` 离线安装，也可用通用插件开关停用。 [整理文件与核对记录](guide.md#按扩展名整理文件)

`kind = "calendar-event"` 把本轮文本转换成日历 `.ics`，`kind = "lut"` 生成暖调或黑白 `.cube`，`kind = "cad-plate"` 根据毫米尺寸生成板件 `.dxf`，`kind = "pcb-board"` 生成可编辑的 KiCad 双层机械板框 `.kicad_pcb`。两种板件共用圆角、矩形开窗和四角安装孔的几何校验。可在桌面插件市场安装，也可把清单放到运行节点对应的插件目录并重启。宿主内的 Rust 生成器直接接收本轮文本，已安装的板件工作流可由明确指令触发。历史产物可在卸载插件后继续读取。 [日程清单](../plugins/calendar-event/plugin.toml) · [LUT 清单](../plugins/lut/plugin.toml) · [板件清单](../plugins/cad-plate/plugin.toml) · [KiCad 板框清单](../plugins/pcb-board/plugin.toml)

### 创建知识库网页

工作流 `kind = "library-site"` 直接接收包含网页标题的原话和本轮附件。宿主保存附件正文，在打开或下载时生成带检索、行号及原文定位的 HTML。网页将正文作为数据读入，搜索和翻页均可离线运行。 [插件清单](../plugins/library-site/plugin.toml) · [使用指南](guide.md#创建知识库网页)

命令行可仅接收一段带目录和标题的原话，复用资料库的目录扫描。支持最多 50 份 UTF-8 文本和合计 2 MiB 正文。网页保留相对路径，编码错误会指出对应的资料，全部正文有效后才发布 HTML。 [目录入口](guide.md#创建知识库网页)

### 邮件发送

本机 `mocon --mail` 接收发送、查看回执或查询投递状态的原话。邮件清单设 `version = 1` 和 `from`，可用 `bearer_token_env` 指定发信凭据环境变量，也可用 `status_token_env` 单独指定查询凭据。查询按记录的服务回执调用 `GET /emails/{id}`，核对返回编号后保存 `last_event` 和核对时间。测试可用 `loopback` 指向本机回环地址上的兼容服务。 [清单示例](../examples/mail-send/mail.toml) · [使用指南](guide.md#发送邮件)

### 系统日历插件

在 macOS 桌面插件市场安装「系统日历」，或把清单放在 `MOCON_HOME/plugins/system-calendar/system-calendar.toml` 后重新加载。桌面通过 EventKit 按需请求查询或登记的权限。查询按本机时区取日程，登记复用 `.ics` 日程解析器并写入系统默认日历。结果显示在桌面插件页面。 [插件清单](../plugins/system-calendar/system-calendar.toml) · [使用指南](guide.md#macos-系统日历)

### 系统联系人插件

在 macOS 桌面插件市场安装「系统联系人」，或在 `MOCON_HOME/plugins/system-contacts/` 放入清单后重新加载。通过 Contacts 框架按请求查询姓名、邮箱或电话号码，最多在界面展示 50 人。新建联系人通过系统默认账户保存，保存前核对已填写的电话和邮箱。插件的搜索、新建和复制入口均位于 macOS 本机插件页。 [插件清单](../plugins/system-contacts/system-contacts.toml) · [使用指南](guide.md#macos-系统联系人)

在家庭节点安装同一份清单后，重新启动边缘服务或重新开启桌面共享。边缘端通过 `contact_picker` 告知配对手机可以显示系统选择器。手机只把选中的电话号码或邮箱插入任务草稿，随后沿用正常的发送流程。 [手机选择联系方式](guide.md#手机选择联系方式)

### 语音唤醒插件

在 macOS 桌面插件市场安装「语音唤醒」，或把清单放入 `MOCON_HOME/plugins/voice-wake/voice-wake.toml` 后重新加载。`trigger` 填唤醒词，`locale` 填本机听写语言标签，默认是「你好墨控」和 `zh-CN`。用户从空草稿开启本次监听，声学输入在系统本机识别器处理，命中后的指令填进当前草稿。 [清单示例](../plugins/voice-wake/voice-wake.toml) · [使用指南](guide.md#语音唤醒)

### 自动朗读回复

Windows 和 macOS 用户可在插件市场安装「自动朗读回复」，或从终端运行 `mocon --plugins install reply-autoplay`。在本机工作区和由本机托管的工作区，从这台电脑发送的任务在当前前台会话完成并保存后，用系统语音朗读一次。切换会话或移到后台会停止自动播放。手动扬声器可用于已保存的回复。 [插件清单](../examples/reply-autoplay/reply-autoplay.toml)

清单的 `autoplay` 默认开启，`speed` 可选 `system`、`slow` 或 `fast`，`voice` 是可选的本机系统语音标识。桌面的「朗读设置」列出已安装的声音，提供试听。所选声音移除后自动采用系统声音。手动与自动朗读使用相同设置。 [使用指南](guide.md#朗读设置)

### WASM 文本工具

自研 WASM 工具的输入是一段 UTF-8 原文。终端使用 `mocon --run-text-plugin <插件标识> "自然语言文本"`，宿主把原文直接传给已安装模块，结果写到标准输出。接受操作指令的工具在内部理解文本并验证请求。工具在同一套内存、指令和输入输出限制下运行。

在 `plugin.toml` 顶层增加 `tool_description`，并将 `tool.wasm` 放在同一目录。设置 `kind = "text-tool"` 后，可从桌面工作流菜单选定插件并点「运行插件」，或向边缘任务提交插件标识与原文。宿主直接创建可预览和下载的 `plugin-result.txt`。此模式接收单条文本，支持在无模型配置时运行。工作流需要经模型调用时用 `plugin_transform`，参数为单个字符串字段 `text`。 [边缘任务入口](edge-api.md#本机文本插件)

模块需要导出以下接口。

| 导出 | 约定 |
| --- | --- |
| `memory` | 线性内存。模块的链接配置应移除宿主导入，线性内存上限为 1 MiB。 |
| `buffer() -> i32` | 返回缓冲区的字节偏移。宿主向该位置写入 UTF-8 输入。 |
| `run(input_len: i32) -> i32` | 接收输入字节数，在同一缓冲区写回 UTF-8 结果，并返回结果字节数。负值表示失败。 |

为输入和输出各预留最多 16 KiB 的缓冲空间，可以复用同一段内存。`tool.wasm` 文件上限为 256 KiB。每次调用使用独立实例和 2,000,000 单位的 Wasm fuel。模型工作流的宿主等待上限为 5 秒。工具应将结果完整写到缓冲区，再返回实际字节数。直接运行要求输出包含非空白文本，执行失败时用户可修改原请求后再次运行。

可在 Mocon 源码目录构建仓库中的 `examples/text-stats/tool.rs`，并将生成的 `tool.wasm` 与 `examples/text-stats/plugin.toml` 一起放入 `text-stats/`。

```sh
rustup target add wasm32-wasip1
rustc --edition 2024 --target wasm32-wasip1 --crate-type cdylib -C panic=abort -C opt-level=s -C strip=symbols -C link-arg=-z -C link-arg=stack-size=65536 examples/text-stats/tool.rs -o tool.wasm
```

安装示例后运行 `mocon --run-text-plugin text-stats "统计以下文本：项目 评审"`，插件解析指令并返回「字符数：5，词数：2，行数：1」。

### 计划任务

计划任务插件可在单个计划上设置 `group_runs`，让各次运行的结果共用一条会话。计划推进、会话关联和运行记录在同一 SQLite 事务内提交。桌面和家庭节点共用执行路径。 [Blue 向会话发送计划结果](https://github.com/IceWhaleTech/ZimaOS-Blue/blob/1fdd70ac13bee2ecf7451d7b9f4cc3dfb2ebc1db/server/internal/cron/cron.go#L603) · [计划设置](guide.md#计划任务)

`scheduler.toml` 使用 `version = 1` 和 `kind = "scheduler"`，安装后启用桌面计划任务页面。宿主保存触发规则、下次运行时间、提问、选用的模型和工作流，并可关联已保存提问的附件。触发规则支持单次、固定间隔，以及按所选时区每周或每月运行。宿主在同一笔 SQLite 事务中创建任务恢复点和推进到期状态。运行中断后可从已经创建的任务继续。 [示例清单](../examples/scheduler/scheduler.toml)

「下一项」使用调度器的到期顺序，从全部可用计划中显示时间最早的一条。桌面本机可定位对应条目，配对桌面和手机可从共享计划首页打开详情。 [边缘接口](edge-api.md#后台计划任务)

设置按星期或按月重复时，可以在本机桌面和配对手机的编辑器预览接下来三次触发。预览显示所选时区的日期、当地时间和 UTC 偏移。手机使用家庭节点的日历计算，无需先保存提醒。 [预览接口](edge-api.md#后台计划任务)

运行历史直接读取已保存的状态和失败原因。桌面和配对客户端可开启「只看失败」，宿主对选定计划先筛选再分页，通过只读连接查询。 [计划历史接口](edge-api.md#后台计划任务)

从计划的原运行重新开始时，宿主在保存新尝试及附件的同一事务关联原计划并开始计时。原计划的触发记录和调度时间保留。历史查询也能通过已保存的重试关系找到旧版尝试。 [计划历史接口](edge-api.md#后台计划任务)

桌面可以从「插件市场」的「任务」分类安装计划任务插件。配对设备在家庭节点启用插件后可查看该节点的计划和运行记录。 [后台计划接口](edge-api.md#后台计划任务)

与 `run-notifications` 插件一起启用时，可创建纯文本提醒。提醒复用计划的触发规则、暂停和删除。触发时原子保存完成记录和通知，使用通知游标补发。 [后台计划接口](edge-api.md#后台计划任务)

与启用了复核的 `knowledge-pages` 插件一起使用时，计划可绑定一个有网页引文的知识页及其当前修订号。定时和手动触发都复用已有网页引文复核，无需模型。运行开始与下一次触发一起落盘，报告与完成状态一起提交。页面改版后，旧版本计划到期会暂停，用户可在原计划里确认新版本。 [知识页](guide.md#知识页) · [后台计划接口](edge-api.md#后台计划任务)

### 工作流 Webhook

把 `webhook.toml` 放在家庭节点的插件目录中，使用 `version = 1`、`kind = "workflow-webhook"`。一份清单可配置 1–32 个 `[[triggers]]`，每项填写 `name`、`token_env`、`prompt`，也可指定 `workflow`（已安装工作流 ID）和 `model`（模型路由别名）。省略工作流时运行通用任务。服务在启动和重载时读取凭据。每个入口须使用至少 32 字节的独立密钥，和 Edge 管理密钥或其他入口共用的密钥无法启用该入口。

外部调用只提交事件。JSON 对象保存为 `event.json` 附件，任务描述和工作流由本机清单决定。更改绑定或切换为进程环境中已配置的密钥后，可以重载插件。修改 Edge 进程的环境变量后需重启服务。任务可在配对设备的会话历史中查看。 [示例清单](../examples/workflow-webhook/webhook.toml) · [调用接口](edge-api.md#工作流-webhook)

入口可设置 `match = { "/type" = "invoice.paid", "/data/approved" = true }`。每个键是一个以 `/` 开头的 JSON Pointer，可定位嵌套字段和数组元素。路径中的 `~1` 表示 `/`，`~0` 表示 `~`。值可为字符串、数字或布尔值，所有条件都需要按 JSON 类型和值精确匹配。字段缺失或正文为空时，带条件的入口会忽略该事件。通过筛选的事件沿用同一工作流和附件路径。修改条件后重载插件即可应用。

部署前可从「插件 → 已安装 → 工作流 Webhook → 运行记录」展开「测试筛选条件」。选择入口，粘贴 JSON 样本并点「检查事件」，可核对匹配结果和未匹配字段。也可留空测试无消息体的投递。检查为只读，按打开窗口时读取的清单判断。独立节点可使用本机管理接口检查节点当前装载的条件。 [检查接口](edge-api.md#工作流-webhook)

在入口设置 `queue = true` 并启用「任务排队」插件后，模型任务可在执行槽忙时受理。它与手动任务共用 `max_pending` 和先进先出顺序。家庭节点一起保存运行、事件附件和幂等记录，重启后继续使用原运行 ID。默认按即时提交处理。 [任务排队](#任务排队)

每个入口的 `enabled` 默认是 `true`。设为 `false` 可以暂停该入口，其凭据环境变量和绑定的工作流可以暂时不可用。启用时重新校验凭据和工作流。入口名称仍用于查询运行历史和查找此前已受理的事件。

管理员可在本机按触发器查询已受理的运行。接收时间与幂等键在同一次提交写入。列表按首次接收分页，从会话已保存的重试关系取得最近重试及其状态。「只看失败」按最近一次尝试的保存状态在分页前筛选。桌面可以分别打开原运行和最近重试。 [运行历史接口](edge-api.md#工作流-webhook)

最近一次尝试失败时，桌面「运行记录」可点「重新运行」。新尝试使用已保存的提问、模型和附件。如果另一处已发起重试，刷新历史后按最新状态操作。 [运行历史接口](edge-api.md#工作流-webhook)

桌面托管家庭节点时，在「测试筛选条件」中检查样本。匹配后可点「运行样本」。家庭节点按已启用入口的工作流、模型和排队设置实际执行，将提交的 JSON 保存为 `event.json`，并在历史标记「样本」。

### 工作流收件箱

在家庭节点的数据目录下安装 `plugins/workflow-inbox/workflow-inbox.toml`。设置 `version = 1`、`kind = "workflow-inbox"`、收件目录的绝对路径 `directory`、允许的扩展名 `extensions`，以及任务描述 `prompt`。可填写已安装的 `workflow` 和 `model` 路由别名。多个收件箱可以各自使用一份同名清单，例如 `plugins/quote-inbox/workflow-inbox.toml` 和 `plugins/meeting-inbox/workflow-inbox.toml`。每个目录绑定自己的任务描述、工作流和模型。同一实际目录只能绑定一份清单。安装或修改后在家庭节点运行 `mocon --plugins reload`。 [示例清单](../examples/workflow-inbox/workflow-inbox.toml)

收件箱每两秒检查一级目录，启动时也会扫描已有文件。文件在相邻两次扫描间稳定后才读取快照。大型来件可以先用临时扩展名写完，再改成清单里的扩展名。附件使用 Edge 的常规导入能力，PDF 等文档由 filens 读取。运行进入共享会话历史。默认等执行槽空闲后再导入。同一收件目录中，同名同内容只提交一次，去重跨重启保留。源文件留在目录中，子目录、隐藏文件和链接会跳过。 [边缘能力](edge-api.md#工作流收件箱)

清单可设置 `queue = true`。启用「任务排队」插件后，等待执行的模型任务与手动任务及开启排队的 Webhook 共用同一队列。受理时将附件快照、运行标识及去重记录一起保存。看到「排队中」后可以归档原文件，重启后仍能从快照执行。队列满时，来件留待后续扫描。 [任务排队](#任务排队)

桌面托管家庭节点时，从「插件 → 已安装 → 工作流收件箱」点击「查看导入状态」。扫描状态显示当前来件的等待数、已提交数、失败文件和原因，随文件变更和目录扫描更新。导入历史按目录分页显示已受理的来件，点击文件名或最近重试可打开对应任务轮次。已记录的历史在源文件移走、插件重载或节点重启后仍可查看。旧记录在同名同内容的文件再次被扫描时补建索引。独立家庭节点的管理员可通过本机 API 查看扫描状态和导入历史。 [收件箱接口](edge-api.md#工作流收件箱)

最近一次尝试失败时，可从导入历史重新运行。即使收件目录里的原件已移走，新尝试也会用已保存的附件副本。 [收件箱接口](edge-api.md#工作流收件箱)

### 任务排队

将 `run-queue.toml` 安装到 `plugins/run-queue/` 并重启家庭节点。清单声明 `version = 1`、`kind = "run-queue"` 和 `max_pending`（1–64，示例为 16）。手动模型任务和开启排队的 Webhook、收件箱模型任务在执行槽忙时按提交顺序保存，继续使用同一个运行标识和原附件。内置文件操作和创建知识库沿用即时提交。 [示例清单](../examples/run-queue/run-queue.toml)

桌面可在「已安装」直接保存 `max_pending`。宿主核对原清单后原子替换文件，并保留注释。桌面托管共享时，运行中的家庭节点在同一次操作中采用新上限。该设置作用于新入队请求，SQLite 现有记录继续按原顺序执行。独立节点可修改清单后重载。

宿主在执行前重新读取同一任务中更早的已完成问答，并核对路由、工作流和配对权限。执行预算从启动时开始。尚未启动的任务跨重启保留，卸载插件会暂停处理已排队的任务，用户仍可取消。 [边缘接口](edge-api.md#任务排队)

### 任务通知

启用插件需在目录中放入 `notifications.toml`，声明 `version = 1` 和 `kind = "run-notifications"`。默认记录等待补充和完成通知。设置 `notify_failed = true` 后，每次运行首次进入失败状态也会记录一条通知。同一运行续跑成功后会另存一条完成通知。桌面和边缘执行器在保存运行状态的同一笔 SQLite 事务内记录通知。桌面支持点击系统横幅定位到已保存的运行。边缘 API 可增量读取或实时订阅，重连时用最后处理的通知游标补齐记录。 [示例清单](../examples/run-notifications/notifications.toml) · [边缘 API](edge-api.md#任务通知)

配对桌面在打开通知收件箱后读取家庭节点上的记录。只自动刷新最新一页。历史通知按需翻页。 [共享工作区通知](edge-api.md#任务通知)

待处理筛选沿用同一份通知和运行检查点，每次读取时核对等待状态及问题编号。筛选在分页前执行，覆盖当前计划审批、草稿确认和澄清。 [边缘接口](edge-api.md#任务通知)

配对桌面的原生横幅由桌面本机的「任务通知」插件开启，家庭节点的同名插件提供事件。macOS 的 `.app` 需要系统通知授权。 [共享通知与重连](edge-api.md#任务通知)

家庭节点可在同一份 `notifications.toml` 中增加 `[apns]`，设置 `certificate_env = "MOCON_APNS_PEM"` 和 `sandbox = true`，并让指定环境变量指向一个包含 APNs 提供方证书和私钥的 PEM 文件绝对路径。证书须能为 `ai.agentex.mocon.iphone` 发送通知。正式环境用 `sandbox = false`。已签名的 iPhone App 在通知收件箱显式授权后登记设备令牌。家庭节点向 Apple 发送通用提醒，用户点开后从共享工作区读取收件箱。任务通知先写入 SQLite，系统横幅在后台限量投递，投递失败时仍可打开收件箱查看。 [清单示例](../examples/run-notifications/notifications.toml) · [iPhone 构建说明](../ios/README.md#系统任务通知)

Android 系统通知可在同一清单增加 `[fcm]`，设置 `service_account_env = "MOCON_FCM_SERVICE_ACCOUNT"`，并让环境变量指向 Firebase 服务账号 JSON 的绝对路径。服务账号须获准向 Android App 所属 Firebase 项目发送 FCM 消息。家庭节点通过 FCM HTTP v1 投递收件箱提醒，手机在配对后自行开启。两种推送共用已落库的任务通知和设备撤权流程。 [清单示例](../examples/run-notifications/notifications.toml) · [Android 构建说明](../android/README.md#android-系统通知) · [Firebase 服务端授权](https://firebase.google.com/docs/cloud-messaging/auth-server)

### 桌面后台运行

在桌面插件市场安装「后台运行」，或在 `plugins/desktop-background/` 放入清单并重新加载。安装后，关闭窗口会最小化，已启动的任务、计划和桌面共享连接继续运行。从系统任务栏或 Dock 还原窗口，也可通过任务通知返回对应运行。侧栏「更多 → 退出应用」会保存检查点并关闭桌面共享连接。 [清单示例](../examples/desktop-background/desktop-background.toml) · [Blue 关窗与退出](https://github.com/IceWhaleTech/ZimaOS-Blue/blob/1fdd70ac13bee2ecf7451d7b9f4cc3dfb2ebc1db/tauri-app/src-tauri/src/lib.rs#L2528)

### 草稿恢复

草稿恢复使用 `desktop-drafts.toml`，声明 `version = 1` 和 `kind = "desktop-drafts"`。持有本机执行锁的桌面进程使用与当前历史库对应的独立 SQLite 文件，默认是 `history.drafts.sqlite3`。按任务保存未发送的文字、附件正文和预览副本，另存一份新任务草稿。切换任务时按需恢复，协作模型和手机采集授权需要重新选择。历史备份只打包已提交的任务。插件禁用后停止保存，现有草稿库留在本机数据目录。 [Blue 草稿附件](https://github.com/IceWhaleTech/ZimaOS-Blue/blob/1fdd70ac13bee2ecf7451d7b9f4cc3dfb2ebc1db/web/src/utils/chatDraftAttachmentStorage.ts) · [使用指南](guide.md#草稿恢复)

### 会话导航

会话导航使用 `conversation-navigation.toml`，声明 `version = 1` 和 `kind = "conversation-navigation"`。桌面按当前任务的已加载记录筛选提问，通过原运行标识跳转。长列表只构建可见的导航行。 [Blue 会话快捷导航](https://github.com/IceWhaleTech/ZimaOS-Blue/blob/1fdd70ac13bee2ecf7451d7b9f4cc3dfb2ebc1db/web/src/views/ChatView.vue#L1037) · [使用指南](guide.md#会话导航)

桌面的「编辑为新任务」在后台从所选提问之前复制已完成的记录，在同一个 SQLite 事务中保存附件和产物并更新会话引用。所选提问和附件会进入新任务的草稿，由用户编辑后发送。 [Blue 编辑重提](https://github.com/IceWhaleTech/ZimaOS-Blue/blob/1fdd70ac13bee2ecf7451d7b9f4cc3dfb2ebc1db/web/src/stores/chat.ts#L4232) · [使用指南](guide.md#会话导航)

独立家庭节点启用同一清单后，配对设备可创建共享分支。家庭节点负责复制历史、绑定原附件并记录请求标识。配对设备编辑并提交草稿时可以引用原附件。 [分支接口](edge-api.md#编辑为新任务)

最近一轮普通答疑可以按原模型、提问和附件生成候选答复。候选保存在同一任务的独立运行中，使用原提问之前的上下文。用户采用候选后，后续模型上下文、会话摘要和会话回查只使用所选版本。各版本的运行和原文链接可单独打开。 [答复版本接口](edge-api.md#重新回答)

### 产物库

产物库使用 `artifact-library.toml`，声明 `version = 1` 和 `kind = "artifact-library"`。桌面和家庭节点复用同一套历史库分页查询，按运行编号从近到远查看文件名和来源任务。配对设备沿用已有的运行标识打开原记录。 [Blue 工作区生成文件](https://github.com/IceWhaleTech/ZimaOS-Blue/blob/1fdd70ac13bee2ecf7451d7b9f4cc3dfb2ebc1db/web/src/components/AppSidebar.vue#L662) · [使用指南](guide.md#产物库) · [边缘接口](edge-api.md#产物库)

### 运行诊断

运行诊断使用 `run-diagnostics.toml`，声明 `version = 1` 和 `kind = "run-diagnostics"`。插件从已有运行记录按需读取路由状态、工具结果和可用的检查点计数，支持查看更早的步骤、跨页找失败项。桌面与家庭节点共用分页和失败判定。 [边缘接口](edge-api.md#运行诊断) · [Blue 运行时间线](https://github.com/IceWhaleTech/ZimaOS-Blue/blob/1fdd70ac13bee2ecf7451d7b9f4cc3dfb2ebc1db/web/src/components/harness/HarnessRunDetailDrawer.vue)

桌面在「插件 → 已安装」的工作流卡片点击「查看运行历史」。已停用的工作流也可查询。列表合并带同一工作流标识的手动和自动运行，可筛选失败、查看更早的记录，再点击任务名定位到原运行。家庭节点共用这条只读查询，Android 和 iOS 从任务历史的工作区工具菜单进入，运行详情也提供当前工作流的历史入口。 [工作流运行历史接口](edge-api.md#工作流运行历史)

同一插件提供家庭节点状态快照。配对桌面从「共享工作区 → 家庭节点状态」查看，手机从工作区工具菜单打开。进入页面或手动刷新时读取运行时间、执行槽、队列和默认对话配置，并显示节点系统提供的数据盘可用空间和节点进程内存。 [边缘接口](edge-api.md#家庭节点状态)

可选 `node_history = true` 启用进程资源历史，市场清单已开启。家庭节点每 30 秒在后台采样进程 CPU 和常驻内存，在内存中保存最近 10 分钟内的最多 20 条记录。停用历史或重启节点会清空记录。旧清单可添加该字段后重载。 [插件清单](../plugins/run-diagnostics/run-diagnostics.toml) · [边缘接口](edge-api.md#家庭节点状态)

### 外部内容安全标记

`prompt-guard.toml` 声明 `version = 1` 和 `kind = "prompt-guard"`。启用后，模型读取附件、历史产物、项目资料、公开网页、Wiki 或资料库原文时，宿主会检查有限的提示注入信号。命中时只在发给模型的工具回执前加一段安全标记，保存的原文和用户预览保持不变。

插件不调用模型、不阻止读取，也不改变工具权限。它用于把 Blue 的提示注入防护收敛成 Mocon 的旁路插件，规则命中后仍由工作流的权限和宿主校验决定是否允许下一步操作。默认关闭，适合在需要处理公开网页或第三方文档时启用。

### 知识页全库巡检

`knowledge-review-all.toml` 声明 `version = 1` 和 `kind = "knowledge-review-all"`。它依赖知识页插件的 `review = true` 和计划任务插件，启用后在本机或家庭节点自动维护一个每日计划，从最久未复核的知识页开始检查网页引文。每次只占用现有的计划执行槽，保存结果时沿用知识页版本校验。

巡检不调用模型，只读取公开网页并复用现有网页引文复核。知识页被修订、移除或没有网页来源时会跳过，异常继续出现在知识页的「只看复核异常」列表。停用插件会移除它创建的全库计划，不影响用户手动创建的单页复核计划。

### 运行后改进候选

`reflection-review.toml` 声明 `version = 1` 和 `kind = "reflection-review"`。启用后，`GET /v1/reflection/candidates` 按需列出未归档的失败运行、工作流标识和检查点中的技能版本，并统计同一工作流的其他完成运行。结果只读，客户端通过原运行接口打开提问、回复、附件和诊断。

该插件不在每次任务完成后调用模型，也不自动修改 Skill。用户仍通过「任务复盘」工作流生成和确认改进草稿，插件只把 Blue selfreflect 的失败入口收敛为低开销的本地候选查询。

### 运行时指标

`runtime-metrics.toml` 声明 `version = 1` 和 `kind = "runtime-metrics"`。启用后，桌面和配对设备可按需读取最近 2,048 条运行的状态计数、平均耗时、P95 耗时、执行槽、队列长度和模型代理的供应商状态。

指标不启动后台采样，也不写入额外数据库。停用插件后接口返回 `404`，运行历史和模型用量插件继续独立工作。

### Companion 监控

`companion-monitor.toml` 声明 `version = 1` 和 `kind = "companion-monitor"`。启用后，桌面和配对设备可按需读取运行会话列表、单次运行的活动摘要以及由失败和等待补充状态派生的告警。

会话数据复用 Edge 的运行历史。活动接口保留步骤类型、耗时和状态，并通过原运行接口打开完整工具回执。告警是只读派生结果，不建立第二份会话库、不发送外部通知，也不增加运行主循环的持久化写入。

`POST /v1/companion/alerts/{id}/ack` 可确认失败或等待告警。确认集合保存在独立的 `companion-alerts.json` 旁路文件，不写入运行历史。

### 上下文缓存

`context-cache.toml` 声明 `version = 1` 和 `kind = "context-cache"`。启用后提供独立的短期缓存，最多保存 128 个条目和 512 KiB 内容，每条 TTL 为 1–3600 秒，单条正文最多 64 KiB。默认缓存只存在当前边缘进程内，重启或插件重载后清空，不写入运行历史，也不进入模型主循环。

设置 `persistent = true` 后，插件额外使用数据目录下的 `context-cache.json` 作为磁盘二级层。启动时恢复仍未过期的条目，写入和删除通过原子替换更新状态文件。状态文件损坏、超出边界或无法写入时只丢弃磁盘层，内存缓存继续工作。

管理员和已配对设备可用 `GET /v1/context-cache` 查看命中、未命中、条目数和占用，使用 `PUT /v1/context-cache/{key}` 写入，`GET /v1/context-cache/{key}` 读取，`DELETE /v1/context-cache/{key}` 删除。接口只在插件启用时出现，超出容量时淘汰一个已有条目。

### 设备授权历史

用插件市场或 `mocon --plugins install edge-audit` 安装。无界面家庭节点可运行 `mocon --plugins reload` 启用。桌面开启共享时加载清单，查询入口在「连接设备 → 设备授权历史」。

桌面可按操作类型和本机日期筛选。开始和结束当天都计入，留空的日期边界不限制结果。填写日期后点「应用筛选」，继续翻页时沿用该范围。点「清除筛选」可回到全部记录。

插件记录启用期间成功的设备配对、撤销，以及家庭节点通过管理接口成功重载配置的事件。记录字段为事件序号、时间、操作、设备 ID 和设备名称。本机历史库保留最新 1,000 条，随历史库备份和恢复。操作成功后写入记录。日志写入出错时，已生效的授权操作继续有效，家庭节点在进程日志报告错误。停用后保留已有记录。 [管理员查询接口](edge-api.md#设备授权历史)

### 自动历史备份

`history-backup.toml` 声明 `version = 1` 和 `kind = "history-backup"`。`interval_hours` 和 `keep` 为正整数，默认每 24 小时创建一份，保留三份。`directory` 可填写备份磁盘上的绝对路径。宿主在该位置给每个数据目录分配独立子目录。省略时保存到数据目录的 `backups/history/`。

桌面主实例和边缘服务共用 SQLite 快照与完整性校验。首次启用或到期时会检查历史与计划。候选快照通过校验后，如果内容和最新副本一致，就保留现有备份。发布了新副本才轮换该目录内的自动备份。正常退出时会等待本次备份写完。桌面在「设置 → 本地数据」恢复，无界面节点使用 `mocon --restore-history <备份.sqlite3>`。 [示例清单](../examples/history-backup/history-backup.toml) · [备份和恢复](guide.md#备份和恢复)

桌面和无界面节点都可以单独校验已保存的副本，沿用创建和恢复时的 SQLite 完整性、外键和任务记录检查。命令为 `mocon --verify-history-backup <备份.sqlite3>`。 [Blue 备份验收](https://github.com/IceWhaleTech/ZimaOS-Blue/blob/1fdd70ac13bee2ecf7451d7b9f4cc3dfb2ebc1db/server/internal/backup/backup.go#L583) · [操作说明](guide.md#备份和恢复)

宿主的整库恢复预览用只读快照校验备份，统计将恢复的任务与运行，以及受影响的计划、队列和设备配对。桌面与启动错误页确认后使用预览时读取的快照。无界面节点可用 `mocon --preview-history-restore <备份.sqlite3>` 读取同一摘要。 [Blue 恢复预检](https://github.com/IceWhaleTech/ZimaOS-Blue/blob/1fdd70ac13bee2ecf7451d7b9f4cc3dfb2ebc1db/server/internal/backup/restore.go#L232) · [备份和恢复](guide.md#备份和恢复)

整库切换发布 `history.active` 前，先将上一份历史库的文件名记录在新库的 `.previous` 文件中。「恢复前的历史」及两个终端命令的 `--previous` 选中该文件，并按整库恢复的规则复制和清理旧配对。较早的恢复记录可从仍保留的 `history.sqlite3` 打开原始历史。 [Blue 恢复前检查点](https://github.com/IceWhaleTech/ZimaOS-Blue/blob/1fdd70ac13bee2ecf7451d7b9f4cc3dfb2ebc1db/server/internal/backup/restore.go#L108) · [备份和恢复](guide.md#备份和恢复)

单任务恢复在同一个事务中复制运行、附件和产物，校验可用的附件及产物摘要，并按新记录编号修正任务内引用。桌面在「设置 → 本地数据」选择「恢复单个任务…」，确认时使用弹窗读取的同一个 SQLite 快照。无界面节点用 `mocon --list-backup-tasks <备份.sqlite3>` 列出任务，再用 `mocon --restore-history <备份.sqlite3> --task <任务编号>` 恢复。 [Blue 按项恢复](https://github.com/IceWhaleTech/ZimaOS-Blue/blob/1fdd70ac13bee2ecf7451d7b9f4cc3dfb2ebc1db/server/internal/backup/restore.go#L309) · [操作说明](guide.md#备份和恢复)

本机 worker 使用统一的 `mocon-valen-v1` 协议。进程先输出 `mocon-valen-v1\n`，随后读取 32 位小端长度和 UTF-8 提示词，返回 1024 个 little-endian `f32` 隐状态。`ncnn` 后端只负责接入符合该协议的 worker，宿主不链接 ncnn 或 MNN 的 C++ ABI。
### 工作流推荐

每次加载可启用一个 `intent.toml`。桌面用户可点击「推荐工作流」，手机客户端可主动向边缘 API 请求推荐。宿主在已安装的工作流中先匹配固定指令。模型请求最多包含 22 个工作流，另含通用任务及需澄清。已安装工作流超过这个数量时，宿主按提问和附件条件选取相关候选。 [示例清单](../examples/valen-intent) · [边缘 API](edge-api.md#工作流推荐)

明确指向内置市场中某个未安装工作流的斜杠指令或任务类型，可以直接返回安装建议。使用完整工作流名称时，也可在已安装工作流未命中后获得建议。候选从随应用分发的清单中查找，排除已有插件目录和有多个匹配的情况。桌面可点击安装，Android 的家庭节点推荐可查看插件说明及安装位置。 [使用指南](guide.md#工作流推荐)

| 字段 | 要求 |
| --- | --- |
| `version` | 必填，整数 `1`。 |
| `backend` | 可选，默认 `valen`，调用官方 `valen.agents.tool-route.tool`。`valen-decisions` 调用官方 `/v1/decisions`，支持 Valen-Decision 的图像输入。`llama-cpp` 从 HTTP 服务获取模型隐状态，`libllama` 和 `ncnn` 从本地 worker 获取。三种本机路径均使用插件目录中的 `tool-route.json` 打分。 |
| `endpoint` | HTTP 后端地址。`valen` 使用 `/v1/decide`，`valen-decisions` 使用 `/v1/decisions`，`llama-cpp` 使用原生 `/embeddings`。远程服务使用 HTTPS，本机服务可使用回环或局域 IP 上的 HTTP。 |
| `bearer_token_env` | HTTP 后端可选，启动 Mocon 的环境变量名，用于 `Authorization: Bearer`。 |
| `decision_model` | `valen-decisions` 可选。默认为 `valen`，远程官方服务可填 `valen-0.8b`。 |
| `program` | `libllama` 可选，默认 `mocon-valen-worker`。`ncnn` 默认 `mocon-valen-ncnn-worker`。Windows 默认加 `.exe`，程序使用当前用户权限启动。 |
| `model` | `libllama` 或 `ncnn` 必填。`libllama` 使用模型文件，`ncnn` 可使用模型目录，路径可相对于插件目录或使用绝对路径。 |
| `threads` | `libllama` 或 `ncnn` 可选，大于 0 的整数，默认取可用并行度和 8 的较小值。 |
| `program_args` | `libllama` 或 `ncnn` 可选，最多 16 个参数。`{model}` 和 `{threads}` 会替换为模型路径和线程数。省略时传入这两个默认参数。 |
| `minimum_confidence` | 可选，0–1 之间的推荐门槛。官方后端默认 `0.75`，llama.cpp 后端默认 `0.90`。用目标环境的真实请求校准。 |

请求含当前提问、上轮提问的前 500 字、附件数量与可读类型，以及候选工作流的标题与说明。文件名、附件正文和模型原回复保留在宿主。HTTP 连接最多等待 2 秒，整次请求限 8 秒。本机进程启动限 20 秒，单次通信限 8 秒。复用的本机进程断开时，新进程可重试一次。低置信度、弃权、推理异常或候选前置条件缺失时，用户可继续手动选择。 [使用指南](guide.md#工作流推荐)

### PDF 表单工作流

`pdf-form` 工作流依赖 filens 边缘组件自带的 PDF.js。`fill_pdf_form` 只访问本轮授权的一份 PDF 原件。空参数返回字段全名、页码、可写状态和选项。填写时传 `fields`，文本框用字符串，复选框用布尔值，单选按钮和下拉框用选项 `value`，多选列表可用字符串数组。宿主核对写入权限、字段和值类型，重开副本逐一读回后保存 PDF 原字节。控件中的密码、隐藏或只读字段不可填写。副本沿用现有 8 MiB 文档预览预算。 [使用指南](guide.md#填写-pdf-表单)

`mocon --fill-pdf` 直接接收原件和一段自然语言，复用相同的字段目录、写入校验和读回验收。终端填写按字段类型解释动作，选项显示名和导出值必须指向唯一选项。每项都通过检查后才发布副本。 [命令行用法](guide.md#填写-pdf-表单)

桌面或家庭节点接收 `PDF 表单：` 开头的指令时，宿主用同一本机处理器在后台列出字段或填写副本。通过验收后，原件和产物一同存入任务记录。 [使用指南](guide.md#填写-pdf-表单) · [任务接口](edge-api.md#填写-pdf-表单)

### PDF 排版工作流

`pdf-report` 工作流用 `compose_pdf` 交付一份 `.pdf`。新建时提交 `name`、Markdown `content` 及可选的 `title`。重排时提交 `name`、本轮 PDF 附件编号 `attachment`，以及可选的原页序列 `pages`。原页正文由宿主读取，保留行序和原页标签，来源正文不完整时可指定已读全的页。版面由现有离线 Chromium 组件使用系统字体生成 A4 PDF。已保存的文件沿用文档产物预览、字节校验和分段读取接口。 [使用指南](guide.md#pdf-排版)

### Windows 窗口操作

Windows 版市场提供「操作 Windows 窗口」。`window-action.toml` 声明 `version = 1` 和 `kind = "window-action"`，也可用 `mocon --plugins install window-action` 安装。启用后从终端显式调用本机窗口操作。 [命令行用法](guide.md#操作-windows-窗口)

`--window-action` 将一段自然语言原文经标准输入交给 Rust 子进程。子进程通过 Win32 按完整标题选取唯一可见窗口，再用 Windows UI Automation COM 接口按完整无障碍名称或自动化 ID 定位该窗口所属进程中的控件。点击使用 `InvokePattern` 并核对同一窗口中新出现的预期名称。文本框读、写和清空使用 `ControlType.Edit` 的 `ValuePattern`，排除密码框，写入要求控件可用且可编辑。填写接受至多 512 个 UTF-16 代码单元的单行文字。

复选框的读取、勾选和取消勾选使用 `ControlType.CheckBox` 的 `TogglePattern`。按名称或 ID 匹配唯一的可见复选框。修改前读取旧状态，达到目标状态后直接回执。三态控件可经过一次中间状态，第二次切换前重新核对同一控件。不可用的复选框可读取状态。

单选下拉框使用 `ControlType.ComboBox` 的 `SelectionPattern`。选择时通过 `ExpandCollapsePattern` 展开折叠的下拉框，按名称或 ID 定位唯一的可见选项，核实选项的 `SelectionContainer` 指向该下拉框，再调用 `SelectionItemPattern.Select`。工具自行展开时会恢复折叠。结果按同一窗口、同一下拉框和选项身份回读核对。 [命令行用法](guide.md#操作-windows-窗口)

同一窗口的操作和核对由 Windows 互斥量保护。宿主在点击、写入或切换前持久化操作意图，并从原窗口回读结果。调用返回或进程超时后若缺少核对结果，保留现场记录。桌面构建启动窗口操作子进程时，会传入已加载的 WebView2 加载器所在目录。 [使用指南](guide.md#操作-windows-窗口)

### 网页检索日期筛选

使用 Brave 后端时，网页检索工具可随 `query` 提交 `freshness`。用 `{"days":30}` 表示最近 30 天（含 UTC 当天），或用 `{"from":"2026-11-01","through":"2026-11-30"}` 指定含端点的日期范围。搜索回执会记录实际范围和服务提供的 `indexed_date`。超出范围的已知日期会被滤除，未知日期仍可作为线索。引用时打开页面核对原文。 [Brave 日期筛选](https://api-dashboard.search.brave.com/app/documentation/web-search/query#freshness-filtering)

交接后的检索工具沿用家庭节点的 DRJ 网页后端。DRJ 不支持日期筛选时，家庭节点使用已配置的 Brave 处理带日期范围的搜索。

### Parallel 网页搜索

启用 `parallel-search.toml` 后，在没有 DRJ 的情况下，「网页检索」「多来源研究」「方案决策」和「仅检索 · 公开网页」复用同一关键词后端。`endpoint` 填完整的 MCP 消息地址，支持 HTTPS 或字面回环 IP 的 HTTP。省略 `bearer_token_env` 时使用匿名搜索，填入后用该环境变量作为 Bearer 凭据。 [插件清单](../plugins/parallel-search/parallel-search.toml) · [Parallel Search MCP](https://docs.parallel.ai/integrations/mcp/search-mcp)

宿主调用已发现的 `web_search`，把同一个公开关键词用作 `objective` 和 `search_queries` 中的一项。搜索限时 18 秒，返回去重后的至多 6 条链接及摘要，并标明 `provider: "parallel"`。搜索摘要可用于定位页面，网页引文仍由宿主读取正文后核对。接管「仅检索」运行时，关键词由家庭节点检索，执行设备调用同一租约下的网页接口。 [仅检索](edge-api.md#仅检索)

### 公开网页渲染

`web-render.toml` 使用 `version = 1`、`kind = "web-render"` 和本机 Chromium 系浏览器的绝对路径 `browser`。可选的 `node` 指定 Node.js 路径，默认从 PATH 查找。插件目录里的 Playwright Core 使用独立的临时浏览器上下文。DRJ 负责网页搜索、网页阅读、研究、爬取和证据核验，网页工作流只有在明确请求 `render: true` 时才调用 `web-render`，软件交付也用同一组件验证源码。

可选的 `fallback_on_empty_html = true` 让带有明确渲染请求的网页工作流补读动态网页。已校验的公开网址返回 HTTP 200、HTML 正文为空且含可执行脚本时，宿主把同一份 HTML 和允许的响应头交给浏览器。普通网页检索由 DRJ 完成，渲染只服务需要浏览器执行 JavaScript 的交互型验证。直读与渲染共享 18 秒预算，网页截图沿用每轮两张的上限。已取得可读正文的页面直接返回，HTTP 错误直接报告状态码。 [插件示例](../examples/web-render/web-render.toml)

家庭节点有「网页检索」或「多来源研究」工作流时，「仅检索 · 公开网页」也使用同一补读设置。执行设备接管后，浏览器由家庭节点启动并读取正文。设备通过既有租约访问原文，最终引文随原运行保存。 [接管检索接口](edge-api.md#仅检索)

脚本验收由宿主直接从任务原话解析函数名、JSON 参数数组和预期返回值。离线浏览器调用候选 `.js` 中公开的自定义函数，支持读取异步返回值。在提交产物之前，宿主比较每条用例的实际返回值与原始期望。失败结果包含用例序号和可用的执行诊断，候选源码可在同一任务中修正后再验收。 [JavaScript 验收](guide.md#javascript-验收)

### 共享网页平台

在多文件网页 ZIP 中加入 `mocon-state.json`，内容为初始 JSON 对象，例如 `{"records":[]}`。打开项目后，同源 `GET /_mocon/state` 返回 `{ "revision": 0, "data": { "records": [] } }`。提交更新时，用 `PUT /_mocon/state`、`Content-Type: application/json` 和相同结构发送所读版本及修改后的 `data`。宿主接受成功后返回写入结果及新版本。版本冲突返回 HTTP `409` 和最新快照。数据对象序列化后最多 64 KiB。不同项目源码分别保存数据。软件交付验收使用临时数据目录和实际本机项目服务，验收写入可随临时目录清理。 [使用指南](guide.md#创建共享网页平台)

当前 Mocon 的共享项目服务还提供同源模块 `/_mocon/state-client.mjs`。在模块脚本中导入 `readSharedData()` 和 `saveSharedData(data)`。读取和保存成功都直接返回业务对象。保存遇到并发冲突时，错误的 `latestData` 提供最新数据，页面可重绘记录并保留表单输入，让用户检查后再提交。版本从首次读取开始由模块跟踪，包括合法的初始版本 `0`。使用这个模块的项目可由提供模块的 Mocon 直接运行。

Rust 宿主负责交互型网页验证所需的 HTML 和子资源。渲染器离线运行，宿主逐次校验公网地址并固定已校验的 DNS 结果，只接受默认端口上的 GET 和 HEAD。浏览器使用临时会话，网页请求只带公开读取所需信息。网页检索正文、缓存、证据快照和研究状态由 DRJ 管理。单次读取限时 18 秒，最多处理 32 项资源，资源正文总量限 10 MiB。工作流将网页标题、地址和正文返回给模型，并在工具记录中保存 JPEG。每轮最多保存两张截图，每张不超过 128 KiB。`--web-screenshot` 入口直接接收一句截图指令，在当前目录交付可打开的 JPEG。 [示例清单](../examples/web-render/web-render.toml) · [使用指南](guide.md#公开网页渲染)

终端「操作公开网页」使用独立清单 `web-action.toml`，声明 `version = 1` 和 `kind = "web-action"`。启用它后，`--web-action` 使用已配置的渲染器打开具名链接、展开详情和提取图片。请求 `提取图片「名称」` 时，浏览器定位唯一可见的原生图片。Rust 宿主从本次渲染已经获取的资源中追溯响应字节和最终地址，一并保存文件、来源和摘要。出现同名、解码失败或无法回溯的图片时返回错误。 [Blue 浏览器技能](https://github.com/IceWhaleTech/ZimaOS-Blue/blob/1fdd70ac13bee2ecf7451d7b9f4cc3dfb2ebc1db/server/internal/skill/builtin/browser_skill.go#L93) · [使用指南](guide.md#操作公开网页)

`web-accessibility` 工作流要求启用公开网页渲染。宿主只检查本轮输入中唯一的公开网址，模型调用 `audit_accessibility` 时使用空参数。浏览器读取主框架的无障碍树，深度最多 24 层，最多统计 5000 个节点。有缺失的子节点时返回 `partial`。结果包含地标、标题和无名称控件计数，附最多 16 个标题和 12 个控件位置样本。预览记录保存统计和可用的 JPEG，`snapshot_available` 标明截图是否保存。 [使用指南](guide.md#网页无障碍检查)

### 网页表单检查工作流

`web-form-inspection` 工作流收到单独的公开网址或「检查表单：网址」时，直接检查并保存字段清单，模型请求为零。带解释要求的输入继续通过 `inspect_form_fields` 向模型提供检查结果。Chromium 在隔离环境读取主页面的可见原生表单控件。结果列出所属表单、标签、控件类型、必填和禁用状态，以及按网页属性或标签推断的用途。最多检查 5000 个控件，保留 40 个字段样本与每个下拉框的前 12 个选项标签。表单检查不会读取当前输入值、隐藏字段或选项内部值。 [使用指南](guide.md#识别网页表单)

### 网页表单预填工作流

`web-form-prefill` 复用公开网页渲染组件。从本轮附件读取一份 UTF-8 TOML，版本为 1，`page` 须同时匹配请求和渲染后的网址，`form` 取字段检查清单中的表单编号。`values` 接受 1–32 项单行文本，键使用 `name:`、`id:` 或 `purpose:`。用途匹配需要来自网页属性或原生控件类型。

每项只匹配同一表单内唯一的可编辑文本控件。同名控件、多个键指向同一字段、只读或禁用字段，以及密码、验证码和支付凭据控件，都只记录未匹配的原因。字段清单若有省略，任务停止匹配。Rust 生成供手动核对和复制的清单，模型请求为零。模板值留在附件和产物中，后续普通对话不自动附带待填清单正文。 [使用指南](guide.md#网页表单预填)

桌面可在草稿中新建或编辑模板。Rust 生成 TOML 并沿用同一套格式、字段和绑定网址校验。编辑结果作为当前提问的附件副本。点「保存当前模板」可将其存到 `MOCON_HOME/web-form-templates/`，用不同名称保存多个版本。从原生文件选择器选用时会再次校验模板。

新完成的表单检查会随运行保存可用于模板的字段标识和标签。桌面按表单选择后，用检查得到的最终网址打开现有模板编辑器。候选沿用预填的唯一匹配与可编辑检查，只有完整字段清单可生成模板。字段值由用户在编辑器中输入。 [使用指南](guide.md#网页表单预填)

预填结果还可保存找不到的模板键，以及同一表单内可唯一匹配、尚未分配给原模板键的候选。检查点只保存网址、表单编号、字段标识和标签。修正时，桌面从原运行取回模板附件，用户选择替换键后写入草稿，也可显式更新内容仍一致的本机模板。新一轮预填按原规则重新核对网页。 [使用指南](guide.md#网页表单预填)

### 交互式表格工作流

`interactive-table` 通过 `save_interactive_table` 接收 `title`、`columns` 和 `rows`。每轮保存一份表格，列名互不重复，支持 1–8 列、1–200 行和 24 KiB 的表格。数据行须与列数一致，单元格支持单行文本、JSON 数字、布尔值和 `null`。工作流也可启用 `ask_user`，通过原有的等待补充入口接收用户选择。 [使用指南](guide.md#交互式表格)

### 离线 Wiki

`offline-wiki` 工作流通过 `[wiki]` 配置 Kiwix 及一个 ZIM 文集。`base_url` 使用与 Mocon 同一设备上的字面回环 IP，例如 `http://127.0.0.1:8080/`。`book` 对应 Kiwix 条目链接 `/content/<book>/...` 中的书名。工作流可用 `wiki_lookup` 取回原文，再用 `verify_evidence` 核对引文。给 `multi-source-research` 加上同样的 `[wiki]` 配置后，可以在同一运行核对 Wiki、网页和附件。 [示例清单](../examples/offline-wiki/plugin.toml)

```sh
kiwix-serve --address=127.0.0.1 --port=8080 /path/to/wiki.zim
```

每次查询最多读取三篇条目。正文节选、ZIM 版本和条目路径保存在任务检查点。`mocon-wiki:<sha256>/<line>` 指向本次保存的正文行。桌面和边缘 API 均可打开原文节选。离线执行时选择本机推理模型，或通过边缘 API 直接检索。 [边缘 Wiki 检索](edge-api.md#离线-wiki-检索)

### 知识页

安装 `knowledge-pages.toml`，包含 `version = 1` 和 `kind = "knowledge-pages"`。用户可将完成的运行保存为知识页。宿主取最后一次有效 `verify_evidence` 的结论、依据、反证和待确认问题。引用可打开原运行中的附件、项目资料、离线 Wiki 或核对摘要中的网页快照。网页保留核对过的引文及原地址。

一个运行对应一页。页面的标题、备注、标签和关联可修订，关联页会显示反链。搜索框可以检索标题、备注、标签、归档答复和已核对的结论及原文片段。只命中证据内容时，列表附上对应片段。输入 `#标签` 可精确筛选。运行及其核对记录保存在历史库，知识页从原运行读取证据。使用过可撤权资料库或工作流记忆的运行沿用原有的历史隔离规则。停用插件后隐藏页面，重新启用可继续维护。 [插件清单](../examples/knowledge-pages/knowledge-pages.toml) · [边缘接口](edge-api.md#知识页)

可选 `archive_answers = true` 允许用户手动保存普通已完成答复。归档页直接显示原答复，可按正文检索，并可添加备注和关联。已有证据的运行仍保存为含引文的知识页。结论复核从有核对结果的知识页取样。 [Blue 答复归档](https://github.com/IceWhaleTech/ZimaOS-Blue/blob/1fdd70ac13bee2ecf7451d7b9f4cc3dfb2ebc1db/server/internal/knowledge/service.go#L2289)

`review = true` 启用用户发起的复核，省略时关闭。一次可重读最多六个已引用的公开网页，沿用网页检索的地址校验和正文提取。宿主逐条查找原引文，并在新旧正文均完整可比时比对哈希。先前用浏览器渲染的页面用普通读取复核，读不到引文时标记待确认。

桌面「已安装」可修改当前知识页插件的 `review` 和 `archive_answers`。保存时核对两项设置的当前值、保留清单注释并原子替换文件。桌面托管共享时，家庭节点在同一操作中保存并应用设置。独立节点也可编辑清单后用 `mocon --plugins reload` 应用。

对照页面结论时，优先选关联页和反链，再选同名页及最近更新的页面，最多八页。完全一样的结论直接标记重复。不同结论交给选定的模型，宿主核对每个候选的判断及支持线索的逐字引文。页面的标题、备注和原始附件留在本机。用户查看结果后决定如何处理。 [复核接口](edge-api.md#知识页)

启用 `review = true` 时，家庭节点在本机 SQLite 保留每页、每种模式最近一次成功完成的复核。复核提交和读取时核对原页及全部对照页版本。配对设备可读取保存的结果，重新发起复核沿用家庭节点的管理员权限。 [Blue 最近检查报告](https://github.com/IceWhaleTech/ZimaOS-Blue/blob/1fdd70ac13bee2ecf7451d7b9f4cc3dfb2ebc1db/server/internal/knowledge/service.go#L750)

用户可以在有效的冲突复核中选用本页或对照页的原结论。宿主在同一事务中核对复核、原句及双方修订，保存用户决定并递增本页修订号。仍有效的其他复核结果会跟随新修订。已处理的冲突按原句和对照页修订匹配。撤销后，仍有效的冲突会重新显示。已采用的结论进入「基于此页提问」的快照，原运行仍提供两页各自的证据。 [Blue 冲突修复](https://github.com/IceWhaleTech/ZimaOS-Blue/blob/1fdd70ac13bee2ecf7451d7b9f4cc3dfb2ebc1db/server/internal/knowledge/service_conflict_repair.go#L9) · [复核结论接口](edge-api.md#知识页)

知识页列表的「只看复核异常」直接筛选 SQLite 中仍有效的复核结果。打开条目即可查看引文或对照结论。筛选使用已保存的数据，可在本机离线浏览。 [Blue 全库检查](https://github.com/IceWhaleTech/ZimaOS-Blue/blob/1fdd70ac13bee2ecf7451d7b9f4cc3dfb2ebc1db/server/internal/knowledge/service.go#L282) · [筛选接口](edge-api.md#知识页)

### 项目资料包

`context-pack.toml` 声明 `version = 1`、可见的 `title`、资料版本 `revision`、明确授权的 `workflows` 和同目录 `files`。资料目录名沿用工作流 ID 的格式。每包可绑定 1–16 个工作流，附 1–3 个 UTF-8 `.md` 或 `.txt` 普通文件，正文合计最多 128 KiB。单个工作流同时绑定多包时，加载器报告冲突，该工作流暂停装载项目资料。

代码补丁工作流的资料包额外声明 `repository`，`revision` 填完整的小写 Git 提交哈希。`files` 可填写最多 3 个该提交中的已有文件，`new_files` 可另行授权最多 3 个尚未存在的新文件路径，两者合计至少一个路径。文件路径使用 ASCII 字母、数字、点、连字符和下划线，目录以 `/` 分隔。家庭节点核对新文件路径在基线中为空，并将授权路径、选定文件的 UTF-8 正文和哈希写入运行检查点。资料包只绑定代码补丁工作流，执行节点使用检查点中的快照。 [使用代码补丁工作流](guide.md#代码补丁)

宿主把选中资料包的原文、版本和逐文件 SHA-256 保存到运行恢复点。模型先收到目录，调用 `read_project_context` 才能按文件编号、UTF-8 偏移或字面关键词读取正文。工具返回的 `source` 可用于 `verify_evidence`。可点击引用使用 `mocon-context:文件编号/SHA-256/正文行号`。读结果与网页仍按同一套来源编号排序，项目文件排在本轮附件之后、网页之前。 [示例资料包](../examples/project-context) · [边缘回查](edge-api.md#原文引用)

### 工作流记忆

`memory.toml` 声明 `version = 1` 和 `workflows`。列出的工作流可启用已确认的记忆，每条记忆只在来源运行所属的工作流内召回。用户从已完成的回复选定非空原文行，确认最多 500 字的记忆。一条原文行对应一条记忆，可修订和撤销。

`recall_memory` 用 `keyword` 或 `keywords` 匹配当前工作流中确认过的条目，返回 `mocon-memory:编号/版本` 引用。宿主按记忆版本校验后续发送、续跑和原文回查。修订或撤销会让旧引用失效。曾召回记忆的回复保留在历史中，后续任务通过当前授权重新召回。 [插件清单](../examples/workflow-memory/memory.toml) · [使用指南](guide.md#工作流记忆)

可选的 `[semantic]` 使用 OpenAI 兼容的嵌入接口。`endpoint` 填带端口和路径的回环 IP HTTP 地址，`model` 填可处理批输入的本机模型名。`minimum_similarity` 为余弦相似度门槛，范围 0–1，默认 0.60。

关键词无结果时，宿主用检索词做语义查询。配置嵌入服务后，工具也可接收最长 240 字的 `semantic_query`，用完整问题或同义表述补足未达 `limit` 的关键词命中。语义候选须达到配置门槛，且相似度距本次最高分最多 0.10。关键词命中优先，每条记忆最多出现一次。宿主向服务发送语义查询和同一工作流最多 32 条待索引的已确认记忆。SQLite 按记忆版本和嵌入模型保存向量，修订或撤销时清理对应向量。每次补查最多发一个嵌入请求，请求最长等待 5 秒。仍有条目等待索引时返回 `semantic_indexing: true`，服务失败时保留关键词结果并返回 `semantic_unavailable: true`。 [插件清单](../examples/workflow-memory/memory.toml)

在 `memory.toml` 顶层添加 `hybrid_recall = true` 可启用混合召回。关键词命中仍排在最前。语义补查用余弦相似度加上归一化 BM25 分数的 0.20 倍排序，优先用不同来源任务填满结果。BM25 匹配英文字母和数字，忽略大小写。此模式下 `minimum_similarity` 作用于合并分数，默认 0.00，语义候选按门槛和条数上限筛选。 [LongMemEval 评测](guide.md#longmemeval-会话召回评测)

顶层 `review = true` 启用用户发起的记忆复核，默认关闭。宿主直接识别同文重复，再把同工作流近期的其他候选交给选定模型。一次最多比较 15 条，等待模型响应最多 20 秒。宿主检查分类是否覆盖模型收到的候选，核对标为重复或冲突的双方引文，再校验记忆版本。最多展示 5 条结果，优先展示疑似冲突，双方正文及来源都从已确认记忆读取。 [桌面使用](guide.md#工作流记忆) · [边缘端调用](edge-api.md#工作流记忆)

开启复核后也可以直接查找同工作流最多 20 条正文完全一致的记忆，由用户选定保留项。合并只改变后续的关键词和语义召回，两条记忆及其原引用仍可查看。任一条修订或撤销时，涉及的合并关系自动解除。

同一开关也启用历史记忆候选。按短语搜索已完成回复，每轮返回首条尚未保存为记忆的匹配行。查找使用当前采用的答复版本，跳过归档任务、项目资料包任务以及调用过可撤权资料库或记忆的回复。点击候选仍需用户确认，随后复用普通记忆保存流程。

### MCP 工具

普通工作流在 `[mcp_server]`、`[mcp_tool]` 和 `tool_description` 中选择一种。以下示例在本机连接一个 Streamable HTTP 服务，开放 `lookup_term` 和 `list_topics` 两个工具。

```toml
version = 1
title = "MCP 术语检索"
description = "通过本机 MCP 服务查找术语和主题。"
instructions = "根据问题选择查询术语或列出主题。"

[mcp_server]
endpoint = "http://127.0.0.1:8080/mcp"
tools = ["lookup_term", "list_topics"]
```

| 字段 | 要求 |
| --- | --- |
| `mcp_server.endpoint` | HTTP 模式必填，使用无凭据、查询参数和片段的 HTTPS 地址，或字面回环 IP 的 HTTP 地址。 |
| `mcp_server.endpoint_env` | 可选，启动环境中的非空变量可覆盖 `endpoint`。 |
| `mcp_server.tools` | 必填，列出 1–8 个互不重复的工具名。工具名须符合下方 `mcp_tool.name` 的约定。 |
| `mcp_server.bearer_token_env` | 可选，环境变量值用作 `Authorization: Bearer`。 |
| `mcp_server.api_key_env` | 可选，环境变量值用作 `X-API-Key`。两种鉴权选择其一。 |

启动任务时，Mocon 初始化会话并读取最多 8 页工具目录。模型只获得清单选定的工具及服务提供的参数定义。初始化与发现共用 20 秒预算，调用沿用任务预算。继续运行时会重新建立会话并核对工具定义。HTTP 支持 JSON 与 SSE 响应，运行结束时尝试释放服务端会话。 [示例清单](../examples/mcp-terms/plugin.toml) · [MCP 传输规范](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports)

由工作流直接启动本机进程时，使用以下服务配置。把 `program` 指向已经安装并信任的 MCP 程序。相对路径从插件目录解析，工作目录也是该插件目录。Windows 选择 `.exe`。使用脚本的工具可把相应的解释器可执行文件填为 `program`，再把脚本和固定参数写入 `args`。

```toml
[mcp_server]
tools = ["lookup_term", "list_topics"]

[mcp_server.stdio]
program = "mcp-terms.exe"
args = []
env = []
```

stdio 会话按 MCP 规范使用逐行 JSON。程序以当前用户权限运行，每次任务的多次调用复用同一个进程，任务结束或取消时关闭。可在 `env` 列出需要传给程序的环境变量名，宿主还会提供 `PATH` 和 Windows 系统目录变量。

### 宿主能力授权

本机用户可在 Mocon 数据目录创建 `mcp-grants.toml`。文件设置 `version = 1`，每项 `[[grants]]` 填写调用方工作流 `caller`、已安装同级工作流 `peer`、对方注册的 `tool` 和能力类型 `kind`。支持 `search`、`browser` 和 `model`。安装了公开网页渲染插件时，可用 `peer = "mocon-web-render"`、`tool = "render"`、`kind = "browser"` 授权宿主内置的渲染入口。修改后重新加载插件。

原生模型授权使用 `peer = "mocon-model"`、`kind = "model"`，`tool` 填模型列表中的完整路由别名，例如 `openai-responses/mini` 或 `gemini/flash`。模型只处理当前能力请求提交的公开引文，沿用模型网关的供应商协议、认证和用量记录。已安装网页检索工作流且关键词后端可用时，可使用 `peer = "mocon-web-search"`、`tool = "search"`、`kind = "search"` 授权宿主的关键词搜索。

有授权的 stdio 客户端在 MCP 初始化的 `capabilities.experimental` 声明 `io.github.agentex-ai/host-capabilities` 版本 1。在一次活动的 `tools/call` 中，插件可用 `agentex/capabilities/list` 查询授权项，再用 `agentex/capabilities/call` 调用。授权文件由本机用户保存，插件目录中的文件无法授予权限。宿主沿用同级 MCP 服务的既有配置和凭据，发现结果只包含能力 ID 和类型。

单工具的 `[mcp_tool]` 清单沿用直接调用。以下 `plugin.toml` 需要本机在 `127.0.0.1:8080` 运行提供 `lookup_term` 的服务。

```toml
version = 1
title = "查询术语"
description = "从术语库查找定义。"
instructions = "用 lookup_term 查询用户给定的术语，说明定义和来源。"

[mcp_tool]
name = "lookup_term"
description = "按术语名称查询术语库中的定义。"
endpoint = "http://127.0.0.1:8080/mcp"

[mcp_tool.parameters.term]
type = "string"
description = "要查询的术语名称。"
required = true
```

| 字段 | 要求 |
| --- | --- |
| `mcp_tool.name` | 必填，1–64 个 ASCII 字母、数字、下划线或连字符。MCP 名称须避开宿主已有的工具名，包括 `search_library`、`read_library` 和 `analyze_table`。 |
| `mcp_tool.description` | 必填，非空，说明工具行为。 |
| `mcp_tool.endpoint` | 必填，完整消息地址。使用 HTTPS，或 `127.0.0.1`、`[::1]` 等字面回环 IP 的 HTTP 地址。地址须无凭据、查询参数和片段。 |
| `mcp_tool.endpoint_env` | 可选，启动环境中的非空变量值可覆盖 `endpoint`。 |
| `mcp_tool.api_key_env` | 可选，有非空变量值时通过 `X-API-Key` 发送。 |
| `mcp_tool.parameters` | 必填，按参数名定义各项。可用空表声明零参数工具。 |
| 参数的 `type` | 必填，支持 `string` 和 `string-array`。字符串及数组中的字符串去掉首尾空白后须非空。 |
| 参数的 `description` | 必填，说明参数含义。 |
| 参数的 `required` | 可选，布尔值，默认 `false`。Mocon 会校验已声明的类型和必填项，并拒绝额外参数。 |

Mocon 根据清单直接调用 `tools/call`。上例的服务应接收 `POST /mcp?session_id=mocon`，解析 `Content-Type: application/json` 的 JSON-RPC 请求，并在同一 HTTP 响应中返回 JSON。

```json
{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"lookup_term","arguments":{"term":"回环地址"}}}
```

成功响应应保留 `jsonrpc` 和请求 `id`，在 `result.content` 中返回至少一段有效文本。工具级失败可返回 `result.isError = true` 和文本说明，协议级失败可返回 JSON-RPC `error` 对象。

```json
{"jsonrpc":"2.0","id":1,"result":{"content":[{"type":"text","text":"回环地址用于访问本机网络服务。"}]}}
```

请求体上限为 64 KiB，响应体上限为 128 KiB，有效文本合并后上限为 48 KiB。连接超时为 5 秒，HTTP 调用最长 180 秒，并受任务剩余时间约束。工具服务会收到模型生成的参数，参数可能包含用户提供的正文。任务中断后，尚未提交的工具批次可能重新执行，适合提供查询等只读操作或保证重复调用的结果安全。

## filens 文件插件

文件处理入口使用 filens WASI 转换核心，Mocon 同时加载一份此类插件。包内放置以下 `processor.toml` 和 filens 构建生成的 `converter-core.wasm`，WASM 文件上限为 2 MiB。

```toml
version = 1
kind = "filens-wasi"
```

宿主通过 WASI 调用 `_start`，将待转换文件及选项放入临时的 `/work` 目录，并用 `--input`、`--output`、`--source`、`--target`、`--options` 和 `--result` 传入参数。旧格式先进入转换，完整版式副本最多 8 MiB。能提取的 Word 正文在解析预算内保存在本机，模型通过 `read_attachment` 分段读取。 [filens 源码与构建说明](https://github.com/IceWhaleTech/filens)

Windows 和 macOS 可附带 `preview/index.html` 和预览资源。`preview/thumbnail.html` 提供缩略图，`preview/text.html` 提供 PDF、Excel 和 PPTX 正文提取。读取页通过同源的 `format` 和 `document` 取得本地副本，用 `window.ipc.postMessage` 返回带 `text\n` 前缀的 UTF-8 文本，正文上限为 8 MiB。空文本表示当前附件未提取到可读内容。提取失败时返回以 `error\n` 开头的简短说明。先在 filens 源码目录运行 `npm ci`，再在 Mocon 源码目录执行预览构建，两个参数分别为 filens 源码目录和插件目录。

`preview/citation.html` 支持定位已保存的原文。PDF 接收从 1 开始的 `page`，PPTX 接收从 1 开始的 `slide`，Excel 接收 URL 编码的 `sheet` 和 `cell`。聊天里的 `mocon-attachment:附件序号/正文行号` 仅指向该轮的附件，两项均从 1 开始。宿主从保存的正文解析位置，再交给预览组件。带 `pptx-v1` 标记的预览或边缘正文组件支持 PPTX。PPT 和 ODP 通过原有 WASM 转换入口打开。

本机 OCR 是独立的可选插件。在其目录放入 `ocr.toml`，声明 `version = 1`、`kind = "native-ocr"`，可选 `language` 指定系统支持的语言标签。Windows 调用系统文字识别，macOS 调用 Vision。已授权的 PDF 正文提取页可同源 `GET ./ocr` 查询能力，随后 `POST ./ocr` 发送当前扫描页的 PNG 或 JPEG，读取 UTF-8 识别结果。宿主只允许当前 PDF 的临时提取会话使用该端点，每次处理一张、最多 4 MiB。 [OCR 插件清单](../examples/native-ocr/ocr.toml)

```sh
node examples/filens/build-preview.mjs /path/to/filens /path/to/plugins/filens
```

无窗口边缘服务可附带 `edge/read-text.mjs` 与同目录的 PDF.js 资源。这个组件复用预览页的正文规则，通过标准输入接收已检查的文档。宿主限时读取 UTF-8 输出。可在 `processor.toml` 填写 `edge_node` 指定 Node.js 的完整路径，默认从 PATH 查找 `node`。新版构建生成 `edge/scan-hints-v1`，支持把缺少文字层的页码交给 OCR 插件。 [边缘组件构建与上传](edge-api.md#文档上传)

更新或构建边缘组件后，可运行 `node examples/filens/check-pptx.mjs /path/to/filens /path/to/plugins/filens`，验证重排幻灯片、演讲备注、图表数据及内嵌工作簿。

## 本机音视频转录插件

清单限 4 KiB。`version = 1`，`ffmpeg`、`whisper_cli` 和 `model` 为路径，`language` 默认 `auto`。相对路径以插件目录为起点，单文件名的程序还可从绝对 `PATH` 项查找。在 Windows 上程序须为 `.exe`。宿主只把用户选中的媒体文件交给程序，在临时目录中读取第一条音轨、识别文字和校验 SRT 时间戳。音轨提取与转录各有执行时间上限，可在导入时取消。 [示例清单](../plugins/media-transcription/transcription.toml)

## 评测预算

`mocon-eval compare` 可经 `MOCON_EVAL_BUDGET` 加载独立的 `version = 1` TOML 策略。预算检查以已配对的逐样本记录为准。清单中的每条预算均为可选项。

| 字段 | 检查项 |
| --- | --- |
| `max_p95_elapsed_ms` | 候选报告的 P95 耗时上限，单位为毫秒，按样本总耗时计算。 |
| `max_p95_increase_percent` | 候选 P95 相对基线允许增加的百分比，例如 `15.0` 表示 15%。基线 0 毫秒时，只接受候选也为 0 毫秒。 |
| `[quote].max_requests_per_trial` | 报价报告中每次试验的上游请求数上限。 |
| `[quote].max_tool_schema_bytes` | 报价试验中宿主实际提交给模型网关的最大工具定义字节数，按 UTF-8 JSON 数组计算。 |
| `[quote].max_cost_per_correct_comparison` | 同组试验的费用总估算除以正确交付的报价对比数。需配置 `currency`，并有同币种的完整费用估算及正确交付。 |

报价按 Goal Mode 与是否续跑分组核对。工具定义或费用字段缺失时，对应检查会失败，可重新运行评测补齐证据。报告的 `budget.policy_sha256` 记录预算清单指纹。 [预算配置示例](../examples/eval-budget.toml) · [运行对照](guide.md#对照两次评测)

## 发布验收

`mocon-eval release-check` 通过 `MOCON_EVAL_RELEASE` 读取 `version = 1` 的 TOML 清单。`candidate_id` 与候选评测时的 `MOCON_EVAL_CANDIDATE_ID` 一致。`required_consecutive_runs` 默认 2。清单可使用 `[lanes.intent]`、`[lanes.document]`、`[lanes.quote]` 和 `[lanes.skill]`，列出的评测都是必需项，清单至少包含一项。技能报告另外记录实际加载的包指纹，供版本审阅使用。 [技能评测](guide.md#评测技能版本)

每项的 `reports` 为相对清单目录或绝对路径的对照日志，从早到晚列出所有尝试。`minimum_pass_percent` 默认为 100，用于检查候选的逐样本通过率，包括报价的正常和续跑样本。`require_budget` 默认为 `false`。设置为 `true` 时，该项必须有通过的 `budget` 检查。

对照时从已配对的候选报告生成 `evidence`，其中有候选标识、运行标识、完成时间、样本通过数及输入指纹。发布验收按候选和运行标识核对记录，拒绝跨候选、跨类型、逆序和重复使用的记录。空档、缺证据、失败以及数据集、基线或预算策略变更会中断连续通过记录。命令输出各项判定及清单指纹。 [发布清单](../examples/eval-release.toml) · [运行方式](guide.md#检查发布验收)

「评测报告对照」的批量评测和 `mocon-eval batch` 共用同一批次清单、归档锁、冻结输入与发布验收。桌面可在评测项之间停止，已保存的评测结果和执行错误在续跑时复用。 [批量评测](guide.md#批量运行评测)

## 安装、验证与分发

1. 在「设置 → 插件 → 已安装」点「复制插件目录」，把整个插件包目录放进去，保持清单位于包的根目录。
2. 点「重新加载」。加载错误会显示在「已安装」页。工作流和模型可在任务输入框选择，filens 通过添加文档附件验证。
3. 运行一次最小任务。模型插件应验证流式回复以及能力声明对应的工具或图片任务。工作流应验证产物或工具结果。MCP 工具还应验证地址、鉴权、参数和失败返回。

在桌面「设置 → 插件 → 已安装」可以启用或停用工作流、`SKILL.md` 技能和服务插件，例如自动备份、任务排队、模型用量及 filens。Mocon 在插件目录用空文件 `.mocon-disabled` 保存状态。配置、备份和已记录的用量继续保留。桌面共享工作区在重新开启共享后采用新状态。停用的工作流会从能力列表和任务选择中隐藏，明确指定该工作流的提交会返回错误。模型供应商连接在「设置 → 模型」中管理。 [工作流清单](#工作流插件)

分发时可以压缩整个插件目录，由使用者解压后按上述步骤安装。`version` 表示清单格式版本。更新插件时保留目录 ID 和已有模型别名，历史任务会用它们查找插件和模型。更改指令、工具或路由后，可用「重新运行」创建新尝试。移除模型插件前，先删除 `models.toml` 中引用该插件的目标。

市场条目随 Mocon 发布，收录的官方清单支持一键安装。自行制作的插件使用上述目录安装方式。

### 在终端管理插件

```powershell
mocon --plugins catalog
mocon --plugins install scheduler
mocon --plugins list
mocon --plugins disable scheduler
mocon --plugins enable scheduler
mocon --plugins archive scheduler
mocon --plugins archived
mocon --plugins restore scheduler
mocon --plugins references deep-analysis
mocon --plugins check
mocon --plugins reload
```

命令读取当前 `MOCON_HOME`。`catalog` 列出当前构建随附的市场清单，`install` 使用随附清单离线安装，已有同名目录时会报错。`list` 按插件标识列出清单和启停状态，模型供应商清单显示为 `configured`。`check` 只读检查家庭节点的已启用清单、模型配置、Webhook 凭据和自动化入口的工作流引用。用 `enable` 或 `disable` 更改插件状态后，在家庭节点运行 `mocon --plugins reload`，或在桌面点「重新加载」。 [边缘管理接口](edge-api.md#自定义部署) · [Blue 插件依赖校验](https://github.com/IceWhaleTech/ZimaOS-Blue/blob/1fdd70ac13bee2ecf7451d7b9f4cc3dfb2ebc1db/server/internal/plugin/dependency.go)

`archived` 列出已移出的包标识。终端的 `archive` 和 `restore` 需要先退出占用该数据目录的桌面或边缘服务。两条命令在 `plugins/` 和 `plugin-archive/` 间移动工作流、Skill 或服务插件的完整目录。每个标识有一个归档位置，发生同名冲突时现有两份包都会保留。模型供应商连接由模型配置管理。 [Blue 插件卸载](https://github.com/IceWhaleTech/ZimaOS-Blue/blob/1fdd70ac13bee2ecf7451d7b9f4cc3dfb2ebc1db/server/internal/plugin/store.go#L240)

`references` 按工作流目录标识查询当前已保存的配置。命中项包括启用的 Webhook、工作流收件箱和计划。工作流缺失或停用时仍可查询，暂无引用时输出为空。桌面「运行诊断」插件在工作流卡片提供同一查询。

生成日程、知识库网页、Word 和 Excel 编辑、PDF 表单、DXF 板件和 KiCad 板框的命令会先核对工作流是否启用。`--fill-pdf` 还需要已启用的 filens 及其 PDF 表单组件。

### 配置市场下载源

在「设置 → 插件 → 已安装」点「复制下载源配置路径」，在该路径创建 `plugin-sources.toml`。每个源是可直接下载文件的仓库根地址，镜像应保留发布仓库内的相对路径，例如 `examples/gemini/model.toml` 和 `plugins/local-search/plugin.toml`。将以下 ModelScope 和 Hugging Face 地址中的组织、仓库及分支替换为你的发布位置。

```toml
[[sources]]
name = "GitHub"
base_url = "https://raw.githubusercontent.com/agentex-ai/mocon/main/"

[[sources]]
name = "ModelScope"
base_url = "https://modelscope.cn/models/your-org/mocon-plugins/resolve/master/"

[[sources]]
name = "Hugging Face"
base_url = "https://huggingface.co/your-org/mocon-plugins/resolve/main/"
```

从桌面插件市场安装时会读取该配置，并按表中的顺序尝试。服务返回错误、下载中断或内容与当前应用随附的清单不符时会试下一个源。没有匹配的线上文件时使用随附版本。省略此文件时默认使用 GitHub，配置 `sources = []` 可直接用随附版本安装。安装消息显示实际命中的源。 [Photos 下载器实现](https://github.com/IceWhaleTech/ZimaOS-Photos/blob/6ddf5186d40b69d52a1544958ef0318cdc13e079/internal/pkg/model/downloader.go)

