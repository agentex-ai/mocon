# 墨宫（Mocon）× Agentex 整体架构设计：端免费 × Agentex 家庭中心 AI 中枢（零入站端口 IPC + WebRTC）× 六大可验收交付场景

本文定义 **墨宫（Mocon · 永久免费自有端，`mocon` 仓库）** 与 **Agentex（家庭中心 Server 版 AI 中枢，隔壁 `agtx` + `agentex.cc` 仓库）** 向 **「端免费 + 彻底零入站端口（本机 UDS / 具名管道 + 跨端纯出站中继 & WebRTC 打洞）+ Agentex 授权 AI 中枢 + AI-Native OS 核心底座」** 协同演进的整体技术与产品架构。现有边云接口与 Harness 规范见 [边云协同架构](edge-cloud-architecture.md)、[Agent Harness 技术架构](agent-harness-architecture.md) 与 [预制流程的发布与接入](prepared-workflows.md)。

---

## 1. 架构总纲与核心边界定调

墨宫围绕四条清晰的产品与工程铁律构建，彻底消除边界模糊：

1. **双品牌与双仓分工：墨宫 `Mocon` 端免费 + `Agentex` 家庭中心 AI 中枢（Server 版 `:9527` 可授权）→ 演进为 AI-Native OS 核心**：
   - **所有墨宫 `Mocon` 自有客户端永久免费（端免费，`mocon` 仓库 / `mocon.cc`）**：包括 **手机端（Android / iOS）** 与 **桌面端（Windows / macOS）**。单用手机或电脑时，会话与附件保存在本机工作区；配对连上家庭中心后，默认进入共享工作区，换任意已配对设备打开原会话即可接着做。
   - **Server 版即 `Agentex` AI 中枢（隔壁 `agentex-ai/agtx` + `agentex-ai/agentex.cc` 仓库 · 默认彻底零入站端口）**：部署在家庭中心 / NAS / 常开主机 / 模块化参考机上，**本机通信一律采用操作系统内核级 IPC——Unix / Linux / macOS / AI-Native OS 使用 Unix Domain Socket（`unix://<data_dir>/agentex.sock` / `/run/agentex/agentex.sock`，`0600` 权限），Windows 使用 Named Pipe 具名管道（`\\.\pipe\agentex-hub`）；跨设备（手机连家庭中心）不监听任何固定入站 TCP 端口，一律通过 `DarkHubOutboundTunnel` 纯出站中继信令与 WebRTC 动态临时 UDP 打洞直连**。内置 `agtx` 零依赖原生二进制专业能力包引擎（原生 `RapidOCR`、OpenXML `docx`/`xlsx`/`pptx`/`pdf` 提取与署名、`web_search`/`web_fetch`/`deep_research`、`audio`、`imagen`、`security_audit` 及 Capability Commerce Standard 账本），负责托管共享工作区与历史备份、管理墨宫自有端无账号加密配对组网、承载重型沙箱验证与 7×24 长周期任务；商业上结合 **`agtx pro` 设备级激活与无账号离线验签授权凭证（Server License）** 解锁多端共享集群、多并发任务槽、共享业务台账、Pro 专业能力包与跨网中继，并向下接管 Linux 系统服务（`systemd` UDS 套接字激活）与 GPU/NPU/存储 SMART 硬件抽象层，最终演进为 **AI-Native OS 的核心系统服务**。
2. **明确不做对外模型代理网关，直接接入四大类上游推理源**：
   - 墨宫**不做对外 API 代理网关**，不占用 `3425` 等第三方网关端口，不去改写外部编程工具配置文件，也不做第三方网关计费面板。
   - 墨宫在模型层纯粹作为**下游调用方（Model Connector）**，一键探测、实测（核验对话 + 工具回执读取）并直连：
     1. **`CC Switch`**（自动连接本机 `127.0.0.1:15721` 路由端口或读取 `~/.cc-switch` 当前激活供应商）；
     2. **`Magpie`**（直接作为上游连接 `127.0.0.1:3425/v1`，无缝复用用户已配置好的订阅池与故障切换）；
     3. **4 种标准协议 Provider**（`OpenAI Chat Completions`、`OpenAI Responses`、`Anthropic Messages`、`Google Gemini v1beta`，内置协议后缀错配实测诊断）；
     4. **本地与端侧推理框架**（桌面/家庭中枢侧 `Ollama`、`LM Studio`、`vLLM`、`llama.cpp`、`MLX`；手机本机侧 `Apple Intelligence`、`Android AICore (Gemini Nano)` 与备用 `GGUF`）。
