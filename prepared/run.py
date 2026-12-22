"""Verify, replay or run a prepared Mocon workflow. Requires only Python 3.10+."""

import argparse
import asyncio
import hashlib
import http.client
import json
import os
import re
import socket
import subprocess
import sys
import threading
import unicodedata
from contextlib import AsyncExitStack, asynccontextmanager, contextmanager
from pathlib import Path
from urllib.parse import quote, urlencode, urlsplit


MAX_PACKAGE = 64 * 1024
MAX_RESPONSE = 128 * 1024
MAX_REPLAY = 512 * 1024
MAX_CATALOG = 2 * 1024 * 1024
DEFAULT_CATALOG = "https://mocon.cc/prepared/index.json"
MAX_BUNDLE_PACKAGES = 32
MAX_ITEMS = 10
NAME = r"[a-z][a-z0-9_-]{0,47}"
TYPES = {"string": str, "integer": int, "boolean": bool}
MOCON_TOOLS = {"mocon.library.search", "mocon.library.source"}
MCP_PROTOCOLS = ("2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05")
MISSING = object()


class McpToolRejected(ValueError):
    pass


class McpSessionExpired(ValueError):
    pass


def require(condition, message):
    if not condition:
        raise ValueError(message)


def read_json(path, sha256=None, *, limit=MAX_PACKAGE):
    with path.open("rb") as file:
        raw = file.read(limit + 1)
    require(len(raw) <= limit, f"文件超过 {limit // 1024} KiB")
    if sha256 is not None:
        require(hashlib.sha256(raw).hexdigest() == sha256.lower(), "文件 SHA-256 与发布目录不符")
    return decode_json(raw)


def decode_json(raw):
    def object_from_pairs(pairs):
        result = dict(pairs)
        require(len(result) == len(pairs), "JSON 内有重复字段")
        return result

    def invalid_number(_):
        raise ValueError("JSON 数字必须是有限值")

    return json.loads(raw, object_pairs_hook=object_from_pairs, parse_constant=invalid_number)


def valid_name(value):
    return isinstance(value, str) and re.fullmatch(NAME, value) is not None


def valid_version(value):
    return isinstance(value, str) and len(value) <= 64 and re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", value) is not None


def external_tool(value):
    return isinstance(value, str) and len(value) <= 80 and value.startswith("mcp.") \
        and all(valid_name(part) for part in value[4:].split("."))


def valid_digest(value):
    return isinstance(value, str) and re.fullmatch(r"[0-9a-fA-F]{64}", value) is not None


def fields_are(value, required, optional=()):
    return isinstance(value, dict) and set(required) <= value.keys() <= set(required) | set(optional)


def single_line(text):
    return all(unicodedata.category(ch) != "Cc" and (ch == " " or not ch.isspace()) for ch in text)


def check_input_value(name, value, spec):
    kind = spec["type"]
    require(type(value) is TYPES[kind], f"{name} 需要 {kind}")
    if kind == "string":
        require(value == value.strip() and single_line(value)
                and 1 <= len(value) <= spec.get("maxLength", 120), f"{name} 需要长度合规的单行文本")
    if kind == "integer":
        require(spec.get("minimum", value) <= value <= spec.get("maximum", value), f"{name} 超出范围")
    return value


def command_template(text, inputs):
    require(isinstance(text, str) and 1 <= len(text) <= 240 and text == text.strip(" ")
            and single_line(text), "预制命令句式需要 1–240 个字符的单行文本")
    prefix, *parts = text.split("{")
    require(prefix.strip() and "}" not in prefix, "预制命令句式需要固定开头")
    slots = {}
    for index, part in enumerate(parts):
        name, close, separator = part.partition("}")
        require(close and "}" not in separator and name in inputs and name not in slots,
                "每个命令句式须且只能引用一次每个已声明输入")
        require(separator or index == len(parts) - 1, "预制命令的相邻输入需要固定分隔文字")
        slots[name] = separator
    require(slots.keys() == inputs.keys(), "命令句式缺少已声明的输入")
    return prefix, slots


def command_inputs(package, text):
    require(isinstance(text, str) and len(text) <= 4096 and single_line(text),
            "预制命令需要最多 4096 个字符的单行文本")
    text = text.strip(" ")
    matches = []
    for template in package.get("commands", []):
        prefix, slots = command_template(template, package["inputs"])
        if not text.startswith(prefix):
            continue
        rest = text[len(prefix):]
        values = {}
        try:
            for name, separator in slots.items():
                if separator:
                    raw, marker, rest = rest.partition(separator)
                    require(marker, "命令缺少分隔文字")
                else:
                    raw, rest = rest, ""
                spec = package["inputs"][name]
                if spec["type"] == "boolean":
                    require(raw in ("true", "false", "是", "否"), "命令输入需要布尔值")
                    raw = raw in ("true", "是")
                elif spec["type"] == "integer":
                    require(re.fullmatch(r"-?[0-9]+", raw), "命令输入需要整数")
                    raw = int(raw)
                    require(-(2**63) <= raw < 2**63, "命令整数超出范围")
                values[name] = check_input_value(name, raw, spec)
            if not rest:
                matches.append(values)
        except ValueError:
            continue
    require(matches, "命令与该版本的句式或输入约束不符")
    require(len(matches) == 1, "命令匹配同一版本的多个句式")
    return matches[0]


def check_expression(value, inputs, previous, item=False, depth=0):
    require(depth < 12, "参数嵌套超过 12 层")
    if isinstance(value, dict):
        if any(key.startswith("$") for key in value):
            require(len(value) == 1, "引用对象只能包含一种引用")
            kind, selector = next(iter(value.items()))
            if kind == "$input":
                require(isinstance(selector, str) and selector in inputs, "引用了未声明的输入")
                return
            if kind == "$coalesce":
                require(isinstance(selector, list) and 2 <= len(selector) <= 8, "$coalesce 需要 2–8 个前序引用")
                for choice in selector:
                    require(fields_are(choice, ("$step",)), "$coalesce 只接受前序步骤引用")
                    check_expression(choice, inputs, previous, item, depth + 1)
                return
            require(kind in ("$step", "$item") and isinstance(selector, list), "引用格式无效")
            if kind == "$step":
                require(selector and isinstance(selector[0], str) and selector[0] in previous,
                        "只能读取已定义的前序步骤")
            else:
                require(item, "只能在逐项执行时引用当前项")
            require(all(isinstance(part, str) or type(part) is int and part >= 0 for part in selector),
                    "引用路径只接受字段和非负下标")
        else:
            for child in value.values():
                check_expression(child, inputs, previous, item, depth + 1)
    elif isinstance(value, list):
        for child in value:
            check_expression(child, inputs, previous, item, depth + 1)
    else:
        require(value is None or type(value) in TYPES.values(), "参数常量需要文本、整数、布尔值或 null")


def condition_scalar(value):
    return value is None or type(value) in (str, bool) or type(value) is int and -(2**63) <= value < 2**64


def check_condition(condition, inputs, previous):
    if fields_are(condition, ("equals",)):
        values = condition["equals"]
        require(isinstance(values, list) and len(values) == 2, "相等条件需要两个值")
        for value in values:
            require(condition_scalar(value) or fields_are(value, ("$input",)) or fields_are(value, ("$step",)),
                    "相等条件只接受常量或输入、前序结果引用")
            check_expression(value, inputs, previous)
    else:
        require(previous, "第一步没有前序结果，无法使用 when.present；必执行的步骤请省略 when")
        require(fields_are(condition, ("present",)) and fields_are(condition["present"], ("$step",)),
                'when.present 须引用前序结果，例如 {"present":{"$step":["previous-step","field"]}}')
        check_expression(condition["present"], inputs, previous)


def check_input_specs(inputs):
    require(isinstance(inputs, dict) and len(inputs) <= 8, "输入说明无效")
    for name, spec in inputs.items():
        require(valid_name(name) and fields_are(spec, ("type",), ("description", "maxLength", "minimum", "maximum"))
                and isinstance(spec["type"], str) and spec["type"] in TYPES, "输入字段或类型无效")
        require("description" not in spec or isinstance(spec["description"], str), "输入说明须为文本")
        if spec["type"] == "string":
            limit = spec.get("maxLength", 120)
            require(type(limit) is int and 1 <= limit <= 2000 and "minimum" not in spec and "maximum" not in spec,
                    "文本输入长度约束无效")
        elif spec["type"] == "integer":
            require("maxLength" not in spec and all(type(spec[key]) is int for key in ("minimum", "maximum") if key in spec)
                    and ("minimum" not in spec or "maximum" not in spec or spec["minimum"] <= spec["maximum"]),
                    "整数输入范围无效")
        else:
            require(not {"maxLength", "minimum", "maximum"} & spec.keys(), "布尔输入的约束无效")


