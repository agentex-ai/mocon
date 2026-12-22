"""Check one phone → PC → AI server → phone camera → NAS run on a development host."""

import argparse
from contextlib import ExitStack
import hashlib
from http.client import HTTPConnection, HTTPSConnection
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import re
import shlex
import socket
import ssl
import subprocess
import tempfile
import threading
import time
from urllib.parse import parse_qs, urlencode, urlsplit
import uuid
from xml.etree import ElementTree


PLUGIN = Path(__file__).resolve().parents[2] / "plugins/code-patch/plugin.toml"
SOURCE = "def answer():\n    return 41\n"
CHANGED = "uncommitted local edit\n"
CITATION = f"mocon-context:1/{hashlib.sha256(SOURCE.encode()).hexdigest()}/2"
PHOTO = (
    "/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAgGBgcGBQgHBwcJCQgKDBQNDAsLDBkSEw8UHRofHh0aHBwgJC4n"
    "ICIsIxwcKDcpLDAxNDQ0Hyc5PTgyPC4zNDL/2wBDAQkJCQwLDBgNDRgyIRwhMjIyMjIyMjIyMjIyMjIy"
    "MjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjIyMjL/wAARCAAMABADASIAAhEBAxEB/8QAFQAB"
    "AQAAAAAAAAAAAAAAAAAAAAb/xAAUEAEAAAAAAAAAAAAAAAAAAAAA/8QAFQEBAQAAAAAAAAAAAAAAAAAA"
    "Agb/xAAUEQEAAAAAAAAAAAAAAAAAAAAA/9oADAMBAAIRAxEAPwCCABPv/9k="
)
ANDROID_APP = "ai.agentex.mocon.mobile"
NATIVE_PROMPT = "Change the answer to 42 and verify it with a project photo."
FOLLOW_UP = "What was the result of the verification?"
FOLLOW_UP_REPLY = "The project test passed."


def wait_for(label, read, seconds=10):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        value = read()
        if value:
            return value
        time.sleep(.05)
    raise AssertionError(f"Timed out waiting for {label}")


class Api:
    def __init__(self, origin, token="", pin=None):
        self.address = urlsplit(origin)
        self.pin = pin
        self.token = token

    def request(self, path, *, method="GET", body=None, key=None, status=200, raw=False, range_start=None):
        url = self.address
        if self.pin is None:
            assert url.scheme == "http" and url.hostname == "127.0.0.1"
            connection = HTTPConnection(url.hostname, url.port, timeout=5)
        else:
            assert url.scheme == "https" and re.fullmatch(r"[a-f0-9]{64}", self.pin)
            context = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
            context.check_hostname = False
            context.verify_mode = ssl.CERT_NONE
            connection = HTTPSConnection(url.hostname, url.port, timeout=5, context=context)
        try:
            if self.pin:
                connection.connect()
                assert hashlib.sha256(connection.sock.getpeercert(binary_form=True)).hexdigest() == self.pin
            headers = {"Authorization": f"Bearer {self.token}"} if self.token else {}
            if method == "POST":
                headers.update({"Idempotency-Key": key or uuid.uuid4().hex, "Content-Type": "application/json"})
            if range_start is not None:
                headers["Range"] = f"bytes={range_start}-"
            payload = json.dumps(body).encode() if body is not None else None
            connection.request(method, "/v1/" + path, payload, headers)
            response = connection.getresponse()
            data = response.read()
            if response.status != status:
                detail = json.loads(data).get("error") if response.status >= 400 and data.startswith(b"{") else None
                raise AssertionError((path, response.status, detail))
            return data if raw else json.loads(data)
        finally:
            connection.close()


