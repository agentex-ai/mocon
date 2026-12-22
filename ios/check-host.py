"""Exercise the iOS C interfaces with a GGUF or a system inference fixture."""
import argparse
import base64
import ctypes as c
import json
import os
import secrets
import shutil
import socket
import subprocess
import tempfile
import threading
import time
from contextlib import ExitStack
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.error import HTTPError
from urllib.parse import parse_qsl, urlencode, urlsplit, urlunsplit
from urllib.request import Request, urlopen


PHOTO = (
    "/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAgGBgcGBQgHBwcJCQgKDBQNDAsLDBkSEw8UHRofHh0aHBwgJC4n"
    "ICIsIxwcKDcpLDAxNDQ0Hyc5PTgyPC4zNDL/2wBDAQkJCQwLDBgNDRgyIRwhMjIyMjIyMjIyMjIyMjIy"
    "MjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjL/wAARCAAMABADASIAAhEBAxEB/8QAFQAB"
    "AQAAAAAAAAAAAAAAAAAAAAb/xAAUEAEAAAAAAAAAAAAAAAAAAAAA/8QAFQEBAQAAAAAAAAAAAAAAAAAA"
    "Agb/xAAUEQEAAAAAAAAAAAAAAAAAAAAA/9oADAMBAAIRAxEAPwCCABPv/9k="
)

PROJECT_TASK = """创建共享网页平台：做一个共享设备台账。
验收：点击「登记测试设备」，应出现「登记成功」
验收：在新浏览器会话中打开页面，应看到「登记成功」"""
PROJECT_SOURCE = """```index.html
<!doctype html><meta charset="utf-8">
<button disabled>登记测试设备</button><p aria-live="polite">读取台账</p>
<script src="app.js" defer></script>
```
```app.js
const button = document.querySelector('button');
const status = document.querySelector('p');
const path = '/_mocon/state';
const show = ({data}) => { status.textContent = data.serial ? '登记成功' : '等待登记'; };
const read = async () => (await fetch(path)).json();
read().then(snapshot => { show(snapshot); button.disabled = false; });
button.onclick = async () => {
  const {revision} = await read();
  const result = await fetch(path, {method: 'PUT', headers: {'Content-Type': 'application/json'},
    body: JSON.stringify({revision, data: {serial: 'BROWSER-42'}})});
  show(await result.json());
};
```
```mocon-state.json
{"serial":null}
```
"""


def wait_for(read, seconds=30):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        result = read()
        if result:
            return result
        time.sleep(.1)
    raise AssertionError("Expected state was not reached")


def bind(library, name, result, *args):
    fn = getattr(library, name)
    fn.restype = result
    fn.argtypes = args
    return fn


def relay_port():
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        return listener.getsockname()[1]


def launch(stack, binary, root, log, *args, invite=None):
    env = dict(os.environ, MOCON_HOME=str(root))
    env.pop("MOCON_EDGE_TOKEN", None)
    with log.open("wb") as out:
        process = subprocess.Popen(
            [str(binary), *args], env=env, stdout=out, stderr=subprocess.STDOUT,
            stdin=subprocess.PIPE if invite else subprocess.DEVNULL,
            creationflags=subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0,
        )

    def stop():
        if process.poll() is None:
            process.terminate()
            process.wait(timeout=10)

    stack.callback(stop)
    if invite:
        process.stdin.write((invite + "\n").encode())
        process.stdin.close()

    def line(prefix):
        if process.poll() is not None:
            raise RuntimeError(f"Service exited. See {log}")
        return next((line for line in log.read_text(encoding="utf8", errors="replace").splitlines()
                     if line.startswith(prefix)), None)

    return line, stop