3. **严格的领域边界：AI 中枢管共享全局 · 端管端 · 配对与组网只连自有端**：
   - **配对与组网仅限墨宫自有端（手机端 ↔ 桌面端 ↔ 家庭中心 AI 中枢）**；
   - **能力跟着设备走**：手机端独占相机拍照、现场录音与随身推送确认；桌面端独占本地窗口/浏览器授权操作与 `filens` 高保真版式/3D 预览；家庭中心 AI 中枢独占常驻共享库、重型 FFmpeg/CAD/代码隔离沙箱与磁盘阵列管理。跨设备协同由 AI 中枢在同一原会话的检查点上按需把步骤指派或移交给具备对应能力的端。
4. **聚焦六大核心可验收交付场景（OutcomeGate 回读验收）**：
   - 依托 **无特权插件化微内核（`mocon-kernel`）+ 一句话工具调用（Single-String `tool-bridge` 与 `/prepared/` 预制流程包）+ 97.6% 混合工作流记忆召回 + `OutcomeGate` 确定性回读门禁**，围绕官网六大核心任务场景交付**经宿主回读核验、在原会话即可直接打开预览**的真实产物。

---

## 2. 整体五层架构全景图

```mermaid
flowchart TB
    subgraph L5["Layer 5 · 墨宫 Mocon 免费自有客户端 (Free Owned Endpoints · 端管端)"]
        Mobile["📱 Mocon 手机端 (Android / iOS · 免费)<br/>本机/共享工作区切换 · 语音/文字发起 · 现场拍照/录音回传 · 随身确认"]
        Desktop["💻 Mocon 桌面端 (Windows / macOS · 免费)<br/>原会话接力 · filens Office/3D/视频实时预览 · 授权桌面与网页操作"]
        TUI["⌨️ 终端运维壳 (mocon-tui · 免费)<br/>SSH 查看 Agentex 中枢状态 · 单键审批与跨端移交"]
    end

    subgraph L4["Layer 4 · 家庭中心 Server 版：Agentex AI 中枢 (零入站端口 · 本机 UDS/Named Pipe · 跨端出站中继+WebRTC)"]
        Workspace["共享工作区与 3A 检查点中枢<br/>原会话持久化 · Epoch 租约接力 · CAS 大附件分块续传 · 自动历史校验备份"]
        AgtxPacks["agtx 零依赖原生二进制能力包引擎<br/>原生 RapidOCR · OpenXML docx/xlsx/pptx/pdf · deep_research · audio · imagen · security_audit"]
        License["Agentex Pro / Server 离线授权治理<br/>agtx pro 设备授权 + Ed25519 离线凭证 · RBAC · Lease-Detached HITL"]
        Fabric["零入站端口安全织网 (mocon-fabric)<br/>本机 UDS (0600) & Windows 具名管道 · 跨端纯出站中继会合 + WebRTC 动态打洞"]
    end

    subgraph L3["Layer 3 · 三大底层核心优化与无特权插件微内核 (mocon-kernel & mocon-harness)"]
        Bridge["一句话调用与预制流程引擎<br/>Single-String NL tool-bridge (0.8B/2B 高通过率) + /prepared/ SHA-256 锁定流程包"]
        Memory["97.6% 混合工作流记忆与原文行号核验引擎<br/>LongMemEval-s 488/500 混合召回 + 行级 SHA-256 引文锁定"]
        Gate["OutcomeGate 确定性回读验收 + Goal Mode 自愈<br/>生成副本回读校验 · 隔离沙箱测试 · 未达标自动修复 · Lease-Detached HITL"]
        PluginKernel["Cordis 风格四级插件容器<br/>TOML/SKILL.md · Fuel 受控 WASM · 沙箱化进程外 JSON-RPC/MCP · 原生 Rust 插件"]
    end

    subgraph L2["Layer 2 · 六大核心可验收交付场景套件 (Official Deliverable Scenarios)"]
        S1["1. 影像与设计<br/>短片剪辑合成 (MP4) · LUT 调色对比 · 3D 机箱/STEP 建模拆解"]
        S2["2. 编程与网页<br/>三维/交互网页应用打包 · 跨端 Git 补丁沙箱单测与写回"]
        S3["3. 办公、日程与分析<br/>Word 报告/替换/模板 · Excel 汇总与公式回读 · PPTX 原生图表 · ICS 日程 · 报价对比"]
        S4["4. 知识库与共享平台<br/>50+ 离线验收资料库 (跳原文行号) · 跨端持久化共享设备台账"]
        S5["5. 电脑与网页操作<br/>授权窗口/网页操作回执 (URL+文本+截图) · 字幕提取与视频截帧"]
        S6["6. 投资复盘与模拟交易<br/>历史行情对照 · 均线与成本策略回测 · 逐笔模拟订单导出"]
    end

    subgraph L1["Layer 1 · 直连上游推理层 & AI-Native OS 硬件抽象底座"]
        Connectors["四大类上游模型直连器 (不做网关)<br/>① CC Switch (:15721 / ~/.cc-switch)  ② Magpie (:3425)<br/>③ 4 种标准协议 (OpenAI Chat / Responses / Anthropic / Gemini)<br/>④ 本地与端侧框架 (Ollama / LM Studio / vLLM / llama.cpp / MLX / Apple & AICore)"]
        OSHal["AI-Native OS 系统服务与 HAL (mocon-system-hal)<br/>Linux systemd 常驻 · GPU/NPU 加速卡发现 · smartctl 磁盘健康 · 圆柱参考机叠层存储环 & 原子 OTA"]
    end

    Mobile & Desktop & TUI <-->|"本机 UDS/具名管道 · 跨端纯出站中继 + WebRTC 打洞"| Fabric
    Fabric --> Workspace & AgtxPacks & License
    Workspace & AgtxPacks --> Bridge & Memory & Gate --> PluginKernel
    PluginKernel --> S1 & S2 & S3 & S4 & S5 & S6
    PluginKernel -->|"下游直连调用"| Connectors
    OSHal --> Workspace
```

