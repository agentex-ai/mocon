## Prepared operations

Use the matching MCP tool with the values from the user's request.

- `dotnet_utc_local` — 把今天的 UTC 时刻换算到指定 IANA 时区，返回带 UTC 偏移的本地 ISO 时间。
- `dotnet_local_clock` — 查询指定 IANA 时区此刻的本地 ISO 时间及 UTC 偏移。

The operator can register these tools from the Skill ZIP or directory with `prepare.py catalog-install --skill`.
The shared runner is `mocon-prepared/run.py`. Its `run` command accepts the package path and SHA-256 from `mocon-prepared/index.json`, the operator's `--bindings` file and named inputs.