def validate(package):
    require(fields_are(package, ("format", "id", "version", "title", "description", "inputs", "steps", "result"),
                       ("commands", "write_step")),
            "预制包字段无效")
    require(type(package["format"]) is int and package["format"] == 1, "不支持的预制包格式")
    require(valid_name(package["id"]) and valid_version(package["version"]), "包 ID 或版本无效")
    for key in ("title", "description"):
        require(isinstance(package[key], str) and 1 <= len(package[key].strip()) <= 240, f"{key} 无效")
    inputs = package["inputs"]
    check_input_specs(inputs)
    if "commands" in package:
        templates = package["commands"]
        require(isinstance(templates, list) and 1 <= len(templates) <= 8, "预制包需要 1–8 条命令句式")
        for template in templates:
            command_template(template, inputs)
        require(len(set(templates)) == len(templates), "预制命令句式重复")
    steps = package["steps"]
    require(isinstance(steps, list) and 1 <= len(steps) <= 8, "预制包须包含 1–8 个步骤")
    previous = set()
    for step in steps:
        require(fields_are(step, ("id", "tool", "arguments"), ("when", "each", "schema_sha256", "response", "on_error")),
                "步骤定义无效")
        require(valid_name(step["id"]) and step["id"] not in previous, "步骤 ID 无效或重复")
        external = external_tool(step["tool"])
        require(external or isinstance(step["tool"], str) and step["tool"] in MOCON_TOOLS, "能力 ID 无效")
        require(valid_digest(step.get("schema_sha256")) if external else "schema_sha256" not in step,
                "只有外部 MCP 能力需要固定 schema_sha256")
        require("response" not in step or external and step["response"] == "text", "只有外部 MCP 能力可以选择 text 返回")
        require("on_error" not in step or external and step["on_error"] == "continue",
                "失败后继续只适用于只读 MCP 步骤")
        if "when" in step:
            check_condition(step["when"], inputs, previous)
        if "each" in step:
            require(isinstance(step["each"], dict) and step["each"].keys() == {"$step"},
                    "逐项执行需要引用前序列表")
            check_expression(step["each"], inputs, previous)
        require(isinstance(step["arguments"], dict) and all(
            re.fullmatch(r"[A-Za-z_][A-Za-z0-9_-]{0,79}", name) if external else valid_name(name)
            for name in step["arguments"]), "工具参数须由具名字段组成")
        check_expression(step["arguments"], inputs, previous, "each" in step)
        previous.add(step["id"])
    if "write_step" in package:
        last = steps[-1]
        require(package["write_step"] == last["id"] and external_tool(last["tool"])
                and "each" not in last and "on_error" not in last,
                "写入步骤须为最后一项独立的 MCP 调用，其失败须结束流程")
    check_expression(package["result"], inputs, previous)
    return package


def resolve(value, inputs, outputs, item=None):
    if isinstance(value, list):
        return [resolve(child, inputs, outputs, item) for child in value]
    if not isinstance(value, dict):
        return value
    if "$input" in value:
        return inputs[value["$input"]]
    if "$step" in value:
        result = step_value(value["$step"], outputs)
    elif "$item" in value:
        result = path_value(item, value["$item"])
    elif "$coalesce" in value:
        for choice in value["$coalesce"]:
            result = step_value(choice["$step"], outputs)
            if result is not MISSING and result is not None:
                return result
        return None
    else:
        return {key: resolve(child, inputs, outputs, item) for key, child in value.items()}
    require(result is not MISSING, "工具结果缺少预制流程所需字段")
    return result


def path_value(current, path):
    for part in path:
        if isinstance(current, dict) and isinstance(part, str) and part in current:
            current = current[part]
        elif isinstance(current, list) and type(part) is int and 0 <= part < len(current):
            current = current[part]
        else:
            return MISSING
    return current


def step_value(selector, outputs):
    step_id, *path = selector
    return path_value(outputs[step_id], path)


def condition_matches(condition, inputs, outputs):
    if "equals" in condition:
        left, right = (resolve(value, inputs, outputs) for value in condition["equals"])
        require(condition_scalar(left) and condition_scalar(right), "相等条件只比较字符串、整数、布尔值或 null")
        return type(left) is type(right) and left == right
    result = step_value(condition["present"]["$step"], outputs)
    return result is not MISSING and result is not None


def validate_inputs(package, inputs, allowed):
    validate(package)
    require(isinstance(inputs, dict) and inputs.keys() == package["inputs"].keys(), "请提供全部声明的输入")
    for name, spec in package["inputs"].items():
        check_input_value(name, inputs[name], spec)
    require({step["tool"] for step in package["steps"]} <= allowed, "本机没有绑定此流程需要的能力")


def tool_outcome(reply, continue_on_error):
    if isinstance(reply, McpToolRejected):
        if not continue_on_error:
            raise reply
        return {"ok": False, "error": "tool_rejected"}
    return {"ok": True, "value": reply} if continue_on_error else reply


def steps(package, inputs):
    outputs = {}
    for step in package["steps"]:
        if "when" in step and not condition_matches(step["when"], inputs, outputs):
            outputs[step["id"]] = None
            continue
        tool, response = step["tool"], step.get("response")
        continue_on_error = step.get("on_error") == "continue"
        if "each" in step:
            items = resolve(step["each"], inputs, outputs)
            require(isinstance(items, list) and len(items) <= MAX_ITEMS, "逐项执行需要不超过 10 项的列表")
            results = []
            for item in items:
                reply = yield tool, resolve(step["arguments"], inputs, outputs, item), response
                results.append(tool_outcome(reply, continue_on_error))
            outputs[step["id"]] = results
        else:
            reply = yield tool, resolve(step["arguments"], inputs, outputs), response
            outputs[step["id"]] = tool_outcome(reply, continue_on_error)
    return resolve(package["result"], inputs, outputs)


def run(package, inputs, call, allowed):
    validate_inputs(package, inputs, allowed)
    plan = steps(package, inputs)
    reply = None
    while True:
        try:
            request = plan.send(reply)
        except StopIteration as done:
            return done.value
        try:
            reply = call(*request)
        except McpToolRejected as error:
            reply = error


def check_mocon_arguments(tool, arguments):
    if tool == "mocon.library.search":
        require(arguments.keys() == {"keyword", "limit"}, "资料搜索参数须为 keyword 和 limit")
        check_input_value("keyword", arguments["keyword"], {"type": "string", "maxLength": 120})
        check_input_value("limit", arguments["limit"], {"type": "integer", "minimum": 1, "maximum": 10})
    elif tool == "mocon.library.source":
        require(arguments.keys() == {"citation"} and isinstance(arguments["citation"], str)
                and re.fullmatch(r"mocon-library:[1-9][0-9]*/[1-9][0-9]*/[1-9][0-9]*", arguments["citation"]),
                "原文回查需要资料库引用")
    else:
        raise ValueError("未绑定的 Mocon 能力")


def mocon_call(connection, token, tool, arguments):
    check_mocon_arguments(tool, arguments)
    if tool == "mocon.library.search":
        method, path, body = "POST", "/v1/library/search", json.dumps(arguments).encode()
    else:
        method, path, body = "GET", "/v1/library/source?" + urlencode({"ref": arguments["citation"]}), None
    result = edge_json(connection, token, method, path, body)
    return {**result, "citation": arguments["citation"]} if method == "GET" else result


def edge_json(connection, token, method, path, body, sha256=None, *, content_type="application/json"):
    headers = {"Authorization": f"Bearer {token}", "Content-Type": content_type}
    if sha256:
        headers["X-Mocon-Package-Sha256"] = sha256
    connection.request(method, path, body, headers)
    with connection.getresponse() as response:
        raw = response.read(MAX_RESPONSE + 1)
        require(len(raw) <= MAX_RESPONSE, "工具响应超过 128 KiB")
        if not 200 <= response.status < 300:
            raise ValueError(f"Mocon 返回 HTTP {response.status}: {raw.decode('utf-8', 'replace')}")
    return json.loads(raw)


