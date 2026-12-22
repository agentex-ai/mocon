"""Check offline OpenAPI intake and execution through the generated bindings."""

import hashlib
import json
import subprocess
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
AUTHOR = [sys.executable, "-X", "utf8", str(ROOT / "prepared/prepare.py")]
RUNNER = [sys.executable, "-X", "utf8", str(ROOT / "prepared/run.py")]


class Endpoint(BaseHTTPRequestHandler):
    paths = []
    catalog = {}

    def do_GET(self):
        self.paths.append(self.path)
        if self.path.startswith("/v1/repos/Limit/"):
            self.send_response(403)
            self.send_header("X-RateLimit-Remaining", "0")
            self.end_headers()
            return
        body = self.catalog.get(self.path)
        if body is None:
            body = json.dumps({"path": self.path}).encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


def check():
    with tempfile.TemporaryDirectory() as temp, ThreadingHTTPServer(("127.0.0.1", 0), Endpoint) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        root = Path(temp)
        origin = f"http://127.0.0.1:{server.server_port}/v1"
        route = "/repos/{owner}/{repo}"
        success = {"200": {"$ref": "#/components/responses/json"}}
        owner = {"name": "owner", "in": "path", "required": True, "schema": {"type": "string", "maxLength": 20}}
        spec = {"openapi": "3.1.0", "servers": [{"url": "https://example.invalid"}], "paths": {
            route: {
                "parameters": [{"$ref": "#/components/parameters/owner~1key"},
                               {"name": "repo", "in": "path", "required": True, "schema": {"type": "string"}}],
                "get": {"operationId": "repos/get", "responses": success, "parameters": [
                    {**owner, "schema": {"type": "string", "maxLength": 12}},
                    {"name": "dry-run", "in": "query", "required": True, "schema": {"type": "boolean"}},
                    {"name": "page", "in": "query", "schema": {"type": "integer", "default": 1}}]},
                "post": {"operationId": "repos/update", "responses": success},
            },
            "/protected": {"get": {"operationId": "protected", "security": [{"bearer": []}], "responses": success}},
            "/health/{room}": {"get": {"operationId": "health/get", "responses": success, "parameters": [
                {"name": "room", "in": "path", "required": True, "schema": {"type": "string"}}]}},
        }, "components": {"parameters": {"owner/key": owner}, "responses": {
            "json": {"description": "OK", "content": {"application/json": {
                "schema": {"type": "object", "properties": {"path": {"type": "string"}}}}}}}}}
        (root / "api.json").write_text(json.dumps(spec), encoding="utf-8")
        scan = [*AUTHOR, "scan", "--openapi", "api.json", "--base-url", origin, "--namespace", "fixture"]
        try:
            report = json.loads(subprocess.check_output([*scan, "--operation", "repos/get", "--output", "inventory"],
                                                        cwd=root, timeout=10))
            assert report["contracts"] == report["jobs"] == 1
            assert not Endpoint.paths
            snapshot_path, = (root / "inventory/contracts").glob("*.json")
            snapshot = json.loads(snapshot_path.read_bytes())
            properties = snapshot["tool"]["inputSchema"]["properties"]
            assert set(properties) == {"owner", "repo", "dry-run"}
            assert properties["owner"]["maxLength"] == 12
            assert snapshot["tool"]["description"].endswith("Documented fields in data: path")
            live = subprocess.check_output([*RUNNER, "contract", snapshot["capability"], "--bindings", report["bindings"]],
                                           cwd=root, timeout=15)
            assert json.loads(live) == snapshot and not Endpoint.paths

            package = {"format": 1, "id": "repo", "version": "1.0.0", "title": "Repo", "description": "Public repo",
                       "inputs": properties, "steps": [{"id": "details", "tool": snapshot["capability"],
                           "schema_sha256": snapshot["schema_sha256"],
                           "arguments": {param: {"$input": param} for param in properties}}],
                       "result": {"$step": ["details", "data"]}}
            raw = json.dumps(package).encode()
            (root / "package.json").write_bytes(raw)
            run = [*RUNNER, "run", "package.json", "--bindings", report["bindings"],
                   "--sha256", hashlib.sha256(raw).hexdigest(), "--input", "repo=project", "--input", "dry-run=false"]
            result = subprocess.check_output([*run, "--input", "owner=A B"], cwd=root, timeout=15)
            expected_path = "/v1/repos/A%20B/project?dry-run=false"
            assert json.loads(result) == {"path": expected_path} and Endpoint.paths == [expected_path]
            request = {"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {
                "name": snapshot["tool"]["name"], "arguments": {"owner": "Limit", "repo": "project", "dry-run": False}}}
            limited = subprocess.check_output([*RUNNER, "http-get-mcp", report["http_config"]], cwd=root, timeout=15,
                                              input=(json.dumps(request) + "\n").encode())
            error = json.loads(limited)["result"]
            assert error["isError"] and "速率限制" in error["content"][0]["text"], error
            for operation in ("repos/update", "protected"):
                denied = subprocess.run([*scan, "--operation", "repos/get", "--operation", operation, "--output", "denied"],
                                        cwd=root, capture_output=True, timeout=10)
                assert denied.returncode == 1 and not (root / "denied").exists()
            install = [*AUTHOR, "mcp-config", "package.json", "--sha256", hashlib.sha256(raw).hexdigest(),
                       "--inventory", "inventory", "--output", "installation"]
            config_path = root / report["http_config"]
            original_config = config_path.read_bytes()
            changed = json.loads(original_config)
            changed["tools"][snapshot["tool"]["name"]]["url"] += "&changed=true"
            config_path.write_text(json.dumps(changed), encoding="utf-8")
            denied = subprocess.run(install, cwd=root, capture_output=True, timeout=15)
            assert denied.returncode == 1 and not (root / "installation").exists(), denied.stderr
            config_path.write_bytes(original_config)
            installed = json.loads(subprocess.check_output(install, cwd=root, timeout=15))
            config_path.unlink()
            assert (root / "installation/http-get.json").read_bytes() == original_config
            server_config = json.loads((root / installed["config"]).read_bytes())["mcpServers"]["repo"]
            request["params"] = {"name": "repo", "arguments": {"owner": "A B", "repo": "project", "dry-run": False}}
            reply = subprocess.check_output([server_config["command"], *server_config["args"]], cwd=root, timeout=15,
                                            input=(json.dumps(request) + "\n").encode())
            assert json.loads(reply)["result"]["structuredContent"] == {"path": expected_path}

            config_path.write_bytes(original_config)
            subprocess.run([*scan, "--operation", "health/get", "--output", "health-inventory"], cwd=root, check=True,
                           capture_output=True, timeout=15)
            health_contract, = (root / "health-inventory/contracts").glob("*.json")
            health_snapshot = json.loads(health_contract.read_bytes())
            health_package = {**package, "id": "health-check", "title": "Check health", "inputs": {"room": {"type": "string"}},
                              "steps": [{"id": "details", "tool": health_snapshot["capability"],
                                         "schema_sha256": health_snapshot["schema_sha256"], "arguments": {"room": {"$input": "room"}}}]}
            health_raw = json.dumps(health_package).encode()
            (root / "health.json").write_bytes(health_raw)
            bundle = [*install[:-1], "suite", "--also", "health.json", hashlib.sha256(health_raw).hexdigest(), "health-inventory"]
            before = Endpoint.paths.copy()
            suite = json.loads(subprocess.check_output(bundle, cwd=root, timeout=15))
            assert [entry["package"] for entry in suite["packages"]] == ["repo", "health-check"] and before == Endpoint.paths
            health_config = (root / "health-inventory/http-get.json").read_bytes()
            config_path.unlink()
            (root / "health-inventory/http-get.json").unlink()
            assert len(list((root / "suite").rglob("run.py"))) == 1
            server_config, = json.loads((root / suite["config"]).read_bytes())["mcpServers"].values()
            rpc = [server_config["command"], *server_config["args"]]
            frames = [{"jsonrpc": "2.0", "id": 0, "method": "tools/list"}, request,
                      {**request, "id": 2, "params": {"name": "health_check", "arguments": {"room": "A 1"}}}]
            wire = "".join(json.dumps(frame) + "\n" for frame in frames).encode()
            replies = subprocess.check_output(rpc, cwd=root, timeout=20, input=wire)
            listing, repo, health = [json.loads(line)["result"] for line in replies.splitlines()]
            assert [tool["name"] for tool in listing["tools"]] == ["repo", "health_check"]
            assert repo["structuredContent"] == {"path": expected_path}
            assert health["structuredContent"] == {"path": "/v1/health/A%201"}
            assert Endpoint.paths[len(before):] == [expected_path, "/v1/health/A%201"]

            installed_repo = root / "suite/repo/http-get.json"
            installed_repo.write_text(json.dumps(changed), encoding="utf-8")
            replies = subprocess.check_output(rpc, cwd=root, timeout=20, input=wire)
            _, repo, health = [json.loads(line)["result"] for line in replies.splitlines()]
            assert repo["isError"] and "契约" in repo["content"][0]["text"]
            assert health["structuredContent"] == {"path": "/v1/health/A%201"}

            (root / "suite/health-check/package.json").write_bytes(health_raw + b"\n")
            rejected = subprocess.run(rpc, cwd=root, timeout=15, input=wire, capture_output=True)
            assert rejected.returncode == 1 and b"SHA-256" in rejected.stderr and not rejected.stdout

            config_path.write_bytes(original_config)
            (root / "health-inventory/http-get.json").write_bytes(health_config)
            releases, pins = [], []
            for name, data in (("repo", raw), ("health-check", health_raw)):
                relative = f"packages/{name}-1.0.0.json"
                pin = hashlib.sha256(data).hexdigest()
                pins.append(pin)
                releases.append({"id": name, "version": "1.0.0", "sha256": pin, "path": relative})
                Endpoint.catalog[f"/catalog/{relative}"] = data
            Endpoint.catalog["/catalog/index.json"] = json.dumps({"format": 1, "packages": releases}).encode()
            base = [*AUTHOR, "catalog-install", "--catalog", f"http://127.0.0.1:{server.server_port}/catalog/",
                    "--catalog-sha256", hashlib.sha256(Endpoint.catalog["/catalog/index.json"]).hexdigest(),
                    "--release", "repo", "1.0.0", pins[0], "inventory"]
            before = len(Endpoint.paths)
            rejected = subprocess.run([*base, "--release", "health-check", "1.0.0", "0" * 64, "health-inventory",
                                       "--output", "wrong-pin"], cwd=root, timeout=15, capture_output=True)
            assert rejected.returncode == 1 and b"SHA-256" in rejected.stderr and not (root / "wrong-pin").exists()
            assert Endpoint.paths[before:] == ["/catalog/index.json"]
            before = len(Endpoint.paths)
            downloaded = json.loads(subprocess.check_output([*base, "--release", "health-check", "1.0.0", pins[1],
                "health-inventory", "--output", "downloaded"], cwd=root, timeout=20))
            assert Endpoint.paths[before:] == ["/catalog/index.json", "/catalog/packages/repo-1.0.0.json",
                                               "/catalog/packages/health-check-1.0.0.json"]
            assert downloaded["manifest_sha256"] == suite["manifest_sha256"]
            assert (root / "downloaded/repo/package.json").read_bytes() == raw
            assert (root / "downloaded/health-check/package.json").read_bytes() == health_raw
            config = json.loads((root / downloaded["config"]).read_bytes())
            installed, = config["mcpServers"].values()
            replies = subprocess.check_output([installed["command"], *installed["args"]], cwd=root, timeout=20, input=wire)
            _, repo, health = [json.loads(line)["result"] for line in replies.splitlines()]
            assert repo["structuredContent"] == {"path": expected_path}
            assert health["structuredContent"] == {"path": "/v1/health/A%201"}
        finally:
            server.shutdown()
    print("OpenAPI intake, offline and catalog MCP installation, pinned releases and isolated drift passed.")


if __name__ == "__main__":
    check()
