# 投资复盘、策略与交易

复盘和回测共用按日期排列的价格 CSV。第一列是 `date`，其余列以标的代码命名。报价统一币种，缺值留空。均线策略用当次收盘价形成信号，使用下一次可用收盘价模拟成交，按单边基点计成本，期末持仓按最后价格计值。

在 Mocon 安装 `investment-review`，上传同一份 CSV 后输入 `回测均线：AAPL，从 2025-04-01 到 2025-04-30，均线 5 期，单边成本 10 基点`。下载 `investment-trades.csv` 和 `investment-equity.csv`。每日权益表记录均线期数、单边成本、现金、持仓和两条权益序列。买入持有基准用区间内首次报价建仓并计一次买入成本。两组回撤从初始资金开始跟踪峰值。复盘指令 `复盘行情：从 2025-04-01 到 2025-04-30` 交付 `investment-review.csv`。 [桌面用法](../../docs/guide.md#投资复盘策略与交易) · [边缘验收](check-workbench.py)

```powershell
node examples/investing/review.mjs '回测均线「AAPL」用行情「site/public/showcase/investing/april-2025.csv」从 2025-04-01 到 2025-04-30，均线 5 期，单边成本 10 基点'
```

订单示例连接 Alpaca Paper。请在本机配置模拟账户的 `APCA_API_KEY_ID` 和 `APCA_API_SECRET_KEY`。预览返回客户订单号，供提交、查询和撤销复用。股票和 ETF 使用如 `AAPL`、`VOO` 的代码，加密现货使用如 `BTC/USD` 的币对。

```powershell
python examples/investing/order.py '预览模拟限价买入「AAPL」数量 1 限价 190'
python examples/investing/order.py '提交模拟订单「mocon-填写预览返回的编号」'
python examples/investing/order.py '查询模拟订单「mocon-填写预览返回的编号」'
python examples/investing/order.py '撤销模拟订单「mocon-填写预览返回的编号」'
```

本机在向券商提交前持久化客户订单号。提交出现超时或断线时，重复提交指令会用同一编号查询状态。运行 `python examples/investing/check-orders.py` 可复现受理后断线、查询和撤销的路径。使用自己的模拟账户可以核对券商订单及成交状态。 [Alpaca Paper](https://docs.alpaca.markets/docs/paper-trading)

## Alpaca 实盘订单

实盘使用独立的 `MOCON_ALPACA_LIVE_KEY_ID`、`MOCON_ALPACA_LIVE_SECRET_KEY` 和订单编号。预览读取券商账户 ID，并保存当次的标的、方向、数量和限价。提交时核对当前账户与预览绑定的账户一致。订单提交后，可按原编号查询或撤销。实际成交以券商回报的状态、成交数量和成交均价为准。预览中的名义金额为数量乘以限价，费用由券商结算。

```powershell
python examples/investing/order.py '预览实盘限价买入「AAPL」数量 1 限价 190'
python examples/investing/order.py '提交实盘订单「mocon-live-填写预览返回的编号」'
python examples/investing/order.py '查询实盘订单「mocon-live-填写预览返回的编号」'
python examples/investing/order.py '撤销实盘订单「mocon-live-填写预览返回的编号」'
```

本地测试使用 HTTP 回执替身验证实盘域名、独立凭据、跨账户拒绝和提交请求。启动实盘联调时使用有相应交易权限的账户。 [Alpaca 交易接口](https://docs.alpaca.markets/docs/trading-api)