def install_package(connection, token, package, raw, sha256):
    path = f"/v1/prepared/{package['id']}/{package['version']}"
    return edge_json(connection, token, "PUT", path, raw, sha256)


def same_json(left, right):
    return json.dumps(left, sort_keys=True, allow_nan=False) == json.dumps(right, sort_keys=True, allow_nan=False)


def replay(package, cases):
    require(isinstance(cases, list) and cases, "回放文件需要至少一个用例")
    allowed = {step["tool"] for step in package["steps"]}
    for case in cases:
        if "command" in case:
            require(same_json(command_inputs(package, case["command"]), case["inputs"]),
                    f"{case['name']} 的命令参数与已核验样本不同")
        calls = iter(case["calls"])

        def recorded_call(tool, arguments, response):
            if tool in MOCON_TOOLS:
                check_mocon_arguments(tool, arguments)
            expected = next(calls, None)
            mismatch = f"{case['name']} 的调用与已核验样本不同"
            require(expected and expected["tool"] == tool and same_json(expected["arguments"], arguments), mismatch)
            expected_response = expected.get("response")
            require(expected_response in (None, "text"), "回放响应模式无效")
            if expected_response != response:
                raise ValueError(f"{mismatch}（response 应为 {expected_response or 'JSON'}，实际为 {response or 'JSON'}）")
            if "error" in expected:
                require(external_tool(tool) and expected["error"] == "tool_rejected" and "returns" not in expected,
                        "失败回放须记录真实的 MCP 工具拒绝")
                raise McpToolRejected("MCP 能力调用失败")
            require(response != "text" or isinstance(expected["returns"], str), f"{case['name']} 的文本回放须返回字符串")
            return expected["returns"]

        actual = run(package, case["inputs"], recorded_call, allowed)
        require(next(calls, None) is None and same_json(actual, case["result"]), f"{case['name']} 的结果与已核验样本不同")
    return {"passed": len(cases)}


def result_text(value, limit=120 * 1024):
    parts = []
    for part in json.JSONEncoder(ensure_ascii=False, allow_nan=False, separators=(",", ":")).iterencode(value):
        limit -= len(part.encode())
        require(limit >= 0, "预制流程返回结果过大")
        parts.append(part)
    return "".join(parts)


def contract_digest(tool):
    canonical = json.dumps(tool, ensure_ascii=False, allow_nan=False, sort_keys=True, separators=(",", ":")).encode()
    require(len(canonical) <= MAX_PACKAGE, "MCP 工具契约超过 64 KiB")
    return hashlib.sha256(canonical).hexdigest()


def check_mcp_access(tool, write):
    hints = tool.get("annotations", {})
    require(isinstance(hints, dict), "MCP 工具注解须为对象")
    if write:
        require(hints.get("readOnlyHint") is False and hints.get("idempotentHint") is True
                and hints.get("destructiveHint") is False and hints.get("openWorldHint") is False,
                "写入工具须声明本地、非破坏性且幂等")
    else:
        require(hints.get("readOnlyHint") is not False and hints.get("destructiveHint") is not True,
                "MCP 工具声明与本地只读绑定冲突")


def env_name(name):
    return isinstance(name, str) and re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", name)


def mcp_endpoint(url, purpose="MCP"):
    require(isinstance(url, str) and 0 < len(url) <= 4096 and all(33 <= ord(ch) <= 126 for ch in url),
            f"{purpose} URL 无效")
    endpoint = urlsplit(url)
    require(endpoint.hostname and endpoint.username is None and not endpoint.fragment
            and endpoint.port != 0 and (endpoint.scheme == "https" or endpoint.scheme == "http"
                                       and endpoint.hostname in ("127.0.0.1", "::1", "localhost")),
            f"{purpose} URL 需要 HTTPS 或本机回环 HTTP，且不含内嵌凭据和片段")
    return endpoint


@contextmanager
def bounded_http_connection(endpoint, timeout):
    connect = http.client.HTTPSConnection if endpoint.scheme == "https" else http.client.HTTPConnection
    connection = connect(endpoint.hostname, endpoint.port, timeout=timeout)
    try:
        connection.connect()
        sock = connection.sock

        def stop():
            try:
                sock.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass

        timer = threading.Timer(timeout, stop)
        timer.start()
        try:
            yield connection
        finally:
            timer.cancel()
    finally:
        connection.close()


def http_get(endpoint, path, limit, purpose):
    with bounded_http_connection(endpoint, 12) as connection:
        connection.request("GET", path, headers={"Accept": "application/json", "User-Agent": "mocon-prepared/1.0"})
        with connection.getresponse() as response:
            limited = response.status == 429 or (
                response.status == 403 and response.getheader("X-RateLimit-Remaining") == "0")
            require(not limited, f"{purpose}触发服务端速率限制（HTTP {response.status}）")
            require(response.status == 200, f"{purpose}返回 HTTP {response.status}")
            raw = response.read(limit + 1)
    require(len(raw) <= limit, f"{purpose}超过 {limit // 1024} KiB")
    return raw


def catalog_packages(source, requests, index_pin=None, *, read_local=None):
    require(1 <= len(requests) <= MAX_BUNDLE_PACKAGES, "目录下载需要 1–32 个流程包")
    require(all(valid_name(name) and valid_version(version) for name, version, _ in requests),
            "下载需要有效的包 ID 和明确版本")
    require(source.strip(), "目录地址或本机路径不能为空")
    require((index_pin is None or valid_digest(index_pin)) and all(
        pin is None or valid_digest(pin) for _, _, pin in requests), "SHA-256 摘要无效")
    if read_local is not None:
        endpoint = None
        raw_index = read_local("index.json", MAX_CATALOG)
    elif "://" in source:
        endpoint = mcp_endpoint(source, "目录")
        index = endpoint.path or "/"
        if index.endswith("/"):
            index += "index.json"
        raw_index = http_get(endpoint, index + ("?" + endpoint.query if endpoint.query else ""), MAX_CATALOG, "目录下载")
    else:
        endpoint = None
        index_file = Path(source)
        if index_file.is_dir():
            index_file /= "index.json"
        index_file = index_file.resolve(strict=True)
        require(index_file.is_file(), "目录索引须为普通文件")
        with index_file.open("rb") as file:
            raw_index = file.read(MAX_CATALOG + 1)
        require(len(raw_index) <= MAX_CATALOG, "目录超过 2 MiB")
    require(index_pin is None or hashlib.sha256(raw_index).hexdigest() == index_pin.lower(), "目录 SHA-256 不符")
    catalog = decode_json(raw_index)
    require(isinstance(catalog, dict) and type(catalog.get("format")) is int and catalog["format"] == 1
            and isinstance(catalog.get("packages"), list), "需要格式 1 的预制流程目录")
    selected = []
    # ponytail: scan the bounded index for each selected release. Index by ID and version if catalogs grow.
    for name, version, package_pin in requests:
        filename = f"{name}-{version}.json"
        relative = f"packages/{filename}"
        matches = [item for item in catalog["packages"] if isinstance(item, dict)
                   and item.get("id") == name and item.get("version") == version]
        require(len(matches) == 1, "目录中需要唯一匹配该 ID 和版本的流程包")
        entry = matches[0]
        require(entry.get("path") == relative and valid_digest(entry.get("sha256")), "目录中的包路径或摘要无效")
        digest = entry["sha256"].lower()
        require(package_pin is None or package_pin.lower() == digest, "包 SHA-256 与指定摘要不符")
        selected.append((name, version, digest, filename, relative))

    packages = []
    for name, version, digest, filename, relative in selected:
        if read_local is not None:
            raw = read_local(relative, MAX_PACKAGE)
        elif endpoint is None:
            package_file = (index_file.parent / relative).resolve(strict=True)
            require(package_file.is_relative_to(index_file.parent) and package_file.is_file(), "流程包须为目录内的普通文件")
            with package_file.open("rb") as file:
                raw = file.read(MAX_PACKAGE + 1)
            require(len(raw) <= MAX_PACKAGE, "流程包超过 64 KiB")
        else:
            raw = http_get(endpoint, index.rsplit("/", 1)[0] + "/" + relative, MAX_PACKAGE, "目录下载")
        require(hashlib.sha256(raw).hexdigest() == digest, "流程包 SHA-256 与目录不符")
        package = validate(decode_json(raw))
        require(package["id"] == name and package["version"] == version, "流程包 ID 或版本与目录不符")
        packages.append((package, raw, digest, filename))
    return packages


