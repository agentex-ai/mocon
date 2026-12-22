#!/usr/bin/env python3
"""Compile and run the Typeless Card Eval & Benchmark suite on host JDK."""

from __future__ import annotations

import argparse
import os
import pathlib
import subprocess
import sys


def main() -> int:
    parser = argparse.ArgumentParser(description="Run Mocon Typeless Card eval & bench suite.")
    parser.add_argument("--json", dest="json_out", help="Optional path to write JSON report.")
    args = parser.parse_args()

    repo = pathlib.Path(__file__).resolve().parent.parent
    jdk_bin = repo / "target" / "android-dev" / "jdk" / "jdk-21.0.13.1+2" / "bin"
    javac = jdk_bin / ("javac.exe" if os.name == "nt" else "javac")
    java = jdk_bin / ("java.exe" if os.name == "nt" else "java")
    android_jar = repo / "target" / "android-dev" / "sdk" / "platforms" / "android-35" / "android.jar"

    for p in (javac, java, android_jar):
        if not p.exists():
            print(f"Missing required toolchain file: {p}", file=sys.stderr)
            return 2

    out_dir = repo / "target" / "android-eval"
    out_dir.mkdir(parents=True, exist_ok=True)

    sources = [
        repo / "android" / "eval" / "org" / "json" / "JSONArray.java",
        repo / "android" / "eval" / "org" / "json" / "JSONObject.java",
        repo / "android" / "app" / "src" / "main" / "java" / "ai" / "agentex" / "mocon" / "mobile" / "TypelessParser.java",
        repo / "android" / "eval" / "TypelessCardEvalBench.java",
    ]

    compile_cmd = [
        str(javac),
        "--release", "17",
        "-encoding", "UTF-8",
        "-d", str(out_dir),
        *[str(s) for s in sources],
    ]
    res = subprocess.run(compile_cmd, cwd=str(repo))
    if res.returncode != 0:
        return res.returncode

    run_cmd = [str(java), "-cp", str(out_dir), "ai.agentex.mocon.mobile.TypelessCardEvalBench"]
    if args.json_out:
        run_cmd.extend(["--json", args.json_out])

    return subprocess.run(run_cmd, cwd=str(repo)).returncode


if __name__ == "__main__":
    raise SystemExit(main())
