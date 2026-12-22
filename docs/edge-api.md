# Mocon 边缘任务 API

<a id="同一-wi-fi-配对"></a>

## 同一份邀请配对

在桌面侧栏打开 **连接设备**，首次邀请时点 **开启共享并生成邀请**。手机打开 Mocon 扫码，或在加入页粘贴邀请，即可进入工作区。通过其他应用打开邀请时，Mocon 会先确认。每个邀请五分钟内有效且只能使用一次，桌面在用过或过期后自动换码。自动生成的邀请包含家庭节点的 HTTPS 证书指纹，供配对时校验。

Mocon 优先连接局域网。配对页显示中继的连接状态，若邀请有局域网入口，等待中继时可以在同一局域网先扫码。家庭节点配置中继后会发布中继入口，已识别的 Tailscale 或 ZeroTier 也可提供异地入口。官方公网接入服务待部署。桌面记住已开启的共享，下次打开 Mocon 时恢复，点 **连接设备 → 停止共享** 后回到本地运行模式。

家庭节点换了局域网 IPv4 地址或端口后，重启节点即可发布新入口。同一局域网允许组播时，客户端可用 DNS-SD 找到原节点，验证配对时保存的证书指纹后自动重连。仅局域网的配对也适用。通过中继连通的设备还可从家庭节点的认证响应获取新入口，回家后直接连接。Windows 已验证无中继时换址和换端口后的重连，Android API 35 模拟器已在同一虚拟设备内验证换端口后找回测试服务并复用配对。Android 和 iOS 待真机验收。

Linux 无界面构建支持 x86_64 和 ARM64。可在 NAS 上用 `uname -m` 确认架构。解包后从该目录启动家庭节点。

```sh
./mocon --connect
```

