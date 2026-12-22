# Valen-Decision 1.5 本地量化与视觉压缩对比资料

本文档记录 Mocon 将本地工作流路由与视觉决策从 `Valen-Decision 1.5` 原版权重（`Q8_0` + `F32 mmproj`，合计 `1,175 MiB`）压缩至 **641.9 MiB（-45.4%）** 的实测数据与选型依据。

## 1. 测试环境与基准

- **硬件 / 运行时**：Windows AMD64，Valen patched `llama.cpp`（`llama-server.exe` CPU 模式，`-ngl 0 -t 8 -c 4096`）。
- **纯文本基线**：
  - 28 题合成路由集（`target/intent-bench/compare.py`）。
  - 27 题 Mocon 真实路由回放（`target/report-valen-decisions-remote-records.json`）。
- **视觉基线**：12 题本地视觉 smoke test（8 张几何图形 + 4 张真实马克杯场景图）。

---

## 2. `mmproj`（视觉投影器）量化对比

原版 `vision-native-limits-F32.gguf`（383.7 MiB）全部为 `F32` 权重。搭配原版 `Q8_0` 主模型、`--image-min-tokens 32 --image-max-tokens 64` 实测：

| mmproj 精度 | 体积 | 体积变化 | 视觉准确率 | 平均耗时 | 最低置信度 |
|---|---:|---:|---:|---:|---:|
| 原版 F32（`64–256` tokens） | 383.7 MiB | 基线 | 12/12 | 1,304.6 ms | 0.621 |
| 原版 F32（`32–64` tokens） | 383.7 MiB | 0% | 12/12 | 671.7 ms | 0.621 |
| `mmproj-F16` | 197.7 MiB | -48.5% | 12/12 | 760.9 ms | 0.654 |
| `mmproj-Q8_0` | 110.6 MiB | -71.2% | 12/12 | 1,429.4 ms | 0.594 |
| **`mmproj-Q4_K_M`** | **73.6 MiB** | **-80.8%** | **12/12** | **704.4 ms** | **0.751** |

**结论**：`mmproj-Q4_K_M` 体积最小（立省 310 MiB）、CPU 上比 `Q8_0` 快约一倍、12/12 全对且最低置信度高于原版 `F32`。

---

## 3. 主模型（0.8B）量化对比

均搭配 `mmproj-Q4_K_M`（73.6 MiB）与 `--image-min-tokens 32 --image-max-tokens 64`（使用 `llama-quantize --allow-requantize` 从 `Q8_0` 转换）：

| 主模型方案 | 主模型 | 总权重 | 相比原版 | 同口径 28 题文本 | Mocon 实测 27 题一致性 | 文本热态 P50 | 视觉 12 题 |
|---|---:|---:|---:|---:|---:|---:|---:|
| 原版 `Q8_0` | 791.3 MiB | 865.0 MiB | -26.4% | 21/28 | 27/27（基准） | 2,759.7 ms | 12/12（697.5 ms） |
| `Q6_K` | 617.7 MiB | 691.3 MiB | -41.2% | 21/28 | — | 2,398.3 ms | 12/12（671.7 ms） |
| **`Q5_K_M`** | **568.3 MiB** | **641.9 MiB** | **-45.4%** | **21/28** | **26/27（无误路由）** | **2,308.9 ms** | **12/12（678.2 ms）** |
| `Q4_K_M` | 521.9 MiB | 595.5 MiB | -49.3% | 19/28 | — | 2,302.0 ms | 12/12（612.3 ms） |
| `Q4_K_M` + `embQ4_K` | 459.4 MiB | 533.0 MiB | -54.6% | 20/28 | 24/27（+2 误路由） | 2,227.7 ms | 12/12（619.9 ms） |

- `Q5_K_M` 在 Mocon 27 题真实路由回放中仅 1 条差异（将 `local_search` 保守判为 `ask_user`，置信度 `0.304`），未新增错误工作流。
- `Q4_K_M + embQ4_K` 将 248K 词表 `token_embd.weight` 从 257.7 MiB 压至 136.4 MiB，但会多出 2 条误路由到 `read_materials`。

---

## 4. 视觉 Token 上限与输入分辨率对比

- **服务端视觉 Token 上限**：将 `--image-min-tokens 64 --image-max-tokens 256` 调整为 **`--image-min-tokens 32 --image-max-tokens 64`**，视觉平均耗时从 **1,304.6 ms 降至 ~678 ms（快 48%）**，12/12 保持全对。
- **输入图分辨率（马克杯 4 题实测）**：

| 输入长边 | 文件大小 | 准确率 | 平均耗时 | 最低置信度 |
|---|---:|---:|---:|---:|
| 768 px | 158 KB | 4/4 | 905.7 ms | 0.621 |
| **512 px** | **81 KB** | **4/4** | **812.0 ms** | **0.903** |
| 256 px | 24 KB | 4/4 | 797.5 ms | 0.767 |
| 128 px | 7 KB | 3/4 | 588.5 ms | 0.543 |

128 px 开始出现掉点，因此 Mocon 在 [intent.rs](../crates/mocon/src/plugins/intent.rs) 中将发送给 `valen-decisions` 的图片长边上限固定为 **512 px**（超大图等比缩放并以 JPEG q85 编码，小图原样透传）。

---

## 5. 最终采用方案

- **正式权重**（合计 **641.9 MiB**）：
  - `target/Valen-Decision-1.5-0.8B-Q5_K_M.gguf`（568.3 MiB）
  - `target/vision-native-limits-Q4_K_M.gguf`（73.6 MiB）
- **启动脚本**：[`examples/valen-intent/start-valen-local.ps1`](../examples/valen-intent/start-valen-local.ps1)（默认 `--image-min-tokens 32 --image-max-tokens 64`）。
- **验证**：`cargo test -p mocon plugins::intent`（7 passed, 0 failed）及本地 `mug-512.jpg` 端到端请求（`yes`，置信度 `0.998`，129 input tokens）。