---

## 3. 模型接入层设计：不做网关，直连四大类上游推理源

墨宫彻底剥离“对外 API 代理网关”职能，把模型层收敛为高可靠、带真实工具调用核验的**上游模型连接器（Upstream Model Connectors）**：

| 上游类别 | 接入目标 | 自动发现与实测机制 |
| :--- | :--- | :--- |
| **1. 桌面/本地路由工具直连** | **`CC Switch`**（`farion1231/cc-switch`）<br>**`Magpie`**（`yetone/magpie`） | 自动探测本机 `CC Switch`（默认 `127.0.0.1:15721` 及 `~/.cc-switch` 配置）与 `Magpie`（默认 `127.0.0.1:3425/v1`），一键读取可用模型别名并复用其已配置的订阅故障切换，端口零冲突。 |
| **2. 四种标准协议直连 Provider** | **OpenAI Chat Completions**（`/v1/chat/completions`）<br>**OpenAI Responses**（`/v1/responses`）<br>**Anthropic Messages**（`/v1/messages`）<br>**Google Gemini**（`v1beta`） | 原生实现四套流式与工具调用协议客户端（支持 DeepSeek、智谱、魔搭、OpenAI、Anthropic、Gemini 等）。连接时自动发送示例对话 + 两步工具回执核验；若遇 `404/405` 协议后缀错配（如 Chat vs Responses），自动实测备选协议并给出修复建议。 |
| **3. 家庭中枢 / 桌面本地推理框架** | **Ollama**（`:11434`）、**LM Studio**（`:1234`）、**vLLM**（`:8000`）、**llama.cpp**（`:8080`）、**MLX**（`:8081`） | 30 秒内自动扫描家庭中枢与局域网授权推理节点，实测模型上下文长度、流式首字延迟、视觉输入与**一句话工具调用（`tool-bridge`）**兼容性。 |
| **4. 手机端侧本地推理** | **iOS Apple Intelligence**、**Android AICore (Gemini Nano)**、备用 **本地 GGUF** | 单用手机处于「本机工作区」时，零流量直接调用端侧系统模型完成日常问答与轻量预制流程。 |

