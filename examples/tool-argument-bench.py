"""Paired Chinese tool-call benchmark against a local OpenAI-compatible llama-server."""

import argparse
import datetime
import json
from pathlib import Path
import random
import re
import time
import urllib.request


NAMES = ("find_orders", "find_shipments")
SITES = ["A1", "B2", "C3"]
STATES = ["open", "done", "cancelled"]
SORTS = ["newest", "oldest", "amount_high", "amount_low"]
DEFAULTS = dict(sites=[], states=[], start=None, end=None, limit=10, sort="newest")
SYSTEM = "你是仓储查询助手。需要查数据时使用工具，每次只执行一次查询。按本轮用户实际要求查询。"
SITE_RULE = "仓库可选 A1、B2、C3。"
STATE_RULE = "状态为待处理、已完成、已取消。"
OPTION_RULE = "日期按创建日期、含起止当天。默认最近创建优先，最多 10 条。可按创建时间或金额排序。"
FIELDS = {
    "sites": {"type": "array", "items": {"type": "string", "enum": SITES}, "description": "仓库代码，省略表示不限仓库"},
    "states": {"type": "array", "items": {"type": "string", "enum": STATES}, "description": "open=待处理, done=已完成, cancelled=已取消；省略表示不限状态"},
    "start": {"type": "string", "description": "最早创建日期 YYYY-MM-DD，可单独给出"},
    "end": {"type": "string", "description": "最晚创建日期 YYYY-MM-DD，可单独给出"},
    "limit": {"type": "integer", "minimum": 1, "maximum": 50, "description": "最多返回条数"},
    "sort": {"type": "string", "enum": SORTS, "description": "newest=最近创建, oldest=最早创建, amount_high=金额从高到低, amount_low=金额从低到高"},
}
TEXT_FIELD = {"query": {"type": "string", "description": "用自然语言写出本轮完整查询条件，含用户明确沿用的条件。可以保留用户原话。"}}
COMPACT_DESCRIPTIONS = {
    "sites": "仓库；省略不限",
    "states": "open待处理，done已完成，cancelled已取消；省略不限",
    "start": "起日 YYYY-MM-DD",
    "end": "止日 YYYY-MM-DD",
    "limit": "条数",
    "sort": "newest最新，oldest最早，amount_high金额降序，amount_low金额升序",
}
COMPACT_FIELDS = {
    name: {**field, "description": COMPACT_DESCRIPTIONS[name]} for name, field in FIELDS.items()
}


def tools(arm):
    properties = {"structured": FIELDS, "compact": COMPACT_FIELDS, "string": TEXT_FIELD}[arm]
    required = ["query"] if arm == "string" else []
    return [
        {"type": "function", "function": {
            "name": name, "description": f"查询{label}记录。{SITE_RULE}{STATE_RULE}{OPTION_RULE}",
            "parameters": {"type": "object", "properties": properties, "required": required, "additionalProperties": False},
        }}
        for name, label in zip(NAMES, ("订单", "发货单"))
    ]