家庭节点运行期间，无界面节点可再次运行 `mocon --connect` 显示新码。桌面点 **复制邀请** 后，将链接发给要加入的设备。另一台电脑复制收到的链接，在 **连接设备 → 粘贴加入** 中加入。无界面执行节点首次运行 `mocon --worker` 时粘贴邀请。按需在 `MOCON_HOME/models.toml` 配置家庭节点模型。 [执行节点配置](#跨设备接管)

如果已经部署跨网 HTTPS 入口，可运行内置命令 `mocon --connect https://home.example.com/` 为运行中的家庭节点生成跨网邀请。未带内置证书指纹的手动邀请使用标准 HTTPS 证书校验。对外转发应指向设备 HTTPS 入口，设备配对后使用独立密钥，管理操作走家庭节点回环接口。 [跨网接入设计](edge-cloud-architecture.md#跨网接入设计)

## 通过已有组网异地连接

家庭节点和客户端已经加入同一 Tailscale 或 ZeroTier 网络时，在桌面照常点 **连接设备**，或在家庭节点运行 `mocon --connect`。从旧版恢复的共享沿用先前设置。要启用自动选路，可点一次 **停止共享** 后重新打开连接，原配对凭据继续有效。

新设备沿用扫码或邀请链接。客户端优先用可达的局域网入口，异地经现有组网访问。此前仅经局域网配对的设备，在家打开一次共享工作区即可保存首个异地入口。组网入口仍校验 Mocon 证书指纹和设备密钥，管理接口仅监听回环地址。

家庭节点启动时从可识别的组网网卡选择一个 IPv4 入口，同时存在时优先选 Tailscale。当前识别 Windows 和 Linux 上 Tailscale、ZeroTier 的常见网卡名称，ZeroTier 使用私有 IPv4。已有自托管中继时，新邀请优先使用中继。组网地址变化后，家庭节点需要重启并生成新邀请。

## 使用预置接入服务

预置接入服务的构建沿用 **连接设备** 或 `mocon --connect`。家庭节点先生成邀请，同时在后台建立中继连接。服务暂时离线时仍可在局域网内扫码，家庭节点会继续重试中继连接。已有配对的设备可在一次经过认证的局域网访问中获取异地入口。

部署者将 `connect.example.com` 和 `*.connect.example.com` 的 DNS 记录指向同一台服务器，并在服务器运行以下命令。接入服务需要直接接收 TCP 443 上的 TLS 流量。启用 WebRTC 时，同端口的 UDP 用于 STUN。

```sh
mocon --relay-service connect.example.com
```

命令输出的 `MOCON_RELAY_SERVICE` 值只包含接入服务地址和证书指纹。可以在打包时把它设为构建环境变量，也可以注入客户端的运行环境。保留服务端数据目录中的控制证书，使已预置的构建可以继续使用同一指纹。家庭节点首次启用时生成独立注册密钥，保存在自己的数据目录中。

家庭节点优先通过 `wss://connect.example.com/v1/tunnel` 建立出站隧道，旧版接入服务可沿用 TCP 隧道。设备继续使用一次性邀请里的 HTTPS 地址，按局域网、WebRTC 和中继的可用性选路。无法使用 UDP 时，设备的 HTTPS 会话可通过家庭节点已建立的 WSS 隧道传输。

接入服务按 TLS ClientHello 中的主机名把连接转发给对应家庭节点。家庭节点持有设备连接的 TLS 私钥，客户端校验配对邀请携带的家庭节点指纹。首版单进程最多接入 32 个在线家庭节点，每个来源 IP 最多首次注册 4 个在线节点。注册密钥持有者可恢复已有入口。官方公网端点待部署。

设置接入服务输出的 `MOCON_RELAY_SERVICE` 后，可用以下命令验证设备配对、任务接管、文件访问和家庭节点重启后的恢复。Linux 验证机需要 Git、Python 3 和 `/usr/bin/bwrap`。Windows 另加 `--wsl-distribution <发行版>`，使用其中的 Python 3 和 bubblewrap。 [协作验收脚本](../examples/edge/check-collaboration.py)

```sh
python3 examples/edge/check-collaboration.py --mocon /path/to/mocon --via-service
```

## 自托管中继配对

1. 在有公网地址的机器运行 `mocon --relay relay.example.com`，放行一个 TCP 端口 `9443`。如需更换端口，在主机名后指定端口。复制程序输出的中继配置链接。
2. 在家庭节点的 **连接设备 → 高级连接设置** 粘贴链接，点 **启用自托管中继**。NAS 或服务器运行 `mocon --connect --relay` 后粘贴。设置立即生效，桌面会更新配对码，运行中的家庭节点继续服务。
3. 新设备扫码或粘贴邀请。已配对的设备在同一 Wi-Fi 下打开一次共享工作区，即会保存中继地址并沿用原配对。之后回家直连，外出时自动走中继。

双线路邀请包含局域网和异地入口以及各自的证书指纹。客户端也可以在一次已配对、指纹验证通过的局域网响应中，通过 `Mocon-Relay` 和 `Mocon-Relay-Pin` 学习首个异地入口。客户端复用一份设备凭据，在请求边界选路，任务写入按各接口的幂等规则处理。`mocon --connect --local` 发出的仅局域网邀请会要求客户端始终使用局域网。更换已配置的中继时，在家庭节点停止后用 `mocon --connect --relay` 导入新配置。

当前中继实例服务一个家庭节点。设备通过中继直达家庭节点的 TLS 接口，并验证邀请携带的家庭节点证书指纹。中继转发密文，连接仍使用原有的一次性邀请、设备密钥和撤销规则。

### 可选 WebRTC 直连

桌面默认启用 WebRTC。Server（包括作为执行节点的 AI Box）和自托管中继可用以下命令构建无界面程序。中继放行与 TCP 同号的 UDP 端口后会提供 STUN 地址发现。

```sh
cargo build --locked --release -p mocon --bin mocon --no-default-features --features webrtc
```

设备沿用原邀请和配对。客户端优先使用可达的局域网，离开局域网后先经 TCP 中继访问，同时在后台完成协商。直连通过证书指纹和设备授权校验后，后续请求优先走 WebRTC。直连不可用时走加密中继。读请求可自动换路重试，可能已经送达的写请求按原幂等接口处理。Android 源码构建和 iOS 构建脚本均启用直连。iOS 的 Xcode 构建与真机验证待完成。使用旧版预编译 Android worker 打包时可继续通过局域网和 TCP 中继连接。

### 可选 TURN 接入

需要跨越难以直连的 NAT 时，管理员可为工作区接入启用 REST 鉴权的 TURN UDP 服务。使用 coturn 时启用 `use-auth-secret`，将 `static-auth-secret` 设为随机密钥，并让服务端口和分配的中继 UDP 端口可达。将同一密钥放进家庭节点的运行环境，在 `edge.toml` 加入以下配置，然后重启启用 WebRTC 的家庭节点。

```toml
[turn]
url = "turn:turn.example.com:3478"
secret_env = "MOCON_TURN_SECRET"
```

保留现有的 HTTPS 信令入口。配对设备在协商时通过带证书指纹的 HTTPS 领取有效期为 15 分钟的 TURN 凭据，用户继续使用同一份邀请。WebRTC 使用 IPv4 和 UDP TURN，优先选择可用直连。需要验收 TURN 时，在 `[turn]` 中加入 `relay_only = true` 并从异地入口连接。WebRTC 协商不可用时，普通会话请求经已有加密中继传输。

## 自定义部署

将 [示例配置](../examples/edge/edge.toml) 复制到 `MOCON_HOME` 根目录的 `edge.toml`，使用同一目录的 `models.toml`、插件和 SQLite 历史库。取一个至少 32 字符的随机密钥写入配置指定的启动环境变量，然后在项目目录运行：

```sh
export MOCON_EDGE_TOKEN="$(openssl rand -hex 32)"
cargo run --locked -- --edge
```

NAS 或服务器可先构建无界面程序，再运行 `mocon --edge`。 [构建命令](#可选-webrtc-直连)

每个数据目录同时只有一个执行实例。先退出占用该目录的桌面端，再启动边缘服务。边缘服务运行时，桌面仍可用同一目录查看已保存的历史。自定义跨网入口可通过 HTTPS 反向代理连接家庭节点回环接口。将代理的上游 `Host` 设为回环地址，转发 `Authorization`、`Idempotency-Key`、`If-Match` 和 `Last-Event-ID`。原生客户端每次请求都须带 `Authorization: Bearer <密钥>`。持有同一密钥的设备可访问该目录内的任务。

边缘服务可在 `MOCON_HOME/plugins/history-backup/` 安装 `history-backup.toml`。`GET /v1/capabilities` 中的 `automatic_history_backup` 表示已加载该插件。校验后的 SQLite 副本位于服务机器上的备份目录。恢复时，先停止使用该数据目录的边缘服务或桌面端，在节点本机沿用服务的 `MOCON_HOME` 运行 `mocon --restore-history "/path/to/backup.sqlite3"`。成功后重新启动 `mocon --edge`，重新配对设备，并确认哪些计划需要重新启用。 [自动历史备份配置](plugin-spec.md#自动历史备份)

在家庭节点执行 `mocon --plugins enable <插件标识>` 或 `mocon --plugins disable <插件标识>` 后，运行 `mocon --plugins reload` 使变更生效。该命令使用本机管理凭据请求 `POST /v1/plugins/reload`，成功返回 `200` 和 `{"reloaded":true}`。配对设备入口与中继不提供此接口。

可先运行 `mocon --plugins check`。它读取当前进程可见的清单、模型配置和 Webhook 凭据，报告收件箱或 Webhook 引用的不可用工作流，检查失败时返回非零退出状态。停用工作流前，先停用或改绑引用它的入口。冷启动时缺少依赖的入口会跳过，热重载发现缺少依赖时会继续使用上次成功装载的插件配置。

宿主在运行槽空闲时一次应用通过校验的插件和 `models.toml`。正在执行、交接或等待保存时返回 `409`，配置无效时返回 `400`，继续使用上一份配置。模型配置和用量插件开关均未变化时保留代理的统计和熔断状态。停用任务排队时保留已排队记录，重新启用后继续处理。等待补充的任务按已有恢复规则核对工作流和模型版本。监听地址、管理凭据及网络连接设置在进程启动时加载。 [插件管理](plugin-spec.md#安装验证与分发)

## 请求

| 方法 | 路径 | 行为 |
| --- | --- | --- |
| GET | `/v1/capabilities` | 返回可选模型、工作流、附件类型和客户端能力。安装系统联系人插件后，`contact_picker` 为 `true`，供配对手机显示系统选择器。 |
| GET | `/v1/sync` | 增量获取任务和运行的持久化变更标识。 |
| POST | `/v1/wiki/{id}/search` | 直接检索已配置工作流的离线 Wiki，无需模型。 |
| GET | `/v1/devices` | 管理员密钥可查看已配对设备。 |
| POST | `/v1/devices/invite` | 管理员密钥创建五分钟有效的一次性邀请码。 |
| POST | `/v1/pair` | 通过 `{ "code": "…", "name": "…" }` 换取该设备的独立密钥。 |
| DELETE | `/v1/devices/{id}` | 管理员撤销设备密钥，并终止该设备的事件流。 |
| GET | `/v1/workers` | 查看近期上线的配对执行节点及其本地模型和工作流能力。 |
| POST | `/v1/worker/offline` | 配对执行节点按进程实例下线，释放该实例正在持有的执行权。 |
| POST | `/v1/runs/{id}/handoff` | 使用 `Idempotency-Key` 和当前运行的 `revision`，将同一运行交给目标设备。 |
| GET | `/v1/resources` | 列出当前设备可选取的在线共享文件和单个任务的附件上限。 |
| GET | `/v1/resources/recipients` | 向配对设备列出同一工作区内其他已配对设备的名称和 ID。 |
| POST | `/v1/resources/offer` | 配对源设备发布文件的版本与接收设备，并查询待处理的取用请求。 |
| PUT | `/v1/resources/{id}/delivery/{ticket}` | 配对源设备向当次取用请求提交文件原始字节。 |
| DELETE | `/v1/resources/{id}` | 源设备撤回文件共享。 |
| GET | `/v1/node-health` | 读取家庭节点执行槽、待执行队列和默认对话配置状态。 |
| GET | `/v1/workflow-inboxes/{id}` | 本机管理员查看指定收件箱的导入状态和文件失败原因。 |
| GET | `/v1/workflow-inboxes/{id}/runs?before=…` | 本机管理员查看指定收件箱已受理的来件。 |
| POST | `/v1/webhooks/{name}/preview` | 本机管理员用样本检查已装载 Webhook 的筛选条件。 |
| GET | `/v1/edge-audit` | 管理员分页查询设备配对、撤销和配置重载的记录。 |
| GET | `/v1/model-routes` | 查看模型别名的上游顺序和当前进程的供应商请求统计。 |
| GET | `/v1/model-usage?period=7d` | 按时间范围查看本机 Token 用量和采集状态。省略范围时读累计值。 |
| GET | `/v1/knowledge?q=<关键词>&before=<页标识>` | 搜索和分页读取已保存的知识页。 |
| GET / PUT | `/v1/knowledge/{id}` | 读取知识页或修订标题、备注、标签和关联。 |
| PUT | `/v1/runs/{id}/knowledge` | 把已完成运行的核对结果保存为一页。 |
| DELETE | `/v1/knowledge/{id}/{revision}` | 按当前版本移除知识页。 |
| POST | `/v1/knowledge/{id}/{revision}/review` | 复核网页引文或对照知识页结论。 |
| POST | `/v1/model-probe` | 检测指定供应商，并可按页读取其模型 ID。 |
| POST | `/v1/model-verification` | 本机验证指定对话模型的正文和工具回执。需要管理员密钥和模型验证插件。 |
| POST | `/v1/workflow-recommendation` | 给当前草稿推荐工作流。需要安装意图识别插件。 |
| GET | `/v1/tasks?before=<任务标识>` | 按创建顺序倒序列出任务，每页 20 条。支持按归档和置顶状态筛选，以及用 `q` 搜索。 |
| GET | `/v1/tasks/{id}?before=<运行标识>` | 返回任务及它最近的运行。已有回复的运行包含可选的 `reply_preview`，完整回复和产物从运行详情读取。 |
| PATCH | `/v1/tasks/{id}` | 重命名、置顶、归档或恢复同一任务。 |
| PUT | `/v1/tasks/{id}/library` | 更新任务附件的资料库授权。 |
| POST | `/v1/tasks/{id}/library/site` | 接收 UTF-8 `text/plain` 指令，将已授权知识库下载为单个离线 HTML。 |
| GET | `/v1/library/tasks?before=<任务标识>` | 分页查询已加入资料库的任务。 |
| POST | `/v1/library/search` | 接收 UTF-8 `text/plain` 查询，匹配授权附件并返回原文片段。也支持已有 JSON 格式。 |
| GET | `/v1/library/source?ref=<引用>` | 打开资料库原文行、页码、单元格或版式副本。 |
| GET | `/v1/runs/{id}` | 获取同一运行的状态、草稿、已提交回复、活动与产物。`image_attachments` 列出从 1 开始的图片编号，`document_attachments` 用 `{number, format}` 标记有版式副本的附件。成功读取活动的 `read_group_start` 指向同组首条在 `activities` 中从 0 开始的索引。 |
| GET | `/v1/runs/{id}/events` | 通过 SSE 接收当前运行和后续变化。 |
| GET | `/v1/runs/{id}/diagnostics` | 按需读取运行状态、模型和工具步骤元数据。需要启用运行诊断插件。 |
| GET | `/v1/workflows/{id}/runs` | 按工作流查询已保存的运行，支持失败筛选和分页。需要启用运行诊断插件。 |
| GET | `/v1/skill-review/candidates` | 按技能版本查询可复盘的失败运行和同版本完成对照。需要同时启用「评测报告对照」与「任务复盘」插件。 |
| GET | `/v1/reflection/candidates` | 按需查询未归档失败运行的运行后改进候选。需要启用 `reflection-review.toml`。 |
| GET | `/v1/runtime/metrics` | 按需读取运行状态、耗时分位数、队列和模型代理状态。需要启用 `runtime-metrics.toml`。 |
| GET | `/v1/companion/sessions` | 按需读取最近运行会话。需要启用 `companion-monitor.toml`。 |
| GET | `/v1/companion/sessions/{id}` | 读取会话对应的原运行快照。需要启用 `companion-monitor.toml`。 |
| GET | `/v1/companion/sessions/{id}/events` | 读取活动步骤摘要。需要启用 `companion-monitor.toml`。 |
| GET | `/v1/companion/alerts` | 读取由失败和等待补充状态派生的只读告警。需要启用 `companion-monitor.toml`。 |
| POST | `/v1/companion/alerts/{id}/ack` | 确认一条失败或等待告警，状态保存到监控插件的旁路文件。需要启用 `companion-monitor.toml`。 |
| GET | `/v1/context-cache` | 读取短期上下文缓存的容量和命中统计。需要启用 `context-cache.toml`。 |
| GET / PUT / DELETE | `/v1/context-cache/{key}` | 读取、写入或删除短期上下文缓存条目。需要启用 `context-cache.toml`。 |
| GET / HEAD | `/v1/runs/{id}/artifacts/{number}` | 获取图片、Office、HTML、JavaScript、日程文件或 LUT 产物的原始字节或响应头，编号从 1 开始。HTML、JavaScript、日程文件和 LUT 作为附件下载，文件名取自产物。Office 条目的 `document` 字段为 `docx`、`xlsx` 或 `pptx`。Office 文本预览使用 `?text=true`，返回带 `text` 的 JSON 对象。 |
| GET / HEAD | `/v1/runs/{id}/source?ref=<引用>` | 读取引用行、原文位置或已保存的版式副本。已配对设备可用 `ref=mocon-attachment:<编号>/1&file=true` 读取该运行的图片或版式附件，或用 `text=true` 读取保存的完整附件正文。支持 `Range` 和 `If-Range`。 |
| POST | `/v1/uploads?name=<文件名>` | 流式上传文档到 filens，返回用于提交任务的 `upload_id`。 |
| DELETE | `/v1/uploads/{id}` | 移除尚未提交的暂存文档。 |
| POST | `/v1/upload-sessions` | 按文件名、大小和 SHA-256 创建或找回分块上传会话。 |
| GET/PATCH/DELETE | `/v1/upload-sessions/{id}` | 查询偏移、追加单块或删除会话。 |
| POST | `/v1/upload-sessions/{id}/complete` | 校验完整内容，经 filens 读取并返回 `upload_id`。 |
| GET | `/v1/schedules?before=<计划标识>` | 查询计划、下次触发时间和最近一次运行。需要安装计划任务插件。 |
| GET | `/v1/schedules/{id}` | 查看计划、来源运行和当前版本。 |
| POST | `/v1/schedules` | 创建计划。`text/plain` 正文可直接创建提醒。 |
| PATCH | `/v1/schedules/{id}` | 修改计划设置、暂停或重新启用。 |
| DELETE | `/v1/schedules/{id}` | 删除计划。已生成的任务记录可继续查看。 |
| GET | `/v1/schedules/{id}/runs?before=<运行标识>` | 分页读取该计划的运行记录。 |
| POST | `/v1/schedules/{id}/runs` | 立即按已保存的计划启动一次运行。 |
| GET | `/v1/notifications?after=<通知游标>` | 增量读取任务通知，支持 `include_waiting=true` 和 `include_failed=true`。 |
| GET | `/v1/notifications/inbox?before=<通知游标>` | 从最新通知开始分页，支持已配对设备及 `include_failed=true`。 |
| POST | `/v1/notifications/apns` | 已配对 iPhone 设置本设备的推送令牌，格式为 `{"token":"十六进制令牌"}`，传空字符串关闭。登记需要 `apns_notifications` 能力。 |
| POST | `/v1/notifications/fcm` | 已配对 Android 设置本设备的 FCM 令牌，格式为 `{"token":"Firebase 令牌"}`，传空字符串关闭。登记需要 `fcm_notifications` 能力。 |
| GET | `/v1/notifications/events?after=<通知游标>` | 管理员或已配对设备实时订阅并补发游标之后的通知，支持 `include_waiting=true` 和 `include_failed=true`。 |
| GET | `/v1/memories?before=<记忆编号>` | 分页查看用户确认的工作流记忆。 |
| PUT | `/v1/runs/{id}/memory/{line}` | 以已完成运行的正文行为出处确认或修订一条记忆。 |
| DELETE | `/v1/memories/{id}/{revision}` | 撤销指定版本的记忆。 |
| POST | `/v1/memories/{id}/{revision}/review` | 复核该条与同一工作流的已确认记忆，返回疑似重复和冲突及双方出处。 |
| POST | `/v1/runs` | 提交新任务，或带 `task_id` 追加对话。明确请求缺少对应工作流、匹配到多个工作流或缺必需附件时返回 `400` 和具体原因。 |
| POST | `/v1/runs/{id}/cancel` | 停止指定运行或取消等待补充。 |
| POST | `/v1/runs/{id}/resume` | 从指定运行的恢复点继续，沿用原输入及剩余执行预算。 |
| POST | `/v1/runs/{id}/retry` | 用原输入在同一任务中新建一次运行。 |
| POST | `/v1/runs/{id}/answer` | 提交当前运行的补充信息，从该问题继续。 |

`before` 可省略。若响应包含 `next_before`，用其请求下一页。任务和运行标识保存在 SQLite 中，可在断开连接或边缘进程重启后再次查询。

提交、取消、续跑和重新运行都需要一次操作对应的 `Idempotency-Key`。重试同一个操作时复用该键及相同参数，服务返回该操作关联的运行状态。新操作使用新键。首次提交成功返回 `202`，已受理的重试返回 `200`。不同请求重复使用同一个键返回 `409`。边缘服务一次执行一个运行，执行槽忙时默认返回 `409`。启用任务排队后，手动提交的模型任务可等待执行槽。 [任务排队](#任务排队)

运行详情提供 `retry_available: true` 时，可向 `/v1/runs/{id}/retry` 发送带 `Idempotency-Key` 的 `POST`。失败、停止或中断的运行可用原提问、模型、工作流和已保存附件，在同一任务中发起新尝试。首次受理返回 `202` 和新运行 ID，原运行保留在历史里。同一键可取回这次新尝试的当前状态。临时手机采集和模型协作授权限于原运行。

```sh
curl http://127.0.0.1:8790/v1/runs \
  -H "Authorization: Bearer $MOCON_EDGE_TOKEN" \
  -H 'Content-Type: application/json' \
  -H "Idempotency-Key: $(openssl rand -hex 16)" \
  -d '{"prompt":"从附件中提炼三条结论","attachments":[{"name":"notes.txt","text":"会议记录正文"}]}'
```

提交时 `prompt` 必填。`model` 省略时用边缘端的默认别名。`workflow` 可直接指定工作流。省略工作流时，宿主先解析输入开头的已安装斜杠指令，重名返回 `400`。普通文本在 `generic: true` 时按通用任务处理。能力接口的工作流条目提供 `commands`。对比报价工作流可设置 `goal: true`。UTF-8 文本及 PNG、JPEG 可以内联，填写 `name` 并提供 `text` 或 `data_base64` 之一。流式上传的文档填写 `upload_id`。每轮最多 5 个附件。

客户端可以轮询运行详情。`status` 为 `running`、`waiting_input`、`complete`、`stopped`、`failed` 或 `interrupted`。服务重启后，正在执行的运行显示为 `interrupted`，重新读取详情后可发出续跑。等待补充的运行继续显示 `waiting_input`。`reply` 是已提交的回复，`draft` 是还未提交的文字或上次被打断的草稿。任务的附件和恢复点由边缘端保存。

## 任务管理

`GET /v1/capabilities` 返回 `task_management` 和 `paired_task_management`。任务条目带 `title`、`pinned` 和 `archived`。默认列表显示当前任务，加 `archived=true` 查询归档。`pinned=true` 或 `pinned=false` 可以继续筛选。`pinned_first=true` 在未指定置顶筛选时把置顶任务排在前面，每组仍按创建顺序倒序。翻页时保持同一组参数。

`PATCH /v1/tasks/{id}` 接收 `title`、`pinned` 和 `archived` 中至少一个字段，例如 `{"title":"现场复检","pinned":true,"archived":true}`。一次请求的字段一起保存，并返回更新后的 `task`。配对设备可管理共享任务，任务详情返回 `editable: true`。设置 `archived=false` 可恢复到当前任务列表。归档的任务详情和原运行可使用原标识打开，也可在资料库中按已授予的权限查阅。 [Android 任务管理](../android/README.md#管理共享任务) · [iOS 任务管理](../ios/README.md#管理共享任务)

配对桌面可以在「共享工作区」切换当前、置顶和归档会话。打开会话后，在「会话操作」中可重命名、置顶、归档或恢复。各端读取家庭节点上的同一条记录。

### 编辑为新任务

启用「会话导航」后，能力列表返回 `conversation_branches: true`，可分支的运行详情带 `branch_available: true`。配对设备向 `POST /v1/runs/{id}/branch` 提交 `Idempotency-Key`，返回 `task_id`。使用同一配对身份和请求标识重试会返回同一个任务。

打开 `GET /v1/tasks/{id}` 的第一页可得到 `branch_draft`，其中包含原 `prompt`、`workflow` 和附件名称。节点保留所选提问之前的已完成问答与产物。编辑后通过 `POST /v1/runs` 向新任务发送，选择保留原附件时带上 `branch_attachments: true`。节点在首次提交时读取原附件，可与本轮新增附件合用。提交成功后，普通后续消息沿用新任务的会话记录。 [使用指南](guide.md#会话导航)

### 重新回答

启用「会话导航」后，最近一轮可重新回答的运行详情带 `regenerate_available: true`。发送 `POST /v1/runs/{id}/regenerate` 并携带 `Idempotency-Key`，返回 `202` 和新运行快照。同一请求重试返回原候选，状态为 `200`。候选沿用原模型、提问和附件，直接在对话中回答。

完成的版本可通过 `POST /v1/runs/{id}/select_reply` 采用，请求同样携带 `Idempotency-Key`。尚可采用的快照含 `reply_select_available: true`，用于续问的版本含 `reply_selected: true`。已经提交下一轮提问时，旧问答的选择返回 `409`。每版回复和附件沿用其独立运行 ID 查询。

## 会话搜索

`GET /v1/capabilities` 的 `task_search` 表示支持会话搜索。向 `GET /v1/tasks` 提供 URL 编码的 `q`，可按 1–128 个字符的单行短语搜索当前工作区的任务标题、提问、已保存回复、附件和产物文字。可同时使用 `pinned`、`pinned_first`、`archived` 和 `before`。续页时沿用同一个关键词和筛选条件。

启用「会话导航」后，任务响应带 `conversation_outline: true`。`GET /v1/tasks/{id}/outline` 按保存顺序从新到旧返回本会话的提问。可用 `q` 按单行原文短语筛选，ASCII 字母忽略大小写。`q` 省略或留空时列出全部提问，每页最多 20 条。`turns` 每项含 `run_id` 和最长约 220 字符的 `preview`，有匹配时显示命中附近。用同一查询和返回的 `next_before` 继续翻页。游标必须来自同一会话。

配对桌面在共享会话列表输入短语，按回车或点击「搜索」。选择命中正文或文件的结果会直接打开原运行。搜索按需发起，支持翻页和手动刷新。

在配对桌面打开共享运行后，点击附件名，或在展开的产物中选择「在侧栏预览」，即可在右栏打开多个文件标签。图片和正文可以直接预览。PDF、Word、Excel 和 PowerPoint 的版式由本机 filens 插件显示。没有版式组件时，可查看家庭节点已保存的正文。

对话中的工具操作默认折叠。展开「查看图片」时，客户端才从家庭节点读取图片并在对话里显示缩略图。点击「在侧栏打开图片」可在右栏查看，也可继续切换其他文件标签。

搜索沿用任务列表的访问权限。结果每个任务出现一次，若正文或文件命中，`matched_run_id` 指向最近命中的运行，可直接用 `/v1/runs/{id}` 打开。只匹配标题时直接打开任务。搜索页由用户按需刷新。

## 产物库

家庭节点安装 `mocon --plugins install artifact-library` 并执行 `mocon --plugins reload` 后，`GET /v1/capabilities` 返回 `artifact_library: true`。管理员或配对设备可以用 `GET /v1/artifacts` 读取已交付的文件列表。可选的 `q` 按文件名或任务标题搜索，最多 128 个字符。归档任务也参与搜索，经过交付审批的任务只列出已确认的版本。

响应的 `artifacts` 每页最多 40 条，每条包含 `name`、`task_title`、`archived`、`run_id` 和从 1 开始的 `number`。有下一页时，沿用相同 `q`，把 `next_before` 原样作为 `before` 传入。配对客户端用原有运行详情接口查看对应文件。停用产物库插件后，列表接口返回 `404`。 [使用指南](guide.md#产物库)

## 会话同步

`GET /v1/capabilities` 返回 `session_sync` 时，客户端可请求 `GET /v1/sync`，按 `changes` 中的 `task_id` 或 `run_id` 获取当前任务或运行快照。每页最多 50 条，按 `seq` 递增。每条变更携带 `deleted`，可用于移除本地缓存。服务保留每个任务和运行最近一次变更，运行变更可能排在所属任务变更之前。实时草稿仍通过运行 SSE 查看。

收到一页后，携带返回的 `generation` 和 `next_after_seq` 请求 `GET /v1/sync?generation=<会话代次>&after_seq=<同步序号>`。`has_more` 为 `true` 时应继续翻页。服务从备份恢复或游标超出当前历史范围时返回 `409` 与 `reset_required: true`，客户端重新从第一页构建缓存。家庭节点的普通重启保留游标。

任务列表和会话运行列表的第一页带 `sync_cursor`，包含 `generation` 和 `next_after_seq`。宿主先取游标再读快照，客户端可从该位置请求后续变更。Android 在前台用变更定位需要更新的页面。翻到较早记录后保留当前列表，等用户点 **Refresh shared history** 再刷新。 [Android 会话同步](../android/README.md#管理共享任务)

## 设备配对

通过 API 自行配对时，管理员创建邀请后，将响应中的 `code` 经安全渠道交给待配对设备。设备通过本机回环或 HTTPS 接入提交设备名和邀请码。配对响应中的 `token` 仅发送一次，后续请求使用 `Authorization: Bearer <token>`。设备可读取共享任务、运行和任务原文，订阅运行事件，以及提交、取消、续跑和答复任务。设备管理与边缘配置使用管理员密钥。

设备密钥的散列保存在家庭节点。普通重启保留配对，撤销立即结束该设备的活动响应。恢复历史备份后设备需要重新配对，避免备份重新启用已撤销的密钥。桌面共享工作区的配对凭据保存在当前用户的 `MOCON_HOME/shared-workspace/paired-device.json`。命令行使用 `MOCON_HOME/paired-device.json`。

### 设备授权历史

启用 `edge-audit` 后，管理员可用回环管理接口 `GET /v1/edge-audit` 查看历史。响应包含 `events` 和 `next_before`。每页最多 20 条，最新在前。用 `before` 传回游标读取更早记录。可用 `action=paired`、`revoked` 或 `config_reloaded` 筛选，翻页时沿用筛选条件。

可分别提供 `from` 和 `until` 按事件发生时间筛选，取整数 Unix 秒。`from` 所在秒计入，`until` 所在秒排除。两者同时传入时，`until` 须晚于 `from`，反向或空范围返回 `400`。例如 `/v1/edge-audit?action=revoked&from=1764547200&until=1764633600` 查询一个 UTC 日的撤销记录。翻页时保留原操作和时间参数。

每条记录含整数 `id`、Unix 秒 `created_at`、`action`、`device_id` 和 `device_name`。配置重载的设备字段为 `null`。停用插件时管理员查询返回 `404`。 [插件说明](plugin-spec.md#设备授权历史)

## 跨设备接管

在另一台电脑复制家庭节点发来的邀请，打开 **连接设备 → 粘贴加入**。加入后可查看、发起和继续共享会话。配置了与运行匹配的本地模型和工作流时，在运行中选 **接管任务 → 这台电脑**。关闭窗口会下线本机执行节点，下次打开同一配对会自动恢复。 [同一份邀请配对](#同一份邀请配对)

桌面开启设备共享后，在可接管的运行下点 **交给设备**，选择已上线的执行节点或家庭节点。桌面显示当前执行设备，并同步新提交的进度和产物。同一运行继续使用原来的任务和运行 ID。

执行节点和家庭节点各用自己的 `MOCON_HOME`。在执行节点的 `models.toml` 配置工具调用模型，地址使用该设备上的回环 IP。运行中的模型别名需要在接管节点上可用，包含图片的任务还需要视觉能力。

```sh
mocon --worker
```

首次启动时粘贴家庭节点的一次性邀请，之后自动使用保存的配对。也可用 `mocon --pair-device [设备名]` 单独配对或更换家庭节点。自动化部署也支持传入一对环境变量。

```sh
export MOCON_WORKER_ENDPOINT='https://home.example.com/'
export MOCON_DEVICE_TOKEN='<配对得到的设备密钥>'
cargo run --locked -p mocon -- --worker
```

从 `GET /v1/workers` 获取目标设备 ID，从 `GET /v1/runs/{id}` 获取 `revision`。向 `/v1/runs/{id}/handoff` 提交 `{"target_device_id":"<设备 ID>","expected_rev":123}`，并附上新的 `Idempotency-Key`。可用同一键重试同一次请求。目标填 `home` 时交回家庭节点。接管成功后沿用任务和运行 ID，`executor` 显示当前执行设备及远程 `epoch`。遇到 `409` 时可重新读取运行快照和目标能力。运行事件与原文引用继续从家庭节点读取。

运行详情返回 `execution_id` 时，客户端可把它作为 `expected_execution` 与原 `expected_rev` 一并提交。同一次执行生成新检查点后，家庭节点从最新已保存检查点交接。执行权变更、任务结束或家庭节点重启后，旧执行 ID 返回 `409`。省略 `expected_execution` 时仍要求检查点版本完全一致。

当前可交接通用任务、仅检索和在两台设备上版本相同的本地工作流，包括只读附件、表格分析、对比报价、文本产物和离线 Wiki。执行节点收到已提交的检查点和该运行的附件正文。本机专属工具、项目目录、资料库和工作流记忆由原节点处理。待补充问题可在家庭节点答复并续跑，再交给执行节点。

使用 **仅检索 · 离线 Wiki** 时，在家庭节点安装来源工作流并部署 Kiwix 和 ZIM。执行设备配好对应的本机模型别名即可接管。选用自定义离线 Wiki 工作流时，两端安装同一版工作流。接管后，执行节点用当前租约向 `POST /v1/worker/wiki` 发送搜索词。家庭节点按当前任务的配置检索，再核对新引文是否来自同一租约下的检索结果。交接后继续复用已提交的原文与引用。 [离线 Wiki 配置](plugin-spec.md#离线-wiki)

文本技能接管时，目标节点需安装同一技能正文及参考目录。接管请求随恢复点携带任务已保存的技能参考文本，执行节点按原编号读取，客户端继续用 `mocon-context:` 打开该次运行的引用。项目资料包仍由绑定它的节点使用。 [文本技能配置](plugin-spec.md#skillmd-文本技能)

家庭节点持久化远程租约的 `epoch` 与各检查点提交的顺序。执行节点每十秒续约，租约三十秒到期。断线、撤销或家庭节点重启后，可从最近一次持久化检查点再次接管。续约和提交都须匹配当前执行设备、进程实例和 `epoch`。模型流在检查点边界恢复，已提交的工具结果和任务产物可复用。

原生宿主可用 [C 接口](../crates/mocon/include/mocon_foreground.h) 启动 Rust 执行节点。构建使用 `cargo rustc --locked -p mocon --lib --no-default-features --features foreground-worker --crate-type staticlib`，需要动态库时把最后一项改为 `cdylib`。双线路配对可用 `mocon_worker_start_routes`，传入私有数据目录、含 `home`、`pin`、`lan` 和 `lan_pin` 的 JSON 及设备密钥。该目录的 `models.toml` 须指向本机回环模型。宿主进入后台时调用 `mocon_worker_stop`，离开主线程等待并释放句柄。

iOS 原型用同一个 C 接口完成配对和会话请求，通过 `mocon_workspace_start_worker` 把家庭节点凭据、回环模型端口和进程内模型密钥传给执行节点。端口和密钥只在应用进程内传递。应用进入后台时发出停止信号，由宿主在后台线程等待执行权释放。 [iOS 构建与宿主验证](../ios/README.md)

正常下线会同时从可接管列表移除该实例并释放它的租约。迟到的轮询在一分钟内会收到 `409`，再次进入前台时启动新实例。网络断开或系统直接挂起时，由家庭节点按租约到期恢复。

## 仅检索

桌面打开输入框的 **资料与模型**，选择 **仅检索 · 公开网页** 或已配置的 Wiki。配对客户端在发起任务时也可以选择家庭节点公布的检索来源。执行设备使用环回地址上的本机编排模型，公开网页和离线 Wiki 都由家庭节点检索。原文核对后的出处保存在同一运行，接管后可以继续使用。

离线 Wiki 的引文按原文片段编号提交。模型只引用标题时，Mocon 保留标题，并在已保存的同一条目中核对并补充标题后的首个可用陈述句。两处引文各自链接到原文行。所有已选引文都只覆盖标题且没有可用的协作答复时，直接返回核对后的原文摘录。

编排模型从检索结果选择来源编号和片段编号。离线 Wiki 先给出少量原文片段，本机模型可以按编号从检查点续读。核对触及输出上限时，宿主可从已读取的条目中核对提问明确引用且唯一匹配的标题，再补正文。其余情况只开放引文核对工具重试一次。由本机模型生成答复时，宿主提供原问题、对话上下文和已核对的片段，并在答复后附上原文和出处。检索和工具调用的记录保存在检查点，任务接管时，家庭节点据此复核新引用。

公开网址可直接读取。任务中有单个公开网址时，首次网页检索优先读取该网址。DRJ 是默认的网页搜索、网页阅读、研究、爬取和证据核验后端，负责网页缓存与证据快照。未安装 DRJ 时，Mocon 可使用已配置的 Parallel 或 Brave 作为降级搜索来源。离线 Wiki 沿用已配置的 Kiwix 文集。家庭节点的 `GET /v1/capabilities` 在 `retrieval_sources` 公布可选来源、名称和是否支持关键词搜索。 [网页检索配置](guide.md#网页检索和深度分析)

`retrieval_sources[].dynamic_web` 表示家庭节点为该来源启用了动态网页补读。接管后的执行节点仍只提交关键词或网址。家庭节点返回正文和来源地址，并用本次租约中保存的检索结果核对执行节点提交的引文。浏览器生成正文时，接管响应带 `rendered: true` 和 `snapshot_available: false`。 [公开网页渲染](plugin-spec.md#公开网页渲染)

带有 `browser-session` 能力的工作流在执行节点上继续运行时，`browser_session` 请求会通过当前执行租约转发到家庭节点。浏览器 Profile、Cookie、Storage 和站点授权仍留在家庭节点，执行节点只持有会话引用。家庭节点转发接口是 `POST /v1/worker/browser-session`，请求体沿用 `lease` 与 `arguments`，返回 MCP 浏览器会话结果。

在 `POST /v1/runs` 中用 `workflow` 指定来源 ID。公开网页使用 `retrieval:web`，离线 Wiki 使用能力响应返回的 ID，例如 `retrieval:wiki:offline-wiki`。省略 `model` 会选择可用的本机编排路由。迁移到其他执行节点时需要相同的本机模型别名。 [离线 Wiki 配置](#离线-wiki-检索)

## 协作模型

在桌面选择本机编排模型，再从 **资料与模型** 中为本次任务选择协作模型。编排路由使用 `127.0.0.1` 或 `::1` 等本机环回地址，协作路由可配置为私有 AI Box 的模型服务或显式选择的外部模型。

可先选择 **仅检索 · 公开网页** 或离线 Wiki，再在同一菜单选择 **检索后使用** 及模型。宿主核对引文后才向所选模型发送本次问题和已核对的原文摘录。问题最多 2 KiB，摘录按完整片段打包，最多 8 KiB。附件、历史会话和工具记录留在编排环节。协作答复和宿主核对的原文随同一运行保存。

家庭节点管理员可以在 `POST /v1/runs` 正文中指定 `"consultation_model": "expert", "consultation_required": true`。必用模式适用于对话和检索任务，图片生成和报价对比另有交付流程。通用任务只设置 `consultation_model` 时，由编排模型按需决定是否调用。

指定 `workflow` 为 `retrieval:web` 或 `retrieval:wiki:*` 时，必用模式在取得已核对的原文后发起一次协作请求。按需模式仅在 Wiki 模型选中的引文都只覆盖标题时尝试协作。没有取得可核对的出处时，任务保留具体的检索失败原因。

家庭节点管理员可在 `edge.toml` 开放一个协作模型给配对设备。已有文件时，在顶层添加 `paired_retrieval_consultation`，然后重启家庭节点。

```toml
version = 1
listen = "127.0.0.1:8790"
bearer_token_env = "MOCON_EDGE_TOKEN"
paired_retrieval_consultation = "expert"
```

家庭节点仅在已授权的模型和本机编排模型都可用时，从 `/v1/capabilities` 公布 `paired_retrieval_consultation`。在 Android 或 iOS 选定资料源后，可为当前任务勾选检索后使用该模型。应用提交 `workflow`、公布的 `consultation_model` 和 `consultation_required: true`。授权适用于家庭节点的已配对设备，模型目的端由管理员配置。移除设置并重启会关闭新任务入口。

在家庭节点的 `models.toml` 里配置两条模型路由。将以下地址和模型名换成你的服务配置。

```toml
[providers.orchestrator]
base_url = "http://127.0.0.1:11434/v1"

[providers.server]
base_url = "http://ai-server.lan:8080/v1"

[routes]
local = [{ provider = "orchestrator", model = "local-small", tools = true }]
expert = [{ provider = "server", model = "private-large", tools = false }]
```

本地模型可先检索资料，再单独调用一次 `consult_model`。参数包括最多 2 KiB 的 `question` 和最多 8 KiB 的 `evidence`。协作模型收到这些参数和固定的分析指令，输出作为待核对的建议写回原运行。调用前保存参数摘要和一次性额度。中断后恢复同一运行会沿用已消耗的额度。

必用模式在协作建议保存后才显示答复。如果编排模型提前作答，Mocon 会再请求一次只包含协作工具的编排。编排参数无效、协作服务失败或已消耗额度但缺少已保存建议时，运行显示具体失败原因。

运行可交给声明 `model_consultation` 能力的执行节点。必用模式还要求 `required_consultation` 能力，检索后协作另要求 `verified_retrieval_consultation`。执行节点配置对应的本地编排别名，并用当前租约向 `POST /v1/worker/consultation` 提交参数。家庭节点核对租约和已保存的额度，检索模式还复核问题和原文摘录，再按已授权的路由发起推理。更换协作路由的目的端后，可为新运行重新授权。

## 手机拍照请求

桌面开启共享后，可在含 `vision = true` 目标的对话路由上点 **请手机拍照** 并选择已配对设备。家庭节点保存并暂停原检查点，冻结剩余运行时间。目标手机前台显示请求内容，用户在取景、拍摄和预览后确认上传。照片作为 JPEG 附件写入原运行，单张上限 1 MiB。续跑或重试时，照片只发送给显式声明 `vision = true` 的模型目标。 [Android 操作](../android/README.md#响应拍照请求) · [iPhone 操作与验收状态](../ios/README.md#响应拍照请求)

启动运行前可以用桌面的 **手机采集授权** 选择 **拍照** 和设备，或由家庭节点管理员在 `POST /v1/runs` 正文指定 `photo_device_id`。获得授权的运行提供 `request_phone_photo` 工具。Agent 单独调用它并填写 `purpose` 后，家庭节点把请求和检查点一起保存。一次授权可请求一张照片，接管时沿用已指定的设备。手机发送、拒绝或请求过期后，工具结果随原运行续接。授权运行交给执行节点前，节点须声明 `phone_photo` 能力。

| 方法和路径 | 用途 |
| --- | --- |
| `POST /v1/runs/{id}/camera` | 管理员提交 `{"target_device_id":"…"}`，创建有效期为 15 分钟的请求。 |
| `GET /v1/camera/requests` | 配对设备读取发给自己的待处理请求。该设备也可在运行详情中读取 `photo_request`。 |
| `POST /v1/runs/{id}/camera/{request}/photo` | 目标设备提交 `{"jpeg_base64":"…"}`。 |
| `POST /v1/runs/{id}/camera/{request}/cancel` | 管理员取消，或目标设备拒绝。 |

写入请求使用 `Idempotency-Key`。等待期间暂停续跑和交接，请求取消、过期或设备撤销后可以继续。上传成功后，配对设备可在原运行打开照片。核对附件后，使用 `/resume` 或 `/handoff` 继续执行。

## 手机录音请求

在家庭节点配置本机音视频转录插件后，桌面共享运行可点 **请手机录音**，选择已配对的 Android 手机。原运行暂停并保留检查点。手机用户在前台打开请求、录制最多 15 秒、试听并点 **Send recording**。家庭节点本地转录，把 SRT 附件和转录文字写回同一运行。原始音频只用于当次转录。 [本机转录配置](plugin-spec.md#本机音视频转录)

也可以在运行前用 **手机采集授权** 选择 **录音** 和设备，或由家庭节点管理员在 `POST /v1/runs` 正文指定 `recording_device_id`。一次运行可授权一次拍照或一次录音。获准后，Agent 可以单独调用 `request_phone_recording` 并填写 `purpose`。交接前，目标执行节点须声明 `phone_recording` 能力。家庭节点在原运行中保存请求和检查点，收到录音后把口述正文作为工具结果，带时间戳的字幕保存在 SRT 附件中。用户拒绝、请求过期或设备被撤销时，原运行可带着未收到录音的结果继续。

| 方法和路径 | 用途 |
| --- | --- |
| `POST /v1/runs/{id}/microphone` | 管理员提交 `{"target_device_id":"…"}`，创建 15 分钟有效的录音请求。 |
| `GET /v1/capture/requests` | 配对设备读取发给自己的拍照和录音请求，每条带 `kind`。运行详情对目标设备提供 `recording_request`。 |
| `POST /v1/runs/{id}/microphone/{request}/recording` | 目标设备提交 `{"wav_base64":"…"}`，格式为 16 kHz、单声道、16-bit PCM WAV。 |
| `POST /v1/runs/{id}/microphone/{request}/cancel` | 管理员取消，或目标设备拒绝。 |

写入使用 `Idempotency-Key`。录音发送成功后可继续原运行或交接。请求等待期间，取消、过期或撤销目标设备后可继续执行。

## 从配对设备取用文件

在作为家庭节点的桌面端，打开 **连接设备 → 共享文件**，找到接收设备，点击 **选择文件…**。家庭节点保留所选版本，直到手动撤回、接收设备被撤销或家庭节点关闭。支持 8 MiB 以内的 UTF-8 文本、PNG 和 JPEG。

在已经加入工作区的电脑上，展开 **共享工作区 → 共享本机文件**，找到接收设备，点 **选择文件…**。共享依赖源电脑保持在线，可以在同一处撤回。手机或电脑只要已配对，就可以作为接收方，即使未安装本机模型。

Android 在发起或继续任务时点击 **Attach shared file**。iOS 和已加入工作区的电脑在输入区点击 **添加共享文件**。选中目标文件后随任务提交。之后即使共享撤回，接管该任务的设备也可读取已经保存的附件。

作为文件源的无界面设备可使用命令行。在源设备指定单个文件和接收设备的配对 ID，首次共享时按提示粘贴家庭节点的邀请。Android 用户可从任务首页点击 **Copy device ID** 获取自己的设备 ID。

```sh
mocon --share-file ./project-notes.md '<接收设备 ID>'
```

API 客户端可用自己的配对密钥请求 `GET /v1/resources`，其中 `files` 只包含此设备获准且仍可取用的文件，每条包含 `id`、`name`、`size` 和 `source`。使用这些 `id` 及新的 `Idempotency-Key` 提交 `POST /v1/runs`。

```json
{
  "prompt": "概括项目资料",
  "attachments": [{"resource_id": "<共享文件 ID>"}]
}
```

配对源设备发布时只发送文件名、字节数、SHA-256 和接收设备 ID。接收方提交任务时，源设备才上传已选文件的版本。家庭节点最多等待 12 秒，校验文件字节并再次检查授权后保存附件。传输中断时可用同一幂等键重试。要分享本机同名文件的新版本，可以撤回旧版再重新选取。

关闭桌面应用、断开工作区或按 Ctrl+C 退出共享命令时，源设备会尝试撤回授权。撤销任一相关设备也会结束授权，源设备离线时授权在最后一次发布后的 20 秒过期。客户端可通过 `GET /v1/capabilities` 的 `device_file_sharing` 发现共享能力，通过 `device_file_share_recipients` 发现接收设备列表。接收设备列表只供配对设备读取。

## 实时任务

`GET /v1/runs/{id}/events` 使用与运行详情相同的 Bearer 认证。每个 `snapshot` 事件携带完整的运行详情 JSON，客户端用新快照替换旧状态。连接建立时立即收到当前状态，运行中的后续快速变化合并发送。运行达到终态且保存完成后连接关闭。

断线时用同一运行标识重新连接，首条快照会补齐当前状态。终态流结束后若用户续跑，再打开一次流。空闲时服务每 15 秒发送 SSE 注释作为心跳。HTTPS 代理要关闭该路由的响应缓冲。客户端可用 `GET /v1/capabilities` 的 `run_events` 发现接口。

## 图片生成

在执行节点安装图片生成工作流及图片模型。客户端从 `GET /v1/capabilities` 查找 `image_generation` 为 `true` 的工作流及 `image_models`。提交任务时指定 `workflow`，可从 `image_models` 选择 `model`，省略时使用第一个可用的图片别名。请求输入为文字描述。

沿用运行事件流获取等待和完成状态。图片运行详情带 `image_generation: true`。百炼万相返回任务 ID 后，`pending_step` 显示上游排队或生成。取消会停止本机等待。中断或重启后，若 `image_resume` 为真，可用 `resume` 在原执行节点继续。已保存的上游任务 ID 可在 24 小时内续查。已发出请求但尚未保存上游任务 ID 时，重新运行会发起一次新请求。

完成后，`artifacts` 的图片条目包含 `image.mime`、`image.length` 和 `image.sha256`。通过 `/v1/runs/{id}/artifacts/{number}` 按该条目在产物列表中的顺序读取原图，支持 `HEAD`、`Range` 和 `If-Range`。 [插件配置](plugin-spec.md#图片生成工作流)

安装本机视频合成工作流后，可向家庭节点提交 `workflow = "video-composition"`。PNG/JPEG 沿用图片附件入口。PCM WAV 可以从 `POST /v1/uploads?name=audio.wav` 上传，也可以走分块上传，再将返回的 `upload_id` 放入当前任务的附件。完成后，`artifacts[].video` 提供 `mime`、`length` 和 `sha256`，同一产物接口可用 `HEAD`、`Range` 和 `If-Range` 读取 `video/mp4`。 [视频工作流](plugin-spec.md#本机视频合成工作流)

提交 `把本轮图片做成横屏视频「巡检记录.mp4」，每张显示 2 秒` 或同样格式的竖屏指令，可直接按附件顺序合成，无需配置模型。省略 `workflow` 时自动选择唯一启用的「合成本机视频」。视频通过时长核对后返回已完成的运行，客户端可沿用同一幂等键查询结果。 [合成用法](guide.md#把图片合成视频)

## 创作剧本

在家庭节点安装「创作剧本」后，可提交 `{"workflow":"screenplay","prompt":"写剧本：写两场关于暴雨后末班电台的短剧"}`。也可省略 `workflow`，由明确的「写剧本」前缀选中唯一已装的剧本工作流。宿主核对 Fountain 场景结构后保存原稿。

任务完成后向 `GET /v1/runs/{id}/artifacts/1` 请求 `.fountain`，响应类型为 `text/plain; charset=utf-8`。 [使用指南](guide.md#创作剧本)

## 模型生成视频

家庭节点安装「生成视频」和百炼万相视频模型后，`GET /v1/capabilities` 返回 `video_models`，对应的工作流条目带 `video_generation: true`。向 `POST /v1/runs` 发送 `{"workflow":"video-generation","prompt":"一台青色小机器人在桌上转身"}`。可用 `attachments` 加入一张 PNG 或 JPEG，使用 `upload_id` 或内联的 `data_base64`。省略 `model` 时，节点按是否附有图片选择文生或图生路由。

`pending_step` 显示排队和生成进度。若中断后运行带有 `video_resume: true`，从 `POST /v1/runs/{id}/resume` 续查已保存的上游任务。若供应商任务 ID 未保存，只能另起一次请求。重复提交相同幂等键和请求可取回原运行。完成后，用 `GET /v1/runs/{id}/artifacts/{number}` 读取字节，沿用 MP4 的校验值和分段读取。 [设置步骤](guide.md#模型生成视频)

## LUT 生成

在家庭节点安装「生成 LUT」后，向 `POST /v1/runs` 提交 `{"prompt":"生成暖调 LUT"}` 或 `{"prompt":"生成黑白 LUT"}`，宿主自动选择唯一匹配的工作流。也可从 `GET /v1/capabilities` 的 `workflows` 取出 `kind` 为 `lut` 的工作流标识，并传入 `workflow`。请求只需文本，无需配置模型。保存成功后返回 `complete`，可从 `GET /v1/runs/{id}/artifacts/1` 下载 `.cube`。重复提交相同的幂等键和请求会取回原运行。

## 日程文件

在家庭节点安装「创建日程文件」后，向 `POST /v1/runs` 提交 `{"prompt":"创建日程文件：2026-12-07 15:30，时区 Asia/Shanghai，持续45分钟，项目评审"}`，宿主自动选择唯一匹配的工作流。也可从 `GET /v1/capabilities` 的 `workflows` 取出 `kind` 为 `calendar-event` 的工作流标识，并传入 `workflow`。指定工作流时可使用「安排日程：」句式。请求只需文本，无需配置模型。可用 `GET /v1/runs/{id}/artifacts/1` 下载 `.ics`。时间以 UTC 写入文件，日历可按自身时区显示。重复提交相同的幂等键和请求会取回原运行。 [使用指南](guide.md#创建日程文件)

## 替换 Word 文字

在家庭节点安装「替换 Word 文字」，通过文档上传入口取得一份 `.docx` 的 `upload_id`，确认返回的 `preview` 为真。向 `POST /v1/runs` 发送 `{"prompt":"把「初稿」改为「终稿」","attachments":[{"upload_id":"上传标识"}]}`。一份原件和完整的字面替换指令会匹配唯一启用的 Word 替换工作流。也可用 `"workflow":"word-replace"` 指定工作流。完成后可从 `GET /v1/runs/{id}/artifacts/1` 下载可编辑副本。若多处匹配且没有指定全部替换，返回 `400`，该上传仍可用于修正后的请求。相同请求和幂等键可取回已完成的运行。 [文档上传](#文档上传) · [使用指南](guide.md#替换-word-文字)

可在同一个 `prompt` 中写入最多 20 项，例如 `把所有「初稿」改为「终稿」；把「部门待定」改为「质量组」`。宿主统一按原件检查，任一项无匹配、重复、重叠或需要明确指定全部替换时整批返回 `400`，可继续使用同一上传标识提交修正后的指令。

将 `prompt` 设为 `填写 Word 模板：把「客户」填为「青墨」` 可直接填写原件中的 `{{客户}}`。接口沿用 `word-replace` 工作流和产物下载地址。缺少原件、指定了重复字段或原件没有请求的字段时返回 `400`。成功结果无需模型服务。 [填写 Word 模板](guide.md#填写-word-模板)

仅安装 Word 编辑插件的家庭节点可直接接收不超过 8 MiB 的 `.docx` 原件。已启用 filens 时，上传沿用 filens 的正文提取能力。

## 修改 Excel 单元格

在家庭节点安装「修改 Excel 单元格」。通过文档上传入口提供一份不超过 8 MiB 的 `.xlsx`，再向 `POST /v1/runs` 提交 `{"workflow":"excel-edit","prompt":"把「库存」工作表的 C5:C15 填为 42，清空 D5:D15","attachments":[{"upload_id":"上传标识"}]}`。宿主直接处理原始指令，可跨工作表提交最多 20 项单元格或范围修改，合计最多 500 个单元格。完成后可从 `GET /v1/runs/{id}/artifacts/1` 下载同一份可编辑副本。任一目标无效、范围重叠或受保护时整批返回 `400`，上传可用于修正后的请求。相同请求和幂等键可取回已完成的运行。 [文档上传](#文档上传) · [使用指南](guide.md#修改-excel-单元格)

同一入口可提交 `把「库存」工作表的 D5 填入公式「=SUM(C5:C15)」`。公式与其他值可以混合提交，宿主核对生成副本中的公式后保存，工作簿由 Excel 重算。 [汇总公式用法](guide.md#修改-excel-单元格)

## 继续修改上一版 Office 文件

向 `POST /v1/runs` 提交 `{"task_id":"原任务标识","prompt":"在上一版上：把「库存」工作表的 C5 改为 77"}`。宿主在指定任务的紧邻上一轮选择唯一一份已交付的 DOCX 或 XLSX，直接执行对应编辑。可用 `workflow` 指定格式匹配的编辑插件。省略该字段时优先沿用上一轮仍启用的同类插件，否则选择唯一匹配的编辑工作流。

请求只需任务标识和文字。若上一轮未完成、缺少可编辑文件、存在多份候选或本轮同时提交新附件，服务返回 `400` 和具体原因。新副本沿用同一 `task_id`，有独立的运行和下载地址。原请求和幂等键可取回已提交的版本。 [桌面用法](guide.md#继续修改上一版-office-文件)

## 投资复盘与回测

安装 `investment-review` 后，把 UTF-8 行情 CSV 原件上传到 `POST /v1/uploads?name=prices.csv`，取 `upload_id`。向 `POST /v1/runs` 提交 `{"prompt":"回测均线：AAPL，从 2025-04-01 到 2025-04-30，均线 5 期，单边成本 10 基点","attachments":[{"upload_id":"…"}]}`。宿主按指令匹配工作流，无需模型。复盘可用 `复盘行情：从 2025-04-01 到 2025-04-30`。匹配、上传和运行沿用现有任务授权与幂等键。

`GET /v1/runs/{id}/artifacts/1` 下载复盘表或逐笔模拟成交，回测的 `/artifacts/2` 下载每日权益与买入持有基准。产物类型为 `text/csv`。 [使用指南](guide.md#投资复盘策略与交易)

## 生成板件 DXF

在家庭节点安装「生成板件 DXF」后，可向 `POST /v1/runs` 提交 `{"prompt":"生成矩形板 DXF：120×80 mm，圆角半径 6 mm，矩形开窗 18×9 mm，开窗距左边 31.5 mm，开窗距下边 14.75 mm"}`，也可显式指定 `workflow = "cad-plate"`。工具直接处理本轮文本，核对几何后保存毫米制 DXF。通过 `GET /v1/runs/{id}/artifacts/1` 下载，响应类型为 `image/vnd.dxf`。相同请求和幂等键会取回原运行。 [使用指南](guide.md#生成板件-dxf)

## 生成 KiCad 板框

在家庭节点安装「生成 KiCad 板框」后，可向 `POST /v1/runs` 提交 `{"prompt":"生成 PCB 板框：80.025×50 mm，四角孔直径 3.2 mm，孔中心距相邻边 5 mm，板厚 1.2 mm"}`，也可显式指定 `workflow = "pcb-board"`。工具直接校验几何并生成双层机械板框。可选圆角、矩形开窗、非金属化安装孔及板厚，默认板厚为 1.6 mm。运行完成后，从 `GET /v1/runs/{id}/artifacts/1` 下载 `.kicad_pcb`，响应类型为 `application/octet-stream`。相同请求和幂等键会取回原运行。 [使用指南](guide.md#生成-kicad-板框)

## JavaScript 小程序

安装「软件交付」和网页渲染组件后，向 `POST /v1/runs` 提交 `prompt`。用 `JavaScript 小程序：` 开头可自动选中工作流。在同一个字符串中添加 `验收：调用「sum」传入「[2,3]」，应返回「5」`。任务详情在保存后显示脚本验收条数，通过 `GET /v1/runs/{id}/artifacts/1` 可下载 `.js`。 [JavaScript 验收](guide.md#javascript-验收)

## 多文件网页项目

可向 `POST /v1/runs` 提交 `{"prompt":"多文件网页：做一个计数器，把样式和脚本分开"}`，由宿主选择已安装的唯一软件交付工作流，也可显式指定 `workflow = "software"`。运行完成后，用 `GET /v1/runs/{id}/artifacts/{number}` 下载 ZIP，响应类型为 `application/zip`。归档包含通过启动检查的那组源文件，重启后沿用已保存的源码。 [运行方法](guide.md#软件交付)

也可用 `创建网页平台：` 开头并在 `prompt` 后续行写 `验收：点击「加一」，应出现「计数：1」` 或 `验收：刷新页面，应看到「计数：1」`。宿主执行操作并核对页面状态，全部通过后保存源码。失败时生成流程收到具体失败步骤，运行详情显示已通过的验收条数。下载 ZIP 后可用 `mocon --open-project` 在本机运行。 [验收写法](guide.md#网页验收) · [运行网页平台](guide.md#创建网页平台)

用 `创建共享网页平台：` 开头可要求项目使用服务端数据。在 `prompt` 加入 `验收：在新浏览器会话中打开页面，应看到「SP-42」` 可核对同一运行服务中的数据是否跨浏览器会话可见。验收使用临时项目数据。下载 ZIP 后，用桌面或 CLI 启动个人的本机项目服务。 [共享网页平台](guide.md#创建共享网页平台)

任务详情以产物的 `shared_project: true` 表示项目带共享数据。配对客户端在运行完成并保存后，可从产物接口获取项目 ZIP。用 `GET /v1/runs/{id}/artifacts/{number}/project-state` 读取家庭节点数据，`PUT` 提交原版本和更新后的 `data`。版本冲突返回 `409` 和最新快照。接口接受家庭节点管理员和已配对设备的认证。配对桌面和 Android 在本机打开网页，由原生工作区转发状态请求，配对密钥保存在应用内。状态存储沿用家庭节点按项目源码创建的数据文件。 [项目数据结构](plugin-spec.md#共享网页平台)

### 填写 PDF 表单

家庭节点装有「填写 PDF 表单」及 filens 边缘组件时，工作流条目带 `pdf_form: true`。把一份 PDF 用现有上传入口传给节点，再向 `POST /v1/runs` 提交 `{"workflow":"pdf-form","prompt":"填写公司名称并勾选已确认","attachments":[{"upload_id":"…"}]}`。只看字段时在 `prompt` 说明。成功产物带 `document: "pdf"`，原字节走 `GET /v1/runs/{id}/artifacts/{number}`，响应类型为 `application/pdf`，可按 `ETag` 和字节范围读取。 [使用指南](guide.md#填写-pdf-表单)

明确字段全名时，可以把 `prompt` 写成 `PDF 表单：填写「公司」为「青墨」；勾选「已确认」`，或用 `PDF 表单：列出表单字段` 保存字段目录。家庭节点直接处理原话和这一份 PDF，无需模型。处理中其他读取仍可进行，回读成功后才提交任务并消耗上传标识。相同的幂等请求可取回原运行。字段无效时可使用同一上传标识修正后再试。

### PDF 排版

家庭节点安装并配置「PDF 排版」后，可向 `POST /v1/runs` 提交 `workflow: "pdf-report"`。新建时描述标题、正文及所需的表格或段落。重排时在 `attachments` 中提供 PDF 的 `upload_id`，在 `prompt` 中指定原页。产物标记 `document: "pdf"`，可在现有产物接口按字节读取。 [使用指南](guide.md#pdf-排版)

### 识别网页表单

家庭节点配置公开网页渲染并安装工作流后，能力条目带 `web_form_inspection: true`。向 `POST /v1/runs` 提交 `workflow: "web-form-inspection"`，在 `prompt` 中只填公开网址或使用「检查表单：网址」。任务入口沿用已配置的对话模型路由。直接检查期间模型请求为零，生成的「网页表单字段.txt」可从运行详情的产物条目读取。带解释要求时使用模型问答。 [使用指南](guide.md#识别网页表单)

### 网页表单预填

安装并配置工作流后，能力条目带 `web_form_prefill: true`。向 `POST /v1/runs` 提交 `workflow: "web-form-prefill"`，在 `prompt` 中填公开网址，并在 `attachments` 中添加一份 TOML 模板。可用 `name` 和 `text` 内联提交，或引用已上传的 `upload_id`。任务沿用已配置的对话模型路由，执行时模型请求为零。匹配结果在运行详情的「网页表单待填清单.txt」，按共享任务的现有权限读取。 [模板示例](guide.md#网页表单预填)

### 交互式表格

安装工作流后，能力条目带 `interactive_table: true`。向 `POST /v1/runs` 提交 `workflow: "interactive-table"` 和任务描述，可沿用附件入口。运行详情的 `artifacts[].table` 包含 `title`、`columns` 和带类型的 `rows`，等待用户答复时也能读取。客户端对表格做本地筛选和排序，提交选择时沿用运行的 `answer` 接口。 [等待补充](#等待补充) · [使用指南](guide.md#交互式表格)

### 代码补丁

家庭节点绑定 Git 文件快照后，配对设备可用 `POST /v1/runs` 提交 `{"prompt":"修复这个函数的边界条件","workflow":"code-patch"}`。运行详情的 `project_context.revision` 为选定提交，`project_context.files` 给出获授权路径和文件哈希。已配置 Git 和同版本工作流的执行节点可接管。成功后，用 `GET /v1/runs/{id}/artifacts/{number}` 下载已通过适用性检查的补丁。 [配置与操作](guide.md#代码补丁)

项目资料包授权新建文件时，`project_context.new_files` 给出可创建的确切路径。手机和桌面仍用自然语言描述要新增的文件和内容。新增文件与现有文件修改可包含在同一补丁中，沿用同一套项目测试和写回接口。

家庭节点启用项目的 `[verify]` 后，本机及跨设备接管的代码补丁任务在项目测试通过时同时保存补丁和 `patch-test-N.txt`。接管时由家庭节点按当前租约验收，家庭节点核对补丁摘要和对应报告。需要重新验证已有补丁时，可通过 `POST /v1/runs/{id}/verify-patch` 对已完成的运行提交 `{"artifact":1,"expected_rev":123}`。产物序号从 1 开始，`expected_rev` 取自运行详情的 `revision`。请求使用已配对设备凭据或家庭节点管理凭据，HTTP 客户端可为准备与测试预留 75 秒。响应包含 `passed` 和更新后的 `run`。同一补丁重复验证时，`patch-test-N.txt` 保存最新日志，原任务和补丁产物保留。旧版本请求返回 `409`。

发起设备断线后，已开始的测试继续运行。设备恢复连接后可从运行详情或原产物接口读取日志。

管理员在家庭节点管理入口用 `GET /v1/runs/{id}/artifacts/{number}/writeback` 预览目标文件、实际工作区路径、Git 基线和补丁摘要。审核后，向同一路径 `POST`，提交预览返回的 `expected_rev`、`base_commit`、`patch_sha256`、`destination`，并设置 `confirm: true`。Git HEAD 和目标文件都要与预览一致，目标文件的暂存修改也会拒绝写回。配对设备可以读取写回记录。

成功结果包含 `receipt`。宿主以 `patch-writeback-N.json` 将它保存在原运行，并在重复确认时返回已有记录。若工作区已包含精确的补丁结果，记录状态为 `already_present`。回执包含补丁摘要和工作区路径摘要。

## 本机文本插件

`GET /v1/capabilities` 中的工作流 `kind` 为 `text-tool` 时，可向 `POST /v1/runs` 提交 `{"workflow":"text-stats","prompt":"统计以下文本：项目 评审"}`。插件直接收到完整的 `prompt` 字符串。任务只接收文本，保存结果后返回 `complete`，可从运行快照预览结果，或通过 `GET /v1/runs/{id}/artifacts/1` 下载 `plugin-result.txt`。使用相同请求及幂等键可取回原运行。 [插件清单](plugin-spec.md#wasm-文本工具)

## 等待补充

`GET /v1/capabilities` 的工作流条目中，`ask_user` 表示可请求补充信息。运行进入 `waiting_input` 时，当前 SSE 流发送带 `question` 的快照后关闭。展示 `question.text`，并向 `POST /v1/runs/{id}/answer` 提交 `{"id":1,"answer":"仓库主管"}`，其中 `id` 取自 `question.id`。发送时带 `Idempotency-Key`，重试复用相同键和参数。问题失效或已经回答时，新请求返回 `409`。

存在 `question.options` 时，按原顺序展示选项。单选直接用选项文本作为 `answer`。`question.multi_select` 为 `true` 时，提交非空数组，如 `{"id":2,"answer":["数量","日期"]}`。选项无效、重复或答案类型不匹配时返回 `400`，问题仍可继续回答。

能力条目中的 `structured_form: true` 表示结构化表单工作流。存在非空 `question.fields` 时，按顺序展示每个字段的 `label`、`kind`、`required` 和单选 `options`。提交格式为 `{"id":2,"answer":{"fields":{"quantity":3,"urgent":false}}}`。`fields` 对象使用字段 `id` 作键，可以省略选填项。整数和布尔值使用 JSON 数字和布尔值。缺少必填项、出现未知键或值类型不匹配时返回 `400`，原问题仍可回答。 [工作流规范](plugin-spec.md#工作流插件)

存在 `question.plan` 时，按顺序显示其中的执行步骤。确认时提交 `{"id":2,"answer":{"action":"approve"}}`。要求调整时提交 `{"id":2,"answer":{"action":"revise","feedback":"先核对交期"}}`。新的计划会带新的 `question.id`，客户端使用该编号确认当前版本。工作流的 `plan_review` 字段表示启用了这项能力。

工作流条目的 `artifact_review: true` 表示产物须审阅。存在 `question.review_artifacts` 时，按数组里的序号打开当前运行的产物，序号从 1 开始。确认与退回沿用 `approve` 和 `revise`。确认后无需再次请求模型，完成快照的 `approved_artifacts` 记录同一批版本。退回后，新草稿产生新的 `question.id`。旧审阅编号返回 `409`。 [草稿审阅](guide.md#确认草稿交付)

成功后用原运行标识重新订阅。等待状态可跨重启保存，答复后沿用暂停前的模型、附件和剩余预算。调用 `/cancel` 可以结束等待。

## 原文引用

用 `核对摘要：` 或 `核对网页摘要：` 提交任务后，可从完成运行下载 `核对摘要.md`。网页快照的引用为 `mocon-web:<source>/<sha256>/<line>`，其中来源号和行号从 1 开始。`GET /v1/runs/{id}/source?ref=…` 校验原运行的来源号及正文散列，返回已保存的行、网页原地址和截断状态。加上 `file=true` 可读取本次保存的网页正文。 [核对摘要](guide.md#核对摘要)

打开回复中的引用时，用当前回复的运行标识请求 `GET /v1/runs/{id}/source`，将原样的 `mocon-attachment:1/76`、`mocon-library:记录编号/附件序号/正文行号`、`mocon-context:文件编号/SHA-256/正文行号` 或 `mocon-memory:编号/版本` 作为 URL 编码后的 `ref`。文件序号与正文行号从 1 开始。资料库引用每次都核对本轮是否检索过该附件、来源任务是否仍在资料库中。项目资料引用核对当前运行保存的文件散列。记忆引用还核对当前工作流是否召回过该版本，响应带 `source_run_id` 和来源行摘录。无效或已撤销的来源返回 `404`，格式错误返回 `400`。

JSON 响应含 `name`、`attachment`、`line`、`text`、`truncated`、`format`、`location` 和 `preview`。`location` 可为 `{"kind":"page","page":12}`、`{"kind":"slide","slide":3}`、`{"kind":"cell","sheet":"采购","cell":"B5"}` 或 `null`，普通文本可用 `line` 定位。响应最多返回引用行开头 2048 字。

`preview` 为真时，同一 URL 加 `file=true` 可读取已保存的 PDF、Word、Excel 或 PPTX 版式副本，随后由客户端按页码、幻灯片编号或单元格定位。只有正文的附件仍能回查引用行。客户端可用 `GET /v1/capabilities` 的 `source_preview` 发现接口。

项目资料的引用响应另含 `project_id`、`revision` 和 `sha256`。用 `file=true` 获取该次运行保存的完整 UTF-8 文本。能力接口的各工作流和运行详情都可带 `project_context`，提供资料包标题、版本、文件编号、文件名及散列。 [项目资料包](guide.md#项目资料包)

`source_preview_ranges` 表示版式副本和项目原文支持按字节读取。`HEAD` 对 `file=true` 返回完整文件的 `Content-Length`、`Accept-Ranges: bytes` 和 `ETag`。`ETag` 是带双引号的完整内容 SHA-256 十六进制值。

客户端可用 `Range: bytes=0-65535` 读取第一段，随后提交 `Range: bytes=65536-` 及原 `ETag` 作为 `If-Range` 继续读取。成功返回 `206` 和 `Content-Range`。支持起止范围、读到文件末尾和读取末尾若干字节。越界返回 `416` 与 `Content-Range: bytes */总字节数`。`If-Range` 不匹配、范围格式不识别或请求多段范围时，返回完整内容和 `200`。文本分段也按字节计算，客户端合并后按 UTF-8 解码。

每段请求都检查原引用及当前资料库授权。客户端下载后可用 `ETag` 核对完整文件的 SHA-256。 [资料库引用](#本地资料库)

「回查本段对话」返回 `mocon-conversation:记录编号/prompt/行号` 或 `mocon-conversation:记录编号/reply/行号`。用产生该引用的当前运行请求同一原文接口。结果带 `text`、`role`、`line` 和原对话的 `source_run_id`，可用 `GET /v1/runs/{source_run_id}` 打开整条问答。未由本轮检索返回的引用和跨任务引用返回 `404`。 [回查本段对话](guide.md#回查本段对话)

在原任务中续问时，模型可按本次运行的历史产物编号读取已授权版本的正文。接管节点通过 `POST /v1/worker/history-artifact` 传入 `lease` 和 `read`。`read` 包含从 1 开始的 `number` 及可选的 UTF-8 字节 `offset`。家庭节点校验当前租约和已预留的工具调用后，返回最多 24 KiB 的正文页，编号沿用本运行检查点。 [续改历史产物](guide.md#续改历史产物)

## 预制流程

`GET /v1/prepared` 返回本机已经安装的预制包，包括 ID、版本、摘要、输入定义和所需工具。支持一句话调用的版本返回 `commands`，包含幂等写入的版本返回 `write_step`。

管理员通过 `PUT /v1/prepared/{id}/{version}` 上传文件原文并提供 `X-Mocon-Package-Sha256`。包上限为 64 KiB。首次安装返回 `201`，重复安装完全相同的文件返回 `200`，同版本不同内容返回 `409`。

用 `POST /v1/prepared/{id}/{version}/run` 执行已安装版本。请求头带上该版本的 `X-Mocon-Package-Sha256`，请求正文是包声明的输入对象。成功响应给出 `id`、`version`、`sha256` 和 `result`。配对设备可以列出和运行已安装流程。执行资料库字面检索和原文回查时，沿用当前资料库权限和来源校验。 [发布与复跑](prepared-workflows.md)

预制包可在步骤中声明 `when`，按输入或前序结果决定是否调用。条件未满足时，该步骤的结果引用返回 `null`，后续步骤仍按包定义执行。 [步骤条件](prepared-workflows.md#包契约与外部-agent)

只读 MCP 步骤可声明 `"on_error":"continue"`，把工具明确返回的拒绝记录为带 `ok` 和 `error` 的步骤结果，供后续条件选择备用步骤。成功时该步骤的原始工具结果位于 `value`。 [备用分支](prepared-workflows.md#包契约与外部-agent)

用 `POST /v1/prepared/{id}/{version}/command` 可以在同一个固定版本上提交一句 UTF-8 文本。例如 `查资料「验收期限」并打开原文` 对应 `library-lookup` 1.1.0。请求头仍带上该版本的摘要，权限和响应格式与 `/run` 相同。句式或输入无效时返回 `400`，契约或摘要变动返回 `409`。

管理员可用 `GET /v1/prepared/mcp/{id}/contract` 检查已按 `prepared-mcp.toml` 授权的工具。返回 `capability`、`schema_sha256`、`tool`。含外部能力的流程执行前检查所有工具契约，同一运行复用发现契约的会话。定义变化返回 `409`。外部 MCP 调用由管理员入口执行。声明幂等写入的包需要单独的本机 stdio 绑定授权。 [外部绑定示例](prepared-workflows.md#绑定外部-mcp-工具)

## 创建知识库网页

在家庭节点安装「创建知识库网页」，向 `POST /v1/runs` 发送 `{"prompt":"创建知识库网页：设备验收","attachments":[{"name":"复检计划.txt","text":"SP-42 周五复检"}]}`。也可指定 `workflow = "library-site"`，或用 `upload_id` 提交已提取出正文的文档。一次接受 1–5 份有正文的资料，正文合计最多 2 MiB。

任务完成后，从 `GET /v1/runs/{id}/artifacts/1` 下载离线 HTML，响应类型为 `text/html; charset=utf-8`。重试同一请求和幂等键可取回原运行，历史网页使用已保存的附件正文。 [使用指南](guide.md#创建知识库网页)

### 导出已建知识库

`GET /v1/capabilities` 的 `library_site_export` 为真时，管理员或仍有效的配对设备可向 `POST /v1/tasks/{id}/library/site` 提交 `Content-Type: text/plain; charset=utf-8`，正文写 `导出当前知识库为网页`。成功时返回 `text/html; charset=utf-8`、`Content-Disposition: attachment; filename="knowledge.html"` 和 `Cache-Control: no-store`。

`GET /v1/tasks/{id}` 的顶层 `library_site_export` 表示家庭节点已启用导出且该任务当前在资料库中。客户端用它显示导出操作。实际下载仍会重新核对授权。

接口只读取指定任务已保存的附件正文，最多 50 份，正文合计至多 2 MiB。指令无效或库的正文超限返回 `400`，请求体超过 4 KiB 返回 `413`，请求类型错误返回 `415`。任务移出资料库后返回 `404`。已下载的 HTML 可独立离线打开。

## 本地资料库

安装「本地资料检索」工作流后，`GET /v1/capabilities` 的 `library_search` 为真。任务列表和详情的 `in_library` 表示当前授权。向任务的 `/library` 路径提交 `{"included":true}` 加入资料库，提交 `{"included":false}` 移出。`GET /v1/library/tasks` 使用与任务列表相同的分页字段。

`paired_library_search` 表示配对设备可调用 `POST /v1/library/search` 和 `GET /v1/library/source`。查看资料库成员及修改授权使用家庭节点管理员密钥。 [Android 本地资料库](../android/README.md#检索本地资料库) · [iOS 本地资料库](../ios/README.md#检索本地资料库)

提交 `/v1/runs` 请求时，可以在 `prompt` 写「创建知识库：验收资料」并附上可读取的资料。`GET /v1/capabilities` 的 `max_library_files` 表示创建知识库时可一次提交的文件数，整批保存的正文和预览合计最多 80 MiB。内联请求仍受 HTTP 请求体大小限制。宿主沿用任务入口的权限和幂等规则，整批保存成功后返回已完成的运行。

配对设备可按 `library_upload_formats` 选择可检索的资料。在 `POST /v1/upload-sessions` 的文档元数据里加 `"library": true`，继续用原有的分块上传和完成接口，再把各文件的 `upload_id` 和自然语言建库指令一次提交。家庭节点只接受有正文的文件，单独为这类暂存保留最多 50 份正文和预览，总计最多 80 MiB。完成返回的 `task_id` 可作为 `POST /v1/library/search?task_id=…` 的查询参数，将结果限定在该已授权任务。

对 `/v1/library/search` 使用 `Content-Type: text/plain; charset=utf-8`，正文可直接写「请在资料库里找一下 SP-42。」或「按含义检索：设备掉线后如何恢复」。结果包含原文片段和 `citation`。

工作流条目里的 `library_semantic` 表示已配置本机嵌入后端。向 `/v1/library/search` 提交 `{"keyword":"设备掉线后如何恢复","semantic":true}` 会在字面匹配的基础上补充语义命中。响应的 `semantic` 为 `indexing` 时可继续发送搜索请求推进索引，为 `ready` 时表示当前已授权正文的索引已建立，为 `unavailable` 时返回已有的字面匹配。两种命中均使用 `citation` 打开原文。 [配置](plugin-spec.md#工作流插件)

查询可提交 `{"keyword":"连续原文短语"}`，或提交 `{"keywords":["SP-42","复检"],"limit":5}`。多词模式要求同一附件包含所有词，优先返回共现的正文行。`keywords` 可含 1–6 个词或短语，`limit` 默认为 5，最多为 10。检索直接读取本地 SQLite。返回的 `hits` 含文件名、原文片段、`source_run_id` 和 `citation`，`truncated` 表示还有命中。

至少三个字符的词可用本地三字索引筛选候选。宿主在查询时逐批填充索引，并把未索引的已授权附件也纳入原文匹配。撤权后的后续请求只返回当前有权查看的资料。 [检索插件](plugin-spec.md#工作流插件)

打开命中项时，把 `citation` 原样做 URL 编码后传给 `/v1/library/source`，返回字段沿用原文接口。有版式副本时可加 `file=true` 整体或分段读取。移出资料库会撤销该入口的访问权限，后续模型请求也会重新检查本轮使用过的资料。 [原文引用](#原文引用)

## 离线 Wiki 检索

`/v1/capabilities` 的工作流条目以 `offline_wiki: true` 标注已配置的 Wiki。配对客户端或管理员可向 `/v1/wiki/{id}/search` 提交 `{"query":"关键词"}`，使用其中的工作流 ID。返回 `articles`，每项包含 `title`、`text`、`book`、`edition`、`path`、`sha256` 和 `truncated`。该接口直接查询回环上的 Kiwix，工作流运行时也可调用同一检索。 [Kiwix 配置](plugin-spec.md#离线-wiki)

经运行保存的 `mocon-wiki:<sha256>/<line>` 引用可通过 `/v1/runs/{id}/source` 读取。`file=true` 返回整段已保存正文并支持 HTTP 字节范围。打开引用时从原运行的持久化快照读取，Kiwix 停止服务时仍可查看。

## 运行诊断

安装 `mocon --plugins install run-diagnostics` 并执行 `mocon --plugins reload` 后，`GET /v1/capabilities` 返回 `run_diagnostics: true`。运行详情返回 `diagnostics_available: true`，手机据此显示诊断入口。管理员和已配对设备可请求 `GET /v1/runs/{id}/diagnostics`。停用插件时接口返回 `404`。

报告包含 `run_id`、`revision`、运行 `status`、所有已记录步骤的 `counts`，以及按记录顺序排列的最近 24 条 `steps`。有较早的同类步骤时，把 `next_before` 原样传为 `before` 读取上一页。可用 `failures_only=true` 查找整次运行里未收到响应或返回非 2xx 的模型请求，以及失败的工具调用。翻页时沿用相同筛选，`omitted_steps` 为该筛选下剩余的较早步骤数。筛选和分页均保留原步骤编号，`counts` 仍统计整次运行。

单条步骤提供编号和自当次执行开始经过的毫秒数。模型步骤另含上游名称、模型名、HTTP 状态和响应头延迟，工具步骤另含显示名称和结果是否成功。续跑后的 `elapsed_ms` 从续跑起算。有检查点时，`checkpoint` 提供模型轮次、路由、工具、续跑及用量计数。旧运行缺少活动或检查点时，相应字段为空数组或 `null`。报告省略提问、回复、原始错误、工具参数、结果正文和附件。 [插件配置](plugin-spec.md#运行诊断)

`checkpoint.reported_tokens` 是当前运行中上游已报告的累计 Token。上游没有提供用量时为 `null`。Android 和 iOS 在已有诊断页显示此数值，翻页和筛选使用同一运行的累计值。

启用「上游错误诊断」时，能够归因的模型步骤附带 `failure`。枚举值为 `quota_exhausted`、`rate_limited`、`context_too_long`、`authentication`、`timeout`、`connection_failed` 或 `unavailable`。独立代理的 `GET /stats` 和家庭节点的 `GET /v1/model-routes` 还通过供应商的 `last_failure` 显示最近一次尝试的原因。 [归因规则](plugin-spec.md#上游错误诊断)

当这次运行所用的对话别名在家庭节点上有已知上游位置或异常时，报告附带 `home_route`。`locations` 按当前上游顺序列出 `local`、`cloud` 或未知的 `null`。`issues` 中每项给出从 1 起算的 `position`，并返回 `credentials_unavailable`、`backoff_ms` 及打开或半开的 `circuit_breaker`。位置和异常以读取报告时的家庭节点快照为准。已开通运行诊断的配对设备可看到这一别名的顺位和状态。完整的供应商和路由清单由管理员接口提供。

安装 `mocon --plugins install prompt-guard` 并重新加载后，`GET /v1/capabilities` 返回 `prompt_guard: true`。模型通过附件、历史产物、项目资料、网页、Wiki 或资料库工具读取到疑似提示注入文本时，工具回执会带安全标记。原文接口、预览和保存内容不变。停用插件后不会再添加标记。

安装 `mocon --plugins install knowledge-review-all` 和计划任务插件，并在知识页插件清单中启用 `review = true` 后重新加载，`GET /v1/capabilities` 返回 `knowledge_review_all: true`。家庭节点会创建一个每日全库巡检计划，从最久未复核且有网页来源的知识页开始复用现有引文检查。停用插件会移除该插件创建的计划，用户创建的单页复核计划不受影响。

### 工作流运行历史

启用「运行诊断」时，`GET /v1/capabilities` 返回 `workflow_run_history: true`。管理员和已配对设备可请求 `GET /v1/workflows/{id}/runs`，其中 `id` 为保存的工作流标识。停用插件时返回 `404`。

响应包含 `workflow`、`runs` 和 `next_before`。运行按记录从新到旧排列，每页最多 20 条。下一页将非空的数字游标作为 `before` 传回。`failures_only=true` 在分页前筛出失败的尝试。只有保存了工作流标识的运行可通过此接口检索，已归档任务也参与查询。

每项提供 `run_id`、`task_title`、`model`、`status`、触发来源 `trigger` 和真实重跑标记 `retry`。新建运行还会带 Unix 秒 `started_at`，结束后带 `completed_at` 和 `duration_ms`，旧记录没有计时字段。来源包括 `manual`、`scheduled`、`webhook` 和 `file_change`。桌面、Android 和 iOS 通过 `GET /v1/runs/{run_id}` 打开原运行。运行详情在诊断插件开启且保存了合法工作流标识时带 `workflow_run_history: true`，客户端据此显示当前工作流的历史入口。

### 技能复盘候选

同时启用「评测报告对照」和「任务复盘」时，`GET /v1/capabilities` 返回 `skill_review_candidates: true`。管理员和已配对设备可请求 `GET /v1/skill-review/candidates`，按技能标识和恢复点中的版本指纹返回未归档失败运行，以及同一技能版本最近两个独立任务的完成对照。每页最多 12 项，使用 `next_before` 继续读取。结果只返回运行标识、任务标题、轮次、技能标识和版本指纹，不返回提问、回复、附件或技能正文。客户端通过原运行接口打开证据，复盘草稿仍需用户在原任务中确认后发送。

### 运行后改进候选

启用 `reflection-review.toml` 后，`GET /v1/capabilities` 返回 `reflection_candidates: true`。管理员和已配对设备可请求 `GET /v1/reflection/candidates`。每页最多 12 项，使用 `next_before` 继续读取。响应中的每项包含 `run_id`、`task_id`、`title`、`workflow`、`revision`、`failure` 和 `successful_runs`。`revision` 没有保存技能版本时为 `null`，`successful_runs` 统计同工作流的其他完成运行。

该接口只读并排除已归档任务。它不会调用模型或修改 Skill，复盘仍由用户从原运行进入「任务复盘」工作流完成。插件停用时接口返回 `404`。

### 运行时指标

启用 `runtime-metrics.toml` 后，`GET /v1/capabilities` 返回 `runtime_metrics: true`。管理员和已配对设备可请求 `GET /v1/runtime/metrics`。响应包含 `runs` 状态计数、`duration_ms` 的样本数、平均值和 P95、节点 `uptime_seconds`、`execution`、`queued_runs` 以及按供应商分组的模型代理状态。运行计数和耗时读取最近 2,048 条边缘运行，接口不启动后台采样，也不保存额外指标库。

### Companion 监控

启用 `companion-monitor.toml` 后，`GET /v1/capabilities` 返回 `companion_monitor: true`。`GET /v1/companion/sessions` 返回最近 20 个运行会话，使用 `next_before` 翻页。每项包含运行标识、任务、工作流、模型、状态、起止时间、耗时和活动数量。

`GET /v1/companion/sessions/{id}` 返回同一运行的完整快照。`GET /v1/companion/sessions/{id}/events` 返回活动类型、步骤编号、耗时和脱敏活动摘要。`GET /v1/companion/alerts` 从失败和等待补充状态生成告警，告警不会写入数据库，也没有确认状态。停用插件时这些接口返回 `404`。

### 上下文缓存

启用 `context-cache.toml` 后，`GET /v1/capabilities` 返回 `context_cache: true`。`GET /v1/context-cache` 返回条目数、占用、命中和未命中，并标明 `persistent`。`PUT /v1/context-cache/{key}` 写入 `{ "value": "...", "ttl_seconds": 60 }`，`GET` 读取，`DELETE` 删除。默认缓存只保留在当前边缘进程内。清单设置 `persistent = true` 时，重启后恢复未过期条目，磁盘层不写入运行历史。

### 家庭节点状态

启用「运行诊断」后，能力接口返回 `node_health: true`。管理员和已配对设备可请求 `GET /v1/node-health`。停用插件时返回 `404`。

快照包含 `uptime_seconds`、`execution`（`idle`、`running` 或 `pending_save`）、`queued_runs` 和 `queue_limit`。排队插件停用时 `queue_limit` 为 `null`，`queued_runs` 仍反映保留的待执行记录。`default_chat_configured` 取自本机默认别名及凭据的配置检查。上游退避与熔断见模型路由诊断。

`data_available_bytes` 是家庭节点进程在数据目录所在卷上可用的字节数。`process_resident_bytes` 是家庭节点进程的常驻内存字节数，Windows 使用工作集大小。每次查询按需取样，平台不支持或读取失败时省略对应字段。

运行诊断清单开启 `node_history` 时，快照还包含按采样时间从早到晚排列的 `recent_samples`。每条有节点启动后经过的 `uptime_seconds`，和系统能提供的 `process_cpu_percent`、`process_resident_bytes`。CPU 使用相邻两次采样间进程累计 CPU 时间的差值，100% 相当于占用一个逻辑核心。首条采样通常只有内存。历史每 30 秒更新一次，最多 20 条，停用采样时省略 `recent_samples`。 [插件配置](plugin-spec.md#运行诊断)

## 模型路由诊断

`GET /v1/capabilities` 的 `model_route_diagnostics` 表示边缘进程已配置模型路由。`GET /v1/model-routes` 返回 `routes` 和 `providers`。前者按别名列出上游目标及顺序，后者按供应商名称列出实际转发的次数、收到成功状态的次数、最近一次 HTTP 状态和响应头延迟。

已标记本地或云端的供应商在 `providers` 和独立代理 `GET /stats` 中返回 `location`。值取自显式配置，或从回环地址推断为 `local`。位置未知时省略该字段。 [模型插件](plugin-spec.md#模型插件)

启用「供应商维护」后，已暂停的供应商在家庭节点的 `providers` 和独立代理的 `/stats` 中带 `paused: true`。桌面托管的家庭节点即时应用桌面保存的维护设置，启用运行诊断时，配对设备可在对话运行的 `home_route.issues` 看到暂停的上游顺位。新请求的候选均因维护暂停时，代理返回 `503`。 [维护清单](plugin-spec.md#供应商维护)

供应商启用熔断后，该条目的 `circuit_breaker` 包含当前状态、连续失败次数和剩余冷却时间。恢复探测进行中时返回 `probing: true`。当前聊天路由正在退避的供应商返回 `backoff_ms`，配置凭据不可用时返回 `credentials_unavailable: true`。这些状态按当前进程中的供应商记录，同一供应商的多个别名共享。转发计数以实际发出的上游调用为准。 [熔断配置](plugin-spec.md#上游熔断)

用户主动检测时，客户端向 `POST /v1/model-probe` 发送 `{"provider":"plugin/ollama"}`。已配置的供应商返回 HTTP 200，结果中的 `state` 为 `http`、`credentials_unavailable`、`timeout` 或 `connection_failed`。`http` 带上游 HTTP `status` 和 `latency_ms`。供应商名称未配置时接口返回 HTTP 404。探测结果保留原始 HTTP 状态，转发统计只记录实际模型请求。模型列表返回 2xx 仅表明列表可访问。

加入 `"include_models":true` 后，成功解析的列表返回 `state: "catalog"`、`models` 和 `next_cursor`。用同一供应商和非空 `next_cursor` 作为下次请求的 `cursor` 可读下一页。响应失效、格式不符或单页正文超过 1 MiB 时，返回 `invalid_catalog`。不合法的游标返回 `invalid_cursor`。查询复用供应商配置和管理权限。复制的 ID 可填进模型插件，任务所需的工具和视觉能力由操作者按模型实际能力声明。 [Blue 模型发现](https://github.com/IceWhaleTech/ZimaOS-Blue/blob/1fdd70ac13bee2ecf7451d7b9f4cc3dfb2ebc1db/server/internal/providerpool/discovery.go)

供应商提供有效的 Token 上限时，`model_limits` 按本页模型 ID 提供 `context_window`、`max_input_tokens`、`max_output_tokens` 中已知的字段。输入上限和总上下文窗口分别展示。只有大于零且在 32 位无符号整数范围内的数值会进入目录。缺失或无效字段会省略，`models` 仍保留可用 ID。同页重复模型采用首条带有效上限的记录。目录值供操作者配置路由时核对。 [Gemini 模型列表](https://ai.google.dev/api/models) · [Anthropic 模型列表](https://platform.claude.com/docs/en/api/models/list)

启用「模型验证」后，独立代理和家庭节点的本机客户端可向 `POST /v1/model-verification` 提交 `{"route":"ollama/local","index":0}`。`route` 是已配置的路由别名。`index` 从零开始，省略时为 `0`。找不到指定目标或插件停用时返回 `404`。家庭节点尚未配置模型时返回 `409`。家庭节点只接受本机管理员凭据，独立代理沿用其回环监听和客户端认证。

对已选目标的验证结果返回 HTTP `200`，含 `provider`、`model`、`protocol`、`request_url`，以及 `chat` 和 `tools` 两个阶段。`request_url` 由配置的根地址和协议构造。每个已运行阶段返回 `elapsed_ms`、最后一条请求的 `http_status` 和 `error`。未收到 HTTP 响应时 `http_status` 为 `null`，通过时 `error` 为 `null`。对话失败或该目标未启用工具时，`tools` 为 `null`。对话收到 `404` 或 `405` 且配置的根地址以 `/chat/completions`、`/responses` 或 `/messages` 结尾时，响应附带 `suggestion.base_url` 和 `suggestion.protocol` 供手动核对。验证使用固定示例和临时口令，响应只含配置地址、阶段信息和有限的错误描述。 [模型验证插件](plugin-spec.md#模型验证)

配置为 `openai-chat` 或 `openai-responses` 时，如果对话收到 `400`、`404`、`405`、`422` 或 `501` 且无需提示修正根地址，会在同一根地址用相同凭据和模型试一次另一种协议。结果包含 `alternative.protocol`、`alternative.request_url` 和 `alternative.chat`。备选必须返回可解析的对话正文才会生成协议切换建议。该结果只验证对话。切换后可再验证工具。

## 模型用量

启用「模型用量」插件后，`GET /v1/model-usage` 返回 `models`，每项包含 `provider`、`model`、`operation`、`responses`、`with_usage`、`interrupted` 及 Token 累计值。只统计选定上游返回成功状态的响应。`responses` 统计已确认结束的响应，`with_usage` 统计其中含至少一个有效用量字段的响应。无法确认结束的响应计入 `interrupted`。未知的 Token 累计值返回 `null`。独立网关的 `GET /usage` 使用同一格式。

两条接口都支持 `period=all`、`today`、`7d` 和 `30d`，响应的 `period` 回显选定范围。默认 `all`。近 7 天、近 30 天包含当前 UTC 日。旧版累计用量保留在 `all`，有日期的统计从升级后新写入的数据开始。

使用 `period=custom&from=2026-11-01&to=2026-11-30` 可查看指定范围，起止日期均包含在内，按 UTC 计算。响应回显 `from` 和 `to`。自选范围允许只查一天。日期缺失、无效、颠倒，或与预设范围一起使用时，接口返回 `400`。

可用 `provider` 和 `model` 精确匹配供应商和上游模型，留空代表全部。`daily=true` 按 UTC 日拆分同一组供应商、模型和操作，每行的 `date` 为 `YYYY-MM-DD`，按日期从新到旧排列。旧版累计行排在最后，省略 `date`。例如 `/v1/model-usage?period=7d&provider=local&daily=true`。

`daily=true` 同时返回 `days`，按相同筛选条件汇总每个有记录的 UTC 日期。`total_tokens` 只合计已上报的总 Token，无已报告值时为 `null`。`estimated_costs` 按币种合计可估算的模型行，无匹配费率或缺少必要计数的用量不计入金额。日期未知的旧记录仍在 `models` 中，无法计入每日汇总。

加 `spikes=true` 时响应附带 `spikes`，每条有 `date`、`total_tokens`、`baseline_tokens` 和 `ratio`。分析沿用当前日期、供应商和模型筛选。每天只汇总已报告的总 Token，日期未知的旧记录和当天全无总量的记录不参与。用此前最近 7 个有总量的 UTC 日求平均，至少需要 3 日且平均值须大于 0。当天至少 50,000 Token 且达到基线的 2.5 倍才列出，按倍数降序最多返回 8 天。加 `daily=true` 可在 `models` 中按日期读取明细。

`cache_read_tokens` 和 `cache_write_tokens` 汇总上游明确返回的提示缓存读取和写入 Token 数。明确上报的零值保留为 `0`。旧用量库自动增加这两列，既有汇总记录继续保留。各供应商的输入用量沿用其原有口径，缓存量单列展示。

`cache_hits` 和 `cache_misses` 统计已完成且明确上报缓存读取量的响应。读取量大于零计为命中，等于零计为未命中。两者相加是命中率的分母。`cache_sample_read_tokens` 和 `cache_sample_input_tokens` 统计同时具备缓存读取量和有效总输入量的响应，两者相除得到输入复用比例。Anthropic Messages 的总输入量包括其分开上报的普通输入、缓存读取和缓存写入。对应分母为零时，该比例暂无数据。升级前的汇总值继续显示，其响应未进入两项比例的样本。

`first_text_samples` 是已确认结束且观察到非空正文的流式响应数。`first_text_total_ms` 累计从发出对应上游请求到收到可交付正文的毫秒数。两者相除得到该筛选范围的平均首段正文耗时。角色、推理、纯空白和工具调用帧不计作正文。非流式、无正文、未完成采样的响应和旧版历史均不贡献样本。日期和模型筛选口径沿用其他用量字段。

配置了匹配的费率且具备必要的 Token 计数时，模型行会返回 `estimated_cost`，内含 `amount` 和 `currency`。它按当前费率和所选日期范围内已记录的 Token 计算。 [费率配置](plugin-spec.md#模型用量)

`available` 表示后台已打开用量库。`pending`、`dropped` 和 `write_errors` 表示当前进程的待写入、丢弃和写入异常数。家庭节点的查询接口需要管理员密钥。插件停用时接口返回 `404`。 [用量插件](plugin-spec.md#模型用量)

## 工作流推荐

`GET /v1/capabilities` 的 `workflow_recommendation` 表示节点支持推荐入口。`POST /v1/workflow-recommendation` 使用与任务提交相同的 `prompt`、可选的 `task_id` 和 `attachments`，支持内联与已暂存的 `upload_id`。宿主先检查斜杠指令、明确意图和附件。安装可选的 VALEN 插件后，仍无法确定的草稿可交给模型。带上 `task_id` 可参考上一轮提问，大菜单会先按提问和附件条件检索相关工作流。 [VALEN 意图识别插件](plugin-spec.md#工作流推荐)

`GET /v1/capabilities` 的 `workflows` 提供 `id`、`title`、`description` 和 `kind`。Android 可用这份菜单做纯文本草稿的本机推荐。`kind` 帮助本机识别需要报价或表格附件的工作流。 [Android 本机推荐](../android/README.md#使用家庭节点上的工作流)

工作流的 `research: true` 表示客户端可在「研究」菜单显示它。选择后，用其 `id` 作为 `/v1/runs` 请求中的 `workflow`。 [研究工作流](guide.md#网页检索和深度分析)

推荐返回 `status`。值为 `workflow` 时，`workflow` 字段提供推荐的工作流标识。值为 `generic` 时建议通用任务，`clarify` 时用 `message` 提示补齐输入或切换执行入口，`uncertain` 时可继续手动选择。已识别工作流且附件仍未齐备时，`clarify` 同时返回 `workflow` 和附件提示。从「在上一版上」续改时，`task_id` 指向上一轮已交付唯一 Word 或 Excel 文件的任务。节点检查历史产物和已启用的工作流，并提示移除本轮新增的附件。已配置的推理服务调用失败时返回 `503`。

「创建知识库」可带最多 50 份资料，使用与提交相同的知识库附件和正文校验。校验通过时返回 `status: "direct"` 和可直接提交的提示。正式向 `/v1/runs` 提交原文和附件，保留自动选择。其他输入可一并提交已确认的 `workflow` 或 `generic: true`。推荐保留草稿和暂存附件。草稿、附件或当前任务变化时，客户端应丢弃旧建议。

匹配到可安装工作流时，`status` 为 `uncertain`，`market_suggestion` 提供候选的 `id`、`title` 和 `description`。这是供用户确认的安装建议。完成安装并重新加载后，可从 `capabilities.workflows` 取得可执行工作流。

## 知识页

安装后检查 `/v1/capabilities` 的 `knowledge_pages`。对完成的研究运行发送 `PUT /v1/runs/{id}/knowledge`。重复请求返回同一页。页面详情包含 `page`、`notes`、`report`、`links` 和 `backlinks`。把证据的 `reference` 与 `page.source_run_id` 传给既有原文接口，即可回查附件、项目资料或离线 Wiki。网页证据带 `url` 和已核对的引文。来源是任务正文时可打开 `source_run_id`。 [原文引用](#原文引用)

`paired_knowledge_pages` 表示配对设备可保存、检索、读取和修订知识页。已完成并落盘的运行有可保存的核对结果或答复时，运行详情包含 `knowledge_available: true`。插件设置 `archive_answers = true` 后，可对普通答复使用同一保存接口。归档页额外返回 `answer`，`report` 的两组数组为空，`page.source_run_id` 指回来源。复核和删除通过家庭节点管理员入口执行。 [Android 知识页](../android/README.md#保存和查阅知识页) · [iOS 知识页](../ios/README.md#保存和查阅知识页)

列表的 `q` 支持按原文短语查找已核对的结论、依据、反证和待确认问题。只命中证据内容的条目会带 `matched_text` 片段，打开详情可查看原有出处。`#标签` 执行精确标签筛选。分页和 `issues_only` 可以与关键词一起使用。

`PUT /v1/knowledge/{id}` 接收 `revision`、`title`、`notes` 和关联页 ID 数组 `links`。可选的 `tags` 是最多 12 个不重复的标签，每个 1–32 个字符。省略 `tags` 会保留原标签，提交 `[]` 可清空。标签、关联及正文改动随同一个版本一起提交。编辑或移除遇到过期版本时返回 `409`。

详情含 `ask_available: true` 时，可发送 `POST /v1/knowledge/{id}/ask`，正文为 `{"revision":2,"text":"还需核对哪些资料？"}`，可选 `model` 指定支持文本工具的模型别名。首次提交带 `Idempotency-Key` 并返回 `202` 和普通运行快照。请求超时后以相同的键和正文重试，返回原运行。同一个键用于不同的请求或新请求指定过期页面版本，返回 `409`。新任务只有一个保存的知识页 Markdown 附件，包含结论、已保存的引文、反证和待确认问题，或该页的归档答复。知识页备注、标签及关联页正文不进入附件。

列表以每页 20 条返回 `pages` 和 `next_before`。每页摘要包含 `tags`。用 `q` 按标题、备注、标签或归档答复正文查找。以 `#` 开头的查询按完整标签匹配，放在 URL 中的 `#` 需编码为 `%23`。插件停用时页面接口返回 `404`。

`knowledge_review` 表示复核已启用。向复核接口提交 `{"mode":"sources"}` 重读网页。返回 `sources` 和本次待复核的 `skipped` 数量。每个网页的 `body_status` 为 `unchanged`、`changed`、`inconclusive` 或 `unavailable`。逐条引文在 `quotes` 中，状态为 `present`、`missing`、`inconclusive` 或 `unavailable`。

提交 `{"mode":"claims","model":"本机别名"}` 核对知识页结论，`model` 可省略并使用网关默认模型。返回实际对照页数 `checked`，以及重复或冲突线索 `findings`。每条包含 `page`、`relation`、`subject_claim` 和 `candidate_claim`。复核期间涉及的页面被编辑或移除时返回 `409`。 [复核范围](plugin-spec.md#知识页)

两种复核结果均带 `checked_at`（Unix 秒）。每页每种模式保存最近一次成功完成的结果。读取知识页时，`reviews` 返回仍与涉及页面版本一致的结果。有配对权限的设备通过同一详情接口读取。

详情含 `resolution_available: true` 时，家庭节点管理员和已配对设备可发送 `PUT /v1/knowledge/{id}/{revision}/resolution`。采用时提交 `action: "adopt"`，以及复核的 `checked_at`、对照页的 `page_id` 和 `page_revision`、逐字匹配的 `subject_claim` 和 `candidate_claim`。`choice` 使用 `this_page` 或 `compared_page`。撤销时提交 `{"action":"revoke","index":0}`，`index` 从零开始并对应所读修订的 `resolutions` 顺序。成功后返回新修订的页面详情，过期的修订或复核返回 `409`。

`resolutions` 保存当前知识页已采用的决定。每项含 `subject_claim`、`candidate_claim`、对照页快照 `page` 和 `choice`。读取结论复核时，同一对照页修订和两条原句已处理的冲突会从 `findings` 中隐藏。对应的原结论和引文仍从 `report` 与原运行读取，后续提问快照会附上用户采用的结论。

`knowledge_review_issues` 表示列表支持 `GET /v1/knowledge?issues_only=true`。可与 `q` 和 `before` 组合，翻页时沿用条件。结果包含已保存的网页变更、页面无法读取、引文缺失或待确认，以及结论冲突。列表沿用详情的版本校验，原页或参与对照的页面修订后会隐藏失效结果。关闭复核时，请求此筛选返回 `404`。

## 工作流记忆

安装插件后在家庭节点执行 `mocon --plugins reload`。`GET /v1/capabilities` 的 `workflow_memory` 表示已加载插件。工作流条目中的 `memory` 表示可以召回，`memory_semantic` 表示已配置本机嵌入服务，支持按含义召回及 `semantic_query`。列表每页最多 20 条，使用响应的 `next_before` 查询更早的页面。 [工作流记忆工具](plugin-spec.md#工作流记忆)

`paired_workflow_memory` 表示配对设备可查看、确认保存、修订及撤销记忆。启用记忆的工作流完成并落盘后，含非空回复的运行详情会返回 `memory_available: true`。记忆复核通过家庭节点的管理员入口执行。 [Android 工作流记忆](../android/README.md#保存和管理工作流记忆) · [iOS 工作流记忆](../ios/README.md#保存和管理工作流记忆)

用户确认保存时，向来源运行的 `/v1/runs/{id}/memory/{line}` 提交 `{"text":"用户确认的记忆"}`。来源须为已启用记忆的工作流中的已完成回复，行号从 1 开始。修订时携带上次读取的 `revision`，撤销时把该版本放进 DELETE 路径。相同内容的重复保存返回已有条目，过期版本的改动被拒绝。记忆返回 `source_run_id` 和 `line`，可用于打开出处。 [插件清单](../examples/workflow-memory/memory.toml)

工作流条目的 `memory_review` 表示已开启复核。调用 `/v1/memories/{id}/{revision}/review` 时发送 `{}` 使用默认模型，或用 `model` 指定模型别名。响应的 `subject` 和每条 `findings[].memory` 沿用记忆对象，透过 `source_run_id` 与 `line` 打开原回复行。`checked` 是本轮比较的其他记忆条数。每条 `findings[].relation` 为 `duplicate` 或 `conflict`。参与的记忆在复核期间发生修订或撤销会返回 `409`，模型结果无效或未覆盖全部候选时返回 `502`。 [插件配置](plugin-spec.md#工作流记忆)

开启复核后，管理员可请求 `GET /v1/memories/{id}/{revision}/duplicates` 取得当前条目和最多 20 条同工作流同正文记忆，返回 `subject` 和 `duplicates`。向重复项的 `/v1/memories/{id}/{revision}/merge` 提交 `{"action":"merge","keeper":{"id":14,"revision":1}}` 可合并，提交 `{"action":"unmerge","keeper":14}` 可解除。已合并条目的 `merged_into` 指向保留项编号。版本或合并状态有变化时返回 `409`。

`workflow_memory_candidates` 表示家庭节点启用了历史候选。管理员和配对设备可请求 `GET /v1/memories/candidates?q=验收规则`。每页最多 20 条，每条含 `source_run_id`、`source_task`、`workflow`、`line` 和 `excerpt`。每页查看最多 128 条历史轮次，所以空页也可能有 `next_before`。用相同的 `q` 和该值作为 `before` 继续，直到返回 `null`。确认保存仍使用 `PUT /v1/runs/{id}/memory/{line}`。

## 文档上传

在边缘端的数据目录安装 [filens 插件](plugin-spec.md#filens-文件插件)。WASM 组件转换旧格式。filens 正文组件读取 PDF 文字层、Excel 单元格以及 PPTX 的文本框、表格、演讲备注和图表数据。图表读取文稿内的缓存及内嵌工作簿。先在 filens 源码目录运行 `npm ci`，再从 Mocon 目录运行下列命令，将两个路径换成当前仓库和已安装的插件目录。边缘服务使用系统 PATH 中的 Node.js，插件清单可通过 `edge_node` 指定路径。

```sh
node examples/filens/build-edge.mjs ../filens "$MOCON_HOME/plugins/filens"
```

启动服务后，`GET /v1/capabilities` 中的 `document_upload_formats` 列出可上传的文件扩展名。内置支持 UTF-8 的 TXT、Markdown、CSV、TSV，以及 PNG 和 JPEG，单个上传不超过 8 MiB。家庭节点把照片按原方向缩小并重新编码，作为任务图片保存。已安装的 filens 或视频工作流会增加可用格式。上传请求的正文是原文件字节，查询参数 `name` 使用 URL 编码。

```sh
curl 'http://127.0.0.1:8790/v1/uploads?name=evidence.pdf' \
  -H "Authorization: Bearer $MOCON_EDGE_TOKEN" \
  -H 'Content-Type: application/octet-stream' \
  --data-binary @evidence.pdf
```

将响应的 `upload_id` 填入提交请求的 `attachments`，形如 `[{"upload_id":"返回的标识"}]`。文档传输沿用 filens 的 256 MiB 处理包预算。大于版式预览预算的文件仍可提取正文，`preview` 字段表示是否保留版式副本。PDF 页码、PPTX 幻灯片编号和 Excel 单元格位置随正文保存。

识别扫描 PDF 时，用当前版本的构建命令更新 filens 边缘组件，并在 [OCR 插件清单](../examples/native-ocr/ocr.toml) 中设置 `pdf_renderer = "pdftoppm"`。安装 Poppler 并让渲染器可从 PATH 找到，或填写其完整路径。Windows 和 macOS 可用各自的系统 OCR，Linux 可设 `kind = "tesseract-ocr"` 并安装 Tesseract 与所需语言模型，例如 `language = "chi_sim+eng"`。`GET /v1/capabilities` 的 `scanned_pdf_ocr` 为真时，filens 会为没有文字层的页面补做本机识别，按原页码合并正文。

暂存文档有效期为 30 分钟，照片和文本继续支持内联。提交成功后文档随运行输入落盘，续跑使用同一份副本。边缘服务重启后，尚未提交的暂存文档需重新上传。

### 分块续传

`resumable_uploads` 为真时，手机可以按已确认的字节偏移续传。内置文件和插件读取的文档共用同一接口。在同一个边缘服务进程中，请求或连接断开后可以继续使用同一个会话。会话在创建、最后一块成功写入或完成后保留 30 分钟。

`paired_document_uploads` 表示配对设备可创建及操作自己的分块上传会话，并在推荐或任务提交中使用该会话生成的 `upload_id`。每台设备有独立的暂存范围。任务提交成功后，附件随任务一起通过会话共享。 [Android 文档上传](../android/README.md#上传手机文档) · [iOS 文档上传](../ios/README.md#上传手机文档)

1. `POST /v1/upload-sessions` 发送 `{"name":"evidence.pdf","size":246701,"sha256":"文件内容的十六进制 SHA-256"}`。返回 `session_id`、`offset`、`size` 和 `chunk_limit`。相同文件名、大小和散列会找回同一个会话。
2. `PATCH /v1/upload-sessions/{id}?offset=0` 直接发送原始字节，再用返回的新 `offset` 发送下一块。每块最多 4 MiB。收到 `409`、断开连接或丢失响应时，用 `GET /v1/upload-sessions/{id}` 获取当前偏移，再从该位置读取本地文件。一块数据完整写入后才推进偏移。
3. 偏移等于文件大小后，调用 `POST /v1/upload-sessions/{id}/complete`。服务端校验文件大小与 SHA-256，再交给 filens。首次完成返回 `201`，提交任务前重试完成请求返回同一个 `upload_id`。成功提交任务后，会话随暂存文件一起释放。

`DELETE /v1/upload-sessions/{id}` 可清除尚未提交的上传。校验失败时，清除当前会话再上传。分块续传沿用 filens 的 256 MiB 处理包预算。

## 工作流 Webhook

安装「工作流 Webhook」后，发送 `POST /v1/hooks/{name}` 触发清单绑定的任务。此入口在家庭节点的回环侦听地址上提供，远端自动化可通过转发到该地址的 HTTPS 反向代理接入。代理使用回环地址作为上游 `Host`。请求使用该入口的 `Authorization: Bearer …`，并带一个稳定的 `Idempotency-Key`，例如来源系统的事件编号。消息体可为空，也可为最多 16 KiB 的 UTF-8 JSON 对象。

首次接受返回 `202` 和 `{"run_id":"…"}`。用同一入口、同一键和相同事件重试时返回 `200` 及原运行 ID，服务重启后也可重试。若同一个键带了不同事件，或清单里的任务描述、工作流 ID、模型别名发生变化，返回 `409`。默认在执行槽忙时返回 `409`，此时事件尚未受理，可以用原键再试。调用方可以触发配置好的任务。读取结果使用已配对设备或 Edge 管理凭据。 [示例清单](../examples/workflow-webhook/webhook.toml)

入口设为 `queue = true` 且家庭节点启用「任务排队」时，模型任务可在执行槽忙时排队。首次受理仍返回 `202` 和运行 ID。用配对设备或管理凭据读取运行详情可查看 `status: "queued"` 及等待位置。它与手动任务共用队列容量。队列满时返回 `409`，调用方可用原键稍后重试。 [任务排队](#任务排队)

配置 `match` 后，未匹配的新事件返回 `200` 和 `{"ignored":true}`，无需等待运行槽。忽略的事件没有运行 ID，也没有幂等记录，可在规则调整后用同一键再次提交。已受理事件优先按原幂等记录查找，筛选条件变化后仍可重取原运行。请求继续校验独立密钥、幂等键和 JSON 格式。 [筛选配置](plugin-spec.md#工作流-webhook)

本机管理员可把同格式的消息体发到 `POST /v1/webhooks/{name}/preview`，核对当前装载的筛选规则。`matched` 表示所有条件均匹配，`unmatched` 列出缺失或值不符的 JSON Pointer。已暂停的入口也可测试，`enabled` 返回当前启停状态。检查为只读，返回的数据仅含 `trigger`、`enabled`、`matched`、`unmatched`。桌面「运行记录 → 测试筛选条件」使用打开窗口时读取的本地清单。 [筛选配置](plugin-spec.md#工作流-webhook)

桌面托管家庭节点时，样本匹配后可点「运行样本」。宿主重新核对启用状态、入口配置和筛选规则，再使用实际执行槽或队列。历史中的样本记录带 `source: "sample"`，外部发送方的幂等键继续独立处理。

在清单的对应 `[[triggers]]` 条目设置 `enabled = false` 并重载，可暂停该入口。暂停后提交返回 `401`，历史和已受理事件的幂等记录保留。恢复启用后，用原键重试同一事件可取回原运行。

家庭节点管理员可在回环接口请求 `GET /v1/webhook-runs?trigger=intake`，包括所有已装载入口均暂停的情况。`enabled` 表示当前启停状态，`filter_count` 表示筛选条件数，`queue_enabled` 表示入口允许排队且家庭节点已加载排队插件。未装载的入口在这些字段返回 `null`。每页最多 20 条，按接受顺序从新到旧排列。将 `next_before` 填入下一次请求的 `before`，用同一个触发器名称继续查询，直到返回 `null`。

在使用同一数据目录的桌面工作台，从「插件 → 已安装 → 工作流 Webhook」点「运行记录」，可切换入口、刷新或翻查更早的记录。桌面显示清单中的启停状态和 SQLite 中已保存的运行状态，点击任务名可打开原运行。

勾选「只看失败」或在请求中添加 `failures_only=true`，只列出最近一次尝试已保存为失败的事件。没有重试时使用首次运行的状态。筛选在分页前生效，翻页时沿用筛选条件。正在重试或重试已成功的事件可从全部记录查看。

桌面插件历史中的「重新运行」只适用于最近一次失败的尝试。执行前会核对事件和尝试状态。历史已变化时，重新打开列表查看最新状态。新尝试使用之前保存的提问、模型和附件。

在该窗口点「暂停入口」或「恢复入口」，会保存选中入口的 `enabled`。桌面托管的家庭节点会立即采用该设置。暂停后，此入口停止受理事件，已受理的任务仍可继续执行。恢复后，相同幂等键仍指向原运行。单独运行的家庭节点可继续通过清单和 `mocon --plugins reload` 管理入口。

每条记录含 `run_id`、`task_id`、`status` 和 Unix 秒单位的 `accepted_at`。旧版运行的接受时间为 `null`。使用 `GET /v1/runs/{run_id}` 可查看原运行。通过运行接口重新运行已受理的任务后，原事件行会附上 `latest_retry.run_id` 和 `latest_retry.status`。事件行按首次接收分页，原 `run_id` 和 `status` 仍对应首次受理的运行。外部系统用原事件键再次提交时，也会取回这个 `run_id`。已移除的触发器可按原名称查询。

## 工作流收件箱

`GET /v1/capabilities` 的 `workflow_inbox` 表示家庭节点已启用至少一个收件箱。把文件放进对应目录即可触发，配对设备通过正常的任务和运行接口查看结果。模型和工作流来自该目录的本机清单。各目录分别去重，共用家庭节点的执行槽和附件导入能力。服务日志记录导入失败，替换文件或重载插件可重新尝试。 [安装和配置](plugin-spec.md#工作流收件箱)

本机管理员可通过 `GET /v1/workflow-inboxes/{id}` 读取指定收件箱最近一次扫描的状态。`id` 是插件目录名，未启用时返回 `404`。`state` 为等待首次扫描的 `scanning`、目录不可读的 `unavailable` 或 `ready`。`ready` 带 `waiting`、`imported` 和 `failed` 文件数，以及按文件名排序的最多 20 条 `failures`。每条含 `name`、`reason` 和 `retrying`，分别表示文件名、原因以及监视器是否会自动重试。`imported` 统计已交给任务执行器的文件，运行结果可从会话历史查看。查询使用监视器的内存状态，配对设备可通过正常的任务接口查看已建立的运行。

`GET /v1/workflow-inboxes/{id}/runs` 返回 `inbox`、`runs` 和 `next_before`。每页最多 20 条，按受理顺序从新到旧。用返回的 `next_before` 作为下一页的 `before` 参数，`null` 表示已到底。每条含 `name`、`run_id`、`task_id`、`status` 和 `accepted_at`。`accepted_at` 是 Unix 秒，旧记录没有受理时间时为 `null`。存在已保存的重试时，`latest_retry` 提供对应运行的标识和状态。历史按配置解析出的实际收件目录记录，文件移走或正在运行的家庭节点暂时无法扫描目录时也可查看。旧版来件在同名同内容的文件再次被扫描时补入索引，沿用原运行和已保存的受理时间。

收件箱启用排队并加载「任务排队」插件后，已受理、尚未启动的来件显示 `status: "queued"`，计入扫描报告的 `imported`。队列满时，尚未受理的文件等待下次扫描。使用 `GET /v1/runs/{id}` 查看排队位置和后续状态。 [收件箱配置](plugin-spec.md#工作流收件箱)

桌面托管家庭节点时，导入历史也可重新运行最近一次失败的尝试。家庭节点核对该来件的最新状态，并使用已保存的附件快照。 [收件箱配置](plugin-spec.md#工作流收件箱)

## 任务排队

`GET /v1/capabilities` 的 `run_queue` 表示家庭节点已启用任务排队。执行槽忙时，普通 `POST /v1/runs` 可返回 `202` 和 `status: "queued"`。允许排队的 Webhook 和收件箱模型任务共用此队列。运行及其附件、幂等键同时落盘，重复提交返回同一运行。队列满时，手动和 Webhook 提交返回 `409`，收件箱等下次扫描再尝试。内置文件操作和创建知识库沿用各自的提交规则。 [插件配置](plugin-spec.md#任务排队)

桌面托管共享时，可从插件设置调整正运行的家庭节点的等待上限。达到或超过上限时，新入队请求返回 `409`。已受理请求的幂等重试仍可找回原运行，已排队的任务按原顺序启动。

客户端可用 `GET /v1/runs/{id}` 或既有运行事件流查看 `queued` 到 `running` 的变化，也可在启动前用 `POST /v1/runs/{id}/cancel` 取消。尚未启动的记录在正常重启后继续排队。从备份恢复时，备份中的排队记录标记为已停止，保留提问和附件供手动重新运行。已经写入启动恢复点的运行按原中断恢复规则处置。

排队中的运行详情和事件快照附带 `queue_wait.position`，从 `1` 开始，按家庭节点的等待队列排序。正在执行的运行不占这个位置。队列停用、缺少模型路由或上一条记录等待保存时，`queue_wait.blocked` 分别为 `paused`、`model_unavailable` 或 `pending_save`。前序任务取消或开始时，后续位置随快照更新，保存的运行 `revision` 可以保持相同。运行离开队列后省略 `queue_wait`。

## 后台计划任务

将计划任务插件安装到边缘服务的数据目录。边缘端和桌面共用已保存的计划。工作流计划触发前会核对模型路由、工作流和授权范围，在执行槽空闲时启动。停机期间错过多个周期时，只补跑一次，后续触发沿用原来的重复规则。 [插件清单](../examples/scheduler/scheduler.toml) · [桌面计划任务](guide.md#计划任务)

`GET /v1/capabilities` 的 `scheduling` 表示是否载入计划插件，`schedule_management` 表示可管理计划。`due_at` 是 Unix 秒，`null` 表示单次计划已触发。`last_task_id` 和 `last_run_id` 指向最近一次触发的任务和运行。工作流运行被打断时可以从原运行继续，下一次触发时间已与上次启动一起保存。

`GET /v1/schedules` 首屏在 `upcoming` 返回最早到期且启用的计划，使用全部计划计算，字段为 `id`、`title`、`due_at`。没有符合条件的计划时返回 `null`。候选沿用调度器对模型路由、任务通知和知识页复核的配置检查。翻页请求使用既有 `before` 游标，省略 `upcoming`。配对客户端可从「下一项」打开原计划。

`paired_schedules` 表示配对设备可查看计划和运行历史，并创建、编辑、暂停、启用、手动触发或删除纯文本提醒。工作流计划的写入与手动触发需要管理员密钥。配对设备提交的提醒替换仍须使用 `reminder: true`。 [Android 计划](../android/README.md#管理家庭节点计划) · [iOS 计划](../ios/README.md#管理家庭节点计划)

配对桌面和手机在共享工作区查看家庭节点上的计划。启用任务通知插件后，可以创建、修改、暂停、启用、立即触发或删除提醒。工作流计划详情显示时间及运行记录。家庭节点管理员在计划编辑页勾选「允许配对设备立即运行」后，配对设备可从详情提交一次运行。

创建时提交 `prompt` 和未来的 `due_at`，`interval_seconds` 为 `0` 或省略时只运行一次。`model` 可省略以使用边缘端默认别名。`workflow` 可选，省略表示通用任务。`goal` 适用于对比报价。需要附件时填写 `source_run_id`，沿用该次运行已保存的附件。首个成功响应为 `201`。

`name` 是可选的单行显示名称，去掉首尾空白后最多 80 个字符。列表和详情在名称非空时返回 `name`。完整替换省略此字段时保留原名，传空字符串时清除名称。纯文本提醒的快捷重排保留原名。执行输入仍取自 `prompt`。

`knowledge_review_schedules` 表示计划任务和知识页复核均已启用。管理员可提交 `"knowledge_review":{"page_id":12,"revision":3}` 和触发规则，建立网页引文复核计划。宿主从页面生成标题，响应保留 `knowledge_review`，`model` 为 `null`。`group_runs` 和 `allow_paired_run` 同样适用。页面修订后，旧版本计划到期暂停，手动触发会报错。管理员可用新修订号替换计划并重新启用。启动后的报告只在页面版本仍有效时提交，详情使用原知识页接口。中断的引文复核可从计划再次触发。 [知识页接口](#知识页)

`calendar_schedules` 表示支持按时区和星期重复。创建或替换时提交 `"calendar":{"time":"09:00","timezone":"Asia/Shanghai","weekdays":[1,2,3,4,5]}`，省略 `due_at`，`interval_seconds` 省略或填 `0`。星期从周一 `1` 到周日 `7`，至少选择一天。响应保留 `calendar` 并在 `due_at` 返回下次触发的 Unix 秒。夏令时跳过指定时间时向后顺延一个跳变时长，回拨时在第一次出现的同一时刻运行。

`monthly_schedules` 表示也支持按月重复。填写 `"calendar":{"time":"09:00","timezone":"Asia/Shanghai","month_day":31}`，`month_day` 可以是 `1` 到 `31`，每个日历规则选择 `weekdays` 或 `month_day`。当月天数不足时，在月末按同一当地时间触发，并保留原日期供下个月使用。按月规则沿用相同的夏令时处理。

`calendar_schedule_preview` 表示可用 `POST /v1/schedules/preview` 预览日历规则。管理员与配对设备直接提交 `calendar` 对象的内容，无需计划 ID。返回 `occurrences`，列出从节点当前时间起的三次触发，每项有 Unix 秒 `due_at` 和所选时区的 `local_time`，其中包含 UTC 偏移。预览为只读，使用保存与执行计划时的同一规则。

`schedule_reminders` 表示计划和任务通知插件均已启用。创建时填写 `reminder: true`，用 `prompt` 保存纯文本提醒，并填写触发规则。触发时直接保存为完成的运行。到期记录、通知和下次触发时间在同一事务写入。客户端可订阅普通完成事件，用 `run_id` 打开详情并查看 `prompt`。任务通知插件停用时，已保存的提醒等待重新启用插件。 [任务通知](#任务通知)

同一入口也接收 `Content-Type: text/plain; charset=utf-8`，正文直接写 `10 分钟后提醒我开会` 或 `每天上午九点提醒我检查仪表`。仍使用 `Idempotency-Key`，重试返回原计划的当前状态，相对时间以首次保存时为准。绝对本地时刻按执行节点时区解释，也可直接写带 UTC 偏移的时间。返回 `400` 时，响应说明需要补充的时间或提醒内容。

修改时发送 `{"action":"replace","settings":{...}}`，`settings` 使用创建时的字段，替换后保留暂停或启用状态。暂停发送 `{"action":"pause"}`，重新校验并启用发送 `{"action":"enable"}`。暂停和删除只影响之后的触发。已触发的单次计划可先改到未来时间，再重新启用。

服务端声明 `text_reminder_edit` 时，也可发送 `{"action":"replace_reminder","instruction":"20 分钟后提醒我检查仪表"}`。家庭节点按创建提醒时的规则重新解析时间和内容。此操作适用于纯文本提醒，沿用原计划的启用状态与会话分组。

创建、修改和删除都需 `Idempotency-Key`。相同键和参数的重试返回 `200` 和当前结果，不同参数重用同一个键返回 `409`。修改和删除还需 `If-Match`，值为列表或详情返回的 `revision`，外层加双引号。版本变动时返回 `412`，客户端应重新读取。删除后的创建重试返回 `404`。计划请求键在计划接口内去重。

`schedule_runs` 表示支持查询运行记录和手动触发。每页最多 20 条，最新在前。用响应的 `next_before` 读取下一页。游标须属于该计划。每条记录带任务和运行标识、状态、Unix 秒 `started_at` 与 `trigger`。定时触发为 `scheduled`，手动触发为 `manual`。用 `/v1/runs/{id}/retry` 从计划运行启动的新尝试也出现在该计划历史中，标为 `retry`。升级前已保存的重试关系仍可回查，缺少计时的旧重试返回 `started_at: null`。只有旧式计划关联的记录标为 `unknown`。

已完成、失败或停止的运行可返回 `duration_ms`。它是从首次保存触发到最近一次保存结束状态的经过时间，包含中断到续跑之间的等待。续跑期间暂缺此值。旧记录或系统时间倒退造成无法计算的记录返回 `null`，即时落盘的纯文本提醒为 `0`。

`GET /v1/schedules/{id}/runs?failures_only=true` 只返回状态为 `failed` 的运行，保留其 `error` 字段。筛选在分页前执行，可带同一计划的 `before` 游标继续查询。响应的 `failures_only` 表示当前筛选，省略查询参数时为 `false`。

创建或修改计划时，可在设置中填入 `"group_runs":true`，把后续手动与定时运行的结果放进该计划自己的会话。返回的 `last_task_id` 指向结果会话，`last_run_id` 指向最近一次手动或定时触发的原运行。每次运行保留独立的运行 ID，按计划授权的输入执行。编辑时省略 `group_runs` 会保留已有设置。

立即运行也需 `If-Match` 和 `Idempotency-Key`。管理员可在工作流的创建或替换请求中设 `allow_paired_run: true`，响应含同名字段。现有计划和省略该字段的完整配置默认关闭授权。该设置授权配对设备提交一次运行，配置修改仍由管理员执行。计划暂停或单次计划已触发时，可以手动运行已授权的配置。手动运行保留下一次定时触发时间和启用状态。工作流首次受理返回 `202`，已有模型任务执行时返回 `409`。纯文本提醒首次返回 `200` 和完成的运行快照。重试返回同一运行的当前快照，使用任务提交的去重范围。

## 任务通知

安装任务通知插件后在家庭节点执行 `mocon --plugins reload`，通过 `GET /v1/capabilities` 的 `run_notifications` 确认已载入。列表和订阅默认返回完成通知，包含 `run_id`、`task_id`、`title` 和 Unix 秒 `completed_at`。服务端声明 `waiting_input_notifications` 时，加入 `include_waiting=true` 可同时获取等待补充通知。这类通知使用 `question_id` 和 Unix 秒 `created_at`，问题正文可通过 `GET /v1/runs/{run_id}` 查看。若运行已继续，详情会显示当前状态。

`notification_inbox` 表示已配对设备和管理员可用 `GET /v1/notifications/inbox` 查阅收件箱。一次返回最多 20 条，最近保存的在前，同时包含完成和待补充通知。用 `next_before` 请求更早的记录，值为 `null` 时已到末页。游标失效返回 `404`，可回到第一页。 [Android 通知](../android/README.md#查看任务通知) · [iOS 通知](../ios/README.md#查看任务通知)

家庭节点声明 `pending_notification_inbox` 时，可用 `GET /v1/notifications/inbox?pending_only=true` 筛出当前待办。家庭节点在分页前核对运行仍在等待输入，且保存的通知对应当前 `question_id`。计划审批、草稿审阅和澄清共用这条路径。待办在处理后从筛选结果消失，历史通知仍可从全部记录打开。切换范围时从第一页开始，翻页时保留 `pending_only=true`。

在配对桌面的「共享工作区 → 任务通知」可以打开家庭节点的通知。点一条记录进入原运行，需要补充时可在运行页直接答复。点「返回通知」可回到原来的通知页，点「最新通知」可从历史页返回最新记录。

Windows 和 macOS 桌面也启用本机「任务通知」插件时，配对桌面会订阅家庭节点。Mocon 窗口失焦时，新事件可显示为系统横幅，点击回到原运行。启动时从家庭节点的最新游标开始。Mocon 运行期间换线或重连时，从最近收到的游标继续读取。集中到达的通知优先显示最新横幅，完整记录可打开收件箱查看。

服务端声明 `failure_notifications` 时，三个通知接口都可用 `include_failed=true` 读取失败通知。失败记录包含 `run_id`、`task_id`、`title` 和 Unix 秒 `failed_at`。插件在 `notify_failed = true` 时为每次运行记录至多一条失败通知。同一运行随后完成时会另存一条完成通知。运行详情显示当前状态。 [插件清单](../examples/run-notifications/notifications.toml)

增量列表每页最多返回 20 条，按保存顺序排列。首次请求可省略 `after`，随后保存响应的 `next_after` 并在下一次请求中传回。收到 `has_more: true` 时继续读取。重连和翻页使用相同的通知筛选参数。旧游标失效返回 `404`，客户端可从首批重新读取，按通知游标去重。

`notification_events` 表示支持实时通知。完成的事件类型和游标是 `run_completed` 和 `{run_id}`，等待补充是 `run_waiting_input` 和 `{run_id}.{question_id}`，失败是 `run_failed` 和 `{run_id}.failed`。事件的 `id` 是通知游标，`data` 与列表记录一致。边缘端按保存顺序补发游标之后的通知，再持续发送新通知。每 15 秒发送一次空闲心跳，HTTPS 代理应关闭该路由的响应缓冲。

客户端处理完一条通知后保存它的原样 `id`。重连时通过 `Last-Event-ID` 或 `after` 传回，两者都有时以非空 `Last-Event-ID` 为准。无游标时从第一条匹配的已保存通知开始。