> **隐私保护原则**：使用家庭中枢/本机推理框架时，会话与附件全程不出自有设备网；当用户在任务中显式选用云端 Provider 时，可选开启出云敏感凭据脱敏钩子（`SecurityPreEgress`），在云端请求前自动将私钥、口令替换为可逆占位符。

---

## 4. 六大核心交付场景与确定性验收规范（OutcomeGate）

墨宫的核心竞争力不在于“聊了多少句”，而在于**每个场景都能通过插件化工作流 + `OutcomeGate` 回读校验，在原会话里交付可打开、可复查、可跨端接力的成品**：

| 官网核心场景 | 对应工作流插件与底层模块 | 原会话交付成果与预览方式 | `OutcomeGate` 确定性回读验收标准 |
| :--- | :--- | :--- | :--- |
| **1. 影像与设计** | `short-film`、`video-composition`、`lut`、`cad-plate`、`pcb-board`、`filens` 3D 预览器 | ① 照片/视频/声景剪辑合成 `.mp4` 短片；<br>② `.cube` LUT 原色/黑白滑杆调色对比；<br>③ 家庭节点机箱等 `.step`/`.glb` 3D 装配体（支持拆解视图与接口旋转视角）。 | 校验生成 MP4 音视频轨时长与帧解码正常、LUT 采样矩阵数值有效、STEP/GLB 几何装配体非空且尺寸吻合设计参数。 |
| **2. 编程与网页** | `software`、`code-patch`、`code-verification`、`code-writeback` | ① 三维交互网页/小游戏可运行 HTML 与源码 `.zip`；<br>② **跨端协同标杆**：手机发起需求 → PC 读取项目 → AI 中枢生成 Git 补丁并在隔离沙箱跑单测 → 手机拍现场验收卡 → 写回仓库。 | 候选补丁必须在隔离临时沙箱内净环境零冲突应用且单测退出码 `exit_code == 0`；网页产物静态资源与脚本自检通过后才标记完成。 |
| **3. 办公、日程与分析** | `word-report`、`office`、`workbook`、`presentation`、`calendar-event`、`quote`、`research` | ① 可编辑 `.docx`（报告起草、最多 20 项批量文字替换、`{{字段}}` 模板填充）；<br>② 多工作表 `.xlsx`（分组对账、`A1` 区域填值与 `SUM/AVERAGE` 等公式写入）；<br>③ 高对比编辑风 `.pptx`（带原生可编辑图表与演讲备注）；<br>④ `.ics` 日程与按料号对齐的报价对比表。 | **强制回读副本**：宿主重新打开生成的 `.docx`/`.xlsx`/`.pptx` 校验全部替换项、占位符、单元格数值与公式（拦截循环引用与范围重叠），确认含要求表格/图表后才允许交付。 |
| **4. 知识库与共享平台** | `knowledge`、`library-site`、`wiki`（Kiwix ZIM）、`interactive-table` | ① 50+ 份设备验收资料汇成离线可搜索知识库，命中结果一键跳到原文精确行号；<br>② 共享设备台账应用（`.zip` 挂载即用，多浏览器/多设备持久化录入、筛选并跨重启保留）。 | 严格核验每条引文的源文件 SHA-256 摘要与起止行号/页码/单元格坐标（`strict-cited-artifact`）；共享台账写入后执行回读一致性校验。 |
| **5. 电脑与网页操作** | `web-action`、`web-capture`、`window-action`、`local-video`、`media-transcription` | ① 经授权桌面窗口或浏览器网页的一句话操作回执包（记录操作前后 URL、核对文本与实拍 `.webp`/`.png` 截图）；<br>② 视频内嵌或语音识别提取 `.srt`/`.vtt` 字幕及指定秒数高清截帧。 | 校验回执中目标 URL 状态正常、页面预期文本命中且截图文件完整生成；校验字幕时间轴合法且截帧尺寸非空。 |
| **6. 投资复盘与模拟交易** | `investment-review`、`table-analysis` | 历史行情曲线对照、均线窗口与持仓成本动态回测面板、导出逐笔模拟成交订单（Paper Orders CSV/JSON）。 | 确定性复算区间净值、最大回撤与逐笔成交均价对账一致，并在内核钩子层物理锁定为模拟订单（禁止未授权实盘调用）。 |

