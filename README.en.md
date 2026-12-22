<div align="center">
  <p>
    <picture>
      <source media="(max-width: 600px)" srcset="docs/media/mocon-cover-mobile-en.webp">
      <img src="docs/media/mocon-cover-en.webp" width="860" alt="Mocon, a local-first agent across devices. Anytime, Anywhere, Any Device.">
    </picture>
  </p>
  <p><strong>Mocon World Premiere · A Local-First Edge–Cloud Agent</strong></p>
  <p><strong>Work in progress</strong></p>
  <p>Mocon is an AI assistant that stores conversations on your devices. Use it on your phone alone and your conversations are saved there. After pairing, Mocon opens the shared workspace by default, and your chosen host stores its conversations and attachments.</p>
  <p>
    <a href="#quick-start"><strong>Quick start</strong></a> ·
    <a href="#demos">Demos</a> ·
    <a href="#one-sentence-tool-calls">One-sentence tool calls</a> ·
    <a href="#memory-recall">Memory recall</a> ·
    <a href="#privacy-and-security">Privacy and security</a> ·
    <a href="#3a-edge-cloud-design">3A edge-cloud design</a>
  </p>
  <p><sub><a href="README.md">简体中文</a> · English · <a href="https://mocon.cc/en/">Website and demo</a> · <a href="https://github.com/agentex-ai/mocon/releases">Releases</a> · <a href="LICENSE">MIT</a></sub></p>
</div>

## Demos

### Cross-device handoff

