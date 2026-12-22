import { readPrices, reviewPrices } from './review.js';
import { backtestTrend } from './strategy.js';

const start = document.querySelector('#review-start');
const end = document.querySelector('#review-end');
const controls = document.querySelector('.invest-controls');
const result = document.querySelector('.invest-result');
const status = document.querySelector('.invest-status');
const canvas = document.querySelector('.invest-plot canvas');
const table = document.querySelector('.invest-values tbody');
const save = document.querySelector('#review-export');
const strategyControls = document.querySelector('.strategy-controls');
const strategySymbol = document.querySelector('#strategy-symbol');
const strategyWindow = document.querySelector('#strategy-window');
const strategyFee = document.querySelector('#strategy-fee');
const strategyStatus = document.querySelector('.strategy-status');
const strategyResult = document.querySelector('.strategy-result');
const strategyComparison = strategyResult.querySelector('.strategy-comparison tbody');
const strategyBody = document.querySelector('#strategy-trades');
const strategySave = document.querySelector('#strategy-export');
const equitySave = document.querySelector('#equity-export');
const rootStyle = getComputedStyle(document.documentElement);
const readPalette = () => Object.fromEntries([...document.querySelectorAll('.invest-legend li')].map(item =>
  [item.dataset.symbol, getComputedStyle(item).getPropertyValue('--series').trim()]));