---

## 5. 墨宫 `Mocon` 端免费 × `Agentex` 家庭中心 Server 版（零入站端口 AI 中枢）× AI-Native OS 演进路线

### 5.1 双仓协同与零入站端口通信矩阵

| 仓库 / 通道 | 角色定位 | 通信与安全边界 |
| :--- | :--- | :--- |
| **`mocon`（墨宫 · `mocon.cc`）** | **永久免费自有客户端（端免费）** | Android / iOS / Windows / macOS 自有端；本机桌面端 WebView/托盘/TUI/CLI 直接通过 **UDS / Windows 具名管道** 访问本机服务，0 本地 TCP 端口暴露。 |
| **`agtx` + `agentex.cc`（`Agentex`）** | **家庭中心 Server 版（AI 中枢 · 可授权）与 `agentex.cc` 根路径转发/分发面** | Unix 监听 `unix://<data_dir>/agentex.sock`（`0600`），Windows 监听 `\\.\pipe\agentex-hub`；跨设备走**带内部密码/HMAC 鉴权的自建盲中继（`wss://relay.agentex.cc`）+ 自建 `coturn`（`turn:turn.agentex.cc:3478`，支持 `use-auth-secret` 与 `lt-cred-mech`）WebRTC 打洞**；主域名根路径无 `/s/` 前缀直接分配中枢专属可轮换公网转发地址 `https://agentex.cc/{16B-Base58}`（含 `/e2ee`、`/rpc`、`/pair`）与 `share-front` 字节级对齐的分发地址 `https://agentex.cc/{16B-Base58}/{8B-Base58}#p=...`（密码仅留 `#p=` 片段，中枢恒定时间验密 + CRC32 区间读）；同时支持**用户自有域名绑定**（Cloudflare for SaaS，非 301/302 跳转，用户无需部署代码仅配 1 条 `CNAME → cname.agentex.cc`，即可用 `https://hub.yourdomain.com/{e2ee,rpc,8B-ShareId}` 直达），平台 API 与能力包仓库按二级域名（`api.agentex.cc` / `pkg.agentex.cc`）物理隔离。 |

### 5.2 免费端与授权 `Agentex` Server 版（AI 中枢）职责与商业分层

