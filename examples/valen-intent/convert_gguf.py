"""Prepare the VALEN v1.4 tool-route GGUF and readout once for the native runtime."""

import json
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

from safetensors import safe_open
from safetensors.torch import load_file, save_file
import torch
import yaml


def convert(base: Path, adapter: Path, llama_cpp: Path, output: Path) -> None:
    manifest = yaml.safe_load((adapter / "manifest.yaml").read_text(encoding="utf-8"))
    decision = json.loads((adapter / "decision_config.json").read_text(encoding="utf-8"))
    lora = json.loads((adapter / "adapter_config.json").read_text(encoding="utf-8"))
    if (
        manifest["id"] != "valen.agents.tool-route"
        or manifest["version"] != "1.4.0"
        or manifest["base"]["version"] != "v1.4"
        or decision["prompt_layout"] != "live-last"
        or decision["codes"][:24] != list("ABCDEFGHIJKLMNOPQRSTUVWX")
        or lora["peft_type"] != "LORA"
        or lora["use_dora"] or lora["use_rslora"] or lora["alpha_pattern"] or lora["rank_pattern"]
    ):
        raise ValueError("Expected the published VALEN v1.4 tool-route adapter")
    scale = lora["lora_alpha"] / lora["r"]
    config = json.loads((base / "config.json").read_text(encoding="utf-8"))
    if config["architectures"] != ["Qwen3_5Model"] or config["text_config"]["hidden_size"] != 1024:
        raise ValueError("Expected the VALEN v1.4 base")
    config["architectures"] = ["Qwen3_5ForConditionalGeneration"]
    readout = load_file(adapter / "readout.safetensors")["weight"][:24].float()
    if tuple(readout.shape) != (24, 1024):
        raise ValueError("Unexpected tool-route readout dimensions")
    output.mkdir(parents=True, exist_ok=True)
    torch.set_num_threads(8)
    with TemporaryDirectory(prefix="valen-tool-route-") as tmp:
        merged = Path(tmp)
        for name in ("chat_template.jinja", "tokenizer.json", "tokenizer_config.json", "processor_config.json"):
            shutil.copyfile(base / name, merged / name)
        (merged / "config.json").write_text(json.dumps(config), encoding="utf-8")
        weights = load_file(adapter / "adapter_model.safetensors")
        used = set()
        text_weights = {}
        with safe_open(base / "model.safetensors", framework="pt") as model:
            for name in model.keys():
                if not name.startswith("language_model."):
                    continue
                value = model.get_tensor(name)
                if name.endswith(".weight"):
                    prefix = "base_model.model." + name.removesuffix(".weight")
                    a, b = prefix + ".lora_A.weight", prefix + ".lora_B.weight"
                    if a in weights:
                        value = (value.float() + scale * (weights[b].float() @ weights[a].float())).to(value.dtype)
                        used.update((a, b))
                text_weights["model." + name] = value
            if used != weights.keys():
                raise ValueError("Some adapter tensors do not match the VALEN base")
            save_file(text_weights, merged / "model.safetensors", metadata={"format": "pt"})
        del text_weights
        subprocess.run(
            [sys.executable, str(llama_cpp / "convert_hf_to_gguf.py"), str(merged), "--outtype", "f16",
             "--outfile", str(output / "tool-route-f16.gguf")],
            check=True,
        )
    (output / "tool-route.json").write_text(json.dumps({
        "version": 1,
        "instructions": manifest["functions"]["tool"]["instructions"],
        "temperature": decision["temperature"],
        "weights": readout.tolist(),
    }), encoding="utf-8")


if __name__ == "__main__":
    if len(sys.argv) != 5:
        raise SystemExit("Usage: convert_gguf.py <valen-base> <tool-route-adapter> <llama.cpp source> <output directory>")
    convert(*map(Path, sys.argv[1:]))
