export function validDate(text) {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(text)) return false;
  const datetime = Date.parse(text);
  return Number.isFinite(datetime) && new Date(datetime).toISOString().startsWith(text);
}

export function readPrices(csv) {
  const [header, ...lines] = csv.trim().split(/\r?\n/);
  const [dateColumn, ...symbols] = header.split(',');
  if (dateColumn !== 'date' || !symbols.length || new Set(symbols).size !== symbols.length ||
      symbols.some(symbol => !/^[\w.-]{1,32}$/.test(symbol))) {
    throw new Error('首行应为 date 和不重复的标的代码');
  }
  let previousDate = '';
  const rows = lines.map((line, index) => {
    const [date, ...cells] = line.split(',');
    if (!validDate(date) || date <= previousDate || cells.length !== symbols.length) {
      throw new Error(`第 ${index + 2} 行的日期或列数有误。日期须按升序排列且唯一`);
    }
    previousDate = date;
    const values = cells.map(cell => {
      if (cell === '') return null;
      const price = Number(cell);
      if (!/^\d+(?:\.\d+)?$/.test(cell) || !Number.isFinite(price) || price <= 0) {
        throw new Error(`第 ${index + 2} 行价格应为正数。缺值可留空`);
      }
      return price;
    });
    return { date, values };
  });
  return { symbols, rows };
}

export function reviewPrices({ symbols, rows }, start, end) {
  if (!validDate(start) || !validDate(end) || start > end) throw new Error('请选择有效的起止日期');
  const common = rows.filter(({ date, values }) => date >= start && date <= end &&
    values.every(price => price !== null));
  if (common.length < 2) throw new Error('这个区间需要至少两个全部标的都有收盘价的日期');

  const first = common[0];
  const last = common.at(-1);
  const series = symbols.map((symbol, column) => {
    const opening = first.values[column];
    const closing = last.values[column];
    let peak = opening;
    let drawdown = 0;
    const points = common.map(({ values }) => {
      const price = values[column];
      peak = Math.max(peak, price);
      drawdown = Math.min(drawdown, price / peak - 1);
      return (price / opening) * 100;
    });
    return { symbol, opening, closing, change: closing / opening - 1, drawdown, points };
  });
  return { from: first.date, to: last.date, dates: common.map(({ date }) => date), series };
}
