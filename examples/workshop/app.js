import { SOCKETS, PARTS, SKINS, LAYOUTS } from './catalog.js';
import { MohistWorkshopScene } from './scene.js';

// Soft synthesized Mohist mechanical click sound (Web Audio, zero external files)
class MechanicalSound {
  constructor() {
    this.enabled = true;
    this.ctx = null;
  }

  _ensure() {
    if (!this.enabled) return null;
    if (!this.ctx) {
      const AC = window.AudioContext || window.webkitAudioContext;
      if (AC) this.ctx = new AC();
    }
    if (this.ctx?.state === 'suspended') this.ctx.resume().catch(() => {});
    return this.ctx;
  }

  snap(mounted) {
    const ctx = this._ensure();
    if (!ctx) return;
    const now = ctx.currentTime;
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    osc.type = mounted ? 'triangle' : 'sine';
    osc.frequency.setValueAtTime(mounted ? 240 : 420, now);
    osc.frequency.exponentialRampToValueAtTime(mounted ? 680 : 180, now + 0.085);
    gain.gain.setValueAtTime(0.09, now);
    gain.gain.exponentialRampToValueAtTime(0.001, now + 0.11);
    osc.connect(gain);
    gain.connect(ctx.destination);
    osc.start(now);
    osc.stop(now + 0.12);
  }
}

const sound = new MechanicalSound();

const state = {
  tab: 'parts', // parts | skins | layouts | manifest
  selectedSocket: null, // null = all sockets
  installed: new Set(PARTS.filter((p) => p.defaultInstalled).map((p) => p.id)),
  skinId: SKINS[0].id,
  layoutId: LAYOUTS[0].id,
  explode: 0,
  blueprint: false,
  autoOrbit: false,
  satellites: true,
  hostConnected: false,
  repoPluginCount: 0,
};

// DOM references
const el = {
  installedBadge: document.getElementById('installedBadge'),
  hostStatus: document.getElementById('hostStatus'),
  btnSound: document.getElementById('btnSound'),
  btnResetCamera: document.getElementById('btnResetCamera'),
  leftPanelTitle: document.getElementById('leftPanelTitle'),
  leftPanelHint: document.getElementById('leftPanelHint'),
  socketPills: document.getElementById('socketPills'),
  catalogList: document.getElementById('catalogList'),
  canvasHost: document.getElementById('canvasHost'),
  hoverPill: document.getElementById('hoverPill'),
  hudSkinName: document.getElementById('hudSkinName'),
  hudLayoutName: document.getElementById('hudLayoutName'),
  hudRam: document.getElementById('hudRam'),
  bpTelemetry: document.getElementById('bpTelemetry'),
  explodeRange: document.getElementById('explodeRange'),
  explodePct: document.getElementById('explodePct'),
  btnExplodeToggle: document.getElementById('btnExplodeToggle'),
  btnBlueprint: document.getElementById('btnBlueprint'),
  btnAutoOrbit: document.getElementById('btnAutoOrbit'),
  btnSatellites: document.getElementById('btnSatellites'),
  btnExitShowcase: document.getElementById('btnExitShowcase'),
  inspectorTitle: document.getElementById('inspectorTitle'),
  inspectorSeam: document.getElementById('inspectorSeam'),
  socketInspector: document.getElementById('socketInspector'),
  powerScore: document.getElementById('powerScore'),
  meterGrid: document.getElementById('meterGrid'),
  quickSkins: document.getElementById('quickSkins'),
  quickLayouts: document.getElementById('quickLayouts'),
  tomlPreview: document.getElementById('tomlPreview'),
  btnCopyToml: document.getElementById('btnCopyToml'),
  toast: document.getElementById('toast'),
};

let toastTimer = null;
function showToast(msg) {
  el.toast.textContent = msg;
  el.toast.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    el.toast.hidden = true;
  }, 2100);
}

// Initialize 3D Scene
const scene = new MohistWorkshopScene(el.canvasHost, {
  onSelectSocket(socketId) {
    state.tab = 'parts';
    state.selectedSocket = socketId;
    scene.focusSocket(socketId);
    renderAll();
    const socket = SOCKETS.find((s) => s.id === socketId);
    if (socket) showToast(`已聚焦插槽：${socket.name}`);
  },
  onHoverSocket(socketId) {
    if (!socketId) {
      el.hoverPill.hidden = true;
      return;
    }
    const socket = SOCKETS.find((s) => s.id === socketId);
    if (socket) {
      el.hoverPill.textContent = `点击检视 · ${socket.name} (${socket.id})`;
      el.hoverPill.hidden = false;
    }
  },
});