def catalog_package(source, name, version, index_pin=None, package_pin=None):
    package, = catalog_packages(source, [(name, version, package_pin)], index_pin)
    return package


def fetch_package(args):
    token = os.environ.get("MOCON_EDGE_TOKEN") if args.install else None
    require(not args.install or token and 1 <= args.port <= 65535, "安装需要本机 Edge 的端口和 MOCON_EDGE_TOKEN")
    package, raw, digest, filename = catalog_package(args.catalog, args.package, args.version,
                                                      args.catalog_sha256, args.sha256)
    directory = args.output or Path.cwd()
    directory.mkdir(parents=True, exist_ok=True)
    destination = directory / filename
    require(not destination.is_symlink(), "包下载路径须为普通文件")
    try:
        file = destination.open("xb")
    except FileExistsError:
        require(not destination.is_symlink() and destination.is_file(), "包下载路径须为普通文件")
        with destination.open("rb") as file:
            require(file.read(MAX_PACKAGE + 1) == raw, "下载目标已存在且内容不同，请更换目录或版本")
    else:
        try:
            with file:
                file.write(raw)
        except OSError:
            destination.unlink(missing_ok=True)
            raise
    result = {"id": package["id"], "version": package["version"], "sha256": digest, "file": str(destination)}
    if args.install:
        connection = http.client.HTTPConnection("127.0.0.1", args.port, timeout=12)
        try:
            install_package(connection, token, package, raw, digest)
        finally:
            connection.close()
        result["installed"] = True
    return result


def local_bindings(path):
    return parse_bindings(read_json(path))


def parse_bindings(document):
    require(fields_are(document, ("version", "bindings")) and type(document["version"]) is int
            and document["version"] == 1 and isinstance(document["bindings"], dict), "本地 MCP 绑定格式无效")
    bindings = {}
    for capability, entry in document["bindings"].items():
        require(external_tool(capability) and isinstance(entry, dict), "本地 MCP 绑定字段无效")
        tool = entry.get("tool")
        require(isinstance(tool, str) and 0 < len(tool) <= 128 and single_line(tool), "MCP 工具名称无效")
        launch, write = binding_launch(entry)
        bindings[capability] = launch, tool, write
    return bindings


def binding_launch(entry):
    if "url" in entry:
        require(fields_are(entry, ("url", "read_only"), ("tool", "bearer_token_env"))
                and entry["read_only"] is True
                and ("bearer_token_env" not in entry or env_name(entry["bearer_token_env"])),
                "HTTP MCP 需要只读绑定，凭据可从环境变量读取")
        return ("http", mcp_endpoint(entry["url"]), entry.get("bearer_token_env")), False

    require(fields_are(entry, ("program",), ("tool", "args", "cwd", "env", "read_only", "allow_idempotent_write")),
            "本地 MCP 绑定字段无效")
    write = entry.get("allow_idempotent_write") is True and "read_only" not in entry
    require(write or entry.get("read_only") is True and "allow_idempotent_write" not in entry,
            "本地 MCP 绑定需要明确授权只读或幂等写入")
    program = entry["program"]
    args, names, cwd = entry.get("args", []), entry.get("env", []), entry.get("cwd")
    require(isinstance(program, str) and "\0" not in program and Path(program).is_absolute(),
            "本地 MCP 程序需要绝对路径")
    require("cwd" not in entry or isinstance(cwd, str) and "\0" not in cwd and Path(cwd).is_absolute(),
            "本地 MCP 工作目录需要绝对路径")
    require(isinstance(args, list) and all(isinstance(arg, str) and "\0" not in arg for arg in args)
            and isinstance(names, list) and all(map(env_name, names)), "本地 MCP 命令行或环境变量无效")
    return (program, tuple(args), tuple(sorted(set(names))), cwd), write


def mcp_result(reply, request_id, method):
    require(isinstance(reply, dict) and reply.get("jsonrpc") == "2.0"
            and type(reply.get("id")) is int and reply["id"] == request_id, "MCP 响应标识不匹配")
    require("error" not in reply and isinstance(reply.get("result"), dict), f"外部 MCP 请求失败 ({method})")
    return reply["result"]


def tool_contract(tool):
    name = tool["name"]
    schema = tool.get("inputSchema")
    require(isinstance(schema, dict) and schema.get("type") == "object", f"MCP 工具 {name} 缺少对象参数契约")
    description = tool.get("description")
    return {"name": name, "inputSchema": schema, "description": description if isinstance(description, str) else name,
            **{key: tool[key] for key in ("outputSchema", "annotations") if key in tool}}


class McpPeer:
    protocol = None
    capabilities = None

    async def initialize(self, client_capabilities=None):
        reply = await self.request("initialize", {
            "protocolVersion": MCP_PROTOCOLS[0], "capabilities": client_capabilities or {},
            "clientInfo": {"name": "mocon-prepared", "version": "1.0"},
        })
        capabilities = reply.get("capabilities")
        require(reply.get("protocolVersion") in MCP_PROTOCOLS and isinstance(capabilities, dict), "MCP 服务版本或能力声明不兼容")
        self.protocol = reply["protocolVersion"]
        await self.send({"method": "notifications/initialized", "params": {}})
        self.capabilities = capabilities
        return capabilities

    async def entries(self, method, field):
        cursors, query = set(), {}
        for _ in range(8):
            listing = await self.request(method, query)
            require(isinstance(listing.get(field), list), f"MCP 目录无效 ({method})")
            for entry in listing[field]:
                yield entry
            cursor = listing.get("nextCursor")
            if cursor is None:
                return
            require(isinstance(cursor, str) and cursor and cursor not in cursors, f"MCP 目录分页无效 ({method})")
            cursors.add(cursor)
            query = {"cursor": cursor}
        raise ValueError(f"MCP 目录超过八页 ({method})")

    async def tool_entries(self):
        capabilities = self.capabilities if self.capabilities is not None else await self.initialize()
        require(isinstance(capabilities.get("tools"), dict), "MCP 服务未声明工具能力")
        async for tool in self.entries("tools/list", "tools"):
            yield tool

    async def contracts(self, names):
        contracts = {}
        async for tool in self.tool_entries():
            name = tool.get("name") if isinstance(tool, dict) else None
            if not isinstance(name, str) or name not in names:
                continue
            require(name not in contracts, f"MCP 工具 {name} 重复")
            contracts[name] = tool_contract(tool)
        require(contracts.keys() == names, "MCP 服务未提供已选工具")
        return contracts

    async def call(self, tool, arguments, response=None):
        schema = tool["inputSchema"]
        properties = schema.get("properties", {})
        required = schema.get("required", [])
        require(isinstance(properties, dict) and isinstance(required, list)
                and all(isinstance(field, str) for field in required)
                and set(required) <= arguments.keys() <= properties.keys(), "预制参数与 MCP 工具字段契约不符")
        reply = await self.request("tools/call", {"name": tool["name"], "arguments": arguments})
        if reply.get("isError") is True:
            raise McpToolRejected("MCP 能力调用失败")
        if response == "text":
            content = reply.get("content")
            require(isinstance(content, list) and content and all(isinstance(item, dict) and item.get("type") == "text"
                    and isinstance(item.get("text"), str) for item in content), "MCP text 返回须包含纯文本内容块")
            text = "\n".join(item["text"] for item in content)
            require(len(text.encode()) <= 48 * 1024, "MCP 工具文本超过 48 KiB")
            return text
        if isinstance(reply.get("structuredContent"), dict):
            return reply["structuredContent"]
        content = reply.get("content")
        require(isinstance(content, list), "MCP 工具未返回结构化对象或 JSON 文本")
        text = "\n".join(item["text"].strip() for item in content if isinstance(item, dict)
                         and item.get("type") == "text" and isinstance(item.get("text"), str) and item["text"].strip())
        require(0 < len(text.encode()) <= 48 * 1024, "MCP 工具文本为空或超过 48 KiB")
        return decode_json(text)


