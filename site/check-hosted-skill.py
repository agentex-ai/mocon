"""Run the live website smoke test for first-seen URLs and source fallback."""

from hashlib import sha256
from io import BytesIO
import json
import sys
from time import monotonic
from urllib.parse import urlencode
from urllib.request import Request, urlopen
from zipfile import ZipFile


origin = sys.argv[1] if len(sys.argv) > 1 else "https://mocon.cc"
checks = (
    ("https://clawhub.ai/johnnywang2001/timezone-toolkit", "timezone-toolkit", "preview",
     {"convert-todays-time", "local-time-now"}),
    ("https://clawhub.ai/zzzqiuchan/datetime-convert", "datetime-convert", "preview",
     {"convert-todays-time", "datefmt-add-days", "datefmt-iso-check"}),
    ("https://github.com/anthropics/skills/blob/c82f95bc9d46711013adb11f692bcd915f559ce0/skills/docx/SKILL.md",
     "docx", "imported", set()),
)

for url, slug, kind, expected in checks:
    request = Request(origin + "/api/skill-wrap/", urlencode({"url": url}).encode())
    start = monotonic()
    with urlopen(request, timeout=110) as reply, ZipFile(BytesIO(reply.read())) as archive:
        assert reply.headers["X-Mocon-Skill"] == kind, dict(reply.headers)
        assert archive.testzip() is None
        assert f"{slug}/MOCON-ORIGINAL.md" in archive.namelist()
        base = f"{slug}/mocon-prepared/"
        if expected:
            index = json.loads(archive.read(base + "index.json"))
            assert index["verification"] == "generated-probes"
            assert {item["id"] for item in index["packages"]} == expected, index
            for item in index["packages"]:
                assert sha256(archive.read(base + item["path"])).hexdigest() == item["sha256"]
        else:
            assert reply.headers["X-Mocon-Preparation"] == "uncovered", dict(reply.headers)
            assert base + "index.json" not in archive.namelist()
        print(reply.headers["Content-Disposition"], round(monotonic() - start, 2), "s", flush=True)
