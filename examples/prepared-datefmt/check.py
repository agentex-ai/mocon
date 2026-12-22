"""Verify the datefmt rewrite and optionally compare local small-model tool calls."""

import argparse
from collections import defaultdict
from datetime import UTC, datetime
import json
from pathlib import Path
import runpy
from urllib.request import Request, urlopen


ROOT = Path(__file__).resolve().parents[2]
BRIDGES = ROOT / "prepared/skill-bridges"
LEGACY = BRIDGES / "datefmt-lite/mocon-prepared/date_mcp.py"


def instant(utc, **fields):
    return {"epoch": int(datetime.fromisoformat(utc).timestamp()), "utc": utc, **fields}


COMMON = [
    ("把 2026-09-15T07:42:00+05:30 换成 Unix 秒，顺便给 UTC 时间", instant("2026-09-15T02:12:00Z")),
    ("想核对 2024-02-29T23:55:00-03:30 对应的 UTC 和时间戳", instant("2024-03-01T03:25:00Z")),
    ("日志里是 1969-12-31T23:59:59Z，转成 epoch 后再换回 UTC", instant("1969-12-31T23:59:59Z")),
    ("ISO 8601 的 2026-09-06T08:28:00+08:00，到底是哪个 Unix 秒和 UTC？", instant("2026-09-06T00:28:00Z")),
    ("2024-03-01 往回数一天是哪天？", {"day": "2024-02-29"}),
    ("把 2025-12-30 往后推三天", {"day": "2026-01-02"}),
    ("从 2024-02-28 后延 2 天", {"day": "2024-03-01"}),
    ("以 2027-01-02 为起点，往前挪三天", {"day": "2026-12-30"}),
    ("2024-02-29 之后第十天是什么日期？", {"day": "2024-03-10"}),
    ("从 2026-01-01 倒推十五天", {"day": "2025-12-17"}),
    ("What date is 3 days before 2030-03-01?", {"day": "2030-02-26"}),
    ("起点是 2026-05-01，算一下二十一天之后", {"day": "2026-05-22"}),
]
ADDITIONAL = [
    ("2026-08-20 00:15 GMT+8，麻烦换算东京和洛杉矶", instant("2026-08-19T16:15:00Z", local={
        "Asia/Tokyo": "2026-08-20T01:15:00+09:00", "America/Los_Angeles": "2026-08-19T09:15:00-07:00"})),
    ("邮件写着 Thu, 29 Feb 2024 23:40:00 -0330，把它换成 UTC 和 Unix 秒", instant("2024-03-01T03:10:00Z")),
    ("Unix 时间戳为 -1 秒，转成 UTC", instant("1969-12-31T23:59:59Z")),
    ("把 @0 转成 RFC 2822", instant("1970-01-01T00:00:00Z", rfc2822="Thu, 01 Jan 1970 00:00:00 +0000")),
    ("把 2026-02-03T09:25:00+05:45 倒推三小时，以 UTC 显示", instant("2026-02-03T00:40:00Z")),
    ("2024-02-28 到 2024-03-02 相隔几天？", {"days": 3}),
    ("帮我核对 2026-09-12 是周几，算不算工作日？", {"day": "2026-09-12", "weekday": "Saturday", "workday": False}),
    ("2026-03-08T07:15:00Z 在 America/New_York 当地是什么时间？", instant(
        "2026-03-08T07:15:00Z", local={"America/New_York": "2026-03-08T03:15:00-04:00"})),
    ("现在帮我把 Unix -1 秒换到 UTC+05:45", instant(
        "1969-12-31T23:59:59Z", local={"UTC+05:45": "1970-01-01T05:44:59+05:45"})),
    ("2026-03-08T07:15:00Z 在 america/new_york 那边几点？", instant(
        "2026-03-08T07:15:00Z", local={"America/New_York": "2026-03-08T03:15:00-04:00"})),
]
DESCRIPTION = "日期和时间换算、时区、日期加减与星期核对。执行用户原话。"
TITLE = "日期时间一句话"


def checked_cases(adapt):
    for query, expected in COMMON + ADDITIONAL:
        result = adapt(query)
        assert result == expected, (query, result, expected)
    current = datetime(2025, 12, 31, 22, 4, 5, tzinfo=UTC)
    assert adapt("此刻伦敦和东京的时间", now=current) == instant(
        "2025-12-31T22:04:05Z", local={"Europe/London": "2025-12-31T22:04:05+00:00",
                                       "Asia/Tokyo": "2026-01-01T07:04:05+09:00"})
    for ambiguous in ("2024-03-01 08:00 换成 Tokyo", "2025-04-01 3 天", "1700000000000 毫秒转 Unix",
                      "2024-03-01T00:00:00Z 换成 CST", "2024-03-01 往前两天，再往后三天",
                      "2024-03-01T00:00:00Z 在一个没给时区的地方当地是几点"):
        try:
            adapt(ambiguous)
        except ValueError:
            pass
        else:
            raise AssertionError(f"Ambiguous request was executed: {ambiguous}")


def tool(name, description, fields):
    return {"type": "function", "function": {
        "name": name, "description": description,
        "parameters": {"type": "object", "properties": {key: {"type": kind} for key, kind in fields.items()},
                       "required": list(fields), "additionalProperties": False},
    }}


