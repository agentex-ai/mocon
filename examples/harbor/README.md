# Mocon × Harbor 评测指南（Terminal-Bench / SWE-bench）

本目录提供将 `mocon --harness-run` 接入 [Harbor](https://github.com/laude-institute/harbor) 与 `harness-hub/harness-leaderboard` 的最小适配层与轨迹归因工具。

## 1. 构建无头 Linux 二进制（用于 Harbor 容器）

在 Linux 主机或容器内禁用桌面 GUI 与 WebRTC 特性，构建轻量无头二进制：

```sh
cargo build --locked --release --no-default-features -p mocon
# 产物位于 target/release/mocon
```

## 2. 本地冒烟测试

```sh
ANTHROPIC_API_KEY=... ./target/release/mocon --harness-run \
  --workspace /path/to/repo \
  --model claude-sonnet-4-6 \
  --prompt "运行测试并修复所有失败用例" \
  --trajectory /tmp/mocon-trajectory.json
```

或使用 OpenAI 兼容接口（如 DeepSeek / vLLM / OpenAI）：

```sh
OPENAI_API_KEY=... OPENAI_BASE_URL=https://api.openai.com/v1 \
  ./target/release/mocon --harness-run \
  --workspace /path/to/repo \
  --model gpt-4.1 \
  --prompt "修复仓库中的单测失败" \
  --trajectory /tmp/mocon-trajectory.json
```

## 3. 接入 Harbor 跑分

```sh
export MOCON_BINARY=$PWD/target/release/mocon
export ANTHROPIC_API_KEY=...

harbor run -d terminal-bench@2.0 \
  --agent-import-path examples.harbor.mocon_harbor_agent:MoconHarborAgent \
  -m anthropic/claude-sonnet-4-6
```

## 4. 本地 5 题微基准快速回归（无需 Harbor）

在跑完整 Harbor 云端评测前，可以用内置的 5 题本地编程基准（跨文件 Bug 修复、CSV 去重 CLI、SemVer 排序、LRU 淘汰、深合并配置）快速对比不同模型与提示词效果：

```sh
# 校验 5 道基准题初始均失败（无需 API Key）
python examples/harbor/local_bench.py --self-test

# 使用真模型跑 5 题基准并输出通过率、轮次、token 与延迟统计
ANTHROPIC_API_KEY=... python examples/harbor/local_bench.py \
  --mocon-bin target/release/mocon \
  --model claude-sonnet-4-6 \
  --protocol anthropic-messages
```

## 5. 轨迹统计与失败归因

```sh
python examples/harbor/analyze_trajectories.py /path/to/harbor/jobs/latest
```

脚本会汇总任务完成状态、平均轮次、平均工具调用次数、上下文压缩次数、平均 token 消耗、P50/P95 延迟以及各类工具的失败分布，方便针对性迭代系统提示词与工具原语。
