import { createInterface } from 'node:readline';

const [executablePath, url, mode, label, expected] = process.argv.slice(1);
const replies = createInterface({ input: process.stdin });
const pending = new Map();
let nextId = 0;
const send = value => process.stdout.write(JSON.stringify(value) + '\n');
replies.on('line', line => {
  const { id, response } = JSON.parse(line);
  pending.get(id)?.(response);
  pending.delete(id);
});
replies.on('close', () => {
  for (const resolve of pending.values()) resolve(null);
  pending.clear();
});

async function readAccessibility(session) {
  // ponytail: inspect one main-frame snapshot. Add frame and state traversal only for workflows that need it.
  const { nodes } = await session.send('Accessibility.getFullAXTree', { depth: 24 });
  const scanned = nodes.slice(0, 5000);
  const ids = new Set(scanned.map(node => node.nodeId));
  const controls = new Set(['button', 'link', 'textbox', 'searchbox', 'combobox', 'checkbox', 'radio', 'switch', 'slider']);
  const report = {
    scanned_nodes: scanned.length,
    partial: nodes.length > scanned.length || scanned.some(node => node.childIds?.some(id => !ids.has(id))),
    main_landmarks: 0,
    navigation_landmarks: 0,
    heading_count: 0,
    headings: [],
    unnamed_control_count: 0,
    unnamed_controls: [],
  };
  for (const node of scanned) {
    if (node.ignored) continue;
    const role = node.role?.value;
    if (role === 'main') report.main_landmarks++;
    if (role === 'navigation') report.navigation_landmarks++;
    if (role === 'heading') {
      report.heading_count++;
      if (report.headings.length < 16) {
        const level = node.properties?.find(property => property.name === 'level')?.value?.value;
        report.headings.push({ level, name: String(node.name?.value ?? '').slice(0, 100).toWellFormed() });
      }
    }
    if (!controls.has(role) || String(node.name?.value ?? '').trim()) continue;
    report.unnamed_control_count++;
    if (report.unnamed_controls.length === 12) continue;
    const target = node.backendDOMNodeId && await session.send('DOM.describeNode', {
      backendNodeId: node.backendDOMNodeId, depth: 0,
    }).catch(() => null);
    const attributes = target?.node.attributes ?? [];
    let id;
    for (let index = 0; index < attributes.length; index += 2) {
      if (attributes[index] === 'id') id = attributes[index + 1].slice(0, 100).toWellFormed();
    }
    report.unnamed_controls.push({ role, tag: target?.node.localName.slice(0, 40).toWellFormed(), id });
  }
  return report;
}

function readFormFields() {
  const short = text => String(text ?? '').replace(/\s+/g, ' ').trim().slice(0, 120).toWellFormed();
  const textOf = element => {
    if (!element) return '';
    const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
    let text = '';
    // Labels can wrap a pre-populated textarea or select. Include only label text.
    for (let n = 0; n < 64 && text.length < 120; n++) {
      const node = walker.nextNode();
      if (!node) break;
      if (!node.parentElement?.closest('input, textarea, select, script, style, [contenteditable]')) {
        text += ' ' + node.data.slice(0, 120);
      }
    }
    return short(text);
  };
  const autocomplete = new Set([
    'name', 'given-name', 'family-name', 'email', 'tel', 'tel-national', 'organization',
    'street-address', 'address-line1', 'address-line2', 'address-level1', 'address-level2',
    'country', 'country-name', 'postal-code', 'username', 'current-password', 'new-password',
    'one-time-code', 'bday',
  ]);
  const labelRules = [
    [/\be-?mail\b|邮箱|电子邮件/i, 'email'], [/\b(tel|phone|mobile)\b|手机|电话/i, 'tel'],
    [/\b(zip|postal code)\b|邮编|邮政编码/i, 'postal-code'], [/\b(first|given) name\b/i, 'given-name'],
    [/\b(last|family) name\b/i, 'family-name'], [/\bfull name\b|姓名/i, 'name'],
    [/\b(company|organization)\b|公司|机构/i, 'organization'],
  ];
  const owners = new Map(Array.from(document.forms, (form, index) => [form, index + 1]));
  const controls = document.querySelectorAll('input, textarea, select');
  const excluded = new Set(['hidden', 'button', 'submit', 'reset', 'image']);
  const fields = [];
  const forms = new Set();
  let fieldCount = 0;
  // ponytail: inspect native controls in one main-frame snapshot. Custom widgets need a separate evidence path.
  for (let i = 0; i < Math.min(5000, controls.length); i++) {
    const control = controls[i];
    if (excluded.has(control.type)
        || !control.checkVisibility({ opacityProperty: true, visibilityProperty: true })) continue;
    const form = owners.get(control.form) ?? null;
    if (form !== null) forms.add(form);
    fieldCount++;
    if (fields.length === 40) continue;
    const labelledBy = short(control.getAttribute('aria-labelledby')).split(' ').slice(0, 8);
    const label = short(labelledBy.map(id => textOf(document.getElementById(id))).join(' '))
      || short(control.getAttribute('aria-label'))
      || short(Array.from(control.labels ?? []).slice(0, 8).map(textOf).join(' '))
      || short(control.getAttribute('title'));
    const placeholder = short(control.getAttribute('placeholder'));
    const hint = short(control.getAttribute('autocomplete')).toLowerCase().split(' ').reverse()
      .find(token => autocomplete.has(token) || token.startsWith('cc-'));
    const semanticType = { email: 'email', tel: 'tel', password: 'password' }[control.type];
    const inferred = labelRules.find(([pattern]) => pattern.test(label || placeholder))?.[1];
    const field = {
      number: fieldCount, form, id: short(control.id), name: short(control.name), type: control.type,
      label, placeholder, required: control.required || control.getAttribute('aria-required') === 'true',
      disabled: control.matches(':disabled') || control.closest('[inert]') !== null,
      readonly: control.readOnly === true,
      purpose: hint || semanticType || inferred,
      purpose_source: hint ? 'autocomplete' : semanticType ? 'type' : inferred ? 'label' : undefined,
    };
    if (control.options) {
      field.options = Array.prototype.slice.call(control.options, 0, 12)
        .map(option => ({ label: short(option.label), disabled: field.disabled || option.matches(':disabled') }));
      field.options_truncated = control.options.length > field.options.length;
    }
    fields.push(field);
  }
  return { title: short(document.title), form_count: forms.size, field_count: fieldCount,
    fields, partial: controls.length > 5000 || fieldCount > fields.length };
}

