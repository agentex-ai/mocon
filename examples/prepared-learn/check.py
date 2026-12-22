"""Exercise a prepared workflow through authenticated Streamable HTTP MCP."""

import hashlib
import json
import os
import secrets
import subprocess
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
TOKEN_ENV = "MOCON_PREPARED_LEARN_TEST_TOKEN"
CAPABILITY = "mcp.http.search"
TOOL = {
    "name": "lookup", "description": "Search documents",
    "inputSchema": {"type": "object", "properties": {"query": {"type": "string"}}, "required": ["query"]},
    "annotations": {"readOnlyHint": True, "destructiveHint": False},
}


class Fixture(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def reply(self, code, value=None, *, sse=False, headers=()):
        kind = "text/event-stream" if sse else "application/json"
        body = json.dumps(value).encode() if value is not None else b""
        if sse:
            body = (b': heartbeat\r\n\r\n'
                    b'data: {"jsonrpc":"2.0","method":"notifications/message","params":{}}\r\n\r\n'
                    b'event: message\r\ndata: {\r\ndata: ' + body[1:] + b'\r\n\r\n')
        self.send_response(code)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        for name, value in headers:
            self.send_header(name, value)
        self.end_headers()
        self.wfile.write(body)

    def authenticated(self):
        if self.headers.get("Authorization") == "Bearer " + self.server.token:
            return True
        self.reply(401, {"error": "Credentials rejected"})
        return False

    def do_POST(self):
        request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        if self.path == "/trap":
            self.server.redirect_followed = True
        if not self.authenticated():
            return
        if self.path == "/redirect":
            self.reply(307, headers=[("Location", "/trap")])
            return
        method = request["method"]
        if method == "initialize":
            self.server.initializations += 1
            result = {"protocolVersion": "2025-06-18", "capabilities": {"tools": {}},
                      "serverInfo": {"name": "fixture", "version": "1.0"}}
            self.reply(200, {"jsonrpc": "2.0", "id": request["id"], "result": result},
                       headers=[("Mcp-Session-Id", self.server.session)])
            return
        if self.headers.get("Mcp-Session-Id") != self.server.session:
            self.reply(404)
            return
        if self.headers.get("MCP-Protocol-Version") != "2025-06-18":
            self.reply(400)
            return
        if method == "notifications/initialized":
            self.reply(202)
            return
        if method == "tools/list":
            self.server.listings += 1
            tool = dict(TOOL, description="New description") if self.server.drift else TOOL
            result = {"tools": [tool]}
        else:
            assert method == "tools/call" and request["params"]["name"] == "lookup"
            if self.server.expire_on_call:
                self.server.expire_on_call = False
                self.server.session = secrets.token_hex(12)
                self.reply(404)
                return
            self.server.calls += 1
            query = request["params"]["arguments"]["query"]
            if query == "literal-number":
                result = {"content": [{"type": "text", "text": "42"}]}
            elif query == "plain-text":
                result = {"content": [{"type": "text", "text": "  first  "}, {"type": "text", "text": "\n中文\n"}]}
            elif query == "mixed-content":
                result = {"content": [{"type": "text", "text": "caption"},
                                      {"type": "image", "mimeType": "image/png", "data": ""}]}
            else:
                result = {"structuredContent": {"text": "x" * (128 * 1024) if query == "large" else query}}
        self.reply(200, {"jsonrpc": "2.0", "id": request["id"], "result": result}, sse=method == "tools/list")

    def do_DELETE(self):
        if self.authenticated():
            assert self.headers["Mcp-Session-Id"] == self.server.session
            assert self.headers["MCP-Protocol-Version"] == "2025-06-18"
            self.server.closed += 1
            self.reply(204)


def check(server, root):
    runner = [sys.executable, "-I", "-S", "-X", "utf8", str(ROOT / "prepared/run.py")]
    entry = {"url": f"http://127.0.0.1:{server.server_port}/mcp", "tool": "lookup", "read_only": True,
             "bearer_token_env": TOKEN_ENV}
    bindings = root / "bindings.json"

    def bind(**overrides):
        bindings.write_text(json.dumps({"version": 1, "bindings": {CAPABILITY: {**entry, **overrides}}}), encoding="utf-8")

    bind()
    env = {**os.environ, TOKEN_ENV: server.token}
    discovery = [*runner, "contract", CAPABILITY, "--bindings", str(bindings)]
    tool_pin = hashlib.sha256(json.dumps(TOOL, sort_keys=True, separators=(",", ":")).encode()).hexdigest()
    assert json.loads(subprocess.check_output(discovery, env=env, timeout=25)) == {
        "capability": CAPABILITY, "schema_sha256": tool_pin, "tool": TOOL,
    }
    client = root / "client.json"
    client.write_text(json.dumps({"servers": {"http": {"type": "http", "url": entry["url"],
                      "headers": {"Authorization": f"Bearer ${{env:{TOKEN_ENV}}}"}}}}), encoding="utf-8")
    author = [sys.executable, "-X", "utf8", str(ROOT / "prepared/prepare.py"), "scan", "--client-config", str(client)]
    imported = root / "imported"
    inventory = json.loads(subprocess.check_output([*author, "--server", "http", "--output", str(imported)], env=env, timeout=25))
    assert inventory["jobs"] == inventory["contracts"] == 1 and server.calls == 0 and server.closed == 2
    assert json.loads((imported / "bindings.json").read_bytes()) == {"version": 1, "bindings": {"mcp.http.lookup": entry}}
    assert server.token.encode() not in b"".join(path.read_bytes() for path in imported.rglob("*.json"))
    assert json.loads((imported / "contracts/mcp.http.lookup.json").read_bytes())["schema_sha256"] == tool_pin
    package = root / "package.json"
    package.write_text(json.dumps({
        "format": 1, "id": "http-lookup", "version": "1.0.0", "title": "Test", "description": "Remote read",
        "inputs": {"query": {"type": "string"}}, "steps": [{
            "id": "found", "tool": CAPABILITY, "schema_sha256": tool_pin, "arguments": {"query": {"$input": "query"}},
        }], "result": {"$step": ["found", "text"]},
    }), encoding="utf-8")
    digest = hashlib.sha256(package.read_bytes()).hexdigest()
    run = [*runner, "run", str(package), "--bindings", str(bindings), "--sha256", digest, "--input"]
    assert json.loads(subprocess.check_output([*run, "query=远端检索"], env=env, timeout=25)) == "远端检索"
    assert server.calls == 1 and server.closed == 3

    def rejected(command, environment, reason):
        error = subprocess.run(command, env=environment, capture_output=True, timeout=25)
        assert error.returncode == 1 and not error.stdout and reason in error.stderr.decode("utf-8"), error
        assert server.token.encode() not in error.stderr

    rejected(discovery, {k: v for k, v in env.items() if k != TOKEN_ENV}, TOKEN_ENV)
    rejected(discovery, {**env, TOKEN_ENV: "incorrect"}, "401")
    server.drift = True
    rejected([*run, "query=change"], env, "已变更")
    assert server.calls == 1 and server.closed == 4
    server.drift = False
    rejected([*run, "query=large"], env, "128 KiB")
    assert server.calls == 2 and server.closed == 5
    bind(url=entry["url"].removesuffix("/mcp") + "/redirect")
    rejected(discovery, env, "307")
    assert not server.redirect_followed
    bind(url="http://example.invalid/mcp")
    rejected(discovery, env, "HTTPS")
    bind(allow_idempotent_write=True)
    rejected(discovery, env, "只读")

    bind()
    contract = root / "contract.json"
    contract.write_bytes(subprocess.check_output(discovery, env=env, timeout=25))
    plan = root / "capture-plan.json"
    case = {"name": "independent echo", "inputs": {"query": "Reference result"},
            "calls": [{"id": "direct", "tool": CAPABILITY, "arguments": {"query": {"$input": "query"}}}],
            "result_from": {"$step": ["direct", "text"]}, "result": "Reference result"}

    def write_plan():
        plan.write_text(json.dumps({"format": 1, "cases": [case]}), encoding="utf-8")

    write_plan()
    prepare = [sys.executable, "-X", "utf8", str(ROOT / "prepared/prepare.py")]
    capture = [*prepare, "capture", str(plan), "--bindings", str(bindings), "--contract", str(contract), "--output"]
    output = root / "captured.json"
    before = server.calls
    data = json.loads(subprocess.check_output([*capture, str(output)], env=env, timeout=25))
    assert data["cases"] == data["calls"] == 1 and server.calls == before + 1
    review = subprocess.check_output([*prepare, "review", str(package), str(output), "--contract", str(contract)], timeout=10)
    assert json.loads(review)["passed"] == 1
    rejected([*capture, str(output)], env, "输出已存在")
    assert server.calls == before + 1
    failed = root / "failed.json"
    case["result"] = "Wrong expected result"
    write_plan()
    rejected([*capture, str(failed)], env, "结果与预期不同")
    assert server.calls == before + 2 and not failed.exists()
    server.drift = True
    rejected([*capture, str(failed)], env, "实时工具契约已变更")
    assert server.calls == before + 2 and not failed.exists()

    server.drift = False
    text_package = json.loads(package.read_bytes())
    text_package["steps"][0]["response"] = "text"
    text_package["result"] = {"$step": ["found"]}
    text_recipe = root / "text-package.json"
    text_recipe.write_text(json.dumps(text_package), encoding="utf-8")
    text_call = [*runner, "run", str(text_recipe), "--bindings", str(bindings), "--sha256",
                 hashlib.sha256(text_recipe.read_bytes()).hexdigest(), "--input"]
    assert json.loads(subprocess.check_output([*text_call, "query=literal-number"], env=env, timeout=25)) == "42"
    expected_text = "  first  \n\n中文\n"
    assert json.loads(subprocess.check_output([*text_call, "query=plain-text"], env=env, timeout=25)) == expected_text
    rejected([*text_call, "query=mixed-content"], env, "纯文本内容块")
    case["inputs"] = {"query": "plain-text"}
    case["calls"][0]["response"] = "text"
    case["result_from"] = {"$step": ["direct"]}
    case["result"] = expected_text
    write_plan()
    output = root / "captured-text.json"
    subprocess.run([*capture, str(output)], env=env, timeout=25, check=True, capture_output=True)
    review = [*prepare, "review", str(text_recipe), str(output), "--contract", str(contract)]
    assert json.loads(subprocess.check_output(review, timeout=10))["passed"] == 1
    text_package["steps"][0].pop("response")
    text_recipe.write_text(json.dumps(text_package), encoding="utf-8")
    rejected(review, env, "response 应为 text")

    before_init, before_list, before_calls, before_closed = (
        server.initializations, server.listings, server.calls, server.closed,
    )
    stdio = [*runner, "stdio", str(package), "--bindings", str(bindings), "--sha256", digest, "--typed-inputs"]
    with subprocess.Popen(stdio, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                          text=True, encoding="utf-8") as process:
        def request(request_id, method, params):
            process.stdin.write(json.dumps({"jsonrpc": "2.0", "id": request_id, "method": method, "params": params}) + "\n")
            process.stdin.flush()
            response = json.loads(process.stdout.readline())
            assert response["id"] == request_id, response
            return response["result"]

        def lookup(request_id):
            return request(request_id, "tools/call", {"name": "http_lookup", "arguments": {"query": str(request_id)}})

        try:
            request(1, "initialize", {"protocolVersion": "2025-06-18"})
            assert json.loads(lookup(2)["content"][0]["text"]) == "2"
            assert json.loads(lookup(3)["content"][0]["text"]) == "3"
            assert (server.initializations, server.listings) == (before_init + 1, before_list + 2)

            server.drift = True
            result = lookup(4)
            assert result["isError"] and "已变更" in result["content"][0]["text"]
            assert server.calls == before_calls + 2
            server.drift = False

            server.session = secrets.token_hex(12)
            assert json.loads(lookup(5)["content"][0]["text"]) == "5"
            assert server.initializations == before_init + 2

            server.expire_on_call = True
            result = lookup(6)
            assert result["isError"] and "404" in result["content"][0]["text"]
            assert (server.initializations, server.calls) == (before_init + 2, before_calls + 3)
            assert json.loads(lookup(7)["content"][0]["text"]) == "7"
            assert (server.initializations, server.calls) == (before_init + 3, before_calls + 4)
            process.stdin.close()
            assert process.wait(timeout=10) == 0 and server.closed == before_closed + 1
        finally:
            if process.poll() is None:
                process.kill()


if __name__ == "__main__":
    with ThreadingHTTPServer(("127.0.0.1", 0), Fixture) as server, tempfile.TemporaryDirectory() as work:
        server.token, server.session = secrets.token_hex(24), secrets.token_hex(12)
        server.calls = server.closed = server.initializations = server.listings = 0
        server.drift = server.redirect_followed = server.expire_on_call = False
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            check(server, Path(work))
        finally:
            server.shutdown()
            thread.join()
    print("HTTP MCP passed JSON and SSE, credential isolation, session reuse and expiry, live drift, cleanup, and response limits.")
