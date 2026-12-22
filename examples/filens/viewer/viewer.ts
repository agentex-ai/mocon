import { createPptxPreviewDriver, createPreviewer } from '@filens/core';
import { createDocxPreviewDriver, createDocxPreviewRoutes } from '@filens/docx';
import { createPdfPreviewDriver, createPdfPreviewRoutes } from '@filens/pdf';
import { appendSheetRows, createSheetTable, createXlsxPreviewDriver, createXlsxPreviewRoutes, loadXlsxWorkbook, resolveCellValue } from '@filens/xlsx';
import { getDocument, type PDFPageProxy } from 'pdfjs-dist';
import { extractText as readDocumentText } from './extract-text';
import pptxStyle from '@filens/core/style.css?inline';
import docxStyle from '@filens/docx/style.css?inline';
import pdfStyle from '@filens/pdf/style.css?inline';
import xlsxStyle from '@filens/xlsx/style.css?inline';
import viewerStyle from './viewer.css?inline';

// WebView2 can suppress stylesheets attached to a custom-protocol response.
const sheet = new CSSStyleSheet();
sheet.replaceSync([pptxStyle, docxStyle, pdfStyle, xlsxStyle, viewerStyle].join('\n'));
document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];

const host = document.querySelector<HTMLElement>('#document')!;
const status = document.querySelector<HTMLElement>('#status')!;
const viewer = createPreviewer(host, {
  drivers: [createDocxPreviewDriver(), createPdfPreviewDriver(), createXlsxPreviewDriver(), createPptxPreviewDriver()],
  routes: createXlsxPreviewRoutes(createPdfPreviewRoutes(createDocxPreviewRoutes())),
  fit: 'contain',
  minScale: 0.125,
});
const viewStateKey = `mocon-preview:${location.pathname.replace(/\/citation\.html$/, '/index.html')}`;
const scrollPane = () => host.querySelector<HTMLElement>('.pdfv-preview, .docxv-preview, .xlsxv-grid, .pptxv-scroll-area');
const thumbnail = location.pathname.endsWith('/thumbnail.html');
const readText = location.pathname.endsWith('/text.html');
const ipc = (window as Window & { ipc?: { postMessage(message: string): void } }).ipc;

window.addEventListener('pagehide', () => {
  const pane = scrollPane();
  if (!pane) return;
  const state = viewer.getState();
  try {
    sessionStorage.setItem(viewStateKey, JSON.stringify({
      x: pane.scrollLeft,
      y: pane.scrollTop,
      sheet: state.family === 'workbook' ? state.activeSheetIndex : undefined,
    }));
  } catch {
    // Custom-scheme storage may be unavailable on older system WebViews.
  }
});

function showError(error: unknown) {
  status.hidden = false;
  status.textContent = `无法预览此文件：${error instanceof Error ? error.message : String(error)}`;
}

viewer.on('rendered', () => {
  status.hidden = true;
  const viewport = host.querySelector<HTMLElement>('.docxv-preview');
  const office = viewport?.querySelector<HTMLElement>('.docxv-document');
  const page = office?.querySelector<HTMLElement>('.docx');
  if (viewport && office && page) {
    const fit = () => {
      const pageWidth = page.offsetWidth;
      const available = viewport.clientWidth - 48;
      if (pageWidth && available > 0) {
        office.style.setProperty('zoom', String(Math.min(1, available / pageWidth)));
      }
    };
    new ResizeObserver(fit).observe(viewport);
    fit();
  }
});
viewer.on('error', showError);

// Preview link destinations stay inside the document; external pages are never opened.
host.addEventListener('click', (event) => {
  const link = (event.target as Element | null)?.closest('a[href]');
  if (link && !link.getAttribute('href')?.startsWith('#')) event.preventDefault();
});