function applySkin(skinId, silent = false) {
  const skin = SKINS.find((s) => s.id === skinId) || SKINS[0];
  state.skinId = skin.id;
  document.body.dataset.skin = skin.id;
  for (const [key, val] of Object.entries(skin.cssVars)) {
    document.documentElement.style.setProperty(key, val);
  }
  scene.applySkin(skin);
  el.hudSkinName.textContent = skin.name;
  if (!silent) {
    sound.snap(true);
    showToast(`已切换外观皮肤：${skin.name}`);
    syncToHost();
  }
}

function applyLayout(layoutId, silent = false) {
  const layout = LAYOUTS.find((l) => l.id === layoutId) || LAYOUTS[0];
  state.layoutId = layout.id;
  document.body.dataset.layout = layout.id;
  el.hudLayoutName.textContent = layout.name;
  state.autoOrbit = layout.autoOrbit;
  scene.setAutoOrbit(state.autoOrbit);
  el.btnAutoOrbit.classList.toggle('active', state.autoOrbit);
  // Allow CSS grid/PiP transition then resize canvas cleanly
  requestAnimationFrame(() => scene.resize());
  setTimeout(() => scene.resize(), 80);
  if (!silent) {
    sound.snap(true);
    showToast(`已切换界面布局：${layout.name}`);
    syncToHost();
  }
}

function togglePart(partId) {
  const part = PARTS.find((p) => p.id === partId);
  if (!part) return;
  let mounted;
  if (state.installed.has(partId)) {
    state.installed.delete(partId);
    mounted = false;
  } else {
    state.installed.add(partId);
    mounted = true;
  }
  scene.setInstalledParts(state.installed, partId);
  sound.snap(mounted);
  showToast(mounted ? `已装配零件：${part.name}` : `已卸下零件：${part.name}`);
  renderAll();
  syncToHost();
}

function buildProfileToml() {
  const lines = [
    '# Mocon Workshop 实时生成的微内核装配方案',
    'schema = 2',
    'chassis = "mocon-core/v2"',
    '',
    '[ui]',
    `skin = "${state.skinId}"`,
    `layout = "${state.layoutId}"`,
    `satellites_3a = ${state.satellites}`,
    '',
    '[sockets]',
  ];
  for (const socket of SOCKETS) {
    const equipped = PARTS.filter(
      (p) => p.socket === socket.id && state.installed.has(p.id)
    ).map((p) => `"${p.id}"`);
    lines.push(`"${socket.id}" = [${equipped.join(', ')}]`);
  }
  return lines.join('\n');
}

function computeTelemetry() {
  const equipped = PARTS.filter((p) => state.installed.has(p.id));
  const ramMb = 48 + equipped.reduce((acc, p) => acc + p.ramMb, 0);
  const power = 12 + equipped.reduce((acc, p) => acc + p.power, 0);
  const totals = { compute: 12, tool: 8, guard: 10, automation: 6 };
  for (const p of equipped) {
    totals.compute += p.stats.compute;
    totals.tool += p.stats.tool;
    totals.guard += p.stats.guard;
    totals.automation += p.stats.automation;
  }
  return {
    count: equipped.length,
    ramMb,
    power,
    meters: [
      { label: '推理算力', value: Math.min(100, totals.compute) },
      { label: '工具臂展', value: Math.min(100, totals.tool) },
      { label: '安全护甲', value: Math.min(100, totals.guard) },
      { label: '阵法自动', value: Math.min(100, totals.automation) },
    ],
  };
}

function renderTabs() {
  document.querySelectorAll('.tab-btn').forEach((btn) => {
    btn.classList.toggle('active', btn.dataset.tab === state.tab);
  });
}

