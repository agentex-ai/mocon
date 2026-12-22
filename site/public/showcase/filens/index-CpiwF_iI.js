import { w as L, e as Nt, f as Ot, r as _t, P as U, h as Z, u as gt, d as Bt, i as Gt, j as $t, k as ut } from "./showcase-e-PYSXXG.js";
import { P as Vt } from "./find-controls-DvkkQScU.js";
const ht = 16 * 1024 * 1024, qt = 4, pt = 3e4;
class jt {
  pages = /* @__PURE__ */ new Map();
  bytes = 0;
  listening = !1;
  read(t, e) {
    const i = this.pages.get(t);
    if (!i || i.canvas.width !== e.width || i.canvas.height !== e.height) return !1;
    try {
      const s = e.getContext("2d");
      if (!s) return !1;
      s.drawImage(i.canvas, 0, 0);
    } catch {
      return this.remove(t), !1;
    }
    return this.pages.delete(t), this.pages.set(t, i), clearTimeout(i.timer), i.timer = setTimeout(() => this.remove(t), pt), !0;
  }
  write(t, e) {
    const i = e.width * e.height * 4;
    if (!i || i > ht) return;
    const s = document.createElement("canvas");
    s.width = e.width, s.height = e.height;
    try {
      const r = s.getContext("2d");
      if (!r) {
        s.width = s.height = 0;
        return;
      }
      r.drawImage(e, 0, 0);
    } catch {
      s.width = s.height = 0;
      return;
    }
    for (this.remove(t); this.pages.size && (this.pages.size >= qt || this.bytes + i > ht); )
      this.remove(this.pages.keys().next().value);
    this.pages.set(t, { canvas: s, bytes: i, timer: setTimeout(() => this.remove(t), pt) }), this.bytes += i, !this.listening && typeof window < "u" && (window.addEventListener("pagehide", this.clear), this.listening = !0);
  }
  clear = () => {
    for (const t of this.pages.keys()) this.remove(t);
  };
  remove(t) {
    const e = this.pages.get(t);
    e && (clearTimeout(e.timer), e.canvas.width = e.canvas.height = 0, this.bytes -= e.bytes, this.pages.delete(t), !this.pages.size && this.listening && (window.removeEventListener("pagehide", this.clear), this.listening = !1));
  }
}
const mt = new jt();
async function Ut(d, t) {
  if (!(typeof d == "string" || d.byteLength > ht || t !== void 0 || !globalThis.crypto?.subtle))
    try {
      const e = await crypto.subtle.digest("SHA-256", d);
      return Array.from(new Uint8Array(e), (i) => i.toString(16).padStart(2, "0")).join("");
    } catch {
      return;
    }
}
function Xt(d, t, e) {
  return d ? `${d}:${t.width}:${t.height}:${e.width}:${e.height}` : void 0;
}
const W = 16, vt = 8e6;
function J(d) {
  const t = (d & -d) >>> 0, e = d / 4294967296;
  return t || 4294967296 * (e & -e);
}
class Kt {
  constructor(t, e) {
    this.count = t, this.first = e, this.defaultHeight = e.height;
  }
  sizes = /* @__PURE__ */ new Map();
  deltas = /* @__PURE__ */ new Map();
  denseDeltas;
  fitScale = () => 1;
  zoom = 1;
  defaultHeight;
  size(t) {
    const e = this.sizes;
    if (e instanceof Map) return e.get(t) ?? this.first;
    const i = e[t * 2], s = e[t * 2 + 1];
    return i === void 0 || i === this.first.width && s === this.first.height ? this.first : { width: i, height: s };
  }
  scaleFor(t) {
    const { width: e, height: i } = this.size(t);
    return this.fitScale(e, i) * this.zoom;
  }
  height(t) {
    return this.fittedHeight(t) * this.zoom;
  }
  fittedHeight(t) {
    const e = this.size(t);
    return e === this.first ? this.defaultHeight : e.height * this.fitScale(e.width, e.height);
  }
  offset(t) {
    let e = t * this.defaultHeight;
    for (let i = this.denseDeltas || this.deltas.size ? t : 0; i > 0; i -= J(i)) e += this.deltaAt(i);
    return e * this.zoom + t * W;
  }
  get totalHeight() {
    return this.offset(this.count) - W;
  }
  resize(t) {
    this.fitScale = t, this.defaultHeight = this.first.height * t(this.first.width, this.first.height), this.deltas.clear();
    const e = this.sizes, i = e instanceof Float64Array || this.count <= 2 * e.size;
    i ? this.denseDeltas?.fill(0) : this.denseDeltas = void 0;
    let s = !1;
    const r = (n, a, o) => {
      const c = o * t(a, o) - this.defaultHeight;
      c && (s = !0, i ? this.addDelta(n + 1, c) : this.addHeight(n, c));
    };
    if (e instanceof Float64Array)
      for (let n = 0; n < this.count; n++) {
        const a = e[n * 2], o = e[n * 2 + 1];
        (a !== this.first.width || o !== this.first.height) && r(n, a, o);
      }
    else
      for (const [n, { width: a, height: o }] of e) r(n, a, o);
    if (!s) {
      this.denseDeltas = void 0;
      return;
    }
    if (this.packDeltas(), i) {
      for (let n = 1; n <= this.count; n++) {
        const a = this.deltaAt(n);
        if (!a) continue;
        const o = n + J(n);
        o <= this.count && this.addDelta(o, a);
      }
      this.packDeltas();
    }
  }
  setZoom(t) {
    this.zoom = t;
  }
  measure(t, e, i) {
    const s = this.size(t);
    if (s.width === e && s.height === i) return !1;
    const r = this.fittedHeight(t), n = this.sizes;
    return n instanceof Float64Array ? (n[t * 2] = e, n[t * 2 + 1] = i) : e === this.first.width && i === this.first.height ? n.delete(t) : n.set(t, { width: e, height: i }), this.addHeight(t, this.fittedHeight(t) - r), this.packDeltas(), n instanceof Map && n.size >= Math.max(64, this.count / 2) && this.count < 1073741824 && this.packSizes(n), !0;
  }
  packSizes(t) {
    const e = new Float64Array(this.count * 2);
    for (let i = 0; i < this.count; i++)
      e[i * 2] = this.first.width, e[i * 2 + 1] = this.first.height;
    for (const [i, { width: s, height: r }] of t)
      e[i * 2] = s, e[i * 2 + 1] = r;
    this.sizes = e;
  }
  addHeight(t, e) {
    if (e)
      for (let i = t + 1; i <= this.count; i += J(i))
        this.addDelta(i, e);
  }
  addDelta(t, e) {
    if (this.denseDeltas) {
      this.denseDeltas[t] += e;
      return;
    }
    const i = (this.deltas.get(t) ?? 0) + e;
    i ? this.deltas.set(t, i) : this.deltas.delete(t);
  }
  deltaAt(t) {
    return this.denseDeltas?.[t] ?? this.deltas.get(t) ?? 0;
  }
  packDeltas() {
    if (this.denseDeltas || this.count >= 2147483648 || this.deltas.size < Math.max(64, this.count / 4)) return;
    const t = new Float64Array(this.count + 1);
    for (const [e, i] of this.deltas) t[e] = i;
    this.denseDeltas = t, this.deltas.clear();
  }
  firstAfter(t) {
    let e = 0;
    if (!this.denseDeltas && !this.deltas.size) {
      const r = this.defaultHeight * this.zoom + W;
      e = Math.max(0, Math.min(this.count, Math.floor((t + W) / r)));
    } else {
      let r = 0;
      for (let n = 2 ** Math.floor(Math.log2(this.count)); n >= 1; n /= 2) {
        const a = e + n;
        if (a > this.count) continue;
        const o = r + this.deltaAt(a);
        (a * this.defaultHeight + o) * this.zoom + a * W - W <= t && (e = a, r = o);
      }
    }
    if ((!e || this.offset(e) - W <= t) && (e === this.count || this.offset(e + 1) - W > t)) return e;
    let i = 0, s = this.count;
    for (; i < s; ) {
      const r = i + Math.floor((s - i) / 2);
      this.offset(r + 1) - W <= t ? i = r + 1 : s = r;
    }
    return i;
  }
}
const _ = 8 * 1024 * 1024, Yt = _ / 2, Zt = 2 * _, G = 8192;
function Jt(d, t, e) {
  const i = /* @__PURE__ */ new Map();
  let s = Zt;
  d && (i.set(d.index, d.pixels), s -= d.pixels);
  const r = t.reduce((a, o) => a + o.pixels - 1, 0), n = r > 0 ? Math.min(1, Math.max(0, s - t.length) / r) : 1;
  for (const a of t) {
    if (!s) break;
    const o = Math.min(s, 1 + Math.floor((a.pixels - 1) * n));
    i.set(a.index, o), s -= o;
  }
  if (n === 1) for (const a of e)
    a.pixels > s || (i.set(a.index, a.pixels), s -= a.pixels);
  return i;
}
function V(d, t, e, i = _) {
  if (!Number.isFinite(d) || !Number.isFinite(t) || d <= 0 || t <= 0)
    throw new Error("Invalid PDF page dimensions.");
  const s = Math.ceil(d * e), r = Math.ceil(t * e);
  if (s <= G && r <= G && s * r <= i)
    return { width: s, height: r, limited: !1 };
  const n = Math.min(e, G / Math.max(d, t), Math.sqrt(i / d / t));
  let a = Math.max(1, Math.min(G, Math.floor(d * n))), o = Math.max(1, Math.min(G, Math.floor(t * n)));
  return a * o > i && (a >= o ? a = Math.floor(i / o) : o = Math.floor(i / a)), {
    width: a,
    height: o,
    limited: !0
  };
}
function wt(d, t, e, i) {
  const s = V(d, t, e, i), r = s.limited && i > 1;
  return {
    raster: r ? V(d, t, e, Math.floor(i / 2)) : s,
    detail: r
  };
}
const X = 1e4;
function Q(d, t) {
  let e = "", i = t?.length ?? 0;
  for (const s of d)
    !("str" in s) || typeof s.str != "string" || (t ? (t.offsets.push(i), i += s.str.length + (s.hasEOL ? 1 : 0)) : e += s.str + (s.hasEOL ? " " : ""));
  if (t) t.length = i;
  else return e;
}
function ct(d) {
  return d >= 55296 && d <= 56319;
}
function Qt(d) {
  const t = !!d.trim();
  if (t && d.length > 2048) return te(d);
  const e = t ? new RegExp(d.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "giu") : void 0;
  return (i, s) => {
    const r = [];
    if (!e || s <= 0) return () => r;
    let n = "", a = 0;
    return (o, c = !1) => {
      const h = n + o, l = !c && ct(h.charCodeAt(h.length - 1)) ? h.slice(0, -1) : h;
      e.lastIndex = 0;
      let g, f = 0;
      for (; r.length < s && (g = e.exec(l)); )
        f = e.lastIndex, r.push({ pageIndex: i, start: a + g.index, end: a + f });
      let p = Math.max(f, l.length - d.length + 1);
      const m = h.charCodeAt(p);
      return p > f && ct(h.charCodeAt(p - 1)) && m >= 56320 && m <= 57343 && p--, n = h.slice(p), a += p, r;
    };
  };
}
function yt(d) {
  return d >= 65 && d <= 90 ? d + 32 : d;
}
function te(d) {
  const t = new Uint32Array(d.length);
  let e = 0;
  for (const a of d) t[e++] = yt(a.codePointAt(0));
  const i = /* @__PURE__ */ new Map(), s = (a, o) => {
    if (a === o) return !0;
    if (a < 128 && o < 128) return !1;
    let c = i.get(a);
    return c || (i.size === 256 && i.clear(), c = new RegExp("\\u{" + a.toString(16) + "}", "iu"), i.set(a, c)), c.test(String.fromCodePoint(o));
  }, r = new Uint32Array(e), n = (a, o) => {
    for (; !s(t[a], o); ) {
      if (!a) return 0;
      a = r[a - 1];
    }
    return a + 1;
  };
  for (let a = 1; a < e; a++) r[a] = n(r[a - 1], t[a]);
  return (a, o) => {
    const c = [];
    let h = 0, l = 0, g = "";
    return (f, p = !1) => {
      if (c.length >= o) return c;
      const m = g + f;
      let u = m.length;
      !p && ct(m.charCodeAt(u - 1)) && u--;
      for (let w = 0; w < u; ) {
        const v = m.codePointAt(w);
        if (w += v > 65535 ? 2 : 1, h = n(h, yt(v)), h === e) {
          if (c.push({ pageIndex: a, start: l + w - d.length, end: l + w }), c.length === o) return c;
          h = 0;
        }
      }
      return g = m.slice(u), l += u, c;
    };
  };
}
async function bt(d, t, e, i, s, r, n, a) {
  let o = 0, c = "", h = performance.now() + 16;
  for (; n?.state !== "unavailable"; ) {
    for (; o < d.length; o++) {
      const p = d[o], m = t[o + 1] ?? n?.length ?? e;
      if (c += p + (m - t[o] > p.length ? " " : ""), c.length < 8192 && (o + 1) % 512 !== 0) continue;
      const u = i(c);
      if (u.length === s) return u;
      c = "", performance.now() >= h && (a?.(u), await new Promise((w) => setTimeout(w, 0)), r.throwIfAborted(), h = performance.now() + 16);
    }
    if (!n || n.state === "complete") return i(c, !0);
    const l = i(c);
    if (l.length === s) return l;
    if (a?.(l), c = "", n.state) continue;
    let g;
    const f = new Promise((p) => {
      g = n.wake = p;
    });
    try {
      await L(f, r);
    } finally {
      n.wake === g && (n.wake = void 0);
    }
  }
}
const tt = /* @__PURE__ */ new WeakMap();
function Ct(d, t) {
  return d && d.length < t.length && d.every((e, i) => e === t[i]) ? d.length : 0;
}
function xt(d, t) {
  const e = t && d.marks.get(t);
  if (e || (t = void 0), d.active !== t) {
    for (const i of d.active ? d.marks.get(d.active) ?? [] : []) i.classList.remove("is-active");
    for (const i of e ?? []) i.classList.add("is-active");
    d.active = t;
  }
  return e?.[0];
}
function Ft(d, t, e, i, s) {
  let r = e;
  for (; s < r; ) {
    const n = s + r >>> 1;
    t[n] + d[n].length <= i ? s = n + 1 : r = n;
  }
  return s;
}
function ee(d, t, e) {
  const i = d[0]?.ownerDocument;
  if (!i) return;
  const s = i.getSelection();
  if (!s?.rangeCount || s.isCollapsed) return;
  let r = !1;
  const n = (o, c) => {
    const l = (o.nodeType === 1 ? o : o.parentElement)?.closest("span:not(.markedContent)"), g = l ? d.indexOf(l) : -1;
    if (!l || !t?.has(g) && !e.has(g)) return () => [o, c];
    const f = i.createRange();
    f.selectNodeContents(l), f.setEnd(o, c);
    const p = f.toString().length;
    return r = !0, () => {
      const m = i.createTreeWalker(l, NodeFilter.SHOW_TEXT);
      let u = p;
      for (let w = m.nextNode(); w; w = m.nextNode()) {
        if (u <= w.length) return [w, u];
        u -= w.length;
      }
      return [l, l.childNodes.length];
    };
  };
  if (s.rangeCount === 1 && s.anchorNode && s.focusNode) {
    const o = n(s.anchorNode, s.anchorOffset), c = n(s.focusNode, s.focusOffset);
    return r ? () => s.setBaseAndExtent(...o(), ...c()) : void 0;
  }
  const a = Array.from({ length: s.rangeCount }, (o, c) => {
    const h = s.getRangeAt(c);
    return { start: n(h.startContainer, h.startOffset), end: n(h.endContainer, h.endOffset) };
  });
  if (r) return () => {
    s.removeAllRanges();
    for (const { start: o, end: c } of a) {
      const h = i.createRange();
      h.setStart(...o()), h.setEnd(...c()), s.addRange(h);
    }
  };
}
function Dt(d, t, e, i) {
  const s = tt.get(d);
  if (s?.matches === e) return xt(s, i);
  if (!e.length && !s) return;
  const r = Ct(s?.matches, e), n = r ? s : void 0, { textDivs: a, textContentItemsStr: o } = d, c = /* @__PURE__ */ new Set();
  let h = 0;
  for (let u = r; u < e.length; u++) {
    const w = e[u];
    h = Ft(o, t, a.length, w.start, h);
    for (let v = h; v < a.length && t[v] < w.end; v++)
      o[v].length && c.add(v);
  }
  const l = n ? void 0 : s?.markedRuns, g = ee(a, l, c);
  for (const u of l ?? [])
    c.has(u) || (a[u].textContent = o[u]);
  if (!e.length) {
    tt.delete(d), g?.();
    return;
  }
  const f = n?.marks ?? /* @__PURE__ */ new Map();
  let p = r;
  for (const u of c) {
    const w = a[u], v = o[u], b = w.ownerDocument, y = t[u], P = y + v.length;
    for (; p < e.length && e[p].end <= y; ) p++;
    const T = b.createDocumentFragment(), E = n?.markedRuns.has(u) ? w.lastChild : void 0;
    let k = E ? v.length - E.length : 0;
    for (let M = p; M < e.length && e[M].start < P; M++) {
      const R = e[M], S = Math.max(0, R.start - y), D = Math.min(v.length, R.end - y);
      if (D <= S) continue;
      T.append(b.createTextNode(v.slice(k, S)));
      const I = b.createElement("mark");
      I.className = "pdfv-search-match", I.textContent = v.slice(S, D), T.append(I);
      const B = f.get(R);
      B ? B.push(I) : f.set(R, [I]), k = D;
    }
    T.append(b.createTextNode(v.slice(k))), E ? E.replaceWith(T) : w.replaceChildren(T), n?.markedRuns.add(u);
  }
  g?.();
  const m = n ?? { matches: e, markedRuns: c, marks: f };
  return m.matches = e, n || tt.set(d, m), xt(m, i);
}
const q = "filens-pdf-search-match", j = "filens-pdf-search-active", ie = 512, K = /* @__PURE__ */ new WeakMap();
function lt(d) {
  const t = K.get(d);
  if (!t) return;
  K.delete(d);
  const { registry: e, normal: i, selected: s } = t;
  if (i.size + s.size === t.rangeCount) {
    e.get(q) === i && e.delete(q), e.get(j) === s && e.delete(j), i.clear(), s.clear();
    return;
  }
  for (const r of t.pieces.values()) for (const n of r)
    i.delete(n), s.delete(n);
}
function se(d, t, e, i) {
  let s = K.get(d);
  if (s?.matches !== e) {
    const { textDivs: a, textContentItemsStr: o } = d, c = Ct(s?.matches, e), h = a[0]?.ownerDocument.defaultView;
    if (!h) return;
    if (!s || !c) {
      if (lt(d), e.length < ie) return;
      const u = h.CSS?.highlights;
      if (!u || typeof h.Highlight != "function" || typeof h.StaticRange != "function" || !/\b(?:Headless)?Chrom(?:e|ium)\//.test(h.navigator.userAgent)) return;
      Dt(d, t, []);
      const w = u.get(q) ?? new h.Highlight(), v = u.get(j) ?? new h.Highlight();
      s = { matches: e, pieces: /* @__PURE__ */ new Map(), rangeCount: 0, registry: u, normal: w, selected: v };
    }
    const { registry: l, normal: g, selected: f, pieces: p } = s;
    let m = 0;
    for (let u = c; u < e.length; u++) {
      const w = e[u];
      m = Ft(o, t, a.length, w.start, m);
      for (let v = m; v < a.length && t[v] < w.end; v++) {
        const b = a[v].firstChild;
        if (!b || b.nodeType !== 3) continue;
        const y = Math.max(0, w.start - t[v]), P = Math.min(b.textContent.length, w.end - t[v]);
        if (P <= y) continue;
        const T = new h.StaticRange({ startContainer: b, startOffset: y, endContainer: b, endOffset: P }), E = p.get(w);
        E ? E.push(T) : p.set(w, [T]), g.add(T), s.rangeCount++;
      }
    }
    if (!s.rangeCount) return;
    l.has(q) || l.set(q, g), l.has(j) || l.set(j, f), s.matches = e, c || K.set(d, s);
  }
  const r = i && s.pieces.get(i);
  if (r || (i = void 0), s.active === i) return s;
  for (const a of s.active ? s.pieces.get(s.active) ?? [] : [])
    s.selected.delete(a), s.normal.add(a);
  for (const a of r || [])
    s.normal.delete(a), s.selected.add(a);
  s.active = i, s.range = void 0;
  const n = r && r[0];
  if (n) {
    const a = n.startContainer.ownerDocument.createRange();
    a.setStart(n.startContainer, n.startOffset), a.setEnd(n.endContainer, n.endOffset), s.range = a;
  }
  return s;
}
const It = 64 * 1024, ne = 1024 * 1024;
function ae(d, t, e, i) {
  const s = new d(t.size, null, !0), r = /* @__PURE__ */ new Set();
  let n = !1;
  const a = () => {
    n = !0, e.removeEventListener("abort", a);
    for (const l of r) l();
  }, o = (l, g) => {
    if (n) return;
    const f = l instanceof Error ? l : new Error(l instanceof DOMException ? l.message : String(l));
    if (g) {
      g(f);
      return;
    }
    a(), i(f);
  };
  function c(l, g) {
    if (!Number.isSafeInteger(l) || !Number.isSafeInteger(g) || l < 0 || g <= l || g > t.size)
      throw new Error("Invalid byte range for the selected PDF.");
  }
  function h(l, g, f, p) {
    const m = new FileReader(), u = () => (m.onload = m.onerror = null, r.delete(w)), w = () => {
      u() && (m.abort(), f());
    }, v = (b) => {
      u() && o(b, p);
    };
    r.add(w), m.onload = () => {
      !(m.result instanceof ArrayBuffer) || m.result.byteLength !== g - l ? v(new Error("Could not read the requested bytes from the selected PDF.")) : u() && f(m.result);
    }, m.onerror = () => v(m.error ?? new Error("Could not read the selected PDF."));
    try {
      m.readAsArrayBuffer(t.slice(l, g));
    } catch (b) {
      v(b);
    }
    return w;
  }
  return s.abort = a, s.requestDataRange = (l, g) => {
    if (!n)
      try {
        c(l, g), h(l, g, (f) => {
          if (f)
            try {
              s.onDataRange(l, new Uint8Array(f));
            } catch (p) {
              o(p);
            }
        });
      } catch (f) {
        o(f);
      }
  }, e.aborted ? a() : e.addEventListener("abort", a, { once: !0 }), Object.assign(s, {
    openBlobRange(l, g) {
      c(l, g);
      let f = l, p = !1, m;
      return {
        async read() {
          if (n || p || f === g) return { value: void 0, done: !0 };
          const u = Math.min(g, f + ne), w = await new Promise((v, b) => {
            m = h(f, u, v, b);
          }).finally(() => {
            m = void 0;
          });
          return n || p || !w ? { value: void 0, done: !0 } : (f = u, { value: w, done: !1 });
        },
        cancel() {
          p = !0, m?.();
        }
      };
    }
  });
}
async function re(d, t, e, i) {
  let s, r;
  const n = new Error("The local PDF worker stopped unexpectedly.");
  try {
    const a = await fetch(t, { signal: e });
    if (!a.ok) return;
    const o = await a.text();
    e.throwIfAborted();
    const c = s = new Worker(
      "data:text/javascript;charset=utf-8," + encodeURIComponent(o),
      { type: "module", name: "FiLens PDF" }
    );
    await L(new Promise((g, f) => {
      r = setTimeout(() => f(new Error("The local PDF worker did not start.")), 5e3), c.onmessage = ({ data: m }) => {
        m?.sourceName === "worker" && m?.action === "ready" && g();
      };
      const p = (m) => {
        m.preventDefault(), f(n);
      };
      c.onerror = p, c.onmessageerror = p;
    }), e), e.throwIfAborted();
    const h = d.create({ port: c }), l = (g) => {
      g.preventDefault(), i(n);
    };
    return c.onerror = l, c.onmessageerror = l, {
      worker: h,
      async close(g = Promise.resolve()) {
        c.onerror = c.onmessageerror = null;
        let f;
        try {
          await Promise.race([g, new Promise((p) => {
            f = setTimeout(p, 1e3);
          })]);
        } finally {
          clearTimeout(f), c.terminate(), h.destroy();
        }
      }
    };
  } catch {
    s && (s.onerror = s.onmessageerror = null, s.terminate()), e.throwIfAborted();
  } finally {
    clearTimeout(r), s && (s.onmessage = null);
  }
}
const oe = /* @__PURE__ */ new Map([
  ["FirstPage", () => 0],
  ["PrevPage", (d) => d - 1],
  ["NextPage", (d) => d + 1],
  ["LastPage", (d, t) => t - 1]
]);
function dt(d) {
  return d ? oe.get(d) : void 0;
}
class he {
  constructor(t, e) {
    this.root = t, this.translate = e, this.element.className = "pdfv-outline", this.element.dataset.previewControls = "", this.element.hidden = !0, this.panel.className = "pdfv-outline-panel", this.status.setAttribute("role", "status"), this.retry.type = "button", this.retry.hidden = !0, this.retry.addEventListener("click", () => {
      this.summary.focus(), this.load();
    }), this.panel.append(this.status, this.retry), this.element.append(this.summary, this.panel), this.element.addEventListener("toggle", () => {
      this.element.open ? (this.load(), this.resumeListReads(this.panel)) : this.cancelReads();
    }), this.element.addEventListener("keydown", (i) => {
      i.key === "Escape" && (i.preventDefault(), i.stopPropagation(), this.element.open = !1, this.cancelReads(), this.summary.focus());
    }), this.refreshTranslations();
  }
  element = document.createElement("details");
  summary = document.createElement("summary");
  panel = document.createElement("div");
  status = document.createElement("p");
  retry = document.createElement("button");
  seen = /* @__PURE__ */ new Set();
  listReads = /* @__PURE__ */ new Map();
  source;
  loading;
  navigating;
  loaded = !1;
  message = "";
  setSource(t) {
    this.cancelReads(), this.listReads.clear(), this.source = t, this.loaded = !1, this.seen.clear(), this.element.open = !1, this.element.hidden = !t, this.panel.replaceChildren(this.status, this.retry), this.setMessage("");
  }
  refreshTranslations() {
    this.summary.textContent = this.translate("Table of contents"), this.retry.textContent = this.translate("Retry"), this.status.textContent = this.message ? this.translate(this.message) : "";
    for (const t of this.panel.querySelectorAll("[data-outline-label]")) {
      const e = t.dataset.outlineLabel;
      t.hasAttribute("aria-expanded") ? t.setAttribute("aria-label", `${this.translate(e)} ${t.dataset.outlineTitle ?? ""}`.trim()) : t.textContent = this.translate(e);
    }
  }
  cancelNavigation() {
    this.navigating && (this.navigating.abort(), this.navigating = void 0, this.setMessage(""));
  }
  cancelReads() {
    this.loading?.abort(), this.loading = void 0, this.cancelListReads(this.panel), this.cancelNavigation(), this.panel.removeAttribute("aria-busy");
  }
  cancelListReads(t) {
    for (const [e, { controller: i }] of this.listReads) t.contains(e) && i.abort();
  }
  resumeListReads(t) {
    for (const [e, { controller: i, load: s }] of this.listReads)
      i.signal.aborted && t.contains(e) && s();
  }
  setMessage(t, e = !1) {
    this.message = t, this.status.textContent = t ? this.translate(t) : "", this.status.hidden = !t, this.retry.hidden = !e;
  }
  async load() {
    const t = this.source;
    if (!t || this.loaded || this.loading) return;
    const e = this.loading = new AbortController();
    this.setMessage("Loading document..."), this.panel.setAttribute("aria-busy", "true");
    try {
      const i = await t.read(e.signal);
      if (e.signal.aborted) return;
      if (!i?.items.length) this.setMessage("No table of contents");
      else {
        this.setMessage("");
        const s = document.createElement("ul");
        this.appendBatch(s, i), this.panel.append(s);
      }
      this.loaded = !0;
    } catch {
      e.signal.aborted || this.setMessage("Table of contents unavailable", !0);
    } finally {
      this.loading === e && (this.loading = void 0, this.panel.removeAttribute("aria-busy"));
    }
  }
  appendBatch(t, { items: e, next: i }) {
    this.appendItems(t, e), i && !this.seen.has(i) && this.appendRemoteItems(t, i);
  }
  appendItems(t, e, i = 0) {
    const s = Math.min(e.length, i + 100);
    for (const r of e.slice(i, s)) {
      if (r.ref) {
        if (this.seen.has(r.ref)) continue;
        this.seen.add(r.ref);
      }
      const n = document.createElement("li"), a = document.createElement("div"), o = this.source?.openAttachment ? r.attachment : void 0, c = r.dest != null || dt(r.action), h = document.createElement(c || o ? "button" : Wt(r.url) ? "a" : "span");
      h.textContent = r.title || this.translate("Untitled"), r.title || (h.dataset.outlineLabel = "Untitled"), r.bold && (h.style.fontWeight = "bold"), r.italic && (h.style.fontStyle = "italic"), h instanceof HTMLButtonElement ? (h.type = "button", h.addEventListener("click", () => {
        o ? this.source?.openAttachment?.(o, h) : this.navigate(r);
      })) : h instanceof HTMLAnchorElement && (h.href = r.url, h.rel = "noopener noreferrer", h.target = "_blank");
      const l = r.child && !this.seen.has(r.child) ? r.child : void 0;
      if (l || r.items?.length) {
        const g = document.createElement("button"), f = document.createElement("ul");
        let p;
        g.type = "button", g.className = "pdfv-outline-expand", g.textContent = "›", g.dataset.outlineTitle = r.title;
        const m = (u) => {
          g.setAttribute("aria-expanded", String(u)), g.dataset.outlineLabel = u ? "Collapse" : "Expand", g.setAttribute("aria-label", `${this.translate(g.dataset.outlineLabel)} ${r.title}`.trim()), f.hidden = !u, u ? (f.childElementCount || (l ? p ??= this.appendRemoteItems(f, l) : this.appendItems(f, r.items)), p?.(), this.resumeListReads(f)) : this.cancelListReads(f);
        };
        m(!1), g.addEventListener("click", () => m(f.hidden)), a.append(g), n.append(a, f);
      } else n.append(a);
      a.append(h), t.append(n);
    }
    if (s < e.length) {
      const { row: r, more: n } = this.appendMoreButton(t);
      n.addEventListener("click", () => {
        const a = r.previousElementSibling;
        r.remove(), this.appendItems(t, e, s), a?.nextElementSibling?.querySelector("button, a")?.focus();
      }, { once: !0 });
    }
  }
  appendMoreButton(t) {
    const e = document.createElement("li"), i = document.createElement("button");
    return i.type = "button", i.dataset.outlineLabel = "Show more", i.textContent = this.translate("Show more"), e.append(i), t.append(e), { row: e, more: i };
  }
  appendRemoteItems(t, e) {
    const { row: i, more: s } = this.appendMoreButton(t), r = (a) => {
      s.dataset.outlineLabel = a, s.textContent = this.translate(a);
    }, n = async () => {
      const a = this.source;
      if (!a || !this.element.open || i.parentElement !== t || !this.panel.contains(t) || t.closest("ul[hidden]") || this.listReads.get(t)?.controller.signal.aborted === !1) return;
      if (this.seen.has(e)) {
        this.listReads.delete(t), t.removeAttribute("aria-busy"), i.remove();
        return;
      }
      const o = new AbortController();
      this.listReads.set(t, { controller: o, load: n }), t.setAttribute("aria-busy", "true"), r("Loading document...");
      try {
        const c = await a.read(o.signal, e);
        if (o.signal.aborted) return;
        const h = i.previousElementSibling, l = s === s.ownerDocument.activeElement;
        i.remove(), c && this.appendBatch(t, c), l && (h ? h.nextElementSibling : t.firstElementChild)?.querySelector("button, a")?.focus();
      } catch {
        o.signal.aborted || r("Retry");
      } finally {
        this.listReads.get(t)?.controller === o && (t.removeAttribute("aria-busy"), o.signal.aborted ? r("Show more") : this.listReads.delete(t));
      }
    };
    return s.addEventListener("click", () => {
      n();
    }), n;
  }
  async navigate(t) {
    const e = this.source;
    if (!e) return;
    this.cancelNavigation();
    const i = this.navigating = new AbortController();
    this.setMessage("Loading document...");
    try {
      const s = await e.navigate(t, i.signal);
      if (i.signal.aborted) return;
      s ? (this.setMessage(""), this.element.open = !1, this.root.focus({ preventScroll: !0 })) : this.setMessage("Bookmark unavailable");
    } catch {
      i.signal.aborted || this.setMessage("Bookmark unavailable");
    } finally {
      this.navigating === i && (this.navigating = void 0);
    }
  }
}
function Wt(d) {
  return typeof d == "string" && /^(?:https?:|mailto:|tel:)/i.test(d);
}
function ce(d, t) {
  const e = d.quadPoints, i = [];
  for (let s = 0, r = e?.length ?? 8; s + 7 < r; s += 8) {
    const n = e ? [e[s], e[s + 5], e[s + 2], e[s + 1]] : d.rect;
    if (n?.length !== 4 || !n.every(Number.isFinite)) continue;
    const [a, o, c, h] = t.convertToViewportRectangle(n), l = [
      Math.max(0, Math.min(a, c)),
      Math.max(0, Math.min(o, h)),
      Math.min(t.width, Math.max(a, c)),
      Math.min(t.height, Math.max(o, h))
    ];
    l[2] > l[0] && l[3] > l[1] && i.push(l);
  }
  return i;
}
function Pt(d, t, e) {
  const [i, s, r, n] = t, a = e[2] - e[0], o = e[3] - e[1];
  Object.assign(d.style, {
    left: `${(i - e[0]) / a * 100}%`,
    top: `${(s - e[1]) / o * 100}%`,
    width: `${(r - i) / a * 100}%`,
    height: `${(n - s) / o * 100}%`
  });
}
function le(d, t, e, i, s, r = "Open attachment") {
  const n = d.getViewport({ scale: 1 }), a = [0, 0, n.width, n.height], o = document.createElement("div");
  o.className = "pdfv-page-links";
  for (const c of t) {
    const h = Wt(c.url) ? c.url : void 0, l = typeof c.dest == "string" || Array.isArray(c.dest) ? c.dest : void 0, g = s ? c.attachment : void 0;
    if (!h && !l && !g && !dt(c.action)) continue;
    const f = ce(c, n);
    if (!f.length) continue;
    const p = h ? document.createElement("a") : document.createElement("button"), m = c.label?.trim() || g?.label || h || (typeof l == "string" ? l : "");
    p.setAttribute("aria-label", m || (g ? r : i)), p instanceof HTMLAnchorElement ? (p.href = h, p.target = "_blank", p.rel = "noopener noreferrer") : (p.type = "button", m || (p.dataset.pdfLinkLabel = g ? "Open attachment" : "Go to destination"), g && c.attachmentIcon && (p.dataset.pdfAttachmentIcon = c.attachmentIcon, c.attachmentOpacity !== void 0 && p.style.setProperty("--pdf-attachment-opacity", String(c.attachmentOpacity))), p.addEventListener("click", () => {
      g ? s(g, p) : e(c);
    }));
    const u = f.reduce(([w, v, b, y], P) => [
      Math.min(w, P[0]),
      Math.min(v, P[1]),
      Math.max(b, P[2]),
      Math.max(y, P[3])
    ], f[0]);
    Pt(p, u, a);
    for (const w of f) {
      const v = document.createElement("span");
      v.setAttribute("aria-hidden", "true"), Pt(v, w, u), p.append(v);
    }
    o.append(p);
  }
  return o;
}
const de = [
  {
    extensions: ["pdf"],
    family: "paged",
    driverId: "pdf",
    targetFormat: "pdf",
    contentTypes: ["application/pdf"]
  }
];
function ke(d = Nt()) {
  return [
    ...de,
    ...d.filter((t) => !t.extensions.includes("pdf"))
  ];
}
const St = 2, Tt = 2, fe = 4, kt = 250, At = 2304 * 1024, ge = 32 * 1024, ue = 100001, Et = 64, Lt = 96, pe = new TextEncoder(), Mt = new TextDecoder("utf-8", { ignoreBOM: !0 });
class me {
  constructor(t, e = {}) {
    this.host = t, this.options = e, this.containerContext = e.containerContext ?? Ot(), this.root = document.createElement("div"), this.root.className = "pdfv-preview", this.root.tabIndex = 0, this.container = document.createElement("div"), this.container.className = "pdfv-container", this.container.append(this.root), this.host.replaceChildren(this.container), this.virtual = e.virtual !== !1, this.virtual && this.root.classList.add("pdfv-virtual"), this.pageTrack.className = "pdfv-page-track", this.root.addEventListener("scroll", this.scheduleRender, { passive: !0 }), typeof ResizeObserver < "u" && (this.resizeObserver = new ResizeObserver(() => {
      this.layout && (this.resizeFrame ??= requestAnimationFrame(() => {
        this.resizeFrame = void 0, (this.viewportWidth !== this.root.clientWidth || this.viewportHeight !== this.root.clientHeight) && this.relayout();
      }));
    }), this.resizeObserver.observe(this.root)), this.state = {
      loading: !1,
      error: null,
      family: "paged",
      warnings: [],
      capabilities: {
        paged: !0,
        zoom: !0,
        fit: !0,
        print: !this.virtual,
        download: !0,
        fullscreen: !0,
        search: !0
      },
      pageIndex: 0,
      pageCount: 0,
      scale: e.initialScale ?? 1,
      fit: e.fit ?? "contain"
    }, this.findControls = new Vt(this.root, {
      state: () => this.state.search,
      find: (i) => this.find(i),
      reset: (i) => this.resetSearch(i),
      next: (i) => this.findNext(i),
      translate: (i) => this.options.translate?.(i) ?? i
    }), this.findControls.element.classList.add("pdfv-search-controls"), this.container.append(this.findControls.element), this.virtual && (this.outline = new he(this.root, (i) => this.options.translate?.(i) ?? i), this.container.append(this.outline.element));
  }
  listeners = {
    loading: /* @__PURE__ */ new Set(),
    rendered: /* @__PURE__ */ new Set(),
    error: /* @__PURE__ */ new Set(),
    statechange: /* @__PURE__ */ new Set(),
    warnings: /* @__PURE__ */ new Set()
  };
  root;
  pageTrack = document.createElement("div");
  container;
  findControls;
  outline;
  bookmarkTarget;
  linkNavigation;
  searchGeneration = 0;
  searchController;
  searchFrame;
  refreshVisibleSearch;
  searchNavigated = !1;
  matches = [];
  pageMatches = /* @__PURE__ */ new Map();
  searchPageText = /* @__PURE__ */ new Map();
  searchTextCacheAllowed = !1;
  searchTextBytes = 0;
  document = null;
  loadingTask = null;
  localWorker;
  loadController;
  pageSlots = /* @__PURE__ */ new Map();
  visibleTextPages;
  layout;
  pageTargetScrollTop;
  loadGeneration = 0;
  renderGeneration = 0;
  rendering = null;
  refreshPaintWindow;
  renderAgain = !1;
  animationFrame = null;
  resizeObserver;
  resizeFrame;
  removeAbortListener;
  viewportWidth = 0;
  viewportHeight = 0;
  positionedScrollRatio = 1;
  positionedScrollLeft = 0;
  positionedScrollWidth = 0;
  contentKey;
  sensitive = !1;
  cancelRangeReads = !1;
  attachmentIndexStreaming = !1;
  openAttachment;
  pageLookup;
  virtual;
  unbindTouch = () => {
  };
  containerContext;
  state;
  pdfjs;
  fonts = /* @__PURE__ */ new Map();
  refreshTranslations() {
    this.findControls.refreshTranslations(), this.outline?.refreshTranslations();
    for (const t of this.pageSlots.values()) {
      this.labelPageRetry(t);
      for (const e of t.linkLayer?.querySelectorAll("[data-pdf-link-label]") ?? []) {
        const i = e.dataset.pdfLinkLabel;
        e.setAttribute("aria-label", this.options.translate?.(i) ?? i);
      }
    }
  }
  reportSearch(t = !0) {
    this.findControls.update(), t && this.emit("statechange", this.getState());
  }
  cancelSearchFrame() {
    this.searchFrame !== void 0 && cancelAnimationFrame(this.searchFrame), this.searchFrame = void 0;
  }
  resetSearch(t = "", e = !0) {
    this.findControls.cancelPending(), this.cancelSearchFrame();
    const i = ++this.searchGeneration;
    this.refreshVisibleSearch = void 0, this.searchController?.abort(), this.searchController = void 0, this.matches = [], this.searchNavigated = !1, this.pageMatches.clear(), this.state.search = { query: t, searching: !1, total: 0, activeIndex: -1, pagesScanned: 0, pageCount: this.document?.numPages ?? 0, truncated: !1 };
    for (const s of this.pageSlots.values()) this.highlightPage(s);
    return this.reportSearch(e), i;
  }
  async find(t) {
    this.findControls.setQuery(t);
    const e = this.resetSearch(t), i = this.document;
    if (e !== this.searchGeneration || !i || !t.trim()) return;
    const s = new AbortController();
    this.searchController = s;
    const r = this.state.search, n = () => e === this.searchGeneration && i === this.document;
    if (r.searching = !0, this.reportSearch(), !n()) return;
    const a = Qt(t), o = /* @__PURE__ */ new Set(), c = /* @__PURE__ */ new Map();
    s.signal.addEventListener("abort", () => {
      for (const x of c.values()) x.controller.abort();
    }, { once: !0 });
    const h = /* @__PURE__ */ new Map();
    let l = 0, g = 1 / 0, f = -1, p = !1, m = !1;
    const u = () => n() && !s.signal.aborted, w = () => {
      if (l < g) return;
      let x = !1;
      for (const [A, { controller: C }] of c)
        A < g ? x = !0 : C.signal.aborted || (A === g && r.pagesScanned++, C.abort());
      x || s.abort();
    }, v = () => {
      this.searchFrame ??= requestAnimationFrame(() => {
        this.searchFrame = void 0;
        for (const [x, A] of h) {
          if (!u()) break;
          x <= g && b(x, A, !1);
        }
        h.clear(), n() && this.reportSearch();
      });
    }, b = (x, A, C = !0) => {
      const z = this.searchMatchOffset(x), H = X - z, F = this.pageMatches.get(x)?.length ?? 0;
      C && r.pagesScanned++, A.length > H && (g = Math.min(g, x));
      const N = z + F, O = this.mergeSearchMatches(A.slice(F, H), N, N === 0 && !this.searchNavigated);
      u() && (g = Math.min(g, O), r.truncated = g < 1 / 0, w(), C && v());
    }, y = (x) => {
      const A = c.get(x);
      return A?.independent && !A.controller.signal.aborted ? A : void 0;
    }, P = (x) => x < g && !o.has(x) && (x >= l || y(x)), T = async () => {
      if (u() && (m = !0, !p)) {
        p = !0;
        try {
          for (; m; ) {
            m = !1;
            for (const { index: x, runs: A, offsets: C, length: z } of this.visibleSearchText()) {
              if (!u()) return;
              if (!P(x)) continue;
              const H = X - this.searchMatchOffset(x) + 1;
              let F;
              try {
                F = await bt(
                  A,
                  C,
                  z,
                  a(x, H),
                  H,
                  s.signal
                );
              } catch {
              }
              if (!u()) return;
              if (!F || !P(x) || !this.visibleTextPages?.has(x)) continue;
              o.add(x);
              const N = y(x);
              N && (c.delete(x), h.delete(x), N.controller.abort()), b(x, F);
            }
          }
        } finally {
          p = !1;
        }
      }
    };
    this.refreshVisibleSearch = () => {
      T();
    }, await T();
    let E = performance.now() + 16, k = 0, M, R, S;
    const D = new Promise((x, A) => {
      R = x, S = A;
    }), I = () => this.cancelRangeReads && u() && l < Math.min(i.numPages, g) && c.size >= Tt && c.size === k && k < fe, B = () => {
      if (M = void 0, !I()) return;
      const A = Math.max(...Array.from(c.values(), (C) => C.progressAt)) + kt - performance.now();
      A > 0 ? M = setTimeout(B, A) : ft();
    };
    function ft() {
      k++, zt().then(() => {
        --k === 0 && R();
      }, S);
    }
    const zt = async () => {
      for (; u() && l < i.numPages && l < g; ) {
        const x = l++;
        if (o.delete(x)) continue;
        const A = X - this.searchMatchOffset(x) + 1, C = this.searchPageText.get(x);
        let z = [];
        if (C !== void 0)
          z = a(x, A)(typeof C == "string" ? C : Mt.decode(C), !0);
        else {
          const F = { controller: new AbortController(), progressAt: performance.now() }, N = F.controller.signal;
          c.set(x, F), M === void 0 && I() && (M = setTimeout(B, kt));
          try {
            z = await this.readSearchMatches(i, a, x, A, F, (O) => {
              F.progressAt = performance.now();
              const Ht = h.get(x)?.length ?? this.pageMatches.get(x)?.length ?? 0;
              !u() || N.aborted || O.length <= Ht || (h.set(x, O), v());
            });
          } catch (O) {
            u() && !N.aborted && x > f && (f = x, r.error = `PDF page ${x + 1}: ${O instanceof Error ? O.message : String(O)}`);
          } finally {
            c.delete(x);
          }
          if (N.aborted) {
            if (o.delete(x)) continue;
            return;
          }
        }
        if (!u()) return;
        const H = h.get(x);
        h.delete(x), b(x, H && H.length > z.length ? H : z), performance.now() >= E && (E = performance.now() + 16, await new Promise((F) => setTimeout(F, 0)));
      }
      u() && w();
    };
    try {
      for (let x = 0; x < Tt; x++) ft();
      await D;
    } finally {
      M !== void 0 && clearTimeout(M), s.abort(), n() && (this.refreshVisibleSearch = void 0, this.searchController = void 0, r.searching = !1, this.cancelSearchFrame(), this.reportSearch());
    }
  }
  visibleSearchText() {
    const t = [];
    for (const e of [...this.visibleTextPages ?? []].sort((i, s) => i - s)) {
      const i = this.pageSlots.get(e);
      !i?.textLayer || !i.textOffsets || i.textLength === void 0 || t.push({ index: e, runs: i.textLayer.textContentItemsStr, offsets: i.textOffsets, length: i.textLength });
    }
    return t;
  }
  searchMatchOffset(t) {
    let e = 0, i = this.matches.length;
    for (; e < i; ) {
      const s = e + i >>> 1;
      this.matches[s].pageIndex < t ? e = s + 1 : i = s;
    }
    return e;
  }
  mergeSearchMatches(t, e, i) {
    if (!t.length) return 1 / 0;
    const s = this.state.search, r = s.activeIndex, n = X - t.length;
    let a = 1 / 0;
    for (; this.matches.length > n; ) {
      const l = a = this.matches.at(-1).pageIndex, g = this.pageMatches.get(l), f = Math.min(g.length, this.matches.length - n);
      f === g.length ? this.pageMatches.delete(l) : this.pageMatches.set(l, g.slice(0, -f)), this.matches.length -= f;
    }
    const o = t[0].pageIndex;
    this.matches.splice(e, 0, ...t);
    const c = this.pageMatches.get(o);
    this.pageMatches.set(o, c ? c.concat(t) : t), s.total = this.matches.length;
    const h = i ? 0 : r + (e <= r ? t.length : 0);
    if (i || h < 0 || h >= s.total)
      this.selectSearchMatch(Math.max(0, Math.min(h, s.total - 1)));
    else {
      s.activeIndex = h;
      for (const l of this.pageSlots.values())
        (l.index === o || l.index >= a) && this.highlightPage(l, !1);
    }
    return a;
  }
  async readSearchMatches(t, e, i, s, r, n) {
    const a = r.controller.signal, o = this.pageSlots.get(i);
    if (o?.textLength === 0) return [];
    const c = o?.textProgress, h = c?.offsets ?? o?.textOffsets, l = c?.length ?? o?.textLength;
    if (l !== void 0 && o?.textLayer && h) {
      const b = await bt(
        o.textLayer.textContentItemsStr,
        h,
        l,
        e(i, s),
        s,
        a,
        c,
        n
      );
      if (b) return b;
    }
    r.independent = !0;
    const g = e(i, s);
    a.throwIfAborted();
    let f = we(t, this.pdfjs, i);
    if (!f) {
      const b = await L(t.getPage(i + 1), a);
      a.throwIfAborted(), f = b.streamTextContent();
    }
    const p = this.pdfjs?.AbortException ?? Error, m = f.getReader(), u = () => {
      m.cancel(new p("PDF search cancelled.")).catch(() => {
      });
    };
    a.addEventListener("abort", u, { once: !0 });
    const w = Math.min(
      ge,
      At - this.searchTextBytes - Et
    );
    let v = this.searchTextCacheAllowed && w >= 0 ? "" : void 0;
    try {
      for (; ; ) {
        const { value: b, done: y } = await m.read();
        if (a.throwIfAborted(), y)
          return v !== void 0 && this.cacheSearchText(i, v), g("", !0);
        const P = Q(b.items);
        v !== void 0 && (v = v.length + P.length <= w ? v + P : void 0);
        const T = g(P);
        if (T.length === s)
          return m.cancel(new p("PDF search result limit reached.")).catch(() => {
          }), T;
        n(T);
      }
    } finally {
      a.removeEventListener("abort", u), m.releaseLock();
    }
  }
  cacheSearchText(t, e) {
    let i = e, s = e.length * 2;
    if (e.length > Lt) {
      const r = pe.encode(e), n = r.byteLength + Lt;
      n < s && Mt.decode(r) === e && (i = r, s = n);
    }
    s += Et, !(this.searchTextBytes + s > At) && (this.searchPageText.set(t, i), this.searchTextBytes += s);
  }
  findNext(t = !1) {
    const e = this.state.search;
    !e || !this.matches.length || (this.searchNavigated = !0, this.selectSearchMatch((e.activeIndex + (t ? -1 : 1) + this.matches.length) % this.matches.length), this.reportSearch());
  }
  selectSearchMatch(t) {
    this.state.search.activeIndex = t;
    const e = this.matches[t].pageIndex;
    this.outline?.cancelNavigation(), this.cancelLinkNavigation(), this.pageSlots.get(e)?.textLength !== void 0 && (this.virtual ? this.visibleTextPages?.has(e) : e === this.state.pageIndex) ? (this.bookmarkTarget = void 0, this.state.pageIndex = e, this.pageTargetScrollTop = this.root.scrollTop) : this.movePage(e);
    for (const i of this.pageSlots.values()) this.highlightPage(i);
  }
  highlightPage(t, e = !0) {
    if (!t.textLayer) return;
    const i = t.textProgress, s = t.textOffsets ?? (i?.state !== "unavailable" && i?.offsets.length === t.textLayer.textDivs.length ? i.offsets : void 0);
    if (!s) return;
    let r = this.pageMatches.get(t.index) ?? [];
    if (!t.textOffsets && i) {
      let c = r.length;
      for (; c && r[c - 1].end > i.length; ) c--;
      c !== r.length && (r = r.slice(0, c));
    }
    const n = this.matches[this.state.search?.activeIndex ?? -1], a = se(t.textLayer, s, r, n), o = a ? a.range : Dt(t.textLayer, s, r, n);
    if (o && e) {
      const c = this.hasPageTarget();
      if (c && (t.index !== this.state.pageIndex || this.bookmarkTarget?.index === t.index)) return;
      const h = this.root.getBoundingClientRect(), l = o.getBoundingClientRect(), g = h.top + this.root.clientTop, f = h.left + this.root.clientLeft, { clientWidth: p, clientHeight: m } = this.root;
      if (l.top < g || l.bottom > g + m) {
        const u = l.top - g - Math.max(0, (m - l.height) / 2);
        this.scrollToTop(this.root.scrollTop + u / (this.virtual ? this.scrollRatio() : 1), c);
      }
      (l.left < f || l.right > f + p) && (this.root.scrollLeft += l.left - f - Math.max(0, (p - l.width) / 2));
    }
  }
  async hasAttachments() {
    const t = this.document;
    if (!t) return !1;
    const e = t._transport?.messageHandler, i = await L(
      e ? e.sendWithPromise("GetAttachments", { filens: "has" }) : t.getAttachments(),
      this.loadController?.signal
    );
    return t !== this.document ? !1 : (this.attachmentIndexStreaming = typeof i == "boolean" && typeof e?.sendWithStream == "function", typeof i == "boolean" ? i : !!(i && Object.keys(i).length));
  }
  readAttachmentBytes(t, e, i, s) {
    return _t(async () => {
      const r = Math.min(
        U.maxEntryBytes,
        U.maxExpandedBytes - this.containerContext.budget.expandedBytes
      ), n = await t(r);
      if (!n) throw new Error("Could not read the embedded PDF attachment.");
      return n;
    }, e, this.containerContext, i, s ? at : void 0);
  }
  async getAttachments(t) {
    const e = this.document;
    if (!e) return [];
    const i = this.loadController?.signal, s = e._transport?.messageHandler, r = { filens: "list", limit: U.maxEntries }, n = s && t && this.attachmentIndexStreaming ? await nt(s, r, i, t) : await L(s ? s.sendWithPromise("GetAttachments", r) : e.getAttachments(), t ?? i);
    if (e !== this.document || !n) return [];
    const a = Array.isArray(n.entries), o = a ? n.entries : Array.isArray(n) ? n : Object.entries(n).map(([h, l]) => ({ ...l, id: h }));
    if (!o.length) return [];
    if (o.length > U.maxEntries) throw new Error("PDF contains too many attachments.");
    const c = this.sensitive || !await L(ot(e), t ?? i);
    return e !== this.document ? [] : o.map(({ id: h, filename: l, content: g }) => {
      const f = Z(l), p = g?.byteLength, m = async (u) => {
        if (e !== this.document) throw new DOMException("PDF preview closed.", "AbortError");
        const w = c ? at : void 0, v = await this.readAttachmentBytes(async (b) => {
          if (g) return c ? new Uint8Array(g) : g;
          const y = { filens: "read", id: h, limit: b, cancelRanges: this.cancelRangeReads };
          return a && s ? await nt(s, y, i, u, w) : Array.isArray(n) && s ? await L(s.sendWithPromise("GetAttachments", y), i, w) : null;
        }, p, u ?? i, c);
        return ut(v, { name: f, size: v.byteLength }, c);
      };
      return {
        id: h,
        name: f,
        size: p,
        readRaw: m,
        read: async (u) => {
          const w = await m(u);
          return gt(w.source, w.name, c);
        }
      };
    });
  }
  openLinkedAttachment(t, e) {
    const i = this.document, s = i?._transport?.messageHandler;
    if (!i || !s?.sendWithStream || !this.openAttachment) return;
    this.cancelLinkNavigation(), this.outline?.cancelNavigation();
    const r = this.loadController?.signal, n = Z(t.label), a = async (o) => {
      if (i !== this.document) throw new DOMException("PDF preview closed.", "AbortError");
      const c = this.sensitive || !await L(ot(i), o ?? r);
      let h = n;
      const l = await this.readAttachmentBytes(async (g) => {
        const f = await nt(
          s,
          { filens: "read", id: t.label, key: t.key, target: t.target, limit: g, cancelRanges: this.cancelRangeReads },
          r,
          o,
          c ? (p) => at(p?.bytes) : void 0
        );
        return f && (h = Z(f.filename)), f?.bytes;
      }, void 0, o ?? r, c);
      return ut(l, { name: h, size: l.byteLength, pdfDestination: t.destination }, c);
    };
    this.openAttachment({
      id: t.key ?? JSON.stringify(t.target),
      name: n,
      readRaw: a,
      read: async (o) => {
        const c = await a(o);
        return {
          ...await gt(c.source, c.name, c.sensitive),
          pdfDestination: c.pdfDestination
        };
      }
    }, e);
  }
  async load(t, e) {
    const i = e.signal, s = ++this.loadGeneration;
    this.removeAbortListener?.();
    const r = this.releaseDocument(), n = new AbortController();
    this.loadController = n, this.state = {
      ...this.state,
      loading: !0,
      error: null,
      title: e.descriptor.name,
      warnings: [],
      pageIndex: 0,
      pageCount: 0
    }, this.emit("loading", this.state), this.emit("statechange", this.state);
    const a = () => {
      s === this.loadGeneration && (this.loadGeneration++, this.releaseDocument().catch(() => {
      }), this.state.loading = !1, this.state.pageIndex = this.state.pageCount = 0);
    };
    i?.addEventListener("abort", a, { once: !0 }), this.removeAbortListener = () => i?.removeEventListener("abort", a);
    let o;
    const c = (h) => {
      s === this.loadGeneration && (o = h, this.state.loading ? n.abort() : this.failLoad(h));
    };
    try {
      if (await L(r, n.signal), i?.aborted) throw $();
      if (s !== this.loadGeneration) return;
      const [h, l, { default: g }] = await L(Promise.all([
        Pe(t, this.virtual),
        import("./pdf-display-Dbd4VfpU.js"),
        import("./pdf.worker.min-DmO9Xdfo.js")
      ]), n.signal);
      if (i?.aborted) throw $();
      if (s !== this.loadGeneration) return;
      this.sensitive = !!(e.descriptor.sensitive || e.descriptor.password !== void 0);
      const f = this.virtual && !this.sensitive && !(h instanceof Blob) ? await L(Ut(h), n.signal) : void 0;
      if (i?.aborted) throw $();
      if (s !== this.loadGeneration) return;
      const p = g, m = typeof p == "function" ? p() : p;
      if (l.GlobalWorkerOptions.workerSrc = m, typeof location < "u" && ["file:", "vscode-webview:"].includes(location.protocol)) {
        const S = await re(l.PDFWorker, m, n.signal, c);
        if (n.signal.aborted || s !== this.loadGeneration) {
          await S?.close(), n.signal.throwIfAborted();
          return;
        }
        if (this.localWorker = S, S || await L(import(
          /* @vite-ignore */
          m
        ), n.signal), i?.aborted) throw $();
        if (s !== this.loadGeneration) return;
      }
      const u = h instanceof Blob ? ae(l.PDFDataRangeTransport, h, n.signal, c) : void 0, w = typeof h == "string" ? { url: h } : u ? { range: u, rangeChunkSize: It } : { data: h }, v = this.virtual && typeof h == "string" && /^https?:$/.test(new URL(h, window.location.href).protocol), b = u || v, y = l.getDocument({
        ...w,
        ...this.localWorker ? { worker: this.localWorker.worker } : {},
        // PDF.js only stops background downloads when both options are set.
        ...b ? { disableStream: !0, disableAutoFetch: !0 } : {},
        // Font provenance below depends on PDF.js having no standardFontDataUrl
        // or other external source of outline font bytes.
        password: e.descriptor.password
      });
      this.loadingTask = y;
      const P = await L(y.promise, n.signal);
      if (s !== this.loadGeneration) return;
      const T = P._transport?.messageHandler;
      this.cancelRangeReads = v || !!u, this.virtual && T?.sendWithStream && (this.cancelRangeReads && ye(T), this.pageLookup = be(P, l)), this.document = P, this.pdfjs = l, this.openAttachment = e.openAttachment, this.state.pageCount = P.numPages, this.root.setAttribute("role", "document"), this.root.setAttribute("aria-label", e.descriptor.name ?? "PDF preview"), this.root.replaceChildren();
      const [E, k] = await L(Promise.all([
        P.getPage(1),
        !this.sensitive && ot(P, !!f)
      ]), n.signal);
      if (s !== this.loadGeneration) return;
      this.contentKey = k ? f : void 0, this.searchTextCacheAllowed = k;
      const M = E.getViewport({ scale: 1 });
      if (this.layout = new Kt(P.numPages, M), this.virtual && this.root.append(this.pageTrack), this.mountPage(0).page = E, !this.virtual) for (let S = 1; S < P.numPages; S++) this.mountPage(S);
      this.scrollToTop(0, this.virtual), this.layoutPages();
      const R = e.descriptor.pdfDestination;
      if (R) {
        let S = !1;
        try {
          S = await this.navigateDestination(P, R.destination, n.signal, R.destKey);
        } catch {
          n.signal.throwIfAborted();
        }
        if (s !== this.loadGeneration) return;
        S || this.warn(this.options.translate?.("Link destination unavailable") ?? "Link destination unavailable");
      }
      if (await L(this.renderVisiblePages(this.virtual), n.signal), s !== this.loadGeneration) return;
      this.state.loading = !1, this.state.error = null, this.outline?.setSource({
        read: (S, D) => st(P, S, { outlineStart: D }) ?? L(P.getOutline(), S).then((I) => ({ items: I ?? [] })),
        navigate: (S, D) => (this.cancelLinkNavigation(), this.navigatePdfTarget(P, S, D)),
        openAttachment: this.openAttachment ? (S, D) => this.openLinkedAttachment(S, D) : void 0
      }), this.unbindTouch = Bt(this.root, {
        getScale: () => this.state.scale,
        setScale: (S) => this.setScale(S),
        enabled: () => !this.state.loading && !!this.document,
        minScale: this.options.minScale,
        maxScale: this.options.maxScale,
        signal: i
      }), this.emit("rendered", this.state), this.emit("statechange", this.state), this.virtual && this.scheduleRender();
    } catch (h) {
      if (i?.aborted)
        throw a(), $();
      if (s !== this.loadGeneration) return;
      const l = o ?? (h?.name === "PasswordException" ? new Gt(h.code === 2 ? "password_invalid" : "password_required") : h instanceof Error ? h : new Error(String(h)));
      throw this.failLoad(l), l;
    }
  }
  failLoad(t) {
    this.loadGeneration++, this.releaseDocument().catch(() => {
    }), this.state.loading = !1, this.state.pageIndex = this.state.pageCount = 0, this.state.error = t.message, this.emit("error", t), this.emit("statechange", this.state);
  }
  destroy() {
    this.findControls.destroy(), this.unbindTouch(), this.loadGeneration += 1, this.removeAbortListener?.(), this.root.removeEventListener("scroll", this.scheduleRender), this.resizeObserver?.disconnect(), this.releaseDocument().catch(() => {
    }), this.container.parentElement === this.host && this.host.replaceChildren();
  }
  getState() {
    return { ...this.state, search: this.state.search ? { ...this.state.search } : void 0, fonts: this.state.fonts?.map((t) => ({ ...t, classification: t.classification ? { ...t.classification } : void 0 })), warnings: this.state.warnings.slice(), capabilities: { ...this.state.capabilities } };
  }
  goToPage(t) {
    this.outline?.cancelNavigation(), this.cancelLinkNavigation(), this.movePage(t);
  }
  movePage(t, e) {
    if (!Number.isFinite(t) || !this.layout?.count) return;
    const i = Math.max(0, Math.min(this.layout.count - 1, Math.trunc(t)));
    if (this.bookmarkTarget = e, this.state.pageIndex = i, this.virtual) {
      const s = this.scrollRatio();
      this.scrollToTop(this.layout.offset(i) / s, !0), s > 1 && this.positionPageWindow();
      const r = this.pageSlots.get(i);
      r?.canvas && this.positionBookmark(r);
    } else this.root.scrollTop = this.pageSlots.get(i).element.offsetTop;
    this.emit("statechange", this.getState()), this.scheduleRender();
  }
  async navigateDestination(t, e, i, s) {
    const r = st(t, i, { destination: e, destKey: s });
    let n;
    if (r)
      n = await r, n && (n.index = (Y(t, this.pdfjs)?.getPageNumber(n.index + 1) ?? n.index + 1) - 1);
    else {
      const a = typeof e == "string" ? await L(t.getDestination(e), i) : e;
      if (!a) return !1;
      const o = a[0];
      n = { index: typeof o == "number" ? o : await L(t.getPageIndex(o), i), dest: a };
    }
    return i.aborted || t !== this.document || !n || !Number.isInteger(n.index) || n.index < 0 || n.index >= t.numPages ? !1 : (this.movePage(n.index, n), !0);
  }
  async navigatePdfTarget(t, { dest: e, destKey: i, action: s }, r) {
    if (typeof e == "string" || Array.isArray(e)) return this.navigateDestination(t, e, r, i);
    const n = dt(s);
    if (!n || r.aborted || t !== this.document) return !1;
    const { pageIndex: a, pageCount: o } = this.state, c = n(a, o);
    return c >= 0 && c < o && this.movePage(c), !0;
  }
  cancelLinkNavigation(t) {
    const e = this.linkNavigation;
    !e || t && e.slot !== t || (this.linkNavigation = void 0, e.controller.abort());
  }
  async followPageLink(t, e) {
    const i = this.document;
    if (!i || this.pageSlots.get(t.index) !== t || !this.visibleTextPages?.has(t.index)) return;
    this.outline?.cancelNavigation(), this.cancelLinkNavigation();
    const s = new AbortController(), r = { slot: t, controller: s };
    this.linkNavigation = r;
    let n = !1;
    try {
      n = await this.navigatePdfTarget(i, e, s.signal);
    } catch {
    } finally {
      this.linkNavigation === r && (this.linkNavigation = void 0);
    }
    s.signal.aborted || (n ? this.root.focus({ preventScroll: !0 }) : this.warn(this.options.translate?.("Link destination unavailable") ?? "Link destination unavailable"));
  }
  positionBookmark(t) {
    const e = this.bookmarkTarget, i = this.layout;
    if (!e || e.positioned || e.index !== t.index || !t.page || !this.hasPageTarget()) return;
    e.positioned = !0;
    const s = ve(t.page, i.scaleFor(t.index), e.dest);
    if (!s) return;
    const [r, n] = s;
    this.scrollToTop((i.offset(t.index) + n) / this.scrollRatio(), !0), this.positionPageWindow();
    const a = t.element.offsetLeft + r;
    this.scrollToLeft(getComputedStyle(this.root).direction === "rtl" ? a + this.root.clientWidth - this.root.scrollWidth : a);
  }
  next() {
    this.goToPage(this.state.pageIndex + 1);
  }
  prev() {
    this.goToPage(this.state.pageIndex - 1);
  }
  setScale(t) {
    !Number.isFinite(t) || t <= 0 || t === this.state.scale || (this.state.scale = t, this.relayout("zoom"));
  }
  fit(t = "contain") {
    this.state.fit = t, this.relayout();
  }
  fullscreen() {
    return this.host.requestFullscreen?.();
  }
  on(t, e) {
    return this.listeners[t].add(e), () => {
      this.listeners[t].delete(e);
    };
  }
  emit(t, e) {
    for (const i of this.listeners[t])
      i(e);
  }
  layoutPages(t) {
    const e = this.root.clientWidth, i = this.root.clientHeight;
    if (t !== "zoom" || this.viewportWidth !== e || this.viewportHeight !== i) {
      const { fit: s } = this.state;
      this.layout?.resize((r, n) => {
        const a = e > 0 ? e / r : 1, o = i > 0 ? i / n : 1;
        return s === "width" ? a : s === "height" ? o : s === "contain" ? Math.min(a, o, 1) : 1;
      });
    }
    if (this.layout?.setZoom(this.state.scale), this.viewportWidth = e, this.viewportHeight = i, this.virtual) this.positionPageWindow();
    else for (const s of this.pageSlots.values()) this.sizeSlot(s);
  }
  sizeSlot(t) {
    const { width: e, height: i } = this.layout.size(t.index), s = this.layout.scaleFor(t.index), r = e * s;
    return t.element.style.width = `${r}px`, t.element.style.height = `${i * s}px`, r;
  }
  scrollRatio(t = this.root.clientHeight) {
    return Math.max(1, ((this.layout?.totalHeight ?? 0) - t) / Math.max(1, vt - t));
  }
  atScrollEnd() {
    const t = this.root.scrollTop, e = this.root.scrollHeight - this.root.clientHeight;
    return t > 0 && e > 0 && t >= e - 1;
  }
  hasPageTarget() {
    const t = this.pageTargetScrollTop;
    if (t === void 0) return !1;
    const e = this.root.scrollTop;
    if (e === t) return !0;
    const i = Math.max(0, this.root.scrollHeight - this.root.clientHeight);
    return t > i && Math.abs(e - i) <= 0.5 ? !0 : (this.pageTargetScrollTop = void 0, !1);
  }
  scrollToTop(t, e) {
    this.root.scrollTop = t, this.pageTargetScrollTop = e ? this.root.scrollTop : void 0;
  }
  scrollToLeft(t) {
    this.root.scrollLeft = t, this.positionedScrollLeft = this.root.scrollLeft, this.positionedScrollWidth = this.root.scrollWidth;
  }
  restorePagePosition(t, e, i, s) {
    const r = this.layout, n = i && (!s || t === r.count - 1);
    s && (e = Math.max(1 - this.root.clientHeight, Math.min(e, Math.max(0, r.height(t) - 1)))), this.scrollToTop(n ? this.root.scrollHeight : (r.offset(t) + e) / this.scrollRatio(), s), this.positionPageWindow();
  }
  positionPageWindow() {
    const t = this.layout;
    if (!t) return;
    const e = this.root.clientWidth, i = this.root.clientHeight, s = this.root.scrollTop;
    e === this.viewportWidth && (this.positionedScrollLeft = this.root.scrollLeft, this.positionedScrollWidth = this.root.scrollWidth), this.positionedScrollRatio = this.scrollRatio(i);
    const r = s * (1 - this.positionedScrollRatio);
    let n = e;
    for (const a of this.pageSlots.values()) {
      const o = this.sizeSlot(a);
      a.element.style.top = `${t.offset(a.index) + r}px`, a.element.style.left = `${Math.max(0, (e - o) / 2)}px`, n = Math.max(n, o);
    }
    this.pageTrack.style.width = `${n}px`, this.pageTrack.style.height = `${Math.min(t.totalHeight, vt)}px`;
  }
  mountPage(t, e = null) {
    const i = document.createElement("div");
    i.className = "pdfv-page-slot", i.dataset.pageIndex = String(t), (this.virtual ? this.pageTrack : this.root).insertBefore(i, e);
    const s = { index: t, element: i };
    return this.pageSlots.set(t, s), s;
  }
  updatePageWindow(t, e) {
    if (!this.virtual || !this.layout) return;
    this.visibleTextPages = e;
    for (const [s, r] of this.pageSlots) t.has(s) || (this.clearCanvas(r), r.page && it(this.document, r.page), r.element.remove(), this.pageSlots.delete(s));
    let i = this.pageTrack.firstElementChild;
    for (const s of t) {
      const r = this.pageSlots.get(s);
      r ? i = r.element.nextElementSibling : this.mountPage(s, i);
    }
    this.positionPageWindow(), this.budgetPageWindow(t, e);
    for (const s of this.pageSlots.values()) {
      const r = e.has(s.index);
      if (s.linkLayer && (s.linkLayer.hidden = !r), r) this.startPageLayers(s);
      else if (this.cancelLinkNavigation(s), s.linkRequest?.abort(), s.linkRequest = void 0, s.textRender?.started && s.textElement?.dataset.rendered !== "true" && s.textLength !== 0) {
        const { viewport: o, cachedPixels: c } = s.textRender;
        s.textRender = s.canvas?.dataset.rendered === "true" ? { viewport: o, cachedPixels: c } : void 0, this.clearText(s);
      }
      if (!s.detail) continue;
      const n = this.visiblePageArea(s), { area: a } = s.detail;
      (!n || n.left < a.left || n.top < a.top || n.right > a.right || n.bottom > a.bottom) && this.clearDetail(s);
    }
    this.refreshVisibleSearch?.();
  }
  budgetPageWindow(t, e) {
    const i = this.layout, s = window.devicePixelRatio || 1, r = e.has(this.state.pageIndex) ? this.state.pageIndex : (e.size ? e : t).values().next().value, n = [], a = [];
    let o;
    for (const h of t) {
      if (this.pageSlots.get(h)?.retry) continue;
      const { width: l, height: g } = i.size(h), f = i.scaleFor(h), p = V(l * f, g * f, s), m = { index: h, pixels: p.limited ? _ : p.width * p.height };
      h === r ? o = m : e.has(h) ? n.push(m) : a.push(m);
    }
    const c = Jt(o, n, a);
    for (const h of this.pageSlots.values()) {
      const l = c.get(h.index) ?? 0, g = h.rasterBudget ?? 0;
      h.rasterBudget = l;
      const f = et(h.canvas);
      if (f > l || !l && h.request)
        this.clearCanvas(h, !0);
      else if (h.index === r && h.canvas && l > g) {
        const p = h.canvas, m = wt(parseFloat(p.style.width), parseFloat(p.style.height), s, l);
        p.width !== m.raster.width || p.height !== m.raster.height || !!h.detailViewport !== m.detail ? this.clearCanvas(h, !0) : this.clearDetail(h);
      } else f + et(h.detail?.canvas) > l && this.clearDetail(h);
    }
  }
  relayout(t) {
    const e = this.layout;
    if (!e) return;
    const i = this.virtual && this.atScrollEnd(), s = this.hasPageTarget(), r = this.root.scrollTop * this.positionedScrollRatio, n = this.virtual && !s ? Math.min(e.count - 1, e.firstAfter(r)) : this.state.pageIndex, a = this.pageSlots.get(n)?.element, o = this.virtual ? r - e.offset(n) : this.root.scrollTop - (a?.offsetTop ?? 0), c = this.root.clientWidth, h = this.viewportWidth !== c, l = this.virtual && a && getComputedStyle(this.root).direction === "rtl", g = (v, b) => l ? Math.max(0, v - b) : 0, f = h ? this.positionedScrollLeft : this.root.scrollLeft, p = h ? this.positionedScrollWidth : this.root.scrollWidth, m = e.scaleFor(n), u = Math.max(0, (this.viewportWidth - e.size(n).width * m) / 2), w = f + g(p, this.viewportWidth) - u;
    this.renderGeneration++, this.renderAgain = !0;
    for (const v of this.pageSlots.values()) this.clearCanvas(v, !0);
    if (this.layoutPages(t), this.virtual) {
      const v = e.scaleFor(n) / m;
      this.restorePagePosition(n, o > 0 ? o * v : o, i, s), a && w >= 0 && this.scrollToLeft(a.offsetLeft + w * v - g(this.root.scrollWidth, this.root.clientWidth));
      const b = this.bookmarkTarget;
      if (s && b?.index === n) {
        b.positioned = !1;
        const y = this.pageSlots.get(n);
        y && this.positionBookmark(y);
      }
    } else a && (this.root.scrollTop = a.offsetTop + o);
    for (const v of this.pageSlots.values()) {
      if (!v.textElement || !v.page) continue;
      const b = e.scaleFor(v.index);
      rt(v.textElement, b, v.page.userUnit);
      const y = v.textRender;
      if (!(!y || !v.textLayer))
        try {
          y.viewport = v.page.getViewport({ scale: b }), v.textLayer.update({ viewport: y.viewport });
        } catch {
          v.textRender = void 0, this.clearText(v);
        }
    }
    this.emit("statechange", this.getState()), this.scheduleRender();
  }
  scheduleRender = () => {
    this.animationFrame === null && (this.animationFrame = requestAnimationFrame(() => {
      this.animationFrame = null;
      const t = this.loadGeneration;
      this.renderVisiblePages().catch((e) => {
        if (t !== this.loadGeneration) return;
        const i = e instanceof Error ? e : new Error(String(e));
        this.state.error = i.message, this.emit("error", i), this.emit("statechange", this.getState());
      });
    }));
  };
  visiblePages() {
    const t = this.layout, e = /* @__PURE__ */ new Set(), i = /* @__PURE__ */ new Set();
    if (!t) return { needed: e, visible: i };
    const s = this.root.clientHeight;
    if (!this.virtual || !s) {
      const f = new Set(this.virtual ? [this.state.pageIndex] : this.pageSlots.keys());
      return { needed: f, visible: f };
    }
    const r = this.root.scrollTop * this.scrollRatio(s), n = r + s, a = this.state.loading ? 0 : s / 2;
    let o = this.state.pageIndex, c = -1;
    const h = Math.max(0, t.firstAfter(r - a) - 1);
    let l = t.offset(h);
    for (let f = h; f < t.count; f++) {
      const p = l + t.height(f);
      p > r - a && l < n + a && e.add(f);
      const m = Math.min(p, n) - Math.max(l, r);
      if (m > 0 && i.add(f), m > c && (o = f, c = m), l >= n + a) break;
      l = p + W;
    }
    const g = this.state.pageIndex;
    return this.hasPageTarget() && i.has(g) ? { needed: e, visible: /* @__PURE__ */ new Set([g, ...i]) } : (this.pageTargetScrollTop = void 0, i.has(t.count - 1) && this.atScrollEnd() && (o = t.count - 1), o !== this.state.pageIndex && (this.state.pageIndex = o, this.emit("statechange", this.getState())), { needed: e, visible: i });
  }
  async renderVisiblePages(t = !1) {
    if (this.renderAgain = !0, this.rendering) {
      const r = this.state.pageIndex, { needed: n, visible: a } = this.visiblePages();
      this.updatePageWindow(n, a);
      const o = (l) => {
        const g = this.pageSlots.get(l);
        return !g?.retry && (g?.canvas?.dataset.rendered !== "true" || g.detailViewport && !g.detail && this.visiblePageArea(g));
      }, c = this.state.pageIndex, h = (this.hasPageTarget() || c !== r) && a.has(c) && o(c);
      if (h || [...a].some(o)) {
        const l = [];
        for (const f of this.pageSlots.values())
          !f.detail?.task && !f.request && !f.task || (a.has(f.index) ? l.push(f) : f.detail?.task ? this.clearDetail(f) : this.clearCanvas(f, !0));
        const g = this.refreshPaintWindow ? St : 1;
        if (h && l.length >= g && !l.some((f) => f.index === c)) {
          const f = l.find((p) => p.detail?.task) ?? l[l.length - 1];
          f.detail?.task ? this.clearDetail(f) : this.clearCanvas(f, !0);
        }
      }
      return this.refreshPaintWindow?.(n), this.rendering;
    }
    const e = this.loadGeneration, i = this.document;
    if (!i) return;
    const s = (async () => {
      do {
        this.renderAgain = !1;
        const r = this.renderGeneration, { needed: n, visible: a } = this.visiblePages();
        if (this.updatePageWindow(n, a), this.virtual && !t)
          await this.paintPageWindow(i, e, r, n);
        else {
          const o = this.state.pageIndex, c = t && this.hasPageTarget() && a.has(o) ? [o, ...Array.from(a).filter((h) => h !== o)] : a.size ? a : n;
          for (const h of c)
            if (e !== this.loadGeneration || r !== this.renderGeneration || this.renderAgain || (await this.renderPage(i, h, e, r), t && this.pageSlots.get(h)?.canvas?.dataset.rendered === "true")) break;
        }
      } while (this.renderAgain && e === this.loadGeneration);
    })();
    this.rendering = s;
    try {
      await s;
    } finally {
      this.rendering === s && (this.rendering = null);
    }
  }
  async paintPageWindow(t, e, i, s) {
    let r = /* @__PURE__ */ new WeakSet(), n = /* @__PURE__ */ new WeakSet();
    const a = /* @__PURE__ */ new Set();
    let o;
    const c = (g) => {
      s = g, r = /* @__PURE__ */ new WeakSet(), n = /* @__PURE__ */ new WeakSet(), o?.();
    }, h = (g) => {
      a.delete(g), o?.();
    }, l = (g, f) => {
      if (a.size >= St || f !== "nearby" && !this.visibleTextPages?.has(g)) return;
      const p = f === "detail", m = this.pageSlots.get(g), u = p ? n : r;
      if (!m || m.retry || m.rasterBudget === 0 || u.has(m) || a.has(m)) return;
      const w = p ? m.detailViewport : void 0;
      if (p ? !w || m.detail || m.canvas?.dataset.rendered !== "true" : m.canvas) return;
      u.add(m), a.add(m), (w ? this.renderDetail(m, w) : this.renderPage(t, g, e, i, f === "page")).then(() => h(m), () => {
        e === this.loadGeneration && i === this.renderGeneration && this.pageSlots.get(g) === m && (this.showPageRetry(t, m), this.budgetPageWindow(s, this.visibleTextPages)), h(m);
      });
    };
    this.refreshPaintWindow = c;
    try {
      for (; e === this.loadGeneration && i === this.renderGeneration; ) {
        const g = this.visibleTextPages;
        l(this.state.pageIndex, "page"), l(this.state.pageIndex, "detail");
        for (const f of g) l(f, "page");
        for (const f of g) l(f, "detail");
        if (!a.size && !this.renderAgain) {
          for (const f of s)
            if (g.has(f) || l(f, "nearby"), a.size) break;
        }
        if (!a.size) return;
        await new Promise((f) => {
          o = f;
        }), o = void 0;
      }
    } finally {
      this.refreshPaintWindow === c && (this.refreshPaintWindow = void 0);
    }
  }
  async renderPage(t, e, i, s, r = !1) {
    const n = this.pageSlots.get(e);
    if (!n || n.canvas || n.rasterBudget === 0 || i !== this.loadGeneration || s !== this.renderGeneration) return;
    let a = n.page, o;
    if (!a) {
      o = new AbortController(), n.request = o;
      try {
        a = await (this.pageLookup?.(e + 1, o.signal) ?? L(t.getPage(e + 1), o.signal));
      } catch (k) {
        if (o.signal.aborted) return;
        throw k;
      } finally {
        n.request === o && (n.request = void 0);
      }
      if (i === this.loadGeneration) {
        const k = this.pageSlots.get(e);
        k ? k.page ??= a : it(t, a);
      }
    }
    if (o?.signal.aborted || i !== this.loadGeneration || s !== this.renderGeneration || this.pageSlots.get(e) !== n || n.rasterBudget === 0) return;
    const c = a.getViewport({ scale: 1 }), h = this.layout, l = this.state.pageIndex, g = this.pageSlots.get(l)?.element, f = this.virtual ? h.offset(l) : g?.offsetTop ?? 0, p = this.root.scrollTop * this.scrollRatio();
    if (h.measure(e, c.width, c.height))
      if (this.virtual) {
        const k = this.atScrollEnd(), M = this.hasPageTarget();
        if (this.positionPageWindow(), this.restorePagePosition(l, p - f, k, M), this.positionBookmark(n), this.renderAgain = !0, !r) return;
        const { needed: R, visible: S } = this.visiblePages();
        if (i !== this.loadGeneration || s !== this.renderGeneration || (this.updatePageWindow(R, S), !S.has(e) || this.pageSlots.get(e) !== n || n.rasterBudget === 0)) return;
      } else
        this.sizeSlot(n), g && (this.root.scrollTop += g.offsetTop - f);
    this.virtual && this.positionBookmark(n);
    const m = h.scaleFor(e), u = a.getViewport({ scale: m }), w = window.devicePixelRatio || 1, { raster: v, detail: b } = this.virtual ? wt(u.width, u.height, w, n.rasterBudget ?? _) : { raster: V(u.width, u.height, w), detail: !1 }, y = document.createElement("canvas");
    y.className = "pdfv-page", y.dataset.pageIndex = String(e), y.setAttribute("role", "img"), y.setAttribute("aria-label", `Page ${e + 1}`), y.width = v.width, y.height = v.height, y.style.width = `${u.width}px`, y.style.height = `${u.height}px`, n.canvas = y, n.detailViewport = b ? u : void 0, n.element.insertBefore(y, n.textElement ?? null);
    const P = e === 0 ? Xt(this.contentKey, u, y) : void 0;
    if (P && mt.read(P, y)) {
      y.dataset.rendered = "true", n.textRender ??= { viewport: u, cachedPixels: !0 }, this.startPageLayers(n);
      return;
    }
    const T = v.limited ? [v.width / u.width, 0, 0, v.height / u.height, 0, 0] : void 0, E = a.render({
      canvas: y,
      viewport: T ? u : a.getViewport({ scale: m * w }),
      transform: T,
      background: "#ffffff"
    });
    n.task = E;
    try {
      await E.promise, n.canvas === y && (P && mt.write(P, y), y.dataset.rendered = "true", n.textRender ??= { viewport: u }, this.startPageLayers(n));
    } catch (k) {
      if (n.canvas !== y) return;
      if (this.clearCanvas(n), i === this.loadGeneration && s === this.renderGeneration && k?.name !== "RenderingCancelledException") throw k;
    } finally {
      n.task === E && (n.task = void 0);
    }
  }
  showPageRetry(t, e) {
    this.clearCanvas(e), e.page && it(t, e.page), e.page = void 0;
    const i = document.createElement("button");
    i.className = "pdfv-page-retry", i.type = "button", e.retry = i, this.labelPageRetry(e), i.addEventListener("click", () => {
      this.pageSlots.get(e.index) !== e || e.retry !== i || (i.ownerDocument.activeElement === i && this.root.focus({ preventScroll: !0 }), e.retry = void 0, i.remove(), this.scheduleRender());
    }, { once: !0 }), e.element.append(i);
  }
  labelPageRetry(t) {
    if (!t.retry) return;
    const e = this.options.translate;
    t.retry.textContent = e?.("Retry") ?? "Retry", t.retry.setAttribute("aria-label", `${t.retry.textContent} (${e?.("Page") ?? "Page"} ${t.index + 1})`);
  }
  clearCanvas(t, e = !1) {
    this.clearDetail(t), t.detailViewport = void 0, (!e || !t.textLayer || t.textElement?.dataset.rendered === "true") && (t.textRender = void 0), t.request?.abort(), t.request = void 0, e || (this.clearText(t), this.cancelLinkNavigation(t), t.linkRequest?.abort(), t.linkRequest = void 0, t.linkLayer?.remove(), t.linkLayer = void 0), t.task?.cancel(), t.task = void 0, t.canvas && (t.canvas.width = t.canvas.height = 0, t.canvas.remove(), t.canvas = void 0);
  }
  clearText(t) {
    t.textProgress && (t.textProgress.state = "unavailable", t.textProgress.wake?.(), t.textProgress = void 0), t.textLayer && (lt(t.textLayer), t.textLayer.cancel()), t.textLayer = void 0, t.textElement?.remove(), t.textElement = void 0, t.textOffsets = void 0, t.textLength = void 0;
  }
  visiblePageArea(t) {
    const e = this.root.getBoundingClientRect(), i = t.element.getBoundingClientRect(), s = e.left + this.root.clientLeft - i.left, r = e.top + this.root.clientTop - i.top, n = Math.max(0, s), a = Math.max(0, r), o = Math.min(i.width, s + this.root.clientWidth), c = Math.min(i.height, r + this.root.clientHeight);
    if (o > n && c > a) return { left: n, top: a, right: o, bottom: c };
  }
  async renderDetail(t, e) {
    const i = this.visiblePageArea(t), s = Math.min(Yt, (t.rasterBudget ?? _) - et(t.canvas));
    if (!t.page || !i || s <= 0) return;
    const r = window.devicePixelRatio || 1, n = i.right - i.left, a = i.bottom - i.top, o = Math.sqrt(s / n / a) / r, c = Math.max(0, Math.min(0.25, (o - 1) / 2)), h = n * c, l = a * c, g = {
      left: Math.max(0, Math.floor(i.left - h)),
      top: Math.max(0, Math.floor(i.top - l)),
      right: Math.min(e.width, Math.ceil(i.right + h)),
      bottom: Math.min(e.height, Math.ceil(i.bottom + l))
    }, f = g.right - g.left, p = g.bottom - g.top;
    if (f <= 0 || p <= 0) return;
    const m = V(f, p, r, s), u = document.createElement("canvas");
    u.className = "pdfv-page-detail", u.setAttribute("aria-hidden", "true"), u.hidden = !0, u.width = m.width, u.height = m.height, Object.assign(u.style, { left: `${g.left}px`, top: `${g.top}px`, width: `${f}px`, height: `${p}px` }), t.element.insertBefore(u, t.textElement ?? null);
    const w = { area: g, canvas: u };
    t.detail = w;
    const v = m.width / f, b = m.height / p;
    try {
      w.task = t.page.render({ canvas: u, viewport: e, transform: [v, 0, 0, b, -g.left * v, -g.top * b], background: "#ffffff" }), await w.task.promise, t.detail === w && (u.hidden = !1);
    } catch {
      t.detail === w && this.clearDetail(t);
    } finally {
      w.task = void 0;
    }
  }
  clearDetail(t) {
    const e = t.detail;
    e && (t.detail = void 0, e.task?.cancel(), e.canvas.width = e.canvas.height = 0, e.canvas.remove());
  }
  startPageLayers(t) {
    if (this.virtual && !this.visibleTextPages?.has(t.index)) return;
    this.virtual && t.canvas?.dataset.rendered === "true" && this.loadPageLinks(t);
    const { page: e, textRender: i } = t;
    if (!e || !i || i.started) return;
    i.started = !0;
    const s = this.loadGeneration;
    this.renderPageText(
      e,
      t,
      i.viewport,
      () => t.textRender === i,
      s,
      i.cachedPixels
    );
  }
  async loadPageLinks(t) {
    const e = this.document, i = t.page;
    if (!e || !i?.getAnnotations || t.linkRequest || t.linkLayer) return;
    const s = t.linkRequest = new AbortController(), r = s.signal;
    try {
      const n = Y(e, this.pdfjs)?.getPageId(t.index + 1), o = await ((n === void 0 ? void 0 : st(e, r, { pageIndex: n - 1 })) ?? L(i.getAnnotations(), r).then((h) => h.filter(({ subtype: l }) => l === "Link").map((l) => ({ ...l, label: l.contentsObj?.str }))));
      if (r.aborted || !o) return;
      const c = t.linkLayer = le(
        i,
        o,
        (h) => {
          this.followPageLink(t, h);
        },
        this.options.translate?.("Go to destination") ?? "Go to destination",
        this.openAttachment ? (h, l) => this.openLinkedAttachment(h, l) : void 0,
        this.options.translate?.("Open attachment") ?? "Open attachment"
      );
      c.childElementCount && t.element.append(c);
    } catch {
    } finally {
      t.linkRequest === s && (t.linkRequest = void 0);
    }
  }
  async renderPageText(t, e, i, s, r, n = !1) {
    const a = this.pdfjs?.TextLayer;
    if (!s() || !a || !t.streamTextContent || e.textLength === 0) return;
    if (e.textLayer && e.textElement?.dataset.rendered === "true")
      try {
        rt(e.textElement, i.scale, i.userUnit), e.textLayer.update({ viewport: i }), this.highlightPage(e);
        return;
      } catch {
        this.clearText(e);
      }
    let o;
    try {
      o = t.streamTextContent().getReader();
    } catch {
      s() && this.warn(`Font metadata is unavailable for PDF page ${e.index + 1}.`);
      return;
    }
    const c = /* @__PURE__ */ Object.create(null), h = { offsets: [], length: 0 }, { offsets: l } = h;
    e.textProgress = h;
    const g = this.pdfjs?.AbortException ?? Error;
    let f, p = !1, m = !1, u = !1;
    const w = (y) => {
      p = !0, o.cancel(y).catch(() => {
      }), o.releaseLock();
    }, v = new ReadableStream({
      pull: async (y) => {
        try {
          l.length !== f?.textDivs.length && (h.state = "unavailable"), h.wake?.(), !h.state && this.pageMatches.has(e.index) && this.highlightPage(e, this.hasPageTarget());
          const { value: P, done: T } = await o.read();
          if (p) return;
          if (T) {
            o.releaseLock(), y.close();
            return;
          }
          Object.assign(c, P.styles);
          const E = ue - (f?.textDivs.length ?? 0);
          if (P.items.length >= E) {
            let k = 0;
            const M = P.items.findIndex((R) => "str" in R && ++k === E);
            if (M >= 0) {
              const R = P.items.slice(0, M + 1);
              h.state || Q(R, h), u = !0, h.state = "unavailable", h.wake?.(), y.enqueue({ ...P, items: R }), y.close(), w(new g("PDF text selection limit reached."));
              return;
            }
          }
          h.state || Q(P.items, h), y.enqueue(P);
        } catch (P) {
          if (p) return;
          m = !0, o.releaseLock(), y.error(P);
        }
      },
      cancel(y) {
        w(y instanceof Error ? y : new g("PDF text selection cancelled."));
      }
    }, { highWaterMark: 0 }), b = document.createElement("div");
    b.className = "pdfv-text-layer", rt(b, i.scale, i.userUnit), e.textElement = b, e.element.append(b);
    try {
      if (f = new a({ textContentSource: v, container: b, viewport: i }), e.textLayer = f, await f.render(), !s()) return;
      let y = u;
      if (u && this.pdfjs)
        for (const { operatorList: P } of t._intentStates?.values() ?? [])
          P?.lastChunk && (Rt(P, this.pdfjs.OPS, c), y = !1);
      if (this.recordFonts(t, c), !s()) return;
      if (n && this.loadCachedPageFonts(
        t,
        c,
        () => r === this.loadGeneration && this.pageSlots.get(e.index) === e && e.page === t,
        y
      ), !h.state && l.length === f.textDivs.length && (e.textLength = h.length, h.state = "complete"), !f.textDivs.length) {
        b.remove(), e.textElement = e.textLayer = void 0;
        return;
      }
      l.length = f.textDivs.length, e.textOffsets = l, b.dataset.rendered = "true", this.highlightPage(e), this.refreshVisibleSearch?.();
    } catch {
      if (!s()) return;
      f && (lt(f), f.cancel()), v.locked || v.cancel().catch(() => {
      }), b.remove(), e.textElement = e.textLayer = void 0, this.warn(`${m ? "Font metadata" : "Text selection"} is unavailable for PDF page ${e.index + 1}.`);
    } finally {
      e.textProgress === h && (e.textProgress = void 0), h.state ??= "unavailable", h.wake?.();
    }
  }
  recordFonts(t, e) {
    let i = !1;
    for (const [s, r] of Object.entries(e)) {
      const n = this.fonts.get(s), a = t.commonObjs?.has(s) ? t.commonObjs.get(s) : void 0;
      if (n && !a) continue;
      const o = a?.isType3Font === !0, c = !a?.isInvalidPDFjsFont && typeof a?.name == "string" && !(o && a.name === "Type3") ? a.name.trim() : "", h = !a?.isInvalidPDFjsFont && (o ? !!Object.keys(a?.charProcOperatorList ?? {}).length : a?.missingFile === !1 && typeof a.mimetype == "string" && a.mimetype.startsWith("font/")), l = c || r?.fontFamily || a?.fallbackName;
      if (!l) continue;
      const g = h ? "embedded" : "unknown", f = h && (o || a?.disableFontFace === !1) ? "available" : "unknown";
      n && n.fontFamily === l && n.source === g && n.status === f || (this.fonts.set(s, {
        fontId: s,
        fontFamily: l,
        source: g,
        status: f,
        ...h ? { embedded: !0 } : {},
        classification: $t(l.replace(/^[A-Z]{6}\+/, ""))
      }), i = !0);
    }
    i && (this.state.fonts = [...this.fonts.values()], this.emit("statechange", this.getState()));
  }
  async loadCachedPageFonts(t, e, i, s) {
    const r = t.commonObjs, n = this.pdfjs;
    if (!(!r || !n || !s && Object.keys(e).every((a) => r.has(a))))
      try {
        const a = await t.getOperatorList({ annotationMode: n.AnnotationMode.DISABLE });
        if (!i() || (s && Rt(a, n.OPS, e), this.recordFonts(t, e), !i())) return;
        const o = new Set(Object.keys(e).filter((c) => !r.has(c)));
        for (let c = 0; c < a.fnArray.length && o.size; c++)
          if (a.fnArray[c] === n.OPS.dependency)
            for (const h of a.argsArray[c]) {
              if (!o.delete(h)) continue;
              const l = e[h];
              r.get(h, () => {
                i() && this.recordFonts(t, { [h]: l });
              });
            }
      } catch {
      }
  }
  warn(t) {
    this.state.warnings = [.../* @__PURE__ */ new Set([...this.state.warnings, t])], this.emit("warnings", this.state.warnings), this.emit("statechange", this.getState());
  }
  releaseDocument() {
    const t = this.loadController;
    this.loadController = void 0, t?.abort(), this.unbindTouch(), this.animationFrame !== null && cancelAnimationFrame(this.animationFrame), this.animationFrame = null, this.resizeFrame !== void 0 && cancelAnimationFrame(this.resizeFrame), this.resizeFrame = void 0, this.renderGeneration++;
    for (const n of this.pageSlots.values()) this.clearCanvas(n);
    this.pageSlots.clear(), this.visibleTextPages = void 0, this.layout = void 0, this.bookmarkTarget = void 0, this.outline?.setSource(), this.pageTargetScrollTop = void 0, this.pageTrack.replaceChildren(), this.pageTrack.removeAttribute("style"), this.fonts.clear(), this.state.fonts = [], this.rendering = null, this.refreshPaintWindow = void 0, this.renderAgain = !1, this.root.replaceChildren();
    const e = this.loadingTask, i = this.document, s = this.localWorker;
    this.loadingTask = null, this.localWorker = void 0, this.document = null, this.cancelRangeReads = !1, this.attachmentIndexStreaming = !1, this.openAttachment = void 0, this.pageLookup = void 0, this.contentKey = void 0, this.sensitive = !1, this.searchPageText.clear(), this.searchTextCacheAllowed = !1, this.searchTextBytes = 0, this.findControls.close(), this.resetSearch("", !1), this.pdfjs = void 0;
    const r = e ? e.destroy() : i?.destroy() ?? Promise.resolve();
    return s ? s.close(r) : r;
  }
}
function et(d) {
  return d ? d.width * d.height : 0;
}
function Rt({ fnArray: d, argsArray: t }, e, i) {
  const s = (r) => {
    typeof r == "string" && !(r in i) && (i[r] = void 0);
  };
  for (let r = 0; r < d.length; r++) {
    const n = d[r];
    if (n === e.setFont) s(t[r][0]);
    else if (n === e.setGState)
      for (const [a, o] of t[r][0]) a === "Font" && s(o[0]);
  }
}
function it(d, t) {
  const e = d?._transport;
  e?.releasePage ? e.releasePage(t) : t.cleanup?.();
}
function Y(d, t) {
  return d._transport?.pagesMapper ?? t?.PagesMapper?.instance;
}
function st(d, t, e) {
  const i = d._transport?.messageHandler;
  if (i?.sendWithStream)
    return (async () => {
      t.throwIfAborted();
      const s = i.sendWithStream("GetFilensNavigation", e).getReader(), r = () => {
        s.cancel(new DOMException("PDF navigation cancelled.", "AbortError")).catch(() => {
        });
      };
      t.addEventListener("abort", r, { once: !0 });
      try {
        const { value: n } = await s.read();
        return t.throwIfAborted(), n ?? null;
      } finally {
        t.removeEventListener("abort", r), s.releaseLock();
      }
    })();
}
function ve(d, t, e) {
  const [, i, s, r, n, a] = e, o = i?.name, c = d.getViewport({ scale: t }), [h, l, g, f] = d.view, p = (w, v) => typeof w == "number" && Number.isFinite(w) ? w : v;
  let m, u;
  if (o === "FitR") {
    const [w, v, b, y] = c.convertToViewportRectangle([
      p(s, h),
      p(r, l),
      p(n, g),
      p(a, f)
    ]);
    m = Math.min(w, b), u = Math.min(v, y);
  } else if (o === "XYZ" || o === "FitH" || o === "FitBH" || o === "FitV" || o === "FitBV") {
    const w = o === "FitH" || o === "FitBH";
    [m, u] = c.convertToViewportPoint(w ? h : p(s, h), p(w ? s : r, f));
  } else return;
  return [Math.max(0, Math.min(m, c.width - 1)), Math.max(0, Math.min(u, c.height - 1))];
}
function we(d, t, e) {
  const i = d._transport?.messageHandler, s = Y(d, t)?.getPageId(e + 1);
  if (!(!i?.sendWithStream || s === void 0))
    return i.sendWithStream("GetTextContent", {
      pageId: s - 1,
      pageIndex: e,
      filensSearch: !0,
      includeMarkedContent: !1,
      disableNormalization: !1
    }, { highWaterMark: 100, size: (r) => r.items.length });
}
function ye(d) {
  const t = d.sendWithStream.bind(d);
  d.sendWithStream = (e, i, s, r) => t(
    e,
    e === "GetTextContent" || e === "GetOperatorList" ? { ...i, filensCancelRanges: !0 } : i,
    s,
    r
  );
}
function be(d, t) {
  const e = d._transport, i = e?.messageHandler, s = Y(d, t);
  if (!i?.sendWithPromise || !s) return;
  const r = i.sendWithPromise.bind(i);
  let n;
  return i.sendWithPromise = (a, o, c) => a === "GetPage" && n && o?.pageIndex === n.index ? Promise.resolve(n.value) : r(a, o, c), async (a, o) => {
    o.throwIfAborted();
    const c = s.getPageId(a) - 1;
    if (e?.hasFilensPage?.(a, c)) return d.getPage(a);
    const h = i.sendWithStream("GetPage", { pageIndex: c }).getReader(), l = () => {
      h.cancel(new t.AbortException("PDF page lookup cancelled.")).catch(() => {
      });
    };
    o.addEventListener("abort", l, { once: !0 });
    let g;
    try {
      const { value: f, done: p } = await h.read();
      if (o.throwIfAborted(), p) throw new Error("PDF page lookup returned no metadata.");
      n = { index: c, value: f };
      try {
        g = d.getPage(a);
      } finally {
        n = void 0;
      }
    } finally {
      o.removeEventListener("abort", l), h.releaseLock();
    }
    return g;
  };
}
async function nt(d, t, e, i, s) {
  e?.throwIfAborted(), i?.throwIfAborted();
  const r = d.sendWithStream("GetAttachments", t).getReader(), n = () => {
    r.cancel(new DOMException("PDF attachment read cancelled.", "AbortError")).catch(() => {
    });
  };
  e?.addEventListener("abort", n, { once: !0 }), i?.addEventListener("abort", n, { once: !0 });
  try {
    const { value: a } = await r.read();
    return a !== void 0 && (e?.aborted || i?.aborted) && s?.(a), e?.throwIfAborted(), i?.throwIfAborted(), a;
  } finally {
    e?.removeEventListener("abort", n), i?.removeEventListener("abort", n), r.releaseLock();
  }
}
function at(d) {
  d?.byteLength && d.fill(0);
}
function rt(d, t, e = 1) {
  d.style.setProperty("--total-scale-factor", String(t * e));
}
function $() {
  return new DOMException("PDF loading was aborted.", "AbortError");
}
async function ot(d, t = !0) {
  const e = d._pdfInfo?.filensEncrypted;
  if (typeof e == "boolean") return !e;
  if (!t) return !1;
  try {
    const { info: i } = await d.getMetadata();
    return i.EncryptFilterName === null;
  } catch {
    return !1;
  }
}
function Ae() {
  return {
    id: "pdf",
    family: "paged",
    supports: (d) => xe(d) === "pdf",
    createSession: (d, t) => new me(d, t)
  };
}
function xe(d) {
  return d.trim().replace(/^\./, "").toLowerCase();
}
async function Pe(d, t) {
  if (typeof d == "string") return d;
  if (d instanceof Blob)
    return t && d.size > 2 * It && typeof FileReader == "function" ? d : new Uint8Array(await d.arrayBuffer());
  if (ArrayBuffer.isView(d)) {
    const e = new Uint8Array(d.buffer, d.byteOffset, d.byteLength), i = new Uint8Array(e.byteLength);
    return i.set(e), i;
  }
  return new Uint8Array(d.slice(0));
}
export {
  de as PDF_FORMAT_ROUTES,
  me as PdfPreviewSession,
  Ae as createPdfPreviewDriver,
  ke as createPdfPreviewRoutes
};
