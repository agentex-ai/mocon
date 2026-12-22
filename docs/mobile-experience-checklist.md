# Mocon Mobile 3.0 体验升级规范与落地 Checklist

> **核心目标**：让 Mocon 手机端体验全面超越 **OpenAI Codex Mobile** 与 **DeepSeek Harness** —— 做到 **零困惑（心智极简）**、**丝滑流畅快（端到端秒级响应）**、**适时引导且不跳出（全流程不断流）**。

---

## 一、 竞品对标：我们凭什么超越 Codex 与 DeepSeek Harness？

Codex 与 DeepSeek Harness 的本质都是**“桌面/云端的薄遥控器”**——一旦脱离电脑或配对中断，手机端就变成一块无法工作的空白连接页。而 Mocon 拥有**端侧本地工作区 + 桌面共享工作区双引擎**，只要把交互摩擦降到零，体验上限天然高于前两者：

| 体验维度 | Codex Mobile | DeepSeek Harness | Mocon 现状（2.0） | **Mocon 3.0 目标** |
| :--- | :--- | :--- | :--- | :--- |
| **首屏心智** | 极简但强依赖云端/配对 | 纯连接壳，未连电脑不可用 | 双首页（对话页 vs 任务列表页）割裂，底栏时有时无 | **单一主舞台**：打开即聊，状态一眼看懂，导航永不迷路 |
| **电脑连接** | 扫码 / 手动配对码 | 拇指热区三胶囊（局域网/扫码/最近） | 已升级自动发现胶囊 + 底部三按钮，但手动输入仍弹原生框 | **零跳出连接**：Wi-Fi 自动发现一键敲门 + 半屏分格数字码自动弹键盘 |
| **流畅与速度** | 云端 SSE 流式，无本地冷启动 | 局域网直连流式，极少层级 | `setContentView` 整页重建 + 180ms 轮询 + 2.8s 冷加载 | **常驻容器 0ms 切页 + SSE 直推 + 聚焦预热模型（热态首字 < 350ms）** |
| **过程与追问** | 内嵌工具流与审批卡片 | 极简终端流卡片 | **34 处原生 `AlertDialog` 弹窗**打断阅读与输入 | **0 个原生弹窗**：AI 追问、溯源、表格、选择器全部内嵌卡片或半屏抽屉 |
| **无网/未配对引导** | 直接阻塞在配对页 | 提示“未找到历史连接” | 允许进输入框，点发送后才报错“系统模型不可用” | **前置渐进式引导卡**：未配模型时在空态直接给“一键下载推荐轻量模型 / 连电脑” |
| **语言与术语** | 消费级自然语言 | 极简中文提示 | 英文壳 + 中文后端报错混排；充斥 `Run / Home node / GGUF` 黑话 | **100% 语言统一（跟随系统）+ 消费级自然表达** |

---

## 二、 现状深度体检：代码级体验痛点清单

