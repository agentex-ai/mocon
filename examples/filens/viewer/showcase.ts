import { createPptxPreviewDriver, createPreviewer } from '@filens/core';
import { createDocxPreviewDriver, createDocxPreviewRoutes } from '@filens/docx';
import '@filens/docx/style.css';

export async function renderOffice(host: HTMLElement, url: URL) {
  const extension = url.pathname.split('.').at(-1);
  if (url.origin !== location.origin || !extension || !['docx', 'pptx', 'xlsx', 'pdf'].includes(extension)) {
    throw new Error('预览文件格式无效');
  }
  const response = await fetch(url);
  if (!response.ok) throw new Error('预览文件暂时无法读取');
  const setup = await previewSetup(extension);
  const viewer = createPreviewer(host, { ...setup.options, fit: 'contain', minScale: 0.125 });
  host.addEventListener('click', event => {
    const link = (event.target as Element | null)?.closest('a[href]');
    if (link && !link.getAttribute('href')?.startsWith('#')) event.preventDefault();
  });
  await viewer.preview(await response.arrayBuffer(), { extension, name: `document.${extension}` });
  if (!host.querySelector(setup.rendered)) throw new Error('文件没有可显示的页面');
  const viewport = host.querySelector<HTMLElement>('.docxv-preview');
  const office = viewport?.querySelector<HTMLElement>('.docxv-document');
  const page = office?.querySelector<HTMLElement>('.docx');
  if (viewport && office && page) {
    const fit = () => {
      if (page.offsetWidth && viewport.clientWidth > 32) {
        office.style.setProperty('zoom', String(Math.min(1, (viewport.clientWidth - 32) / page.offsetWidth)));
      }
    };
    new ResizeObserver(fit).observe(viewport);
    fit();
  }
}

async function previewSetup(extension: string) {
  if (extension === 'xlsx') {
    const { createXlsxPreviewDriver, createXlsxPreviewRoutes } = await import('@filens/xlsx');
    return { options: { drivers: [createXlsxPreviewDriver()], routes: createXlsxPreviewRoutes() }, rendered: '.xlsxv-grid' };
  }
  if (extension === 'pdf') {
    const { createPdfPreviewDriver, createPdfPreviewRoutes } = await import('@filens/pdf');
    // ponytail: the one-page exhibit uses eager rendering and the stock worker. Use the Filens worker for long PDFs.
    return { options: { drivers: [createPdfPreviewDriver()], routes: createPdfPreviewRoutes(), virtual: false }, rendered: '.pdfv-preview canvas' };
  }
  return {
    options: { drivers: [createDocxPreviewDriver(), createPptxPreviewDriver()], routes: createDocxPreviewRoutes() },
    rendered: extension === 'docx' ? '.docxv-document .docx' : '.pptxv-slide-stage',
  };
}
