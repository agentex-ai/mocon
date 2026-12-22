import { request as requestHttp } from 'node:http';
import { isDeepStrictEqual } from 'node:util';

const [executablePath, kind] = process.argv.slice(1);

let input = '';
process.stdin.setEncoding('utf8');
for await (const chunk of process.stdin) input += chunk;
const [source, acceptance] = JSON.parse(input);
const local = kind === 'local-project' ? new URL(source) : null;
if (local && (local.protocol !== 'http:' || !/^mocon-[a-f0-9]{24}\.localhost$/.test(local.hostname)
               || !local.port || local.pathname !== '/index.html' || local.search || local.hash
               || local.username || local.password)) throw new Error('Invalid local project address');
const origin = local?.origin ?? 'https://mocon-source.test';
const address = local?.href ?? (kind === 'project' ? origin + '/index.html' : origin + '/');
const policy = [
  "default-src 'none'",
  kind === 'pdf' ? "script-src 'none'" : kind === 'project' ? "script-src 'self' 'unsafe-inline'" : "script-src 'unsafe-inline'",
  kind === 'project' ? "style-src 'self' 'unsafe-inline'" : "style-src 'unsafe-inline'",
  kind === 'project' ? "connect-src 'self'" : "connect-src 'none'",
  'img-src data: blob:', 'font-src data:', "form-action 'none'", "base-uri 'none'",
].join('; ');
const types = {
  html: 'text/html', css: 'text/css', js: 'text/javascript', mjs: 'text/javascript',
  json: 'application/json',
};

async function serveLocal(route, request, url) {
  // The browser stays offline. Forward allowed requests to the host allocated for this run.
  const endpoint = new URL(`http://127.0.0.1:${local.port}`);
  endpoint.pathname = url.pathname;
  endpoint.search = url.search;
  const headers = { host: local.host };
  const method = request.method();
  if (method === 'PUT') {
    headers['content-type'] = request.headers()['content-type'] ?? '';
    headers.origin = request.headers().origin ?? '';
  }
  let status, body, responseHeaders;
  try {
    const response = await new Promise((resolve, reject) => {
      const upstream = requestHttp(endpoint, { method, headers, signal: AbortSignal.timeout(2500) }, resolve);
      upstream.on('error', reject);
      upstream.end(method === 'PUT' ? request.postDataBuffer() ?? undefined : undefined);
    });
    status = response.statusCode;
    const chunks = [];
    let size = 0;
    for await (const chunk of response) {
      size += chunk.length;
      if (size > 66 * 1024) throw new Error('Project response exceeds the acceptance limit');
      chunks.push(chunk);
    }
    body = Buffer.concat(chunks, size);
    responseHeaders = {};
    for (const name of ['content-type', 'content-security-policy', 'x-content-type-options', 'cache-control']) {
      const value = response.headers[name];
      if (typeof value === 'string') responseHeaders[name] = value;
    }
  } catch {
    fault ??= '无法从本机项目服务读取结果';
    return route.abort();
  }
  if (status === 404) blocked = true;
  if (method === 'PUT') stateWriteStatus = status;
  await route.fulfill({ status, headers: responseHeaders, body });
}

