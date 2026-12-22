# Mocon Android

Android 前台原型支持本机和共享两个工作区。手机可以独立提交文本任务和调用工具，也可在共享工作区接管任务、回答补充问题和采集文件。

## 在手机上开始

打开 Mocon，在本机工作区输入任务并点发送箭头。首次发送时，Mocon 准备系统端侧模型或已导入的备用 GGUF。任务进度、回复和产物出现在同一会话中，用底部输入栏继续追问。工具记录、文本产物和历史运行详情可在消息内展开。点输入栏的曲别针可以添加附件或选择工作流。本机工作区的会话、附件、检查点和结果保存在手机上。

配对成功后，重新打开 Mocon 会连到上次配对的设备。在任务页点 **Shared workspace**，可选择 **Use this phone** 切到本机，或用 **Pair a different device** 更换设备。Mocon 会记住主动切换到本机的选择。从 **On this phone** 菜单点 **Use last paired device** 可恢复已配对的共享工作区。

准备跨设备交接的任务从共享工作区创建，选定 Server 或有执行能力的 AI Box 后，可从同一检查点接力。手机上的本机工作区保留自己的记录。

## 管理共享任务

在任务首页点 **Current tasks**，切换当前、置顶或归档列表。当前列表先显示置顶任务。会话标题旁的 **Task options** 支持重命名、置顶、归档和恢复。用 **Older tasks** 查看更早的会话，或在对话内点 **Earlier messages** 向上加载消息。历史回复旁的 **Run details** 可打开完整回复和产物。