async function openDocument() {
  const [format, file] = await Promise.all([fetch('./format'), fetch('./document')]);
  if (!format.ok || !file.ok) throw new Error('预览副本不可用');
  const extension = await format.text();
  const bytes = await file.arrayBuffer();
  if (readText) {
    ipc?.postMessage('text\n' + await extractText(bytes, extension));
    return;
  }
  if (thumbnail) {
    ipc?.postMessage(await renderThumbnail(bytes, extension));
    return;
  }
  await viewer.preview(bytes, { extension, name: `document.${extension}` });
  if (location.search) {
    if (!await locateCitation(bytes, extension, new URLSearchParams(location.search))) {
      status.hidden = false;
      status.textContent = '在原文中找不到这个引用位置';
    }
    return;
  }
  try {
    const state = JSON.parse(sessionStorage.getItem(viewStateKey) ?? 'null');
    if (!state) return;
    if (Number.isInteger(state.sheet)) viewer.goToPage(state.sheet);
    if (Number.isFinite(state.x) && Number.isFinite(state.y)) {
      scrollPane()?.scrollTo(state.x, state.y);
    }
  } catch {
    // Preview can still render when storage is unavailable.
  }
}

async function locateCitation(bytes: ArrayBuffer, extension: string, query: URLSearchParams) {
  if (extension === 'pdf') {
    const page = Number(query.get('page'));
    if (!Number.isSafeInteger(page) || page < 1) return false;
    const canvas = host.querySelector(`[data-page-index="${page - 1}"]`);
    canvas?.scrollIntoView({ block: 'start' });
    return Boolean(canvas);
  }
  const state = viewer.getState();
  if (extension === 'pptx') {
    const slide = Number(query.get('slide'));
    if (state.family !== 'paged' || !Number.isSafeInteger(slide) || slide < 1 || slide > state.pageCount) {
      return false;
    }
    viewer.goToPage(slide - 1);
    const target = host.querySelector(`.pptxv-slide-shell[data-slide-index="${slide - 1}"]`);
    target?.setAttribute('aria-current', 'location');
    return Boolean(target);
  }
  const address = /^([A-Z]{1,3})([1-9]\d{0,6})$/.exec(query.get('cell') ?? '');
  if (extension !== 'xlsx' || !address || state.family !== 'workbook') return false;
  const row = Number(address[2]);
  const column = [...address[1]].reduce((index, letter) => index * 26 + letter.charCodeAt(0) - 64, 0);
  const sheetIndex = state.sheets.findIndex((sheet) => sheet.name === query.get('sheet'));
  if (sheetIndex < 0 || row > 1_048_576 || column > 16_384) return false;
  viewer.goToPage(sheetIndex);
  const grid = host.querySelector<HTMLDivElement>('.xlsxv-grid');
  const table = grid?.querySelector('table');
  if (!grid || !table) return false;
  let cell = table.tBodies[0]?.rows.item(row - 1)?.cells.item(column);
  if (!cell) {
    // ponytail: render a bounded range for distant cells. Full-grid jumps would need windowed rows in filens.
    const sheet = (await loadXlsxWorkbook(bytes)).sheets[sheetIndex];
    if (!sheet || row > sheet.rowCount || column > sheet.columnCount) return false;
    const firstRow = Math.max(1, row - 8);
    const lastRow = Math.min(sheet.rowCount, row + 12);
    const firstColumn = Math.max(1, column - 3);
    const lastColumn = Math.min(sheet.columnCount, column + 4);
    const range = {
      ...sheet,
      columnCount: lastColumn - firstColumn + 1,
      rows: sheet.rows.filter((entry) => entry.index >= firstRow && entry.index <= lastRow).map((entry) => ({
        ...entry,
        cells: entry.cells.filter((item) => item.column >= firstColumn && item.column <= lastColumn)
          .map((item) => ({ ...item, column: item.column - firstColumn + 1 })),
      })),
    };
    const nearby = createSheetTable(range, 0);
    Array.from(nearby.tHead!.rows[0].cells).slice(1).forEach((header, index) => {
      header.textContent = table.tHead?.rows[0]?.cells.item(firstColumn + index)?.textContent ?? '';
    });
    appendSheetRows(nearby.tBodies[0], range, firstRow, lastRow);
    const detail = document.createElement('div');
    detail.className = 'xlsxv-grid';
    const back = document.createElement('button');
    back.type = 'button';
    back.className = 'xlsxv-sheet-tab citation-return';
    back.textContent = `查看整张工作表 · ${address[0]}`;
    const restore = () => {
      detail.remove();
      grid.hidden = false;
      unsubscribe();
    };
    back.addEventListener('click', restore, { once: true });
    const unsubscribe = viewer.on('statechange', restore);
    detail.append(back, nearby);
    grid.hidden = true;
    grid.after(detail);
    cell = nearby.tBodies[0].rows.item(row - firstRow)?.cells.item(column - firstColumn + 1);
  }
  if (!cell) return false;
  cell.dataset.citation = address[0];
  cell.scrollIntoView({ block: 'center', inline: 'center' });
  return true;
}

