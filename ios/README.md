# Mocon iOS

SwiftUI 原型打开后显示任务历史，点 **新任务** 开始会话。在本机工作区首次发送会启动本机模型。执行进度、回复和产物出现在同一会话中，可用底部输入栏追问，或点曲别针添加附件和选择工作流。本机会话、附件和结果保存在 iPhone 上。 [设备配对与接管](../docs/edge-api.md)

1. 在家庭节点打开 **连接设备** 并创建邀请。在 iPhone 任务页点工作区名称，扫码或粘贴邀请。iOS 在系统钥匙串保存配对，重新打开时会连接上次配对的设备。若主动切到本机，下次仍打开本机，可从同一菜单选 **使用上次配对的设备**。有可用的异地入口时，iPhone 会用同一份配对自动换路。
2. 在支持 Apple Intelligence 且系统模型可用的 iOS 26 设备上，Mocon 默认使用系统模型。Apple 智能尚未开启或模型仍在准备时，任务页会显示原因。系统就绪后可重试发送或点 **在本机接管**。备用模型可从 **工作区设置 → 导入备用 GGUF** 添加。 [Apple Foundation Models](https://developer.apple.com/documentation/foundationmodels/systemlanguagemodel) · [MiniCPM5-1B GGUF](https://huggingface.co/openbmb/MiniCPM5-1B-GGUF)
3. 打开运行，点 **在本机接管**。本机沿用家庭节点的模型路由别名。带工作流的运行还要求本机已安装同版本的工作流。
4. 点 **交给设备**，选择在线且能运行该任务的配对节点。目标从原会话的检查点继续，回复和文件仍保存在同一运行。任务在配对节点运行时，菜单里也可以选 **家庭节点**。
5. 返回后台时，应用停止本机推理并向家庭节点释放执行权。回到前台可查看原运行并重新接管。系统直接挂起或连接断开时，家庭节点按租约到期恢复。

局域网不可用时，可经中继连接已配对的家庭节点。家庭节点启用 WebRTC 时，应用会自动尝试直连。 [WebRTC 直连](../docs/edge-api.md#可选-webrtc-直连)

推理服务在 iOS 进程内监听本机回环端口并验证随机生成的请求密钥。Apple Foundation Models 生成回复或提出工具请求，Rust 宿主校验参数并执行工具。备用 GGUF 由 llama.cpp 加载，文件存在应用私有目录。 [原生宿主接口](../crates/mocon/include/mocon_foreground.h)

## 管理共享任务

连接新版家庭节点后，在 **会话列表** 切换当前、置顶或归档。打开会话，点 **任务选项** 可以重命名、置顶、归档或恢复。归档会话仍可打开原运行和产物。 [任务管理接口](../docs/edge-api.md#任务管理)

前台可见的任务列表和会话页沿用家庭节点的同步游标。切到后台后暂停检查，回到前台继续查询。打开会话后，点 **更早的消息** 可向上加载历史回复，再点 **运行详情** 查看完整回复和产物。 [会话同步接口](../docs/edge-api.md#会话同步)

家庭节点启用「会话导航」后，可从 **运行详情 → 编辑为新任务** 打开分支，编辑原提问和附件后发送。 [分支接口](../docs/edge-api.md#编辑为新任务)

家庭节点启用「运行诊断」后，可在 **运行详情** 点 **运行诊断**，查看模型路由、工具结果和失败次数。点 **只看失败** 定位异常，或点 **更早的步骤** 继续查看。 [边缘诊断接口](../docs/edge-api.md#运行诊断)

家庭节点启用「运行诊断」后，任务历史的工作区工具菜单提供「工作流运行历史」。选择工作流后可按失败筛选、翻到更早记录，并打开原运行。入口按工作流标识过滤。

同时启用「评测报告对照」和「任务复盘」后，工作区工具菜单提供「技能复盘候选」，可查看技能版本对应的失败运行和完成对照，并打开原运行。

上游提供用量时，「已上报 Token」显示当前运行累计已上报的 Token。

在共享工作区打开 **工作区工具 → 家庭节点状态**，可查看节点执行槽、队列、默认对话配置，以及节点报告的数据盘可用空间和进程内存。节点已启用资源采样时，展开「最近 10 分钟的进程资源」查看近期 CPU 和内存。下拉可刷新状态。 [家庭节点状态](../docs/edge-api.md#家庭节点状态)

对应别名当前有上游异常时，诊断里会显示「家庭节点当前路由」，列出受影响的顺位和退避或熔断剩余时间。可下拉刷新。

家庭节点启用「产物库」后，可从共享工作区按文件名或任务标题搜索已交付文件。点文件所在行打开原运行，在详情中查看产物。 [产物库接口](../docs/edge-api.md#产物库)

管理员为配对设备开放协作模型后，新任务和继续会话都能先选资料来源，再为本次任务开启 **检索后使用**。家庭节点向所选模型发送本次问题和核对过的摘录。 [协作模型设置](../docs/edge-api.md#协作模型)

## 管理家庭节点计划

家庭节点启用计划任务插件后，共享工作区会显示 **计划任务**。打开计划可以查看触发时间、运行历史和原运行。家庭节点授权后，工作流计划详情会显示 **立即运行**。

节点同时启用任务通知插件后，点 **新建提醒**，可设单次、固定间隔、按星期或按月重复。日历规则使用指定时区，月份天数不足时按月末触发。提醒可以编辑、暂停、启用、立即触发和删除。家庭节点执行并保存提醒，即使 iPhone 处于后台。 [边缘计划任务](../docs/edge-api.md#后台计划任务)

## 查看任务通知

家庭节点启用任务通知插件后，从共享工作区打开 **任务通知**。收件箱显示已完成的任务、到期提醒和请求补充的信息。在插件中设置 `notify_failed = true` 也会收到失败通知。点一条通知可打开原运行，回答补充问题或重新运行失败的任务。下拉刷新，或点 **更早的通知** 查看历史。 [通知接口](../docs/edge-api.md#任务通知)

家庭节点支持待办筛选时，可在收件箱选择 **待处理**，查看仍需确认的计划、草稿和澄清。切回 **全部** 可查阅历史通知。

### 系统任务通知

为 App ID `ai.agentex.mocon.iphone` 的签名配置启用 Push Notifications，用 `MOCON_DEVELOPMENT_TEAM` 设置签名团队，用 `MOCON_APNS_ENVIRONMENT=development` 或 `production` 生成相应 entitlement，然后运行 `bash ios/build.sh device <llama.cpp 路径>`。家庭节点的 APNs 环境应与 App 签名匹配。安装到 iPhone 后，在共享工作区的「任务通知」选择「开启系统通知」。锁屏弹出的通用提醒打开同一个收件箱。可在收件箱关闭，或在家庭节点撤销该设备的配对。 [家庭节点配置](../docs/plugin-spec.md#任务通知) · [Apple 证书认证](https://developer.apple.com/documentation/usernotifications/establishing-a-certificate-based-connection-to-apns)

## 朗读回复

点回复下方的扬声器图标，用 iPhone 的系统语音朗读。点停止图标、离开会话或切到后台时结束朗读。朗读较早的回复时，先展开 **运行详情**。

在「工作区设置 → 语音」开启「自动朗读新回复」。从这台 iPhone 发送的任务在当前前台会话完成并保存后，系统会朗读一次。此开关默认关闭，设定保存在这台 iPhone 上。

## 上传手机文档

在新任务或现有会话点 **添加文档**，从系统「文件」选择 UTF-8 文本、CSV、TSV、PNG 或 JPEG。家庭节点启用 filens 文件插件后，支持的 Office 和 PDF 格式也可以选。节点处理后，附件出现在输入区，可移除或随本轮问题发送。连接中断后重新选择同一个文件，可以继续当前节点进程内的上传。 [分块续传](../docs/edge-api.md#分块续传)

桌面家庭节点把文件共享给这台 iPhone 后，可在新任务或继续会话时点 **添加共享文件**。提交后文件会随会话保存，接管任务的设备也可读取。 [从配对设备取用文件](../docs/edge-api.md#从配对设备取用文件)

在对话里展开图片或文档的读取记录，点其中的文件名即可预览同一次运行的附件。文档的工具摘录可以在展开后直接阅读。 [附件原文](../docs/edge-api.md#原文引用)

## 响应拍照请求

在共享工作区的 **拍照请求** 里打开对应任务，查看拍照用途。点 **打开相机**，授权、拍摄并预览。点 **发送照片** 后，JPEG 才进入原运行。也可点 **拒绝拍照**，让任务恢复为可续跑状态。收到照片后可在同一运行查看附件，再选择 **在家庭节点继续**。 [手机拍照请求](../docs/edge-api.md#手机拍照请求)

宿主检查已通过中继和 WebRTC 直连验证读取与拒绝请求、向原运行提交约 960 KiB 的 JPEG，以及在重复发送时复用原附件。原生相机、权限流程和预览待 Xcode 构建与真机验收。 [宿主检查](check-host.py)

## 检索本地资料库

家庭节点启用「本地资料检索」插件后，配对设备的共享工作区会显示 **本地资料库**。搜索已授权附件，点开结果可查看原文位置和原运行。配置本机嵌入服务后，可开启 **包含语义相关片段**。资料库授权由家庭节点管理员管理。 [边缘资料库接口](../docs/edge-api.md#本地资料库)

节点允许导入文件时，点「创建知识库」，从文件选择器多选资料并填写名称。点「创建并打开」后，默认在新建知识库内检索。可选文件格式和单批数量由家庭节点提供。

在共享工作区打开已完成的共享网页平台任务，点「打开项目」查看网页。项目通过当前配对连接读写家庭节点保存的数据。 [创建共享网页平台](../docs/guide.md#创建共享网页平台)

有 PDF 版式副本时，点 **预览第 N 页** 通过 PDFKit 打开引用页。下载在同一预览内可续传一次，校验完整 PDF 后清理临时文件。撤回资料授权后，旧引用会提示原文不可用。

## 回查回复原文

同一回复位置的连续成功读取会折叠成「读取了 N 项资料」。展开后可打开工具读过的原附件，失败记录单独显示。

在运行详情中点回复里的引用，查看家庭节点保存的引文和位置。PDF 可用 PDFKit 打开对应页，Excel 显示工作表和单元格，PowerPoint 显示幻灯片编号。带 FiLens 移动 SDK 的构建会全屏打开已保留版式的附件、产物和原文副本，Word、PowerPoint 和 PDF 默认适合屏幕宽度。关闭预览时清理临时副本。会话历史和工作流记忆的引用可跳到原运行。 [原文接口](../docs/edge-api.md#原文引用)

## 保存和管理工作流记忆

家庭节点启用工作流记忆，并为当前工作流开放记忆后，可点已完成回复下方的书签，选择原文行并确认要保存的内容。

从共享工作区打开 **工作流记忆**，可查看原文行、打开来源运行、修订或撤销。家庭节点核对记忆版本，修订和撤销后，旧版本的引用会失效。 [工作流记忆接口](../docs/edge-api.md#工作流记忆)

家庭节点在记忆插件启用 `review = true` 后，可在「工作流记忆 → 从历史查找记忆」输入原文短语。结果附任务名和行号，可以打开原回复，或选「保存为记忆…」编辑并确认。

## 保存和查阅知识页

家庭节点启用知识页插件后，完成含已核对结论的研究任务，在回复下方点 **保存为知识页**。从共享工作区进入 **知识页** 可搜标题、备注和已保存的证据。结果会显示命中片段，打开知识页即可查看依据、反证和原文。

家庭节点开启复核后，在知识页列表打开 **只看复核异常**，可筛选已保存的复核异常，再进入详情查看对应的网页引文或结论对照。

在冲突条目点 **比较并选用结论**。采用后可在 **已复核结论** 核对原结论和对照页，或撤销采用。

家庭节点开启 `archive_answers = true` 后，可通过同一按钮归档普通答复。知识页显示原答复，搜索也匹配正文。

点 **基于此页提问**，输入问题并发送。回复位于新任务，可打开所选版本的知识页快照和回答里的附件引文。

知识页可编辑标题、备注和关联页，也可查看引用此页的其他页面。复核和删除由家庭节点管理员处理。 [知识页接口](../docs/edge-api.md#知识页)

## 预览任务的 Office 产物

家庭节点装好百炼视频模型和「生成视频」后，从 **工作流** 选「生成视频」。可随描述添加一张 PNG 或 JPEG 首帧。异步任务中断后可点 **在家庭节点继续** 续查。

家庭节点生成 Word、Excel、PowerPoint 或 MP4 后，在运行详情的 **产物** 中点文件名。应用按需下载并校验文件，通过系统 Quick Look 查看文档或播放视频。关闭预览时清理临时副本。 [视频工作流](../docs/guide.md#模型生成视频)

## 构建

在 macOS 上准备包含 iOS 26 SDK 的 Xcode、CMake 3.28 或更新版本，以及 llama.cpp 的 b12774 源码。Apple Silicon 模拟器和 ARM64 真机分别使用对应 Rust 编译目标。 [llama.cpp b12774](https://github.com/ggml-org/llama.cpp/releases/tag/b12774)

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
bash ios/build.sh simulator /path/to/llama.cpp
bash ios/build.sh device /path/to/llama.cpp
```

生成的 Xcode 工程位于 `target/ios/simulator` 或 `target/ios/device`。默认生成未签名构建。真机可在 Xcode 选开发团队签名，也可在运行脚本前设置 `MOCON_DEVELOPMENT_TEAM`。模拟器可以通过邀请链接配对。相机扫码以支持 VisionKit 的设备为准。

构建带版式预览的 iOS 应用时，下载 FiLens iOS 源码 SDK 0.1.9，解压后在包根目录运行 `node prepare-runtime.mjs`。构建模拟器时使用 `MOCON_FILENS_SDK=/path/to/sdk/ios bash ios/build.sh simulator /path/to/llama.cpp`，构建真机时将 `simulator` 换成 `device`。Xcode 工程会编译 SDK 源码并打包已准备的离线资源。 [FiLens 移动 SDK 下载](https://github.com/orca-zhang/filens/releases/tag/v0.6.8)

### 模拟器界面验收

启动一台 iPhone 模拟器并完成模拟器构建后，在仓库根目录安装并启动。

```sh
app=target/ios/simulator/Release-iphonesimulator/Mocon.app
test -r "$app/mocon-logo.png" && xcrun simctl install booted "$app" \
  && xcrun simctl launch booted ai.agentex.mocon.iphone
```

确认任务页和 **新任务** 的布局。输入草稿并开合曲别针面板，检查草稿和已选附件；发送后从历史打开刚才的会话并预览文件。用邀请链接配对后重开应用，检查自动重连；切回本机并重开，再从菜单恢复共享工作区。

在对应界面用 `xcrun simctl io booted screenshot target/ios/simulator/mocon-iphone.png` 保存截图。

## 宿主验证

Windows、macOS 或 Linux 可构建共享的 C++ 模型库和 Rust 动态库，再运行自带的检查。脚本启动临时家庭节点和中继，调用与 iOS 相同的配对及前台执行接口。以下以 Windows PowerShell 为例。

```powershell
cmake -S ios -B target/ios-model-host -G 'Visual Studio 18 2026' -A x64 -DLLAMA_SOURCE=G:/path/to/llama.cpp
cmake --build target/ios-model-host --config Release --target mocon_model
cargo build --locked -p mocon --bin mocon --no-default-features --features foreground-worker,webrtc
cargo rustc --locked -p mocon --lib --no-default-features --features foreground-worker,webrtc --crate-type cdylib
python ios/check-host.py --mocon target/debug/mocon.exe --worker target/debug/mocon.dll --model-bridge target/ios-model-host/Release/mocon_model.dll --gguf G:/path/to/MiniCPM5-1B-Q4_K_M.gguf --webrtc
```

Windows 宿主已用 MiniCPM5-1B Q4_K_M 跑通配对、接管、下线、恢复同一运行和生成一份 Markdown 文件。检查覆盖任务重命名、置顶、归档恢复、增量游标，以及设备撤销后拒绝修改和读取变更。资料库的 C 接口已连接实际节点验证搜索、定位 PDF 第 12 页、核对原件字节和撤权。SwiftUI 交互、PDFKit 渲染、扫码和系统挂起需要在 Xcode 与设备上验收。

将宿主检查命令中的 `--gguf <路径>` 换为 `--system-fixture`，可用推理替身验证系统模型桥接、保存工具产物和拒绝未授权的推理请求。检查还会从 iOS 工作区列出已配对的独立 PC 执行进程，将前台运行交给它，核对 PC 收到原工具回执、续跑后仅保留一份文件，以及旧执行 ID 返回 `409`。Apple Intelligence 推理和设备选择界面待 Xcode 构建和真机验收。

`--webrtc` 使用仅含异地路线的邀请。直连建立后，脚本停止中继，再用同一份设备凭据读取原运行、修改会话标题并回查写入结果。设备撤销后，读取和写入均被拒绝。

脚本也会通过 iOS C 接口导入 50 份 TXT 和 Markdown 资料，核对重复提交的运行编号、按知识库限定的搜索结果、原文第 2 行与撤销后的读取权限。追加 `--web-render <已配置的网页渲染插件目录>` 可用实际 Chromium 浏览器验收共享台账，再检查 iOS 入口获取 ZIP、打开项目、写入状态并重新打开回读。 [网页渲染配置](../docs/guide.md#公开网页渲染)
