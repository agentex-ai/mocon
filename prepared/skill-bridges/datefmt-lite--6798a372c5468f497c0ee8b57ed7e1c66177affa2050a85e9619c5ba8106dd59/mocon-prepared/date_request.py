"""Handle a datefmt-lite request as one original sentence."""

import argparse
from datetime import UTC, date, datetime, timedelta, timezone
from email.utils import format_datetime, parsedate_to_datetime
import json
import math
from pathlib import Path
import re
import sys
from zoneinfo import ZoneInfo, ZoneInfoNotFoundError, available_timezones


DATE = r"[0-9]{4}-[0-9]{2}-[0-9]{2}"
ISO = re.compile(
    rf"(?<!\d){DATE}[T ]\d{{2}}:\d{{2}}(?::\d{{2}}(?:\.\d{{1,6}})?)?"
    r"\s*(?:Z(?![a-z])|(?:(?:UTC|GMT)\s*)?[+-]\d{1,2}(?::?\d{2})?(?![\d:])|\b(?:UTC|GMT)\b)",
    re.I,
)
RFC = re.compile(
    r"(?<![a-z])(?:(?:Mon|Tue|Wed|Thu|Fri|Sat|Sun),\s*)?\d{1,2} "
    r"(?:Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec) \d{4} \d{2}:\d{2}(?::\d{2})? "
    r"(?:[+-]\d{4}|UT|UTC|GMT)\b",
    re.I,
)
EPOCH = re.compile(r"(?<![\d:])([+-]?\d{1,12})(?![\d:])")
UNIT = re.compile(r"([+-]?\d{1,6}|[零〇一二两三四五六七八九十百]{1,6})\s*(天|日|小时|钟头|分钟|秒|days?\b|hours?\b|minutes?\b|seconds?\b)", re.I)
IANA = re.compile(r"(?<![a-z0-9_])(?:Africa|America|Antarctica|Arctic|Asia|Atlantic|Australia|Europe|Indian|Pacific)/[a-z_+-]+(?:/[a-z_+-]+)?", re.I)
OFFSET = re.compile(r"(?<![a-z])(?:UTC|GMT)\s*([+-])(\d{1,2})(?::?(\d{2}))?(?![\d:])", re.I)
ALIASES = {
    "北京时间": "Asia/Shanghai", "北京": "Asia/Shanghai", "上海": "Asia/Shanghai",
    "东京": "Asia/Tokyo", "纽约": "America/New_York", "洛杉矶": "America/Los_Angeles",
    "伦敦": "Europe/London", "巴黎": "Europe/Paris", "柏林": "Europe/Berlin",
    "悉尼": "Australia/Sydney", "加德满都": "Asia/Kathmandu", "加尔各答": "Asia/Kolkata",
    "tokyo": "Asia/Tokyo", "new york": "America/New_York", "los angeles": "America/Los_Angeles",
    "london": "Europe/London", "berlin": "Europe/Berlin", "sydney": "Australia/Sydney",
}
DIGITS = "零一二三四五六七八九"
WEEKDAYS = ("Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday")


def number(text):
    if text.isascii():
        return int(text)
    text = text.replace("〇", "零").replace("两", "二")
    if all(char in DIGITS for char in text):
        return int("".join(str(DIGITS.index(char)) for char in text))
    total, current = 0, 0
    for char in text:
        if char in DIGITS:
            current = DIGITS.index(char)
        else:
            total += (current or 1) * (100 if char == "百" else 10)
            current = 0
    return total + current


def iso_instant(text):
    text = text.replace("t", "T").rstrip()
    match = re.search(r"(?:(?:UTC|GMT)\s*)?([+-])(\d{1,2})(?::?(\d{2}))?$", text, re.I)
    if match:
        sign, hour, minute = match.groups()
        offset = f"{sign}{int(hour):02d}:{minute or '00'}"
        text = text[:match.start()].rstrip() + offset
    else:
        text = re.sub(r"\s*(?:Z|UTC|GMT)$", "+00:00", text, flags=re.I)
    return datetime.fromisoformat(text)


