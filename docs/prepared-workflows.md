# 预制流程的发布与接入

强模型在准备阶段阅读工具契约、源材料和包格式，生成流程候选。独立采集的回放用例通过后，网站提供流程包的查找、检查和下载。客户端保管凭据、绑定工具并执行流程。已下载的包和运行器可以在断开目录网站后继续使用，具体工具仍需按其本机配置访问。

官网接收公开 GitHub Skill 目录、`SKILL.md` 文件、skills.sh 或 ClawHub 链接，返回可安装的 Skill ZIP。原始说明、脚本、参考资料和来源摘要随包保留。已有同版本桥接时，入口 `SKILL.md` 会列出可直接调用的操作，并指向原始工作流。来源包含多个 Skill 时，填写要包装的具体目录或 `SKILL.md` 链接。 [包装现有 Skill](https://mocon.cc/prepared/)

## 三个阶段

| 阶段 | 交付 | 验收 |
| --- | --- | --- |
| Mocon 自用 | 官网上的目录、可按版本下载的流程包、Edge 的原生安装和执行接口，以及调用脚本。 | 安装时校验网站摘要，执行时固定版本和摘要。验证空结果、权限收回、模型用量与延迟。 |
| 工具和技能开发者 | 共用包格式。提供离线准备材料、候选验证、回放及静态目录生成。开发者维护部署端能力绑定和已核验样本。 | 同一个候选能通过契约校验和独立样本回放，并从自有目录下载后运行。应用或工具升级后，用同一测试集比较原生行为。 |
| 其他 Agent 的技能与工具 | 从 Agent Skills 的 `SKILL.md`、MCP 客户端配置或 `tools/list` 快照准备转换材料。已有可核验、可绑定的操作可转成预制包。对接方可通过 CLI 或 MCP stdio 调用。 | 在外部 Agent 或工具端复跑真实任务，比较调用、结果、权限和模型用量。保留尚需模型判断或缺本机能力的部分，记录转化范围。 |

目录提供资料回查、时区换算、PDF 读取、创建目录和 Microsoft Learn 搜索的流程包，以及目录 JSON、运行脚本和制作脚本。这些场景都支持一句话命令。准备工具可从 Skill 或工具快照生成候选，独立回放通过后可导出为 Agent Skill。 [公开目录](https://mocon.cc/prepared/)

## 本机运行与发布

在项目目录执行下面的命令，可本机预览 `/prepared/`，取得包和运行脚本。安装本地 Mocon 的资料检索工作流，开启本机 Edge，并在当前终端设置 `MOCON_EDGE_TOKEN`。 [Edge 设置](edge-api.md#自定义部署)

```sh
node site/build.mjs
node site/check.mjs
python -m http.server 4173 --bind 127.0.0.1 --directory site-dist
```

`/prepared/index.json` 提供每个版本的下载路径、SHA-256、所需能力和运行器信息。把包和脚本复制到目标设备后可以本机运行。使用支持原生预制包的 Mocon 时，从已信任的目录取得摘要，先安装，再运行已固定的版本。

`fetch` 按包 ID 和明确版本取包，核对目录摘要与包内 ID、版本后写入本机。默认使用 Mocon 官网。`--catalog` 接受可信的 HTTPS 目录 URL、本机回环 HTTP 或本地目录。可用 `--sha256` 固定包摘要，或用 `--catalog-sha256` 固定整个目录索引。加 `--install` 会把已验证的同一份包安装到本机 Edge，直接下载时可沿用现有 Agent 的绑定流程。

```sh
python -X utf8 run.py fetch library-lookup --version 1.1.0 --install
python -X utf8 run.py fetch mcp-git-working-tree-status --version 1.0.0 --catalog my-catalog --output downloads
```

相同下载可重复执行。同名文件内容冲突时，下载会退出并保留原文件。下载脚本从同一目录地址读取包文件。Edge 令牌仅用于本机安装。

手头已有包文件时，用 `install` 将指定版本安装到本机 Edge，再用 `run-installed` 按包内句式运行。

```sh
python -X utf8 prepared/run.py install prepared/recipes/library-lookup-1.1.0.json --sha256 PACKAGE_SHA256
python -X utf8 prepared/run.py run-installed prepared/recipes/library-lookup-1.1.0.json --sha256 PACKAGE_SHA256 --command "查资料「验收期限」并打开原文"
python -X utf8 examples/prepared-library-lookup/check.py target/debug/mocon.exe
```

这里的 `PACKAGE_SHA256` 替换为下载页上该版本的摘要。Mocon 把包保存到自己的数据目录，用原生执行器读取。完全相同的包可以重复安装。同版本不同内容须改用新版本。若使用只提供资料库接口的 Mocon，可用 `run` 模式执行下载的同一份包。

检查从站点测试服务器下载真实构建产物，通过原生执行、便携运行器、MCP 和导出的 Skill 执行器检索并读取 Mocon 中的合成资料。验证了多个版本并存、重启后按摘要执行、同版本不可替换、重复输入字段拒绝、结果超过 120 KiB 拒绝、无命中及移出资料库后的行为。重启后的 30 次原生一句话执行触发 0 次模型请求，本机 P50 为 6.1 毫秒，P95 为 10.0 毫秒。

原生接口使用既有的 Edge 鉴权。管理员可以用 `PUT /v1/prepared/{id}/{version}` 上传包原文，带上 `X-Mocon-Package-Sha256`。经授权的客户端可以 `GET /v1/prepared` 获取已安装版本。用 `POST /v1/prepared/{id}/{version}/run` 传入对象，或用同一版本的 `/command` 传入一句 UTF-8 文本。两种方式均带上版本摘要，返回包 ID、版本、摘要及执行结果。 [Edge 接口](edge-api.md#预制流程)

Vercel 构建沿用现有配置。网站的职责是发布目录与版本文件，开发或使用流程时的实际工具请求由客户端发送给本机能力。哈希用于识别下载是否与所信任目录一致。发布者签名、镜像信任和更新策略是多开发者发布时需要验证的独立环节。

### 生成开发者自己的目录

`batch` 在通过验收的任务目录里保存 `verification.json`，包含本次回放和所用契约。用 `catalog` 接收一个或多个批次的输出目录，重新核对包和验收记录的摘要，离线回放后生成静态目录。`index.html` 可直接打开，也可将整个目录放在静态网站上。合并批次时，同一 ID 和版本须有相同摘要。

```sh
python -X utf8 prepare.py catalog reviewed-a reviewed-b --output my-catalog --title "团队预制流程"
python -m http.server 4173 --bind 127.0.0.1 --directory my-catalog
```

可分发目录包含流程包、`run.py`、`prepare.py` 和 `index.json`。批次目录里的验收记录、准备材料及工具凭据由开发者本机保管。用户下载后按自己的权限选择绑定。早期批次可用已有候选和样本重新运行，以生成发布所需的验收记录。

在自有目录页勾选独立执行的只读 MCP 流程，填写已有 Agent 配置或本机扫描目录，即可复制一条组合安装命令。安装命令同时固定目录和所选包的摘要。网页会自动填入所在网站的 `index.json` 地址。离线时打开解压目录里的 `index.html`，在同目录运行命令，或者填写本机目录索引的路径。

## 准备候选包

开发者可以手写一份包，也可以把任务、工具契约和已经验证的样本交给能力较强的模型。离线方式先生成一份准备材料，再交给开发者选用的模型生成候选和未覆盖部分。

在目录页下载 `prepare.py` 和 `run.py`，将两份脚本放在同一目录即可使用制作工具。`brief` 自带格式示例。持有现成的 MCP 能力契约时，`brief --contract contract.json` 可以直接使用该契约。

```sh
python -X utf8 prepared/prepare.py brief --task "检索并核验原文" --skill path/to/SKILL.md --tools tools-list.json --tool search
python -X utf8 prepared/prepare.py review prepared/recipes/library-lookup-1.0.0.json prepared/replays/library-lookup-1.0.0.json
```

准备材料支持明确选择导入的工具和 Skill 文件。`--skill` 接受 `SKILL.md`、Skill 目录、`.zip` 和 ZIP 格式的 `.skill`。压缩包有多个 Skill 时，用 `--skill-entry` 选择 `SKILL.md` 在包内的完整相对路径。用 `--include` 按所选 Skill 目录添加源码或参考文本。发布前用独立核验的请求回放，比较参数、结果、拒绝边界和调用次数。还可覆盖多轮沿用、工具定义变化、失败及权限收回。

给 `brief` 加 `--draft-model` 和 `--draft-port`，可把材料交给本机 OpenAI 兼容模型服务。标准输出写入通过格式与工具契约校验的候选包，标准错误输出记录未覆盖项和模型用量。接着用 `review` 对独立样本回放。这里用 POSIX shell 保存候选文件。

```sh
python -X utf8 prepared/prepare.py brief --task "生成 utc-to-shanghai 1.0.0，必填输入为 UTC HH:MM 字符串 time，输出上海时间的原始工具结果" --tools tools-list.json --tool convert_time --contract contract.json --draft-model prepared-author-35b --draft-port 18246 > candidate.json
python -X utf8 prepared/prepare.py review candidate.json replay.json --contract contract.json
```

也可为 `brief` 或 `batch` 指定推理服务。`--draft-url` 填完整的 Chat Completions 地址。支持 HTTPS 和本机回环 HTTP。服务应支持 `temperature`、`max_tokens` 和 JSON 对象响应格式。`--draft-token-env` 填持有 Bearer 凭据的本机环境变量名，凭据由脚本发送到指定服务。

```sh
python -X utf8 prepare.py batch jobs.json --output reviewed --draft-model YOUR_MODEL_ID --draft-url https://model.example.com/v1/chat/completions --draft-token-env MOCON_DRAFT_TOKEN --draft-retries 2
```

`batch` 向所选推理服务发送任务、选中的源材料和契约。发生修订时也可能发送失败的开发样本摘要。独立验收用例留在本机。下载者运行已经验收的包时，按本机绑定调用工具。

本机 Qwen3.6-35B-A3B 的时区试制中，首份候选带了多余字段，第二份改变了返回结构。两份分别被格式校验和独立回放拦住。明确格式后，第三次生成通过两条独立样本，用时 66.8 秒，共 2165 token。

同一模型为 `1.1.0` 生成两条中文命令句式，用时 69.8 秒，共 2269 token。两条句式分别用独立样本回放，生成包也通过了真实 Time MCP 的 Edge 和 stdio 联测。

### 批量导入和验收

可以先扫描已安装的 Skill 目录和市场 ZIP，生成 `jobs.json` 与固定的只读工具快照。扫描时可以用本机可信的 `--bindings` 获取工具契约，或者用可重复的 `--contract` 参数完全离线导入。省略 Skill 来源时，每个只读 MCP 工具生成一个任务。

```sh
python -X utf8 prepare.py scan path/to/skills datefmt-lite.zip --bindings time-bindings.json --output inventory
python -X utf8 prepare.py scan --contract contract.json --output tools-inventory
python -X utf8 prepare.py scan --tools time=time-tools.json --tools docs=docs-tools.json --output catalog-inventory
python -X utf8 prepare.py batch inventory/jobs.json --output briefs
```

从可信的 Agent 配置直接导入时，逐个点名要连接的服务。可读取 OpenCode 的 `mcp`、Pi 等客户端的 `mcpServers`、VS Code MCP JSON 的 `servers`，以及 Codex `config.toml` 的 `mcp_servers`。结果包含 `jobs.json`、固定的 `contracts/` 和可供同一执行环境使用的 `bindings.json`。导入会启动选中的本地程序或连接选中的 HTTP 服务，并读取工具清单。

```sh
python -X utf8 prepare.py scan --client-config opencode.json --server time --output inventory
python -X utf8 prepare.py batch inventory/jobs.json --output briefs
```

stdio 的相对路径默认按配置文件所在目录解析，可以用 `--cwd` 指定项目目录。配置里的 `cwd` 可为该服务覆盖默认值。Windows 上使用 `.exe` 和参数。将 stdio 所需变量设在进程环境；可在配置里引用同名变量，例如 `{env:API_TOKEN}`。Streamable HTTP 可使用 `Authorization: Bearer ${env:API_TOKEN}`。生成的绑定保留环境变量名、启动参数和路径，供本机保存。OAuth、SSE 旧传输以及依赖客户端展开的路径可经已记录的 `tools/list` 快照完成离线导入。

实测由 Pi CLI 生成 Time 服务配置，扫描得到三个工具。从其中选取 `get_time_ago` 制作流程包，公开分钟数和时区两个输入。使用生成的绑定直接运行，两个独立回放和两个实时请求均通过。OpenCode 格式的 Filesystem 和 Microsoft Learn 配置合并生成十三项制作任务和对应绑定。 [分钟查询包](https://mocon.cc/prepared/#mcp-time-get-time-ago-1.0.0) · [回放](../prepared/replays/mcp-time-get-time-ago-1.0.0.json)

`--tools NAME=FILE` 批量导入其他 MCP 客户端记录的原始 `tools/list`。每个命名空间对应一个服务。文件可以是完整 JSON-RPC 回复或其 `result` 对象。有多页时先合并 `tools`。扫描不连接服务，按运行器的规则固定工具契约，只有明确声明 `readOnlyHint: true` 且未声明破坏性的工具会进入候选，其他项通过 `excluded_tools` 报告。批处理依然需要独立回放后才导出，执行时使用操作者提供的本机绑定。

对缺少只读注解的工具，操作者核对实现后可在读取本机客户端配置时加 `--read-only 服务名=工具名`。`scan`、`bind` 和 `catalog-install` 均接受此声明。安装器保存原始工具契约和摘要，把只读授权记录在本机绑定中。上游明确声明写入或破坏性，以及客户端已排除的工具，仍会被拒绝。官网组合安装面板也可填写同样的声明。

实测一起导入 Time、Microsoft Learn 和 Filesystem 的三份原始工具清单，生成十六份制作材料，报告六项写入工具。从其中选取 Filesystem 的目录列表操作制作流程包。离线契约与实时契约的摘要一致，两条独立样本通过回放。官网下载的同一份包在薄运行器和原生 Mocon Edge 上分别通过两次单句实跑，执行阶段未请求模型。OpenCode 搭配 Qwen3.5-2B 只填写 `path`，一次工具调用返回了中文路径下的正确文件名。 [目录列表包](https://mocon.cc/prepared/#mcp-filesystem-list-directory-1.0.0) · [回放](../prepared/replays/mcp-filesystem-list-directory-1.0.0.json)

扫描 ZIP 或 `.skill` 时，每个 `SKILL.md` 单独生成一个任务，`skill_entry` 保存包内位置。批处理直接读取该条目，`include` 相对于所选 Skill 的目录。缺少 `SKILL.md` 或损坏的归档由批处理逐项报告。清单上限为 512 KiB，每份 Skill 导入文本上限为 256 KiB，每份归档上限为 32 MiB。生成的流程包上限为 64 KiB。离线交给模型时可传送批处理生成的 `brief.json`。

要把本地 Skill 和工具契约一起交给另一台机器制作，扫描时加 `--snapshot-skills`。已有 ZIP 和 `.skill` 按原字节保存，Skill 目录会打包进扫描结果的 `skills/`。目录快照只保存普通文件，跳过符号链接、目录联接和 `.git`。清单中的 Skill 路径相对于 `jobs.json`，并记录 `skill_sha256`。`batch` 先校验快照再读取正文及选定的引用文件。候选和回放也可放入该目录，用相对路径引用。本地 Skill 快照每批合计最多 32 MiB。

```sh
python -X utf8 prepare.py scan path/to/skills market.zip --contract contract.json --snapshot-skills --output offline-intake
python -X utf8 prepare.py batch offline-intake/jobs.json --output briefs
```

用 ClawHub 的 `datefmt-lite` ZIP 和 skills.sh 的 `dotnet-timezone` 目录做了一次离线交接。将扫描目录、已审候选和独立样本复制到隔离目录，禁止访问原始路径、网络和外部进程。两个包均通过回放，共四条样本，源内容与包摘要都和原版本一致。两个包随后一起生成了本地静态目录。

MCP 服务声明 Skills 扩展时，`fetch-skill` 从可信客户端配置连接指定服务，按 `skill://名称/SKILL.md` 保存一个可离线导入的 ZIP。可重复用 `--include` 保存目录里声明的引用文本，并在制作清单中选用这些文件。脚本逐个核对服务声明的 UTF-8 大小和 SHA-256，全部通过后才写新文件。每条 MCP 响应上限为 128 KiB，选中文本合计上限为 256 KiB。 [Hugging Face MCP](https://huggingface.co/mcp)

```sh
python -X utf8 prepare.py fetch-skill skill://hf-cli/SKILL.md --client-config huggingface-mcp.example.json --server hf --output hf-cli.zip
python -X utf8 prepare.py scan hf-cli.zip --client-config huggingface-mcp.example.json --server hf --output hf-inventory
python -X utf8 prepare.py batch hf-inventory/jobs.json --output hf-briefs
```

扫描同时获取工具契约时需要连接服务。已有本地契约或 `tools/list` 快照时，可用 `--contract` 或 `--tools` 离线扫描同一个 ZIP。 [Hugging Face 配置模板](../examples/prepared-huggingface/mcp.example.json)

批量导入时，可用 `scan --mcp-skill SERVER URI [引用文件 ...]` 重复选取远端 Skill。服务名须出现在 `--server` 中。同一服务的 Skill 目录、所选资源和工具契约共用一次 MCP 会话。扫描目录下的 `skills/` 保存已核验 ZIP，`jobs.json` 使用相对路径引用它们。扫描报告带有每个 ZIP 的摘要，把整个目录复制到离线机器即可生成制作材料。单个 Skill 的文本上限为 256 KiB，每次扫描的远端 Skill 文本总量上限为 32 MiB。

```sh
python -X utf8 prepare.py scan --client-config huggingface-mcp.example.json --server hf --mcp-skill hf skill://hf-cli/SKILL.md --mcp-skill hf skill://huggingface-gradio/SKILL.md references/api-signatures.md --output hf-market
python -X utf8 prepare.py batch hf-market/jobs.json --output hf-market-briefs
```

同一配置选取 Hugging Face 和 Microsoft Learn 的两个服务，实测得到两个 Skill 快照和六份只读工具契约。`hf-cli` 和 `huggingface-gradio` 的 ZIP 与单项抓取结果逐字节一致。用批量快照离线验收、导出并安装 `hf-cli` 的模型查询子流程后，两条真实调用均通过。

用 Anthropic 官方仓库 ZIP 和一份将 ClawHub 原始 ZIP 保存成 `.skill` 的样本实测，两个归档共生成 21 份制作材料。PDF 和日期格式化两个已审候选从归档条目重新离线导出，通过四条独立回放。 [Anthropic Skills](https://github.com/anthropics/skills/tree/c82f95bc9d46711013adb11f692bcd915f559ce0) · [datefmt-lite](https://clawhub.ai/terrycarter1985/skills/datefmt-lite)

### 批量预制成可安装的 Skill ZIP

`build-skills` 可直接消费 `scan` 生成的 Skill 清单。可混合输入仓库目录、ZIP 和 `.skill`，一个归档内的每个 Skill 各有一个任务。以下命令将输入快照和授权工具固定在同一个目录，并用本机模型制作。先将 `prepare.py`、`run.py`、`skill-wrap.py` 放在一起。

```sh
python -X utf8 prepare.py scan path/to/skills market.zip --client-config upstream.json --server time --snapshot-skills --output intake
python -X utf8 prepare.py build-skills intake/jobs.json --inventory intake --draft-model local-author --output bulk
```

每份 Skill 生成在 `bulk/skill-任务ID/`。成功的试用 ZIP 可以单独导入 Mocon 或用 `catalog-install --skill` 安装到其他 Agent。本机模型与 MCP 工具都使用本地绑定时可以离线完成。快照有摘要时，制作器按读取到的归档内容校验，再选择对应的 `SKILL.md`。开发者可缩小各任务的 `contracts` 列表，制作模型只看到所选工具，且选中的契约须与本机清单的名称和摘要一致。任务里的 `include` 可额外指定包内文本参考资料。

`bulk/report.json` 每完成一项就更新，列出产物、摘要、未覆盖功能以及制作和回放记录的路径。`preview` 表示产出试用包，`prepared` 表示通过了独立验收，`partial` 表示只通过了部分候选，`uncovered` 表示现有工具无法覆盖可制备的操作，`failed` 表示发生制作错误。各项独立执行，出现 `partial` 或 `failed` 时整条命令返回非零。已有成品可用报告里的 `source` 和 `offline_manifest` 交给 `build-skill` 离线重建。

把 Anthropic PDF、`dotnet-timezone` 和 ClawHub `datefmt-lite` 放入同一份市场归档，分别选用 Poppler、Time MCP 和 GNU `date`。Qwen3.5-4B Q4 生成三个试用包，共五项操作通过自动探针，三个 ZIP 均可按摘要原样离线重建并导入 Mocon，也通过了 Pi 或 OpenCode 的注册。独立复查验证了 PDF 正文与页数、东京当前时间和 ISO 转 Unix 秒。时区换算候选虽然通过自动探针，却回传了源时间。改用目标字段并提供独立期望值后，`--reference` 验收得到东京次日 `08:55 +09:00`。

#### 批量验收并生成正式包

在 `jobs.json` 的 Skill 任务里加入 `references`，用操作 ID 对应录制计划。路径相对于 `jobs.json`。可从试用包旁的 `discovery/plan-*.json` 取出候选计划，核对参数、调用和 `result_from`，再给每个用例填写独立核对的 `result`。

```json
{
  "references": {
    "convert-timezone": "reviews/convert-timezone.json"
  }
}
```

任务含有 `references` 时，制作器在本机执行计划，逐条比较实跑结果和预期值，再回放并把通过的操作打入 `*-prepared.zip`。同一批次可以同时生成正式包和试用包。全部任务都提供计划时，整批可以省略 `--draft-model`。

```sh
python -X utf8 prepare.py build-skills intake/jobs.json --inventory intake --output reviewed-bulk
```

同一批次实测三份正式包。`dotnet-timezone` 验证跨日换算和半小时之外的时区偏移，`datefmt-lite` 验证 ISO 时间戳与 Unix 秒往返，PDF 验证实际正文。故意读取源时间的第四项因结果不符而失败。三份正式 ZIP 均成功导入 Mocon，核对了 Pi 或 OpenCode 的注册，并离线重建出相同的 SHA-256。该批次只使用本机工具和独立期望值。

### 从网站下载整套 Skill，再离线预制

提交 GitHub、skills.sh 或 ClawHub 的公开 Skill 链接后，网站返回一个可安装的 ZIP。包内有入口、原始说明、脚本、参考资料和来源记录。把 ZIP 或解压后的 Skill 目录传给 `prepare.py brief`，制作材料会读取原始说明，并比对来源记录中的 SHA-256。引用文件仍以原 Skill 目录为起点。扫描归档后可以用相同方式跑 `batch`。 [Skill 包装入口](https://mocon.cc/prepared/)

```bash
python -X utf8 prepared/prepare.py brief --task "为 PDF 的文本提取准备少参数入口" --skill pdf-wrapped.zip --include REFERENCE.md
```

开发者可以用同一个脚本离线计算源内容摘要和组装整包。将摘要写入桥接目录的 `SOURCE.sha256`，把给 Agent 的简短入口写入 `ENTRY.md`，在目录内放入所需脚本和资源。脚本按路径与字节匹配原 Skill 的所有文件，并检查新增路径。原入口和引用保持可用。已发布的桥接放在 `prepared/skill-bridges/<skill-name>/`，网站会自动装入同一内容版本。

```bash
python -X utf8 skill-wrap.py pdf-wrapped.zip
python -X utf8 skill-wrap.py pdf-wrapped.zip --bridge path/to/pdf-bridge --output pdf-prepared.zip
```

### 把同一个 Skill 的验收结果装进一个 ZIP

`build-skill` 将批次任务固定到同一份源快照。准备模型可以走本机或 HTTPS，也可以在任务中填入已有的 `candidate`，从本地 ZIP 离线重建。将 `prepare.py`、`run.py` 和 `skill-wrap.py` 放在同一目录。`jobs.json` 使用下文的批次任务格式，省略每项的 `skill` 路径，按操作提供契约及独立回放。

```sh
python -X utf8 prepare.py build-skill https://skills.sh/github/awesome-copilot/dotnet-timezone jobs.json --draft-model local-author --output prepared-skill
python -X utf8 prepare.py catalog-install --skill prepared-skill/dotnet-timezone-prepared.zip --client-config upstream.json --server time --format pi --output installed-skill
```

第一条命令输出源 ZIP、逐项报告、桥接目录和一个成品 ZIP。通过独立回放的外部只读操作共用包内的一份运行脚本。原 Skill 的说明、参考资料和脚本随包保留。第二条命令可直接读取成品 ZIP 或已解压的 Skill 目录，并按契约绑定本机工具。也可选择 `--format codex` 或 `--format opencode`。本机绑定和验收记录留在本机。

已有执行设备的工具扫描时，可在断网环境安装成品 ZIP。安装仍使用扫描目录中的本机路径，实际调用时会重新核对工具契约。

```sh
python -X utf8 prepare.py catalog-install --skill dotnet-timezone-prepared.zip --inventory inventory --format opencode --output installed-skill
```

带 `clock_input` 的操作允许 MCP 时刻字段接收 `HH:MM` 或用户的口语时间原文。Pi 和 OpenCode 安装配置还附带一段本机扩展。它使用本轮原话提取唯一明确的时刻，调用工具前填入该字段。工具成功返回后，扩展也把实际用到的时间写入下一次模型请求中的对应调用记录。Pi 可用 `--agent-dir installed-skill` 加载生成的 `mcp.json` 和 `extensions/`。OpenCode 的配置已包含本机插件路径，合并到现有配置时保留对应的 `mcp` 与 `plugin` 项。

用同一份 `dotnet-timezone` 和 Qwen3.5-2B Q4 比较了两款客户端。原句询问「今天世界协调时间晚上十一点五十五，换成东京同事那边是几点」，另测一条改述。对照组由模型填写 `HH:MM`，桥接组从原话提取时间。每个客户端各运行两条请求。用回环代理核对第二轮模型实际收到的参数。Token 计入任务的两轮模型用量，OpenCode 单独生成会话标题的请求另计。

| 客户端 | 工具结果正确 | 最终答复正确 | 每题平均 token |
| --- | --- | --- | --- |
| Pi | 0/2 → 2/2 | 0/2 → 2/2 | 1,207.5 → 1,262.5 |
| OpenCode 1.4.7 | 0/2 → 2/2 | 0/2 → 1/2 | 1,400 → 1,458 |

对照组四次都传了 `21:55`。桥接组四次工具结果都是东京次日 `08:55 +09:00`，回传给模型的源时间均为 `23:55`。OpenCode 有一次把 `08:55` 写成晚上。早期 OpenCode 测试启用了纯模式，跳过了外部插件，那次正确的工具结果来自 MCP 对口语参数的解析。本次从客户端日志确认了本机插件加载。

已有 `capture` 格式录制计划时，可用 `--inventory` 和每项 `--reference ID PLAN` 直接制作整包。每份计划的用例共用输入类型、调用和结果引用。工具只公开计划里的命名输入，固定参数和多步调用留在桥接内。制作时按扫描目录的契约调用本机工具，再核对计划中的预期结果并回放。旧计划中的 `command` 不进入生成的工具。可在计划顶层写 `title`、`description` 和 `version`。

若一个输入接收 `HH:MM` 时刻，可在录制计划顶层写 `"clock_input": "time"`，其中 `time` 是输入名。各录制样例使用 `HH:MM`。制作时也可从明确声明 24 小时制 `HH:MM` 的工具契约与实跑样例识别该输入。Mocon 从本轮原话中识别到恰好一个明确时刻时，会直接填入该字段，并把该字段从本轮工具参数里移除。多个时刻和含糊时段仍由模型处理。整包索引保留此声明，离线重建沿用。

```sh
python -X utf8 prepare.py build-skill SKILL_URL --inventory inventory --reference operation-a operation-a.json --reference operation-b operation-b.json --output prepared
python -X utf8 prepare.py build-skill prepared/NAME-wrapped.zip prepared/references/replay-jobs.json --output offline
```

第一条命令生成制作任务、候选和录制结果。第二条使用同一源 ZIP 和首次制作保存的回放离线重建，原工具进程也无需启动。

开发者可用下面的命令将通过独立验收的构建整理为网站发布目录。命令会回放验收用例，并核对从源 ZIP 重建的成品与原成品字节一致。用 `--reference` 制作的每条验收用例须提供独立核对的 `result`。

```sh
python -X utf8 prepared/prepare.py publish-skill prepared-build --output prepared/skill-bridges
```

维护者部署生成的 `<skill>--<源内容 SHA-256>/` 后，用户提交该 Skill 的原网址即可下载 `*-prepared.zip`。同一个 Skill 可同时上架多个源版本，网站按源文件内容匹配发布目录。

World Timezone Pro 的正式包覆盖当天任意两个 IANA 时区之间的换算，以及指定时区的实时时钟。两项操作通过四条独立验收，保留了源说明和原脚本。在官网浏览器提交原网址，所得 ZIP 与本地正式产物逐字节一致。下载后在 Mocon Edge 实跑了跨日换算和加尔各答时钟，也为 Pi 与 OpenCode 注册了这两项操作。 [源 Skill](https://clawhub.ai/darbling/world-timezone-pro) · [包装入口](https://mocon.cc/prepared/)

### 从网址自动发现可调用操作

用 `scan --client-config` 生成本机工具清单后，可启动一个只监听 `127.0.0.1` 的制作网页。模型从原 Skill 和所选工具契约发现候选，并生成调用样例。Mocon 核对契约、实际调用工具并回放，通过的操作随整套 Skill 进入 `*-preview.zip`。源文件和制作记录保存在本机输出目录；试用包的操作索引标有 `generated-probes`。

```sh
python -X utf8 prepare.py scan --client-config upstream.json --server time --output inventory
python -X utf8 prepare.py serve-skills --inventory inventory --draft-model local-author --output builds
python -X utf8 prepare.py build-skill SKILL_URL --discover --inventory inventory --draft-model local-author --output trial
```

`serve-skills` 启动后，在打印的本机网址粘贴任意已支持来源的链接。CLI 也可对本地 ZIP 运行。自动发现会读取原始 `SKILL.md`，并跟进包内链接指向的 Markdown 或文本参考资料。按发现顺序读取至多六份，每份发给模型的正文最多 4 KiB。报告记录实际使用的路径、完整文件的 SHA-256 和截取标记。需要独立验收时，可以从 `discovery/` 取出计划，补上自行核对的预期结果，用 `--reference` 再制备。模型服务接收源说明、参考资料片段和工具契约。本机绑定和实跑响应留在制作设备。

自动发现要求每项操作从至少一个实际工具结果取值。制作器可把以本操作调用 ID 开头的简写结果路径规范为 `$step`，再校验契约并实跑。发现返回值只由常量组成或参数校验失败时，制作器将失败的候选及原因交给模型修正一次，保留已通过校验的候选。进入试用包的操作还须通过本机实跑与回放。

制作器也会按工具的输出契约展开模型写出的点分路径。例如，契约声明了 `target` 下的 `datetime` 时，可将 `target.datetime` 转为两级路径。契约直接声明的点分字段名会保留。待试用操作仍需通过实际工具调用，正式包继续使用独立期望值验收。

在交接班测试 Skill 中，交接换算和实时值班时钟分别写在两份链接文档里。Qwen3.5-4B Q4 只看入口时，生成了一项单地查时钟，两个目标流程都未通过。加入参考资料后，一次生成双地换算和双地时钟，两项均使用两次 Time MCP 调用，并通过独立运行检查。换算只接收一个 UTC 时刻，实时双地时钟没有参数。测试时制作阶段用量为 2,101 → 2,614 token，含缓存读取。Anthropic PDF Skill 的 `REFERENCE.md` 和 `FORMS.md` 也通过官网 ZIP 验证了可发现性。

官网对内容指纹匹配的源 Skill 直接返回已发布的桥接整包。首次提交的链接可匹配线上已验收的操作。线上用 Qwen3.5-0.8B 选择适用操作，再用公开的 Time 和 GNU date 工具核对契约、实跑并回放，将通过的操作装入试用包。当前覆盖当地时钟、当天时区换算、日期加减和时间戳核对。其余工作流可用本机工具清单制作。线上没有匹配操作时，网页返回保留原始资源的 ZIP，并提供「打开本机预制」。

在生产站浏览器首次下载 Timezone Toolkit 和 Datetime Convert 试用包，分别用时 30.27 秒和 38.88 秒。随后从官网接口重复提交，分别用时 1.64 秒和 1.78 秒。前者在 Mocon Edge 实跑通过，也生成了 Pi 和 Codex 配置。Pi 的 MCP 工具用两种中文时刻表述均得到东京次日 08:55。后者生成了 OpenCode 配置，时间戳核对和闰日日期加减也通过独立输入实跑。DOCX 链接保留原始 Skill 整包，可用 `python -X utf8 site/check-hosted-skill.py` 复测线上三条路径。 [Timezone Toolkit](https://clawhub.ai/johnnywang2001/timezone-toolkit) · [Datetime Convert](https://clawhub.ai/zzzqiuchan/datetime-convert)

#### 在官网页面提交链接，由本机完成制作

用 `--allow-website` 启动本机制作服务并保留默认端口 8788，然后在官网勾选「用本机制作没有线上成品的 Skill」。提交链接后，如果官网只返回源整包，浏览器会将同一份 ZIP 交给本机制作服务。试用包在当前页面直接下载，制作记录保存在 `builds/website-skill-*/build/`。浏览器可能会询问是否允许本站访问本机服务。 [Skill 包装网站](https://mocon.cc/prepared/)

```sh
python -X utf8 prepare.py serve-skills --inventory inventory --draft-model local-author --output builds --allow-website
```

此选项仅授权 `https://mocon.cc` 向回环地址提交 ZIP。模型配置与 MCP 绑定留在本机。本机服务不可达、正在忙或工具未覆盖时，页面仍提供原 Skill 整包。

同一次运行的制作服务可复用最近八份已通过实跑的上传试用包。重复提交相同源 ZIP 且工具清单相同时，服务先核对包内工具的实时契约，匹配后直接返回同一 ZIP，制作模型用量为零。发现实时契约变化时，页面提示重新扫描工具。此复用仅在当前制作服务进程内有效。

在官网生产页面用本机 Qwen3.5-4B 试作 World Timezone Pro，首次下载用时 45.94 秒，制作模型共用 5,818 token。保留制作服务并关闭模型进程后，再次提交同一链接，用时 2.88 秒，所得 ZIP 逐字节相同。回归检查还验证了源文件变更会重新制作，实时工具契约变更会在调用模型前拒绝旧包。

在官网生产页面用 Chromium 提交 ClawHub 的 World Timezone Pro 链接，本机 Qwen3.5-4B Q4 约 30 秒生成试用 ZIP。该包可直接导入 Mocon，所含时钟桥接实跑返回 Kolkata 的 `+05:30`。本次换算候选未通过实跑。选择本机制作时，已有正式包的 PDF 链接仍直接下载正式包。关闭本机制作服务后，用同一 World Timezone Pro 链接成功下载源 ZIP。 [World Timezone Pro](https://clawhub.ai/darbling/world-timezone-pro)

加入契约校对后复测同一链接，源包和模型原始候选逐字节一致，两次制作均用了 5,818 token。模型写出的 `target.datetime` 被展开为 `target` 和 `datetime`，换算进入试用 ZIP。用新增的独立输入复跑，UTC `23:55` 得到东京次日 `08:55 +09:00`。本次试用包覆盖实时时钟和换算，相对时间候选仍未通过校验。

#### 将制作服务接到网站

Vercel 项目可以设置 `MOCON_SKILL_BUILD_EMBEDDED=1` 启用公开操作选择器。它使用固定摘要的本机 llama.cpp 和 0.8B 模型，并复用已发布的操作。每个函数实例处理一个制作请求，并记住最近四份结果。配置独立 HTTPS 制作服务时，网站优先用独立服务，可由维护者指定模型和专用工具清单。

在制作机上配置模型，并用独立的只读 MCP 清单绑定面向公开输入的工具。准备一个随机 Bearer 凭据，存入制作机的 `MOCON_SKILL_BUILD_TOKEN` 环境变量，然后启动现有服务。

```sh
python -X utf8 prepare.py serve-skills --inventory public-inventory --draft-model local-author --draft-timeout 50 --output builds --build-token-env MOCON_SKILL_BUILD_TOKEN
```

通过 HTTPS 反向代理将 `/build` 转发到 `127.0.0.1:8788/build`。在网站部署环境设置 `MOCON_SKILL_BUILD_URL` 为该 HTTPS 地址，并将同一凭据设为 `MOCON_SKILL_BUILD_TOKEN`。网站先导入源 Skill 并查询现有发布包，随后仅将需要制作的源 ZIP 送给制作机。生成的 `*-preview.zip` 从同一次网页提交下载。工具覆盖不足或者制作服务忙时，网页仍可下载源整包，并提示本次制作状态。每个制作服务同时处理一个任务，制作结束后删除该线上任务的临时记录。

在本机测试站提交 World Timezone Pro，经 HTTPS 转发给 Qwen3.5-4B Q4 制作服务。两次浏览器提交分别约 27 秒和 30 秒，各下载了含两项桥接的试用 ZIP。查时钟和当日时区换算均在 Mocon Edge 实跑。将网站端凭据改成不匹配的值后，同一网页成功下载源整包。

用浏览器提交 ClawHub 的 World Timezone Pro 链接。Qwen3.5-4B Q4 发现的实时时钟和当日时区换算共通过 3 条实跑探针。下载的试用 ZIP 导入 Mocon 后，在隔离的 Edge 配置中绑定 Time MCP，实跑返回了 Kolkata 的 `+05:30` 以及 UTC `23:55` 对应的东京次日 `08:55`。用源 ZIP 和制作记录在模型与 MCP 服务停止后重建，结果与下载的试用 ZIP 字节一致。 [原 Skill](https://clawhub.ai/darbling/world-timezone-pro)

用 ClawHub 的 `datefmt-lite` 实测了从录制计划生成整包。ISO 时间戳核对把原 Skill 的「ISO → Unix 秒」和「Unix 秒 → UTC」合成一次调用，日期操作保留正负天数。四条用例用独立的 Python 日期结果核对实际 GNU `date` 输出。Pi 和 OpenCode 搭配 Qwen3.5-2B Q4，各自对两道题均一次调用并答对。成品内有 GNU `date` 的本机 MCP 脚本和配置模板，解压后按包内入口配置即可。断开网络连接后，官网的制作脚本从同一个上架 ZIP 恢复源文件，并用已有验收结果重建了字节一致的自动预制产物。 [原 Skill](https://clawhub.ai/terrycarter1985/skills/datefmt-lite) · [包装入口](https://mocon.cc/prepared/)

从 `dotnet-timezone` 的网址制作了 UTC 转任意 IANA 时区和读取当地时间两项操作。两个候选共通过四条独立回放。Pi 搭配 Qwen3.5-4B Q4 在一个安装目录中使用同一整包，各调用一次，对东京给出跨日后的 08:55，对上海返回带 `+08:00` 的实时时间。限制网络连接后，用原 ZIP 和已验收候选重建，再从成品 ZIP 重新导入，两个 ZIP 的 SHA-256 一致。 [原 Skill](https://skills.sh/github/awesome-copilot/dotnet-timezone)

PDF 预制桥接保留同一套上游说明和资源，在一个薄脚本下提供页数查询、指定页或全文提取、按顺序合并。查询与提取沿用 Poppler，合并使用上游说明里的 `pypdf`。页码可以传 `2-4` 或 `第 2 至 4 页`。OCR、表单等操作继续按包中原始说明运行。 [PDF 薄脚本](../prepared/skill-bridges/pdf/scripts/mocon_pdf.py)

用三个带中文文件名的样本和 12 条中文请求，对比接收底层工具参数和调用薄脚本。按实际页数、提取文字、合并文件名及内容顺序计分。调用失败可重试一次，模型给错但能执行的参数直接计失败。token 数包含工具定义、调用输出和重试，计到工具执行完成。Qwen3.5-2B Q4 从 9/12 提升到 11/12，平均 650.5 → 549.3 token。Qwen3.5-4B Q4 从 11/12 提升到 12/12，平均 716.6 → 548.9 token。2B 在两种入口都曾多选一个合并文件；4B 的底层调用曾给出无效输出名，重试仍失败。

```bash
python -X utf8 examples/prepared-pdf/check.py --poppler PATH_TO_POPPLER_BIN --bridge
```

### 在 Mocon 使用整包

在 Mocon 插件页选择「导入 Skill」，选中网站下载的 ZIP。也可以在本机运行 `mocon --install-skill pdf-prepared.zip`。ZIP 会随 Skill 一起保存，更新和回滚时一并切换。Mocon 按需读取包内文字资料。 [整包导入](../crates/mocon/src/plugins/market.rs)

含 `mocon-prepared/index.json` 的 Skill 在导入或更新时会核对操作 ID、版本和 SHA-256。在本机配置 `prepared-mcp.toml` 的只读绑定后，选中导入的 Skill，用日常语言提交任务。Mocon 在本轮提供已绑定的操作，调用前检查实时 MCP 工具契约。操作随 Skill 版本一起切换。 [绑定外部 MCP 工具](#绑定外部-mcp-工具)

只有一项操作且仅接收原话时，在 `build-skill --reference` 使用的录制计划中设置 `"request_input": "request"`，值为步骤所用的唯一有界文本字段。生成的 `SKILL.md` 使用单一入口。Mocon 向模型公布空参数工具，直接注入用户原话，并在执行成功后显示工具结果。其他 MCP 客户端可把原句传给同一个字符串字段。

当一次工具调用的返回值就能回答整个请求时，模型可以提交 `direct_reply: true`，让 Mocon 直接显示工具返回值。需要解释或组合结果时，模型可以继续组织答复。

在 Mocon Edge 一次导入 World Timezone Pro 试用 ZIP。Qwen3.5-4B Q4 查加尔各答当前时间和换算「今天世界协调时间晚上十一点五十五」各调用一次，工具结果与答复均正确。使用原版 `dotnet-timezone` 测试 Qwen3.5-2B Q4 时，查当地时间通过。「晚上十一点五十五」被填成 `21:55`，答复也报出了与工具结果不同的时间。 [原 Skill](https://skills.sh/github/awesome-copilot/dotnet-timezone)

在 `dotnet-timezone` 声明 `clock_input` 后，用同一句中文口语复测。Mocon 提取 `23:55`，2B 和 4B 均只提交东京时区与 `direct_reply: true`。工具返回和最终回复均为东京次日 `08:55 +09:00`。2B 在这个样例的模型调用由两轮减为一轮。两种模型也各用一轮完成了加尔各答时钟查询。

从 World Timezone Pro 的网址重新制备时，4B 生成了换算操作，打包器从 Time MCP 契约和探针自动加入 `clock_input`。将下载的试用包导入 Mocon 后，2B 一轮只提交 UTC、东京时区与 `direct_reply: true`，同一句口语得到相同结果。这份试用包也通过 `catalog-install --skill` 生成了 OpenCode 配置。 [原 Skill](https://clawhub.ai/darbling/world-timezone-pro)

在 Mocon Edge 导入 `datefmt-lite` 后，Qwen3.5-2B Q4 一次调用就完成了 ISO 时间戳到 Unix 秒、再换回 UTC 的两步流程。输入 `2026-09-15T07:42:00+05:30` 时，宿主执行并核对得到 `1789438320` 和 `2026-09-15T02:12:00Z`。模型答复与工具返回一致。 [原 Skill](https://clawhub.ai/terrycarter1985/skills/datefmt-lite)

#### PDF 附件

选中新版 `pdf` 工作流，添加一份或多份 PDF，然后用平常的话查页数、提取原文或合并。改写后的 `SKILL.md` 让模型调用一次 `prepared_pdf_request({})`，Mocon 把本轮原话和附件直接交给脚本。其他宿主可用同一脚本，把附件路径作为文件参数，原话通过 UTF-8 标准输入传入。查询和提取使用 Poppler，合并使用 `pypdf`。Mocon 可用 `MOCON_SKILL_PYTHON` 指定 Python。 [改写后的入口](../prepared/skill-bridges/pdf/ENTRY.md) · [PDF 附件绑定](../crates/mocon/src/plugins/skill_pdf.rs)

用三份实际 PDF 和 12 条请求做配对对照。验收页数、所选页原文及合并成品的页面顺序和名称。各组最多调用两轮，token 计到工具执行完成。原版组使用上游 `SKILL.md` 和按操作暴露的结构化工具，精简组用同一组工具和简短指导，改写组由宿主传入原话。

| Qwen3.5 Q4 | 原版成功 | 精简结构化成功 | 一句话改写成功 | 原版 → 改写平均 token |
| --- | ---: | ---: | ---: | ---: |
| 0.8B | 7/12 | 10/12 | 12/12 | 4301.0 → 380.5 |
| 2B | 8/12 | 10/12 | 12/12 | 4070.8 → 380.6 |

两款模型在改写组均首轮一次调用通过。附件名冲突、未上传文件和不连续页码的回归样例会返回澄清信息。 [可运行的对照测试](../examples/prepared-pdf/check-request.py)

将官网下载的新包导入 Mocon，用 Qwen3.5-2B 分别查总页数、提取指定页和合并两份附件。三次均只调用一次 `prepared_pdf_request({})`，宿主直接交付结果，其中合并文件的页序按实际 PDF 验收。

在 Skill 下载页可选择 PDF 或 datefmt-lite，运行 3 条或 12 条样本的对照。点击运行后，Wllama 才加载 Qwen3.5-0.8B Q4 权重。页面根据实际模型调用和已验收的样本回放计算通过率、首轮通过数和平均 token。Chromium 在生产站的三条 PDF 快速检查实测为 2/3 → 3/3，平均 1,327 → 528 token。 [在浏览器检查](https://mocon.cc/prepared/#check)

#### 日期与时间

提交 ClawHub 的 datefmt-lite 链接可获取改写版 ZIP。整包保留上游脚本及说明，一句话入口可处理 ISO 和 Unix 秒互转、RFC 2822、时区换算、日期加减和星期核对。22 条日期与时区样本通过了实际执行和打包时的独立回放。运行包内 `mocon-prepared/date_request.py` 时，通过 UTF-8 标准输入传原句即可独立检查。IANA 时区使用系统时区数据或 Python 的 `tzdata`。 [原 Skill](https://clawhub.ai/terrycarter1985/skills/datefmt-lite) · [可运行的对照测试](../examples/prepared-datefmt/check.py)

用 Qwen3.5-0.8B Q4 配对检查 ISO 和日期加减共 12 条请求，每组最多两轮。原说明加结构化工具通过 4/12，平均 2,780 token。使用相同工具配简短说明仍通过 4/12，平均 803.8 token。改写版 12 条均首轮通过，平均 361.2 token。旧版调用实际使用 GNU `date`，改写版调用原句适配器。Chromium 上的三条快速样本从 1/3 提升到 3/3，平均 2,791 → 503 token。浏览器运行模型并按已验收样本回放工具结果。 [浏览器对照](https://mocon.cc/prepared/#check)

用正式站下载的 ZIP 在本机 Mocon Edge 安装后，Qwen3.5-4B Q4 三次分别传了 `{}`、`{"pages":"2"}` 和 `{"order":[2,1]}`。检查了实际页数、第二页原文，以及下载的合并 PDF 的页面顺序。整包导入测试也覆盖了同名重复导入、上游脚本变化、更新和回滚。

实测在一个目录扫描四份 Skill，并从官方 Time MCP 获取两个只读契约。由扫描材料制作的世界时钟包，通过 Shanghai 和 New York 两条独立回放和两次直跑。Anthropic PDF 在同批只有时区工具可用时报告能力缺口，后续可提供 PDF 工具契约再处理。 [世界时钟 Skill](https://clawhub.ai/darbling/world-timezone-pro)

用 Qwen3.5-2B 通过 OpenAI Agents SDK 调用世界时钟包，标准句式和改述各测一次，每次仅允许一轮模型调用。`command` 通过 1/2，改述时缺少句式要求的引号。`--typed-inputs` 暴露单个 `timezone` 字段，通过 2/2，分别用了 363 和 365 token。

批次清单里的路径相对于清单文件。`skill` 可指向市场 ZIP 或本地 Skill 目录，`include` 指定要读的包内文本。`tools` 和 `select` 可用来导入 MCP 工具快照中的选定工具。`source` 是写进报告的来源标签。MCP 执行能力仍来自 `contracts` 指定的固定契约。

开发者可在任务里直接填写 `title` 和 `description`，固定目录展示和 Agent 选工具时看到的文字。自动生成和导入已有候选都会采用清单中的值，再执行验收。`candidate.json` 保留应用这两个字段前的候选，验收后的 `package.json`、目录和导出的 Skill 使用清单中的值。给已有包换标题或描述时，使用更高版本和 `previous`。工具契约一致时，可以用原回放验证后直接导出新版本。

```json
{
  "format": 1,
  "jobs": [
    {
      "id": "datefmt-utc-shanghai",
      "version": "1.1.0",
      "task": "只转换时区换算子流程。将今天的 UTC HH:MM 换为上海 ISO 时间戳。",
      "source": "https://clawhub.ai/terrycarter1985/skills/datefmt-lite",
      "skill": "datefmt-lite.zip",
      "include": ["scripts/dur.sh"],
      "tools": "tools-list.json",
      "select": ["convert_time"],
      "contracts": ["contract.json"],
      "draft_cases": "development-replay.json",
      "cases": "independent-replay.json"
    }
  ]
}
```

```sh
python -X utf8 prepare.py batch jobs.json --output briefs
python -X utf8 prepare.py batch jobs.json --output converted --draft-model prepared-batch-35b --draft-port 18252 --draft-timeout 340 --draft-retries 2
python -X utf8 examples/prepared-batch/check.py
```

第一条命令可以离线生成各项的 `brief.json`，由外部模型或开发者制作候选。候选文件格式为 `{"package": {...}, "uncovered": [...]}`，在清单里用 `candidate` 引用后重跑。第二条命令直接使用本机模型，`--draft-timeout` 是单次模型请求的等待秒数。ZIP 及附带的脚本在制作时按文本读取。

自动制作会从指定工具的契约补全遗漏的 SHA-256，并核对候选中显式填入的摘要。`--draft-retries` 默认是 `0`，可设为 `1` 或 `2`。模型输出截断或无法解析时，带上原准备材料和校验错误重试。已有可解析的候选时，修订请求使用候选、任务、工具契约和校验错误，省去原始 Skill 正文和示例。相同候选和错误再次出现时提前结束。`report.json` 的 `draft_attempts` 记录各次模型回复的 token 用量和候选错误。`cases` 留到最终验收阶段，回放通过后才导出。

可在任务里填写 `draft_cases`，指向用 `capture` 录制或手工编写的开发回放文件。候选通过格式与契约校验后先跑开发用例。启用重试时，失败用例的输入、预期调用和结果摘要可发送给制作模型，单次摘要最多 4096 字符。最终验收用例保存在本机。两组用例的输入须分开，开发回放结果在报告的 `draft_replay` 字段，`verification.json` 保存最终验收用例。

用完整 Hugging Face `hf-cli` Skill 和 Qwen3.5-9B Q4 实测，初稿在第一步用了引用前序结果的 `when.present`。一次自动修订移除了该条件，并通过两条独立回放。两次请求的输入分别为 11,901 和 1,875 token。任务明确要求单步执行和 `"response":"text"`，回放也核对实际响应模式。

同一 Skill 加入第三个模型仓库的开发回放后，首次修订移除了无效条件，随后开发回放发现候选误用 JSON 响应。第二次修订收到预期的文本模式和失败调用摘要，使用 2,704 输入 token 完成修正。候选通过 1 条开发回放和 2 条独立验收回放，验收记录只包含后两条。

每次指定一个新的输出目录。`report.json` 保留每项状态、来源内容摘要、模型报告的未覆盖范围和已通过的用例数。`ready` 表示清单提供的回放通过，并已导出固定摘要的 Skill。`needs_candidate` 和 `needs_replay` 分别等待候选和样本，`uncovered` 表示没有可运行候选。一项 `rejected` 会保留原因并继续处理下一项。含拒绝项的批次以状态码 1 退出。

实测同一批次导入 ClawHub 的 `datefmt-lite` ZIP 及其脚本文本，以及 skills.sh 收录的 GitHub Awesome Copilot `dotnet-timezone` 目录和 C# 参考。首轮分别发现返回值形状不符和模型超时。明确返回形状、去掉重复的工具描述并调整超时后，本机 Qwen3.6-35B-A3B 两项均导出，通过四条独立回放，用时 217.9 秒，共 8528 token。用这两份候选离线重导出，包摘要保持一致。 [ClawHub Skill](https://clawhub.ai/terrycarter1985/skills/datefmt-lite) · [skills.sh Skill](https://skills.sh/github/awesome-copilot/dotnet-timezone)

东京报告把 `convert_time` 和 `get_current_time` 编入同一份流程，已在 Mocon 和独立运行脚本上复测。OpenAI Agents SDK 搭配 Qwen3.5-2B 走同一个导出入口，两条命令各调用一次模型，每条 406 token。可以用 `把今日 UTC 23:55 换成东京时间并显示东京现在的时间` 调用，绑定模板为两个能力各提供一项配置。 [东京报告包](../prepared/recipes/dotnet-tokyo-time-report-1.0.0.json)

### 直接封装只读 MCP 工具

对单个只读 MCP 工具，`scan --passthrough` 会生成直通任务。`batch` 依据工具契约生成调用一步的候选，把输入传给原工具，再返回原结果。默认公开原工具的必填字段。可以用 `inputs` 明确选择字段，也可以用 `fixed` 填在制作时已知的参数。格式 1 可公开文本、整数和布尔值。对无法表示的约束，可以改用固定值或提供显式候选。

```sh
python -X utf8 prepare.py scan --tools time=tools-list.json --passthrough --output inventory
python -X utf8 prepare.py batch inventory/jobs.json --output reviewed
```

比如 Gradio 的契约把 `query` 声明为可选，实际使用时可以明确要求调用方提供它。对纯文本上游，在任务中设置 `response`。

```json
"passthrough": {
  "tool": "mcp.gradio.docs_mcp_search_gradio_docs",
  "inputs": ["query"],
  "response": "text"
}
```

有 `cases` 或 `reference` 的任务完成回放后可导出和安装。缺少验收时会保存候选和 `needs_replay` 状态。原服务未声明只读时，可从可信客户端配置扫描并显式声明该工具，随后按相同流程验证。

已用线上 Gradio 文档工具独立录制 Slider 和 Audio 查询。直通任务使用两条录制结果完成验收，生成开发者目录并安装为只暴露 `query` 的 MCP 工具。安装后又执行了实时 Slider 查询。制作执行了 0 次模型请求。

### 从参考调用录制独立回放

用开发者核定的原始调用和结果定义编写 `reference.json`。`capture` 按顺序直接调用固定摘要的只读 MCP 工具，保存实际参数、返回值和预期输出。`result_from` 指定如何从原始响应读取输出，可组合多个调用的结果。已知固定预期值时，再提供 `result`，录制会核对这一值，全部用例通过后才写文件。

录制备用分支时，在允许继续的参考调用上声明 `"on_error":"continue"`。工具拒绝时，回放记录用 `"error":"tool_rejected"` 记录这一次调用，`result_from` 仍可读取该步骤的 `ok`。录制成功分支时，回放保留工具的原始 `returns`，`result_from` 可从步骤的 `value` 读取它。

```json
{
  "format": 1,
  "cases": [{
    "name": "目录里有笔记",
    "inputs": {"path": "sample"},
    "command": "列出目录「sample」的内容",
    "calls": [{
      "id": "listing",
      "tool": "mcp.filesystem.list_directory",
      "arguments": {"path": {"$input": "path"}}
    }],
    "result_from": {"$step": ["listing"]},
    "result": {"content": "[FILE] note.txt"}
  }]
}
```

```sh
python -X utf8 prepare.py capture reference.json --inventory inventory --output independent-replay.json
python -X utf8 prepare.py review package.json independent-replay.json --contract inventory/contracts/mcp.filesystem.list_directory.json
```

也可在批次任务中用 `reference` 代替 `cases`，把录制和验收合在一次 `batch` 调用中。任务继续提供 `contracts`，计划和本机绑定的路径相对于 `jobs.json`。普通新包在候选通过格式和契约校验后录制，准备模型只收到制作材料。维护任务先录制现行结果，再用原有样本验收接口兼容性。

```json
{
  "reference": {
    "plan": "reference.json",
    "bindings": "inventory/bindings.json"
  }
}
```

成功录制的用例保存在任务目录的 `reference-cases.json`，批次报告中的 `recorded_cases` 指向该文件。离线复跑时可把它作为任务的 `cases`。实时契约或预期结果有差异时，该任务会被拒绝，其余任务继续。用 `catalog` 发布时，独立回放和摘要核验均在本地完成。

PDF 流程实测沿用已制备的候选，对单页和中文路径下的双页文件各录制一次正文与元数据调用。四次调用的结果与直接运行 Poppler 一致，两条回放通过。移走实时绑定后，批次仍可用已录制样本离线重新验收，生成同一摘要的包。

录制可用已有 `scan --client-config` 目录，也可传 `--bindings` 和每项能力的 `--contract`。`--timeout` 默认 180 秒，回放文件上限为 512 KiB。录制的返回值可能包含实际业务数据，文件由开发者在本机保存。批次清单的 `cases` 指向录制结果，后续验收可离线进行。

需要保留上游纯文本时，在录制计划的对应调用和流程包的对应步骤都设置 `"response": "text"`。回放同时核对响应格式、参数和结果。

Filesystem 的目录列表用例校验了两个已知文件名，其中一个目录名含中文和空格。东京时间用例各保留两个上游调用的实际结果，覆盖当日和跨日。两份包用四条录制样本通过批量验收，替换东京当前时间字段的候选被拒绝。

### 工具契约变化后的维护

在批次任务里用 `previous` 指定旧包、发布摘要和原回放。给目标包使用同一个 ID 和更高的版本。现行契约可从便携包的 `bindings` 实时读取，或用 `contracts` 指定快照进行离线维护。`previous.contracts` 可附上已归档的旧工具契约，供准备模型比较输入与输出。

```json
{
  "format": 1,
  "jobs": [{
    "id": "utc-to-shanghai",
    "version": "1.1.1",
    "task": "适配现行 Time MCP 契约，保持原命令、输入和结果。",
    "previous": {
      "package": "utc-to-shanghai-1.1.0.json",
      "sha256": "PACKAGE_SHA256",
      "cases": "old-replay.json",
      "contracts": ["old-contract.json"]
    },
    "bindings": "time-bindings.json",
    "cases": "current-replay.json"
  }]
}
```

用独立客户端记录现行工具的参数和返回值。新的回放须覆盖原来的请求、句式和预期结果，底层调用记录可以随工具升级更新。新包保留原输入定义、命令句式和读写授权类型。摘要一致时，报告为 `unchanged`。摘要变化后，`batch` 先试用新摘要回放原步骤。回放通过则导出新版本，报告的 `strategy` 为 `repin`。需要改步骤时，可用 `--draft-model` 生成候选，也可离线提供候选。旧版和新版的回放数据留在验收环节。 [官网制作工具](https://mocon.cc/prepared/)

```sh
python -X utf8 prepare.py batch update-jobs.json --output reviewed-update
```

重新制作时，模型只拟步骤和结果绑定，工具从旧包复制调用接口并使用目标版本。产物写入指定的新目录，报告记录旧包摘要、变化的工具契约和验收结果。老版本使用原绑定和摘要执行。把老版本接到已变更的工具时，运行器会要求核对契约。

## 包契约与外部 Agent

格式 1 的包是 JSON。它声明 ID、版本、必填输入、有序调用和结果绑定。表达式 `{"$input":"keyword"}` 读取输入，`{"$step":["search","hits"]}` 读取前序结果，`{"$item":["citation"]}` 在逐项调用中读取当前元素。每次逐项调用限制为十项，前向步骤限八步。初始运行器绑定资料库字面检索和原文读取。敏感操作需要将相应能力的授权、状态、幂等和错误处理做成独立的本地绑定，再考虑加入可发布范围。

步骤可用 `when` 决定是否调用工具。`{"present":{"$step":["search","hits",0,"citation"]}}` 检查前序结果路径是否存在且值非 `null`，因此空列表会跳过回查原文。`{"equals":[{"$input":"confirmed"},true]}` 对比两个常量或输入、前序结果引用。相等比较支持字符串、整数、布尔值和 `null`，整数 `1` 与布尔值 `true` 各自保留类型。条件在解析工具参数和 `each` 之前求值，跳过的步骤输出 `null`。运行前仍核对包内全部工具的授权与契约。 [核对资料库首条原文示例](../prepared/recipes/library-first-source-1.0.0.json)

只读 MCP 步骤可设 `"on_error":"continue"`。成功时返回 `{"ok":true,"value":…}`。工具明确返回 `isError: true` 时，改为 `{"ok":false,"error":"tool_rejected"}` 并执行后续步骤。备用步骤可用 `"when":{"equals":[{"$step":["primary","ok"]},false]}` 判断主步骤是否被拒绝。`each` 为每次调用保留一个对应结果。宿主授权失败、契约变更、请求超时、协议错误和写入失败仍会结束流程。 [只读备用分支示例](../examples/prepared-weather/check.py)

主备分支共享一个输出字段时，可在 `result` 或后续工具参数使用 `{"$coalesce":[{"$step":["primary","value"]},{"$step":["backup"]}]}`。按声明顺序检查 2–8 个前序引用，选择第一个存在且非 `null` 的值。`false`、`0` 和空列表都可作为结果。所有候选缺值时返回 `null`。`when` 仍决定哪些步骤执行。 [主备结果回放](../examples/prepared-weather/check.py)

```sh
python -X utf8 prepared/run.py replay prepared/recipes/library-first-source-1.0.0.json --cases prepared/replays/library-first-source-1.0.0.json
```

外部 MCP 步骤可声明 `"response": "text"`，将 `TextContent` 按原顺序用换行连接为字符串，保留每块的首尾空白。文本上限为 48 KiB。文本模式遇到图片、资源等其他内容类型会返回错误。省略该字段时，沿用结构化结果或 JSON 文本的解析规则。

可为包添加 `commands`，每包最多八条固定句式。`查资料「{keyword}」并打开原文` 把引号内的文字传给 `keyword`。每个声明的输入在每条句式中出现一次，句式需要固定开头，相邻字段之间需要固定文字。字符串沿用输入定义，整数使用十进制，布尔值可用 `是`、`否`、`true` 或 `false`。匹配要求整句通过，并沿用包中的输入限制。独立回放可在用例中提供 `command`，核对解析值与记录的 `inputs` 一致。

其他 Agent 可从工作流或脚本直接调用 `run`，或用 MCP stdio 将同一个包作为一项工具。`stdio`、`stdio-installed` 和导出的 Skill 默认接收包声明的具名输入。`--typed-inputs` 兼容已有配置。原生包的 `--command` 可以作为人直接执行时的句式入口。下面使用进程已有的 `MOCON_EDGE_TOKEN` 调用现有 Mocon 能力。

```sh
python -X utf8 prepared/run.py stdio prepared/recipes/library-lookup-1.1.0.json
python -X utf8 prepared/run.py stdio-installed prepared/recipes/library-lookup-1.1.0.json --sha256 PACKAGE_SHA256
```

如果宿主已经持有查询原文、选中的文件路径或其他精确值，可用 `--input NAME=VALUE` 在启动 `stdio` 或 `stdio-installed` 时直接绑定。调用工具时只暴露尚未绑定的字段。若全部绑定，Agent 只需调用无参数工具，执行器会拒绝覆盖值。用 Python 调用时，把 `f"query={user_text}"` 作为单个进程参数传给运行器。输入仍受该包的类型和长度约束。

支持 Agent Skills 的客户端也可以接收离线导出的目录。导出产物包含 `SKILL.md`、薄脚本和原始包文件，执行时固定同一摘要。输出目录使用包 ID 对应的 Skill 名称，导出会创建缺失的父目录。

```sh
python -X utf8 prepared/prepare.py export-skill prepared/recipes/library-lookup-1.0.0.json --sha256 PACKAGE_SHA256 --output library-lookup
```

有本机 MCP 绑定时，可用 `export-skill --bindings` 直接检查各工具的实时契约并导出，适合把网站的包安装到 Agent 项目。下例使用已配置的 Time MCP 绑定和下载页摘要，输出到 OpenCode 的项目 Skill 目录。运行时由操作者提供本机绑定文件的路径。 [公开目录](https://mocon.cc/prepared/#datefmt-utc-shanghai-1.0.0)

```sh
python -X utf8 prepare.py export-skill datefmt-utc-shanghai-1.0.0.json --bindings time-bindings.json --sha256 PACKAGE_SHA256 --output .opencode/skills/datefmt-utc-shanghai
```

离线导出可以保留 `--portable --contract`，使用制作阶段保存的契约。使用 `--bindings` 的导出会在任何一项契约有差异时停止。产物中的包原文和摘要与网站版本一致。本机绑定和运行凭据继续由使用端保管。

### 生成 MCP 客户端配置

已有客户端配置时，可以从官网下载流程包和制作脚本，用 `bind` 生成该版本专用的绑定，再直接运行或导出给目标 Agent。`--server` 选择本机的服务名。工具按照完整契约摘要匹配，输出中的 `matches` 记录包内能力与本机工具的对应关系。多个服务都匹配同一能力时，命令会列出候选，操作者可缩小服务范围。

```sh
python -X utf8 prepare.py bind dotnet-tokyo-time-report-1.0.0.json --sha256 PACKAGE_SHA256 --client-config opencode.json --server time --output tokyo-bindings.json
python -X utf8 run.py run dotnet-tokyo-time-report-1.0.0.json --sha256 PACKAGE_SHA256 --bindings tokyo-bindings.json --command "把今日 UTC 23:55 换成东京时间并显示东京现在的时间"
```

也可用 `--inventory inventory` 从 `scan --client-config` 生成的目录离线绑定。实际调用时，执行器仍会查询实时契约并核验摘要。`bind` 适用于独立执行的只读 MCP 包。包内多个能力共用同一契约时，应明确绑定各自的服务，例如两个使用同一工具定义的工作区。写入包继续用显式授权的绑定。

东京时间包通过 Pi 的 Time MCP 配置匹配了换算和当前时间两个工具，在线发现和离线清单生成的绑定一致。OpenCode 搭配 Qwen3.5-2B 调用同一包，只提交 `time` 字段，一次工具调用返回了两项时间。Microsoft Learn 包也用 OpenCode 扫描目录离线生成绑定，随后直连检索成功。 [东京时间包](https://mocon.cc/prepared/#dotnet-tokyo-time-report-1.0.0) · [Microsoft Learn 包](https://mocon.cc/prepared/#microsoft-learn-search-1.0.0)

`mcp-config` 生成一份包含绝对路径和包摘要的客户端配置。对带 `--bindings` 的独立运行包，生成前会核对本机工具契约。使用下面的命令后，将输出的 `mcp` 项合并到项目的 `opencode.json`，再用 `opencode mcp list` 检查连接。只读包直接向模型公开声明的输入字段。

```sh
python -X utf8 prepare.py mcp-config datefmt-utc-shanghai-1.0.0.json --bindings time-bindings.json --sha256 PACKAGE_SHA256 --format opencode
```

默认格式使用通用的 `mcpServers`。省略 `--bindings` 时，生成的服务器连接本机 Mocon，运行前需安装相同摘要的包并提供 `MOCON_EDGE_TOKEN`。写入包需要用 `--command` 固定本次目标，生成的服务器仅接受无参数调用。配置引用本机文件路径，绑定内容和凭据由执行端保管。

Codex 可以从现有配置生成绑定，再用 `--format codex` 输出 TOML。将输出的表合并到 Codex 的 `config.toml`，用 `codex mcp list` 检查配置。TOML 导入需要 Python 3.11 或更新版本。支持本地 stdio、带环境变量 Bearer 的 Streamable HTTP 和 `enabled_tools`、`disabled_tools` 过滤。需 OAuth、额外授权策略或远程执行环境的服务可用 `tools/list` 快照离线准备。本机执行时仍需配置等效权限的绑定。 [Codex MCP 配置](https://developers.openai.com/codex/mcp/)

```sh
python -X utf8 prepare.py bind datefmt-utc-shanghai-1.0.0.json --sha256 PACKAGE_SHA256 --client-config path/to/config.toml --server time --output time-bindings.json
python -X utf8 prepare.py mcp-config datefmt-utc-shanghai-1.0.0.json --bindings time-bindings.json --sha256 PACKAGE_SHA256 --format codex
```

实测从 Codex CLI 生成的 Time MCP 配置读取三项工具契约。实时发现和离线清单为同一份时区包生成了逐字节一致的绑定。Codex app-server 用导出的 TOML 加载该包，两次只传 `time`，均返回预期时间戳，记录到的模型请求为 0。

已有扫描目录时，可用 `mcp-config --inventory` 离线生成本机安装目录。输出包含固定摘要的 `package.json`、薄运行器、所需工具的绑定，以及所选客户端的配置。OpenAPI 扫描生成的 HTTP 适配器配置也会一起复制。普通 MCP 绑定沿用本机的服务程序和权限。

```sh
python -X utf8 prepare.py mcp-config datefmt-utc-shanghai-1.0.0.json --sha256 PACKAGE_SHA256 --inventory inventory --output prepared-time --format codex
```

把输出的 `config.toml` 合并到 Codex 配置，再使用该安装目录。`--format opencode` 输出 `opencode.json`，默认格式输出 `mcp.json`。Codex 和 OpenCode 的配置会引用绑定所需的环境变量名称，凭据值由启动环境提供。安装使用已保存的契约，执行时再查询实时工具定义并核验摘要。

用同一个已扫描的 Time MCP 清单，各测五次安装。先离线 `bind` 再实时生成配置的 P50 是 2.16 秒，离线生成完整安装目录的 P50 是 0.31 秒。安装目录已在 Codex 和 OpenCode 中加载，Codex 两次只传 `time` 的实跑记录到 0 次模型请求。

要让一个 Agent 调用多个预制包，可在上述命令中重复添加 `--also PACKAGE SHA256 INVENTORY`。同一目录包含一个运行器、一份固定摘要的清单和一个 MCP 配置。每个包使用自己的扫描目录和绑定，Agent 看到各自的业务参数。组合安装接受 2–32 个不同名称的只读包。

```sh
python -X utf8 prepare.py mcp-config datefmt-utc-shanghai-1.0.0.json --sha256 TIME_SHA256 --inventory time-inventory --also github-repository-overview-1.0.0.json GITHUB_SHA256 github-inventory --output prepared-tools --format codex
```

启动时会核对清单和各包的摘要。调用时只连接该包需要的能力，并校验它们的实时契约。某个外部工具发生契约变化时，其他包依然可以调用。

在 Codex 中用一个 MCP 服务加载 ClawHub 时区包和 OpenClaw 天气包，分别只提交 `time` 和 `location`。两次实际调用均成功，模型请求数为 0。独立的回归用两个 OpenAPI 扫描目录验证了组合安装和契约变化后的分别执行。

用 OpenCode 1.19.6 和 Qwen3.5-2B 联测东京包时，模型一次传入 `{"time":"23:55"}`，预制工具返回次日 08:55 和东京当前时间。在一轮测试中，模型复述时额外给出一个错误时间。自动化可以用 `opencode run --format json` 读取成功的 `tool_use` 事件，在 `part.state.output` 取原始结果。需要直接消费结果时，也可以调用本机运行器。

### 从目录直接安装到 Agent

`catalog-install` 把下载、核验和 MCP 安装合到一条命令。已有 MCP 客户端配置时，每个 `--release` 填包 ID、版本和发布摘要。用 `--client-config` 指定可信的本机配置文件，并重复用 `--server` 指定服务名。安装器核验全部流程包后，为这批包统一扫描这些服务一次，再写出一个 MCP 入口。每个能力需要唯一匹配的契约，实际调用时再核验实时契约。

```sh
python -X utf8 prepare.py catalog-install --release datefmt-utc-shanghai 1.0.0 TIME_SHA256 --release huggingface-model-info 1.0.0 HF_SHA256 --client-config config.toml --server time --server hf --output prepared-tools --format codex
```

已有扫描目录时，把各自的目录作为每个 `--release` 的第四项。

```sh
python -X utf8 prepare.py catalog-install --release datefmt-utc-shanghai 1.0.0 TIME_SHA256 time-inventory --release openclaw-current-weather 1.0.0 WEATHER_SHA256 weather-inventory --output prepared-tools --format codex
```

在官网勾选只读 MCP 包，选已有 Agent 配置或本机扫描目录，再选择配置格式和终端，即可复制安装命令。选择同一个包的另一版本会替换旧版本，保留已填的路径。 [官方预制流程目录](https://mocon.cc/prepared/)

命令默认读取 Mocon 官网。`--catalog` 可指向自托管目录或本地目录，`--catalog-sha256` 可以额外固定索引文件。把生成的配置合并进客户端即可启用所选包。

### 接入 Pi 的 MCP 工具

在目录页选择 Pi，或给 `catalog-install` 和 `mcp-config` 加 `--format pi`，会生成 `mcp.json`。这份配置以 `direct` 公开选中的预制工具，凭据沿用本机环境变量。可将生成的条目放进 Pi 的配置文件，也可以用 `pi --agent-dir prepared-tools mcp list` 检查独立安装目录。

Pi 可加载同一份预制包。以下命令在已配置 Time MCP 的项目目录执行，使用下载页提供的摘要。项目级 MCP 配置需要在 Pi 中信任该项目。 `--typed-inputs` 只让模型给时区包填写 `time`。 [Pi 的 MCP 配置](https://pi.dev/docs/latest/mcp/) · [公开目录](https://mocon.cc/prepared/)

```sh
pi mcp add --local prepared-tokyo --exposure direct -- python -X utf8 mocon-prepared.py stdio dotnet-tokyo-time-report-1.0.0.json --bindings time-bindings.json --sha256 PACKAGE_SHA256 --typed-inputs
pi mcp list
```

Pi 1.8.0 搭配本机 Qwen3.5-2B 复跑了 ClawHub 和 GitHub Awesome Copilot 转换包。两个请求都一次选中对应工具，调用时分别用了 547 和 551 token。加上整理最终答复的一轮，输入输出合计分别为 1180 和 1249 token，其中包含用于复用上下文的缓存输入。UTC 23:55 对应次日上海 07:55、东京 08:55，东京当前时间也与工具返回一致。

用 `catalog-install --format pi` 从同一个自托管目录安装这两个包，Pi 直接发现了同一 MCP 服务里的两项工具。Qwen3.5-4B Q4 各调用一次，只填写 `time`。UTC 23:55 换算为次日上海 07:55，UTC 03:15 换算为东京 12:15，并返回东京当前时间。首轮分别用了 546 和 552 token，含最终答复在内分别为 1,175 和 1,238 token。

显式调用 `run` 或 `run-installed` 的已覆盖请求无需模型编排。MCP 或 Agent Skill 接入时，外部 Agent 可能仍为选择工具、提取输入或整理结果调用模型。衡量跨 Agent 节省时要把这些调用计入。扩展外部工具时，应在执行设备上配置并验证能力绑定，让同一份包可复用且不携带执行凭据。

## 直接连接外部 MCP 工具

下载运行脚本、时区包和 Time 绑定模板。模板中每项的 `program` 都指向已安装 `mcp-server-time` 的 Python 解释器绝对路径，例如 Windows 的 `C:/env/Scripts/python.exe` 或 macOS 和 Linux 上虚拟环境里的 `bin/python`。模板另存为 `time-bindings.json`，运行时使用目录提供的包摘要。 [公开目录](https://mocon.cc/prepared/)

```sh
python -X utf8 mocon-prepared.py run utc-to-shanghai-1.1.0.json --bindings time-bindings.json --sha256 PACKAGE_SHA256 --command "把 UTC 23:55 换成上海时间"
python -X utf8 mocon-prepared.py stdio utc-to-shanghai-1.1.0.json --bindings time-bindings.json --sha256 PACKAGE_SHA256
```

直连模式用 Python 标准库连接 stdio 或 Streamable HTTP 工具，运行前检查所有声明工具的契约与绑定授权。程序、参数或服务 URL 和允许使用的环境变量名由用户保存在本机 JSON 中，流程包按能力 ID 引用这些绑定。stdio 进程默认从绑定文件所在目录启动，`cwd` 可指定工作目录。下载后可直接运行，具体 MCP 工具按自身能力访问数据。

制作阶段可用 `contract` 导出与当前工具一致的契约，再交给 `brief`、`review` 或 `export-skill`。以下重定向使用 POSIX shell。给导出命令加 `--portable` 会生成走直连路径的 Agent Skill。

```sh
python -X utf8 mocon-prepared.py contract mcp.time.convert --bindings time-bindings.json > contract.json
python -X utf8 prepare.py brief --task "将给定 UTC 时间换算为上海时间" --contract contract.json
python -X utf8 prepare.py export-skill utc-to-shanghai-1.1.0.json --portable --contract contract.json --sha256 PACKAGE_SHA256 --output utc-to-shanghai
```

官方 Time MCP 的独立结果与隔离 Python 下的下载脚本、导出 MCP、导出 Skill 一致。无 Mocon 的本机冷启动 CLI 复测中，观测到的单次耗时为 1.65–5.07 秒，包含启动 Python 和 Time MCP 的时间。切换服务器默认时区会改变契约并拒绝旧包。

OpenAI Agents SDK 搭配本机 Qwen3.5-2B 也通过直连模式执行了两条命令，每条仅在 Agent 侧发起一次推理，共 395 token，输出与工具直连结果一致。

已上线从 ClawHub `datefmt-lite` 1.0.0 导入的时区换算子流程。首次生成的候选未通过包字段校验。明确字段后，本机 Qwen3.6-35B-A3B 用 3191 token、83.7 秒生成了通过检查的候选，并报告了原 Skill 其余未覆盖的功能。用原 Skill 的 GNU `date` 方法计算今日 UTC → 上海的预期时间戳，03:15 和跨日的 23:55 均与候选包回放及直连执行一致。发布版使用单独的句式 `把今日 UTC 23:55 格式化为上海时间戳`。 [原始 Skill](https://clawhub.ai/terrycarter1985/skills/datefmt-lite) · [预制包](../prepared/recipes/datefmt-utc-shanghai-1.0.0.json)

```sh
python -X utf8 examples/prepared-external-mcp/check.py --portable-only --runner site-dist/prepared/mocon-prepared.py
```

### Microsoft Learn 远端搜索

以下流程调用微软的公开 MCP。下载包、运行器和绑定模板，将模板保存为 `learn-bindings.json`，使用官网提供的包摘要。工具接收查询词，返回包含标题、链接和摘录的结果数组。 [公开目录](https://mocon.cc/prepared/#microsoft-learn-search-1.0.0) · [Microsoft Learn MCP](https://learn.microsoft.com/en-us/training/support/mcp)

```sh
python -X utf8 mocon-prepared.py run microsoft-learn-search-1.0.0.json --bindings learn-bindings.json --sha256 PACKAGE_SHA256 --command "在 Microsoft Learn 搜索「WPF Dispatcher InvokeAsync UI thread」"
python -X utf8 prepare.py mcp-config microsoft-learn-search-1.0.0.json --bindings learn-bindings.json --sha256 PACKAGE_SHA256
python -X utf8 examples/prepared-learn/check.py
```

HTTP 绑定填写 `url`、`tool` 和 `read_only: true`。有授权要求的服务可在本机绑定里填写 `bearer_token_env` 的变量名，运行器读取该变量并向绑定目标发送 Bearer 凭据。Microsoft Learn 示例使用公开访问。查询词会发送到绑定的远端服务。生成的 MCP 客户端配置只引用绑定文件，认证由本机执行器处理。

本机联测覆盖 JSON 与 SSE、协商版本与会话清理、缺失及错误凭据、重定向、响应上限和契约变化。Microsoft Learn 的两条独立记录通过回放，同一份包也在 Mocon Edge 和薄运行器上直连实跑。Edge 记录到 0 次模型请求。契约摘要固定调用定义，服务端检索结果可随每次查询更新。

Python `stdio` 和 `stdio-bundle` 执行只读 HTTP 流程时，可以复用上游服务签发的 MCP 会话。各包各自维护会话，每次调用都重新读取并核验 `tools/list`。发现契约时收到会话过期，安装后的运行器会重建会话再检查一次。工具调用时收到过期则返回错误，下次调用再重建。

### Git MCP 的纯文本结果

`git_status` 通过 `TextContent` 返回工作区状态。流程包保留 Git MCP 的整段原文，两个独立回放分别覆盖干净的工作区和含中文未跟踪文件的工作区。官网下载的薄运行器通过 CLI 和 MCP stdio 验证。相同包在本机编译的 Mocon Edge 中通过句式和参数两种入口，模型请求为零。安装 Git 和 `mcp-server-git==2026.12.5` 后，在只读绑定中设置 Python 路径和 `--repository` 的授权仓库路径。 [公开目录](https://mocon.cc/prepared/#mcp-git-working-tree-status-1.0.0) · [回放](../prepared/replays/mcp-git-working-tree-status-1.0.0.json)

### 从 Hugging Face MCP 发布一个 Skill 子流程

从官方 MCP 抓取的 `hf-cli` ZIP 包含摘要固定的 `SKILL.md`。预制包覆盖 `hf models info MODEL_ID` 的单个公开模型查询，运行时固定请求 `repo_type: model` 和 `operations: ["overview"]`，通过 `hub_repo_details` 返回原样 Markdown。缓存管理、上传和 Jobs 调度等留在原 Skill。 [原 Skill 文档](https://huggingface.co/docs/hub/agents-cli) · [流程包](https://mocon.cc/prepared/#huggingface-model-info-1.0.0)

独立回放由原工具录制，覆盖 Apache-2.0 的 Qwen 公共模型和需接受访问条款的 Gemma 模型元数据。首次候选输出截断，第二次缺少响应模式和契约摘要。第三次候选用 Qwen3.5-9B Q4 生成，使用 12,236 token，通过两条回放，离线重导出得到相同的包摘要。 [原工具契约](../examples/prepared-huggingface/contract.json) · [回放](../prepared/replays/huggingface-model-info-1.0.0.json)

用两个仓库各测标准句式、改述和带旧仓库历史的改述。对比直调原工具与预制包的 `model` 字段，每条最多两轮，拿到正确的仓库标题和许可证即通过。耗时包含 MCP 请求与实时契约校验，统计包含失败的任务。

| 模型 | 直调 → 仅填 `model` | 平均 token | P50 耗时 |
| --- | --- | --- | --- |
| Qwen3.5-0.8B Q4 | 6/6 → 6/6，平均 1 → 1 轮 | 892 → 390 | 1.05 → 2.23 秒 |
| Qwen3.5-2B Q4 | 5/6 → 6/6，平均 2 → 1 轮 | 1889 → 390 | 2.29 → 2.38 秒 |

两个模型填整句 `command` 均为 0/6。相同包在 Mocon Edge 上以对应句式执行，两条均成功，模型请求为 0。OpenAI Agents SDK 搭配 Qwen3.5-2B 使用 `model` 字段复跑两条请求，均一次完成，分别使用 379 和 367 token。

使用同一发布包和 Hugging Face MCP，将旧版与会话复用版 `stdio` 交替调用。首条预热后两组各测 10 次，两组都返回正确的仓库标题和许可证。工具执行阶段 P50 由 1.828 秒降到 0.743 秒，减少约 59%。测量包含实时契约核验和远程工具请求。

### 复用 Gradio 文档搜索

从批量抓取的 `huggingface-gradio` Skill 衍生了文档搜索包。它只公开一个 `query` 字段，也可用 `查 Gradio 文档「Slider minimum maximum step」` 直接运行。核对公开实现后，在本机将 `docs_mcp_search_gradio_docs` 声明为只读，并固定真实工具契约。 [工具实现](https://huggingface.co/spaces/gradio/docs-mcp/blob/886f7fe12de524233eec1165bce913e656fab06e/app.py) · [预制包](https://mocon.cc/prepared/#gradio-docs-search-1.0.0) · [固定契约](../examples/prepared-gradio/contract.json)

Qwen3.5-9B 读取原 Skill 后生成候选。明确句式、步骤和文本返回形状后，候选通过 1 条开发回放和 2 条独立验收，覆盖无结果、Slider 和 Audio 文档查询。文档搜索可能返回超过运行器大小上限的内容，实测图片组件查询触发了该错误。

通过带 Bearer 认证的 HTTPS 测试网关，用 Qwen3.5-4B Q4 重新制作该包。早期候选用了 3,244 token，调用回放通过，但描述误用了格式示例里的资料库检索。用清单字段固定标题和描述后，候选在一次请求中用 3,250 token 生成，通过 1 条开发回放和 2 条本机独立验收，包摘要与发布版一致。网关只收到制作材料，独立验收样本由本机读取。

### 从公开 HTTP 接口制作流程包

对于使用普通 JSON 接口的 Skill，可用 `run.py http-get-mcp` 把固定的 GET 请求暴露为只读 MCP 工具，再沿用契约扫描、候选制作和独立回放。主机由本机配置指定。输入只可填充独立路径段或查询参数值，执行器负责编码、限制响应大小及拒绝重定向。工具以 `data` 字段返回 JSON。改动 URL 或输入定义会改变工具契约摘要。

OpenClaw Weather Skill 的「查询当前天气」流程采用原说明中的 wttr.in `format=j2` 接口。下载包、`run.py`、两份模板，保存为 `weather-http.json` 和 `weather-bindings.json`，在绑定里填写本机 Python 的绝对路径。运行时地点发送给 wttr.in，结果同时包含请求地点和服务返回的观测区域。 [预制包与配置](https://mocon.cc/prepared/#openclaw-current-weather-1.0.0) · [原始 Weather Skill](https://github.com/openclaw/openclaw/blob/27248d724ca28dde4cb47ee427f2d82a72331489/skills/weather/SKILL.md)

```sh
python -X utf8 run.py run openclaw-current-weather-1.0.0.json --bindings weather-bindings.json --sha256 PACKAGE_SHA256 --command "查询「London」当前天气"
python -X utf8 run.py stdio openclaw-current-weather-1.0.0.json --bindings weather-bindings.json --sha256 PACKAGE_SHA256 --typed-inputs
```

London 和 New York 两条请求的结果与直接访问原始 API 一致，均通过独立回放和单句执行。同一包也通过了 Mocon Edge 的单句和 MCP 两种调用，记录到的模型请求为 0。录制数据可以离线验收和生成目录，查询当前天气时调用线上接口。

### 从 OpenAPI 离线导入工具

有 OpenAPI 3.0 或 3.1 JSON 描述时，可以在 `scan` 中指定要导入的 `operationId` 和本机信任的 API 基础地址。导入支持公开、无请求体且返回 JSON 的 GET 操作，映射必填的标量路径和查询参数，可选参数使用服务默认值。可解析的顶层响应字段会放入制作材料，供准备模型绑定结果。导入过程只读本地文件。

```sh
python -X utf8 prepare.py scan --openapi api.github.com.json --base-url https://api.github.com --namespace github --operation repos/get --operation repos/get-all-topics --output github-inventory
python -X utf8 prepare.py batch github-inventory/jobs.json --output github-briefs
```

扫描目录包含 `http-get.json`、`bindings.json`、`contracts/` 和 `jobs.json`。制作候选后，可用同一目录里的绑定录制独立样本。公开示例把 GitHub 的 `repos/get` 编成一句话查询，保留仓库地址、默认分支、可见性和许可证信息。 [GitHub 官方 OpenAPI 快照](https://github.com/github/rest-api-description/blob/b92256ce46b5b43d8b43e016c9a8158167a23b0a/descriptions/api.github.com/api.github.com.json) · [预制包及绑定](https://mocon.cc/prepared/#github-repository-overview-1.0.0)

`openclaw/openclaw` 和 `octocat/Hello-World` 的仓库元数据通过了原接口对照，覆盖许可证对象和空值。执行实时查询受 GitHub 的匿名 API 配额约束，录制样本及官方响应示例可用于离线回放。 [GitHub REST API 速率限制](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api)

## 将本地命令行工具用作能力

PDF 示例采用 Anthropic PDF Skill 的 Poppler 文本提取方法，并把 `pdftotext -layout` 和 `pdfinfo` 编入同一个流程。Qwen3.6-35B-A3B 在准备阶段使用 4416 token，生成的包通过两条独立回放。范围为有文本层的 PDF 正文和元数据。 [PDF Skill](https://github.com/anthropics/skills/blob/c82f95bc9d46711013adb11f692bcd915f559ce0/skills/pdf/SKILL.md) · [预制包](../prepared/recipes/pdf-text-and-info-1.0.0.json)

从目录下载包、运行器和两份 PDF 配置模板并放在同一目录。将模板分别另存为 `pdf-cli.json` 和 `pdf-bindings.json`。在前者填写两个 Poppler 程序的绝对路径和 PDF 根目录，在后者填写 Python 解释器的绝对路径。运行时用目录提供的摘要替换 `PACKAGE_SHA256`。 [公开目录](https://mocon.cc/prepared/)

```sh
python -X utf8 mocon-prepared.py run pdf-text-and-info-1.0.0.json --bindings pdf-bindings.json --sha256 PACKAGE_SHA256 --command "提取 PDF「报告.pdf」的正文和信息"
python -X utf8 mocon-prepared.py stdio pdf-text-and-info-1.0.0.json --bindings pdf-bindings.json --sha256 PACKAGE_SHA256 --typed-inputs
python -X utf8 examples/prepared-pdf/check.py --poppler PATH_TO_POPPLER_BIN
```

运行器的 `cli-mcp` 将本机配置中的程序和固定参数暴露为只读 MCP 工具。每项可接受一个根目录内的相对文件路径，每个命令的输出上限为 32 KiB。修改命令参数会改变工具契约，已固定旧契约的包拒绝执行。程序文件及配置由执行端维护。测试覆盖单页文件、嵌套中文和空格路径、路径越界及固定参数变更。

同一个包也通过 Mocon Edge 原生执行验证，10 次结果均与直接运行 Poppler 一致，监测到的模型请求为 0。外部 Agent 可用同一条命令通过 `stdio` 模式调用该包。使用 `--typed-inputs` 时，Agent 只填写 `file`，执行器负责两次 Poppler 调用。

用 Qwen3.5 0.8B 和 2B 的 Q4 模型测试两份 PDF，每份使用一条标准句式和两条改述。对照组开放两个原始 MCP 工具，允许同一轮调用两项，最多尝试三轮。以两项结果都与 Poppler 原始输出一致为成功；耗时从首轮模型请求量到取得结果。

| 模型 | 直调两个工具 → 预制包只填 `file` | 平均 token | P50 耗时 |
| --- | --- | --- | --- |
| Qwen3.5-0.8B | 6/6 → 6/6，平均 2 → 1 轮 | 1419 → 382 | 4.93 → 1.88 秒 |
| Qwen3.5-2B | 6/6 → 6/6，平均 2 → 1 轮 | 1498 → 382 | 10.30 → 3.37 秒 |

早期对照里，要求 Agent 填写整句 `command` 时，0.8B 为 0/6，2B 为 2/6。2B 成功的两次都来自标准句式。这组数据覆盖本机的两个合成 PDF。

用同一组 6 条请求、限每条一次推理，比较 Agent 自填 `file` 和由宿主绑定所选文件后调用零参数工具。Qwen3.5-0.8B 和 2B 两种方式均为 6/6，平均 token 都从 374 降到 329。宿主直接读取所选文件的路径。评测核对工具名、实际参数和两项 Poppler 结果，未将工具结果交回模型整理。

## 绑定外部 MCP 工具

先在本机 Mocon 安装 MCP 工作流，按其配置选定要复用的工具。以下是官方 Time MCP 的示例工作流。将 Python 路径换成安装了 [示例依赖](../examples/prepared-external-mcp/requirements.txt) 的解释器绝对路径。

```toml
version = 1
title = "Time MCP"
description = "按 IANA 时区换算时间"
instructions = "用 convert_time 换算时间。"

[mcp_server]
tools = ["convert_time"]

[mcp_server.stdio]
program = 'C:/env/Scripts/python.exe'
args = ["-m", "mcp_server_time", "--local-timezone", "UTC"]
```

如果工作流目录名为 `prepared-time`，在同一个 Mocon 数据目录创建 `prepared-mcp.toml`。能力 ID 是包引用的稳定名称。工作流名、实际工具名、认证和可执行程序都由执行设备配置。

```toml
version = 1

[bindings."mcp.time.convert"]
workflow = "prepared-time"
tool = "convert_time"
read_only = true
```

管理员用 `GET /v1/prepared/mcp/mcp.time.convert/contract` 取得工具描述及 `schema_sha256`。该连接只发现所选工具，关闭宿主回调能力。将响应保存为 `contract.json`，在准备、审查和导出时用 `--contract contract.json`，同时可用 `--tools` 传入独立客户端记录的源 `tools/list` 快照。候选中对应步骤填入能力 ID 和摘要。原生执行器会在第一次调用前核对本机绑定和实时契约，继续使用该会话执行。预制包不会启动自己声明的程序，外部工具的实际程序和权限仍由管理员选择并信任。

含外部能力的包可通过 `run-installed` 或 `stdio-installed` 执行。格式 1 接收具名对象参数，校验工具声明的必填项和已知字段，字段内部的约束由原工具按其固定契约执行。外部工具目前需返回结构化对象或可解析成 JSON 的文本。配对设备可使用内置只读能力。Edge 的外部 MCP 执行由管理员入口提供。 [Edge 接口](edge-api.md#预制流程)

### 本机幂等写入

目录包使用官方 Filesystem MCP 2.4.1 的 `create_directory`。它在被允许的工作区内创建缺失的目录和父目录。下载包、运行脚本与绑定模板，安装 Node.js 24+ 和对应版本的 Filesystem MCP。模板另存为 `filesystem-bindings.json`，设置 Node.js、服务入口脚本和可写工作区的绝对路径。 [公开目录](https://mocon.cc/prepared/#ensure-directory-1.0.0) · [官方工具](https://www.npmjs.com/package/@modelcontextprotocol/server-filesystem/v/2.4.1)

```sh
python -X utf8 mocon-prepared.py run ensure-directory-1.0.0.json --bindings filesystem-bindings.json --sha256 PACKAGE_SHA256 --command "确保目录「C:/projects/workspace/示例项目/资料」存在"
python -X utf8 mocon-prepared.py stdio ensure-directory-1.0.0.json --bindings filesystem-bindings.json --sha256 PACKAGE_SHA256 --command "确保目录「C:/projects/workspace/示例项目/资料」存在"
python -X utf8 examples/prepared-filesystem/check.py --work NEW_TEST_DIRECTORY --node PATH_TO_NODE --server PATH_TO_FILESYSTEM_MCP_INDEX_JS
```

包用 `write_step` 标记最后一次独立 MCP 调用。该步骤的本机绑定须使用 `allow_idempotent_write = true`（JSON 对应布尔字段），原工具契约须明确声明幂等、非破坏性、本地写入。只读步骤仍绑定 `read_only = true`。执行器先检查所有步骤的契约与授权。实际访问范围由本机服务器配置；Filesystem 示例用允许目录和 `--confine-roots` 固定该范围。

通过 `stdio` 或 `stdio-installed` 接入写入包时，由宿主在启动进程时用 `--input` 固定所有已确认的值，也可用 `--command` 传入已经确认的命令。Agent 看到的是无参数工具，只能触发这次指定的写入。联测中，2B 模型曾把路径里的空格改成目录分隔符；固定输入后，模型发来的路径字段会被执行器拒绝。

要通过 Mocon Edge 执行这份包，可将同一条 Node.js 命令配置在本机插件的 `[mcp_server.stdio]`，工具列表只选 `create_directory`。在 `prepared-mcp.toml` 为 `mcp.filesystem.mkdir` 配置该插件和工具，并使用 `allow_idempotent_write = true`。用管理员凭据安装该包，再调用 `run-installed`。

独立联测用官方 MCP SDK 直接调用 Time MCP 获得参考结果，再对比同一个工具经预制包原生调用和 MCP stdio 导出后的结果。它也核对错误的契约摘要是否在调用前被拒绝。以下在装有示例依赖的测试环境中运行。 `--transcript` 用来留存实际工具目录、契约和回放材料。用 `--candidate candidate.json` 可联测同 ID 和版本的模型候选包。

```sh
python -X utf8 examples/prepared-external-mcp/check.py target/debug/mocon.exe --transcript target/time-mcp-check
```

本地目录包含 [UTC 转上海时间](../prepared/recipes/utc-to-shanghai-1.0.0.json)。该包固定取当天 UTC 的输入时间，并把调用结果原样返回。实测对比了 03:15 → 11:15 和 23:55 → 次日 07:55，也验证了服务器默认时区变更后原安装包返回 `409`。三条执行路径均未请求模型。 [固定契约](../examples/prepared-external-mcp/contract.json) · [独立直连记录](../prepared/replays/utc-to-shanghai-1.0.0.json)

OpenAI Agents SDK 搭配本机 Qwen3.5-2B Q4_K_M 复跑了两条中文请求。直接调用官方 Time MCP 时，模型选择时区工具并填写时间和两个时区。使用预制包时，模型只填时间，两条结果均一致。每条均调用模型一次。输入 token 从 858 降至 321，输出 token 从 58 降至 32，总量减少 61.5%。在已连接 MCP 会话内，原工具两次请求用时 2.39–2.64 秒，预制工具用时 2.69–2.72 秒。原工具和预制工具的描述及可选工具数量不同，数字反映这两种接法在该样例上的实际用量。

加入 `1.1.0` 一句话版本后的同机复测中，两条请求在三种接法下均完成，外部 Agent 每条仍调用模型一次。原始 Time MCP、预制 `1.0.0` 和预制 `1.1.0` 分别消耗 916、353 和 395 token。`1.1.0` 相对原工具减少 56.9%，输入字符串需要完整表达句式，较 `1.0.0` 多用 42 token。三个版本的两次端到端耗时分别为 2.47–6.45、2.84–4.00 和 3.08–4.39 秒，本轮复测先调用原始工具并允许推理端复用前缀缓存。

```sh
python -m pip install openai-agents==0.26.2
python -X utf8 examples/prepared-external-mcp/check.py target/debug/mocon.exe --agent-model prepared-sentence-2b --agent-port 18248
```
