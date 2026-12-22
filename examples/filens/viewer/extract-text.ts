import { loadPptx, type TextFrame } from '@filens/core';
import { loadXlsxWorkbook } from '@filens/xlsx';
import type { PDFDocumentLoadingTask, PDFPageProxy } from 'pdfjs-dist';
import { openSlideData } from './pptx-data';

export async function extractText(
  bytes: ArrayBuffer,
  extension: string,
  loadPdf?: (bytes: ArrayBuffer) => PDFDocumentLoadingTask,
  recognizePage?: (page: PDFPageProxy) => Promise<string>,
  onBlankPage?: (page: number) => void,
) {
  const lines: string[] = [];
  const encoder = new TextEncoder();
  const omission = '[正文达到本地处理预算，后续内容省略]';
  const limit = 8 * 1024 * 1024 - encoder.encode(omission).length - 1;
  let size = 0;
  function append(line: string) {
    const clean = line.replaceAll('\0', '');
    const count = encoder.encode(clean).length + 1;
    if (size + count > limit) return false;
    lines.push(clean);
    size += count;
    return true;
  }
  const result = (partial = false) => (partial ? [...lines, omission] : lines).join('\n');

  if (extension === 'pdf') {
    if (!loadPdf) throw new Error('PDF 正文读取器不可用');
    const ocrDeadline = performance.now() + 55_000;
    let ocrFailure: string | undefined;
    const task = loadPdf(bytes);
    try {
      const pdf = await task.promise;
      for (let number = 1; number <= pdf.numPages; number++) {
        const before = lines.length;
        const page = await pdf.getPage(number);
        const stream = page.streamTextContent().getReader();
        let line = '';
        let done = false;
        try {
          while (!done) {
            const chunk = await stream.read();
            done = chunk.done;
            if (chunk.done) break;
            for (const item of chunk.value.items) {
              if (!('str' in item)) continue;
              line += item.str.replace(/[\r\n]/g, ' ');
              if (item.hasEOL || line.length >= 8192) {
                if (line.trim() && !append(`[第 ${number} 页] ${line.trim()}`)) return result(true);
                line = '';
              }
            }
          }
          if (line.trim() && !append(`[第 ${number} 页] ${line.trim()}`)) return result(true);
          if (lines.length === before) onBlankPage?.(number);
          if (recognizePage && !ocrFailure && lines.length === before) {
            try {
              if (performance.now() >= ocrDeadline) throw new Error('达到单文件 OCR 时间预算');
              for (const recognized of (await recognizePage(page)).split(/\r?\n/)) {
                if (recognized.trim() && !append(`[第 ${number} 页] ${recognized.trim()}`)) return result(true);
              }
            } catch (error) {
              ocrFailure = `扫描页识别停在第 ${number} 页：${error instanceof Error ? error.message : String(error)}`;
            }
          }
        } finally {
          if (!done) await stream.cancel().catch(() => {});
          page.cleanup();
        }
      }
    } finally {
      await task.destroy();
    }
    if (ocrFailure) {
      if (!lines.length) throw new Error(ocrFailure);
      if (!append(`[${ocrFailure}]`)) return result(true);
    }
  } else if (extension === 'pptx') {
    const { slides } = await loadPptx(bytes);
    for (const slide of slides) {
      const label = `[第 ${slide.index + 1} 张幻灯片]`;
      const appendFrame = (frame: TextFrame | undefined) => {
        for (const paragraph of frame?.paragraphs ?? []) {
          const text = paragraph.runs.map(run => run.text).join('');
          for (const line of text.split(/[\r\n]+/)) {
            if (line.trim() && !append(`${label} ${line.trim()}`)) return false;
          }
        }
        return true;
      };
      for (const item of slide.items) {
        if ((item.kind === 'text' || item.kind === 'shape') && !appendFrame(item.textFrame)) {
          return result(true);
        }
        if (item.kind === 'table') {
          for (const cell of item.cells) {
            if (!cell.isMergedContinuation && !appendFrame(cell.textFrame)) return result(true);
          }
        }
      }
    }
    const slideData = await openSlideData(bytes, slides.length);
    for (const slide of slides) {
      for await (const line of slideData(slide.index)) {
        if (!append(`[第 ${slide.index + 1} 张幻灯片] ${line}`)) return result(true);
      }
    }
  } else if (extension === 'xlsx') {
    const { sheets } = await loadXlsxWorkbook(bytes);
    for (const sheet of sheets) {
      const label = `[工作表 ${JSON.stringify(sheet.name)}]`;
      for (const row of sheet.rows) {
        for (const cell of row.cells) {
          const value = cell.value.trim() ? cell.value : cell.formula ? `公式 =${cell.formula}` : '';
          if (value && !append(`${label} ${cell.ref}\t${JSON.stringify(value)}`)) return result(true);
        }
      }
    }
  }
  return result();
}
