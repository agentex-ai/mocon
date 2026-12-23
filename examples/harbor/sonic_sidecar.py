#!/usr/bin/env python3
"""Stdio JSONL sidecar bridging Mocon Coding Harness (`--advisor-cmd`) to SonicDecision-Nano.

Zero TCP ports, zero HTTP RPC overhead, zero PyTorch dependency: loads `onnx/backbone.onnx`
and calibrated temperature `effective_tau` from a `sonicdecision-pack/v1` directory, pre-encodes
the decision menu once into unit-hypersphere embeddings (Z_C), and scores each stdin JSON line
in ~10-20ms on CPU.

Protocol:
    stdin  <- {"task": "completion_check", "text": "..."}
    stdout -> {"label": "...", "confidence": 0.91, "margin": 0.82, "should_continue": false, "needs_escalation": false, "reason": "..."}
"""

from __future__ import annotations

import argparse
import json
import sys
import time
from pathlib import Path

import numpy as np
import onnxruntime as ort
from safetensors import safe_open
from tokenizers import Tokenizer

CANDIDATES = [
    (
        "complete_and_verified",
        "The coding task is fully completed, all required files were edited, and tests or commands passed.",
    ),
    (
        "incomplete_or_deflecting",
        "The task is incomplete, tests are still failing, or the response only suggests next steps without verifying.",
    ),
]


class SonicNanoSidecar:
    def __init__(self, pack_dir: Path, escalation_threshold: float = 0.70) -> None:
        manifest = json.loads((pack_dir / "manifest.json").read_text(encoding="utf-8"))
        self.tau = float(manifest.get("effective_tau", 0.05465))
        self.escalation_threshold = float(
            escalation_threshold or manifest.get("escalation_threshold", 0.60)
        )
        self.tokenizer = Tokenizer.from_file(str(pack_dir / "tokenizer.json"))
        self.tokenizer.enable_truncation(max_length=512)
        self.tokenizer.enable_padding(pad_id=0, pad_token="<pad>")
        self.id_map: np.ndarray | None = None
        bb_st = pack_dir / "backbone.safetensors"
        if bb_st.is_file():
            with safe_open(str(bb_st), framework="numpy") as sf:
                bb_meta = json.loads((sf.metadata() or {}).get("meta", "{}"))
            keep_ids = bb_meta.get("keep_ids")
            if keep_ids:
                orig_vocab = max(int(max(keep_ids)) + 1, self.tokenizer.get_vocab_size())
                self.id_map = np.full(
                    orig_vocab, 3 if 3 < len(keep_ids) else 0, dtype=np.int64
                )
                self.id_map[np.asarray(keep_ids, dtype=np.int64)] = np.arange(
                    len(keep_ids), dtype=np.int64
                )
        backbone_path = pack_dir / "onnx" / "backbone.onnx"
        self.sess = ort.InferenceSession(
            str(backbone_path), providers=["CPUExecutionProvider"]
        )
        self.input_names = {i.name for i in self.sess.get_inputs()}
        self.labels = [c[0] for c in CANDIDATES]
        self.z_c = self._encode([f"passage: {c[1]}" for c in CANDIDATES])

    def _encode(self, texts: list[str], max_length: int = 512) -> np.ndarray:
        self.tokenizer.enable_truncation(max_length=max_length)
        encoded = self.tokenizer.encode_batch(texts)
        input_ids = np.array([e.ids for e in encoded], dtype=np.int64)
        if self.id_map is not None:
            input_ids = self.id_map[np.clip(input_ids, 0, len(self.id_map) - 1)]
        attention_mask = np.array([e.attention_mask for e in encoded], dtype=np.int64)
        token_type_ids = np.zeros_like(input_ids, dtype=np.int64)
        enc = {
            "input_ids": input_ids,
            "attention_mask": attention_mask,
            "token_type_ids": token_type_ids,
        }
        feeds = {k: v for k, v in enc.items() if k in self.input_names}
        out = self.sess.run(None, feeds)[0]
        if out.ndim == 3:
            mask = enc["attention_mask"][..., None].astype(np.float32)
            pooled = (out * mask).sum(axis=1) / np.clip(mask.sum(axis=1), 1e-6, None)
        else:
            pooled = out
        norms = np.linalg.norm(pooled, axis=-1, keepdims=True)
        return (pooled / np.clip(norms, 1e-6, None)).astype(np.float32)

    def evaluate(self, text: str) -> dict:
        t0 = time.perf_counter()
        z_x = self._encode([f"query: {text}"])[0]
        logits = (self.z_c @ z_x) / self.tau
        logits = logits - float(np.max(logits))
        probs = np.exp(logits)
        probs = probs / float(np.sum(probs))
        order = np.argsort(-probs)
        top1_idx, top2_idx = int(order[0]), int(order[1])
        conf = float(probs[top1_idx])
        margin = float(probs[top1_idx] - probs[top2_idx])
        label = self.labels[top1_idx]
        needs_escalation = conf < self.escalation_threshold or margin < 0.08
        ms = (time.perf_counter() - t0) * 1000.0
        return {
            "label": label,
            "confidence": round(conf, 4),
            "margin": round(margin, 4),
            "should_continue": label == "incomplete_or_deflecting",
            "needs_escalation": bool(needs_escalation),
            "latency_ms": round(ms, 2),
            "reason": f"SonicDecision-Nano {label} (p={conf:.2f}, margin={margin:.2f}, {ms:.1f}ms)",
        }


def main() -> None:
    parser = argparse.ArgumentParser(description="SonicDecision-Nano stdio JSONL sidecar")
    parser.add_argument(
        "--pack",
        type=Path,
        required=True,
        help="Local path to SonicDecision-Nano pack directory",
    )
    parser.add_argument(
        "--escalation-threshold",
        type=float,
        default=0.70,
        help="Escalate to System-2 Critic when confidence < threshold",
    )
    args = parser.parse_args()

    sidecar = SonicNanoSidecar(args.pack, escalation_threshold=args.escalation_threshold)

    for raw_line in sys.stdin:
        line = raw_line.lstrip("\ufeff").strip()
        if not line:
            continue
        try:
            req = json.loads(line)
            verdict = sidecar.evaluate(str(req.get("text", "")))
        except Exception as exc:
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