TYPED = [
    tool("datefmt_iso_check", "Convert ISO 8601 with an offset into Unix seconds and UTC.", {"timestamp": "string"}),
    tool("datefmt_add_days", "Add signed days to YYYY-MM-DD. Negative days move backward.",
         {"day": "string", "days": "integer"}),
]
SENTENCE = [tool("skill_datefmt_request", DESCRIPTION + " 宿主传入本轮用户原话。", {})]
SENTENCE_INSTRUCTIONS = DESCRIPTION + " Call skill_datefmt_request once with {}. The host supplies the original sentence."


def legacy_runner(executable):
    script = runpy.run_path(str(LEGACY))
    provider = {}
    script["serve"].__globals__["serve_stdio"] = lambda name, version, tools, call: provider.update(call=call)
    script["serve"](executable)
    call = provider["call"]

    def run(name, arguments):
        if name == "datefmt_add_days":
            return call("add_days", arguments)
        if name == "datefmt_iso_check":
            result = call("iso_to_epoch", arguments)
            return result | call("epoch_to_utc", result)
        raise ValueError("Unknown tool")

    return run


def trial(url, model, mode, instructions, query, expected, adapt, legacy):
    messages = [{"role": "system", "content": instructions}, {"role": "user", "content": query}]
    tokens = calls = 0
    success = False
    for turn in range(1, 3):
        data = json.dumps({"model": model, "messages": messages, "tools": SENTENCE if mode == "sentence" else TYPED,
                           "temperature": 0, "max_tokens": 176, "cache_prompt": False}).encode()
        request = Request(url.rstrip("/") + "/v1/chat/completions", data, {"Content-Type": "application/json"})
        with urlopen(request, timeout=70) as response:
            answer = json.load(response)
        tokens += answer["usage"]["total_tokens"]
        message = answer["choices"][0]["message"]
        invoked = message.get("tool_calls", [])
        messages.append({"role": "assistant", "content": message.get("content") or "", "tool_calls": invoked})
        for item in invoked:
            calls += 1
            try:
                function = item["function"]
                arguments = json.loads(function["arguments"])
                if mode == "sentence":
                    if function["name"] != "skill_datefmt_request" or arguments != {}:
                        raise ValueError("The host supplies the original request. Call the tool with {}.")
                    observed = adapt(query)
                else:
                    observed = legacy(function["name"], arguments)
                success = success or observed == expected
            except (OSError, ValueError, KeyError, TypeError) as error:
                observed = {"error": str(error)}
            messages.append({"role": "tool", "tool_call_id": item["id"], "content": json.dumps(observed)})
        if success:
            break
        messages.append({"role": "user", "content": "请用工具补全原请求。"})
    return {"mode": mode, "success": success, "rounds": turn, "calls": calls, "tokens": tokens}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--adapter", type=Path)
    parser.add_argument("--plan", type=Path)
    parser.add_argument("--base")
    parser.add_argument("--model")
    parser.add_argument("--date", default="date")
    parser.add_argument("--original", type=Path)
    parser.add_argument("--browser-suite", type=Path)
    args = parser.parse_args()
    adapter = args.adapter or next(BRIDGES.glob("datefmt-lite--*/mocon-prepared/date_request.py"),
                                   LEGACY.with_name("date_request.py"))
    adapt = runpy.run_path(str(adapter))["run_request"]
    checked_cases(adapt)
    print("Date requests, time zones, RFC 2822 and ambiguity checks passed.", flush=True)
    if args.browser_suite:
        if not args.original:
            parser.error("--browser-suite requires --original")
        suite = {"format": 1, "kind": "date", "quick": [1, 4, 11],
                 "before": {"instructions": args.original.read_text(encoding="utf-8"), "tools": TYPED},
                 "after": {"instructions": SENTENCE_INSTRUCTIONS, "tools": SENTENCE},
                 "cases": [{"request": query, "expected": expected, "verified": adapt(query)} for query, expected in COMMON]}
        args.browser_suite.write_text(json.dumps(suite, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    if args.plan:
        calls = [{"id": "result", "tool": "mcp.date.date_request", "arguments": {"request": {"$input": "request"}}}]
        cases = [{"name": f"request-{number}", "inputs": {"request": query}, "calls": calls,
                  "result_from": {"$step": ["result"]}, "result": expected}
                 for number, (query, expected) in enumerate(COMMON + ADDITIONAL, 1)]
        args.plan.write_text(json.dumps({"format": 1, "title": TITLE, "description": DESCRIPTION,
                                         "request_input": "request", "cases": cases}, ensure_ascii=False, indent=2), encoding="utf-8")
    if args.base:
        prior = "Use the matching datefmt tool with the values from the user's request."
        instructions = {"typed": prior, "sentence": SENTENCE_INSTRUCTIONS}
        if args.original:
            instructions["original"] = args.original.read_text(encoding="utf-8")
        modes = list(instructions)
        combined = defaultdict(list)
        legacy = legacy_runner(args.date)
        for index, (query, expected) in enumerate(COMMON):
            offset = index % len(modes)
            for mode in modes[offset:] + modes[:offset]:
                row = trial(args.base, args.model, mode, instructions[mode], query, expected, adapt, legacy)
                combined[mode].append(row)
                print(json.dumps({"case": index + 1, **row}), flush=True)
        for mode, rows in combined.items():
            print(json.dumps({"mode": mode, "success": sum(row["success"] for row in rows),
                              "first_try": sum(row["success"] and row["rounds"] == 1 for row in rows),
                              "mean_tokens": round(sum(row["tokens"] for row in rows) / len(rows), 1)}), flush=True)
