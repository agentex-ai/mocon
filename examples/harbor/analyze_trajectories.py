#!/usr/bin/env python3
"""Aggregate and diagnose Mocon Coding Harness trajectory JSON files.

Usage:
    python examples/harbor/analyze_trajectories.py path/to/trajectories_dir
"""

from __future__ import annotations

import argparse
import json
import statistics
import sys
from collections import Counter
from pathlib import Path
from typing import Any


def percentile(values: list[float], p: float) -> float:
    if not values:
        return 0.0
    ordered = sorted(values)
    idx = (len(ordered) - 1) * p
    lo = int(idx)
    hi = min(lo + 1, len(ordered) - 1)
    frac = idx - lo
    return ordered[lo] * (1.0 - frac) + ordered[hi] * frac


def analyze_files(paths: list[Path]) -> dict[str, Any]:
    statuses: Counter[str] = Counter()
    tool_usage: Counter[str] = Counter()
    tool_failures: Counter[str] = Counter()
    rounds: list[int] = []
    tool_calls: list[int] = []
    compactions: list[int] = []
    input_tokens: list[int] = []
    cached_input_tokens: list[int] = []
    output_tokens: list[int] = []
    total_tokens: list[int] = []
    elapsed_ms: list[float] = []
    verified_total = 0
    verified_passed = 0

    for path in paths:
        data = json.loads(path.read_text(encoding="utf-8"))
        statuses[str(data.get("status", "unknown"))] += 1
        if data.get("verification_passed") is not None:
            verified_total += 1
            if data.get("verification_passed") is True:
                verified_passed += 1
        rounds.append(int(data.get("rounds", 0)))
        tool_calls.append(int(data.get("tool_calls", 0)))
        compactions.append(int(data.get("compactions", 0)))
        input_tokens.append(int(data.get("input_tokens", 0)))
        cached_input_tokens.append(int(data.get("cached_input_tokens", 0)))
        output_tokens.append(int(data.get("output_tokens", 0)))
        total_tokens.append(int(data.get("total_tokens", 0)))
        elapsed_ms.append(float(data.get("elapsed_ms", 0)))

        call_names: dict[str, str] = {}
        for msg in data.get("messages", []):
            if msg.get("role") == "assistant":
                for call in msg.get("tool_calls", []):
                    cid = call.get("id", "")
                    name = call.get("function", {}).get("name", "unknown")
                    call_names[cid] = name
                    tool_usage[name] += 1
            elif msg.get("role") == "tool":
                cid = msg.get("tool_call_id", "")
                name = call_names.get(cid, "unknown")
                content = str(msg.get("content", ""))
                if (
                    content.startswith("Tool error")
                    or content.startswith("Invalid JSON")
                    or (content.startswith("exit_code=") and not content.startswith("exit_code=0\n"))
                ):
                    tool_failures[name] += 1

    count = len(paths)
    return {
        "tasks": count,
        "statuses": dict(statuses),
        "mean_rounds": round(statistics.mean(rounds), 2) if rounds else 0.0,
        "mean_tool_calls": round(statistics.mean(tool_calls), 2) if tool_calls else 0.0,
        "total_compactions": sum(compactions),
        "mean_input_tokens": round(statistics.mean(input_tokens), 1) if input_tokens else 0.0,
        "mean_cached_input_tokens": round(statistics.mean(cached_input_tokens), 1)
        if cached_input_tokens
        else 0.0,
        "cache_hit_rate": round(sum(cached_input_tokens) / sum(input_tokens), 4)
        if sum(input_tokens) > 0
        else 0.0,
        "mean_output_tokens": round(statistics.mean(output_tokens), 1) if output_tokens else 0.0,
        "mean_total_tokens": round(statistics.mean(total_tokens), 1) if total_tokens else 0.0,
        "p50_elapsed_s": round(percentile(elapsed_ms, 0.50) / 1000.0, 2),
        "p95_elapsed_s": round(percentile(elapsed_ms, 0.95) / 1000.0, 2),
        "verified_tasks": verified_total,
        "verified_pass_rate": round(verified_passed / verified_total, 4) if verified_total else None,
        "tool_usage": dict(tool_usage.most_common()),
        "tool_failures": dict(tool_failures.most_common()),
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Analyze Mocon coding harness trajectories.")
    parser.add_argument("target", type=Path, help="Trajectory JSON file or directory.")
    parser.add_argument("--json", action="store_true", help="Emit JSON summary.")
    args = parser.parse_args(argv)

    if args.target.is_file():
        files = [args.target]
    elif args.target.is_dir():
        files = sorted(args.target.rglob("*trajectory*.json"))
    else:
        print(f"Path not found: {args.target}", file=sys.stderr)
        return 1

    if not files:
        print(f"No trajectory JSON files found under {args.target}", file=sys.stderr)
        return 1

    summary = analyze_files(files)
    if args.json:
        print(json.dumps(summary, indent=2, ensure_ascii=False))
    else:
        print(f"Tasks analyzed: {summary['tasks']}")
        print(f"Statuses:       {summary['statuses']}")
        print(f"Rounds (avg):   {summary['mean_rounds']}")
        print(f"Tools (avg):    {summary['mean_tool_calls']} (compactions: {summary['total_compactions']})")
        print(
            f"Tokens (avg):   in={summary['mean_input_tokens']} "
            f"out={summary['mean_output_tokens']} total={summary['mean_total_tokens']}"
        )
        print(f"Latency:        P50={summary['p50_elapsed_s']}s  P95={summary['p95_elapsed_s']}s")
        print(f"Tool usage:     {summary['tool_usage']}")
        print(f"Tool failures:  {summary['tool_failures']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
