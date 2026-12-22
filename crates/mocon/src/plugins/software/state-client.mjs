const endpoint = '/_mocon/state';
let snapshot;

async function readSnapshot(response) {
  const next = await response.json();
  if (!snapshot || next.revision >= snapshot.revision) snapshot = next;
  return structuredClone(snapshot.data);
}

export async function readSharedData() {
  const response = await fetch(endpoint);
  if (!response.ok) throw new Error(`读取共享数据失败（HTTP ${response.status}）`);
  return readSnapshot(response);
}

export async function saveSharedData(data) {
  if (!snapshot) throw new Error('请先读取共享数据');
  const response = await fetch(endpoint, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ revision: snapshot.revision, data }),
  });
  if (!response.ok && response.status !== 409) {
    throw new Error(`保存共享数据失败（HTTP ${response.status}）`);
  }
  const latestData = await readSnapshot(response);
  if (response.status === 409) {
    const conflict = new Error('共享数据已更新，请核对后再次保存');
    conflict.latestData = latestData;
    throw conflict;
  }
  return latestData;
}
