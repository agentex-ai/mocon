import JSZip from 'jszip';
import { XMLParser } from 'fast-xml-parser';
import { loadXlsxWorkbook } from '@filens/xlsx';

type Xml = Record<string, unknown> & { ':@'?: Record<string, string>; '#text'?: string };
type Relationship = { type: string; target?: string };
type Points = Map<number, string>;

const parser = new XMLParser({
  preserveOrder: true,
  ignoreAttributes: false,
  attributeNamePrefix: '',
  parseTagValue: false,
  trimValues: false,
  transformTagName: name => name.slice(name.lastIndexOf(':') + 1),
});
const MAX_PART = 8 * 1024 * 1024;
const packageOrigin = 'https://package.invalid';

function elements(nodes: Xml[], tag: string) {
  return nodes.filter(node => Array.isArray(node[tag]));
}

function children(nodes: Xml[], tag: string): Xml[] {
  return elements(nodes, tag).flatMap(node => node[tag] as Xml[]);
}

function value(nodes: Xml[], tag: string) {
  return children(nodes, tag).map(node => node['#text'] ?? '').join('');
}

// JSZip's browser stream lets us stop inflation at the actual byte count, including for embedded XLSX files.
function readPart(zip: JSZip, path: string, limit = MAX_PART): Promise<Uint8Array | undefined> {
  const entry = zip.file(path) as (JSZip.JSZipObject & {
    internalStream(type: 'uint8array'): JSZip.JSZipStreamHelper<Uint8Array>;
  }) | null;
  if (!entry) return Promise.resolve(undefined);
  return new Promise((resolve, reject) => {
    const chunks: Uint8Array[] = [];
    let size = 0;
    const stream = entry.internalStream('uint8array');
    stream.on('data', chunk => {
      size += chunk.length;
      if (size > limit) {
        stream.pause();
        reject(new Error('演示文稿的数据部件超过读取预算'));
      } else {
        chunks.push(chunk);
      }
    }).on('end', () => {
      const data = new Uint8Array(size);
      let offset = 0;
      for (const chunk of chunks) {
        data.set(chunk, offset);
        offset += chunk.length;
      }
      resolve(data);
    }).on('error', reject).resume();
  });
}

function parseXml(bytes: Uint8Array | undefined): Xml[] {
  if (!bytes) return [];
  const text = new TextDecoder().decode(bytes);
  if (text.includes('<!DOCTYPE')) return [];
  return parser.parse(text) as Xml[];
}

async function xml(zip: JSZip, path: string): Promise<Xml[]> {
  try {
    return parseXml(await readPart(zip, path));
  } catch {
    return [];
  }
}

async function relationships(zip: JSZip, path: string) {
  const split = path.lastIndexOf('/') + 1;
  const nodes = await xml(zip, `${path.slice(0, split)}_rels/${path.slice(split)}.rels`);
  const links = new Map<string, Relationship>();
  for (const node of elements(children(nodes, 'Relationships'), 'Relationship')) {
    const { Id: id, Type: type, Target: target, TargetMode: mode } = node[':@'] ?? {};
    if (!id || !type) continue;
    let part: string | undefined;
    if (target && (!mode || mode === 'Internal') && !/^(?:[a-z][\w+.-]*:|[/\\]{2})/i.test(target)) {
      try {
        const url = new URL(target, `${packageOrigin}/${path}`);
        if (url.origin === packageOrigin && !url.search && !url.hash) {
          part = decodeURIComponent(url.pathname.slice(1));
        }
      } catch {
        // An invalid relationship still occupies its slot in the slide list.
      }
    }
    links.set(id, { type, target: part });
  }
  return links;
}

function paragraph(nodes: Xml[]) {
  return nodes.map(node => 'br' in node ? '\n' : 'tab' in node ? '\t' :
    value((node.r ?? node.fld ?? []) as Xml[], 't')).join('');
}

function* notes(root: Xml[]) {
  const shapes = children(children(children(root, 'notes'), 'cSld'), 'spTree');
  for (const shape of elements(shapes, 'sp')) {
    const properties = children(children(shape.sp as Xml[], 'nvSpPr'), 'nvPr');
    const placeholder = elements(properties, 'ph')[0];
    if (placeholder && placeholder[':@']?.type !== 'body') continue;
    for (const line of elements(children(shape.sp as Xml[], 'txBody'), 'p')) {
      for (const text of paragraph(line.p as Xml[]).split(/[\r\n]+/)) {
        if (text.trim()) yield `[演讲备注] ${text.trim()}`;
      }
    }
  }
}

function pointValues(nodes: Xml[]): Points {
  const points: Points = new Map();
  for (const point of elements(nodes, 'pt')) {
    const index = point[':@']?.idx;
    const text = value(point.pt as Xml[], 'v').trim();
    if (index && /^\d{1,7}$/.test(index) && text) points.set(Number(index), text);
  }
  return points;
}

