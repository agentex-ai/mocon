"""Expose the datefmt-lite GNU date recipes through a local read-only MCP server."""

import argparse
from datetime import date, datetime
from pathlib import Path
import subprocess
import sys


sys.dont_write_bytecode = True
here = Path(__file__).resolve().parent
sys.path.insert(0, str(here if (here / "run.py").is_file() else here.parents[2]))
from run import require, serve_stdio


def descriptor(name, description, arguments):
    return {"name": name, "description": description, "annotations": {"readOnlyHint": True},
            "inputSchema": {"type": "object", "properties": {key: {"type": kind} for key, kind in arguments.items()},
                            "required": list(arguments), "additionalProperties": False}}


TOOLS = {item["name"]: item for item in (
    descriptor("iso_to_epoch", "Parse an ISO 8601 timestamp with an explicit offset into Unix seconds.", {"timestamp": "string"}),
    descriptor("epoch_to_utc", "Render Unix seconds as an ISO 8601 UTC timestamp.", {"epoch": "integer"}),
    descriptor("add_days", "Add a signed number of calendar days to a YYYY-MM-DD date.", {"day": "string", "days": "integer"}),
)}


def serve(executable, check=False):
    def render(value, format_string):
        try:
            response = subprocess.run([executable, "-u", "-d", value, format_string], capture_output=True, text=True, timeout=5)
        except subprocess.TimeoutExpired as error:
            raise ValueError("GNU date timed out") from error
        require(response.returncode == 0, "GNU date could not convert this value")
        return response.stdout.strip()

    def call(name, arguments):
        schema = TOOLS[name]["inputSchema"]
        kinds = {"string": str, "integer": int}
        require(isinstance(arguments, dict) and arguments.keys() == schema["properties"].keys() and all(
            type(value) is kinds[schema["properties"][key]["type"]] for key, value in arguments.items()),
            "Argument fields or types do not match the date tool")
        if name == "iso_to_epoch":
            timestamp = arguments["timestamp"]
            require(0 < len(timestamp) <= 64, "Expected an ISO 8601 timestamp with an explicit offset")
            parsed = datetime.fromisoformat(timestamp[:-1] + "+00:00" if timestamp.endswith("Z") else timestamp)
            require(parsed.tzinfo is not None, "Expected an explicit UTC offset")
            return {"epoch": int(render(parsed.isoformat(), "+%s"))}
        if name == "epoch_to_utc":
            return {"utc": render(f"@{arguments['epoch']}", "+%Y-%m-%dT%H:%M:%SZ")}
        day, days = arguments["day"], arguments["days"]
        require(len(day) == 10 and date.fromisoformat(day).isoformat() == day, "Expected a YYYY-MM-DD date")
        return {"day": render(f"{day} {days} days", "+%F")}

    if check:
        instant = call("iso_to_epoch", {"timestamp": "2026-09-06T08:28:00+08:00"})
        assert instant == {"epoch": 1788654480}
        assert call("epoch_to_utc", instant) == {"utc": "2026-09-06T00:28:00Z"}
        assert call("iso_to_epoch", {"timestamp": "2026-09-06T00:28:00Z"}) == instant
        assert call("add_days", {"day": "2024-02-28", "days": 3}) == {"day": "2024-03-02"}
        assert call("add_days", {"day": "2026-01-01", "days": -2}) == {"day": "2025-12-30"}
        print("GNU date round trip and signed day arithmetic passed.")
    else:
        serve_stdio("datefmt-lite", "1.0.0", TOOLS, call)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--date", default="date", help="GNU coreutils date executable")
    parser.add_argument("--check", action="store_true", help="test the configured GNU date executable")
    options = parser.parse_args()
    serve(options.date, options.check)