async function extractText(bytes: ArrayBuffer, extension: string) {
  const ocr = extension === 'pdf' && await fetch('./ocr').then((response) => response.ok, () => false);
  return readDocumentText(
    bytes,
    extension,
    data => getDocument({ data, maxImageSize: 12_000_000, isEvalSupported: false }),
    ocr ? recognizePage : undefined,
  );
}

async function recognizePage(page: PDFPageProxy) {
  const original = page.getViewport({ scale: 1 });
  const viewport = page.getViewport({ scale: Math.min(2.7, 2400 / Math.max(original.width, original.height)) });
  const canvas = document.createElement('canvas');
  canvas.width = Math.max(1, Math.ceil(viewport.width));
  canvas.height = Math.max(1, Math.ceil(viewport.height));
  let image: Blob;
  try {
    await page.render({ canvas, viewport, background: '#fff', intent: 'print' }).promise;
    image = await new Promise<Blob>((resolve, reject) => {
      canvas.toBlob((blob) => blob ? resolve(blob) : reject(new Error('无法生成扫描页图片')), 'image/jpeg', 0.85);
    });
  } finally {
    canvas.width = 0;
    canvas.height = 0;
  }
  const abort = new AbortController();
  const timeout = setTimeout(() => abort.abort(), 10_000);
  try {
    const response = await fetch('./ocr', {
      method: 'POST',
      headers: { 'Content-Type': 'text/plain' },
      body: image,
      signal: abort.signal,
    });
    const text = await response.text();
    if (!response.ok) throw new Error(text.slice(0, 150) || '本机 OCR 不可用');
    return text;
  } finally {
    clearTimeout(timeout);
  }
}

async function renderThumbnail(bytes: ArrayBuffer, extension: string) {
  const canvas = document.createElement('canvas');
  if (extension === 'pdf') {
    const task = getDocument({ data: bytes, maxImageSize: 12_000_000, isEvalSupported: false });
    try {
      const pdf = await task.promise;
      const page = await pdf.getPage(1);
      const original = page.getViewport({ scale: 1 });
      const viewport = page.getViewport({ scale: Math.min(148 / original.width, 184 / original.height) });
      canvas.width = Math.max(1, Math.ceil(viewport.width));
      canvas.height = Math.max(1, Math.ceil(viewport.height));
      await page.render({ canvas, viewport, background: '#fff', intent: 'print' }).promise;
    } finally {
      await task.destroy();
    }
  } else if (extension === 'xlsx') {
    const sheet = (await loadXlsxWorkbook(bytes)).sheets[0];
    if (!sheet) return '';
    canvas.width = 146;
    canvas.height = 174;
    const context = canvas.getContext('2d')!;
    context.fillStyle = '#fff';
    context.fillRect(0, 0, 146, 174);
    context.fillStyle = '#21636a';
    context.fillRect(0, 0, 146, 24);
    context.fillStyle = '#fff';
    context.font = 'bold 11px system-ui';
    context.fillText(sheet.name, 6, 16, 134);
    const columns = Math.max(1, Math.min(4, sheet.columnCount));
    const width = 146 / columns;
    const rows = new Map(sheet.rows.slice(0, 12).map((row) => [row.index, row.cells]));
    context.font = '9px system-ui';
    for (let row = 1; row <= 10; row++) {
      for (let column = 1; column <= columns; column++) {
        const x = (column - 1) * width;
        const y = 24 + (row - 1) * 15;
        context.fillStyle = row % 2 ? '#f1f6f5' : '#fff';
        context.fillRect(x, y, width, 15);
        context.strokeStyle = '#d7e4e1';
        context.strokeRect(x + .5, y + .5, width, 15);
        const cell = rows.get(row)?.find((entry) => entry.column === column);
        if (cell) {
          context.fillStyle = '#193c3c';
          context.fillText(resolveCellValue(sheet, cell), x + 3, y + 11, Math.max(1, width - 6));
        }
      }
    }
  } else {
    return '';
  }
  return canvas.toDataURL('image/png');
}

void openDocument().catch((error) => {
  if (readText) ipc?.postMessage('error\n' + String(error).slice(0, 256));
  else if (thumbnail) ipc?.postMessage('');
  else showError(error);
});
