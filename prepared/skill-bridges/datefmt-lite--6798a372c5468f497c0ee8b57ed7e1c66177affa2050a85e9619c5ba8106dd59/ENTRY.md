## Run the user's request

日期和时间换算、时区、日期加减与星期核对。执行用户原话。

In Mocon call `skill_datefmt_request` once with `{}`. The host supplies the user's original sentence.
In other agents call `datefmt_request` once with the original sentence in `request`.


The operator can register these tools from the Skill ZIP or directory with `prepare.py catalog-install --skill`.
The shared runner is `mocon-prepared/run.py`. Its `run` command accepts the package path and SHA-256 from `mocon-prepared/index.json`, the operator's `--bindings` file and named inputs.

Run `python mocon-prepared/date_request.py` with the original sentence on UTF-8 stdin for a standalone call. Named time zones use the system zone database or Python's tzdata. The weekday check treats Monday–Friday as workdays.
