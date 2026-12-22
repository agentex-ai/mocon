import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { spawnSync } from 'node:child_process';
import { pathToFileURL } from 'node:url';

assert(process.argv[2], 'node examples/filens/check-pdf-forms.mjs <filens 插件目录>');
const directory = resolve(process.argv[2], 'edge');
const script = readFileSync(new URL('../../crates/mocon/src/plugins/pdf_forms.mjs', import.meta.url), 'utf8');
const widget = '/Type /Annot /Subtype /Widget /P 3 0 R /F 4';
const objects = [
  '<< /Type /Catalog /Pages 2 0 R /AcroForm 5 0 R >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 250] /Resources << /Font << /Helv 4 0 R >> >> /Contents 9 0 R /Annots [6 0 R 7 0 R 8 0 R 13 0 R 14 0 R 15 0 R 16 0 R] >>',
  '<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>',
  '<< /Fields [6 0 R 7 0 R 8 0 R 12 0 R 15 0 R 16 0 R] /DR << /Font << /Helv 4 0 R >> >> /DA (/Helv 12 Tf 0 g) /NeedAppearances true >>',
  `<< ${widget} /FT /Tx /T (Customer) /V (Original) /Rect [20 200 200 224] /DA (/Helv 12 Tf 0 g) >>`,
  `<< ${widget} /FT /Btn /T (Approved) /V /Off /AS /Off /Rect [20 175 40 195] /AP << /N << /Off 10 0 R /Yes 11 0 R >> >> >>`,
  `<< ${widget} /FT /Ch /Ff 131072 /T (Package) /Opt [(Blue) (Mocon)] /V (Blue) /Rect [20 145 160 170] /DA (/Helv 12 Tf 0 g) >>`,
  '<< /Length 0 >>\nstream\n\nendstream',
  '<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length 0 >>\nstream\n\nendstream',
  '<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length 15 >>\nstream\n1 1 18 18 re f\nendstream',
  '<< /FT /Btn /Ff 32768 /T (Shipping) /V /Slow /Kids [13 0 R 14 0 R] >>',
  `<< ${widget} /Parent 12 0 R /AS /Slow /Rect [20 120 40 140] /AP << /N << /Off 10 0 R /Slow 11 0 R >> >> >>`,
  `<< ${widget} /Parent 12 0 R /AS /Off /Rect [55 120 75 140] /AP << /N << /Off 10 0 R /Fast 11 0 R >> >> >>`,
  `<< ${widget} /FT /Ch /Ff 2097152 /T (Items) /Opt [(Blue) (Green) (Red)] /V [(Blue)] /I [0] /Rect [20 55 160 110] /DA (/Helv 12 Tf 0 g) >>`,
  `<< ${widget} /FT /Tx /Ff 1 /T (Locked) /V (Keep) /Rect [20 20 200 45] /DA (/Helv 12 Tf 0 g) >>`,
];

let pdf = '%PDF-1.7\n';
const offsets = [];
for (const [index, object] of objects.entries()) {
  offsets.push(pdf.length);
  pdf += `${index + 1} 0 obj\n${object}\nendobj\n`;
}
const xref = pdf.length;
pdf += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
for (const offset of offsets) pdf += `${String(offset).padStart(10, '0')} 00000 n \n`;
pdf += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
const original = Buffer.from(pdf);

function run(fields) {
  const result = spawnSync(process.execPath, [
    '--experimental-permission', '--disable-proto=throw', `--allow-fs-read=${directory}`,
    '--input-type=module', '--eval', script,
  ], {
    cwd: directory, input: Buffer.concat([Buffer.from(`${JSON.stringify(fields)}\n`), original]), timeout: 30000,
  });
  assert.ifError(result.error);
  return result;
}

const inspection = run(null);
assert.equal(inspection.status, 0, inspection.stderr.toString());
const { can_fill: canFill, fields } = JSON.parse(inspection.stdout);
assert(canFill);
assert.equal(fields.length, 6);
assert.equal(fields.find(field => field.name === 'Locked').writable, false);
assert.deepEqual(fields.find(field => field.name === 'Shipping').options.map(option => option.value), ['Slow', 'Fast']);

const result = run({ Customer: '青墨', Approved: true, Package: 'Mocon', Shipping: 'Fast', Items: ['Red', 'Green'] });
assert.equal(result.status, 0, result.stderr.toString());
globalThis.DOMMatrix ??= class {};
const { getDocument } = await import(pathToFileURL(resolve(directory, 'pdfjs/pdf.mjs')));
const opened = await getDocument({ data: new Uint8Array(result.stdout), isEvalSupported: false, verbosity: 0 }).promise;
assert.equal((await opened.getFieldObjects()).Customer[0].value, '青墨');
const annotations = await (await opened.getPage(1)).getAnnotations();
assert.deepEqual(annotations.find(widget => widget.fieldName === 'Items').fieldValue.sort(), ['Green', 'Red']);
assert.equal(annotations.find(widget => widget.fieldName === 'Locked').fieldValue, 'Keep');
await opened.destroy();
assert(original.includes('/V (Original)'));
for (const rejected of [{ Customer: 'New', Locked: 'bad' }, { Package: 'unknown' }, { Unknown: 'bad' }]) {
  const failure = run(rejected);
  assert.equal(failure.status, 1);
  assert.equal(failure.stdout.length, 0);
}
console.log('PDF field list, five control types, reopened copy and rejected writes passed.');
