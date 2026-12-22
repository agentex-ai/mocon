async function Jn(t, e = {}) {
  if (Jt(e.signal), typeof t == "string") {
    const r = await fetch(t, {
      signal: e.signal
    });
    if (Jt(e.signal), !r.ok)
      throw new Error(`Failed to fetch PPTX source: ${r.status} ${r.statusText}`);
    const n = await r.arrayBuffer();
    return Jt(e.signal), new Uint8Array(n);
  }
  if (ArrayBuffer.isView(t))
    return new Uint8Array(t.buffer, t.byteOffset, t.byteLength).slice();
  if (Vu(t))
    return new Uint8Array(t);
  if (Ju(t)) {
    const r = await t.arrayBuffer();
    return Jt(e.signal), new Uint8Array(r);
  }
  throw new Error("Unsupported PPTX source type.");
}
function Jt(t) {
  if (t?.aborted)
    throw Yu();
}
function Yu() {
  try {
    return new DOMException("The operation was aborted.", "AbortError");
  } catch {
    const t = new Error("The operation was aborted.");
    return t.name = "AbortError", t;
  }
}
function Vu(t) {
  return t instanceof ArrayBuffer || Object.prototype.toString.call(t) === "[object ArrayBuffer]" || Object.prototype.toString.call(t) === "[object SharedArrayBuffer]";
}
function Ju(t) {
  return typeof t == "object" && t !== null && typeof t.arrayBuffer == "function" && typeof t.size == "number";
}
function me(t) {
  return t.trim().replace(/^['"]+|['"]+$/g, "");
}
function Ye(t) {
  const e = me(t);
  switch (e) {
    case "等线":
      return "DengXian";
    case "等线 Light":
    case "等线 light":
      return "DengXian Light";
    case "宋体":
      return "SimSun";
    case "黑体":
      return "SimHei";
    case "微软雅黑":
      return "Microsoft YaHei";
    case "楷体":
      return "KaiTi";
    case "仿宋":
      return "FangSong";
    case "游ゴシック":
      return "Yu Gothic";
    case "游ゴシック Light":
    case "游ゴシック light":
      return "Yu Gothic Light";
    case "맑은 고딕":
      return "Malgun Gothic";
    default:
      return e;
  }
}
function Zn(t) {
  if (typeof t != "string" || !/^[\da-f]{20}$/i.test(t.trim())) return;
  const e = t.trim().match(/../g).map((r) => Number.parseInt(r, 16));
  return e[0] >= 2 && e[0] <= 5 ? e : void 0;
}
function Dc(t) {
  const e = Zn(t);
  if (!e) return {};
  const r = { panose: t.trim().toUpperCase() };
  if (r.style = { 2: "text", 3: "handwriting", 4: "decorative", 5: "symbol" }[e[0]], e[0] !== 5) {
    const n = { 2: 100, 3: 200, 4: 300, 5: 400, 6: 400, 7: 600, 8: 700, 9: 800, 10: 900, 11: 950 };
    n[e[2]] && (r.weight = n[e[2]]);
  }
  if (e[0] === 2) {
    e[1] >= 2 && e[1] <= 10 ? r.serif = !0 : e[1] >= 11 && e[1] <= 15 && (r.serif = !1), e[3] >= 2 && e[3] <= 9 && (r.monospace = e[3] === 9);
    const n = { 5: 125, 6: 75, 7: 150, 8: 62.5 };
    n[e[3]] && (r.stretch = n[e[3]]);
  }
  return r;
}
const Zu = ["Liberation Serif", "Tinos", "Times New Roman", "Times", "Noto Serif", "Georgia", "serif"], Ja = ["Arial", "Liberation Sans", "Arimo", "Helvetica Neue", "Noto Sans", "sans-serif"], Ku = ["Cascadia Mono", "Consolas", "Liberation Mono", "Courier New", "Menlo", "Noto Sans Mono", "monospace"], Qu = ["Segoe Print", "Bradley Hand", "Comic Sans MS", "Chalkboard SE", "cursive"], tf = ["Papyrus", "Copperplate", "fantasy"], Za = ["Songti SC", "SimSun", "STSong", "Noto Serif CJK SC", "Source Han Serif SC", "serif"], ef = ["PingFang SC", "Microsoft YaHei", "Noto Sans CJK SC", "Source Han Sans SC", "sans-serif"], Ka = {
  "cjk-sc": "Noto Sans Mono CJK SC",
  "cjk-tc": "Noto Sans Mono CJK TC",
  japanese: "Noto Sans Mono CJK JP",
  korean: "Noto Sans Mono CJK KR"
}, Oc = /* @__PURE__ */ new Map([
  ["times new roman", ["Liberation Serif", "Tinos", "Times"]],
  ["arial", ["Liberation Sans", "Arimo"]],
  ["courier new", ["Liberation Mono", "Cousine", "Courier"]],
  ["calibri", ["Carlito"]],
  ["cambria", ["Caladea"]],
  ["aptos", ["Aptos", "Calibri", "Carlito"]]
]), rf = [
  [/^serif$/i, { serif: !0, style: "text" }],
  [/^sans-serif$/i, { serif: !1, style: "text" }],
  [/^monospace$/i, { monospace: !0, style: "text" }],
  [/^cursive$/i, { style: "handwriting" }],
  [/^fantasy$/i, { style: "decorative" }],
  [/^(?:times new roman|times|georgia|cambria|caladea|tinos|liberation serif|palatino(?: linotype)?|book antiqua|garamond|baskerville|noto serif)$/i, { serif: !0, monospace: !1, style: "text", script: "latin" }],
  [/^(?:arial|helvetica(?: neue)?|calibri(?: light)?|carlito|aptos(?: display| narrow)?|segoe ui|verdana|tahoma|roboto|arimo|liberation sans|noto sans)$/i, { serif: !1, monospace: !1, style: "text", script: "latin" }],
  [/^(?:arial narrow|roboto condensed|noto sans condensed)$/i, { serif: !1, monospace: !1, style: "text", script: "latin", stretch: 75 }],
  [/^(?:courier(?: new)?|consolas|cascadia (?:mono|code)|menlo|monaco|liberation mono|cousine|roboto mono|noto sans mono)$/i, { monospace: !0, style: "text", script: "latin" }],
  [/^(?:simsun|nsimsun|songti sc|stsong|noto serif(?: cjk)? sc|source han serif sc)$/i, { serif: !0, style: "text", script: "cjk-sc" }],
  [/^(?:simhei|microsoft yahei|pingfang sc|dengxian(?: light)?|noto sans(?: cjk)? sc|source han sans sc)$/i, { serif: !1, style: "text", script: "cjk-sc" }],
  [/^(?:kaiti|stkaiti|fangsong|stfangsong)$/i, { serif: !0, style: "handwriting", script: "cjk-sc" }],
  [/^(?:mingliu|pmingliu|songti tc|noto serif(?: cjk)? tc)$/i, { serif: !0, style: "text", script: "cjk-tc" }],
  [/^(?:microsoft jhenghei|pingfang tc|noto sans(?: cjk)? tc)$/i, { serif: !1, style: "text", script: "cjk-tc" }],
  [/^(?:yu mincho|ms pmincho|hiragino mincho pron|noto serif(?: cjk)? jp)$/i, { serif: !0, style: "text", script: "japanese" }],
  [/^(?:yu gothic(?: ui| light)?|meiryo|ms pgothic|hiragino sans|noto sans(?: cjk)? jp)$/i, { serif: !1, style: "text", script: "japanese" }],
  [/^(?:batang|applemyungjo|noto serif(?: cjk)? kr)$/i, { serif: !0, style: "text", script: "korean" }],
  [/^(?:malgun gothic|apple sd gothic neo|noto sans(?: cjk)? kr)$/i, { serif: !1, style: "text", script: "korean" }],
  [/^(?:comic sans ms|segoe print|bradley hand|chalkboard se|chalkboard)$/i, { style: "handwriting", script: "latin" }],
  [/^(?:papyrus|copperplate|algerian|jokerman)$/i, { style: "decorative", script: "latin" }],
  [/^impact$/i, { serif: !1, style: "text", script: "latin" }],
  [/^(?:wingdings(?: [23])?|webdings|symbol|segoe ui symbol|apple symbols|noto sans symbols(?: 2)?)$/i, { style: "symbol" }],
  [/^(?:segoe ui emoji|apple color emoji|noto(?: color)? emoji|twemoji mozilla)$/i, { style: "symbol", script: "emoji" }],
  [
    /^(?:cambria math|stix(?: two)? math|xits math|latin modern math|libertinus math|asana math|noto sans math|fira math)$/i,
    { style: "text", script: "math" }
  ]
];
function ar(t, e = {}) {
  const r = Ye(t), n = r.replace(/\b(?:extra[- ]?light|ultra[- ]?light|semi[- ]?bold|demi[- ]?bold|extra[- ]?bold|ultra[- ]?bold|very condensed|extra condensed|condensed|narrow|expanded|extended|wide|thin|hairline|light|regular|medium|bold|black|heavy|italic|oblique)\b/gi, " ").replace(/\s+/g, " ").trim(), o = rf.find(([l]) => l.test(r) || l.test(n))?.[1], i = o ? { weight: 400, stretch: 100, ...o } : {};
  let a = o ? "known" : "unknown";
  o || (/\b(?:mono(?:space)?|typewriter|courier|code)\b/i.test(r) && (i.monospace = !0), /\bsans(?:[ -]serif)?\b/i.test(r) ? i.serif = !1 : /\bserif\b/i.test(r) && (i.serif = !0), /\b(?:script|handwriting|handwritten|brush|calligraphy)\b/i.test(r) ? i.style = "handwriting" : /\b(?:decorative|ornamental|fantasy)\b/i.test(r) && (i.style = "decorative"), Object.keys(i).length && (a = "name"));
  const s = {};
  /\b(?:extra[- ]?bold|ultra[- ]?bold)\b/i.test(r) ? s.weight = 800 : /\b(?:semi[- ]?bold|demi[- ]?bold)\b/i.test(r) ? s.weight = 600 : /\b(?:black|heavy)\b/i.test(r) ? s.weight = 900 : /\bbold\b/i.test(r) ? s.weight = 700 : /\b(?:extra[- ]?light|ultra[- ]?light)\b/i.test(r) ? s.weight = 200 : /\b(?:thin|hairline)\b/i.test(r) ? s.weight = 100 : /\blight\b/i.test(r) ? s.weight = 300 : /\bmedium\b/i.test(r) && (s.weight = 500), /\b(?:very condensed|extra condensed)\b/i.test(r) ? s.stretch = 62.5 : /\b(?:condensed|narrow)\b/i.test(r) ? s.stretch = 75 : /\b(?:expanded|extended|wide)\b/i.test(r) && (s.stretch = 125), Object.keys(s).length && a === "unknown" && (a = "name");
  const c = Object.fromEntries(Object.entries(e).filter(([, l]) => l !== void 0));
  Zn(e.panose) ? c.panose = e.panose.trim().toUpperCase() : delete c.panose;
  for (const [l, d, u] of [["weight", 1, 1e3], ["stretch", 1, 1e3], ["averageWidth", Number.MIN_VALUE, 100]]) {
    const f = c[l];
    (typeof f != "number" || !Number.isFinite(f) || f < d || f > u) && delete c[l];
  }
  return { ...i, ...s, ...Dc(e.panose), ...c, evidence: Object.keys(c).length ? "metadata" : a };
}
function mi(t, e) {
  const n = { ...{
    1: { serif: !0, style: "text" },
    roman: { serif: !0, style: "text" },
    2: { serif: !1, style: "text" },
    swiss: { serif: !1, style: "text" },
    3: { monospace: !0, style: "text" },
    modern: { monospace: !0, style: "text" },
    4: { style: "handwriting" },
    script: { style: "handwriting" },
    5: { style: "decorative" },
    decorative: { style: "decorative" }
  }[String(t).toLowerCase()] };
  return e === "fixed" ? n.monospace = !0 : e === "variable" && (n.monospace = !1), n;
}
function qi(t, e) {
  const r = Ye(t).toLowerCase(), n = ar(t, e);
  let o = [];
  if (n.script === "emoji") o = ["Segoe UI Emoji", "Apple Color Emoji", "Noto Color Emoji", "Noto Emoji", "emoji"];
  else if (n.script === "math") o = ["Cambria Math", "STIX Two Math", "Latin Modern Math", "Noto Sans Math", "math"];
  else {
    if (n.style === "symbol") return [];
    n.monospace ? o = Ka[n.script ?? ""] ? [Ka[n.script], "monospace"] : Ku : n.script === "cjk-sc" ? o = n.style === "handwriting" ? ["KaiTi", "STKaiti", "FangSong", "STFangsong", ...Za] : n.serif ? Za : ef : n.script === "cjk-tc" ? o = n.serif ? ["Songti TC", "MingLiU", "Noto Serif CJK TC", "serif"] : ["PingFang TC", "Microsoft JhengHei", "Noto Sans CJK TC", "sans-serif"] : n.script === "japanese" ? o = n.serif ? ["Yu Mincho", "Hiragino Mincho ProN", "Noto Serif CJK JP", "serif"] : ["Yu Gothic", "Meiryo", "Hiragino Sans", "Noto Sans CJK JP", "sans-serif"] : n.script === "korean" ? o = n.serif ? ["Batang", "AppleMyungjo", "Noto Serif CJK KR", "serif"] : ["Malgun Gothic", "Apple SD Gothic Neo", "Noto Sans CJK KR", "sans-serif"] : n.style === "handwriting" ? o = Qu : n.style === "decorative" ? o = tf : n.serif === !0 ? o = Zu : n.serif === !1 && (o = n.stretch !== void 0 && n.stretch < 90 ? ["Arial Narrow", "Roboto Condensed", "Noto Sans Condensed", ...Ja] : Ja);
  }
  const i = (Oc.get(r) ?? []).filter((a) => {
    const s = ar(a);
    return ["monospace", "serif", "style", "script"].every((c) => n[c] === void 0 || s[c] === void 0 || n[c] === s[c]);
  });
  return [.../* @__PURE__ */ new Set([...i, ...o])].filter((a) => a.toLowerCase() !== r);
}
function nf(t, e, r = []) {
  const n = xr(t), o = n.flatMap((i) => qi(i, typeof e == "function" ? e(i) : e));
  return [.../* @__PURE__ */ new Set([...n, ...r, ...o])].map((i) => /^(?:serif|sans-serif|monospace|system-ui|cursive|fantasy|emoji|math)$/i.test(i) ? i : `"${i.replace(/["\\]/g, "\\$&")}"`).join(", ");
}
function Qa(t) {
  return t === "emoji" || t === "math";
}
function Kn(t, e) {
  const r = ar(t.fontFamily ?? "", t.traits), n = Qa(r.script);
  if (r.style === "symbol" && !n) return [];
  const o = /* @__PURE__ */ new Set();
  for (const s of t.text ?? "") {
    const c = s.codePointAt(0);
    if (c > 32 && !(c >= 127 && c <= 159) && c !== 8205 && !(c >= 65024 && c <= 65039) && !(c >= 917760 && c <= 917999) && o.add(c), o.size === 256) break;
  }
  const i = Oc.get(Ye(t.fontFamily ?? "").toLowerCase()) ?? [], a = [];
  for (const s of e) {
    const c = ar(s.fontFamily, s.traits);
    if (r.monospace === !0 && c.monospace !== !0 || ["handwriting", "decorative", "symbol"].includes(r.style ?? "") && c.style !== r.style || (n || Qa(c.script)) && r.script !== c.script || ["monospace", "serif", "style", "script"].some((p) => r[p] !== void 0 && c[p] !== void 0 && r[p] !== c[p])) continue;
    const l = s.coverage;
    if (l && o.size && [...o].some((p) => !l.some(([g, v]) => p >= g && p <= v))) continue;
    let d = 0;
    const u = [];
    for (const p of ["monospace", "serif", "style", "script"])
      r[p] !== void 0 && r[p] === c[p] && (d += p === "monospace" || p === "script" ? 20 : 10, u.push(p));
    r.weight !== void 0 && c.weight !== void 0 && (d += 15 - Math.min(30, Math.abs(r.weight - c.weight) / 25), u.push("weight")), r.stretch !== void 0 && c.stretch !== void 0 && (d += 25 - Math.min(50, Math.abs(r.stretch - c.stretch)), u.push("stretch")), r.averageWidth && c.averageWidth && (d += 25 - Math.min(50, Math.abs(Math.log(c.averageWidth / r.averageWidth)) * 60), u.push("average-width"));
    const f = Zn(r.panose), h = Zn(c.panose);
    if (f && h && f[0] === 2 && h[0] === 2) {
      const p = [9, 10, 11, 15, 13, 7];
      let g = !1;
      for (let v = 4; v < 10; v++)
        f[v] < 2 || h[v] < 2 || f[v] > p[v - 4] || h[v] > p[v - 4] || (d += 4 - Math.min(8, Math.abs(f[v] - h[v])), g = !0);
      g && u.push("PANOSE");
    }
    i.some((p) => p.toLowerCase() === s.fontFamily.toLowerCase()) && (d += 30, u.push("compatible-metrics"));
    const m = l && o.size ? "matched" : "unknown";
    m === "matched" && (d += 40, u.push("glyph-coverage")), u.length && a.push({ candidate: s, score: d, reasons: u, coverage: m });
  }
  return a.sort((s, c) => +(c.coverage === "matched") - +(s.coverage === "matched") || c.score - s.score);
}
function xr(t) {
  const e = [];
  let r = "", n = !1, o = 0;
  for (let i = 0; i <= t.length; i++) {
    const a = t[i];
    if (n) {
      n = !1;
      continue;
    }
    if (a === "\\") {
      n = !0;
      continue;
    }
    if (r) {
      a === r && (r = "");
      continue;
    }
    if (a === '"' || a === "'") {
      r = a;
      continue;
    }
    if (a === "," || i === t.length) {
      const s = me(t.slice(o, i));
      s && !/[()\x00-\x1f]/.test(s) && e.push(s), o = i + 1;
    }
  }
  return e;
}
const of = /[\p{Script=Han}\p{Script_Extensions=Hiragana}\p{Script_Extensions=Katakana}\p{Script=Hangul}\p{Script=Bopomofo}\p{Script=Yi}\u3000-\u303f\uff01-\uff60\uffe0-\uffe6]/u, af = /[\p{Script_Extensions=Arabic}\p{Script_Extensions=Hebrew}\p{Script=Syriac}\p{Script=Thaana}\p{Script=Nko}\p{Script=Adlam}\p{Script=Devanagari}\p{Script=Bengali}\p{Script=Gurmukhi}\p{Script=Gujarati}\p{Script=Oriya}\p{Script=Tamil}\p{Script=Telugu}\p{Script=Kannada}\p{Script=Malayalam}\p{Script=Sinhala}\p{Script=Thai}\p{Script=Lao}\p{Script=Tibetan}\p{Script=Myanmar}\p{Script=Khmer}\p{Script=Mongolian}]/u, sf = /[\p{Mark}\p{Format}]/u, cf = /[\p{Letter}\p{Number}]/u;
function Gi(t, e) {
  const r = e?.scriptFonts;
  if (!r?.eastAsia && !r?.complex) return [{ text: t, face: e }];
  const n = r.latin ?? e, o = [];
  let i, a = 0, s = 0;
  for (const c of t) {
    const l = sf.test(c) ? void 0 : of.test(c) ? r.eastAsia ?? n : af.test(c) ? r.complex ?? n : cf.test(c) ? n : void 0;
    l && l !== i && (i && o.push({ text: t.slice(a, s), face: i }), i && (a = s), i = l), s += c.length;
  }
  return o.push({ text: t.slice(a), face: i ?? n }), o;
}
const zc = /* @__PURE__ */ new WeakMap(), Yi = (t) => zc.get(t) ?? t.fontFamily, ts = (t, e, r = "normal") => JSON.stringify([t.toLowerCase(), e, r]);
function Vi(t, e) {
  const r = (n) => {
    for (const o of n?.paragraphs ?? [])
      o.bullet && e(o.bullet), o.runs.forEach((i) => e(i));
  };
  for (const n of t) for (const o of n.items)
    o.kind === "text" || o.kind === "shape" ? r(o.textFrame) : o.kind === "table" ? (r(o.caption?.textFrame), o.cells.forEach((i) => r(i.textFrame)), r(o.captionBelow)) : o.kind === "chart" && lf(o, e);
}
function lf(t, e) {
  const r = () => "0123456789-.,%+Ee", n = (u, f, h = !1) => {
    const m = u?.fontFamily ? u : t.textStyle;
    m && e(m, f, h);
  }, o = (u, f) => {
    const h = u?.fontFamily || u?.scriptFonts ? u : t.textStyle;
    if (!h) return;
    if (!h.scriptFonts?.eastAsia && !h.scriptFonts?.complex) {
      n(h, () => df(f()));
      return;
    }
    const m = /* @__PURE__ */ new Map();
    for (const p of f())
      for (const { text: g, face: v } of Gi(p, h)) {
        if (!v?.fontFamily || !g) continue;
        const x = m.get(v) ?? "";
        if (x.length < Dr) {
          const y = x ? x + " " : "";
          m.set(v, y + g.slice(0, Dr - y.length));
        }
      }
    for (const [p, g] of m) e(p, () => g, !1);
  }, i = (u, f, h) => {
    if (f?.length)
      for (const m of f) for (const p of m)
        p.text && n(p.fontFamily ? p : h, () => p.text, !0);
    else u && n(h, () => u, !0);
  };
  i(t.title, t.titleLines, t.titleStyle);
  const a = t.chartType === "pie" || t.chartType === "doughnut", s = function* (u, f) {
    for (let h = 0; h < u; h++) {
      const m = t.categories[h];
      yield f ? m || String(h + 1) : m ?? String(h + 1);
    }
  }, c = function* () {
    for (const u of t.series) yield u.name;
  };
  if (t.legendPosition !== "none" && t.series.length && o(t.legendStyle, a ? () => s(t.series[0].values.length, !0) : c), a) return;
  const l = t.chartType === "scatter" || t.chartType === "bubble";
  !l && !t.categoryAxis?.hidden && t.categoryAxis?.date?.tickLabelPosition !== "none" && o(t.categoryAxis?.textStyle, () => s(t.series.reduce(
    (u, f) => Math.max(u, f.values.length),
    Math.max(t.categories.length, 1)
  ), !1)), !t.valueAxis?.hidden && (!l || t.valueAxis?.tickLabelPosition !== "none") && o(t.valueAxis?.textStyle, () => [r()]), l && !t.xValueAxis?.hidden && t.xValueAxis?.tickLabelPosition !== "none" && o(t.xValueAxis?.textStyle, () => [r()]), t.secondaryValueAxis && !t.secondaryValueAxis.hidden && o(t.secondaryValueAxis.textStyle, () => [r()]);
  for (const u of [l ? t.xValueAxis : t.categoryAxis, t.valueAxis, t.secondaryValueAxis])
    u?.title && !u.hidden && i(u.title.text, u.title.lines, u.title.textStyle);
  const d = t.chartType === "combo" ? new Set(t.plotGroups?.flatMap((u) => u.chartType === "column" ? u.seriesIndices : [])) : void 0;
  t.chartType === "line" || t.chartType === "area" || l || t.series.forEach((u, f) => {
    (!d || d.has(f)) && u.dataLabels?.showValue && u.values.some((h) => h != null) && o(u.dataLabels.textStyle, () => [r()]);
  });
}
const Dr = 4096;
function df(t) {
  let e = "";
  for (const r of t) {
    if (e.length >= Dr) break;
    r && (e += (e ? " " : "") + r.slice(0, Dr - e.length));
  }
  return e.slice(0, Dr);
}
function uf(t, e = !1) {
  const r = [], n = /* @__PURE__ */ new Map(), o = /* @__PURE__ */ new Map();
  return Vi(t, (i, a, s = !0) => {
    const c = Yi(i);
    if (!c) return;
    let l = o.get(c);
    if (!l) {
      const g = c.toLowerCase();
      l = n.get(g), l || n.set(g, l = /* @__PURE__ */ new Map()), o.set(c, l);
    }
    const d = i.bold === void 0 ? void 0 : i.bold ? 700 : 400, u = i.italic ? "italic" : "normal", f = (d === void 0 ? 0 : d === 400 ? 2 : 4) + (i.italic ? 1 : 0);
    let h = l.get(f);
    h || (h = { fontFamily: c, traits: d ? { weight: d } : void 0, fontStyle: u, text: "", ...e ? { textComplete: !0 } : {} }, l.set(f, h), r.push(h));
    const m = Dr - h.text.length, p = m > 0 ? a?.() ?? i.text ?? i.char : void 0;
    h.textComplete && (!s || p === void 0 || p.length > m) && (h.textComplete = !1), p && (h.text += p.slice(0, m));
  }), r;
}
function ff(t, e) {
  const r = new Map(e.filter((o) => o.fontFamily).map((o) => [ts(o.fontFamily, o.traits?.weight, o.fontStyle), o.resolvedFontFamily])), n = new Map(e.filter((o) => o.fontFamily && o.traits?.weight === void 0 && o.fontStyle === void 0).map((o) => [o.fontFamily.toLowerCase(), o.resolvedFontFamily]));
  Vi(t, (o) => {
    const i = Yi(o);
    if (!i) return;
    zc.set(o, i);
    const a = ts(i, o.bold === void 0 ? void 0 : o.bold ? 700 : 400, o.italic ? "italic" : "normal");
    o.fontFamily = (r.has(a) ? r.get(a) : n.get(i.toLowerCase())) ?? i;
  });
}
const $o = /^(serif|sans-serif|monospace|system-ui|ui-serif|ui-sans-serif|ui-monospace|ui-rounded|cursive|fantasy|emoji|math|fangsong)$/i, hf = {
  text: "BESbswy1234567890汉字かな한글",
  emoji: "❤♥⚙⛅✈⏱0123😀🧪",
  math: "BESδ∫∑√ℝ𝛼𝔻123"
};
function gi(t) {
  const e = /* @__PURE__ */ new Map(), r = /* @__PURE__ */ new Map(), n = (o) => {
    if (!o) return;
    let i = r.get(o);
    if (!i) {
      const a = me(o);
      r.set(o, i = { key: a.toLowerCase(), reference: { fontFamily: a } });
    }
    i.key && e.set(i.key, i.reference);
  };
  return Vi(t, (o) => n(Yi(o))), [...e.values()];
}
function br(t, e = typeof document > "u" ? void 0 : document, r = {}) {
  const n = /* @__PURE__ */ new Map(), o = /* @__PURE__ */ new Map(), i = /* @__PURE__ */ new Map();
  let a;
  const s = (u, f) => {
    try {
      if (a === void 0 && (a = e?.createElement("canvas").getContext("2d") ?? null), !a) return;
      a.font = `normal 400 32px ${u}`;
      const h = a.measureText(hf[f]).width;
      return Number.isFinite(h) && h > 0 ? h : void 0;
    } catch {
      return;
    }
  }, c = /* @__PURE__ */ new Map(), l = (u, f) => {
    if (r.availableFamilies?.has(u.toLowerCase())) return !0;
    if (r.ignoreFamily?.(u)) return !1;
    const h = `${f}:${u.toLowerCase()}`;
    if (i.has(h)) return i.get(h);
    if (u.includes(",") || /[\x00-\x1f\x7f]/.test(u)) return;
    if ($o.test(u)) return e ? !0 : void 0;
    let m = !1;
    const p = /* @__PURE__ */ new Set([u, Ye(u)]);
    for (const g of ["monospace", "serif", "sans-serif"]) {
      const v = `${f}:${g}`;
      c.has(v) || c.set(v, s(g, f));
      const x = c.get(v);
      for (const y of p) {
        const S = s(`${pf(y)}, ${g}`, f);
        if (S == null || x == null) m = void 0;
        else if (Math.abs(S - x) > 0.1)
          return i.set(h, !0), !0;
      }
    }
    return i.set(h, m), m;
  };
  for (const u of t) {
    const f = me(u.fontFamily ?? "") || void 0, h = u.fontFile?.trim() || void 0;
    if (!f && !h) continue;
    let m = me(u.resolvedFontFamily ?? "") || void 0, p = m ?? f;
    const g = u.browserUnsupported || /\.shx$/i.test(h ?? ""), v = f ?? "";
    let x = o.get(v);
    x || o.set(v, x = /* @__PURE__ */ new Map());
    let y = x.get(u.traits);
    y || (y = ar(v, u.traits), x.set(u.traits, y));
    const S = y.script, F = S === "emoji" || S === "math" ? S : "text";
    let k = p && (!g || m) ? l(p, F) : void 0, M, C, R;
    if (r.substitute && k === !1 && f && !m && !g && !u.embedded) {
      const X = /* @__PURE__ */ new Map();
      for (const ot of qi(f, u.traits)) X.set(ot.toLowerCase(), { fontFamily: ot });
      for (const ot of r.candidates ?? []) X.set(ot.fontFamily.toLowerCase(), ot);
      const Z = Kn(u, [...X.values()]).find((ot) => !$o.test(ot.candidate.fontFamily) && l(ot.candidate.fontFamily, F) === !0);
      if (Z) {
        m = p = Z.candidate.fontFamily, k = !0, C = Z.score, R = Z.coverage, M = y.monospace ? "monospace" : y.style === "handwriting" ? "handwriting" : y.style === "decorative" ? "decorative" : F !== "text" ? F : y.serif === !0 ? "serif" : y.serif === !1 ? "sans-serif" : "similar-traits";
        const ot = Z.reasons.filter((K) => ["weight", "stretch", "average-width", "PANOSE", "glyph-coverage"].includes(K));
        ot.length && (M += `, ${ot.join(", ")}`);
      }
    }
    let N = "unknown", T = u.source ?? "unknown";
    g && !m ? (N = "unsupported", T = "fallback") : k === !1 && !u.embedded ? (N = "missing", T = "fallback") : k === !0 && (N = m && (g || m.toLowerCase() !== f?.toLowerCase()) ? "substituted" : "available", T = M ? "fallback" : u.source ?? ($o.test(p) ? "fallback" : "environment"));
    const q = {
      fontFamily: f,
      fontFile: h,
      styleName: u.styleName,
      resolvedFontFamily: m,
      status: N,
      source: T,
      classification: y,
      substitutionReason: M,
      matchScore: C,
      coverage: R,
      embedded: u.embedded
    }, z = JSON.stringify([f?.toLowerCase(), h?.toLowerCase(), u.styleName, m?.toLowerCase(), T, y, u.embedded]);
    n.has(z) || n.set(z, { ...q, classification: { ...y } });
  }
  const d = [...n.values()];
  return { fonts: d, warnings: Ji(d) };
}
function Ji(t) {
  const e = /* @__PURE__ */ new Map(), r = (n) => {
    const o = n.toLowerCase();
    e.has(o) || e.set(o, n);
  };
  for (const n of t) {
    const o = n.fontFamily ?? n.fontFile;
    o && (n.status === "unsupported" ? r(`Font "${o}" cannot be rendered directly by the browser; fallback fonts may change layout.`) : n.status === "missing" ? r(`Font "${n.resolvedFontFamily ?? o}" was not detected; fallback fonts may change layout.`) : n.status === "substituted" && r(n.substitutionReason ? `Font "${o}" is automatically substituted with "${n.resolvedFontFamily}" (${n.substitutionReason}); text layout may differ.` : `Font "${o}" is mapped to "${n.resolvedFontFamily}"; text layout may differ.`));
  }
  return [...e.values()];
}
function pf(t) {
  return `"${t.replace(/["\\]/g, "\\$&")}"`;
}
const Hc = /* @__PURE__ */ new WeakMap();
function mf(t) {
  const e = JSON.parse(new TextDecoder().decode(t));
  if (!e || typeof e != "object" || Array.isArray(e)) throw new Error("Invalid font subset index.");
  const r = Object.entries(e);
  if (!r.length || r.length > 160) throw new Error("Invalid font subset count.");
  return r.reverse().map(([n, o]) => {
    const i = /^\[(\d{1,3})\]$/.exec(n)?.[1] ?? n;
    if (!/^(?:\d{1,3}|[a-z][a-z0-9-]{0,31})$/.test(i) || typeof o != "string" || !o)
      throw new Error("Invalid font subset entry.");
    const a = o.split(",").map((s) => {
      const c = /^U\+([0-9a-f]{1,6})(?:-([0-9a-f]{1,6}))?$/i.exec(s.trim());
      if (!c) throw new Error("Invalid font subset range.");
      const l = parseInt(c[1], 16), d = parseInt(c[2] ?? c[1], 16);
      if (d < l || d > 1114111) throw new Error("Invalid font subset range.");
      return [l, d];
    });
    return { name: i, unicodeRange: o, coverage: a };
  });
}
function gf(t) {
  const e = t.text;
  if (!t.textComplete || !e || e.length > 4096 || /[\p{Mark}\p{Format}\p{Emoji_Modifier}\p{Regional_Indicator}\u1100-\u11ff\ua960-\ua97f\ud7b0-\ud7ff]/u.test(e)) return;
  const r = /* @__PURE__ */ new Set();
  for (const n of e)
    /[\p{White_Space}\p{Control}]/u.test(n) || r.add(n.codePointAt(0));
  return r.size ? r : void 0;
}
function yf(t, e) {
  const r = /* @__PURE__ */ new Set();
  for (const n of e) {
    const o = t.find((i) => i.coverage.some(([a, s]) => a <= n && n <= s));
    if (!o || (r.add(o), r.size > 6)) return;
  }
  return t.filter((n) => r.has(n)).reverse();
}
const xf = "5.2.6", vf = ["https://cdn.jsdelivr.net/npm", "https://unpkg.com"], bf = [[0, 255], [305, 305], [338, 339], [699, 700], [710, 710], [730, 730], [732, 732], [772, 772], [776, 776], [809, 809], [8192, 8303], [8364, 8364], [8482, 8482], [8593, 8593], [8595, 8595], [8722, 8722], [8725, 8725], [65279, 65279], [65533, 65533]];
function wf(t = {}) {
  const e = t.mirrors ?? vf;
  return [
    ["carlito", "Carlito", "latin", { serif: !1, script: "latin" }],
    ["caladea", "Caladea", "latin", { serif: !0, script: "latin" }],
    ["arimo", "Arimo", "latin", { serif: !1, script: "latin" }],
    ["tinos", "Tinos", "latin", { serif: !0, script: "latin" }],
    ["cousine", "Cousine", "latin", { monospace: !0, script: "latin" }],
    ["noto-sans", "Noto Sans", "latin", { serif: !1, script: "latin" }],
    ["noto-serif", "Noto Serif", "latin", { serif: !0, script: "latin" }],
    ["noto-sans-mono", "Noto Sans Mono", "latin", { monospace: !0, script: "latin" }],
    ["noto-sans-sc", "Noto Sans SC", "chinese-simplified", { serif: !1, script: "cjk-sc" }],
    ["noto-sans-tc", "Noto Sans TC", "chinese-traditional", { serif: !1, script: "cjk-tc" }],
    ["noto-sans-jp", "Noto Sans JP", "japanese", { serif: !1, script: "japanese" }],
    ["noto-sans-kr", "Noto Sans KR", "korean", { serif: !1, script: "korean" }],
    ["noto-serif-sc", "Noto Serif SC", "chinese-simplified", { serif: !0, script: "cjk-sc" }],
    ["noto-serif-tc", "Noto Serif TC", "chinese-traditional", { serif: !0, script: "cjk-tc" }],
    ["noto-serif-jp", "Noto Serif JP", "japanese", { serif: !0, script: "japanese" }],
    ["noto-serif-kr", "Noto Serif KR", "korean", { serif: !0, script: "korean" }],
    ["noto-color-emoji", "Noto Color Emoji", "emoji", { style: "symbol", script: "emoji" }, { version: "5.3.2", weights: [400] }],
    ["noto-emoji", "Noto Emoji", "emoji", { style: "symbol", script: "emoji" }, { version: "5.3.2", weights: [400, 700] }],
    ["stix-two-math", "STIX Two Math", "latin", { style: "text", script: "math" }, { version: "5.3.0", weights: [400] }],
    ["noto-sans-math", "Noto Sans Math", "latin", { style: "text", script: "math" }, { version: "5.3.0", weights: [400] }]
  ].map(([n, o, i, a, s]) => {
    const c = s?.version ?? xf, l = `@fontsource/${n}@${c}`, d = a.script === "latin" && n !== "noto-sans-mono" ? ["normal", "italic"] : ["normal"], u = (h) => e.map((m) => ({ url: `${m.replace(/\/$/, "")}/${l}/${h}` })), f = i !== "latin" ? {
      packageId: n,
      sources: u("unicode.json"),
      requiresSvg: n === "noto-color-emoji"
    } : void 0;
    return {
      id: n,
      version: c,
      license: `https://cdn.jsdelivr.net/npm/${l}/LICENSE`,
      fonts: (s?.weights ?? [400, 700]).flatMap((h) => d.map((m) => {
        const p = {
          id: `${n}-${i}-${h}-${m}`,
          fontFamily: o,
          traits: { style: "text", monospace: !1, stretch: 100, ...a, weight: h },
          coverage: a.script === "latin" ? bf : void 0,
          descriptors: { weight: String(h), style: m },
          sources: u(`files/${n}-${i}-${h}-${m}.woff2`)
        };
        return f && Hc.set(p, f), p;
      }))
    };
  });
}
const Zi = /* @__PURE__ */ new WeakSet(), de = (t) => me(t ?? "").toLowerCase();
function Uc(t) {
  Zi.add(t);
}
function es(t) {
  const e = /* @__PURE__ */ new Set();
  return t?.forEach?.((r) => {
    r.status === "loaded" && !Zi.has(r) && e.add(de(r.family));
  }), e;
}
function Xc(t, e) {
  const r = /* @__PURE__ */ new WeakSet();
  let n = !1;
  t?.forEach?.((s) => {
    s.status === "loaded" && r.add(s);
  });
  const o = (s) => {
    if (n) return;
    const c = /* @__PURE__ */ new Set();
    for (const l of s)
      l.status !== "loaded" || Zi.has(l) || r.has(l) || (r.add(l), c.add(de(l.family)));
    c.size && e([...c]);
  }, i = (s) => o(s.fontfaces ?? []), a = () => {
    t?.ready?.then((s) => {
      const c = [];
      s.forEach((l) => c.push(l)), o(c);
    }).catch(() => {
    });
  };
  return t?.addEventListener?.("loading", a), t?.addEventListener?.("loadingdone", i), t?.status === "loading" && a(), () => {
    n = !0, t?.removeEventListener?.("loading", a), t?.removeEventListener?.("loadingdone", i);
  };
}
const Sf = {}, rs = /* @__PURE__ */ new WeakMap(), yi = /* @__PURE__ */ new WeakMap(), fn = () => new DOMException("Font loading aborted.", "AbortError"), ye = (t) => {
  if (t.aborted) throw fn();
}, Le = (t, e, r, n) => Number.isFinite(t) ? Math.max(r, Math.min(n, t)) : e;
function Yr(t, e) {
  return e.aborted ? Promise.reject(fn()) : new Promise((r, n) => {
    const o = () => {
      e.removeEventListener("abort", o), n(fn());
    };
    e.addEventListener("abort", o, { once: !0 }), t.then((i) => {
      e.removeEventListener("abort", o), r(i);
    }, (i) => {
      e.removeEventListener("abort", o), n(i);
    });
  });
}
function Ff(t, e) {
  return new Promise((r, n) => {
    const o = () => {
      clearTimeout(i), e.removeEventListener("abort", o), n(fn());
    }, i = setTimeout(() => {
      e.removeEventListener("abort", o), r();
    }, t);
    e.addEventListener("abort", o, { once: !0 }), e.aborted && o();
  });
}
class Af {
  constructor(e, r) {
    this.document = e, this.options = r, this.assets = (r.packs ?? wf()).flatMap((n) => n.fonts);
  }
  entries = /* @__PURE__ */ new Map();
  routes = /* @__PURE__ */ new Map();
  origins = /* @__PURE__ */ new Map();
  subsetIndexes = /* @__PURE__ */ new WeakMap();
  subsetRequests = /* @__PURE__ */ new WeakMap();
  subsetAssets = /* @__PURE__ */ new WeakMap();
  assets;
  async acquire(e, r) {
    ye(r);
    let n = this.entries.get(e);
    if (!n) {
      const s = new AbortController();
      n = { users: 0, controller: s, promise: void 0 };
      const c = n;
      c.promise = this.load(e, s.signal).then((l) => (ye(s.signal), Uc(l), this.document.fonts.add(l), this.trackManagedFace(e, 1), c.face = l, l)), this.entries.set(e, n);
    }
    n.users++;
    const o = n;
    let i = !1;
    const a = () => {
      i || (i = !0, r.removeEventListener("abort", a), --o.users === 0 && (o.controller.abort(), o.face && (this.document.fonts.delete(o.face), this.trackManagedFace(e, -1)), this.entries.get(e) === o && this.entries.delete(e)));
    };
    r.addEventListener("abort", a, { once: !0 });
    try {
      return await Yr(o.promise, r), ye(r), { asset: e, release: a };
    } catch (s) {
      throw a(), s;
    }
  }
  trackManagedFace(e, r) {
    let n = yi.get(this.document);
    n || yi.set(this.document, n = /* @__PURE__ */ new Map());
    const o = e.fontFamily.toLowerCase(), i = (n.get(o) ?? 0) + r;
    i ? n.set(o, i) : n.delete(o);
  }
  async acquireSubsets(e, r, n) {
    const o = Hc.get(e);
    if (!o || this.entries.has(e)) return;
    const i = this.document.defaultView;
    if (o.requiresSvg && !(i?.CSS ?? globalThis.CSS)?.supports?.("font-tech(color-SVG)")) return;
    const a = gf(r);
    if (!a) return;
    ye(n);
    const s = new AbortController(), c = () => s.abort();
    n.addEventListener("abort", c, { once: !0 });
    const l = setTimeout(c, Math.min(6e3, Le(this.options.budgetMs, 12e3, 10, 6e4) / 2)), d = [];
    try {
      const u = await this.readSubsetIndex(o, s.signal), f = yf(u, a);
      if (!f) return;
      let h = this.subsetAssets.get(e);
      h || this.subsetAssets.set(e, h = /* @__PURE__ */ new Map());
      for (const m of f) {
        let p = h.get(m.name);
        if (!p) {
          const { weight: g, style: v } = e.descriptors ?? {}, x = `files/${o.packageId}-${m.name}-${g}-${v}.woff2`;
          p = {
            id: `${e.id}:${m.name}`,
            fontFamily: e.fontFamily,
            traits: e.traits,
            coverage: m.coverage,
            descriptors: { ...e.descriptors, unicodeRange: m.unicodeRange },
            sources: o.sources.map((y) => ({ ...y, url: y.url.replace(/unicode\.json$/, x) }))
          }, h.set(m.name, p);
        }
        d.push(await this.acquire(p, s.signal));
      }
      return ye(s.signal), d;
    } catch {
      d.forEach((u) => u.release()), ye(n);
      return;
    } finally {
      clearTimeout(l), n.removeEventListener("abort", c);
    }
  }
  async readSubsetIndex(e, r) {
    ye(r);
    const n = this.subsetIndexes.get(e);
    if (n) return n;
    let o = this.subsetRequests.get(e);
    if (!o) {
      const i = new AbortController(), a = Date.now() + Math.min(1500, Le(this.options.timeoutMs, 4e3, 10, 3e4)), s = Math.floor(Le(this.options.maxAttempts, 2, 1, 2)), c = this.loadFromSources(
        e.sources,
        i.signal,
        a,
        256 * 1024,
        s,
        (l) => mf(l)
      ).then((l) => (ye(i.signal), this.subsetIndexes.set(e, l), l));
      o = { users: 0, controller: i, promise: c }, this.subsetRequests.set(e, o);
    }
    o.users++;
    try {
      return await Yr(o.promise, r);
    } finally {
      --o.users === 0 && (o.controller.abort(), this.subsetRequests.delete(e));
    }
  }
  async load(e, r) {
    const n = this.document.defaultView?.FontFace ?? globalThis.FontFace;
    if (!n || !this.document.fonts?.add) throw new Error("FontFace API unavailable.");
    const o = Date.now() + Le(this.options.budgetMs, 12e3, 10, 6e4), i = Math.floor(Le(this.options.maxAttempts, 3, 1, 8)), a = Le(this.options.maxFontBytes, 16 * 1024 * 1024, 1024, 64 * 1024 * 1024);
    if (e.data) {
      if (e.data.byteLength > a) throw new Error("Font exceeds size limit.");
      const s = e.data instanceof Uint8Array ? e.data.slice().buffer : e.data.slice(0);
      return this.decode(n, e, s, r, o);
    }
    return this.loadFromSources(
      e.sources ?? [],
      r,
      o,
      a,
      i,
      (s, c) => this.decode(n, e, s, c, o)
    );
  }
  async loadFromSources(e, r, n, o, i, a) {
    const s = e.flatMap((l) => {
      try {
        const d = new URL(l.url, this.document.baseURI);
        return /^https?:$/i.test(d.protocol) ? [{ ...l, url: d.href }] : [];
      } catch {
        return [];
      }
    });
    let c = 0;
    for (; c < i && (ye(r), !(!s.length || Date.now() >= n)); ) {
      const l = Date.now(), d = s.filter((f) => this.health(f).retryAt <= l).sort((f, h) => (f.priority ?? 0) - (h.priority ?? 0) || this.cost(f) - this.cost(h));
      if (!d.length) {
        const f = Math.min(...s.map((h) => this.health(h).retryAt)) - l;
        if (f >= n - l) break;
        await Ff(f, r);
        continue;
      }
      const u = c + 1 < i ? d.slice(0, 2) : d.slice(0, 1);
      try {
        return await this.raceRoutes(u, r, async (f, h) => (c++, this.request(f, h, n, o, a)));
      } catch {
        ye(r);
      }
    }
    throw new Error("Font sources could not be loaded.");
  }
  raceRoutes(e, r, n) {
    return new Promise((o, i) => {
      let a = !1, s = 0, c = 0;
      const l = [];
      let d;
      const u = () => {
        clearTimeout(d), r.removeEventListener("abort", f);
      }, f = () => {
        a || (a = !0, u(), l.forEach((m) => m.controller.abort()), i(fn()));
      }, h = () => {
        if (a || s >= e.length) return;
        const m = e[s++], p = new AbortController(), g = { source: m, controller: p, started: Date.now() };
        l.push(g), n(m, p.signal).then((v) => {
          if (!a) {
            a = !0, u();
            for (const x of l) if (x !== g) {
              if (!x.controller.signal.aborted) {
                const y = this.health(x.source);
                y.latency = Math.max(y.latency ?? 0, Date.now() - x.started), this.origins.set(new URL(x.source.url).origin, y.latency);
              }
              x.controller.abort();
            }
            o(v);
          }
        }, (v) => {
          a || (c++, s < e.length ? (clearTimeout(d), h()) : c === s && (a = !0, u(), i(v)));
        });
      };
      if (r.addEventListener("abort", f, { once: !0 }), r.aborted) {
        f();
        return;
      }
      h(), e.length > 1 && (d = setTimeout(h, Le(this.options.hedgeDelayMs, 200, 0, 5e3)));
    });
  }
  async request(e, r, n, o, i) {
    const a = Date.now(), s = new AbortController(), c = () => s.abort();
    r.addEventListener("abort", c, { once: !0 });
    const l = setTimeout(c, Math.min(n - a, Le(this.options.timeoutMs, 4e3, 10, 3e4)));
    let d = 0;
    try {
      const u = await Yr(fetch(e.url, {
        signal: s.signal,
        mode: "cors",
        credentials: e.credentials ?? "omit",
        headers: e.headers,
        cache: "force-cache",
        referrerPolicy: "no-referrer"
      }), s.signal);
      if (!u.ok) {
        const g = u.headers.get("Retry-After");
        throw g && (d = /^\d+(?:\.\d+)?$/.test(g) ? Number(g) * 1e3 : Math.max(0, Date.parse(g) - Date.now())), [401, 403, 404, 410].includes(u.status) && (d = Math.max(d || 0, 3e5)), u.body?.cancel().catch(() => {
        }), new Error("Font source returned an error.");
      }
      if (Number(u.headers.get("Content-Length")) > o)
        throw u.body?.cancel().catch(() => {
        }), new Error("Font exceeds size limit.");
      const f = await Yr(kf(u, o, s.signal), s.signal), h = await i(f, s.signal);
      ye(r);
      const m = this.health(e), p = Math.max(1, Date.now() - a);
      return m.latency = m.latency === void 0 ? p : m.latency * 0.7 + p * 0.3, this.origins.set(new URL(e.url).origin, m.latency), m.failures = 0, m.retryAt = 0, h;
    } catch (u) {
      ye(r);
      const f = this.health(e), h = Le(this.options.backoffMs, 500, 1, 3e4), m = Le(this.options.maxBackoffMs, 3e4, h, 3e5);
      throw f.failures = Math.min(f.failures + 1, 10), f.retryAt = Date.now() + Math.max(
        Number.isFinite(d) ? d : 0,
        Math.min(m, h * 2 ** (f.failures - 1)) * (0.75 + Math.random() * 0.5)
      ), u;
    } finally {
      clearTimeout(l), r.removeEventListener("abort", c), s.abort();
    }
  }
  async decode(e, r, n, o, i) {
    const a = new AbortController(), s = () => a.abort();
    o.addEventListener("abort", s, { once: !0 });
    const c = setTimeout(s, Math.max(0, Math.min(i - Date.now(), Le(this.options.timeoutMs, 4e3, 10, 3e4))));
    try {
      ye(o);
      const l = new e(r.fontFamily, n, { display: "swap", ...r.descriptors });
      return await Yr(l.load(), a.signal), ye(o), l;
    } finally {
      clearTimeout(c), o.removeEventListener("abort", s);
    }
  }
  health(e) {
    const r = JSON.stringify([e.url, e.credentials, e.headers]);
    let n = this.routes.get(r);
    return n || this.routes.set(r, n = { failures: 0, retryAt: 0 }), n;
  }
  cost(e) {
    const r = new URL(e.url).origin === new URL(this.document.baseURI).origin, n = this.health(e);
    return (n.latency ?? this.origins.get(new URL(e.url).origin) ?? (r ? 500 : 1500)) + n.failures * 5e3;
  }
}
async function kf(t, e, r) {
  if (!t.body?.getReader) {
    const s = await t.arrayBuffer();
    if (!s.byteLength || s.byteLength > e) throw new Error("Invalid font response size.");
    return s;
  }
  const n = t.body.getReader(), o = [], i = () => {
    n.cancel().catch(() => {
    });
  };
  r.addEventListener("abort", i, { once: !0 });
  let a = 0;
  try {
    for (; ; ) {
      const { value: l, done: d } = await n.read();
      if (d) break;
      if (a += l.byteLength, a > e) throw new Error("Font exceeds size limit.");
      o.push(l);
    }
    if (!a) throw new Error("Empty font response.");
    const s = new Uint8Array(a);
    let c = 0;
    for (const l of o)
      s.set(l, c), c += l.byteLength;
    return s.buffer;
  } catch (s) {
    throw n.cancel().catch(() => {
    }), s;
  } finally {
    r.removeEventListener("abort", i), n.releaseLock();
  }
}
function Wc(t, e, r) {
  const n = r.fontLoading === !0 ? Sf : r.fontLoading || void 0;
  if (!t.refreshFonts) return { reset() {
  }, refresh() {
  }, destroy() {
  } };
  let o;
  if (n) {
    let T = rs.get(e);
    T || rs.set(e, T = /* @__PURE__ */ new WeakMap()), o = T.get(n), o || T.set(n, o = new Af(e, n));
  }
  let i = new AbortController(), a = !1, s = !1, c = !1;
  const l = /* @__PURE__ */ new Set(), d = [], u = [], f = /* @__PURE__ */ new Map(), h = /* @__PURE__ */ new Map(), m = /* @__PURE__ */ new Set();
  let p = !1, g = [], v, x;
  const y = (T) => JSON.stringify([T.fontFamily, T.fontFile, T.styleName, T.traits, T.fontStyle]), S = (T) => t.getFontReferences?.() ?? (T.fonts ?? []).map((q) => ({ ...q, traits: q.classification })), F = (T) => yi.get(e)?.has(T.toLowerCase()) ?? !1, k = (T, q) => {
    if (x = q, v?.(), v = void 0, i.abort(), i = new AbortController(), d.splice(0).forEach((z) => z.release()), u.length = 0, l.clear(), f.clear(), h.clear(), m.clear(), p = !1, g = [], s = !1, T) {
      const z = () => {
        i.abort(), d.splice(0).forEach((X) => X.release());
      };
      T.addEventListener("abort", z, { once: !0 }), v = () => T.removeEventListener("abort", z), T.aborted && z();
    }
  }, M = () => {
    c || a || (c = !0, queueMicrotask(() => {
      c = !1, C();
    }));
  }, C = async () => {
    if (a || s || i.signal.aborted) return;
    const T = t.getState();
    if (T.loading || T.error) return;
    const q = i.signal, z = S(T);
    let X = p;
    if (!X && m.size) {
      const O = new Set(z.map((Q) => de(Q.fontFamily)));
      X = z.some((Q) => m.has(de(Q.fontFamily)) || m.has(de(h.get(y(Q)))) || m.has(de(f.get(y(Q))?.resolvedFontFamily ?? Q.resolvedFontFamily))) || (T.fonts ?? []).some((Q) => O.has(de(Q.fontFamily)) && m.has(de(Q.resolvedFontFamily)));
    }
    p = !1, m.clear();
    const Z = o ? z.filter((O) => {
      const Q = y(O);
      return l.has(Q) ? !1 : (l.add(Q), !0);
    }) : [];
    if (!Z.length && !X) return;
    s = !0;
    const ot = [], K = /* @__PURE__ */ new Map(), J = es(e.fonts);
    let P = 0;
    const Y = async () => {
      for (; P < Z.length && !q.aborted; ) {
        const O = Z[P++];
        if (!(O.fontFamily || O.resolvedFontFamily) || O.embedded || (O.browserUnsupported || /\.shx$/i.test(O.fontFile ?? "")) && !O.resolvedFontFamily) continue;
        let Q = o.assets, $ = O;
        try {
          let ht;
          try {
            ht = r.fontResolver?.({ family: T.family, sourceFormat: x, fontFamily: O.fontFamily, fontFile: O.fontFile, styleName: O.styleName, fontStyle: O.fontStyle });
          } catch {
            ot.push({ message: `Font resolver failed for "${O.fontFamily}"; pack and local fallbacks remain active.` });
          }
          if (ht) {
            const V = typeof ht == "string" ? ht : ht.fontFamily;
            if (V && ($ = { ...O, resolvedFontFamily: V, source: "application" }, h.set(y(O), V)), typeof ht != "string") {
              Q = [...ht.assets ?? [], ...Q];
              for (const ft of ht.warnings ?? []) ot.push({ message: ft });
            }
          }
          const st = br([$], e, { substitute: !0, ignoreFamily: F, availableFamilies: J }).fonts[0], yt = u.filter((V) => V.fontFamily === (st?.resolvedFontFamily ?? $.resolvedFontFamily ?? $.fontFamily)), vt = ar($.fontFamily ?? "", $.traits), kt = vt.weight ?? 400, I = yt.some((V) => {
            if (V.descriptors?.unicodeRange) return !1;
            const ft = (V.descriptors?.weight ?? String(V.traits?.weight ?? 400)).split(/\s+/).map(Number);
            return kt >= ft[0] && kt <= (ft[1] ?? ft[0]) && (V.descriptors?.style ?? "normal").startsWith(O.fontStyle ?? "normal");
          }), H = yt.length > 0 && !I;
          if (I || !H && (st?.status === "available" || $.source === "application" && st?.status === "substituted")) {
            $.resolvedFontFamily && $.resolvedFontFamily !== O.resolvedFontFamily && K.set(O, $);
            continue;
          }
          const U = $.resolvedFontFamily ?? $.fontFamily;
          Q = Q.filter((V) => (V.descriptors?.style ?? "normal") === (O.fontStyle ?? "normal"));
          const gt = Q.filter((V) => V.fontFamily.toLowerCase() === U.toLowerCase()).sort((V, ft) => Math.abs((V.traits?.weight ?? 400) - (O.traits?.weight ?? 400)) - Math.abs((ft.traits?.weight ?? 400) - (O.traits?.weight ?? 400)));
          if (!gt.length && !$.resolvedFontFamily && ["serif", "monospace", "style", "script"].every((V) => vt[V] === void 0)) continue;
          const D = Kn({ ...$, fontFamily: U }, Q), mt = [...gt, ...D.map((V) => V.candidate).filter((V) => !gt.includes(V))];
          if ($.resolvedFontFamily && mt.splice(0, mt.length, ...gt), !mt.length) continue;
          if (!H && n?.preferLocal !== !1 && st?.status === "substituted" && !gt.length) {
            const V = { fontFamily: st.resolvedFontFamily };
            if (Kn(O, [V, ...mt])[0]?.candidate === V) continue;
          }
          const W = /* @__PURE__ */ new Set();
          for (const V of mt.filter((ft) => {
            const rt = ft.fontFamily.toLowerCase();
            return W.has(rt) ? !1 : (W.add(rt), !0);
          }).slice(0, 2))
            try {
              const ft = await o.acquireSubsets(V, O, q) ?? [await o.acquire(V, q)];
              if (q.aborted) {
                ft.forEach((rt) => rt.release());
                break;
              }
              d.push(...ft), u.push(...ft.map((rt) => rt.asset)), K.set(O, { ...$, resolvedFontFamily: V.fontFamily, source: $.source === "application" ? "application" : "fallback" });
              break;
            } catch {
              if (q.aborted) break;
            }
          !q.aborted && !K.has(O) && ot.push({
            message: `Font "${U}" could not be loaded; local fallback fonts remain active.`,
            resolvedBy: [de(U), de(O.fontFamily)]
          });
        } catch {
          q.aborted || ot.push({
            message: `Font "${O.fontFamily}" could not be loaded; local fallback fonts remain active.`,
            resolvedBy: [de(O.fontFamily), de($.resolvedFontFamily)]
          });
        }
      }
    };
    try {
      if (Z.length && await Promise.all(Array.from({ length: Math.floor(Le(n?.concurrency, 3, 1, 8)) }, Y)), q.aborted || a) return;
      for (const [O, Q] of K) f.set(y(O), { resolvedFontFamily: Q.resolvedFontFamily, source: Q.source });
      if ((K.size || ot.length) && (g = ot), K.size || ot.length || X) {
        const O = es(e.fonts), Q = K.size > 0 || X;
        Q && (m.clear(), p = !1);
        const $ = S(t.getState()).map((st) => {
          const yt = y(st), vt = h.get(yt);
          if (vt && O.has(de(vt))) return { ...st, resolvedFontFamily: vt, source: "application" };
          const kt = f.get(yt), I = kt ? { ...st, ...kt } : st;
          return I.source === "fallback" && !I.browserUnsupported && !/\.shx$/i.test(I.fontFile ?? "") && O.has(de(I.fontFamily)) ? { ...I, resolvedFontFamily: void 0, source: void 0 } : I;
        }), ht = g.filter((st) => !st.resolvedBy?.some((yt) => O.has(yt))).map((st) => st.message);
        await t.refreshFonts({ references: $, loaded: [...u], environment: O, warnings: [...new Set(ht)], relayout: Q });
      }
    } catch {
    } finally {
      q.aborted || (s = !1, R());
    }
  }, R = () => {
    (o || p || m.size) && M();
  }, N = [
    t.on("rendered", R),
    t.on("statechange", R),
    Xc(e.fonts, (T) => {
      T.forEach((q) => m.add(q)), M();
    })
  ];
  return {
    reset: k,
    refresh() {
      p = !0, M();
    },
    destroy() {
      a = !0, N.forEach((T) => T()), k();
    }
  };
}
function qc(t, e) {
  const r = br(t.references, e, { substitute: !0, candidates: t.loaded, availableFamilies: t.environment });
  for (const n of r.fonts) {
    const o = n.resolvedFontFamily ?? n.fontFamily;
    if (!(n.source === "environment" && t.environment?.has(de(o))) && t.loaded.some((i) => i.fontFamily.toLowerCase() === o?.toLowerCase()) && (n.status = n.resolvedFontFamily && n.resolvedFontFamily.toLowerCase() !== n.fontFamily?.toLowerCase() ? "substituted" : "available", n.source = t.references.find((i) => i.fontFamily === n.fontFamily)?.source ?? "application", n.status === "substituted" && n.source === "fallback")) {
      const i = t.references.find((s) => s.fontFamily === n.fontFamily), a = i && Kn(i, t.loaded.filter((s) => s.fontFamily === o))[0];
      n.substitutionReason = ["webfont", ...a?.reasons ?? []].join(", "), n.matchScore = a?.score, n.coverage = a?.coverage ?? "unknown";
    }
  }
  return r.warnings = [.../* @__PURE__ */ new Set([...Ji(r.fonts), ...t.warnings])], r;
}
const ns = () => {
  throw new Error("Invalid SFNT font metadata.");
};
function _f(t) {
  const e = t instanceof Uint8Array ? t : new Uint8Array(t), r = new DataView(e.buffer, e.byteOffset, e.byteLength), n = (s, c) => {
    (s < 0 || c < 0 || s > e.length || c > e.length - s) && ns();
  };
  n(0, 12);
  const o = r.getUint32(0);
  if (![65536, 1330926671, 1953658213].includes(o)) throw new Error("Font metadata supports single SFNT TTF/OTF files; this container is unsupported.");
  const i = r.getUint16(4);
  n(12, i * 16);
  const a = /* @__PURE__ */ new Map();
  for (let s = 0; s < i; s++) {
    const c = 12 + s * 16, l = String.fromCharCode(...e.subarray(c, c + 4)), d = r.getUint32(c + 8), u = r.getUint32(c + 12);
    n(d, u), a.has(l) && ns(), a.set(l, new DataView(e.buffer, e.byteOffset + d, u));
  }
  return a;
}
function Mf(t) {
  const e = _f(t).get("OS/2");
  return e && e.byteLength >= 10 ? e.getUint16(8) : void 0;
}
function Gc(t, e) {
  const r = t.defaultView?.FontFace ?? globalThis.FontFace, n = t.fonts;
  if (!r || !n || e.aborted) return;
  const o = /* @__PURE__ */ new Set();
  return e.addEventListener("abort", () => {
    for (const i of o) n.delete(i);
    o.clear();
  }, { once: !0 }), async (i, a, s) => {
    if (e.aborted) return !1;
    try {
      const c = Mf(a);
      if (c === void 0 || c & 514) return !1;
      const { buffer: l, byteOffset: d, byteLength: u } = a, f = l instanceof ArrayBuffer ? new Uint8Array(l, d, u) : Uint8Array.from(a), h = await new r(i, f, s).load();
      return e.aborted ? !1 : (Uc(h), n.add(h), o.add(h), !0);
    } catch {
      return !1;
    }
  };
}
class zr extends Error {
  constructor(e) {
    super(e === "password_required" ? "This document requires a password." : e === "password_invalid" ? "Incorrect password. Please try again." : "Opening the document was cancelled."), this.code = e, this.name = "PreviewPasswordError";
  }
}
function Qr(t) {
  const e = t, r = e?.code ?? e?.result?.errorCode;
  return r === "password_required" || r === "password_invalid" || r === "password_cancelled" ? r : void 0;
}
const vr = {
  maxDepth: 8,
  maxEntryBytes: 128 * 1024 * 1024,
  maxExpandedBytes: 512 * 1024 * 1024,
  maxEntries: 2e4
};
function Yc() {
  return { depth: 0, budget: { expandedBytes: 0 } };
}
function Cf(t) {
  if (t.depth >= vr.maxDepth) throw new Error("The maximum nested preview depth has been reached.");
  return { depth: t.depth + 1, budget: t.budget };
}
function Ue(t, e, r) {
  return e ? new Promise((n, o) => {
    const i = () => {
      a(), o(new DOMException("Preview cancelled.", "AbortError"));
    }, a = () => e.removeEventListener("abort", i);
    e.addEventListener("abort", i, { once: !0 }), e.aborted && i(), t.then((s) => {
      a(), e.aborted ? r?.(s) : n(s);
    }, (s) => {
      a(), o(s);
    }).catch(() => {
    });
  }) : t;
}
async function Ef(t, e, r, n, o) {
  n?.throwIfAborted();
  const i = e ?? 0;
  if (!Number.isSafeInteger(i) || i < 0 || i > vr.maxEntryBytes)
    throw new Error("Attachment exceeds the preview size limit.");
  if (r.budget.expandedBytes + i > vr.maxExpandedBytes)
    throw new Error("The total expanded preview size limit has been reached.");
  r.budget.expandedBytes += i;
  let a;
  try {
    if (a = await Ue(t(), n, o), n?.throwIfAborted(), a.byteLength > vr.maxEntryBytes || r.budget.expandedBytes - i + a.byteLength > vr.maxExpandedBytes)
      throw new Error("The expanded preview size limit has been reached.");
    return r.budget.expandedBytes += a.byteLength - i, a;
  } catch (s) {
    throw r.budget.expandedBytes -= i, a && o?.(a), s;
  }
}
function Tf(t, e) {
  const r = new AbortController(), n = r.signal, o = /* @__PURE__ */ new Set(), i = /* @__PURE__ */ new Set(), a = /* @__PURE__ */ new WeakSet();
  let s = [], c = !1;
  const l = t.style.touchAction ?? "", d = e.pan ? "none" : "pan-x pan-y";
  t.style.touchAction = d;
  const u = (x) => Array.from(x.touches).filter((y) => o.has(y.identifier)), f = (x) => x.length < 2 ? 0 : Math.hypot(x[1].clientX - x[0].clientX, x[1].clientY - x[0].clientY), h = () => {
    for (const x of i)
      x.removeEventListener("touchmove", p), x.removeEventListener("touchend", g), x.removeEventListener("touchcancel", m);
    i.clear(), o.clear(), s = [], c = !1;
  }, m = () => h(), p = (x) => {
    if (a.has(x)) return;
    if (a.add(x), e.enabled?.() === !1) {
      h();
      return;
    }
    const y = u(x);
    if (y.length) {
      if ((e.pan || y.length > 1 || c) && x.preventDefault(), y.length > 1 && s.length > 1) {
        c = !0;
        const S = f(s), F = f(y), k = e.getScale();
        if (S > 0 && F > 0 && Number.isFinite(k) && k > 0) {
          const M = t.getBoundingClientRect(), C = (y[0].clientX + y[1].clientX) / 2 - M.left, R = (y[0].clientY + y[1].clientY) / 2 - M.top, N = t.scrollLeft, T = t.scrollTop, q = Math.max(e.minScale ?? 0.1, Math.min(e.maxScale ?? 8, k * F / S));
          if (q !== k && (e.setScale(q, { x: C, y: R }), !e.pan)) {
            const z = e.getScale() / k;
            t.scrollLeft = (N + C) * z - C, t.scrollTop = (T + R) * z - R;
          }
        }
      } else y.length === 1 && s.length === 1 && y[0].identifier === s[0].identifier && e.pan?.(y[0].clientX - s[0].clientX, y[0].clientY - s[0].clientY);
      s = y;
    }
  }, g = (x) => {
    a.has(x) || (a.add(x), s = u(x), s.length || h());
  };
  t.addEventListener("touchstart", (x) => {
    if (e.enabled?.() === !1) return;
    const y = x.target;
    if (!(!o.size && y?.closest?.('button, input, select, textarea, video, audio, [contenteditable="true"]'))) {
      for (const S of Array.from(x.changedTouches)) o.add(S.identifier);
      s = u(x), c ||= s.length > 1, (e.pan || c) && x.preventDefault(), x.target && !i.has(x.target) && (i.add(x.target), x.target.addEventListener("touchmove", p, { passive: !1, signal: n }), x.target.addEventListener("touchend", g, { signal: n }), x.target.addEventListener("touchcancel", m, { signal: n }));
    }
  }, { passive: !1, signal: n });
  const v = () => r.abort();
  return n.addEventListener("abort", () => {
    h(), t.style.touchAction === d && (t.style.touchAction = l), e.signal?.removeEventListener("abort", v);
  }, { once: !0 }), e.signal?.aborted ? v() : e.signal?.addEventListener("abort", v, { once: !0 }), v;
}
function Ki(t) {
  const e = t.replace("#", "").padEnd(6, "0");
  return [
    Number.parseInt(e.slice(0, 2), 16),
    Number.parseInt(e.slice(2, 4), 16),
    Number.parseInt(e.slice(4, 6), 16)
  ];
}
function Vc(t) {
  return `#${t.map((e) => If(e).toString(16).padStart(2, "0")).join("")}`.toUpperCase();
}
function Do(t, e) {
  return Qi(t, ({ h: r, s: n, l: o }) => ({
    h: r,
    s: n,
    l: o + (1 - o) * Hr(e)
  }));
}
function xi(t, e) {
  const r = Hr(e);
  return Zc(t, (n) => n * r);
}
function Lf(t, e) {
  const r = Hr(e);
  return Zc(t, (n) => 1 - (1 - n) * r);
}
function Nf(t, e) {
  return Qi(t, ({ h: r, s: n, l: o }) => ({
    h: r,
    s: n,
    l: o * e
  }));
}
function Rf(t, e) {
  return Qi(t, ({ h: r, s: n, l: o }) => ({
    h: r,
    s: n,
    l: o + e
  }));
}
function Jc(t, e, r) {
  const n = r[t] ?? t;
  return e[n] ?? e[t] ?? "#000000";
}
function Zc(t, e) {
  const [r, n, o] = Ki(t);
  return Vc([
    zo(e(Oo(r / 255))) * 255,
    zo(e(Oo(n / 255))) * 255,
    zo(e(Oo(o / 255))) * 255
  ]);
}
function Qi(t, e) {
  const [r, n, o] = Ki(t), [i, a, s] = Bf(r / 255, n / 255, o / 255), c = e({ h: i, s: a, l: s }), [l, d, u] = Pf(c.h, Hr(c.s), Hr(c.l));
  return Vc([l * 255, d * 255, u * 255]);
}
function Oo(t) {
  return t <= 0.04045 ? t / 12.92 : Math.pow((t + 0.055) / 1.055, 2.4);
}
function zo(t) {
  const e = Hr(t);
  return e <= 31308e-7 ? e * 12.92 : 1.055 * Math.pow(e, 1 / 2.4) - 0.055;
}
function Bf(t, e, r) {
  const n = Math.max(t, e, r), o = Math.min(t, e, r), i = (n + o) / 2;
  if (n === o)
    return [0, 0, i];
  const a = n - o, s = i > 0.5 ? a / (2 - n - o) : a / (n + o);
  let c = 0;
  switch (n) {
    case t:
      c = (e - r) / a + (e < r ? 6 : 0);
      break;
    case e:
      c = (r - t) / a + 2;
      break;
    default:
      c = (t - e) / a + 4;
      break;
  }
  return [c / 6, s, i];
}
function Pf(t, e, r) {
  if (e === 0)
    return [r, r, r];
  const n = (t % 1 + 1) % 1, o = r < 0.5 ? r * (1 + e) : r + e - r * e, i = 2 * r - o;
  return [
    Ho(i, o, n + 1 / 3),
    Ho(i, o, n),
    Ho(i, o, n - 1 / 3)
  ];
}
function Ho(t, e, r) {
  let n = r;
  return n < 0 && (n += 1), n > 1 && (n -= 1), n < 1 / 6 ? t + (e - t) * 6 * n : n < 1 / 2 ? e : n < 2 / 3 ? t + (e - t) * (2 / 3 - n) * 6 : t;
}
function If(t) {
  return Math.max(0, Math.min(255, Math.round(t)));
}
function Hr(t) {
  return Number.isFinite(t) ? Math.max(0, Math.min(1, t)) : 0;
}
let Ae;
function jf(t, e) {
  const r = Ae;
  Ae = { fontAliases: e };
  try {
    return t();
  } finally {
    Ae = r;
  }
}
function Kc() {
  if (Ae?.context !== void 0) return Ae.context;
  const t = document.createElement("canvas"), r = !(typeof navigator < "u" && /jsdom/i.test(navigator.userAgent) && typeof HTMLCanvasElement < "u" && t instanceof HTMLCanvasElement) && typeof t.getContext == "function" ? t.getContext("2d") : null;
  return Ae && (Ae.context = r), r;
}
function $f(t, e, r) {
  t.style.verticalAlign = Lh(e.textFrame.verticalAlign), Df(t, e, r);
  const n = ea(e.textFrame, "#111827");
  return e.fill.type === "picture" && (n.style.zIndex = "1"), t.appendChild(n), n;
}
function Df(t, e, r) {
  e.fill && ta(t, e.fill, r), Ph(t, e.borders);
}
function ta(t, e, r) {
  if (t.style.background = "", t.style.backgroundColor = "", t.style.backgroundImage = "", t.style.backgroundSize = "", t.style.backgroundRepeat = "", t.style.backgroundPosition = "", e.type === "pattern" ? Of(t, e) : t.style.background = sl(e), e.type !== "picture" || !r)
    return;
  const n = zf(e, r);
  n && (t.style.overflow = "hidden", t.insertBefore(n, t.firstChild));
}
function Of(t, e) {
  const r = Rh(e);
  t.style.backgroundColor = r.color, t.style.backgroundImage = r.image, r.size && (t.style.backgroundSize = r.size), r.repeat && (t.style.backgroundRepeat = r.repeat), r.position && (t.style.backgroundPosition = r.position);
}
function zf(t, e) {
  if (t.type !== "picture" || !t.mediaId)
    return;
  const r = e.getUrl(t.mediaId);
  if (!r)
    return;
  const n = document.createElement("div");
  n.className = "pptxv-fill-layer", n.style.position = "absolute", n.style.inset = "0", n.style.overflow = "hidden", n.style.pointerEvents = "none", n.style.borderRadius = "inherit", n.style.zIndex = "0", t.alpha != null && (n.style.opacity = String(t.alpha));
  const o = t.pictureFit ?? (t.tile ? "tile" : void 0);
  if (o)
    return n.style.backgroundImage = `url("${us(r)}")`, n.style.backgroundRepeat = o === "tile" ? "repeat" : "no-repeat", n.style.backgroundPosition = o === "tile" ? "0 0" : "center", o === "stretch" ? n.style.backgroundSize = "100% 100%" : o === "cover" || o === "contain" ? n.style.backgroundSize = o : t.pictureSize && (n.style.backgroundSize = `${t.pictureSize.width}px ${t.pictureSize.height}px`), t.pictureTint && e.getTintedPicture?.(t.mediaId, t.pictureTint).then((a) => {
      a && (n.style.backgroundImage = `url("${us(a.url)}")`, !t.pictureSize && (o === "tile" || o === "natural") && (n.style.backgroundSize = `${a.width}px ${a.height}px`));
    }), n;
  const i = document.createElement("img");
  if (i.className = "pptxv-fill-image", i.src = r, t.pictureTint && e.getTintedPicture?.(t.mediaId, t.pictureTint).then((a) => {
    a && (i.src = a.url);
  }), i.alt = "", i.setAttribute("aria-hidden", "true"), i.draggable = !1, i.style.position = "absolute", i.style.maxWidth = "none", i.style.maxHeight = "none", t.crop) {
    const a = Math.max(1 - t.crop.left - t.crop.right, 1e-4), s = Math.max(1 - t.crop.top - t.crop.bottom, 1e-4);
    i.style.width = Re(100 / a), i.style.height = Re(100 / s), i.style.left = Re(-t.crop.left / a * 100), i.style.top = Re(-t.crop.top / s * 100), i.style.objectFit = "fill";
  } else
    i.style.width = "100%", i.style.height = "100%", i.style.objectFit = "fill";
  return n.appendChild(i), n;
}
function ea(t, e, r = {}) {
  const n = document.createElement("div");
  n.className = "pptxv-text-frame", n.style.padding = `${t.padding.top}px ${t.padding.right}px ${t.padding.bottom}px ${t.padding.left}px`, n.style.justifyContent = Th(t.verticalAlign), n.style.overflowX = t.horizontalOverflow === "clip" || t.wrap === "none" ? "clip" : "visible", n.style.overflowY = t.verticalOverflow === "clip" ? "clip" : "visible", t.anchorCenter && (n.style.alignItems = "center"), (t.direction === "vertical" || t.direction === "vertical270") && (n.style.writingMode = t.direction === "vertical270" ? "vertical-lr" : "vertical-rl", n.style.textOrientation = "mixed");
  const o = [];
  for (const i of t.paragraphs) {
    const a = document.createElement("p");
    a.className = "pptxv-paragraph", a.style.textAlign = i.align ?? "left";
    const s = Qc(i), c = Vf(i, e), l = s.fontSize, d = s.fontFamily, u = !!(r.omitPlaceholderBulletLabels && th(i, l)), f = !u && Kf(i, l), h = Qf(i, u);
    if (a.style.fontSize = `${l}px`, d) {
      a.style.fontFamily = sr(d, {
        sampleText: is(i)
      });
      const v = to(d);
      v && (a.style.fontWeight = v);
      const x = al(d);
      x && (a.style.fontStyle = x);
    }
    t.anchorCenter && (a.style.width = "fit-content", a.style.maxWidth = "100%"), t.wrap === "none" && (a.style.whiteSpace = "pre", a.style.overflowWrap = "normal", a.style.wordBreak = "normal"), i.marginLeft != null && (a.style.paddingLeft = `${ra(i, f)}px`), i.marginRight != null && (a.style.paddingRight = `${Math.max(i.marginRight, 0)}px`), i.indent != null && (a.style.textIndent = `${h ? 0 : na(i, f)}px`), i.spaceBefore != null && (a.style.marginTop = `${i.spaceBefore}px`), i.spaceAfter != null && (a.style.marginBottom = `${i.spaceAfter}px`), i.lineHeight != null ? a.style.lineHeight = i.lineHeightUnit === "px" ? `${i.lineHeight}px` : String(i.lineHeight) : a.style.lineHeight = "1";
    let m = tl(i, f);
    if (i.bullet) {
      const v = document.createElement("span"), x = fl(i, o), y = $h(i, c), S = el(x, i, l), F = Dh(i, x), k = zh(x, l);
      v.className = [
        "pptxv-run",
        "pptxv-run--bullet",
        i.bullet.autoType ? "pptxv-run--bullet-auto" : ""
      ].filter(Boolean).join(" "), k ? (v.dataset.resolvedLabel = x, v.appendChild(k), v.style.display = "inline-flex", v.style.alignItems = "center", v.style.justifyContent = "flex-start", v.style.lineHeight = "1") : v.textContent = x, v.style.color = y, F && (v.style.fontFamily = F);
      const M = to(i.bullet.fontFamily);
      M && (v.style.fontWeight = M), S > 0 && i.indent != null && i.indent < 0 && (v.style.display = k ? "inline-flex" : "inline-block", v.style.width = `${Number(S.toFixed(3))}px`, v.style.boxSizing = "border-box", h && (v.style.marginLeft = `${f ? 0 : i.indent}px`)), i.bullet.autoType && (v.style.fontVariantNumeric = "tabular-nums"), x && !u && (a.appendChild(v), m += S);
    }
    const p = is(i), g = i.runs.some((v) => v.text === "	");
    for (const v of i.runs) {
      const x = Yf(v, c, p, l, t.wrap === "none");
      if (v.text === "	") {
        const y = eh(i, m, l);
        x.classList.add("pptxv-run--tab"), x.style.width = `${Number(y.toFixed(3))}px`, m += y;
      } else v.text === `
` ? m = Zf(i, f) : g && (m += rl(v, l));
      a.appendChild(x);
    }
    n.appendChild(a);
  }
  return Hf(n, t, r), n;
}
function Hf(t, e, r) {
  if (e.autofit?.type !== "shape" || e.wrap !== "none")
    return;
  const n = r.availableWidth != null ? Math.max(r.availableWidth - e.padding.left - e.padding.right, 1) : void 0, o = r.availableHeight != null ? Math.max(r.availableHeight - e.padding.top - e.padding.bottom, 1) : void 0;
  if ((!n || !Number.isFinite(n)) && (!o || !Number.isFinite(o)))
    return;
  const i = Uf(e);
  if (i.width <= 0 || i.height <= 0)
    return;
  let a = 1;
  n && i.width > n + 0.5 && (a = Math.min(a, n / i.width)), o && i.height > o + 0.5 && (a = Math.min(a, o / i.height)), !(!Number.isFinite(a) || a >= 0.999) && Wf(t, a);
}
function Uf(t) {
  let e = 0, r = 0;
  for (const n of t.paragraphs) {
    const o = Qc(n).fontSize;
    let i = tl(n) + Math.max(n.marginRight ?? 0, 0);
    n.bullet && (i += el(fl(n, []), n, o));
    for (const c of n.runs)
      i += rl(c, o);
    const a = Xf(n, o), s = a + (n.spaceBefore ?? 0) + (n.spaceAfter ?? 0);
    e = Math.max(e, i), r += Math.max(s, a);
  }
  return {
    width: e,
    height: r
  };
}
function Xf(t, e) {
  const r = t.runs.reduce((n, o) => Math.max(n, o.fontSize ?? e), e);
  return t.lineHeight != null ? t.lineHeightUnit === "px" ? t.lineHeight : r * t.lineHeight : r;
}
function Wf(t, e) {
  const r = Array.from(t.querySelectorAll(".pptxv-paragraph"));
  for (const o of r)
    ze(o.style, "fontSize", e), ze(o.style, "marginTop", e), ze(o.style, "marginBottom", e), ze(o.style, "paddingLeft", e), ze(o.style, "paddingRight", e), ze(o.style, "textIndent", e), qf(o.style, e);
  const n = Array.from(t.querySelectorAll(".pptxv-run"));
  for (const o of n)
    ze(o.style, "fontSize", e), ze(o.style, "width", e), ze(o.style, "marginLeft", e), ze(o.style, "lineHeight", e), Gf(o.style, e);
}
function ze(t, e, r) {
  const n = t[e];
  if (typeof n != "string" || !n.endsWith("px"))
    return;
  const o = Number.parseFloat(n);
  Number.isFinite(o) && (t[e] = `${Number((o * r).toFixed(3))}px`);
}
function qf(t, e) {
  const r = t.lineHeight;
  if (!r || !r.endsWith("px"))
    return;
  const n = Number.parseFloat(r);
  Number.isFinite(n) && (t.lineHeight = `${Number((n * e).toFixed(3))}px`);
}
function Gf(t, e) {
  const r = t.letterSpacing;
  if (!r || !r.endsWith("px"))
    return;
  const n = Number.parseFloat(r);
  Number.isFinite(n) && (t.letterSpacing = `${Number((n * e).toFixed(3))}px`);
}
function Yf(t, e, r, n = 16, o = !1) {
  const i = !!(t.href || t.slideIndex != null || t.navigationAction), a = i ? document.createElement("a") : document.createElement("span");
  a.className = ["pptxv-run", i ? "pptxv-run--link" : ""].filter(Boolean).join(" ");
  const s = pl(t.text), c = s && vn(s) ? ml(s, t.fontSize ?? n) : void 0;
  c ? (a.dataset.resolvedLabel = s, a.appendChild(c), a.style.display = "inline-flex", a.style.alignItems = "center", a.style.justifyContent = "center", a.style.lineHeight = "1") : a.textContent = t.text || " ", a instanceof HTMLAnchorElement && ul(a, t), t.color ? a.style.color = re(t.color, t.colorAlpha) : a.style.color = e;
  const l = to(t.fontFamily, t.bold);
  l && (a.style.fontWeight = l);
  const d = al(t.fontFamily, t.italic);
  d && (a.style.fontStyle = d);
  const u = [];
  t.underline && u.push("underline"), t.strike && u.push("line-through"), u.length && (a.style.textDecoration = u.join(" ")), t.highlightColor && (a.style.backgroundColor = re(t.highlightColor, t.highlightAlpha)), t.fontSize && (a.style.fontSize = `${t.fontSize}px`);
  const f = Oh(t.text, t.fontFamily);
  f ? a.style.fontFamily = f : t.fontFamily && (a.style.fontFamily = sr(t.fontFamily, {
    sampleText: t.text,
    contextText: r
  }));
  const h = Eh(t, r);
  return h && (a.style.letterSpacing = h), t.baselineShift && (a.style.verticalAlign = `${Number(t.baselineShift.toFixed(4))}em`), o && (a.style.whiteSpace = "pre"), a;
}
function Qc(t) {
  const e = /* @__PURE__ */ new Map(), r = /* @__PURE__ */ new Map();
  let n, o;
  for (const i of t.runs) {
    const a = Jf(i);
    i.fontSize != null && (n ??= i.fontSize, e.set(i.fontSize, (e.get(i.fontSize) ?? 0) + a)), i.fontFamily && (o ??= i.fontFamily, r.set(i.fontFamily, (r.get(i.fontFamily) ?? 0) + a));
  }
  return {
    fontSize: os(e) ?? n ?? 16,
    fontFamily: os(r) ?? o
  };
}
function Vf(t, e) {
  for (const r of t.runs)
    if (r.color && r.text.trim().length > 0)
      return re(r.color, r.colorAlpha);
  for (const r of t.runs)
    if (r.color)
      return re(r.color, r.colorAlpha);
  return e;
}
function Jf(t) {
  const e = t.text.replace(/[\n\t]/g, ""), r = e.trim().length ? e.trim() : e;
  return Math.max(Array.from(r).length, 1);
}
function os(t) {
  let e, r = -1;
  for (const [n, o] of t.entries())
    o > r && (e = n, r = o);
  return e;
}
function is(t) {
  return t.runs.map((e) => e.text).join("");
}
function ra(t, e) {
  const r = Math.max(t.marginLeft ?? 0, 0);
  return e ? Math.max(r + Math.min(t.indent ?? 0, 0), 0) : r;
}
function na(t, e) {
  return e ? Math.max(t.indent ?? 0, 0) : t.indent ?? 0;
}
function tl(t, e = !1) {
  return ra(t, e) + na(t, e);
}
function Zf(t, e = !1) {
  const r = ra(t, e), n = Math.max(na(t, e), 0);
  return r + n;
}
function Kf(t, e) {
  if (!t.bullet || e > 24)
    return !1;
  const r = t.marginLeft ?? 0, n = t.indent ?? 0;
  return r <= 0 || n >= 0 ? !1 : Math.abs(r + n) <= 2;
}
function Qf(t, e) {
  return !e && !!(t.bullet && t.indent != null && t.indent < 0);
}
function th(t, e) {
  if (!t.bullet?.char || t.bullet.autoType || e < 24)
    return !1;
  const r = Ye(t.bullet.fontFamily ?? "").toLowerCase();
  return t.bullet.char === "•" && r === "arial";
}
function el(t, e, r) {
  const n = e.indent != null && e.indent < 0 ? Math.abs(e.indent) : 0;
  return n > 0 ? Math.max(n, hn(t, r)) : Math.max(hn(t, r), e.bullet?.autoType ? r * 2.4 : r * 1.2);
}
function eh(t, e, r) {
  const n = rh(r);
  for (const o of t.tabStops ?? [])
    if (o > e + 0.5)
      return Math.max(o - e, 4);
  return n;
}
function rh(t) {
  return Math.max(t * 2.6, 24);
}
function rl(t, e) {
  return hn(t.text, t.fontSize ?? e, t.fontFamily, t.bold, t.italic);
}
function hn(t, e, r, n, o) {
  if (!t)
    return 0;
  const i = t.replace(/\n/g, ""), a = nh(i, e, r, n, o);
  if (a != null && Number.isFinite(a) && a > 0)
    return a;
  let s = 0;
  for (const l of i)
    s += oh(l);
  return s * (n ? 1.04 : 1) * (o ? 1.02 : 1) * e;
}
function nh(t, e, r, n, o) {
  if (!(typeof document > "u" || typeof document.createElement != "function") && !(typeof navigator < "u" && /jsdom/i.test(navigator.userAgent)))
    try {
      const i = Kc();
      if (!i)
        return;
      const a = [
        o ? "italic" : "",
        to(r, n) ?? "400",
        `${e}px`,
        r ? sr(r, {
          sampleText: t,
          contextText: t
        }) : '"Segoe UI", Arial, sans-serif'
      ].filter(Boolean).join(" ");
      return i.font = a, i.measureText(t).width;
    } catch {
      return;
    }
}
function oh(t) {
  return t === "	" ? 0 : t === " " ? 0.33 : /[.,:;'"!|`]/.test(t) ? 0.28 : /[-_/\\(){}\[\]]/.test(t) ? 0.34 : /[A-Z0-9]/.test(t) ? 0.6 : /[a-z]/.test(t) ? 0.54 : /[\u1100-\u115F\u2E80-\uA4CF\uAC00-\uD7A3\uF900-\uFAFF\uFE10-\uFE19\uFE30-\uFE6F\uFF00-\uFF60\uFFE0-\uFFE6]/.test(t) ? 1 : 0.56;
}
function sr(t, e = {}) {
  const r = Ye(t), n = [], o = /* @__PURE__ */ new Set(), i = e.contextText && e.contextText.trim() ? e.contextText : e.sampleText, a = !e.symbol && vh(r) && bh(e.sampleText, e.contextText), s = (l) => {
    if (!l)
      return;
    const d = me(l);
    if (!d)
      return;
    const u = d.toLowerCase();
    o.has(u) || (o.add(u), n.push(il(d)));
  }, c = (l) => {
    for (const d of l)
      s(d);
  };
  if (s(oa(t)), !a) {
    s(t), r !== t && s(r);
    const l = ph(r, i);
    c(l.length ? l : qi(r));
  }
  return e.emoji && c(nl), (e.symbol || ia(r)) && c(ol), a || c(yh(r, e.sampleText)), c(ih), n.join(", ");
}
function oa(t) {
  return t && Ae?.fontAliases?.get(me(t).toLowerCase()) || void 0;
}
const ih = [
  "-apple-system",
  "BlinkMacSystemFont",
  "Segoe UI",
  "Roboto",
  "Helvetica Neue",
  "Arial",
  "Noto Sans",
  "sans-serif"
], nl = ["Segoe UI Emoji", "Apple Color Emoji", "Noto Color Emoji", "Noto Emoji"], ol = ["Segoe UI Symbol", "Apple Symbols", "Noto Sans Symbols 2", "Noto Sans Symbols"], ah = /* @__PURE__ */ new Set([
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
]), He = [
  "Microsoft YaHei",
  "PingFang SC",
  "Hiragino Sans GB",
  "Noto Sans CJK SC",
  "Source Han Sans SC",
  "WenQuanYi Micro Hei"
], Cr = [
  "SimSun",
  "Songti SC",
  "STSong",
  "Noto Serif CJK SC",
  "Source Han Serif SC"
], mr = ["Yu Gothic UI", "Yu Gothic", "Meiryo", "Hiragino Sans", "Noto Sans CJK JP"], Qn = ["Malgun Gothic", "Apple SD Gothic Neo", "Noto Sans CJK KR"], sh = 400, ch = 100, lh = 900, as = 5, dh = [
  { pattern: /\b(thin|hairline)\b/, scale: 0.25 },
  { pattern: /\b(extra[- ]?light|ultra[- ]?light)\b/, scale: 0.55 },
  { pattern: /\b(semi[- ]?light|demi[- ]?light)\b/, scale: 0.88 },
  { pattern: /\blight\b/, scale: 0.78 },
  { pattern: /\bmedium\b/, scale: 1.15 },
  { pattern: /\b(semi[- ]?bold|demi[- ]?bold)\b/, scale: 1.38 },
  { pattern: /\b(extra[- ]?bold|ultra[- ]?bold)\b/, scale: 2 },
  { pattern: /\b(black|heavy)\b/, scale: 2.25 },
  { pattern: /\bbold\b/, scale: 1.75 }
], uh = "BESbswy1234567890", fh = 32, hh = 0.1, ss = {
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
  dengxian: ["DengXian", ...He],
  "dengxian light": ["DengXian Light", "DengXian", ...He],
  等线: ["DengXian", ...He],
  "等线 light": ["DengXian Light", "DengXian", ...He],
  simsun: ["SimSun", ...Cr],
  宋体: ["SimSun", ...Cr],
  simhei: ["SimHei", "Microsoft YaHei", ...He],
  黑体: ["SimHei", "Microsoft YaHei", ...He],
  "microsoft yahei": ["Microsoft YaHei", ...He],
  微软雅黑: ["Microsoft YaHei", ...He],
  kaiti: ["KaiTi", "STKaiti", ...Cr],
  楷体: ["KaiTi", "STKaiti", ...Cr],
  fangsong: ["FangSong", "STFangsong", ...Cr],
  仿宋: ["FangSong", "STFangsong", ...Cr],
  meiryo: ["Meiryo", ...mr],
  "yu gothic": ["Yu Gothic", "Yu Gothic UI", ...mr],
  游ゴシック: ["Yu Gothic", "Yu Gothic UI", ...mr],
  "游ゴシック light": ["Yu Gothic Light", "Yu Gothic", ...mr],
  "ms pgothic": ["MS PGothic", ...mr],
  "ms pmincho": ["MS PMincho", "Yu Mincho", "Hiragino Mincho ProN"],
  "malgun gothic": ["Malgun Gothic", ...Qn],
  "맑은 고딕": ["Malgun Gothic", ...Qn],
  batang: ["Batang", "AppleMyungjo", "Noto Serif CJK KR"],
  wingdings: ["Wingdings"],
  "wingdings 2": ["Wingdings 2"],
  "wingdings 3": ["Wingdings 3"],
  webdings: ["Webdings"]
};
function ph(t, e) {
  const r = me(t).toLowerCase();
  return mh(r, e) ? [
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
  ] : Object.prototype.hasOwnProperty.call(ss, r) ? ss[r] : [];
}
function mh(t, e) {
  return t !== "roboto mono" || !e?.trim() ? !1 : aa(e) ? !0 : e.trim().split(/\s+/).filter((n) => /[A-Za-z]/.test(n)).length >= 3 && !gh(e);
}
function gh(t) {
  return /[`{}[\]();=<>/\\]|::|->|=>|\b(func|class|const|let|var|return|package|import|export)\b/i.test(t);
}
function yh(t, e) {
  const r = me(t).toLowerCase();
  if (On(r, ["dengxian", "等线", "yahei", "微软雅黑", "simsun", "宋体", "simhei", "黑体", "kaiti", "楷体", "fangsong", "仿宋"]))
    return He;
  if (On(r, ["meiryo", "yu gothic", "游ゴシック", "ms pgothic", "ms pmincho"]))
    return mr;
  if (On(r, ["malgun gothic", "맑은 고딕", "batang"]))
    return Qn;
  const n = xh(e);
  return n || [];
}
function xh(t) {
  if (t) {
    if (/[\u4E00-\u9FFF]/.test(t))
      return He;
    if (/[\u3040-\u30FF]/.test(t))
      return mr;
    if (/[\u1100-\u11FF\u3130-\u318F\uAC00-\uD7AF]/.test(t))
      return Qn;
  }
}
function ia(t) {
  const e = me(t).toLowerCase();
  return On(e, ["wingdings", "webdings", "symbol"]);
}
function vh(t) {
  return ah.has(Ye(t).toLowerCase());
}
function bh(t, e) {
  const r = t?.trim();
  return !!(!r || /^[\x20-\x7E]+$/.test(r) && /[A-Za-z]/.test(r) || aa(r) && wh(r));
}
function aa(t) {
  return !!(t && /[\u4E00-\u9FFF]/.test(t));
}
function wh(t) {
  return !!(t && /[A-Za-z]/.test(t));
}
function On(t, e) {
  return e.some((r) => t.includes(r));
}
function il(t) {
  return /^(serif|sans-serif|monospace|system-ui|ui-sans-serif|cursive|fantasy|emoji|math|fangsong)$/i.test(t) || /^[A-Za-z0-9_-]+$/.test(t) ? t : `"${t.replace(/["\\]/g, "\\$&")}"`;
}
function to(t, e = !1) {
  return e ? "700" : Sh(t);
}
function Sh(t) {
  const e = Ye(t ?? "").toLowerCase();
  if (!e)
    return;
  const r = Fh(e);
  if (r != null && !kh(t ?? e))
    return String(Ah(r));
}
function Fh(t) {
  for (const e of dh)
    if (e.pattern.test(t))
      return e.scale;
}
function Ah(t) {
  const e = sh * t, r = Math.min(lh, Math.max(ch, e));
  return Math.round(r / as) * as;
}
function kh(t) {
  const e = Array.from(
    new Set([me(t), Ye(t)].filter(_h))
  );
  return e.length ? e.some((r) => Mh(r)) : !0;
}
function _h(t) {
  const e = me(t);
  return !e || e.includes(",") ? !1 : !/^(serif|sans-serif|monospace|system-ui|ui-sans-serif|cursive|fantasy|emoji|math|fangsong)$/i.test(e);
}
function Mh(t) {
  const e = Ae && (Ae.fontAvailability ??= /* @__PURE__ */ new Map()), r = me(t).toLowerCase(), n = e?.get(r);
  if (n != null)
    return n;
  const o = Ch(t);
  return e?.set(r, o), o;
}
function Ch(t) {
  const e = ["monospace", "serif", "sans-serif"], r = Ae?.baselineWidths ?? e.map((n) => cs(n));
  return Ae && (Ae.baselineWidths = r), r.some((n) => n == null) ? !0 : e.some((n, o) => {
    const i = cs(`${il(t)}, ${n}`), a = r[o];
    return i != null && a != null && Math.abs(i - a) > hh;
  });
}
function cs(t) {
  if (!(typeof document > "u" || typeof document.createElement != "function"))
    try {
      const e = Kc();
      return e ? (e.font = `normal 400 ${fh}px ${t}`, e.measureText(uh).width) : void 0;
    } catch {
      return;
    }
}
function al(t, e = !1) {
  if (e)
    return "italic";
  const r = me(t ?? "").toLowerCase();
  if (/\bitalic\b|\boblique\b/.test(r))
    return "italic";
}
function Eh(t, e) {
  const r = t.text.replace(/[\n\t]/g, "").trim();
  if (!(r.length < 2 || /\s/.test(r)) && !(!/^[\x20-\x7E]+$/.test(r) || !/[A-Za-z]/.test(r)) && !(aa(e) && e?.trim() !== r && (e?.includes(`${r} `) || e?.includes(` ${r}`))) && !((t.fontSize ?? 0) < 16))
    return "-0.04em";
}
function Th(t) {
  switch (t) {
    case "middle":
      return "center";
    case "bottom":
      return "flex-end";
    default:
      return "flex-start";
  }
}
function Lh(t) {
  switch (t) {
    case "middle":
      return "middle";
    case "bottom":
      return "bottom";
    default:
      return "top";
  }
}
function sl(t) {
  if (t.type === "none" || t.type === "picture")
    return "transparent";
  if (t.type === "pattern")
    return re(t.backgroundColor ?? "#FFFFFF", t.backgroundAlpha);
  if (t.type === "gradient" && t.stops?.length) {
    const e = Nh(t.stops);
    if (t.gradientType === "path") {
      if (t.gradientPath === "rect") {
        const o = ls(t.angle ?? 0);
        return `linear-gradient(${Number(o.toFixed(3))}deg, ${e})`;
      }
      const n = ll(t);
      return `radial-gradient(circle${n ? ` at ${n.x}% ${n.y}%` : ""}, ${e})`;
    }
    const r = ls(t.angle ?? 0);
    return `linear-gradient(${Number(r.toFixed(3))}deg, ${e})`;
  }
  return t.color ? re(t.color, t.alpha) : "transparent";
}
function re(t, e) {
  if (e == null)
    return t;
  const [r, n, o] = Ki(t);
  return `rgba(${r}, ${n}, ${o}, ${e})`;
}
function cl(t) {
  return !t?.color || t.color === "transparent" || t.alpha != null && t.alpha <= 0 ? "transparent" : re(t.color, t.alpha);
}
function ls(t) {
  return ((90 - t) % 360 + 360) % 360;
}
function Nh(t) {
  return t.map((e) => `${re(e.color, e.alpha)} ${Number((e.position * 100).toFixed(3))}%`).join(", ");
}
function ll(t) {
  if (t.type !== "gradient" || t.gradientType !== "path")
    return;
  const e = t.gradientTileRect;
  if (!e)
    return;
  const r = e.left < 0 ? 0 : e.right < 0 ? 100 : 50, n = e.top < 0 ? 0 : e.bottom < 0 ? 100 : 50;
  if (!(r === 50 && n === 50))
    return { x: r, y: n };
}
function Rh(t) {
  const e = re(t.foregroundColor ?? "#111827", t.foregroundAlpha), r = re(t.backgroundColor ?? "#FFFFFF", t.backgroundAlpha);
  switch (t.pattern) {
    case "horz":
      return {
        color: r,
        image: `repeating-linear-gradient(180deg, ${e} 0 2px, ${r} 2px 8px)`
      };
    case "vert":
      return {
        color: r,
        image: `repeating-linear-gradient(90deg, ${e} 0 2px, ${r} 2px 8px)`
      };
    case "ltDnDiag":
      return {
        color: r,
        image: `repeating-linear-gradient(45deg, ${e} 0 2px, ${r} 2px 10px)`
      };
    case "ltUpDiag":
      return {
        color: r,
        image: `repeating-linear-gradient(135deg, ${e} 0 2px, ${r} 2px 10px)`
      };
    case "diagCross":
      return {
        color: r,
        image: `repeating-linear-gradient(45deg, ${e} 0 2px, transparent 2px 10px), repeating-linear-gradient(135deg, ${e} 0 2px, transparent 2px 10px)`
      };
    case "smGrid":
      return {
        color: r,
        image: `repeating-linear-gradient(0deg, ${e} 0 1px, transparent 1px 8px), repeating-linear-gradient(90deg, ${e} 0 1px, transparent 1px 8px)`
      };
    case "lgGrid":
      return {
        color: r,
        image: `repeating-linear-gradient(0deg, ${e} 0 2px, transparent 2px 14px), repeating-linear-gradient(90deg, ${e} 0 2px, transparent 2px 14px)`
      };
    case "pct10":
      return Se(e, r, 5, 0.65);
    case "pct20":
      return Se(e, r, 10, 1.75);
    case "pct25":
      return Se(e, r, 9, 1.9);
    case "pct30":
      return Se(e, r, 8, 2);
    case "pct40":
      return Se(e, r, 8, 2.35);
    case "pct50":
      return Se(e, r, 7, 2.4);
    case "pct60":
      return Se(e, r, 6, 2.45);
    case "pct70":
      return Se(e, r, 5, 2.55);
    case "pct75":
      return Se(e, r, 5, 2.7);
    case "pct80":
      return Se(e, r, 4, 2.75);
    case "pct90":
      return Se(e, r, 4, 3);
    case "pct5":
      return Se(e, r, 4, 0.45);
    case "solidDmnd":
      return Bh(
        `<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8" viewBox="0 0 8 8">
          <rect width="8" height="8" fill="${r}"/>
          <polygon points="4,1.5 6.5,4 4,6.5 1.5,4" fill="${e}"/>
        </svg>`,
        r,
        8
      );
    default:
      return Se(e, r, 4, 0.45);
  }
}
function Se(t, e, r, n) {
  return {
    color: e,
    image: `radial-gradient(circle, ${t} 0 ${n}px, transparent ${n}px)`,
    size: `${r}px ${r}px`,
    repeat: "repeat",
    position: "0 0"
  };
}
function Bh(t, e, r) {
  return {
    color: e,
    image: `url("data:image/svg+xml,${encodeURIComponent(t)}")`,
    size: `${r}px ${r}px`,
    repeat: "repeat",
    position: "0 0"
  };
}
function Ph(t, e) {
  if (!e)
    return;
  const r = [
    ["top", e.top],
    ["right", e.right],
    ["bottom", e.bottom],
    ["left", e.left]
  ];
  for (const [n, o] of r)
    o && t.style.setProperty(`border-${n}`, dl(o));
}
function dl(t) {
  const e = t.width ?? 1, r = cl(t);
  if (e <= 0 || r === "transparent")
    return "0px solid transparent";
  const n = Ih(t.compound) ?? jh(t.dash);
  return `${Number(e.toFixed(3))}px ${n} ${r}`;
}
function Ih(t) {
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
function jh(t) {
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
function ul(t, e) {
  if (e.href && /^(?:javascript|vbscript|data):/i.test(e.href.replace(/[\u0000-\u0020\u007f]/g, ""))) {
    t.removeAttribute("href"), t.setAttribute("aria-disabled", "true");
    return;
  }
  t.href = e.href ?? (e.slideIndex != null ? `#slide-${e.slideIndex + 1}` : `#action-${e.navigationAction ?? "link"}`), e.href ? (t.target = "_blank", t.rel = "noreferrer noopener", t.setAttribute("referrerpolicy", "no-referrer")) : (t.removeAttribute("target"), t.removeAttribute("rel"), t.removeAttribute("referrerpolicy")), e.slideIndex != null && (t.dataset.slideIndex = String(e.slideIndex)), e.navigationAction && (t.dataset.slideAction = e.navigationAction);
}
function fl(t, e) {
  if (!t.bullet)
    return "";
  if (t.bullet.char)
    return Xh(t.bullet.char, t.bullet.fontFamily);
  if (!t.bullet.autoType)
    return "";
  const r = Math.max(0, t.level ?? 0);
  e.length = r + 1;
  const n = Math.max(1, t.bullet.startAt ?? 1), o = e[r] == null ? n : e[r] + 1;
  return e[r] = o, Uh(o, t.bullet.autoType);
}
function $h(t, e) {
  return t.bullet && t.bullet.color ? re(t.bullet.color, t.bullet.colorAlpha) : e;
}
function Dh(t, e) {
  if (!t.bullet)
    return;
  const r = t.bullet.fontFamily;
  if (vn(e) && !(oa(r) && ds(t, e)))
    return hl(e);
  if (!(!r || !ds(t, e)))
    return sr(r, {
      symbol: !0,
      sampleText: e
    });
}
function ds(t, e) {
  const r = t.bullet?.fontFamily;
  if (!r)
    return !1;
  const n = t.bullet?.char;
  return n && n !== e ? !1 : !vn(e) || !ia(r);
}
function vn(t) {
  return t ? /^[\u2022\u25A0-\u25FF\u2713-\u2714\u27A2\u2460-\u2473\u2474-\u2487\u2488-\u249B]+[.)、．。]?$/.test(t) : !1;
}
function hl(t) {
  return sr(ol[0], {
    symbol: !0,
    sampleText: t
  });
}
function pl(t) {
  const e = t.trim();
  if (!(!e || e !== t) && (vn(e) || vi(e)))
    return e;
}
function Oh(t, e) {
  const r = pl(t);
  if (r) {
    if (e && oa(e))
      return sr(e, { emoji: vi(r), symbol: !0, sampleText: r });
    if (vi(r)) {
      const n = e && ar(e).script === "emoji" ? e : nl[0];
      return sr(n, { emoji: !0, sampleText: r });
    }
    if (vn(r) || ia(e ?? ""))
      return hl(r);
  }
}
function vi(t) {
  for (const e of t) {
    const r = e.codePointAt(0) ?? 0;
    if (r === 65039 || r === 8205 || r >= 126976)
      return !0;
    if (r >= 9728 && r <= 9983 || r >= 9984 && r <= 10175)
      return t.includes("️");
  }
  return !1;
}
function zh(t, e) {
  return ml(t, e);
}
function ml(t, e) {
  const r = Hh(t);
  if (!r)
    return;
  const n = Number(Math.max(e * 0.92, 12).toFixed(3)), o = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  o.setAttribute("viewBox", "0 0 16 16"), o.setAttribute("width", String(n)), o.setAttribute("height", String(n)), o.setAttribute("aria-hidden", "true"), o.style.display = "block", o.style.flex = "0 0 auto", o.style.overflow = "visible";
  const i = (a) => {
    a.setAttribute("fill", "currentColor"), o.appendChild(a);
  };
  switch (r) {
    case "square": {
      const a = document.createElementNS("http://www.w3.org/2000/svg", "rect");
      a.setAttribute("x", "2"), a.setAttribute("y", "2"), a.setAttribute("width", "12"), a.setAttribute("height", "12"), i(a);
      break;
    }
    case "circle": {
      const a = document.createElementNS("http://www.w3.org/2000/svg", "circle");
      a.setAttribute("cx", "8"), a.setAttribute("cy", "8"), a.setAttribute("r", "6"), i(a);
      break;
    }
    case "circleOutline": {
      const a = document.createElementNS("http://www.w3.org/2000/svg", "circle");
      a.setAttribute("cx", "8"), a.setAttribute("cy", "8"), a.setAttribute("r", "5.6"), a.setAttribute("fill", "none"), a.setAttribute("stroke", "currentColor"), a.setAttribute("stroke-width", "1.65"), o.appendChild(a);
      break;
    }
    case "diamond": {
      const a = document.createElementNS("http://www.w3.org/2000/svg", "polygon");
      a.setAttribute("points", "8,1.5 14.5,8 8,14.5 1.5,8"), i(a);
      break;
    }
    case "squareOutline": {
      const a = document.createElementNS("http://www.w3.org/2000/svg", "rect");
      a.setAttribute("x", "2.25"), a.setAttribute("y", "2.25"), a.setAttribute("width", "11.5"), a.setAttribute("height", "11.5"), a.setAttribute("fill", "none"), a.setAttribute("stroke", "currentColor"), a.setAttribute("stroke-width", "1.75"), o.appendChild(a);
      break;
    }
    case "check": {
      const a = document.createElementNS("http://www.w3.org/2000/svg", "path");
      a.setAttribute("d", "M 2.5 8.5 L 6.4 12.2 L 13.5 3.6"), a.setAttribute("fill", "none"), a.setAttribute("stroke", "currentColor"), a.setAttribute("stroke-width", "2.2"), a.setAttribute("stroke-linecap", "round"), a.setAttribute("stroke-linejoin", "round"), o.appendChild(a);
      break;
    }
    case "arrow": {
      const a = document.createElementNS("http://www.w3.org/2000/svg", "path");
      a.setAttribute("d", "M 1.5 8 L 9.5 8 L 9.5 4.6 L 14.5 8 L 9.5 11.4 L 9.5 8.9 L 1.5 8.9 Z"), i(a);
      break;
    }
  }
  return o;
}
function Hh(t) {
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
function Uh(t, e) {
  switch (e) {
    case "circleNumDbPlain":
      return Vh(t);
    case "ea1JpnChsDbPeriod":
      return `${Jh(t)}.`;
    case "arabicPlain":
      return `${t}`;
    case "arabicParenR":
      return `${t})`;
    case "arabicParenBoth":
      return `(${t})`;
    case "alphaLcParenR":
      return `${Er(t).toLowerCase()})`;
    case "alphaLcParenBoth":
      return `(${Er(t).toLowerCase()})`;
    case "alphaLcPeriod":
      return `${Er(t).toLowerCase()}.`;
    case "alphaUcParenR":
      return `${Er(t)})`;
    case "alphaUcParenBoth":
      return `(${Er(t)})`;
    case "alphaUcPeriod":
      return `${Er(t)}.`;
    case "romanLcParenR":
      return `${Tr(t).toLowerCase()})`;
    case "romanLcParenBoth":
      return `(${Tr(t).toLowerCase()})`;
    case "romanLcPeriod":
      return `${Tr(t).toLowerCase()}.`;
    case "romanUcParenR":
      return `${Tr(t)})`;
    case "romanUcParenBoth":
      return `(${Tr(t)})`;
    case "romanUcPeriod":
      return `${Tr(t)}.`;
    case "arabicPeriod":
    default:
      return `${t}.`;
  }
}
function Xh(t, e) {
  const r = Ye(e ?? "").toLowerCase();
  return r.includes("wingdings") ? Wh(t) : r.includes("webdings") ? qh(t) : t;
}
function Wh(t) {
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
      return Gh[t] ?? t;
  }
}
function qh(t) {
  switch (t) {
    case "8":
      return "•";
    case "=":
      return "■";
    case ">":
      return "◆";
    default:
      return Yh[t] ?? t;
  }
}
const Gh = {
  n: "■",
  l: "●",
  u: "◆",
  p: "□",
  ü: "✓",
  Ø: "➔"
}, Yh = {
  8: "•",
  "=": "■",
  ">": "◆"
};
function Vh(t) {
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
function Jh(t) {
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
    const r = Math.floor(t / 10), n = t % 10;
    return `${e[r]}十${n ? e[n] : ""}`;
  }
  return `${t}`;
}
function Re(t) {
  return `${Number(t.toFixed(6))}%`;
}
function us(t) {
  return t.replace(/["\\]/g, "\\$&");
}
function Er(t) {
  let e = Math.max(1, Math.floor(t)), r = "";
  for (; e > 0; )
    e -= 1, r = String.fromCharCode(65 + e % 26) + r, e = Math.floor(e / 26);
  return r || "A";
}
function Tr(t) {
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
  let r = Math.max(1, Math.floor(t)), n = "";
  for (const [o, i] of e)
    for (; r >= o; )
      n += i, r -= o;
  return n || "I";
}
var V1 = typeof globalThis < "u" ? globalThis : typeof window < "u" ? window : typeof global < "u" ? global : typeof self < "u" ? self : {};
function gl(t) {
  return t && t.__esModule && Object.prototype.hasOwnProperty.call(t, "default") ? t.default : t;
}
function J1(t) {
  if (t.__esModule) return t;
  var e = t.default;
  if (typeof e == "function") {
    var r = function n() {
      return this instanceof n ? Reflect.construct(e, arguments, this.constructor) : e.apply(this, arguments);
    };
    r.prototype = e.prototype;
  } else r = {};
  return Object.defineProperty(r, "__esModule", { value: !0 }), Object.keys(t).forEach(function(n) {
    var o = Object.getOwnPropertyDescriptor(t, n);
    Object.defineProperty(r, n, o.get ? o : {
      enumerable: !0,
      get: function() {
        return t[n];
      }
    });
  }), r;
}
function Zh(t) {
  throw new Error('Could not dynamically require "' + t + '". Please configure the dynamicRequireTargets or/and ignoreDynamicRequires option of @rollup/plugin-commonjs appropriately for this require call to work.');
}
var yl = { exports: {} }, Uo = {}, fs;
function cr() {
  return fs || (fs = 1, function(t) {
    var e = typeof Uint8Array < "u" && typeof Uint16Array < "u" && typeof Int32Array < "u";
    function r(i, a) {
      return Object.prototype.hasOwnProperty.call(i, a);
    }
    t.assign = function(i) {
      for (var a = Array.prototype.slice.call(arguments, 1); a.length; ) {
        var s = a.shift();
        if (s) {
          if (typeof s != "object")
            throw new TypeError(s + "must be non-object");
          for (var c in s)
            r(s, c) && (i[c] = s[c]);
        }
      }
      return i;
    }, t.shrinkBuf = function(i, a) {
      return i.length === a ? i : i.subarray ? i.subarray(0, a) : (i.length = a, i);
    };
    var n = {
      arraySet: function(i, a, s, c, l) {
        if (a.subarray && i.subarray) {
          i.set(a.subarray(s, s + c), l);
          return;
        }
        for (var d = 0; d < c; d++)
          i[l + d] = a[s + d];
      },
      // Join array of chunks to single array.
      flattenChunks: function(i) {
        var a, s, c, l, d, u;
        for (c = 0, a = 0, s = i.length; a < s; a++)
          c += i[a].length;
        for (u = new Uint8Array(c), l = 0, a = 0, s = i.length; a < s; a++)
          d = i[a], u.set(d, l), l += d.length;
        return u;
      }
    }, o = {
      arraySet: function(i, a, s, c, l) {
        for (var d = 0; d < c; d++)
          i[l + d] = a[s + d];
      },
      // Join array of chunks to single array.
      flattenChunks: function(i) {
        return [].concat.apply([], i);
      }
    };
    t.setTyped = function(i) {
      i ? (t.Buf8 = Uint8Array, t.Buf16 = Uint16Array, t.Buf32 = Int32Array, t.assign(t, n)) : (t.Buf8 = Array, t.Buf16 = Array, t.Buf32 = Array, t.assign(t, o));
    }, t.setTyped(e);
  }(Uo)), Uo;
}
var Lr = {}, Be = {}, dr = {}, hs;
function Kh() {
  if (hs) return dr;
  hs = 1;
  var t = cr(), e = 4, r = 0, n = 1, o = 2;
  function i(A) {
    for (var j = A.length; --j >= 0; )
      A[j] = 0;
  }
  var a = 0, s = 1, c = 2, l = 3, d = 258, u = 29, f = 256, h = f + 1 + u, m = 30, p = 19, g = 2 * h + 1, v = 15, x = 16, y = 7, S = 256, F = 16, k = 17, M = 18, C = (
    /* extra bits for each length code */
    [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0]
  ), R = (
    /* extra bits for each distance code */
    [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13]
  ), N = (
    /* extra bits for each bit length code */
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 3, 7]
  ), T = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15], q = 512, z = new Array((h + 2) * 2);
  i(z);
  var X = new Array(m * 2);
  i(X);
  var Z = new Array(q);
  i(Z);
  var ot = new Array(d - l + 1);
  i(ot);
  var K = new Array(u);
  i(K);
  var J = new Array(m);
  i(J);
  function P(A, j, ct, nt, B) {
    this.static_tree = A, this.extra_bits = j, this.extra_base = ct, this.elems = nt, this.max_length = B, this.has_stree = A && A.length;
  }
  var Y, O, Q;
  function $(A, j) {
    this.dyn_tree = A, this.max_code = 0, this.stat_desc = j;
  }
  function ht(A) {
    return A < 256 ? Z[A] : Z[256 + (A >>> 7)];
  }
  function st(A, j) {
    A.pending_buf[A.pending++] = j & 255, A.pending_buf[A.pending++] = j >>> 8 & 255;
  }
  function yt(A, j, ct) {
    A.bi_valid > x - ct ? (A.bi_buf |= j << A.bi_valid & 65535, st(A, A.bi_buf), A.bi_buf = j >> x - A.bi_valid, A.bi_valid += ct - x) : (A.bi_buf |= j << A.bi_valid & 65535, A.bi_valid += ct);
  }
  function vt(A, j, ct) {
    yt(
      A,
      ct[j * 2],
      ct[j * 2 + 1]
      /*.Len*/
    );
  }
  function kt(A, j) {
    var ct = 0;
    do
      ct |= A & 1, A >>>= 1, ct <<= 1;
    while (--j > 0);
    return ct >>> 1;
  }
  function I(A) {
    A.bi_valid === 16 ? (st(A, A.bi_buf), A.bi_buf = 0, A.bi_valid = 0) : A.bi_valid >= 8 && (A.pending_buf[A.pending++] = A.bi_buf & 255, A.bi_buf >>= 8, A.bi_valid -= 8);
  }
  function H(A, j) {
    var ct = j.dyn_tree, nt = j.max_code, B = j.stat_desc.static_tree, it = j.stat_desc.has_stree, _ = j.stat_desc.extra_bits, pt = j.stat_desc.extra_base, At = j.stat_desc.max_length, b, lt, ut, E, G, at, Nt = 0;
    for (E = 0; E <= v; E++)
      A.bl_count[E] = 0;
    for (ct[A.heap[A.heap_max] * 2 + 1] = 0, b = A.heap_max + 1; b < g; b++)
      lt = A.heap[b], E = ct[ct[lt * 2 + 1] * 2 + 1] + 1, E > At && (E = At, Nt++), ct[lt * 2 + 1] = E, !(lt > nt) && (A.bl_count[E]++, G = 0, lt >= pt && (G = _[lt - pt]), at = ct[lt * 2], A.opt_len += at * (E + G), it && (A.static_len += at * (B[lt * 2 + 1] + G)));
    if (Nt !== 0) {
      do {
        for (E = At - 1; A.bl_count[E] === 0; )
          E--;
        A.bl_count[E]--, A.bl_count[E + 1] += 2, A.bl_count[At]--, Nt -= 2;
      } while (Nt > 0);
      for (E = At; E !== 0; E--)
        for (lt = A.bl_count[E]; lt !== 0; )
          ut = A.heap[--b], !(ut > nt) && (ct[ut * 2 + 1] !== E && (A.opt_len += (E - ct[ut * 2 + 1]) * ct[ut * 2], ct[ut * 2 + 1] = E), lt--);
    }
  }
  function U(A, j, ct) {
    var nt = new Array(v + 1), B = 0, it, _;
    for (it = 1; it <= v; it++)
      nt[it] = B = B + ct[it - 1] << 1;
    for (_ = 0; _ <= j; _++) {
      var pt = A[_ * 2 + 1];
      pt !== 0 && (A[_ * 2] = kt(nt[pt]++, pt));
    }
  }
  function gt() {
    var A, j, ct, nt, B, it = new Array(v + 1);
    for (ct = 0, nt = 0; nt < u - 1; nt++)
      for (K[nt] = ct, A = 0; A < 1 << C[nt]; A++)
        ot[ct++] = nt;
    for (ot[ct - 1] = nt, B = 0, nt = 0; nt < 16; nt++)
      for (J[nt] = B, A = 0; A < 1 << R[nt]; A++)
        Z[B++] = nt;
    for (B >>= 7; nt < m; nt++)
      for (J[nt] = B << 7, A = 0; A < 1 << R[nt] - 7; A++)
        Z[256 + B++] = nt;
    for (j = 0; j <= v; j++)
      it[j] = 0;
    for (A = 0; A <= 143; )
      z[A * 2 + 1] = 8, A++, it[8]++;
    for (; A <= 255; )
      z[A * 2 + 1] = 9, A++, it[9]++;
    for (; A <= 279; )
      z[A * 2 + 1] = 7, A++, it[7]++;
    for (; A <= 287; )
      z[A * 2 + 1] = 8, A++, it[8]++;
    for (U(z, h + 1, it), A = 0; A < m; A++)
      X[A * 2 + 1] = 5, X[A * 2] = kt(A, 5);
    Y = new P(z, C, f + 1, h, v), O = new P(X, R, 0, m, v), Q = new P(new Array(0), N, 0, p, y);
  }
  function D(A) {
    var j;
    for (j = 0; j < h; j++)
      A.dyn_ltree[j * 2] = 0;
    for (j = 0; j < m; j++)
      A.dyn_dtree[j * 2] = 0;
    for (j = 0; j < p; j++)
      A.bl_tree[j * 2] = 0;
    A.dyn_ltree[S * 2] = 1, A.opt_len = A.static_len = 0, A.last_lit = A.matches = 0;
  }
  function mt(A) {
    A.bi_valid > 8 ? st(A, A.bi_buf) : A.bi_valid > 0 && (A.pending_buf[A.pending++] = A.bi_buf), A.bi_buf = 0, A.bi_valid = 0;
  }
  function W(A, j, ct, nt) {
    mt(A), st(A, ct), st(A, ~ct), t.arraySet(A.pending_buf, A.window, j, ct, A.pending), A.pending += ct;
  }
  function V(A, j, ct, nt) {
    var B = j * 2, it = ct * 2;
    return A[B] < A[it] || A[B] === A[it] && nt[j] <= nt[ct];
  }
  function ft(A, j, ct) {
    for (var nt = A.heap[ct], B = ct << 1; B <= A.heap_len && (B < A.heap_len && V(j, A.heap[B + 1], A.heap[B], A.depth) && B++, !V(j, nt, A.heap[B], A.depth)); )
      A.heap[ct] = A.heap[B], ct = B, B <<= 1;
    A.heap[ct] = nt;
  }
  function rt(A, j, ct) {
    var nt, B, it = 0, _, pt;
    if (A.last_lit !== 0)
      do
        nt = A.pending_buf[A.d_buf + it * 2] << 8 | A.pending_buf[A.d_buf + it * 2 + 1], B = A.pending_buf[A.l_buf + it], it++, nt === 0 ? vt(A, B, j) : (_ = ot[B], vt(A, _ + f + 1, j), pt = C[_], pt !== 0 && (B -= K[_], yt(A, B, pt)), nt--, _ = ht(nt), vt(A, _, ct), pt = R[_], pt !== 0 && (nt -= J[_], yt(A, nt, pt)));
      while (it < A.last_lit);
    vt(A, S, j);
  }
  function St(A, j) {
    var ct = j.dyn_tree, nt = j.stat_desc.static_tree, B = j.stat_desc.has_stree, it = j.stat_desc.elems, _, pt, At = -1, b;
    for (A.heap_len = 0, A.heap_max = g, _ = 0; _ < it; _++)
      ct[_ * 2] !== 0 ? (A.heap[++A.heap_len] = At = _, A.depth[_] = 0) : ct[_ * 2 + 1] = 0;
    for (; A.heap_len < 2; )
      b = A.heap[++A.heap_len] = At < 2 ? ++At : 0, ct[b * 2] = 1, A.depth[b] = 0, A.opt_len--, B && (A.static_len -= nt[b * 2 + 1]);
    for (j.max_code = At, _ = A.heap_len >> 1; _ >= 1; _--)
      ft(A, ct, _);
    b = it;
    do
      _ = A.heap[
        1
        /*SMALLEST*/
      ], A.heap[
        1
        /*SMALLEST*/
      ] = A.heap[A.heap_len--], ft(
        A,
        ct,
        1
        /*SMALLEST*/
      ), pt = A.heap[
        1
        /*SMALLEST*/
      ], A.heap[--A.heap_max] = _, A.heap[--A.heap_max] = pt, ct[b * 2] = ct[_ * 2] + ct[pt * 2], A.depth[b] = (A.depth[_] >= A.depth[pt] ? A.depth[_] : A.depth[pt]) + 1, ct[_ * 2 + 1] = ct[pt * 2 + 1] = b, A.heap[
        1
        /*SMALLEST*/
      ] = b++, ft(
        A,
        ct,
        1
        /*SMALLEST*/
      );
    while (A.heap_len >= 2);
    A.heap[--A.heap_max] = A.heap[
      1
      /*SMALLEST*/
    ], H(A, j), U(ct, At, A.bl_count);
  }
  function xt(A, j, ct) {
    var nt, B = -1, it, _ = j[0 * 2 + 1], pt = 0, At = 7, b = 4;
    for (_ === 0 && (At = 138, b = 3), j[(ct + 1) * 2 + 1] = 65535, nt = 0; nt <= ct; nt++)
      it = _, _ = j[(nt + 1) * 2 + 1], !(++pt < At && it === _) && (pt < b ? A.bl_tree[it * 2] += pt : it !== 0 ? (it !== B && A.bl_tree[it * 2]++, A.bl_tree[F * 2]++) : pt <= 10 ? A.bl_tree[k * 2]++ : A.bl_tree[M * 2]++, pt = 0, B = it, _ === 0 ? (At = 138, b = 3) : it === _ ? (At = 6, b = 3) : (At = 7, b = 4));
  }
  function Ct(A, j, ct) {
    var nt, B = -1, it, _ = j[0 * 2 + 1], pt = 0, At = 7, b = 4;
    for (_ === 0 && (At = 138, b = 3), nt = 0; nt <= ct; nt++)
      if (it = _, _ = j[(nt + 1) * 2 + 1], !(++pt < At && it === _)) {
        if (pt < b)
          do
            vt(A, it, A.bl_tree);
          while (--pt !== 0);
        else it !== 0 ? (it !== B && (vt(A, it, A.bl_tree), pt--), vt(A, F, A.bl_tree), yt(A, pt - 3, 2)) : pt <= 10 ? (vt(A, k, A.bl_tree), yt(A, pt - 3, 3)) : (vt(A, M, A.bl_tree), yt(A, pt - 11, 7));
        pt = 0, B = it, _ === 0 ? (At = 138, b = 3) : it === _ ? (At = 6, b = 3) : (At = 7, b = 4);
      }
  }
  function Dt(A) {
    var j;
    for (xt(A, A.dyn_ltree, A.l_desc.max_code), xt(A, A.dyn_dtree, A.d_desc.max_code), St(A, A.bl_desc), j = p - 1; j >= 3 && A.bl_tree[T[j] * 2 + 1] === 0; j--)
      ;
    return A.opt_len += 3 * (j + 1) + 5 + 5 + 4, j;
  }
  function It(A, j, ct, nt) {
    var B;
    for (yt(A, j - 257, 5), yt(A, ct - 1, 5), yt(A, nt - 4, 4), B = 0; B < nt; B++)
      yt(A, A.bl_tree[T[B] * 2 + 1], 3);
    Ct(A, A.dyn_ltree, j - 1), Ct(A, A.dyn_dtree, ct - 1);
  }
  function Pt(A) {
    var j = 4093624447, ct;
    for (ct = 0; ct <= 31; ct++, j >>>= 1)
      if (j & 1 && A.dyn_ltree[ct * 2] !== 0)
        return r;
    if (A.dyn_ltree[9 * 2] !== 0 || A.dyn_ltree[10 * 2] !== 0 || A.dyn_ltree[13 * 2] !== 0)
      return n;
    for (ct = 32; ct < f; ct++)
      if (A.dyn_ltree[ct * 2] !== 0)
        return n;
    return r;
  }
  var Lt = !1;
  function Ht(A) {
    Lt || (gt(), Lt = !0), A.l_desc = new $(A.dyn_ltree, Y), A.d_desc = new $(A.dyn_dtree, O), A.bl_desc = new $(A.bl_tree, Q), A.bi_buf = 0, A.bi_valid = 0, D(A);
  }
  function Wt(A, j, ct, nt) {
    yt(A, (a << 1) + (nt ? 1 : 0), 3), W(A, j, ct);
  }
  function $t(A) {
    yt(A, s << 1, 3), vt(A, S, z), I(A);
  }
  function Bt(A, j, ct, nt) {
    var B, it, _ = 0;
    A.level > 0 ? (A.strm.data_type === o && (A.strm.data_type = Pt(A)), St(A, A.l_desc), St(A, A.d_desc), _ = Dt(A), B = A.opt_len + 3 + 7 >>> 3, it = A.static_len + 3 + 7 >>> 3, it <= B && (B = it)) : B = it = ct + 5, ct + 4 <= B && j !== -1 ? Wt(A, j, ct, nt) : A.strategy === e || it === B ? (yt(A, (s << 1) + (nt ? 1 : 0), 3), rt(A, z, X)) : (yt(A, (c << 1) + (nt ? 1 : 0), 3), It(A, A.l_desc.max_code + 1, A.d_desc.max_code + 1, _ + 1), rt(A, A.dyn_ltree, A.dyn_dtree)), D(A), nt && mt(A);
  }
  function wt(A, j, ct) {
    return A.pending_buf[A.d_buf + A.last_lit * 2] = j >>> 8 & 255, A.pending_buf[A.d_buf + A.last_lit * 2 + 1] = j & 255, A.pending_buf[A.l_buf + A.last_lit] = ct & 255, A.last_lit++, j === 0 ? A.dyn_ltree[ct * 2]++ : (A.matches++, j--, A.dyn_ltree[(ot[ct] + f + 1) * 2]++, A.dyn_dtree[ht(j) * 2]++), A.last_lit === A.lit_bufsize - 1;
  }
  return dr._tr_init = Ht, dr._tr_stored_block = Wt, dr._tr_flush_block = Bt, dr._tr_tally = wt, dr._tr_align = $t, dr;
}
var Xo, ps;
function xl() {
  if (ps) return Xo;
  ps = 1;
  function t(e, r, n, o) {
    for (var i = e & 65535 | 0, a = e >>> 16 & 65535 | 0, s = 0; n !== 0; ) {
      s = n > 2e3 ? 2e3 : n, n -= s;
      do
        i = i + r[o++] | 0, a = a + i | 0;
      while (--s);
      i %= 65521, a %= 65521;
    }
    return i | a << 16 | 0;
  }
  return Xo = t, Xo;
}
var Wo, ms;
function vl() {
  if (ms) return Wo;
  ms = 1;
  function t() {
    for (var n, o = [], i = 0; i < 256; i++) {
      n = i;
      for (var a = 0; a < 8; a++)
        n = n & 1 ? 3988292384 ^ n >>> 1 : n >>> 1;
      o[i] = n;
    }
    return o;
  }
  var e = t();
  function r(n, o, i, a) {
    var s = e, c = a + i;
    n ^= -1;
    for (var l = a; l < c; l++)
      n = n >>> 8 ^ s[(n ^ o[l]) & 255];
    return n ^ -1;
  }
  return Wo = r, Wo;
}
var qo, gs;
function sa() {
  return gs || (gs = 1, qo = {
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
  }), qo;
}
var ys;
function Qh() {
  if (ys) return Be;
  ys = 1;
  var t = cr(), e = Kh(), r = xl(), n = vl(), o = sa(), i = 0, a = 1, s = 3, c = 4, l = 5, d = 0, u = 1, f = -2, h = -3, m = -5, p = -1, g = 1, v = 2, x = 3, y = 4, S = 0, F = 2, k = 8, M = 9, C = 15, R = 8, N = 29, T = 256, q = T + 1 + N, z = 30, X = 19, Z = 2 * q + 1, ot = 15, K = 3, J = 258, P = J + K + 1, Y = 32, O = 42, Q = 69, $ = 73, ht = 91, st = 103, yt = 113, vt = 666, kt = 1, I = 2, H = 3, U = 4, gt = 3;
  function D(b, lt) {
    return b.msg = o[lt], lt;
  }
  function mt(b) {
    return (b << 1) - (b > 4 ? 9 : 0);
  }
  function W(b) {
    for (var lt = b.length; --lt >= 0; )
      b[lt] = 0;
  }
  function V(b) {
    var lt = b.state, ut = lt.pending;
    ut > b.avail_out && (ut = b.avail_out), ut !== 0 && (t.arraySet(b.output, lt.pending_buf, lt.pending_out, ut, b.next_out), b.next_out += ut, lt.pending_out += ut, b.total_out += ut, b.avail_out -= ut, lt.pending -= ut, lt.pending === 0 && (lt.pending_out = 0));
  }
  function ft(b, lt) {
    e._tr_flush_block(b, b.block_start >= 0 ? b.block_start : -1, b.strstart - b.block_start, lt), b.block_start = b.strstart, V(b.strm);
  }
  function rt(b, lt) {
    b.pending_buf[b.pending++] = lt;
  }
  function St(b, lt) {
    b.pending_buf[b.pending++] = lt >>> 8 & 255, b.pending_buf[b.pending++] = lt & 255;
  }
  function xt(b, lt, ut, E) {
    var G = b.avail_in;
    return G > E && (G = E), G === 0 ? 0 : (b.avail_in -= G, t.arraySet(lt, b.input, b.next_in, G, ut), b.state.wrap === 1 ? b.adler = r(b.adler, lt, G, ut) : b.state.wrap === 2 && (b.adler = n(b.adler, lt, G, ut)), b.next_in += G, b.total_in += G, G);
  }
  function Ct(b, lt) {
    var ut = b.max_chain_length, E = b.strstart, G, at, Nt = b.prev_length, _t = b.nice_match, Et = b.strstart > b.w_size - P ? b.strstart - (b.w_size - P) : 0, Ut = b.window, Ve = b.w_mask, Qt = b.prev, Xt = b.strstart + J, ie = Ut[E + Nt - 1], ce = Ut[E + Nt];
    b.prev_length >= b.good_match && (ut >>= 2), _t > b.lookahead && (_t = b.lookahead);
    do
      if (G = lt, !(Ut[G + Nt] !== ce || Ut[G + Nt - 1] !== ie || Ut[G] !== Ut[E] || Ut[++G] !== Ut[E + 1])) {
        E += 2, G++;
        do
          ;
        while (Ut[++E] === Ut[++G] && Ut[++E] === Ut[++G] && Ut[++E] === Ut[++G] && Ut[++E] === Ut[++G] && Ut[++E] === Ut[++G] && Ut[++E] === Ut[++G] && Ut[++E] === Ut[++G] && Ut[++E] === Ut[++G] && E < Xt);
        if (at = J - (Xt - E), E = Xt - J, at > Nt) {
          if (b.match_start = lt, Nt = at, at >= _t)
            break;
          ie = Ut[E + Nt - 1], ce = Ut[E + Nt];
        }
      }
    while ((lt = Qt[lt & Ve]) > Et && --ut !== 0);
    return Nt <= b.lookahead ? Nt : b.lookahead;
  }
  function Dt(b) {
    var lt = b.w_size, ut, E, G, at, Nt;
    do {
      if (at = b.window_size - b.lookahead - b.strstart, b.strstart >= lt + (lt - P)) {
        t.arraySet(b.window, b.window, lt, lt, 0), b.match_start -= lt, b.strstart -= lt, b.block_start -= lt, E = b.hash_size, ut = E;
        do
          G = b.head[--ut], b.head[ut] = G >= lt ? G - lt : 0;
        while (--E);
        E = lt, ut = E;
        do
          G = b.prev[--ut], b.prev[ut] = G >= lt ? G - lt : 0;
        while (--E);
        at += lt;
      }
      if (b.strm.avail_in === 0)
        break;
      if (E = xt(b.strm, b.window, b.strstart + b.lookahead, at), b.lookahead += E, b.lookahead + b.insert >= K)
        for (Nt = b.strstart - b.insert, b.ins_h = b.window[Nt], b.ins_h = (b.ins_h << b.hash_shift ^ b.window[Nt + 1]) & b.hash_mask; b.insert && (b.ins_h = (b.ins_h << b.hash_shift ^ b.window[Nt + K - 1]) & b.hash_mask, b.prev[Nt & b.w_mask] = b.head[b.ins_h], b.head[b.ins_h] = Nt, Nt++, b.insert--, !(b.lookahead + b.insert < K)); )
          ;
    } while (b.lookahead < P && b.strm.avail_in !== 0);
  }
  function It(b, lt) {
    var ut = 65535;
    for (ut > b.pending_buf_size - 5 && (ut = b.pending_buf_size - 5); ; ) {
      if (b.lookahead <= 1) {
        if (Dt(b), b.lookahead === 0 && lt === i)
          return kt;
        if (b.lookahead === 0)
          break;
      }
      b.strstart += b.lookahead, b.lookahead = 0;
      var E = b.block_start + ut;
      if ((b.strstart === 0 || b.strstart >= E) && (b.lookahead = b.strstart - E, b.strstart = E, ft(b, !1), b.strm.avail_out === 0) || b.strstart - b.block_start >= b.w_size - P && (ft(b, !1), b.strm.avail_out === 0))
        return kt;
    }
    return b.insert = 0, lt === c ? (ft(b, !0), b.strm.avail_out === 0 ? H : U) : (b.strstart > b.block_start && (ft(b, !1), b.strm.avail_out === 0), kt);
  }
  function Pt(b, lt) {
    for (var ut, E; ; ) {
      if (b.lookahead < P) {
        if (Dt(b), b.lookahead < P && lt === i)
          return kt;
        if (b.lookahead === 0)
          break;
      }
      if (ut = 0, b.lookahead >= K && (b.ins_h = (b.ins_h << b.hash_shift ^ b.window[b.strstart + K - 1]) & b.hash_mask, ut = b.prev[b.strstart & b.w_mask] = b.head[b.ins_h], b.head[b.ins_h] = b.strstart), ut !== 0 && b.strstart - ut <= b.w_size - P && (b.match_length = Ct(b, ut)), b.match_length >= K)
        if (E = e._tr_tally(b, b.strstart - b.match_start, b.match_length - K), b.lookahead -= b.match_length, b.match_length <= b.max_lazy_match && b.lookahead >= K) {
          b.match_length--;
          do
            b.strstart++, b.ins_h = (b.ins_h << b.hash_shift ^ b.window[b.strstart + K - 1]) & b.hash_mask, ut = b.prev[b.strstart & b.w_mask] = b.head[b.ins_h], b.head[b.ins_h] = b.strstart;
          while (--b.match_length !== 0);
          b.strstart++;
        } else
          b.strstart += b.match_length, b.match_length = 0, b.ins_h = b.window[b.strstart], b.ins_h = (b.ins_h << b.hash_shift ^ b.window[b.strstart + 1]) & b.hash_mask;
      else
        E = e._tr_tally(b, 0, b.window[b.strstart]), b.lookahead--, b.strstart++;
      if (E && (ft(b, !1), b.strm.avail_out === 0))
        return kt;
    }
    return b.insert = b.strstart < K - 1 ? b.strstart : K - 1, lt === c ? (ft(b, !0), b.strm.avail_out === 0 ? H : U) : b.last_lit && (ft(b, !1), b.strm.avail_out === 0) ? kt : I;
  }
  function Lt(b, lt) {
    for (var ut, E, G; ; ) {
      if (b.lookahead < P) {
        if (Dt(b), b.lookahead < P && lt === i)
          return kt;
        if (b.lookahead === 0)
          break;
      }
      if (ut = 0, b.lookahead >= K && (b.ins_h = (b.ins_h << b.hash_shift ^ b.window[b.strstart + K - 1]) & b.hash_mask, ut = b.prev[b.strstart & b.w_mask] = b.head[b.ins_h], b.head[b.ins_h] = b.strstart), b.prev_length = b.match_length, b.prev_match = b.match_start, b.match_length = K - 1, ut !== 0 && b.prev_length < b.max_lazy_match && b.strstart - ut <= b.w_size - P && (b.match_length = Ct(b, ut), b.match_length <= 5 && (b.strategy === g || b.match_length === K && b.strstart - b.match_start > 4096) && (b.match_length = K - 1)), b.prev_length >= K && b.match_length <= b.prev_length) {
        G = b.strstart + b.lookahead - K, E = e._tr_tally(b, b.strstart - 1 - b.prev_match, b.prev_length - K), b.lookahead -= b.prev_length - 1, b.prev_length -= 2;
        do
          ++b.strstart <= G && (b.ins_h = (b.ins_h << b.hash_shift ^ b.window[b.strstart + K - 1]) & b.hash_mask, ut = b.prev[b.strstart & b.w_mask] = b.head[b.ins_h], b.head[b.ins_h] = b.strstart);
        while (--b.prev_length !== 0);
        if (b.match_available = 0, b.match_length = K - 1, b.strstart++, E && (ft(b, !1), b.strm.avail_out === 0))
          return kt;
      } else if (b.match_available) {
        if (E = e._tr_tally(b, 0, b.window[b.strstart - 1]), E && ft(b, !1), b.strstart++, b.lookahead--, b.strm.avail_out === 0)
          return kt;
      } else
        b.match_available = 1, b.strstart++, b.lookahead--;
    }
    return b.match_available && (E = e._tr_tally(b, 0, b.window[b.strstart - 1]), b.match_available = 0), b.insert = b.strstart < K - 1 ? b.strstart : K - 1, lt === c ? (ft(b, !0), b.strm.avail_out === 0 ? H : U) : b.last_lit && (ft(b, !1), b.strm.avail_out === 0) ? kt : I;
  }
  function Ht(b, lt) {
    for (var ut, E, G, at, Nt = b.window; ; ) {
      if (b.lookahead <= J) {
        if (Dt(b), b.lookahead <= J && lt === i)
          return kt;
        if (b.lookahead === 0)
          break;
      }
      if (b.match_length = 0, b.lookahead >= K && b.strstart > 0 && (G = b.strstart - 1, E = Nt[G], E === Nt[++G] && E === Nt[++G] && E === Nt[++G])) {
        at = b.strstart + J;
        do
          ;
        while (E === Nt[++G] && E === Nt[++G] && E === Nt[++G] && E === Nt[++G] && E === Nt[++G] && E === Nt[++G] && E === Nt[++G] && E === Nt[++G] && G < at);
        b.match_length = J - (at - G), b.match_length > b.lookahead && (b.match_length = b.lookahead);
      }
      if (b.match_length >= K ? (ut = e._tr_tally(b, 1, b.match_length - K), b.lookahead -= b.match_length, b.strstart += b.match_length, b.match_length = 0) : (ut = e._tr_tally(b, 0, b.window[b.strstart]), b.lookahead--, b.strstart++), ut && (ft(b, !1), b.strm.avail_out === 0))
        return kt;
    }
    return b.insert = 0, lt === c ? (ft(b, !0), b.strm.avail_out === 0 ? H : U) : b.last_lit && (ft(b, !1), b.strm.avail_out === 0) ? kt : I;
  }
  function Wt(b, lt) {
    for (var ut; ; ) {
      if (b.lookahead === 0 && (Dt(b), b.lookahead === 0)) {
        if (lt === i)
          return kt;
        break;
      }
      if (b.match_length = 0, ut = e._tr_tally(b, 0, b.window[b.strstart]), b.lookahead--, b.strstart++, ut && (ft(b, !1), b.strm.avail_out === 0))
        return kt;
    }
    return b.insert = 0, lt === c ? (ft(b, !0), b.strm.avail_out === 0 ? H : U) : b.last_lit && (ft(b, !1), b.strm.avail_out === 0) ? kt : I;
  }
  function $t(b, lt, ut, E, G) {
    this.good_length = b, this.max_lazy = lt, this.nice_length = ut, this.max_chain = E, this.func = G;
  }
  var Bt;
  Bt = [
    /*      good lazy nice chain */
    new $t(0, 0, 0, 0, It),
    /* 0 store only */
    new $t(4, 4, 8, 4, Pt),
    /* 1 max speed, no lazy matches */
    new $t(4, 5, 16, 8, Pt),
    /* 2 */
    new $t(4, 6, 32, 32, Pt),
    /* 3 */
    new $t(4, 4, 16, 16, Lt),
    /* 4 lazy matches */
    new $t(8, 16, 32, 32, Lt),
    /* 5 */
    new $t(8, 16, 128, 128, Lt),
    /* 6 */
    new $t(8, 32, 128, 256, Lt),
    /* 7 */
    new $t(32, 128, 258, 1024, Lt),
    /* 8 */
    new $t(32, 258, 258, 4096, Lt)
    /* 9 max compression */
  ];
  function wt(b) {
    b.window_size = 2 * b.w_size, W(b.head), b.max_lazy_match = Bt[b.level].max_lazy, b.good_match = Bt[b.level].good_length, b.nice_match = Bt[b.level].nice_length, b.max_chain_length = Bt[b.level].max_chain, b.strstart = 0, b.block_start = 0, b.lookahead = 0, b.insert = 0, b.match_length = b.prev_length = K - 1, b.match_available = 0, b.ins_h = 0;
  }
  function A() {
    this.strm = null, this.status = 0, this.pending_buf = null, this.pending_buf_size = 0, this.pending_out = 0, this.pending = 0, this.wrap = 0, this.gzhead = null, this.gzindex = 0, this.method = k, this.last_flush = -1, this.w_size = 0, this.w_bits = 0, this.w_mask = 0, this.window = null, this.window_size = 0, this.prev = null, this.head = null, this.ins_h = 0, this.hash_size = 0, this.hash_bits = 0, this.hash_mask = 0, this.hash_shift = 0, this.block_start = 0, this.match_length = 0, this.prev_match = 0, this.match_available = 0, this.strstart = 0, this.match_start = 0, this.lookahead = 0, this.prev_length = 0, this.max_chain_length = 0, this.max_lazy_match = 0, this.level = 0, this.strategy = 0, this.good_match = 0, this.nice_match = 0, this.dyn_ltree = new t.Buf16(Z * 2), this.dyn_dtree = new t.Buf16((2 * z + 1) * 2), this.bl_tree = new t.Buf16((2 * X + 1) * 2), W(this.dyn_ltree), W(this.dyn_dtree), W(this.bl_tree), this.l_desc = null, this.d_desc = null, this.bl_desc = null, this.bl_count = new t.Buf16(ot + 1), this.heap = new t.Buf16(2 * q + 1), W(this.heap), this.heap_len = 0, this.heap_max = 0, this.depth = new t.Buf16(2 * q + 1), W(this.depth), this.l_buf = 0, this.lit_bufsize = 0, this.last_lit = 0, this.d_buf = 0, this.opt_len = 0, this.static_len = 0, this.matches = 0, this.insert = 0, this.bi_buf = 0, this.bi_valid = 0;
  }
  function j(b) {
    var lt;
    return !b || !b.state ? D(b, f) : (b.total_in = b.total_out = 0, b.data_type = F, lt = b.state, lt.pending = 0, lt.pending_out = 0, lt.wrap < 0 && (lt.wrap = -lt.wrap), lt.status = lt.wrap ? O : yt, b.adler = lt.wrap === 2 ? 0 : 1, lt.last_flush = i, e._tr_init(lt), d);
  }
  function ct(b) {
    var lt = j(b);
    return lt === d && wt(b.state), lt;
  }
  function nt(b, lt) {
    return !b || !b.state || b.state.wrap !== 2 ? f : (b.state.gzhead = lt, d);
  }
  function B(b, lt, ut, E, G, at) {
    if (!b)
      return f;
    var Nt = 1;
    if (lt === p && (lt = 6), E < 0 ? (Nt = 0, E = -E) : E > 15 && (Nt = 2, E -= 16), G < 1 || G > M || ut !== k || E < 8 || E > 15 || lt < 0 || lt > 9 || at < 0 || at > y)
      return D(b, f);
    E === 8 && (E = 9);
    var _t = new A();
    return b.state = _t, _t.strm = b, _t.wrap = Nt, _t.gzhead = null, _t.w_bits = E, _t.w_size = 1 << _t.w_bits, _t.w_mask = _t.w_size - 1, _t.hash_bits = G + 7, _t.hash_size = 1 << _t.hash_bits, _t.hash_mask = _t.hash_size - 1, _t.hash_shift = ~~((_t.hash_bits + K - 1) / K), _t.window = new t.Buf8(_t.w_size * 2), _t.head = new t.Buf16(_t.hash_size), _t.prev = new t.Buf16(_t.w_size), _t.lit_bufsize = 1 << G + 6, _t.pending_buf_size = _t.lit_bufsize * 4, _t.pending_buf = new t.Buf8(_t.pending_buf_size), _t.d_buf = 1 * _t.lit_bufsize, _t.l_buf = 3 * _t.lit_bufsize, _t.level = lt, _t.strategy = at, _t.method = ut, ct(b);
  }
  function it(b, lt) {
    return B(b, lt, k, C, R, S);
  }
  function _(b, lt) {
    var ut, E, G, at;
    if (!b || !b.state || lt > l || lt < 0)
      return b ? D(b, f) : f;
    if (E = b.state, !b.output || !b.input && b.avail_in !== 0 || E.status === vt && lt !== c)
      return D(b, b.avail_out === 0 ? m : f);
    if (E.strm = b, ut = E.last_flush, E.last_flush = lt, E.status === O)
      if (E.wrap === 2)
        b.adler = 0, rt(E, 31), rt(E, 139), rt(E, 8), E.gzhead ? (rt(
          E,
          (E.gzhead.text ? 1 : 0) + (E.gzhead.hcrc ? 2 : 0) + (E.gzhead.extra ? 4 : 0) + (E.gzhead.name ? 8 : 0) + (E.gzhead.comment ? 16 : 0)
        ), rt(E, E.gzhead.time & 255), rt(E, E.gzhead.time >> 8 & 255), rt(E, E.gzhead.time >> 16 & 255), rt(E, E.gzhead.time >> 24 & 255), rt(E, E.level === 9 ? 2 : E.strategy >= v || E.level < 2 ? 4 : 0), rt(E, E.gzhead.os & 255), E.gzhead.extra && E.gzhead.extra.length && (rt(E, E.gzhead.extra.length & 255), rt(E, E.gzhead.extra.length >> 8 & 255)), E.gzhead.hcrc && (b.adler = n(b.adler, E.pending_buf, E.pending, 0)), E.gzindex = 0, E.status = Q) : (rt(E, 0), rt(E, 0), rt(E, 0), rt(E, 0), rt(E, 0), rt(E, E.level === 9 ? 2 : E.strategy >= v || E.level < 2 ? 4 : 0), rt(E, gt), E.status = yt);
      else {
        var Nt = k + (E.w_bits - 8 << 4) << 8, _t = -1;
        E.strategy >= v || E.level < 2 ? _t = 0 : E.level < 6 ? _t = 1 : E.level === 6 ? _t = 2 : _t = 3, Nt |= _t << 6, E.strstart !== 0 && (Nt |= Y), Nt += 31 - Nt % 31, E.status = yt, St(E, Nt), E.strstart !== 0 && (St(E, b.adler >>> 16), St(E, b.adler & 65535)), b.adler = 1;
      }
    if (E.status === Q)
      if (E.gzhead.extra) {
        for (G = E.pending; E.gzindex < (E.gzhead.extra.length & 65535) && !(E.pending === E.pending_buf_size && (E.gzhead.hcrc && E.pending > G && (b.adler = n(b.adler, E.pending_buf, E.pending - G, G)), V(b), G = E.pending, E.pending === E.pending_buf_size)); )
          rt(E, E.gzhead.extra[E.gzindex] & 255), E.gzindex++;
        E.gzhead.hcrc && E.pending > G && (b.adler = n(b.adler, E.pending_buf, E.pending - G, G)), E.gzindex === E.gzhead.extra.length && (E.gzindex = 0, E.status = $);
      } else
        E.status = $;
    if (E.status === $)
      if (E.gzhead.name) {
        G = E.pending;
        do {
          if (E.pending === E.pending_buf_size && (E.gzhead.hcrc && E.pending > G && (b.adler = n(b.adler, E.pending_buf, E.pending - G, G)), V(b), G = E.pending, E.pending === E.pending_buf_size)) {
            at = 1;
            break;
          }
          E.gzindex < E.gzhead.name.length ? at = E.gzhead.name.charCodeAt(E.gzindex++) & 255 : at = 0, rt(E, at);
        } while (at !== 0);
        E.gzhead.hcrc && E.pending > G && (b.adler = n(b.adler, E.pending_buf, E.pending - G, G)), at === 0 && (E.gzindex = 0, E.status = ht);
      } else
        E.status = ht;
    if (E.status === ht)
      if (E.gzhead.comment) {
        G = E.pending;
        do {
          if (E.pending === E.pending_buf_size && (E.gzhead.hcrc && E.pending > G && (b.adler = n(b.adler, E.pending_buf, E.pending - G, G)), V(b), G = E.pending, E.pending === E.pending_buf_size)) {
            at = 1;
            break;
          }
          E.gzindex < E.gzhead.comment.length ? at = E.gzhead.comment.charCodeAt(E.gzindex++) & 255 : at = 0, rt(E, at);
        } while (at !== 0);
        E.gzhead.hcrc && E.pending > G && (b.adler = n(b.adler, E.pending_buf, E.pending - G, G)), at === 0 && (E.status = st);
      } else
        E.status = st;
    if (E.status === st && (E.gzhead.hcrc ? (E.pending + 2 > E.pending_buf_size && V(b), E.pending + 2 <= E.pending_buf_size && (rt(E, b.adler & 255), rt(E, b.adler >> 8 & 255), b.adler = 0, E.status = yt)) : E.status = yt), E.pending !== 0) {
      if (V(b), b.avail_out === 0)
        return E.last_flush = -1, d;
    } else if (b.avail_in === 0 && mt(lt) <= mt(ut) && lt !== c)
      return D(b, m);
    if (E.status === vt && b.avail_in !== 0)
      return D(b, m);
    if (b.avail_in !== 0 || E.lookahead !== 0 || lt !== i && E.status !== vt) {
      var Et = E.strategy === v ? Wt(E, lt) : E.strategy === x ? Ht(E, lt) : Bt[E.level].func(E, lt);
      if ((Et === H || Et === U) && (E.status = vt), Et === kt || Et === H)
        return b.avail_out === 0 && (E.last_flush = -1), d;
      if (Et === I && (lt === a ? e._tr_align(E) : lt !== l && (e._tr_stored_block(E, 0, 0, !1), lt === s && (W(E.head), E.lookahead === 0 && (E.strstart = 0, E.block_start = 0, E.insert = 0))), V(b), b.avail_out === 0))
        return E.last_flush = -1, d;
    }
    return lt !== c ? d : E.wrap <= 0 ? u : (E.wrap === 2 ? (rt(E, b.adler & 255), rt(E, b.adler >> 8 & 255), rt(E, b.adler >> 16 & 255), rt(E, b.adler >> 24 & 255), rt(E, b.total_in & 255), rt(E, b.total_in >> 8 & 255), rt(E, b.total_in >> 16 & 255), rt(E, b.total_in >> 24 & 255)) : (St(E, b.adler >>> 16), St(E, b.adler & 65535)), V(b), E.wrap > 0 && (E.wrap = -E.wrap), E.pending !== 0 ? d : u);
  }
  function pt(b) {
    var lt;
    return !b || !b.state ? f : (lt = b.state.status, lt !== O && lt !== Q && lt !== $ && lt !== ht && lt !== st && lt !== yt && lt !== vt ? D(b, f) : (b.state = null, lt === yt ? D(b, h) : d));
  }
  function At(b, lt) {
    var ut = lt.length, E, G, at, Nt, _t, Et, Ut, Ve;
    if (!b || !b.state || (E = b.state, Nt = E.wrap, Nt === 2 || Nt === 1 && E.status !== O || E.lookahead))
      return f;
    for (Nt === 1 && (b.adler = r(b.adler, lt, ut, 0)), E.wrap = 0, ut >= E.w_size && (Nt === 0 && (W(E.head), E.strstart = 0, E.block_start = 0, E.insert = 0), Ve = new t.Buf8(E.w_size), t.arraySet(Ve, lt, ut - E.w_size, E.w_size, 0), lt = Ve, ut = E.w_size), _t = b.avail_in, Et = b.next_in, Ut = b.input, b.avail_in = ut, b.next_in = 0, b.input = lt, Dt(E); E.lookahead >= K; ) {
      G = E.strstart, at = E.lookahead - (K - 1);
      do
        E.ins_h = (E.ins_h << E.hash_shift ^ E.window[G + K - 1]) & E.hash_mask, E.prev[G & E.w_mask] = E.head[E.ins_h], E.head[E.ins_h] = G, G++;
      while (--at);
      E.strstart = G, E.lookahead = K - 1, Dt(E);
    }
    return E.strstart += E.lookahead, E.block_start = E.strstart, E.insert = E.lookahead, E.lookahead = 0, E.match_length = E.prev_length = K - 1, E.match_available = 0, b.next_in = Et, b.input = Ut, b.avail_in = _t, E.wrap = Nt, d;
  }
  return Be.deflateInit = it, Be.deflateInit2 = B, Be.deflateReset = ct, Be.deflateResetKeep = j, Be.deflateSetHeader = nt, Be.deflate = _, Be.deflateEnd = pt, Be.deflateSetDictionary = At, Be.deflateInfo = "pako deflate (from Nodeca project)", Be;
}
var ur = {}, xs;
function bl() {
  if (xs) return ur;
  xs = 1;
  var t = cr(), e = !0, r = !0;
  try {
    String.fromCharCode.apply(null, [0]);
  } catch {
    e = !1;
  }
  try {
    String.fromCharCode.apply(null, new Uint8Array(1));
  } catch {
    r = !1;
  }
  for (var n = new t.Buf8(256), o = 0; o < 256; o++)
    n[o] = o >= 252 ? 6 : o >= 248 ? 5 : o >= 240 ? 4 : o >= 224 ? 3 : o >= 192 ? 2 : 1;
  n[254] = n[254] = 1, ur.string2buf = function(a) {
    var s, c, l, d, u, f = a.length, h = 0;
    for (d = 0; d < f; d++)
      c = a.charCodeAt(d), (c & 64512) === 55296 && d + 1 < f && (l = a.charCodeAt(d + 1), (l & 64512) === 56320 && (c = 65536 + (c - 55296 << 10) + (l - 56320), d++)), h += c < 128 ? 1 : c < 2048 ? 2 : c < 65536 ? 3 : 4;
    for (s = new t.Buf8(h), u = 0, d = 0; u < h; d++)
      c = a.charCodeAt(d), (c & 64512) === 55296 && d + 1 < f && (l = a.charCodeAt(d + 1), (l & 64512) === 56320 && (c = 65536 + (c - 55296 << 10) + (l - 56320), d++)), c < 128 ? s[u++] = c : c < 2048 ? (s[u++] = 192 | c >>> 6, s[u++] = 128 | c & 63) : c < 65536 ? (s[u++] = 224 | c >>> 12, s[u++] = 128 | c >>> 6 & 63, s[u++] = 128 | c & 63) : (s[u++] = 240 | c >>> 18, s[u++] = 128 | c >>> 12 & 63, s[u++] = 128 | c >>> 6 & 63, s[u++] = 128 | c & 63);
    return s;
  };
  function i(a, s) {
    if (s < 65534 && (a.subarray && r || !a.subarray && e))
      return String.fromCharCode.apply(null, t.shrinkBuf(a, s));
    for (var c = "", l = 0; l < s; l++)
      c += String.fromCharCode(a[l]);
    return c;
  }
  return ur.buf2binstring = function(a) {
    return i(a, a.length);
  }, ur.binstring2buf = function(a) {
    for (var s = new t.Buf8(a.length), c = 0, l = s.length; c < l; c++)
      s[c] = a.charCodeAt(c);
    return s;
  }, ur.buf2string = function(a, s) {
    var c, l, d, u, f = s || a.length, h = new Array(f * 2);
    for (l = 0, c = 0; c < f; ) {
      if (d = a[c++], d < 128) {
        h[l++] = d;
        continue;
      }
      if (u = n[d], u > 4) {
        h[l++] = 65533, c += u - 1;
        continue;
      }
      for (d &= u === 2 ? 31 : u === 3 ? 15 : 7; u > 1 && c < f; )
        d = d << 6 | a[c++] & 63, u--;
      if (u > 1) {
        h[l++] = 65533;
        continue;
      }
      d < 65536 ? h[l++] = d : (d -= 65536, h[l++] = 55296 | d >> 10 & 1023, h[l++] = 56320 | d & 1023);
    }
    return i(h, l);
  }, ur.utf8border = function(a, s) {
    var c;
    for (s = s || a.length, s > a.length && (s = a.length), c = s - 1; c >= 0 && (a[c] & 192) === 128; )
      c--;
    return c < 0 || c === 0 ? s : c + n[a[c]] > s ? c : s;
  }, ur;
}
var Go, vs;
function wl() {
  if (vs) return Go;
  vs = 1;
  function t() {
    this.input = null, this.next_in = 0, this.avail_in = 0, this.total_in = 0, this.output = null, this.next_out = 0, this.avail_out = 0, this.total_out = 0, this.msg = "", this.state = null, this.data_type = 2, this.adler = 0;
  }
  return Go = t, Go;
}
var bs;
function tp() {
  if (bs) return Lr;
  bs = 1;
  var t = Qh(), e = cr(), r = bl(), n = sa(), o = wl(), i = Object.prototype.toString, a = 0, s = 4, c = 0, l = 1, d = 2, u = -1, f = 0, h = 8;
  function m(x) {
    if (!(this instanceof m)) return new m(x);
    this.options = e.assign({
      level: u,
      method: h,
      chunkSize: 16384,
      windowBits: 15,
      memLevel: 8,
      strategy: f,
      to: ""
    }, x || {});
    var y = this.options;
    y.raw && y.windowBits > 0 ? y.windowBits = -y.windowBits : y.gzip && y.windowBits > 0 && y.windowBits < 16 && (y.windowBits += 16), this.err = 0, this.msg = "", this.ended = !1, this.chunks = [], this.strm = new o(), this.strm.avail_out = 0;
    var S = t.deflateInit2(
      this.strm,
      y.level,
      y.method,
      y.windowBits,
      y.memLevel,
      y.strategy
    );
    if (S !== c)
      throw new Error(n[S]);
    if (y.header && t.deflateSetHeader(this.strm, y.header), y.dictionary) {
      var F;
      if (typeof y.dictionary == "string" ? F = r.string2buf(y.dictionary) : i.call(y.dictionary) === "[object ArrayBuffer]" ? F = new Uint8Array(y.dictionary) : F = y.dictionary, S = t.deflateSetDictionary(this.strm, F), S !== c)
        throw new Error(n[S]);
      this._dict_set = !0;
    }
  }
  m.prototype.push = function(x, y) {
    var S = this.strm, F = this.options.chunkSize, k, M;
    if (this.ended)
      return !1;
    M = y === ~~y ? y : y === !0 ? s : a, typeof x == "string" ? S.input = r.string2buf(x) : i.call(x) === "[object ArrayBuffer]" ? S.input = new Uint8Array(x) : S.input = x, S.next_in = 0, S.avail_in = S.input.length;
    do {
      if (S.avail_out === 0 && (S.output = new e.Buf8(F), S.next_out = 0, S.avail_out = F), k = t.deflate(S, M), k !== l && k !== c)
        return this.onEnd(k), this.ended = !0, !1;
      (S.avail_out === 0 || S.avail_in === 0 && (M === s || M === d)) && (this.options.to === "string" ? this.onData(r.buf2binstring(e.shrinkBuf(S.output, S.next_out))) : this.onData(e.shrinkBuf(S.output, S.next_out)));
    } while ((S.avail_in > 0 || S.avail_out === 0) && k !== l);
    return M === s ? (k = t.deflateEnd(this.strm), this.onEnd(k), this.ended = !0, k === c) : (M === d && (this.onEnd(c), S.avail_out = 0), !0);
  }, m.prototype.onData = function(x) {
    this.chunks.push(x);
  }, m.prototype.onEnd = function(x) {
    x === c && (this.options.to === "string" ? this.result = this.chunks.join("") : this.result = e.flattenChunks(this.chunks)), this.chunks = [], this.err = x, this.msg = this.strm.msg;
  };
  function p(x, y) {
    var S = new m(y);
    if (S.push(x, !0), S.err)
      throw S.msg || n[S.err];
    return S.result;
  }
  function g(x, y) {
    return y = y || {}, y.raw = !0, p(x, y);
  }
  function v(x, y) {
    return y = y || {}, y.gzip = !0, p(x, y);
  }
  return Lr.Deflate = m, Lr.deflate = p, Lr.deflateRaw = g, Lr.gzip = v, Lr;
}
var Nr = {}, Te = {}, Yo, ws;
function ep() {
  if (ws) return Yo;
  ws = 1;
  var t = 30, e = 12;
  return Yo = function(n, o) {
    var i, a, s, c, l, d, u, f, h, m, p, g, v, x, y, S, F, k, M, C, R, N, T, q, z;
    i = n.state, a = n.next_in, q = n.input, s = a + (n.avail_in - 5), c = n.next_out, z = n.output, l = c - (o - n.avail_out), d = c + (n.avail_out - 257), u = i.dmax, f = i.wsize, h = i.whave, m = i.wnext, p = i.window, g = i.hold, v = i.bits, x = i.lencode, y = i.distcode, S = (1 << i.lenbits) - 1, F = (1 << i.distbits) - 1;
    t:
      do {
        v < 15 && (g += q[a++] << v, v += 8, g += q[a++] << v, v += 8), k = x[g & S];
        e:
          for (; ; ) {
            if (M = k >>> 24, g >>>= M, v -= M, M = k >>> 16 & 255, M === 0)
              z[c++] = k & 65535;
            else if (M & 16) {
              C = k & 65535, M &= 15, M && (v < M && (g += q[a++] << v, v += 8), C += g & (1 << M) - 1, g >>>= M, v -= M), v < 15 && (g += q[a++] << v, v += 8, g += q[a++] << v, v += 8), k = y[g & F];
              r:
                for (; ; ) {
                  if (M = k >>> 24, g >>>= M, v -= M, M = k >>> 16 & 255, M & 16) {
                    if (R = k & 65535, M &= 15, v < M && (g += q[a++] << v, v += 8, v < M && (g += q[a++] << v, v += 8)), R += g & (1 << M) - 1, R > u) {
                      n.msg = "invalid distance too far back", i.mode = t;
                      break t;
                    }
                    if (g >>>= M, v -= M, M = c - l, R > M) {
                      if (M = R - M, M > h && i.sane) {
                        n.msg = "invalid distance too far back", i.mode = t;
                        break t;
                      }
                      if (N = 0, T = p, m === 0) {
                        if (N += f - M, M < C) {
                          C -= M;
                          do
                            z[c++] = p[N++];
                          while (--M);
                          N = c - R, T = z;
                        }
                      } else if (m < M) {
                        if (N += f + m - M, M -= m, M < C) {
                          C -= M;
                          do
                            z[c++] = p[N++];
                          while (--M);
                          if (N = 0, m < C) {
                            M = m, C -= M;
                            do
                              z[c++] = p[N++];
                            while (--M);
                            N = c - R, T = z;
                          }
                        }
                      } else if (N += m - M, M < C) {
                        C -= M;
                        do
                          z[c++] = p[N++];
                        while (--M);
                        N = c - R, T = z;
                      }
                      for (; C > 2; )
                        z[c++] = T[N++], z[c++] = T[N++], z[c++] = T[N++], C -= 3;
                      C && (z[c++] = T[N++], C > 1 && (z[c++] = T[N++]));
                    } else {
                      N = c - R;
                      do
                        z[c++] = z[N++], z[c++] = z[N++], z[c++] = z[N++], C -= 3;
                      while (C > 2);
                      C && (z[c++] = z[N++], C > 1 && (z[c++] = z[N++]));
                    }
                  } else if (M & 64) {
                    n.msg = "invalid distance code", i.mode = t;
                    break t;
                  } else {
                    k = y[(k & 65535) + (g & (1 << M) - 1)];
                    continue r;
                  }
                  break;
                }
            } else if (M & 64)
              if (M & 32) {
                i.mode = e;
                break t;
              } else {
                n.msg = "invalid literal/length code", i.mode = t;
                break t;
              }
            else {
              k = x[(k & 65535) + (g & (1 << M) - 1)];
              continue e;
            }
            break;
          }
      } while (a < s && c < d);
    C = v >> 3, a -= C, v -= C << 3, g &= (1 << v) - 1, n.next_in = a, n.next_out = c, n.avail_in = a < s ? 5 + (s - a) : 5 - (a - s), n.avail_out = c < d ? 257 + (d - c) : 257 - (c - d), i.hold = g, i.bits = v;
  }, Yo;
}
var Vo, Ss;
function rp() {
  if (Ss) return Vo;
  Ss = 1;
  var t = cr(), e = 15, r = 852, n = 592, o = 0, i = 1, a = 2, s = [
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
  ], c = [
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
  ], l = [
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
  return Vo = function(f, h, m, p, g, v, x, y) {
    var S = y.bits, F = 0, k = 0, M = 0, C = 0, R = 0, N = 0, T = 0, q = 0, z = 0, X = 0, Z, ot, K, J, P, Y = null, O = 0, Q, $ = new t.Buf16(e + 1), ht = new t.Buf16(e + 1), st = null, yt = 0, vt, kt, I;
    for (F = 0; F <= e; F++)
      $[F] = 0;
    for (k = 0; k < p; k++)
      $[h[m + k]]++;
    for (R = S, C = e; C >= 1 && $[C] === 0; C--)
      ;
    if (R > C && (R = C), C === 0)
      return g[v++] = 1 << 24 | 64 << 16 | 0, g[v++] = 1 << 24 | 64 << 16 | 0, y.bits = 1, 0;
    for (M = 1; M < C && $[M] === 0; M++)
      ;
    for (R < M && (R = M), q = 1, F = 1; F <= e; F++)
      if (q <<= 1, q -= $[F], q < 0)
        return -1;
    if (q > 0 && (f === o || C !== 1))
      return -1;
    for (ht[1] = 0, F = 1; F < e; F++)
      ht[F + 1] = ht[F] + $[F];
    for (k = 0; k < p; k++)
      h[m + k] !== 0 && (x[ht[h[m + k]]++] = k);
    if (f === o ? (Y = st = x, Q = 19) : f === i ? (Y = s, O -= 257, st = c, yt -= 257, Q = 256) : (Y = l, st = d, Q = -1), X = 0, k = 0, F = M, P = v, N = R, T = 0, K = -1, z = 1 << R, J = z - 1, f === i && z > r || f === a && z > n)
      return 1;
    for (; ; ) {
      vt = F - T, x[k] < Q ? (kt = 0, I = x[k]) : x[k] > Q ? (kt = st[yt + x[k]], I = Y[O + x[k]]) : (kt = 96, I = 0), Z = 1 << F - T, ot = 1 << N, M = ot;
      do
        ot -= Z, g[P + (X >> T) + ot] = vt << 24 | kt << 16 | I | 0;
      while (ot !== 0);
      for (Z = 1 << F - 1; X & Z; )
        Z >>= 1;
      if (Z !== 0 ? (X &= Z - 1, X += Z) : X = 0, k++, --$[F] === 0) {
        if (F === C)
          break;
        F = h[m + x[k]];
      }
      if (F > R && (X & J) !== K) {
        for (T === 0 && (T = R), P += M, N = F - T, q = 1 << N; N + T < C && (q -= $[N + T], !(q <= 0)); )
          N++, q <<= 1;
        if (z += 1 << N, f === i && z > r || f === a && z > n)
          return 1;
        K = X & J, g[K] = R << 24 | N << 16 | P - v | 0;
      }
    }
    return X !== 0 && (g[P + X] = F - T << 24 | 64 << 16 | 0), y.bits = R, 0;
  }, Vo;
}
var Fs;
function np() {
  if (Fs) return Te;
  Fs = 1;
  var t = cr(), e = xl(), r = vl(), n = ep(), o = rp(), i = 0, a = 1, s = 2, c = 4, l = 5, d = 6, u = 0, f = 1, h = 2, m = -2, p = -3, g = -4, v = -5, x = 8, y = 1, S = 2, F = 3, k = 4, M = 5, C = 6, R = 7, N = 8, T = 9, q = 10, z = 11, X = 12, Z = 13, ot = 14, K = 15, J = 16, P = 17, Y = 18, O = 19, Q = 20, $ = 21, ht = 22, st = 23, yt = 24, vt = 25, kt = 26, I = 27, H = 28, U = 29, gt = 30, D = 31, mt = 32, W = 852, V = 592, ft = 15, rt = ft;
  function St(B) {
    return (B >>> 24 & 255) + (B >>> 8 & 65280) + ((B & 65280) << 8) + ((B & 255) << 24);
  }
  function xt() {
    this.mode = 0, this.last = !1, this.wrap = 0, this.havedict = !1, this.flags = 0, this.dmax = 0, this.check = 0, this.total = 0, this.head = null, this.wbits = 0, this.wsize = 0, this.whave = 0, this.wnext = 0, this.window = null, this.hold = 0, this.bits = 0, this.length = 0, this.offset = 0, this.extra = 0, this.lencode = null, this.distcode = null, this.lenbits = 0, this.distbits = 0, this.ncode = 0, this.nlen = 0, this.ndist = 0, this.have = 0, this.next = null, this.lens = new t.Buf16(320), this.work = new t.Buf16(288), this.lendyn = null, this.distdyn = null, this.sane = 0, this.back = 0, this.was = 0;
  }
  function Ct(B) {
    var it;
    return !B || !B.state ? m : (it = B.state, B.total_in = B.total_out = it.total = 0, B.msg = "", it.wrap && (B.adler = it.wrap & 1), it.mode = y, it.last = 0, it.havedict = 0, it.dmax = 32768, it.head = null, it.hold = 0, it.bits = 0, it.lencode = it.lendyn = new t.Buf32(W), it.distcode = it.distdyn = new t.Buf32(V), it.sane = 1, it.back = -1, u);
  }
  function Dt(B) {
    var it;
    return !B || !B.state ? m : (it = B.state, it.wsize = 0, it.whave = 0, it.wnext = 0, Ct(B));
  }
  function It(B, it) {
    var _, pt;
    return !B || !B.state || (pt = B.state, it < 0 ? (_ = 0, it = -it) : (_ = (it >> 4) + 1, it < 48 && (it &= 15)), it && (it < 8 || it > 15)) ? m : (pt.window !== null && pt.wbits !== it && (pt.window = null), pt.wrap = _, pt.wbits = it, Dt(B));
  }
  function Pt(B, it) {
    var _, pt;
    return B ? (pt = new xt(), B.state = pt, pt.window = null, _ = It(B, it), _ !== u && (B.state = null), _) : m;
  }
  function Lt(B) {
    return Pt(B, rt);
  }
  var Ht = !0, Wt, $t;
  function Bt(B) {
    if (Ht) {
      var it;
      for (Wt = new t.Buf32(512), $t = new t.Buf32(32), it = 0; it < 144; )
        B.lens[it++] = 8;
      for (; it < 256; )
        B.lens[it++] = 9;
      for (; it < 280; )
        B.lens[it++] = 7;
      for (; it < 288; )
        B.lens[it++] = 8;
      for (o(a, B.lens, 0, 288, Wt, 0, B.work, { bits: 9 }), it = 0; it < 32; )
        B.lens[it++] = 5;
      o(s, B.lens, 0, 32, $t, 0, B.work, { bits: 5 }), Ht = !1;
    }
    B.lencode = Wt, B.lenbits = 9, B.distcode = $t, B.distbits = 5;
  }
  function wt(B, it, _, pt) {
    var At, b = B.state;
    return b.window === null && (b.wsize = 1 << b.wbits, b.wnext = 0, b.whave = 0, b.window = new t.Buf8(b.wsize)), pt >= b.wsize ? (t.arraySet(b.window, it, _ - b.wsize, b.wsize, 0), b.wnext = 0, b.whave = b.wsize) : (At = b.wsize - b.wnext, At > pt && (At = pt), t.arraySet(b.window, it, _ - pt, At, b.wnext), pt -= At, pt ? (t.arraySet(b.window, it, _ - pt, pt, 0), b.wnext = pt, b.whave = b.wsize) : (b.wnext += At, b.wnext === b.wsize && (b.wnext = 0), b.whave < b.wsize && (b.whave += At))), 0;
  }
  function A(B, it) {
    var _, pt, At, b, lt, ut, E, G, at, Nt, _t, Et, Ut, Ve, Qt = 0, Xt, ie, ce, ge, En, Tn, ne, Ee, se = new t.Buf8(4), Je, Oe, Va = (
      /* permutation of code lengths */
      [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15]
    );
    if (!B || !B.state || !B.output || !B.input && B.avail_in !== 0)
      return m;
    _ = B.state, _.mode === X && (_.mode = Z), lt = B.next_out, At = B.output, E = B.avail_out, b = B.next_in, pt = B.input, ut = B.avail_in, G = _.hold, at = _.bits, Nt = ut, _t = E, Ee = u;
    t:
      for (; ; )
        switch (_.mode) {
          case y:
            if (_.wrap === 0) {
              _.mode = Z;
              break;
            }
            for (; at < 16; ) {
              if (ut === 0)
                break t;
              ut--, G += pt[b++] << at, at += 8;
            }
            if (_.wrap & 2 && G === 35615) {
              _.check = 0, se[0] = G & 255, se[1] = G >>> 8 & 255, _.check = r(_.check, se, 2, 0), G = 0, at = 0, _.mode = S;
              break;
            }
            if (_.flags = 0, _.head && (_.head.done = !1), !(_.wrap & 1) || /* check if zlib header allowed */
            (((G & 255) << 8) + (G >> 8)) % 31) {
              B.msg = "incorrect header check", _.mode = gt;
              break;
            }
            if ((G & 15) !== x) {
              B.msg = "unknown compression method", _.mode = gt;
              break;
            }
            if (G >>>= 4, at -= 4, ne = (G & 15) + 8, _.wbits === 0)
              _.wbits = ne;
            else if (ne > _.wbits) {
              B.msg = "invalid window size", _.mode = gt;
              break;
            }
            _.dmax = 1 << ne, B.adler = _.check = 1, _.mode = G & 512 ? q : X, G = 0, at = 0;
            break;
          case S:
            for (; at < 16; ) {
              if (ut === 0)
                break t;
              ut--, G += pt[b++] << at, at += 8;
            }
            if (_.flags = G, (_.flags & 255) !== x) {
              B.msg = "unknown compression method", _.mode = gt;
              break;
            }
            if (_.flags & 57344) {
              B.msg = "unknown header flags set", _.mode = gt;
              break;
            }
            _.head && (_.head.text = G >> 8 & 1), _.flags & 512 && (se[0] = G & 255, se[1] = G >>> 8 & 255, _.check = r(_.check, se, 2, 0)), G = 0, at = 0, _.mode = F;
          case F:
            for (; at < 32; ) {
              if (ut === 0)
                break t;
              ut--, G += pt[b++] << at, at += 8;
            }
            _.head && (_.head.time = G), _.flags & 512 && (se[0] = G & 255, se[1] = G >>> 8 & 255, se[2] = G >>> 16 & 255, se[3] = G >>> 24 & 255, _.check = r(_.check, se, 4, 0)), G = 0, at = 0, _.mode = k;
          case k:
            for (; at < 16; ) {
              if (ut === 0)
                break t;
              ut--, G += pt[b++] << at, at += 8;
            }
            _.head && (_.head.xflags = G & 255, _.head.os = G >> 8), _.flags & 512 && (se[0] = G & 255, se[1] = G >>> 8 & 255, _.check = r(_.check, se, 2, 0)), G = 0, at = 0, _.mode = M;
          case M:
            if (_.flags & 1024) {
              for (; at < 16; ) {
                if (ut === 0)
                  break t;
                ut--, G += pt[b++] << at, at += 8;
              }
              _.length = G, _.head && (_.head.extra_len = G), _.flags & 512 && (se[0] = G & 255, se[1] = G >>> 8 & 255, _.check = r(_.check, se, 2, 0)), G = 0, at = 0;
            } else _.head && (_.head.extra = null);
            _.mode = C;
          case C:
            if (_.flags & 1024 && (Et = _.length, Et > ut && (Et = ut), Et && (_.head && (ne = _.head.extra_len - _.length, _.head.extra || (_.head.extra = new Array(_.head.extra_len)), t.arraySet(
              _.head.extra,
              pt,
              b,
              // extra field is limited to 65536 bytes
              // - no need for additional size check
              Et,
              /*len + copy > state.head.extra_max - len ? state.head.extra_max : copy,*/
              ne
            )), _.flags & 512 && (_.check = r(_.check, pt, Et, b)), ut -= Et, b += Et, _.length -= Et), _.length))
              break t;
            _.length = 0, _.mode = R;
          case R:
            if (_.flags & 2048) {
              if (ut === 0)
                break t;
              Et = 0;
              do
                ne = pt[b + Et++], _.head && ne && _.length < 65536 && (_.head.name += String.fromCharCode(ne));
              while (ne && Et < ut);
              if (_.flags & 512 && (_.check = r(_.check, pt, Et, b)), ut -= Et, b += Et, ne)
                break t;
            } else _.head && (_.head.name = null);
            _.length = 0, _.mode = N;
          case N:
            if (_.flags & 4096) {
              if (ut === 0)
                break t;
              Et = 0;
              do
                ne = pt[b + Et++], _.head && ne && _.length < 65536 && (_.head.comment += String.fromCharCode(ne));
              while (ne && Et < ut);
              if (_.flags & 512 && (_.check = r(_.check, pt, Et, b)), ut -= Et, b += Et, ne)
                break t;
            } else _.head && (_.head.comment = null);
            _.mode = T;
          case T:
            if (_.flags & 512) {
              for (; at < 16; ) {
                if (ut === 0)
                  break t;
                ut--, G += pt[b++] << at, at += 8;
              }
              if (G !== (_.check & 65535)) {
                B.msg = "header crc mismatch", _.mode = gt;
                break;
              }
              G = 0, at = 0;
            }
            _.head && (_.head.hcrc = _.flags >> 9 & 1, _.head.done = !0), B.adler = _.check = 0, _.mode = X;
            break;
          case q:
            for (; at < 32; ) {
              if (ut === 0)
                break t;
              ut--, G += pt[b++] << at, at += 8;
            }
            B.adler = _.check = St(G), G = 0, at = 0, _.mode = z;
          case z:
            if (_.havedict === 0)
              return B.next_out = lt, B.avail_out = E, B.next_in = b, B.avail_in = ut, _.hold = G, _.bits = at, h;
            B.adler = _.check = 1, _.mode = X;
          case X:
            if (it === l || it === d)
              break t;
          case Z:
            if (_.last) {
              G >>>= at & 7, at -= at & 7, _.mode = I;
              break;
            }
            for (; at < 3; ) {
              if (ut === 0)
                break t;
              ut--, G += pt[b++] << at, at += 8;
            }
            switch (_.last = G & 1, G >>>= 1, at -= 1, G & 3) {
              case 0:
                _.mode = ot;
                break;
              case 1:
                if (Bt(_), _.mode = Q, it === d) {
                  G >>>= 2, at -= 2;
                  break t;
                }
                break;
              case 2:
                _.mode = P;
                break;
              case 3:
                B.msg = "invalid block type", _.mode = gt;
            }
            G >>>= 2, at -= 2;
            break;
          case ot:
            for (G >>>= at & 7, at -= at & 7; at < 32; ) {
              if (ut === 0)
                break t;
              ut--, G += pt[b++] << at, at += 8;
            }
            if ((G & 65535) !== (G >>> 16 ^ 65535)) {
              B.msg = "invalid stored block lengths", _.mode = gt;
              break;
            }
            if (_.length = G & 65535, G = 0, at = 0, _.mode = K, it === d)
              break t;
          case K:
            _.mode = J;
          case J:
            if (Et = _.length, Et) {
              if (Et > ut && (Et = ut), Et > E && (Et = E), Et === 0)
                break t;
              t.arraySet(At, pt, b, Et, lt), ut -= Et, b += Et, E -= Et, lt += Et, _.length -= Et;
              break;
            }
            _.mode = X;
            break;
          case P:
            for (; at < 14; ) {
              if (ut === 0)
                break t;
              ut--, G += pt[b++] << at, at += 8;
            }
            if (_.nlen = (G & 31) + 257, G >>>= 5, at -= 5, _.ndist = (G & 31) + 1, G >>>= 5, at -= 5, _.ncode = (G & 15) + 4, G >>>= 4, at -= 4, _.nlen > 286 || _.ndist > 30) {
              B.msg = "too many length or distance symbols", _.mode = gt;
              break;
            }
            _.have = 0, _.mode = Y;
          case Y:
            for (; _.have < _.ncode; ) {
              for (; at < 3; ) {
                if (ut === 0)
                  break t;
                ut--, G += pt[b++] << at, at += 8;
              }
              _.lens[Va[_.have++]] = G & 7, G >>>= 3, at -= 3;
            }
            for (; _.have < 19; )
              _.lens[Va[_.have++]] = 0;
            if (_.lencode = _.lendyn, _.lenbits = 7, Je = { bits: _.lenbits }, Ee = o(i, _.lens, 0, 19, _.lencode, 0, _.work, Je), _.lenbits = Je.bits, Ee) {
              B.msg = "invalid code lengths set", _.mode = gt;
              break;
            }
            _.have = 0, _.mode = O;
          case O:
            for (; _.have < _.nlen + _.ndist; ) {
              for (; Qt = _.lencode[G & (1 << _.lenbits) - 1], Xt = Qt >>> 24, ie = Qt >>> 16 & 255, ce = Qt & 65535, !(Xt <= at); ) {
                if (ut === 0)
                  break t;
                ut--, G += pt[b++] << at, at += 8;
              }
              if (ce < 16)
                G >>>= Xt, at -= Xt, _.lens[_.have++] = ce;
              else {
                if (ce === 16) {
                  for (Oe = Xt + 2; at < Oe; ) {
                    if (ut === 0)
                      break t;
                    ut--, G += pt[b++] << at, at += 8;
                  }
                  if (G >>>= Xt, at -= Xt, _.have === 0) {
                    B.msg = "invalid bit length repeat", _.mode = gt;
                    break;
                  }
                  ne = _.lens[_.have - 1], Et = 3 + (G & 3), G >>>= 2, at -= 2;
                } else if (ce === 17) {
                  for (Oe = Xt + 3; at < Oe; ) {
                    if (ut === 0)
                      break t;
                    ut--, G += pt[b++] << at, at += 8;
                  }
                  G >>>= Xt, at -= Xt, ne = 0, Et = 3 + (G & 7), G >>>= 3, at -= 3;
                } else {
                  for (Oe = Xt + 7; at < Oe; ) {
                    if (ut === 0)
                      break t;
                    ut--, G += pt[b++] << at, at += 8;
                  }
                  G >>>= Xt, at -= Xt, ne = 0, Et = 11 + (G & 127), G >>>= 7, at -= 7;
                }
                if (_.have + Et > _.nlen + _.ndist) {
                  B.msg = "invalid bit length repeat", _.mode = gt;
                  break;
                }
                for (; Et--; )
                  _.lens[_.have++] = ne;
              }
            }
            if (_.mode === gt)
              break;
            if (_.lens[256] === 0) {
              B.msg = "invalid code -- missing end-of-block", _.mode = gt;
              break;
            }
            if (_.lenbits = 9, Je = { bits: _.lenbits }, Ee = o(a, _.lens, 0, _.nlen, _.lencode, 0, _.work, Je), _.lenbits = Je.bits, Ee) {
              B.msg = "invalid literal/lengths set", _.mode = gt;
              break;
            }
            if (_.distbits = 6, _.distcode = _.distdyn, Je = { bits: _.distbits }, Ee = o(s, _.lens, _.nlen, _.ndist, _.distcode, 0, _.work, Je), _.distbits = Je.bits, Ee) {
              B.msg = "invalid distances set", _.mode = gt;
              break;
            }
            if (_.mode = Q, it === d)
              break t;
          case Q:
            _.mode = $;
          case $:
            if (ut >= 6 && E >= 258) {
              B.next_out = lt, B.avail_out = E, B.next_in = b, B.avail_in = ut, _.hold = G, _.bits = at, n(B, _t), lt = B.next_out, At = B.output, E = B.avail_out, b = B.next_in, pt = B.input, ut = B.avail_in, G = _.hold, at = _.bits, _.mode === X && (_.back = -1);
              break;
            }
            for (_.back = 0; Qt = _.lencode[G & (1 << _.lenbits) - 1], Xt = Qt >>> 24, ie = Qt >>> 16 & 255, ce = Qt & 65535, !(Xt <= at); ) {
              if (ut === 0)
                break t;
              ut--, G += pt[b++] << at, at += 8;
            }
            if (ie && !(ie & 240)) {
              for (ge = Xt, En = ie, Tn = ce; Qt = _.lencode[Tn + ((G & (1 << ge + En) - 1) >> ge)], Xt = Qt >>> 24, ie = Qt >>> 16 & 255, ce = Qt & 65535, !(ge + Xt <= at); ) {
                if (ut === 0)
                  break t;
                ut--, G += pt[b++] << at, at += 8;
              }
              G >>>= ge, at -= ge, _.back += ge;
            }
            if (G >>>= Xt, at -= Xt, _.back += Xt, _.length = ce, ie === 0) {
              _.mode = kt;
              break;
            }
            if (ie & 32) {
              _.back = -1, _.mode = X;
              break;
            }
            if (ie & 64) {
              B.msg = "invalid literal/length code", _.mode = gt;
              break;
            }
            _.extra = ie & 15, _.mode = ht;
          case ht:
            if (_.extra) {
              for (Oe = _.extra; at < Oe; ) {
                if (ut === 0)
                  break t;
                ut--, G += pt[b++] << at, at += 8;
              }
              _.length += G & (1 << _.extra) - 1, G >>>= _.extra, at -= _.extra, _.back += _.extra;
            }
            _.was = _.length, _.mode = st;
          case st:
            for (; Qt = _.distcode[G & (1 << _.distbits) - 1], Xt = Qt >>> 24, ie = Qt >>> 16 & 255, ce = Qt & 65535, !(Xt <= at); ) {
              if (ut === 0)
                break t;
              ut--, G += pt[b++] << at, at += 8;
            }
            if (!(ie & 240)) {
              for (ge = Xt, En = ie, Tn = ce; Qt = _.distcode[Tn + ((G & (1 << ge + En) - 1) >> ge)], Xt = Qt >>> 24, ie = Qt >>> 16 & 255, ce = Qt & 65535, !(ge + Xt <= at); ) {
                if (ut === 0)
                  break t;
                ut--, G += pt[b++] << at, at += 8;
              }
              G >>>= ge, at -= ge, _.back += ge;
            }
            if (G >>>= Xt, at -= Xt, _.back += Xt, ie & 64) {
              B.msg = "invalid distance code", _.mode = gt;
              break;
            }
            _.offset = ce, _.extra = ie & 15, _.mode = yt;
          case yt:
            if (_.extra) {
              for (Oe = _.extra; at < Oe; ) {
                if (ut === 0)
                  break t;
                ut--, G += pt[b++] << at, at += 8;
              }
              _.offset += G & (1 << _.extra) - 1, G >>>= _.extra, at -= _.extra, _.back += _.extra;
            }
            if (_.offset > _.dmax) {
              B.msg = "invalid distance too far back", _.mode = gt;
              break;
            }
            _.mode = vt;
          case vt:
            if (E === 0)
              break t;
            if (Et = _t - E, _.offset > Et) {
              if (Et = _.offset - Et, Et > _.whave && _.sane) {
                B.msg = "invalid distance too far back", _.mode = gt;
                break;
              }
              Et > _.wnext ? (Et -= _.wnext, Ut = _.wsize - Et) : Ut = _.wnext - Et, Et > _.length && (Et = _.length), Ve = _.window;
            } else
              Ve = At, Ut = lt - _.offset, Et = _.length;
            Et > E && (Et = E), E -= Et, _.length -= Et;
            do
              At[lt++] = Ve[Ut++];
            while (--Et);
            _.length === 0 && (_.mode = $);
            break;
          case kt:
            if (E === 0)
              break t;
            At[lt++] = _.length, E--, _.mode = $;
            break;
          case I:
            if (_.wrap) {
              for (; at < 32; ) {
                if (ut === 0)
                  break t;
                ut--, G |= pt[b++] << at, at += 8;
              }
              if (_t -= E, B.total_out += _t, _.total += _t, _t && (B.adler = _.check = /*UPDATE(state.check, put - _out, _out);*/
              _.flags ? r(_.check, At, _t, lt - _t) : e(_.check, At, _t, lt - _t)), _t = E, (_.flags ? G : St(G)) !== _.check) {
                B.msg = "incorrect data check", _.mode = gt;
                break;
              }
              G = 0, at = 0;
            }
            _.mode = H;
          case H:
            if (_.wrap && _.flags) {
              for (; at < 32; ) {
                if (ut === 0)
                  break t;
                ut--, G += pt[b++] << at, at += 8;
              }
              if (G !== (_.total & 4294967295)) {
                B.msg = "incorrect length check", _.mode = gt;
                break;
              }
              G = 0, at = 0;
            }
            _.mode = U;
          case U:
            Ee = f;
            break t;
          case gt:
            Ee = p;
            break t;
          case D:
            return g;
          case mt:
          default:
            return m;
        }
    return B.next_out = lt, B.avail_out = E, B.next_in = b, B.avail_in = ut, _.hold = G, _.bits = at, (_.wsize || _t !== B.avail_out && _.mode < gt && (_.mode < I || it !== c)) && wt(B, B.output, B.next_out, _t - B.avail_out), Nt -= B.avail_in, _t -= B.avail_out, B.total_in += Nt, B.total_out += _t, _.total += _t, _.wrap && _t && (B.adler = _.check = /*UPDATE(state.check, strm.next_out - _out, _out);*/
    _.flags ? r(_.check, At, _t, B.next_out - _t) : e(_.check, At, _t, B.next_out - _t)), B.data_type = _.bits + (_.last ? 64 : 0) + (_.mode === X ? 128 : 0) + (_.mode === Q || _.mode === K ? 256 : 0), (Nt === 0 && _t === 0 || it === c) && Ee === u && (Ee = v), Ee;
  }
  function j(B) {
    if (!B || !B.state)
      return m;
    var it = B.state;
    return it.window && (it.window = null), B.state = null, u;
  }
  function ct(B, it) {
    var _;
    return !B || !B.state || (_ = B.state, !(_.wrap & 2)) ? m : (_.head = it, it.done = !1, u);
  }
  function nt(B, it) {
    var _ = it.length, pt, At, b;
    return !B || !B.state || (pt = B.state, pt.wrap !== 0 && pt.mode !== z) ? m : pt.mode === z && (At = 1, At = e(At, it, _, 0), At !== pt.check) ? p : (b = wt(B, it, _, _), b ? (pt.mode = D, g) : (pt.havedict = 1, u));
  }
  return Te.inflateReset = Dt, Te.inflateReset2 = It, Te.inflateResetKeep = Ct, Te.inflateInit = Lt, Te.inflateInit2 = Pt, Te.inflate = A, Te.inflateEnd = j, Te.inflateGetHeader = ct, Te.inflateSetDictionary = nt, Te.inflateInfo = "pako inflate (from Nodeca project)", Te;
}
var Jo, As;
function Sl() {
  return As || (As = 1, Jo = {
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
  }), Jo;
}
var Zo, ks;
function op() {
  if (ks) return Zo;
  ks = 1;
  function t() {
    this.text = 0, this.time = 0, this.xflags = 0, this.os = 0, this.extra = null, this.extra_len = 0, this.name = "", this.comment = "", this.hcrc = 0, this.done = !1;
  }
  return Zo = t, Zo;
}
var _s;
function ip() {
  if (_s) return Nr;
  _s = 1;
  var t = np(), e = cr(), r = bl(), n = Sl(), o = sa(), i = wl(), a = op(), s = Object.prototype.toString;
  function c(u) {
    if (!(this instanceof c)) return new c(u);
    this.options = e.assign({
      chunkSize: 16384,
      windowBits: 0,
      to: ""
    }, u || {});
    var f = this.options;
    f.raw && f.windowBits >= 0 && f.windowBits < 16 && (f.windowBits = -f.windowBits, f.windowBits === 0 && (f.windowBits = -15)), f.windowBits >= 0 && f.windowBits < 16 && !(u && u.windowBits) && (f.windowBits += 32), f.windowBits > 15 && f.windowBits < 48 && (f.windowBits & 15 || (f.windowBits |= 15)), this.err = 0, this.msg = "", this.ended = !1, this.chunks = [], this.strm = new i(), this.strm.avail_out = 0;
    var h = t.inflateInit2(
      this.strm,
      f.windowBits
    );
    if (h !== n.Z_OK)
      throw new Error(o[h]);
    if (this.header = new a(), t.inflateGetHeader(this.strm, this.header), f.dictionary && (typeof f.dictionary == "string" ? f.dictionary = r.string2buf(f.dictionary) : s.call(f.dictionary) === "[object ArrayBuffer]" && (f.dictionary = new Uint8Array(f.dictionary)), f.raw && (h = t.inflateSetDictionary(this.strm, f.dictionary), h !== n.Z_OK)))
      throw new Error(o[h]);
  }
  c.prototype.push = function(u, f) {
    var h = this.strm, m = this.options.chunkSize, p = this.options.dictionary, g, v, x, y, S, F = !1;
    if (this.ended)
      return !1;
    v = f === ~~f ? f : f === !0 ? n.Z_FINISH : n.Z_NO_FLUSH, typeof u == "string" ? h.input = r.binstring2buf(u) : s.call(u) === "[object ArrayBuffer]" ? h.input = new Uint8Array(u) : h.input = u, h.next_in = 0, h.avail_in = h.input.length;
    do {
      if (h.avail_out === 0 && (h.output = new e.Buf8(m), h.next_out = 0, h.avail_out = m), g = t.inflate(h, n.Z_NO_FLUSH), g === n.Z_NEED_DICT && p && (g = t.inflateSetDictionary(this.strm, p)), g === n.Z_BUF_ERROR && F === !0 && (g = n.Z_OK, F = !1), g !== n.Z_STREAM_END && g !== n.Z_OK)
        return this.onEnd(g), this.ended = !0, !1;
      h.next_out && (h.avail_out === 0 || g === n.Z_STREAM_END || h.avail_in === 0 && (v === n.Z_FINISH || v === n.Z_SYNC_FLUSH)) && (this.options.to === "string" ? (x = r.utf8border(h.output, h.next_out), y = h.next_out - x, S = r.buf2string(h.output, x), h.next_out = y, h.avail_out = m - y, y && e.arraySet(h.output, h.output, x, y, 0), this.onData(S)) : this.onData(e.shrinkBuf(h.output, h.next_out))), h.avail_in === 0 && h.avail_out === 0 && (F = !0);
    } while ((h.avail_in > 0 || h.avail_out === 0) && g !== n.Z_STREAM_END);
    return g === n.Z_STREAM_END && (v = n.Z_FINISH), v === n.Z_FINISH ? (g = t.inflateEnd(this.strm), this.onEnd(g), this.ended = !0, g === n.Z_OK) : (v === n.Z_SYNC_FLUSH && (this.onEnd(n.Z_OK), h.avail_out = 0), !0);
  }, c.prototype.onData = function(u) {
    this.chunks.push(u);
  }, c.prototype.onEnd = function(u) {
    u === n.Z_OK && (this.options.to === "string" ? this.result = this.chunks.join("") : this.result = e.flattenChunks(this.chunks)), this.chunks = [], this.err = u, this.msg = this.strm.msg;
  };
  function l(u, f) {
    var h = new c(f);
    if (h.push(u, !0), h.err)
      throw h.msg || o[h.err];
    return h.result;
  }
  function d(u, f) {
    return f = f || {}, f.raw = !0, l(u, f);
  }
  return Nr.Inflate = c, Nr.inflate = l, Nr.inflateRaw = d, Nr.ungzip = l, Nr;
}
var Ko, Ms;
function ap() {
  if (Ms) return Ko;
  Ms = 1;
  var t = cr().assign, e = tp(), r = ip(), n = Sl(), o = {};
  return t(o, e, r, n), Ko = o, Ko;
}
(function(t) {
  (function() {
    var e = {};
    t.exports = e;
    var r;
    typeof Zh == "function" ? r = ap() : r = self.pako;
    function n() {
      (typeof process > "u" || process.env.NODE_ENV == "development") && console.log.apply(console, arguments);
    }
    (function(o, i) {
      (function() {
        var a = typeof Symbol == "function" && typeof Symbol.iterator == "symbol" ? function(l) {
          return typeof l;
        } : function(l) {
          return l && typeof Symbol == "function" && l.constructor === Symbol && l !== Symbol.prototype ? "symbol" : typeof l;
        }, s = function() {
          function l(d) {
            this.message = "JPEG error: " + d;
          }
          return l.prototype = Error(), l.prototype.name = "JpegError", l.constructor = l;
        }(), c = function() {
          function l(d, u) {
            this.message = d, this.g = u;
          }
          return l.prototype = Error(), l.prototype.name = "DNLMarkerError", l.constructor = l;
        }();
        (function() {
          function l() {
            this.M = null, this.B = -1;
          }
          function d(p, g) {
            for (var v = 0, x = [], y, S, F = 16; 0 < F && !p[F - 1]; ) F--;
            x.push({ children: [], index: 0 });
            var k = x[0], M;
            for (y = 0; y < F; y++) {
              for (S = 0; S < p[y]; S++) {
                for (k = x.pop(), k.children[k.index] = g[v]; 0 < k.index; ) k = x.pop();
                for (k.index++, x.push(k); x.length <= y; ) x.push(M = { children: [], index: 0 }), k.children[k.index] = M.children, k = M;
                v++;
              }
              y + 1 < F && (x.push(M = { children: [], index: 0 }), k.children[k.index] = M.children, k = M);
            }
            return x[0].children;
          }
          function u(p, g, v, x, y, S, F, k, M) {
            function C() {
              if (0 < O) return O--, Y >> O & 1;
              if (Y = p[g++], Y === 255) {
                var ft = p[g++];
                if (ft) {
                  if (ft === 220 && K) {
                    g += 2;
                    var rt = p[g++] << 8 | p[g++];
                    if (0 < rt && rt !== v.g) throw new c("Found DNL marker (0xFFDC) while parsing scan data", rt);
                  }
                  throw new s("unexpected marker " + (Y << 8 | ft).toString(16));
                }
              }
              return O = 7, Y >>> 7;
            }
            function R(ft) {
              for (; ; ) {
                if (ft = ft[C()], typeof ft == "number") return ft;
                if ((typeof ft > "u" ? "undefined" : a(ft)) !== "object") throw new s("invalid huffman sequence");
              }
            }
            function N(ft) {
              for (var rt = 0; 0 < ft; ) rt = rt << 1 | C(), ft--;
              return rt;
            }
            function T(ft) {
              if (ft === 1) return C() === 1 ? 1 : -1;
              var rt = N(ft);
              return rt >= 1 << ft - 1 ? rt : rt + (-1 << ft) + 1;
            }
            function q(ft, rt) {
              var St = R(ft.D);
              for (St = St === 0 ? 0 : T(St), ft.a[rt] = ft.m += St, St = 1; 64 > St; ) {
                var xt = R(ft.o), Ct = xt & 15;
                if (xt >>= 4, Ct === 0) {
                  if (15 > xt) break;
                  St += 16;
                } else St += xt, ft.a[rt + m[St]] = T(Ct), St++;
              }
            }
            function z(ft, rt) {
              var St = R(ft.D);
              St = St === 0 ? 0 : T(St) << M, ft.a[rt] = ft.m += St;
            }
            function X(ft, rt) {
              ft.a[rt] |= C() << M;
            }
            function Z(ft, rt) {
              if (0 < Q) Q--;
              else for (var St = S; St <= F; ) {
                var xt = R(ft.o), Ct = xt & 15;
                if (xt >>= 4, Ct === 0) {
                  if (15 > xt) {
                    Q = N(xt) + (1 << xt) - 1;
                    break;
                  }
                  St += 16;
                } else St += xt, ft.a[rt + m[St]] = T(Ct) * (1 << M), St++;
              }
            }
            function ot(ft, rt) {
              for (var St = S, xt = 0, Ct; St <= F; ) {
                Ct = rt + m[St];
                var Dt = 0 > ft.a[Ct] ? -1 : 1;
                switch ($) {
                  case 0:
                    if (xt = R(ft.o), Ct = xt & 15, xt >>= 4, Ct === 0) 15 > xt ? (Q = N(xt) + (1 << xt), $ = 4) : (xt = 16, $ = 1);
                    else {
                      if (Ct !== 1) throw new s("invalid ACn encoding");
                      ht = T(Ct), $ = xt ? 2 : 3;
                    }
                    continue;
                  case 1:
                  case 2:
                    ft.a[Ct] ? ft.a[Ct] += Dt * (C() << M) : (xt--, xt === 0 && ($ = $ === 2 ? 3 : 0));
                    break;
                  case 3:
                    ft.a[Ct] ? ft.a[Ct] += Dt * (C() << M) : (ft.a[Ct] = ht << M, $ = 0);
                    break;
                  case 4:
                    ft.a[Ct] && (ft.a[Ct] += Dt * (C() << M));
                }
                St++;
              }
              $ === 4 && (Q--, Q === 0 && ($ = 0));
            }
            for (var K = 9 < arguments.length && arguments[9] !== void 0 ? arguments[9] : !1, J = v.P, P = g, Y = 0, O = 0, Q = 0, $ = 0, ht, st = x.length, yt, vt, kt, I, H = v.S ? S === 0 ? k === 0 ? z : X : k === 0 ? Z : ot : q, U = 0, gt = st === 1 ? x[0].c * x[0].l : J * v.O, D, mt; U < gt; ) {
              var W = y ? Math.min(gt - U, y) : gt;
              for (yt = 0; yt < st; yt++) x[yt].m = 0;
              if (Q = 0, st === 1) {
                var V = x[0];
                for (I = 0; I < W; I++) H(V, 64 * ((V.c + 1) * (U / V.c | 0) + U % V.c)), U++;
              } else for (I = 0; I < W; I++) {
                for (yt = 0; yt < st; yt++) for (V = x[yt], D = V.h, mt = V.j, vt = 0; vt < mt; vt++) for (kt = 0; kt < D; kt++) H(V, 64 * ((V.c + 1) * ((U / J | 0) * V.j + vt) + (U % J * V.h + kt)));
                U++;
              }
              if (O = 0, (V = h(p, g)) && V.f && ((0, _util.warn)("decodeScan - unexpected MCU data, current marker is: " + V.f), g = V.offset), V = V && V.F, !V || 65280 >= V) throw new s("marker was not found");
              if (65488 <= V && 65495 >= V) g += 2;
              else break;
            }
            return (V = h(p, g)) && V.f && ((0, _util.warn)("decodeScan - unexpected Scan data, current marker is: " + V.f), g = V.offset), g - P;
          }
          function f(p, g) {
            for (var v = g.c, x = g.l, y = new Int16Array(64), S = 0; S < x; S++) for (var F = 0; F < v; F++) {
              var k = 64 * ((g.c + 1) * S + F), M = y, C = g.G, R = g.a;
              if (!C) throw new s("missing required Quantization Table.");
              for (var N = 0; 64 > N; N += 8) {
                var T = R[k + N], q = R[k + N + 1], z = R[k + N + 2], X = R[k + N + 3], Z = R[k + N + 4], ot = R[k + N + 5], K = R[k + N + 6], J = R[k + N + 7];
                if (T *= C[N], !(q | z | X | Z | ot | K | J)) T = 5793 * T + 512 >> 10, M[N] = T, M[N + 1] = T, M[N + 2] = T, M[N + 3] = T, M[N + 4] = T, M[N + 5] = T, M[N + 6] = T, M[N + 7] = T;
                else {
                  q *= C[N + 1], z *= C[N + 2], X *= C[N + 3], Z *= C[N + 4], ot *= C[N + 5], K *= C[N + 6], J *= C[N + 7];
                  var P = 5793 * T + 128 >> 8, Y = 5793 * Z + 128 >> 8, O = z, Q = K;
                  Z = 2896 * (q - J) + 128 >> 8, J = 2896 * (q + J) + 128 >> 8, X <<= 4, ot <<= 4, P = P + Y + 1 >> 1, Y = P - Y, T = 3784 * O + 1567 * Q + 128 >> 8, O = 1567 * O - 3784 * Q + 128 >> 8, Q = T, Z = Z + ot + 1 >> 1, ot = Z - ot, J = J + X + 1 >> 1, X = J - X, P = P + Q + 1 >> 1, Q = P - Q, Y = Y + O + 1 >> 1, O = Y - O, T = 2276 * Z + 3406 * J + 2048 >> 12, Z = 3406 * Z - 2276 * J + 2048 >> 12, J = T, T = 799 * X + 4017 * ot + 2048 >> 12, X = 4017 * X - 799 * ot + 2048 >> 12, ot = T, M[N] = P + J, M[N + 7] = P - J, M[N + 1] = Y + ot, M[N + 6] = Y - ot, M[N + 2] = O + X, M[N + 5] = O - X, M[N + 3] = Q + Z, M[N + 4] = Q - Z;
                }
              }
              for (C = 0; 8 > C; ++C) T = M[C], q = M[C + 8], z = M[C + 16], X = M[C + 24], Z = M[C + 32], ot = M[C + 40], K = M[C + 48], J = M[C + 56], q | z | X | Z | ot | K | J ? (P = 5793 * T + 2048 >> 12, Y = 5793 * Z + 2048 >> 12, O = z, Q = K, Z = 2896 * (q - J) + 2048 >> 12, J = 2896 * (q + J) + 2048 >> 12, P = (P + Y + 1 >> 1) + 4112, Y = P - Y, T = 3784 * O + 1567 * Q + 2048 >> 12, O = 1567 * O - 3784 * Q + 2048 >> 12, Q = T, Z = Z + ot + 1 >> 1, ot = Z - ot, J = J + X + 1 >> 1, X = J - X, P = P + Q + 1 >> 1, Q = P - Q, Y = Y + O + 1 >> 1, O = Y - O, T = 2276 * Z + 3406 * J + 2048 >> 12, Z = 3406 * Z - 2276 * J + 2048 >> 12, J = T, T = 799 * X + 4017 * ot + 2048 >> 12, X = 4017 * X - 799 * ot + 2048 >> 12, ot = T, T = P + J, J = P - J, q = Y + ot, K = Y - ot, z = O + X, ot = O - X, X = Q + Z, Z = Q - Z, T = 16 > T ? 0 : 4080 <= T ? 255 : T >> 4, q = 16 > q ? 0 : 4080 <= q ? 255 : q >> 4, z = 16 > z ? 0 : 4080 <= z ? 255 : z >> 4, X = 16 > X ? 0 : 4080 <= X ? 255 : X >> 4, Z = 16 > Z ? 0 : 4080 <= Z ? 255 : Z >> 4, ot = 16 > ot ? 0 : 4080 <= ot ? 255 : ot >> 4, K = 16 > K ? 0 : 4080 <= K ? 255 : K >> 4, J = 16 > J ? 0 : 4080 <= J ? 255 : J >> 4, R[k + C] = T, R[k + C + 8] = q, R[k + C + 16] = z, R[k + C + 24] = X, R[k + C + 32] = Z, R[k + C + 40] = ot, R[k + C + 48] = K, R[k + C + 56] = J) : (T = 5793 * T + 8192 >> 14, T = -2040 > T ? 0 : 2024 <= T ? 255 : T + 2056 >> 4, R[k + C] = T, R[k + C + 8] = T, R[k + C + 16] = T, R[k + C + 24] = T, R[k + C + 32] = T, R[k + C + 40] = T, R[k + C + 48] = T, R[k + C + 56] = T);
            }
            return g.a;
          }
          function h(p, g) {
            var v = 2 < arguments.length && arguments[2] !== void 0 ? arguments[2] : g, x = p.length - 1;
            if (v = v < g ? v : g, g >= x) return null;
            var y = p[g] << 8 | p[g + 1];
            if (65472 <= y && 65534 >= y) return { f: null, F: y, offset: g };
            for (var S = p[v] << 8 | p[v + 1]; !(65472 <= S && 65534 >= S); ) {
              if (++v >= x) return null;
              S = p[v] << 8 | p[v + 1];
            }
            return { f: y.toString(16), F: S, offset: v };
          }
          var m = new Uint8Array([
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
          l.prototype = { parse: function(p) {
            function g() {
              var O = p[F] << 8 | p[F + 1];
              return F += 2, O;
            }
            function v() {
              var O = g();
              O = F + O - 2;
              var Q = h(p, O, F);
              return Q && Q.f && ((0, _util.warn)("readDataBlock - incorrect length, current marker is: " + Q.f), O = Q.offset), O = p.subarray(F, O), F += O.length, O;
            }
            function x(O) {
              for (var Q = Math.ceil(O.v / 8 / O.s), $ = Math.ceil(O.g / 8 / O.u), ht = 0; ht < O.b.length; ht++) {
                P = O.b[ht];
                var st = Math.ceil(Math.ceil(O.v / 8) * P.h / O.s), yt = Math.ceil(Math.ceil(O.g / 8) * P.j / O.u);
                P.a = new Int16Array(64 * $ * P.j * (Q * P.h + 1)), P.c = st, P.l = yt;
              }
              O.P = Q, O.O = $;
            }
            var y = (1 < arguments.length && arguments[1] !== void 0 ? arguments[1] : {}).N, S = y === void 0 ? null : y, F = 0, k = null, M = 0;
            y = [];
            var C = [], R = [], N = g();
            if (N !== 65496) throw new s("SOI not found");
            for (N = g(); N !== 65497; ) {
              switch (N) {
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
                  var T = v();
                  N === 65518 && T[0] === 65 && T[1] === 100 && T[2] === 111 && T[3] === 98 && T[4] === 101 && (k = { version: T[5] << 8 | T[6], Y: T[7] << 8 | T[8], Z: T[9] << 8 | T[10], W: T[11] });
                  break;
                case 65499:
                  N = g() + F - 2;
                  for (var q; F < N; ) {
                    var z = p[F++], X = new Uint16Array(64);
                    if (z >> 4) if (z >> 4 === 1) for (T = 0; 64 > T; T++) q = m[T], X[q] = g();
                    else throw new s("DQT - invalid table spec");
                    else for (T = 0; 64 > T; T++) q = m[T], X[q] = p[F++];
                    y[z & 15] = X;
                  }
                  break;
                case 65472:
                case 65473:
                case 65474:
                  if (Z) throw new s("Only single frame JPEGs supported");
                  g();
                  var Z = {};
                  for (Z.X = N === 65473, Z.S = N === 65474, Z.precision = p[F++], N = g(), Z.g = S || N, Z.v = g(), Z.b = [], Z.C = {}, T = p[F++], N = X = z = 0; N < T; N++) {
                    q = p[F];
                    var ot = p[F + 1] >> 4, K = p[F + 1] & 15;
                    z < ot && (z = ot), X < K && (X = K), ot = Z.b.push({ h: ot, j: K, T: p[F + 2], G: null }), Z.C[q] = ot - 1, F += 3;
                  }
                  Z.s = z, Z.u = X, x(Z);
                  break;
                case 65476:
                  for (q = g(), N = 2; N < q; ) {
                    for (z = p[F++], X = new Uint8Array(16), T = ot = 0; 16 > T; T++, F++) ot += X[T] = p[F];
                    for (K = new Uint8Array(ot), T = 0; T < ot; T++, F++) K[T] = p[F];
                    N += 17 + ot, (z >> 4 ? C : R)[z & 15] = d(X, K);
                  }
                  break;
                case 65501:
                  g();
                  var J = g();
                  break;
                case 65498:
                  for (T = ++M === 1 && !S, g(), z = p[F++], q = [], N = 0; N < z; N++) {
                    X = Z.C[p[F++]];
                    var P = Z.b[X];
                    X = p[F++], P.D = R[X >> 4], P.o = C[X & 15], q.push(P);
                  }
                  N = p[F++], z = p[F++], X = p[F++];
                  try {
                    var Y = u(p, F, Z, q, J, N, z, X >> 4, X & 15, T);
                    F += Y;
                  } catch (O) {
                    if (O instanceof c) return (0, _util.warn)('Attempting to re-parse JPEG image using "scanLines" parameter found in DNL marker (0xFFDC) segment.'), this.parse(p, { N: O.g });
                    throw O;
                  }
                  break;
                case 65500:
                  F += 4;
                  break;
                case 65535:
                  p[F] !== 255 && F--;
                  break;
                default:
                  if (p[F - 3] === 255 && 192 <= p[F - 2] && 254 >= p[F - 2]) F -= 3;
                  else if ((T = h(p, F - 2)) && T.f) (0, _util.warn)("JpegImage.parse - unexpected data, current marker is: " + T.f), F = T.offset;
                  else throw new s("unknown marker " + N.toString(16));
              }
              N = g();
            }
            for (this.width = Z.v, this.height = Z.g, this.A = k, this.b = [], N = 0; N < Z.b.length; N++)
              P = Z.b[N], (J = y[P.T]) && (P.G = J), this.b.push({ R: f(Z, P), U: P.h / Z.s, V: P.j / Z.u, c: P.c, l: P.l });
            this.i = this.b.length;
          }, L: function(p, g) {
            var v = this.width / p, x = this.height / g, y, S, F = this.b.length, k = p * g * F, M = new Uint8ClampedArray(k), C = new Uint32Array(p);
            for (S = 0; S < F; S++) {
              var R = this.b[S], N = R.U * v, T = R.V * x, q = S, z = R.R, X = R.c + 1 << 3;
              for (y = 0; y < p; y++) R = 0 | y * N, C[y] = (R & 4294967288) << 3 | R & 7;
              for (N = 0; N < g; N++) for (R = 0 | N * T, R = X * (R & 4294967288) | (R & 7) << 3, y = 0; y < p; y++) M[q] = z[R + C[y]], q += F;
            }
            if (x = this.M) for (S = 0; S < k; ) for (v = R = 0; R < F; R++, S++, v += 2) M[S] = (M[S] * x[v] >> 8) + x[v + 1];
            return M;
          }, w: function() {
            return this.A ? !!this.A.W : this.i === 3 ? this.B !== 0 : this.B === 1;
          }, I: function(p) {
            for (var g, v, x, y = 0, S = p.length; y < S; y += 3) g = p[y], v = p[y + 1], x = p[y + 2], p[y] = g - 179.456 + 1.402 * x, p[y + 1] = g + 135.459 - 0.344 * v - 0.714 * x, p[y + 2] = g - 226.816 + 1.772 * v;
            return p;
          }, K: function(p) {
            for (var g, v, x, y, S = 0, F = 0, k = p.length; F < k; F += 4) g = p[F], v = p[F + 1], x = p[F + 2], y = p[F + 3], p[S++] = -122.67195406894 + v * (-660635669420364e-19 * v + 437130475926232e-18 * x - 54080610064599e-18 * g + 48449797120281e-17 * y - 0.154362151871126) + x * (-957964378445773e-18 * x + 817076911346625e-18 * g - 0.00477271405408747 * y + 1.53380253221734) + g * (961250184130688e-18 * g - 0.00266257332283933 * y + 0.48357088451265) + y * (-336197177618394e-18 * y + 0.484791561490776), p[S++] = 107.268039397724 + v * (219927104525741e-19 * v - 640992018297945e-18 * x + 659397001245577e-18 * g + 426105652938837e-18 * y - 0.176491792462875) + x * (-778269941513683e-18 * x + 0.00130872261408275 * g + 770482631801132e-18 * y - 0.151051492775562) + g * (0.00126935368114843 * g - 0.00265090189010898 * y + 0.25802910206845) + y * (-318913117588328e-18 * y - 0.213742400323665), p[S++] = -20.810012546947 + v * (-570115196973677e-18 * v - 263409051004589e-19 * x + 0.0020741088115012 * g - 0.00288260236853442 * y + 0.814272968359295) + x * (-153496057440975e-19 * x - 132689043961446e-18 * g + 560833691242812e-18 * y - 0.195152027534049) + g * (0.00174418132927582 * g - 0.00255243321439347 * y + 0.116935020465145) + y * (-343531996510555e-18 * y + 0.24165260232407);
            return p.subarray(
              0,
              S
            );
          }, J: function(p) {
            for (var g, v, x, y = 0, S = p.length; y < S; y += 4) g = p[y], v = p[y + 1], x = p[y + 2], p[y] = 434.456 - g - 1.402 * x, p[y + 1] = 119.541 - g + 0.344 * v + 0.714 * x, p[y + 2] = 481.816 - g - 1.772 * v;
            return p;
          }, H: function(p) {
            for (var g, v, x, y, S = 0, F = 1 / 255, k = 0, M = p.length; k < M; k += 4) g = p[k] * F, v = p[k + 1] * F, x = p[k + 2] * F, y = p[k + 3] * F, p[S++] = 255 + g * (-4.387332384609988 * g + 54.48615194189176 * v + 18.82290502165302 * x + 212.25662451639585 * y - 285.2331026137004) + v * (1.7149763477362134 * v - 5.6096736904047315 * x - 17.873870861415444 * y - 5.497006427196366) + x * (-2.5217340131683033 * x - 21.248923337353073 * y + 17.5119270841813) - y * (21.86122147463605 * y + 189.48180835922747), p[S++] = 255 + g * (8.841041422036149 * g + 60.118027045597366 * v + 6.871425592049007 * x + 31.159100130055922 * y - 79.2970844816548) + v * (-15.310361306967817 * v + 17.575251261109482 * x + 131.35250912493976 * y - 190.9453302588951) + x * (4.444339102852739 * x + 9.8632861493405 * y - 24.86741582555878) - y * (20.737325471181034 * y + 187.80453709719578), p[S++] = 255 + g * (0.8842522430003296 * g + 8.078677503112928 * v + 30.89978309703729 * x - 0.23883238689178934 * y - 14.183576799673286) + v * (10.49593273432072 * v + 63.02378494754052 * x + 50.606957656360734 * y - 112.23884253719248) + x * (0.03296041114873217 * x + 115.60384449646641 * y - 193.58209356861505) - y * (22.33816807309886 * y + 180.12613974708367);
            return p.subarray(0, S);
          }, getData: function(p, g, v) {
            if (4 < this.i) throw new s("Unsupported color mode");
            if (p = this.L(p, g), this.i === 1 && v) {
              v = p.length, g = new Uint8ClampedArray(3 * v);
              for (var x = 0, y = 0; y < v; y++) {
                var S = p[y];
                g[x++] = S, g[x++] = S, g[x++] = S;
              }
              return g;
            }
            if (this.i === 3 && this.w()) return this.I(p);
            if (this.i === 4) {
              if (this.w()) return v ? this.K(p) : this.J(p);
              if (v) return this.H(p);
            }
            return p;
          } }, o.JpegDecoder = l;
        })();
      })(), o.encodeImage = function(a, s, c, l) {
        var d = {
          t256: [s],
          t257: [c],
          t258: [8, 8, 8, 8],
          t259: [1],
          t262: [2],
          t273: [1e3],
          // strips offset
          t277: [4],
          t278: [c],
          /* rows per strip */
          t279: [s * c * 4],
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
        if (l) for (var u in l) d[u] = l[u];
        for (var f = new Uint8Array(o.encode([d])), h = new Uint8Array(a), m = new Uint8Array(1e3 + s * c * 4), u = 0; u < f.length; u++) m[u] = f[u];
        for (var u = 0; u < h.length; u++) m[1e3 + u] = h[u];
        return m.buffer;
      }, o.encode = function(a) {
        var s = new Uint8Array(2e4), c = 4, l = o._binBE;
        s[0] = 77, s[1] = 77, s[3] = 42;
        var d = 8;
        l.writeUint(s, c, d), c += 4;
        for (var u = 0; u < a.length; u++) {
          var f = o._writeIFD(l, s, d, a[u]);
          d = f[1], u < a.length - 1 && l.writeUint(s, f[0], d);
        }
        return s.slice(0, d).buffer;
      }, o.decode = function(a) {
        o.decode._decodeG3.allow2D = null;
        var s = new Uint8Array(a), c = 0, l = o._binBE.readASCII(s, c, 2);
        c += 2;
        var d = l == "II" ? o._binLE : o._binBE;
        d.readUshort(s, c), c += 2;
        var u = d.readUint(s, c);
        c += 4;
        for (var f = []; ; ) {
          var h = o._readIFD(d, s, u, f, 0, !1);
          if (u = d.readUint(s, h), u == 0) break;
        }
        return f;
      }, o.decodeImage = function(a, s, c) {
        var l = new Uint8Array(a), d = o._binBE.readASCII(l, 0, 2);
        if (s.t256 != null) {
          s.isLE = d == "II", s.width = s.t256[0], s.height = s.t257[0];
          var u = s.t259 ? s.t259[0] : 1, f = s.t266 ? s.t266[0] : 1;
          s.t284 && s.t284[0] == 2 && n("PlanarConfiguration 2 should not be used!");
          var h;
          s.t258 ? h = Math.min(32, s.t258[0]) * s.t258.length : h = s.t277 ? s.t277[0] : 1, u == 1 && s.t279 != null && s.t278 && s.t262[0] == 32803 && (h = Math.round(s.t279[0] * 8 / (s.width * s.t278[0])));
          var m = Math.ceil(s.width * h / 8) * 8, p = s.t273;
          p == null && (p = s.t324);
          var g = s.t279;
          u == 1 && p.length == 1 && (g = [s.height * (m >>> 3)]), g == null && (g = s.t325);
          var v = new Uint8Array(s.height * (m >>> 3)), x = 0;
          if (s.t322 != null) {
            for (var y = s.t322[0], S = s.t323[0], F = Math.floor((s.width + y - 1) / y), k = Math.floor((s.height + S - 1) / S), M = new Uint8Array(Math.ceil(y * S * h / 8) | 0), C = 0; C < k; C++)
              for (var R = 0; R < F; R++) {
                for (var N = C * F + R, T = 0; T < M.length; T++) M[T] = 0;
                o.decode._decompress(s, c, l, p[N], g[N], u, M, 0, f), u == 6 ? v = M : o._copyTile(M, Math.ceil(y * h / 8) | 0, S, v, Math.ceil(s.width * h / 8) | 0, s.height, Math.ceil(R * y * h / 8) | 0, C * S);
              }
            x = v.length * 8;
          } else {
            var q = s.t278 ? s.t278[0] : s.height;
            q = Math.min(q, s.height);
            for (var N = 0; N < p.length; N++)
              o.decode._decompress(s, c, l, p[N], g[N], u, v, Math.ceil(x / 8) | 0, f), x += m * q;
            x = Math.min(x, v.length * 8);
          }
          s.data = new Uint8Array(v.buffer, 0, Math.ceil(x / 8) | 0);
        }
      }, o.decode._decompress = function(a, s, c, l, d, u, f, h, m) {
        if (u == 1 || d == f.length && u != 32767) for (var p = 0; p < d; p++) f[h + p] = c[l + p];
        else if (u == 3) o.decode._decodeG3(c, l, d, f, h, a.width, m);
        else if (u == 4) o.decode._decodeG4(c, l, d, f, h, a.width, m);
        else if (u == 5) o.decode._decodeLZW(c, l, f, h);
        else if (u == 6) o.decode._decodeOldJPEG(a, c, l, d, f, h);
        else if (u == 7) o.decode._decodeNewJPEG(a, c, l, d, f, h);
        else if (u == 8)
          for (var g = new Uint8Array(c.buffer, l, d), v = i.inflate(g), x = 0; x < v.length; x++) f[h + x] = v[x];
        else u == 32767 ? o.decode._decodeARW(a, c, l, d, f, h) : u == 32773 ? o.decode._decodePackBits(c, l, d, f, h) : u == 32809 ? o.decode._decodeThunder(c, l, d, f, h) : u == 34713 ? o.decode._decodeNikon(a, s, c, l, d, f, h) : n("Unknown compression", u);
        var y = a.t258 ? Math.min(32, a.t258[0]) : 1, S = a.t277 ? a.t277[0] : 1, F = y * S >>> 3, k = a.t278 ? a.t278[0] : a.height, M = Math.ceil(y * S * a.width / 8);
        if (y == 16 && !a.isLE && a.t33422 == null)
          for (var C = 0; C < k; C++)
            for (var R = h + C * M, N = 1; N < M; N += 2) {
              var T = f[R + N];
              f[R + N] = f[R + N - 1], f[R + N - 1] = T;
            }
        if (a.t317 && a.t317[0] == 2)
          for (var C = 0; C < k; C++) {
            var q = h + C * M;
            if (y == 16) for (var p = F; p < M; p += 2) {
              var z = (f[q + p + 1] << 8 | f[q + p]) + (f[q + p - F + 1] << 8 | f[q + p - F]);
              f[q + p] = z & 255, f[q + p + 1] = z >>> 8 & 255;
            }
            else if (S == 3) for (var p = 3; p < M; p += 3)
              f[q + p] = f[q + p] + f[q + p - 3] & 255, f[q + p + 1] = f[q + p + 1] + f[q + p - 2] & 255, f[q + p + 2] = f[q + p + 2] + f[q + p - 1] & 255;
            else for (var p = F; p < M; p++) f[q + p] = f[q + p] + f[q + p - F] & 255;
          }
      }, o.decode._ljpeg_diff = function(a, s, c) {
        var l = o.decode._getbithuff, d, u;
        return d = l(a, s, c[0], c), u = l(a, s, d, 0), u & 1 << d - 1 || (u -= (1 << d) - 1), u;
      }, o.decode._decodeARW = function(a, s, c, l, d, u) {
        var f = a.t256[0], h = a.t257[0], m = a.t258[0], p = a.isLE ? o._binLE : o._binBE, g = f * h == l || f * h * 1.5 == l;
        if (!g) {
          h += 8;
          var v = [c, 0, 0, 0], x = new Uint16Array(32770), y = [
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
          ], $, S, F, Z, X, k = 0, M = o.decode._ljpeg_diff;
          for (x[0] = 15, F = $ = 0; $ < 18; $++)
            for (var C = 32768 >>> (y[$] >>> 8), S = 0; S < C; S++) x[++F] = y[$];
          for (Z = f; Z--; )
            for (X = 0; X < h + 1; X += 2)
              if (X == h && (X = 1), k += M(s, v, x), X < h) {
                var R = k & 4095;
                o.decode._putsF(d, (X * f + Z) * m, R << 16 - m);
              }
          return;
        }
        if (f * h * 1.5 == l) {
          for (var $ = 0; $ < l; $ += 3) {
            var N = s[c + $ + 0], T = s[c + $ + 1], q = s[c + $ + 2];
            d[u + $] = T << 4 | N >>> 4, d[u + $ + 1] = N << 4 | q >>> 4, d[u + $ + 2] = q << 4 | T >>> 4;
          }
          return;
        }
        var z = new Uint16Array(16), X, Z, ot, K, J, P, Y, O, Q, $, ht, st = new Uint8Array(f + 1);
        for (X = 0; X < h; X++) {
          for (var yt = 0; yt < f; yt++) st[yt] = s[c++];
          for (ht = 0, Z = 0; Z < f - 30; ht += 16) {
            for (K = 2047 & (ot = p.readUint(st, ht)), J = 2047 & ot >>> 11, P = 15 & ot >>> 22, Y = 15 & ot >>> 26, O = 0; O < 4 && 128 << O <= K - J; O++) ;
            for (Q = 30, $ = 0; $ < 16; $++)
              $ == P ? z[$] = K : $ == Y ? z[$] = J : (z[$] = ((p.readUshort(st, ht + (Q >> 3)) >>> (Q & 7) & 127) << O) + J, z[$] > 2047 && (z[$] = 2047), Q += 7);
            for ($ = 0; $ < 16; $++, Z += 2) {
              var R = z[$] << 1;
              o.decode._putsF(d, (X * f + Z) * m, R << 16 - m);
            }
            Z -= Z & 1 ? 1 : 31;
          }
        }
      }, o.decode._decodeNikon = function(a, s, c, l, d, u, f) {
        var h = [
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
        ], m = a.t256[0], p = a.t257[0], g = a.t258[0], v = 0, x = 0, y = o.decode._make_decoder, S = o.decode._getbithuff, F = s[0].exifIFD.makerNote, k = F.t150 ? F.t150 : F.t140, M = 0, C = k[M++], R = k[M++];
        (C == 73 || R == 88) && (M += 2110), C == 70 && (v = 2), g == 14 && (v += 3);
        for (var N = [[0, 0], [0, 0]], T = a.isLE ? o._binLE : o._binBE, ot = 0; ot < 2; ot++) for (var q = 0; q < 2; q++)
          N[ot][q] = T.readShort(k, M), M += 2;
        var z = 1 << g & 32767, X = 0, Z = T.readShort(k, M);
        M += 2, Z > 1 && (X = Math.floor(z / (Z - 1))), C == 68 && R == 32 && X > 0 && (x = T.readShort(k, 562));
        var ot, K, J, P, Y, O, Q = [0, 0], $ = y(h[v]), ht = [l, 0, 0, 0];
        for (K = 0; K < p; K++)
          for (x && K == x && ($ = y(h[v + 1])), J = 0; J < m; J++) {
            ot = S(c, ht, $[0], $), P = ot & 15, Y = ot >>> 4, O = (S(c, ht, P - Y, 0) << 1) + 1 << Y >>> 1, O & 1 << P - 1 || (O -= (1 << P) - (Y == 0 ? 1 : 0)), J < 2 ? Q[J] = N[K & 1][J] += O : Q[J & 1] += O;
            var st = Math.min(Math.max(Q[J & 1], 0), (1 << g) - 1), yt = (K * m + J) * g;
            o.decode._putsF(u, yt, st << 16 - g);
          }
      }, o.decode._putsF = function(a, s, c) {
        c = c << 8 - (s & 7);
        var l = s >>> 3;
        a[l] |= c >>> 16, a[l + 1] |= c >>> 8, a[l + 2] |= c;
      }, o.decode._getbithuff = function(a, s, c, l) {
        var d = 0;
        o.decode._get_byte;
        var u, f = s[0], h = s[1], m = s[2], p = s[3];
        if (c == 0 || m < 0) return 0;
        for (; !p && m < c && (u = a[f++]) != -1 && !(p = d); )
          h = (h << 8) + u, m += 8;
        if (u = h << 32 - m >>> 32 - c, l ? (m -= l[u + 1] >>> 8, u = l[u + 1] & 255) : m -= c, m < 0) throw "e";
        return s[0] = f, s[1] = h, s[2] = m, s[3] = p, u;
      }, o.decode._make_decoder = function(a) {
        var s, c, l, d, u, f = [];
        for (s = 16; s != 0 && !a[s]; s--) ;
        var h = 17;
        for (f[0] = s, l = c = 1; c <= s; c++)
          for (d = 0; d < a[c]; d++, ++h)
            for (u = 0; u < 1 << s - c; u++)
              l <= 1 << s && (f[l++] = c << 8 | a[h]);
        return f;
      }, o.decode._decodeNewJPEG = function(a, s, c, l, d, u) {
        var f = a.t347, h = f ? f.length : 0, m = new Uint8Array(h + l);
        if (f) {
          for (var p = 216, g = 217, v = 0, x = 0; x < h - 1 && !(f[x] == 255 && f[x + 1] == g); x++)
            m[v++] = f[x];
          var y = s[c], S = s[c + 1];
          (y != 255 || S != p) && (m[v++] = y, m[v++] = S);
          for (var x = 2; x < l; x++) m[v++] = s[c + x];
        } else for (var x = 0; x < l; x++) m[x] = s[c + x];
        if (a.t262[0] == 32803 || a.t262[0] == 34892) {
          var F = a.t258[0], k = o.LosslessJpegDecode(m), M = k.length;
          if (F == 16)
            if (a.isLE) for (var x = 0; x < M; x++)
              d[u + (x << 1)] = k[x] & 255, d[u + (x << 1) + 1] = k[x] >>> 8;
            else for (var x = 0; x < M; x++)
              d[u + (x << 1)] = k[x] >>> 8, d[u + (x << 1) + 1] = k[x] & 255;
          else if (F == 14 || F == 12)
            for (var C = 16 - F, x = 0; x < M; x++) o.decode._putsF(d, x * F, k[x] << C);
          else throw new Error("unsupported bit depth " + F);
        } else {
          var R = new o.JpegDecoder();
          R.parse(m);
          for (var N = R.getData(R.width, R.height), x = 0; x < N.length; x++) d[u + x] = N[x];
        }
        a.t262[0] == 6 && (a.t262[0] = 2);
      }, o.decode._decodeOldJPEGInit = function(a, s, c, l) {
        var d = 216, u = 219, f = 196, h = 221, m = 192, p = 218, g = 0, v = 0, x, y, S = !1, F, k, M, C = a.t513, R = C ? C[0] : 0, N = a.t514, T = N ? N[0] : 0, q = a.t324 || a.t273 || C, z = a.t530, X = 0, Z = 0, ot = a.t277 ? a.t277[0] : 1, K = a.t515;
        if (q && (v = q[0], S = q.length > 1), !S) {
          if (s[c] == 255 && s[c + 1] == d) return { jpegOffset: c };
          if (C != null && (s[c + R] == 255 && s[c + R + 1] == d ? g = c + R : n("JPEGInterchangeFormat does not point to SOI"), N == null ? n("JPEGInterchangeFormatLength field is missing") : (R >= v || R + T <= v) && n("JPEGInterchangeFormatLength field value is invalid"), g != null))
            return { jpegOffset: g };
        }
        if (z != null && (X = z[0], Z = z[1]), C != null && N != null)
          if (T >= 2 && R + T <= v) {
            for (s[c + R + T - 2] == 255 && s[c + R + T - 1] == d ? x = new Uint8Array(T - 2) : x = new Uint8Array(T), F = 0; F < x.length; F++) x[F] = s[c + R + F];
            n("Incorrect JPEG interchange format: using JPEGInterchangeFormat offset to derive tables");
          } else n("JPEGInterchangeFormat+JPEGInterchangeFormatLength > offset to first strip or tile");
        if (x == null) {
          var J = 0, P = [];
          P[J++] = 255, P[J++] = d;
          var Y = a.t519;
          if (Y == null) throw new Error("JPEGQTables tag is missing");
          for (F = 0; F < Y.length; F++)
            for (P[J++] = 255, P[J++] = u, P[J++] = 0, P[J++] = 67, P[J++] = F, k = 0; k < 64; k++) P[J++] = s[c + Y[F] + k];
          for (M = 0; M < 2; M++) {
            var O = a[M == 0 ? "t520" : "t521"];
            if (O == null) throw new Error((M == 0 ? "JPEGDCTables" : "JPEGACTables") + " tag is missing");
            for (F = 0; F < O.length; F++) {
              P[J++] = 255, P[J++] = f;
              var Q = 19;
              for (k = 0; k < 16; k++) Q += s[c + O[F] + k];
              for (P[J++] = Q >>> 8, P[J++] = Q & 255, P[J++] = F | M << 4, k = 0; k < 16; k++) P[J++] = s[c + O[F] + k];
              for (k = 0; k < Q; k++) P[J++] = s[c + O[F] + 16 + k];
            }
          }
          if (P[J++] = 255, P[J++] = m, P[J++] = 0, P[J++] = 8 + 3 * ot, P[J++] = 8, P[J++] = a.height >>> 8 & 255, P[J++] = a.height & 255, P[J++] = a.width >>> 8 & 255, P[J++] = a.width & 255, P[J++] = ot, ot == 1)
            P[J++] = 1, P[J++] = 17, P[J++] = 0;
          else for (F = 0; F < 3; F++)
            P[J++] = F + 1, P[J++] = F != 0 ? 17 : (X & 15) << 4 | Z & 15, P[J++] = F;
          K != null && K[0] != 0 && (P[J++] = 255, P[J++] = h, P[J++] = 0, P[J++] = 4, P[J++] = K[0] >>> 8 & 255, P[J++] = K[0] & 255), x = new Uint8Array(P);
        }
        var $ = -1;
        for (F = 0; F < x.length - 1; ) {
          if (x[F] == 255 && x[F + 1] == m) {
            $ = F;
            break;
          }
          F++;
        }
        if ($ == -1) {
          var ht = new Uint8Array(x.length + 10 + 3 * ot);
          ht.set(x);
          var st = x.length;
          if ($ = x.length, x = ht, x[st++] = 255, x[st++] = m, x[st++] = 0, x[st++] = 8 + 3 * ot, x[st++] = 8, x[st++] = a.height >>> 8 & 255, x[st++] = a.height & 255, x[st++] = a.width >>> 8 & 255, x[st++] = a.width & 255, x[st++] = ot, ot == 1)
            x[st++] = 1, x[st++] = 17, x[st++] = 0;
          else for (F = 0; F < 3; F++)
            x[st++] = F + 1, x[st++] = F != 0 ? 17 : (X & 15) << 4 | Z & 15, x[st++] = F;
        }
        if (s[v] == 255 && s[v + 1] == p) {
          var yt = s[v + 2] << 8 | s[v + 3];
          for (y = new Uint8Array(yt + 2), y[0] = s[v], y[1] = s[v + 1], y[2] = s[v + 2], y[3] = s[v + 3], F = 0; F < yt - 2; F++) y[F + 4] = s[v + F + 4];
        } else {
          y = new Uint8Array(8 + 2 * ot);
          var vt = 0;
          if (y[vt++] = 255, y[vt++] = p, y[vt++] = 0, y[vt++] = 6 + 2 * ot, y[vt++] = ot, ot == 1)
            y[vt++] = 1, y[vt++] = 0;
          else for (F = 0; F < 3; F++)
            y[vt++] = F + 1, y[vt++] = F << 4 | F;
          y[vt++] = 0, y[vt++] = 63, y[vt++] = 0;
        }
        return { jpegOffset: c, tables: x, sosMarker: y, sofPosition: $ };
      }, o.decode._decodeOldJPEG = function(a, s, c, l, d, u) {
        var f, h, m, p, g, v = o.decode._decodeOldJPEGInit(a, s, c, l);
        if (v.jpegOffset != null)
          for (h = c + l - v.jpegOffset, p = new Uint8Array(h), f = 0; f < h; f++) p[f] = s[v.jpegOffset + f];
        else {
          for (m = v.tables.length, p = new Uint8Array(m + v.sosMarker.length + l + 2), p.set(v.tables), g = m, p[v.sofPosition + 5] = a.height >>> 8 & 255, p[v.sofPosition + 6] = a.height & 255, p[v.sofPosition + 7] = a.width >>> 8 & 255, p[v.sofPosition + 8] = a.width & 255, (s[c] != 255 || s[c + 1] != SOS) && (p.set(v.sosMarker, g), g += sosMarker.length), f = 0; f < l; f++) p[g++] = s[c + f];
          p[g++] = 255, p[g++] = EOI;
        }
        var x = new o.JpegDecoder();
        x.parse(p);
        for (var y = x.getData(x.width, x.height), f = 0; f < y.length; f++) d[u + f] = y[f];
        a.t262 && a.t262[0] == 6 && (a.t262[0] = 2);
      }, o.decode._decodePackBits = function(a, s, c, l, d) {
        for (var u = new Int8Array(a.buffer), f = new Int8Array(l.buffer), h = s + c; s < h; ) {
          var m = u[s];
          if (s++, m >= 0 && m < 128) for (var p = 0; p < m + 1; p++)
            f[d] = u[s], d++, s++;
          if (m >= -127 && m < 0) {
            for (var p = 0; p < -m + 1; p++)
              f[d] = u[s], d++;
            s++;
          }
        }
      }, o.decode._decodeThunder = function(a, s, c, l, d) {
        for (var u = [0, 1, 0, -1], f = [0, 1, 2, 3, 0, -3, -2, -1], h = s + c, m = d * 2, p = 0; s < h; ) {
          var g = a[s], v = g >>> 6, x = g & 63;
          if (s++, v == 3 && (p = x & 15, l[m >>> 1] |= p << 4 * (1 - m & 1), m++), v == 0) for (var y = 0; y < x; y++)
            l[m >>> 1] |= p << 4 * (1 - m & 1), m++;
          if (v == 2) for (var y = 0; y < 2; y++) {
            var S = x >>> 3 * (1 - y) & 7;
            S != 4 && (p += f[S], l[m >>> 1] |= p << 4 * (1 - m & 1), m++);
          }
          if (v == 1) for (var y = 0; y < 3; y++) {
            var S = x >>> 2 * (2 - y) & 3;
            S != 2 && (p += u[S], l[m >>> 1] |= p << 4 * (1 - m & 1), m++);
          }
        }
      }, o.decode._dmap = { 1: 0, "011": 1, "000011": 2, "0000011": 3, "010": -1, "000010": -2, "0000010": -3 }, o.decode._lens = function() {
        var a = function(m, p, g, v) {
          for (var x = 0; x < p.length; x++) m[p[x]] = g + x * v;
        }, s = "00110101,000111,0111,1000,1011,1100,1110,1111,10011,10100,00111,01000,001000,000011,110100,110101,101010,101011,0100111,0001100,0001000,0010111,0000011,0000100,0101000,0101011,0010011,0100100,0011000,00000010,00000011,00011010,00011011,00010010,00010011,00010100,00010101,00010110,00010111,00101000,00101001,00101010,00101011,00101100,00101101,00000100,00000101,00001010,00001011,01010010,01010011,01010100,01010101,00100100,00100101,01011000,01011001,01011010,01011011,01001010,01001011,00110010,00110011,00110100", c = "0000110111,010,11,10,011,0011,0010,00011,000101,000100,0000100,0000101,0000111,00000100,00000111,000011000,0000010111,0000011000,0000001000,00001100111,00001101000,00001101100,00000110111,00000101000,00000010111,00000011000,000011001010,000011001011,000011001100,000011001101,000001101000,000001101001,000001101010,000001101011,000011010010,000011010011,000011010100,000011010101,000011010110,000011010111,000001101100,000001101101,000011011010,000011011011,000001010100,000001010101,000001010110,000001010111,000001100100,000001100101,000001010010,000001010011,000000100100,000000110111,000000111000,000000100111,000000101000,000001011000,000001011001,000000101011,000000101100,000001011010,000001100110,000001100111", l = "11011,10010,010111,0110111,00110110,00110111,01100100,01100101,01101000,01100111,011001100,011001101,011010010,011010011,011010100,011010101,011010110,011010111,011011000,011011001,011011010,011011011,010011000,010011001,010011010,011000,010011011", d = "0000001111,000011001000,000011001001,000001011011,000000110011,000000110100,000000110101,0000001101100,0000001101101,0000001001010,0000001001011,0000001001100,0000001001101,0000001110010,0000001110011,0000001110100,0000001110101,0000001110110,0000001110111,0000001010010,0000001010011,0000001010100,0000001010101,0000001011010,0000001011011,0000001100100,0000001100101", u = "00000001000,00000001100,00000001101,000000010010,000000010011,000000010100,000000010101,000000010110,000000010111,000000011100,000000011101,000000011110,000000011111";
        s = s.split(","), c = c.split(","), l = l.split(","), d = d.split(","), u = u.split(",");
        var f = {}, h = {};
        return a(f, s, 0, 1), a(f, l, 64, 64), a(f, u, 1792, 64), a(h, c, 0, 1), a(h, d, 64, 64), a(h, u, 1792, 64), [f, h];
      }(), o.decode._decodeG4 = function(a, s, c, l, d, u, f) {
        for (var h = o.decode, m = s << 3, p = 0, g = "", v = [], x = [], y = 0; y < u; y++) x.push(0);
        x = h._makeDiff(x);
        for (var S = 0, F = 0, k = 0, M = 0, C = 0, R = 0, N = "", T = 0, q = Math.ceil(u / 8) * 8; m >>> 3 < s + c; ) {
          k = h._findDiff(x, S + (S == 0 ? 0 : 1), 1 - C), M = h._findDiff(x, k, C);
          var z = 0;
          if (f == 1 && (z = a[m >>> 3] >>> 7 - (m & 7) & 1), f == 2 && (z = a[m >>> 3] >>> (m & 7) & 1), m++, g += z, N == "H") {
            if (h._lens[C][g] != null) {
              var X = h._lens[C][g];
              g = "", p += X, X < 64 && (h._addNtimes(v, p, C), S += p, C = 1 - C, p = 0, T--, T == 0 && (N = ""));
            }
          } else
            g == "0001" && (g = "", h._addNtimes(v, M - S, C), S = M), g == "001" && (g = "", N = "H", T = 2), h._dmap[g] != null && (F = k + h._dmap[g], h._addNtimes(v, F - S, C), S = F, g = "", C = 1 - C);
          v.length == u && N == "" && (h._writeBits(v, l, d * 8 + R * q), C = 0, R++, S = 0, x = h._makeDiff(v), v = []);
        }
      }, o.decode._findDiff = function(a, s, c) {
        for (var l = 0; l < a.length; l += 2) if (a[l] >= s && a[l + 1] == c) return a[l];
      }, o.decode._makeDiff = function(a) {
        var s = [];
        a[0] == 1 && s.push(0, 1);
        for (var c = 1; c < a.length; c++) a[c - 1] != a[c] && s.push(c, a[c]);
        return s.push(a.length, 0, a.length, 1), s;
      }, o.decode._decodeG3 = function(a, s, c, l, d, u, f) {
        for (var h = o.decode, m = s << 3, p = 0, g = "", v = [], x = [], y = 0; y < u; y++) v.push(0);
        for (var S = 0, F = 0, k = 0, M = 0, C = 0, R = -1, N = "", T = 0, q = !1, z = Math.ceil(u / 8) * 8; m >>> 3 < s + c; ) {
          k = h._findDiff(x, S + (S == 0 ? 0 : 1), 1 - C), M = h._findDiff(x, k, C);
          var X = 0;
          if (f == 1 && (X = a[m >>> 3] >>> 7 - (m & 7) & 1), f == 2 && (X = a[m >>> 3] >>> (m & 7) & 1), m++, g += X, q) {
            if (h._lens[C][g] != null) {
              var Z = h._lens[C][g];
              g = "", p += Z, Z < 64 && (h._addNtimes(v, p, C), C = 1 - C, p = 0);
            }
          } else if (N == "H") {
            if (h._lens[C][g] != null) {
              var Z = h._lens[C][g];
              g = "", p += Z, Z < 64 && (h._addNtimes(v, p, C), S += p, C = 1 - C, p = 0, T--, T == 0 && (N = ""));
            }
          } else
            g == "0001" && (g = "", h._addNtimes(v, M - S, C), S = M), g == "001" && (g = "", N = "H", T = 2), h._dmap[g] != null && (F = k + h._dmap[g], h._addNtimes(v, F - S, C), S = F, g = "", C = 1 - C);
          g.endsWith("000000000001") && (R >= 0 && h._writeBits(v, l, d * 8 + R * z), f == 1 && (q = (a[m >>> 3] >>> 7 - (m & 7) & 1) == 1), f == 2 && (q = (a[m >>> 3] >>> (m & 7) & 1) == 1), m++, h._decodeG3.allow2D == null && (h._decodeG3.allow2D = q), h._decodeG3.allow2D || (q = !0, m--), g = "", C = 0, R++, S = 0, x = h._makeDiff(v), v = []);
        }
        v.length == u && h._writeBits(v, l, d * 8 + R * z);
      }, o.decode._addNtimes = function(a, s, c) {
        for (var l = 0; l < s; l++) a.push(c);
      }, o.decode._writeBits = function(a, s, c) {
        for (var l = 0; l < a.length; l++) s[c + l >>> 3] |= a[l] << 7 - (c + l & 7);
      }, o.decode._decodeLZW = function(a, s, c, l) {
        if (o.decode._lzwTab == null) {
          for (var d = new Uint32Array(65535), u = new Uint16Array(65535), g = new Uint8Array(2e6), f = 0; f < 256; f++)
            g[f << 2] = f, d[f] = f << 2, u[f] = 1;
          o.decode._lzwTab = [d, u, g];
        }
        for (var h = o.decode._copyData, m = o.decode._lzwTab[0], p = o.decode._lzwTab[1], g = o.decode._lzwTab[2], v = 258, x = 1032, y = 9, S = s << 3, F = 256, k = 257, M = 0, C = 0, R = 0; M = a[S >>> 3] << 16 | a[S + 8 >>> 3] << 8 | a[S + 16 >>> 3], C = M >> 24 - (S & 7) - y & (1 << y) - 1, S += y, C != k; ) {
          if (C == F) {
            if (y = 9, v = 258, x = 1032, M = a[S >>> 3] << 16 | a[S + 8 >>> 3] << 8 | a[S + 16 >>> 3], C = M >> 24 - (S & 7) - y & (1 << y) - 1, S += y, C == k) break;
            c[l] = C, l++;
          } else if (C < v) {
            var N = m[C], T = p[C];
            if (h(g, N, c, l, T), l += T, R >= v)
              m[v] = x, g[m[v]] = N[0], p[v] = 1, x = x + 1 + 3 & -4, v++;
            else {
              m[v] = x;
              var q = m[R], z = p[R];
              h(g, q, g, x, z), g[x + z] = g[N], z++, p[v] = z, v++, x = x + z + 3 & -4;
            }
            v + 1 == 1 << y && y++;
          } else {
            if (R >= v)
              m[v] = x, p[v] = 0, v++;
            else {
              m[v] = x;
              var q = m[R], z = p[R];
              h(g, q, g, x, z), g[x + z] = g[x], z++, p[v] = z, v++, h(g, x, c, l, z), l += z, x = x + z + 3 & -4;
            }
            v + 1 == 1 << y && y++;
          }
          R = C;
        }
      }, o.decode._copyData = function(a, s, c, l, d) {
        for (var u = 0; u < d; u += 4)
          c[l + u] = a[s + u], c[l + u + 1] = a[s + u + 1], c[l + u + 2] = a[s + u + 2], c[l + u + 3] = a[s + u + 3];
      }, o.tags = {}, o.ttypes = { 256: 3, 257: 3, 258: 3, 259: 3, 262: 3, 273: 4, 274: 3, 277: 3, 278: 4, 279: 4, 282: 5, 283: 5, 284: 3, 286: 5, 287: 5, 296: 3, 305: 2, 306: 2, 338: 3, 513: 4, 514: 4, 34665: 4 }, o._readIFD = function(a, s, c, l, d, u) {
        var f = a.readUshort(s, c);
        c += 2;
        var h = {};
        l.push(h), u && n("   ".repeat(d), l.length - 1, ">>>----------------");
        for (var m = 0; m < f; m++) {
          var p = a.readUshort(s, c);
          c += 2;
          var g = a.readUshort(s, c);
          c += 2;
          var v = a.readUint(s, c);
          c += 4;
          var x = a.readUint(s, c);
          c += 4;
          var y = [];
          if ((g == 1 || g == 7) && (y = new Uint8Array(s.buffer, v < 5 ? c - 4 : x, v)), g == 2) {
            var S = v < 5 ? c - 4 : x, F = s[S];
            F < 128 ? y.push(a.readASCII(s, S, v - 1)) : y = new Uint8Array(s.buffer, S, v - 1);
          }
          if (g == 3)
            for (var k = 0; k < v; k++) y.push(a.readUshort(s, (v < 3 ? c - 4 : x) + 2 * k));
          if (g == 4)
            for (var k = 0; k < v; k++) y.push(a.readUint(s, (v < 2 ? c - 4 : x) + 4 * k));
          if (g == 5)
            for (var k = 0; k < v; k++) y.push(a.readUint(s, x + k * 8) / a.readUint(s, x + k * 8 + 4));
          if (g == 8)
            for (var k = 0; k < v; k++) y.push(a.readShort(s, (v < 3 ? c - 4 : x) + 2 * k));
          if (g == 9)
            for (var k = 0; k < v; k++) y.push(a.readInt(s, (v < 2 ? c - 4 : x) + 4 * k));
          if (g == 10)
            for (var k = 0; k < v; k++) y.push(a.readInt(s, x + k * 8) / a.readInt(s, x + k * 8 + 4));
          if (g == 11)
            for (var k = 0; k < v; k++) y.push(a.readFloat(s, x + k * 4));
          if (g == 12)
            for (var k = 0; k < v; k++) y.push(a.readDouble(s, x + k * 8));
          if (h["t" + p] = y, v != 0 && y.length == 0 && n("unknown TIFF tag type: ", g, "num:", v), u && n("   ".repeat(d), p, g, o.tags[p], y), !(p == 330 && h.t272 && h.t272[0] == "DSLR-A100")) {
            if (p == 330 || p == 34665 || p == 50740 && a.readUshort(s, a.readUint(y, 0)) < 300) {
              for (var M = p == 50740 ? [a.readUint(y, 0)] : y, C = [], k = 0; k < M.length; k++) o._readIFD(a, s, M[k], C, d + 1, u);
              p == 330 && (h.subIFD = C), p == 34665 && (h.exifIFD = C[0]), p == 50740 && (h.dngPrvt = C[0]);
            }
          }
          if (p == 37500) {
            var R = y;
            if (a.readASCII(R, 0, 5) == "Nikon") h.makerNote = o.decode(R.slice(10).buffer)[0];
            else if (a.readUshort(s, x) < 300) {
              var N = [];
              o._readIFD(a, s, x, N, d + 1, u), h.makerNote = N[0];
            }
          }
        }
        return u && n("   ".repeat(d), "<<<---------------"), c;
      }, o._writeIFD = function(a, s, c, l) {
        var d = Object.keys(l);
        a.writeUshort(s, c, d.length), c += 2;
        for (var u = c + d.length * 12 + 4, f = 0; f < d.length; f++) {
          var h = d[f], m = parseInt(h.slice(1)), p = o.ttypes[m];
          if (p == null) throw new Error("unknown type of tag: " + m);
          var g = l[h];
          p == 2 && (g = g[0] + "\0");
          var v = g.length;
          a.writeUshort(s, c, m), c += 2, a.writeUshort(s, c, p), c += 2, a.writeUint(s, c, v), c += 4;
          var x = [-1, 1, 1, 2, 4, 8, 0, 0, 0, 0, 0, 0, 8][p] * v, y = c;
          if (x > 4 && (a.writeUint(s, c, u), y = u), p == 2 && a.writeASCII(s, y, g), p == 3)
            for (var S = 0; S < v; S++) a.writeUshort(s, y + 2 * S, g[S]);
          if (p == 4)
            for (var S = 0; S < v; S++) a.writeUint(s, y + 4 * S, g[S]);
          if (p == 5)
            for (var S = 0; S < v; S++)
              a.writeUint(s, y + 8 * S, Math.round(g[S] * 1e4)), a.writeUint(s, y + 8 * S + 4, 1e4);
          if (p == 12)
            for (var S = 0; S < v; S++) a.writeDouble(s, y + 8 * S, g[S]);
          x > 4 && (x += x & 1, u += x), c += 4;
        }
        return [c, u];
      }, o.toRGBA8 = function(a) {
        var s = a.width, c = a.height, l = s * c, d = l * 4, u = a.data, f = new Uint8Array(l * 4), h = a.t262 ? a.t262[0] : 2, m = a.t258 ? Math.min(32, a.t258[0]) : 1;
        if (h == 0)
          for (var p = Math.ceil(m * s / 8), g = 0; g < c; g++) {
            var v = g * p, x = g * s;
            if (m == 1) for (var y = 0; y < s; y++) {
              var S = x + y << 2, F = u[v + (y >> 3)] >> 7 - (y & 7) & 1;
              f[S] = f[S + 1] = f[S + 2] = (1 - F) * 255, f[S + 3] = 255;
            }
            if (m == 4) for (var y = 0; y < s; y++) {
              var S = x + y << 2, F = u[v + (y >> 1)] >> 4 - 4 * (y & 1) & 15;
              f[S] = f[S + 1] = f[S + 2] = (15 - F) * 17, f[S + 3] = 255;
            }
            if (m == 8) for (var y = 0; y < s; y++) {
              var S = x + y << 2, F = u[v + y];
              f[S] = f[S + 1] = f[S + 2] = 255 - F, f[S + 3] = 255;
            }
          }
        else if (h == 1)
          for (var p = Math.ceil(m * s / 8), g = 0; g < c; g++) {
            var v = g * p, x = g * s;
            if (m == 1) for (var y = 0; y < s; y++) {
              var S = x + y << 2, F = u[v + (y >> 3)] >> 7 - (y & 7) & 1;
              f[S] = f[S + 1] = f[S + 2] = F * 255, f[S + 3] = 255;
            }
            if (m == 2) for (var y = 0; y < s; y++) {
              var S = x + y << 2, F = u[v + (y >> 2)] >> 6 - 2 * (y & 3) & 3;
              f[S] = f[S + 1] = f[S + 2] = F * 85, f[S + 3] = 255;
            }
            if (m == 8) for (var y = 0; y < s; y++) {
              var S = x + y << 2, F = u[v + y];
              f[S] = f[S + 1] = f[S + 2] = F, f[S + 3] = 255;
            }
            if (m == 16) for (var y = 0; y < s; y++) {
              var S = x + y << 2, F = u[v + (2 * y + 1)];
              f[S] = f[S + 1] = f[S + 2] = Math.min(255, F), f[S + 3] = 255;
            }
          }
        else if (h == 2) {
          var k = a.t258 ? a.t258.length : 3;
          if (m == 8) {
            if (k == 4) for (var y = 0; y < d; y++) f[y] = u[y];
            if (k == 3) for (var y = 0; y < l; y++) {
              var S = y << 2, M = y * 3;
              f[S] = u[M], f[S + 1] = u[M + 1], f[S + 2] = u[M + 2], f[S + 3] = 255;
            }
          } else {
            if (k == 4) for (var y = 0; y < l; y++) {
              var S = y << 2, M = y * 8 + 1;
              f[S] = u[M], f[S + 1] = u[M + 2], f[S + 2] = u[M + 4], f[S + 3] = u[M + 6];
            }
            if (k == 3) for (var y = 0; y < l; y++) {
              var S = y << 2, M = y * 6 + 1;
              f[S] = u[M], f[S + 1] = u[M + 2], f[S + 2] = u[M + 4], f[S + 3] = 255;
            }
          }
        } else if (h == 3)
          for (var C = a.t320, y = 0; y < l; y++) {
            var S = y << 2, R = u[y];
            f[S] = C[R] >> 8, f[S + 1] = C[256 + R] >> 8, f[S + 2] = C[512 + R] >> 8, f[S + 3] = 255;
          }
        else if (h == 5)
          for (var k = a.t258 ? a.t258.length : 4, N = k > 4 ? 1 : 0, y = 0; y < l; y++) {
            var S = y << 2, T = y * k, q = 255 - u[T], z = 255 - u[T + 1], X = 255 - u[T + 2], Z = (255 - u[T + 3]) * (1 / 255);
            f[S] = ~~(q * Z + 0.5), f[S + 1] = ~~(z * Z + 0.5), f[S + 2] = ~~(X * Z + 0.5), f[S + 3] = 255 * (1 - N) + u[T + 4] * N;
          }
        else n("Unknown Photometric interpretation: " + h);
        return f;
      }, o.replaceIMG = function(a) {
        a == null && (a = document.getElementsByTagName("img"));
        for (var s = ["tif", "tiff", "dng", "cr2", "nef"], c = 0; c < a.length; c++) {
          var l = a[c], d = l.getAttribute("src");
          if (d != null) {
            var u = d.split(".").pop().toLowerCase();
            if (s.indexOf(u) != -1) {
              var f = new XMLHttpRequest();
              o._xhrs.push(f), o._imgs.push(l), f.open("GET", d), f.responseType = "arraybuffer", f.onload = o._imgLoaded, f.send();
            }
          }
        }
      }, o._xhrs = [], o._imgs = [], o._imgLoaded = function(a) {
        var s = a.target.response, c = o.decode(s), l = c, d = 0, u = l[0];
        c[0].subIFD && (l = l.concat(c[0].subIFD));
        for (var f = 0; f < l.length; f++) {
          var x = l[f];
          if (!(x.t258 == null || x.t258.length < 3)) {
            var h = x.t256 * x.t257;
            h > d && (d = h, u = x);
          }
        }
        o.decodeImage(s, u, c);
        var m = o.toRGBA8(u), p = u.width, g = u.height, v = o._xhrs.indexOf(a.target), x = o._imgs[v];
        o._xhrs.splice(v, 1), o._imgs.splice(v, 1);
        var y = document.createElement("canvas");
        y.width = p, y.height = g;
        for (var S = y.getContext("2d"), F = S.createImageData(p, g), f = 0; f < m.length; f++) F.data[f] = m[f];
        S.putImageData(F, 0, 0), x.setAttribute("src", y.toDataURL());
      }, o._binBE = {
        nextZero: function(a, s) {
          for (; a[s] != 0; ) s++;
          return s;
        },
        readUshort: function(a, s) {
          return a[s] << 8 | a[s + 1];
        },
        readShort: function(a, s) {
          var c = o._binBE.ui8;
          return c[0] = a[s + 1], c[1] = a[s + 0], o._binBE.i16[0];
        },
        readInt: function(a, s) {
          var c = o._binBE.ui8;
          return c[0] = a[s + 3], c[1] = a[s + 2], c[2] = a[s + 1], c[3] = a[s + 0], o._binBE.i32[0];
        },
        readUint: function(a, s) {
          var c = o._binBE.ui8;
          return c[0] = a[s + 3], c[1] = a[s + 2], c[2] = a[s + 1], c[3] = a[s + 0], o._binBE.ui32[0];
        },
        readASCII: function(a, s, c) {
          for (var l = "", d = 0; d < c; d++) l += String.fromCharCode(a[s + d]);
          return l;
        },
        readFloat: function(a, s) {
          for (var c = o._binBE.ui8, l = 0; l < 4; l++) c[l] = a[s + 3 - l];
          return o._binBE.fl32[0];
        },
        readDouble: function(a, s) {
          for (var c = o._binBE.ui8, l = 0; l < 8; l++) c[l] = a[s + 7 - l];
          return o._binBE.fl64[0];
        },
        writeUshort: function(a, s, c) {
          a[s] = c >> 8 & 255, a[s + 1] = c & 255;
        },
        writeUint: function(a, s, c) {
          a[s] = c >> 24 & 255, a[s + 1] = c >> 16 & 255, a[s + 2] = c >> 8 & 255, a[s + 3] = c >> 0 & 255;
        },
        writeASCII: function(a, s, c) {
          for (var l = 0; l < c.length; l++) a[s + l] = c.charCodeAt(l);
        },
        writeDouble: function(a, s, c) {
          o._binBE.fl64[0] = c;
          for (var l = 0; l < 8; l++) a[s + l] = o._binBE.ui8[7 - l];
        }
      }, o._binBE.ui8 = new Uint8Array(8), o._binBE.i16 = new Int16Array(o._binBE.ui8.buffer), o._binBE.i32 = new Int32Array(o._binBE.ui8.buffer), o._binBE.ui32 = new Uint32Array(o._binBE.ui8.buffer), o._binBE.fl32 = new Float32Array(o._binBE.ui8.buffer), o._binBE.fl64 = new Float64Array(o._binBE.ui8.buffer), o._binLE = {
        nextZero: o._binBE.nextZero,
        readUshort: function(a, s) {
          return a[s + 1] << 8 | a[s];
        },
        readShort: function(a, s) {
          var c = o._binBE.ui8;
          return c[0] = a[s + 0], c[1] = a[s + 1], o._binBE.i16[0];
        },
        readInt: function(a, s) {
          var c = o._binBE.ui8;
          return c[0] = a[s + 0], c[1] = a[s + 1], c[2] = a[s + 2], c[3] = a[s + 3], o._binBE.i32[0];
        },
        readUint: function(a, s) {
          var c = o._binBE.ui8;
          return c[0] = a[s + 0], c[1] = a[s + 1], c[2] = a[s + 2], c[3] = a[s + 3], o._binBE.ui32[0];
        },
        readASCII: o._binBE.readASCII,
        readFloat: function(a, s) {
          for (var c = o._binBE.ui8, l = 0; l < 4; l++) c[l] = a[s + l];
          return o._binBE.fl32[0];
        },
        readDouble: function(a, s) {
          for (var c = o._binBE.ui8, l = 0; l < 8; l++) c[l] = a[s + l];
          return o._binBE.fl64[0];
        }
      }, o._copyTile = function(a, s, c, l, d, u, f, h) {
        for (var m = Math.min(s, d - f), p = Math.min(c, u - h), g = 0; g < p; g++)
          for (var v = (h + g) * d + f, x = g * s, y = 0; y < m; y++) l[v + y] = a[x + y];
      }, o.LosslessJpegDecode = function() {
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
          var u = this._, f = this.G, h = Math.min(u, d);
          d -= h, u -= h;
          for (var m = f >>> u & (1 << h) - 1; d > 0; )
            f = this.w[this.N], this.N += 1 + (f + 1 >>> 8), h = Math.min(8, d), d -= h, u = 8 - h, m <<= h, m |= f >>> u & (1 << h) - 1;
          return this._ = u, this.G = f, m;
        } };
        var s = {};
        s.X = function() {
          return [0, 0, -1];
        }, s.s = function(d, u, f) {
          d[s.Y(d, 0, f) + 2] = u;
        }, s.Y = function(d, u, f) {
          if (d[u + 2] != -1) return 0;
          if (f == 0) return u;
          for (var h = 0; h < 2; h++) {
            d[u + h] == 0 && (d[u + h] = d.length, d.push(0), d.push(0), d.push(-1));
            var m = s.Y(d, d[u + h], f - 1);
            if (m != 0) return m;
          }
          return 0;
        }, s.B = function(d, u) {
          for (var f = 0, h = 0, m = 0, p = u._, g = u.G, v = u.N; ; )
            if (p == 0 && (g = u.w[v], v += 1 + (g + 1 >>> 8), p = 8), m = g >>> --p & 1, f = d[f + m], h = d[f + 2], h != -1)
              return u._ = p, u.G = g, u.N = v, h;
          return -1;
        };
        function c(d) {
          this.z = new a(d), this.D(this.z);
        }
        c.prototype = { $: function(d, u) {
          this.Q = d.i(), this.F = d.l(), this.o = d.l();
          var f = this.O = d.i();
          this.L = [];
          for (var h = 0; h < f; h++) {
            var m = d.i();
            d.i(), d.i(), this.L[m] = h;
          }
          d.t(d.N + u - (6 + f * 3));
        }, e: function() {
          var d = 0, u = this.z.i();
          this.H == null && (this.H = {});
          for (var f = this.H[u] = s.X(), h = [], m = 0; m < 16; m++)
            h[m] = this.z.i(), d += h[m];
          for (var m = 0; m < 16; m++) for (var p = 0; p < h[m]; p++) s.s(f, this.z.i(), m + 1);
          return d + 17;
        }, W: function(d) {
          for (; d > 0; ) d -= this.e();
        }, p: function(d, u) {
          var f = d.i();
          this.U || (this.U = []);
          for (var h = 0; h < f; h++) {
            var m = d.i(), p = d.i();
            this.U[this.L[m]] = this.H[p >>> 4];
          }
          this.g = d.i(), d.t(d.N + u - (2 + f * 2));
        }, D: function(d) {
          var u = !1, f = d.l();
          if (f === c.q)
            do {
              var f = d.l(), h = d.l() - 2;
              switch (f) {
                case c.m:
                  this.$(d, h);
                  break;
                case c.K:
                  this.W(h);
                  break;
                case c.V:
                  this.p(d, h), u = !0;
                  break;
                default:
                  d.t(d.N + h);
                  break;
              }
            } while (!u);
        }, I: function(d, u) {
          var f = s.B(u, d);
          if (f == 16) return -32768;
          var h = d.Z(f);
          return h & 1 << f - 1 || (h -= (1 << f) - 1), h;
        }, B: function(d, u) {
          for (var f = this.z, h = this.O, m = this.F, p = this.I, g = this.g, v = this.o * h, x = this.U, y = 0; y < h; y++)
            d[y] = p(f, x[y]) + (1 << this.Q - 1);
          for (var S = h; S < v; S += h)
            for (var y = 0; y < h; y++) d[S + y] = p(f, x[y]) + d[S + y - h];
          for (var F = u, k = 1; k < m; k++) {
            for (var y = 0; y < h; y++)
              d[F + y] = p(f, x[y]) + d[F + y - u];
            for (var S = h; S < v; S += h)
              for (var y = 0; y < h; y++) {
                var M = F + S + y, C = d[M - h];
                g == 6 && (C = d[M - u] + (C - d[M - h - u] >>> 1)), d[M] = C + p(f, x[y]);
              }
            F += u;
          }
        } }, c.m = 65475, c.K = 65476, c.q = 65496, c.V = 65498;
        function l(d) {
          var u = new c(d), f = u.Q > 8 ? Uint16Array : Uint8Array, h = new f(u.o * u.F * u.O), m = u.o * u.O;
          return u.B(h, m), h;
        }
        return l;
      }();
    })(e, r);
  })();
})(yl);
var sp = yl.exports;
const Qo = /* @__PURE__ */ gl(sp);
class Fl {
  constructor(e) {
    this.presentation = e;
  }
  cache = /* @__PURE__ */ new Map();
  tints = /* @__PURE__ */ new Map();
  tintQueue = Promise.resolve();
  getUrl(e) {
    const r = this.cache.get(e);
    if (r)
      return r;
    const n = this.presentation.media[e];
    if (!n)
      return "";
    const { contentType: o, data: i } = n.preview ?? n;
    let a = "";
    const s = !n.preview && lp(e, o) ? dp(i) : void 0;
    if (s)
      a = s;
    else if (typeof URL < "u" && typeof URL.createObjectURL == "function") {
      const c = i.buffer instanceof ArrayBuffer ? new Uint8Array(i.buffer, i.byteOffset, i.byteLength) : new Uint8Array(i);
      a = URL.createObjectURL(new Blob([c], { type: o }));
    } else
      a = `data:${o};base64,${fp(i)}`;
    return this.cache.set(e, a), a;
  }
  getTintedPicture(e, r) {
    let n = this.tints.get(e);
    n || this.tints.set(e, n = /* @__PURE__ */ new Map());
    const o = JSON.stringify([r.color, r.alpha]), i = n.get(o);
    if (i) return i.result;
    const a = {
      result: this.tintQueue.then(async () => {
        if (this.tints.get(e) !== n || typeof URL.createObjectURL != "function") return;
        const s = this.getUrl(e);
        if (!s) return;
        const c = await cp(s, r);
        return !c || this.tints.get(e) !== n ? void 0 : { url: a.url = URL.createObjectURL(c.blob), width: c.width, height: c.height };
      }).catch(() => {
      })
    };
    return this.tintQueue = a.result.then(() => {
    }), n.set(o, a), a.result;
  }
  evict(e) {
    const r = this.cache.get(e), n = this.tints.get(e);
    if (this.cache.delete(e), this.tints.delete(e), !(typeof URL > "u" || typeof URL.revokeObjectURL != "function") && (r?.startsWith("blob:") && URL.revokeObjectURL(r), n))
      for (const o of n.values())
        o.url && URL.revokeObjectURL(o.url);
  }
  destroy() {
    for (const e of this.cache.keys()) this.evict(e);
    for (const e of this.tints.keys()) this.evict(e);
  }
}
async function cp(t, e) {
  const r = document.createElement("img");
  r.src = t, await r.decode();
  const { naturalWidth: n, naturalHeight: o } = r;
  if (!n || !o) return;
  const i = Math.min(1, 8192 / Math.max(n, o), Math.sqrt(8388608 / (n * o))), a = document.createElement("canvas");
  a.width = Math.max(1, Math.floor(n * i)), a.height = Math.max(1, Math.floor(o * i));
  try {
    const s = a.getContext("2d");
    if (!s) return;
    s.drawImage(r, 0, 0, a.width, a.height), s.globalCompositeOperation = "source-atop", s.globalAlpha = e.alpha, s.fillStyle = e.color, s.fillRect(0, 0, a.width, a.height);
    const c = await new Promise((l) => a.toBlob(l));
    if (c) return { blob: c, width: n, height: o };
  } finally {
    a.width = a.height = 0;
  }
}
function lp(t, e) {
  return /\.tiff?$/i.test(t) || /^image\/tiff?$/i.test(e);
}
function dp(t) {
  if (!(typeof document > "u"))
    try {
      const e = up(t), r = Qo.decode(e);
      if (!r.length)
        return;
      for (const d of r)
        if (Qo.decodeImage(e, d, r), Number(d.width) > 0 && Number(d.height) > 0 && d.data instanceof Uint8Array) break;
      const n = r.find((d) => Number(d.width) > 0 && Number(d.height) > 0 && d.data instanceof Uint8Array) ?? r.find((d) => Number(d.width) > 0 && Number(d.height) > 0) ?? r[0], o = Number(n.width), i = Number(n.height);
      if (!Number.isFinite(o) || !Number.isFinite(i) || o <= 0 || i <= 0)
        return;
      const a = Qo.toRGBA8(n), s = document.createElement("canvas");
      s.width = o, s.height = i;
      const c = s.getContext("2d");
      if (!c)
        return;
      const l = c.createImageData(o, i);
      return l.data.set(a), c.putImageData(l, 0, 0), s.toDataURL("image/png");
    } catch {
      return;
    }
}
function up(t) {
  if (t.byteOffset === 0 && t.byteLength === t.buffer.byteLength && t.buffer instanceof ArrayBuffer)
    return t.buffer;
  const e = new Uint8Array(t.byteLength);
  return e.set(t), e.buffer;
}
function fp(t) {
  const e = t.toBase64;
  if (e) return e.call(t);
  if (typeof Buffer < "u")
    return Buffer.from(t.buffer, t.byteOffset, t.byteLength).toString("base64");
  const r = [];
  for (let n = 0; n < t.length; n += 32768)
    r.push(Reflect.apply(String.fromCharCode, null, t.subarray(n, n + 32768)));
  return btoa(r.join(""));
}
var fe = Uint8Array, Ir = Uint16Array, hp = Int32Array, Al = new fe([
  0,
  0,
  0,
  0,
  0,
  0,
  0,
  0,
  1,
  1,
  1,
  1,
  2,
  2,
  2,
  2,
  3,
  3,
  3,
  3,
  4,
  4,
  4,
  4,
  5,
  5,
  5,
  5,
  0,
  /* unused */
  0,
  0,
  /* impossible */
  0
]), kl = new fe([
  0,
  0,
  0,
  0,
  1,
  1,
  2,
  2,
  3,
  3,
  4,
  4,
  5,
  5,
  6,
  6,
  7,
  7,
  8,
  8,
  9,
  9,
  10,
  10,
  11,
  11,
  12,
  12,
  13,
  13,
  /* unused */
  0,
  0
]), pp = new fe([16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15]), _l = function(t, e) {
  for (var r = new Ir(31), n = 0; n < 31; ++n)
    r[n] = e += 1 << t[n - 1];
  for (var o = new hp(r[30]), n = 1; n < 30; ++n)
    for (var i = r[n]; i < r[n + 1]; ++i)
      o[i] = i - r[n] << 5 | n;
  return { b: r, r: o };
}, Ml = _l(Al, 2), Cl = Ml.b, mp = Ml.r;
Cl[28] = 258, mp[258] = 28;
var gp = _l(kl, 0), yp = gp.b, bi = new Ir(32768);
for (var Vt = 0; Vt < 32768; ++Vt) {
  var Qe = (Vt & 43690) >> 1 | (Vt & 21845) << 1;
  Qe = (Qe & 52428) >> 2 | (Qe & 13107) << 2, Qe = (Qe & 61680) >> 4 | (Qe & 3855) << 4, bi[Vt] = ((Qe & 65280) >> 8 | (Qe & 255) << 8) >> 1;
}
var tn = function(t, e, r) {
  for (var n = t.length, o = 0, i = new Ir(e); o < n; ++o)
    t[o] && ++i[t[o] - 1];
  var a = new Ir(e);
  for (o = 1; o < e; ++o)
    a[o] = a[o - 1] + i[o - 1] << 1;
  var s;
  if (r) {
    s = new Ir(1 << e);
    var c = 15 - e;
    for (o = 0; o < n; ++o)
      if (t[o])
        for (var l = o << 4 | t[o], d = e - t[o], u = a[t[o] - 1]++ << d, f = u | (1 << d) - 1; u <= f; ++u)
          s[bi[u] >> c] = l;
  } else
    for (s = new Ir(n), o = 0; o < n; ++o)
      t[o] && (s[o] = bi[a[t[o] - 1]++] >> 15 - t[o]);
  return s;
}, bn = new fe(288);
for (var Vt = 0; Vt < 144; ++Vt)
  bn[Vt] = 8;
for (var Vt = 144; Vt < 256; ++Vt)
  bn[Vt] = 9;
for (var Vt = 256; Vt < 280; ++Vt)
  bn[Vt] = 7;
for (var Vt = 280; Vt < 288; ++Vt)
  bn[Vt] = 8;
var El = new fe(32);
for (var Vt = 0; Vt < 32; ++Vt)
  El[Vt] = 5;
var xp = /* @__PURE__ */ tn(bn, 9, 1), vp = /* @__PURE__ */ tn(El, 5, 1), ti = function(t) {
  for (var e = t[0], r = 1; r < t.length; ++r)
    t[r] > e && (e = t[r]);
  return e;
}, Pe = function(t, e, r) {
  var n = e / 8 | 0;
  return (t[n] | t[n + 1] << 8) >> (e & 7) & r;
}, ei = function(t, e) {
  var r = e / 8 | 0;
  return (t[r] | t[r + 1] << 8 | t[r + 2] << 16) >> (e & 7);
}, bp = function(t) {
  return (t + 7) / 8 | 0;
}, zn = function(t, e, r) {
  return (e == null || e < 0) && (e = 0), (r == null || r > t.length) && (r = t.length), new fe(t.subarray(e, r));
}, wp = [
  "unexpected EOF",
  "invalid block type",
  "invalid length/literal",
  "invalid distance",
  "stream finished",
  "no stream handler",
  ,
  "no callback",
  "invalid UTF-8 data",
  "extra field too long",
  "date not in range 1980-2099",
  "filename too long",
  "stream finishing",
  "invalid zip data"
  // determined by unknown compression method
], Fe = function(t, e, r) {
  var n = new Error(e || wp[t]);
  if (n.code = t, Error.captureStackTrace && Error.captureStackTrace(n, Fe), !r)
    throw n;
  return n;
}, ca = function(t, e, r, n) {
  var o = t.length, i = n ? n.length : 0;
  if (!o || e.f && !e.l)
    return r || new fe(0);
  var a = !r, s = a || e.i != 2, c = e.i;
  a && (r = new fe(o * 3));
  var l = function(U) {
    var gt = r.length;
    if (U > gt) {
      var D = new fe(Math.max(gt * 2, U));
      D.set(r), r = D;
    }
  }, d = e.f || 0, u = e.p || 0, f = e.b || 0, h = e.l, m = e.d, p = e.m, g = e.n, v = o * 8;
  do {
    if (!h) {
      d = Pe(t, u, 1);
      var x = Pe(t, u + 1, 3);
      if (u += 3, x)
        if (x == 1)
          h = xp, m = vp, p = 9, g = 5;
        else if (x == 2) {
          var k = Pe(t, u, 31) + 257, M = Pe(t, u + 10, 15) + 4, C = k + Pe(t, u + 5, 31) + 1;
          u += 14;
          for (var R = new fe(C), N = new fe(19), T = 0; T < M; ++T)
            N[pp[T]] = Pe(t, u + T * 3, 7);
          u += M * 3;
          for (var q = ti(N), z = (1 << q) - 1, X = tn(N, q, 1), T = 0; T < C; ) {
            var Z = X[Pe(t, u, z)];
            u += Z & 15;
            var y = Z >> 4;
            if (y < 16)
              R[T++] = y;
            else {
              var ot = 0, K = 0;
              for (y == 16 ? (K = 3 + Pe(t, u, 3), u += 2, ot = R[T - 1]) : y == 17 ? (K = 3 + Pe(t, u, 7), u += 3) : y == 18 && (K = 11 + Pe(t, u, 127), u += 7); K--; )
                R[T++] = ot;
            }
          }
          var J = R.subarray(0, k), P = R.subarray(k);
          p = ti(J), g = ti(P), h = tn(J, p, 1), m = tn(P, g, 1);
        } else
          Fe(1);
      else {
        var y = bp(u) + 4, S = t[y - 4] | t[y - 3] << 8, F = y + S;
        if (F > o) {
          c && Fe(0);
          break;
        }
        s && l(f + S), r.set(t.subarray(y, F), f), e.b = f += S, e.p = u = F * 8, e.f = d;
        continue;
      }
      if (u > v) {
        c && Fe(0);
        break;
      }
    }
    s && l(f + 131072);
    for (var Y = (1 << p) - 1, O = (1 << g) - 1, Q = u; ; Q = u) {
      var ot = h[ei(t, u) & Y], $ = ot >> 4;
      if (u += ot & 15, u > v) {
        c && Fe(0);
        break;
      }
      if (ot || Fe(2), $ < 256)
        r[f++] = $;
      else if ($ == 256) {
        Q = u, h = null;
        break;
      } else {
        var ht = $ - 254;
        if ($ > 264) {
          var T = $ - 257, st = Al[T];
          ht = Pe(t, u, (1 << st) - 1) + Cl[T], u += st;
        }
        var yt = m[ei(t, u) & O], vt = yt >> 4;
        yt || Fe(3), u += yt & 15;
        var P = yp[vt];
        if (vt > 3) {
          var st = kl[vt];
          P += ei(t, u) & (1 << st) - 1, u += st;
        }
        if (u > v) {
          c && Fe(0);
          break;
        }
        s && l(f + 131072);
        var kt = f + ht;
        if (f < P) {
          var I = i - P, H = Math.min(P, kt);
          for (I + f < 0 && Fe(3); f < H; ++f)
            r[f] = n[I + f];
        }
        for (; f < kt; ++f)
          r[f] = r[f - P];
      }
    }
    e.l = h, e.p = Q, e.b = f, e.f = d, h && (d = 1, e.m = p, e.d = m, e.n = g);
  } while (!d);
  return f != r.length && a ? zn(r, 0, f) : r.subarray(0, f);
}, Sp = /* @__PURE__ */ new fe(0), Fp = function(t) {
  (t[0] != 31 || t[1] != 139 || t[2] != 8) && Fe(6, "invalid gzip data");
  var e = t[3], r = 10;
  e & 4 && (r += (t[10] | t[11] << 8) + 2);
  for (var n = (e >> 3 & 1) + (e >> 4 & 1); n > 0; n -= !t[r++])
    ;
  return r + (e & 2);
}, Ap = function(t) {
  var e = t.length;
  return (t[e - 4] | t[e - 3] << 8 | t[e - 2] << 16 | t[e - 1] << 24) >>> 0;
}, kp = /* @__PURE__ */ function() {
  function t(e, r) {
    typeof e == "function" && (r = e, e = {}), this.ondata = r;
    var n = e && e.dictionary && e.dictionary.subarray(-32768);
    this.s = { i: 0, b: n ? n.length : 0 }, this.o = new fe(32768), this.p = new fe(0), n && this.o.set(n);
  }
  return t.prototype.e = function(e) {
    if (this.ondata || Fe(5), this.d && Fe(4), !this.p.length)
      this.p = e;
    else if (e.length) {
      var r = new fe(this.p.length + e.length);
      r.set(this.p), r.set(e, this.p.length), this.p = r;
    }
  }, t.prototype.c = function(e) {
    this.s.i = +(this.d = e || !1);
    var r = this.s.b, n = ca(this.p, this.s, this.o);
    this.ondata(zn(n, r, this.s.b), this.d), this.o = zn(n, this.s.b - 32768), this.s.b = this.o.length, this.p = zn(this.p, this.s.p / 8 | 0), this.s.p &= 7;
  }, t.prototype.push = function(e, r) {
    this.e(e), this.c(r);
  }, t;
}();
function _p(t, e) {
  return ca(t, { i: 2 }, e && e.out, e && e.dictionary);
}
function Mp(t, e) {
  var r = Fp(t);
  return r + 8 > t.length && Fe(6, "invalid gzip data"), ca(t.subarray(r, -8), { i: 2 }, new fe(Ap(t)), e);
}
var Cp = typeof TextDecoder < "u" && /* @__PURE__ */ new TextDecoder(), Ep = 0;
try {
  Cp.decode(Sp, { stream: !0 }), Ep = 1;
} catch {
}
const Tp = 8 * 1024 * 1024, Lp = 5e3;
let ri;
async function Np() {
  const { default: t } = await import("./metafile-asset-CvTQsvvi.js"), e = t, r = await fetch(typeof e == "function" ? e() : e);
  if (!r.ok) throw new Error("Could not load the metafile decoder.");
  const n = await r.arrayBuffer();
  return WebAssembly.compile(r.headers.get("content-type")?.split(";", 1)[0] === "application/wasm+gzip" ? Mp(new Uint8Array(n)) : n);
}
function Cs(t, e) {
  const r = new WebAssembly.Instance(t).exports, n = r.reserve_input(e.byteLength);
  if (!n) return;
  new Uint8Array(r.memory.buffer, n, e.byteLength).set(new Uint8Array(e));
  const o = r.render_svg();
  if (o) return r.memory.buffer.slice(o, o + r.output_size());
}
function Rp(t) {
  self.onmessage = ({ data: e }) => {
    let r;
    try {
      r = t(e.module, e.source);
    } catch {
    }
    self.postMessage(r, { transfer: r ? [r] : [] });
  };
}
function Bp(t) {
  let e, r, n = !1;
  const o = () => {
    n = !0, e?.terminate(), e = void 0, r && URL.revokeObjectURL(r), r = void 0;
  };
  return {
    destroy: o,
    async render(i) {
      if (!(n || t?.aborted || i.byteLength > Tp))
        try {
          ri ??= Np().catch((l) => {
            throw ri = void 0, l;
          });
          const a = await ri;
          if (n || t?.aborted) return;
          const s = Uint8Array.from(i).buffer;
          if (typeof Worker > "u") {
            const l = Cs(a, s);
            return l ? new Uint8Array(l) : void 0;
          }
          e || (r = URL.createObjectURL(new Blob([`(${Rp.toString()})(${Cs.toString()});`], { type: "text/javascript" })), e = new Worker(r));
          const c = e;
          return await new Promise((l) => {
            const d = (h) => {
              clearTimeout(f), t?.removeEventListener("abort", u), c.onmessage = c.onerror = c.onmessageerror = null, l(h ? new Uint8Array(h) : void 0);
            }, u = () => {
              o(), d();
            }, f = setTimeout(u, Lp);
            t?.addEventListener("abort", u, { once: !0 }), c.onmessage = ({ data: h }) => d(h instanceof ArrayBuffer ? h : void 0), c.onerror = (h) => {
              h.preventDefault(), u();
            }, c.onmessageerror = u;
            try {
              c.postMessage({ module: a, source: s }, [s]);
            } catch {
              u();
            }
          });
        } catch {
          o();
          return;
        }
    }
  };
}
function Rt(t) {
  return t == null ? [] : Array.isArray(t) ? t : [t];
}
function ae(t, e, r) {
  return Math.min(Math.max(t, e), r);
}
function Es(t) {
  const e = t.replace(/\\/g, "/").split("/"), r = [];
  for (const n of e)
    if (!(!n || n === ".")) {
      if (n === "..") {
        r.pop();
        continue;
      }
      r.push(n);
    }
  return r.join("/");
}
function Pp(t, e) {
  if (e.startsWith("/"))
    return Es(e.slice(1));
  const r = t.split("/").slice(0, -1).join("/");
  return Es(`${r}/${e}`);
}
function Mt(t, e = 0) {
  if (typeof t == "number")
    return Number.isFinite(t) ? t : e;
  if (typeof t == "string" && t.trim().length > 0) {
    const r = Number(t);
    return Number.isFinite(r) ? r : e;
  }
  return e;
}
function pe(t) {
  return t == null || typeof t != "object" ? t : typeof structuredClone == "function" ? structuredClone(t) : JSON.parse(JSON.stringify(t));
}
const Ip = 9525, jp = 6e4;
function jt(t) {
  return t / Ip;
}
function wn(t) {
  return t / jp;
}
async function $p(t, e) {
  if (t.length < 12 || e.aborted) return;
  const r = new DataView(t.buffer, t.byteOffset, t.byteLength);
  if ([65536, 1330926671, 1953658213].includes(r.getUint32(0))) return t;
  if (t.length < 96 || r.getUint16(34, !0) !== 20556) return;
  const n = r.getUint32(8, !0), o = r.getUint32(12, !0), i = t.length - r.getUint32(4, !0);
  if (r.getUint32(0, !0) !== t.length || i >= t.length || i < 96 || ![65536, 131073, 131074].includes(n) || r.getUint16(32, !0) & 514 || o & 128) return;
  let a = 80;
  for (let l = 0; l < 4; l++) {
    if (a + 4 > i) return;
    a += 4 + r.getUint16(a + 2, !0);
  }
  if (a > i || n !== 65536 && (a + 4 > i || r.getUint16(a + 2, !0))) return;
  const s = t.subarray(i), c = !!(o & 268435456);
  if (o & 4) {
    const { decompressMtxFont: l } = await import("./embedded-font-worker-BJs9_fZO.js");
    return l(s, c, e);
  }
  return c ? s.map((l) => l ^ 80) : s;
}
const Tl = /* @__PURE__ */ new WeakMap();
let Dp = 0;
function Hn(t) {
  return t ? Tl.get(t) : void 0;
}
function Op(t, e, r, n) {
  if (!e.length) return;
  const o = n && e.some((l) => l.faces.length) ? Gc(r, n) : void 0, i = new Set(e.map((l) => l.family)), a = /* @__PURE__ */ new Map(), s = /* @__PURE__ */ new Set(), c = { declared: i, aliases: a, loaded: s, loading: !!o };
  if (Tl.set(t, c), !(!o || !n)) {
    for (const { family: l, faces: d } of e)
      d.length && a.set(l, `filens-pptx-embedded-${++Dp}`);
    return n.addEventListener("abort", () => {
      a.clear(), s.clear(), c.loading = !1;
    }, { once: !0 }), async () => {
      for (const { family: l, faces: d } of e)
        for (const { entry: u, descriptors: f } of d) {
          if (n.aborted) return !1;
          try {
            const h = await $p(await u.async("uint8array"), n);
            h && await o(a.get(l), h, f) && !n.aborted && s.add(l);
          } catch {
          }
        }
      return c.loading = !1, s.size > 0;
    };
  }
}
function Ll({ anchor: t, additionalAnchors: e = [] }) {
  return t ? [t, ...e] : e;
}
function en(t, e, r) {
  const { id: n, creationId: o } = e;
  if (o) {
    const i = t.find((a) => r(a)?.creationId === o);
    if (i !== void 0) return i;
  }
  return n ? t.find((i) => {
    const a = r(i);
    return a?.id === n && (!o || !a.creationId);
  }) : void 0;
}
function Un(t) {
  return t ? t.commentSources?.length ? [...t.slides, ...t.commentSources.map((e) => e.slide)] : t.slides : [];
}
const la = new TextDecoder(), zp = new TextDecoder("utf-8", { fatal: !0 }), Nl = 20, Fo = 56, eo = 4294967295, da = 65557 + Nl, ro = 128 * 1024 * 1024, Ts = 4 * 1024, Hp = 64 * 1024;
async function Up(t, e = {}) {
  e.signal?.throwIfAborted();
  const r = Xp(t, e);
  if (r) return r;
  const { default: n } = await import("./jszip.min-BlVOKyQy.js").then((a) => a.j);
  e.signal?.throwIfAborted();
  let o;
  try {
    o = await n.loadAsync(t);
  } catch (a) {
    throw a instanceof Error && /encrypted/i.test(a.message) ? new zr("password_required") : a;
  }
  e.signal?.throwIfAborted();
  const i = { remaining: 8 * 1024 * 1024 };
  return new Map(Object.values(o.files).map((a) => {
    const s = a, c = $l(async () => {
      if ((s._data?.uncompressedSize ?? 0) > (e.maxEntryBytes ?? ro))
        throw new Error("Archive entry exceeds the preview size limit.");
      const l = await a.async("uint8array");
      return e.sensitive ? new Uint8Array(l) : l;
    }, s._data?.uncompressedSize, i, e);
    return [a.name, {
      name: a.name,
      directory: a.dir,
      size: s._data?.uncompressedSize,
      modified: a.date?.getTime(),
      bytes: c,
      text: () => jl(c, e.sensitive)
    }];
  }));
}
function Xp(t, e) {
  const r = Rl(t.subarray(-da), t.length);
  if (!r) return;
  const n = "record" in r ? Bl(t.subarray(r.record, r.record + Fo), r) : r;
  if (!n) return;
  const o = new DataView(t.buffer, t.byteOffset, t.byteLength);
  return Il(t.subarray(n.start, n.start + n.size), n.count, e, (i, a) => {
    const s = Pl(o, i, i, a, n.start);
    if (s !== void 0) return () => (c, l) => t.subarray(s + c, s + c + l);
  }, { remaining: 8 * 1024 * 1024 });
}
async function Ls(t, e, r, n = !1) {
  const o = Math.max(0, t - da), i = await e(o, t - o, r.signal), a = Rl(i, t);
  if (!a) return;
  const s = async (u, f, h) => (h?.throwIfAborted(), f ? u >= o ? i.subarray(u - o, u - o + f) : e(u, f, h) : new Uint8Array()), c = "record" in a ? Bl(await s(a.record, Fo, r.signal), a) : a;
  if (!c || c.size > ro) return;
  const l = await s(c.start, c.size, r.signal), d = n && !r.sensitive && c.count >= 128 ? Wp(s, c.start) : void 0;
  return Il(l, c.count, r, (u, f, h) => {
    if (u > c.start - 30 - f) return;
    const m = d && f <= Ts && h <= Ts ? d : s;
    return async (p) => {
      const g = await m(u, 30, p), v = Pl(new DataView(g.buffer, g.byteOffset, g.byteLength), 0, u, f, c.start);
      if (v === void 0) throw new Error("Invalid ZIP local file header.");
      return (x, y) => m(v + x, y, p);
    };
  });
}
function Wp(t, e) {
  let r = 0, n;
  return async (o, i, a) => {
    if (a?.throwIfAborted(), !i) return new Uint8Array();
    if (!n || o < r || o + i > r + n.length) {
      const s = Math.min(Hp, e - o);
      try {
        const c = await t(o, s, a);
        if (c.length !== s) return t(o, i, a);
        n = c, r = o;
      } catch {
        return a?.throwIfAborted(), t(o, i, a);
      }
    }
    return new Uint8Array(n.subarray(o - r, o - r + i));
  };
}
function Rl(t, e) {
  const r = new DataView(t.buffer, t.byteOffset, t.byteLength);
  let n = t.length - 22;
  for (; n >= 0 && !(r.getUint32(n, !0) === 101010256 && n + 22 + r.getUint16(n + 20, !0) === t.length); n--)
    ;
  if (n < 0) return;
  if ([4, 6].some((d) => {
    const u = r.getUint16(n + d, !0);
    return u !== 0 && u !== 65535;
  })) throw new Error("Multi-volume ZIP requires all archive parts.");
  const o = r.getUint16(n + 10, !0), i = r.getUint32(n + 12, !0), a = r.getUint32(n + 16, !0);
  if (!r.getUint16(n + 4, !0) && !r.getUint16(n + 6, !0) && r.getUint16(n + 8, !0) === o && o !== 65535 && i !== eo && a !== eo && a + i === e - t.length + n) return { start: a, size: i, count: o };
  const s = n - Nl;
  if (s < 0 || r.getUint32(s, !0) !== 117853008) return;
  if (r.getUint32(s + 4, !0) !== 0 || r.getUint32(s + 16, !0) !== 1)
    throw new Error("Multi-volume ZIP requires all archive parts.");
  const c = gr(r, s + 8), l = e - t.length + s;
  if (!(c === void 0 || c > l - Fo))
    return { record: c, locator: l };
}
function Bl(t, { record: e, locator: r }) {
  if (t.length !== Fo) return;
  const n = new DataView(t.buffer, t.byteOffset, t.byteLength);
  if (n.getUint32(0, !0) !== 101075792 || gr(n, 4) !== r - e - 12) return;
  if (n.getUint32(16, !0) !== 0 || n.getUint32(20, !0) !== 0)
    throw new Error("Multi-volume ZIP requires all archive parts.");
  const o = gr(n, 32), i = gr(n, 40), a = gr(n, 48);
  if (!(o === void 0 || i === void 0 || a === void 0 || gr(n, 24) !== o || a !== e - i))
    return { start: a, size: i, count: o };
}
function gr(t, e) {
  const r = Number(t.getBigUint64(e, !0));
  return Number.isSafeInteger(r) ? r : void 0;
}
function qp(t, e, r, n, o) {
  for (let i = 0; i < n.length; i++) {
    if (n[i] !== eo) continue;
    const a = e <= r - 8 ? gr(t, e) : void 0;
    if (a === void 0) return;
    n[i] = a, e += 8;
  }
  return o !== 65535 ? o : e <= r - 4 ? t.getUint32(e, !0) : void 0;
}
const Gp = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■ ";
function Yp(t, e) {
  if (e & 2048 || !t.some((r) => r >= 128)) return la.decode(t);
  try {
    return zp.decode(t);
  } catch {
    return Array.from(t, (r) => r < 128 ? String.fromCharCode(r) : Gp[r - 128]).join("");
  }
}
function Vp(t) {
  let e = 4294967295;
  for (const r of t) {
    e ^= r;
    for (let n = 0; n < 8; n++) e = e & 1 ? 3988292384 ^ e >>> 1 : e >>> 1;
  }
  return (e ^ 4294967295) >>> 0;
}
function Pl(t, e, r, n, o) {
  if (r > o - 30 || t.getUint32(e, !0) !== 67324752) return;
  const i = r + 30 + t.getUint16(e + 26, !0) + t.getUint16(e + 28, !0);
  return n <= o - i ? i : void 0;
}
function Il(t, e, r, n, o) {
  const i = new DataView(t.buffer, t.byteOffset, t.byteLength), a = r.maxEntryBytes ?? ro, s = /* @__PURE__ */ new Map();
  let c = 0;
  const l = t.length;
  if (!(e > Math.floor(l / 46))) {
    for (let d = 0; d < e; d++) {
      if (c + 46 > l || i.getUint32(c, !0) !== 33639248) return;
      const u = i.getUint16(c + 8, !0), f = i.getUint16(c + 10, !0), h = [i.getUint32(c + 24, !0), i.getUint32(c + 20, !0), i.getUint32(c + 42, !0)], m = i.getUint16(c + 28, !0), p = i.getUint16(c + 30, !0), g = i.getUint16(c + 32, !0), v = c + 46 + m + p + g;
      if (v > l) return;
      if (u & 1) throw new zr("password_required");
      const x = t.subarray(c + 46, c + 46 + m);
      let y = i.getUint16(c + 34, !0), S = y === 65535 || h.includes(eo), F;
      const k = c + 46 + m + p;
      for (let Y = c + 46 + m; Y < k; ) {
        if (Y + 4 > k) return;
        const O = i.getUint16(Y, !0), Q = Y + 4, $ = Q + i.getUint16(Y + 2, !0);
        if ($ > k) return;
        if (O === 1 && S) {
          const ht = qp(i, Q, $, h, y);
          if (ht === void 0) return;
          y = ht, S = !1;
        } else O === 28789 && !(u & 2048) && $ - Q > 5 && t[Q] === 1 && i.getUint32(Q + 1, !0) === Vp(x) && (F = la.decode(t.subarray(Q + 5, $)));
        Y = $;
      }
      if (S || y !== 0) return;
      const [M, C, R] = h, N = F ?? Yp(x, u);
      let T = N;
      if (/(^|\/)\.\.?(\/|$)/.test(T)) {
        const Y = [];
        for (const O of T.split("/"))
          O === ".." ? Y.pop() : O !== "." && Y.push(O);
        T = Y.join("/");
      }
      const q = N.endsWith("/") || !!(i.getUint32(c + 38, !0) & 16);
      q && !T.endsWith("/") && (T += "/");
      const z = n(R, C, M);
      if (!z) return;
      const X = i.getUint16(c + 14, !0), Z = i.getUint16(c + 12, !0), ot = Date.UTC((X >> 9) + 1980, (X >> 5 & 15) - 1, X & 31, Z >> 11, Z >> 5 & 63, (Z & 31) * 2), K = (Y) => {
        if (M > a || !o && C > ro)
          throw new Error("Archive entry exceeds the preview size limit.");
        if (f !== 0 && f !== 8) throw new Error(`Unsupported ZIP compression method: ${f}.`);
        return z(Y);
      }, J = $l(async (Y) => {
        const O = await K(Y);
        Y?.throwIfAborted();
        const Q = await O(0, C);
        Y?.throwIfAborted();
        const $ = f === 0 ? Q : await Qp(Q, M, Y, r.sensitive);
        if ($.length !== M)
          throw r.sensitive && f === 8 && $.fill(0), new Error(`Invalid ZIP entry size: ${T}.`);
        return r.sensitive && f === 0 ? new Uint8Array($) : $;
      }, M, o, r), P = { name: T, directory: q, size: M, modified: ot, bytes: J, text: () => jl(J, r.sensitive) };
      (f === 0 || f === 8) && M >= Dl && (P.chunks = (Y = r.signal) => Zp(K, C, M, f, Y, r.signal)), s.set(T, P), c = v;
    }
    return c === l ? s : void 0;
  }
}
async function jl(t, e) {
  const r = await t();
  try {
    return la.decode(r);
  } finally {
    e && r.fill(0);
  }
}
function $l(t, e, r, { signal: n, sensitive: o }) {
  let i;
  return async (a, s = n) => {
    n?.throwIfAborted(), s?.throwIfAborted();
    const c = !o && r && e !== void 0 && e <= r.remaining, l = i ?? Promise.resolve().then(() => {
      const u = c ? n : s;
      return u?.throwIfAborted(), t(u);
    });
    !i && r && c && (r.remaining -= e, i = l, l.catch(() => {
      i === l && (i = void 0, r.remaining += e);
    }));
    const d = await l;
    return o && (n?.aborted || s?.aborted) && d.fill(0), n?.throwIfAborted(), s?.throwIfAborted(), d;
  };
}
const Dl = 256 * 1024, Ns = 1024 * 1024, Rs = 64 * 1024;
function Jp() {
  if (!(typeof DecompressionStream > "u"))
    try {
      return new DecompressionStream("deflate-raw");
    } catch {
      return;
    }
}
async function* Zp(t, e, r, n, o, i) {
  if (o?.throwIfAborted(), i?.throwIfAborted(), !e || n === 0 && e !== r) throw new Error("Invalid ZIP entry size.");
  const a = new AbortController(), s = () => a.abort(o?.aborted ? o.reason : i?.reason);
  o?.addEventListener("abort", s, { once: !0 }), i?.addEventListener("abort", s, { once: !0 });
  let c = 0, l = new Uint8Array();
  const d = n === 8 ? new kp((u) => {
    l = u;
  }) : void 0;
  try {
    const u = await t(a.signal);
    for (let f = 0; f < e; f += Ns) {
      a.signal.throwIfAborted();
      const h = Math.min(Ns, e - f), m = await u(f, h);
      if (a.signal.throwIfAborted(), m.byteLength !== h) throw new Error("Invalid ZIP range response length.");
      if (!d) {
        yield m;
        continue;
      }
      for (let p = 0; p < h; p += 4096) {
        a.signal.throwIfAborted();
        const g = Math.min(p + 4096, h);
        if (d.push(m.subarray(p, g), f + g === e), c += l.byteLength, c > r) throw new Error("Invalid ZIP entry size.");
        for (let v = 0; v < l.byteLength; v += Rs)
          a.signal.throwIfAborted(), yield l.subarray(v, v + Rs);
      }
    }
    if (a.signal.throwIfAborted(), d && c !== r) throw new Error("Invalid ZIP entry size.");
  } finally {
    o?.removeEventListener("abort", s), i?.removeEventListener("abort", s);
  }
}
async function* Kp(t, e, r, n, o) {
  n?.throwIfAborted();
  let i = 0;
  const s = new ReadableStream({ pull(d) {
    const u = Math.min(i + 16384, t.length);
    u > i && d.enqueue(t.subarray(i, u)), i = u, i === t.length && d.close();
  } }).pipeThrough(r).getReader(), c = () => {
    s.cancel().catch(() => {
    });
  };
  n?.addEventListener("abort", c, { once: !0 });
  let l = 0;
  try {
    for (; ; ) {
      const { value: d, done: u } = await s.read();
      try {
        if (n?.throwIfAborted(), u) break;
        if (l += d.byteLength, l > e) throw new Error("Invalid ZIP entry size.");
        yield d;
      } finally {
        o && d?.fill(0);
      }
    }
    if (l !== e) throw new Error("Invalid ZIP entry size.");
  } finally {
    n?.removeEventListener("abort", c), await s.cancel().catch(() => {
    });
  }
}
async function Qp(t, e, r, n) {
  const o = e >= Dl ? Jp() : void 0;
  if (o) {
    const a = new Uint8Array(e);
    let s = 0;
    try {
      for await (const c of Kp(t, e, o, r, n))
        a.set(c, s), s += c.byteLength;
      return a;
    } catch (c) {
      throw n && a.fill(0), c;
    }
  }
  const i = new Uint8Array(e + 1);
  try {
    return _p(t, { out: i });
  } catch (a) {
    throw n && i.fill(0), a;
  }
}
async function Ol(t, e, r) {
  const { signal: n } = e;
  if (n?.throwIfAborted(), typeof t != "string") {
    const i = async (s, c, l) => {
      n?.throwIfAborted(), l?.throwIfAborted();
      const d = new Uint8Array(await t.slice(s, s + c).arrayBuffer());
      return n?.throwIfAborted(), l?.throwIfAborted(), d;
    };
    if (t.size > da) {
      const s = r === void 0 ? void 0 : await i(0, 1).catch(() => {
      });
      if (n?.throwIfAborted(), r === void 0 || s?.length === 1 && s[0] !== r) {
        const c = await Ls(t.size, i, e, !0).catch(() => {
        });
        if (n?.throwIfAborted(), c) return c;
      }
    }
    const a = new Uint8Array(await t.arrayBuffer());
    return n?.throwIfAborted(), a;
  }
  const o = new URL(t, typeof location > "u" ? void 0 : location.href);
  if (/^https?:$/.test(o.protocol)) {
    const i = await fetch(t, { headers: { Range: "bytes=0-0" }, signal: n }).catch(() => {
    });
    if (n?.throwIfAborted(), i?.status === 200) return Bs(i, n);
    if (i) {
      const a = zl(i);
      let s = i.status === 206 && a?.first === 0 && a.last === 0;
      if (s && r !== void 0) {
        const c = await Hl(i, 1, n).catch(() => {
        });
        s = c !== void 0 && c[0] !== r;
      }
      if (await Ul(i), n?.throwIfAborted(), s && a) {
        const c = await Ls(a.length, (l, d, u) => t0(t, l, d, a.length, i, n, u), e).catch(() => {
        });
        if (n?.throwIfAborted(), c) return c;
      }
      if (!i.ok && ![400, 405, 416].includes(i.status)) throw Xl(i);
    }
  }
  return Bs(await fetch(t, { signal: n }), n);
}
function zl(t) {
  const e = t.headers.get("Content-Encoding");
  if (e && e.toLowerCase() !== "identity") return;
  const r = /^bytes (\d+)-(\d+)\/(\d+)$/i.exec(t.headers.get("Content-Range") ?? "");
  if (!r) return;
  const n = Number(r[1]), o = Number(r[2]), i = Number(r[3]);
  if (!(!Number.isSafeInteger(i) || n > o || o >= i))
    return { first: n, last: o, length: i };
}
async function t0(t, e, r, n, o, i, a) {
  if (i?.throwIfAborted(), a?.throwIfAborted(), !r) return new Uint8Array();
  const s = i && a && i !== a ? new AbortController() : void 0, c = () => s?.abort();
  s && (i.addEventListener("abort", c, { once: !0 }), a.addEventListener("abort", c, { once: !0 }));
  const l = s?.signal ?? a ?? i;
  try {
    const d = e + r - 1, u = await fetch(t, { headers: { Range: `bytes=${e}-${d}` }, signal: l }), f = zl(u), h = ["ETag", "Last-Modified"].every((v) => {
      const x = o.headers.get(v);
      return !x || u.headers.get(v) === x;
    }), m = o.url, p = u.url, g = !m || !p || new URL(m).origin === new URL(p).origin;
    if (u.status !== 206 || f?.first !== e || f.last !== d || f.length !== n || !g || !h)
      throw await Ul(u), new Error("ZIP range response does not match the archive.");
    return await Hl(u, r, l);
  } finally {
    s && (i.removeEventListener("abort", c), a.removeEventListener("abort", c));
  }
}
async function Hl(t, e, r) {
  const n = t.body?.getReader();
  if (!n) throw new Error("Missing ZIP range response body.");
  const o = new Uint8Array(e);
  let i = 0;
  try {
    for (; ; ) {
      const { value: a, done: s } = await n.read();
      if (s) break;
      if (i + a.byteLength > e) throw new Error("Invalid ZIP range response length.");
      o.set(a, i), i += a.byteLength;
    }
    if (i !== e) throw new Error("Invalid ZIP range response length.");
    return r?.throwIfAborted(), o;
  } finally {
    await n.cancel().catch(() => {
    });
  }
}
async function Ul(t) {
  await t.body?.cancel().catch(() => {
  });
}
function Xl(t) {
  return Object.assign(new Error(`Failed to open ZIP source: ${t.status} ${t.statusText}`.trim()), {
    name: "ZipSourceHttpError",
    status: t.status
  });
}
async function Bs(t, e) {
  if (!t.ok) throw Xl(t);
  const r = new Uint8Array(await t.arrayBuffer());
  return e?.throwIfAborted(), r;
}
async function ua(t, e = {}) {
  const r = ArrayBuffer.isView(t) ? t : await Ol(t, e);
  if (r instanceof Map) return r;
  try {
    return await Up(r, e);
  } catch (n) {
    if (!(n instanceof zr) || n.code !== "password_required") throw n;
    return r0(r, e);
  }
}
const e0 = new TextDecoder();
async function r0(t, e) {
  const { ZipReader: r, Uint8ArrayReader: n, ERR_INVALID_PASSWORD: o } = await import("./zip-core-native-B-4ow4dR.js"), i = new r(new n(t), { useWebWorkers: !1 });
  try {
    const a = /* @__PURE__ */ new Map();
    for (const s of await i.getEntries()) {
      let c;
      const l = async (d = e.password, u = e.signal) => {
        if (u?.throwIfAborted(), c) return c;
        if (s.directory) return new Uint8Array();
        if (s.encrypted && !d) throw new zr("password_required");
        const f = e.sensitive || s.encrypted, h = e.maxEntryBytes ?? 128 * 1024 * 1024;
        if (s.uncompressedSize > h) throw new Error("Archive entry exceeds the preview size limit.");
        const m = [];
        try {
          let p = 0;
          await s.getData(new WritableStream({ write(x) {
            if (p += x.byteLength, p > h)
              throw f && x.fill(0), new Error("Archive entry exceeds the preview size limit.");
            m.push(x);
          } }), {
            password: d,
            signal: u,
            checkSignature: !0
          }), u?.throwIfAborted();
          const g = new Uint8Array(p);
          let v = 0;
          for (const x of m)
            g.set(x, v), v += x.byteLength;
          return !f && g.byteLength <= 8388608 && (c = g), g;
        } catch (p) {
          throw p instanceof Error && p.message === o ? new zr("password_invalid") : p;
        } finally {
          if (f) for (const p of m) p.fill(0);
        }
      };
      a.set(s.filename, {
        name: s.filename,
        directory: s.directory,
        encrypted: s.encrypted,
        size: s.uncompressedSize,
        modified: s.lastModDate?.getTime(),
        bytes: l,
        async text() {
          const d = await l();
          try {
            return e0.decode(d);
          } finally {
            (e.sensitive || s.encrypted) && d.fill(0);
          }
        }
      });
    }
    return a;
  } finally {
    await i.close();
  }
}
const n0 = 32, Ps = 4 * 1024 * 1024;
class o0 {
  constructor(e, r) {
    this.data = e, this.signal = r;
  }
  loaded;
  async async(e, r) {
    Jt(this.signal), Jt(r);
    let n = r ? this.read(r) : this.loaded;
    if (!n) {
      const i = this.loaded = this.read(this.signal);
      i.catch(() => {
        this.loaded === i && (this.loaded = void 0);
      }), n = i;
    }
    const o = await n;
    return Jt(this.signal), Jt(r), e === "text" ? new TextDecoder().decode(o) : o;
  }
  read(e) {
    return typeof this.data == "function" ? this.data(e) : Promise.resolve(this.data);
  }
}
async function i0(t, { signal: e, zipEntries: r } = {}) {
  Jt(e);
  const n = r ?? await ua(
    typeof t == "string" || typeof Blob < "u" && t instanceof Blob ? t : await Jn(t, { signal: e }),
    { signal: e }
  );
  Jt(e);
  const o = /* @__PURE__ */ new Map(), i = /* @__PURE__ */ new Map();
  let a = 0;
  const s = (c) => new o0((l) => c.bytes(void 0, l), e);
  return {
    clearCache() {
      o.clear(), i.clear(), a = 0;
    },
    file(c) {
      let l = o.get(c);
      if (!l) {
        const d = n.get(c);
        if (!d) return null;
        l = s(d), o.set(c, l);
      }
      return l;
    },
    xml(c) {
      const l = i.get(c);
      if (l)
        return i.delete(c), i.set(c, l), l.file;
      const d = n.get(c);
      if (!d) return null;
      const u = s(d), f = d.size ?? Ps;
      for (i.set(c, { file: u, bytes: f }), a += f; i.size > 1 && (i.size > n0 || a > Ps); ) {
        const [h, m] = i.entries().next().value;
        i.delete(h), a -= m.bytes;
      }
      return u;
    }
  };
}
const Vr = 216e5, Ln = Math.PI * 2;
function Wl(t, e, r, n, o) {
  if (e <= 0 || r <= 0 || o === 0) return;
  const i = (m) => {
    const p = m % Vr * Ln / Vr;
    return Math.atan2(e * Math.sin(p), r * Math.cos(p));
  }, a = i(n), s = o % Vr, c = Math.sign(o), l = i(n % Vr + s), d = s === 0 ? 0 : (c * (l - a) + Ln) % Ln, u = c * (d + (Math.abs(o) >= Vr ? Ln : 0));
  if (u === 0) return;
  const f = t.x - e * Math.cos(a), h = t.y - r * Math.sin(a);
  return { start: a, end: l, sweep: u, cx: f, cy: h, closes: s === 0 };
}
function a0(t, e, r, n, o) {
  if (e < 0 || r < 0) return;
  const i = Wl(t, e, r, n, o);
  if (!i) return [];
  const { start: a, end: s, sweep: c, cx: l, cy: d, closes: u } = i, f = Math.ceil(Math.abs(c) / (Math.PI / 4)), h = c / f, m = 4 / 3 * Math.tan(h / 4), p = [];
  let g = t;
  for (let v = 0; v < f; v++) {
    const x = a + v * h, y = v + 1 === f ? s : x + h, S = v + 1 === f && u, F = S ? t.x : l + e * Math.cos(y), k = S ? t.y : d + r * Math.sin(y), M = {
      type: "C",
      x1: g.x - m * e * Math.sin(x),
      y1: g.y + m * r * Math.cos(x),
      x2: F + m * e * Math.sin(y),
      y2: k - m * r * Math.cos(y),
      x: F,
      y: k
    };
    if (![M.x1, M.y1, M.x2, M.y2, F, k].every(Number.isFinite)) return;
    p.push(M), g = M;
  }
  return p;
}
var ql = { exports: {} };
(function(t) {
  var e = {}, r = function(o) {
    o.version = "0.11.2";
    function i(I) {
      for (var H = "", U = I.length - 1; U >= 0; ) H += I.charAt(U--);
      return H;
    }
    function a(I, H) {
      for (var U = ""; U.length < H; ) U += I;
      return U;
    }
    function s(I, H) {
      var U = "" + I;
      return U.length >= H ? U : a("0", H - U.length) + U;
    }
    function c(I, H) {
      var U = "" + I;
      return U.length >= H ? U : a(" ", H - U.length) + U;
    }
    function l(I, H) {
      var U = "" + I;
      return U.length >= H ? U : U + a(" ", H - U.length);
    }
    function d(I, H) {
      var U = "" + Math.round(I);
      return U.length >= H ? U : a("0", H - U.length) + U;
    }
    function u(I, H) {
      var U = "" + I;
      return U.length >= H ? U : a("0", H - U.length) + U;
    }
    var f = Math.pow(2, 32);
    function h(I, H) {
      if (I > f || I < -f) return d(I, H);
      var U = Math.round(I);
      return u(U, H);
    }
    function m(I, H) {
      return H = H || 0, I.length >= 7 + H && (I.charCodeAt(H) | 32) === 103 && (I.charCodeAt(H + 1) | 32) === 101 && (I.charCodeAt(H + 2) | 32) === 110 && (I.charCodeAt(H + 3) | 32) === 101 && (I.charCodeAt(H + 4) | 32) === 114 && (I.charCodeAt(H + 5) | 32) === 97 && (I.charCodeAt(H + 6) | 32) === 108;
    }
    var p = [
      ["Sun", "Sunday"],
      ["Mon", "Monday"],
      ["Tue", "Tuesday"],
      ["Wed", "Wednesday"],
      ["Thu", "Thursday"],
      ["Fri", "Friday"],
      ["Sat", "Saturday"]
    ], g = [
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
    function v(I) {
      I[0] = "General", I[1] = "0", I[2] = "0.00", I[3] = "#,##0", I[4] = "#,##0.00", I[9] = "0%", I[10] = "0.00%", I[11] = "0.00E+00", I[12] = "# ?/?", I[13] = "# ??/??", I[14] = "m/d/yy", I[15] = "d-mmm-yy", I[16] = "d-mmm", I[17] = "mmm-yy", I[18] = "h:mm AM/PM", I[19] = "h:mm:ss AM/PM", I[20] = "h:mm", I[21] = "h:mm:ss", I[22] = "m/d/yy h:mm", I[37] = "#,##0 ;(#,##0)", I[38] = "#,##0 ;[Red](#,##0)", I[39] = "#,##0.00;(#,##0.00)", I[40] = "#,##0.00;[Red](#,##0.00)", I[45] = "mm:ss", I[46] = "[h]:mm:ss", I[47] = "mmss.0", I[48] = "##0.0E+0", I[49] = "@", I[56] = '"上午/下午 "hh"時"mm"分"ss"秒 "';
    }
    var x = {};
    v(x);
    var y = [], S = 0;
    for (S = 5; S <= 8; ++S) y[S] = 32 + S;
    for (S = 23; S <= 26; ++S) y[S] = 0;
    for (S = 27; S <= 31; ++S) y[S] = 14;
    for (S = 50; S <= 58; ++S) y[S] = 14;
    for (S = 59; S <= 62; ++S) y[S] = S - 58;
    for (S = 67; S <= 68; ++S) y[S] = S - 58;
    for (S = 72; S <= 75; ++S) y[S] = S - 58;
    for (S = 67; S <= 68; ++S) y[S] = S - 57;
    for (S = 76; S <= 78; ++S) y[S] = S - 56;
    for (S = 79; S <= 81; ++S) y[S] = S - 34;
    var F = [];
    F[5] = F[63] = '"$"#,##0_);\\("$"#,##0\\)', F[6] = F[64] = '"$"#,##0_);[Red]\\("$"#,##0\\)', F[7] = F[65] = '"$"#,##0.00_);\\("$"#,##0.00\\)', F[8] = F[66] = '"$"#,##0.00_);[Red]\\("$"#,##0.00\\)', F[41] = '_(* #,##0_);_(* \\(#,##0\\);_(* "-"_);_(@_)', F[42] = '_("$"* #,##0_);_("$"* \\(#,##0\\);_("$"* "-"_);_(@_)', F[43] = '_(* #,##0.00_);_(* \\(#,##0.00\\);_(* "-"??_);_(@_)', F[44] = '_("$"* #,##0.00_);_("$"* \\(#,##0.00\\);_("$"* "-"??_);_(@_)';
    function k(I, H, U) {
      for (var gt = I < 0 ? -1 : 1, D = I * gt, mt = 0, W = 1, V = 0, ft = 1, rt = 0, St = 0, xt = Math.floor(D); rt < H && (xt = Math.floor(D), V = xt * W + mt, St = xt * rt + ft, !(D - xt < 5e-8)); )
        D = 1 / (D - xt), mt = W, W = V, ft = rt, rt = St;
      if (St > H && (rt > H ? (St = ft, V = mt) : (St = rt, V = W)), !U) return [0, gt * V, St];
      var Ct = Math.floor(gt * V / St);
      return [Ct, gt * V - Ct * St, St];
    }
    function M(I, H, U) {
      if (I > 2958465 || I < 0) return null;
      var gt = I | 0, D = Math.floor(86400 * (I - gt)), mt = 0, W = [], V = { D: gt, T: D, u: 86400 * (I - gt) - D, y: 0, m: 0, d: 0, H: 0, M: 0, S: 0, q: 0 };
      if (Math.abs(V.u) < 1e-6 && (V.u = 0), H && H.date1904 && (gt += 1462), V.u > 0.9999 && (V.u = 0, ++D == 86400 && (V.T = D = 0, ++gt, ++V.D)), gt === 60)
        W = U ? [1317, 10, 29] : [1900, 2, 29], mt = 3;
      else if (gt === 0)
        W = U ? [1317, 8, 29] : [1900, 1, 0], mt = 6;
      else {
        gt > 60 && --gt;
        var ft = new Date(1900, 0, 1);
        ft.setDate(ft.getDate() + gt - 1), W = [ft.getFullYear(), ft.getMonth() + 1, ft.getDate()], mt = ft.getDay(), gt < 60 && (mt = (mt + 6) % 7), U && (mt = Z(ft, W));
      }
      return V.y = W[0], V.m = W[1], V.d = W[2], V.S = D % 60, D = Math.floor(D / 60), V.M = D % 60, D = Math.floor(D / 60), V.H = D, V.q = mt, V;
    }
    o.parse_date_code = M;
    var C = new Date(1899, 11, 31, 0, 0, 0), R = C.getTime(), N = new Date(1900, 2, 1, 0, 0, 0);
    function T(I, H) {
      var U = I.getTime();
      return H ? U -= 1262304e5 : I >= N && (U += 864e5), (U - (R + (I.getTimezoneOffset() - C.getTimezoneOffset()) * 6e4)) / 864e5;
    }
    function q(I) {
      return I.toString(10);
    }
    o._general_int = q;
    var z = /* @__PURE__ */ function() {
      var H = /(?:\.0*|(\.\d*[1-9])0+)$/;
      function U(rt) {
        return rt.indexOf(".") == -1 ? rt : rt.replace(H, "$1");
      }
      var gt = /(?:\.0*|(\.\d*[1-9])0+)[Ee]/, D = /(E[+-])(\d)$/;
      function mt(rt) {
        return rt.indexOf("E") == -1 ? rt : rt.replace(gt, "$1E").replace(D, "$10$2");
      }
      function W(rt) {
        var St = rt < 0 ? 12 : 11, xt = U(rt.toFixed(12));
        return xt.length <= St || (xt = rt.toPrecision(10), xt.length <= St) ? xt : rt.toExponential(5);
      }
      function V(rt) {
        var St = U(rt.toFixed(11));
        return St.length > (rt < 0 ? 12 : 11) || St === "0" || St === "-0" ? rt.toPrecision(6) : St;
      }
      function ft(rt) {
        var St = Math.floor(Math.log(Math.abs(rt)) * Math.LOG10E), xt;
        return St >= -4 && St <= -1 ? xt = rt.toPrecision(10 + St) : Math.abs(St) <= 9 ? xt = W(rt) : St === 10 ? xt = rt.toFixed(10).substr(0, 12) : xt = V(rt), U(mt(xt.toUpperCase()));
      }
      return ft;
    }();
    o._general_num = z;
    function X(I, H) {
      switch (typeof I) {
        case "string":
          return I;
        case "boolean":
          return I ? "TRUE" : "FALSE";
        case "number":
          return (I | 0) === I ? I.toString(10) : z(I);
        case "undefined":
          return "";
        case "object":
          if (I == null) return "";
          if (I instanceof Date) return vt(14, T(I, H && H.date1904), H);
      }
      throw new Error("unsupported value in General format: " + I);
    }
    o._general = X;
    function Z(I, H) {
      H[0] -= 581;
      var U = I.getDay();
      return I < 60 && (U = (U + 6) % 7), U;
    }
    function ot(I, H, U, gt) {
      var D = "", mt = 0, W = 0, V = U.y, ft, rt = 0;
      switch (I) {
        case 98:
          V = U.y + 543;
        case 121:
          switch (H.length) {
            case 1:
            case 2:
              ft = V % 100, rt = 2;
              break;
            default:
              ft = V % 1e4, rt = 4;
              break;
          }
          break;
        case 109:
          switch (H.length) {
            case 1:
            case 2:
              ft = U.m, rt = H.length;
              break;
            case 3:
              return g[U.m - 1][1];
            case 5:
              return g[U.m - 1][0];
            default:
              return g[U.m - 1][2];
          }
          break;
        case 100:
          switch (H.length) {
            case 1:
            case 2:
              ft = U.d, rt = H.length;
              break;
            case 3:
              return p[U.q][0];
            default:
              return p[U.q][1];
          }
          break;
        case 104:
          switch (H.length) {
            case 1:
            case 2:
              ft = 1 + (U.H + 11) % 12, rt = H.length;
              break;
            default:
              throw "bad hour format: " + H;
          }
          break;
        case 72:
          switch (H.length) {
            case 1:
            case 2:
              ft = U.H, rt = H.length;
              break;
            default:
              throw "bad hour format: " + H;
          }
          break;
        case 77:
          switch (H.length) {
            case 1:
            case 2:
              ft = U.M, rt = H.length;
              break;
            default:
              throw "bad minute format: " + H;
          }
          break;
        case 115:
          if (H != "s" && H != "ss" && H != ".0" && H != ".00" && H != ".000") throw "bad second format: " + H;
          return U.u === 0 && (H == "s" || H == "ss") ? s(U.S, H.length) : (gt >= 2 ? W = gt === 3 ? 1e3 : 100 : W = gt === 1 ? 10 : 1, mt = Math.round(W * (U.S + U.u)), mt >= 60 * W && (mt = 0), H === "s" ? mt === 0 ? "0" : "" + mt / W : (D = s(mt, 2 + gt), H === "ss" ? D.substr(0, 2) : "." + D.substr(2, H.length - 1)));
        case 90:
          switch (H) {
            case "[h]":
            case "[hh]":
              ft = U.D * 24 + U.H;
              break;
            case "[m]":
            case "[mm]":
              ft = (U.D * 24 + U.H) * 60 + U.M;
              break;
            case "[s]":
            case "[ss]":
              ft = ((U.D * 24 + U.H) * 60 + U.M) * 60 + Math.round(U.S + U.u);
              break;
            default:
              throw "bad abstime format: " + H;
          }
          rt = H.length === 3 ? 1 : 2;
          break;
        case 101:
          ft = V, rt = 1;
          break;
      }
      var St = rt > 0 ? s(ft, rt) : "";
      return St;
    }
    function K(I) {
      var H = 3;
      if (I.length <= H) return I;
      for (var U = I.length % H, gt = I.substr(0, U); U != I.length; U += H) gt += (gt.length > 0 ? "," : "") + I.substr(U, H);
      return gt;
    }
    var J = /* @__PURE__ */ function() {
      var H = /%/g;
      function U(wt, A, j) {
        var ct = A.replace(H, ""), nt = A.length - ct.length;
        return J(wt, ct, j * Math.pow(10, 2 * nt)) + a("%", nt);
      }
      function gt(wt, A, j) {
        for (var ct = A.length - 1; A.charCodeAt(ct - 1) === 44; ) --ct;
        return J(wt, A.substr(0, ct), j / Math.pow(10, 3 * (A.length - ct)));
      }
      function D(wt, A) {
        var j, ct = wt.indexOf("E") - wt.indexOf(".") - 1;
        if (wt.match(/^#+0.0E\+0$/)) {
          if (A == 0) return "0.0E+0";
          if (A < 0) return "-" + D(wt, -A);
          var nt = wt.indexOf(".");
          nt === -1 && (nt = wt.indexOf("E"));
          var B = Math.floor(Math.log(A) * Math.LOG10E) % nt;
          if (B < 0 && (B += nt), j = (A / Math.pow(10, B)).toPrecision(ct + 1 + (nt + B) % nt), j.indexOf("e") === -1) {
            var it = Math.floor(Math.log(A) * Math.LOG10E);
            for (j.indexOf(".") === -1 ? j = j.charAt(0) + "." + j.substr(1) + "E+" + (it - j.length + B) : j += "E+" + (it - B); j.substr(0, 2) === "0."; )
              j = j.charAt(0) + j.substr(2, nt) + "." + j.substr(2 + nt), j = j.replace(/^0+([1-9])/, "$1").replace(/^0+\./, "0.");
            j = j.replace(/\+-/, "-");
          }
          j = j.replace(/^([+-]?)(\d*)\.(\d*)[Ee]/, function(_, pt, At, b) {
            return pt + At + b.substr(0, (nt + B) % nt) + "." + b.substr(B) + "E";
          });
        } else j = A.toExponential(ct);
        return wt.match(/E\+00$/) && j.match(/e[+-]\d$/) && (j = j.substr(0, j.length - 1) + "0" + j.charAt(j.length - 1)), wt.match(/E\-/) && j.match(/e\+/) && (j = j.replace(/e\+/, "e")), j.replace("e", "E");
      }
      var mt = /# (\?+)( ?)\/( ?)(\d+)/;
      function W(wt, A, j) {
        var ct = parseInt(wt[4], 10), nt = Math.round(A * ct), B = Math.floor(nt / ct), it = nt - B * ct, _ = ct;
        return j + (B === 0 ? "" : "" + B) + " " + (it === 0 ? a(" ", wt[1].length + 1 + wt[4].length) : c(it, wt[1].length) + wt[2] + "/" + wt[3] + s(_, wt[4].length));
      }
      function V(wt, A, j) {
        return j + (A === 0 ? "" : "" + A) + a(" ", wt[1].length + 2 + wt[4].length);
      }
      var ft = /^#*0*\.([0#]+)/, rt = /\).*[0#]/, St = /\(###\) ###\\?-####/;
      function xt(wt) {
        for (var A = "", j, ct = 0; ct != wt.length; ++ct) switch (j = wt.charCodeAt(ct)) {
          case 35:
            break;
          case 63:
            A += " ";
            break;
          case 48:
            A += "0";
            break;
          default:
            A += String.fromCharCode(j);
        }
        return A;
      }
      function Ct(wt, A) {
        var j = Math.pow(10, A);
        return "" + Math.round(wt * j) / j;
      }
      function Dt(wt, A) {
        var j = wt - Math.floor(wt), ct = Math.pow(10, A);
        return A < ("" + Math.round(j * ct)).length ? 0 : Math.round(j * ct);
      }
      function It(wt, A) {
        return A < ("" + Math.round((wt - Math.floor(wt)) * Math.pow(10, A))).length ? 1 : 0;
      }
      function Pt(wt) {
        return wt < 2147483647 && wt > -2147483648 ? "" + (wt >= 0 ? wt | 0 : wt - 1 | 0) : "" + Math.floor(wt);
      }
      function Lt(wt, A, j) {
        if (wt.charCodeAt(0) === 40 && !A.match(rt)) {
          var ct = A.replace(/\( */, "").replace(/ \)/, "").replace(/\)/, "");
          return j >= 0 ? Lt("n", ct, j) : "(" + Lt("n", ct, -j) + ")";
        }
        if (A.charCodeAt(A.length - 1) === 44) return gt(wt, A, j);
        if (A.indexOf("%") !== -1) return U(wt, A, j);
        if (A.indexOf("E") !== -1) return D(A, j);
        if (A.charCodeAt(0) === 36) return "$" + Lt(wt, A.substr(A.charAt(1) == " " ? 2 : 1), j);
        var nt, B, it, _, pt = Math.abs(j), At = j < 0 ? "-" : "";
        if (A.match(/^00+$/)) return At + h(pt, A.length);
        if (A.match(/^[#?]+$/))
          return nt = h(j, 0), nt === "0" && (nt = ""), nt.length > A.length ? nt : xt(A.substr(0, A.length - nt.length)) + nt;
        if (B = A.match(mt)) return W(B, pt, At);
        if (A.match(/^#+0+$/)) return At + h(pt, A.length - A.indexOf("0"));
        if (B = A.match(ft))
          return nt = Ct(j, B[1].length).replace(/^([^\.]+)$/, "$1." + xt(B[1])).replace(/\.$/, "." + xt(B[1])).replace(/\.(\d*)$/, function(G, at) {
            return "." + at + a("0", xt(B[1]).length - at.length);
          }), A.indexOf("0.") !== -1 ? nt : nt.replace(/^0\./, ".");
        if (A = A.replace(/^#+([0.])/, "$1"), B = A.match(/^(0*)\.(#*)$/))
          return At + Ct(pt, B[2].length).replace(/\.(\d*[1-9])0*$/, ".$1").replace(/^(-?\d*)$/, "$1.").replace(/^0\./, B[1].length ? "0." : ".");
        if (B = A.match(/^#{1,3},##0(\.?)$/)) return At + K(h(pt, 0));
        if (B = A.match(/^#,##0\.([#0]*0)$/))
          return j < 0 ? "-" + Lt(wt, A, -j) : K("" + (Math.floor(j) + It(j, B[1].length))) + "." + s(Dt(j, B[1].length), B[1].length);
        if (B = A.match(/^#,#*,#0/)) return Lt(wt, A.replace(/^#,#*,/, ""), j);
        if (B = A.match(/^([0#]+)(\\?-([0#]+))+$/))
          return nt = i(Lt(wt, A.replace(/[\\-]/g, ""), j)), it = 0, i(i(A.replace(/\\/g, "")).replace(/[0#]/g, function(G) {
            return it < nt.length ? nt.charAt(it++) : G === "0" ? "0" : "";
          }));
        if (A.match(St))
          return nt = Lt(wt, "##########", j), "(" + nt.substr(0, 3) + ") " + nt.substr(3, 3) + "-" + nt.substr(6);
        var b = "";
        if (B = A.match(/^([#0?]+)( ?)\/( ?)([#0?]+)/))
          return it = Math.min(B[4].length, 7), _ = k(pt, Math.pow(10, it) - 1, !1), nt = "" + At, b = J("n", B[1], _[1]), b.charAt(b.length - 1) == " " && (b = b.substr(0, b.length - 1) + "0"), nt += b + B[2] + "/" + B[3], b = l(_[2], it), b.length < B[4].length && (b = xt(B[4].substr(B[4].length - b.length)) + b), nt += b, nt;
        if (B = A.match(/^# ([#0?]+)( ?)\/( ?)([#0?]+)/))
          return it = Math.min(Math.max(B[1].length, B[4].length), 7), _ = k(pt, Math.pow(10, it) - 1, !0), At + (_[0] || (_[1] ? "" : "0")) + " " + (_[1] ? c(_[1], it) + B[2] + "/" + B[3] + l(_[2], it) : a(" ", 2 * it + 1 + B[2].length + B[3].length));
        if (B = A.match(/^[#0?]+$/))
          return nt = h(j, 0), A.length <= nt.length ? nt : xt(A.substr(0, A.length - nt.length)) + nt;
        if (B = A.match(/^([#0?]+)\.([#0]+)$/)) {
          nt = "" + j.toFixed(Math.min(B[2].length, 10)).replace(/([^0])0+$/, "$1"), it = nt.indexOf(".");
          var lt = A.indexOf(".") - it, ut = A.length - nt.length - lt;
          return xt(A.substr(0, lt) + nt + A.substr(A.length - ut));
        }
        if (B = A.match(/^00,000\.([#0]*0)$/))
          return it = Dt(j, B[1].length), j < 0 ? "-" + Lt(wt, A, -j) : K(Pt(j)).replace(/^\d,\d{3}$/, "0$&").replace(/^\d*$/, function(G) {
            return "00," + (G.length < 3 ? s(0, 3 - G.length) : "") + G;
          }) + "." + s(it, B[1].length);
        switch (A) {
          case "###,##0.00":
            return Lt(wt, "#,##0.00", j);
          case "###,###":
          case "##,###":
          case "#,###":
            var E = K(h(pt, 0));
            return E !== "0" ? At + E : "";
          case "###,###.00":
            return Lt(wt, "###,##0.00", j).replace(/^0\./, ".");
          case "#,###.00":
            return Lt(wt, "#,##0.00", j).replace(/^0\./, ".");
        }
        throw new Error("unsupported format |" + A + "|");
      }
      function Ht(wt, A, j) {
        for (var ct = A.length - 1; A.charCodeAt(ct - 1) === 44; ) --ct;
        return J(wt, A.substr(0, ct), j / Math.pow(10, 3 * (A.length - ct)));
      }
      function Wt(wt, A, j) {
        var ct = A.replace(H, ""), nt = A.length - ct.length;
        return J(wt, ct, j * Math.pow(10, 2 * nt)) + a("%", nt);
      }
      function $t(wt, A) {
        var j, ct = wt.indexOf("E") - wt.indexOf(".") - 1;
        if (wt.match(/^#+0.0E\+0$/)) {
          if (A == 0) return "0.0E+0";
          if (A < 0) return "-" + $t(wt, -A);
          var nt = wt.indexOf(".");
          nt === -1 && (nt = wt.indexOf("E"));
          var B = Math.floor(Math.log(A) * Math.LOG10E) % nt;
          if (B < 0 && (B += nt), j = (A / Math.pow(10, B)).toPrecision(ct + 1 + (nt + B) % nt), !j.match(/[Ee]/)) {
            var it = Math.floor(Math.log(A) * Math.LOG10E);
            j.indexOf(".") === -1 ? j = j.charAt(0) + "." + j.substr(1) + "E+" + (it - j.length + B) : j += "E+" + (it - B), j = j.replace(/\+-/, "-");
          }
          j = j.replace(/^([+-]?)(\d*)\.(\d*)[Ee]/, function(_, pt, At, b) {
            return pt + At + b.substr(0, (nt + B) % nt) + "." + b.substr(B) + "E";
          });
        } else j = A.toExponential(ct);
        return wt.match(/E\+00$/) && j.match(/e[+-]\d$/) && (j = j.substr(0, j.length - 1) + "0" + j.charAt(j.length - 1)), wt.match(/E\-/) && j.match(/e\+/) && (j = j.replace(/e\+/, "e")), j.replace("e", "E");
      }
      function Bt(wt, A, j) {
        if (wt.charCodeAt(0) === 40 && !A.match(rt)) {
          var ct = A.replace(/\( */, "").replace(/ \)/, "").replace(/\)/, "");
          return j >= 0 ? Bt("n", ct, j) : "(" + Bt("n", ct, -j) + ")";
        }
        if (A.charCodeAt(A.length - 1) === 44) return Ht(wt, A, j);
        if (A.indexOf("%") !== -1) return Wt(wt, A, j);
        if (A.indexOf("E") !== -1) return $t(A, j);
        if (A.charCodeAt(0) === 36) return "$" + Bt(wt, A.substr(A.charAt(1) == " " ? 2 : 1), j);
        var nt, B, it, _, pt = Math.abs(j), At = j < 0 ? "-" : "";
        if (A.match(/^00+$/)) return At + s(pt, A.length);
        if (A.match(/^[#?]+$/))
          return nt = "" + j, j === 0 && (nt = ""), nt.length > A.length ? nt : xt(A.substr(0, A.length - nt.length)) + nt;
        if (B = A.match(mt)) return V(B, pt, At);
        if (A.match(/^#+0+$/)) return At + s(pt, A.length - A.indexOf("0"));
        if (B = A.match(ft))
          return nt = ("" + j).replace(/^([^\.]+)$/, "$1." + xt(B[1])).replace(/\.$/, "." + xt(B[1])), nt = nt.replace(/\.(\d*)$/, function(G, at) {
            return "." + at + a("0", xt(B[1]).length - at.length);
          }), A.indexOf("0.") !== -1 ? nt : nt.replace(/^0\./, ".");
        if (A = A.replace(/^#+([0.])/, "$1"), B = A.match(/^(0*)\.(#*)$/))
          return At + ("" + pt).replace(/\.(\d*[1-9])0*$/, ".$1").replace(/^(-?\d*)$/, "$1.").replace(/^0\./, B[1].length ? "0." : ".");
        if (B = A.match(/^#{1,3},##0(\.?)$/)) return At + K("" + pt);
        if (B = A.match(/^#,##0\.([#0]*0)$/))
          return j < 0 ? "-" + Bt(wt, A, -j) : K("" + j) + "." + a("0", B[1].length);
        if (B = A.match(/^#,#*,#0/)) return Bt(wt, A.replace(/^#,#*,/, ""), j);
        if (B = A.match(/^([0#]+)(\\?-([0#]+))+$/))
          return nt = i(Bt(wt, A.replace(/[\\-]/g, ""), j)), it = 0, i(i(A.replace(/\\/g, "")).replace(/[0#]/g, function(G) {
            return it < nt.length ? nt.charAt(it++) : G === "0" ? "0" : "";
          }));
        if (A.match(St))
          return nt = Bt(wt, "##########", j), "(" + nt.substr(0, 3) + ") " + nt.substr(3, 3) + "-" + nt.substr(6);
        var b = "";
        if (B = A.match(/^([#0?]+)( ?)\/( ?)([#0?]+)/))
          return it = Math.min(B[4].length, 7), _ = k(pt, Math.pow(10, it) - 1, !1), nt = "" + At, b = J("n", B[1], _[1]), b.charAt(b.length - 1) == " " && (b = b.substr(0, b.length - 1) + "0"), nt += b + B[2] + "/" + B[3], b = l(_[2], it), b.length < B[4].length && (b = xt(B[4].substr(B[4].length - b.length)) + b), nt += b, nt;
        if (B = A.match(/^# ([#0?]+)( ?)\/( ?)([#0?]+)/))
          return it = Math.min(Math.max(B[1].length, B[4].length), 7), _ = k(pt, Math.pow(10, it) - 1, !0), At + (_[0] || (_[1] ? "" : "0")) + " " + (_[1] ? c(_[1], it) + B[2] + "/" + B[3] + l(_[2], it) : a(" ", 2 * it + 1 + B[2].length + B[3].length));
        if (B = A.match(/^[#0?]+$/))
          return nt = "" + j, A.length <= nt.length ? nt : xt(A.substr(0, A.length - nt.length)) + nt;
        if (B = A.match(/^([#0]+)\.([#0]+)$/)) {
          nt = "" + j.toFixed(Math.min(B[2].length, 10)).replace(/([^0])0+$/, "$1"), it = nt.indexOf(".");
          var lt = A.indexOf(".") - it, ut = A.length - nt.length - lt;
          return xt(A.substr(0, lt) + nt + A.substr(A.length - ut));
        }
        if (B = A.match(/^00,000\.([#0]*0)$/))
          return j < 0 ? "-" + Bt(wt, A, -j) : K("" + j).replace(/^\d,\d{3}$/, "0$&").replace(/^\d*$/, function(G) {
            return "00," + (G.length < 3 ? s(0, 3 - G.length) : "") + G;
          }) + "." + s(0, B[1].length);
        switch (A) {
          case "###,###":
          case "##,###":
          case "#,###":
            var E = K("" + pt);
            return E !== "0" ? At + E : "";
          default:
            if (A.match(/\.[0#?]*$/)) return Bt(wt, A.slice(0, A.lastIndexOf(".")), j) + xt(A.slice(A.lastIndexOf(".")));
        }
        throw new Error("unsupported format |" + A + "|");
      }
      return function(A, j, ct) {
        return (ct | 0) === ct ? Bt(A, j, ct) : Lt(A, j, ct);
      };
    }();
    function P(I) {
      for (var H = [], U = !1, gt = 0, D = 0; gt < I.length; ++gt) switch (
        /*cc=*/
        I.charCodeAt(gt)
      ) {
        case 34:
          U = !U;
          break;
        case 95:
        case 42:
        case 92:
          ++gt;
          break;
        case 59:
          H[H.length] = I.substr(D, gt - D), D = gt + 1;
      }
      if (H[H.length] = I.substr(D), U === !0) throw new Error("Format |" + I + "| unterminated string ");
      return H;
    }
    o._split = P;
    var Y = /\[[HhMmSs\u0E0A\u0E19\u0E17]*\]/;
    function O(I) {
      for (var H = 0, U = "", gt = ""; H < I.length; )
        switch (U = I.charAt(H)) {
          case "G":
            m(I, H) && (H += 6), H++;
            break;
          case '"':
            for (
              ;
              /*cc=*/
              I.charCodeAt(++H) !== 34 && H < I.length;
            )
              ;
            ++H;
            break;
          case "\\":
            H += 2;
            break;
          case "_":
            H += 2;
            break;
          case "@":
            ++H;
            break;
          case "B":
          case "b":
            if (I.charAt(H + 1) === "1" || I.charAt(H + 1) === "2") return !0;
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
            if (I.substr(H, 3).toUpperCase() === "A/P" || I.substr(H, 5).toUpperCase() === "AM/PM" || I.substr(H, 5).toUpperCase() === "上午/下午") return !0;
            ++H;
            break;
          case "[":
            for (gt = U; I.charAt(H++) !== "]" && H < I.length; ) gt += I.charAt(H);
            if (gt.match(Y)) return !0;
            break;
          case ".":
          case "0":
          case "#":
            for (; H < I.length && ("0#?.,E+-%".indexOf(U = I.charAt(++H)) > -1 || U == "\\" && I.charAt(H + 1) == "-" && "0#".indexOf(I.charAt(H + 2)) > -1); )
              ;
            break;
          case "?":
            for (; I.charAt(++H) === U; )
              ;
            break;
          case "*":
            ++H, (I.charAt(H) == " " || I.charAt(H) == "*") && ++H;
            break;
          case "(":
          case ")":
            ++H;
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
            for (; H < I.length && "0123456789".indexOf(I.charAt(++H)) > -1; )
              ;
            break;
          case " ":
            ++H;
            break;
          default:
            ++H;
            break;
        }
      return !1;
    }
    o.is_date = O;
    function Q(I, H, U, gt) {
      for (var D = [], mt = "", W = 0, V = "", ft = "t", rt, St, xt, Ct = "H"; W < I.length; )
        switch (V = I.charAt(W)) {
          case "G":
            if (!m(I, W)) throw new Error("unrecognized character " + V + " in " + I);
            D[D.length] = { t: "G", v: "General" }, W += 7;
            break;
          case '"':
            for (mt = ""; (xt = I.charCodeAt(++W)) !== 34 && W < I.length; ) mt += String.fromCharCode(xt);
            D[D.length] = { t: "t", v: mt }, ++W;
            break;
          case "\\":
            var Dt = I.charAt(++W), It = Dt === "(" || Dt === ")" ? Dt : "t";
            D[D.length] = { t: It, v: Dt }, ++W;
            break;
          case "_":
            D[D.length] = { t: "t", v: " " }, W += 2;
            break;
          case "@":
            D[D.length] = { t: "T", v: H }, ++W;
            break;
          case "B":
          case "b":
            if (I.charAt(W + 1) === "1" || I.charAt(W + 1) === "2") {
              if (rt == null && (rt = M(H, U, I.charAt(W + 1) === "2"), rt == null))
                return "";
              D[D.length] = { t: "X", v: I.substr(W, 2) }, ft = V, W += 2;
              break;
            }
          case "M":
          case "D":
          case "Y":
          case "H":
          case "S":
          case "E":
            V = V.toLowerCase();
          case "m":
          case "d":
          case "y":
          case "h":
          case "s":
          case "e":
          case "g":
            if (H < 0 || rt == null && (rt = M(H, U), rt == null))
              return "";
            for (mt = V; ++W < I.length && I.charAt(W).toLowerCase() === V; ) mt += V;
            V === "m" && ft.toLowerCase() === "h" && (V = "M"), V === "h" && (V = Ct), D[D.length] = { t: V, v: mt }, ft = V;
            break;
          case "A":
          case "a":
          case "上":
            var Pt = { t: V, v: V };
            if (rt == null && (rt = M(H, U)), I.substr(W, 3).toUpperCase() === "A/P" ? (rt != null && (Pt.v = rt.H >= 12 ? "P" : "A"), Pt.t = "T", Ct = "h", W += 3) : I.substr(W, 5).toUpperCase() === "AM/PM" ? (rt != null && (Pt.v = rt.H >= 12 ? "PM" : "AM"), Pt.t = "T", W += 5, Ct = "h") : I.substr(W, 5).toUpperCase() === "上午/下午" ? (rt != null && (Pt.v = rt.H >= 12 ? "下午" : "上午"), Pt.t = "T", W += 5, Ct = "h") : (Pt.t = "t", ++W), rt == null && Pt.t === "T") return "";
            D[D.length] = Pt, ft = V;
            break;
          case "[":
            for (mt = V; I.charAt(W++) !== "]" && W < I.length; ) mt += I.charAt(W);
            if (mt.slice(-1) !== "]") throw 'unterminated "[" block: |' + mt + "|";
            if (mt.match(Y)) {
              if (rt == null && (rt = M(H, U), rt == null))
                return "";
              D[D.length] = { t: "Z", v: mt.toLowerCase() }, ft = mt.charAt(1);
            } else mt.indexOf("$") > -1 && (mt = (mt.match(/\$([^-\[\]]*)/) || [])[1] || "$", O(I) || (D[D.length] = { t: "t", v: mt }));
            break;
          case ".":
            if (rt != null) {
              for (mt = V; ++W < I.length && (V = I.charAt(W)) === "0"; ) mt += V;
              D[D.length] = { t: "s", v: mt };
              break;
            }
          case "0":
          case "#":
            for (mt = V; ++W < I.length && "0#?.,E+-%".indexOf(V = I.charAt(W)) > -1; ) mt += V;
            D[D.length] = { t: "n", v: mt };
            break;
          case "?":
            for (mt = V; I.charAt(++W) === V; ) mt += V;
            D[D.length] = { t: V, v: mt }, ft = V;
            break;
          case "*":
            ++W, (I.charAt(W) == " " || I.charAt(W) == "*") && ++W;
            break;
          case "(":
          case ")":
            D[D.length] = { t: gt === 1 ? "t" : V, v: V }, ++W;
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
            for (mt = V; W < I.length && "0123456789".indexOf(I.charAt(++W)) > -1; ) mt += I.charAt(W);
            D[D.length] = { t: "D", v: mt };
            break;
          case " ":
            D[D.length] = { t: V, v: V }, ++W;
            break;
          case "$":
            D[D.length] = { t: "t", v: "$" }, ++W;
            break;
          default:
            if (",$-+/():!^&'~{}<>=€acfijklopqrtuvwxzP".indexOf(V) === -1) throw new Error("unrecognized character " + V + " in " + I);
            D[D.length] = { t: "t", v: V }, ++W;
            break;
        }
      var Lt = 0, Ht = 0, Wt;
      for (W = D.length - 1, ft = "t"; W >= 0; --W)
        switch (D[W].t) {
          case "h":
          case "H":
            D[W].t = Ct, ft = "h", Lt < 1 && (Lt = 1);
            break;
          case "s":
            (Wt = D[W].v.match(/\.0+$/)) && (Ht = Math.max(Ht, Wt[0].length - 1)), Lt < 3 && (Lt = 3);
          case "d":
          case "y":
          case "M":
          case "e":
            ft = D[W].t;
            break;
          case "m":
            ft === "s" && (D[W].t = "M", Lt < 2 && (Lt = 2));
            break;
          case "X":
            break;
          case "Z":
            Lt < 1 && D[W].v.match(/[Hh]/) && (Lt = 1), Lt < 2 && D[W].v.match(/[Mm]/) && (Lt = 2), Lt < 3 && D[W].v.match(/[Ss]/) && (Lt = 3);
        }
      switch (Lt) {
        case 0:
          break;
        case 1:
          rt.u >= 0.5 && (rt.u = 0, ++rt.S), rt.S >= 60 && (rt.S = 0, ++rt.M), rt.M >= 60 && (rt.M = 0, ++rt.H);
          break;
        case 2:
          rt.u >= 0.5 && (rt.u = 0, ++rt.S), rt.S >= 60 && (rt.S = 0, ++rt.M);
          break;
      }
      var $t = "", Bt;
      for (W = 0; W < D.length; ++W)
        switch (D[W].t) {
          case "t":
          case "T":
          case " ":
          case "D":
            break;
          case "X":
            D[W].v = "", D[W].t = ";";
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
            D[W].v = ot(D[W].t.charCodeAt(0), D[W].v, rt, Ht), D[W].t = "t";
            break;
          case "n":
          case "?":
            for (Bt = W + 1; D[Bt] != null && ((V = D[Bt].t) === "?" || V === "D" || (V === " " || V === "t") && D[Bt + 1] != null && (D[Bt + 1].t === "?" || D[Bt + 1].t === "t" && D[Bt + 1].v === "/") || D[W].t === "(" && (V === " " || V === "n" || V === ")") || V === "t" && (D[Bt].v === "/" || D[Bt].v === " " && D[Bt + 1] != null && D[Bt + 1].t == "?")); )
              D[W].v += D[Bt].v, D[Bt] = { v: "", t: ";" }, ++Bt;
            $t += D[W].v, W = Bt - 1;
            break;
          case "G":
            D[W].t = "t", D[W].v = X(H, U);
            break;
        }
      var wt = "", A, j;
      if ($t.length > 0) {
        $t.charCodeAt(0) == 40 ? (A = H < 0 && $t.charCodeAt(0) === 45 ? -H : H, j = J("n", $t, A)) : (A = H < 0 && gt > 1 ? -H : H, j = J("n", $t, A), A < 0 && D[0] && D[0].t == "t" && (j = j.substr(1), D[0].v = "-" + D[0].v)), Bt = j.length - 1;
        var ct = D.length;
        for (W = 0; W < D.length; ++W) if (D[W] != null && D[W].t != "t" && D[W].v.indexOf(".") > -1) {
          ct = W;
          break;
        }
        var nt = D.length;
        if (ct === D.length && j.indexOf("E") === -1) {
          for (W = D.length - 1; W >= 0; --W)
            D[W] == null || "n?".indexOf(D[W].t) === -1 || (Bt >= D[W].v.length - 1 ? (Bt -= D[W].v.length, D[W].v = j.substr(Bt + 1, D[W].v.length)) : Bt < 0 ? D[W].v = "" : (D[W].v = j.substr(0, Bt + 1), Bt = -1), D[W].t = "t", nt = W);
          Bt >= 0 && nt < D.length && (D[nt].v = j.substr(0, Bt + 1) + D[nt].v);
        } else if (ct !== D.length && j.indexOf("E") === -1) {
          for (Bt = j.indexOf(".") - 1, W = ct; W >= 0; --W)
            if (!(D[W] == null || "n?".indexOf(D[W].t) === -1)) {
              for (St = D[W].v.indexOf(".") > -1 && W === ct ? D[W].v.indexOf(".") - 1 : D[W].v.length - 1, wt = D[W].v.substr(St + 1); St >= 0; --St)
                Bt >= 0 && (D[W].v.charAt(St) === "0" || D[W].v.charAt(St) === "#") && (wt = j.charAt(Bt--) + wt);
              D[W].v = wt, D[W].t = "t", nt = W;
            }
          for (Bt >= 0 && nt < D.length && (D[nt].v = j.substr(0, Bt + 1) + D[nt].v), Bt = j.indexOf(".") + 1, W = ct; W < D.length; ++W)
            if (!(D[W] == null || "n?(".indexOf(D[W].t) === -1 && W !== ct)) {
              for (St = D[W].v.indexOf(".") > -1 && W === ct ? D[W].v.indexOf(".") + 1 : 0, wt = D[W].v.substr(0, St); St < D[W].v.length; ++St)
                Bt < j.length && (wt += j.charAt(Bt++));
              D[W].v = wt, D[W].t = "t", nt = W;
            }
        }
      }
      for (W = 0; W < D.length; ++W) D[W] != null && "n?".indexOf(D[W].t) > -1 && (A = gt > 1 && H < 0 && W > 0 && D[W - 1].v === "-" ? -H : H, D[W].v = J(D[W].t, D[W].v, A), D[W].t = "t");
      var B = "";
      for (W = 0; W !== D.length; ++W) D[W] != null && (B += D[W].v);
      return B;
    }
    o._eval = Q;
    var $ = /\[[=<>]/, ht = /\[(=|>[=]?|<[>=]?)(-?\d+(?:\.\d*)?)\]/;
    function st(I, H) {
      if (H == null) return !1;
      var U = parseFloat(H[2]);
      switch (H[1]) {
        case "=":
          if (I == U) return !0;
          break;
        case ">":
          if (I > U) return !0;
          break;
        case "<":
          if (I < U) return !0;
          break;
        case "<>":
          if (I != U) return !0;
          break;
        case ">=":
          if (I >= U) return !0;
          break;
        case "<=":
          if (I <= U) return !0;
          break;
      }
      return !1;
    }
    function yt(I, H) {
      var U = P(I), gt = U.length, D = U[gt - 1].indexOf("@");
      if (gt < 4 && D > -1 && --gt, U.length > 4) throw new Error("cannot find right format for |" + U.join("|") + "|");
      if (typeof H != "number") return [4, U.length === 4 || D > -1 ? U[U.length - 1] : "@"];
      switch (U.length) {
        case 1:
          U = D > -1 ? ["General", "General", "General", U[0]] : [U[0], U[0], U[0], "@"];
          break;
        case 2:
          U = D > -1 ? [U[0], U[0], U[0], U[1]] : [U[0], U[1], U[0], "@"];
          break;
        case 3:
          U = D > -1 ? [U[0], U[1], U[0], U[2]] : [U[0], U[1], U[2], "@"];
          break;
      }
      var mt = H > 0 ? U[0] : H < 0 ? U[1] : U[2];
      if (U[0].indexOf("[") === -1 && U[1].indexOf("[") === -1) return [gt, mt];
      if (U[0].match($) != null || U[1].match($) != null) {
        var W = U[0].match(ht), V = U[1].match(ht);
        return st(H, W) ? [gt, U[0]] : st(H, V) ? [gt, U[1]] : [gt, U[W != null && V != null ? 2 : 1]];
      }
      return [gt, mt];
    }
    function vt(I, H, U) {
      U == null && (U = {});
      var gt = "";
      switch (typeof I) {
        case "string":
          I == "m/d/yy" && U.dateNF ? gt = U.dateNF : gt = I;
          break;
        case "number":
          I == 14 && U.dateNF ? gt = U.dateNF : gt = (U.table != null ? U.table : x)[I], gt == null && (gt = U.table && U.table[y[I]] || x[y[I]]), gt == null && (gt = F[I] || "General");
          break;
      }
      if (m(gt, 0)) return X(H, U);
      H instanceof Date && (H = T(H, U.date1904));
      var D = yt(gt, H);
      if (m(D[1])) return X(H, U);
      if (H === !0) H = "TRUE";
      else if (H === !1) H = "FALSE";
      else if (H === "" || H == null) return "";
      return Q(D[1], H, U, D[0]);
    }
    function kt(I, H) {
      if (typeof H != "number") {
        H = +H || -1;
        for (var U = 0; U < 392; ++U) {
          if (x[U] == null) {
            H < 0 && (H = U);
            continue;
          }
          if (x[U] == I) {
            H = U;
            break;
          }
        }
        H < 0 && (H = 391);
      }
      return x[H] = I, H;
    }
    o.load = kt, o._table = x, o.get_table = function() {
      return x;
    }, o.load_table = function(H) {
      for (var U = 0; U != 392; ++U)
        H[U] !== void 0 && kt(H[U], U);
    }, o.init_table = v, o.format = vt;
  };
  r(e), typeof DO_NOT_EXPORT_SSF > "u" && (t.exports = e);
})(ql);
var s0 = ql.exports;
const no = /* @__PURE__ */ gl(s0), Is = 864e5, c0 = Date.UTC(1899, 11, 31), l0 = Date.UTC(1904, 0, 1), d0 = Date.UTC(1900, 2, 1), wi = 2958465, u0 = 1462;
function Si(t, e) {
  return t >= 0 && t < wi - (e ? u0 : 0) + 1;
}
function fa(t, e) {
  const r = { date1904: e.date1904 };
  if (e.formatCode && e.formatCode.length <= 255)
    try {
      return no.format(e.formatCode, t, r);
    } catch {
    }
  return no.format("m/d/yyyy", t, r);
}
function Gl(t, e) {
  return e ? (t - l0) / Is : (t - c0) / Is + +(t >= d0);
}
function Xn(t, e, r, n) {
  if (r === 0) return t;
  if (e === "days") return t + r;
  const { y: o, m: i, d: a } = no.parse_date_code(t, { date1904: n }), s = new Date(Date.UTC(o, i - 1 + r * (e === "years" ? 12 : 1), 1)), c = s.getUTCFullYear(), l = s.getUTCMonth(), d = !n && c === 1900 && l === 1, u = d ? 29 : new Date(Date.UTC(c, l + 1, 0)).getUTCDate(), f = Math.min(Math.max(1, a), u);
  return d && f === 29 ? 60 : Gl(Date.UTC(c, l, f), n);
}
function f0(t, e, r) {
  if (e === "days") return Math.floor(t);
  const { y: n, m: o } = no.parse_date_code(Math.floor(t), { date1904: r });
  return Gl(Date.UTC(n, e === "years" ? 0 : o - 1, 1), r);
}
function js(t, e, r, n, o) {
  const i = r === "years" ? 365 : r === "months" ? 28 : 1, a = Math.max(1, Math.ceil((e - t) / (i * n * 100))), s = [];
  for (let c = 0; c <= 100; c++) {
    const l = Xn(t, r, c * a * n, o);
    if (!(l <= e)) break;
    s.push(l);
  }
  return s;
}
function $s(t) {
  const { date1904: e } = t, r = t.baseTimeUnit ?? "days", n = (M) => Math.max(0, f0(M, r, e)), o = t.serials.map((M) => M == null ? null : n(M)), i = o.flatMap((M, C) => M == null ? [] : [C]).sort((M, C) => t.serials[M] - t.serials[C]), a = o[i[0]], s = o[i[i.length - 1]];
  if (a == null || s == null) return;
  const c = t.min !== void 0 && Si(t.min, e) ? n(t.min) : void 0, l = t.max !== void 0 && Si(t.max, e) ? n(t.max) : void 0, d = Math.min(l ?? 1 / 0, c ?? a), u = Math.max(d, l ?? s), f = Xn(d, r, -1, e), h = Xn(u, r, 1, e), m = (M) => d === u ? c !== void 0 && l === void 0 ? { min: d, max: h } : l !== void 0 && c === void 0 ? { min: f, max: u } : { min: (d + f) / 2, max: (u + h) / 2 } : {
    min: M && c === void 0 ? (d + f) / 2 : d,
    max: M && l === void 0 ? (u + h) / 2 : u
  }, p = (M) => Xn(M, r, 1, e) - M, g = t.majorTimeUnit ?? r, v = g === "years" ? 365 : g === "months" ? 30 : 1, x = Math.max(1, Math.ceil((u - d) / (5 * v))), y = Math.max(1, Math.min(wi, Math.floor(t.majorUnit ?? x))), S = js(d, u, g, y, e), F = Math.max(1, Math.min(wi, Math.floor(t.minorUnit ?? 1))), k = t.showMinorGridlines || t.minorTickMark && t.minorTickMark !== "none" ? js(d, u, t.minorTimeUnit ?? r, F, e).filter((M) => !S.includes(M)) : [];
  return { axis: t, serials: o, indices: i, domain: m, bandwidth: p, majorTicks: S, minorTicks: k };
}
const ni = /([^<]+)|<!--[\s\S]*?-->|<!\[CDATA\[([\s\S]*?)\]\]>|<\?xml\s+([^?]*)\?>|<\/([^\s/>]+)\s*>|<([^\s/>!?]+)((?:\s+[^\s=/>]+\s*=\s*(?:"[^"]*"|'[^']*'))*)\s*(\/?)>/gy, Ds = /([^\s=/>]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g, h0 = /&(amp|lt|gt|quot|apos|#38|#x26|#60|#x3C|#62|#x3E|#34|#x22|#39|#x27);/g, p0 = /&(amp|lt|gt|quot|apos|#x[0-9a-fA-F]+|#\d+);/g, oi = {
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
function m0(t, e = !1) {
  if (!t.startsWith("<")) return null;
  const r = t.replace(/\r\n?/g, `
`), n = { tag: "", children: [], text: "" }, o = [n];
  ni.lastIndex = 0;
  let i = 0;
  try {
    for (; i < r.length; ) {
      const a = ni.exec(r);
      if (!a || a.index !== i) return null;
      i = ni.lastIndex;
      const s = o[o.length - 1];
      if (a[1] !== void 0)
        o.length > 1 && (s.text += a[1]);
      else if (a[2] !== void 0)
        Nn(s, e), s.children.push({ "#text": a[2] });
      else if (a[3] !== void 0) {
        Nn(s, e);
        const c = { "?xml": [{ "#text": "" }] };
        c[":@"] = Os(a[3], e), s.children.push(c);
      } else if (a[4] !== void 0) {
        if (o.length === 1 || s.tag !== a[4]) return null;
        Nn(s, e), o.pop();
      } else if (a[5] !== void 0) {
        const c = a[5];
        if (c === ":@" || c === "#text" || c in Object.prototype || c === "prototype") return null;
        Nn(s, e);
        const l = [], d = {};
        if (Vl(d, c, l), a[6].trim() && (d[":@"] = Os(a[6], e)), s.children.push(d), !a[7]) {
          if (o.length > 101) return null;
          o.push({ tag: c, children: l, text: "" });
        }
      }
    }
    return o.length === 1 ? n.children : null;
  } catch {
    return null;
  }
}
function Nn(t, e) {
  t.text && (t.children.push({ "#text": Yl(t.text, e) }), t.text = "");
}
function Os(t, e) {
  const r = {};
  Ds.lastIndex = 0;
  let n;
  for (; n = Ds.exec(t); ) {
    if (n[1] in Object.prototype || n[1] === "prototype") throw new Error("Reserved XML attribute");
    Vl(r, n[1], Yl(n[2] ?? n[3], e));
  }
  return r;
}
function Yl(t, e) {
  return t.includes("&") ? e ? t.replace(p0, (r, n) => {
    if (oi[n]) return oi[n];
    const o = n[1] === "x", i = Number.parseInt(n.slice(o ? 2 : 1), o ? 16 : 10);
    return i === 9 || i === 10 || i === 13 || i >= 32 && i <= 55295 || i >= 57344 && i <= 65533 || i >= 65536 && i <= 1114111 ? String.fromCodePoint(i) : r;
  }) : t.replace(h0, (r, n) => oi[n]) : t;
}
function Vl(t, e, r) {
  e === "__proto__" ? Object.defineProperty(t, e, { value: r, enumerable: !0, writable: !0, configurable: !0 }) : t[e] = r;
}
let g0, y0;
function ha(t, e = /* @__PURE__ */ new Map()) {
  const r = Object.keys(t).find((s) => s !== ":@" && !s.startsWith("?") && Array.isArray(t[s]));
  if (!r) return;
  const n = t[":@"] ?? {};
  let o = e;
  const i = Object.entries(n).filter(([s, c]) => (s === "xmlns" || s.startsWith("xmlns:")) && typeof c == "string");
  if (i.length) {
    const s = new Map(e);
    for (const [c, l] of i) s.set(c.slice(6), l);
    o = s;
  }
  const a = r.indexOf(":");
  return {
    name: r.slice(a + 1),
    namespace: o.get(a < 0 ? "" : r.slice(0, a)),
    attributes: n,
    bindings: o,
    entries: t[r]
  };
}
function $e(t) {
  return t.entries.flatMap((e) => {
    const r = ha(e, t.bindings);
    return r ? [r] : [];
  });
}
function qt(t, e, r = [t.namespace]) {
  return $e(t).filter((n) => n.name === e && r.includes(n.namespace));
}
function Jl(t) {
  return t?.map((e) => ha(e)).find((e) => e?.name === "sld" && (e.namespace === "http://schemas.openxmlformats.org/presentationml/2006/main" || e.namespace === "http://purl.oclc.org/ooxml/presentationml/main"));
}
const x0 = /* @__PURE__ */ new WeakMap(), v0 = /* @__PURE__ */ new WeakMap(), zs = /* @__PURE__ */ new WeakMap();
function pa(t, e = !1) {
  const r = e ? v0 : x0;
  let n = r.get(t);
  return n || (n = t.async("text").then((o) => {
    const i = m0(o, e);
    if (i) return i;
    const a = () => import("./fxp-DyyLVfqt.js").then((c) => c.f).then(({ XMLParser: c }) => new c({
      preserveOrder: !0,
      ignoreAttributes: !1,
      attributeNamePrefix: "",
      parseTagValue: !1,
      trimValues: !1,
      parseAttributeValue: !1,
      // The runtime accepts a name map. An empty map enables numeric references only.
      htmlEntities: e ? {} : !1
    }));
    return (e ? y0 ??= a() : g0 ??= a()).then((c) => c.parse(o));
  }), r.set(t, n)), n;
}
function Zl(t) {
  let e = zs.get(t);
  return e || (e = pa(t).then(Kl), zs.set(t, e)), e;
}
async function Xr(t, e) {
  const r = t.xml(e);
  return r ? Zl(r) : null;
}
async function oo(t, e, r = !1) {
  const n = t.xml(e);
  return n ? pa(n, r) : null;
}
async function Wr(t, e) {
  const r = t.xml(e);
  return r ? { xml: await Zl(r), ordered: await pa(r) } : { xml: null, ordered: null };
}
function Kl(t) {
  const e = {};
  let r;
  for (const n of t) {
    let o;
    for (const c in n)
      if (c !== ":@" && Object.prototype.hasOwnProperty.call(n, c)) {
        o = c;
        break;
      }
    if (!o) continue;
    if (o === "#text") {
      r = r === void 0 ? n[o] : String(r) + String(n[o]);
      continue;
    }
    if (!Array.isArray(n[o])) continue;
    const i = Kl(n[o]), a = n[":@"];
    let s = i;
    if (a)
      for (const c in a)
        Object.prototype.hasOwnProperty.call(a, c) && ii(i, c, a[c]);
    else {
      let c = 0;
      for (const l in i)
        if (Object.prototype.hasOwnProperty.call(i, l) && ++c === 2) break;
      c === 0 ? s = "" : c === 1 && i["#text"] !== void 0 && (s = i["#text"]);
    }
    if (Object.prototype.hasOwnProperty.call(e, o) && e[o] !== void 0) {
      const c = e[o];
      Array.isArray(c) ? c.push(s) : ii(e, o, [c, s]);
    } else ii(e, o, s);
  }
  return r !== void 0 && (typeof r != "string" || r.length) && (e["#text"] = r), e;
}
function ii(t, e, r) {
  e === "__proto__" ? Object.defineProperty(t, e, { value: r, enumerable: !0, writable: !0, configurable: !0 }) : t[e] = r;
}
const Ql = "http://schemas.openxmlformats.org/officeDocument/2006/relationships", td = "http://purl.oclc.org/ooxml/officeDocument/relationships", b0 = "http://schemas.microsoft.com/office/2018/10/relationships", io = "http://schemas.microsoft.com/office/powerpoint/2018/8/main", w0 = "http://schemas.microsoft.com/office/powerpoint/2022/03/main", ed = "http://schemas.microsoft.com/office/powerpoint/2022/08/main", Fi = [
  "http://schemas.openxmlformats.org/presentationml/2006/main",
  "http://purl.oclc.org/ooxml/presentationml/main"
], Hs = [
  "http://schemas.openxmlformats.org/drawingml/2006/main",
  "http://purl.oclc.org/ooxml/drawingml/main"
], S0 = "http://schemas.microsoft.com/office/powerpoint/2012/main", ao = "http://schemas.microsoft.com/office/drawing/2013/main/command", rd = "http://schemas.microsoft.com/office/powerpoint/2013/main/command", F0 = /* @__PURE__ */ new Set(["spMk", "grpSpMk", "picMk", "cxnSpMk", "graphicFrameMk", "inkMk"]);
function A0(t, e, r) {
  const n = /* @__PURE__ */ new Map(), o = (i, a) => {
    let s = n.get(i);
    if (!s) {
      const c = i === "modern" ? "authors" : "commentAuthors", l = e.find((d) => Us(d.type, c) === i);
      s = l ? oo(t, l.target, i === "modern").then((d) => {
        const u = Ai(d, i, "authorLst", "cmAuthorLst");
        if (!u) throw new Error("Invalid comment author part");
        const f = /* @__PURE__ */ new Map();
        for (const h of qt(u, i === "modern" ? "author" : "cmAuthor")) {
          const m = te(h.attributes.id), p = i === "legacy" ? je(m) : m;
          p && f.set(p.toLowerCase(), {
            id: p,
            name: te(h.attributes.name),
            initials: te(h.attributes.initials)
          });
        }
        return f;
      }).catch((d) => (Xs(r, d), a.push(`Unable to read ${i} PowerPoint comment authors.`), /* @__PURE__ */ new Map())) : Promise.resolve(/* @__PURE__ */ new Map()), n.set(i, s);
    }
    return s;
  };
  return async (i, a, s, c) => {
    const l = i.flatMap((h) => {
      const m = Us(h.type, "comments");
      return m ? [{ ...h, format: m }] : [];
    });
    if (l.length === 0) return [];
    const d = k0(a), u = /* @__PURE__ */ new Set();
    return (await Promise.all(l.map(async ({ id: h, target: m, format: p }) => {
      if (p === "modern" && d.size && !d.has(h) || u.has(m)) return [];
      u.add(m);
      try {
        const g = Ai(await oo(t, m, p === "modern"), p, "cmLst", "cmLst");
        if (!g) throw new Error("Invalid comment part");
        const v = qt(g, "cm");
        if (!v.length) return [];
        const x = await o(p, c);
        return p === "modern" ? T0(v, x, m) : N0(v, x, m);
      } catch (g) {
        return Xs(r, g), c.push(`Unable to read ${p} PowerPoint comments for ${s}.`), [];
      }
    }))).flat();
  };
}
function Us(t, e) {
  if (e !== "commentAuthors" && t === `${b0}/${e}`) return "modern";
  if (e !== "authors" && [Ql, td].some((r) => t === `${r}/${e}`)) return "legacy";
}
function Xs(t, e) {
  if (Jt(t), e instanceof Error && e.name === "AbortError") throw e;
}
function Ai(t, e, r, n) {
  for (const o of t ?? []) {
    const i = ha(o);
    if (e === "modern" ? i?.name === r && i.namespace === io : i?.name === n && Fi.some((a) => a === i.namespace)) return i;
  }
}
function k0(t) {
  const e = /* @__PURE__ */ new Set(), r = Ai(t, "legacy", "sld", "sld");
  if (!r) return e;
  const n = qt(r, "extLst");
  for (; n.length; ) {
    const o = n.pop();
    if (o.namespace === io && o.name === "commentRel")
      for (const [i, a] of Object.entries(o.attributes)) {
        const s = i.indexOf(":"), c = o.bindings.get(i.slice(0, s)), l = te(a);
        s >= 0 && i.slice(s + 1) === "id" && l && (c === Ql || c === td) && e.add(l);
      }
    else
      for (const i of $e(o)) n.push(i);
  }
  return e;
}
function nd(t) {
  return t.entries.map((e) => typeof e["#text"] == "string" ? e["#text"] : "").join("");
}
function _0(t) {
  const e = qt(t, "txBody")[0];
  return e ? qt(e, "p", Hs).map((r) => $e(r).map((n) => Hs.some((o) => o === n.namespace) ? n.name === "br" ? `
` : n.name === "r" || n.name === "fld" ? qt(n, "t").map(nd).join("") : "" : "").join("")).join(`
`) : "";
}
function te(t) {
  return typeof t == "string" && t.trim() || void 0;
}
function je(t) {
  const e = te(t);
  return e && /^\+?\d+$/.test(e) && Number(e) <= 4294967295 ? String(Number(e)) : void 0;
}
function Ur(t, e) {
  return t ? e.get(t.toLowerCase()) ?? { id: t } : void 0;
}
function rr(t, e) {
  const r = te(t);
  if (!r || !/^\d{4,}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?(?:Z|[+-]\d\d:\d\d)?$/.test(r)) return;
  const n = /(?:Z|[+-]\d\d:\d\d)$/.test(r), o = Date.parse(n ? r : r + "Z");
  if (!Number.isFinite(o)) return;
  const i = Number(te(e));
  return !n && Number.isInteger(i) && Math.abs(i) <= 1440 ? new Date(o + i * 6e4).toISOString() : r;
}
function od(t, e) {
  const r = qt(t, "pos")[0]?.attributes, n = Number(te(r?.x)), o = Number(te(r?.y));
  if (!(!Number.isFinite(n) || !Number.isFinite(o)))
    return e === "legacy" ? { x: n / 6, y: o / 6 } : { x: jt(n), y: jt(o) };
}
function id(t) {
  const e = te(t);
  if (e === void 0) return;
  const r = Number(e.replace(/%$/, "")) / (e.endsWith("%") ? 1 : 1e3);
  return r >= 0 && r <= 100 ? r : void 0;
}
function M0(t, e) {
  const r = /* @__PURE__ */ new Map();
  for (const n of t)
    if (!(n.name !== "reactions" || n.namespace !== w0))
      for (const o of qt(n, "rxn")) {
        const i = te(o.attributes.type);
        if (i)
          for (const a of qt(o, "instance")) {
            const s = Ur(te(a.attributes.authorId), e);
            if (!s) continue;
            let c = r.get(i);
            c || r.set(i, c = { type: i, instances: [] }), c.instances.push({ author: s, created: rr(a.attributes.time) });
          }
      }
  return [...r.values()];
}
function C0(t, e) {
  const r = te(t.attributes.id);
  if (!r) return;
  const n = $e(t).filter((l) => l.namespace === ed), o = n.find((l) => l.name === "atrbtn"), i = n.find((l) => l.name === "anchr"), a = {
    id: r,
    created: rr(t.attributes.time),
    author: Ur(te(o?.attributes.authorId), e),
    commentId: i && te(qt(i, "comment")[0]?.attributes.id)
  }, s = n.find((l) => !["atrbtn", "anchr", "extLst"].includes(l.name)), c = s?.attributes ?? {};
  switch (s?.name) {
    case "add":
      return { ...a, kind: "created" };
    case "asgn":
      return { ...a, kind: "assigned", assignee: Ur(te(c.authorId), e) };
    case "title":
      return { ...a, kind: "title", title: typeof c.val == "string" ? c.val : void 0 };
    case "date":
      return { ...a, kind: "schedule", startDate: rr(c.stDt), dueDate: rr(c.endDt) };
    case "pcntCmplt":
      return { ...a, kind: "progress", complete: id(c.val) };
    case "unasgnAll":
      return { ...a, kind: "unassigned" };
    case "undo":
      return { ...a, kind: "undo", eventId: te(c.id) };
    default:
      return { ...a, kind: "unknown" };
  }
}
function E0(t, e, r) {
  const n = te(t.title), o = te(t.assignedTo)?.split(/\s+/).map((l) => Ur(l, r)), i = rr(t.startDate), a = rr(t.dueDate), s = id(t.complete), c = [];
  for (const l of e)
    if (!(l.name !== "taskDetails" || l.namespace !== ed))
      for (const d of qt(l, "history"))
        for (const u of qt(d, "event")) {
          const f = C0(u, r);
          f && c.push(f);
        }
  if (n || o || i || a || s !== void 0 || c.length)
    return { title: n, assignedTo: o, startDate: i, dueDate: a, complete: s, ...c.length ? { history: c } : {} };
}
function T0(t, e, r) {
  const n = (i, a) => {
    const s = i.attributes, c = s.status === "closed" || s.status === "resolved" ? s.status : "active", l = qt(i, "extLst", [io, ...Fi]).flatMap((f) => qt(f, "ext", Fi)).flatMap($e), d = M0(l, e), u = E0(s, l, e);
    return {
      id: te(s.id) ?? a,
      text: _0(i),
      status: c,
      author: Ur(te(s.authorId), e),
      created: rr(s.created),
      ...d.length ? { reactions: d } : {},
      ...u ? { task: u } : {}
    };
  }, o = (i) => i.text.trim() || i.reactions?.length || i.task;
  return t.flatMap((i, a) => {
    const s = n(i, `${r}#${a}`), c = $e(i), l = c.find((g) => g.name === "replyLst" && g.namespace === io), d = l ? qt(l, "reply").map((g, v) => ({
      ...n(g, `${s.id}#${v}`),
      replyTo: s.id
    })).filter(o) : [];
    if (!o(s) && !d.length) return [];
    const u = od(i, "modern"), f = (g, v) => c.filter((x) => x.name === g && x.namespace === v), h = [...f("txMkLst", ao), ...f("deMkLst", ao), ...f("sldMkLst", rd)], [m, ...p] = h.map(L0);
    return [{
      ...s,
      anchor: { ...m ?? { kind: "unknown" }, position: u },
      ...p.length ? { additionalAnchors: p } : {},
      ...d.length ? { replies: d } : {}
    }];
  });
}
function L0(t) {
  const e = { kind: t.name === "txMkLst" ? "text" : t.name === "deMkLst" ? "shape" : "slide" }, r = $e(t);
  for (const [l, d] of [["slide", "sldMk"], ["master", "sldMasterMk"], ["layout", "sldLayoutMk"]]) {
    const u = r.find((f) => f.name === d && f.namespace === rd)?.attributes;
    u && (e[l] = { id: je(u.sldId), creationId: je(u.cId) });
  }
  const n = r.filter((l) => l.namespace === ao && F0.has(l.name)).at(-1), o = je(n?.attributes.id), i = te(n?.attributes.creationId)?.toLowerCase();
  (o || i) && (e.drawing = { id: o, creationId: i });
  const a = e.kind === "text" ? r.find((l) => l.name === "txMk" && l.namespace === ao) : void 0, s = je(a?.attributes.cp), c = a?.attributes.len === void 0 ? "0" : je(a.attributes.len);
  if (a && s !== void 0 && c !== void 0) {
    const l = qt(a, "context")[0]?.attributes, d = je(l?.len), u = je(l?.hash);
    e.textRange = {
      offset: Number(s),
      length: Number(c),
      ...d && d !== "0" ? { contextLength: Number(d) } : {},
      ...u !== void 0 ? { contextHash: Number(u) } : {}
    };
  }
  return e;
}
function Ws(t) {
  const e = je(t?.authorId), r = je(t?.idx);
  return e !== void 0 && r !== void 0 ? `${e}:${r}` : void 0;
}
function N0(t, e, r) {
  const n = t.flatMap((c, l) => {
    const d = qt(c, "text").map(nd).join("");
    if (!d.trim()) return [];
    const u = qt(c, "extLst")[0], f = u && qt(u, "ext").flatMap((m) => qt(m, "threadingInfo", [S0]))[0], h = f && qt(f, "parentCm")[0];
    return [{
      id: Ws(c.attributes) ?? `${r}#${l}`,
      text: d,
      author: Ur(je(c.attributes.authorId), e),
      created: rr(c.attributes.dt, f?.attributes.timeZoneBias),
      replyTo: Ws(h?.attributes),
      anchor: { kind: "slide", position: od(c, "legacy") }
    }];
  }), o = new Map(n.map((c) => [c.id, c])), i = /* @__PURE__ */ new Map(), a = (c) => {
    const l = /* @__PURE__ */ new Set();
    let d = c;
    for (; !i.has(d); ) {
      if (l.has(d)) {
        i.set(d, null);
        break;
      }
      const f = d.replyTo && o.get(d.replyTo);
      if (!f) {
        i.set(d, d);
        break;
      }
      l.add(d), d = f;
    }
    const u = i.get(d) ?? null;
    for (const f of l) i.set(f, u);
    return u ?? c;
  }, s = [];
  for (const c of n) {
    const l = a(c);
    if (l === c) s.push(c);
    else {
      const { anchor: d, ...u } = c;
      (l.replies ??= []).push(u);
    }
  }
  return s;
}
const R0 = "http://schemas.openxmlformats.org/markup-compatibility/2006", ma = "http://schemas.microsoft.com/office/powerpoint/", B0 = ma + "2010/main", P0 = { h: 36e5, min: 6e4, s: 1e3, ms: 1, µs: 1e-3, ns: 1e-6 };
function I0(t) {
  const e = Jl(t);
  if (!e) return;
  const r = qt(e, "transition")[0];
  if (r) return Rn(r);
  for (const n of qt(e, "AlternateContent", [R0])) {
    const o = qt(n, "Choice").find((l) => {
      const d = l.attributes.Requires;
      return typeof d == "string" && d.trim().split(/\s+/).every((u) => l.bindings.get(u)?.startsWith(ma));
    }), i = qt(n, "Fallback")[0], a = (l) => l && qt(l, "transition", [e.namespace])[0], s = a(o), c = a(i);
    if (s) return { ...Rn(s), ...c ? { fallback: Rn(c) } : {} };
    if (c) return Rn(c);
  }
}
function Rn(t) {
  const e = $e(t).find((d) => d.name !== "sndAc" && d.name !== "extLst" && (d.namespace === t.namespace || d.namespace?.startsWith(ma))), { advClick: r, advTm: n, spd: o } = t.attributes, i = Object.entries(t.attributes).find(([d]) => d.endsWith(":dur") && t.bindings.get(d.slice(0, -4)) === B0)?.[1], a = typeof i == "string" && /^(\d+(?:\.\d+)?)(h|min|s|ms|µs|ns)?$/.exec(i.trim()), s = a ? Number(a[1]) * P0[a[2] ?? "ms"] : void 0, c = typeof n == "string" && /^\+?\d+$/.test(n.trim()) ? Number(n) : void 0, l = e?.attributes.thruBlk;
  return {
    effect: e?.name,
    direction: typeof e?.attributes.dir == "string" ? e.attributes.dir : void 0,
    speed: o === "fast" || o === "med" || o === "slow" ? o : void 0,
    durationMs: Number.isFinite(s) ? s : void 0,
    throughBlack: typeof l == "string" ? l === "1" || l === "true" : void 0,
    advanceOnClick: r !== "0" && r !== "false",
    advanceAfterMs: c !== void 0 && c <= 4294967295 ? c : void 0
  };
}
const ve = (t, e) => qt(t, e)[0], wr = (t, e) => {
  const r = ve(t, e);
  return r ? $e(r).filter((n) => n.namespace === t.namespace) : [];
}, Sr = (t) => typeof t == "string" && /^\d+$/.test(t) && Number.isSafeInteger(Number(t)) ? Number(t) : void 0, j0 = ["http://schemas.openxmlformats.org/drawingml/2006/main", "http://purl.oclc.org/ooxml/drawingml/main"];
function $0(t, e) {
  const r = Jl(t), n = r && ve(r, "timing"), o = n && ad(wr(n, "tnLst"));
  if (!o) return [];
  const i = /* @__PURE__ */ new Map();
  return e.forEach((a, s) => {
    const c = a.sourceDrawing?.id, l = a.kind === "shape" || a.kind === "text" ? a.textFrame?.paragraphs.length : void 0;
    for (const d of /* @__PURE__ */ new Set([c, ...a.sourceGroups?.map((u) => u.id) ?? []])) {
      if (!d) continue;
      const u = i.get(d) ?? {
        itemIndexes: [],
        paragraphCount: d === c ? l : void 0,
        chart: d === c && a.kind === "chart" ? a : void 0
      };
      u.itemIndexes.push(s), i.set(d, u);
    }
  }), wr(o, "childTnLst").flatMap((a) => {
    const s = ve(a, "cTn");
    if (!s) return [];
    const c = wr(s, "stCondLst"), l = c.some((u) => u.attributes.evt === "onBegin" && ve(u, "tn")?.attributes.val === o.attributes.id), d = sd(s, Sr(c[0]?.attributes.delay) ?? 0, i);
    return d.sort((u, f) => u.delayMs - f.delayMs), d.length ? [{ onClick: !l, effects: d }] : [];
  });
}
function ad(t) {
  for (const e of t) {
    const r = ve(e, "cTn");
    if (!r || r.attributes.nodeType === "interactiveSeq") continue;
    if (r.attributes.nodeType === "mainSeq") return r;
    const n = ad(wr(r, "childTnLst"));
    if (n) return n;
  }
}
function sd(t, e, r) {
  const n = wr(t, "childTnLst");
  if (t.attributes.nodeType === "interactiveSeq" || t.attributes.repeatCount || t.attributes.repeatDur || t.attributes.autoRev === "1" || t.attributes.autoRev === "true" || ve(t, "iterate")) return [];
  if (["clickEffect", "withEffect", "afterEffect"].includes(String(t.attributes.nodeType))) {
    const o = n.filter((a) => a.name === "animEffect");
    return (o.length ? o : n.every((a) => a.name === "set") ? n : []).flatMap((a) => {
      const s = D0(a, e, r);
      return s ? [s] : [];
    });
  }
  return n.flatMap((o) => {
    const i = ve(o, "cTn");
    if (!i || o.name !== "par") return [];
    const a = cd(i);
    return a === void 0 ? [] : sd(i, e + a, r);
  });
}
function cd(t) {
  const e = wr(t, "stCondLst");
  if (!e.length) return 0;
  const r = e.flatMap((n) => {
    const o = Sr(n.attributes.delay);
    return n.attributes.evt === void 0 && !$e(n).length && o !== void 0 ? [o] : [];
  });
  return r.length ? Math.min(...r) : void 0;
}
function D0(t, e, r) {
  const n = ve(t, "cBhvr"), o = n && ve(n, "cTn"), i = n && ve(n, "tgtEl"), a = i && ve(i, "spTgt");
  if (!o || !a) return;
  const s = String(a.attributes.spid ?? "").replace(/^0+(?=\d)/, ""), c = r.get(s), l = cd(o), d = Sr(o.attributes.dur);
  if (!c || l === void 0 || d === void 0) return;
  const { itemIndexes: u, paragraphCount: f } = c;
  let h, m;
  const p = $e(a);
  if (p.length) {
    const [v] = p;
    if (p.length !== 1 || v.namespace !== a.namespace || u.length !== 1) return;
    if (v.name === "graphicEl" && c.chart) {
      const x = qt(v, "chart", j0)[0];
      if (m = x && O0(c.chart, x), !m) return;
    } else if (v.name === "txEl" && f) {
      const x = ve(v, "pRg"), y = Sr(x?.attributes.st), S = Sr(x?.attributes.end);
      if (y === void 0 || S === void 0 || S < y || S >= f) return;
      h = { start: y, end: S };
    } else return;
  }
  const g = { targetId: s, itemIndexes: u, delayMs: e + l, ...h ? { paragraphs: h } : {}, ...m ? { chart: m } : {} };
  if (t.name === "set") {
    const v = wr(n, "attrNameLst")[0], x = ve(t, "to"), y = x && ve(x, "strVal")?.attributes.val;
    if (v?.entries[0]?.["#text"] === "style.visibility" && (y === "visible" || y === "hidden"))
      return { ...g, effect: "appear", enter: y === "visible", durationMs: 0 };
  } else {
    const { transition: v, filter: x } = t.attributes;
    if (v !== "in" && v !== "out") return;
    const y = v === "in";
    if (x === "fade") return { ...g, effect: "fade", enter: y, durationMs: d };
    const S = typeof x == "string" && /^wipe\((up|down|left|right)\)$/.exec(x);
    if (S && !m && u.length === 1)
      return { ...g, effect: "wipe", enter: y, direction: S[1], durationMs: d };
  }
}
function O0(t, e) {
  const { bldStep: r, seriesIdx: n, categoryIdx: o } = e.attributes;
  if (r === "allPts" || r === "gridLegend") return { step: r };
  const i = r === "ptInCategory" || r === "ptInSeries";
  if (!i && r !== "series" && r !== "category") return;
  let a;
  if (i || r === "series") {
    const l = Sr(n);
    if (l === void 0) return;
    const d = t.series.findIndex((u) => u.sourceIndex === l);
    if (a = d >= 0 ? d : l, !t.series[a] || d < 0 && t.series[a].sourceIndex !== void 0) return;
  }
  if (r === "series") return { step: r, seriesIndex: a };
  const s = Sr(o);
  if (s === void 0) return;
  let c = !1;
  for (const [l, d] of t.series.entries()) {
    if (a !== void 0 && a !== l || s >= d.values.length) continue;
    const u = t.plotGroups?.find((f) => f.seriesIndices.includes(l))?.chartType ?? t.chartType;
    if (u === "area" || (u === "line" || u === "scatter") && d.line !== null) return;
    c = !0;
  }
  return c ? { step: r, seriesIndex: a, categoryIndex: s } : void 0;
}
let qs = 0;
function Ce(t) {
  return qs += 1, `${t}-${qs}`;
}
const Yt = {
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
}, z0 = new Set(["oleObject", "package"].flatMap((t) => [
  `http://schemas.openxmlformats.org/officeDocument/2006/relationships/${t}`,
  `http://purl.oclc.org/ooxml/officeDocument/relationships/${t}`
])), H0 = [Yt.image, "http://purl.oclc.org/ooxml/officeDocument/relationships/image"], oe = {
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
}, so = {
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
}, ga = {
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
}, ki = "­", _i = "‑";
function pn() {
  return {
    fills: [],
    backgroundFills: [],
    lines: [],
    effects: []
  };
}
async function U0(t, e = {}) {
  const r = await i0(t, e), n = [], o = await W0(r), i = await Xr(r, "ppt/presentation.xml");
  if (!i?.["p:presentation"])
    throw new Error("Invalid PPTX: presentation.xml is missing.");
  const a = await qr(r, "ppt/_rels/presentation.xml.rels"), s = {
    masters: /* @__PURE__ */ new Map(),
    layouts: /* @__PURE__ */ new Map(),
    themes: /* @__PURE__ */ new Map(),
    notesBodies: /* @__PURE__ */ new Map(),
    readComments: A0(r, Object.values(a).filter(Sn), e.signal),
    tableStylesPath: xa(a, "tableStyles")?.target,
    media: {}
  }, c = i["p:presentation"];
  s.presentationDefaultTextStyle = Tt(c["p:defaultTextStyle"]);
  const l = c["p:sldSz"], d = {
    width: jt(Mt(l?.cx, 9144e3)),
    height: jt(Mt(l?.cy, 5143500))
  }, u = Rt(c["p:sldIdLst"]?.["p:sldId"]), f = Object.fromEntries(
    u.flatMap((y, S) => {
      const F = y["r:id"], k = F ? a[F] : void 0;
      return k ? [[k.target, S]] : [];
    })
  ), h = [];
  let m = oe, p;
  try {
    for (const y of u) {
      const S = y["r:id"];
      if (!S)
        continue;
      const F = a[S];
      if (!F) {
        n.push(`Missing relationship ${S} in presentation.xml.rels.`);
        continue;
      }
      const k = [], M = await Y0(
        r,
        F.target,
        d,
        o,
        s,
        k,
        f,
        e.signal,
        e.deferSlideMedia && h.length > 0
      );
      Jt(e.signal), m = M.theme, n.push(...k), h.push({
        ...M.slide,
        sourceSlide: { ...M.slide.sourceSlide, id: Lo(y.id) },
        index: h.length
      });
    }
    p = await G0(r, h, c, a, d, o, s, e.signal);
  } finally {
    s.metafileDecoder?.destroy();
  }
  Jt(e.signal);
  const g = {
    size: d,
    theme: m,
    slides: h,
    media: s.media,
    warnings: n,
    ...p?.length ? { commentSources: p } : {}
  }, v = X0(r, c, a), x = e.deferSlideMedia ? Dg(r, o, s.media, e.signal) : void 0;
  return x && r.clearCache(), { presentation: g, embeddedFonts: v, readSlideMedia: x };
}
function X0(t, e, r) {
  const n = /* @__PURE__ */ new Map(), o = /* @__PURE__ */ new Set();
  for (const i of Rt(e["p:embeddedFontLst"]?.["p:embeddedFont"])) {
    const a = i["p:font"]?.typeface;
    if (typeof a != "string" || !a.trim()) continue;
    const s = a.trim().toLowerCase();
    let c = n.get(s);
    c || n.set(s, c = { family: s, faces: [] });
    for (const l of ["regular", "bold", "italic", "boldItalic"]) {
      const d = i[`p:${l}`]?.["r:id"];
      if (typeof d != "string" || !Object.prototype.hasOwnProperty.call(r, d)) continue;
      const u = r[d];
      if (Na(u.target, u.targetMode) || !/^http:\/\/(?:schemas\.openxmlformats\.org\/officeDocument\/2006|purl\.oclc\.org\/ooxml\/officeDocument)\/relationships\/font$/.test(u.type)) continue;
      const f = t.file(u.target), h = JSON.stringify([s, l]);
      !f || o.has(h) || (o.add(h), c.faces.push({ entry: f, descriptors: {
        weight: l.startsWith("bold") ? "700" : "400",
        style: l === "italic" || l === "boldItalic" ? "italic" : "normal"
      } }));
    }
  }
  return [...n.values()];
}
async function W0(t) {
  const r = (await Xr(t, "[Content_Types].xml"))?.Types, n = {}, o = {};
  for (const i of Rt(r?.Override))
    n[String(i.PartName ?? "").replace(/^\//, "")] = String(i.ContentType ?? "");
  for (const i of Rt(r?.Default))
    o[String(i.Extension ?? "")] = String(i.ContentType ?? "");
  return { overrides: n, defaults: o };
}
async function qr(t, e) {
  const n = (await Xr(t, e))?.Relationships, o = Rt(n?.Relationship), i = {}, a = jg(e);
  for (const s of o) {
    const c = s.TargetMode ? String(s.TargetMode) : void 0, l = String(s.Target ?? "");
    i[String(s.Id)] = {
      id: String(s.Id),
      type: String(s.Type),
      target: Na(l, c) ? l : Pp(a, l),
      targetMode: c
    };
  }
  return i;
}
async function q0(t, e, r) {
  const n = r.themes.get(e);
  if (n)
    return n;
  const o = (async () => {
    const { xml: i, ordered: a } = await Wr(t, e), s = i?.["a:theme"];
    if (!s)
      return {
        theme: oe,
        formatScheme: pn()
      };
    const c = s["a:themeElements"], l = a ? Kt(a, "a:theme") : void 0, d = l ? Kt(l, "a:themeElements") : void 0, u = c?.["a:clrScheme"], f = c?.["a:fontScheme"], h = Wm(
      c?.["a:fmtScheme"],
      d ? Kt(d, "a:fmtScheme") : void 0
    ), m = { ...oe.colors };
    if (u)
      for (const p of Object.keys(m)) {
        const g = u[`a:${p}`];
        if (!g)
          continue;
        const v = g["a:srgbClr"], x = g["a:sysClr"];
        v?.val ? m[p] = `#${String(v.val)}`.toUpperCase() : x?.lastClr && (m[p] = `#${String(x.lastClr)}`.toUpperCase());
      }
    return {
      theme: {
        name: typeof s.name == "string" ? s.name : oe.name,
        colors: m,
        fonts: {
          major: f?.["a:majorFont"]?.["a:latin"]?.typeface ? String(f["a:majorFont"]["a:latin"].typeface) : oe.fonts.major,
          minor: f?.["a:minorFont"]?.["a:latin"]?.typeface ? String(f["a:minorFont"]["a:latin"].typeface) : oe.fonts.minor,
          majorScripts: Gs(f?.["a:majorFont"]),
          minorScripts: Gs(f?.["a:minorFont"])
        }
      },
      formatScheme: h
    };
  })();
  return r.themes.set(e, o), o;
}
async function ya(t, e) {
  if (e.tableStyles)
    return e.tableStyles;
  const r = (async () => {
    const o = (await Xr(t, e.tableStylesPath ?? "ppt/tableStyles.xml"))?.["a:tblStyleLst"];
    if (!o)
      return {
        styles: {}
      };
    const i = {};
    for (const a of Rt(o["a:tblStyle"])) {
      const s = typeof a?.styleId == "string" ? String(a.styleId) : "";
      s && (i[s.toUpperCase()] = Xd(a));
    }
    return { styles: i };
  })();
  return e.tableStyles = r, r;
}
function Gs(t) {
  if (!t)
    return {};
  const e = {};
  for (const r of Rt(t["a:font"])) {
    const n = typeof r?.script == "string" ? String(r.script).trim() : "", o = typeof r?.typeface == "string" ? String(r.typeface).trim() : "";
    !n || !o || (e[n] = o);
  }
  return e;
}
async function ld(t, e, r, n) {
  const o = n.masters.get(e);
  if (o)
    return o;
  const i = (async () => {
    const { xml: a, ordered: s } = await Wr(t, e), c = _n(e), l = await qr(t, c), d = await ya(t, n), u = a?.["p:sldMaster"];
    if (!u)
      return {
        sourceItems: [],
        fixedItems: [],
        placeholders: /* @__PURE__ */ new Map(),
        background: { type: "solid", color: oe.colors.lt1 },
        theme: oe,
        themeFormatScheme: pn(),
        textStyles: or(),
        colorMap: { ...so }
      };
    const f = Object.values(l).find((N) => N.type === Yt.theme), h = f ? await q0(t, f.target, n) : {
      theme: oe,
      formatScheme: pn()
    }, m = h.theme, p = h.formatScheme, g = {
      ...so,
      ...u["p:clrMap"] ? u["p:clrMap"] : {}
    }, v = [], x = {
      theme: m,
      themeFormatScheme: p,
      tableStyles: d,
      textStyles: or(),
      colorMap: g,
      relationships: l,
      slideIndexByPath: {},
      contentTypes: r,
      slidePath: e,
      warnings: v,
      group: ga,
      orderedTextFrames: Ao(s),
      orderedShapeNodes: ko(s),
      orderedNodeOrders: _o(s),
      diagramDataModels: {},
      diagramDrawings: {},
      chartSpaces: {},
      retainSourceDrawing: !0,
      caches: n,
      zip: t
    }, y = on(n.presentationDefaultTextStyle, x), S = Um(
      u["p:txStyles"],
      x,
      or(y)
    ), F = {
      ...x,
      textStyles: S
    }, k = Ca(u["p:cSld"], m, g, p, F) ?? {
      type: "solid",
      color: m.colors.lt1
    }, M = Fn(u["p:cSld"]?.["p:spTree"], F), C = /* @__PURE__ */ new Map(), R = [];
    for (const N of M)
      N.placeholderKey ? C.set(N.placeholderKey, N) : R.push(N);
    return {
      sourceItems: M,
      fixedItems: R,
      placeholders: C,
      background: k,
      theme: m,
      themeFormatScheme: p,
      textStyles: S,
      colorMap: g
    };
  })();
  return n.masters.set(e, i), i;
}
async function dd(t, e, r, n) {
  const o = n.layouts.get(e);
  if (o)
    return o;
  const i = (async () => {
    const { xml: a, ordered: s } = await Wr(t, e), c = _n(e), l = await qr(t, c), d = await ya(t, n), u = a?.["p:sldLayout"], f = Object.values(l).find((C) => C.type === Yt.slideMaster), h = f ? await ld(t, f.target, r, n) : null, m = h?.theme ?? oe, p = h?.themeFormatScheme ?? pn(), g = h?.colorMap ?? { ...so };
    if (!u)
      return {
        sourceItems: [],
        inheritedItems: [],
        fixedItems: h?.fixedItems ?? [],
        placeholders: h?.placeholders ?? /* @__PURE__ */ new Map(),
        background: h?.background ?? { type: "solid", color: m.colors.lt1 },
        theme: m,
        themeFormatScheme: p,
        textStyles: h?.textStyles ?? or(),
        colorMap: g
      };
    const v = [], x = {
      theme: m,
      themeFormatScheme: p,
      tableStyles: d,
      textStyles: h?.textStyles ?? or(),
      placeholderSources: h?.placeholders,
      colorMap: g,
      relationships: l,
      slideIndexByPath: {},
      contentTypes: r,
      slidePath: e,
      warnings: v,
      group: ga,
      orderedTextFrames: Ao(s),
      orderedShapeNodes: ko(s),
      orderedNodeOrders: _o(s),
      diagramDataModels: {},
      diagramDrawings: {},
      chartSpaces: {},
      retainSourceDrawing: !0,
      caches: n,
      zip: t
    }, y = Ca(u["p:cSld"], m, g, p, x) ?? h?.background ?? {
      type: "solid",
      color: m.colors.lt1
    }, S = Fn(u["p:cSld"]?.["p:spTree"], x), F = [], k = /* @__PURE__ */ new Map(), M = [...h?.fixedItems ?? []];
    for (const C of S)
      if (C.placeholderKey) {
        const R = Zd(Ra(h?.placeholders, C.item.placeholder), C);
        F.push(R), k.set(C.placeholderKey, R);
      } else
        F.push(C), M.push(C);
    if (h)
      for (const [C, R] of h.placeholders.entries())
        k.has(C) || k.set(C, R);
    return {
      sourceItems: F,
      inheritedItems: u.showMasterSp === "0" || u.showMasterSp === "false" ? [] : h?.fixedItems ?? [],
      fixedItems: M,
      placeholders: k,
      background: y,
      theme: m,
      themeFormatScheme: p,
      textStyles: h?.textStyles ?? or(),
      colorMap: g
    };
  })();
  return n.layouts.set(e, i), i;
}
async function G0(t, e, r, n, o, i, a, s) {
  const c = e.flatMap((h) => h.comments?.flatMap(Ll) ?? []).flatMap(({ drawing: h, master: m, layout: p }) => h && (m?.id || m?.creationId) ? [{ master: m, layout: p }] : []);
  if (!c.length) return [];
  const l = async (h, m, p) => {
    const g = `p:sld${p}`, v = p === "Master" ? Yt.slideMaster : Yt.slideLayout;
    return (await Promise.all(Rt(h[`${g}IdLst`]?.[`${g}Id`]).map(async (y) => {
      const S = m[y["r:id"]];
      if (!(!S || S.type !== v || !Sn(S)))
        try {
          const F = S.target, k = Tt((await Xr(t, F))?.[g]);
          if (k) return { path: F, node: k, reference: { id: Lo(y.id), creationId: Vd(k) } };
        } catch (F) {
          if (Jt(s), F instanceof Error && F.name === "AbortError") throw F;
        }
    }))).filter((y) => y !== void 0);
  }, d = await l(r, n, "Master"), u = /* @__PURE__ */ new Map(), f = /* @__PURE__ */ new Map();
  for (const h of c) {
    Jt(s);
    const m = en(d, h.master, (p) => p.reference);
    if (m)
      try {
        let p;
        if (h.layout) {
          let F = u.get(m.path);
          if (F || (F = await l(m.node, await qr(t, _n(m.path)), "Layout"), u.set(m.path, F)), p = en(F, h.layout, (k) => k.reference), !p) continue;
        }
        const g = p ?? m;
        if (f.has(g.path)) continue;
        const v = p && await dd(t, p.path, i, a), x = v || await ld(t, m.path, i, a), y = (v?.inheritedItems ?? []).map(({ item: F }) => Pi(F));
        y.push(...x.sourceItems.map(({ item: F }) => pe(F))), Qd(y, x.theme), await ru(t, y, x.background, i, a, s);
        const S = g.node["p:cSld"]?.name;
        f.set(g.path, {
          master: m.reference,
          ...p ? { layout: p.reference } : {},
          slide: {
            ...o,
            id: Ce("slide-source"),
            index: -1,
            title: typeof S == "string" ? S : "",
            background: x.background,
            items: y,
            warnings: []
          }
        });
      } catch (p) {
        if (Jt(s), p instanceof Error && p.name === "AbortError") throw p;
      }
  }
  return [...f.values()];
}
async function Y0(t, e, r, n, o, i, a, s, c = !1) {
  const { xml: l, ordered: d } = await Wr(t, e), u = _n(e), f = await qr(t, u), h = l?.["p:sld"];
  if (!h)
    return {
      slide: {
        id: Ce("slide"),
        index: 0,
        title: "Untitled slide",
        background: { type: "solid", color: oe.colors.lt1 },
        width: r.width,
        height: r.height,
        items: [],
        warnings: [...i]
      },
      theme: oe
    };
  const m = Object.values(f).find((Y) => Y.type === Yt.slideLayout), [p, g, v] = await Promise.all([
    m ? dd(t, m.target, n, o) : null,
    J0(t, f, o, i, e, s),
    o.readComments(Object.values(f).filter(Sn), d, e, i)
  ]), x = await ya(t, o), y = p?.theme ?? oe, S = p?.themeFormatScheme ?? pn(), F = p?.colorMap ?? { ...so }, k = await Fm(t, f), M = await Am(t, f), C = i, R = {
    theme: y,
    themeFormatScheme: S,
    tableStyles: x,
    textStyles: p?.textStyles ?? or(),
    placeholderSources: p?.placeholders,
    colorMap: F,
    relationships: f,
    slideIndexByPath: a,
    contentTypes: n,
    slidePath: e,
    warnings: C,
    group: ga,
    orderedTextFrames: Ao(d),
    orderedShapeNodes: ko(d),
    orderedNodeOrders: _o(d),
    diagramDataModels: k.dataModels,
    diagramDrawings: k.drawings,
    chartSpaces: M,
    retainSourceDrawing: !0,
    caches: o,
    zip: t
  }, N = Ca(h["p:cSld"], y, F, S, R) ?? p?.background ?? {
    type: "solid",
    color: y.colors.lt1
  }, T = Fn(h["p:cSld"]?.["p:spTree"], R), q = [], z = new Set(T.map((Y) => Y.placeholderKey)), X = a[e] ?? 0;
  for (const Y of p?.fixedItems ?? [])
    q.push(Pi(Y.item));
  for (const [Y, O] of p?.placeholders.entries() ?? [])
    z.has(Y) || fc(O.item) && !ji(O.item) && !$i(O.item) && !Di(O.item) && !eu(O.item) && q.push(Pi(O.item));
  for (const Y of T) {
    const O = Y.placeholderKey ? Zd(Ra(p?.placeholders, Y.item.placeholder), Y) : Y;
    q.push(O.item);
  }
  const Z = q.filter((Y) => !Rg(Y));
  Ng(Z, X), Qd(Z, y), c || await ru(t, Z, N, n, o, s);
  const ot = Og(Z.find((Y) => Y.placeholder?.type === "title" && fc(Y))) ?? Bg(Z) ?? "Untitled slide", K = Vd(h), J = I0(d), P = $0(d, Z);
  return {
    slide: {
      id: Ce("slide"),
      index: 0,
      title: ot,
      ...K !== void 0 ? { sourceSlide: { creationId: K } } : {},
      ...g ? { speakerNotes: g } : {},
      ...v.length ? { comments: v } : {},
      ...J ? { transition: J } : {},
      ...P.length ? { animations: P } : {},
      background: N,
      width: r.width,
      height: r.height,
      items: Z,
      warnings: [...C]
    },
    theme: y
  };
}
function xa(t, e) {
  return Object.values(t).find(
    (r) => (r.type === Yt[e] || r.type === `http://purl.oclc.org/ooxml/officeDocument/relationships/${e}`) && Sn(r)
  );
}
function Sn(t) {
  return !Na(t.target, t.targetMode);
}
function ud(t, e) {
  const r = Kt(t, e), n = r && Kt(r, "p:cSld"), o = n && Kt(n, "p:spTree");
  return o && nr(o, "p:sp");
}
function fd(t) {
  const e = Kt(t, "p:nvSpPr"), r = e && Kt(e, "p:nvPr"), n = r && Mo(r, "p:ph");
  return n && (mn(n) ?? {});
}
async function V0(t, e, r) {
  const n = await qr(t, _n(e)), o = xa(n, "notesMaster");
  if (!o) return /* @__PURE__ */ new Set();
  let i = r.notesBodies.get(o.target);
  return i || (i = oo(t, o.target).then((a) => {
    const s = /* @__PURE__ */ new Set();
    for (const c of a ? ud(a, "p:notesMaster") ?? [] : []) {
      const l = fd(c);
      l?.type === "body" && s.add(String(l.idx ?? "0"));
    }
    return s;
  }), r.notesBodies.set(o.target, i)), i;
}
async function J0(t, e, r, n, o, i) {
  const a = xa(e, "notesSlide");
  if (a)
    try {
      const s = await oo(t, a.target), c = s && ud(s, "p:notes");
      if (!c) {
        n.push(`Unable to read speaker notes for ${o}.`);
        return;
      }
      const l = c.flatMap((h) => {
        const m = fd(h), p = Kt(h, "p:txBody");
        return m && p && (m.type === "body" || m.type === void 0) ? [{ placeholder: m, body: p }] : [];
      }), d = l.some(({ placeholder: h }) => h.type === void 0) ? await V0(t, a.target, r).catch((h) => {
        if (Jt(i), h instanceof Error && h.name === "AbortError") throw h;
        n.push(`Unable to read the speaker notes master for ${o}.`);
      }) : void 0, f = l.flatMap(({ placeholder: h, body: m }) => h.type === "body" || d?.has(String(h.idx ?? "0")) ? nr(m, "a:p") : []).map((h) => h.map((m) => {
        if (Array.isArray(m["a:br"])) return `
`;
        const p = m["a:r"] ?? m["a:fld"];
        return Array.isArray(p) ? Kt(p, "a:t")?.map((g) => typeof g["#text"] == "string" ? g["#text"] : "").join("") ?? "" : "";
      }).join("")).join(`
`);
      return f.trim() ? f : void 0;
    } catch (s) {
      if (Jt(i), s instanceof Error && s.name === "AbortError") throw s;
      n.push(`Unable to read speaker notes for ${o}.`);
      return;
    }
}
function Fn(t, e, r = !0) {
  if (!t)
    return [];
  const n = r && t["p:grpSpPr"]?.["a:xfrm"] !== void 0 ? Ed(t["p:grpSpPr"]?.["a:xfrm"], e.group, void 0, !1) : e.group, o = n !== e.group ? {
    ...e,
    group: {
      ...n,
      fill: Ld(t["p:grpSpPr"], e)
    }
  } : e, i = [], a = (c) => {
    for (const l of Rt(t[c]))
      i.push({
        type: c,
        node: l,
        order: Ge(l, o.orderedNodeOrders)
      });
  };
  a("p:sp"), a("p:pic"), a("p:graphicFrame"), a("p:cxnSp"), a("p:grpSp"), i.sort((c, l) => c.order - l.order);
  const s = [];
  for (const c of i) {
    const l = s.length;
    switch (c.type) {
      case "p:sp":
        s.push(Q0(c.node, o));
        break;
      case "p:pic":
        s.push(um(c.node, o));
        break;
      case "p:graphicFrame":
        s.push(...fm(c.node, o));
        break;
      case "p:cxnSp":
        s.push(dm(c.node, o));
        break;
      case "p:grpSp":
        s.push(...K0(c.node, o));
        break;
    }
    if (o.retainSourceDrawing && !o.inDiagram && s.length > l) {
      const d = Fg(c.node);
      if (!d) continue;
      for (let u = l; u < s.length; u++) {
        const f = s[u].item;
        c.type === "p:grpSp" ? f.sourceGroups = [d, ...f.sourceGroups ?? []] : f.sourceDrawing = d;
      }
    }
  }
  return s;
}
function Ao(t) {
  const e = /* @__PURE__ */ new Map();
  return t && hd(t, e), e;
}
function ko(t) {
  const e = /* @__PURE__ */ new Map();
  return t && pd(t, e), e;
}
function _o(t) {
  const e = /* @__PURE__ */ new Map();
  return t && md(t, e, {
    nextOrder: 0
  }), e;
}
function hd(t, e) {
  for (const r of t)
    for (const [n, o] of Object.entries(r)) {
      if (n === ":@" || n === "#text" || !Array.isArray(o))
        continue;
      const i = o;
      if (n === "p:sp") {
        const a = va(i), s = Kt(i, "p:txBody");
        a && s && e.set(a, s);
      }
      hd(i, e);
    }
}
function pd(t, e) {
  for (const r of t)
    for (const [n, o] of Object.entries(r)) {
      if (n === ":@" || n === "#text" || !Array.isArray(o))
        continue;
      const i = o;
      if (n === "p:sp") {
        const a = va(i);
        a && e.set(a, i);
      }
      pd(i, e);
    }
}
function md(t, e, r) {
  for (const n of t)
    for (const [o, i] of Object.entries(n)) {
      if (o === ":@" || o === "#text" || !Array.isArray(i))
        continue;
      const a = i, s = Z0(o, a);
      s && (e.set(s, r.nextOrder), r.nextOrder += 1), md(a, e, r);
    }
}
function va(t) {
  const e = Kt(t, "p:nvSpPr"), r = e ? Mo(e, "p:cNvPr") : void 0, n = mn(r);
  return n?.id != null ? String(n.id) : void 0;
}
function Z0(t, e) {
  switch (t) {
    case "p:sp":
      return va(e);
    case "p:pic":
      return Bn(e, "p:nvPicPr");
    case "p:graphicFrame":
      return Bn(e, "p:nvGraphicFramePr");
    case "p:cxnSp":
      return Bn(e, "p:nvCxnSpPr");
    case "p:grpSp":
      return Bn(e, "p:nvGrpSpPr");
    default:
      return;
  }
}
function Bn(t, e) {
  const r = Kt(t, e), n = r ? Mo(r, "p:cNvPr") : void 0, o = mn(n);
  return o?.id != null ? String(o.id) : void 0;
}
function Kt(t, e) {
  const r = Mo(t, e);
  if (!r)
    return;
  const n = r[e];
  return Array.isArray(n) ? n : void 0;
}
function nr(t, e) {
  const r = [];
  for (const n of t) {
    const o = n[e];
    Array.isArray(o) && r.push(o);
  }
  return r;
}
function Mo(t, e) {
  return t.find((r) => Object.prototype.hasOwnProperty.call(r, e));
}
function mn(t) {
  return Tt(t?.[":@"]);
}
function K0(t, e) {
  const r = Ke(t, ["p:nvGrpSpPr", "p:cNvPr"]), n = Cd(t["p:grpSpPr"]?.["a:xfrm"], e.group, r || Ce("group")), o = {
    ...e,
    group: {
      ...n,
      fill: Ld(t["p:grpSpPr"], e)
    }
  };
  return Fn(t, o, !1);
}
function Q0(t, e) {
  const r = Ag(t["p:nvSpPr"]?.["p:nvPr"]), n = wg(t), o = n ? e.orderedShapeNodes.get(n) : void 0, i = o ? Kt(o, "p:spPr") : void 0, a = jd(t["p:txBody"]), s = We(t["p:spPr"]?.["a:xfrm"], e.group), c = Co(t["p:spPr"], e.theme, e.colorMap), l = De(
    t["p:spPr"],
    e.theme,
    e.colorMap,
    void 0,
    Td(e)
  ), d = Gr(t["p:spPr"]?.["a:ln"], e.theme, e.colorMap), u = To(
    t["p:style"],
    e.theme,
    e.colorMap,
    e.themeFormatScheme
  ), f = Nd(l) ? zd(t["p:style"], e.theme, e.colorMap, e.themeFormatScheme) : void 0, h = c ? void 0 : Ta(t["p:style"], e.theme, e.colorMap, e.themeFormatScheme), m = $m(
    t["p:style"],
    e.theme,
    e.colorMap,
    a
  ), p = t["p:nvSpPr"]?.["p:cNvSpPr"]?.txBox === "1", g = Ra(e.placeholderSources, r), v = g ? void 0 : Xm(e.textStyles, r, p), x = r?.type === "title" || r?.type === "ctrTitle", y = !g || !x && !kg(g, e.theme), S = Rd(
    t["p:txBody"],
    e,
    n ? e.orderedTextFrames.get(n) : void 0,
    m,
    void 0,
    v,
    r != null,
    y
  ), F = Mr(t["p:nvSpPr"]?.["p:cNvPr"]?.["a:hlinkClick"], e), k = t["p:spPr"]?.["a:prstGeom"], M = Tt(t["p:spPr"]?.["a:custGeom"]), C = s.hasTransform ? s.transform : g?.item.transform ?? s.transform, R = Ke(t, ["p:nvSpPr", "p:cNvPr"]), N = tm(k, e) ?? em(
    M,
    i ? Kt(i, "a:custGeom") : void 0,
    C,
    e,
    R ?? "customGeom"
  ), T = N?.type === "custom", q = p && !T, z = typeof k?.prst == "string" ? k.prst : T ? "customGeom" : "rect", X = T ? "unknown" : Ym(z), Z = im(
    Tt(t["p:spPr"]?.["a:xfrm"]),
    Tt(t["p:txXfrm"]),
    e.group
  ), ot = Ge(t, e.orderedNodeOrders), K = R ?? z;
  let J = N ? void 0 : g?.customTextGeometry;
  T && M?.["a:rect"] != null && (J = {
    "a:rect": M["a:rect"],
    "a:avLst": M["a:avLst"],
    "a:gdLst": M["a:gdLst"]
  });
  const P = Z ?? (!q && J ? am(J, C, e, K) : void 0), Y = {
    id: Ce("shape"),
    name: K,
    transform: s.transform,
    fill: Ci(l, f),
    line: lo(d.line, u?.line, d.hasLine),
    shadow: h ?? c,
    placeholder: r,
    order: ot,
    groupPath: [...e.group.groupPath],
    ...F
  }, O = q ? {
    ...Y,
    kind: "text",
    textFrame: S.frame ?? Od(e.theme, m, a)
  } : X === "unknown" && !T ? {
    ...Y,
    kind: "unsupported",
    unsupportedType: z,
    label: "Unsupported shape"
  } : {
    ...Y,
    kind: "shape",
    shapeType: X,
    geometry: N,
    textBounds: P,
    textFrame: S.frame
  };
  return !p && X === "unknown" && !T && e.warnings.push(`Unsupported shape ${K} (${z}).`), {
    item: O,
    customTextGeometry: r && !q ? J : void 0,
    placeholderKey: r ? Bi(r) : void 0,
    hasTransform: s.hasTransform,
    hasText: S.hasText,
    hasFill: l.hasFill || f?.hasFill === !0,
    hasLine: d.hasLine || u?.hasLine === !0,
    textFrameStyleFlags: S.styleFlags
  };
}
function tm(t, e) {
  if (!t || typeof t.prst != "string")
    return;
  const r = sm(t["a:avLst"], e);
  return {
    type: "preset",
    preset: String(t.prst),
    adjustments: r
  };
}
function em(t, e, r, { group: n, warnings: o }, i) {
  if (!t && !e) return;
  const a = e ? Kt(e, "a:pathLst") : void 0, s = a ? nr(a, "a:path") : [], c = Rt(t?.["a:pathLst"]?.["a:path"]), l = ba(t?.["a:avLst"], t?.["a:gdLst"]), d = [], u = r.width / (jt(1) * n.scaleX), f = r.height / (jt(1) * n.scaleY);
  for (let h = 0; h < Math.max(c.length, s.length); h++) {
    const m = Tt(c[h]), p = Ys(m?.w, u), g = Ys(m?.h, f);
    if (p == null || g == null) {
      o.push(`Invalid custom path dimensions in ${i}.`);
      continue;
    }
    const { resolveToken: v } = wa(l, o, gd(p, g)), x = nm(m, s[h], v, o, i);
    x.length && d.push({
      width: p,
      height: g,
      commands: x,
      fill: m?.fill === "none" ? "none" : "norm",
      stroke: m?.stroke === "0" || m?.stroke === "false" || m?.stroke === "none" ? "none" : "norm"
    });
  }
  return { type: "custom", paths: d };
}
function Ys(t, e) {
  const r = t == null ? 0 : Mt(t, NaN);
  if (!(!Number.isFinite(r) || r < 0))
    return r || (e > 0 && Number.isFinite(e) ? e : 1);
}
function* rm(t, e) {
  if (e) {
    for (const r of e)
      for (const [n, o] of Object.entries(r)) {
        if (!n.startsWith("a:") || !Array.isArray(o)) continue;
        const i = o.filter((a) => Object.prototype.hasOwnProperty.call(a, "a:pt")).map(mn);
        yield { tag: n, attributes: mn(r), points: i };
      }
    return;
  }
  for (const [r, n] of Object.entries(t ?? {}))
    if (r.startsWith("a:"))
      for (const o of Rt(n)) {
        const i = Tt(o);
        yield { tag: r, attributes: i, points: Rt(i?.["a:pt"]).map(Tt) };
      }
}
function nm(t, e, r, n, o) {
  const i = [];
  let a = 0, s, c, l = !1;
  for (const { tag: d, attributes: u, points: f } of rm(t, e)) {
    if (d === "a:moveTo" && (a = i.length, s = c = void 0, l = !1), l) continue;
    let h;
    if (d === "a:arcTo" && c) {
      const [p, g, v, x] = [u?.wR, u?.hR, u?.stAng, u?.swAng].map(r);
      p != null && g != null && v != null && x != null && (h = a0(c, p, g, v, x));
    } else if (d === "a:close" && s && c) {
      i.push({ type: "Z" }), a = i.length, c = s;
      continue;
    } else (d === "a:moveTo" || c) && (h = om(d, f, r));
    if (!h) {
      i.length = a, s = c = void 0, l = !0, n.push(`Invalid or unsupported custom path command in ${o}: ${d}.`);
      continue;
    }
    i.push(...h);
    const m = h[h.length - 1];
    m && m.type !== "Z" && (c = m, m.type === "M" && (s = m));
  }
  return i;
}
function om(t, e, r) {
  const n = t === "a:cubicBezTo" ? 3 : t === "a:quadBezTo" ? 2 : 1;
  if (e.length !== n) return;
  const o = [];
  for (const c of e) {
    const l = r(c?.x), d = r(c?.y);
    if (l == null || d == null) return;
    o.push({ x: l, y: d });
  }
  const [i, a, s] = o;
  switch (t) {
    case "a:moveTo":
      return [{ type: "M", ...i }];
    case "a:lnTo":
      return [{ type: "L", ...i }];
    case "a:quadBezTo":
      return [{ type: "Q", x1: i.x, y1: i.y, ...a }];
    case "a:cubicBezTo":
      return [{ type: "C", x1: i.x, y1: i.y, x2: a.x, y2: a.y, ...s }];
    default:
      return;
  }
}
function im(t, e, r) {
  if (!t || !e)
    return;
  const n = We(t, r).transform, o = We(e, r).transform;
  if (n.width <= 0 || n.height <= 0 || o.width <= 0 || o.height <= 0)
    return;
  const i = o.x - n.x, a = o.y - n.y, s = n.width - i - o.width, c = n.height - a - o.height;
  if (![i, a, s, c].every(Number.isFinite))
    return;
  const l = n.width * 0.5, d = n.height * 0.5;
  if (!(i < -l || s < -l || a < -d || c < -d))
    return {
      left: Number(Math.max(i, 0).toFixed(3)),
      top: Number(Math.max(a, 0).toFixed(3)),
      right: Number(Math.max(s, 0).toFixed(3)),
      bottom: Number(Math.max(c, 0).toFixed(3))
    };
}
function am(t, e, { group: r, warnings: n }, o) {
  const i = jt(1) * r.scaleX, a = jt(1) * r.scaleY, s = e.width / i, c = e.height / a;
  if (i <= 0 || a <= 0 || ![s, c].every((g) => g > 0 && Number.isFinite(g))) return;
  const l = ba(t["a:avLst"], t["a:gdLst"]), { resolveToken: d } = wa(l, n, gd(s, c)), u = Tt(t["a:rect"]), [f, h, m, p] = [u?.l, u?.t, u?.r, u?.b].map(d);
  if (f != null && h != null && m != null && p != null && f < m && h < p) {
    const g = [f * i, h * a, (s - m) * i, (c - p) * a];
    if (g.every(Number.isFinite) && Number.isFinite((m - f) * i) && Number.isFinite((p - h) * a)) {
      const [v, x, y, S] = g.map(ue);
      return { left: v, top: x, right: y, bottom: S };
    }
  }
  n.push(`Invalid custom geometry text rectangle: ${o}.`);
}
function gd(t, e) {
  const r = Math.min(t, e), n = {
    ...xd,
    l: 0,
    t: 0,
    r: t,
    b: e,
    w: t,
    h: e,
    hc: t / 2,
    vc: e / 2,
    ss: r,
    ls: Math.max(t, e)
  };
  for (const [o, i, a] of [
    ["wd", t, [2, 3, 4, 5, 6, 8, 10, 32]],
    ["hd", e, [2, 3, 4, 5, 6, 8]],
    ["ssd", r, [2, 4, 6, 8, 16, 32]]
  ])
    for (const s of a) n[`${o}${s}`] = i / s;
  return n;
}
function ba(...t) {
  const e = /* @__PURE__ */ new Map();
  for (const r of t)
    for (const n of Rt(r?.["a:gd"])) {
      const o = typeof n?.name == "string" ? n.name : void 0, i = typeof n?.fmla == "string" ? n.fmla.trim() : "";
      o && i && e.set(o, i);
    }
  return e;
}
function sm(t, { warnings: e }) {
  if (!t) return {};
  const r = ba(t), { resolveGuide: n, values: o } = wa(r, e, xd);
  for (const i of r.keys()) n(i);
  return Object.fromEntries(o);
}
function wa(t, e, r) {
  const n = /* @__PURE__ */ new Map(), o = /* @__PURE__ */ new Set(), i = (l) => Object.prototype.hasOwnProperty.call(r, l), a = (l) => {
    if (cm.test(l)) {
      const d = Number(l);
      return Number.isFinite(d) ? ue(d) : void 0;
    }
    return i(l) ? r[l] : n.get(l);
  }, s = (l) => {
    if (n.has(l) || o.has(l) || !t.has(l)) return n.get(l);
    const d = [l], u = new Set(d);
    for (; d.length; ) {
      const f = d[d.length - 1], h = t.get(f);
      let m;
      const p = lm(h, (g) => {
        const v = a(g);
        return v == null && !o.has(g) && !u.has(g) && t.has(g) && (m ??= g), v;
      });
      if (m) {
        d.push(m), u.add(m);
        continue;
      }
      p == null ? (o.add(f), e.push(`Unsupported geometry adjustment formula: ${h}.`)) : n.set(f, p), d.pop(), u.delete(f);
    }
    return n.get(l);
  };
  return { resolveToken: (l) => {
    if (typeof l != "string") return;
    const d = l.trim();
    return a(d) ?? s(d);
  }, resolveGuide: s, values: n };
}
const yd = 6e4, cm = /^[+-]?(?:\d+(?:\.\d+)?|\.\d+)(?:[eE][+-]?\d+)?$/, xd = {
  cd2: 108e5,
  cd4: 54e5,
  cd8: 27e5,
  "3cd4": 162e5,
  "3cd8": 81e5,
  "5cd8": 135e5,
  "7cd8": 189e5
};
function lm(t, e) {
  const [r, ...n] = t.trim().split(/\s+/);
  if (!r)
    return;
  const o = (a) => {
    const s = n[a];
    return typeof s == "string" ? e(s) : void 0;
  }, i = (...a) => {
    const s = a.map((c) => o(c));
    return s.every((c) => c != null) ? s : void 0;
  };
  switch (r.toLowerCase()) {
    case "val":
      return n.length !== 1 ? void 0 : o(0);
    case "+-": {
      const a = i(0, 1, 2);
      return a ? ue(a[0] + a[1] - a[2]) : void 0;
    }
    case "*/": {
      const a = i(0, 1, 2);
      return a ? Vs(a[0] * a[1], a[2]) : void 0;
    }
    case "+/": {
      const a = i(0, 1, 2);
      return a ? Vs(a[0] + a[1], a[2]) : void 0;
    }
    case "?:": {
      const a = i(0, 1, 2);
      return a ? ue(a[0] > 0 ? a[1] : a[2]) : void 0;
    }
    case "abs": {
      const a = o(0);
      return a == null ? void 0 : ue(Math.abs(a));
    }
    case "at2": {
      const a = i(0, 1);
      return a ? ue(Math.atan2(a[1], a[0]) * 180 * yd / Math.PI) : void 0;
    }
    case "cat2": {
      const a = i(0, 1, 2);
      return a ? Js(a[0], a[1], a[2], "adjacent") : void 0;
    }
    case "cos": {
      const a = i(0, 1);
      return a ? ue(a[0] * Math.cos(ai(a[1]))) : void 0;
    }
    case "max": {
      const a = i(0, 1);
      return a ? ue(Math.max(a[0], a[1])) : void 0;
    }
    case "min": {
      const a = i(0, 1);
      return a ? ue(Math.min(a[0], a[1])) : void 0;
    }
    case "mod": {
      const a = i(0, 1, 2);
      return a ? ue(Math.hypot(a[0], a[1], a[2])) : void 0;
    }
    case "pin": {
      const a = i(0, 1, 2);
      return a ? ue(Math.min(Math.max(a[1], a[0]), a[2])) : void 0;
    }
    case "sat2": {
      const a = i(0, 1, 2);
      return a ? Js(a[0], a[1], a[2], "opposite") : void 0;
    }
    case "sin": {
      const a = i(0, 1);
      return a ? ue(a[0] * Math.sin(ai(a[1]))) : void 0;
    }
    case "sqrt": {
      const a = o(0);
      return a == null ? void 0 : ue(Math.sqrt(Math.max(0, a)));
    }
    case "tan": {
      const a = i(0, 1);
      return a ? ue(a[0] * Math.tan(ai(a[1]))) : void 0;
    }
    default:
      return;
  }
}
function Vs(t, e) {
  return Math.abs(e) < 1e-9 ? 0 : ue(t / e);
}
function Js(t, e, r, n) {
  const o = Math.hypot(e, r);
  return o < 1e-9 ? 0 : ue(t * (n === "adjacent" ? e : r) / o);
}
function ai(t) {
  return t / yd * Math.PI / 180;
}
function ue(t) {
  if (!Number.isFinite(t))
    return 0;
  const e = Math.round(t);
  if (Math.abs(t - e) < 1e-6)
    return e;
  const r = Number(t.toFixed(6));
  return Object.is(r, -0) ? 0 : r;
}
function dm(t, e) {
  const r = We(t["p:spPr"]?.["a:xfrm"], e.group), n = Gr(t["p:spPr"]?.["a:ln"], e.theme, e.colorMap), o = Co(t["p:spPr"], e.theme, e.colorMap), i = To(
    t["p:style"],
    e.theme,
    e.colorMap,
    e.themeFormatScheme
  ), a = o ? void 0 : Ta(t["p:style"], e.theme, e.colorMap, e.themeFormatScheme), s = Mr(t["p:nvCxnSpPr"]?.["p:cNvPr"]?.["a:hlinkClick"], e);
  return {
    item: {
      id: Ce("connector"),
      name: Ke(t, ["p:nvCxnSpPr", "p:cNvPr"]) ?? "connector",
      kind: "shape",
      shapeType: "line",
      transform: r.transform,
      fill: { type: "none" },
      line: lo(n.line, i?.line, n.hasLine),
      shadow: a ?? o,
      order: Ge(t, e.orderedNodeOrders),
      groupPath: [...e.group.groupPath],
      ...s
    },
    hasTransform: r.hasTransform,
    hasText: !1,
    hasFill: !1,
    hasLine: n.hasLine || i?.hasLine === !0
  };
}
function um(t, e) {
  const r = We(t["p:spPr"]?.["a:xfrm"], e.group), n = ka(t["p:blipFill"]?.["a:srcRect"]), o = _a(Tt(t["p:blipFill"]?.["a:blip"])), i = Co(t["p:spPr"], e.theme, e.colorMap), a = De(t["p:spPr"], e.theme, e.colorMap, void 0, e), s = Gr(t["p:spPr"]?.["a:ln"], e.theme, e.colorMap), c = To(
    t["p:style"],
    e.theme,
    e.colorMap,
    e.themeFormatScheme
  ), l = Nd(a) ? zd(t["p:style"], e.theme, e.colorMap, e.themeFormatScheme) : void 0, d = i ? void 0 : Ta(t["p:style"], e.theme, e.colorMap, e.themeFormatScheme), u = Mr(t["p:nvPicPr"]?.["p:cNvPr"]?.["a:hlinkClick"], e), f = Ke(t, ["p:nvPicPr", "p:cNvPr"]) ?? "image", h = t["p:blipFill"]?.["a:blip"]?.["r:embed"], m = po(
    h,
    [Yt.image],
    e,
    `poster image for ${f}`
  ), p = Pg(t["p:nvPicPr"]?.["p:nvPr"], e, f);
  if (p?.mediaId)
    return {
      item: {
        id: Ce("media"),
        name: f,
        kind: "media",
        mediaType: p.mediaType,
        transform: r.transform,
        fill: Ci(a, l),
        line: lo(s.line, c?.line, s.hasLine),
        shadow: d ?? i,
        order: Ge(t, e.orderedNodeOrders),
        groupPath: [...e.group.groupPath],
        mediaId: p.mediaId,
        posterMediaId: m,
        crop: n,
        opacity: o,
        ...u
      },
      hasTransform: r.hasTransform,
      hasText: !1,
      hasFill: a.hasFill || l?.hasFill === !0,
      hasLine: s.hasLine || c?.hasLine === !0
    };
  const g = {
    id: Ce("image"),
    name: f,
    kind: "image",
    transform: r.transform,
    fill: Ci(a, l),
    line: lo(s.line, c?.line, s.hasLine),
    shadow: d ?? i,
    order: Ge(t, e.orderedNodeOrders),
    groupPath: [...e.group.groupPath],
    mediaId: m ?? "",
    crop: n,
    opacity: o,
    ...u
  };
  return m || e.warnings.push(`Image ${f} has no media reference.`), {
    item: g,
    hasTransform: r.hasTransform,
    hasText: !1,
    hasFill: a.hasFill || l?.hasFill === !0,
    hasLine: s.hasLine || c?.hasLine === !0
  };
}
function fm(t, e) {
  if (t["a:graphic"]?.["a:graphicData"]?.["a:tbl"])
    return [wm(t, e)];
  const r = t["a:graphic"]?.["a:graphicData"];
  if (r?.uri === "http://schemas.openxmlformats.org/presentationml/2006/ole") {
    const i = hm(t, r, e);
    if (i) return [i];
  }
  if (r?.uri === "http://schemas.openxmlformats.org/drawingml/2006/chart") {
    const i = pm(t, r, e);
    if (i)
      return [i];
  }
  if (r?.uri === "http://schemas.openxmlformats.org/drawingml/2006/diagram") {
    const i = Sm(t, r, e);
    if (i.length)
      return i;
  }
  const n = Mr(t["p:nvGraphicFramePr"]?.["p:cNvPr"]?.["a:hlinkClick"], e), o = {
    id: Ce("unsupported"),
    name: Ke(t, ["p:nvGraphicFramePr", "p:cNvPr"]) ?? "graphic-frame",
    kind: "unsupported",
    unsupportedType: "graphicFrame",
    label: "Unsupported graphic frame",
    transform: We(t["p:xfrm"], e.group).transform,
    fill: { type: "none" },
    order: Ge(t, e.orderedNodeOrders),
    groupPath: [...e.group.groupPath],
    ...n
  };
  return e.warnings.push(`Unsupported graphic frame ${o.name ?? o.id}.`), [
    {
      item: o,
      hasTransform: !0,
      hasText: !1,
      hasFill: !1,
      hasLine: !1
    }
  ];
}
function hm(t, e, r) {
  const n = e["mc:AlternateContent"], o = Tt(e["p:oleObj"]) ?? Tt(n?.["mc:Fallback"]?.["p:oleObj"]) ?? Rt(n?.["mc:Choice"]).map((g) => Tt(g["p:oleObj"])).find(Boolean);
  if (!o) return;
  const i = Ke(t, ["p:nvGraphicFramePr", "p:cNvPr"]), a = typeof o.name == "string" && o.name.trim() ? o.name.trim() : i, s = typeof o["r:id"] == "string" ? r.relationships[o["r:id"]] : void 0, c = o["p:link"] !== void 0 || !!(s && !Sn(s)), l = !c && s && z0.has(s.type) && r.zip.file(s.target) ? s.target : void 0;
  !c && o["r:id"] && !l && r.warnings.push(`Unable to find embedded object ${a ?? ""} in ${r.slidePath}.`);
  const d = Tt(o["p:pic"]), u = po(
    d?.["p:blipFill"]?.["a:blip"]?.["r:embed"],
    H0,
    r,
    `preview image for embedded object ${a ?? ""}`
  ), f = We(t["p:xfrm"], r.group), h = d && !f.hasTransform ? We(d["p:spPr"]?.["a:xfrm"], r.group) : void 0, m = h?.hasTransform ? h.transform : f.transform;
  return { item: {
    id: Ce("ole"),
    name: a,
    kind: "ole",
    linked: c,
    attachmentId: l,
    posterMediaId: u,
    programId: typeof o.progId == "string" ? o.progId : void 0,
    transform: m,
    fill: { type: "none" },
    crop: ka(d?.["p:blipFill"]?.["a:srcRect"]),
    opacity: _a(Tt(d?.["p:blipFill"]?.["a:blip"])),
    order: Ge(t, r.orderedNodeOrders),
    groupPath: [...r.group.groupPath]
  }, hasTransform: f.hasTransform || !!h?.hasTransform, hasText: !1, hasFill: !1, hasLine: !1 };
}
function pm(t, e, r) {
  const n = e["c:chart"]?.["r:id"], o = typeof n == "string" ? r.relationships[n] : void 0;
  if (!o || o.type !== Yt.chart)
    return;
  const i = r.chartSpaces[o.target], a = i?.node, s = a?.["c:chart"], c = s?.["c:plotArea"], l = Rt(c?.["c:barChart"])[0], d = Rt(c?.["c:pieChart"])[0], u = Rt(c?.["c:doughnutChart"])[0], f = Rt(c?.["c:lineChart"])[0], h = Rt(c?.["c:areaChart"]), m = Rt(c?.["c:scatterChart"]), p = Rt(c?.["c:bubbleChart"]), g = l ?? d ?? u ?? f ?? h[0] ?? m[0] ?? p[0], v = String(l?.["c:barDir"]?.val ?? "col");
  if (!s || !c || !g || l && !["col", "bar"].includes(v))
    return;
  const x = l ? v === "bar" ? "bar" : "column" : d ? "pie" : u ? "doughnut" : f ? "line" : h.length ? "area" : m.length ? "scatter" : "bubble", y = x === "scatter" || x === "bubble", S = p.length ? "c:bubbleChart" : x === "scatter" ? "c:scatterChart" : void 0;
  if (S && (m.length + p.length !== 1 || Object.keys(c).some((_) => _.endsWith("Chart") && _ !== S)))
    return;
  const F = String(g["c:bubbleScale"]?.val ?? "").trim(), k = x === "bubble" ? {
    scale: /^\d+%?$/.test(F) ? ae(Number(F.replace(/%$/, "")), 0, 300) : 100,
    sizeRepresents: g["c:sizeRepresents"]?.val === "w" ? "width" : "area",
    showNegative: g["c:showNegBubbles"] !== void 0 && !["0", "false"].includes(String(g["c:showNegBubbles"]?.val))
  } : void 0, M = g["c:grouping"]?.val, C = (_) => {
    const pt = _["c:grouping"]?.val;
    return pt == null || ["standard", "stacked", "percentStacked"].includes(pt);
  };
  if ((x === "line" || x === "area") && !C(g))
    return;
  const R = x === "pie" || x === "doughnut", N = Rt(c["c:barChart"]), T = Rt(c["c:lineChart"]), q = N.filter((_) => (_["c:barDir"]?.val ?? "col") === "col"), z = [
    ...h.filter(C).map((_) => ({ node: _, type: "area" })),
    ...q.map((_) => ({ node: _, type: "column" })),
    ...T.filter(C).map((_) => ({ node: _, type: "line" }))
  ], X = z.length === h.length + N.length + T.length && Object.keys(c).every((_) => !_.endsWith("Chart") || ["c:areaChart", "c:barChart", "c:lineChart"].includes(_)), Z = X && z.length > 1 && (x === "column" || x === "line" || x === "area");
  if (x === "area" && !X) return;
  const ot = Z ? z : [{ node: g, type: x }], K = ot.some((_) => _.type === "area"), J = ot.flatMap(({ node: _, type: pt }, At) => {
    const b = Rt(_["c:ser"]).slice(0, pt === "pie" ? 1 : void 0);
    return (pt === "doughnut" || pt === "line" || pt === "area" || y) && b.sort((lt, ut) => Pn(lt) - Pn(ut)), b.map((lt) => ({ seriesNode: lt, plot: At }));
  });
  Z && J.sort((_, pt) => Pn(_.seriesNode) - Pn(pt.seriesNode));
  const P = Or(a?.["c:txPr"], r), Y = J.map(({ seriesNode: _, plot: pt }, At) => mm(_, ot[pt].node, ot[pt].type, At, r, P)), O = s["c:dispBlanksAs"]?.val ?? (K ? "zero" : void 0);
  if (!Y.some((_) => {
    const pt = (At) => (_.values[At] != null || O === "zero") && (_.xValues === void 0 || _.xValues[At] != null);
    return k ? _.bubbleSizes?.some((At, b) => At != null && pt(b)) : _.values.some((At, b) => y ? pt(b) : At != null);
  }))
    return;
  const $ = Rt(c["c:valAx"]), ht = Rt(c["c:catAx"]), st = y || R ? [] : Rt(c["c:dateAx"]), yt = st.length ? [...ht, ...st] : ht, vt = ot.map(({ node: _ }) => si(_, $)), kt = y ? vd(g, $) : [], I = kt.length ? kt : $, H = y ? I.find((_) => ["b", "t"].includes(_["c:axPos"]?.val)) ?? I[0] : void 0, U = y ? I.find((_) => _ !== H && ["l", "r"].includes(_["c:axPos"]?.val)) ?? I.find((_) => _ !== H) : void 0;
  if (y && [H, U].some((_) => _?.["c:scaling"]?.["c:logBase"] !== void 0 && bd(_) === void 0))
    return;
  const gt = [...new Set(vt.filter((_) => _ !== void 0))];
  if (Z && gt.length > 2) return;
  const D = y ? U : Z ? gt.find((_) => _["c:axPos"]?.val === "l") ?? gt[0] ?? $[0] : vt[0] ?? $[0], mt = Z ? gt.find((_) => _ !== D) : void 0, W = Math.max(0, vt.indexOf(D)), V = si(ot[W].node, yt) ?? yt[0], rt = (J.find((_) => _.plot === W && _.seriesNode["c:cat"] != null) ?? J.find((_) => _.seriesNode["c:cat"] != null))?.seriesNode["c:cat"], St = We(t["p:xfrm"], r.group), xt = Mr(t["p:nvGraphicFramePr"]?.["p:cNvPr"]?.["a:hlinkClick"], r), Ct = i?.orderedChart, Dt = Ct ? Kt(Ct, "c:plotArea") : void 0, It = Mi(s["c:title"], Ct, r, P), { rotation: Pt, verticalText: Lt, overlay: Ht, position: Wt } = It ?? {}, $t = Dt ? nr(Dt, "c:valAx") : [], Bt = Dt ? nr(Dt, "c:dateAx") : [], wt = Dt ? nr(Dt, "c:catAx") : [], A = V && (st.includes(V) ? Bt[st.indexOf(V)] : wt[ht.indexOf(V)]), j = V && st.includes(V) ? Zs(V, A, rt, a?.["c:date1904"], r, P) : void 0, ct = j ? j.serials.map((_) => _ == null ? "" : fa(_, j)) : Fd(rt), nt = Z ? z.map(({ node: _, type: pt }, At) => {
    const b = si(_, yt), lt = b && b !== V, ut = lt ? st.indexOf(b) : -1, E = ut >= 0 ? J.find((at) => at.plot === At && at.seriesNode["c:cat"] != null)?.seriesNode["c:cat"] : void 0, G = ut >= 0 && b ? Zs(
      b,
      Bt[ut],
      E,
      a?.["c:date1904"],
      r,
      P
    ) : void 0;
    return {
      chartType: pt,
      grouping: Qs(_["c:grouping"]?.val),
      seriesIndices: J.flatMap((at, Nt) => at.plot === At ? [Nt] : []),
      gapWidth: pt === "column" ? he(_["c:gapWidth"]?.val) : void 0,
      secondaryAxis: mt !== void 0 && vt[At] === mt,
      reversedCategories: b ? b["c:scaling"]?.["c:orientation"]?.val === "maxMin" : void 0,
      ...lt && (G || j) ? { dateAxis: G ?? null } : {}
    };
  }) : void 0, B = s["c:legend"], it = {
    id: Ce("chart"),
    name: Ke(t, ["p:nvGraphicFramePr", "p:cNvPr"]) ?? "chart",
    kind: "chart",
    chartType: Z ? "combo" : x,
    grouping: Qs(M),
    firstSliceAngle: R ? he(g["c:firstSliceAng"]?.val) ?? 0 : void 0,
    ...x === "doughnut" ? { holeSize: ae(he(g["c:holeSize"]?.val) ?? 50, 1, 90) } : {},
    ...k ? { bubble: k } : {},
    ...Z || x === "line" || K || y ? { displayBlanksAs: O === "span" || O === "zero" ? O : "gap" } : {},
    title: It?.text,
    titleStyle: It?.textStyle,
    titleLines: It?.lines,
    ...Pt !== void 0 || Lt || Ht || Wt ? { titleLayout: { rotation: Pt, verticalText: Lt, overlay: Ht, position: Wt } } : {},
    categories: ct,
    series: Y,
    textStyle: P,
    gapWidth: l ? he(l["c:gapWidth"]?.val) : void 0,
    categoryAxis: V ? {
      reversed: V["c:scaling"]?.["c:orientation"]?.val === "maxMin",
      ...Sa(V) ? { hidden: !0 } : {},
      title: j?.title ?? Mi(V["c:title"], A, r, P),
      textStyle: j?.textStyle ?? Or(V["c:txPr"], r, P),
      line: j ? j.line : Fr(V["c:spPr"]?.["a:ln"], r),
      ...j ? { date: j } : {}
    } : void 0,
    legendPosition: bm(B),
    legendStyle: Or(B?.["c:txPr"], r, P),
    valueAxis: Wn(D, $t[D ? $.indexOf(D) : -1], r, P),
    ...H ? { xValueAxis: Wn(H, $t[$.indexOf(H)], r, P) } : {},
    ...Z ? { plotGroups: nt, secondaryValueAxis: Wn(
      mt,
      $t[mt ? $.indexOf(mt) : -1],
      r,
      P
    ) } : {},
    transform: St.transform,
    fill: { type: "none" },
    order: Ge(t, r.orderedNodeOrders),
    groupPath: [...r.group.groupPath],
    ...xt
  };
  return {
    item: it,
    hasTransform: St.hasTransform,
    hasText: !!it.title,
    hasFill: !1,
    hasLine: !1
  };
}
function si(t, e) {
  return vd(t, e)[0];
}
function vd(t, e) {
  const r = Rt(t["c:axId"]).map((n) => n.val);
  return e.filter((n) => n["c:axId"]?.val != null && r.includes(n["c:axId"].val));
}
function Sa(t) {
  return t["c:delete"] !== void 0 && !["0", "false"].includes(String(t["c:delete"]?.val));
}
function bd(t) {
  const e = he(t?.["c:scaling"]?.["c:logBase"]?.val);
  return e !== void 0 && e >= 2 && e <= 1e3 ? e : void 0;
}
function Wn(t, e, r, n) {
  if (!t) return;
  const o = t["c:crosses"]?.val, i = t["c:crossBetween"]?.val, a = he(t["c:crossesAt"]?.val) ?? (o === "min" || o === "max" ? o : void 0), s = t["c:tickLblPos"]?.val, c = t["c:majorTickMark"]?.val, l = t["c:minorTickMark"]?.val, d = bd(t);
  return {
    min: he(t["c:scaling"]?.["c:min"]?.val),
    max: he(t["c:scaling"]?.["c:max"]?.val),
    majorUnit: he(t["c:majorUnit"]?.val),
    ...d !== void 0 ? { logBase: d } : {},
    ...i === "between" || i === "midCat" ? { crossBetween: i } : {},
    ...a !== void 0 ? { crossesAt: a } : {},
    ...["none", "low", "high", "nextTo"].includes(s) ? { tickLabelPosition: s } : {},
    ...["none", "in", "out", "cross"].includes(c) ? { majorTickMark: c } : {},
    ...["none", "in", "out", "cross"].includes(l) ? { minorTickMark: l } : {},
    formatCode: typeof t["c:numFmt"]?.formatCode == "string" ? t["c:numFmt"].formatCode : void 0,
    title: Mi(t["c:title"], e, r, n),
    textStyle: Or(t["c:txPr"], r, n),
    line: Fr(t["c:spPr"]?.["a:ln"], r),
    majorGridline: Fr(t["c:majorGridlines"]?.["c:spPr"]?.["a:ln"], r),
    ...Sa(t) ? { hidden: !0 } : {},
    ...t["c:scaling"]?.["c:orientation"]?.val === "maxMin" ? { reversed: !0 } : {},
    ...t["c:majorGridlines"] !== void 0 ? { showMajorGridlines: !0 } : {},
    ...t["c:minorGridlines"] !== void 0 ? {
      showMinorGridlines: !0,
      minorGridline: Fr(t["c:minorGridlines"]?.["c:spPr"]?.["a:ln"], r)
    } : {}
  };
}
function Zs(t, e, r, n, o, i) {
  const a = n !== void 0 && !["0", "false"].includes(String(n.val)), s = qn(r).map((h) => h != null && Si(h, a) ? h : null);
  if (!s.some((h) => h != null)) return;
  const c = Wn(t, e, o, i), l = (h) => h === "days" || h === "months" || h === "years" ? h : void 0, d = rn(Aa(r)?.["c:formatCode"]), u = !["0", "false"].includes(String(t["c:numFmt"]?.sourceLinked)), f = c.formatCode && (c.formatCode !== "General" || !u) ? c.formatCode : d === "General" ? void 0 : d;
  return {
    ...c,
    formatCode: f,
    serials: s,
    date1904: a,
    baseTimeUnit: l(t["c:baseTimeUnit"]?.val),
    majorTimeUnit: l(t["c:majorTimeUnit"]?.val),
    minorUnit: he(t["c:minorUnit"]?.val),
    minorTimeUnit: l(t["c:minorTimeUnit"]?.val)
  };
}
function Pn(t) {
  return he(t["c:order"]?.val) ?? Number.MAX_SAFE_INTEGER;
}
function mm(t, e, r, n, o, i) {
  const a = r === "pie" || r === "doughnut", s = r === "scatter", c = r === "bubble", l = r === "area", d = s || c, u = e["c:scatterStyle"]?.val ?? "marker", f = s && (u === "smooth" || u === "smoothMarker"), h = s ? ["marker", "lineMarker", "smoothMarker"].includes(u) : e["c:marker"] !== void 0 && !["0", "false"].includes(String(e["c:marker"]?.val)), { fill: m, hasFill: p } = De(t["c:spPr"], o.theme, o.colorMap), g = qn(t[d ? "c:yVal" : "c:val"]), v = c ? qn(t["c:bubbleSize"]) : void 0, x = r === "line" || l || d ? t["c:spPr"]?.["a:ln"] : void 0, y = Fr(x, o), S = c || l ? void 0 : y?.color, F = (K) => Jc(`accent${K % 6 + 1}`, o.theme.colors, o.colorMap), k = S ?? uo(m) ?? F(n), M = S ? y?.alpha : c && p && m.type === "none" ? 0 : fo(m), C = e["c:varyColors"], R = C === void 0 ? a : !["0", "false"].includes(String(C?.val)), N = Rt(t["c:dPt"]), T = R && (a || !p), z = (a ? g : c && (T || N.length) ? v : void 0)?.map((K, J) => ({ color: T ? F(J) : k, alpha: M }));
  for (const K of N) {
    const J = he(K["c:idx"]?.val);
    if (J == null || !Number.isInteger(J) || !z?.[J])
      continue;
    const P = De(K["c:spPr"], o.theme, o.colorMap), Y = c ? Fr(K["c:spPr"]?.["a:ln"], o) : void 0;
    if (P.hasFill || Y !== void 0) {
      const O = z[J];
      z[J] = {
        color: uo(P.fill) ?? O.color,
        alpha: P.hasFill ? P.fill.type === "none" ? 0 : fo(P.fill) : O.alpha,
        ...Y !== void 0 ? { line: Y } : O.line !== void 0 ? { line: O.line } : {}
      };
    }
  }
  const X = t["c:dLbls"], Z = e["c:dLbls"], ot = he(t["c:idx"]?.val);
  return {
    name: Sd(t["c:tx"]) ?? `Series ${n + 1}`,
    ...ot !== void 0 ? { sourceIndex: ot } : {},
    values: g,
    ...d && t["c:xVal"] !== void 0 ? { xValues: qn(t["c:xVal"]) } : {},
    ...c ? { bubbleSizes: v, line: y } : {},
    ...l ? { line: y, ...p ? { fill: m } : {} } : {},
    color: k,
    alpha: M,
    ...r === "line" || s ? {
      line: y === void 0 && s && !["line", "lineMarker", "smooth", "smoothMarker"].includes(u) ? null : y,
      smooth: t["c:smooth"] === void 0 ? f : !["0", "false"].includes(String(t["c:smooth"]?.val)),
      marker: gm(t["c:marker"], h, o)
    } : {},
    pointStyles: z,
    dataLabels: X || Z ? {
      showValue: ["1", "true"].includes(String(X?.["c:showVal"]?.val ?? Z?.["c:showVal"]?.val ?? "0")),
      position: X?.["c:dLblPos"]?.val ?? Z?.["c:dLblPos"]?.val,
      formatCode: X?.["c:numFmt"]?.formatCode ?? Z?.["c:numFmt"]?.formatCode,
      textStyle: Or(X?.["c:txPr"], o, Or(Z?.["c:txPr"], o, i))
    } : void 0
  };
}
function gm(t, e, r) {
  const n = t?.["c:symbol"]?.val;
  if (n === "none" || !t && !e) return;
  const { fill: o, hasFill: i } = De(t?.["c:spPr"], r.theme, r.colorMap);
  return {
    // shortcut: other marker symbols use a circle until their outlines are supported.
    symbol: n === "diamond" || n === "square" || n === "triangle" ? n : "circle",
    size: kn(ae(he(t?.["c:size"]?.val) ?? 5, 2, 72)),
    fill: i ? o.type === "none" ? "none" : uo(o) : void 0,
    alpha: fo(o),
    line: Fr(t?.["c:spPr"]?.["a:ln"], r)
  };
}
function wd(t, e) {
  if (!t) return [];
  const r = t["a:lstStyle"], n = r?.["a:defPPr"]?.["a:defRPr"], o = r?.["a:lvl1pPr"]?.["a:defRPr"], i = Rt(t["a:p"])[0], a = e === void 0 ? i?.["a:pPr"]?.["a:defRPr"] ?? i?.["a:endParaRPr"] : e;
  return [n, o, a];
}
function Fa(t, e, r = {}, n) {
  return wd(t, n).reduce(
    (o, i) => i ? Xe(o, An(i, e, void 0, !1)) : o,
    { ...r }
  );
}
const ym = [
  ["latin", "a:latin", void 0],
  ["eastAsia", "a:ea", /^(zh|ja|ko)(-|$)/i],
  ["complex", "a:cs", /^(ar|fa|ur|he|hi|mr|ne|th|bn|pa|ta|te|ml|kn|gu|or|si|km|lo|my|bo|mn)(-|$)/i]
];
function Or(t, e, r = {}) {
  const { scriptFonts: n, ...o } = r, i = Fa(t, e, o), a = wd(t), s = {};
  for (const [c, l, d] of ym) {
    let u = n?.[c]?.fontFamily;
    for (const f of a) {
      const h = f?.[l]?.typeface;
      if (typeof h != "string" || !h.trim()) continue;
      const m = d ? [f?.lang, f?.altLang].find((p) => typeof p == "string" && d.test(p)) : void 0;
      u = xm(h, e.theme, m);
    }
    u && (s[c] = { fontFamily: u, bold: i.bold, italic: i.italic });
  }
  return s.latin && (i.fontFamily = s.latin.fontFamily), Object.keys(s).length ? { ...i, scriptFonts: s } : i;
}
function xm(t, e, r) {
  const n = /^\+m([jn])-(?:ea|cs)$/i.exec(t.trim());
  if (n && r && typeof Intl.Locale == "function")
    try {
      const o = new Intl.Locale(r).maximize().script, i = n[1].toLowerCase() === "j" ? e.fonts.majorScripts : e.fonts.minorScripts;
      if (o && i?.[o]) return i[o];
    } catch {
    }
  return Eo(t, e, r);
}
function Mi(t, e, r, n) {
  if (!t) return;
  const o = t["c:tx"], i = o?.["c:rich"];
  let a = e;
  for (const F of ["c:title", "c:tx", "c:rich"]) {
    if (!a) break;
    a = Kt(a, F);
  }
  const { scriptFonts: s, ...c } = n, l = Fa(t["c:txPr"], r, c), d = vm(i, a ? nr(a, "a:p") : [], r, l), u = d?.map((F) => F.map((k) => k.text).join("")).join(`
`).trim() || Sd(o);
  if (!u) return;
  const f = d ?? (/[\r\n]/.test(u) ? u.split(/\r\n?|\n/).map((F) => F ? [{ text: F }] : []) : void 0), h = { ...t["c:txPr"]?.["a:bodyPr"], ...i?.["a:bodyPr"] }, { vert: m } = h, p = he(h.rot), g = m === "vert" ? 90 : m === "vert270" ? -90 : m === "horz" ? 0 : void 0, v = m === "eaVert" || m === "mongolianVert" || m === "wordArtVert" || m === "wordArtVertRtl" ? m : void 0, x = t["c:layout"]?.["c:manualLayout"], y = Ks(x?.["c:x"]?.val, x?.["c:xMode"]?.val), S = Ks(x?.["c:y"]?.val, x?.["c:yMode"]?.val);
  return {
    text: u,
    lines: f,
    textStyle: l,
    ...y || S ? { position: { x: y, y: S } } : {},
    ...v ? { verticalText: v } : {},
    ...p !== void 0 || g !== void 0 ? { rotation: wn(p ?? 0) + (g ?? 0) } : {},
    ...t["c:overlay"] !== void 0 && !["0", "false"].includes(String(t["c:overlay"]?.val)) ? { overlay: !0 } : {}
  };
}
function Ks(t, e) {
  if (t == null || typeof t == "string" && !t.trim()) return;
  const r = he(t), n = e ?? "factor";
  return n !== "edge" && n !== "factor" ? void 0 : r !== void 0 && r >= (n === "edge" ? 0 : -1) && r <= 1 ? { mode: n, value: r } : void 0;
}
function vm(t, e, r, n) {
  const o = [];
  return Rt(t?.["a:p"]).forEach((i, a) => {
    const s = Fa(t, r, n, i["a:pPr"]?.["a:defRPr"] ?? null), c = e[a] ? Bd(i, e[a], r, s, !1) : Pd(i, r, s, !1);
    let l = [];
    for (const d of c)
      d.text === `
` ? (o.push(l), l = []) : d.text && l.push(d);
    o.push(l);
  }), o.some((i) => i.length) ? o : void 0;
}
function Fr(t, e) {
  if (!t) return;
  const { line: r } = Gr(t, e.theme, e.colorMap);
  return r && t.w === void 0 && (r.width = void 0), r ?? null;
}
function Sd(t) {
  if (!t)
    return;
  const e = rn(t["c:v"])?.trim();
  if (e) return e;
  const r = Rt(t["c:rich"]?.["a:p"]).flatMap((o) => [
    ...Rt(o["a:r"]).map((i) => rn(i?.["a:t"]) ?? ""),
    ...Rt(o["a:fld"]).map((i) => rn(i?.["a:t"]) ?? "")
  ]).join("").trim();
  return r || Fd(t).find((o) => o.trim())?.trim();
}
function Fd(t) {
  const e = Aa(t);
  return Ad(e).map((r) => r ?? "");
}
function qn(t) {
  const e = Aa(t);
  return Ad(e).map((r) => {
    if (r == null || r.trim() === "")
      return null;
    const n = Number(r);
    return Number.isFinite(n) ? n : null;
  });
}
function Aa(t) {
  if (t)
    return t["c:strRef"]?.["c:strCache"] ?? t["c:numRef"]?.["c:numCache"] ?? t["c:strLit"] ?? t["c:numLit"];
}
function Ad(t) {
  if (!t)
    return [];
  const e = Rt(t["c:pt"]), r = Math.max(
    0,
    Mt(t["c:ptCount"]?.val, 0),
    ...e.map((o) => Mt(o?.idx, -1) + 1)
  ), n = Array(r).fill(null);
  for (const o of e) {
    const i = Mt(o?.idx, -1);
    i >= 0 && i < n.length && (n[i] = o?.["c:v"] == null ? null : String(o["c:v"]));
  }
  return n;
}
function he(t) {
  const e = Number(t);
  return Number.isFinite(e) ? e : void 0;
}
function Qs(t) {
  switch (String(t ?? "clustered")) {
    case "stacked":
      return "stacked";
    case "percentStacked":
      return "percentStacked";
    default:
      return "clustered";
  }
}
function bm(t) {
  if (!t || Sa(t))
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
function wm(t, e) {
  const r = t["a:graphic"]?.["a:graphicData"]?.["a:tbl"], n = Tt(r?.["a:tblPr"]), o = n?.rtl === "on" || be(n?.rtl), i = We(t["p:xfrm"], e.group), a = Mr(t["p:nvGraphicFramePr"]?.["p:cNvPr"]?.["a:hlinkClick"], e), s = Rt(r["a:tblGrid"]?.["a:gridCol"]).map((h) => jt(Mt(h.w, 0))), c = Rt(r["a:tr"]), l = c.map((h) => jt(Mt(h.h, 0))), d = Jm(n, e.tableStyles), u = [];
  return c.forEach((h, m) => {
    let p = 0;
    for (const g of Rt(h["a:tc"])) {
      const v = Tt(g["a:tcPr"]), x = Math.max(1, Mt(g.rowSpan ?? v?.rowSpan, 1)), y = Math.max(1, Mt(g.gridSpan ?? v?.gridSpan, 1)), S = be(g.hMerge ?? v?.hMerge) || be(g.vMerge ?? v?.vMerge), F = p === 0, k = p + y >= s.length, M = {
        top: m === 0,
        right: o ? F : k,
        bottom: m + x >= c.length,
        left: o ? k : F
      }, C = jd(g["a:txBody"]), R = og(
        d,
        n,
        m,
        p,
        M,
        k,
        e,
        C
      ), N = Hm(e.textStyles.other, R.textStyle?.paragraphAlign), T = Xe(
        $d(N, 0).run,
        R.textStyle?.run ?? {}
      ), q = De(v, e.theme, e.colorMap, void 0, e), z = fg(v, e.theme, e.colorMap), X = Rd(
        g["a:txBody"],
        e,
        void 0,
        R.textStyle?.run ?? {},
        void 0,
        N
      ), Z = X.styleFlags.verticalAlign || v?.anchor != null, ot = ug(
        lg(
          dg(
            X.frame ?? Od(e.theme, T, C),
            v
          ),
          T
        ),
        Z
      );
      u.push({
        row: m,
        column: p,
        rowSpan: x,
        colSpan: y,
        isMergedContinuation: S,
        fill: q.hasFill ? q.fill : R.fill ?? { type: "none" },
        borders: Wd(R.borders, z),
        textFrame: ot
      }), p += y > 1 || S ? 1 : y;
    }
  }), {
    item: {
      id: Ce("table"),
      name: Ke(t, ["p:nvGraphicFramePr", "p:cNvPr"]) ?? "table",
      kind: "table",
      transform: i.transform,
      fill: { type: "none" },
      order: Ge(t, e.orderedNodeOrders),
      groupPath: [...e.group.groupPath],
      ...a,
      columns: s,
      rows: l,
      ...o ? { rightToLeft: !0 } : {},
      cells: u
    },
    hasTransform: i.hasTransform,
    hasText: u.some((h) => ir(h.textFrame)),
    hasFill: !1,
    hasLine: !1
  };
}
function Sm(t, e, r) {
  const n = e["dgm:relIds"], o = typeof n?.["r:dm"] == "string" ? String(n["r:dm"]) : void 0;
  if (!o)
    return [];
  const i = r.relationships[o];
  if (!i || i.type !== Yt.diagramData)
    return [];
  const a = r.diagramDataModels[i.target], s = kd(a);
  if (!s)
    return [];
  const c = r.relationships[s];
  if (!c || c.type !== Yt.diagramDrawing)
    return [];
  const l = r.diagramDrawings[c.target];
  if (!l)
    return [];
  const d = Ge(t, r.orderedNodeOrders), u = Ke(t, ["p:nvGraphicFramePr", "p:cNvPr"]) ?? Ce("diagram"), f = {
    ...r,
    inDiagram: !0,
    orderedTextFrames: Ao(l.ordered),
    orderedShapeNodes: ko(l.ordered),
    orderedNodeOrders: _o(l.ordered),
    group: Cd(t["p:xfrm"], r.group, u)
  };
  return Fn(l.tree, f).map((h, m) => ({
    ...h,
    item: {
      ...h.item,
      order: d + m / 1e3
    }
  }));
}
async function Fm(t, e) {
  const r = {}, n = {}, o = Object.values(e).filter((i) => i.type === Yt.diagramData);
  for (const i of o) {
    if (!(i.target in r)) {
      const u = await Xr(t, i.target);
      r[i.target] = u?.["dgm:dataModel"] ?? null;
    }
    const a = kd(r[i.target]);
    if (!a)
      continue;
    const s = e[a];
    if (!s || s.type !== Yt.diagramDrawing || s.target in n)
      continue;
    const { xml: c, ordered: l } = await Wr(t, s.target), d = Tt(Tt(c?.["dsp:drawing"])?.["dsp:spTree"]);
    n[s.target] = d ? {
      tree: co(d, "dsp:", "p:"),
      ordered: co(l, "dsp:", "p:")
    } : null;
  }
  return {
    dataModels: r,
    drawings: n
  };
}
async function Am(t, e) {
  const r = {}, n = Object.values(e).filter((o) => o.type === Yt.chart);
  for (const o of n) {
    const { xml: i, ordered: a } = await Wr(t, o.target), s = i?.["c:chartSpace"];
    if (!s) {
      r[o.target] = null;
      continue;
    }
    const c = a ? Kt(a, "c:chartSpace") : void 0;
    r[o.target] = { node: s, orderedChart: c ? Kt(c, "c:chart") : void 0 };
  }
  return r;
}
function kd(t) {
  const e = _d(t, "dsp:dataModelExt");
  return typeof e?.relId == "string" ? String(e.relId) : void 0;
}
function _d(t, e) {
  if (!t || typeof t != "object")
    return;
  if (!Array.isArray(t) && e in t)
    return Tt(t[e]);
  const r = Array.isArray(t) ? t : Object.values(t);
  for (const n of r) {
    const o = _d(n, e);
    if (o)
      return o;
  }
}
function fr(t, e) {
  return {
    a: t.a * e.a + t.c * e.b,
    b: t.b * e.a + t.d * e.b,
    c: t.a * e.c + t.c * e.d,
    d: t.b * e.c + t.d * e.d,
    e: t.a * e.e + t.c * e.f + t.e,
    f: t.b * e.e + t.d * e.f + t.f
  };
}
function In(t, e) {
  return { a: 1, b: 0, c: 0, d: 1, e: t, f: e };
}
function km(t, e) {
  return { a: t, b: 0, c: 0, d: e, e: 0, f: 0 };
}
function _m(t, e) {
  return {
    a: t ? -1 : 1,
    b: 0,
    c: 0,
    d: e ? -1 : 1,
    e: 0,
    f: 0
  };
}
function Mm(t) {
  const e = t * Math.PI / 180, r = Math.cos(e), n = Math.sin(e);
  return {
    a: r,
    b: n,
    c: -n,
    d: r,
    e: 0,
    f: 0
  };
}
function Md(t, e, r) {
  return {
    x: t.a * e + t.c * r + t.e,
    y: t.b * e + t.d * r + t.f
  };
}
function co(t, e, r) {
  if (Array.isArray(t))
    return t.map((i) => co(i, e, r));
  if (!t || typeof t != "object")
    return t;
  const n = t, o = {};
  for (const [i, a] of Object.entries(n)) {
    const s = i.startsWith(e) ? `${r}${i.slice(e.length)}` : i;
    o[s] = co(a, e, r);
  }
  return o;
}
function We(t, e) {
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
  const r = t["a:off"] ?? t.off, n = t["a:ext"] ?? t.ext, o = jt(Mt(r?.x, 0)), i = jt(Mt(r?.y, 0)), a = jt(Mt(n?.cx, 0)), s = jt(Mt(n?.cy, 0)), c = a * e.scaleX, l = s * e.scaleY, d = Md(e.matrix, o + a / 2, i + s / 2);
  return {
    transform: {
      x: d.x - c / 2,
      y: d.y - l / 2,
      width: c,
      height: l,
      rotation: wn(Mt(t.rot, 0)) + e.rotation,
      flipH: t.flipH === "1" !== e.flipH,
      flipV: t.flipV === "1" !== e.flipV
    },
    hasTransform: !0
  };
}
function Cd(t, e, r) {
  return Ed(t, e, r, !0);
}
function Ed(t, e, r, n = !0) {
  if (!t)
    return {
      ...e,
      groupPath: n && r ? [...e.groupPath, r] : [...e.groupPath]
    };
  const o = t["a:off"], i = t["a:ext"], a = t["a:chOff"], s = t["a:chExt"], c = jt(Mt(o?.x, 0)), l = jt(Mt(o?.y, 0)), d = i ? jt(Mt(i.cx, 0)) : void 0, u = i ? jt(Mt(i.cy, 0)) : void 0, f = a ? jt(Mt(a.x, 0)) : 0, h = a ? jt(Mt(a.y, 0)) : 0, m = s ? jt(Mt(s.cx, 0)) : d, p = s ? jt(Mt(s.cy, 0)) : u, g = d === void 0 || m === void 0 || m === 0 ? 1 : d / m, v = u === void 0 || p === void 0 || p === 0 ? 1 : u / p, x = wn(Mt(t.rot, 0)), y = t.flipH === "1", S = t.flipV === "1", F = c + (d ?? 0) / 2, k = l + (u ?? 0) / 2, M = fr(
    fr(
      fr(
        fr(
          fr(In(F, k), Mm(x)),
          _m(y, S)
        ),
        In(-F, -k)
      ),
      In(c, l)
    ),
    fr(km(g, v), In(-f, -h))
  ), C = fr(e.matrix, M), R = Md(C, 0, 0);
  return {
    offsetX: R.x,
    offsetY: R.y,
    scaleX: e.scaleX * g,
    scaleY: e.scaleY * v,
    rotation: e.rotation + x,
    flipH: e.flipH !== y,
    flipV: e.flipV !== S,
    matrix: C,
    fill: e.fill,
    groupPath: n && r ? [...e.groupPath, r] : [...e.groupPath]
  };
}
function Td(t) {
  return {
    relationships: t.relationships,
    warnings: t.warnings,
    slidePath: t.slidePath,
    groupFill: t.group.fill ? pe(t.group.fill) : void 0
  };
}
function Ld(t, e) {
  const r = De(t, e.theme, e.colorMap, void 0, Td(e));
  return r.hasFill ? pe(r.fill) : e.group.fill ? pe(e.group.fill) : void 0;
}
function De(t, e, r, n, o) {
  if (!t)
    return {
      fill: { type: "none" },
      hasFill: !1
    };
  if (t["a:grpFill"] !== void 0)
    return {
      fill: o?.groupFill ? pe(o.groupFill) : { type: "none" },
      hasFill: !0
    };
  if (t["a:noFill"] !== void 0)
    return {
      fill: { type: "none" },
      hasFill: !0
    };
  const i = t["a:solidFill"];
  if (i) {
    const l = we(i, e, r, n);
    return {
      fill: {
        type: "solid",
        color: l.color,
        alpha: l.alpha
      },
      hasFill: !0
    };
  }
  const a = t["a:blipFill"];
  if (a) {
    const l = Em(a, o);
    if (l)
      return {
        fill: l,
        hasFill: !0
      };
  }
  const s = t["a:pattFill"];
  if (s) {
    const l = Tm(s, e, r, n);
    if (l)
      return {
        fill: l,
        hasFill: !0
      };
  }
  const c = t["a:gradFill"];
  if (c) {
    const l = Lm(c, e, r, n);
    if (l)
      return {
        fill: l,
        hasFill: !0
      };
  }
  return {
    fill: { type: "none" },
    hasFill: !1
  };
}
function Gr(t, e, r, n) {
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
  const o = De(t, e, r, n);
  return {
    line: {
      color: uo(o.fill),
      alpha: fo(o.fill),
      width: jt(Mt(t.w, 0)),
      dash: t["a:prstDash"]?.val ? String(t["a:prstDash"].val) : void 0,
      compound: mg(t.cmpd),
      lineCap: pg(t.cap),
      lineJoin: gg(t),
      miterLimit: yg(t),
      headEnd: cc(t["a:headEnd"]?.type),
      tailEnd: cc(t["a:tailEnd"]?.type)
    },
    hasLine: !0
  };
}
function lo(t, e, r) {
  if (r) {
    if (!t)
      return;
    if (!e)
      return t;
    const n = { ...e };
    for (const [o, i] of Object.entries(t))
      i !== void 0 && (n[String(o)] = i);
    return n;
  }
  return e;
}
function Co(t, e, r, n) {
  const o = t?.["a:effectLst"]?.["a:outerShdw"] ?? t?.["a:outerShdw"];
  if (!o)
    return;
  const i = we(o, e, r, n), a = wn(Mt(o.dir, 0)), s = jt(Mt(o.dist, 0)), c = jt(Mt(o.blurRad, 0)), l = Cm(s, a);
  return {
    color: i.color,
    alpha: i.alpha,
    blur: c,
    distance: s,
    angle: a,
    offsetX: l.x,
    offsetY: l.y
  };
}
function Cm(t, e) {
  const r = e * Math.PI / 180;
  return {
    x: Number((Math.cos(r) * t).toFixed(3)),
    y: Number((Math.sin(r) * t).toFixed(3))
  };
}
function ka(t) {
  if (!t)
    return;
  const e = {
    left: ae(Mt(t.l, 0) / 1e5, 0, 1),
    right: ae(Mt(t.r, 0) / 1e5, 0, 1),
    top: ae(Mt(t.t, 0) / 1e5, 0, 1),
    bottom: ae(Mt(t.b, 0) / 1e5, 0, 1)
  };
  return e.left || e.right || e.top || e.bottom ? e : void 0;
}
function _a(t) {
  if (!t)
    return;
  let e = 1, r = !1;
  const n = Tt(t["a:alpha"]) ?? Tt(t.alpha);
  n?.amt != null && (e = ae(Mt(n.amt, 1e5) / 1e5, 0, 1), r = !0);
  const o = Tt(t["a:alphaMod"]) ?? Tt(t.alphaMod);
  o?.amt != null && (e *= ae(Mt(o.amt, 1e5) / 1e5, 0, 1), r = !0);
  const i = Tt(t["a:alphaModFix"]) ?? Tt(t.alphaModFix);
  i?.amt != null && (e *= ae(Mt(i.amt, 1e5) / 1e5, 0, 1), r = !0);
  const a = Tt(t["a:alphaOff"]) ?? Tt(t.alphaOff);
  return a?.amt != null && (e += Mt(a.amt, 0) / 1e5, r = !0), r ? ae(e, 0, 1) : void 0;
}
function Em(t, e) {
  if (!t || !e)
    return;
  const r = t["a:blip"], n = r?.["r:embed"], o = r?.["r:link"], i = n ?? o;
  if (!i) {
    e.warnings.push(`Picture fill in ${e.slidePath} has no image relationship.`);
    return;
  }
  const a = e.relationships[i];
  if (!a) {
    e.warnings.push(`Missing image relationship ${i} in ${e.slidePath}.`);
    return;
  }
  if (a.type !== Yt.image || a.targetMode === "External") {
    e.warnings.push(`Unsupported picture fill relationship ${i} in ${e.slidePath}.`);
    return;
  }
  return {
    type: "picture",
    mediaId: a.target,
    crop: ka(t["a:srcRect"]),
    tile: t["a:tile"] !== void 0,
    alpha: _a(r)
  };
}
function Tm(t, e, r, n) {
  if (!t)
    return;
  const o = t["a:fgClr"] ? we(t["a:fgClr"], e, r, n) : void 0, i = t["a:bgClr"] ? we(t["a:bgClr"], e, r, n) : void 0;
  return {
    type: "pattern",
    pattern: typeof t.prst == "string" ? t.prst : "pct5",
    foregroundColor: o?.color ?? e.colors.dk1,
    foregroundAlpha: o?.alpha,
    backgroundColor: i?.color ?? e.colors.lt1,
    backgroundAlpha: i?.alpha
  };
}
function Nd(t) {
  return !t.hasFill || t.fill.type === "pattern";
}
function Ci(t, e) {
  return t.fill.type === "pattern" && e?.hasFill ? e.fill : e?.fill ?? t.fill;
}
function we(t, e, r, n) {
  const o = t["a:srgbClr"], i = t["a:schemeClr"], a = t["a:sysClr"];
  let s = "#000000", c, l;
  return o?.val ? (s = `#${String(o.val)}`.toUpperCase(), l = o) : i?.val ? (String(i.val) === "phClr" && n ? (s = n.color, c = n.alpha) : s = Jc(String(i.val), e.colors, r), l = i) : a?.lastClr && (s = `#${String(a.lastClr)}`.toUpperCase(), l = a), l?.["a:shade"]?.val && (s = xi(s, Mt(l["a:shade"].val, 1e5) / 1e5)), l?.["a:lumMod"]?.val && (s = Nf(s, Mt(l["a:lumMod"].val, 1e5) / 1e5)), l?.["a:lumOff"]?.val && (s = Rf(s, Mt(l["a:lumOff"].val, 0) / 1e5)), l?.["a:tint"]?.val != null && (s = Lf(s, Mt(l["a:tint"].val, 1e5) / 1e5)), {
    color: s,
    alpha: l?.["a:alpha"]?.val ? Mt(l["a:alpha"].val, 1e5) / 1e5 : c
  };
}
function Lm(t, e, r, n) {
  const o = Rt(t["a:gsLst"]?.["a:gs"]).map((s) => {
    const c = we(s, e, r, n);
    return {
      position: ae(Mt(s?.pos, 0) / 1e5, 0, 1),
      color: c.color,
      alpha: c.alpha
    };
  }).sort((s, c) => s.position - c.position);
  if (!o.length)
    return;
  if (o.length === 1)
    return {
      type: "solid",
      color: o[0].color,
      alpha: o[0].alpha
    };
  const i = t["a:lin"], a = t["a:path"];
  return {
    type: "gradient",
    angle: wn(Mt(i?.ang, 0)),
    gradientType: a ? "path" : "linear",
    gradientPath: a?.path ? String(a.path) : void 0,
    gradientFillToRect: tc(a?.["a:fillToRect"]),
    gradientTileRect: tc(t["a:tileRect"]),
    stops: o
  };
}
function tc(t) {
  if (t != null)
    return {
      left: jn(t.l),
      top: jn(t.t),
      right: jn(t.r),
      bottom: jn(t.b)
    };
}
function jn(t) {
  return Number((Mt(t, 0) / 1e5).toFixed(5));
}
function uo(t) {
  if (t.type === "solid")
    return t.color;
  if (t.type === "gradient")
    return t.stops?.[0]?.color;
  if (t.type === "pattern")
    return t.foregroundColor ?? t.backgroundColor;
}
function fo(t) {
  if (t.type === "solid")
    return t.alpha;
  if (t.type === "gradient")
    return t.stops?.[0]?.alpha;
  if (t.type === "pattern")
    return t.foregroundAlpha ?? t.backgroundAlpha;
}
function Rd(t, e, r, n = {}, o, i, a = !1, s = !0) {
  const c = Eg();
  if (!t)
    return { frame: void 0, hasText: !1, styleFlags: c };
  const l = Tt(t["a:bodyPr"]);
  c.verticalAlign = l?.anchor != null, c.direction = l?.vert != null, c.wrap = l?.wrap != null, c.anchorCenter = l?.anchorCtr != null, c.padding.left = l?.lIns != null, c.padding.right = l?.rIns != null, c.padding.top = l?.tIns != null, c.padding.bottom = l?.bIns != null;
  const d = on(t["a:lstStyle"], e, i), u = a ? d : zm(d), f = r ? nr(r, "a:p") : [], h = Rt(t["a:p"]).map(
    (v, x) => Bm(
      v,
      e,
      u,
      f[x],
      n,
      o,
      s
    )
  ), m = Nm(l);
  Lg(l, e);
  const p = {
    paragraphs: h.length ? h : [{ runs: [] }],
    verticalAlign: Ud(l?.anchor),
    direction: Vm(l?.vert),
    wrap: Tg(l?.wrap),
    anchorCenter: be(l?.anchorCtr),
    horizontalOverflow: uc(l?.horzOverflow),
    verticalOverflow: uc(l?.vertOverflow),
    columns: Math.max(1, Mt(l?.numCol, 1)),
    columnSpacing: l?.spcCol != null ? jt(Mt(l.spcCol, 0)) : void 0,
    rtlColumns: be(l?.rtlCol),
    fromWordArt: be(l?.fromWordArt),
    padding: {
      left: jt(Mt(l?.lIns, 91440)),
      right: jt(Mt(l?.rIns, 91440)),
      top: jt(Mt(l?.tIns, 45720)),
      bottom: jt(Mt(l?.bIns, 45720))
    },
    autofit: m
  }, g = Rm(p);
  return {
    frame: g,
    hasText: ir(g),
    styleFlags: c
  };
}
function Nm(t) {
  if (!t)
    return;
  const e = Tt(t["a:normAutofit"]);
  if (e)
    return {
      type: "normal",
      fontScale: ec(e.fontScale),
      lineSpaceReduction: ec(e.lnSpcReduction)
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
function ec(t) {
  if (t == null)
    return;
  const e = Mt(t, NaN);
  if (!(!Number.isFinite(e) || e <= 0))
    return ae(e / 1e5, 0.01, 1);
}
function Rm(t) {
  const e = t.autofit;
  if (!e || e.type !== "normal")
    return t;
  const r = e.fontScale ?? 1, n = e.lineSpaceReduction ?? 0;
  return Math.abs(r - 1) < 1e-4 && n <= 1e-4 ? t : {
    ...t,
    paragraphs: t.paragraphs.map((o) => {
      const i = {
        ...o,
        runs: o.runs.map((a) => ({
          ...a,
          fontSize: a.fontSize != null ? Number((a.fontSize * r).toFixed(3)) : a.fontSize
        }))
      };
      return o.lineHeight != null ? o.lineHeightUnit === "px" ? i.lineHeight = Number((o.lineHeight * r).toFixed(3)) : i.lineHeight = Number((o.lineHeight * Math.max(0.2, 1 - n)).toFixed(4)) : n > 1e-4 && (i.lineHeight = Number((1 * Math.max(0.2, 1 - n)).toFixed(4)), i.lineHeightUnit = "multiple"), o.spaceBefore != null && (i.spaceBefore = Number((o.spaceBefore * r).toFixed(3))), o.spaceAfter != null && (i.spaceAfter = Number((o.spaceAfter * r).toFixed(3))), o.marginLeft != null && (i.marginLeft = Number((o.marginLeft * r).toFixed(3))), o.indent != null && (i.indent = Number((o.indent * r).toFixed(3))), o.tabStops?.length && (i.tabStops = o.tabStops.map((a) => Number((a * r).toFixed(3)))), i;
    })
  };
}
function Bm(t, e, r, n, o = {}, i, a = !0) {
  const s = t["a:pPr"], c = s?.lvl != null ? Mt(s.lvl, 0) : 0, l = $d(r, c), d = Ni(s, e), u = Xe(
    Xe(l.run, o),
    d.run
  ), f = s?.["a:buNone"] !== void 0, h = n ? Bd(t, n, e, u, a) : Pd(t, e, u, a);
  if (!h.length) {
    const m = An(
      t["a:endParaRPr"],
      e,
      void 0,
      a && !u.fontFamily
    ), p = Xe(u, m);
    h.push({
      text: (t["a:endParaRPr"], ""),
      ...p,
      fontFamily: p.fontFamily ?? (a ? e.theme.fonts.minor : void 0)
    });
  }
  return {
    align: d.align ?? l.align ?? i,
    level: s?.lvl != null ? c : void 0,
    bullet: f ? void 0 : Ma(l.bullet, d.bullet) ?? void 0,
    bulletDisabled: f || void 0,
    marginLeft: d.marginLeft ?? l.marginLeft,
    indent: d.indent ?? l.indent,
    spaceBefore: d.spaceBefore ?? l.spaceBefore,
    spaceAfter: d.spaceAfter ?? l.spaceAfter,
    lineHeight: d.lineHeight ?? l.lineHeight,
    lineHeightUnit: d.lineHeightUnit ?? l.lineHeightUnit,
    tabStops: d.tabStops ?? l.tabStops,
    runs: h
  };
}
function Bd(t, e, r, n, o) {
  const i = [], a = Rt(t["a:r"]), s = Rt(t["a:fld"]), c = Rt(t["a:sym"]), l = Rt(t["a:br"]), d = Rt(t["a:tab"]), u = Rt(t["a:softHyphen"]), f = Rt(t["a:noBreakHyphen"]);
  let h = 0, m = 0, p = 0, g = 0, v = 0, x = 0, y = 0;
  for (const S of e) {
    if (Object.prototype.hasOwnProperty.call(S, "a:r")) {
      const F = a[h];
      h += 1, F && i.push(jr(F, r, n, o));
      continue;
    }
    if (Object.prototype.hasOwnProperty.call(S, "a:fld")) {
      const F = s[m];
      m += 1, F && i.push(jr(F, r, n, o));
      continue;
    }
    if (Object.prototype.hasOwnProperty.call(S, "a:sym")) {
      const F = c[p];
      p += 1, F && i.push(Ei(F, r, n));
      continue;
    }
    if (Object.prototype.hasOwnProperty.call(S, "a:br")) {
      i.push(Ne(l[g], r, n, `
`, o)), g += 1;
      continue;
    }
    if (Object.prototype.hasOwnProperty.call(S, "a:tab")) {
      i.push(Ne(d[v], r, n, "	", o)), v += 1;
      continue;
    }
    if (Object.prototype.hasOwnProperty.call(S, "a:softHyphen")) {
      i.push(Ne(u[x], r, n, ki, o)), x += 1;
      continue;
    }
    Object.prototype.hasOwnProperty.call(S, "a:noBreakHyphen") && (i.push(Ne(f[y], r, n, _i, o)), y += 1);
  }
  for (; h < a.length; h += 1)
    i.push(jr(a[h], r, n, o));
  for (; m < s.length; m += 1)
    i.push(jr(s[m], r, n, o));
  for (; p < c.length; p += 1)
    i.push(Ei(c[p], r, n));
  for (; g < l.length; g += 1)
    i.push(Ne(l[g], r, n, `
`, o));
  for (; v < d.length; v += 1)
    i.push(Ne(d[v], r, n, "	", o));
  for (; x < u.length; x += 1)
    i.push(Ne(u[x], r, n, ki, o));
  for (; y < f.length; y += 1)
    i.push(Ne(f[y], r, n, _i, o));
  return i;
}
function Pd(t, e, r, n) {
  const o = [];
  for (const i of Rt(t["a:r"]))
    o.push(jr(i, e, r, n));
  for (const i of Rt(t["a:fld"]))
    o.push(jr(i, e, r, n));
  for (const i of Rt(t["a:sym"]))
    o.push(Ei(i, e, r));
  for (const i of Rt(t["a:br"]))
    o.push(Ne(i, e, r, `
`, n));
  for (const i of Rt(t["a:tab"]))
    o.push(Ne(i, e, r, "	", n));
  for (const i of Rt(t["a:softHyphen"]))
    o.push(Ne(i, e, r, ki, n));
  for (const i of Rt(t["a:noBreakHyphen"]))
    o.push(Ne(i, e, r, _i, n));
  return o;
}
function Ei(t, e, r) {
  const n = typeof t?.font == "string" ? Eo(t.font, e.theme, typeof t?.lang == "string" ? t.lang : void 0) : r.fontFamily;
  return {
    text: typeof t?.char == "string" ? qd(t.char) : "",
    ...r,
    fontFamily: n ?? e.theme.fonts.minor
  };
}
function Ne(t, e, r, n, o = !0) {
  const i = La(n), a = Xe(
    r,
    An(Tt(t?.["a:rPr"]), e, i, o && !r.fontFamily)
  );
  return {
    text: n,
    ...a,
    fontFamily: a.fontFamily ?? (o ? qe("minor", e.theme, i) : void 0)
  };
}
function jr(t, e, r = {}, n = !0) {
  const o = Pm(t, e) ?? "", i = Tt(t["a:rPr"]) ?? t, a = La(o), s = Im(
    Xe(r, An(i, e, a, n && !r.fontFamily)),
    Tt(i["a:hlinkClick"]),
    e
  ), c = Mr(i["a:hlinkClick"], e);
  return {
    text: o,
    ...s,
    fontFamily: s.fontFamily ?? (n ? qe("minor", e.theme, a) : void 0),
    ...c
  };
}
function rn(t) {
  const e = typeof t == "string" ? t : Tt(t)?.["#text"];
  return typeof e == "string" ? e : void 0;
}
function Pm(t, e) {
  const r = rn(t["a:t"]), n = typeof t.type == "string" ? t.type.trim().toLowerCase() : "", o = e.slideIndexByPath[e.slidePath];
  return o == null ? r : (n.includes("slidenum") || n.includes("slidenumber")) && tu((r ?? "").trim()) ? String(o + 1) : r;
}
function Im(t, e, r) {
  return e ? {
    ...t,
    color: t.color ?? r.theme.colors.hlink ?? oe.colors.hlink,
    underline: t.underline ?? !0
  } : t;
}
function An(t, e, r, n = !0) {
  if (!t)
    return {};
  const o = {}, i = typeof t.lang == "string" ? t.lang : r, a = t["a:solidFill"] ? we(t["a:solidFill"], e.theme, e.colorMap) : void 0, s = t["a:highlight"] ? we(t["a:highlight"], e.theme, e.colorMap) : void 0, c = jm(t, i);
  return t.b != null && (o.bold = t.b === "1" || t.b === "true"), t.i != null && (o.italic = t.i === "1" || t.i === "true"), t.u != null && (o.underline = String(t.u) !== "none"), t.strike != null && (o.strike = String(t.strike) !== "noStrike"), a && (o.color = a.color, o.colorAlpha = a.alpha), s && (o.highlightColor = s.color, o.highlightAlpha = s.alpha), t.sz != null && (o.fontSize = kn(Mt(t.sz, 1800) / 100)), c?.typeface ? o.fontFamily = Eo(
    String(c.typeface),
    e.theme,
    i
  ) : n && i && (o.fontFamily = qe("minor", e.theme, i)), t.baseline != null && (o.baselineShift = Mt(t.baseline, 0) / 1e5), o;
}
function jm(t, e) {
  const r = Tt(t["a:latin"]) ?? Tt(t.latin), n = Tt(t["a:ea"]) ?? Tt(t.ea), o = Tt(t["a:cs"]) ?? Tt(t.cs);
  if (e) {
    const i = e.trim().toLowerCase();
    if (i.startsWith("zh") || i.startsWith("ja") || i.startsWith("ko"))
      return n ?? r ?? o;
    if (i.startsWith("ar") || i.startsWith("he") || i.startsWith("fa") || i.startsWith("ur"))
      return o ?? r ?? n;
  }
  return r ?? n ?? o;
}
function $m(t, e, r, n) {
  const o = t?.["a:fontRef"];
  if (!o)
    return;
  const i = {}, a = typeof o.idx == "string" ? o.idx.trim().toLowerCase() : "";
  return a === "major" ? i.fontFamily = qe("major", e, n) : a === "minor" && (i.fontFamily = qe("minor", e, n)), (o["a:srgbClr"] || o["a:schemeClr"] || o["a:sysClr"]) && (i.color = we(o, e, r).color), Object.keys(i).length ? i : void 0;
}
function Eo(t, e, r) {
  const n = t.trim();
  return n ? /^\+mj(?:-|$)/i.test(n) ? rc("major", n, e, r) ?? e.fonts.major ?? oe.fonts.major ?? n : /^\+mn(?:-|$)/i.test(n) ? rc("minor", n, e, r) ?? e.fonts.minor ?? oe.fonts.minor ?? n : n : e.fonts.minor ?? oe.fonts.minor ?? t;
}
function qe(t, e, r) {
  const n = t === "major" ? e.fonts.majorScripts : e.fonts.minorScripts, o = t === "major" ? e.fonts.major ?? oe.fonts.major : e.fonts.minor ?? oe.fonts.minor, i = Id(r, "lt");
  return (i ? n?.[i] : void 0) ?? o ?? oe.fonts.minor ?? "Calibri";
}
function rc(t, e, r, n) {
  const i = e.trim().toLowerCase().replace(/^\+m[jn]-/, ""), a = t === "major" ? r.fonts.majorScripts : r.fonts.minorScripts, s = t === "major" ? r.fonts.major : r.fonts.minor;
  if (i === "lt")
    return s ?? void 0;
  const c = Id(n, i);
  return (c ? a?.[c] : void 0) ?? s ?? void 0;
}
function Id(t, e) {
  const r = (t ?? "").trim().toLowerCase();
  return r ? r.startsWith("zh") ? "Hans" : r.startsWith("ja") ? "Jpan" : r.startsWith("ko") ? "Hang" : r.startsWith("ar") ? "Arab" : r.startsWith("he") ? "Hebr" : r.startsWith("th") ? "Thai" : nc(e) : nc(e);
}
function jd(t) {
  if (!t)
    return;
  const e = Ti(t);
  if (e)
    return e;
  const r = Li(t);
  if (/[\u4E00-\u9FFF]/.test(r))
    return "zh-CN";
  if (/[\u3040-\u30FF]/.test(r))
    return "ja-JP";
  if (/[\u1100-\u11FF\u3130-\u318F\uAC00-\uD7AF]/.test(r))
    return "ko-KR";
}
function Ti(t) {
  if (!t || typeof t != "object")
    return;
  if (Array.isArray(t)) {
    for (const r of t) {
      const n = Ti(r);
      if (n)
        return n;
    }
    return;
  }
  const e = t;
  if (typeof e.lang == "string" && e.lang.trim().length)
    return e.lang;
  for (const r of Object.values(e)) {
    const n = Ti(r);
    if (n)
      return n;
  }
}
function Li(t) {
  if (typeof t == "string")
    return t;
  if (!t || typeof t != "object")
    return "";
  if (Array.isArray(t))
    return t.map((n) => Li(n)).join("");
  const e = t;
  let r = "";
  for (const [n, o] of Object.entries(e)) {
    if (n === "a:t" && typeof o == "string") {
      r += o;
      continue;
    }
    r += Li(o);
  }
  return r;
}
function nc(t) {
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
function Xe(t, e) {
  const r = {
    ...t,
    ...e
  }, n = ho(t.color, t.colorAlpha, e.color, e.colorAlpha);
  r.color = n.color, r.colorAlpha = n.alpha;
  const o = ho(
    t.highlightColor,
    t.highlightAlpha,
    e.highlightColor,
    e.highlightAlpha
  );
  return r.highlightColor = o.color, r.highlightAlpha = o.alpha, r;
}
function or(t) {
  return {
    textBox: ke(t),
    title: ke(t),
    body: ke(t),
    other: ke(t)
  };
}
function Dm(t) {
  return {
    textBox: ke(t.textBox),
    title: ke(t.title),
    body: ke(t.body),
    other: ke(t.other)
  };
}
function ke(t) {
  const e = t?.default, r = nn(e), n = {};
  for (let o = 0; o < 9; o += 1)
    n[o] = nn(t?.levels[o] ?? e);
  return {
    default: r,
    levels: n
  };
}
function nn(t) {
  return {
    align: t?.align,
    bullet: Dd(t?.bullet),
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
function oc(t) {
  return {
    run: t?.run ? { ...t.run } : {}
  };
}
function Om(t) {
  const e = {
    default: oc(t.default),
    levels: {}
  };
  for (let r = 0; r < 9; r += 1)
    e.levels[r] = oc(t.levels[r] ?? t.default);
  return e;
}
function zm(t) {
  const e = ke(t);
  e.default.lineHeight = void 0, e.default.lineHeightUnit = void 0;
  for (let r = 0; r < 9; r += 1) {
    const n = e.levels[r];
    n && (n.lineHeight = void 0, n.lineHeightUnit = void 0);
  }
  return e;
}
function Hm(t, e) {
  const r = ke(t);
  if (!e)
    return r;
  r.default.align = e;
  for (let n = 0; n < 9; n += 1) {
    const o = r.levels[n];
    o && (o.align = e);
  }
  return r;
}
function Um(t, e, r = or()) {
  return t ? {
    textBox: ke(r.textBox),
    title: on(t["p:titleStyle"], e, r.title),
    body: on(t["p:bodyStyle"], e, r.body),
    other: on(t["p:otherStyle"], e, r.other)
  } : Dm(r);
}
function Xm(t, e, r = !1) {
  if (!e && r)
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
      return Om(t.other);
  }
}
function on(t, e, r = ke()) {
  if (!t)
    return ke(r);
  const n = Ni(t["a:defPPr"], e), o = ci(
    nn(r.default),
    n
  ), i = {};
  for (let a = 0; a < 9; a += 1) {
    const s = Ni(t[`a:lvl${a + 1}pPr`], e), c = r.levels[a] ?? r.default;
    i[a] = ci(
      ci(nn(c), nn(n)),
      s
    );
  }
  return {
    default: o,
    levels: i
  };
}
function Ni(t, e) {
  return {
    align: Hd(t?.algn),
    bullet: t?.["a:buNone"] !== void 0 ? null : xg(t, e),
    marginLeft: t?.marL != null ? jt(Mt(t.marL, 0)) : void 0,
    indent: t?.indent != null ? jt(Mt(t.indent, 0)) : void 0,
    spaceBefore: lc(t?.["a:spcBef"]),
    spaceAfter: lc(t?.["a:spcAft"]),
    ...bg(t?.["a:lnSpc"]),
    tabStops: vg(t?.["a:tabLst"]),
    run: An(t?.["a:defRPr"], e)
  };
}
function $d(t, e) {
  return t.levels[e] ?? t.default;
}
function Dd(t) {
  return t && typeof t == "object" ? { ...t } : t;
}
function Ma(t, e) {
  return e === void 0 ? Dd(t) : e === null ? null : !t || t === null ? { ...e } : {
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
    bullet: Ma(t.bullet, e.bullet),
    marginLeft: e.marginLeft ?? t.marginLeft,
    indent: e.indent ?? t.indent,
    spaceBefore: e.spaceBefore ?? t.spaceBefore,
    spaceAfter: e.spaceAfter ?? t.spaceAfter,
    lineHeight: e.lineHeight ?? t.lineHeight,
    lineHeightUnit: e.lineHeightUnit ?? t.lineHeightUnit,
    tabStops: e.tabStops ?? t.tabStops,
    run: Xe(t.run, e.run)
  };
}
function Od(t, e = {}, r) {
  return {
    paragraphs: [
      {
        runs: [
          {
            text: "",
            ...e,
            fontFamily: e.fontFamily ?? qe("minor", t, r)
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
      top: jt(45720),
      right: jt(91440),
      bottom: jt(45720),
      left: jt(91440)
    },
    autofit: {
      type: "none"
    }
  };
}
function Ca(t, e, r, n, o) {
  const i = t?.["p:bg"], a = i?.["p:bgPr"];
  if (!a) {
    const c = i?.["p:bgRef"];
    if (!c)
      return;
    const l = Ea(c, e, r, n);
    if (l?.hasFill)
      return l.fill;
    const d = we(c, e, r);
    return {
      type: "solid",
      color: d.color,
      alpha: d.alpha
    };
  }
  const s = De(a, e, r, void 0, o);
  return s.fill.type === "none" ? {
    type: "solid",
    color: e.colors.lt1
  } : s.fill;
}
function Wm(t, e) {
  return {
    fills: ic(
      t?.["a:fillStyleLst"],
      e ? Kt(e, "a:fillStyleLst") : void 0
    ),
    backgroundFills: ic(
      t?.["a:bgFillStyleLst"],
      e ? Kt(e, "a:bgFillStyleLst") : void 0
    ),
    lines: qm(
      t?.["a:lnStyleLst"],
      e ? Kt(e, "a:lnStyleLst") : void 0
    ),
    effects: Gm(
      t?.["a:effectStyleLst"],
      e ? Kt(e, "a:effectStyleLst") : void 0
    )
  };
}
function ic(t, e) {
  const r = [], n = {
    "a:solidFill": 0,
    "a:gradFill": 0,
    "a:noFill": 0,
    "a:pattFill": 0
  };
  for (const o of e ?? []) {
    const [i] = Object.keys(o);
    if (i !== "a:solidFill" && i !== "a:gradFill" && i !== "a:noFill" && i !== "a:pattFill")
      continue;
    const s = Rt(t?.[i])[n[i]];
    n[i] += 1, r.push({
      tag: i,
      node: Tt(s) ?? {}
    });
  }
  return r;
}
function qm(t, e) {
  const r = [], n = Rt(t?.["a:ln"]);
  let o = 0;
  for (const i of e ?? [])
    Object.prototype.hasOwnProperty.call(i, "a:ln") && (r.push(Tt(n[o]) ?? {}), o += 1);
  return r;
}
function Gm(t, e) {
  const r = [], n = Rt(t?.["a:effectStyle"]);
  let o = 0;
  for (const i of e ?? [])
    Object.prototype.hasOwnProperty.call(i, "a:effectStyle") && (r.push(Tt(n[o]) ?? {}), o += 1);
  return r.length ? r : n.map((i) => Tt(i) ?? {});
}
function zd(t, e, r, n) {
  const o = t?.["a:fillRef"];
  return o ? Ea(o, e, r, n) : void 0;
}
function Ea(t, e, r, n) {
  const o = we(t, e, r), i = Mt(t.idx, 0), a = i >= 1001 ? n.backgroundFills : n.fills, s = i >= 1001 ? i - 1001 : i - 1, c = a[s];
  if (c) {
    const l = De({ [c.tag]: c.node }, e, r, o);
    if (l.hasFill)
      return l;
  }
  return {
    fill: {
      type: "solid",
      color: o.color,
      alpha: o.alpha
    },
    hasFill: !0
  };
}
function To(t, e, r, n) {
  const o = t?.["a:lnRef"];
  if (!o)
    return;
  const i = we(o, e, r), a = n.lines[Math.max(0, Mt(o.idx, 1) - 1)];
  if (a) {
    const s = Gr(a, e, r, i);
    if (s.hasLine)
      return s;
  }
  return {
    line: {
      color: i.color,
      alpha: i.alpha,
      width: 1
    },
    hasLine: !0
  };
}
function Ta(t, e, r, n) {
  const o = t?.["a:effectRef"];
  if (!o)
    return;
  const i = we(o, e, r), a = n.effects[Math.max(0, Mt(o.idx, 0))];
  return a ? Co(a, e, r, i) : void 0;
}
function Ym(t) {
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
function Hd(t) {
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
function Ud(t) {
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
function Vm(t) {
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
function Jm(t, e) {
  const r = Tt(t?.["a:tableStyle"]);
  if (r) return Xd(r);
  const n = t?.["a:tableStyleId"], o = typeof n == "string" ? n.trim().toUpperCase() : "";
  return o ? e.styles[o] ?? eg(o) : Ri(!0);
}
function Xd(t) {
  return {
    wholeTbl: Tt(t["a:wholeTbl"]),
    band1H: Tt(t["a:band1H"]),
    band2H: Tt(t["a:band2H"]),
    band1V: Tt(t["a:band1V"]),
    band2V: Tt(t["a:band2V"]),
    firstRow: Tt(t["a:firstRow"]),
    lastRow: Tt(t["a:lastRow"]),
    firstCol: Tt(t["a:firstCol"]),
    lastCol: Tt(t["a:lastCol"]),
    nwCell: Tt(t["a:nwCell"]),
    neCell: Tt(t["a:neCell"]),
    swCell: Tt(t["a:swCell"]),
    seCell: Tt(t["a:seCell"])
  };
}
const Zm = [
  "{793D81CF-94F2-401A-BA57-92F5A7B2D0C5}",
  "{B301B821-A1FF-4177-AEE7-76D212191A09}",
  "{9DCAF9ED-07DC-4A11-8D7F-57B35C25682E}",
  "{1FECB4D8-DB02-4DC6-A0A2-4F2EBAE1DC90}",
  "{1E171933-4619-4E11-9A3F-F7608DF75F80}",
  "{FABFCF23-3B69-468F-B69F-88F6DE6A72F2}",
  "{10A1B5D5-9B99-4C35-A422-299274C87663}"
], Km = [
  "{073A0DAA-6AF3-43AB-8588-CEC1D06C72B9}",
  "{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}",
  "{21E4AEA4-8DFA-4A89-87EB-49C32662AFE0}",
  "{F5AB1C69-6EDB-4FF4-983F-18BD219EF322}",
  "{00A15C55-8517-42AA-B614-E9B94910E393}",
  "{7DF18680-E054-41AD-8BC1-D1AEF772440D}",
  "{93296810-A885-4BE3-A3E7-6D5BEEA58F35}"
], Qm = [
  "{9D7B26C5-4107-4FEC-AEDC-1716B250A1EF}",
  "{3B4B98B0-60AC-42C2-AFA5-B58CD77FA1E5}",
  "{0E3FDE45-AF77-4B5C-9715-49D594BDF05E}",
  "{C083E6E3-FA7D-4D7B-A595-EF9225AFEA82}",
  "{D27102A9-8310-4765-A935-A1911B00CA55}",
  "{5FD0F851-EC5A-4D38-B0AD-8093EC10F338}",
  "{68D230F3-CF80-4859-8CE7-A43EE81993B5}"
], tg = [
  "{69012ECD-51FC-41F1-AA8D-1B2483CD663E}",
  "{72833802-FEF1-4C79-8D5D-14CF1EAF98D9}",
  "{F2DE63D5-997A-4646-A377-4702673A728D}",
  "{17292A2E-F333-43FB-9621-5CBBE7FDCDCB}",
  "{5A111915-BE36-4E01-A7E5-04B1672EAD32}",
  "{912C8C85-51F0-491E-9774-3900AFEF0FD7}"
];
function eg(t) {
  if (t === "{5940675A-B579-460E-94D1-54222C63F5DA}") return Ri(!0);
  if (t === "{2D5ABB26-0587-4C30-8999-92F81FD0307C}") return Ri(!1);
  const e = Qm.indexOf(t);
  if (e >= 0) return rg(e ? `accent${e}` : "tx1");
  const r = tg.indexOf(t);
  if (r >= 0) return ng(`accent${r + 1}`);
  const n = Zm.indexOf(t);
  if (n >= 0) return ac(n, 1);
  const o = Km.indexOf(t);
  if (!(o < 0))
    return ac(o, 2);
}
function Ri(t) {
  const e = { "a:schemeClr": { val: "tx1" } }, r = { w: 12700, cmpd: "sng", "a:solidFill": e };
  return { wholeTbl: {
    "a:tcTxStyle": { "a:fontRef": { idx: "minor" }, ...e },
    "a:tcStyle": t ? { "a:tcBdr": {
      "a:left": r,
      "a:right": r,
      "a:top": r,
      "a:bottom": r,
      "a:insideH": r,
      "a:insideV": r
    } } : void 0
  } };
}
function ac(t, e) {
  const r = t ? `accent${t}` : "dk1", n = (f, h) => ({
    "a:solidFill": { "a:schemeClr": { val: f, "a:tint": h == null ? void 0 : { val: h } } }
  }), o = (f) => ({ "a:fill": n(r, f) }), i = { w: 12700, cmpd: "sng", ...n(e === 1 ? r : "lt1") }, a = {
    "a:left": i,
    "a:right": i,
    "a:top": i,
    "a:bottom": i,
    "a:insideH": i
  }, s = { "a:fontRef": { idx: "minor" }, "a:schemeClr": { val: "dk1" } }, c = { ...s, b: "on", "a:schemeClr": { val: "lt1" } };
  if (e === 1) {
    const f = { "a:fill": n("lt1") }, h = { "a:tcStyle": o(2e4) };
    return {
      wholeTbl: { "a:tcStyle": { ...f, "a:tcBdr": a }, "a:tcTxStyle": s },
      band1H: h,
      band1V: h,
      firstRow: { "a:tcStyle": o(), "a:tcTxStyle": c },
      lastRow: { "a:tcStyle": { ...f, "a:tcBdr": { "a:top": i } }, "a:tcTxStyle": { b: "on" } }
    };
  }
  const l = { ...i, w: 38100 }, d = { "a:tcStyle": o(4e4) }, u = { "a:tcStyle": o(), "a:tcTxStyle": c };
  return {
    wholeTbl: { "a:tcStyle": { ...o(2e4), "a:tcBdr": { ...a, "a:insideV": i } }, "a:tcTxStyle": s },
    band1H: d,
    band1V: d,
    firstCol: u,
    lastCol: u,
    firstRow: { "a:tcStyle": { ...o(), "a:tcBdr": { "a:bottom": l } }, "a:tcTxStyle": c },
    lastRow: { "a:tcStyle": { ...o(), "a:tcBdr": { "a:top": l } }, "a:tcTxStyle": c }
  };
}
function rg(t) {
  const e = { w: 12700, cmpd: "sng", "a:solidFill": { "a:schemeClr": { val: t } } }, r = { "a:fill": { "a:noFill": {} } }, n = { "a:tcTxStyle": { b: "on" } }, o = { "a:tcStyle": { "a:fill": {
    "a:solidFill": { "a:schemeClr": { val: t, "a:alpha": { val: 2e4 } } }
  } } };
  return {
    wholeTbl: {
      "a:tcTxStyle": { "a:fontRef": { idx: "minor" }, "a:schemeClr": { val: "tx1" } },
      "a:tcStyle": { ...r, "a:tcBdr": { "a:top": e, "a:bottom": e } }
    },
    band1H: o,
    band1V: o,
    firstCol: n,
    lastCol: n,
    firstRow: { ...n, "a:tcStyle": { ...r, "a:tcBdr": { "a:bottom": e } } },
    lastRow: { ...n, "a:tcStyle": { ...r, "a:tcBdr": { "a:top": e } } }
  };
}
function ng(t) {
  const e = { "a:schemeClr": { val: t } }, r = { "a:lnRef": { idx: 1, ...e } }, n = { "a:ln": { "a:noFill": {} } }, o = { "a:top": r, "a:bottom": r }, i = { "a:left": r, "a:right": r }, a = { "a:tcStyle": { "a:tcBdr": i } }, s = { "a:tcTxStyle": { b: "on" } }, c = { "a:fontRef": { idx: "minor" } };
  return {
    wholeTbl: {
      "a:tcTxStyle": { ...c, "a:schemeClr": { val: "tx1" } },
      "a:tcStyle": {
        "a:fill": { "a:noFill": {} },
        "a:tcBdr": { ...o, ...i, "a:insideH": n, "a:insideV": n }
      }
    },
    band1H: { "a:tcStyle": { "a:tcBdr": o } },
    band1V: a,
    band2V: a,
    firstCol: s,
    lastCol: s,
    firstRow: {
      "a:tcTxStyle": { ...c, b: "on", "a:schemeClr": { val: "bg1" } },
      "a:tcStyle": { "a:fillRef": { idx: 1, ...e } }
    },
    lastRow: {
      ...s,
      "a:tcStyle": { "a:tcBdr": { "a:top": { "a:ln": { w: 50800, cmpd: "dbl", "a:solidFill": e } } } }
    }
  };
}
function og(t, e, r, n, o, i, a, s) {
  if (!t)
    return {};
  const c = be(e?.firstRow), l = be(e?.lastRow), d = be(e?.firstCol), u = be(e?.lastCol), f = be(e?.bandRow), h = be(e?.bandCol);
  let m = sc(t.wholeTbl, a, o, s, !0);
  const p = (S) => {
    S && (m = ig(m, sc(S, a, o, s)));
  };
  if (f) {
    const S = Math.max(0, r - (c && r > 0 ? 1 : 0));
    p(S % 2 === 0 ? t.band1H : t.band2H);
  }
  if (h) {
    const S = Math.max(0, n - (d && n > 0 ? 1 : 0));
    p(S % 2 === 0 ? t.band1V : t.band2V);
  }
  const g = c && o.top, v = l && o.bottom, x = d && n === 0, y = u && i;
  return g && p(t.firstRow), v && p(t.lastRow), x && p(t.firstCol), y && p(t.lastCol), g && x && p(t.nwCell), g && y && p(t.neCell), v && x && p(t.swCell), v && y && p(t.seCell), m;
}
function sc(t, e, r, n, o = !1) {
  if (!t)
    return {};
  const { theme: i, colorMap: a, themeFormatScheme: s } = e, c = Tt(t["a:tcStyle"]), l = De(c?.["a:fill"], i, a), d = Tt(c?.["a:fillRef"]);
  let u = l.hasFill ? l.fill : void 0;
  if (!u && d) {
    const f = Mt(d.idx, 0);
    u = f === 0 || f === 1e3 ? { type: "none" } : Ea(d, i, a, s)?.fill;
  }
  return {
    fill: u,
    borders: sg(c?.["a:tcBdr"], e, r, o),
    textStyle: ag(t["a:tcTxStyle"], i, a, n)
  };
}
function ig(t, e) {
  return {
    fill: e.fill ?? t.fill,
    borders: Wd(t.borders, e.borders),
    textStyle: e.textStyle ? {
      run: e.textStyle.run ? Xe(t.textStyle?.run ?? {}, e.textStyle.run) : t.textStyle?.run,
      paragraphAlign: e.textStyle.paragraphAlign ?? t.textStyle?.paragraphAlign
    } : t.textStyle
  };
}
function ag(t, e, r, n) {
  if (!t)
    return;
  const o = {};
  t.b != null && (o.bold = String(t.b) === "1" || String(t.b).toLowerCase() === "on"), t.i != null && (o.italic = String(t.i) === "1" || String(t.i).toLowerCase() === "on"), t.u != null && (o.underline = String(t.u) !== "none" && String(t.u).toLowerCase() !== "off"), t.sz != null && (o.fontSize = kn(Mt(t.sz, 1800) / 100));
  const i = t["a:fontRef"], a = typeof i?.idx == "string" ? String(i.idx).trim().toLowerCase() : "";
  if (a === "major" ? o.fontFamily = qe("major", e, n) : a === "minor" && (o.fontFamily = qe("minor", e, n)), t["a:srgbClr"] || t["a:schemeClr"] || t["a:sysClr"]) {
    const c = we(t, e, r);
    o.color = c.color, o.colorAlpha = c.alpha;
  }
  const s = Hd(t.algn);
  if (!(!Object.keys(o).length && s == null))
    return {
      run: Object.keys(o).length ? o : void 0,
      paragraphAlign: s
    };
}
function sg(t, e, r, n) {
  if (!t)
    return;
  const o = (l) => cg(t[`a:${l}`], e), i = o("insideH"), a = o("insideV"), s = (l, d) => (!n || r[l] ? o(l) : void 0) ?? (r[l] ? void 0 : d), c = {
    top: s("top", i),
    right: s("right", a),
    bottom: s("bottom", i),
    left: s("left", a)
  };
  return Object.values(c).some(Boolean) ? c : void 0;
}
function cg(t, { theme: e, colorMap: r, themeFormatScheme: n }) {
  const o = Tt(t?.["a:ln"]);
  if (o) return $r(o, e, r);
  const i = Tt(t?.["a:lnRef"]);
  return i ? Mt(i.idx, 0) === 0 ? { width: 0, color: "transparent" } : To(t, e, r, n)?.line ?? { width: 0, color: "transparent" } : $r(t, e, r);
}
function Wd(t, e) {
  return t ? e ? {
    top: e.top ?? t.top,
    right: e.right ?? t.right,
    bottom: e.bottom ?? t.bottom,
    left: e.left ?? t.left
  } : t : e;
}
function lg(t, e) {
  return !e || !Object.keys(e).length ? t : {
    ...t,
    paragraphs: t.paragraphs.map((r) => ({
      ...r,
      runs: r.runs.map((n) => ({
        ...Xe(e ?? {}, n),
        text: n.text
      }))
    }))
  };
}
function be(t) {
  return t === !0 || t === 1 || t === "1" || String(t).toLowerCase() === "true";
}
function dg(t, e) {
  if (!e)
    return t;
  const r = pe(t);
  let n = !1;
  const o = [
    ["left", "marL"],
    ["right", "marR"],
    ["top", "marT"],
    ["bottom", "marB"]
  ];
  for (const [i, a] of o)
    e[a] != null && (r.padding[i] = jt(Mt(e[a], r.padding[i])), n = !0);
  return e.anchor != null && (r.verticalAlign = Ud(e.anchor), n = !0), n ? r : t;
}
function ug(t, e) {
  return e || t.verticalAlign !== "top" ? t : {
    ...t,
    verticalAlign: "middle"
  };
}
function fg(t, e, r) {
  if (!t)
    return;
  const n = {
    top: $r(t["a:lnT"], e, r),
    right: $r(t["a:lnR"], e, r),
    bottom: $r(t["a:lnB"], e, r),
    left: $r(t["a:lnL"], e, r)
  };
  return Object.values(n).some(Boolean) ? n : void 0;
}
function $r(t, e, r) {
  if (!t)
    return;
  const n = Gr(t, e, r);
  if (n.line)
    return t.w == null && n.line.color && (n.line.width = jt(12700)), n.line;
  if (n.hasLine)
    return {
      width: 0,
      color: "transparent"
    };
}
function Mr(t, e) {
  const r = hg(t?.action), n = t?.["r:id"];
  if (typeof n != "string" || !n)
    return r ? { navigationAction: r } : {};
  const o = e.relationships[n];
  if (!o)
    return r ? { navigationAction: r } : (e.warnings.push(`Missing hyperlink relationship ${n} in ${e.slidePath}.`), {});
  if (o.type === Yt.hyperlink)
    return {
      href: o.target
    };
  if (o.type === Yt.slide) {
    const i = e.slideIndexByPath[o.target];
    return i == null ? (e.warnings.push(`Missing target slide ${o.target} for hyperlink ${n}.`), {}) : {
      slideIndex: i
    };
  }
  return r ? { navigationAction: r } : {};
}
function hg(t) {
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
function cc(t) {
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
function pg(t) {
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
function mg(t) {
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
function gg(t) {
  if (t) {
    if (t["a:round"] !== void 0)
      return "round";
    if (t["a:bevel"] !== void 0)
      return "bevel";
    if (t["a:miter"] !== void 0)
      return "miter";
  }
}
function yg(t) {
  const e = Tt(t?.["a:miter"])?.lim;
  if (e == null)
    return;
  const r = Mt(e, 0) / 1e5;
  return Number.isFinite(r) && r > 0 ? r : void 0;
}
function xg(t, e) {
  if (!t || t["a:buNone"] !== void 0)
    return;
  const r = t["a:buFont"], n = typeof r?.typeface == "string" && r.typeface.trim().length ? Eo(String(r.typeface), e.theme) : void 0, o = t["a:buClr"], i = o ? we(o, e.theme, e.colorMap) : void 0, a = t["a:buChar"]?.char;
  if (typeof a == "string" && a.trim().length > 0)
    return {
      char: qd(a),
      fontFamily: n,
      color: i?.color,
      colorAlpha: i?.alpha
    };
  const s = t["a:buAutoNum"];
  if (s?.type)
    return {
      autoType: String(s.type),
      startAt: Math.max(1, Mt(s.startAt, 1)),
      fontFamily: n,
      color: i?.color,
      colorAlpha: i?.alpha
    };
}
function La(t) {
  if (/[\u4E00-\u9FFF]/.test(t))
    return "zh-CN";
  if (/[\u3040-\u30FF]/.test(t))
    return "ja-JP";
  if (/[\u1100-\u11FF\u3130-\u318F\uAC00-\uD7AF]/.test(t))
    return "ko-KR";
}
function qd(t) {
  return t.replace(/&#x([0-9a-f]+);/gi, (e, r) => String.fromCodePoint(parseInt(r, 16))).replace(/&#(\d+);/g, (e, r) => String.fromCodePoint(parseInt(r, 10))).replace(/&quot;/g, '"').replace(/&apos;/g, "'").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&amp;/g, "&");
}
function Na(t, e) {
  return e === "External" || /^[a-z][a-z0-9+.-]*:/i.test(t);
}
function lc(t) {
  if (t && t["a:spcPts"]?.val != null)
    return kn(Mt(t["a:spcPts"].val, 0) / 100);
}
function vg(t) {
  if (!t)
    return;
  const e = Rt(t["a:tab"]).map((r) => jt(Mt(r?.pos, NaN))).filter((r) => Number.isFinite(r)).sort((r, n) => r - n);
  return e.length ? e : [];
}
function bg(t) {
  return t ? t["a:spcPct"]?.val != null ? {
    lineHeight: Mt(t["a:spcPct"].val, 1e5) / 1e5,
    lineHeightUnit: "multiple"
  } : t["a:spcPts"]?.val != null ? {
    lineHeight: kn(Mt(t["a:spcPts"].val, 0) / 100),
    lineHeightUnit: "px"
  } : {} : {};
}
function kn(t) {
  return Number((t * 96 / 72).toFixed(3));
}
function Ge(t, e) {
  const r = Sg(t), n = r ? e?.get(r) : void 0;
  return n ?? (r != null ? Mt(r, Number.POSITIVE_INFINITY) : Number.POSITIVE_INFINITY);
}
function Ke(t, e) {
  let r = t;
  for (const n of e)
    r = r?.[n];
  return typeof r?.name == "string" ? r.name : void 0;
}
function wg(t) {
  const e = t["p:nvSpPr"]?.["p:cNvPr"]?.id;
  return e != null ? String(e) : void 0;
}
function Sg(t) {
  const e = Gd(t)?.id;
  return e != null ? String(e) : void 0;
}
function Gd(t) {
  return t["p:nvSpPr"]?.["p:cNvPr"] ?? t["p:nvPicPr"]?.["p:cNvPr"] ?? t["p:nvGraphicFramePr"]?.["p:cNvPr"] ?? t["p:nvCxnSpPr"]?.["p:cNvPr"] ?? t["p:nvGrpSpPr"]?.["p:cNvPr"];
}
function Yd(t, e, r) {
  const n = Rt(t?.[e]).find((i) => String(i.uri).toUpperCase() === r), o = n && Object.keys(n).find((i) => i === "creationId" || i.endsWith(":creationId"));
  return o && n ? Tt(n[o]) : void 0;
}
function Lo(t) {
  if (typeof t != "string" || !/^\+?\d+$/.test(t.trim())) return;
  const e = Number(t);
  return e <= 4294967295 ? String(e) : void 0;
}
function Vd(t) {
  return Lo(Yd(t["p:cSld"]?.["p:extLst"], "p:ext", "{BB962C8B-B14F-4D97-AF65-F5344CB8AC3E}")?.val);
}
function Fg(t) {
  const e = Gd(t), r = Lo(e?.id), n = Yd(e?.["a:extLst"], "a:ext", "{FF2B5EF4-FFF2-40B4-BE49-F238E27FC236}")?.id, o = typeof n == "string" && n.trim().toLowerCase() || void 0;
  return r !== void 0 || o ? { id: r, creationId: o } : void 0;
}
function Ag(t) {
  const e = t?.["p:ph"];
  if (e)
    return {
      type: typeof e.type == "string" ? e.type : void 0,
      idx: e.idx != null ? String(e.idx) : void 0
    };
}
function Bi(t) {
  return `${Jd(t.type)}:${t.idx ?? ""}`;
}
function Ra(t, e) {
  if (!(!t || !e))
    for (const r of _g(e)) {
      const n = t.get(r);
      if (n)
        return n;
    }
}
function kg(t, e) {
  const r = t ? Ii(t.item) : void 0;
  if (!r)
    return !1;
  for (const n of r.paragraphs)
    for (const o of n.runs) {
      const i = o.fontFamily?.trim();
      if (i && i !== e.fonts.minor && i !== e.fonts.major)
        return !0;
    }
  return !1;
}
function _g(t) {
  const e = Bi(t), r = t.idx, n = Jd(t.type), o = [n];
  n === "ctrTitle" ? o.push("title") : n === "title" ? o.push("ctrTitle") : n === "obj" ? o.push("body") : n === "body" && o.push("obj");
  const i = /* @__PURE__ */ new Set([e]);
  for (const a of o)
    i.add(Bi({ type: a, idx: r }));
  return [...i];
}
function Jd(t) {
  switch (t) {
    case "ctrTitle":
      return "title";
    case "obj":
      return "body";
    default:
      return t ?? "body";
  }
}
function Pi(t) {
  const { sourceDrawing: e, sourceGroups: r, ...n } = t;
  return pe(n);
}
function Zd(t, e) {
  if (!t)
    return e;
  const r = pe(e), n = Ii(t.item), o = Ii(r.item);
  return r.hasTransform || (r.item.transform = pe(t.item.transform)), !r.hasFill && t.item.fill && (r.item.fill = pe(t.item.fill)), !r.hasLine && "line" in t.item && t.item.line && (r.item.line = pe(t.item.line)), r.item.name || (r.item.name = t.item.name), !r.item.placeholder && t.item.placeholder && (r.item.placeholder = pe(t.item.placeholder)), r.hasText ? n && o && li(r.item, dc(n, o, r.textFrameStyleFlags)) : n && o && !ji(t.item) && !$i(t.item) && !Di(t.item) ? li(r.item, dc(n, o, r.textFrameStyleFlags)) : n && !o && !ji(t.item) && !$i(t.item) && !Di(t.item) && li(r.item, pe(n)), r.item.kind === "shape" && t.item.kind === "shape" && !r.item.geometry && t.item.geometry && (r.item.geometry = pe(t.item.geometry)), r;
}
function Ii(t) {
  if (t.kind === "text" || t.kind === "shape")
    return t.textFrame;
}
function li(t, e) {
  (t.kind === "text" || t.kind === "shape") && (t.textFrame = e);
}
function dc(t, e, r) {
  if (!t?.paragraphs.length)
    return e;
  const n = pe(e);
  return r?.verticalAlign || (n.verticalAlign = t.verticalAlign), r?.direction || (n.direction = t.direction ?? "horizontal"), r?.wrap || (n.wrap = t.wrap ?? "square"), r?.anchorCenter || (n.anchorCenter = t.anchorCenter ?? !1), n.horizontalOverflow = e.horizontalOverflow ?? t.horizontalOverflow ?? "overflow", n.verticalOverflow = e.verticalOverflow ?? t.verticalOverflow ?? "overflow", n.columns = e.columns ?? t.columns ?? 1, n.columnSpacing = e.columnSpacing ?? t.columnSpacing, n.rtlColumns = e.rtlColumns ?? t.rtlColumns ?? !1, n.fromWordArt = e.fromWordArt ?? t.fromWordArt ?? !1, r?.padding.top || (n.padding.top = t.padding.top), r?.padding.right || (n.padding.right = t.padding.right), r?.padding.bottom || (n.padding.bottom = t.padding.bottom), r?.padding.left || (n.padding.left = t.padding.left), n.autofit = e.autofit ?? t.autofit, n.paragraphs = e.paragraphs.map(
    (o, i) => Mg(Kd(t.paragraphs, i), o)
  ), n;
}
function Mg(t, e) {
  return t ? {
    ...e,
    level: e.level ?? t.level,
    bullet: e.bulletDisabled ? void 0 : Ma(t.bullet, e.bullet) ?? void 0,
    bulletDisabled: e.bulletDisabled || void 0,
    align: e.align ?? t.align,
    marginLeft: e.marginLeft ?? t.marginLeft,
    indent: e.indent ?? t.indent,
    spaceBefore: e.spaceBefore ?? t.spaceBefore,
    spaceAfter: e.spaceAfter ?? t.spaceAfter,
    lineHeight: e.lineHeight ?? t.lineHeight,
    lineHeightUnit: e.lineHeightUnit ?? t.lineHeightUnit,
    runs: e.runs.map((r, n) => Cg(Kd(t.runs, n), r))
  } : e;
}
function Cg(t, e) {
  if (!t)
    return e;
  const r = ho(t.color, t.colorAlpha, e.color, e.colorAlpha), n = ho(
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
    color: r.color,
    colorAlpha: r.alpha,
    highlightColor: n.color,
    highlightAlpha: n.alpha,
    fontSize: e.fontSize ?? t.fontSize,
    fontFamily: e.fontFamily ?? t.fontFamily,
    baselineShift: e.baselineShift ?? t.baselineShift
  };
}
function ho(t, e, r, n) {
  return r !== void 0 ? {
    color: r,
    alpha: n
  } : n !== void 0 ? {
    color: t,
    alpha: n
  } : {
    color: t,
    alpha: e
  };
}
function Kd(t, e) {
  return t[e] ?? t[t.length - 1] ?? t[0];
}
function Eg() {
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
function Tg(t) {
  return String(t).trim().toLowerCase() === "none" ? "none" : "square";
}
function uc(t) {
  return String(t).trim().toLowerCase() === "clip" ? "clip" : "overflow";
}
function Lg(t, e) {
  if (!t)
    return;
  be(t.rtlCol) && e.warnings.push(`Text columns with rtlCol are not fully supported in ${e.slidePath}.`), be(t.fromWordArt) && e.warnings.push(`WordArt text behavior is not fully supported in ${e.slidePath}.`);
  const r = Math.max(1, Mt(t.numCol, 1));
  r > 1 && e.warnings.push(`Multi-column text (numCol=${r}) is not fully supported in ${e.slidePath}.`);
}
function Tt(t) {
  return t && typeof t == "object" && !Array.isArray(t) ? t : void 0;
}
function ir(t) {
  return !!t?.paragraphs.some((e) => e.runs.some((r) => r.text.trim().length > 0));
}
function fc(t) {
  return t.kind === "text" || t.kind === "shape" ? ir(t.textFrame) : t.kind === "table" ? t.cells.some((e) => ir(e.textFrame)) : !1;
}
function Qd(t, e) {
  for (const r of t) {
    if ((r.kind === "text" || r.kind === "shape") && r.textFrame) {
      hc(r.textFrame, e);
      continue;
    }
    if (r.kind === "table")
      for (const n of r.cells)
        hc(n.textFrame, e);
  }
}
function hc(t, e) {
  for (const r of t.paragraphs)
    for (const n of r.runs) {
      const o = n.fontFamily?.trim(), i = La(n.text);
      !o || !i || (o === e.fonts.major ? n.fontFamily = qe("major", e, i) : o === e.fonts.minor && (n.fontFamily = qe("minor", e, i)));
    }
}
function Ng(t, e) {
  const r = String(e + 1);
  for (const n of t) {
    if (n.kind !== "text" && n.kind !== "shape" || !n.placeholder || !n.textFrame || n.placeholder.type !== "sldNum")
      continue;
    const o = n.textFrame.paragraphs.map((s) => s.runs.map((c) => c.text).join("").trim()).filter(Boolean).join("");
    if (!tu(o))
      continue;
    const i = n.textFrame.paragraphs.find((s) => s.runs.length);
    if (!i)
      continue;
    let a = !1;
    i.runs = i.runs.map((s) => a ? {
      ...s,
      text: ""
    } : (a = !0, {
      ...s,
      text: r
    }));
  }
}
function tu(t) {
  if (!t)
    return !0;
  const e = t.replace(/[\s<#>‹›《》〔〕\[\]\(\)\{\}-]/g, "");
  return e.length === 0 || /^sldnum$/i.test(e);
}
function Rg(t) {
  return t.kind !== "text" && t.kind !== "shape" || !t.placeholder ? !1 : t.placeholder.type === "dt" || t.placeholder.type === "ftr" || t.placeholder.type === "hdr";
}
function eu(t) {
  return t.kind !== "text" && t.kind !== "shape" || !t.placeholder ? !1 : t.placeholder.type === "dt" || t.placeholder.type === "sldNum" || t.placeholder.type === "ftr" || t.placeholder.type === "hdr";
}
function ji(t) {
  if (t.kind !== "text" && t.kind !== "shape" || !t.placeholder || !ir(t.textFrame))
    return !1;
  const e = t.placeholder.type;
  if (e === "dt" || e === "sldNum" || e === "ftr" || e === "hdr")
    return !1;
  const r = t.textFrame?.paragraphs.map((n) => n.runs.map((o) => o.text).join("").trim()).find(Boolean) ?? "";
  return /^(?:click|tap)\s+to\s+(?:edit|add)\b/i.test(r) || /^(?:单击|点击)\s*此处(?:以)?(?:编辑|添加)/.test(r);
}
function $i(t) {
  if (t.kind !== "text" && t.kind !== "shape" || !t.placeholder || !ir(t.textFrame))
    return !1;
  const e = t.placeholder.type;
  if (e === "dt" || e === "sldNum" || e === "ftr" || e === "hdr")
    return !1;
  const r = t.textFrame?.paragraphs.map((n) => n.runs.map((o) => o.text).join("").trim()).find(Boolean)?.replace(/\s+/g, " ").trim() ?? "";
  return /^(?:标题|副标题)\s*文本$/u.test(r) || /^(?:Title|Subtitle)\s+Text$/i.test(r) || /^(?:正文|文本)\s*级别\s*\d+$/u.test(r) || /^(?:Body|Text)\s+Level\s*\d+$/i.test(r);
}
function Di(t) {
  if (t.kind !== "text" && t.kind !== "shape" || !t.placeholder || !ir(t.textFrame))
    return !1;
  const e = t.placeholder.type;
  if (e === "dt" || e === "sldNum" || e === "ftr" || e === "hdr")
    return !1;
  const r = (t.textFrame?.paragraphs ?? []).map((o) => o.runs.map((i) => i.text).join("").replace(/\s+/g, " ").trim()).filter(Boolean), n = r[0] ?? "";
  return /^编[辑輯]母版(?:标题|副标题|文本)样式$/u.test(n) ? !0 : r.length >= 2 && /^编[辑輯]母版(?:标题|副标题|文本)样式$/u.test(n) && r.slice(1).every((o, i) => o === `第${i + 2}级`);
}
function Bg(t) {
  for (const e of t)
    if (!eu(e)) {
      if (e.kind === "text" || e.kind === "shape")
        for (const r of e.textFrame?.paragraphs ?? []) {
          const n = r.runs.map((o) => o.text).join("").trim();
          if (n)
            return n;
        }
      if (e.kind === "table")
        for (const r of e.cells)
          for (const n of r.textFrame.paragraphs) {
            const o = n.runs.map((i) => i.text).join("").trim();
            if (o)
              return o;
          }
    }
}
function _n(t) {
  const e = t.split("/"), r = e.pop();
  return `${e.join("/")}/_rels/${r}.rels`;
}
function Pg(t, e, r) {
  if (!t)
    return;
  const n = typeof t["a:videoFile"]?.["r:link"] == "string" ? String(t["a:videoFile"]["r:link"]) : void 0, o = typeof t["a:audioFile"]?.["r:link"] == "string" ? String(t["a:audioFile"]["r:link"]) : void 0, i = Ig(t), a = n ? "video" : o ? "audio" : void 0;
  if (!n && !o && !i)
    return;
  const s = i ?? n ?? o, c = a ? [Yt.media, a === "video" ? Yt.video : Yt.audio] : [Yt.media, Yt.video, Yt.audio], l = po(s, c, e, `media for ${r}`);
  if (l)
    return {
      mediaType: a ?? pc(l),
      mediaId: l
    };
  const d = a === "video" ? n : a === "audio" ? o : void 0, u = a === "video" ? [Yt.video] : a === "audio" ? [Yt.audio] : [], f = d && d !== s ? po(d, u, e, `${a ?? "media"} for ${r}`) : void 0;
  if (f)
    return {
      mediaType: a ?? pc(f),
      mediaId: f
    };
}
function Ig(t) {
  if (t)
    for (const e of Rt(t["p:extLst"]?.["p:ext"])) {
      const r = Tt(e?.["p14:media"]);
      if (typeof r?.["r:embed"] == "string" && r["r:embed"])
        return String(r["r:embed"]);
    }
}
function po(t, e, r, n) {
  if (!t)
    return;
  const o = r.relationships[t];
  if (!o) {
    r.warnings.push(`Missing relationship ${t} for ${n} in ${r.slidePath}.`);
    return;
  }
  if (o.targetMode === "External") {
    r.warnings.push(`External ${n} is not supported in ${r.slidePath}.`);
    return;
  }
  if (e.length > 0 && !e.includes(o.type)) {
    r.warnings.push(`Unsupported relationship type for ${n} in ${r.slidePath}: ${o.type}.`);
    return;
  }
  return o.target;
}
function pc(t) {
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
function jg(t) {
  if (t === "_rels/.rels")
    return "package-root.xml";
  const e = t.split("/"), r = e.pop() ?? "";
  return e.pop() !== "_rels" ? t : [...e, r.replace(/\.rels$/, "")].join("/");
}
function $g(t, e) {
  if (t.kind === "image" && t.mediaId && e.add(t.mediaId), t.kind === "media" && t.mediaId && e.add(t.mediaId), (t.kind === "media" || t.kind === "ole") && t.posterMediaId && e.add(t.posterMediaId), Oi(t.fill, e), t.kind === "table")
    for (const r of t.cells)
      Oi(r.fill, e);
}
function Oi(t, e) {
  t?.type === "picture" && t.mediaId && e.add(t.mediaId);
}
function an(t, e) {
  const r = /* @__PURE__ */ new Set();
  Oi(e, r);
  for (const n of t) $g(n, r);
  return r;
}
async function ru(t, e, r, n, o, i) {
  for (const a of an(e, r)) await nu(t, a, n, o, i);
}
function Dg(t, e, r, n) {
  const o = /* @__PURE__ */ new Map();
  return n?.addEventListener("abort", () => {
    for (const i of o.values()) i.request?.controller.abort();
  }, { once: !0 }), (i, a) => {
    if (n?.aborted || a?.aborted) return;
    const s = [...an(i.items, i.background)].filter((u) => !r[u] && t.file(u));
    if (!s.length) return;
    const c = s.map((u) => {
      let f = o.get(u);
      return f || o.set(u, f = { readers: 0 }), f.readers++, { id: u, read: f };
    });
    let l = !1;
    const d = () => {
      if (!l) {
        l = !0, a?.removeEventListener("abort", d);
        for (const { id: u, read: f } of c)
          --f.readers > 0 || (o.delete(u), r[u] || f.request?.controller.abort());
      }
    };
    return a?.addEventListener("abort", d, { once: !0 }), (async () => {
      let u;
      for (const { id: f, read: h } of c)
        if (Jt(n), Jt(a), !r[f]) {
          if (!h.request) {
            const m = new AbortController(), p = { media: r }, g = nu(t, f, e, p, n, m.signal), v = Ue(g, m.signal).finally(() => p.metafileDecoder?.destroy());
            h.request = { controller: m, result: v };
          }
          try {
            await Ue(h.request.result, a);
          } catch (m) {
            Jt(n), Jt(a), u ??= m;
          }
        }
      if (u !== void 0) throw u;
    })().finally(d);
  };
}
async function nu(t, e, r, n, o, i) {
  if (n.media[e]?.data?.length)
    return;
  const a = t.file(e);
  if (!a)
    return;
  const s = zg(e, r), c = /\.(?:emf|wmf)$/i.test(e) || /^(?:image\/(?:x-)?(?:emf|wmf)|application\/x-msmetafile)$/i.test(s), l = await a.async("uint8array", i), d = c ? await (n.metafileDecoder ??= Bp(i ?? o)).render(l) : void 0;
  Jt(o), Jt(i), n.media[e] = {
    id: e,
    path: e,
    contentType: s,
    data: l,
    ...d ? { preview: { contentType: "image/svg+xml", data: d } } : {}
  };
}
function Og(t) {
  if (t) {
    if (t.kind === "text" || t.kind === "shape")
      return t.textFrame?.paragraphs.map((e) => e.runs.map((r) => r.text).join("")).join(" ").trim();
    if (t.kind === "table")
      return t.cells.flatMap((e) => e.textFrame.paragraphs.map((r) => r.runs.map((n) => n.text).join(""))).join(" ").trim();
  }
}
function zg(t, e) {
  const r = e.overrides[t];
  if (r)
    return r;
  const n = t.split(".").pop() ?? "";
  return e.defaults[n] ?? "application/octet-stream";
}
function Hg(t, e, r) {
  if (!r || r.kind === "unknown") return;
  const { master: n, layout: o } = r;
  let i;
  if (n || o) {
    if (!n || !t.commentSources) return;
    const h = t.commentSources, m = en(h, n, (g) => g.master)?.master;
    if (!m) return;
    const p = h.filter((g) => g.master.id === m.id && g.master.creationId === m.creationId);
    if (i = (o ? en(p, o, (g) => g.layout) : p.find((g) => !g.layout))?.slide, !i) return;
  }
  let a = e;
  if (!i && r.slide) {
    const h = en(t.slides, r.slide, (m) => m.sourceSlide);
    if (!h) return;
    a = t.slides.indexOf(h);
  }
  const s = i ?? t.slides[a];
  if (!s) return;
  if (r.kind === "slide") {
    const h = r.position && [r.position.x, r.position.y].every(Number.isFinite) ? {
      x: Math.max(0, Math.min(s.width, r.position.x)),
      y: Math.max(0, Math.min(s.height, r.position.y))
    } : void 0;
    return { slideIndex: a, itemIndexes: [], point: h, source: i };
  }
  if (!r.drawing) return;
  const { id: c, creationId: l } = r.drawing, d = [], u = [];
  s.items.forEach((h, m) => {
    const p = [h.sourceDrawing, ...h.sourceGroups ?? []];
    l && p.some((g) => g?.creationId === l) ? d.push(m) : c && p.some((g) => g?.id === c && (!l || !g.creationId)) && u.push(m);
  });
  const f = d.length ? d : u;
  if (f.length)
    return { slideIndex: a, itemIndexes: f, source: i, textRange: r.kind === "text" ? r.textRange : void 0 };
}
function mc(t, e, r) {
  const n = e.getBoundingClientRect(), o = n.width / t.width, i = n.height / t.height;
  if (!(o > 0 && i > 0)) return;
  let a, s;
  if (r.point) {
    const d = n.left + r.point.x * o, u = n.top + r.point.y * i;
    a = [{ left: d, right: d, top: u, bottom: u }], s = "point";
  } else if (r.itemIndexes.length) {
    const d = r.itemIndexes.map((f) => e.children[f]), u = r.textRange;
    if (a = d.length === 1 && d[0] && u ? Wg(d[0], Ug(t.items[r.itemIndexes[0]]), u) : [], s = a.length ? "text" : "shape", !a.length) {
      const f = d.filter((h) => !!h).map((h) => h.getBoundingClientRect());
      if (!f.length) return;
      a = [gc(f)];
    }
  } else
    a = [n], s = "slide";
  const c = e.ownerDocument, l = c.createElement("div");
  l.className = "pptxv-comment-highlight", l.dataset.kind = s, l.setAttribute("aria-hidden", "true");
  for (const d of a) {
    const u = c.createElement("span");
    u.style.left = `${(d.left - n.left) / o}px`, u.style.top = `${(d.top - n.top) / i}px`, s !== "point" && (u.style.width = `${Math.max(s === "text" ? 1 : 0, (d.right - d.left) / o)}px`, u.style.height = `${(d.bottom - d.top) / i}px`), l.appendChild(u);
  }
  return { element: l, bounds: gc(a) };
}
function gc(t) {
  return t.reduce((e, r) => ({
    left: Math.min(e.left, r.left),
    top: Math.min(e.top, r.top),
    right: Math.max(e.right, r.right),
    bottom: Math.max(e.bottom, r.bottom)
  }), t[0]);
}
function Ug(t) {
  return t.kind === "shape" || t.kind === "text" ? t.textFrame : void 0;
}
function Xg(t, e) {
  if (e.contextLength === void 0 && e.contextHash === void 0) return !0;
  const r = t.paragraphs.map((n) => n.runs.map((o) => o.text.replace(/\n/g, "\v")).join("")).join("\r");
  return [r, r + "\r"].some((n) => {
    if (e.contextLength !== void 0 && e.contextLength !== n.length) return !1;
    if (e.contextHash === void 0) return !0;
    let o = 0;
    for (let i = 0; i < n.length; i++) o = Math.imul(o, 33) + n.charCodeAt(i) >>> 0;
    return o === e.contextHash;
  });
}
function Wg(t, e, r) {
  if (!e || !Xg(e, r)) return [];
  const n = t.querySelectorAll(".pptxv-text-frame > .pptxv-paragraph");
  if (n.length !== e.paragraphs.length) return [];
  const o = r.offset + r.length, i = e.paragraphs.reduce((l, d) => d.runs.reduce((u, f) => u + f.text.length, l) + 1, 0);
  if (r.offset >= i || o > i) return [];
  const a = r.length === 0, s = [];
  let c = 0;
  for (let l = 0; l < n.length; l++) {
    const d = e.paragraphs[l].runs, u = [...n[l].children].filter((f) => f.classList.contains("pptxv-run") && !f.classList.contains("pptxv-run--bullet"));
    if (u.length !== d.length) return [];
    for (let f = 0; f < d.length; f++) {
      const h = c, m = d[f].text.length;
      if (c += m, !m || (a ? r.offset < h || r.offset > c : o <= h || r.offset >= c)) continue;
      const p = u[f], g = p.firstChild;
      if (g?.nodeType === 3 && g.textContent === d[f].text) {
        const v = t.ownerDocument.createRange();
        if (v.setStart(g, Math.max(0, r.offset - h)), v.setEnd(g, Math.min(m, o - h)), typeof v.getClientRects != "function") return [];
        s.push(...[...v.getClientRects()].filter((x) => x.height > 0 && (a || x.width > 0)));
      } else if (!a && p.getAttribute("data-resolved-label") === d[f].text)
        s.push(p.getBoundingClientRect());
      else
        return [];
      if (a && s.length) return s;
    }
    c++;
  }
  return s;
}
function w(t, e) {
  return {
    name: t,
    value: e
  };
}
function bt(...t) {
  return {
    type: "add",
    values: t
  };
}
function tt(t, e) {
  return {
    type: "sub",
    left: t,
    right: e
  };
}
function L(t, e) {
  return {
    type: "mul",
    left: t,
    right: e
  };
}
function et(t, e) {
  return {
    type: "div",
    left: t,
    right: e
  };
}
function tr(...t) {
  return {
    type: "min",
    values: t
  };
}
function Rr(...t) {
  return {
    type: "max",
    values: t
  };
}
function Ft(t, e, r) {
  return {
    type: "pin",
    min: t,
    value: e,
    max: r
  };
}
function Gt(t, e) {
  return {
    type: "sin",
    radius: t,
    angle: e
  };
}
function Zt(t, e) {
  return {
    type: "cos",
    radius: t,
    angle: e
  };
}
function er(t, e) {
  return {
    type: "gt",
    left: t,
    right: e
  };
}
function Pr(t, e, r) {
  return {
    type: "ifElse",
    condition: t,
    whenTrue: e,
    whenFalse: r
  };
}
function mo(t) {
  return {
    type: "sqrt",
    value: t
  };
}
function go(t, e, r) {
  return {
    type: "mod",
    x: t,
    y: e,
    z: r
  };
}
function sn(t, e) {
  return {
    type: "at2",
    x: t,
    y: e
  };
}
function ou(t, e, r = []) {
  const n = {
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
  }, o = new Map(r.map((l) => [l.name, l.value])), i = new Map(Object.entries(n)), a = /* @__PURE__ */ new Set(), s = (l) => {
    const d = i.get(l);
    if (d != null)
      return d;
    const u = o.get(l);
    if (u == null)
      throw new Error(`Unknown geometry guide: ${l}`);
    if (a.has(l))
      throw new Error(`Circular geometry guide reference: ${l}`);
    a.add(l);
    const f = c(u);
    return a.delete(l), i.set(l, f), f;
  }, c = (l) => qg(l, { width: t, height: e, get: s, resolve: c });
  return {
    width: t,
    height: e,
    get: s,
    resolve: c
  };
}
function qg(t, e) {
  if (typeof t == "number")
    return le(t);
  if (typeof t == "string")
    return le(e.get(t));
  switch (t.type) {
    case "add":
      return le(t.values.reduce((r, n) => r + e.resolve(n), 0));
    case "sub":
      return le(e.resolve(t.left) - e.resolve(t.right));
    case "mul":
      return le(e.resolve(t.left) * e.resolve(t.right));
    case "div": {
      const r = e.resolve(t.right);
      return Math.abs(r) < 1e-9 ? 0 : le(e.resolve(t.left) / r);
    }
    case "min":
      return le(Math.min(...t.values.map((r) => e.resolve(r))));
    case "max":
      return le(Math.max(...t.values.map((r) => e.resolve(r))));
    case "pin": {
      const r = e.resolve(t.min), n = e.resolve(t.max), o = e.resolve(t.value);
      return le(Math.min(Math.max(o, r), n));
    }
    case "sin": {
      const r = e.resolve(t.radius), n = e.resolve(t.angle) * Math.PI / 180;
      return le(r * Math.sin(n));
    }
    case "cos": {
      const r = e.resolve(t.radius), n = e.resolve(t.angle) * Math.PI / 180;
      return le(r * Math.cos(n));
    }
    case "gt":
      return e.resolve(t.left) > e.resolve(t.right) ? 1 : 0;
    case "ifElse":
      return le(
        e.resolve(t.condition) >= 0.5 ? e.resolve(t.whenTrue) : e.resolve(t.whenFalse)
      );
    case "sqrt":
      return le(Math.sqrt(Math.max(0, e.resolve(t.value))));
    case "mod":
      return le(
        Math.sqrt(
          Math.max(
            0,
            Math.pow(e.resolve(t.x), 2) + Math.pow(e.resolve(t.y), 2) + Math.pow(e.resolve(t.z), 2)
          )
        )
      );
    case "at2":
      return le(Math.atan2(e.resolve(t.y), e.resolve(t.x)) * 180 * 6e4 / Math.PI);
    default:
      return 0;
  }
}
function Gg(t, e) {
  return {
    x: e.resolve(t.x),
    y: e.resolve(t.y)
  };
}
function Yg(t, e) {
  const r = [];
  let n = 0, o = 0, i = 0, a = 0;
  for (const s of t)
    switch (s.type) {
      case "M":
      case "L": {
        n = e.resolve(s.x), o = e.resolve(s.y), s.type === "M" && (i = n, a = o), r.push(`${s.type} ${Ot(n)} ${Ot(o)}`);
        break;
      }
      case "H":
        n = e.resolve(s.x), r.push(`H ${Ot(n)}`);
        break;
      case "V":
        o = e.resolve(s.y), r.push(`V ${Ot(o)}`);
        break;
      case "Q":
        n = e.resolve(s.x), o = e.resolve(s.y), r.push(
          `Q ${Ot(e.resolve(s.x1))} ${Ot(e.resolve(s.y1))} ${Ot(n)} ${Ot(o)}`
        );
        break;
      case "C":
        n = e.resolve(s.x), o = e.resolve(s.y), r.push(
          `C ${Ot(e.resolve(s.x1))} ${Ot(e.resolve(s.y1))}, ${Ot(e.resolve(s.x2))} ${Ot(e.resolve(s.y2))}, ${Ot(n)} ${Ot(o)}`
        );
        break;
      case "A":
        n = e.resolve(s.x), o = e.resolve(s.y), r.push(
          `A ${Ot(e.resolve(s.rx))} ${Ot(e.resolve(s.ry))} ${Ot(e.resolve(s.rotation ?? 0))} ${yc(s.largeArc, e)} ${yc(s.sweep, e)} ${Ot(n)} ${Ot(o)}`
        );
        break;
      case "OA": {
        const c = e.resolve(s.rx), l = e.resolve(s.ry), d = { x: n, y: o }, u = Wl(d, c, l, e.resolve(s.startAngle), e.resolve(s.sweepAngle));
        if (!u) break;
        const f = Math.abs(u.sweep), h = f >= Math.PI * 2 ? Math.ceil(f / Math.PI) : 1, m = u.sweep / h;
        for (let p = 1; p <= h; p++) {
          const g = p === h ? u.end : u.start + m * p, v = p === h && u.closes;
          n = v ? d.x : u.cx + c * Math.cos(g), o = v ? d.y : u.cy + l * Math.sin(g), r.push(
            `A ${Ot(c)} ${Ot(l)} 0 ${Math.abs(m) > Math.PI ? "1" : "0"} ${m > 0 ? "1" : "0"} ${Ot(n)} ${Ot(o)}`
          );
        }
        break;
      }
      case "Z":
        r.push("Z"), n = i, o = a;
        break;
    }
  return r.join(" ");
}
function Vg(t, e) {
  return t.map((r) => {
    const n = Gg(r, e);
    return `${Ot(n.x)},${Ot(n.y)}`;
  }).join(" ");
}
function Ot(t) {
  const e = le(t), r = Number(e.toFixed(3));
  return Object.is(r, -0) ? "0" : String(r);
}
function yc(t, e) {
  return typeof t == "boolean" ? t ? "1" : "0" : t == null ? "0" : e.resolve(t) >= 0.5 ? "1" : "0";
}
function le(t) {
  return Number.isFinite(t) ? Object.is(t, -0) ? 0 : t : 0;
}
const Ba = 216e5, yo = Ba - 1, Ie = 6e4;
function di(t, e) {
  return [
    w("adj1", t),
    w("adj2", e),
    w("stAng", Ft(0, "adj1", yo)),
    w("enAng", Ft(0, "adj2", yo)),
    w("rawSwAng", tt("enAng", "stAng")),
    w("swAng", Pr(er("rawSwAng", 0), "rawSwAng", bt("rawSwAng", Ba))),
    w("rx", et("w", 2)),
    w("ry", et("h", 2)),
    w("stDeg", et("stAng", Ie)),
    w("enDeg", et("enAng", Ie)),
    w("swDeg", et("swAng", Ie)),
    // DrawingML sweep angles describe the center ray, not the ellipse's
    // parametric angle. Resolve the ray/ellipse intersection so pie, chord,
    // and arc endpoints match the reference preview on non-circular bounds.
    w("stDenX", Zt("ry", "stDeg")),
    w("stDenY", Gt("rx", "stDeg")),
    w("stRadius", et(L("rx", "ry"), go("stDenX", "stDenY", 0))),
    w("enDenX", Zt("ry", "enDeg")),
    w("enDenY", Gt("rx", "enDeg")),
    w("enRadius", et(L("rx", "ry"), go("enDenX", "enDenY", 0))),
    w("x1", bt("cx", Zt("stRadius", "stDeg"))),
    w("y1", bt("cy", Gt("stRadius", "stDeg"))),
    w("x2", bt("cx", Zt("enRadius", "enDeg"))),
    w("y2", bt("cy", Gt("enRadius", "enDeg"))),
    w("largeArcFlag", er("swDeg", 180))
  ];
}
function Jg(t, e = -90) {
  return Array.from({ length: t }, (r, n) => {
    const o = e + 360 / t * n;
    return {
      x: bt("cx", Zt("cx", o)),
      y: bt("cy", Gt("cy", o))
    };
  });
}
function ui(t, e = -90) {
  return {
    textBounds: {
      left: L("w", 0.14),
      top: L("h", 0.14),
      right: L("w", 0.14),
      bottom: L("h", 0.14)
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        points: Jg(t, e)
      }
    ]
  };
}
function Zg() {
  return [
    w("adj1", 25e3),
    w("adj2", 5e4),
    w("adj3", 25e3),
    w("maxAdj2", et(L(5e4, "h"), "ss")),
    w("a2", Ft(0, "adj2", "maxAdj2")),
    w("a1", Ft(0, "adj1", "a2")),
    w("th", et(L("ss", "a1"), 1e5)),
    w("aw", et(L("ss", "a2"), 1e5)),
    w("q1", et(bt("th", "aw"), 4)),
    w("hR", tt("hd2", "q1")),
    w("q7", L("hR", 2)),
    w("q8", L("q7", "q7")),
    w("q9", L("th", "th")),
    w("q10", tt("q8", "q9")),
    w("q11", mo("q10")),
    w("idx", et(L("q11", "w"), "q7")),
    w("maxAdj3", et(L(1e5, "idx"), "ss")),
    w("a3", Ft(0, "adj3", "maxAdj3")),
    w("ah", et(L("ss", "a3"), 1e5)),
    w("y3", bt("hR", "th")),
    w("q2", L("w", "w")),
    w("q3", L("ah", "ah")),
    w("q4", tt("q2", "q3")),
    w("q5", mo("q4")),
    w("dy", et(L("q5", "hR"), "w")),
    w("y5", bt("hR", "dy")),
    w("y7", bt("y3", "dy")),
    w("q6", tt("aw", "th")),
    w("dh", et("q6", 2)),
    w("y4", tt("y5", "dh")),
    w("y8", bt("y7", "dh")),
    w("aw2", et("aw", 2)),
    w("y6", tt("b", "aw2")),
    w("x1", tt("r", "ah"))
  ];
}
function Kg() {
  return [
    w("adj1", 25e3),
    w("adj2", 5e4),
    w("adj3", 25e3),
    w("maxAdj2", et(L(5e4, "h"), "ss")),
    w("a2", Ft(0, "adj2", "maxAdj2")),
    w("a1", Ft(0, "adj1", "a2")),
    w("th", et(L("ss", "a1"), 1e5)),
    w("aw", et(L("ss", "a2"), 1e5)),
    w("q1", et(bt("th", "aw"), 4)),
    w("hR", tt("hd2", "q1")),
    w("q7", L("hR", 2)),
    w("q8", L("q7", "q7")),
    w("q9", L("th", "th")),
    w("q10", tt("q8", "q9")),
    w("q11", mo("q10")),
    w("idx", et(L("q11", "w"), "q7")),
    w("maxAdj3", et(L(1e5, "idx"), "ss")),
    w("a3", Ft(0, "adj3", "maxAdj3")),
    w("ah", et(L("ss", "a3"), 1e5)),
    w("y3", bt("hR", "th")),
    w("q2", L("w", "w")),
    w("q3", L("ah", "ah")),
    w("q4", tt("q2", "q3")),
    w("q5", mo("q4")),
    w("dy", et(L("q5", "hR"), "w")),
    w("y5", bt("hR", "dy")),
    w("y7", bt("y3", "dy")),
    w("q6", tt("aw", "th")),
    w("dh", et("q6", 2)),
    w("y4", tt("y5", "dh")),
    w("y8", bt("y7", "dh")),
    w("aw2", et("aw", 2)),
    w("y6", tt("b", "aw2")),
    w("x1", bt("l", "ah")),
    w("outerInset", L("th", 0.42)),
    w("outerX", tt("r", "outerInset")),
    w("innerY", tt("y3", L("th", 0.38))),
    w("curveEndX", bt("x1", L("th", 0.28))),
    w("curveEndY", tt("y8", L("th", 0.68))),
    w("swAng", sn("ah", "dy")),
    w("ix", bt("l", "idx")),
    w("iy", et(bt("hR", "y3"), 2)),
    w("q12", et("th", 2)),
    w("dang2", sn("idx", "q12")),
    w("swAng2", tt("dang2", "swAng")),
    w("swAng3", tt("swAng", "dang2")),
    w("stAng3", tt(0, "dang2"))
  ];
}
function Qg() {
  return [
    w("adj1", 26e3),
    w("adj2", 5e4),
    w("maxAdj2", et(L(5e4, "w"), "ss")),
    w("a2", Ft(0, "adj2", "maxAdj2")),
    w("a1", Ft(0, "adj1", "a2")),
    w("th", et(L("ss", "a1"), 1e5)),
    w("aw", et(L("ss", "a2"), 1e5)),
    w("arcX", tt("wd2", et(bt("th", "aw"), 4))),
    w("bandX", bt("arcX", "th")),
    w("headBaseX", tt("w", "aw")),
    w("headJoinX", tt("w", et(bt("aw", "th"), 2))),
    w("headOuterX", tt("w", "th")),
    w("rightArcEndX", tt("w", et("th", 2))),
    w("barY", tt("h", "th"))
  ];
}
function ty() {
  return [
    w("adj1", 26e3),
    w("adj2", 5e4),
    w("maxAdj2", et(L(5e4, "w"), "ss")),
    w("a2", Ft(0, "adj2", "maxAdj2")),
    w("a1", Ft(0, "adj1", "a2")),
    w("th", et(L("ss", "a1"), 1e5)),
    w("aw", et(L("ss", "a2"), 1e5)),
    w("arcX", tt("wd2", et(bt("th", "aw"), 4))),
    w("bandX", bt("arcX", "th")),
    w("headBaseX", tt("w", "aw")),
    w("headJoinX", tt("w", et(bt("aw", "th"), 2))),
    w("headOuterX", tt("w", "th")),
    w("rightArcEndX", tt("w", et("th", 2))),
    w("barY", tt("h", "th"))
  ];
}
const iu = {
  snip1Rect: {
    guides: [w("adj", 18e3), w("a", Ft(0, "adj", 5e4)), w("cut", et(L("ss", "a"), 1e5))],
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
          { type: "H", x: tt("w", "cut") },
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
      w("adj1", 18e3),
      w("adj2", 18e3),
      w("a1", Ft(0, "adj1", 5e4)),
      w("a2", Ft(0, "adj2", 5e4)),
      w("cutTop", et(L("ss", "a1"), 1e5)),
      w("cutBottom", et(L("ss", "a2"), 1e5)),
      w("maxCut", Pr(er("cutTop", "cutBottom"), "cutTop", "cutBottom"))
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
          { type: "H", x: tt("w", "cutTop") },
          { type: "L", x: "w", y: "cutTop" },
          { type: "V", y: tt("h", "cutBottom") },
          { type: "L", x: tt("w", "cutBottom"), y: "h" },
          { type: "H", x: "cutBottom" },
          { type: "L", x: 0, y: tt("h", "cutBottom") },
          { type: "V", y: "cutTop" },
          { type: "Z" }
        ]
      }
    ]
  },
  snip2DiagRect: {
    guides: [
      w("adj1", 18e3),
      w("adj2", 18e3),
      w("a1", Ft(0, "adj1", 5e4)),
      w("a2", Ft(0, "adj2", 5e4)),
      w("cutTop", et(L("ss", "a1"), 1e5)),
      w("cutBottom", et(L("ss", "a2"), 1e5)),
      w("maxCut", Pr(er("cutTop", "cutBottom"), "cutTop", "cutBottom"))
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
          { type: "H", x: tt("w", "cutBottom") },
          { type: "L", x: "w", y: "cutBottom" },
          { type: "V", y: tt("h", "cutTop") },
          { type: "L", x: tt("w", "cutTop"), y: "h" },
          { type: "H", x: "cutBottom" },
          { type: "L", x: 0, y: tt("h", "cutBottom") },
          { type: "V", y: "cutTop" },
          { type: "Z" }
        ]
      }
    ]
  },
  snipRoundRect: {
    guides: [
      w("adj1", 18e3),
      w("adj2", 18e3),
      w("a1", Ft(0, "adj1", 5e4)),
      w("a2", Ft(0, "adj2", 5e4)),
      w("radius", et(L("ss", "a1"), 1e5)),
      w("cut", et(L("ss", "a2"), 1e5)),
      w("curveInset", et(L("radius", 29289), 1e5))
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
          { type: "H", x: tt("w", "cut") },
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
      w("adj", 18e3),
      w("a", Ft(0, "adj", 5e4)),
      w("radius", et(L("ss", "a"), 1e5)),
      w("curveInset", et(L("radius", 29289), 1e5))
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
          { type: "H", x: tt("w", "radius") },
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
      w("adj1", 18e3),
      w("adj2", 0),
      w("a1", Ft(0, "adj1", 5e4)),
      w("a2", Ft(0, "adj2", 5e4)),
      w("radiusTop", et(L("ss", "a1"), 1e5)),
      w("radiusBottom", et(L("ss", "a2"), 1e5)),
      w("topCurveInset", et(L("radiusTop", 29289), 1e5)),
      w("bottomCurveInset", et(L("radiusBottom", 29289), 1e5)),
      w("maxCurveInset", Pr(er("radiusTop", "radiusBottom"), "topCurveInset", "bottomCurveInset"))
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
          { type: "H", x: tt("w", "radiusTop") },
          { type: "A", rx: "radiusTop", ry: "radiusTop", sweep: !0, x: "w", y: "radiusTop" },
          { type: "V", y: tt("h", "radiusBottom") },
          {
            type: "A",
            rx: "radiusBottom",
            ry: "radiusBottom",
            sweep: !0,
            x: tt("w", "radiusBottom"),
            y: "h"
          },
          { type: "H", x: "radiusBottom" },
          { type: "A", rx: "radiusBottom", ry: "radiusBottom", sweep: !0, x: 0, y: tt("h", "radiusBottom") },
          { type: "V", y: "radiusTop" },
          { type: "A", rx: "radiusTop", ry: "radiusTop", sweep: !0, x: "radiusTop", y: 0 },
          { type: "Z" }
        ]
      }
    ]
  },
  round2DiagRect: {
    guides: [
      w("adj1", 18e3),
      w("adj2", 18e3),
      w("a1", Ft(0, "adj1", 5e4)),
      w("a2", Ft(0, "adj2", 5e4)),
      w("radiusTop", et(L("ss", "a1"), 1e5)),
      w("radiusBottom", et(L("ss", "a2"), 1e5)),
      w("topCurveInset", et(L("radiusTop", 29289), 1e5)),
      w("bottomCurveInset", et(L("radiusBottom", 29289), 1e5)),
      w("maxCurveInset", Pr(er("radiusTop", "radiusBottom"), "topCurveInset", "bottomCurveInset"))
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
          { type: "H", x: tt("w", "radiusBottom") },
          { type: "A", rx: "radiusBottom", ry: "radiusBottom", sweep: !0, x: "w", y: "radiusBottom" },
          { type: "V", y: tt("h", "radiusTop") },
          { type: "A", rx: "radiusTop", ry: "radiusTop", sweep: !0, x: tt("w", "radiusTop"), y: "h" },
          { type: "H", x: "radiusBottom" },
          { type: "A", rx: "radiusBottom", ry: "radiusBottom", sweep: !0, x: 0, y: tt("h", "radiusBottom") },
          { type: "V", y: "radiusTop" },
          { type: "A", rx: "radiusTop", ry: "radiusTop", sweep: !0, x: "radiusTop", y: 0 },
          { type: "Z" }
        ]
      }
    ]
  },
  cloud: {
    textBounds: {
      left: L("w", 0.14),
      top: L("h", 0.18),
      right: L("w", 0.14),
      bottom: L("h", 0.16)
    },
    elements: [
      {
        kind: "path",
        defaultJoin: "round",
        commands: [
          {
            type: "M",
            x: L("w", 0.18),
            y: L("h", 0.72)
          },
          {
            type: "C",
            x1: L("w", 0.08),
            y1: L("h", 0.72),
            x2: 0,
            y2: L("h", 0.63),
            x: 0,
            y: L("h", 0.52)
          },
          {
            type: "C",
            x1: 0,
            y1: L("h", 0.4),
            x2: L("w", 0.1),
            y2: L("h", 0.31),
            x: L("w", 0.22),
            y: L("h", 0.33)
          },
          {
            type: "C",
            x1: L("w", 0.24),
            y1: L("h", 0.18),
            x2: L("w", 0.38),
            y2: L("h", 0.06),
            x: L("w", 0.53),
            y: L("h", 0.08)
          },
          {
            type: "C",
            x1: L("w", 0.61),
            y1: L("h", 0.01),
            x2: L("w", 0.76),
            y2: L("h", 0.04),
            x: L("w", 0.82),
            y: L("h", 0.15)
          },
          {
            type: "C",
            x1: L("w", 0.95),
            y1: L("h", 0.14),
            x2: "w",
            y2: L("h", 0.26),
            x: L("w", 0.97),
            y: L("h", 0.37)
          },
          {
            type: "C",
            x1: L("w", 1.05),
            y1: L("h", 0.43),
            x2: L("w", 1.03),
            y2: L("h", 0.58),
            x: L("w", 0.91),
            y: L("h", 0.63)
          },
          {
            type: "C",
            x1: L("w", 0.9),
            y1: L("h", 0.76),
            x2: L("w", 0.76),
            y2: L("h", 0.85),
            x: L("w", 0.62),
            y: L("h", 0.8)
          },
          {
            type: "C",
            x1: L("w", 0.54),
            y1: L("h", 0.91),
            x2: L("w", 0.36),
            y2: L("h", 0.93),
            x: L("w", 0.28),
            y: L("h", 0.83)
          },
          {
            type: "C",
            x1: L("w", 0.18),
            y1: L("h", 0.86),
            x2: L("w", 0.11),
            y2: L("h", 0.81),
            x: L("w", 0.18),
            y: L("h", 0.72)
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
      w("left", L("w", 0.18)),
      w("right", L("w", 0.82)),
      w("topInset", L("h", 0.14)),
      w("sideInset", L("w", 0.14)),
      w("upper", L("h", 0.32)),
      w("lower", L("h", 0.68)),
      w("innerRight", tt("w", "sideInset")),
      w("bottomInset", tt("h", "topInset"))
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
            y1: L("h", 0.18),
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
            y1: L("h", 0.82),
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
            y1: L("h", 0.82),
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
            y1: L("h", 0.18),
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
      w("adj", 25e3),
      w("maxAdj", et(L(5e4, "h"), "ss")),
      w("a", Ft(0, "adj", "maxAdj")),
      w("y1", et(L("ss", "a"), 2e5)),
      w("y2", bt("y1", "y1")),
      w("y3", tt("b", "y1"))
    ],
    textBounds: {
      left: "l",
      top: "y2",
      right: "l",
      bottom: tt("h", "y3")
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
    guides: di(0, 162e5),
    textBounds: {
      left: L("w", 0.146447),
      top: L("h", 0.265625),
      right: L("w", 0.146447),
      bottom: L("h", 0.265625)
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
    guides: di(27e5, 162e5),
    textBounds: {
      left: L("w", 0.146447),
      top: L("h", 0.265625),
      right: L("w", 0.146447),
      bottom: L("h", 0.265625)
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
      w("adj", 21e3),
      w("a", Ft(0, "adj", 5e4)),
      w("outerX", et("w", 2)),
      w("outerY", et("h", 2)),
      w("dr", et(L("ss", "a"), 1e5)),
      w("innerX", tt("outerX", "dr")),
      w("innerY", tt("outerY", "dr")),
      w("leftOuterX", tt("cx", "outerX")),
      w("rightOuterX", bt("cx", "outerX")),
      w("leftInnerX", tt("cx", "innerX")),
      w("rightInnerX", bt("cx", "innerX"))
    ],
    textBounds: {
      left: L("w", 0.18),
      top: L("h", 0.18),
      right: L("w", 0.18),
      bottom: L("h", 0.18)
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
    guides: di(162e5, 0),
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
      w("adj1", 21e3),
      w("adj2", -24e5),
      w("adj3", 132e5),
      w("adj4", 12e5),
      w("adj5", 2e3),
      w("a1", Ft(0, "adj1", 25e3)),
      w("a5", Ft(0, "adj5", 25e3)),
      w("band", et(L("ss", "a1"), 1e5)),
      w("tipExtend", et(L("ss", "a5"), 1e5)),
      w("stAng", Ft(0, "adj4", yo)),
      w("enAng", Ft(0, "adj3", yo)),
      w("rawSwAng", tt("enAng", "stAng")),
      w("swAng", Pr(er("rawSwAng", 0), "rawSwAng", bt("rawSwAng", Ba))),
      w("outerX", et("w", 2)),
      w("outerY", et("h", 2)),
      w("innerX", tt("outerX", "band")),
      w("innerY", tt("outerY", "band")),
      w("stDeg", et("stAng", Ie)),
      w("enDeg", et("enAng", Ie)),
      w("swDeg", et("swAng", Ie)),
      w("largeArcFlag", er("swDeg", 180)),
      w("outerStartX", bt("cx", Zt("outerX", "stDeg"))),
      w("outerStartY", bt("cy", Gt("outerY", "stDeg"))),
      w("outerEndX", bt("cx", Zt("outerX", "enDeg"))),
      w("outerEndY", bt("cy", Gt("outerY", "enDeg"))),
      w("innerEndX", bt("cx", Zt("innerX", "enDeg"))),
      w("innerEndY", bt("cy", Gt("innerY", "enDeg"))),
      w("innerStartX", bt("cx", Zt("innerX", "stDeg"))),
      w("innerStartY", bt("cy", Gt("innerY", "stDeg"))),
      w("tipAng", bt("enAng", "adj2")),
      w("tipDeg", et("tipAng", Ie)),
      w("tipRx", bt("outerX", "tipExtend")),
      w("tipRy", bt("outerY", "tipExtend")),
      w("tipX", bt("cx", Zt("tipRx", "tipDeg"))),
      w("tipY", bt("cy", Gt("tipRy", "tipDeg")))
    ],
    textBounds: {
      left: L("w", 0.18),
      top: L("h", 0.2),
      right: L("w", 0.18),
      bottom: L("h", 0.18)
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
    guides: Zg(),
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
    guides: Kg(),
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
    guides: Qg(),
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
    guides: ty(),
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
      left: L("w", 0.14),
      top: L("h", 0.18),
      right: L("w", 0.14),
      bottom: L("h", 0.16)
    },
    guides: [
      w("adj", 4653),
      w("a", Ft(-4653, "adj", 4653)),
      w("rx", et("w", 2)),
      w("ry", et("h", 2)),
      w("eyeRadius", L("ss", 1125 / 21600)),
      w("leftEyeX", L("w", 6215 / 21600)),
      w("rightEyeX", L("w", 13135 / 21600)),
      w("eyeY", L("h", 7570 / 21600)),
      w("smileStartX", L("w", 4969 / 21699)),
      w("smileBaseY", L("h", 16515 / 21600)),
      w("mouthOffset", et(L("h", "a"), 1e5)),
      w("smileStartY", tt("smileBaseY", "mouthOffset")),
      w("smileEndX", L("w", 16640 / 21600)),
      w("smileEndY", "smileStartY"),
      w("smileArcLift", et(L("h", "a"), 5e4)),
      w("smileControlX", et("w", 2)),
      w("smileControlY", bt(bt("smileBaseY", "mouthOffset"), "smileArcLift"))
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
      w("adj1", 12500),
      w("a1", Ft(0, "adj1", 5e4)),
      w("x1", et(L("ss", "a1"), 1e5)),
      w("x4", tt("r", "x1")),
      w("y4", tt("b", "x1"))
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
      w("adj1", 33333),
      w("adj2", 33333),
      w("maxAdj2", et(L(1e5, "w"), "ss")),
      w("a2", Ft(0, "adj2", "maxAdj2")),
      w("x1", et(L("ss", "a2"), 1e5)),
      w("g1", et(L("h", "x1"), "w")),
      w("g2", tt("h", "g1")),
      w("maxAdj1", et(L(1e5, "g2"), "ss")),
      w("a1", Ft(0, "adj1", "maxAdj1")),
      w("y1", et(L("ss", "a1"), 1e5)),
      w("dx2", et(L("y1", "w"), "h")),
      w("x2", tt("r", "dx2")),
      w("dy2", et(L("x1", "h"), "w")),
      w("y2", tt("b", "dy2"))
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
    guides: [w("innerX", L("w", 0.425834)), w("innerY", L("h", 0.66162))],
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
    guides: [w("insetX", L("w", 0.40909)), w("insetY", L("h", 0.40909))],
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
      w("adj", 25e3),
      w("a", Ft(0, "adj", 5e4)),
      w("armInset", et(L("ss", "a"), 1e5)),
      w("armX1", "armInset"),
      w("armX2", tt("w", "armInset")),
      w("armY1", "armInset"),
      w("armY2", tt("h", "armInset"))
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
      w("adj", 18750),
      w("a", Ft(0, "adj", 5e4)),
      w("dr", et(L("ss", "a"), 1e5)),
      w("iwd2", tt("wd2", "dr")),
      w("ihd2", tt("hd2", "dr")),
      w("ang", sn("w", "h")),
      w("angDeg", et("ang", Ie)),
      w("ct", Zt("ihd2", "angDeg")),
      w("st", Gt("iwd2", "angDeg")),
      w("m", go("ct", "st", 0)),
      w("n", et(L("iwd2", "ihd2"), "m")),
      w("drd2", et("dr", 2)),
      w("dang", sn("n", "drd2")),
      w("2dang", bt("dang", "dang")),
      w("swAng", bt(tt(0, "cd2"), "2dang")),
      w("t3", sn("w", "h")),
      w("stAng1", tt("t3", "dang")),
      w("stAng2", tt("stAng1", "cd2")),
      w("stAng1Deg", et("stAng1", Ie)),
      w("ct1", Zt("ihd2", "stAng1Deg")),
      w("st1", Gt("iwd2", "stAng1Deg")),
      w("m1", go("ct1", "st1", 0)),
      w("n1", et(L("iwd2", "ihd2"), "m1")),
      w("dx1", Zt("n1", "stAng1Deg")),
      w("dy1", Gt("n1", "stAng1Deg")),
      w("x1", bt("hc", "dx1")),
      w("y1", bt("vc", "dy1")),
      w("x2", tt("hc", "dx1")),
      w("y2", tt("vc", "dy1")),
      w("idx", Zt("wd2", et(27e5, Ie))),
      w("idy", Gt("hd2", et(27e5, Ie))),
      w("il", tt("hc", "idx")),
      w("ir", bt("hc", "idx")),
      w("it", tt("vc", "idy")),
      w("ib", bt("vc", "idy"))
    ],
    textBounds: {
      left: "il",
      top: "it",
      right: tt("w", "ir"),
      bottom: tt("h", "ib")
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
      w("adj", 12500),
      w("a", Ft(0, "adj", 5e4)),
      w("x1", et(L("ss", "a"), 1e5)),
      w("x2", tt("r", "x1")),
      w("y2", tt("b", "x1"))
    ],
    textBounds: {
      left: "x1",
      top: "x1",
      right: "x1",
      bottom: tt("h", "y2")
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
      w("adj", 5e4),
      w("maxAdj", et(L(1e5, "w"), "ss")),
      w("a", Ft(0, "adj", "maxAdj")),
      w("x1", et(L("ss", "a"), 1e5)),
      w("x2", tt("w", "x1"))
    ],
    textBounds: {
      left: "x1",
      top: L("h", 0.12),
      right: tt("w", "x2"),
      bottom: L("h", 0.12)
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
      w("adj", 25e3),
      w("maxAdj", et(L(1e5, "w"), "ss")),
      w("a", Ft(0, "adj", "maxAdj")),
      w("x2", et(L("ss", "a"), 1e5)),
      w("x5", tt("w", "x2"))
    ],
    textBounds: {
      left: "x2",
      top: L("h", 0.12),
      right: "x2",
      bottom: L("h", 0.12)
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
      w("adj", 25e3),
      w("maxAdj", et(L(5e4, "w"), "ss")),
      w("a", Ft(0, "adj", "maxAdj")),
      w("x2", et(L("ss", "a"), 1e5)),
      w("x3", tt("w", "x2"))
    ],
    textBounds: {
      left: "x2",
      top: L("h", 0.12),
      right: "x2",
      bottom: L("h", 0.12)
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
      w("adj", 25e3),
      w("vf", 115470),
      w("maxAdj", et(L(5e4, "w"), "ss")),
      w("a", Ft(0, "adj", "maxAdj")),
      w("x1", et(L("ss", "a"), 1e5)),
      w("x2", tt("w", "x1")),
      w("vr", et(L("cy", "vf"), 1e5)),
      w("yInset", Gt("vr", 120)),
      w("y1", tt("cy", "yInset")),
      w("y2", bt("cy", "yInset"))
    ],
    textBounds: {
      left: "x1",
      top: "y1",
      right: "x1",
      bottom: tt("h", "y2")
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
  heptagon: ui(7, -90),
  triangle: {
    guides: [
      w("adj", 5e4),
      w("a", Ft(0, "adj", 1e5)),
      w("x2", et(L("w", "a"), 1e5))
    ],
    textBounds: {
      left: L("w", 0.16),
      top: L("h", 0.3),
      right: L("w", 0.16),
      bottom: L("h", 0.08)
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
      w("y1", L("h", 0.3819660113)),
      w("x2", L("w", 0.1909830056)),
      w("x3", L("w", 0.8090169944))
    ],
    textBounds: {
      left: "x2",
      top: "y1",
      right: tt("w", "x3"),
      bottom: L("h", 0.08)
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
      w("adj", 29289),
      w("a", Ft(0, "adj", 5e4)),
      w("x1", et(L("ss", "a"), 1e5)),
      w("x2", tt("w", "x1")),
      w("y2", tt("h", "x1"))
    ],
    textBounds: {
      // The reference preview keeps octagon labels noticeably wider than the
      // raw cut corner inset; using half the cut depth matches that behavior
      // more closely while still avoiding the clipped corners.
      left: et("x1", 2),
      top: et("x1", 2),
      right: et("x1", 2),
      bottom: et("x1", 2)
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
  decagon: ui(10, -90),
  dodecagon: ui(12, -90),
  diamond: {
    textBounds: {
      left: L("w", 0.18),
      top: L("h", 0.16),
      right: L("w", 0.18),
      bottom: L("h", 0.16)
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
      left: L("w", 0.16),
      top: L("h", 0.28),
      right: L("w", 0.16),
      bottom: L("h", 0.08)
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
      w("adj", 19098),
      w("a", Ft(0, "adj", 5e4)),
      w("innerRx", et(L("cx", "a"), 5e4)),
      w("innerRy", et(L("cy", "a"), 5e4))
    ],
    textBounds: {
      left: L("w", 0.24),
      top: L("h", 0.22),
      right: L("w", 0.24),
      bottom: L("h", 0.26)
    },
    elements: [
      {
        kind: "polygon",
        defaultJoin: "round",
        points: [
          { x: bt("cx", Zt("cx", -90)), y: bt("cy", Gt("cy", -90)) },
          { x: bt("cx", Zt("innerRx", -54)), y: bt("cy", Gt("innerRy", -54)) },
          { x: bt("cx", Zt("cx", -18)), y: bt("cy", Gt("cy", -18)) },
          { x: bt("cx", Zt("innerRx", 18)), y: bt("cy", Gt("innerRy", 18)) },
          { x: bt("cx", Zt("cx", 54)), y: bt("cy", Gt("cy", 54)) },
          { x: bt("cx", Zt("innerRx", 90)), y: bt("cy", Gt("innerRy", 90)) },
          { x: bt("cx", Zt("cx", 126)), y: bt("cy", Gt("cy", 126)) },
          { x: bt("cx", Zt("innerRx", 162)), y: bt("cy", Gt("innerRy", 162)) },
          { x: bt("cx", Zt("cx", 198)), y: bt("cy", Gt("cy", 198)) },
          { x: bt("cx", Zt("innerRx", 234)), y: bt("cy", Gt("innerRy", 234)) }
        ]
      }
    ]
  },
  teardrop: {
    guides: [
      w("adj", 1e5),
      w("a", Ft(0, "adj", 2e5)),
      w("tipDx", et(L("w", "a"), 2e5)),
      w("tipDy", et(L("h", "a"), 2e5)),
      w("tipX", bt("cx", "tipDx")),
      w("tipY", tt("cy", "tipDy")),
      w("topCtrlX", bt("cx", et("tipDx", 2))),
      w("rightCtrlY", tt("cy", et("tipDy", 2)))
    ],
    textBounds: {
      left: L("w", 0.146447),
      top: L("h", 0.277228),
      right: L("w", 0.146447),
      bottom: L("h", 0.277228)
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
      w("adj", 5e4),
      w("a", Ft(0, "adj", 1e5)),
      w("depth", et(L("h", "a"), 1e5)),
      w("x1", tt("w", "depth"))
    ],
    textBounds: {
      left: L("w", 0.08),
      top: L("h", 0.12),
      right: tt("w", "x1"),
      bottom: L("h", 0.12)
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
      w("adj1", 47500),
      w("adj2", 26e3),
      w("shaftInset", et(L("h", Ft(0, "adj1", 1e5)), 2e5)),
      w("headDepth", tr(et(L("w", Ft(0, "adj2", 1e5)), 1e5), "hd2")),
      w("headStart", tt("w", "headDepth")),
      w("y1", "shaftInset"),
      w("y2", tt("h", "shaftInset"))
    ],
    textBounds: {
      left: L("w", 0.08),
      top: "y1",
      right: tt("w", "headStart"),
      bottom: tt("h", "y2")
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
      w("adj1", 5e4),
      w("adj2", 2e4),
      w("shaftInset", et(L("h", Ft(0, "adj1", 1e5)), 2e5)),
      w("headStart", tt("w", et(L("w", Ft(0, "adj2", 1e5)), 1e5))),
      w("notchX", tr("shaftInset", tt("headStart", 1))),
      w("y1", "shaftInset"),
      w("y2", tt("h", "shaftInset"))
    ],
    textBounds: {
      left: L("w", 0.08),
      top: "y1",
      right: tt("w", "headStart"),
      bottom: tt("h", "y2")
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
      w("adj1", 5e4),
      w("adj2", 26e3),
      w("shaftInset", et(L("h", Ft(0, "adj1", 1e5)), 2e5)),
      w("headEnd", tr(et(L("w", Ft(0, "adj2", 1e5)), 1e5), "hd2")),
      w("y1", "shaftInset"),
      w("y2", tt("h", "shaftInset"))
    ],
    textBounds: {
      left: "headEnd",
      top: "y1",
      right: L("w", 0.08),
      bottom: tt("h", "y2")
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
      w("adj1", 5e4),
      w("adj2", 24e3),
      w("shaftInset", et(L("h", Ft(0, "adj1", 1e5)), 2e5)),
      w("sideInsetRaw", et(L("w", Ft(0, "adj2", 5e4)), 1e5)),
      w("sideInset", tr("sideInsetRaw", "hd2")),
      w("rightInset", tt("w", "sideInset")),
      w("y1", "shaftInset"),
      w("y2", tt("h", "shaftInset"))
    ],
    textBounds: {
      left: "sideInset",
      top: "y1",
      right: "sideInset",
      bottom: tt("h", "y2")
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
      w("adj1", 5e4),
      w("adj2", 25e3),
      w("shaftLeft", et(L("w", Ft(0, "adj1", 1e5)), 2e5)),
      w("shaftRight", tt("w", "shaftLeft")),
      w("headBaseYRaw", et(L("h", Ft(0, "adj2", 1e5)), 1e5)),
      w("headBaseY", tr("headBaseYRaw", "wd2"))
    ],
    textBounds: {
      left: "shaftLeft",
      top: "headBaseY",
      right: tt("w", "shaftRight"),
      bottom: L("h", 0.08)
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
      w("adj1", 5e4),
      w("adj2", 75e3),
      w("shaftLeft", et(L("w", Ft(0, "adj1", 1e5)), 2e5)),
      w("shaftRight", tt("w", "shaftLeft")),
      w("headBaseYRaw", et(L("h", Ft(0, "adj2", 1e5)), 1e5)),
      w("headBaseY", tr("headBaseYRaw", tt("h", 1)))
    ],
    textBounds: {
      left: "shaftLeft",
      top: L("h", 0.08),
      right: tt("w", "shaftRight"),
      bottom: tt("h", "headBaseY")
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
      w("adj1", 22500),
      w("adj2", 22500),
      w("adj3", 22500),
      w("shaftHalf", et(L("ss", Ft(0, "adj2", 5e4)), 1e5)),
      w("maxArmHalf", et(tt(1e5, L(Ft(0, "adj2", 5e4), 2)), 2)),
      w("armHalf", et(L("ss", Ft(0, "adj1", bt(Ft(0, "adj2", 5e4), Ft(0, "adj2", 5e4)))), 2e5)),
      w("headInset", et(L("ss", Ft(0, "adj3", "maxArmHalf")), 1e5)),
      w("armX1", tt("cx", "armHalf")),
      w("armX2", bt("cx", "armHalf")),
      w("shaftX1", tt("cx", "shaftHalf")),
      w("shaftX2", bt("cx", "shaftHalf")),
      w("armY1", tt("cy", "armHalf")),
      w("armY2", bt("cy", "armHalf")),
      w("shaftY1", tt("cy", "shaftHalf")),
      w("shaftY2", bt("cy", "shaftHalf")),
      w("headRightX", tt("w", "headInset")),
      w("headBottomY", tt("h", "headInset")),
      w("textInsetX", et(L("armHalf", "headInset"), Rr("shaftHalf", 1)))
    ],
    textBounds: {
      left: "textInsetX",
      top: "armY1",
      right: tt("w", tt("w", "textInsetX")),
      bottom: tt("h", "armY2")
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
      w("sideHeadInset", L("w", 28.35 / 175)),
      w("sideShoulderY", L("h", 69.3 / 126)),
      w("topHeadBaseY", L("h", 28.35 / 126)),
      w("topHeadInnerLeft", L("w", 59.15 / 175)),
      w("shaftLeft", L("w", 73.325 / 175)),
      w("shaftRight", L("w", 101.675 / 175)),
      w("topHeadInnerRight", L("w", 115.85 / 175)),
      w("barRight", L("w", 146.65 / 175)),
      w("barTop", L("h", 83.475 / 126)),
      w("barMid", L("h", 97.65 / 126)),
      w("barBottom", L("h", 111.825 / 126))
    ],
    textBounds: {
      left: L("w", 0.2),
      top: "topHeadBaseY",
      right: L("w", 0.2),
      bottom: tt("h", "barBottom")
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
      w("adj1", 26e3),
      w("adj2", 42e3),
      w("adj3", 18e3),
      w("a1", Ft(12e3, "adj1", 38e3)),
      w("a2", Ft(26e3, "adj2", 76e3)),
      w("a3", Ft(16e3, "adj3", 42e3)),
      w("th", et(L("ss", "a1"), 1e5)),
      w("headLen", et(L("ss", "a3"), 1e5)),
      w("shaftEndX", Rr(bt("th", 1), tt("w", "headLen"))),
      w("bendRaw", et(L("ss", "a2"), 1e5)),
      w("bend", tr("bendRaw", tt("shaftEndX", 1), tt("h", 1))),
      w("topGap", Rr(et("th", 2), L("ss", 0.1))),
      w("inner", Rr(tt(tt("bend", "th"), "topGap"), 1)),
      w("headH", Rr(bt("th", L("th", 0.12)), L("ss", 0.24))),
      w("headHalf", et("headH", 2)),
      w("headMid", bt("topGap", "headHalf")),
      w("headBottom", bt("topGap", "headH")),
      w("innerArcStartX", bt("th", "topGap"))
    ],
    textBounds: {
      left: L("w", 0.08),
      top: L("h", 0.18),
      right: L("w", 0.22),
      bottom: L("h", 0.18)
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
          { type: "OA", rx: tt("bend", "topGap"), ry: tt("bend", "topGap"), startAngle: "3cd4", sweepAngle: -54e5 },
          { type: "L", x: 0, y: "bend" },
          { type: "L", x: 0, y: "h" },
          { type: "L", x: "th", y: "h" },
          { type: "L", x: "th", y: "bend" },
          { type: "L", x: "innerArcStartX", y: "bend" },
          { type: "OA", rx: "inner", ry: "inner", startAngle: "cd2", sweepAngle: "cd4" },
          { type: "L", x: "shaftEndX", y: bt("topGap", "th") },
          { type: "L", x: "shaftEndX", y: "headBottom" },
          { type: "Z" }
        ]
      }
    ]
  },
  uturnArrow: {
    guides: [
      w("adj1", 25e3),
      w("adj2", 25e3),
      w("adj3", 3e4),
      w("adj4", 45e3),
      w("adj5", 45e3),
      w("a2", Ft(0, "adj2", 25e3)),
      w("maxAdj1", L("a2", 2)),
      w("a1", Ft(0, "adj1", "maxAdj1")),
      w("q2", et(L("a1", "ss"), "h")),
      w("q3", tt(1e5, "q2")),
      w("maxAdj3", et(L("q3", "h"), "ss")),
      w("a3", Ft(0, "adj3", "maxAdj3")),
      w("q1", bt("a3", "a1")),
      w("minAdj5", et(L("q1", "ss"), "h")),
      w("a5", Ft("minAdj5", "adj5", 1e5)),
      w("th", et(L("ss", "a1"), 1e5)),
      w("aw2", et(L("ss", "a2"), 1e5)),
      w("th2", et("th", 2)),
      w("dh2", tt("aw2", "th2")),
      w("y5", et(L("h", "a5"), 1e5)),
      w("ah", et(L("ss", "a3"), 1e5)),
      w("y4", tt("y5", "ah")),
      w("x9", tt("r", "dh2")),
      w("bw", et("x9", 2)),
      w("bs", tr("bw", "y4")),
      w("maxAdj4", et(L("bs", 1e5), "ss")),
      w("a4", Ft(0, "adj4", "maxAdj4")),
      w("bd", et(L("ss", "a4"), 1e5)),
      w("bd3", tt("bd", "th")),
      w("bd2", Rr("bd3", 0)),
      w("x3", bt("th", "bd2")),
      w("x8", tt("r", "aw2")),
      w("x6", tt("x8", "aw2")),
      w("x7", bt("x6", "dh2")),
      w("x4", tt("x9", "bd")),
      w("x5", tt("x7", "bd2"))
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
      w("sideX", L("w", 0.25)),
      w("headBaseY", L("h", 29.25 / 123)),
      w("armY", L("h", 64.5 / 123)),
      w("barY", L("h", 79.125 / 123)),
      w("leftShoulderY", L("h", 93.75 / 123)),
      w("bodyBottomY", L("h", 108.375 / 123)),
      w("shaftLeft", L("w", 0.625)),
      w("headLeft", L("w", 0.5)),
      w("headTipX", L("w", 0.75)),
      w("shaftRight", L("w", 0.875))
    ],
    textBounds: {
      left: "sideX",
      top: "barY",
      right: tt("w", "shaftRight"),
      bottom: tt("h", "bodyBottomY")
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
      w("adj1", 25e3),
      w("adj2", 25e3),
      w("adj3", 25e3),
      w("a1", Ft(0, "adj1", 5e4)),
      w("a2", Ft(0, "adj2", 5e4)),
      w("a3", Ft(0, "adj3", 5e4)),
      w("y1", et(L("ss", "a3"), 1e5)),
      w("dx1", et(L("ss", "a2"), 5e4)),
      w("x1", tt("r", "dx1")),
      w("dx3", et(L("ss", "a2"), 1e5)),
      w("x3", tt("r", "dx3")),
      w("dx2", et(L("ss", "a1"), 2e5)),
      w("x2", tt("x3", "dx2")),
      w("x4", bt("x3", "dx2")),
      w("dy2", et(L("ss", "a1"), 1e5)),
      w("y2", tt("b", "dy2"))
    ],
    textBounds: {
      left: "l",
      top: "y2",
      right: tt("w", "x4"),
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
      w("adj1", 25e3),
      w("adj2", 25e3),
      w("adj3", 25e3),
      w("adj4", 64977),
      w("maxAdj2", et(L(5e4, "h"), "ss")),
      w("a2", Ft(0, "adj2", "maxAdj2")),
      w("maxAdj1", L("a2", 2)),
      w("a1", Ft(0, "adj1", "maxAdj1")),
      w("maxAdj3", et(L(1e5, "w"), "ss")),
      w("a3", Ft(0, "adj3", "maxAdj3")),
      w("q2", et(L("a3", "ss"), "w")),
      w("maxAdj4", tt(1e5, "q2")),
      w("a4", Ft(0, "adj4", "maxAdj4")),
      w("dy1", et(L("ss", "a2"), 1e5)),
      w("dy2", et(L("ss", "a1"), 2e5)),
      w("y1", tt("vc", "dy1")),
      w("y2", tt("vc", "dy2")),
      w("y3", bt("vc", "dy2")),
      w("y4", bt("vc", "dy1")),
      w("dx3", et(L("ss", "a3"), 1e5)),
      w("x3", tt("r", "dx3")),
      w("x2", et(L("w", "a4"), 1e5)),
      w("x1", et("x2", 2))
    ],
    textBounds: {
      left: "l",
      top: "t",
      right: tt("w", "x2"),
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
      w("headRight", L("w", 22 / 120)),
      w("bodyLeft", L("w", 42.028 / 120)),
      w("headTop", L("h", 22 / 88)),
      w("shaftTop", L("h", 33 / 88)),
      w("shaftBottom", L("h", 55 / 88)),
      w("headBottom", L("h", 66 / 88))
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
      w("adj1", 25e3),
      w("adj2", 25e3),
      w("adj3", 25e3),
      w("adj4", 48123),
      w("maxAdj2", et(L(5e4, "h"), "ss")),
      w("a2", Ft(0, "adj2", "maxAdj2")),
      w("maxAdj1", L("a2", 2)),
      w("a1", Ft(0, "adj1", "maxAdj1")),
      w("maxAdj3", et(L(5e4, "w"), "ss")),
      w("a3", Ft(0, "adj3", "maxAdj3")),
      w("q2", et(L("a3", "ss"), "wd2")),
      w("maxAdj4", tt(1e5, "q2")),
      w("a4", Ft(0, "adj4", "maxAdj4")),
      w("dy1", et(L("ss", "a2"), 1e5)),
      w("dy2", et(L("ss", "a1"), 2e5)),
      w("y1", tt("vc", "dy1")),
      w("y2", tt("vc", "dy2")),
      w("y3", bt("vc", "dy2")),
      w("y4", bt("vc", "dy1")),
      w("x1", et(L("ss", "a3"), 1e5)),
      w("x4", tt("r", "x1")),
      w("dx2", et(L("w", "a4"), 2e5)),
      w("x2", tt("hc", "dx2")),
      w("x3", bt("hc", "dx2"))
    ],
    textBounds: {
      left: "x2",
      top: "t",
      right: tt("w", "x3"),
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
      w("bodyTop", L("h", 29.76955 / 85)),
      w("neckTop", L("h", 21.25 / 85)),
      w("shaftLeft", L("w", 48.375 / 118)),
      w("shaftRight", L("w", 69.625 / 118)),
      w("neckLeft", L("w", 37.75 / 118)),
      w("neckRight", L("w", 80.25 / 118))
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
      w("adj1", 18515),
      w("adj2", 18515),
      w("adj3", 18515),
      w("adj4", 48123),
      w("a2", Ft(0, "adj2", 5e4)),
      w("maxAdj1", L("a2", 2)),
      w("a1", Ft(0, "adj1", "maxAdj1")),
      w("maxAdj3", tt(5e4, "a2")),
      w("a3", Ft(0, "adj3", "maxAdj3")),
      w("q2", L("a3", 2)),
      w("maxAdj4", tt(1e5, "q2")),
      w("a4", Ft("a1", "adj4", "maxAdj4")),
      w("dx2", et(L("ss", "a2"), 1e5)),
      w("dx3", et(L("ss", "a1"), 2e5)),
      w("ah", et(L("ss", "a3"), 1e5)),
      w("dx1", et(L("w", "a4"), 2e5)),
      w("dy1", et(L("h", "a4"), 2e5)),
      w("x8", tt("r", "ah")),
      w("x2", tt("hc", "dx1")),
      w("x7", bt("hc", "dx1")),
      w("x3", tt("hc", "dx2")),
      w("x6", bt("hc", "dx2")),
      w("x4", tt("hc", "dx3")),
      w("x5", bt("hc", "dx3")),
      w("y8", tt("b", "ah")),
      w("y2", tt("vc", "dy1")),
      w("y7", bt("vc", "dy1")),
      w("y3", tt("vc", "dx2")),
      w("y6", bt("vc", "dx2")),
      w("y4", tt("vc", "dx3")),
      w("y5", bt("vc", "dx3"))
    ],
    textBounds: {
      left: "x2",
      top: "y2",
      right: tt("w", "x7"),
      bottom: tt("h", "y7")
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
      w("stripeWidth", L("w", 1.9375 / 157)),
      w("stripeGap", L("w", 1.9375 / 157)),
      w("stripeX1", 0),
      w("stripeX2", L("w", 3.875 / 157)),
      w("bodyLeft", L("w", 9.6875 / 157)),
      w("headStart", L("w", 126 / 157)),
      w("shaftInset", L("h", 0.25)),
      w("y1", "shaftInset"),
      w("y2", tt("h", "shaftInset"))
    ],
    textBounds: {
      left: "bodyLeft",
      top: "y1",
      right: tt("w", "headStart"),
      bottom: tt("h", "y2")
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
          { x: bt("stripeX1", "stripeWidth"), y: "y1" },
          { x: bt("stripeX1", "stripeWidth"), y: "y2" },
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
          { x: bt("stripeX2", "stripeWidth"), y: "y1" },
          { x: bt("stripeX2", "stripeWidth"), y: "y2" },
          { x: "stripeX2", y: "y2" }
        ]
      }
    ]
  },
  cube: {
    guides: [
      w("adj", 25e3),
      w("a", Ft(0, "adj", 1e5)),
      w("y1", et(L("ss", "a"), 1e5)),
      w("y4", tt("b", "y1")),
      w("y2", et("y4", 2)),
      w("y3", et(bt("y1", "b"), 2)),
      w("x4", tt("r", "y1")),
      w("x2", et("x4", 2)),
      w("x3", et(bt("y1", "r"), 2))
    ],
    textBounds: {
      left: "l",
      top: "y1",
      right: tt("w", "x4"),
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
}, ey = {
  left: 0,
  top: 0,
  right: 0,
  bottom: 0
}, au = {
  upDownArrow: {
    base: "leftRightArrow",
    swapAxes: !0,
    transform: "rotate90"
  }
};
function su(t, e) {
  const r = au[t];
  if (r) {
    const c = r.swapAxes ? {
      ...e,
      width: e.height,
      height: e.width
    } : e, l = su(r.base, c);
    if (!l)
      return;
    if (!r.transform)
      return l;
    const d = document.createElementNS("http://www.w3.org/2000/svg", "g");
    return d.appendChild(l), d.setAttribute("transform", ry(r.transform, e)), d;
  }
  const n = iu[t];
  if (!n)
    return;
  const o = Object.entries(e.adjustments ?? {}).map(([c, l]) => ({
    name: c,
    value: l
  })), i = ou(e.width, e.height, [...n.guides ?? [], ...o]), a = n.elements.map((c) => oy(c, e, i));
  if (a.length === 1)
    return a[0];
  const s = document.createElementNS("http://www.w3.org/2000/svg", "g");
  for (const c of a)
    s.appendChild(c);
  return s;
}
function cu(t, e) {
  const r = au[t];
  if (r) {
    const a = r.swapAxes ? {
      ...e,
      width: e.height,
      height: e.width
    } : e, s = cu(r.base, a);
    return s ? r.transform ? ny(s, r.transform, e.width, e.height) : s : void 0;
  }
  const n = iu[t];
  if (!n?.textBounds)
    return;
  const o = Object.entries(e.adjustments ?? {}).map(([a, s]) => ({ name: a, value: s })), i = ou(e.width, e.height, [...n.guides ?? [], ...o]);
  return {
    left: i.resolve(n.textBounds.left),
    top: i.resolve(n.textBounds.top),
    right: i.resolve(n.textBounds.right),
    bottom: i.resolve(n.textBounds.bottom)
  };
}
function ry(t, e) {
  switch (t) {
    case "mirrorX":
      return `translate(${Ot(e.width)} 0) scale(-1 1)`;
    case "rotate90":
      return `translate(${Ot(e.width)} 0) rotate(90)`;
    case "rotate-90":
      return `translate(0 ${Ot(e.height)}) rotate(-90)`;
    default:
      return "";
  }
}
function ny(t, e, r, n) {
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
      return ey;
  }
}
function oy(t, e, r) {
  const n = iy(t, r);
  return ay(n, t, e, r), n;
}
function iy(t, e) {
  switch (t.kind) {
    case "path": {
      const r = document.createElementNS("http://www.w3.org/2000/svg", "path");
      return r.setAttribute("d", Yg(t.commands, e)), r;
    }
    case "polygon": {
      const r = document.createElementNS("http://www.w3.org/2000/svg", "polygon");
      return r.setAttribute("points", Vg(t.points, e)), r;
    }
    case "ellipse": {
      const r = document.createElementNS("http://www.w3.org/2000/svg", "ellipse");
      return r.setAttribute("cx", Ot(e.resolve(t.cx))), r.setAttribute("cy", Ot(e.resolve(t.cy))), r.setAttribute("rx", Ot(e.resolve(t.rx))), r.setAttribute("ry", Ot(e.resolve(t.ry))), r;
    }
    case "circle": {
      const r = document.createElementNS("http://www.w3.org/2000/svg", "circle");
      return r.setAttribute("cx", Ot(e.resolve(t.cx))), r.setAttribute("cy", Ot(e.resolve(t.cy))), r.setAttribute("r", Ot(e.resolve(t.r))), r;
    }
    default:
      return document.createElementNS("http://www.w3.org/2000/svg", "g");
  }
}
function ay(t, e, r, n) {
  const o = xc(e.fill, r), i = xc(e.stroke ?? "stroke", r), a = sy(e, r, n);
  if (t.setAttribute("fill", o), t.setAttribute("stroke", i), i !== "none" ? t.setAttribute("stroke-width", String(a)) : t.removeAttribute("stroke-width"), e.fillRule && t.setAttribute("fill-rule", e.fillRule), e.clipRule && t.setAttribute("clip-rule", e.clipRule), e.fillOpacity != null) {
    const s = o === "transparent" ? 0 : e.fillOpacity;
    t.setAttribute("fill-opacity", Ot(s));
  }
  e.applyLineStyles !== !1 && i !== "none" && r.applyLineStyles(t, r.line, { defaultJoin: e.defaultJoin }), e.applyDashPattern && (e.applyLineStyles === !1 || i === "none") && r.applyDashPattern(t, r.line), e.lineCap && t.setAttribute("stroke-linecap", e.lineCap), e.defaultJoin && e.defaultJoin !== "miter" && r.line?.lineJoin === "miter" && t.setAttribute("stroke-linejoin", e.defaultJoin), e.coerceMiterJoin && r.line?.lineJoin === "miter" && t.setAttribute("stroke-linejoin", e.coerceMiterJoin), e.lineJoin && t.setAttribute("stroke-linejoin", e.lineJoin);
}
function xc(t, e) {
  switch (t) {
    case void 0:
    case "fill":
      return e.fill;
    case "lightenMore":
      return Jr(e.fill, "lightenMore");
    case "lighten":
      return Jr(e.fill, "lighten");
    case "lightenLess":
      return Jr(e.fill, "lightenLess");
    case "darken":
      return Jr(e.fill, "darken");
    case "darkenLess":
      return Jr(e.fill, "darkenLess");
    case "stroke":
      return e.stroke;
    case "none":
      return "none";
    default:
      return t;
  }
}
function Jr(t, e) {
  if (!/^#[0-9a-f]{6}$/i.test(t))
    return t;
  switch (e) {
    case "lightenMore":
      return Do(t, 0.5);
    case "lighten":
      return Do(t, 0.42);
    case "lightenLess":
      return Do(t, 0.24);
    case "darken":
      return xi(t, 0.62);
    case "darkenLess":
      return xi(t, 0.8);
    default:
      return t;
  }
}
function sy(t, e, r) {
  const n = t.strokeWidth != null ? r.resolve(t.strokeWidth) : e.strokeWidth;
  return t.minStrokeWidth == null ? n : Math.max(n, t.minStrokeWidth);
}
function Gn(t, e, r = {}) {
  return jf(() => {
    const n = r.mediaRegistry ?? new Fl(e), o = document.createElement("div");
    o.className = ["pptxv-slide", r.thumbnail ? "pptxv-slide--thumbnail" : "", r.className ?? ""].filter(Boolean).join(" "), o.style.position = "relative", o.style.width = `${t.width}px`, o.style.height = `${t.height}px`, ta(o, t.background, n);
    for (const i of t.items)
      o.appendChild(cy(i, n, r, t.id));
    return o;
  }, Hn(e)?.aliases);
}
function cy(t, e, r, n) {
  return t.kind === "text" ? ly(t, e) : t.kind === "shape" ? uy(t, e) : t.kind === "image" ? yy(t.mediaId, t, e) : t.kind === "media" ? vy(t, e) : t.kind === "ole" ? xy(t, e, r, n) : t.kind === "table" ? Ay(t, e) : t.kind === "chart" ? Ey(t, e) : Gy(t.transform, t.label);
}
function No(t) {
  const e = t.opacity;
  return typeof e == "number" && Number.isFinite(e) ? e : void 0;
}
function lr(t, e, r) {
  const n = document.createElement("div");
  n.className = e, n.style.left = `${t.x}px`, n.style.top = `${t.y}px`, n.style.width = `${Math.max(t.width, 1)}px`, n.style.height = `${Math.max(t.height, 1)}px`, n.style.position = "absolute", n.style.transformOrigin = "center center";
  const o = [];
  return t.flipH && o.push("scaleX(-1)"), t.flipV && o.push("scaleY(-1)"), t.rotation && o.push(`rotate(${t.rotation}deg)`), o.length && (n.style.transform = o.join(" ")), r != null && (n.style.opacity = String(r)), n;
}
function ly(t, e) {
  const r = t.transform.width <= 0, n = t.transform.height <= 0, o = lr(t.transform, "pptxv-item pptxv-item--text", No(t));
  (r || n) && dy(o, r, n), t.placeholder?.type && (o.dataset.placeholderType = t.placeholder.type), t.placeholder?.idx && (o.dataset.placeholderIdx = t.placeholder.idx), Yy(o, t.textFrame), Da(o, t.fill, t.line, e), Cn(o, t.shadow);
  const i = ea(t.textFrame, ix(t.fill) ?? "#111827", {
    omitPlaceholderBulletLabels: !!t.placeholder?.type,
    availableWidth: r ? void 0 : t.transform.width,
    availableHeight: n ? void 0 : t.transform.height
  });
  return r && (i.style.width = "auto"), n && (i.style.height = "auto"), t.fill.type === "picture" && (i.style.position = "relative", i.style.zIndex = "1"), o.appendChild(i), Mn(o, t, !Oa(t.textFrame)), o;
}
function dy(t, e, r) {
  e && (t.style.width = "auto", t.style.minWidth = "fit-content"), r && (t.style.height = "auto");
  const n = e ? "-50%" : "0", o = r ? "-50%" : "0", i = t.style.transform;
  t.style.transform = [`translate(${n}, ${o})`, i].filter(Boolean).join(" "), t.style.transformOrigin = "0 0";
}
function uy(t, e) {
  const r = lr(t.transform, "pptxv-item pptxv-item--shape", No(t));
  r.dataset.shapeType = t.shapeType, t.placeholder?.type && (r.dataset.placeholderType = t.placeholder.type), t.placeholder?.idx && (r.dataset.placeholderIdx = t.placeholder.idx), Cn(r, t.shadow);
  const n = ex(t), o = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  o.setAttribute(
    "viewBox",
    `${-n} ${-n} ${Math.max(t.transform.width, 1) + n * 2} ${Math.max(t.transform.height, 1) + n * 2}`
  ), o.setAttribute("width", `${Math.max(t.transform.width, 1) + n * 2}`), o.setAttribute("height", `${Math.max(t.transform.height, 1) + n * 2}`), o.setAttribute("overflow", "visible"), o.style.position = "absolute", o.style.left = `${-n}px`, o.style.top = `${-n}px`, o.style.pointerEvents = "none", o.classList.add("pptxv-shape-svg");
  const i = Vy(t, e);
  if (i.defs.length) {
    const a = document.createElementNS("http://www.w3.org/2000/svg", "defs");
    for (const s of i.defs)
      a.appendChild(s);
    o.appendChild(a);
  }
  if (o.appendChild(i.node), r.appendChild(o), t.textFrame && lx(t.textFrame)) {
    const a = ea(t.textFrame, t.line?.color ?? "#111827", {
      omitPlaceholderBulletLabels: !!t.placeholder?.type
    });
    a.classList.add("pptxv-shape-text"), fy(a, t), r.appendChild(a);
  }
  return Mn(r, t, !t.textFrame || !Oa(t.textFrame)), r;
}
function fy(t, e) {
  t.style.position = "absolute";
  const r = e.geometry?.type === "custom" ? e.textBounds : void 0, n = r ?? hy(e), o = Math.max(1, e.transform.width - n.left - n.right), i = Math.max(1, e.transform.height - n.top - n.bottom);
  if (t.style.left = `${n.left}px`, t.style.right = "", t.style.width = `${o}px`, t.style.height = "auto", t.style.maxHeight = `${i}px`, t.style.bottom = "", t.style.transform = "", e.textFrame?.verticalAlign === "middle" || !r && e.placeholder?.type === "title") {
    const a = r ? n.top + i / 2 : e.transform.height / 2;
    t.style.top = `${Number(a.toFixed(3))}px`, t.style.transform = "translateY(-50%)";
    return;
  }
  if (e.textFrame?.verticalAlign === "bottom") {
    t.style.top = "", t.style.bottom = `${n.bottom}px`;
    return;
  }
  t.style.top = `${n.top}px`;
}
function hy(t) {
  if (my(t))
    return ee(t.transform.width, t.transform.height, 0, 0, 0, 0);
  const e = t.textBounds ?? (t.geometry?.type === "preset" ? cu(t.shapeType, {
    width: t.transform.width,
    height: t.transform.height,
    adjustments: t.geometry.adjustments
  }) : void 0);
  if (e)
    return vc(t, lu(e));
  const r = t.transform.width, n = t.transform.height, o = ee(r, n, 0.08, 0.08, 0.08, 0.08);
  let i;
  switch (t.shapeType) {
    case "ellipse":
      i = ee(r, n, 0, 0, 0, 0);
      break;
    case "diamond":
      i = ee(r, n, 0.18, 0.16, 0.18, 0.16);
      break;
    case "hexagon":
    case "octagon":
    case "decagon":
    case "dodecagon":
      i = ee(r, n, 0.16, 0.12, 0.16, 0.12);
      break;
    case "pentagon":
      i = ee(r, n, 0.14, 0.2, 0.14, 0.08);
      break;
    case "heptagon":
      i = ee(r, n, 0.14, 0.14, 0.14, 0.12);
      break;
    case "triangle":
    case "rtTriangle":
      i = ee(r, n, 0.16, 0.3, 0.16, 0.08);
      break;
    case "trapezoid":
    case "parallelogram":
      i = ee(r, n, 0.18, 0.12, 0.18, 0.12);
      break;
    case "chevron":
      i = ee(r, n, 0.12, 0.12, 0.2, 0.12);
      break;
    case "rightArrow":
    case "stripedRightArrow":
    case "notchedRightArrow":
    case "rightArrowCallout":
      i = ee(r, n, 0.08, 0.16, 0.3, 0.16);
      break;
    case "leftArrow":
    case "leftArrowCallout":
      i = ee(r, n, 0.3, 0.16, 0.08, 0.16);
      break;
    case "upArrow":
    case "upArrowCallout":
      i = ee(r, n, 0.16, 0.28, 0.16, 0.1);
      break;
    case "downArrow":
      i = ee(r, n, 0.16, 0.1, 0.16, 0.28);
      break;
    case "leftRightArrow":
    case "leftRightArrowCallout":
      i = ee(r, n, 0.24, 0.16, 0.24, 0.16);
      break;
    case "upDownArrow":
      i = ee(r, n, 0.16, 0.24, 0.16, 0.24);
      break;
    case "quadArrow":
    case "quadArrowCallout":
      i = ee(r, n, 0.24, 0.24, 0.24, 0.24);
      break;
    case "bentArrow":
    case "bentUpArrow":
    case "uturnArrow":
    case "leftUpArrow":
    case "leftRightUpArrow":
      i = ee(r, n, 0.18, 0.2, 0.18, 0.18);
      break;
    case "homePlate":
      i = ee(r, n, 0.08, 0.12, 0.22, 0.12);
      break;
    case "plaque":
    case "cloud":
    case "smileyFace":
    case "bevel":
    case "can":
      i = ee(r, n, 0.14, 0.14, 0.14, 0.14);
      break;
    case "pie":
    case "chord":
    case "donut":
      i = ee(r, n, 0.18, 0.18, 0.18, 0.18);
      break;
    case "frame":
    case "halfFrame":
    case "corner":
    case "diagStripe":
    case "plus":
    case "noSmoking":
    case "arc":
    case "line":
      i = o;
      break;
    default:
      i = o;
      break;
  }
  return vc(t, i);
}
const py = /* @__PURE__ */ new Set([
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
function my(t) {
  return t.geometry?.type === "custom" ? !0 : py.has(t.shapeType);
}
function vc(t, e) {
  const r = gy(t);
  if (r <= 0)
    return e;
  const n = Math.max(t.transform.width, 1), o = Math.max(t.transform.height, 1), i = Math.max((n - 1) / 2, 0), a = Math.max((o - 1) / 2, 0);
  return lu({
    left: Math.min(e.left + r, i),
    top: Math.min(e.top + r, a),
    right: Math.min(e.right + r, i),
    bottom: Math.min(e.bottom + r, a)
  });
}
function gy(t) {
  const e = Math.max(t.line?.width ?? 0, 0);
  return e <= 2 || t.shapeType === "line" ? 0 : Number(Math.min(Math.max((e - 2) * 0.45, 0), 8).toFixed(3));
}
function lu(t) {
  return {
    left: Number(Math.max(t.left, 0).toFixed(3)),
    top: Number(Math.max(t.top, 0).toFixed(3)),
    right: Number(Math.max(t.right, 0).toFixed(3)),
    bottom: Number(Math.max(t.bottom, 0).toFixed(3))
  };
}
function ee(t, e, r, n, o, i) {
  return {
    left: Number((t * r).toFixed(3)),
    top: Number((e * n).toFixed(3)),
    right: Number((t * o).toFixed(3)),
    bottom: Number((e * i).toFixed(3))
  };
}
function yy(t, e, r) {
  const n = lr(e.transform, "pptxv-item pptxv-item--image", No(e));
  Da(n, e.fill, e.line, r), Cn(n, e.shadow);
  const o = document.createElement("img");
  return o.className = "pptxv-image", o.src = r.getUrl(t), o.alt = e.name ?? "slide-image", Pa(n, o, e.crop, "contain"), o.draggable = !1, n.appendChild(o), Mn(n, e, !0), n;
}
function xy(t, e, r, n) {
  const o = lr(t.transform, "pptxv-item pptxv-item--ole"), i = t.name ?? t.programId ?? "";
  o.dataset.oleName = i;
  const a = document.createElement("span");
  a.className = "pptxv-ole-label", o.appendChild(a);
  const s = uu(t.posterMediaId, i, e), c = t.attachmentId, l = r.thumbnail ? void 0 : r.openAttachment;
  if (s && (a.hidden = !0, s.className = "pptxv-image", t.opacity !== void 0 && (s.style.opacity = String(t.opacity)), Pa(o, s, t.crop, "fill"), s.addEventListener("error", () => {
    s.remove(), a.hidden = !1;
  }, { once: !0 }), o.prepend(s)), l && c) {
    const d = document.createElement("button");
    d.type = "button", d.className = "pptxv-ole-open", d.id = `pptxv-${n}-${t.id}-attachment`, d.append(document.createElement("span")), d.addEventListener("click", () => l(c, d)), o.appendChild(d);
  }
  return du(o, r.translate ?? ((d) => d)), o;
}
function du(t, e) {
  const r = t.dataset.oleName || e("Embedded object"), n = t.querySelector(".pptxv-ole-label");
  n && (n.textContent = r);
  const o = t.querySelector(".pptxv-ole-open");
  if (o) {
    const i = e("Open attachment");
    o.setAttribute("aria-label", t.dataset.oleName ? `${i} · ${r}` : i), o.firstElementChild.textContent = i;
  } else
    t.querySelector("img")?.setAttribute("alt", r);
}
function vy(t, e) {
  const r = lr(
    t.transform,
    `pptxv-item pptxv-item--media pptxv-item--media-${t.mediaType}`,
    No(t)
  );
  if (r.dataset.mediaType = t.mediaType, Da(r, t.fill, t.line, e), Cn(r, t.shadow), t.mediaType === "video")
    r.appendChild(by(t, e));
  else {
    r.style.width = "0px", r.style.height = "0px", r.style.overflow = "visible";
    const n = document.createElement("audio");
    n.className = "pptxv-media-player pptxv-media-player--audio", fu(n, t.mediaId, e), n.style.position = "absolute", n.style.left = "0px", n.style.top = "0px", n.style.transform = "translate(-50%)", n.style.zIndex = "1", r.appendChild(n);
  }
  return r;
}
function by(t, e) {
  const r = document.createElement("div");
  r.className = "pptxv-media-stage";
  const n = document.createElement("div");
  n.className = "pptxv-media-poster-frame", wy(n, t.transform);
  const o = uu(t.posterMediaId, t.name ?? "video-poster", e);
  o && (o.className = "pptxv-media-poster pptxv-media-poster--video", Sy(n, o, t.crop), n.appendChild(o), r.appendChild(n));
  const i = document.createElement("video");
  return i.className = "pptxv-media-player pptxv-media-player--video", fu(i, t.mediaId, e, !0), i.playsInline = !0, i.setAttribute("playsinline", ""), Fy(i, t.transform, t.crop), r.appendChild(i), r;
}
function uu(t, e, r) {
  if (!t)
    return null;
  const n = r.getUrl(t);
  if (!n)
    return null;
  const o = document.createElement("img");
  return o.src = n, o.alt = "", o.draggable = !1, o;
}
function fu(t, e, r, n = !0) {
  const o = r.getUrl(e);
  o && (t.src = o, t.setAttribute("src", o)), t.controls = n, n ? t.setAttribute("controls", "") : t.removeAttribute("controls"), t.preload = "metadata", t.setAttribute("preload", "metadata");
}
function Pa(t, e, r, n) {
  if (r) {
    const o = Math.max(1 - r.left - r.right, 1e-4), i = Math.max(1 - r.top - r.bottom, 1e-4);
    t.style.overflow = "hidden", e.style.position = "absolute", e.style.width = Re(100 / o), e.style.height = Re(100 / i), e.style.maxWidth = "none", e.style.maxHeight = "none", e.style.left = Re(-r.left / o * 100), e.style.top = Re(-r.top / i * 100), e.style.objectFit = "fill";
    return;
  }
  e.style.width = "100%", e.style.height = "100%", e.style.objectFit = n;
}
function wy(t, e) {
  t.style.position = "absolute", t.style.left = "0px", t.style.top = "0px", t.style.width = `${Number(e.width.toFixed(3))}px`, t.style.height = `${Number(e.height.toFixed(3))}px`, t.style.overflow = "hidden";
}
function Sy(t, e, r) {
  if (r) {
    Pa(t, e, r, "fill");
    return;
  }
  e.style.width = "100%", e.style.height = "100%";
}
function Fy(t, e, r) {
  if (t.style.position = "absolute", t.style.left = "0px", t.style.top = "0px", r) {
    const i = Math.max(1 - r.left - r.right, 1e-4), a = Math.max(1 - r.top - r.bottom, 1e-4);
    t.style.width = Re(100 / i), t.style.height = Re(100 / a), t.style.maxWidth = "none", t.style.maxHeight = "none", t.style.left = Re(-r.left / i * 100), t.style.top = Re(-r.top / a * 100);
    return;
  }
  const n = Math.max(1, Math.round(e.width)), o = Math.max(1, Math.round(e.height));
  t.width = n, t.height = o, t.setAttribute("width", String(n)), t.setAttribute("height", String(o));
}
function Ay(t, e) {
  const r = lr(t.transform, "pptxv-item pptxv-item--table");
  Cn(r, t.shadow);
  const n = document.createElement("table");
  n.className = "pptxv-table", t.rightToLeft && (n.dir = "rtl"), t.autoFitRows && (r.style.height = "auto", n.style.height = "auto");
  const o = new Set(t.hiddenColumns ?? []), i = new Set(t.hiddenRows ?? []), a = bc(t.columns, t.transform.width, o), s = t.autoFitRows ? t.rows : bc(t.rows, t.transform.height, i), c = /* @__PURE__ */ new Map();
  for (const u of t.cells) {
    const f = c.get(u.row) ?? [];
    f.push(u), c.set(u.row, f);
  }
  const l = document.createElement("colgroup");
  for (let u = 0; u < t.columns.length; u += 1) {
    const f = a[u] ?? 1, h = document.createElement("col");
    o.has(u) ? (h.style.width = "0px", h.style.visibility = "collapse") : h.style.width = `${Math.max(f, 1)}px`, l.appendChild(h);
  }
  n.appendChild(l);
  const d = document.createElement("tbody");
  t.rightToLeft && (d.dir = "ltr");
  for (let u = 0; u < t.rows.length; u += 1) {
    const f = document.createElement("tr");
    i.has(u) ? (f.style.height = "0px", f.style.visibility = "collapse") : f.style.height = `${s[u] ?? 1}px`;
    const h = c.get(u)?.sort((m, p) => m.column - p.column) ?? [];
    for (const m of h)
      m.isMergedContinuation || f.appendChild(ky(m, e, t.autoFitRows));
    d.appendChild(f);
  }
  return n.appendChild(d), r.appendChild(n), Mn(r, t, !dx(t)), r;
}
function bc(t, e, r) {
  const n = t.map((a, s) => r.has(s) ? 0 : Math.max(a, 1)), o = n.reduce((a, s) => a + s, 0);
  if (!Number.isFinite(e) || e <= 0 || o <= 0)
    return n;
  const i = e / o;
  return n.map((a) => a * i);
}
function ky(t, e, r = !1) {
  const n = document.createElement("td");
  n.className = "pptxv-table-cell", n.rowSpan = t.rowSpan, n.colSpan = t.colSpan, n.style.position = "relative", n.style.overflow = "hidden";
  const o = $f(n, t, e);
  return r ? (o.style.position = "relative", o.style.height = "auto") : (o.style.position = "absolute", o.style.inset = "0"), n;
}
const _y = {
  column: "Column chart",
  bar: "Bar chart",
  pie: "Pie chart",
  doughnut: "Doughnut chart",
  line: "Line chart",
  area: "Area chart",
  combo: "Combination chart",
  scatter: "Scatter chart",
  bubble: "Bubble chart"
}, hu = {
  eaVert: { writingMode: "vertical-rl", textOrientation: "mixed" },
  mongolianVert: { writingMode: "vertical-lr", textOrientation: "mixed" },
  wordArtVert: { writingMode: "vertical-lr", textOrientation: "upright" },
  wordArtVertRtl: { writingMode: "vertical-rl", textOrientation: "upright" }
}, Ia = 1.12;
let My, Cy = 0;
function Ey(t, e) {
  const r = lr(t.transform, "pptxv-item pptxv-item--chart"), n = Math.max(t.transform.width, 1), o = Math.max(t.transform.height, 1), i = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  i.classList.add("pptxv-chart-svg"), i.setAttribute("viewBox", `0 0 ${n} ${o}`), i.setAttribute("width", String(n)), i.setAttribute("height", String(o)), i.setAttribute("role", "img"), i.setAttribute("aria-label", t.title ?? t.name ?? _y[t.chartType]), Ar(i, t.textStyle);
  const a = /* @__PURE__ */ new Map(), s = zt("defs", {});
  t.series.forEach((O, Q) => {
    if (!O.fill) return;
    const $ = ku(`pptx-chart-${++Cy}`, O.fill, e, n, o);
    a.set(Q, $.paint), s.append(...$.defs);
  }), s.hasChildNodes() && i.appendChild(s);
  const c = t.chartType === "pie" || t.chartType === "doughnut", l = t.legendPosition ?? "right", d = t.titleStyle?.fontSize ?? t.textStyle?.fontSize ?? Math.max(12, o * 0.047), u = pu(t.titleLines, d), f = u.reduce((O, Q) => O + Q * Ia, 0), h = o * 0.02, m = o * 0.6, p = o * 0.035, g = t.titleLayout?.rotation ?? 0, v = t.titleLayout?.position, x = t.titleLayout?.verticalText ? hu[t.titleLayout.verticalText] : void 0, y = t.title && (g || v || x) ? mu(
    t.title,
    t.titleLines,
    { ...t.textStyle, ...t.titleStyle },
    d,
    f,
    g,
    x
  ) : void 0, S = l === "bottom" ? o * 0.15 : 0, F = l === "top" ? o * 0.13 : 0, k = t.titleLayout?.overlay ? o - h * 2 : m - h - F - p, M = x && y && !v ? Math.min(
    1,
    n * 0.96 / Math.max(1, y.width),
    k / Math.max(1, y.height)
  ) : 1, C = t.title && !t.titleLayout?.overlay ? Math.max(o * 0.13, h + (y?.height ?? f) * M) : o * 0.04, R = { ...t.textStyle, ...t.legendStyle }, N = R.fontSize ?? Math.max(9, o * 0.036), T = l === "left" || l === "right";
  let q = T ? n * 0.2 : 0;
  if (T && (R.scriptFonts?.eastAsia || R.scriptFonts?.complex)) {
    const $ = (c ? t.categories.slice(0, t.series[0]?.values.length ?? 0) : t.series.map((ht) => ht.name)).reduce(
      (ht, st) => Math.max(ht, gn(st, N, R)),
      0
    ) + Math.max(8, N * 0.9) * 1.35 + n * 0.025;
    q = Math.max(q, Math.min(n * 0.42, $));
  }
  const z = t.secondaryValueAxis && !t.secondaryValueAxis.hidden ? n * 0.13 : 0, X = { ...t.textStyle, ...t.categoryAxis?.textStyle }, Z = t.chartType === "bar" && !t.categoryAxis?.hidden ? Math.min(n * 0.4, t.categories.reduce((O, Q) => Math.max(O, gn(
    Q,
    X.fontSize ?? Math.max(10, o * 0.042),
    X
  )), 0) + 20) : 0, ot = Math.max(Z, n * (c ? 0.04 : 0.125)) + (l === "left" ? q : 0), K = n - n * (c ? 0.04 : 0.068) - z - (l === "right" ? q : 0), J = Math.min(m, Math.max(o * 0.08, C + F + p)), P = o - o * 0.08 - S, Y = { width: n, height: o, plotLeft: ot, plotRight: K, plotTop: J, plotBottom: P, rightAxisWidth: z, legendSideWidth: q };
  if (c ? Ty(i, t, Y) : t.chartType === "scatter" || t.chartType === "bubble" ? Ly(i, t, Y) : By(i, t, Y, a), qy(i, t, Y, a), t.title) {
    const O = zt("g", {});
    if (O.classList.add("pptxv-chart-title"), Ar(O, t.titleStyle), y) {
      const Q = xo(v?.x, n / 2, n, y.width * M), $ = y.height * M, ht = xo(v?.y, h + $ / 2, o, $);
      O.setAttribute("transform", `translate(${Q} ${ht}) rotate(${g}) scale(${M})`), zi(O, t.title, t.titleLines, u, d, 0, -f / 2, x);
    } else
      zi(O, t.title, t.titleLines, u, d, n / 2, h);
    i.appendChild(O);
  }
  return r.appendChild(i), Mn(r, t, !0), r;
}
function pu(t, e) {
  return t?.length ? t.map(
    (r) => r.reduce((n, o) => Math.max(n, o.fontSize ?? e), r.length ? 0 : e)
  ) : [e];
}
function mu(t, e, r, n, o, i, a) {
  const s = (e?.length ? e : [[{ text: t }]]).reduce(
    (h, m) => Math.max(h, m.reduce((p, g) => {
      const v = { ...r, ...g };
      if (a?.textOrientation === "upright") {
        const x = typeof Intl.Segmenter == "function" ? (My ??= new Intl.Segmenter(void 0, { granularity: "grapheme" })).segment(g.text) : g.text.replace(/[\p{Mark}\p{Format}]/gu, "");
        let y = 0;
        for (const S of x) y++;
        return p + y * (v.fontSize ?? n);
      }
      return p + hn(g.text, v.fontSize ?? n, v.fontFamily, v.bold, v.italic);
    }, 0)),
    0
  ), c = a ? o : s, l = a ? s * 1.18 : o, d = i * Math.PI / 180, u = Math.abs(Math.cos(d)), f = Math.abs(Math.sin(d));
  return { width: c * u + l * f, height: c * f + l * u };
}
function xo(t, e, r, n) {
  return t ? t.value * r + (t.mode === "edge" ? n / 2 : e) : e;
}
function zi(t, e, r, n, o, i, a, s) {
  const c = s?.writingMode === "vertical-rl" ? -1 : 1;
  (r?.length ? r : [[{ text: e }]]).forEach((l, d) => {
    const u = a + n[d] / 2, f = zt("text", {
      x: s ? c * u : i,
      y: s ? i : u,
      "text-anchor": "middle",
      "dominant-baseline": s ? "central" : "middle",
      "font-size": o
    });
    s && (f.style.writingMode = s.writingMode, f.style.textOrientation = s.textOrientation), f.setAttributeNS("http://www.w3.org/XML/1998/namespace", "xml:space", "preserve");
    for (const h of l) {
      const m = zt("tspan", {});
      Ar(m, h, s ? h.text : void 0), m.textContent = h.text, f.appendChild(m);
    }
    t.appendChild(f), a += n[d] * Ia;
  });
}
function Ty(t, e, r) {
  const n = (r.plotLeft + r.plotRight) / 2, o = (r.plotTop + r.plotBottom) / 2, i = Math.max(0.5, Math.min(r.plotRight - r.plotLeft, r.plotBottom - r.plotTop) / 2), a = e.chartType === "doughnut" ? i * (e.holeSize ?? 50) / 100 : 0, s = e.chartType === "pie" ? e.series.slice(0, 1) : e.series, c = (i - a) / Math.max(1, s.length), l = ((e.firstSliceAngle ?? 0) - 90) * Math.PI / 180, d = (f, h) => `${n + f * Math.cos(h)} ${o + f * Math.sin(h)}`, u = (f, h, m, p) => {
    const g = m > 0 ? 1 : 0;
    return p ? `A ${f} ${f} 0 0 ${g} ${d(f, h + m / 2)} A ${f} ${f} 0 0 ${g} ${d(f, h)}` : `A ${f} ${f} 0 ${Math.abs(m) > Math.PI ? 1 : 0} ${g} ${d(f, h + m)}`;
  };
  s.forEach((f, h) => {
    const m = f.values.map((S) => S != null && Number.isFinite(S) ? Math.abs(S) : 0), p = m.reduce((S, F) => Math.max(S, F), 0);
    if (p === 0) return;
    const g = m.reduce((S, F) => S + F / p, 0), v = a + c * h, x = v + c;
    let y = l;
    m.forEach((S, F) => {
      const k = S / p / g;
      if (k === 0) return;
      const M = k * Math.PI * 2, C = y + M, R = k === 1, N = `M ${d(x, y)} ${u(x, y, M, R)}`, T = v > 0 ? R ? `${N} Z M ${d(v, y)} ${u(v, y, -M, !0)} Z` : `${N} L ${d(v, C)} ${u(v, C, -M, !1)} Z` : R ? `${N} Z` : `${N} L ${n} ${o} Z`, q = f.pointStyles?.[F] ?? f, z = zt("path", {
        d: T,
        fill: re(q.color, q.alpha),
        "fill-rule": "evenodd",
        "data-series-index": h,
        "data-category-index": F
      });
      z.classList.add("pptxv-chart-slice"), z.setAttribute("data-value", String(f.values[F])), z.setAttribute("data-percentage", String(k * 100));
      const X = zt("title", {});
      X.textContent = `${e.categories[F] || F + 1}: ${f.values[F]}`, z.appendChild(X), t.appendChild(z), y = C;
    });
  });
}
function vo(t, e) {
  return t.xValues === void 0 ? e + 1 : t.xValues[e] ?? null;
}
function gu(t) {
  return Math.max(t.values.length, t.xValues?.length ?? 0);
}
function yu(t, e, r) {
  const n = t.bubbleSizes?.[e];
  return n && (n > 0 || r) ? n : null;
}
function Ly(t, e, r) {
  const n = { min: 1 / 0, max: -1 / 0 }, o = { min: 1 / 0, max: -1 / 0 }, i = e.chartType === "bubble", a = e.bubble?.showNegative ?? !1;
  let s = 0;
  for (const C of e.series) {
    const R = i ? C.bubbleSizes?.length ?? 0 : gu(C);
    for (let N = 0; N < R; N++) {
      const T = vo(C, N), q = C.values[N] ?? (e.displayBlanksAs === "zero" ? 0 : null);
      if (!(T == null || q == null) && !(e.xValueAxis?.logBase && T <= 0 || e.valueAxis?.logBase && q <= 0)) {
        if (i) {
          const z = yu(C, N, a);
          if (z == null) continue;
          s = Math.max(s, Math.abs(z));
        }
        n.min = Math.min(n.min, T), n.max = Math.max(n.max, T), o.min = Math.min(o.min, q), o.max = Math.max(o.max, q);
      }
    }
  }
  const c = s > 0 ? (e.bubble?.scale ?? 100) / 800 : 0, l = (C, R) => {
    const N = {
      style: { ...R, textStyle: { ...e.textStyle, ...R?.textStyle } },
      secondary: !1,
      fractional: !0,
      percent: !1
    };
    if (c > 0 && (C = Ny(C, R, c)), R?.logBase) return { ...N, ...Hy(R, C, R.logBase) };
    if (Number.isFinite(C.min) || (C = { min: 0, max: 1 }), C.min === C.max) {
      const T = Math.max(Math.abs(C.min) * 0.1, 1);
      C = { min: C.min - T, max: C.max + T };
    }
    return { ...N, ...Au(R, C, !0, !1, !1) };
  }, d = l(n, e.xValueAxis), u = l(o, e.valueAxis);
  if (!u.style?.hidden && u.style?.tickLabelPosition === "high") {
    const C = u.style?.textStyle ?? {}, R = C.fontSize ?? Math.max(9, r.height * 0.036), T = ja(u).map((z) => $a(z, u)).reduce((z, X) => Math.max(z, gn(X, R, C)), 0), q = Math.min(r.width * 0.25, T + 10);
    r.plotRight -= q, r.rightAxisWidth += q;
  }
  const f = xu(e, r, u, void 0, 0, d), { plotLeft: h, plotRight: m, plotTop: p, plotBottom: g } = r, v = (C, R, N) => {
    const T = C.logBase ? Math.log : (X) => X, q = T(C.min), z = T(C.max) - q;
    return { ...C, position: (X) => {
      const Z = (T(X) - q) / z;
      return R + (N - R) * (C.style?.reversed ? 1 - Z : Z);
    } };
  }, x = v(d, h, m), y = v(u, g, p), S = (C) => {
    const R = C.style?.crossesAt;
    return C.position(R === "min" ? C.min : R === "max" ? C.max : Math.max(C.min, Math.min(C.max, R ?? 0)));
  }, F = S(y), k = S(x);
  if (cn(t, r, x, !0, { name: "x", crossing: F }), cn(t, r, y, !1, { name: "y", crossing: k }), i)
    Ry(t, e, r, x, y, s, c);
  else {
    const C = { series: e.series };
    Su(t, e, C, r, 0, (R, N) => {
      const T = vo(N, R);
      return T == null ? null : x.position(T);
    }, y.position);
  }
  x.style?.hidden || M("x", h, F, m, F, x.style?.line), y.style?.hidden || M("y", k, p, k, g, y.style?.line), vu(t, r, f);
  function M(C, R, N, T, q, z) {
    const X = zt("line", { x1: R, y1: N, x2: T, y2: q, "data-axis": C });
    X.classList.add("pptxv-chart-axis", "pptxv-chart-axis-line"), _e(X, z), t.appendChild(X);
  }
}
function Ny(t, e, r) {
  const n = e?.logBase, o = e?.min !== void 0 && (!n || e.min > 0) ? e.min : void 0, i = e?.max !== void 0 && (!n || e.max > 0) ? e.max : void 0;
  if (o !== void 0 && i !== void 0) return t;
  const a = n ? Math.log : (f) => f, s = a(o ?? t.min), c = a(i ?? t.max), l = c > s ? c - s : n ? Math.log(n) : Math.max(1, Math.abs(s) * 0.2), d = o === void 0 && i === void 0 ? 2 : 1, u = l * r / (1 - r * d);
  return n ? { min: Math.max(Number.MIN_VALUE, Math.exp(s - u)), max: Math.min(Number.MAX_VALUE, Math.exp(c + u)) } : { min: s - u, max: c + u };
}
function Ry(t, e, r, n, o, i, a) {
  if (a <= 0) return;
  const s = Ro(r), c = Math.min(r.plotRight - r.plotLeft, r.plotBottom - r.plotTop) * a, l = e.bubble?.sizeRepresents === "width", d = e.bubble?.showNegative ?? !1;
  e.series.forEach((u, f) => {
    u.bubbleSizes?.forEach((h, m) => {
      const p = yu(u, m, d), g = vo(u, m), v = u.values[m] ?? (e.displayBlanksAs === "zero" ? 0 : null);
      if (p == null || g == null || v == null) return;
      const x = n.position(g), y = o.position(v);
      if (!Number.isFinite(x) || !Number.isFinite(y)) return;
      const S = Math.abs(p) / i, F = c * (l ? S : Math.sqrt(S)), k = u.pointStyles?.[m], M = zt("circle", {
        cx: x,
        cy: y,
        r: F,
        fill: re(k?.color ?? u.color, k ? k.alpha : u.alpha),
        "data-series-index": f,
        "data-category-index": m,
        "data-x-value": g,
        "data-value": v,
        "data-size-value": p
      });
      M.classList.add("pptxv-chart-bubble"), _e(M, k?.line === void 0 ? u.line : k.line);
      const C = zt("title", {});
      C.textContent = `${u.name}: (${g}, ${v}), ${p}`, M.appendChild(C), s.appendChild(M);
    });
  }), t.appendChild(s);
}
function By(t, e, r, n) {
  const o = e.chartType === "bar", i = e.series.reduce(($, ht) => Math.max($, ht.values.length), Math.max(e.categories.length, 1)), a = e.plotGroups?.length ? e.plotGroups.map(($) => ({ ...$, series: $.seriesIndices.map((ht) => e.series[ht]) })) : [{
    chartType: e.chartType === "line" || e.chartType === "area" ? e.chartType : o ? "bar" : "column",
    grouping: e.grouping,
    series: e.series,
    gapWidth: e.gapWidth
  }], s = a.some(($) => $.chartType === "area"), c = a.some(($) => $.chartType === "column"), l = e.categoryAxis?.date, d = l && $s(l), u = s || e.chartType === "line" || e.chartType === "combo", f = u ? 1 : 100, h = a.map(($) => {
    const ht = $.dateAxis ? $s($.dateAxis) : $.dateAxis === null ? void 0 : d, st = $.chartType === "area" && e.displayBlanksAs === "span";
    (ht || st) && ($ = { ...$, series: $.series.map((vt) => {
      let kt = ht ? vt.values.map((I, H) => ht.serials[H] == null ? null : I) : vt.values;
      return st && (kt = $y(kt, ht)), { ...vt, values: kt };
    }) });
    const yt = ($.chartType === "line" || $.chartType === "area") && $.grouping !== "clustered" ? jy($, i) : void 0;
    return { plot: $, dates: ht, stack: yt, range: yt ?? Iy($, i, f) };
  }), m = ($, ht) => {
    const st = h.filter(({ plot: I }) => !!I.secondaryAxis === $), yt = st.reduce(({ min: I, max: H }, U) => ({
      min: Math.min(I, U.range.min),
      max: Math.max(H, U.range.max)
    }), { min: 0, max: 0 }), vt = st.length > 0 && st.every(({ plot: I }) => I.grouping === "percentStacked");
    return { ...Au(ht, yt, u, vt), style: { ...ht, textStyle: { ...e.textStyle, ...ht?.textStyle } }, secondary: $, fractional: u, percent: vt };
  }, p = m(!1, e.valueAxis), g = e.secondaryValueAxis ? m(!0, e.secondaryValueAxis) : void 0, v = xu(e, r, p, g, i), { height: x, plotLeft: y, plotRight: S, plotTop: F, plotBottom: k } = r, M = Math.max(S - y, 1), C = Math.max(k - F, 1), R = ($) => ({ ...$, position: (st) => {
    const yt = (st - $.min) / ($.max - $.min), vt = $.style?.reversed ? 1 - yt : yt;
    return o ? y + vt * M : k - vt * C;
  } }), N = R(p), T = g ? R(g) : void 0;
  cn(t, r, N, o), T && cn(t, r, T, o);
  const q = l?.crossesAt, z = N.position(q === "min" ? N.min : q === "max" ? N.max : Math.min(N.max, Math.max(N.min, q ?? 0))), X = ($) => s && i > 1 && ($.style?.crossBetween ? $.style.crossBetween === "midCat" : !c), Z = X(N), ot = ($) => (o ? C : M) / (i - Number($)), K = ($, ht = e.categoryAxis?.reversed, st = Z) => {
    const vt = ((ht ? i - $ - 1 : $) + (st ? 0 : 0.5)) * ot(st);
    return o ? k - vt : y + vt;
  }, J = ($, ht = e.categoryAxis?.reversed) => (st) => {
    const yt = (st - $.min) / ($.max - $.min), vt = ht ? 1 - yt : yt;
    return o ? k - vt * C : y + vt * M;
  }, P = d ? zt("g", {}) : void 0;
  if (l && d) {
    const $ = d.domain(N.style?.crossBetween === "between"), ht = J($);
    cn(t, r, {
      ...$,
      position: ht,
      style: { ...l, textStyle: { ...e.textStyle, ...l.textStyle } },
      majorUnit: 1,
      secondary: !1,
      fractional: !1,
      percent: !1
    }, !o, {
      name: "category",
      crossing: z,
      annotations: P,
      dates: { major: d.majorTicks, minor: d.minorTicks, format: (st) => fa(st, l) }
    });
  }
  for (const { plot: $, stack: ht, dates: st } of h) {
    const yt = $.secondaryAxis && T ? T : N, vt = X(yt), kt = st && J(st.domain(yt.style?.crossBetween === "between"), $.reversedCategories), I = (H) => {
      if (!kt || !st) return K(H, $.reversedCategories, vt);
      const U = st.serials[H];
      return U == null ? null : kt(U);
    };
    if ($.chartType === "line")
      Su(t, e, $, r, i, I, yt.position, ht?.values, st);
    else if ($.chartType === "area")
      Dy(t, e, $, r, i, I, yt, n, ht?.values, st?.indices);
    else {
      const H = vt || st ? Ro(r) : t;
      Py(H, e, $, i, (U) => {
        const gt = I(U);
        if (gt == null) return null;
        const D = st?.serials[U], mt = kt && st && D != null ? Math.abs(kt(D + st.bandwidth(D)) - gt) : ot(vt);
        return { start: gt - mt / 2, width: mt };
      }, yt, f), H !== t && t.appendChild(H);
    }
  }
  const Y = zt("line", o ? { x1: y, y1: k, x2: S, y2: k } : { x1: y, y1: z, x2: S, y2: z });
  Y.classList.add("pptxv-chart-axis"), _e(Y, o ? N.style?.line : e.categoryAxis?.line), (o ? N.style?.hidden : e.categoryAxis?.hidden) || t.appendChild(Y);
  const O = zt("line", { x1: o ? z : y, y1: F, x2: o ? z : y, y2: k });
  if (O.classList.add("pptxv-chart-axis"), _e(O, o ? e.categoryAxis?.line : N.style?.line), (o ? e.categoryAxis?.hidden : N.style?.hidden) || t.appendChild(O), T && !T.style?.hidden) {
    const $ = zt("line", { x1: S, y1: F, x2: S, y2: k });
    $.classList.add("pptxv-chart-axis"), _e($, T.style?.line), t.appendChild($);
  }
  P?.hasChildNodes() && t.appendChild(P);
  const Q = { ...e.textStyle, ...e.categoryAxis?.textStyle };
  for (let $ = 0; !d && !e.categoryAxis?.hidden && $ < i; $ += 1) {
    const ht = K($), st = zt("line", o ? { x1: z - 2, y1: ht, x2: z, y2: ht } : { x1: ht, y1: z, x2: ht, y2: z + 2 });
    st.classList.add("pptxv-chart-axis"), _e(st, e.categoryAxis?.line), t.appendChild(st);
    const yt = zt("text", {
      x: o ? y - 10 : ht,
      y: o ? ht : k + x * 0.057,
      "text-anchor": o ? "end" : "middle",
      "dominant-baseline": "middle"
    });
    yt.classList.add("pptxv-chart-category-label"), yt.setAttribute("font-size", String(e.categoryAxis?.textStyle?.fontSize ?? e.textStyle?.fontSize ?? Math.max(10, x * 0.042))), Bo(yt, e.categories[$] ?? String($ + 1), Q), t.appendChild(yt);
  }
  vu(t, r, v);
}
const Yn = 4;
function xu(t, e, r, n, o, i) {
  const { width: a, height: s, plotLeft: c } = e, l = t.chartType === "bar", u = [
    { axis: i ? "x" : "category", side: l ? "left" : "bottom", axisStyle: i?.style ?? t.categoryAxis, scale: i },
    { axis: i ? "y" : "primary", side: l ? "bottom" : "left", axisStyle: r.style, scale: r },
    { axis: "secondary", side: "right", axisStyle: n?.style, scale: n }
  ].flatMap(({ axis: p, side: g, axisStyle: v, scale: x }) => {
    const y = v?.title;
    if (!y?.text || v?.hidden) return [];
    const S = y.textStyle?.fontSize ?? t.textStyle?.fontSize ?? Math.max(10, s * 0.045), F = pu(y.lines, S), k = { ...t.textStyle, ...y.textStyle }, M = F.reduce((Q, $) => Q + $ * Ia, 0), C = y.verticalText ? hu[y.verticalText] : void 0, R = y.rotation ?? (C || g === "bottom" ? 0 : -90), { width: N, height: T } = mu(y.text, y.lines, k, S, M, R, C), q = { ...t.textStyle, ...v?.textStyle }, z = q.fontSize ?? (x ? Math.max(9, s * 0.036) : Math.max(10, s * 0.042)), X = p === "category" && t.categories.length < o ? gn(String(o), z, q) : 0, Z = g === "bottom" ? s * 0.057 + z + 2 : 12 + (x ? ja(x).map((Q) => $a(Q, x)) : t.categories).reduce((Q, $) => Math.max(Q, gn($, z, q)), X), ot = (t.legendPosition ?? "right") === "right" ? 0.04 : 0.068, K = g === "bottom" ? s * 0.08 : g === "right" ? a * ot + e.rightAxisWidth : c - (t.legendPosition === "left" ? e.legendSideWidth : 0), J = g === "bottom" ? T : N, P = g === "bottom" ? N : T, Y = Math.max(0, Z - K), O = y.overlay ? 0 : J + Yn * 2 + Y;
    return [{ axis: p, side: g, title: y, fontSize: S, sizes: F, blockSize: M, rotation: R, flow: C, thickness: J, length: P, tickGap: Z, extraTicks: Y, reserve: O }];
  }), f = (p) => {
    const g = u.reduce((x, y) => x + (y.side === "bottom" === p ? y.reserve : 0), 0), v = p ? e.plotBottom - e.plotTop : e.plotRight - e.plotLeft;
    return g ? Math.min(1, Math.max(0, v - (p ? s : a) * 0.16) / g) : 1;
  }, h = f(!0), m = f(!1);
  return u.map((p) => {
    const g = p.reserve * (p.side === "bottom" ? h : m);
    return p.side === "left" && (e.plotLeft += g), p.side === "right" && (e.plotRight -= g, e.rightAxisWidth += g), p.side === "bottom" && (e.plotBottom -= g), { ...p, reserved: g };
  });
}
function vu(t, e, r) {
  const { width: n, height: o, plotLeft: i, plotRight: a, plotTop: s, plotBottom: c } = e;
  if (r.length) {
    const l = zt("desc", {});
    l.textContent = r.map(({ title: d }) => d.text).join(". "), t.prepend(l);
  }
  for (const { axis: l, side: d, title: u, fontSize: f, sizes: h, rotation: m, flow: p, thickness: g, length: v, blockSize: x, tickGap: y, extraTicks: S, reserved: F } of r) {
    const k = d === "bottom", M = u.overlay === !0, C = a - i, R = c - s, N = M ? k ? R : C : F - S, T = k ? C : R, q = Math.min(
      1,
      Math.max(0, N - Yn * 2) / Math.max(1, g),
      Math.max(0, T - Yn * 2) / Math.max(1, v)
    ) || (u.position ? 1 : 0);
    if (!q) continue;
    const z = Yn + g * q / 2, X = k ? (i + a) / 2 : d === "left" ? i + (M ? z : -y - z) : a + (M ? -z : y + z), Z = k ? c + (M ? -z : y + z) : (s + c) / 2, ot = xo(u.position?.x, X, n, (k ? v : g) * q), K = xo(u.position?.y, Z, o, (k ? g : v) * q), J = zt("g", {
      transform: `translate(${ot} ${K}) rotate(${m}) scale(${q})`,
      "data-axis": l,
      "data-side": d,
      "data-overlay": String(M)
    });
    J.classList.add("pptxv-chart-axis-title"), Ar(J, u.textStyle), zi(J, u.text, u.lines, h, f, 0, -x / 2, p), t.appendChild(J);
  }
}
function bu(t, e, r) {
  const n = Math.log(e), o = Math.log(t.min) / n, i = Math.log(t.max) / n, a = 1e-10, s = r ? Math.floor(o + a) : Math.ceil(o - a), c = Math.floor(i + a), l = r ? Math.ceil(e) - 2 : 1, d = (c - s + 1) * l, u = Math.max(1, Math.ceil(d / 101)), f = [];
  for (let h = 0; h < d; h += u) {
    const m = s + Math.floor(h / l), p = r ? 2 + h % l : 1, g = m + Math.log(p) / n;
    if (g < o - a || g > i + a) continue;
    const v = r ? Math.exp(g * n) : e ** m;
    Number.isFinite(v) && v > 0 && f.push(v);
  }
  return f;
}
function ja(t) {
  if (t.logBase) return bu(t, t.logBase, !1);
  const e = [], r = Math.max(1, Math.ceil((t.max - t.min) / t.majorUnit / 100)), n = Number.isFinite(r) ? r * t.majorUnit : t.majorUnit;
  for (let o = 0; o <= 100; o += 1) {
    const i = t.min + o * n;
    if (i > t.max + t.majorUnit * 1e-6) break;
    e.push(Math.abs(i) < t.majorUnit / 1e3 ? 0 : i);
  }
  return e;
}
function cn(t, e, r, n, o) {
  const { height: i, plotLeft: a, plotRight: s, plotTop: c, plotBottom: l } = e, d = r.secondary ? s : a, u = r.secondary ? 1 : -1, f = o?.crossing ?? (n ? l : d), h = n ? 1 : u, m = o ? r.style?.tickLabelPosition ?? (o.dates ? "low" : void 0) : void 0, p = m === "high", g = p ? n ? c : s : m === "low" ? n ? l : a : f, v = p ? -h : h;
  if (o?.dates)
    for (const y of o.dates.minor) x(y, !0);
  else if (o && r.logBase && (r.style?.showMinorGridlines || r.style?.minorTickMark && r.style.minorTickMark !== "none"))
    for (const y of bu(r, r.logBase, !0)) x(y, !0);
  for (const y of o?.dates?.major ?? ja(r)) x(y, !1);
  function x(y, S) {
    const F = r.position(y);
    if (o ? S ? r.style?.showMinorGridlines : r.style?.showMajorGridlines : y !== 0 && (r.style?.showMajorGridlines || !r.secondary && !r.style?.hidden)) {
      const C = zt("line", n ? { x1: F, y1: c, x2: F, y2: l } : { x1: a, y1: F, x2: s, y2: F });
      C.classList.add("pptxv-chart-gridline"), o && C.setAttribute("data-axis", o.name), S && C.classList.add("pptxv-chart-gridline--minor"), o && C.setAttribute("data-value", String(Number(y.toPrecision(12)))), _e(C, S ? r.style?.minorGridline : r.style?.majorGridline), t.appendChild(C);
    }
    if (r.style?.hidden) return;
    const k = o ? (S ? r.style?.minorTickMark : r.style?.majorTickMark) ?? "none" : "out";
    if (k !== "none") {
      const C = (S ? 2 : 4) * h, R = f - (k === "in" || k === "cross" ? C : 0), N = f + (k === "out" || k === "cross" ? C : 0), T = zt("line", n ? { x1: F, y1: R, x2: F, y2: N } : { x1: R, y1: F, x2: N, y2: F });
      T.classList.add("pptxv-chart-axis"), S && T.classList.add("pptxv-chart-axis--minor"), _e(T, r.style?.line), (o?.annotations ?? t).appendChild(T);
    }
    if (S || m === "none") return;
    const M = zt("text", {
      x: n ? F : g + 10 * v,
      y: n ? g + i * 0.057 * v : F,
      "text-anchor": n ? "middle" : v > 0 ? "start" : "end",
      "dominant-baseline": "middle",
      "data-axis": o?.name ?? (r.secondary ? "secondary" : "primary")
    });
    o?.dates ? (M.classList.add("pptxv-chart-category-label"), M.setAttribute("data-date-serial", String(y))) : M.classList.add("pptxv-chart-axis-label"), M.setAttribute("font-size", String(r.style?.textStyle?.fontSize ?? Math.max(9, i * 0.036))), Bo(M, o?.dates?.format(y) ?? $a(y, r), r.style?.textStyle), (o?.annotations ?? t).appendChild(M);
  }
}
function Py(t, e, r, n, o, i, a) {
  const s = r.chartType === "bar", c = r.grouping === "clustered", l = r.gapWidth == null ? c ? 0.74 : 0.5 : 100 / (100 + Math.max(0, r.gapWidth)), d = (u) => i.position(e.chartType === "combo" ? Math.min(i.max, Math.max(i.min, u)) : u);
  wu(r, n, a, (u, f, h, m, p, g) => {
    const v = o(f);
    if (!v) return;
    const x = v.width * l, y = c ? x / Math.max(r.series.length, 1) : x, S = d(c ? Math.min(i.max, Math.max(i.min, 0)) : p), F = d(g), k = v.start + (v.width - x) / 2 + (c ? u * y : 0), M = zt("rect", s ? {
      x: Math.min(S, F),
      y: k,
      width: Math.abs(S - F),
      height: Math.max(y, 0.5)
    } : {
      x: k,
      y: Math.min(S, F),
      width: Math.max(y, 0.5),
      height: Math.abs(S - F)
    }), C = r.seriesIndices?.[u] ?? u;
    Wy(M, e, C, f, m), t.appendChild(M), zy(t, e, C, f, h, S, F, k + y / 2, s);
  });
}
function wu(t, e, r, n) {
  const o = t.grouping === "clustered", i = o ? [] : Array(e).fill(0), a = o ? [] : Array(e).fill(0);
  t.series.forEach((s, c) => {
    s.values.forEach((l, d) => {
      if (l == null) return;
      const u = Xy(l, t, d, r), f = u >= 0 ? i : a, h = o ? 0 : f[d], m = h + u;
      o || (f[d] = m), n(c, d, l, u, h, m);
    });
  });
}
function Iy(t, e, r) {
  let n = 0, o = 0;
  return t.grouping === "percentStacked" ? { min: t.series.some((a) => a.values.some((s) => s != null && s < 0)) ? -r : 0, max: r } : (wu(t, e, r, (i, a, s, c, l, d) => {
    n = Math.min(n, d), o = Math.max(o, d);
  }), { min: n, max: o });
}
function jy(t, e) {
  const r = t.grouping === "percentStacked", n = r && t.chartType === "area", o = t.series.map(() => Array(e));
  let i = 0, a = 0;
  for (let s = 0; s < e; s++) {
    let c = 1, l = 1;
    r && (c = t.series.reduce((u, f) => Math.max(u, Math.abs(f.values[s] ?? 0)), 0) || 1, l = t.series.reduce((u, f) => u + Math.abs((f.values[s] ?? 0) / c), 0) || 1);
    let d = 0;
    for (let u = 0; u < t.series.length; u++) {
      const f = t.series[u].values[s] ?? 0;
      d += (n ? Math.abs(f) : f) / c / l, o[u][s] = d, Number.isFinite(d) && (i = Math.min(i, d), a = Math.max(a, d));
    }
  }
  return r ? { values: o, min: i < 0 ? -1 : 0, max: 1 } : { values: o, min: i, max: a };
}
function Ro({ plotLeft: t, plotRight: e, plotTop: r, plotBottom: n }) {
  const o = e - t, i = n - r;
  return zt("svg", {
    x: t,
    y: r,
    width: o,
    height: i,
    overflow: "hidden",
    viewBox: `${t} ${r} ${o} ${i}`
  });
}
function $y(t, e) {
  let r, n = -1;
  const o = (a) => e?.indices[a] ?? a, i = e?.indices.length ?? t.length;
  for (let a = 0; a < i; a++) {
    const s = o(a), c = t[s];
    if (c != null) {
      if (n >= 0 && a > n + 1) {
        r ??= [...t];
        const l = t[o(n)], d = e?.serials[o(n)] ?? n, u = e?.serials[s] ?? a;
        for (let f = n + 1; f < a; f++) {
          const h = o(f), m = e?.serials[h] ?? f, p = u === d ? (f - n) / (a - n) : (m - d) / (u - d);
          r[h] = l * (1 - p) + c * p;
        }
      }
      n = a;
    }
  }
  return r ?? t;
}
function Dy(t, e, r, n, o, i, a, s, c, l) {
  const d = Ro(n), u = Math.min(a.max, Math.max(a.min, 0)), f = r.grouping !== "clustered" || e.displayBlanksAs === "zero";
  r.series.forEach((h, m) => {
    const p = r.seriesIndices?.[m] ?? m, g = [], v = [], x = [], y = () => {
      v.length > 1 && g.push(`M ${v.join(" L ")} L ${x.reverse().join(" L ")} Z`), v.length = 0, x.length = 0;
    }, S = l?.length ?? (c ? o : h.values.length);
    for (let k = 0; k < S; k++) {
      const M = l?.[k] ?? k, C = h.values[M] ?? (f ? 0 : null);
      if (C == null) {
        y();
        continue;
      }
      const R = i(M), N = a.position(c?.[m][M] ?? C), T = a.position(c?.[m - 1]?.[M] ?? u);
      if (R == null || !Number.isFinite(N) || !Number.isFinite(T)) {
        y();
        continue;
      }
      v.push(`${R} ${N}`), x.push(`${R} ${T}`);
    }
    if (y(), !g.length) return;
    const F = zt("path", {
      d: g.join(" "),
      "fill-rule": "evenodd",
      fill: s.get(p) ?? re(h.color, h.alpha),
      "data-series-index": p
    });
    F.classList.add("pptxv-chart-area"), _e(F, h.line), d.appendChild(F);
  }), t.appendChild(d);
}
function Su(t, e, r, n, o, i, a, s, c) {
  const l = e.chartType === "scatter", d = c?.indices, u = Ro(n);
  r.series.forEach((f, h) => {
    const m = r.seriesIndices?.[h] ?? h, p = [], g = [], v = [], x = () => {
      Oy(p, g, f.smooth === !0, l || d !== void 0), g.length = 0;
    }, y = d?.length ?? (l ? gu(f) : o);
    for (let S = 0; S < y; S += 1) {
      const F = d?.[S] ?? S, k = f.values[F] ?? (e.displayBlanksAs === "zero" ? 0 : null), M = i(F, f);
      if (k == null || M == null) {
        e.displayBlanksAs !== "span" && x();
        continue;
      }
      const C = a(s?.[h][F] ?? k);
      if (!Number.isFinite(M) || !Number.isFinite(C)) {
        x();
        continue;
      }
      if (g.push({ x: M, y: C }), !f.marker) continue;
      const R = Fu(M, C, f.marker, f.color, f.alpha);
      R.classList.add("pptxv-chart-marker"), R.setAttribute("data-series-index", String(m)), R.setAttribute("data-category-index", String(F)), R.setAttribute("data-value", String(k));
      const N = zt("title", {}), T = l ? vo(f, F) : null;
      T != null && R.setAttribute("data-x-value", String(T));
      const q = c?.axis.serials[F];
      q != null && R.setAttribute("data-date-serial", String(q));
      const z = q != null && c ? fa(q, c.axis) : e.categories[F] || F + 1;
      N.textContent = l ? `${f.name}: (${T}, ${k})` : `${f.name}, ${z}: ${k}`, R.appendChild(N), v.push(R);
    }
    if (x(), p.length && f.line !== null) {
      const S = zt("path", {
        d: p.join(" "),
        fill: "none",
        "data-series-index": m
      });
      S.classList.add("pptxv-chart-line"), _e(S, { ...f.line, color: f.color, alpha: f.alpha, width: f.line?.width ?? 2 }), u.appendChild(S);
    }
    for (const S of v) u.appendChild(S);
  }), t.appendChild(u);
}
function Oy(t, e, r, n) {
  if (e.length) {
    t.push(`M ${e[0].x} ${e[0].y}`);
    for (let o = 1; o < e.length; o++) {
      const i = e[o];
      if (!r || e.length < 3) {
        t.push(`L ${i.x} ${i.y}`);
        continue;
      }
      const a = e[o - 1], s = e[o - 2] ?? a, c = e[o + 1] ?? i;
      if (n) {
        t.push(`C ${a.x + (i.x - s.x) / 6} ${a.y + (i.y - s.y) / 6} ${i.x - (c.x - a.x) / 6} ${i.y - (c.y - a.y) / 6} ${i.x} ${i.y}`);
        continue;
      }
      const l = (i.x - a.x) / 3, d = (i.y - s.y) / (i.x - s.x), u = (c.y - a.y) / (c.x - a.x);
      t.push(`C ${a.x + l} ${a.y + l * d} ${i.x - l} ${i.y - l * u} ${i.x} ${i.y}`);
    }
  }
}
function Fu(t, e, { symbol: r, size: n, fill: o, alpha: i, line: a }, s, c) {
  const l = n / 2, d = r === "circle" ? zt("circle", { cx: t, cy: e, r: l }) : r === "square" ? zt("rect", { x: t - l, y: e - l, width: n, height: n }) : zt("polygon", {
    points: r === "diamond" ? `${t},${e - l} ${t + l},${e} ${t},${e + l} ${t - l},${e}` : `${t},${e - l} ${t + l},${e + l} ${t - l},${e + l}`
  });
  return d.setAttribute("fill", o ? re(o, i) : re(s, c)), _e(d, a), d;
}
function Ar(t, e, r) {
  e?.color && (t.style.fill = re(e.color, e.colorAlpha)), e?.fontSize != null && (t.style.fontSize = `${e.fontSize}px`), e?.fontFamily && (t.style.fontFamily = sr(e.fontFamily, r === void 0 ? {} : { sampleText: r })), e?.bold != null && (t.style.fontWeight = e.bold ? "700" : "400"), e?.italic != null && (t.style.fontStyle = e.italic ? "italic" : "normal");
}
function Bo(t, e, r) {
  if (Ar(t, r), !r?.scriptFonts?.eastAsia && !r?.scriptFonts?.complex) {
    t.textContent = e;
    return;
  }
  const n = Gi(e, r);
  if (n.length === 1) {
    Ar(t, n[0].face, e), t.textContent = e;
    return;
  }
  t.setAttributeNS("http://www.w3.org/XML/1998/namespace", "xml:space", "preserve");
  for (const o of n) {
    const i = zt("tspan", {});
    Ar(i, o.face, o.text), i.textContent = o.text, t.appendChild(i);
  }
}
function gn(t, e, r) {
  return Gi(t, r).reduce((n, o) => n + hn(
    o.text,
    e,
    o.face?.fontFamily,
    o.face?.bold,
    o.face?.italic
  ), 0);
}
function _e(t, e) {
  e !== void 0 && (t.style.stroke = e === null ? "none" : re(e.color ?? "#000000", e.alpha), e?.width != null && (t.style.strokeWidth = String(e.width)), yr(t, e ?? void 0));
}
function zy(t, e, r, n, o, i, a, s, c) {
  const l = e.series[r].dataLabels;
  if (!l?.showValue) return;
  const d = l.position ?? "outEnd", u = Math.sign(a - i) || (c ? 1 : -1), f = d === "outEnd", h = d === "ctr", m = h ? (i + a) / 2 : d === "inBase" ? i + u * 6 : a + u * (f ? 6 : -6), p = d === "inBase" ? u > 0 : f === u > 0, g = zt("text", {
    "data-series-index": r,
    "data-category-index": n,
    x: c ? m : s,
    y: c ? s : m,
    "text-anchor": c && !h ? p ? "start" : "end" : "middle",
    "dominant-baseline": c || h ? "middle" : p ? "hanging" : "auto",
    "font-size": e.textStyle?.fontSize ?? Math.max(9, e.transform.height * 0.036)
  });
  g.classList.add("pptxv-chart-data-label"), Bo(g, Hi(o, l.formatCode), { ...e.textStyle, ...l.textStyle }), t.appendChild(g);
}
function Hi(t, e) {
  if (!Number.isFinite(t)) return String(t);
  const r = /^0(?:\.(0{1,20}))?E([+-])(0{1,20})$/i.exec(e ?? "");
  if (r) {
    const [a, s] = t.toExponential(r[1]?.length ?? 0).split("e"), c = Number(s), l = c < 0 ? "-" : r[2] === "+" ? "+" : "";
    return `${a}E${l}${String(Math.abs(c)).padStart(r[3].length, "0")}`;
  }
  const n = /^([#,0]+)(?:\.([0#]+))?(%)?$/.exec(e ?? "");
  if (!n) return String(t);
  const o = n[2] ?? "";
  return (n[3] ? t * 100 : t).toLocaleString("en-US", {
    useGrouping: n[1].includes(","),
    minimumFractionDigits: Math.min(o.replace(/#/g, "").length, 20),
    maximumFractionDigits: Math.min(o.length, 20)
  }) + (n[3] ?? "");
}
function zt(t, e) {
  const r = document.createElementNS("http://www.w3.org/2000/svg", t);
  for (const [n, o] of Object.entries(e))
    r.setAttribute(n, String(Number.isFinite(o) ? Number(Number(o).toFixed(3)) : o));
  return r;
}
function Hy(t, e, r) {
  const n = (l) => Math.max(Number.MIN_VALUE, Math.min(Number.MAX_VALUE, r ** l)), o = (l) => Math.log(l) / Math.log(r), i = t.min !== void 0 && t.min > 0 ? t.min : void 0, a = t.max !== void 0 && t.max > 0 ? t.max : void 0;
  let s = i ?? (Number.isFinite(e.min) ? n(Math.floor(o(e.min) + 1e-10)) : a === void 0 ? 1 : n(o(a) - 1)), c = a ?? (Number.isFinite(e.max) ? n(Math.ceil(o(e.max) - 1e-10)) : i === void 0 ? r : n(o(i) + 1));
  return c <= s && (a !== void 0 && i === void 0 ? s = n(o(c) - 1) : (c = n(o(s) + 1), (i === void 0 || c <= s) && (s = n(o(s) - 1))), c <= s && (c = n(o(s) + 1))), { min: s, max: c, majorUnit: 1, logBase: r };
}
function Au(t, e, r, n, o = !0) {
  const i = t?.min ?? e.min, a = t?.max ?? e.max, s = 4, c = r && n, l = a > i ? a - i : 1, d = Uy((r ? l : Math.max(l, 1)) / s), u = t?.majorUnit && t.majorUnit > 0 ? t.majorUnit : d, f = Math.floor(i / u) * u, h = t?.min ?? (c ? i : o ? Math.min(0, f) : f);
  let m = t?.max ?? (c ? a : Math.max(
    Math.ceil(a / u) * u,
    h + s * u
  ));
  return m <= h && (m = h + u), { min: h, max: m, majorUnit: u };
}
function Uy(t) {
  const e = 10 ** Math.floor(Math.log10(Math.max(t, Number.EPSILON))), r = t / e;
  return (r <= 1 ? 1 : r <= 2 ? 2 : r <= 5 ? 5 : 10) * e;
}
function Xy(t, e, r, n) {
  if (e.grouping !== "percentStacked")
    return t;
  const o = e.series.reduce((i, a) => i + Math.abs(a.values[r] ?? 0), 0);
  return o > 0 ? t / o * n : 0;
}
function $a(t, e) {
  if (e.logBase) return Hi(Number(t.toPrecision(12)), e.style?.formatCode);
  if (e.fractional) {
    const r = e.style?.formatCode || (e.percent ? "0%" : void 0);
    if (r) return Hi(t, r);
  }
  return e.percent || e.style?.formatCode?.includes("%") ? `${Number(t.toFixed(2))}%` : String(Number(t.toFixed(6)));
}
function Wy(t, e, r, n, o) {
  const i = e.series[r];
  t.classList.add("pptxv-chart-bar"), t.setAttribute("fill", re(i?.color ?? "#4472C4", i?.alpha)), t.setAttribute("data-series-index", String(r)), t.setAttribute("data-category-index", String(n)), t.setAttribute("data-value", String(o));
}
function qy(t, e, r, n) {
  const o = e.legendPosition ?? "right";
  if (o === "none" || !e.series.length)
    return;
  const i = e.chartType === "pie" || e.chartType === "doughnut" ? e.series[0].values.map((h, m) => ({
    ...e.series[0].pointStyles?.[m] ?? e.series[0],
    name: e.categories[m] || String(m + 1),
    seriesIndex: 0,
    categoryIndex: m
  })) : ((e.chartType === "column" || e.chartType === "bar") && (o === "bottom" || o === "top") ? [...e.series].reverse() : e.series).map((h) => ({ ...h, seriesIndex: e.series.indexOf(h), categoryIndex: void 0 })), a = new Set(e.plotGroups?.flatMap((h) => h.chartType === "line" ? h.seriesIndices : [])), s = new Set(e.plotGroups?.flatMap((h) => h.chartType === "area" ? h.seriesIndices : [])), c = { ...e.textStyle, ...e.legendStyle }, l = c.fontSize ?? Math.max(9, r.height * 0.036), d = Math.max(8, l * 0.9), u = e.chartType === "bubble", f = zt("g", {});
  f.classList.add("pptxv-chart-legend"), i.forEach((h, m) => {
    let p, g;
    if (o === "bottom" || o === "top") {
      const F = (r.plotRight - r.plotLeft) / i.length;
      p = r.plotLeft + m * F + F * 0.03, g = o === "bottom" ? r.height * 0.925 : Math.max(r.height * 0.105, r.plotTop - l);
    } else
      p = o === "left" ? r.width * 0.025 : r.plotRight + r.rightAxisWidth + r.width * 0.04, g = r.plotTop + (m + 0.5) * Math.min(l * 2.2, (r.plotBottom - r.plotTop) / i.length);
    const v = zt("g", { "data-series-index": h.seriesIndex });
    h.categoryIndex != null && v.setAttribute("data-category-index", String(h.categoryIndex)), v.classList.add("pptxv-chart-legend-item");
    const x = e.chartType === "line" || e.chartType === "scatter" || a.has(h.seriesIndex), y = x ? zt("line", { x1: p, x2: p + d, y1: g, y2: g }) : u ? zt("circle", { cx: p + d / 2, cy: g, r: d / 2 }) : zt("rect", { x: p, y: g - d * 0.72, width: d, height: d });
    if (v.appendChild(y), x) {
      const { line: F, marker: k } = e.series[h.seriesIndex];
      _e(y, F === null ? null : { ...F, color: h.color, alpha: h.alpha, width: F?.width ?? 2 }), k && v.appendChild(Fu(
        p + d / 2,
        g,
        { ...k, size: Math.min(k.size, d) },
        h.color,
        h.alpha
      ));
    } else
      y.setAttribute("fill", n.get(h.seriesIndex) ?? re(h.color, h.alpha)), (u || e.chartType === "area" || s.has(h.seriesIndex)) && _e(y, e.series[h.seriesIndex].line);
    const S = zt("text", {
      x: p + d * 1.35,
      y: g,
      "dominant-baseline": "middle"
    });
    S.setAttribute("font-size", String(l)), Bo(S, h.name, c), v.appendChild(S), f.appendChild(v);
  }), t.appendChild(f);
}
function Gy(t, e) {
  const r = lr(t, "pptxv-item pptxv-item--unsupported");
  return r.textContent = e, r;
}
function Mn(t, e, r) {
  if (!r || !ux(e))
    return;
  const n = document.createElement("a");
  n.className = "pptxv-item-link", ul(n, e);
  const o = Mu(e, e.name);
  n.setAttribute("aria-label", o), n.title = cx(e, e.name), n.style.position = "absolute", n.style.inset = "0", n.style.zIndex = "4", n.style.display = "block", n.style.background = "transparent", n.style.textDecoration = "none", t.appendChild(n);
}
function Da(t, e, r, n) {
  ta(t, e, n), t.style.border = "none", r && (t.style.border = dl(r));
}
function Cn(t, e) {
  e && (t.style.filter = `drop-shadow(${Number(e.offsetX.toFixed(3))}px ${Number(e.offsetY.toFixed(3))}px ${Number(e.blur.toFixed(3))}px ${re(e.color, e.alpha)})`);
}
function Yy(t, e) {
  t.style.overflowX = e.horizontalOverflow === "clip" || e.wrap === "none" ? "clip" : "visible", t.style.overflowY = e.verticalOverflow === "clip" ? "clip" : "visible";
}
function Vy(t, e) {
  const r = Math.max(t.transform.width, 1), n = Math.max(t.transform.height, 1), o = Math.max(t.line?.width ?? 1, 0), i = ku(t.id, t.fill, e, r, n), a = cl(t.line);
  if (t.geometry?.type === "custom")
    return { node: Jy(t.geometry.paths, r, n, i.paint, a, o, t.line) ?? document.createElementNS("http://www.w3.org/2000/svg", "g"), defs: i.defs };
  if (t.shapeType === "line") {
    const l = document.createElementNS("http://www.w3.org/2000/svg", "line"), d = t.geometry?.type === "line" ? t.geometry : void 0;
    return l.setAttribute("x1", String(d?.x1 ?? 0)), l.setAttribute("y1", String(d?.y1 ?? 0)), l.setAttribute("x2", String(d?.x2 ?? r)), l.setAttribute("y2", String(d?.y2 ?? n)), l.setAttribute("stroke", a), l.setAttribute("stroke-width", String(o)), yr(l, t.line), {
      node: l,
      defs: fx(l, t, a)
    };
  }
  if (t.shapeType === "ellipse") {
    const l = document.createElementNS("http://www.w3.org/2000/svg", "ellipse");
    return l.setAttribute("cx", String(r / 2)), l.setAttribute("cy", String(n / 2)), l.setAttribute("rx", String(r / 2)), l.setAttribute("ry", String(n / 2)), l.setAttribute("fill", i.paint), l.setAttribute("stroke", a), l.setAttribute("stroke-width", String(o)), yr(l, t.line), {
      node: l,
      defs: i.defs
    };
  }
  if (t.shapeType === "rect" || t.shapeType === "roundRect") {
    const l = document.createElementNS("http://www.w3.org/2000/svg", "rect");
    if (l.setAttribute("x", "0"), l.setAttribute("y", "0"), l.setAttribute("width", String(r)), l.setAttribute("height", String(n)), l.setAttribute("fill", i.paint), l.setAttribute("stroke", a), l.setAttribute("stroke-width", String(o)), t.shapeType === "roundRect") {
      const d = nx(t, r, n);
      l.setAttribute("rx", String(d)), l.setAttribute("ry", String(d));
    }
    return yr(l, t.line), {
      node: l,
      defs: i.defs
    };
  }
  const s = su(t.shapeType, {
    width: r,
    height: n,
    fill: i.paint,
    stroke: a,
    strokeWidth: o,
    line: t.line,
    adjustments: t.geometry?.type === "preset" ? t.geometry.adjustments : void 0,
    applyLineStyles: yr,
    applyDashPattern: _u
  });
  if (s)
    return {
      node: s,
      defs: i.defs
    };
  const c = document.createElementNS("http://www.w3.org/2000/svg", "polygon");
  return c.setAttribute("points", tx(r, n)), c.setAttribute("fill", i.paint), c.setAttribute("stroke", a), c.setAttribute("stroke-width", String(o)), yr(c, t.line), {
    node: c,
    defs: i.defs
  };
}
function Jy(t, e, r, n, o, i, a) {
  const s = t.map((l) => Zy(l, e, r, n, o, i, a)).filter((l) => !!l);
  if (!s.length)
    return;
  if (s.length === 1)
    return s[0];
  const c = document.createElementNS("http://www.w3.org/2000/svg", "g");
  for (const l of s)
    c.appendChild(l);
  return c;
}
function Zy(t, e, r, n, o, i, a) {
  const s = Qy(t, e, r);
  if (!s)
    return;
  const c = document.createElementNS("http://www.w3.org/2000/svg", "path");
  return c.setAttribute("d", s), c.setAttribute("fill", t.fill === "none" ? "none" : n), c.setAttribute("stroke", t.stroke === "none" ? "none" : o), t.stroke !== "none" && (c.setAttribute("stroke-width", String(i)), yr(c, a), a?.lineJoin === "miter" && Ky(t) && c.setAttribute("stroke-linejoin", "round")), c;
}
function Ky(t) {
  return t.commands.some((e) => e.type === "Q" || e.type === "C");
}
function Qy(t, e, r) {
  const n = e / Math.max(t.width, 1), o = r / Math.max(t.height, 1), i = [];
  for (const a of t.commands)
    switch (a.type) {
      case "M":
        i.push(`M ${xe(a.x * n)} ${xe(a.y * o)}`);
        break;
      case "L":
        i.push(`L ${xe(a.x * n)} ${xe(a.y * o)}`);
        break;
      case "Q":
        i.push(
          `Q ${xe(a.x1 * n)} ${xe(a.y1 * o)} ${xe(a.x * n)} ${xe(a.y * o)}`
        );
        break;
      case "C":
        i.push(
          `C ${xe(a.x1 * n)} ${xe(a.y1 * o)} ${xe(a.x2 * n)} ${xe(a.y2 * o)} ${xe(a.x * n)} ${xe(a.y * o)}`
        );
        break;
      case "Z":
        i.push("Z");
        break;
    }
  return i.join(" ");
}
function xe(t) {
  return String(Number(t.toFixed(3)));
}
function tx(t, e) {
  return `0,0 ${t},0 ${t},${e} 0,${e}`;
}
function ex(t) {
  const e = Math.max(t.line?.width ?? 0, 0), n = !!((t.shapeType === "line" || t.shapeType.endsWith("Arrow")) && (t.line?.headEnd && t.line.headEnd !== "none" || t.line?.tailEnd && t.line.tailEnd !== "none")) ? Math.max(e * 5, 10) : 0, o = t.geometry?.type === "custom" ? rx(t) : 0;
  return Number(Math.max(e * 1.5, n, o, 1).toFixed(3));
}
function rx(t) {
  if (t.geometry?.type !== "custom")
    return 0;
  const e = Math.max(t.transform.width, 1), r = Math.max(t.transform.height, 1);
  let n = 0, o = 0, i = e, a = r;
  for (const s of t.geometry.paths) {
    const c = e / Math.max(s.width, 1), l = r / Math.max(s.height, 1);
    for (const d of s.commands)
      switch (d.type) {
        case "M":
        case "L":
          n = Math.min(n, d.x * c), o = Math.min(o, d.y * l), i = Math.max(i, d.x * c), a = Math.max(a, d.y * l);
          break;
        case "Q":
          n = Math.min(n, d.x1 * c, d.x * c), o = Math.min(o, d.y1 * l, d.y * l), i = Math.max(i, d.x1 * c, d.x * c), a = Math.max(a, d.y1 * l, d.y * l);
          break;
        case "C":
          n = Math.min(n, d.x1 * c, d.x2 * c, d.x * c), o = Math.min(o, d.y1 * l, d.y2 * l, d.y * l), i = Math.max(i, d.x1 * c, d.x2 * c, d.x * c), a = Math.max(a, d.y1 * l, d.y2 * l, d.y * l);
          break;
      }
  }
  return Number(Math.max(-n, -o, i - e, a - r, 0).toFixed(3));
}
function nx(t, e, r) {
  const n = t.geometry?.type === "preset" ? t.geometry.adjustments?.adj : void 0, o = ox(n ?? 16667) / 1e5;
  return Number((Math.min(e, r) * o).toFixed(3));
}
function ox(t) {
  return Number.isFinite(t) ? Math.min(Math.max(t, 0), 5e4) : 16667;
}
function ix(t) {
  if (t.type === "solid")
    return t.color;
  if (t.type === "gradient")
    return t.stops?.[0]?.color;
  if (t.type === "pattern")
    return t.foregroundColor ?? t.backgroundColor;
}
function ku(t, e, r, n, o) {
  if (e.type === "picture" && e.mediaId) {
    const a = r.getUrl(e.mediaId);
    if (!a)
      return {
        paint: "transparent",
        defs: []
      };
    const s = document.createElementNS("http://www.w3.org/2000/svg", "pattern");
    s.id = `${t}-fill-pattern`, s.setAttribute("patternUnits", "userSpaceOnUse"), s.setAttribute("x", "0"), s.setAttribute("y", "0"), s.setAttribute("width", String(n)), s.setAttribute("height", String(o));
    const c = document.createElementNS("http://www.w3.org/2000/svg", "image");
    if (c.setAttribute("preserveAspectRatio", "none"), c.setAttribute("href", a), c.setAttributeNS("http://www.w3.org/1999/xlink", "xlink:href", a), e.crop) {
      const l = Math.max(1 - e.crop.left - e.crop.right, 1e-4), d = Math.max(1 - e.crop.top - e.crop.bottom, 1e-4);
      c.setAttribute("x", String(Number((-e.crop.left / l * n).toFixed(3)))), c.setAttribute("y", String(Number((-e.crop.top / d * o).toFixed(3)))), c.setAttribute("width", String(Number((n / l).toFixed(3)))), c.setAttribute("height", String(Number((o / d).toFixed(3))));
    } else
      c.setAttribute("x", "0"), c.setAttribute("y", "0"), c.setAttribute("width", String(n)), c.setAttribute("height", String(o));
    return e.alpha != null && c.setAttribute("opacity", String(e.alpha)), s.appendChild(c), {
      paint: `url(#${s.id})`,
      defs: [s]
    };
  }
  if (e.type === "pattern")
    return ax(t, e);
  if (e.type !== "gradient" || !e.stops?.length)
    return {
      paint: sl(e),
      defs: []
    };
  if (e.gradientType === "path") {
    if (e.gradientPath === "rect") {
      const c = document.createElementNS("http://www.w3.org/2000/svg", "linearGradient");
      c.id = `${t}-fill-gradient`, c.setAttribute("x1", "0"), c.setAttribute("y1", "0.5"), c.setAttribute("x2", "1"), c.setAttribute("y2", "0.5"), c.setAttribute("gradientUnits", "objectBoundingBox");
      for (const l of e.stops) {
        const d = document.createElementNS("http://www.w3.org/2000/svg", "stop");
        d.setAttribute("offset", `${Number((l.position * 100).toFixed(3))}%`), d.setAttribute("stop-color", l.color), l.alpha != null && d.setAttribute("stop-opacity", String(l.alpha)), c.appendChild(d);
      }
      return {
        paint: `url(#${c.id})`,
        defs: [c]
      };
    }
    const a = document.createElementNS("http://www.w3.org/2000/svg", "radialGradient");
    a.id = `${t}-fill-gradient`;
    const s = ll(e);
    s && (a.setAttribute("cx", `${s.x}%`), a.setAttribute("cy", `${s.y}%`));
    for (const c of e.stops) {
      const l = document.createElementNS("http://www.w3.org/2000/svg", "stop");
      l.setAttribute("offset", `${Number((c.position * 100).toFixed(3))}%`), l.setAttribute("stop-color", c.color), c.alpha != null && l.setAttribute("stop-opacity", String(c.alpha)), a.appendChild(l);
    }
    return {
      paint: `url(#${a.id})`,
      defs: [a]
    };
  }
  const i = document.createElementNS("http://www.w3.org/2000/svg", "linearGradient");
  i.id = `${t}-fill-gradient`, i.setAttribute("x1", "0"), i.setAttribute("y1", "0.5"), i.setAttribute("x2", "1"), i.setAttribute("y2", "0.5"), i.setAttribute("gradientUnits", "objectBoundingBox"), i.setAttribute("gradientTransform", `rotate(${Number(((e.angle ?? 0) % 360).toFixed(3))} 0.5 0.5)`);
  for (const a of e.stops) {
    const s = document.createElementNS("http://www.w3.org/2000/svg", "stop");
    s.setAttribute("offset", `${Number((a.position * 100).toFixed(3))}%`), s.setAttribute("stop-color", a.color), a.alpha != null && s.setAttribute("stop-opacity", String(a.alpha)), i.appendChild(s);
  }
  return {
    paint: `url(#${i.id})`,
    defs: [i]
  };
}
function ax(t, e, r, n) {
  const o = document.createElementNS("http://www.w3.org/2000/svg", "pattern");
  o.id = `${t}-fill-pattern`, o.setAttribute("patternUnits", "userSpaceOnUse"), o.setAttribute("x", "0"), o.setAttribute("y", "0");
  const i = e.foregroundColor ?? "#111827", a = e.backgroundColor ?? "#FFFFFF", s = e.foregroundAlpha, c = e.backgroundAlpha, l = (m, p, g, v, x, y) => {
    const S = document.createElementNS("http://www.w3.org/2000/svg", "rect");
    S.setAttribute("x", String(m)), S.setAttribute("y", String(p)), S.setAttribute("width", String(g)), S.setAttribute("height", String(v)), S.setAttribute("fill", x), y != null && S.setAttribute("fill-opacity", String(y)), o.appendChild(S);
  }, d = (m, p, g, v, x) => {
    const y = document.createElementNS("http://www.w3.org/2000/svg", "line");
    y.setAttribute("x1", String(m)), y.setAttribute("y1", String(p)), y.setAttribute("x2", String(g)), y.setAttribute("y2", String(v)), y.setAttribute("stroke", i), y.setAttribute("stroke-width", String(x)), s != null && y.setAttribute("stroke-opacity", String(s)), o.appendChild(y);
  }, u = (m, p, g) => {
    const v = document.createElementNS("http://www.w3.org/2000/svg", "circle");
    v.setAttribute("cx", String(m)), v.setAttribute("cy", String(p)), v.setAttribute("r", String(g)), v.setAttribute("fill", i), s != null && v.setAttribute("fill-opacity", String(s)), o.appendChild(v);
  }, f = (m) => {
    const p = document.createElementNS("http://www.w3.org/2000/svg", "polygon");
    p.setAttribute("points", m), p.setAttribute("fill", i), s != null && p.setAttribute("fill-opacity", String(s)), o.appendChild(p);
  }, h = (m, p) => {
    o.setAttribute("width", String(m)), o.setAttribute("height", String(p)), l(0, 0, m, p, a, c);
  };
  switch (e.pattern) {
    case "horz":
      h(8, 8), d(0, 1, 8, 1, 2);
      break;
    case "vert":
      h(8, 8), d(1, 0, 1, 8, 2);
      break;
    case "ltDnDiag":
      h(10, 10), d(-2, 10, 10, -2, 2), d(0, 12, 12, 0, 2);
      break;
    case "ltUpDiag":
      h(10, 10), d(-2, 0, 10, 12, 2), d(0, -2, 12, 10, 2);
      break;
    case "diagCross":
      h(10, 10), d(-2, 10, 10, -2, 2), d(0, 12, 12, 0, 2), d(-2, 0, 10, 12, 2), d(0, -2, 12, 10, 2);
      break;
    case "smGrid":
      h(8, 8), d(0, 1, 8, 1, 1), d(1, 0, 1, 8, 1);
      break;
    case "lgGrid":
      h(14, 14), d(0, 2, 14, 2, 2), d(2, 0, 2, 14, 2);
      break;
    case "pct10":
      h(5, 5), u(1.25, 1.25, 0.65);
      break;
    case "pct20":
      h(10, 10), u(2, 2, 1.75);
      break;
    case "pct25":
      h(9, 9), u(2, 2, 1.9);
      break;
    case "pct30":
      h(8, 8), u(2, 2, 2);
      break;
    case "pct40":
      h(8, 8), u(2, 2, 2.35);
      break;
    case "pct50":
      h(7, 7), u(2, 2, 2.4);
      break;
    case "pct60":
      h(6, 6), u(2, 2, 2.45);
      break;
    case "pct70":
      h(5, 5), u(1.8, 1.8, 2.55);
      break;
    case "pct75":
      h(5, 5), u(1.8, 1.8, 2.7);
      break;
    case "pct80":
      h(4, 4), u(1.5, 1.5, 2.75);
      break;
    case "pct90":
      h(4, 4), u(1.5, 1.5, 3);
      break;
    case "pct5":
      h(4, 4), u(1, 1, 0.45);
      break;
    case "solidDmnd":
      h(8, 8), f("4,1.5 6.5,4 4,6.5 1.5,4");
      break;
    default:
      h(4, 4), u(1, 1, 0.45);
      break;
  }
  return {
    paint: `url(#${o.id})`,
    defs: [o]
  };
}
function _u(t, e) {
  const r = sx(e);
  if (r) {
    t.setAttribute("stroke-dasharray", r);
    return;
  }
  t.removeAttribute("stroke-dasharray");
}
function yr(t, e, r = {}) {
  _u(t, e), e?.dashOffset != null && Number.isFinite(e.dashOffset) ? t.setAttribute("stroke-dashoffset", String(Number(e.dashOffset.toFixed(3)))) : t.removeAttribute("stroke-dashoffset"), e?.lineCap ? t.setAttribute("stroke-linecap", e.lineCap) : t.removeAttribute("stroke-linecap");
  const n = e?.lineJoin ?? r.defaultJoin;
  n ? t.setAttribute("stroke-linejoin", n) : t.removeAttribute("stroke-linejoin"), n === "miter" && e?.miterLimit != null ? t.setAttribute("stroke-miterlimit", String(Number(e.miterLimit.toFixed(3)))) : t.removeAttribute("stroke-miterlimit");
}
function sx(t) {
  const e = t?.dashPattern?.filter((o) => Number.isFinite(o) && o > 0);
  if (e?.length)
    return e.map((o) => String(Number(o.toFixed(3)))).join(" ");
  if (!t?.dash || t.dash === "solid")
    return;
  const r = Math.max(t.width ?? 1, 1), n = t.lineCap ?? "butt";
  switch (t.dash) {
    case "dot":
    case "sysDot":
      return hr(r, n, 1, 1.8);
    case "dash":
    case "sysDash":
      return hr(r, n, 3, 2);
    case "lgDash":
      return hr(r, n, 6, 3);
    case "dashDot":
    case "sysDashDot":
      return hr(r, n, 3, 2, 1, 2);
    case "lgDashDot":
      return hr(r, n, 6, 3, 1, 3);
    case "lgDashDotDot":
    case "sysDashDotDot":
      return hr(r, n, 6, 3, 1, 2, 1, 2);
    default:
      return hr(r, n, 3, 2);
  }
}
function hr(t, e, ...r) {
  const n = e === "round" || e === "square";
  return r.map((o, i) => {
    let a = t * o;
    return n && i % 2 === 0 && (a = Math.max(a - t, 0.01)), String(Number(a.toFixed(3)));
  }).join(" ");
}
function Mu(t, e) {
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
function cx(t, e) {
  return t.href ? e ? `${e}: ${t.href}` : t.href : Mu(t, e);
}
function lx(t) {
  return t.paragraphs.some((e) => e.runs.some((r) => r.text.trim().length > 0));
}
function Oa(t) {
  return t.paragraphs.some(
    (e) => e.runs.some((r) => !!(r.href || r.slideIndex != null || r.navigationAction))
  );
}
function dx(t) {
  return t.cells.some((e) => Oa(e.textFrame));
}
function ux(t) {
  return !!(t.href || t.slideIndex != null || t.navigationAction);
}
function fx(t, e, r) {
  const n = [], o = Math.max(e.line?.width ?? 1, 1);
  if (e.line?.headEnd && e.line.headEnd !== "none") {
    const i = wc(`${e.id}-head`, e.line.headEnd, r, o);
    t.setAttribute("marker-start", `url(#${i.id})`), n.push(i);
  }
  if (e.line?.tailEnd && e.line.tailEnd !== "none") {
    const i = wc(`${e.id}-tail`, e.line.tailEnd, r, o);
    t.setAttribute("marker-end", `url(#${i.id})`), n.push(i);
  }
  return n;
}
function wc(t, e, r, n) {
  const o = hx(e), i = document.createElementNS("http://www.w3.org/2000/svg", "marker");
  i.id = t, i.setAttribute("viewBox", "0 0 10 10"), i.setAttribute("markerWidth", String(Number((o * 2).toFixed(3)))), i.setAttribute("markerHeight", String(Number((o * 2).toFixed(3)))), i.setAttribute("refX", String(px(e))), i.setAttribute("refY", "5"), i.setAttribute("orient", "auto-start-reverse"), i.setAttribute("markerUnits", "strokeWidth");
  const a = mx(e, r, n);
  return i.appendChild(a), i;
}
function hx(t) {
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
function px(t) {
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
function mx(t, e, r) {
  switch (t) {
    case "diamond": {
      const n = document.createElementNS("http://www.w3.org/2000/svg", "path");
      return n.setAttribute("d", "M 0 5 L 4 1 L 8 5 L 4 9 z"), n.setAttribute("fill", e), n;
    }
    case "oval": {
      const n = document.createElementNS("http://www.w3.org/2000/svg", "circle");
      return n.setAttribute("cx", "4.5"), n.setAttribute("cy", "5"), n.setAttribute("r", "3"), n.setAttribute("fill", e), n;
    }
    case "stealth": {
      const n = document.createElementNS("http://www.w3.org/2000/svg", "path");
      return n.setAttribute("d", "M 0 0 L 8 5 L 0 10 L 2.6 5 z"), n.setAttribute("fill", e), n;
    }
    case "arrow": {
      const n = document.createElementNS("http://www.w3.org/2000/svg", "path");
      return n.setAttribute("d", "M 0 0 L 8 5 L 0 10"), n.setAttribute("fill", "none"), n.setAttribute("stroke", e), n.setAttribute("stroke-width", String(Number(Math.max(r * 0.9, 1.25).toFixed(3)))), n.setAttribute("stroke-linecap", "round"), n.setAttribute("stroke-linejoin", "round"), n;
    }
    case "triangle":
    default: {
      const n = document.createElementNS("http://www.w3.org/2000/svg", "path");
      return n.setAttribute("d", "M 0 0 L 8 5 L 0 10 z"), n.setAttribute("fill", e), n;
    }
  }
}
function ln(t, e) {
  return t?.name ?? t?.initials ?? e("Unknown author");
}
function Kr(t) {
  return t.replace("T", " ").replace(/Z$/, " UTC");
}
function za(t, e, r) {
  const n = t.ownerDocument, o = n.createElement("strong");
  if (o.dir = "auto", o.textContent = e, t.append(o), r) {
    const i = n.createElement("time");
    i.dateTime = r, i.textContent = Kr(r), t.append(i);
  }
}
function Cu(t, e, r) {
  const n = t.createElement("details"), o = t.createElement("summary");
  o.textContent = e, n.className = r;
  const i = t.createElement("ol");
  return i.className = "pptxv-comment-list", i.setAttribute("role", "list"), n.append(o, i), { details: n, summary: o, list: i };
}
function gx(t, e, r) {
  const n = t.createElement("div");
  n.className = "pptxv-comment-reactions";
  for (const o of e) {
    const i = `${o.type} ${o.instances.length}`, { details: a, summary: s, list: c } = Cu(t, i, "pptxv-comment-detail");
    s.setAttribute("aria-label", `${r("Reactions")} · ${i}`);
    for (const l of o.instances) {
      const d = t.createElement("li");
      d.className = "pptxv-comment-attribution", za(d, ln(l.author, r), l.created), c.append(d);
    }
    n.append(a);
  }
  return n;
}
const Sc = {
  created: "Task created",
  assigned: "Assigned to",
  unassigned: "Assignees cleared",
  title: "Task title",
  schedule: "Task schedule",
  progress: "Task progress",
  undo: "Task change undone",
  unknown: "Task updated"
};
function yx(t, e, r) {
  const n = t.ownerDocument, o = n.createElement("dl");
  o.className = "pptxv-comment-task";
  const i = [
    ["Assigned to", e.assignedTo?.map((l) => ln(l, r)).join(", ")],
    ["Start date", e.startDate && Kr(e.startDate)],
    ["Due date", e.dueDate && Kr(e.dueDate)],
    ["Task progress", e.complete === void 0 ? void 0 : `${e.complete}%`]
  ];
  for (const [l, d] of i) {
    if (!d) continue;
    const u = n.createElement("dt");
    u.textContent = r(l);
    const f = n.createElement("dd");
    f.dir = "auto", f.textContent = d, o.append(u, f);
  }
  if (o.childElementCount && t.append(o), !e.history?.length) return;
  const { details: a, list: s } = Cu(n, r("Task history"), "pptxv-comment-detail pptxv-comment-history"), c = new Map(e.history.map((l) => [l.id.toLowerCase(), l]));
  for (const l of e.history) {
    const d = n.createElement("li"), u = n.createElement("div");
    u.className = "pptxv-comment-attribution", za(u, ln(l.author, r), l.created);
    const f = n.createElement("div");
    f.dir = "auto";
    const h = [r(Sc[l.kind])];
    if (l.kind === "assigned" && h.push(ln(l.assignee, r)), l.kind === "title" && l.title !== void 0 && h.push(l.title || "—"), l.kind === "progress" && l.complete !== void 0 && h.push(`${l.complete}%`), l.kind === "schedule" && (l.startDate && h.push(`${r("Start date")} ${Kr(l.startDate)}`), l.dueDate && h.push(`${r("Due date")} ${Kr(l.dueDate)}`)), l.kind === "undo" && l.eventId) {
      const m = c.get(l.eventId.toLowerCase());
      m && m !== l && h.push(r(Sc[m.kind]));
    }
    f.textContent = h.join(" · "), d.append(u, f), s.append(d);
  }
  t.append(a);
}
function xx(t, e, r, n) {
  const o = t.createElement("ol");
  o.className = "pptxv-comment-list", o.setAttribute("role", "list");
  const i = (a, s) => {
    const c = t.createElement("li");
    c.className = "pptxv-comment";
    const l = t.createElement("header");
    if (za(l, ln(s.author, r), s.created), s.status === "resolved" || s.status === "closed") {
      const d = t.createElement("span");
      d.className = "pptxv-comment-status", d.textContent = r(s.status === "resolved" ? "Resolved" : "Closed"), l.append(d);
    }
    if (c.append(l), s.task?.title) {
      const d = t.createElement("strong");
      d.dir = "auto", d.textContent = s.task.title, c.append(d);
    }
    if (s.text) {
      const d = t.createElement("div");
      d.dir = "auto", d.className = "pptxv-comment-text", d.textContent = s.text, c.append(d);
    }
    return s.reactions?.length && c.append(gx(t, s.reactions, r)), s.task && yx(c, s.task, r), a.append(c), c;
  };
  for (const a of e) {
    const s = i(o, a), c = n(a);
    if (c.forEach((l, d) => {
      const u = t.createElement("button");
      u.className = "pptxv-comment-locate", u.type = "button";
      const f = r(l.label);
      u.textContent = c.length === 1 ? f : `${f} (${d + 1})`, l.opensDialog ? u.setAttribute("aria-haspopup", "dialog") : u.setAttribute("aria-pressed", String(l.selected)), u.addEventListener("click", () => l.activate(u)), s.append(u);
    }), a.replies?.length) {
      const l = t.createElement("ol");
      l.className = "pptxv-comment-list pptxv-comment-replies", l.setAttribute("role", "list");
      for (const d of a.replies) i(l, d);
      s.append(l);
    }
  }
  return o;
}
const vx = { l: "0 100% 0 0", r: "0 0 0 100%", u: "0 0 100% 0", d: "100% 0 0 0" };
function bx(t) {
  return [t, t?.fallback].find((e) => e?.effect === "fade" || e?.effect === "push" || e?.effect === "wipe" || e?.effect === "cut");
}
function wx(t, e, r, n, o) {
  const { effect: i, throughBlack: a } = n, s = Math.min(6e4, n.durationMs ?? (n.speed === "slow" ? 1e3 : n.speed === "med" ? 750 : 500)), c = t.ownerDocument.createElement("div");
  c.className = "pptxv-slide-transition", c.dataset.effect = i, c.inert = !0, c.setAttribute("aria-hidden", "true"), c.appendChild(r), t.appendChild(c);
  const l = [], d = (g, v) => l.push(g.animate(v, { duration: s, fill: "both" })), u = n.direction, f = u === "r" || u === "u" || u === "d" ? u : "l";
  if (i === "wipe")
    d(c, [{ clipPath: "inset(0)" }, { clipPath: `inset(${vx[f]})` }]);
  else if (i === "push") {
    const g = parseFloat(t.style.width), v = parseFloat(t.style.height), x = f === "r" ? g : f === "l" ? -g : 0, y = f === "d" ? v : f === "u" ? -v : 0;
    d(e, [{ translate: `${-x}px ${-y}px` }, { translate: "0px 0px" }]), d(c, [{ translate: "0px 0px" }, { translate: `${x}px ${y}px` }]);
  } else if (a) {
    c.style.background = "black";
    const g = i === "cut" ? "steps(1, end)" : "linear";
    d(r, [{ opacity: 1, easing: g }, { opacity: 0, offset: 0.5 }, { opacity: 0 }]), d(c, [{ opacity: 1 }, { opacity: 1, offset: 0.5, easing: g }, { opacity: 0 }]);
  } else
    d(c, [{ opacity: 1 }, { opacity: 0 }]);
  const h = () => {
    p(), o();
  }, m = t.ownerDocument.defaultView?.matchMedia("(prefers-reduced-motion: reduce)"), p = () => {
    l[0].removeEventListener("finish", h), m?.removeEventListener("change", h), l.forEach((g) => g.cancel()), c.remove();
  };
  return l[0].addEventListener("finish", h, { once: !0 }), m?.addEventListener("change", h, { once: !0 }), p;
}
const Sx = { up: "100% 0 0", down: "0 0 100%", left: "0 0 0 100%", right: "0 100% 0 0" };
class Fx {
  constructor(e, r, n, o, i) {
    this.slide = r, this.translate = n, this.onSettled = i, this.controls = e.createElement("div"), this.controls.className = "pptxv-animation-controls", this.controls.setAttribute("role", "group"), this.label = e.createElement("span"), this.play = e.createElement("button"), this.resetButton = e.createElement("button"), this.play.type = this.resetButton.type = "button", this.controls.append(this.label, this.play, this.resetButton), this.motion = e.defaultView?.matchMedia?.("(prefers-reduced-motion: reduce)"), this.play.addEventListener("click", () => {
      o(), this.playNext();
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
    const r = /* @__PURE__ */ new Map();
    this.steps.forEach((n, o) => {
      for (const i of n.effects)
        for (const a of Fc(e, i))
          o < this.shown ? r.set(a, !i.enter) : r.has(a) || r.set(a, i.enter);
    });
    for (const [n, o] of r) {
      const i = this.shown >= 0 && o ? "hidden" : "";
      n.style.visibility = i, n.parentElement === e && (n.style.contentVisibility = i);
    }
  }
  reset() {
    this.shown < 0 || (this.shown = -1, this.finishStep());
  }
  playNext() {
    const e = this.slide();
    if (!e || !this.steps.length) return;
    this.active && this.finishStep(), (this.shown < 0 || this.shown >= this.steps.length) && (this.shown = 0, this.paint());
    const { effects: r } = this.steps[this.shown++];
    if (this.motion?.matches || typeof e.animate != "function") {
      this.finishStep();
      return;
    }
    const n = r.flatMap((o) => Fc(e, o).map((i) => {
      const a = Math.min(o.delayMs, 6e4), s = Math.min(o.durationMs, 6e4 - a);
      return i.animate(Ax(i, o), { delay: a, duration: s, fill: "forwards" });
    }));
    this.active = n, this.syncControls(), this.motion?.addEventListener("change", this.handleMotionChange), Promise.all(n.map((o) => o.finished)).then(() => {
      this.active === n && this.finishStep();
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
function Fc(t, e) {
  return e.itemIndexes.flatMap((r) => {
    const n = t.children[r];
    if (!n) return [];
    if (e.chart) {
      const { step: i, seriesIndex: a, categoryIndex: s } = e.chart, c = a === void 0 ? "[data-series-index]" : `[data-series-index="${a}"]`, l = s === void 0 ? "" : `[data-category-index="${s}"]`, d = i === "gridLegend" ? ".pptxv-chart-axis,.pptxv-chart-axis-title,.pptxv-chart-category-label,.pptxv-chart-axis-label,.pptxv-chart-gridline,.pptxv-chart-legend" : `${c}${l}:not(.pptxv-chart-legend-item)`;
      return [...n.querySelectorAll(d)];
    }
    const o = e.paragraphs;
    return o ? Array.from(n.querySelectorAll(":scope > .pptxv-text-frame > .pptxv-paragraph")).slice(o.start, o.end + 1) : [n];
  });
}
function Ax(t, e) {
  const r = e.paragraphs || e.chart, n = { visibility: r ? "inherit" : "visible" }, o = { visibility: "hidden" };
  return r || (n.contentVisibility = "visible", o.contentVisibility = "hidden"), e.effect === "appear" ? [e.enter ? n : o] : (e.effect === "fade" ? (n.opacity = t.style.opacity || 1, o.opacity = 0) : (n.clipPath = "inset(0)", o.clipPath = `inset(${Sx[e.direction]})`), e.enter ? [o, n] : [n, o]);
}
const kx = 24, Ac = 8 * 1024 * 1024;
class _x {
  constructor(e, r) {
    this.presentation = e, this.registry = r, this.active = new Set(Object.keys(e.media));
    for (const { slide: n } of e.commentSources ?? [])
      for (const o of an(n.items, n.background)) this.reviewMedia.add(o);
  }
  reviewMedia = /* @__PURE__ */ new Set();
  held = /* @__PURE__ */ new Set();
  idle = /* @__PURE__ */ new Map();
  idleBytes = 0;
  visible = /* @__PURE__ */ new Set();
  active;
  update(e) {
    const r = /* @__PURE__ */ new Set();
    for (const n of e)
      for (const o of an(n.items, n.background)) r.add(o);
    this.visible = r, this.trim();
  }
  hold(e) {
    const r = an(e.items, e.background);
    return this.held.add(r), () => {
      this.held.delete(r), this.trim();
    };
  }
  trim() {
    const e = /* @__PURE__ */ new Set([...this.reviewMedia, ...this.visible]);
    for (const r of this.held) for (const n of r) e.add(n);
    for (const r of e) {
      const n = this.idle.get(r);
      n !== void 0 && (this.idle.delete(r), this.idleBytes -= n);
    }
    for (const r of this.active) {
      if (e.has(r)) continue;
      const n = this.presentation.media[r];
      if (!n) continue;
      const o = n.data.byteLength + (n.preview?.data.byteLength ?? 0);
      o > Ac ? this.evict(r) : (this.idle.set(r, o), this.idleBytes += o);
    }
    for (this.active = e; this.idle.size > kx || this.idleBytes > Ac; ) {
      const [r, n] = this.idle.entries().next().value;
      this.idle.delete(r), this.idleBytes -= n, this.evict(r);
    }
  }
  evict(e) {
    this.registry.evict(e), delete this.presentation.media[e];
  }
}
class Eu {
  constructor(e, r = {}, n = !0) {
    this.container = e, this.options = {
      width: r.width ?? 0,
      height: r.height ?? 0,
      fit: r.fit ?? "contain",
      initialScale: r.initialScale ?? 1,
      minScale: r.minScale ?? 0.4,
      maxScale: r.maxScale ?? 4,
      virtual: r.virtual ?? !0,
      translate: r.translate ?? ((o) => o)
    }, this.state.fit = this.options.fit, this.state.scale = ae(this.options.initialScale, this.options.minScale, this.options.maxScale), this.root = document.createElement("div"), this.root.className = "pptxv-viewer", this.options.width && (this.root.style.width = `${this.options.width}px`), this.options.height && (this.root.style.height = `${this.options.height}px`), this.scrollArea = document.createElement("div"), this.scrollArea.className = "pptxv-scroll-area", this.speakerNotes = this.createSlidePanel("pptxv-speaker-notes", "Speaker notes"), this.comments = this.createSlidePanel("pptxv-slide-comments", "Comments"), this.animation = new Fx(
      this.root.ownerDocument,
      () => this.slideRoots.get(this.state.currentSlide),
      this.options.translate,
      () => this.clearSlideTransition(),
      () => this.flushFontRefresh()
    ), this.root.append(this.scrollArea, this.animation.controls, this.speakerNotes.details, this.comments.details), this.root.addEventListener("click", this.handleLinkClick), this.refreshTranslations(), this.container.innerHTML = "", this.container.appendChild(this.root), this.bindResizeObserver(), this.unbindHostFonts = n ? Xc(e.ownerDocument.fonts, (o) => {
      if (!this.presentation) return;
      const i = new Set(o);
      gi(Un(this.presentation)).some((a) => i.has(de(a.fontFamily))) && this.refreshFonts();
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
  async preview(e, r, n, o) {
    this.unbindTouch();
    const i = ++this.requestToken;
    this.activeAbortController?.abort();
    const a = this.activeAbortController = typeof AbortController < "u" ? new AbortController() : null;
    r && a && (r.aborted ? a.abort() : r.addEventListener("abort", () => a.abort(), { once: !0, signal: a.signal })), this.beginLoadingState(), this.openAttachment = o, this.renderLoadingState();
    try {
      const { presentation: s, embeddedFonts: c, readSlideMedia: l } = await U0(e, {
        signal: a?.signal,
        zipEntries: n,
        deferSlideMedia: !!n && this.options.virtual
      });
      if (i !== this.requestToken) return;
      Jt(a?.signal);
      const d = Op(s, c, this.container.ownerDocument, a?.signal);
      this.readSlideMedia = l, this.applyPresentation(s), d && d().then((u) => {
        i !== this.requestToken || a?.signal.aborted || (u ? this.refreshFonts() : this.emit("rendered", this.getState()));
      });
    } catch (s) {
      if (i !== this.requestToken)
        return;
      if (Mx(s)) {
        this.state.loading = !1, this.clearRenderedSlides();
        return;
      }
      const c = s instanceof Error ? s : new Error(String(s));
      this.state.loading = !1, this.state.error = c.message, this.renderErrorState(c.message), this.emit("error", c);
    }
  }
  destroy() {
    this.unbindTouch(), this.unbindHostFonts(), this.requestToken += 1, this.activeAbortController?.abort(), this.activeAbortController = null, this.resizeObserver?.disconnect(), this.mediaRegistry?.destroy(), this.root.removeEventListener("click", this.handleLinkClick);
    for (const e of [this.speakerNotes, this.comments])
      e.details.removeEventListener("toggle", this.handleSlidePanelToggle), e.details.removeEventListener("keydown", this.handleSlidePanelKeydown);
    this.resetSlidePanels(), this.clearRenderedSlides(), this.container.innerHTML = "", this.presentation = null, this.readSlideMedia = void 0, this.slideMediaCache = void 0, this.openAttachment = void 0, this.mediaRegistry = null, this.state.presentation = null, this.state.mediaRegistry = null, this.state.loading = !1, this.state.error = null, this.state.slideCount = 0, this.state.currentSlide = 0, this.state.warnings = [], this.lastViewedSlide = null, this.navigationSourceSlide = null, this.clearNavigationSettleTimer();
  }
  setScale(e) {
    const r = ae(e, this.options.minScale, this.options.maxScale), n = this.state.fit !== "none" || r !== this.state.scale;
    r !== this.state.scale && this.clearSlideTransition(), this.state.fit = "none", this.state.scale = r, n && (this.layoutSlides(), this.emit("scalechange", this.getState()));
  }
  fit(e) {
    const r = e ?? this.state.fit, n = r !== this.state.fit;
    this.state.fit = r, this.applyFitScale(), !(!n && !this.presentation) && (this.layoutSlides(), this.emit("scalechange", this.getState()));
  }
  goToSlide(e) {
    const r = ae(e, 0, Math.max(this.shells.length - 1, 0)), n = this.shells[r];
    if (!n)
      return;
    const o = this.presentation, i = this.state.currentSlide, a = this.slideRoots.has(i), s = r !== i ? bx(o?.slides[r]?.transition) : void 0, c = kc(), l = s ? "instant" : c;
    this.beginProgrammaticNavigation(l);
    const d = s && c !== "instant" && a && (s.effect !== "cut" || s.throughBlack) && s.durationMs !== 0 ? s : void 0, u = d && o ? this.slideMediaCache?.hold(o.slides[i]) : void 0;
    this.navigationTargetSlide = r, n.scrollIntoView({
      behavior: l,
      block: "start"
    }), this.setCurrentSlide(r);
    const f = this.mountedStages.get(r);
    if (!d || !o || this.presentation !== o || this.state.currentSlide !== r || !f) {
      u?.();
      return;
    }
    this.releaseTransitionMedia = u;
    const h = () => {
      const p = this.slideRoots.get(r);
      if (this.state.currentSlide !== r || this.mountedStages.get(r) !== f || !this.mediaRegistry || !p || typeof p.animate != "function") {
        this.releaseSlideTransition();
        return;
      }
      const g = Gn(o.slides[i], o, {
        mediaRegistry: this.mediaRegistry,
        thumbnail: !0,
        translate: this.options.translate
      });
      g.style.transform = p.style.transform, g.style.transformOrigin = "top left", this.stopSlideTransition = wx(f, p, g, d, this.releaseSlideTransition);
    }, m = this.loadingSlides.get(r)?.ready;
    m ? (this.pendingSlideTransition = h, m.then(() => {
      this.pendingSlideTransition === h && (this.pendingSlideTransition = void 0, h(), this.stopSlideTransition || this.flushFontRefresh());
    })) : h();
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
      const r = this.options.translate(e.label);
      e.summary.textContent = r, e.body.setAttribute("aria-label", r);
    }
    this.syncSlidePanels(), this.commentSource?.refresh();
    for (const e of this.root.querySelectorAll(".pptxv-item--ole")) du(e, this.options.translate);
  }
  on(e, r) {
    return this.listeners[e].add(r), () => {
      this.listeners[e].delete(r);
    };
  }
  emit(e, r) {
    for (const n of this.listeners[e])
      n(r);
  }
  applyPresentation(e) {
    this.mediaRegistry?.destroy(), this.presentation = e, this.lastViewedSlide = null, this.mediaRegistry = new Fl(e), this.state.loading = !1, this.state.error = null, this.state.presentation = e, this.state.mediaRegistry = this.mediaRegistry, this.state.slideCount = e.slides.length, this.state.currentSlide = 0, this.state.warnings = e.warnings;
    const r = e.slides.some((i) => i.speakerNotes), n = e.slides.some((i) => i.comments?.length), o = e.slides.some((i) => i.animations?.length);
    this.speakerNotes.details.hidden = !r, this.comments.details.hidden = !n, this.root.classList.toggle("pptxv-viewer--slide-panels", r || n || o), this.animation.select(e.slides[0]?.animations), this.clearRenderedSlides(), this.readSlideMedia && (this.slideMediaCache = new _x(e, this.mediaRegistry)), this.state.fit !== "none" ? this.applyFitScale() : this.state.scale = ae(this.state.scale, this.options.minScale, this.options.maxScale), this.scrollArea.scrollTop = 0, this.renderSlideShells(), this.unbindTouch = Tf(this.scrollArea, {
      getScale: () => this.state.scale,
      setScale: (i) => this.setScale(i),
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
    const r = document.createElement("div");
    r.className = "pptxv-loading pptxv-loading--error", r.textContent = `Unable to load presentation: ${e}`, this.scrollArea.appendChild(r);
  }
  createSlidePanel(e, r) {
    const n = this.container.ownerDocument, o = n.createElement("details");
    o.className = `pptxv-slide-panel ${e}`, o.hidden = !0;
    const i = n.createElement("summary"), a = n.createElement("div");
    return a.className = `pptxv-slide-panel-body ${e}-text`, a.tabIndex = 0, a.dir = "auto", a.setAttribute("role", "region"), o.append(i, a), o.addEventListener("toggle", this.handleSlidePanelToggle), o.addEventListener("keydown", this.handleSlidePanelKeydown), { details: o, summary: i, body: a, label: r };
  }
  syncSlidePanels() {
    const { presentation: e } = this, r = this.state.currentSlide, n = e?.slides[r], o = !this.speakerNotes.details.open || !n ? "" : n.speakerNotes ?? this.options.translate("No speaker notes on this slide.");
    this.speakerNotes.body.textContent !== o && (this.speakerNotes.body.textContent = o, this.speakerNotes.body.scrollTop = 0);
    const i = this.comments.body;
    if (!this.comments.details.open || !n || !e)
      this.clearCommentLocation(), i.replaceChildren();
    else if (n.comments?.length) {
      const a = i.scrollTop;
      i.replaceChildren(xx(
        i.ownerDocument,
        n.comments,
        this.options.translate,
        (s) => Ll(s).flatMap((c) => {
          const l = Hg(e, r, c);
          if (!l) return [];
          const d = l.source ? c.layout ? "Locate on slide layout" : "Locate on slide master" : "Locate on slide";
          return [{
            label: d,
            opensDialog: !!l.source,
            selected: this.locatedComment?.anchor === c,
            activate: (u) => {
              l.source ? this.openCommentSource(l.source, l, d, u) : this.locateComment(c, l, u);
            }
          }];
        })
      )), i.scrollTop = a;
    } else
      i.textContent = this.options.translate("No comments on this slide.");
  }
  resetSlidePanels() {
    this.clearCommentLocation(), this.animation.select();
    for (const { details: e, body: r } of [this.speakerNotes, this.comments])
      e.open = !1, e.hidden = !0, r.replaceChildren();
    this.root.classList.remove("pptxv-viewer--slide-panels");
  }
  handleSlidePanelKeydown = (e) => {
    const r = e.currentTarget === this.speakerNotes.details ? this.speakerNotes : this.comments;
    e.key !== "Escape" || !r.details.open || (e.preventDefault(), e.stopPropagation(), r.details.open = !1, r.summary.focus());
  };
  handleSlidePanelToggle = (e) => {
    const r = e.currentTarget;
    if (e.target !== r || !this.presentation || r.hidden) return;
    if (r.open) {
      const a = r === this.speakerNotes.details ? this.comments.details : this.speakerNotes.details;
      a.open = !1;
    }
    this.syncSlidePanels();
    const n = this.shells[this.state.currentSlide], o = n?.getBoundingClientRect().top, i = this.state.scale;
    if (this.state.fit !== "none" && this.applyFitScale(), this.state.scale !== i) {
      if (this.layoutSlides(), n && o !== void 0) {
        const a = this.scrollArea.scrollTop + n.getBoundingClientRect().top - o;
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
      this.presentation.slides.forEach((e, r) => {
        const n = document.createElement("div");
        n.className = "pptxv-slide-shell", n.dataset.slideIndex = String(r), this.scrollArea.appendChild(n), this.shells.push(n);
      }), this.layoutSlides(), this.bindSlideTracking();
    }
  }
  layoutSlides() {
    this.presentation && (this.presentation.slides.forEach((e, r) => {
      const n = this.shells[r];
      n && (n.style.width = `${e.width * this.state.scale}px`, n.style.minHeight = `${e.height * this.state.scale}px`, n.style.height = `${e.height * this.state.scale}px`);
    }), this.syncMountedSlides(), this.paintCommentLocation(), this.handleFallbackScroll());
  }
  syncMountedSlides() {
    if (!this.presentation || !this.mediaRegistry)
      return;
    const e = /* @__PURE__ */ new Set();
    if (this.options.virtual) {
      e.add(this.state.currentSlide), this.navigationTargetSlide != null && e.add(this.navigationTargetSlide);
      const n = this.getTrackingViewport();
      if (n) {
        let o = this.state.currentSlide;
        const i = this.shells[o]?.getBoundingClientRect();
        i && (i.bottom <= n.top || i.top >= n.bottom) && (o = this.findTrackedSlideIndex() ?? o, e.add(o));
        for (const a of [-1, 1])
          for (let s = o + a; s >= 0 && s < this.shells.length; s += a) {
            const c = this.shells[s].getBoundingClientRect();
            if (c.height <= 0 || c.bottom <= n.top || c.top >= n.bottom) break;
            e.add(s);
          }
      }
    } else
      for (let n = 0; n < this.presentation.slides.length; n += 1)
        e.add(n);
    for (const n of e) {
      if (this.mountedSlides.has(n)) {
        this.updateMountedSlide(n);
        continue;
      }
      this.mountSlide(n);
    }
    for (const n of [...this.mountedSlides])
      e.has(n) || this.unmountSlide(n);
    const { slides: r } = this.presentation;
    this.slideMediaCache?.update(Array.from(this.mountedSlides, (n) => r[n]));
  }
  refreshFonts() {
    if (!this.presentation || this.state.loading) return;
    if (this.pendingSlideTransition || this.stopSlideTransition || this.animation.playing) {
      this.pendingFontRefresh = !0;
      return;
    }
    const e = this.scrollArea.scrollTop, r = this.scrollArea.scrollLeft;
    for (const n of this.slideRoots.keys()) this.renderMountedSlide(n);
    this.scrollArea.scrollTop = e, this.scrollArea.scrollLeft = r, this.animation.paint(), this.paintCommentLocation(), this.commentSource?.refresh(), this.emit("rendered", this.getState());
  }
  mountSlide(e) {
    const r = this.presentation;
    if (!r || !this.mediaRegistry)
      return;
    const n = this.shells[e];
    if (!n)
      return;
    const o = document.createElement("div");
    o.className = "pptxv-slide-stage", n.appendChild(o), this.mountedStages.set(e, o), this.mountedSlides.add(e), this.updateMountedSlide(e);
    const i = r.slides[e], a = this.readSlideMedia ? new AbortController() : void 0, s = a && this.readSlideMedia?.(i, a.signal);
    if (!s || !a) {
      this.renderMountedSlide(e);
      return;
    }
    const c = this.activeAbortController?.signal, l = () => this.mountedStages.get(e) === o && !c?.aborted && !a.signal.aborted, d = (h) => {
      l() && (r.warnings.push(`Unable to load media for slide ${e + 1}: ${h instanceof Error ? h.message : String(h)}`), this.emit("warnings", r.warnings));
    };
    o.setAttribute("aria-busy", "true");
    const u = document.createElement("div");
    u.className = "pptxv-loading", u.textContent = this.options.translate("Loading preview..."), o.appendChild(u);
    const f = s.catch(d).then(() => {
      l() && (this.renderMountedSlide(e), this.state.currentSlide === e && this.animation.paint(), this.paintCommentLocation());
    }).catch(d).finally(() => {
      l() && (o.removeAttribute("aria-busy"), u.isConnected && u.remove(), this.loadingSlides.delete(e));
    });
    this.loadingSlides.set(e, { ready: f, controller: a });
  }
  renderMountedSlide(e) {
    const r = this.presentation, n = this.mediaRegistry, o = this.mountedStages.get(e);
    if (!r || !n || !o) return;
    const i = Gn(r.slides[e], r, {
      mediaRegistry: n,
      translate: this.options.translate,
      openAttachment: this.openAttachment
    });
    o.replaceChildren(i), this.slideRoots.set(e, i), this.updateMountedSlide(e);
  }
  updateMountedSlide(e) {
    if (!this.presentation)
      return;
    const r = this.mountedStages.get(e), n = this.slideRoots.get(e), o = this.presentation.slides[e];
    !r || !o || (r.style.width = `${o.width * this.state.scale}px`, r.style.height = `${o.height * this.state.scale}px`, n && (n.style.transform = `scale(${this.state.scale})`, n.style.transformOrigin = "top left"));
  }
  unmountSlide(e) {
    this.loadingSlides.get(e)?.controller.abort(), this.mountedStages.get(e)?.remove(), this.mountedStages.delete(e), this.loadingSlides.delete(e), this.slideRoots.delete(e), this.mountedSlides.delete(e);
  }
  openCommentSource(e, r, n, o) {
    const i = this.presentation;
    if (!i || !this.mediaRegistry || this.commentSource) return;
    const a = this.mediaRegistry, s = this.root.ownerDocument, c = s.createElement("dialog");
    if (c.className = "pptxv-comment-source", typeof c.showModal != "function") return;
    const l = s.createElement("button");
    l.className = "pptxv-comment-locate", l.type = "button", l.autofocus = !0;
    const d = s.createElement("div");
    d.className = "pptxv-slide-stage", d.style.setProperty("--slide-width", `${e.width}px`), d.style.setProperty("--slide-ratio", String(e.width / e.height)), d.style.aspectRatio = `${e.width} / ${e.height}`, c.append(l, d), this.root.append(c);
    const u = () => {
      const v = d.firstElementChild;
      v && (v.style.transform = `scale(${d.getBoundingClientRect().width / e.width})`);
    }, f = typeof ResizeObserver > "u" ? void 0 : new ResizeObserver(u), h = () => {
      c.setAttribute("aria-label", this.options.translate(n)), l.textContent = this.options.translate("Back to document");
    }, m = () => {
      h();
      const v = Gn(e, i, { mediaRegistry: a, translate: this.options.translate });
      for (const y of v.querySelectorAll("a"))
        for (const S of ["href", "tabindex", "data-slide-index", "data-slide-action"]) y.removeAttribute(S);
      v.style.transformOrigin = "top left", d.replaceChildren(v), u();
      const x = mc(e, v, r);
      x && v.append(x.element);
    }, p = () => {
      this.commentSource = void 0, f?.disconnect(), c.close(), c.remove();
    }, g = () => {
      p(), (o.isConnected ? o : this.comments.summary).focus({ preventScroll: !0 });
    };
    l.addEventListener("click", g), c.addEventListener("cancel", (v) => {
      v.preventDefault(), g();
    }), this.commentSource = { refresh: m, close: p }, h(), c.showModal(), m(), f?.observe(d);
  }
  locateComment(e, r, n) {
    const { slideIndex: o } = r, i = this.presentation, a = o !== this.state.currentSlide;
    if (this.animation.reset(), this.beginProgrammaticNavigation("instant"), this.navigationTargetSlide = o, this.setCurrentSlide(o), !(i !== this.presentation || o !== this.state.currentSlide || !this.comments.details.open))
      if (this.locatedComment = { anchor: e, location: r }, this.scrollArea.classList.add("pptxv-scroll-area--comment-location"), this.paintCommentLocation(), a) {
        this.commentHighlight || this.shells[o]?.scrollIntoView({ behavior: "instant", block: "start" });
        const s = this.mountedStages.get(o);
        s && (s.tabIndex = -1, s.focus({ preventScroll: !0 }));
      } else
        this.comments.body.querySelector('.pptxv-comment-locate[aria-pressed="true"]')?.setAttribute("aria-pressed", "false"), n.setAttribute("aria-pressed", "true");
  }
  paintCommentLocation() {
    if (!this.locatedComment) return;
    this.commentHighlight?.remove(), this.commentHighlight = void 0;
    const { location: e } = this.locatedComment, r = this.presentation?.slides[e.slideIndex], n = this.slideRoots.get(e.slideIndex);
    if (!r || !n) return;
    const o = mc(r, n, e);
    if (!o) return;
    this.commentHighlight = o.element, n.appendChild(o.element);
    const i = this.scrollArea, a = i.getBoundingClientRect(), s = n.getBoundingClientRect(), { left: c, top: l, right: d, bottom: u } = o.bounds, f = (v, x, y, S, F) => {
      const k = v + Math.min(x - v, F) / 2;
      return S - y <= F ? (y + S) / 2 : ae(k, y + F / 2, S - F / 2);
    }, h = f(c, d, s.left, s.right, i.clientWidth), m = f(l, u, s.top, s.bottom, i.clientHeight), p = i.scrollLeft + h - a.left - i.clientLeft - i.clientWidth / 2, g = i.scrollTop + m - a.top - i.clientTop - i.clientHeight / 2;
    i.scrollTo ? i.scrollTo({ left: p, top: g, behavior: "instant" }) : (i.scrollLeft = p, i.scrollTop = g);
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
    let r = null, n = -1, o = Number.POSITIVE_INFINITY, i = 0, a = Number.POSITIVE_INFINITY;
    const s = /* @__PURE__ */ new Map(), c = (f) => {
      let h = s.get(f);
      return h || (h = this.shells[f].getBoundingClientRect(), s.set(f, h)), h;
    };
    let l = 0, d = this.shells.length, u = !1;
    for (; l < d; ) {
      const f = Math.floor((l + d) / 2), h = c(f);
      if (!Number.isFinite(h.top) || !Number.isFinite(h.height) || h.height <= 0) {
        u = !0;
        break;
      }
      h.bottom <= e.top ? l = f + 1 : d = f;
    }
    for (let f = u ? 0 : Math.max(0, l - 1); f < this.shells.length; f++) {
      const h = c(f);
      if (!Number.isFinite(h.top) || !Number.isFinite(h.height) || h.height <= 0)
        continue;
      const m = h.top + h.height / 2, p = Math.abs(m - e.center);
      p < a && (a = p, i = f);
      const g = Math.max(h.top, e.top), x = Math.min(h.bottom, e.bottom) - g;
      if (x <= 0) {
        if (!u && h.top >= e.bottom) break;
        continue;
      }
      const y = x / h.height, S = g + x / 2, F = Math.abs(S - e.center);
      (y > n + 1e-4 || Math.abs(y - n) <= 1e-4 && F < o) && (r = f, n = y, o = F);
    }
    return r ?? i;
  }
  getTrackingViewport() {
    const e = this.scrollArea.getBoundingClientRect();
    if (!Number.isFinite(e.top) || !Number.isFinite(e.bottom))
      return null;
    const r = typeof window < "u" && (window.innerHeight || document.documentElement.clientHeight) || e.height, n = Math.max(e.top, 0), o = Math.min(e.bottom, r);
    return o <= n ? null : {
      top: n,
      bottom: o,
      center: n + (o - n) / 2
    };
  }
  handleLinkClick = (e) => {
    const r = e.target instanceof Element ? e.target.closest("[data-slide-index], [data-slide-action]") : null;
    if (!(r instanceof HTMLAnchorElement))
      return;
    const n = r.dataset.slideAction;
    if (n)
      switch (e.preventDefault(), n) {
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
    const o = Number(r.dataset.slideIndex);
    Number.isFinite(o) && (e.preventDefault(), this.goToSlide(o));
  };
  setCurrentSlide(e) {
    if (e === this.state.currentSlide) {
      this.syncMountedSlides();
      return;
    }
    this.clearSlideTransition();
    const r = this.state.scale, n = this.state.currentSlide;
    this.lastViewedSlide = this.navigationSourceSlide ?? n, this.animation.select(this.presentation?.slides[e]?.animations), this.state.currentSlide = e, this.clearCommentLocation(), this.speakerNotes.body.scrollTop = 0, this.comments.body.scrollTop = 0, this.syncSlidePanels(), this.state.fit !== "none" ? (this.applyFitScale(), this.layoutSlides()) : this.syncMountedSlides(), this.emit("slidechange", this.getState()), this.state.scale !== r && this.emit("scalechange", this.getState());
  }
  beginProgrammaticNavigation(e = kc()) {
    if (this.clearSlideTransition(), this.navigationSourceSlide = this.state.currentSlide, this.clearNavigationSettleTimer(), typeof window > "u")
      return;
    const r = e === "smooth" ? 700 : 50;
    this.navigationSettleTimer = window.setTimeout(() => {
      this.navigationSettleTimer = 0, this.navigationSourceSlide = null, this.navigationTargetSlide = null, this.syncCurrentSlideToViewport();
    }, r);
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
    const e = this.presentation.slides[this.state.currentSlide] ?? this.presentation.slides[0], r = Math.max(this.scrollArea.clientWidth - 24, 120), n = Math.max(this.scrollArea.clientHeight - 24, 120), o = r / e.width, i = Math.min(o, n / e.height), a = ae(
      this.state.fit === "width" ? o : i,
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
function Mx(t) {
  return t instanceof Error && t.name === "AbortError";
}
function kc() {
  return typeof window > "u" || typeof window.matchMedia != "function" ? "smooth" : window.matchMedia("(prefers-reduced-motion: reduce)").matches ? "instant" : "smooth";
}
const Zr = (t) => t?.trim().toLowerCase() ?? "";
class Tu {
  constructor(e, r = {}) {
    this.host = e, this.viewer = new Eu(e, Cx(r), !1), this.unsubscribeViewerEvents = [
      this.viewer.on("rendered", (n) => {
        this.emit("rendered", this.toState(n)), this.emit("statechange", this.toState(n));
      }),
      this.viewer.on("error", (n) => {
        this.emit("error", n), this.emit("statechange", this.getState());
      }),
      this.viewer.on("slidechange", (n) => {
        this.emit("statechange", this.toState(n));
      }),
      this.viewer.on("scalechange", (n) => {
        this.emit("statechange", this.toState(n));
      }),
      this.viewer.on("warnings", () => {
        this.emit("warnings", this.getState().warnings);
      })
    ], this.fontLoading = Wc(this, e.ownerDocument, r);
  }
  viewer;
  fontPresentation = null;
  fontAnalysis = br([]);
  fontLoading;
  listeners = {
    loading: /* @__PURE__ */ new Set(),
    rendered: /* @__PURE__ */ new Set(),
    error: /* @__PURE__ */ new Set(),
    statechange: /* @__PURE__ */ new Set(),
    warnings: /* @__PURE__ */ new Set()
  };
  unsubscribeViewerEvents;
  async load(e, r) {
    this.fontLoading.reset(r.signal, r.route?.targetFormat ?? r.descriptor.extension ?? "pptx");
    const n = this.viewer.preview(e, r.signal, r.zipEntries, r.openAttachment);
    this.emit("loading", this.getState()), this.emit("statechange", this.getState()), await n;
  }
  destroy() {
    this.fontLoading.destroy();
    for (const e of this.unsubscribeViewerEvents)
      e();
    this.viewer.destroy(), this.fontPresentation = null, this.fontAnalysis = br([]);
  }
  getState() {
    return this.toState(this.viewer.getState());
  }
  getFontReferences() {
    const e = this.activeEmbeddedFamilies();
    return uf(Un(this.fontPresentation), !0).filter((r) => !e?.has(Zr(r.fontFamily)));
  }
  refreshFontLayout() {
    this.fontLoading.refresh();
  }
  refreshTranslations() {
    this.viewer.refreshTranslations();
  }
  refreshFonts(e) {
    if (!this.fontPresentation) return;
    const r = Un(this.fontPresentation);
    ff(r, e.references);
    const n = this.activeEmbeddedFamilies(), o = n?.size ? gi(r).filter((s) => n.has(Zr(s.fontFamily))).map((s) => ({ ...s, embedded: !0 })) : [], i = Hn(this.fontPresentation)?.declared, a = e.references.map((s) => i?.has(Zr(s.fontFamily)) ? { ...s, embedded: !0 } : s);
    this.fontAnalysis = qc({ ...e, references: [...a, ...o] }, this.host.ownerDocument), (e.loaded.length || e.relayout) && this.viewer.refreshFonts?.(), this.emit("warnings", this.getState().warnings), this.emit("statechange", this.getState());
  }
  activeEmbeddedFamilies() {
    const e = Hn(this.fontPresentation);
    return e?.loading ? e.declared : e?.loaded;
  }
  toState(e) {
    const r = Hn(e.presentation);
    if (e.presentation !== this.fontPresentation) {
      this.fontPresentation = e.presentation;
      const n = gi(Un(e.presentation)).map((o) => r?.declared.has(Zr(o.fontFamily)) ? { ...o, embedded: !0 } : o);
      this.fontAnalysis = br(
        n,
        this.host.ownerDocument
      );
    }
    return {
      ...Nu(e),
      fonts: this.fontAnalysis.fonts.map((n) => ({
        ...n,
        classification: n.classification ? { ...n.classification } : void 0,
        ...r?.loaded.has(Zr(n.fontFamily)) ? { status: "available", source: "embedded" } : {}
      })),
      warnings: [.../* @__PURE__ */ new Set([...e.warnings, ...this.fontAnalysis.warnings])]
    };
  }
  on(e, r) {
    return this.listeners[e].add(r), () => {
      this.listeners[e].delete(r);
    };
  }
  setScale(e) {
    this.viewer.setScale(e);
  }
  fit(e) {
    this.viewer.fit(Ru(e));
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
  emit(e, r) {
    for (const n of this.listeners[e])
      n(r);
  }
}
function Lu() {
  return {
    id: "pptx",
    family: "paged",
    supports: (t) => t.trim().replace(/^\./, "").toLowerCase() === "pptx",
    createSession: (t, e) => new Tu(t, e)
  };
}
function Nu(t) {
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
function Cx(t) {
  return {
    fit: Ru(t.fit),
    initialScale: t.initialScale,
    minScale: t.minScale,
    maxScale: t.maxScale,
    virtual: t.virtual,
    translate: t.translate
  };
}
function Ru(t) {
  if (t === "contain" || t === "width" || t === "none")
    return t;
  if (t === "height")
    return "contain";
}
const Ex = /* @__PURE__ */ Object.freeze(/* @__PURE__ */ Object.defineProperty({
  __proto__: null,
  PptxPreviewSession: Tu,
  PptxViewer: Eu,
  createPptxPreviewDriver: Lu,
  renderSlideToElement: Gn,
  toPagedPreviewState: Nu
}, Symbol.toStringTag, { value: "Module" })), Tx = [
  {
    sourceFormat: "dib",
    targetFormat: "png"
  },
  {
    sourceFormat: "cur",
    targetFormat: "png"
  },
  {
    sourceFormat: "pcx",
    targetFormat: "png"
  },
  {
    sourceFormat: "exr",
    targetFormat: "png"
  },
  {
    sourceFormat: "jxl",
    targetFormat: "png"
  },
  {
    sourceFormat: "qoi",
    targetFormat: "png"
  },
  {
    sourceFormat: "ff",
    targetFormat: "png"
  },
  {
    sourceFormat: "dwg",
    targetFormat: "cad-json"
  },
  {
    sourceFormat: "dwg",
    targetFormat: "dxf"
  },
  {
    sourceFormat: "dgn",
    targetFormat: "cad-json",
    previewOnly: !0
  },
  {
    sourceFormat: "rvt",
    targetFormat: "glb",
    previewOnly: !0
  },
  {
    sourceFormat: "tif",
    targetFormat: "png"
  },
  {
    sourceFormat: "tiff",
    targetFormat: "png"
  },
  {
    sourceFormat: "tga",
    targetFormat: "png"
  },
  {
    sourceFormat: "pgm",
    targetFormat: "png"
  },
  {
    sourceFormat: "pbm",
    targetFormat: "png"
  },
  {
    sourceFormat: "pnm",
    targetFormat: "png"
  },
  {
    sourceFormat: "dds",
    targetFormat: "png"
  },
  {
    sourceFormat: "hdr",
    targetFormat: "png"
  },
  {
    sourceFormat: "psd",
    targetFormat: "png"
  },
  {
    sourceFormat: "psb",
    targetFormat: "png"
  },
  {
    sourceFormat: "ai",
    targetFormat: "pdf"
  },
  {
    sourceFormat: "eps",
    targetFormat: "pdf"
  },
  {
    sourceFormat: "ps",
    targetFormat: "pdf"
  },
  {
    sourceFormat: "docx",
    targetFormat: "docx"
  },
  {
    sourceFormat: "xlsx",
    targetFormat: "xlsx"
  },
  {
    sourceFormat: "pptx",
    targetFormat: "pptx"
  },
  {
    sourceFormat: "ppt",
    targetFormat: "pptx"
  },
  {
    sourceFormat: "pps",
    targetFormat: "pptx"
  },
  {
    sourceFormat: "pot",
    targetFormat: "pptx"
  },
  {
    sourceFormat: "pptm",
    targetFormat: "pptx"
  },
  {
    sourceFormat: "ppsx",
    targetFormat: "pptx"
  },
  {
    sourceFormat: "ppsm",
    targetFormat: "pptx"
  },
  {
    sourceFormat: "potx",
    targetFormat: "pptx"
  },
  {
    sourceFormat: "potm",
    targetFormat: "pptx"
  },
  {
    sourceFormat: "dps",
    targetFormat: "pptx"
  },
  {
    sourceFormat: "dpt",
    targetFormat: "pptx"
  },
  {
    sourceFormat: "odp",
    targetFormat: "pptx"
  },
  {
    sourceFormat: "otp",
    targetFormat: "pptx"
  },
  {
    sourceFormat: "fodp",
    targetFormat: "pptx"
  },
  {
    sourceFormat: "sxi",
    targetFormat: "pptx"
  },
  {
    sourceFormat: "sti",
    targetFormat: "pptx"
  },
  {
    sourceFormat: "odg",
    targetFormat: "pptx"
  },
  {
    sourceFormat: "otg",
    targetFormat: "pptx"
  },
  {
    sourceFormat: "fodg",
    targetFormat: "pptx"
  },
  {
    sourceFormat: "sxd",
    targetFormat: "pptx"
  },
  {
    sourceFormat: "std",
    targetFormat: "pptx"
  },
  {
    sourceFormat: "doc",
    targetFormat: "docx"
  },
  {
    sourceFormat: "docm",
    targetFormat: "docx"
  },
  {
    sourceFormat: "dot",
    targetFormat: "docx"
  },
  {
    sourceFormat: "dotx",
    targetFormat: "docx"
  },
  {
    sourceFormat: "dotm",
    targetFormat: "docx"
  },
  {
    sourceFormat: "wps",
    targetFormat: "docx"
  },
  {
    sourceFormat: "wpt",
    targetFormat: "docx"
  },
  {
    sourceFormat: "rtf",
    targetFormat: "docx"
  },
  {
    sourceFormat: "odt",
    targetFormat: "docx"
  },
  {
    sourceFormat: "ott",
    targetFormat: "docx"
  },
  {
    sourceFormat: "fodt",
    targetFormat: "docx"
  },
  {
    sourceFormat: "sxw",
    targetFormat: "docx"
  },
  {
    sourceFormat: "stw",
    targetFormat: "docx"
  },
  {
    sourceFormat: "txt",
    targetFormat: "docx"
  },
  {
    sourceFormat: "text",
    targetFormat: "docx"
  },
  {
    sourceFormat: "md",
    targetFormat: "docx"
  },
  {
    sourceFormat: "markdown",
    targetFormat: "docx"
  },
  {
    sourceFormat: "mkd",
    targetFormat: "docx"
  },
  {
    sourceFormat: "mkdn",
    targetFormat: "docx"
  },
  {
    sourceFormat: "mdown",
    targetFormat: "docx"
  },
  {
    sourceFormat: "html",
    targetFormat: "docx"
  },
  {
    sourceFormat: "htm",
    targetFormat: "docx"
  },
  {
    sourceFormat: "shtml",
    targetFormat: "docx"
  },
  {
    sourceFormat: "xhtml",
    targetFormat: "docx"
  },
  {
    sourceFormat: "xht",
    targetFormat: "docx"
  },
  {
    sourceFormat: "xhtm",
    targetFormat: "docx"
  },
  {
    sourceFormat: "epub",
    targetFormat: "docx"
  },
  {
    sourceFormat: "fb2",
    targetFormat: "docx"
  },
  {
    sourceFormat: "xml",
    targetFormat: "docx"
  },
  {
    sourceFormat: "rss",
    targetFormat: "docx"
  },
  {
    sourceFormat: "atom",
    targetFormat: "docx"
  },
  {
    sourceFormat: "kml",
    targetFormat: "docx"
  },
  {
    sourceFormat: "gpx",
    targetFormat: "docx"
  },
  {
    sourceFormat: "ttml",
    targetFormat: "docx"
  },
  {
    sourceFormat: "dfxp",
    targetFormat: "docx"
  },
  {
    sourceFormat: "xsd",
    targetFormat: "docx"
  },
  {
    sourceFormat: "xsl",
    targetFormat: "docx"
  },
  {
    sourceFormat: "xslt",
    targetFormat: "docx"
  },
  {
    sourceFormat: "wsdl",
    targetFormat: "docx"
  },
  {
    sourceFormat: "plist",
    targetFormat: "docx"
  },
  {
    sourceFormat: "pom",
    targetFormat: "docx"
  },
  {
    sourceFormat: "yaml",
    targetFormat: "docx"
  },
  {
    sourceFormat: "yml",
    targetFormat: "docx"
  },
  {
    sourceFormat: "toml",
    targetFormat: "docx"
  },
  {
    sourceFormat: "ini",
    targetFormat: "docx"
  },
  {
    sourceFormat: "log",
    targetFormat: "docx"
  },
  {
    sourceFormat: "rst",
    targetFormat: "docx"
  },
  {
    sourceFormat: "rest",
    targetFormat: "docx"
  },
  {
    sourceFormat: "adoc",
    targetFormat: "docx"
  },
  {
    sourceFormat: "asciidoc",
    targetFormat: "docx"
  },
  {
    sourceFormat: "asc",
    targetFormat: "docx"
  },
  {
    sourceFormat: "tex",
    targetFormat: "docx"
  },
  {
    sourceFormat: "latex",
    targetFormat: "docx"
  },
  {
    sourceFormat: "ltx",
    targetFormat: "docx"
  },
  {
    sourceFormat: "sty",
    targetFormat: "docx"
  },
  {
    sourceFormat: "cls",
    targetFormat: "docx"
  },
  {
    sourceFormat: "properties",
    targetFormat: "docx"
  },
  {
    sourceFormat: "env",
    targetFormat: "docx"
  },
  {
    sourceFormat: "conf",
    targetFormat: "docx"
  },
  {
    sourceFormat: "config",
    targetFormat: "docx"
  },
  {
    sourceFormat: "cfg",
    targetFormat: "docx"
  },
  {
    sourceFormat: "cnf",
    targetFormat: "docx"
  },
  {
    sourceFormat: "sql",
    targetFormat: "docx"
  },
  {
    sourceFormat: "js",
    targetFormat: "docx"
  },
  {
    sourceFormat: "jsx",
    targetFormat: "docx"
  },
  {
    sourceFormat: "mjs",
    targetFormat: "docx"
  },
  {
    sourceFormat: "cjs",
    targetFormat: "docx"
  },
  {
    sourceFormat: "ts",
    targetFormat: "docx"
  },
  {
    sourceFormat: "tsx",
    targetFormat: "docx"
  },
  {
    sourceFormat: "mts",
    targetFormat: "docx"
  },
  {
    sourceFormat: "cts",
    targetFormat: "docx"
  },
  {
    sourceFormat: "vue",
    targetFormat: "docx"
  },
  {
    sourceFormat: "css",
    targetFormat: "docx"
  },
  {
    sourceFormat: "scss",
    targetFormat: "docx"
  },
  {
    sourceFormat: "sass",
    targetFormat: "docx"
  },
  {
    sourceFormat: "less",
    targetFormat: "docx"
  },
  {
    sourceFormat: "c",
    targetFormat: "docx"
  },
  {
    sourceFormat: "cpp",
    targetFormat: "docx"
  },
  {
    sourceFormat: "cc",
    targetFormat: "docx"
  },
  {
    sourceFormat: "cxx",
    targetFormat: "docx"
  },
  {
    sourceFormat: "h",
    targetFormat: "docx"
  },
  {
    sourceFormat: "hpp",
    targetFormat: "docx"
  },
  {
    sourceFormat: "hh",
    targetFormat: "docx"
  },
  {
    sourceFormat: "hxx",
    targetFormat: "docx"
  },
  {
    sourceFormat: "cs",
    targetFormat: "docx"
  },
  {
    sourceFormat: "go",
    targetFormat: "docx"
  },
  {
    sourceFormat: "java",
    targetFormat: "docx"
  },
  {
    sourceFormat: "kt",
    targetFormat: "docx"
  },
  {
    sourceFormat: "kts",
    targetFormat: "docx"
  },
  {
    sourceFormat: "lua",
    targetFormat: "docx"
  },
  {
    sourceFormat: "php",
    targetFormat: "docx"
  },
  {
    sourceFormat: "py",
    targetFormat: "docx"
  },
  {
    sourceFormat: "rb",
    targetFormat: "docx"
  },
  {
    sourceFormat: "rs",
    targetFormat: "docx"
  },
  {
    sourceFormat: "sh",
    targetFormat: "docx"
  },
  {
    sourceFormat: "bash",
    targetFormat: "docx"
  },
  {
    sourceFormat: "bat",
    targetFormat: "docx"
  },
  {
    sourceFormat: "cmd",
    targetFormat: "docx"
  },
  {
    sourceFormat: "ps1",
    targetFormat: "docx"
  },
  {
    sourceFormat: "swift",
    targetFormat: "docx"
  },
  {
    sourceFormat: "jsonc",
    targetFormat: "docx"
  },
  {
    sourceFormat: "json5",
    targetFormat: "docx"
  },
  {
    sourceFormat: "ipynb",
    targetFormat: "docx"
  },
  {
    sourceFormat: "gql",
    targetFormat: "docx"
  },
  {
    sourceFormat: "graphql",
    targetFormat: "docx"
  },
  {
    sourceFormat: "proto",
    targetFormat: "docx"
  },
  {
    sourceFormat: "diff",
    targetFormat: "docx"
  },
  {
    sourceFormat: "patch",
    targetFormat: "docx"
  },
  {
    sourceFormat: "gitignore",
    targetFormat: "docx"
  },
  {
    sourceFormat: "dockerignore",
    targetFormat: "docx"
  },
  {
    sourceFormat: "editorconfig",
    targetFormat: "docx"
  },
  {
    sourceFormat: "r",
    targetFormat: "docx"
  },
  {
    sourceFormat: "dart",
    targetFormat: "docx"
  },
  {
    sourceFormat: "scala",
    targetFormat: "docx"
  },
  {
    sourceFormat: "groovy",
    targetFormat: "docx"
  },
  {
    sourceFormat: "gradle",
    targetFormat: "docx"
  },
  {
    sourceFormat: "pl",
    targetFormat: "docx"
  },
  {
    sourceFormat: "ex",
    targetFormat: "docx"
  },
  {
    sourceFormat: "erl",
    targetFormat: "docx"
  },
  {
    sourceFormat: "fs",
    targetFormat: "docx"
  },
  {
    sourceFormat: "fsi",
    targetFormat: "docx"
  },
  {
    sourceFormat: "fsx",
    targetFormat: "docx"
  },
  {
    sourceFormat: "vb",
    targetFormat: "docx"
  },
  {
    sourceFormat: "clj",
    targetFormat: "docx"
  },
  {
    sourceFormat: "hs",
    targetFormat: "docx"
  },
  {
    sourceFormat: "jl",
    targetFormat: "docx"
  },
  {
    sourceFormat: "zig",
    targetFormat: "docx"
  },
  {
    sourceFormat: "m",
    targetFormat: "docx"
  },
  {
    sourceFormat: "matlab",
    targetFormat: "docx"
  },
  {
    sourceFormat: "svelte",
    targetFormat: "docx"
  },
  {
    sourceFormat: "astro",
    targetFormat: "docx"
  },
  {
    sourceFormat: "mdx",
    targetFormat: "docx"
  },
  {
    sourceFormat: "tf",
    targetFormat: "docx"
  },
  {
    sourceFormat: "tfvars",
    targetFormat: "docx"
  },
  {
    sourceFormat: "hcl",
    targetFormat: "docx"
  },
  {
    sourceFormat: "rego",
    targetFormat: "docx"
  },
  {
    sourceFormat: "bicep",
    targetFormat: "docx"
  },
  {
    sourceFormat: "prisma",
    targetFormat: "docx"
  },
  {
    sourceFormat: "dockerfile",
    targetFormat: "docx"
  },
  {
    sourceFormat: "cmake",
    targetFormat: "docx"
  },
  {
    sourceFormat: "make",
    targetFormat: "docx"
  },
  {
    sourceFormat: "mk",
    targetFormat: "docx"
  },
  {
    sourceFormat: "zsh",
    targetFormat: "docx"
  },
  {
    sourceFormat: "fish",
    targetFormat: "docx"
  },
  {
    sourceFormat: "csproj",
    targetFormat: "docx"
  },
  {
    sourceFormat: "vbproj",
    targetFormat: "docx"
  },
  {
    sourceFormat: "fsproj",
    targetFormat: "docx"
  },
  {
    sourceFormat: "props",
    targetFormat: "docx"
  },
  {
    sourceFormat: "targets",
    targetFormat: "docx"
  },
  {
    sourceFormat: "sln",
    targetFormat: "docx"
  },
  {
    sourceFormat: "cshtml",
    targetFormat: "docx"
  },
  {
    sourceFormat: "razor",
    targetFormat: "docx"
  },
  {
    sourceFormat: "mustache",
    targetFormat: "docx"
  },
  {
    sourceFormat: "hbs",
    targetFormat: "docx"
  },
  {
    sourceFormat: "liquid",
    targetFormat: "docx"
  },
  {
    sourceFormat: "jinja",
    targetFormat: "docx"
  },
  {
    sourceFormat: "twig",
    targetFormat: "docx"
  },
  {
    sourceFormat: "ejs",
    targetFormat: "docx"
  },
  {
    sourceFormat: "erb",
    targetFormat: "docx"
  },
  {
    sourceFormat: "haml",
    targetFormat: "docx"
  },
  {
    sourceFormat: "slim",
    targetFormat: "docx"
  },
  {
    sourceFormat: "mermaid",
    targetFormat: "docx"
  },
  {
    sourceFormat: "mmd",
    targetFormat: "docx"
  },
  {
    sourceFormat: "puml",
    targetFormat: "docx"
  },
  {
    sourceFormat: "avsc",
    targetFormat: "docx"
  },
  {
    sourceFormat: "sol",
    targetFormat: "docx"
  },
  {
    sourceFormat: "move",
    targetFormat: "docx"
  },
  {
    sourceFormat: "nim",
    targetFormat: "docx"
  },
  {
    sourceFormat: "cr",
    targetFormat: "docx"
  },
  {
    sourceFormat: "ml",
    targetFormat: "docx"
  },
  {
    sourceFormat: "mli",
    targetFormat: "docx"
  },
  {
    sourceFormat: "elm",
    targetFormat: "docx"
  },
  {
    sourceFormat: "rkt",
    targetFormat: "docx"
  },
  {
    sourceFormat: "lisp",
    targetFormat: "docx"
  },
  {
    sourceFormat: "scm",
    targetFormat: "docx"
  },
  {
    sourceFormat: "asm",
    targetFormat: "docx"
  },
  {
    sourceFormat: "s",
    targetFormat: "docx"
  },
  {
    sourceFormat: "cu",
    targetFormat: "docx"
  },
  {
    sourceFormat: "cuh",
    targetFormat: "docx"
  },
  {
    sourceFormat: "d",
    targetFormat: "docx"
  },
  {
    sourceFormat: "pas",
    targetFormat: "docx"
  },
  {
    sourceFormat: "adb",
    targetFormat: "docx"
  },
  {
    sourceFormat: "ads",
    targetFormat: "docx"
  },
  {
    sourceFormat: "cob",
    targetFormat: "docx"
  },
  {
    sourceFormat: "cbl",
    targetFormat: "docx"
  },
  {
    sourceFormat: "f90",
    targetFormat: "docx"
  },
  {
    sourceFormat: "f95",
    targetFormat: "docx"
  },
  {
    sourceFormat: "vhd",
    targetFormat: "docx"
  },
  {
    sourceFormat: "vhdl",
    targetFormat: "docx"
  },
  {
    sourceFormat: "sv",
    targetFormat: "docx"
  },
  {
    sourceFormat: "svh",
    targetFormat: "docx"
  },
  {
    sourceFormat: "ino",
    targetFormat: "docx"
  },
  {
    sourceFormat: "glsl",
    targetFormat: "docx"
  },
  {
    sourceFormat: "vert",
    targetFormat: "docx"
  },
  {
    sourceFormat: "frag",
    targetFormat: "docx"
  },
  {
    sourceFormat: "wgsl",
    targetFormat: "docx"
  },
  {
    sourceFormat: "hlsl",
    targetFormat: "docx"
  },
  {
    sourceFormat: "rmd",
    targetFormat: "docx"
  },
  {
    sourceFormat: "qmd",
    targetFormat: "docx"
  },
  {
    sourceFormat: "bib",
    targetFormat: "docx"
  },
  {
    sourceFormat: "nix",
    targetFormat: "docx"
  },
  {
    sourceFormat: "cue",
    targetFormat: "docx"
  },
  {
    sourceFormat: "dhall",
    targetFormat: "docx"
  },
  {
    sourceFormat: "org",
    targetFormat: "docx"
  },
  {
    sourceFormat: "wiki",
    targetFormat: "docx"
  },
  {
    sourceFormat: "mediawiki",
    targetFormat: "docx"
  },
  {
    sourceFormat: "textile",
    targetFormat: "docx"
  },
  {
    sourceFormat: "pod",
    targetFormat: "docx"
  },
  {
    sourceFormat: "man",
    targetFormat: "docx"
  },
  {
    sourceFormat: "roff",
    targetFormat: "docx"
  },
  {
    sourceFormat: "nfo",
    targetFormat: "docx"
  },
  {
    sourceFormat: "srt",
    targetFormat: "docx"
  },
  {
    sourceFormat: "vtt",
    targetFormat: "docx"
  },
  {
    sourceFormat: "sbv",
    targetFormat: "docx"
  },
  {
    sourceFormat: "ass",
    targetFormat: "docx"
  },
  {
    sourceFormat: "ssa",
    targetFormat: "docx"
  },
  {
    sourceFormat: "ics",
    targetFormat: "docx"
  },
  {
    sourceFormat: "vcf",
    targetFormat: "docx"
  },
  {
    sourceFormat: "eml",
    targetFormat: "docx"
  },
  {
    sourceFormat: "mbox",
    targetFormat: "docx"
  },
  {
    sourceFormat: "msg",
    targetFormat: "docx"
  },
  {
    sourceFormat: "oft",
    targetFormat: "docx"
  },
  {
    sourceFormat: "mht",
    targetFormat: "docx"
  },
  {
    sourceFormat: "mhtml",
    targetFormat: "docx"
  },
  {
    sourceFormat: "npmrc",
    targetFormat: "docx"
  },
  {
    sourceFormat: "yarnrc",
    targetFormat: "docx"
  },
  {
    sourceFormat: "gitattributes",
    targetFormat: "docx"
  },
  {
    sourceFormat: "gitmodules",
    targetFormat: "docx"
  },
  {
    sourceFormat: "xls",
    targetFormat: "xlsx"
  },
  {
    sourceFormat: "xlsm",
    targetFormat: "xlsx"
  },
  {
    sourceFormat: "xlt",
    targetFormat: "xlsx"
  },
  {
    sourceFormat: "xltx",
    targetFormat: "xlsx"
  },
  {
    sourceFormat: "xltm",
    targetFormat: "xlsx"
  },
  {
    sourceFormat: "et",
    targetFormat: "xlsx"
  },
  {
    sourceFormat: "ett",
    targetFormat: "xlsx"
  },
  {
    sourceFormat: "ods",
    targetFormat: "xlsx"
  },
  {
    sourceFormat: "ots",
    targetFormat: "xlsx"
  },
  {
    sourceFormat: "fods",
    targetFormat: "xlsx"
  },
  {
    sourceFormat: "sxc",
    targetFormat: "xlsx"
  },
  {
    sourceFormat: "stc",
    targetFormat: "xlsx"
  },
  {
    sourceFormat: "dbf",
    targetFormat: "xlsx"
  },
  {
    sourceFormat: "slk",
    targetFormat: "xlsx"
  },
  {
    sourceFormat: "dif",
    targetFormat: "xlsx"
  },
  {
    sourceFormat: "csv",
    targetFormat: "xlsx"
  },
  {
    sourceFormat: "tsv",
    targetFormat: "xlsx"
  },
  {
    sourceFormat: "tab",
    targetFormat: "xlsx"
  },
  {
    sourceFormat: "psv",
    targetFormat: "xlsx"
  },
  {
    sourceFormat: "json",
    targetFormat: "xlsx"
  },
  {
    sourceFormat: "jsonl",
    targetFormat: "xlsx"
  },
  {
    sourceFormat: "ndjson",
    targetFormat: "xlsx"
  },
  {
    sourceFormat: "jsonlines",
    targetFormat: "xlsx"
  },
  {
    sourceFormat: "ldjson",
    targetFormat: "xlsx"
  },
  {
    sourceFormat: "dng",
    targetFormat: "jpg"
  },
  {
    sourceFormat: "cr2",
    targetFormat: "jpg"
  },
  {
    sourceFormat: "cr3",
    targetFormat: "jpg"
  },
  {
    sourceFormat: "nef",
    targetFormat: "jpg"
  },
  {
    sourceFormat: "nrw",
    targetFormat: "jpg"
  },
  {
    sourceFormat: "arw",
    targetFormat: "jpg"
  },
  {
    sourceFormat: "sr2",
    targetFormat: "jpg"
  },
  {
    sourceFormat: "srf",
    targetFormat: "jpg"
  },
  {
    sourceFormat: "orf",
    targetFormat: "jpg"
  },
  {
    sourceFormat: "rw2",
    targetFormat: "jpg"
  },
  {
    sourceFormat: "rwl",
    targetFormat: "jpg"
  },
  {
    sourceFormat: "raf",
    targetFormat: "jpg"
  },
  {
    sourceFormat: "kdc",
    targetFormat: "jpg"
  },
  {
    sourceFormat: "x3f",
    targetFormat: "jpg"
  },
  {
    sourceFormat: "pef",
    targetFormat: "jpg"
  },
  {
    sourceFormat: "srw",
    targetFormat: "jpg"
  },
  {
    sourceFormat: "erf",
    targetFormat: "jpg"
  },
  {
    sourceFormat: "mef",
    targetFormat: "jpg"
  },
  {
    sourceFormat: "mos",
    targetFormat: "jpg"
  },
  {
    sourceFormat: "mrw",
    targetFormat: "jpg"
  },
  {
    sourceFormat: "3fr",
    targetFormat: "jpg"
  },
  {
    sourceFormat: "iiq",
    targetFormat: "jpg"
  },
  {
    sourceFormat: "icns",
    targetFormat: "png"
  },
  {
    sourceFormat: "apk",
    targetFormat: "png"
  },
  {
    sourceFormat: "ipa",
    targetFormat: "png"
  },
  {
    sourceFormat: "exe",
    targetFormat: "png"
  },
  {
    sourceFormat: "dll",
    targetFormat: "png"
  },
  {
    sourceFormat: "mui",
    targetFormat: "png"
  },
  {
    sourceFormat: "mun",
    targetFormat: "png"
  },
  {
    sourceFormat: "ico",
    targetFormat: "png"
  },
  {
    sourceFormat: "ppm",
    targetFormat: "png"
  }
], Lx = [
  dt(["cad-json"], "cad", "cad", { contentTypes: ["application/vnd.filens.cad+json"] }),
  dt(["pptx"], "paged", "pptx"),
  dt(["pdf"], "paged", "pdf", {
    contentTypes: ["application/pdf"]
  }),
  dt(["docx"], "flow", "docx"),
  dt(["xlsx"], "workbook", "xlsx"),
  dt(["csv"], "workbook", "xlsx", {
    contentTypes: ["text/csv", "application/csv"]
  }),
  dt(["html", "htm", "shtml"], "html", "html", {
    targetFormat: "html",
    contentTypes: ["text/html"]
  }),
  dt(["xhtml", "xht", "xhtm"], "html", "html", {
    targetFormat: "html",
    contentTypes: ["application/xhtml+xml"]
  }),
  dt(["json"], "code", "text", {
    contentTypes: ["application/json"]
  }),
  dt(["xml"], "code", "text", {
    contentTypes: ["application/xml", "text/xml"]
  }),
  dt(["yaml", "yml"], "code", "text", {
    contentTypes: ["application/yaml", "application/x-yaml", "text/yaml", "text/x-yaml"]
  }),
  dt(["toml"], "code", "text", {
    contentTypes: ["application/toml", "text/toml", "text/x-toml"]
  }),
  dt(["ini"], "code", "text", {
    contentTypes: ["text/x-ini"]
  }),
  dt(["rst", "rest"], "code", "text", {
    contentTypes: ["text/x-rst", "text/prs.fallenstein.rst"]
  }),
  dt(["adoc", "asciidoc", "asc"], "code", "text", {
    contentTypes: ["text/asciidoc", "text/x-asciidoc"]
  }),
  dt(["tex", "latex", "ltx", "sty", "cls"], "code", "text", {
    contentTypes: ["application/x-tex", "text/x-tex"]
  }),
  dt(["properties"], "code", "text", {
    contentTypes: ["text/x-java-properties"]
  }),
  dt(["env"], "code", "text", {
    contentTypes: ["application/x-env", "text/x-env"]
  }),
  dt(["conf", "config", "cfg", "cnf"], "code", "text", {
    contentTypes: ["text/x-config"]
  }),
  dt(["sql"], "code", "text", {
    contentTypes: ["application/sql", "application/x-sql", "text/x-sql"]
  }),
  dt(["png"], "image", "image", { contentTypes: ["image/png"] }),
  dt(["jpg", "jpeg"], "image", "image", { contentTypes: ["image/jpeg"] }),
  dt(["gif"], "image", "image", { contentTypes: ["image/gif"] }),
  dt(["webp"], "image", "image", { contentTypes: ["image/webp"] }),
  dt(["avif"], "image", "image", { contentTypes: ["image/avif"] }),
  dt(["apng"], "image", "image", { contentTypes: ["image/apng"] }),
  dt(["ico"], "image", "image", { contentTypes: ["image/x-icon", "image/vnd.microsoft.icon"] }),
  dt(["svg"], "image", "image", { contentTypes: ["image/svg+xml"] }),
  dt(["bmp"], "image", "image", { contentTypes: ["image/bmp", "image/x-ms-bmp"] }),
  dt(["mp4", "webm", "mov", "m4v", "ogv", "mkv", "avi", "mpeg", "mpg", "3gp"], "video", "media"),
  dt(["mp3", "wav", "aac", "m4a", "flac", "ogg", "oga", "opus"], "audio", "media"),
  dt(["epub"], "ebook", "ebook", {
    contentTypes: ["application/epub+zip"]
  }),
  dt(["cbz"], "ebook", "ebook", {
    contentTypes: ["application/vnd.comicbook+zip", "application/x-cbz"]
  }),
  dt(["js", "jsx", "mjs", "cjs"], "code", "text", {
    contentTypes: ["text/javascript", "application/javascript"]
  }),
  dt(["ts", "tsx", "mts", "cts"], "code", "text", {
    contentTypes: ["text/typescript", "application/typescript"]
  }),
  dt(["vue"], "code", "text", {
    contentTypes: ["text/x-vue"]
  }),
  dt(["css"], "code", "text", {
    contentTypes: ["text/css"]
  }),
  dt(["scss", "sass"], "code", "text", {
    contentTypes: ["text/x-scss", "text/x-sass"]
  }),
  dt(["less"], "code", "text", {
    contentTypes: ["text/x-less"]
  }),
  dt(["c", "h"], "code", "text", {
    contentTypes: ["text/x-csrc"]
  }),
  dt(["cpp", "cc", "cxx", "hpp", "hh", "hxx"], "code", "text", {
    contentTypes: ["text/x-c++src"]
  }),
  dt(["cs"], "code", "text", {
    contentTypes: ["text/x-csharp"]
  }),
  dt(["go"], "code", "text", {
    contentTypes: ["text/x-go"]
  }),
  dt(["java"], "code", "text", {
    contentTypes: ["text/x-java-source"]
  }),
  dt(["kt", "kts"], "code", "text", {
    contentTypes: ["text/x-kotlin"]
  }),
  dt(["lua"], "code", "text", {
    contentTypes: ["text/x-lua"]
  }),
  dt(["php"], "code", "text", {
    contentTypes: ["application/x-httpd-php", "text/x-php"]
  }),
  dt(["py"], "code", "text", {
    contentTypes: ["text/x-python"]
  }),
  dt(["rb"], "code", "text", {
    contentTypes: ["text/x-ruby"]
  }),
  dt(["rs"], "code", "text", {
    contentTypes: ["text/rust", "text/x-rustsrc"]
  }),
  dt(["sh"], "code", "text", {
    contentTypes: ["application/x-sh", "text/x-shellscript"]
  }),
  dt(["bat", "cmd"], "code", "text", {
    contentTypes: ["application/x-msdos-program", "text/x-msdos-batch"]
  }),
  dt(["ps1"], "code", "text", {
    contentTypes: ["text/x-powershell"]
  }),
  dt(["swift"], "code", "text", {
    contentTypes: ["text/x-swift"]
  }),
  dt(["jsonc"], "code", "text", {
    contentTypes: ["application/jsonc", "text/jsonc"]
  }),
  dt(["json5"], "code", "text", {
    contentTypes: ["application/json5", "text/json5"]
  }),
  dt(["gql", "graphql"], "code", "text", {
    contentTypes: ["application/graphql", "text/graphql"]
  }),
  dt(["proto"], "code", "text", {
    contentTypes: ["application/x-protobuf", "text/x-protobuf", "text/proto"]
  }),
  dt(["diff"], "code", "text", {
    contentTypes: ["text/x-diff"]
  }),
  dt(["patch"], "code", "text", {
    contentTypes: ["text/x-patch"]
  }),
  dt(["gitignore"], "code", "text", {
    contentTypes: ["text/x-gitignore"]
  }),
  dt(["dockerignore"], "code", "text", {
    contentTypes: ["text/x-dockerignore"]
  }),
  dt(["editorconfig"], "code", "text", {
    contentTypes: ["text/x-editorconfig"]
  }),
  dt(["r"], "code", "text", {
    contentTypes: ["text/x-r", "text/r"]
  }),
  dt(["dart"], "code", "text", {
    contentTypes: ["text/x-dart"]
  }),
  dt(["scala"], "code", "text", {
    contentTypes: ["text/x-scala"]
  }),
  dt(["groovy", "gradle"], "code", "text", {
    contentTypes: ["text/x-groovy"]
  }),
  dt(["pl"], "code", "text", {
    contentTypes: ["text/x-perl"]
  }),
  dt(["ex"], "code", "text", {
    contentTypes: ["text/x-elixir"]
  }),
  dt(["erl"], "code", "text", {
    contentTypes: ["text/x-erlang"]
  }),
  dt(["fs", "fsi", "fsx"], "code", "text", {
    contentTypes: ["text/x-fsharp"]
  }),
  dt(["vb"], "code", "text", {
    contentTypes: ["text/x-vb"]
  }),
  dt(["clj"], "code", "text", {
    contentTypes: ["text/x-clojure"]
  }),
  dt(["hs"], "code", "text", {
    contentTypes: ["text/x-haskell"]
  }),
  dt(["jl"], "code", "text", {
    contentTypes: ["text/x-julia"]
  }),
  dt(["zig"], "code", "text", {
    contentTypes: ["text/x-zig"]
  }),
  dt(["m", "matlab"], "code", "text", {
    contentTypes: ["text/x-matlab"]
  }),
  dt(["svelte"], "code", "text", {
    contentTypes: ["text/x-svelte"]
  }),
  dt(["astro"], "code", "text", {
    contentTypes: ["text/x-astro"]
  }),
  dt(["mdx"], "code", "text", {
    contentTypes: ["text/mdx", "text/x-mdx"]
  }),
  dt(["tf", "tfvars", "hcl"], "code", "text", {
    contentTypes: ["text/x-hcl"]
  }),
  dt(["rego"], "code", "text", {
    contentTypes: ["text/x-rego"]
  }),
  dt(["bicep"], "code", "text", {
    contentTypes: ["text/x-bicep"]
  }),
  dt(["prisma"], "code", "text", {
    contentTypes: ["text/x-prisma"]
  }),
  dt(["dockerfile"], "code", "text", {
    contentTypes: ["text/x-dockerfile"]
  }),
  dt(["cmake"], "code", "text", {
    contentTypes: ["text/x-cmake"]
  }),
  dt(["make", "mk"], "code", "text", {
    contentTypes: ["text/x-makefile"]
  }),
  dt(["bash", "zsh", "fish"], "code", "text", {
    contentTypes: ["text/x-shellscript"]
  }),
  dt(["csproj", "vbproj", "fsproj", "props", "targets"], "code", "text", {
    contentTypes: ["application/x-msbuild"]
  }),
  dt(["sln"], "code", "text", {
    contentTypes: ["text/x-ms-sln"]
  }),
  dt(["cshtml", "razor"], "code", "text", {
    contentTypes: ["text/x-cshtml"]
  }),
  dt(["mustache", "hbs"], "code", "text", {
    contentTypes: ["text/x-handlebars-template"]
  }),
  dt(["liquid"], "code", "text", {
    contentTypes: ["text/x-liquid"]
  }),
  dt(["jinja"], "code", "text", {
    contentTypes: ["text/x-jinja"]
  }),
  dt(["twig"], "code", "text", {
    contentTypes: ["text/x-twig"]
  }),
  dt(["ejs"], "code", "text", {
    contentTypes: ["text/x-ejs"]
  }),
  dt(["erb"], "code", "text", {
    contentTypes: ["text/x-erb"]
  }),
  dt(["haml"], "code", "text", {
    contentTypes: ["text/x-haml"]
  }),
  dt(["slim"], "code", "text", {
    contentTypes: ["text/x-slim"]
  }),
  dt(["mermaid", "mmd"], "code", "text", {
    contentTypes: ["text/vnd.mermaid"]
  }),
  dt(["puml"], "code", "text", {
    contentTypes: ["text/x-plantuml"]
  }),
  dt(["avsc"], "code", "text", {
    contentTypes: ["application/vnd.apache.avro+json"]
  }),
  dt(["sol"], "code", "text", {
    contentTypes: ["text/x-solidity"]
  }),
  dt(["move"], "code", "text", {
    contentTypes: ["text/x-move"]
  }),
  dt(["nim"], "code", "text", {
    contentTypes: ["text/x-nim"]
  }),
  dt(["cr"], "code", "text", {
    contentTypes: ["text/x-crystal"]
  }),
  dt(["ml", "mli"], "code", "text", {
    contentTypes: ["text/x-ocaml"]
  }),
  dt(["elm"], "code", "text", {
    contentTypes: ["text/x-elm"]
  }),
  dt(["rkt"], "code", "text", {
    contentTypes: ["text/x-racket"]
  }),
  dt(["lisp"], "code", "text", {
    contentTypes: ["text/x-lisp"]
  }),
  dt(["scm"], "code", "text", {
    contentTypes: ["text/x-scheme"]
  }),
  dt(["asm", "s"], "code", "text", {
    contentTypes: ["text/x-asm"]
  }),
  dt(["cu", "cuh"], "code", "text", {
    contentTypes: ["text/x-cuda"]
  }),
  dt(["d"], "code", "text", {
    contentTypes: ["text/x-d"]
  }),
  dt(["pas"], "code", "text", {
    contentTypes: ["text/x-pascal"]
  }),
  dt(["adb", "ads"], "code", "text", {
    contentTypes: ["text/x-ada"]
  }),
  dt(["cob", "cbl"], "code", "text", {
    contentTypes: ["text/x-cobol"]
  }),
  dt(["f90", "f95"], "code", "text", {
    contentTypes: ["text/x-fortran"]
  }),
  dt(["vhd", "vhdl"], "code", "text", {
    contentTypes: ["text/x-vhdl"]
  }),
  dt(["sv", "svh"], "code", "text", {
    contentTypes: ["text/x-systemverilog"]
  }),
  dt(["ino"], "code", "text", {
    contentTypes: ["text/x-arduino"]
  }),
  dt(["glsl", "vert", "frag"], "code", "text", {
    contentTypes: ["text/x-glsl"]
  }),
  dt(["wgsl"], "code", "text", {
    contentTypes: ["text/wgsl", "text/x-wgsl"]
  }),
  dt(["hlsl"], "code", "text", {
    contentTypes: ["text/x-hlsl"]
  }),
  dt(["rmd"], "code", "text", {
    contentTypes: ["text/x-r-markdown"]
  }),
  dt(["qmd"], "code", "text", {
    contentTypes: ["text/x-quarto"]
  }),
  dt(["bib"], "code", "text", {
    contentTypes: ["application/x-bibtex", "text/x-bibtex"]
  }),
  dt(["nix"], "code", "text", {
    contentTypes: ["text/x-nix"]
  }),
  dt(["cue"], "code", "text", {
    contentTypes: ["text/x-cue"]
  }),
  dt(["dhall"], "code", "text", {
    contentTypes: ["text/x-dhall"]
  }),
  dt(["org"], "code", "text", {
    contentTypes: ["text/org", "text/x-org"]
  }),
  dt(["wiki", "mediawiki"], "code", "text", {
    contentTypes: ["text/x-wiki", "text/x-mediawiki"]
  }),
  dt(["textile"], "code", "text", {
    contentTypes: ["text/x-textile"]
  }),
  dt(["pod"], "code", "text", {
    contentTypes: ["text/x-pod"]
  }),
  dt(["man", "roff"], "code", "text", {
    contentTypes: ["text/troff", "application/x-troff", "application/x-troff-man"]
  }),
  dt(["nfo"], "code", "text", {
    contentTypes: ["text/x-nfo"]
  }),
  dt(["npmrc"], "code", "text", {
    contentTypes: ["text/x-npmrc"]
  }),
  dt(["yarnrc"], "code", "text", {
    contentTypes: ["text/x-yarnrc"]
  }),
  dt(["gitattributes"], "code", "text", {
    contentTypes: ["text/x-gitattributes"]
  }),
  dt(["gitmodules"], "code", "text", {
    contentTypes: ["text/x-gitmodules"]
  }),
  dt(["md", "markdown", "mkd", "mkdn", "mdown"], "code", "text", {
    contentTypes: ["text/markdown", "text/x-markdown"]
  }),
  dt(["txt", "log", "text"], "text", "text", {
    contentTypes: ["text/plain"]
  }),
  dt(["zip"], "archive", "archive", {
    contentTypes: ["application/zip", "application/x-zip-compressed"]
  }),
  dt(["apk"], "archive", "archive", {
    targetFormat: "zip",
    contentTypes: ["application/vnd.android.package-archive"]
  }),
  dt(["ipa"], "archive", "archive", {
    targetFormat: "zip",
    contentTypes: ["application/x-ios-app"]
  })
], Nx = Ix(Tx), Po = [...Lx, ...Nx];
function Rx(t, e = {}) {
  const r = Ze(t.extension ?? yn(t.name)), n = Ha(t.contentType), o = e.routes ?? Po, i = r ? o.find((a) => a.extensions.includes(r)) : o.find((a) => n && a.contentTypes?.includes(n));
  return Bu(i, r);
}
function Bx(t = Po) {
  const e = /* @__PURE__ */ new Map(), r = /* @__PURE__ */ new Map();
  for (const n of t) {
    const o = { ...n, extensions: [...n.extensions] };
    for (const i of o.extensions)
      e.has(i) || e.set(i, o);
    for (const i of o.contentTypes ?? [])
      r.has(i) || r.set(i, o);
  }
  return (n) => {
    const o = Ze(n.extension ?? yn(n.name)), i = o ? e.get(o) : r.get(Ha(n.contentType));
    return Bu(i, o);
  };
}
function Bu(t, e) {
  if (!t)
    return null;
  const r = e || t.extensions[0];
  return {
    sourceFormat: r,
    targetFormat: t.targetFormat ?? r,
    family: t.family,
    driverId: t.driverId,
    conversion: t.conversion
  };
}
function yn(t) {
  if (!t)
    return;
  const e = t.search(/[?#]/), r = (e < 0 ? t : t.slice(0, e)).trim(), n = r.slice(Math.max(r.lastIndexOf("/"), r.lastIndexOf("\\")) + 1), o = /\.(7z|zip)\.\d{3,}$/i.exec(n);
  if (o) return o[1].toLowerCase();
  if (/\.[r-y]\d{2}$/i.test(n)) return "rar";
  if (/\.z\d{2,}$/i.test(n)) return "zip";
  const i = Px(n);
  if (i)
    return i;
  const a = n.lastIndexOf(".");
  if (!(a < 0 || a === n.length - 1))
    return a === 0 && n.indexOf(".", 1) < 0 ? Ze(n.slice(1)) : Ze(n.slice(a + 1));
}
function Px(t) {
  const e = t.trim().toLowerCase();
  if (e) {
    if (e === "dockerfile" || e.startsWith("dockerfile."))
      return "dockerfile";
    if (e === "makefile" || e === "gnumakefile" || e === "bsdmakefile")
      return "make";
    if (e === "cmakelists.txt")
      return "cmake";
  }
}
function Ze(t) {
  return String(t ?? "").trim().replace(/^\./, "").toLowerCase();
}
function dt(t, e, r, n = {}) {
  return {
    extensions: t.map(Ze).filter(Boolean),
    family: e,
    driverId: r,
    targetFormat: n.targetFormat ? Ze(n.targetFormat) : void 0,
    contentTypes: n.contentTypes?.map(Ha).filter(Boolean),
    conversion: n.conversion
  };
}
function Ha(t) {
  return String(t ?? "").split(";", 1)[0].trim().toLowerCase();
}
function Ix(t) {
  const e = /* @__PURE__ */ new Set();
  return t.flatMap((r) => {
    const n = Ze(r.sourceFormat), o = Ze(r.targetFormat);
    return !n || !o || n === o || e.has(n) ? [] : typeof __FILENS_CAD_ENGINES_ENABLED__ < "u" && !__FILENS_CAD_ENGINES_ENABLED__ && (n === "dgn" || n === "rvt") ? [] : (e.add(n), o === "glb" ? dt([n], "model3d", "model3d", {
      targetFormat: o,
      contentTypes: ["application/x-revit", "application/vnd.autodesk.revit"],
      conversion: { required: !0, reason: "Revit project geometry is read in the WASM core for 3D preview" }
    }) : o === "dxf" || o === "cad-json" ? dt([n], "cad", "cad", {
      targetFormat: o,
      contentTypes: fi(n),
      conversion: { required: !0, reason: o === "cad-json" ? `${n.toUpperCase()} drawings are read directly into a drawing model in the WASM core for 2D preview` : "DWG drawings are converted to UTF-8 DXF in the WASM conversion core for 2D preview" }
    }) : o === "jpg" || o === "jpeg" || o === "png" ? dt([n], "image", "image", {
      targetFormat: o,
      contentTypes: fi(n),
      conversion: {
        required: !0,
        reason: ["tif", "tiff", "tga", "pgm", "pbm", "pnm", "dds", "hdr", "dib", "cur", "pcx", "exr", "jxl", "qoi", "ff"].includes(n) ? "Raster images are decoded to PNG in the WASM conversion core; TIFF previews display the first image" : n === "ppm" ? "PPM images are decoded to PNG in the WASM conversion core" : ["psd", "psb"].includes(n) ? "Photoshop files use their saved merged image (8-bit RGB or grayscale) in the WASM conversion core" : ["apk", "ipa", "exe", "dll", "mui", "mun", "ico"].includes(n) ? "application icons are extracted to PNG in the WASM conversion core" : o === "png" ? "ICNS files use their embedded PNG icon preview" : "camera RAW files use their embedded JPEG preview"
      }
    }) : dt([n], jx(o), o, {
      targetFormat: o,
      contentTypes: fi(n),
      conversion: { required: !0, reason: $x(o) }
    }));
  });
}
function jx(t) {
  switch (t) {
    case "docx":
      return "flow";
    case "xlsx":
      return "workbook";
    default:
      return "paged";
  }
}
function $x(t) {
  switch (t) {
    case "pdf":
      return "AI, EPS and PS artwork uses vector PDF; PostScript interpretation omits built-in font outlines";
    case "docx":
      return "legacy or compatible text documents are normalized to DOCX";
    case "xlsx":
      return "legacy or compatible spreadsheets are normalized to XLSX";
    default:
      return "legacy or compatible presentations are normalized to PPTX";
  }
}
function fi(t) {
  switch (t) {
    case "dib":
      return ["image/x-dib"];
    case "cur":
      return ["image/x-cursor"];
    case "pcx":
      return ["image/vnd.zbrush.pcx", "image/x-pcx"];
    case "exr":
      return ["image/x-exr", "image/aces"];
    case "jxl":
      return ["image/jxl"];
    case "qoi":
      return ["image/qoi"];
    case "ff":
      return ["image/x-farbfeld"];
    case "dwg":
      return ["image/vnd.dwg", "application/acad", "application/x-acad", "application/dwg"];
    case "dgn":
      return ["image/vnd.dgn", "application/x-dgn"];
    case "tif":
    case "tiff":
      return ["image/tiff", "image/x-tiff"];
    case "tga":
      return ["image/x-tga", "image/x-targa"];
    case "pgm":
      return ["image/x-portable-graymap"];
    case "pbm":
      return ["image/x-portable-bitmap"];
    case "pnm":
      return ["image/x-portable-anymap"];
    case "dds":
      return ["image/vnd-ms.dds", "image/x-dds"];
    case "hdr":
      return ["image/vnd.radiance"];
    case "psd":
      return ["image/vnd.adobe.photoshop", "image/x-photoshop"];
    case "psb":
      return ["image/vnd.adobe.photoshop", "image/x-photoshop"];
    case "ai":
      return ["application/illustrator", "application/vnd.adobe.illustrator"];
    case "eps":
      return ["application/eps", "application/x-eps", "image/x-eps"];
    case "ps":
      return ["application/postscript"];
    case "ppm":
      return ["image/x-portable-pixmap"];
    case "apk":
      return ["application/vnd.android.package-archive"];
    case "ipa":
      return ["application/x-ios-app"];
    case "exe":
      return ["application/vnd.microsoft.portable-executable", "application/x-msdownload"];
    case "icns":
      return ["image/icns", "image/x-icns", "application/x-icns"];
    case "ppt":
    case "pps":
    case "pot":
      return ["application/vnd.ms-powerpoint"];
    case "dps":
      return ["application/vnd.ms-powerpoint", "application/wps-office.dps"];
    case "dpt":
      return ["application/wps-office.dpt"];
    case "ppsx":
      return ["application/vnd.openxmlformats-officedocument.presentationml.slideshow"];
    case "pptm":
      return ["application/vnd.ms-powerpoint.presentation.macroenabled.12"];
    case "ppsm":
      return ["application/vnd.ms-powerpoint.slideshow.macroenabled.12"];
    case "potx":
      return ["application/vnd.openxmlformats-officedocument.presentationml.template"];
    case "potm":
      return ["application/vnd.ms-powerpoint.template.macroenabled.12"];
    case "odp":
      return ["application/vnd.oasis.opendocument.presentation"];
    case "otp":
      return ["application/vnd.oasis.opendocument.presentation-template"];
    case "fodp":
      return ["application/vnd.oasis.opendocument.presentation-flat-xml"];
    case "sxi":
      return ["application/vnd.sun.xml.impress"];
    case "sti":
      return ["application/vnd.sun.xml.impress.template"];
    case "odg":
      return ["application/vnd.oasis.opendocument.graphics"];
    case "otg":
      return ["application/vnd.oasis.opendocument.graphics-template"];
    case "fodg":
      return ["application/vnd.oasis.opendocument.graphics-flat-xml"];
    case "sxd":
      return ["application/vnd.sun.xml.draw"];
    case "std":
      return ["application/vnd.sun.xml.draw.template"];
    case "doc":
    case "dot":
      return ["application/msword"];
    case "docm":
      return ["application/vnd.ms-word.document.macroenabled.12"];
    case "dotm":
      return ["application/vnd.ms-word.template.macroenabled.12"];
    case "dotx":
      return ["application/vnd.openxmlformats-officedocument.wordprocessingml.template"];
    case "wps":
      return ["application/vnd.ms-works", "application/wps-office.wps"];
    case "wpt":
      return ["application/wps-office.wpt"];
    case "rtf":
      return ["application/rtf", "text/rtf"];
    case "odt":
      return ["application/vnd.oasis.opendocument.text"];
    case "ott":
      return ["application/vnd.oasis.opendocument.text-template"];
    case "fodt":
      return ["application/vnd.oasis.opendocument.text-flat-xml"];
    case "sxw":
      return ["application/vnd.sun.xml.writer"];
    case "stw":
      return ["application/vnd.sun.xml.writer.template"];
    case "txt":
    case "text":
    case "log":
      return ["text/plain"];
    case "md":
    case "markdown":
    case "mkd":
    case "mkdn":
    case "mdown":
      return ["text/markdown", "text/x-markdown"];
    case "html":
    case "htm":
    case "shtml":
      return ["text/html"];
    case "xhtml":
    case "xht":
    case "xhtm":
      return ["application/xhtml+xml", "text/html"];
    case "epub":
      return ["application/epub+zip"];
    case "fb2":
      return ["application/x-fictionbook+xml"];
    case "xml":
      return ["application/xml", "text/xml"];
    case "rss":
      return ["application/rss+xml", "application/xml", "text/xml"];
    case "atom":
      return ["application/atom+xml", "application/xml", "text/xml"];
    case "kml":
      return ["application/vnd.google-earth.kml+xml", "application/kml+xml", "application/xml", "text/xml"];
    case "gpx":
      return ["application/gpx+xml", "application/xml", "text/xml"];
    case "ttml":
    case "dfxp":
      return ["application/ttml+xml", "application/xml", "text/xml"];
    case "xsd":
      return ["application/xsd+xml", "application/xml", "text/xml"];
    case "xsl":
    case "xslt":
      return ["application/xslt+xml", "text/xsl", "application/xml", "text/xml"];
    case "wsdl":
      return ["application/wsdl+xml", "application/xml", "text/xml"];
    case "plist":
      return ["application/x-plist", "application/xml", "text/xml"];
    case "pom":
      return ["application/xml", "text/xml"];
    case "yaml":
    case "yml":
      return ["application/yaml", "application/x-yaml", "text/yaml", "text/x-yaml"];
    case "toml":
      return ["application/toml", "text/toml", "text/x-toml"];
    case "ini":
      return ["text/x-ini"];
    case "rst":
    case "rest":
      return ["text/x-rst", "text/prs.fallenstein.rst"];
    case "adoc":
    case "asciidoc":
    case "asc":
      return ["text/asciidoc", "text/x-asciidoc"];
    case "tex":
    case "latex":
    case "ltx":
    case "sty":
    case "cls":
      return ["application/x-tex", "text/x-tex"];
    case "properties":
      return ["text/x-java-properties"];
    case "env":
      return ["application/x-env", "text/x-env"];
    case "conf":
    case "config":
    case "cfg":
    case "cnf":
      return ["text/x-config"];
    case "sql":
      return ["application/sql", "application/x-sql", "text/x-sql"];
    case "js":
    case "jsx":
    case "mjs":
    case "cjs":
      return ["text/javascript", "application/javascript"];
    case "ts":
    case "tsx":
    case "mts":
    case "cts":
      return ["text/typescript", "application/typescript"];
    case "vue":
      return ["text/x-vue"];
    case "css":
      return ["text/css"];
    case "scss":
    case "sass":
      return ["text/x-scss", "text/x-sass"];
    case "less":
      return ["text/x-less"];
    case "c":
    case "h":
      return ["text/x-csrc"];
    case "cpp":
    case "cc":
    case "cxx":
    case "hpp":
    case "hh":
    case "hxx":
      return ["text/x-c++src"];
    case "cs":
      return ["text/x-csharp"];
    case "go":
      return ["text/x-go"];
    case "java":
      return ["text/x-java-source"];
    case "kt":
    case "kts":
      return ["text/x-kotlin"];
    case "lua":
      return ["text/x-lua"];
    case "php":
      return ["application/x-httpd-php", "text/x-php"];
    case "py":
      return ["text/x-python"];
    case "rb":
      return ["text/x-ruby"];
    case "rs":
      return ["text/rust", "text/x-rustsrc"];
    case "sh":
    case "bash":
      return ["application/x-sh", "text/x-shellscript"];
    case "bat":
    case "cmd":
      return ["application/x-msdos-program", "text/x-msdos-batch"];
    case "ps1":
      return ["text/x-powershell"];
    case "swift":
      return ["text/x-swift"];
    case "jsonc":
      return ["application/jsonc", "text/jsonc"];
    case "json5":
      return ["application/json5", "text/json5"];
    case "ipynb":
      return ["application/x-ipynb+json"];
    case "gql":
    case "graphql":
      return ["application/graphql", "text/graphql"];
    case "proto":
      return ["application/x-protobuf", "text/x-protobuf", "text/proto"];
    case "diff":
      return ["text/x-diff"];
    case "patch":
      return ["text/x-patch"];
    case "gitignore":
      return ["text/x-gitignore"];
    case "dockerignore":
      return ["text/x-dockerignore"];
    case "editorconfig":
      return ["text/x-editorconfig"];
    case "r":
      return ["text/x-r", "text/r"];
    case "dart":
      return ["text/x-dart"];
    case "scala":
      return ["text/x-scala"];
    case "groovy":
    case "gradle":
      return ["text/x-groovy"];
    case "pl":
      return ["text/x-perl"];
    case "ex":
      return ["text/x-elixir"];
    case "erl":
      return ["text/x-erlang"];
    case "fs":
    case "fsi":
    case "fsx":
      return ["text/x-fsharp"];
    case "vb":
      return ["text/x-vb"];
    case "clj":
      return ["text/x-clojure"];
    case "hs":
      return ["text/x-haskell"];
    case "jl":
      return ["text/x-julia"];
    case "zig":
      return ["text/x-zig"];
    case "m":
    case "matlab":
      return ["text/x-matlab"];
    case "svelte":
      return ["text/x-svelte"];
    case "astro":
      return ["text/x-astro"];
    case "mdx":
      return ["text/mdx", "text/x-mdx"];
    case "tf":
    case "tfvars":
    case "hcl":
      return ["text/x-hcl"];
    case "rego":
      return ["text/x-rego"];
    case "bicep":
      return ["text/x-bicep"];
    case "prisma":
      return ["text/x-prisma"];
    case "dockerfile":
      return ["text/x-dockerfile"];
    case "cmake":
      return ["text/x-cmake"];
    case "make":
    case "mk":
      return ["text/x-makefile"];
    case "zsh":
    case "fish":
      return ["text/x-shellscript"];
    case "csproj":
    case "vbproj":
    case "fsproj":
    case "props":
    case "targets":
      return ["application/x-msbuild"];
    case "sln":
      return ["text/x-ms-sln"];
    case "cshtml":
    case "razor":
      return ["text/x-cshtml"];
    case "mustache":
    case "hbs":
      return ["text/x-handlebars-template"];
    case "liquid":
      return ["text/x-liquid"];
    case "jinja":
      return ["text/x-jinja"];
    case "twig":
      return ["text/x-twig"];
    case "ejs":
      return ["text/x-ejs"];
    case "erb":
      return ["text/x-erb"];
    case "haml":
      return ["text/x-haml"];
    case "slim":
      return ["text/x-slim"];
    case "mermaid":
    case "mmd":
      return ["text/vnd.mermaid"];
    case "puml":
      return ["text/x-plantuml"];
    case "avsc":
      return ["application/vnd.apache.avro+json"];
    case "sol":
      return ["text/x-solidity"];
    case "move":
      return ["text/x-move"];
    case "nim":
      return ["text/x-nim"];
    case "cr":
      return ["text/x-crystal"];
    case "ml":
    case "mli":
      return ["text/x-ocaml"];
    case "elm":
      return ["text/x-elm"];
    case "rkt":
      return ["text/x-racket"];
    case "lisp":
      return ["text/x-lisp"];
    case "scm":
      return ["text/x-scheme"];
    case "asm":
    case "s":
      return ["text/x-asm"];
    case "cu":
    case "cuh":
      return ["text/x-cuda"];
    case "d":
      return ["text/x-d"];
    case "pas":
      return ["text/x-pascal"];
    case "adb":
    case "ads":
      return ["text/x-ada"];
    case "cob":
    case "cbl":
      return ["text/x-cobol"];
    case "f90":
    case "f95":
      return ["text/x-fortran"];
    case "vhd":
    case "vhdl":
      return ["text/x-vhdl"];
    case "sv":
    case "svh":
      return ["text/x-systemverilog"];
    case "ino":
      return ["text/x-arduino"];
    case "glsl":
    case "vert":
    case "frag":
      return ["text/x-glsl"];
    case "wgsl":
      return ["text/wgsl", "text/x-wgsl"];
    case "hlsl":
      return ["text/x-hlsl"];
    case "rmd":
      return ["text/x-r-markdown"];
    case "qmd":
      return ["text/x-quarto"];
    case "bib":
      return ["application/x-bibtex", "text/x-bibtex"];
    case "nix":
      return ["text/x-nix"];
    case "cue":
      return ["text/x-cue"];
    case "dhall":
      return ["text/x-dhall"];
    case "org":
      return ["text/org", "text/x-org"];
    case "wiki":
    case "mediawiki":
      return ["text/x-wiki", "text/x-mediawiki"];
    case "textile":
      return ["text/x-textile"];
    case "pod":
      return ["text/x-pod"];
    case "man":
    case "roff":
      return ["text/troff", "application/x-troff", "application/x-troff-man"];
    case "nfo":
      return ["text/x-nfo"];
    case "srt":
      return ["application/x-subrip", "text/srt"];
    case "vtt":
      return ["text/vtt"];
    case "sbv":
      return ["text/x-sbv"];
    case "ass":
      return ["text/x-ass", "application/x-ass"];
    case "ssa":
      return ["text/x-ssa", "application/x-ssa"];
    case "ics":
      return ["text/calendar"];
    case "vcf":
      return ["text/vcard", "text/x-vcard"];
    case "eml":
      return ["message/rfc822"];
    case "mbox":
      return ["application/mbox", "application/x-mbox"];
    case "msg":
      return ["application/vnd.ms-outlook", "application/x-msg"];
    case "oft":
      return ["application/vnd.ms-outlook", "application/x-ms-outlook"];
    case "mht":
    case "mhtml":
      return ["message/rfc822", "multipart/related", "application/x-mimearchive"];
    case "npmrc":
      return ["text/x-npmrc"];
    case "yarnrc":
      return ["text/x-yarnrc"];
    case "gitattributes":
      return ["text/x-gitattributes"];
    case "gitmodules":
      return ["text/x-gitmodules"];
    case "xls":
    case "xlt":
      return ["application/vnd.ms-excel"];
    case "xlsm":
      return ["application/vnd.ms-excel.sheet.macroenabled.12"];
    case "xltm":
      return ["application/vnd.ms-excel.template.macroenabled.12"];
    case "et":
      return ["application/vnd.ms-excel", "application/wps-office.et"];
    case "ett":
      return ["application/wps-office.ett"];
    case "xltx":
      return ["application/vnd.openxmlformats-officedocument.spreadsheetml.template"];
    case "ods":
      return ["application/vnd.oasis.opendocument.spreadsheet"];
    case "ots":
      return ["application/vnd.oasis.opendocument.spreadsheet-template"];
    case "fods":
      return ["application/vnd.oasis.opendocument.spreadsheet-flat-xml"];
    case "sxc":
      return ["application/vnd.sun.xml.calc"];
    case "stc":
      return ["application/vnd.sun.xml.calc.template"];
    case "dbf":
      return ["application/x-dbf", "application/dbf", "application/vnd.dbf"];
    case "slk":
      return ["text/spreadsheet", "text/x-sylk", "application/x-sylk"];
    case "dif":
      return ["application/x-dif", "text/x-dif"];
    case "csv":
      return ["text/csv", "application/csv"];
    case "tsv":
    case "tab":
      return ["text/tab-separated-values"];
    case "psv":
      return ["text/x-pipe-separated-values", "text/pipe-separated-values"];
    case "json":
      return ["application/json"];
    case "jsonl":
    case "ndjson":
    case "jsonlines":
    case "ldjson":
      return ["application/x-ndjson", "application/jsonl", "application/jsonlines"];
    default:
      return [];
  }
}
async function _c(t, e, r, n, o = !1) {
  const i = ArrayBuffer.isView(t), a = i ? await ua(t, { signal: r, maxEntryBytes: vr.maxEntryBytes, sensitive: o }) : t;
  if (r?.throwIfAborted(), a.size > vr.maxEntries) throw new Error("Document contains too many package entries.");
  return (n ? [a.get(n)] : [...a.values()]).filter((c) => !!c && !c.directory && (!!n || /^(word|xl|ppt)\/embeddings\/[^/]+$/i.test(c.name))).map((c) => {
    const l = async (d) => {
      r?.throwIfAborted();
      const u = d ?? r, f = await Ef(async () => {
        const h = await c.bytes(void 0, u);
        return o && !i ? new Uint8Array(h) : h;
      }, c.size, e, u, o ? dn : void 0);
      return Ui(f, { name: bo(c.name), size: f.byteLength }, o);
    };
    return {
      id: c.name,
      name: bo(c.name),
      size: c.size,
      readRaw: l,
      read: async (d) => {
        const u = await l(d);
        return Dx(u.source, u.name, o);
      }
    };
  });
}
function bo(t) {
  return t.replace(/\\/g, "/").split("/").pop()?.replace(/[\u0000-\u001f\u007f]/g, "").trim() || "attachment.bin";
}
function Ui(t, e, r = !1) {
  return { ...e, source: t, ...r ? { sensitive: !0, releaseSensitiveSource: () => dn(t) } : {} };
}
function dn(t) {
  t.byteLength && t.fill(0);
}
async function Dx(t, e, r = !1) {
  let n = t;
  try {
    if ([208, 207, 17, 224, 161, 177, 26, 225].every((o, i) => t[i] === o)) {
      const o = await import("./cfb-DmuxwoHw.js").then((c) => c.c), i = o.read(t, { type: "array" }), a = o.find(i, "Ole10Native"), s = a ? void 0 : o.find(i, "Package");
      if (a) {
        const c = new Uint8Array(a.content);
        try {
          ({ payload: n, name: e } = Ox(c, e));
        } finally {
          r && dn(c);
        }
      } else if (s)
        n = new Uint8Array(s.content);
      else {
        const c = o.find(i, "WordDocument") ? "doc" : o.find(i, "Workbook") || o.find(i, "Book") ? "xls" : o.find(i, "PowerPoint Document") ? "ppt" : void 0;
        if (c) return Ui(t, { name: Pu(e, c), extension: c }, r);
      }
    }
    return Ui(n, await zx(n, e), r);
  } catch (o) {
    throw r && dn(n), o;
  } finally {
    r && n !== t && dn(t);
  }
}
function Ox(t, e) {
  const r = new DataView(t.buffer, t.byteOffset, t.byteLength);
  if (t.length < 6) throw new Error("The embedded OLE attachment is truncated.");
  const n = r.getUint32(0, !0);
  if (n > t.length - 4) throw new Error("The embedded OLE attachment is truncated.");
  const o = Math.min(t.length, n + 4);
  let i = 6;
  const a = () => {
    const l = t.indexOf(0, i);
    if (l < i || l >= o) throw new Error("Invalid embedded OLE filename.");
    const d = new TextDecoder().decode(t.subarray(i, l));
    return i = l + 1, d;
  }, s = a();
  if (a(), i += 4, a(), i + 4 > o) throw new Error("The embedded OLE attachment is truncated.");
  const c = r.getUint32(i, !0);
  if (i += 4, c > o - i) throw new Error("The embedded OLE attachment is truncated.");
  return { payload: t.slice(i, i + c), name: bo(s || e) };
}
function Pu(t, e) {
  return `${t.replace(/\.[^.]*$/, "")}.${e}`;
}
async function zx(t, e) {
  let r = yn(e);
  if (r === "bin" || !e.includes(".")) {
    if (new TextDecoder().decode(t.subarray(0, 5)) === "%PDF-") r = "pdf";
    else if (t[0] === 80 && t[1] === 75) {
      const o = await ua(t);
      r = o.has("word/document.xml") ? "docx" : o.has("xl/workbook.xml") ? "xlsx" : o.has("ppt/presentation.xml") ? "pptx" : "zip";
    } else [82, 97, 114, 33, 26, 7].every((o, i) => t[i] === o) ? r = "rar" : [55, 122, 188, 175, 39, 28].every((o, i) => t[i] === o) ? r = "7z" : t[0] === 31 && t[1] === 139 ? r = "gz" : t[0] === 137 && t[1] === 80 && t[2] === 78 && t[3] === 71 ? r = "png" : t[0] === 255 && t[1] === 216 && (r = "jpg");
    r && r !== "bin" && (e = Pu(e, r));
  }
  return { name: e, extension: r, size: t.byteLength };
}
const Hx = { maxVolumes: 256 };
function Xi(t) {
  let e = /^(.*\.part)(\d+)(\.rar)$/i.exec(t);
  if (e) return { format: "rar", kind: "rar-part", key: `${e[1]}*.rar`.toLowerCase(), base: e[1], index: Number(e[2]) - 1, width: e[2].length };
  if (e = /^(.*\.(7z|zip))\.(\d{3,})$/i.exec(t), e) return { format: e[2].toLowerCase(), kind: "numbered", key: `${e[1]}.*`.toLowerCase(), base: e[1], index: Number(e[3]) - 1, width: e[3].length };
  if (e = /^(.*)\.([r-y])(\d{2})$/i.exec(t), e) return { format: "rar", kind: "rar-old", key: `${e[1]}.rar`.toLowerCase(), base: e[1], index: (e[2].toLowerCase().charCodeAt(0) - 114) * 100 + Number(e[3]) + 1, width: 2 };
  if (e = /^(.*)\.rar$/i.exec(t), e) return { format: "rar", kind: "rar-old", key: t.toLowerCase(), base: e[1], index: 0, width: 2 };
  if (e = /^(.*)\.z(\d{2,})$/i.exec(t), e) return { format: "zip", kind: "zip", key: `${e[1]}.zip`.toLowerCase(), base: e[1], index: Number(e[2]) - 1, width: e[2].length };
  if (e = /^(.*)\.zip$/i.exec(t), e) return { format: "zip", kind: "zip", key: t.toLowerCase(), base: e[1], index: 1 / 0, width: 2 };
}
function Vn(t) {
  const e = Xi(t);
  return !!(e && (e.kind === "numbered" || e.kind === "rar-part" || !/\.(rar|zip)$/i.test(t)));
}
function Ux(t, e) {
  const r = Xi(t);
  if (!r) return;
  const n = e.flatMap((s) => {
    const c = Xi(s.name);
    return c?.key === r.key && c.kind === r.kind ? [{ file: s, info: c }] : [];
  }).sort((s, c) => s.info.index - c.info.index);
  if (!n.length || n.length === 1 && !Vn(t)) return;
  if (n.length > Hx.maxVolumes) throw new Error("Archive contains too many volumes.");
  const o = /* @__PURE__ */ new Set();
  for (const { info: s } of n) {
    if (o.has(s.index)) throw new Error("Duplicate archive volume numbers.");
    if (s.index < 0 || !Number.isSafeInteger(s.index) && !(s.kind === "zip" && s.index === 1 / 0)) throw new Error("Invalid archive volume number.");
    o.add(s.index);
  }
  const i = n.filter((s) => s.info.index !== 1 / 0);
  for (let s = 0; s < i.length; s++)
    if (i[s].info.index !== s)
      throw new Error(`Missing archive volume: ${Xx(r, s)}. Select all parts of the archive.`);
  if (r.kind === "zip" && !n.some((s) => s.info.index === 1 / 0))
    throw new Error(`Missing archive volume: ${r.base}.zip. Select all parts of the archive.`);
  const a = r.kind === "zip" ? n[n.length - 1].file : n[0].file;
  return { format: r.format, primary: a, files: [a, ...n.map((s) => s.file).filter((s) => s !== a)] };
}
function Xx(t, e) {
  return t.kind === "rar-part" ? `${t.base}${String(e + 1).padStart(t.width, "0")}.rar` : t.kind === "numbered" ? `${t.base}.${String(e + 1).padStart(t.width, "0")}` : t.kind === "zip" ? `${t.base}.z${String(e + 1).padStart(t.width, "0")}` : e === 0 ? `${t.base}.rar` : `${t.base}.${String.fromCharCode(114 + Math.floor((e - 1) / 100))}${String((e - 1) % 100).padStart(2, "0")}`;
}
function Mc(t, e, r, n = (o) => Po.some((i) => i.driverId === t && i.extensions.includes(Ze(o)))) {
  let o, i;
  return {
    id: t,
    family: e,
    supports: (a) => o ? o.supports(a) : n(a),
    loadDriver() {
      return i ??= Promise.resolve().then(r).then((a) => {
        if (a.id !== t || a.loadDriver) throw new Error(`Invalid lazy preview driver: ${t}.`);
        return o = a, a;
      }).catch((a) => {
        throw i = void 0, a;
      });
    },
    createSession(a, s) {
      if (!o) throw new Error(`Preview driver ${t} must be loaded before creating a session.`);
      return o.createSession(a, s);
    }
  };
}
function Wx() {
  return [
    Mc("pptx", "paged", () => Promise.resolve().then(() => Ex).then(({ createPptxPreviewDriver: t }) => t())),
    ...["image", "text", "html", "media"].map((t) => Mc(
      t,
      t === "media" ? "video" : t,
      () => import("./native-drivers-DJTvrsVU.js").then(({ createDefaultNativePreviewDrivers: e }) => e().find((r) => r.id === t))
    ))
  ];
}
let qx;
class Gx {
  drivers = /* @__PURE__ */ new Map();
  routes;
  constructor(e = {}) {
    this.routes = e.routes;
    for (const r of e.drivers ?? [])
      this.register(r);
  }
  register(e) {
    this.drivers.set(e.id, e);
  }
  unregister(e) {
    this.drivers.delete(e);
  }
  getDriver(e) {
    return this.drivers.get(e);
  }
  listDrivers() {
    return [...this.drivers.values()];
  }
  resolve(e) {
    const r = this.routes ? Rx(e, { routes: this.routes }) : (qx ??= Bx())(e);
    return r ? {
      route: r,
      driver: this.drivers.get(r.driverId)
    } : null;
  }
}
function Yx(t) {
  return new Gx(t);
}
function Vx(t, e, r, n) {
  const o = t.ownerDocument, i = o.createElement("div");
  i.className = "filens-attachments-shell";
  const a = o.createElement("div");
  a.className = "filens-attachments-document", i.append(a), t.replaceChildren(i);
  const s = n(a), c = e.containerContext ?? Yc(), l = e.translate ?? ((P) => P), d = /* @__PURE__ */ new Map(), u = [], f = /* @__PURE__ */ new Set();
  let h, m, p, g, v, x = [], y, S = !1, F, k = [], M = [];
  const C = () => p ? { ...p.getState(), loading: !1, error: null } : { ...s.getState(), warnings: [...s.getState().warnings, ...k] }, R = (P, Y) => {
    for (const O of d.get(P) ?? []) O(Y);
  };
  for (const P of ["loading", "rendered", "statechange", "error", "warnings"])
    u.push(s.on(P, (Y) => {
      m || R(P, Y);
    }));
  const N = () => {
    const P = m, Y = p, O = g;
    m = void 0, p = void 0, g = void 0, P?.controller.abort();
    try {
      x.splice(0).forEach((ht) => ht());
    } finally {
      try {
        Y?.destroy();
      } finally {
        P?.releases.forEach((ht) => ht()), P?.releases.clear();
      }
    }
    if (O?.remove(), m) return;
    const Q = i.classList.contains("filens-attachments-shell--inline-child");
    i.classList.remove("filens-attachments-shell--inline-child"), a.hidden = !1, a.inert = !1, v && (v.hidden = !1, v.inert = !1);
    const $ = F;
    if (F = void 0, Q && $) {
      const ht = h;
      o.defaultView?.requestAnimationFrame(() => {
        if (h !== ht || ht?.signal.aborted || m || !o.activeElement?.contains(a)) return;
        const st = $.isConnected ? $ : o.getElementById($.id);
        st && a.contains(st) && st.focus({ preventScroll: !0 });
      });
    } else $?.isConnected && $.focus({ preventScroll: !0 });
    R("statechange", C());
  }, T = (P, Y) => {
    const O = o.createElement("button");
    return O.type = "button", O.textContent = P, O.addEventListener("click", Y), O;
  }, q = async (P, Y) => {
    const O = P.source, Q = ArrayBuffer.isView(O) && O.buffer instanceof ArrayBuffer ? new Uint8Array(O.buffer, O.byteOffset, O.byteLength) : void 0, $ = Q ?? new Uint8Array(await Jn(O, { signal: Y }));
    let ht;
    try {
      Y?.throwIfAborted(), ht = URL.createObjectURL(new Blob([$], { type: P.contentType ?? "application/octet-stream" }));
    } finally {
      !Q && P.sensitive && $.fill(0);
    }
    f.add(ht);
    const st = o.createElement("a");
    st.href = ht, st.download = P.name ?? "attachment.bin", st.click(), setTimeout(() => {
      f.delete(ht) && URL.revokeObjectURL(ht);
    }, 1e3);
  }, z = async (P, Y = !1, O) => {
    const Q = h;
    if (!Q || Q.signal.aborted) return;
    const $ = S, ht = F ?? O ?? (o.activeElement instanceof HTMLElement ? o.activeElement : void 0);
    if (N(), h !== Q || Q.signal.aborted || m) return;
    F = ht;
    const st = new AbortController(), yt = m = { controller: st, releases: /* @__PURE__ */ new Set() }, vt = () => {
      m === yt && N();
    }, kt = Q.signal;
    kt.addEventListener("abort", vt, { once: !0 }), st.signal.addEventListener("abort", () => kt.removeEventListener("abort", vt), { once: !0 });
    const I = () => m === yt && !st.signal.aborted;
    O ? (i.classList.add("filens-attachments-shell--inline-child"), a.inert = !0, v && (v.inert = !0)) : (a.hidden = !0, v && (v.hidden = !0)), g = o.createElement("div"), g.className = "filens-attachment-panel";
    const H = o.createElement("div");
    H.className = "filens-attachment-navigation", H.dataset.previewControls = "";
    const U = T(l("Back to document"), N), gt = o.createElement("span");
    gt.textContent = `${y ?? l("Document")} › ${P.name}`, H.append(U, gt);
    const D = o.createElement("p");
    D.className = "filens-attachment-status", D.setAttribute("role", "status"), D.textContent = l("Loading preview...");
    const mt = o.createElement("div");
    mt.className = "filens-attachment-preview", g.append(H, D, mt), i.append(g);
    const W = (xt) => {
      if (I()) {
        if (Qr(xt) === "password_cancelled") {
          N();
          return;
        }
        D.hidden = !1, D.textContent = xt.message, D.setAttribute("role", "alert");
      }
    };
    let V;
    const ft = (xt) => {
      const Ct = xt.releaseSensitiveSource;
      Ct && (yt.releases.delete(Ct), Ct());
    }, rt = async (xt) => {
      st.signal.throwIfAborted();
      const Ct = await Ue(xt(st.signal), st.signal, ft);
      return st.signal.aborted && (ft(Ct), st.signal.throwIfAborted()), Ct.releaseSensitiveSource ? (yt.releases.add(Ct.releaseSensitiveSource), { ...Ct, sensitive: !0 }) : Ct;
    }, St = async () => {
      if (V) return V;
      try {
        return await rt((xt) => P.read(xt));
      } catch (xt) {
        if (st.signal.throwIfAborted(), Qr(xt) || !P.readRaw) throw xt;
        return rt((Ct) => P.readRaw(Ct));
      }
    };
    H.append(T(l("Download attachment"), () => {
      St().then(async (xt) => {
        try {
          await q(xt, st.signal);
        } finally {
          xt !== V && I() && ft(xt);
        }
      }).catch(W);
    })), H.append(T(l("Retry"), () => {
      z(P, !1, O);
    })), U.focus({ preventScroll: !0 });
    try {
      const xt = Y ? c : Cf(c);
      if (V = Y ? await St() : await rt((It) => P.read(It)), !I()) return;
      if (!Y && V.name && (Vn(V.name) || /\.(rar|zip)$/i.test(V.name) && M.some((It) => It !== P && (Vn(It.name) || /\.bin$/i.test(It.name))))) {
        const It = [{ ...V, name: V.name }];
        for (const Lt of M)
          if (!(Lt === P || !Vn(Lt.name) && !/\.(rar|zip|bin)$/i.test(Lt.name)))
            try {
              const Ht = await rt((Wt) => Lt.read(Wt));
              Ht.name ? It.push({ ...Ht, name: Ht.name }) : ft(Ht);
            } catch (Ht) {
              if (st.signal.throwIfAborted(), Qr(Ht) || Ht instanceof Error && /limit/.test(Ht.message)) throw Ht;
            }
        const Pt = Ux(V.name, It);
        for (const Lt of It)
          (Pt ? !Pt.files.includes(Lt) : Lt !== It[0]) && ft(Lt);
        Pt && (V = {
          ...Pt.primary,
          sensitive: Pt.files.some((Lt) => Lt.sensitive),
          archiveVolumes: Pt.files.slice(1).map((Lt) => ({ name: Lt.name, source: Lt.source }))
        });
      }
      if (gt.textContent = `${y ?? l("Document")} › ${V.name ?? P.name}`, Y) {
        await q(V, st.signal), I() && N();
        return;
      }
      if (!e.previewerFactory) throw new Error(l("No previewer is configured for this attachment."));
      p = e.previewerFactory(mt, { ...e, containerContext: xt }), x = [
        p.on("error", W),
        p.on("statechange", () => {
          I() && R("statechange", C());
        }),
        p.on("warnings", (It) => {
          I() && R("warnings", It);
        }),
        p.on("rendered", () => {
          I() && R("rendered", C());
        })
      ];
      const { releaseSensitiveSource: Ct, ...Dt } = V;
      if (await Ue(p.preview($ ? { ...Dt, sensitive: !0 } : Dt), st.signal), !I()) return;
      p.getState().error ? W(new Error(p.getState().error)) : D.hidden = !0, R("statechange", C());
    } catch (xt) {
      W(xt instanceof Error ? xt : new Error(String(xt))), I() && R("statechange", C());
    }
  };
  function X() {
    const P = v = o.createElement("details");
    P.className = "filens-attachments", P.inert = a.inert, P.dataset.previewControls = "";
    const Y = o.createElement("summary");
    return Y.textContent = l("Attachments"), P.append(Y), i.prepend(P), { details: P, summary: Y };
  }
  function Z(P, Y, O) {
    Y.textContent = `${l("Attachments")} (${O.length})`;
    const Q = o.createElement("ul");
    for (const $ of O) {
      const ht = o.createElement("li");
      ht.append(
        T($.name, () => {
          z($);
        }),
        T(l("Download attachment"), () => {
          z($, !0);
        })
      ), Q.append(ht);
    }
    P.append(Q);
  }
  function ot(P) {
    P !== !!k.length && (k = P ? [l("Some document attachments could not be read.")] : [], R("warnings", C().warnings), R("statechange", C()));
  }
  function K(P) {
    const { details: Y, summary: O } = X(), Q = o.createElement("div");
    Q.setAttribute("role", "status"), Y.append(Q);
    let $, ht = !1;
    const st = async () => {
      if (!Y.open || P.aborted || ht || $) return;
      const yt = $ = new AbortController();
      P.addEventListener("abort", () => yt.abort(), { once: !0, signal: yt.signal }), Q.textContent = l("Loading preview...");
      try {
        const vt = await Ue(s.getAttachments(yt.signal), yt.signal);
        yt.signal.throwIfAborted(), ht = !0, M = vt, Q.remove(), vt.length ? Z(Y, O, vt) : Y.remove(), ot(!1);
      } catch {
        if (yt.signal.aborted) return;
        const vt = l("Some document attachments could not be read.");
        Q.replaceChildren(vt, T(l("Retry"), () => {
          st();
        })), ot(!0);
      } finally {
        $ === yt && ($ = void 0), yt.abort();
      }
    };
    Y.addEventListener("toggle", () => {
      Y.open ? st() : ($?.abort(), $ = void 0);
    }, { signal: P });
  }
  const J = {
    refreshTranslations() {
      s.refreshTranslations?.(), p?.refreshTranslations?.();
    },
    refreshFontLayout() {
      p ? p.refreshFonts?.() : s.refreshFontLayout?.();
    },
    async load(P, Y) {
      N(), h?.abort(), v?.remove(), v = void 0, k = [], M = [];
      const O = new AbortController();
      h = O;
      const Q = O.signal, $ = Y.signal, ht = () => O.abort();
      $?.addEventListener("abort", ht, { once: !0 }), Q.addEventListener("abort", () => $?.removeEventListener("abort", ht), { once: !0 }), $?.aborted && h.abort(), y = Y.descriptor.name, S = !!(Y.descriptor.sensitive || Y.descriptor.password !== void 0);
      const st = async (vt) => Y.zipEntries ?? await Jn(P, { signal: vt }), yt = r === "pptx" || r === "pdf" ? (vt, kt) => {
        if (Q.aborted || !a.contains(kt)) return;
        if (typeof vt != "string") {
          z(vt, !1, kt);
          return;
        }
        if (r !== "pptx") return;
        const I = M.find((U) => U.id === vt), H = async (U) => {
          const gt = U ?? Q, [D] = await _c(await st(gt), c, gt, vt, S);
          if (!D) throw new Error(l("Some document attachments could not be read."));
          return D;
        };
        z(I ?? {
          id: vt,
          name: bo(vt),
          read: async (U) => (await H(U)).read(U),
          readRaw: async (U) => (await H(U)).readRaw(U)
        }, !1, kt);
      } : void 0;
      if (await s.load(P, { ...Y, signal: Q, openAttachment: yt }), Q.throwIfAborted(), s.hasAttachments && s.getAttachments && e.virtual !== !1) {
        Ue(s.hasAttachments(), Q).then((vt) => {
          vt && !Q.aborted && K(Q);
        }).catch(() => {
          Q.aborted || ot(!0);
        });
        return;
      }
      try {
        const vt = await Ue(s.getAttachments ? s.getAttachments() : ["docx", "xlsx", "pptx"].includes(r) ? _c(await st(Q), c, Q, void 0, S) : Promise.resolve([]), Q);
        if (Q.throwIfAborted(), M = vt, !vt.length) return;
        const { details: kt, summary: I } = X();
        Z(kt, I, vt);
      } catch (vt) {
        if (Q.aborted) throw vt;
        ot(!0);
      }
    },
    getState: C,
    on(P, Y) {
      let O = d.get(P);
      return O || d.set(P, O = /* @__PURE__ */ new Set()), O.add(Y), () => O.delete(Y);
    },
    destroy() {
      N(), h?.abort(), M = [], u.splice(0).forEach((P) => P()), d.clear(), s.destroy();
      for (const P of f) URL.revokeObjectURL(P);
      f.clear(), i.remove();
    }
  };
  return new Proxy(s, {
    get(P, Y) {
      if (Y in J) return Reflect.get(J, Y);
      const O = p && Y in p ? p : P, Q = Reflect.get(O, Y);
      return typeof Q == "function" ? Q.bind(O) : Q;
    }
  });
}
const Cc = [208, 207, 17, 224, 161, 177, 26, 225];
class Ua {
  constructor(e, r = {}) {
    this.host = e, this.registry = r.registry ?? Yx({
      drivers: r.drivers ?? Wx(),
      routes: r.routes
    }), this.converter = r.converter, this.previewOptions = {
      containerContext: r.containerContext,
      translate: r.translate,
      requestPassword: r.requestPassword,
      fit: r.fit,
      initialScale: r.initialScale,
      minScale: r.minScale,
      maxScale: r.maxScale,
      virtual: r.virtual,
      fontResolver: r.fontResolver,
      fontLoading: r.fontLoading,
      resourceResolver: r.resourceResolver,
      archiveEngine: r.archiveEngine,
      audio: r.audio,
      motionPhoto: r.motionPhoto,
      previewerFactory: r.previewerFactory ?? ((n, o) => new Ua(n, {
        ...o,
        registry: this.registry,
        converter: this.converter
      }))
    };
  }
  registry;
  converter;
  previewOptions;
  listeners = {
    loading: /* @__PURE__ */ new Set(),
    rendered: /* @__PURE__ */ new Set(),
    error: /* @__PURE__ */ new Set(),
    statechange: /* @__PURE__ */ new Set(),
    warnings: /* @__PURE__ */ new Set()
  };
  activeSession = null;
  activeUnsubscribes = [];
  activeConversionRelease;
  activeConversionWarnings;
  activeAbortController = null;
  requestToken = 0;
  state = $n();
  async preview(e, r = {}) {
    const n = ++this.requestToken, o = this.activeAbortController, i = typeof AbortController < "u" ? new AbortController() : null;
    this.activeAbortController = i;
    try {
      try {
        this.clearSession();
      } finally {
        o?.abort();
      }
      if (n !== this.requestToken) return;
      let a = Ec(e, r);
      if ((!this.previewOptions.containerContext || this.previewOptions.containerContext.depth === 0) && (this.previewOptions.containerContext = Yc()), this.setState({ ...$n(), loading: !0 }), this.emit("loading", this.state), n !== this.requestToken) return;
      let s = 0;
      for (; ; )
        try {
          const c = await Dn(
            this.resolveLoadTarget(a, n, i?.signal),
            i?.signal
          );
          if (n !== this.requestToken || !c)
            return;
          if (c.descriptor !== a && a.password !== void 0) {
            const { password: f, ...h } = a;
            a = h;
          }
          const l = c.driver.loadDriver ? await Dn(c.driver.loadDriver(), i?.signal) : c.driver;
          if (n !== this.requestToken) return;
          const d = c.route.targetFormat, u = ["docx", "xlsx", "pptx", "pdf"].includes(d) ? Vx(
            this.host,
            this.previewOptions,
            d,
            (f) => l.createSession(f, this.previewOptions)
          ) : l.createSession(this.host, this.previewOptions);
          if (n !== this.requestToken) {
            u.destroy();
            return;
          }
          if (this.activeSession = u, this.bindSession(u, n), n !== this.requestToken || (await Dn(u.load(c.descriptor.source, {
            descriptor: c.descriptor,
            route: c.route,
            ...c.zipEntries ? { zipEntries: c.zipEntries } : {},
            signal: i?.signal
          }), i?.signal), n !== this.requestToken))
            return;
          this.setState(this.getState());
          break;
        } catch (c) {
          const l = Qr(c);
          if (n !== this.requestToken || i?.signal.aborted) return;
          if (!l || l === "password_cancelled" || !this.previewOptions.requestPassword) throw c;
          if (this.clearSession(), n !== this.requestToken || (this.setState({ ...$n(), loading: !0 }), this.emit("statechange", this.state), n !== this.requestToken)) return;
          const d = await Dn(Promise.resolve(this.previewOptions.requestPassword({
            name: a.name,
            reason: l,
            attempt: ++s,
            signal: i?.signal
          })), i?.signal);
          if (n !== this.requestToken) return;
          if (d === null) throw new zr("password_cancelled");
          a = { ...a, password: d };
        }
    } catch (a) {
      if (n !== this.requestToken || i?.signal.aborted)
        return;
      const s = a instanceof Error ? a : new Error(String(a)), c = {
        ...this.getState(),
        loading: !1,
        error: s.message
      };
      try {
        this.clearSession();
      } finally {
        i?.abort();
      }
      if (n !== this.requestToken) return;
      this.activeAbortController = null, this.setState(c), this.emit("error", s);
    }
  }
  destroy() {
    const e = ++this.requestToken, r = this.activeAbortController;
    this.activeAbortController = null;
    try {
      this.clearSession();
    } finally {
      r?.abort(), e === this.requestToken && this.setState($n());
    }
  }
  getState() {
    return this.state.error || !this.activeSession ? this.state : this.withConversionWarnings(this.activeSession.getState());
  }
  on(e, r) {
    return this.listeners[e].add(r), () => {
      this.listeners[e].delete(r);
    };
  }
  setScale(e) {
    this.activeSession?.setScale?.(e);
  }
  refreshTranslations() {
    this.activeSession?.refreshTranslations?.();
  }
  refreshFonts() {
    this.activeSession?.refreshFontLayout?.();
  }
  fit(e) {
    this.activeSession?.fit?.(e);
  }
  rotate(e = 90) {
    this.activeSession?.rotate?.(e);
  }
  pan(e, r) {
    this.activeSession?.pan?.(e, r);
  }
  async fullscreen() {
    await this.activeSession?.fullscreen?.();
  }
  goToPage(e) {
    this.activeSession?.goToPage?.(e);
  }
  async find(e) {
    await this.activeSession?.find?.(e);
  }
  findNext(e = !1) {
    this.activeSession?.findNext?.(e);
  }
  setWrap(e) {
    this.activeSession?.setWrap?.(e);
  }
  next() {
    this.activeSession?.next?.();
  }
  prev() {
    this.activeSession?.prev?.();
  }
  setActiveLayers(e) {
    this.activeSession?.setActiveLayers?.(e);
  }
  toggleLayer(e, r) {
    this.activeSession?.toggleLayer?.(e, r);
  }
  selectNode(e) {
    this.activeSession?.selectNode?.(e);
  }
  setNodeVisibility(e, r) {
    this.activeSession?.setNodeVisibility?.(e, r);
  }
  toggleNodeVisibility(e, r) {
    this.activeSession?.toggleNodeVisibility?.(e, r);
  }
  setExplode(e) {
    this.activeSession?.setExplode?.(e);
  }
  setActiveMaterial(e) {
    this.activeSession?.setActiveMaterial?.(e);
  }
  setMeasurementActive(e) {
    this.activeSession?.setMeasurementActive?.(e);
  }
  clearMeasurement() {
    this.activeSession?.clearMeasurement?.();
  }
  setMeasurementSnapMode(e) {
    this.activeSession?.setMeasurementSnapMode?.(e);
  }
  setMeasurementAxisLock(e) {
    this.activeSession?.setMeasurementAxisLock?.(e);
  }
  setSectionActive(e) {
    this.activeSession?.setSectionActive?.(e);
  }
  setSectionMode(e) {
    this.activeSession?.setSectionMode?.(e);
  }
  setSectionAxis(e) {
    this.activeSession?.setSectionAxis?.(e);
  }
  setSectionOffset(e) {
    this.activeSession?.setSectionOffset?.(e);
  }
  setSectionRange(e, r, n) {
    this.activeSession?.setSectionRange?.(e, r, n);
  }
  clearSection() {
    this.activeSession?.clearSection?.();
  }
  setCameraProjection(e) {
    this.activeSession?.setCameraProjection?.(e);
  }
  setCameraViewPreset(e) {
    this.activeSession?.setCameraViewPreset?.(e);
  }
  setDisplayMode(e) {
    this.activeSession?.setDisplayMode?.(e);
  }
  setSnapshotBackground(e) {
    this.activeSession?.setSnapshotBackground?.(e);
  }
  downloadSnapshot(e, r) {
    this.activeSession?.downloadSnapshot?.(e, r);
  }
  async resolveLoadTarget(e, r, n) {
    const o = this.registry.resolve(e);
    if (!o)
      throw new Error(`Unsupported preview format${e1(e)}.`);
    let i = !1, a;
    const { sourceFormat: s } = o.route;
    if (!o.route.conversion?.required && ["docx", "xlsx", "pptx"].includes(s)) {
      const m = e.source, p = typeof m == "string" || m instanceof Blob ? await Ol(m, { signal: n, sensitive: e.sensitive || e.password !== void 0 }, Cc[0]) : await Jn(m, { signal: n });
      if (r !== this.requestToken) return null;
      p instanceof Map ? a = p : (e.source = p, i = Cc.every((g, v) => p[v] === g));
    }
    if (!o.route.conversion?.required && !i) {
      if (!o.driver)
        throw new Error(`No preview driver registered for ${o.route.driverId} (${hi(o.route)}).`);
      return {
        descriptor: e,
        driver: o.driver,
        route: o.route,
        zipEntries: a
      };
    }
    if (!this.converter)
      throw new Error(
        `No converter is configured for ${hi(o.route)}${r1(o.route)}.`
      );
    const c = {
      descriptor: e,
      route: o.route,
      signal: n
    }, l = await this.converter.convert(
      {
        source: e.source,
        sourceFormat: o.route.sourceFormat,
        targetFormat: o.route.targetFormat,
        name: e.name,
        password: e.password
      },
      c
    ), d = l.releaseSensitiveSource;
    if (r !== this.requestToken || n?.aborted)
      return d?.(), null;
    this.activeConversionRelease = d;
    const u = d || e.sensitive || e.password !== void 0 || i, f = Ec(l.source, {
      name: e.name,
      extension: l.format,
      contentType: l.contentType,
      ...u ? { sensitive: !0 } : {}
    }), h = this.registry.resolve(f);
    if (!h?.driver)
      throw new Error(
        `No preview driver registered for converted ${l.format} output (${hi(o.route)}; expected driver ${o.route.driverId}).`
      );
    return l.warnings?.length && (this.activeConversionWarnings = l.warnings, this.emit("warnings", l.warnings)), {
      descriptor: f,
      driver: h.driver,
      route: h.route
    };
  }
  bindSession(e, r) {
    const n = () => r === this.requestToken && e === this.activeSession, o = (i, a) => {
      if (!n()) return;
      const s = e.on(i, (c) => {
        n() && a(c);
      });
      n() ? this.activeUnsubscribes.push(s) : s();
    };
    o("loading", (i) => this.setStateAndEmit("loading", i)), o("rendered", (i) => this.setStateAndEmit("rendered", i)), o("statechange", (i) => this.setStateAndEmit("statechange", i)), o("warnings", (i) => this.emit("warnings", i)), o("error", (i) => {
      Qr(i) || (this.setState({
        ...this.getState(),
        loading: !1,
        error: i.message
      }), this.emit("error", i));
    });
  }
  setStateAndEmit(e, r) {
    const n = this.withConversionWarnings(r);
    this.setState(n), this.emit(e, n);
  }
  withConversionWarnings(e) {
    return this.activeConversionWarnings ? { ...e, warnings: [.../* @__PURE__ */ new Set([...this.activeConversionWarnings, ...e.warnings])] } : e;
  }
  setState(e) {
    this.state = e;
  }
  clearSession() {
    const e = this.activeUnsubscribes, r = this.activeSession, n = this.activeConversionRelease;
    this.activeUnsubscribes = [], this.activeSession = null, this.activeConversionRelease = void 0, this.activeConversionWarnings = void 0;
    try {
      for (const o of e) o();
    } finally {
      try {
        r?.destroy();
      } finally {
        n?.();
      }
    }
  }
  emit(e, r) {
    const n = this.requestToken;
    for (const o of this.listeners[e]) {
      if (n !== this.requestToken) break;
      o(r);
    }
  }
}
function Jx(t, e) {
  return new Ua(t, e);
}
function Zx(t = []) {
  return [...t, ...Po];
}
function Ec(t, e = {}) {
  if (Kx(t)) {
    const n = e.name ?? t.name;
    return {
      ...t,
      ...e,
      name: n,
      extension: e.extension ?? t.extension ?? yn(n),
      contentType: e.contentType ?? t.contentType,
      size: e.size ?? t.size
    };
  }
  const r = e.name ?? Qx(t);
  return {
    source: t,
    ...e,
    name: r,
    extension: e.extension ?? yn(r),
    contentType: e.contentType,
    size: e.size ?? t1(t)
  };
}
function $n() {
  return {
    loading: !1,
    error: null,
    family: "unsupported",
    warnings: [],
    capabilities: {}
  };
}
function Kx(t) {
  return !!(t && typeof t == "object" && "source" in t);
}
function Qx(t) {
  if (typeof t == "string")
    return t;
  if (typeof File < "u" && t instanceof File)
    return t.name;
}
function t1(t) {
  if (t instanceof ArrayBuffer || t instanceof Uint8Array)
    return t.byteLength;
  if (typeof Blob < "u" && t instanceof Blob)
    return t.size;
}
function Dn(t, e) {
  return e ? new Promise((r, n) => {
    const o = () => n(Object.assign(new Error("Preview load aborted."), { name: "AbortError" }));
    t.then(
      (i) => {
        e.removeEventListener("abort", o), r(i);
      },
      (i) => {
        e.removeEventListener("abort", o), n(i);
      }
    ), e.aborted ? o() : e.addEventListener("abort", o, { once: !0 });
  }) : t;
}
function e1(t) {
  const e = t.extension ? `.${t.extension}` : void 0, r = t.contentType, o = [t.name, e, r].filter(Boolean);
  return o.length ? ` for ${o.join(" / ")}` : "";
}
function hi(t) {
  return `${t.sourceFormat} -> ${t.targetFormat}, family ${t.family}, driver ${t.driverId}`;
}
function r1(t) {
  return t.conversion?.reason ? `: ${t.conversion.reason}` : "";
}
const n1 = /* @__PURE__ */ new Map([
  ["regular", { weight: "400", style: "normal" }],
  ["bold", { weight: "700", style: "normal" }],
  ["italic", { weight: "400", style: "italic" }],
  ["boldItalic", { weight: "700", style: "italic" }]
]), o1 = /^http:\/\/(?:schemas\.openxmlformats\.org\/officeDocument\/2006|purl\.oclc\.org\/ooxml\/officeDocument)\/relationships\/font$/;
let i1 = 0;
function a1(t, e, r) {
  const n = /* @__PURE__ */ new Map(), o = /* @__PURE__ */ new Set(), i = t.fontTablePart, a = t.loadResource?.bind(t), s = i?.fonts?.some((l) => l.embedFontRefs?.length) && Gc(e, r), c = [];
  if (i && a && s) {
    const l = new Map(i.rels?.slice().reverse().map((u) => [u.id, u])), d = /* @__PURE__ */ new Set();
    for (const u of i.fonts ?? []) {
      const f = u.name?.trim().toLowerCase();
      if (f)
        for (const h of u.embedFontRefs ?? []) {
          const m = n1.get(h.type ?? ""), p = l.get(h.id);
          if (!m || !h.id || !p || !o1.test(p.type ?? "") || p.targetMode && p.targetMode !== "Internal") continue;
          const g = JSON.stringify([f, h.type]);
          if (d.has(g)) continue;
          d.add(g);
          const v = n.get(f) ?? `filens-docx-embedded-${++i1}`;
          n.set(f, v), c.push({ name: f, alias: v, id: h.id, key: h.key, face: m });
        }
    }
  }
  return {
    aliases: n,
    async load() {
      if (!i || !a || !s) return !1;
      for (const l of c) {
        if (r.aborted) break;
        try {
          let d = await a(i, l.id, "uint8array");
          if (!d || r.aborted || l.key && (d = d.slice(), !s1(d, l.key)))
            continue;
          await s(l.alias, d, l.face) && o.add(l.name);
        } catch {
        }
      }
      return o.size > 0;
    },
    diagnostics(l) {
      return o.size ? l.map((d) => o.has(d.fontFamily?.toLowerCase() ?? "") ? { ...d, status: "available", source: "embedded" } : d) : l;
    }
  };
}
function s1(t, e) {
  const r = e.startsWith("{") && e.endsWith("}") ? e.slice(1, -1) : e;
  if (t.length < 32 || !/^[\da-f]{8}-(?:[\da-f]{4}-){3}[\da-f]{12}$/i.test(r)) return !1;
  const n = r.replace(/-/g, "");
  for (let o = 0; o < 16; o++) {
    const i = parseInt(n.slice(30 - o * 2, 32 - o * 2), 16);
    t[o] ^= i, t[o + 16] ^= i;
  }
  return !0;
}
function pi(t, e) {
  return e.size ? t.replace(
    /(^|,)((?:[^,'"(]|\([^)]*\)|"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*')+)(?=,|$)/g,
    (r, n, o) => {
      const [i] = xr(o), a = i && e.get(i.toLowerCase());
      if (!a) return r;
      const s = o.trimStart();
      return `${n}${o.slice(0, o.length - s.length)}${a}, ${s}`;
    }
  ) : t;
}
const Br = /* @__PURE__ */ new WeakMap(), Tc = /* @__PURE__ */ new WeakMap();
async function c1(t, e) {
  const r = /* @__PURE__ */ new Map(), n = t.fontTablePart;
  if (!n?.path || !n._package?.load) return r;
  try {
    const o = await n._package.load(n.path), i = e.defaultView?.DOMParser;
    if (!o || !i) return r;
    const a = new i().parseFromString(o, "application/xml");
    if (a.getElementsByTagName("parsererror").length) return r;
    const s = (c, l) => [...c.attributes].find((d) => d.localName === l)?.value;
    for (const c of [...a.getElementsByTagNameNS("*", "font")]) {
      const l = s(c, "name");
      if (!l) continue;
      const d = (u) => {
        const f = [...c.children].find((h) => h.localName === u);
        return f ? s(f, "val") : void 0;
      };
      r.set(l.toLowerCase(), {
        ...mi(d("family")),
        ...Dc(d("panose1")),
        ...mi(void 0, d("pitch"))
      });
    }
  } catch {
  }
  return r;
}
function Lc(t, e, r = /* @__PURE__ */ new Map(), n, o = /* @__PURE__ */ new Map()) {
  const i = Tc.get(t), a = /* @__PURE__ */ new Map();
  for (const x of t.fontTablePart?.fonts ?? [])
    x.name && a.set(x.name.toLowerCase(), {
      fontFamily: x.name,
      traits: { ...mi(x.family, x.pitch), ...r.get(x.name.toLowerCase()) },
      embedded: x.embedFontRefs?.length ? !0 : void 0
    });
  const s = [], c = /* @__PURE__ */ new WeakSet(), l = (x) => {
    if (!x || typeof x != "object" || c.has(x)) return;
    if (c.add(x), Array.isArray(x)) {
      x.forEach(l);
      return;
    }
    const y = x;
    if (y.type === "symbol" && typeof y.font == "string" && o.size) {
      const S = Br.get(y) ?? y.font;
      Br.set(y, S), y.font = pi(S, o);
    }
    if (typeof y["font-family"] == "string") {
      const S = Br.get(y) ?? i?.get(y["font-family"]) ?? y["font-family"];
      Br.set(y, S), s.push({ values: y, stack: S });
      for (const F of xr(S))
        a.has(F.toLowerCase()) || a.set(F.toLowerCase(), { fontFamily: F });
    }
    for (const [S, F] of Object.entries(y))
      S !== "parent" && !S.startsWith("_") && l(F);
  };
  l(t.documentPart?.body), l(t.stylesPart?.styles);
  for (const x of t.parts ?? [])
    for (const y of ["body", "rootElement", "styles", "domNumberings", "notes", "comments"]) l(x[y]);
  const d = t.themePart?.theme?.fontScheme;
  for (const x of [d?.majorFont, d?.minorFont]) {
    if (!x?.latinTypeface || !o.size) continue;
    const y = Br.get(x) ?? x.latinTypeface;
    Br.set(x, y), x.latinTypeface = pi(y, o);
  }
  const u = new Set(s.filter(({ stack: x }) => !/[()]/.test(x) && !xr(x).some((y) => a.get(y.toLowerCase())?.embedded))), f = new Set([...u].flatMap(({ stack: x }) => xr(x).map((y) => y.toLowerCase()))), h = new Map(n?.references.map((x) => [x.fontFamily?.toLowerCase(), x]));
  for (const [x, y] of a) {
    const S = h.get(x);
    S && f.has(x) && a.set(x, { ...y, ...S });
  }
  const m = [...a.values()].filter((x) => f.has(x.fontFamily.toLowerCase())), p = [
    ...(n ? qc({ ...n, references: m }, e) : br(m, e, { substitute: !0 })).fonts,
    ...br([...a.values()].filter((x) => !f.has(x.fontFamily.toLowerCase())), e).fonts
  ], g = new Map(p.map((x) => [x.fontFamily?.toLowerCase(), x.resolvedFontFamily])), v = /* @__PURE__ */ new Map();
  for (const x of s) {
    const { values: y, stack: S } = x;
    let F = S;
    if (u.has(x)) {
      const k = xr(S).map((M) => g.get(M.toLowerCase())).filter((M) => !!M);
      F = nf(S, (M) => a.get(M.toLowerCase())?.traits, k);
    } else
      F = pi(S, o);
    y["font-family"] !== F && (y["font-family"] = F), F !== S && v.set(F, S);
  }
  return Tc.set(t, v), {
    fonts: p,
    references: [...a.values()],
    loadingReferences: m,
    warnings: [.../* @__PURE__ */ new Set([...Ji(p), ...n?.warnings ?? []])]
  };
}
const l1 = /* @__PURE__ */ new Set(["cjk-sc", "cjk-tc", "japanese", "korean", "emoji"]);
function d1(t, e, r) {
  const n = t?.ownerDocument, o = n?.defaultView;
  if (!t?.isConnected || !o || !n) return e;
  const i = /* @__PURE__ */ new Map();
  for (const { fontFamily: f, traits: h } of e)
    f && l1.has(ar(f, h).script ?? "") && i.set(f.toLowerCase(), { text: "", strings: /* @__PURE__ */ new Set(), complete: !0 });
  if (!i.size) return e;
  const a = /* @__PURE__ */ new Map(), s = (f) => {
    let h = a.get(f);
    return h || (h = xr(f).flatMap((m) => i.get(m.toLowerCase()) ?? []), a.set(f, h)), h;
  }, c = n.createTreeWalker(t, o.NodeFilter.SHOW_ELEMENT | o.NodeFilter.SHOW_TEXT);
  let l = null, d, u = 0;
  for (let f = c.nextNode(); f; f = c.nextNode()) {
    if (++u > 8192) return e;
    if (f.nodeType === o.Node.ELEMENT_NODE) {
      const g = f;
      if (g.localName === "p" && [...g.classList].some((v) => v.startsWith(`${r}-num-`)))
        for (const v of [void 0, "::before"])
          for (const x of s(o.getComputedStyle(g, v).fontFamily)) x.complete = !1;
      else if (g.localName === "li")
        for (const v of s(o.getComputedStyle(g).fontFamily)) v.complete = !1;
      continue;
    }
    const h = f.nodeValue;
    if (!h?.trim() || !f.parentElement || f.parentElement.localName === "style" || (l !== f.parentElement && (l = f.parentElement, d = o.getComputedStyle(l)), !d)) continue;
    const m = d.fontWeight === "bold" ? 700 : Number(d.fontWeight === "normal" ? 400 : d.fontWeight || 400), p = ["", "normal"].includes(d.fontStyle) && ["", "none"].includes(d.textTransform) && ["", "normal"].includes(d.fontVariant);
    for (const g of s(d.fontFamily))
      if (g.complete) {
        if (!p || m !== 400 && m !== 700 || g.weight !== void 0 && g.weight !== m) {
          g.complete = !1;
          continue;
        }
        if (g.weight = m, !g.strings.has(h)) {
          if (g.text.length + h.length > 4096) {
            g.complete = !1;
            continue;
          }
          g.strings.add(h), g.text += h;
        }
      }
  }
  return e.map((f) => {
    const h = i.get(f.fontFamily?.toLowerCase() ?? "");
    return h?.complete && h.text ? { ...f, traits: { ...f.traits, weight: h.weight }, text: h.text, textComplete: !0 } : f;
  });
}
const Xa = /* @__PURE__ */ new Set(["run", "hyperlink", "smartTag", "inserted"]), u1 = ["default", "first", "even"];
function Io(t, e) {
  return t.some((r) => e(r) || r.children && Io(r.children, e));
}
function f1(t) {
  const e = t.settingsPart?.settings, r = (e?.compatibilityMode ?? 0) < 15, n = /* @__PURE__ */ new Map();
  let o, i = !0;
  for (const l of t.stylesPart?.styles ?? []) {
    if (!l.id) {
      i = l.paragraphProps?.widowControl ?? i;
      continue;
    }
    l.target === "p" && (n.set(l.id, {
      basedOn: l.basedOn,
      paragraphProps: { ...l.paragraphProps }
    }), l.isDefault && (o = l.id));
  }
  const a = {
    pageBreakBefore: /* @__PURE__ */ new Map(),
    keepNext: /* @__PURE__ */ new Map(),
    keepLines: /* @__PURE__ */ new Map(),
    widowControl: /* @__PURE__ */ new Map()
  }, s = (l, d) => {
    const u = d === "widowControl" && i;
    if (!l) return u;
    const f = a[d], h = f.get(l);
    if (h !== void 0) return h;
    const m = /* @__PURE__ */ new Set();
    let p = l, g = u;
    for (; p && !m.has(p); ) {
      m.add(p);
      const v = n.get(p), x = f.get(p) ?? v?.paragraphProps?.[d];
      if (x !== void 0) {
        g = x;
        break;
      }
      p = v?.basedOn;
    }
    for (const v of m) f.set(v, g);
    return g;
  };
  return {
    paginate: (l = [], d = {}, u, f, h) => {
      let m = { elements: [] };
      const p = [m], g = (x, y) => {
        m.breakAfter = x, m.sectProps = y, m = { elements: [] }, p.push(m);
      }, v = (x) => {
        m.elements.length || x === "column" ? g(x) : p.length > 1 && (p[p.length - 2].breakAfter ??= x);
      };
      for (const x of l) {
        const y = f?.before.get(x);
        y && v(y);
        const S = x.type === "table" ? g1(x.children ?? [], f?.before) : void 0;
        if (S) {
          for (const { children: M, breakAfter: C } of S) {
            if (M.length) {
              const R = f?.tables.get(M.find((T) => !T.filensRepeatedHeader) ?? x) ?? f?.tables.get(x), N = { ...x, children: M };
              R && (N.columns = R.columns.map((T) => ({ width: `${T}px` })), N.cssStyle = { ...N.cssStyle, width: `${R.width}px`, "table-layout": "fixed" }), u(N), m.elements.push(N);
            }
            C && v(C);
          }
          continue;
        }
        if (x.type !== "paragraph") {
          m.elements.push(x);
          continue;
        }
        (x.pageBreakBefore ?? s(x.styleName ?? o, "pageBreakBefore")) && (m.elements.length ? g("page") : p.length > 1 && (p[p.length - 2].breakAfter = "page"));
        const F = f?.lines.get(x), k = F ? Wa(x1(x.children ?? [], F)) : Du(x);
        if (!k) {
          m.elements.push(x), x.sectionProps && g(void 0, x.sectionProps);
          continue;
        }
        for (const [M, { children: C, breakAfter: R }] of k.entries()) {
          if (C.length || R === "page" && !m.elements.length) {
            const N = { ...x, children: C };
            F && (N.filensParagraph = x, N.filensOffset = F.cuts[M - 1] ?? 0, N.cssStyle = { ...N.cssStyle }, M && (N.className = [x.className, "docxv-continuation"].filter(Boolean).join(" "), N.cssStyle["margin-top"] = "0px", N.cssStyle["text-indent"] = "0px"), R && (N.cssStyle["margin-bottom"] = "0px")), u(N), m.elements.push(N);
          }
          R && v(R);
        }
        x.sectionProps && (m.elements.length ? g(void 0, x.sectionProps) : (p[p.length - 2] ?? m).sectProps = x.sectionProps);
      }
      return h1(
        p,
        d,
        r,
        e?.evenAndOddHeaders,
        e?.noColumnBalance,
        e?.endnoteProps?.position === "sectEnd",
        h
      );
    },
    keepWithNext: (l) => l.type === "paragraph" && (l.keepNext ?? s(l.styleName ?? o, "keepNext")),
    keepLines: (l) => l.keepLines ?? s(l.styleName ?? o, "keepLines"),
    widowControl: (l) => l.widowControl ?? s(l.styleName ?? o, "widowControl")
  };
}
function h1(t, e, r, n = !1, o = !1, i = !1, a) {
  let s = e;
  for (let p = t.length - 1; p >= 0; p--) {
    const g = t[p].sectProps;
    g && (s = g.type === "continuous" || g.type === "nextColumn" ? {
      ...g,
      pageSize: g.pageSize ?? s.pageSize,
      pageMargins: g.pageMargins ?? s.pageMargins
    } : g), t[p].sectProps = s;
  }
  const c = [];
  let l, d = {}, u, f = 0, h = 0, m = !1;
  for (const [p, g] of t.entries()) {
    const v = g.sectProps, x = v !== l, y = d;
    x && (h++, m = !1, d = {
      ...v,
      headerRefs: Nc(v.headerRefs, y.headerRefs),
      footerRefs: Nc(v.footerRefs, y.footerRefs)
    });
    const S = c.at(-1)?.sections.at(-1), F = x && d.type === "nextColumn", k = u === "lastRenderedPageBreak" && !x && kr(d) > 1, M = u === "column" || u === "columnOverflow" || k, C = M || F, R = u && !M, N = !x || (d.type === "continuous" || F && r) && p1(y, d), T = x && S?.endnotes && (C || a?.has(S.endnotes.section)), q = C && !R && !T && S && N && (S.columnParts?.length ?? 1) < kr(d), z = x && (d.type !== "continuous" || $u(y, d));
    if (q)
      (S.columnParts ??= [S.elements]).push(g.elements), (u === "column" || k || F) && (S.authoredColumns = !0);
    else if (!c.length || R || z || C || T) {
      const X = d.type === "evenPage" ? 0 : d.type === "oddPage" ? 1 : void 0;
      c.length && x && X !== void 0 && (c.length + 1) % 2 !== X && (c.push({ sections: [], props: c[c.length - 1].props, headerFooterType: null }), f++), f = jo(f, d, x);
      const Z = Iu(f, d, x, n);
      c.push({ sections: [], props: d, headerFooterType: Z, number: f });
    }
    if (!q) {
      const X = g.elements, Z = k || u === "columnOverflow" && kr(d) > 1 ? [X] : void 0;
      c[c.length - 1].sections.push({
        elements: X,
        sectProps: d,
        startsSection: x,
        columnParts: Z,
        authoredColumns: k || u === "column" || g.breakAfter === "column" || F,
        balanceColumns: !o && !g.breakAfter
      });
    }
    i && (m ||= Io(g.elements, (X) => X.type === "endnoteReference"), m && t[p + 1]?.sectProps !== v && (c.at(-1).sections.at(-1).endnotes = { section: h, props: d })), l = v, u = g.breakAfter;
  }
  return c;
}
function jo(t, e, r) {
  const n = r ? e.pageNumber?.start : void 0;
  return typeof n == "number" && Number.isSafeInteger(n) ? n : t + 1;
}
function Iu(t, e, r, n) {
  return r && e.titlePage ? "first" : n && t % 2 === 0 ? "even" : "default";
}
function kr(t) {
  const e = t.columns, r = e?.equalWidth === !1 ? e.columns?.length || e.numberOfColumns : e?.numberOfColumns;
  return r && Number.isSafeInteger(r) && r > 0 ? r : 1;
}
function ju(t, e) {
  const r = (e.footnoteColumns ?? 0) > 0 ? e.footnoteColumns : kr(e);
  t.style.columnCount = r > 1 ? String(r) : "", t.style.columnGap = r > 1 ? e.columns?.space || "36pt" : "", t.dir = r > 1 && e.bidi ? "rtl" : "";
}
function p1(t, e) {
  return !$u(t, e) && t.pageMargins?.left === e.pageMargins?.left && t.pageMargins?.right === e.pageMargins?.right && JSON.stringify(t.columns) === JSON.stringify(e.columns);
}
function m1(t, { elements: e, sectProps: r, columnParts: n }, o, i = !1) {
  r.bidi && (t.dir = "rtl");
  const a = kr(r), s = r.columns, c = s?.space || "36pt";
  if (!n && i && a > 1 && r.pageSize?.height && e.every((u) => u.type === "paragraph" || u.type === "table") && (n = [e]), !n) {
    a > 1 && s?.equalWidth !== !1 && (t.style.columnGap = c), o(e, t);
    return;
  }
  const l = "minmax(0, 1fr)", d = s?.equalWidth === !1 && s.columns?.length === a ? s.columns.map(({ width: u, space: f }, h) => h === a - 1 ? u || l : `${u || l} ${f || c}`).join(" ") : `repeat(${a - 1}, ${l} ${c}) ${l}`;
  t.style.display = "grid", t.style.columnCount = "auto", t.style.columnGap = "0", t.style.gridTemplateColumns = d;
  for (const [u, f] of n.entries()) {
    const h = t.ownerDocument.createElement("div");
    if (h.style.gridColumn = String(u * 2 + 1), h.style.gridRow = "1", h.style.minWidth = "0", o(f, h), t.append(h), s?.separator && u + 1 < n.length) {
      const m = t.ownerDocument.createElement("div");
      m.className = "docxv-column-separator", m.setAttribute("aria-hidden", "true"), m.style.gridColumn = String(u * 2 + 2), m.style.gridRow = "1", t.append(m);
    }
  }
}
function Nc(t = [], e = []) {
  return t.length ? u1.flatMap((r) => t.find((n) => n.type === r) ?? e.find((n) => n.type === r) ?? []) : e;
}
function $u(t, e) {
  return t.pageSize?.width !== e.pageSize?.width || t.pageSize?.height !== e.pageSize?.height || (t.pageSize?.orientation ?? "portrait") !== (e.pageSize?.orientation ?? "portrait");
}
function g1(t, e) {
  const r = [], n = t.findIndex((i) => !i.isHeader);
  let o;
  for (const [i, a] of t.entries()) {
    const s = e?.get(a);
    if (s) {
      r.push({ children: o ?? t.slice(0, i), breakAfter: s }), o = [a];
      continue;
    }
    const c = a.children ?? [], l = c.find((f) => !Rc(f)), d = l && !c.some((f) => f.verticalMerge === "continue") ? y1(l.children ?? []) : void 0;
    if (!l || !d) {
      o?.push(a);
      continue;
    }
    const u = i >= n && c.every((f) => !f.verticalMerge && (f === l || Rc(f)));
    if (!u && d[0].children.length) {
      o?.push(a);
      continue;
    }
    if (o ??= t.slice(0, i), u)
      for (const f of d) {
        if (f.children.length) {
          const h = c.map((m) => m === l ? { ...l, children: f.children } : m);
          o.push({ ...a, children: h });
        }
        f.breakAfter && (r.push({ children: o, breakAfter: f.breakAfter }), o = []);
      }
    else
      r.push({ children: o, breakAfter: "lastRenderedPageBreak" }), o = [a];
  }
  if (o) {
    if (o.length && r.push({ children: o }), n > 0) {
      let i = n;
      const a = t.slice(0, n).map((s) => ({ ...s, filensRepeatedHeader: !0 }));
      for (const s of r)
        s.children.length && (i === 0 ? s.children = [...a, ...s.children] : i = Math.max(0, i - s.children.length));
    }
    return r;
  }
}
function Rc(t) {
  return t.children?.every((e) => e.type === "paragraph" && !e.children?.length) ?? !0;
}
function y1(t) {
  let e, r;
  for (const [n, o] of t.entries()) {
    const i = o.type === "paragraph" ? Du(o, !0) : void 0;
    if (!i) {
      r?.push(o);
      continue;
    }
    e ??= [], r ??= t.slice(0, n);
    for (const a of i)
      a.children.length && r.push({ ...o, children: a.children }), a.breakAfter && (e.push({ children: r, breakAfter: a.breakAfter }), r = []);
  }
  return r?.length && e.push({ children: r }), e;
}
function Du(t, e = !1) {
  const r = Wa(t.children ?? [], e), [n, o] = r ?? [];
  return o && n.breakAfter === "lastRenderedPageBreak" && n.children.length && n.children.every((i) => i.type === "bookmarkStart" || i.type === "bookmarkEnd") && (o.children = [...n.children, ...o.children], n.children = []), r;
}
function Ou(t) {
  let e = "";
  for (const r of t)
    if (r.type === "text") e += r.text ?? "";
    else if (Wi(r)) e += "￼";
    else if (r.break === "textWrapping") e += `
`;
    else if (Xa.has(r.type)) {
      const n = Ou(r.children ?? []);
      if (n === void 0) return;
      e += n;
    } else if (r.type !== "bookmarkStart" && r.type !== "bookmarkEnd") return;
  return e;
}
function Wi(t) {
  return t.type === "footnoteReference" || t.type === "endnoteReference";
}
function x1(t, { cuts: e, breakAfter: r }) {
  let n = 0, o = 0;
  const i = (a) => a.flatMap((s) => {
    if (Xa.has(s.type) && s.children) return [{ ...s, children: i(s.children) }];
    const c = s.type === "text" ? s.text?.length ?? 0 : Number(s.break === "textWrapping" || Wi(s)), l = n;
    if (n += c, !(e[o] <= n)) return [s];
    const d = [];
    let u = 0;
    for (; e[o] <= n; ) {
      const f = e[o++] - l;
      s.type === "text" ? d.push({ ...s, text: s.text.slice(u, f) }) : Wi(s) && d.push(s), d.push({ type: "break", break: r }), u = f;
    }
    return u < c && d.push({ ...s, text: s.text.slice(u) }), d;
  });
  return i(t);
}
function Wa(t, e = !1) {
  let r, n;
  for (const [o, i] of t.entries()) {
    const a = i.type === "break" && (i.break === "lastRenderedPageBreak" || !e && (i.break === "page" || i.break === "column" || i.break === "columnOverflow")) ? i.break : void 0, s = Xa.has(i.type) && i.children ? Wa(i.children, e) : void 0;
    if (!a && !s) {
      n?.push(i);
      continue;
    }
    if (r ??= [], n ??= t.slice(0, o), a)
      r.push({ children: n, breakAfter: a }), n = [];
    else for (const c of s)
      c.children.length && n.push({ ...i, children: c.children }), c.breakAfter && (r.push({ children: n, breakAfter: c.breakAfter }), n = []);
  }
  return n?.length && r.push({ children: n }), r;
}
function _r(t) {
  const e = t.ownerDocument, r = e.createTreeWalker(t, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT), n = [], o = [];
  let i = "";
  for (let h = r.nextNode(); h; h = r.nextNode()) {
    const m = h.nodeName === "SUP" ? h.dataset : void 0, p = m?.docxFootnote, g = h.parentElement, v = h.nodeType === Node.TEXT_NODE ? g?.nodeName === "SUP" && (g.hasAttribute("data-docx-footnote") || g.hasAttribute("data-docx-endnote")) ? "" : h.nodeValue : h.nodeName === "BR" ? `
` : p !== void 0 || m?.docxEndnote !== void 0 ? "￼" : "";
    v && (n.push({ node: h, start: i.length, end: i.length + v.length }), i += v, p !== void 0 && o.push({ id: p, end: i.length }));
  }
  if (!i.length) return;
  const a = e.createRange(), s = (h) => {
    let m = 0, p = n.length - 1;
    for (; m < p; ) {
      const g = m + p >>> 1;
      n[g].end < h ? m = g + 1 : p = g;
    }
    return n[m];
  }, c = (h, m = 0) => {
    let p = m, g = Math.min(m + 64, i.length);
    for (; g < i.length && h(g); )
      p = g, g = Math.min(m + 2 * (g - m), i.length);
    for (; p < g; ) {
      const v = p + g + 1 >>> 1;
      h(v) ? p = v : g = v - 1;
    }
    return p;
  }, l = (h, m = 0, p) => {
    if (m) {
      const g = s(m);
      g.node.nodeType === Node.TEXT_NODE ? a.setStart(g.node, m - g.start) : a.setStartAfter(g.node);
    } else a.setStart(t, 0);
    return c((g) => {
      const v = s(g);
      return v.node.nodeType === Node.TEXT_NODE ? a.setEnd(v.node, g - v.start) : a.setEndAfter(v.node), a.getBoundingClientRect().bottom + (p?.(g) ?? 0) <= h + 0.5;
    }, m);
  }, d = (h) => {
    h = Math.min(h, i.length - 1);
    const m = s(h + 1);
    return m.node.nodeType === Node.TEXT_NODE ? (a.setStart(m.node, h - m.start), a.setEnd(m.node, h + 1 - m.start)) : a.selectNode(m.node), a.getBoundingClientRect();
  }, u = (h) => {
    a.setStart(t, 0);
    const m = s(h);
    m.node.nodeType === Node.TEXT_NODE ? a.setEnd(m.node, h - m.start) : a.setEndAfter(m.node);
  };
  a.selectNodeContents(t);
  let f;
  return {
    text: i,
    fit: l,
    fittingOffset: c,
    box: d,
    footnotes: o,
    bounds: a.getBoundingClientRect(),
    grapheme(h) {
      return f ??= typeof Intl.Segmenter == "function" ? new Intl.Segmenter().segment(i) : void 0, f?.containing(h)?.index ?? (/[\uDC00-\uDFFF]/.test(i[h]) ? h - 1 : h);
    },
    discardPrefix(h) {
      u(h), a.deleteContents();
    },
    takePrefix(h, m = !1) {
      u(h);
      const p = a.extractContents();
      if (m) {
        const g = s(h).node;
        g.nodeName === "BR" && g.parentNode?.removeChild(g);
      }
      return p;
    },
    isBreak: (h) => h < i.length && s(h + 1).node.nodeName === "BR"
  };
}
function qa(t, e, r, n, o, i, a, s, c) {
  const l = _r(t);
  if (!l || e && !c?.offset && Ou(e.children ?? []) !== l.text) return;
  const d = c?.notes, u = t.getBoundingClientRect(), f = Math.max(0, u.bottom - l.bounds.bottom), h = l.box(0), m = l.text.length, p = d && ((k) => {
    const M = [];
    for (const C of l.footnotes) {
      if (C.end > k) break;
      M.push(C.id);
    }
    return d(M);
  }), g = (k, M, C) => {
    const R = l.fit(k, M, C);
    return R + Number(l.isBreak(R));
  }, v = (k, M) => {
    const C = Math.max(M, k - (l.isBreak(k - 1) ? 2 : 1));
    return g(l.box(C).top - 1, M);
  };
  let x = !1, y = 0, S;
  const F = [];
  for (; n > o + 0.5; ) {
    let k = g(o - f, y, p);
    if (k >= m) break;
    if (p && k > y && !l.isBreak(k - 1) && l.box(k - 1).bottom > l.box(k).top + 0.5 && (k = v(k + 1, y)), s && k > y) {
      const R = v(k, y), N = k >= (S ??= v(m, y));
      N && R > y && v(R, y) > y ? k = R : (R <= y || N) && a && !x && !F.length && (k = y);
    }
    if (k = l.grapheme(k), c) {
      if (!k) return;
      const R = c.extract ? l.takePrefix(k) : l.discardPrefix(k);
      return { cuts: [c.offset + k], before: x, limit: o, prefix: R };
    }
    if (k <= y) {
      if (!a || x || F.length) return;
      x = !0, o = r + i;
      continue;
    }
    const M = l.box(k), C = u.top + M.top - h.top + i;
    if (C <= o + 0.5) return;
    F.push(k), y = k, o = C;
  }
  return F.length ? { cuts: F, before: x, limit: o } : void 0;
}
const un = (t) => Array.from(t.querySelectorAll("sup[data-docx-footnote]"), (e) => e.dataset.docxFootnote);
function wo() {
  return {
    before: /* @__PURE__ */ new Map(),
    tables: /* @__PURE__ */ new Map(),
    lines: /* @__PURE__ */ new Map(),
    longFootnotes: /* @__PURE__ */ new Set()
  };
}
function zu(t, e) {
  for (const [r, n] of e.before) t.before.set(r, n);
  for (const [r, n] of e.tables) t.tables.set(r, n);
  for (const [r, n] of e.lines) {
    const o = t.lines.get(r);
    o ? o.cuts.push(...n.cuts) : t.lines.set(r, n);
  }
}
function Hu(t, e, r) {
  let n = 0, o = t, i = t, a, s;
  for (; ; ) {
    const c = r(i);
    a ??= c;
    const l = t - e(c.noteIds);
    if (Math.max(i, c.required) <= l + 0.5 || i === t && !c.noteIds.length) {
      if (s = c, !c.following || l <= i + 0.5 && c.noteIds.join(",") === a.noteIds.join(",")) break;
      n = i;
    } else o = i;
    if (o - n <= 0.5) break;
    i = l > n && l < o - 0.5 ? l : (n + o) / 2;
  }
  return s ?? a;
}
function v1(t, e, r) {
  const n = (o, i, a, s, c) => {
    i.length && i.every((l) => l.type === "paragraph" || l.type === "table") && t.set(o, { elements: i, columns: a, firstColumn: s, balance: c, section: r });
  };
  if (r.columnParts) {
    const o = e.querySelectorAll(":scope > div:not([aria-hidden])");
    r.columnParts.forEach((i, a) => n(o[a], i, 0));
  } else e.style.display === "grid" ? n(e, r.elements, kr(r.sectProps), e.firstElementChild, r.balanceColumns) : r.sectProps.columns?.equalWidth !== !1 && n(e, r.elements, kr(r.sectProps));
}
function xn(t, e) {
  if (t.children.length !== e.length) return [];
  const r = e.map((n, o) => ({ source: n, node: t.children[o] }));
  return r.every(({ source: n, node: o }) => o.localName === (n.type === "table" ? "table" : "p")) ? r : [];
}
function b1(t) {
  const e = t.querySelector(":scope > footer");
  if (!e) return 0;
  const r = getComputedStyle(e);
  return Math.max(0, e.getBoundingClientRect().height + parseFloat(r.marginTop) + parseFloat(r.marginBottom));
}
function Ga(t, e) {
  const r = getComputedStyle(t);
  return parseFloat(r.minHeight) + t.getBoundingClientRect().top - e.getBoundingClientRect().top - parseFloat(r.paddingBottom) - b1(t);
}
function So(t, e) {
  return e ? getComputedStyle(t).gridTemplateColumns.split(/\s+/).filter((r, n) => n % 2 === 0) : [""];
}
function w1(t, e, r, n, o, i) {
  const a = t.querySelectorAll(":scope > article, :scope > ol[data-docx-endnotes]"), s = Ga(t, a[0]);
  let c = 0;
  if (!(s > 0)) return { extraPages: c, number: i };
  const l = t.querySelector(":scope > ol[data-docx-footnotes]");
  if (l || o.templates) return F1(t, a, l, s, e, r, n, o, i);
  let d = 0;
  for (const u of a) {
    if (u.localName === "ol") {
      const x = Me(u);
      d += x.bottom - x.top;
      continue;
    }
    const f = e.get(u), h = u.getBoundingClientRect();
    if (!f || !f.balance && d + h.height <= s + 0.5) {
      d += h.height;
      continue;
    }
    const m = f.firstColumn ?? u, p = xn(m, f.elements), g = So(u, f.firstColumn);
    if (!p.length || g.length !== f.columns) {
      d += h.height;
      continue;
    }
    const v = Ya(
      m,
      p,
      g,
      m.getBoundingClientRect().top,
      s,
      r,
      n,
      f.balance,
      void 0,
      d
    );
    v && (d = v.used, c += v.extraPages, v.startedNextPage && (i = jo(i, f.section.sectProps, f.section.startsSection) - 1), i += v.extraPages);
  }
  return { extraPages: c, number: i };
}
function S1(t, e) {
  const r = t.style.cssText, n = t.querySelector(":scope > header"), o = t.querySelector(":scope > footer"), i = e.querySelector(":scope > header")?.cloneNode(!0), a = e.querySelector(":scope > footer")?.cloneNode(!0);
  for (const s of ["paddingTop", "paddingRight", "paddingBottom", "paddingLeft"])
    t.style[s] = e.style[s];
  return n?.remove(), o?.remove(), i && t.prepend(i), a && t.append(a), () => {
    t.style.cssText = r, i && t.removeChild(i), a && t.removeChild(a), n && t.prepend(n), o && t.append(o);
  };
}
function F1(t, e, r, n, o, i, a, s, c) {
  const l = Array.from(e, (F) => {
    const k = o.get(F);
    if (!k) return;
    const M = k.firstColumn ?? F, C = xn(M, k.elements), R = So(F, k.firstColumn);
    if (C.length && R.length === k.columns)
      return { article: F, node: M, entries: C, widths: R, area: k, width: F.getBoundingClientRect().width, layouts: /* @__PURE__ */ new Map() };
  });
  let d = 0;
  if (!l.some(Boolean) || l.some((F, k) => !F && e[k].childElementCount && e[k].localName === "article"))
    return { extraPages: d, number: c };
  const u = () => Array.from(e, (F) => {
    if (F.localName !== "ol") return 0;
    const { top: k, bottom: M } = Me(F);
    return M - k;
  }), f = r?.style.cssText, h = r?.dir, m = /* @__PURE__ */ new Map(), p = (F) => {
    if (!r) return;
    F && ju(r, F);
    const k = [r.getBoundingClientRect().width, n, r.style.columnCount, r.style.columnGap, r.dir].join(",");
    let M = m.get(k);
    return M || (M = Uu(r, t, n, a.longFootnotes, !0), m.set(k, M)), r.style.cssText = f, r.dir = h, M;
  };
  let v = { block: l.findIndex(Boolean), start: { index: 0 } }, x = u(), y, S;
  try {
    for (; v; ) {
      const F = v, k = l[F.block].area.section, M = k.startsSection && !F.start.index && !F.start.offset && !F.start.row;
      if (d && (c = jo(c, k.sectProps, M)), s.templates && (d || s.evenAndOdd && c % 2 !== s.number % 2)) {
        const q = d ? k : s.first, z = Iu(c, q.sectProps, d ? M : q.startsSection, s.evenAndOdd), X = s.templates.get(q.sectProps)?.[z];
        X && X !== y && (S?.(), S = S1(t, X), y = X, n = Math.max(0, Ga(t, e[0])), x = u());
      }
      const C = p(d ? k.sectProps : void 0), R = /* @__PURE__ */ new Set(), N = (q) => {
        const z = wo(), X = [];
        let Z = 0, ot = 0, K;
        for (let J = F.block; J < l.length; J++) {
          const P = l[J];
          if (!P) {
            Z += x[J];
            continue;
          }
          if (s.templates && !R.has(P.article)) {
            R.add(P.article);
            const Q = P.article.getBoundingClientRect().width;
            Q !== P.width && (P.width = Q, P.widths = So(P.article, P.area.firstColumn), P.layouts.clear());
          }
          const Y = J === F.block ? F : { block: J, start: { index: 0 } }, O = Ya(
            P.node,
            P.entries,
            P.widths,
            P.node.getBoundingClientRect().top,
            q,
            i,
            z,
            P.area.balance,
            C,
            Z,
            { ...Y, layouts: P.layouts }
          );
          if (!O) {
            z.before.set(P.entries[0].source, "page"), K = Y;
            break;
          }
          if (X.push(...O.noteIds), ot = Math.max(ot, Z + O.required), O.following) {
            K = { block: J, start: O.following, remainder: O.remainder };
            break;
          }
          Z = O.used;
        }
        return { part: z, noteIds: X, required: ot, following: K };
      }, T = C ? Hu(n, C.reserve, N) : N(n);
      zu(a, T.part), v = T.following, v && d++;
      for (let q = F.block; q <= (v?.block ?? l.length - 1); q++) {
        const z = l[q];
        if (!z) continue;
        const X = v?.block === q && v.start.row ? z.entries[v.start.index].source : void 0;
        for (const Z of z.layouts.keys()) Z !== X && z.layouts.delete(Z);
      }
    }
  } finally {
    for (const F of m.values()) F.probe?.remove();
    S?.();
  }
  return { extraPages: d, number: c };
}
function A1(t, e, r) {
  const n = wo();
  let o = 0, i = 0;
  for (const [a, s] of r) {
    const c = s.first;
    if (!c) continue;
    const { startsSection: l, sectProps: d } = c, u = l && (d.type === "oddPage" ? 1 : d.type === "evenPage" ? 0 : void 0);
    o && typeof u == "number" && (o + 1) % 2 !== u && (o++, i++), i = jo(i, d, l), o++;
    const f = a.querySelector(":scope > article");
    if (!(!f || !a.style.minHeight))
      if (a.classList.contains("docxv-shared-page")) {
        if (a.style.contentVisibility !== "visible") continue;
        const h = w1(a, t, e, n, s, i);
        o += h.extraPages, i = h.number;
      } else {
        const h = t.get(f);
        if (!h) continue;
        const m = k1(a, f, h, e, n);
        o += m, i += m;
      }
  }
  return n;
}
function k1(t, e, { elements: r, columns: n, firstColumn: o, balance: i }, a, s) {
  const { keepWithNext: c, keepLines: l, widowControl: d } = a, { before: u, lines: f, tables: h } = s;
  let m = 0;
  const p = t.querySelector(":scope > ol[data-docx-footnotes]");
  if ([...t.children].some((S) => S !== e && S !== p && S.localName !== "header" && S.localName !== "footer")) return m;
  const g = parseFloat(getComputedStyle(t).minHeight);
  if (!Number.isFinite(g) || !i && t.getBoundingClientRect().height <= g + 0.5) return m;
  const v = e.getBoundingClientRect().top, x = Ga(t, e);
  if (!(x > 0)) return m;
  const y = p ? Uu(p, e, x, s.longFootnotes, n > 1) : void 0;
  try {
    if (o || y && n === 1) {
      const M = So(e, o), C = o ?? e;
      return M.length === n ? Ya(
        C,
        xn(C, r),
        M,
        v,
        x,
        a,
        s,
        i,
        y
      )?.extraPages ?? 0 : 0;
    }
    if (n !== 1) return m;
    const S = xn(e, r).flatMap(Wu);
    let F = v + x, k = -1;
    for (let M = 0; M < S.length; M++) {
      const C = S[M];
      let R = M;
      if (M > k) {
        for (; R + 1 < S.length && c(S[R].source); ) R++;
        S[R].bottom - C.top + C.repeatedHeight > x + 0.5 && (k = R, R = M);
      }
      if (S[R].bottom > F + 0.5) {
        const N = R === M && C.paragraph && !l(C.source) ? qa(
          C.paragraph,
          C.source,
          C.top,
          C.bottom,
          F,
          x,
          M > 0,
          d(C.source)
        ) : void 0;
        N ? (N.before && u.set(C.source, "page"), f.set(C.source, { cuts: N.cuts, breakAfter: "page" }), F = N.limit, m += N.cuts.length + Number(N.before)) : M && (u.set(C.source, "page"), C.table && C.grid && h.set(C.table, C.grid), F = C.top + x - C.repeatedHeight, m++);
      }
      M = R;
    }
  } finally {
    y?.probe?.remove();
  }
  return m;
}
function Uu(t, e, r, n, o) {
  const i = /* @__PURE__ */ new Map();
  let a = 0;
  for (const h of t.children) {
    const m = Me(h);
    i.set(h.dataset.docxFootnote, { node: h, height: m.bottom - m.top }), a += m.bottom - m.top;
  }
  const s = Me(t), c = Math.max(0, s.bottom - s.top - a), l = t.style.columnCount ? t.cloneNode(!1) : void 0;
  l && (l.style.cssText += `;position:absolute;visibility:hidden;box-sizing:border-box;width:${s.box.width}px`, t.after(l));
  const d = /* @__PURE__ */ new Map(), u = (h) => {
    if (!h.length) return 0;
    if (!l) {
      const y = h.reduce((S, F) => S + (i.get(F)?.height ?? 0), 0);
      return y ? y + c : 0;
    }
    const m = h.join(","), p = d.get(m);
    if (p !== void 0) return p;
    const g = h.flatMap((y) => {
      const S = i.get(y);
      return S ? [S.node.cloneNode(!0)] : [];
    });
    l.replaceChildren(...g);
    const v = Me(l), x = g.length ? v.bottom - v.top : 0;
    return d.set(m, x), x;
  }, f = e.localName === "section" ? ":scope > article sup[data-docx-footnote]" : "sup[data-docx-footnote]";
  for (const h of e.querySelectorAll(f)) {
    const m = h.dataset.docxFootnote, p = i.get(m);
    if (!p) continue;
    const g = h.closest("tr"), v = h.closest("p"), x = v ? parseFloat(getComputedStyle(v).lineHeight) : NaN, y = g?.getBoundingClientRect().height ?? (Number.isFinite(x) ? x : h.parentElement.getBoundingClientRect().height), S = r - y;
    if (u([m]) > S + 0.5)
      if (n.add(m), l) {
        const F = p.node.cloneNode(!1), k = p.node.firstElementChild, M = k && getComputedStyle(k), C = M ? parseFloat(M.lineHeight) : 0, R = Number.isFinite(C) ? C : 0;
        F.style.height = `${Math.max(R + 1, Bc(p.node, S, !0))}px`, F.style.breakInside = "avoid", p.node = F, d.clear();
      } else S > c && (p.height = Bc(p.node, S - c, o));
  }
  return { reserve: u, probe: l };
}
function Bc(t, e, r) {
  const n = Me(t).top;
  let o = n;
  for (const i of t.children) {
    const a = Me(i);
    if (r) {
      const c = i.localName === "p" ? _r(i) : void 0, l = c ? c.box(0).bottom + Math.max(0, a.box.bottom - c.bounds.bottom) : a.bottom;
      return Math.ceil(l - n) + 1;
    }
    if (a.bottom <= n + e + 0.5) {
      o = a.bottom;
      continue;
    }
    const s = i.localName === "p" ? _r(i) : void 0;
    if (s) {
      const c = Math.max(0, a.box.bottom - s.bounds.bottom), l = s.fit(n + e - c);
      l > 0 && (o = Math.max(o, s.box(l - (s.isBreak(l - 1) ? 2 : 1)).bottom + c));
    }
    break;
  }
  return o > n ? o - n : e;
}
function Ya(t, e, r, n, o, { keepWithNext: i, keepLines: a, widowControl: s }, c, l, d, u, f) {
  const h = t.cloneNode(!1), m = r.length, p = m > 1 || f ? d : void 0, g = p ? void 0 : d, v = m > 1 ? "columnOverflow" : "page", x = f?.layouts ?? /* @__PURE__ */ new Map();
  let y = f?.remainder;
  const S = [];
  let F = Math.max(0, o - (u ?? 0)), k = 0, M = !1;
  t.replaceWith(h);
  const C = (N) => {
    h.style.gridColumn = String(N % m * 2 + 1);
  }, R = ({ before: N, lines: T, tables: q }, z, X, Z = !1, ot = !1) => {
    let K = 0, J = X;
    const P = [];
    let Y = 0, O = 0, Q, $;
    const ht = () => ({ lastPage: J, track: K, noteIds: P, required: Y, following: Q, remainder: $, used: O, extraPages: k, startedNextPage: M }), st = () => d ? un(h) : [], yt = (D) => u !== void 0 && D instanceof HTMLElement ? Me(D).bottom - n : 0, vt = (D) => {
      Y = Math.max(Y, D);
    }, kt = (D) => S[D] ?? (!Z && D < m ? Math.min(z, F) : z), I = (D, mt, W, V, ft = 0) => {
      if (p && P.push(...W), ot && D === m)
        return Q = mt, $ = V, !1;
      if (!Z && D % m === 0) {
        J = mt;
        const rt = e[mt.index].source, St = x.get(rt);
        x.clear(), St && x.set(rt, St);
      }
      return O = D % m ? Math.max(O, ft) : 0, !Z || D < m;
    }, H = (D, mt) => {
      C(K = D), h.replaceChildren(...mt);
    };
    H(0, []);
    const U = (D) => Me(D).bottom + (g?.reserve(st()) ?? 0) <= n + kt(K) + 0.5;
    let gt = -1;
    for (let D = X.index; D < e.length; D++) {
      const { source: mt } = e[D], W = !Z && !D && F < o, V = D === X.index ? X.offset ?? 0 : 0, ft = D === X.index ? X.row : void 0;
      let rt = D;
      if (!V && !ft && D > gt)
        for (; rt + 1 < e.length && i(e[rt].source); ) rt++;
      const St = e.slice(D, rt + 1).map(({ node: It }, Pt) => (D === X.index && !Pt && y ? y : It).cloneNode(!0)), xt = St[0];
      if (h.append(...St), rt > D) {
        const It = St[St.length - 1];
        if (U(It)) {
          D = rt;
          continue;
        }
        if (W && Me(It).bottom <= n + o + 0.5) return;
        if (xt.previousElementSibling) {
          const Pt = Array.from(h.children).slice(0, -St.length), Lt = K, Ht = p ? st() : [], Wt = yt(xt.previousElementSibling);
          if (H(K + 1, St), U(It)) {
            if (N.set(mt, v), !I(K, { index: D }, p ? Ht.slice(0, Ht.length - st().length) : [], void 0, Wt))
              return ot ? ht() : void 0;
            D = rt;
            continue;
          }
          H(Lt, [...Pt, ...St]);
        }
        if (Z) return;
        gt = rt;
        for (const Pt of St.slice(1)) Pt.remove();
      }
      if (xt instanceof HTMLTableElement && (ft || !U(xt))) {
        let It = x.get(mt);
        if (!It) {
          const Pt = /* @__PURE__ */ new Map();
          It = r.map((Lt, Ht) => {
            const Wt = Pt.get(Lt);
            if (Wt) return Wt;
            C(Ht);
            const $t = Wu({ source: mt, node: xt });
            return Pt.set(Lt, $t), $t;
          }), C(K), (l || ot) && x.set(mt, It);
        }
        if (It.every((Pt) => Pt.length > 1)) {
          const Pt = M1(
            mt,
            xt,
            It,
            K,
            n,
            kt,
            ft,
            Z,
            (Lt, Ht, Wt, $t) => I(Lt, { index: D, row: Ht }, Wt, void 0, $t),
            N,
            q,
            d,
            p && vt,
            W
          );
          if (Pt === -1) return Q ? ht() : void 0;
          if (Pt !== void 0) {
            H(Pt, [xt]);
            continue;
          }
        }
      }
      const Ct = [], Dt = mt.type === "paragraph" && !a(mt);
      for (; ; ) {
        const It = Me(xt), Pt = st(), Lt = It.bottom + (g?.reserve(Pt) ?? 0), Ht = kt(K), Wt = n + Ht;
        if (Lt <= Wt + 0.5) break;
        const $t = !!xt.previousElementSibling, Bt = g ? Pt.slice(0, Pt.length - un(xt).length) : [], wt = Dt ? qa(
          xt,
          mt,
          It.top,
          Lt,
          Wt,
          Ht,
          $t || W && !K,
          s(mt),
          {
            offset: Ct.at(-1) ?? V,
            extract: u !== void 0,
            notes: g && ((ct) => g.reserve(Bt.concat(ct)))
          }
        ) : void 0;
        let A = yt(xt.previousElementSibling);
        if (wt) {
          if (Ct.push(wt.cuts[0]), wt.prefix) {
            const ct = xt.cloneNode(!1);
            ct.append(wt.prefix), ct.style.marginBottom = "0", xt.replaceWith(ct), A = yt(ct), ct.replaceWith(xt);
          }
          Pc(xt);
        } else if ($t) N.set(mt, v);
        else {
          if (Z || W && !K) return;
          vt(It.bottom - n);
          break;
        }
        const j = p ? Pt.slice(0, Pt.length - un(xt).length) : [];
        if (!I(K + 1, { index: D, offset: Ct.at(-1) }, j, wt ? xt : void 0, A))
          return Ct.length && T.set(mt, { cuts: Ct, breakAfter: v }), ot ? ht() : void 0;
        H(K + 1, [xt]);
      }
      Ct.length && T.set(mt, { cuts: Ct, breakAfter: v });
    }
    return p && P.push(...st()), O = Math.max(O, yt(h.lastElementChild)), ht();
  };
  try {
    let N;
    if (f) {
      if (N = R(c, o, f.start, !1, !0), N?.following) return N;
    } else if (p) {
      let P = { index: 0 };
      for (; P; ) {
        const Y = P, O = Hu(o, p.reserve, (ht) => {
          const st = wo(), yt = R(st, ht, Y, !1, !0);
          return { part: st, layout: yt, ...yt };
        }), { part: Q, layout: $ } = O;
        if (zu(c, Q), N = { ...$, lastPage: P }, P = $.following, P) {
          k++, y = $.remainder;
          const ht = e[P.index].source;
          for (const st of x.keys()) st !== ht && x.delete(st);
        }
      }
    } else
      N = R(c, o, { index: 0 }), !N && F < o && (c.before.set(e[0].source, "page"), F = o, k++, M = !0, N = R(c, o, { index: 0 }));
    if (!N || !e.length) return;
    !f && !p && (k += Math.floor(N.track / m));
    const T = N.track < m && F < o, q = T ? u : 0;
    if (!l) return { ...N, used: q + N.used, extraPages: k };
    const { lastPage: z } = N;
    if (!f && !p && (z.offset || z.row)) {
      const { source: P, node: Y } = e[z.index];
      y = Y.cloneNode(!0), z.row && y instanceof HTMLTableElement ? Xu(y, P.children, z.row) : z.offset && (_r(y).discardPrefix(z.offset), Pc(y));
    }
    let X, Z = N;
    const ot = f ? void 0 : p?.reserve;
    let K = (T ? F : o) - (ot?.(N.noteIds) ?? 0), J = N.track % m;
    for (let P = 0; P < m - 1; P++) {
      let Y = 0;
      for (; K - Y > 1; ) {
        const O = (Y + K) / 2, Q = wo(), $ = R(Q, O, z, !0);
        $ && (!ot || Math.max(O, S[0] ?? 0) + ot($.noteIds) <= o + 0.5) ? (K = O, X = Q, Z = $, J = $.track) : Y = O;
      }
      if (!X || J <= P) break;
      S.push(K);
    }
    return X && _1(e, z, c, X), { ...Z, used: q + Z.used, extraPages: k };
  } finally {
    h.replaceWith(t);
  }
}
function Pc(t) {
  t.classList.add("docxv-continuation"), t.style.marginTop = "0px", t.style.textIndent = "0px";
}
function _1(t, e, r, n) {
  for (let o = e.index; o < t.length; o++) {
    const { source: i } = t[o];
    o !== e.index && r.before.delete(i);
    const a = o === e.index && e.offset ? r.lines.get(i)?.cuts.filter((s) => s <= e.offset) : void 0;
    if (a?.length ? (r.lines.set(i, { cuts: a.concat(n.lines.get(i)?.cuts ?? []), breakAfter: "columnOverflow" }), n.lines.delete(i)) : r.lines.delete(i), i.type === "table" && i.children) {
      const s = o === e.index && e.row ? i.children.indexOf(e.row) + 1 : 0;
      for (const c of i.children.slice(s)) r.before.delete(c);
    }
  }
  for (const [o, i] of n.before) r.before.set(o, i);
  for (const [o, i] of n.lines) r.lines.set(o, i);
  for (const [o, i] of n.tables) r.tables.set(o, i);
}
function M1(t, e, r, n, o, i, a, s, c, l, d, u, f, h = !1) {
  const m = n;
  let p = o + i(n) - Me(e).top, g = !!e.previousElementSibling;
  const v = t.children, x = [], y = [0];
  if (u) for (const C of e.rows)
    x.push(...un(C)), y.push(x.length);
  const S = u ? un(e.parentElement) : [];
  let F = S.slice(0, S.length - x.length);
  const k = Math.max(0, v.findIndex((C) => !C.isHeader));
  let M = a ? r[0].findIndex((C) => C.source === a) : 0;
  for (; ; ) {
    const C = r[n % r.length], R = C[M].grid, N = C[M].top - C[M].repeatedHeight, T = M ? y[C[M - 1].rowEnd] : 0, q = M ? x.slice(0, y[k]) : [], z = (K) => F.concat(q, x.slice(T, y[C[K].rowEnd]));
    let X = M;
    for (; X < C.length && C[X].bottom - N + (f ? 0 : u?.reserve(z(X)) ?? 0) <= p + 0.5; ) X++;
    if (X === M && !g) {
      if (s || h && n === m) return -1;
      f?.(i(n) + C[X].bottom - N - p), X++;
    }
    if (X > M && d.set(M ? C[M].source : v[0], R), X === C.length)
      return M && (Xu(e, v, C[M].source), e.style.width = `${R.width}px`, e.style.tableLayout = "fixed", e.querySelectorAll(":scope > colgroup > col").forEach((K, J) => {
        K.style.width = `${R.columns[J]}px`;
      })), M || n !== m ? n : void 0;
    l.set(C[X].source, r.length > 1 ? "columnOverflow" : "page");
    const Z = f ? X > M ? z(X - 1) : F : [], ot = i(n) - p + (X > M ? C[X - 1].bottom - N : 0);
    if (!c(++n, X ? C[X].source : void 0, Z, ot)) return -1;
    M = X, p = i(n), g = !1, F = [];
  }
}
function Xu(t, e, r) {
  const n = Math.max(0, e.findIndex((i) => !i.isHeader)), o = e.indexOf(r) - (e.length - t.rows.length);
  Array.from(t.rows).slice(n, o).forEach((i) => i.remove());
}
function Me(t) {
  const e = t.getBoundingClientRect(), r = getComputedStyle(t), n = Math.max(0, parseFloat(r.marginTop)), o = Math.max(0, parseFloat(r.marginBottom));
  return { top: e.top - n, bottom: e.bottom + o, box: e, marginTop: n, marginBottom: o };
}
function Wu({ source: t, node: e }) {
  const { top: r, bottom: n, box: o, marginTop: i, marginBottom: a } = Me(e), s = {
    source: t,
    top: r,
    bottom: n,
    repeatedHeight: 0,
    paragraph: t.type === "paragraph" ? e : void 0
  };
  if (!(e instanceof HTMLTableElement) || !t.children || t.children.length < 2) return [s];
  const c = t.children, l = C1(e);
  if (e.rows.length !== c.length || !l) return [s];
  const d = { width: o.width, columns: l }, u = Array.from(e.rows, (g) => g.getBoundingClientRect()), f = Math.max(0, c.findIndex((g) => !g.isHeader)), h = u[f].top - o.top + i, m = o.bottom - u[u.length - 1].bottom + a, p = [];
  for (let g = 0; g < c.length; ) {
    let v = g === 0 ? f : g;
    for (; v + 1 < c.length && c[v + 1].children?.some((x) => x.verticalMerge === "continue"); ) v++;
    p.push({
      source: g ? c[g] : t,
      top: g ? u[g].top : r,
      bottom: u[v].bottom + m,
      rowEnd: v + 1,
      repeatedHeight: g ? h : 0,
      table: g ? t : void 0,
      grid: d
    }), g = v + 1;
  }
  return p;
}
function C1(t) {
  const e = t.querySelectorAll(":scope > colgroup > col");
  if (!e.length) return;
  const r = Array.from(e, (n) => n.getBoundingClientRect().width);
  if (r.every((n) => n > 0)) return r;
  for (const n of t.rows) {
    if (n.cells.length !== e.length || Array.from(n.cells).some((i) => i.colSpan !== 1)) continue;
    const o = Array.from(n.cells, (i) => i.getBoundingClientRect().width);
    if (o.every((i) => i > 0)) return o;
  }
}
function E1(t, e = []) {
  const r = /* @__PURE__ */ new Map(), n = /* @__PURE__ */ new WeakMap(), o = (a, s, c = 0) => {
    const l = r.get(s);
    l ? l.push(a) : r.set(s, [a]), n.set(a, { source: s, offset: c });
  }, i = (a, s) => {
    s.filensRepeatedHeader || o(a, s.filensParagraph ?? s, s.filensOffset);
  };
  for (const [a, { elements: s, columns: c, firstColumn: l }] of t)
    if (!(c > 1 && !l))
      for (const d of xn(l ?? a, s))
        if (d.node instanceof HTMLTableElement && d.source.children?.length === d.node.rows.length) {
          const u = d.source.children;
          Array.from(d.node.rows).forEach((f, h) => i(f, u[h]));
        } else i(d.node, d.source);
  for (const a of e) o(a.node, a.source, a.offset);
  return {
    locate(a) {
      const s = r.get(a.source);
      if (!s) return;
      let c = s[0], l = 0;
      for (const d of s) {
        const u = n.get(d)?.offset ?? 0;
        if (u > (a.offset ?? 0)) break;
        c = d, l = (a.offset ?? 0) - u;
      }
      return { node: c, box: () => (a.offset === void 0 ? void 0 : _r(c)?.box(l)) ?? c.getBoundingClientRect() };
    },
    anchor(a, s) {
      for (const c of a.querySelectorAll(
        "article p, article table, article tr, ol:is([data-docx-endnotes],[data-docx-footnotes]) > li > *"
      )) {
        const l = n.get(c);
        if (!l) continue;
        const d = c.getBoundingClientRect();
        if (d.bottom <= s) continue;
        const u = c.localName === "p" ? _r(c) : void 0;
        if (u) {
          let f = Math.min(u.fit(s), u.text.length - 1);
          return u.isBreak(f) && f + 1 < u.text.length && f++, {
            source: l.source,
            offset: f + l.offset,
            inset: s - u.box(f).top
          };
        }
        return { source: l.source, inset: s - d.top };
      }
    }
  };
}
function T1(t, e) {
  const r = e.size;
  for (const { list: n, section: o } of t) {
    if (o === void 0 || n.nextElementSibling?.localName !== "article") continue;
    const i = n.parentElement, a = i.style.contentVisibility;
    i.style.contentVisibility = "visible", i.getBoundingClientRect().height > parseFloat(getComputedStyle(i).minHeight) + 0.5 && e.add(o), i.style.contentVisibility = a;
  }
  return e.size > r;
}
function Ic({ list: t, templates: e, notes: r }, { keepLines: n, widowControl: o }) {
  const i = t.hasAttribute("data-docx-footnotes"), a = t.parentElement, s = t.previousElementSibling;
  t.nextElementSibling?.localName === "article" && s instanceof HTMLElement && (s.style.marginBottom = "0px");
  let c = a.style.contentVisibility;
  a.style.contentVisibility = "visible";
  let l = a, d = parseFloat(getComputedStyle(l).minHeight);
  const u = () => Number.isFinite(d) ? l.getBoundingClientRect().height - d : 0, f = Array.from(t.children), h = t.cloneNode(!1), m = [];
  let p = t, g = 0, v = !!a.querySelector(i ? ":scope > article > *" : ":scope > article > *, :scope > ol[data-docx-footnotes] > li");
  const x = (F, k, M) => i ? `f${F.dataset.docxFootnote}:${M}` : `e${t.start + k}:${M}`, y = () => {
    p.children.length || p.remove(), l.style.contentVisibility = c;
  }, S = (F, k, M, C) => {
    y();
    const R = l, N = R.nextElementSibling;
    if (p = h.cloneNode(!1), i && N instanceof HTMLElement && L1(N, R, p, k, F, M, C)) {
      g++, l = N, c = l.style.contentVisibility, l.style.contentVisibility = "visible", d = parseFloat(getComputedStyle(l).minHeight), v = !0;
      return;
    }
    l = e[g++ % e.length].cloneNode(!0), l.classList.add("docx"), l.style.containIntrinsicHeight = "auto 0px", l.style.contentVisibility = "visible";
    const T = t.ownerDocument.createElement("article"), q = l.querySelector(":scope > footer");
    l.insertBefore(T, q), i ? l.insertBefore(p, q) : T.append(p), R.after(l), c = "", v = !1, d = parseFloat(getComputedStyle(l).minHeight), u() > 0.5 && (d = NaN);
  };
  try {
    if (u() <= 0.5)
      return f.forEach((F, k) => Array.from(F.children).forEach((M, C) => m.push({ source: x(F, k, C), node: M, offset: 0 }))), m;
    t.replaceChildren();
    for (const [F, k] of f.entries()) {
      const M = Array.from(k.children), C = r[F]?.children;
      k.replaceChildren(), k.value = t.start + F;
      let R = k;
      p.append(R);
      for (const [N, T] of M.entries()) {
        const q = x(k, F, N), z = C?.length === M.length && C[N].type === "paragraph" ? C[N] : void 0, X = !z || !n(z), Z = !z || o(z);
        let ot = 0;
        R.append(T);
        for (let K = u(); K > 0.5; K = u()) {
          const J = !!(T.previousElementSibling || R.previousElementSibling || v), P = i && l === a && !T.previousElementSibling && ot === 0, Y = X ? qu(T, K, d, J && !P, Z) : void 0;
          if (Y?.prefix) {
            const Q = T.cloneNode(!1);
            Q.append(Y.prefix), Q.style.marginBottom = "0px", T.replaceWith(Q), "columnHeight" in Y && (p.style.height = `${Y.columnHeight}px`, p.style.columnFill = "auto"), m.push({ source: q, node: Q, offset: ot }), ot += Y.cuts[0], T.classList.add("docxv-continuation"), T.style.marginTop = "0px", T.style.textIndent = "0px";
          } else {
            if (!J || P) break;
            T.remove();
          }
          const O = R.children.length > 0 || R.style.listStyleType === "none";
          R.children.length || R.remove(), S(T, k, X, Z), R = k.cloneNode(!1), O && (R.style.listStyleType = "none"), R.append(T), p.append(R);
        }
        m.push({ source: q, node: T, offset: ot });
      }
    }
    return m;
  } finally {
    y();
  }
}
function L1(t, e, r, n, o, i, a) {
  if (t.style.width !== e.style.width) return !1;
  const s = t.querySelector(":scope > article:last-of-type");
  if (!s?.childElementCount) return !1;
  const c = t.style.contentVisibility;
  t.style.contentVisibility = "visible";
  try {
    if (!(parseFloat(getComputedStyle(s).marginBottom) > 0.5)) return !1;
    const l = parseFloat(getComputedStyle(t).minHeight);
    t.insertBefore(r, t.querySelector(":scope > ol[data-docx-footnotes], :scope > footer"));
    const d = n.cloneNode(!1), u = o.cloneNode(!0);
    d.appendChild(u), r.append(d);
    const f = t.getBoundingClientRect().height - l, h = f <= 0.5 || i && qu(u, f, l, !0, a);
    return d.remove(), h || r.remove(), !!h;
  } finally {
    t.style.contentVisibility = c;
  }
}
function qu(t, e, r, n, o) {
  if (t.localName !== "p" || t.querySelector("img,svg,math,canvas,iframe,object,video")) return;
  const i = t.parentElement?.parentElement;
  if (i?.style.columnCount) return N1(t, i, e);
  const { top: a, bottom: s } = t.getBoundingClientRect();
  return qa(
    t,
    void 0,
    a,
    s,
    s - e,
    r,
    n,
    o,
    { offset: 0, extract: !0 }
  );
}
function N1(t, e, r) {
  const n = e.getBoundingClientRect().height - r;
  if (n < 1) return;
  const { height: o, columnFill: i } = e.style;
  e.style.height = `${n}px`, e.style.columnFill = "auto";
  try {
    const a = _r(t);
    if (!a) return;
    const { left: s, right: c, bottom: l } = e.getBoundingClientRect(), d = a.grapheme(a.fittingOffset((u) => {
      const f = a.box(u - 1 - Number(u > 1 && a.isBreak(u - 1)));
      return f.left >= s - 0.5 && f.right <= c + 0.5 && f.bottom <= l + 0.5;
    }));
    if (d && d < a.text.length) return { cuts: [d], prefix: a.takePrefix(d, !0), columnHeight: n };
  } finally {
    e.style.height = o, e.style.columnFill = i;
  }
}
const R1 = /^\d*\.?\d+(?:pt|px|in|cm|mm)$/;
function B1(t, e, r) {
  const { width: n, height: o } = e.style;
  return [n, o].every((i) => R1.test(i) && parseFloat(i) > 0) ? (e.dataset.docxvImage = String(t.push(r) - 1), !0) : !1;
}
function jc(t, e, r, n = e.querySelector("section.docx")) {
  const o = /* @__PURE__ */ new Map(), i = e.querySelector("section.docx");
  let a = !1;
  for (const u of e.querySelectorAll("img[data-docxv-image]")) {
    const f = u.closest("section.docx");
    f && f !== i && (a = !0);
    let h = o.get(f);
    h || o.set(f, h = { images: [] }), h.images.push({ element: u, load: r[Number(u.dataset.docxvImage)] }), delete u.dataset.docxvImage;
  }
  r.length = 0;
  const s = new IntersectionObserver((u) => {
    for (const f of u) f.isIntersecting && l(f.target);
    for (const f of u) f.isIntersecting || c(f.target);
  }, { root: t });
  function c(u) {
    const f = o.get(u);
    if (f?.reader) {
      for (const { element: h } of f.images) h.removeAttribute("src");
      f.reader.abort(), f.reader = void 0;
    }
  }
  async function l(u) {
    const f = o.get(u);
    if (!f || f.reader) return;
    const { signal: h } = f.reader = new AbortController(), m = a && u !== null;
    await Promise.allSettled(f.images.map(async ({ element: p, load: g }) => {
      const v = await g(m ? h : void 0);
      !h.aborted && v && (p.src = v);
    })), !m && !h.aborted && o.delete(u);
  }
  const d = Promise.all([l(a ? n : i), l(null)]);
  if (a)
    for (const u of o.keys()) u && s.observe(u);
  return {
    ready: d,
    pending: a,
    stop() {
      s.disconnect();
      for (const u of o.keys()) c(u);
      o.clear();
    }
  };
}
const P1 = 4, I1 = 24, $c = 8 * 1024 * 1024;
function j1(t, e, r, n) {
  const o = /* @__PURE__ */ new Set(), i = /* @__PURE__ */ new Map(), a = /* @__PURE__ */ new Set();
  let s = 0;
  e.addEventListener("abort", () => {
    for (const m of o) m.abort();
    for (const m of i.keys()) m.abort();
    a.clear();
  }, { once: !0 });
  function c(m) {
    a.delete(m) && (s -= m.bytes);
  }
  function l(m) {
    m.url && r.delete(m.url) && URL.revokeObjectURL(m.url), m.url = void 0, m.controller.abort();
  }
  function d(m) {
    if (!(e.aborted || m.eager || m.readers.size || !m.url)) {
      if (m.bytes > $c) {
        l(m);
        return;
      }
      for (a.add(m), s += m.bytes; s > $c || a.size > I1; ) {
        const p = a.values().next().value;
        c(p), l(p);
      }
    }
  }
  function u(m, p) {
    const g = new AbortController(), v = g.signal;
    let x;
    const y = new Promise((k, M) => {
      const C = () => {
        i.delete(g) && M(v.reason);
      }, R = () => {
        i.delete(g), v.removeEventListener("abort", C), o.add(g);
        const N = Promise.resolve().then(async () => {
          v.throwIfAborted();
          const T = await m(v);
          return T?.startsWith("blob:") && (v.aborted ? URL.revokeObjectURL(T) : (x = T, r.add(T))), v.throwIfAborted(), T;
        });
        Ue(N, v).then(k, M).finally(() => {
          o.delete(g), e.aborted || i.values().next().value?.();
        });
      };
      o.size < P1 ? R() : (i.set(g, R), v.addEventListener("abort", C, { once: !0 }));
    }), S = { controller: g, result: y, readers: /* @__PURE__ */ new Map(), bytes: p, settled: !1, eager: !1 }, F = () => {
      S.settled = !0, S.url = x, v.aborted ? l(S) : d(S);
    };
    return y.then(F, F), S;
  }
  function f(m, p) {
    if (c(m), !p)
      return m.eager = !0, m.result;
    const g = m.readers.get(p);
    if (g) return g;
    const v = m.settled ? m.result : Ue(m.result, p);
    return m.readers.set(p, v), p.addEventListener("abort", () => {
      m.readers.delete(p), m.settled ? d(m) : !m.eager && !m.readers.size && m.controller.abort();
    }, { once: !0 }), v;
  }
  const h = /* @__PURE__ */ new Map();
  for (const m of ["loadDocumentImage", "loadNumberingImage"]) {
    const p = t[m];
    if (!p) continue;
    const g = /* @__PURE__ */ new Map();
    t[m] = async (v, x, y) => {
      e.throwIfAborted(), y?.throwIfAborted();
      const S = m === "loadDocumentImage" ? x ?? t.documentPart : t.numberingPart;
      let F = g.get(S);
      F || g.set(S, F = /* @__PURE__ */ new Map());
      let k = F.get(v);
      if (!k || k.controller.signal.aborted) {
        const M = S?.rels && t.getPathById?.(S, v)?.replace(/^\//, "");
        if (k = M ? h.get(M) : void 0, !k || k.controller.signal.aborted) {
          const C = M ? n?.get(M) ?? n?.get(M.replace(/\//g, "\\")) : void 0;
          k = u((R) => p.call(t, v, x, R), C?.size ?? 1 / 0), M && h.set(M, k);
        }
        F.set(v, k);
      }
      return f(k, y);
    };
  }
}
const $1 = [
  {
    extensions: ["docx"],
    family: "flow",
    driverId: "docx",
    targetFormat: "docx"
  }
];
function D1(t = Zx()) {
  return [
    ...$1,
    ...t.filter((e) => !e.extensions.includes("docx"))
  ];
}
let O1 = 0;
function Gu(t, e) {
  const r = ({ sectProps: o }) => JSON.stringify([o.pageMargins, o.headerRefs, o.footerRefs]), n = r(t[0]);
  return t.some((o) => {
    const { titlePage: i, headerRefs: a, footerRefs: s } = o.sectProps;
    return r(o) !== n || !!(i && (a?.length || s?.length)) || e && [...a ?? [], ...s ?? []].some((c) => c.type !== "first");
  });
}
function z1(t, e) {
  return t.length < 2 ? !1 : !(Gu(t, e) || t.some((n) => (n.columnParts ?? [n.elements]).some((o) => Io(o, (i) => i.type === "footnoteReference")))) || t.every((n) => !n.authoredColumns && (n.columnParts ?? [n.elements]).every((o) => o.every((i) => i.type === "paragraph" || i.type === "table")));
}
class H1 {
  constructor(e, r = {}) {
    this.host = e, this.options = r, this.root = document.createElement("div"), this.root.className = "docxv-preview", this.documentHost = document.createElement("div"), this.documentHost.className = "docxv-document", this.root.replaceChildren(this.documentHost), this.host.replaceChildren(this.root), this.state = {
      loading: !1,
      error: null,
      family: "flow",
      warnings: [],
      capabilities: {
        search: !0,
        print: !0,
        download: !0
      },
      scale: r.initialScale ?? 1,
      scrollTop: 0
    }, this.fontLoading = Wc(this, e.ownerDocument, r);
  }
  listeners = {
    loading: /* @__PURE__ */ new Set(),
    rendered: /* @__PURE__ */ new Set(),
    error: /* @__PURE__ */ new Set(),
    statechange: /* @__PURE__ */ new Set(),
    warnings: /* @__PURE__ */ new Set()
  };
  root;
  documentHost;
  loadController = null;
  state;
  fontLoading;
  fontReferences = [];
  refreshDocumentFonts;
  async load(e, r) {
    this.stopLoad(), this.fontLoading.reset(r.signal, r.route?.targetFormat ?? r.descriptor.extension ?? "docx");
    const n = new AbortController();
    this.loadController = n;
    const o = n.signal, i = document.createElement("div");
    i.className = "docxv-document", this.documentHost = i;
    let a = i, s;
    this.root.replaceChildren(i), this.root.scrollTop = 0;
    const c = /* @__PURE__ */ new Set(), l = () => n.abort();
    o.addEventListener("abort", () => {
      r.signal?.removeEventListener("abort", l), s?.();
      for (const d of c) URL.revokeObjectURL(d);
      c.clear(), a.replaceChildren(), a.remove(), this.loadController === n && (this.loadController = null, this.state.loading = !1, this.state.fonts = [], this.state.warnings = [], this.emit("statechange", this.state));
    }, { once: !0 }), r.signal?.addEventListener("abort", l, { once: !0 }), this.state = {
      ...this.state,
      loading: !0,
      error: null,
      title: r.descriptor.name,
      capabilities: { ...this.state.capabilities, print: !0 },
      fonts: [],
      warnings: []
    }, this.emit("loading", this.state), this.emit("statechange", this.state);
    try {
      r.signal?.aborted && n.abort(), pr(o);
      const d = r.zipEntries, u = d && this.options.virtual !== !1 && typeof IntersectionObserver == "function", f = d ? void 0 : await W1(e, { ...r, signal: o });
      if (o.aborted) {
        r.signal?.aborted && pr(o);
        return;
      }
      const { parseAsync: h, renderDocument: m } = await import("./docx-preview-C8bQtO3j.js");
      if (o.aborted) {
        r.signal?.aborted && pr(o);
        return;
      }
      const p = { breakPages: !0, ignoreLastRenderedPageBreak: !1, ignoreFonts: !0 }, g = d ? { ...p, filensZip: q1(d, o) } : p, v = await h(f, g);
      if (o.aborted) {
        r.signal?.aborted && pr(o);
        return;
      }
      j1(v, o, c, u ? d : void 0);
      const x = await c1(v, this.host.ownerDocument);
      if (o.aborted) {
        r.signal?.aborted && pr(o);
        return;
      }
      const y = a1(v, this.host.ownerDocument, o), S = f1(v), F = v.documentPart?.body?.children ?? [], k = !Io(F, (K) => K.break === "lastRenderedPageBreak"), M = !!v.settingsPart?.settings?.evenAndOddHeaders, C = Lc(v, this.host.ownerDocument, x, void 0, y.aliases), R = async (K, J, P) => {
        const Y = `filens-docx-${++O1}`, O = k ? /* @__PURE__ */ new Map() : void 0, Q = /* @__PURE__ */ new Map(), $ = /* @__PURE__ */ new Map(), ht = [], st = [], yt = [], vt = {
          ...p,
          className: Y,
          filensImage: u ? (mt, W) => B1(yt, mt, W) : void 0,
          filensPaginate: (...[mt, W, V]) => S.paginate(mt, W, V, P, J),
          filensSharedFlow: (mt) => k && z1(mt, M),
          filensPageFrames: (mt, W, V, ft, rt) => {
            if (P || !O) return;
            const St = { number: V, first: W[0], evenAndOdd: M };
            if (Q.set(mt, St), !(!ft || !Gu(W, M))) {
              for (const { sectProps: xt } of W) {
                if ($.has(xt)) continue;
                const Ct = { default: rt(xt, "default") };
                M && (Ct.even = rt(xt, "even")), xt.titlePage && (Ct.first = rt(xt, "first")), $.set(xt, Ct);
              }
              St.templates = $;
            }
          },
          filensRenderColumns: (...[mt, W, V, ft]) => {
            m1(mt, W, V, k && ft), O && v1(O, mt, W);
          },
          filensFootnoteColumns: ju,
          filensLongFootnotes: P?.longFootnotes,
          filensFootnotes: (mt, W, V) => {
            st.push({ list: mt, templates: W, notes: V });
          },
          filensEndnotes: (mt, W, V, ft) => {
            ht.push({ list: mt, templates: W, notes: V, section: ft });
          }
        }, kt = m(v, K, void 0, vt), I = K.querySelector(`:scope > .${Y}-wrapper`);
        I?.classList.add("docx-wrapper");
        const H = /* @__PURE__ */ new Map();
        for (const mt of I?.querySelectorAll(":scope > section") ?? [])
          if (mt.classList.add("docx"), mt.style.minHeight && (mt.style.containIntrinsicHeight = "auto 0px"), O && !P && mt.style.minHeight)
            for (const W of mt.querySelectorAll(":scope > article")) {
              const V = O.get(W);
              if (V && (mt.style.contentVisibility = "visible", H.set(W, V)), !mt.classList.contains("docxv-shared-page")) break;
            }
        await kt;
        const U = ht.filter(({ list: mt }) => !mt.parentElement?.classList.contains("docxv-shared-page") || !H.has(mt.nextElementSibling)), gt = !o.aborted && !P && T1(U, J);
        let D;
        if (!o.aborted && !gt && H.size) {
          const mt = U.map(({ list: W }) => ({ list: W, parent: W.parentElement, sibling: W.nextSibling }));
          for (const { list: W } of mt) W.remove();
          try {
            D = A1(H, S, Q);
          } finally {
            for (const { list: W, parent: V, sibling: ft } of mt.reverse()) V.insertBefore(W, ft);
          }
        }
        for (const mt of H.keys()) mt.parentElement.style.contentVisibility = "";
        return { wrapper: I, className: Y, areas: O, plan: D, endnotes: ht, footnotes: st, needsSectionBreak: gt, images: yt };
      }, N = async (K) => {
        const J = /* @__PURE__ */ new Set();
        let P = await R(K, J);
        for (; P.needsSectionBreak; ) P = await R(K, J);
        !o.aborted && P.plan && (P.plan.before.size || P.plan.lines.size || P.plan.longFootnotes?.size) && (P = await R(K, J, P.plan));
        const Y = [];
        if (!o.aborted) {
          const Q = P.endnotes.find(($) => $.section === void 0)?.list;
          if (P.footnotes.length) {
            Q?.remove();
            for (const ht of P.footnotes) for (const st of Ic(ht, S)) Y.push(st);
            const $ = P.wrapper?.lastElementChild;
            Q && $ && $.insertBefore(Q, $.querySelector(":scope > footer"));
          }
          for (const $ of P.endnotes) for (const ht of Ic($, S)) Y.push(ht);
        }
        const O = P.areas || Y.length ? E1(P.areas ?? /* @__PURE__ */ new Map(), Y) : void 0;
        return { ...P, flow: O };
      }, { wrapper: T, className: q, flow: z, images: X } = await N(i);
      if (!o.aborted && X.length) {
        const K = jc(this.root, i, X);
        s = K.stop, this.state.capabilities.print = !K.pending, await K.ready;
      }
      if (o.aborted) {
        r.signal?.aborted && pr(o);
        return;
      }
      this.state.loading = !1, this.state.error = null, this.state.fonts = C.fonts, this.fontReferences = this.options.fontLoading ? d1(T, C.loadingReferences, q) : C.loadingReferences, this.state.warnings = C.warnings;
      let Z = z, ot = 0;
      this.refreshDocumentFonts = async (K) => {
        if (o.aborted || this.loadController !== n) return;
        const J = Lc(v, this.host.ownerDocument, x, K, y.aliases);
        if (K.loaded.length || K.relayout) {
          const P = ++ot, Y = this.host.ownerDocument.createElement("div");
          Y.className = "docxv-document", Y.style.visibility = "hidden", this.root.appendChild(Y);
          try {
            const O = await N(Y);
            if (o.aborted || this.loadController !== n || ot !== P) return;
            const Q = this.root.scrollTop, $ = this.root.scrollLeft, ht = U1(this.root, a), st = this.root.getBoundingClientRect().top + this.root.clientTop, yt = ht && Z?.anchor(ht.page, st), vt = yt && O.flow?.locate(yt), kt = s;
            Y.style.visibility = "", a = this.documentHost = Y, Z = O.flow, this.root.replaceChildren(Y);
            const I = vt?.node.closest("section.docx") ?? (ht && O.wrapper?.children.item(ht.index));
            if (ht && I instanceof HTMLElement) {
              const U = I.style.contentVisibility;
              I.style.contentVisibility = "visible";
              const gt = I.getBoundingClientRect(), D = getComputedStyle(I), mt = Math.max(0, I.clientHeight - parseFloat(D.paddingTop) - parseFloat(D.paddingBottom));
              I.style.containIntrinsicHeight = `auto ${mt}px`;
              const W = vt?.box() ?? gt, V = Math.min(vt && yt ? yt.inset : ht.inset, Math.max(0, W.height - 1));
              this.root.scrollTop += W.top - this.root.getBoundingClientRect().top - this.root.clientTop + V, I.style.contentVisibility = U;
            } else this.root.scrollTop = Q;
            this.root.scrollLeft = $;
            const H = O.images.length ? jc(this.root, Y, O.images, I) : void 0;
            s = H?.stop, H?.pending && (this.state.capabilities.print = !1), kt?.();
          } finally {
            a !== Y && Y.remove();
          }
        }
        o.aborted || this.loadController !== n || (this.fontReferences = J.loadingReferences, this.state.fonts = y.diagnostics(J.fonts), this.state.warnings = J.warnings, this.emit("warnings", this.state.warnings), this.emit("rendered", this.getState()), this.emit("statechange", this.getState()));
      }, this.state.warnings.length && this.emit("warnings", this.state.warnings), this.emit("rendered", this.state), this.emit("statechange", this.state), y.load().then((K) => {
        !K || o.aborted || this.loadController !== n || (this.state.fonts = y.diagnostics(this.state.fonts ?? []), k && this.refreshFontLayout(), this.emit("rendered", this.getState()), this.emit("statechange", this.getState()));
      });
    } catch (d) {
      if (o.aborted) {
        r.signal?.aborted && pr(o);
        return;
      }
      this.stopLoad();
      const u = d instanceof Error ? d : new Error(String(d));
      throw this.state.loading = !1, this.state.error = u.message, this.emit("error", u), this.emit("statechange", this.state), u;
    } finally {
      o.aborted && i.replaceChildren();
    }
  }
  destroy() {
    this.fontLoading.destroy(), this.stopLoad(), this.state.loading = !1, this.state.fonts = [], this.state.warnings = [], this.documentHost.replaceChildren(), this.root.replaceChildren(), this.root.parentElement === this.host && this.host.replaceChildren();
    for (const e of Object.values(this.listeners)) e.clear();
  }
  stopLoad() {
    this.refreshDocumentFonts = void 0, this.fontReferences = [];
    const e = this.loadController;
    this.loadController = null, e?.abort();
  }
  getState() {
    return {
      ...this.state,
      fonts: this.state.fonts?.map((e) => ({ ...e, classification: e.classification ? { ...e.classification } : void 0 })),
      warnings: [...this.state.warnings],
      scrollTop: this.root.scrollTop
    };
  }
  getFontReferences() {
    return this.fontReferences;
  }
  refreshFontLayout() {
    this.fontLoading.refresh();
  }
  async refreshFonts(e) {
    await this.refreshDocumentFonts?.(e);
  }
  on(e, r) {
    return this.listeners[e].add(r), () => {
      this.listeners[e].delete(r);
    };
  }
  emit(e, r) {
    for (const n of this.listeners[e])
      n(r);
  }
}
function U1(t, e) {
  const r = e.querySelector(".docx-wrapper")?.children;
  if (!t.scrollTop || !r?.length) return;
  const n = t.getBoundingClientRect().top + t.clientTop;
  let o = 0, i = r.length;
  for (; o < i; ) {
    const s = o + i >>> 1;
    r[s].getBoundingClientRect().bottom <= n ? o = s + 1 : i = s;
  }
  const a = r[o];
  return a ? { index: o, inset: n - a.getBoundingClientRect().top, page: a } : void 0;
}
function X1() {
  return {
    id: "docx",
    family: "flow",
    supports: (t) => G1(t) === "docx",
    createSession: (t, e) => new H1(t, e)
  };
}
async function W1(t, e) {
  if (t instanceof Blob) return t;
  if (typeof t == "string") {
    const r = await fetch(t, { signal: e.signal });
    if (!r.ok)
      throw new Error(`Failed to load DOCX source: ${r.status} ${r.statusText}`.trim());
    return r.arrayBuffer();
  }
  return ArrayBuffer.isView(t) ? new Uint8Array(t.buffer, t.byteOffset, t.byteLength).slice().buffer : t.slice(0);
}
function q1(t, e) {
  const r = new TextDecoder();
  return { files: new Proxy(/* @__PURE__ */ Object.create(null), {
    get(n, o) {
      if (typeof o != "string") return;
      const i = t.get(o);
      if (!(!i || i.directory))
        return {
          async async(a, s, c = e) {
            e.throwIfAborted();
            const l = await i.bytes(void 0, c);
            if (e.throwIfAborted(), c.throwIfAborted(), a === "string") return r.decode(l);
            if (a === "blob") {
              const d = l.buffer instanceof ArrayBuffer ? new Uint8Array(l.buffer, l.byteOffset, l.byteLength) : new Uint8Array(l);
              return new Blob([d]);
            }
            if (a === "uint8array") return l;
            throw new Error(`Unsupported DOCX ZIP output type: ${a}.`);
          }
        };
    }
  }) };
}
function G1(t) {
  return t.trim().replace(/^\./, "").toLowerCase();
}
function pr(t) {
  if (t.aborted) throw new DOMException("DOCX preview aborted.", "AbortError");
}
async function Z1(t, e) {
  const r = e.pathname.split(".").at(-1);
  if (e.origin !== location.origin || !r || !["docx", "pptx", "xlsx", "pdf"].includes(r))
    throw new Error("预览文件格式无效");
  const n = await fetch(e);
  if (!n.ok) throw new Error("预览文件暂时无法读取");
  const o = await Y1(r), i = Jx(t, { ...o.options, fit: "contain", minScale: 0.125 });
  if (t.addEventListener("click", (l) => {
    const d = l.target?.closest("a[href]");
    d && !d.getAttribute("href")?.startsWith("#") && l.preventDefault();
  }), await i.preview(await n.arrayBuffer(), { extension: r, name: `document.${r}` }), !t.querySelector(o.rendered)) throw new Error("文件没有可显示的页面");
  const a = t.querySelector(".docxv-preview"), s = a?.querySelector(".docxv-document"), c = s?.querySelector(".docx");
  if (a && s && c) {
    const l = () => {
      c.offsetWidth && a.clientWidth > 32 && s.style.setProperty("zoom", String(Math.min(1, (a.clientWidth - 32) / c.offsetWidth)));
    };
    new ResizeObserver(l).observe(a), l();
  }
}
async function Y1(t) {
  if (t === "xlsx") {
    const { createXlsxPreviewDriver: e, createXlsxPreviewRoutes: r } = await import("./index-CL6gV0U6.js");
    return { options: { drivers: [e()], routes: r() }, rendered: ".xlsxv-grid" };
  }
  if (t === "pdf") {
    const { createPdfPreviewDriver: e, createPdfPreviewRoutes: r } = await import("./index-CpiwF_iI.js");
    return { options: { drivers: [e()], routes: r(), virtual: !1 }, rendered: ".pdfv-preview canvas" };
  }
  return {
    options: { drivers: [X1(), Lu()], routes: D1() },
    rendered: t === "docx" ? ".docxv-document .docx" : ".pptxv-slide-stage"
  };
}
export {
  qc as A,
  Z1 as B,
  vr as P,
  no as S,
  V1 as a,
  J1 as b,
  Zh as c,
  Tf as d,
  Zx as e,
  Yc as f,
  gl as g,
  bo as h,
  zr as i,
  ar as j,
  Ui as k,
  nf as l,
  Nf as m,
  Ze as n,
  Do as o,
  mi as p,
  Dc as q,
  Ef as r,
  ua as s,
  dl as t,
  Dx as u,
  jf as v,
  Ue as w,
  Df as x,
  Wc as y,
  br as z
};
