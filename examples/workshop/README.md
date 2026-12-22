# Mocon 墨家机关改装坊（3D 可视化插件装配原型）

面向类 DSH 微内核插件化架构的可视化原型，将 **能力插槽（Sockets）**、**机关零件（Parts）**、**外观皮肤（Skins）** 与 **界面布局（Layouts）** 统一在同一套声明式装配体系中。

## 特性亮点

- **全离线 3D 墨家机关装配台**：内置 MIT 协议的 Three.js（`vendor/three.module.min.js`），无需外部 CDN，可直接复用现有 `wry` WebView 嵌入桌面端。
- **6 大榫卯插槽联动**：动力炉（Model Gateway）、藏书脑核（Memory & Router）、灵瞳感官（Perception）、左翼文书臂（Office/WASM）、右翼工程重装臂（CAD/Media/UIA）、玄甲阵法（Hooks & Automation）。点击 3D 部位自动运镜聚焦，装卸零件带滑轨咬合动画与机械音效。
- **爆炸拆解 & 3A 协同节点**：支持 0%–100% 平滑爆炸视图（带能量榫卯导轨）以及手机 / AI Box 边云协同卫星可视化。
- **外观皮肤与界面布局全插件化**：
  - 4 套外观皮肤（墨玉青铜 / 赛博玄铁 / 赤焰机关虎 / 宣纸青瓷），实时热切 3D PBR 材质、灯光与 UI 色板；
  - 4 套界面布局（3D 改装工坊 / 墨家蓝图工程台 / 极简效率清单 / 全屏展厅模式），兼顾炫酷展示与日常高密度管理。
- **双通道宿主桥接**：同时支持桌面端 `window.ipc.postMessage`（`wry`）与本地 HTTP 桥接（`server.py`），并将当前装配方案实时导出为 `mocon-profile.toml`。

## 本地启动预览

```sh
python examples/workshop/server.py
```

随后在浏览器打开 `http://127.0.0.1:4177/`。当前装配状态会自动保存在 `.local/workshop/state.json` 与 `.local/workshop/mocon-profile.toml`。
