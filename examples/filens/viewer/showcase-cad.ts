import { createPreviewer } from '@filens/core';
import { createCadPreviewDriver, createCadPreviewRoutes } from '@filens/cad';

export function createCadShowcase(host: HTMLElement) {
  const viewer = createPreviewer(host, {
    drivers: [createCadPreviewDriver()],
    routes: createCadPreviewRoutes(),
    locale: 'zh-CN',
  });

  return async (url: URL, signal: AbortSignal) => {
    const name = url.pathname.split('/').at(-1);
    const extension = name?.split('.').at(-1);
    if (url.origin !== location.origin || (extension !== 'dxf' && extension !== 'kicad_pcb')) {
      throw new Error('预览文件格式无效');
    }
    const response = await fetch(url, { signal });
    if (!response.ok) throw new Error('预览文件暂时无法读取');
    const bytes = await response.arrayBuffer();
    signal.throwIfAborted();
    await viewer.preview(bytes, { extension, name });
    signal.throwIfAborted();
    if (!host.querySelector('.cadv-canvas')) throw new Error('文件没有可显示的图形');
  };
}