let browser;
let phase = '无法启动网页渲染浏览器，请检查 Playwright 和 Chromium 路径';
let result;
try {
  const { chromium } = await import('playwright-core');
  browser = await chromium.launch({
    executablePath,
    headless: true,
    chromiumSandbox: true,
    timeout: 7000,
    args: [
      '--proxy-server=http://127.0.0.1:1',
      '--proxy-bypass-list=<-loopback>',
      '--host-resolver-rules=MAP * ~NOTFOUND',
      '--disable-quic',
      '--force-webrtc-ip-handling-policy=disable_non_proxied_udp',
    ],
  });
  phase = '?????????????????';
  const context = await browser.newContext({
    offline: true,
    serviceWorkers: 'block',
    acceptDownloads: false,
    viewport: { width: 1024, height: 680 },
  });
  const page = await context.newPage();
  context.on('page', other => void other.close().catch(() => {}));
  await context.routeWebSocket('**/*', socket => socket.close());
  const session = await context.newCDPSession(page);
  const { frameTree } = await session.send('Page.getFrameTree');
  const mainFrame = frameTree.frame.id;
  // Intercept with Fetch so every HTTP redirect gets its own checked request.
  session.on('Fetch.requestPaused', async ({ requestId, request, resourceType, frameId }) => {
    const abort = () => session.send('Fetch.failRequest', { requestId, errorReason: 'BlockedByClient' });
    try {
      const { method, url, headers } = request;
      if ((method !== 'GET' && method !== 'HEAD')
          || !['Document', 'Script', 'Stylesheet', 'XHR', 'Fetch', 'Image', 'Font'].includes(resourceType)
          || (resourceType === 'Document' && frameId !== mainFrame)) {
        await abort();
        return;
      }
      const id = ++nextId;
      // Chromium stays offline. The Rust host checks and fetches each resource.
      const response = await new Promise(resolve => {
        pending.set(id, resolve);
        send({
          kind: 'request', id, method, url,
          origin: headers.Origin || headers.origin,
          document: resourceType === 'Document',
          image: resourceType === 'Image',
        });
      });
      if (response) {
        await session.send('Fetch.fulfillRequest', {
          requestId,
          responseCode: response.status,
          responseHeaders: response.headers,
          body: response.body,
        });
      } else {
        await abort();
      }
    } catch {
      await abort().catch(() => {});
    }
  });
  await session.send('Fetch.enable', { patterns: [{ urlPattern: 'http://*' }, { urlPattern: 'https://*' }] });
  const response = await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 10000 });
  if (!response?.ok()) throw new Error('主页面读取失败');
  await page.waitForLoadState('networkidle', { timeout: 2500 }).catch(() => {});
  let start;
  let evidenceScope = page;
  let evidence;
  let details;
  if (mode === 'open-link') {
    start = page.url();
    phase = '找不到唯一可见的指定网页链接';
    const link = page.getByRole('link', { name: label, exact: true })
      .and(page.locator('a[href]:not([download])')).filter({ visible: true });
    await link.waitFor({ state: 'visible', timeout: 2000 });
    const destination = new URL(await link.evaluate(anchor => anchor.href));
    phase = '指定链接未能打开公开 HTML 页面';
    if (!['http:', 'https:'].includes(destination.protocol) ||
        destination.username || destination.password || destination.port) throw new Error(phase);
    const opened = await page.goto(destination.href, { waitUntil: 'domcontentloaded', timeout: 8500 });
    if (opened ? !opened.ok() : page.url() !== destination.href || !destination.hash) throw new Error(phase);
    await page.waitForLoadState('networkidle', { timeout: 2500 }).catch(() => {});
  } else if (mode === 'expand') {
    start = page.url();
    phase = '未能展开唯一可见的指定详情';
    const summaries = page.locator('details > summary:first-of-type');
    const text = page.getByText(label, { exact: true });
    const summary = summaries.and(text).or(summaries.filter({ has: text })).filter({ visible: true });
    await summary.waitFor({ state: 'visible', timeout: 2000 });
    details = summary.locator('..');
    if (!await details.evaluate(node => node.open)) await summary.click({ timeout: 2000 });
    if (!expected) await summary.scrollIntoViewIfNeeded({ timeout: 2000 });
    evidenceScope = details;
  } else if (mode === 'extract-image') {
    start = page.url();
  }
  if (start && expected) {
    phase = '操作后的页面上未看到指定文字';
    evidence = evidenceScope.getByText(expected, { exact: true }).filter({ visible: true }).first();
    await evidence.waitFor({ state: 'visible', timeout: 2500 });
    await evidence.scrollIntoViewIfNeeded({ timeout: 2000 });
  }
  if (details) {
    phase = '未能确认指定详情保持展开';
    if (page.url() !== start || !await details.evaluate(node => node.open)) throw new Error(phase);
  }
  let image_source;
  if (mode === 'extract-image') {
    phase = '找不到唯一可见的指定网页图片';
    const image = page.getByRole('img', { name: label, exact: true })
      .and(page.locator('img')).filter({ visible: true });
    await image.waitFor({ state: 'visible', timeout: 2000 });
    await image.scrollIntoViewIfNeeded({ timeout: 2000 });
    phase = '指定图片未能加载或解码';
    image_source = await image.evaluate(async element => {
      await HTMLImageElement.prototype.decode.call(element);
      return element.complete && element.naturalWidth && element.naturalHeight ? element.currentSrc : '';
    }, null, { timeout: 2500 });
    if (!image_source || page.url() !== start) throw new Error(phase);
  }
  const rendered = mode === 'form-fields' ? { url: page.url(), title: '', text: '' } : await page.evaluate(includeText => {
    const region = includeText && (document.querySelector('main, article, [role=main]') || document.body);
    return { url: location.href, title: document.title.slice(0, 400).toWellFormed(), text: (region?.innerText || '').slice(0, 12002).toWellFormed() };
  }, mode !== 'accessibility' && mode !== 'extract-image');
  let accessibility;
  if (mode === 'accessibility') {
    phase = '无法读取当前网页的无障碍树';
    accessibility = await readAccessibility(session);
  }
  let forms;
  if (mode === 'form-fields') {
    phase = '无法读取网页表单';
    const { executionContextId } = await session.send('Page.createIsolatedWorld', { frameId: mainFrame });
    const { result: snapshot, exceptionDetails } = await session.send('Runtime.evaluate', {
      contextId: executionContextId, expression: `(${readFormFields.toString()})()`, returnByValue: true,
    });
    if (exceptionDetails || !snapshot.value) throw new Error(phase);
    const { title, ...report } = snapshot.value;
    rendered.title = title;
    forms = report;
  }
  let screenshot;
  if (mode !== 'text-only' && !forms && !image_source) {
    phase = '网页截图失败或超过处理预算';
    try {
      let jpeg = await page.screenshot({ type: 'jpeg', quality: 62, timeout: 3000 });
      if (jpeg.length > 128 * 1024) {
        jpeg = await page.screenshot({ type: 'jpeg', quality: 30, timeout: 3000 });
      }
      if (jpeg.length > 128 * 1024) throw new Error('截图超出预算');
      screenshot = jpeg.toString('base64');
    } catch (error) {
      if (!accessibility) throw error;
    }
  }
  if (page.url() !== rendered.url || (image_source && rendered.url !== start)) {
    phase = '页面在读取期间发生跳转';
    throw new Error(phase);
  }
  if (evidence && !await evidence.isVisible()) {
    phase = '截图时指定文字已不可见';
    throw new Error(phase);
  }
  if (details && !await details.evaluate(node => node.open)) {
    phase = '截图时指定详情已关闭';
    throw new Error(phase);
  }
  result = { kind: 'result', ...rendered, start, accessibility, forms, screenshot, image_source };
} catch (error) {
  console.error(error?.message || phase);
  result = { kind: 'error', message: phase };
} finally {
  await browser?.close().catch(() => {});
  send(result);
  replies.close();
}
