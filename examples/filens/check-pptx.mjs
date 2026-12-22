import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [repository, plugin, output] = process.argv.slice(2);
assert(repository && plugin, 'node examples/filens/check-pptx.mjs <filens repo> <filens plugin> [test.pptx]');
const { default: JSZip } = await import(pathToFileURL(resolve(repository, 'node_modules/jszip/lib/index.js')));
const rel = 'http://schemas.openxmlformats.org/officeDocument/2006/relationships';
const ppt = 'http://schemas.openxmlformats.org/presentationml/2006/main';
const draw = 'http://schemas.openxmlformats.org/drawingml/2006/main';
const chart = 'http://schemas.openxmlformats.org/drawingml/2006/chart';
const rels = (...entries) => '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">' +
  entries.map(([id, type, target, mode]) =>
    `<Relationship Id="${id}" Type="${rel}/${type}" Target="${target}"${mode ? ` TargetMode="${mode}"` : ''}/>`).join('') +
  '</Relationships>';
const run = text => `<a:r><a:t>${text}</a:t></a:r>`;
const graphic = id => `<p:graphicFrame><a:graphic><a:graphicData uri="${chart}"><c:chart r:id="${id}"/></a:graphicData></a:graphic></p:graphicFrame>`;
const slide = (text, contents = '') =>
  `<p:sld xmlns:p="${ppt}" xmlns:a="${draw}" xmlns:c="${chart}" xmlns:r="${rel}">
    <p:cSld><p:spTree><p:sp>
      <p:nvSpPr><p:cNvPr id="2" name="Heading"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>
      <p:spPr><a:xfrm><a:off x="300000" y="300000"/><a:ext cx="8000000" cy="900000"/></a:xfrm></p:spPr>
      <p:txBody><a:p>${run(text)}</a:p></p:txBody>
    </p:sp>${contents}</p:spTree></p:cSld>
  </p:sld>`;
const point = (index, text) => `<c:pt idx="${index}"><c:v>${text}</c:v></c:pt>`;

const book = new JSZip();
book.file('xl/workbook.xml', `<workbook xmlns:r="${rel}">
  <workbookPr date1904="1"/><sheets><sheet name="O'Brien" sheetId="1" r:id="rId1"/></sheets>
</workbook>`);
book.file('xl/_rels/workbook.xml.rels', rels(['rId1', 'worksheet', 'worksheets/sheet1.xml']));
book.file('xl/worksheets/sheet1.xml', `<worksheet><sheetData>
  <row r="2"><c r="A2" t="inlineStr"><is><t>North</t></is></c><c r="B2"><v>0</v></c></row>
  <row r="4"><c r="A4" t="inlineStr"><is><t>South</t></is></c></row>
</sheetData></worksheet>`);

