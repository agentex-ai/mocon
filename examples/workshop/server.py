#!/usr/bin/env python3
"""Mocon 墨家机关改装坊本地预览与宿主状态桥接服务（零外部依赖）。"""

from __future__ import annotations

import json
import mimetypes
import os
import sys
from http import HTTPStatus
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

WORKSHOP_DIR = Path(__file__).resolve().parent
REPO_ROOT = WORKSHOP_DIR.parent.parent
PLUGINS_DIR = REPO_ROOT / "plugins"
STATE_DIR = REPO_ROOT / ".local" / "workshop"
STATE_FILE = STATE_DIR / "state.json"
PROFILE_FILE = STATE_DIR / "mocon-profile.toml"


def scan_repo_plugins() -> list[str]:
    if not PLUGINS_DIR.is_dir():
        return []
    return sorted(p.name for p in PLUGINS_DIR.iterdir() if p.is_dir())


def read_state() -> dict:
    plugins = scan_repo_plugins()
    base = {
        "repo_plugin_count": len(plugins),
        "repo_plugins": plugins,
    }
    if STATE_FILE.is_file():
        try:
            saved = json.loads(STATE_FILE.read_text(encoding="utf-8"))
            if isinstance(saved, dict):
                base.update(saved)
        except Exception:
            pass
    return base


def write_state(payload: dict) -> None:
    STATE_DIR.mkdir(parents=True, exist_ok=True)
    clean = {
        "installed": payload.get("installed", []),
        "skin_id": payload.get("skin_id", "skin-mohist-bronze"),
        "layout_id": payload.get("layout_id", "layout-garage-3d"),
    }
    STATE_FILE.write_text(
        json.dumps(clean, ensure_ascii=False, indent=2), encoding="utf-8"
    )
    toml_text = payload.get("profile_toml")
    if isinstance(toml_text, str) and toml_text.strip():
        PROFILE_FILE.write_text(toml_text + "\n", encoding="utf-8")


class WorkshopHandler(SimpleHTTPRequestHandler):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=str(WORKSHOP_DIR), **kwargs)

    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def guess_type(self, path):
        if str(path).endswith(".js") or str(path).endswith(".mjs"):
            return "application/javascript; charset=utf-8"
        ctype, _ = mimetypes.guess_type(path)
        return ctype or "application/octet-stream"

    def do_GET(self):
        if self.path.split("?", 1)[0] == "/api/workshop/state":
            body = json.dumps(read_state(), ensure_ascii=False).encode("utf-8")
            self.send_response(HTTPStatus.OK)
            self.send_header("Content-Type", "application/json; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        super().do_GET()

    def do_POST(self):
        if self.path.split("?", 1)[0] == "/api/workshop/state":
            length = int(self.headers.get("Content-Length", "0"))
            raw = self.rfile.read(min(length, 256 * 1024))
            try:
                payload = json.loads(raw.decode("utf-8"))
                write_state(payload)
                resp = json.dumps({"ok": True}).encode("utf-8")
                self.send_response(HTTPStatus.OK)
            except Exception as exc:
                resp = json.dumps({"ok": False, "error": str(exc)}).encode("utf-8")
                self.send_response(HTTPStatus.BAD_REQUEST)
            self.send_header("Content-Type", "application/json; charset=utf-8")
            self.send_header("Content-Length", str(len(resp)))
            self.end_headers()
            self.wfile.write(resp)
            return
        self.send_error(HTTPStatus.NOT_FOUND)


def main() -> None:
    port = int(os.environ.get("MOCON_WORKSHOP_PORT", sys.argv[1] if len(sys.argv) > 1 else "4177"))
    server = ThreadingHTTPServer(("127.0.0.1", port), WorkshopHandler)
    print(f"Mocon 墨家机关改装坊已启动：http://127.0.0.1:{port}/", flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()


if __name__ == "__main__":
    main()
