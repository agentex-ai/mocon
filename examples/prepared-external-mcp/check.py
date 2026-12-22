"""Replay a real third-party MCP tool through a prepared workflow.

Run using a Python environment with mcp-server-time==2026.11.27 installed.
"""

import argparse
import asyncio
import hashlib
import http.client
import json
import os
import secrets
import socket
import subprocess
import sys
import tempfile
import threading
import time
from datetime import datetime, timedelta, timezone
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from mcp import ClientSession
from mcp.client.stdio import StdioServerParameters, stdio_client


ROOT = Path(__file__).resolve().parents[2]
CAPABILITY = "mcp.time.convert"
TIMES = {"03:15": (11, 15, 0), "23:55": (7, 55, 1)}
UPSTREAM = ["-m", "mcp_server_time", "--local-timezone", "UTC"]


class ModelCounter(BaseHTTPRequestHandler):
    count = 0

    def do_POST(self):
        type(self).count += 1
        self.send_error(500)


def arguments(clock):
    return {"source_timezone": "UTC", "target_timezone": "Asia/Shanghai", "time": clock}


def assert_conversion(result, clock):
    source = datetime.fromisoformat(result["source"]["datetime"])
    target = datetime.fromisoformat(result["target"]["datetime"])
    assert result["source"]["timezone"] == "UTC"
    assert result["target"]["timezone"] == "Asia/Shanghai"
    assert source.strftime("%H:%M") == clock and source == target
    assert (target.hour, target.minute, (target.date() - source.date()).days) == TIMES[clock]


async def use_sdk(command_args, tool, inputs, env=None):
    params = StdioServerParameters(command=sys.executable, args=command_args, env=env)
    async with stdio_client(params) as (reader, writer):
        async with ClientSession(reader, writer, read_timeout_seconds=15.0) as session:
            await session.initialize()
            catalog = (await session.list_tools()).model_dump(mode="json", by_alias=True, exclude_none=True)
            results = {}
            for clock, value in inputs.items():
                reply = await session.call_tool(tool, value)
                data = reply.model_dump(mode="json", by_alias=True, exclude_none=True)
                assert not data.get("isError"), data
                results[clock] = data["structuredContent"]
                assert_conversion(results[clock], clock)
            return catalog, results


async def use_agent(command_args, tool, env, model, port, reference):
    # Optional test dependency. The downloadable runtime still uses the standard library.
    from agents import Agent, ModelSettings, OpenAIChatCompletionsModel, RunConfig, Runner
    from agents.mcp import MCPServerStdio
    from openai import AsyncOpenAI

    params = {"command": sys.executable, "args": command_args, **({"env": env} if env else {})}
    async with AsyncOpenAI(base_url=f"http://127.0.0.1:{port}/v1", api_key="local", timeout=45, max_retries=0) as client:
        async with MCPServerStdio(params, name=tool, use_structured_content=True) as server:
            agent = Agent(
                name="Time assistant", model=OpenAIChatCompletionsModel(model, client),
                instructions="Use the applicable MCP tool exactly once, with the exact time and timezones requested.",
                model_settings=ModelSettings(temperature=0), mcp_servers=[server],
                tool_use_behavior="stop_on_first_tool",
            )
            for clock, expected in reference.items():
                started = time.monotonic()
                result = await Runner.run(agent, f"把 UTC {clock} 换成上海时间", max_turns=1,
                                          run_config=RunConfig(tracing_disabled=True))
                calls = [item.raw_item for item in result.new_items if item.type == "tool_call_item"]
                assert [call.name for call in calls] == [tool] and len(result.raw_responses) == 1
                arguments_used = json.loads(calls[0].arguments)
                expected_args = (arguments(clock) if tool == "convert_time" else {"time": clock})
                assert arguments_used == expected_args
                assert json.loads(result.final_output) == expected
                usage = result.raw_responses[0].usage
                print(json.dumps({"tool": tool, "time": clock, "model_calls": usage.requests,
                                  "input_tokens": usage.input_tokens, "output_tokens": usage.output_tokens,
                                  "seconds": round(time.monotonic() - started, 3)}), flush=True)


