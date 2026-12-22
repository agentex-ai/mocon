import { resolve, dirname } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { copyFile, readFile, writeFile } from 'node:fs/promises';

const [repository, pluginDirectory, mode] = process.argv.slice(2);
if (!repository || !pluginDirectory) {
  throw new Error('用法：node examples/filens/build-preview.mjs <filens 仓库> <输出目录> [showcase | showcase-cad | showcase-model]');
}
const filens = resolve(repository);
const cadShowcase = mode === 'showcase-cad';
const modelShowcase = mode === 'showcase-model';
const showcase = mode === 'showcase' || cadShowcase || modelShowcase;
const entry = cadShowcase || modelShowcase ? mode : 'showcase';
const output = showcase ? resolve(pluginDirectory) : resolve(pluginDirectory, 'preview');
const viewerRoot = resolve(dirname(fileURLToPath(import.meta.url)), 'viewer');
const { build } = await import(pathToFileURL(resolve(filens, 'node_modules/vite/dist/node/index.js')));
const packages = modelShowcase ? ['core', 'model3d', 'pptx'] : cadShowcase ? ['core', 'cad', 'pptx'] : ['core', 'pdf', 'docx', 'xlsx', 'pptx'];
const alias = packages.flatMap((name) => [
  {
    find: new RegExp(`^@filens/${name}/style\\.css(?=\\?|$)`),
    replacement: resolve(filens, `packages/${name}/src/styles/index.css`),
  },
  {
    find: new RegExp(`^@filens/${name}/([a-z][a-z0-9-]*)$`),
    replacement: resolve(filens, `packages/${name}/src/$1.ts`),
  },
  { find: new RegExp(`^@filens/${name}$`), replacement: resolve(filens, `packages/${name}/src/index.ts`) },
]);
alias.push({
  find: /^pdfjs-dist$/,
  replacement: resolve(filens, 'node_modules/pdfjs-dist/build/pdf.mjs'),
});
for (const name of ['jszip', 'fast-xml-parser']) {
  alias.push({ find: name, replacement: resolve(filens, 'node_modules', name) });
}
if (modelShowcase && process.env.MOCON_FILENS_STEP_ENTRY) {
  alias.push({ find: /^filens-step$/, replacement: resolve(process.env.MOCON_FILENS_STEP_ENTRY) });
}

await build({
  configFile: false,
  root: viewerRoot,
  base: './',
  ...(modelShowcase && { define: { __FILENS_IFC_ENABLED__: 'false' } }),
  resolve: { alias },
  build: {
    outDir: output,
    emptyOutDir: false,
    target: 'es2022',
    ...(showcase && {
      lib: { entry: resolve(viewerRoot, `${entry}.ts`), formats: ['es'], fileName: () => modelShowcase ? 'model.js' : cadShowcase ? 'cad.js' : 'office.js', cssFileName: modelShowcase || cadShowcase ? 'style' : 'office' },
      rollupOptions: {
        // ponytail: the fixed GLB exhibit never enters the disabled IFC branch or needs its worker.
        ...(modelShowcase && { external: ['./ifc-client'] }),
        output: { chunkFileNames: '[name]-[hash].js' },
      },
    }),
  },
});
if (showcase) {
  await copyFile(resolve(filens, 'LICENSE'), resolve(output, 'FILENS-LICENSE.txt'));
  if (cadShowcase) {
    await copyFile(resolve(filens, 'packages/cad/vendor/gerber-to-svg/THIRD-PARTY-NOTICES.txt'), resolve(output, 'THIRD-PARTY-NOTICES.txt'));
  }
  if (modelShowcase) {
    await copyFile(resolve(filens, 'node_modules/three/LICENSE'), resolve(output, 'THREE-LICENSE.txt'));
    const stepEntry = process.env.MOCON_FILENS_STEP_ENTRY ?? resolve(filens, 'node_modules/filens-step/dist/index.js');
    await copyFile(resolve(dirname(stepEntry), '../LICENSE'), resolve(output, 'FILENS-STEP-LICENSE.txt'));
  }
} else {
  const page = await readFile(resolve(output, 'index.html'), 'utf8');
  await writeFile(resolve(output, 'citation.html'), page.replace('<title>文件预览</title>', '<title>引用定位</title>'));
  for (const [name, title] of [['thumbnail', '附件缩略图'], ['text', '读取附件正文']]) {
    await writeFile(
      resolve(output, `${name}.html`),
      page.replace('<title>文件预览</title>', `<title>${title}</title>`).replace('<body>', '<body hidden>'),
    );
  }
  await writeFile(resolve(output, 'pptx-v1'), '');
}
