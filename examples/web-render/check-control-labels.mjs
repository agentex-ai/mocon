import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';

const [pluginDirectory, browser] = process.argv.slice(2);
assert(pluginDirectory && browser, 'Usage: node check-control-labels.mjs <web-render plugin directory> <Chromium executable>');
const verifier = readFileSync(new URL('../../plugins/web-query/src/verify-source.mjs', import.meta.url), 'utf8');
const label = '<label>设备编号 (登记)：<input></label>';
const acceptance = [{
  before: false, after: true, text: 'SP-42',
  actions: [{ kind: 'fill', name: '设备编号 (登记)', value: 'SP-42' }],
}];

for (const { ambiguous, message, status, detail } of [
  { ambiguous: false, message: 'event.target.value', status: 0, detail: /^ok\s*$/ },
  { ambiguous: true, message: 'event.target.value', status: 1, detail: /找到 2 个同名可见控件/ },
  { ambiguous: false, message: '"请选择登记日期"', status: 1, detail: /页面新增可见文字 "请选择登记日期"/ },
]) {
  const html = `${label}${ambiguous ? label : ''}<p></p>
    <script>document.addEventListener('input', event => {
      document.querySelector('p').textContent = ${message};
    });</script>`;
  const result = spawnSync(process.execPath, ['--input-type=module', '--eval', verifier, '--', browser, 'html'], {
    cwd: pluginDirectory, input: JSON.stringify([html, acceptance]), encoding: 'utf8',
  });
  assert.equal(result.status, status, result.error ?? (result.stderr || result.stdout));
  assert.match(result.stdout, detail);
}
