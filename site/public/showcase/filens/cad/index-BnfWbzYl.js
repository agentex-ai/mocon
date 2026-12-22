import { o as cc, n as bn, g as dc, a as je, c as uc, b as hc, t as Zt, d as fc, l as pc, w as Ma, e as Uo, f as gc, h as pi, i as mc, j as yc, k as xc, m as Hr, p as vc, q as bc, r as wc } from "./showcase-cad-ht0kDN_Y.js";
import { g as Wo, c as Sc } from "./_commonjs-dynamic-modules-BxTKOJet.js";
const Ca = () => {
  throw new Error("Invalid SFNT font metadata.");
};
function Ac(t) {
  const e = t instanceof Uint8Array ? t : new Uint8Array(t), n = new DataView(e.buffer, e.byteOffset, e.byteLength), r = (s, l) => {
    (s < 0 || l < 0 || s > e.length || l > e.length - s) && Ca();
  };
  r(0, 12);
  const i = n.getUint32(0);
  if (![65536, 1330926671, 1953658213].includes(i)) throw new Error("Font metadata supports single SFNT TTF/OTF files; this container is unsupported.");
  const o = n.getUint16(4);
  r(12, o * 16);
  const a = /* @__PURE__ */ new Map();
  for (let s = 0; s < o; s++) {
    const l = 12 + s * 16, c = String.fromCharCode(...e.subarray(l, l + 4)), d = n.getUint32(l + 8), u = n.getUint32(l + 12);
    r(d, u), a.has(c) && Ca(), a.set(c, new DataView(e.buffer, e.byteOffset + d, u));
  }
  return a;
}
function _c(t) {
  const e = Ac(t).get("OS/2");
  return e && e.byteLength >= 10 ? e.getUint16(8) : void 0;
}
function kc(t, e) {
  const n = t.defaultView?.FontFace ?? globalThis.FontFace, r = t.fonts;
  if (!n || !r || e.aborted) return;
  const i = /* @__PURE__ */ new Set();
  return e.addEventListener("abort", () => {
    for (const o of i) r.delete(o);
    i.clear();
  }, { once: !0 }), async (o, a, s) => {
    if (e.aborted) return !1;
    try {
      const l = _c(a);
      if (l === void 0 || l & 514) return !1;
      const { buffer: c, byteOffset: d, byteLength: u } = a, h = c instanceof ArrayBuffer ? new Uint8Array(c, d, u) : Uint8Array.from(a), f = await new n(o, h, s).load();
      return e.aborted ? !1 : (cc(f), r.add(f), i.add(f), !0);
    } catch {
      return !1;
    }
  };
}
function ji(t) {
  const e = t.replace("#", "").padEnd(6, "0");
  return [
    Number.parseInt(e.slice(0, 2), 16),
    Number.parseInt(e.slice(2, 4), 16),
    Number.parseInt(e.slice(4, 6), 16)
  ];
}
function Vo(t) {
  return `#${t.map((e) => Fc(e).toString(16).padStart(2, "0")).join("")}`.toUpperCase();
}
function zr(t, e) {
  return Oi(t, ({ h: n, s: r, l: i }) => ({
    h: n,
    s: r,
    l: i + (1 - i) * xn(e)
  }));
}
function gi(t, e) {
  const n = xn(e);
  return Zo(t, (r) => r * n);
}
function Mc(t, e) {
  const n = xn(e);
  return Zo(t, (r) => 1 - (1 - r) * n);
}
function Cc(t, e) {
  return Oi(t, ({ h: n, s: r, l: i }) => ({
    h: n,
    s: r,
    l: i * e
  }));
}
function Ec(t, e) {
  return Oi(t, ({ h: n, s: r, l: i }) => ({
    h: n,
    s: r,
    l: i + e
  }));
}
function Jo(t, e, n) {
  const r = n[t] ?? t;
  return e[r] ?? e[t] ?? "#000000";
}
function Zo(t, e) {
  const [n, r, i] = ji(t);
  return Vo([
    Yr(e(Xr(n / 255))) * 255,
    Yr(e(Xr(r / 255))) * 255,
    Yr(e(Xr(i / 255))) * 255
  ]);
}
function Oi(t, e) {
  const [n, r, i] = ji(t), [o, a, s] = Tc(n / 255, r / 255, i / 255), l = e({ h: o, s: a, l: s }), [c, d, u] = Lc(l.h, xn(l.s), xn(l.l));
  return Vo([c * 255, d * 255, u * 255]);
}
function Xr(t) {
  return t <= 0.04045 ? t / 12.92 : Math.pow((t + 0.055) / 1.055, 2.4);
}
function Yr(t) {
  const e = xn(t);
  return e <= 31308e-7 ? e * 12.92 : 1.055 * Math.pow(e, 1 / 2.4) - 0.055;
}
function Tc(t, e, n) {
  const r = Math.max(t, e, n), i = Math.min(t, e, n), o = (r + i) / 2;
  if (r === i)
    return [0, 0, o];
  const a = r - i, s = o > 0.5 ? a / (2 - r - i) : a / (r + i);
  let l = 0;
  switch (r) {
    case t:
      l = (e - n) / a + (e < n ? 6 : 0);
      break;
    case e:
      l = (n - t) / a + 2;
      break;
    default:
      l = (t - e) / a + 4;
      break;
  }
  return [l / 6, s, o];
}
function Lc(t, e, n) {
  if (e === 0)
    return [n, n, n];
  const r = (t % 1 + 1) % 1, i = n < 0.5 ? n * (1 + e) : n + e - n * e, o = 2 * n - i;
  return [
    Gr(o, i, r + 1 / 3),
    Gr(o, i, r),
    Gr(o, i, r - 1 / 3)
  ];
}
function Gr(t, e, n) {
  let r = n;
  return r < 0 && (r += 1), r > 1 && (r -= 1), r < 1 / 6 ? t + (e - t) * 6 * r : r < 1 / 2 ? e : r < 2 / 3 ? t + (e - t) * (2 / 3 - r) * 6 : t;
}
function Fc(t) {
  return Math.max(0, Math.min(255, Math.round(t)));
}
function xn(t) {
  return Number.isFinite(t) ? Math.max(0, Math.min(1, t)) : 0;
}
let ye;
function Nc(t, e) {
  const n = ye;
  ye = { fontAliases: e };
  try {
    return t();
  } finally {
    ye = n;
  }
}
function qo() {
  if (ye?.context !== void 0) return ye.context;
  const t = document.createElement("canvas"), n = !(typeof navigator < "u" && /jsdom/i.test(navigator.userAgent) && typeof HTMLCanvasElement < "u" && t instanceof HTMLCanvasElement) && typeof t.getContext == "function" ? t.getContext("2d") : null;
  return ye && (ye.context = n), n;
}
function Rc(t, e, n) {
  t.style.verticalAlign = Md(e.textFrame.verticalAlign), Bc(t, e, n);
  const r = zi(e.textFrame, "#111827");
  return e.fill.type === "picture" && (r.style.zIndex = "1"), t.appendChild(r), r;
}
function Bc(t, e, n) {
  e.fill && Hi(t, e.fill, n), Ld(t, e.borders);
}
function Hi(t, e, n) {
  if (t.style.background = "", t.style.backgroundColor = "", t.style.backgroundImage = "", t.style.backgroundSize = "", t.style.backgroundRepeat = "", t.style.backgroundPosition = "", e.type === "pattern" ? Ic(t, e) : t.style.background = os(e), e.type !== "picture" || !n)
    return;
  const r = Dc(e, n);
  r && (t.style.overflow = "hidden", t.insertBefore(r, t.firstChild));
}
function Ic(t, e) {
  const n = Ed(e);
  t.style.backgroundColor = n.color, t.style.backgroundImage = n.image, n.size && (t.style.backgroundSize = n.size), n.repeat && (t.style.backgroundRepeat = n.repeat), n.position && (t.style.backgroundPosition = n.position);
}
function Dc(t, e) {
  if (t.type !== "picture" || !t.mediaId)
    return;
  const n = e.getUrl(t.mediaId);
  if (!n)
    return;
  const r = document.createElement("div");
  r.className = "pptxv-fill-layer", r.style.position = "absolute", r.style.inset = "0", r.style.overflow = "hidden", r.style.pointerEvents = "none", r.style.borderRadius = "inherit", r.style.zIndex = "0", t.alpha != null && (r.style.opacity = String(t.alpha));
  const i = t.pictureFit ?? (t.tile ? "tile" : void 0);
  if (i)
    return r.style.backgroundImage = `url("${Ia(n)}")`, r.style.backgroundRepeat = i === "tile" ? "repeat" : "no-repeat", r.style.backgroundPosition = i === "tile" ? "0 0" : "center", i === "stretch" ? r.style.backgroundSize = "100% 100%" : i === "cover" || i === "contain" ? r.style.backgroundSize = i : t.pictureSize && (r.style.backgroundSize = `${t.pictureSize.width}px ${t.pictureSize.height}px`), t.pictureTint && e.getTintedPicture?.(t.mediaId, t.pictureTint).then((a) => {
      a && (r.style.backgroundImage = `url("${Ia(a.url)}")`, !t.pictureSize && (i === "tile" || i === "natural") && (r.style.backgroundSize = `${a.width}px ${a.height}px`));
    }), r;
  const o = document.createElement("img");
  if (o.className = "pptxv-fill-image", o.src = n, t.pictureTint && e.getTintedPicture?.(t.mediaId, t.pictureTint).then((a) => {
    a && (o.src = a.url);
  }), o.alt = "", o.setAttribute("aria-hidden", "true"), o.draggable = !1, o.style.position = "absolute", o.style.maxWidth = "none", o.style.maxHeight = "none", t.crop) {
    const a = Math.max(1 - t.crop.left - t.crop.right, 1e-4), s = Math.max(1 - t.crop.top - t.crop.bottom, 1e-4);
    o.style.width = _e(100 / a), o.style.height = _e(100 / s), o.style.left = _e(-t.crop.left / a * 100), o.style.top = _e(-t.crop.top / s * 100), o.style.objectFit = "fill";
  } else
    o.style.width = "100%", o.style.height = "100%", o.style.objectFit = "fill";
  return r.appendChild(o), r;
}
function zi(t, e, n = {}) {
  const r = document.createElement("div");
  r.className = "pptxv-text-frame", r.style.padding = `${t.padding.top}px ${t.padding.right}px ${t.padding.bottom}px ${t.padding.left}px`, r.style.justifyContent = kd(t.verticalAlign), r.style.overflowX = t.horizontalOverflow === "clip" || t.wrap === "none" ? "clip" : "visible", r.style.overflowY = t.verticalOverflow === "clip" ? "clip" : "visible", t.anchorCenter && (r.style.alignItems = "center"), (t.direction === "vertical" || t.direction === "vertical270") && (r.style.writingMode = t.direction === "vertical270" ? "vertical-lr" : "vertical-rl", r.style.textOrientation = "mixed");
  const i = [];
  for (const o of t.paragraphs) {
    const a = document.createElement("p");
    a.className = "pptxv-paragraph", a.style.textAlign = o.align ?? "left";
    const s = Ko(o), l = Yc(o, e), c = s.fontSize, d = s.fontFamily, u = !!(n.omitPlaceholderBulletLabels && Jc(o, c)), h = !u && Wc(o, c), f = Vc(o, u);
    if (a.style.fontSize = `${c}px`, d) {
      a.style.fontFamily = We(d, {
        sampleText: Ta(o)
      });
      const b = fr(d);
      b && (a.style.fontWeight = b);
      const w = as(d);
      w && (a.style.fontStyle = w);
    }
    t.anchorCenter && (a.style.width = "fit-content", a.style.maxWidth = "100%"), t.wrap === "none" && (a.style.whiteSpace = "pre", a.style.overflowWrap = "normal", a.style.wordBreak = "normal"), o.marginLeft != null && (a.style.paddingLeft = `${Xi(o, h)}px`), o.marginRight != null && (a.style.paddingRight = `${Math.max(o.marginRight, 0)}px`), o.indent != null && (a.style.textIndent = `${f ? 0 : Yi(o, h)}px`), o.spaceBefore != null && (a.style.marginTop = `${o.spaceBefore}px`), o.spaceAfter != null && (a.style.marginBottom = `${o.spaceAfter}px`), o.lineHeight != null ? a.style.lineHeight = o.lineHeightUnit === "px" ? `${o.lineHeight}px` : String(o.lineHeight) : a.style.lineHeight = "1";
    let v = Qo(o, h);
    if (o.bullet) {
      const b = document.createElement("span"), w = us(o, i), m = Rd(o, l), A = ts(w, o, c), k = Bd(o, w), E = Dd(w, c);
      b.className = [
        "pptxv-run",
        "pptxv-run--bullet",
        o.bullet.autoType ? "pptxv-run--bullet-auto" : ""
      ].filter(Boolean).join(" "), E ? (b.dataset.resolvedLabel = w, b.appendChild(E), b.style.display = "inline-flex", b.style.alignItems = "center", b.style.justifyContent = "flex-start", b.style.lineHeight = "1") : b.textContent = w, b.style.color = m, k && (b.style.fontFamily = k);
      const T = fr(o.bullet.fontFamily);
      T && (b.style.fontWeight = T), A > 0 && o.indent != null && o.indent < 0 && (b.style.display = E ? "inline-flex" : "inline-block", b.style.width = `${Number(A.toFixed(3))}px`, b.style.boxSizing = "border-box", f && (b.style.marginLeft = `${h ? 0 : o.indent}px`)), o.bullet.autoType && (b.style.fontVariantNumeric = "tabular-nums"), w && !u && (a.appendChild(b), v += A);
    }
    const y = Ta(o), x = o.runs.some((b) => b.text === "	");
    for (const b of o.runs) {
      const w = Xc(b, l, y, c, t.wrap === "none");
      if (b.text === "	") {
        const m = Zc(o, v, c);
        w.classList.add("pptxv-run--tab"), w.style.width = `${Number(m.toFixed(3))}px`, v += m;
      } else b.text === `
` ? v = Uc(o, h) : x && (v += es(b, c));
      a.appendChild(w);
    }
    r.appendChild(a);
  }
  return Pc(r, t, n), r;
}
function Pc(t, e, n) {
  if (e.autofit?.type !== "shape" || e.wrap !== "none")
    return;
  const r = n.availableWidth != null ? Math.max(n.availableWidth - e.padding.left - e.padding.right, 1) : void 0, i = n.availableHeight != null ? Math.max(n.availableHeight - e.padding.top - e.padding.bottom, 1) : void 0;
  if ((!r || !Number.isFinite(r)) && (!i || !Number.isFinite(i)))
    return;
  const o = $c(e);
  if (o.width <= 0 || o.height <= 0)
    return;
  let a = 1;
  r && o.width > r + 0.5 && (a = Math.min(a, r / o.width)), i && o.height > i + 0.5 && (a = Math.min(a, i / o.height)), !(!Number.isFinite(a) || a >= 0.999) && Oc(t, a);
}
function $c(t) {
  let e = 0, n = 0;
  for (const r of t.paragraphs) {
    const i = Ko(r).fontSize;
    let o = Qo(r) + Math.max(r.marginRight ?? 0, 0);
    r.bullet && (o += ts(us(r, []), r, i));
    for (const l of r.runs)
      o += es(l, i);
    const a = jc(r, i), s = a + (r.spaceBefore ?? 0) + (r.spaceAfter ?? 0);
    e = Math.max(e, o), n += Math.max(s, a);
  }
  return {
    width: e,
    height: n
  };
}
function jc(t, e) {
  const n = t.runs.reduce((r, i) => Math.max(r, i.fontSize ?? e), e);
  return t.lineHeight != null ? t.lineHeightUnit === "px" ? t.lineHeight : n * t.lineHeight : n;
}
function Oc(t, e) {
  const n = Array.from(t.querySelectorAll(".pptxv-paragraph"));
  for (const i of n)
    Fe(i.style, "fontSize", e), Fe(i.style, "marginTop", e), Fe(i.style, "marginBottom", e), Fe(i.style, "paddingLeft", e), Fe(i.style, "paddingRight", e), Fe(i.style, "textIndent", e), Hc(i.style, e);
  const r = Array.from(t.querySelectorAll(".pptxv-run"));
  for (const i of r)
    Fe(i.style, "fontSize", e), Fe(i.style, "width", e), Fe(i.style, "marginLeft", e), Fe(i.style, "lineHeight", e), zc(i.style, e);
}
function Fe(t, e, n) {
  const r = t[e];
  if (typeof r != "string" || !r.endsWith("px"))
    return;
  const i = Number.parseFloat(r);
  Number.isFinite(i) && (t[e] = `${Number((i * n).toFixed(3))}px`);
}
function Hc(t, e) {
  const n = t.lineHeight;
  if (!n || !n.endsWith("px"))
    return;
  const r = Number.parseFloat(n);
  Number.isFinite(r) && (t.lineHeight = `${Number((r * e).toFixed(3))}px`);
}
function zc(t, e) {
  const n = t.letterSpacing;
  if (!n || !n.endsWith("px"))
    return;
  const r = Number.parseFloat(n);
  Number.isFinite(r) && (t.letterSpacing = `${Number((r * e).toFixed(3))}px`);
}
function Xc(t, e, n, r = 16, i = !1) {
  const o = !!(t.href || t.slideIndex != null || t.navigationAction), a = o ? document.createElement("a") : document.createElement("span");
  a.className = ["pptxv-run", o ? "pptxv-run--link" : ""].filter(Boolean).join(" ");
  const s = fs(t.text), l = s && Hn(s) ? ps(s, t.fontSize ?? r) : void 0;
  l ? (a.dataset.resolvedLabel = s, a.appendChild(l), a.style.display = "inline-flex", a.style.alignItems = "center", a.style.justifyContent = "center", a.style.lineHeight = "1") : a.textContent = t.text || " ", a instanceof HTMLAnchorElement && ds(a, t), t.color ? a.style.color = qt(t.color, t.colorAlpha) : a.style.color = e;
  const c = fr(t.fontFamily, t.bold);
  c && (a.style.fontWeight = c);
  const d = as(t.fontFamily, t.italic);
  d && (a.style.fontStyle = d);
  const u = [];
  t.underline && u.push("underline"), t.strike && u.push("line-through"), u.length && (a.style.textDecoration = u.join(" ")), t.highlightColor && (a.style.backgroundColor = qt(t.highlightColor, t.highlightAlpha)), t.fontSize && (a.style.fontSize = `${t.fontSize}px`);
  const h = Id(t.text, t.fontFamily);
  h ? a.style.fontFamily = h : t.fontFamily && (a.style.fontFamily = We(t.fontFamily, {
    sampleText: t.text,
    contextText: n
  }));
  const f = _d(t, n);
  return f && (a.style.letterSpacing = f), t.baselineShift && (a.style.verticalAlign = `${Number(t.baselineShift.toFixed(4))}em`), i && (a.style.whiteSpace = "pre"), a;
}
function Ko(t) {
  const e = /* @__PURE__ */ new Map(), n = /* @__PURE__ */ new Map();
  let r, i;
  for (const o of t.runs) {
    const a = Gc(o);
    o.fontSize != null && (r ??= o.fontSize, e.set(o.fontSize, (e.get(o.fontSize) ?? 0) + a)), o.fontFamily && (i ??= o.fontFamily, n.set(o.fontFamily, (n.get(o.fontFamily) ?? 0) + a));
  }
  return {
    fontSize: Ea(e) ?? r ?? 16,
    fontFamily: Ea(n) ?? i
  };
}
function Yc(t, e) {
  for (const n of t.runs)
    if (n.color && n.text.trim().length > 0)
      return qt(n.color, n.colorAlpha);
  for (const n of t.runs)
    if (n.color)
      return qt(n.color, n.colorAlpha);
  return e;
}
function Gc(t) {
  const e = t.text.replace(/[\n\t]/g, ""), n = e.trim().length ? e.trim() : e;
  return Math.max(Array.from(n).length, 1);
}
function Ea(t) {
  let e, n = -1;
  for (const [r, i] of t.entries())
    i > n && (e = r, n = i);
  return e;
}
function Ta(t) {
  return t.runs.map((e) => e.text).join("");
}
function Xi(t, e) {
  const n = Math.max(t.marginLeft ?? 0, 0);
  return e ? Math.max(n + Math.min(t.indent ?? 0, 0), 0) : n;
}
function Yi(t, e) {
  return e ? Math.max(t.indent ?? 0, 0) : t.indent ?? 0;
}
function Qo(t, e = !1) {
  return Xi(t, e) + Yi(t, e);
}
function Uc(t, e = !1) {
  const n = Xi(t, e), r = Math.max(Yi(t, e), 0);
  return n + r;
}
function Wc(t, e) {
  if (!t.bullet || e > 24)
    return !1;
  const n = t.marginLeft ?? 0, r = t.indent ?? 0;
  return n <= 0 || r >= 0 ? !1 : Math.abs(n + r) <= 2;
}
function Vc(t, e) {
  return !e && !!(t.bullet && t.indent != null && t.indent < 0);
}
function Jc(t, e) {
  if (!t.bullet?.char || t.bullet.autoType || e < 24)
    return !1;
  const n = bn(t.bullet.fontFamily ?? "").toLowerCase();
  return t.bullet.char === "•" && n === "arial";
}
function ts(t, e, n) {
  const r = e.indent != null && e.indent < 0 ? Math.abs(e.indent) : 0;
  return r > 0 ? Math.max(r, Pn(t, n)) : Math.max(Pn(t, n), e.bullet?.autoType ? n * 2.4 : n * 1.2);
}
function Zc(t, e, n) {
  const r = qc(n);
  for (const i of t.tabStops ?? [])
    if (i > e + 0.5)
      return Math.max(i - e, 4);
  return r;
}
function qc(t) {
  return Math.max(t * 2.6, 24);
}
function es(t, e) {
  return Pn(t.text, t.fontSize ?? e, t.fontFamily, t.bold, t.italic);
}
function Pn(t, e, n, r, i) {
  if (!t)
    return 0;
  const o = t.replace(/\n/g, ""), a = Kc(o, e, n, r, i);
  if (a != null && Number.isFinite(a) && a > 0)
    return a;
  let s = 0;
  for (const c of o)
    s += Qc(c);
  return s * (r ? 1.04 : 1) * (i ? 1.02 : 1) * e;
}
function Kc(t, e, n, r, i) {
  if (!(typeof document > "u" || typeof document.createElement != "function") && !(typeof navigator < "u" && /jsdom/i.test(navigator.userAgent)))
    try {
      const o = qo();
      if (!o)
        return;
      const a = [
        i ? "italic" : "",
        fr(n, r) ?? "400",
        `${e}px`,
        n ? We(n, {
          sampleText: t,
          contextText: t
        }) : '"Segoe UI", Arial, sans-serif'
      ].filter(Boolean).join(" ");
      return o.font = a, o.measureText(t).width;
    } catch {
      return;
    }
}
function Qc(t) {
  return t === "	" ? 0 : t === " " ? 0.33 : /[.,:;'"!|`]/.test(t) ? 0.28 : /[-_/\\(){}\[\]]/.test(t) ? 0.34 : /[A-Z0-9]/.test(t) ? 0.6 : /[a-z]/.test(t) ? 0.54 : /[\u1100-\u115F\u2E80-\uA4CF\uAC00-\uD7A3\uF900-\uFAFF\uFE10-\uFE19\uFE30-\uFE6F\uFF00-\uFF60\uFFE0-\uFFE6]/.test(t) ? 1 : 0.56;
}
function We(t, e = {}) {
  const n = bn(t), r = [], i = /* @__PURE__ */ new Set(), o = e.contextText && e.contextText.trim() ? e.contextText : e.sampleText, a = !e.symbol && pd(n) && gd(e.sampleText, e.contextText), s = (c) => {
    if (!c)
      return;
    const d = je(c);
    if (!d)
      return;
    const u = d.toLowerCase();
    i.has(u) || (i.add(u), r.push(is(d)));
  }, l = (c) => {
    for (const d of c)
      s(d);
  };
  if (s(Gi(t)), !a) {
    s(t), n !== t && s(n);
    const c = cd(n, o);
    l(c.length ? c : dc(n));
  }
  return e.emoji && l(ns), (e.symbol || Ui(n)) && l(rs), a || l(hd(n, e.sampleText)), l(td), r.join(", ");
}
function Gi(t) {
  return t && ye?.fontAliases?.get(je(t).toLowerCase()) || void 0;
}
const td = [
  "-apple-system",
  "BlinkMacSystemFont",
  "Segoe UI",
  "Roboto",
  "Helvetica Neue",
  "Arial",
  "Noto Sans",
  "sans-serif"
], ns = ["Segoe UI Emoji", "Apple Color Emoji", "Noto Color Emoji", "Noto Emoji"], rs = ["Segoe UI Symbol", "Apple Symbols", "Noto Sans Symbols 2", "Noto Sans Symbols"], ed = /* @__PURE__ */ new Set([
  "aptos",
  "aptos display",
  "aptos narrow",
  "calibri",
  "calibri light",
  "dengxian",
  "dengxian light",
  "等线",
  "等线 light",
  "绛夌嚎",
  "绛夌嚎 light"
]), Ne = [
  "Microsoft YaHei",
  "PingFang SC",
  "Hiragino Sans GB",
  "Noto Sans CJK SC",
  "Source Han Sans SC",
  "WenQuanYi Micro Hei"
], ln = [
  "SimSun",
  "Songti SC",
  "STSong",
  "Noto Serif CJK SC",
  "Source Han Serif SC"
], tn = ["Yu Gothic UI", "Yu Gothic", "Meiryo", "Hiragino Sans", "Noto Sans CJK JP"], hr = ["Malgun Gothic", "Apple SD Gothic Neo", "Noto Sans CJK KR"], nd = 400, rd = 100, id = 900, La = 5, ad = [
  { pattern: /\b(thin|hairline)\b/, scale: 0.25 },
  { pattern: /\b(extra[- ]?light|ultra[- ]?light)\b/, scale: 0.55 },
  { pattern: /\b(semi[- ]?light|demi[- ]?light)\b/, scale: 0.88 },
  { pattern: /\blight\b/, scale: 0.78 },
  { pattern: /\bmedium\b/, scale: 1.15 },
  { pattern: /\b(semi[- ]?bold|demi[- ]?bold)\b/, scale: 1.38 },
  { pattern: /\b(extra[- ]?bold|ultra[- ]?bold)\b/, scale: 2 },
  { pattern: /\b(black|heavy)\b/, scale: 2.25 },
  { pattern: /\bbold\b/, scale: 1.75 }
], od = "BESbswy1234567890", sd = 32, ld = 0.1, Fa = {
  aptos: ["Aptos", "Aptos Narrow", "Calibri"],
  "aptos display": ["Aptos Display", "Aptos", "Calibri"],
  calibri: ["Calibri", "Carlito"],
  "calibri light": ["Calibri Light", "Calibri", "Carlito"],
  roboto: ["Roboto", "Arial", "Helvetica Neue", "Helvetica", "Liberation Sans"],
  "roboto light": ["Roboto Light", "Roboto", "Arial", "Helvetica Neue", "Helvetica", "Liberation Sans"],
  "roboto medium": ["Roboto Medium", "Roboto", "Arial", "Helvetica Neue", "Helvetica", "Liberation Sans"],
  "roboto mono": ["Roboto Mono", "Cascadia Mono", "Consolas", "Courier New", "monospace"],
  "segoe ui": ["Segoe UI"],
  "segoe ui emoji": ["Segoe UI Emoji"],
  "segoe ui symbol": ["Segoe UI Symbol"],
  arial: ["Arial", "Liberation Sans"],
  tahoma: ["Tahoma"],
  verdana: ["Verdana"],
  dengxian: ["DengXian", ...Ne],
  "dengxian light": ["DengXian Light", "DengXian", ...Ne],
  等线: ["DengXian", ...Ne],
  "等线 light": ["DengXian Light", "DengXian", ...Ne],
  simsun: ["SimSun", ...ln],
  宋体: ["SimSun", ...ln],
  simhei: ["SimHei", "Microsoft YaHei", ...Ne],
  黑体: ["SimHei", "Microsoft YaHei", ...Ne],
  "microsoft yahei": ["Microsoft YaHei", ...Ne],
  微软雅黑: ["Microsoft YaHei", ...Ne],
  kaiti: ["KaiTi", "STKaiti", ...ln],
  楷体: ["KaiTi", "STKaiti", ...ln],
  fangsong: ["FangSong", "STFangsong", ...ln],
  仿宋: ["FangSong", "STFangsong", ...ln],
  meiryo: ["Meiryo", ...tn],
  "yu gothic": ["Yu Gothic", "Yu Gothic UI", ...tn],
  游ゴシック: ["Yu Gothic", "Yu Gothic UI", ...tn],
  "游ゴシック light": ["Yu Gothic Light", "Yu Gothic", ...tn],
  "ms pgothic": ["MS PGothic", ...tn],
  "ms pmincho": ["MS PMincho", "Yu Mincho", "Hiragino Mincho ProN"],
  "malgun gothic": ["Malgun Gothic", ...hr],
  "맑은 고딕": ["Malgun Gothic", ...hr],
  batang: ["Batang", "AppleMyungjo", "Noto Serif CJK KR"],
  wingdings: ["Wingdings"],
  "wingdings 2": ["Wingdings 2"],
  "wingdings 3": ["Wingdings 3"],
  webdings: ["Webdings"]
};
function cd(t, e) {
  const n = je(t).toLowerCase();
  return dd(n, e) ? [
    "Roboto Mono",
    "Roboto",
    "Segoe UI",
    "Arial",
    "Helvetica Neue",
    "Helvetica",
    "Liberation Sans",
    "Cascadia Mono",
    "Consolas",
    "Courier New",
    "monospace"
  ] : Object.prototype.hasOwnProperty.call(Fa, n) ? Fa[n] : [];
}
function dd(t, e) {
  return t !== "roboto mono" || !e?.trim() ? !1 : Wi(e) ? !0 : e.trim().split(/\s+/).filter((r) => /[A-Za-z]/.test(r)).length >= 3 && !ud(e);
}
function ud(t) {
  return /[`{}[\]();=<>/\\]|::|->|=>|\b(func|class|const|let|var|return|package|import|export)\b/i.test(t);
}
function hd(t, e) {
  const n = je(t).toLowerCase();
  if (ar(n, ["dengxian", "等线", "yahei", "微软雅黑", "simsun", "宋体", "simhei", "黑体", "kaiti", "楷体", "fangsong", "仿宋"]))
    return Ne;
  if (ar(n, ["meiryo", "yu gothic", "游ゴシック", "ms pgothic", "ms pmincho"]))
    return tn;
  if (ar(n, ["malgun gothic", "맑은 고딕", "batang"]))
    return hr;
  const r = fd(e);
  return r || [];
}
function fd(t) {
  if (t) {
    if (/[\u4E00-\u9FFF]/.test(t))
      return Ne;
    if (/[\u3040-\u30FF]/.test(t))
      return tn;
    if (/[\u1100-\u11FF\u3130-\u318F\uAC00-\uD7AF]/.test(t))
      return hr;
  }
}
function Ui(t) {
  const e = je(t).toLowerCase();
  return ar(e, ["wingdings", "webdings", "symbol"]);
}
function pd(t) {
  return ed.has(bn(t).toLowerCase());
}
function gd(t, e) {
  const n = t?.trim();
  return !!(!n || /^[\x20-\x7E]+$/.test(n) && /[A-Za-z]/.test(n) || Wi(n) && md(n));
}
function Wi(t) {
  return !!(t && /[\u4E00-\u9FFF]/.test(t));
}
function md(t) {
  return !!(t && /[A-Za-z]/.test(t));
}
function ar(t, e) {
  return e.some((n) => t.includes(n));
}
function is(t) {
  return /^(serif|sans-serif|monospace|system-ui|ui-sans-serif|cursive|fantasy|emoji|math|fangsong)$/i.test(t) || /^[A-Za-z0-9_-]+$/.test(t) ? t : `"${t.replace(/["\\]/g, "\\$&")}"`;
}
function fr(t, e = !1) {
  return e ? "700" : yd(t);
}
function yd(t) {
  const e = bn(t ?? "").toLowerCase();
  if (!e)
    return;
  const n = xd(e);
  if (n != null && !bd(t ?? e))
    return String(vd(n));
}
function xd(t) {
  for (const e of ad)
    if (e.pattern.test(t))
      return e.scale;
}
function vd(t) {
  const e = nd * t, n = Math.min(id, Math.max(rd, e));
  return Math.round(n / La) * La;
}
function bd(t) {
  const e = Array.from(
    new Set([je(t), bn(t)].filter(wd))
  );
  return e.length ? e.some((n) => Sd(n)) : !0;
}
function wd(t) {
  const e = je(t);
  return !e || e.includes(",") ? !1 : !/^(serif|sans-serif|monospace|system-ui|ui-sans-serif|cursive|fantasy|emoji|math|fangsong)$/i.test(e);
}
function Sd(t) {
  const e = ye && (ye.fontAvailability ??= /* @__PURE__ */ new Map()), n = je(t).toLowerCase(), r = e?.get(n);
  if (r != null)
    return r;
  const i = Ad(t);
  return e?.set(n, i), i;
}
function Ad(t) {
  const e = ["monospace", "serif", "sans-serif"], n = ye?.baselineWidths ?? e.map((r) => Na(r));
  return ye && (ye.baselineWidths = n), n.some((r) => r == null) ? !0 : e.some((r, i) => {
    const o = Na(`${is(t)}, ${r}`), a = n[i];
    return o != null && a != null && Math.abs(o - a) > ld;
  });
}
function Na(t) {
  if (!(typeof document > "u" || typeof document.createElement != "function"))
    try {
      const e = qo();
      return e ? (e.font = `normal 400 ${sd}px ${t}`, e.measureText(od).width) : void 0;
    } catch {
      return;
    }
}
function as(t, e = !1) {
  if (e)
    return "italic";
  const n = je(t ?? "").toLowerCase();
  if (/\bitalic\b|\boblique\b/.test(n))
    return "italic";
}
function _d(t, e) {
  const n = t.text.replace(/[\n\t]/g, "").trim();
  if (!(n.length < 2 || /\s/.test(n)) && !(!/^[\x20-\x7E]+$/.test(n) || !/[A-Za-z]/.test(n)) && !(Wi(e) && e?.trim() !== n && (e?.includes(`${n} `) || e?.includes(` ${n}`))) && !((t.fontSize ?? 0) < 16))
    return "-0.04em";
}
function kd(t) {
  switch (t) {
    case "middle":
      return "center";
    case "bottom":
      return "flex-end";
    default:
      return "flex-start";
  }
}
function Md(t) {
  switch (t) {
    case "middle":
      return "middle";
    case "bottom":
      return "bottom";
    default:
      return "top";
  }
}
function os(t) {
  if (t.type === "none" || t.type === "picture")
    return "transparent";
  if (t.type === "pattern")
    return qt(t.backgroundColor ?? "#FFFFFF", t.backgroundAlpha);
  if (t.type === "gradient" && t.stops?.length) {
    const e = Cd(t.stops);
    if (t.gradientType === "path") {
      if (t.gradientPath === "rect") {
        const i = Ra(t.angle ?? 0);
        return `linear-gradient(${Number(i.toFixed(3))}deg, ${e})`;
      }
      const r = ls(t);
      return `radial-gradient(circle${r ? ` at ${r.x}% ${r.y}%` : ""}, ${e})`;
    }
    const n = Ra(t.angle ?? 0);
    return `linear-gradient(${Number(n.toFixed(3))}deg, ${e})`;
  }
  return t.color ? qt(t.color, t.alpha) : "transparent";
}
function qt(t, e) {
  if (e == null)
    return t;
  const [n, r, i] = ji(t);
  return `rgba(${n}, ${r}, ${i}, ${e})`;
}
function ss(t) {
  return !t?.color || t.color === "transparent" || t.alpha != null && t.alpha <= 0 ? "transparent" : qt(t.color, t.alpha);
}
function Ra(t) {
  return ((90 - t) % 360 + 360) % 360;
}
function Cd(t) {
  return t.map((e) => `${qt(e.color, e.alpha)} ${Number((e.position * 100).toFixed(3))}%`).join(", ");
}
function ls(t) {
  if (t.type !== "gradient" || t.gradientType !== "path")
    return;
  const e = t.gradientTileRect;
  if (!e)
    return;
  const n = e.left < 0 ? 0 : e.right < 0 ? 100 : 50, r = e.top < 0 ? 0 : e.bottom < 0 ? 100 : 50;
  if (!(n === 50 && r === 50))
    return { x: n, y: r };
}
function Ed(t) {
  const e = qt(t.foregroundColor ?? "#111827", t.foregroundAlpha), n = qt(t.backgroundColor ?? "#FFFFFF", t.backgroundAlpha);
  switch (t.pattern) {
    case "horz":
      return {
        color: n,
        image: `repeating-linear-gradient(180deg, ${e} 0 2px, ${n} 2px 8px)`
      };
    case "vert":
      return {
        color: n,
        image: `repeating-linear-gradient(90deg, ${e} 0 2px, ${n} 2px 8px)`
      };
    case "ltDnDiag":
      return {
        color: n,
        image: `repeating-linear-gradient(45deg, ${e} 0 2px, ${n} 2px 10px)`
      };
    case "ltUpDiag":
      return {
        color: n,
        image: `repeating-linear-gradient(135deg, ${e} 0 2px, ${n} 2px 10px)`
      };
    case "diagCross":
      return {
        color: n,
        image: `repeating-linear-gradient(45deg, ${e} 0 2px, transparent 2px 10px), repeating-linear-gradient(135deg, ${e} 0 2px, transparent 2px 10px)`
      };
    case "smGrid":
      return {
        color: n,
        image: `repeating-linear-gradient(0deg, ${e} 0 1px, transparent 1px 8px), repeating-linear-gradient(90deg, ${e} 0 1px, transparent 1px 8px)`
      };
    case "lgGrid":
      return {
        color: n,
        image: `repeating-linear-gradient(0deg, ${e} 0 2px, transparent 2px 14px), repeating-linear-gradient(90deg, ${e} 0 2px, transparent 2px 14px)`
      };
    case "pct10":
      return me(e, n, 5, 0.65);
    case "pct20":
      return me(e, n, 10, 1.75);
    case "pct25":
      return me(e, n, 9, 1.9);
    case "pct30":
      return me(e, n, 8, 2);
    case "pct40":
      return me(e, n, 8, 2.35);
    case "pct50":
      return me(e, n, 7, 2.4);
    case "pct60":
      return me(e, n, 6, 2.45);
    case "pct70":
      return me(e, n, 5, 2.55);
    case "pct75":
      return me(e, n, 5, 2.7);
    case "pct80":
      return me(e, n, 4, 2.75);
    case "pct90":
      return me(e, n, 4, 3);
    case "pct5":
      return me(e, n, 4, 0.45);
    case "solidDmnd":
      return Td(
        `<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8" viewBox="0 0 8 8">
          <rect width="8" height="8" fill="${n}"/>
          <polygon points="4,1.5 6.5,4 4,6.5 1.5,4" fill="${e}"/>
        </svg>`,
        n,
        8
      );
    default:
      return me(e, n, 4, 0.45);
  }
}
function me(t, e, n, r) {
  return {
    color: e,
    image: `radial-gradient(circle, ${t} 0 ${r}px, transparent ${r}px)`,
    size: `${n}px ${n}px`,
    repeat: "repeat",
    position: "0 0"
  };
}
function Td(t, e, n) {
  return {
    color: e,
    image: `url("data:image/svg+xml,${encodeURIComponent(t)}")`,
    size: `${n}px ${n}px`,
    repeat: "repeat",
    position: "0 0"
  };
}
function Ld(t, e) {
  if (!e)
    return;
  const n = [
    ["top", e.top],
    ["right", e.right],
    ["bottom", e.bottom],
    ["left", e.left]
  ];
  for (const [r, i] of n)
    i && t.style.setProperty(`border-${r}`, cs(i));
}
function cs(t) {
  const e = t.width ?? 1, n = ss(t);
  if (e <= 0 || n === "transparent")
    return "0px solid transparent";
  const r = Fd(t.compound) ?? Nd(t.dash);
  return `${Number(e.toFixed(3))}px ${r} ${n}`;
}
function Fd(t) {
  switch (t) {
    case "double":
    case "thickThin":
    case "thinThick":
    case "triple":
      return "double";
    default:
      return;
  }
}
function Nd(t) {
  switch (t) {
    case "dot":
    case "sysDot":
      return "dotted";
    case "dash":
    case "sysDash":
    case "lgDash":
    case "dashDot":
    case "sysDashDot":
    case "lgDashDot":
    case "lgDashDotDot":
    case "sysDashDotDot":
      return "dashed";
    default:
      return "solid";
  }
}
function ds(t, e) {
  if (e.href && /^(?:javascript|vbscript|data):/i.test(e.href.replace(/[\u0000-\u0020\u007f]/g, ""))) {
    t.removeAttribute("href"), t.setAttribute("aria-disabled", "true");
    return;
  }
  t.href = e.href ?? (e.slideIndex != null ? `#slide-${e.slideIndex + 1}` : `#action-${e.navigationAction ?? "link"}`), e.href ? (t.target = "_blank", t.rel = "noreferrer noopener", t.setAttribute("referrerpolicy", "no-referrer")) : (t.removeAttribute("target"), t.removeAttribute("rel"), t.removeAttribute("referrerpolicy")), e.slideIndex != null && (t.dataset.slideIndex = String(e.slideIndex)), e.navigationAction && (t.dataset.slideAction = e.navigationAction);
}
function us(t, e) {
  if (!t.bullet)
    return "";
  if (t.bullet.char)
    return jd(t.bullet.char, t.bullet.fontFamily);
  if (!t.bullet.autoType)
    return "";
  const n = Math.max(0, t.level ?? 0);
  e.length = n + 1;
  const r = Math.max(1, t.bullet.startAt ?? 1), i = e[n] == null ? r : e[n] + 1;
  return e[n] = i, $d(i, t.bullet.autoType);
}
function Rd(t, e) {
  return t.bullet && t.bullet.color ? qt(t.bullet.color, t.bullet.colorAlpha) : e;
}
function Bd(t, e) {
  if (!t.bullet)
    return;
  const n = t.bullet.fontFamily;
  if (Hn(e) && !(Gi(n) && Ba(t, e)))
    return hs(e);
  if (!(!n || !Ba(t, e)))
    return We(n, {
      symbol: !0,
      sampleText: e
    });
}
function Ba(t, e) {
  const n = t.bullet?.fontFamily;
  if (!n)
    return !1;
  const r = t.bullet?.char;
  return r && r !== e ? !1 : !Hn(e) || !Ui(n);
}
function Hn(t) {
  return t ? /^[\u2022\u25A0-\u25FF\u2713-\u2714\u27A2\u2460-\u2473\u2474-\u2487\u2488-\u249B]+[.)、．。]?$/.test(t) : !1;
}
function hs(t) {
  return We(rs[0], {
    symbol: !0,
    sampleText: t
  });
}
function fs(t) {
  const e = t.trim();
  if (!(!e || e !== t) && (Hn(e) || mi(e)))
    return e;
}
function Id(t, e) {
  const n = fs(t);
  if (n) {
    if (e && Gi(e))
      return We(e, { emoji: mi(n), symbol: !0, sampleText: n });
    if (mi(n)) {
      const r = e && uc(e).script === "emoji" ? e : ns[0];
      return We(r, { emoji: !0, sampleText: n });
    }
    if (Hn(n) || Ui(e ?? ""))
      return hs(n);
  }
}
function mi(t) {
  for (const e of t) {
    const n = e.codePointAt(0) ?? 0;
    if (n === 65039 || n === 8205 || n >= 126976)
      return !0;
    if (n >= 9728 && n <= 9983 || n >= 9984 && n <= 10175)
      return t.includes("️");
  }
  return !1;
}
function Dd(t, e) {
  return ps(t, e);
}
function ps(t, e) {
  const n = Pd(t);
  if (!n)
    return;
  const r = Number(Math.max(e * 0.92, 12).toFixed(3)), i = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  i.setAttribute("viewBox", "0 0 16 16"), i.setAttribute("width", String(r)), i.setAttribute("height", String(r)), i.setAttribute("aria-hidden", "true"), i.style.display = "block", i.style.flex = "0 0 auto", i.style.overflow = "visible";
  const o = (a) => {
    a.setAttribute("fill", "currentColor"), i.appendChild(a);
  };
  switch (n) {
    case "square": {
      const a = document.createElementNS("http://www.w3.org/2000/svg", "rect");
      a.setAttribute("x", "2"), a.setAttribute("y", "2"), a.setAttribute("width", "12"), a.setAttribute("height", "12"), o(a);
      break;
    }
    case "circle": {
      const a = document.createElementNS("http://www.w3.org/2000/svg", "circle");
      a.setAttribute("cx", "8"), a.setAttribute("cy", "8"), a.setAttribute("r", "6"), o(a);
      break;
    }
    case "circleOutline": {
      const a = document.createElementNS("http://www.w3.org/2000/svg", "circle");
      a.setAttribute("cx", "8"), a.setAttribute("cy", "8"), a.setAttribute("r", "5.6"), a.setAttribute("fill", "none"), a.setAttribute("stroke", "currentColor"), a.setAttribute("stroke-width", "1.65"), i.appendChild(a);
      break;
    }
    case "diamond": {
      const a = document.createElementNS("http://www.w3.org/2000/svg", "polygon");
      a.setAttribute("points", "8,1.5 14.5,8 8,14.5 1.5,8"), o(a);
      break;
    }
    case "squareOutline": {
      const a = document.createElementNS("http://www.w3.org/2000/svg", "rect");
      a.setAttribute("x", "2.25"), a.setAttribute("y", "2.25"), a.setAttribute("width", "11.5"), a.setAttribute("height", "11.5"), a.setAttribute("fill", "none"), a.setAttribute("stroke", "currentColor"), a.setAttribute("stroke-width", "1.75"), i.appendChild(a);
      break;
    }
    case "check": {
      const a = document.createElementNS("http://www.w3.org/2000/svg", "path");
      a.setAttribute("d", "M 2.5 8.5 L 6.4 12.2 L 13.5 3.6"), a.setAttribute("fill", "none"), a.setAttribute("stroke", "currentColor"), a.setAttribute("stroke-width", "2.2"), a.setAttribute("stroke-linecap", "round"), a.setAttribute("stroke-linejoin", "round"), i.appendChild(a);
      break;
    }
    case "arrow": {
      const a = document.createElementNS("http://www.w3.org/2000/svg", "path");
      a.setAttribute("d", "M 1.5 8 L 9.5 8 L 9.5 4.6 L 14.5 8 L 9.5 11.4 L 9.5 8.9 L 1.5 8.9 Z"), o(a);
      break;
    }
  }
  return i;
}
function Pd(t) {
  switch (t) {
    case "■":
      return "square";
    case "●":
      return "circle";
    case "○":
      return "circleOutline";
    case "◆":
      return "diamond";
    case "□":
      return "squareOutline";
    case "✔":
      return "check";
    case "➢":
      return "arrow";
    default:
      return;
  }
}
function $d(t, e) {
  switch (e) {
    case "circleNumDbPlain":
      return Yd(t);
    case "ea1JpnChsDbPeriod":
      return `${Gd(t)}.`;
    case "arabicPlain":
      return `${t}`;
    case "arabicParenR":
      return `${t})`;
    case "arabicParenBoth":
      return `(${t})`;
    case "alphaLcParenR":
      return `${cn(t).toLowerCase()})`;
    case "alphaLcParenBoth":
      return `(${cn(t).toLowerCase()})`;
    case "alphaLcPeriod":
      return `${cn(t).toLowerCase()}.`;
    case "alphaUcParenR":
      return `${cn(t)})`;
    case "alphaUcParenBoth":
      return `(${cn(t)})`;
    case "alphaUcPeriod":
      return `${cn(t)}.`;
    case "romanLcParenR":
      return `${dn(t).toLowerCase()})`;
    case "romanLcParenBoth":
      return `(${dn(t).toLowerCase()})`;
    case "romanLcPeriod":
      return `${dn(t).toLowerCase()}.`;
    case "romanUcParenR":
      return `${dn(t)})`;
    case "romanUcParenBoth":
      return `(${dn(t)})`;
    case "romanUcPeriod":
      return `${dn(t)}.`;
    case "arabicPeriod":
    default:
      return `${t}.`;
  }
}
function jd(t, e) {
  const n = bn(e ?? "").toLowerCase();
  return n.includes("wingdings") ? Od(t) : n.includes("webdings") ? Hd(t) : t;
}
function Od(t) {
  switch (t) {
    case "n":
      return "■";
    case "l":
      return "●";
    case "u":
      return "◆";
    case "p":
      return "□";
    case "ü":
      return "✔";
    case "Ø":
      return "➢";
    default:
      return zd[t] ?? t;
  }
}
function Hd(t) {
  switch (t) {
    case "8":
      return "•";
    case "=":
      return "■";
    case ">":
      return "◆";
    default:
      return Xd[t] ?? t;
  }
}
const zd = {
  n: "■",
  l: "●",
  u: "◆",
  p: "□",
  ü: "✓",
  Ø: "➔"
}, Xd = {
  8: "•",
  "=": "■",
  ">": "◆"
};
function Yd(t) {
  return [
    "",
    "①",
    "②",
    "③",
    "④",
    "⑤",
    "⑥",
    "⑦",
    "⑧",
    "⑨",
    "⑩",
    "⑪",
    "⑫",
    "⑬",
    "⑭",
    "⑮",
    "⑯",
    "⑰",
    "⑱",
    "⑲",
    "⑳"
  ][t] ?? `${t}`;
}
function Gd(t) {
  const e = ["零", "一", "二", "三", "四", "五", "六", "七", "八", "九"];
  if (t <= 0)
    return `${t}`;
  if (t < 10)
    return e[t];
  if (t === 10)
    return "十";
  if (t < 20)
    return `十${e[t % 10]}`;
  if (t < 100) {
    const n = Math.floor(t / 10), r = t % 10;
    return `${e[n]}十${r ? e[r] : ""}`;
  }
  return `${t}`;
}
function _e(t) {
  return `${Number(t.toFixed(6))}%`;
}
function Ia(t) {
  return t.replace(/["\\]/g, "\\$&");
}
function cn(t) {
  let e = Math.max(1, Math.floor(t)), n = "";
  for (; e > 0; )
    e -= 1, n = String.fromCharCode(65 + e % 26) + n, e = Math.floor(e / 26);
  return n || "A";
}
function dn(t) {
  const e = [
    [1e3, "M"],
    [900, "CM"],
    [500, "D"],
    [400, "CD"],
    [100, "C"],
    [90, "XC"],
    [50, "L"],
    [40, "XL"],
    [10, "X"],
    [9, "IX"],
    [5, "V"],
    [4, "IV"],
    [1, "I"]
  ];
  let n = Math.max(1, Math.floor(t)), r = "";
  for (const [i, o] of e)
    for (; n >= i; )
      r += o, n -= i;
  return r || "I";
}
var gs = { exports: {} }, Ur = {}, Da;
function Ve() {
  return Da || (Da = 1, function(t) {
    var e = typeof Uint8Array < "u" && typeof Uint16Array < "u" && typeof Int32Array < "u";
    function n(o, a) {
      return Object.prototype.hasOwnProperty.call(o, a);
    }
    t.assign = function(o) {
      for (var a = Array.prototype.slice.call(arguments, 1); a.length; ) {
        var s = a.shift();
        if (s) {
          if (typeof s != "object")
            throw new TypeError(s + "must be non-object");
          for (var l in s)
            n(s, l) && (o[l] = s[l]);
        }
      }
      return o;
    }, t.shrinkBuf = function(o, a) {
      return o.length === a ? o : o.subarray ? o.subarray(0, a) : (o.length = a, o);
    };
    var r = {
      arraySet: function(o, a, s, l, c) {
        if (a.subarray && o.subarray) {
          o.set(a.subarray(s, s + l), c);
          return;
        }
        for (var d = 0; d < l; d++)
          o[c + d] = a[s + d];
      },
      // Join array of chunks to single array.
      flattenChunks: function(o) {
        var a, s, l, c, d, u;
        for (l = 0, a = 0, s = o.length; a < s; a++)
          l += o[a].length;
        for (u = new Uint8Array(l), c = 0, a = 0, s = o.length; a < s; a++)
          d = o[a], u.set(d, c), c += d.length;
        return u;
      }
    }, i = {
      arraySet: function(o, a, s, l, c) {
        for (var d = 0; d < l; d++)
          o[c + d] = a[s + d];
      },
      // Join array of chunks to single array.
      flattenChunks: function(o) {
        return [].concat.apply([], o);
      }
    };
    t.setTyped = function(o) {
      o ? (t.Buf8 = Uint8Array, t.Buf16 = Uint16Array, t.Buf32 = Int32Array, t.assign(t, r)) : (t.Buf8 = Array, t.Buf16 = Array, t.Buf32 = Array, t.assign(t, i));
    }, t.setTyped(e);
  }(Ur)), Ur;
}
var un = {}, ke = {}, Ze = {}, Pa;
function Ud() {
  if (Pa) return Ze;
  Pa = 1;
  var t = Ve(), e = 4, n = 0, r = 1, i = 2;
  function o(S) {
    for (var N = S.length; --N >= 0; )
      S[N] = 0;
  }
  var a = 0, s = 1, l = 2, c = 3, d = 258, u = 29, h = 256, f = h + 1 + u, v = 30, y = 19, x = 2 * f + 1, b = 15, w = 16, m = 7, A = 256, k = 16, E = 17, T = 18, L = (
    /* extra bits for each length code */
    [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0]
  ), P = (
    /* extra bits for each distance code */
    [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13]
  ), R = (
    /* extra bits for each bit length code */
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 3, 7]
  ), B = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15], W = 512, H = new Array((f + 2) * 2);
  o(H);
  var q = new Array(v * 2);
  o(q);
  var Q = new Array(W);
  o(Q);
  var lt = new Array(d - c + 1);
  o(lt);
  var st = new Array(u);
  o(st);
  var J = new Array(v);
  o(J);
  function et(S, N, tt, G, F) {
    this.static_tree = S, this.extra_bits = N, this.extra_base = tt, this.elems = G, this.max_length = F, this.has_stree = S && S.length;
  }
  var ft, ot, mt;
  function V(S, N) {
    this.dyn_tree = S, this.max_code = 0, this.stat_desc = N;
  }
  function vt(S) {
    return S < 256 ? Q[S] : Q[256 + (S >>> 7)];
  }
  function pt(S, N) {
    S.pending_buf[S.pending++] = N & 255, S.pending_buf[S.pending++] = N >>> 8 & 255;
  }
  function bt(S, N, tt) {
    S.bi_valid > w - tt ? (S.bi_buf |= N << S.bi_valid & 65535, pt(S, S.bi_buf), S.bi_buf = N >> w - S.bi_valid, S.bi_valid += tt - w) : (S.bi_buf |= N << S.bi_valid & 65535, S.bi_valid += tt);
  }
  function _t(S, N, tt) {
    bt(
      S,
      tt[N * 2],
      tt[N * 2 + 1]
      /*.Len*/
    );
  }
  function Ft(S, N) {
    var tt = 0;
    do
      tt |= S & 1, S >>>= 1, tt <<= 1;
    while (--N > 0);
    return tt >>> 1;
  }
  function I(S) {
    S.bi_valid === 16 ? (pt(S, S.bi_buf), S.bi_buf = 0, S.bi_valid = 0) : S.bi_valid >= 8 && (S.pending_buf[S.pending++] = S.bi_buf & 255, S.bi_buf >>= 8, S.bi_valid -= 8);
  }
  function $(S, N) {
    var tt = N.dyn_tree, G = N.max_code, F = N.stat_desc.static_tree, U = N.stat_desc.has_stree, _ = N.stat_desc.extra_bits, it = N.stat_desc.extra_base, yt = N.stat_desc.max_length, p, K, nt, M, D, Z, Et = 0;
    for (M = 0; M <= b; M++)
      S.bl_count[M] = 0;
    for (tt[S.heap[S.heap_max] * 2 + 1] = 0, p = S.heap_max + 1; p < x; p++)
      K = S.heap[p], M = tt[tt[K * 2 + 1] * 2 + 1] + 1, M > yt && (M = yt, Et++), tt[K * 2 + 1] = M, !(K > G) && (S.bl_count[M]++, D = 0, K >= it && (D = _[K - it]), Z = tt[K * 2], S.opt_len += Z * (M + D), U && (S.static_len += Z * (F[K * 2 + 1] + D)));
    if (Et !== 0) {
      do {
        for (M = yt - 1; S.bl_count[M] === 0; )
          M--;
        S.bl_count[M]--, S.bl_count[M + 1] += 2, S.bl_count[yt]--, Et -= 2;
      } while (Et > 0);
      for (M = yt; M !== 0; M--)
        for (K = S.bl_count[M]; K !== 0; )
          nt = S.heap[--p], !(nt > G) && (tt[nt * 2 + 1] !== M && (S.opt_len += (M - tt[nt * 2 + 1]) * tt[nt * 2], tt[nt * 2 + 1] = M), K--);
    }
  }
  function j(S, N, tt) {
    var G = new Array(b + 1), F = 0, U, _;
    for (U = 1; U <= b; U++)
      G[U] = F = F + tt[U - 1] << 1;
    for (_ = 0; _ <= N; _++) {
      var it = S[_ * 2 + 1];
      it !== 0 && (S[_ * 2] = Ft(G[it]++, it));
    }
  }
  function ut() {
    var S, N, tt, G, F, U = new Array(b + 1);
    for (tt = 0, G = 0; G < u - 1; G++)
      for (st[G] = tt, S = 0; S < 1 << L[G]; S++)
        lt[tt++] = G;
    for (lt[tt - 1] = G, F = 0, G = 0; G < 16; G++)
      for (J[G] = F, S = 0; S < 1 << P[G]; S++)
        Q[F++] = G;
    for (F >>= 7; G < v; G++)
      for (J[G] = F << 7, S = 0; S < 1 << P[G] - 7; S++)
        Q[256 + F++] = G;
    for (N = 0; N <= b; N++)
      U[N] = 0;
    for (S = 0; S <= 143; )
      H[S * 2 + 1] = 8, S++, U[8]++;
    for (; S <= 255; )
      H[S * 2 + 1] = 9, S++, U[9]++;
    for (; S <= 279; )
      H[S * 2 + 1] = 7, S++, U[7]++;
    for (; S <= 287; )
      H[S * 2 + 1] = 8, S++, U[8]++;
    for (j(H, f + 1, U), S = 0; S < v; S++)
      q[S * 2 + 1] = 5, q[S * 2] = Ft(S, 5);
    ft = new et(H, L, h + 1, f, b), ot = new et(q, P, 0, v, b), mt = new et(new Array(0), R, 0, y, m);
  }
  function O(S) {
    var N;
    for (N = 0; N < f; N++)
      S.dyn_ltree[N * 2] = 0;
    for (N = 0; N < v; N++)
      S.dyn_dtree[N * 2] = 0;
    for (N = 0; N < y; N++)
      S.bl_tree[N * 2] = 0;
    S.dyn_ltree[A * 2] = 1, S.opt_len = S.static_len = 0, S.last_lit = S.matches = 0;
  }
  function wt(S) {
    S.bi_valid > 8 ? pt(S, S.bi_buf) : S.bi_valid > 0 && (S.pending_buf[S.pending++] = S.bi_buf), S.bi_buf = 0, S.bi_valid = 0;
  }
  function z(S, N, tt, G) {
    wt(S), pt(S, tt), pt(S, ~tt), t.arraySet(S.pending_buf, S.window, N, tt, S.pending), S.pending += tt;
  }
  function at(S, N, tt, G) {
    var F = N * 2, U = tt * 2;
    return S[F] < S[U] || S[F] === S[U] && G[N] <= G[tt];
  }
  function ct(S, N, tt) {
    for (var G = S.heap[tt], F = tt << 1; F <= S.heap_len && (F < S.heap_len && at(N, S.heap[F + 1], S.heap[F], S.depth) && F++, !at(N, G, S.heap[F], S.depth)); )
      S.heap[tt] = S.heap[F], tt = F, F <<= 1;
    S.heap[tt] = G;
  }
  function rt(S, N, tt) {
    var G, F, U = 0, _, it;
    if (S.last_lit !== 0)
      do
        G = S.pending_buf[S.d_buf + U * 2] << 8 | S.pending_buf[S.d_buf + U * 2 + 1], F = S.pending_buf[S.l_buf + U], U++, G === 0 ? _t(S, F, N) : (_ = lt[F], _t(S, _ + h + 1, N), it = L[_], it !== 0 && (F -= st[_], bt(S, F, it)), G--, _ = vt(G), _t(S, _, tt), it = P[_], it !== 0 && (G -= J[_], bt(S, G, it)));
      while (U < S.last_lit);
    _t(S, A, N);
  }
  function xt(S, N) {
    var tt = N.dyn_tree, G = N.stat_desc.static_tree, F = N.stat_desc.has_stree, U = N.stat_desc.elems, _, it, yt = -1, p;
    for (S.heap_len = 0, S.heap_max = x, _ = 0; _ < U; _++)
      tt[_ * 2] !== 0 ? (S.heap[++S.heap_len] = yt = _, S.depth[_] = 0) : tt[_ * 2 + 1] = 0;
    for (; S.heap_len < 2; )
      p = S.heap[++S.heap_len] = yt < 2 ? ++yt : 0, tt[p * 2] = 1, S.depth[p] = 0, S.opt_len--, F && (S.static_len -= G[p * 2 + 1]);
    for (N.max_code = yt, _ = S.heap_len >> 1; _ >= 1; _--)
      ct(S, tt, _);
    p = U;
    do
      _ = S.heap[
        1
        /*SMALLEST*/
      ], S.heap[
        1
        /*SMALLEST*/
      ] = S.heap[S.heap_len--], ct(
        S,
        tt,
        1
        /*SMALLEST*/
      ), it = S.heap[
        1
        /*SMALLEST*/
      ], S.heap[--S.heap_max] = _, S.heap[--S.heap_max] = it, tt[p * 2] = tt[_ * 2] + tt[it * 2], S.depth[p] = (S.depth[_] >= S.depth[it] ? S.depth[_] : S.depth[it]) + 1, tt[_ * 2 + 1] = tt[it * 2 + 1] = p, S.heap[
        1
        /*SMALLEST*/
      ] = p++, ct(
        S,
        tt,
        1
        /*SMALLEST*/
      );
    while (S.heap_len >= 2);
    S.heap[--S.heap_max] = S.heap[
      1
      /*SMALLEST*/
    ], $(S, N), j(tt, yt, S.bl_count);
  }
  function kt(S, N, tt) {
    var G, F = -1, U, _ = N[0 * 2 + 1], it = 0, yt = 7, p = 4;
    for (_ === 0 && (yt = 138, p = 3), N[(tt + 1) * 2 + 1] = 65535, G = 0; G <= tt; G++)
      U = _, _ = N[(G + 1) * 2 + 1], !(++it < yt && U === _) && (it < p ? S.bl_tree[U * 2] += it : U !== 0 ? (U !== F && S.bl_tree[U * 2]++, S.bl_tree[k * 2]++) : it <= 10 ? S.bl_tree[E * 2]++ : S.bl_tree[T * 2]++, it = 0, F = U, _ === 0 ? (yt = 138, p = 3) : U === _ ? (yt = 6, p = 3) : (yt = 7, p = 4));
  }
  function Nt(S, N, tt) {
    var G, F = -1, U, _ = N[0 * 2 + 1], it = 0, yt = 7, p = 4;
    for (_ === 0 && (yt = 138, p = 3), G = 0; G <= tt; G++)
      if (U = _, _ = N[(G + 1) * 2 + 1], !(++it < yt && U === _)) {
        if (it < p)
          do
            _t(S, U, S.bl_tree);
          while (--it !== 0);
        else U !== 0 ? (U !== F && (_t(S, U, S.bl_tree), it--), _t(S, k, S.bl_tree), bt(S, it - 3, 2)) : it <= 10 ? (_t(S, E, S.bl_tree), bt(S, it - 3, 3)) : (_t(S, T, S.bl_tree), bt(S, it - 11, 7));
        it = 0, F = U, _ === 0 ? (yt = 138, p = 3) : U === _ ? (yt = 6, p = 3) : (yt = 7, p = 4);
      }
  }
  function jt(S) {
    var N;
    for (kt(S, S.dyn_ltree, S.l_desc.max_code), kt(S, S.dyn_dtree, S.d_desc.max_code), xt(S, S.bl_desc), N = y - 1; N >= 3 && S.bl_tree[B[N] * 2 + 1] === 0; N--)
      ;
    return S.opt_len += 3 * (N + 1) + 5 + 5 + 4, N;
  }
  function le(S, N, tt, G) {
    var F;
    for (bt(S, N - 257, 5), bt(S, tt - 1, 5), bt(S, G - 4, 4), F = 0; F < G; F++)
      bt(S, S.bl_tree[B[F] * 2 + 1], 3);
    Nt(S, S.dyn_ltree, N - 1), Nt(S, S.dyn_dtree, tt - 1);
  }
  function Ut(S) {
    var N = 4093624447, tt;
    for (tt = 0; tt <= 31; tt++, N >>>= 1)
      if (N & 1 && S.dyn_ltree[tt * 2] !== 0)
        return n;
    if (S.dyn_ltree[9 * 2] !== 0 || S.dyn_ltree[10 * 2] !== 0 || S.dyn_ltree[13 * 2] !== 0)
      return r;
    for (tt = 32; tt < h; tt++)
      if (S.dyn_ltree[tt * 2] !== 0)
        return r;
    return n;
  }
  var Rt = !1;
  function ce(S) {
    Rt || (ut(), Rt = !0), S.l_desc = new V(S.dyn_ltree, ft), S.d_desc = new V(S.dyn_dtree, ot), S.bl_desc = new V(S.bl_tree, mt), S.bi_buf = 0, S.bi_valid = 0, O(S);
  }
  function re(S, N, tt, G) {
    bt(S, (a << 1) + (G ? 1 : 0), 3), z(S, N, tt);
  }
  function Ot(S) {
    bt(S, s << 1, 3), _t(S, A, H), I(S);
  }
  function Lt(S, N, tt, G) {
    var F, U, _ = 0;
    S.level > 0 ? (S.strm.data_type === i && (S.strm.data_type = Ut(S)), xt(S, S.l_desc), xt(S, S.d_desc), _ = jt(S), F = S.opt_len + 3 + 7 >>> 3, U = S.static_len + 3 + 7 >>> 3, U <= F && (F = U)) : F = U = tt + 5, tt + 4 <= F && N !== -1 ? re(S, N, tt, G) : S.strategy === e || U === F ? (bt(S, (s << 1) + (G ? 1 : 0), 3), rt(S, H, q)) : (bt(S, (l << 1) + (G ? 1 : 0), 3), le(S, S.l_desc.max_code + 1, S.d_desc.max_code + 1, _ + 1), rt(S, S.dyn_ltree, S.dyn_dtree)), O(S), G && wt(S);
  }
  function ht(S, N, tt) {
    return S.pending_buf[S.d_buf + S.last_lit * 2] = N >>> 8 & 255, S.pending_buf[S.d_buf + S.last_lit * 2 + 1] = N & 255, S.pending_buf[S.l_buf + S.last_lit] = tt & 255, S.last_lit++, N === 0 ? S.dyn_ltree[tt * 2]++ : (S.matches++, N--, S.dyn_ltree[(lt[tt] + h + 1) * 2]++, S.dyn_dtree[vt(N) * 2]++), S.last_lit === S.lit_bufsize - 1;
  }
  return Ze._tr_init = ce, Ze._tr_stored_block = re, Ze._tr_flush_block = Lt, Ze._tr_tally = ht, Ze._tr_align = Ot, Ze;
}
var Wr, $a;
function ms() {
  if ($a) return Wr;
  $a = 1;
  function t(e, n, r, i) {
    for (var o = e & 65535 | 0, a = e >>> 16 & 65535 | 0, s = 0; r !== 0; ) {
      s = r > 2e3 ? 2e3 : r, r -= s;
      do
        o = o + n[i++] | 0, a = a + o | 0;
      while (--s);
      o %= 65521, a %= 65521;
    }
    return o | a << 16 | 0;
  }
  return Wr = t, Wr;
}
var Vr, ja;
function ys() {
  if (ja) return Vr;
  ja = 1;
  function t() {
    for (var r, i = [], o = 0; o < 256; o++) {
      r = o;
      for (var a = 0; a < 8; a++)
        r = r & 1 ? 3988292384 ^ r >>> 1 : r >>> 1;
      i[o] = r;
    }
    return i;
  }
  var e = t();
  function n(r, i, o, a) {
    var s = e, l = a + o;
    r ^= -1;
    for (var c = a; c < l; c++)
      r = r >>> 8 ^ s[(r ^ i[c]) & 255];
    return r ^ -1;
  }
  return Vr = n, Vr;
}
var Jr, Oa;
function Vi() {
  return Oa || (Oa = 1, Jr = {
    2: "need dictionary",
    /* Z_NEED_DICT       2  */
    1: "stream end",
    /* Z_STREAM_END      1  */
    0: "",
    /* Z_OK              0  */
    "-1": "file error",
    /* Z_ERRNO         (-1) */
    "-2": "stream error",
    /* Z_STREAM_ERROR  (-2) */
    "-3": "data error",
    /* Z_DATA_ERROR    (-3) */
    "-4": "insufficient memory",
    /* Z_MEM_ERROR     (-4) */
    "-5": "buffer error",
    /* Z_BUF_ERROR     (-5) */
    "-6": "incompatible version"
    /* Z_VERSION_ERROR (-6) */
  }), Jr;
}
var Ha;
function Wd() {
  if (Ha) return ke;
  Ha = 1;
  var t = Ve(), e = Ud(), n = ms(), r = ys(), i = Vi(), o = 0, a = 1, s = 3, l = 4, c = 5, d = 0, u = 1, h = -2, f = -3, v = -5, y = -1, x = 1, b = 2, w = 3, m = 4, A = 0, k = 2, E = 8, T = 9, L = 15, P = 8, R = 29, B = 256, W = B + 1 + R, H = 30, q = 19, Q = 2 * W + 1, lt = 15, st = 3, J = 258, et = J + st + 1, ft = 32, ot = 42, mt = 69, V = 73, vt = 91, pt = 103, bt = 113, _t = 666, Ft = 1, I = 2, $ = 3, j = 4, ut = 3;
  function O(p, K) {
    return p.msg = i[K], K;
  }
  function wt(p) {
    return (p << 1) - (p > 4 ? 9 : 0);
  }
  function z(p) {
    for (var K = p.length; --K >= 0; )
      p[K] = 0;
  }
  function at(p) {
    var K = p.state, nt = K.pending;
    nt > p.avail_out && (nt = p.avail_out), nt !== 0 && (t.arraySet(p.output, K.pending_buf, K.pending_out, nt, p.next_out), p.next_out += nt, K.pending_out += nt, p.total_out += nt, p.avail_out -= nt, K.pending -= nt, K.pending === 0 && (K.pending_out = 0));
  }
  function ct(p, K) {
    e._tr_flush_block(p, p.block_start >= 0 ? p.block_start : -1, p.strstart - p.block_start, K), p.block_start = p.strstart, at(p.strm);
  }
  function rt(p, K) {
    p.pending_buf[p.pending++] = K;
  }
  function xt(p, K) {
    p.pending_buf[p.pending++] = K >>> 8 & 255, p.pending_buf[p.pending++] = K & 255;
  }
  function kt(p, K, nt, M) {
    var D = p.avail_in;
    return D > M && (D = M), D === 0 ? 0 : (p.avail_in -= D, t.arraySet(K, p.input, p.next_in, D, nt), p.state.wrap === 1 ? p.adler = n(p.adler, K, D, nt) : p.state.wrap === 2 && (p.adler = r(p.adler, K, D, nt)), p.next_in += D, p.total_in += D, D);
  }
  function Nt(p, K) {
    var nt = p.max_chain_length, M = p.strstart, D, Z, Et = p.prev_length, St = p.nice_match, Mt = p.strstart > p.w_size - et ? p.strstart - (p.w_size - et) : 0, Pt = p.window, Pe = p.w_mask, Wt = p.prev, $t = p.strstart + J, te = Pt[M + Et - 1], ie = Pt[M + Et];
    p.prev_length >= p.good_match && (nt >>= 2), St > p.lookahead && (St = p.lookahead);
    do
      if (D = K, !(Pt[D + Et] !== ie || Pt[D + Et - 1] !== te || Pt[D] !== Pt[M] || Pt[++D] !== Pt[M + 1])) {
        M += 2, D++;
        do
          ;
        while (Pt[++M] === Pt[++D] && Pt[++M] === Pt[++D] && Pt[++M] === Pt[++D] && Pt[++M] === Pt[++D] && Pt[++M] === Pt[++D] && Pt[++M] === Pt[++D] && Pt[++M] === Pt[++D] && Pt[++M] === Pt[++D] && M < $t);
        if (Z = J - ($t - M), M = $t - J, Z > Et) {
          if (p.match_start = K, Et = Z, Z >= St)
            break;
          te = Pt[M + Et - 1], ie = Pt[M + Et];
        }
      }
    while ((K = Wt[K & Pe]) > Mt && --nt !== 0);
    return Et <= p.lookahead ? Et : p.lookahead;
  }
  function jt(p) {
    var K = p.w_size, nt, M, D, Z, Et;
    do {
      if (Z = p.window_size - p.lookahead - p.strstart, p.strstart >= K + (K - et)) {
        t.arraySet(p.window, p.window, K, K, 0), p.match_start -= K, p.strstart -= K, p.block_start -= K, M = p.hash_size, nt = M;
        do
          D = p.head[--nt], p.head[nt] = D >= K ? D - K : 0;
        while (--M);
        M = K, nt = M;
        do
          D = p.prev[--nt], p.prev[nt] = D >= K ? D - K : 0;
        while (--M);
        Z += K;
      }
      if (p.strm.avail_in === 0)
        break;
      if (M = kt(p.strm, p.window, p.strstart + p.lookahead, Z), p.lookahead += M, p.lookahead + p.insert >= st)
        for (Et = p.strstart - p.insert, p.ins_h = p.window[Et], p.ins_h = (p.ins_h << p.hash_shift ^ p.window[Et + 1]) & p.hash_mask; p.insert && (p.ins_h = (p.ins_h << p.hash_shift ^ p.window[Et + st - 1]) & p.hash_mask, p.prev[Et & p.w_mask] = p.head[p.ins_h], p.head[p.ins_h] = Et, Et++, p.insert--, !(p.lookahead + p.insert < st)); )
          ;
    } while (p.lookahead < et && p.strm.avail_in !== 0);
  }
  function le(p, K) {
    var nt = 65535;
    for (nt > p.pending_buf_size - 5 && (nt = p.pending_buf_size - 5); ; ) {
      if (p.lookahead <= 1) {
        if (jt(p), p.lookahead === 0 && K === o)
          return Ft;
        if (p.lookahead === 0)
          break;
      }
      p.strstart += p.lookahead, p.lookahead = 0;
      var M = p.block_start + nt;
      if ((p.strstart === 0 || p.strstart >= M) && (p.lookahead = p.strstart - M, p.strstart = M, ct(p, !1), p.strm.avail_out === 0) || p.strstart - p.block_start >= p.w_size - et && (ct(p, !1), p.strm.avail_out === 0))
        return Ft;
    }
    return p.insert = 0, K === l ? (ct(p, !0), p.strm.avail_out === 0 ? $ : j) : (p.strstart > p.block_start && (ct(p, !1), p.strm.avail_out === 0), Ft);
  }
  function Ut(p, K) {
    for (var nt, M; ; ) {
      if (p.lookahead < et) {
        if (jt(p), p.lookahead < et && K === o)
          return Ft;
        if (p.lookahead === 0)
          break;
      }
      if (nt = 0, p.lookahead >= st && (p.ins_h = (p.ins_h << p.hash_shift ^ p.window[p.strstart + st - 1]) & p.hash_mask, nt = p.prev[p.strstart & p.w_mask] = p.head[p.ins_h], p.head[p.ins_h] = p.strstart), nt !== 0 && p.strstart - nt <= p.w_size - et && (p.match_length = Nt(p, nt)), p.match_length >= st)
        if (M = e._tr_tally(p, p.strstart - p.match_start, p.match_length - st), p.lookahead -= p.match_length, p.match_length <= p.max_lazy_match && p.lookahead >= st) {
          p.match_length--;
          do
            p.strstart++, p.ins_h = (p.ins_h << p.hash_shift ^ p.window[p.strstart + st - 1]) & p.hash_mask, nt = p.prev[p.strstart & p.w_mask] = p.head[p.ins_h], p.head[p.ins_h] = p.strstart;
          while (--p.match_length !== 0);
          p.strstart++;
        } else
          p.strstart += p.match_length, p.match_length = 0, p.ins_h = p.window[p.strstart], p.ins_h = (p.ins_h << p.hash_shift ^ p.window[p.strstart + 1]) & p.hash_mask;
      else
        M = e._tr_tally(p, 0, p.window[p.strstart]), p.lookahead--, p.strstart++;
      if (M && (ct(p, !1), p.strm.avail_out === 0))
        return Ft;
    }
    return p.insert = p.strstart < st - 1 ? p.strstart : st - 1, K === l ? (ct(p, !0), p.strm.avail_out === 0 ? $ : j) : p.last_lit && (ct(p, !1), p.strm.avail_out === 0) ? Ft : I;
  }
  function Rt(p, K) {
    for (var nt, M, D; ; ) {
      if (p.lookahead < et) {
        if (jt(p), p.lookahead < et && K === o)
          return Ft;
        if (p.lookahead === 0)
          break;
      }
      if (nt = 0, p.lookahead >= st && (p.ins_h = (p.ins_h << p.hash_shift ^ p.window[p.strstart + st - 1]) & p.hash_mask, nt = p.prev[p.strstart & p.w_mask] = p.head[p.ins_h], p.head[p.ins_h] = p.strstart), p.prev_length = p.match_length, p.prev_match = p.match_start, p.match_length = st - 1, nt !== 0 && p.prev_length < p.max_lazy_match && p.strstart - nt <= p.w_size - et && (p.match_length = Nt(p, nt), p.match_length <= 5 && (p.strategy === x || p.match_length === st && p.strstart - p.match_start > 4096) && (p.match_length = st - 1)), p.prev_length >= st && p.match_length <= p.prev_length) {
        D = p.strstart + p.lookahead - st, M = e._tr_tally(p, p.strstart - 1 - p.prev_match, p.prev_length - st), p.lookahead -= p.prev_length - 1, p.prev_length -= 2;
        do
          ++p.strstart <= D && (p.ins_h = (p.ins_h << p.hash_shift ^ p.window[p.strstart + st - 1]) & p.hash_mask, nt = p.prev[p.strstart & p.w_mask] = p.head[p.ins_h], p.head[p.ins_h] = p.strstart);
        while (--p.prev_length !== 0);
        if (p.match_available = 0, p.match_length = st - 1, p.strstart++, M && (ct(p, !1), p.strm.avail_out === 0))
          return Ft;
      } else if (p.match_available) {
        if (M = e._tr_tally(p, 0, p.window[p.strstart - 1]), M && ct(p, !1), p.strstart++, p.lookahead--, p.strm.avail_out === 0)
          return Ft;
      } else
        p.match_available = 1, p.strstart++, p.lookahead--;
    }
    return p.match_available && (M = e._tr_tally(p, 0, p.window[p.strstart - 1]), p.match_available = 0), p.insert = p.strstart < st - 1 ? p.strstart : st - 1, K === l ? (ct(p, !0), p.strm.avail_out === 0 ? $ : j) : p.last_lit && (ct(p, !1), p.strm.avail_out === 0) ? Ft : I;
  }
  function ce(p, K) {
    for (var nt, M, D, Z, Et = p.window; ; ) {
      if (p.lookahead <= J) {
        if (jt(p), p.lookahead <= J && K === o)
          return Ft;
        if (p.lookahead === 0)
          break;
      }
      if (p.match_length = 0, p.lookahead >= st && p.strstart > 0 && (D = p.strstart - 1, M = Et[D], M === Et[++D] && M === Et[++D] && M === Et[++D])) {
        Z = p.strstart + J;
        do
          ;
        while (M === Et[++D] && M === Et[++D] && M === Et[++D] && M === Et[++D] && M === Et[++D] && M === Et[++D] && M === Et[++D] && M === Et[++D] && D < Z);
        p.match_length = J - (Z - D), p.match_length > p.lookahead && (p.match_length = p.lookahead);
      }
      if (p.match_length >= st ? (nt = e._tr_tally(p, 1, p.match_length - st), p.lookahead -= p.match_length, p.strstart += p.match_length, p.match_length = 0) : (nt = e._tr_tally(p, 0, p.window[p.strstart]), p.lookahead--, p.strstart++), nt && (ct(p, !1), p.strm.avail_out === 0))
        return Ft;
    }
    return p.insert = 0, K === l ? (ct(p, !0), p.strm.avail_out === 0 ? $ : j) : p.last_lit && (ct(p, !1), p.strm.avail_out === 0) ? Ft : I;
  }
  function re(p, K) {
    for (var nt; ; ) {
      if (p.lookahead === 0 && (jt(p), p.lookahead === 0)) {
        if (K === o)
          return Ft;
        break;
      }
      if (p.match_length = 0, nt = e._tr_tally(p, 0, p.window[p.strstart]), p.lookahead--, p.strstart++, nt && (ct(p, !1), p.strm.avail_out === 0))
        return Ft;
    }
    return p.insert = 0, K === l ? (ct(p, !0), p.strm.avail_out === 0 ? $ : j) : p.last_lit && (ct(p, !1), p.strm.avail_out === 0) ? Ft : I;
  }
  function Ot(p, K, nt, M, D) {
    this.good_length = p, this.max_lazy = K, this.nice_length = nt, this.max_chain = M, this.func = D;
  }
  var Lt;
  Lt = [
    /*      good lazy nice chain */
    new Ot(0, 0, 0, 0, le),
    /* 0 store only */
    new Ot(4, 4, 8, 4, Ut),
    /* 1 max speed, no lazy matches */
    new Ot(4, 5, 16, 8, Ut),
    /* 2 */
    new Ot(4, 6, 32, 32, Ut),
    /* 3 */
    new Ot(4, 4, 16, 16, Rt),
    /* 4 lazy matches */
    new Ot(8, 16, 32, 32, Rt),
    /* 5 */
    new Ot(8, 16, 128, 128, Rt),
    /* 6 */
    new Ot(8, 32, 128, 256, Rt),
    /* 7 */
    new Ot(32, 128, 258, 1024, Rt),
    /* 8 */
    new Ot(32, 258, 258, 4096, Rt)
    /* 9 max compression */
  ];
  function ht(p) {
    p.window_size = 2 * p.w_size, z(p.head), p.max_lazy_match = Lt[p.level].max_lazy, p.good_match = Lt[p.level].good_length, p.nice_match = Lt[p.level].nice_length, p.max_chain_length = Lt[p.level].max_chain, p.strstart = 0, p.block_start = 0, p.lookahead = 0, p.insert = 0, p.match_length = p.prev_length = st - 1, p.match_available = 0, p.ins_h = 0;
  }
  function S() {
    this.strm = null, this.status = 0, this.pending_buf = null, this.pending_buf_size = 0, this.pending_out = 0, this.pending = 0, this.wrap = 0, this.gzhead = null, this.gzindex = 0, this.method = E, this.last_flush = -1, this.w_size = 0, this.w_bits = 0, this.w_mask = 0, this.window = null, this.window_size = 0, this.prev = null, this.head = null, this.ins_h = 0, this.hash_size = 0, this.hash_bits = 0, this.hash_mask = 0, this.hash_shift = 0, this.block_start = 0, this.match_length = 0, this.prev_match = 0, this.match_available = 0, this.strstart = 0, this.match_start = 0, this.lookahead = 0, this.prev_length = 0, this.max_chain_length = 0, this.max_lazy_match = 0, this.level = 0, this.strategy = 0, this.good_match = 0, this.nice_match = 0, this.dyn_ltree = new t.Buf16(Q * 2), this.dyn_dtree = new t.Buf16((2 * H + 1) * 2), this.bl_tree = new t.Buf16((2 * q + 1) * 2), z(this.dyn_ltree), z(this.dyn_dtree), z(this.bl_tree), this.l_desc = null, this.d_desc = null, this.bl_desc = null, this.bl_count = new t.Buf16(lt + 1), this.heap = new t.Buf16(2 * W + 1), z(this.heap), this.heap_len = 0, this.heap_max = 0, this.depth = new t.Buf16(2 * W + 1), z(this.depth), this.l_buf = 0, this.lit_bufsize = 0, this.last_lit = 0, this.d_buf = 0, this.opt_len = 0, this.static_len = 0, this.matches = 0, this.insert = 0, this.bi_buf = 0, this.bi_valid = 0;
  }
  function N(p) {
    var K;
    return !p || !p.state ? O(p, h) : (p.total_in = p.total_out = 0, p.data_type = k, K = p.state, K.pending = 0, K.pending_out = 0, K.wrap < 0 && (K.wrap = -K.wrap), K.status = K.wrap ? ot : bt, p.adler = K.wrap === 2 ? 0 : 1, K.last_flush = o, e._tr_init(K), d);
  }
  function tt(p) {
    var K = N(p);
    return K === d && ht(p.state), K;
  }
  function G(p, K) {
    return !p || !p.state || p.state.wrap !== 2 ? h : (p.state.gzhead = K, d);
  }
  function F(p, K, nt, M, D, Z) {
    if (!p)
      return h;
    var Et = 1;
    if (K === y && (K = 6), M < 0 ? (Et = 0, M = -M) : M > 15 && (Et = 2, M -= 16), D < 1 || D > T || nt !== E || M < 8 || M > 15 || K < 0 || K > 9 || Z < 0 || Z > m)
      return O(p, h);
    M === 8 && (M = 9);
    var St = new S();
    return p.state = St, St.strm = p, St.wrap = Et, St.gzhead = null, St.w_bits = M, St.w_size = 1 << St.w_bits, St.w_mask = St.w_size - 1, St.hash_bits = D + 7, St.hash_size = 1 << St.hash_bits, St.hash_mask = St.hash_size - 1, St.hash_shift = ~~((St.hash_bits + st - 1) / st), St.window = new t.Buf8(St.w_size * 2), St.head = new t.Buf16(St.hash_size), St.prev = new t.Buf16(St.w_size), St.lit_bufsize = 1 << D + 6, St.pending_buf_size = St.lit_bufsize * 4, St.pending_buf = new t.Buf8(St.pending_buf_size), St.d_buf = 1 * St.lit_bufsize, St.l_buf = 3 * St.lit_bufsize, St.level = K, St.strategy = Z, St.method = nt, tt(p);
  }
  function U(p, K) {
    return F(p, K, E, L, P, A);
  }
  function _(p, K) {
    var nt, M, D, Z;
    if (!p || !p.state || K > c || K < 0)
      return p ? O(p, h) : h;
    if (M = p.state, !p.output || !p.input && p.avail_in !== 0 || M.status === _t && K !== l)
      return O(p, p.avail_out === 0 ? v : h);
    if (M.strm = p, nt = M.last_flush, M.last_flush = K, M.status === ot)
      if (M.wrap === 2)
        p.adler = 0, rt(M, 31), rt(M, 139), rt(M, 8), M.gzhead ? (rt(
          M,
          (M.gzhead.text ? 1 : 0) + (M.gzhead.hcrc ? 2 : 0) + (M.gzhead.extra ? 4 : 0) + (M.gzhead.name ? 8 : 0) + (M.gzhead.comment ? 16 : 0)
        ), rt(M, M.gzhead.time & 255), rt(M, M.gzhead.time >> 8 & 255), rt(M, M.gzhead.time >> 16 & 255), rt(M, M.gzhead.time >> 24 & 255), rt(M, M.level === 9 ? 2 : M.strategy >= b || M.level < 2 ? 4 : 0), rt(M, M.gzhead.os & 255), M.gzhead.extra && M.gzhead.extra.length && (rt(M, M.gzhead.extra.length & 255), rt(M, M.gzhead.extra.length >> 8 & 255)), M.gzhead.hcrc && (p.adler = r(p.adler, M.pending_buf, M.pending, 0)), M.gzindex = 0, M.status = mt) : (rt(M, 0), rt(M, 0), rt(M, 0), rt(M, 0), rt(M, 0), rt(M, M.level === 9 ? 2 : M.strategy >= b || M.level < 2 ? 4 : 0), rt(M, ut), M.status = bt);
      else {
        var Et = E + (M.w_bits - 8 << 4) << 8, St = -1;
        M.strategy >= b || M.level < 2 ? St = 0 : M.level < 6 ? St = 1 : M.level === 6 ? St = 2 : St = 3, Et |= St << 6, M.strstart !== 0 && (Et |= ft), Et += 31 - Et % 31, M.status = bt, xt(M, Et), M.strstart !== 0 && (xt(M, p.adler >>> 16), xt(M, p.adler & 65535)), p.adler = 1;
      }
    if (M.status === mt)
      if (M.gzhead.extra) {
        for (D = M.pending; M.gzindex < (M.gzhead.extra.length & 65535) && !(M.pending === M.pending_buf_size && (M.gzhead.hcrc && M.pending > D && (p.adler = r(p.adler, M.pending_buf, M.pending - D, D)), at(p), D = M.pending, M.pending === M.pending_buf_size)); )
          rt(M, M.gzhead.extra[M.gzindex] & 255), M.gzindex++;
        M.gzhead.hcrc && M.pending > D && (p.adler = r(p.adler, M.pending_buf, M.pending - D, D)), M.gzindex === M.gzhead.extra.length && (M.gzindex = 0, M.status = V);
      } else
        M.status = V;
    if (M.status === V)
      if (M.gzhead.name) {
        D = M.pending;
        do {
          if (M.pending === M.pending_buf_size && (M.gzhead.hcrc && M.pending > D && (p.adler = r(p.adler, M.pending_buf, M.pending - D, D)), at(p), D = M.pending, M.pending === M.pending_buf_size)) {
            Z = 1;
            break;
          }
          M.gzindex < M.gzhead.name.length ? Z = M.gzhead.name.charCodeAt(M.gzindex++) & 255 : Z = 0, rt(M, Z);
        } while (Z !== 0);
        M.gzhead.hcrc && M.pending > D && (p.adler = r(p.adler, M.pending_buf, M.pending - D, D)), Z === 0 && (M.gzindex = 0, M.status = vt);
      } else
        M.status = vt;
    if (M.status === vt)
      if (M.gzhead.comment) {
        D = M.pending;
        do {
          if (M.pending === M.pending_buf_size && (M.gzhead.hcrc && M.pending > D && (p.adler = r(p.adler, M.pending_buf, M.pending - D, D)), at(p), D = M.pending, M.pending === M.pending_buf_size)) {
            Z = 1;
            break;
          }
          M.gzindex < M.gzhead.comment.length ? Z = M.gzhead.comment.charCodeAt(M.gzindex++) & 255 : Z = 0, rt(M, Z);
        } while (Z !== 0);
        M.gzhead.hcrc && M.pending > D && (p.adler = r(p.adler, M.pending_buf, M.pending - D, D)), Z === 0 && (M.status = pt);
      } else
        M.status = pt;
    if (M.status === pt && (M.gzhead.hcrc ? (M.pending + 2 > M.pending_buf_size && at(p), M.pending + 2 <= M.pending_buf_size && (rt(M, p.adler & 255), rt(M, p.adler >> 8 & 255), p.adler = 0, M.status = bt)) : M.status = bt), M.pending !== 0) {
      if (at(p), p.avail_out === 0)
        return M.last_flush = -1, d;
    } else if (p.avail_in === 0 && wt(K) <= wt(nt) && K !== l)
      return O(p, v);
    if (M.status === _t && p.avail_in !== 0)
      return O(p, v);
    if (p.avail_in !== 0 || M.lookahead !== 0 || K !== o && M.status !== _t) {
      var Mt = M.strategy === b ? re(M, K) : M.strategy === w ? ce(M, K) : Lt[M.level].func(M, K);
      if ((Mt === $ || Mt === j) && (M.status = _t), Mt === Ft || Mt === $)
        return p.avail_out === 0 && (M.last_flush = -1), d;
      if (Mt === I && (K === a ? e._tr_align(M) : K !== c && (e._tr_stored_block(M, 0, 0, !1), K === s && (z(M.head), M.lookahead === 0 && (M.strstart = 0, M.block_start = 0, M.insert = 0))), at(p), p.avail_out === 0))
        return M.last_flush = -1, d;
    }
    return K !== l ? d : M.wrap <= 0 ? u : (M.wrap === 2 ? (rt(M, p.adler & 255), rt(M, p.adler >> 8 & 255), rt(M, p.adler >> 16 & 255), rt(M, p.adler >> 24 & 255), rt(M, p.total_in & 255), rt(M, p.total_in >> 8 & 255), rt(M, p.total_in >> 16 & 255), rt(M, p.total_in >> 24 & 255)) : (xt(M, p.adler >>> 16), xt(M, p.adler & 65535)), at(p), M.wrap > 0 && (M.wrap = -M.wrap), M.pending !== 0 ? d : u);
  }
  function it(p) {
    var K;
    return !p || !p.state ? h : (K = p.state.status, K !== ot && K !== mt && K !== V && K !== vt && K !== pt && K !== bt && K !== _t ? O(p, h) : (p.state = null, K === bt ? O(p, f) : d));
  }
  function yt(p, K) {
    var nt = K.length, M, D, Z, Et, St, Mt, Pt, Pe;
    if (!p || !p.state || (M = p.state, Et = M.wrap, Et === 2 || Et === 1 && M.status !== ot || M.lookahead))
      return h;
    for (Et === 1 && (p.adler = n(p.adler, K, nt, 0)), M.wrap = 0, nt >= M.w_size && (Et === 0 && (z(M.head), M.strstart = 0, M.block_start = 0, M.insert = 0), Pe = new t.Buf8(M.w_size), t.arraySet(Pe, K, nt - M.w_size, M.w_size, 0), K = Pe, nt = M.w_size), St = p.avail_in, Mt = p.next_in, Pt = p.input, p.avail_in = nt, p.next_in = 0, p.input = K, jt(M); M.lookahead >= st; ) {
      D = M.strstart, Z = M.lookahead - (st - 1);
      do
        M.ins_h = (M.ins_h << M.hash_shift ^ M.window[D + st - 1]) & M.hash_mask, M.prev[D & M.w_mask] = M.head[M.ins_h], M.head[M.ins_h] = D, D++;
      while (--Z);
      M.strstart = D, M.lookahead = st - 1, jt(M);
    }
    return M.strstart += M.lookahead, M.block_start = M.strstart, M.insert = M.lookahead, M.lookahead = 0, M.match_length = M.prev_length = st - 1, M.match_available = 0, p.next_in = Mt, p.input = Pt, p.avail_in = St, M.wrap = Et, d;
  }
  return ke.deflateInit = U, ke.deflateInit2 = F, ke.deflateReset = tt, ke.deflateResetKeep = N, ke.deflateSetHeader = G, ke.deflate = _, ke.deflateEnd = it, ke.deflateSetDictionary = yt, ke.deflateInfo = "pako deflate (from Nodeca project)", ke;
}
var qe = {}, za;
function xs() {
  if (za) return qe;
  za = 1;
  var t = Ve(), e = !0, n = !0;
  try {
    String.fromCharCode.apply(null, [0]);
  } catch {
    e = !1;
  }
  try {
    String.fromCharCode.apply(null, new Uint8Array(1));
  } catch {
    n = !1;
  }
  for (var r = new t.Buf8(256), i = 0; i < 256; i++)
    r[i] = i >= 252 ? 6 : i >= 248 ? 5 : i >= 240 ? 4 : i >= 224 ? 3 : i >= 192 ? 2 : 1;
  r[254] = r[254] = 1, qe.string2buf = function(a) {
    var s, l, c, d, u, h = a.length, f = 0;
    for (d = 0; d < h; d++)
      l = a.charCodeAt(d), (l & 64512) === 55296 && d + 1 < h && (c = a.charCodeAt(d + 1), (c & 64512) === 56320 && (l = 65536 + (l - 55296 << 10) + (c - 56320), d++)), f += l < 128 ? 1 : l < 2048 ? 2 : l < 65536 ? 3 : 4;
    for (s = new t.Buf8(f), u = 0, d = 0; u < f; d++)
      l = a.charCodeAt(d), (l & 64512) === 55296 && d + 1 < h && (c = a.charCodeAt(d + 1), (c & 64512) === 56320 && (l = 65536 + (l - 55296 << 10) + (c - 56320), d++)), l < 128 ? s[u++] = l : l < 2048 ? (s[u++] = 192 | l >>> 6, s[u++] = 128 | l & 63) : l < 65536 ? (s[u++] = 224 | l >>> 12, s[u++] = 128 | l >>> 6 & 63, s[u++] = 128 | l & 63) : (s[u++] = 240 | l >>> 18, s[u++] = 128 | l >>> 12 & 63, s[u++] = 128 | l >>> 6 & 63, s[u++] = 128 | l & 63);
    return s;
  };
  function o(a, s) {
    if (s < 65534 && (a.subarray && n || !a.subarray && e))
      return String.fromCharCode.apply(null, t.shrinkBuf(a, s));
    for (var l = "", c = 0; c < s; c++)
      l += String.fromCharCode(a[c]);
    return l;
  }
  return qe.buf2binstring = function(a) {
    return o(a, a.length);
  }, qe.binstring2buf = function(a) {
    for (var s = new t.Buf8(a.length), l = 0, c = s.length; l < c; l++)
      s[l] = a.charCodeAt(l);
    return s;
  }, qe.buf2string = function(a, s) {
    var l, c, d, u, h = s || a.length, f = new Array(h * 2);
    for (c = 0, l = 0; l < h; ) {
      if (d = a[l++], d < 128) {
        f[c++] = d;
        continue;
      }
      if (u = r[d], u > 4) {
        f[c++] = 65533, l += u - 1;
        continue;
      }
      for (d &= u === 2 ? 31 : u === 3 ? 15 : 7; u > 1 && l < h; )
        d = d << 6 | a[l++] & 63, u--;
      if (u > 1) {
        f[c++] = 65533;
        continue;
      }
      d < 65536 ? f[c++] = d : (d -= 65536, f[c++] = 55296 | d >> 10 & 1023, f[c++] = 56320 | d & 1023);
    }
    return o(f, c);
  }, qe.utf8border = function(a, s) {
    var l;
    for (s = s || a.length, s > a.length && (s = a.length), l = s - 1; l >= 0 && (a[l] & 192) === 128; )
      l--;
    return l < 0 || l === 0 ? s : l + r[a[l]] > s ? l : s;
  }, qe;
}
var Zr, Xa;
function vs() {
  if (Xa) return Zr;
  Xa = 1;
  function t() {
    this.input = null, this.next_in = 0, this.avail_in = 0, this.total_in = 0, this.output = null, this.next_out = 0, this.avail_out = 0, this.total_out = 0, this.msg = "", this.state = null, this.data_type = 2, this.adler = 0;
  }
  return Zr = t, Zr;
}
var Ya;
function Vd() {
  if (Ya) return un;
  Ya = 1;
  var t = Wd(), e = Ve(), n = xs(), r = Vi(), i = vs(), o = Object.prototype.toString, a = 0, s = 4, l = 0, c = 1, d = 2, u = -1, h = 0, f = 8;
  function v(w) {
    if (!(this instanceof v)) return new v(w);
    this.options = e.assign({
      level: u,
      method: f,
      chunkSize: 16384,
      windowBits: 15,
      memLevel: 8,
      strategy: h,
      to: ""
    }, w || {});
    var m = this.options;
    m.raw && m.windowBits > 0 ? m.windowBits = -m.windowBits : m.gzip && m.windowBits > 0 && m.windowBits < 16 && (m.windowBits += 16), this.err = 0, this.msg = "", this.ended = !1, this.chunks = [], this.strm = new i(), this.strm.avail_out = 0;
    var A = t.deflateInit2(
      this.strm,
      m.level,
      m.method,
      m.windowBits,
      m.memLevel,
      m.strategy
    );
    if (A !== l)
      throw new Error(r[A]);
    if (m.header && t.deflateSetHeader(this.strm, m.header), m.dictionary) {
      var k;
      if (typeof m.dictionary == "string" ? k = n.string2buf(m.dictionary) : o.call(m.dictionary) === "[object ArrayBuffer]" ? k = new Uint8Array(m.dictionary) : k = m.dictionary, A = t.deflateSetDictionary(this.strm, k), A !== l)
        throw new Error(r[A]);
      this._dict_set = !0;
    }
  }
  v.prototype.push = function(w, m) {
    var A = this.strm, k = this.options.chunkSize, E, T;
    if (this.ended)
      return !1;
    T = m === ~~m ? m : m === !0 ? s : a, typeof w == "string" ? A.input = n.string2buf(w) : o.call(w) === "[object ArrayBuffer]" ? A.input = new Uint8Array(w) : A.input = w, A.next_in = 0, A.avail_in = A.input.length;
    do {
      if (A.avail_out === 0 && (A.output = new e.Buf8(k), A.next_out = 0, A.avail_out = k), E = t.deflate(A, T), E !== c && E !== l)
        return this.onEnd(E), this.ended = !0, !1;
      (A.avail_out === 0 || A.avail_in === 0 && (T === s || T === d)) && (this.options.to === "string" ? this.onData(n.buf2binstring(e.shrinkBuf(A.output, A.next_out))) : this.onData(e.shrinkBuf(A.output, A.next_out)));
    } while ((A.avail_in > 0 || A.avail_out === 0) && E !== c);
    return T === s ? (E = t.deflateEnd(this.strm), this.onEnd(E), this.ended = !0, E === l) : (T === d && (this.onEnd(l), A.avail_out = 0), !0);
  }, v.prototype.onData = function(w) {
    this.chunks.push(w);
  }, v.prototype.onEnd = function(w) {
    w === l && (this.options.to === "string" ? this.result = this.chunks.join("") : this.result = e.flattenChunks(this.chunks)), this.chunks = [], this.err = w, this.msg = this.strm.msg;
  };
  function y(w, m) {
    var A = new v(m);
    if (A.push(w, !0), A.err)
      throw A.msg || r[A.err];
    return A.result;
  }
  function x(w, m) {
    return m = m || {}, m.raw = !0, y(w, m);
  }
  function b(w, m) {
    return m = m || {}, m.gzip = !0, y(w, m);
  }
  return un.Deflate = v, un.deflate = y, un.deflateRaw = x, un.gzip = b, un;
}
var hn = {}, Se = {}, qr, Ga;
function Jd() {
  if (Ga) return qr;
  Ga = 1;
  var t = 30, e = 12;
  return qr = function(r, i) {
    var o, a, s, l, c, d, u, h, f, v, y, x, b, w, m, A, k, E, T, L, P, R, B, W, H;
    o = r.state, a = r.next_in, W = r.input, s = a + (r.avail_in - 5), l = r.next_out, H = r.output, c = l - (i - r.avail_out), d = l + (r.avail_out - 257), u = o.dmax, h = o.wsize, f = o.whave, v = o.wnext, y = o.window, x = o.hold, b = o.bits, w = o.lencode, m = o.distcode, A = (1 << o.lenbits) - 1, k = (1 << o.distbits) - 1;
    t:
      do {
        b < 15 && (x += W[a++] << b, b += 8, x += W[a++] << b, b += 8), E = w[x & A];
        e:
          for (; ; ) {
            if (T = E >>> 24, x >>>= T, b -= T, T = E >>> 16 & 255, T === 0)
              H[l++] = E & 65535;
            else if (T & 16) {
              L = E & 65535, T &= 15, T && (b < T && (x += W[a++] << b, b += 8), L += x & (1 << T) - 1, x >>>= T, b -= T), b < 15 && (x += W[a++] << b, b += 8, x += W[a++] << b, b += 8), E = m[x & k];
              n:
                for (; ; ) {
                  if (T = E >>> 24, x >>>= T, b -= T, T = E >>> 16 & 255, T & 16) {
                    if (P = E & 65535, T &= 15, b < T && (x += W[a++] << b, b += 8, b < T && (x += W[a++] << b, b += 8)), P += x & (1 << T) - 1, P > u) {
                      r.msg = "invalid distance too far back", o.mode = t;
                      break t;
                    }
                    if (x >>>= T, b -= T, T = l - c, P > T) {
                      if (T = P - T, T > f && o.sane) {
                        r.msg = "invalid distance too far back", o.mode = t;
                        break t;
                      }
                      if (R = 0, B = y, v === 0) {
                        if (R += h - T, T < L) {
                          L -= T;
                          do
                            H[l++] = y[R++];
                          while (--T);
                          R = l - P, B = H;
                        }
                      } else if (v < T) {
                        if (R += h + v - T, T -= v, T < L) {
                          L -= T;
                          do
                            H[l++] = y[R++];
                          while (--T);
                          if (R = 0, v < L) {
                            T = v, L -= T;
                            do
                              H[l++] = y[R++];
                            while (--T);
                            R = l - P, B = H;
                          }
                        }
                      } else if (R += v - T, T < L) {
                        L -= T;
                        do
                          H[l++] = y[R++];
                        while (--T);
                        R = l - P, B = H;
                      }
                      for (; L > 2; )
                        H[l++] = B[R++], H[l++] = B[R++], H[l++] = B[R++], L -= 3;
                      L && (H[l++] = B[R++], L > 1 && (H[l++] = B[R++]));
                    } else {
                      R = l - P;
                      do
                        H[l++] = H[R++], H[l++] = H[R++], H[l++] = H[R++], L -= 3;
                      while (L > 2);
                      L && (H[l++] = H[R++], L > 1 && (H[l++] = H[R++]));
                    }
                  } else if (T & 64) {
                    r.msg = "invalid distance code", o.mode = t;
                    break t;
                  } else {
                    E = m[(E & 65535) + (x & (1 << T) - 1)];
                    continue n;
                  }
                  break;
                }
            } else if (T & 64)
              if (T & 32) {
                o.mode = e;
                break t;
              } else {
                r.msg = "invalid literal/length code", o.mode = t;
                break t;
              }
            else {
              E = w[(E & 65535) + (x & (1 << T) - 1)];
              continue e;
            }
            break;
          }
      } while (a < s && l < d);
    L = b >> 3, a -= L, b -= L << 3, x &= (1 << b) - 1, r.next_in = a, r.next_out = l, r.avail_in = a < s ? 5 + (s - a) : 5 - (a - s), r.avail_out = l < d ? 257 + (d - l) : 257 - (l - d), o.hold = x, o.bits = b;
  }, qr;
}
var Kr, Ua;
function Zd() {
  if (Ua) return Kr;
  Ua = 1;
  var t = Ve(), e = 15, n = 852, r = 592, i = 0, o = 1, a = 2, s = [
    /* Length codes 257..285 base */
    3,
    4,
    5,
    6,
    7,
    8,
    9,
    10,
    11,
    13,
    15,
    17,
    19,
    23,
    27,
    31,
    35,
    43,
    51,
    59,
    67,
    83,
    99,
    115,
    131,
    163,
    195,
    227,
    258,
    0,
    0
  ], l = [
    /* Length codes 257..285 extra */
    16,
    16,
    16,
    16,
    16,
    16,
    16,
    16,
    17,
    17,
    17,
    17,
    18,
    18,
    18,
    18,
    19,
    19,
    19,
    19,
    20,
    20,
    20,
    20,
    21,
    21,
    21,
    21,
    16,
    72,
    78
  ], c = [
    /* Distance codes 0..29 base */
    1,
    2,
    3,
    4,
    5,
    7,
    9,
    13,
    17,
    25,
    33,
    49,
    65,
    97,
    129,
    193,
    257,
    385,
    513,
    769,
    1025,
    1537,
    2049,
    3073,
    4097,
    6145,
    8193,
    12289,
    16385,
    24577,
    0,
    0
  ], d = [
    /* Distance codes 0..29 extra */
    16,
    16,
    16,
    16,
    17,
    17,
    18,
    18,
    19,
    19,
    20,
    20,
    21,
    21,
    22,
    22,
    23,
    23,
    24,
    24,
    25,
    25,
    26,
    26,
    27,
    27,
    28,
    28,
    29,
    29,
    64,
    64
  ];
  return Kr = function(h, f, v, y, x, b, w, m) {
    var A = m.bits, k = 0, E = 0, T = 0, L = 0, P = 0, R = 0, B = 0, W = 0, H = 0, q = 0, Q, lt, st, J, et, ft = null, ot = 0, mt, V = new t.Buf16(e + 1), vt = new t.Buf16(e + 1), pt = null, bt = 0, _t, Ft, I;
    for (k = 0; k <= e; k++)
      V[k] = 0;
    for (E = 0; E < y; E++)
      V[f[v + E]]++;
    for (P = A, L = e; L >= 1 && V[L] === 0; L--)
      ;
    if (P > L && (P = L), L === 0)
      return x[b++] = 1 << 24 | 64 << 16 | 0, x[b++] = 1 << 24 | 64 << 16 | 0, m.bits = 1, 0;
    for (T = 1; T < L && V[T] === 0; T++)
      ;
    for (P < T && (P = T), W = 1, k = 1; k <= e; k++)
      if (W <<= 1, W -= V[k], W < 0)
        return -1;
    if (W > 0 && (h === i || L !== 1))
      return -1;
    for (vt[1] = 0, k = 1; k < e; k++)
      vt[k + 1] = vt[k] + V[k];
    for (E = 0; E < y; E++)
      f[v + E] !== 0 && (w[vt[f[v + E]]++] = E);
    if (h === i ? (ft = pt = w, mt = 19) : h === o ? (ft = s, ot -= 257, pt = l, bt -= 257, mt = 256) : (ft = c, pt = d, mt = -1), q = 0, E = 0, k = T, et = b, R = P, B = 0, st = -1, H = 1 << P, J = H - 1, h === o && H > n || h === a && H > r)
      return 1;
    for (; ; ) {
      _t = k - B, w[E] < mt ? (Ft = 0, I = w[E]) : w[E] > mt ? (Ft = pt[bt + w[E]], I = ft[ot + w[E]]) : (Ft = 96, I = 0), Q = 1 << k - B, lt = 1 << R, T = lt;
      do
        lt -= Q, x[et + (q >> B) + lt] = _t << 24 | Ft << 16 | I | 0;
      while (lt !== 0);
      for (Q = 1 << k - 1; q & Q; )
        Q >>= 1;
      if (Q !== 0 ? (q &= Q - 1, q += Q) : q = 0, E++, --V[k] === 0) {
        if (k === L)
          break;
        k = f[v + w[E]];
      }
      if (k > P && (q & J) !== st) {
        for (B === 0 && (B = P), et += T, R = k - B, W = 1 << R; R + B < L && (W -= V[R + B], !(W <= 0)); )
          R++, W <<= 1;
        if (H += 1 << R, h === o && H > n || h === a && H > r)
          return 1;
        st = q & J, x[st] = P << 24 | R << 16 | et - b | 0;
      }
    }
    return q !== 0 && (x[et + q] = k - B << 24 | 64 << 16 | 0), m.bits = P, 0;
  }, Kr;
}
var Wa;
function qd() {
  if (Wa) return Se;
  Wa = 1;
  var t = Ve(), e = ms(), n = ys(), r = Jd(), i = Zd(), o = 0, a = 1, s = 2, l = 4, c = 5, d = 6, u = 0, h = 1, f = 2, v = -2, y = -3, x = -4, b = -5, w = 8, m = 1, A = 2, k = 3, E = 4, T = 5, L = 6, P = 7, R = 8, B = 9, W = 10, H = 11, q = 12, Q = 13, lt = 14, st = 15, J = 16, et = 17, ft = 18, ot = 19, mt = 20, V = 21, vt = 22, pt = 23, bt = 24, _t = 25, Ft = 26, I = 27, $ = 28, j = 29, ut = 30, O = 31, wt = 32, z = 852, at = 592, ct = 15, rt = ct;
  function xt(F) {
    return (F >>> 24 & 255) + (F >>> 8 & 65280) + ((F & 65280) << 8) + ((F & 255) << 24);
  }
  function kt() {
    this.mode = 0, this.last = !1, this.wrap = 0, this.havedict = !1, this.flags = 0, this.dmax = 0, this.check = 0, this.total = 0, this.head = null, this.wbits = 0, this.wsize = 0, this.whave = 0, this.wnext = 0, this.window = null, this.hold = 0, this.bits = 0, this.length = 0, this.offset = 0, this.extra = 0, this.lencode = null, this.distcode = null, this.lenbits = 0, this.distbits = 0, this.ncode = 0, this.nlen = 0, this.ndist = 0, this.have = 0, this.next = null, this.lens = new t.Buf16(320), this.work = new t.Buf16(288), this.lendyn = null, this.distdyn = null, this.sane = 0, this.back = 0, this.was = 0;
  }
  function Nt(F) {
    var U;
    return !F || !F.state ? v : (U = F.state, F.total_in = F.total_out = U.total = 0, F.msg = "", U.wrap && (F.adler = U.wrap & 1), U.mode = m, U.last = 0, U.havedict = 0, U.dmax = 32768, U.head = null, U.hold = 0, U.bits = 0, U.lencode = U.lendyn = new t.Buf32(z), U.distcode = U.distdyn = new t.Buf32(at), U.sane = 1, U.back = -1, u);
  }
  function jt(F) {
    var U;
    return !F || !F.state ? v : (U = F.state, U.wsize = 0, U.whave = 0, U.wnext = 0, Nt(F));
  }
  function le(F, U) {
    var _, it;
    return !F || !F.state || (it = F.state, U < 0 ? (_ = 0, U = -U) : (_ = (U >> 4) + 1, U < 48 && (U &= 15)), U && (U < 8 || U > 15)) ? v : (it.window !== null && it.wbits !== U && (it.window = null), it.wrap = _, it.wbits = U, jt(F));
  }
  function Ut(F, U) {
    var _, it;
    return F ? (it = new kt(), F.state = it, it.window = null, _ = le(F, U), _ !== u && (F.state = null), _) : v;
  }
  function Rt(F) {
    return Ut(F, rt);
  }
  var ce = !0, re, Ot;
  function Lt(F) {
    if (ce) {
      var U;
      for (re = new t.Buf32(512), Ot = new t.Buf32(32), U = 0; U < 144; )
        F.lens[U++] = 8;
      for (; U < 256; )
        F.lens[U++] = 9;
      for (; U < 280; )
        F.lens[U++] = 7;
      for (; U < 288; )
        F.lens[U++] = 8;
      for (i(a, F.lens, 0, 288, re, 0, F.work, { bits: 9 }), U = 0; U < 32; )
        F.lens[U++] = 5;
      i(s, F.lens, 0, 32, Ot, 0, F.work, { bits: 5 }), ce = !1;
    }
    F.lencode = re, F.lenbits = 9, F.distcode = Ot, F.distbits = 5;
  }
  function ht(F, U, _, it) {
    var yt, p = F.state;
    return p.window === null && (p.wsize = 1 << p.wbits, p.wnext = 0, p.whave = 0, p.window = new t.Buf8(p.wsize)), it >= p.wsize ? (t.arraySet(p.window, U, _ - p.wsize, p.wsize, 0), p.wnext = 0, p.whave = p.wsize) : (yt = p.wsize - p.wnext, yt > it && (yt = it), t.arraySet(p.window, U, _ - it, yt, p.wnext), it -= yt, it ? (t.arraySet(p.window, U, _ - it, it, 0), p.wnext = it, p.whave = p.wsize) : (p.wnext += yt, p.wnext === p.wsize && (p.wnext = 0), p.whave < p.wsize && (p.whave += yt))), 0;
  }
  function S(F, U) {
    var _, it, yt, p, K, nt, M, D, Z, Et, St, Mt, Pt, Pe, Wt = 0, $t, te, ie, ue, Zn, qn, Kt, we, ne = new t.Buf8(4), $e, Le, ka = (
      /* permutation of code lengths */
      [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15]
    );
    if (!F || !F.state || !F.output || !F.input && F.avail_in !== 0)
      return v;
    _ = F.state, _.mode === q && (_.mode = Q), K = F.next_out, yt = F.output, M = F.avail_out, p = F.next_in, it = F.input, nt = F.avail_in, D = _.hold, Z = _.bits, Et = nt, St = M, we = u;
    t:
      for (; ; )
        switch (_.mode) {
          case m:
            if (_.wrap === 0) {
              _.mode = Q;
              break;
            }
            for (; Z < 16; ) {
              if (nt === 0)
                break t;
              nt--, D += it[p++] << Z, Z += 8;
            }
            if (_.wrap & 2 && D === 35615) {
              _.check = 0, ne[0] = D & 255, ne[1] = D >>> 8 & 255, _.check = n(_.check, ne, 2, 0), D = 0, Z = 0, _.mode = A;
              break;
            }
            if (_.flags = 0, _.head && (_.head.done = !1), !(_.wrap & 1) || /* check if zlib header allowed */
            (((D & 255) << 8) + (D >> 8)) % 31) {
              F.msg = "incorrect header check", _.mode = ut;
              break;
            }
            if ((D & 15) !== w) {
              F.msg = "unknown compression method", _.mode = ut;
              break;
            }
            if (D >>>= 4, Z -= 4, Kt = (D & 15) + 8, _.wbits === 0)
              _.wbits = Kt;
            else if (Kt > _.wbits) {
              F.msg = "invalid window size", _.mode = ut;
              break;
            }
            _.dmax = 1 << Kt, F.adler = _.check = 1, _.mode = D & 512 ? W : q, D = 0, Z = 0;
            break;
          case A:
            for (; Z < 16; ) {
              if (nt === 0)
                break t;
              nt--, D += it[p++] << Z, Z += 8;
            }
            if (_.flags = D, (_.flags & 255) !== w) {
              F.msg = "unknown compression method", _.mode = ut;
              break;
            }
            if (_.flags & 57344) {
              F.msg = "unknown header flags set", _.mode = ut;
              break;
            }
            _.head && (_.head.text = D >> 8 & 1), _.flags & 512 && (ne[0] = D & 255, ne[1] = D >>> 8 & 255, _.check = n(_.check, ne, 2, 0)), D = 0, Z = 0, _.mode = k;
          case k:
            for (; Z < 32; ) {
              if (nt === 0)
                break t;
              nt--, D += it[p++] << Z, Z += 8;
            }
            _.head && (_.head.time = D), _.flags & 512 && (ne[0] = D & 255, ne[1] = D >>> 8 & 255, ne[2] = D >>> 16 & 255, ne[3] = D >>> 24 & 255, _.check = n(_.check, ne, 4, 0)), D = 0, Z = 0, _.mode = E;
          case E:
            for (; Z < 16; ) {
              if (nt === 0)
                break t;
              nt--, D += it[p++] << Z, Z += 8;
            }
            _.head && (_.head.xflags = D & 255, _.head.os = D >> 8), _.flags & 512 && (ne[0] = D & 255, ne[1] = D >>> 8 & 255, _.check = n(_.check, ne, 2, 0)), D = 0, Z = 0, _.mode = T;
          case T:
            if (_.flags & 1024) {
              for (; Z < 16; ) {
                if (nt === 0)
                  break t;
                nt--, D += it[p++] << Z, Z += 8;
              }
              _.length = D, _.head && (_.head.extra_len = D), _.flags & 512 && (ne[0] = D & 255, ne[1] = D >>> 8 & 255, _.check = n(_.check, ne, 2, 0)), D = 0, Z = 0;
            } else _.head && (_.head.extra = null);
            _.mode = L;
          case L:
            if (_.flags & 1024 && (Mt = _.length, Mt > nt && (Mt = nt), Mt && (_.head && (Kt = _.head.extra_len - _.length, _.head.extra || (_.head.extra = new Array(_.head.extra_len)), t.arraySet(
              _.head.extra,
              it,
              p,
              // extra field is limited to 65536 bytes
              // - no need for additional size check
              Mt,
              /*len + copy > state.head.extra_max - len ? state.head.extra_max : copy,*/
              Kt
            )), _.flags & 512 && (_.check = n(_.check, it, Mt, p)), nt -= Mt, p += Mt, _.length -= Mt), _.length))
              break t;
            _.length = 0, _.mode = P;
          case P:
            if (_.flags & 2048) {
              if (nt === 0)
                break t;
              Mt = 0;
              do
                Kt = it[p + Mt++], _.head && Kt && _.length < 65536 && (_.head.name += String.fromCharCode(Kt));
              while (Kt && Mt < nt);
              if (_.flags & 512 && (_.check = n(_.check, it, Mt, p)), nt -= Mt, p += Mt, Kt)
                break t;
            } else _.head && (_.head.name = null);
            _.length = 0, _.mode = R;
          case R:
            if (_.flags & 4096) {
              if (nt === 0)
                break t;
              Mt = 0;
              do
                Kt = it[p + Mt++], _.head && Kt && _.length < 65536 && (_.head.comment += String.fromCharCode(Kt));
              while (Kt && Mt < nt);
              if (_.flags & 512 && (_.check = n(_.check, it, Mt, p)), nt -= Mt, p += Mt, Kt)
                break t;
            } else _.head && (_.head.comment = null);
            _.mode = B;
          case B:
            if (_.flags & 512) {
              for (; Z < 16; ) {
                if (nt === 0)
                  break t;
                nt--, D += it[p++] << Z, Z += 8;
              }
              if (D !== (_.check & 65535)) {
                F.msg = "header crc mismatch", _.mode = ut;
                break;
              }
              D = 0, Z = 0;
            }
            _.head && (_.head.hcrc = _.flags >> 9 & 1, _.head.done = !0), F.adler = _.check = 0, _.mode = q;
            break;
          case W:
            for (; Z < 32; ) {
              if (nt === 0)
                break t;
              nt--, D += it[p++] << Z, Z += 8;
            }
            F.adler = _.check = xt(D), D = 0, Z = 0, _.mode = H;
          case H:
            if (_.havedict === 0)
              return F.next_out = K, F.avail_out = M, F.next_in = p, F.avail_in = nt, _.hold = D, _.bits = Z, f;
            F.adler = _.check = 1, _.mode = q;
          case q:
            if (U === c || U === d)
              break t;
          case Q:
            if (_.last) {
              D >>>= Z & 7, Z -= Z & 7, _.mode = I;
              break;
            }
            for (; Z < 3; ) {
              if (nt === 0)
                break t;
              nt--, D += it[p++] << Z, Z += 8;
            }
            switch (_.last = D & 1, D >>>= 1, Z -= 1, D & 3) {
              case 0:
                _.mode = lt;
                break;
              case 1:
                if (Lt(_), _.mode = mt, U === d) {
                  D >>>= 2, Z -= 2;
                  break t;
                }
                break;
              case 2:
                _.mode = et;
                break;
              case 3:
                F.msg = "invalid block type", _.mode = ut;
            }
            D >>>= 2, Z -= 2;
            break;
          case lt:
            for (D >>>= Z & 7, Z -= Z & 7; Z < 32; ) {
              if (nt === 0)
                break t;
              nt--, D += it[p++] << Z, Z += 8;
            }
            if ((D & 65535) !== (D >>> 16 ^ 65535)) {
              F.msg = "invalid stored block lengths", _.mode = ut;
              break;
            }
            if (_.length = D & 65535, D = 0, Z = 0, _.mode = st, U === d)
              break t;
          case st:
            _.mode = J;
          case J:
            if (Mt = _.length, Mt) {
              if (Mt > nt && (Mt = nt), Mt > M && (Mt = M), Mt === 0)
                break t;
              t.arraySet(yt, it, p, Mt, K), nt -= Mt, p += Mt, M -= Mt, K += Mt, _.length -= Mt;
              break;
            }
            _.mode = q;
            break;
          case et:
            for (; Z < 14; ) {
              if (nt === 0)
                break t;
              nt--, D += it[p++] << Z, Z += 8;
            }
            if (_.nlen = (D & 31) + 257, D >>>= 5, Z -= 5, _.ndist = (D & 31) + 1, D >>>= 5, Z -= 5, _.ncode = (D & 15) + 4, D >>>= 4, Z -= 4, _.nlen > 286 || _.ndist > 30) {
              F.msg = "too many length or distance symbols", _.mode = ut;
              break;
            }
            _.have = 0, _.mode = ft;
          case ft:
            for (; _.have < _.ncode; ) {
              for (; Z < 3; ) {
                if (nt === 0)
                  break t;
                nt--, D += it[p++] << Z, Z += 8;
              }
              _.lens[ka[_.have++]] = D & 7, D >>>= 3, Z -= 3;
            }
            for (; _.have < 19; )
              _.lens[ka[_.have++]] = 0;
            if (_.lencode = _.lendyn, _.lenbits = 7, $e = { bits: _.lenbits }, we = i(o, _.lens, 0, 19, _.lencode, 0, _.work, $e), _.lenbits = $e.bits, we) {
              F.msg = "invalid code lengths set", _.mode = ut;
              break;
            }
            _.have = 0, _.mode = ot;
          case ot:
            for (; _.have < _.nlen + _.ndist; ) {
              for (; Wt = _.lencode[D & (1 << _.lenbits) - 1], $t = Wt >>> 24, te = Wt >>> 16 & 255, ie = Wt & 65535, !($t <= Z); ) {
                if (nt === 0)
                  break t;
                nt--, D += it[p++] << Z, Z += 8;
              }
              if (ie < 16)
                D >>>= $t, Z -= $t, _.lens[_.have++] = ie;
              else {
                if (ie === 16) {
                  for (Le = $t + 2; Z < Le; ) {
                    if (nt === 0)
                      break t;
                    nt--, D += it[p++] << Z, Z += 8;
                  }
                  if (D >>>= $t, Z -= $t, _.have === 0) {
                    F.msg = "invalid bit length repeat", _.mode = ut;
                    break;
                  }
                  Kt = _.lens[_.have - 1], Mt = 3 + (D & 3), D >>>= 2, Z -= 2;
                } else if (ie === 17) {
                  for (Le = $t + 3; Z < Le; ) {
                    if (nt === 0)
                      break t;
                    nt--, D += it[p++] << Z, Z += 8;
                  }
                  D >>>= $t, Z -= $t, Kt = 0, Mt = 3 + (D & 7), D >>>= 3, Z -= 3;
                } else {
                  for (Le = $t + 7; Z < Le; ) {
                    if (nt === 0)
                      break t;
                    nt--, D += it[p++] << Z, Z += 8;
                  }
                  D >>>= $t, Z -= $t, Kt = 0, Mt = 11 + (D & 127), D >>>= 7, Z -= 7;
                }
                if (_.have + Mt > _.nlen + _.ndist) {
                  F.msg = "invalid bit length repeat", _.mode = ut;
                  break;
                }
                for (; Mt--; )
                  _.lens[_.have++] = Kt;
              }
            }
            if (_.mode === ut)
              break;
            if (_.lens[256] === 0) {
              F.msg = "invalid code -- missing end-of-block", _.mode = ut;
              break;
            }
            if (_.lenbits = 9, $e = { bits: _.lenbits }, we = i(a, _.lens, 0, _.nlen, _.lencode, 0, _.work, $e), _.lenbits = $e.bits, we) {
              F.msg = "invalid literal/lengths set", _.mode = ut;
              break;
            }
            if (_.distbits = 6, _.distcode = _.distdyn, $e = { bits: _.distbits }, we = i(s, _.lens, _.nlen, _.ndist, _.distcode, 0, _.work, $e), _.distbits = $e.bits, we) {
              F.msg = "invalid distances set", _.mode = ut;
              break;
            }
            if (_.mode = mt, U === d)
              break t;
          case mt:
            _.mode = V;
          case V:
            if (nt >= 6 && M >= 258) {
              F.next_out = K, F.avail_out = M, F.next_in = p, F.avail_in = nt, _.hold = D, _.bits = Z, r(F, St), K = F.next_out, yt = F.output, M = F.avail_out, p = F.next_in, it = F.input, nt = F.avail_in, D = _.hold, Z = _.bits, _.mode === q && (_.back = -1);
              break;
            }
            for (_.back = 0; Wt = _.lencode[D & (1 << _.lenbits) - 1], $t = Wt >>> 24, te = Wt >>> 16 & 255, ie = Wt & 65535, !($t <= Z); ) {
              if (nt === 0)
                break t;
              nt--, D += it[p++] << Z, Z += 8;
            }
            if (te && !(te & 240)) {
              for (ue = $t, Zn = te, qn = ie; Wt = _.lencode[qn + ((D & (1 << ue + Zn) - 1) >> ue)], $t = Wt >>> 24, te = Wt >>> 16 & 255, ie = Wt & 65535, !(ue + $t <= Z); ) {
                if (nt === 0)
                  break t;
                nt--, D += it[p++] << Z, Z += 8;
              }
              D >>>= ue, Z -= ue, _.back += ue;
            }
            if (D >>>= $t, Z -= $t, _.back += $t, _.length = ie, te === 0) {
              _.mode = Ft;
              break;
            }
            if (te & 32) {
              _.back = -1, _.mode = q;
              break;
            }
            if (te & 64) {
              F.msg = "invalid literal/length code", _.mode = ut;
              break;
            }
            _.extra = te & 15, _.mode = vt;
          case vt:
            if (_.extra) {
              for (Le = _.extra; Z < Le; ) {
                if (nt === 0)
                  break t;
                nt--, D += it[p++] << Z, Z += 8;
              }
              _.length += D & (1 << _.extra) - 1, D >>>= _.extra, Z -= _.extra, _.back += _.extra;
            }
            _.was = _.length, _.mode = pt;
          case pt:
            for (; Wt = _.distcode[D & (1 << _.distbits) - 1], $t = Wt >>> 24, te = Wt >>> 16 & 255, ie = Wt & 65535, !($t <= Z); ) {
              if (nt === 0)
                break t;
              nt--, D += it[p++] << Z, Z += 8;
            }
            if (!(te & 240)) {
              for (ue = $t, Zn = te, qn = ie; Wt = _.distcode[qn + ((D & (1 << ue + Zn) - 1) >> ue)], $t = Wt >>> 24, te = Wt >>> 16 & 255, ie = Wt & 65535, !(ue + $t <= Z); ) {
                if (nt === 0)
                  break t;
                nt--, D += it[p++] << Z, Z += 8;
              }
              D >>>= ue, Z -= ue, _.back += ue;
            }
            if (D >>>= $t, Z -= $t, _.back += $t, te & 64) {
              F.msg = "invalid distance code", _.mode = ut;
              break;
            }
            _.offset = ie, _.extra = te & 15, _.mode = bt;
          case bt:
            if (_.extra) {
              for (Le = _.extra; Z < Le; ) {
                if (nt === 0)
                  break t;
                nt--, D += it[p++] << Z, Z += 8;
              }
              _.offset += D & (1 << _.extra) - 1, D >>>= _.extra, Z -= _.extra, _.back += _.extra;
            }
            if (_.offset > _.dmax) {
              F.msg = "invalid distance too far back", _.mode = ut;
              break;
            }
            _.mode = _t;
          case _t:
            if (M === 0)
              break t;
            if (Mt = St - M, _.offset > Mt) {
              if (Mt = _.offset - Mt, Mt > _.whave && _.sane) {
                F.msg = "invalid distance too far back", _.mode = ut;
                break;
              }
              Mt > _.wnext ? (Mt -= _.wnext, Pt = _.wsize - Mt) : Pt = _.wnext - Mt, Mt > _.length && (Mt = _.length), Pe = _.window;
            } else
              Pe = yt, Pt = K - _.offset, Mt = _.length;
            Mt > M && (Mt = M), M -= Mt, _.length -= Mt;
            do
              yt[K++] = Pe[Pt++];
            while (--Mt);
            _.length === 0 && (_.mode = V);
            break;
          case Ft:
            if (M === 0)
              break t;
            yt[K++] = _.length, M--, _.mode = V;
            break;
          case I:
            if (_.wrap) {
              for (; Z < 32; ) {
                if (nt === 0)
                  break t;
                nt--, D |= it[p++] << Z, Z += 8;
              }
              if (St -= M, F.total_out += St, _.total += St, St && (F.adler = _.check = /*UPDATE(state.check, put - _out, _out);*/
              _.flags ? n(_.check, yt, St, K - St) : e(_.check, yt, St, K - St)), St = M, (_.flags ? D : xt(D)) !== _.check) {
                F.msg = "incorrect data check", _.mode = ut;
                break;
              }
              D = 0, Z = 0;
            }
            _.mode = $;
          case $:
            if (_.wrap && _.flags) {
              for (; Z < 32; ) {
                if (nt === 0)
                  break t;
                nt--, D += it[p++] << Z, Z += 8;
              }
              if (D !== (_.total & 4294967295)) {
                F.msg = "incorrect length check", _.mode = ut;
                break;
              }
              D = 0, Z = 0;
            }
            _.mode = j;
          case j:
            we = h;
            break t;
          case ut:
            we = y;
            break t;
          case O:
            return x;
          case wt:
          default:
            return v;
        }
    return F.next_out = K, F.avail_out = M, F.next_in = p, F.avail_in = nt, _.hold = D, _.bits = Z, (_.wsize || St !== F.avail_out && _.mode < ut && (_.mode < I || U !== l)) && ht(F, F.output, F.next_out, St - F.avail_out), Et -= F.avail_in, St -= F.avail_out, F.total_in += Et, F.total_out += St, _.total += St, _.wrap && St && (F.adler = _.check = /*UPDATE(state.check, strm.next_out - _out, _out);*/
    _.flags ? n(_.check, yt, St, F.next_out - St) : e(_.check, yt, St, F.next_out - St)), F.data_type = _.bits + (_.last ? 64 : 0) + (_.mode === q ? 128 : 0) + (_.mode === mt || _.mode === st ? 256 : 0), (Et === 0 && St === 0 || U === l) && we === u && (we = b), we;
  }
  function N(F) {
    if (!F || !F.state)
      return v;
    var U = F.state;
    return U.window && (U.window = null), F.state = null, u;
  }
  function tt(F, U) {
    var _;
    return !F || !F.state || (_ = F.state, !(_.wrap & 2)) ? v : (_.head = U, U.done = !1, u);
  }
  function G(F, U) {
    var _ = U.length, it, yt, p;
    return !F || !F.state || (it = F.state, it.wrap !== 0 && it.mode !== H) ? v : it.mode === H && (yt = 1, yt = e(yt, U, _, 0), yt !== it.check) ? y : (p = ht(F, U, _, _), p ? (it.mode = O, x) : (it.havedict = 1, u));
  }
  return Se.inflateReset = jt, Se.inflateReset2 = le, Se.inflateResetKeep = Nt, Se.inflateInit = Rt, Se.inflateInit2 = Ut, Se.inflate = S, Se.inflateEnd = N, Se.inflateGetHeader = tt, Se.inflateSetDictionary = G, Se.inflateInfo = "pako inflate (from Nodeca project)", Se;
}
var Qr, Va;
function bs() {
  return Va || (Va = 1, Qr = {
    /* Allowed flush values; see deflate() and inflate() below for details */
    Z_NO_FLUSH: 0,
    Z_PARTIAL_FLUSH: 1,
    Z_SYNC_FLUSH: 2,
    Z_FULL_FLUSH: 3,
    Z_FINISH: 4,
    Z_BLOCK: 5,
    Z_TREES: 6,
    /* Return codes for the compression/decompression functions. Negative values
    * are errors, positive values are used for special but normal events.
    */
    Z_OK: 0,
    Z_STREAM_END: 1,
    Z_NEED_DICT: 2,
    Z_ERRNO: -1,
    Z_STREAM_ERROR: -2,
    Z_DATA_ERROR: -3,
    //Z_MEM_ERROR:     -4,
    Z_BUF_ERROR: -5,
    //Z_VERSION_ERROR: -6,
    /* compression levels */
    Z_NO_COMPRESSION: 0,
    Z_BEST_SPEED: 1,
    Z_BEST_COMPRESSION: 9,
    Z_DEFAULT_COMPRESSION: -1,
    Z_FILTERED: 1,
    Z_HUFFMAN_ONLY: 2,
    Z_RLE: 3,
    Z_FIXED: 4,
    Z_DEFAULT_STRATEGY: 0,
    /* Possible values of the data_type field (though see inflate()) */
    Z_BINARY: 0,
    Z_TEXT: 1,
    //Z_ASCII:                1, // = Z_TEXT (deprecated)
    Z_UNKNOWN: 2,
    /* The deflate compression method */
    Z_DEFLATED: 8
    //Z_NULL:                 null // Use -1 or null inline, depending on var type
  }), Qr;
}
var ti, Ja;
function Kd() {
  if (Ja) return ti;
  Ja = 1;
  function t() {
    this.text = 0, this.time = 0, this.xflags = 0, this.os = 0, this.extra = null, this.extra_len = 0, this.name = "", this.comment = "", this.hcrc = 0, this.done = !1;
  }
  return ti = t, ti;
}
var Za;
function Qd() {
  if (Za) return hn;
  Za = 1;
  var t = qd(), e = Ve(), n = xs(), r = bs(), i = Vi(), o = vs(), a = Kd(), s = Object.prototype.toString;
  function l(u) {
    if (!(this instanceof l)) return new l(u);
    this.options = e.assign({
      chunkSize: 16384,
      windowBits: 0,
      to: ""
    }, u || {});
    var h = this.options;
    h.raw && h.windowBits >= 0 && h.windowBits < 16 && (h.windowBits = -h.windowBits, h.windowBits === 0 && (h.windowBits = -15)), h.windowBits >= 0 && h.windowBits < 16 && !(u && u.windowBits) && (h.windowBits += 32), h.windowBits > 15 && h.windowBits < 48 && (h.windowBits & 15 || (h.windowBits |= 15)), this.err = 0, this.msg = "", this.ended = !1, this.chunks = [], this.strm = new o(), this.strm.avail_out = 0;
    var f = t.inflateInit2(
      this.strm,
      h.windowBits
    );
    if (f !== r.Z_OK)
      throw new Error(i[f]);
    if (this.header = new a(), t.inflateGetHeader(this.strm, this.header), h.dictionary && (typeof h.dictionary == "string" ? h.dictionary = n.string2buf(h.dictionary) : s.call(h.dictionary) === "[object ArrayBuffer]" && (h.dictionary = new Uint8Array(h.dictionary)), h.raw && (f = t.inflateSetDictionary(this.strm, h.dictionary), f !== r.Z_OK)))
      throw new Error(i[f]);
  }
  l.prototype.push = function(u, h) {
    var f = this.strm, v = this.options.chunkSize, y = this.options.dictionary, x, b, w, m, A, k = !1;
    if (this.ended)
      return !1;
    b = h === ~~h ? h : h === !0 ? r.Z_FINISH : r.Z_NO_FLUSH, typeof u == "string" ? f.input = n.binstring2buf(u) : s.call(u) === "[object ArrayBuffer]" ? f.input = new Uint8Array(u) : f.input = u, f.next_in = 0, f.avail_in = f.input.length;
    do {
      if (f.avail_out === 0 && (f.output = new e.Buf8(v), f.next_out = 0, f.avail_out = v), x = t.inflate(f, r.Z_NO_FLUSH), x === r.Z_NEED_DICT && y && (x = t.inflateSetDictionary(this.strm, y)), x === r.Z_BUF_ERROR && k === !0 && (x = r.Z_OK, k = !1), x !== r.Z_STREAM_END && x !== r.Z_OK)
        return this.onEnd(x), this.ended = !0, !1;
      f.next_out && (f.avail_out === 0 || x === r.Z_STREAM_END || f.avail_in === 0 && (b === r.Z_FINISH || b === r.Z_SYNC_FLUSH)) && (this.options.to === "string" ? (w = n.utf8border(f.output, f.next_out), m = f.next_out - w, A = n.buf2string(f.output, w), f.next_out = m, f.avail_out = v - m, m && e.arraySet(f.output, f.output, w, m, 0), this.onData(A)) : this.onData(e.shrinkBuf(f.output, f.next_out))), f.avail_in === 0 && f.avail_out === 0 && (k = !0);
    } while ((f.avail_in > 0 || f.avail_out === 0) && x !== r.Z_STREAM_END);
    return x === r.Z_STREAM_END && (b = r.Z_FINISH), b === r.Z_FINISH ? (x = t.inflateEnd(this.strm), this.onEnd(x), this.ended = !0, x === r.Z_OK) : (b === r.Z_SYNC_FLUSH && (this.onEnd(r.Z_OK), f.avail_out = 0), !0);
  }, l.prototype.onData = function(u) {
    this.chunks.push(u);
  }, l.prototype.onEnd = function(u) {
    u === r.Z_OK && (this.options.to === "string" ? this.result = this.chunks.join("") : this.result = e.flattenChunks(this.chunks)), this.chunks = [], this.err = u, this.msg = this.strm.msg;
  };
  function c(u, h) {
    var f = new l(h);
    if (f.push(u, !0), f.err)
      throw f.msg || i[f.err];
    return f.result;
  }
  function d(u, h) {
    return h = h || {}, h.raw = !0, c(u, h);
  }
  return hn.Inflate = l, hn.inflate = c, hn.inflateRaw = d, hn.ungzip = c, hn;
}
var ei, qa;
function tu() {
  if (qa) return ei;
  qa = 1;
  var t = Ve().assign, e = Vd(), n = Qd(), r = bs(), i = {};
  return t(i, e, n, r), ei = i, ei;
}
(function(t) {
  (function() {
    var e = {};
    t.exports = e;
    var n;
    typeof Sc == "function" ? n = tu() : n = self.pako;
    function r() {
      (typeof process > "u" || process.env.NODE_ENV == "development") && console.log.apply(console, arguments);
    }
    (function(i, o) {
      (function() {
        var a = typeof Symbol == "function" && typeof Symbol.iterator == "symbol" ? function(c) {
          return typeof c;
        } : function(c) {
          return c && typeof Symbol == "function" && c.constructor === Symbol && c !== Symbol.prototype ? "symbol" : typeof c;
        }, s = function() {
          function c(d) {
            this.message = "JPEG error: " + d;
          }
          return c.prototype = Error(), c.prototype.name = "JpegError", c.constructor = c;
        }(), l = function() {
          function c(d, u) {
            this.message = d, this.g = u;
          }
          return c.prototype = Error(), c.prototype.name = "DNLMarkerError", c.constructor = c;
        }();
        (function() {
          function c() {
            this.M = null, this.B = -1;
          }
          function d(y, x) {
            for (var b = 0, w = [], m, A, k = 16; 0 < k && !y[k - 1]; ) k--;
            w.push({ children: [], index: 0 });
            var E = w[0], T;
            for (m = 0; m < k; m++) {
              for (A = 0; A < y[m]; A++) {
                for (E = w.pop(), E.children[E.index] = x[b]; 0 < E.index; ) E = w.pop();
                for (E.index++, w.push(E); w.length <= m; ) w.push(T = { children: [], index: 0 }), E.children[E.index] = T.children, E = T;
                b++;
              }
              m + 1 < k && (w.push(T = { children: [], index: 0 }), E.children[E.index] = T.children, E = T);
            }
            return w[0].children;
          }
          function u(y, x, b, w, m, A, k, E, T) {
            function L() {
              if (0 < ot) return ot--, ft >> ot & 1;
              if (ft = y[x++], ft === 255) {
                var ct = y[x++];
                if (ct) {
                  if (ct === 220 && st) {
                    x += 2;
                    var rt = y[x++] << 8 | y[x++];
                    if (0 < rt && rt !== b.g) throw new l("Found DNL marker (0xFFDC) while parsing scan data", rt);
                  }
                  throw new s("unexpected marker " + (ft << 8 | ct).toString(16));
                }
              }
              return ot = 7, ft >>> 7;
            }
            function P(ct) {
              for (; ; ) {
                if (ct = ct[L()], typeof ct == "number") return ct;
                if ((typeof ct > "u" ? "undefined" : a(ct)) !== "object") throw new s("invalid huffman sequence");
              }
            }
            function R(ct) {
              for (var rt = 0; 0 < ct; ) rt = rt << 1 | L(), ct--;
              return rt;
            }
            function B(ct) {
              if (ct === 1) return L() === 1 ? 1 : -1;
              var rt = R(ct);
              return rt >= 1 << ct - 1 ? rt : rt + (-1 << ct) + 1;
            }
            function W(ct, rt) {
              var xt = P(ct.D);
              for (xt = xt === 0 ? 0 : B(xt), ct.a[rt] = ct.m += xt, xt = 1; 64 > xt; ) {
                var kt = P(ct.o), Nt = kt & 15;
                if (kt >>= 4, Nt === 0) {
                  if (15 > kt) break;
                  xt += 16;
                } else xt += kt, ct.a[rt + v[xt]] = B(Nt), xt++;
              }
            }
            function H(ct, rt) {
              var xt = P(ct.D);
              xt = xt === 0 ? 0 : B(xt) << T, ct.a[rt] = ct.m += xt;
            }
            function q(ct, rt) {
              ct.a[rt] |= L() << T;
            }
            function Q(ct, rt) {
              if (0 < mt) mt--;
              else for (var xt = A; xt <= k; ) {
                var kt = P(ct.o), Nt = kt & 15;
                if (kt >>= 4, Nt === 0) {
                  if (15 > kt) {
                    mt = R(kt) + (1 << kt) - 1;
                    break;
                  }
                  xt += 16;
                } else xt += kt, ct.a[rt + v[xt]] = B(Nt) * (1 << T), xt++;
              }
            }
            function lt(ct, rt) {
              for (var xt = A, kt = 0, Nt; xt <= k; ) {
                Nt = rt + v[xt];
                var jt = 0 > ct.a[Nt] ? -1 : 1;
                switch (V) {
                  case 0:
                    if (kt = P(ct.o), Nt = kt & 15, kt >>= 4, Nt === 0) 15 > kt ? (mt = R(kt) + (1 << kt), V = 4) : (kt = 16, V = 1);
                    else {
                      if (Nt !== 1) throw new s("invalid ACn encoding");
                      vt = B(Nt), V = kt ? 2 : 3;
                    }
                    continue;
                  case 1:
                  case 2:
                    ct.a[Nt] ? ct.a[Nt] += jt * (L() << T) : (kt--, kt === 0 && (V = V === 2 ? 3 : 0));
                    break;
                  case 3:
                    ct.a[Nt] ? ct.a[Nt] += jt * (L() << T) : (ct.a[Nt] = vt << T, V = 0);
                    break;
                  case 4:
                    ct.a[Nt] && (ct.a[Nt] += jt * (L() << T));
                }
                xt++;
              }
              V === 4 && (mt--, mt === 0 && (V = 0));
            }
            for (var st = 9 < arguments.length && arguments[9] !== void 0 ? arguments[9] : !1, J = b.P, et = x, ft = 0, ot = 0, mt = 0, V = 0, vt, pt = w.length, bt, _t, Ft, I, $ = b.S ? A === 0 ? E === 0 ? H : q : E === 0 ? Q : lt : W, j = 0, ut = pt === 1 ? w[0].c * w[0].l : J * b.O, O, wt; j < ut; ) {
              var z = m ? Math.min(ut - j, m) : ut;
              for (bt = 0; bt < pt; bt++) w[bt].m = 0;
              if (mt = 0, pt === 1) {
                var at = w[0];
                for (I = 0; I < z; I++) $(at, 64 * ((at.c + 1) * (j / at.c | 0) + j % at.c)), j++;
              } else for (I = 0; I < z; I++) {
                for (bt = 0; bt < pt; bt++) for (at = w[bt], O = at.h, wt = at.j, _t = 0; _t < wt; _t++) for (Ft = 0; Ft < O; Ft++) $(at, 64 * ((at.c + 1) * ((j / J | 0) * at.j + _t) + (j % J * at.h + Ft)));
                j++;
              }
              if (ot = 0, (at = f(y, x)) && at.f && ((0, _util.warn)("decodeScan - unexpected MCU data, current marker is: " + at.f), x = at.offset), at = at && at.F, !at || 65280 >= at) throw new s("marker was not found");
              if (65488 <= at && 65495 >= at) x += 2;
              else break;
            }
            return (at = f(y, x)) && at.f && ((0, _util.warn)("decodeScan - unexpected Scan data, current marker is: " + at.f), x = at.offset), x - et;
          }
          function h(y, x) {
            for (var b = x.c, w = x.l, m = new Int16Array(64), A = 0; A < w; A++) for (var k = 0; k < b; k++) {
              var E = 64 * ((x.c + 1) * A + k), T = m, L = x.G, P = x.a;
              if (!L) throw new s("missing required Quantization Table.");
              for (var R = 0; 64 > R; R += 8) {
                var B = P[E + R], W = P[E + R + 1], H = P[E + R + 2], q = P[E + R + 3], Q = P[E + R + 4], lt = P[E + R + 5], st = P[E + R + 6], J = P[E + R + 7];
                if (B *= L[R], !(W | H | q | Q | lt | st | J)) B = 5793 * B + 512 >> 10, T[R] = B, T[R + 1] = B, T[R + 2] = B, T[R + 3] = B, T[R + 4] = B, T[R + 5] = B, T[R + 6] = B, T[R + 7] = B;
                else {
                  W *= L[R + 1], H *= L[R + 2], q *= L[R + 3], Q *= L[R + 4], lt *= L[R + 5], st *= L[R + 6], J *= L[R + 7];
                  var et = 5793 * B + 128 >> 8, ft = 5793 * Q + 128 >> 8, ot = H, mt = st;
                  Q = 2896 * (W - J) + 128 >> 8, J = 2896 * (W + J) + 128 >> 8, q <<= 4, lt <<= 4, et = et + ft + 1 >> 1, ft = et - ft, B = 3784 * ot + 1567 * mt + 128 >> 8, ot = 1567 * ot - 3784 * mt + 128 >> 8, mt = B, Q = Q + lt + 1 >> 1, lt = Q - lt, J = J + q + 1 >> 1, q = J - q, et = et + mt + 1 >> 1, mt = et - mt, ft = ft + ot + 1 >> 1, ot = ft - ot, B = 2276 * Q + 3406 * J + 2048 >> 12, Q = 3406 * Q - 2276 * J + 2048 >> 12, J = B, B = 799 * q + 4017 * lt + 2048 >> 12, q = 4017 * q - 799 * lt + 2048 >> 12, lt = B, T[R] = et + J, T[R + 7] = et - J, T[R + 1] = ft + lt, T[R + 6] = ft - lt, T[R + 2] = ot + q, T[R + 5] = ot - q, T[R + 3] = mt + Q, T[R + 4] = mt - Q;
                }
              }
              for (L = 0; 8 > L; ++L) B = T[L], W = T[L + 8], H = T[L + 16], q = T[L + 24], Q = T[L + 32], lt = T[L + 40], st = T[L + 48], J = T[L + 56], W | H | q | Q | lt | st | J ? (et = 5793 * B + 2048 >> 12, ft = 5793 * Q + 2048 >> 12, ot = H, mt = st, Q = 2896 * (W - J) + 2048 >> 12, J = 2896 * (W + J) + 2048 >> 12, et = (et + ft + 1 >> 1) + 4112, ft = et - ft, B = 3784 * ot + 1567 * mt + 2048 >> 12, ot = 1567 * ot - 3784 * mt + 2048 >> 12, mt = B, Q = Q + lt + 1 >> 1, lt = Q - lt, J = J + q + 1 >> 1, q = J - q, et = et + mt + 1 >> 1, mt = et - mt, ft = ft + ot + 1 >> 1, ot = ft - ot, B = 2276 * Q + 3406 * J + 2048 >> 12, Q = 3406 * Q - 2276 * J + 2048 >> 12, J = B, B = 799 * q + 4017 * lt + 2048 >> 12, q = 4017 * q - 799 * lt + 2048 >> 12, lt = B, B = et + J, J = et - J, W = ft + lt, st = ft - lt, H = ot + q, lt = ot - q, q = mt + Q, Q = mt - Q, B = 16 > B ? 0 : 4080 <= B ? 255 : B >> 4, W = 16 > W ? 0 : 4080 <= W ? 255 : W >> 4, H = 16 > H ? 0 : 4080 <= H ? 255 : H >> 4, q = 16 > q ? 0 : 4080 <= q ? 255 : q >> 4, Q = 16 > Q ? 0 : 4080 <= Q ? 255 : Q >> 4, lt = 16 > lt ? 0 : 4080 <= lt ? 255 : lt >> 4, st = 16 > st ? 0 : 4080 <= st ? 255 : st >> 4, J = 16 > J ? 0 : 4080 <= J ? 255 : J >> 4, P[E + L] = B, P[E + L + 8] = W, P[E + L + 16] = H, P[E + L + 24] = q, P[E + L + 32] = Q, P[E + L + 40] = lt, P[E + L + 48] = st, P[E + L + 56] = J) : (B = 5793 * B + 8192 >> 14, B = -2040 > B ? 0 : 2024 <= B ? 255 : B + 2056 >> 4, P[E + L] = B, P[E + L + 8] = B, P[E + L + 16] = B, P[E + L + 24] = B, P[E + L + 32] = B, P[E + L + 40] = B, P[E + L + 48] = B, P[E + L + 56] = B);
            }
            return x.a;
          }
          function f(y, x) {
            var b = 2 < arguments.length && arguments[2] !== void 0 ? arguments[2] : x, w = y.length - 1;
            if (b = b < x ? b : x, x >= w) return null;
            var m = y[x] << 8 | y[x + 1];
            if (65472 <= m && 65534 >= m) return { f: null, F: m, offset: x };
            for (var A = y[b] << 8 | y[b + 1]; !(65472 <= A && 65534 >= A); ) {
              if (++b >= w) return null;
              A = y[b] << 8 | y[b + 1];
            }
            return { f: m.toString(16), F: A, offset: b };
          }
          var v = new Uint8Array([
            0,
            1,
            8,
            16,
            9,
            2,
            3,
            10,
            17,
            24,
            32,
            25,
            18,
            11,
            4,
            5,
            12,
            19,
            26,
            33,
            40,
            48,
            41,
            34,
            27,
            20,
            13,
            6,
            7,
            14,
            21,
            28,
            35,
            42,
            49,
            56,
            57,
            50,
            43,
            36,
            29,
            22,
            15,
            23,
            30,
            37,
            44,
            51,
            58,
            59,
            52,
            45,
            38,
            31,
            39,
            46,
            53,
            60,
            61,
            54,
            47,
            55,
            62,
            63
          ]);
          c.prototype = { parse: function(y) {
            function x() {
              var ot = y[k] << 8 | y[k + 1];
              return k += 2, ot;
            }
            function b() {
              var ot = x();
              ot = k + ot - 2;
              var mt = f(y, ot, k);
              return mt && mt.f && ((0, _util.warn)("readDataBlock - incorrect length, current marker is: " + mt.f), ot = mt.offset), ot = y.subarray(k, ot), k += ot.length, ot;
            }
            function w(ot) {
              for (var mt = Math.ceil(ot.v / 8 / ot.s), V = Math.ceil(ot.g / 8 / ot.u), vt = 0; vt < ot.b.length; vt++) {
                et = ot.b[vt];
                var pt = Math.ceil(Math.ceil(ot.v / 8) * et.h / ot.s), bt = Math.ceil(Math.ceil(ot.g / 8) * et.j / ot.u);
                et.a = new Int16Array(64 * V * et.j * (mt * et.h + 1)), et.c = pt, et.l = bt;
              }
              ot.P = mt, ot.O = V;
            }
            var m = (1 < arguments.length && arguments[1] !== void 0 ? arguments[1] : {}).N, A = m === void 0 ? null : m, k = 0, E = null, T = 0;
            m = [];
            var L = [], P = [], R = x();
            if (R !== 65496) throw new s("SOI not found");
            for (R = x(); R !== 65497; ) {
              switch (R) {
                case 65504:
                case 65505:
                case 65506:
                case 65507:
                case 65508:
                case 65509:
                case 65510:
                case 65511:
                case 65512:
                case 65513:
                case 65514:
                case 65515:
                case 65516:
                case 65517:
                case 65518:
                case 65519:
                case 65534:
                  var B = b();
                  R === 65518 && B[0] === 65 && B[1] === 100 && B[2] === 111 && B[3] === 98 && B[4] === 101 && (E = { version: B[5] << 8 | B[6], Y: B[7] << 8 | B[8], Z: B[9] << 8 | B[10], W: B[11] });
                  break;
                case 65499:
                  R = x() + k - 2;
                  for (var W; k < R; ) {
                    var H = y[k++], q = new Uint16Array(64);
                    if (H >> 4) if (H >> 4 === 1) for (B = 0; 64 > B; B++) W = v[B], q[W] = x();
                    else throw new s("DQT - invalid table spec");
                    else for (B = 0; 64 > B; B++) W = v[B], q[W] = y[k++];
                    m[H & 15] = q;
                  }
                  break;
                case 65472:
                case 65473:
                case 65474:
                  if (Q) throw new s("Only single frame JPEGs supported");
                  x();
                  var Q = {};
                  for (Q.X = R === 65473, Q.S = R === 65474, Q.precision = y[k++], R = x(), Q.g = A || R, Q.v = x(), Q.b = [], Q.C = {}, B = y[k++], R = q = H = 0; R < B; R++) {
                    W = y[k];
                    var lt = y[k + 1] >> 4, st = y[k + 1] & 15;
                    H < lt && (H = lt), q < st && (q = st), lt = Q.b.push({ h: lt, j: st, T: y[k + 2], G: null }), Q.C[W] = lt - 1, k += 3;
                  }
                  Q.s = H, Q.u = q, w(Q);
                  break;
                case 65476:
                  for (W = x(), R = 2; R < W; ) {
                    for (H = y[k++], q = new Uint8Array(16), B = lt = 0; 16 > B; B++, k++) lt += q[B] = y[k];
                    for (st = new Uint8Array(lt), B = 0; B < lt; B++, k++) st[B] = y[k];
                    R += 17 + lt, (H >> 4 ? L : P)[H & 15] = d(q, st);
                  }
                  break;
                case 65501:
                  x();
                  var J = x();
                  break;
                case 65498:
                  for (B = ++T === 1 && !A, x(), H = y[k++], W = [], R = 0; R < H; R++) {
                    q = Q.C[y[k++]];
                    var et = Q.b[q];
                    q = y[k++], et.D = P[q >> 4], et.o = L[q & 15], W.push(et);
                  }
                  R = y[k++], H = y[k++], q = y[k++];
                  try {
                    var ft = u(y, k, Q, W, J, R, H, q >> 4, q & 15, B);
                    k += ft;
                  } catch (ot) {
                    if (ot instanceof l) return (0, _util.warn)('Attempting to re-parse JPEG image using "scanLines" parameter found in DNL marker (0xFFDC) segment.'), this.parse(y, { N: ot.g });
                    throw ot;
                  }
                  break;
                case 65500:
                  k += 4;
                  break;
                case 65535:
                  y[k] !== 255 && k--;
                  break;
                default:
                  if (y[k - 3] === 255 && 192 <= y[k - 2] && 254 >= y[k - 2]) k -= 3;
                  else if ((B = f(y, k - 2)) && B.f) (0, _util.warn)("JpegImage.parse - unexpected data, current marker is: " + B.f), k = B.offset;
                  else throw new s("unknown marker " + R.toString(16));
              }
              R = x();
            }
            for (this.width = Q.v, this.height = Q.g, this.A = E, this.b = [], R = 0; R < Q.b.length; R++)
              et = Q.b[R], (J = m[et.T]) && (et.G = J), this.b.push({ R: h(Q, et), U: et.h / Q.s, V: et.j / Q.u, c: et.c, l: et.l });
            this.i = this.b.length;
          }, L: function(y, x) {
            var b = this.width / y, w = this.height / x, m, A, k = this.b.length, E = y * x * k, T = new Uint8ClampedArray(E), L = new Uint32Array(y);
            for (A = 0; A < k; A++) {
              var P = this.b[A], R = P.U * b, B = P.V * w, W = A, H = P.R, q = P.c + 1 << 3;
              for (m = 0; m < y; m++) P = 0 | m * R, L[m] = (P & 4294967288) << 3 | P & 7;
              for (R = 0; R < x; R++) for (P = 0 | R * B, P = q * (P & 4294967288) | (P & 7) << 3, m = 0; m < y; m++) T[W] = H[P + L[m]], W += k;
            }
            if (w = this.M) for (A = 0; A < E; ) for (b = P = 0; P < k; P++, A++, b += 2) T[A] = (T[A] * w[b] >> 8) + w[b + 1];
            return T;
          }, w: function() {
            return this.A ? !!this.A.W : this.i === 3 ? this.B !== 0 : this.B === 1;
          }, I: function(y) {
            for (var x, b, w, m = 0, A = y.length; m < A; m += 3) x = y[m], b = y[m + 1], w = y[m + 2], y[m] = x - 179.456 + 1.402 * w, y[m + 1] = x + 135.459 - 0.344 * b - 0.714 * w, y[m + 2] = x - 226.816 + 1.772 * b;
            return y;
          }, K: function(y) {
            for (var x, b, w, m, A = 0, k = 0, E = y.length; k < E; k += 4) x = y[k], b = y[k + 1], w = y[k + 2], m = y[k + 3], y[A++] = -122.67195406894 + b * (-660635669420364e-19 * b + 437130475926232e-18 * w - 54080610064599e-18 * x + 48449797120281e-17 * m - 0.154362151871126) + w * (-957964378445773e-18 * w + 817076911346625e-18 * x - 0.00477271405408747 * m + 1.53380253221734) + x * (961250184130688e-18 * x - 0.00266257332283933 * m + 0.48357088451265) + m * (-336197177618394e-18 * m + 0.484791561490776), y[A++] = 107.268039397724 + b * (219927104525741e-19 * b - 640992018297945e-18 * w + 659397001245577e-18 * x + 426105652938837e-18 * m - 0.176491792462875) + w * (-778269941513683e-18 * w + 0.00130872261408275 * x + 770482631801132e-18 * m - 0.151051492775562) + x * (0.00126935368114843 * x - 0.00265090189010898 * m + 0.25802910206845) + m * (-318913117588328e-18 * m - 0.213742400323665), y[A++] = -20.810012546947 + b * (-570115196973677e-18 * b - 263409051004589e-19 * w + 0.0020741088115012 * x - 0.00288260236853442 * m + 0.814272968359295) + w * (-153496057440975e-19 * w - 132689043961446e-18 * x + 560833691242812e-18 * m - 0.195152027534049) + x * (0.00174418132927582 * x - 0.00255243321439347 * m + 0.116935020465145) + m * (-343531996510555e-18 * m + 0.24165260232407);
            return y.subarray(
              0,
              A
            );
          }, J: function(y) {
            for (var x, b, w, m = 0, A = y.length; m < A; m += 4) x = y[m], b = y[m + 1], w = y[m + 2], y[m] = 434.456 - x - 1.402 * w, y[m + 1] = 119.541 - x + 0.344 * b + 0.714 * w, y[m + 2] = 481.816 - x - 1.772 * b;
            return y;
          }, H: function(y) {
            for (var x, b, w, m, A = 0, k = 1 / 255, E = 0, T = y.length; E < T; E += 4) x = y[E] * k, b = y[E + 1] * k, w = y[E + 2] * k, m = y[E + 3] * k, y[A++] = 255 + x * (-4.387332384609988 * x + 54.48615194189176 * b + 18.82290502165302 * w + 212.25662451639585 * m - 285.2331026137004) + b * (1.7149763477362134 * b - 5.6096736904047315 * w - 17.873870861415444 * m - 5.497006427196366) + w * (-2.5217340131683033 * w - 21.248923337353073 * m + 17.5119270841813) - m * (21.86122147463605 * m + 189.48180835922747), y[A++] = 255 + x * (8.841041422036149 * x + 60.118027045597366 * b + 6.871425592049007 * w + 31.159100130055922 * m - 79.2970844816548) + b * (-15.310361306967817 * b + 17.575251261109482 * w + 131.35250912493976 * m - 190.9453302588951) + w * (4.444339102852739 * w + 9.8632861493405 * m - 24.86741582555878) - m * (20.737325471181034 * m + 187.80453709719578), y[A++] = 255 + x * (0.8842522430003296 * x + 8.078677503112928 * b + 30.89978309703729 * w - 0.23883238689178934 * m - 14.183576799673286) + b * (10.49593273432072 * b + 63.02378494754052 * w + 50.606957656360734 * m - 112.23884253719248) + w * (0.03296041114873217 * w + 115.60384449646641 * m - 193.58209356861505) - m * (22.33816807309886 * m + 180.12613974708367);
            return y.subarray(0, A);
          }, getData: function(y, x, b) {
            if (4 < this.i) throw new s("Unsupported color mode");
            if (y = this.L(y, x), this.i === 1 && b) {
              b = y.length, x = new Uint8ClampedArray(3 * b);
              for (var w = 0, m = 0; m < b; m++) {
                var A = y[m];
                x[w++] = A, x[w++] = A, x[w++] = A;
              }
              return x;
            }
            if (this.i === 3 && this.w()) return this.I(y);
            if (this.i === 4) {
              if (this.w()) return b ? this.K(y) : this.J(y);
              if (b) return this.H(y);
            }
            return y;
          } }, i.JpegDecoder = c;
        })();
      })(), i.encodeImage = function(a, s, l, c) {
        var d = {
          t256: [s],
          t257: [l],
          t258: [8, 8, 8, 8],
          t259: [1],
          t262: [2],
          t273: [1e3],
          // strips offset
          t277: [4],
          t278: [l],
          /* rows per strip */
          t279: [s * l * 4],
          // strip byte counts
          t282: [1],
          t283: [1],
          t284: [1],
          t286: [0],
          t287: [0],
          t296: [1],
          t305: ["Photopea (UTIF.js)"],
          t338: [1]
        };
        if (c) for (var u in c) d[u] = c[u];
        for (var h = new Uint8Array(i.encode([d])), f = new Uint8Array(a), v = new Uint8Array(1e3 + s * l * 4), u = 0; u < h.length; u++) v[u] = h[u];
        for (var u = 0; u < f.length; u++) v[1e3 + u] = f[u];
        return v.buffer;
      }, i.encode = function(a) {
        var s = new Uint8Array(2e4), l = 4, c = i._binBE;
        s[0] = 77, s[1] = 77, s[3] = 42;
        var d = 8;
        c.writeUint(s, l, d), l += 4;
        for (var u = 0; u < a.length; u++) {
          var h = i._writeIFD(c, s, d, a[u]);
          d = h[1], u < a.length - 1 && c.writeUint(s, h[0], d);
        }
        return s.slice(0, d).buffer;
      }, i.decode = function(a) {
        i.decode._decodeG3.allow2D = null;
        var s = new Uint8Array(a), l = 0, c = i._binBE.readASCII(s, l, 2);
        l += 2;
        var d = c == "II" ? i._binLE : i._binBE;
        d.readUshort(s, l), l += 2;
        var u = d.readUint(s, l);
        l += 4;
        for (var h = []; ; ) {
          var f = i._readIFD(d, s, u, h, 0, !1);
          if (u = d.readUint(s, f), u == 0) break;
        }
        return h;
      }, i.decodeImage = function(a, s, l) {
        var c = new Uint8Array(a), d = i._binBE.readASCII(c, 0, 2);
        if (s.t256 != null) {
          s.isLE = d == "II", s.width = s.t256[0], s.height = s.t257[0];
          var u = s.t259 ? s.t259[0] : 1, h = s.t266 ? s.t266[0] : 1;
          s.t284 && s.t284[0] == 2 && r("PlanarConfiguration 2 should not be used!");
          var f;
          s.t258 ? f = Math.min(32, s.t258[0]) * s.t258.length : f = s.t277 ? s.t277[0] : 1, u == 1 && s.t279 != null && s.t278 && s.t262[0] == 32803 && (f = Math.round(s.t279[0] * 8 / (s.width * s.t278[0])));
          var v = Math.ceil(s.width * f / 8) * 8, y = s.t273;
          y == null && (y = s.t324);
          var x = s.t279;
          u == 1 && y.length == 1 && (x = [s.height * (v >>> 3)]), x == null && (x = s.t325);
          var b = new Uint8Array(s.height * (v >>> 3)), w = 0;
          if (s.t322 != null) {
            for (var m = s.t322[0], A = s.t323[0], k = Math.floor((s.width + m - 1) / m), E = Math.floor((s.height + A - 1) / A), T = new Uint8Array(Math.ceil(m * A * f / 8) | 0), L = 0; L < E; L++)
              for (var P = 0; P < k; P++) {
                for (var R = L * k + P, B = 0; B < T.length; B++) T[B] = 0;
                i.decode._decompress(s, l, c, y[R], x[R], u, T, 0, h), u == 6 ? b = T : i._copyTile(T, Math.ceil(m * f / 8) | 0, A, b, Math.ceil(s.width * f / 8) | 0, s.height, Math.ceil(P * m * f / 8) | 0, L * A);
              }
            w = b.length * 8;
          } else {
            var W = s.t278 ? s.t278[0] : s.height;
            W = Math.min(W, s.height);
            for (var R = 0; R < y.length; R++)
              i.decode._decompress(s, l, c, y[R], x[R], u, b, Math.ceil(w / 8) | 0, h), w += v * W;
            w = Math.min(w, b.length * 8);
          }
          s.data = new Uint8Array(b.buffer, 0, Math.ceil(w / 8) | 0);
        }
      }, i.decode._decompress = function(a, s, l, c, d, u, h, f, v) {
        if (u == 1 || d == h.length && u != 32767) for (var y = 0; y < d; y++) h[f + y] = l[c + y];
        else if (u == 3) i.decode._decodeG3(l, c, d, h, f, a.width, v);
        else if (u == 4) i.decode._decodeG4(l, c, d, h, f, a.width, v);
        else if (u == 5) i.decode._decodeLZW(l, c, h, f);
        else if (u == 6) i.decode._decodeOldJPEG(a, l, c, d, h, f);
        else if (u == 7) i.decode._decodeNewJPEG(a, l, c, d, h, f);
        else if (u == 8)
          for (var x = new Uint8Array(l.buffer, c, d), b = o.inflate(x), w = 0; w < b.length; w++) h[f + w] = b[w];
        else u == 32767 ? i.decode._decodeARW(a, l, c, d, h, f) : u == 32773 ? i.decode._decodePackBits(l, c, d, h, f) : u == 32809 ? i.decode._decodeThunder(l, c, d, h, f) : u == 34713 ? i.decode._decodeNikon(a, s, l, c, d, h, f) : r("Unknown compression", u);
        var m = a.t258 ? Math.min(32, a.t258[0]) : 1, A = a.t277 ? a.t277[0] : 1, k = m * A >>> 3, E = a.t278 ? a.t278[0] : a.height, T = Math.ceil(m * A * a.width / 8);
        if (m == 16 && !a.isLE && a.t33422 == null)
          for (var L = 0; L < E; L++)
            for (var P = f + L * T, R = 1; R < T; R += 2) {
              var B = h[P + R];
              h[P + R] = h[P + R - 1], h[P + R - 1] = B;
            }
        if (a.t317 && a.t317[0] == 2)
          for (var L = 0; L < E; L++) {
            var W = f + L * T;
            if (m == 16) for (var y = k; y < T; y += 2) {
              var H = (h[W + y + 1] << 8 | h[W + y]) + (h[W + y - k + 1] << 8 | h[W + y - k]);
              h[W + y] = H & 255, h[W + y + 1] = H >>> 8 & 255;
            }
            else if (A == 3) for (var y = 3; y < T; y += 3)
              h[W + y] = h[W + y] + h[W + y - 3] & 255, h[W + y + 1] = h[W + y + 1] + h[W + y - 2] & 255, h[W + y + 2] = h[W + y + 2] + h[W + y - 1] & 255;
            else for (var y = k; y < T; y++) h[W + y] = h[W + y] + h[W + y - k] & 255;
          }
      }, i.decode._ljpeg_diff = function(a, s, l) {
        var c = i.decode._getbithuff, d, u;
        return d = c(a, s, l[0], l), u = c(a, s, d, 0), u & 1 << d - 1 || (u -= (1 << d) - 1), u;
      }, i.decode._decodeARW = function(a, s, l, c, d, u) {
        var h = a.t256[0], f = a.t257[0], v = a.t258[0], y = a.isLE ? i._binLE : i._binBE, x = h * f == c || h * f * 1.5 == c;
        if (!x) {
          f += 8;
          var b = [l, 0, 0, 0], w = new Uint16Array(32770), m = [
            3857,
            3856,
            3599,
            3342,
            3085,
            2828,
            2571,
            2314,
            2057,
            1800,
            1543,
            1286,
            1029,
            772,
            771,
            768,
            514,
            513
          ], V, A, k, Q, q, E = 0, T = i.decode._ljpeg_diff;
          for (w[0] = 15, k = V = 0; V < 18; V++)
            for (var L = 32768 >>> (m[V] >>> 8), A = 0; A < L; A++) w[++k] = m[V];
          for (Q = h; Q--; )
            for (q = 0; q < f + 1; q += 2)
              if (q == f && (q = 1), E += T(s, b, w), q < f) {
                var P = E & 4095;
                i.decode._putsF(d, (q * h + Q) * v, P << 16 - v);
              }
          return;
        }
        if (h * f * 1.5 == c) {
          for (var V = 0; V < c; V += 3) {
            var R = s[l + V + 0], B = s[l + V + 1], W = s[l + V + 2];
            d[u + V] = B << 4 | R >>> 4, d[u + V + 1] = R << 4 | W >>> 4, d[u + V + 2] = W << 4 | B >>> 4;
          }
          return;
        }
        var H = new Uint16Array(16), q, Q, lt, st, J, et, ft, ot, mt, V, vt, pt = new Uint8Array(h + 1);
        for (q = 0; q < f; q++) {
          for (var bt = 0; bt < h; bt++) pt[bt] = s[l++];
          for (vt = 0, Q = 0; Q < h - 30; vt += 16) {
            for (st = 2047 & (lt = y.readUint(pt, vt)), J = 2047 & lt >>> 11, et = 15 & lt >>> 22, ft = 15 & lt >>> 26, ot = 0; ot < 4 && 128 << ot <= st - J; ot++) ;
            for (mt = 30, V = 0; V < 16; V++)
              V == et ? H[V] = st : V == ft ? H[V] = J : (H[V] = ((y.readUshort(pt, vt + (mt >> 3)) >>> (mt & 7) & 127) << ot) + J, H[V] > 2047 && (H[V] = 2047), mt += 7);
            for (V = 0; V < 16; V++, Q += 2) {
              var P = H[V] << 1;
              i.decode._putsF(d, (q * h + Q) * v, P << 16 - v);
            }
            Q -= Q & 1 ? 1 : 31;
          }
        }
      }, i.decode._decodeNikon = function(a, s, l, c, d, u, h) {
        var f = [
          [
            0,
            0,
            1,
            5,
            1,
            1,
            1,
            1,
            1,
            1,
            2,
            0,
            0,
            0,
            0,
            0,
            0,
            /* 12-bit lossy */
            5,
            4,
            3,
            6,
            2,
            7,
            1,
            0,
            8,
            9,
            11,
            10,
            12
          ],
          [
            0,
            0,
            1,
            5,
            1,
            1,
            1,
            1,
            1,
            1,
            2,
            0,
            0,
            0,
            0,
            0,
            0,
            /* 12-bit lossy after split */
            57,
            90,
            56,
            39,
            22,
            5,
            4,
            3,
            2,
            1,
            0,
            11,
            12,
            12
          ],
          [
            0,
            0,
            1,
            4,
            2,
            3,
            1,
            2,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            /* 12-bit lossless */
            5,
            4,
            6,
            3,
            7,
            2,
            8,
            1,
            9,
            0,
            10,
            11,
            12
          ],
          [
            0,
            0,
            1,
            4,
            3,
            1,
            1,
            1,
            1,
            1,
            2,
            0,
            0,
            0,
            0,
            0,
            0,
            /* 14-bit lossy */
            5,
            6,
            4,
            7,
            8,
            3,
            9,
            2,
            1,
            0,
            10,
            11,
            12,
            13,
            14
          ],
          [
            0,
            0,
            1,
            5,
            1,
            1,
            1,
            1,
            1,
            1,
            1,
            2,
            0,
            0,
            0,
            0,
            0,
            /* 14-bit lossy after split */
            8,
            92,
            75,
            58,
            41,
            7,
            6,
            5,
            4,
            3,
            2,
            1,
            0,
            13,
            14
          ],
          [
            0,
            0,
            1,
            4,
            2,
            2,
            3,
            1,
            2,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            /* 14-bit lossless */
            7,
            6,
            8,
            5,
            9,
            4,
            10,
            3,
            11,
            12,
            2,
            0,
            1,
            13,
            14
          ]
        ], v = a.t256[0], y = a.t257[0], x = a.t258[0], b = 0, w = 0, m = i.decode._make_decoder, A = i.decode._getbithuff, k = s[0].exifIFD.makerNote, E = k.t150 ? k.t150 : k.t140, T = 0, L = E[T++], P = E[T++];
        (L == 73 || P == 88) && (T += 2110), L == 70 && (b = 2), x == 14 && (b += 3);
        for (var R = [[0, 0], [0, 0]], B = a.isLE ? i._binLE : i._binBE, lt = 0; lt < 2; lt++) for (var W = 0; W < 2; W++)
          R[lt][W] = B.readShort(E, T), T += 2;
        var H = 1 << x & 32767, q = 0, Q = B.readShort(E, T);
        T += 2, Q > 1 && (q = Math.floor(H / (Q - 1))), L == 68 && P == 32 && q > 0 && (w = B.readShort(E, 562));
        var lt, st, J, et, ft, ot, mt = [0, 0], V = m(f[b]), vt = [c, 0, 0, 0];
        for (st = 0; st < y; st++)
          for (w && st == w && (V = m(f[b + 1])), J = 0; J < v; J++) {
            lt = A(l, vt, V[0], V), et = lt & 15, ft = lt >>> 4, ot = (A(l, vt, et - ft, 0) << 1) + 1 << ft >>> 1, ot & 1 << et - 1 || (ot -= (1 << et) - (ft == 0 ? 1 : 0)), J < 2 ? mt[J] = R[st & 1][J] += ot : mt[J & 1] += ot;
            var pt = Math.min(Math.max(mt[J & 1], 0), (1 << x) - 1), bt = (st * v + J) * x;
            i.decode._putsF(u, bt, pt << 16 - x);
          }
      }, i.decode._putsF = function(a, s, l) {
        l = l << 8 - (s & 7);
        var c = s >>> 3;
        a[c] |= l >>> 16, a[c + 1] |= l >>> 8, a[c + 2] |= l;
      }, i.decode._getbithuff = function(a, s, l, c) {
        var d = 0;
        i.decode._get_byte;
        var u, h = s[0], f = s[1], v = s[2], y = s[3];
        if (l == 0 || v < 0) return 0;
        for (; !y && v < l && (u = a[h++]) != -1 && !(y = d); )
          f = (f << 8) + u, v += 8;
        if (u = f << 32 - v >>> 32 - l, c ? (v -= c[u + 1] >>> 8, u = c[u + 1] & 255) : v -= l, v < 0) throw "e";
        return s[0] = h, s[1] = f, s[2] = v, s[3] = y, u;
      }, i.decode._make_decoder = function(a) {
        var s, l, c, d, u, h = [];
        for (s = 16; s != 0 && !a[s]; s--) ;
        var f = 17;
        for (h[0] = s, c = l = 1; l <= s; l++)
          for (d = 0; d < a[l]; d++, ++f)
            for (u = 0; u < 1 << s - l; u++)
              c <= 1 << s && (h[c++] = l << 8 | a[f]);
        return h;
      }, i.decode._decodeNewJPEG = function(a, s, l, c, d, u) {
        var h = a.t347, f = h ? h.length : 0, v = new Uint8Array(f + c);
        if (h) {
          for (var y = 216, x = 217, b = 0, w = 0; w < f - 1 && !(h[w] == 255 && h[w + 1] == x); w++)
            v[b++] = h[w];
          var m = s[l], A = s[l + 1];
          (m != 255 || A != y) && (v[b++] = m, v[b++] = A);
          for (var w = 2; w < c; w++) v[b++] = s[l + w];
        } else for (var w = 0; w < c; w++) v[w] = s[l + w];
        if (a.t262[0] == 32803 || a.t262[0] == 34892) {
          var k = a.t258[0], E = i.LosslessJpegDecode(v), T = E.length;
          if (k == 16)
            if (a.isLE) for (var w = 0; w < T; w++)
              d[u + (w << 1)] = E[w] & 255, d[u + (w << 1) + 1] = E[w] >>> 8;
            else for (var w = 0; w < T; w++)
              d[u + (w << 1)] = E[w] >>> 8, d[u + (w << 1) + 1] = E[w] & 255;
          else if (k == 14 || k == 12)
            for (var L = 16 - k, w = 0; w < T; w++) i.decode._putsF(d, w * k, E[w] << L);
          else throw new Error("unsupported bit depth " + k);
        } else {
          var P = new i.JpegDecoder();
          P.parse(v);
          for (var R = P.getData(P.width, P.height), w = 0; w < R.length; w++) d[u + w] = R[w];
        }
        a.t262[0] == 6 && (a.t262[0] = 2);
      }, i.decode._decodeOldJPEGInit = function(a, s, l, c) {
        var d = 216, u = 219, h = 196, f = 221, v = 192, y = 218, x = 0, b = 0, w, m, A = !1, k, E, T, L = a.t513, P = L ? L[0] : 0, R = a.t514, B = R ? R[0] : 0, W = a.t324 || a.t273 || L, H = a.t530, q = 0, Q = 0, lt = a.t277 ? a.t277[0] : 1, st = a.t515;
        if (W && (b = W[0], A = W.length > 1), !A) {
          if (s[l] == 255 && s[l + 1] == d) return { jpegOffset: l };
          if (L != null && (s[l + P] == 255 && s[l + P + 1] == d ? x = l + P : r("JPEGInterchangeFormat does not point to SOI"), R == null ? r("JPEGInterchangeFormatLength field is missing") : (P >= b || P + B <= b) && r("JPEGInterchangeFormatLength field value is invalid"), x != null))
            return { jpegOffset: x };
        }
        if (H != null && (q = H[0], Q = H[1]), L != null && R != null)
          if (B >= 2 && P + B <= b) {
            for (s[l + P + B - 2] == 255 && s[l + P + B - 1] == d ? w = new Uint8Array(B - 2) : w = new Uint8Array(B), k = 0; k < w.length; k++) w[k] = s[l + P + k];
            r("Incorrect JPEG interchange format: using JPEGInterchangeFormat offset to derive tables");
          } else r("JPEGInterchangeFormat+JPEGInterchangeFormatLength > offset to first strip or tile");
        if (w == null) {
          var J = 0, et = [];
          et[J++] = 255, et[J++] = d;
          var ft = a.t519;
          if (ft == null) throw new Error("JPEGQTables tag is missing");
          for (k = 0; k < ft.length; k++)
            for (et[J++] = 255, et[J++] = u, et[J++] = 0, et[J++] = 67, et[J++] = k, E = 0; E < 64; E++) et[J++] = s[l + ft[k] + E];
          for (T = 0; T < 2; T++) {
            var ot = a[T == 0 ? "t520" : "t521"];
            if (ot == null) throw new Error((T == 0 ? "JPEGDCTables" : "JPEGACTables") + " tag is missing");
            for (k = 0; k < ot.length; k++) {
              et[J++] = 255, et[J++] = h;
              var mt = 19;
              for (E = 0; E < 16; E++) mt += s[l + ot[k] + E];
              for (et[J++] = mt >>> 8, et[J++] = mt & 255, et[J++] = k | T << 4, E = 0; E < 16; E++) et[J++] = s[l + ot[k] + E];
              for (E = 0; E < mt; E++) et[J++] = s[l + ot[k] + 16 + E];
            }
          }
          if (et[J++] = 255, et[J++] = v, et[J++] = 0, et[J++] = 8 + 3 * lt, et[J++] = 8, et[J++] = a.height >>> 8 & 255, et[J++] = a.height & 255, et[J++] = a.width >>> 8 & 255, et[J++] = a.width & 255, et[J++] = lt, lt == 1)
            et[J++] = 1, et[J++] = 17, et[J++] = 0;
          else for (k = 0; k < 3; k++)
            et[J++] = k + 1, et[J++] = k != 0 ? 17 : (q & 15) << 4 | Q & 15, et[J++] = k;
          st != null && st[0] != 0 && (et[J++] = 255, et[J++] = f, et[J++] = 0, et[J++] = 4, et[J++] = st[0] >>> 8 & 255, et[J++] = st[0] & 255), w = new Uint8Array(et);
        }
        var V = -1;
        for (k = 0; k < w.length - 1; ) {
          if (w[k] == 255 && w[k + 1] == v) {
            V = k;
            break;
          }
          k++;
        }
        if (V == -1) {
          var vt = new Uint8Array(w.length + 10 + 3 * lt);
          vt.set(w);
          var pt = w.length;
          if (V = w.length, w = vt, w[pt++] = 255, w[pt++] = v, w[pt++] = 0, w[pt++] = 8 + 3 * lt, w[pt++] = 8, w[pt++] = a.height >>> 8 & 255, w[pt++] = a.height & 255, w[pt++] = a.width >>> 8 & 255, w[pt++] = a.width & 255, w[pt++] = lt, lt == 1)
            w[pt++] = 1, w[pt++] = 17, w[pt++] = 0;
          else for (k = 0; k < 3; k++)
            w[pt++] = k + 1, w[pt++] = k != 0 ? 17 : (q & 15) << 4 | Q & 15, w[pt++] = k;
        }
        if (s[b] == 255 && s[b + 1] == y) {
          var bt = s[b + 2] << 8 | s[b + 3];
          for (m = new Uint8Array(bt + 2), m[0] = s[b], m[1] = s[b + 1], m[2] = s[b + 2], m[3] = s[b + 3], k = 0; k < bt - 2; k++) m[k + 4] = s[b + k + 4];
        } else {
          m = new Uint8Array(8 + 2 * lt);
          var _t = 0;
          if (m[_t++] = 255, m[_t++] = y, m[_t++] = 0, m[_t++] = 6 + 2 * lt, m[_t++] = lt, lt == 1)
            m[_t++] = 1, m[_t++] = 0;
          else for (k = 0; k < 3; k++)
            m[_t++] = k + 1, m[_t++] = k << 4 | k;
          m[_t++] = 0, m[_t++] = 63, m[_t++] = 0;
        }
        return { jpegOffset: l, tables: w, sosMarker: m, sofPosition: V };
      }, i.decode._decodeOldJPEG = function(a, s, l, c, d, u) {
        var h, f, v, y, x, b = i.decode._decodeOldJPEGInit(a, s, l, c);
        if (b.jpegOffset != null)
          for (f = l + c - b.jpegOffset, y = new Uint8Array(f), h = 0; h < f; h++) y[h] = s[b.jpegOffset + h];
        else {
          for (v = b.tables.length, y = new Uint8Array(v + b.sosMarker.length + c + 2), y.set(b.tables), x = v, y[b.sofPosition + 5] = a.height >>> 8 & 255, y[b.sofPosition + 6] = a.height & 255, y[b.sofPosition + 7] = a.width >>> 8 & 255, y[b.sofPosition + 8] = a.width & 255, (s[l] != 255 || s[l + 1] != SOS) && (y.set(b.sosMarker, x), x += sosMarker.length), h = 0; h < c; h++) y[x++] = s[l + h];
          y[x++] = 255, y[x++] = EOI;
        }
        var w = new i.JpegDecoder();
        w.parse(y);
        for (var m = w.getData(w.width, w.height), h = 0; h < m.length; h++) d[u + h] = m[h];
        a.t262 && a.t262[0] == 6 && (a.t262[0] = 2);
      }, i.decode._decodePackBits = function(a, s, l, c, d) {
        for (var u = new Int8Array(a.buffer), h = new Int8Array(c.buffer), f = s + l; s < f; ) {
          var v = u[s];
          if (s++, v >= 0 && v < 128) for (var y = 0; y < v + 1; y++)
            h[d] = u[s], d++, s++;
          if (v >= -127 && v < 0) {
            for (var y = 0; y < -v + 1; y++)
              h[d] = u[s], d++;
            s++;
          }
        }
      }, i.decode._decodeThunder = function(a, s, l, c, d) {
        for (var u = [0, 1, 0, -1], h = [0, 1, 2, 3, 0, -3, -2, -1], f = s + l, v = d * 2, y = 0; s < f; ) {
          var x = a[s], b = x >>> 6, w = x & 63;
          if (s++, b == 3 && (y = w & 15, c[v >>> 1] |= y << 4 * (1 - v & 1), v++), b == 0) for (var m = 0; m < w; m++)
            c[v >>> 1] |= y << 4 * (1 - v & 1), v++;
          if (b == 2) for (var m = 0; m < 2; m++) {
            var A = w >>> 3 * (1 - m) & 7;
            A != 4 && (y += h[A], c[v >>> 1] |= y << 4 * (1 - v & 1), v++);
          }
          if (b == 1) for (var m = 0; m < 3; m++) {
            var A = w >>> 2 * (2 - m) & 3;
            A != 2 && (y += u[A], c[v >>> 1] |= y << 4 * (1 - v & 1), v++);
          }
        }
      }, i.decode._dmap = { 1: 0, "011": 1, "000011": 2, "0000011": 3, "010": -1, "000010": -2, "0000010": -3 }, i.decode._lens = function() {
        var a = function(v, y, x, b) {
          for (var w = 0; w < y.length; w++) v[y[w]] = x + w * b;
        }, s = "00110101,000111,0111,1000,1011,1100,1110,1111,10011,10100,00111,01000,001000,000011,110100,110101,101010,101011,0100111,0001100,0001000,0010111,0000011,0000100,0101000,0101011,0010011,0100100,0011000,00000010,00000011,00011010,00011011,00010010,00010011,00010100,00010101,00010110,00010111,00101000,00101001,00101010,00101011,00101100,00101101,00000100,00000101,00001010,00001011,01010010,01010011,01010100,01010101,00100100,00100101,01011000,01011001,01011010,01011011,01001010,01001011,00110010,00110011,00110100", l = "0000110111,010,11,10,011,0011,0010,00011,000101,000100,0000100,0000101,0000111,00000100,00000111,000011000,0000010111,0000011000,0000001000,00001100111,00001101000,00001101100,00000110111,00000101000,00000010111,00000011000,000011001010,000011001011,000011001100,000011001101,000001101000,000001101001,000001101010,000001101011,000011010010,000011010011,000011010100,000011010101,000011010110,000011010111,000001101100,000001101101,000011011010,000011011011,000001010100,000001010101,000001010110,000001010111,000001100100,000001100101,000001010010,000001010011,000000100100,000000110111,000000111000,000000100111,000000101000,000001011000,000001011001,000000101011,000000101100,000001011010,000001100110,000001100111", c = "11011,10010,010111,0110111,00110110,00110111,01100100,01100101,01101000,01100111,011001100,011001101,011010010,011010011,011010100,011010101,011010110,011010111,011011000,011011001,011011010,011011011,010011000,010011001,010011010,011000,010011011", d = "0000001111,000011001000,000011001001,000001011011,000000110011,000000110100,000000110101,0000001101100,0000001101101,0000001001010,0000001001011,0000001001100,0000001001101,0000001110010,0000001110011,0000001110100,0000001110101,0000001110110,0000001110111,0000001010010,0000001010011,0000001010100,0000001010101,0000001011010,0000001011011,0000001100100,0000001100101", u = "00000001000,00000001100,00000001101,000000010010,000000010011,000000010100,000000010101,000000010110,000000010111,000000011100,000000011101,000000011110,000000011111";
        s = s.split(","), l = l.split(","), c = c.split(","), d = d.split(","), u = u.split(",");
        var h = {}, f = {};
        return a(h, s, 0, 1), a(h, c, 64, 64), a(h, u, 1792, 64), a(f, l, 0, 1), a(f, d, 64, 64), a(f, u, 1792, 64), [h, f];
      }(), i.decode._decodeG4 = function(a, s, l, c, d, u, h) {
        for (var f = i.decode, v = s << 3, y = 0, x = "", b = [], w = [], m = 0; m < u; m++) w.push(0);
        w = f._makeDiff(w);
        for (var A = 0, k = 0, E = 0, T = 0, L = 0, P = 0, R = "", B = 0, W = Math.ceil(u / 8) * 8; v >>> 3 < s + l; ) {
          E = f._findDiff(w, A + (A == 0 ? 0 : 1), 1 - L), T = f._findDiff(w, E, L);
          var H = 0;
          if (h == 1 && (H = a[v >>> 3] >>> 7 - (v & 7) & 1), h == 2 && (H = a[v >>> 3] >>> (v & 7) & 1), v++, x += H, R == "H") {
            if (f._lens[L][x] != null) {
              var q = f._lens[L][x];
              x = "", y += q, q < 64 && (f._addNtimes(b, y, L), A += y, L = 1 - L, y = 0, B--, B == 0 && (R = ""));
            }
          } else
            x == "0001" && (x = "", f._addNtimes(b, T - A, L), A = T), x == "001" && (x = "", R = "H", B = 2), f._dmap[x] != null && (k = E + f._dmap[x], f._addNtimes(b, k - A, L), A = k, x = "", L = 1 - L);
          b.length == u && R == "" && (f._writeBits(b, c, d * 8 + P * W), L = 0, P++, A = 0, w = f._makeDiff(b), b = []);
        }
      }, i.decode._findDiff = function(a, s, l) {
        for (var c = 0; c < a.length; c += 2) if (a[c] >= s && a[c + 1] == l) return a[c];
      }, i.decode._makeDiff = function(a) {
        var s = [];
        a[0] == 1 && s.push(0, 1);
        for (var l = 1; l < a.length; l++) a[l - 1] != a[l] && s.push(l, a[l]);
        return s.push(a.length, 0, a.length, 1), s;
      }, i.decode._decodeG3 = function(a, s, l, c, d, u, h) {
        for (var f = i.decode, v = s << 3, y = 0, x = "", b = [], w = [], m = 0; m < u; m++) b.push(0);
        for (var A = 0, k = 0, E = 0, T = 0, L = 0, P = -1, R = "", B = 0, W = !1, H = Math.ceil(u / 8) * 8; v >>> 3 < s + l; ) {
          E = f._findDiff(w, A + (A == 0 ? 0 : 1), 1 - L), T = f._findDiff(w, E, L);
          var q = 0;
          if (h == 1 && (q = a[v >>> 3] >>> 7 - (v & 7) & 1), h == 2 && (q = a[v >>> 3] >>> (v & 7) & 1), v++, x += q, W) {
            if (f._lens[L][x] != null) {
              var Q = f._lens[L][x];
              x = "", y += Q, Q < 64 && (f._addNtimes(b, y, L), L = 1 - L, y = 0);
            }
          } else if (R == "H") {
            if (f._lens[L][x] != null) {
              var Q = f._lens[L][x];
              x = "", y += Q, Q < 64 && (f._addNtimes(b, y, L), A += y, L = 1 - L, y = 0, B--, B == 0 && (R = ""));
            }
          } else
            x == "0001" && (x = "", f._addNtimes(b, T - A, L), A = T), x == "001" && (x = "", R = "H", B = 2), f._dmap[x] != null && (k = E + f._dmap[x], f._addNtimes(b, k - A, L), A = k, x = "", L = 1 - L);
          x.endsWith("000000000001") && (P >= 0 && f._writeBits(b, c, d * 8 + P * H), h == 1 && (W = (a[v >>> 3] >>> 7 - (v & 7) & 1) == 1), h == 2 && (W = (a[v >>> 3] >>> (v & 7) & 1) == 1), v++, f._decodeG3.allow2D == null && (f._decodeG3.allow2D = W), f._decodeG3.allow2D || (W = !0, v--), x = "", L = 0, P++, A = 0, w = f._makeDiff(b), b = []);
        }
        b.length == u && f._writeBits(b, c, d * 8 + P * H);
      }, i.decode._addNtimes = function(a, s, l) {
        for (var c = 0; c < s; c++) a.push(l);
      }, i.decode._writeBits = function(a, s, l) {
        for (var c = 0; c < a.length; c++) s[l + c >>> 3] |= a[c] << 7 - (l + c & 7);
      }, i.decode._decodeLZW = function(a, s, l, c) {
        if (i.decode._lzwTab == null) {
          for (var d = new Uint32Array(65535), u = new Uint16Array(65535), x = new Uint8Array(2e6), h = 0; h < 256; h++)
            x[h << 2] = h, d[h] = h << 2, u[h] = 1;
          i.decode._lzwTab = [d, u, x];
        }
        for (var f = i.decode._copyData, v = i.decode._lzwTab[0], y = i.decode._lzwTab[1], x = i.decode._lzwTab[2], b = 258, w = 1032, m = 9, A = s << 3, k = 256, E = 257, T = 0, L = 0, P = 0; T = a[A >>> 3] << 16 | a[A + 8 >>> 3] << 8 | a[A + 16 >>> 3], L = T >> 24 - (A & 7) - m & (1 << m) - 1, A += m, L != E; ) {
          if (L == k) {
            if (m = 9, b = 258, w = 1032, T = a[A >>> 3] << 16 | a[A + 8 >>> 3] << 8 | a[A + 16 >>> 3], L = T >> 24 - (A & 7) - m & (1 << m) - 1, A += m, L == E) break;
            l[c] = L, c++;
          } else if (L < b) {
            var R = v[L], B = y[L];
            if (f(x, R, l, c, B), c += B, P >= b)
              v[b] = w, x[v[b]] = R[0], y[b] = 1, w = w + 1 + 3 & -4, b++;
            else {
              v[b] = w;
              var W = v[P], H = y[P];
              f(x, W, x, w, H), x[w + H] = x[R], H++, y[b] = H, b++, w = w + H + 3 & -4;
            }
            b + 1 == 1 << m && m++;
          } else {
            if (P >= b)
              v[b] = w, y[b] = 0, b++;
            else {
              v[b] = w;
              var W = v[P], H = y[P];
              f(x, W, x, w, H), x[w + H] = x[w], H++, y[b] = H, b++, f(x, w, l, c, H), c += H, w = w + H + 3 & -4;
            }
            b + 1 == 1 << m && m++;
          }
          P = L;
        }
      }, i.decode._copyData = function(a, s, l, c, d) {
        for (var u = 0; u < d; u += 4)
          l[c + u] = a[s + u], l[c + u + 1] = a[s + u + 1], l[c + u + 2] = a[s + u + 2], l[c + u + 3] = a[s + u + 3];
      }, i.tags = {}, i.ttypes = { 256: 3, 257: 3, 258: 3, 259: 3, 262: 3, 273: 4, 274: 3, 277: 3, 278: 4, 279: 4, 282: 5, 283: 5, 284: 3, 286: 5, 287: 5, 296: 3, 305: 2, 306: 2, 338: 3, 513: 4, 514: 4, 34665: 4 }, i._readIFD = function(a, s, l, c, d, u) {
        var h = a.readUshort(s, l);
        l += 2;
        var f = {};
        c.push(f), u && r("   ".repeat(d), c.length - 1, ">>>----------------");
        for (var v = 0; v < h; v++) {
          var y = a.readUshort(s, l);
          l += 2;
          var x = a.readUshort(s, l);
          l += 2;
          var b = a.readUint(s, l);
          l += 4;
          var w = a.readUint(s, l);
          l += 4;
          var m = [];
          if ((x == 1 || x == 7) && (m = new Uint8Array(s.buffer, b < 5 ? l - 4 : w, b)), x == 2) {
            var A = b < 5 ? l - 4 : w, k = s[A];
            k < 128 ? m.push(a.readASCII(s, A, b - 1)) : m = new Uint8Array(s.buffer, A, b - 1);
          }
          if (x == 3)
            for (var E = 0; E < b; E++) m.push(a.readUshort(s, (b < 3 ? l - 4 : w) + 2 * E));
          if (x == 4)
            for (var E = 0; E < b; E++) m.push(a.readUint(s, (b < 2 ? l - 4 : w) + 4 * E));
          if (x == 5)
            for (var E = 0; E < b; E++) m.push(a.readUint(s, w + E * 8) / a.readUint(s, w + E * 8 + 4));
          if (x == 8)
            for (var E = 0; E < b; E++) m.push(a.readShort(s, (b < 3 ? l - 4 : w) + 2 * E));
          if (x == 9)
            for (var E = 0; E < b; E++) m.push(a.readInt(s, (b < 2 ? l - 4 : w) + 4 * E));
          if (x == 10)
            for (var E = 0; E < b; E++) m.push(a.readInt(s, w + E * 8) / a.readInt(s, w + E * 8 + 4));
          if (x == 11)
            for (var E = 0; E < b; E++) m.push(a.readFloat(s, w + E * 4));
          if (x == 12)
            for (var E = 0; E < b; E++) m.push(a.readDouble(s, w + E * 8));
          if (f["t" + y] = m, b != 0 && m.length == 0 && r("unknown TIFF tag type: ", x, "num:", b), u && r("   ".repeat(d), y, x, i.tags[y], m), !(y == 330 && f.t272 && f.t272[0] == "DSLR-A100")) {
            if (y == 330 || y == 34665 || y == 50740 && a.readUshort(s, a.readUint(m, 0)) < 300) {
              for (var T = y == 50740 ? [a.readUint(m, 0)] : m, L = [], E = 0; E < T.length; E++) i._readIFD(a, s, T[E], L, d + 1, u);
              y == 330 && (f.subIFD = L), y == 34665 && (f.exifIFD = L[0]), y == 50740 && (f.dngPrvt = L[0]);
            }
          }
          if (y == 37500) {
            var P = m;
            if (a.readASCII(P, 0, 5) == "Nikon") f.makerNote = i.decode(P.slice(10).buffer)[0];
            else if (a.readUshort(s, w) < 300) {
              var R = [];
              i._readIFD(a, s, w, R, d + 1, u), f.makerNote = R[0];
            }
          }
        }
        return u && r("   ".repeat(d), "<<<---------------"), l;
      }, i._writeIFD = function(a, s, l, c) {
        var d = Object.keys(c);
        a.writeUshort(s, l, d.length), l += 2;
        for (var u = l + d.length * 12 + 4, h = 0; h < d.length; h++) {
          var f = d[h], v = parseInt(f.slice(1)), y = i.ttypes[v];
          if (y == null) throw new Error("unknown type of tag: " + v);
          var x = c[f];
          y == 2 && (x = x[0] + "\0");
          var b = x.length;
          a.writeUshort(s, l, v), l += 2, a.writeUshort(s, l, y), l += 2, a.writeUint(s, l, b), l += 4;
          var w = [-1, 1, 1, 2, 4, 8, 0, 0, 0, 0, 0, 0, 8][y] * b, m = l;
          if (w > 4 && (a.writeUint(s, l, u), m = u), y == 2 && a.writeASCII(s, m, x), y == 3)
            for (var A = 0; A < b; A++) a.writeUshort(s, m + 2 * A, x[A]);
          if (y == 4)
            for (var A = 0; A < b; A++) a.writeUint(s, m + 4 * A, x[A]);
          if (y == 5)
            for (var A = 0; A < b; A++)
              a.writeUint(s, m + 8 * A, Math.round(x[A] * 1e4)), a.writeUint(s, m + 8 * A + 4, 1e4);
          if (y == 12)
            for (var A = 0; A < b; A++) a.writeDouble(s, m + 8 * A, x[A]);
          w > 4 && (w += w & 1, u += w), l += 4;
        }
        return [l, u];
      }, i.toRGBA8 = function(a) {
        var s = a.width, l = a.height, c = s * l, d = c * 4, u = a.data, h = new Uint8Array(c * 4), f = a.t262 ? a.t262[0] : 2, v = a.t258 ? Math.min(32, a.t258[0]) : 1;
        if (f == 0)
          for (var y = Math.ceil(v * s / 8), x = 0; x < l; x++) {
            var b = x * y, w = x * s;
            if (v == 1) for (var m = 0; m < s; m++) {
              var A = w + m << 2, k = u[b + (m >> 3)] >> 7 - (m & 7) & 1;
              h[A] = h[A + 1] = h[A + 2] = (1 - k) * 255, h[A + 3] = 255;
            }
            if (v == 4) for (var m = 0; m < s; m++) {
              var A = w + m << 2, k = u[b + (m >> 1)] >> 4 - 4 * (m & 1) & 15;
              h[A] = h[A + 1] = h[A + 2] = (15 - k) * 17, h[A + 3] = 255;
            }
            if (v == 8) for (var m = 0; m < s; m++) {
              var A = w + m << 2, k = u[b + m];
              h[A] = h[A + 1] = h[A + 2] = 255 - k, h[A + 3] = 255;
            }
          }
        else if (f == 1)
          for (var y = Math.ceil(v * s / 8), x = 0; x < l; x++) {
            var b = x * y, w = x * s;
            if (v == 1) for (var m = 0; m < s; m++) {
              var A = w + m << 2, k = u[b + (m >> 3)] >> 7 - (m & 7) & 1;
              h[A] = h[A + 1] = h[A + 2] = k * 255, h[A + 3] = 255;
            }
            if (v == 2) for (var m = 0; m < s; m++) {
              var A = w + m << 2, k = u[b + (m >> 2)] >> 6 - 2 * (m & 3) & 3;
              h[A] = h[A + 1] = h[A + 2] = k * 85, h[A + 3] = 255;
            }
            if (v == 8) for (var m = 0; m < s; m++) {
              var A = w + m << 2, k = u[b + m];
              h[A] = h[A + 1] = h[A + 2] = k, h[A + 3] = 255;
            }
            if (v == 16) for (var m = 0; m < s; m++) {
              var A = w + m << 2, k = u[b + (2 * m + 1)];
              h[A] = h[A + 1] = h[A + 2] = Math.min(255, k), h[A + 3] = 255;
            }
          }
        else if (f == 2) {
          var E = a.t258 ? a.t258.length : 3;
          if (v == 8) {
            if (E == 4) for (var m = 0; m < d; m++) h[m] = u[m];
            if (E == 3) for (var m = 0; m < c; m++) {
              var A = m << 2, T = m * 3;
              h[A] = u[T], h[A + 1] = u[T + 1], h[A + 2] = u[T + 2], h[A + 3] = 255;
            }
          } else {
            if (E == 4) for (var m = 0; m < c; m++) {
              var A = m << 2, T = m * 8 + 1;
              h[A] = u[T], h[A + 1] = u[T + 2], h[A + 2] = u[T + 4], h[A + 3] = u[T + 6];
            }
            if (E == 3) for (var m = 0; m < c; m++) {
              var A = m << 2, T = m * 6 + 1;
              h[A] = u[T], h[A + 1] = u[T + 2], h[A + 2] = u[T + 4], h[A + 3] = 255;
            }
          }
        } else if (f == 3)
          for (var L = a.t320, m = 0; m < c; m++) {
            var A = m << 2, P = u[m];
            h[A] = L[P] >> 8, h[A + 1] = L[256 + P] >> 8, h[A + 2] = L[512 + P] >> 8, h[A + 3] = 255;
          }
        else if (f == 5)
          for (var E = a.t258 ? a.t258.length : 4, R = E > 4 ? 1 : 0, m = 0; m < c; m++) {
            var A = m << 2, B = m * E, W = 255 - u[B], H = 255 - u[B + 1], q = 255 - u[B + 2], Q = (255 - u[B + 3]) * (1 / 255);
            h[A] = ~~(W * Q + 0.5), h[A + 1] = ~~(H * Q + 0.5), h[A + 2] = ~~(q * Q + 0.5), h[A + 3] = 255 * (1 - R) + u[B + 4] * R;
          }
        else r("Unknown Photometric interpretation: " + f);
        return h;
      }, i.replaceIMG = function(a) {
        a == null && (a = document.getElementsByTagName("img"));
        for (var s = ["tif", "tiff", "dng", "cr2", "nef"], l = 0; l < a.length; l++) {
          var c = a[l], d = c.getAttribute("src");
          if (d != null) {
            var u = d.split(".").pop().toLowerCase();
            if (s.indexOf(u) != -1) {
              var h = new XMLHttpRequest();
              i._xhrs.push(h), i._imgs.push(c), h.open("GET", d), h.responseType = "arraybuffer", h.onload = i._imgLoaded, h.send();
            }
          }
        }
      }, i._xhrs = [], i._imgs = [], i._imgLoaded = function(a) {
        var s = a.target.response, l = i.decode(s), c = l, d = 0, u = c[0];
        l[0].subIFD && (c = c.concat(l[0].subIFD));
        for (var h = 0; h < c.length; h++) {
          var w = c[h];
          if (!(w.t258 == null || w.t258.length < 3)) {
            var f = w.t256 * w.t257;
            f > d && (d = f, u = w);
          }
        }
        i.decodeImage(s, u, l);
        var v = i.toRGBA8(u), y = u.width, x = u.height, b = i._xhrs.indexOf(a.target), w = i._imgs[b];
        i._xhrs.splice(b, 1), i._imgs.splice(b, 1);
        var m = document.createElement("canvas");
        m.width = y, m.height = x;
        for (var A = m.getContext("2d"), k = A.createImageData(y, x), h = 0; h < v.length; h++) k.data[h] = v[h];
        A.putImageData(k, 0, 0), w.setAttribute("src", m.toDataURL());
      }, i._binBE = {
        nextZero: function(a, s) {
          for (; a[s] != 0; ) s++;
          return s;
        },
        readUshort: function(a, s) {
          return a[s] << 8 | a[s + 1];
        },
        readShort: function(a, s) {
          var l = i._binBE.ui8;
          return l[0] = a[s + 1], l[1] = a[s + 0], i._binBE.i16[0];
        },
        readInt: function(a, s) {
          var l = i._binBE.ui8;
          return l[0] = a[s + 3], l[1] = a[s + 2], l[2] = a[s + 1], l[3] = a[s + 0], i._binBE.i32[0];
        },
        readUint: function(a, s) {
          var l = i._binBE.ui8;
          return l[0] = a[s + 3], l[1] = a[s + 2], l[2] = a[s + 1], l[3] = a[s + 0], i._binBE.ui32[0];
        },
        readASCII: function(a, s, l) {
          for (var c = "", d = 0; d < l; d++) c += String.fromCharCode(a[s + d]);
          return c;
        },
        readFloat: function(a, s) {
          for (var l = i._binBE.ui8, c = 0; c < 4; c++) l[c] = a[s + 3 - c];
          return i._binBE.fl32[0];
        },
        readDouble: function(a, s) {
          for (var l = i._binBE.ui8, c = 0; c < 8; c++) l[c] = a[s + 7 - c];
          return i._binBE.fl64[0];
        },
        writeUshort: function(a, s, l) {
          a[s] = l >> 8 & 255, a[s + 1] = l & 255;
        },
        writeUint: function(a, s, l) {
          a[s] = l >> 24 & 255, a[s + 1] = l >> 16 & 255, a[s + 2] = l >> 8 & 255, a[s + 3] = l >> 0 & 255;
        },
        writeASCII: function(a, s, l) {
          for (var c = 0; c < l.length; c++) a[s + c] = l.charCodeAt(c);
        },
        writeDouble: function(a, s, l) {
          i._binBE.fl64[0] = l;
          for (var c = 0; c < 8; c++) a[s + c] = i._binBE.ui8[7 - c];
        }
      }, i._binBE.ui8 = new Uint8Array(8), i._binBE.i16 = new Int16Array(i._binBE.ui8.buffer), i._binBE.i32 = new Int32Array(i._binBE.ui8.buffer), i._binBE.ui32 = new Uint32Array(i._binBE.ui8.buffer), i._binBE.fl32 = new Float32Array(i._binBE.ui8.buffer), i._binBE.fl64 = new Float64Array(i._binBE.ui8.buffer), i._binLE = {
        nextZero: i._binBE.nextZero,
        readUshort: function(a, s) {
          return a[s + 1] << 8 | a[s];
        },
        readShort: function(a, s) {
          var l = i._binBE.ui8;
          return l[0] = a[s + 0], l[1] = a[s + 1], i._binBE.i16[0];
        },
        readInt: function(a, s) {
          var l = i._binBE.ui8;
          return l[0] = a[s + 0], l[1] = a[s + 1], l[2] = a[s + 2], l[3] = a[s + 3], i._binBE.i32[0];
        },
        readUint: function(a, s) {
          var l = i._binBE.ui8;
          return l[0] = a[s + 0], l[1] = a[s + 1], l[2] = a[s + 2], l[3] = a[s + 3], i._binBE.ui32[0];
        },
        readASCII: i._binBE.readASCII,
        readFloat: function(a, s) {
          for (var l = i._binBE.ui8, c = 0; c < 4; c++) l[c] = a[s + c];
          return i._binBE.fl32[0];
        },
        readDouble: function(a, s) {
          for (var l = i._binBE.ui8, c = 0; c < 8; c++) l[c] = a[s + c];
          return i._binBE.fl64[0];
        }
      }, i._copyTile = function(a, s, l, c, d, u, h, f) {
        for (var v = Math.min(s, d - h), y = Math.min(l, u - f), x = 0; x < y; x++)
          for (var b = (f + x) * d + h, w = x * s, m = 0; m < v; m++) c[b + m] = a[w + m];
      }, i.LosslessJpegDecode = function() {
        function a(d) {
          this.w = d, this.N = 0, this._ = 0, this.G = 0;
        }
        a.prototype = { t: function(d) {
          this.N = Math.max(0, Math.min(this.w.length, d));
        }, i: function() {
          return this.w[this.N++];
        }, l: function() {
          var d = this.N;
          return this.N += 2, this.w[d] << 8 | this.w[d + 1];
        }, J: function() {
          return this._ == 0 && (this.G = this.w[this.N], this.N += 1 + (this.G + 1 >>> 8), this._ = 8), this.G >>> --this._ & 1;
        }, Z: function(d) {
          var u = this._, h = this.G, f = Math.min(u, d);
          d -= f, u -= f;
          for (var v = h >>> u & (1 << f) - 1; d > 0; )
            h = this.w[this.N], this.N += 1 + (h + 1 >>> 8), f = Math.min(8, d), d -= f, u = 8 - f, v <<= f, v |= h >>> u & (1 << f) - 1;
          return this._ = u, this.G = h, v;
        } };
        var s = {};
        s.X = function() {
          return [0, 0, -1];
        }, s.s = function(d, u, h) {
          d[s.Y(d, 0, h) + 2] = u;
        }, s.Y = function(d, u, h) {
          if (d[u + 2] != -1) return 0;
          if (h == 0) return u;
          for (var f = 0; f < 2; f++) {
            d[u + f] == 0 && (d[u + f] = d.length, d.push(0), d.push(0), d.push(-1));
            var v = s.Y(d, d[u + f], h - 1);
            if (v != 0) return v;
          }
          return 0;
        }, s.B = function(d, u) {
          for (var h = 0, f = 0, v = 0, y = u._, x = u.G, b = u.N; ; )
            if (y == 0 && (x = u.w[b], b += 1 + (x + 1 >>> 8), y = 8), v = x >>> --y & 1, h = d[h + v], f = d[h + 2], f != -1)
              return u._ = y, u.G = x, u.N = b, f;
          return -1;
        };
        function l(d) {
          this.z = new a(d), this.D(this.z);
        }
        l.prototype = { $: function(d, u) {
          this.Q = d.i(), this.F = d.l(), this.o = d.l();
          var h = this.O = d.i();
          this.L = [];
          for (var f = 0; f < h; f++) {
            var v = d.i();
            d.i(), d.i(), this.L[v] = f;
          }
          d.t(d.N + u - (6 + h * 3));
        }, e: function() {
          var d = 0, u = this.z.i();
          this.H == null && (this.H = {});
          for (var h = this.H[u] = s.X(), f = [], v = 0; v < 16; v++)
            f[v] = this.z.i(), d += f[v];
          for (var v = 0; v < 16; v++) for (var y = 0; y < f[v]; y++) s.s(h, this.z.i(), v + 1);
          return d + 17;
        }, W: function(d) {
          for (; d > 0; ) d -= this.e();
        }, p: function(d, u) {
          var h = d.i();
          this.U || (this.U = []);
          for (var f = 0; f < h; f++) {
            var v = d.i(), y = d.i();
            this.U[this.L[v]] = this.H[y >>> 4];
          }
          this.g = d.i(), d.t(d.N + u - (2 + h * 2));
        }, D: function(d) {
          var u = !1, h = d.l();
          if (h === l.q)
            do {
              var h = d.l(), f = d.l() - 2;
              switch (h) {
                case l.m:
                  this.$(d, f);
                  break;
                case l.K:
                  this.W(f);
                  break;
                case l.V:
                  this.p(d, f), u = !0;
                  break;
                default:
                  d.t(d.N + f);
                  break;
              }
            } while (!u);
        }, I: function(d, u) {
          var h = s.B(u, d);
          if (h == 16) return -32768;
          var f = d.Z(h);
          return f & 1 << h - 1 || (f -= (1 << h) - 1), f;
        }, B: function(d, u) {
          for (var h = this.z, f = this.O, v = this.F, y = this.I, x = this.g, b = this.o * f, w = this.U, m = 0; m < f; m++)
            d[m] = y(h, w[m]) + (1 << this.Q - 1);
          for (var A = f; A < b; A += f)
            for (var m = 0; m < f; m++) d[A + m] = y(h, w[m]) + d[A + m - f];
          for (var k = u, E = 1; E < v; E++) {
            for (var m = 0; m < f; m++)
              d[k + m] = y(h, w[m]) + d[k + m - u];
            for (var A = f; A < b; A += f)
              for (var m = 0; m < f; m++) {
                var T = k + A + m, L = d[T - f];
                x == 6 && (L = d[T - u] + (L - d[T - f - u] >>> 1)), d[T] = L + y(h, w[m]);
              }
            k += u;
          }
        } }, l.m = 65475, l.K = 65476, l.q = 65496, l.V = 65498;
        function c(d) {
          var u = new l(d), h = u.Q > 8 ? Uint16Array : Uint8Array, f = new h(u.o * u.F * u.O), v = u.o * u.O;
          return u.B(f, v), f;
        }
        return c;
      }();
    })(e, n);
  })();
})(gs);
var eu = gs.exports;
const ni = /* @__PURE__ */ Wo(eu);
class ws {
  constructor(e) {
    this.presentation = e;
  }
  cache = /* @__PURE__ */ new Map();
  tints = /* @__PURE__ */ new Map();
  tintQueue = Promise.resolve();
  getUrl(e) {
    const n = this.cache.get(e);
    if (n)
      return n;
    const r = this.presentation.media[e];
    if (!r)
      return "";
    const { contentType: i, data: o } = r.preview ?? r;
    let a = "";
    const s = !r.preview && ru(e, i) ? iu(o) : void 0;
    if (s)
      a = s;
    else if (typeof URL < "u" && typeof URL.createObjectURL == "function") {
      const l = o.buffer instanceof ArrayBuffer ? new Uint8Array(o.buffer, o.byteOffset, o.byteLength) : new Uint8Array(o);
      a = URL.createObjectURL(new Blob([l], { type: i }));
    } else
      a = `data:${i};base64,${ou(o)}`;
    return this.cache.set(e, a), a;
  }
  getTintedPicture(e, n) {
    let r = this.tints.get(e);
    r || this.tints.set(e, r = /* @__PURE__ */ new Map());
    const i = JSON.stringify([n.color, n.alpha]), o = r.get(i);
    if (o) return o.result;
    const a = {
      result: this.tintQueue.then(async () => {
        if (this.tints.get(e) !== r || typeof URL.createObjectURL != "function") return;
        const s = this.getUrl(e);
        if (!s) return;
        const l = await nu(s, n);
        return !l || this.tints.get(e) !== r ? void 0 : { url: a.url = URL.createObjectURL(l.blob), width: l.width, height: l.height };
      }).catch(() => {
      })
    };
    return this.tintQueue = a.result.then(() => {
    }), r.set(i, a), a.result;
  }
  evict(e) {
    const n = this.cache.get(e), r = this.tints.get(e);
    if (this.cache.delete(e), this.tints.delete(e), !(typeof URL > "u" || typeof URL.revokeObjectURL != "function") && (n?.startsWith("blob:") && URL.revokeObjectURL(n), r))
      for (const i of r.values())
        i.url && URL.revokeObjectURL(i.url);
  }
  destroy() {
    for (const e of this.cache.keys()) this.evict(e);
    for (const e of this.tints.keys()) this.evict(e);
  }
}
async function nu(t, e) {
  const n = document.createElement("img");
  n.src = t, await n.decode();
  const { naturalWidth: r, naturalHeight: i } = n;
  if (!r || !i) return;
  const o = Math.min(1, 8192 / Math.max(r, i), Math.sqrt(8388608 / (r * i))), a = document.createElement("canvas");
  a.width = Math.max(1, Math.floor(r * o)), a.height = Math.max(1, Math.floor(i * o));
  try {
    const s = a.getContext("2d");
    if (!s) return;
    s.drawImage(n, 0, 0, a.width, a.height), s.globalCompositeOperation = "source-atop", s.globalAlpha = e.alpha, s.fillStyle = e.color, s.fillRect(0, 0, a.width, a.height);
    const l = await new Promise((c) => a.toBlob(c));
    if (l) return { blob: l, width: r, height: i };
  } finally {
    a.width = a.height = 0;
  }
}
function ru(t, e) {
  return /\.tiff?$/i.test(t) || /^image\/tiff?$/i.test(e);
}
function iu(t) {
  if (!(typeof document > "u"))
    try {
      const e = au(t), n = ni.decode(e);
      if (!n.length)
        return;
      for (const d of n)
        if (ni.decodeImage(e, d, n), Number(d.width) > 0 && Number(d.height) > 0 && d.data instanceof Uint8Array) break;
      const r = n.find((d) => Number(d.width) > 0 && Number(d.height) > 0 && d.data instanceof Uint8Array) ?? n.find((d) => Number(d.width) > 0 && Number(d.height) > 0) ?? n[0], i = Number(r.width), o = Number(r.height);
      if (!Number.isFinite(i) || !Number.isFinite(o) || i <= 0 || o <= 0)
        return;
      const a = ni.toRGBA8(r), s = document.createElement("canvas");
      s.width = i, s.height = o;
      const l = s.getContext("2d");
      if (!l)
        return;
      const c = l.createImageData(i, o);
      return c.data.set(a), l.putImageData(c, 0, 0), s.toDataURL("image/png");
    } catch {
      return;
    }
}
function au(t) {
  if (t.byteOffset === 0 && t.byteLength === t.buffer.byteLength && t.buffer instanceof ArrayBuffer)
    return t.buffer;
  const e = new Uint8Array(t.byteLength);
  return e.set(t), e.buffer;
}
function ou(t) {
  const e = t.toBase64;
  if (e) return e.call(t);
  if (typeof Buffer < "u")
    return Buffer.from(t.buffer, t.byteOffset, t.byteLength).toString("base64");
  const n = [];
  for (let r = 0; r < t.length; r += 32768)
    n.push(Reflect.apply(String.fromCharCode, null, t.subarray(r, r + 32768)));
  return btoa(n.join(""));
}
const su = 8 * 1024 * 1024, lu = 5e3;
let ri;
async function cu() {
  const { default: t } = await import("./metafile-asset-CvTQsvvi.js"), e = t, n = await fetch(typeof e == "function" ? e() : e);
  if (!n.ok) throw new Error("Could not load the metafile decoder.");
  const r = await n.arrayBuffer();
  return WebAssembly.compile(n.headers.get("content-type")?.split(";", 1)[0] === "application/wasm+gzip" ? hc(new Uint8Array(r)) : r);
}
function Ka(t, e) {
  const n = new WebAssembly.Instance(t).exports, r = n.reserve_input(e.byteLength);
  if (!r) return;
  new Uint8Array(n.memory.buffer, r, e.byteLength).set(new Uint8Array(e));
  const i = n.render_svg();
  if (i) return n.memory.buffer.slice(i, i + n.output_size());
}
function du(t) {
  self.onmessage = ({ data: e }) => {
    let n;
    try {
      n = t(e.module, e.source);
    } catch {
    }
    self.postMessage(n, { transfer: n ? [n] : [] });
  };
}
function uu(t) {
  let e, n, r = !1;
  const i = () => {
    r = !0, e?.terminate(), e = void 0, n && URL.revokeObjectURL(n), n = void 0;
  };
  return {
    destroy: i,
    async render(o) {
      if (!(r || t?.aborted || o.byteLength > su))
        try {
          ri ??= cu().catch((c) => {
            throw ri = void 0, c;
          });
          const a = await ri;
          if (r || t?.aborted) return;
          const s = Uint8Array.from(o).buffer;
          if (typeof Worker > "u") {
            const c = Ka(a, s);
            return c ? new Uint8Array(c) : void 0;
          }
          e || (n = URL.createObjectURL(new Blob([`(${du.toString()})(${Ka.toString()});`], { type: "text/javascript" })), e = new Worker(n));
          const l = e;
          return await new Promise((c) => {
            const d = (f) => {
              clearTimeout(h), t?.removeEventListener("abort", u), l.onmessage = l.onerror = l.onmessageerror = null, c(f ? new Uint8Array(f) : void 0);
            }, u = () => {
              i(), d();
            }, h = setTimeout(u, lu);
            t?.addEventListener("abort", u, { once: !0 }), l.onmessage = ({ data: f }) => d(f instanceof ArrayBuffer ? f : void 0), l.onerror = (f) => {
              f.preventDefault(), u();
            }, l.onmessageerror = u;
            try {
              l.postMessage({ module: a, source: s }, [s]);
            } catch {
              u();
            }
          });
        } catch {
          i();
          return;
        }
    }
  };
}
function Tt(t) {
  return t == null ? [] : Array.isArray(t) ? t : [t];
}
function ee(t, e, n) {
  return Math.min(Math.max(t, e), n);
}
function Qa(t) {
  const e = t.replace(/\\/g, "/").split("/"), n = [];
  for (const r of e)
    if (!(!r || r === ".")) {
      if (r === "..") {
        n.pop();
        continue;
      }
      n.push(r);
    }
  return n.join("/");
}
function hu(t, e) {
  if (e.startsWith("/"))
    return Qa(e.slice(1));
  const n = t.split("/").slice(0, -1).join("/");
  return Qa(`${n}/${e}`);
}
function At(t, e = 0) {
  if (typeof t == "number")
    return Number.isFinite(t) ? t : e;
  if (typeof t == "string" && t.trim().length > 0) {
    const n = Number(t);
    return Number.isFinite(n) ? n : e;
  }
  return e;
}
function de(t) {
  return t == null || typeof t != "object" ? t : typeof structuredClone == "function" ? structuredClone(t) : JSON.parse(JSON.stringify(t));
}
const fu = 9525, pu = 6e4;
function Bt(t) {
  return t / fu;
}
function zn(t) {
  return t / pu;
}
async function gu(t, e) {
  if (t.length < 12 || e.aborted) return;
  const n = new DataView(t.buffer, t.byteOffset, t.byteLength);
  if ([65536, 1330926671, 1953658213].includes(n.getUint32(0))) return t;
  if (t.length < 96 || n.getUint16(34, !0) !== 20556) return;
  const r = n.getUint32(8, !0), i = n.getUint32(12, !0), o = t.length - n.getUint32(4, !0);
  if (n.getUint32(0, !0) !== t.length || o >= t.length || o < 96 || ![65536, 131073, 131074].includes(r) || n.getUint16(32, !0) & 514 || i & 128) return;
  let a = 80;
  for (let c = 0; c < 4; c++) {
    if (a + 4 > o) return;
    a += 4 + n.getUint16(a + 2, !0);
  }
  if (a > o || r !== 65536 && (a + 4 > o || n.getUint16(a + 2, !0))) return;
  const s = t.subarray(o), l = !!(i & 268435456);
  if (i & 4) {
    const { decompressMtxFont: c } = await import("./embedded-font-worker-BJs9_fZO.js");
    return c(s, l, e);
  }
  return l ? s.map((c) => c ^ 80) : s;
}
const Ss = /* @__PURE__ */ new WeakMap();
let mu = 0;
function or(t) {
  return t ? Ss.get(t) : void 0;
}
function yu(t, e, n, r) {
  if (!e.length) return;
  const i = r && e.some((c) => c.faces.length) ? kc(n, r) : void 0, o = new Set(e.map((c) => c.family)), a = /* @__PURE__ */ new Map(), s = /* @__PURE__ */ new Set(), l = { declared: o, aliases: a, loaded: s, loading: !!i };
  if (Ss.set(t, l), !(!i || !r)) {
    for (const { family: c, faces: d } of e)
      d.length && a.set(c, `filens-pptx-embedded-${++mu}`);
    return r.addEventListener("abort", () => {
      a.clear(), s.clear(), l.loading = !1;
    }, { once: !0 }), async () => {
      for (const { family: c, faces: d } of e)
        for (const { entry: u, descriptors: h } of d) {
          if (r.aborted) return !1;
          try {
            const f = await gu(await u.async("uint8array"), r);
            f && await i(a.get(c), f, h) && !r.aborted && s.add(c);
          } catch {
          }
        }
      return l.loading = !1, s.size > 0;
    };
  }
}
function As({ anchor: t, additionalAnchors: e = [] }) {
  return t ? [t, ...e] : e;
}
function Tn(t, e, n) {
  const { id: r, creationId: i } = e;
  if (i) {
    const o = t.find((a) => n(a)?.creationId === i);
    if (o !== void 0) return o;
  }
  return r ? t.find((o) => {
    const a = n(o);
    return a?.id === r && (!i || !a.creationId);
  }) : void 0;
}
function sr(t) {
  return t ? t.commentSources?.length ? [...t.slides, ...t.commentSources.map((e) => e.slide)] : t.slides : [];
}
const xu = 32, to = 4 * 1024 * 1024;
class vu {
  constructor(e, n) {
    this.data = e, this.signal = n;
  }
  loaded;
  async async(e, n) {
    Zt(this.signal), Zt(n);
    let r = n ? this.read(n) : this.loaded;
    if (!r) {
      const o = this.loaded = this.read(this.signal);
      o.catch(() => {
        this.loaded === o && (this.loaded = void 0);
      }), r = o;
    }
    const i = await r;
    return Zt(this.signal), Zt(n), e === "text" ? new TextDecoder().decode(i) : i;
  }
  read(e) {
    return typeof this.data == "function" ? this.data(e) : Promise.resolve(this.data);
  }
}
async function bu(t, { signal: e, zipEntries: n } = {}) {
  Zt(e);
  const r = n ?? await fc(
    typeof t == "string" || typeof Blob < "u" && t instanceof Blob ? t : await pc(t, { signal: e }),
    { signal: e }
  );
  Zt(e);
  const i = /* @__PURE__ */ new Map(), o = /* @__PURE__ */ new Map();
  let a = 0;
  const s = (l) => new vu((c) => l.bytes(void 0, c), e);
  return {
    clearCache() {
      i.clear(), o.clear(), a = 0;
    },
    file(l) {
      let c = i.get(l);
      if (!c) {
        const d = r.get(l);
        if (!d) return null;
        c = s(d), i.set(l, c);
      }
      return c;
    },
    xml(l) {
      const c = o.get(l);
      if (c)
        return o.delete(l), o.set(l, c), c.file;
      const d = r.get(l);
      if (!d) return null;
      const u = s(d), h = d.size ?? to;
      for (o.set(l, { file: u, bytes: h }), a += h; o.size > 1 && (o.size > xu || a > to); ) {
        const [f, v] = o.entries().next().value;
        o.delete(f), a -= v.bytes;
      }
      return u;
    }
  };
}
const kn = 216e5, Kn = Math.PI * 2;
function _s(t, e, n, r, i) {
  if (e <= 0 || n <= 0 || i === 0) return;
  const o = (v) => {
    const y = v % kn * Kn / kn;
    return Math.atan2(e * Math.sin(y), n * Math.cos(y));
  }, a = o(r), s = i % kn, l = Math.sign(i), c = o(r % kn + s), d = s === 0 ? 0 : (l * (c - a) + Kn) % Kn, u = l * (d + (Math.abs(i) >= kn ? Kn : 0));
  if (u === 0) return;
  const h = t.x - e * Math.cos(a), f = t.y - n * Math.sin(a);
  return { start: a, end: c, sweep: u, cx: h, cy: f, closes: s === 0 };
}
function wu(t, e, n, r, i) {
  if (e < 0 || n < 0) return;
  const o = _s(t, e, n, r, i);
  if (!o) return [];
  const { start: a, end: s, sweep: l, cx: c, cy: d, closes: u } = o, h = Math.ceil(Math.abs(l) / (Math.PI / 4)), f = l / h, v = 4 / 3 * Math.tan(f / 4), y = [];
  let x = t;
  for (let b = 0; b < h; b++) {
    const w = a + b * f, m = b + 1 === h ? s : w + f, A = b + 1 === h && u, k = A ? t.x : c + e * Math.cos(m), E = A ? t.y : d + n * Math.sin(m), T = {
      type: "C",
      x1: x.x - v * e * Math.sin(w),
      y1: x.y + v * n * Math.cos(w),
      x2: k + v * e * Math.sin(m),
      y2: E - v * n * Math.cos(m),
      x: k,
      y: E
    };
    if (![T.x1, T.y1, T.x2, T.y2, k, E].every(Number.isFinite)) return;
    y.push(T), x = T;
  }
  return y;
}
var ks = { exports: {} };
(function(t) {
  var e = {}, n = function(i) {
    i.version = "0.11.2";
    function o(I) {
      for (var $ = "", j = I.length - 1; j >= 0; ) $ += I.charAt(j--);
      return $;
    }
    function a(I, $) {
      for (var j = ""; j.length < $; ) j += I;
      return j;
    }
    function s(I, $) {
      var j = "" + I;
      return j.length >= $ ? j : a("0", $ - j.length) + j;
    }
    function l(I, $) {
      var j = "" + I;
      return j.length >= $ ? j : a(" ", $ - j.length) + j;
    }
    function c(I, $) {
      var j = "" + I;
      return j.length >= $ ? j : j + a(" ", $ - j.length);
    }
    function d(I, $) {
      var j = "" + Math.round(I);
      return j.length >= $ ? j : a("0", $ - j.length) + j;
    }
    function u(I, $) {
      var j = "" + I;
      return j.length >= $ ? j : a("0", $ - j.length) + j;
    }
    var h = Math.pow(2, 32);
    function f(I, $) {
      if (I > h || I < -h) return d(I, $);
      var j = Math.round(I);
      return u(j, $);
    }
    function v(I, $) {
      return $ = $ || 0, I.length >= 7 + $ && (I.charCodeAt($) | 32) === 103 && (I.charCodeAt($ + 1) | 32) === 101 && (I.charCodeAt($ + 2) | 32) === 110 && (I.charCodeAt($ + 3) | 32) === 101 && (I.charCodeAt($ + 4) | 32) === 114 && (I.charCodeAt($ + 5) | 32) === 97 && (I.charCodeAt($ + 6) | 32) === 108;
    }
    var y = [
      ["Sun", "Sunday"],
      ["Mon", "Monday"],
      ["Tue", "Tuesday"],
      ["Wed", "Wednesday"],
      ["Thu", "Thursday"],
      ["Fri", "Friday"],
      ["Sat", "Saturday"]
    ], x = [
      ["J", "Jan", "January"],
      ["F", "Feb", "February"],
      ["M", "Mar", "March"],
      ["A", "Apr", "April"],
      ["M", "May", "May"],
      ["J", "Jun", "June"],
      ["J", "Jul", "July"],
      ["A", "Aug", "August"],
      ["S", "Sep", "September"],
      ["O", "Oct", "October"],
      ["N", "Nov", "November"],
      ["D", "Dec", "December"]
    ];
    function b(I) {
      I[0] = "General", I[1] = "0", I[2] = "0.00", I[3] = "#,##0", I[4] = "#,##0.00", I[9] = "0%", I[10] = "0.00%", I[11] = "0.00E+00", I[12] = "# ?/?", I[13] = "# ??/??", I[14] = "m/d/yy", I[15] = "d-mmm-yy", I[16] = "d-mmm", I[17] = "mmm-yy", I[18] = "h:mm AM/PM", I[19] = "h:mm:ss AM/PM", I[20] = "h:mm", I[21] = "h:mm:ss", I[22] = "m/d/yy h:mm", I[37] = "#,##0 ;(#,##0)", I[38] = "#,##0 ;[Red](#,##0)", I[39] = "#,##0.00;(#,##0.00)", I[40] = "#,##0.00;[Red](#,##0.00)", I[45] = "mm:ss", I[46] = "[h]:mm:ss", I[47] = "mmss.0", I[48] = "##0.0E+0", I[49] = "@", I[56] = '"上午/下午 "hh"時"mm"分"ss"秒 "';
    }
    var w = {};
    b(w);
    var m = [], A = 0;
    for (A = 5; A <= 8; ++A) m[A] = 32 + A;
    for (A = 23; A <= 26; ++A) m[A] = 0;
    for (A = 27; A <= 31; ++A) m[A] = 14;
    for (A = 50; A <= 58; ++A) m[A] = 14;
    for (A = 59; A <= 62; ++A) m[A] = A - 58;
    for (A = 67; A <= 68; ++A) m[A] = A - 58;
    for (A = 72; A <= 75; ++A) m[A] = A - 58;
    for (A = 67; A <= 68; ++A) m[A] = A - 57;
    for (A = 76; A <= 78; ++A) m[A] = A - 56;
    for (A = 79; A <= 81; ++A) m[A] = A - 34;
    var k = [];
    k[5] = k[63] = '"$"#,##0_);\\("$"#,##0\\)', k[6] = k[64] = '"$"#,##0_);[Red]\\("$"#,##0\\)', k[7] = k[65] = '"$"#,##0.00_);\\("$"#,##0.00\\)', k[8] = k[66] = '"$"#,##0.00_);[Red]\\("$"#,##0.00\\)', k[41] = '_(* #,##0_);_(* \\(#,##0\\);_(* "-"_);_(@_)', k[42] = '_("$"* #,##0_);_("$"* \\(#,##0\\);_("$"* "-"_);_(@_)', k[43] = '_(* #,##0.00_);_(* \\(#,##0.00\\);_(* "-"??_);_(@_)', k[44] = '_("$"* #,##0.00_);_("$"* \\(#,##0.00\\);_("$"* "-"??_);_(@_)';
    function E(I, $, j) {
      for (var ut = I < 0 ? -1 : 1, O = I * ut, wt = 0, z = 1, at = 0, ct = 1, rt = 0, xt = 0, kt = Math.floor(O); rt < $ && (kt = Math.floor(O), at = kt * z + wt, xt = kt * rt + ct, !(O - kt < 5e-8)); )
        O = 1 / (O - kt), wt = z, z = at, ct = rt, rt = xt;
      if (xt > $ && (rt > $ ? (xt = ct, at = wt) : (xt = rt, at = z)), !j) return [0, ut * at, xt];
      var Nt = Math.floor(ut * at / xt);
      return [Nt, ut * at - Nt * xt, xt];
    }
    function T(I, $, j) {
      if (I > 2958465 || I < 0) return null;
      var ut = I | 0, O = Math.floor(86400 * (I - ut)), wt = 0, z = [], at = { D: ut, T: O, u: 86400 * (I - ut) - O, y: 0, m: 0, d: 0, H: 0, M: 0, S: 0, q: 0 };
      if (Math.abs(at.u) < 1e-6 && (at.u = 0), $ && $.date1904 && (ut += 1462), at.u > 0.9999 && (at.u = 0, ++O == 86400 && (at.T = O = 0, ++ut, ++at.D)), ut === 60)
        z = j ? [1317, 10, 29] : [1900, 2, 29], wt = 3;
      else if (ut === 0)
        z = j ? [1317, 8, 29] : [1900, 1, 0], wt = 6;
      else {
        ut > 60 && --ut;
        var ct = new Date(1900, 0, 1);
        ct.setDate(ct.getDate() + ut - 1), z = [ct.getFullYear(), ct.getMonth() + 1, ct.getDate()], wt = ct.getDay(), ut < 60 && (wt = (wt + 6) % 7), j && (wt = Q(ct, z));
      }
      return at.y = z[0], at.m = z[1], at.d = z[2], at.S = O % 60, O = Math.floor(O / 60), at.M = O % 60, O = Math.floor(O / 60), at.H = O, at.q = wt, at;
    }
    i.parse_date_code = T;
    var L = new Date(1899, 11, 31, 0, 0, 0), P = L.getTime(), R = new Date(1900, 2, 1, 0, 0, 0);
    function B(I, $) {
      var j = I.getTime();
      return $ ? j -= 1262304e5 : I >= R && (j += 864e5), (j - (P + (I.getTimezoneOffset() - L.getTimezoneOffset()) * 6e4)) / 864e5;
    }
    function W(I) {
      return I.toString(10);
    }
    i._general_int = W;
    var H = /* @__PURE__ */ function() {
      var $ = /(?:\.0*|(\.\d*[1-9])0+)$/;
      function j(rt) {
        return rt.indexOf(".") == -1 ? rt : rt.replace($, "$1");
      }
      var ut = /(?:\.0*|(\.\d*[1-9])0+)[Ee]/, O = /(E[+-])(\d)$/;
      function wt(rt) {
        return rt.indexOf("E") == -1 ? rt : rt.replace(ut, "$1E").replace(O, "$10$2");
      }
      function z(rt) {
        var xt = rt < 0 ? 12 : 11, kt = j(rt.toFixed(12));
        return kt.length <= xt || (kt = rt.toPrecision(10), kt.length <= xt) ? kt : rt.toExponential(5);
      }
      function at(rt) {
        var xt = j(rt.toFixed(11));
        return xt.length > (rt < 0 ? 12 : 11) || xt === "0" || xt === "-0" ? rt.toPrecision(6) : xt;
      }
      function ct(rt) {
        var xt = Math.floor(Math.log(Math.abs(rt)) * Math.LOG10E), kt;
        return xt >= -4 && xt <= -1 ? kt = rt.toPrecision(10 + xt) : Math.abs(xt) <= 9 ? kt = z(rt) : xt === 10 ? kt = rt.toFixed(10).substr(0, 12) : kt = at(rt), j(wt(kt.toUpperCase()));
      }
      return ct;
    }();
    i._general_num = H;
    function q(I, $) {
      switch (typeof I) {
        case "string":
          return I;
        case "boolean":
          return I ? "TRUE" : "FALSE";
        case "number":
          return (I | 0) === I ? I.toString(10) : H(I);
        case "undefined":
          return "";
        case "object":
          if (I == null) return "";
          if (I instanceof Date) return _t(14, B(I, $ && $.date1904), $);
      }
      throw new Error("unsupported value in General format: " + I);
    }
    i._general = q;
    function Q(I, $) {
      $[0] -= 581;
      var j = I.getDay();
      return I < 60 && (j = (j + 6) % 7), j;
    }
    function lt(I, $, j, ut) {
      var O = "", wt = 0, z = 0, at = j.y, ct, rt = 0;
      switch (I) {
        case 98:
          at = j.y + 543;
        case 121:
          switch ($.length) {
            case 1:
            case 2:
              ct = at % 100, rt = 2;
              break;
            default:
              ct = at % 1e4, rt = 4;
              break;
          }
          break;
        case 109:
          switch ($.length) {
            case 1:
            case 2:
              ct = j.m, rt = $.length;
              break;
            case 3:
              return x[j.m - 1][1];
            case 5:
              return x[j.m - 1][0];
            default:
              return x[j.m - 1][2];
          }
          break;
        case 100:
          switch ($.length) {
            case 1:
            case 2:
              ct = j.d, rt = $.length;
              break;
            case 3:
              return y[j.q][0];
            default:
              return y[j.q][1];
          }
          break;
        case 104:
          switch ($.length) {
            case 1:
            case 2:
              ct = 1 + (j.H + 11) % 12, rt = $.length;
              break;
            default:
              throw "bad hour format: " + $;
          }
          break;
        case 72:
          switch ($.length) {
            case 1:
            case 2:
              ct = j.H, rt = $.length;
              break;
            default:
              throw "bad hour format: " + $;
          }
          break;
        case 77:
          switch ($.length) {
            case 1:
            case 2:
              ct = j.M, rt = $.length;
              break;
            default:
              throw "bad minute format: " + $;
          }
          break;
        case 115:
          if ($ != "s" && $ != "ss" && $ != ".0" && $ != ".00" && $ != ".000") throw "bad second format: " + $;
          return j.u === 0 && ($ == "s" || $ == "ss") ? s(j.S, $.length) : (ut >= 2 ? z = ut === 3 ? 1e3 : 100 : z = ut === 1 ? 10 : 1, wt = Math.round(z * (j.S + j.u)), wt >= 60 * z && (wt = 0), $ === "s" ? wt === 0 ? "0" : "" + wt / z : (O = s(wt, 2 + ut), $ === "ss" ? O.substr(0, 2) : "." + O.substr(2, $.length - 1)));
        case 90:
          switch ($) {
            case "[h]":
            case "[hh]":
              ct = j.D * 24 + j.H;
              break;
            case "[m]":
            case "[mm]":
              ct = (j.D * 24 + j.H) * 60 + j.M;
              break;
            case "[s]":
            case "[ss]":
              ct = ((j.D * 24 + j.H) * 60 + j.M) * 60 + Math.round(j.S + j.u);
              break;
            default:
              throw "bad abstime format: " + $;
          }
          rt = $.length === 3 ? 1 : 2;
          break;
        case 101:
          ct = at, rt = 1;
          break;
      }
      var xt = rt > 0 ? s(ct, rt) : "";
      return xt;
    }
    function st(I) {
      var $ = 3;
      if (I.length <= $) return I;
      for (var j = I.length % $, ut = I.substr(0, j); j != I.length; j += $) ut += (ut.length > 0 ? "," : "") + I.substr(j, $);
      return ut;
    }
    var J = /* @__PURE__ */ function() {
      var $ = /%/g;
      function j(ht, S, N) {
        var tt = S.replace($, ""), G = S.length - tt.length;
        return J(ht, tt, N * Math.pow(10, 2 * G)) + a("%", G);
      }
      function ut(ht, S, N) {
        for (var tt = S.length - 1; S.charCodeAt(tt - 1) === 44; ) --tt;
        return J(ht, S.substr(0, tt), N / Math.pow(10, 3 * (S.length - tt)));
      }
      function O(ht, S) {
        var N, tt = ht.indexOf("E") - ht.indexOf(".") - 1;
        if (ht.match(/^#+0.0E\+0$/)) {
          if (S == 0) return "0.0E+0";
          if (S < 0) return "-" + O(ht, -S);
          var G = ht.indexOf(".");
          G === -1 && (G = ht.indexOf("E"));
          var F = Math.floor(Math.log(S) * Math.LOG10E) % G;
          if (F < 0 && (F += G), N = (S / Math.pow(10, F)).toPrecision(tt + 1 + (G + F) % G), N.indexOf("e") === -1) {
            var U = Math.floor(Math.log(S) * Math.LOG10E);
            for (N.indexOf(".") === -1 ? N = N.charAt(0) + "." + N.substr(1) + "E+" + (U - N.length + F) : N += "E+" + (U - F); N.substr(0, 2) === "0."; )
              N = N.charAt(0) + N.substr(2, G) + "." + N.substr(2 + G), N = N.replace(/^0+([1-9])/, "$1").replace(/^0+\./, "0.");
            N = N.replace(/\+-/, "-");
          }
          N = N.replace(/^([+-]?)(\d*)\.(\d*)[Ee]/, function(_, it, yt, p) {
            return it + yt + p.substr(0, (G + F) % G) + "." + p.substr(F) + "E";
          });
        } else N = S.toExponential(tt);
        return ht.match(/E\+00$/) && N.match(/e[+-]\d$/) && (N = N.substr(0, N.length - 1) + "0" + N.charAt(N.length - 1)), ht.match(/E\-/) && N.match(/e\+/) && (N = N.replace(/e\+/, "e")), N.replace("e", "E");
      }
      var wt = /# (\?+)( ?)\/( ?)(\d+)/;
      function z(ht, S, N) {
        var tt = parseInt(ht[4], 10), G = Math.round(S * tt), F = Math.floor(G / tt), U = G - F * tt, _ = tt;
        return N + (F === 0 ? "" : "" + F) + " " + (U === 0 ? a(" ", ht[1].length + 1 + ht[4].length) : l(U, ht[1].length) + ht[2] + "/" + ht[3] + s(_, ht[4].length));
      }
      function at(ht, S, N) {
        return N + (S === 0 ? "" : "" + S) + a(" ", ht[1].length + 2 + ht[4].length);
      }
      var ct = /^#*0*\.([0#]+)/, rt = /\).*[0#]/, xt = /\(###\) ###\\?-####/;
      function kt(ht) {
        for (var S = "", N, tt = 0; tt != ht.length; ++tt) switch (N = ht.charCodeAt(tt)) {
          case 35:
            break;
          case 63:
            S += " ";
            break;
          case 48:
            S += "0";
            break;
          default:
            S += String.fromCharCode(N);
        }
        return S;
      }
      function Nt(ht, S) {
        var N = Math.pow(10, S);
        return "" + Math.round(ht * N) / N;
      }
      function jt(ht, S) {
        var N = ht - Math.floor(ht), tt = Math.pow(10, S);
        return S < ("" + Math.round(N * tt)).length ? 0 : Math.round(N * tt);
      }
      function le(ht, S) {
        return S < ("" + Math.round((ht - Math.floor(ht)) * Math.pow(10, S))).length ? 1 : 0;
      }
      function Ut(ht) {
        return ht < 2147483647 && ht > -2147483648 ? "" + (ht >= 0 ? ht | 0 : ht - 1 | 0) : "" + Math.floor(ht);
      }
      function Rt(ht, S, N) {
        if (ht.charCodeAt(0) === 40 && !S.match(rt)) {
          var tt = S.replace(/\( */, "").replace(/ \)/, "").replace(/\)/, "");
          return N >= 0 ? Rt("n", tt, N) : "(" + Rt("n", tt, -N) + ")";
        }
        if (S.charCodeAt(S.length - 1) === 44) return ut(ht, S, N);
        if (S.indexOf("%") !== -1) return j(ht, S, N);
        if (S.indexOf("E") !== -1) return O(S, N);
        if (S.charCodeAt(0) === 36) return "$" + Rt(ht, S.substr(S.charAt(1) == " " ? 2 : 1), N);
        var G, F, U, _, it = Math.abs(N), yt = N < 0 ? "-" : "";
        if (S.match(/^00+$/)) return yt + f(it, S.length);
        if (S.match(/^[#?]+$/))
          return G = f(N, 0), G === "0" && (G = ""), G.length > S.length ? G : kt(S.substr(0, S.length - G.length)) + G;
        if (F = S.match(wt)) return z(F, it, yt);
        if (S.match(/^#+0+$/)) return yt + f(it, S.length - S.indexOf("0"));
        if (F = S.match(ct))
          return G = Nt(N, F[1].length).replace(/^([^\.]+)$/, "$1." + kt(F[1])).replace(/\.$/, "." + kt(F[1])).replace(/\.(\d*)$/, function(D, Z) {
            return "." + Z + a("0", kt(F[1]).length - Z.length);
          }), S.indexOf("0.") !== -1 ? G : G.replace(/^0\./, ".");
        if (S = S.replace(/^#+([0.])/, "$1"), F = S.match(/^(0*)\.(#*)$/))
          return yt + Nt(it, F[2].length).replace(/\.(\d*[1-9])0*$/, ".$1").replace(/^(-?\d*)$/, "$1.").replace(/^0\./, F[1].length ? "0." : ".");
        if (F = S.match(/^#{1,3},##0(\.?)$/)) return yt + st(f(it, 0));
        if (F = S.match(/^#,##0\.([#0]*0)$/))
          return N < 0 ? "-" + Rt(ht, S, -N) : st("" + (Math.floor(N) + le(N, F[1].length))) + "." + s(jt(N, F[1].length), F[1].length);
        if (F = S.match(/^#,#*,#0/)) return Rt(ht, S.replace(/^#,#*,/, ""), N);
        if (F = S.match(/^([0#]+)(\\?-([0#]+))+$/))
          return G = o(Rt(ht, S.replace(/[\\-]/g, ""), N)), U = 0, o(o(S.replace(/\\/g, "")).replace(/[0#]/g, function(D) {
            return U < G.length ? G.charAt(U++) : D === "0" ? "0" : "";
          }));
        if (S.match(xt))
          return G = Rt(ht, "##########", N), "(" + G.substr(0, 3) + ") " + G.substr(3, 3) + "-" + G.substr(6);
        var p = "";
        if (F = S.match(/^([#0?]+)( ?)\/( ?)([#0?]+)/))
          return U = Math.min(F[4].length, 7), _ = E(it, Math.pow(10, U) - 1, !1), G = "" + yt, p = J("n", F[1], _[1]), p.charAt(p.length - 1) == " " && (p = p.substr(0, p.length - 1) + "0"), G += p + F[2] + "/" + F[3], p = c(_[2], U), p.length < F[4].length && (p = kt(F[4].substr(F[4].length - p.length)) + p), G += p, G;
        if (F = S.match(/^# ([#0?]+)( ?)\/( ?)([#0?]+)/))
          return U = Math.min(Math.max(F[1].length, F[4].length), 7), _ = E(it, Math.pow(10, U) - 1, !0), yt + (_[0] || (_[1] ? "" : "0")) + " " + (_[1] ? l(_[1], U) + F[2] + "/" + F[3] + c(_[2], U) : a(" ", 2 * U + 1 + F[2].length + F[3].length));
        if (F = S.match(/^[#0?]+$/))
          return G = f(N, 0), S.length <= G.length ? G : kt(S.substr(0, S.length - G.length)) + G;
        if (F = S.match(/^([#0?]+)\.([#0]+)$/)) {
          G = "" + N.toFixed(Math.min(F[2].length, 10)).replace(/([^0])0+$/, "$1"), U = G.indexOf(".");
          var K = S.indexOf(".") - U, nt = S.length - G.length - K;
          return kt(S.substr(0, K) + G + S.substr(S.length - nt));
        }
        if (F = S.match(/^00,000\.([#0]*0)$/))
          return U = jt(N, F[1].length), N < 0 ? "-" + Rt(ht, S, -N) : st(Ut(N)).replace(/^\d,\d{3}$/, "0$&").replace(/^\d*$/, function(D) {
            return "00," + (D.length < 3 ? s(0, 3 - D.length) : "") + D;
          }) + "." + s(U, F[1].length);
        switch (S) {
          case "###,##0.00":
            return Rt(ht, "#,##0.00", N);
          case "###,###":
          case "##,###":
          case "#,###":
            var M = st(f(it, 0));
            return M !== "0" ? yt + M : "";
          case "###,###.00":
            return Rt(ht, "###,##0.00", N).replace(/^0\./, ".");
          case "#,###.00":
            return Rt(ht, "#,##0.00", N).replace(/^0\./, ".");
        }
        throw new Error("unsupported format |" + S + "|");
      }
      function ce(ht, S, N) {
        for (var tt = S.length - 1; S.charCodeAt(tt - 1) === 44; ) --tt;
        return J(ht, S.substr(0, tt), N / Math.pow(10, 3 * (S.length - tt)));
      }
      function re(ht, S, N) {
        var tt = S.replace($, ""), G = S.length - tt.length;
        return J(ht, tt, N * Math.pow(10, 2 * G)) + a("%", G);
      }
      function Ot(ht, S) {
        var N, tt = ht.indexOf("E") - ht.indexOf(".") - 1;
        if (ht.match(/^#+0.0E\+0$/)) {
          if (S == 0) return "0.0E+0";
          if (S < 0) return "-" + Ot(ht, -S);
          var G = ht.indexOf(".");
          G === -1 && (G = ht.indexOf("E"));
          var F = Math.floor(Math.log(S) * Math.LOG10E) % G;
          if (F < 0 && (F += G), N = (S / Math.pow(10, F)).toPrecision(tt + 1 + (G + F) % G), !N.match(/[Ee]/)) {
            var U = Math.floor(Math.log(S) * Math.LOG10E);
            N.indexOf(".") === -1 ? N = N.charAt(0) + "." + N.substr(1) + "E+" + (U - N.length + F) : N += "E+" + (U - F), N = N.replace(/\+-/, "-");
          }
          N = N.replace(/^([+-]?)(\d*)\.(\d*)[Ee]/, function(_, it, yt, p) {
            return it + yt + p.substr(0, (G + F) % G) + "." + p.substr(F) + "E";
          });
        } else N = S.toExponential(tt);
        return ht.match(/E\+00$/) && N.match(/e[+-]\d$/) && (N = N.substr(0, N.length - 1) + "0" + N.charAt(N.length - 1)), ht.match(/E\-/) && N.match(/e\+/) && (N = N.replace(/e\+/, "e")), N.replace("e", "E");
      }
      function Lt(ht, S, N) {
        if (ht.charCodeAt(0) === 40 && !S.match(rt)) {
          var tt = S.replace(/\( */, "").replace(/ \)/, "").replace(/\)/, "");
          return N >= 0 ? Lt("n", tt, N) : "(" + Lt("n", tt, -N) + ")";
        }
        if (S.charCodeAt(S.length - 1) === 44) return ce(ht, S, N);
        if (S.indexOf("%") !== -1) return re(ht, S, N);
        if (S.indexOf("E") !== -1) return Ot(S, N);
        if (S.charCodeAt(0) === 36) return "$" + Lt(ht, S.substr(S.charAt(1) == " " ? 2 : 1), N);
        var G, F, U, _, it = Math.abs(N), yt = N < 0 ? "-" : "";
        if (S.match(/^00+$/)) return yt + s(it, S.length);
        if (S.match(/^[#?]+$/))
          return G = "" + N, N === 0 && (G = ""), G.length > S.length ? G : kt(S.substr(0, S.length - G.length)) + G;
        if (F = S.match(wt)) return at(F, it, yt);
        if (S.match(/^#+0+$/)) return yt + s(it, S.length - S.indexOf("0"));
        if (F = S.match(ct))
          return G = ("" + N).replace(/^([^\.]+)$/, "$1." + kt(F[1])).replace(/\.$/, "." + kt(F[1])), G = G.replace(/\.(\d*)$/, function(D, Z) {
            return "." + Z + a("0", kt(F[1]).length - Z.length);
          }), S.indexOf("0.") !== -1 ? G : G.replace(/^0\./, ".");
        if (S = S.replace(/^#+([0.])/, "$1"), F = S.match(/^(0*)\.(#*)$/))
          return yt + ("" + it).replace(/\.(\d*[1-9])0*$/, ".$1").replace(/^(-?\d*)$/, "$1.").replace(/^0\./, F[1].length ? "0." : ".");
        if (F = S.match(/^#{1,3},##0(\.?)$/)) return yt + st("" + it);
        if (F = S.match(/^#,##0\.([#0]*0)$/))
          return N < 0 ? "-" + Lt(ht, S, -N) : st("" + N) + "." + a("0", F[1].length);
        if (F = S.match(/^#,#*,#0/)) return Lt(ht, S.replace(/^#,#*,/, ""), N);
        if (F = S.match(/^([0#]+)(\\?-([0#]+))+$/))
          return G = o(Lt(ht, S.replace(/[\\-]/g, ""), N)), U = 0, o(o(S.replace(/\\/g, "")).replace(/[0#]/g, function(D) {
            return U < G.length ? G.charAt(U++) : D === "0" ? "0" : "";
          }));
        if (S.match(xt))
          return G = Lt(ht, "##########", N), "(" + G.substr(0, 3) + ") " + G.substr(3, 3) + "-" + G.substr(6);
        var p = "";
        if (F = S.match(/^([#0?]+)( ?)\/( ?)([#0?]+)/))
          return U = Math.min(F[4].length, 7), _ = E(it, Math.pow(10, U) - 1, !1), G = "" + yt, p = J("n", F[1], _[1]), p.charAt(p.length - 1) == " " && (p = p.substr(0, p.length - 1) + "0"), G += p + F[2] + "/" + F[3], p = c(_[2], U), p.length < F[4].length && (p = kt(F[4].substr(F[4].length - p.length)) + p), G += p, G;
        if (F = S.match(/^# ([#0?]+)( ?)\/( ?)([#0?]+)/))
          return U = Math.min(Math.max(F[1].length, F[4].length), 7), _ = E(it, Math.pow(10, U) - 1, !0), yt + (_[0] || (_[1] ? "" : "0")) + " " + (_[1] ? l(_[1], U) + F[2] + "/" + F[3] + c(_[2], U) : a(" ", 2 * U + 1 + F[2].length + F[3].length));
        if (F = S.match(/^[#0?]+$/))
          return G = "" + N, S.length <= G.length ? G : kt(S.substr(0, S.length - G.length)) + G;
        if (F = S.match(/^([#0]+)\.([#0]+)$/)) {
          G = "" + N.toFixed(Math.min(F[2].length, 10)).replace(/([^0])0+$/, "$1"), U = G.indexOf(".");
          var K = S.indexOf(".") - U, nt = S.length - G.length - K;
          return kt(S.substr(0, K) + G + S.substr(S.length - nt));
        }
        if (F = S.match(/^00,000\.([#0]*0)$/))
          return N < 0 ? "-" + Lt(ht, S, -N) : st("" + N).replace(/^\d,\d{3}$/, "0$&").replace(/^\d*$/, function(D) {
            return "00," + (D.length < 3 ? s(0, 3 - D.length) : "") + D;
          }) + "." + s(0, F[1].length);
        switch (S) {
          case "###,###":
          case "##,###":
          case "#,###":
            var M = st("" + it);
            return M !== "0" ? yt + M : "";
          default:
            if (S.match(/\.[0#?]*$/)) return Lt(ht, S.slice(0, S.lastIndexOf(".")), N) + kt(S.slice(S.lastIndexOf(".")));
        }
        throw new Error("unsupported format |" + S + "|");
      }
      return function(S, N, tt) {
        return (tt | 0) === tt ? Lt(S, N, tt) : Rt(S, N, tt);
      };
    }();
    function et(I) {
      for (var $ = [], j = !1, ut = 0, O = 0; ut < I.length; ++ut) switch (
        /*cc=*/
        I.charCodeAt(ut)
      ) {
        case 34:
          j = !j;
          break;
        case 95:
        case 42:
        case 92:
          ++ut;
          break;
        case 59:
          $[$.length] = I.substr(O, ut - O), O = ut + 1;
      }
      if ($[$.length] = I.substr(O), j === !0) throw new Error("Format |" + I + "| unterminated string ");
      return $;
    }
    i._split = et;
    var ft = /\[[HhMmSs\u0E0A\u0E19\u0E17]*\]/;
    function ot(I) {
      for (var $ = 0, j = "", ut = ""; $ < I.length; )
        switch (j = I.charAt($)) {
          case "G":
            v(I, $) && ($ += 6), $++;
            break;
          case '"':
            for (
              ;
              /*cc=*/
              I.charCodeAt(++$) !== 34 && $ < I.length;
            )
              ;
            ++$;
            break;
          case "\\":
            $ += 2;
            break;
          case "_":
            $ += 2;
            break;
          case "@":
            ++$;
            break;
          case "B":
          case "b":
            if (I.charAt($ + 1) === "1" || I.charAt($ + 1) === "2") return !0;
          case "M":
          case "D":
          case "Y":
          case "H":
          case "S":
          case "E":
          case "m":
          case "d":
          case "y":
          case "h":
          case "s":
          case "e":
          case "g":
            return !0;
          case "A":
          case "a":
          case "上":
            if (I.substr($, 3).toUpperCase() === "A/P" || I.substr($, 5).toUpperCase() === "AM/PM" || I.substr($, 5).toUpperCase() === "上午/下午") return !0;
            ++$;
            break;
          case "[":
            for (ut = j; I.charAt($++) !== "]" && $ < I.length; ) ut += I.charAt($);
            if (ut.match(ft)) return !0;
            break;
          case ".":
          case "0":
          case "#":
            for (; $ < I.length && ("0#?.,E+-%".indexOf(j = I.charAt(++$)) > -1 || j == "\\" && I.charAt($ + 1) == "-" && "0#".indexOf(I.charAt($ + 2)) > -1); )
              ;
            break;
          case "?":
            for (; I.charAt(++$) === j; )
              ;
            break;
          case "*":
            ++$, (I.charAt($) == " " || I.charAt($) == "*") && ++$;
            break;
          case "(":
          case ")":
            ++$;
            break;
          case "1":
          case "2":
          case "3":
          case "4":
          case "5":
          case "6":
          case "7":
          case "8":
          case "9":
            for (; $ < I.length && "0123456789".indexOf(I.charAt(++$)) > -1; )
              ;
            break;
          case " ":
            ++$;
            break;
          default:
            ++$;
            break;
        }
      return !1;
    }
    i.is_date = ot;
    function mt(I, $, j, ut) {
      for (var O = [], wt = "", z = 0, at = "", ct = "t", rt, xt, kt, Nt = "H"; z < I.length; )
        switch (at = I.charAt(z)) {
          case "G":
            if (!v(I, z)) throw new Error("unrecognized character " + at + " in " + I);
            O[O.length] = { t: "G", v: "General" }, z += 7;
            break;
          case '"':
            for (wt = ""; (kt = I.charCodeAt(++z)) !== 34 && z < I.length; ) wt += String.fromCharCode(kt);
            O[O.length] = { t: "t", v: wt }, ++z;
            break;
          case "\\":
            var jt = I.charAt(++z), le = jt === "(" || jt === ")" ? jt : "t";
            O[O.length] = { t: le, v: jt }, ++z;
            break;
          case "_":
            O[O.length] = { t: "t", v: " " }, z += 2;
            break;
          case "@":
            O[O.length] = { t: "T", v: $ }, ++z;
            break;
          case "B":
          case "b":
            if (I.charAt(z + 1) === "1" || I.charAt(z + 1) === "2") {
              if (rt == null && (rt = T($, j, I.charAt(z + 1) === "2"), rt == null))
                return "";
              O[O.length] = { t: "X", v: I.substr(z, 2) }, ct = at, z += 2;
              break;
            }
          case "M":
          case "D":
          case "Y":
          case "H":
          case "S":
          case "E":
            at = at.toLowerCase();
          case "m":
          case "d":
          case "y":
          case "h":
          case "s":
          case "e":
          case "g":
            if ($ < 0 || rt == null && (rt = T($, j), rt == null))
              return "";
            for (wt = at; ++z < I.length && I.charAt(z).toLowerCase() === at; ) wt += at;
            at === "m" && ct.toLowerCase() === "h" && (at = "M"), at === "h" && (at = Nt), O[O.length] = { t: at, v: wt }, ct = at;
            break;
          case "A":
          case "a":
          case "上":
            var Ut = { t: at, v: at };
            if (rt == null && (rt = T($, j)), I.substr(z, 3).toUpperCase() === "A/P" ? (rt != null && (Ut.v = rt.H >= 12 ? "P" : "A"), Ut.t = "T", Nt = "h", z += 3) : I.substr(z, 5).toUpperCase() === "AM/PM" ? (rt != null && (Ut.v = rt.H >= 12 ? "PM" : "AM"), Ut.t = "T", z += 5, Nt = "h") : I.substr(z, 5).toUpperCase() === "上午/下午" ? (rt != null && (Ut.v = rt.H >= 12 ? "下午" : "上午"), Ut.t = "T", z += 5, Nt = "h") : (Ut.t = "t", ++z), rt == null && Ut.t === "T") return "";
            O[O.length] = Ut, ct = at;
            break;
          case "[":
            for (wt = at; I.charAt(z++) !== "]" && z < I.length; ) wt += I.charAt(z);
            if (wt.slice(-1) !== "]") throw 'unterminated "[" block: |' + wt + "|";
            if (wt.match(ft)) {
              if (rt == null && (rt = T($, j), rt == null))
                return "";
              O[O.length] = { t: "Z", v: wt.toLowerCase() }, ct = wt.charAt(1);
            } else wt.indexOf("$") > -1 && (wt = (wt.match(/\$([^-\[\]]*)/) || [])[1] || "$", ot(I) || (O[O.length] = { t: "t", v: wt }));
            break;
          case ".":
            if (rt != null) {
              for (wt = at; ++z < I.length && (at = I.charAt(z)) === "0"; ) wt += at;
              O[O.length] = { t: "s", v: wt };
              break;
            }
          case "0":
          case "#":
            for (wt = at; ++z < I.length && "0#?.,E+-%".indexOf(at = I.charAt(z)) > -1; ) wt += at;
            O[O.length] = { t: "n", v: wt };
            break;
          case "?":
            for (wt = at; I.charAt(++z) === at; ) wt += at;
            O[O.length] = { t: at, v: wt }, ct = at;
            break;
          case "*":
            ++z, (I.charAt(z) == " " || I.charAt(z) == "*") && ++z;
            break;
          case "(":
          case ")":
            O[O.length] = { t: ut === 1 ? "t" : at, v: at }, ++z;
            break;
          case "1":
          case "2":
          case "3":
          case "4":
          case "5":
          case "6":
          case "7":
          case "8":
          case "9":
            for (wt = at; z < I.length && "0123456789".indexOf(I.charAt(++z)) > -1; ) wt += I.charAt(z);
            O[O.length] = { t: "D", v: wt };
            break;
          case " ":
            O[O.length] = { t: at, v: at }, ++z;
            break;
          case "$":
            O[O.length] = { t: "t", v: "$" }, ++z;
            break;
          default:
            if (",$-+/():!^&'~{}<>=€acfijklopqrtuvwxzP".indexOf(at) === -1) throw new Error("unrecognized character " + at + " in " + I);
            O[O.length] = { t: "t", v: at }, ++z;
            break;
        }
      var Rt = 0, ce = 0, re;
      for (z = O.length - 1, ct = "t"; z >= 0; --z)
        switch (O[z].t) {
          case "h":
          case "H":
            O[z].t = Nt, ct = "h", Rt < 1 && (Rt = 1);
            break;
          case "s":
            (re = O[z].v.match(/\.0+$/)) && (ce = Math.max(ce, re[0].length - 1)), Rt < 3 && (Rt = 3);
          case "d":
          case "y":
          case "M":
          case "e":
            ct = O[z].t;
            break;
          case "m":
            ct === "s" && (O[z].t = "M", Rt < 2 && (Rt = 2));
            break;
          case "X":
            break;
          case "Z":
            Rt < 1 && O[z].v.match(/[Hh]/) && (Rt = 1), Rt < 2 && O[z].v.match(/[Mm]/) && (Rt = 2), Rt < 3 && O[z].v.match(/[Ss]/) && (Rt = 3);
        }
      switch (Rt) {
        case 0:
          break;
        case 1:
          rt.u >= 0.5 && (rt.u = 0, ++rt.S), rt.S >= 60 && (rt.S = 0, ++rt.M), rt.M >= 60 && (rt.M = 0, ++rt.H);
          break;
        case 2:
          rt.u >= 0.5 && (rt.u = 0, ++rt.S), rt.S >= 60 && (rt.S = 0, ++rt.M);
          break;
      }
      var Ot = "", Lt;
      for (z = 0; z < O.length; ++z)
        switch (O[z].t) {
          case "t":
          case "T":
          case " ":
          case "D":
            break;
          case "X":
            O[z].v = "", O[z].t = ";";
            break;
          case "d":
          case "m":
          case "y":
          case "h":
          case "H":
          case "M":
          case "s":
          case "e":
          case "b":
          case "Z":
            O[z].v = lt(O[z].t.charCodeAt(0), O[z].v, rt, ce), O[z].t = "t";
            break;
          case "n":
          case "?":
            for (Lt = z + 1; O[Lt] != null && ((at = O[Lt].t) === "?" || at === "D" || (at === " " || at === "t") && O[Lt + 1] != null && (O[Lt + 1].t === "?" || O[Lt + 1].t === "t" && O[Lt + 1].v === "/") || O[z].t === "(" && (at === " " || at === "n" || at === ")") || at === "t" && (O[Lt].v === "/" || O[Lt].v === " " && O[Lt + 1] != null && O[Lt + 1].t == "?")); )
              O[z].v += O[Lt].v, O[Lt] = { v: "", t: ";" }, ++Lt;
            Ot += O[z].v, z = Lt - 1;
            break;
          case "G":
            O[z].t = "t", O[z].v = q($, j);
            break;
        }
      var ht = "", S, N;
      if (Ot.length > 0) {
        Ot.charCodeAt(0) == 40 ? (S = $ < 0 && Ot.charCodeAt(0) === 45 ? -$ : $, N = J("n", Ot, S)) : (S = $ < 0 && ut > 1 ? -$ : $, N = J("n", Ot, S), S < 0 && O[0] && O[0].t == "t" && (N = N.substr(1), O[0].v = "-" + O[0].v)), Lt = N.length - 1;
        var tt = O.length;
        for (z = 0; z < O.length; ++z) if (O[z] != null && O[z].t != "t" && O[z].v.indexOf(".") > -1) {
          tt = z;
          break;
        }
        var G = O.length;
        if (tt === O.length && N.indexOf("E") === -1) {
          for (z = O.length - 1; z >= 0; --z)
            O[z] == null || "n?".indexOf(O[z].t) === -1 || (Lt >= O[z].v.length - 1 ? (Lt -= O[z].v.length, O[z].v = N.substr(Lt + 1, O[z].v.length)) : Lt < 0 ? O[z].v = "" : (O[z].v = N.substr(0, Lt + 1), Lt = -1), O[z].t = "t", G = z);
          Lt >= 0 && G < O.length && (O[G].v = N.substr(0, Lt + 1) + O[G].v);
        } else if (tt !== O.length && N.indexOf("E") === -1) {
          for (Lt = N.indexOf(".") - 1, z = tt; z >= 0; --z)
            if (!(O[z] == null || "n?".indexOf(O[z].t) === -1)) {
              for (xt = O[z].v.indexOf(".") > -1 && z === tt ? O[z].v.indexOf(".") - 1 : O[z].v.length - 1, ht = O[z].v.substr(xt + 1); xt >= 0; --xt)
                Lt >= 0 && (O[z].v.charAt(xt) === "0" || O[z].v.charAt(xt) === "#") && (ht = N.charAt(Lt--) + ht);
              O[z].v = ht, O[z].t = "t", G = z;
            }
          for (Lt >= 0 && G < O.length && (O[G].v = N.substr(0, Lt + 1) + O[G].v), Lt = N.indexOf(".") + 1, z = tt; z < O.length; ++z)
            if (!(O[z] == null || "n?(".indexOf(O[z].t) === -1 && z !== tt)) {
              for (xt = O[z].v.indexOf(".") > -1 && z === tt ? O[z].v.indexOf(".") + 1 : 0, ht = O[z].v.substr(0, xt); xt < O[z].v.length; ++xt)
                Lt < N.length && (ht += N.charAt(Lt++));
              O[z].v = ht, O[z].t = "t", G = z;
            }
        }
      }
      for (z = 0; z < O.length; ++z) O[z] != null && "n?".indexOf(O[z].t) > -1 && (S = ut > 1 && $ < 0 && z > 0 && O[z - 1].v === "-" ? -$ : $, O[z].v = J(O[z].t, O[z].v, S), O[z].t = "t");
      var F = "";
      for (z = 0; z !== O.length; ++z) O[z] != null && (F += O[z].v);
      return F;
    }
    i._eval = mt;
    var V = /\[[=<>]/, vt = /\[(=|>[=]?|<[>=]?)(-?\d+(?:\.\d*)?)\]/;
    function pt(I, $) {
      if ($ == null) return !1;
      var j = parseFloat($[2]);
      switch ($[1]) {
        case "=":
          if (I == j) return !0;
          break;
        case ">":
          if (I > j) return !0;
          break;
        case "<":
          if (I < j) return !0;
          break;
        case "<>":
          if (I != j) return !0;
          break;
        case ">=":
          if (I >= j) return !0;
          break;
        case "<=":
          if (I <= j) return !0;
          break;
      }
      return !1;
    }
    function bt(I, $) {
      var j = et(I), ut = j.length, O = j[ut - 1].indexOf("@");
      if (ut < 4 && O > -1 && --ut, j.length > 4) throw new Error("cannot find right format for |" + j.join("|") + "|");
      if (typeof $ != "number") return [4, j.length === 4 || O > -1 ? j[j.length - 1] : "@"];
      switch (j.length) {
        case 1:
          j = O > -1 ? ["General", "General", "General", j[0]] : [j[0], j[0], j[0], "@"];
          break;
        case 2:
          j = O > -1 ? [j[0], j[0], j[0], j[1]] : [j[0], j[1], j[0], "@"];
          break;
        case 3:
          j = O > -1 ? [j[0], j[1], j[0], j[2]] : [j[0], j[1], j[2], "@"];
          break;
      }
      var wt = $ > 0 ? j[0] : $ < 0 ? j[1] : j[2];
      if (j[0].indexOf("[") === -1 && j[1].indexOf("[") === -1) return [ut, wt];
      if (j[0].match(V) != null || j[1].match(V) != null) {
        var z = j[0].match(vt), at = j[1].match(vt);
        return pt($, z) ? [ut, j[0]] : pt($, at) ? [ut, j[1]] : [ut, j[z != null && at != null ? 2 : 1]];
      }
      return [ut, wt];
    }
    function _t(I, $, j) {
      j == null && (j = {});
      var ut = "";
      switch (typeof I) {
        case "string":
          I == "m/d/yy" && j.dateNF ? ut = j.dateNF : ut = I;
          break;
        case "number":
          I == 14 && j.dateNF ? ut = j.dateNF : ut = (j.table != null ? j.table : w)[I], ut == null && (ut = j.table && j.table[m[I]] || w[m[I]]), ut == null && (ut = k[I] || "General");
          break;
      }
      if (v(ut, 0)) return q($, j);
      $ instanceof Date && ($ = B($, j.date1904));
      var O = bt(ut, $);
      if (v(O[1])) return q($, j);
      if ($ === !0) $ = "TRUE";
      else if ($ === !1) $ = "FALSE";
      else if ($ === "" || $ == null) return "";
      return mt(O[1], $, j, O[0]);
    }
    function Ft(I, $) {
      if (typeof $ != "number") {
        $ = +$ || -1;
        for (var j = 0; j < 392; ++j) {
          if (w[j] == null) {
            $ < 0 && ($ = j);
            continue;
          }
          if (w[j] == I) {
            $ = j;
            break;
          }
        }
        $ < 0 && ($ = 391);
      }
      return w[$] = I, $;
    }
    i.load = Ft, i._table = w, i.get_table = function() {
      return w;
    }, i.load_table = function($) {
      for (var j = 0; j != 392; ++j)
        $[j] !== void 0 && Ft($[j], j);
    }, i.init_table = b, i.format = _t;
  };
  n(e), typeof DO_NOT_EXPORT_SSF > "u" && (t.exports = e);
})(ks);
var Su = ks.exports;
const pr = /* @__PURE__ */ Wo(Su), eo = 864e5, Au = Date.UTC(1899, 11, 31), _u = Date.UTC(1904, 0, 1), ku = Date.UTC(1900, 2, 1), yi = 2958465, Mu = 1462;
function xi(t, e) {
  return t >= 0 && t < yi - (e ? Mu : 0) + 1;
}
function Ji(t, e) {
  const n = { date1904: e.date1904 };
  if (e.formatCode && e.formatCode.length <= 255)
    try {
      return pr.format(e.formatCode, t, n);
    } catch {
    }
  return pr.format("m/d/yyyy", t, n);
}
function Ms(t, e) {
  return e ? (t - _u) / eo : (t - Au) / eo + +(t >= ku);
}
function lr(t, e, n, r) {
  if (n === 0) return t;
  if (e === "days") return t + n;
  const { y: i, m: o, d: a } = pr.parse_date_code(t, { date1904: r }), s = new Date(Date.UTC(i, o - 1 + n * (e === "years" ? 12 : 1), 1)), l = s.getUTCFullYear(), c = s.getUTCMonth(), d = !r && l === 1900 && c === 1, u = d ? 29 : new Date(Date.UTC(l, c + 1, 0)).getUTCDate(), h = Math.min(Math.max(1, a), u);
  return d && h === 29 ? 60 : Ms(Date.UTC(l, c, h), r);
}
function Cu(t, e, n) {
  if (e === "days") return Math.floor(t);
  const { y: r, m: i } = pr.parse_date_code(Math.floor(t), { date1904: n });
  return Ms(Date.UTC(r, e === "years" ? 0 : i - 1, 1), n);
}
function no(t, e, n, r, i) {
  const o = n === "years" ? 365 : n === "months" ? 28 : 1, a = Math.max(1, Math.ceil((e - t) / (o * r * 100))), s = [];
  for (let l = 0; l <= 100; l++) {
    const c = lr(t, n, l * a * r, i);
    if (!(c <= e)) break;
    s.push(c);
  }
  return s;
}
function ro(t) {
  const { date1904: e } = t, n = t.baseTimeUnit ?? "days", r = (T) => Math.max(0, Cu(T, n, e)), i = t.serials.map((T) => T == null ? null : r(T)), o = i.flatMap((T, L) => T == null ? [] : [L]).sort((T, L) => t.serials[T] - t.serials[L]), a = i[o[0]], s = i[o[o.length - 1]];
  if (a == null || s == null) return;
  const l = t.min !== void 0 && xi(t.min, e) ? r(t.min) : void 0, c = t.max !== void 0 && xi(t.max, e) ? r(t.max) : void 0, d = Math.min(c ?? 1 / 0, l ?? a), u = Math.max(d, c ?? s), h = lr(d, n, -1, e), f = lr(u, n, 1, e), v = (T) => d === u ? l !== void 0 && c === void 0 ? { min: d, max: f } : c !== void 0 && l === void 0 ? { min: h, max: u } : { min: (d + h) / 2, max: (u + f) / 2 } : {
    min: T && l === void 0 ? (d + h) / 2 : d,
    max: T && c === void 0 ? (u + f) / 2 : u
  }, y = (T) => lr(T, n, 1, e) - T, x = t.majorTimeUnit ?? n, b = x === "years" ? 365 : x === "months" ? 30 : 1, w = Math.max(1, Math.ceil((u - d) / (5 * b))), m = Math.max(1, Math.min(yi, Math.floor(t.majorUnit ?? w))), A = no(d, u, x, m, e), k = Math.max(1, Math.min(yi, Math.floor(t.minorUnit ?? 1))), E = t.showMinorGridlines || t.minorTickMark && t.minorTickMark !== "none" ? no(d, u, t.minorTimeUnit ?? n, k, e).filter((T) => !A.includes(T)) : [];
  return { axis: t, serials: i, indices: o, domain: v, bandwidth: y, majorTicks: A, minorTicks: E };
}
const ii = /([^<]+)|<!--[\s\S]*?-->|<!\[CDATA\[([\s\S]*?)\]\]>|<\?xml\s+([^?]*)\?>|<\/([^\s/>]+)\s*>|<([^\s/>!?]+)((?:\s+[^\s=/>]+\s*=\s*(?:"[^"]*"|'[^']*'))*)\s*(\/?)>/gy, io = /([^\s=/>]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g, Eu = /&(amp|lt|gt|quot|apos|#38|#x26|#60|#x3C|#62|#x3E|#34|#x22|#39|#x27);/g, Tu = /&(amp|lt|gt|quot|apos|#x[0-9a-fA-F]+|#\d+);/g, ai = {
  amp: "&",
  "#38": "&",
  "#x26": "&",
  lt: "<",
  "#60": "<",
  "#x3C": "<",
  gt: ">",
  "#62": ">",
  "#x3E": ">",
  quot: '"',
  "#34": '"',
  "#x22": '"',
  apos: "'",
  "#39": "'",
  "#x27": "'"
};
function Lu(t, e = !1) {
  if (!t.startsWith("<")) return null;
  const n = t.replace(/\r\n?/g, `
`), r = { tag: "", children: [], text: "" }, i = [r];
  ii.lastIndex = 0;
  let o = 0;
  try {
    for (; o < n.length; ) {
      const a = ii.exec(n);
      if (!a || a.index !== o) return null;
      o = ii.lastIndex;
      const s = i[i.length - 1];
      if (a[1] !== void 0)
        i.length > 1 && (s.text += a[1]);
      else if (a[2] !== void 0)
        Qn(s, e), s.children.push({ "#text": a[2] });
      else if (a[3] !== void 0) {
        Qn(s, e);
        const l = { "?xml": [{ "#text": "" }] };
        l[":@"] = ao(a[3], e), s.children.push(l);
      } else if (a[4] !== void 0) {
        if (i.length === 1 || s.tag !== a[4]) return null;
        Qn(s, e), i.pop();
      } else if (a[5] !== void 0) {
        const l = a[5];
        if (l === ":@" || l === "#text" || l in Object.prototype || l === "prototype") return null;
        Qn(s, e);
        const c = [], d = {};
        if (Es(d, l, c), a[6].trim() && (d[":@"] = ao(a[6], e)), s.children.push(d), !a[7]) {
          if (i.length > 101) return null;
          i.push({ tag: l, children: c, text: "" });
        }
      }
    }
    return i.length === 1 ? r.children : null;
  } catch {
    return null;
  }
}
function Qn(t, e) {
  t.text && (t.children.push({ "#text": Cs(t.text, e) }), t.text = "");
}
function ao(t, e) {
  const n = {};
  io.lastIndex = 0;
  let r;
  for (; r = io.exec(t); ) {
    if (r[1] in Object.prototype || r[1] === "prototype") throw new Error("Reserved XML attribute");
    Es(n, r[1], Cs(r[2] ?? r[3], e));
  }
  return n;
}
function Cs(t, e) {
  return t.includes("&") ? e ? t.replace(Tu, (n, r) => {
    if (ai[r]) return ai[r];
    const i = r[1] === "x", o = Number.parseInt(r.slice(i ? 2 : 1), i ? 16 : 10);
    return o === 9 || o === 10 || o === 13 || o >= 32 && o <= 55295 || o >= 57344 && o <= 65533 || o >= 65536 && o <= 1114111 ? String.fromCodePoint(o) : n;
  }) : t.replace(Eu, (n, r) => ai[r]) : t;
}
function Es(t, e, n) {
  e === "__proto__" ? Object.defineProperty(t, e, { value: n, enumerable: !0, writable: !0, configurable: !0 }) : t[e] = n;
}
let Fu, Nu;
function Zi(t, e = /* @__PURE__ */ new Map()) {
  const n = Object.keys(t).find((s) => s !== ":@" && !s.startsWith("?") && Array.isArray(t[s]));
  if (!n) return;
  const r = t[":@"] ?? {};
  let i = e;
  const o = Object.entries(r).filter(([s, l]) => (s === "xmlns" || s.startsWith("xmlns:")) && typeof l == "string");
  if (o.length) {
    const s = new Map(e);
    for (const [l, c] of o) s.set(l.slice(6), c);
    i = s;
  }
  const a = n.indexOf(":");
  return {
    name: n.slice(a + 1),
    namespace: i.get(a < 0 ? "" : n.slice(0, a)),
    attributes: r,
    bindings: i,
    entries: t[n]
  };
}
function Ee(t) {
  return t.entries.flatMap((e) => {
    const n = Zi(e, t.bindings);
    return n ? [n] : [];
  });
}
function Ht(t, e, n = [t.namespace]) {
  return Ee(t).filter((r) => r.name === e && n.includes(r.namespace));
}
function Ts(t) {
  return t?.map((e) => Zi(e)).find((e) => e?.name === "sld" && (e.namespace === "http://schemas.openxmlformats.org/presentationml/2006/main" || e.namespace === "http://purl.oclc.org/ooxml/presentationml/main"));
}
const Ru = /* @__PURE__ */ new WeakMap(), Bu = /* @__PURE__ */ new WeakMap(), oo = /* @__PURE__ */ new WeakMap();
function qi(t, e = !1) {
  const n = e ? Bu : Ru;
  let r = n.get(t);
  return r || (r = t.async("text").then((i) => {
    const o = Lu(i, e);
    if (o) return o;
    const a = () => import("./fxp-DyyLVfqt.js").then((l) => l.f).then(({ XMLParser: l }) => new l({
      preserveOrder: !0,
      ignoreAttributes: !1,
      attributeNamePrefix: "",
      parseTagValue: !1,
      trimValues: !1,
      parseAttributeValue: !1,
      // The runtime accepts a name map. An empty map enables numeric references only.
      htmlEntities: e ? {} : !1
    }));
    return (e ? Nu ??= a() : Fu ??= a()).then((l) => l.parse(i));
  }), n.set(t, r)), r;
}
function Ls(t) {
  let e = oo.get(t);
  return e || (e = qi(t).then(Fs), oo.set(t, e)), e;
}
async function wn(t, e) {
  const n = t.xml(e);
  return n ? Ls(n) : null;
}
async function gr(t, e, n = !1) {
  const r = t.xml(e);
  return r ? qi(r, n) : null;
}
async function Sn(t, e) {
  const n = t.xml(e);
  return n ? { xml: await Ls(n), ordered: await qi(n) } : { xml: null, ordered: null };
}
function Fs(t) {
  const e = {};
  let n;
  for (const r of t) {
    let i;
    for (const l in r)
      if (l !== ":@" && Object.prototype.hasOwnProperty.call(r, l)) {
        i = l;
        break;
      }
    if (!i) continue;
    if (i === "#text") {
      n = n === void 0 ? r[i] : String(n) + String(r[i]);
      continue;
    }
    if (!Array.isArray(r[i])) continue;
    const o = Fs(r[i]), a = r[":@"];
    let s = o;
    if (a)
      for (const l in a)
        Object.prototype.hasOwnProperty.call(a, l) && oi(o, l, a[l]);
    else {
      let l = 0;
      for (const c in o)
        if (Object.prototype.hasOwnProperty.call(o, c) && ++l === 2) break;
      l === 0 ? s = "" : l === 1 && o["#text"] !== void 0 && (s = o["#text"]);
    }
    if (Object.prototype.hasOwnProperty.call(e, i) && e[i] !== void 0) {
      const l = e[i];
      Array.isArray(l) ? l.push(s) : oi(e, i, [l, s]);
    } else oi(e, i, s);
  }
  return n !== void 0 && (typeof n != "string" || n.length) && (e["#text"] = n), e;
}
function oi(t, e, n) {
  e === "__proto__" ? Object.defineProperty(t, e, { value: n, enumerable: !0, writable: !0, configurable: !0 }) : t[e] = n;
}
const Ns = "http://schemas.openxmlformats.org/officeDocument/2006/relationships", Rs = "http://purl.oclc.org/ooxml/officeDocument/relationships", Iu = "http://schemas.microsoft.com/office/2018/10/relationships", mr = "http://schemas.microsoft.com/office/powerpoint/2018/8/main", Du = "http://schemas.microsoft.com/office/powerpoint/2022/03/main", Bs = "http://schemas.microsoft.com/office/powerpoint/2022/08/main", vi = [
  "http://schemas.openxmlformats.org/presentationml/2006/main",
  "http://purl.oclc.org/ooxml/presentationml/main"
], so = [
  "http://schemas.openxmlformats.org/drawingml/2006/main",
  "http://purl.oclc.org/ooxml/drawingml/main"
], Pu = "http://schemas.microsoft.com/office/powerpoint/2012/main", yr = "http://schemas.microsoft.com/office/drawing/2013/main/command", Is = "http://schemas.microsoft.com/office/powerpoint/2013/main/command", $u = /* @__PURE__ */ new Set(["spMk", "grpSpMk", "picMk", "cxnSpMk", "graphicFrameMk", "inkMk"]);
function ju(t, e, n) {
  const r = /* @__PURE__ */ new Map(), i = (o, a) => {
    let s = r.get(o);
    if (!s) {
      const l = o === "modern" ? "authors" : "commentAuthors", c = e.find((d) => lo(d.type, l) === o);
      s = c ? gr(t, c.target, o === "modern").then((d) => {
        const u = bi(d, o, "authorLst", "cmAuthorLst");
        if (!u) throw new Error("Invalid comment author part");
        const h = /* @__PURE__ */ new Map();
        for (const f of Ht(u, o === "modern" ? "author" : "cmAuthor")) {
          const v = Vt(f.attributes.id), y = o === "legacy" ? Ce(v) : v;
          y && h.set(y.toLowerCase(), {
            id: y,
            name: Vt(f.attributes.name),
            initials: Vt(f.attributes.initials)
          });
        }
        return h;
      }).catch((d) => (co(n, d), a.push(`Unable to read ${o} PowerPoint comment authors.`), /* @__PURE__ */ new Map())) : Promise.resolve(/* @__PURE__ */ new Map()), r.set(o, s);
    }
    return s;
  };
  return async (o, a, s, l) => {
    const c = o.flatMap((f) => {
      const v = lo(f.type, "comments");
      return v ? [{ ...f, format: v }] : [];
    });
    if (c.length === 0) return [];
    const d = Ou(a), u = /* @__PURE__ */ new Set();
    return (await Promise.all(c.map(async ({ id: f, target: v, format: y }) => {
      if (y === "modern" && d.size && !d.has(f) || u.has(v)) return [];
      u.add(v);
      try {
        const x = bi(await gr(t, v, y === "modern"), y, "cmLst", "cmLst");
        if (!x) throw new Error("Invalid comment part");
        const b = Ht(x, "cm");
        if (!b.length) return [];
        const w = await i(y, l);
        return y === "modern" ? Gu(b, w, v) : Wu(b, w, v);
      } catch (x) {
        return co(n, x), l.push(`Unable to read ${y} PowerPoint comments for ${s}.`), [];
      }
    }))).flat();
  };
}
function lo(t, e) {
  if (e !== "commentAuthors" && t === `${Iu}/${e}`) return "modern";
  if (e !== "authors" && [Ns, Rs].some((n) => t === `${n}/${e}`)) return "legacy";
}
function co(t, e) {
  if (Zt(t), e instanceof Error && e.name === "AbortError") throw e;
}
function bi(t, e, n, r) {
  for (const i of t ?? []) {
    const o = Zi(i);
    if (e === "modern" ? o?.name === n && o.namespace === mr : o?.name === r && vi.some((a) => a === o.namespace)) return o;
  }
}
function Ou(t) {
  const e = /* @__PURE__ */ new Set(), n = bi(t, "legacy", "sld", "sld");
  if (!n) return e;
  const r = Ht(n, "extLst");
  for (; r.length; ) {
    const i = r.pop();
    if (i.namespace === mr && i.name === "commentRel")
      for (const [o, a] of Object.entries(i.attributes)) {
        const s = o.indexOf(":"), l = i.bindings.get(o.slice(0, s)), c = Vt(a);
        s >= 0 && o.slice(s + 1) === "id" && c && (l === Ns || l === Rs) && e.add(c);
      }
    else
      for (const o of Ee(i)) r.push(o);
  }
  return e;
}
function Ds(t) {
  return t.entries.map((e) => typeof e["#text"] == "string" ? e["#text"] : "").join("");
}
function Hu(t) {
  const e = Ht(t, "txBody")[0];
  return e ? Ht(e, "p", so).map((n) => Ee(n).map((r) => so.some((i) => i === r.namespace) ? r.name === "br" ? `
` : r.name === "r" || r.name === "fld" ? Ht(r, "t").map(Ds).join("") : "" : "").join("")).join(`
`) : "";
}
function Vt(t) {
  return typeof t == "string" && t.trim() || void 0;
}
function Ce(t) {
  const e = Vt(t);
  return e && /^\+?\d+$/.test(e) && Number(e) <= 4294967295 ? String(Number(e)) : void 0;
}
function vn(t, e) {
  return t ? e.get(t.toLowerCase()) ?? { id: t } : void 0;
}
function Xe(t, e) {
  const n = Vt(t);
  if (!n || !/^\d{4,}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?(?:Z|[+-]\d\d:\d\d)?$/.test(n)) return;
  const r = /(?:Z|[+-]\d\d:\d\d)$/.test(n), i = Date.parse(r ? n : n + "Z");
  if (!Number.isFinite(i)) return;
  const o = Number(Vt(e));
  return !r && Number.isInteger(o) && Math.abs(o) <= 1440 ? new Date(i + o * 6e4).toISOString() : n;
}
function Ps(t, e) {
  const n = Ht(t, "pos")[0]?.attributes, r = Number(Vt(n?.x)), i = Number(Vt(n?.y));
  if (!(!Number.isFinite(r) || !Number.isFinite(i)))
    return e === "legacy" ? { x: r / 6, y: i / 6 } : { x: Bt(r), y: Bt(i) };
}
function $s(t) {
  const e = Vt(t);
  if (e === void 0) return;
  const n = Number(e.replace(/%$/, "")) / (e.endsWith("%") ? 1 : 1e3);
  return n >= 0 && n <= 100 ? n : void 0;
}
function zu(t, e) {
  const n = /* @__PURE__ */ new Map();
  for (const r of t)
    if (!(r.name !== "reactions" || r.namespace !== Du))
      for (const i of Ht(r, "rxn")) {
        const o = Vt(i.attributes.type);
        if (o)
          for (const a of Ht(i, "instance")) {
            const s = vn(Vt(a.attributes.authorId), e);
            if (!s) continue;
            let l = n.get(o);
            l || n.set(o, l = { type: o, instances: [] }), l.instances.push({ author: s, created: Xe(a.attributes.time) });
          }
      }
  return [...n.values()];
}
function Xu(t, e) {
  const n = Vt(t.attributes.id);
  if (!n) return;
  const r = Ee(t).filter((c) => c.namespace === Bs), i = r.find((c) => c.name === "atrbtn"), o = r.find((c) => c.name === "anchr"), a = {
    id: n,
    created: Xe(t.attributes.time),
    author: vn(Vt(i?.attributes.authorId), e),
    commentId: o && Vt(Ht(o, "comment")[0]?.attributes.id)
  }, s = r.find((c) => !["atrbtn", "anchr", "extLst"].includes(c.name)), l = s?.attributes ?? {};
  switch (s?.name) {
    case "add":
      return { ...a, kind: "created" };
    case "asgn":
      return { ...a, kind: "assigned", assignee: vn(Vt(l.authorId), e) };
    case "title":
      return { ...a, kind: "title", title: typeof l.val == "string" ? l.val : void 0 };
    case "date":
      return { ...a, kind: "schedule", startDate: Xe(l.stDt), dueDate: Xe(l.endDt) };
    case "pcntCmplt":
      return { ...a, kind: "progress", complete: $s(l.val) };
    case "unasgnAll":
      return { ...a, kind: "unassigned" };
    case "undo":
      return { ...a, kind: "undo", eventId: Vt(l.id) };
    default:
      return { ...a, kind: "unknown" };
  }
}
function Yu(t, e, n) {
  const r = Vt(t.title), i = Vt(t.assignedTo)?.split(/\s+/).map((c) => vn(c, n)), o = Xe(t.startDate), a = Xe(t.dueDate), s = $s(t.complete), l = [];
  for (const c of e)
    if (!(c.name !== "taskDetails" || c.namespace !== Bs))
      for (const d of Ht(c, "history"))
        for (const u of Ht(d, "event")) {
          const h = Xu(u, n);
          h && l.push(h);
        }
  if (r || i || o || a || s !== void 0 || l.length)
    return { title: r, assignedTo: i, startDate: o, dueDate: a, complete: s, ...l.length ? { history: l } : {} };
}
function Gu(t, e, n) {
  const r = (o, a) => {
    const s = o.attributes, l = s.status === "closed" || s.status === "resolved" ? s.status : "active", c = Ht(o, "extLst", [mr, ...vi]).flatMap((h) => Ht(h, "ext", vi)).flatMap(Ee), d = zu(c, e), u = Yu(s, c, e);
    return {
      id: Vt(s.id) ?? a,
      text: Hu(o),
      status: l,
      author: vn(Vt(s.authorId), e),
      created: Xe(s.created),
      ...d.length ? { reactions: d } : {},
      ...u ? { task: u } : {}
    };
  }, i = (o) => o.text.trim() || o.reactions?.length || o.task;
  return t.flatMap((o, a) => {
    const s = r(o, `${n}#${a}`), l = Ee(o), c = l.find((x) => x.name === "replyLst" && x.namespace === mr), d = c ? Ht(c, "reply").map((x, b) => ({
      ...r(x, `${s.id}#${b}`),
      replyTo: s.id
    })).filter(i) : [];
    if (!i(s) && !d.length) return [];
    const u = Ps(o, "modern"), h = (x, b) => l.filter((w) => w.name === x && w.namespace === b), f = [...h("txMkLst", yr), ...h("deMkLst", yr), ...h("sldMkLst", Is)], [v, ...y] = f.map(Uu);
    return [{
      ...s,
      anchor: { ...v ?? { kind: "unknown" }, position: u },
      ...y.length ? { additionalAnchors: y } : {},
      ...d.length ? { replies: d } : {}
    }];
  });
}
function Uu(t) {
  const e = { kind: t.name === "txMkLst" ? "text" : t.name === "deMkLst" ? "shape" : "slide" }, n = Ee(t);
  for (const [c, d] of [["slide", "sldMk"], ["master", "sldMasterMk"], ["layout", "sldLayoutMk"]]) {
    const u = n.find((h) => h.name === d && h.namespace === Is)?.attributes;
    u && (e[c] = { id: Ce(u.sldId), creationId: Ce(u.cId) });
  }
  const r = n.filter((c) => c.namespace === yr && $u.has(c.name)).at(-1), i = Ce(r?.attributes.id), o = Vt(r?.attributes.creationId)?.toLowerCase();
  (i || o) && (e.drawing = { id: i, creationId: o });
  const a = e.kind === "text" ? n.find((c) => c.name === "txMk" && c.namespace === yr) : void 0, s = Ce(a?.attributes.cp), l = a?.attributes.len === void 0 ? "0" : Ce(a.attributes.len);
  if (a && s !== void 0 && l !== void 0) {
    const c = Ht(a, "context")[0]?.attributes, d = Ce(c?.len), u = Ce(c?.hash);
    e.textRange = {
      offset: Number(s),
      length: Number(l),
      ...d && d !== "0" ? { contextLength: Number(d) } : {},
      ...u !== void 0 ? { contextHash: Number(u) } : {}
    };
  }
  return e;
}
function uo(t) {
  const e = Ce(t?.authorId), n = Ce(t?.idx);
  return e !== void 0 && n !== void 0 ? `${e}:${n}` : void 0;
}
function Wu(t, e, n) {
  const r = t.flatMap((l, c) => {
    const d = Ht(l, "text").map(Ds).join("");
    if (!d.trim()) return [];
    const u = Ht(l, "extLst")[0], h = u && Ht(u, "ext").flatMap((v) => Ht(v, "threadingInfo", [Pu]))[0], f = h && Ht(h, "parentCm")[0];
    return [{
      id: uo(l.attributes) ?? `${n}#${c}`,
      text: d,
      author: vn(Ce(l.attributes.authorId), e),
      created: Xe(l.attributes.dt, h?.attributes.timeZoneBias),
      replyTo: uo(f?.attributes),
      anchor: { kind: "slide", position: Ps(l, "legacy") }
    }];
  }), i = new Map(r.map((l) => [l.id, l])), o = /* @__PURE__ */ new Map(), a = (l) => {
    const c = /* @__PURE__ */ new Set();
    let d = l;
    for (; !o.has(d); ) {
      if (c.has(d)) {
        o.set(d, null);
        break;
      }
      const h = d.replyTo && i.get(d.replyTo);
      if (!h) {
        o.set(d, d);
        break;
      }
      c.add(d), d = h;
    }
    const u = o.get(d) ?? null;
    for (const h of c) o.set(h, u);
    return u ?? l;
  }, s = [];
  for (const l of r) {
    const c = a(l);
    if (c === l) s.push(l);
    else {
      const { anchor: d, ...u } = l;
      (c.replies ??= []).push(u);
    }
  }
  return s;
}
const Vu = "http://schemas.openxmlformats.org/markup-compatibility/2006", Ki = "http://schemas.microsoft.com/office/powerpoint/", Ju = Ki + "2010/main", Zu = { h: 36e5, min: 6e4, s: 1e3, ms: 1, µs: 1e-3, ns: 1e-6 };
function qu(t) {
  const e = Ts(t);
  if (!e) return;
  const n = Ht(e, "transition")[0];
  if (n) return tr(n);
  for (const r of Ht(e, "AlternateContent", [Vu])) {
    const i = Ht(r, "Choice").find((c) => {
      const d = c.attributes.Requires;
      return typeof d == "string" && d.trim().split(/\s+/).every((u) => c.bindings.get(u)?.startsWith(Ki));
    }), o = Ht(r, "Fallback")[0], a = (c) => c && Ht(c, "transition", [e.namespace])[0], s = a(i), l = a(o);
    if (s) return { ...tr(s), ...l ? { fallback: tr(l) } : {} };
    if (l) return tr(l);
  }
}
function tr(t) {
  const e = Ee(t).find((d) => d.name !== "sndAc" && d.name !== "extLst" && (d.namespace === t.namespace || d.namespace?.startsWith(Ki))), { advClick: n, advTm: r, spd: i } = t.attributes, o = Object.entries(t.attributes).find(([d]) => d.endsWith(":dur") && t.bindings.get(d.slice(0, -4)) === Ju)?.[1], a = typeof o == "string" && /^(\d+(?:\.\d+)?)(h|min|s|ms|µs|ns)?$/.exec(o.trim()), s = a ? Number(a[1]) * Zu[a[2] ?? "ms"] : void 0, l = typeof r == "string" && /^\+?\d+$/.test(r.trim()) ? Number(r) : void 0, c = e?.attributes.thruBlk;
  return {
    effect: e?.name,
    direction: typeof e?.attributes.dir == "string" ? e.attributes.dir : void 0,
    speed: i === "fast" || i === "med" || i === "slow" ? i : void 0,
    durationMs: Number.isFinite(s) ? s : void 0,
    throughBlack: typeof c == "string" ? c === "1" || c === "true" : void 0,
    advanceOnClick: n !== "0" && n !== "false",
    advanceAfterMs: l !== void 0 && l <= 4294967295 ? l : void 0
  };
}
const fe = (t, e) => Ht(t, e)[0], nn = (t, e) => {
  const n = fe(t, e);
  return n ? Ee(n).filter((r) => r.namespace === t.namespace) : [];
}, rn = (t) => typeof t == "string" && /^\d+$/.test(t) && Number.isSafeInteger(Number(t)) ? Number(t) : void 0, Ku = ["http://schemas.openxmlformats.org/drawingml/2006/main", "http://purl.oclc.org/ooxml/drawingml/main"];
function Qu(t, e) {
  const n = Ts(t), r = n && fe(n, "timing"), i = r && js(nn(r, "tnLst"));
  if (!i) return [];
  const o = /* @__PURE__ */ new Map();
  return e.forEach((a, s) => {
    const l = a.sourceDrawing?.id, c = a.kind === "shape" || a.kind === "text" ? a.textFrame?.paragraphs.length : void 0;
    for (const d of /* @__PURE__ */ new Set([l, ...a.sourceGroups?.map((u) => u.id) ?? []])) {
      if (!d) continue;
      const u = o.get(d) ?? {
        itemIndexes: [],
        paragraphCount: d === l ? c : void 0,
        chart: d === l && a.kind === "chart" ? a : void 0
      };
      u.itemIndexes.push(s), o.set(d, u);
    }
  }), nn(i, "childTnLst").flatMap((a) => {
    const s = fe(a, "cTn");
    if (!s) return [];
    const l = nn(s, "stCondLst"), c = l.some((u) => u.attributes.evt === "onBegin" && fe(u, "tn")?.attributes.val === i.attributes.id), d = Os(s, rn(l[0]?.attributes.delay) ?? 0, o);
    return d.sort((u, h) => u.delayMs - h.delayMs), d.length ? [{ onClick: !c, effects: d }] : [];
  });
}
function js(t) {
  for (const e of t) {
    const n = fe(e, "cTn");
    if (!n || n.attributes.nodeType === "interactiveSeq") continue;
    if (n.attributes.nodeType === "mainSeq") return n;
    const r = js(nn(n, "childTnLst"));
    if (r) return r;
  }
}
function Os(t, e, n) {
  const r = nn(t, "childTnLst");
  if (t.attributes.nodeType === "interactiveSeq" || t.attributes.repeatCount || t.attributes.repeatDur || t.attributes.autoRev === "1" || t.attributes.autoRev === "true" || fe(t, "iterate")) return [];
  if (["clickEffect", "withEffect", "afterEffect"].includes(String(t.attributes.nodeType))) {
    const i = r.filter((a) => a.name === "animEffect");
    return (i.length ? i : r.every((a) => a.name === "set") ? r : []).flatMap((a) => {
      const s = th(a, e, n);
      return s ? [s] : [];
    });
  }
  return r.flatMap((i) => {
    const o = fe(i, "cTn");
    if (!o || i.name !== "par") return [];
    const a = Hs(o);
    return a === void 0 ? [] : Os(o, e + a, n);
  });
}
function Hs(t) {
  const e = nn(t, "stCondLst");
  if (!e.length) return 0;
  const n = e.flatMap((r) => {
    const i = rn(r.attributes.delay);
    return r.attributes.evt === void 0 && !Ee(r).length && i !== void 0 ? [i] : [];
  });
  return n.length ? Math.min(...n) : void 0;
}
function th(t, e, n) {
  const r = fe(t, "cBhvr"), i = r && fe(r, "cTn"), o = r && fe(r, "tgtEl"), a = o && fe(o, "spTgt");
  if (!i || !a) return;
  const s = String(a.attributes.spid ?? "").replace(/^0+(?=\d)/, ""), l = n.get(s), c = Hs(i), d = rn(i.attributes.dur);
  if (!l || c === void 0 || d === void 0) return;
  const { itemIndexes: u, paragraphCount: h } = l;
  let f, v;
  const y = Ee(a);
  if (y.length) {
    const [b] = y;
    if (y.length !== 1 || b.namespace !== a.namespace || u.length !== 1) return;
    if (b.name === "graphicEl" && l.chart) {
      const w = Ht(b, "chart", Ku)[0];
      if (v = w && eh(l.chart, w), !v) return;
    } else if (b.name === "txEl" && h) {
      const w = fe(b, "pRg"), m = rn(w?.attributes.st), A = rn(w?.attributes.end);
      if (m === void 0 || A === void 0 || A < m || A >= h) return;
      f = { start: m, end: A };
    } else return;
  }
  const x = { targetId: s, itemIndexes: u, delayMs: e + c, ...f ? { paragraphs: f } : {}, ...v ? { chart: v } : {} };
  if (t.name === "set") {
    const b = nn(r, "attrNameLst")[0], w = fe(t, "to"), m = w && fe(w, "strVal")?.attributes.val;
    if (b?.entries[0]?.["#text"] === "style.visibility" && (m === "visible" || m === "hidden"))
      return { ...x, effect: "appear", enter: m === "visible", durationMs: 0 };
  } else {
    const { transition: b, filter: w } = t.attributes;
    if (b !== "in" && b !== "out") return;
    const m = b === "in";
    if (w === "fade") return { ...x, effect: "fade", enter: m, durationMs: d };
    const A = typeof w == "string" && /^wipe\((up|down|left|right)\)$/.exec(w);
    if (A && !v && u.length === 1)
      return { ...x, effect: "wipe", enter: m, direction: A[1], durationMs: d };
  }
}
function eh(t, e) {
  const { bldStep: n, seriesIdx: r, categoryIdx: i } = e.attributes;
  if (n === "allPts" || n === "gridLegend") return { step: n };
  const o = n === "ptInCategory" || n === "ptInSeries";
  if (!o && n !== "series" && n !== "category") return;
  let a;
  if (o || n === "series") {
    const c = rn(r);
    if (c === void 0) return;
    const d = t.series.findIndex((u) => u.sourceIndex === c);
    if (a = d >= 0 ? d : c, !t.series[a] || d < 0 && t.series[a].sourceIndex !== void 0) return;
  }
  if (n === "series") return { step: n, seriesIndex: a };
  const s = rn(i);
  if (s === void 0) return;
  let l = !1;
  for (const [c, d] of t.series.entries()) {
    if (a !== void 0 && a !== c || s >= d.values.length) continue;
    const u = t.plotGroups?.find((h) => h.seriesIndices.includes(c))?.chartType ?? t.chartType;
    if (u === "area" || (u === "line" || u === "scatter") && d.line !== null) return;
    l = !0;
  }
  return l ? { step: n, seriesIndex: a, categoryIndex: s } : void 0;
}
let ho = 0;
function be(t) {
  return ho += 1, `${t}-${ho}`;
}
const Xt = {
  slideMaster: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster",
  slideLayout: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout",
  notesSlide: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesSlide",
  notesMaster: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesMaster",
  tableStyles: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/tableStyles",
  theme: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme",
  image: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image",
  video: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/video",
  audio: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/audio",
  media: "http://schemas.microsoft.com/office/2007/relationships/media",
  hyperlink: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink",
  slide: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide",
  diagramData: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/diagramData",
  diagramDrawing: "http://schemas.microsoft.com/office/2007/relationships/diagramDrawing",
  chart: "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart"
}, nh = new Set(["oleObject", "package"].flatMap((t) => [
  `http://schemas.openxmlformats.org/officeDocument/2006/relationships/${t}`,
  `http://purl.oclc.org/ooxml/officeDocument/relationships/${t}`
])), rh = [Xt.image, "http://purl.oclc.org/ooxml/officeDocument/relationships/image"], Qt = {
  name: "Default",
  colors: {
    dk1: "#111827",
    lt1: "#FFFFFF",
    dk2: "#334155",
    lt2: "#F8FAFC",
    accent1: "#2563EB",
    accent2: "#F97316",
    accent3: "#10B981",
    accent4: "#F59E0B",
    accent5: "#8B5CF6",
    accent6: "#0EA5E9",
    hlink: "#2563EB",
    folHlink: "#8B5CF6"
  },
  fonts: {
    major: "Aptos",
    minor: "Calibri",
    majorScripts: {},
    minorScripts: {}
  }
}, xr = {
  bg1: "lt1",
  tx1: "dk1",
  bg2: "lt2",
  tx2: "dk2",
  accent1: "accent1",
  accent2: "accent2",
  accent3: "accent3",
  accent4: "accent4",
  accent5: "accent5",
  accent6: "accent6",
  hlink: "hlink",
  folHlink: "folHlink"
}, Qi = {
  offsetX: 0,
  offsetY: 0,
  scaleX: 1,
  scaleY: 1,
  rotation: 0,
  flipH: !1,
  flipV: !1,
  matrix: { a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 },
  groupPath: [],
  fill: void 0
}, wi = "­", Si = "‑";
function $n() {
  return {
    fills: [],
    backgroundFills: [],
    lines: [],
    effects: []
  };
}
async function ih(t, e = {}) {
  const n = await bu(t, e), r = [], i = await oh(n), o = await wn(n, "ppt/presentation.xml");
  if (!o?.["p:presentation"])
    throw new Error("Invalid PPTX: presentation.xml is missing.");
  const a = await An(n, "ppt/_rels/presentation.xml.rels"), s = {
    masters: /* @__PURE__ */ new Map(),
    layouts: /* @__PURE__ */ new Map(),
    themes: /* @__PURE__ */ new Map(),
    notesBodies: /* @__PURE__ */ new Map(),
    readComments: ju(n, Object.values(a).filter(Xn), e.signal),
    tableStylesPath: ea(a, "tableStyles")?.target,
    media: {}
  }, l = o["p:presentation"];
  s.presentationDefaultTextStyle = Ct(l["p:defaultTextStyle"]);
  const c = l["p:sldSz"], d = {
    width: Bt(At(c?.cx, 9144e3)),
    height: Bt(At(c?.cy, 5143500))
  }, u = Tt(l["p:sldIdLst"]?.["p:sldId"]), h = Object.fromEntries(
    u.flatMap((m, A) => {
      const k = m["r:id"], E = k ? a[k] : void 0;
      return E ? [[E.target, A]] : [];
    })
  ), f = [];
  let v = Qt, y;
  try {
    for (const m of u) {
      const A = m["r:id"];
      if (!A)
        continue;
      const k = a[A];
      if (!k) {
        r.push(`Missing relationship ${A} in presentation.xml.rels.`);
        continue;
      }
      const E = [], T = await ch(
        n,
        k.target,
        d,
        i,
        s,
        E,
        h,
        e.signal,
        e.deferSlideMedia && f.length > 0
      );
      Zt(e.signal), v = T.theme, r.push(...E), f.push({
        ...T.slide,
        sourceSlide: { ...T.slide.sourceSlide, id: Pr(m.id) },
        index: f.length
      });
    }
    y = await lh(n, f, l, a, d, i, s, e.signal);
  } finally {
    s.metafileDecoder?.destroy();
  }
  Zt(e.signal);
  const x = {
    size: d,
    theme: v,
    slides: f,
    media: s.media,
    warnings: r,
    ...y?.length ? { commentSources: y } : {}
  }, b = ah(n, l, a), w = e.deferSlideMedia ? e0(n, i, s.media, e.signal) : void 0;
  return w && n.clearCache(), { presentation: x, embeddedFonts: b, readSlideMedia: w };
}
function ah(t, e, n) {
  const r = /* @__PURE__ */ new Map(), i = /* @__PURE__ */ new Set();
  for (const o of Tt(e["p:embeddedFontLst"]?.["p:embeddedFont"])) {
    const a = o["p:font"]?.typeface;
    if (typeof a != "string" || !a.trim()) continue;
    const s = a.trim().toLowerCase();
    let l = r.get(s);
    l || r.set(s, l = { family: s, faces: [] });
    for (const c of ["regular", "bold", "italic", "boldItalic"]) {
      const d = o[`p:${c}`]?.["r:id"];
      if (typeof d != "string" || !Object.prototype.hasOwnProperty.call(n, d)) continue;
      const u = n[d];
      if (ga(u.target, u.targetMode) || !/^http:\/\/(?:schemas\.openxmlformats\.org\/officeDocument\/2006|purl\.oclc\.org\/ooxml\/officeDocument)\/relationships\/font$/.test(u.type)) continue;
      const h = t.file(u.target), f = JSON.stringify([s, c]);
      !h || i.has(f) || (i.add(f), l.faces.push({ entry: h, descriptors: {
        weight: c.startsWith("bold") ? "700" : "400",
        style: c === "italic" || c === "boldItalic" ? "italic" : "normal"
      } }));
    }
  }
  return [...r.values()];
}
async function oh(t) {
  const n = (await wn(t, "[Content_Types].xml"))?.Types, r = {}, i = {};
  for (const o of Tt(n?.Override))
    r[String(o.PartName ?? "").replace(/^\//, "")] = String(o.ContentType ?? "");
  for (const o of Tt(n?.Default))
    i[String(o.Extension ?? "")] = String(o.ContentType ?? "");
  return { overrides: r, defaults: i };
}
async function An(t, e) {
  const r = (await wn(t, e))?.Relationships, i = Tt(r?.Relationship), o = {}, a = Qf(e);
  for (const s of i) {
    const l = s.TargetMode ? String(s.TargetMode) : void 0, c = String(s.Target ?? "");
    o[String(s.Id)] = {
      id: String(s.Id),
      type: String(s.Type),
      target: ga(c, l) ? c : hu(a, c),
      targetMode: l
    };
  }
  return o;
}
async function sh(t, e, n) {
  const r = n.themes.get(e);
  if (r)
    return r;
  const i = (async () => {
    const { xml: o, ordered: a } = await Sn(t, e), s = o?.["a:theme"];
    if (!s)
      return {
        theme: Qt,
        formatScheme: $n()
      };
    const l = s["a:themeElements"], c = a ? Gt(a, "a:theme") : void 0, d = c ? Gt(c, "a:themeElements") : void 0, u = l?.["a:clrScheme"], h = l?.["a:fontScheme"], f = sf(
      l?.["a:fmtScheme"],
      d ? Gt(d, "a:fmtScheme") : void 0
    ), v = { ...Qt.colors };
    if (u)
      for (const y of Object.keys(v)) {
        const x = u[`a:${y}`];
        if (!x)
          continue;
        const b = x["a:srgbClr"], w = x["a:sysClr"];
        b?.val ? v[y] = `#${String(b.val)}`.toUpperCase() : w?.lastClr && (v[y] = `#${String(w.lastClr)}`.toUpperCase());
      }
    return {
      theme: {
        name: typeof s.name == "string" ? s.name : Qt.name,
        colors: v,
        fonts: {
          major: h?.["a:majorFont"]?.["a:latin"]?.typeface ? String(h["a:majorFont"]["a:latin"].typeface) : Qt.fonts.major,
          minor: h?.["a:minorFont"]?.["a:latin"]?.typeface ? String(h["a:minorFont"]["a:latin"].typeface) : Qt.fonts.minor,
          majorScripts: fo(h?.["a:majorFont"]),
          minorScripts: fo(h?.["a:minorFont"])
        }
      },
      formatScheme: f
    };
  })();
  return n.themes.set(e, i), i;
}
async function ta(t, e) {
  if (e.tableStyles)
    return e.tableStyles;
  const n = (async () => {
    const i = (await wn(t, e.tableStylesPath ?? "ppt/tableStyles.xml"))?.["a:tblStyleLst"];
    if (!i)
      return {
        styles: {}
      };
    const o = {};
    for (const a of Tt(i["a:tblStyle"])) {
      const s = typeof a?.styleId == "string" ? String(a.styleId) : "";
      s && (o[s.toUpperCase()] = Al(a));
    }
    return { styles: o };
  })();
  return e.tableStyles = n, n;
}
function fo(t) {
  if (!t)
    return {};
  const e = {};
  for (const n of Tt(t["a:font"])) {
    const r = typeof n?.script == "string" ? String(n.script).trim() : "", i = typeof n?.typeface == "string" ? String(n.typeface).trim() : "";
    !r || !i || (e[r] = i);
  }
  return e;
}
async function zs(t, e, n, r) {
  const i = r.masters.get(e);
  if (i)
    return i;
  const o = (async () => {
    const { xml: a, ordered: s } = await Sn(t, e), l = Wn(e), c = await An(t, l), d = await ta(t, r), u = a?.["p:sldMaster"];
    if (!u)
      return {
        sourceItems: [],
        fixedItems: [],
        placeholders: /* @__PURE__ */ new Map(),
        background: { type: "solid", color: Qt.colors.lt1 },
        theme: Qt,
        themeFormatScheme: $n(),
        textStyles: Ge(),
        colorMap: { ...xr }
      };
    const h = Object.values(c).find((R) => R.type === Xt.theme), f = h ? await sh(t, h.target, r) : {
      theme: Qt,
      formatScheme: $n()
    }, v = f.theme, y = f.formatScheme, x = {
      ...xr,
      ...u["p:clrMap"] ? u["p:clrMap"] : {}
    }, b = [], w = {
      theme: v,
      themeFormatScheme: y,
      tableStyles: d,
      textStyles: Ge(),
      colorMap: x,
      relationships: c,
      slideIndexByPath: {},
      contentTypes: n,
      slidePath: e,
      warnings: b,
      group: Qi,
      orderedTextFrames: Lr(s),
      orderedShapeNodes: Fr(s),
      orderedNodeOrders: Nr(s),
      diagramDataModels: {},
      diagramDrawings: {},
      chartSpaces: {},
      retainSourceDrawing: !0,
      caches: r,
      zip: t
    }, m = Nn(r.presentationDefaultTextStyle, w), A = af(
      u["p:txStyles"],
      w,
      Ge(m)
    ), k = {
      ...w,
      textStyles: A
    }, E = ua(u["p:cSld"], v, x, y, k) ?? {
      type: "solid",
      color: v.colors.lt1
    }, T = Yn(u["p:cSld"]?.["p:spTree"], k), L = /* @__PURE__ */ new Map(), P = [];
    for (const R of T)
      R.placeholderKey ? L.set(R.placeholderKey, R) : P.push(R);
    return {
      sourceItems: T,
      fixedItems: P,
      placeholders: L,
      background: E,
      theme: v,
      themeFormatScheme: y,
      textStyles: A,
      colorMap: x
    };
  })();
  return r.masters.set(e, o), o;
}
async function Xs(t, e, n, r) {
  const i = r.layouts.get(e);
  if (i)
    return i;
  const o = (async () => {
    const { xml: a, ordered: s } = await Sn(t, e), l = Wn(e), c = await An(t, l), d = await ta(t, r), u = a?.["p:sldLayout"], h = Object.values(c).find((L) => L.type === Xt.slideMaster), f = h ? await zs(t, h.target, n, r) : null, v = f?.theme ?? Qt, y = f?.themeFormatScheme ?? $n(), x = f?.colorMap ?? { ...xr };
    if (!u)
      return {
        sourceItems: [],
        inheritedItems: [],
        fixedItems: f?.fixedItems ?? [],
        placeholders: f?.placeholders ?? /* @__PURE__ */ new Map(),
        background: f?.background ?? { type: "solid", color: v.colors.lt1 },
        theme: v,
        themeFormatScheme: y,
        textStyles: f?.textStyles ?? Ge(),
        colorMap: x
      };
    const b = [], w = {
      theme: v,
      themeFormatScheme: y,
      tableStyles: d,
      textStyles: f?.textStyles ?? Ge(),
      placeholderSources: f?.placeholders,
      colorMap: x,
      relationships: c,
      slideIndexByPath: {},
      contentTypes: n,
      slidePath: e,
      warnings: b,
      group: Qi,
      orderedTextFrames: Lr(s),
      orderedShapeNodes: Fr(s),
      orderedNodeOrders: Nr(s),
      diagramDataModels: {},
      diagramDrawings: {},
      chartSpaces: {},
      retainSourceDrawing: !0,
      caches: r,
      zip: t
    }, m = ua(u["p:cSld"], v, x, y, w) ?? f?.background ?? {
      type: "solid",
      color: v.colors.lt1
    }, A = Yn(u["p:cSld"]?.["p:spTree"], w), k = [], E = /* @__PURE__ */ new Map(), T = [...f?.fixedItems ?? []];
    for (const L of A)
      if (L.placeholderKey) {
        const P = Ll(ma(f?.placeholders, L.item.placeholder), L);
        k.push(P), E.set(L.placeholderKey, P);
      } else
        k.push(L), T.push(L);
    if (f)
      for (const [L, P] of f.placeholders.entries())
        E.has(L) || E.set(L, P);
    return {
      sourceItems: k,
      inheritedItems: u.showMasterSp === "0" || u.showMasterSp === "false" ? [] : f?.fixedItems ?? [],
      fixedItems: T,
      placeholders: E,
      background: m,
      theme: v,
      themeFormatScheme: y,
      textStyles: f?.textStyles ?? Ge(),
      colorMap: x
    };
  })();
  return r.layouts.set(e, o), o;
}
async function lh(t, e, n, r, i, o, a, s) {
  const l = e.flatMap((f) => f.comments?.flatMap(As) ?? []).flatMap(({ drawing: f, master: v, layout: y }) => f && (v?.id || v?.creationId) ? [{ master: v, layout: y }] : []);
  if (!l.length) return [];
  const c = async (f, v, y) => {
    const x = `p:sld${y}`, b = y === "Master" ? Xt.slideMaster : Xt.slideLayout;
    return (await Promise.all(Tt(f[`${x}IdLst`]?.[`${x}Id`]).map(async (m) => {
      const A = v[m["r:id"]];
      if (!(!A || A.type !== b || !Xn(A)))
        try {
          const k = A.target, E = Ct((await wn(t, k))?.[x]);
          if (E) return { path: k, node: E, reference: { id: Pr(m.id), creationId: El(E) } };
        } catch (k) {
          if (Zt(s), k instanceof Error && k.name === "AbortError") throw k;
        }
    }))).filter((m) => m !== void 0);
  }, d = await c(n, r, "Master"), u = /* @__PURE__ */ new Map(), h = /* @__PURE__ */ new Map();
  for (const f of l) {
    Zt(s);
    const v = Tn(d, f.master, (y) => y.reference);
    if (v)
      try {
        let y;
        if (f.layout) {
          let k = u.get(v.path);
          if (k || (k = await c(v.node, await An(t, Wn(v.path)), "Layout"), u.set(v.path, k)), y = Tn(k, f.layout, (E) => E.reference), !y) continue;
        }
        const x = y ?? v;
        if (h.has(x.path)) continue;
        const b = y && await Xs(t, y.path, o, a), w = b || await zs(t, v.path, o, a), m = (b?.inheritedItems ?? []).map(({ item: k }) => Fi(k));
        m.push(...w.sourceItems.map(({ item: k }) => de(k))), Nl(m, w.theme), await Il(t, m, w.background, o, a, s);
        const A = x.node["p:cSld"]?.name;
        h.set(x.path, {
          master: v.reference,
          ...y ? { layout: y.reference } : {},
          slide: {
            ...i,
            id: be("slide-source"),
            index: -1,
            title: typeof A == "string" ? A : "",
            background: w.background,
            items: m,
            warnings: []
          }
        });
      } catch (y) {
        if (Zt(s), y instanceof Error && y.name === "AbortError") throw y;
      }
  }
  return [...h.values()];
}
async function ch(t, e, n, r, i, o, a, s, l = !1) {
  const { xml: c, ordered: d } = await Sn(t, e), u = Wn(e), h = await An(t, u), f = c?.["p:sld"];
  if (!f)
    return {
      slide: {
        id: be("slide"),
        index: 0,
        title: "Untitled slide",
        background: { type: "solid", color: Qt.colors.lt1 },
        width: n.width,
        height: n.height,
        items: [],
        warnings: [...o]
      },
      theme: Qt
    };
  const v = Object.values(h).find((ft) => ft.type === Xt.slideLayout), [y, x, b] = await Promise.all([
    v ? Xs(t, v.target, r, i) : null,
    uh(t, h, i, o, e, s),
    i.readComments(Object.values(h).filter(Xn), d, e, o)
  ]), w = await ta(t, i), m = y?.theme ?? Qt, A = y?.themeFormatScheme ?? $n(), k = y?.colorMap ?? { ...xr }, E = await $h(t, h), T = await jh(t, h), L = o, P = {
    theme: m,
    themeFormatScheme: A,
    tableStyles: w,
    textStyles: y?.textStyles ?? Ge(),
    placeholderSources: y?.placeholders,
    colorMap: k,
    relationships: h,
    slideIndexByPath: a,
    contentTypes: r,
    slidePath: e,
    warnings: L,
    group: Qi,
    orderedTextFrames: Lr(d),
    orderedShapeNodes: Fr(d),
    orderedNodeOrders: Nr(d),
    diagramDataModels: E.dataModels,
    diagramDrawings: E.drawings,
    chartSpaces: T,
    retainSourceDrawing: !0,
    caches: i,
    zip: t
  }, R = ua(f["p:cSld"], m, k, A, P) ?? y?.background ?? {
    type: "solid",
    color: m.colors.lt1
  }, B = Yn(f["p:cSld"]?.["p:spTree"], P), W = [], H = new Set(B.map((ft) => ft.placeholderKey)), q = a[e] ?? 0;
  for (const ft of y?.fixedItems ?? [])
    W.push(Fi(ft.item));
  for (const [ft, ot] of y?.placeholders.entries() ?? [])
    H.has(ft) || No(ot.item) && !Ri(ot.item) && !Bi(ot.item) && !Ii(ot.item) && !Bl(ot.item) && W.push(Fi(ot.item));
  for (const ft of B) {
    const ot = ft.placeholderKey ? Ll(ma(y?.placeholders, ft.item.placeholder), ft) : ft;
    W.push(ot.item);
  }
  const Q = W.filter((ft) => !Jf(ft));
  Vf(Q, q), Nl(Q, m), l || await Il(t, Q, R, r, i, s);
  const lt = n0(Q.find((ft) => ft.placeholder?.type === "title" && No(ft))) ?? Zf(Q) ?? "Untitled slide", st = El(f), J = qu(d), et = Qu(d, Q);
  return {
    slide: {
      id: be("slide"),
      index: 0,
      title: lt,
      ...st !== void 0 ? { sourceSlide: { creationId: st } } : {},
      ...x ? { speakerNotes: x } : {},
      ...b.length ? { comments: b } : {},
      ...J ? { transition: J } : {},
      ...et.length ? { animations: et } : {},
      background: R,
      width: n.width,
      height: n.height,
      items: Q,
      warnings: [...L]
    },
    theme: m
  };
}
function ea(t, e) {
  return Object.values(t).find(
    (n) => (n.type === Xt[e] || n.type === `http://purl.oclc.org/ooxml/officeDocument/relationships/${e}`) && Xn(n)
  );
}
function Xn(t) {
  return !ga(t.target, t.targetMode);
}
function Ys(t, e) {
  const n = Gt(t, e), r = n && Gt(n, "p:cSld"), i = r && Gt(r, "p:spTree");
  return i && Ye(i, "p:sp");
}
function Gs(t) {
  const e = Gt(t, "p:nvSpPr"), n = e && Gt(e, "p:nvPr"), r = n && Rr(n, "p:ph");
  return r && (jn(r) ?? {});
}
async function dh(t, e, n) {
  const r = await An(t, Wn(e)), i = ea(r, "notesMaster");
  if (!i) return /* @__PURE__ */ new Set();
  let o = n.notesBodies.get(i.target);
  return o || (o = gr(t, i.target).then((a) => {
    const s = /* @__PURE__ */ new Set();
    for (const l of a ? Ys(a, "p:notesMaster") ?? [] : []) {
      const c = Gs(l);
      c?.type === "body" && s.add(String(c.idx ?? "0"));
    }
    return s;
  }), n.notesBodies.set(i.target, o)), o;
}
async function uh(t, e, n, r, i, o) {
  const a = ea(e, "notesSlide");
  if (a)
    try {
      const s = await gr(t, a.target), l = s && Ys(s, "p:notes");
      if (!l) {
        r.push(`Unable to read speaker notes for ${i}.`);
        return;
      }
      const c = l.flatMap((f) => {
        const v = Gs(f), y = Gt(f, "p:txBody");
        return v && y && (v.type === "body" || v.type === void 0) ? [{ placeholder: v, body: y }] : [];
      }), d = c.some(({ placeholder: f }) => f.type === void 0) ? await dh(t, a.target, n).catch((f) => {
        if (Zt(o), f instanceof Error && f.name === "AbortError") throw f;
        r.push(`Unable to read the speaker notes master for ${i}.`);
      }) : void 0, h = c.flatMap(({ placeholder: f, body: v }) => f.type === "body" || d?.has(String(f.idx ?? "0")) ? Ye(v, "a:p") : []).map((f) => f.map((v) => {
        if (Array.isArray(v["a:br"])) return `
`;
        const y = v["a:r"] ?? v["a:fld"];
        return Array.isArray(y) ? Gt(y, "a:t")?.map((x) => typeof x["#text"] == "string" ? x["#text"] : "").join("") ?? "" : "";
      }).join("")).join(`
`);
      return h.trim() ? h : void 0;
    } catch (s) {
      if (Zt(o), s instanceof Error && s.name === "AbortError") throw s;
      r.push(`Unable to read speaker notes for ${i}.`);
      return;
    }
}
function Yn(t, e, n = !0) {
  if (!t)
    return [];
  const r = n && t["p:grpSpPr"]?.["a:xfrm"] !== void 0 ? ll(t["p:grpSpPr"]?.["a:xfrm"], e.group, void 0, !1) : e.group, i = r !== e.group ? {
    ...e,
    group: {
      ...r,
      fill: dl(t["p:grpSpPr"], e)
    }
  } : e, o = [], a = (l) => {
    for (const c of Tt(t[l]))
      o.push({
        type: l,
        node: c,
        order: De(c, i.orderedNodeOrders)
      });
  };
  a("p:sp"), a("p:pic"), a("p:graphicFrame"), a("p:cxnSp"), a("p:grpSp"), o.sort((l, c) => l.order - c.order);
  const s = [];
  for (const l of o) {
    const c = s.length;
    switch (l.type) {
      case "p:sp":
        s.push(ph(l.node, i));
        break;
      case "p:pic":
        s.push(Mh(l.node, i));
        break;
      case "p:graphicFrame":
        s.push(...Ch(l.node, i));
        break;
      case "p:cxnSp":
        s.push(kh(l.node, i));
        break;
      case "p:grpSp":
        s.push(...fh(l.node, i));
        break;
    }
    if (i.retainSourceDrawing && !i.inDiagram && s.length > c) {
      const d = jf(l.node);
      if (!d) continue;
      for (let u = c; u < s.length; u++) {
        const h = s[u].item;
        l.type === "p:grpSp" ? h.sourceGroups = [d, ...h.sourceGroups ?? []] : h.sourceDrawing = d;
      }
    }
  }
  return s;
}
function Lr(t) {
  const e = /* @__PURE__ */ new Map();
  return t && Us(t, e), e;
}
function Fr(t) {
  const e = /* @__PURE__ */ new Map();
  return t && Ws(t, e), e;
}
function Nr(t) {
  const e = /* @__PURE__ */ new Map();
  return t && Vs(t, e, {
    nextOrder: 0
  }), e;
}
function Us(t, e) {
  for (const n of t)
    for (const [r, i] of Object.entries(n)) {
      if (r === ":@" || r === "#text" || !Array.isArray(i))
        continue;
      const o = i;
      if (r === "p:sp") {
        const a = na(o), s = Gt(o, "p:txBody");
        a && s && e.set(a, s);
      }
      Us(o, e);
    }
}
function Ws(t, e) {
  for (const n of t)
    for (const [r, i] of Object.entries(n)) {
      if (r === ":@" || r === "#text" || !Array.isArray(i))
        continue;
      const o = i;
      if (r === "p:sp") {
        const a = na(o);
        a && e.set(a, o);
      }
      Ws(o, e);
    }
}
function Vs(t, e, n) {
  for (const r of t)
    for (const [i, o] of Object.entries(r)) {
      if (i === ":@" || i === "#text" || !Array.isArray(o))
        continue;
      const a = o, s = hh(i, a);
      s && (e.set(s, n.nextOrder), n.nextOrder += 1), Vs(a, e, n);
    }
}
function na(t) {
  const e = Gt(t, "p:nvSpPr"), n = e ? Rr(e, "p:cNvPr") : void 0, r = jn(n);
  return r?.id != null ? String(r.id) : void 0;
}
function hh(t, e) {
  switch (t) {
    case "p:sp":
      return na(e);
    case "p:pic":
      return er(e, "p:nvPicPr");
    case "p:graphicFrame":
      return er(e, "p:nvGraphicFramePr");
    case "p:cxnSp":
      return er(e, "p:nvCxnSpPr");
    case "p:grpSp":
      return er(e, "p:nvGrpSpPr");
    default:
      return;
  }
}
function er(t, e) {
  const n = Gt(t, e), r = n ? Rr(n, "p:cNvPr") : void 0, i = jn(r);
  return i?.id != null ? String(i.id) : void 0;
}
function Gt(t, e) {
  const n = Rr(t, e);
  if (!n)
    return;
  const r = n[e];
  return Array.isArray(r) ? r : void 0;
}
function Ye(t, e) {
  const n = [];
  for (const r of t) {
    const i = r[e];
    Array.isArray(i) && n.push(i);
  }
  return n;
}
function Rr(t, e) {
  return t.find((n) => Object.prototype.hasOwnProperty.call(n, e));
}
function jn(t) {
  return Ct(t?.[":@"]);
}
function fh(t, e) {
  const n = Oe(t, ["p:nvGrpSpPr", "p:cNvPr"]), r = sl(t["p:grpSpPr"]?.["a:xfrm"], e.group, n || be("group")), i = {
    ...e,
    group: {
      ...r,
      fill: dl(t["p:grpSpPr"], e)
    }
  };
  return Yn(t, i, !1);
}
function ph(t, e) {
  const n = Of(t["p:nvSpPr"]?.["p:nvPr"]), r = Pf(t), i = r ? e.orderedShapeNodes.get(r) : void 0, o = i ? Gt(i, "p:spPr") : void 0, a = ml(t["p:txBody"]), s = Be(t["p:spPr"]?.["a:xfrm"], e.group), l = Br(t["p:spPr"], e.theme, e.colorMap), c = Te(
    t["p:spPr"],
    e.theme,
    e.colorMap,
    void 0,
    cl(e)
  ), d = _n(t["p:spPr"]?.["a:ln"], e.theme, e.colorMap), u = Dr(
    t["p:style"],
    e.theme,
    e.colorMap,
    e.themeFormatScheme
  ), h = ul(c) ? bl(t["p:style"], e.theme, e.colorMap, e.themeFormatScheme) : void 0, f = l ? void 0 : fa(t["p:style"], e.theme, e.colorMap, e.themeFormatScheme), v = Qh(
    t["p:style"],
    e.theme,
    e.colorMap,
    a
  ), y = t["p:nvSpPr"]?.["p:cNvSpPr"]?.txBox === "1", x = ma(e.placeholderSources, n), b = x ? void 0 : of(e.textStyles, n, y), w = n?.type === "title" || n?.type === "ctrTitle", m = !x || !w && !Hf(x, e.theme), A = hl(
    t["p:txBody"],
    e,
    r ? e.orderedTextFrames.get(r) : void 0,
    v,
    void 0,
    b,
    n != null,
    m
  ), k = sn(t["p:nvSpPr"]?.["p:cNvPr"]?.["a:hlinkClick"], e), E = t["p:spPr"]?.["a:prstGeom"], T = Ct(t["p:spPr"]?.["a:custGeom"]), L = s.hasTransform ? s.transform : x?.item.transform ?? s.transform, P = Oe(t, ["p:nvSpPr", "p:cNvPr"]), R = gh(E, e) ?? mh(
    T,
    o ? Gt(o, "a:custGeom") : void 0,
    L,
    e,
    P ?? "customGeom"
  ), B = R?.type === "custom", W = y && !B, H = typeof E?.prst == "string" ? E.prst : B ? "customGeom" : "rect", q = B ? "unknown" : df(H), Q = bh(
    Ct(t["p:spPr"]?.["a:xfrm"]),
    Ct(t["p:txXfrm"]),
    e.group
  ), lt = De(t, e.orderedNodeOrders), st = P ?? H;
  let J = R ? void 0 : x?.customTextGeometry;
  B && T?.["a:rect"] != null && (J = {
    "a:rect": T["a:rect"],
    "a:avLst": T["a:avLst"],
    "a:gdLst": T["a:gdLst"]
  });
  const et = Q ?? (!W && J ? wh(J, L, e, st) : void 0), ft = {
    id: be("shape"),
    name: st,
    transform: s.transform,
    fill: _i(c, h),
    line: br(d.line, u?.line, d.hasLine),
    shadow: f ?? l,
    placeholder: n,
    order: lt,
    groupPath: [...e.group.groupPath],
    ...k
  }, ot = W ? {
    ...ft,
    kind: "text",
    textFrame: A.frame ?? vl(e.theme, v, a)
  } : q === "unknown" && !B ? {
    ...ft,
    kind: "unsupported",
    unsupportedType: H,
    label: "Unsupported shape"
  } : {
    ...ft,
    kind: "shape",
    shapeType: q,
    geometry: R,
    textBounds: et,
    textFrame: A.frame
  };
  return !y && q === "unknown" && !B && e.warnings.push(`Unsupported shape ${st} (${H}).`), {
    item: ot,
    customTextGeometry: n && !W ? J : void 0,
    placeholderKey: n ? Li(n) : void 0,
    hasTransform: s.hasTransform,
    hasText: A.hasText,
    hasFill: c.hasFill || h?.hasFill === !0,
    hasLine: d.hasLine || u?.hasLine === !0,
    textFrameStyleFlags: A.styleFlags
  };
}
function gh(t, e) {
  if (!t || typeof t.prst != "string")
    return;
  const n = Sh(t["a:avLst"], e);
  return {
    type: "preset",
    preset: String(t.prst),
    adjustments: n
  };
}
function mh(t, e, n, { group: r, warnings: i }, o) {
  if (!t && !e) return;
  const a = e ? Gt(e, "a:pathLst") : void 0, s = a ? Ye(a, "a:path") : [], l = Tt(t?.["a:pathLst"]?.["a:path"]), c = ra(t?.["a:avLst"], t?.["a:gdLst"]), d = [], u = n.width / (Bt(1) * r.scaleX), h = n.height / (Bt(1) * r.scaleY);
  for (let f = 0; f < Math.max(l.length, s.length); f++) {
    const v = Ct(l[f]), y = po(v?.w, u), x = po(v?.h, h);
    if (y == null || x == null) {
      i.push(`Invalid custom path dimensions in ${o}.`);
      continue;
    }
    const { resolveToken: b } = ia(c, i, Js(y, x)), w = xh(v, s[f], b, i, o);
    w.length && d.push({
      width: y,
      height: x,
      commands: w,
      fill: v?.fill === "none" ? "none" : "norm",
      stroke: v?.stroke === "0" || v?.stroke === "false" || v?.stroke === "none" ? "none" : "norm"
    });
  }
  return { type: "custom", paths: d };
}
function po(t, e) {
  const n = t == null ? 0 : At(t, NaN);
  if (!(!Number.isFinite(n) || n < 0))
    return n || (e > 0 && Number.isFinite(e) ? e : 1);
}
function* yh(t, e) {
  if (e) {
    for (const n of e)
      for (const [r, i] of Object.entries(n)) {
        if (!r.startsWith("a:") || !Array.isArray(i)) continue;
        const o = i.filter((a) => Object.prototype.hasOwnProperty.call(a, "a:pt")).map(jn);
        yield { tag: r, attributes: jn(n), points: o };
      }
    return;
  }
  for (const [n, r] of Object.entries(t ?? {}))
    if (n.startsWith("a:"))
      for (const i of Tt(r)) {
        const o = Ct(i);
        yield { tag: n, attributes: o, points: Tt(o?.["a:pt"]).map(Ct) };
      }
}
function xh(t, e, n, r, i) {
  const o = [];
  let a = 0, s, l, c = !1;
  for (const { tag: d, attributes: u, points: h } of yh(t, e)) {
    if (d === "a:moveTo" && (a = o.length, s = l = void 0, c = !1), c) continue;
    let f;
    if (d === "a:arcTo" && l) {
      const [y, x, b, w] = [u?.wR, u?.hR, u?.stAng, u?.swAng].map(n);
      y != null && x != null && b != null && w != null && (f = wu(l, y, x, b, w));
    } else if (d === "a:close" && s && l) {
      o.push({ type: "Z" }), a = o.length, l = s;
      continue;
    } else (d === "a:moveTo" || l) && (f = vh(d, h, n));
    if (!f) {
      o.length = a, s = l = void 0, c = !0, r.push(`Invalid or unsupported custom path command in ${i}: ${d}.`);
      continue;
    }
    o.push(...f);
    const v = f[f.length - 1];
    v && v.type !== "Z" && (l = v, v.type === "M" && (s = v));
  }
  return o;
}
function vh(t, e, n) {
  const r = t === "a:cubicBezTo" ? 3 : t === "a:quadBezTo" ? 2 : 1;
  if (e.length !== r) return;
  const i = [];
  for (const l of e) {
    const c = n(l?.x), d = n(l?.y);
    if (c == null || d == null) return;
    i.push({ x: c, y: d });
  }
  const [o, a, s] = i;
  switch (t) {
    case "a:moveTo":
      return [{ type: "M", ...o }];
    case "a:lnTo":
      return [{ type: "L", ...o }];
    case "a:quadBezTo":
      return [{ type: "Q", x1: o.x, y1: o.y, ...a }];
    case "a:cubicBezTo":
      return [{ type: "C", x1: o.x, y1: o.y, x2: a.x, y2: a.y, ...s }];
    default:
      return;
  }
}
function bh(t, e, n) {
  if (!t || !e)
    return;
  const r = Be(t, n).transform, i = Be(e, n).transform;
  if (r.width <= 0 || r.height <= 0 || i.width <= 0 || i.height <= 0)
    return;
  const o = i.x - r.x, a = i.y - r.y, s = r.width - o - i.width, l = r.height - a - i.height;
  if (![o, a, s, l].every(Number.isFinite))
    return;
  const c = r.width * 0.5, d = r.height * 0.5;
  if (!(o < -c || s < -c || a < -d || l < -d))
    return {
      left: Number(Math.max(o, 0).toFixed(3)),
      top: Number(Math.max(a, 0).toFixed(3)),
      right: Number(Math.max(s, 0).toFixed(3)),
      bottom: Number(Math.max(l, 0).toFixed(3))
    };
}
function wh(t, e, { group: n, warnings: r }, i) {
  const o = Bt(1) * n.scaleX, a = Bt(1) * n.scaleY, s = e.width / o, l = e.height / a;
  if (o <= 0 || a <= 0 || ![s, l].every((x) => x > 0 && Number.isFinite(x))) return;
  const c = ra(t["a:avLst"], t["a:gdLst"]), { resolveToken: d } = ia(c, r, Js(s, l)), u = Ct(t["a:rect"]), [h, f, v, y] = [u?.l, u?.t, u?.r, u?.b].map(d);
  if (h != null && f != null && v != null && y != null && h < v && f < y) {
    const x = [h * o, f * a, (s - v) * o, (l - y) * a];
    if (x.every(Number.isFinite) && Number.isFinite((v - h) * o) && Number.isFinite((y - f) * a)) {
      const [b, w, m, A] = x.map(oe);
      return { left: b, top: w, right: m, bottom: A };
    }
  }
  r.push(`Invalid custom geometry text rectangle: ${i}.`);
}
function Js(t, e) {
  const n = Math.min(t, e), r = {
    ...qs,
    l: 0,
    t: 0,
    r: t,
    b: e,
    w: t,
    h: e,
    hc: t / 2,
    vc: e / 2,
    ss: n,
    ls: Math.max(t, e)
  };
  for (const [i, o, a] of [
    ["wd", t, [2, 3, 4, 5, 6, 8, 10, 32]],
    ["hd", e, [2, 3, 4, 5, 6, 8]],
    ["ssd", n, [2, 4, 6, 8, 16, 32]]
  ])
    for (const s of a) r[`${i}${s}`] = o / s;
  return r;
}
function ra(...t) {
  const e = /* @__PURE__ */ new Map();
  for (const n of t)
    for (const r of Tt(n?.["a:gd"])) {
      const i = typeof r?.name == "string" ? r.name : void 0, o = typeof r?.fmla == "string" ? r.fmla.trim() : "";
      i && o && e.set(i, o);
    }
  return e;
}
function Sh(t, { warnings: e }) {
  if (!t) return {};
  const n = ra(t), { resolveGuide: r, values: i } = ia(n, e, qs);
  for (const o of n.keys()) r(o);
  return Object.fromEntries(i);
}
function ia(t, e, n) {
  const r = /* @__PURE__ */ new Map(), i = /* @__PURE__ */ new Set(), o = (c) => Object.prototype.hasOwnProperty.call(n, c), a = (c) => {
    if (Ah.test(c)) {
      const d = Number(c);
      return Number.isFinite(d) ? oe(d) : void 0;
    }
    return o(c) ? n[c] : r.get(c);
  }, s = (c) => {
    if (r.has(c) || i.has(c) || !t.has(c)) return r.get(c);
    const d = [c], u = new Set(d);
    for (; d.length; ) {
      const h = d[d.length - 1], f = t.get(h);
      let v;
      const y = _h(f, (x) => {
        const b = a(x);
        return b == null && !i.has(x) && !u.has(x) && t.has(x) && (v ??= x), b;
      });
      if (v) {
        d.push(v), u.add(v);
        continue;
      }
      y == null ? (i.add(h), e.push(`Unsupported geometry adjustment formula: ${f}.`)) : r.set(h, y), d.pop(), u.delete(h);
    }
    return r.get(c);
  };
  return { resolveToken: (c) => {
    if (typeof c != "string") return;
    const d = c.trim();
    return a(d) ?? s(d);
  }, resolveGuide: s, values: r };
}
const Zs = 6e4, Ah = /^[+-]?(?:\d+(?:\.\d+)?|\.\d+)(?:[eE][+-]?\d+)?$/, qs = {
  cd2: 108e5,
  cd4: 54e5,
  cd8: 27e5,
  "3cd4": 162e5,
  "3cd8": 81e5,
  "5cd8": 135e5,
  "7cd8": 189e5
};
function _h(t, e) {
  const [n, ...r] = t.trim().split(/\s+/);
  if (!n)
    return;
  const i = (a) => {
    const s = r[a];
    return typeof s == "string" ? e(s) : void 0;
  }, o = (...a) => {
    const s = a.map((l) => i(l));
    return s.every((l) => l != null) ? s : void 0;
  };
  switch (n.toLowerCase()) {
    case "val":
      return r.length !== 1 ? void 0 : i(0);
    case "+-": {
      const a = o(0, 1, 2);
      return a ? oe(a[0] + a[1] - a[2]) : void 0;
    }
    case "*/": {
      const a = o(0, 1, 2);
      return a ? go(a[0] * a[1], a[2]) : void 0;
    }
    case "+/": {
      const a = o(0, 1, 2);
      return a ? go(a[0] + a[1], a[2]) : void 0;
    }
    case "?:": {
      const a = o(0, 1, 2);
      return a ? oe(a[0] > 0 ? a[1] : a[2]) : void 0;
    }
    case "abs": {
      const a = i(0);
      return a == null ? void 0 : oe(Math.abs(a));
    }
    case "at2": {
      const a = o(0, 1);
      return a ? oe(Math.atan2(a[1], a[0]) * 180 * Zs / Math.PI) : void 0;
    }
    case "cat2": {
      const a = o(0, 1, 2);
      return a ? mo(a[0], a[1], a[2], "adjacent") : void 0;
    }
    case "cos": {
      const a = o(0, 1);
      return a ? oe(a[0] * Math.cos(si(a[1]))) : void 0;
    }
    case "max": {
      const a = o(0, 1);
      return a ? oe(Math.max(a[0], a[1])) : void 0;
    }
    case "min": {
      const a = o(0, 1);
      return a ? oe(Math.min(a[0], a[1])) : void 0;
    }
    case "mod": {
      const a = o(0, 1, 2);
      return a ? oe(Math.hypot(a[0], a[1], a[2])) : void 0;
    }
    case "pin": {
      const a = o(0, 1, 2);
      return a ? oe(Math.min(Math.max(a[1], a[0]), a[2])) : void 0;
    }
    case "sat2": {
      const a = o(0, 1, 2);
      return a ? mo(a[0], a[1], a[2], "opposite") : void 0;
    }
    case "sin": {
      const a = o(0, 1);
      return a ? oe(a[0] * Math.sin(si(a[1]))) : void 0;
    }
    case "sqrt": {
      const a = i(0);
      return a == null ? void 0 : oe(Math.sqrt(Math.max(0, a)));
    }
    case "tan": {
      const a = o(0, 1);
      return a ? oe(a[0] * Math.tan(si(a[1]))) : void 0;
    }
    default:
      return;
  }
}
function go(t, e) {
  return Math.abs(e) < 1e-9 ? 0 : oe(t / e);
}
function mo(t, e, n, r) {
  const i = Math.hypot(e, n);
  return i < 1e-9 ? 0 : oe(t * (r === "adjacent" ? e : n) / i);
}
function si(t) {
  return t / Zs * Math.PI / 180;
}
function oe(t) {
  if (!Number.isFinite(t))
    return 0;
  const e = Math.round(t);
  if (Math.abs(t - e) < 1e-6)
    return e;
  const n = Number(t.toFixed(6));
  return Object.is(n, -0) ? 0 : n;
}
function kh(t, e) {
  const n = Be(t["p:spPr"]?.["a:xfrm"], e.group), r = _n(t["p:spPr"]?.["a:ln"], e.theme, e.colorMap), i = Br(t["p:spPr"], e.theme, e.colorMap), o = Dr(
    t["p:style"],
    e.theme,
    e.colorMap,
    e.themeFormatScheme
  ), a = i ? void 0 : fa(t["p:style"], e.theme, e.colorMap, e.themeFormatScheme), s = sn(t["p:nvCxnSpPr"]?.["p:cNvPr"]?.["a:hlinkClick"], e);
  return {
    item: {
      id: be("connector"),
      name: Oe(t, ["p:nvCxnSpPr", "p:cNvPr"]) ?? "connector",
      kind: "shape",
      shapeType: "line",
      transform: n.transform,
      fill: { type: "none" },
      line: br(r.line, o?.line, r.hasLine),
      shadow: a ?? i,
      order: De(t, e.orderedNodeOrders),
      groupPath: [...e.group.groupPath],
      ...s
    },
    hasTransform: n.hasTransform,
    hasText: !1,
    hasFill: !1,
    hasLine: r.hasLine || o?.hasLine === !0
  };
}
function Mh(t, e) {
  const n = Be(t["p:spPr"]?.["a:xfrm"], e.group), r = la(t["p:blipFill"]?.["a:srcRect"]), i = ca(Ct(t["p:blipFill"]?.["a:blip"])), o = Br(t["p:spPr"], e.theme, e.colorMap), a = Te(t["p:spPr"], e.theme, e.colorMap, void 0, e), s = _n(t["p:spPr"]?.["a:ln"], e.theme, e.colorMap), l = Dr(
    t["p:style"],
    e.theme,
    e.colorMap,
    e.themeFormatScheme
  ), c = ul(a) ? bl(t["p:style"], e.theme, e.colorMap, e.themeFormatScheme) : void 0, d = o ? void 0 : fa(t["p:style"], e.theme, e.colorMap, e.themeFormatScheme), u = sn(t["p:nvPicPr"]?.["p:cNvPr"]?.["a:hlinkClick"], e), h = Oe(t, ["p:nvPicPr", "p:cNvPr"]) ?? "image", f = t["p:blipFill"]?.["a:blip"]?.["r:embed"], v = _r(
    f,
    [Xt.image],
    e,
    `poster image for ${h}`
  ), y = qf(t["p:nvPicPr"]?.["p:nvPr"], e, h);
  if (y?.mediaId)
    return {
      item: {
        id: be("media"),
        name: h,
        kind: "media",
        mediaType: y.mediaType,
        transform: n.transform,
        fill: _i(a, c),
        line: br(s.line, l?.line, s.hasLine),
        shadow: d ?? o,
        order: De(t, e.orderedNodeOrders),
        groupPath: [...e.group.groupPath],
        mediaId: y.mediaId,
        posterMediaId: v,
        crop: r,
        opacity: i,
        ...u
      },
      hasTransform: n.hasTransform,
      hasText: !1,
      hasFill: a.hasFill || c?.hasFill === !0,
      hasLine: s.hasLine || l?.hasLine === !0
    };
  const x = {
    id: be("image"),
    name: h,
    kind: "image",
    transform: n.transform,
    fill: _i(a, c),
    line: br(s.line, l?.line, s.hasLine),
    shadow: d ?? o,
    order: De(t, e.orderedNodeOrders),
    groupPath: [...e.group.groupPath],
    mediaId: v ?? "",
    crop: r,
    opacity: i,
    ...u
  };
  return v || e.warnings.push(`Image ${h} has no media reference.`), {
    item: x,
    hasTransform: n.hasTransform,
    hasText: !1,
    hasFill: a.hasFill || c?.hasFill === !0,
    hasLine: s.hasLine || l?.hasLine === !0
  };
}
function Ch(t, e) {
  if (t["a:graphic"]?.["a:graphicData"]?.["a:tbl"])
    return [Dh(t, e)];
  const n = t["a:graphic"]?.["a:graphicData"];
  if (n?.uri === "http://schemas.openxmlformats.org/presentationml/2006/ole") {
    const o = Eh(t, n, e);
    if (o) return [o];
  }
  if (n?.uri === "http://schemas.openxmlformats.org/drawingml/2006/chart") {
    const o = Th(t, n, e);
    if (o)
      return [o];
  }
  if (n?.uri === "http://schemas.openxmlformats.org/drawingml/2006/diagram") {
    const o = Ph(t, n, e);
    if (o.length)
      return o;
  }
  const r = sn(t["p:nvGraphicFramePr"]?.["p:cNvPr"]?.["a:hlinkClick"], e), i = {
    id: be("unsupported"),
    name: Oe(t, ["p:nvGraphicFramePr", "p:cNvPr"]) ?? "graphic-frame",
    kind: "unsupported",
    unsupportedType: "graphicFrame",
    label: "Unsupported graphic frame",
    transform: Be(t["p:xfrm"], e.group).transform,
    fill: { type: "none" },
    order: De(t, e.orderedNodeOrders),
    groupPath: [...e.group.groupPath],
    ...r
  };
  return e.warnings.push(`Unsupported graphic frame ${i.name ?? i.id}.`), [
    {
      item: i,
      hasTransform: !0,
      hasText: !1,
      hasFill: !1,
      hasLine: !1
    }
  ];
}
function Eh(t, e, n) {
  const r = e["mc:AlternateContent"], i = Ct(e["p:oleObj"]) ?? Ct(r?.["mc:Fallback"]?.["p:oleObj"]) ?? Tt(r?.["mc:Choice"]).map((x) => Ct(x["p:oleObj"])).find(Boolean);
  if (!i) return;
  const o = Oe(t, ["p:nvGraphicFramePr", "p:cNvPr"]), a = typeof i.name == "string" && i.name.trim() ? i.name.trim() : o, s = typeof i["r:id"] == "string" ? n.relationships[i["r:id"]] : void 0, l = i["p:link"] !== void 0 || !!(s && !Xn(s)), c = !l && s && nh.has(s.type) && n.zip.file(s.target) ? s.target : void 0;
  !l && i["r:id"] && !c && n.warnings.push(`Unable to find embedded object ${a ?? ""} in ${n.slidePath}.`);
  const d = Ct(i["p:pic"]), u = _r(
    d?.["p:blipFill"]?.["a:blip"]?.["r:embed"],
    rh,
    n,
    `preview image for embedded object ${a ?? ""}`
  ), h = Be(t["p:xfrm"], n.group), f = d && !h.hasTransform ? Be(d["p:spPr"]?.["a:xfrm"], n.group) : void 0, v = f?.hasTransform ? f.transform : h.transform;
  return { item: {
    id: be("ole"),
    name: a,
    kind: "ole",
    linked: l,
    attachmentId: c,
    posterMediaId: u,
    programId: typeof i.progId == "string" ? i.progId : void 0,
    transform: v,
    fill: { type: "none" },
    crop: la(d?.["p:blipFill"]?.["a:srcRect"]),
    opacity: ca(Ct(d?.["p:blipFill"]?.["a:blip"])),
    order: De(t, n.orderedNodeOrders),
    groupPath: [...n.group.groupPath]
  }, hasTransform: h.hasTransform || !!f?.hasTransform, hasText: !1, hasFill: !1, hasLine: !1 };
}
function Th(t, e, n) {
  const r = e["c:chart"]?.["r:id"], i = typeof r == "string" ? n.relationships[r] : void 0;
  if (!i || i.type !== Xt.chart)
    return;
  const o = n.chartSpaces[i.target], a = o?.node, s = a?.["c:chart"], l = s?.["c:plotArea"], c = Tt(l?.["c:barChart"])[0], d = Tt(l?.["c:pieChart"])[0], u = Tt(l?.["c:doughnutChart"])[0], h = Tt(l?.["c:lineChart"])[0], f = Tt(l?.["c:areaChart"]), v = Tt(l?.["c:scatterChart"]), y = Tt(l?.["c:bubbleChart"]), x = c ?? d ?? u ?? h ?? f[0] ?? v[0] ?? y[0], b = String(c?.["c:barDir"]?.val ?? "col");
  if (!s || !l || !x || c && !["col", "bar"].includes(b))
    return;
  const w = c ? b === "bar" ? "bar" : "column" : d ? "pie" : u ? "doughnut" : h ? "line" : f.length ? "area" : v.length ? "scatter" : "bubble", m = w === "scatter" || w === "bubble", A = y.length ? "c:bubbleChart" : w === "scatter" ? "c:scatterChart" : void 0;
  if (A && (v.length + y.length !== 1 || Object.keys(l).some((_) => _.endsWith("Chart") && _ !== A)))
    return;
  const k = String(x["c:bubbleScale"]?.val ?? "").trim(), E = w === "bubble" ? {
    scale: /^\d+%?$/.test(k) ? ee(Number(k.replace(/%$/, "")), 0, 300) : 100,
    sizeRepresents: x["c:sizeRepresents"]?.val === "w" ? "width" : "area",
    showNegative: x["c:showNegBubbles"] !== void 0 && !["0", "false"].includes(String(x["c:showNegBubbles"]?.val))
  } : void 0, T = x["c:grouping"]?.val, L = (_) => {
    const it = _["c:grouping"]?.val;
    return it == null || ["standard", "stacked", "percentStacked"].includes(it);
  };
  if ((w === "line" || w === "area") && !L(x))
    return;
  const P = w === "pie" || w === "doughnut", R = Tt(l["c:barChart"]), B = Tt(l["c:lineChart"]), W = R.filter((_) => (_["c:barDir"]?.val ?? "col") === "col"), H = [
    ...f.filter(L).map((_) => ({ node: _, type: "area" })),
    ...W.map((_) => ({ node: _, type: "column" })),
    ...B.filter(L).map((_) => ({ node: _, type: "line" }))
  ], q = H.length === f.length + R.length + B.length && Object.keys(l).every((_) => !_.endsWith("Chart") || ["c:areaChart", "c:barChart", "c:lineChart"].includes(_)), Q = q && H.length > 1 && (w === "column" || w === "line" || w === "area");
  if (w === "area" && !q) return;
  const lt = Q ? H : [{ node: x, type: w }], st = lt.some((_) => _.type === "area"), J = lt.flatMap(({ node: _, type: it }, yt) => {
    const p = Tt(_["c:ser"]).slice(0, it === "pie" ? 1 : void 0);
    return (it === "doughnut" || it === "line" || it === "area" || m) && p.sort((K, nt) => nr(K) - nr(nt)), p.map((K) => ({ seriesNode: K, plot: yt }));
  });
  Q && J.sort((_, it) => nr(_.seriesNode) - nr(it.seriesNode));
  const et = yn(a?.["c:txPr"], n), ft = J.map(({ seriesNode: _, plot: it }, yt) => Lh(_, lt[it].node, lt[it].type, yt, n, et)), ot = s["c:dispBlanksAs"]?.val ?? (st ? "zero" : void 0);
  if (!ft.some((_) => {
    const it = (yt) => (_.values[yt] != null || ot === "zero") && (_.xValues === void 0 || _.xValues[yt] != null);
    return E ? _.bubbleSizes?.some((yt, p) => yt != null && it(p)) : _.values.some((yt, p) => m ? it(p) : yt != null);
  }))
    return;
  const V = Tt(l["c:valAx"]), vt = Tt(l["c:catAx"]), pt = m || P ? [] : Tt(l["c:dateAx"]), bt = pt.length ? [...vt, ...pt] : vt, _t = lt.map(({ node: _ }) => li(_, V)), Ft = m ? Ks(x, V) : [], I = Ft.length ? Ft : V, $ = m ? I.find((_) => ["b", "t"].includes(_["c:axPos"]?.val)) ?? I[0] : void 0, j = m ? I.find((_) => _ !== $ && ["l", "r"].includes(_["c:axPos"]?.val)) ?? I.find((_) => _ !== $) : void 0;
  if (m && [$, j].some((_) => _?.["c:scaling"]?.["c:logBase"] !== void 0 && Qs(_) === void 0))
    return;
  const ut = [...new Set(_t.filter((_) => _ !== void 0))];
  if (Q && ut.length > 2) return;
  const O = m ? j : Q ? ut.find((_) => _["c:axPos"]?.val === "l") ?? ut[0] ?? V[0] : _t[0] ?? V[0], wt = Q ? ut.find((_) => _ !== O) : void 0, z = Math.max(0, _t.indexOf(O)), at = li(lt[z].node, bt) ?? bt[0], rt = (J.find((_) => _.plot === z && _.seriesNode["c:cat"] != null) ?? J.find((_) => _.seriesNode["c:cat"] != null))?.seriesNode["c:cat"], xt = Be(t["p:xfrm"], n.group), kt = sn(t["p:nvGraphicFramePr"]?.["p:cNvPr"]?.["a:hlinkClick"], n), Nt = o?.orderedChart, jt = Nt ? Gt(Nt, "c:plotArea") : void 0, le = Ai(s["c:title"], Nt, n, et), { rotation: Ut, verticalText: Rt, overlay: ce, position: re } = le ?? {}, Ot = jt ? Ye(jt, "c:valAx") : [], Lt = jt ? Ye(jt, "c:dateAx") : [], ht = jt ? Ye(jt, "c:catAx") : [], S = at && (pt.includes(at) ? Lt[pt.indexOf(at)] : ht[vt.indexOf(at)]), N = at && pt.includes(at) ? yo(at, S, rt, a?.["c:date1904"], n, et) : void 0, tt = N ? N.serials.map((_) => _ == null ? "" : Ji(_, N)) : nl(rt), G = Q ? H.map(({ node: _, type: it }, yt) => {
    const p = li(_, bt), K = p && p !== at, nt = K ? pt.indexOf(p) : -1, M = nt >= 0 ? J.find((Z) => Z.plot === yt && Z.seriesNode["c:cat"] != null)?.seriesNode["c:cat"] : void 0, D = nt >= 0 && p ? yo(
      p,
      Lt[nt],
      M,
      a?.["c:date1904"],
      n,
      et
    ) : void 0;
    return {
      chartType: it,
      grouping: vo(_["c:grouping"]?.val),
      seriesIndices: J.flatMap((Z, Et) => Z.plot === yt ? [Et] : []),
      gapWidth: it === "column" ? se(_["c:gapWidth"]?.val) : void 0,
      secondaryAxis: wt !== void 0 && _t[yt] === wt,
      reversedCategories: p ? p["c:scaling"]?.["c:orientation"]?.val === "maxMin" : void 0,
      ...K && (D || N) ? { dateAxis: D ?? null } : {}
    };
  }) : void 0, F = s["c:legend"], U = {
    id: be("chart"),
    name: Oe(t, ["p:nvGraphicFramePr", "p:cNvPr"]) ?? "chart",
    kind: "chart",
    chartType: Q ? "combo" : w,
    grouping: vo(T),
    firstSliceAngle: P ? se(x["c:firstSliceAng"]?.val) ?? 0 : void 0,
    ...w === "doughnut" ? { holeSize: ee(se(x["c:holeSize"]?.val) ?? 50, 1, 90) } : {},
    ...E ? { bubble: E } : {},
    ...Q || w === "line" || st || m ? { displayBlanksAs: ot === "span" || ot === "zero" ? ot : "gap" } : {},
    title: le?.text,
    titleStyle: le?.textStyle,
    titleLines: le?.lines,
    ...Ut !== void 0 || Rt || ce || re ? { titleLayout: { rotation: Ut, verticalText: Rt, overlay: ce, position: re } } : {},
    categories: tt,
    series: ft,
    textStyle: et,
    gapWidth: c ? se(c["c:gapWidth"]?.val) : void 0,
    categoryAxis: at ? {
      reversed: at["c:scaling"]?.["c:orientation"]?.val === "maxMin",
      ...aa(at) ? { hidden: !0 } : {},
      title: N?.title ?? Ai(at["c:title"], S, n, et),
      textStyle: N?.textStyle ?? yn(at["c:txPr"], n, et),
      line: N ? N.line : an(at["c:spPr"]?.["a:ln"], n),
      ...N ? { date: N } : {}
    } : void 0,
    legendPosition: Ih(F),
    legendStyle: yn(F?.["c:txPr"], n, et),
    valueAxis: cr(O, Ot[O ? V.indexOf(O) : -1], n, et),
    ...$ ? { xValueAxis: cr($, Ot[V.indexOf($)], n, et) } : {},
    ...Q ? { plotGroups: G, secondaryValueAxis: cr(
      wt,
      Ot[wt ? V.indexOf(wt) : -1],
      n,
      et
    ) } : {},
    transform: xt.transform,
    fill: { type: "none" },
    order: De(t, n.orderedNodeOrders),
    groupPath: [...n.group.groupPath],
    ...kt
  };
  return {
    item: U,
    hasTransform: xt.hasTransform,
    hasText: !!U.title,
    hasFill: !1,
    hasLine: !1
  };
}
function li(t, e) {
  return Ks(t, e)[0];
}
function Ks(t, e) {
  const n = Tt(t["c:axId"]).map((r) => r.val);
  return e.filter((r) => r["c:axId"]?.val != null && n.includes(r["c:axId"].val));
}
function aa(t) {
  return t["c:delete"] !== void 0 && !["0", "false"].includes(String(t["c:delete"]?.val));
}
function Qs(t) {
  const e = se(t?.["c:scaling"]?.["c:logBase"]?.val);
  return e !== void 0 && e >= 2 && e <= 1e3 ? e : void 0;
}
function cr(t, e, n, r) {
  if (!t) return;
  const i = t["c:crosses"]?.val, o = t["c:crossBetween"]?.val, a = se(t["c:crossesAt"]?.val) ?? (i === "min" || i === "max" ? i : void 0), s = t["c:tickLblPos"]?.val, l = t["c:majorTickMark"]?.val, c = t["c:minorTickMark"]?.val, d = Qs(t);
  return {
    min: se(t["c:scaling"]?.["c:min"]?.val),
    max: se(t["c:scaling"]?.["c:max"]?.val),
    majorUnit: se(t["c:majorUnit"]?.val),
    ...d !== void 0 ? { logBase: d } : {},
    ...o === "between" || o === "midCat" ? { crossBetween: o } : {},
    ...a !== void 0 ? { crossesAt: a } : {},
    ...["none", "low", "high", "nextTo"].includes(s) ? { tickLabelPosition: s } : {},
    ...["none", "in", "out", "cross"].includes(l) ? { majorTickMark: l } : {},
    ...["none", "in", "out", "cross"].includes(c) ? { minorTickMark: c } : {},
    formatCode: typeof t["c:numFmt"]?.formatCode == "string" ? t["c:numFmt"].formatCode : void 0,
    title: Ai(t["c:title"], e, n, r),
    textStyle: yn(t["c:txPr"], n, r),
    line: an(t["c:spPr"]?.["a:ln"], n),
    majorGridline: an(t["c:majorGridlines"]?.["c:spPr"]?.["a:ln"], n),
    ...aa(t) ? { hidden: !0 } : {},
    ...t["c:scaling"]?.["c:orientation"]?.val === "maxMin" ? { reversed: !0 } : {},
    ...t["c:majorGridlines"] !== void 0 ? { showMajorGridlines: !0 } : {},
    ...t["c:minorGridlines"] !== void 0 ? {
      showMinorGridlines: !0,
      minorGridline: an(t["c:minorGridlines"]?.["c:spPr"]?.["a:ln"], n)
    } : {}
  };
}
function yo(t, e, n, r, i, o) {
  const a = r !== void 0 && !["0", "false"].includes(String(r.val)), s = dr(n).map((f) => f != null && xi(f, a) ? f : null);
  if (!s.some((f) => f != null)) return;
  const l = cr(t, e, i, o), c = (f) => f === "days" || f === "months" || f === "years" ? f : void 0, d = Ln(sa(n)?.["c:formatCode"]), u = !["0", "false"].includes(String(t["c:numFmt"]?.sourceLinked)), h = l.formatCode && (l.formatCode !== "General" || !u) ? l.formatCode : d === "General" ? void 0 : d;
  return {
    ...l,
    formatCode: h,
    serials: s,
    date1904: a,
    baseTimeUnit: c(t["c:baseTimeUnit"]?.val),
    majorTimeUnit: c(t["c:majorTimeUnit"]?.val),
    minorUnit: se(t["c:minorUnit"]?.val),
    minorTimeUnit: c(t["c:minorTimeUnit"]?.val)
  };
}
function nr(t) {
  return se(t["c:order"]?.val) ?? Number.MAX_SAFE_INTEGER;
}
function Lh(t, e, n, r, i, o) {
  const a = n === "pie" || n === "doughnut", s = n === "scatter", l = n === "bubble", c = n === "area", d = s || l, u = e["c:scatterStyle"]?.val ?? "marker", h = s && (u === "smooth" || u === "smoothMarker"), f = s ? ["marker", "lineMarker", "smoothMarker"].includes(u) : e["c:marker"] !== void 0 && !["0", "false"].includes(String(e["c:marker"]?.val)), { fill: v, hasFill: y } = Te(t["c:spPr"], i.theme, i.colorMap), x = dr(t[d ? "c:yVal" : "c:val"]), b = l ? dr(t["c:bubbleSize"]) : void 0, w = n === "line" || c || d ? t["c:spPr"]?.["a:ln"] : void 0, m = an(w, i), A = l || c ? void 0 : m?.color, k = (st) => Jo(`accent${st % 6 + 1}`, i.theme.colors, i.colorMap), E = A ?? wr(v) ?? k(r), T = A ? m?.alpha : l && y && v.type === "none" ? 0 : Sr(v), L = e["c:varyColors"], P = L === void 0 ? a : !["0", "false"].includes(String(L?.val)), R = Tt(t["c:dPt"]), B = P && (a || !y), H = (a ? x : l && (B || R.length) ? b : void 0)?.map((st, J) => ({ color: B ? k(J) : E, alpha: T }));
  for (const st of R) {
    const J = se(st["c:idx"]?.val);
    if (J == null || !Number.isInteger(J) || !H?.[J])
      continue;
    const et = Te(st["c:spPr"], i.theme, i.colorMap), ft = l ? an(st["c:spPr"]?.["a:ln"], i) : void 0;
    if (et.hasFill || ft !== void 0) {
      const ot = H[J];
      H[J] = {
        color: wr(et.fill) ?? ot.color,
        alpha: et.hasFill ? et.fill.type === "none" ? 0 : Sr(et.fill) : ot.alpha,
        ...ft !== void 0 ? { line: ft } : ot.line !== void 0 ? { line: ot.line } : {}
      };
    }
  }
  const q = t["c:dLbls"], Q = e["c:dLbls"], lt = se(t["c:idx"]?.val);
  return {
    name: el(t["c:tx"]) ?? `Series ${r + 1}`,
    ...lt !== void 0 ? { sourceIndex: lt } : {},
    values: x,
    ...d && t["c:xVal"] !== void 0 ? { xValues: dr(t["c:xVal"]) } : {},
    ...l ? { bubbleSizes: b, line: m } : {},
    ...c ? { line: m, ...y ? { fill: v } : {} } : {},
    color: E,
    alpha: T,
    ...n === "line" || s ? {
      line: m === void 0 && s && !["line", "lineMarker", "smooth", "smoothMarker"].includes(u) ? null : m,
      smooth: t["c:smooth"] === void 0 ? h : !["0", "false"].includes(String(t["c:smooth"]?.val)),
      marker: Fh(t["c:marker"], f, i)
    } : {},
    pointStyles: H,
    dataLabels: q || Q ? {
      showValue: ["1", "true"].includes(String(q?.["c:showVal"]?.val ?? Q?.["c:showVal"]?.val ?? "0")),
      position: q?.["c:dLblPos"]?.val ?? Q?.["c:dLblPos"]?.val,
      formatCode: q?.["c:numFmt"]?.formatCode ?? Q?.["c:numFmt"]?.formatCode,
      textStyle: yn(q?.["c:txPr"], i, yn(Q?.["c:txPr"], i, o))
    } : void 0
  };
}
function Fh(t, e, n) {
  const r = t?.["c:symbol"]?.val;
  if (r === "none" || !t && !e) return;
  const { fill: i, hasFill: o } = Te(t?.["c:spPr"], n.theme, n.colorMap);
  return {
    // shortcut: other marker symbols use a circle until their outlines are supported.
    symbol: r === "diamond" || r === "square" || r === "triangle" ? r : "circle",
    size: Un(ee(se(t?.["c:size"]?.val) ?? 5, 2, 72)),
    fill: o ? i.type === "none" ? "none" : wr(i) : void 0,
    alpha: Sr(i),
    line: an(t?.["c:spPr"]?.["a:ln"], n)
  };
}
function tl(t, e) {
  if (!t) return [];
  const n = t["a:lstStyle"], r = n?.["a:defPPr"]?.["a:defRPr"], i = n?.["a:lvl1pPr"]?.["a:defRPr"], o = Tt(t["a:p"])[0], a = e === void 0 ? o?.["a:pPr"]?.["a:defRPr"] ?? o?.["a:endParaRPr"] : e;
  return [r, i, a];
}
function oa(t, e, n = {}, r) {
  return tl(t, r).reduce(
    (i, o) => o ? Re(i, Gn(o, e, void 0, !1)) : i,
    { ...n }
  );
}
const Nh = [
  ["latin", "a:latin", void 0],
  ["eastAsia", "a:ea", /^(zh|ja|ko)(-|$)/i],
  ["complex", "a:cs", /^(ar|fa|ur|he|hi|mr|ne|th|bn|pa|ta|te|ml|kn|gu|or|si|km|lo|my|bo|mn)(-|$)/i]
];
function yn(t, e, n = {}) {
  const { scriptFonts: r, ...i } = n, o = oa(t, e, i), a = tl(t), s = {};
  for (const [l, c, d] of Nh) {
    let u = r?.[l]?.fontFamily;
    for (const h of a) {
      const f = h?.[c]?.typeface;
      if (typeof f != "string" || !f.trim()) continue;
      const v = d ? [h?.lang, h?.altLang].find((y) => typeof y == "string" && d.test(y)) : void 0;
      u = Rh(f, e.theme, v);
    }
    u && (s[l] = { fontFamily: u, bold: o.bold, italic: o.italic });
  }
  return s.latin && (o.fontFamily = s.latin.fontFamily), Object.keys(s).length ? { ...o, scriptFonts: s } : o;
}
function Rh(t, e, n) {
  const r = /^\+m([jn])-(?:ea|cs)$/i.exec(t.trim());
  if (r && n && typeof Intl.Locale == "function")
    try {
      const i = new Intl.Locale(n).maximize().script, o = r[1].toLowerCase() === "j" ? e.fonts.majorScripts : e.fonts.minorScripts;
      if (i && o?.[i]) return o[i];
    } catch {
    }
  return Ir(t, e, n);
}
function Ai(t, e, n, r) {
  if (!t) return;
  const i = t["c:tx"], o = i?.["c:rich"];
  let a = e;
  for (const k of ["c:title", "c:tx", "c:rich"]) {
    if (!a) break;
    a = Gt(a, k);
  }
  const { scriptFonts: s, ...l } = r, c = oa(t["c:txPr"], n, l), d = Bh(o, a ? Ye(a, "a:p") : [], n, c), u = d?.map((k) => k.map((E) => E.text).join("")).join(`
`).trim() || el(i);
  if (!u) return;
  const h = d ?? (/[\r\n]/.test(u) ? u.split(/\r\n?|\n/).map((k) => k ? [{ text: k }] : []) : void 0), f = { ...t["c:txPr"]?.["a:bodyPr"], ...o?.["a:bodyPr"] }, { vert: v } = f, y = se(f.rot), x = v === "vert" ? 90 : v === "vert270" ? -90 : v === "horz" ? 0 : void 0, b = v === "eaVert" || v === "mongolianVert" || v === "wordArtVert" || v === "wordArtVertRtl" ? v : void 0, w = t["c:layout"]?.["c:manualLayout"], m = xo(w?.["c:x"]?.val, w?.["c:xMode"]?.val), A = xo(w?.["c:y"]?.val, w?.["c:yMode"]?.val);
  return {
    text: u,
    lines: h,
    textStyle: c,
    ...m || A ? { position: { x: m, y: A } } : {},
    ...b ? { verticalText: b } : {},
    ...y !== void 0 || x !== void 0 ? { rotation: zn(y ?? 0) + (x ?? 0) } : {},
    ...t["c:overlay"] !== void 0 && !["0", "false"].includes(String(t["c:overlay"]?.val)) ? { overlay: !0 } : {}
  };
}
function xo(t, e) {
  if (t == null || typeof t == "string" && !t.trim()) return;
  const n = se(t), r = e ?? "factor";
  return r !== "edge" && r !== "factor" ? void 0 : n !== void 0 && n >= (r === "edge" ? 0 : -1) && n <= 1 ? { mode: r, value: n } : void 0;
}
function Bh(t, e, n, r) {
  const i = [];
  return Tt(t?.["a:p"]).forEach((o, a) => {
    const s = oa(t, n, r, o["a:pPr"]?.["a:defRPr"] ?? null), l = e[a] ? fl(o, e[a], n, s, !1) : pl(o, n, s, !1);
    let c = [];
    for (const d of l)
      d.text === `
` ? (i.push(c), c = []) : d.text && c.push(d);
    i.push(c);
  }), i.some((o) => o.length) ? i : void 0;
}
function an(t, e) {
  if (!t) return;
  const { line: n } = _n(t, e.theme, e.colorMap);
  return n && t.w === void 0 && (n.width = void 0), n ?? null;
}
function el(t) {
  if (!t)
    return;
  const e = Ln(t["c:v"])?.trim();
  if (e) return e;
  const n = Tt(t["c:rich"]?.["a:p"]).flatMap((i) => [
    ...Tt(i["a:r"]).map((o) => Ln(o?.["a:t"]) ?? ""),
    ...Tt(i["a:fld"]).map((o) => Ln(o?.["a:t"]) ?? "")
  ]).join("").trim();
  return n || nl(t).find((i) => i.trim())?.trim();
}
function nl(t) {
  const e = sa(t);
  return rl(e).map((n) => n ?? "");
}
function dr(t) {
  const e = sa(t);
  return rl(e).map((n) => {
    if (n == null || n.trim() === "")
      return null;
    const r = Number(n);
    return Number.isFinite(r) ? r : null;
  });
}
function sa(t) {
  if (t)
    return t["c:strRef"]?.["c:strCache"] ?? t["c:numRef"]?.["c:numCache"] ?? t["c:strLit"] ?? t["c:numLit"];
}
function rl(t) {
  if (!t)
    return [];
  const e = Tt(t["c:pt"]), n = Math.max(
    0,
    At(t["c:ptCount"]?.val, 0),
    ...e.map((i) => At(i?.idx, -1) + 1)
  ), r = Array(n).fill(null);
  for (const i of e) {
    const o = At(i?.idx, -1);
    o >= 0 && o < r.length && (r[o] = i?.["c:v"] == null ? null : String(i["c:v"]));
  }
  return r;
}
function se(t) {
  const e = Number(t);
  return Number.isFinite(e) ? e : void 0;
}
function vo(t) {
  switch (String(t ?? "clustered")) {
    case "stacked":
      return "stacked";
    case "percentStacked":
      return "percentStacked";
    default:
      return "clustered";
  }
}
function Ih(t) {
  if (!t || aa(t))
    return "none";
  switch (String(t["c:legendPos"]?.val ?? "right")) {
    case "t":
      return "top";
    case "b":
      return "bottom";
    case "l":
      return "left";
    case "r":
    case "tr":
    default:
      return "right";
  }
}
function Dh(t, e) {
  const n = t["a:graphic"]?.["a:graphicData"]?.["a:tbl"], r = Ct(n?.["a:tblPr"]), i = r?.rtl === "on" || pe(r?.rtl), o = Be(t["p:xfrm"], e.group), a = sn(t["p:nvGraphicFramePr"]?.["p:cNvPr"]?.["a:hlinkClick"], e), s = Tt(n["a:tblGrid"]?.["a:gridCol"]).map((f) => Bt(At(f.w, 0))), l = Tt(n["a:tr"]), c = l.map((f) => Bt(At(f.h, 0))), d = hf(r, e.tableStyles), u = [];
  return l.forEach((f, v) => {
    let y = 0;
    for (const x of Tt(f["a:tc"])) {
      const b = Ct(x["a:tcPr"]), w = Math.max(1, At(x.rowSpan ?? b?.rowSpan, 1)), m = Math.max(1, At(x.gridSpan ?? b?.gridSpan, 1)), A = pe(x.hMerge ?? b?.hMerge) || pe(x.vMerge ?? b?.vMerge), k = y === 0, E = y + m >= s.length, T = {
        top: v === 0,
        right: i ? k : E,
        bottom: v + w >= l.length,
        left: i ? E : k
      }, L = ml(x["a:txBody"]), P = bf(
        d,
        r,
        v,
        y,
        T,
        E,
        e,
        L
      ), R = rf(e.textStyles.other, P.textStyle?.paragraphAlign), B = Re(
        yl(R, 0).run,
        P.textStyle?.run ?? {}
      ), W = Te(b, e.theme, e.colorMap, void 0, e), H = Ef(b, e.theme, e.colorMap), q = hl(
        x["a:txBody"],
        e,
        void 0,
        P.textStyle?.run ?? {},
        void 0,
        R
      ), Q = q.styleFlags.verticalAlign || b?.anchor != null, lt = Cf(
        kf(
          Mf(
            q.frame ?? vl(e.theme, B, L),
            b
          ),
          B
        ),
        Q
      );
      u.push({
        row: v,
        column: y,
        rowSpan: w,
        colSpan: m,
        isMergedContinuation: A,
        fill: W.hasFill ? W.fill : P.fill ?? { type: "none" },
        borders: _l(P.borders, H),
        textFrame: lt
      }), y += m > 1 || A ? 1 : m;
    }
  }), {
    item: {
      id: be("table"),
      name: Oe(t, ["p:nvGraphicFramePr", "p:cNvPr"]) ?? "table",
      kind: "table",
      transform: o.transform,
      fill: { type: "none" },
      order: De(t, e.orderedNodeOrders),
      groupPath: [...e.group.groupPath],
      ...a,
      columns: s,
      rows: c,
      ...i ? { rightToLeft: !0 } : {},
      cells: u
    },
    hasTransform: o.hasTransform,
    hasText: u.some((f) => Ue(f.textFrame)),
    hasFill: !1,
    hasLine: !1
  };
}
function Ph(t, e, n) {
  const r = e["dgm:relIds"], i = typeof r?.["r:dm"] == "string" ? String(r["r:dm"]) : void 0;
  if (!i)
    return [];
  const o = n.relationships[i];
  if (!o || o.type !== Xt.diagramData)
    return [];
  const a = n.diagramDataModels[o.target], s = il(a);
  if (!s)
    return [];
  const l = n.relationships[s];
  if (!l || l.type !== Xt.diagramDrawing)
    return [];
  const c = n.diagramDrawings[l.target];
  if (!c)
    return [];
  const d = De(t, n.orderedNodeOrders), u = Oe(t, ["p:nvGraphicFramePr", "p:cNvPr"]) ?? be("diagram"), h = {
    ...n,
    inDiagram: !0,
    orderedTextFrames: Lr(c.ordered),
    orderedShapeNodes: Fr(c.ordered),
    orderedNodeOrders: Nr(c.ordered),
    group: sl(t["p:xfrm"], n.group, u)
  };
  return Yn(c.tree, h).map((f, v) => ({
    ...f,
    item: {
      ...f.item,
      order: d + v / 1e3
    }
  }));
}
async function $h(t, e) {
  const n = {}, r = {}, i = Object.values(e).filter((o) => o.type === Xt.diagramData);
  for (const o of i) {
    if (!(o.target in n)) {
      const u = await wn(t, o.target);
      n[o.target] = u?.["dgm:dataModel"] ?? null;
    }
    const a = il(n[o.target]);
    if (!a)
      continue;
    const s = e[a];
    if (!s || s.type !== Xt.diagramDrawing || s.target in r)
      continue;
    const { xml: l, ordered: c } = await Sn(t, s.target), d = Ct(Ct(l?.["dsp:drawing"])?.["dsp:spTree"]);
    r[s.target] = d ? {
      tree: vr(d, "dsp:", "p:"),
      ordered: vr(c, "dsp:", "p:")
    } : null;
  }
  return {
    dataModels: n,
    drawings: r
  };
}
async function jh(t, e) {
  const n = {}, r = Object.values(e).filter((i) => i.type === Xt.chart);
  for (const i of r) {
    const { xml: o, ordered: a } = await Sn(t, i.target), s = o?.["c:chartSpace"];
    if (!s) {
      n[i.target] = null;
      continue;
    }
    const l = a ? Gt(a, "c:chartSpace") : void 0;
    n[i.target] = { node: s, orderedChart: l ? Gt(l, "c:chart") : void 0 };
  }
  return n;
}
function il(t) {
  const e = al(t, "dsp:dataModelExt");
  return typeof e?.relId == "string" ? String(e.relId) : void 0;
}
function al(t, e) {
  if (!t || typeof t != "object")
    return;
  if (!Array.isArray(t) && e in t)
    return Ct(t[e]);
  const n = Array.isArray(t) ? t : Object.values(t);
  for (const r of n) {
    const i = al(r, e);
    if (i)
      return i;
  }
}
function Ke(t, e) {
  return {
    a: t.a * e.a + t.c * e.b,
    b: t.b * e.a + t.d * e.b,
    c: t.a * e.c + t.c * e.d,
    d: t.b * e.c + t.d * e.d,
    e: t.a * e.e + t.c * e.f + t.e,
    f: t.b * e.e + t.d * e.f + t.f
  };
}
function rr(t, e) {
  return { a: 1, b: 0, c: 0, d: 1, e: t, f: e };
}
function Oh(t, e) {
  return { a: t, b: 0, c: 0, d: e, e: 0, f: 0 };
}
function Hh(t, e) {
  return {
    a: t ? -1 : 1,
    b: 0,
    c: 0,
    d: e ? -1 : 1,
    e: 0,
    f: 0
  };
}
function zh(t) {
  const e = t * Math.PI / 180, n = Math.cos(e), r = Math.sin(e);
  return {
    a: n,
    b: r,
    c: -r,
    d: n,
    e: 0,
    f: 0
  };
}
function ol(t, e, n) {
  return {
    x: t.a * e + t.c * n + t.e,
    y: t.b * e + t.d * n + t.f
  };
}
function vr(t, e, n) {
  if (Array.isArray(t))
    return t.map((o) => vr(o, e, n));
  if (!t || typeof t != "object")
    return t;
  const r = t, i = {};
  for (const [o, a] of Object.entries(r)) {
    const s = o.startsWith(e) ? `${n}${o.slice(e.length)}` : o;
    i[s] = vr(a, e, n);
  }
  return i;
}
function Be(t, e) {
  if (!t)
    return {
      transform: {
        x: e.offsetX,
        y: e.offsetY,
        width: 0,
        height: 0,
        rotation: e.rotation,
        flipH: !1,
        flipV: !1
      },
      hasTransform: !1
    };
  const n = t["a:off"] ?? t.off, r = t["a:ext"] ?? t.ext, i = Bt(At(n?.x, 0)), o = Bt(At(n?.y, 0)), a = Bt(At(r?.cx, 0)), s = Bt(At(r?.cy, 0)), l = a * e.scaleX, c = s * e.scaleY, d = ol(e.matrix, i + a / 2, o + s / 2);
  return {
    transform: {
      x: d.x - l / 2,
      y: d.y - c / 2,
      width: l,
      height: c,
      rotation: zn(At(t.rot, 0)) + e.rotation,
      flipH: t.flipH === "1" !== e.flipH,
      flipV: t.flipV === "1" !== e.flipV
    },
    hasTransform: !0
  };
}
function sl(t, e, n) {
  return ll(t, e, n, !0);
}
function ll(t, e, n, r = !0) {
  if (!t)
    return {
      ...e,
      groupPath: r && n ? [...e.groupPath, n] : [...e.groupPath]
    };
  const i = t["a:off"], o = t["a:ext"], a = t["a:chOff"], s = t["a:chExt"], l = Bt(At(i?.x, 0)), c = Bt(At(i?.y, 0)), d = o ? Bt(At(o.cx, 0)) : void 0, u = o ? Bt(At(o.cy, 0)) : void 0, h = a ? Bt(At(a.x, 0)) : 0, f = a ? Bt(At(a.y, 0)) : 0, v = s ? Bt(At(s.cx, 0)) : d, y = s ? Bt(At(s.cy, 0)) : u, x = d === void 0 || v === void 0 || v === 0 ? 1 : d / v, b = u === void 0 || y === void 0 || y === 0 ? 1 : u / y, w = zn(At(t.rot, 0)), m = t.flipH === "1", A = t.flipV === "1", k = l + (d ?? 0) / 2, E = c + (u ?? 0) / 2, T = Ke(
    Ke(
      Ke(
        Ke(
          Ke(rr(k, E), zh(w)),
          Hh(m, A)
        ),
        rr(-k, -E)
      ),
      rr(l, c)
    ),
    Ke(Oh(x, b), rr(-h, -f))
  ), L = Ke(e.matrix, T), P = ol(L, 0, 0);
  return {
    offsetX: P.x,
    offsetY: P.y,
    scaleX: e.scaleX * x,
    scaleY: e.scaleY * b,
    rotation: e.rotation + w,
    flipH: e.flipH !== m,
    flipV: e.flipV !== A,
    matrix: L,
    fill: e.fill,
    groupPath: r && n ? [...e.groupPath, n] : [...e.groupPath]
  };
}
function cl(t) {
  return {
    relationships: t.relationships,
    warnings: t.warnings,
    slidePath: t.slidePath,
    groupFill: t.group.fill ? de(t.group.fill) : void 0
  };
}
function dl(t, e) {
  const n = Te(t, e.theme, e.colorMap, void 0, cl(e));
  return n.hasFill ? de(n.fill) : e.group.fill ? de(e.group.fill) : void 0;
}
function Te(t, e, n, r, i) {
  if (!t)
    return {
      fill: { type: "none" },
      hasFill: !1
    };
  if (t["a:grpFill"] !== void 0)
    return {
      fill: i?.groupFill ? de(i.groupFill) : { type: "none" },
      hasFill: !0
    };
  if (t["a:noFill"] !== void 0)
    return {
      fill: { type: "none" },
      hasFill: !0
    };
  const o = t["a:solidFill"];
  if (o) {
    const c = ge(o, e, n, r);
    return {
      fill: {
        type: "solid",
        color: c.color,
        alpha: c.alpha
      },
      hasFill: !0
    };
  }
  const a = t["a:blipFill"];
  if (a) {
    const c = Yh(a, i);
    if (c)
      return {
        fill: c,
        hasFill: !0
      };
  }
  const s = t["a:pattFill"];
  if (s) {
    const c = Gh(s, e, n, r);
    if (c)
      return {
        fill: c,
        hasFill: !0
      };
  }
  const l = t["a:gradFill"];
  if (l) {
    const c = Uh(l, e, n, r);
    if (c)
      return {
        fill: c,
        hasFill: !0
      };
  }
  return {
    fill: { type: "none" },
    hasFill: !1
  };
}
function _n(t, e, n, r) {
  if (!t)
    return {
      line: void 0,
      hasLine: !1
    };
  if (t["a:noFill"] !== void 0)
    return {
      line: void 0,
      hasLine: !0
    };
  const i = Te(t, e, n, r);
  return {
    line: {
      color: wr(i.fill),
      alpha: Sr(i.fill),
      width: Bt(At(t.w, 0)),
      dash: t["a:prstDash"]?.val ? String(t["a:prstDash"].val) : void 0,
      compound: Ff(t.cmpd),
      lineCap: Lf(t.cap),
      lineJoin: Nf(t),
      miterLimit: Rf(t),
      headEnd: Eo(t["a:headEnd"]?.type),
      tailEnd: Eo(t["a:tailEnd"]?.type)
    },
    hasLine: !0
  };
}
function br(t, e, n) {
  if (n) {
    if (!t)
      return;
    if (!e)
      return t;
    const r = { ...e };
    for (const [i, o] of Object.entries(t))
      o !== void 0 && (r[String(i)] = o);
    return r;
  }
  return e;
}
function Br(t, e, n, r) {
  const i = t?.["a:effectLst"]?.["a:outerShdw"] ?? t?.["a:outerShdw"];
  if (!i)
    return;
  const o = ge(i, e, n, r), a = zn(At(i.dir, 0)), s = Bt(At(i.dist, 0)), l = Bt(At(i.blurRad, 0)), c = Xh(s, a);
  return {
    color: o.color,
    alpha: o.alpha,
    blur: l,
    distance: s,
    angle: a,
    offsetX: c.x,
    offsetY: c.y
  };
}
function Xh(t, e) {
  const n = e * Math.PI / 180;
  return {
    x: Number((Math.cos(n) * t).toFixed(3)),
    y: Number((Math.sin(n) * t).toFixed(3))
  };
}
function la(t) {
  if (!t)
    return;
  const e = {
    left: ee(At(t.l, 0) / 1e5, 0, 1),
    right: ee(At(t.r, 0) / 1e5, 0, 1),
    top: ee(At(t.t, 0) / 1e5, 0, 1),
    bottom: ee(At(t.b, 0) / 1e5, 0, 1)
  };
  return e.left || e.right || e.top || e.bottom ? e : void 0;
}
function ca(t) {
  if (!t)
    return;
  let e = 1, n = !1;
  const r = Ct(t["a:alpha"]) ?? Ct(t.alpha);
  r?.amt != null && (e = ee(At(r.amt, 1e5) / 1e5, 0, 1), n = !0);
  const i = Ct(t["a:alphaMod"]) ?? Ct(t.alphaMod);
  i?.amt != null && (e *= ee(At(i.amt, 1e5) / 1e5, 0, 1), n = !0);
  const o = Ct(t["a:alphaModFix"]) ?? Ct(t.alphaModFix);
  o?.amt != null && (e *= ee(At(o.amt, 1e5) / 1e5, 0, 1), n = !0);
  const a = Ct(t["a:alphaOff"]) ?? Ct(t.alphaOff);
  return a?.amt != null && (e += At(a.amt, 0) / 1e5, n = !0), n ? ee(e, 0, 1) : void 0;
}
function Yh(t, e) {
  if (!t || !e)
    return;
  const n = t["a:blip"], r = n?.["r:embed"], i = n?.["r:link"], o = r ?? i;
  if (!o) {
    e.warnings.push(`Picture fill in ${e.slidePath} has no image relationship.`);
    return;
  }
  const a = e.relationships[o];
  if (!a) {
    e.warnings.push(`Missing image relationship ${o} in ${e.slidePath}.`);
    return;
  }
  if (a.type !== Xt.image || a.targetMode === "External") {
    e.warnings.push(`Unsupported picture fill relationship ${o} in ${e.slidePath}.`);
    return;
  }
  return {
    type: "picture",
    mediaId: a.target,
    crop: la(t["a:srcRect"]),
    tile: t["a:tile"] !== void 0,
    alpha: ca(n)
  };
}
function Gh(t, e, n, r) {
  if (!t)
    return;
  const i = t["a:fgClr"] ? ge(t["a:fgClr"], e, n, r) : void 0, o = t["a:bgClr"] ? ge(t["a:bgClr"], e, n, r) : void 0;
  return {
    type: "pattern",
    pattern: typeof t.prst == "string" ? t.prst : "pct5",
    foregroundColor: i?.color ?? e.colors.dk1,
    foregroundAlpha: i?.alpha,
    backgroundColor: o?.color ?? e.colors.lt1,
    backgroundAlpha: o?.alpha
  };
}
function ul(t) {
  return !t.hasFill || t.fill.type === "pattern";
}
function _i(t, e) {
  return t.fill.type === "pattern" && e?.hasFill ? e.fill : e?.fill ?? t.fill;
}
function ge(t, e, n, r) {
  const i = t["a:srgbClr"], o = t["a:schemeClr"], a = t["a:sysClr"];
  let s = "#000000", l, c;
  return i?.val ? (s = `#${String(i.val)}`.toUpperCase(), c = i) : o?.val ? (String(o.val) === "phClr" && r ? (s = r.color, l = r.alpha) : s = Jo(String(o.val), e.colors, n), c = o) : a?.lastClr && (s = `#${String(a.lastClr)}`.toUpperCase(), c = a), c?.["a:shade"]?.val && (s = gi(s, At(c["a:shade"].val, 1e5) / 1e5)), c?.["a:lumMod"]?.val && (s = Cc(s, At(c["a:lumMod"].val, 1e5) / 1e5)), c?.["a:lumOff"]?.val && (s = Ec(s, At(c["a:lumOff"].val, 0) / 1e5)), c?.["a:tint"]?.val != null && (s = Mc(s, At(c["a:tint"].val, 1e5) / 1e5)), {
    color: s,
    alpha: c?.["a:alpha"]?.val ? At(c["a:alpha"].val, 1e5) / 1e5 : l
  };
}
function Uh(t, e, n, r) {
  const i = Tt(t["a:gsLst"]?.["a:gs"]).map((s) => {
    const l = ge(s, e, n, r);
    return {
      position: ee(At(s?.pos, 0) / 1e5, 0, 1),
      color: l.color,
      alpha: l.alpha
    };
  }).sort((s, l) => s.position - l.position);
  if (!i.length)
    return;
  if (i.length === 1)
    return {
      type: "solid",
      color: i[0].color,
      alpha: i[0].alpha
    };
  const o = t["a:lin"], a = t["a:path"];
  return {
    type: "gradient",
    angle: zn(At(o?.ang, 0)),
    gradientType: a ? "path" : "linear",
    gradientPath: a?.path ? String(a.path) : void 0,
    gradientFillToRect: bo(a?.["a:fillToRect"]),
    gradientTileRect: bo(t["a:tileRect"]),
    stops: i
  };
}
function bo(t) {
  if (t != null)
    return {
      left: ir(t.l),
      top: ir(t.t),
      right: ir(t.r),
      bottom: ir(t.b)
    };
}
function ir(t) {
  return Number((At(t, 0) / 1e5).toFixed(5));
}
function wr(t) {
  if (t.type === "solid")
    return t.color;
  if (t.type === "gradient")
    return t.stops?.[0]?.color;
  if (t.type === "pattern")
    return t.foregroundColor ?? t.backgroundColor;
}
function Sr(t) {
  if (t.type === "solid")
    return t.alpha;
  if (t.type === "gradient")
    return t.stops?.[0]?.alpha;
  if (t.type === "pattern")
    return t.foregroundAlpha ?? t.backgroundAlpha;
}
function hl(t, e, n, r = {}, i, o, a = !1, s = !0) {
  const l = Gf();
  if (!t)
    return { frame: void 0, hasText: !1, styleFlags: l };
  const c = Ct(t["a:bodyPr"]);
  l.verticalAlign = c?.anchor != null, l.direction = c?.vert != null, l.wrap = c?.wrap != null, l.anchorCenter = c?.anchorCtr != null, l.padding.left = c?.lIns != null, l.padding.right = c?.rIns != null, l.padding.top = c?.tIns != null, l.padding.bottom = c?.bIns != null;
  const d = Nn(t["a:lstStyle"], e, o), u = a ? d : nf(d), h = n ? Ye(n, "a:p") : [], f = Tt(t["a:p"]).map(
    (b, w) => Jh(
      b,
      e,
      u,
      h[w],
      r,
      i,
      s
    )
  ), v = Wh(c);
  Wf(c, e);
  const y = {
    paragraphs: f.length ? f : [{ runs: [] }],
    verticalAlign: Sl(c?.anchor),
    direction: uf(c?.vert),
    wrap: Uf(c?.wrap),
    anchorCenter: pe(c?.anchorCtr),
    horizontalOverflow: Fo(c?.horzOverflow),
    verticalOverflow: Fo(c?.vertOverflow),
    columns: Math.max(1, At(c?.numCol, 1)),
    columnSpacing: c?.spcCol != null ? Bt(At(c.spcCol, 0)) : void 0,
    rtlColumns: pe(c?.rtlCol),
    fromWordArt: pe(c?.fromWordArt),
    padding: {
      left: Bt(At(c?.lIns, 91440)),
      right: Bt(At(c?.rIns, 91440)),
      top: Bt(At(c?.tIns, 45720)),
      bottom: Bt(At(c?.bIns, 45720))
    },
    autofit: v
  }, x = Vh(y);
  return {
    frame: x,
    hasText: Ue(x),
    styleFlags: l
  };
}
function Wh(t) {
  if (!t)
    return;
  const e = Ct(t["a:normAutofit"]);
  if (e)
    return {
      type: "normal",
      fontScale: wo(e.fontScale),
      lineSpaceReduction: wo(e.lnSpcReduction)
    };
  if (t["a:spAutoFit"] !== void 0)
    return {
      type: "shape"
    };
  if (t["a:noAutofit"] !== void 0)
    return {
      type: "none"
    };
}
function wo(t) {
  if (t == null)
    return;
  const e = At(t, NaN);
  if (!(!Number.isFinite(e) || e <= 0))
    return ee(e / 1e5, 0.01, 1);
}
function Vh(t) {
  const e = t.autofit;
  if (!e || e.type !== "normal")
    return t;
  const n = e.fontScale ?? 1, r = e.lineSpaceReduction ?? 0;
  return Math.abs(n - 1) < 1e-4 && r <= 1e-4 ? t : {
    ...t,
    paragraphs: t.paragraphs.map((i) => {
      const o = {
        ...i,
        runs: i.runs.map((a) => ({
          ...a,
          fontSize: a.fontSize != null ? Number((a.fontSize * n).toFixed(3)) : a.fontSize
        }))
      };
      return i.lineHeight != null ? i.lineHeightUnit === "px" ? o.lineHeight = Number((i.lineHeight * n).toFixed(3)) : o.lineHeight = Number((i.lineHeight * Math.max(0.2, 1 - r)).toFixed(4)) : r > 1e-4 && (o.lineHeight = Number((1 * Math.max(0.2, 1 - r)).toFixed(4)), o.lineHeightUnit = "multiple"), i.spaceBefore != null && (o.spaceBefore = Number((i.spaceBefore * n).toFixed(3))), i.spaceAfter != null && (o.spaceAfter = Number((i.spaceAfter * n).toFixed(3))), i.marginLeft != null && (o.marginLeft = Number((i.marginLeft * n).toFixed(3))), i.indent != null && (o.indent = Number((i.indent * n).toFixed(3))), i.tabStops?.length && (o.tabStops = i.tabStops.map((a) => Number((a * n).toFixed(3)))), o;
    })
  };
}
function Jh(t, e, n, r, i = {}, o, a = !0) {
  const s = t["a:pPr"], l = s?.lvl != null ? At(s.lvl, 0) : 0, c = yl(n, l), d = Ei(s, e), u = Re(
    Re(c.run, i),
    d.run
  ), h = s?.["a:buNone"] !== void 0, f = r ? fl(t, r, e, u, a) : pl(t, e, u, a);
  if (!f.length) {
    const v = Gn(
      t["a:endParaRPr"],
      e,
      void 0,
      a && !u.fontFamily
    ), y = Re(u, v);
    f.push({
      text: (t["a:endParaRPr"], ""),
      ...y,
      fontFamily: y.fontFamily ?? (a ? e.theme.fonts.minor : void 0)
    });
  }
  return {
    align: d.align ?? c.align ?? o,
    level: s?.lvl != null ? l : void 0,
    bullet: h ? void 0 : da(c.bullet, d.bullet) ?? void 0,
    bulletDisabled: h || void 0,
    marginLeft: d.marginLeft ?? c.marginLeft,
    indent: d.indent ?? c.indent,
    spaceBefore: d.spaceBefore ?? c.spaceBefore,
    spaceAfter: d.spaceAfter ?? c.spaceAfter,
    lineHeight: d.lineHeight ?? c.lineHeight,
    lineHeightUnit: d.lineHeightUnit ?? c.lineHeightUnit,
    tabStops: d.tabStops ?? c.tabStops,
    runs: f
  };
}
function fl(t, e, n, r, i) {
  const o = [], a = Tt(t["a:r"]), s = Tt(t["a:fld"]), l = Tt(t["a:sym"]), c = Tt(t["a:br"]), d = Tt(t["a:tab"]), u = Tt(t["a:softHyphen"]), h = Tt(t["a:noBreakHyphen"]);
  let f = 0, v = 0, y = 0, x = 0, b = 0, w = 0, m = 0;
  for (const A of e) {
    if (Object.prototype.hasOwnProperty.call(A, "a:r")) {
      const k = a[f];
      f += 1, k && o.push(gn(k, n, r, i));
      continue;
    }
    if (Object.prototype.hasOwnProperty.call(A, "a:fld")) {
      const k = s[v];
      v += 1, k && o.push(gn(k, n, r, i));
      continue;
    }
    if (Object.prototype.hasOwnProperty.call(A, "a:sym")) {
      const k = l[y];
      y += 1, k && o.push(ki(k, n, r));
      continue;
    }
    if (Object.prototype.hasOwnProperty.call(A, "a:br")) {
      o.push(Ae(c[x], n, r, `
`, i)), x += 1;
      continue;
    }
    if (Object.prototype.hasOwnProperty.call(A, "a:tab")) {
      o.push(Ae(d[b], n, r, "	", i)), b += 1;
      continue;
    }
    if (Object.prototype.hasOwnProperty.call(A, "a:softHyphen")) {
      o.push(Ae(u[w], n, r, wi, i)), w += 1;
      continue;
    }
    Object.prototype.hasOwnProperty.call(A, "a:noBreakHyphen") && (o.push(Ae(h[m], n, r, Si, i)), m += 1);
  }
  for (; f < a.length; f += 1)
    o.push(gn(a[f], n, r, i));
  for (; v < s.length; v += 1)
    o.push(gn(s[v], n, r, i));
  for (; y < l.length; y += 1)
    o.push(ki(l[y], n, r));
  for (; x < c.length; x += 1)
    o.push(Ae(c[x], n, r, `
`, i));
  for (; b < d.length; b += 1)
    o.push(Ae(d[b], n, r, "	", i));
  for (; w < u.length; w += 1)
    o.push(Ae(u[w], n, r, wi, i));
  for (; m < h.length; m += 1)
    o.push(Ae(h[m], n, r, Si, i));
  return o;
}
function pl(t, e, n, r) {
  const i = [];
  for (const o of Tt(t["a:r"]))
    i.push(gn(o, e, n, r));
  for (const o of Tt(t["a:fld"]))
    i.push(gn(o, e, n, r));
  for (const o of Tt(t["a:sym"]))
    i.push(ki(o, e, n));
  for (const o of Tt(t["a:br"]))
    i.push(Ae(o, e, n, `
`, r));
  for (const o of Tt(t["a:tab"]))
    i.push(Ae(o, e, n, "	", r));
  for (const o of Tt(t["a:softHyphen"]))
    i.push(Ae(o, e, n, wi, r));
  for (const o of Tt(t["a:noBreakHyphen"]))
    i.push(Ae(o, e, n, Si, r));
  return i;
}
function ki(t, e, n) {
  const r = typeof t?.font == "string" ? Ir(t.font, e.theme, typeof t?.lang == "string" ? t.lang : void 0) : n.fontFamily;
  return {
    text: typeof t?.char == "string" ? kl(t.char) : "",
    ...n,
    fontFamily: r ?? e.theme.fonts.minor
  };
}
function Ae(t, e, n, r, i = !0) {
  const o = pa(r), a = Re(
    n,
    Gn(Ct(t?.["a:rPr"]), e, o, i && !n.fontFamily)
  );
  return {
    text: r,
    ...a,
    fontFamily: a.fontFamily ?? (i ? Ie("minor", e.theme, o) : void 0)
  };
}
function gn(t, e, n = {}, r = !0) {
  const i = Zh(t, e) ?? "", o = Ct(t["a:rPr"]) ?? t, a = pa(i), s = qh(
    Re(n, Gn(o, e, a, r && !n.fontFamily)),
    Ct(o["a:hlinkClick"]),
    e
  ), l = sn(o["a:hlinkClick"], e);
  return {
    text: i,
    ...s,
    fontFamily: s.fontFamily ?? (r ? Ie("minor", e.theme, a) : void 0),
    ...l
  };
}
function Ln(t) {
  const e = typeof t == "string" ? t : Ct(t)?.["#text"];
  return typeof e == "string" ? e : void 0;
}
function Zh(t, e) {
  const n = Ln(t["a:t"]), r = typeof t.type == "string" ? t.type.trim().toLowerCase() : "", i = e.slideIndexByPath[e.slidePath];
  return i == null ? n : (r.includes("slidenum") || r.includes("slidenumber")) && Rl((n ?? "").trim()) ? String(i + 1) : n;
}
function qh(t, e, n) {
  return e ? {
    ...t,
    color: t.color ?? n.theme.colors.hlink ?? Qt.colors.hlink,
    underline: t.underline ?? !0
  } : t;
}
function Gn(t, e, n, r = !0) {
  if (!t)
    return {};
  const i = {}, o = typeof t.lang == "string" ? t.lang : n, a = t["a:solidFill"] ? ge(t["a:solidFill"], e.theme, e.colorMap) : void 0, s = t["a:highlight"] ? ge(t["a:highlight"], e.theme, e.colorMap) : void 0, l = Kh(t, o);
  return t.b != null && (i.bold = t.b === "1" || t.b === "true"), t.i != null && (i.italic = t.i === "1" || t.i === "true"), t.u != null && (i.underline = String(t.u) !== "none"), t.strike != null && (i.strike = String(t.strike) !== "noStrike"), a && (i.color = a.color, i.colorAlpha = a.alpha), s && (i.highlightColor = s.color, i.highlightAlpha = s.alpha), t.sz != null && (i.fontSize = Un(At(t.sz, 1800) / 100)), l?.typeface ? i.fontFamily = Ir(
    String(l.typeface),
    e.theme,
    o
  ) : r && o && (i.fontFamily = Ie("minor", e.theme, o)), t.baseline != null && (i.baselineShift = At(t.baseline, 0) / 1e5), i;
}
function Kh(t, e) {
  const n = Ct(t["a:latin"]) ?? Ct(t.latin), r = Ct(t["a:ea"]) ?? Ct(t.ea), i = Ct(t["a:cs"]) ?? Ct(t.cs);
  if (e) {
    const o = e.trim().toLowerCase();
    if (o.startsWith("zh") || o.startsWith("ja") || o.startsWith("ko"))
      return r ?? n ?? i;
    if (o.startsWith("ar") || o.startsWith("he") || o.startsWith("fa") || o.startsWith("ur"))
      return i ?? n ?? r;
  }
  return n ?? r ?? i;
}
function Qh(t, e, n, r) {
  const i = t?.["a:fontRef"];
  if (!i)
    return;
  const o = {}, a = typeof i.idx == "string" ? i.idx.trim().toLowerCase() : "";
  return a === "major" ? o.fontFamily = Ie("major", e, r) : a === "minor" && (o.fontFamily = Ie("minor", e, r)), (i["a:srgbClr"] || i["a:schemeClr"] || i["a:sysClr"]) && (o.color = ge(i, e, n).color), Object.keys(o).length ? o : void 0;
}
function Ir(t, e, n) {
  const r = t.trim();
  return r ? /^\+mj(?:-|$)/i.test(r) ? So("major", r, e, n) ?? e.fonts.major ?? Qt.fonts.major ?? r : /^\+mn(?:-|$)/i.test(r) ? So("minor", r, e, n) ?? e.fonts.minor ?? Qt.fonts.minor ?? r : r : e.fonts.minor ?? Qt.fonts.minor ?? t;
}
function Ie(t, e, n) {
  const r = t === "major" ? e.fonts.majorScripts : e.fonts.minorScripts, i = t === "major" ? e.fonts.major ?? Qt.fonts.major : e.fonts.minor ?? Qt.fonts.minor, o = gl(n, "lt");
  return (o ? r?.[o] : void 0) ?? i ?? Qt.fonts.minor ?? "Calibri";
}
function So(t, e, n, r) {
  const o = e.trim().toLowerCase().replace(/^\+m[jn]-/, ""), a = t === "major" ? n.fonts.majorScripts : n.fonts.minorScripts, s = t === "major" ? n.fonts.major : n.fonts.minor;
  if (o === "lt")
    return s ?? void 0;
  const l = gl(r, o);
  return (l ? a?.[l] : void 0) ?? s ?? void 0;
}
function gl(t, e) {
  const n = (t ?? "").trim().toLowerCase();
  return n ? n.startsWith("zh") ? "Hans" : n.startsWith("ja") ? "Jpan" : n.startsWith("ko") ? "Hang" : n.startsWith("ar") ? "Arab" : n.startsWith("he") ? "Hebr" : n.startsWith("th") ? "Thai" : Ao(e) : Ao(e);
}
function ml(t) {
  if (!t)
    return;
  const e = Mi(t);
  if (e)
    return e;
  const n = Ci(t);
  if (/[\u4E00-\u9FFF]/.test(n))
    return "zh-CN";
  if (/[\u3040-\u30FF]/.test(n))
    return "ja-JP";
  if (/[\u1100-\u11FF\u3130-\u318F\uAC00-\uD7AF]/.test(n))
    return "ko-KR";
}
function Mi(t) {
  if (!t || typeof t != "object")
    return;
  if (Array.isArray(t)) {
    for (const n of t) {
      const r = Mi(n);
      if (r)
        return r;
    }
    return;
  }
  const e = t;
  if (typeof e.lang == "string" && e.lang.trim().length)
    return e.lang;
  for (const n of Object.values(e)) {
    const r = Mi(n);
    if (r)
      return r;
  }
}
function Ci(t) {
  if (typeof t == "string")
    return t;
  if (!t || typeof t != "object")
    return "";
  if (Array.isArray(t))
    return t.map((r) => Ci(r)).join("");
  const e = t;
  let n = "";
  for (const [r, i] of Object.entries(e)) {
    if (r === "a:t" && typeof i == "string") {
      n += i;
      continue;
    }
    n += Ci(i);
  }
  return n;
}
function Ao(t) {
  switch (t.toLowerCase()) {
    case "ea":
      return "Hans";
    case "cs":
      return "Arab";
    case "lt":
      return;
    default:
      return;
  }
}
function Re(t, e) {
  const n = {
    ...t,
    ...e
  }, r = Ar(t.color, t.colorAlpha, e.color, e.colorAlpha);
  n.color = r.color, n.colorAlpha = r.alpha;
  const i = Ar(
    t.highlightColor,
    t.highlightAlpha,
    e.highlightColor,
    e.highlightAlpha
  );
  return n.highlightColor = i.color, n.highlightAlpha = i.alpha, n;
}
function Ge(t) {
  return {
    textBox: xe(t),
    title: xe(t),
    body: xe(t),
    other: xe(t)
  };
}
function tf(t) {
  return {
    textBox: xe(t.textBox),
    title: xe(t.title),
    body: xe(t.body),
    other: xe(t.other)
  };
}
function xe(t) {
  const e = t?.default, n = Fn(e), r = {};
  for (let i = 0; i < 9; i += 1)
    r[i] = Fn(t?.levels[i] ?? e);
  return {
    default: n,
    levels: r
  };
}
function Fn(t) {
  return {
    align: t?.align,
    bullet: xl(t?.bullet),
    marginLeft: t?.marginLeft,
    indent: t?.indent,
    spaceBefore: t?.spaceBefore,
    spaceAfter: t?.spaceAfter,
    lineHeight: t?.lineHeight,
    lineHeightUnit: t?.lineHeightUnit,
    tabStops: t?.tabStops ? [...t.tabStops] : void 0,
    run: t?.run ? { ...t.run } : {}
  };
}
function _o(t) {
  return {
    run: t?.run ? { ...t.run } : {}
  };
}
function ef(t) {
  const e = {
    default: _o(t.default),
    levels: {}
  };
  for (let n = 0; n < 9; n += 1)
    e.levels[n] = _o(t.levels[n] ?? t.default);
  return e;
}
function nf(t) {
  const e = xe(t);
  e.default.lineHeight = void 0, e.default.lineHeightUnit = void 0;
  for (let n = 0; n < 9; n += 1) {
    const r = e.levels[n];
    r && (r.lineHeight = void 0, r.lineHeightUnit = void 0);
  }
  return e;
}
function rf(t, e) {
  const n = xe(t);
  if (!e)
    return n;
  n.default.align = e;
  for (let r = 0; r < 9; r += 1) {
    const i = n.levels[r];
    i && (i.align = e);
  }
  return n;
}
function af(t, e, n = Ge()) {
  return t ? {
    textBox: xe(n.textBox),
    title: Nn(t["p:titleStyle"], e, n.title),
    body: Nn(t["p:bodyStyle"], e, n.body),
    other: Nn(t["p:otherStyle"], e, n.other)
  } : tf(n);
}
function of(t, e, n = !1) {
  if (!e && n)
    return t.textBox;
  switch (e?.type) {
    case "title":
    case "ctrTitle":
      return t.title;
    case "body":
    case "obj":
    case "subTitle":
      return t.body;
    default:
      return ef(t.other);
  }
}
function Nn(t, e, n = xe()) {
  if (!t)
    return xe(n);
  const r = Ei(t["a:defPPr"], e), i = ci(
    Fn(n.default),
    r
  ), o = {};
  for (let a = 0; a < 9; a += 1) {
    const s = Ei(t[`a:lvl${a + 1}pPr`], e), l = n.levels[a] ?? n.default;
    o[a] = ci(
      ci(Fn(l), Fn(r)),
      s
    );
  }
  return {
    default: i,
    levels: o
  };
}
function Ei(t, e) {
  return {
    align: wl(t?.algn),
    bullet: t?.["a:buNone"] !== void 0 ? null : Bf(t, e),
    marginLeft: t?.marL != null ? Bt(At(t.marL, 0)) : void 0,
    indent: t?.indent != null ? Bt(At(t.indent, 0)) : void 0,
    spaceBefore: To(t?.["a:spcBef"]),
    spaceAfter: To(t?.["a:spcAft"]),
    ...Df(t?.["a:lnSpc"]),
    tabStops: If(t?.["a:tabLst"]),
    run: Gn(t?.["a:defRPr"], e)
  };
}
function yl(t, e) {
  return t.levels[e] ?? t.default;
}
function xl(t) {
  return t && typeof t == "object" ? { ...t } : t;
}
function da(t, e) {
  return e === void 0 ? xl(t) : e === null ? null : !t || t === null ? { ...e } : {
    char: e.char !== void 0 ? e.char : e.autoType !== void 0 ? void 0 : t.char,
    autoType: e.autoType !== void 0 ? e.autoType : e.char !== void 0 ? void 0 : t.autoType,
    startAt: e.autoType !== void 0 ? e.startAt ?? t.startAt : e.char !== void 0 ? void 0 : e.startAt ?? t.startAt,
    fontFamily: e.fontFamily ?? t.fontFamily,
    color: e.color ?? t.color,
    colorAlpha: e.colorAlpha ?? t.colorAlpha
  };
}
function ci(t, e) {
  return {
    align: e.align ?? t.align,
    bullet: da(t.bullet, e.bullet),
    marginLeft: e.marginLeft ?? t.marginLeft,
    indent: e.indent ?? t.indent,
    spaceBefore: e.spaceBefore ?? t.spaceBefore,
    spaceAfter: e.spaceAfter ?? t.spaceAfter,
    lineHeight: e.lineHeight ?? t.lineHeight,
    lineHeightUnit: e.lineHeightUnit ?? t.lineHeightUnit,
    tabStops: e.tabStops ?? t.tabStops,
    run: Re(t.run, e.run)
  };
}
function vl(t, e = {}, n) {
  return {
    paragraphs: [
      {
        runs: [
          {
            text: "",
            ...e,
            fontFamily: e.fontFamily ?? Ie("minor", t, n)
          }
        ]
      }
    ],
    verticalAlign: "top",
    direction: "horizontal",
    wrap: "square",
    anchorCenter: !1,
    horizontalOverflow: "overflow",
    verticalOverflow: "overflow",
    columns: 1,
    rtlColumns: !1,
    fromWordArt: !1,
    padding: {
      top: Bt(45720),
      right: Bt(91440),
      bottom: Bt(45720),
      left: Bt(91440)
    },
    autofit: {
      type: "none"
    }
  };
}
function ua(t, e, n, r, i) {
  const o = t?.["p:bg"], a = o?.["p:bgPr"];
  if (!a) {
    const l = o?.["p:bgRef"];
    if (!l)
      return;
    const c = ha(l, e, n, r);
    if (c?.hasFill)
      return c.fill;
    const d = ge(l, e, n);
    return {
      type: "solid",
      color: d.color,
      alpha: d.alpha
    };
  }
  const s = Te(a, e, n, void 0, i);
  return s.fill.type === "none" ? {
    type: "solid",
    color: e.colors.lt1
  } : s.fill;
}
function sf(t, e) {
  return {
    fills: ko(
      t?.["a:fillStyleLst"],
      e ? Gt(e, "a:fillStyleLst") : void 0
    ),
    backgroundFills: ko(
      t?.["a:bgFillStyleLst"],
      e ? Gt(e, "a:bgFillStyleLst") : void 0
    ),
    lines: lf(
      t?.["a:lnStyleLst"],
      e ? Gt(e, "a:lnStyleLst") : void 0
    ),
    effects: cf(
      t?.["a:effectStyleLst"],
      e ? Gt(e, "a:effectStyleLst") : void 0
    )
  };
}
function ko(t, e) {
  const n = [], r = {
    "a:solidFill": 0,
    "a:gradFill": 0,
    "a:noFill": 0,
    "a:pattFill": 0
  };
  for (const i of e ?? []) {
    const [o] = Object.keys(i);
    if (o !== "a:solidFill" && o !== "a:gradFill" && o !== "a:noFill" && o !== "a:pattFill")
      continue;
    const s = Tt(t?.[o])[r[o]];
    r[o] += 1, n.push({
      tag: o,
      node: Ct(s) ?? {}
    });
  }
  return n;
}
function lf(t, e) {
  const n = [], r = Tt(t?.["a:ln"]);
  let i = 0;
  for (const o of e ?? [])
    Object.prototype.hasOwnProperty.call(o, "a:ln") && (n.push(Ct(r[i]) ?? {}), i += 1);
  return n;
}
function cf(t, e) {
  const n = [], r = Tt(t?.["a:effectStyle"]);
  let i = 0;
  for (const o of e ?? [])
    Object.prototype.hasOwnProperty.call(o, "a:effectStyle") && (n.push(Ct(r[i]) ?? {}), i += 1);
  return n.length ? n : r.map((o) => Ct(o) ?? {});
}
function bl(t, e, n, r) {
  const i = t?.["a:fillRef"];
  return i ? ha(i, e, n, r) : void 0;
}
function ha(t, e, n, r) {
  const i = ge(t, e, n), o = At(t.idx, 0), a = o >= 1001 ? r.backgroundFills : r.fills, s = o >= 1001 ? o - 1001 : o - 1, l = a[s];
  if (l) {
    const c = Te({ [l.tag]: l.node }, e, n, i);
    if (c.hasFill)
      return c;
  }
  return {
    fill: {
      type: "solid",
      color: i.color,
      alpha: i.alpha
    },
    hasFill: !0
  };
}
function Dr(t, e, n, r) {
  const i = t?.["a:lnRef"];
  if (!i)
    return;
  const o = ge(i, e, n), a = r.lines[Math.max(0, At(i.idx, 1) - 1)];
  if (a) {
    const s = _n(a, e, n, o);
    if (s.hasLine)
      return s;
  }
  return {
    line: {
      color: o.color,
      alpha: o.alpha,
      width: 1
    },
    hasLine: !0
  };
}
function fa(t, e, n, r) {
  const i = t?.["a:effectRef"];
  if (!i)
    return;
  const o = ge(i, e, n), a = r.effects[Math.max(0, At(i.idx, 0))];
  return a ? Br(a, e, n, o) : void 0;
}
function df(t) {
  const e = typeof t == "string" ? t : "rect";
  switch (e) {
    case "rect":
    case "roundRect":
    case "snip1Rect":
    case "snip2SameRect":
    case "snip2DiagRect":
    case "snipRoundRect":
    case "round1Rect":
    case "round2SameRect":
    case "round2DiagRect":
    case "ellipse":
    case "diamond":
    case "triangle":
    case "rtTriangle":
    case "parallelogram":
    case "trapezoid":
    case "octagon":
    case "hexagon":
    case "heptagon":
    case "decagon":
    case "dodecagon":
    case "pentagon":
    case "star5":
    case "plaque":
    case "can":
    case "pie":
    case "chord":
    case "donut":
    case "arc":
    case "teardrop":
    case "leftCircularArrow":
    case "curvedRightArrow":
    case "curvedLeftArrow":
    case "curvedUpArrow":
    case "curvedDownArrow":
    case "smileyFace":
    case "frame":
    case "halfFrame":
    case "corner":
    case "diagStripe":
    case "plus":
    case "noSmoking":
    case "bevel":
    case "chevron":
    case "cloud":
    case "cube":
    case "homePlate":
    case "rightArrow":
    case "stripedRightArrow":
    case "notchedRightArrow":
    case "leftArrow":
    case "leftRightArrow":
    case "upArrow":
    case "downArrow":
    case "upDownArrow":
    case "quadArrow":
    case "leftRightUpArrow":
    case "bentArrow":
    case "uturnArrow":
    case "leftUpArrow":
    case "bentUpArrow":
    case "rightArrowCallout":
    case "leftRightArrowCallout":
    case "quadArrowCallout":
    case "leftArrowCallout":
    case "upArrowCallout":
    case "line":
      return e;
    default:
      return "unknown";
  }
}
function wl(t) {
  if (!(t == null || t === ""))
    switch (t) {
      case "ctr":
        return "center";
      case "r":
        return "right";
      case "just":
        return "justify";
      default:
        return "left";
    }
}
function Sl(t) {
  switch (t) {
    case "ctr":
    case "mid":
      return "middle";
    case "b":
    case "bot":
      return "bottom";
    default:
      return "top";
  }
}
function uf(t) {
  switch (t) {
    case "vert":
    case "eaVert":
    case "mongolianVert":
    case "wordArtVert":
      return "vertical";
    case "vert270":
    case "wordArtVertRtl":
      return "vertical270";
    default:
      return "horizontal";
  }
}
function hf(t, e) {
  const n = Ct(t?.["a:tableStyle"]);
  if (n) return Al(n);
  const r = t?.["a:tableStyleId"], i = typeof r == "string" ? r.trim().toUpperCase() : "";
  return i ? e.styles[i] ?? yf(i) : Ti(!0);
}
function Al(t) {
  return {
    wholeTbl: Ct(t["a:wholeTbl"]),
    band1H: Ct(t["a:band1H"]),
    band2H: Ct(t["a:band2H"]),
    band1V: Ct(t["a:band1V"]),
    band2V: Ct(t["a:band2V"]),
    firstRow: Ct(t["a:firstRow"]),
    lastRow: Ct(t["a:lastRow"]),
    firstCol: Ct(t["a:firstCol"]),
    lastCol: Ct(t["a:lastCol"]),
    nwCell: Ct(t["a:nwCell"]),
    neCell: Ct(t["a:neCell"]),
    swCell: Ct(t["a:swCell"]),
    seCell: Ct(t["a:seCell"])
  };
}
const ff = [
  "{793D81CF-94F2-401A-BA57-92F5A7B2D0C5}",
  "{B301B821-A1FF-4177-AEE7-76D212191A09}",
  "{9DCAF9ED-07DC-4A11-8D7F-57B35C25682E}",
  "{1FECB4D8-DB02-4DC6-A0A2-4F2EBAE1DC90}",
  "{1E171933-4619-4E11-9A3F-F7608DF75F80}",
  "{FABFCF23-3B69-468F-B69F-88F6DE6A72F2}",
  "{10A1B5D5-9B99-4C35-A422-299274C87663}"
], pf = [
  "{073A0DAA-6AF3-43AB-8588-CEC1D06C72B9}",
  "{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}",
  "{21E4AEA4-8DFA-4A89-87EB-49C32662AFE0}",
  "{F5AB1C69-6EDB-4FF4-983F-18BD219EF322}",
  "{00A15C55-8517-42AA-B614-E9B94910E393}",
  "{7DF18680-E054-41AD-8BC1-D1AEF772440D}",
  "{93296810-A885-4BE3-A3E7-6D5BEEA58F35}"
], gf = [
  "{9D7B26C5-4107-4FEC-AEDC-1716B250A1EF}",
  "{3B4B98B0-60AC-42C2-AFA5-B58CD77FA1E5}",
  "{0E3FDE45-AF77-4B5C-9715-49D594BDF05E}",
  "{C083E6E3-FA7D-4D7B-A595-EF9225AFEA82}",
  "{D27102A9-8310-4765-A935-A1911B00CA55}",
  "{5FD0F851-EC5A-4D38-B0AD-8093EC10F338}",
  "{68D230F3-CF80-4859-8CE7-A43EE81993B5}"
], mf = [
  "{69012ECD-51FC-41F1-AA8D-1B2483CD663E}",
  "{72833802-FEF1-4C79-8D5D-14CF1EAF98D9}",
  "{F2DE63D5-997A-4646-A377-4702673A728D}",
  "{17292A2E-F333-43FB-9621-5CBBE7FDCDCB}",
  "{5A111915-BE36-4E01-A7E5-04B1672EAD32}",
  "{912C8C85-51F0-491E-9774-3900AFEF0FD7}"
];
function yf(t) {
  if (t === "{5940675A-B579-460E-94D1-54222C63F5DA}") return Ti(!0);
  if (t === "{2D5ABB26-0587-4C30-8999-92F81FD0307C}") return Ti(!1);
  const e = gf.indexOf(t);
  if (e >= 0) return xf(e ? `accent${e}` : "tx1");
  const n = mf.indexOf(t);
  if (n >= 0) return vf(`accent${n + 1}`);
  const r = ff.indexOf(t);
  if (r >= 0) return Mo(r, 1);
  const i = pf.indexOf(t);
  if (!(i < 0))
    return Mo(i, 2);
}
function Ti(t) {
  const e = { "a:schemeClr": { val: "tx1" } }, n = { w: 12700, cmpd: "sng", "a:solidFill": e };
  return { wholeTbl: {
    "a:tcTxStyle": { "a:fontRef": { idx: "minor" }, ...e },
    "a:tcStyle": t ? { "a:tcBdr": {
      "a:left": n,
      "a:right": n,
      "a:top": n,
      "a:bottom": n,
      "a:insideH": n,
      "a:insideV": n
    } } : void 0
  } };
}
function Mo(t, e) {
  const n = t ? `accent${t}` : "dk1", r = (h, f) => ({
    "a:solidFill": { "a:schemeClr": { val: h, "a:tint": f == null ? void 0 : { val: f } } }
  }), i = (h) => ({ "a:fill": r(n, h) }), o = { w: 12700, cmpd: "sng", ...r(e === 1 ? n : "lt1") }, a = {
    "a:left": o,
    "a:right": o,
    "a:top": o,
    "a:bottom": o,
    "a:insideH": o
  }, s = { "a:fontRef": { idx: "minor" }, "a:schemeClr": { val: "dk1" } }, l = { ...s, b: "on", "a:schemeClr": { val: "lt1" } };
  if (e === 1) {
    const h = { "a:fill": r("lt1") }, f = { "a:tcStyle": i(2e4) };
    return {
      wholeTbl: { "a:tcStyle": { ...h, "a:tcBdr": a }, "a:tcTxStyle": s },
      band1H: f,
      band1V: f,
      firstRow: { "a:tcStyle": i(), "a:tcTxStyle": l },
      lastRow: { "a:tcStyle": { ...h, "a:tcBdr": { "a:top": o } }, "a:tcTxStyle": { b: "on" } }
    };
  }
  const c = { ...o, w: 38100 }, d = { "a:tcStyle": i(4e4) }, u = { "a:tcStyle": i(), "a:tcTxStyle": l };
  return {
    wholeTbl: { "a:tcStyle": { ...i(2e4), "a:tcBdr": { ...a, "a:insideV": o } }, "a:tcTxStyle": s },
    band1H: d,
    band1V: d,
    firstCol: u,
    lastCol: u,
    firstRow: { "a:tcStyle": { ...i(), "a:tcBdr": { "a:bottom": c } }, "a:tcTxStyle": l },
    lastRow: { "a:tcStyle": { ...i(), "a:tcBdr": { "a:top": c } }, "a:tcTxStyle": l }
  };
}
function xf(t) {
  const e = { w: 12700, cmpd: "sng", "a:solidFill": { "a:schemeClr": { val: t } } }, n = { "a:fill": { "a:noFill": {} } }, r = { "a:tcTxStyle": { b: "on" } }, i = { "a:tcStyle": { "a:fill": {
    "a:solidFill": { "a:schemeClr": { val: t, "a:alpha": { val: 2e4 } } }
  } } };
  return {
    wholeTbl: {
      "a:tcTxStyle": { "a:fontRef": { idx: "minor" }, "a:schemeClr": { val: "tx1" } },
      "a:tcStyle": { ...n, "a:tcBdr": { "a:top": e, "a:bottom": e } }
    },
    band1H: i,
    band1V: i,
    firstCol: r,
    lastCol: r,
    firstRow: { ...r, "a:tcStyle": { ...n, "a:tcBdr": { "a:bottom": e } } },
    lastRow: { ...r, "a:tcStyle": { ...n, "a:tcBdr": { "a:top": e } } }
  };
}
function vf(t) {
  const e = { "a:schemeClr": { val: t } }, n = { "a:lnRef": { idx: 1, ...e } }, r = { "a:ln": { "a:noFill": {} } }, i = { "a:top": n, "a:bottom": n }, o = { "a:left": n, "a:right": n }, a = { "a:tcStyle": { "a:tcBdr": o } }, s = { "a:tcTxStyle": { b: "on" } }, l = { "a:fontRef": { idx: "minor" } };
  return {
    wholeTbl: {
      "a:tcTxStyle": { ...l, "a:schemeClr": { val: "tx1" } },
      "a:tcStyle": {
        "a:fill": { "a:noFill": {} },
        "a:tcBdr": { ...i, ...o, "a:insideH": r, "a:insideV": r }
      }
    },
    band1H: { "a:tcStyle": { "a:tcBdr": i } },
    band1V: a,
    band2V: a,
    firstCol: s,
    lastCol: s,
    firstRow: {
      "a:tcTxStyle": { ...l, b: "on", "a:schemeClr": { val: "bg1" } },
      "a:tcStyle": { "a:fillRef": { idx: 1, ...e } }
    },
    lastRow: {
      ...s,
      "a:tcStyle": { "a:tcBdr": { "a:top": { "a:ln": { w: 50800, cmpd: "dbl", "a:solidFill": e } } } }
    }
  };
}
function bf(t, e, n, r, i, o, a, s) {
  if (!t)
    return {};
  const l = pe(e?.firstRow), c = pe(e?.lastRow), d = pe(e?.firstCol), u = pe(e?.lastCol), h = pe(e?.bandRow), f = pe(e?.bandCol);
  let v = Co(t.wholeTbl, a, i, s, !0);
  const y = (A) => {
    A && (v = wf(v, Co(A, a, i, s)));
  };
  if (h) {
    const A = Math.max(0, n - (l && n > 0 ? 1 : 0));
    y(A % 2 === 0 ? t.band1H : t.band2H);
  }
  if (f) {
    const A = Math.max(0, r - (d && r > 0 ? 1 : 0));
    y(A % 2 === 0 ? t.band1V : t.band2V);
  }
  const x = l && i.top, b = c && i.bottom, w = d && r === 0, m = u && o;
  return x && y(t.firstRow), b && y(t.lastRow), w && y(t.firstCol), m && y(t.lastCol), x && w && y(t.nwCell), x && m && y(t.neCell), b && w && y(t.swCell), b && m && y(t.seCell), v;
}
function Co(t, e, n, r, i = !1) {
  if (!t)
    return {};
  const { theme: o, colorMap: a, themeFormatScheme: s } = e, l = Ct(t["a:tcStyle"]), c = Te(l?.["a:fill"], o, a), d = Ct(l?.["a:fillRef"]);
  let u = c.hasFill ? c.fill : void 0;
  if (!u && d) {
    const h = At(d.idx, 0);
    u = h === 0 || h === 1e3 ? { type: "none" } : ha(d, o, a, s)?.fill;
  }
  return {
    fill: u,
    borders: Af(l?.["a:tcBdr"], e, n, i),
    textStyle: Sf(t["a:tcTxStyle"], o, a, r)
  };
}
function wf(t, e) {
  return {
    fill: e.fill ?? t.fill,
    borders: _l(t.borders, e.borders),
    textStyle: e.textStyle ? {
      run: e.textStyle.run ? Re(t.textStyle?.run ?? {}, e.textStyle.run) : t.textStyle?.run,
      paragraphAlign: e.textStyle.paragraphAlign ?? t.textStyle?.paragraphAlign
    } : t.textStyle
  };
}
function Sf(t, e, n, r) {
  if (!t)
    return;
  const i = {};
  t.b != null && (i.bold = String(t.b) === "1" || String(t.b).toLowerCase() === "on"), t.i != null && (i.italic = String(t.i) === "1" || String(t.i).toLowerCase() === "on"), t.u != null && (i.underline = String(t.u) !== "none" && String(t.u).toLowerCase() !== "off"), t.sz != null && (i.fontSize = Un(At(t.sz, 1800) / 100));
  const o = t["a:fontRef"], a = typeof o?.idx == "string" ? String(o.idx).trim().toLowerCase() : "";
  if (a === "major" ? i.fontFamily = Ie("major", e, r) : a === "minor" && (i.fontFamily = Ie("minor", e, r)), t["a:srgbClr"] || t["a:schemeClr"] || t["a:sysClr"]) {
    const l = ge(t, e, n);
    i.color = l.color, i.colorAlpha = l.alpha;
  }
  const s = wl(t.algn);
  if (!(!Object.keys(i).length && s == null))
    return {
      run: Object.keys(i).length ? i : void 0,
      paragraphAlign: s
    };
}
function Af(t, e, n, r) {
  if (!t)
    return;
  const i = (c) => _f(t[`a:${c}`], e), o = i("insideH"), a = i("insideV"), s = (c, d) => (!r || n[c] ? i(c) : void 0) ?? (n[c] ? void 0 : d), l = {
    top: s("top", o),
    right: s("right", a),
    bottom: s("bottom", o),
    left: s("left", a)
  };
  return Object.values(l).some(Boolean) ? l : void 0;
}
function _f(t, { theme: e, colorMap: n, themeFormatScheme: r }) {
  const i = Ct(t?.["a:ln"]);
  if (i) return mn(i, e, n);
  const o = Ct(t?.["a:lnRef"]);
  return o ? At(o.idx, 0) === 0 ? { width: 0, color: "transparent" } : Dr(t, e, n, r)?.line ?? { width: 0, color: "transparent" } : mn(t, e, n);
}
function _l(t, e) {
  return t ? e ? {
    top: e.top ?? t.top,
    right: e.right ?? t.right,
    bottom: e.bottom ?? t.bottom,
    left: e.left ?? t.left
  } : t : e;
}
function kf(t, e) {
  return !e || !Object.keys(e).length ? t : {
    ...t,
    paragraphs: t.paragraphs.map((n) => ({
      ...n,
      runs: n.runs.map((r) => ({
        ...Re(e ?? {}, r),
        text: r.text
      }))
    }))
  };
}
function pe(t) {
  return t === !0 || t === 1 || t === "1" || String(t).toLowerCase() === "true";
}
function Mf(t, e) {
  if (!e)
    return t;
  const n = de(t);
  let r = !1;
  const i = [
    ["left", "marL"],
    ["right", "marR"],
    ["top", "marT"],
    ["bottom", "marB"]
  ];
  for (const [o, a] of i)
    e[a] != null && (n.padding[o] = Bt(At(e[a], n.padding[o])), r = !0);
  return e.anchor != null && (n.verticalAlign = Sl(e.anchor), r = !0), r ? n : t;
}
function Cf(t, e) {
  return e || t.verticalAlign !== "top" ? t : {
    ...t,
    verticalAlign: "middle"
  };
}
function Ef(t, e, n) {
  if (!t)
    return;
  const r = {
    top: mn(t["a:lnT"], e, n),
    right: mn(t["a:lnR"], e, n),
    bottom: mn(t["a:lnB"], e, n),
    left: mn(t["a:lnL"], e, n)
  };
  return Object.values(r).some(Boolean) ? r : void 0;
}
function mn(t, e, n) {
  if (!t)
    return;
  const r = _n(t, e, n);
  if (r.line)
    return t.w == null && r.line.color && (r.line.width = Bt(12700)), r.line;
  if (r.hasLine)
    return {
      width: 0,
      color: "transparent"
    };
}
function sn(t, e) {
  const n = Tf(t?.action), r = t?.["r:id"];
  if (typeof r != "string" || !r)
    return n ? { navigationAction: n } : {};
  const i = e.relationships[r];
  if (!i)
    return n ? { navigationAction: n } : (e.warnings.push(`Missing hyperlink relationship ${r} in ${e.slidePath}.`), {});
  if (i.type === Xt.hyperlink)
    return {
      href: i.target
    };
  if (i.type === Xt.slide) {
    const o = e.slideIndexByPath[i.target];
    return o == null ? (e.warnings.push(`Missing target slide ${i.target} for hyperlink ${r}.`), {}) : {
      slideIndex: o
    };
  }
  return n ? { navigationAction: n } : {};
}
function Tf(t) {
  if (typeof t != "string" || !t)
    return;
  switch (t.trim().toLowerCase().match(/[?&]jump=([^&]+)/)?.[1]) {
    case "nextslide":
      return "next";
    case "previousslide":
      return "previous";
    case "firstslide":
      return "first";
    case "lastslide":
      return "last";
    case "lastslideviewed":
      return "lastViewed";
    default:
      return;
  }
}
function Eo(t) {
  switch (t) {
    case "triangle":
    case "stealth":
    case "diamond":
    case "oval":
    case "arrow":
      return t;
    default:
      return;
  }
}
function Lf(t) {
  switch (t) {
    case "rnd":
      return "round";
    case "sq":
      return "square";
    case "flat":
      return "butt";
    default:
      return;
  }
}
function Ff(t) {
  switch (t) {
    case "dbl":
      return "double";
    case "thickThin":
      return "thickThin";
    case "thinThick":
      return "thinThick";
    case "tri":
      return "triple";
    case "sng":
      return "single";
    default:
      return;
  }
}
function Nf(t) {
  if (t) {
    if (t["a:round"] !== void 0)
      return "round";
    if (t["a:bevel"] !== void 0)
      return "bevel";
    if (t["a:miter"] !== void 0)
      return "miter";
  }
}
function Rf(t) {
  const e = Ct(t?.["a:miter"])?.lim;
  if (e == null)
    return;
  const n = At(e, 0) / 1e5;
  return Number.isFinite(n) && n > 0 ? n : void 0;
}
function Bf(t, e) {
  if (!t || t["a:buNone"] !== void 0)
    return;
  const n = t["a:buFont"], r = typeof n?.typeface == "string" && n.typeface.trim().length ? Ir(String(n.typeface), e.theme) : void 0, i = t["a:buClr"], o = i ? ge(i, e.theme, e.colorMap) : void 0, a = t["a:buChar"]?.char;
  if (typeof a == "string" && a.trim().length > 0)
    return {
      char: kl(a),
      fontFamily: r,
      color: o?.color,
      colorAlpha: o?.alpha
    };
  const s = t["a:buAutoNum"];
  if (s?.type)
    return {
      autoType: String(s.type),
      startAt: Math.max(1, At(s.startAt, 1)),
      fontFamily: r,
      color: o?.color,
      colorAlpha: o?.alpha
    };
}
function pa(t) {
  if (/[\u4E00-\u9FFF]/.test(t))
    return "zh-CN";
  if (/[\u3040-\u30FF]/.test(t))
    return "ja-JP";
  if (/[\u1100-\u11FF\u3130-\u318F\uAC00-\uD7AF]/.test(t))
    return "ko-KR";
}
function kl(t) {
  return t.replace(/&#x([0-9a-f]+);/gi, (e, n) => String.fromCodePoint(parseInt(n, 16))).replace(/&#(\d+);/g, (e, n) => String.fromCodePoint(parseInt(n, 10))).replace(/&quot;/g, '"').replace(/&apos;/g, "'").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&amp;/g, "&");
}
function ga(t, e) {
  return e === "External" || /^[a-z][a-z0-9+.-]*:/i.test(t);
}
function To(t) {
  if (t && t["a:spcPts"]?.val != null)
    return Un(At(t["a:spcPts"].val, 0) / 100);
}
function If(t) {
  if (!t)
    return;
  const e = Tt(t["a:tab"]).map((n) => Bt(At(n?.pos, NaN))).filter((n) => Number.isFinite(n)).sort((n, r) => n - r);
  return e.length ? e : [];
}
function Df(t) {
  return t ? t["a:spcPct"]?.val != null ? {
    lineHeight: At(t["a:spcPct"].val, 1e5) / 1e5,
    lineHeightUnit: "multiple"
  } : t["a:spcPts"]?.val != null ? {
    lineHeight: Un(At(t["a:spcPts"].val, 0) / 100),
    lineHeightUnit: "px"
  } : {} : {};
}
function Un(t) {
  return Number((t * 96 / 72).toFixed(3));
}
function De(t, e) {
  const n = $f(t), r = n ? e?.get(n) : void 0;
  return r ?? (n != null ? At(n, Number.POSITIVE_INFINITY) : Number.POSITIVE_INFINITY);
}
function Oe(t, e) {
  let n = t;
  for (const r of e)
    n = n?.[r];
  return typeof n?.name == "string" ? n.name : void 0;
}
function Pf(t) {
  const e = t["p:nvSpPr"]?.["p:cNvPr"]?.id;
  return e != null ? String(e) : void 0;
}
function $f(t) {
  const e = Ml(t)?.id;
  return e != null ? String(e) : void 0;
}
function Ml(t) {
  return t["p:nvSpPr"]?.["p:cNvPr"] ?? t["p:nvPicPr"]?.["p:cNvPr"] ?? t["p:nvGraphicFramePr"]?.["p:cNvPr"] ?? t["p:nvCxnSpPr"]?.["p:cNvPr"] ?? t["p:nvGrpSpPr"]?.["p:cNvPr"];
}
function Cl(t, e, n) {
  const r = Tt(t?.[e]).find((o) => String(o.uri).toUpperCase() === n), i = r && Object.keys(r).find((o) => o === "creationId" || o.endsWith(":creationId"));
  return i && r ? Ct(r[i]) : void 0;
}
function Pr(t) {
  if (typeof t != "string" || !/^\+?\d+$/.test(t.trim())) return;
  const e = Number(t);
  return e <= 4294967295 ? String(e) : void 0;
}
function El(t) {
  return Pr(Cl(t["p:cSld"]?.["p:extLst"], "p:ext", "{BB962C8B-B14F-4D97-AF65-F5344CB8AC3E}")?.val);
}
function jf(t) {
  const e = Ml(t), n = Pr(e?.id), r = Cl(e?.["a:extLst"], "a:ext", "{FF2B5EF4-FFF2-40B4-BE49-F238E27FC236}")?.id, i = typeof r == "string" && r.trim().toLowerCase() || void 0;
  return n !== void 0 || i ? { id: n, creationId: i } : void 0;
}
function Of(t) {
  const e = t?.["p:ph"];
  if (e)
    return {
      type: typeof e.type == "string" ? e.type : void 0,
      idx: e.idx != null ? String(e.idx) : void 0
    };
}
function Li(t) {
  return `${Tl(t.type)}:${t.idx ?? ""}`;
}
function ma(t, e) {
  if (!(!t || !e))
    for (const n of zf(e)) {
      const r = t.get(n);
      if (r)
        return r;
    }
}
function Hf(t, e) {
  const n = t ? Ni(t.item) : void 0;
  if (!n)
    return !1;
  for (const r of n.paragraphs)
    for (const i of r.runs) {
      const o = i.fontFamily?.trim();
      if (o && o !== e.fonts.minor && o !== e.fonts.major)
        return !0;
    }
  return !1;
}
function zf(t) {
  const e = Li(t), n = t.idx, r = Tl(t.type), i = [r];
  r === "ctrTitle" ? i.push("title") : r === "title" ? i.push("ctrTitle") : r === "obj" ? i.push("body") : r === "body" && i.push("obj");
  const o = /* @__PURE__ */ new Set([e]);
  for (const a of i)
    o.add(Li({ type: a, idx: n }));
  return [...o];
}
function Tl(t) {
  switch (t) {
    case "ctrTitle":
      return "title";
    case "obj":
      return "body";
    default:
      return t ?? "body";
  }
}
function Fi(t) {
  const { sourceDrawing: e, sourceGroups: n, ...r } = t;
  return de(r);
}
function Ll(t, e) {
  if (!t)
    return e;
  const n = de(e), r = Ni(t.item), i = Ni(n.item);
  return n.hasTransform || (n.item.transform = de(t.item.transform)), !n.hasFill && t.item.fill && (n.item.fill = de(t.item.fill)), !n.hasLine && "line" in t.item && t.item.line && (n.item.line = de(t.item.line)), n.item.name || (n.item.name = t.item.name), !n.item.placeholder && t.item.placeholder && (n.item.placeholder = de(t.item.placeholder)), n.hasText ? r && i && di(n.item, Lo(r, i, n.textFrameStyleFlags)) : r && i && !Ri(t.item) && !Bi(t.item) && !Ii(t.item) ? di(n.item, Lo(r, i, n.textFrameStyleFlags)) : r && !i && !Ri(t.item) && !Bi(t.item) && !Ii(t.item) && di(n.item, de(r)), n.item.kind === "shape" && t.item.kind === "shape" && !n.item.geometry && t.item.geometry && (n.item.geometry = de(t.item.geometry)), n;
}
function Ni(t) {
  if (t.kind === "text" || t.kind === "shape")
    return t.textFrame;
}
function di(t, e) {
  (t.kind === "text" || t.kind === "shape") && (t.textFrame = e);
}
function Lo(t, e, n) {
  if (!t?.paragraphs.length)
    return e;
  const r = de(e);
  return n?.verticalAlign || (r.verticalAlign = t.verticalAlign), n?.direction || (r.direction = t.direction ?? "horizontal"), n?.wrap || (r.wrap = t.wrap ?? "square"), n?.anchorCenter || (r.anchorCenter = t.anchorCenter ?? !1), r.horizontalOverflow = e.horizontalOverflow ?? t.horizontalOverflow ?? "overflow", r.verticalOverflow = e.verticalOverflow ?? t.verticalOverflow ?? "overflow", r.columns = e.columns ?? t.columns ?? 1, r.columnSpacing = e.columnSpacing ?? t.columnSpacing, r.rtlColumns = e.rtlColumns ?? t.rtlColumns ?? !1, r.fromWordArt = e.fromWordArt ?? t.fromWordArt ?? !1, n?.padding.top || (r.padding.top = t.padding.top), n?.padding.right || (r.padding.right = t.padding.right), n?.padding.bottom || (r.padding.bottom = t.padding.bottom), n?.padding.left || (r.padding.left = t.padding.left), r.autofit = e.autofit ?? t.autofit, r.paragraphs = e.paragraphs.map(
    (i, o) => Xf(Fl(t.paragraphs, o), i)
  ), r;
}
function Xf(t, e) {
  return t ? {
    ...e,
    level: e.level ?? t.level,
    bullet: e.bulletDisabled ? void 0 : da(t.bullet, e.bullet) ?? void 0,
    bulletDisabled: e.bulletDisabled || void 0,
    align: e.align ?? t.align,
    marginLeft: e.marginLeft ?? t.marginLeft,
    indent: e.indent ?? t.indent,
    spaceBefore: e.spaceBefore ?? t.spaceBefore,
    spaceAfter: e.spaceAfter ?? t.spaceAfter,
    lineHeight: e.lineHeight ?? t.lineHeight,
    lineHeightUnit: e.lineHeightUnit ?? t.lineHeightUnit,
    runs: e.runs.map((n, r) => Yf(Fl(t.runs, r), n))
  } : e;
}
function Yf(t, e) {
  if (!t)
    return e;
  const n = Ar(t.color, t.colorAlpha, e.color, e.colorAlpha), r = Ar(
    t.highlightColor,
    t.highlightAlpha,
    e.highlightColor,
    e.highlightAlpha
  );
  return {
    ...e,
    bold: e.bold ?? t.bold,
    italic: e.italic ?? t.italic,
    underline: e.underline ?? t.underline,
    strike: e.strike ?? t.strike,
    color: n.color,
    colorAlpha: n.alpha,
    highlightColor: r.color,
    highlightAlpha: r.alpha,
    fontSize: e.fontSize ?? t.fontSize,
    fontFamily: e.fontFamily ?? t.fontFamily,
    baselineShift: e.baselineShift ?? t.baselineShift
  };
}
function Ar(t, e, n, r) {
  return n !== void 0 ? {
    color: n,
    alpha: r
  } : r !== void 0 ? {
    color: t,
    alpha: r
  } : {
    color: t,
    alpha: e
  };
}
function Fl(t, e) {
  return t[e] ?? t[t.length - 1] ?? t[0];
}
function Gf() {
  return {
    verticalAlign: !1,
    direction: !1,
    wrap: !1,
    anchorCenter: !1,
    padding: {
      top: !1,
      right: !1,
      bottom: !1,
      left: !1
    }
  };
}
function Uf(t) {
  return String(t).trim().toLowerCase() === "none" ? "none" : "square";
}
function Fo(t) {
  return String(t).trim().toLowerCase() === "clip" ? "clip" : "overflow";
}
function Wf(t, e) {
  if (!t)
    return;
  pe(t.rtlCol) && e.warnings.push(`Text columns with rtlCol are not fully supported in ${e.slidePath}.`), pe(t.fromWordArt) && e.warnings.push(`WordArt text behavior is not fully supported in ${e.slidePath}.`);
  const n = Math.max(1, At(t.numCol, 1));
  n > 1 && e.warnings.push(`Multi-column text (numCol=${n}) is not fully supported in ${e.slidePath}.`);
}
function Ct(t) {
  return t && typeof t == "object" && !Array.isArray(t) ? t : void 0;
}
function Ue(t) {
  return !!t?.paragraphs.some((e) => e.runs.some((n) => n.text.trim().length > 0));
}
function No(t) {
  return t.kind === "text" || t.kind === "shape" ? Ue(t.textFrame) : t.kind === "table" ? t.cells.some((e) => Ue(e.textFrame)) : !1;
}
function Nl(t, e) {
  for (const n of t) {
    if ((n.kind === "text" || n.kind === "shape") && n.textFrame) {
      Ro(n.textFrame, e);
      continue;
    }
    if (n.kind === "table")
      for (const r of n.cells)
        Ro(r.textFrame, e);
  }
}
function Ro(t, e) {
  for (const n of t.paragraphs)
    for (const r of n.runs) {
      const i = r.fontFamily?.trim(), o = pa(r.text);
      !i || !o || (i === e.fonts.major ? r.fontFamily = Ie("major", e, o) : i === e.fonts.minor && (r.fontFamily = Ie("minor", e, o)));
    }
}
function Vf(t, e) {
  const n = String(e + 1);
  for (const r of t) {
    if (r.kind !== "text" && r.kind !== "shape" || !r.placeholder || !r.textFrame || r.placeholder.type !== "sldNum")
      continue;
    const i = r.textFrame.paragraphs.map((s) => s.runs.map((l) => l.text).join("").trim()).filter(Boolean).join("");
    if (!Rl(i))
      continue;
    const o = r.textFrame.paragraphs.find((s) => s.runs.length);
    if (!o)
      continue;
    let a = !1;
    o.runs = o.runs.map((s) => a ? {
      ...s,
      text: ""
    } : (a = !0, {
      ...s,
      text: n
    }));
  }
}
function Rl(t) {
  if (!t)
    return !0;
  const e = t.replace(/[\s<#>‹›《》〔〕\[\]\(\)\{\}-]/g, "");
  return e.length === 0 || /^sldnum$/i.test(e);
}
function Jf(t) {
  return t.kind !== "text" && t.kind !== "shape" || !t.placeholder ? !1 : t.placeholder.type === "dt" || t.placeholder.type === "ftr" || t.placeholder.type === "hdr";
}
function Bl(t) {
  return t.kind !== "text" && t.kind !== "shape" || !t.placeholder ? !1 : t.placeholder.type === "dt" || t.placeholder.type === "sldNum" || t.placeholder.type === "ftr" || t.placeholder.type === "hdr";
}
function Ri(t) {
  if (t.kind !== "text" && t.kind !== "shape" || !t.placeholder || !Ue(t.textFrame))
    return !1;
  const e = t.placeholder.type;
  if (e === "dt" || e === "sldNum" || e === "ftr" || e === "hdr")
    return !1;
  const n = t.textFrame?.paragraphs.map((r) => r.runs.map((i) => i.text).join("").trim()).find(Boolean) ?? "";
  return /^(?:click|tap)\s+to\s+(?:edit|add)\b/i.test(n) || /^(?:单击|点击)\s*此处(?:以)?(?:编辑|添加)/.test(n);
}
function Bi(t) {
  if (t.kind !== "text" && t.kind !== "shape" || !t.placeholder || !Ue(t.textFrame))
    return !1;
  const e = t.placeholder.type;
  if (e === "dt" || e === "sldNum" || e === "ftr" || e === "hdr")
    return !1;
  const n = t.textFrame?.paragraphs.map((r) => r.runs.map((i) => i.text).join("").trim()).find(Boolean)?.replace(/\s+/g, " ").trim() ?? "";
  return /^(?:标题|副标题)\s*文本$/u.test(n) || /^(?:Title|Subtitle)\s+Text$/i.test(n) || /^(?:正文|文本)\s*级别\s*\d+$/u.test(n) || /^(?:Body|Text)\s+Level\s*\d+$/i.test(n);
}
function Ii(t) {
  if (t.kind !== "text" && t.kind !== "shape" || !t.placeholder || !Ue(t.textFrame))
    return !1;
  const e = t.placeholder.type;
  if (e === "dt" || e === "sldNum" || e === "ftr" || e === "hdr")
    return !1;
  const n = (t.textFrame?.paragraphs ?? []).map((i) => i.runs.map((o) => o.text).join("").replace(/\s+/g, " ").trim()).filter(Boolean), r = n[0] ?? "";
  return /^编[辑輯]母版(?:标题|副标题|文本)样式$/u.test(r) ? !0 : n.length >= 2 && /^编[辑輯]母版(?:标题|副标题|文本)样式$/u.test(r) && n.slice(1).every((i, o) => i === `第${o + 2}级`);
}
function Zf(t) {
  for (const e of t)
    if (!Bl(e)) {
      if (e.kind === "text" || e.kind === "shape")
        for (const n of e.textFrame?.paragraphs ?? []) {
          const r = n.runs.map((i) => i.text).join("").trim();
          if (r)
            return r;
        }
      if (e.kind === "table")
        for (const n of e.cells)
          for (const r of n.textFrame.paragraphs) {
            const i = r.runs.map((o) => o.text).join("").trim();
            if (i)
              return i;
          }
    }
}
function Wn(t) {
  const e = t.split("/"), n = e.pop();
  return `${e.join("/")}/_rels/${n}.rels`;
}
function qf(t, e, n) {
  if (!t)
    return;
  const r = typeof t["a:videoFile"]?.["r:link"] == "string" ? String(t["a:videoFile"]["r:link"]) : void 0, i = typeof t["a:audioFile"]?.["r:link"] == "string" ? String(t["a:audioFile"]["r:link"]) : void 0, o = Kf(t), a = r ? "video" : i ? "audio" : void 0;
  if (!r && !i && !o)
    return;
  const s = o ?? r ?? i, l = a ? [Xt.media, a === "video" ? Xt.video : Xt.audio] : [Xt.media, Xt.video, Xt.audio], c = _r(s, l, e, `media for ${n}`);
  if (c)
    return {
      mediaType: a ?? Bo(c),
      mediaId: c
    };
  const d = a === "video" ? r : a === "audio" ? i : void 0, u = a === "video" ? [Xt.video] : a === "audio" ? [Xt.audio] : [], h = d && d !== s ? _r(d, u, e, `${a ?? "media"} for ${n}`) : void 0;
  if (h)
    return {
      mediaType: a ?? Bo(h),
      mediaId: h
    };
}
function Kf(t) {
  if (t)
    for (const e of Tt(t["p:extLst"]?.["p:ext"])) {
      const n = Ct(e?.["p14:media"]);
      if (typeof n?.["r:embed"] == "string" && n["r:embed"])
        return String(n["r:embed"]);
    }
}
function _r(t, e, n, r) {
  if (!t)
    return;
  const i = n.relationships[t];
  if (!i) {
    n.warnings.push(`Missing relationship ${t} for ${r} in ${n.slidePath}.`);
    return;
  }
  if (i.targetMode === "External") {
    n.warnings.push(`External ${r} is not supported in ${n.slidePath}.`);
    return;
  }
  if (e.length > 0 && !e.includes(i.type)) {
    n.warnings.push(`Unsupported relationship type for ${r} in ${n.slidePath}: ${i.type}.`);
    return;
  }
  return i.target;
}
function Bo(t) {
  switch ((t.split(".").pop() ?? "").toLowerCase()) {
    case "mp3":
    case "wav":
    case "m4a":
    case "aac":
    case "oga":
    case "ogg":
    case "flac":
      return "audio";
    default:
      return "video";
  }
}
function Qf(t) {
  if (t === "_rels/.rels")
    return "package-root.xml";
  const e = t.split("/"), n = e.pop() ?? "";
  return e.pop() !== "_rels" ? t : [...e, n.replace(/\.rels$/, "")].join("/");
}
function t0(t, e) {
  if (t.kind === "image" && t.mediaId && e.add(t.mediaId), t.kind === "media" && t.mediaId && e.add(t.mediaId), (t.kind === "media" || t.kind === "ole") && t.posterMediaId && e.add(t.posterMediaId), Di(t.fill, e), t.kind === "table")
    for (const n of t.cells)
      Di(n.fill, e);
}
function Di(t, e) {
  t?.type === "picture" && t.mediaId && e.add(t.mediaId);
}
function Rn(t, e) {
  const n = /* @__PURE__ */ new Set();
  Di(e, n);
  for (const r of t) t0(r, n);
  return n;
}
async function Il(t, e, n, r, i, o) {
  for (const a of Rn(e, n)) await Dl(t, a, r, i, o);
}
function e0(t, e, n, r) {
  const i = /* @__PURE__ */ new Map();
  return r?.addEventListener("abort", () => {
    for (const o of i.values()) o.request?.controller.abort();
  }, { once: !0 }), (o, a) => {
    if (r?.aborted || a?.aborted) return;
    const s = [...Rn(o.items, o.background)].filter((u) => !n[u] && t.file(u));
    if (!s.length) return;
    const l = s.map((u) => {
      let h = i.get(u);
      return h || i.set(u, h = { readers: 0 }), h.readers++, { id: u, read: h };
    });
    let c = !1;
    const d = () => {
      if (!c) {
        c = !0, a?.removeEventListener("abort", d);
        for (const { id: u, read: h } of l)
          --h.readers > 0 || (i.delete(u), n[u] || h.request?.controller.abort());
      }
    };
    return a?.addEventListener("abort", d, { once: !0 }), (async () => {
      let u;
      for (const { id: h, read: f } of l)
        if (Zt(r), Zt(a), !n[h]) {
          if (!f.request) {
            const v = new AbortController(), y = { media: n }, x = Dl(t, h, e, y, r, v.signal), b = Ma(x, v.signal).finally(() => y.metafileDecoder?.destroy());
            f.request = { controller: v, result: b };
          }
          try {
            await Ma(f.request.result, a);
          } catch (v) {
            Zt(r), Zt(a), u ??= v;
          }
        }
      if (u !== void 0) throw u;
    })().finally(d);
  };
}
async function Dl(t, e, n, r, i, o) {
  if (r.media[e]?.data?.length)
    return;
  const a = t.file(e);
  if (!a)
    return;
  const s = r0(e, n), l = /\.(?:emf|wmf)$/i.test(e) || /^(?:image\/(?:x-)?(?:emf|wmf)|application\/x-msmetafile)$/i.test(s), c = await a.async("uint8array", o), d = l ? await (r.metafileDecoder ??= uu(o ?? i)).render(c) : void 0;
  Zt(i), Zt(o), r.media[e] = {
    id: e,
    path: e,
    contentType: s,
    data: c,
    ...d ? { preview: { contentType: "image/svg+xml", data: d } } : {}
  };
}
function n0(t) {
  if (t) {
    if (t.kind === "text" || t.kind === "shape")
      return t.textFrame?.paragraphs.map((e) => e.runs.map((n) => n.text).join("")).join(" ").trim();
    if (t.kind === "table")
      return t.cells.flatMap((e) => e.textFrame.paragraphs.map((n) => n.runs.map((r) => r.text).join(""))).join(" ").trim();
  }
}
function r0(t, e) {
  const n = e.overrides[t];
  if (n)
    return n;
  const r = t.split(".").pop() ?? "";
  return e.defaults[r] ?? "application/octet-stream";
}
function i0(t, e, n) {
  if (!n || n.kind === "unknown") return;
  const { master: r, layout: i } = n;
  let o;
  if (r || i) {
    if (!r || !t.commentSources) return;
    const f = t.commentSources, v = Tn(f, r, (x) => x.master)?.master;
    if (!v) return;
    const y = f.filter((x) => x.master.id === v.id && x.master.creationId === v.creationId);
    if (o = (i ? Tn(y, i, (x) => x.layout) : y.find((x) => !x.layout))?.slide, !o) return;
  }
  let a = e;
  if (!o && n.slide) {
    const f = Tn(t.slides, n.slide, (v) => v.sourceSlide);
    if (!f) return;
    a = t.slides.indexOf(f);
  }
  const s = o ?? t.slides[a];
  if (!s) return;
  if (n.kind === "slide") {
    const f = n.position && [n.position.x, n.position.y].every(Number.isFinite) ? {
      x: Math.max(0, Math.min(s.width, n.position.x)),
      y: Math.max(0, Math.min(s.height, n.position.y))
    } : void 0;
    return { slideIndex: a, itemIndexes: [], point: f, source: o };
  }
  if (!n.drawing) return;
  const { id: l, creationId: c } = n.drawing, d = [], u = [];
  s.items.forEach((f, v) => {
    const y = [f.sourceDrawing, ...f.sourceGroups ?? []];
    c && y.some((x) => x?.creationId === c) ? d.push(v) : l && y.some((x) => x?.id === l && (!c || !x.creationId)) && u.push(v);
  });
  const h = d.length ? d : u;
  if (h.length)
    return { slideIndex: a, itemIndexes: h, source: o, textRange: n.kind === "text" ? n.textRange : void 0 };
}
function Io(t, e, n) {
  const r = e.getBoundingClientRect(), i = r.width / t.width, o = r.height / t.height;
  if (!(i > 0 && o > 0)) return;
  let a, s;
  if (n.point) {
    const d = r.left + n.point.x * i, u = r.top + n.point.y * o;
    a = [{ left: d, right: d, top: u, bottom: u }], s = "point";
  } else if (n.itemIndexes.length) {
    const d = n.itemIndexes.map((h) => e.children[h]), u = n.textRange;
    if (a = d.length === 1 && d[0] && u ? s0(d[0], a0(t.items[n.itemIndexes[0]]), u) : [], s = a.length ? "text" : "shape", !a.length) {
      const h = d.filter((f) => !!f).map((f) => f.getBoundingClientRect());
      if (!h.length) return;
      a = [Do(h)];
    }
  } else
    a = [r], s = "slide";
  const l = e.ownerDocument, c = l.createElement("div");
  c.className = "pptxv-comment-highlight", c.dataset.kind = s, c.setAttribute("aria-hidden", "true");
  for (const d of a) {
    const u = l.createElement("span");
    u.style.left = `${(d.left - r.left) / i}px`, u.style.top = `${(d.top - r.top) / o}px`, s !== "point" && (u.style.width = `${Math.max(s === "text" ? 1 : 0, (d.right - d.left) / i)}px`, u.style.height = `${(d.bottom - d.top) / o}px`), c.appendChild(u);
  }
  return { element: c, bounds: Do(a) };
}
function Do(t) {
  return t.reduce((e, n) => ({
    left: Math.min(e.left, n.left),
    top: Math.min(e.top, n.top),
    right: Math.max(e.right, n.right),
    bottom: Math.max(e.bottom, n.bottom)
  }), t[0]);
}
function a0(t) {
  return t.kind === "shape" || t.kind === "text" ? t.textFrame : void 0;
}
function o0(t, e) {
  if (e.contextLength === void 0 && e.contextHash === void 0) return !0;
  const n = t.paragraphs.map((r) => r.runs.map((i) => i.text.replace(/\n/g, "\v")).join("")).join("\r");
  return [n, n + "\r"].some((r) => {
    if (e.contextLength !== void 0 && e.contextLength !== r.length) return !1;
    if (e.contextHash === void 0) return !0;
    let i = 0;
    for (let o = 0; o < r.length; o++) i = Math.imul(i, 33) + r.charCodeAt(o) >>> 0;
    return i === e.contextHash;
  });
}
function s0(t, e, n) {
  if (!e || !o0(e, n)) return [];
  const r = t.querySelectorAll(".pptxv-text-frame > .pptxv-paragraph");
  if (r.length !== e.paragraphs.length) return [];
  const i = n.offset + n.length, o = e.paragraphs.reduce((c, d) => d.runs.reduce((u, h) => u + h.text.length, c) + 1, 0);
  if (n.offset >= o || i > o) return [];
  const a = n.length === 0, s = [];
  let l = 0;
  for (let c = 0; c < r.length; c++) {
    const d = e.paragraphs[c].runs, u = [...r[c].children].filter((h) => h.classList.contains("pptxv-run") && !h.classList.contains("pptxv-run--bullet"));
    if (u.length !== d.length) return [];
    for (let h = 0; h < d.length; h++) {
      const f = l, v = d[h].text.length;
      if (l += v, !v || (a ? n.offset < f || n.offset > l : i <= f || n.offset >= l)) continue;
      const y = u[h], x = y.firstChild;
      if (x?.nodeType === 3 && x.textContent === d[h].text) {
        const b = t.ownerDocument.createRange();
        if (b.setStart(x, Math.max(0, n.offset - f)), b.setEnd(x, Math.min(v, i - f)), typeof b.getClientRects != "function") return [];
        s.push(...[...b.getClientRects()].filter((w) => w.height > 0 && (a || w.width > 0)));
      } else if (!a && y.getAttribute("data-resolved-label") === d[h].text)
        s.push(y.getBoundingClientRect());
      else
        return [];
      if (a && s.length) return s;
    }
    l++;
  }
  return s;
}
function g(t, e) {
  return {
    name: t,
    value: e
  };
}
function dt(...t) {
  return {
    type: "add",
    values: t
  };
}
function X(t, e) {
  return {
    type: "sub",
    left: t,
    right: e
  };
}
function C(t, e) {
  return {
    type: "mul",
    left: t,
    right: e
  };
}
function Y(t, e) {
  return {
    type: "div",
    left: t,
    right: e
  };
}
function He(...t) {
  return {
    type: "min",
    values: t
  };
}
function fn(...t) {
  return {
    type: "max",
    values: t
  };
}
function gt(t, e, n) {
  return {
    type: "pin",
    min: t,
    value: e,
    max: n
  };
}
function zt(t, e) {
  return {
    type: "sin",
    radius: t,
    angle: e
  };
}
function Yt(t, e) {
  return {
    type: "cos",
    radius: t,
    angle: e
  };
}
function ze(t, e) {
  return {
    type: "gt",
    left: t,
    right: e
  };
}
function pn(t, e, n) {
  return {
    type: "ifElse",
    condition: t,
    whenTrue: e,
    whenFalse: n
  };
}
function kr(t) {
  return {
    type: "sqrt",
    value: t
  };
}
function Mr(t, e, n) {
  return {
    type: "mod",
    x: t,
    y: e,
    z: n
  };
}
function Bn(t, e) {
  return {
    type: "at2",
    x: t,
    y: e
  };
}
function Pl(t, e, n = []) {
  const r = {
    l: 0,
    t: 0,
    r: t,
    b: e,
    w: t,
    h: e,
    hc: t / 2,
    vc: e / 2,
    wd2: t / 2,
    hd2: e / 2,
    cx: t / 2,
    cy: e / 2,
    ss: Math.min(t, e),
    ls: Math.max(t, e),
    cd4: 54e5,
    cd2: 108e5,
    "3cd4": 162e5
  }, i = new Map(n.map((c) => [c.name, c.value])), o = new Map(Object.entries(r)), a = /* @__PURE__ */ new Set(), s = (c) => {
    const d = o.get(c);
    if (d != null)
      return d;
    const u = i.get(c);
    if (u == null)
      throw new Error(`Unknown geometry guide: ${c}`);
    if (a.has(c))
      throw new Error(`Circular geometry guide reference: ${c}`);
    a.add(c);
    const h = l(u);
    return a.delete(c), o.set(c, h), h;
  }, l = (c) => l0(c, { width: t, height: e, get: s, resolve: l });
  return {
    width: t,
    height: e,
    get: s,
    resolve: l
  };
}
function l0(t, e) {
  if (typeof t == "number")
    return ae(t);
  if (typeof t == "string")
    return ae(e.get(t));
  switch (t.type) {
    case "add":
      return ae(t.values.reduce((n, r) => n + e.resolve(r), 0));
    case "sub":
      return ae(e.resolve(t.left) - e.resolve(t.right));
    case "mul":
      return ae(e.resolve(t.left) * e.resolve(t.right));
    case "div": {
      const n = e.resolve(t.right);
      return Math.abs(n) < 1e-9 ? 0 : ae(e.resolve(t.left) / n);
    }
    case "min":
      return ae(Math.min(...t.values.map((n) => e.resolve(n))));
    case "max":
      return ae(Math.max(...t.values.map((n) => e.resolve(n))));
    case "pin": {
      const n = e.resolve(t.min), r = e.resolve(t.max), i = e.resolve(t.value);
      return ae(Math.min(Math.max(i, n), r));
    }
    case "sin": {
      const n = e.resolve(t.radius), r = e.resolve(t.angle) * Math.PI / 180;
      return ae(n * Math.sin(r));
    }
    case "cos": {
      const n = e.resolve(t.radius), r = e.resolve(t.angle) * Math.PI / 180;
      return ae(n * Math.cos(r));
    }
    case "gt":
      return e.resolve(t.left) > e.resolve(t.right) ? 1 : 0;
    case "ifElse":
      return ae(
        e.resolve(t.condition) >= 0.5 ? e.resolve(t.whenTrue) : e.resolve(t.whenFalse)
      );
    case "sqrt":
      return ae(Math.sqrt(Math.max(0, e.resolve(t.value))));
    case "mod":
      return ae(
        Math.sqrt(
          Math.max(
            0,
            Math.pow(e.resolve(t.x), 2) + Math.pow(e.resolve(t.y), 2) + Math.pow(e.resolve(t.z), 2)
          )
        )
      );
    case "at2":
      return ae(Math.atan2(e.resolve(t.y), e.resolve(t.x)) * 180 * 6e4 / Math.PI);
    default:
      return 0;
  }
}
function c0(t, e) {
  return {
    x: e.resolve(t.x),
    y: e.resolve(t.y)
  };
}
function d0(t, e) {
  const n = [];
  let r = 0, i = 0, o = 0, a = 0;
  for (const s of t)
    switch (s.type) {
      case "M":
      case "L": {
        r = e.resolve(s.x), i = e.resolve(s.y), s.type === "M" && (o = r, a = i), n.push(`${s.type} ${It(r)} ${It(i)}`);
        break;
      }
      case "H":
        r = e.resolve(s.x), n.push(`H ${It(r)}`);
        break;
      case "V":
        i = e.resolve(s.y), n.push(`V ${It(i)}`);
        break;
      case "Q":
        r = e.resolve(s.x), i = e.resolve(s.y), n.push(
          `Q ${It(e.resolve(s.x1))} ${It(e.resolve(s.y1))} ${It(r)} ${It(i)}`
        );
        break;
      case "C":
        r = e.resolve(s.x), i = e.resolve(s.y), n.push(
          `C ${It(e.resolve(s.x1))} ${It(e.resolve(s.y1))}, ${It(e.resolve(s.x2))} ${It(e.resolve(s.y2))}, ${It(r)} ${It(i)}`
        );
        break;
      case "A":
        r = e.resolve(s.x), i = e.resolve(s.y), n.push(
          `A ${It(e.resolve(s.rx))} ${It(e.resolve(s.ry))} ${It(e.resolve(s.rotation ?? 0))} ${Po(s.largeArc, e)} ${Po(s.sweep, e)} ${It(r)} ${It(i)}`
        );
        break;
      case "OA": {
        const l = e.resolve(s.rx), c = e.resolve(s.ry), d = { x: r, y: i }, u = _s(d, l, c, e.resolve(s.startAngle), e.resolve(s.sweepAngle));
        if (!u) break;
        const h = Math.abs(u.sweep), f = h >= Math.PI * 2 ? Math.ceil(h / Math.PI) : 1, v = u.sweep / f;
        for (let y = 1; y <= f; y++) {
          const x = y === f ? u.end : u.start + v * y, b = y === f && u.closes;
          r = b ? d.x : u.cx + l * Math.cos(x), i = b ? d.y : u.cy + c * Math.sin(x), n.push(
            `A ${It(l)} ${It(c)} 0 ${Math.abs(v) > Math.PI ? "1" : "0"} ${v > 0 ? "1" : "0"} ${It(r)} ${It(i)}`
          );
        }
        break;
      }
      case "Z":
        n.push("Z"), r = o, i = a;
        break;
    }
  return n.join(" ");
}
function u0(t, e) {
  return t.map((n) => {
    const r = c0(n, e);
    return `${It(r.x)},${It(r.y)}`;
  }).join(" ");
}
function It(t) {
  const e = ae(t), n = Number(e.toFixed(3));
  return Object.is(n, -0) ? "0" : String(n);
}
function Po(t, e) {
  return typeof t == "boolean" ? t ? "1" : "0" : t == null ? "0" : e.resolve(t) >= 0.5 ? "1" : "0";
}
function ae(t) {
  return Number.isFinite(t) ? Object.is(t, -0) ? 0 : t : 0;
}
const ya = 216e5, Cr = ya - 1, Me = 6e4;
function ui(t, e) {
  return [
    g("adj1", t),
    g("adj2", e),
    g("stAng", gt(0, "adj1", Cr)),
    g("enAng", gt(0, "adj2", Cr)),
    g("rawSwAng", X("enAng", "stAng")),
    g("swAng", pn(ze("rawSwAng", 0), "rawSwAng", dt("rawSwAng", ya))),
    g("rx", Y("w", 2)),
    g("ry", Y("h", 2)),
    g("stDeg", Y("stAng", Me)),
    g("enDeg", Y("enAng", Me)),
    g("swDeg", Y("swAng", Me)),
    // DrawingML sweep angles describe the center ray, not the ellipse's
    // parametric angle. Resolve the ray/ellipse intersection so pie, chord,
    // and arc endpoints match the reference preview on non-circular bounds.
    g("stDenX", Yt("ry", "stDeg")),
    g("stDenY", zt("rx", "stDeg")),
    g("stRadius", Y(C("rx", "ry"), Mr("stDenX", "stDenY", 0))),
    g("enDenX", Yt("ry", "enDeg")),
    g("enDenY", zt("rx", "enDeg")),
    g("enRadius", Y(C("rx", "ry"), Mr("enDenX", "enDenY", 0))),
    g("x1", dt("cx", Yt("stRadius", "stDeg"))),
    g("y1", dt("cy", zt("stRadius", "stDeg"))),
    g("x2", dt("cx", Yt("enRadius", "enDeg"))),
    g("y2", dt("cy", zt("enRadius", "enDeg"))),
    g("largeArcFlag", ze("swDeg", 180))
  ];
}
function h0(t, e = -90) {
  return Array.from({ length: t }, (n, r) => {
    const i = e + 360 / t * r;
    return {
      x: dt("cx", Yt("cx", i)),
      y: dt("cy", zt("cy", i))
    };
  });
}
function hi(t, e = -90) {
  return {
    textBounds: {
      left: C("w", 0.14),
      top: C("h", 0.14),
      right: C("w", 0.14),
      bottom: C("h", 0.14)
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        points: h0(t, e)
      }
    ]
  };
}
function f0() {
  return [
    g("adj1", 25e3),
    g("adj2", 5e4),
    g("adj3", 25e3),
    g("maxAdj2", Y(C(5e4, "h"), "ss")),
    g("a2", gt(0, "adj2", "maxAdj2")),
    g("a1", gt(0, "adj1", "a2")),
    g("th", Y(C("ss", "a1"), 1e5)),
    g("aw", Y(C("ss", "a2"), 1e5)),
    g("q1", Y(dt("th", "aw"), 4)),
    g("hR", X("hd2", "q1")),
    g("q7", C("hR", 2)),
    g("q8", C("q7", "q7")),
    g("q9", C("th", "th")),
    g("q10", X("q8", "q9")),
    g("q11", kr("q10")),
    g("idx", Y(C("q11", "w"), "q7")),
    g("maxAdj3", Y(C(1e5, "idx"), "ss")),
    g("a3", gt(0, "adj3", "maxAdj3")),
    g("ah", Y(C("ss", "a3"), 1e5)),
    g("y3", dt("hR", "th")),
    g("q2", C("w", "w")),
    g("q3", C("ah", "ah")),
    g("q4", X("q2", "q3")),
    g("q5", kr("q4")),
    g("dy", Y(C("q5", "hR"), "w")),
    g("y5", dt("hR", "dy")),
    g("y7", dt("y3", "dy")),
    g("q6", X("aw", "th")),
    g("dh", Y("q6", 2)),
    g("y4", X("y5", "dh")),
    g("y8", dt("y7", "dh")),
    g("aw2", Y("aw", 2)),
    g("y6", X("b", "aw2")),
    g("x1", X("r", "ah"))
  ];
}
function p0() {
  return [
    g("adj1", 25e3),
    g("adj2", 5e4),
    g("adj3", 25e3),
    g("maxAdj2", Y(C(5e4, "h"), "ss")),
    g("a2", gt(0, "adj2", "maxAdj2")),
    g("a1", gt(0, "adj1", "a2")),
    g("th", Y(C("ss", "a1"), 1e5)),
    g("aw", Y(C("ss", "a2"), 1e5)),
    g("q1", Y(dt("th", "aw"), 4)),
    g("hR", X("hd2", "q1")),
    g("q7", C("hR", 2)),
    g("q8", C("q7", "q7")),
    g("q9", C("th", "th")),
    g("q10", X("q8", "q9")),
    g("q11", kr("q10")),
    g("idx", Y(C("q11", "w"), "q7")),
    g("maxAdj3", Y(C(1e5, "idx"), "ss")),
    g("a3", gt(0, "adj3", "maxAdj3")),
    g("ah", Y(C("ss", "a3"), 1e5)),
    g("y3", dt("hR", "th")),
    g("q2", C("w", "w")),
    g("q3", C("ah", "ah")),
    g("q4", X("q2", "q3")),
    g("q5", kr("q4")),
    g("dy", Y(C("q5", "hR"), "w")),
    g("y5", dt("hR", "dy")),
    g("y7", dt("y3", "dy")),
    g("q6", X("aw", "th")),
    g("dh", Y("q6", 2)),
    g("y4", X("y5", "dh")),
    g("y8", dt("y7", "dh")),
    g("aw2", Y("aw", 2)),
    g("y6", X("b", "aw2")),
    g("x1", dt("l", "ah")),
    g("outerInset", C("th", 0.42)),
    g("outerX", X("r", "outerInset")),
    g("innerY", X("y3", C("th", 0.38))),
    g("curveEndX", dt("x1", C("th", 0.28))),
    g("curveEndY", X("y8", C("th", 0.68))),
    g("swAng", Bn("ah", "dy")),
    g("ix", dt("l", "idx")),
    g("iy", Y(dt("hR", "y3"), 2)),
    g("q12", Y("th", 2)),
    g("dang2", Bn("idx", "q12")),
    g("swAng2", X("dang2", "swAng")),
    g("swAng3", X("swAng", "dang2")),
    g("stAng3", X(0, "dang2"))
  ];
}
function g0() {
  return [
    g("adj1", 26e3),
    g("adj2", 5e4),
    g("maxAdj2", Y(C(5e4, "w"), "ss")),
    g("a2", gt(0, "adj2", "maxAdj2")),
    g("a1", gt(0, "adj1", "a2")),
    g("th", Y(C("ss", "a1"), 1e5)),
    g("aw", Y(C("ss", "a2"), 1e5)),
    g("arcX", X("wd2", Y(dt("th", "aw"), 4))),
    g("bandX", dt("arcX", "th")),
    g("headBaseX", X("w", "aw")),
    g("headJoinX", X("w", Y(dt("aw", "th"), 2))),
    g("headOuterX", X("w", "th")),
    g("rightArcEndX", X("w", Y("th", 2))),
    g("barY", X("h", "th"))
  ];
}
function m0() {
  return [
    g("adj1", 26e3),
    g("adj2", 5e4),
    g("maxAdj2", Y(C(5e4, "w"), "ss")),
    g("a2", gt(0, "adj2", "maxAdj2")),
    g("a1", gt(0, "adj1", "a2")),
    g("th", Y(C("ss", "a1"), 1e5)),
    g("aw", Y(C("ss", "a2"), 1e5)),
    g("arcX", X("wd2", Y(dt("th", "aw"), 4))),
    g("bandX", dt("arcX", "th")),
    g("headBaseX", X("w", "aw")),
    g("headJoinX", X("w", Y(dt("aw", "th"), 2))),
    g("headOuterX", X("w", "th")),
    g("rightArcEndX", X("w", Y("th", 2))),
    g("barY", X("h", "th"))
  ];
}
const $l = {
  snip1Rect: {
    guides: [g("adj", 18e3), g("a", gt(0, "adj", 5e4)), g("cut", Y(C("ss", "a"), 1e5))],
    textBounds: {
      left: 0,
      top: 0,
      right: 0,
      bottom: 0
    },
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        lineJoin: "round",
        commands: [
          { type: "M", x: 0, y: 0 },
          { type: "H", x: X("w", "cut") },
          { type: "L", x: "w", y: "cut" },
          { type: "V", y: "h" },
          { type: "H", x: 0 },
          { type: "Z" }
        ]
      }
    ]
  },
  snip2SameRect: {
    guides: [
      g("adj1", 18e3),
      g("adj2", 18e3),
      g("a1", gt(0, "adj1", 5e4)),
      g("a2", gt(0, "adj2", 5e4)),
      g("cutTop", Y(C("ss", "a1"), 1e5)),
      g("cutBottom", Y(C("ss", "a2"), 1e5)),
      g("maxCut", pn(ze("cutTop", "cutBottom"), "cutTop", "cutBottom"))
    ],
    textBounds: {
      left: 0,
      top: 0,
      right: 0,
      bottom: 0
    },
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        commands: [
          { type: "M", x: "cutTop", y: 0 },
          { type: "H", x: X("w", "cutTop") },
          { type: "L", x: "w", y: "cutTop" },
          { type: "V", y: X("h", "cutBottom") },
          { type: "L", x: X("w", "cutBottom"), y: "h" },
          { type: "H", x: "cutBottom" },
          { type: "L", x: 0, y: X("h", "cutBottom") },
          { type: "V", y: "cutTop" },
          { type: "Z" }
        ]
      }
    ]
  },
  snip2DiagRect: {
    guides: [
      g("adj1", 18e3),
      g("adj2", 18e3),
      g("a1", gt(0, "adj1", 5e4)),
      g("a2", gt(0, "adj2", 5e4)),
      g("cutTop", Y(C("ss", "a1"), 1e5)),
      g("cutBottom", Y(C("ss", "a2"), 1e5)),
      g("maxCut", pn(ze("cutTop", "cutBottom"), "cutTop", "cutBottom"))
    ],
    textBounds: {
      left: 0,
      top: 0,
      right: 0,
      bottom: 0
    },
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        commands: [
          { type: "M", x: "cutTop", y: 0 },
          { type: "H", x: X("w", "cutBottom") },
          { type: "L", x: "w", y: "cutBottom" },
          { type: "V", y: X("h", "cutTop") },
          { type: "L", x: X("w", "cutTop"), y: "h" },
          { type: "H", x: "cutBottom" },
          { type: "L", x: 0, y: X("h", "cutBottom") },
          { type: "V", y: "cutTop" },
          { type: "Z" }
        ]
      }
    ]
  },
  snipRoundRect: {
    guides: [
      g("adj1", 18e3),
      g("adj2", 18e3),
      g("a1", gt(0, "adj1", 5e4)),
      g("a2", gt(0, "adj2", 5e4)),
      g("radius", Y(C("ss", "a1"), 1e5)),
      g("cut", Y(C("ss", "a2"), 1e5)),
      g("curveInset", Y(C("radius", 29289), 1e5))
    ],
    textBounds: {
      left: 0,
      top: 0,
      right: 0,
      bottom: 0
    },
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        commands: [
          { type: "M", x: "radius", y: 0 },
          { type: "H", x: X("w", "cut") },
          { type: "L", x: "w", y: "cut" },
          { type: "V", y: "h" },
          { type: "H", x: 0 },
          { type: "V", y: "radius" },
          { type: "A", rx: "radius", ry: "radius", sweep: !0, x: "radius", y: 0 },
          { type: "Z" }
        ]
      }
    ]
  },
  round1Rect: {
    guides: [
      g("adj", 18e3),
      g("a", gt(0, "adj", 5e4)),
      g("radius", Y(C("ss", "a"), 1e5)),
      g("curveInset", Y(C("radius", 29289), 1e5))
    ],
    textBounds: {
      left: 0,
      top: 0,
      right: 0,
      bottom: 0
    },
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        commands: [
          { type: "M", x: 0, y: 0 },
          { type: "H", x: X("w", "radius") },
          { type: "A", rx: "radius", ry: "radius", sweep: !0, x: "w", y: "radius" },
          { type: "V", y: "h" },
          { type: "H", x: 0 },
          { type: "Z" }
        ]
      }
    ]
  },
  round2SameRect: {
    guides: [
      g("adj1", 18e3),
      g("adj2", 0),
      g("a1", gt(0, "adj1", 5e4)),
      g("a2", gt(0, "adj2", 5e4)),
      g("radiusTop", Y(C("ss", "a1"), 1e5)),
      g("radiusBottom", Y(C("ss", "a2"), 1e5)),
      g("topCurveInset", Y(C("radiusTop", 29289), 1e5)),
      g("bottomCurveInset", Y(C("radiusBottom", 29289), 1e5)),
      g("maxCurveInset", pn(ze("radiusTop", "radiusBottom"), "topCurveInset", "bottomCurveInset"))
    ],
    textBounds: {
      left: 0,
      top: 0,
      right: 0,
      bottom: 0
    },
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        commands: [
          { type: "M", x: "radiusTop", y: 0 },
          { type: "H", x: X("w", "radiusTop") },
          { type: "A", rx: "radiusTop", ry: "radiusTop", sweep: !0, x: "w", y: "radiusTop" },
          { type: "V", y: X("h", "radiusBottom") },
          {
            type: "A",
            rx: "radiusBottom",
            ry: "radiusBottom",
            sweep: !0,
            x: X("w", "radiusBottom"),
            y: "h"
          },
          { type: "H", x: "radiusBottom" },
          { type: "A", rx: "radiusBottom", ry: "radiusBottom", sweep: !0, x: 0, y: X("h", "radiusBottom") },
          { type: "V", y: "radiusTop" },
          { type: "A", rx: "radiusTop", ry: "radiusTop", sweep: !0, x: "radiusTop", y: 0 },
          { type: "Z" }
        ]
      }
    ]
  },
  round2DiagRect: {
    guides: [
      g("adj1", 18e3),
      g("adj2", 18e3),
      g("a1", gt(0, "adj1", 5e4)),
      g("a2", gt(0, "adj2", 5e4)),
      g("radiusTop", Y(C("ss", "a1"), 1e5)),
      g("radiusBottom", Y(C("ss", "a2"), 1e5)),
      g("topCurveInset", Y(C("radiusTop", 29289), 1e5)),
      g("bottomCurveInset", Y(C("radiusBottom", 29289), 1e5)),
      g("maxCurveInset", pn(ze("radiusTop", "radiusBottom"), "topCurveInset", "bottomCurveInset"))
    ],
    textBounds: {
      left: 0,
      top: 0,
      right: 0,
      bottom: 0
    },
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        commands: [
          { type: "M", x: "radiusTop", y: 0 },
          { type: "H", x: X("w", "radiusBottom") },
          { type: "A", rx: "radiusBottom", ry: "radiusBottom", sweep: !0, x: "w", y: "radiusBottom" },
          { type: "V", y: X("h", "radiusTop") },
          { type: "A", rx: "radiusTop", ry: "radiusTop", sweep: !0, x: X("w", "radiusTop"), y: "h" },
          { type: "H", x: "radiusBottom" },
          { type: "A", rx: "radiusBottom", ry: "radiusBottom", sweep: !0, x: 0, y: X("h", "radiusBottom") },
          { type: "V", y: "radiusTop" },
          { type: "A", rx: "radiusTop", ry: "radiusTop", sweep: !0, x: "radiusTop", y: 0 },
          { type: "Z" }
        ]
      }
    ]
  },
  cloud: {
    textBounds: {
      left: C("w", 0.14),
      top: C("h", 0.18),
      right: C("w", 0.14),
      bottom: C("h", 0.16)
    },
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        commands: [
          {
            type: "M",
            x: C("w", 0.18),
            y: C("h", 0.72)
          },
          {
            type: "C",
            x1: C("w", 0.08),
            y1: C("h", 0.72),
            x2: 0,
            y2: C("h", 0.63),
            x: 0,
            y: C("h", 0.52)
          },
          {
            type: "C",
            x1: 0,
            y1: C("h", 0.4),
            x2: C("w", 0.1),
            y2: C("h", 0.31),
            x: C("w", 0.22),
            y: C("h", 0.33)
          },
          {
            type: "C",
            x1: C("w", 0.24),
            y1: C("h", 0.18),
            x2: C("w", 0.38),
            y2: C("h", 0.06),
            x: C("w", 0.53),
            y: C("h", 0.08)
          },
          {
            type: "C",
            x1: C("w", 0.61),
            y1: C("h", 0.01),
            x2: C("w", 0.76),
            y2: C("h", 0.04),
            x: C("w", 0.82),
            y: C("h", 0.15)
          },
          {
            type: "C",
            x1: C("w", 0.95),
            y1: C("h", 0.14),
            x2: "w",
            y2: C("h", 0.26),
            x: C("w", 0.97),
            y: C("h", 0.37)
          },
          {
            type: "C",
            x1: C("w", 1.05),
            y1: C("h", 0.43),
            x2: C("w", 1.03),
            y2: C("h", 0.58),
            x: C("w", 0.91),
            y: C("h", 0.63)
          },
          {
            type: "C",
            x1: C("w", 0.9),
            y1: C("h", 0.76),
            x2: C("w", 0.76),
            y2: C("h", 0.85),
            x: C("w", 0.62),
            y: C("h", 0.8)
          },
          {
            type: "C",
            x1: C("w", 0.54),
            y1: C("h", 0.91),
            x2: C("w", 0.36),
            y2: C("h", 0.93),
            x: C("w", 0.28),
            y: C("h", 0.83)
          },
          {
            type: "C",
            x1: C("w", 0.18),
            y1: C("h", 0.86),
            x2: C("w", 0.11),
            y2: C("h", 0.81),
            x: C("w", 0.18),
            y: C("h", 0.72)
          },
          {
            type: "Z"
          }
        ]
      }
    ]
  },
  plaque: {
    guides: [
      g("left", C("w", 0.18)),
      g("right", C("w", 0.82)),
      g("topInset", C("h", 0.14)),
      g("sideInset", C("w", 0.14)),
      g("upper", C("h", 0.32)),
      g("lower", C("h", 0.68)),
      g("innerRight", X("w", "sideInset")),
      g("bottomInset", X("h", "topInset"))
    ],
    textBounds: {
      left: "sideInset",
      top: "topInset",
      right: "sideInset",
      bottom: "topInset"
    },
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        commands: [
          {
            type: "M",
            x: "left",
            y: 0
          },
          {
            type: "Q",
            x1: "cx",
            y1: "topInset",
            x: "right",
            y: 0
          },
          {
            type: "Q",
            x1: "w",
            y1: C("h", 0.18),
            x: "w",
            y: "upper"
          },
          {
            type: "Q",
            x1: "innerRight",
            y1: "cy",
            x: "w",
            y: "lower"
          },
          {
            type: "Q",
            x1: "w",
            y1: C("h", 0.82),
            x: "right",
            y: "h"
          },
          {
            type: "Q",
            x1: "cx",
            y1: "bottomInset",
            x: "left",
            y: "h"
          },
          {
            type: "Q",
            x1: 0,
            y1: C("h", 0.82),
            x: 0,
            y: "lower"
          },
          {
            type: "Q",
            x1: "sideInset",
            y1: "cy",
            x: 0,
            y: "upper"
          },
          {
            type: "Q",
            x1: 0,
            y1: C("h", 0.18),
            x: "left",
            y: 0
          },
          {
            type: "Z"
          }
        ]
      }
    ]
  },
  can: {
    guides: [
      g("adj", 25e3),
      g("maxAdj", Y(C(5e4, "h"), "ss")),
      g("a", gt(0, "adj", "maxAdj")),
      g("y1", Y(C("ss", "a"), 2e5)),
      g("y2", dt("y1", "y1")),
      g("y3", X("b", "y1"))
    ],
    textBounds: {
      left: "l",
      top: "y2",
      right: "l",
      bottom: X("h", "y3")
    },
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        commands: [
          { type: "M", x: "l", y: "y1" },
          { type: "L", x: "l", y: "y3" },
          { type: "A", rx: "wd2", ry: "y1", rotation: 0, largeArc: !1, sweep: !1, x: "r", y: "y3" },
          { type: "L", x: "r", y: "y1" },
          { type: "A", rx: "wd2", ry: "y1", rotation: 0, largeArc: !1, sweep: !0, x: "l", y: "y1" },
          { type: "Z" }
        ]
      },
      {
        kind: "ellipse",
        fill: "lightenMore",
        cx: "hc",
        cy: "y1",
        rx: "wd2",
        ry: "y1",
        defaultJoin: "round"
      }
    ]
  },
  pie: {
    guides: ui(0, 162e5),
    textBounds: {
      left: C("w", 0.146447),
      top: C("h", 0.265625),
      right: C("w", 0.146447),
      bottom: C("h", 0.265625)
    },
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        commands: [
          {
            type: "M",
            x: "x1",
            y: "y1"
          },
          {
            type: "A",
            rx: "rx",
            ry: "ry",
            rotation: 0,
            largeArc: "largeArcFlag",
            sweep: !0,
            x: "x2",
            y: "y2"
          },
          {
            type: "L",
            x: "cx",
            y: "cy"
          },
          {
            type: "Z"
          }
        ]
      }
    ]
  },
  chord: {
    guides: ui(27e5, 162e5),
    textBounds: {
      left: C("w", 0.146447),
      top: C("h", 0.265625),
      right: C("w", 0.146447),
      bottom: C("h", 0.265625)
    },
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        commands: [
          {
            type: "M",
            x: "x1",
            y: "y1"
          },
          {
            type: "A",
            rx: "rx",
            ry: "ry",
            rotation: 0,
            largeArc: "largeArcFlag",
            sweep: !0,
            x: "x2",
            y: "y2"
          },
          {
            type: "Z"
          }
        ]
      }
    ]
  },
  donut: {
    guides: [
      g("adj", 21e3),
      g("a", gt(0, "adj", 5e4)),
      g("outerX", Y("w", 2)),
      g("outerY", Y("h", 2)),
      g("dr", Y(C("ss", "a"), 1e5)),
      g("innerX", X("outerX", "dr")),
      g("innerY", X("outerY", "dr")),
      g("leftOuterX", X("cx", "outerX")),
      g("rightOuterX", dt("cx", "outerX")),
      g("leftInnerX", X("cx", "innerX")),
      g("rightInnerX", dt("cx", "innerX"))
    ],
    textBounds: {
      left: C("w", 0.18),
      top: C("h", 0.18),
      right: C("w", 0.18),
      bottom: C("h", 0.18)
    },
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        fillRule: "evenodd",
        clipRule: "evenodd",
        commands: [
          {
            type: "M",
            x: "rightOuterX",
            y: "cy"
          },
          {
            type: "A",
            rx: "outerX",
            ry: "outerY",
            rotation: 0,
            largeArc: !0,
            sweep: !0,
            x: "leftOuterX",
            y: "cy"
          },
          {
            type: "A",
            rx: "outerX",
            ry: "outerY",
            rotation: 0,
            largeArc: !0,
            sweep: !0,
            x: "rightOuterX",
            y: "cy"
          },
          {
            type: "Z"
          },
          {
            type: "M",
            x: "rightInnerX",
            y: "cy"
          },
          {
            type: "A",
            rx: "innerX",
            ry: "innerY",
            rotation: 0,
            largeArc: !0,
            sweep: !1,
            x: "leftInnerX",
            y: "cy"
          },
          {
            type: "A",
            rx: "innerX",
            ry: "innerY",
            rotation: 0,
            largeArc: !0,
            sweep: !1,
            x: "rightInnerX",
            y: "cy"
          },
          {
            type: "Z"
          }
        ]
      }
    ]
  },
  arc: {
    guides: ui(162e5, 0),
    elements: [
      {
        kind: "path",
        fill: "none",
        defaultJoin: "round",
        commands: [
          {
            type: "M",
            x: "x1",
            y: "y1"
          },
          {
            type: "A",
            rx: "rx",
            ry: "ry",
            rotation: 0,
            largeArc: "largeArcFlag",
            sweep: !0,
            x: "x2",
            y: "y2"
          }
        ]
      }
    ]
  },
  leftCircularArrow: {
    guides: [
      g("adj1", 21e3),
      g("adj2", -24e5),
      g("adj3", 132e5),
      g("adj4", 12e5),
      g("adj5", 2e3),
      g("a1", gt(0, "adj1", 25e3)),
      g("a5", gt(0, "adj5", 25e3)),
      g("band", Y(C("ss", "a1"), 1e5)),
      g("tipExtend", Y(C("ss", "a5"), 1e5)),
      g("stAng", gt(0, "adj4", Cr)),
      g("enAng", gt(0, "adj3", Cr)),
      g("rawSwAng", X("enAng", "stAng")),
      g("swAng", pn(ze("rawSwAng", 0), "rawSwAng", dt("rawSwAng", ya))),
      g("outerX", Y("w", 2)),
      g("outerY", Y("h", 2)),
      g("innerX", X("outerX", "band")),
      g("innerY", X("outerY", "band")),
      g("stDeg", Y("stAng", Me)),
      g("enDeg", Y("enAng", Me)),
      g("swDeg", Y("swAng", Me)),
      g("largeArcFlag", ze("swDeg", 180)),
      g("outerStartX", dt("cx", Yt("outerX", "stDeg"))),
      g("outerStartY", dt("cy", zt("outerY", "stDeg"))),
      g("outerEndX", dt("cx", Yt("outerX", "enDeg"))),
      g("outerEndY", dt("cy", zt("outerY", "enDeg"))),
      g("innerEndX", dt("cx", Yt("innerX", "enDeg"))),
      g("innerEndY", dt("cy", zt("innerY", "enDeg"))),
      g("innerStartX", dt("cx", Yt("innerX", "stDeg"))),
      g("innerStartY", dt("cy", zt("innerY", "stDeg"))),
      g("tipAng", dt("enAng", "adj2")),
      g("tipDeg", Y("tipAng", Me)),
      g("tipRx", dt("outerX", "tipExtend")),
      g("tipRy", dt("outerY", "tipExtend")),
      g("tipX", dt("cx", Yt("tipRx", "tipDeg"))),
      g("tipY", dt("cy", zt("tipRy", "tipDeg")))
    ],
    textBounds: {
      left: C("w", 0.18),
      top: C("h", 0.2),
      right: C("w", 0.18),
      bottom: C("h", 0.18)
    },
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        commands: [
          {
            type: "M",
            x: "outerStartX",
            y: "outerStartY"
          },
          {
            type: "A",
            rx: "outerX",
            ry: "outerY",
            rotation: 0,
            largeArc: "largeArcFlag",
            sweep: !0,
            x: "outerEndX",
            y: "outerEndY"
          },
          {
            type: "L",
            x: "innerEndX",
            y: "innerEndY"
          },
          {
            type: "A",
            rx: "innerX",
            ry: "innerY",
            rotation: 0,
            largeArc: "largeArcFlag",
            sweep: !1,
            x: "innerStartX",
            y: "innerStartY"
          },
          {
            type: "Z"
          }
        ]
      },
      {
        kind: "polygon",
        defaultJoin: "round",
        lineJoin: "round",
        points: [
          {
            x: "outerEndX",
            y: "outerEndY"
          },
          {
            x: "tipX",
            y: "tipY"
          },
          {
            x: "innerEndX",
            y: "innerEndY"
          }
        ]
      }
    ]
  },
  curvedRightArrow: {
    guides: f0(),
    elements: [
      {
        kind: "path",
        fill: "darkenLess",
        defaultJoin: "round",
        lineJoin: "round",
        stroke: "none",
        applyLineStyles: !1,
        commands: [
          { type: "M", x: "r", y: "t" },
          { type: "A", rx: "w", ry: "hR", sweep: !1, x: "l", y: "hR" },
          { type: "L", x: "l", y: "y3" },
          { type: "A", rx: "w", ry: "hR", sweep: !0, x: "r", y: "th" },
          { type: "Z" }
        ]
      },
      {
        kind: "path",
        defaultJoin: "round",
        lineJoin: "round",
        stroke: "none",
        applyLineStyles: !1,
        commands: [
          { type: "M", x: "l", y: "hR" },
          { type: "A", rx: "w", ry: "hR", sweep: !1, x: "x1", y: "y5" },
          { type: "L", x: "x1", y: "y4" },
          { type: "L", x: "r", y: "y6" },
          { type: "L", x: "x1", y: "b" },
          { type: "L", x: "x1", y: "y8" },
          { type: "A", rx: "w", ry: "hR", sweep: !0, x: "l", y: "y3" },
          { type: "Z" }
        ]
      }
    ]
  },
  curvedLeftArrow: {
    guides: p0(),
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        lineJoin: "round",
        stroke: "none",
        applyLineStyles: !1,
        commands: [
          { type: "M", x: "l", y: "y6" },
          { type: "L", x: "x1", y: "y4" },
          { type: "L", x: "x1", y: "y5" },
          { type: "A", rx: "w", ry: "hR", sweep: !1, x: "outerX", y: "hR" },
          { type: "L", x: "outerX", y: "innerY" },
          { type: "A", rx: "w", ry: "hR", sweep: !0, x: "curveEndX", y: "curveEndY" },
          { type: "L", x: "x1", y: "b" },
          { type: "Z" }
        ]
      },
      {
        kind: "path",
        fill: "darkenLess",
        defaultJoin: "round",
        lineJoin: "round",
        stroke: "none",
        applyLineStyles: !1,
        commands: [
          { type: "M", x: "l", y: "t" },
          { type: "A", rx: "w", ry: "hR", sweep: !0, x: "outerX", y: "hR" },
          { type: "L", x: "outerX", y: "innerY" },
          { type: "A", rx: "w", ry: "hR", sweep: !1, x: "l", y: "th" },
          { type: "Z" }
        ]
      }
    ]
  },
  curvedUpArrow: {
    guides: g0(),
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        lineJoin: "round",
        stroke: "none",
        applyLineStyles: !1,
        commands: [
          { type: "M", x: "headOuterX", y: "t" },
          { type: "L", x: "headBaseX", y: "th" },
          { type: "L", x: "headJoinX", y: "th" },
          { type: "A", rx: "arcX", ry: "h", sweep: !0, x: "arcX", y: "h" },
          { type: "L", x: "bandX", y: "h" },
          { type: "A", rx: "arcX", ry: "h", sweep: !1, x: "rightArcEndX", y: "th" },
          { type: "L", x: "w", y: "th" },
          { type: "Z" }
        ]
      },
      {
        kind: "path",
        fill: "darkenLess",
        defaultJoin: "round",
        lineJoin: "round",
        stroke: "none",
        applyLineStyles: !1,
        commands: [
          { type: "M", x: "th", y: "t" },
          { type: "L", x: "l", y: "t" },
          { type: "A", rx: "arcX", ry: "h", sweep: !1, x: "arcX", y: "h" },
          { type: "L", x: "bandX", y: "h" },
          { type: "A", rx: "arcX", ry: "h", sweep: !0, x: "th", y: "t" },
          { type: "Z" }
        ]
      }
    ]
  },
  curvedDownArrow: {
    guides: m0(),
    elements: [
      {
        kind: "path",
        fill: "darkenLess",
        defaultJoin: "round",
        lineJoin: "round",
        stroke: "none",
        applyLineStyles: !1,
        commands: [
          { type: "M", x: "l", y: "b" },
          { type: "L", x: "th", y: "b" },
          { type: "A", rx: "arcX", ry: "h", sweep: !0, x: "bandX", y: "t" },
          { type: "L", x: "arcX", y: "t" },
          { type: "A", rx: "arcX", ry: "h", sweep: !1, x: "l", y: "b" },
          { type: "Z" }
        ]
      },
      {
        kind: "path",
        defaultJoin: "round",
        lineJoin: "round",
        stroke: "none",
        applyLineStyles: !1,
        commands: [
          { type: "M", x: "headOuterX", y: "b" },
          { type: "L", x: "headBaseX", y: "barY" },
          { type: "L", x: "headJoinX", y: "barY" },
          { type: "A", rx: "arcX", ry: "h", sweep: !1, x: "arcX", y: "t" },
          { type: "L", x: "bandX", y: "t" },
          { type: "A", rx: "arcX", ry: "h", sweep: !0, x: "rightArcEndX", y: "barY" },
          { type: "L", x: "w", y: "barY" },
          { type: "Z" }
        ]
      }
    ]
  },
  smileyFace: {
    textBounds: {
      left: C("w", 0.14),
      top: C("h", 0.18),
      right: C("w", 0.14),
      bottom: C("h", 0.16)
    },
    guides: [
      g("adj", 4653),
      g("a", gt(-4653, "adj", 4653)),
      g("rx", Y("w", 2)),
      g("ry", Y("h", 2)),
      g("eyeRadius", C("ss", 1125 / 21600)),
      g("leftEyeX", C("w", 6215 / 21600)),
      g("rightEyeX", C("w", 13135 / 21600)),
      g("eyeY", C("h", 7570 / 21600)),
      g("smileStartX", C("w", 4969 / 21699)),
      g("smileBaseY", C("h", 16515 / 21600)),
      g("mouthOffset", Y(C("h", "a"), 1e5)),
      g("smileStartY", X("smileBaseY", "mouthOffset")),
      g("smileEndX", C("w", 16640 / 21600)),
      g("smileEndY", "smileStartY"),
      g("smileArcLift", Y(C("h", "a"), 5e4)),
      g("smileControlX", Y("w", 2)),
      g("smileControlY", dt(dt("smileBaseY", "mouthOffset"), "smileArcLift"))
    ],
    elements: [
      {
        kind: "ellipse",
        defaultJoin: "round",
        cx: "cx",
        cy: "cy",
        rx: "rx",
        ry: "ry"
      },
      {
        kind: "circle",
        fill: "stroke",
        stroke: "none",
        applyLineStyles: !1,
        cx: "leftEyeX",
        cy: "eyeY",
        r: "eyeRadius"
      },
      {
        kind: "circle",
        fill: "stroke",
        stroke: "none",
        applyLineStyles: !1,
        cx: "rightEyeX",
        cy: "eyeY",
        r: "eyeRadius"
      },
      {
        kind: "path",
        fill: "none",
        minStrokeWidth: 2,
        lineCap: "round",
        lineJoin: "round",
        applyLineStyles: !1,
        applyDashPattern: !0,
        commands: [
          {
            type: "M",
            x: "smileStartX",
            y: "smileStartY"
          },
          {
            type: "Q",
            x1: "smileControlX",
            y1: "smileControlY",
            x: "smileEndX",
            y: "smileEndY"
          }
        ]
      }
    ]
  },
  frame: {
    guides: [
      g("adj1", 12500),
      g("a1", gt(0, "adj1", 5e4)),
      g("x1", Y(C("ss", "a1"), 1e5)),
      g("x4", X("r", "x1")),
      g("y4", X("b", "x1"))
    ],
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        fillRule: "evenodd",
        clipRule: "evenodd",
        commands: [
          {
            type: "M",
            x: 0,
            y: 0
          },
          {
            type: "H",
            x: "w"
          },
          {
            type: "V",
            y: "h"
          },
          {
            type: "H",
            x: 0
          },
          {
            type: "Z"
          },
          {
            type: "M",
            x: "x1",
            y: "x1"
          },
          {
            type: "V",
            y: "y4"
          },
          {
            type: "H",
            x: "x4"
          },
          {
            type: "V",
            y: "x1"
          },
          {
            type: "Z"
          }
        ]
      }
    ]
  },
  halfFrame: {
    guides: [
      g("adj1", 33333),
      g("adj2", 33333),
      g("maxAdj2", Y(C(1e5, "w"), "ss")),
      g("a2", gt(0, "adj2", "maxAdj2")),
      g("x1", Y(C("ss", "a2"), 1e5)),
      g("g1", Y(C("h", "x1"), "w")),
      g("g2", X("h", "g1")),
      g("maxAdj1", Y(C(1e5, "g2"), "ss")),
      g("a1", gt(0, "adj1", "maxAdj1")),
      g("y1", Y(C("ss", "a1"), 1e5)),
      g("dx2", Y(C("y1", "w"), "h")),
      g("x2", X("r", "dx2")),
      g("dy2", Y(C("x1", "h"), "w")),
      g("y2", X("b", "dy2"))
    ],
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        commands: [
          { type: "M", x: "l", y: "t" },
          { type: "L", x: "r", y: "t" },
          { type: "L", x: "x2", y: "y1" },
          { type: "L", x: "x1", y: "y1" },
          { type: "L", x: "x1", y: "y2" },
          { type: "L", x: "l", y: "b" },
          { type: "Z" }
        ]
      }
    ]
  },
  corner: {
    guides: [g("innerX", C("w", 0.425834)), g("innerY", C("h", 0.66162))],
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        commands: [
          { type: "M", x: 0, y: 0 },
          { type: "L", x: "innerX", y: 0 },
          { type: "L", x: "innerX", y: "innerY" },
          { type: "L", x: "w", y: "innerY" },
          { type: "L", x: "w", y: "h" },
          { type: "L", x: 0, y: "h" },
          { type: "Z" }
        ]
      }
    ]
  },
  diagStripe: {
    guides: [g("insetX", C("w", 0.40909)), g("insetY", C("h", 0.40909))],
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        commands: [
          { type: "M", x: "insetX", y: 0 },
          { type: "L", x: "w", y: 0 },
          { type: "L", x: 0, y: "h" },
          { type: "L", x: 0, y: "insetY" },
          { type: "Z" }
        ]
      }
    ]
  },
  plus: {
    guides: [
      g("adj", 25e3),
      g("a", gt(0, "adj", 5e4)),
      g("armInset", Y(C("ss", "a"), 1e5)),
      g("armX1", "armInset"),
      g("armX2", X("w", "armInset")),
      g("armY1", "armInset"),
      g("armY2", X("h", "armInset"))
    ],
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        commands: [
          { type: "M", x: "armX1", y: 0 },
          { type: "L", x: "armX2", y: 0 },
          { type: "L", x: "armX2", y: "armY1" },
          { type: "L", x: "w", y: "armY1" },
          { type: "L", x: "w", y: "armY2" },
          { type: "L", x: "armX2", y: "armY2" },
          { type: "L", x: "armX2", y: "h" },
          { type: "L", x: "armX1", y: "h" },
          { type: "L", x: "armX1", y: "armY2" },
          { type: "L", x: 0, y: "armY2" },
          { type: "L", x: 0, y: "armY1" },
          { type: "L", x: "armX1", y: "armY1" },
          { type: "Z" }
        ]
      }
    ]
  },
  noSmoking: {
    guides: [
      g("adj", 18750),
      g("a", gt(0, "adj", 5e4)),
      g("dr", Y(C("ss", "a"), 1e5)),
      g("iwd2", X("wd2", "dr")),
      g("ihd2", X("hd2", "dr")),
      g("ang", Bn("w", "h")),
      g("angDeg", Y("ang", Me)),
      g("ct", Yt("ihd2", "angDeg")),
      g("st", zt("iwd2", "angDeg")),
      g("m", Mr("ct", "st", 0)),
      g("n", Y(C("iwd2", "ihd2"), "m")),
      g("drd2", Y("dr", 2)),
      g("dang", Bn("n", "drd2")),
      g("2dang", dt("dang", "dang")),
      g("swAng", dt(X(0, "cd2"), "2dang")),
      g("t3", Bn("w", "h")),
      g("stAng1", X("t3", "dang")),
      g("stAng2", X("stAng1", "cd2")),
      g("stAng1Deg", Y("stAng1", Me)),
      g("ct1", Yt("ihd2", "stAng1Deg")),
      g("st1", zt("iwd2", "stAng1Deg")),
      g("m1", Mr("ct1", "st1", 0)),
      g("n1", Y(C("iwd2", "ihd2"), "m1")),
      g("dx1", Yt("n1", "stAng1Deg")),
      g("dy1", zt("n1", "stAng1Deg")),
      g("x1", dt("hc", "dx1")),
      g("y1", dt("vc", "dy1")),
      g("x2", X("hc", "dx1")),
      g("y2", X("vc", "dy1")),
      g("idx", Yt("wd2", Y(27e5, Me))),
      g("idy", zt("hd2", Y(27e5, Me))),
      g("il", X("hc", "idx")),
      g("ir", dt("hc", "idx")),
      g("it", X("vc", "idy")),
      g("ib", dt("vc", "idy"))
    ],
    textBounds: {
      left: "il",
      top: "it",
      right: X("w", "ir"),
      bottom: X("h", "ib")
    },
    elements: [
      {
        kind: "path",
        fillRule: "evenodd",
        clipRule: "evenodd",
        commands: [
          { type: "M", x: "l", y: "vc" },
          { type: "OA", rx: "wd2", ry: "hd2", startAngle: "cd2", sweepAngle: "cd4" },
          { type: "OA", rx: "wd2", ry: "hd2", startAngle: "3cd4", sweepAngle: "cd4" },
          { type: "OA", rx: "wd2", ry: "hd2", startAngle: 0, sweepAngle: "cd4" },
          { type: "OA", rx: "wd2", ry: "hd2", startAngle: "cd4", sweepAngle: "cd4" },
          { type: "Z" },
          { type: "M", x: "x1", y: "y1" },
          { type: "OA", rx: "iwd2", ry: "ihd2", startAngle: "stAng1", sweepAngle: "swAng" },
          { type: "Z" },
          { type: "M", x: "x2", y: "y2" },
          { type: "OA", rx: "iwd2", ry: "ihd2", startAngle: "stAng2", sweepAngle: "swAng" },
          { type: "Z" }
        ]
      }
    ]
  },
  bevel: {
    guides: [
      g("adj", 12500),
      g("a", gt(0, "adj", 5e4)),
      g("x1", Y(C("ss", "a"), 1e5)),
      g("x2", X("r", "x1")),
      g("y2", X("b", "x1"))
    ],
    textBounds: {
      left: "x1",
      top: "x1",
      right: "x1",
      bottom: X("h", "y2")
    },
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        commands: [
          { type: "M", x: "x1", y: "x1" },
          { type: "L", x: "x2", y: "x1" },
          { type: "L", x: "x2", y: "y2" },
          { type: "L", x: "x1", y: "y2" },
          { type: "Z" }
        ]
      },
      {
        kind: "path",
        fill: "lightenLess",
        defaultJoin: "round",
        commands: [
          { type: "M", x: "l", y: "t" },
          { type: "L", x: "r", y: "t" },
          { type: "L", x: "x2", y: "x1" },
          { type: "L", x: "x1", y: "x1" },
          { type: "Z" }
        ]
      },
      {
        kind: "path",
        fill: "darken",
        defaultJoin: "round",
        commands: [
          { type: "M", x: "l", y: "b" },
          { type: "L", x: "x1", y: "y2" },
          { type: "L", x: "x2", y: "y2" },
          { type: "L", x: "r", y: "b" },
          { type: "Z" }
        ]
      },
      {
        kind: "path",
        fill: "lighten",
        defaultJoin: "round",
        commands: [
          { type: "M", x: "l", y: "t" },
          { type: "L", x: "x1", y: "x1" },
          { type: "L", x: "x1", y: "y2" },
          { type: "L", x: "l", y: "b" },
          { type: "Z" }
        ]
      },
      {
        kind: "path",
        fill: "darken",
        defaultJoin: "round",
        commands: [
          { type: "M", x: "r", y: "t" },
          { type: "L", x: "x2", y: "x1" },
          { type: "L", x: "x2", y: "y2" },
          { type: "L", x: "r", y: "b" },
          { type: "Z" }
        ]
      }
    ]
  },
  chevron: {
    guides: [
      g("adj", 5e4),
      g("maxAdj", Y(C(1e5, "w"), "ss")),
      g("a", gt(0, "adj", "maxAdj")),
      g("x1", Y(C("ss", "a"), 1e5)),
      g("x2", X("w", "x1"))
    ],
    textBounds: {
      left: "x1",
      top: C("h", 0.12),
      right: X("w", "x2"),
      bottom: C("h", 0.12)
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        coerceMiterJoin: "round",
        points: [
          { x: 0, y: 0 },
          { x: "x2", y: 0 },
          { x: "w", y: "cy" },
          { x: "x2", y: "h" },
          { x: 0, y: "h" },
          { x: "x1", y: "cy" }
        ]
      }
    ]
  },
  parallelogram: {
    guides: [
      g("adj", 25e3),
      g("maxAdj", Y(C(1e5, "w"), "ss")),
      g("a", gt(0, "adj", "maxAdj")),
      g("x2", Y(C("ss", "a"), 1e5)),
      g("x5", X("w", "x2"))
    ],
    textBounds: {
      left: "x2",
      top: C("h", 0.12),
      right: "x2",
      bottom: C("h", 0.12)
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        points: [
          { x: 0, y: "h" },
          { x: "x2", y: 0 },
          { x: "w", y: 0 },
          { x: "x5", y: "h" }
        ]
      }
    ]
  },
  trapezoid: {
    guides: [
      g("adj", 25e3),
      g("maxAdj", Y(C(5e4, "w"), "ss")),
      g("a", gt(0, "adj", "maxAdj")),
      g("x2", Y(C("ss", "a"), 1e5)),
      g("x3", X("w", "x2"))
    ],
    textBounds: {
      left: "x2",
      top: C("h", 0.12),
      right: "x2",
      bottom: C("h", 0.12)
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        points: [
          { x: 0, y: "h" },
          { x: "x2", y: 0 },
          { x: "x3", y: 0 },
          { x: "w", y: "h" }
        ]
      }
    ]
  },
  hexagon: {
    guides: [
      g("adj", 25e3),
      g("vf", 115470),
      g("maxAdj", Y(C(5e4, "w"), "ss")),
      g("a", gt(0, "adj", "maxAdj")),
      g("x1", Y(C("ss", "a"), 1e5)),
      g("x2", X("w", "x1")),
      g("vr", Y(C("cy", "vf"), 1e5)),
      g("yInset", zt("vr", 120)),
      g("y1", X("cy", "yInset")),
      g("y2", dt("cy", "yInset"))
    ],
    textBounds: {
      left: "x1",
      top: "y1",
      right: "x1",
      bottom: X("h", "y2")
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        points: [
          { x: 0, y: "cy" },
          { x: "x1", y: "y1" },
          { x: "x2", y: "y1" },
          { x: "w", y: "cy" },
          { x: "x2", y: "y2" },
          { x: "x1", y: "y2" }
        ]
      }
    ]
  },
  heptagon: hi(7, -90),
  triangle: {
    guides: [
      g("adj", 5e4),
      g("a", gt(0, "adj", 1e5)),
      g("x2", Y(C("w", "a"), 1e5))
    ],
    textBounds: {
      left: C("w", 0.16),
      top: C("h", 0.3),
      right: C("w", 0.16),
      bottom: C("h", 0.08)
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        points: [
          { x: 0, y: "h" },
          { x: "x2", y: 0 },
          { x: "w", y: "h" }
        ]
      }
    ]
  },
  pentagon: {
    guides: [
      g("y1", C("h", 0.3819660113)),
      g("x2", C("w", 0.1909830056)),
      g("x3", C("w", 0.8090169944))
    ],
    textBounds: {
      left: "x2",
      top: "y1",
      right: X("w", "x3"),
      bottom: C("h", 0.08)
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        points: [
          { x: 0, y: "y1" },
          { x: "cx", y: 0 },
          { x: "w", y: "y1" },
          { x: "x3", y: "h" },
          { x: "x2", y: "h" }
        ]
      }
    ]
  },
  octagon: {
    guides: [
      g("adj", 29289),
      g("a", gt(0, "adj", 5e4)),
      g("x1", Y(C("ss", "a"), 1e5)),
      g("x2", X("w", "x1")),
      g("y2", X("h", "x1"))
    ],
    textBounds: {
      // The reference preview keeps octagon labels noticeably wider than the
      // raw cut corner inset; using half the cut depth matches that behavior
      // more closely while still avoiding the clipped corners.
      left: Y("x1", 2),
      top: Y("x1", 2),
      right: Y("x1", 2),
      bottom: Y("x1", 2)
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        points: [
          { x: 0, y: "x1" },
          { x: "x1", y: 0 },
          { x: "x2", y: 0 },
          { x: "w", y: "x1" },
          { x: "w", y: "y2" },
          { x: "x2", y: "h" },
          { x: "x1", y: "h" },
          { x: 0, y: "y2" }
        ]
      }
    ]
  },
  decagon: hi(10, -90),
  dodecagon: hi(12, -90),
  diamond: {
    textBounds: {
      left: C("w", 0.18),
      top: C("h", 0.16),
      right: C("w", 0.18),
      bottom: C("h", 0.16)
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        points: [
          { x: "cx", y: 0 },
          { x: "w", y: "cy" },
          { x: "cx", y: "h" },
          { x: 0, y: "cy" }
        ]
      }
    ]
  },
  rtTriangle: {
    textBounds: {
      left: C("w", 0.16),
      top: C("h", 0.28),
      right: C("w", 0.16),
      bottom: C("h", 0.08)
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        points: [
          { x: 0, y: 0 },
          { x: "w", y: "h" },
          { x: 0, y: "h" }
        ]
      }
    ]
  },
  star5: {
    guides: [
      g("adj", 19098),
      g("a", gt(0, "adj", 5e4)),
      g("innerRx", Y(C("cx", "a"), 5e4)),
      g("innerRy", Y(C("cy", "a"), 5e4))
    ],
    textBounds: {
      left: C("w", 0.24),
      top: C("h", 0.22),
      right: C("w", 0.24),
      bottom: C("h", 0.26)
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        points: [
          { x: dt("cx", Yt("cx", -90)), y: dt("cy", zt("cy", -90)) },
          { x: dt("cx", Yt("innerRx", -54)), y: dt("cy", zt("innerRy", -54)) },
          { x: dt("cx", Yt("cx", -18)), y: dt("cy", zt("cy", -18)) },
          { x: dt("cx", Yt("innerRx", 18)), y: dt("cy", zt("innerRy", 18)) },
          { x: dt("cx", Yt("cx", 54)), y: dt("cy", zt("cy", 54)) },
          { x: dt("cx", Yt("innerRx", 90)), y: dt("cy", zt("innerRy", 90)) },
          { x: dt("cx", Yt("cx", 126)), y: dt("cy", zt("cy", 126)) },
          { x: dt("cx", Yt("innerRx", 162)), y: dt("cy", zt("innerRy", 162)) },
          { x: dt("cx", Yt("cx", 198)), y: dt("cy", zt("cy", 198)) },
          { x: dt("cx", Yt("innerRx", 234)), y: dt("cy", zt("innerRy", 234)) }
        ]
      }
    ]
  },
  teardrop: {
    guides: [
      g("adj", 1e5),
      g("a", gt(0, "adj", 2e5)),
      g("tipDx", Y(C("w", "a"), 2e5)),
      g("tipDy", Y(C("h", "a"), 2e5)),
      g("tipX", dt("cx", "tipDx")),
      g("tipY", X("cy", "tipDy")),
      g("topCtrlX", dt("cx", Y("tipDx", 2))),
      g("rightCtrlY", X("cy", Y("tipDy", 2)))
    ],
    textBounds: {
      left: C("w", 0.146447),
      top: C("h", 0.277228),
      right: C("w", 0.146447),
      bottom: C("h", 0.277228)
    },
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        commands: [
          { type: "M", x: "w", y: "cy" },
          {
            type: "A",
            rx: "cx",
            ry: "cy",
            rotation: 0,
            largeArc: !0,
            sweep: !0,
            x: "cx",
            y: 0
          },
          { type: "Q", x1: "topCtrlX", y1: 0, x: "tipX", y: "tipY" },
          { type: "Q", x1: "w", y1: "rightCtrlY", x: "w", y: "cy" }
        ]
      }
    ]
  },
  homePlate: {
    guides: [
      g("adj", 5e4),
      g("a", gt(0, "adj", 1e5)),
      g("depth", Y(C("h", "a"), 1e5)),
      g("x1", X("w", "depth"))
    ],
    textBounds: {
      left: C("w", 0.08),
      top: C("h", 0.12),
      right: X("w", "x1"),
      bottom: C("h", 0.12)
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        coerceMiterJoin: "round",
        points: [
          { x: 0, y: 0 },
          { x: "x1", y: 0 },
          { x: "w", y: "cy" },
          { x: "x1", y: "h" },
          { x: 0, y: "h" }
        ]
      }
    ]
  },
  rightArrow: {
    guides: [
      g("adj1", 47500),
      g("adj2", 26e3),
      g("shaftInset", Y(C("h", gt(0, "adj1", 1e5)), 2e5)),
      g("headDepth", He(Y(C("w", gt(0, "adj2", 1e5)), 1e5), "hd2")),
      g("headStart", X("w", "headDepth")),
      g("y1", "shaftInset"),
      g("y2", X("h", "shaftInset"))
    ],
    textBounds: {
      left: C("w", 0.08),
      top: "y1",
      right: X("w", "headStart"),
      bottom: X("h", "y2")
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        coerceMiterJoin: "round",
        points: [
          { x: 0, y: "y1" },
          { x: "headStart", y: "y1" },
          { x: "headStart", y: 0 },
          { x: "w", y: "cy" },
          { x: "headStart", y: "h" },
          { x: "headStart", y: "y2" },
          { x: 0, y: "y2" }
        ]
      }
    ]
  },
  notchedRightArrow: {
    guides: [
      g("adj1", 5e4),
      g("adj2", 2e4),
      g("shaftInset", Y(C("h", gt(0, "adj1", 1e5)), 2e5)),
      g("headStart", X("w", Y(C("w", gt(0, "adj2", 1e5)), 1e5))),
      g("notchX", He("shaftInset", X("headStart", 1))),
      g("y1", "shaftInset"),
      g("y2", X("h", "shaftInset"))
    ],
    textBounds: {
      left: C("w", 0.08),
      top: "y1",
      right: X("w", "headStart"),
      bottom: X("h", "y2")
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        coerceMiterJoin: "round",
        points: [
          { x: 0, y: "y1" },
          { x: "headStart", y: "y1" },
          { x: "headStart", y: 0 },
          { x: "w", y: "cy" },
          { x: "headStart", y: "h" },
          { x: "headStart", y: "y2" },
          { x: 0, y: "y2" },
          { x: "notchX", y: "cy" }
        ]
      }
    ]
  },
  leftArrow: {
    guides: [
      g("adj1", 5e4),
      g("adj2", 26e3),
      g("shaftInset", Y(C("h", gt(0, "adj1", 1e5)), 2e5)),
      g("headEnd", He(Y(C("w", gt(0, "adj2", 1e5)), 1e5), "hd2")),
      g("y1", "shaftInset"),
      g("y2", X("h", "shaftInset"))
    ],
    textBounds: {
      left: "headEnd",
      top: "y1",
      right: C("w", 0.08),
      bottom: X("h", "y2")
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        coerceMiterJoin: "round",
        points: [
          { x: "w", y: "y1" },
          { x: "headEnd", y: "y1" },
          { x: "headEnd", y: 0 },
          { x: 0, y: "cy" },
          { x: "headEnd", y: "h" },
          { x: "headEnd", y: "y2" },
          { x: "w", y: "y2" }
        ]
      }
    ]
  },
  leftRightArrow: {
    guides: [
      g("adj1", 5e4),
      g("adj2", 24e3),
      g("shaftInset", Y(C("h", gt(0, "adj1", 1e5)), 2e5)),
      g("sideInsetRaw", Y(C("w", gt(0, "adj2", 5e4)), 1e5)),
      g("sideInset", He("sideInsetRaw", "hd2")),
      g("rightInset", X("w", "sideInset")),
      g("y1", "shaftInset"),
      g("y2", X("h", "shaftInset"))
    ],
    textBounds: {
      left: "sideInset",
      top: "y1",
      right: "sideInset",
      bottom: X("h", "y2")
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        coerceMiterJoin: "round",
        points: [
          { x: "sideInset", y: "y1" },
          { x: "rightInset", y: "y1" },
          { x: "rightInset", y: 0 },
          { x: "w", y: "cy" },
          { x: "rightInset", y: "h" },
          { x: "rightInset", y: "y2" },
          { x: "sideInset", y: "y2" },
          { x: "sideInset", y: "h" },
          { x: 0, y: "cy" },
          { x: "sideInset", y: 0 }
        ]
      }
    ]
  },
  upArrow: {
    guides: [
      g("adj1", 5e4),
      g("adj2", 25e3),
      g("shaftLeft", Y(C("w", gt(0, "adj1", 1e5)), 2e5)),
      g("shaftRight", X("w", "shaftLeft")),
      g("headBaseYRaw", Y(C("h", gt(0, "adj2", 1e5)), 1e5)),
      g("headBaseY", He("headBaseYRaw", "wd2"))
    ],
    textBounds: {
      left: "shaftLeft",
      top: "headBaseY",
      right: X("w", "shaftRight"),
      bottom: C("h", 0.08)
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        coerceMiterJoin: "round",
        points: [
          { x: "shaftLeft", y: "headBaseY" },
          { x: "shaftLeft", y: "h" },
          { x: "shaftRight", y: "h" },
          { x: "shaftRight", y: "headBaseY" },
          { x: "w", y: "headBaseY" },
          { x: "cx", y: 0 },
          { x: 0, y: "headBaseY" }
        ]
      }
    ]
  },
  downArrow: {
    guides: [
      g("adj1", 5e4),
      g("adj2", 75e3),
      g("shaftLeft", Y(C("w", gt(0, "adj1", 1e5)), 2e5)),
      g("shaftRight", X("w", "shaftLeft")),
      g("headBaseYRaw", Y(C("h", gt(0, "adj2", 1e5)), 1e5)),
      g("headBaseY", He("headBaseYRaw", X("h", 1)))
    ],
    textBounds: {
      left: "shaftLeft",
      top: C("h", 0.08),
      right: X("w", "shaftRight"),
      bottom: X("h", "headBaseY")
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        coerceMiterJoin: "round",
        points: [
          { x: "shaftLeft", y: 0 },
          { x: "shaftLeft", y: "headBaseY" },
          { x: 0, y: "headBaseY" },
          { x: "cx", y: "h" },
          { x: "w", y: "headBaseY" },
          { x: "shaftRight", y: "headBaseY" },
          { x: "shaftRight", y: 0 }
        ]
      }
    ]
  },
  quadArrow: {
    guides: [
      g("adj1", 22500),
      g("adj2", 22500),
      g("adj3", 22500),
      g("shaftHalf", Y(C("ss", gt(0, "adj2", 5e4)), 1e5)),
      g("maxArmHalf", Y(X(1e5, C(gt(0, "adj2", 5e4), 2)), 2)),
      g("armHalf", Y(C("ss", gt(0, "adj1", dt(gt(0, "adj2", 5e4), gt(0, "adj2", 5e4)))), 2e5)),
      g("headInset", Y(C("ss", gt(0, "adj3", "maxArmHalf")), 1e5)),
      g("armX1", X("cx", "armHalf")),
      g("armX2", dt("cx", "armHalf")),
      g("shaftX1", X("cx", "shaftHalf")),
      g("shaftX2", dt("cx", "shaftHalf")),
      g("armY1", X("cy", "armHalf")),
      g("armY2", dt("cy", "armHalf")),
      g("shaftY1", X("cy", "shaftHalf")),
      g("shaftY2", dt("cy", "shaftHalf")),
      g("headRightX", X("w", "headInset")),
      g("headBottomY", X("h", "headInset")),
      g("textInsetX", Y(C("armHalf", "headInset"), fn("shaftHalf", 1)))
    ],
    textBounds: {
      left: "textInsetX",
      top: "armY1",
      right: X("w", X("w", "textInsetX")),
      bottom: X("h", "armY2")
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        coerceMiterJoin: "round",
        points: [
          { x: 0, y: "cy" },
          { x: "headInset", y: "shaftY1" },
          { x: "headInset", y: "armY1" },
          { x: "armX1", y: "armY1" },
          { x: "armX1", y: "headInset" },
          { x: "shaftX1", y: "headInset" },
          { x: "cx", y: 0 },
          { x: "shaftX2", y: "headInset" },
          { x: "armX2", y: "headInset" },
          { x: "armX2", y: "armY1" },
          { x: "headRightX", y: "armY1" },
          { x: "headRightX", y: "shaftY1" },
          { x: "w", y: "cy" },
          { x: "headRightX", y: "shaftY2" },
          { x: "headRightX", y: "armY2" },
          { x: "armX2", y: "armY2" },
          { x: "armX2", y: "headBottomY" },
          { x: "shaftX2", y: "headBottomY" },
          { x: "cx", y: "h" },
          { x: "shaftX1", y: "headBottomY" },
          { x: "armX1", y: "headBottomY" },
          { x: "armX1", y: "armY2" },
          { x: "headInset", y: "armY2" },
          { x: "headInset", y: "shaftY2" }
        ]
      }
    ]
  },
  leftRightUpArrow: {
    guides: [
      g("sideHeadInset", C("w", 28.35 / 175)),
      g("sideShoulderY", C("h", 69.3 / 126)),
      g("topHeadBaseY", C("h", 28.35 / 126)),
      g("topHeadInnerLeft", C("w", 59.15 / 175)),
      g("shaftLeft", C("w", 73.325 / 175)),
      g("shaftRight", C("w", 101.675 / 175)),
      g("topHeadInnerRight", C("w", 115.85 / 175)),
      g("barRight", C("w", 146.65 / 175)),
      g("barTop", C("h", 83.475 / 126)),
      g("barMid", C("h", 97.65 / 126)),
      g("barBottom", C("h", 111.825 / 126))
    ],
    textBounds: {
      left: C("w", 0.2),
      top: "topHeadBaseY",
      right: C("w", 0.2),
      bottom: X("h", "barBottom")
    },
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        coerceMiterJoin: "round",
        commands: [
          { type: "M", x: "l", y: "barMid" },
          { type: "L", x: "sideHeadInset", y: "sideShoulderY" },
          { type: "L", x: "sideHeadInset", y: "barTop" },
          { type: "L", x: "shaftLeft", y: "barTop" },
          { type: "L", x: "shaftLeft", y: "topHeadBaseY" },
          { type: "L", x: "topHeadInnerLeft", y: "topHeadBaseY" },
          { type: "L", x: "hc", y: "t" },
          { type: "L", x: "topHeadInnerRight", y: "topHeadBaseY" },
          { type: "L", x: "shaftRight", y: "topHeadBaseY" },
          { type: "L", x: "shaftRight", y: "barTop" },
          { type: "L", x: "barRight", y: "barTop" },
          { type: "L", x: "barRight", y: "sideShoulderY" },
          { type: "L", x: "r", y: "barMid" },
          { type: "L", x: "barRight", y: "b" },
          { type: "L", x: "barRight", y: "barBottom" },
          { type: "L", x: "sideHeadInset", y: "barBottom" },
          { type: "L", x: "sideHeadInset", y: "b" },
          { type: "Z" }
        ]
      }
    ]
  },
  bentArrow: {
    guides: [
      g("adj1", 26e3),
      g("adj2", 42e3),
      g("adj3", 18e3),
      g("a1", gt(12e3, "adj1", 38e3)),
      g("a2", gt(26e3, "adj2", 76e3)),
      g("a3", gt(16e3, "adj3", 42e3)),
      g("th", Y(C("ss", "a1"), 1e5)),
      g("headLen", Y(C("ss", "a3"), 1e5)),
      g("shaftEndX", fn(dt("th", 1), X("w", "headLen"))),
      g("bendRaw", Y(C("ss", "a2"), 1e5)),
      g("bend", He("bendRaw", X("shaftEndX", 1), X("h", 1))),
      g("topGap", fn(Y("th", 2), C("ss", 0.1))),
      g("inner", fn(X(X("bend", "th"), "topGap"), 1)),
      g("headH", fn(dt("th", C("th", 0.12)), C("ss", 0.24))),
      g("headHalf", Y("headH", 2)),
      g("headMid", dt("topGap", "headHalf")),
      g("headBottom", dt("topGap", "headH")),
      g("innerArcStartX", dt("th", "topGap"))
    ],
    textBounds: {
      left: C("w", 0.08),
      top: C("h", 0.18),
      right: C("w", 0.22),
      bottom: C("h", 0.18)
    },
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        coerceMiterJoin: "round",
        commands: [
          { type: "M", x: "w", y: "headMid" },
          { type: "L", x: "shaftEndX", y: "topGap" },
          { type: "L", x: "bend", y: "topGap" },
          { type: "OA", rx: X("bend", "topGap"), ry: X("bend", "topGap"), startAngle: "3cd4", sweepAngle: -54e5 },
          { type: "L", x: 0, y: "bend" },
          { type: "L", x: 0, y: "h" },
          { type: "L", x: "th", y: "h" },
          { type: "L", x: "th", y: "bend" },
          { type: "L", x: "innerArcStartX", y: "bend" },
          { type: "OA", rx: "inner", ry: "inner", startAngle: "cd2", sweepAngle: "cd4" },
          { type: "L", x: "shaftEndX", y: dt("topGap", "th") },
          { type: "L", x: "shaftEndX", y: "headBottom" },
          { type: "Z" }
        ]
      }
    ]
  },
  uturnArrow: {
    guides: [
      g("adj1", 25e3),
      g("adj2", 25e3),
      g("adj3", 3e4),
      g("adj4", 45e3),
      g("adj5", 45e3),
      g("a2", gt(0, "adj2", 25e3)),
      g("maxAdj1", C("a2", 2)),
      g("a1", gt(0, "adj1", "maxAdj1")),
      g("q2", Y(C("a1", "ss"), "h")),
      g("q3", X(1e5, "q2")),
      g("maxAdj3", Y(C("q3", "h"), "ss")),
      g("a3", gt(0, "adj3", "maxAdj3")),
      g("q1", dt("a3", "a1")),
      g("minAdj5", Y(C("q1", "ss"), "h")),
      g("a5", gt("minAdj5", "adj5", 1e5)),
      g("th", Y(C("ss", "a1"), 1e5)),
      g("aw2", Y(C("ss", "a2"), 1e5)),
      g("th2", Y("th", 2)),
      g("dh2", X("aw2", "th2")),
      g("y5", Y(C("h", "a5"), 1e5)),
      g("ah", Y(C("ss", "a3"), 1e5)),
      g("y4", X("y5", "ah")),
      g("x9", X("r", "dh2")),
      g("bw", Y("x9", 2)),
      g("bs", He("bw", "y4")),
      g("maxAdj4", Y(C("bs", 1e5), "ss")),
      g("a4", gt(0, "adj4", "maxAdj4")),
      g("bd", Y(C("ss", "a4"), 1e5)),
      g("bd3", X("bd", "th")),
      g("bd2", fn("bd3", 0)),
      g("x3", dt("th", "bd2")),
      g("x8", X("r", "aw2")),
      g("x6", X("x8", "aw2")),
      g("x7", dt("x6", "dh2")),
      g("x4", X("x9", "bd")),
      g("x5", X("x7", "bd2"))
    ],
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        coerceMiterJoin: "round",
        commands: [
          { type: "M", x: "l", y: "b" },
          { type: "L", x: "l", y: "bd" },
          { type: "OA", rx: "bd", ry: "bd", startAngle: "cd2", sweepAngle: "cd4" },
          { type: "L", x: "x4", y: "t" },
          { type: "OA", rx: "bd", ry: "bd", startAngle: "3cd4", sweepAngle: "cd4" },
          { type: "L", x: "x9", y: "y4" },
          { type: "L", x: "r", y: "y4" },
          { type: "L", x: "x8", y: "y5" },
          { type: "L", x: "x6", y: "y4" },
          { type: "L", x: "x7", y: "y4" },
          { type: "L", x: "x7", y: "x3" },
          { type: "OA", rx: "bd2", ry: "bd2", startAngle: 0, sweepAngle: -54e5 },
          { type: "L", x: "x3", y: "th" },
          { type: "OA", rx: "bd2", ry: "bd2", startAngle: "3cd4", sweepAngle: -54e5 },
          { type: "L", x: "th", y: "b" },
          { type: "Z" }
        ]
      }
    ]
  },
  leftUpArrow: {
    guides: [
      g("sideX", C("w", 0.25)),
      g("headBaseY", C("h", 29.25 / 123)),
      g("armY", C("h", 64.5 / 123)),
      g("barY", C("h", 79.125 / 123)),
      g("leftShoulderY", C("h", 93.75 / 123)),
      g("bodyBottomY", C("h", 108.375 / 123)),
      g("shaftLeft", C("w", 0.625)),
      g("headLeft", C("w", 0.5)),
      g("headTipX", C("w", 0.75)),
      g("shaftRight", C("w", 0.875))
    ],
    textBounds: {
      left: "sideX",
      top: "barY",
      right: X("w", "shaftRight"),
      bottom: X("h", "bodyBottomY")
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        coerceMiterJoin: "round",
        points: [
          { x: "l", y: "leftShoulderY" },
          { x: "sideX", y: "armY" },
          { x: "sideX", y: "barY" },
          { x: "shaftLeft", y: "barY" },
          { x: "shaftLeft", y: "headBaseY" },
          { x: "headLeft", y: "headBaseY" },
          { x: "headTipX", y: "t" },
          { x: "r", y: "headBaseY" },
          { x: "shaftRight", y: "headBaseY" },
          { x: "shaftRight", y: "bodyBottomY" },
          { x: "sideX", y: "bodyBottomY" },
          { x: "sideX", y: "b" }
        ]
      }
    ]
  },
  bentUpArrow: {
    guides: [
      g("adj1", 25e3),
      g("adj2", 25e3),
      g("adj3", 25e3),
      g("a1", gt(0, "adj1", 5e4)),
      g("a2", gt(0, "adj2", 5e4)),
      g("a3", gt(0, "adj3", 5e4)),
      g("y1", Y(C("ss", "a3"), 1e5)),
      g("dx1", Y(C("ss", "a2"), 5e4)),
      g("x1", X("r", "dx1")),
      g("dx3", Y(C("ss", "a2"), 1e5)),
      g("x3", X("r", "dx3")),
      g("dx2", Y(C("ss", "a1"), 2e5)),
      g("x2", X("x3", "dx2")),
      g("x4", dt("x3", "dx2")),
      g("dy2", Y(C("ss", "a1"), 1e5)),
      g("y2", X("b", "dy2"))
    ],
    textBounds: {
      left: "l",
      top: "y2",
      right: X("w", "x4"),
      bottom: "t"
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        coerceMiterJoin: "round",
        points: [
          { x: "l", y: "y2" },
          { x: "x2", y: "y2" },
          { x: "x2", y: "y1" },
          { x: "x1", y: "y1" },
          { x: "x3", y: "t" },
          { x: "r", y: "y1" },
          { x: "x4", y: "y1" },
          { x: "x4", y: "b" },
          { x: "l", y: "b" }
        ]
      }
    ]
  },
  rightArrowCallout: {
    guides: [
      g("adj1", 25e3),
      g("adj2", 25e3),
      g("adj3", 25e3),
      g("adj4", 64977),
      g("maxAdj2", Y(C(5e4, "h"), "ss")),
      g("a2", gt(0, "adj2", "maxAdj2")),
      g("maxAdj1", C("a2", 2)),
      g("a1", gt(0, "adj1", "maxAdj1")),
      g("maxAdj3", Y(C(1e5, "w"), "ss")),
      g("a3", gt(0, "adj3", "maxAdj3")),
      g("q2", Y(C("a3", "ss"), "w")),
      g("maxAdj4", X(1e5, "q2")),
      g("a4", gt(0, "adj4", "maxAdj4")),
      g("dy1", Y(C("ss", "a2"), 1e5)),
      g("dy2", Y(C("ss", "a1"), 2e5)),
      g("y1", X("vc", "dy1")),
      g("y2", X("vc", "dy2")),
      g("y3", dt("vc", "dy2")),
      g("y4", dt("vc", "dy1")),
      g("dx3", Y(C("ss", "a3"), 1e5)),
      g("x3", X("r", "dx3")),
      g("x2", Y(C("w", "a4"), 1e5)),
      g("x1", Y("x2", 2))
    ],
    textBounds: {
      left: "l",
      top: "t",
      right: X("w", "x2"),
      bottom: "t"
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        coerceMiterJoin: "round",
        points: [
          { x: "l", y: "t" },
          { x: "x2", y: "t" },
          { x: "x2", y: "y2" },
          { x: "x3", y: "y2" },
          { x: "x3", y: "y1" },
          { x: "r", y: "vc" },
          { x: "x3", y: "y4" },
          { x: "x3", y: "y3" },
          { x: "x2", y: "y3" },
          { x: "x2", y: "b" },
          { x: "l", y: "b" }
        ]
      }
    ]
  },
  leftArrowCallout: {
    guides: [
      g("headRight", C("w", 22 / 120)),
      g("bodyLeft", C("w", 42.028 / 120)),
      g("headTop", C("h", 22 / 88)),
      g("shaftTop", C("h", 33 / 88)),
      g("shaftBottom", C("h", 55 / 88)),
      g("headBottom", C("h", 66 / 88))
    ],
    textBounds: {
      left: "bodyLeft",
      top: "t",
      right: "l",
      bottom: "t"
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        coerceMiterJoin: "round",
        points: [
          { x: "l", y: "vc" },
          { x: "headRight", y: "headTop" },
          { x: "headRight", y: "shaftTop" },
          { x: "bodyLeft", y: "shaftTop" },
          { x: "bodyLeft", y: 0 },
          { x: "r", y: 0 },
          { x: "r", y: "b" },
          { x: "bodyLeft", y: "b" },
          { x: "bodyLeft", y: "shaftBottom" },
          { x: "headRight", y: "shaftBottom" },
          { x: "headRight", y: "headBottom" }
        ]
      }
    ]
  },
  leftRightArrowCallout: {
    guides: [
      g("adj1", 25e3),
      g("adj2", 25e3),
      g("adj3", 25e3),
      g("adj4", 48123),
      g("maxAdj2", Y(C(5e4, "h"), "ss")),
      g("a2", gt(0, "adj2", "maxAdj2")),
      g("maxAdj1", C("a2", 2)),
      g("a1", gt(0, "adj1", "maxAdj1")),
      g("maxAdj3", Y(C(5e4, "w"), "ss")),
      g("a3", gt(0, "adj3", "maxAdj3")),
      g("q2", Y(C("a3", "ss"), "wd2")),
      g("maxAdj4", X(1e5, "q2")),
      g("a4", gt(0, "adj4", "maxAdj4")),
      g("dy1", Y(C("ss", "a2"), 1e5)),
      g("dy2", Y(C("ss", "a1"), 2e5)),
      g("y1", X("vc", "dy1")),
      g("y2", X("vc", "dy2")),
      g("y3", dt("vc", "dy2")),
      g("y4", dt("vc", "dy1")),
      g("x1", Y(C("ss", "a3"), 1e5)),
      g("x4", X("r", "x1")),
      g("dx2", Y(C("w", "a4"), 2e5)),
      g("x2", X("hc", "dx2")),
      g("x3", dt("hc", "dx2"))
    ],
    textBounds: {
      left: "x2",
      top: "t",
      right: X("w", "x3"),
      bottom: "t"
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        coerceMiterJoin: "round",
        points: [
          { x: "l", y: "vc" },
          { x: "x1", y: "y1" },
          { x: "x1", y: "y2" },
          { x: "x2", y: "y2" },
          { x: "x2", y: "t" },
          { x: "x3", y: "t" },
          { x: "x3", y: "y2" },
          { x: "x4", y: "y2" },
          { x: "x4", y: "y1" },
          { x: "r", y: "vc" },
          { x: "x4", y: "y4" },
          { x: "x4", y: "y3" },
          { x: "x3", y: "y3" },
          { x: "x3", y: "b" },
          { x: "x2", y: "b" },
          { x: "x2", y: "y3" },
          { x: "x1", y: "y3" },
          { x: "x1", y: "y4" }
        ]
      }
    ]
  },
  upArrowCallout: {
    guides: [
      g("bodyTop", C("h", 29.76955 / 85)),
      g("neckTop", C("h", 21.25 / 85)),
      g("shaftLeft", C("w", 48.375 / 118)),
      g("shaftRight", C("w", 69.625 / 118)),
      g("neckLeft", C("w", 37.75 / 118)),
      g("neckRight", C("w", 80.25 / 118))
    ],
    textBounds: {
      left: "l",
      top: "bodyTop",
      right: "l",
      bottom: "t"
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        coerceMiterJoin: "round",
        points: [
          { x: "l", y: "bodyTop" },
          { x: "shaftLeft", y: "bodyTop" },
          { x: "shaftLeft", y: "neckTop" },
          { x: "neckLeft", y: "neckTop" },
          { x: "hc", y: "t" },
          { x: "neckRight", y: "neckTop" },
          { x: "shaftRight", y: "neckTop" },
          { x: "shaftRight", y: "bodyTop" },
          { x: "r", y: "bodyTop" },
          { x: "r", y: "b" },
          { x: "l", y: "b" }
        ]
      }
    ]
  },
  quadArrowCallout: {
    guides: [
      g("adj1", 18515),
      g("adj2", 18515),
      g("adj3", 18515),
      g("adj4", 48123),
      g("a2", gt(0, "adj2", 5e4)),
      g("maxAdj1", C("a2", 2)),
      g("a1", gt(0, "adj1", "maxAdj1")),
      g("maxAdj3", X(5e4, "a2")),
      g("a3", gt(0, "adj3", "maxAdj3")),
      g("q2", C("a3", 2)),
      g("maxAdj4", X(1e5, "q2")),
      g("a4", gt("a1", "adj4", "maxAdj4")),
      g("dx2", Y(C("ss", "a2"), 1e5)),
      g("dx3", Y(C("ss", "a1"), 2e5)),
      g("ah", Y(C("ss", "a3"), 1e5)),
      g("dx1", Y(C("w", "a4"), 2e5)),
      g("dy1", Y(C("h", "a4"), 2e5)),
      g("x8", X("r", "ah")),
      g("x2", X("hc", "dx1")),
      g("x7", dt("hc", "dx1")),
      g("x3", X("hc", "dx2")),
      g("x6", dt("hc", "dx2")),
      g("x4", X("hc", "dx3")),
      g("x5", dt("hc", "dx3")),
      g("y8", X("b", "ah")),
      g("y2", X("vc", "dy1")),
      g("y7", dt("vc", "dy1")),
      g("y3", X("vc", "dx2")),
      g("y6", dt("vc", "dx2")),
      g("y4", X("vc", "dx3")),
      g("y5", dt("vc", "dx3"))
    ],
    textBounds: {
      left: "x2",
      top: "y2",
      right: X("w", "x7"),
      bottom: X("h", "y7")
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        coerceMiterJoin: "round",
        points: [
          { x: "l", y: "vc" },
          { x: "ah", y: "y3" },
          { x: "ah", y: "y4" },
          { x: "x2", y: "y4" },
          { x: "x2", y: "y2" },
          { x: "x4", y: "y2" },
          { x: "x4", y: "ah" },
          { x: "x3", y: "ah" },
          { x: "hc", y: "t" },
          { x: "x6", y: "ah" },
          { x: "x5", y: "ah" },
          { x: "x5", y: "y2" },
          { x: "x7", y: "y2" },
          { x: "x7", y: "y4" },
          { x: "x8", y: "y4" },
          { x: "x8", y: "y3" },
          { x: "r", y: "vc" },
          { x: "x8", y: "y6" },
          { x: "x8", y: "y5" },
          { x: "x7", y: "y5" },
          { x: "x7", y: "y7" },
          { x: "x5", y: "y7" },
          { x: "x5", y: "y8" },
          { x: "x6", y: "y8" },
          { x: "hc", y: "b" },
          { x: "x3", y: "y8" },
          { x: "x4", y: "y8" },
          { x: "x4", y: "y7" },
          { x: "x2", y: "y7" },
          { x: "x2", y: "y5" },
          { x: "ah", y: "y5" },
          { x: "ah", y: "y6" }
        ]
      }
    ]
  },
  stripedRightArrow: {
    guides: [
      g("stripeWidth", C("w", 1.9375 / 157)),
      g("stripeGap", C("w", 1.9375 / 157)),
      g("stripeX1", 0),
      g("stripeX2", C("w", 3.875 / 157)),
      g("bodyLeft", C("w", 9.6875 / 157)),
      g("headStart", C("w", 126 / 157)),
      g("shaftInset", C("h", 0.25)),
      g("y1", "shaftInset"),
      g("y2", X("h", "shaftInset"))
    ],
    textBounds: {
      left: "bodyLeft",
      top: "y1",
      right: X("w", "headStart"),
      bottom: X("h", "y2")
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        coerceMiterJoin: "round",
        points: [
          { x: "bodyLeft", y: "y1" },
          { x: "headStart", y: "y1" },
          { x: "headStart", y: 0 },
          { x: "w", y: "cy" },
          { x: "headStart", y: "h" },
          { x: "headStart", y: "y2" },
          { x: "bodyLeft", y: "y2" }
        ]
      },
      {
        kind: "polygon",
        fill: "stroke",
        stroke: "none",
        applyLineStyles: !1,
        points: [
          { x: "stripeX1", y: "y1" },
          { x: dt("stripeX1", "stripeWidth"), y: "y1" },
          { x: dt("stripeX1", "stripeWidth"), y: "y2" },
          { x: "stripeX1", y: "y2" }
        ]
      },
      {
        kind: "polygon",
        fill: "stroke",
        stroke: "none",
        applyLineStyles: !1,
        points: [
          { x: "stripeX2", y: "y1" },
          { x: dt("stripeX2", "stripeWidth"), y: "y1" },
          { x: dt("stripeX2", "stripeWidth"), y: "y2" },
          { x: "stripeX2", y: "y2" }
        ]
      }
    ]
  },
  cube: {
    guides: [
      g("adj", 25e3),
      g("a", gt(0, "adj", 1e5)),
      g("y1", Y(C("ss", "a"), 1e5)),
      g("y4", X("b", "y1")),
      g("y2", Y("y4", 2)),
      g("y3", Y(dt("y1", "b"), 2)),
      g("x4", X("r", "y1")),
      g("x2", Y("x4", 2)),
      g("x3", Y(dt("y1", "r"), 2))
    ],
    textBounds: {
      left: "l",
      top: "y1",
      right: X("w", "x4"),
      bottom: "t"
    },
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        commands: [
          { type: "M", x: "l", y: "y1" },
          { type: "L", x: "x4", y: "y1" },
          { type: "L", x: "x4", y: "b" },
          { type: "L", x: "l", y: "b" },
          { type: "Z" }
        ]
      },
      {
        kind: "path",
        fill: "darken",
        defaultJoin: "round",
        commands: [
          { type: "M", x: "x4", y: "y1" },
          { type: "L", x: "r", y: "t" },
          { type: "L", x: "r", y: "y4" },
          { type: "L", x: "x4", y: "b" },
          { type: "Z" }
        ]
      },
      {
        kind: "path",
        fill: "lightenLess",
        defaultJoin: "round",
        commands: [
          { type: "M", x: "l", y: "y1" },
          { type: "L", x: "y1", y: "t" },
          { type: "L", x: "r", y: "t" },
          { type: "L", x: "x4", y: "y1" },
          { type: "Z" }
        ]
      }
    ]
  }
}, y0 = {
  left: 0,
  top: 0,
  right: 0,
  bottom: 0
}, jl = {
  upDownArrow: {
    base: "leftRightArrow",
    swapAxes: !0,
    transform: "rotate90"
  }
};
function Ol(t, e) {
  const n = jl[t];
  if (n) {
    const l = n.swapAxes ? {
      ...e,
      width: e.height,
      height: e.width
    } : e, c = Ol(n.base, l);
    if (!c)
      return;
    if (!n.transform)
      return c;
    const d = document.createElementNS("http://www.w3.org/2000/svg", "g");
    return d.appendChild(c), d.setAttribute("transform", x0(n.transform, e)), d;
  }
  const r = $l[t];
  if (!r)
    return;
  const i = Object.entries(e.adjustments ?? {}).map(([l, c]) => ({
    name: l,
    value: c
  })), o = Pl(e.width, e.height, [...r.guides ?? [], ...i]), a = r.elements.map((l) => b0(l, e, o));
  if (a.length === 1)
    return a[0];
  const s = document.createElementNS("http://www.w3.org/2000/svg", "g");
  for (const l of a)
    s.appendChild(l);
  return s;
}
function Hl(t, e) {
  const n = jl[t];
  if (n) {
    const a = n.swapAxes ? {
      ...e,
      width: e.height,
      height: e.width
    } : e, s = Hl(n.base, a);
    return s ? n.transform ? v0(s, n.transform, e.width, e.height) : s : void 0;
  }
  const r = $l[t];
  if (!r?.textBounds)
    return;
  const i = Object.entries(e.adjustments ?? {}).map(([a, s]) => ({ name: a, value: s })), o = Pl(e.width, e.height, [...r.guides ?? [], ...i]);
  return {
    left: o.resolve(r.textBounds.left),
    top: o.resolve(r.textBounds.top),
    right: o.resolve(r.textBounds.right),
    bottom: o.resolve(r.textBounds.bottom)
  };
}
function x0(t, e) {
  switch (t) {
    case "mirrorX":
      return `translate(${It(e.width)} 0) scale(-1 1)`;
    case "rotate90":
      return `translate(${It(e.width)} 0) rotate(90)`;
    case "rotate-90":
      return `translate(0 ${It(e.height)}) rotate(-90)`;
    default:
      return "";
  }
}
function v0(t, e, n, r) {
  switch (e) {
    case "mirrorX":
      return {
        left: t.right,
        top: t.top,
        right: t.left,
        bottom: t.bottom
      };
    case "rotate90":
      return {
        left: t.bottom,
        top: t.left,
        right: t.top,
        bottom: t.right
      };
    case "rotate-90":
      return {
        left: t.top,
        top: t.right,
        right: t.bottom,
        bottom: t.left
      };
    default:
      return y0;
  }
}
function b0(t, e, n) {
  const r = w0(t, n);
  return S0(r, t, e, n), r;
}
function w0(t, e) {
  switch (t.kind) {
    case "path": {
      const n = document.createElementNS("http://www.w3.org/2000/svg", "path");
      return n.setAttribute("d", d0(t.commands, e)), n;
    }
    case "polygon": {
      const n = document.createElementNS("http://www.w3.org/2000/svg", "polygon");
      return n.setAttribute("points", u0(t.points, e)), n;
    }
    case "ellipse": {
      const n = document.createElementNS("http://www.w3.org/2000/svg", "ellipse");
      return n.setAttribute("cx", It(e.resolve(t.cx))), n.setAttribute("cy", It(e.resolve(t.cy))), n.setAttribute("rx", It(e.resolve(t.rx))), n.setAttribute("ry", It(e.resolve(t.ry))), n;
    }
    case "circle": {
      const n = document.createElementNS("http://www.w3.org/2000/svg", "circle");
      return n.setAttribute("cx", It(e.resolve(t.cx))), n.setAttribute("cy", It(e.resolve(t.cy))), n.setAttribute("r", It(e.resolve(t.r))), n;
    }
    default:
      return document.createElementNS("http://www.w3.org/2000/svg", "g");
  }
}
function S0(t, e, n, r) {
  const i = $o(e.fill, n), o = $o(e.stroke ?? "stroke", n), a = A0(e, n, r);
  if (t.setAttribute("fill", i), t.setAttribute("stroke", o), o !== "none" ? t.setAttribute("stroke-width", String(a)) : t.removeAttribute("stroke-width"), e.fillRule && t.setAttribute("fill-rule", e.fillRule), e.clipRule && t.setAttribute("clip-rule", e.clipRule), e.fillOpacity != null) {
    const s = i === "transparent" ? 0 : e.fillOpacity;
    t.setAttribute("fill-opacity", It(s));
  }
  e.applyLineStyles !== !1 && o !== "none" && n.applyLineStyles(t, n.line, { defaultJoin: e.defaultJoin }), e.applyDashPattern && (e.applyLineStyles === !1 || o === "none") && n.applyDashPattern(t, n.line), e.lineCap && t.setAttribute("stroke-linecap", e.lineCap), e.defaultJoin && e.defaultJoin !== "miter" && n.line?.lineJoin === "miter" && t.setAttribute("stroke-linejoin", e.defaultJoin), e.coerceMiterJoin && n.line?.lineJoin === "miter" && t.setAttribute("stroke-linejoin", e.coerceMiterJoin), e.lineJoin && t.setAttribute("stroke-linejoin", e.lineJoin);
}
function $o(t, e) {
  switch (t) {
    case void 0:
    case "fill":
      return e.fill;
    case "lightenMore":
      return Mn(e.fill, "lightenMore");
    case "lighten":
      return Mn(e.fill, "lighten");
    case "lightenLess":
      return Mn(e.fill, "lightenLess");
    case "darken":
      return Mn(e.fill, "darken");
    case "darkenLess":
      return Mn(e.fill, "darkenLess");
    case "stroke":
      return e.stroke;
    case "none":
      return "none";
    default:
      return t;
  }
}
function Mn(t, e) {
  if (!/^#[0-9a-f]{6}$/i.test(t))
    return t;
  switch (e) {
    case "lightenMore":
      return zr(t, 0.5);
    case "lighten":
      return zr(t, 0.42);
    case "lightenLess":
      return zr(t, 0.24);
    case "darken":
      return gi(t, 0.62);
    case "darkenLess":
      return gi(t, 0.8);
    default:
      return t;
  }
}
function A0(t, e, n) {
  const r = t.strokeWidth != null ? n.resolve(t.strokeWidth) : e.strokeWidth;
  return t.minStrokeWidth == null ? r : Math.max(r, t.minStrokeWidth);
}
function fi(t, e, n = {}) {
  return Nc(() => {
    const r = n.mediaRegistry ?? new ws(e), i = document.createElement("div");
    i.className = ["pptxv-slide", n.thumbnail ? "pptxv-slide--thumbnail" : "", n.className ?? ""].filter(Boolean).join(" "), i.style.position = "relative", i.style.width = `${t.width}px`, i.style.height = `${t.height}px`, Hi(i, t.background, r);
    for (const o of t.items)
      i.appendChild(_0(o, r, n, t.id));
    return i;
  }, or(e)?.aliases);
}
function _0(t, e, n, r) {
  return t.kind === "text" ? k0(t, e) : t.kind === "shape" ? C0(t, e) : t.kind === "image" ? R0(t.mediaId, t, e) : t.kind === "media" ? I0(t, e) : t.kind === "ole" ? B0(t, e, n, r) : t.kind === "table" ? O0(t, e) : t.kind === "chart" ? G0(t, e) : cp(t.transform, t.label);
}
function $r(t) {
  const e = t.opacity;
  return typeof e == "number" && Number.isFinite(e) ? e : void 0;
}
function Je(t, e, n) {
  const r = document.createElement("div");
  r.className = e, r.style.left = `${t.x}px`, r.style.top = `${t.y}px`, r.style.width = `${Math.max(t.width, 1)}px`, r.style.height = `${Math.max(t.height, 1)}px`, r.style.position = "absolute", r.style.transformOrigin = "center center";
  const i = [];
  return t.flipH && i.push("scaleX(-1)"), t.flipV && i.push("scaleY(-1)"), t.rotation && i.push(`rotate(${t.rotation}deg)`), i.length && (r.style.transform = i.join(" ")), n != null && (r.style.opacity = String(n)), r;
}
function k0(t, e) {
  const n = t.transform.width <= 0, r = t.transform.height <= 0, i = Je(t.transform, "pptxv-item pptxv-item--text", $r(t));
  (n || r) && M0(i, n, r), t.placeholder?.type && (i.dataset.placeholderType = t.placeholder.type), t.placeholder?.idx && (i.dataset.placeholderIdx = t.placeholder.idx), dp(i, t.textFrame), Sa(i, t.fill, t.line, e), Jn(i, t.shadow);
  const o = zi(t.textFrame, wp(t.fill) ?? "#111827", {
    omitPlaceholderBulletLabels: !!t.placeholder?.type,
    availableWidth: n ? void 0 : t.transform.width,
    availableHeight: r ? void 0 : t.transform.height
  });
  return n && (o.style.width = "auto"), r && (o.style.height = "auto"), t.fill.type === "picture" && (o.style.position = "relative", o.style.zIndex = "1"), i.appendChild(o), Vn(i, t, !Aa(t.textFrame)), i;
}
function M0(t, e, n) {
  e && (t.style.width = "auto", t.style.minWidth = "fit-content"), n && (t.style.height = "auto");
  const r = e ? "-50%" : "0", i = n ? "-50%" : "0", o = t.style.transform;
  t.style.transform = [`translate(${r}, ${i})`, o].filter(Boolean).join(" "), t.style.transformOrigin = "0 0";
}
function C0(t, e) {
  const n = Je(t.transform, "pptxv-item pptxv-item--shape", $r(t));
  n.dataset.shapeType = t.shapeType, t.placeholder?.type && (n.dataset.placeholderType = t.placeholder.type), t.placeholder?.idx && (n.dataset.placeholderIdx = t.placeholder.idx), Jn(n, t.shadow);
  const r = yp(t), i = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  i.setAttribute(
    "viewBox",
    `${-r} ${-r} ${Math.max(t.transform.width, 1) + r * 2} ${Math.max(t.transform.height, 1) + r * 2}`
  ), i.setAttribute("width", `${Math.max(t.transform.width, 1) + r * 2}`), i.setAttribute("height", `${Math.max(t.transform.height, 1) + r * 2}`), i.setAttribute("overflow", "visible"), i.style.position = "absolute", i.style.left = `${-r}px`, i.style.top = `${-r}px`, i.style.pointerEvents = "none", i.classList.add("pptxv-shape-svg");
  const o = up(t, e);
  if (o.defs.length) {
    const a = document.createElementNS("http://www.w3.org/2000/svg", "defs");
    for (const s of o.defs)
      a.appendChild(s);
    i.appendChild(a);
  }
  if (i.appendChild(o.node), n.appendChild(i), t.textFrame && kp(t.textFrame)) {
    const a = zi(t.textFrame, t.line?.color ?? "#111827", {
      omitPlaceholderBulletLabels: !!t.placeholder?.type
    });
    a.classList.add("pptxv-shape-text"), E0(a, t), n.appendChild(a);
  }
  return Vn(n, t, !t.textFrame || !Aa(t.textFrame)), n;
}
function E0(t, e) {
  t.style.position = "absolute";
  const n = e.geometry?.type === "custom" ? e.textBounds : void 0, r = n ?? T0(e), i = Math.max(1, e.transform.width - r.left - r.right), o = Math.max(1, e.transform.height - r.top - r.bottom);
  if (t.style.left = `${r.left}px`, t.style.right = "", t.style.width = `${i}px`, t.style.height = "auto", t.style.maxHeight = `${o}px`, t.style.bottom = "", t.style.transform = "", e.textFrame?.verticalAlign === "middle" || !n && e.placeholder?.type === "title") {
    const a = n ? r.top + o / 2 : e.transform.height / 2;
    t.style.top = `${Number(a.toFixed(3))}px`, t.style.transform = "translateY(-50%)";
    return;
  }
  if (e.textFrame?.verticalAlign === "bottom") {
    t.style.top = "", t.style.bottom = `${r.bottom}px`;
    return;
  }
  t.style.top = `${r.top}px`;
}
function T0(t) {
  if (F0(t))
    return Jt(t.transform.width, t.transform.height, 0, 0, 0, 0);
  const e = t.textBounds ?? (t.geometry?.type === "preset" ? Hl(t.shapeType, {
    width: t.transform.width,
    height: t.transform.height,
    adjustments: t.geometry.adjustments
  }) : void 0);
  if (e)
    return jo(t, zl(e));
  const n = t.transform.width, r = t.transform.height, i = Jt(n, r, 0.08, 0.08, 0.08, 0.08);
  let o;
  switch (t.shapeType) {
    case "ellipse":
      o = Jt(n, r, 0, 0, 0, 0);
      break;
    case "diamond":
      o = Jt(n, r, 0.18, 0.16, 0.18, 0.16);
      break;
    case "hexagon":
    case "octagon":
    case "decagon":
    case "dodecagon":
      o = Jt(n, r, 0.16, 0.12, 0.16, 0.12);
      break;
    case "pentagon":
      o = Jt(n, r, 0.14, 0.2, 0.14, 0.08);
      break;
    case "heptagon":
      o = Jt(n, r, 0.14, 0.14, 0.14, 0.12);
      break;
    case "triangle":
    case "rtTriangle":
      o = Jt(n, r, 0.16, 0.3, 0.16, 0.08);
      break;
    case "trapezoid":
    case "parallelogram":
      o = Jt(n, r, 0.18, 0.12, 0.18, 0.12);
      break;
    case "chevron":
      o = Jt(n, r, 0.12, 0.12, 0.2, 0.12);
      break;
    case "rightArrow":
    case "stripedRightArrow":
    case "notchedRightArrow":
    case "rightArrowCallout":
      o = Jt(n, r, 0.08, 0.16, 0.3, 0.16);
      break;
    case "leftArrow":
    case "leftArrowCallout":
      o = Jt(n, r, 0.3, 0.16, 0.08, 0.16);
      break;
    case "upArrow":
    case "upArrowCallout":
      o = Jt(n, r, 0.16, 0.28, 0.16, 0.1);
      break;
    case "downArrow":
      o = Jt(n, r, 0.16, 0.1, 0.16, 0.28);
      break;
    case "leftRightArrow":
    case "leftRightArrowCallout":
      o = Jt(n, r, 0.24, 0.16, 0.24, 0.16);
      break;
    case "upDownArrow":
      o = Jt(n, r, 0.16, 0.24, 0.16, 0.24);
      break;
    case "quadArrow":
    case "quadArrowCallout":
      o = Jt(n, r, 0.24, 0.24, 0.24, 0.24);
      break;
    case "bentArrow":
    case "bentUpArrow":
    case "uturnArrow":
    case "leftUpArrow":
    case "leftRightUpArrow":
      o = Jt(n, r, 0.18, 0.2, 0.18, 0.18);
      break;
    case "homePlate":
      o = Jt(n, r, 0.08, 0.12, 0.22, 0.12);
      break;
    case "plaque":
    case "cloud":
    case "smileyFace":
    case "bevel":
    case "can":
      o = Jt(n, r, 0.14, 0.14, 0.14, 0.14);
      break;
    case "pie":
    case "chord":
    case "donut":
      o = Jt(n, r, 0.18, 0.18, 0.18, 0.18);
      break;
    case "frame":
    case "halfFrame":
    case "corner":
    case "diagStripe":
    case "plus":
    case "noSmoking":
    case "arc":
    case "line":
      o = i;
      break;
    default:
      o = i;
      break;
  }
  return jo(t, o);
}
const L0 = /* @__PURE__ */ new Set([
  "rect",
  "roundRect",
  "ellipse",
  "snip1Rect",
  "snip2SameRect",
  "snip2DiagRect",
  "snipRoundRect",
  "round1Rect",
  "round2SameRect",
  "round2DiagRect"
]);
function F0(t) {
  return t.geometry?.type === "custom" ? !0 : L0.has(t.shapeType);
}
function jo(t, e) {
  const n = N0(t);
  if (n <= 0)
    return e;
  const r = Math.max(t.transform.width, 1), i = Math.max(t.transform.height, 1), o = Math.max((r - 1) / 2, 0), a = Math.max((i - 1) / 2, 0);
  return zl({
    left: Math.min(e.left + n, o),
    top: Math.min(e.top + n, a),
    right: Math.min(e.right + n, o),
    bottom: Math.min(e.bottom + n, a)
  });
}
function N0(t) {
  const e = Math.max(t.line?.width ?? 0, 0);
  return e <= 2 || t.shapeType === "line" ? 0 : Number(Math.min(Math.max((e - 2) * 0.45, 0), 8).toFixed(3));
}
function zl(t) {
  return {
    left: Number(Math.max(t.left, 0).toFixed(3)),
    top: Number(Math.max(t.top, 0).toFixed(3)),
    right: Number(Math.max(t.right, 0).toFixed(3)),
    bottom: Number(Math.max(t.bottom, 0).toFixed(3))
  };
}
function Jt(t, e, n, r, i, o) {
  return {
    left: Number((t * n).toFixed(3)),
    top: Number((e * r).toFixed(3)),
    right: Number((t * i).toFixed(3)),
    bottom: Number((e * o).toFixed(3))
  };
}
function R0(t, e, n) {
  const r = Je(e.transform, "pptxv-item pptxv-item--image", $r(e));
  Sa(r, e.fill, e.line, n), Jn(r, e.shadow);
  const i = document.createElement("img");
  return i.className = "pptxv-image", i.src = n.getUrl(t), i.alt = e.name ?? "slide-image", xa(r, i, e.crop, "contain"), i.draggable = !1, r.appendChild(i), Vn(r, e, !0), r;
}
function B0(t, e, n, r) {
  const i = Je(t.transform, "pptxv-item pptxv-item--ole"), o = t.name ?? t.programId ?? "";
  i.dataset.oleName = o;
  const a = document.createElement("span");
  a.className = "pptxv-ole-label", i.appendChild(a);
  const s = Yl(t.posterMediaId, o, e), l = t.attachmentId, c = n.thumbnail ? void 0 : n.openAttachment;
  if (s && (a.hidden = !0, s.className = "pptxv-image", t.opacity !== void 0 && (s.style.opacity = String(t.opacity)), xa(i, s, t.crop, "fill"), s.addEventListener("error", () => {
    s.remove(), a.hidden = !1;
  }, { once: !0 }), i.prepend(s)), c && l) {
    const d = document.createElement("button");
    d.type = "button", d.className = "pptxv-ole-open", d.id = `pptxv-${r}-${t.id}-attachment`, d.append(document.createElement("span")), d.addEventListener("click", () => c(l, d)), i.appendChild(d);
  }
  return Xl(i, n.translate ?? ((d) => d)), i;
}
function Xl(t, e) {
  const n = t.dataset.oleName || e("Embedded object"), r = t.querySelector(".pptxv-ole-label");
  r && (r.textContent = n);
  const i = t.querySelector(".pptxv-ole-open");
  if (i) {
    const o = e("Open attachment");
    i.setAttribute("aria-label", t.dataset.oleName ? `${o} · ${n}` : o), i.firstElementChild.textContent = o;
  } else
    t.querySelector("img")?.setAttribute("alt", n);
}
function I0(t, e) {
  const n = Je(
    t.transform,
    `pptxv-item pptxv-item--media pptxv-item--media-${t.mediaType}`,
    $r(t)
  );
  if (n.dataset.mediaType = t.mediaType, Sa(n, t.fill, t.line, e), Jn(n, t.shadow), t.mediaType === "video")
    n.appendChild(D0(t, e));
  else {
    n.style.width = "0px", n.style.height = "0px", n.style.overflow = "visible";
    const r = document.createElement("audio");
    r.className = "pptxv-media-player pptxv-media-player--audio", Gl(r, t.mediaId, e), r.style.position = "absolute", r.style.left = "0px", r.style.top = "0px", r.style.transform = "translate(-50%)", r.style.zIndex = "1", n.appendChild(r);
  }
  return n;
}
function D0(t, e) {
  const n = document.createElement("div");
  n.className = "pptxv-media-stage";
  const r = document.createElement("div");
  r.className = "pptxv-media-poster-frame", P0(r, t.transform);
  const i = Yl(t.posterMediaId, t.name ?? "video-poster", e);
  i && (i.className = "pptxv-media-poster pptxv-media-poster--video", $0(r, i, t.crop), r.appendChild(i), n.appendChild(r));
  const o = document.createElement("video");
  return o.className = "pptxv-media-player pptxv-media-player--video", Gl(o, t.mediaId, e, !0), o.playsInline = !0, o.setAttribute("playsinline", ""), j0(o, t.transform, t.crop), n.appendChild(o), n;
}
function Yl(t, e, n) {
  if (!t)
    return null;
  const r = n.getUrl(t);
  if (!r)
    return null;
  const i = document.createElement("img");
  return i.src = r, i.alt = "", i.draggable = !1, i;
}
function Gl(t, e, n, r = !0) {
  const i = n.getUrl(e);
  i && (t.src = i, t.setAttribute("src", i)), t.controls = r, r ? t.setAttribute("controls", "") : t.removeAttribute("controls"), t.preload = "metadata", t.setAttribute("preload", "metadata");
}
function xa(t, e, n, r) {
  if (n) {
    const i = Math.max(1 - n.left - n.right, 1e-4), o = Math.max(1 - n.top - n.bottom, 1e-4);
    t.style.overflow = "hidden", e.style.position = "absolute", e.style.width = _e(100 / i), e.style.height = _e(100 / o), e.style.maxWidth = "none", e.style.maxHeight = "none", e.style.left = _e(-n.left / i * 100), e.style.top = _e(-n.top / o * 100), e.style.objectFit = "fill";
    return;
  }
  e.style.width = "100%", e.style.height = "100%", e.style.objectFit = r;
}
function P0(t, e) {
  t.style.position = "absolute", t.style.left = "0px", t.style.top = "0px", t.style.width = `${Number(e.width.toFixed(3))}px`, t.style.height = `${Number(e.height.toFixed(3))}px`, t.style.overflow = "hidden";
}
function $0(t, e, n) {
  if (n) {
    xa(t, e, n, "fill");
    return;
  }
  e.style.width = "100%", e.style.height = "100%";
}
function j0(t, e, n) {
  if (t.style.position = "absolute", t.style.left = "0px", t.style.top = "0px", n) {
    const o = Math.max(1 - n.left - n.right, 1e-4), a = Math.max(1 - n.top - n.bottom, 1e-4);
    t.style.width = _e(100 / o), t.style.height = _e(100 / a), t.style.maxWidth = "none", t.style.maxHeight = "none", t.style.left = _e(-n.left / o * 100), t.style.top = _e(-n.top / a * 100);
    return;
  }
  const r = Math.max(1, Math.round(e.width)), i = Math.max(1, Math.round(e.height));
  t.width = r, t.height = i, t.setAttribute("width", String(r)), t.setAttribute("height", String(i));
}
function O0(t, e) {
  const n = Je(t.transform, "pptxv-item pptxv-item--table");
  Jn(n, t.shadow);
  const r = document.createElement("table");
  r.className = "pptxv-table", t.rightToLeft && (r.dir = "rtl"), t.autoFitRows && (n.style.height = "auto", r.style.height = "auto");
  const i = new Set(t.hiddenColumns ?? []), o = new Set(t.hiddenRows ?? []), a = Oo(t.columns, t.transform.width, i), s = t.autoFitRows ? t.rows : Oo(t.rows, t.transform.height, o), l = /* @__PURE__ */ new Map();
  for (const u of t.cells) {
    const h = l.get(u.row) ?? [];
    h.push(u), l.set(u.row, h);
  }
  const c = document.createElement("colgroup");
  for (let u = 0; u < t.columns.length; u += 1) {
    const h = a[u] ?? 1, f = document.createElement("col");
    i.has(u) ? (f.style.width = "0px", f.style.visibility = "collapse") : f.style.width = `${Math.max(h, 1)}px`, c.appendChild(f);
  }
  r.appendChild(c);
  const d = document.createElement("tbody");
  t.rightToLeft && (d.dir = "ltr");
  for (let u = 0; u < t.rows.length; u += 1) {
    const h = document.createElement("tr");
    o.has(u) ? (h.style.height = "0px", h.style.visibility = "collapse") : h.style.height = `${s[u] ?? 1}px`;
    const f = l.get(u)?.sort((v, y) => v.column - y.column) ?? [];
    for (const v of f)
      v.isMergedContinuation || h.appendChild(H0(v, e, t.autoFitRows));
    d.appendChild(h);
  }
  return r.appendChild(d), n.appendChild(r), Vn(n, t, !Mp(t)), n;
}
function Oo(t, e, n) {
  const r = t.map((a, s) => n.has(s) ? 0 : Math.max(a, 1)), i = r.reduce((a, s) => a + s, 0);
  if (!Number.isFinite(e) || e <= 0 || i <= 0)
    return r;
  const o = e / i;
  return r.map((a) => a * o);
}
function H0(t, e, n = !1) {
  const r = document.createElement("td");
  r.className = "pptxv-table-cell", r.rowSpan = t.rowSpan, r.colSpan = t.colSpan, r.style.position = "relative", r.style.overflow = "hidden";
  const i = Rc(r, t, e);
  return n ? (i.style.position = "relative", i.style.height = "auto") : (i.style.position = "absolute", i.style.inset = "0"), r;
}
const z0 = {
  column: "Column chart",
  bar: "Bar chart",
  pie: "Pie chart",
  doughnut: "Doughnut chart",
  line: "Line chart",
  area: "Area chart",
  combo: "Combination chart",
  scatter: "Scatter chart",
  bubble: "Bubble chart"
}, Ul = {
  eaVert: { writingMode: "vertical-rl", textOrientation: "mixed" },
  mongolianVert: { writingMode: "vertical-lr", textOrientation: "mixed" },
  wordArtVert: { writingMode: "vertical-lr", textOrientation: "upright" },
  wordArtVertRtl: { writingMode: "vertical-rl", textOrientation: "upright" }
}, va = 1.12;
let X0, Y0 = 0;
function G0(t, e) {
  const n = Je(t.transform, "pptxv-item pptxv-item--chart"), r = Math.max(t.transform.width, 1), i = Math.max(t.transform.height, 1), o = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  o.classList.add("pptxv-chart-svg"), o.setAttribute("viewBox", `0 0 ${r} ${i}`), o.setAttribute("width", String(r)), o.setAttribute("height", String(i)), o.setAttribute("role", "img"), o.setAttribute("aria-label", t.title ?? t.name ?? z0[t.chartType]), on(o, t.textStyle);
  const a = /* @__PURE__ */ new Map(), s = Dt("defs", {});
  t.series.forEach((ot, mt) => {
    if (!ot.fill) return;
    const V = ic(`pptx-chart-${++Y0}`, ot.fill, e, r, i);
    a.set(mt, V.paint), s.append(...V.defs);
  }), s.hasChildNodes() && o.appendChild(s);
  const l = t.chartType === "pie" || t.chartType === "doughnut", c = t.legendPosition ?? "right", d = t.titleStyle?.fontSize ?? t.textStyle?.fontSize ?? Math.max(12, i * 0.047), u = Wl(t.titleLines, d), h = u.reduce((ot, mt) => ot + mt * va, 0), f = i * 0.02, v = i * 0.6, y = i * 0.035, x = t.titleLayout?.rotation ?? 0, b = t.titleLayout?.position, w = t.titleLayout?.verticalText ? Ul[t.titleLayout.verticalText] : void 0, m = t.title && (x || b || w) ? Vl(
    t.title,
    t.titleLines,
    { ...t.textStyle, ...t.titleStyle },
    d,
    h,
    x,
    w
  ) : void 0, A = c === "bottom" ? i * 0.15 : 0, k = c === "top" ? i * 0.13 : 0, E = t.titleLayout?.overlay ? i - f * 2 : v - f - k - y, T = w && m && !b ? Math.min(
    1,
    r * 0.96 / Math.max(1, m.width),
    E / Math.max(1, m.height)
  ) : 1, L = t.title && !t.titleLayout?.overlay ? Math.max(i * 0.13, f + (m?.height ?? h) * T) : i * 0.04, P = { ...t.textStyle, ...t.legendStyle }, R = P.fontSize ?? Math.max(9, i * 0.036), B = c === "left" || c === "right";
  let W = B ? r * 0.2 : 0;
  if (B && (P.scriptFonts?.eastAsia || P.scriptFonts?.complex)) {
    const V = (l ? t.categories.slice(0, t.series[0]?.values.length ?? 0) : t.series.map((vt) => vt.name)).reduce(
      (vt, pt) => Math.max(vt, On(pt, R, P)),
      0
    ) + Math.max(8, R * 0.9) * 1.35 + r * 0.025;
    W = Math.max(W, Math.min(r * 0.42, V));
  }
  const H = t.secondaryValueAxis && !t.secondaryValueAxis.hidden ? r * 0.13 : 0, q = { ...t.textStyle, ...t.categoryAxis?.textStyle }, Q = t.chartType === "bar" && !t.categoryAxis?.hidden ? Math.min(r * 0.4, t.categories.reduce((ot, mt) => Math.max(ot, On(
    mt,
    q.fontSize ?? Math.max(10, i * 0.042),
    q
  )), 0) + 20) : 0, lt = Math.max(Q, r * (l ? 0.04 : 0.125)) + (c === "left" ? W : 0), st = r - r * (l ? 0.04 : 0.068) - H - (c === "right" ? W : 0), J = Math.min(v, Math.max(i * 0.08, L + k + y)), et = i - i * 0.08 - A, ft = { width: r, height: i, plotLeft: lt, plotRight: st, plotTop: J, plotBottom: et, rightAxisWidth: H, legendSideWidth: W };
  if (l ? U0(o, t, ft) : t.chartType === "scatter" || t.chartType === "bubble" ? W0(o, t, ft) : Z0(o, t, ft, a), lp(o, t, ft, a), t.title) {
    const ot = Dt("g", {});
    if (ot.classList.add("pptxv-chart-title"), on(ot, t.titleStyle), m) {
      const mt = Er(b?.x, r / 2, r, m.width * T), V = m.height * T, vt = Er(b?.y, f + V / 2, i, V);
      ot.setAttribute("transform", `translate(${mt} ${vt}) rotate(${x}) scale(${T})`), Pi(ot, t.title, t.titleLines, u, d, 0, -h / 2, w);
    } else
      Pi(ot, t.title, t.titleLines, u, d, r / 2, f);
    o.appendChild(ot);
  }
  return n.appendChild(o), Vn(n, t, !0), n;
}
function Wl(t, e) {
  return t?.length ? t.map(
    (n) => n.reduce((r, i) => Math.max(r, i.fontSize ?? e), n.length ? 0 : e)
  ) : [e];
}
function Vl(t, e, n, r, i, o, a) {
  const s = (e?.length ? e : [[{ text: t }]]).reduce(
    (f, v) => Math.max(f, v.reduce((y, x) => {
      const b = { ...n, ...x };
      if (a?.textOrientation === "upright") {
        const w = typeof Intl.Segmenter == "function" ? (X0 ??= new Intl.Segmenter(void 0, { granularity: "grapheme" })).segment(x.text) : x.text.replace(/[\p{Mark}\p{Format}]/gu, "");
        let m = 0;
        for (const A of w) m++;
        return y + m * (b.fontSize ?? r);
      }
      return y + Pn(x.text, b.fontSize ?? r, b.fontFamily, b.bold, b.italic);
    }, 0)),
    0
  ), l = a ? i : s, c = a ? s * 1.18 : i, d = o * Math.PI / 180, u = Math.abs(Math.cos(d)), h = Math.abs(Math.sin(d));
  return { width: l * u + c * h, height: l * h + c * u };
}
function Er(t, e, n, r) {
  return t ? t.value * n + (t.mode === "edge" ? r / 2 : e) : e;
}
function Pi(t, e, n, r, i, o, a, s) {
  const l = s?.writingMode === "vertical-rl" ? -1 : 1;
  (n?.length ? n : [[{ text: e }]]).forEach((c, d) => {
    const u = a + r[d] / 2, h = Dt("text", {
      x: s ? l * u : o,
      y: s ? o : u,
      "text-anchor": "middle",
      "dominant-baseline": s ? "central" : "middle",
      "font-size": i
    });
    s && (h.style.writingMode = s.writingMode, h.style.textOrientation = s.textOrientation), h.setAttributeNS("http://www.w3.org/XML/1998/namespace", "xml:space", "preserve");
    for (const f of c) {
      const v = Dt("tspan", {});
      on(v, f, s ? f.text : void 0), v.textContent = f.text, h.appendChild(v);
    }
    t.appendChild(h), a += r[d] * va;
  });
}
function U0(t, e, n) {
  const r = (n.plotLeft + n.plotRight) / 2, i = (n.plotTop + n.plotBottom) / 2, o = Math.max(0.5, Math.min(n.plotRight - n.plotLeft, n.plotBottom - n.plotTop) / 2), a = e.chartType === "doughnut" ? o * (e.holeSize ?? 50) / 100 : 0, s = e.chartType === "pie" ? e.series.slice(0, 1) : e.series, l = (o - a) / Math.max(1, s.length), c = ((e.firstSliceAngle ?? 0) - 90) * Math.PI / 180, d = (h, f) => `${r + h * Math.cos(f)} ${i + h * Math.sin(f)}`, u = (h, f, v, y) => {
    const x = v > 0 ? 1 : 0;
    return y ? `A ${h} ${h} 0 0 ${x} ${d(h, f + v / 2)} A ${h} ${h} 0 0 ${x} ${d(h, f)}` : `A ${h} ${h} 0 ${Math.abs(v) > Math.PI ? 1 : 0} ${x} ${d(h, f + v)}`;
  };
  s.forEach((h, f) => {
    const v = h.values.map((A) => A != null && Number.isFinite(A) ? Math.abs(A) : 0), y = v.reduce((A, k) => Math.max(A, k), 0);
    if (y === 0) return;
    const x = v.reduce((A, k) => A + k / y, 0), b = a + l * f, w = b + l;
    let m = c;
    v.forEach((A, k) => {
      const E = A / y / x;
      if (E === 0) return;
      const T = E * Math.PI * 2, L = m + T, P = E === 1, R = `M ${d(w, m)} ${u(w, m, T, P)}`, B = b > 0 ? P ? `${R} Z M ${d(b, m)} ${u(b, m, -T, !0)} Z` : `${R} L ${d(b, L)} ${u(b, L, -T, !1)} Z` : P ? `${R} Z` : `${R} L ${r} ${i} Z`, W = h.pointStyles?.[k] ?? h, H = Dt("path", {
        d: B,
        fill: qt(W.color, W.alpha),
        "fill-rule": "evenodd",
        "data-series-index": f,
        "data-category-index": k
      });
      H.classList.add("pptxv-chart-slice"), H.setAttribute("data-value", String(h.values[k])), H.setAttribute("data-percentage", String(E * 100));
      const q = Dt("title", {});
      q.textContent = `${e.categories[k] || k + 1}: ${h.values[k]}`, H.appendChild(q), t.appendChild(H), m = L;
    });
  });
}
function Tr(t, e) {
  return t.xValues === void 0 ? e + 1 : t.xValues[e] ?? null;
}
function Jl(t) {
  return Math.max(t.values.length, t.xValues?.length ?? 0);
}
function Zl(t, e, n) {
  const r = t.bubbleSizes?.[e];
  return r && (r > 0 || n) ? r : null;
}
function W0(t, e, n) {
  const r = { min: 1 / 0, max: -1 / 0 }, i = { min: 1 / 0, max: -1 / 0 }, o = e.chartType === "bubble", a = e.bubble?.showNegative ?? !1;
  let s = 0;
  for (const L of e.series) {
    const P = o ? L.bubbleSizes?.length ?? 0 : Jl(L);
    for (let R = 0; R < P; R++) {
      const B = Tr(L, R), W = L.values[R] ?? (e.displayBlanksAs === "zero" ? 0 : null);
      if (!(B == null || W == null) && !(e.xValueAxis?.logBase && B <= 0 || e.valueAxis?.logBase && W <= 0)) {
        if (o) {
          const H = Zl(L, R, a);
          if (H == null) continue;
          s = Math.max(s, Math.abs(H));
        }
        r.min = Math.min(r.min, B), r.max = Math.max(r.max, B), i.min = Math.min(i.min, W), i.max = Math.max(i.max, W);
      }
    }
  }
  const l = s > 0 ? (e.bubble?.scale ?? 100) / 800 : 0, c = (L, P) => {
    const R = {
      style: { ...P, textStyle: { ...e.textStyle, ...P?.textStyle } },
      secondary: !1,
      fractional: !0,
      percent: !1
    };
    if (l > 0 && (L = V0(L, P, l)), P?.logBase) return { ...R, ...ip(P, L, P.logBase) };
    if (Number.isFinite(L.min) || (L = { min: 0, max: 1 }), L.min === L.max) {
      const B = Math.max(Math.abs(L.min) * 0.1, 1);
      L = { min: L.min - B, max: L.max + B };
    }
    return { ...R, ...rc(P, L, !0, !1, !1) };
  }, d = c(r, e.xValueAxis), u = c(i, e.valueAxis);
  if (!u.style?.hidden && u.style?.tickLabelPosition === "high") {
    const L = u.style?.textStyle ?? {}, P = L.fontSize ?? Math.max(9, n.height * 0.036), B = ba(u).map((H) => wa(H, u)).reduce((H, q) => Math.max(H, On(q, P, L)), 0), W = Math.min(n.width * 0.25, B + 10);
    n.plotRight -= W, n.rightAxisWidth += W;
  }
  const h = ql(e, n, u, void 0, 0, d), { plotLeft: f, plotRight: v, plotTop: y, plotBottom: x } = n, b = (L, P, R) => {
    const B = L.logBase ? Math.log : (q) => q, W = B(L.min), H = B(L.max) - W;
    return { ...L, position: (q) => {
      const Q = (B(q) - W) / H;
      return P + (R - P) * (L.style?.reversed ? 1 - Q : Q);
    } };
  }, w = b(d, f, v), m = b(u, x, y), A = (L) => {
    const P = L.style?.crossesAt;
    return L.position(P === "min" ? L.min : P === "max" ? L.max : Math.max(L.min, Math.min(L.max, P ?? 0)));
  }, k = A(m), E = A(w);
  if (In(t, n, w, !0, { name: "x", crossing: k }), In(t, n, m, !1, { name: "y", crossing: E }), o)
    J0(t, e, n, w, m, s, l);
  else {
    const L = { series: e.series };
    ec(t, e, L, n, 0, (P, R) => {
      const B = Tr(R, P);
      return B == null ? null : w.position(B);
    }, m.position);
  }
  w.style?.hidden || T("x", f, k, v, k, w.style?.line), m.style?.hidden || T("y", E, y, E, x, m.style?.line), Kl(t, n, h);
  function T(L, P, R, B, W, H) {
    const q = Dt("line", { x1: P, y1: R, x2: B, y2: W, "data-axis": L });
    q.classList.add("pptxv-chart-axis", "pptxv-chart-axis-line"), ve(q, H), t.appendChild(q);
  }
}
function V0(t, e, n) {
  const r = e?.logBase, i = e?.min !== void 0 && (!r || e.min > 0) ? e.min : void 0, o = e?.max !== void 0 && (!r || e.max > 0) ? e.max : void 0;
  if (i !== void 0 && o !== void 0) return t;
  const a = r ? Math.log : (h) => h, s = a(i ?? t.min), l = a(o ?? t.max), c = l > s ? l - s : r ? Math.log(r) : Math.max(1, Math.abs(s) * 0.2), d = i === void 0 && o === void 0 ? 2 : 1, u = c * n / (1 - n * d);
  return r ? { min: Math.max(Number.MIN_VALUE, Math.exp(s - u)), max: Math.min(Number.MAX_VALUE, Math.exp(l + u)) } : { min: s - u, max: l + u };
}
function J0(t, e, n, r, i, o, a) {
  if (a <= 0) return;
  const s = jr(n), l = Math.min(n.plotRight - n.plotLeft, n.plotBottom - n.plotTop) * a, c = e.bubble?.sizeRepresents === "width", d = e.bubble?.showNegative ?? !1;
  e.series.forEach((u, h) => {
    u.bubbleSizes?.forEach((f, v) => {
      const y = Zl(u, v, d), x = Tr(u, v), b = u.values[v] ?? (e.displayBlanksAs === "zero" ? 0 : null);
      if (y == null || x == null || b == null) return;
      const w = r.position(x), m = i.position(b);
      if (!Number.isFinite(w) || !Number.isFinite(m)) return;
      const A = Math.abs(y) / o, k = l * (c ? A : Math.sqrt(A)), E = u.pointStyles?.[v], T = Dt("circle", {
        cx: w,
        cy: m,
        r: k,
        fill: qt(E?.color ?? u.color, E ? E.alpha : u.alpha),
        "data-series-index": h,
        "data-category-index": v,
        "data-x-value": x,
        "data-value": b,
        "data-size-value": y
      });
      T.classList.add("pptxv-chart-bubble"), ve(T, E?.line === void 0 ? u.line : E.line);
      const L = Dt("title", {});
      L.textContent = `${u.name}: (${x}, ${b}), ${y}`, T.appendChild(L), s.appendChild(T);
    });
  }), t.appendChild(s);
}
function Z0(t, e, n, r) {
  const i = e.chartType === "bar", o = e.series.reduce((V, vt) => Math.max(V, vt.values.length), Math.max(e.categories.length, 1)), a = e.plotGroups?.length ? e.plotGroups.map((V) => ({ ...V, series: V.seriesIndices.map((vt) => e.series[vt]) })) : [{
    chartType: e.chartType === "line" || e.chartType === "area" ? e.chartType : i ? "bar" : "column",
    grouping: e.grouping,
    series: e.series,
    gapWidth: e.gapWidth
  }], s = a.some((V) => V.chartType === "area"), l = a.some((V) => V.chartType === "column"), c = e.categoryAxis?.date, d = c && ro(c), u = s || e.chartType === "line" || e.chartType === "combo", h = u ? 1 : 100, f = a.map((V) => {
    const vt = V.dateAxis ? ro(V.dateAxis) : V.dateAxis === null ? void 0 : d, pt = V.chartType === "area" && e.displayBlanksAs === "span";
    (vt || pt) && (V = { ...V, series: V.series.map((_t) => {
      let Ft = vt ? _t.values.map((I, $) => vt.serials[$] == null ? null : I) : _t.values;
      return pt && (Ft = tp(Ft, vt)), { ..._t, values: Ft };
    }) });
    const bt = (V.chartType === "line" || V.chartType === "area") && V.grouping !== "clustered" ? Q0(V, o) : void 0;
    return { plot: V, dates: vt, stack: bt, range: bt ?? K0(V, o, h) };
  }), v = (V, vt) => {
    const pt = f.filter(({ plot: I }) => !!I.secondaryAxis === V), bt = pt.reduce(({ min: I, max: $ }, j) => ({
      min: Math.min(I, j.range.min),
      max: Math.max($, j.range.max)
    }), { min: 0, max: 0 }), _t = pt.length > 0 && pt.every(({ plot: I }) => I.grouping === "percentStacked");
    return { ...rc(vt, bt, u, _t), style: { ...vt, textStyle: { ...e.textStyle, ...vt?.textStyle } }, secondary: V, fractional: u, percent: _t };
  }, y = v(!1, e.valueAxis), x = e.secondaryValueAxis ? v(!0, e.secondaryValueAxis) : void 0, b = ql(e, n, y, x, o), { height: w, plotLeft: m, plotRight: A, plotTop: k, plotBottom: E } = n, T = Math.max(A - m, 1), L = Math.max(E - k, 1), P = (V) => ({ ...V, position: (pt) => {
    const bt = (pt - V.min) / (V.max - V.min), _t = V.style?.reversed ? 1 - bt : bt;
    return i ? m + _t * T : E - _t * L;
  } }), R = P(y), B = x ? P(x) : void 0;
  In(t, n, R, i), B && In(t, n, B, i);
  const W = c?.crossesAt, H = R.position(W === "min" ? R.min : W === "max" ? R.max : Math.min(R.max, Math.max(R.min, W ?? 0))), q = (V) => s && o > 1 && (V.style?.crossBetween ? V.style.crossBetween === "midCat" : !l), Q = q(R), lt = (V) => (i ? L : T) / (o - Number(V)), st = (V, vt = e.categoryAxis?.reversed, pt = Q) => {
    const _t = ((vt ? o - V - 1 : V) + (pt ? 0 : 0.5)) * lt(pt);
    return i ? E - _t : m + _t;
  }, J = (V, vt = e.categoryAxis?.reversed) => (pt) => {
    const bt = (pt - V.min) / (V.max - V.min), _t = vt ? 1 - bt : bt;
    return i ? E - _t * L : m + _t * T;
  }, et = d ? Dt("g", {}) : void 0;
  if (c && d) {
    const V = d.domain(R.style?.crossBetween === "between"), vt = J(V);
    In(t, n, {
      ...V,
      position: vt,
      style: { ...c, textStyle: { ...e.textStyle, ...c.textStyle } },
      majorUnit: 1,
      secondary: !1,
      fractional: !1,
      percent: !1
    }, !i, {
      name: "category",
      crossing: H,
      annotations: et,
      dates: { major: d.majorTicks, minor: d.minorTicks, format: (pt) => Ji(pt, c) }
    });
  }
  for (const { plot: V, stack: vt, dates: pt } of f) {
    const bt = V.secondaryAxis && B ? B : R, _t = q(bt), Ft = pt && J(pt.domain(bt.style?.crossBetween === "between"), V.reversedCategories), I = ($) => {
      if (!Ft || !pt) return st($, V.reversedCategories, _t);
      const j = pt.serials[$];
      return j == null ? null : Ft(j);
    };
    if (V.chartType === "line")
      ec(t, e, V, n, o, I, bt.position, vt?.values, pt);
    else if (V.chartType === "area")
      ep(t, e, V, n, o, I, bt, r, vt?.values, pt?.indices);
    else {
      const $ = _t || pt ? jr(n) : t;
      q0($, e, V, o, (j) => {
        const ut = I(j);
        if (ut == null) return null;
        const O = pt?.serials[j], wt = Ft && pt && O != null ? Math.abs(Ft(O + pt.bandwidth(O)) - ut) : lt(_t);
        return { start: ut - wt / 2, width: wt };
      }, bt, h), $ !== t && t.appendChild($);
    }
  }
  const ft = Dt("line", i ? { x1: m, y1: E, x2: A, y2: E } : { x1: m, y1: H, x2: A, y2: H });
  ft.classList.add("pptxv-chart-axis"), ve(ft, i ? R.style?.line : e.categoryAxis?.line), (i ? R.style?.hidden : e.categoryAxis?.hidden) || t.appendChild(ft);
  const ot = Dt("line", { x1: i ? H : m, y1: k, x2: i ? H : m, y2: E });
  if (ot.classList.add("pptxv-chart-axis"), ve(ot, i ? e.categoryAxis?.line : R.style?.line), (i ? e.categoryAxis?.hidden : R.style?.hidden) || t.appendChild(ot), B && !B.style?.hidden) {
    const V = Dt("line", { x1: A, y1: k, x2: A, y2: E });
    V.classList.add("pptxv-chart-axis"), ve(V, B.style?.line), t.appendChild(V);
  }
  et?.hasChildNodes() && t.appendChild(et);
  const mt = { ...e.textStyle, ...e.categoryAxis?.textStyle };
  for (let V = 0; !d && !e.categoryAxis?.hidden && V < o; V += 1) {
    const vt = st(V), pt = Dt("line", i ? { x1: H - 2, y1: vt, x2: H, y2: vt } : { x1: vt, y1: H, x2: vt, y2: H + 2 });
    pt.classList.add("pptxv-chart-axis"), ve(pt, e.categoryAxis?.line), t.appendChild(pt);
    const bt = Dt("text", {
      x: i ? m - 10 : vt,
      y: i ? vt : E + w * 0.057,
      "text-anchor": i ? "end" : "middle",
      "dominant-baseline": "middle"
    });
    bt.classList.add("pptxv-chart-category-label"), bt.setAttribute("font-size", String(e.categoryAxis?.textStyle?.fontSize ?? e.textStyle?.fontSize ?? Math.max(10, w * 0.042))), Or(bt, e.categories[V] ?? String(V + 1), mt), t.appendChild(bt);
  }
  Kl(t, n, b);
}
const ur = 4;
function ql(t, e, n, r, i, o) {
  const { width: a, height: s, plotLeft: l } = e, c = t.chartType === "bar", u = [
    { axis: o ? "x" : "category", side: c ? "left" : "bottom", axisStyle: o?.style ?? t.categoryAxis, scale: o },
    { axis: o ? "y" : "primary", side: c ? "bottom" : "left", axisStyle: n.style, scale: n },
    { axis: "secondary", side: "right", axisStyle: r?.style, scale: r }
  ].flatMap(({ axis: y, side: x, axisStyle: b, scale: w }) => {
    const m = b?.title;
    if (!m?.text || b?.hidden) return [];
    const A = m.textStyle?.fontSize ?? t.textStyle?.fontSize ?? Math.max(10, s * 0.045), k = Wl(m.lines, A), E = { ...t.textStyle, ...m.textStyle }, T = k.reduce((mt, V) => mt + V * va, 0), L = m.verticalText ? Ul[m.verticalText] : void 0, P = m.rotation ?? (L || x === "bottom" ? 0 : -90), { width: R, height: B } = Vl(m.text, m.lines, E, A, T, P, L), W = { ...t.textStyle, ...b?.textStyle }, H = W.fontSize ?? (w ? Math.max(9, s * 0.036) : Math.max(10, s * 0.042)), q = y === "category" && t.categories.length < i ? On(String(i), H, W) : 0, Q = x === "bottom" ? s * 0.057 + H + 2 : 12 + (w ? ba(w).map((mt) => wa(mt, w)) : t.categories).reduce((mt, V) => Math.max(mt, On(V, H, W)), q), lt = (t.legendPosition ?? "right") === "right" ? 0.04 : 0.068, st = x === "bottom" ? s * 0.08 : x === "right" ? a * lt + e.rightAxisWidth : l - (t.legendPosition === "left" ? e.legendSideWidth : 0), J = x === "bottom" ? B : R, et = x === "bottom" ? R : B, ft = Math.max(0, Q - st), ot = m.overlay ? 0 : J + ur * 2 + ft;
    return [{ axis: y, side: x, title: m, fontSize: A, sizes: k, blockSize: T, rotation: P, flow: L, thickness: J, length: et, tickGap: Q, extraTicks: ft, reserve: ot }];
  }), h = (y) => {
    const x = u.reduce((w, m) => w + (m.side === "bottom" === y ? m.reserve : 0), 0), b = y ? e.plotBottom - e.plotTop : e.plotRight - e.plotLeft;
    return x ? Math.min(1, Math.max(0, b - (y ? s : a) * 0.16) / x) : 1;
  }, f = h(!0), v = h(!1);
  return u.map((y) => {
    const x = y.reserve * (y.side === "bottom" ? f : v);
    return y.side === "left" && (e.plotLeft += x), y.side === "right" && (e.plotRight -= x, e.rightAxisWidth += x), y.side === "bottom" && (e.plotBottom -= x), { ...y, reserved: x };
  });
}
function Kl(t, e, n) {
  const { width: r, height: i, plotLeft: o, plotRight: a, plotTop: s, plotBottom: l } = e;
  if (n.length) {
    const c = Dt("desc", {});
    c.textContent = n.map(({ title: d }) => d.text).join(". "), t.prepend(c);
  }
  for (const { axis: c, side: d, title: u, fontSize: h, sizes: f, rotation: v, flow: y, thickness: x, length: b, blockSize: w, tickGap: m, extraTicks: A, reserved: k } of n) {
    const E = d === "bottom", T = u.overlay === !0, L = a - o, P = l - s, R = T ? E ? P : L : k - A, B = E ? L : P, W = Math.min(
      1,
      Math.max(0, R - ur * 2) / Math.max(1, x),
      Math.max(0, B - ur * 2) / Math.max(1, b)
    ) || (u.position ? 1 : 0);
    if (!W) continue;
    const H = ur + x * W / 2, q = E ? (o + a) / 2 : d === "left" ? o + (T ? H : -m - H) : a + (T ? -H : m + H), Q = E ? l + (T ? -H : m + H) : (s + l) / 2, lt = Er(u.position?.x, q, r, (E ? b : x) * W), st = Er(u.position?.y, Q, i, (E ? x : b) * W), J = Dt("g", {
      transform: `translate(${lt} ${st}) rotate(${v}) scale(${W})`,
      "data-axis": c,
      "data-side": d,
      "data-overlay": String(T)
    });
    J.classList.add("pptxv-chart-axis-title"), on(J, u.textStyle), Pi(J, u.text, u.lines, f, h, 0, -w / 2, y), t.appendChild(J);
  }
}
function Ql(t, e, n) {
  const r = Math.log(e), i = Math.log(t.min) / r, o = Math.log(t.max) / r, a = 1e-10, s = n ? Math.floor(i + a) : Math.ceil(i - a), l = Math.floor(o + a), c = n ? Math.ceil(e) - 2 : 1, d = (l - s + 1) * c, u = Math.max(1, Math.ceil(d / 101)), h = [];
  for (let f = 0; f < d; f += u) {
    const v = s + Math.floor(f / c), y = n ? 2 + f % c : 1, x = v + Math.log(y) / r;
    if (x < i - a || x > o + a) continue;
    const b = n ? Math.exp(x * r) : e ** v;
    Number.isFinite(b) && b > 0 && h.push(b);
  }
  return h;
}
function ba(t) {
  if (t.logBase) return Ql(t, t.logBase, !1);
  const e = [], n = Math.max(1, Math.ceil((t.max - t.min) / t.majorUnit / 100)), r = Number.isFinite(n) ? n * t.majorUnit : t.majorUnit;
  for (let i = 0; i <= 100; i += 1) {
    const o = t.min + i * r;
    if (o > t.max + t.majorUnit * 1e-6) break;
    e.push(Math.abs(o) < t.majorUnit / 1e3 ? 0 : o);
  }
  return e;
}
function In(t, e, n, r, i) {
  const { height: o, plotLeft: a, plotRight: s, plotTop: l, plotBottom: c } = e, d = n.secondary ? s : a, u = n.secondary ? 1 : -1, h = i?.crossing ?? (r ? c : d), f = r ? 1 : u, v = i ? n.style?.tickLabelPosition ?? (i.dates ? "low" : void 0) : void 0, y = v === "high", x = y ? r ? l : s : v === "low" ? r ? c : a : h, b = y ? -f : f;
  if (i?.dates)
    for (const m of i.dates.minor) w(m, !0);
  else if (i && n.logBase && (n.style?.showMinorGridlines || n.style?.minorTickMark && n.style.minorTickMark !== "none"))
    for (const m of Ql(n, n.logBase, !0)) w(m, !0);
  for (const m of i?.dates?.major ?? ba(n)) w(m, !1);
  function w(m, A) {
    const k = n.position(m);
    if (i ? A ? n.style?.showMinorGridlines : n.style?.showMajorGridlines : m !== 0 && (n.style?.showMajorGridlines || !n.secondary && !n.style?.hidden)) {
      const L = Dt("line", r ? { x1: k, y1: l, x2: k, y2: c } : { x1: a, y1: k, x2: s, y2: k });
      L.classList.add("pptxv-chart-gridline"), i && L.setAttribute("data-axis", i.name), A && L.classList.add("pptxv-chart-gridline--minor"), i && L.setAttribute("data-value", String(Number(m.toPrecision(12)))), ve(L, A ? n.style?.minorGridline : n.style?.majorGridline), t.appendChild(L);
    }
    if (n.style?.hidden) return;
    const E = i ? (A ? n.style?.minorTickMark : n.style?.majorTickMark) ?? "none" : "out";
    if (E !== "none") {
      const L = (A ? 2 : 4) * f, P = h - (E === "in" || E === "cross" ? L : 0), R = h + (E === "out" || E === "cross" ? L : 0), B = Dt("line", r ? { x1: k, y1: P, x2: k, y2: R } : { x1: P, y1: k, x2: R, y2: k });
      B.classList.add("pptxv-chart-axis"), A && B.classList.add("pptxv-chart-axis--minor"), ve(B, n.style?.line), (i?.annotations ?? t).appendChild(B);
    }
    if (A || v === "none") return;
    const T = Dt("text", {
      x: r ? k : x + 10 * b,
      y: r ? x + o * 0.057 * b : k,
      "text-anchor": r ? "middle" : b > 0 ? "start" : "end",
      "dominant-baseline": "middle",
      "data-axis": i?.name ?? (n.secondary ? "secondary" : "primary")
    });
    i?.dates ? (T.classList.add("pptxv-chart-category-label"), T.setAttribute("data-date-serial", String(m))) : T.classList.add("pptxv-chart-axis-label"), T.setAttribute("font-size", String(n.style?.textStyle?.fontSize ?? Math.max(9, o * 0.036))), Or(T, i?.dates?.format(m) ?? wa(m, n), n.style?.textStyle), (i?.annotations ?? t).appendChild(T);
  }
}
function q0(t, e, n, r, i, o, a) {
  const s = n.chartType === "bar", l = n.grouping === "clustered", c = n.gapWidth == null ? l ? 0.74 : 0.5 : 100 / (100 + Math.max(0, n.gapWidth)), d = (u) => o.position(e.chartType === "combo" ? Math.min(o.max, Math.max(o.min, u)) : u);
  tc(n, r, a, (u, h, f, v, y, x) => {
    const b = i(h);
    if (!b) return;
    const w = b.width * c, m = l ? w / Math.max(n.series.length, 1) : w, A = d(l ? Math.min(o.max, Math.max(o.min, 0)) : y), k = d(x), E = b.start + (b.width - w) / 2 + (l ? u * m : 0), T = Dt("rect", s ? {
      x: Math.min(A, k),
      y: E,
      width: Math.abs(A - k),
      height: Math.max(m, 0.5)
    } : {
      x: E,
      y: Math.min(A, k),
      width: Math.max(m, 0.5),
      height: Math.abs(A - k)
    }), L = n.seriesIndices?.[u] ?? u;
    sp(T, e, L, h, v), t.appendChild(T), rp(t, e, L, h, f, A, k, E + m / 2, s);
  });
}
function tc(t, e, n, r) {
  const i = t.grouping === "clustered", o = i ? [] : Array(e).fill(0), a = i ? [] : Array(e).fill(0);
  t.series.forEach((s, l) => {
    s.values.forEach((c, d) => {
      if (c == null) return;
      const u = op(c, t, d, n), h = u >= 0 ? o : a, f = i ? 0 : h[d], v = f + u;
      i || (h[d] = v), r(l, d, c, u, f, v);
    });
  });
}
function K0(t, e, n) {
  let r = 0, i = 0;
  return t.grouping === "percentStacked" ? { min: t.series.some((a) => a.values.some((s) => s != null && s < 0)) ? -n : 0, max: n } : (tc(t, e, n, (o, a, s, l, c, d) => {
    r = Math.min(r, d), i = Math.max(i, d);
  }), { min: r, max: i });
}
function Q0(t, e) {
  const n = t.grouping === "percentStacked", r = n && t.chartType === "area", i = t.series.map(() => Array(e));
  let o = 0, a = 0;
  for (let s = 0; s < e; s++) {
    let l = 1, c = 1;
    n && (l = t.series.reduce((u, h) => Math.max(u, Math.abs(h.values[s] ?? 0)), 0) || 1, c = t.series.reduce((u, h) => u + Math.abs((h.values[s] ?? 0) / l), 0) || 1);
    let d = 0;
    for (let u = 0; u < t.series.length; u++) {
      const h = t.series[u].values[s] ?? 0;
      d += (r ? Math.abs(h) : h) / l / c, i[u][s] = d, Number.isFinite(d) && (o = Math.min(o, d), a = Math.max(a, d));
    }
  }
  return n ? { values: i, min: o < 0 ? -1 : 0, max: 1 } : { values: i, min: o, max: a };
}
function jr({ plotLeft: t, plotRight: e, plotTop: n, plotBottom: r }) {
  const i = e - t, o = r - n;
  return Dt("svg", {
    x: t,
    y: n,
    width: i,
    height: o,
    overflow: "hidden",
    viewBox: `${t} ${n} ${i} ${o}`
  });
}
function tp(t, e) {
  let n, r = -1;
  const i = (a) => e?.indices[a] ?? a, o = e?.indices.length ?? t.length;
  for (let a = 0; a < o; a++) {
    const s = i(a), l = t[s];
    if (l != null) {
      if (r >= 0 && a > r + 1) {
        n ??= [...t];
        const c = t[i(r)], d = e?.serials[i(r)] ?? r, u = e?.serials[s] ?? a;
        for (let h = r + 1; h < a; h++) {
          const f = i(h), v = e?.serials[f] ?? h, y = u === d ? (h - r) / (a - r) : (v - d) / (u - d);
          n[f] = c * (1 - y) + l * y;
        }
      }
      r = a;
    }
  }
  return n ?? t;
}
function ep(t, e, n, r, i, o, a, s, l, c) {
  const d = jr(r), u = Math.min(a.max, Math.max(a.min, 0)), h = n.grouping !== "clustered" || e.displayBlanksAs === "zero";
  n.series.forEach((f, v) => {
    const y = n.seriesIndices?.[v] ?? v, x = [], b = [], w = [], m = () => {
      b.length > 1 && x.push(`M ${b.join(" L ")} L ${w.reverse().join(" L ")} Z`), b.length = 0, w.length = 0;
    }, A = c?.length ?? (l ? i : f.values.length);
    for (let E = 0; E < A; E++) {
      const T = c?.[E] ?? E, L = f.values[T] ?? (h ? 0 : null);
      if (L == null) {
        m();
        continue;
      }
      const P = o(T), R = a.position(l?.[v][T] ?? L), B = a.position(l?.[v - 1]?.[T] ?? u);
      if (P == null || !Number.isFinite(R) || !Number.isFinite(B)) {
        m();
        continue;
      }
      b.push(`${P} ${R}`), w.push(`${P} ${B}`);
    }
    if (m(), !x.length) return;
    const k = Dt("path", {
      d: x.join(" "),
      "fill-rule": "evenodd",
      fill: s.get(y) ?? qt(f.color, f.alpha),
      "data-series-index": y
    });
    k.classList.add("pptxv-chart-area"), ve(k, f.line), d.appendChild(k);
  }), t.appendChild(d);
}
function ec(t, e, n, r, i, o, a, s, l) {
  const c = e.chartType === "scatter", d = l?.indices, u = jr(r);
  n.series.forEach((h, f) => {
    const v = n.seriesIndices?.[f] ?? f, y = [], x = [], b = [], w = () => {
      np(y, x, h.smooth === !0, c || d !== void 0), x.length = 0;
    }, m = d?.length ?? (c ? Jl(h) : i);
    for (let A = 0; A < m; A += 1) {
      const k = d?.[A] ?? A, E = h.values[k] ?? (e.displayBlanksAs === "zero" ? 0 : null), T = o(k, h);
      if (E == null || T == null) {
        e.displayBlanksAs !== "span" && w();
        continue;
      }
      const L = a(s?.[f][k] ?? E);
      if (!Number.isFinite(T) || !Number.isFinite(L)) {
        w();
        continue;
      }
      if (x.push({ x: T, y: L }), !h.marker) continue;
      const P = nc(T, L, h.marker, h.color, h.alpha);
      P.classList.add("pptxv-chart-marker"), P.setAttribute("data-series-index", String(v)), P.setAttribute("data-category-index", String(k)), P.setAttribute("data-value", String(E));
      const R = Dt("title", {}), B = c ? Tr(h, k) : null;
      B != null && P.setAttribute("data-x-value", String(B));
      const W = l?.axis.serials[k];
      W != null && P.setAttribute("data-date-serial", String(W));
      const H = W != null && l ? Ji(W, l.axis) : e.categories[k] || k + 1;
      R.textContent = c ? `${h.name}: (${B}, ${E})` : `${h.name}, ${H}: ${E}`, P.appendChild(R), b.push(P);
    }
    if (w(), y.length && h.line !== null) {
      const A = Dt("path", {
        d: y.join(" "),
        fill: "none",
        "data-series-index": v
      });
      A.classList.add("pptxv-chart-line"), ve(A, { ...h.line, color: h.color, alpha: h.alpha, width: h.line?.width ?? 2 }), u.appendChild(A);
    }
    for (const A of b) u.appendChild(A);
  }), t.appendChild(u);
}
function np(t, e, n, r) {
  if (e.length) {
    t.push(`M ${e[0].x} ${e[0].y}`);
    for (let i = 1; i < e.length; i++) {
      const o = e[i];
      if (!n || e.length < 3) {
        t.push(`L ${o.x} ${o.y}`);
        continue;
      }
      const a = e[i - 1], s = e[i - 2] ?? a, l = e[i + 1] ?? o;
      if (r) {
        t.push(`C ${a.x + (o.x - s.x) / 6} ${a.y + (o.y - s.y) / 6} ${o.x - (l.x - a.x) / 6} ${o.y - (l.y - a.y) / 6} ${o.x} ${o.y}`);
        continue;
      }
      const c = (o.x - a.x) / 3, d = (o.y - s.y) / (o.x - s.x), u = (l.y - a.y) / (l.x - a.x);
      t.push(`C ${a.x + c} ${a.y + c * d} ${o.x - c} ${o.y - c * u} ${o.x} ${o.y}`);
    }
  }
}
function nc(t, e, { symbol: n, size: r, fill: i, alpha: o, line: a }, s, l) {
  const c = r / 2, d = n === "circle" ? Dt("circle", { cx: t, cy: e, r: c }) : n === "square" ? Dt("rect", { x: t - c, y: e - c, width: r, height: r }) : Dt("polygon", {
    points: n === "diamond" ? `${t},${e - c} ${t + c},${e} ${t},${e + c} ${t - c},${e}` : `${t},${e - c} ${t + c},${e + c} ${t - c},${e + c}`
  });
  return d.setAttribute("fill", i ? qt(i, o) : qt(s, l)), ve(d, a), d;
}
function on(t, e, n) {
  e?.color && (t.style.fill = qt(e.color, e.colorAlpha)), e?.fontSize != null && (t.style.fontSize = `${e.fontSize}px`), e?.fontFamily && (t.style.fontFamily = We(e.fontFamily, n === void 0 ? {} : { sampleText: n })), e?.bold != null && (t.style.fontWeight = e.bold ? "700" : "400"), e?.italic != null && (t.style.fontStyle = e.italic ? "italic" : "normal");
}
function Or(t, e, n) {
  if (on(t, n), !n?.scriptFonts?.eastAsia && !n?.scriptFonts?.complex) {
    t.textContent = e;
    return;
  }
  const r = Uo(e, n);
  if (r.length === 1) {
    on(t, r[0].face, e), t.textContent = e;
    return;
  }
  t.setAttributeNS("http://www.w3.org/XML/1998/namespace", "xml:space", "preserve");
  for (const i of r) {
    const o = Dt("tspan", {});
    on(o, i.face, i.text), o.textContent = i.text, t.appendChild(o);
  }
}
function On(t, e, n) {
  return Uo(t, n).reduce((r, i) => r + Pn(
    i.text,
    e,
    i.face?.fontFamily,
    i.face?.bold,
    i.face?.italic
  ), 0);
}
function ve(t, e) {
  e !== void 0 && (t.style.stroke = e === null ? "none" : qt(e.color ?? "#000000", e.alpha), e?.width != null && (t.style.strokeWidth = String(e.width)), en(t, e ?? void 0));
}
function rp(t, e, n, r, i, o, a, s, l) {
  const c = e.series[n].dataLabels;
  if (!c?.showValue) return;
  const d = c.position ?? "outEnd", u = Math.sign(a - o) || (l ? 1 : -1), h = d === "outEnd", f = d === "ctr", v = f ? (o + a) / 2 : d === "inBase" ? o + u * 6 : a + u * (h ? 6 : -6), y = d === "inBase" ? u > 0 : h === u > 0, x = Dt("text", {
    "data-series-index": n,
    "data-category-index": r,
    x: l ? v : s,
    y: l ? s : v,
    "text-anchor": l && !f ? y ? "start" : "end" : "middle",
    "dominant-baseline": l || f ? "middle" : y ? "hanging" : "auto",
    "font-size": e.textStyle?.fontSize ?? Math.max(9, e.transform.height * 0.036)
  });
  x.classList.add("pptxv-chart-data-label"), Or(x, $i(i, c.formatCode), { ...e.textStyle, ...c.textStyle }), t.appendChild(x);
}
function $i(t, e) {
  if (!Number.isFinite(t)) return String(t);
  const n = /^0(?:\.(0{1,20}))?E([+-])(0{1,20})$/i.exec(e ?? "");
  if (n) {
    const [a, s] = t.toExponential(n[1]?.length ?? 0).split("e"), l = Number(s), c = l < 0 ? "-" : n[2] === "+" ? "+" : "";
    return `${a}E${c}${String(Math.abs(l)).padStart(n[3].length, "0")}`;
  }
  const r = /^([#,0]+)(?:\.([0#]+))?(%)?$/.exec(e ?? "");
  if (!r) return String(t);
  const i = r[2] ?? "";
  return (r[3] ? t * 100 : t).toLocaleString("en-US", {
    useGrouping: r[1].includes(","),
    minimumFractionDigits: Math.min(i.replace(/#/g, "").length, 20),
    maximumFractionDigits: Math.min(i.length, 20)
  }) + (r[3] ?? "");
}
function Dt(t, e) {
  const n = document.createElementNS("http://www.w3.org/2000/svg", t);
  for (const [r, i] of Object.entries(e))
    n.setAttribute(r, String(Number.isFinite(i) ? Number(Number(i).toFixed(3)) : i));
  return n;
}
function ip(t, e, n) {
  const r = (c) => Math.max(Number.MIN_VALUE, Math.min(Number.MAX_VALUE, n ** c)), i = (c) => Math.log(c) / Math.log(n), o = t.min !== void 0 && t.min > 0 ? t.min : void 0, a = t.max !== void 0 && t.max > 0 ? t.max : void 0;
  let s = o ?? (Number.isFinite(e.min) ? r(Math.floor(i(e.min) + 1e-10)) : a === void 0 ? 1 : r(i(a) - 1)), l = a ?? (Number.isFinite(e.max) ? r(Math.ceil(i(e.max) - 1e-10)) : o === void 0 ? n : r(i(o) + 1));
  return l <= s && (a !== void 0 && o === void 0 ? s = r(i(l) - 1) : (l = r(i(s) + 1), (o === void 0 || l <= s) && (s = r(i(s) - 1))), l <= s && (l = r(i(s) + 1))), { min: s, max: l, majorUnit: 1, logBase: n };
}
function rc(t, e, n, r, i = !0) {
  const o = t?.min ?? e.min, a = t?.max ?? e.max, s = 4, l = n && r, c = a > o ? a - o : 1, d = ap((n ? c : Math.max(c, 1)) / s), u = t?.majorUnit && t.majorUnit > 0 ? t.majorUnit : d, h = Math.floor(o / u) * u, f = t?.min ?? (l ? o : i ? Math.min(0, h) : h);
  let v = t?.max ?? (l ? a : Math.max(
    Math.ceil(a / u) * u,
    f + s * u
  ));
  return v <= f && (v = f + u), { min: f, max: v, majorUnit: u };
}
function ap(t) {
  const e = 10 ** Math.floor(Math.log10(Math.max(t, Number.EPSILON))), n = t / e;
  return (n <= 1 ? 1 : n <= 2 ? 2 : n <= 5 ? 5 : 10) * e;
}
function op(t, e, n, r) {
  if (e.grouping !== "percentStacked")
    return t;
  const i = e.series.reduce((o, a) => o + Math.abs(a.values[n] ?? 0), 0);
  return i > 0 ? t / i * r : 0;
}
function wa(t, e) {
  if (e.logBase) return $i(Number(t.toPrecision(12)), e.style?.formatCode);
  if (e.fractional) {
    const n = e.style?.formatCode || (e.percent ? "0%" : void 0);
    if (n) return $i(t, n);
  }
  return e.percent || e.style?.formatCode?.includes("%") ? `${Number(t.toFixed(2))}%` : String(Number(t.toFixed(6)));
}
function sp(t, e, n, r, i) {
  const o = e.series[n];
  t.classList.add("pptxv-chart-bar"), t.setAttribute("fill", qt(o?.color ?? "#4472C4", o?.alpha)), t.setAttribute("data-series-index", String(n)), t.setAttribute("data-category-index", String(r)), t.setAttribute("data-value", String(i));
}
function lp(t, e, n, r) {
  const i = e.legendPosition ?? "right";
  if (i === "none" || !e.series.length)
    return;
  const o = e.chartType === "pie" || e.chartType === "doughnut" ? e.series[0].values.map((f, v) => ({
    ...e.series[0].pointStyles?.[v] ?? e.series[0],
    name: e.categories[v] || String(v + 1),
    seriesIndex: 0,
    categoryIndex: v
  })) : ((e.chartType === "column" || e.chartType === "bar") && (i === "bottom" || i === "top") ? [...e.series].reverse() : e.series).map((f) => ({ ...f, seriesIndex: e.series.indexOf(f), categoryIndex: void 0 })), a = new Set(e.plotGroups?.flatMap((f) => f.chartType === "line" ? f.seriesIndices : [])), s = new Set(e.plotGroups?.flatMap((f) => f.chartType === "area" ? f.seriesIndices : [])), l = { ...e.textStyle, ...e.legendStyle }, c = l.fontSize ?? Math.max(9, n.height * 0.036), d = Math.max(8, c * 0.9), u = e.chartType === "bubble", h = Dt("g", {});
  h.classList.add("pptxv-chart-legend"), o.forEach((f, v) => {
    let y, x;
    if (i === "bottom" || i === "top") {
      const k = (n.plotRight - n.plotLeft) / o.length;
      y = n.plotLeft + v * k + k * 0.03, x = i === "bottom" ? n.height * 0.925 : Math.max(n.height * 0.105, n.plotTop - c);
    } else
      y = i === "left" ? n.width * 0.025 : n.plotRight + n.rightAxisWidth + n.width * 0.04, x = n.plotTop + (v + 0.5) * Math.min(c * 2.2, (n.plotBottom - n.plotTop) / o.length);
    const b = Dt("g", { "data-series-index": f.seriesIndex });
    f.categoryIndex != null && b.setAttribute("data-category-index", String(f.categoryIndex)), b.classList.add("pptxv-chart-legend-item");
    const w = e.chartType === "line" || e.chartType === "scatter" || a.has(f.seriesIndex), m = w ? Dt("line", { x1: y, x2: y + d, y1: x, y2: x }) : u ? Dt("circle", { cx: y + d / 2, cy: x, r: d / 2 }) : Dt("rect", { x: y, y: x - d * 0.72, width: d, height: d });
    if (b.appendChild(m), w) {
      const { line: k, marker: E } = e.series[f.seriesIndex];
      ve(m, k === null ? null : { ...k, color: f.color, alpha: f.alpha, width: k?.width ?? 2 }), E && b.appendChild(nc(
        y + d / 2,
        x,
        { ...E, size: Math.min(E.size, d) },
        f.color,
        f.alpha
      ));
    } else
      m.setAttribute("fill", r.get(f.seriesIndex) ?? qt(f.color, f.alpha)), (u || e.chartType === "area" || s.has(f.seriesIndex)) && ve(m, e.series[f.seriesIndex].line);
    const A = Dt("text", {
      x: y + d * 1.35,
      y: x,
      "dominant-baseline": "middle"
    });
    A.setAttribute("font-size", String(c)), Or(A, f.name, l), b.appendChild(A), h.appendChild(b);
  }), t.appendChild(h);
}
function cp(t, e) {
  const n = Je(t, "pptxv-item pptxv-item--unsupported");
  return n.textContent = e, n;
}
function Vn(t, e, n) {
  if (!n || !Cp(e))
    return;
  const r = document.createElement("a");
  r.className = "pptxv-item-link", ds(r, e);
  const i = oc(e, e.name);
  r.setAttribute("aria-label", i), r.title = _p(e, e.name), r.style.position = "absolute", r.style.inset = "0", r.style.zIndex = "4", r.style.display = "block", r.style.background = "transparent", r.style.textDecoration = "none", t.appendChild(r);
}
function Sa(t, e, n, r) {
  Hi(t, e, r), t.style.border = "none", n && (t.style.border = cs(n));
}
function Jn(t, e) {
  e && (t.style.filter = `drop-shadow(${Number(e.offsetX.toFixed(3))}px ${Number(e.offsetY.toFixed(3))}px ${Number(e.blur.toFixed(3))}px ${qt(e.color, e.alpha)})`);
}
function dp(t, e) {
  t.style.overflowX = e.horizontalOverflow === "clip" || e.wrap === "none" ? "clip" : "visible", t.style.overflowY = e.verticalOverflow === "clip" ? "clip" : "visible";
}
function up(t, e) {
  const n = Math.max(t.transform.width, 1), r = Math.max(t.transform.height, 1), i = Math.max(t.line?.width ?? 1, 0), o = ic(t.id, t.fill, e, n, r), a = ss(t.line);
  if (t.geometry?.type === "custom")
    return { node: hp(t.geometry.paths, n, r, o.paint, a, i, t.line) ?? document.createElementNS("http://www.w3.org/2000/svg", "g"), defs: o.defs };
  if (t.shapeType === "line") {
    const c = document.createElementNS("http://www.w3.org/2000/svg", "line"), d = t.geometry?.type === "line" ? t.geometry : void 0;
    return c.setAttribute("x1", String(d?.x1 ?? 0)), c.setAttribute("y1", String(d?.y1 ?? 0)), c.setAttribute("x2", String(d?.x2 ?? n)), c.setAttribute("y2", String(d?.y2 ?? r)), c.setAttribute("stroke", a), c.setAttribute("stroke-width", String(i)), en(c, t.line), {
      node: c,
      defs: Ep(c, t, a)
    };
  }
  if (t.shapeType === "ellipse") {
    const c = document.createElementNS("http://www.w3.org/2000/svg", "ellipse");
    return c.setAttribute("cx", String(n / 2)), c.setAttribute("cy", String(r / 2)), c.setAttribute("rx", String(n / 2)), c.setAttribute("ry", String(r / 2)), c.setAttribute("fill", o.paint), c.setAttribute("stroke", a), c.setAttribute("stroke-width", String(i)), en(c, t.line), {
      node: c,
      defs: o.defs
    };
  }
  if (t.shapeType === "rect" || t.shapeType === "roundRect") {
    const c = document.createElementNS("http://www.w3.org/2000/svg", "rect");
    if (c.setAttribute("x", "0"), c.setAttribute("y", "0"), c.setAttribute("width", String(n)), c.setAttribute("height", String(r)), c.setAttribute("fill", o.paint), c.setAttribute("stroke", a), c.setAttribute("stroke-width", String(i)), t.shapeType === "roundRect") {
      const d = vp(t, n, r);
      c.setAttribute("rx", String(d)), c.setAttribute("ry", String(d));
    }
    return en(c, t.line), {
      node: c,
      defs: o.defs
    };
  }
  const s = Ol(t.shapeType, {
    width: n,
    height: r,
    fill: o.paint,
    stroke: a,
    strokeWidth: i,
    line: t.line,
    adjustments: t.geometry?.type === "preset" ? t.geometry.adjustments : void 0,
    applyLineStyles: en,
    applyDashPattern: ac
  });
  if (s)
    return {
      node: s,
      defs: o.defs
    };
  const l = document.createElementNS("http://www.w3.org/2000/svg", "polygon");
  return l.setAttribute("points", mp(n, r)), l.setAttribute("fill", o.paint), l.setAttribute("stroke", a), l.setAttribute("stroke-width", String(i)), en(l, t.line), {
    node: l,
    defs: o.defs
  };
}
function hp(t, e, n, r, i, o, a) {
  const s = t.map((c) => fp(c, e, n, r, i, o, a)).filter((c) => !!c);
  if (!s.length)
    return;
  if (s.length === 1)
    return s[0];
  const l = document.createElementNS("http://www.w3.org/2000/svg", "g");
  for (const c of s)
    l.appendChild(c);
  return l;
}
function fp(t, e, n, r, i, o, a) {
  const s = gp(t, e, n);
  if (!s)
    return;
  const l = document.createElementNS("http://www.w3.org/2000/svg", "path");
  return l.setAttribute("d", s), l.setAttribute("fill", t.fill === "none" ? "none" : r), l.setAttribute("stroke", t.stroke === "none" ? "none" : i), t.stroke !== "none" && (l.setAttribute("stroke-width", String(o)), en(l, a), a?.lineJoin === "miter" && pp(t) && l.setAttribute("stroke-linejoin", "round")), l;
}
function pp(t) {
  return t.commands.some((e) => e.type === "Q" || e.type === "C");
}
function gp(t, e, n) {
  const r = e / Math.max(t.width, 1), i = n / Math.max(t.height, 1), o = [];
  for (const a of t.commands)
    switch (a.type) {
      case "M":
        o.push(`M ${he(a.x * r)} ${he(a.y * i)}`);
        break;
      case "L":
        o.push(`L ${he(a.x * r)} ${he(a.y * i)}`);
        break;
      case "Q":
        o.push(
          `Q ${he(a.x1 * r)} ${he(a.y1 * i)} ${he(a.x * r)} ${he(a.y * i)}`
        );
        break;
      case "C":
        o.push(
          `C ${he(a.x1 * r)} ${he(a.y1 * i)} ${he(a.x2 * r)} ${he(a.y2 * i)} ${he(a.x * r)} ${he(a.y * i)}`
        );
        break;
      case "Z":
        o.push("Z");
        break;
    }
  return o.join(" ");
}
function he(t) {
  return String(Number(t.toFixed(3)));
}
function mp(t, e) {
  return `0,0 ${t},0 ${t},${e} 0,${e}`;
}
function yp(t) {
  const e = Math.max(t.line?.width ?? 0, 0), r = !!((t.shapeType === "line" || t.shapeType.endsWith("Arrow")) && (t.line?.headEnd && t.line.headEnd !== "none" || t.line?.tailEnd && t.line.tailEnd !== "none")) ? Math.max(e * 5, 10) : 0, i = t.geometry?.type === "custom" ? xp(t) : 0;
  return Number(Math.max(e * 1.5, r, i, 1).toFixed(3));
}
function xp(t) {
  if (t.geometry?.type !== "custom")
    return 0;
  const e = Math.max(t.transform.width, 1), n = Math.max(t.transform.height, 1);
  let r = 0, i = 0, o = e, a = n;
  for (const s of t.geometry.paths) {
    const l = e / Math.max(s.width, 1), c = n / Math.max(s.height, 1);
    for (const d of s.commands)
      switch (d.type) {
        case "M":
        case "L":
          r = Math.min(r, d.x * l), i = Math.min(i, d.y * c), o = Math.max(o, d.x * l), a = Math.max(a, d.y * c);
          break;
        case "Q":
          r = Math.min(r, d.x1 * l, d.x * l), i = Math.min(i, d.y1 * c, d.y * c), o = Math.max(o, d.x1 * l, d.x * l), a = Math.max(a, d.y1 * c, d.y * c);
          break;
        case "C":
          r = Math.min(r, d.x1 * l, d.x2 * l, d.x * l), i = Math.min(i, d.y1 * c, d.y2 * c, d.y * c), o = Math.max(o, d.x1 * l, d.x2 * l, d.x * l), a = Math.max(a, d.y1 * c, d.y2 * c, d.y * c);
          break;
      }
  }
  return Number(Math.max(-r, -i, o - e, a - n, 0).toFixed(3));
}
function vp(t, e, n) {
  const r = t.geometry?.type === "preset" ? t.geometry.adjustments?.adj : void 0, i = bp(r ?? 16667) / 1e5;
  return Number((Math.min(e, n) * i).toFixed(3));
}
function bp(t) {
  return Number.isFinite(t) ? Math.min(Math.max(t, 0), 5e4) : 16667;
}
function wp(t) {
  if (t.type === "solid")
    return t.color;
  if (t.type === "gradient")
    return t.stops?.[0]?.color;
  if (t.type === "pattern")
    return t.foregroundColor ?? t.backgroundColor;
}
function ic(t, e, n, r, i) {
  if (e.type === "picture" && e.mediaId) {
    const a = n.getUrl(e.mediaId);
    if (!a)
      return {
        paint: "transparent",
        defs: []
      };
    const s = document.createElementNS("http://www.w3.org/2000/svg", "pattern");
    s.id = `${t}-fill-pattern`, s.setAttribute("patternUnits", "userSpaceOnUse"), s.setAttribute("x", "0"), s.setAttribute("y", "0"), s.setAttribute("width", String(r)), s.setAttribute("height", String(i));
    const l = document.createElementNS("http://www.w3.org/2000/svg", "image");
    if (l.setAttribute("preserveAspectRatio", "none"), l.setAttribute("href", a), l.setAttributeNS("http://www.w3.org/1999/xlink", "xlink:href", a), e.crop) {
      const c = Math.max(1 - e.crop.left - e.crop.right, 1e-4), d = Math.max(1 - e.crop.top - e.crop.bottom, 1e-4);
      l.setAttribute("x", String(Number((-e.crop.left / c * r).toFixed(3)))), l.setAttribute("y", String(Number((-e.crop.top / d * i).toFixed(3)))), l.setAttribute("width", String(Number((r / c).toFixed(3)))), l.setAttribute("height", String(Number((i / d).toFixed(3))));
    } else
      l.setAttribute("x", "0"), l.setAttribute("y", "0"), l.setAttribute("width", String(r)), l.setAttribute("height", String(i));
    return e.alpha != null && l.setAttribute("opacity", String(e.alpha)), s.appendChild(l), {
      paint: `url(#${s.id})`,
      defs: [s]
    };
  }
  if (e.type === "pattern")
    return Sp(t, e);
  if (e.type !== "gradient" || !e.stops?.length)
    return {
      paint: os(e),
      defs: []
    };
  if (e.gradientType === "path") {
    if (e.gradientPath === "rect") {
      const l = document.createElementNS("http://www.w3.org/2000/svg", "linearGradient");
      l.id = `${t}-fill-gradient`, l.setAttribute("x1", "0"), l.setAttribute("y1", "0.5"), l.setAttribute("x2", "1"), l.setAttribute("y2", "0.5"), l.setAttribute("gradientUnits", "objectBoundingBox");
      for (const c of e.stops) {
        const d = document.createElementNS("http://www.w3.org/2000/svg", "stop");
        d.setAttribute("offset", `${Number((c.position * 100).toFixed(3))}%`), d.setAttribute("stop-color", c.color), c.alpha != null && d.setAttribute("stop-opacity", String(c.alpha)), l.appendChild(d);
      }
      return {
        paint: `url(#${l.id})`,
        defs: [l]
      };
    }
    const a = document.createElementNS("http://www.w3.org/2000/svg", "radialGradient");
    a.id = `${t}-fill-gradient`;
    const s = ls(e);
    s && (a.setAttribute("cx", `${s.x}%`), a.setAttribute("cy", `${s.y}%`));
    for (const l of e.stops) {
      const c = document.createElementNS("http://www.w3.org/2000/svg", "stop");
      c.setAttribute("offset", `${Number((l.position * 100).toFixed(3))}%`), c.setAttribute("stop-color", l.color), l.alpha != null && c.setAttribute("stop-opacity", String(l.alpha)), a.appendChild(c);
    }
    return {
      paint: `url(#${a.id})`,
      defs: [a]
    };
  }
  const o = document.createElementNS("http://www.w3.org/2000/svg", "linearGradient");
  o.id = `${t}-fill-gradient`, o.setAttribute("x1", "0"), o.setAttribute("y1", "0.5"), o.setAttribute("x2", "1"), o.setAttribute("y2", "0.5"), o.setAttribute("gradientUnits", "objectBoundingBox"), o.setAttribute("gradientTransform", `rotate(${Number(((e.angle ?? 0) % 360).toFixed(3))} 0.5 0.5)`);
  for (const a of e.stops) {
    const s = document.createElementNS("http://www.w3.org/2000/svg", "stop");
    s.setAttribute("offset", `${Number((a.position * 100).toFixed(3))}%`), s.setAttribute("stop-color", a.color), a.alpha != null && s.setAttribute("stop-opacity", String(a.alpha)), o.appendChild(s);
  }
  return {
    paint: `url(#${o.id})`,
    defs: [o]
  };
}
function Sp(t, e, n, r) {
  const i = document.createElementNS("http://www.w3.org/2000/svg", "pattern");
  i.id = `${t}-fill-pattern`, i.setAttribute("patternUnits", "userSpaceOnUse"), i.setAttribute("x", "0"), i.setAttribute("y", "0");
  const o = e.foregroundColor ?? "#111827", a = e.backgroundColor ?? "#FFFFFF", s = e.foregroundAlpha, l = e.backgroundAlpha, c = (v, y, x, b, w, m) => {
    const A = document.createElementNS("http://www.w3.org/2000/svg", "rect");
    A.setAttribute("x", String(v)), A.setAttribute("y", String(y)), A.setAttribute("width", String(x)), A.setAttribute("height", String(b)), A.setAttribute("fill", w), m != null && A.setAttribute("fill-opacity", String(m)), i.appendChild(A);
  }, d = (v, y, x, b, w) => {
    const m = document.createElementNS("http://www.w3.org/2000/svg", "line");
    m.setAttribute("x1", String(v)), m.setAttribute("y1", String(y)), m.setAttribute("x2", String(x)), m.setAttribute("y2", String(b)), m.setAttribute("stroke", o), m.setAttribute("stroke-width", String(w)), s != null && m.setAttribute("stroke-opacity", String(s)), i.appendChild(m);
  }, u = (v, y, x) => {
    const b = document.createElementNS("http://www.w3.org/2000/svg", "circle");
    b.setAttribute("cx", String(v)), b.setAttribute("cy", String(y)), b.setAttribute("r", String(x)), b.setAttribute("fill", o), s != null && b.setAttribute("fill-opacity", String(s)), i.appendChild(b);
  }, h = (v) => {
    const y = document.createElementNS("http://www.w3.org/2000/svg", "polygon");
    y.setAttribute("points", v), y.setAttribute("fill", o), s != null && y.setAttribute("fill-opacity", String(s)), i.appendChild(y);
  }, f = (v, y) => {
    i.setAttribute("width", String(v)), i.setAttribute("height", String(y)), c(0, 0, v, y, a, l);
  };
  switch (e.pattern) {
    case "horz":
      f(8, 8), d(0, 1, 8, 1, 2);
      break;
    case "vert":
      f(8, 8), d(1, 0, 1, 8, 2);
      break;
    case "ltDnDiag":
      f(10, 10), d(-2, 10, 10, -2, 2), d(0, 12, 12, 0, 2);
      break;
    case "ltUpDiag":
      f(10, 10), d(-2, 0, 10, 12, 2), d(0, -2, 12, 10, 2);
      break;
    case "diagCross":
      f(10, 10), d(-2, 10, 10, -2, 2), d(0, 12, 12, 0, 2), d(-2, 0, 10, 12, 2), d(0, -2, 12, 10, 2);
      break;
    case "smGrid":
      f(8, 8), d(0, 1, 8, 1, 1), d(1, 0, 1, 8, 1);
      break;
    case "lgGrid":
      f(14, 14), d(0, 2, 14, 2, 2), d(2, 0, 2, 14, 2);
      break;
    case "pct10":
      f(5, 5), u(1.25, 1.25, 0.65);
      break;
    case "pct20":
      f(10, 10), u(2, 2, 1.75);
      break;
    case "pct25":
      f(9, 9), u(2, 2, 1.9);
      break;
    case "pct30":
      f(8, 8), u(2, 2, 2);
      break;
    case "pct40":
      f(8, 8), u(2, 2, 2.35);
      break;
    case "pct50":
      f(7, 7), u(2, 2, 2.4);
      break;
    case "pct60":
      f(6, 6), u(2, 2, 2.45);
      break;
    case "pct70":
      f(5, 5), u(1.8, 1.8, 2.55);
      break;
    case "pct75":
      f(5, 5), u(1.8, 1.8, 2.7);
      break;
    case "pct80":
      f(4, 4), u(1.5, 1.5, 2.75);
      break;
    case "pct90":
      f(4, 4), u(1.5, 1.5, 3);
      break;
    case "pct5":
      f(4, 4), u(1, 1, 0.45);
      break;
    case "solidDmnd":
      f(8, 8), h("4,1.5 6.5,4 4,6.5 1.5,4");
      break;
    default:
      f(4, 4), u(1, 1, 0.45);
      break;
  }
  return {
    paint: `url(#${i.id})`,
    defs: [i]
  };
}
function ac(t, e) {
  const n = Ap(e);
  if (n) {
    t.setAttribute("stroke-dasharray", n);
    return;
  }
  t.removeAttribute("stroke-dasharray");
}
function en(t, e, n = {}) {
  ac(t, e), e?.dashOffset != null && Number.isFinite(e.dashOffset) ? t.setAttribute("stroke-dashoffset", String(Number(e.dashOffset.toFixed(3)))) : t.removeAttribute("stroke-dashoffset"), e?.lineCap ? t.setAttribute("stroke-linecap", e.lineCap) : t.removeAttribute("stroke-linecap");
  const r = e?.lineJoin ?? n.defaultJoin;
  r ? t.setAttribute("stroke-linejoin", r) : t.removeAttribute("stroke-linejoin"), r === "miter" && e?.miterLimit != null ? t.setAttribute("stroke-miterlimit", String(Number(e.miterLimit.toFixed(3)))) : t.removeAttribute("stroke-miterlimit");
}
function Ap(t) {
  const e = t?.dashPattern?.filter((i) => Number.isFinite(i) && i > 0);
  if (e?.length)
    return e.map((i) => String(Number(i.toFixed(3)))).join(" ");
  if (!t?.dash || t.dash === "solid")
    return;
  const n = Math.max(t.width ?? 1, 1), r = t.lineCap ?? "butt";
  switch (t.dash) {
    case "dot":
    case "sysDot":
      return Qe(n, r, 1, 1.8);
    case "dash":
    case "sysDash":
      return Qe(n, r, 3, 2);
    case "lgDash":
      return Qe(n, r, 6, 3);
    case "dashDot":
    case "sysDashDot":
      return Qe(n, r, 3, 2, 1, 2);
    case "lgDashDot":
      return Qe(n, r, 6, 3, 1, 3);
    case "lgDashDotDot":
    case "sysDashDotDot":
      return Qe(n, r, 6, 3, 1, 2, 1, 2);
    default:
      return Qe(n, r, 3, 2);
  }
}
function Qe(t, e, ...n) {
  const r = e === "round" || e === "square";
  return n.map((i, o) => {
    let a = t * i;
    return r && o % 2 === 0 && (a = Math.max(a - t, 0.01)), String(Number(a.toFixed(3)));
  }).join(" ");
}
function oc(t, e) {
  if (t.href)
    return e ? `Open link: ${e}` : "Open external link";
  if (t.slideIndex != null)
    return e ? `Go to slide ${t.slideIndex + 1}: ${e}` : `Go to slide ${t.slideIndex + 1}`;
  switch (t.navigationAction) {
    case "next":
      return "Go to next slide";
    case "previous":
      return "Go to previous slide";
    case "first":
      return "Go to first slide";
    case "last":
      return "Go to last slide";
    case "lastViewed":
      return "Return to last viewed slide";
    default:
      return e ?? "Linked slide item";
  }
}
function _p(t, e) {
  return t.href ? e ? `${e}: ${t.href}` : t.href : oc(t, e);
}
function kp(t) {
  return t.paragraphs.some((e) => e.runs.some((n) => n.text.trim().length > 0));
}
function Aa(t) {
  return t.paragraphs.some(
    (e) => e.runs.some((n) => !!(n.href || n.slideIndex != null || n.navigationAction))
  );
}
function Mp(t) {
  return t.cells.some((e) => Aa(e.textFrame));
}
function Cp(t) {
  return !!(t.href || t.slideIndex != null || t.navigationAction);
}
function Ep(t, e, n) {
  const r = [], i = Math.max(e.line?.width ?? 1, 1);
  if (e.line?.headEnd && e.line.headEnd !== "none") {
    const o = Ho(`${e.id}-head`, e.line.headEnd, n, i);
    t.setAttribute("marker-start", `url(#${o.id})`), r.push(o);
  }
  if (e.line?.tailEnd && e.line.tailEnd !== "none") {
    const o = Ho(`${e.id}-tail`, e.line.tailEnd, n, i);
    t.setAttribute("marker-end", `url(#${o.id})`), r.push(o);
  }
  return r;
}
function Ho(t, e, n, r) {
  const i = Tp(e), o = document.createElementNS("http://www.w3.org/2000/svg", "marker");
  o.id = t, o.setAttribute("viewBox", "0 0 10 10"), o.setAttribute("markerWidth", String(Number((i * 2).toFixed(3)))), o.setAttribute("markerHeight", String(Number((i * 2).toFixed(3)))), o.setAttribute("refX", String(Lp(e))), o.setAttribute("refY", "5"), o.setAttribute("orient", "auto-start-reverse"), o.setAttribute("markerUnits", "strokeWidth");
  const a = Fp(e, n, r);
  return o.appendChild(a), o;
}
function Tp(t) {
  switch (t) {
    case "arrow":
      return 3;
    case "oval":
      return 2.8;
    case "diamond":
    case "stealth":
    case "triangle":
    default:
      return 2.4;
  }
}
function Lp(t) {
  switch (t) {
    case "arrow":
      return 9.2;
    case "stealth":
      return 8.8;
    case "oval":
      return 7.6;
    case "diamond":
      return 8.4;
    case "triangle":
    default:
      return 8.6;
  }
}
function Fp(t, e, n) {
  switch (t) {
    case "diamond": {
      const r = document.createElementNS("http://www.w3.org/2000/svg", "path");
      return r.setAttribute("d", "M 0 5 L 4 1 L 8 5 L 4 9 z"), r.setAttribute("fill", e), r;
    }
    case "oval": {
      const r = document.createElementNS("http://www.w3.org/2000/svg", "circle");
      return r.setAttribute("cx", "4.5"), r.setAttribute("cy", "5"), r.setAttribute("r", "3"), r.setAttribute("fill", e), r;
    }
    case "stealth": {
      const r = document.createElementNS("http://www.w3.org/2000/svg", "path");
      return r.setAttribute("d", "M 0 0 L 8 5 L 0 10 L 2.6 5 z"), r.setAttribute("fill", e), r;
    }
    case "arrow": {
      const r = document.createElementNS("http://www.w3.org/2000/svg", "path");
      return r.setAttribute("d", "M 0 0 L 8 5 L 0 10"), r.setAttribute("fill", "none"), r.setAttribute("stroke", e), r.setAttribute("stroke-width", String(Number(Math.max(n * 0.9, 1.25).toFixed(3)))), r.setAttribute("stroke-linecap", "round"), r.setAttribute("stroke-linejoin", "round"), r;
    }
    case "triangle":
    default: {
      const r = document.createElementNS("http://www.w3.org/2000/svg", "path");
      return r.setAttribute("d", "M 0 0 L 8 5 L 0 10 z"), r.setAttribute("fill", e), r;
    }
  }
}
function Dn(t, e) {
  return t?.name ?? t?.initials ?? e("Unknown author");
}
function En(t) {
  return t.replace("T", " ").replace(/Z$/, " UTC");
}
function _a(t, e, n) {
  const r = t.ownerDocument, i = r.createElement("strong");
  if (i.dir = "auto", i.textContent = e, t.append(i), n) {
    const o = r.createElement("time");
    o.dateTime = n, o.textContent = En(n), t.append(o);
  }
}
function sc(t, e, n) {
  const r = t.createElement("details"), i = t.createElement("summary");
  i.textContent = e, r.className = n;
  const o = t.createElement("ol");
  return o.className = "pptxv-comment-list", o.setAttribute("role", "list"), r.append(i, o), { details: r, summary: i, list: o };
}
function Np(t, e, n) {
  const r = t.createElement("div");
  r.className = "pptxv-comment-reactions";
  for (const i of e) {
    const o = `${i.type} ${i.instances.length}`, { details: a, summary: s, list: l } = sc(t, o, "pptxv-comment-detail");
    s.setAttribute("aria-label", `${n("Reactions")} · ${o}`);
    for (const c of i.instances) {
      const d = t.createElement("li");
      d.className = "pptxv-comment-attribution", _a(d, Dn(c.author, n), c.created), l.append(d);
    }
    r.append(a);
  }
  return r;
}
const zo = {
  created: "Task created",
  assigned: "Assigned to",
  unassigned: "Assignees cleared",
  title: "Task title",
  schedule: "Task schedule",
  progress: "Task progress",
  undo: "Task change undone",
  unknown: "Task updated"
};
function Rp(t, e, n) {
  const r = t.ownerDocument, i = r.createElement("dl");
  i.className = "pptxv-comment-task";
  const o = [
    ["Assigned to", e.assignedTo?.map((c) => Dn(c, n)).join(", ")],
    ["Start date", e.startDate && En(e.startDate)],
    ["Due date", e.dueDate && En(e.dueDate)],
    ["Task progress", e.complete === void 0 ? void 0 : `${e.complete}%`]
  ];
  for (const [c, d] of o) {
    if (!d) continue;
    const u = r.createElement("dt");
    u.textContent = n(c);
    const h = r.createElement("dd");
    h.dir = "auto", h.textContent = d, i.append(u, h);
  }
  if (i.childElementCount && t.append(i), !e.history?.length) return;
  const { details: a, list: s } = sc(r, n("Task history"), "pptxv-comment-detail pptxv-comment-history"), l = new Map(e.history.map((c) => [c.id.toLowerCase(), c]));
  for (const c of e.history) {
    const d = r.createElement("li"), u = r.createElement("div");
    u.className = "pptxv-comment-attribution", _a(u, Dn(c.author, n), c.created);
    const h = r.createElement("div");
    h.dir = "auto";
    const f = [n(zo[c.kind])];
    if (c.kind === "assigned" && f.push(Dn(c.assignee, n)), c.kind === "title" && c.title !== void 0 && f.push(c.title || "—"), c.kind === "progress" && c.complete !== void 0 && f.push(`${c.complete}%`), c.kind === "schedule" && (c.startDate && f.push(`${n("Start date")} ${En(c.startDate)}`), c.dueDate && f.push(`${n("Due date")} ${En(c.dueDate)}`)), c.kind === "undo" && c.eventId) {
      const v = l.get(c.eventId.toLowerCase());
      v && v !== c && f.push(n(zo[v.kind]));
    }
    h.textContent = f.join(" · "), d.append(u, h), s.append(d);
  }
  t.append(a);
}
function Bp(t, e, n, r) {
  const i = t.createElement("ol");
  i.className = "pptxv-comment-list", i.setAttribute("role", "list");
  const o = (a, s) => {
    const l = t.createElement("li");
    l.className = "pptxv-comment";
    const c = t.createElement("header");
    if (_a(c, Dn(s.author, n), s.created), s.status === "resolved" || s.status === "closed") {
      const d = t.createElement("span");
      d.className = "pptxv-comment-status", d.textContent = n(s.status === "resolved" ? "Resolved" : "Closed"), c.append(d);
    }
    if (l.append(c), s.task?.title) {
      const d = t.createElement("strong");
      d.dir = "auto", d.textContent = s.task.title, l.append(d);
    }
    if (s.text) {
      const d = t.createElement("div");
      d.dir = "auto", d.className = "pptxv-comment-text", d.textContent = s.text, l.append(d);
    }
    return s.reactions?.length && l.append(Np(t, s.reactions, n)), s.task && Rp(l, s.task, n), a.append(l), l;
  };
  for (const a of e) {
    const s = o(i, a), l = r(a);
    if (l.forEach((c, d) => {
      const u = t.createElement("button");
      u.className = "pptxv-comment-locate", u.type = "button";
      const h = n(c.label);
      u.textContent = l.length === 1 ? h : `${h} (${d + 1})`, c.opensDialog ? u.setAttribute("aria-haspopup", "dialog") : u.setAttribute("aria-pressed", String(c.selected)), u.addEventListener("click", () => c.activate(u)), s.append(u);
    }), a.replies?.length) {
      const c = t.createElement("ol");
      c.className = "pptxv-comment-list pptxv-comment-replies", c.setAttribute("role", "list");
      for (const d of a.replies) o(c, d);
      s.append(c);
    }
  }
  return i;
}
const Ip = { l: "0 100% 0 0", r: "0 0 0 100%", u: "0 0 100% 0", d: "100% 0 0 0" };
function Dp(t) {
  return [t, t?.fallback].find((e) => e?.effect === "fade" || e?.effect === "push" || e?.effect === "wipe" || e?.effect === "cut");
}
function Pp(t, e, n, r, i) {
  const { effect: o, throughBlack: a } = r, s = Math.min(6e4, r.durationMs ?? (r.speed === "slow" ? 1e3 : r.speed === "med" ? 750 : 500)), l = t.ownerDocument.createElement("div");
  l.className = "pptxv-slide-transition", l.dataset.effect = o, l.inert = !0, l.setAttribute("aria-hidden", "true"), l.appendChild(n), t.appendChild(l);
  const c = [], d = (x, b) => c.push(x.animate(b, { duration: s, fill: "both" })), u = r.direction, h = u === "r" || u === "u" || u === "d" ? u : "l";
  if (o === "wipe")
    d(l, [{ clipPath: "inset(0)" }, { clipPath: `inset(${Ip[h]})` }]);
  else if (o === "push") {
    const x = parseFloat(t.style.width), b = parseFloat(t.style.height), w = h === "r" ? x : h === "l" ? -x : 0, m = h === "d" ? b : h === "u" ? -b : 0;
    d(e, [{ translate: `${-w}px ${-m}px` }, { translate: "0px 0px" }]), d(l, [{ translate: "0px 0px" }, { translate: `${w}px ${m}px` }]);
  } else if (a) {
    l.style.background = "black";
    const x = o === "cut" ? "steps(1, end)" : "linear";
    d(n, [{ opacity: 1, easing: x }, { opacity: 0, offset: 0.5 }, { opacity: 0 }]), d(l, [{ opacity: 1 }, { opacity: 1, offset: 0.5, easing: x }, { opacity: 0 }]);
  } else
    d(l, [{ opacity: 1 }, { opacity: 0 }]);
  const f = () => {
    y(), i();
  }, v = t.ownerDocument.defaultView?.matchMedia("(prefers-reduced-motion: reduce)"), y = () => {
    c[0].removeEventListener("finish", f), v?.removeEventListener("change", f), c.forEach((x) => x.cancel()), l.remove();
  };
  return c[0].addEventListener("finish", f, { once: !0 }), v?.addEventListener("change", f, { once: !0 }), y;
}
const $p = { up: "100% 0 0", down: "0 0 100%", left: "0 0 0 100%", right: "0 100% 0 0" };
class jp {
  constructor(e, n, r, i, o) {
    this.slide = n, this.translate = r, this.onSettled = o, this.controls = e.createElement("div"), this.controls.className = "pptxv-animation-controls", this.controls.setAttribute("role", "group"), this.label = e.createElement("span"), this.play = e.createElement("button"), this.resetButton = e.createElement("button"), this.play.type = this.resetButton.type = "button", this.controls.append(this.label, this.play, this.resetButton), this.motion = e.defaultView?.matchMedia?.("(prefers-reduced-motion: reduce)"), this.play.addEventListener("click", () => {
      i(), this.playNext();
    }), this.resetButton.addEventListener("click", () => {
      this.reset(), this.play.focus({ preventScroll: !0 });
    }), this.syncControls();
  }
  controls;
  label;
  play;
  resetButton;
  motion;
  steps = [];
  shown = -1;
  active;
  get playing() {
    return !!this.active;
  }
  select(e = []) {
    this.reset(), this.steps = e, this.syncControls();
  }
  syncControls() {
    const e = this.translate("Slide animations");
    this.controls.hidden = !this.steps.length, this.controls.setAttribute("aria-label", e), this.label.textContent = e, this.play.textContent = this.translate(this.shown >= 0 && this.shown < this.steps.length ? "Next effect" : "Play"), this.resetButton.hidden = this.shown < 0, this.resetButton.textContent = this.translate("Reset view");
  }
  paint() {
    const e = this.slide();
    if (!e) return;
    const n = /* @__PURE__ */ new Map();
    this.steps.forEach((r, i) => {
      for (const o of r.effects)
        for (const a of Xo(e, o))
          i < this.shown ? n.set(a, !o.enter) : n.has(a) || n.set(a, o.enter);
    });
    for (const [r, i] of n) {
      const o = this.shown >= 0 && i ? "hidden" : "";
      r.style.visibility = o, r.parentElement === e && (r.style.contentVisibility = o);
    }
  }
  reset() {
    this.shown < 0 || (this.shown = -1, this.finishStep());
  }
  playNext() {
    const e = this.slide();
    if (!e || !this.steps.length) return;
    this.active && this.finishStep(), (this.shown < 0 || this.shown >= this.steps.length) && (this.shown = 0, this.paint());
    const { effects: n } = this.steps[this.shown++];
    if (this.motion?.matches || typeof e.animate != "function") {
      this.finishStep();
      return;
    }
    const r = n.flatMap((i) => Xo(e, i).map((o) => {
      const a = Math.min(i.delayMs, 6e4), s = Math.min(i.durationMs, 6e4 - a);
      return o.animate(Op(o, i), { delay: a, duration: s, fill: "forwards" });
    }));
    this.active = r, this.syncControls(), this.motion?.addEventListener("change", this.handleMotionChange), Promise.all(r.map((i) => i.finished)).then(() => {
      this.active === r && this.finishStep();
    }, () => {
    });
  }
  handleMotionChange = () => {
    this.motion?.matches && this.finishStep();
  };
  finishStep = () => {
    this.paint(), this.syncControls(), this.active && (this.active.forEach((e) => e.cancel()), this.active = void 0, this.motion?.removeEventListener("change", this.handleMotionChange), this.onSettled());
  };
}
function Xo(t, e) {
  return e.itemIndexes.flatMap((n) => {
    const r = t.children[n];
    if (!r) return [];
    if (e.chart) {
      const { step: o, seriesIndex: a, categoryIndex: s } = e.chart, l = a === void 0 ? "[data-series-index]" : `[data-series-index="${a}"]`, c = s === void 0 ? "" : `[data-category-index="${s}"]`, d = o === "gridLegend" ? ".pptxv-chart-axis,.pptxv-chart-axis-title,.pptxv-chart-category-label,.pptxv-chart-axis-label,.pptxv-chart-gridline,.pptxv-chart-legend" : `${l}${c}:not(.pptxv-chart-legend-item)`;
      return [...r.querySelectorAll(d)];
    }
    const i = e.paragraphs;
    return i ? Array.from(r.querySelectorAll(":scope > .pptxv-text-frame > .pptxv-paragraph")).slice(i.start, i.end + 1) : [r];
  });
}
function Op(t, e) {
  const n = e.paragraphs || e.chart, r = { visibility: n ? "inherit" : "visible" }, i = { visibility: "hidden" };
  return n || (r.contentVisibility = "visible", i.contentVisibility = "hidden"), e.effect === "appear" ? [e.enter ? r : i] : (e.effect === "fade" ? (r.opacity = t.style.opacity || 1, i.opacity = 0) : (r.clipPath = "inset(0)", i.clipPath = `inset(${$p[e.direction]})`), e.enter ? [i, r] : [r, i]);
}
const Hp = 24, Yo = 8 * 1024 * 1024;
class zp {
  constructor(e, n) {
    this.presentation = e, this.registry = n, this.active = new Set(Object.keys(e.media));
    for (const { slide: r } of e.commentSources ?? [])
      for (const i of Rn(r.items, r.background)) this.reviewMedia.add(i);
  }
  reviewMedia = /* @__PURE__ */ new Set();
  held = /* @__PURE__ */ new Set();
  idle = /* @__PURE__ */ new Map();
  idleBytes = 0;
  visible = /* @__PURE__ */ new Set();
  active;
  update(e) {
    const n = /* @__PURE__ */ new Set();
    for (const r of e)
      for (const i of Rn(r.items, r.background)) n.add(i);
    this.visible = n, this.trim();
  }
  hold(e) {
    const n = Rn(e.items, e.background);
    return this.held.add(n), () => {
      this.held.delete(n), this.trim();
    };
  }
  trim() {
    const e = /* @__PURE__ */ new Set([...this.reviewMedia, ...this.visible]);
    for (const n of this.held) for (const r of n) e.add(r);
    for (const n of e) {
      const r = this.idle.get(n);
      r !== void 0 && (this.idle.delete(n), this.idleBytes -= r);
    }
    for (const n of this.active) {
      if (e.has(n)) continue;
      const r = this.presentation.media[n];
      if (!r) continue;
      const i = r.data.byteLength + (r.preview?.data.byteLength ?? 0);
      i > Yo ? this.evict(n) : (this.idle.set(n, i), this.idleBytes += i);
    }
    for (this.active = e; this.idle.size > Hp || this.idleBytes > Yo; ) {
      const [n, r] = this.idle.entries().next().value;
      this.idle.delete(n), this.idleBytes -= r, this.evict(n);
    }
  }
  evict(e) {
    this.registry.evict(e), delete this.presentation.media[e];
  }
}
class Xp {
  constructor(e, n = {}, r = !0) {
    this.container = e, this.options = {
      width: n.width ?? 0,
      height: n.height ?? 0,
      fit: n.fit ?? "contain",
      initialScale: n.initialScale ?? 1,
      minScale: n.minScale ?? 0.4,
      maxScale: n.maxScale ?? 4,
      virtual: n.virtual ?? !0,
      translate: n.translate ?? ((i) => i)
    }, this.state.fit = this.options.fit, this.state.scale = ee(this.options.initialScale, this.options.minScale, this.options.maxScale), this.root = document.createElement("div"), this.root.className = "pptxv-viewer", this.options.width && (this.root.style.width = `${this.options.width}px`), this.options.height && (this.root.style.height = `${this.options.height}px`), this.scrollArea = document.createElement("div"), this.scrollArea.className = "pptxv-scroll-area", this.speakerNotes = this.createSlidePanel("pptxv-speaker-notes", "Speaker notes"), this.comments = this.createSlidePanel("pptxv-slide-comments", "Comments"), this.animation = new jp(
      this.root.ownerDocument,
      () => this.slideRoots.get(this.state.currentSlide),
      this.options.translate,
      () => this.clearSlideTransition(),
      () => this.flushFontRefresh()
    ), this.root.append(this.scrollArea, this.animation.controls, this.speakerNotes.details, this.comments.details), this.root.addEventListener("click", this.handleLinkClick), this.refreshTranslations(), this.container.innerHTML = "", this.container.appendChild(this.root), this.bindResizeObserver(), this.unbindHostFonts = r ? gc(e.ownerDocument.fonts, (i) => {
      if (!this.presentation) return;
      const o = new Set(i);
      pi(sr(this.presentation)).some((a) => o.has(mc(a.fontFamily))) && this.refreshFonts();
    }) : () => {
    };
  }
  options;
  root;
  scrollArea;
  speakerNotes;
  comments;
  animation;
  unbindTouch = () => {
  };
  unbindHostFonts;
  listeners = {
    rendered: /* @__PURE__ */ new Set(),
    error: /* @__PURE__ */ new Set(),
    slidechange: /* @__PURE__ */ new Set(),
    scalechange: /* @__PURE__ */ new Set(),
    warnings: /* @__PURE__ */ new Set()
  };
  resizeObserver;
  shells = [];
  mountedSlides = /* @__PURE__ */ new Set();
  mountedStages = /* @__PURE__ */ new Map();
  slideRoots = /* @__PURE__ */ new Map();
  loadingSlides = /* @__PURE__ */ new Map();
  readSlideMedia;
  slideMediaCache;
  requestToken = 0;
  fallbackScrollRaf = 0;
  activeAbortController = null;
  mediaRegistry = null;
  presentation = null;
  lastViewedSlide = null;
  navigationSourceSlide = null;
  navigationTargetSlide = null;
  navigationSettleTimer = 0;
  stopSlideTransition;
  pendingSlideTransition;
  releaseTransitionMedia;
  pendingFontRefresh = !1;
  locatedComment;
  commentHighlight;
  commentSource;
  openAttachment;
  state = {
    loading: !1,
    error: null,
    currentSlide: 0,
    slideCount: 0,
    scale: 1,
    fit: "contain",
    warnings: [],
    presentation: null,
    mediaRegistry: null
  };
  async preview(e, n, r, i) {
    this.unbindTouch();
    const o = ++this.requestToken;
    this.activeAbortController?.abort();
    const a = this.activeAbortController = typeof AbortController < "u" ? new AbortController() : null;
    n && a && (n.aborted ? a.abort() : n.addEventListener("abort", () => a.abort(), { once: !0, signal: a.signal })), this.beginLoadingState(), this.openAttachment = i, this.renderLoadingState();
    try {
      const { presentation: s, embeddedFonts: l, readSlideMedia: c } = await ih(e, {
        signal: a?.signal,
        zipEntries: r,
        deferSlideMedia: !!r && this.options.virtual
      });
      if (o !== this.requestToken) return;
      Zt(a?.signal);
      const d = yu(s, l, this.container.ownerDocument, a?.signal);
      this.readSlideMedia = c, this.applyPresentation(s), d && d().then((u) => {
        o !== this.requestToken || a?.signal.aborted || (u ? this.refreshFonts() : this.emit("rendered", this.getState()));
      });
    } catch (s) {
      if (o !== this.requestToken)
        return;
      if (Yp(s)) {
        this.state.loading = !1, this.clearRenderedSlides();
        return;
      }
      const l = s instanceof Error ? s : new Error(String(s));
      this.state.loading = !1, this.state.error = l.message, this.renderErrorState(l.message), this.emit("error", l);
    }
  }
  destroy() {
    this.unbindTouch(), this.unbindHostFonts(), this.requestToken += 1, this.activeAbortController?.abort(), this.activeAbortController = null, this.resizeObserver?.disconnect(), this.mediaRegistry?.destroy(), this.root.removeEventListener("click", this.handleLinkClick);
    for (const e of [this.speakerNotes, this.comments])
      e.details.removeEventListener("toggle", this.handleSlidePanelToggle), e.details.removeEventListener("keydown", this.handleSlidePanelKeydown);
    this.resetSlidePanels(), this.clearRenderedSlides(), this.container.innerHTML = "", this.presentation = null, this.readSlideMedia = void 0, this.slideMediaCache = void 0, this.openAttachment = void 0, this.mediaRegistry = null, this.state.presentation = null, this.state.mediaRegistry = null, this.state.loading = !1, this.state.error = null, this.state.slideCount = 0, this.state.currentSlide = 0, this.state.warnings = [], this.lastViewedSlide = null, this.navigationSourceSlide = null, this.clearNavigationSettleTimer();
  }
  setScale(e) {
    const n = ee(e, this.options.minScale, this.options.maxScale), r = this.state.fit !== "none" || n !== this.state.scale;
    n !== this.state.scale && this.clearSlideTransition(), this.state.fit = "none", this.state.scale = n, r && (this.layoutSlides(), this.emit("scalechange", this.getState()));
  }
  fit(e) {
    const n = e ?? this.state.fit, r = n !== this.state.fit;
    this.state.fit = n, this.applyFitScale(), !(!r && !this.presentation) && (this.layoutSlides(), this.emit("scalechange", this.getState()));
  }
  goToSlide(e) {
    const n = ee(e, 0, Math.max(this.shells.length - 1, 0)), r = this.shells[n];
    if (!r)
      return;
    const i = this.presentation, o = this.state.currentSlide, a = this.slideRoots.has(o), s = n !== o ? Dp(i?.slides[n]?.transition) : void 0, l = Go(), c = s ? "instant" : l;
    this.beginProgrammaticNavigation(c);
    const d = s && l !== "instant" && a && (s.effect !== "cut" || s.throughBlack) && s.durationMs !== 0 ? s : void 0, u = d && i ? this.slideMediaCache?.hold(i.slides[o]) : void 0;
    this.navigationTargetSlide = n, r.scrollIntoView({
      behavior: c,
      block: "start"
    }), this.setCurrentSlide(n);
    const h = this.mountedStages.get(n);
    if (!d || !i || this.presentation !== i || this.state.currentSlide !== n || !h) {
      u?.();
      return;
    }
    this.releaseTransitionMedia = u;
    const f = () => {
      const y = this.slideRoots.get(n);
      if (this.state.currentSlide !== n || this.mountedStages.get(n) !== h || !this.mediaRegistry || !y || typeof y.animate != "function") {
        this.releaseSlideTransition();
        return;
      }
      const x = fi(i.slides[o], i, {
        mediaRegistry: this.mediaRegistry,
        thumbnail: !0,
        translate: this.options.translate
      });
      x.style.transform = y.style.transform, x.style.transformOrigin = "top left", this.stopSlideTransition = Pp(h, y, x, d, this.releaseSlideTransition);
    }, v = this.loadingSlides.get(n)?.ready;
    v ? (this.pendingSlideTransition = f, v.then(() => {
      this.pendingSlideTransition === f && (this.pendingSlideTransition = void 0, f(), this.stopSlideTransition || this.flushFontRefresh());
    })) : f();
  }
  next() {
    this.goToSlide(this.state.currentSlide + 1);
  }
  prev() {
    this.goToSlide(this.state.currentSlide - 1);
  }
  getState() {
    return {
      ...this.state,
      presentation: this.presentation,
      mediaRegistry: this.mediaRegistry
    };
  }
  refreshTranslations() {
    this.animation.syncControls();
    for (const e of [this.speakerNotes, this.comments]) {
      const n = this.options.translate(e.label);
      e.summary.textContent = n, e.body.setAttribute("aria-label", n);
    }
    this.syncSlidePanels(), this.commentSource?.refresh();
    for (const e of this.root.querySelectorAll(".pptxv-item--ole")) Xl(e, this.options.translate);
  }
  on(e, n) {
    return this.listeners[e].add(n), () => {
      this.listeners[e].delete(n);
    };
  }
  emit(e, n) {
    for (const r of this.listeners[e])
      r(n);
  }
  applyPresentation(e) {
    this.mediaRegistry?.destroy(), this.presentation = e, this.lastViewedSlide = null, this.mediaRegistry = new ws(e), this.state.loading = !1, this.state.error = null, this.state.presentation = e, this.state.mediaRegistry = this.mediaRegistry, this.state.slideCount = e.slides.length, this.state.currentSlide = 0, this.state.warnings = e.warnings;
    const n = e.slides.some((o) => o.speakerNotes), r = e.slides.some((o) => o.comments?.length), i = e.slides.some((o) => o.animations?.length);
    this.speakerNotes.details.hidden = !n, this.comments.details.hidden = !r, this.root.classList.toggle("pptxv-viewer--slide-panels", n || r || i), this.animation.select(e.slides[0]?.animations), this.clearRenderedSlides(), this.readSlideMedia && (this.slideMediaCache = new zp(e, this.mediaRegistry)), this.state.fit !== "none" ? this.applyFitScale() : this.state.scale = ee(this.state.scale, this.options.minScale, this.options.maxScale), this.scrollArea.scrollTop = 0, this.renderSlideShells(), this.unbindTouch = yc(this.scrollArea, {
      getScale: () => this.state.scale,
      setScale: (o) => this.setScale(o),
      enabled: () => !this.state.loading && !!this.presentation,
      minScale: this.options.minScale,
      maxScale: this.options.maxScale
    }), this.emit("warnings", e.warnings), this.emit("rendered", this.getState());
  }
  renderLoadingState() {
    this.clearRenderedSlides();
    const e = document.createElement("div");
    e.className = "pptxv-loading", e.textContent = "Loading presentation...", this.scrollArea.appendChild(e);
  }
  renderErrorState(e) {
    this.clearRenderedSlides();
    const n = document.createElement("div");
    n.className = "pptxv-loading pptxv-loading--error", n.textContent = `Unable to load presentation: ${e}`, this.scrollArea.appendChild(n);
  }
  createSlidePanel(e, n) {
    const r = this.container.ownerDocument, i = r.createElement("details");
    i.className = `pptxv-slide-panel ${e}`, i.hidden = !0;
    const o = r.createElement("summary"), a = r.createElement("div");
    return a.className = `pptxv-slide-panel-body ${e}-text`, a.tabIndex = 0, a.dir = "auto", a.setAttribute("role", "region"), i.append(o, a), i.addEventListener("toggle", this.handleSlidePanelToggle), i.addEventListener("keydown", this.handleSlidePanelKeydown), { details: i, summary: o, body: a, label: n };
  }
  syncSlidePanels() {
    const { presentation: e } = this, n = this.state.currentSlide, r = e?.slides[n], i = !this.speakerNotes.details.open || !r ? "" : r.speakerNotes ?? this.options.translate("No speaker notes on this slide.");
    this.speakerNotes.body.textContent !== i && (this.speakerNotes.body.textContent = i, this.speakerNotes.body.scrollTop = 0);
    const o = this.comments.body;
    if (!this.comments.details.open || !r || !e)
      this.clearCommentLocation(), o.replaceChildren();
    else if (r.comments?.length) {
      const a = o.scrollTop;
      o.replaceChildren(Bp(
        o.ownerDocument,
        r.comments,
        this.options.translate,
        (s) => As(s).flatMap((l) => {
          const c = i0(e, n, l);
          if (!c) return [];
          const d = c.source ? l.layout ? "Locate on slide layout" : "Locate on slide master" : "Locate on slide";
          return [{
            label: d,
            opensDialog: !!c.source,
            selected: this.locatedComment?.anchor === l,
            activate: (u) => {
              c.source ? this.openCommentSource(c.source, c, d, u) : this.locateComment(l, c, u);
            }
          }];
        })
      )), o.scrollTop = a;
    } else
      o.textContent = this.options.translate("No comments on this slide.");
  }
  resetSlidePanels() {
    this.clearCommentLocation(), this.animation.select();
    for (const { details: e, body: n } of [this.speakerNotes, this.comments])
      e.open = !1, e.hidden = !0, n.replaceChildren();
    this.root.classList.remove("pptxv-viewer--slide-panels");
  }
  handleSlidePanelKeydown = (e) => {
    const n = e.currentTarget === this.speakerNotes.details ? this.speakerNotes : this.comments;
    e.key !== "Escape" || !n.details.open || (e.preventDefault(), e.stopPropagation(), n.details.open = !1, n.summary.focus());
  };
  handleSlidePanelToggle = (e) => {
    const n = e.currentTarget;
    if (e.target !== n || !this.presentation || n.hidden) return;
    if (n.open) {
      const a = n === this.speakerNotes.details ? this.comments.details : this.speakerNotes.details;
      a.open = !1;
    }
    this.syncSlidePanels();
    const r = this.shells[this.state.currentSlide], i = r?.getBoundingClientRect().top, o = this.state.scale;
    if (this.state.fit !== "none" && this.applyFitScale(), this.state.scale !== o) {
      if (this.layoutSlides(), r && i !== void 0) {
        const a = this.scrollArea.scrollTop + r.getBoundingClientRect().top - i;
        this.scrollArea.scrollTo ? this.scrollArea.scrollTo({ top: a, behavior: "instant" }) : this.scrollArea.scrollTop = a;
      }
      this.emit("scalechange", this.getState());
    } else
      this.syncMountedSlides();
  };
  renderSlideShells() {
    if (this.clearRenderedSlides(), !!this.presentation) {
      if (this.presentation.slides.length === 0) {
        const e = document.createElement("div");
        e.className = "pptxv-loading pptxv-loading--empty", e.textContent = "No slides in presentation.", this.scrollArea.appendChild(e);
        return;
      }
      this.presentation.slides.forEach((e, n) => {
        const r = document.createElement("div");
        r.className = "pptxv-slide-shell", r.dataset.slideIndex = String(n), this.scrollArea.appendChild(r), this.shells.push(r);
      }), this.layoutSlides(), this.bindSlideTracking();
    }
  }
  layoutSlides() {
    this.presentation && (this.presentation.slides.forEach((e, n) => {
      const r = this.shells[n];
      r && (r.style.width = `${e.width * this.state.scale}px`, r.style.minHeight = `${e.height * this.state.scale}px`, r.style.height = `${e.height * this.state.scale}px`);
    }), this.syncMountedSlides(), this.paintCommentLocation(), this.handleFallbackScroll());
  }
  syncMountedSlides() {
    if (!this.presentation || !this.mediaRegistry)
      return;
    const e = /* @__PURE__ */ new Set();
    if (this.options.virtual) {
      e.add(this.state.currentSlide), this.navigationTargetSlide != null && e.add(this.navigationTargetSlide);
      const r = this.getTrackingViewport();
      if (r) {
        let i = this.state.currentSlide;
        const o = this.shells[i]?.getBoundingClientRect();
        o && (o.bottom <= r.top || o.top >= r.bottom) && (i = this.findTrackedSlideIndex() ?? i, e.add(i));
        for (const a of [-1, 1])
          for (let s = i + a; s >= 0 && s < this.shells.length; s += a) {
            const l = this.shells[s].getBoundingClientRect();
            if (l.height <= 0 || l.bottom <= r.top || l.top >= r.bottom) break;
            e.add(s);
          }
      }
    } else
      for (let r = 0; r < this.presentation.slides.length; r += 1)
        e.add(r);
    for (const r of e) {
      if (this.mountedSlides.has(r)) {
        this.updateMountedSlide(r);
        continue;
      }
      this.mountSlide(r);
    }
    for (const r of [...this.mountedSlides])
      e.has(r) || this.unmountSlide(r);
    const { slides: n } = this.presentation;
    this.slideMediaCache?.update(Array.from(this.mountedSlides, (r) => n[r]));
  }
  refreshFonts() {
    if (!this.presentation || this.state.loading) return;
    if (this.pendingSlideTransition || this.stopSlideTransition || this.animation.playing) {
      this.pendingFontRefresh = !0;
      return;
    }
    const e = this.scrollArea.scrollTop, n = this.scrollArea.scrollLeft;
    for (const r of this.slideRoots.keys()) this.renderMountedSlide(r);
    this.scrollArea.scrollTop = e, this.scrollArea.scrollLeft = n, this.animation.paint(), this.paintCommentLocation(), this.commentSource?.refresh(), this.emit("rendered", this.getState());
  }
  mountSlide(e) {
    const n = this.presentation;
    if (!n || !this.mediaRegistry)
      return;
    const r = this.shells[e];
    if (!r)
      return;
    const i = document.createElement("div");
    i.className = "pptxv-slide-stage", r.appendChild(i), this.mountedStages.set(e, i), this.mountedSlides.add(e), this.updateMountedSlide(e);
    const o = n.slides[e], a = this.readSlideMedia ? new AbortController() : void 0, s = a && this.readSlideMedia?.(o, a.signal);
    if (!s || !a) {
      this.renderMountedSlide(e);
      return;
    }
    const l = this.activeAbortController?.signal, c = () => this.mountedStages.get(e) === i && !l?.aborted && !a.signal.aborted, d = (f) => {
      c() && (n.warnings.push(`Unable to load media for slide ${e + 1}: ${f instanceof Error ? f.message : String(f)}`), this.emit("warnings", n.warnings));
    };
    i.setAttribute("aria-busy", "true");
    const u = document.createElement("div");
    u.className = "pptxv-loading", u.textContent = this.options.translate("Loading preview..."), i.appendChild(u);
    const h = s.catch(d).then(() => {
      c() && (this.renderMountedSlide(e), this.state.currentSlide === e && this.animation.paint(), this.paintCommentLocation());
    }).catch(d).finally(() => {
      c() && (i.removeAttribute("aria-busy"), u.isConnected && u.remove(), this.loadingSlides.delete(e));
    });
    this.loadingSlides.set(e, { ready: h, controller: a });
  }
  renderMountedSlide(e) {
    const n = this.presentation, r = this.mediaRegistry, i = this.mountedStages.get(e);
    if (!n || !r || !i) return;
    const o = fi(n.slides[e], n, {
      mediaRegistry: r,
      translate: this.options.translate,
      openAttachment: this.openAttachment
    });
    i.replaceChildren(o), this.slideRoots.set(e, o), this.updateMountedSlide(e);
  }
  updateMountedSlide(e) {
    if (!this.presentation)
      return;
    const n = this.mountedStages.get(e), r = this.slideRoots.get(e), i = this.presentation.slides[e];
    !n || !i || (n.style.width = `${i.width * this.state.scale}px`, n.style.height = `${i.height * this.state.scale}px`, r && (r.style.transform = `scale(${this.state.scale})`, r.style.transformOrigin = "top left"));
  }
  unmountSlide(e) {
    this.loadingSlides.get(e)?.controller.abort(), this.mountedStages.get(e)?.remove(), this.mountedStages.delete(e), this.loadingSlides.delete(e), this.slideRoots.delete(e), this.mountedSlides.delete(e);
  }
  openCommentSource(e, n, r, i) {
    const o = this.presentation;
    if (!o || !this.mediaRegistry || this.commentSource) return;
    const a = this.mediaRegistry, s = this.root.ownerDocument, l = s.createElement("dialog");
    if (l.className = "pptxv-comment-source", typeof l.showModal != "function") return;
    const c = s.createElement("button");
    c.className = "pptxv-comment-locate", c.type = "button", c.autofocus = !0;
    const d = s.createElement("div");
    d.className = "pptxv-slide-stage", d.style.setProperty("--slide-width", `${e.width}px`), d.style.setProperty("--slide-ratio", String(e.width / e.height)), d.style.aspectRatio = `${e.width} / ${e.height}`, l.append(c, d), this.root.append(l);
    const u = () => {
      const b = d.firstElementChild;
      b && (b.style.transform = `scale(${d.getBoundingClientRect().width / e.width})`);
    }, h = typeof ResizeObserver > "u" ? void 0 : new ResizeObserver(u), f = () => {
      l.setAttribute("aria-label", this.options.translate(r)), c.textContent = this.options.translate("Back to document");
    }, v = () => {
      f();
      const b = fi(e, o, { mediaRegistry: a, translate: this.options.translate });
      for (const m of b.querySelectorAll("a"))
        for (const A of ["href", "tabindex", "data-slide-index", "data-slide-action"]) m.removeAttribute(A);
      b.style.transformOrigin = "top left", d.replaceChildren(b), u();
      const w = Io(e, b, n);
      w && b.append(w.element);
    }, y = () => {
      this.commentSource = void 0, h?.disconnect(), l.close(), l.remove();
    }, x = () => {
      y(), (i.isConnected ? i : this.comments.summary).focus({ preventScroll: !0 });
    };
    c.addEventListener("click", x), l.addEventListener("cancel", (b) => {
      b.preventDefault(), x();
    }), this.commentSource = { refresh: v, close: y }, f(), l.showModal(), v(), h?.observe(d);
  }
  locateComment(e, n, r) {
    const { slideIndex: i } = n, o = this.presentation, a = i !== this.state.currentSlide;
    if (this.animation.reset(), this.beginProgrammaticNavigation("instant"), this.navigationTargetSlide = i, this.setCurrentSlide(i), !(o !== this.presentation || i !== this.state.currentSlide || !this.comments.details.open))
      if (this.locatedComment = { anchor: e, location: n }, this.scrollArea.classList.add("pptxv-scroll-area--comment-location"), this.paintCommentLocation(), a) {
        this.commentHighlight || this.shells[i]?.scrollIntoView({ behavior: "instant", block: "start" });
        const s = this.mountedStages.get(i);
        s && (s.tabIndex = -1, s.focus({ preventScroll: !0 }));
      } else
        this.comments.body.querySelector('.pptxv-comment-locate[aria-pressed="true"]')?.setAttribute("aria-pressed", "false"), r.setAttribute("aria-pressed", "true");
  }
  paintCommentLocation() {
    if (!this.locatedComment) return;
    this.commentHighlight?.remove(), this.commentHighlight = void 0;
    const { location: e } = this.locatedComment, n = this.presentation?.slides[e.slideIndex], r = this.slideRoots.get(e.slideIndex);
    if (!n || !r) return;
    const i = Io(n, r, e);
    if (!i) return;
    this.commentHighlight = i.element, r.appendChild(i.element);
    const o = this.scrollArea, a = o.getBoundingClientRect(), s = r.getBoundingClientRect(), { left: l, top: c, right: d, bottom: u } = i.bounds, h = (b, w, m, A, k) => {
      const E = b + Math.min(w - b, k) / 2;
      return A - m <= k ? (m + A) / 2 : ee(E, m + k / 2, A - k / 2);
    }, f = h(l, d, s.left, s.right, o.clientWidth), v = h(c, u, s.top, s.bottom, o.clientHeight), y = o.scrollLeft + f - a.left - o.clientLeft - o.clientWidth / 2, x = o.scrollTop + v - a.top - o.clientTop - o.clientHeight / 2;
    o.scrollTo ? o.scrollTo({ left: y, top: x, behavior: "instant" }) : (o.scrollLeft = y, o.scrollTop = x);
  }
  clearCommentLocation() {
    this.commentSource?.close(), this.locatedComment && (this.locatedComment = void 0, this.commentHighlight?.remove(), this.commentHighlight = void 0, this.scrollArea.classList.remove("pptxv-scroll-area--comment-location"));
  }
  bindResizeObserver() {
    typeof ResizeObserver > "u" || (this.resizeObserver = new ResizeObserver(() => {
      this.presentation && this.state.fit !== "none" && (this.applyFitScale(), this.layoutSlides());
    }), this.resizeObserver.observe(this.root));
  }
  bindSlideTracking() {
    this.scrollArea.removeEventListener("scroll", this.handleFallbackScroll), this.scrollArea.addEventListener("scroll", this.handleFallbackScroll, { passive: !0 });
    for (const e of ["wheel", "touchstart", "pointerdown"])
      this.scrollArea.removeEventListener(e, this.handleNavigationInterruption), this.scrollArea.addEventListener(e, this.handleNavigationInterruption, { passive: !0 });
    typeof window < "u" && (window.removeEventListener("scroll", this.handleFallbackScroll), window.removeEventListener("resize", this.handleFallbackScroll), window.addEventListener("scroll", this.handleFallbackScroll, { passive: !0 }), window.addEventListener("resize", this.handleFallbackScroll, { passive: !0 }));
  }
  handleFallbackScroll = () => {
    this.fallbackScrollRaf || (this.fallbackScrollRaf = requestAnimationFrame(() => {
      this.fallbackScrollRaf = 0, this.syncCurrentSlideToViewport();
    }));
  };
  handleNavigationInterruption = () => {
    this.clearSlideTransition(), this.navigationTargetSlide != null && (this.navigationSourceSlide = null, this.clearNavigationSettleTimer(), this.handleFallbackScroll());
  };
  syncCurrentSlideToViewport() {
    if (this.navigationTargetSlide != null) {
      this.syncMountedSlides();
      return;
    }
    const e = this.findTrackedSlideIndex();
    e != null && this.setCurrentSlide(e);
  }
  findTrackedSlideIndex() {
    if (!this.shells.length)
      return null;
    const e = this.getTrackingViewport();
    if (!e)
      return null;
    let n = null, r = -1, i = Number.POSITIVE_INFINITY, o = 0, a = Number.POSITIVE_INFINITY;
    const s = /* @__PURE__ */ new Map(), l = (h) => {
      let f = s.get(h);
      return f || (f = this.shells[h].getBoundingClientRect(), s.set(h, f)), f;
    };
    let c = 0, d = this.shells.length, u = !1;
    for (; c < d; ) {
      const h = Math.floor((c + d) / 2), f = l(h);
      if (!Number.isFinite(f.top) || !Number.isFinite(f.height) || f.height <= 0) {
        u = !0;
        break;
      }
      f.bottom <= e.top ? c = h + 1 : d = h;
    }
    for (let h = u ? 0 : Math.max(0, c - 1); h < this.shells.length; h++) {
      const f = l(h);
      if (!Number.isFinite(f.top) || !Number.isFinite(f.height) || f.height <= 0)
        continue;
      const v = f.top + f.height / 2, y = Math.abs(v - e.center);
      y < a && (a = y, o = h);
      const x = Math.max(f.top, e.top), w = Math.min(f.bottom, e.bottom) - x;
      if (w <= 0) {
        if (!u && f.top >= e.bottom) break;
        continue;
      }
      const m = w / f.height, A = x + w / 2, k = Math.abs(A - e.center);
      (m > r + 1e-4 || Math.abs(m - r) <= 1e-4 && k < i) && (n = h, r = m, i = k);
    }
    return n ?? o;
  }
  getTrackingViewport() {
    const e = this.scrollArea.getBoundingClientRect();
    if (!Number.isFinite(e.top) || !Number.isFinite(e.bottom))
      return null;
    const n = typeof window < "u" && (window.innerHeight || document.documentElement.clientHeight) || e.height, r = Math.max(e.top, 0), i = Math.min(e.bottom, n);
    return i <= r ? null : {
      top: r,
      bottom: i,
      center: r + (i - r) / 2
    };
  }
  handleLinkClick = (e) => {
    const n = e.target instanceof Element ? e.target.closest("[data-slide-index], [data-slide-action]") : null;
    if (!(n instanceof HTMLAnchorElement))
      return;
    const r = n.dataset.slideAction;
    if (r)
      switch (e.preventDefault(), r) {
        case "next":
          this.next();
          return;
        case "previous":
          this.prev();
          return;
        case "first":
          this.goToSlide(0);
          return;
        case "last":
          this.goToSlide(Math.max((this.presentation?.slides.length ?? 1) - 1, 0));
          return;
        case "lastViewed":
          this.lastViewedSlide != null && this.goToSlide(this.lastViewedSlide);
          return;
        default:
          return;
      }
    const i = Number(n.dataset.slideIndex);
    Number.isFinite(i) && (e.preventDefault(), this.goToSlide(i));
  };
  setCurrentSlide(e) {
    if (e === this.state.currentSlide) {
      this.syncMountedSlides();
      return;
    }
    this.clearSlideTransition();
    const n = this.state.scale, r = this.state.currentSlide;
    this.lastViewedSlide = this.navigationSourceSlide ?? r, this.animation.select(this.presentation?.slides[e]?.animations), this.state.currentSlide = e, this.clearCommentLocation(), this.speakerNotes.body.scrollTop = 0, this.comments.body.scrollTop = 0, this.syncSlidePanels(), this.state.fit !== "none" ? (this.applyFitScale(), this.layoutSlides()) : this.syncMountedSlides(), this.emit("slidechange", this.getState()), this.state.scale !== n && this.emit("scalechange", this.getState());
  }
  beginProgrammaticNavigation(e = Go()) {
    if (this.clearSlideTransition(), this.navigationSourceSlide = this.state.currentSlide, this.clearNavigationSettleTimer(), typeof window > "u")
      return;
    const n = e === "smooth" ? 700 : 50;
    this.navigationSettleTimer = window.setTimeout(() => {
      this.navigationSettleTimer = 0, this.navigationSourceSlide = null, this.navigationTargetSlide = null, this.syncCurrentSlideToViewport();
    }, n);
  }
  clearNavigationSettleTimer() {
    this.navigationTargetSlide = null, this.navigationSettleTimer && (clearTimeout(this.navigationSettleTimer), this.navigationSettleTimer = 0);
  }
  clearSlideTransition() {
    !this.pendingSlideTransition && !this.stopSlideTransition || (this.pendingSlideTransition = void 0, this.stopSlideTransition?.(), this.releaseSlideTransition());
  }
  releaseSlideTransition = () => {
    this.stopSlideTransition = void 0, this.releaseTransitionMedia?.(), this.releaseTransitionMedia = void 0, this.flushFontRefresh();
  };
  flushFontRefresh() {
    if (this.pendingFontRefresh) {
      this.pendingFontRefresh = !1;
      const e = this.presentation;
      queueMicrotask(() => {
        this.presentation === e && this.refreshFonts();
      });
    }
  }
  applyFitScale() {
    if (!this.presentation?.slides.length)
      return;
    const e = this.presentation.slides[this.state.currentSlide] ?? this.presentation.slides[0], n = Math.max(this.scrollArea.clientWidth - 24, 120), r = Math.max(this.scrollArea.clientHeight - 24, 120), i = n / e.width, o = Math.min(i, r / e.height), a = ee(
      this.state.fit === "width" ? i : o,
      this.options.minScale,
      this.options.maxScale
    );
    a !== this.state.scale && this.clearSlideTransition(), this.state.scale = a;
  }
  beginLoadingState() {
    this.readSlideMedia = void 0, this.slideMediaCache = void 0, this.mediaRegistry?.destroy(), this.mediaRegistry = null, this.presentation = null, this.resetSlidePanels(), this.lastViewedSlide = null, this.navigationSourceSlide = null, this.clearNavigationSettleTimer(), this.state.loading = !0, this.state.error = null, this.state.presentation = null, this.state.mediaRegistry = null, this.state.currentSlide = 0, this.state.slideCount = 0, this.state.warnings = [];
  }
  clearRenderedSlides() {
    this.clearSlideTransition(), this.clearNavigationSettleTimer(), this.navigationSourceSlide = null, this.fallbackScrollRaf && (cancelAnimationFrame(this.fallbackScrollRaf), this.fallbackScrollRaf = 0), this.scrollArea.removeEventListener("scroll", this.handleFallbackScroll);
    for (const e of ["wheel", "touchstart", "pointerdown"])
      this.scrollArea.removeEventListener(e, this.handleNavigationInterruption);
    typeof window < "u" && (window.removeEventListener("scroll", this.handleFallbackScroll), window.removeEventListener("resize", this.handleFallbackScroll)), this.shells = [], this.mountedSlides.clear(), this.mountedStages.clear();
    for (const { controller: e } of this.loadingSlides.values()) e.abort();
    this.loadingSlides.clear(), this.slideRoots.clear(), this.scrollArea.innerHTML = "";
  }
}
function Yp(t) {
  return t instanceof Error && t.name === "AbortError";
}
function Go() {
  return typeof window > "u" || typeof window.matchMedia != "function" ? "smooth" : window.matchMedia("(prefers-reduced-motion: reduce)").matches ? "instant" : "smooth";
}
const Cn = (t) => t?.trim().toLowerCase() ?? "";
class Gp {
  constructor(e, n = {}) {
    this.host = e, this.viewer = new Xp(e, Wp(n), !1), this.unsubscribeViewerEvents = [
      this.viewer.on("rendered", (r) => {
        this.emit("rendered", this.toState(r)), this.emit("statechange", this.toState(r));
      }),
      this.viewer.on("error", (r) => {
        this.emit("error", r), this.emit("statechange", this.getState());
      }),
      this.viewer.on("slidechange", (r) => {
        this.emit("statechange", this.toState(r));
      }),
      this.viewer.on("scalechange", (r) => {
        this.emit("statechange", this.toState(r));
      }),
      this.viewer.on("warnings", () => {
        this.emit("warnings", this.getState().warnings);
      })
    ], this.fontLoading = xc(this, e.ownerDocument, n);
  }
  viewer;
  fontPresentation = null;
  fontAnalysis = Hr([]);
  fontLoading;
  listeners = {
    loading: /* @__PURE__ */ new Set(),
    rendered: /* @__PURE__ */ new Set(),
    error: /* @__PURE__ */ new Set(),
    statechange: /* @__PURE__ */ new Set(),
    warnings: /* @__PURE__ */ new Set()
  };
  unsubscribeViewerEvents;
  async load(e, n) {
    this.fontLoading.reset(n.signal, n.route?.targetFormat ?? n.descriptor.extension ?? "pptx");
    const r = this.viewer.preview(e, n.signal, n.zipEntries, n.openAttachment);
    this.emit("loading", this.getState()), this.emit("statechange", this.getState()), await r;
  }
  destroy() {
    this.fontLoading.destroy();
    for (const e of this.unsubscribeViewerEvents)
      e();
    this.viewer.destroy(), this.fontPresentation = null, this.fontAnalysis = Hr([]);
  }
  getState() {
    return this.toState(this.viewer.getState());
  }
  getFontReferences() {
    const e = this.activeEmbeddedFamilies();
    return vc(sr(this.fontPresentation), !0).filter((n) => !e?.has(Cn(n.fontFamily)));
  }
  refreshFontLayout() {
    this.fontLoading.refresh();
  }
  refreshTranslations() {
    this.viewer.refreshTranslations();
  }
  refreshFonts(e) {
    if (!this.fontPresentation) return;
    const n = sr(this.fontPresentation);
    bc(n, e.references);
    const r = this.activeEmbeddedFamilies(), i = r?.size ? pi(n).filter((s) => r.has(Cn(s.fontFamily))).map((s) => ({ ...s, embedded: !0 })) : [], o = or(this.fontPresentation)?.declared, a = e.references.map((s) => o?.has(Cn(s.fontFamily)) ? { ...s, embedded: !0 } : s);
    this.fontAnalysis = wc({ ...e, references: [...a, ...i] }, this.host.ownerDocument), (e.loaded.length || e.relayout) && this.viewer.refreshFonts?.(), this.emit("warnings", this.getState().warnings), this.emit("statechange", this.getState());
  }
  activeEmbeddedFamilies() {
    const e = or(this.fontPresentation);
    return e?.loading ? e.declared : e?.loaded;
  }
  toState(e) {
    const n = or(e.presentation);
    if (e.presentation !== this.fontPresentation) {
      this.fontPresentation = e.presentation;
      const r = pi(sr(e.presentation)).map((i) => n?.declared.has(Cn(i.fontFamily)) ? { ...i, embedded: !0 } : i);
      this.fontAnalysis = Hr(
        r,
        this.host.ownerDocument
      );
    }
    return {
      ...Up(e),
      fonts: this.fontAnalysis.fonts.map((r) => ({
        ...r,
        classification: r.classification ? { ...r.classification } : void 0,
        ...n?.loaded.has(Cn(r.fontFamily)) ? { status: "available", source: "embedded" } : {}
      })),
      warnings: [.../* @__PURE__ */ new Set([...e.warnings, ...this.fontAnalysis.warnings])]
    };
  }
  on(e, n) {
    return this.listeners[e].add(n), () => {
      this.listeners[e].delete(n);
    };
  }
  setScale(e) {
    this.viewer.setScale(e);
  }
  fit(e) {
    this.viewer.fit(lc(e));
  }
  async fullscreen() {
    const e = document.fullscreenElement;
    if (e === this.host && document.exitFullscreen) {
      await document.exitFullscreen();
      return;
    }
    !e && this.host.requestFullscreen && await this.host.requestFullscreen();
  }
  goToPage(e) {
    this.viewer.goToSlide(e);
  }
  next() {
    this.viewer.next();
  }
  prev() {
    this.viewer.prev();
  }
  emit(e, n) {
    for (const r of this.listeners[e])
      r(n);
  }
}
function Zp() {
  return {
    id: "pptx",
    family: "paged",
    supports: (t) => t.trim().replace(/^\./, "").toLowerCase() === "pptx",
    createSession: (t, e) => new Gp(t, e)
  };
}
function Up(t) {
  const e = t.presentation?.slides[t.currentSlide];
  return {
    loading: t.loading,
    error: t.error,
    title: e?.title,
    ...e?.speakerNotes ? { speakerNotes: e.speakerNotes } : {},
    ...e?.comments?.length ? { comments: e.comments } : {},
    ...e?.transition ? { slideTransition: e.transition } : {},
    ...e?.animations?.length ? { slideAnimations: e.animations } : {},
    family: "paged",
    warnings: t.warnings,
    capabilities: {
      zoom: !0,
      fit: !0,
      paged: !0,
      thumbnails: !0,
      fullscreen: !0,
      download: !0
    },
    pageIndex: t.currentSlide,
    pageCount: t.slideCount,
    scale: t.scale,
    fit: t.fit
  };
}
function Wp(t) {
  return {
    fit: lc(t.fit),
    initialScale: t.initialScale,
    minScale: t.minScale,
    maxScale: t.maxScale,
    virtual: t.virtual,
    translate: t.translate
  };
}
function lc(t) {
  if (t === "contain" || t === "width" || t === "none")
    return t;
  if (t === "height")
    return "contain";
}
export {
  Gp as PptxPreviewSession,
  Xp as PptxViewer,
  Zp as createPptxPreviewDriver,
  fi as renderSlideToElement,
  Up as toPagedPreviewState
};
