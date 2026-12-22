"""Prepare a LongMemEval-s run with local all-MiniLM-L6-v2 embeddings."""

import argparse
import hashlib
import json
import re
import textwrap
from pathlib import Path

import numpy as np
import torch
from transformers import AutoModel, AutoTokenizer


def prepare(dataset, unit):
    texts = {}
    cases = []

    def index(text):
        return texts.setdefault(text, len(texts))

    for case in dataset:
        question = case["question"]
        if unit == "memory":
            # Mirror the workflow tool's query bounds without an LLM rewriting the prompt.
            question = " ".join(question.split())[:240].strip()
        candidates = []
        for session_id, session in zip(case["haystack_session_ids"], case["haystack_sessions"], strict=True):
            text = "\n".join(turn["content"] for turn in session if turn["role"] == "user")
            if unit == "session":
                pieces = [text] if text else []
            else:
                # ponytail: fixed-size word wrapping mirrors the 500-character memory limit.
                # Use turn-aware chunking if a separate benchmark is needed for segmentation.
                pieces = textwrap.wrap(" ".join(text.split()), width=500, break_on_hyphens=False)
            candidates.extend([session_id, index(piece)] for piece in pieces)
        cases.append({
            "id": case["question_id"],
            "kind": case["question_type"],
            "answer_sessions": case["answer_session_ids"],
            "query": index(question),
            "candidates": candidates,
        })
    return cases, list(texts)


@torch.inference_mode()
def embed(model_path, texts, destination, batch_size):
    tokenizer = AutoTokenizer.from_pretrained(model_path, local_files_only=True)
    model = AutoModel.from_pretrained(model_path, local_files_only=True).eval()
    order = sorted(range(len(texts)), key=lambda i: len(texts[i]))
    partial = destination.with_suffix(".partial")
    vectors = np.memmap(partial, dtype="<f4", mode="w+", shape=(len(texts), model.config.hidden_size))
    for start in range(0, len(order), batch_size):
        ids = order[start : start + batch_size]
        inputs = tokenizer([texts[i] for i in ids], padding=True, truncation=True, max_length=256, return_tensors="pt")
        hidden = model(**inputs).last_hidden_state
        mask = inputs["attention_mask"].unsqueeze(-1)
        pooled = (hidden * mask).sum(dim=1) / mask.sum(dim=1)
        vectors[ids] = torch.nn.functional.normalize(pooled, dim=-1).cpu().numpy()
        if start == 0 or (start // batch_size + 1) % 25 == 0 or start + len(ids) == len(order):
            print(f"embedded {start + len(ids)}/{len(order)} unique texts", flush=True)
    vectors.flush()
    del vectors
    partial.replace(destination)
    return model.config.hidden_size


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("dataset", type=Path)
    parser.add_argument("model", type=Path, help="Local all-MiniLM-L6-v2 snapshot")
    parser.add_argument("output", type=Path)
    parser.add_argument("--unit", choices=("session", "memory"), required=True)
    parser.add_argument("--threads", type=int, default=8)
    parser.add_argument("--batch", type=int, default=64)
    args = parser.parse_args()
    if args.threads < 1 or args.batch < 1:
        parser.error("--threads and --batch must be positive")
    torch.set_num_threads(args.threads)
    args.output.mkdir(parents=True, exist_ok=True)
    raw = args.dataset.read_bytes()
    dataset = json.loads(raw)
    digest = hashlib.sha256(raw).hexdigest()
    del raw
    if len(dataset) != 500:
        parser.error("expected the 500-question LongMemEval-s dataset")

    cases, texts = prepare(dataset, args.unit)
    del dataset
    if args.unit == "memory":
        # BERT's normalizer already removes these controls. Strip them from
        # the saved text as well so it passes Mocon's memory validation.
        controls = re.compile(r"[\x00-\x1f\x7f-\x9f]")
        texts = [controls.sub("", text).strip() for text in texts]
    with (args.output / "cases.jsonl").open("w", encoding="utf-8", newline="\n") as handle:
        for case in cases:
            handle.write(json.dumps(case, ensure_ascii=False) + "\n")
    # A JSONL text file preserves the exact inputs used to build the vector cache.
    with (args.output / "texts.jsonl").open("w", encoding="utf-8", newline="\n") as handle:
        for text in texts:
            handle.write(json.dumps(text, ensure_ascii=False) + "\n")
    dimensions = embed(args.model, texts, args.output / "vectors.f32", args.batch)
    metadata = {
        "unit": args.unit,
        "dataset_sha256": digest,
        "embedding_model": "sentence-transformers/all-MiniLM-L6-v2",
        "max_tokens": 256,
        "dimensions": dimensions,
        "texts": len(texts),
    }
    (args.output / "metadata.json").write_text(json.dumps(metadata, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
