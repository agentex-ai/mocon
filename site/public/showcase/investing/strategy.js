import { validDate } from './review.js';

export function backtestTrend(prices, { symbol, start, end, window = 5, feeBps = 10, capital = 10_000 }) {
  const column = prices.symbols.indexOf(symbol);
  if (column === -1 || !validDate(start) || !validDate(end) || start > end) {
    throw new Error('请选择有效标的和起止日期');
  }
  if (!Number.isInteger(window) || window < 2 || window > 200 ||
      !Number.isFinite(feeBps) || feeBps < 0 || feeBps > 500 || !Number.isFinite(capital) || capital <= 0) {
    throw new Error('均线须为 2 至 200 个报价期，单边成本须为 0 至 500 个基点，初始资金须大于零');
  }

  const quotes = prices.rows.filter(({ date, values }) => date <= end && values[column] !== null);
  const first = quotes.findIndex(({ date }) => date >= start);
  if (first === -1 || quotes.length - first < 2) throw new Error('区间需要至少两个标的报价');
  if (quotes.length <= window) throw new Error('可用历史不足以形成均线并测试下一期成交');

  const feeRate = feeBps / 10_000;
  const netCapital = capital / (1 + feeRate);
  const holdQuantity = netCapital / quotes[first].values[column];
  const trades = [];
  const daily = [];
  const hold = { equity: capital, drawdown: 0, fees: capital - netCapital };
  let holdPeak = capital;
  let sum = 0;
  let signal;
  let cash = capital;
  let quantity = 0;
  let fees = 0;
  let equity = capital;
  let peak = capital;
  let drawdown = 0;

  for (const [index, { date, values }] of quotes.entries()) {
    const price = values[column];
    sum += price;
    if (index >= window) sum -= quotes[index - window].values[column];
    if (index < first) continue;

    if (signal) {
      const buying = signal.side === '买入';
      const traded = buying ? cash / (1 + feeRate) / price : quantity;
      const amount = traded * price;
      const fee = amount * feeRate;
      quantity = buying ? traded : 0;
      cash = buying ? 0 : amount - fee;
      fees += fee;
      trades.push({ ...signal, date, price, quantity: traded, fee, cash });
    }

    equity = cash + quantity * price;
    peak = Math.max(peak, equity);
    drawdown = Math.min(drawdown, equity / peak - 1);
    hold.equity = holdQuantity * price;
    holdPeak = Math.max(holdPeak, hold.equity);
    hold.drawdown = Math.min(hold.drawdown, hold.equity / holdPeak - 1);
    daily.push({ date, price, cash, quantity, equity, holdEquity: hold.equity });
    signal = undefined;
    if (index + 1 >= window) {
      const wantPosition = price > sum / window;
      if (wantPosition !== (quantity > 0)) signal = { side: wantPosition ? '买入' : '卖出', signalDate: date };
    }
  }

  hold.change = hold.equity / capital - 1;
  return { from: quotes[first].date, to: quotes.at(-1).date, capital, equity, cash, quantity, fees, drawdown,
    change: equity / capital - 1, hold, daily, trades, pending: signal };
}
