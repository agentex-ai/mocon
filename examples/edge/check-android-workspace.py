"""Check Android pairing, workspace switching and tool previews on a test emulator."""

from argparse import ArgumentParser
from contextlib import ExitStack
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
import runpy
import shlex
import tempfile
from threading import Event, Thread
from urllib.parse import parse_qs, urlencode, urlsplit, urlunsplit

fixture = runpy.run_path(str(Path(__file__).with_name("check-collaboration.py")))
Android, Api, launch, printed_link, wait_for, free_port, device_ready = (
    fixture[name] for name in ("Android", "Api", "launch", "printed_link", "wait_for", "free_port", "device_ready")
)


def home(stack, root, binary, phone):
    root.mkdir()
    relay = root / "relay"
    relay.mkdir()
    process, log, _ = launch(stack, binary, relay, "--relay", "127.0.0.1", str(free_port()))
    setup = wait_for("relay link", lambda: printed_link(process, log, "mocon://relay?"))
    port = free_port()
    (root / "edge.toml").write_text(
        f"version=1\nlisten='127.0.0.1:{port}'\nbearer_token_env='MOCON_EDGE_TOKEN'\n",
        encoding="utf-8",
    )
    process, log, _ = launch(stack, binary, root, "--connect", "--relay", invite=setup)
    invite = wait_for("device invitation", lambda: printed_link(process, log, "mocon://pair?"))
    query = parse_qs(urlsplit(invite).query)
    origin = query["home"][0]
    address = urlsplit(origin)
    assert address.hostname == "127.0.0.1"
    socket = f"tcp:{address.port}"
    phone.adb("reverse", socket, socket)
    stack.callback(phone.adb, "reverse", "--remove", socket)
    wait_for("home node ready", lambda: device_ready(origin, query["pin"][0]), seconds=25)
    return invite, address.netloc, Api(f"http://127.0.0.1:{port}", (root / "edge-admin.token").read_text().strip())


def check_home(phone, address):
    phone.press("Settings")
    phone.see("Home node")
    assert all(address not in node.get("text", "") for node in phone.nodes())
    phone.press("Connection details")
    phone.see(address)
    phone.press("Back to tasks")


