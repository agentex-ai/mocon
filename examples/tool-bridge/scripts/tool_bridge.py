"""Translate one-line commands and expose them as a Mocon stdio tool."""

import argparse
import hashlib
import itertools
import json
import re
import sys
import tomllib
from pathlib import Path


MAX_COMMAND = 2048
HOST_EXTENSION = "io.github.agentex-ai/host-capabilities"
SLOT = re.compile(r"\{([A-Za-z_][A-Za-z0-9_]*)\}")
TYPES = {"string": str, "integer": int, "boolean": bool}


def validate(name, value, spec):
    kind = spec["type"]
    if type(value) is not TYPES[kind]:
        raise ValueError(f"{name} 须为 {kind}")
    if kind == "string" and (not value.strip() or len(value.encode()) > spec.get("max_bytes", MAX_COMMAND)):
        raise ValueError(f"{name} 须为长度合规的非空文本")
    if kind == "integer" and not spec.get("minimum", value) <= value <= spec.get("maximum", value):
        raise ValueError(f"{name} 超出允许范围")
    if "enum" in spec and not any(type(item) is type(value) and item == value for item in spec["enum"]):
        raise ValueError(f"{name} 不在允许值内")
    return value


def load_profile(path):
    content = path.read_bytes()
    profile = tomllib.loads(content.decode("utf-8-sig"))
    profile["revision"] = hashlib.sha256(content).hexdigest()[:16]
    fields = profile["fields"]
    fixed = profile.get("fixed", {})
    required = set(profile["required"])
    if not required <= fields.keys() or fixed.keys() - fields.keys():
        raise ValueError("必填字段和固定字段都须在 fields 中声明")
    for name, spec in fields.items():
        if spec["type"] not in TYPES:
            raise ValueError(f"{name} 的字段类型暂不支持")
        for value in spec.get("aliases", {}).values():
            validate(name, value, spec)
    for name, value in fixed.items():
        validate(name, value, fields[name])
    patterns = []
    for text in profile["patterns"]:
        parts = SLOT.split(text)
        names = parts[1::2]
        literals = parts[::2]
        if (
            not parts[0] or not names or not all(literals[1:-1])
            or any("{" in part or "}" in part for part in literals)
            or len(set(names)) != len(names) or set(names) & fixed.keys()
            or not required <= set(names) | fixed.keys()
            or set(names) - fields.keys()
        ):
            raise ValueError(f"命令模板与字段定义不一致：{text}")
        patterns.append((parts[0], list(zip(names, literals[1:]))))
    profile["compiled"] = patterns
    translate(profile, profile["example"])
    return profile


def slots(command, prefix, parts):
    rest = command.removeprefix(prefix)
    if rest == command:
        return None
    values = {}
    # ponytail: literal separators keep matching bounded; use an explicit grammar for nested clauses.
    for i, (name, separator) in enumerate(parts):
        if i + 1 == len(parts):
            if not rest.endswith(separator):
                return None
            value = rest.removesuffix(separator) if separator else rest
        else:
            value, marker, rest = rest.partition(separator)
            if not marker or separator in rest:
                return None
        values[name] = value.strip()
    return values


def translate(profile, command):
    if not isinstance(command, str) or len(command.encode()) > MAX_COMMAND or command.splitlines() != [command]:
        raise ValueError("请提交一行命令")
    candidates = []
    failure = None
    for prefix, parts in profile["compiled"]:
        values = slots(command.strip(), prefix, parts)
        if values is None:
            continue
        try:
            arguments = dict(profile.get("fixed", {}))
            for name, raw in values.items():
                spec = profile["fields"][name]
                if raw in spec.get("aliases", {}):
                    value = spec["aliases"][raw]
                elif spec["type"] == "integer" and re.fullmatch(r"-?[0-9]+", raw):
                    value = int(raw)
                elif spec["type"] == "boolean" and raw in ("true", "false"):
                    value = raw == "true"
                else:
                    value = raw
                arguments[name] = validate(name, value, spec)
            if arguments not in candidates:
                candidates.append(arguments)
        except ValueError as error:
            failure = error
    if len(candidates) != 1 or failure is not None:
        raise ValueError(f"{failure or '命令缺少条件或匹配到多种参数'}。格式示例「{profile['example']}」")
    return candidates[0]


