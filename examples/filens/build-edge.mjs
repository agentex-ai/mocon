import { cp, mkdir, writeFile } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const [repository, plugin] = process.argv.slice(2);
if (!repository || !plugin) throw new Error('用法：node examples/filens/build-edge.mjs <filens 仓库> <filens 插件目录>');

const filens = resolve(repository);
const output = resolve(plugin, 'edge');
const source = resolve(dirname(fileURLToPath(import.meta.url)), 'viewer/edge-reader.ts');
const { build } = await import(pathToFileURL(resolve(filens, 'node_modules/esbuild/lib/main.js')));
await build({
  absWorkingDir: filens,
  entryPoints: [source],
  outfile: resolve(output, 'read-text.mjs'),
  alias: {
    '@filens/core': resolve(filens, 'packages/core/src/parser/load-pptx.ts'),
    '@filens/xlsx': resolve(filens, 'packages/xlsx/src/parser.ts'),
    jszip: resolve(filens, 'node_modules/jszip'),
    'fast-xml-parser': resolve(filens, 'node_modules/fast-xml-parser'),
  },
  external: ['./pdfjs/pdf.mjs'],
  bundle: true,
  platform: 'node',
  format: 'esm',
  target: 'node20',
  banner: { js: 'import { createRequire } from "node:module";const require = createRequire(import.meta.url);' },
});

const pdf = resolve(filens, 'node_modules/pdfjs-dist');
const assets = resolve(output, 'pdfjs');
await mkdir(assets, { recursive: true });
for (const [from, to] of [
  ['legacy/build/pdf.mjs', 'pdf.mjs'],
  ['legacy/build/pdf.worker.mjs', 'pdf.worker.mjs'],
  ['cmaps', 'cmaps'],
  ['standard_fonts', 'standard_fonts'],
  ['LICENSE', 'LICENSE'],
]) {
  await cp(resolve(pdf, from), resolve(assets, to), { recursive: true });
}
await writeFile(resolve(output, 'scan-hints-v1'), '');
await writeFile(resolve(output, 'pptx-v1'), '');
