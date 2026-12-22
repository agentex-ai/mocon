import assert from 'node:assert/strict';
import { readSharedData, saveSharedData } from '../../crates/mocon/src/plugins/software/state-client.mjs';

const responses = [
  [200, 0, []],
  [200, 1, ['SP-42']],
  [409, 2, ['SP-42', 'QA-18']],
  [200, 3, ['SP-42', 'QA-18', 'SP-43']],
];
const writes = [];
globalThis.fetch = async (path, options) => {
  assert.equal(path, '/_mocon/state');
  if (options) {
    assert.equal(options.method, 'PUT');
    assert.equal(options.headers['Content-Type'], 'application/json');
    writes.push(JSON.parse(options.body));
  }
  const [status, revision, records] = responses.shift();
  return Response.json({ revision, data: { records } }, { status });
};

await assert.rejects(saveSharedData({ records: [] }), /先读取/);
assert.deepEqual(await readSharedData(), { records: [] });
assert.deepEqual(await saveSharedData({ records: ['SP-42'] }), { records: ['SP-42'] });
let latestData;
await assert.rejects(saveSharedData({ records: ['SP-42', 'SP-43'] }), (error) => {
  latestData = error.latestData;
  assert.deepEqual(latestData, { records: ['SP-42', 'QA-18'] });
  return true;
});
assert.deepEqual(await saveSharedData({ records: [...latestData.records, 'SP-43'] }), {
  records: ['SP-42', 'QA-18', 'SP-43'],
});
assert.deepEqual(writes.map(write => write.revision), [0, 1, 2]);
assert.equal(responses.length, 0);
