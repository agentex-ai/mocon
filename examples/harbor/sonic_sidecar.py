#!/usr/bin/env python3
"""Stdio JSONL sidecar bridging Mocon Coding Harness (`--advisor-cmd`) to SonicDecision-Nano.

Zero TCP ports, zero HTTP RPC overhead: reads 1 JSON line per request from stdin and writes
1 calibrated JSON verdict line to stdout, staying warm in RAM for the lifetime of the harness.

Protocol:
    stdin  <- {"task": "completion_check", "text": "..."}
    stdout -> {"label": "...", "confidence": 0.91, "should_continue": false, "needs_escalation": false, "reason": "..."}

Usage:
    mocon-harness --advisor-cmd "python examples/harbor/sonic_sidecar.py --pack /path/to/SonicDecision-Nano" ...
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

CANDIDATES = [
    (
        "complete_and_verified",
        "The coding task is fully completed, files were updated, and tests or commands verified success.",
    ),
    (
        "incomplete_or_deflecting",
        "The response is incomplete, only outlines a plan, asks the user to run steps, or has unverified failures.",
    ),
]


def _load_sonic_client(pack_dir: Path, sdk_dir: Path | None):
    if sdk_dir and sdk_dir.is_dir():
        sys.path.insert(0, str(sdk_dir))
    import numpy as np
    import onnxruntime as ort
    from sonicdecision import EmbedderBackend, SonicDecisionClient
    from transformers import AutoTokenizer

    tokenizer = AutoTokenizer.from_pretrained(str(pack_dir))
    backbone_path = pack_dir / "onnx" / "backbone.onnx"
    sess = ort.InferenceSession(str(backbone_path), providers=["CPUExecutionProvider"])
    input_names = {i.name for i in sess.get_inputs()}

    class OnnxEmbedder(EmbedderBackend):
        def encode(self, texts, max_length=512):
            enc = tokenizer(
                list(texts),
                padding=True,
                truncation=True,
                max_length=max_length,
                return_tensors="np",
            )
            feeds = {k: v for k, v in enc.items() if k in input_names}
            out = sess.run(None, feeds)[0]
            if out.ndim == 3:
                mask = enc["attention_mask"][..., None].astype(np.float32)
                pooled = (out * mask).sum(axis=1) / np.clip(mask.sum(axis=1), 1e-6, None)
            else:
                pooled = out
            norms = np.linalg.norm(pooled, axis=-1, keepdims=True)
            return (pooled / np.clip(norms, 1e-6, None)).astype(np.float32)

    return SonicDecisionClient(
        pack_dir=str(pack_dir),
        embedder=OnnxEmbedder(),
        use_onnx_heads=True,
        escalation_threshold=0.75,
    )


def main() -> None:
    parser = argparse.ArgumentParser(description="SonicDecision-Nano stdio JSONL sidecar")
    parser.add_argument("--pack", type=Path, required=True, help="Local path to SonicDecision-Nano pack directory")
    parser.add_argument("--sdk-dir", type=Path, default=None, help="Optional path to SonicDecision/sdk/python")
    args = parser.parse_args()

    client = _load_sonic_client(args.pack, args.sdk_dir)

    for raw_line in sys.stdin:
        line = raw_line.strip()
        if not line:
            continue
        try:
            req = json.loads(line)
            text = str(req.get("text", ""))
            res = client.choice(text, CANDIDATES)
            verdict = {
                "label": res.choice,
                "confidence": round(float(res.confidence), 4),
                "margin": round(float(res.margin), 4),
                "should_continue": res.choice == "incomplete_or_deflecting",
                "needs_escalation": bool(res.needs_escalation),
                "reason": f"SonicDecision-Nano {res.choice} (p={res.confidence:.2f}, margin={res.margin:.2f})",
            }
        except Exception as exc:  # fail-open: escalate to System-2 on any error
            verdict = {
                "label": "error",
                "confidence": 0.0,
                "should_continue": False,
                "needs_escalation": True,
                "reason": f"sidecar error: {exc}",
            }
        sys.stdout.write(json.dumps(verdict, ensure_ascii=False) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