# Each case specifies expected filters independently of the parser.
CASES = [
    (0, "查 A1 仓的订单，给我 3 条。", dict(sites=["A1"], limit=3)),
    (1, "发货单里已完成的有哪些？", dict(states=["done"])),
    (0, "看看 B2、C3 仓的订单。", dict(sites=["B2", "C3"])),
    (1, "帮我查 C3 仓待处理的发货单。", dict(sites=["C3"], states=["open"])),
    (0, "已取消和已完成的订单都查一下。", dict(states=["cancelled", "done"])),
    (1, "查发货单，按金额从小到大，取 4 条。", dict(sort="amount_low", limit=4)),
    (0, "帮我看看 2026-06-14 及以前创建的订单。", dict(end="2026-06-14")),
    (1, "看看 2026年7月1日 起创建的发货单，按最早创建优先。", dict(start="2026-07-01", sort="oldest")),
    (0, "查待处理订单，金额最大的 2 条。", dict(states=["open"], sort="amount_high", limit=2)),
    (1, "只查 A1 和 B2 仓的已取消发货单。", dict(sites=["A1", "B2"], states=["cancelled"])),
    (0, "查订单，B2 仓；2026/08/03 至 2026/08/16 创建的。", dict(sites=["B2"], start="2026-08-03", end="2026-08-16")),
    (1, "C3 的发货单，待处理和已完成都看，给我最早的五条。", dict(sites=["C3"], states=["open", "done"], limit=5, sort="oldest")),
    (0, "A1、C3 仓已完成的订单，从 2026-09-02 到 2026-09-11，按金额从高到低取 7 条。", dict(sites=["A1", "C3"], states=["done"], start="2026-09-02", end="2026-09-11", sort="amount_high", limit=7)),
    (1, "先查发货单。仓库 B2，待处理，创建日期截至 2026-10-18。金额升序，最多 6 条。", dict(sites=["B2"], states=["open"], end="2026-10-18", sort="amount_low", limit=6)),
    (0, "只查 B2 和 C3 的订单。状态已取消或待处理。2026年4月2日 到 2026年4月9日 建的，最早创建的前 8 条。", dict(sites=["B2", "C3"], states=["cancelled", "open"], start="2026-04-02", end="2026-04-09", sort="oldest", limit=8)),
    (1, "要 A1 的发货单，已完成或已取消的都要。从 2026/05/11 起，金额最大的三笔。", dict(sites=["A1"], states=["done", "cancelled"], start="2026-05-11", sort="amount_high", limit=3)),
    (0, "C3 仓，2026-03-02 至 2026-03-06。找这段时间创建且待处理的订单，按金额升序只给一条。", dict(sites=["C3"], states=["open"], start="2026-03-02", end="2026-03-06", sort="amount_low", limit=1)),
    (1, "2026-02-10 到 2026-02-20 的发货单，只看 A1/B2 的已完成记录，最早创建排前面，取 9 条。", dict(sites=["A1", "B2"], states=["done"], start="2026-02-10", end="2026-02-20", sort="oldest", limit=9)),
    (0, "我想看 A1 的已取消订单，2026/11/12 当天及以前创建的，最多给十二条，金额降序。", dict(sites=["A1"], states=["cancelled"], end="2026-11-12", limit=12, sort="amount_high")),
    (1, "把 B2、C3 仓 2026年12月1日 以来创建的已取消或待处理发货单给我，按金额从低到高取 2 条。", dict(sites=["B2", "C3"], states=["cancelled", "open"], start="2026-12-01", sort="amount_low", limit=2)),
]

REVISIONS = [
    (0, "沿用上一项的其他筛选和排序，只把仓库换成 C3。", dict(sites=["C3"], states=["cancelled"], limit=11, sort="amount_high")),
    (1, "上一项换查发货单，其他筛选、条数和排序完全照旧。", dict(sites=["A1", "B2"], states=["cancelled"], limit=11, sort="amount_high")),
    (0, "接着查上一项，仍按原排序和条数，只把状态换成待处理。", dict(sites=["A1", "B2"], states=["open"], limit=11, sort="amount_high")),
    (0, "上一项其他条件和排序照旧，这次只给我 2 条。", dict(sites=["A1", "B2"], states=["cancelled"], limit=2, sort="amount_high")),
]


def normalized(args):
    if not isinstance(args, dict) or args.keys() - FIELDS.keys():
        raise ValueError("参数须为对象且仅包含已声明字段")
    values = DEFAULTS | args
    for key, allowed in (("sites", SITES), ("states", STATES)):
        items = values[key]
        if not isinstance(items, list) or any(item not in allowed for item in items):
            raise ValueError(f"{key} 须为合法值组成的数组")
        distinct = set(items)
        values[key] = [] if distinct == set(allowed) else sorted(distinct)
    for key in ("start", "end"):
        if key in args:
            day = args[key]
            if not isinstance(day, str) or not re.fullmatch(r"\d{4}-\d{2}-\d{2}", day):
                raise ValueError(f"{key} 须为 YYYY-MM-DD")
            datetime.date.fromisoformat(day)
    if values["start"] and values["end"] and values["start"] > values["end"]:
        raise ValueError("起始日期须早于或等于结束日期")
    if type(values["limit"]) is not int or not 1 <= values["limit"] <= 50:
        raise ValueError("limit 须为 1 到 50 的整数")
    if values["sort"] not in SORTS:
        raise ValueError("sort 须为已声明的排序值")
    return values


