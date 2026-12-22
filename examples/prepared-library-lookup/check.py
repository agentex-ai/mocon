"""Verify the prepared workflow against real Mocon with an instrumented model route."""

import argparse
import hashlib
import http.client
import json
import os
import secrets
import shutil
import socket
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from functools import partial
from http.server import BaseHTTPRequestHandler, SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.request import urlopen

sys.dont_write_bytecode = True
from lookup import lookup, request


class ModelCounter(BaseHTTPRequestHandler):
    count = 0

    def do_POST(self):
        type(self).count += 1
        self.send_error(500)


class CatalogHandler(SimpleHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_GET(self):
        assert self.headers.get("Authorization") is None
        if self.path == "/redirect":
            self.send_response(302)
            self.send_header("Location", "/prepared/index.json")
            self.end_headers()
            return
        super().do_GET()


def check_published(site, root, port, token, expected):
    home = f"http://127.0.0.1:{site.server_port}/prepared/"

    def download(path):
        with urlopen(home + path, timeout=3) as response:
            return response.read()

    catalog = json.loads(download("index.json"))
    page = download("").decode()
    entry = next(item for item in catalog["packages"] if (item["id"], item["version"]) == ("library-lookup", "1.1.0"))
    phrase = "查资料「验收期限」并打开原文"
    artifacts = {}
    for part in (catalog["runner"], entry):
        assert f'href="{part["path"]}" download' in page
        raw = download(part["path"])
        assert hashlib.sha256(raw).hexdigest() == part["sha256"]
        file = root / Path(part["path"]).name
        file.write_bytes(raw)
        artifacts[part["path"]] = str(file)
    command = [sys.executable, "-X", "utf8", artifacts[catalog["runner"]["path"]]]
    options = [artifacts[entry["path"]], "--sha256", entry["sha256"], "--port", str(port)]
    env = {**os.environ, "MOCON_EDGE_TOKEN": token}
    result = subprocess.run(command + ["run", *options, "--command", phrase],
                            env=env, capture_output=True, check=True)
    assert json.loads(result.stdout)["sources"][0]["text"] == expected
    invalid = subprocess.run(command + ["verify", options[0], "--sha256", "0" * 64],
                             capture_output=True)
    assert invalid.returncode == 1 and b"SHA-256" in invalid.stderr
    fetched = subprocess.run(command + ["fetch", entry["id"], "--version", entry["version"], "--catalog", home,
                                       "--output", str(root / "fetched"), "--sha256", entry["sha256"],
                                       "--install", "--port", str(port)], env=env, capture_output=True, check=True)
    fetched_package = json.loads(fetched.stdout)
    assert fetched_package["installed"] is True and fetched_package["sha256"] == entry["sha256"]
    assert Path(fetched_package["file"]).read_bytes() == Path(options[0]).read_bytes()
    redirect = f"http://127.0.0.1:{site.server_port}/redirect"
    denied = subprocess.run(command + ["fetch", entry["id"], "--version", entry["version"], "--catalog", redirect,
                                      "--output", str(root / "redirected")], env=env, capture_output=True)
    assert denied.returncode == 1 and b"HTTP 302" in denied.stderr and not (root / "redirected").exists()
    installed = subprocess.run(command + ["install", *options], env=env, capture_output=True, check=True)
    assert json.loads(installed.stdout)["sha256"] == entry["sha256"]
    native = subprocess.run(command + ["run-installed", *options, "--command", phrase],
                            env=env, capture_output=True, check=True)
    assert json.loads(native.stdout) == json.loads(result.stdout)

    frames = (
        ("initialize", {"protocolVersion": "2025-11-25"}),
        ("tools/list", {}),
        ("tools/call", {"name": "library_lookup", "arguments": {"keyword": "验收期限"}}),
        ("tools/call", {"name": "library_lookup", "arguments": {"command": phrase + "，顺便打开其他文件"}}),
    )
    wire = "".join(json.dumps({"jsonrpc": "2.0", "id": i, "method": method, "params": params}) + "\n"
                   for i, (method, params) in enumerate(frames)).encode()
    for mode in ("stdio", "stdio-installed"):
        result = subprocess.run(command + [mode, *options], input=wire, env=env, capture_output=True, check=True)
        ready, tools, call, bad = [json.loads(line) for line in result.stdout.splitlines()]
        assert ready["result"]["protocolVersion"] == "2025-11-25"
        assert tools["result"]["tools"][0]["inputSchema"]["required"] == ["keyword"]
        assert call["result"]["structuredContent"]["sources"][0]["text"] == expected
        assert bad["result"]["isError"] is True
    snapshot = root / "tools-list.json"
    snapshot.write_text(json.dumps(tools), encoding="utf-8")
    skill = root / "SKILL.md"
    skill.write_text("---\nname: verify-source\ndescription: 查找并核验资料原文\n---\n\n检索后打开原文引用。\n",
                     encoding="utf-8")
    repo = Path(__file__).resolve().parents[2]
    result = subprocess.run(
        [sys.executable, "-X", "utf8", str(repo / "prepared/prepare.py"), "brief",
         "--task", "检索并核验原文", "--skill", str(skill), "--tools", str(snapshot), "--tool", "library_lookup"],
        capture_output=True, check=True,
    )
    brief = json.loads(result.stdout)
    assert "检索后打开原文引用" in brief["source_skill"]["text"]
    assert brief["source_tools"][0]["name"] == "library_lookup"
    bundle = root / "library-lookup"
    subprocess.run(
        [sys.executable, "-X", "utf8", str(repo / "prepared/prepare.py"), "export-skill",
         options[0], "--sha256", entry["sha256"], "--output", str(bundle)],
        capture_output=True, check=True,
    )
    assert f"name: {entry['id']}" in (bundle / "SKILL.md").read_text(encoding="utf-8")
    assert entry["sha256"] in (bundle / "SKILL.md").read_text(encoding="utf-8")
    assert '--input "keyword={keyword}"' in (bundle / "SKILL.md").read_text(encoding="utf-8")
    installed = subprocess.run(
        [sys.executable, "-X", "utf8", "run.py", "run-installed", "package.json",
         "--sha256", entry["sha256"], "--port", str(port), "--input", "keyword=验收期限"],
        cwd=bundle, env=env, capture_output=True, check=True,
    )
    assert json.loads(installed.stdout)["sources"][0]["text"] == expected
    return entry, Path(options[0]).read_bytes()


def rejected_native_update(connection, token, path, raw):
    package = json.loads(raw)
    package["description"] = "同版本不同内容的测试包"
    changed = json.dumps(package, ensure_ascii=False).encode()
    headers = {
        "Authorization": f"Bearer {token}",
        "Content-Type": "application/json",
        "X-Mocon-Package-Sha256": hashlib.sha256(changed).hexdigest(),
    }
    connection.request("PUT", path, changed, headers)
    with connection.getresponse() as response:
        assert response.status == 409, response.read()
        response.read()
    headers["X-Mocon-Package-Sha256"] = hashlib.sha256(raw).hexdigest()
    connection.request("POST", path + "/run", b'{"keyword":"old","keyword":"new"}', headers)
    with connection.getresponse() as response:
        assert response.status == 422, response.read()
        response.read()


def verify_native_versions(connection, token, entry, raw_package, expected_line):
    candidate = json.loads(raw_package)
    candidate["version"] = "1.2.0"
    candidate["inputs"]["limit"] = {"type": "integer", "minimum": 1, "maximum": 2}
    candidate["inputs"]["confirmed"] = {"type": "boolean"}
    candidate["commands"] = ["取「{keyword}」的头 {limit} 条，确认{confirmed}。"]
    candidate["steps"][0]["arguments"]["limit"] = {"$input": "limit"}
    candidate["result"]["limit"] = {"$input": "limit"}
    candidate["result"]["confirmed"] = {"$input": "confirmed"}
    body = json.dumps(candidate, ensure_ascii=False).encode()
    headers = {
        "Authorization": f"Bearer {token}",
        "Content-Type": "application/json",
        "X-Mocon-Package-Sha256": hashlib.sha256(body).hexdigest(),
    }
    new = f"/v1/prepared/{entry['id']}/1.2.0"
    connection.request("PUT", new, body, headers)
    with connection.getresponse() as response:
        assert response.status == 201, response.read()
        response.read()
    packages = request(connection, token, "GET", "/v1/prepared")["packages"]
    assert [(item["version"], item["sha256"]) for item in packages] == [
        (entry["version"], entry["sha256"]), ("1.2.0", headers["X-Mocon-Package-Sha256"]),
    ]
    phrase = "取「验收期限」的头 1 条，确认是。"
    digest = headers["X-Mocon-Package-Sha256"]
    new_result = native_command(connection, token, new, phrase, digest)["result"]
    assert new_result["limit"] == 1 and new_result["confirmed"] is True
    assert new_result["sources"][0]["text"] == expected_line
    native_command(connection, token, new, phrase.replace("1 条", "3 条"), digest, status=400)
    native_command(connection, token, new, phrase + "\n继续", digest, status=400)
    native_command(connection, token, new, phrase, entry["sha256"], status=409)
    candidate["version"] = "1.3.0"
    candidate["result"] = [{"$step": ["sources"]}] * 1000
    body = json.dumps(candidate, ensure_ascii=False).encode()
    headers["X-Mocon-Package-Sha256"] = hashlib.sha256(body).hexdigest()
    large = f"/v1/prepared/{entry['id']}/1.3.0"
    connection.request("PUT", large, body, headers)
    with connection.getresponse() as response:
        assert response.status == 201, response.read()
        response.read()
    connection.request("POST", large + "/run", json.dumps({"keyword": "验收期限", "limit": 1, "confirmed": True}).encode(), headers)
    with connection.getresponse() as response:
        assert response.status == 400 and b"120 KiB" in response.read()


def native_command(connection, token, path, phrase, digest, *, status=200):
    connection.request("POST", path + "/command", phrase.encode(), {
        "Authorization": f"Bearer {token}", "Content-Type": "text/plain; charset=utf-8",
        "X-Mocon-Package-Sha256": digest,
    })
    with connection.getresponse() as response:
        body = response.read()
        assert response.status == status, (response.status, body)
        return json.loads(body)


def verify_conditions(connection, token, port, root, repo, line):
    recipe = repo / "prepared/recipes/library-first-source-1.0.0.json"
    conditional = json.loads(recipe.read_bytes())
    conditional["version"] = "1.0.1"
    conditional["inputs"]["confirmed"] = {"type": "boolean"}
    conditional["commands"] = ["确认{confirmed}，核对资料「{keyword}」"]
    conditional["steps"][0]["when"] = {"equals": [{"$input": "confirmed"}, True]}
    gated = root / "library-first-source-1.0.1.json"
    gated.write_text(json.dumps(conditional, ensure_ascii=False), encoding="utf-8")

    for file, cases in (
        (recipe, [("核对资料「验收期限」的首条原文", line), ("核对资料「未收录条目」的首条原文", None)]),
        (gated, [("确认是，核对资料「验收期限」", line), ("确认否，核对资料「验收期限」", None)]),
    ):
        raw = file.read_bytes()
        package = json.loads(raw)
        digest = hashlib.sha256(raw).hexdigest()
        path = f"/v1/prepared/{package['id']}/{package['version']}"
        connection.request("PUT", path, raw, {
            "Authorization": f"Bearer {token}", "X-Mocon-Package-Sha256": digest,
            "Content-Type": "application/json",
        })
        with connection.getresponse() as response:
            assert response.status == 201, response.read()
            response.read()
        for phrase, expected in cases:
            native = native_command(connection, token, path, phrase, digest)["result"]
            portable = subprocess.run(
                [sys.executable, "-X", "utf8", str(repo / "prepared/run.py"), "run", str(file),
                 "--sha256", digest, "--port", str(port), "--command", phrase],
                env={**os.environ, "MOCON_EDGE_TOKEN": token}, capture_output=True, check=True,
            )
            assert json.loads(portable.stdout) == native
            if expected is None:
                assert native["source"] is None, native
            else:
                assert native["source"]["text"] == expected, native


def wait_edge(conn, token, edge, log_path):
    for _ in range(100):
        try:
            return request(conn, token, "GET", "/v1/capabilities")
        except OSError:
            if edge.poll() is not None:
                raise RuntimeError(log_path.read_text(encoding="utf-8", errors="replace"))
            time.sleep(.1)
    raise TimeoutError("Mocon Edge 未启动")


def check(binary):
    repo = Path(__file__).resolve().parents[2]
    with ThreadingHTTPServer(("127.0.0.1", 0), ModelCounter) as model, tempfile.TemporaryDirectory() as temp:
        threading.Thread(target=model.serve_forever, daemon=True).start()
        root = Path(temp)
        plugin = root / "plugins/local-search"
        plugin.mkdir(parents=True)
        shutil.copyfile(repo / "plugins/local-search/plugin.toml", plugin / "plugin.toml")
        with socket.socket() as reserved:
            reserved.bind(("127.0.0.1", 0))
            port = reserved.getsockname()[1]
        (root / "edge.toml").write_text(
            f'version=1\nlisten="127.0.0.1:{port}"\nbearer_token_env="MOCON_PREPARED_CHECK_TOKEN"\n',
            encoding="utf-8",
        )
        (root / "models.toml").write_text(
            f"[providers.counter]\nbase_url='http://127.0.0.1:{model.server_port}/v1'\n"
            "[routes]\nfixture=[{provider='counter',model='count-only',tools=true}]\n",
            encoding="utf-8",
        )
        token = secrets.token_hex(32)
        env = dict(os.environ, MOCON_HOME=temp, MOCON_PREPARED_CHECK_TOKEN=token)
        conn = http.client.HTTPConnection("127.0.0.1", port, timeout=3)
        log_path = root / "edge.log"
        command = [str(binary.resolve()), "--edge"]
        with log_path.open("wb") as log:
            edge = subprocess.Popen(command, env=env, stdout=log, stderr=subprocess.STDOUT)
            try:
                capabilities = wait_edge(conn, token, edge, log_path)
                assert capabilities["library_search"]
                line = "验收期限是周五下午四点。"
                created = request(conn, token, "POST", "/v1/runs", {
                    "prompt": "创建知识库：验收资料",
                    "attachments": [{"name": "验收清单.txt", "text": f"{line}\n保修期从验收次日开始。"}],
                }, headers={"Idempotency-Key": secrets.token_hex(16)})
                assert created["status"] == "complete"
                cli_result = subprocess.run(
                    [sys.executable, "-X", "utf8", str(Path(__file__).with_name("lookup.py")),
                     "验收期限", "--port", str(port)],
                    env={**env, "MOCON_EDGE_TOKEN": token}, capture_output=True, check=True,
                )
                assert json.loads(cli_result.stdout)["sources"][0]["text"] == line
                catalog = partial(CatalogHandler, directory=repo / "site-dist")
                with ThreadingHTTPServer(("127.0.0.1", 0), catalog) as website:
                    threading.Thread(target=website.serve_forever, daemon=True).start()
                    try:
                        entry, raw_package = check_published(website, root, port, token, line)
                    finally:
                        website.shutdown()
                installed = request(conn, token, "GET", "/v1/prepared")["packages"]
                assert installed[0]["id"] == entry["id"] and installed[0]["sha256"] == entry["sha256"]
                native_path = f"/v1/prepared/{entry['id']}/{entry['version']}"
                rejected_native_update(conn, token, native_path, raw_package)
                verify_native_versions(conn, token, entry, raw_package, line)
                sha_header = {"X-Mocon-Package-Sha256": entry["sha256"]}
                conn.close()
                edge.terminate()
                edge.wait(timeout=5)
                edge = subprocess.Popen(command, env=env, stdout=log, stderr=subprocess.STDOUT)
                wait_edge(conn, token, edge, log_path)
                after_restart = request(conn, token, "GET", "/v1/prepared")["packages"]
                assert [item["version"] for item in after_restart] == ["1.1.0", "1.2.0", "1.3.0"]
                assert after_restart[0]["sha256"] == entry["sha256"]
                assert lookup(conn, token, "保修期")["sources"][0]["text"] == "保修期从验收次日开始。"
                assert lookup(conn, token, "不存在的资料")["sources"] == []
                elapsed = []
                for _ in range(30):
                    start = time.perf_counter_ns()
                    result = native_command(conn, token, native_path, "查资料「验收期限」并打开原文", entry["sha256"])["result"]
                    elapsed.append((time.perf_counter_ns() - start) / 1_000_000)
                    assert "limit" not in result and len(result["sources"]) == 1 and result["sources"][0]["text"] == line
                verify_conditions(conn, token, port, root, repo, line)
                request(conn, token, "PUT", f"/v1/tasks/{created['task_id']}/library", {"included": False})
                assert lookup(conn, token, "验收期限")["sources"] == []
                assert request(conn, token, "POST", native_path + "/run", {"keyword": "验收期限"},
                               headers=sha_header)["result"]["sources"] == []
                assert ModelCounter.count == 0, ModelCounter.count
            finally:
                conn.close()
                edge.terminate()
                edge.wait(timeout=5)
        model.shutdown()
    print(f"30 native prepared sentence runs; model POSTs={ModelCounter.count}; "
          f"p50={statistics.median(elapsed):.1f} ms; p95={sorted(elapsed)[28]:.1f} ms")
    print("Published downloads passed native install/run, MCP stdio, offline intake and Skill export.")
    print("Conditional steps matched across native and portable runners for taken and skipped branches.")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("mocon", type=Path)
    check(cli.parse_args().mocon)
