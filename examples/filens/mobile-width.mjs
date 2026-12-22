import { readFile, writeFile, mkdir } from 'node:fs/promises';
import { dirname } from 'node:path';

const [input, output] = process.argv.slice(2);
if (!input || !output) throw new Error('Usage: node mobile-width.mjs <SDK mobile.js> <output mobile.js>');

const bridge = await readFile(input, 'utf8');
const options = 'locale: source.locale, toolbar: source.toolbar !== false,';
const rendered = "onRendered: () => post('rendered'), onError: fail";
if (!bridge.includes(options) || !bridge.includes(rendered)) {
  throw new Error('The installed FiLens SDK uses a different mobile bridge. Check its preview options before upgrading.');
}

// ponytail: the SDK's flow driver has no fit mode. Resize its rendered Word pages in place.
const layout = `
const wordPages = new Set();
function fitWordPages() {
  const viewport = document.querySelector('#preview .docxv-preview');
  if (!viewport) return;
  viewport.style.padding = '8px';
  viewport.style.minHeight = '0';
  const available = viewport.clientWidth - 16;
  if (available <= 0) return;
  for (const page of wordPages) {
    if (!page.isConnected) {
      layout.unobserve(page);
      wordPages.delete(page);
    }
  }
  for (const page of viewport.querySelectorAll('section.docx')) {
    if (!wordPages.has(page)) {
      wordPages.add(page);
      layout.observe(page);
    }
    const width = page.offsetWidth;
    const zoom = width > 0 ? Math.min(1, available / width) : 1;
    if (Math.abs((Number(page.style.zoom) || 1) - zoom) > 0.001) page.style.zoom = String(zoom);
  }
}
const layout = new ResizeObserver(() => requestAnimationFrame(fitWordPages));
layout.observe(document.querySelector('#preview'));
window.addEventListener('pagehide', () => layout.disconnect(), { once: true });
`;
await mkdir(dirname(output), { recursive: true });
await writeFile(output, layout + bridge
  .replace(options, "locale: source.locale, toolbar: source.toolbar !== false, fit: 'width',")
  .replace(rendered, "onRendered: () => { fitWordPages(); post('rendered'); }, onError: fail"), 'utf8');