function hierarchicalPoints(nodes: Xml[]): Points {
  const cache = children(children(nodes, 'multiLvlStrRef'), 'multiLvlStrCache');
  const levels = elements(cache, 'lvl').map(level => pointValues(level.lvl as Xml[])).reverse();
  const values: Points = new Map();
  const indices = [...new Set(levels.flatMap(level => [...level.keys()]))].sort((a, b) => a - b);
  const parents: Array<string | undefined> = [];
  for (const index of indices) {
    let changed = false;
    const path = levels.map((level, i) => {
      const current = level.get(index);
      if (changed) parents[i] = undefined;
      if (current !== undefined) {
        changed ||= current !== parents[i];
        parents[i] = current;
      }
      return current ?? (i + 1 < levels.length ? parents[i] : undefined);
    });
    values.set(index, path.filter(Boolean).join(' / '));
  }
  return values;
}

function column(letters: string) {
  return [...letters.toUpperCase()].reduce((index, char) => index * 26 + char.charCodeAt(0) - 64, 0);
}

async function embeddedWorkbook(zip: JSZip, path: string, link: string) {
  try {
    const target = (await relationships(zip, path)).get(link);
    if (!target?.type.endsWith('/package') || !target.target?.toLowerCase().endsWith('.xlsx')) return;
    const archive = await readPart(zip, target.target);
    if (!archive) return;
    const source = await JSZip.loadAsync(archive);
    const workbook = new JSZip();
    const members = Object.keys(source.files);
    if (members.length > 2048) return;
    let remaining = MAX_PART;
    // ponytail: materialize only the bounded XML used by filens. Larger embedded sheets would need a streaming sheet reader.
    for (const name of members) {
      if (!/^xl\/(?:workbook\.xml|_rels\/workbook\.xml\.rels|sharedStrings\.xml|worksheets\/.+\.xml)$/.test(name)) continue;
      const bytes = await readPart(source, name, remaining);
      if (!bytes) continue;
      remaining -= bytes.length;
      if (!new TextDecoder().decode(bytes).includes('<!DOCTYPE')) workbook.file(name, bytes);
    }
    const settings = elements(children(await xml(workbook, 'xl/workbook.xml'), 'workbook'), 'workbookPr')[0];
    return {
      sheets: (await loadXlsxWorkbook(await workbook.generateAsync({ type: 'arraybuffer' }))).sheets,
      date1904: /^(1|true)$/.test(settings?.[':@']?.date1904 ?? ''),
    };
  } catch {
    return undefined;
  }
}

function sheetValues(workbook: Awaited<ReturnType<typeof embeddedWorkbook>>, formula: string): Points {
  const points: Points = new Map();
  const range = /^=?(?:'((?:[^']|'')+)'|([^'!]+))!\$?([a-z]{1,3})\$?([1-9]\d{0,6})(?::\$?([a-z]{1,3})\$?([1-9]\d{0,6}))?$/i.exec(formula);
  if (!workbook || !range) return points;
  const [, quoted, plain, left, top, right = left, bottom = top] = range;
  const name = (quoted ?? plain).replaceAll("''", "'");
  if (/[\[\]]/.test(name)) return points;
  const [firstColumn, lastColumn] = [column(left), column(right)].sort((a, b) => a - b);
  const [firstRow, lastRow] = [Number(top), Number(bottom)].sort((a, b) => a - b);
  const width = lastColumn - firstColumn + 1;
  if (lastRow > 1_048_576 || lastColumn > 16_384 || (width > 1 && firstRow !== lastRow)) return points;
  const sheet = workbook.sheets.find(sheet => sheet.name === name);
  for (const row of sheet?.rows ?? []) {
    if (row.index < firstRow || row.index > lastRow) continue;
    for (const cell of row.cells) {
      if (cell.column >= firstColumn && cell.column <= lastColumn && cell.value.trim()) {
        points.set((row.index - firstRow) * width + cell.column - firstColumn, cell.value);
      }
    }
  }
  return points;
}

function chartDate(raw: string, date1904: boolean) {
  const serial = Number(raw);
  if (!/^\d+(?:\.\d+)?$/.test(raw) || serial > 2_958_465 || (!date1904 && Math.floor(serial) === 60)) return raw;
  const epoch = date1904 ? Date.UTC(1904, 0, 1) : Date.UTC(1899, 11, serial >= 61 ? 30 : 31);
  const date = new Date(epoch + serial * 86_400_000);
  if (date.getUTCFullYear() > 9999) return raw;
  return Number.isInteger(serial) ? date.toISOString().slice(0, 10) : date.toISOString();
}

const oneLine = (text: string) => text.replace(/[\r\n]+/g, ' ').trim();
const referenceId = (node: Xml | undefined) => Object.entries(node?.[':@'] ?? {})
  .find(([name]) => name.endsWith(':id'))?.[1];