DAY = r"(\d{4})[-/年](\d{1,2})[-/月](\d{1,2})日?"
NUMS = "零一二三四五六七八九"


def parse_query(args):
    # ponytail: domain vocabulary for this benchmark; arbitrary queries need a production parser.
    if not isinstance(args, dict) or args.keys() != TEXT_FIELD.keys():
        raise ValueError("参数须为仅含 query 的对象")
    query = args["query"]
    if not isinstance(query, str) or not query.strip():
        raise ValueError("query 须为非空自然语言")
    query = re.sub(r"\s+", "", query.lower())
    if re.search(r"沿用|照旧|原排序|其他条件|上一项|上次|刚才", query):
        raise ValueError("请写明完整条件，查询端无法读取会话历史")
    filters = {}
    sites = re.findall(r"(?<![a-z0-9])([a-z]\d+)(?![a-z0-9])", query)
    if sites:
        filters["sites"] = [site.upper() for site in sites]
    states = [state for state, pattern in (
        ("open", r"待处理|未处理|open"),
        ("done", r"已完成|完成的|done"),
        ("cancelled", r"已取消|取消的|cancelled"),
    ) if re.search(pattern, query)]
    if states:
        filters["states"] = states
    days = list(re.finditer(DAY, query))
    dates = [datetime.date(*(int(part) for part in day.groups())).isoformat() for day in days]
    if len(dates) == 2:
        filters.update(zip(("start", "end"), dates))
    elif len(dates) == 1:
        before = query[:days[0].start()]
        after = query[days[0].end():]
        if re.search(r"截至|截止|不晚于|最晚|早于", before) or re.match(r"(当天)?(及|或)?(以前|之前|为止)", after):
            filters["end"] = dates[0]
        elif re.search(r"从|自|不早于|最早|起始", before) or re.match(r"(当天)?(及|或)?(以后|之后|以来|起|开始)", after):
            filters["start"] = dates[0]
        else:
            filters.update(start=dates[0], end=dates[0])
    elif dates:
        raise ValueError("请明确一个起始和一个结束日期")
    limits = re.findall(r"([0-9]+|[一二三四五六七八九十两]+)(?:个)?(?:条|笔|项|份)", query)
    if not limits:
        limits = re.findall(r"(?:limit[:=]|top)([0-9]+)", query)
    if limits:
        word = limits[-1].replace("两", "二")
        if "十" in word:
            tens, ones = word.split("十", 1)
            filters["limit"] = 10 * (NUMS.index(tens) if tens else 1) + (NUMS.index(ones) if ones else 0)
        else:
            filters["limit"] = int(word) if word.isascii() else NUMS.index(word)
    sort_patterns = (
        ("amount_high", r"金额[^，。；,;]{0,8}(?:降序|从高到低|从大到小|最大|最高)|amount_high"),
        ("amount_low", r"金额[^，。；,;]{0,8}(?:升序|从低到高|从小到大|最小|最低)|amount_low"),
        ("oldest", r"最早|创建(?:日期|时间)?升序|从旧到新|oldest"),
        ("newest", r"最新|最近创建|创建(?:日期|时间)?降序|从新到旧|newest"),
    )
    orders = [name for name, pattern in sort_patterns if re.search(pattern, query)]
    if orders:
        filters["sort"] = orders[0]
    return normalized(filters)


def message(role, content):
    return {"role": role, "content": content}