def main(args):
    text, pointer, integer = c.c_char_p, c.c_void_p, c.c_int32
    rust = c.CDLL(str(args.worker.resolve()))
    model = c.CDLL(str(args.model_bridge.resolve()))
    pair = bind(rust, "mocon_workspace_pair", pointer, text, text)
    open_workspace = bind(rust, "mocon_workspace_open", pointer, text)
    close_workspace = bind(rust, "mocon_workspace_close", None, pointer)
    request = bind(rust, "mocon_workspace_request", pointer, pointer, text, text, text)
    edit_task = bind(rust, "mocon_workspace_edit_task", pointer, pointer, text, text)
    upload_library = bind(rust, "mocon_workspace_upload_library_document", pointer, pointer, text)
    read_source = bind(rust, "mocon_workspace_library_source", pointer, pointer, text, text)
    if args.web_render:
        open_project = bind(rust, "mocon_workspace_open_project", pointer, pointer, text, c.c_uint32)
        close_project = bind(rust, "mocon_workspace_close_project", None, pointer, text)
    free = bind(rust, "mocon_workspace_free", None, pointer)
    relay_proxy = bind(rust, "mocon_workspace_relay_proxy", pointer, pointer) if args.webrtc else None
    start_worker = bind(rust, "mocon_workspace_start_worker", pointer, pointer, text, c.c_uint16, text, text)
    worker_stop = bind(rust, "mocon_worker_stop", None, pointer)
    worker_status = bind(rust, "mocon_worker_status", integer, pointer)
    worker_destroy = bind(rust, "mocon_worker_destroy", None, pointer)
    start_model = bind(model, "mocon_model_start", pointer, text, text)
    model_port = bind(model, "mocon_model_port", integer, pointer)
    model_stop = bind(model, "mocon_model_stop", None, pointer)
    model_destroy = bind(model, "mocon_model_destroy", None, pointer)
    if args.system_fixture:
        canceled = c.CFUNCTYPE(integer, pointer)
        reply_type = c.CFUNCTYPE(pointer, text, canceled, pointer)
        start_system = bind(model, "mocon_model_start_system", pointer, reply_type, text)
        crt = c.CDLL("ucrtbase.dll" if os.name == "nt" else None)
        strdup = bind(crt, "_strdup" if os.name == "nt" else "strdup", pointer, text)

        @reply_type
        def system_reply(request, canceled, context):
            if canceled(context):
                return None
            wire = json.loads(request)
            if any(message["role"] == "tool" for message in wire["messages"]):
                # ponytail: let the real handoff cancel the unfinished phone inference.
                deadline = time.monotonic() + 25
                while not canceled(context) and time.monotonic() < deadline:
                    time.sleep(.05)
                return None
            assert any(tool["function"]["name"] == "draft_artifact" for tool in wire["tools"])
            message = {"role": "assistant", "tool_calls": [{
                "id": "call_fixture", "type": "function", "function": {
                    "name": "draft_artifact", "arguments": '{"name":"handset.md","content":"IOS_HOST_RESUMED"}',
                },
            }]}
            return strdup(json.dumps({"choices": [{"message": message, "finish_reason": "tool_calls"}]}).encode())

    def read(raw):
        assert raw
        try:
            return json.loads(c.string_at(raw))
        finally:
            free(raw)

    home_called = threading.Event()
    finish_home = threading.Event()

    class HomeModel(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def do_POST(self):
            request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            if request["model"] == "pc-fixture":
                assert any(message["role"] == "tool" and message["tool_call_id"] == "call_fixture"
                           and "handset.md" in message["content"] for message in request["messages"])
                self.completion({"role": "assistant", "content": "PC continued the same run."})
                return
            if args.web_render and any(
                message["role"] == "user" and PROJECT_TASK in message["content"]
                for message in request["messages"]
            ):
                tool_results = [message for message in request["messages"] if message["role"] == "tool"]
                if tool_results:
                    self.completion({"role": "assistant", "content": "已提交共享设备台账。"})
                else:
                    tool_call = {"id": "ios_project", "type": "function", "function": {
                        "name": "draft_artifact",
                        "arguments": json.dumps({"name": "equipment.zip", "content": PROJECT_SOURCE}),
                    }}
                    self.completion({"role": "assistant", "tool_calls": [tool_call]}, "tool_calls")
                return
            home_called.set()
            finish_home.wait(180)
            try:
                self.send_error(503)
            except ConnectionError:
                pass

        def completion(self, message, finish="stop"):
            body = json.dumps({"choices": [{"index": 0, "message": message, "finish_reason": finish}]}).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

    output = Path(tempfile.mkdtemp(prefix="mocon-ios-host-", dir=args.logs))
    print("Local test data:", output, flush=True)
    with ExitStack() as stack:
        home_model = ThreadingHTTPServer(("127.0.0.1", 0), HomeModel)
        threading.Thread(target=home_model.serve_forever, daemon=True).start()
        stack.callback(home_model.server_close)
        stack.callback(home_model.shutdown)
        stack.callback(finish_home.set)
        home = output / "home"
        local = output / "local"
        home.mkdir()
        local.mkdir()
        (home / "edge.toml").write_text(
            'version=1\nlisten="127.0.0.1:0"\nbearer_token_env="MOCON_EDGE_TOKEN"\n', encoding="utf8")
        (home / "models.toml").write_text(
            f'[providers.local]\nbase_url="http://127.0.0.1:{home_model.server_port}/v1"\n'
            '[routes]\nlocal=[{provider="local",model="fixture",tools=true,vision=true}]\n', encoding="utf8")
        plugins = home / "plugins"
        bundled_plugins = Path(__file__).resolve().parents[1] / "plugins"
        shutil.copytree(bundled_plugins / "local-search", plugins / "local-search")
        if args.web_render:
            shutil.copytree(args.web_render, plugins / "web-render")
            shutil.copytree(bundled_plugins / "software", plugins / "software")
        relay_listener_port = relay_port()
        relay, stop_relay = launch(stack, args.mocon, output / "relay", output / "relay.log",
                                   "--relay", "127.0.0.1", str(relay_listener_port))
        setup = wait_for(lambda: relay("mocon://relay?"))
        node, _ = launch(stack, args.mocon, home, output / "home.log", "--connect", "--relay", invite=setup)
        invite = wait_for(lambda: node("mocon://pair?"))
        admin = wait_for(lambda: node("Mocon edge listening at ")).removeprefix("Mocon edge listening at ")
        token = (home / "edge-admin.token").read_text(encoding="utf8").strip()
        if args.webrtc:
            # ponytail: use the existing invitation's remote route to isolate WebRTC from LAN fallback.
            remote = urlsplit(invite)
            query = [(key, value) for key, value in parse_qsl(remote.query) if key not in {"lan", "lan_pin"}]
            invite = urlunsplit(remote._replace(query=urlencode(query)))
        credential = read(pair(invite.encode(), b"iOS C ABI check"))
        assert "data" in credential, credential.get("error")
        if args.webrtc:
            assert "lan" not in credential["data"]
        pairing = json.dumps(credential["data"]).encode()
        device = credential["data"]["device_id"]
        workspace = open_workspace(pairing)
        assert workspace
        assert "error" in read(request(workspace, b"v1/../health", None, None))

        def call(path, body=None, key=b""):
            result = read(request(workspace, f"v1/{path}".encode(),
                                  None if body is None else json.dumps(body).encode(), key or None))
            assert "data" in result, result.get("error")
            return result["data"]

        def embedded(stage):
            bearer = secrets.token_hex(32).encode()
            context = (start_system(system_reply, bearer) if args.system_fixture
                       else start_model(str(args.gguf.resolve()).encode(), bearer))
            assert context, "Model failed to start"
            stage.callback(model_destroy, context)

            def ready():
                port = model_port(context)
                assert port >= 0, f"Model failed during startup, state {port}"
                return port

            port = wait_for(ready, 90)
            probe = Request(f"http://127.0.0.1:{port}/v1/chat/completions",
                            data=b"{}", headers={"Content-Type": "application/json"})
            try:
                urlopen(probe, timeout=5)
            except HTTPError as error:
                assert error.code == 401
            else:
                raise AssertionError("Embedded inference accepted an unauthenticated request")
            worker = start_worker(workspace, str(local).encode(), port, b"local", bearer)
            assert worker
            stage.callback(worker_destroy, worker)
            wait_for(lambda: any(w["device"]["id"] == device for w in call("workers")["workers"]))
            return context, worker, port, bearer

        try:
            run = call("runs", {"prompt": "请立即保存 Markdown 文件 handset.md，文件正文只写「IOS_HOST_RESUMED」。保存后确认文件已生成。",
                                "generic": True, "model": "local"}, b"mobile-new-run")
            assert home_called.wait(10)
            path = "runs/" + run["id"]

            def handoff(key):
                return call(path + "/handoff", {"target_device_id": device,
                                               "expected_rev": call(path)["revision"]}, key)

            with ExitStack() as first:
                context, worker, _, _ = embedded(first)
                assert handoff(b"mobile-first-handoff")["executor"]["device_id"] == device
                worker_stop(worker)
                model_stop(context)
                wait_for(lambda: worker_status(worker) == 1)
                released = wait_for(lambda: state if (state := call(path))["status"] == "interrupted" else None)
                assert released["id"] == run["id"] and "executor" not in released
                assert not call("workers")["workers"]
                wait_for(lambda: model_port(context) == -2)
            print("Paired, took over the shared run, and released its execution lease.", flush=True)

            close_workspace(workspace)
            workspace = open_workspace(pairing)
            assert workspace, "Could not restore pairing"
            with ExitStack() as second:
                context, worker, port, bearer = embedded(second)
                if args.system_fixture:
                    code_request = Request(f"{admin}/v1/devices/invite", data=b"{}",
                                           headers={"Authorization": f"Bearer {token}", "Content-Type": "application/json"})
                    with urlopen(code_request, timeout=8) as response:
                        code = json.load(response)["code"]
                    pc_url = urlsplit(invite)
                    pc_query = dict(parse_qsl(pc_url.query), code=code)
                    pc_invite = urlunsplit(pc_url._replace(query=urlencode(pc_query)))
                    pc = output / "pc"
                    pc.mkdir()
                    (pc / "models.toml").write_text(
                        f'[providers.local]\nbase_url="http://127.0.0.1:{home_model.server_port}/v1"\n'
                        '[routes]\nlocal=[{provider="local",model="pc-fixture",tools=true}]\n', encoding="utf8")
                    launch(second, args.mocon, pc, output / "pc.log", "--worker", invite=pc_invite)
                    target = wait_for(lambda: next((entry for entry in call("workers")["workers"]
                                                    if entry["device"]["id"] != device and "local" in entry["models"]), None))
                assert handoff(b"mobile-resumed-handoff")["id"] == run["id"]

                if args.system_fixture:
                    def checkpoint():
                        state = call(path)
                        assert state["status"] == "running", state.get("error")
                        return state if state["artifacts"] else None

                    observed = wait_for(checkpoint, seconds=20)
                    assert observed["executor"]["device_id"] == device
                    choice = {"target_device_id": target["device"]["id"], "expected_rev": observed["revision"],
                              "expected_execution": observed["execution_id"]}
                    moved = call(path + "/handoff", choice, b"iphone-select-pc")
                    assert moved["id"] == observed["id"] and moved["executor"]["device_id"] == choice["target_device_id"]
                    old_choice = dict(choice, target_device_id=device)
                    stale = read(request(workspace, f"v1/{path}/handoff".encode(), json.dumps(old_choice).encode(),
                                         b"iphone-stale-execution"))
                    assert stale["status"] == 409

                def completed():
                    state = call(path)
                    assert state["status"] != "failed", state.get("error")
                    return state if state["status"] == "complete" else None

                finished = wait_for(completed, 120)
                assert finished["id"] == run["id"] and finished["task_id"] == run["task_id"]
                assert len(finished["artifacts"]) == 1
                assert finished["artifacts"][0]["name"] == "handset.md"
                assert finished["artifacts"][0]["content"] == "IOS_HOST_RESUMED"
                if args.system_fixture:
                    assert finished["reply"] == "PC continued the same run."
                    worker_stop(worker)
                    model_stop(context)
                    wait_for(lambda: model_port(context) == -2, 8)
                else:
                    stream = Request(f"http://127.0.0.1:{port}/v1/chat/completions", data=json.dumps({
                        "model": "mocon-on-device", "stream": True, "max_tokens": 512,
                        "messages": [{"role": "user", "content": "从 1 到 300 逐行列出数字，每行只写数字。"}],
                    }).encode(), headers={"Authorization": "Bearer " + bearer.decode(),
                                          "Content-Type": "application/json"})
                    with urlopen(stream, timeout=15) as response:
                        assert response.readline().startswith(b"data:")
                        worker_stop(worker)
                        model_stop(context)
                        wait_for(lambda: model_port(context) == -2, 8)
            if args.system_fixture:
                print("Handed the live iOS run and its saved tool result to a separate PC worker. The old execution was rejected.", flush=True)
            else:
                print("Restored the pairing, resumed the same run, and saved one file with the embedded GGUF.", flush=True)

            task = run["task_id"]
            first = call("tasks?pinned_first=true")
            cursor = first["sync_cursor"]
            assert first["tasks"][0]["id"] == task
            assert call("tasks/" + task)["editable"]

            def changes(after):
                return f"v1/sync?generation={after['generation']}&after_seq={after['next_after_seq']}".encode()

            def edit(body):
                return read(edit_task(workspace, task.encode(), json.dumps(body).encode()))

            renamed = edit({"title": "iPhone inspection", "pinned": True})["data"]["task"]
            assert renamed["title"] == "iPhone inspection" and renamed["pinned"]
            delta = read(request(workspace, changes(cursor), None, None))["data"]
            assert any(change["task_id"] == task and "run_id" not in change for change in delta["changes"])
            assert not read(request(workspace, changes(delta), None, None))["data"]["changes"]
            assert call("tasks?pinned=true")["tasks"][0]["id"] == task
            assert edit({"archived": True})["data"]["task"]["archived"]
            assert not call("tasks")["tasks"]
            assert call("tasks?archived=true")["tasks"][0]["id"] == task
            assert call("tasks/" + task)["runs"][0]["id"] == run["id"]
            assert call(path)["artifacts"][0]["content"] == "IOS_HOST_RESUMED"
            restored = edit({"archived": False, "pinned": False})["data"]["task"]
            assert not restored["archived"] and not restored["pinned"]
            invalid = read(edit_task(workspace, b"../runs", b'{"title":"invalid"}'))
            assert "error" in invalid and invalid["status"] is None
            reset = read(request(workspace, changes(dict(delta, generation="0" * 32)), None, None))
            assert reset["status"] == 409
            print("Verified iOS task editing, filtered lists, original run identity and incremental cursors.", flush=True)

            if relay_proxy:
                free(wait_for(lambda: relay_proxy(workspace), seconds=40))
                stop_relay()
                with socket.socket() as probe:
                    probe.settimeout(2)
                    assert probe.connect_ex(("127.0.0.1", relay_listener_port)) != 0
                assert call(path)["id"] == run["id"]
                assert edit({"title": "iPhone via WebRTC"})["data"]["task"]["id"] == task
                assert any(item["id"] == task and item["title"] == "iPhone via WebRTC"
                           for item in call("tasks")["tasks"])
                print("Verified ordinary iOS workspace reads and writes over WebRTC after relay shutdown.", flush=True)

            original = call("runs", {"prompt": "Photograph the project label", "model": "local", "generic": True},
                            b"iphone-photo-run")
            photo_run = "runs/" + original["id"]
            create = Request(f"{admin}/v1/{photo_run}/camera", data=json.dumps({"target_device_id": device}).encode(),
                             headers={"Authorization": f"Bearer {token}", "Content-Type": "application/json",
                                      "Idempotency-Key": "iphone-test-request-photo"})
            with urlopen(create, timeout=8) as response:
                assert json.load(response)["status"] == "stopped"
            photo_request, = call("camera/requests")["requests"]
            assert photo_request["run_id"] == original["id"]
            waiting = call(photo_run)
            assert not waiting.get("attachments") and waiting["photo_request"]["id"] == photo_request["id"]
            photo_id = photo_request["id"]
            # ponytail: use JPEG comment markers to exercise a multi-frame upload without a large fixture.
            small_jpeg = base64.b64decode(PHOTO)
            jpeg = small_jpeg[:2] + (b"\xff\xfe\xff\xff" + bytes(65533)) * 15 + small_jpeg[2:]
            body = {"jpeg_base64": base64.b64encode(jpeg).decode("ascii")}
            for _ in range(2):
                saved = call(f"{photo_run}/camera/{photo_id}/photo", body,
                             f"iphone-photo-{photo_id}".encode())
                assert saved["id"] == original["id"] and saved["image_attachments"] == [1]
                assert saved["status"] == "stopped" and len(saved["attachments"]) == 1
            assert not call("camera/requests")["requests"] and "photo_request" not in call(photo_run)
            source = urlencode({"ref": "mocon-attachment:1/1", "file": "true"})
            photo = Request(f"{admin}/v1/{photo_run}/source?{source}", headers={"Authorization": f"Bearer {token}"})
            with urlopen(photo, timeout=8) as response:
                assert response.headers.get_content_type() == "image/jpeg" and response.read() == jpeg
            create.add_header("Idempotency-Key", "iphone-test-cancel-photo")
            with urlopen(create, timeout=8) as response:
                assert json.load(response)["status"] == "stopped"
            decline, = call("camera/requests")["requests"]
            assert decline["id"] != photo_id
            canceled = call(f"{photo_run}/camera/{decline['id']}/cancel", {}, f"iphone-cancel-{decline['id']}".encode())
            assert canceled["attachments"] == saved["attachments"] and not call("camera/requests")["requests"]
            print("Verified iOS workspace photo listing, idempotent upload and decline in the original run.", flush=True)

            caps = call("capabilities")
            assert caps["max_library_files"] == 50 and {"txt", "md"} <= set(caps["library_upload_formats"]), caps
            previous = call("runs", {"prompt": "创建知识库：旧批次", "attachments": [
                {"name": "history.txt", "text": "IOS-BATCH-49 旧记录"},
            ]}, b"ios-library-previous")
            uploads = []
            for number in range(caps["max_library_files"]):
                extension = "md" if number % 2 else "txt"
                file = output / f"record-{number}.{extension}"
                file.write_text(f"批次记录\nIOS-BATCH-{number} 核对原文\n", encoding="utf8")
                uploaded = read(upload_library(workspace, str(file).encode("utf8")))
                assert "data" in uploaded, uploaded
                uploads.append({"upload_id": uploaded["data"]})
            creation = {"prompt": "创建知识库：手机导入资料", "attachments": uploads}
            library = call("runs", creation, b"ios-library-batch")
            assert library["status"] == "complete" and not library["model"], library
            assert len(library["attachments"]) == caps["max_library_files"]
            assert call("runs", creation, b"ios-library-batch")["id"] == library["id"]
            search = {"keyword": "IOS-BATCH-49", "semantic": False}
            hit, = call(f"library/search?task_id={library['task_id']}", search, b"ios-library-search")["hits"]
            assert hit["file"] == file.name, hit
            older, = call(f"library/search?task_id={previous['task_id']}", search, b"ios-library-older")["hits"]
            assert older["file"] == "history.txt", older
            citation = hit["citation"].encode()
            source = read(read_source(workspace, citation, None))["data"]
            assert source["name"] == file.name and source["line"] == 2, source
            assert "IOS-BATCH-49 核对原文" in source["text"], source
            print("Verified iOS C ABI batch import of 50 files, idempotent creation, scoped search and source line 2.", flush=True)

            if args.web_render:
                project = call("runs", {"prompt": PROJECT_TASK}, b"ios-shared-project")
                project_route = f"runs/{project['id']}"
                project = wait_for(lambda: value if (value := call(project_route))["status"] != "running" else None)
                assert project["status"] == "complete" and "通过 2 条网页验收" in project["reply"], project
                artifact, = project["artifacts"]
                assert artifact["name"] == "equipment.zip" and artifact["shared_project"] is True, project

                def preview_request(address, route, value=None):
                    url = urlsplit(address)
                    headers = {"Host": url.netloc}
                    payload = None
                    if value is not None:
                        headers.update({"Origin": f"http://{url.netloc}", "Content-Type": "application/json"})
                        payload = json.dumps(value).encode()
                    return urlopen(Request(f"http://127.0.0.1:{url.port}{route}", data=payload, headers=headers,
                                           method="GET" if payload is None else "PUT"), timeout=8)

                with ExitStack() as preview:
                    address = read(open_project(workspace, project["id"].encode(), 1))["data"]
                    preview.callback(close_project, workspace, address.encode())
                    with preview_request(address, "/index.html") as response:
                        assert "登记测试设备" in response.read().decode("utf8")
                    initial = {"revision": 0, "data": {"serial": None}}
                    with preview_request(address, "/_mocon/state") as response:
                        assert json.load(response) == initial
                    with preview_request(address, "/_mocon/state", {"revision": 0, "data": {"serial": "IOS-42"}}) as response:
                        saved_state = json.load(response)
                        assert saved_state == {"revision": 1, "data": {"serial": "IOS-42"}}, saved_state
                with ExitStack() as preview:
                    reopened = read(open_project(workspace, project["id"].encode(), 1))["data"]
                    preview.callback(close_project, workspace, reopened.encode())
                    assert reopened != address
                    with preview_request(reopened, "/_mocon/state") as response:
                        assert json.load(response) == saved_state
                archive = Request(f"{admin}/v1/{project_route}/artifacts/1",
                                  headers={"Authorization": f"Bearer {token}"})
                with urlopen(archive, timeout=8) as response:
                    assert response.headers.get_content_type() == "application/zip"
                    (output / artifact["name"]).write_bytes(response.read())
                print("Verified the browser-accepted project ZIP, iOS preview and saved state after reopening.", flush=True)

            revoke = Request(f"{admin}/v1/devices/{device}", method="DELETE",
                             headers={"Authorization": f"Bearer {token}"})
            with urlopen(revoke, timeout=8) as result:
                assert 200 <= result.status < 300
            denied = edit({"title": "revoked device"})
            denied_sync = read(request(workspace, changes(delta), None, None))
            denied_source = read(read_source(workspace, citation, None))
            if args.webrtc:
                assert "error" in denied and "error" in denied_sync and "error" in denied_source
            else:
                assert denied["status"] == denied_sync["status"] == denied_source["status"] == 401
        finally:
            if workspace:
                close_workspace(workspace)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mocon", type=Path, required=True)
    parser.add_argument("--worker", type=Path, required=True)
    parser.add_argument("--model-bridge", type=Path, required=True)
    backend = parser.add_mutually_exclusive_group(required=True)
    backend.add_argument("--gguf", type=Path)
    backend.add_argument("--system-fixture", action="store_true")
    parser.add_argument("--logs", type=Path, default=Path(tempfile.gettempdir()))
    parser.add_argument("--webrtc", action="store_true", help="Verify workspace requests with the relay stopped")
    parser.add_argument("--web-render", type=Path, help="Configured web-render plugin directory for shared project acceptance")
    main(parser.parse_args())
