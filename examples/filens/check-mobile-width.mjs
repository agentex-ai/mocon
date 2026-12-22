import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtemp, readFile, rm } from 'node:fs/promises';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const [filens, assets] = process.argv.slice(2);
assert.ok(assets, 'Usage: node check-mobile-width.mjs <FiLens checkout> <prepared SDK assets/filens>');
const { chromium } = await import(pathToFileURL(resolve(filens, 'node_modules/@playwright/test/index.mjs')));
const work = await mkdtemp(resolve(tmpdir(), 'mocon-mobile-preview-'));
const mobile = resolve(work, 'mobile.js');
execFileSync(process.execPath, [fileURLToPath(new URL('./mobile-width.mjs', import.meta.url)), resolve(assets, 'mobile.js'), mobile]);
const word = await readFile(resolve(filens, 'apps/demo/public/samples/filens-aurora-guide.docx'));
const brief = await readFile(new URL('../research/fixtures/handoff.docx', import.meta.url));
const pdf = await readFile(new URL('../research/fixtures/acceptance-report.pdf', import.meta.url));
const server = createServer(async (request, response) => {
  try {
    const [requestId, ...parts] = new URL(request.url, 'http://localhost').pathname.slice(1).split('/');
    assert.ok(['word', 'brief', 'pdf'].includes(requestId) && parts.every(part => /^[\w.-]+$/.test(part) && !['.', '..'].includes(part)));
    const file = parts.join('/');
    if (file === 'source.json') {
      response.writeHead(200, { 'Content-Type': 'application/json' }).end(JSON.stringify({
        requestId, url: './document', name: requestId === 'pdf' ? 'report.pdf' : 'document.docx', toolbar: false,
      }));
      return;
    }
    const mime = /\.m?js$/.test(file) ? 'text/javascript' : file.endsWith('.html') ? 'text/html'
      : file.endsWith('.wasm') ? 'application/wasm' : 'application/octet-stream';
    const headers = { 'Content-Type': mime };
    let contents;
    if (file === 'document') contents = requestId === 'pdf' ? pdf : requestId === 'word' ? word : brief;
    else if (file === 'mobile.js') contents = await readFile(mobile);
    else {
      try { contents = await readFile(resolve(assets, file)); }
      catch (error) {
        if (error.code !== 'ENOENT') throw error;
        contents = await readFile(resolve(assets, file + '.br'));
        headers['Content-Encoding'] = 'br';
      }
    }
    response.writeHead(200, headers).end(contents);
  } catch { response.writeHead(404).end(); }
});
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
let browser;
try {
  browser = await chromium.launch();
  const page = await browser.newPage({ viewport: { width: 360, height: 640 }, isMobile: true, hasTouch: true });
  await page.addInitScript(() => { window.filensNative = { postMessage: text => { window.previewResult = JSON.parse(text); } }; });
  async function open(id) {
    await page.goto(`http://127.0.0.1:${server.address().port}/${id}/mobile.html?requestId=${id}`);
    await page.waitForFunction(() => window.previewResult);
    const result = await page.evaluate(() => window.previewResult);
    assert.equal(result.type, 'rendered', JSON.stringify(result));
    assert.equal(await page.locator('.pptxv-toolbar').count(), 0);
  }
  const wordFits = () => {
    const viewport = document.querySelector('.docxv-preview');
    const page = viewport?.querySelector('section.docx');
    return page && Math.abs(page.getBoundingClientRect().width - (viewport.clientWidth - 16)) <= 2;
  };
  await open('word');
  await page.waitForFunction(wordFits);
  const narrow = await page.locator('.docxv-preview section.docx').first().boundingBox();
  await page.setViewportSize({ width: 520, height: 420 });
  await page.waitForFunction(wordFits);
  assert.ok((await page.locator('.docxv-preview section.docx').first().boundingBox()).width > narrow.width + 100);
  await open('brief');
  await page.waitForFunction(() => {
    const page = document.querySelector('.docxv-preview section.docx');
    return page && getComputedStyle(page).zoom === '1' && page.getBoundingClientRect().width <= window.innerWidth;
  });
  await open('pdf');
  await page.waitForFunction(() => {
    const viewport = document.querySelector('.pdfv-preview');
    const page = viewport?.querySelector('.pdfv-page');
    const width = page?.getBoundingClientRect().width;
    return width > viewport?.clientWidth * 0.85 && width <= viewport.clientWidth;
  });
  console.log('FiLens mobile Word resized with the viewport, PDF fitted its width, and the SDK toolbar stayed hidden.');
} finally {
  await browser?.close();
  await new Promise(resolve => server.close(resolve));
  await rm(work, { recursive: true, force: true });
}