class StdioPeer(McpPeer):
    def __init__(self, process):
        self.process = process
        self.request_id = 0

    async def send(self, frame):
        packet = result_text({"jsonrpc": "2.0", **frame}, MAX_PACKAGE).encode()
        self.process.stdin.write(packet + b"\n")
        await self.process.stdin.drain()

    async def request(self, method, params):
        self.request_id += 1
        request_id = self.request_id
        await self.send({"id": request_id, "method": method, "params": params})
        remaining = MAX_RESPONSE
        while True:
            line = await self.process.stdout.readline()
            remaining -= len(line)
            require(remaining >= 0 and line.endswith(b"\n"), "MCP 输出不完整或超过 128 KiB")
            reply = decode_json(line)
            require(isinstance(reply, dict) and reply.get("jsonrpc") == "2.0", "MCP 输出须为逐行 JSON-RPC")
            if isinstance(reply.get("method"), str):
                if "id" in reply:
                    require(type(reply["id"]) in (int, str), "MCP 回调标识无效")
                    feedback = {"result": {}} if reply["method"] == "ping" else {
                        "error": {"code": -32601, "message": "Client callback unavailable"},
                    }
                    await self.send({"id": reply["id"], **feedback})
                continue
            return mcp_result(reply, request_id, method)


def read_http_mcp(response):
    media_type = response.headers.get_content_type()
    if media_type == "application/json":
        body = response.read(MAX_RESPONSE + 1)
        require(len(body) <= MAX_RESPONSE, "MCP HTTP 输出超过 128 KiB")
        return decode_json(body)
    require(media_type == "text/event-stream", "MCP HTTP 响应类型无效")
    remaining, data = MAX_RESPONSE, []
    while True:
        line = response.readline(remaining + 1)
        remaining -= len(line)
        require(line and remaining >= 0, "MCP 事件流缺少响应或超过 128 KiB")
        line = line.rstrip(b"\r\n")
        if line.startswith(b"data:"):
            data.append(line[5:].removeprefix(b" "))
        elif not line and data:
            reply = decode_json(b"\n".join(data))
            require(isinstance(reply, dict) and reply.get("jsonrpc") == "2.0", "MCP 事件须为 JSON-RPC")
            require(not (reply.get("method") and "id" in reply), "预制 HTTP MCP 不支持服务器回调")
            if "id" in reply:
                return reply
            data.clear()


class HttpPeer(McpPeer):
    def __init__(self, endpoint, bearer_env):
        self.endpoint = endpoint
        self.request_id = 0
        self.session = None
        self.headers = {"Content-Type": "application/json", "Accept": "application/json, text/event-stream"}
        if bearer_env is not None:
            value = os.environ.get(bearer_env, "")
            require(0 < len(value) <= 8192 and all(33 <= ord(ch) <= 126 for ch in value),
                    f"MCP 凭据环境变量缺失或无效：{bearer_env}")
            self.headers["Authorization"] = "Bearer " + value

    def exchange(self, frame, timeout=8):
        endpoint = self.endpoint
        target = (endpoint.path or "/") + ("?" + endpoint.query if endpoint.query else "")
        headers = self.headers.copy()
        if self.session is not None:
            headers["Mcp-Session-Id"] = self.session
        if self.protocol is not None:
            headers["MCP-Protocol-Version"] = self.protocol
        with bounded_http_connection(endpoint, timeout) as connection:
            if frame is None:
                connection.request("DELETE", target, headers=headers)
            else:
                body = result_text({"jsonrpc": "2.0", **frame}, MAX_PACKAGE).encode()
                connection.request("POST", target, body, headers)
            with connection.getresponse() as response:
                if frame is None:
                    return
                if response.status == 404 and self.session is not None and frame["method"] != "initialize":
                    raise McpSessionExpired("MCP HTTP 会话已失效（状态码 404）")
                require(200 <= response.status < 300, f"MCP HTTP 请求失败（状态码 {response.status}）")
                if frame["method"] == "initialize":
                    session = response.getheader("Mcp-Session-Id")
                    require(session is None or 1 <= len(session) <= 256
                            and all(33 <= ord(ch) <= 126 for ch in session), "MCP 会话标识无效")
                    self.session = session
                if "id" in frame:
                    return read_http_mcp(response)

    async def transmit(self, frame):
        try:
            return await asyncio.to_thread(self.exchange, frame)
        except McpSessionExpired:
            self.session = self.protocol = self.capabilities = None
            raise

    async def send(self, frame):
        await self.transmit(frame)

    async def request(self, method, params):
        self.request_id += 1
        reply = await self.transmit({"id": self.request_id, "method": method, "params": params})
        return mcp_result(reply, self.request_id, method)

    async def close(self):
        if self.session is not None:
            try:
                await asyncio.to_thread(self.exchange, None, 1)
            except (OSError, http.client.HTTPException):
                pass


@asynccontextmanager
async def open_peer(launch, directory):
    program, args, names = launch
    program = Path(program).resolve(strict=True)
    require(program.is_file() and (os.name != "nt" or program.suffix.lower() == ".exe"), "本地 MCP 程序无效")
    env = {name: os.environ[name] for name in ("PATH", "SystemRoot", "WINDIR") if name in os.environ}
    for name in names:
        require(name in os.environ, f"本地 MCP 程序需要环境变量 {name}")
        env[name] = os.environ[name]
    process = await asyncio.create_subprocess_exec(
        str(program), *args, cwd=directory, env=env, limit=MAX_RESPONSE,
        stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.DEVNULL,
        creationflags=subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0,
    )

    async def finish():
        # Drain past the pipe high-water mark before waiting for process exit.
        while await process.stdout.read(8192):
            pass
        await process.wait()

    try:
        yield StdioPeer(process)
    finally:
        process.stdin.close()
        try:
            await asyncio.wait_for(finish(), 0.5)
        except asyncio.TimeoutError:
            if process.returncode is None:
                try:
                    process.kill()
                except ProcessLookupError:
                    pass
            await asyncio.wait_for(finish(), 1)


@asynccontextmanager
async def open_bound_peer(launch, directory):
    if launch[0] == "http":
        peer = HttpPeer(*launch[1:])
        try:
            yield peer
        finally:
            await peer.close()
    else:
        program, args, names, cwd = launch
        async with open_peer((program, args, names), Path(cwd) if cwd is not None else directory) as peer:
            yield peer


async def discover_local(stack, bindings, directory, ids, http_peers=None):
    require(ids <= bindings.keys(), "本机没有绑定此流程需要的能力")
    grouped = {}
    for capability in sorted(ids):
        launch, tool, _ = bindings[capability]
        grouped.setdefault(launch, set()).add(tool)
    peers = {}
    for launch, names in grouped.items():
        if http_peers is not None and launch[0] == "http":
            peer = http_peers.get(launch)
            if peer is None:
                peer = http_peers[launch] = HttpPeer(*launch[1:])
            try:
                contracts = await peer.contracts(names)
            except McpSessionExpired:
                # Discovery is the only operation retried. A dispatched tool call can have an unknown outcome.
                contracts = await peer.contracts(names)
            if peer.session is None:
                del http_peers[launch]
        else:
            peer = await stack.enter_async_context(open_bound_peer(launch, directory))
            contracts = await peer.contracts(names)
        peers[launch] = peer, contracts
    tools = {}
    for capability in ids:
        launch, name, write = bindings[capability]
        peer, contracts = peers[launch]
        tool = contracts[name]
        check_mcp_access(tool, write)
        tools[capability] = peer, tool
    return tools


async def portable_contracts(bindings, directory, capabilities):
    async with AsyncExitStack() as stack:
        tools = await discover_local(stack, bindings, directory, capabilities)
        return {name: {"capability": name, "schema_sha256": contract_digest(tool), "tool": tool}
                for name, (_, tool) in tools.items()}


