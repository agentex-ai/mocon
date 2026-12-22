# Mocon 官网

站点提供中文首页和 `/en/` 英文版。构建脚本把两页、公共样式和实际应用截图复制到 `site-dist/`，并从项目现有素材中复制图标和 Demo 动图。

## 本地预览

在仓库根目录运行以下命令，然后打开本地页面。

```sh
node site/build.mjs
node site/check.mjs
python -m http.server 4173 --directory site-dist
```

[中文预览](http://localhost:4173/) · [英文预览](http://localhost:4173/en/) · [预制流程](http://localhost:4173/prepared/)

成果展在 `/showcase/` 以《沿着潮线》开场，向下滚动可查看六类场景的实际交付。构建时从原场景页面复用分镜、编程成果、Mocon Analyze 报告、办公文档、日程和投资复盘。编程场景的三维网页在访客展开时加载，家庭节点机箱 GLB 和办公原件接近可视区域时用本地 Filens 模块渲染。升级 Filens 时，使用已安装锁定依赖的 filens 仓库重新生成静态包。

```sh
node examples/filens/build-preview.mjs ../filens site/public/showcase/filens showcase
node examples/filens/build-preview.mjs ../filens site/public/showcase/filens/model showcase-model
```

已安装 Playwright 和 Edge 时，可运行 `python site/check-scenes-browser.py` 核对中英文场景入口、Mocon Analyze 报告、3D 网页下载、联机游戏录屏与源码下载、文档渲染、日程时区、分镜、检索与策略回测。`python site/check-mechanical-browser.py` 核对机箱模型的渲染、交互与 STEP 下载，`python site/check-subtitles-browser.py` 核对视频与字幕时间轴。默认检查本地预览，传入 `https://mocon.cc` 可复验线上版本。

安装 CadQuery 2.6.1 后，运行 `python site/generate-home-node-cad.py` 可按已发布的 Mocon 设计记录重建 STEP 和在线预览用 GLB。两种文件由同一装配体导出。

预制流程页以 `prepared/recipes/` 中的版本文件为来源。构建同时生成 `/prepared/index.json`、对应包和运行脚本。 [发布与接入](../docs/prepared-workflows.md)

## 重新生成编程样件

准备 Playwright、Edge、Pillow 和 Node.js 20。为小模型设置 `MOCON_PROGRAMMING_PLANNER_URL` 与 `MOCON_PROGRAMMING_PLANNER_MODEL`，为编码模型设置 `MOCON_PROGRAMMING_CODER_URL` 与 `MOCON_PROGRAMMING_CODER_MODEL`。两组地址使用 OpenAI 兼容入口，例如 `http://127.0.0.1:18429/v1`。如需鉴权，分别设置 `MOCON_PROGRAMMING_PLANNER_KEY` 或 `MOCON_PROGRAMMING_CODER_KEY`。贪吃蛇验收复用相邻 Filens 项目的 `ws` 8.20.0，亦可用 `MOCON_PROGRAMMING_WS_DIR` 指向该版本的安装目录。

```sh
python site/generate-programming.py solar pelican snake --mocon target/debug/mocon.exe --publish
```

脚本在独立 Mocon 配置下运行，每次生成与修正的记录保存在 `target/programming-*/`。中断后可用 `--resume target/programming-…` 在同一模型和提示词下继续，复用已生成的文件。带 `--publish` 时，验收通过的 HTML 或 ZIP、浏览器截图、联机实录和采用的运行记录会复制到官网源码。运行 `node site/build.mjs` 后即可检查本地预览。

已经发布的样件可用 `python site/programming_acceptance.py solar` 复跑验收。参数也可用 `pelican` 或 `snake`。

## Vercel 与 Cloudflare

在 Vercel 导入项目时，将仓库根目录设为项目目录。构建命令和输出目录已写入 `vercel.json`。也可以在已登录的终端从仓库根目录部署。

```sh
npx vercel link
npx vercel deploy --prod
```

1. 在 Vercel 项目的 **Settings → Domains** 绑定 `mocon.cc`，以 Vercel 给该域名返回的记录为准。
2. 如从其他 DNS 服务迁移，把已有记录导入 Cloudflare，核对邮件等记录后，在域名注册商处切换为 Cloudflare 为该区域分配的 nameservers。
3. 在 Cloudflare 添加 Vercel 要求的 DNS 记录，使用 **DNS only** 完成域名验证和 HTTPS 证书签发。访问 `https://mocon.cc/` 和 `https://mocon.cc/en/` 核对上线页面。

[Vercel 自定义域名配置](https://vercel.com/docs/domains/working-with-domains/add-a-domain) · [Cloudflare 完整 DNS 接入](https://developers.cloudflare.com/dns/zone-setups/full-setup/setup/)

桌面预览版放在 `site/public/downloads/`。更新 Windows x64 或 macOS Apple 芯片安装包时，更新两页首屏和「开始使用」区域的链接及签名状态。 [桌面打包说明](../docs/guide.md#构建-windows-安装包)

Android 下载入口使用 `site/public/downloads/mocon-android-preview-arm64.apk`。更新预览版时，用 [Android 构建流程](../android/README.md#构建调试-apk) 打包 ARM64 APK，再替换该文件。iPhone 版开放分发后，将两页的安装说明入口换成发布链接。