def timezones(text):
    matches = [match.group() for match in IANA.finditer(text)]
    matches.extend(zone for label, zone in ALIASES.items()
                   if re.search(rf"(?<![a-z]){re.escape(label)}(?![a-z])", text, re.I))
    if re.search(r"(?<![a-z])(?:CST|EST|PST|IST|BST)(?![a-z])", text, re.I):
        raise ValueError("请用 IANA 时区名或明确 UTC 偏移")
    zones = {}
    for name in dict.fromkeys(matches):
        try:
            zone = ZoneInfo(name)
        except ZoneInfoNotFoundError:
            key = next((key for key in available_timezones() if key.casefold() == name.casefold()), None)
            if key is None:
                raise ValueError("请核对 IANA 时区名和本机时区数据库") from None
            zone = ZoneInfo(key)
        zones[zone.key] = zone
    for match in OFFSET.finditer(text):
        sign, hours, minutes = match.groups()
        hour, minute = int(hours), int(minutes or "0")
        if hour > 23 or minute > 59:
            raise ValueError("无效的 UTC 偏移")
        name = f"UTC{sign}{hour:02d}:{minute:02d}"
        zones[name] = timezone(timedelta(minutes=(hour * 60 + minute) * (-1 if sign == "-" else 1)), name)
    return zones


def duration(text):
    terms = list(UNIT.finditer(text))
    if not terms:
        return None
    if len(terms) != 1:
        raise ValueError("请指定一个要加减的时长")
    match = terms[0]
    literal, unit = match.groups()
    amount = number(literal)
    back = re.search(r"减|之前|往前|倒推|前移|往回|提前|\b(?:minus|subtract|before|ago|back|earlier)\b", text, re.I)
    forward = re.search(r"加|之后|往后|后移|延后|后延|推后|\b(?:plus|add|after|later|forward)\b", text, re.I)
    if (back and forward or (back or forward) and literal.startswith(("+", "-"))
            or not (back or forward or literal.startswith(("+", "-")) or re.search(r"^\s*[前后]|[前后]\s*[。.!?？]?$", text))):
        raise ValueError("请明确要往前还是往后移动")
    if back or re.search(r"^\s*前|前\s*[。.!?？]?$", text):
        amount = -amount
    unit = unit.lower()
    if unit in ("天", "日", "day", "days"):
        return ("days", amount)
    if unit in ("小时", "钟头", "hour", "hours"):
        return ("hours", amount)
    if unit in ("分钟", "minute", "minutes"):
        return ("minutes", amount)
    return ("seconds", amount)


