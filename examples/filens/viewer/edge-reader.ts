import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { extractText } from './extract-text';

try {
  const format = process.argv[2];
  const scanHints = format === 'pdf' && process.argv[3] === '--scan-hints';
  if (format !== 'pdf' && format !== 'xlsx' && format !== 'pptx') {
    throw new Error('仅支持 PDF、XLSX 和 PPTX 正文读取');
  }
  console.log = console.error;
  const bytes = new Uint8Array(readFileSync(0)).buffer;
  let loadPdf: Parameters<typeof extractText>[2];
  if (format === 'pdf') {
    // ponytail: PDF.js creates a rendering matrix on import. This reader only runs text operators.
    if (!globalThis.DOMMatrix) Object.defineProperty(globalThis, 'DOMMatrix', { value: class {} });
    const { getDocument } = await import('./pdfjs/pdf.mjs');
    loadPdf = data => getDocument({
      data,
      cMapUrl: fileURLToPath(new URL('./pdfjs/cmaps/', import.meta.url)).replaceAll('\\', '/'),
      standardFontDataUrl: fileURLToPath(new URL('./pdfjs/standard_fonts/', import.meta.url)).replaceAll('\\', '/'),
      isEvalSupported: false,
      useWasm: false,
      useSystemFonts: false,
      disableFontFace: true,
      verbosity: 0,
    });
  }
  const blankPages: number[] = [];
  const text = await extractText(bytes, format, loadPdf, undefined, scanHints ? page => blankPages.push(page) : undefined);
  if (scanHints) process.stdout.write(JSON.stringify(blankPages) + '\n');
  if (!scanHints && !text.trim()) {
    throw new Error({ pdf: 'PDF 没有可读取的文字层', xlsx: '表格没有可读取的单元格', pptx: '演示文稿没有可读取的正文' }[format]);
  }
  process.stdout.write(text);
} catch (error) {
  process.stderr.write('filens: ' + String(error).slice(0, 1024));
  process.exitCode = 1;
}