def check_tool_preview(phone, owner, root, stack, invite=None, speech_only=False):
    name = "inspection.png"
    second_name = "inspection-detail.png"
    task = "Read a sample reply" if speech_only else "Inspect sample images"
    reply = (
        "Image checked. The attachment shows a solid color with no labels. "
        "The source was opened for this review. You can stop this spoken reply and start it again "
        "from the same message. The text remains available in the conversation."
        if speech_only else "Image checked"
    )
    png = ("iVBORw0KGgoAAAANSUhEUgAAAEAAAAAwCAIAAAAuKetIAAAAY0lEQVR4nO3PwQkAIBDAsBvCiX07tEP4CEKhA6Szzv664YIG"
           "tKABLWhACxrQgga0oAEtaEALGtCCBrSgAS1oQAsa0IIGtKABLWhACxrQgga0oAEtaEALGtCCBrSgAS1oQAseu6YhmMSJAGUZAAAAAElFTkSuQmCC")

    continue_reading = Event()

    class Model(BaseHTTPRequestHandler):
        def do_POST(self):
            request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            last_tool = next((message["tool_call_id"] for message in reversed(request["messages"])
                              if message["role"] == "tool"), None)
            if speech_only or last_tool == "photo-99":
                choice = {"finish_reason": "stop", "message": {"content": reply}}
            else:
                indices = [1]
                if last_tool == "photo-1":
                    assert continue_reading.wait(85), "Android did not show the first read"
                    indices = [2, 99]
                choice = {"finish_reason": "tool_calls", "message": {"tool_calls": [{
                    "id": f"photo-{index}", "type": "function",
                    "function": {"name": "read_attachment", "arguments": json.dumps({"index": index})},
                } for index in indices]}}
            body = json.dumps({"choices": [choice]}).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

    model = stack.enter_context(ThreadingHTTPServer(("127.0.0.1", 0), Model))
    Thread(target=model.serve_forever, daemon=True).start()
    stack.callback(model.shutdown)
    stack.callback(continue_reading.set)
    (root / "models.toml").write_text(
        f"[providers.local]\nbase_url='http://127.0.0.1:{model.server_port}/v1'\n"
        "[routes]\nlocal=[{provider='local',model='vision',tools=true,vision=true}]\n",
        encoding="utf-8",
    )
    owner.request("plugins/reload", method="POST")

    def submit(prompt, task_id=None):
        body = {"prompt": prompt}
        if not speech_only:
            body["attachments"] = [{"name": filename, "data_base64": png} for filename in (name, second_name)]
        if task_id is not None:
            body["task_id"] = task_id
        run = owner.request("runs", method="POST", status=202, body=body)
        if speech_only:
            wait_for("completed reply", lambda: owner.request(f"runs/{run['id']}").get("reply") == reply, seconds=30)
        return run

    if invite is not None:
        phone.open()
        wait_for("app ready to pair", lambda: any(
            node.get("text") in ("New task", "Join a workspace", "What are we working on?")
            for node in phone.nodes()
        ), seconds=30)
        app = fixture["ANDROID_APP"]
        phone.adb("shell", f"am start -a android.intent.action.VIEW -d {shlex.quote(invite)} -n {app}/.MainActivity")
        phone.press("Connect")
    phone.see("Shared workspace")
    run = submit(task)
    phone.press(task)
    if speech_only:
        check_reply_speech(phone, task, lambda: submit("Read another sample reply", run["task_id"]))
        return
    header = f"查看图片 {name}"
    group = "Read 2 sources"
    phone.see(header, attribute="content-desc")
    continue_reading.set()
    phone.see(group, attribute="content-desc")
    phone.see("· Failed", attribute="content-desc")
    nodes = phone.nodes()
    assert all(node.get("content-desc") != header for node in nodes), "The read group should be folded at first"
    phone.press(group)
    phone.see(f"查看图片 {second_name}", attribute="content-desc")

    def inline_preview():
        nodes = phone.nodes()
        start = next((i for i, node in enumerate(nodes) if node.get("content-desc") == header), None)
        end = next((i for i, node in enumerate(nodes) if node.get("text") == reply), None)
        if start is None or end is None:
            return None
        return next((node for node in nodes[start:end] if node.get("text") == f"Preview {name}"), None)

    phone.see(reply)
    assert inline_preview() is None, "The tool preview should be folded at first"
    phone.press(header)
    phone.tap(wait_for("preview inside the tool result", inline_preview))
    wait_for("image in the preview dialog", lambda: any(
        node.get("class") == "android.widget.ImageView" and node.get("content-desc") == name
        for node in phone.nodes()
    ))
    phone.press("Close")
    phone.press(group)
    phone.see("· Failed", attribute="content-desc")
    phone.press("Tasks")
    print("Two live reads folded together, the failed read stayed visible, and the original image opened.", flush=True)


