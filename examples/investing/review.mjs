import { readFile } from 'node:fs/promises';
import { readPrices, reviewPrices } from '../../site/public/showcase/investing/review.js';
import { backtestTrend } from '../../site/public/showcase/investing/strategy.js';

const [, , ...words] = process.argv;
const text = words.join(' ');
const strategy = text.match(/^回测均线\s*「([^」]+)」\s*用行情\s*「([^」]+)」\s*从\s*(\d{4}-\d{2}-\d{2})\s*到\s*(\d{4}-\d{2}-\d{2})[，,]\s*均线\s*(\d+)\s*期[，,]\s*单边成本\s*(\d+(?:\.\d+)?)\s*基点[。.]?$/);
const instruction = text.match(/^复盘行情\s*「([^」]+)」\s*从\s*(\d{4}-\d{2}-\d{2})\s*到\s*(\d{4}-\d{2}-\d{2})[。.]?$/);
const percent = value => `${(value * 100).toFixed(2)}%`;
try {
  if (strategy) {
    const [, symbol, file, start, end, window, feeBps] = strategy;
    const run = backtestTrend(readPrices(await readFile(file, 'utf8')), { symbol, start, end,
      window: Number(window), feeBps: Number(feeBps) });
    console.log(`${symbol} ${run.from} 至 ${run.to}。期末权益 ${run.equity.toFixed(2)}，区间变化 ${percent(run.change)}，最大收盘回撤 ${percent(run.drawdown)}，累计成本 ${run.fees.toFixed(2)}。`);
    console.log(`买入并持有的期末权益 ${run.hold.equity.toFixed(2)}，区间变化 ${percent(run.hold.change)}，最大收盘回撤 ${percent(run.hold.drawdown)}，累计成本 ${run.hold.fees.toFixed(2)}。`);
    console.log('方向\t信号日\t模拟成交日\t成交价\t成交数量\t成本');
    for (const trade of run.trades) console.log([trade.side, trade.signalDate, trade.date, trade.price.toFixed(2),
      trade.quantity.toFixed(6), trade.fee.toFixed(2)].join('\t'));
    if (run.pending) console.log(`${run.pending.signalDate} 的${run.pending.side}信号待下一个报价。`);
  } else {
    if (!instruction) throw new Error('示例 复盘行情「april-2025.csv」从 2025-04-01 到 2025-04-30');
    const [, file, start, end] = instruction;
    const { from, to, dates, series } = reviewPrices(readPrices(await readFile(file, 'utf8')), start, end);
    console.log(`${from} 至 ${to}，${dates.length} 个共同有报价的日期。`);
    console.log('标的\t起始收盘\t期末收盘\t价格变化\t最大收盘回撤');
    for (const { symbol, opening, closing, change, drawdown } of series) {
      console.log(`${symbol}\t${opening.toFixed(2)}\t${closing.toFixed(2)}\t${percent(change)}\t${percent(drawdown)}`);
    }
  }
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
