<div align="center">
  <p>
    <picture>
      <source media="(max-width: 600px)" srcset="docs/media/mocon-cover-mobile-zh-CN.webp">
      <img src="docs/media/mocon-cover-zh-CN.webp" width="860" alt="Mocon，本地优先的跨设备 Agent。随时继续、随地访问、跨设备接管。">
    </picture>
  </p>
  <p><strong>Mocon 全球首推 · 本地优先的边云协同 Agent</strong></p>
  <p><strong>正在开发中</strong></p>
  <p>Mocon 是一款会话数据由你掌管的 AI 助手。单用手机时，会话保存在手机上。配对后默认使用共享工作区，其中的会话和附件保存在你指定的家庭节点上。</p>
  <p>
    <a href="#快速开始"><strong>快速开始</strong></a> ·
    <a href="#使用演示">使用演示</a> ·
    <a href="#一句话调用工具">一句话调用工具</a> ·
    <a href="#记忆召回率">记忆召回率</a> ·
    <a href="#隐私与安全">隐私与安全</a> ·
    <a href="#3a-边云协同设计">3A 边云协同设计</a>
  </p>
  <p><sub>简体中文 · <a href="README.en.md">English</a> · <a href="https://mocon.cc/">官网与演示</a> · <a href="https://github.com/agentex-ai/mocon/releases">发布版本</a> · <a href="LICENSE">MIT</a></sub></p>
</div>

## 使用演示

### 跨设备协同演示

