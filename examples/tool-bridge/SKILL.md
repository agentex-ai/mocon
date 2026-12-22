---
name: tool-bridge
description: 为已有工具或 MCP 调用准备一句话命令，把原生参数转成可调用的命令，并在运行时把命令还原为原生参数。
---

# 工具桥接

先查看目标工具的参数定义和已知正确的调用。为这项能力准备一个 TOML 配置，沿用 [搜索配置](search.toml) 的形状。指定目标能力 ID、入口工具名、命令示例、必填字段和可用值。把每个需从命令提取的字段写成 `{字段名}`，用有辨识度的字面短语分隔。固定值写入 `fixed`。同义命令可增加模板，枚举同义词可写入 `fields.<字段>.aliases`。转换器支持文本、整数和布尔值，以及配置中声明的范围和枚举。

用正确的参数和命令双向核对。缺项、歧义或越界时，说明缺少的条件或给出格式示例；工具返回的校验错误沿用原有处理方式。

```powershell
python -X utf8 scripts/tool_bridge.py search.toml --translate '搜索验收期限，最多5条'
python -X utf8 scripts/tool_bridge.py search.toml --format args.json
```

第一条命令返回 `{"locale":"zh-CN","query":"验收期限","limit":5}`。将同一个 JSON 对象保存到 `args.json` 后，第二条命令恢复成一句话。如果某个模板不能完整表达参数，格式化会失败；调整模板后再用留出请求核对。

示例也能从 MCP 接收宿主提供的命令。将 Python 解释器的绝对路径写入 `[mcp_server.stdio].program`，将 `["-X", "utf8", "scripts/tool_bridge.py", "search.toml", "--stdio"]` 写入 `args`，在 `mcp_server.tools` 列出 `search_by_command`。配置中的 `target` 须绑定 Mocon 已授权的宿主能力。给外部 Agent 发布时，使用预制包的具名输入。让宿主透传原文或绑定已知值。 [预制包接口](../../docs/prepared-workflows.md#包契约与外部-agent) · [MCP 宿主能力授权](../../docs/plugin-spec.md#宿主能力授权)

配置文件变更会改变桥接工具公开的规则版本。发布新规则前，用已知正确的调用验证往返转换，并对缺失字段、歧义和越界命令回放。使用新增的已核验示例准备候选模板，再用留出样本判断该模板能覆盖哪些表述。

使用已构建的 Mocon 运行 [回环检查](scripts/check_bridge.py)，传入 Mocon 可执行文件路径。检查使用临时配置、模拟模型和本机 MCP 服务。