let browser;
let phase = '无法启动 Chromium，请检查网页渲染配置';
let report = '';
let pdf;
let passed = false;
let expired = false;
let blocked = false;
let fault;
let stateWriteStatus;
const deadline = setTimeout(async () => {
  expired = true;
  await browser?.close().catch(() => {});
}, acceptance || kind === 'pdf' ? 20_000 : 10_000);
try {
  const files = kind === 'project' ? source : null;
  const { chromium } = await import('playwright-core');
  browser = await chromium.launch({
    executablePath, headless: true, chromiumSandbox: true, timeout: 6500,
    args: [
      '--proxy-server=http://127.0.0.1:1', '--proxy-bypass-list=<-loopback>',
      '--host-resolver-rules=MAP * ~NOTFOUND', '--disable-quic',
      '--force-webrtc-ip-handling-policy=disable_non_proxied_udp',
    ],
  });
  phase = '源码未能在隔离浏览器中运行';
  let context, page, allowEntry;
  let logged = false;
  async function openPage() {
    await context?.close();
    context = await browser.newContext({ offline: true, serviceWorkers: 'block', acceptDownloads: false });
    page = await context.newPage();
    context.on('page', other => void other.close().catch(() => {}));
    await context.routeWebSocket('**/*', socket => socket.close());
    await context.route('**/*', async route => {
      const request = route.request();
      const url = new URL(request.url());
      const method = request.method();
      if (allowEntry && request.url() === address && request.isNavigationRequest()
          && method === 'GET' && request.frame() === page.mainFrame()) {
        allowEntry = false;
        if (local) return serveLocal(route, request, url);
        return route.fulfill({
          headers: { 'content-type': 'text/html; charset=utf-8', 'content-security-policy': policy },
          body: files ? files['index.html'] :
            kind === 'html' || kind === 'pdf' ? source : '<!doctype html><meta charset="utf-8"><body></body>',
        });
      }
      const path = url.pathname.slice(1);
      if (!request.isNavigationRequest() && url.origin === origin) {
        if (local && (method === 'GET' || (method === 'PUT' && path === '_mocon/state'))) {
          return serveLocal(route, request, url);
        }
        if (files && method === 'GET' && Object.hasOwn(files, path)) {
          return route.fulfill({
            headers: {
              'content-type': types[path.split('.').at(-1)] + '; charset=utf-8',
              'content-security-policy': policy,
              'x-content-type-options': 'nosniff',
            },
            body: files[path],
          });
        }
      }
      blocked = true;
      return route.abort();
    });
    page.on('pageerror', error => { fault ??= error.message.slice(0, 260); });
    page.on('console', message => {
      if (message.type() === 'error') fault ??= message.text().slice(0, 260);
      if (message.type() === 'log' && message.text().trim()) logged = true;
    });
    allowEntry = true;
    await page.goto(address, { waitUntil: 'load', timeout: 3000 });
  }
  await openPage();
  const visibleLines = () => page.evaluate(() => (document.body?.innerText ?? '')
    .slice(0, 8192).split('\n').map(line => line.trim()).filter(Boolean));
  const scriptCheck = kind === 'js' && acceptance?.length ? await page.evaluateHandle(() => {
    const reserved = new Set(Object.getOwnPropertyNames(globalThis));
    const isReserved = reserved.has.bind(reserved);
    const property = Object.getOwnPropertyDescriptor;
    const call = Reflect.apply;
    const stringify = JSON.stringify;
    const isFinite = Number.isFinite;
    return async ({ name, args }) => {
      const fn = property(globalThis, name)?.value;
      if (isReserved(name) || typeof fn !== 'function') return { missing: true };
      const result = await call(fn, undefined, args);
      const json = stringify(result, (_, value) => {
        const type = typeof value;
        if ((type === 'number' && !isFinite(value)) || type === 'undefined' || type === 'function' || type === 'symbol') {
          throw new TypeError('返回值须为可序列化的 JSON');
        }
        return value;
      });
      return { json: json?.length <= 8192 ? json : null };
    };
  }) : null;
  if (kind === 'js') await page.addScriptTag({ content: source });
  await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
  const visible = await page.evaluate(() => Boolean(document.body?.innerText.trim()));
  if (page.url() !== address) {
    report = files || local ? '页面在启动时跳转' :
      '检测到外部资源请求或页面跳转，请交付一个自包含文件';
  } else if (kind === 'js' ? !scriptCheck && !logged : !visible) {
    report = kind === 'js' ? '脚本没有通过 console.log 输出示例结果' : '页面没有可见正文';
  } else if (!blocked && fault === undefined) {
    if (kind === 'pdf') {
      phase = '浏览器未能完成打印排版';
      pdf = await page.pdf({ preferCSSPageSize: true, printBackground: true, tagged: true });
    }
    for (const [index, check] of (acceptance ?? []).entries()) {
      if (scriptCheck) {
        const label = `第 ${index + 1} 条脚本验收`;
        phase = `${label}调用「${check.name}」失败`;
        let result;
        try {
          result = await scriptCheck.evaluate((run, input) => run(input), { name: check.name, args: check.args });
        } catch (error) {
          phase += `：${String(error?.message ?? '执行出错').slice(0, 220)}`;
          throw error;
        }
        if (result.missing) {
          phase = `${label}需要公开自定义函数「${check.name}」`;
          throw new Error(phase);
        }
        if (result.json === null) {
          phase = `${label}的返回值须为不超过 8192 字符的 JSON`;
          throw new Error(phase);
        }
        if (!isDeepStrictEqual(JSON.parse(result.json), check.expected)) {
          phase = `${label}预期返回 ${JSON.stringify(check.expected).slice(0, 480)}，实际返回 ${result.json.slice(0, 280)}`;
          throw new Error(phase);
        }
        continue;
      }
      const label = `第 ${index + 1} 条网页验收`;
      stateWriteStatus = undefined;
      const text = () => page.getByText(check.text, { exact: true }).filter({ visible: true }).first();
      if (check.before !== null) {
        phase = check.before ? `${label}要求操作前可见「${check.text}」` :
          `${label}要求「${check.text}」在操作后才出现`;
        if (await text().isVisible() !== check.before) throw new Error(phase);
      }
      const previousLines = new Set(await visibleLines());
      for (const action of check.actions) {
        if (action.kind === 'click') {
          phase = `${label}无法点击唯一的按钮或链接「${action.name}」`;
          const target = page.getByRole('button', { name: action.name, exact: true })
            .or(page.getByRole('link', { name: action.name, exact: true }))
            .filter({ visible: true });
          await target.click({ timeout: 2000 });
        } else if (action.kind === 'fill') {
          phase = `${label}无法向唯一的输入框「${action.name}」输入文字`;
          const name = action.name.trim().replace(/[:：]$/, '').replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
          const target = page.getByLabel(new RegExp(`^${name}\\s*[:：]?$`, 'u')).filter({ visible: true });
          try {
            await target.fill(action.value, { timeout: 2000 });
          } catch (error) {
            const count = await target.count();
            if (count !== 1) phase += `，找到 ${count} 个同名可见控件，输入框的 label 必须唯一匹配「${action.name}」`;
            throw error;
          }
        } else if (action.kind === 'reload') {
          phase = `${label}无法刷新入口页面`;
          allowEntry = true;
          try {
            await page.reload({ waitUntil: 'load', timeout: 3000 });
          } finally {
            allowEntry = false;
          }
          if (page.url() !== address) throw new Error(phase);
        } else if (action.kind === 'reopen') {
          phase = `${label}无法在新浏览器会话中打开入口页面`;
          await openPage();
          if (page.url() !== address) throw new Error(phase);
        }
      }
      phase = check.after ? `${label}未看到「${check.text}」` :
        `${label}操作后仍看到「${check.text}」`;
      try {
        await text().waitFor({ state: check.after ? 'visible' : 'hidden', timeout: 2000 });
      } catch (error) {
        const changes = (await visibleLines()).filter(line => !previousLines.has(line)).join(' ').slice(0, 220);
        if (changes) phase += `。页面新增可见文字 ${JSON.stringify(changes)}`;
        throw error;
      }
    }
    passed = true;
    report = 'ok';
  }
} catch {
  report = stateWriteStatus === undefined ? phase :
    `${phase}。本条验收的共享数据写入返回 HTTP ${stateWriteStatus}${stateWriteStatus === 200 ? '。请确认页面用保存返回的新数据重绘。如果使用 saveSharedData(next)，把 await saveSharedData(next) 的返回值赋给渲染所读取的数据，再重绘页面' : ''}`;
} finally {
  await browser?.close().catch(() => {});
  clearTimeout(deadline);
}
if (blocked) {
  passed = false;
  report = kind === 'project' || local ? '页面请求了项目外或缺失的资源，或离开了入口页面' :
    '检测到外部资源请求或页面跳转，请交付一个自包含文件';
} else if (fault !== undefined) {
  passed = false;
  report = `脚本错误：${fault}`;
}
process.stdout.write(passed && !expired && pdf ? pdf : `${expired ? '离线浏览器超时' : report}\n`);
if (expired || !passed) process.exitCode = 1;