function renderLeftPanel() {
  el.socketPills.innerHTML = '';
  el.catalogList.innerHTML = '';

  if (state.tab === 'parts') {
    el.leftPanelTitle.textContent = '机关插槽与零件库';
    el.leftPanelHint.textContent = state.selectedSocket || '全部 6 个插槽';

    const allPill = document.createElement('button');
    allPill.className = `socket-pill ${state.selectedSocket === null ? 'active' : ''}`;
    allPill.textContent = `全部 (${PARTS.length})`;
    allPill.onclick = () => {
      state.selectedSocket = null;
      scene.resetCamera();
      renderAll();
    };
    el.socketPills.appendChild(allPill);

    for (const s of SOCKETS) {
      const mountedCount = PARTS.filter(
        (p) => p.socket === s.id && state.installed.has(p.id)
      ).length;
      const pill = document.createElement('button');
      pill.className = `socket-pill ${state.selectedSocket === s.id ? 'active' : ''}`;
      pill.textContent = `${s.name} ${mountedCount}`;
      pill.onclick = () => {
        state.selectedSocket = s.id;
        scene.focusSocket(s.id);
        renderAll();
      };
      el.socketPills.appendChild(pill);
    }

    const filtered = state.selectedSocket
      ? PARTS.filter((p) => p.socket === state.selectedSocket)
      : PARTS;

    for (const part of filtered) {
      const mounted = state.installed.has(part.id);
      const card = document.createElement('article');
      card.className = `item-card ${mounted ? 'installed' : ''}`;
      card.innerHTML = `
        <div class="item-top">
          <div class="item-name">${part.name}</div>
          <span class="chip ${part.tier === 'pro' ? 'pro' : ''}">${part.tier === 'pro' ? `扩展件 · ¥${part.price}` : part.badge}</span>
        </div>
        <div class="item-meta">
          <span class="chip accent">${part.runtime}</span>
          <span class="chip">${part.socket}</span>
          <span class="chip">${part.ramMb} MB</span>
        </div>
        <p class="item-desc">${part.desc}</p>
        <div class="item-footer">
          <span class="panel-hint">${part.seam}</span>
          <button class="install-toggle ${mounted ? 'mounted' : ''}">${mounted ? '已装配 · 卸下' : '装入插槽'}</button>
        </div>
      `;
      card.addEventListener('click', (e) => {
        if (e.target.closest('.install-toggle')) {
          togglePart(part.id);
          return;
        }
        state.selectedSocket = part.socket;
        scene.focusSocket(part.socket);
        renderAll();
      });
      el.catalogList.appendChild(card);
    }
    return;
  }

  if (state.tab === 'skins') {
    el.leftPanelTitle.textContent = '外观皮肤插件';
    el.leftPanelHint.textContent = '3D 材质 + UI 色板热切换';
    for (const skin of SKINS) {
      const active = state.skinId === skin.id;
      const card = document.createElement('article');
      card.className = `item-card ${active ? 'installed' : ''}`;
      const swatches = skin.previewSwatches
        .map((c) => `<span class="skin-swatch-box" style="background:${c}"></span>`)
        .join('');
      card.innerHTML = `
        <div class="item-top">
          <div class="item-name">${skin.name}</div>
          <span class="chip ${active ? 'accent' : ''}">${skin.badge}</span>
        </div>
        <div class="item-meta">
          <span class="chip">${skin.en}</span>
          <span class="chip">${skin.author}</span>
        </div>
        <div class="skin-swatches">${swatches}</div>
        <p class="item-desc">${skin.desc}</p>
        <div class="item-footer">
          <span class="panel-hint">${skin.id}</span>
          <button class="install-toggle ${active ? 'mounted' : ''}">${active ? '当前使用中' : '套用皮肤'}</button>
        </div>
      `;
      card.onclick = () => {
        applySkin(skin.id);
        renderAll();
      };
      el.catalogList.appendChild(card);
    }
    return;
  }

  if (state.tab === 'layouts') {
    el.leftPanelTitle.textContent = '界面布局插件';
    el.leftPanelHint.textContent = '支持改装台 / 蓝图 / 极简 / 展厅';
    for (const layout of LAYOUTS) {
      const active = state.layoutId === layout.id;
      const card = document.createElement('article');
      card.className = `item-card ${active ? 'installed' : ''}`;
      card.innerHTML = `
        <div class="item-top">
          <div class="item-name">${layout.name}</div>
          <span class="chip ${active ? 'accent' : ''}">${layout.badge}</span>
        </div>
        <div class="item-meta">
          <span class="chip">${layout.en}</span>
          <span class="chip">${layout.id}</span>
        </div>
        <p class="item-desc">${layout.desc}</p>
        <div class="item-footer">
          <span class="panel-hint">ui-layout plugin</span>
          <button class="install-toggle ${active ? 'mounted' : ''}">${active ? '当前布局' : '切换布局'}</button>
        </div>
      `;
      card.onclick = () => {
        applyLayout(layout.id);
        renderAll();
      };
      el.catalogList.appendChild(card);
    }
    return;
  }

  // manifest tab
  el.leftPanelTitle.textContent = '微内核清单规范 (v2)';
  el.leftPanelHint.textContent = 'mocon-profile.toml';
  const card = document.createElement('article');
  card.className = 'item-card';
  card.innerHTML = `
    <div class="item-top">
      <div class="item-name">类 DSH 微内核装配档案</div>
      <span class="chip accent">schema = 2</span>
    </div>
    <p class="item-desc">当前 3D 改装台中的所有零件、外观皮肤与界面布局，都会实时收敛为同一份声明式配置，可直接交给 Rust 宿主 <code>mocon-kernel</code> 装载。</p>
    <pre class="toml-preview" style="max-height: 460px;">${buildProfileToml()}</pre>
  `;
  el.catalogList.appendChild(card);
}