const dashes = { AAPL: [], VOO: [2, 4], 'BTC-USD': [7, 4] };
const priceFormat = new Intl.NumberFormat('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
const percentFormat = new Intl.NumberFormat('zh-CN', { style: 'percent', maximumFractionDigits: 2, signDisplay: 'exceptZero' });
let current;
let downloadUrl;

function draw() {
  if (!current || result.hidden) return;
  const { dates, series } = current;
  const { clientWidth: width, clientHeight: height } = canvas;
  if (!width || !height) return;
  const ratio = devicePixelRatio;
  canvas.width = Math.round(width * ratio);
  canvas.height = Math.round(height * ratio);
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  ctx.scale(ratio, ratio);
  ctx.font = '12px system-ui, sans-serif';
  const margin = { top: 14, right: 18, bottom: 30, left: 38 };
  const right = width - margin.right;
  const bottom = height - margin.bottom;
  const values = series.flatMap(asset => asset.points);
  const low = Math.min(95, Math.floor(Math.min(...values) / 5) * 5);
  const high = Math.max(105, Math.ceil(Math.max(...values) / 5) * 5);
  const first = Date.parse(dates[0]);
  const duration = Date.parse(dates.at(-1)) - first;
  const x = date => margin.left + (Date.parse(date) - first) / duration * (right - margin.left);
  const y = value => margin.top + (high - value) / (high - low) * (bottom - margin.top);
  const ink = rootStyle.getPropertyValue('--color-muted').trim();
  ctx.fillStyle = ink;
  ctx.textBaseline = 'middle';
  for (let value = low; value <= high; value += 5) {
    ctx.strokeStyle = rootStyle.getPropertyValue(value === 100 ? '--color-muted' : '--color-rule').trim();
    ctx.beginPath();
    ctx.moveTo(margin.left, y(value));
    ctx.lineTo(right, y(value));
    ctx.stroke();
    ctx.textAlign = 'right';
    ctx.fillText(String(value), margin.left - 7, y(value));
  }
  const ticks = width > 450 && dates.length > 2
    ? [dates[0], dates[Math.floor(dates.length / 2)], dates.at(-1)] : [dates[0], dates.at(-1)];
  for (const [index, date] of ticks.entries()) {
    ctx.textAlign = index === 0 ? 'left' : index === ticks.length - 1 ? 'right' : 'center';
    ctx.fillText(date.slice(5), x(date), bottom + 17);
  }
  const palette = readPalette();
  ctx.lineWidth = 2.3;
  ctx.lineJoin = 'round';
  for (const asset of series) {
    ctx.strokeStyle = palette[asset.symbol];
    ctx.setLineDash(dashes[asset.symbol]);
    ctx.beginPath();
    ctx.moveTo(x(dates[0]), y(asset.points[0]));
    for (let index = 1; index < dates.length; index++) ctx.lineTo(x(dates[index]), y(asset.points[index]));
    ctx.stroke();
  }
}

window.addEventListener('mocon:themechange', () => draw());

function show(prices) {
  try {
    current = reviewPrices(prices, start.value, end.value);
    const rows = current.series.map(({ symbol, opening, closing, change, drawdown }) => {
      const row = document.createElement('tr');
      const title = document.createElement('th');
      title.scope = 'row';
      title.textContent = symbol;
      row.append(title);
      for (const value of [percentFormat.format(change), percentFormat.format(drawdown),
        priceFormat.format(opening), priceFormat.format(closing)]) {
        row.insertCell().textContent = value;
      }
      return row;
    });
    table.replaceChildren(...rows);
    const output = ['symbol,from,to,dates,first_close,last_close,price_change_percent,max_close_drawdown_percent',
      ...current.series.map(({ symbol, opening, closing, change, drawdown }) =>
        [symbol, current.from, current.to, current.dates.length, opening.toFixed(2), closing.toFixed(2),
          (change * 100).toFixed(2), (drawdown * 100).toFixed(2)].join(','))];
    if (downloadUrl) URL.revokeObjectURL(downloadUrl);
    downloadUrl = URL.createObjectURL(new Blob([output.join('\n') + '\n'], { type: 'text/csv;charset=UTF-8' }));
    save.href = downloadUrl;
    save.download = `复盘-${current.from}-${current.to}.csv`;
    status.textContent = `${current.from} 至 ${current.to}，${current.dates.length} 个共同有报价的日期。`;
    result.hidden = false;
    draw();
  } catch (error) {
    current = undefined;
    result.hidden = true;
    status.textContent = error.message;
  }
}

function simulate(prices) {
  try {
    const symbol = strategySymbol.value;
    const window = strategyWindow.valueAsNumber;
    const feeBps = strategyFee.valueAsNumber;
    const run = backtestTrend(prices, { symbol, start: start.value, end: end.value, window, feeBps });
    const pending = run.pending ? ` ${run.pending.signalDate} 的${run.pending.side}信号待下一个报价。` : '';
    strategyStatus.textContent = `${symbol} 从 ${run.from} 至 ${run.to}，共 ${run.trades.length} 笔模拟成交。${pending}`;
    const dollars = value => `$${priceFormat.format(value)}`;
    strategyComparison.replaceChildren(...[
      ['期末权益', 'equity', dollars], ['区间变化', 'change', value => percentFormat.format(value)],
      ['最大收盘回撤', 'drawdown', value => percentFormat.format(value)], ['累计成本', 'fees', dollars],
    ].map(([title, key, format]) => {
      const row = document.createElement('tr');
      const label = document.createElement('th');
      label.scope = 'row';
      label.textContent = title;
      row.append(label);
      for (const scenario of [run, run.hold]) row.insertCell().textContent = format(scenario[key]);
      return row;
    }));
    const rows = run.trades.map(({ side, signalDate, date, price, quantity, fee }) =>
      [side, signalDate, date, price.toFixed(2), quantity.toFixed(6), fee.toFixed(2)]);
    strategyBody.replaceChildren(...rows.map(values => {
      const row = document.createElement('tr');
      for (const value of values) row.insertCell().textContent = value;
      return row;
    }));
    const csv = ['symbol,side,signal_date,trade_date,price_usd,quantity,fee_usd',
      ...rows.map(values => [symbol, ...values].join(','))];
    strategySave.href = `data:text/csv;charset=UTF-8,${encodeURIComponent('\uFEFF' + csv.join('\n') + '\n')}`;
    strategySave.download = `模拟成交-${symbol}-${run.from}-${run.to}.csv`;
    const equityRows = ['symbol,date,close,window,fee_bps,initial_capital,cash,quantity,strategy_equity,buy_hold_equity',
      ...run.daily.map(({ date, price, cash, quantity, equity, holdEquity }) =>
        [symbol, date, price, window, feeBps, run.capital.toFixed(2), cash.toFixed(2), quantity.toFixed(9),
          equity.toFixed(2), holdEquity.toFixed(2)].join(','))];
    equitySave.href = `data:text/csv;charset=UTF-8,${encodeURIComponent(equityRows.join('\n') + '\n')}`;
    equitySave.download = `每日权益-${symbol}-${run.from}-${run.to}.csv`;
    strategyResult.hidden = false;
  } catch (error) {
    strategyResult.hidden = true;
    strategyStatus.textContent = error.message;
  }
}

try {
  status.textContent = '正在读取存档收盘价…';
  const response = await fetch(new URL('april-2025.csv', import.meta.url));
  if (!response.ok) throw new Error('报价暂时无法读取，可以下载 CSV 查看。');
  const prices = readPrices(await response.text());
  const dates = prices.rows.filter(({ values }) => values.every(value => value !== null)).map(({ date }) => date);
  const update = () => {
    show(prices);
    simulate(prices);
  };
  for (const choice of [start, end]) {
    for (const date of dates) choice.add(new Option(date, date));
    choice.addEventListener('change', update);
  }
  for (const symbol of prices.symbols) strategySymbol.add(new Option(symbol, symbol));
  strategyControls.addEventListener('submit', event => { event.preventDefault(); simulate(prices); });
  end.value = dates.at(-1);
  controls.hidden = false;
  strategyControls.hidden = false;
  update();
  new ResizeObserver(draw).observe(canvas);
} catch (error) {
  status.textContent = error.message;
}