def check_reply_speech(phone, task, follow_up):
    def has_focus():
        audio = phone.adb("shell", "dumpsys", "audio").decode(errors="replace")
        _, _, stack = audio.partition("Audio Focus stack entries")
        return fixture["ANDROID_APP"] in stack.partition("No external focus policy")[0]

    def reply_readers():
        readers = [node for node in phone.nodes() if node.get("content-desc") == "Read reply aloud"]
        return readers if len(readers) == 2 else None

    def enable_autoplay(enabled):
        label = "Read new replies aloud"
        phone.press("Settings")
        control = wait_for(label, lambda: next((node for node in phone.nodes()
                                               if node.get("text") == label), None))
        if (control.get("checked") == "true") != enabled:
            phone.tap(control)
        phone.press("Back to tasks")

    phone.see("Read reply aloud", attribute="content-desc")
    assert not has_focus(), "Playback started before the user requested it"
    phone.press("Read reply aloud")
    phone.see("Stop reading", attribute="content-desc")
    assert has_focus()
    phone.press("Stop reading")
    wait_for("reply audio focus released", lambda: not has_focus())
    phone.press("Read reply aloud")
    phone.see("Stop reading", attribute="content-desc")
    phone.press("Tasks")
    wait_for("audio stopped on leaving the conversation", lambda: not has_focus())
    follow_up()
    phone.press(task)
    phone.see("Read reply aloud", attribute="content-desc")
    phone.press("Run details")
    readers = wait_for("reading actions on both replies", reply_readers)
    phone.tap(readers[0])
    phone.see("Stop reading", attribute="content-desc")
    phone.press("Run details")
    wait_for("history audio stopped when details were folded", lambda: not has_focus())
    phone.press("Read reply aloud")
    phone.see("Stop reading", attribute="content-desc")
    phone.adb("shell", "input", "keyevent", "KEYCODE_HOME")
    wait_for("audio stopped when the app went into the background", lambda: not has_focus())
    print("System speech read current and historical replies and stopped on tap, collapse, navigation and backgrounding.", flush=True)

    phone.open()
    enable_autoplay(True)
    phone.open()
    phone.press(task)
    phone.see("Read reply aloud", attribute="content-desc")
    assert not has_focus(), "Opening saved replies should be quiet with autoplay enabled"
    phone.press("Tasks")
    phone.press("New task")
    phone.send("Please read this new reply")
    phone.see("Stop reading", attribute="content-desc")
    assert has_focus(), "A new reply submitted on this phone should start speech automatically"
    phone.press("Stop reading")
    phone.see("Read reply aloud", attribute="content-desc")
    assert not has_focus()
    phone.press("Tasks")
    enable_autoplay(False)
    print("Opt-in autoplay survived restart and read a newly submitted reply without playing saved replies.", flush=True)


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("--android", required=True, help="ADB serial for an emulator with a fresh debug app")
    parser.add_argument("--mocon", type=Path, required=True, help="Mocon executable with relay support")
    parser.add_argument("--tool-preview-only", action="store_true", help="Check live read grouping and the attachment preview")
    parser.add_argument("--reply-speech-only", action="store_true", help="Check native playback with an installed offline English voice")
    args = parser.parse_args()

    with tempfile.TemporaryDirectory(prefix="mocon-android-workspace-") as temporary, ExitStack() as stack:
        root = Path(temporary)
        phone = Android(args.android, stack)
        first, first_address, first_api = home(stack, root / "first", args.mocon.resolve(), phone)
        if args.tool_preview_only or args.reply_speech_only:
            check_tool_preview(phone, first_api, root / "first", stack, invite=first, speech_only=args.reply_speech_only)
            raise SystemExit(0)
        second, second_address, second_api = home(stack, root / "second", args.mocon.resolve(), phone)

        phone.open()
        phone.see("What are we working on?")
        phone.open()
        phone.see("On this phone")
        phone.see("New task")

        phone.open(first)
        phone.press("Connect")
        check_home(phone, first_address)
        phone.open()
        check_home(phone, first_address)
        assert len(first_api.request("devices")["devices"]) == 1
        print("A normal launch reused the first device pairing.", flush=True)

        phone.press("Shared workspace")
        phone.press("Pair a different device")
        phone.see("Scan QR code")
        phone.press("Back")
        invalid = urlsplit(second)
        query = parse_qs(invalid.query)
        query["code"] = ["0" * 43]
        phone.open(urlunsplit(invalid._replace(query=urlencode(query, doseq=True))))
        phone.see("Switch paired device?")
        phone.press("Connect")
        phone.see("Scan QR code")
        phone.press("Back")
        # The retry page uses the same pairing screen and retains the first connection.
        phone.open()
        check_home(phone, first_address)
        assert not second_api.request("devices")["devices"]
        print("A cancelled switch and a rejected invitation kept the first pairing.", flush=True)

        phone.open(second)
        phone.see("Switch paired device?")
        phone.press("Connect")
        check_home(phone, second_address)
        phone.open()
        check_home(phone, second_address)
        assert len(second_api.request("devices")["devices"]) == 1
        print("A successful switch became the new default without pairing twice.", flush=True)

        phone.press("Shared workspace")
        phone.press("Use this phone")
        phone.see("On this phone")
        phone.open()
        phone.see("On this phone")
        phone.press("On this phone")
        phone.press("Use last paired device")
        check_home(phone, second_address)
        assert len(second_api.request("devices")["devices"]) == 1
        print("An explicit on-device choice persisted and the saved pairing could be reused.", flush=True)

        check_tool_preview(phone, second_api, root / "second", stack)

        phone.press("New task")
        phone.see("Message Mocon")
        nodes = phone.nodes()
        assert any(node.get("content-desc") == "Send" and node.get("enabled") == "false" for node in nodes)
        editor = next(node for node in nodes if node.get("class") == "android.widget.EditText")
        phone.tap(editor)
        phone.adb("shell", "input", "text", "Review%sthe%sfiles")
        assert any(node.get("content-desc") == "Send" and node.get("enabled") == "true" for node in phone.nodes())
        phone.press("Tools and attachments")
        phone.see("Attach shared file")
        phone.press("Tools and attachments")
        phone.see("Review the files")
        assert not any(node.get("text") == "Attach shared file" for node in phone.nodes())
        print("The composer enabled Send, opened and closed attachments, and kept the draft.", flush=True)