def format_command(profile, arguments):
    fields = profile["fields"]
    fixed = profile.get("fixed", {})
    if not isinstance(arguments, dict) or arguments.keys() - fields.keys():
        raise ValueError("原生参数须为只含已声明字段的对象")
    for name, value in arguments.items():
        validate(name, value, fields[name])
    for prefix, parts in profile["compiled"]:
        if arguments.keys() != fixed.keys() | {name for name, _ in parts}:
            continue
        segments = [prefix]
        for name, separator in parts:
            value = arguments[name]
            raw = next(
                (alias for alias, native in fields[name].get("aliases", {}).items() if native == value),
                json.dumps(value) if type(value) is bool else str(value),
            )
            segments.extend([raw, separator])
        command = "".join(segments)
        try:
            if translate(profile, command) == arguments:
                return command
        except ValueError:
            continue
    raise ValueError("本配置没有可完整表示这些参数的命令模板")


def read_frame():
    line = sys.stdin.buffer.readline(65538)
    if not line:
        return None
    if len(line) > 65537 or not line.endswith(b"\n"):
        raise ValueError("MCP 请求超过 64 KiB 或缺少行终止符")
    frame = json.loads(line)
    if not isinstance(frame, dict) or frame.get("jsonrpc") != "2.0":
        raise ValueError("无效的 MCP 消息")
    return frame


def send(**fields):
    wire = json.dumps({"jsonrpc": "2.0", **fields}, ensure_ascii=False).encode()
    sys.stdout.buffer.write(wire + b"\n")
    sys.stdout.buffer.flush()


def serve(profile):
    calls = itertools.count(1)
    extension = False
    tool = {
        "name": profile["name"],
        "description": f"{profile['description']} 命令示例「{profile['example']}」。规则版本 {profile['revision']}。",
        "inputSchema": {
            "type": "object",
            "properties": {"command": {"type": "string", "minLength": 1, "maxLength": MAX_COMMAND}},
            "required": ["command"],
            "additionalProperties": False,
        },
    }
    while (frame := read_frame()) is not None:
        method, params = frame.get("method"), frame.get("params", {})
        if "id" not in frame:
            continue
        request_id = frame["id"]
        if method == "initialize":
            config = params.get("capabilities", {}).get("experimental", {}).get(HOST_EXTENSION, {})
            extension = config.get("version") == 1
            send(id=request_id, result={
                "protocolVersion": params["protocolVersion"], "capabilities": {"tools": {}},
                "serverInfo": {"name": "tool-bridge", "version": "0.1.0"},
            })
        elif method == "tools/list":
            send(id=request_id, result={"tools": [tool]})
        elif method == "ping":
            send(id=request_id, result={})
        elif method == "tools/call":
            try:
                args = params.get("arguments")
                if params.get("name") != tool["name"] or not isinstance(args, dict) or args.keys() != {"command"}:
                    raise ValueError("请调用已配置的桥接工具并提交一个 command 参数")
                if not extension:
                    raise ValueError("当前工作流缺少目标 MCP 能力授权")
                arguments = translate(profile, args["command"])
            except ValueError as error:
                send(id=request_id, error={"code": -32602, "message": str(error)})
                continue
            call_id = f"tool-bridge-{next(calls)}"
            send(id=call_id, method="agentex/capabilities/call",
                 params={"id": profile["target"], "arguments": arguments})
            response = read_frame()
            if response is None:
                return
            if response.get("id") != call_id:
                raise ValueError("MCP 宿主能力响应标识不匹配")
            if "error" in response:
                send(id=request_id, error=response["error"])
            else:
                send(id=request_id, result={"content": [], "structuredContent": response["result"]})
        else:
            send(id=request_id, error={"code": -32601, "message": "未知的 MCP 方法"})


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("profile", type=Path)
    mode = cli.add_mutually_exclusive_group(required=True)
    mode.add_argument("--format", type=Path, metavar="ARGUMENTS_JSON")
    mode.add_argument("--translate", metavar="COMMAND")
    mode.add_argument("--stdio", action="store_true")
    options = cli.parse_args()
    try:
        profile = load_profile(options.profile)
        if options.stdio:
            serve(profile)
        elif options.format:
            arguments = json.loads(options.format.read_text(encoding="utf-8-sig"))
            print(format_command(profile, arguments))
        else:
            print(json.dumps(translate(profile, options.translate), ensure_ascii=False))
    except (OSError, ValueError, KeyError, TypeError) as error:
        cli.exit(2, f"{error}\n")