async def portable_run(package, inputs, bindings, directory, http_peers=None):
    validate_inputs(package, inputs, bindings.keys())
    for step in package["steps"]:
        require(bindings[step["tool"]][2] == (package.get("write_step") == step["id"]),
                "流程声明的写入步骤与本机授权不一致")
    async with AsyncExitStack() as stack:
        tools = await discover_local(stack, bindings, directory, {step["tool"] for step in package["steps"]}, http_peers)
        digests = {name: contract_digest(tool) for name, (_, tool) in tools.items()}
        for step in package["steps"]:
            require(digests[step["tool"]] == step["schema_sha256"].lower(),
                    "外部 MCP 工具契约已变更，请重新核对后发布新版本")
        plan = steps(package, inputs)
        reply = None
        while True:
            try:
                name, arguments, response = plan.send(reply)
            except StopIteration as done:
                return done.value
            peer, tool = tools[name]
            try:
                reply = await peer.call(tool, arguments, response)
            except McpToolRejected as error:
                reply = error


def wait_local(job, timeout=20):
    try:
        return asyncio.run(asyncio.wait_for(job, timeout))
    except asyncio.TimeoutError as error:
        raise ValueError("本地 MCP 请求超时") from error


@contextmanager
def stdio_http_sessions():
    # ponytail: reuse HTTP peers through the sequential stdio server. Local MCP subprocesses use a fresh event loop per call.
    sessions = {}
    try:
        yield sessions
    finally:
        async def close():
            await asyncio.gather(*(peer.close() for group in sessions.values() for peer in group.values()))

        if any(sessions.values()):
            asyncio.run(close())


CLOCK_NUMERALS = "零一二三四五六七八九"
CLOCK_DIGITS = "0-9" + CLOCK_NUMERALS + "两十"
CLOCK_MENTION = re.compile(
    rf"(?<![A-Za-z{CLOCK_DIGITS}\-+:：])"
    rf"(?:(上午|早上|中午|下午|晚上|今早|今晚)\s*)?([{CLOCK_DIGITS}]+)\s*"
    rf"([:：点])\s*(半|[{CLOCK_DIGITS}]+)?分?"
)


def clock_number(text):
    if text.isascii() and text.isdecimal():
        return int(text)
    text = text.replace("两", "二")
    tens, marker, units = text.partition("十")
    if marker:
        return 10 * (CLOCK_NUMERALS.index(tens) if tens else 1) + (CLOCK_NUMERALS.index(units) if units else 0)
    if len(text) == 2 and text.startswith("零"):
        return CLOCK_NUMERALS.index(text[1])
    return CLOCK_NUMERALS.index(text)


def parse_clock_text(text):
    require(isinstance(text, str) and 0 < len(text) <= 512, "请提供用户原话中的一个时刻")
    text = " ".join(text.split())
    require(text.isprintable(), "时刻文本含有无效字符")
    matches = list(CLOCK_MENTION.finditer(text))
    require(len(matches) == 1, "请只传入一个明确时刻，例如晚上十一点五十五或 23:55")
    match = matches[0]
    period, hour_text, separator, minute_text = match.groups()
    period = {"今早": "早上", "今晚": "晚上"}.get(period, period)
    suffix = text[match.end():].lstrip()
    require(not suffix.startswith((":", "：", "钟", "秒", "刻", "过", "几", "多", "左右"))
            and not re.match(r"(?:\.[0-9]|(?:am|pm)\b)", suffix, re.I), "请提供精确到分钟、无歧义的时刻")
    require(separator == "点" or minute_text not in (None, "半"), "请明确时刻的分钟")
    require(len(hour_text) <= (2 if hour_text.isascii() else 3)
            and (minute_text is None or len(minute_text) <= (2 if minute_text.isascii() else 3)), "时刻中的数字无效")
    hour = clock_number(hour_text)
    minute = 30 if minute_text == "半" else clock_number(minute_text) if minute_text else 0
    require(period is not None or separator != "点" or hour not in range(1, 13), "请说明上午或下午")
    if (period in ("下午", "晚上") and 1 <= hour <= 11) or (period == "中午" and 1 <= hour <= 2):
        hour += 12
    require(hour in {None: range(24), "上午": range(12), "早上": range(12), "中午": range(11, 15),
                     "下午": range(12, 18), "晚上": range(18, 24)}[period] and 0 <= minute < 60, "时刻或时段无效")
    return f"{hour:02d}:{minute:02d}"


def stdio_tool(package, properties, *, clock_input=None):
    if clock_input is not None:
        require(valid_name(clock_input) and "write_step" not in package and clock_input in properties
                and properties[clock_input]["type"] == "string" and properties[clock_input].get("maxLength", 120) >= 5,
                "clock_input 须为接收 HH:MM 的只读输入")
        properties = {**properties, clock_input: {"type": "string", "maxLength": 512,
                      "description": "Copy the time expression verbatim from the user. The tool converts it. Example: 下午三点半 or 15:30."}}
    return {
        "name": package["id"].replace("-", "_"),
        "description": package["description"],
        "inputSchema": {
            "type": "object", "properties": properties, "required": list(properties),
            "additionalProperties": False,
        },
        "annotations": ({"readOnlyHint": False, "idempotentHint": True, "destructiveHint": False,
                         "openWorldHint": False} if "write_step" in package else {"readOnlyHint": True}),
    }


def stdio(package, execute, allowed=MOCON_TOOLS, *, fixed_inputs=None, clock_input=None):
    require(allowed is None or {step["tool"] for step in package["steps"]} <= allowed,
            "本机没有绑定此流程需要的能力")
    bound = fixed_inputs or {}
    properties = {name: spec for name, spec in package["inputs"].items() if name not in bound}
    require("write_step" not in package or (fixed_inputs is not None and not properties), "MCP 写入需要调用方固定全部输入")
    tool = stdio_tool(package, properties, clock_input=clock_input)

    def call(_, arguments):
        require(isinstance(arguments, dict) and arguments.keys() == properties.keys(),
                "MCP 只接收当前工具声明的输入字段，调用方已固定的值不可重填")
        values = bound | arguments
        if clock_input is not None:
            values[clock_input] = parse_clock_text(values[clock_input])
        return execute(values)

    serve_stdio(package["id"], package["version"], {tool["name"]: tool}, call)


def stdio_bundle(manifest, sha256):
    require(valid_digest(sha256), "MCP 安装目录需要固定清单的 SHA-256")
    bundle = read_json(manifest, sha256)
    require(fields_are(bundle, ("format", "packages")) and type(bundle["format"]) is int and bundle["format"] == 1
            and isinstance(bundle["packages"], list) and 2 <= len(bundle["packages"]) <= MAX_BUNDLE_PACKAGES,
            "MCP 安装清单需要 2–32 个只读流程包")
    root = manifest.parent.resolve()
    handlers, tools = {}, {}
    for entry in bundle["packages"]:
        require(fields_are(entry, ("id", "sha256"), ("clock_input",)) and valid_name(entry["id"]) and valid_digest(entry["sha256"]),
                "MCP 安装清单须包含有效的包 ID 和 SHA-256")
        folder = (root / entry["id"]).resolve(strict=True)
        package_path = (folder / "package.json").resolve(strict=True)
        bindings_path = (folder / "bindings.json").resolve(strict=True)
        require(all(path.is_relative_to(root) for path in (folder, package_path, bindings_path)), "流程及绑定须在安装目录内")
        package = validate(read_json(package_path, entry["sha256"]))
        require(package["id"] == entry["id"] and "write_step" not in package, "安装清单与只读流程包不符")
        bindings = local_bindings(bindings_path)
        require(all(step["tool"] in bindings and not bindings[step["tool"]][2] for step in package["steps"]),
                "安装目录需要本机只读 MCP 绑定")
        clock_input = entry.get("clock_input")
        tool = stdio_tool(package, package["inputs"], clock_input=clock_input)
        name = tool["name"]
        require(name not in tools, f"MCP 安装目录含同名工具：{name}")
        handlers[name] = package, bindings, folder, clock_input
        tools[name] = tool
    result_text({"tools": list(tools.values())}, 96 * 1024)

    with stdio_http_sessions() as sessions:
        def call(name, arguments):
            package, bindings, directory, clock_input = handlers[name]
            if clock_input is not None:
                require(isinstance(arguments, dict) and clock_input in arguments, "MCP 请求缺少时刻字段")
                arguments = {**arguments, clock_input: parse_clock_text(arguments[clock_input])}
            return wait_local(portable_run(package, arguments, bindings, directory, sessions.setdefault(name, {})))

        serve_stdio("mocon-prepared", "1.0.0", tools, call)