async function* chartLines(zip: JSZip, path: string, number: number) {
  const space = children(await xml(zip, path), 'chartSpace');
  const chart = children(space, 'chart');
  const plot = children(chart, 'plotArea');
  const title = children(children(chart, 'title'), 'tx');
  const label = `图表 ${number}`;
  const workbookId = referenceId(elements(space, 'externalData')[0]);
  let workbook: ReturnType<typeof embeddedWorkbook> | undefined;
  const dateSystem = elements(space, 'date1904')[0];
  const cachedDate1904 = Boolean(dateSystem && /^(1|true)$/.test(dateSystem[':@']?.val ?? 'true'));
  const dateAxes = elements(plot, 'dateAx');
  const dateIds = new Set(dateAxes.flatMap(axis => elements(axis.dateAx as Xml[], 'axId').map(id => id[':@']?.val)));
  async function readValues(nodes: Xml[], dates = false) {
    const refs = [...children(nodes, 'strRef'), ...children(nodes, 'numRef')];
    const cache = [...children(refs, 'strCache'), ...children(refs, 'numCache'), ...children(nodes, 'strLit'), ...children(nodes, 'numLit')];
    let values = pointValues(cache);
    if (!values.size) values = hierarchicalPoints(nodes);
    const direct = value(nodes, 'v').trim();
    if (!values.size && direct) values.set(0, direct);
    let date1904 = cachedDate1904;
    const formula = value(refs, 'f').trim();
    if (!values.size && formula && workbookId) {
      workbook ??= embeddedWorkbook(zip, path, workbookId);
      const book = await workbook;
      values = sheetValues(book, formula);
      date1904 = book?.date1904 ?? date1904;
    }
    if (dates) for (const [index, text] of values) values.set(index, chartDate(text, date1904));
    return values;
  }

  const richTitle = elements(children(title, 'rich'), 'p').map(node => paragraph(node.p as Xml[])).join(' ');
  const plainTitle = richTitle.trim() || (await readValues(title)).values().next().value;
  if (plainTitle) yield `[${label}] ${oneLine(plainTitle)}`;

  let count = 0;
  for (const kind of plot) {
    const group = Object.values(kind).find(Array.isArray) as Xml[] | undefined ?? [];
    const axes = elements(group, 'axId');
    const dates = dateAxes.length > 0 && (!axes.length || axes.some(axis => dateIds.has(axis[':@']?.val)));
    for (const series of elements(group, 'ser')) {
      const data = series.ser as Xml[];
      const names = await readValues(children(data, 'tx'));
      const name = names.values().next().value ?? `系列 ${count + 1}`;
      count++;
      const scatter = elements(data, 'xVal').length > 0;
      const categories = await readValues(children(data, scatter ? 'xVal' : 'cat'), dates);
      const values = await readValues(children(data, scatter ? 'yVal' : 'val'));
      const sizes = await readValues(children(data, 'bubbleSize'));
      const indices = [...new Set([...categories.keys(), ...values.keys(), ...sizes.keys()])].sort((a, b) => a - b);
      for (const index of indices) {
        const category = categories.get(index);
        const point = category === undefined ? `数据点 ${index + 1}` : scatter ? `X ${category}` : category;
        const measurement = values.get(index);
        const size = sizes.get(index);
        const line = measurement === undefined ? point : `${point}${scatter ? '，Y ' : '：'}${measurement}`;
        yield oneLine(`[${label} · ${name}] ${line}${size !== undefined ? `，气泡大小 ${size}` : ''}`);
      }
      if (!indices.length && names.size) yield oneLine(`[${label} · ${name}]`);
    }
  }
}

function* chartIds(nodes: Xml[]) {
  const pending = [...nodes].reverse();
  while (pending.length) {
    const node = pending.pop()!;
    if ('chart' in node) {
      const id = referenceId(node);
      if (id) yield id;
    }
    const next = Object.values(node).find(Array.isArray) as Xml[] | undefined;
    if (next) for (let index = next.length - 1; index >= 0; index--) pending.push(next[index]);
  }
}

export async function openSlideData(bytes: ArrayBuffer, slideCount: number) {
  const zip = await JSZip.loadAsync(bytes);
  const path = 'ppt/presentation.xml';
  const list = children(children(await xml(zip, path), 'presentation'), 'sldIdLst');
  const links = await relationships(zip, path);
  // Match filens: use presentation order and keep placeholders for resolved but unavailable slide parts.
  const slides = elements(list, 'sldId').flatMap(node => links.get(node[':@']?.['r:id'] ?? '') ?? []);
  return async function* slideData(index: number) {
    const slide = slides[index]?.target;
    if (slides.length !== slideCount || !slide) return;
    const info = await relationships(zip, slide);
    const note = Array.from(info.values()).find(rel => rel.type.endsWith('/notesSlide') && rel.target);
    if (note?.target) yield* notes(await xml(zip, note.target));
    if (!Array.from(info.values()).some(rel => rel.type.endsWith('/chart') && rel.target)) return;
    let chart = 0;
    for (const id of new Set(chartIds(await xml(zip, slide)))) {
      const link = info.get(id);
      if (link?.type.endsWith('/chart') && link.target) yield* chartLines(zip, link.target, ++chart);
    }
  };
}
