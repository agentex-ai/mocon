import { Model3dPreviewSession } from '@filens/model3d';

export async function openModel(host: HTMLElement, url: URL) {
  const response = await fetch(url);
  if (!response.ok) throw new Error('无法读取 GLB 模型');
  const source = await response.arrayBuffer();
  const session = new Model3dPreviewSession(host, { initialScale: 1.2 });
  session.setDisplayMode('shaded');
  try {
    await session.load(source, { descriptor: { source, extension: 'glb', name: 'mocon-home-node.glb' } });
    const canvas = host.querySelector('canvas');
    if (!canvas?.getContext('webgl2')) throw new Error('WebGL 不可用');
    host.querySelector('.model3dv-hint')?.remove();
    return session;
  } catch (error) {
    session.destroy();
    throw error;
  }
}