| 维度 | 墨宫 `Mocon` 免费端（手机 App / Windows / macOS 桌面端） | `Agentex` Server 版 · 基础体验（未授权） | `Agentex` Server 版 · Pro / 正式授权（家庭与工作室 AI 中枢） |
| :--- | :--- | :--- | :--- |
| **定位与费用** | **永久免费（\$0）**，开源透明，零账号注册门槛 | 装在家庭 NAS / 常开主机上的基础 AI 中枢 + 内置首波 `agtx` 原生能力包 | **按家庭中枢 / 工作室节点通过 `agtx pro` 或离线 Ed25519 授权码激活** |
| **工作区与跨端接力** | 完整本机工作区（UDS/具名管道零端口）；可配对接入 `Agentex` 家庭 AI 中枢参与 3A 接力、拍照/录音采集与成果预览 | 支持基础双端配对体验与单活跃共享任务槽 | **完整多端共享工作区**（手机 + 多台 PC/Mac + `Agentex` 无缝接力）、多并发任务槽、故障超时自动接管与自动历史校验备份 |
| **跨设备零入站端口组网** | 本机 UDS / 具名管道；跨端 6 位会合短码、同伴敲门与 WebRTC P2P 直连 | 基础纯出站会合信令 + 同局域网 WebRTC ICE `host` 直连打洞 | **高速全球 `DarkHubOutboundTunnel` 纯出站多路复用中继 + WebRTC TURN 异地穿透加速**，零路由器端口映射、零防火墙入站放行 |
| **六大场景与专业能力包** | 本机轻量办公/资料检索/对话全部可用 | 单人基础工作流与内置 OpenXML/检索能力包执行 | 解锁**常驻多成员共享业务台账**、`Agentex Pro` 专业能力包分发、7×24 定时无人值守任务、重型沙箱批处理、防篡改审计导出与 `ChaCha20-Poly1305` 加密全库灾备 |

### 5.2 向 AI-Native OS 核心演进的四阶段路线图

1. **阶段一 · 彻底零入站端口跨端协同底座与六大场景闭环（当前基线）**：
   - 本机全链路切换至 **Unix Domain Socket (`unix://...`) 与 Windows Named Pipe (`\\.\pipe\agentex-hub`)**，跨设备（免费手机端 / 桌面端 ↔ `Agentex` 家庭中心）全走 **纯出站会合中继 + WebRTC 动态打洞**，实现 6 位短码/同伴敲门免扫码配对与原会话跨端接管，0 固定 TCP 端口暴露；
   - 完成 **`CC Switch`、`Magpie`、4 种标准协议与本地推理框架** 一键直连与工具调用实测；
   - 六大官方场景全部接入 `OutcomeGate` 确定性回读验收与一句话预制流程包（`/prepared/`）。
2. **阶段二 · 全插件微内核生态与预制流程开放**：
   - 将六大场景下的 59+ 个工作流组件标准化运行在无特权微内核（`mocon-kernel`）之上，支持 `SKILL.md` / 预制流程 ZIP（SHA-256 锁定与 32 版本秒级回滚）、Fuel 受控 WASM 组件以及沙箱化进程外 MCP / JSON-RPC 插件；
   - 提供 Rust / Python / TypeScript / Go 插件工具链与独立回放评测套件（`prepare.py` / `mocon-plugin`）。
3. **阶段三 · 家庭与工作室 AI 中枢商业化（Server 版正式授权）**：
   - 上线无账号 `Ed25519` 离线签名 Server 授权凭证体系、多成员共享台账与 RBAC 分级审批（含手机推送与飞书/Slack/Telegram 签名回调审批）、以及跨网零入站反向中继服务。
4. **阶段四 · `Agentex` 下沉为 AI-Native OS 核心系统服务与参考硬件底座**：
   - `Agentex` AI 中枢直接作为家庭中心操作系统的核心 `systemd` 系统守护进程常驻（通过 `/run/agentex/agentex.sock` UDS 套接字激活，零网络入站端口暴露），结合 `agtx` 零依赖原生二进制能力包与 `mocon-system-hal` 原生纳管 **GPU / NPU（AMD XDNA、Intel AI Boost、Rockchip RKNN、Apple ANE）算力调度、NVMe/SATA 磁盘 `smartctl` 健康预警、系统级原子 SHA-256 OTA 状态回滚**；
   - 深度适配 **家庭节点参考硬件**（136×96×37 mm 桌面家庭节点与模块化圆柱形算力底座 OLED 状态屏 + 可热拔插叠层存储环），同时向 Mini-PC 与 NAS 厂商输出预装 `Agentex` AI-Native OS 中枢镜像。