const deck = new JSZip();
deck.file('ppt/presentation.xml', `<p:presentation xmlns:p="${ppt}" xmlns:r="${rel}"><p:sldIdLst>
  <p:sldId id="257" r:id="rFirst"/><p:sldId id="256" r:id="rSecond"/>
</p:sldIdLst></p:presentation>`);
deck.file('ppt/_rels/presentation.xml.rels', rels(
  ['rSecond', 'slide', 'slides/slide1.xml'],
  ['rFirst', 'slide', 'slides/slide9.xml'],
));
deck.file('ppt/slides/slide9.xml', slide('First slide'));
deck.file('ppt/slides/_rels/slide9.xml.rels', rels(['orphan', 'chart', '../charts/orphan.xml']));
deck.file('ppt/slides/slide1.xml', slide('Evidence slide', graphic('rChart') + graphic('rExternal')));
deck.file('ppt/slides/_rels/slide1.xml.rels', rels(
  ['rChart', 'chart', '../charts/chart1.xml'],
  ['rNotes', 'notesSlide', '../notesSlides/notesSlide1.xml'],
  ['rExternal', 'chart', '../charts/orphan.xml', 'External'],
));
deck.file('ppt/notesSlides/notesSlide1.xml', `<p:notes xmlns:p="${ppt}" xmlns:a="${draw}">
  <p:cSld><p:spTree>
    <p:sp><p:nvSpPr><p:nvPr><p:ph type="body"/></p:nvPr></p:nvSpPr>
      <p:txBody><a:p>${run('Keep ')}${run('the &amp; sign')}<a:br/>${run('Check it again.')}</a:p></p:txBody>
    </p:sp>
    <p:sp><p:nvSpPr><p:nvPr><p:ph type="sldNum"/></p:nvPr></p:nvSpPr>
      <p:txBody><a:p>${run('NOTES-PLACEHOLDER')}</a:p></p:txBody>
    </p:sp>
  </p:spTree></p:cSld>
</p:notes>`);
deck.file('ppt/charts/orphan.xml', `<c:chartSpace xmlns:c="${chart}">
  <c:chart><c:title><c:tx><c:v>UNREFERENCED-CHART</c:v></c:tx></c:title></c:chart>
</c:chartSpace>`);
deck.file('ppt/charts/chart1.xml', `<c:chartSpace xmlns:c="${chart}" xmlns:a="${draw}" xmlns:r="${rel}">
  <c:chart>
    <c:title><c:tx><c:rich><a:p>${run('Quarterly ')}${run('totals')}</a:p></c:rich></c:tx></c:title>
    <c:plotArea>
      <c:barChart><c:ser>
        <c:tx><c:v>Revenue</c:v></c:tx>
        <c:cat><c:strRef><c:f>'O''Brien'!$A$2:$A$4</c:f></c:strRef></c:cat>
        <c:val><c:numLit>${point(2, 98)}${point(0, 120)}</c:numLit></c:val>
      </c:ser><c:ser>
        <c:tx><c:v>Regional</c:v></c:tx>
        <c:cat><c:multiLvlStrRef><c:multiLvlStrCache>
          <c:lvl>${point(0, 'North')}${point(1, 'South')}</c:lvl>
          <c:lvl>${point(0, 'East')}</c:lvl>
        </c:multiLvlStrCache></c:multiLvlStrRef></c:cat>
        <c:val><c:numLit>${point(0, 20)}${point(1, 30)}</c:numLit></c:val>
      </c:ser><c:axId val="11"/></c:barChart>
      <c:lineChart><c:ser>
        <c:tx><c:v>Dates</c:v></c:tx>
        <c:cat><c:numRef><c:f>'O''Brien'!$B$2</c:f></c:numRef></c:cat>
        <c:val><c:numLit>${point(0, 12)}</c:numLit></c:val>
      </c:ser><c:axId val="42"/></c:lineChart>
      <c:bubbleChart><c:ser>
        <c:tx><c:v>Distribution</c:v></c:tx>
        <c:xVal><c:numLit>${point(0, 2)}</c:numLit></c:xVal>
        <c:yVal><c:numLit>${point(0, 3)}</c:numLit></c:yVal>
        <c:bubbleSize><c:numLit>${point(0, 4)}</c:numLit></c:bubbleSize>
      </c:ser><c:axId val="11"/></c:bubbleChart>
      <c:dateAx><c:axId val="42"/></c:dateAx>
    </c:plotArea>
  </c:chart>
  <c:externalData r:id="rBook"/>
</c:chartSpace>`);
deck.file('ppt/charts/_rels/chart1.xml.rels', rels(['rBook', 'package', '../embeddings/source.xlsx']));
deck.file('ppt/embeddings/source.xlsx', await book.generateAsync({ type: 'uint8array', compression: 'DEFLATE' }));

const bytes = await deck.generateAsync({ type: 'nodebuffer', compression: 'DEFLATE' });
const text = execFileSync(process.execPath, [resolve(plugin, 'edge/read-text.mjs'), 'pptx'], { input: bytes, encoding: 'utf8' });
assert.deepEqual(text.split('\n'), [
  '[第 1 张幻灯片] First slide',
  '[第 2 张幻灯片] Evidence slide',
  '[第 2 张幻灯片] [演讲备注] Keep the & sign',
  '[第 2 张幻灯片] [演讲备注] Check it again.',
  '[第 2 张幻灯片] [图表 1] Quarterly totals',
  '[第 2 张幻灯片] [图表 1 · Revenue] North：120',
  '[第 2 张幻灯片] [图表 1 · Revenue] South：98',
  '[第 2 张幻灯片] [图表 1 · Regional] East / North：20',
  '[第 2 张幻灯片] [图表 1 · Regional] East / South：30',
  '[第 2 张幻灯片] [图表 1 · Dates] 1904-01-01：12',
  '[第 2 张幻灯片] [图表 1 · Distribution] X 2，Y 3，气泡大小 4',
]);
if (output) writeFileSync(output, bytes);
console.log('PPTX matched slide order, notes, sparse chart data, embedded cells, and dates.');