基于对 [MainActivity.java](file:///g:/GitHub/mocon/android/app/src/main/java/ai/agentex/mocon/mobile/MainActivity.java)、[MobileTheme.java](file:///g:/GitHub/mocon/android/app/src/main/java/ai/agentex/mocon/mobile/MobileTheme.java)、[LocalWorker.java](file:///g:/GitHub/mocon/android/app/src/main/java/ai/agentex/mocon/mobile/LocalWorker.java) 的全面走查与 Pixel 7 Pro 真机实测，当前阻碍体验的根因集中在这 3 类共 15 个问题：

### 1. 让人困惑的地方（心智负担与信息架构混乱）
1. **“双首页”割裂与导航迷航**：
   - App 有时直接进入 `New task`（`thread` 模式，**没有底部 4-Tab 导航栏**），有时进入 `Tasks` 首页（有底部 4-Tab，但页面上又重复放了一遍 `"What are we working on?"` 和巨大的 `"New task"` 按钮）。
   - 在对话页想回到 `Plans / Files / Me`，左上角不是返回键而是 `[=]` 抽屉弹窗（[MainActivity.java](file:///g:/GitHub/mocon/android/app/src/main/java/ai/agentex/mocon/mobile/MainActivity.java#L868-L960)），点开抽屉后还要再点 `"All tasks & search"` 才能看见底栏。
2. **简单对话充满工程黑话与状态噪音**：
   - 普通问答（如发一句 `"Hi"`）每轮回复下方都挂着 `> Run details` 折叠胶囊和 `Completed` 状态字样（[MainActivity.java](file:///g:/GitHub/mocon/android/app/src/main/java/ai/agentex/mocon/mobile/MainActivity.java#L4115-L4147)）。
   - 界面随处可见开发者视角术语：`Home node`、`Run`、`Artifacts`、`Workflow memory`、`Skill review candidates`、`Consultation`、`Import backup GGUF`。
3. **右上角 `...` 菜单堆砌了多达 10 个低频高级入口**：
   - [MainActivity.java](file:///g:/GitHub/mocon/android/app/src/main/java/ai/agentex/mocon/mobile/MainActivity.java#L1742-L1778) 把 `Home node status`、`Workflow run history`、`Skill review candidates`、`Notifications`、`Knowledge`、`Local library`、`Workflow memory`、`Plans` 全部塞进一个原生文字 `PopupMenu`，既无分类也无图标。
4. **中英文混排割裂**：
   - 壳层全英文（`Plans`、`Delivered files`、`On this phone`），但 Rust 核心返回的提示却是中文（`计划任务插件未启用`、`产物库插件未启用`，见 [edge.rs](file:///g:/GitHub/mocon/crates/mocon/src/edge.rs#L1358)）。
5. **当前算力来源不够透明**：
   - 用户不清楚当前这句话到底是“手机本地 0.8B 小模型在答”还是“家里电脑大模型在答”，以及为什么两边能力不同。

### 2. 不够丝滑、流畅、快的地方（渲染架构与推理链路瓶颈）
6. **28 处 `screen()` 调用全量 `setContentView` 销毁重建**：
   - [MainActivity.java](file:///g:/GitHub/mocon/android/app/src/main/java/ai/agentex/mocon/mobile/MainActivity.java#L412-L680) 每次切 Tab 或进退子页面都把整个视图树（连同底部 Tab 栏）彻底销毁新建，导致滚动位置清零、重复发 HTTP 请求拉列表、缺乏手势跟手过渡。
7. **长列表未使用 `RecyclerView + DiffUtil`**：
   - 任务列表、历史消息、运行事件均使用 `ScrollView + LinearLayout` 配合 `removeAllViews()` 重绘，会话变长后主线程测量耗时随消息数线性增长。
8. **HTTP 轮询代替了真正的 SSE / 流式通道**：
   - 虽然已将本地轮询从 `2000ms` 降至 `180ms`（配合 `32ms` 打字机平滑插值），但本质仍是定时拉取整包 `runs/<id>` JSON，不如 SSE 增量推送零延迟、省电。
9. **端侧模型懒加载导致首次提问多等 ~2.8 秒**：
   - [LocalWorker.java](file:///g:/GitHub/mocon/android/app/src/main/java/ai/agentex/mocon/mobile/LocalWorker.java#L203-L225) 直到任务真正执行时才拉起 `llama-server` 加载 GGUF，未利用“进入对话页 / 聚焦输入框”的空档提前后台预热。
10. **端侧小模型承受了过重的系统提示词**：
    - 实测在 Pixel 7 Pro 上发一句 `"Hi"`，Prompt 竟高达 `348–943 tokens`，挤占端侧 0.8B 模型的首字时间与注意力。简单对话与工具编排应分层裁剪 Prompt。

### 3. 跳出感强、打断体验、缺乏适时引导的地方（交互断流）
11. **全应用高达 34 处 `AlertDialog.Builder` 原生系统弹窗**：
    - 包括：6 位配对码输入、手动链接输入、配对确认、重命名任务、工作流选择、AI 运行中追问表单（`answerForm`）、引用原文查看（`Source`）、大表格查看、修改意见提交、记忆删除等——每次触发都像跳回十年前的原生设置页，彻底打断沉浸感。
12. **4 处原生 `PopupMenu` 与裸 `EditText` 表单**：
    - 弹窗内直接塞无边距的原生 `EditText`，且部分弹窗不自动聚焦也不自动拉起对应键盘（如数字键盘）。
13. **“事后报错式”体验，缺少前置适时引导**：
    - 手机既没 AI Core（如 Pixel 7 Pro 只有 `stub_aicore`）也没导 GGUF 时，首页照常显示输入框，等用户辛辛苦苦打完字点发送才报错失败。
14. **空状态与未启用功能页沦为“死胡同”**：
    - `Plans` 与 `Files` 在本地插件未启用时只显示一行报错字，没有任何“为什么不可用 / 点此连接电脑使用 / 在本地开启”的引导闭环。
15. **手势交互缺失**：
    - 缺少边缘右滑打开历史抽屉、子页面边缘跟手返回、下拉刷新列表、长按任务卡片弹出轻量上下文菜单等现代移动端直觉手势。

---

## 三、 Mocon Mobile 3.0 架构与交互重构方案

```mermaid
flowchart TD
    A["App 启动 / 恢复前台"] --> B{"算力与模型就绪检查"}
    B -->|"已连电脑 或 本地模型就绪"| C["主对话舞台 (立即可聊 + 后台预热模型)"]
    B -->|"首次使用 / 无模型且未连电脑"| D["主对话舞台 + 内嵌适时引导卡"]
    D -->|"一键下载轻量模型"| E["页内进度条静默配置 -> 自动就绪"]
    D -->|"连接电脑"| F["半屏连接抽屉 (Wi-Fi 一键敲门 / 扫码 / 6位数字格)"]
    C --> G["流式对话 (SSE 直推 + Choreographer 帧级打字机)"]
    G --> H["内嵌 Typeless 交互卡片 (追问选项 / 代码 / 表格 / 审批)"]
    H -->|"查看详情 / 引用 / 大表"| I["可拖拽圆角半屏面板 (不离开当前对话)"]
```

### 支柱一：零困惑心智（Zero Confusion）
- **统一主导航结构（消灭双首页迷航）**：
  - 方案：采用 **ChatGPT / WorkBuddy 式的“对话主舞台 + 跟手侧滑全功能抽屉”**（或 **固定常驻 4-Tab 底栏 + 点击新建对话平滑上浮全屏对话页，左上角明确显示 `← 返回` 而非抽屉图标**）。绝不允许出现“进了对话页不知道怎么回主界面”的死循环。
- **渐进式信息披露（藏起所有工程黑话）**：
  - 纯文本回复**不显示** `Completed` 与 `> Run details`；仅当真正调用了工具、检索了知识库或产出了文件时，才在消息上方显示一枚极简可展开的**过程胶囊**（如 `已查阅 2 份文档 · 耗时 1.2s ▾`）。
  - 术语全面消费级化：`Home node` → **我的电脑（My Computer）**；`Artifacts` → **文件（Files）**；`Import backup GGUF` → **本地离线模型（Offline Model）**；`Run` → **回复 / 任务**。
- **全量中英双语自适应**：
  - 默认跟随手机系统语言（中文系统全中文 UI，英文系统全英文 UI），并拦截/映射后端错误码为统一语言的友好提示文案。

### 支柱二：极致丝滑、流畅、快（Silky, Fluid & Fast）
- **单 Activity 常驻多页容器（彻底告别 `setContentView` 重建）**：
  - 顶层维护一个常驻 `FrameLayout` 舞台：底部 4-Tab 页面在内存中保活切换（切换耗时 `< 16ms`，保留滚动位置与已加载数据），子页面采用 `220ms` 硬件加速位移动画（`translationX` + `alpha`）压栈/出栈，支持预测性返回手势（Predictive Back）。
- **列表全面迁移至 `RecyclerView + DiffUtil`**：
  - 消息流与任务列表按块级 ViewHolder 复用，流式打字仅局部刷新最后一个 `TextView` Payload，长对话滚动稳守 `120Hz` 满帧。
- **端到端低延迟推理链路**：
  1. **SSE 流式直连**：新增 `/runs/<id>/stream` SSE 订阅（保留轮询仅作断线兜底），Token 生成后 `< 10ms` 抵达 UI。
  2. **输入框聚焦预热（Speculative Warmup）**：当用户在 `On this phone` 模式下点击输入框准备打字时，后台静默拉起 KleidiAI 版 `llama-server` 加载模型，把 `2.8s` 冷启动藏在用户打字的时间里。
  3. **端侧双档 Prompt 路由**：端侧 0.8B/1.5B 模型在无工具意图时走 `< 80 tokens` 的极简对话 System Prompt，配合 `213 tok/s` KleidiAI Prefill，**热态首字延迟（TTFT）直接压进 `300ms` 以内**。

### 支柱三：适时引导、不跳出、不断体验（Timely Guidance, Zero Popups）

> [!IMPORTANT]
> **铁律：业务交互层实现 `0 AlertDialog` 与 `0 原生灰色 PopupMenu`**。所有次级交互必须留在当前视觉上下文内完成。

- **用“页内引导卡”替代“事后报错”**：
  - **无模型引导卡**：当检测到本机既无可用系统模型（如 `stub_aicore`）又未导入离线模型时，在对话空态居中展示一张精致的引导卡：**「开启离线端侧 AI（推荐下载 Qwen 0.8B · 508MB）」** + **「连接到我的电脑」**，并在输入框上方给出温和提示，绝不让用户白打字。
  - **跨端能力平滑接力卡**：当用户在手机本地模式下要求执行电脑专属能力（如深度检索电脑本地库、重度代码任务、定时任务）时，不报错，而是在流内插入一张 **「此任务需要电脑算力/文件 · 一键切到已配对电脑继续」** 的接力卡片，点击后带着刚才输入的草稿无缝重发。
- **用“内嵌 Typeless 交互卡片”替代阻塞表单弹窗**：
  - 当 Agent 进入 `waiting_input` 需要用户确认或补充信息时，直接在对话流底部渲染一张 **内嵌单选/多选/输入卡片**，点选即继续流式生成，不弹模态框。
- **用“统一圆角半屏抽屉（Mocon Bottom Sheet）”替代全部 34 处 `AlertDialog`**：
  - **6 位配对码面板**：底部滑出圆角半屏面板，6 个独立圆角数字格，滑出瞬间自动聚焦并弹出纯数字键盘，输满 6 位自动提交连接（无需再点“确定”）。
  - **引用溯源 / 代码全屏 / 交互表格 / 工作流切换 / 重命名**：全部采用支持手势下拉关闭的半屏/九分屏圆角面板，背景对话微微压暗保留上下文感。

---

## 四、 分阶段落地执行 Checklist

### 已在本轮完成的基座项
- [x] 全新扁平品牌视觉与自适应桌面图标（Android Adaptive Icon + iOS AppIcon + PC Logo）
- [x] 深色 / 浅色 / 跟随系统三态主题引擎（`MobileTheme`）
- [x] 修复 `WindowInsets` 首帧异步跳动（预读并缓存系统栏边距）
- [x] 任务页与文件页顶部展开式圆角搜索胶囊 + 自动拉起输入法 + `220ms` 防抖局部检索
- [x] 连接电脑页重构：局域网自动发现状态胶囊（一键敲门直连）+ 底部拇指热区三胶囊栈
- [x] 底部悬浮输入框集成麦克风语音输入（流式实时上屏 + 权限动态闭环）
- [x] Typeless 富文本卡片首版（代码块卡片、Markdown 表格卡片、提示/引用卡片、清单卡片）
- [x] TTS 朗读前 Markdown / 代码 / 链接 / 符号自然语言清洗（`ReplySpeech.preprocessForSpeech`）
- [x] 交叉编译并集成 **Arm KleidiAI 微内核** `llama-server`（Pixel 7 Pro 实测 Prefill 提速 **3.5×** 至 `213 tok/s`，Decode 提速 **1.9×** 至 `26–28 tok/s`）

---

### Phase 1（P0）：彻底理顺导航心智 & 消灭全部突兀弹窗（不困惑、不跳出）
- [x] **P0-1 单一清晰导航架构**：对话页左上角明确为 `←` 返回 4-Tab 主界面，右上角胶囊保留历史抽屉与新建对话，彻底消除迷航
- [x] **P0-2 通用圆角半屏组件（`MobileSheet`）**：实现支持自适应键盘高度、点击遮罩关闭、滑入动效与自动拉起输入法的统一半屏容器
- [ ] **P0-3 消灭核心路径全部 `AlertDialog`（第一批高频 15 处）**：
  - [x] 6 位配对码分格输入半屏面板（自动弹数字键盘，输满 6 位自动连接）
  - [x] 手动配对链接粘贴/输入半屏面板（自动识别剪贴板 `mocon://pair?` 一键确认）
  - [ ] 工作流 / 模型选择器半屏面板（带图标、简介与当前算力标签）
  - [x] 任务重命名半屏输入面板（自动全选并拉起输入法）
  - [ ] 引用溯源（`Source`）与大表格（`Interactive table`）九分屏预览抽屉
- [x] **P0-4 AI 追问与审批半屏/内嵌化**：将 `waiting_input` 单选/多选/文本输入与计划审批从 `AlertDialog` 迁入统一 `MobileSheet`（结构化多字段表单后续继续迁入）
- [x] **P0-5 对话界面去黑话与降噪**：
  - [x] 纯文本对话隐藏 `Completed` 与无工具/附件回合的 `> Run details`，合并为按需出现的 `过程与附件`
  - [x] 顶部清楚展示当前算力胶囊（`手机离线` / `我的电脑`），点击切换工作区
  - [ ] 收敛 `Tasks` 页右上角 10 项杂乱 `PopupMenu`，合并低频开发者项到 `Me -> 高级`
- [x] **P0-6 核心文案中英双语适配**：主界面、4-Tab 底栏、对话空态、计划/文件引导均已按系统语言自动切换中英文（其余次级设置页持续补齐）

### Phase 2（P1）：适时前置引导 & 跨端不断流接力（不断体验）
- [x] **P1-1 端侧首次无模型前置引导卡**：检测到无本地模型时在空态直接展示「导入离线模型 (GGUF) / 连接到我的电脑」引导卡片
- [x] **P1-2 `Plans` 与 `Files` 空态/未启用引导闭环**：手机离线模式下展示友好卡片说明原因并提供「连接到我的电脑」一键入口，替代原报错文字
- [ ] **P1-3 跨端草稿与任务无缝接力（Handoff）**：本地模型遇到超纲任务或工具缺失时，在回复下方给出「发送至我的电脑继续处理」按钮，保留上下文与附件一键接力。
- [ ] **P1-4 消灭剩余低频 `AlertDialog`（第二批 19 处）**：包括共享文件选择器、联系人字段插入、定时任务重复周期选择器、诊断日志面板等全部迁入 `MoconBottomSheet`。

### Phase 3（P2）：容器常驻化 & 端到端极速流式（丝滑、流畅、快）
- [ ] **P2-1 单 Activity 常驻 Tab 栈与过场动画**：废弃 `screen()` 全量 `setContentView`，实现 4-Tab 视图常驻保活（`0ms` 切换、保留滚动位置）与子页面 `220ms` 丝滑推入/返回过渡。
- [ ] **P2-2 会话与任务列表 `RecyclerView` 化**：引入增量 `DiffUtil` 与内存状态快照缓存，二次打开会话 `0ms` 直出，消除任何全量 `removeAllViews()` 闪烁。
- [ ] **P2-3 SSE 原生流式通道**：端侧/桌面端 `/runs/<id>/stream` 改为 SSE 实时增量事件流，打字机改为 `Choreographer` 垂直同步帧驱动。
- [ ] **P2-4 输入框聚焦预热 & 轻量 Prompt 分级**：点击输入框即后台预热 `llama-server`；端侧纯聊天走精简 System Prompt + KV 前缀复用，将热态首字延迟（TTFT）压至 `< 350ms`。

---

## 五、 最终体验验收红线（Definition of Done）

1. **零困惑测试**：新用户首次安装打开 App，无需任何外部教程，3 秒内知道“我现在是在用手机离线模型还是连着电脑”，未配置模型时不会出现“打完字发送才报错”。
2. **零跳出测试**：在完整走完「配对电脑 → 发起对话 → 切换工作流 → 语音输入 → 回答 AI 追问 → 查看引用与表格 → 重命名/归档任务 → 新建提醒」全链路中，**原生灰色 `AlertDialog` 弹出次数 = 0**。
3. **丝滑度测试**：Pixel 7 Pro（120Hz）下底部 Tab 切换无白屏、无跳动、滚动位置 100% 保留；端侧模型预热后日常短对话首字响应 `< 350ms`，流式打字全程无超过 `100ms` 的顿挫感。
4. **语言一致性测试**：中文系统下 100% 界面与错误提示为自然中文；英文系统下 100% 为自然英文，零中英混排、零裸露工程术语。