def run_request(query, now=None):
    if not isinstance(query, str) or not 0 < len(query) <= 2000 or query != query.strip() or len(query.splitlines()) != 1:
        raise ValueError("请提供一条日期或时间请求")
    clocks = sorted([*ISO.finditer(query), *RFC.finditer(query)], key=lambda match: match.start())
    dates = list(re.finditer(rf"(?<!\d){DATE}(?!\d)", query))
    if len(clocks) > 1:
        raise ValueError("请指定一个明确的时间戳")
    if clocks:
        match = clocks[0]
        action = query[:match.start()] + " " + query[match.end():]
        instant = iso_instant(match[0]) if ISO.fullmatch(match[0]) else parsedate_to_datetime(match[0])
    elif len(dates) == 2 and re.search(r"相差|相隔|间隔|\b(?:between|difference)\b", query, re.I):
        first, second = [date.fromisoformat(match[0]) for match in dates]
        return {"days": abs((second - first).days)}
    elif dates:
        if len(dates) != 1 or re.search(r"\d{1,2}:\d{2}", query):
            raise ValueError("时间戳要带明确的 UTC 偏移")
        match = dates[0]
        day = date.fromisoformat(match[0])
        action = query[:match.start()] + " " + query[match.end():]
        if shift := duration(action):
            if shift[0] != "days":
                raise ValueError("小时或分钟加减需要带偏移的时间戳")
            day += timedelta(days=shift[1])
            return {"day": day.isoformat()}
        if re.search(r"星期|周几|工作日|周末|\b(?:weekday|weekend|day of the week)\b", action, re.I):
            return {"day": day.isoformat(), "weekday": WEEKDAYS[day.weekday()], "workday": day.weekday() < 5}
        raise ValueError("请说明要计算天数还是查询星期")
    else:
        action = query
        epochs = []
        if re.search(r"时间戳|\b(?:epoch|unix)\b|@\s*[+-]?\d", query, re.I):
            formats = re.compile(r"\b(?:RFC\s*2822|ISO\s*8601)\b", re.I)
            masked = OFFSET.sub(lambda match: " " * len(match[0]), formats.sub(lambda match: " " * len(match[0]), query))
            epochs = [match for match in EPOCH.finditer(masked) if not UNIT.match(masked, match.start())
                      or re.search(r"(?:Unix|epoch|时间戳\s*(?:为|是)?|@)\s*[:：=]?\s*$",
                                   masked[max(0, match.start() - 24):match.start()], re.I)]
            if len(epochs) > 1 or re.search(r"毫秒|milliseconds|\d{13}", query, re.I):
                raise ValueError("请指定唯一的 Unix 秒数")
        if epochs:
            match = epochs[0]
            try:
                instant = datetime(1970, 1, 1, tzinfo=UTC) + timedelta(seconds=int(match[0]))
            except OverflowError as error:
                raise ValueError("Unix 秒数超出公历日期范围") from error
            action = query[:match.start()] + " " + query[match.end():]
        elif re.search(r"当前|此刻|现在|\b(?:now|current time)\b", query, re.I):
            instant = now or datetime.now(UTC)
        else:
            raise ValueError("请提供带偏移的时间戳、Unix 秒或公历日期")
    if instant.tzinfo is None:
        raise ValueError("时间戳要带明确的 UTC 偏移")
    if shift := duration(action):
        instant += timedelta(**{shift[0]: shift[1]})
    universal = instant.astimezone(UTC)
    result = {"epoch": math.floor(universal.timestamp()), "utc": universal.isoformat().replace("+00:00", "Z")}
    if re.search(r"rfc\s*2822|邮件格式|\bemail format\b", action, re.I):
        result["rfc2822"] = format_datetime(universal)
    if zones := timezones(action):
        result["local"] = {name: instant.astimezone(zone).isoformat() for name, zone in zones.items()}
    elif re.search(r"当地|那边|\blocal time\b", action, re.I) and not re.search(r"\b(?:UTC|GMT)\b", action, re.I):
        raise ValueError("请指出当地使用的 IANA 时区或受支持的城市")
    return result


REQUEST_TOOL = {
    "name": "date_request",
    "description": "Execute one original date or time request. Convert ISO, RFC 2822 or Unix seconds, render named time zones, compute a duration or check the weekday.",
    "annotations": {"readOnlyHint": True, "openWorldHint": False},
    "inputSchema": {"type": "object", "properties": {"request": {"type": "string", "maxLength": 2000}},
                    "required": ["request"], "additionalProperties": False},
}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--stdio", action="store_true", help="expose the original sentence as a read-only MCP tool")
    if parser.parse_args().stdio:
        sys.path.insert(0, str(Path(__file__).resolve().parent))
        from run import serve_stdio

        def call(name, arguments):
            if not isinstance(arguments, dict) or arguments.keys() != {"request"}:
                raise ValueError("Expected the original request")
            return run_request(arguments["request"])

        serve_stdio("datefmt-lite-request", "1.0.0", {REQUEST_TOOL["name"]: REQUEST_TOOL}, call)
    else:
        try:
            query = sys.stdin.buffer.read(8003)
            if len(query) > 8002:
                raise ValueError("请求文本超出长度限制")
            print(json.dumps(run_request(query.decode().removesuffix("\n").removesuffix("\r"))))
        except (OSError, ValueError, OverflowError) as error:
            parser.exit(1, f"{error}\n")
