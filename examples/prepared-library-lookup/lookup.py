"""Run a prepared literal lookup and verify its source lines via Mocon Edge."""

import argparse
import http.client
import json
import os
from urllib.parse import urlencode


def request(connection, token, method, path, payload=None, *, headers=None):
    request_headers = {"Authorization": f"Bearer {token}", **(headers or {})}
    body = None
    if payload is not None:
        request_headers["Content-Type"] = "application/json"
        body = json.dumps(payload).encode()
    connection.request(method, path, body, request_headers)
    with connection.getresponse() as response:
        data = response.read()
        if not 200 <= response.status < 300:
            raise ValueError(f"Mocon {response.status}: {data.decode('utf-8', errors='replace')}")
    return json.loads(data)


def lookup(connection, token, keyword):
    keyword = keyword.strip()
    if not 1 <= len(keyword) <= 120 or not keyword.isprintable():
        raise ValueError("检索词须为 1–120 字符的单行原文")
    results = request(connection, token, "POST", "/v1/library/search", {"keyword": keyword, "limit": 3})
    sources = []
    for hit in results["hits"]:
        citation = hit["citation"]
        path = "/v1/library/source?" + urlencode({"ref": citation})
        source = request(connection, token, "GET", path)
        sources.append({"citation": citation, **source})
    return {"keyword": keyword, "sources": sources, "truncated": results["truncated"]}


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("keyword")
    cli.add_argument("--port", type=int, default=8790)
    options = cli.parse_args()
    token = os.environ.get("MOCON_EDGE_TOKEN")
    if not token:
        cli.error("请设置本机 Mocon Edge 的 MOCON_EDGE_TOKEN")
    connection = http.client.HTTPConnection("127.0.0.1", options.port, timeout=15)
    try:
        print(json.dumps(lookup(connection, token, options.keyword), ensure_ascii=False, indent=2))
    except (OSError, ValueError, http.client.HTTPException) as error:
        cli.exit(1, f"{error}\n")
    finally:
        connection.close()
