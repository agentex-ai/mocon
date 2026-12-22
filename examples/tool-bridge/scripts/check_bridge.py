"""Run the tool bridge through a real local Mocon edge process with a mock MCP peer."""

import json
import os
import secrets
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.request import Request, urlopen

sys.dont_write_bytecode = True
from tool_bridge import format_command, load_profile, translate


skill = Path(__file__).resolve().parents[1]
binary = Path(sys.argv[1]).resolve()
good = "搜索验收期限，最多5条"
bad = "搜索验收期限，最多11条"
expected = {"query": "验收期限", "locale": "zh-CN", "limit": 5}
profile = load_profile(skill / "search.toml")
assert format_command(profile, expected) == good
assert translate(profile, "查找验收期限，最多5条") == expected
for command in ("搜索验收期限", "搜索验收期限，最多5条\n", "搜索验收期限，最多5条，最多3条", bad):
    try:
        translate(profile, command)
    except ValueError:
        continue
    raise AssertionError(f"accepted invalid command: {command!r}")
calls = []


class Fixture(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        if self.path == "/mcp":
            method = body["method"]
            if method == "notifications/initialized":
                self.send_response(202)
                self.end_headers()
                return
            if method == "initialize":
                result = {"protocolVersion": "2025-11-25", "capabilities": {"tools": {}}}
            elif method == "tools/list":
                result = {"tools": [{"name": "search", "inputSchema": {"type": "object"}}]}
            else:
                assert method == "tools/call" and body["params"]["name"] == "search"
                calls.append(body["params"]["arguments"])
                result = {"structuredContent": {"matched": True}}
            reply = {"jsonrpc": "2.0", "id": body["id"], "result": result}
        else:
            assert self.path == "/v1/chat/completions"
            tools = {tool["function"]["name"]: tool["function"]["parameters"] for tool in body["tools"]}
            assert list(tools["search_by_command"]["properties"]) == ["command"]
            messages = body["messages"]
            command = next(entry["content"] for entry in reversed(messages) if entry["role"] == "user")
            if messages[-1]["role"] == "tool":
                assert ("超出允许范围" if command == bad else '"matched":true') in messages[-1]["content"]
                message, finish = {"content": "桥接已验证"}, "stop"
            else:
                message = {"tool_calls": [{"id": "check", "type": "function", "function": {
                    "name": "search_by_command", "arguments": json.dumps({"command": command}),
                }}]}
                finish = "tool_calls"
            reply = {"choices": [{"message": message, "finish_reason": finish}]}
        content = json.dumps(reply).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(content)))
        self.end_headers()
        self.wfile.write(content)


with ThreadingHTTPServer(("127.0.0.1", 0), Fixture) as fixture, tempfile.TemporaryDirectory() as data:
    threading.Thread(target=fixture.serve_forever, daemon=True).start()
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        port = probe.getsockname()[1]
    root = Path(data)
    upstream = f"http://127.0.0.1:{fixture.server_port}"
    bridge = root / "plugins/tool-bridge"
    peer = root / "plugins/fixture-search"
    bridge.mkdir(parents=True)
    peer.mkdir()
    shutil.copyfile(skill / "scripts/tool_bridge.py", bridge / "tool_bridge.py")
    (bridge / "search.toml").write_text(
        (skill / "search.toml").read_text(encoding="utf-8").replace("mocon-web-search/search", "fixture-search/search"),
        encoding="utf-8",
    )
    manifest = "version=1\ntitle='测试'\ndescription='验证工具桥接'\ninstructions='调用当前工具。'\n"
    (bridge / "plugin.toml").write_text(manifest + (
        '[mcp_server]\ntools=["search_by_command"]\n[mcp_server.stdio]\n'
        f"program={json.dumps(sys.executable, ensure_ascii=False)}\n"
        'args=["-X","utf8","tool_bridge.py","search.toml","--stdio"]\n'
    ), encoding="utf-8")
    (peer / "plugin.toml").write_text(manifest + (
        f'[mcp_server]\nendpoint="{upstream}/mcp"\ntools=["search"]\n'
    ), encoding="utf-8")
    (root / "mcp-grants.toml").write_text(
        'version=1\n[[grants]]\ncaller="tool-bridge"\npeer="fixture-search"\ntool="search"\nkind="search"\n',
        encoding="utf-8",
    )
    (root / "models.toml").write_text(
        f"[providers.local]\nbase_url='{upstream}/v1'\n[routes]\nlocal=[{{provider='local',model='fixture',tools=true}}]\n",
        encoding="utf-8",
    )
    token = secrets.token_hex(32)
    (root / "edge.toml").write_text(
        f'version=1\nlisten="127.0.0.1:{port}"\nbearer_token_env="MOCON_TOOL_BRIDGE_TEST_TOKEN"\n',
        encoding="utf-8",
    )
    env = dict(os.environ, MOCON_HOME=data, MOCON_TOOL_BRIDGE_TEST_TOKEN=token)

    def request(path, body=None):
        headers = {"Authorization": f"Bearer {token}"}
        payload = None
        if body is not None:
            headers.update({"Content-Type": "application/json", "Idempotency-Key": secrets.token_hex(16)})
            payload = json.dumps(body).encode()
        url = f"http://127.0.0.1:{port}/v1{path}"
        with urlopen(Request(url, payload, headers), timeout=6) as response:
            return json.load(response)

    with (root / "edge.log").open("wb") as log:
        edge = subprocess.Popen([str(binary), "--edge"], env=env, stdout=log, stderr=subprocess.STDOUT)
        try:
            for _ in range(100):
                try:
                    capabilities = request("/capabilities")
                    break
                except OSError:
                    if edge.poll() is not None:
                        raise RuntimeError((root / "edge.log").read_text(encoding="utf-8", errors="replace"))
                    time.sleep(.1)
            else:
                raise TimeoutError("Mocon edge failed to start")
            assert any(item["id"] == "tool-bridge" for item in capabilities["workflows"]), capabilities
            for command in (good, bad):
                started = request("/runs", {"workflow": "tool-bridge", "model": "local", "prompt": command})
                for _ in range(120):
                    detail = request("/runs/" + started["id"])
                    if detail["status"] not in ("running", "queued"):
                        break
                    time.sleep(.1)
                assert detail["status"] == "complete" and detail["reply"] == "桥接已验证", detail
            assert calls == [expected] and type(calls[0]["limit"]) is int, calls
        finally:
            edge.terminate()
            edge.wait(timeout=5)
    fixture.shutdown()

print("Mocon round trip passed. Valid command invoked the peer once. Out-of-range command invoked it zero times.")