def edge(connection, token, method, path, body=None, digest=None, *, status=200, text=False):
    content_type = "text/plain; charset=utf-8" if text else "application/json"
    headers = {"Authorization": f"Bearer {token}", "Content-Type": content_type}
    if digest:
        headers["X-Mocon-Package-Sha256"] = digest
    connection.request(method, path, body, headers)
    with connection.getresponse() as response:
        raw = response.read()
        assert response.status == status, (response.status, raw)
    return json.loads(raw)


def package(schema_hash, version):
    return {
        "format": 1, "id": "utc-to-shanghai", "version": version, "title": "UTC 转上海时间",
        "description": "按官方 Time MCP 将今天的 UTC 时间换算为上海时间。",
        "inputs": {"time": {"type": "string", "maxLength": 5}},
        "steps": [{
            "id": "time", "tool": CAPABILITY, "schema_sha256": schema_hash,
            "arguments": {**arguments(""), "time": {"$input": "time"}},
        }],
        "result": {"$step": ["time"]},
    }


def encode(value):
    return json.dumps(value, ensure_ascii=False, indent=2).encode()


def wait_edge(conn, token, process, log_path):
    for _ in range(100):
        try:
            edge(conn, token, "GET", "/v1/capabilities")
            return
        except OSError:
            if process.poll() is not None:
                raise RuntimeError(log_path.read_text(encoding="utf-8", errors="replace"))
            time.sleep(.1)
    raise TimeoutError("Mocon Edge did not start")


