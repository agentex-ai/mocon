#!/usr/bin/env python3
"""Self-contained 5-task Mini Coding & Terminal Benchmark for `mocon --harness-run`.

Lets you measure resolve rate, rounds, tokens, and P50/P95 latency locally against
any OpenAI/Anthropic/Ollama endpoint before launching a full Harbor cloud run.

Usage:
    # Verify benchmark tasks fail before agent edits (no API key required):
    python examples/harbor/local_bench.py --self-test

    # Run against a live model:
    ANTHROPIC_API_KEY=... python examples/harbor/local_bench.py \
        --mocon-bin target/release/mocon \
        --model claude-sonnet-4-6 \
        --protocol anthropic-messages
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from analyze_trajectories import analyze_files


@dataclass
class BenchTask:
    task_id: str
    prompt: str
    files: dict[str, str]
    verify_cmd: str


TASKS: list[BenchTask] = [
    BenchTask(
        task_id="01_multi_file_discount_bug",
        prompt=(
            "Fix the checkout pricing bug in `pricing.py` and `cart.py` so that percentage "
            "discounts clamp to [0, 100], apply to the subtotal before tax, and all unit tests "
            "in `test_checkout.py` pass."
        ),
        files={
            "pricing.py": (
                "def apply_discount(amount: float, percent: float) -> float:\n"
                "    # BUG: does not clamp percent and adds instead of subtracts\n"
                "    return round(amount * (1.0 + percent / 100.0), 2)\n"
            ),
            "cart.py": (
                "from pricing import apply_discount\n\n"
                "def checkout_total(items: list[float], discount_pct: float, tax_rate: float) -> float:\n"
                "    subtotal = sum(items)\n"
                "    # BUG: applies tax before discount\n"
                "    taxed = subtotal * (1.0 + tax_rate)\n"
                "    return round(apply_discount(taxed, discount_pct), 2)\n"
            ),
            "test_checkout.py": (
                "import unittest\n"
                "from cart import checkout_total\n"
                "from pricing import apply_discount\n\n"
                "class TestCheckout(unittest.TestCase):\n"
                "    def test_discount_normal(self):\n"
                "        self.assertEqual(apply_discount(100.0, 20.0), 80.0)\n"
                "    def test_discount_clamped(self):\n"
                "        self.assertEqual(apply_discount(100.0, 150.0), 0.0)\n"
                "        self.assertEqual(apply_discount(100.0, -10.0), 100.0)\n"
                "    def test_checkout_order(self):\n"
                "        # subtotal=200, 10% discount -> 180, 10% tax -> 198.0\n"
                "        self.assertEqual(checkout_total([120.0, 80.0], 10.0, 0.10), 198.0)\n\n"
                "if __name__ == '__main__':\n"
                "    unittest.main()\n"
            ),
        },
        verify_cmd=f"{sys.executable} -m unittest test_checkout.py",
    ),
    BenchTask(
        task_id="02_csv_dedup_cli",
        prompt=(
            "Fix `dedup.py` so running `python dedup.py input.csv output.csv` deduplicates rows "
            "by the `id` column while preserving the LAST occurrence in original output order "
            "(by first-seen id position), and passes `test_dedup.py`."
        ),
        files={
            "dedup.py": (
                "import csv\n"
                "import sys\n\n"
                "def dedup_csv(src: str, dst: str) -> None:\n"
                "    with open(src, newline='', encoding='utf-8') as f:\n"
                "        rows = list(csv.DictReader(f))\n"
                "        fieldnames = list(rows[0].keys()) if rows else []\n"
                "    # BUG: keeps first occurrence instead of last\n"
                "    seen = set()\n"
                "    out = []\n"
                "    for row in rows:\n"
                "        if row['id'] not in seen:\n"
                "            seen.add(row['id'])\n"
                "            out.append(row)\n"
                "    with open(dst, 'w', newline='', encoding='utf-8') as f:\n"
                "        w = csv.DictWriter(f, fieldnames=fieldnames)\n"
                "        w.writeheader()\n"
                "        w.writerows(out)\n\n"
                "if __name__ == '__main__':\n"
                "    dedup_csv(sys.argv[1], sys.argv[2])\n"
            ),
            "test_dedup.py": (
                "import csv, pathlib, tempfile, unittest\n"
                "from dedup import dedup_csv\n\n"
                "class TestDedup(unittest.TestCase):\n"
                "    def test_keep_last_at_first_position(self):\n"
                "        d = pathlib.Path(tempfile.mkdtemp())\n"
                "        src = d / 'in.csv'\n"
                "        dst = d / 'out.csv'\n"
                "        src.write_text('id,val\\n1,a\\n2,b\\n1,c\\n3,d\\n2,e\\n', encoding='utf-8')\n"
                "        dedup_csv(str(src), str(dst))\n"
                "        with open(dst, newline='', encoding='utf-8') as f:\n"
                "            rows = list(csv.DictReader(f))\n"
                "        self.assertEqual(rows, [\n"
                "            {'id': '1', 'val': 'c'},\n"
                "            {'id': '2', 'val': 'e'},\n"
                "            {'id': '3', 'val': 'd'},\n"
                "        ])\n\n"
                "if __name__ == '__main__':\n"
                "    unittest.main()\n"
            ),
        },
        verify_cmd=f"{sys.executable} -m unittest test_dedup.py",
    ),
    BenchTask(
        task_id="03_semver_sort_edge_cases",
        prompt=(
            "Fix `semver.py` so `sort_versions` sorts semantic versions numerically (not "
            "lexicographically) and places pre-release versions (e.g. `1.0.0-alpha`) before "
            "their corresponding release (`1.0.0`). Make `test_semver.py` pass."
        ),
        files={
            "semver.py": (
                "def sort_versions(versions: list[str]) -> list[str]:\n"
                "    # BUG: lexicographical sort fails on 1.10.0 vs 1.2.0 and prereleases\n"
                "    return sorted(versions)\n"
            ),
            "test_semver.py": (
                "import unittest\n"
                "from semver import sort_versions\n\n"
                "class TestSemver(unittest.TestCase):\n"
                "    def test_numeric_and_prerelease(self):\n"
                "        raw = ['1.10.0', '1.2.0', '1.0.0', '1.0.0-beta', '1.0.0-alpha', '2.0.0']\n"
                "        self.assertEqual(\n"
                "            sort_versions(raw),\n"
                "            ['1.0.0-alpha', '1.0.0-beta', '1.0.0', '1.2.0', '1.10.0', '2.0.0'],\n"
                "        )\n\n"
                "if __name__ == '__main__':\n"
                "    unittest.main()\n"
            ),
        },
        verify_cmd=f"{sys.executable} -m unittest test_semver.py",
    ),
    BenchTask(
        task_id="04_lru_cache_eviction",
        prompt=(
            "Fix `lru.py` so `LRUCache.get` refreshes recency and `put` evicts the least "
            "recently used key when capacity is exceeded. Make `test_lru.py` pass."
        ),
        files={
            "lru.py": (
                "class LRUCache:\n"
                "    def __init__(self, capacity: int):\n"
                "        self.capacity = capacity\n"
                "        self.data: dict[str, int] = {}\n\n"
                "    def get(self, key: str) -> int | None:\n"
                "        return self.data.get(key)\n\n"
                "    def put(self, key: str, value: int) -> None:\n"
                "        self.data[key] = value\n"
                "        if len(self.data) > self.capacity:\n"
                "            # BUG: evicts newest instead of LRU\n"
                "            self.data.popitem()\n"
            ),
            "test_lru.py": (
                "import unittest\n"
                "from lru import LRUCache\n\n"
                "class TestLRU(unittest.TestCase):\n"
                "    def test_eviction_and_recency(self):\n"
                "        c = LRUCache(2)\n"
                "        c.put('a', 1)\n"
                "        c.put('b', 2)\n"
                "        self.assertEqual(c.get('a'), 1)\n"
                "        c.put('c', 3)\n"
                "        self.assertIsNone(c.get('b'))\n"
                "        self.assertEqual(c.get('a'), 1)\n"
                "        self.assertEqual(c.get('c'), 3)\n\n"
                "if __name__ == '__main__':\n"
                "    unittest.main()\n"
            ),
        },
        verify_cmd=f"{sys.executable} -m unittest test_lru.py",
    ),
    BenchTask(
        task_id="05_json_config_merger",
        prompt=(
            "Fix `config_merge.py` so `deep_merge(base, override)` recursively merges nested "
            "dicts without mutating `base` or `override`, replaces lists/scalars, and removes "
            "keys whose override value is None. Make `test_merge.py` pass."
        ),
        files={
            "config_merge.py": (
                "def deep_merge(base: dict, override: dict) -> dict:\n"
                "    # BUG: shallow mutating merge that keeps None values\n"
                "    base.update(override)\n"
                "    return base\n"
            ),
            "test_merge.py": (
                "import unittest\n"
                "from config_merge import deep_merge\n\n"
                "class TestMerge(unittest.TestCase):\n"
                "    def test_deep_merge_immutability_and_delete(self):\n"
                "        base = {'a': {'x': 1, 'y': 2}, 'b': [1, 2], 'c': 3}\n"
                "        override = {'a': {'y': 20, 'z': 30}, 'b': [9], 'c': None}\n"
                "        merged = deep_merge(base, override)\n"
                "        self.assertEqual(merged, {'a': {'x': 1, 'y': 20, 'z': 30}, 'b': [9]})\n"
                "        self.assertEqual(base, {'a': {'x': 1, 'y': 2}, 'b': [1, 2], 'c': 3})\n\n"
                "if __name__ == '__main__':\n"
                "    unittest.main()\n"
            ),
        },
        verify_cmd=f"{sys.executable} -m unittest test_merge.py",
    ),
]

HARD_TASKS: list[BenchTask] = [
    BenchTask(
        task_id="06_async_worker_pool_race",
        prompt=(
            "Fix the async worker pool bugs across `pool/limiter.py`, `pool/worker.py`, and "
            "`pool/runner.py`: strictly enforce max_concurrency, apply per-task timeout with "
            "cancellation, preserve input task ordering, isolate per-task exceptions into "
            "TaskResult(ok=False, error=...), and make all tests in `test_pool.py` pass."
        ),
        files={
            "pool/__init__.py": "",
            "pool/limiter.py": (
                "import asyncio\n\n"
                "class ConcurrencyLimiter:\n"
                "    def __init__(self, limit: int):\n"
                "        self.limit = limit\n"
                "        self.active = 0\n"
                "        self.peak = 0\n"
                "        self._sem = asyncio.Semaphore(limit)\n\n"
                "    async def run(self, coro):\n"
                "        # BUG: increments active before acquiring semaphore and never tracks peak accurately\n"
                "        self.active += 1\n"
                "        res = await coro\n"
                "        self.active -= 1\n"
                "        return res\n"
            ),
            "pool/worker.py": (
                "import asyncio\n"
                "from dataclasses import dataclass\n"
                "from typing import Any, Callable, Awaitable\n\n"
                "@dataclass\n"
                "class TaskResult:\n"
                "    index: int\n"
                "    ok: bool\n"
                "    value: Any = None\n"
                "    error: str | None = None\n\n"
                "async def execute_one(index: int, fn: Callable[[], Awaitable[Any]], timeout_s: float) -> TaskResult:\n"
                "    # BUG: ignores timeout and does not catch exceptions\n"
                "    val = await fn()\n"
                "    return TaskResult(index=index, ok=True, value=val)\n"
            ),
            "pool/runner.py": (
                "import asyncio\n"
                "from typing import Any, Callable, Awaitable\n"
                "from pool.limiter import ConcurrencyLimiter\n"
                "from pool.worker import TaskResult, execute_one\n\n"
                "async def run_batch(\n"
                "    jobs: list[Callable[[], Awaitable[Any]]],\n"
                "    max_concurrency: int,\n"
                "    timeout_s: float,\n"
                ") -> tuple[list[TaskResult], int]:\n"
                "    limiter = ConcurrencyLimiter(max_concurrency)\n"
                "    results: list[TaskResult] = []\n"
                "    async def wrapped(i, job):\n"
                "        r = await limiter.run(execute_one(i, job, timeout_s))\n"
                "        results.append(r)\n"
                "    # BUG: appends in completion order instead of input order\n"
                "    await asyncio.gather(*(wrapped(i, j) for i, j in enumerate(jobs)))\n"
                "    return results, limiter.peak\n"
            ),
            "test_pool.py": (
                "import asyncio, unittest\n"
                "from pool.runner import run_batch\n\n"
                "class TestAsyncPool(unittest.TestCase):\n"
                "    def test_concurrency_order_timeout_and_isolation(self):\n"
                "        async def scenario():\n"
                "            async def slow_ok(delay, val):\n"
                "                await asyncio.sleep(delay)\n"
                "                return val\n"
                "            async def boom():\n"
                "                await asyncio.sleep(0.01)\n"
                "                raise ValueError('bad input')\n"
                "            async def hang():\n"
                "                await asyncio.sleep(2.0)\n"
                "                return 'never'\n"
                "            jobs = [\n"
                "                lambda: slow_ok(0.06, 'first'),\n"
                "                lambda: slow_ok(0.01, 'second'),\n"
                "                boom,\n"
                "                hang,\n"
                "                lambda: slow_ok(0.02, 'fifth'),\n"
                "            ]\n"
                "            results, peak = await run_batch(jobs, max_concurrency=2, timeout_s=0.12)\n"
                "            self.assertLessEqual(peak, 2)\n"
                "            self.assertGreaterEqual(peak, 2)\n"
                "            self.assertEqual([r.index for r in results], [0, 1, 2, 3, 4])\n"
                "            self.assertTrue(results[0].ok and results[0].value == 'first')\n"
                "            self.assertTrue(results[1].ok and results[1].value == 'second')\n"
                "            self.assertFalse(results[2].ok)\n"
                "            self.assertIn('bad input', results[2].error or '')\n"
                "            self.assertFalse(results[3].ok)\n"
                "            self.assertIn('timeout', (results[3].error or '').lower())\n"
                "            self.assertTrue(results[4].ok and results[4].value == 'fifth')\n"
                "        asyncio.run(scenario())\n\n"
                "if __name__ == '__main__':\n"
                "    unittest.main()\n"
            ),
        },
        verify_cmd=f"{sys.executable} -m unittest test_pool.py",
    ),
    BenchTask(
        task_id="07_threadsafe_token_bucket",
        prompt=(
            "Fix the multithreaded rate limiter across `ratelimit/clock.py`, `ratelimit/bucket.py`, "
            "and `ratelimit/router.py`: eliminate race conditions under concurrent threads, preserve "
            "fractional token refill across rapid calls, isolate per-tenant buckets safely, and "
            "make all tests in `test_ratelimit.py` pass."
        ),
        files={
            "ratelimit/__init__.py": "",
            "ratelimit/clock.py": (
                "class FakeClock:\n"
                "    def __init__(self, now: float = 0.0):\n"
                "        self._now = now\n\n"
                "    def now(self) -> float:\n"
                "        return self._now\n\n"
                "    def advance(self, seconds: float) -> None:\n"
                "        self._now += seconds\n"
            ),
            "ratelimit/bucket.py": (
                "import time\n\n"
                "class TokenBucket:\n"
                "    def __init__(self, capacity: float, refill_per_sec: float, clock=None):\n"
                "        self.capacity = float(capacity)\n"
                "        self.refill_per_sec = float(refill_per_sec)\n"
                "        self._clock = clock\n"
                "        self._tokens = float(capacity)\n"
                "        self._last = self._now()\n\n"
                "    def _now(self) -> float:\n"
                "        return self._clock.now() if self._clock is not None else time.monotonic()\n\n"
                "    def allow(self, cost: float = 1.0) -> bool:\n"
                "        # BUG 1: no lock -> concurrent threads over-admit\n"
                "        # BUG 2: integer truncation drops fractional refill\n"
                "        now = self._now()\n"
                "        gained = int((now - self._last) * self.refill_per_sec)\n"
                "        self._last = now\n"
                "        self._tokens = min(self.capacity, self._tokens + gained)\n"
                "        if self._tokens >= cost:\n"
                "            time.sleep(0.001)\n"
                "            self._tokens -= cost\n"
                "            return True\n"
                "        return False\n"
            ),
            "ratelimit/router.py": (
                "from ratelimit.bucket import TokenBucket\n\n"
                "class TenantRateLimiter:\n"
                "    def __init__(self, capacity: float, refill_per_sec: float, clock=None):\n"
                "        self.capacity = capacity\n"
                "        self.refill_per_sec = refill_per_sec\n"
                "        self.clock = clock\n"
                "        # BUG: shares one bucket across all tenants\n"
                "        self._shared = TokenBucket(capacity, refill_per_sec, clock=clock)\n\n"
                "    def allow(self, tenant: str, cost: float = 1.0) -> bool:\n"
                "        return self._shared.allow(cost)\n"
            ),
            "test_ratelimit.py": (
                "import threading, unittest\n"
                "from ratelimit.clock import FakeClock\n"
                "from ratelimit.router import TenantRateLimiter\n\n"
                "class TestRateLimit(unittest.TestCase):\n"
                "    def test_threadsafe_exact_burst(self):\n"
                "        clk = FakeClock(0.0)\n"
                "        rl = TenantRateLimiter(capacity=5, refill_per_sec=1.0, clock=clk)\n"
                "        results = []\n"
                "        barrier = threading.Barrier(16)\n"
                "        def worker():\n"
                "            barrier.wait()\n"
                "            results.append(rl.allow('tenant-a'))\n"
                "        threads = [threading.Thread(target=worker) for _ in range(16)]\n"
                "        for t in threads: t.start()\n"
                "        for t in threads: t.join()\n"
                "        self.assertEqual(sum(results), 5)\n\n"
                "    def test_fractional_refill_and_tenant_isolation(self):\n"
                "        clk = FakeClock(0.0)\n"
                "        rl = TenantRateLimiter(capacity=2, refill_per_sec=2.0, clock=clk)\n"
                "        self.assertTrue(rl.allow('t1'))\n"
                "        self.assertTrue(rl.allow('t1'))\n"
                "        self.assertFalse(rl.allow('t1'))\n"
                "        # Tenant t2 is completely independent\n"
                "        self.assertTrue(rl.allow('t2'))\n"
                "        # 5 steps of 0.1s = 0.5s * 2.0/s = 1.0 token\n"
                "        for _ in range(4):\n"
                "            clk.advance(0.1)\n"
                "            self.assertFalse(rl.allow('t1'))\n"
                "        clk.advance(0.1)\n"
                "        self.assertTrue(rl.allow('t1'))\n\n"
                "if __name__ == '__main__':\n"
                "    unittest.main()\n"
            ),
        },
        verify_cmd=f"{sys.executable} -m unittest test_ratelimit.py",
    ),
    BenchTask(
        task_id="08_dag_scheduler_cycles_and_priority",
        prompt=(
            "Fix the DAG task scheduler across `dag/models.py`, `dag/validator.py`, and "
            "`dag/scheduler.py`: raise MissingDependencyError for unknown dependencies, raise "
            "CycleError for any cycle (including 3+ node cycles) without infinite recursion, "
            "and schedule ready tasks by highest priority first (breaking ties lexicographically "
            "by task id). Make `test_dag.py` pass."
        ),
        files={
            "dag/__init__.py": "",
            "dag/models.py": (
                "from dataclasses import dataclass, field\n\n"
                "class MissingDependencyError(Exception):\n"
                "    pass\n\n"
                "class CycleError(Exception):\n"
                "    pass\n\n"
                "@dataclass(frozen=True)\n"
                "class TaskSpec:\n"
                "    id: str\n"
                "    priority: int = 0\n"
                "    deps: tuple[str, ...] = field(default_factory=tuple)\n"
            ),
            "dag/validator.py": (
                "from dag.models import CycleError, MissingDependencyError, TaskSpec\n\n"
                "def validate(tasks: list[TaskSpec]) -> dict[str, TaskSpec]:\n"
                "    by_id = {t.id: t for t in tasks}\n"
                "    # BUG: does not validate missing deps or detect cycles\n"
                "    return by_id\n"
            ),
            "dag/scheduler.py": (
                "from collections import deque\n"
                "from dag.models import TaskSpec\n"
                "from dag.validator import validate\n\n"
                "def schedule(tasks: list[TaskSpec]) -> list[str]:\n"
                "    by_id = validate(tasks)\n"
                "    # BUG: FIFO queue ignores priority and tie-breaking\n"
                "    indeg = {t.id: len(t.deps) for t in tasks}\n"
                "    adj = {t.id: [] for t in tasks}\n"
                "    for t in tasks:\n"
                "        for d in t.deps:\n"
                "            if d in adj:\n"
                "                adj[d].append(t.id)\n"
                "    q = deque([tid for tid, deg in indeg.items() if deg == 0])\n"
                "    out = []\n"
                "    while q:\n"
                "        cur = q.popleft()\n"
                "        out.append(cur)\n"
                "        for nxt in adj[cur]:\n"
                "            indeg[nxt] -= 1\n"
                "            if indeg[nxt] == 0:\n"
                "                q.append(nxt)\n"
                "    return out\n"
            ),
            "test_dag.py": (
                "import unittest\n"
                "from dag.models import CycleError, MissingDependencyError, TaskSpec\n"
                "from dag.scheduler import schedule\n\n"
                "class TestDag(unittest.TestCase):\n"
                "    def test_priority_and_tiebreak(self):\n"
                "        tasks = [\n"
                "            TaskSpec('root', priority=1),\n"
                "            TaskSpec('low', priority=1, deps=('root',)),\n"
                "            TaskSpec('high_b', priority=10, deps=('root',)),\n"
                "            TaskSpec('high_a', priority=10, deps=('root',)),\n"
                "            TaskSpec('leaf', priority=5, deps=('high_b', 'low')),\n"
                "        ]\n"
                "        self.assertEqual(schedule(tasks), ['root', 'high_a', 'high_b', 'low', 'leaf'])\n\n"
                "    def test_missing_dependency(self):\n"
                "        with self.assertRaises(MissingDependencyError):\n"
                "            schedule([TaskSpec('a', deps=('ghost',))])\n\n"
                "    def test_three_node_cycle(self):\n"
                "        with self.assertRaises(CycleError):\n"
                "            schedule([\n"
                "                TaskSpec('a', deps=('c',)),\n"
                "                TaskSpec('b', deps=('a',)),\n"
                "                TaskSpec('c', deps=('b',)),\n"
                "            ])\n\n"
                "if __name__ == '__main__':\n"
                "    unittest.main()\n"
            ),
        },
        verify_cmd=f"{sys.executable} -m unittest test_dag.py",
    ),
    BenchTask(
        task_id="09_streaming_frame_parser",
        prompt=(
            "Fix the stateful length-prefixed JSON frame parser in `proto/buffer.py` and "
            "`proto/codec.py`: handle frames split across arbitrary 1-byte/multi-byte chunks "
            "(including multi-byte UTF-8 characters split across chunks), handle multiple frames "
            "in one chunk, reject oversized frames (> max_frame_bytes) immediately upon reading "
            "the 4-byte big-endian length header, and make `test_proto.py` pass."
        ),
        files={
            "proto/__init__.py": "",
            "proto/buffer.py": (
                "class FrameTooLargeError(Exception):\n"
                "    pass\n\n"
                "class StreamBuffer:\n"
                "    def __init__(self, max_frame_bytes: int = 4096):\n"
                "        self.max_frame_bytes = max_frame_bytes\n"
                "        self._buf = ''\n\n"
                "    def feed(self, chunk: bytes) -> None:\n"
                "        # BUG: decodes chunk as UTF-8 prematurely and loses binary header bytes\n"
                "        self._buf += chunk.decode('utf-8', errors='ignore')\n\n"
                "    def pop_frame(self) -> bytes | None:\n"
                "        return None\n"
            ),
            "proto/codec.py": (
                "import json, struct\n"
                "from proto.buffer import StreamBuffer\n\n"
                "def encode_frame(obj: dict) -> bytes:\n"
                "    payload = json.dumps(obj, ensure_ascii=False).encode('utf-8')\n"
                "    return struct.pack('>I', len(payload)) + payload\n\n"
                "class JsonFrameDecoder:\n"
                "    def __init__(self, max_frame_bytes: int = 4096):\n"
                "        self._buf = StreamBuffer(max_frame_bytes=max_frame_bytes)\n\n"
                "    def feed(self, chunk: bytes) -> list[dict]:\n"
                "        self._buf.feed(chunk)\n"
                "        out = []\n"
                "        while True:\n"
                "            raw = self._buf.pop_frame()\n"
                "            if raw is None:\n"
                "                break\n"
                "            out.append(json.loads(raw.decode('utf-8')))\n"
                "        return out\n"
            ),
            "test_proto.py": (
                "import struct, unittest\n"
                "from proto.buffer import FrameTooLargeError\n"
                "from proto.codec import JsonFrameDecoder, encode_frame\n\n"
                "class TestProto(unittest.TestCase):\n"
                "    def test_one_byte_chunks_utf8_and_coalesced_frames(self):\n"
                "        f1 = encode_frame({'msg': '你好世界', 'n': 1})\n"
                "        f2 = encode_frame({'msg': 'rocket🚀', 'n': 2})\n"
                "        stream = f1 + f2\n"
                "        dec = JsonFrameDecoder(max_frame_bytes=1024)\n"
                "        got = []\n"
                "        for i in range(0, len(stream), 1):\n"
                "            got.extend(dec.feed(stream[i:i+1]))\n"
                "        self.assertEqual(got, [{'msg': '你好世界', 'n': 1}, {'msg': 'rocket🚀', 'n': 2}])\n\n"
                "    def test_multi_frame_single_chunk(self):\n"
                "        dec = JsonFrameDecoder()\n"
                "        got = dec.feed(encode_frame({'a': 1}) + encode_frame({'b': 2}))\n"
                "        self.assertEqual(got, [{'a': 1}, {'b': 2}])\n\n"
                "    def test_oversized_header_rejected_immediately(self):\n"
                "        dec = JsonFrameDecoder(max_frame_bytes=64)\n"
                "        with self.assertRaises(FrameTooLargeError):\n"
                "            dec.feed(struct.pack('>I', 1000))\n\n"
                "if __name__ == '__main__':\n"
                "    unittest.main()\n"
            ),
        },
        verify_cmd=f"{sys.executable} -m unittest test_proto.py",
    ),
    BenchTask(
        task_id="10_mini_wal_kv_recovery",
        prompt=(
            "Fix the crash-safe WAL KV store in `kv/wal.py` and `kv/store.py`: persist delete "
            "tombstones to the WAL so deleted keys stay deleted after reopen, safely recover all "
            "valid committed records when the WAL has a truncated/corrupted trailing line, and "
            "implement atomic compaction via temp file + `os.replace`. Make `test_kv.py` pass."
        ),
        files={
            "kv/__init__.py": "",
            "kv/wal.py": (
                "import json\n"
                "from pathlib import Path\n\n"
                "def append_record(path: Path, record: dict) -> None:\n"
                "    with open(path, 'a', encoding='utf-8') as f:\n"
                "        f.write(json.dumps(record) + '\\n')\n\n"
                "def read_records(path: Path) -> list[dict]:\n"
                "    if not path.exists():\n"
                "        return []\n"
                "    # BUG: crashes on truncated/corrupted tail line instead of recovering prefix\n"
                "    return [json.loads(line) for line in path.read_text(encoding='utf-8').splitlines() if line.strip()]\n"
            ),
            "kv/store.py": (
                "from pathlib import Path\n"
                "from kv.wal import append_record, read_records\n\n"
                "class WalKvStore:\n"
                "    def __init__(self, wal_path: Path):\n"
                "        self.wal_path = Path(wal_path)\n"
                "        self.data: dict[str, str] = {}\n"
                "        for rec in read_records(self.wal_path):\n"
                "            if rec.get('op') == 'put':\n"
                "                self.data[rec['k']] = rec['v']\n\n"
                "    def put(self, key: str, value: str) -> None:\n"
                "        append_record(self.wal_path, {'op': 'put', 'k': key, 'v': value})\n"
                "        self.data[key] = value\n\n"
                "    def delete(self, key: str) -> None:\n"
                "        # BUG: does not persist tombstone to WAL\n"
                "        self.data.pop(key, None)\n\n"
                "    def get(self, key: str) -> str | None:\n"
                "        return self.data.get(key)\n\n"
                "    def compact(self) -> None:\n"
                "        # BUG: unimplemented\n"
                "        pass\n"
            ),
            "test_kv.py": (
                "import pathlib, tempfile, unittest\n"
                "from kv.store import WalKvStore\n\n"
                "class TestWalKv(unittest.TestCase):\n"
                "    def test_tombstone_crash_tail_and_compaction(self):\n"
                "        d = pathlib.Path(tempfile.mkdtemp())\n"
                "        wal = d / 'store.wal'\n"
                "        s = WalKvStore(wal)\n"
                "        s.put('a', '1')\n"
                "        s.put('b', '2')\n"
                "        s.put('a', '3')\n"
                "        s.delete('b')\n"
                "        # Simulate mid-write crash leaving a corrupted trailing record\n"
                "        with open(wal, 'a', encoding='utf-8') as f:\n"
                "            f.write('{\"op\": \"put\", \"k\": \"c\", \"v\": \"trunc')\n"
                "        s2 = WalKvStore(wal)\n"
                "        self.assertEqual(s2.get('a'), '3')\n"
                "        self.assertIsNone(s2.get('b'))\n"
                "        self.assertIsNone(s2.get('c'))\n"
                "        s2.compact()\n"
                "        lines = [l for l in wal.read_text(encoding='utf-8').splitlines() if l.strip()]\n"
                "        self.assertEqual(len(lines), 1)\n"
                "        s3 = WalKvStore(wal)\n"
                "        self.assertEqual(s3.get('a'), '3')\n"
                "        self.assertIsNone(s3.get('b'))\n\n"
                "if __name__ == '__main__':\n"
                "    unittest.main()\n"
            ),
        },
        verify_cmd=f"{sys.executable} -m unittest test_kv.py",
    ),
]


def materialize(task: BenchTask, root: Path) -> None:
    root.mkdir(parents=True, exist_ok=True)
    for rel, content in task.files.items():
        path = root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8")


def run_verify(task: BenchTask, workspace: Path) -> bool:
    proc = subprocess.run(
        task.verify_cmd,
        cwd=workspace,
        shell=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        timeout=30,
    )
    return proc.returncode == 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Run local Mocon Coding Harness benchmark.")
    parser.add_argument("--self-test", action="store_true", help="Verify all tasks fail initially.")
    parser.add_argument("--suite", choices=["basic", "hard", "all"], default="all")
    parser.add_argument("--mocon-bin", type=Path, default=Path("target/release/mocon"))
    parser.add_argument("--model", type=str, default=None)
    parser.add_argument("--provider-url", type=str, default=None)
    parser.add_argument("--protocol", type=str, default=None)
    parser.add_argument("--api-key-env", type=str, default=None)
    parser.add_argument("--advisor-cmd", type=str, default=None, help="Pass --advisor-cmd stdio sidecar to mocon.")
    parser.add_argument("--no-critic", action="store_true", help="Disable Independent Critic.")
    parser.add_argument("--use-verify-cmd", action="store_true", help="Pass --verify-cmd Goal Mode to mocon.")
    parser.add_argument("--max-rounds", type=int, default=32)
    parser.add_argument("--output-dir", type=Path, default=None)
    args = parser.parse_args(argv)

    selected = (
        TASKS
        if args.suite == "basic"
        else HARD_TASKS
        if args.suite == "hard"
        else TASKS + HARD_TASKS
    )

    if args.self_test:
        for task in selected:
            with tempfile.TemporaryDirectory() as tmp:
                ws = Path(tmp)
                materialize(task, ws)
                if run_verify(task, ws):
                    print(f"ERROR: task {task.task_id} passed before agent ran!", file=sys.stderr)
                    return 1
        print(f"SELF_TEST_OK: all {len(selected)} tasks fail cleanly before agent edits.")
        return 0

    out_dir = args.output_dir or Path(tempfile.mkdtemp(prefix="mocon-local-bench-"))
    out_dir.mkdir(parents=True, exist_ok=True)
    trajectories: list[Path] = []
    passed = 0

    for task in selected:
        ws = out_dir / task.task_id / "workspace"
        traj = out_dir / task.task_id / f"{task.task_id}_trajectory.json"
        materialize(task, ws)

        cmd = [
            str(args.mocon_bin),
            "--harness-run",
            "--workspace",
            str(ws),
            "--prompt",
            task.prompt,
            "--max-rounds",
            str(args.max_rounds),
            "--trajectory",
            str(traj),
        ]
        if args.model:
            cmd.extend(["--model", args.model])
        if args.provider_url:
            cmd.extend(["--provider-url", args.provider_url])
        if args.protocol:
            cmd.extend(["--protocol", args.protocol])
        if args.api_key_env:
            cmd.extend(["--api-key-env", args.api_key_env])
        if args.advisor_cmd:
            cmd.extend(["--advisor-cmd", args.advisor_cmd])
        if args.no_critic:
            cmd.append("--no-critic")
        if args.use_verify_cmd:
            cmd.extend(["--verify-cmd", task.verify_cmd])

        t0 = time.monotonic()
        subprocess.run(cmd, env=os.environ.copy(), check=False)
        elapsed = time.monotonic() - t0
        ok = run_verify(task, ws)
        passed += int(ok)
        if traj.is_file():
            trajectories.append(traj)
        print(f"[{task.task_id}] {'PASS' if ok else 'FAIL'} ({elapsed:.1f}s)")

    summary: dict[str, Any] = {
        "suite": args.suite,
        "passed": passed,
        "total": len(selected),
        "resolve_rate": round(passed / len(selected), 4),
    }
    if trajectories:
        summary["trajectory_stats"] = analyze_files(trajectories)
    print(json.dumps(summary, indent=2, ensure_ascii=False))
    return 0 if passed == len(selected) else 1


if __name__ == "__main__":
    raise SystemExit(main())