**Start on the phone → read project files on PC → generate and test the patch on a server → photograph the acceptance card → resume on the home node.** Each device takes over from the saved checkpoint. The patch, test report, and photo are available in the original conversation on the phone. [Watch on the website](https://mocon.cc/en/#handoff-demo) · [Recording file](docs/media/mocon-handoff-demo.mp4?raw=true) · [Collaboration test](examples/edge/check-collaboration.py)

<p align="center">
  <a href="docs/media/mocon-handoff-demo.mp4?raw=true">
    <img src="docs/media/mocon-handoff-demo.webp" width="320" alt="The Android device chooser hands the same task to a PC and then to a server.">
  </a>
</p>

Recorded in an Android emulator with a test model and a simulated camera feed.

### Desktop demo

Turn three group chat messages into a to-do list and flag the deadline that needs confirming. The demo uses a sample response.

<p align="center">
  <img src="docs/media/mocon-demo.gif" width="760" alt="Mocon on desktop turns three group chat messages into a to-do list and flags an unconfirmed deadline.">
</p>

### Android demo

Open a task from history, preview its review checklist, use the paperclip to see attachments and workflows, then follow up in the same conversation. Recorded on an Android emulator with a test model. [Play the recording](docs/media/mocon-android-demo.mp4?raw=true) · [View screenshots](docs/media/mocon-android-screens.webp)

<p align="center">
  <a href="docs/media/mocon-android-demo.mp4?raw=true">
    <img src="docs/media/mocon-android-demo.gif" width="320" alt="Mocon on Android opens a task from history, previews a review checklist, and sends a follow-up in the same conversation.">
  </a>
</p>

## One-sentence tool calls

An MCP tool can expose a single string argument for the model to fill. The tool parses the sentence and validates the resulting arguments. The `tool-bridge` example parses the Chinese command `搜索验收期限，最多5条` (“Search for the acceptance deadline, up to five results”) into a query, locale, and result limit. Mocon checks the permission grant before calling the original tool. [MCP argument configuration (Chinese)](docs/plugin-spec.md#mcp-工具) · [Tool bridge example (Chinese)](examples/tool-bridge/SKILL.md)

The benchmark compared final pass rates on 20 Chinese-language warehouse queries, each preceded by a completed query. A pass required selecting the correct tool and getting every query condition right.

<p align="center">
  <img src="docs/media/tool-call-pass-rate-en.webp" width="860" alt="Final pass rates. Qwen3.5-0.8B went from 35% with separate fields to 75% with one sentence. Qwen3.5-2B went from 65% to 90%.">
</p>

With 0.8B, queries that needed a retry fell **from 3 to 0**. [Benchmark and reproduction steps (Chinese)](docs/tool-argument-bench.md)

## Memory recall

On all 500 LongMemEval-s questions, Mocon’s hybrid search scored **488 hits (97.6%)**. MemPalace’s published raw semantic search scored **483 hits (96.6%)**. A hit means the top five results include any labeled session. [Mocon per-question data](site/public/benchmarks/longmemeval.json) · [Reproduction steps (Chinese)](docs/guide.md#longmemeval-会话召回评测) · [MemPalace benchmark](https://github.com/MemPalace/mempalace/blob/v3.12.0/README.md#benchmarks)

<p align="center">
  <img src="docs/media/memory-recall-en.webp" width="860" alt="Top-five session hit rate on 500 LongMemEval-s questions. Mocon 97.6%, MemPalace 96.6%.">
</p>

## Privacy and security

- **Your devices store your conversations.** A local workspace saves history, attachments, outputs, and checkpoints on that device. Your own computer, NAS, or server can host a shared workspace. You can switch back to the workspace on your phone, and each workspace keeps its own history. You can set the host’s data directory and make local backups. [Backup and restore (Chinese)](docs/guide.md#备份和恢复)
- **Your choice of model.** Use local Ollama to process files on your device. If you choose a cloud model, the configured provider processes the request and any attachment content the model reads. [Model configuration (Chinese)](docs/guide.md#连接模型)
- **Authorized device access.** Pair with a single-use invitation and get a credential for each device. Mocon verifies and encrypts connections over your local network, an existing mesh VPN, or a relay. [Device connection (Chinese)](docs/edge-api.md)

## Quick start

Install Rust and the build tools for your platform, then start the desktop app from the repository root. [Build prerequisites (Chinese)](docs/guide.md#从源码启动)

```sh
cargo run --locked -p mocon
```

Connect local Ollama or a cloud provider through the plugin marketplace, then select the model when composing a task. To connect an existing model service, edit the model routes. [Model configuration (Chinese)](docs/guide.md#连接模型)

Open **Connect devices (连接设备)** in the desktop sidebar. Select **Enable sharing and create an invitation (开启共享并生成邀请)** the first time. Scan the QR code in Mocon on your phone, or open the same tab on another computer and select **Paste to join (粘贴加入)**. Mocon reconnects automatically, preferring the local network and using an available remote route when you're away. [Android build (Chinese)](android/README.md#构建调试-apk) · [iPhone build (Chinese)](ios/README.md#构建) · [Device connection (Chinese)](docs/edge-api.md)

Start conversations and run tools directly on your phone. Your phone keeps its own sessions and results. Compatible iPhones default to Apple Intelligence, and compatible Android phones default to Gemini Nano through AICore. You can import a backup GGUF when the system model is unavailable. Switch to the shared workspace from the task list when you want to use another device's resources or hand off a task. System inference on both platforms awaits device testing. [Android workspace (Chinese)](android/README.md#在手机上开始) · [iPhone prototype (Chinese)](ios/README.md)

A Server can host a shared workspace with `mocon --connect`. An AI Box is a type of Server that serves models and compute. It can connect through a model endpoint or join the workspace with `mocon --worker`. [Worker setup (Chinese)](docs/edge-api.md#跨设备接管) · [Deployment roles (Chinese)](docs/edge-cloud-architecture.md#节点与部署)

Start a task on the desktop, then choose **Hand off to a device (交给设备)** and follow its progress in the same conversation. [Task handoff (Chinese)](docs/edge-api.md#跨设备接管)

To share a file, select a paired device and choose the file. On the home node, open **Connect devices → Share files (连接设备 → 共享文件)**. On a joined computer, open **Shared workspace → Share local files (共享工作区 → 共享本机文件)**. The recipient can attach the file to a task, and devices that take over the task can read the saved copy. [File sharing (Chinese)](docs/edge-api.md#从配对设备取用文件)

On your phone, use the system file picker to attach local text files and photos. The home node saves them with the task so another device can take over. [Phone attachments (Chinese)](docs/edge-api.md#分块续传)

Request a photo or recording from the desktop, or use **Phone capture permission (手机采集授权)** to let the agent ask a selected phone once during the run. Confirm on the phone to add the photo or locally transcribed audio to the original run. [Android photos (Chinese)](android/README.md#响应拍照请求) · [iPhone photo setup and status (Chinese)](ios/README.md#响应拍照请求) · [Android recording (Chinese)](android/README.md#响应录音请求)

## What you can do today

- **Work with files and tables.** Compare supplier quotes by part number, summarize tables, or reconcile two lists. Open the sources directly from the results. [Quote comparison (Chinese)](docs/guide.md#对比报价) · [Local search and table analysis (Chinese)](docs/guide.md#本地资料检索和表格计算)
- **Find and check evidence.** Search authorized local attachments, offline wiki collections, and public web pages, then cite passages you can verify. [Offline wiki (Chinese)](docs/edge-api.md#离线-wiki-检索) · [Web retrieval (Chinese)](docs/guide.md#网页检索和深度分析)
- **Generate code patches.** Propose a patch for selected files at a pinned Git commit. Mocon checks that it applies and saves it with the conversation. [Code patches (Chinese)](docs/guide.md#代码补丁)
- **Resume interrupted tasks.** Continue the same run using its saved progress and remaining budget. [Files and task history (Chinese)](docs/guide.md#文件和任务记录)

## 3A edge-cloud design

Paired execution nodes can take over a task from the same saved checkpoint. Android supports foreground execution, photo and audio requests, and WebRTC direct connections. Desktop builds enable WebRTC by default. The iOS prototype includes QR pairing, shared sessions, on-device execution, and handoff to paired devices. Its build script enables WebRTC. Xcode and device verification are pending. [Phone audio requests (Chinese)](docs/edge-api.md#手机录音请求) · [iOS prototype (Chinese)](ios/README.md) · [WebRTC setup (Chinese)](docs/edge-api.md#可选-webrtc-直连)

- **Anytime.** Resume an interrupted task from a saved checkpoint on your home node, with completed steps and artifacts intact.
- **Anywhere.** Open the same session at home or while away. Paired devices can connect over LAN, through a public HTTPS endpoint or an existing private network, or through a Mocon relay. [Remote access design (Chinese)](docs/edge-cloud-architecture.md#跨网接入设计)
- **Any Device.** Start a task on your phone in the shared workspace, use authorized files and tools on a Server, and bring in an AI Box for inference when needed. The original session still shows the progress and artifacts.

A small local model plans and calls tools. Complex tasks can retrieve information from an offline wiki or the web, or call a private or authorized external model. Your own home node stores shared sessions and coordinates handoff. [Full architecture design (Chinese)](docs/edge-cloud-architecture.md)

In the desktop composer, open **Sources and models (资料与模型)** to choose public web pages or an offline wiki. You can then select a specialist model to answer the current question using verified excerpts. A home-node administrator can also enable one specialist for paired phones to choose for a task. The local model handles retrieval, and the verified sources and answer stay in the same run. [Retrieval (Chinese)](docs/edge-api.md#仅检索) · [Model consultation (Chinese)](docs/edge-api.md#协作模型)

<p align="center">
  <picture>
    <source media="(max-width: 600px)" srcset="docs/media/edge-cloud-architecture-mobile-en.webp">
    <img src="docs/media/edge-cloud-architecture-en.webp" width="860" alt="A phone, resource server, and AI Box can hand off tasks in the home node's shared workspace. Built-in HTTPS covers LAN, public IP addresses including IPv6, and domain names. Devices can also use Mocon signaling and relays. Optional connection adapters reuse existing networks and forwarding services.">
  </picture>
</p>

## Deployment and development

### Edge service

The desktop app and edge service share the Rust runtime, model routing, and task storage. Configure `edge.toml` to submit, cancel, and resume tasks over HTTP, and follow progress over SSE. [Setup and API (Chinese)](docs/edge-api.md)

```sh
cargo run --locked -p mocon -- --edge
```

The model gateway can also run on its own as an OpenAI-compatible proxy with fallback routing. [Standalone gateway setup (Chinese)](docs/guide.md#独立模型代理)

### Unified daemon, zero-inbound IPC & plugin control plane

Start the unified daemon that combines zero-inbound local IPC (Unix Domain Socket / Windows Named Pipe), outbound relay rendezvous with WebRTC hole punching, heterogeneous compute discovery, the four-tier plugin microkernel (`mocon-kernel`), and the `OutcomeGate` verification engine. Connect with the native system tray (`mocon-desktop-tray`) or terminal cockpit (`mocon-tui`). [Mocon × Agentex architecture (Chinese)](docs/byoc-architecture.md)

```sh
cargo run --locked -p mocon -- --byoc-daemon
cargo run --locked -p mocon -- --byoc-status
cargo run --locked -p mocon -- --byoc-plugin catalog
cargo run --locked -p mocon-desktop-tray
cargo run --locked -p mocon-tui -- pair-code
cargo run --locked -p mocon-tui -- join 482-915
cargo run --locked -p mocon-tui -- watch
```

### Development and verification

```sh
cargo test --locked --workspace
cargo build --locked --release --workspace
```

<details>
<summary>Repository layout and documentation</summary>

- [crates/mocon](crates/mocon) contains the desktop app, edge API, and task runtime. [Agent harness architecture (Chinese)](docs/agent-harness-architecture.md)
- [crates/mocon-daemon](crates/mocon-daemon) and the `mocon-*` crates provide the unified daemon, zero-inbound fabric (`mocon-fabric`), unprivileged plugin microkernel (`mocon-kernel`), `OutcomeGate` / `Goal Mode` engine (`mocon-harness`), plugin market (`mocon-plugin-market`), hardware abstraction layer (`mocon-system-hal`), desktop tray (`mocon-desktop-tray`), and TUI (`mocon-tui`). [Overall architecture (Chinese)](docs/byoc-architecture.md)
- [crates/model-gateway](crates/model-gateway) handles model aliases, capability matching, and fallback routing.
- [android](android) and [ios](ios) provide the mobile clients and system-model/capture prototypes. [Android guide (Chinese)](android/README.md) · [iOS guide (Chinese)](ios/README.md)
- [plugins](plugins), [prepared](prepared), and [examples](examples) provide tools, prepared workflow bundles, and model integration examples. [Plugin specification (Chinese)](docs/plugin-spec.md) · [Prepared workflows (Chinese)](docs/prepared-workflows.md)
- [docs](docs) holds user guides, API specs, benchmark reproduction steps, and architecture docs. [User guide (Chinese)](docs/guide.md)
- [site](site) contains the Chinese and English website and its deployment guide. [Website deployment (Chinese)](site/README.md)

</details>
