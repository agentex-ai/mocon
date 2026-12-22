"""Compare two JSONL runs produced by tool-argument-bench.py."""

from __future__ import annotations

import argparse
import json
import statistics
from pathlib import Path


KEY = ("case", "condition", "arm")


def load(path: Path) -> dict[tuple[object, ...], dict]:
    # ponytail: benchmark JSONL is small enough for one in-memory keyed pass.
    # Upgrade to a streaming reducer if suites grow beyond local evaluation size.
    rows = {}
    for line_number, line in enumerate(path.read_text(encoding="utf-8-sig").splitlines(), 1):
        if not line.strip():
            continue
        row = json.loads(line)
        if not isinstance(row, dict):
            raise ValueError(f"{path}:{line_number}: row must be an object")
        key = tuple(row.get(field) for field in KEY)
        if any(value is None or isinstance(value, (dict, list)) for value in key):
            raise ValueError(f"{path}:{line_number}: missing benchmark key")
        if key in rows:
            raise ValueError(f"{path}:{line_number}: duplicate benchmark key {key}")
        attempts = row.get("attempts")
        if not isinstance(attempts, list) or not attempts:
            raise ValueError(f"{path}:{line_number}: attempts must be a non-empty list")
        for attempt in attempts:
            if not isinstance(attempt, dict) or not isinstance(attempt.get("status"), str):
                raise ValueError(f"{path}:{line_number}: malformed attempt")
            if not isinstance(attempt.get("seconds", 0), (int, float)):
                raise ValueError(f"{path}:{line_number}: attempt seconds must be numeric")
        rows[key] = row
    if not rows:
        raise ValueError(f"{path}: no benchmark rows")
    return rows


def metrics(rows: dict[tuple[object, ...], dict]) -> dict[str, object]:
    first = [row["attempts"][0]["status"] == "pass" for row in rows.values()]
    final = [any(attempt.get("status") == "pass" for attempt in row["attempts"]) for row in rows.values()]
    retries = [len(row["attempts"]) > 1 for row in rows.values()]
    seconds = [sum(float(attempt.get("seconds", 0)) for attempt in row["attempts"]) for row in rows.values()]
    tokens = [
        sum(int((attempt.get("usage") or {}).get("completion_tokens", 0)) for attempt in row["attempts"])
        for row in rows.values()
    ]
    return {
        "cases": len(rows),
        "first_pass": sum(first),
        "final_pass": sum(final),
        "retries": sum(retries),
        "first_pass_rate": round(100 * statistics.fmean(first), 2),
        "final_pass_rate": round(100 * statistics.fmean(final), 2),
        "retry_rate": round(100 * statistics.fmean(retries), 2),
        "mean_completion_tokens": round(statistics.fmean(tokens), 2),
        "p50_seconds": round(statistics.median(seconds), 4),
        "p95_seconds": round(sorted(seconds)[max(0, (len(seconds) * 95 + 99) // 100 - 1)], 4),
    }


def compare(baseline: dict, candidate: dict) -> dict[str, object]:
    if set(baseline) != set(candidate):
        missing = sorted(set(baseline) - set(candidate))
        extra = sorted(set(candidate) - set(baseline))
        raise ValueError(f"benchmark keys differ: missing={missing[:3]} extra={extra[:3]}")
    before, after = metrics(baseline), metrics(candidate)
    delta = {}
    for field in ("first_pass_rate", "final_pass_rate", "retry_rate", "mean_completion_tokens", "p50_seconds", "p95_seconds"):
        delta[field] = round(after[field] - before[field], 4)
    return {"baseline": before, "candidate": after, "delta": delta}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--candidate", type=Path)
    parser.add_argument("--self-check", action="store_true")
    args = parser.parse_args()
    if args.self_check:
        fixture = lambda status, seconds, tokens: {"attempts": [{"status": status, "seconds": seconds, "usage": {"completion_tokens": tokens}}]}
        baseline = {(1, "plain", "string"): fixture("wrong_filters", 2, 10), (2, "plain", "string"): fixture("pass", 4, 12)}
        candidate = {(1, "plain", "string"): fixture("pass", 1, 8), (2, "plain", "string"): fixture("pass", 2, 9)}
        result = compare(baseline, candidate)
        assert result["candidate"]["final_pass_rate"] == 100.0
        assert result["delta"]["final_pass_rate"] == 50.0
        print("ok")
        return
    if not args.baseline or not args.candidate:
        parser.error("--baseline and --candidate are required")
    print(json.dumps(compare(load(args.baseline), load(args.candidate)), ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