def portable_check(runner, transcript, agent_model=None, agent_port=8080):
    _, reference = asyncio.run(use_sdk(UPSTREAM, "convert_time", {clock: arguments(clock) for clock in TIMES}))
    env = {name: value for name, value in os.environ.items() if not name.startswith("MOCON_")}
    python = [sys.executable, "-I", "-S", "-X", "utf8"]
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp)
        script = root / "mocon-prepared.py"
        script.write_bytes(runner.read_bytes())
        recipe = root / "package.json"
        recipe.write_bytes((ROOT / "prepared/recipes/utc-to-shanghai-1.1.0.json").read_bytes())
        digest = hashlib.sha256(recipe.read_bytes()).hexdigest()
        config = root / "bindings.json"
        binding = {"program": sys.executable, "args": UPSTREAM.copy(), "tool": "convert_time", "read_only": True}

        def write_binding():
            config.write_bytes(encode({"version": 1, "bindings": {
                CAPABILITY: binding, "mcp.time.now": {**binding, "tool": "get_current_time"},
            }}))

        write_binding()
        command = [*python, str(script)]
        options = [str(recipe), "--bindings", str(config), "--sha256", digest]
        discovery = subprocess.check_output([*command, "contract", CAPABILITY, "--bindings", str(config)],
                                            env=env, timeout=25)
        assert json.loads(discovery) == json.loads(Path(__file__).with_name("contract.json").read_bytes())
        contract = root / "contract.json"
        contract.write_bytes(discovery)
        sentences = {clock: {"command": f"把 UTC {clock} 换成上海时间"} for clock in TIMES}
        replays = root / "replay.json"
        replays.write_bytes(encode([
            {"name": clock, "inputs": {"time": clock}, **sentences[clock], "calls": [
                {"tool": CAPABILITY, "arguments": arguments(clock), "returns": value},
            ], "result": value}
            for clock, value in reference.items()
        ]))
        # prepare.py imports its sibling runner. The isolated switch above tests the shipped runtime.
        author = [sys.executable, "-S", "-X", "utf8", str(ROOT / "prepared/prepare.py")]
        subprocess.run([*author, "review", str(recipe), str(replays), "--contract", str(contract)],
                       env=env, timeout=10, check=True, capture_output=True)
        elapsed = []
        for clock, phrase in sentences.items():
            started = time.perf_counter()
            output = subprocess.check_output([*command, "run", *options, "--command", phrase["command"]],
                                             env=env, timeout=25)
            elapsed.append(time.perf_counter() - started)
            assert json.loads(output) == reference[clock]
        converted = ROOT / "prepared/recipes/datefmt-utc-shanghai-1.0.0.json"
        converted_sha = hashlib.sha256(converted.read_bytes()).hexdigest()
        for clock, expected in reference.items():
            output = subprocess.check_output([
                *command, "run", str(converted), "--bindings", str(config), "--sha256", converted_sha,
                "--command", f"把今日 UTC {clock} 格式化为上海时间戳",
            ], env=env, timeout=25)
            assert json.loads(output) == expected["target"]["datetime"]
        tokyo = ROOT / "prepared/recipes/dotnet-tokyo-time-report-1.0.0.json"
        tokyo_sha = hashlib.sha256(tokyo.read_bytes()).hexdigest()
        zone = timezone(timedelta(hours=9))
        for clock, expected in reference.items():
            before = datetime.now(timezone.utc)
            output = subprocess.check_output([
                *command, "run", str(tokyo), "--bindings", str(config), "--sha256", tokyo_sha,
                "--command", f"把今日 UTC {clock} 换成东京时间并显示东京现在的时间",
            ], env=env, timeout=25)
            value = json.loads(output)
            tokyo_time = datetime.fromisoformat(expected["source"]["datetime"]).astimezone(zone)
            assert value["converted"] == tokyo_time.isoformat()
            now = datetime.fromisoformat(value["now"])
            assert now.utcoffset() == zone.utcoffset(now)
            assert before - timedelta(seconds=2) <= now <= datetime.now(timezone.utc) + timedelta(seconds=2)
        exported = [*python[1:], str(script), "stdio", *options]
        typed = {clock: {"time": clock} for clock in TIMES}
        catalog, results = asyncio.run(use_sdk(exported, "utc_to_shanghai", typed, {}))
        assert catalog["tools"][0]["inputSchema"]["required"] == ["time"] and results == reference
        if agent_model:
            asyncio.run(use_agent(exported, "utc_to_shanghai", {}, agent_model, agent_port, reference))

        bundle = root / "utc-to-shanghai"
        subprocess.run([*author, "export-skill", str(recipe), "--sha256", digest, "--contract", str(contract),
                        "--output", str(bundle), "--portable"], env=env, timeout=10, check=True, capture_output=True)
        assert '--bindings "BINDINGS_FILE"' in (bundle / "SKILL.md").read_text(encoding="utf-8")
        output = subprocess.check_output([*python, str(bundle / "run.py"), "run", str(bundle / "package.json"),
                                          "--bindings", str(config), "--sha256", digest,
                                          "--input", "time=23:55"], env=env, timeout=25)
        assert json.loads(output) == reference["23:55"]

        live_export = root / "agent/.opencode/skills/dotnet-tokyo-time-report"
        export = [*author, "export-skill", str(tokyo), "--sha256", tokyo_sha, "--bindings", str(config)]
        subprocess.run([*export, "--output", str(live_export)], env=env, timeout=25, check=True, capture_output=True)
        assert (live_export / "package.json").read_bytes() == tokyo.read_bytes()
        assert {file.name for file in live_export.iterdir()} == {"SKILL.md", "package.json", "run.py"}
        assert '"SKILL_DIR/run.py" run "SKILL_DIR/package.json"' in (live_export / "SKILL.md").read_text(encoding="utf-8")
        output = subprocess.check_output([*python, str(live_export / "run.py"), "run", str(live_export / "package.json"),
                                          "--bindings", str(config), "--sha256", tokyo_sha,
                                          "--input", "time=23:55"], env=env, timeout=25)
        expected = reference["23:55"]["source"]["datetime"]
        assert json.loads(output)["converted"] == datetime.fromisoformat(expected).astimezone(zone).isoformat()

        config_command = [*author, "mcp-config", *options]
        fragment = json.loads(subprocess.check_output(config_command, env=env, timeout=25))
        server = fragment["mcpServers"]["utc-to-shanghai"]
        assert server["command"] == sys.executable
        open_code = json.loads(subprocess.check_output([*config_command, "--format", "opencode"], env=env, timeout=25))
        assert open_code["mcp"]["utc-to-shanghai"] == {"type": "local", "command": [server["command"], *server["args"]]}
        catalog, results = asyncio.run(use_sdk(server["args"], "utc_to_shanghai", {"23:55": {"time": "23:55"}}, {}))
        assert catalog["tools"][0]["inputSchema"]["required"] == ["time"] and results == {"23:55": reference["23:55"]}

        binding["args"][-1] = "Asia/Tokyo"
        write_binding()
        denied = subprocess.run([*command, "run", *options, "--command", sentences["23:55"]["command"]],
                                env=env, timeout=25, capture_output=True)
        assert denied.returncode == 1 and not denied.stdout and "契约已变更" in denied.stderr.decode()
        rejected_export = root / "rejected/dotnet-tokyo-time-report"
        denied = subprocess.run([*export, "--output", str(rejected_export)], env=env, timeout=25, capture_output=True)
        assert denied.returncode == 1 and not rejected_export.exists() and "固定契约" in denied.stderr.decode()
        denied = subprocess.run(config_command, env=env, timeout=25, capture_output=True)
        assert denied.returncode == 1 and not denied.stdout and "固定契约" in denied.stderr.decode()
        if transcript:
            transcript.mkdir(parents=True, exist_ok=True)
            for file in (contract, replays, recipe):
                (transcript / file.name).write_bytes(file.read_bytes())
    print(f"Portable Time MCP contract, isolated Python CLI, stdio and Skill export passed. "
          f"Contract drift rejected. Cold CLI latency {min(elapsed):.2f}–{max(elapsed):.2f} s (two cases).")


