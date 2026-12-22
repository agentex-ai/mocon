"""Check the prepared directory workflow against the official Filesystem MCP."""

import argparse
import asyncio
import hashlib
import json
import subprocess
import sys
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
RECIPE = ROOT / "prepared/recipes/ensure-directory-1.0.0.json"
CAPABILITY = "mcp.filesystem.mkdir"
SENTENCE = "确保目录「{path}」存在"


def write_json(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


async def direct(upstream, frames, work):
    process = await asyncio.create_subprocess_exec(*upstream, cwd=work,
                                                   stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE)
    replies = {}
    try:
        for frame in frames:
            process.stdin.write((json.dumps(frame) + "\n").encode())
            await process.stdin.drain()
            if "id" in frame:
                reply = json.loads(await asyncio.wait_for(process.stdout.readline(), 10))
                assert reply["id"] == frame["id"], reply
                replies[reply["id"]] = reply["result"]
    finally:
        process.stdin.close()
        await asyncio.wait_for(process.wait(), 5)
    return replies


def fixtures(work, node, server, runner):
    work.mkdir(parents=True)
    allowed = work / "workspace"
    allowed.mkdir()
    reference = allowed / "reference"
    reference.mkdir()
    targets = [reference / "new-project", reference / "项目 文档" / "备份"]
    calls = [{"method": "initialize", "params": {"protocolVersion": "2025-11-25", "capabilities": {},
              "clientInfo": {"name": "direct-reference", "version": "1"}}},
             {"method": "notifications/initialized"}, {"method": "tools/list"}]
    calls.extend({"method": "tools/call", "params": {
        "name": "create_directory", "arguments": {"path": str(path)}}} for path in targets)
    frames = [{"jsonrpc": "2.0", **request, **({} if i == 1 else {"id": i})} for i, request in enumerate(calls)]
    upstream = [str(node), str(server), "--confine-roots", str(allowed)]
    replies = asyncio.run(direct(upstream, frames, work))
    tool = next(item for item in replies[2]["tools"] if item["name"] == "create_directory")
    cases = []
    for path, index in zip(targets, [3, 4]):
        assert path.is_dir() and not replies[index].get("isError"), replies[index]
        arguments = {"path": str(path)}
        result = replies[index]["structuredContent"]
        cases.append({"name": path.name, "command": SENTENCE.format(**arguments), "inputs": arguments,
                      "calls": [{"tool": CAPABILITY, "arguments": arguments, "returns": result}], "result": result})
    binding = {"program": upstream[0], "args": upstream[1:], "tool": "create_directory",
               "allow_idempotent_write": True}
    bindings = work / "bindings.json"
    write_json(bindings, {"version": 1, "bindings": {CAPABILITY: binding}})
    write_json(work / "tools.json", {"tools": [tool]})
    contract = subprocess.check_output([*runner, "contract", CAPABILITY, "--bindings", str(bindings)], timeout=25)
    (work / "contract.json").write_bytes(contract)
    write_json(work / "replay.json", cases)
    return allowed, bindings, binding, cases


def check(work, recipe, runner, allowed, bindings, binding, cases):
    subprocess.run([*runner, "replay", str(recipe), "--cases", str(work / "replay.json")], check=True, timeout=10)

    def command_for(package, mode="run"):
        digest = hashlib.sha256(package.read_bytes()).hexdigest()
        return [*runner, mode, str(package), "--sha256", digest, "--bindings", str(bindings), "--command"]

    command = command_for(recipe)
    directory = allowed / "执行 验证" / "附件"
    sentence = SENTENCE.format(path=directory)
    result = subprocess.check_output([*command, sentence], timeout=25)
    assert directory.is_dir(), directory
    sentinel = directory / "preserve.txt"
    sentinel.write_bytes(b"keep")
    assert subprocess.check_output([*command, sentence], timeout=25) == result
    assert sentinel.read_bytes() == b"keep"
    assert json.loads(result)["content"] == cases[-1]["result"]["content"].replace(cases[-1]["inputs"]["path"], str(directory))

    pinned = allowed / "固定 目标"
    unapproved = allowed / "模型改写"
    stdio = command_for(recipe, "stdio")
    request = [{"method": "tools/list"},
               *({"method": "tools/call", "params": {"name": "ensure_directory", "arguments": value}}
                 for value in [{"path": str(unapproved)}, {}])]
    payload = "".join(json.dumps({"jsonrpc": "2.0", "id": i, **frame}) + "\n"
                      for i, frame in enumerate(request)).encode()
    unpinned = subprocess.run(stdio[:-1], input=b"", capture_output=True, timeout=25)
    assert unpinned.returncode != 0 and not unpinned.stdout
    output = subprocess.check_output([*stdio[:-1], "--input", f"path={pinned}"], input=payload, timeout=25)
    listed, denied, written = [json.loads(line)["result"] for line in output.splitlines()]
    assert listed["tools"][0]["inputSchema"]["properties"] == {} and listed["tools"][0]["annotations"]["readOnlyHint"] is False
    assert denied["isError"] is True and not unapproved.exists()
    assert pinned.is_dir() and written["structuredContent"]["content"] == f"Successfully created directory {pinned}"

    outside = work / "outside"
    guarded = allowed / "denied"

    def refused(path, reason, package=recipe):
        failed = subprocess.run([*command_for(package), SENTENCE.format(path=path)], capture_output=True, timeout=25)
        assert failed.returncode != 0 and not failed.stdout and reason in failed.stderr.decode("utf-8"), failed
        assert not path.exists(), path

    refused(outside, "MCP 能力调用失败")
    readonly = dict(binding, read_only=True)
    del readonly["allow_idempotent_write"]
    write_json(bindings, {"version": 1, "bindings": {CAPABILITY: readonly}})
    refused(guarded, "本机授权不一致")
    write_json(bindings, {"version": 1, "bindings": {CAPABILITY: binding}})

    drifted = json.loads(recipe.read_bytes())
    drifted["steps"][-1]["schema_sha256"] = "0" * 64
    altered = work / "drifted.json"
    write_json(altered, drifted)
    refused(guarded, "工具契约已变更", altered)
    print("Creation, repeat without data loss, fixed MCP input, denied paths, permission and contract checks passed.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--work", type=Path, required=True, help="new directory for fixtures")
    parser.add_argument("--node", type=Path, required=True)
    parser.add_argument("--server", type=Path, required=True)
    parser.add_argument("--runner", type=Path, default=ROOT / "prepared/run.py")
    parser.add_argument("--package", type=Path, default=RECIPE)
    parser.add_argument("--record-only", action="store_true")
    args = parser.parse_args()
    work = args.work.resolve()
    runner = [sys.executable, "-X", "utf8", str(args.runner.resolve())]
    values = fixtures(work, args.node.resolve(strict=True), args.server.resolve(strict=True), runner)
    if not args.record_only:
        check(work, args.package.resolve(), runner, *values)


if __name__ == "__main__":
    main()