function renderRightPanel() {
  const telemetry = computeTelemetry();
  el.installedBadge.textContent = String(telemetry.count);
  el.hudRam.textContent = `${telemetry.ramMb} MB`;
  el.powerScore.textContent = `算力负载 ${telemetry.power} W`;
  el.bpTelemetry.textContent = `MEM ${telemetry.ramMb} MB · PARTS ${telemetry.count}/${PARTS.length} · SKIN ${state.skinId}`;

  // Socket inspector
  if (state.selectedSocket) {
    const s = SOCKETS.find((x) => x.id === state.selectedSocket);
    const equipped = PARTS.filter((p) => p.socket === s.id && state.installed.has(p.id));
    el.inspectorTitle.textContent = `${s.name} · 插槽检视`;
    el.inspectorSeam.textContent = s.id;
    el.socketInspector.innerHTML = `
      <div class="card-title-row">
        <h3>${s.en}</h3>
        <span class="chip accent">已装 ${equipped.length} 件</span>
      </div>
      <p class="item-desc">${s.summary}</p>
      <div class="panel-hint">Seam: ${s.seam}</div>
    `;
  } else {
    el.inspectorTitle.textContent = '整机性能与插槽检视';
    el.inspectorSeam.textContent = 'mocon-kernel';
    const repoNote = state.hostConnected
      ? `已连接本地仓库（扫描到 ${state.repoPluginCount} 个真实插件目录）。`
      : '点击 3D 机关任意部位可聚焦对应插槽，拖动底部滑块可展开爆炸拆解视图。';
    el.socketInspector.innerHTML = `
      <div class="card-title-row">
        <h3>墨家机关虎 · 模块化底盘</h3>
        <span class="chip accent">${telemetry.count} / ${PARTS.length} 零件已装</span>
      </div>
      <p class="item-desc">${repoNote}</p>
    `;
  }

  // Meters
  el.meterGrid.innerHTML = telemetry.meters
    .map(
      (m) => `
      <div class="meter-row">
        <span>${m.label}</span>
        <div class="meter-track"><div class="meter-fill" style="width:${m.value}%"></div></div>
        <strong style="text-align:right">${m.value}</strong>
      </div>
    `
    )
    .join('');

  // Quick skins
  el.quickSkins.innerHTML = '';
  for (const skin of SKINS) {
    const btn = document.createElement('button');
    btn.className = `swatch-btn ${state.skinId === skin.id ? 'active' : ''}`;
    btn.innerHTML = `<span class="swatch-dot" style="background:${skin.previewSwatches[2]}"></span>${skin.name}`;
    btn.onclick = () => {
      applySkin(skin.id);
      renderAll();
    };
    el.quickSkins.appendChild(btn);
  }

  // Quick layouts
  el.quickLayouts.innerHTML = '';
  for (const layout of LAYOUTS) {
    const btn = document.createElement('button');
    btn.className = `swatch-btn ${state.layoutId === layout.id ? 'active' : ''}`;
    btn.textContent = layout.name.replace('模式', '').replace('工程台', '');
    btn.onclick = () => {
      applyLayout(layout.id);
      renderAll();
    };
    el.quickLayouts.appendChild(btn);
  }

  el.tomlPreview.textContent = buildProfileToml();
}

