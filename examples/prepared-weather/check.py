"""Check the fixed HTTP GET bridge with a loopback fixture."""

import hashlib
import json
import subprocess
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path


RUN = Path(__file__).resolve().parents[2] / "prepared/run.py"


class Fixture(BaseHTTPRequestHandler):
    paths = []

    def do_GET(self):
        self.paths.append(self.path)
        if self.path.startswith("/weather/Redirect?"):
            self.send_response(302)
            self.send_header("Location", "/must-not-follow")
            self.end_headers()
            return
        if self.path.startswith("/weather/Unavailable?"):
            self.send_error(503)
            return
        items = ["cached"] if self.path.startswith("/weather/Backup?") else ["ok"]
        body = json.dumps(["x" * 33000] if self.path.startswith("/weather/Large?") else items).encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


def fallback_plan(config, tool):
    capability = "mcp.weather.lookup"
    binding = {"program": sys.executable, "args": ["-I", "-S", "-X", "utf8", str(RUN), "http-get-mcp", str(config)],
               "tool": tool["name"], "read_only": True}
    schema = hashlib.sha256(json.dumps(tool, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()).hexdigest()
    arguments = {"city": {"$input": "city"}, "filter": "check", "verbose": False}
    call = {"tool": capability, "schema_sha256": schema}
    package = {
        "format": 1, "id": "weather-fallback-check", "version": "1.0.0",
        "title": "Weather fallback", "description": "Use the backup only after an explicit read rejection.",
        "inputs": {"city": {"type": "string"}},
        "steps": [
            {**call, "id": "primary", "on_error": "continue", "arguments": arguments},
            {**call, "id": "backup", "when": {"equals": [{"$step": ["primary", "ok"]}, False]},
             "arguments": {**arguments, "city": "Backup"}},
        ],
        "result": {"primary": {"$step": ["primary"]}, "backup": {"$step": ["backup"]},
                   "forecast": {"$coalesce": [{"$step": ["primary", "value", "data"]}, {"$step": ["backup", "data"]}]}},
    }
    return {"version": 1, "bindings": {capability: binding}}, package


def check_fallback(config, tool):
    binding, package = fallback_plan(config, tool)
    recipe = config.with_name("recipe.json")
    bindings = config.with_name("bindings.json")
    recipe.write_text(json.dumps(package), encoding="utf-8")
    bindings.write_text(json.dumps(binding), encoding="utf-8")
    digest = hashlib.sha256(recipe.read_bytes()).hexdigest()
    for city, expected, requested in (
        ("Available", {"primary": {"ok": True, "value": {"data": ["ok"]}}, "backup": None, "forecast": ["ok"]}, ["Available"]),
        ("Unavailable", {"primary": {"ok": False, "error": "tool_rejected"}, "backup": {"data": ["cached"]}, "forecast": ["cached"]},
         ["Unavailable", "Backup"]),
    ):
        Fixture.paths.clear()
        completed = subprocess.run([sys.executable, "-X", "utf8", str(RUN), "run", str(recipe),
                                    "--bindings", str(bindings), "--sha256", digest, "--input", f"city={city}"],
                                   capture_output=True, timeout=20)
        assert completed.returncode == 0, completed.stderr.decode("utf-8")
        assert json.loads(completed.stdout) == expected
        assert [path.split("?")[0] for path in Fixture.paths] == [f"/weather/{name}" for name in requested]


def check():
    Fixture.paths.clear()
    with tempfile.TemporaryDirectory() as temp, ThreadingHTTPServer(("127.0.0.1", 0), Fixture) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        config = Path(temp) / "http.json"
        config.write_text(json.dumps({"version": 1, "tools": {"weather": {
            "url": f"http://127.0.0.1:{server.server_port}/weather/{{city}}?format=j2&filter={{filter}}&verbose={{verbose}}",
            "description": "Test read-only JSON",
            "inputs": {"city": {"type": "string"}, "filter": {"type": "string"}, "verbose": {"type": "boolean"}},
            "read_only": True,
        }}}), encoding="utf-8")
        frames = [{"jsonrpc": "2.0", "id": 0, "method": "tools/list"}]
        for city in ("A 城 & South", "../secret", "..%2fsecret", "Redirect", "Large"):
            frames.append({"jsonrpc": "2.0", "id": len(frames), "method": "tools/call", "params": {
                "name": "weather", "arguments": {"city": city, "filter": "ok&limit=999", "verbose": False},
            }})
        try:
            data = "".join(json.dumps(frame) + "\n" for frame in frames).encode()
            result = subprocess.run([sys.executable, "-X", "utf8", str(RUN), "http-get-mcp", str(config)],
                                    input=data, capture_output=True, timeout=20, check=True)
            listing, passed, traversal, encoded_traversal, redirect, large = [
                json.loads(line)["result"] for line in result.stdout.splitlines()
            ]
            assert listing["tools"][0]["inputSchema"]["required"] == ["city", "filter", "verbose"]
            assert passed["structuredContent"] == {"data": ["ok"]}
            assert all(rejected["isError"] for rejected in (traversal, encoded_traversal, redirect, large))
            suffix = "?format=j2&filter=ok%26limit%3D999&verbose=false"
            assert Fixture.paths == ["/weather/A%20%E5%9F%8E%20%26%20South" + suffix, "/weather/Redirect" + suffix,
                                     "/weather/Large" + suffix], Fixture.paths
            check_fallback(config, listing["tools"][0])
        finally:
            server.shutdown()
    print("Fixed GET bridge and prepared read-only fallback passed.")


if __name__ == "__main__":
    check()