class Android:
    def __init__(self, serial, stack):
        self.serial = serial
        assert self.adb("shell", "getprop", "ro.kernel.qemu").strip() == b"1", "Use a test Android emulator"
        assert b"package:" in self.adb("shell", "pm", "path", ANDROID_APP), "Install the Mocon debug APK first"
        self.dump = f"/data/local/tmp/mocon-collaboration-{uuid.uuid4().hex}.xml"
        stack.callback(self.adb, "shell", "rm", "-f", self.dump)

    def adb(self, *args, attempt=False):
        result = subprocess.run(["adb", "-s", self.serial, *args], capture_output=True, timeout=30)
        if result.returncode != 0:
            if attempt:
                return b""
            raise RuntimeError(f"ADB {args[0]} failed for emulator {self.serial}")
        return result.stdout

    def open(self, invitation=None):
        self.adb("shell", "am", "force-stop", ANDROID_APP)
        action = "-a android.intent.action.MAIN" if invitation is None else (
            "-a android.intent.action.VIEW -d " + shlex.quote(invitation))
        self.adb("shell", f"am start {action} -n {ANDROID_APP}/.MainActivity")

    def nodes(self):
        if b"dumped" not in self.adb("shell", "uiautomator", "dump", self.dump, attempt=True).lower():
            return []
        try:
            xml = self.adb("exec-out", "cat", self.dump, attempt=True)
            return [node.attrib for node in ElementTree.fromstring(xml).iter("node")]
        except ElementTree.ParseError:
            return []

    def tap(self, node):
        left, top, right, bottom = map(int, re.findall(r"\d+", node["bounds"]))
        self.adb("shell", "input", "tap", str((left + right) // 2), str((top + bottom) // 2))

    def press(self, *labels):
        expected = {label.casefold(): label for label in labels}

        def match(node):
            return next((expected[value] for key in ("text", "content-desc")
                         if (value := node.get(key, "").casefold()) in expected), None)

        def find():
            matches = [node for node in self.nodes() if match(node) and node.get("enabled") == "true"]
            return next((node for node in matches if node.get("clickable") == "true"), next(iter(matches), None))

        node = wait_for(" or ".join(labels), find, seconds=40)
        self.tap(node)
        return match(node)

    def send(self, prompt):
        def editor():
            return next((node for node in self.nodes() if node.get("class") == "android.widget.EditText"
                         and node.get("enabled") == "true"), None)

        self.tap(wait_for("the task editor", editor, seconds=30))
        self.adb("shell", "input", "text", prompt.replace(" ", "%s"))
        self.press("Send")

    def submit_patch(self):
        self.press("New task")
        tools = wait_for("composer tools", lambda: next((node for node in self.nodes()
                         if node.get("content-desc") == "Tools and attachments"), None))
        self.tap(tools)
        self.press("General task")
        self.press("代码补丁")
        self.send(NATIVE_PROMPT)

    def see(self, text, *, attribute="text"):
        wanted = text.casefold()
        wait_for(text, lambda: any(wanted in node.get(attribute, "").casefold() for node in self.nodes()), seconds=45)


def git(repo, *args):
    command = ["git", "-C", repo, "-c", "core.hooksPath=.git/no-hooks", "-c", "commit.gpgsign=false",
               "-c", "core.autocrlf=false", *args]
    return subprocess.check_output(command).decode().strip()


def profile(root, role, model_port):
    plugin = root / "plugins/code-patch"
    plugin.mkdir(parents=True)
    (plugin / "plugin.toml").write_bytes(PLUGIN.read_bytes())
    (root / "models.toml").write_text(
        f"[providers.local]\nbase_url='http://127.0.0.1:{model_port}/v1'\n"
        f"[routes]\nlocal=[{{provider='local',model='{role}',tools=true,vision=true}}]\n", encoding="utf-8"
    )


def launch(stack, binary, root, *args, invite=None, device_name=None):
    log = root / "process.log"
    env = {**os.environ, "MOCON_HOME": str(root)}
    env.pop("MOCON_EDGE_TOKEN", None)
    if device_name is not None:
        env["COMPUTERNAME"] = device_name
    with log.open("wb") as output:
        worker = subprocess.Popen(
            [binary, *args], env=env, stdout=output, stderr=subprocess.STDOUT,
            stdin=subprocess.PIPE if invite else subprocess.DEVNULL,
            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
        )

    def stop():
        if worker.poll() is None:
            worker.terminate()
            worker.wait(10)

    stack.callback(stop)
    if invite:
        worker.stdin.write((invite + "\n").encode())
        worker.stdin.close()
    return worker, log, stop


def printed_link(worker, log, prefix):
    lines = log.read_text(encoding="utf-8", errors="replace").splitlines()
    if worker.poll() is not None:
        detail = next((line for line in reversed(lines) if line.startswith("Error: ")), "")
        raise AssertionError(f"{log.parent.name} stopped before publishing its connection link ({worker.returncode}) {detail}")
    return next((line for line in lines if line.startswith(prefix)), None)


def free_port():
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        return listener.getsockname()[1]


def device_ready(origin, pin):
    try:
        Api(origin, pin=pin).request("capabilities", status=401)
    except OSError:
        return False  # The node can print its invitation before the tunnel is ready.
    return True


def model_fixture(finish, nas_started, pc_continue, pc_read, ai_read, nas_photo):
    class Model(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def do_POST(self):
            assert self.path == "/v1/chat/completions"
            request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            messages = request["messages"]
            tools = {tool["function"]["name"] for tool in request.get("tools", [])}
            received = {item.get("tool_call_id"): item["content"] for item in messages if item["role"] == "tool"}
            role = request["model"]
            image = any(part.get("type") == "image_url" for item in messages
                        if isinstance(item.get("content"), list) for part in item["content"])
            assert CHANGED.strip() not in json.dumps(messages) and "PRIVATE_FILE_MARKER" not in json.dumps(messages)
            if role == "nas" and FOLLOW_UP in json.dumps(messages):
                result = {"message": {"content": FOLLOW_UP_REPLY}, "finish_reason": "stop"}
            elif role == "pc" and "read-source" not in received:
                assert pc_continue.wait(45), "The Android device chooser was never opened"
                result = self.tool(tools, "read-source", "read_project_context", {"index": 1})
            elif role == "pc":
                assert CITATION[:-1] in received["read-source"] and "return 41" in received["read-source"]
                pc_read.set()
                finish.wait(80)
                return
            elif role == "ai" and "candidate" not in received:
                assert "return 41" in received["read-source"]
                ai_read.set()
                result = self.tool(tools, "candidate", "draft_artifact", {"name": "answer.patch", "edits": [
                    {"path": "src/answer.py", "before": "    return 41", "after": "    return 42"}
                ]})
            elif role == "nas" and image:
                assert "candidate" in received and "补丁适用性检查通过" in received["candidate"]
                nas_photo.set()
                result = {"message": {"content": f"照片已收到。补丁已核对。[原文]({CITATION})"}, "finish_reason": "stop"}
            else:
                if role == "nas":
                    nas_started.set()
                finish.wait(80)
                return
            encoded = json.dumps({"choices": [result]}).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(encoded)))
            self.end_headers()
            try:
                self.wfile.write(encoded)
            except ConnectionError:
                pass

        @staticmethod
        def tool(tools, call, name, arguments):
            assert name in tools, tools
            return {"message": {"tool_calls": [{"id":call, "type":"function", "function":{
                "name":name, "arguments":json.dumps(arguments)
            }}]}, "finish_reason":"tool_calls"}

    return Model


def main(args, service):
    with tempfile.TemporaryDirectory(prefix="mocon-collaboration-") as temporary, ExitStack() as stack:
        root = Path(temporary)
        android = Android(args.android, stack) if args.android else None
        finish, nas_started, pc_continue, pc_read, ai_read, nas_photo = (threading.Event() for _ in range(6))
        if android is None:
            pc_continue.set()
        model = ThreadingHTTPServer(("127.0.0.1", 0), model_fixture(finish, nas_started, pc_continue, pc_read, ai_read, nas_photo))
        threading.Thread(target=model.serve_forever, daemon=True).start()
        stack.callback(model.server_close)
        stack.callback(model.shutdown)
        stack.callback(finish.set)
        stack.callback(pc_continue.set)
        nas, pc, ai = (root / role for role in ("nas", "pc", "ai"))
        for node in (nas, pc, ai):
            profile(node, node.name, model.server_port)
        repo = nas / "repo"
        (repo / "src").mkdir(parents=True)
        source = repo / "src/answer.py"
        source.write_bytes(SOURCE.encode())
        (repo / "unselected.txt").write_text("PRIVATE_FILE_MARKER", encoding="utf-8")
        (repo / "verify.py").write_text(
            'from src.answer import answer\nassert answer() == 42\nprint("pinned project test passed")\n', encoding="utf-8"
        )
        git(repo, "init", "-q")
        git(repo, "add", "--", "src/answer.py", "unselected.txt", "verify.py")
        git(repo, "-c", "user.name=Mocon", "-c", "user.email=mocon@example.invalid", "commit", "-qm", "baseline")
        revision = git(repo, "rev-parse", "HEAD")
        source.write_bytes(CHANGED.encode())
        project = nas / "plugins/project-source"
        project.mkdir()
        verify = '\n[verify]\nargv=["python3","verify.py"]\nbubblewrap="/usr/bin/bwrap"\n'
        if args.wsl_distribution:
            verify += f"wsl_distribution={json.dumps(args.wsl_distribution)}\n"
        (project / "context-pack.toml").write_text(
            f"version=1\ntitle='Fixture repository'\nrepository={json.dumps(str(repo))}\nrevision='{revision}'\n"
            f"workflows=['code-patch']\nfiles=['src/answer.py']\n{verify}", encoding="utf-8"
        )
        port = free_port()
        (nas / "edge.toml").write_text(
            f"version=1\nlisten='127.0.0.1:{port}'\nbearer_token_env='MOCON_EDGE_TOKEN'\n", encoding="utf-8"
        )
        setup = None
        if args.via_relay:
            relay = root / "relay"
            relay.mkdir()
            process, relay_log, _ = launch(stack, args.mocon, relay, "--relay", "127.0.0.1", str(free_port()))
            setup = wait_for("the relay setup link", lambda: printed_link(process, relay_log, "mocon://relay?"))
        # ponytail: the same workflow runs over each deployment's normal invitation.
        connect = ["--connect"]
        if setup:
            connect.append("--relay")
        elif service is None:
            connect.append("--local")
        home, log, stop_home = launch(stack, args.mocon, nas, *connect, invite=setup)
        first = wait_for("the NAS invitation", lambda: printed_link(home, log, "mocon://pair?"))
        query = parse_qs(urlsplit(first).query)
        origin, pin = query["home"][0], query["pin"][0]
        if service:
            address = urlsplit(origin)
            assert address.hostname and address.hostname.endswith("." + service.hostname), "Expected the managed workspace route"
            assert (address.port or 443) == (service.port or 443)
        wait_for("the pinned device endpoint", lambda: device_ready(origin, pin), seconds=30)
        owner = Api(f"http://127.0.0.1:{port}", (nas / "edge-admin.token").read_text().strip())
        if android:
            if urlsplit(origin).hostname == "127.0.0.1":
                relay_socket = f"tcp:{urlsplit(origin).port}"
                android.adb("reverse", relay_socket, relay_socket)
                stack.callback(android.adb, "reverse", "--remove", relay_socket)
            android.open(first)
            android.see("Join a Mocon shared workspace with this invitation.")
            authority = urlsplit(origin).netloc
            assert all(authority not in node.get("text", "") for node in android.nodes())
            android.press("Connection details")
            android.see(authority)
            android.press("Connection details")
            android.press("Connect")
            devices = wait_for("the Android pairing", lambda: owner.request("devices")["devices"], seconds=30)
            device, = devices
            phone_id = device["id"]
            viewer = owner
            print("Paired the Android app with the test workspace.", flush=True)
        else:
            viewer = Api(origin, pin=pin)
            paired = viewer.request("pair", method="POST", status=201,
                                    body={"code": query["code"][0], "name": "Fixture phone"})
            viewer.token = paired["token"]
            phone_id = paired["device"]["id"]
        peers = []
        for node, name in ((pc, "PC fixture"), (ai, "AI Server fixture")):
            code = owner.request("devices/invite", method="POST", status=201)["code"]
            params = {"home": origin, "pin": pin, "code": code}
            if not (args.via_relay or service):
                params["local"] = "1"
            invite = "mocon://pair?" + urlencode(params)
            worker, _, _ = launch(stack, args.mocon, node, "--worker", invite=invite, device_name=name)
            config = node / "paired-device.json"
            wait_for(f"{node.name} pairing", lambda: config.exists() or worker.poll() is not None)
            assert config.exists(), f"{node.name} failed to pair"
            identity = json.loads(config.read_text(encoding="utf-8"))
            peers.append((identity["device_id"], Api(origin, identity["token"], pin)))
        pc_id, pc_api = peers[0]
        ai_id, ai_api = peers[1]
        wait_for("both workers", lambda: {pc_id, ai_id}.issubset(
            device["device"]["id"] for device in owner.request("workers")["workers"]
        ))

        if android:
            android.press("Settings")
            android.see("Copy device ID")
            android.press("Back to tasks")
            android.submit_patch()
            tasks = wait_for("the task submitted by Android", lambda: owner.request("tasks")["tasks"], seconds=30)
            task, = tasks
            run, = owner.request("tasks/" + task["id"])["runs"]
            assert run["prompt"] == NATIVE_PROMPT and run["workflow"] == "code-patch"
            print("Submitted the code workflow from Android.", flush=True)
        else:
            run = viewer.request("runs", method="POST", status=202,
                                 body={"prompt": "把答案改为 42，测试后查看现场照片。", "workflow": "code-patch"})
        run_id, task_id = run["id"], run["task_id"]
        path = f"runs/{run_id}"

        def handoff(device, current=None):
            if android:
                android.press({pc_id: "PC fixture", ai_id: "AI Server fixture", "home": "Home node"}[device])

                def assigned():
                    state = owner.request(path)
                    return state if (state.get("executor") or {}).get("device_id") == device else None

                moved = wait_for(f"Android handoff to {device}", assigned, seconds=15)
            else:
                if current is None:
                    current = owner.request(path)
                body = {"target_device_id": device, "expected_rev": current["revision"]}
                if "execution_id" in current:
                    body["expected_execution"] = current["execution_id"]
                moved = owner.request(path + "/handoff", method="POST", status=202, body=body)
            assert moved["id"] == run_id and moved["task_id"] == task_id
            assert moved["executor"]["device_id"] == device
            return moved

        assert nas_started.wait(10), "The initial NAS checkpoint never reached the model"
        if android:
            android.press("Choose execution device")
            android.see("Continue on this phone")
        pc_assignment = handoff(pc_id)
        if android:
            android.see("Running on PC fixture")
            android.press("Choose execution device")
            android.see("AI Server fixture")
            pc_continue.set()
        assert pc_read.wait(10), "PC never received the project source receipt"
        wait_for("the saved PC tool result", lambda: "读取项目资料 src/answer.py" in
                 json.dumps(owner.request(path)["activities"], ensure_ascii=False))
        current = owner.request(path)
        assert current["revision"] > pc_assignment["revision"]
        assert current["execution_id"] == pc_assignment["execution_id"]
        owner.request(path + "/handoff", method="POST", status=409, body={
            "target_device_id": ai_id, "expected_rev": pc_assignment["revision"],
        })
        ai_assignment = handoff(ai_id, pc_assignment)
        assert ai_assignment["execution_id"] != pc_assignment["execution_id"]
        if android:
            print("Selected the PC and AI Server in the Android device chooser.", flush=True)
        owner.request(path + "/handoff", method="POST", status=409, body={
            "target_device_id": pc_id, "expected_rev": ai_assignment["revision"],
            "expected_execution": pc_assignment["execution_id"],
        })
        assert ai_read.wait(10), "AI server never received the saved PC checkpoint"

        def candidate_ready():
            current = owner.request(path)
            assert current["status"] != "failed", current.get("error")
            return current if len(current["artifacts"]) == 2 else None

        candidate = wait_for("patch and isolated project test report", candidate_ready, seconds=65)
        assert [item["name"] for item in candidate["artifacts"]] == ["answer.patch", "patch-test-1.txt"]
        diff = ai_api.request(path + "/artifacts/1", raw=True)
        report = owner.request(path + "/artifacts/2", raw=True).decode()
        assert b"-    return 41\n+    return 42\n" in diff
        assert "pinned project test passed" in report and revision in report and hashlib.sha256(diff).hexdigest() in report

        stopped = owner.request(path + "/camera", method="POST", body={"target_device_id": phone_id})
        assert stopped["status"] == "stopped" and stopped["id"] == run_id
        owner.request(path + "/resume", method="POST", status=409)
        if android:
            request = owner.request(path)["photo_request"]
        else:
            request, = viewer.request("camera/requests")["requests"]
        assert request["run_id"] == run_id and not pc_api.request("camera/requests")["requests"]
        capture = f"{path}/camera/{request['id']}/photo"
        pc_api.request(capture, method="POST", body={"jpeg_base64": PHOTO}, status=404)
        if android:
            android.press("Open camera")
            if android.press("Take photo", "While using the app") == "While using the app":
                android.press("Take photo")
            android.see("Photo to send to your home node", attribute="content-desc")
            assert not owner.request(path)["attachments"], "The camera uploaded before explicit approval"
            android.press("Send photo")
            accepted = wait_for("Android uploading the confirmed photo", lambda: state if (
                state := owner.request(path))["attachments"] else None, seconds=20)
            print("Confirmed the emulator camera photo in the original run.", flush=True)
        else:
            for _ in range(2):
                accepted = viewer.request(capture, method="POST", body={"jpeg_base64": PHOTO}, key="fixture-confirmed-photo")
                assert len(accepted["attachments"]) == 1
        assert accepted["id"] == run_id and accepted["status"] == "stopped"
        assert len(accepted["attachments"]) == 1 and accepted["image_attachments"] == [1]
        picture_path = path + "/source?" + urlencode({"ref": "mocon-attachment:1/1", "file": "true"})
        picture = viewer.request(picture_path, raw=True)
        assert picture.startswith(b"\xff\xd8\xff")
        if android:
            assert len(picture) > 1024
            android.see("Preview " + accepted["attachments"][0])
        Api(origin, pin=pin).request(picture_path, status=401, raw=True)
        if android:
            # Refreshing the run after upload can replace the button while the chooser opens.
            for _ in range(3):
                if android.press("Home node", "Choose execution device") == "Home node":
                    break
            else:
                raise AssertionError("Could not select the home node after the photo upload")
        else:
            handoff("home")

        def complete():
            snapshot = viewer.request(path)
            assert snapshot["status"] != "failed", snapshot.get("error")
            return snapshot if snapshot["status"] == "complete" else None

        saved = wait_for("NAS completion", complete)
        summary, = viewer.request("tasks/" + task_id)["runs"]
        assert summary["reply_preview"] == saved["reply"] and "artifacts" not in summary
        assert nas_photo.is_set() and CITATION in saved["reply"]
        assert saved["id"] == run_id and saved["task_id"] == task_id
        if android:
            android.see("照片已收到。补丁已核对。")
            for artifact, content in (("answer.patch", "+    return 42"), ("patch-test-1.txt", "pinned project test passed")):
                label = "Artifact · " + artifact
                android.press(label)
                android.see(content)
                android.see("Message Mocon")
                android.press(label)
                assert not any(node.get("text") == "View " + artifact for node in android.nodes())
        for peer in (viewer, pc_api, ai_api):
            state = peer.request(path)
            assert state["id"] == run_id and state["reply"] == saved["reply"]
            assert state["attachments"] == saved["attachments"] and len(state["artifacts"]) == 2
            excerpt = peer.request(path + "/source?" + urlencode({"ref": CITATION}))
            assert excerpt["revision"] == revision and excerpt["text"].strip() == "return 41"
            assert peer.request(path + "/artifacts/1", raw=True) == diff
            assert peer.request(path + "/artifacts/2", raw=True).decode() == report
            assert peer.request(picture_path, raw=True) == picture
            assert peer.request(picture_path, raw=True, status=206, range_start=2) == picture[2:]
        assert source.read_bytes() == CHANGED.encode()

        stop_home()
        restarted, log, _ = launch(stack, args.mocon, nas, *connect, invite=setup)
        wait_for("NAS restart", lambda: printed_link(restarted, log, "mocon://pair?"))
        wait_for("the pinned endpoint after NAS restart", lambda: device_ready(origin, pin), seconds=30)
        restored = wait_for("the original paired phone session", complete)
        assert restored["reply"] == saved["reply"] and restored["attachments"] == saved["attachments"]
        assert viewer.request(picture_path, raw=True) == picture
        if android:
            android.open()
            android.press(task["title"])
            android.see("照片已收到。补丁已核对。")
            attachment, = saved["attachments"]
            android.press("Preview " + attachment)
            android.see(attachment, attribute="content-desc")
            android.press("Close")
            android.send(FOLLOW_UP)
            android.see(FOLLOW_UP_REPLY)
            newest, previous = viewer.request("tasks/" + task_id)["runs"]
            assert newest["prompt"] == FOLLOW_UP and newest["reply_preview"] == FOLLOW_UP_REPLY
            assert previous["id"] == run_id
            android.see("照片已收到。补丁已核对。")
            android.press("Run details")
            android.press("Artifact · answer.patch")
            android.see("+    return 42")
            android.see("Message Mocon")
            print("Drafted a follow-up and expanded the earlier patch inside the same conversation.", flush=True)
        owner.request(f"devices/{pc_id}", method="DELETE")
        pc_api.request(picture_path, status=401, raw=True)
        assert viewer.request(picture_path, raw=True) == picture
        route = "a self-hosted relay invitation" if args.via_relay else "a LAN-only invitation"
        if service:
            route = "the configured relay service"
        client = "Android UI" if android else "paired phone API"
        print(f"Verified {client}, shared run, patch, project test, photo access and revocation after NAS restart using {route}.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mocon", required=True, type=lambda path: Path(path).resolve())
    parser.add_argument("--wsl-distribution", help="Windows WSL distribution with Python 3 and /usr/bin/bwrap")
    parser.add_argument("--android", metavar="SERIAL", help="Drive a test emulator with the Mocon debug APK already installed")
    routes = parser.add_mutually_exclusive_group()
    routes.add_argument("--via-relay", action="store_true", help="Pair through a temporary single-workspace relay")
    routes.add_argument("--via-service", action="store_true", help="Pair through the relay service in MOCON_RELAY_SERVICE")
    arguments = parser.parse_args()
    if os.name == "nt" and not arguments.wsl_distribution:
        parser.error("Windows needs --wsl-distribution for the isolated project test")
    service = None
    if arguments.via_service:
        try:
            link = urlsplit(os.environ.get("MOCON_RELAY_SERVICE", ""))
            service = urlsplit(parse_qs(link.query)["url"][0])
            if link.scheme != "mocon" or link.netloc != "service" or service.scheme != "https" or not service.hostname:
                raise ValueError
            _ = service.port
        except (KeyError, ValueError):
            parser.error("--via-service needs the MOCON_RELAY_SERVICE link printed by mocon --relay-service")
    main(arguments, service)