def serve_stdio(name, version, tools, call):
    while line := sys.stdin.buffer.readline(MAX_PACKAGE + 2):
        require(len(line) <= MAX_PACKAGE + 1 and line.endswith(b"\n"), "MCP 输入超过 64 KiB 或缺少换行")
        frame = decode_json(line)
        require(isinstance(frame, dict) and frame.get("jsonrpc") == "2.0", "MCP 消息无效")
        if "id" not in frame:
            continue
        method, params = frame.get("method"), frame.get("params", {})
        reply = {"jsonrpc": "2.0", "id": frame["id"]}
        try:
            require(isinstance(params, dict), "MCP 参数须为对象")
            if method == "initialize":
                requested = params.get("protocolVersion")
                reply["result"] = {
                    "protocolVersion": requested if requested in MCP_PROTOCOLS else MCP_PROTOCOLS[0],
                    "capabilities": {"tools": {}},
                    "serverInfo": {"name": name, "version": version},
                }
            elif method == "tools/list":
                reply["result"] = {"tools": list(tools.values())}
            elif method == "ping":
                reply["result"] = {}
            elif method == "tools/call":
                tool = params.get("name")
                require(isinstance(tool, str) and tool in tools, "工具名不在本机绑定中")
                result = call(tool, params.get("arguments", {}))
                text = result_text(result, MAX_RESPONSE // 3)
                reply["result"] = {"content": [{"type": "text", "text": text}]}
                if isinstance(result, dict):
                    reply["result"]["structuredContent"] = result
            else:
                reply["error"] = {"code": -32601, "message": "此 MCP 方法不可用"}
        except (OSError, ValueError, KeyError, IndexError, TypeError, http.client.HTTPException) as error:
            reply["result"] = {"isError": True, "content": [{"type": "text", "text": str(error)}]}
        sys.stdout.buffer.write(json.dumps(reply, ensure_ascii=False).encode() + b"\n")
        sys.stdout.buffer.flush()


def command_file(root, arguments, extensions):
    require(fields_are(arguments, ("file",)), "只读命令需要唯一的 file 参数")
    name = check_input_value("file", arguments["file"], {"type": "string", "maxLength": 500})
    parts = name.replace("\\", "/").split("/")
    require(":" not in name and all(part not in ("", ".", "..") for part in parts), "file 须为根目录内的相对路径")
    try:
        path = root.joinpath(*parts).resolve(strict=True)
    except OSError as error:
        raise ValueError("文件不可读或不存在") from error
    require(path.is_relative_to(root) and path.is_file() and path.suffix.lower() in extensions,
            "文件须在本机配置的根目录内并符合扩展名约束")
    return path


async def command_output(program, arguments):
    # Keep the program's working directory out of the document tree.
    async with open_peer((program, arguments, ()), Path(program).resolve(strict=True).parent) as peer:
        process = peer.process
        process.stdin.close()
        # ponytail: cap whole-document output at 32 KiB. Add a paged capability for larger documents.
        try:
            await process.stdout.readexactly(32 * 1024 + 1)
        except asyncio.IncompleteReadError as eof:
            require(await process.wait() == 0, "本地只读命令执行失败")
            return {"text": eof.partial.decode("utf-8")}
        raise ValueError("本地只读命令输出超过 32 KiB")


def cli_mcp(config):
    document = read_json(config)
    require(fields_are(document, ("version", "root", "tools"))
            and type(document["version"]) is int and document["version"] == 1
            and isinstance(document["root"], str) and document["root"].strip()
            and isinstance(document["tools"], dict) and document["tools"], "本机只读命令配置无效")
    root = (config.parent / document["root"]).resolve(strict=True)
    require(root.is_dir(), "本机只读命令的根路径须为目录")
    commands, schemas = {}, {}
    for name, tool in document["tools"].items():
        require(valid_name(name) and fields_are(tool, ("program", "arguments", "extensions", "description", "read_only"))
                and tool["read_only"] is True, "工具需要本机显式的只读命令配置")
        program, arguments, extensions = tool["program"], tool["arguments"], tool["extensions"]
        description = tool["description"]
        require(isinstance(program, str) and "\0" not in program and Path(program).is_absolute()
                and isinstance(arguments, list) and all(isinstance(a, str) and "\0" not in a for a in arguments)
                and arguments.count("{file}") == 1, "程序需要绝对路径，参数须有一个独立的 {file} 占位符")
        require(isinstance(extensions, list) and extensions
                and all(isinstance(ext, str) and re.fullmatch(r"\.[a-z0-9]+", ext) for ext in extensions)
                and isinstance(description, str) and description.strip(), "只读命令需要描述和允许的扩展名")
        commands[name] = program, arguments, frozenset(extensions)
        template = {"program": Path(program).stem.lower(), "arguments": arguments, "extensions": sorted(set(extensions))}
        schemas[name] = {"name": name, "description": description,
                         "inputSchema": {"type": "object", "additionalProperties": False, "required": ["file"],
                                         "properties": {"file": {"type": "string", "maxLength": 500,
                                                                "description": "Relative file path under the configured directory"}},
                                         "$comment": "Fixed command template SHA-256 " + contract_digest(template)},
                         "outputSchema": {"type": "object", "properties": {"text": {"type": "string"}}, "required": ["text"]},
                         "annotations": {"readOnlyHint": True, "destructiveHint": False, "openWorldHint": False}}

    def call(name, inputs):
        program, arguments, extensions = commands[name]
        path = command_file(root, inputs, extensions)
        expanded = [str(path) if arg == "{file}" else arg for arg in arguments]
        return wait_local(command_output(program, expanded))

    serve_stdio("mocon-local-read", "1.0.0", schemas, call)


def http_mcp_part(part, inputs, *, path=False):
    if not part.startswith("{"):
        return part
    value = inputs[part[1:-1]]
    text = ("true" if value else "false") if type(value) is bool else str(value)
    if path:
        require(text not in (".", "..") and not any(ch in text for ch in "/\\%"), "HTTP 路径输入须为单独一段")
    return quote(text, safe="")


def http_tool_routes(document):
    require(fields_are(document, ("version", "tools")) and type(document["version"]) is int
            and document["version"] == 1 and isinstance(document["tools"], dict) and document["tools"],
            "本机只读 HTTP 配置无效")
    routes, schemas = {}, {}
    for name, tool in document["tools"].items():
        require(valid_name(name) and fields_are(tool, ("url", "inputs", "description", "read_only"))
                and tool["read_only"] is True and isinstance(tool["description"], str) and tool["description"].strip(),
                "HTTP 工具需要明确的只读配置和说明")
        endpoint = mcp_endpoint(tool["url"], "只读 HTTP")
        require(not (set(endpoint.netloc) & {"{", "}"}), "HTTP 工具的主机需要固定地址")
        inputs = tool["inputs"]
        check_input_specs(inputs)
        path_parts = (endpoint.path or "/").split("/")
        query = [part.partition("=") for part in endpoint.query.split("&")] if endpoint.query else []
        require(all(key and sep and not (set(key) & {"{", "}"}) for key, sep, _ in query),
                "HTTP 查询需要固定参数名和等号")
        variables = set()
        for component in [*path_parts, *(value for _, _, value in query)]:
            if "{" in component or "}" in component:
                slot = re.fullmatch(r"\{(" + NAME + r")\}", component)
                require(slot is not None, "HTTP 输入须独占一个路径段或查询参数值")
                variables.add(slot[1])
        require(variables == inputs.keys(), "HTTP 输入字段须与模板占位符一致")
        routes[name] = endpoint, path_parts, query, inputs
        schemas[name] = {"name": name, "description": tool["description"],
                         "inputSchema": {"type": "object", "required": sorted(inputs), "properties": inputs,
                                         "additionalProperties": False,
                                         "$comment": "Fixed HTTP GET template SHA-256 " + contract_digest(tool["url"])},
                         "outputSchema": {"type": "object", "properties": {"data": {}}, "required": ["data"]},
                         "annotations": {"readOnlyHint": True, "destructiveHint": False, "openWorldHint": True}}
    return routes, schemas


def http_get_mcp(config):
    routes, schemas = http_tool_routes(read_json(config))

    def call(name, values):
        endpoint, parts, query, specs = routes[name]
        require(fields_are(values, specs), "HTTP 输入字段须与工具契约一致")
        inputs = {key: check_input_value(key, value, specs[key]) for key, value in values.items()}
        target = "/".join(http_mcp_part(part, inputs, path=True) for part in parts)
        if query:
            target += "?" + "&".join(f"{key}={http_mcp_part(part, inputs)}" for key, _, part in query)
        require(len(target) <= 4096, "HTTP 请求目标过长")
        return {"data": decode_json(http_get(endpoint, target, 32 * 1024, "只读 HTTP"))}

    serve_stdio("mocon-http-get", "1.0.0", schemas, call)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("mode", choices=("fetch", "verify", "run", "replay", "stdio", "stdio-bundle", "install", "run-installed", "stdio-installed",
                                      "contract", "cli-mcp", "http-get-mcp", "clock"))
    cli.add_argument("package", nargs="?", help="package file, ID for fetch, capability for contract, or read-only MCP config")
    cli.add_argument("--sha256", help="expected SHA-256 from the catalog")
    cli.add_argument("--catalog", help="trusted HTTPS URL or local catalog path for fetch (defaults to mocon.cc)")
    cli.add_argument("--version", help="exact version for fetch")
    cli.add_argument("--output", type=Path, help="output directory for fetch (defaults to current directory)")
    cli.add_argument("--catalog-sha256", help="optionally pin the entire catalog for fetch")
    cli.add_argument("--install", action="store_true", help="install the verified fetch into local Mocon Edge")
    values = cli.add_mutually_exclusive_group()
    values.add_argument("--input", action="append", default=[], metavar="NAME=VALUE",
                        help="pass an exact input, or bind it before exposing the tool over MCP")
    values.add_argument("--command", help="run a matching sentence or pin a confirmed write target")
    cli.add_argument("--typed-inputs", action="store_true", help="accepted for compatibility; MCP uses typed inputs by default")
    cli.add_argument("--clock-input", help="accept an explicit natural-language time in this portable MCP input")
    cli.add_argument("--cases", type=Path)
    cli.add_argument("--bindings", type=Path, help="trusted stdio or HTTP MCP bindings for run, stdio, or contract")
    cli.add_argument("--port", type=int, default=8790, help="local Mocon Edge port")
    args = cli.parse_args()
    try:
        require(args.clock_input is None or args.mode == "stdio" and args.bindings,
                "--clock-input 需要 portable stdio 和 --bindings")
        if args.mode == "clock":
            require(args.package is None, "clock 从标准输入读取用户原话")
            raw = sys.stdin.buffer.read(2049)
            require(len(raw) <= 2048, "用户时刻文本超过读取上限")
            print(parse_clock_text(raw.decode("utf-8")))
            return
        require(args.package is not None, "需要包、目录或配置参数")
        if args.mode == "fetch":
            require(not any((args.command, args.input, args.typed_inputs, args.cases, args.bindings)),
                    "fetch 只下载流程包，可以指定 --install 安装到本机")
            if args.catalog is None:
                args.catalog = DEFAULT_CATALOG
            print(result_text(fetch_package(args)))
            return
        require(not any((args.catalog, args.version, args.output, args.catalog_sha256, args.install)),
                "目录下载参数仅用于 fetch")
        args.package = Path(args.package)
        stdio_mode = args.mode in ("stdio", "stdio-installed")
        require(args.command is None or stdio_mode or args.mode in ("run", "run-installed"),
                "--command 用于运行流程或固定 MCP 写入目标")
        require(not args.typed_inputs or args.mode in ("stdio", "stdio-installed"), "--typed-inputs 用于 stdio 或 stdio-installed")
        if args.mode in ("cli-mcp", "http-get-mcp"):
            require(not any((args.input, args.sha256, args.bindings, args.cases)), "只读适配器只需要本机配置")
            (cli_mcp if args.mode == "cli-mcp" else http_get_mcp)(args.package)
            return
        if args.mode == "stdio-bundle":
            require(not any((args.input, args.bindings, args.cases)), "stdio-bundle 使用安装清单及其 SHA-256")
            stdio_bundle(args.package, args.sha256)
            return
        if args.mode == "contract":
            capability = str(args.package)
            require(args.bindings and external_tool(capability) and not args.input and not args.sha256,
                    "contract 需要一个外部能力 ID 和 --bindings")
            bindings = local_bindings(args.bindings)
            contracts = wait_local(portable_contracts(bindings, args.bindings.parent.resolve(), {capability}))
            print(result_text(contracts[capability]))
            return
        require(args.bindings is None or (args.mode in ("run", "stdio") and valid_digest(args.sha256)),
                "直连 MCP 需要 run 或 stdio、--bindings 和 --sha256")
        package = validate(read_json(args.package, args.sha256))
        if stdio_mode and args.command is not None:
            require("write_step" in package and not args.typed_inputs, "只有写入包可以用 --command 固定 MCP 输入")
        if args.mode == "verify":
            result = {"id": package["id"], "version": package["version"],
                      "tools": sorted({step["tool"] for step in package["steps"]})}
        elif args.mode == "replay":
            require(args.cases is not None, "replay 需要 --cases")
            result = replay(package, read_json(args.cases, limit=MAX_REPLAY))
        else:
            inputs = command_inputs(package, args.command) if args.command is not None and (stdio_mode or args.mode == "run") else {}
            for field in args.input:
                name, marker, raw = field.partition("=")
                require(marker and name in package["inputs"] and name not in inputs, "输入须为唯一的 NAME=VALUE")
                kind = package["inputs"][name]["type"]
                inputs[name] = raw if kind == "string" else json.loads(raw)
                if stdio_mode:
                    check_input_value(name, inputs[name], package["inputs"][name])
            fixed_inputs = inputs if args.command is not None or args.input else None
            if args.bindings:
                bindings = local_bindings(args.bindings)
                directory = args.bindings.parent.resolve()
                if args.mode == "stdio":
                    with stdio_http_sessions() as sessions:
                        peers = None if "write_step" in package else sessions.setdefault(package["id"], {})

                        def execute_local(values):
                            return wait_local(portable_run(package, values, bindings, directory, peers))

                        stdio(package, execute_local, bindings.keys(), fixed_inputs=fixed_inputs, clock_input=args.clock_input)
                else:
                    print(result_text(wait_local(portable_run(package, inputs, bindings, directory))))
                return
            token = os.environ.get("MOCON_EDGE_TOKEN")
            require(token, "请设置本机 Mocon Edge 的 MOCON_EDGE_TOKEN")
            conn = http.client.HTTPConnection("127.0.0.1", args.port, timeout=12)
            try:
                if args.mode in ("install", "run-installed", "stdio-installed"):
                    require(args.sha256, "安装和运行已安装包需要 --sha256")
                    path = f"/v1/prepared/{package['id']}/{package['version']}"

                    def execute(values):
                        return edge_json(conn, token, "POST", path + "/run",
                                         json.dumps(values).encode(), args.sha256)["result"]

                    if args.mode == "install":
                        with args.package.open("rb") as file:
                            raw = file.read(MAX_PACKAGE + 1)
                        require(len(raw) <= MAX_PACKAGE, "文件超过 64 KiB")
                        result = install_package(conn, token, package, raw, args.sha256)
                    elif args.mode == "stdio-installed":
                        stdio(package, execute, allowed=None, fixed_inputs=fixed_inputs)
                        return
                    elif args.command is not None:
                        result = edge_json(conn, token, "POST", path + "/command", args.command.encode(),
                                           args.sha256, content_type="text/plain; charset=utf-8")["result"]
                    else:
                        result = execute(inputs)
                    print(result_text(result))
                    return

                def call(tool, values, _response):
                    try:
                        return mocon_call(conn, token, tool, values)
                    except (OSError, http.client.HTTPException):
                        conn.close()
                        raise

                if args.mode == "stdio":
                    stdio(package, lambda values: run(package, values, call, MOCON_TOOLS), fixed_inputs=fixed_inputs)
                    return
                result = run(package, inputs, call, MOCON_TOOLS)
            finally:
                conn.close()
        print(result_text(result))
    except (OSError, ValueError, KeyError, IndexError, TypeError, RecursionError, http.client.HTTPException) as error:
        cli.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
