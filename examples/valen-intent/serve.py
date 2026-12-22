"""Loopback server for trying Mocon's workflow recommendation with the official Valen SDK."""

import json
from http.server import BaseHTTPRequestHandler, HTTPServer

from valen import Valen


FUNCTION = "valen.agents.tool-route.tool"
ADDRESS = ("127.0.0.1", 8788)


class Handler(BaseHTTPRequestHandler):
    def do_POST(self):
        if self.path != "/v1/decide":
            return self.send_error(404)
        if self.headers.get("Host") != f"{ADDRESS[0]}:{ADDRESS[1]}":
            return self.send_error(400)
        if self.headers.get_content_type() != "application/json":
            return self.send_error(415)
        try:
            size = int(self.headers.get("Content-Length", "0"))
            if not 0 < size <= 64 * 1024:
                return self.send_error(413)
            self.connection.settimeout(10)
            request = json.loads(self.rfile.read(size))
            call, = request["calls"]
            if call["function"] != FUNCTION or request.get("on_low_confidence", "return") != "return":
                return self.send_error(400)
            decide = client.function(FUNCTION, context=call["context"], labels=call["labels"])
            answer = json.dumps({"decisions": [decide(call["input"]).to_json()]}).encode("utf-8")
        except (KeyError, TypeError, ValueError, OSError):
            return self.send_error(400)
        except Exception:
            return self.send_error(503)
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(answer)))
        self.end_headers()
        self.wfile.write(answer)


if __name__ == "__main__":
    # ponytail: a single loopback client can wait for one local inference at a time.
    # For shared deployments, use the Valen server for authentication and scheduling.
    with HTTPServer(ADDRESS, Handler) as server:
        client = Valen.local(["tool-route"])
        print(f"Valen ready at http://{ADDRESS[0]}:{ADDRESS[1]}/v1/decide", flush=True)
        server.serve_forever()
