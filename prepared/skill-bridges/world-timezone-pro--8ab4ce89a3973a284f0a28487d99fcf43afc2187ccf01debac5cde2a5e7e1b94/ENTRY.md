## Prepared operations

Use the matching MCP tool with the values from the user's request.

- `convert_todays_time` — Convert a time on today's date in the source zone to another IANA time zone. Returns dated source and target times.
- `local_time_now` — Read the current local date and time with its UTC offset for a named IANA time zone.

The operator can register these tools from the Skill ZIP or directory with `prepare.py catalog-install --skill`.
The shared runner is `mocon-prepared/run.py`. Its `run` command accepts the package path and SHA-256 from `mocon-prepared/index.json`, the operator's `--bindings` file and named inputs.