function renderAll() {
  renderTabs();
  renderLeftPanel();
  renderRightPanel();
}

// Host bridge: supports both Mocon desktop wry IPC and local server.py HTTP API
async function hydrateFromHost() {
  try {
    const res = await fetch('/api/workshop/state', { cache: 'no-store' });
    if (!res.ok) return;
    const data = await res.json();
    state.hostConnected = true;
    state.repoPluginCount = data.repo_plugin_count || 0;
    el.hostStatus.textContent = `本地桥接 · ${state.repoPluginCount} 插件`;
    el.hostStatus.classList.add('live');

    if (Array.isArray(data.installed)) {
      state.installed = new Set(data.installed);
      scene.setInstalledParts(state.installed);
    }
    if (data.skin_id) applySkin(data.skin_id, true);
    if (data.layout_id) applyLayout(data.layout_id, true);
    renderAll();
  } catch {
    // Standalone file or static preview mode
  }
}

function syncToHost() {
  const payload = {
    installed: Array.from(state.installed),
    skin_id: state.skinId,
    layout_id: state.layoutId,
    profile_toml: buildProfileToml(),
  };
  // 1. Mocon Desktop wry WebView IPC channel
  if (window.ipc?.postMessage) {
    try {
      window.ipc.postMessage(JSON.stringify({ type: 'workshop_state', payload }));
    } catch {}
  }
  // 2. Local Python bridge server
  if (state.hostConnected) {
    fetch('/api/workshop/state', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    }).catch(() => {});
  }
}

// Bind controls
document.querySelectorAll('.tab-btn').forEach((btn) => {
  btn.addEventListener('click', () => {
    state.tab = btn.dataset.tab;
    renderAll();
  });
});

el.btnSound.addEventListener('click', () => {
  sound.enabled = !sound.enabled;
  el.btnSound.textContent = `音效: ${sound.enabled ? '开' : '关'}`;
});

el.btnResetCamera.addEventListener('click', () => {
  state.selectedSocket = null;
  scene.resetCamera();
  renderAll();
});

el.explodeRange.addEventListener('input', () => {
  const pct = Number(el.explodeRange.value);
  state.explode = pct / 100;
  el.explodePct.textContent = `${pct}%`;
  el.btnExplodeToggle.classList.toggle('active', pct > 0);
  scene.setExplode(state.explode);
});

el.btnExplodeToggle.addEventListener('click', () => {
  const next = state.explode > 0.4 ? 0 : 100;
  el.explodeRange.value = String(next);
  state.explode = next / 100;
  el.explodePct.textContent = `${next}%`;
  el.btnExplodeToggle.classList.toggle('active', next > 0);
  scene.setExplode(state.explode);
  sound.snap(next > 0);
});

el.btnBlueprint.addEventListener('click', () => {
  state.blueprint = !state.blueprint;
  document.body.classList.toggle('blueprint-on', state.blueprint);
  el.btnBlueprint.classList.toggle('active', state.blueprint);
});

el.btnAutoOrbit.addEventListener('click', () => {
  state.autoOrbit = !state.autoOrbit;
  el.btnAutoOrbit.classList.toggle('active', state.autoOrbit);
  scene.setAutoOrbit(state.autoOrbit);
});

el.btnSatellites.addEventListener('click', () => {
  state.satellites = !state.satellites;
  el.btnSatellites.classList.toggle('active', state.satellites);
  scene.setSatellites(state.satellites);
  renderRightPanel();
});

el.btnExitShowcase.addEventListener('click', () => {
  applyLayout('layout-garage-3d');
  renderAll();
});

el.btnCopyToml.addEventListener('click', async () => {
  try {
    await navigator.clipboard.writeText(buildProfileToml());
    showToast('已复制 mocon-profile.toml 到剪贴板');
  } catch {
    showToast('当前环境不支持自动剪贴板，请手动全选复制');
  }
});

// Boot
applySkin(state.skinId, true);
applyLayout(state.layoutId, true);
scene.setInstalledParts(state.installed);
renderAll();
hydrateFromHost();
