# Looped Qwen

This model plugin connects Mocon to the OpenAI-compatible service provided by
[loopedqwen](https://github.com/jasontitus/loopedqwen). The plugin does not
download model weights or start the service.

## Start a service

For CUDA/vLLM, install the upstream plugin and start its server. The default
Mocon endpoint is `http://127.0.0.1:8000/v1`.

```sh
pip install "git+https://github.com/jasontitus/loopedqwen.git#subdirectory=vllm_looped_qwen38"
vllm serve Qwen/Qwen3.8-27B \
  --hf-overrides '{"architectures":["LoopedQwen3_5ForCausalLM"]}' \
  --dtype bfloat16 \
  --max-model-len 81920
```

On Apple Silicon, use the upstream MLX-Serve build and change `base_url` in
`model.toml` to `http://127.0.0.1:11234/v1`, and change the model field to
`Looped-Qwen3.8-27B`.

Install this directory as a model plugin, then select `loopedqwen/qwen` in
Mocon. The route is compatible with tool calls supported by the upstream
service.

## 2B and 0.8B experiments

The upstream repository currently publishes trained loop adapters for the
Qwen3.8 27B family. Changing the model name to Qwen3.5-2B or Qwen3.5-0.8B
does not create a trained recurrent model. Use the same benchmark with a
separate OpenAI-compatible service for either base model, then compare a
trained adapter or an outer draft/critique/rewrite loop against the stock
model.

If a separately trained small-model adapter is served on the same endpoint,
add a route in Mocon's `models.toml` and point it at that upstream model name.

```toml
[routes]
qwen35-2b-looped = [
  { provider = "plugin/loopedqwen", model = "Qwen3.5-2B-looped", tools = true },
]
```

Use the same shape for `Qwen3.5-0.8B-looped`. The model name is deliberately
left to the service because the upstream project does not publish those two
adapters yet.

```sh
python -X utf8 examples/tool-argument-bench.py \
  --url http://127.0.0.1:8000 \
  --model Qwen3.5-2B > qwen35-2b.jsonl

python -X utf8 examples/loopedqwen/compare_tool_bench.py \
  --baseline qwen35-2b.jsonl \
  --candidate qwen35-2b-looped.jsonl
```

The comparison reports first-pass accuracy, final accuracy after the existing
retry policy, retry rate, mean output tokens, and P50/P95 request time. It only
claims an improvement when both JSONL files contain the same case keys.