**手机发起 → PC 读取项目 → Server 生成并验证补丁 → 手机拍摄验收卡 → 家庭节点续跑。** 每次接管沿用同一任务的检查点，补丁、测试报告和照片都可以在手机的原会话中打开。 [在官网播放](https://mocon.cc/#handoff-demo) · [录屏文件](docs/media/mocon-handoff-demo.mp4?raw=true) · [协同验收脚本](examples/edge/check-collaboration.py)

<p align="center">
  <a href="docs/media/mocon-handoff-demo.mp4?raw=true">
    <img src="docs/media/mocon-handoff-demo.webp" width="320" alt="在 Android 上选择 PC 接管原任务，再交给 Server 执行。">
  </a>
</p>

演示使用 Android 模拟器、测试模型和模拟摄像头画面。

### PC 端演示

在桌面端把三条群消息整理成一份待办清单，并标出需要确认的截止时间。演示使用示例回复。

<p align="center">
  <img src="docs/media/mocon-demo.gif" width="760" alt="Mocon 桌面端把三条群消息整理为待办清单，并标记待确认的时间。">
</p>

### 手机端演示

从任务历史打开会话，预览生成的评审清单，用曲别针查看附件和工作流，再在原会话里追问。演示在 Android 模拟器上使用测试模型录制。 [播放录屏](docs/media/mocon-android-demo.mp4?raw=true) · [查看界面截图](docs/media/mocon-android-screens.webp)

<p align="center">
  <a href="docs/media/mocon-android-demo.mp4?raw=true">
    <img src="docs/media/mocon-android-demo.gif" width="320" alt="Mocon Android 从任务历史打开会话，预览评审清单，并在同一会话里继续提问。">
  </a>
</p>

## 一句话调用工具

MCP 工具可以给模型暴露一个字符串参数，由工具端解析并校验实际参数。`tool-bridge` 示例把「搜索验收期限，最多5条」还原成查询词、语言和条数，再通过 Mocon 授权调用原工具。 [MCP 参数配置](docs/plugin-spec.md#mcp-工具) · [桥接示例](examples/tool-bridge/SKILL.md)

在 20 条各带一轮历史查询的中文仓储用例中，比较多字段和一句话调用的最终通过率。选对工具且全部业务条件正确才算通过。

<p align="center">
  <img src="docs/media/tool-call-pass-rate-zh-CN.webp" width="860" alt="最终通过率。Qwen3.5-0.8B 从多字段的 35% 提高到一句话的 75%，Qwen3.5-2B 从 65% 提高到 90%。">
</p>

0.8B 触发重试的任务从 **3 条降到 0 条**。 [评测方法与复跑](docs/tool-argument-bench.md)

## 记忆召回率

LongMemEval-s 全部 500 题中，Mocon 混合召回的前五条结果命中 **488 题（97.6%）**，MemPalace 公开的会话原文语义检索成绩为 **483 题（96.6%）**。前五条包含任一标注会话即计为命中。 [Mocon 逐题数据](site/public/benchmarks/longmemeval.json) · [复跑说明](docs/guide.md#longmemeval-会话召回评测) · [MemPalace 官方评测](https://github.com/MemPalace/mempalace/blob/v3.12.0/README.md#benchmarks)

<p align="center">
  <img src="docs/media/memory-recall-zh-CN.webp" width="860" alt="LongMemEval-s 500 题的 Top 5 会话命中率。Mocon 97.6%，MemPalace 96.6%。">
</p>

## 隐私与安全

- **会话由你的设备保管。** 本机工作区的任务历史、附件、产物和检查点保存在发起任务的设备。共享工作区由你指定的电脑、NAS 或服务器托管。手机可以随时切回本机工作区，两处的记录各自保留。家庭节点可指定数据目录并创建本地备份。 [备份和恢复](docs/guide.md#备份和恢复)
- **推理由你选择。** 可用本机 Ollama 处理资料。选用云端模型时，请求内容和模型读取到的附件内容会交给所配置的服务处理。 [连接模型](docs/guide.md#连接模型)
- **设备连接经你授权。** 扫描一次性邀请后，每台设备都有独立凭据。异地经已有组网或中继访问时，连接仍由 Mocon 验证和加密。 [设备连接](docs/edge-api.md)

## 快速开始

安装 Rust 和平台构建工具后，在仓库根目录启动桌面端。 [构建环境](docs/guide.md#从源码启动)

```sh
cargo run --locked -p mocon
```

打开「插件市场 → 模型接入」，连接本机 Ollama 或云端模型，然后在输入框选择模型。已有模型服务也可以通过「模型路由」配置。 [连接模型](docs/guide.md#连接模型)

在电脑侧栏打开 **连接设备**。首次邀请时点 **开启共享并生成邀请**，手机可以直接扫码，另一台电脑可以从同一页签点 **粘贴加入**。配对后，Mocon 自动重连，优先走局域网，外出时使用可用的异地入口。 [Android 构建](android/README.md#构建调试-apk) · [iPhone 构建](ios/README.md#构建) · [设备连接](docs/edge-api.md)

手机可以直接开始本机对话和工具任务，会话与结果保存在手机上。兼容的 iPhone 默认用 Apple Intelligence，兼容的 Android 默认用 AICore 的 Gemini Nano。系统模型暂不可用时，可手动导入备用 GGUF。想用其他设备的资源或接力时，在任务页切换到共享工作区。两端的系统推理均待真机验收。 [Android 本机工作区](android/README.md#在手机上开始) · [iPhone 原型](ios/README.md)

Server 可以运行 `mocon --connect` 托管共享工作区。AI Box 是提供模型和算力服务的一类 Server，可以通过模型接口接入，也可以运行 `mocon --worker` 加入已有工作区。 [执行节点配置](docs/edge-api.md#跨设备接管) · [节点与部署](docs/edge-cloud-architecture.md#节点与部署)

在桌面发起任务后，可在原会话里点 **交给设备**，并查看接管设备的进度。 [跨设备接管](docs/edge-api.md#跨设备接管)

在电脑上选择接收设备和文件即可共享。家庭节点用 **连接设备 → 共享文件**，已加入的电脑用 **共享工作区 → 共享本机文件**。对方可把文件加到任务中，后续接管设备也能读取这份附件。 [文件共享](docs/edge-api.md#从配对设备取用文件)

手机也可从系统文件选择器添加本机文本和照片。提交后，附件随会话保存，并可由其他设备接管处理。 [手机附件](docs/edge-api.md#分块续传)

需要现场资料时，可以在桌面点 **请手机拍照** 或 **请手机录音**，也可以用 **手机采集授权** 让 Agent 在本次运行中向指定手机请求一次采集。手机确认发送后，照片或本地转录的文字进入原运行。 [Android 拍照](android/README.md#响应拍照请求) · [iPhone 拍照与验收状态](ios/README.md#响应拍照请求) · [Android 录音](android/README.md#响应录音请求)

## 当前能力

- **处理文件和表格。** 用工作流按料号比较两份报价、汇总表格或核对两份清单，结果可以回查原文。 [对比报价](docs/guide.md#对比报价) · [本地资料检索和表格计算](docs/guide.md#本地资料检索和表格计算)
- **检索和核对资料。** 查询已授权的本地附件、离线 Wiki 和公开网页，在回复中引用核对过的段落。 [离线 Wiki](docs/edge-api.md#离线-wiki-检索) · [网页检索](docs/guide.md#网页检索和深度分析)
- **生成代码补丁。** 为选定的 Git 提交和文件生成候选补丁，宿主检查能否应用后把补丁保存到会话。 [代码补丁](docs/guide.md#代码补丁)
- **恢复中断的任务。** 「继续运行」沿用同一个任务已保存的进度和剩余预算。 [文件和任务记录](docs/guide.md#文件和任务记录)

## 3A 边云协同设计

已配对的执行节点可以从同一检查点接管任务。Android 支持前台执行、拍照、录音和 WebRTC 直连。桌面默认启用 WebRTC。iOS 原型包含扫码、会话、本机接管和交给配对设备，构建已启用 WebRTC，待 Xcode 和真机验收。 [手机录音请求](docs/edge-api.md#手机录音请求) · [iOS 原型](ios/README.md) · [WebRTC 直连](docs/edge-api.md#可选-webrtc-直连)

- **Anytime · 随时继续。** 任务中断后从家庭节点保存的检查点续跑，保留已完成的步骤与产物。
- **Anywhere · 随地访问。** 从家里或外出时都可查看同一会话。配对设备可经局域网、公网 HTTPS 入口、已有组网或 Mocon 中继连接。 [跨网接入设计](docs/edge-cloud-architecture.md#跨网接入设计)
- **Any Device · 跨设备接管。** 在共享工作区从手机发起任务，用 Server 上的授权文件和工具，需要时让 AI Box 参与推理。切回手机时，进度和产物仍在原会话里。

本地小模型负责编排和工具调用。复杂任务可检索离线 Wiki 与公网资料，也可按需调用私有或经授权的外部大模型。用户自己的家庭节点保存共享会话、管理执行权。 [完整架构方案](docs/edge-cloud-architecture.md)

从桌面输入框的 **资料与模型** 选公开网页或离线 Wiki，也可以在选好来源后再选协作模型。管理员也可给配对手机开放一个模型，供手机按任务选择。本机模型负责检索，宿主核对摘录后把本次问题和摘录交给所选模型作答。已核对的原文和答复留在同一运行。 [仅检索](docs/edge-api.md#仅检索) · [协作模型](docs/edge-api.md#协作模型)

<p align="center">
  <picture>
    <source media="(max-width: 600px)" srcset="docs/media/edge-cloud-architecture-mobile-zh-CN.webp">
    <img src="docs/media/edge-cloud-architecture-zh-CN.webp" width="860" alt="手机、资源型 Server 和 AI Box 可在家庭节点的共享工作区接管任务。内置 HTTPS 入口涵盖局域网、公网 IP（含 IPv6）和域名。设备也可经 Mocon 信令与中继连接。可选连接适配器复用已有组网和转发。">
  </picture>
</p>

## 部署与开发

### 边缘服务

桌面端和边缘服务共用 Rust 执行核心、模型路由和任务存储。配置 `edge.toml` 后，可通过 HTTP 提交、取消和续跑任务，通过 SSE 查看运行进度。 [配置与接口](docs/edge-api.md)

```sh
cargo run --locked -p mocon -- --edge
```

模型网关也可以独立运行，提供 OpenAI 兼容转发和模型后备路由。 [独立模型代理](docs/guide.md#独立模型代理)

### 统一守护进程、零入站 IPC 与插件控制面

可启动融合零入站端口本机 IPC（Unix Domain Socket / Windows 具名管道）、跨端纯出站中继会合与 WebRTC 打洞、异构算力探测、四级插件微内核（`mocon-kernel`）与 `OutcomeGate` 验收引擎的统一守护进程，并通过 `mocon-desktop-tray` 原生系统托盘或 `mocon-tui` 终端驾驶舱连接。 [Mocon × Agentex 整体架构](docs/byoc-architecture.md)

```sh
cargo run --locked -p mocon -- --byoc-daemon
cargo run --locked -p mocon -- --byoc-status
cargo run --locked -p mocon -- --byoc-plugin catalog
cargo run --locked -p mocon-desktop-tray
cargo run --locked -p mocon-tui -- pair-code
cargo run --locked -p mocon-tui -- join 482-915
cargo run --locked -p mocon-tui -- watch
```

### 开发与验证

```sh
cargo test --locked --workspace
cargo build --locked --release --workspace
```

<details>
<summary>仓库结构与文档</summary>

- [crates/mocon](crates/mocon) 包含桌面端、边缘 API 和任务运行时。 [Agent Harness 架构](docs/agent-harness-architecture.md)
- [crates/mocon-daemon](crates/mocon-daemon) 及 `mocon-*` 模块群提供统一守护进程、零入站安全织网（`mocon-fabric`）、无特权插件微内核（`mocon-kernel`）、`OutcomeGate` / `Goal Mode` 引擎（`mocon-harness`）、四级插件市场（`mocon-plugin-market`）、硬件抽象层（`mocon-system-hal`）、桌面托盘（`mocon-desktop-tray`）与终端壳（`mocon-tui`）。 [整体架构设计](docs/byoc-architecture.md)
- [crates/model-gateway](crates/model-gateway) 负责模型别名、能力匹配和后备路由。
- [android](android) 与 [ios](ios) 提供移动端客户端与系统模型/采集原型。 [Android 构建说明](android/README.md) · [iOS 构建说明](ios/README.md)
- [plugins](plugins)、[prepared](prepared) 和 [examples](examples) 提供工具、预制流程包、工作流和模型接入示例。 [插件规范](docs/plugin-spec.md) · [预制流程说明](docs/prepared-workflows.md)
- [docs](docs) 收录使用指南、接口规范、评测复跑与架构文档。 [使用指南](docs/guide.md)
- [site](site) 包含中英文官网和部署说明。 [站点部署](site/README.md)

</details>
