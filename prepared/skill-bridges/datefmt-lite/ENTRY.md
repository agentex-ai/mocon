## Prepared operations

Use the matching MCP tool with the values from the user's request.

- `datefmt_iso_check` — 把有明确偏移的 ISO 8601 时间戳转成 Unix 秒，再换回可核对的 UTC 时间。
- `datefmt_add_days` — 从 YYYY-MM-DD 开始向后或向前移动天数，向前用负数，返回新日期。

The operator can register these tools from this Skill directory with `prepare.py catalog-install --skill`.
The shared runner is `mocon-prepared/run.py`. Its `run` command accepts the package path and SHA-256 from `mocon-prepared/index.json`, the operator's `--bindings` file and named inputs.

The recipes use the local GNU coreutils `date`. Copy `mocon-prepared/date-mcp.example.json`, fill the Python, extracted Skill and GNU date paths, and use that file with `catalog-install --skill` and `--server date`.