任务或会话第一页在前台会增量检查家庭节点的变更。桌面改名或另一台设备提交运行后，相关页面会更新。翻看较早记录时，点 **Refresh shared history** 应用待更新内容。连接暂时断开时可继续阅读已打开的列表，恢复连接后从现有游标补查。 [边缘会话同步](../docs/edge-api.md#会话同步)

家庭节点启用「会话导航」后，在 **Run details** 点 **Edit as new task** 可打开新任务，编辑原提问和附件后发送。 [分支接口](../docs/edge-api.md#编辑为新任务)

家庭节点启用「运行诊断」后，可在 **Run details** 点 **Run diagnostics** 查看路由响应、工具结果和失败次数。点 **Failures only** 定位异常，或点 **Earlier steps** 继续查看。 [边缘诊断接口](../docs/edge-api.md#运行诊断)

家庭节点启用「运行诊断」后，任务历史的工具菜单提供 **Workflow run history**。选择工作流后可按失败筛选、翻到更早记录，并打开原运行。入口按工作流标识过滤。

同时启用「评测报告对照」和「任务复盘」后，工具菜单提供 **Skill review candidates**，可查看技能版本对应的失败运行和完成对照，并打开原运行。

上游提供用量时，**Reported tokens** 显示当前运行累计已上报的 Token。

在首页打开 **Tools → Home node status**，可查看家庭节点的执行槽、队列、默认对话配置，以及节点报告的数据盘可用空间和进程内存。节点已启用资源采样时，展开 **Process resources · last 10 minutes** 查看近期 CPU 和内存。点 **Refresh** 重新读取状态。 [家庭节点状态](../docs/edge-api.md#家庭节点状态)

对应别名当前有上游异常时，诊断里会显示 **Home node route**，可查看受影响的顺位、凭据状态和退避或熔断的剩余时间。重新打开诊断可刷新快照。

家庭节点启用「产物库」后，从 **Tools → Delivered files** 按文件名或任务标题搜索。点结果打开原运行并查看交付文件。 [产物库接口](../docs/edge-api.md#产物库)

## 使用家庭节点上的工作流

新任务默认是 **General task**。家庭节点装了工作流时，点这项可以选择。节点启用 VALEN 后，可以先点 **Suggest a workflow**，确认推荐后再提交。使用共享文件时可手动选择工作流。

家庭节点有本机编排模型时，这个菜单也提供 **仅检索**。可以粘贴一个公开网址，或选家庭节点上已配置的离线 Wiki。手机配好对应的本机模型即可接管，Kiwix、文集和来源工作流在家庭节点配置。查询和引文复核由家庭节点完成，出处与原文写回原运行。 [仅检索接口](../docs/edge-api.md#仅检索)

如果管理员开放了配对设备的协作模型，选定检索来源后可勾选 **Use … after retrieval**。家庭节点会向所选模型发送本次问题和已核对的摘录，答复和原文链接显示在原运行。 [协作模型设置](../docs/edge-api.md#协作模型)

带本机推荐组件的 APK 可以打开 **Settings → Local workflow recommendation**，导入与分类头配套的 VALEN GGUF。打开纯文本草稿后点 **Suggest on this phone**，手机按照家庭节点已提供的工作流菜单在本地推荐。继续会话时同时参考最近一条提问。推荐需要手动确认，生成任务仍使用原执行节点。带已上传文档的草稿可继续由家庭节点推荐。

当菜单超过 22 个工作流时，手机会先根据提问和最近一轮选取候选，再调用本机模型。

推荐提示缺少附件时，可以先使用建议，再向同一草稿添加文件。

节点配置图片模型及「生成图片」工作流后，手机可以提交文字描述。完成后点 **Preview** 打开图片。异步图片任务还能继续时，点 **Continue on home node** 续查原任务。 [边缘图片接口](../docs/edge-api.md#图片生成)

## 朗读回复

点回复下方的扬声器图标，手机用已安装的本地语音朗读回复。点停止图标、离开会话或切到后台时结束朗读。朗读较早的回复时，先展开 **Run details**。如果系统提示缺少语音，可在 Android 的文字转语音设置里安装对应语言。

在 **Settings → Read new replies aloud** 开启自动朗读。从这台手机发送的任务在当前前台会话完成并保存后，系统会朗读一次。此开关默认关闭，设定保存在这台手机上。

## 预览会话文件

同一回复位置的连续成功读取会折叠成 **Read N sources**。展开后点选图片或文档记录，再点 **Preview** 打开原附件。失败记录单独显示。文档版式预览使用 FiLens 移动 SDK，工具结果里的正文摘录可直接查看。

带 FiLens 移动 SDK 的 APK 可以在会话中点 **Preview**，全屏打开 Word、Excel、PowerPoint 和 PDF 附件或产物。Word、PowerPoint 和 PDF 默认按可用宽度适配，宽工作表可横向滚动。FiLens 在手机本地渲染通过工作区连接校验过的文件。顶部 **⋯** 菜单提供 **Read text** 和 **Open in app**，可读取产物正文或以只读权限交给系统应用。

家庭节点配置百炼视频模型后，可选择「生成视频」，输入描述或附一张 PNG、JPEG 作首帧。异步任务中断后，可点 **Continue on home node** 继续查询。合成或模型生成的 MP4 完成后，在运行详情点 **Play**。手机在点击后下载并核对文件，连接中断时按字节续传，关闭播放后清理临时文件。 [视频工作流](../docs/guide.md#模型生成视频)

## 回查回复原文

点回复里的下划线引文可查看原文摘录和位置。表格显示工作表和单元格，演示文稿显示幻灯片编号，普通文本显示行号。家庭节点的 filens 插件保留了 PDF 版式副本时，可点 **View page** 在手机上预览引用页。下载中断后，手机会用文件校验值和已收到的字节偏移重试。渲染完成会清理临时副本。 [边缘原文接口](../docs/edge-api.md#原文引用)

## 检索本地资料库

家庭节点安装「本地资料检索」后，可在手机任务首页打开 **Tools → Local library**。输入原文词句并点 **Search**，可以查看已加入资料库的附件片段，打开原文位置、预览 PDF 引用页或返回原运行。家庭节点配置本机嵌入服务后，可勾选 **Include related passages** 查找语义相关内容。资料库成员由家庭节点管理员管理。 [边缘资料库接口](../docs/edge-api.md#本地资料库)

打开已授权的知识库任务后，可在 **Task options → Save offline HTML** 选择保存位置。刚从 **Local library** 建好知识库时，范围内也有 **Save offline HTML**。保存的网页包含当前知识库的附件正文，可在浏览器离线搜索并回查行号。每次导出前，家庭节点会重新检查授权。 [导出接口](../docs/edge-api.md#导出已建知识库)

## 保存和查阅知识页

家庭节点启用「知识页」插件后，对含有已核对结论的研究运行，可点 **Save to knowledge** 保存。到首页的 **Tools → Knowledge** 可搜索标题、备注和已保存的证据，列表会显示命中片段。打开知识页后可展开依据与反证、回看原运行和对应的引文，并编辑标题与备注。关联页可直接打开。 [边缘知识页接口](../docs/edge-api.md#知识页)

家庭节点开启复核后，在知识页列表打开 **Review issues only**，可筛选已保存的复核异常，再进入详情查看对应的网页引文或结论对照。

在冲突条目点 **Choose conclusion** 比较并选用一条原结论。**Reviewed conclusions** 显示已采用的决定、原结论和对照页，也可从这里撤销采用。

家庭节点开启 `archive_answers = true` 后，可通过同一按钮归档普通答复。知识页显示 **Saved answer**，搜索也匹配正文。

点 **Ask about this page**，输入问题并发送。回复位于新任务，可打开该版本的知识页快照和回答里的附件引文。

## 保存和管理工作流记忆

家庭节点为工作流启用「工作流记忆」插件后，在该工作流已完成的回复中点 **Save to workflow memory**。选中一行出处，核对并编辑要记住的内容，再点 **Confirm memory**。首页的 **Tools → Workflow memory** 可以翻看已确认的条目、打开原文行或原运行、编辑记忆和撤销。 [边缘记忆接口](../docs/edge-api.md#工作流记忆)

家庭节点在记忆插件启用 `review = true` 后，可在 **Workflow memory → Find memories in history** 按原文短语查找候选。结果附任务名和行号。点 **Open reply** 核对原回复，或点 **Save to workflow memory** 打开确认窗口编辑并保存。

## 查看任务通知

家庭节点启用「任务通知」插件后，可在手机任务首页打开 **Tools → Notifications**。收件箱显示任务完成、补充问题和到期提醒。在插件中设置 `notify_failed = true` 也会收到失败通知。点通知进入原运行，可回答补充问题或重新运行失败的任务。用 **Refresh** 刷新，或点 **Older notifications** 回看早期记录。 [边缘通知接口](../docs/edge-api.md#任务通知)

家庭节点支持待办筛选时，点 **Show pending only** 可查看仍需处理的计划审批、草稿确认和澄清。点 **Show all notifications** 返回全部通知。

### Android 系统通知

在 Firebase 项目中添加 Android 包 `ai.agentex.mocon.mobile`，启用 Firebase Cloud Messaging，并下载该应用的 `google-services.json`。在现有 `python android/build.py` 命令追加 `--firebase-config /path/to/google-services.json` 即可生成带系统通知的 APK。使用支持 Google Play 服务的设备配对同一 Firebase 项目对应的家庭节点，在 **Notifications → Enable system notifications** 授权。点系统提醒会打开共享收件箱。普通构建可直接在 App 内查看收件箱。 [家庭节点配置](../docs/plugin-spec.md#任务通知)

## 管理家庭节点计划

家庭节点启用「计划任务」插件后，手机首页可从 **Tools → Plans** 查看计划、下次触发时间和运行历史。家庭节点授权后，工作流计划详情会显示 **Run now**。再启用「任务通知」后可创建纯文本提醒，支持单次、固定间隔、每周和每月。在手机上可以编辑、暂停、启用、立即触发或删除提醒。 [边缘计划接口](../docs/edge-api.md#后台计划任务)

## 构建调试 APK

准备 JDK 21、Python 3.9 或更新版本、Gradle 9.4.1、CMake、Ninja、Android SDK Platform 35、Build Tools 36.0.0 和 NDK 28.2.13676358。Gradle 负责打包 ML Kit GenAI 及其 Android 依赖。自备支持备用 GGUF 格式的 llama.cpp 源码。

```sh
rustup target add aarch64-linux-android
python android/build.py --sdk /path/to/android-sdk --jdk /path/to/jdk --gradle /path/to/gradle --llama-source /path/to/llama.cpp
```

APK 输出到 `target/android/arm64-v8a/mocon-debug.apk`。模拟器用 `--abi x86_64`，并安装 `x86_64-linux-android` Rust 目标。已有同 ABI 的 Rust worker 和 Android llama-server 可用 `--worker` 和 `--llama-server` 直接打包。使用预编译 worker 时，需要包含当前系统模型接口才能启用 Gemini Nano。

构建带版式预览的 APK 时，下载 FiLens Android 源码 SDK 0.1.9，解压后在 SDK 包根目录运行 `node prepare-runtime.mjs`，然后在构建命令追加 `--filens-sdk /path/to/sdk/android/filens-preview`。Gradle 直接链接 SDK 模块和已准备的离线资源。 [FiLens 移动 SDK 下载](https://github.com/orca-zhang/filens/releases/tag/v0.6.8)

需要手机本地推荐时，可用相同 NDK 和 ABI 构建符合 `mocon-valen-v1` 协议的 `mocon-valen-worker` 或 ncnn worker。给构建脚本传入 `--valen-worker` 和 `--valen-head`，分类头需与导入模型来自同一套转换。模型权重通过系统文件选择器导入。ncnn worker 可使用 `examples/valen-intent/ncnn-intent.toml` 的 `program_args` 约定。 [VALEN 模型准备](../docs/guide.md#用-llamacpp-运行-valen)

PDF、Office 和 MP4 文件的续传回归可用 JDK 21 在本机运行。以下命令从仓库根目录执行，Windows 的 Java 类路径分隔符使用 `;`。

```sh
sdk_jar="$ANDROID_HOME/platforms/android-35/android.jar"
mkdir -p target/android/pdf-resume-check
javac -cp "$sdk_jar" -d target/android/pdf-resume-check \
  android/app/src/main/java/ai/agentex/mocon/mobile/EdgeClient.java \
  android/app/src/main/java/ai/agentex/mocon/mobile/WebRtcRoute.java \
  android/tests/PdfResumeCheck.java android/tests/RouteRetryCheck.java
java -cp "target/android/pdf-resume-check:$sdk_jar" ai.agentex.mocon.mobile.PdfResumeCheck
```

连接 Android 模拟器后，可以用同一份编译产物验证会话读到一半断线时的双向换路。检查会核对两条线路上的运行路径和配对凭据。

```sh
jar --create --file target/android/route-classes.jar -C target/android/pdf-resume-check ai
"$ANDROID_HOME/build-tools/36.0.0/d8" --lib "$sdk_jar" --min-api 26 \
  --output target/android/route-check.jar target/android/route-classes.jar
adb push target/android/route-check.jar /data/local/tmp/mocon-route-check.jar
adb shell 'chmod 444 /data/local/tmp/mocon-route-check.jar && CLASSPATH=/data/local/tmp/mocon-route-check.jar app_process / ai.agentex.mocon.mobile.RouteRetryCheck'
```

## 配对和接管

Android 优先使用 AICore 已就绪的 Gemini Nano。首次点 **Continue on this phone** 时，如果 AICore 报告系统模型可下载且手机未导入备用权重，应用会请求 AICore 准备模型，等本机执行节点上线后才交接任务。模型不可用时，可在 **Settings → Import backup GGUF** 导入备用模型，也可选择其他执行设备。AICore 实际下载和推理待兼容真机验收。 [端侧模型接入](../docs/edge-cloud-architecture.md#本地编排检索与大模型协作)

1. 在桌面打开 **连接设备**，首次邀请时点 **开启共享并生成邀请**，也可在 Server 上运行 `mocon --connect`。打开 Android Mocon，点 **Scan QR code** 扫码，或点 **Paste and join** 使用已复制的邀请。应用用 Android Keystore 保护配对凭据，下次打开自动连接。有可用的异地入口时，手机会用同一份配对自动换路。 [设备连接](../docs/edge-api.md#同一份邀请配对)
2. 打开一个正在运行或可续跑的任务，选择 **Choose execution device → Continue on this phone**。本机模型就绪且手机已向家庭节点注册后，应用请求接管原运行。
3. 手机退到后台时释放共享任务的执行权。回到任务后可从最新检查点继续，也可用 **Choose execution device** 选择已配对并具备执行能力的 Server 或 AI Box，或交回家庭节点。

手机本地模型每轮最多生成 512 个 token。达到上限的运行可交给其他设备接着处理。同一运行重复请求保存同名且内容相同的产物时，会复用已提交的产物。

Android API 35 模拟器已用推理替身验证原运行的接管、系统模型桥接，以及工具生成文件。AICore 不可用时，备用 MiniCPM5-1B Q4_K_M 实际接管并完成了一条 Markdown 生成任务。另一条文件生成提示的续答达到 512 token 上限。Rust 回归覆盖拒绝未经认证的推理请求和未声明的工具。 [桥接回归](../crates/mocon/src/edge/system_model.rs)

在未导入备用模型的 API 35 模拟器中，AICore 不可用时任务继续由原设备执行，手机可随后把同一运行交给已配对的 PC。下载等待检查覆盖正常完成、退出前台和超时。 [等待逻辑检查](tests/SystemModelPreparationCheck.java)

在 Android API 35 模拟器中，MiniCPM5-1B Q4_K_M 保存 Markdown 后，使用 `adb shell am force-stop ai.agentex.mocon.mobile` 强制结束应用。家庭节点在约 25 秒后释放该次执行权，已配对的 PC 取得新租约，在同一运行中收到原工具回执。PC 上的测试模型再次请求保存同名、同内容的文件时，记录中仍只有一份产物。重新打开 Android 应用后，用原配对即可查看 PC 写回的回复。 [接管与旧租约校验](../crates/mocon/src/edge/tests.rs#L3818)

可在装有调试 APK 且启用了虚拟相机的专用模拟器上复跑完整协作链。`adb` 需要能从终端运行。Windows 宿主另加 `--wsl-distribution` 并填入安装了 Python 3 和 bubblewrap 的发行版名称。 [协作验收脚本](../examples/edge/check-collaboration.py)

```sh
python3 examples/edge/check-collaboration.py --mocon /path/to/mocon --via-relay --android emulator-5554
```

Android API 35 模拟器已通过这项检查。手机提交并交接代码任务、确认相机上传，在原运行查看补丁和测试报告，随后在家庭节点重启后用原配对查看照片。预览可在响应缺少 `Content-Length` 时读取图片，仍执行原有大小限制。 [架构验收记录](../docs/edge-cloud-architecture.md#实施与发布验收)

## 选取共享文件

桌面家庭节点在 **连接设备 → 共享文件** 找到这台手机并点 **选择文件…**。在手机会话底部打开 **+ → Attach shared file**，选择文件并发送。文件内容保存进同一任务，后续接管设备可继续读取。命令行文件源仍可通过 **Settings → Copy device ID** 获取接收设备 ID。 [共享文件接口](../docs/edge-api.md#从配对设备取用文件)

## 上传手机文档

在任务草稿中点 **Attach document**，通过 Android 文件选择器选择 UTF-8 文本、CSV、TSV、PNG 或 JPEG。家庭节点启用 filens 时，还可选择受支持的 Word、PDF、Excel 和演示文稿。断线后可在同一草稿点 **Retry document upload**，从家庭节点确认的偏移继续。提交后附件进入当前会话，可由接管设备读取。 [分块续传](../docs/edge-api.md#分块续传)

本机推理绑定手机回环地址。也可以在手机上打开或粘贴邀请链接。 [家庭节点与接管接口](../docs/edge-api.md#跨设备接管)

## 响应录音请求

在共享工作区打开 **Recording requested**。进入录音页后，授予麦克风权限、录制、试听，再点 **Send recording**。家庭节点会用配置好的本机转录插件生成文字，并将字幕附件保存到原运行。录音最长 15 秒，继续原运行时可引用转录。 [录音请求](../docs/edge-api.md#手机录音请求)

## 响应拍照请求

1. 桌面任务选用含 `vision = true` 目标的对话路由后，点 **请手机拍照** 并选择已配对的 Android 设备。也可以在运行前用 **手机采集授权** 选中照片和对应设备，允许 Agent 在该运行中请求一张照片。
2. 手机在当前运行里查看拍照用途，然后点 **Open camera**。也可从任务首页的 **Photo requested** 打开请求。拍照后先预览，点 **Send photo** 才会上传。可从 **Request options → Decline request** 拒绝请求。
3. 照片上传到家庭节点，保存在原运行。在 Android 的运行详情点 **Preview** 可打开对应照片。回到电脑点 **继续运行**，或把这次运行交给具备图像能力的执行设备。