def run_check(binary, transcript, candidate=None, agent_model=None, agent_port=8080):
    override = json.loads(candidate.read_bytes()) if candidate else None
    assert override is None or (override["id"] == "utc-to-shanghai" and override["version"] in {"1.0.0", "1.1.0"})
    legacy = override is not None and override["version"] == "1.0.0"
    source_tools, reference = asyncio.run(use_sdk(UPSTREAM, "convert_time", {clock: arguments(clock) for clock in TIMES}))
    assert any(tool["name"] == "convert_time" for tool in source_tools["tools"])
    # Windows can retain a test log handle briefly after the child server exits.
    with ThreadingHTTPServer(("127.0.0.1", 0), ModelCounter) as model, tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as temp:
        threading.Thread(target=model.serve_forever, daemon=True).start()
        root = Path(temp)
        plugin = root / "plugins/prepared-time"
        plugin.mkdir(parents=True)
        manifest = plugin / "plugin.toml"
        manifest.write_text(
            'version=1\ntitle="Time MCP"\ndescription="外部只读时区服务"\ninstructions="换算时区。"\n'
            '[mcp_server]\ntools=["convert_time"]\n[mcp_server.stdio]\n'
            f"program={json.dumps(sys.executable, ensure_ascii=False)}\nargs={json.dumps(UPSTREAM)}\n",
            encoding="utf-8",
        )
        (root / "prepared-mcp.toml").write_text(
            f'version=1\n[bindings."{CAPABILITY}"]\nworkflow="prepared-time"\n'
            'tool="convert_time"\nread_only=true\n',
            encoding="utf-8",
        )
        with socket.socket() as probe:
            probe.bind(("127.0.0.1", 0))
            port = probe.getsockname()[1]
        (root / "edge.toml").write_text(
            f'version=1\nlisten="127.0.0.1:{port}"\nbearer_token_env="MOCON_EXTERNAL_CHECK_TOKEN"\n',
            encoding="utf-8",
        )
        (root / "models.toml").write_text(
            f"[providers.counter]\nbase_url='http://127.0.0.1:{model.server_port}/v1'\n"
            "[routes]\nfixture=[{provider='counter',model='count-only',tools=true}]\n",
            encoding="utf-8",
        )
        token = secrets.token_hex(32)
        env = dict(os.environ, MOCON_HOME=temp, MOCON_EXTERNAL_CHECK_TOKEN=token)
        command = [str(binary.resolve()), "--edge"]
        log_path = root / "edge.log"
        with log_path.open("wb") as log:
            process = subprocess.Popen(command, env=env, stdout=log, stderr=subprocess.STDOUT)
            conn = http.client.HTTPConnection("127.0.0.1", port, timeout=12)
            try:
                wait_edge(conn, token, process, log_path)
                path = f"/v1/prepared/mcp/{CAPABILITY}/contract"
                snapshot = edge(conn, token, "GET", path)
                assert snapshot["tool"]["annotations"]["readOnlyHint"] is True
                assert snapshot["tool"]["name"] == "convert_time"
                contract = root / "contract.json"
                contract.write_bytes(encode(snapshot))
                listing = root / "tools-list.json"
                listing.write_bytes(encode(source_tools))
                replays = root / "replay.json"
                replays.write_bytes(encode([
                    {"name": clock, "inputs": {"time": clock}, "calls": [
                        {"tool": CAPABILITY, "arguments": arguments(clock), "returns": result},
                    ], "result": result}
                    for clock, result in reference.items()
                ]))
                author = [sys.executable, "-X", "utf8", str(ROOT / "prepared/prepare.py")]
                brief = subprocess.run(
                    author + ["brief", "--task", "UTC 转上海时间", "--tools", str(listing), "--tool", "convert_time",
                              "--contract", str(contract), "--samples", str(replays)],
                    capture_output=True, check=True,
                )
                assert json.loads(brief.stdout)["available_capabilities"][CAPABILITY]["schema_sha256"] == snapshot["schema_sha256"]

                recipe = candidate if legacy else ROOT / "prepared/recipes/utc-to-shanghai-1.0.0.json"
                body = recipe.read_bytes()
                if not legacy:
                    assert json.loads(body) == package(snapshot["schema_sha256"], "1.0.0")
                digest = hashlib.sha256(body).hexdigest()
                reviewed = subprocess.run(author + ["review", str(recipe), str(replays), "--contract", str(contract)],
                                          capture_output=True, check=True)
                assert json.loads(reviewed.stdout)["passed"] == len(TIMES)
                edge(conn, token, "PUT", "/v1/prepared/utc-to-shanghai/1.0.0", body, digest, status=201)
                for clock in TIMES:
                    actual = edge(conn, token, "POST", "/v1/prepared/utc-to-shanghai/1.0.0/run",
                                  encode({"time": clock}), digest)["result"]
                    assert_conversion(actual, clock)
                    assert actual["time_difference"] == reference[clock]["time_difference"]
                rejected = encode(package("0" * 64, "1.0.1"))
                rejected_sha = hashlib.sha256(rejected).hexdigest()
                edge(conn, token, "PUT", "/v1/prepared/utc-to-shanghai/1.0.1", rejected, rejected_sha, status=201)
                error = edge(conn, token, "POST", "/v1/prepared/utc-to-shanghai/1.0.1/run",
                             encode({"time": "03:15"}), rejected_sha, status=409)
                assert "契约已变更" in error["error"]

                bundle = root / "utc-to-shanghai"
                subprocess.run(author + ["export-skill", str(recipe), "--contract", str(contract),
                                         "--sha256", digest, "--output", str(bundle)],
                               capture_output=True, check=True)
                assert digest in (bundle / "SKILL.md").read_text(encoding="utf-8")
                # The independent SDK uses the exact thin script and package shipped in the export.
                exported = ["-X", "utf8", str(bundle / "run.py"), "stdio-installed", str(bundle / "package.json"),
                            "--sha256", digest, "--port", str(port)]
                agent_env = {"MOCON_EDGE_TOKEN": token}
                sdk_catalog, _ = asyncio.run(use_sdk(
                    exported, "utc_to_shanghai", {clock: {"time": clock} for clock in TIMES}, agent_env,
                ))
                assert sdk_catalog["tools"][0]["inputSchema"]["required"] == ["time"]

                sent_recipe = candidate if override is not None and not legacy else ROOT / "prepared/recipes/utc-to-shanghai-1.1.0.json"
                sent_raw = sent_recipe.read_bytes()
                sent_hash = hashlib.sha256(sent_raw).hexdigest()
                sent_path = "/v1/prepared/utc-to-shanghai/1.1.0"
                edge(conn, token, "PUT", sent_path, sent_raw, sent_hash, status=201)
                sentences = {clock: {"command": f"把 UTC {clock} 换成上海时间"} for clock in TIMES}
                sent_replays = root / "sentence-replay.json"
                sent_replays.write_bytes(encode([
                    {**case, "command": sentences[case["name"]]["command"]}
                    for case in json.loads(replays.read_bytes())
                ]))
                subprocess.run(author + ["review", str(sent_recipe), str(sent_replays), "--contract", str(contract)],
                               capture_output=True, check=True)
                for clock, values in sentences.items():
                    result = edge(conn, token, "POST", sent_path + "/command",
                                  values["command"].encode(), sent_hash, text=True)["result"]
                    assert result == reference[clock]
                edge(conn, token, "POST", sent_path + "/command", "把 UTC 23:55 换成东京时间".encode(),
                     sent_hash, status=400, text=True)
                sent_exported = ["-X", "utf8", str(bundle / "run.py"), "stdio-installed", str(sent_recipe),
                                 "--sha256", sent_hash, "--port", str(port)]
                typed = {clock: {"time": clock} for clock in TIMES}
                sent_catalog, sent_results = asyncio.run(use_sdk(sent_exported, "utc_to_shanghai", typed, agent_env))
                assert sent_catalog["tools"][0]["inputSchema"]["required"] == ["time"] and sent_results == reference
                if agent_model:
                    asyncio.run(use_agent(UPSTREAM, "convert_time", None, agent_model, agent_port, reference))
                    asyncio.run(use_agent(exported, "utc_to_shanghai", agent_env, agent_model, agent_port, reference))
                    asyncio.run(use_agent(sent_exported, "utc_to_shanghai", agent_env, agent_model, agent_port, reference))

                # A real upstream setting changes the contract while the installed package stays pinned.
                conn.close()
                process.terminate()
                process.wait(timeout=5)
                manifest.write_text(manifest.read_text(encoding="utf-8").replace('"UTC"', '"Asia/Tokyo"'),
                                    encoding="utf-8")
                process = subprocess.Popen(command, env=env, stdout=log, stderr=subprocess.STDOUT)
                wait_edge(conn, token, process, log_path)
                changed = edge(conn, token, "GET", path)
                assert changed["schema_sha256"] != snapshot["schema_sha256"]
                assert changed["tool"]["inputSchema"]["properties"]["source_timezone"]["default"] == "Asia/Tokyo"
                denied = edge(conn, token, "POST", "/v1/prepared/utc-to-shanghai/1.0.0/run",
                              encode({"time": "03:15"}), digest, status=409)
                assert "契约已变更" in denied["error"]
                denied = edge(conn, token, "POST", sent_path + "/command", sentences["03:15"]["command"].encode(),
                              sent_hash, status=409, text=True)
                assert "契约已变更" in denied["error"]
                assert ModelCounter.count == 0
                if transcript:
                    transcript.mkdir(parents=True, exist_ok=True)
                    for file in (contract, listing, replays, recipe, sent_replays, sent_recipe):
                        (transcript / file.name).write_bytes(file.read_bytes())
            finally:
                conn.close()
                process.terminate()
                process.wait(timeout=5)
        model.shutdown()
    print("Official Time MCP direct, native prepared and SDK-export paths agree. Contract drift rejected. Model POSTs=0.")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("mocon", type=Path, nargs="?")
    cli.add_argument("--transcript", type=Path)
    cli.add_argument("--candidate", type=Path, help="check a drafted utc-to-shanghai 1.0.0 or 1.1.0 package")
    cli.add_argument("--agent-model", help="also compare through OpenAI Agents SDK and a local model")
    cli.add_argument("--agent-port", type=int, default=8080)
    cli.add_argument("--portable-only", action="store_true", help="check the runner directly without starting Mocon")
    cli.add_argument("--runner", type=Path, default=ROOT / "prepared/run.py", help="runner script for --portable-only")
    args = cli.parse_args()
    if args.portable_only:
        portable_check(args.runner, args.transcript, args.agent_model, args.agent_port)
    elif args.mocon:
        run_check(args.mocon, args.transcript, args.candidate, args.agent_model, args.agent_port)
    else:
        cli.error("provide a Mocon binary or --portable-only")