def history(route, arm):
    query = "查 A1 和 B2 仓的已取消记录，按金额降序，只给 11 条。"
    filters = dict(sites=["A1", "B2"], states=["cancelled"], sort="amount_high", limit=11)
    arguments = {"query": query} if arm == "string" else filters
    name = NAMES[route]
    label = ("订单", "发货单")[route]
    return [
        message("user", f"先查{label}。{query}"),
        {"role": "assistant", "tool_calls": [{"id": "prior", "type": "function", "function": {
            "name": name, "arguments": json.dumps(arguments, ensure_ascii=False),
        }}]},
        {**message("tool", f"查询成功：返回 {label}记录 11 条。仓库 A1、B2，已取消，金额降序。"), "tool_call_id": "prior", "name": name},
        message("assistant", f"已查完这批{label}。"),
    ]


FOLLOWUP_PRIORS = (
    "只查 A1 仓已取消的{tool}，按金额从高到低排序，取 11 条。",
    "查 B2 仓待处理的{tool}，按最早创建排序，给 6 条。",
    "查 C3 仓已完成的{tool}，按金额从低到高排序，只返回 7 条。",
    "查 A1 和 C3 仓的{tool}，按最近创建排序，取 9 条。",
)


def followup_history(index, current_tool):
    # Adjacent cases use different current tools. Pair parity determines same vs. switched.
    prior_tool = current_tool ^ ((index - 1) // 2 % 2)
    prior = FOLLOWUP_PRIORS[(index - 1 + (index - 1) // 4) % len(FOLLOWUP_PRIORS)]
    return [
        message("user", prior.format(tool=("订单", "发货单")[prior_tool])),
        message("assistant", "已按上一条的筛选条件查询完成。"),
    ]


def assess(calls, arm, route, wanted):
    if len(calls) != 1:
        return ("multiple" if calls else "missing"), "本轮查询需要恰好一次工具调用", None
    function = calls[0]["function"]
    if function["name"] not in NAMES:
        return "unknown_tool", "工具名不在列表中", None
    try:
        arguments = json.loads(function["arguments"])
    except (TypeError, ValueError):
        return "json", "工具参数须为有效 JSON", None
    try:
        actual = (parse_query if arm == "string" else normalized)(arguments)
    except (TypeError, ValueError) as error:
        return "validation", str(error), None
    # Only failures visible to the host may be retried. These two use held-out gold.
    if function["name"] != NAMES[route]:
        return "wrong_tool", None, actual
    if actual != wanted:
        return "wrong_filters", None, actual
    return "pass", None, actual


def invalid_server_arguments(error):
    if error.code != 500:
        return False
    payload = json.load(error)
    return payload.get("error", {}).get("message", "").startswith(
        "Failed to parse tool call arguments as JSON:"
    )


def benchmark(config):
    endpoint = config.url.rstrip("/") + "/v1/chat/completions"
    client = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    completed = set()
    if config.resume:
        for line in config.resume.read_text(encoding="utf-8").splitlines():
            row = json.loads(line)
            if row["model"] == config.model:
                completed.add((row["case"], row["condition"], row["arm"]))
    cases = json.loads(config.followup.read_text(encoding="utf-8")) if config.followup else CASES
    schedule = [(i + 1, condition, *case) for i, case in enumerate(cases)
                for condition in ("plain", "history")]
    if not config.followup:
        schedule += [(i + 1, "revision", *case) for i, case in enumerate(REVISIONS)]
    rng = random.Random(21)
    rng.shuffle(schedule)
    for index, condition, route, prompt, expected in schedule:
        if config.case and index != config.case:
            continue
        wanted = normalized(expected)
        arms = ["structured", "compact", "string"] if config.followup else ["structured", "string"]
        rng.shuffle(arms)
        for arm in arms:
            if config.arm and arm != config.arm:
                continue
            if (index, condition, arm) in completed:
                continue
            messages = [message("system", SYSTEM)]
            if condition == "history" and config.followup:
                messages += followup_history(index, route)
            elif condition == "history":
                messages += history(route if index % 2 == 0 else 1 - route, arm)
            elif condition == "revision":
                messages += history(0, arm)
            messages.append(message("user", prompt))
            attempts = []
            for turn in range(1, 4):
                body = dict(model=config.model, messages=messages, tools=tools(arm), tool_choice="auto",
                            temperature=0, seed=21, max_tokens=160, cache_prompt=bool(config.followup) or turn > 1)
                request = urllib.request.Request(endpoint, data=json.dumps(body).encode(),
                                                 headers={"Content-Type": "application/json"})
                started = time.perf_counter()
                try:
                    with client.open(request, timeout=900 if config.followup else 90) as response:
                        result = json.load(response)
                except urllib.error.HTTPError as failure:
                    if not config.followup or not invalid_server_arguments(failure):
                        raise
                    status, error, actual = "server_json", "工具参数须为有效 JSON", None
                    calls = []
                    assistant = None
                    content = finish = usage = None
                else:
                    choice = result["choices"][0]
                    assistant = choice["message"]
                    calls = assistant.get("tool_calls") or []
                    status, error, actual = assess(calls, arm, route, wanted)
                    content, finish, usage = assistant.get("content"), choice["finish_reason"], result["usage"]
                attempts.append(dict(status=status, error=error, filters=actual, calls=calls,
                                     content=content, finish=finish, usage=usage,
                                     seconds=round(time.perf_counter() - started, 4)))
                if error is None or turn == 3:
                    break
                if assistant is not None:
                    messages.append(assistant)
                if calls:
                    messages += [{**message("tool", f"查询被拒绝：{error}"), "tool_call_id": call["id"],
                                  "name": call["function"]["name"]} for call in calls]
                retry_request = ("工具参数须为有效 JSON，请按本轮原要求重新调用一次查询工具。"
                                 if assistant is None else "请按本轮原要求重新调用一次查询工具。")
                messages.append(message("user", retry_request))
            print(json.dumps(dict(model=config.model, case=index, condition=condition, arm=arm,
                                  prompt=prompt, tool=NAMES[route], expected=wanted, attempts=attempts),
                             ensure_ascii=False), flush=True)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--url", default="http://127.0.0.1:18181")
    cli.add_argument("--model", default="Qwen3.5-0.8B")
    cli.add_argument("--case", type=int)
    cli.add_argument("--arm", choices=("structured", "compact", "string"), help="evaluate one argument format")
    cli.add_argument("--followup", type=Path, help="run the three-arm study with matched plain-text history")
    cli.add_argument("--resume", type=Path, help="skip rows in an existing JSONL file")
    cli.add_argument("--self-check", action="store_true")
    config = cli.parse_args()
    if config.arm == "compact" and not config.followup:
        cli.error("--arm compact requires --followup")
    if config.self_check:
        from io import BytesIO
        from urllib.error import HTTPError

        stripped = lambda fields: {name: {k: v for k, v in field.items() if k != "description"}
                                   for name, field in fields.items()}
        assert stripped(FIELDS) == stripped(COMPACT_FIELDS)
        body = b'{"error":{"message":"Failed to parse tool call arguments as JSON: truncated"}}'
        assert invalid_server_arguments(HTTPError("", 500, "", {}, BytesIO(body)))
        assert not invalid_server_arguments(HTTPError("", 503, "", {}, BytesIO(body)))
        for _, prompt, expected in CASES:
            actual = parse_query({"query": prompt})
            assert actual == normalized(expected), (prompt, actual, expected)
        call = {"function": {"name": NAMES[0], "arguments": json.dumps({"query": "查 B2 仓订单"})}}
        assert assess([call], "string", 0, normalized({"sites": ["A1"]}))[:2] == ("wrong_filters", None)
        call["function"]["arguments"] = json.dumps({"query": "其他条件和上一项照旧"})
        assert assess([call], "string", 0, DEFAULTS)[0] == "validation"
        assert normalized({"sites": SITES, "states": STATES}) == DEFAULTS
        print("self-check passed")
    else:
        benchmark(config)
