async function Re(t, e = {}) {
  if (se(e.signal), typeof t == "string") {
    const r = await fetch(t, {
      signal: e.signal
    });
    if (se(e.signal), !r.ok)
      throw new Error(`Failed to fetch PPTX source: ${r.status} ${r.statusText}`);
    const n = await r.arrayBuffer();
    return se(e.signal), new Uint8Array(n);
  }
  if (ArrayBuffer.isView(t))
    return new Uint8Array(t.buffer, t.byteOffset, t.byteLength).slice();
  if (Yn(t))
    return new Uint8Array(t);
  if (Vn(t)) {
    const r = await t.arrayBuffer();
    return se(e.signal), new Uint8Array(r);
  }
  throw new Error("Unsupported PPTX source type.");
}
function se(t) {
  if (t?.aborted)
    throw Wn();
}
function Wn() {
  try {
    return new DOMException("The operation was aborted.", "AbortError");
  } catch {
    const t = new Error("The operation was aborted.");
    return t.name = "AbortError", t;
  }
}
function Yn(t) {
  return t instanceof ArrayBuffer || Object.prototype.toString.call(t) === "[object ArrayBuffer]" || Object.prototype.toString.call(t) === "[object SharedArrayBuffer]";
}
function Vn(t) {
  return typeof t == "object" && t !== null && typeof t.arrayBuffer == "function" && typeof t.size == "number";
}
function Kt(t) {
  return t.trim().replace(/^['"]+|['"]+$/g, "");
}
function ve(t) {
  const e = Kt(t);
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
function de(t) {
  if (typeof t != "string" || !/^[\da-f]{20}$/i.test(t.trim())) return;
  const e = t.trim().match(/../g).map((r) => Number.parseInt(r, 16));
  return e[0] >= 2 && e[0] <= 5 ? e : void 0;
}
function Hn(t) {
  const e = de(t);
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
const Gn = ["Liberation Serif", "Tinos", "Times New Roman", "Times", "Noto Serif", "Georgia", "serif"], dr = ["Arial", "Liberation Sans", "Arimo", "Helvetica Neue", "Noto Sans", "sans-serif"], Kn = ["Cascadia Mono", "Consolas", "Liberation Mono", "Courier New", "Menlo", "Noto Sans Mono", "monospace"], Zn = ["Segoe Print", "Bradley Hand", "Comic Sans MS", "Chalkboard SE", "cursive"], Jn = ["Papyrus", "Copperplate", "fantasy"], fr = ["Songti SC", "SimSun", "STSong", "Noto Serif CJK SC", "Source Han Serif SC", "serif"], Qn = ["PingFang SC", "Microsoft YaHei", "Noto Sans CJK SC", "Source Han Sans SC", "sans-serif"], mr = {
  "cjk-sc": "Noto Sans Mono CJK SC",
  "cjk-tc": "Noto Sans Mono CJK TC",
  japanese: "Noto Sans Mono CJK JP",
  korean: "Noto Sans Mono CJK KR"
}, Rr = /* @__PURE__ */ new Map([
  ["times new roman", ["Liberation Serif", "Tinos", "Times"]],
  ["arial", ["Liberation Sans", "Arimo"]],
  ["courier new", ["Liberation Mono", "Cousine", "Courier"]],
  ["calibri", ["Carlito"]],
  ["cambria", ["Caladea"]],
  ["aptos", ["Aptos", "Calibri", "Carlito"]]
]), to = [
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
function zt(t, e = {}) {
  const r = ve(t), n = r.replace(/\b(?:extra[- ]?light|ultra[- ]?light|semi[- ]?bold|demi[- ]?bold|extra[- ]?bold|ultra[- ]?bold|very condensed|extra condensed|condensed|narrow|expanded|extended|wide|thin|hairline|light|regular|medium|bold|black|heavy|italic|oblique)\b/gi, " ").replace(/\s+/g, " ").trim(), o = to.find(([l]) => l.test(r) || l.test(n))?.[1], a = o ? { weight: 400, stretch: 100, ...o } : {};
  let s = o ? "known" : "unknown";
  o || (/\b(?:mono(?:space)?|typewriter|courier|code)\b/i.test(r) && (a.monospace = !0), /\bsans(?:[ -]serif)?\b/i.test(r) ? a.serif = !1 : /\bserif\b/i.test(r) && (a.serif = !0), /\b(?:script|handwriting|handwritten|brush|calligraphy)\b/i.test(r) ? a.style = "handwriting" : /\b(?:decorative|ornamental|fantasy)\b/i.test(r) && (a.style = "decorative"), Object.keys(a).length && (s = "name"));
  const i = {};
  /\b(?:extra[- ]?bold|ultra[- ]?bold)\b/i.test(r) ? i.weight = 800 : /\b(?:semi[- ]?bold|demi[- ]?bold)\b/i.test(r) ? i.weight = 600 : /\b(?:black|heavy)\b/i.test(r) ? i.weight = 900 : /\bbold\b/i.test(r) ? i.weight = 700 : /\b(?:extra[- ]?light|ultra[- ]?light)\b/i.test(r) ? i.weight = 200 : /\b(?:thin|hairline)\b/i.test(r) ? i.weight = 100 : /\blight\b/i.test(r) ? i.weight = 300 : /\bmedium\b/i.test(r) && (i.weight = 500), /\b(?:very condensed|extra condensed)\b/i.test(r) ? i.stretch = 62.5 : /\b(?:condensed|narrow)\b/i.test(r) ? i.stretch = 75 : /\b(?:expanded|extended|wide)\b/i.test(r) && (i.stretch = 125), Object.keys(i).length && s === "unknown" && (s = "name");
  const c = Object.fromEntries(Object.entries(e).filter(([, l]) => l !== void 0));
  de(e.panose) ? c.panose = e.panose.trim().toUpperCase() : delete c.panose;
  for (const [l, d, u] of [["weight", 1, 1e3], ["stretch", 1, 1e3], ["averageWidth", Number.MIN_VALUE, 100]]) {
    const f = c[l];
    (typeof f != "number" || !Number.isFinite(f) || f < d || f > u) && delete c[l];
  }
  return { ...a, ...i, ...Hn(e.panose), ...c, evidence: Object.keys(c).length ? "metadata" : s };
}
function eo(t, e) {
  const r = ve(t).toLowerCase(), n = zt(t, e);
  let o = [];
  if (n.script === "emoji") o = ["Segoe UI Emoji", "Apple Color Emoji", "Noto Color Emoji", "Noto Emoji", "emoji"];
  else if (n.script === "math") o = ["Cambria Math", "STIX Two Math", "Latin Modern Math", "Noto Sans Math", "math"];
  else {
    if (n.style === "symbol") return [];
    n.monospace ? o = mr[n.script ?? ""] ? [mr[n.script], "monospace"] : Kn : n.script === "cjk-sc" ? o = n.style === "handwriting" ? ["KaiTi", "STKaiti", "FangSong", "STFangsong", ...fr] : n.serif ? fr : Qn : n.script === "cjk-tc" ? o = n.serif ? ["Songti TC", "MingLiU", "Noto Serif CJK TC", "serif"] : ["PingFang TC", "Microsoft JhengHei", "Noto Sans CJK TC", "sans-serif"] : n.script === "japanese" ? o = n.serif ? ["Yu Mincho", "Hiragino Mincho ProN", "Noto Serif CJK JP", "serif"] : ["Yu Gothic", "Meiryo", "Hiragino Sans", "Noto Sans CJK JP", "sans-serif"] : n.script === "korean" ? o = n.serif ? ["Batang", "AppleMyungjo", "Noto Serif CJK KR", "serif"] : ["Malgun Gothic", "Apple SD Gothic Neo", "Noto Sans CJK KR", "sans-serif"] : n.style === "handwriting" ? o = Zn : n.style === "decorative" ? o = Jn : n.serif === !0 ? o = Gn : n.serif === !1 && (o = n.stretch !== void 0 && n.stretch < 90 ? ["Arial Narrow", "Roboto Condensed", "Noto Sans Condensed", ...dr] : dr);
  }
  const a = (Rr.get(r) ?? []).filter((s) => {
    const i = zt(s);
    return ["monospace", "serif", "style", "script"].every((c) => n[c] === void 0 || i[c] === void 0 || n[c] === i[c]);
  });
  return [.../* @__PURE__ */ new Set([...a, ...o])].filter((s) => s.toLowerCase() !== r);
}
function pr(t) {
  return t === "emoji" || t === "math";
}
function fe(t, e) {
  const r = zt(t.fontFamily ?? "", t.traits), n = pr(r.script);
  if (r.style === "symbol" && !n) return [];
  const o = /* @__PURE__ */ new Set();
  for (const i of t.text ?? "") {
    const c = i.codePointAt(0);
    if (c > 32 && !(c >= 127 && c <= 159) && c !== 8205 && !(c >= 65024 && c <= 65039) && !(c >= 917760 && c <= 917999) && o.add(c), o.size === 256) break;
  }
  const a = Rr.get(ve(t.fontFamily ?? "").toLowerCase()) ?? [], s = [];
  for (const i of e) {
    const c = zt(i.fontFamily, i.traits);
    if (r.monospace === !0 && c.monospace !== !0 || ["handwriting", "decorative", "symbol"].includes(r.style ?? "") && c.style !== r.style || (n || pr(c.script)) && r.script !== c.script || ["monospace", "serif", "style", "script"].some((p) => r[p] !== void 0 && c[p] !== void 0 && r[p] !== c[p])) continue;
    const l = i.coverage;
    if (l && o.size && [...o].some((p) => !l.some(([v, A]) => p >= v && p <= A))) continue;
    let d = 0;
    const u = [];
    for (const p of ["monospace", "serif", "style", "script"])
      r[p] !== void 0 && r[p] === c[p] && (d += p === "monospace" || p === "script" ? 20 : 10, u.push(p));
    r.weight !== void 0 && c.weight !== void 0 && (d += 15 - Math.min(30, Math.abs(r.weight - c.weight) / 25), u.push("weight")), r.stretch !== void 0 && c.stretch !== void 0 && (d += 25 - Math.min(50, Math.abs(r.stretch - c.stretch)), u.push("stretch")), r.averageWidth && c.averageWidth && (d += 25 - Math.min(50, Math.abs(Math.log(c.averageWidth / r.averageWidth)) * 60), u.push("average-width"));
    const f = de(r.panose), m = de(c.panose);
    if (f && m && f[0] === 2 && m[0] === 2) {
      const p = [9, 10, 11, 15, 13, 7];
      let v = !1;
      for (let A = 4; A < 10; A++)
        f[A] < 2 || m[A] < 2 || f[A] > p[A - 4] || m[A] > p[A - 4] || (d += 4 - Math.min(8, Math.abs(f[A] - m[A])), v = !0);
      v && u.push("PANOSE");
    }
    a.some((p) => p.toLowerCase() === i.fontFamily.toLowerCase()) && (d += 30, u.push("compatible-metrics"));
    const h = l && o.size ? "matched" : "unknown";
    h === "matched" && (d += 40, u.push("glyph-coverage")), u.length && s.push({ candidate: i, score: d, reasons: u, coverage: h });
  }
  return s.sort((i, c) => +(c.coverage === "matched") - +(i.coverage === "matched") || c.score - i.score);
}
const ro = /[\p{Script=Han}\p{Script_Extensions=Hiragana}\p{Script_Extensions=Katakana}\p{Script=Hangul}\p{Script=Bopomofo}\p{Script=Yi}\u3000-\u303f\uff01-\uff60\uffe0-\uffe6]/u, no = /[\p{Script_Extensions=Arabic}\p{Script_Extensions=Hebrew}\p{Script=Syriac}\p{Script=Thaana}\p{Script=Nko}\p{Script=Adlam}\p{Script=Devanagari}\p{Script=Bengali}\p{Script=Gurmukhi}\p{Script=Gujarati}\p{Script=Oriya}\p{Script=Tamil}\p{Script=Telugu}\p{Script=Kannada}\p{Script=Malayalam}\p{Script=Sinhala}\p{Script=Thai}\p{Script=Lao}\p{Script=Tibetan}\p{Script=Myanmar}\p{Script=Khmer}\p{Script=Mongolian}]/u, oo = /[\p{Mark}\p{Format}]/u, ao = /[\p{Letter}\p{Number}]/u;
function so(t, e) {
  const r = e?.scriptFonts;
  if (!r?.eastAsia && !r?.complex) return [{ text: t, face: e }];
  const n = r.latin ?? e, o = [];
  let a, s = 0, i = 0;
  for (const c of t) {
    const l = oo.test(c) ? void 0 : ro.test(c) ? r.eastAsia ?? n : no.test(c) ? r.complex ?? n : ao.test(c) ? n : void 0;
    l && l !== a && (a && o.push({ text: t.slice(s, i), face: a }), a && (s = i), a = l), i += c.length;
  }
  return o.push({ text: t.slice(s), face: a ?? n }), o;
}
const zr = /* @__PURE__ */ new WeakMap(), qe = (t) => zr.get(t) ?? t.fontFamily, hr = (t, e, r = "normal") => JSON.stringify([t.toLowerCase(), e, r]);
function We(t, e) {
  const r = (n) => {
    for (const o of n?.paragraphs ?? [])
      o.bullet && e(o.bullet), o.runs.forEach((a) => e(a));
  };
  for (const n of t) for (const o of n.items)
    o.kind === "text" || o.kind === "shape" ? r(o.textFrame) : o.kind === "table" ? (r(o.caption?.textFrame), o.cells.forEach((a) => r(a.textFrame)), r(o.captionBelow)) : o.kind === "chart" && io(o, e);
}
function io(t, e) {
  const r = () => "0123456789-.,%+Ee", n = (u, f, m = !1) => {
    const h = u?.fontFamily ? u : t.textStyle;
    h && e(h, f, m);
  }, o = (u, f) => {
    const m = u?.fontFamily || u?.scriptFonts ? u : t.textStyle;
    if (!m) return;
    if (!m.scriptFonts?.eastAsia && !m.scriptFonts?.complex) {
      n(m, () => co(f()));
      return;
    }
    const h = /* @__PURE__ */ new Map();
    for (const p of f())
      for (const { text: v, face: A } of so(p, m)) {
        if (!A?.fontFamily || !v) continue;
        const w = h.get(A) ?? "";
        if (w.length < Dt) {
          const x = w ? w + " " : "";
          h.set(A, x + v.slice(0, Dt - x.length));
        }
      }
    for (const [p, v] of h) e(p, () => v, !1);
  }, a = (u, f, m) => {
    if (f?.length)
      for (const h of f) for (const p of h)
        p.text && n(p.fontFamily ? p : m, () => p.text, !0);
    else u && n(m, () => u, !0);
  };
  a(t.title, t.titleLines, t.titleStyle);
  const s = t.chartType === "pie" || t.chartType === "doughnut", i = function* (u, f) {
    for (let m = 0; m < u; m++) {
      const h = t.categories[m];
      yield f ? h || String(m + 1) : h ?? String(m + 1);
    }
  }, c = function* () {
    for (const u of t.series) yield u.name;
  };
  if (t.legendPosition !== "none" && t.series.length && o(t.legendStyle, s ? () => i(t.series[0].values.length, !0) : c), s) return;
  const l = t.chartType === "scatter" || t.chartType === "bubble";
  !l && !t.categoryAxis?.hidden && t.categoryAxis?.date?.tickLabelPosition !== "none" && o(t.categoryAxis?.textStyle, () => i(t.series.reduce(
    (u, f) => Math.max(u, f.values.length),
    Math.max(t.categories.length, 1)
  ), !1)), !t.valueAxis?.hidden && (!l || t.valueAxis?.tickLabelPosition !== "none") && o(t.valueAxis?.textStyle, () => [r()]), l && !t.xValueAxis?.hidden && t.xValueAxis?.tickLabelPosition !== "none" && o(t.xValueAxis?.textStyle, () => [r()]), t.secondaryValueAxis && !t.secondaryValueAxis.hidden && o(t.secondaryValueAxis.textStyle, () => [r()]);
  for (const u of [l ? t.xValueAxis : t.categoryAxis, t.valueAxis, t.secondaryValueAxis])
    u?.title && !u.hidden && a(u.title.text, u.title.lines, u.title.textStyle);
  const d = t.chartType === "combo" ? new Set(t.plotGroups?.flatMap((u) => u.chartType === "column" ? u.seriesIndices : [])) : void 0;
  t.chartType === "line" || t.chartType === "area" || l || t.series.forEach((u, f) => {
    (!d || d.has(f)) && u.dataLabels?.showValue && u.values.some((m) => m != null) && o(u.dataLabels.textStyle, () => [r()]);
  });
}
const Dt = 4096;
function co(t) {
  let e = "";
  for (const r of t) {
    if (e.length >= Dt) break;
    r && (e += (e ? " " : "") + r.slice(0, Dt - e.length));
  }
  return e.slice(0, Dt);
}
function bi(t, e = !1) {
  const r = [], n = /* @__PURE__ */ new Map(), o = /* @__PURE__ */ new Map();
  return We(t, (a, s, i = !0) => {
    const c = qe(a);
    if (!c) return;
    let l = o.get(c);
    if (!l) {
      const v = c.toLowerCase();
      l = n.get(v), l || n.set(v, l = /* @__PURE__ */ new Map()), o.set(c, l);
    }
    const d = a.bold === void 0 ? void 0 : a.bold ? 700 : 400, u = a.italic ? "italic" : "normal", f = (d === void 0 ? 0 : d === 400 ? 2 : 4) + (a.italic ? 1 : 0);
    let m = l.get(f);
    m || (m = { fontFamily: c, traits: d ? { weight: d } : void 0, fontStyle: u, text: "", ...e ? { textComplete: !0 } : {} }, l.set(f, m), r.push(m));
    const h = Dt - m.text.length, p = h > 0 ? s?.() ?? a.text ?? a.char : void 0;
    m.textComplete && (!i || p === void 0 || p.length > h) && (m.textComplete = !1), p && (m.text += p.slice(0, h));
  }), r;
}
function Fi(t, e) {
  const r = new Map(e.filter((o) => o.fontFamily).map((o) => [hr(o.fontFamily, o.traits?.weight, o.fontStyle), o.resolvedFontFamily])), n = new Map(e.filter((o) => o.fontFamily && o.traits?.weight === void 0 && o.fontStyle === void 0).map((o) => [o.fontFamily.toLowerCase(), o.resolvedFontFamily]));
  We(t, (o) => {
    const a = qe(o);
    if (!a) return;
    zr.set(o, a);
    const s = hr(a, o.bold === void 0 ? void 0 : o.bold ? 700 : 400, o.italic ? "italic" : "normal");
    o.fontFamily = (r.has(s) ? r.get(s) : n.get(a.toLowerCase())) ?? a;
  });
}
const ke = /^(serif|sans-serif|monospace|system-ui|ui-serif|ui-sans-serif|ui-monospace|ui-rounded|cursive|fantasy|emoji|math|fangsong)$/i, lo = {
  text: "BESbswy1234567890汉字かな한글",
  emoji: "❤♥⚙⛅✈⏱0123😀🧪",
  math: "BESδ∫∑√ℝ𝛼𝔻123"
};
function Si(t) {
  const e = /* @__PURE__ */ new Map(), r = /* @__PURE__ */ new Map(), n = (o) => {
    if (!o) return;
    let a = r.get(o);
    if (!a) {
      const s = Kt(o);
      r.set(o, a = { key: s.toLowerCase(), reference: { fontFamily: s } });
    }
    a.key && e.set(a.key, a.reference);
  };
  return We(t, (o) => n(qe(o))), [...e.values()];
}
function Ye(t, e = typeof document > "u" ? void 0 : document, r = {}) {
  const n = /* @__PURE__ */ new Map(), o = /* @__PURE__ */ new Map(), a = /* @__PURE__ */ new Map();
  let s;
  const i = (u, f) => {
    try {
      if (s === void 0 && (s = e?.createElement("canvas").getContext("2d") ?? null), !s) return;
      s.font = `normal 400 32px ${u}`;
      const m = s.measureText(lo[f]).width;
      return Number.isFinite(m) && m > 0 ? m : void 0;
    } catch {
      return;
    }
  }, c = /* @__PURE__ */ new Map(), l = (u, f) => {
    if (r.availableFamilies?.has(u.toLowerCase())) return !0;
    if (r.ignoreFamily?.(u)) return !1;
    const m = `${f}:${u.toLowerCase()}`;
    if (a.has(m)) return a.get(m);
    if (u.includes(",") || /[\x00-\x1f\x7f]/.test(u)) return;
    if (ke.test(u)) return e ? !0 : void 0;
    let h = !1;
    const p = /* @__PURE__ */ new Set([u, ve(u)]);
    for (const v of ["monospace", "serif", "sans-serif"]) {
      const A = `${f}:${v}`;
      c.has(A) || c.set(A, i(v, f));
      const w = c.get(A);
      for (const x of p) {
        const I = i(`${uo(x)}, ${v}`, f);
        if (I == null || w == null) h = void 0;
        else if (Math.abs(I - w) > 0.1)
          return a.set(m, !0), !0;
      }
    }
    return a.set(m, h), h;
  };
  for (const u of t) {
    const f = Kt(u.fontFamily ?? "") || void 0, m = u.fontFile?.trim() || void 0;
    if (!f && !m) continue;
    let h = Kt(u.resolvedFontFamily ?? "") || void 0, p = h ?? f;
    const v = u.browserUnsupported || /\.shx$/i.test(m ?? ""), A = f ?? "";
    let w = o.get(A);
    w || o.set(A, w = /* @__PURE__ */ new Map());
    let x = w.get(u.traits);
    x || (x = zt(A, u.traits), w.set(u.traits, x));
    const I = x.script, j = I === "emoji" || I === "math" ? I : "text";
    let k = p && (!v || h) ? l(p, j) : void 0, E, F, S;
    if (r.substitute && k === !1 && f && !h && !v && !u.embedded) {
      const R = /* @__PURE__ */ new Map();
      for (const z of eo(f, u.traits)) R.set(z.toLowerCase(), { fontFamily: z });
      for (const z of r.candidates ?? []) R.set(z.fontFamily.toLowerCase(), z);
      const U = fe(u, [...R.values()]).find((z) => !ke.test(z.candidate.fontFamily) && l(z.candidate.fontFamily, j) === !0);
      if (U) {
        h = p = U.candidate.fontFamily, k = !0, F = U.score, S = U.coverage, E = x.monospace ? "monospace" : x.style === "handwriting" ? "handwriting" : x.style === "decorative" ? "decorative" : j !== "text" ? j : x.serif === !0 ? "serif" : x.serif === !1 ? "sans-serif" : "similar-traits";
        const z = U.reasons.filter((X) => ["weight", "stretch", "average-width", "PANOSE", "glyph-coverage"].includes(X));
        z.length && (E += `, ${z.join(", ")}`);
      }
    }
    let $ = "unknown", b = u.source ?? "unknown";
    v && !h ? ($ = "unsupported", b = "fallback") : k === !1 && !u.embedded ? ($ = "missing", b = "fallback") : k === !0 && ($ = h && (v || h.toLowerCase() !== f?.toLowerCase()) ? "substituted" : "available", b = E ? "fallback" : u.source ?? (ke.test(p) ? "fallback" : "environment"));
    const L = {
      fontFamily: f,
      fontFile: m,
      styleName: u.styleName,
      resolvedFontFamily: h,
      status: $,
      source: b,
      classification: x,
      substitutionReason: E,
      matchScore: F,
      coverage: S,
      embedded: u.embedded
    }, D = JSON.stringify([f?.toLowerCase(), m?.toLowerCase(), u.styleName, h?.toLowerCase(), b, x, u.embedded]);
    n.has(D) || n.set(D, { ...L, classification: { ...x } });
  }
  const d = [...n.values()];
  return { fonts: d, warnings: me(d) };
}
function me(t) {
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
function uo(t) {
  return `"${t.replace(/["\\]/g, "\\$&")}"`;
}
const Br = /* @__PURE__ */ new WeakMap();
function fo(t) {
  const e = JSON.parse(new TextDecoder().decode(t));
  if (!e || typeof e != "object" || Array.isArray(e)) throw new Error("Invalid font subset index.");
  const r = Object.entries(e);
  if (!r.length || r.length > 160) throw new Error("Invalid font subset count.");
  return r.reverse().map(([n, o]) => {
    const a = /^\[(\d{1,3})\]$/.exec(n)?.[1] ?? n;
    if (!/^(?:\d{1,3}|[a-z][a-z0-9-]{0,31})$/.test(a) || typeof o != "string" || !o)
      throw new Error("Invalid font subset entry.");
    const s = o.split(",").map((i) => {
      const c = /^U\+([0-9a-f]{1,6})(?:-([0-9a-f]{1,6}))?$/i.exec(i.trim());
      if (!c) throw new Error("Invalid font subset range.");
      const l = parseInt(c[1], 16), d = parseInt(c[2] ?? c[1], 16);
      if (d < l || d > 1114111) throw new Error("Invalid font subset range.");
      return [l, d];
    });
    return { name: a, unicodeRange: o, coverage: s };
  });
}
function mo(t) {
  const e = t.text;
  if (!t.textComplete || !e || e.length > 4096 || /[\p{Mark}\p{Format}\p{Emoji_Modifier}\p{Regional_Indicator}\u1100-\u11ff\ua960-\ua97f\ud7b0-\ud7ff]/u.test(e)) return;
  const r = /* @__PURE__ */ new Set();
  for (const n of e)
    /[\p{White_Space}\p{Control}]/u.test(n) || r.add(n.codePointAt(0));
  return r.size ? r : void 0;
}
function po(t, e) {
  const r = /* @__PURE__ */ new Set();
  for (const n of e) {
    const o = t.find((a) => a.coverage.some(([s, i]) => s <= n && n <= i));
    if (!o || (r.add(o), r.size > 6)) return;
  }
  return t.filter((n) => r.has(n)).reverse();
}
const ho = "5.2.6", xo = ["https://cdn.jsdelivr.net/npm", "https://unpkg.com"], go = [[0, 255], [305, 305], [338, 339], [699, 700], [710, 710], [730, 730], [732, 732], [772, 772], [776, 776], [809, 809], [8192, 8303], [8364, 8364], [8482, 8482], [8593, 8593], [8595, 8595], [8722, 8722], [8725, 8725], [65279, 65279], [65533, 65533]];
function yo(t = {}) {
  const e = t.mirrors ?? xo;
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
  ].map(([n, o, a, s, i]) => {
    const c = i?.version ?? ho, l = `@fontsource/${n}@${c}`, d = s.script === "latin" && n !== "noto-sans-mono" ? ["normal", "italic"] : ["normal"], u = (m) => e.map((h) => ({ url: `${h.replace(/\/$/, "")}/${l}/${m}` })), f = a !== "latin" ? {
      packageId: n,
      sources: u("unicode.json"),
      requiresSvg: n === "noto-color-emoji"
    } : void 0;
    return {
      id: n,
      version: c,
      license: `https://cdn.jsdelivr.net/npm/${l}/LICENSE`,
      fonts: (i?.weights ?? [400, 700]).flatMap((m) => d.map((h) => {
        const p = {
          id: `${n}-${a}-${m}-${h}`,
          fontFamily: o,
          traits: { style: "text", monospace: !1, stretch: 100, ...s, weight: m },
          coverage: s.script === "latin" ? go : void 0,
          descriptors: { weight: String(m), style: h },
          sources: u(`files/${n}-${a}-${m}-${h}.woff2`)
        };
        return f && Br.set(p, f), p;
      }))
    };
  });
}
const Ve = /* @__PURE__ */ new WeakSet(), it = (t) => Kt(t ?? "").toLowerCase();
function wo(t) {
  Ve.add(t);
}
function xr(t) {
  const e = /* @__PURE__ */ new Set();
  return t?.forEach?.((r) => {
    r.status === "loaded" && !Ve.has(r) && e.add(it(r.family));
  }), e;
}
function vo(t, e) {
  const r = /* @__PURE__ */ new WeakSet();
  let n = !1;
  t?.forEach?.((i) => {
    i.status === "loaded" && r.add(i);
  });
  const o = (i) => {
    if (n) return;
    const c = /* @__PURE__ */ new Set();
    for (const l of i)
      l.status !== "loaded" || Ve.has(l) || r.has(l) || (r.add(l), c.add(it(l.family)));
    c.size && e([...c]);
  }, a = (i) => o(i.fontfaces ?? []), s = () => {
    t?.ready?.then((i) => {
      const c = [];
      i.forEach((l) => c.push(l)), o(c);
    }).catch(() => {
    });
  };
  return t?.addEventListener?.("loading", s), t?.addEventListener?.("loadingdone", a), t?.status === "loading" && s(), () => {
    n = !0, t?.removeEventListener?.("loading", s), t?.removeEventListener?.("loadingdone", a);
  };
}
const bo = {}, gr = /* @__PURE__ */ new WeakMap(), ze = /* @__PURE__ */ new WeakMap(), Zt = () => new DOMException("Font loading aborted.", "AbortError"), ut = (t) => {
  if (t.aborted) throw Zt();
}, xt = (t, e, r, n) => Number.isFinite(t) ? Math.max(r, Math.min(n, t)) : e;
function qt(t, e) {
  return e.aborted ? Promise.reject(Zt()) : new Promise((r, n) => {
    const o = () => {
      e.removeEventListener("abort", o), n(Zt());
    };
    e.addEventListener("abort", o, { once: !0 }), t.then((a) => {
      e.removeEventListener("abort", o), r(a);
    }, (a) => {
      e.removeEventListener("abort", o), n(a);
    });
  });
}
function Fo(t, e) {
  return new Promise((r, n) => {
    const o = () => {
      clearTimeout(a), e.removeEventListener("abort", o), n(Zt());
    }, a = setTimeout(() => {
      e.removeEventListener("abort", o), r();
    }, t);
    e.addEventListener("abort", o, { once: !0 }), e.aborted && o();
  });
}
class So {
  constructor(e, r) {
    this.document = e, this.options = r, this.assets = (r.packs ?? yo()).flatMap((n) => n.fonts);
  }
  entries = /* @__PURE__ */ new Map();
  routes = /* @__PURE__ */ new Map();
  origins = /* @__PURE__ */ new Map();
  subsetIndexes = /* @__PURE__ */ new WeakMap();
  subsetRequests = /* @__PURE__ */ new WeakMap();
  subsetAssets = /* @__PURE__ */ new WeakMap();
  assets;
  async acquire(e, r) {
    ut(r);
    let n = this.entries.get(e);
    if (!n) {
      const i = new AbortController();
      n = { users: 0, controller: i, promise: void 0 };
      const c = n;
      c.promise = this.load(e, i.signal).then((l) => (ut(i.signal), wo(l), this.document.fonts.add(l), this.trackManagedFace(e, 1), c.face = l, l)), this.entries.set(e, n);
    }
    n.users++;
    const o = n;
    let a = !1;
    const s = () => {
      a || (a = !0, r.removeEventListener("abort", s), --o.users === 0 && (o.controller.abort(), o.face && (this.document.fonts.delete(o.face), this.trackManagedFace(e, -1)), this.entries.get(e) === o && this.entries.delete(e)));
    };
    r.addEventListener("abort", s, { once: !0 });
    try {
      return await qt(o.promise, r), ut(r), { asset: e, release: s };
    } catch (i) {
      throw s(), i;
    }
  }
  trackManagedFace(e, r) {
    let n = ze.get(this.document);
    n || ze.set(this.document, n = /* @__PURE__ */ new Map());
    const o = e.fontFamily.toLowerCase(), a = (n.get(o) ?? 0) + r;
    a ? n.set(o, a) : n.delete(o);
  }
  async acquireSubsets(e, r, n) {
    const o = Br.get(e);
    if (!o || this.entries.has(e)) return;
    const a = this.document.defaultView;
    if (o.requiresSvg && !(a?.CSS ?? globalThis.CSS)?.supports?.("font-tech(color-SVG)")) return;
    const s = mo(r);
    if (!s) return;
    ut(n);
    const i = new AbortController(), c = () => i.abort();
    n.addEventListener("abort", c, { once: !0 });
    const l = setTimeout(c, Math.min(6e3, xt(this.options.budgetMs, 12e3, 10, 6e4) / 2)), d = [];
    try {
      const u = await this.readSubsetIndex(o, i.signal), f = po(u, s);
      if (!f) return;
      let m = this.subsetAssets.get(e);
      m || this.subsetAssets.set(e, m = /* @__PURE__ */ new Map());
      for (const h of f) {
        let p = m.get(h.name);
        if (!p) {
          const { weight: v, style: A } = e.descriptors ?? {}, w = `files/${o.packageId}-${h.name}-${v}-${A}.woff2`;
          p = {
            id: `${e.id}:${h.name}`,
            fontFamily: e.fontFamily,
            traits: e.traits,
            coverage: h.coverage,
            descriptors: { ...e.descriptors, unicodeRange: h.unicodeRange },
            sources: o.sources.map((x) => ({ ...x, url: x.url.replace(/unicode\.json$/, w) }))
          }, m.set(h.name, p);
        }
        d.push(await this.acquire(p, i.signal));
      }
      return ut(i.signal), d;
    } catch {
      d.forEach((u) => u.release()), ut(n);
      return;
    } finally {
      clearTimeout(l), n.removeEventListener("abort", c);
    }
  }
  async readSubsetIndex(e, r) {
    ut(r);
    const n = this.subsetIndexes.get(e);
    if (n) return n;
    let o = this.subsetRequests.get(e);
    if (!o) {
      const a = new AbortController(), s = Date.now() + Math.min(1500, xt(this.options.timeoutMs, 4e3, 10, 3e4)), i = Math.floor(xt(this.options.maxAttempts, 2, 1, 2)), c = this.loadFromSources(
        e.sources,
        a.signal,
        s,
        256 * 1024,
        i,
        (l) => fo(l)
      ).then((l) => (ut(a.signal), this.subsetIndexes.set(e, l), l));
      o = { users: 0, controller: a, promise: c }, this.subsetRequests.set(e, o);
    }
    o.users++;
    try {
      return await qt(o.promise, r);
    } finally {
      --o.users === 0 && (o.controller.abort(), this.subsetRequests.delete(e));
    }
  }
  async load(e, r) {
    const n = this.document.defaultView?.FontFace ?? globalThis.FontFace;
    if (!n || !this.document.fonts?.add) throw new Error("FontFace API unavailable.");
    const o = Date.now() + xt(this.options.budgetMs, 12e3, 10, 6e4), a = Math.floor(xt(this.options.maxAttempts, 3, 1, 8)), s = xt(this.options.maxFontBytes, 16 * 1024 * 1024, 1024, 64 * 1024 * 1024);
    if (e.data) {
      if (e.data.byteLength > s) throw new Error("Font exceeds size limit.");
      const i = e.data instanceof Uint8Array ? e.data.slice().buffer : e.data.slice(0);
      return this.decode(n, e, i, r, o);
    }
    return this.loadFromSources(
      e.sources ?? [],
      r,
      o,
      s,
      a,
      (i, c) => this.decode(n, e, i, c, o)
    );
  }
  async loadFromSources(e, r, n, o, a, s) {
    const i = e.flatMap((l) => {
      try {
        const d = new URL(l.url, this.document.baseURI);
        return /^https?:$/i.test(d.protocol) ? [{ ...l, url: d.href }] : [];
      } catch {
        return [];
      }
    });
    let c = 0;
    for (; c < a && (ut(r), !(!i.length || Date.now() >= n)); ) {
      const l = Date.now(), d = i.filter((f) => this.health(f).retryAt <= l).sort((f, m) => (f.priority ?? 0) - (m.priority ?? 0) || this.cost(f) - this.cost(m));
      if (!d.length) {
        const f = Math.min(...i.map((m) => this.health(m).retryAt)) - l;
        if (f >= n - l) break;
        await Fo(f, r);
        continue;
      }
      const u = c + 1 < a ? d.slice(0, 2) : d.slice(0, 1);
      try {
        return await this.raceRoutes(u, r, async (f, m) => (c++, this.request(f, m, n, o, s)));
      } catch {
        ut(r);
      }
    }
    throw new Error("Font sources could not be loaded.");
  }
  raceRoutes(e, r, n) {
    return new Promise((o, a) => {
      let s = !1, i = 0, c = 0;
      const l = [];
      let d;
      const u = () => {
        clearTimeout(d), r.removeEventListener("abort", f);
      }, f = () => {
        s || (s = !0, u(), l.forEach((h) => h.controller.abort()), a(Zt()));
      }, m = () => {
        if (s || i >= e.length) return;
        const h = e[i++], p = new AbortController(), v = { source: h, controller: p, started: Date.now() };
        l.push(v), n(h, p.signal).then((A) => {
          if (!s) {
            s = !0, u();
            for (const w of l) if (w !== v) {
              if (!w.controller.signal.aborted) {
                const x = this.health(w.source);
                x.latency = Math.max(x.latency ?? 0, Date.now() - w.started), this.origins.set(new URL(w.source.url).origin, x.latency);
              }
              w.controller.abort();
            }
            o(A);
          }
        }, (A) => {
          s || (c++, i < e.length ? (clearTimeout(d), m()) : c === i && (s = !0, u(), a(A)));
        });
      };
      if (r.addEventListener("abort", f, { once: !0 }), r.aborted) {
        f();
        return;
      }
      m(), e.length > 1 && (d = setTimeout(m, xt(this.options.hedgeDelayMs, 200, 0, 5e3)));
    });
  }
  async request(e, r, n, o, a) {
    const s = Date.now(), i = new AbortController(), c = () => i.abort();
    r.addEventListener("abort", c, { once: !0 });
    const l = setTimeout(c, Math.min(n - s, xt(this.options.timeoutMs, 4e3, 10, 3e4)));
    let d = 0;
    try {
      const u = await qt(fetch(e.url, {
        signal: i.signal,
        mode: "cors",
        credentials: e.credentials ?? "omit",
        headers: e.headers,
        cache: "force-cache",
        referrerPolicy: "no-referrer"
      }), i.signal);
      if (!u.ok) {
        const v = u.headers.get("Retry-After");
        throw v && (d = /^\d+(?:\.\d+)?$/.test(v) ? Number(v) * 1e3 : Math.max(0, Date.parse(v) - Date.now())), [401, 403, 404, 410].includes(u.status) && (d = Math.max(d || 0, 3e5)), u.body?.cancel().catch(() => {
        }), new Error("Font source returned an error.");
      }
      if (Number(u.headers.get("Content-Length")) > o)
        throw u.body?.cancel().catch(() => {
        }), new Error("Font exceeds size limit.");
      const f = await qt(Ao(u, o, i.signal), i.signal), m = await a(f, i.signal);
      ut(r);
      const h = this.health(e), p = Math.max(1, Date.now() - s);
      return h.latency = h.latency === void 0 ? p : h.latency * 0.7 + p * 0.3, this.origins.set(new URL(e.url).origin, h.latency), h.failures = 0, h.retryAt = 0, m;
    } catch (u) {
      ut(r);
      const f = this.health(e), m = xt(this.options.backoffMs, 500, 1, 3e4), h = xt(this.options.maxBackoffMs, 3e4, m, 3e5);
      throw f.failures = Math.min(f.failures + 1, 10), f.retryAt = Date.now() + Math.max(
        Number.isFinite(d) ? d : 0,
        Math.min(h, m * 2 ** (f.failures - 1)) * (0.75 + Math.random() * 0.5)
      ), u;
    } finally {
      clearTimeout(l), r.removeEventListener("abort", c), i.abort();
    }
  }
  async decode(e, r, n, o, a) {
    const s = new AbortController(), i = () => s.abort();
    o.addEventListener("abort", i, { once: !0 });
    const c = setTimeout(i, Math.max(0, Math.min(a - Date.now(), xt(this.options.timeoutMs, 4e3, 10, 3e4))));
    try {
      ut(o);
      const l = new e(r.fontFamily, n, { display: "swap", ...r.descriptors });
      return await qt(l.load(), s.signal), ut(o), l;
    } finally {
      clearTimeout(c), o.removeEventListener("abort", i);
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
async function Ao(t, e, r) {
  if (!t.body?.getReader) {
    const i = await t.arrayBuffer();
    if (!i.byteLength || i.byteLength > e) throw new Error("Invalid font response size.");
    return i;
  }
  const n = t.body.getReader(), o = [], a = () => {
    n.cancel().catch(() => {
    });
  };
  r.addEventListener("abort", a, { once: !0 });
  let s = 0;
  try {
    for (; ; ) {
      const { value: l, done: d } = await n.read();
      if (d) break;
      if (s += l.byteLength, s > e) throw new Error("Font exceeds size limit.");
      o.push(l);
    }
    if (!s) throw new Error("Empty font response.");
    const i = new Uint8Array(s);
    let c = 0;
    for (const l of o)
      i.set(l, c), c += l.byteLength;
    return i.buffer;
  } catch (i) {
    throw n.cancel().catch(() => {
    }), i;
  } finally {
    r.removeEventListener("abort", a), n.releaseLock();
  }
}
function Eo(t, e, r) {
  const n = r.fontLoading === !0 ? bo : r.fontLoading || void 0;
  if (!t.refreshFonts) return { reset() {
  }, refresh() {
  }, destroy() {
  } };
  let o;
  if (n) {
    let b = gr.get(e);
    b || gr.set(e, b = /* @__PURE__ */ new WeakMap()), o = b.get(n), o || b.set(n, o = new So(e, n));
  }
  let a = new AbortController(), s = !1, i = !1, c = !1;
  const l = /* @__PURE__ */ new Set(), d = [], u = [], f = /* @__PURE__ */ new Map(), m = /* @__PURE__ */ new Map(), h = /* @__PURE__ */ new Set();
  let p = !1, v = [], A, w;
  const x = (b) => JSON.stringify([b.fontFamily, b.fontFile, b.styleName, b.traits, b.fontStyle]), I = (b) => t.getFontReferences?.() ?? (b.fonts ?? []).map((L) => ({ ...L, traits: L.classification })), j = (b) => ze.get(e)?.has(b.toLowerCase()) ?? !1, k = (b, L) => {
    if (w = L, A?.(), A = void 0, a.abort(), a = new AbortController(), d.splice(0).forEach((D) => D.release()), u.length = 0, l.clear(), f.clear(), m.clear(), h.clear(), p = !1, v = [], i = !1, b) {
      const D = () => {
        a.abort(), d.splice(0).forEach((R) => R.release());
      };
      b.addEventListener("abort", D, { once: !0 }), A = () => b.removeEventListener("abort", D), b.aborted && D();
    }
  }, E = () => {
    c || s || (c = !0, queueMicrotask(() => {
      c = !1, F();
    }));
  }, F = async () => {
    if (s || i || a.signal.aborted) return;
    const b = t.getState();
    if (b.loading || b.error) return;
    const L = a.signal, D = I(b);
    let R = p;
    if (!R && h.size) {
      const T = new Set(D.map((M) => it(M.fontFamily)));
      R = D.some((M) => h.has(it(M.fontFamily)) || h.has(it(m.get(x(M)))) || h.has(it(f.get(x(M))?.resolvedFontFamily ?? M.resolvedFontFamily))) || (b.fonts ?? []).some((M) => T.has(it(M.fontFamily)) && h.has(it(M.resolvedFontFamily)));
    }
    p = !1, h.clear();
    const U = o ? D.filter((T) => {
      const M = x(T);
      return l.has(M) ? !1 : (l.add(M), !0);
    }) : [];
    if (!U.length && !R) return;
    i = !0;
    const z = [], X = /* @__PURE__ */ new Map(), G = xr(e.fonts);
    let C = 0;
    const N = async () => {
      for (; C < U.length && !L.aborted; ) {
        const T = U[C++];
        if (!(T.fontFamily || T.resolvedFontFamily) || T.embedded || (T.browserUnsupported || /\.shx$/i.test(T.fontFile ?? "")) && !T.resolvedFontFamily) continue;
        let M = o.assets, P = T;
        try {
          let O;
          try {
            O = r.fontResolver?.({ family: b.family, sourceFormat: w, fontFamily: T.fontFamily, fontFile: T.fontFile, styleName: T.styleName, fontStyle: T.fontStyle });
          } catch {
            z.push({ message: `Font resolver failed for "${T.fontFamily}"; pack and local fallbacks remain active.` });
          }
          if (O) {
            const _ = typeof O == "string" ? O : O.fontFamily;
            if (_ && (P = { ...T, resolvedFontFamily: _, source: "application" }, m.set(x(T), _)), typeof O != "string") {
              M = [...O.assets ?? [], ...M];
              for (const tt of O.warnings ?? []) z.push({ message: tt });
            }
          }
          const B = Ye([P], e, { substitute: !0, ignoreFamily: j, availableFamilies: G }).fonts[0], Y = u.filter((_) => _.fontFamily === (B?.resolvedFontFamily ?? P.resolvedFontFamily ?? P.fontFamily)), q = zt(P.fontFamily ?? "", P.traits), rt = q.weight ?? 400, V = Y.some((_) => {
            if (_.descriptors?.unicodeRange) return !1;
            const tt = (_.descriptors?.weight ?? String(_.traits?.weight ?? 400)).split(/\s+/).map(Number);
            return rt >= tt[0] && rt <= (tt[1] ?? tt[0]) && (_.descriptors?.style ?? "normal").startsWith(T.fontStyle ?? "normal");
          }), lt = Y.length > 0 && !V;
          if (V || !lt && (B?.status === "available" || P.source === "application" && B?.status === "substituted")) {
            P.resolvedFontFamily && P.resolvedFontFamily !== T.resolvedFontFamily && X.set(T, P);
            continue;
          }
          const Q = P.resolvedFontFamily ?? P.fontFamily;
          M = M.filter((_) => (_.descriptors?.style ?? "normal") === (T.fontStyle ?? "normal"));
          const st = M.filter((_) => _.fontFamily.toLowerCase() === Q.toLowerCase()).sort((_, tt) => Math.abs((_.traits?.weight ?? 400) - (T.traits?.weight ?? 400)) - Math.abs((tt.traits?.weight ?? 400) - (T.traits?.weight ?? 400)));
          if (!st.length && !P.resolvedFontFamily && ["serif", "monospace", "style", "script"].every((_) => q[_] === void 0)) continue;
          const ot = fe({ ...P, fontFamily: Q }, M), bt = [...st, ...ot.map((_) => _.candidate).filter((_) => !st.includes(_))];
          if (P.resolvedFontFamily && bt.splice(0, bt.length, ...st), !bt.length) continue;
          if (!lt && n?.preferLocal !== !1 && B?.status === "substituted" && !st.length) {
            const _ = { fontFamily: B.resolvedFontFamily };
            if (fe(T, [_, ...bt])[0]?.candidate === _) continue;
          }
          const Mt = /* @__PURE__ */ new Set();
          for (const _ of bt.filter((tt) => {
            const gt = tt.fontFamily.toLowerCase();
            return Mt.has(gt) ? !1 : (Mt.add(gt), !0);
          }).slice(0, 2))
            try {
              const tt = await o.acquireSubsets(_, T, L) ?? [await o.acquire(_, L)];
              if (L.aborted) {
                tt.forEach((gt) => gt.release());
                break;
              }
              d.push(...tt), u.push(...tt.map((gt) => gt.asset)), X.set(T, { ...P, resolvedFontFamily: _.fontFamily, source: P.source === "application" ? "application" : "fallback" });
              break;
            } catch {
              if (L.aborted) break;
            }
          !L.aborted && !X.has(T) && z.push({
            message: `Font "${Q}" could not be loaded; local fallback fonts remain active.`,
            resolvedBy: [it(Q), it(T.fontFamily)]
          });
        } catch {
          L.aborted || z.push({
            message: `Font "${T.fontFamily}" could not be loaded; local fallback fonts remain active.`,
            resolvedBy: [it(T.fontFamily), it(P.resolvedFontFamily)]
          });
        }
      }
    };
    try {
      if (U.length && await Promise.all(Array.from({ length: Math.floor(xt(n?.concurrency, 3, 1, 8)) }, N)), L.aborted || s) return;
      for (const [T, M] of X) f.set(x(T), { resolvedFontFamily: M.resolvedFontFamily, source: M.source });
      if ((X.size || z.length) && (v = z), X.size || z.length || R) {
        const T = xr(e.fonts), M = X.size > 0 || R;
        M && (h.clear(), p = !1);
        const P = I(t.getState()).map((B) => {
          const Y = x(B), q = m.get(Y);
          if (q && T.has(it(q))) return { ...B, resolvedFontFamily: q, source: "application" };
          const rt = f.get(Y), V = rt ? { ...B, ...rt } : B;
          return V.source === "fallback" && !V.browserUnsupported && !/\.shx$/i.test(V.fontFile ?? "") && T.has(it(V.fontFamily)) ? { ...V, resolvedFontFamily: void 0, source: void 0 } : V;
        }), O = v.filter((B) => !B.resolvedBy?.some((Y) => T.has(Y))).map((B) => B.message);
        await t.refreshFonts({ references: P, loaded: [...u], environment: T, warnings: [...new Set(O)], relayout: M });
      }
    } catch {
    } finally {
      L.aborted || (i = !1, S());
    }
  }, S = () => {
    (o || p || h.size) && E();
  }, $ = [
    t.on("rendered", S),
    t.on("statechange", S),
    vo(e.fonts, (b) => {
      b.forEach((L) => h.add(L)), E();
    })
  ];
  return {
    reset: k,
    refresh() {
      p = !0, E();
    },
    destroy() {
      s = !0, $.forEach((b) => b()), k();
    }
  };
}
function ko(t, e) {
  const r = Ye(t.references, e, { substitute: !0, candidates: t.loaded, availableFamilies: t.environment });
  for (const n of r.fonts) {
    const o = n.resolvedFontFamily ?? n.fontFamily;
    if (!(n.source === "environment" && t.environment?.has(it(o))) && t.loaded.some((a) => a.fontFamily.toLowerCase() === o?.toLowerCase()) && (n.status = n.resolvedFontFamily && n.resolvedFontFamily.toLowerCase() !== n.fontFamily?.toLowerCase() ? "substituted" : "available", n.source = t.references.find((a) => a.fontFamily === n.fontFamily)?.source ?? "application", n.status === "substituted" && n.source === "fallback")) {
      const a = t.references.find((i) => i.fontFamily === n.fontFamily), s = a && fe(a, t.loaded.filter((i) => i.fontFamily === o))[0];
      n.substitutionReason = ["webfont", ...s?.reasons ?? []].join(", "), n.matchScore = s?.score, n.coverage = s?.coverage ?? "unknown";
    }
  }
  return r.warnings = [.../* @__PURE__ */ new Set([...me(r.fonts), ...t.warnings])], r;
}
class Bt extends Error {
  constructor(e) {
    super(e === "password_required" ? "This document requires a password." : e === "password_invalid" ? "Incorrect password. Please try again." : "Opening the document was cancelled."), this.code = e, this.name = "PreviewPasswordError";
  }
}
function Vt(t) {
  const e = t, r = e?.code ?? e?.result?.errorCode;
  return r === "password_required" || r === "password_invalid" || r === "password_cancelled" ? r : void 0;
}
const Ct = {
  maxDepth: 8,
  maxEntryBytes: 128 * 1024 * 1024,
  maxExpandedBytes: 512 * 1024 * 1024,
  maxEntries: 2e4
};
function Ur() {
  return { depth: 0, budget: { expandedBytes: 0 } };
}
function To(t) {
  if (t.depth >= Ct.maxDepth) throw new Error("The maximum nested preview depth has been reached.");
  return { depth: t.depth + 1, budget: t.budget };
}
function Et(t, e, r) {
  return e ? new Promise((n, o) => {
    const a = () => {
      s(), o(new DOMException("Preview cancelled.", "AbortError"));
    }, s = () => e.removeEventListener("abort", a);
    e.addEventListener("abort", a, { once: !0 }), e.aborted && a(), t.then((i) => {
      s(), e.aborted ? r?.(i) : n(i);
    }, (i) => {
      s(), o(i);
    }).catch(() => {
    });
  }) : t;
}
async function Mo(t, e, r, n, o) {
  n?.throwIfAborted();
  const a = e ?? 0;
  if (!Number.isSafeInteger(a) || a < 0 || a > Ct.maxEntryBytes)
    throw new Error("Attachment exceeds the preview size limit.");
  if (r.budget.expandedBytes + a > Ct.maxExpandedBytes)
    throw new Error("The total expanded preview size limit has been reached.");
  r.budget.expandedBytes += a;
  let s;
  try {
    if (s = await Et(t(), n, o), n?.throwIfAborted(), s.byteLength > Ct.maxEntryBytes || r.budget.expandedBytes - a + s.byteLength > Ct.maxExpandedBytes)
      throw new Error("The expanded preview size limit has been reached.");
    return r.budget.expandedBytes += s.byteLength - a, s;
  } catch (i) {
    throw r.budget.expandedBytes -= a, s && o?.(s), i;
  }
}
function Lo(t, e) {
  const r = new AbortController(), n = r.signal, o = /* @__PURE__ */ new Set(), a = /* @__PURE__ */ new Set(), s = /* @__PURE__ */ new WeakSet();
  let i = [], c = !1;
  const l = t.style.touchAction ?? "", d = e.pan ? "none" : "pan-x pan-y";
  t.style.touchAction = d;
  const u = (w) => Array.from(w.touches).filter((x) => o.has(x.identifier)), f = (w) => w.length < 2 ? 0 : Math.hypot(w[1].clientX - w[0].clientX, w[1].clientY - w[0].clientY), m = () => {
    for (const w of a)
      w.removeEventListener("touchmove", p), w.removeEventListener("touchend", v), w.removeEventListener("touchcancel", h);
    a.clear(), o.clear(), i = [], c = !1;
  }, h = () => m(), p = (w) => {
    if (s.has(w)) return;
    if (s.add(w), e.enabled?.() === !1) {
      m();
      return;
    }
    const x = u(w);
    if (x.length) {
      if ((e.pan || x.length > 1 || c) && w.preventDefault(), x.length > 1 && i.length > 1) {
        c = !0;
        const I = f(i), j = f(x), k = e.getScale();
        if (I > 0 && j > 0 && Number.isFinite(k) && k > 0) {
          const E = t.getBoundingClientRect(), F = (x[0].clientX + x[1].clientX) / 2 - E.left, S = (x[0].clientY + x[1].clientY) / 2 - E.top, $ = t.scrollLeft, b = t.scrollTop, L = Math.max(e.minScale ?? 0.1, Math.min(e.maxScale ?? 8, k * j / I));
          if (L !== k && (e.setScale(L, { x: F, y: S }), !e.pan)) {
            const D = e.getScale() / k;
            t.scrollLeft = ($ + F) * D - F, t.scrollTop = (b + S) * D - S;
          }
        }
      } else x.length === 1 && i.length === 1 && x[0].identifier === i[0].identifier && e.pan?.(x[0].clientX - i[0].clientX, x[0].clientY - i[0].clientY);
      i = x;
    }
  }, v = (w) => {
    s.has(w) || (s.add(w), i = u(w), i.length || m());
  };
  t.addEventListener("touchstart", (w) => {
    if (e.enabled?.() === !1) return;
    const x = w.target;
    if (!(!o.size && x?.closest?.('button, input, select, textarea, video, audio, [contenteditable="true"]'))) {
      for (const I of Array.from(w.changedTouches)) o.add(I.identifier);
      i = u(w), c ||= i.length > 1, (e.pan || c) && w.preventDefault(), w.target && !a.has(w.target) && (a.add(w.target), w.target.addEventListener("touchmove", p, { passive: !1, signal: n }), w.target.addEventListener("touchend", v, { signal: n }), w.target.addEventListener("touchcancel", h, { signal: n }));
    }
  }, { passive: !1, signal: n });
  const A = () => r.abort();
  return n.addEventListener("abort", () => {
    m(), t.style.touchAction === d && (t.style.touchAction = l), e.signal?.removeEventListener("abort", A);
  }, { once: !0 }), e.signal?.aborted ? A() : e.signal?.addEventListener("abort", A, { once: !0 }), A;
}
var at = Uint8Array, Pt = Uint16Array, Co = Int32Array, Or = new at([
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
]), _r = new at([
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
]), No = new at([16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15]), Xr = function(t, e) {
  for (var r = new Pt(31), n = 0; n < 31; ++n)
    r[n] = e += 1 << t[n - 1];
  for (var o = new Co(r[30]), n = 1; n < 30; ++n)
    for (var a = r[n]; a < r[n + 1]; ++a)
      o[a] = a - r[n] << 5 | n;
  return { b: r, r: o };
}, qr = Xr(Or, 2), Wr = qr.b, Io = qr.r;
Wr[28] = 258, Io[258] = 28;
var $o = Xr(_r, 0), Po = $o.b, Be = new Pt(32768);
for (var H = 0; H < 32768; ++H) {
  var At = (H & 43690) >> 1 | (H & 21845) << 1;
  At = (At & 52428) >> 2 | (At & 13107) << 2, At = (At & 61680) >> 4 | (At & 3855) << 4, Be[H] = ((At & 65280) >> 8 | (At & 255) << 8) >> 1;
}
var Ht = function(t, e, r) {
  for (var n = t.length, o = 0, a = new Pt(e); o < n; ++o)
    t[o] && ++a[t[o] - 1];
  var s = new Pt(e);
  for (o = 1; o < e; ++o)
    s[o] = s[o - 1] + a[o - 1] << 1;
  var i;
  if (r) {
    i = new Pt(1 << e);
    var c = 15 - e;
    for (o = 0; o < n; ++o)
      if (t[o])
        for (var l = o << 4 | t[o], d = e - t[o], u = s[t[o] - 1]++ << d, f = u | (1 << d) - 1; u <= f; ++u)
          i[Be[u] >> c] = l;
  } else
    for (i = new Pt(n), o = 0; o < n; ++o)
      t[o] && (i[o] = Be[s[t[o] - 1]++] >> 15 - t[o]);
  return i;
}, ee = new at(288);
for (var H = 0; H < 144; ++H)
  ee[H] = 8;
for (var H = 144; H < 256; ++H)
  ee[H] = 9;
for (var H = 256; H < 280; ++H)
  ee[H] = 7;
for (var H = 280; H < 288; ++H)
  ee[H] = 8;
var Yr = new at(32);
for (var H = 0; H < 32; ++H)
  Yr[H] = 5;
var jo = /* @__PURE__ */ Ht(ee, 9, 1), Do = /* @__PURE__ */ Ht(Yr, 5, 1), Te = function(t) {
  for (var e = t[0], r = 1; r < t.length; ++r)
    t[r] > e && (e = t[r]);
  return e;
}, yt = function(t, e, r) {
  var n = e / 8 | 0;
  return (t[n] | t[n + 1] << 8) >> (e & 7) & r;
}, Me = function(t, e) {
  var r = e / 8 | 0;
  return (t[r] | t[r + 1] << 8 | t[r + 2] << 16) >> (e & 7);
}, Ro = function(t) {
  return (t + 7) / 8 | 0;
}, le = function(t, e, r) {
  return (e == null || e < 0) && (e = 0), (r == null || r > t.length) && (r = t.length), new at(t.subarray(e, r));
}, zo = [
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
], ft = function(t, e, r) {
  var n = new Error(e || zo[t]);
  if (n.code = t, Error.captureStackTrace && Error.captureStackTrace(n, ft), !r)
    throw n;
  return n;
}, He = function(t, e, r, n) {
  var o = t.length, a = n ? n.length : 0;
  if (!o || e.f && !e.l)
    return r || new at(0);
  var s = !r, i = s || e.i != 2, c = e.i;
  s && (r = new at(o * 3));
  var l = function(Q) {
    var st = r.length;
    if (Q > st) {
      var ot = new at(Math.max(st * 2, Q));
      ot.set(r), r = ot;
    }
  }, d = e.f || 0, u = e.p || 0, f = e.b || 0, m = e.l, h = e.d, p = e.m, v = e.n, A = o * 8;
  do {
    if (!m) {
      d = yt(t, u, 1);
      var w = yt(t, u + 1, 3);
      if (u += 3, w)
        if (w == 1)
          m = jo, h = Do, p = 9, v = 5;
        else if (w == 2) {
          var k = yt(t, u, 31) + 257, E = yt(t, u + 10, 15) + 4, F = k + yt(t, u + 5, 31) + 1;
          u += 14;
          for (var S = new at(F), $ = new at(19), b = 0; b < E; ++b)
            $[No[b]] = yt(t, u + b * 3, 7);
          u += E * 3;
          for (var L = Te($), D = (1 << L) - 1, R = Ht($, L, 1), b = 0; b < F; ) {
            var U = R[yt(t, u, D)];
            u += U & 15;
            var x = U >> 4;
            if (x < 16)
              S[b++] = x;
            else {
              var z = 0, X = 0;
              for (x == 16 ? (X = 3 + yt(t, u, 3), u += 2, z = S[b - 1]) : x == 17 ? (X = 3 + yt(t, u, 7), u += 3) : x == 18 && (X = 11 + yt(t, u, 127), u += 7); X--; )
                S[b++] = z;
            }
          }
          var G = S.subarray(0, k), C = S.subarray(k);
          p = Te(G), v = Te(C), m = Ht(G, p, 1), h = Ht(C, v, 1);
        } else
          ft(1);
      else {
        var x = Ro(u) + 4, I = t[x - 4] | t[x - 3] << 8, j = x + I;
        if (j > o) {
          c && ft(0);
          break;
        }
        i && l(f + I), r.set(t.subarray(x, j), f), e.b = f += I, e.p = u = j * 8, e.f = d;
        continue;
      }
      if (u > A) {
        c && ft(0);
        break;
      }
    }
    i && l(f + 131072);
    for (var N = (1 << p) - 1, T = (1 << v) - 1, M = u; ; M = u) {
      var z = m[Me(t, u) & N], P = z >> 4;
      if (u += z & 15, u > A) {
        c && ft(0);
        break;
      }
      if (z || ft(2), P < 256)
        r[f++] = P;
      else if (P == 256) {
        M = u, m = null;
        break;
      } else {
        var O = P - 254;
        if (P > 264) {
          var b = P - 257, B = Or[b];
          O = yt(t, u, (1 << B) - 1) + Wr[b], u += B;
        }
        var Y = h[Me(t, u) & T], q = Y >> 4;
        Y || ft(3), u += Y & 15;
        var C = Po[q];
        if (q > 3) {
          var B = _r[q];
          C += Me(t, u) & (1 << B) - 1, u += B;
        }
        if (u > A) {
          c && ft(0);
          break;
        }
        i && l(f + 131072);
        var rt = f + O;
        if (f < C) {
          var V = a - C, lt = Math.min(C, rt);
          for (V + f < 0 && ft(3); f < lt; ++f)
            r[f] = n[V + f];
        }
        for (; f < rt; ++f)
          r[f] = r[f - C];
      }
    }
    e.l = m, e.p = M, e.b = f, e.f = d, m && (d = 1, e.m = p, e.d = h, e.n = v);
  } while (!d);
  return f != r.length && s ? le(r, 0, f) : r.subarray(0, f);
}, Bo = /* @__PURE__ */ new at(0), Uo = function(t) {
  (t[0] != 31 || t[1] != 139 || t[2] != 8) && ft(6, "invalid gzip data");
  var e = t[3], r = 10;
  e & 4 && (r += (t[10] | t[11] << 8) + 2);
  for (var n = (e >> 3 & 1) + (e >> 4 & 1); n > 0; n -= !t[r++])
    ;
  return r + (e & 2);
}, Oo = function(t) {
  var e = t.length;
  return (t[e - 4] | t[e - 3] << 8 | t[e - 2] << 16 | t[e - 1] << 24) >>> 0;
}, _o = /* @__PURE__ */ function() {
  function t(e, r) {
    typeof e == "function" && (r = e, e = {}), this.ondata = r;
    var n = e && e.dictionary && e.dictionary.subarray(-32768);
    this.s = { i: 0, b: n ? n.length : 0 }, this.o = new at(32768), this.p = new at(0), n && this.o.set(n);
  }
  return t.prototype.e = function(e) {
    if (this.ondata || ft(5), this.d && ft(4), !this.p.length)
      this.p = e;
    else if (e.length) {
      var r = new at(this.p.length + e.length);
      r.set(this.p), r.set(e, this.p.length), this.p = r;
    }
  }, t.prototype.c = function(e) {
    this.s.i = +(this.d = e || !1);
    var r = this.s.b, n = He(this.p, this.s, this.o);
    this.ondata(le(n, r, this.s.b), this.d), this.o = le(n, this.s.b - 32768), this.s.b = this.o.length, this.p = le(this.p, this.s.p / 8 | 0), this.s.p &= 7;
  }, t.prototype.push = function(e, r) {
    this.e(e), this.c(r);
  }, t;
}();
function Xo(t, e) {
  return He(t, { i: 2 }, e && e.out, e && e.dictionary);
}
function Ai(t, e) {
  var r = Uo(t);
  return r + 8 > t.length && ft(6, "invalid gzip data"), He(t.subarray(r, -8), { i: 2 }, new at(Oo(t)), e);
}
var qo = typeof TextDecoder < "u" && /* @__PURE__ */ new TextDecoder(), Wo = 0;
try {
  qo.decode(Bo, { stream: !0 }), Wo = 1;
} catch {
}
const Ge = new TextDecoder(), Yo = new TextDecoder("utf-8", { fatal: !0 }), Vr = 20, be = 56, pe = 4294967295, Ke = 65557 + Vr, he = 128 * 1024 * 1024, yr = 4 * 1024, Vo = 64 * 1024;
async function Ho(t, e = {}) {
  e.signal?.throwIfAborted();
  const r = Go(t, e);
  if (r) return r;
  const { default: n } = await import("./jszip.min-BvKRqj54.js").then((s) => s.j);
  e.signal?.throwIfAborted();
  let o;
  try {
    o = await n.loadAsync(t);
  } catch (s) {
    throw s instanceof Error && /encrypted/i.test(s.message) ? new Bt("password_required") : s;
  }
  e.signal?.throwIfAborted();
  const a = { remaining: 8 * 1024 * 1024 };
  return new Map(Object.values(o.files).map((s) => {
    const i = s, c = Qr(async () => {
      if ((i._data?.uncompressedSize ?? 0) > (e.maxEntryBytes ?? he))
        throw new Error("Archive entry exceeds the preview size limit.");
      const l = await s.async("uint8array");
      return e.sensitive ? new Uint8Array(l) : l;
    }, i._data?.uncompressedSize, a, e);
    return [s.name, {
      name: s.name,
      directory: s.dir,
      size: i._data?.uncompressedSize,
      modified: s.date?.getTime(),
      bytes: c,
      text: () => Jr(c, e.sensitive)
    }];
  }));
}
function Go(t, e) {
  const r = Hr(t.subarray(-Ke), t.length);
  if (!r) return;
  const n = "record" in r ? Gr(t.subarray(r.record, r.record + be), r) : r;
  if (!n) return;
  const o = new DataView(t.buffer, t.byteOffset, t.byteLength);
  return Zr(t.subarray(n.start, n.start + n.size), n.count, e, (a, s) => {
    const i = Kr(o, a, a, s, n.start);
    if (i !== void 0) return () => (c, l) => t.subarray(i + c, i + c + l);
  }, { remaining: 8 * 1024 * 1024 });
}
async function wr(t, e, r, n = !1) {
  const o = Math.max(0, t - Ke), a = await e(o, t - o, r.signal), s = Hr(a, t);
  if (!s) return;
  const i = async (u, f, m) => (m?.throwIfAborted(), f ? u >= o ? a.subarray(u - o, u - o + f) : e(u, f, m) : new Uint8Array()), c = "record" in s ? Gr(await i(s.record, be, r.signal), s) : s;
  if (!c || c.size > he) return;
  const l = await i(c.start, c.size, r.signal), d = n && !r.sensitive && c.count >= 128 ? Ko(i, c.start) : void 0;
  return Zr(l, c.count, r, (u, f, m) => {
    if (u > c.start - 30 - f) return;
    const h = d && f <= yr && m <= yr ? d : i;
    return async (p) => {
      const v = await h(u, 30, p), A = Kr(new DataView(v.buffer, v.byteOffset, v.byteLength), 0, u, f, c.start);
      if (A === void 0) throw new Error("Invalid ZIP local file header.");
      return (w, x) => h(A + w, x, p);
    };
  });
}
function Ko(t, e) {
  let r = 0, n;
  return async (o, a, s) => {
    if (s?.throwIfAborted(), !a) return new Uint8Array();
    if (!n || o < r || o + a > r + n.length) {
      const i = Math.min(Vo, e - o);
      try {
        const c = await t(o, i, s);
        if (c.length !== i) return t(o, a, s);
        n = c, r = o;
      } catch {
        return s?.throwIfAborted(), t(o, a, s);
      }
    }
    return new Uint8Array(n.subarray(o - r, o - r + a));
  };
}
function Hr(t, e) {
  const r = new DataView(t.buffer, t.byteOffset, t.byteLength);
  let n = t.length - 22;
  for (; n >= 0 && !(r.getUint32(n, !0) === 101010256 && n + 22 + r.getUint16(n + 20, !0) === t.length); n--)
    ;
  if (n < 0) return;
  if ([4, 6].some((d) => {
    const u = r.getUint16(n + d, !0);
    return u !== 0 && u !== 65535;
  })) throw new Error("Multi-volume ZIP requires all archive parts.");
  const o = r.getUint16(n + 10, !0), a = r.getUint32(n + 12, !0), s = r.getUint32(n + 16, !0);
  if (!r.getUint16(n + 4, !0) && !r.getUint16(n + 6, !0) && r.getUint16(n + 8, !0) === o && o !== 65535 && a !== pe && s !== pe && s + a === e - t.length + n) return { start: s, size: a, count: o };
  const i = n - Vr;
  if (i < 0 || r.getUint32(i, !0) !== 117853008) return;
  if (r.getUint32(i + 4, !0) !== 0 || r.getUint32(i + 16, !0) !== 1)
    throw new Error("Multi-volume ZIP requires all archive parts.");
  const c = Lt(r, i + 8), l = e - t.length + i;
  if (!(c === void 0 || c > l - be))
    return { record: c, locator: l };
}
function Gr(t, { record: e, locator: r }) {
  if (t.length !== be) return;
  const n = new DataView(t.buffer, t.byteOffset, t.byteLength);
  if (n.getUint32(0, !0) !== 101075792 || Lt(n, 4) !== r - e - 12) return;
  if (n.getUint32(16, !0) !== 0 || n.getUint32(20, !0) !== 0)
    throw new Error("Multi-volume ZIP requires all archive parts.");
  const o = Lt(n, 32), a = Lt(n, 40), s = Lt(n, 48);
  if (!(o === void 0 || a === void 0 || s === void 0 || Lt(n, 24) !== o || s !== e - a))
    return { start: s, size: a, count: o };
}
function Lt(t, e) {
  const r = Number(t.getBigUint64(e, !0));
  return Number.isSafeInteger(r) ? r : void 0;
}
function Zo(t, e, r, n, o) {
  for (let a = 0; a < n.length; a++) {
    if (n[a] !== pe) continue;
    const s = e <= r - 8 ? Lt(t, e) : void 0;
    if (s === void 0) return;
    n[a] = s, e += 8;
  }
  return o !== 65535 ? o : e <= r - 4 ? t.getUint32(e, !0) : void 0;
}
const Jo = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■ ";
function Qo(t, e) {
  if (e & 2048 || !t.some((r) => r >= 128)) return Ge.decode(t);
  try {
    return Yo.decode(t);
  } catch {
    return Array.from(t, (r) => r < 128 ? String.fromCharCode(r) : Jo[r - 128]).join("");
  }
}
function ta(t) {
  let e = 4294967295;
  for (const r of t) {
    e ^= r;
    for (let n = 0; n < 8; n++) e = e & 1 ? 3988292384 ^ e >>> 1 : e >>> 1;
  }
  return (e ^ 4294967295) >>> 0;
}
function Kr(t, e, r, n, o) {
  if (r > o - 30 || t.getUint32(e, !0) !== 67324752) return;
  const a = r + 30 + t.getUint16(e + 26, !0) + t.getUint16(e + 28, !0);
  return n <= o - a ? a : void 0;
}
function Zr(t, e, r, n, o) {
  const a = new DataView(t.buffer, t.byteOffset, t.byteLength), s = r.maxEntryBytes ?? he, i = /* @__PURE__ */ new Map();
  let c = 0;
  const l = t.length;
  if (!(e > Math.floor(l / 46))) {
    for (let d = 0; d < e; d++) {
      if (c + 46 > l || a.getUint32(c, !0) !== 33639248) return;
      const u = a.getUint16(c + 8, !0), f = a.getUint16(c + 10, !0), m = [a.getUint32(c + 24, !0), a.getUint32(c + 20, !0), a.getUint32(c + 42, !0)], h = a.getUint16(c + 28, !0), p = a.getUint16(c + 30, !0), v = a.getUint16(c + 32, !0), A = c + 46 + h + p + v;
      if (A > l) return;
      if (u & 1) throw new Bt("password_required");
      const w = t.subarray(c + 46, c + 46 + h);
      let x = a.getUint16(c + 34, !0), I = x === 65535 || m.includes(pe), j;
      const k = c + 46 + h + p;
      for (let N = c + 46 + h; N < k; ) {
        if (N + 4 > k) return;
        const T = a.getUint16(N, !0), M = N + 4, P = M + a.getUint16(N + 2, !0);
        if (P > k) return;
        if (T === 1 && I) {
          const O = Zo(a, M, P, m, x);
          if (O === void 0) return;
          x = O, I = !1;
        } else T === 28789 && !(u & 2048) && P - M > 5 && t[M] === 1 && a.getUint32(M + 1, !0) === ta(w) && (j = Ge.decode(t.subarray(M + 5, P)));
        N = P;
      }
      if (I || x !== 0) return;
      const [E, F, S] = m, $ = j ?? Qo(w, u);
      let b = $;
      if (/(^|\/)\.\.?(\/|$)/.test(b)) {
        const N = [];
        for (const T of b.split("/"))
          T === ".." ? N.pop() : T !== "." && N.push(T);
        b = N.join("/");
      }
      const L = $.endsWith("/") || !!(a.getUint32(c + 38, !0) & 16);
      L && !b.endsWith("/") && (b += "/");
      const D = n(S, F, E);
      if (!D) return;
      const R = a.getUint16(c + 14, !0), U = a.getUint16(c + 12, !0), z = Date.UTC((R >> 9) + 1980, (R >> 5 & 15) - 1, R & 31, U >> 11, U >> 5 & 63, (U & 31) * 2), X = (N) => {
        if (E > s || !o && F > he)
          throw new Error("Archive entry exceeds the preview size limit.");
        if (f !== 0 && f !== 8) throw new Error(`Unsupported ZIP compression method: ${f}.`);
        return D(N);
      }, G = Qr(async (N) => {
        const T = await X(N);
        N?.throwIfAborted();
        const M = await T(0, F);
        N?.throwIfAborted();
        const P = f === 0 ? M : await oa(M, E, N, r.sensitive);
        if (P.length !== E)
          throw r.sensitive && f === 8 && P.fill(0), new Error(`Invalid ZIP entry size: ${b}.`);
        return r.sensitive && f === 0 ? new Uint8Array(P) : P;
      }, E, o, r), C = { name: b, directory: L, size: E, modified: z, bytes: G, text: () => Jr(G, r.sensitive) };
      (f === 0 || f === 8) && E >= tn && (C.chunks = (N = r.signal) => ra(X, F, E, f, N, r.signal)), i.set(b, C), c = A;
    }
    return c === l ? i : void 0;
  }
}
async function Jr(t, e) {
  const r = await t();
  try {
    return Ge.decode(r);
  } finally {
    e && r.fill(0);
  }
}
function Qr(t, e, r, { signal: n, sensitive: o }) {
  let a;
  return async (s, i = n) => {
    n?.throwIfAborted(), i?.throwIfAborted();
    const c = !o && r && e !== void 0 && e <= r.remaining, l = a ?? Promise.resolve().then(() => {
      const u = c ? n : i;
      return u?.throwIfAborted(), t(u);
    });
    !a && r && c && (r.remaining -= e, a = l, l.catch(() => {
      a === l && (a = void 0, r.remaining += e);
    }));
    const d = await l;
    return o && (n?.aborted || i?.aborted) && d.fill(0), n?.throwIfAborted(), i?.throwIfAborted(), d;
  };
}
const tn = 256 * 1024, vr = 1024 * 1024, br = 64 * 1024;
function ea() {
  if (!(typeof DecompressionStream > "u"))
    try {
      return new DecompressionStream("deflate-raw");
    } catch {
      return;
    }
}
async function* ra(t, e, r, n, o, a) {
  if (o?.throwIfAborted(), a?.throwIfAborted(), !e || n === 0 && e !== r) throw new Error("Invalid ZIP entry size.");
  const s = new AbortController(), i = () => s.abort(o?.aborted ? o.reason : a?.reason);
  o?.addEventListener("abort", i, { once: !0 }), a?.addEventListener("abort", i, { once: !0 });
  let c = 0, l = new Uint8Array();
  const d = n === 8 ? new _o((u) => {
    l = u;
  }) : void 0;
  try {
    const u = await t(s.signal);
    for (let f = 0; f < e; f += vr) {
      s.signal.throwIfAborted();
      const m = Math.min(vr, e - f), h = await u(f, m);
      if (s.signal.throwIfAborted(), h.byteLength !== m) throw new Error("Invalid ZIP range response length.");
      if (!d) {
        yield h;
        continue;
      }
      for (let p = 0; p < m; p += 4096) {
        s.signal.throwIfAborted();
        const v = Math.min(p + 4096, m);
        if (d.push(h.subarray(p, v), f + v === e), c += l.byteLength, c > r) throw new Error("Invalid ZIP entry size.");
        for (let A = 0; A < l.byteLength; A += br)
          s.signal.throwIfAborted(), yield l.subarray(A, A + br);
      }
    }
    if (s.signal.throwIfAborted(), d && c !== r) throw new Error("Invalid ZIP entry size.");
  } finally {
    o?.removeEventListener("abort", i), a?.removeEventListener("abort", i);
  }
}
async function* na(t, e, r, n, o) {
  n?.throwIfAborted();
  let a = 0;
  const i = new ReadableStream({ pull(d) {
    const u = Math.min(a + 16384, t.length);
    u > a && d.enqueue(t.subarray(a, u)), a = u, a === t.length && d.close();
  } }).pipeThrough(r).getReader(), c = () => {
    i.cancel().catch(() => {
    });
  };
  n?.addEventListener("abort", c, { once: !0 });
  let l = 0;
  try {
    for (; ; ) {
      const { value: d, done: u } = await i.read();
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
    n?.removeEventListener("abort", c), await i.cancel().catch(() => {
    });
  }
}
async function oa(t, e, r, n) {
  const o = e >= tn ? ea() : void 0;
  if (o) {
    const s = new Uint8Array(e);
    let i = 0;
    try {
      for await (const c of na(t, e, o, r, n))
        s.set(c, i), i += c.byteLength;
      return s;
    } catch (c) {
      throw n && s.fill(0), c;
    }
  }
  const a = new Uint8Array(e + 1);
  try {
    return Xo(t, { out: a });
  } catch (s) {
    throw n && a.fill(0), s;
  }
}
async function en(t, e, r) {
  const { signal: n } = e;
  if (n?.throwIfAborted(), typeof t != "string") {
    const a = async (i, c, l) => {
      n?.throwIfAborted(), l?.throwIfAborted();
      const d = new Uint8Array(await t.slice(i, i + c).arrayBuffer());
      return n?.throwIfAborted(), l?.throwIfAborted(), d;
    };
    if (t.size > Ke) {
      const i = r === void 0 ? void 0 : await a(0, 1).catch(() => {
      });
      if (n?.throwIfAborted(), r === void 0 || i?.length === 1 && i[0] !== r) {
        const c = await wr(t.size, a, e, !0).catch(() => {
        });
        if (n?.throwIfAborted(), c) return c;
      }
    }
    const s = new Uint8Array(await t.arrayBuffer());
    return n?.throwIfAborted(), s;
  }
  const o = new URL(t, typeof location > "u" ? void 0 : location.href);
  if (/^https?:$/.test(o.protocol)) {
    const a = await fetch(t, { headers: { Range: "bytes=0-0" }, signal: n }).catch(() => {
    });
    if (n?.throwIfAborted(), a?.status === 200) return Fr(a, n);
    if (a) {
      const s = rn(a);
      let i = a.status === 206 && s?.first === 0 && s.last === 0;
      if (i && r !== void 0) {
        const c = await nn(a, 1, n).catch(() => {
        });
        i = c !== void 0 && c[0] !== r;
      }
      if (await on(a), n?.throwIfAborted(), i && s) {
        const c = await wr(s.length, (l, d, u) => aa(t, l, d, s.length, a, n, u), e).catch(() => {
        });
        if (n?.throwIfAborted(), c) return c;
      }
      if (!a.ok && ![400, 405, 416].includes(a.status)) throw an(a);
    }
  }
  return Fr(await fetch(t, { signal: n }), n);
}
function rn(t) {
  const e = t.headers.get("Content-Encoding");
  if (e && e.toLowerCase() !== "identity") return;
  const r = /^bytes (\d+)-(\d+)\/(\d+)$/i.exec(t.headers.get("Content-Range") ?? "");
  if (!r) return;
  const n = Number(r[1]), o = Number(r[2]), a = Number(r[3]);
  if (!(!Number.isSafeInteger(a) || n > o || o >= a))
    return { first: n, last: o, length: a };
}
async function aa(t, e, r, n, o, a, s) {
  if (a?.throwIfAborted(), s?.throwIfAborted(), !r) return new Uint8Array();
  const i = a && s && a !== s ? new AbortController() : void 0, c = () => i?.abort();
  i && (a.addEventListener("abort", c, { once: !0 }), s.addEventListener("abort", c, { once: !0 }));
  const l = i?.signal ?? s ?? a;
  try {
    const d = e + r - 1, u = await fetch(t, { headers: { Range: `bytes=${e}-${d}` }, signal: l }), f = rn(u), m = ["ETag", "Last-Modified"].every((A) => {
      const w = o.headers.get(A);
      return !w || u.headers.get(A) === w;
    }), h = o.url, p = u.url, v = !h || !p || new URL(h).origin === new URL(p).origin;
    if (u.status !== 206 || f?.first !== e || f.last !== d || f.length !== n || !v || !m)
      throw await on(u), new Error("ZIP range response does not match the archive.");
    return await nn(u, r, l);
  } finally {
    i && (a.removeEventListener("abort", c), s.removeEventListener("abort", c));
  }
}
async function nn(t, e, r) {
  const n = t.body?.getReader();
  if (!n) throw new Error("Missing ZIP range response body.");
  const o = new Uint8Array(e);
  let a = 0;
  try {
    for (; ; ) {
      const { value: s, done: i } = await n.read();
      if (i) break;
      if (a + s.byteLength > e) throw new Error("Invalid ZIP range response length.");
      o.set(s, a), a += s.byteLength;
    }
    if (a !== e) throw new Error("Invalid ZIP range response length.");
    return r?.throwIfAborted(), o;
  } finally {
    await n.cancel().catch(() => {
    });
  }
}
async function on(t) {
  await t.body?.cancel().catch(() => {
  });
}
function an(t) {
  return Object.assign(new Error(`Failed to open ZIP source: ${t.status} ${t.statusText}`.trim()), {
    name: "ZipSourceHttpError",
    status: t.status
  });
}
async function Fr(t, e) {
  if (!t.ok) throw an(t);
  const r = new Uint8Array(await t.arrayBuffer());
  return e?.throwIfAborted(), r;
}
async function sn(t, e = {}) {
  const r = ArrayBuffer.isView(t) ? t : await en(t, e);
  if (r instanceof Map) return r;
  try {
    return await Ho(r, e);
  } catch (n) {
    if (!(n instanceof Bt) || n.code !== "password_required") throw n;
    return ia(r, e);
  }
}
const sa = new TextDecoder();
async function ia(t, e) {
  const { ZipReader: r, Uint8ArrayReader: n, ERR_INVALID_PASSWORD: o } = await import("./zip-core-native-B-4ow4dR.js"), a = new r(new n(t), { useWebWorkers: !1 });
  try {
    const s = /* @__PURE__ */ new Map();
    for (const i of await a.getEntries()) {
      let c;
      const l = async (d = e.password, u = e.signal) => {
        if (u?.throwIfAborted(), c) return c;
        if (i.directory) return new Uint8Array();
        if (i.encrypted && !d) throw new Bt("password_required");
        const f = e.sensitive || i.encrypted, m = e.maxEntryBytes ?? 128 * 1024 * 1024;
        if (i.uncompressedSize > m) throw new Error("Archive entry exceeds the preview size limit.");
        const h = [];
        try {
          let p = 0;
          await i.getData(new WritableStream({ write(w) {
            if (p += w.byteLength, p > m)
              throw f && w.fill(0), new Error("Archive entry exceeds the preview size limit.");
            h.push(w);
          } }), {
            password: d,
            signal: u,
            checkSignature: !0
          }), u?.throwIfAborted();
          const v = new Uint8Array(p);
          let A = 0;
          for (const w of h)
            v.set(w, A), A += w.byteLength;
          return !f && v.byteLength <= 8388608 && (c = v), v;
        } catch (p) {
          throw p instanceof Error && p.message === o ? new Bt("password_invalid") : p;
        } finally {
          if (f) for (const p of h) p.fill(0);
        }
      };
      s.set(i.filename, {
        name: i.filename,
        directory: i.directory,
        encrypted: i.encrypted,
        size: i.uncompressedSize,
        modified: i.lastModDate?.getTime(),
        bytes: l,
        async text() {
          const d = await l();
          try {
            return sa.decode(d);
          } finally {
            (e.sensitive || i.encrypted) && d.fill(0);
          }
        }
      });
    }
    return s;
  } finally {
    await a.close();
  }
}
const ca = [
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
], la = [
  g(["cad-json"], "cad", "cad", { contentTypes: ["application/vnd.filens.cad+json"] }),
  g(["pptx"], "paged", "pptx"),
  g(["pdf"], "paged", "pdf", {
    contentTypes: ["application/pdf"]
  }),
  g(["docx"], "flow", "docx"),
  g(["xlsx"], "workbook", "xlsx"),
  g(["csv"], "workbook", "xlsx", {
    contentTypes: ["text/csv", "application/csv"]
  }),
  g(["html", "htm", "shtml"], "html", "html", {
    targetFormat: "html",
    contentTypes: ["text/html"]
  }),
  g(["xhtml", "xht", "xhtm"], "html", "html", {
    targetFormat: "html",
    contentTypes: ["application/xhtml+xml"]
  }),
  g(["json"], "code", "text", {
    contentTypes: ["application/json"]
  }),
  g(["xml"], "code", "text", {
    contentTypes: ["application/xml", "text/xml"]
  }),
  g(["yaml", "yml"], "code", "text", {
    contentTypes: ["application/yaml", "application/x-yaml", "text/yaml", "text/x-yaml"]
  }),
  g(["toml"], "code", "text", {
    contentTypes: ["application/toml", "text/toml", "text/x-toml"]
  }),
  g(["ini"], "code", "text", {
    contentTypes: ["text/x-ini"]
  }),
  g(["rst", "rest"], "code", "text", {
    contentTypes: ["text/x-rst", "text/prs.fallenstein.rst"]
  }),
  g(["adoc", "asciidoc", "asc"], "code", "text", {
    contentTypes: ["text/asciidoc", "text/x-asciidoc"]
  }),
  g(["tex", "latex", "ltx", "sty", "cls"], "code", "text", {
    contentTypes: ["application/x-tex", "text/x-tex"]
  }),
  g(["properties"], "code", "text", {
    contentTypes: ["text/x-java-properties"]
  }),
  g(["env"], "code", "text", {
    contentTypes: ["application/x-env", "text/x-env"]
  }),
  g(["conf", "config", "cfg", "cnf"], "code", "text", {
    contentTypes: ["text/x-config"]
  }),
  g(["sql"], "code", "text", {
    contentTypes: ["application/sql", "application/x-sql", "text/x-sql"]
  }),
  g(["png"], "image", "image", { contentTypes: ["image/png"] }),
  g(["jpg", "jpeg"], "image", "image", { contentTypes: ["image/jpeg"] }),
  g(["gif"], "image", "image", { contentTypes: ["image/gif"] }),
  g(["webp"], "image", "image", { contentTypes: ["image/webp"] }),
  g(["avif"], "image", "image", { contentTypes: ["image/avif"] }),
  g(["apng"], "image", "image", { contentTypes: ["image/apng"] }),
  g(["ico"], "image", "image", { contentTypes: ["image/x-icon", "image/vnd.microsoft.icon"] }),
  g(["svg"], "image", "image", { contentTypes: ["image/svg+xml"] }),
  g(["bmp"], "image", "image", { contentTypes: ["image/bmp", "image/x-ms-bmp"] }),
  g(["mp4", "webm", "mov", "m4v", "ogv", "mkv", "avi", "mpeg", "mpg", "3gp"], "video", "media"),
  g(["mp3", "wav", "aac", "m4a", "flac", "ogg", "oga", "opus"], "audio", "media"),
  g(["epub"], "ebook", "ebook", {
    contentTypes: ["application/epub+zip"]
  }),
  g(["cbz"], "ebook", "ebook", {
    contentTypes: ["application/vnd.comicbook+zip", "application/x-cbz"]
  }),
  g(["js", "jsx", "mjs", "cjs"], "code", "text", {
    contentTypes: ["text/javascript", "application/javascript"]
  }),
  g(["ts", "tsx", "mts", "cts"], "code", "text", {
    contentTypes: ["text/typescript", "application/typescript"]
  }),
  g(["vue"], "code", "text", {
    contentTypes: ["text/x-vue"]
  }),
  g(["css"], "code", "text", {
    contentTypes: ["text/css"]
  }),
  g(["scss", "sass"], "code", "text", {
    contentTypes: ["text/x-scss", "text/x-sass"]
  }),
  g(["less"], "code", "text", {
    contentTypes: ["text/x-less"]
  }),
  g(["c", "h"], "code", "text", {
    contentTypes: ["text/x-csrc"]
  }),
  g(["cpp", "cc", "cxx", "hpp", "hh", "hxx"], "code", "text", {
    contentTypes: ["text/x-c++src"]
  }),
  g(["cs"], "code", "text", {
    contentTypes: ["text/x-csharp"]
  }),
  g(["go"], "code", "text", {
    contentTypes: ["text/x-go"]
  }),
  g(["java"], "code", "text", {
    contentTypes: ["text/x-java-source"]
  }),
  g(["kt", "kts"], "code", "text", {
    contentTypes: ["text/x-kotlin"]
  }),
  g(["lua"], "code", "text", {
    contentTypes: ["text/x-lua"]
  }),
  g(["php"], "code", "text", {
    contentTypes: ["application/x-httpd-php", "text/x-php"]
  }),
  g(["py"], "code", "text", {
    contentTypes: ["text/x-python"]
  }),
  g(["rb"], "code", "text", {
    contentTypes: ["text/x-ruby"]
  }),
  g(["rs"], "code", "text", {
    contentTypes: ["text/rust", "text/x-rustsrc"]
  }),
  g(["sh"], "code", "text", {
    contentTypes: ["application/x-sh", "text/x-shellscript"]
  }),
  g(["bat", "cmd"], "code", "text", {
    contentTypes: ["application/x-msdos-program", "text/x-msdos-batch"]
  }),
  g(["ps1"], "code", "text", {
    contentTypes: ["text/x-powershell"]
  }),
  g(["swift"], "code", "text", {
    contentTypes: ["text/x-swift"]
  }),
  g(["jsonc"], "code", "text", {
    contentTypes: ["application/jsonc", "text/jsonc"]
  }),
  g(["json5"], "code", "text", {
    contentTypes: ["application/json5", "text/json5"]
  }),
  g(["gql", "graphql"], "code", "text", {
    contentTypes: ["application/graphql", "text/graphql"]
  }),
  g(["proto"], "code", "text", {
    contentTypes: ["application/x-protobuf", "text/x-protobuf", "text/proto"]
  }),
  g(["diff"], "code", "text", {
    contentTypes: ["text/x-diff"]
  }),
  g(["patch"], "code", "text", {
    contentTypes: ["text/x-patch"]
  }),
  g(["gitignore"], "code", "text", {
    contentTypes: ["text/x-gitignore"]
  }),
  g(["dockerignore"], "code", "text", {
    contentTypes: ["text/x-dockerignore"]
  }),
  g(["editorconfig"], "code", "text", {
    contentTypes: ["text/x-editorconfig"]
  }),
  g(["r"], "code", "text", {
    contentTypes: ["text/x-r", "text/r"]
  }),
  g(["dart"], "code", "text", {
    contentTypes: ["text/x-dart"]
  }),
  g(["scala"], "code", "text", {
    contentTypes: ["text/x-scala"]
  }),
  g(["groovy", "gradle"], "code", "text", {
    contentTypes: ["text/x-groovy"]
  }),
  g(["pl"], "code", "text", {
    contentTypes: ["text/x-perl"]
  }),
  g(["ex"], "code", "text", {
    contentTypes: ["text/x-elixir"]
  }),
  g(["erl"], "code", "text", {
    contentTypes: ["text/x-erlang"]
  }),
  g(["fs", "fsi", "fsx"], "code", "text", {
    contentTypes: ["text/x-fsharp"]
  }),
  g(["vb"], "code", "text", {
    contentTypes: ["text/x-vb"]
  }),
  g(["clj"], "code", "text", {
    contentTypes: ["text/x-clojure"]
  }),
  g(["hs"], "code", "text", {
    contentTypes: ["text/x-haskell"]
  }),
  g(["jl"], "code", "text", {
    contentTypes: ["text/x-julia"]
  }),
  g(["zig"], "code", "text", {
    contentTypes: ["text/x-zig"]
  }),
  g(["m", "matlab"], "code", "text", {
    contentTypes: ["text/x-matlab"]
  }),
  g(["svelte"], "code", "text", {
    contentTypes: ["text/x-svelte"]
  }),
  g(["astro"], "code", "text", {
    contentTypes: ["text/x-astro"]
  }),
  g(["mdx"], "code", "text", {
    contentTypes: ["text/mdx", "text/x-mdx"]
  }),
  g(["tf", "tfvars", "hcl"], "code", "text", {
    contentTypes: ["text/x-hcl"]
  }),
  g(["rego"], "code", "text", {
    contentTypes: ["text/x-rego"]
  }),
  g(["bicep"], "code", "text", {
    contentTypes: ["text/x-bicep"]
  }),
  g(["prisma"], "code", "text", {
    contentTypes: ["text/x-prisma"]
  }),
  g(["dockerfile"], "code", "text", {
    contentTypes: ["text/x-dockerfile"]
  }),
  g(["cmake"], "code", "text", {
    contentTypes: ["text/x-cmake"]
  }),
  g(["make", "mk"], "code", "text", {
    contentTypes: ["text/x-makefile"]
  }),
  g(["bash", "zsh", "fish"], "code", "text", {
    contentTypes: ["text/x-shellscript"]
  }),
  g(["csproj", "vbproj", "fsproj", "props", "targets"], "code", "text", {
    contentTypes: ["application/x-msbuild"]
  }),
  g(["sln"], "code", "text", {
    contentTypes: ["text/x-ms-sln"]
  }),
  g(["cshtml", "razor"], "code", "text", {
    contentTypes: ["text/x-cshtml"]
  }),
  g(["mustache", "hbs"], "code", "text", {
    contentTypes: ["text/x-handlebars-template"]
  }),
  g(["liquid"], "code", "text", {
    contentTypes: ["text/x-liquid"]
  }),
  g(["jinja"], "code", "text", {
    contentTypes: ["text/x-jinja"]
  }),
  g(["twig"], "code", "text", {
    contentTypes: ["text/x-twig"]
  }),
  g(["ejs"], "code", "text", {
    contentTypes: ["text/x-ejs"]
  }),
  g(["erb"], "code", "text", {
    contentTypes: ["text/x-erb"]
  }),
  g(["haml"], "code", "text", {
    contentTypes: ["text/x-haml"]
  }),
  g(["slim"], "code", "text", {
    contentTypes: ["text/x-slim"]
  }),
  g(["mermaid", "mmd"], "code", "text", {
    contentTypes: ["text/vnd.mermaid"]
  }),
  g(["puml"], "code", "text", {
    contentTypes: ["text/x-plantuml"]
  }),
  g(["avsc"], "code", "text", {
    contentTypes: ["application/vnd.apache.avro+json"]
  }),
  g(["sol"], "code", "text", {
    contentTypes: ["text/x-solidity"]
  }),
  g(["move"], "code", "text", {
    contentTypes: ["text/x-move"]
  }),
  g(["nim"], "code", "text", {
    contentTypes: ["text/x-nim"]
  }),
  g(["cr"], "code", "text", {
    contentTypes: ["text/x-crystal"]
  }),
  g(["ml", "mli"], "code", "text", {
    contentTypes: ["text/x-ocaml"]
  }),
  g(["elm"], "code", "text", {
    contentTypes: ["text/x-elm"]
  }),
  g(["rkt"], "code", "text", {
    contentTypes: ["text/x-racket"]
  }),
  g(["lisp"], "code", "text", {
    contentTypes: ["text/x-lisp"]
  }),
  g(["scm"], "code", "text", {
    contentTypes: ["text/x-scheme"]
  }),
  g(["asm", "s"], "code", "text", {
    contentTypes: ["text/x-asm"]
  }),
  g(["cu", "cuh"], "code", "text", {
    contentTypes: ["text/x-cuda"]
  }),
  g(["d"], "code", "text", {
    contentTypes: ["text/x-d"]
  }),
  g(["pas"], "code", "text", {
    contentTypes: ["text/x-pascal"]
  }),
  g(["adb", "ads"], "code", "text", {
    contentTypes: ["text/x-ada"]
  }),
  g(["cob", "cbl"], "code", "text", {
    contentTypes: ["text/x-cobol"]
  }),
  g(["f90", "f95"], "code", "text", {
    contentTypes: ["text/x-fortran"]
  }),
  g(["vhd", "vhdl"], "code", "text", {
    contentTypes: ["text/x-vhdl"]
  }),
  g(["sv", "svh"], "code", "text", {
    contentTypes: ["text/x-systemverilog"]
  }),
  g(["ino"], "code", "text", {
    contentTypes: ["text/x-arduino"]
  }),
  g(["glsl", "vert", "frag"], "code", "text", {
    contentTypes: ["text/x-glsl"]
  }),
  g(["wgsl"], "code", "text", {
    contentTypes: ["text/wgsl", "text/x-wgsl"]
  }),
  g(["hlsl"], "code", "text", {
    contentTypes: ["text/x-hlsl"]
  }),
  g(["rmd"], "code", "text", {
    contentTypes: ["text/x-r-markdown"]
  }),
  g(["qmd"], "code", "text", {
    contentTypes: ["text/x-quarto"]
  }),
  g(["bib"], "code", "text", {
    contentTypes: ["application/x-bibtex", "text/x-bibtex"]
  }),
  g(["nix"], "code", "text", {
    contentTypes: ["text/x-nix"]
  }),
  g(["cue"], "code", "text", {
    contentTypes: ["text/x-cue"]
  }),
  g(["dhall"], "code", "text", {
    contentTypes: ["text/x-dhall"]
  }),
  g(["org"], "code", "text", {
    contentTypes: ["text/org", "text/x-org"]
  }),
  g(["wiki", "mediawiki"], "code", "text", {
    contentTypes: ["text/x-wiki", "text/x-mediawiki"]
  }),
  g(["textile"], "code", "text", {
    contentTypes: ["text/x-textile"]
  }),
  g(["pod"], "code", "text", {
    contentTypes: ["text/x-pod"]
  }),
  g(["man", "roff"], "code", "text", {
    contentTypes: ["text/troff", "application/x-troff", "application/x-troff-man"]
  }),
  g(["nfo"], "code", "text", {
    contentTypes: ["text/x-nfo"]
  }),
  g(["npmrc"], "code", "text", {
    contentTypes: ["text/x-npmrc"]
  }),
  g(["yarnrc"], "code", "text", {
    contentTypes: ["text/x-yarnrc"]
  }),
  g(["gitattributes"], "code", "text", {
    contentTypes: ["text/x-gitattributes"]
  }),
  g(["gitmodules"], "code", "text", {
    contentTypes: ["text/x-gitmodules"]
  }),
  g(["md", "markdown", "mkd", "mkdn", "mdown"], "code", "text", {
    contentTypes: ["text/markdown", "text/x-markdown"]
  }),
  g(["txt", "log", "text"], "text", "text", {
    contentTypes: ["text/plain"]
  }),
  g(["zip"], "archive", "archive", {
    contentTypes: ["application/zip", "application/x-zip-compressed"]
  }),
  g(["apk"], "archive", "archive", {
    targetFormat: "zip",
    contentTypes: ["application/vnd.android.package-archive"]
  }),
  g(["ipa"], "archive", "archive", {
    targetFormat: "zip",
    contentTypes: ["application/x-ios-app"]
  })
], ua = pa(ca), Fe = [...la, ...ua];
function da(t, e = {}) {
  const r = St(t.extension ?? Jt(t.name)), n = Ze(t.contentType), o = e.routes ?? Fe, a = r ? o.find((s) => s.extensions.includes(r)) : o.find((s) => n && s.contentTypes?.includes(n));
  return cn(a, r);
}
function fa(t = Fe) {
  const e = /* @__PURE__ */ new Map(), r = /* @__PURE__ */ new Map();
  for (const n of t) {
    const o = { ...n, extensions: [...n.extensions] };
    for (const a of o.extensions)
      e.has(a) || e.set(a, o);
    for (const a of o.contentTypes ?? [])
      r.has(a) || r.set(a, o);
  }
  return (n) => {
    const o = St(n.extension ?? Jt(n.name)), a = o ? e.get(o) : r.get(Ze(n.contentType));
    return cn(a, o);
  };
}
function cn(t, e) {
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
function Jt(t) {
  if (!t)
    return;
  const e = t.search(/[?#]/), r = (e < 0 ? t : t.slice(0, e)).trim(), n = r.slice(Math.max(r.lastIndexOf("/"), r.lastIndexOf("\\")) + 1), o = /\.(7z|zip)\.\d{3,}$/i.exec(n);
  if (o) return o[1].toLowerCase();
  if (/\.[r-y]\d{2}$/i.test(n)) return "rar";
  if (/\.z\d{2,}$/i.test(n)) return "zip";
  const a = ma(n);
  if (a)
    return a;
  const s = n.lastIndexOf(".");
  if (!(s < 0 || s === n.length - 1))
    return s === 0 && n.indexOf(".", 1) < 0 ? St(n.slice(1)) : St(n.slice(s + 1));
}
function ma(t) {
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
function St(t) {
  return String(t ?? "").trim().replace(/^\./, "").toLowerCase();
}
function g(t, e, r, n = {}) {
  return {
    extensions: t.map(St).filter(Boolean),
    family: e,
    driverId: r,
    targetFormat: n.targetFormat ? St(n.targetFormat) : void 0,
    contentTypes: n.contentTypes?.map(Ze).filter(Boolean),
    conversion: n.conversion
  };
}
function Ze(t) {
  return String(t ?? "").split(";", 1)[0].trim().toLowerCase();
}
function pa(t) {
  const e = /* @__PURE__ */ new Set();
  return t.flatMap((r) => {
    const n = St(r.sourceFormat), o = St(r.targetFormat);
    return !n || !o || n === o || e.has(n) ? [] : typeof __FILENS_CAD_ENGINES_ENABLED__ < "u" && !__FILENS_CAD_ENGINES_ENABLED__ && (n === "dgn" || n === "rvt") ? [] : (e.add(n), o === "glb" ? g([n], "model3d", "model3d", {
      targetFormat: o,
      contentTypes: ["application/x-revit", "application/vnd.autodesk.revit"],
      conversion: { required: !0, reason: "Revit project geometry is read in the WASM core for 3D preview" }
    }) : o === "dxf" || o === "cad-json" ? g([n], "cad", "cad", {
      targetFormat: o,
      contentTypes: Le(n),
      conversion: { required: !0, reason: o === "cad-json" ? `${n.toUpperCase()} drawings are read directly into a drawing model in the WASM core for 2D preview` : "DWG drawings are converted to UTF-8 DXF in the WASM conversion core for 2D preview" }
    }) : o === "jpg" || o === "jpeg" || o === "png" ? g([n], "image", "image", {
      targetFormat: o,
      contentTypes: Le(n),
      conversion: {
        required: !0,
        reason: ["tif", "tiff", "tga", "pgm", "pbm", "pnm", "dds", "hdr", "dib", "cur", "pcx", "exr", "jxl", "qoi", "ff"].includes(n) ? "Raster images are decoded to PNG in the WASM conversion core; TIFF previews display the first image" : n === "ppm" ? "PPM images are decoded to PNG in the WASM conversion core" : ["psd", "psb"].includes(n) ? "Photoshop files use their saved merged image (8-bit RGB or grayscale) in the WASM conversion core" : ["apk", "ipa", "exe", "dll", "mui", "mun", "ico"].includes(n) ? "application icons are extracted to PNG in the WASM conversion core" : o === "png" ? "ICNS files use their embedded PNG icon preview" : "camera RAW files use their embedded JPEG preview"
      }
    }) : g([n], ha(o), o, {
      targetFormat: o,
      contentTypes: Le(n),
      conversion: { required: !0, reason: xa(o) }
    }));
  });
}
function ha(t) {
  switch (t) {
    case "docx":
      return "flow";
    case "xlsx":
      return "workbook";
    default:
      return "paged";
  }
}
function xa(t) {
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
function Le(t) {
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
async function Sr(t, e, r, n, o = !1) {
  const a = ArrayBuffer.isView(t), s = a ? await sn(t, { signal: r, maxEntryBytes: Ct.maxEntryBytes, sensitive: o }) : t;
  if (r?.throwIfAborted(), s.size > Ct.maxEntries) throw new Error("Document contains too many package entries.");
  return (n ? [s.get(n)] : [...s.values()]).filter((c) => !!c && !c.directory && (!!n || /^(word|xl|ppt)\/embeddings\/[^/]+$/i.test(c.name))).map((c) => {
    const l = async (d) => {
      r?.throwIfAborted();
      const u = d ?? r, f = await Mo(async () => {
        const m = await c.bytes(void 0, u);
        return o && !a ? new Uint8Array(m) : m;
      }, c.size, e, u, o ? Gt : void 0);
      return Ue(f, { name: xe(c.name), size: f.byteLength }, o);
    };
    return {
      id: c.name,
      name: xe(c.name),
      size: c.size,
      readRaw: l,
      read: async (d) => {
        const u = await l(d);
        return ga(u.source, u.name, o);
      }
    };
  });
}
function xe(t) {
  return t.replace(/\\/g, "/").split("/").pop()?.replace(/[\u0000-\u001f\u007f]/g, "").trim() || "attachment.bin";
}
function Ue(t, e, r = !1) {
  return { ...e, source: t, ...r ? { sensitive: !0, releaseSensitiveSource: () => Gt(t) } : {} };
}
function Gt(t) {
  t.byteLength && t.fill(0);
}
async function ga(t, e, r = !1) {
  let n = t;
  try {
    if ([208, 207, 17, 224, 161, 177, 26, 225].every((o, a) => t[a] === o)) {
      const o = await import("./cfb-BQ2A5mOp.js").then((c) => c.c), a = o.read(t, { type: "array" }), s = o.find(a, "Ole10Native"), i = s ? void 0 : o.find(a, "Package");
      if (s) {
        const c = new Uint8Array(s.content);
        try {
          ({ payload: n, name: e } = ya(c, e));
        } finally {
          r && Gt(c);
        }
      } else if (i)
        n = new Uint8Array(i.content);
      else {
        const c = o.find(a, "WordDocument") ? "doc" : o.find(a, "Workbook") || o.find(a, "Book") ? "xls" : o.find(a, "PowerPoint Document") ? "ppt" : void 0;
        if (c) return Ue(t, { name: ln(e, c), extension: c }, r);
      }
    }
    return Ue(n, await wa(n, e), r);
  } catch (o) {
    throw r && Gt(n), o;
  } finally {
    r && n !== t && Gt(t);
  }
}
function ya(t, e) {
  const r = new DataView(t.buffer, t.byteOffset, t.byteLength);
  if (t.length < 6) throw new Error("The embedded OLE attachment is truncated.");
  const n = r.getUint32(0, !0);
  if (n > t.length - 4) throw new Error("The embedded OLE attachment is truncated.");
  const o = Math.min(t.length, n + 4);
  let a = 6;
  const s = () => {
    const l = t.indexOf(0, a);
    if (l < a || l >= o) throw new Error("Invalid embedded OLE filename.");
    const d = new TextDecoder().decode(t.subarray(a, l));
    return a = l + 1, d;
  }, i = s();
  if (s(), a += 4, s(), a + 4 > o) throw new Error("The embedded OLE attachment is truncated.");
  const c = r.getUint32(a, !0);
  if (a += 4, c > o - a) throw new Error("The embedded OLE attachment is truncated.");
  return { payload: t.slice(a, a + c), name: xe(i || e) };
}
function ln(t, e) {
  return `${t.replace(/\.[^.]*$/, "")}.${e}`;
}
async function wa(t, e) {
  let r = Jt(e);
  if (r === "bin" || !e.includes(".")) {
    if (new TextDecoder().decode(t.subarray(0, 5)) === "%PDF-") r = "pdf";
    else if (t[0] === 80 && t[1] === 75) {
      const o = await sn(t);
      r = o.has("word/document.xml") ? "docx" : o.has("xl/workbook.xml") ? "xlsx" : o.has("ppt/presentation.xml") ? "pptx" : "zip";
    } else [82, 97, 114, 33, 26, 7].every((o, a) => t[a] === o) ? r = "rar" : [55, 122, 188, 175, 39, 28].every((o, a) => t[a] === o) ? r = "7z" : t[0] === 31 && t[1] === 139 ? r = "gz" : t[0] === 137 && t[1] === 80 && t[2] === 78 && t[3] === 71 ? r = "png" : t[0] === 255 && t[1] === 216 && (r = "jpg");
    r && r !== "bin" && (e = ln(e, r));
  }
  return { name: e, extension: r, size: t.byteLength };
}
const va = { maxVolumes: 256 };
function Oe(t) {
  let e = /^(.*\.part)(\d+)(\.rar)$/i.exec(t);
  if (e) return { format: "rar", kind: "rar-part", key: `${e[1]}*.rar`.toLowerCase(), base: e[1], index: Number(e[2]) - 1, width: e[2].length };
  if (e = /^(.*\.(7z|zip))\.(\d{3,})$/i.exec(t), e) return { format: e[2].toLowerCase(), kind: "numbered", key: `${e[1]}.*`.toLowerCase(), base: e[1], index: Number(e[3]) - 1, width: e[3].length };
  if (e = /^(.*)\.([r-y])(\d{2})$/i.exec(t), e) return { format: "rar", kind: "rar-old", key: `${e[1]}.rar`.toLowerCase(), base: e[1], index: (e[2].toLowerCase().charCodeAt(0) - 114) * 100 + Number(e[3]) + 1, width: 2 };
  if (e = /^(.*)\.rar$/i.exec(t), e) return { format: "rar", kind: "rar-old", key: t.toLowerCase(), base: e[1], index: 0, width: 2 };
  if (e = /^(.*)\.z(\d{2,})$/i.exec(t), e) return { format: "zip", kind: "zip", key: `${e[1]}.zip`.toLowerCase(), base: e[1], index: Number(e[2]) - 1, width: e[2].length };
  if (e = /^(.*)\.zip$/i.exec(t), e) return { format: "zip", kind: "zip", key: t.toLowerCase(), base: e[1], index: 1 / 0, width: 2 };
}
function ue(t) {
  const e = Oe(t);
  return !!(e && (e.kind === "numbered" || e.kind === "rar-part" || !/\.(rar|zip)$/i.test(t)));
}
function ba(t, e) {
  const r = Oe(t);
  if (!r) return;
  const n = e.flatMap((i) => {
    const c = Oe(i.name);
    return c?.key === r.key && c.kind === r.kind ? [{ file: i, info: c }] : [];
  }).sort((i, c) => i.info.index - c.info.index);
  if (!n.length || n.length === 1 && !ue(t)) return;
  if (n.length > va.maxVolumes) throw new Error("Archive contains too many volumes.");
  const o = /* @__PURE__ */ new Set();
  for (const { info: i } of n) {
    if (o.has(i.index)) throw new Error("Duplicate archive volume numbers.");
    if (i.index < 0 || !Number.isSafeInteger(i.index) && !(i.kind === "zip" && i.index === 1 / 0)) throw new Error("Invalid archive volume number.");
    o.add(i.index);
  }
  const a = n.filter((i) => i.info.index !== 1 / 0);
  for (let i = 0; i < a.length; i++)
    if (a[i].info.index !== i)
      throw new Error(`Missing archive volume: ${Fa(r, i)}. Select all parts of the archive.`);
  if (r.kind === "zip" && !n.some((i) => i.info.index === 1 / 0))
    throw new Error(`Missing archive volume: ${r.base}.zip. Select all parts of the archive.`);
  const s = r.kind === "zip" ? n[n.length - 1].file : n[0].file;
  return { format: r.format, primary: s, files: [s, ...n.map((i) => i.file).filter((i) => i !== s)] };
}
function Fa(t, e) {
  return t.kind === "rar-part" ? `${t.base}${String(e + 1).padStart(t.width, "0")}.rar` : t.kind === "numbered" ? `${t.base}.${String(e + 1).padStart(t.width, "0")}` : t.kind === "zip" ? `${t.base}.z${String(e + 1).padStart(t.width, "0")}` : e === 0 ? `${t.base}.rar` : `${t.base}.${String.fromCharCode(114 + Math.floor((e - 1) / 100))}${String((e - 1) % 100).padStart(2, "0")}`;
}
function Ar(t, e, r, n = (o) => Fe.some((a) => a.driverId === t && a.extensions.includes(St(o)))) {
  let o, a;
  return {
    id: t,
    family: e,
    supports: (s) => o ? o.supports(s) : n(s),
    loadDriver() {
      return a ??= Promise.resolve().then(r).then((s) => {
        if (s.id !== t || s.loadDriver) throw new Error(`Invalid lazy preview driver: ${t}.`);
        return o = s, s;
      }).catch((s) => {
        throw a = void 0, s;
      });
    },
    createSession(s, i) {
      if (!o) throw new Error(`Preview driver ${t} must be loaded before creating a session.`);
      return o.createSession(s, i);
    }
  };
}
function Sa() {
  return [
    Ar("pptx", "paged", () => import("./index-BnfWbzYl.js").then(({ createPptxPreviewDriver: t }) => t())),
    ...["image", "text", "html", "media"].map((t) => Ar(
      t,
      t === "media" ? "video" : t,
      () => import("./native-drivers-DifwoUdN.js").then(({ createDefaultNativePreviewDrivers: e }) => e().find((r) => r.id === t))
    ))
  ];
}
let Aa;
class Ea {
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
    const r = this.routes ? da(e, { routes: this.routes }) : (Aa ??= fa())(e);
    return r ? {
      route: r,
      driver: this.drivers.get(r.driverId)
    } : null;
  }
}
function ka(t) {
  return new Ea(t);
}
function Ta(t, e, r, n) {
  const o = t.ownerDocument, a = o.createElement("div");
  a.className = "filens-attachments-shell";
  const s = o.createElement("div");
  s.className = "filens-attachments-document", a.append(s), t.replaceChildren(a);
  const i = n(s), c = e.containerContext ?? Ur(), l = e.translate ?? ((C) => C), d = /* @__PURE__ */ new Map(), u = [], f = /* @__PURE__ */ new Set();
  let m, h, p, v, A, w = [], x, I = !1, j, k = [], E = [];
  const F = () => p ? { ...p.getState(), loading: !1, error: null } : { ...i.getState(), warnings: [...i.getState().warnings, ...k] }, S = (C, N) => {
    for (const T of d.get(C) ?? []) T(N);
  };
  for (const C of ["loading", "rendered", "statechange", "error", "warnings"])
    u.push(i.on(C, (N) => {
      h || S(C, N);
    }));
  const $ = () => {
    const C = h, N = p, T = v;
    h = void 0, p = void 0, v = void 0, C?.controller.abort();
    try {
      w.splice(0).forEach((O) => O());
    } finally {
      try {
        N?.destroy();
      } finally {
        C?.releases.forEach((O) => O()), C?.releases.clear();
      }
    }
    if (T?.remove(), h) return;
    const M = a.classList.contains("filens-attachments-shell--inline-child");
    a.classList.remove("filens-attachments-shell--inline-child"), s.hidden = !1, s.inert = !1, A && (A.hidden = !1, A.inert = !1);
    const P = j;
    if (j = void 0, M && P) {
      const O = m;
      o.defaultView?.requestAnimationFrame(() => {
        if (m !== O || O?.signal.aborted || h || !o.activeElement?.contains(s)) return;
        const B = P.isConnected ? P : o.getElementById(P.id);
        B && s.contains(B) && B.focus({ preventScroll: !0 });
      });
    } else P?.isConnected && P.focus({ preventScroll: !0 });
    S("statechange", F());
  }, b = (C, N) => {
    const T = o.createElement("button");
    return T.type = "button", T.textContent = C, T.addEventListener("click", N), T;
  }, L = async (C, N) => {
    const T = C.source, M = ArrayBuffer.isView(T) && T.buffer instanceof ArrayBuffer ? new Uint8Array(T.buffer, T.byteOffset, T.byteLength) : void 0, P = M ?? new Uint8Array(await Re(T, { signal: N }));
    let O;
    try {
      N?.throwIfAborted(), O = URL.createObjectURL(new Blob([P], { type: C.contentType ?? "application/octet-stream" }));
    } finally {
      !M && C.sensitive && P.fill(0);
    }
    f.add(O);
    const B = o.createElement("a");
    B.href = O, B.download = C.name ?? "attachment.bin", B.click(), setTimeout(() => {
      f.delete(O) && URL.revokeObjectURL(O);
    }, 1e3);
  }, D = async (C, N = !1, T) => {
    const M = m;
    if (!M || M.signal.aborted) return;
    const P = I, O = j ?? T ?? (o.activeElement instanceof HTMLElement ? o.activeElement : void 0);
    if ($(), m !== M || M.signal.aborted || h) return;
    j = O;
    const B = new AbortController(), Y = h = { controller: B, releases: /* @__PURE__ */ new Set() }, q = () => {
      h === Y && $();
    }, rt = M.signal;
    rt.addEventListener("abort", q, { once: !0 }), B.signal.addEventListener("abort", () => rt.removeEventListener("abort", q), { once: !0 });
    const V = () => h === Y && !B.signal.aborted;
    T ? (a.classList.add("filens-attachments-shell--inline-child"), s.inert = !0, A && (A.inert = !0)) : (s.hidden = !0, A && (A.hidden = !0)), v = o.createElement("div"), v.className = "filens-attachment-panel";
    const lt = o.createElement("div");
    lt.className = "filens-attachment-navigation", lt.dataset.previewControls = "";
    const Q = b(l("Back to document"), $), st = o.createElement("span");
    st.textContent = `${x ?? l("Document")} › ${C.name}`, lt.append(Q, st);
    const ot = o.createElement("p");
    ot.className = "filens-attachment-status", ot.setAttribute("role", "status"), ot.textContent = l("Loading preview...");
    const bt = o.createElement("div");
    bt.className = "filens-attachment-preview", v.append(lt, ot, bt), a.append(v);
    const Mt = (J) => {
      if (V()) {
        if (Vt(J) === "password_cancelled") {
          $();
          return;
        }
        ot.hidden = !1, ot.textContent = J.message, ot.setAttribute("role", "alert");
      }
    };
    let _;
    const tt = (J) => {
      const pt = J.releaseSensitiveSource;
      pt && (Y.releases.delete(pt), pt());
    }, gt = async (J) => {
      B.signal.throwIfAborted();
      const pt = await Et(J(B.signal), B.signal, tt);
      return B.signal.aborted && (tt(pt), B.signal.throwIfAborted()), pt.releaseSensitiveSource ? (Y.releases.add(pt.releaseSensitiveSource), { ...pt, sensitive: !0 }) : pt;
    }, lr = async () => {
      if (_) return _;
      try {
        return await gt((J) => C.read(J));
      } catch (J) {
        if (B.signal.throwIfAborted(), Vt(J) || !C.readRaw) throw J;
        return gt((pt) => C.readRaw(pt));
      }
    };
    lt.append(b(l("Download attachment"), () => {
      lr().then(async (J) => {
        try {
          await L(J, B.signal);
        } finally {
          J !== _ && V() && tt(J);
        }
      }).catch(Mt);
    })), lt.append(b(l("Retry"), () => {
      D(C, !1, T);
    })), Q.focus({ preventScroll: !0 });
    try {
      const J = N ? c : To(c);
      if (_ = N ? await lr() : await gt((ht) => C.read(ht)), !V()) return;
      if (!N && _.name && (ue(_.name) || /\.(rar|zip)$/i.test(_.name) && E.some((ht) => ht !== C && (ue(ht.name) || /\.bin$/i.test(ht.name))))) {
        const ht = [{ ..._, name: _.name }];
        for (const dt of E)
          if (!(dt === C || !ue(dt.name) && !/\.(rar|zip|bin)$/i.test(dt.name)))
            try {
              const Ft = await gt((qn) => dt.read(qn));
              Ft.name ? ht.push({ ...Ft, name: Ft.name }) : tt(Ft);
            } catch (Ft) {
              if (B.signal.throwIfAborted(), Vt(Ft) || Ft instanceof Error && /limit/.test(Ft.message)) throw Ft;
            }
        const It = ba(_.name, ht);
        for (const dt of ht)
          (It ? !It.files.includes(dt) : dt !== ht[0]) && tt(dt);
        It && (_ = {
          ...It.primary,
          sensitive: It.files.some((dt) => dt.sensitive),
          archiveVolumes: It.files.slice(1).map((dt) => ({ name: dt.name, source: dt.source }))
        });
      }
      if (st.textContent = `${x ?? l("Document")} › ${_.name ?? C.name}`, N) {
        await L(_, B.signal), V() && $();
        return;
      }
      if (!e.previewerFactory) throw new Error(l("No previewer is configured for this attachment."));
      p = e.previewerFactory(bt, { ...e, containerContext: J }), w = [
        p.on("error", Mt),
        p.on("statechange", () => {
          V() && S("statechange", F());
        }),
        p.on("warnings", (ht) => {
          V() && S("warnings", ht);
        }),
        p.on("rendered", () => {
          V() && S("rendered", F());
        })
      ];
      const { releaseSensitiveSource: pt, ...ur } = _;
      if (await Et(p.preview(P ? { ...ur, sensitive: !0 } : ur), B.signal), !V()) return;
      p.getState().error ? Mt(new Error(p.getState().error)) : ot.hidden = !0, S("statechange", F());
    } catch (J) {
      Mt(J instanceof Error ? J : new Error(String(J))), V() && S("statechange", F());
    }
  };
  function R() {
    const C = A = o.createElement("details");
    C.className = "filens-attachments", C.inert = s.inert, C.dataset.previewControls = "";
    const N = o.createElement("summary");
    return N.textContent = l("Attachments"), C.append(N), a.prepend(C), { details: C, summary: N };
  }
  function U(C, N, T) {
    N.textContent = `${l("Attachments")} (${T.length})`;
    const M = o.createElement("ul");
    for (const P of T) {
      const O = o.createElement("li");
      O.append(
        b(P.name, () => {
          D(P);
        }),
        b(l("Download attachment"), () => {
          D(P, !0);
        })
      ), M.append(O);
    }
    C.append(M);
  }
  function z(C) {
    C !== !!k.length && (k = C ? [l("Some document attachments could not be read.")] : [], S("warnings", F().warnings), S("statechange", F()));
  }
  function X(C) {
    const { details: N, summary: T } = R(), M = o.createElement("div");
    M.setAttribute("role", "status"), N.append(M);
    let P, O = !1;
    const B = async () => {
      if (!N.open || C.aborted || O || P) return;
      const Y = P = new AbortController();
      C.addEventListener("abort", () => Y.abort(), { once: !0, signal: Y.signal }), M.textContent = l("Loading preview...");
      try {
        const q = await Et(i.getAttachments(Y.signal), Y.signal);
        Y.signal.throwIfAborted(), O = !0, E = q, M.remove(), q.length ? U(N, T, q) : N.remove(), z(!1);
      } catch {
        if (Y.signal.aborted) return;
        const q = l("Some document attachments could not be read.");
        M.replaceChildren(q, b(l("Retry"), () => {
          B();
        })), z(!0);
      } finally {
        P === Y && (P = void 0), Y.abort();
      }
    };
    N.addEventListener("toggle", () => {
      N.open ? B() : (P?.abort(), P = void 0);
    }, { signal: C });
  }
  const G = {
    refreshTranslations() {
      i.refreshTranslations?.(), p?.refreshTranslations?.();
    },
    refreshFontLayout() {
      p ? p.refreshFonts?.() : i.refreshFontLayout?.();
    },
    async load(C, N) {
      $(), m?.abort(), A?.remove(), A = void 0, k = [], E = [];
      const T = new AbortController();
      m = T;
      const M = T.signal, P = N.signal, O = () => T.abort();
      P?.addEventListener("abort", O, { once: !0 }), M.addEventListener("abort", () => P?.removeEventListener("abort", O), { once: !0 }), P?.aborted && m.abort(), x = N.descriptor.name, I = !!(N.descriptor.sensitive || N.descriptor.password !== void 0);
      const B = async (q) => N.zipEntries ?? await Re(C, { signal: q }), Y = r === "pptx" || r === "pdf" ? (q, rt) => {
        if (M.aborted || !s.contains(rt)) return;
        if (typeof q != "string") {
          D(q, !1, rt);
          return;
        }
        if (r !== "pptx") return;
        const V = E.find((Q) => Q.id === q), lt = async (Q) => {
          const st = Q ?? M, [ot] = await Sr(await B(st), c, st, q, I);
          if (!ot) throw new Error(l("Some document attachments could not be read."));
          return ot;
        };
        D(V ?? {
          id: q,
          name: xe(q),
          read: async (Q) => (await lt(Q)).read(Q),
          readRaw: async (Q) => (await lt(Q)).readRaw(Q)
        }, !1, rt);
      } : void 0;
      if (await i.load(C, { ...N, signal: M, openAttachment: Y }), M.throwIfAborted(), i.hasAttachments && i.getAttachments && e.virtual !== !1) {
        Et(i.hasAttachments(), M).then((q) => {
          q && !M.aborted && X(M);
        }).catch(() => {
          M.aborted || z(!0);
        });
        return;
      }
      try {
        const q = await Et(i.getAttachments ? i.getAttachments() : ["docx", "xlsx", "pptx"].includes(r) ? Sr(await B(M), c, M, void 0, I) : Promise.resolve([]), M);
        if (M.throwIfAborted(), E = q, !q.length) return;
        const { details: rt, summary: V } = R();
        U(rt, V, q);
      } catch (q) {
        if (M.aborted) throw q;
        z(!0);
      }
    },
    getState: F,
    on(C, N) {
      let T = d.get(C);
      return T || d.set(C, T = /* @__PURE__ */ new Set()), T.add(N), () => T.delete(N);
    },
    destroy() {
      $(), m?.abort(), E = [], u.splice(0).forEach((C) => C()), d.clear(), i.destroy();
      for (const C of f) URL.revokeObjectURL(C);
      f.clear(), a.remove();
    }
  };
  return new Proxy(i, {
    get(C, N) {
      if (N in G) return Reflect.get(G, N);
      const T = p && N in p ? p : C, M = Reflect.get(T, N);
      return typeof M == "function" ? M.bind(T) : M;
    }
  });
}
const Er = [208, 207, 17, 224, 161, 177, 26, 225];
class Je {
  constructor(e, r = {}) {
    this.host = e, this.registry = r.registry ?? ka({
      drivers: r.drivers ?? Sa(),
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
      previewerFactory: r.previewerFactory ?? ((n, o) => new Je(n, {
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
  state = ie();
  async preview(e, r = {}) {
    const n = ++this.requestToken, o = this.activeAbortController, a = typeof AbortController < "u" ? new AbortController() : null;
    this.activeAbortController = a;
    try {
      try {
        this.clearSession();
      } finally {
        o?.abort();
      }
      if (n !== this.requestToken) return;
      let s = kr(e, r);
      if ((!this.previewOptions.containerContext || this.previewOptions.containerContext.depth === 0) && (this.previewOptions.containerContext = Ur()), this.setState({ ...ie(), loading: !0 }), this.emit("loading", this.state), n !== this.requestToken) return;
      let i = 0;
      for (; ; )
        try {
          const c = await ce(
            this.resolveLoadTarget(s, n, a?.signal),
            a?.signal
          );
          if (n !== this.requestToken || !c)
            return;
          if (c.descriptor !== s && s.password !== void 0) {
            const { password: f, ...m } = s;
            s = m;
          }
          const l = c.driver.loadDriver ? await ce(c.driver.loadDriver(), a?.signal) : c.driver;
          if (n !== this.requestToken) return;
          const d = c.route.targetFormat, u = ["docx", "xlsx", "pptx", "pdf"].includes(d) ? Ta(
            this.host,
            this.previewOptions,
            d,
            (f) => l.createSession(f, this.previewOptions)
          ) : l.createSession(this.host, this.previewOptions);
          if (n !== this.requestToken) {
            u.destroy();
            return;
          }
          if (this.activeSession = u, this.bindSession(u, n), n !== this.requestToken || (await ce(u.load(c.descriptor.source, {
            descriptor: c.descriptor,
            route: c.route,
            ...c.zipEntries ? { zipEntries: c.zipEntries } : {},
            signal: a?.signal
          }), a?.signal), n !== this.requestToken))
            return;
          this.setState(this.getState());
          break;
        } catch (c) {
          const l = Vt(c);
          if (n !== this.requestToken || a?.signal.aborted) return;
          if (!l || l === "password_cancelled" || !this.previewOptions.requestPassword) throw c;
          if (this.clearSession(), n !== this.requestToken || (this.setState({ ...ie(), loading: !0 }), this.emit("statechange", this.state), n !== this.requestToken)) return;
          const d = await ce(Promise.resolve(this.previewOptions.requestPassword({
            name: s.name,
            reason: l,
            attempt: ++i,
            signal: a?.signal
          })), a?.signal);
          if (n !== this.requestToken) return;
          if (d === null) throw new Bt("password_cancelled");
          s = { ...s, password: d };
        }
    } catch (s) {
      if (n !== this.requestToken || a?.signal.aborted)
        return;
      const i = s instanceof Error ? s : new Error(String(s)), c = {
        ...this.getState(),
        loading: !1,
        error: i.message
      };
      try {
        this.clearSession();
      } finally {
        a?.abort();
      }
      if (n !== this.requestToken) return;
      this.activeAbortController = null, this.setState(c), this.emit("error", i);
    }
  }
  destroy() {
    const e = ++this.requestToken, r = this.activeAbortController;
    this.activeAbortController = null;
    try {
      this.clearSession();
    } finally {
      r?.abort(), e === this.requestToken && this.setState(ie());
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
      throw new Error(`Unsupported preview format${$a(e)}.`);
    let a = !1, s;
    const { sourceFormat: i } = o.route;
    if (!o.route.conversion?.required && ["docx", "xlsx", "pptx"].includes(i)) {
      const h = e.source, p = typeof h == "string" || h instanceof Blob ? await en(h, { signal: n, sensitive: e.sensitive || e.password !== void 0 }, Er[0]) : await Re(h, { signal: n });
      if (r !== this.requestToken) return null;
      p instanceof Map ? s = p : (e.source = p, a = Er.every((v, A) => p[A] === v));
    }
    if (!o.route.conversion?.required && !a) {
      if (!o.driver)
        throw new Error(`No preview driver registered for ${o.route.driverId} (${Ce(o.route)}).`);
      return {
        descriptor: e,
        driver: o.driver,
        route: o.route,
        zipEntries: s
      };
    }
    if (!this.converter)
      throw new Error(
        `No converter is configured for ${Ce(o.route)}${Pa(o.route)}.`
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
    const u = d || e.sensitive || e.password !== void 0 || a, f = kr(l.source, {
      name: e.name,
      extension: l.format,
      contentType: l.contentType,
      ...u ? { sensitive: !0 } : {}
    }), m = this.registry.resolve(f);
    if (!m?.driver)
      throw new Error(
        `No preview driver registered for converted ${l.format} output (${Ce(o.route)}; expected driver ${o.route.driverId}).`
      );
    return l.warnings?.length && (this.activeConversionWarnings = l.warnings, this.emit("warnings", l.warnings)), {
      descriptor: f,
      driver: m.driver,
      route: m.route
    };
  }
  bindSession(e, r) {
    const n = () => r === this.requestToken && e === this.activeSession, o = (a, s) => {
      if (!n()) return;
      const i = e.on(a, (c) => {
        n() && s(c);
      });
      n() ? this.activeUnsubscribes.push(i) : i();
    };
    o("loading", (a) => this.setStateAndEmit("loading", a)), o("rendered", (a) => this.setStateAndEmit("rendered", a)), o("statechange", (a) => this.setStateAndEmit("statechange", a)), o("warnings", (a) => this.emit("warnings", a)), o("error", (a) => {
      Vt(a) || (this.setState({
        ...this.getState(),
        loading: !1,
        error: a.message
      }), this.emit("error", a));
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
function Ma(t, e) {
  return new Je(t, e);
}
function La(t = []) {
  return [...t, ...Fe];
}
function kr(t, e = {}) {
  if (Ca(t)) {
    const n = e.name ?? t.name;
    return {
      ...t,
      ...e,
      name: n,
      extension: e.extension ?? t.extension ?? Jt(n),
      contentType: e.contentType ?? t.contentType,
      size: e.size ?? t.size
    };
  }
  const r = e.name ?? Na(t);
  return {
    source: t,
    ...e,
    name: r,
    extension: e.extension ?? Jt(r),
    contentType: e.contentType,
    size: e.size ?? Ia(t)
  };
}
function ie() {
  return {
    loading: !1,
    error: null,
    family: "unsupported",
    warnings: [],
    capabilities: {}
  };
}
function Ca(t) {
  return !!(t && typeof t == "object" && "source" in t);
}
function Na(t) {
  if (typeof t == "string")
    return t;
  if (typeof File < "u" && t instanceof File)
    return t.name;
}
function Ia(t) {
  if (t instanceof ArrayBuffer || t instanceof Uint8Array)
    return t.byteLength;
  if (typeof Blob < "u" && t instanceof Blob)
    return t.size;
}
function ce(t, e) {
  return e ? new Promise((r, n) => {
    const o = () => n(Object.assign(new Error("Preview load aborted."), { name: "AbortError" }));
    t.then(
      (a) => {
        e.removeEventListener("abort", o), r(a);
      },
      (a) => {
        e.removeEventListener("abort", o), n(a);
      }
    ), e.aborted ? o() : e.addEventListener("abort", o, { once: !0 });
  }) : t;
}
function $a(t) {
  const e = t.extension ? `.${t.extension}` : void 0, r = t.contentType, o = [t.name, e, r].filter(Boolean);
  return o.length ? ` for ${o.join(" / ")}` : "";
}
function Ce(t) {
  return `${t.sourceFormat} -> ${t.targetFormat}, family ${t.family}, driver ${t.driverId}`;
}
function Pa(t) {
  return t.conversion?.reason ? `: ${t.conversion.reason}` : "";
}
const un = 8 * 1024 * 1024, ja = [1, 1, 1, 0.5, 0, -0.5, -1, -1, -1, -1, -1, -0.5, 0, 0.5, 1, 1], Da = [0, 0.5, 1, 1, 1, 1, 1, 0.5, 0, -0.5, -1, -1, -1, -1, -1, -0.5], Tr = Math.PI / 4, Wt = 2 * Math.PI, Ne = { x: 0, y: 0 };
function et() {
  throw new Error("Invalid SHX font or glyph program.");
}
function Ra(t, e) {
  (!t.length || t.length > un) && et();
  const r = new TextDecoder().decode(t.subarray(0, 25)), n = /^AutoCAD-86 shapes 1\.[01]\r\n\x1a/.test(r), o = r === `AutoCAD-86 unifont 1.0\r
`, a = r === `AutoCAD-86 bigfont 1.0\r
`;
  if (!n && !o && !a) throw new Error("Unsupported SHX file type.");
  const s = new DataView(t.buffer, t.byteOffset, t.byteLength), i = /* @__PURE__ */ new Map(), c = [];
  let l = n ? 24 : 25;
  const d = () => {
    const k = s.getUint16(l, !0);
    return l += 2, k;
  }, u = (k, E, F) => {
    (!E || F > t.length - E || i.has(k)) && et();
    const S = t.subarray(F, F + Math.min(E, 1024)).indexOf(0);
    S < 0 && et(), i.set(k, t.subarray(F + S + 1, F + E));
  };
  if (n) {
    const k = d(), E = d(), F = d();
    let S = l + F * 4;
    for (let $ = 0; $ < F; $++) {
      const b = d(), L = d();
      ($ === 0 && b !== k || $ === F - 1 && b !== E) && et(), u(b, L, S), S += L;
    }
    (t[S] !== 69 || t[S + 1] !== 79 || t[S + 2] !== 70) && et();
  } else if (o) {
    const k = d();
    for (let E = 0; E < k; E++) {
      const F = d(), S = d();
      u(F, S, l), l += S;
    }
    l !== t.length && et();
  } else {
    const k = d(), E = d(), F = d();
    (k !== 8 || F > 256) && et();
    for (let $ = 0; $ < F; $++) {
      const b = d(), L = d();
      (b > L || L > 255) && et(), c.push([b, L]);
    }
    const S = l + E * k;
    S > t.length && et();
    for (let $ = 0; $ < E; $++) {
      const b = d(), L = d(), D = s.getUint32(l, !0);
      l += 4, L && (D < S && et(), u(b, L, D));
    }
  }
  const f = i.get(0);
  (!f || f.length < (o ? 6 : 3) || !f[0]) && et();
  const [m, h, p, v, , A] = f, w = a && f.length >= 5 ? f[3] : 0;
  if (p !== 0 && p !== 2) throw new Error("Unsupported SHX font writing mode.");
  if (o && (v !== 0 || A !== 0))
    throw new Error("Unsupported SHX Unicode font encoding.");
  i.delete(0);
  const x = /* @__PURE__ */ new Map();
  if (!o && e) {
    const k = new TextDecoder(e, { fatal: !0 });
    for (const E of i.keys())
      if (!(E > 255 && (!a || !c.some(([F, S]) => E >> 8 >= F && E >> 8 <= S))))
        try {
          const F = E > 255 ? Uint8Array.of(E >> 8, E & 255) : Uint8Array.of(E), S = k.decode(F);
          [...S].length === 1 && !x.has(S) && x.set(S, E);
        } catch {
        }
  }
  const I = /* @__PURE__ */ new Map(), j = (k, E) => {
    if (!I.has(k) && i.has(k) && E.instructions > 0) {
      let F;
      try {
        F = za(k, i, o, a, w, m, E);
      } catch {
      }
      I.set(k, F);
    }
    return I.get(k);
  };
  return {
    above: m,
    below: h,
    bigFont: a,
    unicode: o,
    encoding: e,
    glyph(k, E) {
      const F = k.codePointAt(0);
      if (F === 32 && !a && !i.has(32))
        return { advance: j(65, E)?.advance || m / 2, strokes: [], bounds: { minX: 0, maxX: 0, minY: 0, maxY: 0 } };
      if (o) return j(F, E) ?? (F === 8960 || F === 216 ? j(8709, E) : void 0);
      const S = F === 176 ? 256 : F === 177 ? 257 : F === 8960 || F === 216 ? 258 : void 0;
      if (!a && S && i.has(S)) return j(S, E);
      const $ = x.get(k) ?? (F < 128 ? F : void 0);
      return $ === void 0 ? void 0 : j($, E);
    }
  };
}
function za(t, e, r, n, o, a, s) {
  let i = Ne, c = 1, l = !0, d = 0, u = Ne, f = 1, m = 1, h = [];
  const p = [], v = { minX: 0, minY: 0, maxX: 0, maxY: 0 }, A = ({ x: F, y: S }) => {
    (!Number.isFinite(F + S) || Math.max(Math.abs(F), Math.abs(S)) > 1e6) && et();
  }, w = (F) => {
    A(F), v.minX = Math.min(v.minX, F.x), v.minY = Math.min(v.minY, F.y), v.maxX = Math.max(v.maxX, F.x), v.maxY = Math.max(v.maxY, F.y);
  }, x = (F) => ({ x: u.x + F.x * f, y: u.y + F.y * m }), I = (F, S, $) => {
    if (A(F), l) {
      const b = x(i), L = x(F);
      w(b), w(L), p.push({ start: b, end: L, radii: S === void 0 ? void 0 : { x: S * f, y: S * m }, sweep: $ });
    }
    i = F;
  }, j = (F, S, $, b, L) => {
    if ((!(S > 0 && S * Math.max(1, f, m) <= 1e6) || Math.abs(b) > Wt + 1e-9) && et(), !b) return;
    const D = (R) => ({ x: F.x + S * Math.cos(R), y: F.y + S * Math.sin(R) });
    if (l)
      for (let R = 0; R < 4; R++) {
        const U = R * Math.PI / 2;
        (Math.sign(b) * (U - $) % Wt + Wt) % Wt <= Math.abs(b) && w(x(D(U)));
      }
    if (Math.abs(b) >= Wt - 1e-9) {
      const R = L ?? i;
      I(D($ + b / 2), S, b / 2), I(R, S, b / 2);
    } else
      I(L ?? D($ + b), S, b);
  }, k = (F, S, $ = 0) => {
    const b = F * c, L = S * c, D = { x: i.x + b, y: i.y + L };
    if (!$ || !l || !b && !L) {
      I(D);
      return;
    }
    const R = $ / 127, U = (1 - R * R) / (4 * R), z = { x: i.x + b / 2 - L * U, y: i.y + L / 2 + b * U };
    j(
      z,
      Math.hypot(b, L) * (1 + R * R) / (4 * Math.abs(R)),
      Math.atan2(i.y - z.y, i.x - z.x),
      4 * Math.atan(R),
      D
    );
  }, E = (F, S) => {
    const $ = e.get(F);
    (!$ || S > 16) && et();
    let b = 0, L = !1;
    const D = () => ((b >= $.length || ++d > 8192 || --s.instructions < 0) && et(), $[b++]), R = () => D() << 24 >> 24;
    for (; ; ) {
      const U = D();
      if (!U) return;
      const z = !L;
      if (L = !1, U > 15) {
        z && k(ja[U & 15] * (U >> 4), Da[U & 15] * (U >> 4));
        continue;
      }
      switch (U) {
        case 1:
        case 2:
          z && (l = U === 1);
          break;
        case 3:
        case 4: {
          const X = D();
          z && (c = U === 3 ? c / X : c * X, c >= 1e-9 && c <= 1e6 || et());
          break;
        }
        case 5:
          z && (h.length >= 32 && et(), h.push(i));
          break;
        case 6:
          z && (i = h.pop() ?? et());
          break;
        case 7: {
          const X = D(), G = r ? X * 256 + D() : X;
          if (n && G === 0) {
            const C = D() * 256 + D(), N = R(), T = R(), M = D(), P = D();
            if (!z) break;
            (!o || !M || !P) && et();
            const O = { point: i, scale: c, penDown: l, stack: h, origin: u, scaleX: f, scaleY: m };
            u = x({ x: i.x + N * c, y: i.y + T * c }), f *= M * c / o, m *= P * c / a, i = Ne, c = 1, h = [], E(C, S + 1), { point: i, scale: c, penDown: l, stack: h, origin: u, scaleX: f, scaleY: m } = O;
          } else z && E(G, S + 1);
          break;
        }
        case 8:
        case 9:
        case 12:
        case 13: {
          const X = U === 9 || U === 13;
          do {
            const G = R(), C = R();
            if (X && !G && !C) break;
            const N = U >= 12 ? R() : 0;
            z && k(G, C, N);
          } while (X);
          break;
        }
        case 10:
        case 11: {
          const X = U === 11, G = X ? D() / 256 : 0, C = X ? (D() || 256) / 256 : 1, N = (X ? D() * 256 + D() : D()) * c, T = D();
          if (z) {
            const M = T & 128 ? -1 : 1, P = T >> 4 & 7, O = T & 15 || 8, B = (P + G * M) * Tr, Y = (O - 1 + C - G) * M * Tr;
            j({ x: i.x - N * Math.cos(B), y: i.y - N * Math.sin(B) }, N, B, Y);
          }
          break;
        }
        case 14:
          L = z;
          break;
        default:
          z && et();
      }
    }
  };
  return E(t, 0), { strokes: p, bounds: v, advance: i.x };
}
function Ba(t, e, r, n, o, a, s) {
  const i = [], c = /* @__PURE__ */ new Set(), l = e ? e.below / e.above : r ? r.below / r.above : 0, d = n * Math.max(1.2, 1 + l), u = n * l + (t.length - 1) * d, f = a === "top" ? n : a === "middle" ? (n - u) / 2 : a === "bottom" ? -u : 0, m = { minX: 0, minY: 0, maxX: 0, maxY: 0 }, h = (v) => String(+v.toPrecision(11));
  let p = 0;
  for (const [v, A] of t.entries()) {
    const w = [];
    let x = 0;
    for (const k of A) {
      if (++p > 4096) return;
      const E = e?.unicode || !r || k.codePointAt(0) < 128 ? e : r, F = E === e ? r : e;
      let S = E, $ = S?.glyph(k, s);
      if ($ || (S = F, $ = S?.glyph(k, s)), !S || !$ || (c.add(S), (s.strokes -= Math.max($.strokes.length, 1)) < 0)) return;
      const b = n / S.above;
      w.push({ x, scale: b, glyph: $ }), x += $.advance * b;
    }
    const I = o === "right" ? -x : o === "center" ? -x / 2 : 0, j = f + v * d;
    for (const { x: k, scale: E, glyph: F } of w) {
      const S = k + I, $ = (L) => `${h(S + L.x * E)} ${h(j - L.y * E)}`;
      let b;
      for (const L of F.strokes)
        (!b || L.start.x !== b.x || L.start.y !== b.y) && i.push(`M${$(L.start)}`), L.radii && L.sweep ? i.push(`A${h(L.radii.x * E)} ${h(L.radii.y * E)} 0 ${Math.abs(L.sweep) > Math.PI ? 1 : 0} ${L.sweep < 0 ? 1 : 0} ${$(L.end)}`) : i.push(`L${$(L.end)}`), b = L.end;
      m.minX = Math.min(m.minX, S + F.bounds.minX * E, S + F.advance * E), m.maxX = Math.max(m.maxX, S + F.bounds.maxX * E, S + F.advance * E), m.minY = Math.min(m.minY, j - F.bounds.maxY * E), m.maxY = Math.max(m.maxY, j - F.bounds.minY * E);
    }
  }
  return { path: i.join(""), bounds: m, fonts: c };
}
const dn = ["gbr", "ger", "gtl", "gbl", "gts", "gbs", "gto", "gbo", "gtp", "gbp", "gko", "gm1"], fn = ["drl", "xln"];
function Qe(t) {
  if (dn.includes(t)) return "gerber";
  if (fn.includes(t)) return "drill";
  if (t === "kicad_pcb") return "kicad";
}
const Ua = [
  {
    extensions: ["cad-json"],
    family: "cad",
    driverId: "cad",
    targetFormat: "cad-json",
    contentTypes: ["application/vnd.filens.cad+json"]
  },
  {
    extensions: ["dxf"],
    family: "cad",
    driverId: "cad",
    targetFormat: "dxf",
    contentTypes: ["image/vnd.dxf", "application/dxf", "application/x-dxf"]
  },
  {
    extensions: dn,
    family: "cad",
    driverId: "cad",
    targetFormat: "gbr",
    contentTypes: ["application/vnd.gerber"]
  },
  {
    extensions: fn,
    family: "cad",
    driverId: "cad"
  },
  {
    extensions: ["kicad_pcb"],
    family: "cad",
    driverId: "cad"
  }
];
function Oa(t = La()) {
  return [
    ...Ua,
    ...t.filter((e) => !e.extensions.some((r) => r === "dxf" || r === "cad-json" || Qe(r)))
  ];
}
const jt = "#223245";
class _a {
  constructor(e, r = {}) {
    this.host = e, this.options = r, this.root = document.createElement("div"), this.root.className = "cadv-preview", this.host.replaceChildren(this.root), this.state = {
      loading: !1,
      error: null,
      family: "cad",
      warnings: [],
      capabilities: {
        zoom: !0,
        fit: !0,
        pan: !0,
        fullscreen: !0,
        layers: !0,
        metadata: !0
      },
      scale: this.options.initialScale ?? 1,
      layers: [],
      activeLayerIds: []
    }, this.fontLoading = Eo(this, e.ownerDocument, r);
  }
  listeners = {
    loading: /* @__PURE__ */ new Set(),
    rendered: /* @__PURE__ */ new Set(),
    error: /* @__PURE__ */ new Set(),
    statechange: /* @__PURE__ */ new Set(),
    warnings: /* @__PURE__ */ new Set()
  };
  root;
  canvas = null;
  canvasResizeObserver;
  drawing = null;
  panX = 0;
  panY = 0;
  state;
  loadController = null;
  resourceUrls = /* @__PURE__ */ new Set();
  layerElements = /* @__PURE__ */ new Map();
  knownLayers = /* @__PURE__ */ new Set();
  appliedLayers = /* @__PURE__ */ new Set();
  fontLoading;
  fontReferences = [];
  async load(e, r) {
    this.stopLoad(), this.fontLoading.reset(r.signal, r.route?.targetFormat ?? r.descriptor.extension ?? "dxf");
    const n = new AbortController();
    this.loadController = n;
    const o = n.signal, a = this.resourceUrls = /* @__PURE__ */ new Set(), s = () => n.abort();
    o.addEventListener("abort", () => {
      r.signal?.removeEventListener("abort", s), this.loadController === n && (this.stopLoad(), this.state.loading = !1, this.emit("statechange", this.state));
    }, { once: !0 }), r.signal?.addEventListener("abort", s, { once: !0 }), this.state = {
      ...this.state,
      loading: !0,
      error: null,
      title: r.descriptor.name,
      warnings: [],
      fonts: []
    }, this.emit("loading", this.state), this.emit("statechange", this.state);
    try {
      r.signal?.aborted && n.abort(), wt(o);
      const i = Xn(r.route?.sourceFormat || r.descriptor.extension || r.route?.targetFormat), c = Qe(i);
      if (c) {
        const { loadFabrication: l } = await import("./fabrication-client-Bw4Dj8K5.js"), d = this.host.ownerDocument, u = await l(e, c, d, o);
        wt(o);
        const f = d.createElementNS("http://www.w3.org/2000/svg", "svg");
        f.classList.add("cadv-canvas", "cadv-fabrication"), f.setAttribute("role", "img"), f.setAttribute("aria-label", r.descriptor.name ?? i);
        const [m, h] = "origin" in u ? u.origin : [0, 0];
        f.setAttribute("viewBox", `${m} ${h} ${u.width} ${u.height}`), f.setAttribute("data-units", u.units);
        const p = "layers" in u ? u.layers.map(({ svg: A, ...w }) => w) : [], v = p.filter((A) => A.visible).map((A) => A.id);
        this.knownLayers = new Set(p.map((A) => A.id));
        for (const A of "layers" in u ? u.layers : [{ id: "", svg: u.svg }]) {
          const w = URL.createObjectURL(new Blob([A.svg], { type: "image/svg+xml" }));
          a.add(w);
          const x = d.createElementNS("http://www.w3.org/2000/svg", "image");
          x.setAttribute("href", w), x.setAttribute("width", String(u.width)), x.setAttribute("height", String(u.height)), A.id && (x.setAttribute("x", String(m)), x.setAttribute("y", String(h)), x.dataset.layer = A.id, this.layerElements.set(A.id, [x])), f.append(x);
        }
        this.state = {
          ...this.state,
          loading: !1,
          warnings: u.warnings,
          layers: p,
          activeLayerIds: v,
          capabilities: { ...this.state.capabilities, layers: !!p.length }
        }, this.mount(f), this.applyLayerVisibility(!0);
      } else
        await this.loadCadDrawing(e, i, a, o);
      Lo(this.root, {
        getScale: () => this.state.scale,
        setScale: (l) => this.setScale(l),
        pan: (l, d) => this.pan(l, d),
        signal: o
      }), this.state.warnings.length && this.emit("warnings", this.state.warnings), this.emit("rendered", this.state), this.emit("statechange", this.state);
    } catch (i) {
      if (o.aborted) {
        r.signal?.aborted && wt(o);
        return;
      }
      this.stopLoad();
      const c = i instanceof Error ? i : new Error(String(i));
      throw this.state.loading = !1, this.state.error = c.message, this.emit("error", c), this.emit("statechange", this.state), c;
    }
  }
  async loadCadDrawing(e, r, n, o) {
    if (r !== "dxf" && r !== "cad-json")
      throw new Error(`CAD preview supports DXF, native CAD models, Gerber, Excellon and KiCad PCB, got ${r || "unknown"}.`);
    const a = await wi(e, r, o);
    wt(o);
    const s = r === "cad-json" ? qa(a) : Ya(a), i = await fi(
      s,
      this.options.resourceResolver,
      r,
      n,
      o
    );
    wt(o);
    const c = gi(i, this.options.fontResolver, r), l = this.options.resourceResolver ? await pi(i, c, this.options.resourceResolver, r, o) : c;
    wt(o), this.fontReferences = xi(i, l);
    const d = Ye(this.fontReferences, this.host.ownerDocument), u = me(d.fonts.filter((m) => m.status !== "unsupported")), f = l.layerStyles.length ? l.layerStyles.filter((m) => m.visible).map((m) => m.name) : l.layers;
    this.state = {
      ...this.state,
      loading: !1,
      error: null,
      capabilities: { ...this.state.capabilities, layers: !0 },
      warnings: [.../* @__PURE__ */ new Set([...l.warnings, ...u])],
      fonts: [...l.shxFonts ?? [], ...d.fonts],
      layers: ci(l),
      activeLayerIds: f
    }, this.render(l);
  }
  destroy() {
    this.fontLoading.destroy(), this.stopLoad(), this.state.loading = !1, this.root.parentElement === this.host && this.host.replaceChildren();
    for (const e of Object.values(this.listeners)) e.clear();
  }
  stopLoad() {
    this.fontReferences = [];
    const e = this.loadController;
    this.loadController = null, e?.abort(), this.canvasResizeObserver?.disconnect(), this.root.replaceChildren(), this.canvas = null, this.drawing = null, this.layerElements.clear(), this.knownLayers.clear(), this.appliedLayers.clear(), this.panX = 0, this.panY = 0, this.state.layers = [], this.state.activeLayerIds = [], this.state.fonts = [];
    for (const r of this.resourceUrls) URL.revokeObjectURL(r);
    this.resourceUrls.clear();
  }
  getState() {
    return {
      ...this.state,
      warnings: [...this.state.warnings],
      fonts: this.state.fonts?.map((e) => ({ ...e, classification: e.classification ? { ...e.classification } : void 0 })),
      layers: [...this.state.layers ?? []],
      activeLayerIds: [...this.state.activeLayerIds ?? []]
    };
  }
  getFontReferences() {
    return this.fontReferences;
  }
  refreshFontLayout() {
    this.fontLoading.refresh();
  }
  refreshFonts(e) {
    if (!this.drawing || this.loadController?.signal.aborted) return;
    for (const n of this.drawing.entities) {
      if (n.type !== "text" || this.drawing.shxPaths?.has(n)) continue;
      const o = this.fontReferences.findIndex((i) => i.styleName === n.styleName && (i.resolvedFontFamily ?? i.fontFamily) === n.fontFamily), a = e.references[o], s = a?.resolvedFontFamily ?? a?.fontFamily;
      s && (n.fontFamily = s);
    }
    this.fontReferences = e.references;
    const r = ko(e, this.host.ownerDocument);
    this.state.fonts = [...this.drawing.shxFonts ?? [], ...r.fonts], this.state.warnings = [.../* @__PURE__ */ new Set([...this.drawing.warnings, ...me(r.fonts.filter((n) => n.status !== "unsupported")), ...e.warnings])], (e.loaded.length || e.relayout) && (this.render(this.drawing), this.applyLayerVisibility(!0)), this.emit("warnings", this.state.warnings), this.emit("rendered", this.getState()), this.emit("statechange", this.getState());
  }
  setScale(e) {
    this.state = {
      ...this.state,
      scale: Math.max(0.1, Math.min(e, 8))
    }, this.applyTransform(), this.updateDefaultStrokeWidth(), this.emit("statechange", this.state);
  }
  fit() {
    this.panX = 0, this.panY = 0, this.setScale(1);
  }
  pan(e, r) {
    this.panX += e, this.panY += r, this.applyTransform(), this.emit("statechange", this.state);
  }
  setActiveLayers(e) {
    const r = new Set(e.filter((n) => this.knownLayers.has(n)));
    this.state = {
      ...this.state,
      activeLayerIds: [...r]
    }, this.applyLayerVisibility(), this.emit("statechange", this.state);
  }
  toggleLayer(e, r) {
    if (!this.knownLayers.has(e))
      return;
    const n = new Set(this.state.activeLayerIds ?? []);
    r ?? !n.has(e) ? n.add(e) : n.delete(e), this.setActiveLayers([...n]);
  }
  async fullscreen() {
    await this.root.requestFullscreen?.();
  }
  on(e, r) {
    return this.listeners[e].add(r), () => {
      this.listeners[e].delete(r);
    };
  }
  render(e) {
    this.drawing = e, this.knownLayers = new Set(e.layers), this.layerElements.clear();
    const r = As(e, this.layerElements);
    this.appliedLayers = new Set(this.state.activeLayerIds), this.mount(r), this.updateDefaultStrokeWidth(), typeof ResizeObserver < "u" && (this.canvasResizeObserver ??= new ResizeObserver(() => this.updateDefaultStrokeWidth()), this.canvasResizeObserver.observe(r));
  }
  mount(e) {
    const r = document.createElement("div");
    r.className = "cadv-stage", this.canvas = e, r.appendChild(e), this.canvasResizeObserver?.disconnect(), this.root.replaceChildren(r), this.applyTransform();
  }
  applyLayerVisibility(e = !1) {
    if (!this.canvas)
      return;
    const r = new Set(this.state.activeLayerIds ?? []);
    for (const [n, o] of this.layerElements)
      if (!(!e && r.has(n) === this.appliedLayers.has(n)))
        for (const a of o) {
          const i = a.getAttribute("data-entity-visible") !== "false" && (!n || r.has(n));
          i ? a.removeAttribute("display") : a.setAttribute("display", "none"), a.setAttribute("data-layer-visible", i ? "true" : "false");
        }
    this.appliedLayers = r;
  }
  updateDefaultStrokeWidth() {
    const e = this.canvas, r = e?.getScreenCTM?.();
    if (!e || !r) return;
    const n = Math.hypot(r.a, r.b);
    n > 0 && e.setAttribute("stroke-width", String(1 / n));
  }
  applyTransform() {
    this.canvas && (this.canvas.style.transform = `translate(${this.panX}px, ${this.panY}px) scale(${this.state.scale})`);
  }
  emit(e, r) {
    for (const n of this.listeners[e])
      n(r);
  }
}
function Xa() {
  return {
    id: "cad",
    family: "cad",
    supports: (t) => {
      const e = Xn(t);
      return e === "dxf" || e === "cad-json" || !!Qe(e);
    },
    createSession: (t, e) => new _a(t, e)
  };
}
function qa(t) {
  const e = JSON.parse(t);
  if (e.schema_version !== 1 || !["dwg", "dgn_v7", "dgn_v8"].includes(e.source?.format) || !Array.isArray(e.models) || !Array.isArray(e.blocks) || !Array.isArray(e.layers))
    throw new Error("Invalid CAD drawing model.");
  const r = [], n = new Map(e.text_styles.map((p) => [mt(p.name), {
    name: p.name,
    fontFile: p.font ?? void 0,
    bigFontFile: typeof p.props?.["dwg.big_font"] == "string" ? p.props["dwg.big_font"] : void 0,
    vertical: p.props?.["dwg.vertical"] === !0,
    fontFamily: p.font && !Ee(p.font) ? _n(p.font) : void 0
  }])), o = new Map(e.blocks.map((p) => [p.name, p])), a = /* @__PURE__ */ new Map(), s = /* @__PURE__ */ new Set();
  let i = 5e5;
  const c = (p, v = [], A = 0) => {
    if (A > 32) throw new Error("CAD block nesting exceeds the 32 level preview limit.");
    const w = [];
    for (const x of p) {
      if (--i < 0) throw new Error("CAD drawing exceeds the 500,000 entity preview limit.");
      const I = x.kind, j = Mr(x);
      if (I.type === "insert" || I.type === "dimension" && I.block) {
        const k = I.block, E = o.get(k);
        if (!E || v.includes(k)) {
          if (r.push(`${e.source.format === "dwg" ? "DWG" : "DGN"} block "${k}" is missing or cyclic; skipped.`), v.includes(k)) for (const S of v) s.add(S);
          if (I.type === "dimension")
            for (const S of Lr(x, n, r)) w.push({ ...j, ...S });
          continue;
        }
        let F = a.get(k);
        if (F || (F = c(E.entities, [...v, k], A + 1), s.has(k) || a.set(k, F)), I.type === "dimension") {
          if (i -= Math.max(0, F.length - 1), i < 0) throw new Error("CAD dimensions exceed the preview limit.");
          for (const S of F) w.push(Rt(S, j));
        } else {
          const S = I.rows * I.columns;
          if (!Number.isSafeInteger(I.rows) || !Number.isSafeInteger(I.columns) || I.rows < 1 || I.columns < 1 || !Number.isSafeInteger(S) || S > i || S * F.length > i) throw new Error("CAD INSERT array exceeds the preview limit.");
          i -= S * F.length;
          const $ = {
            ...j,
            point: I.position,
            scaleX: I.scale.x,
            scaleY: I.scale.y,
            rotation: vt(I.rotation),
            columns: I.columns,
            rows: I.rows,
            columnSpacing: I.column_spacing,
            rowSpacing: I.row_spacing
          };
          for (let b = 0; b < $.rows; b++) for (let L = 0; L < $.columns; L++) {
            const D = {
              blockBasePoint: E.base_point,
              insertionPoint: tr($, L, b),
              scaleX: $.scaleX,
              scaleY: $.scaleY,
              rotation: $.rotation
            };
            for (const R of F) w.push(Rt(er(R, D), $));
          }
        }
      } else if (I.type === "group")
        for (const k of c(I.children, v, A + 1)) w.push(Rt(k, j));
      else {
        if (I.type === "mesh" && (i -= Math.max(0, I.faces.length - 1), i < 0))
          throw new Error("CAD mesh exceeds the preview limit.");
        for (const k of Lr(x, n, r)) w.push({ ...j, ...k });
      }
      for (const k of x.attributes) {
        if (k.invisible || !k.position || !k.display) continue;
        if (--i < 0) throw new Error("CAD attributes exceed the preview limit.");
        const E = k.display;
        w.push({ ...j, ...mn({
          type: "text",
          position: k.position,
          value: k.value,
          height: E.height,
          rotation: E.rotation,
          width_factor: 1,
          oblique: 0,
          style: E.style,
          halign: E.halign,
          valign: E.valign
        }, n), layer: k.layer ?? j.layer });
      }
    }
    return w;
  }, l = c(e.models.flatMap((p) => p.entities)), d = new Map(e.linetypes.map((p) => [ne(p.name), {
    name: p.name,
    description: p.description ?? void 0,
    pattern: p.pattern
  }])), u = e.layers.map((p) => {
    const v = Mr(p);
    return {
      name: p.name,
      colorIndex: v.colorIndex,
      trueColor: v.trueColor,
      color: v.trueColor ?? sr(v.colorIndex),
      lineType: v.lineType,
      lineWeight: v.lineWeight,
      lineTypePattern: Un(v.lineType, d),
      visible: p.visible && !p.frozen,
      frozen: p.frozen,
      locked: p.locked
    };
  }), f = new Map(u.map((p) => [Ot(p.name), p])), m = Bn(l, f, d), h = gn(e.source.codepage ?? void 0);
  return {
    entities: m,
    bounds: $n(m),
    header: { units: { name: e.units.unit }, ...h ? { textEncoding: h } : {} },
    layers: On([...u.map((p) => p.name), ...l.map((p) => p.layer).filter((p) => !!p)]),
    layerStyles: u,
    lineTypes: [...d.values()],
    textStyles: [...n.values()],
    warnings: ae([
      ...r,
      ...e.warnings.filter((p) => !/ (?:RAY|XLINE) entities mapped to Unknown$/.test(p.message)).map((p) => p.message),
      ...Tt(m, n)
    ])
  };
}
function Mr(t) {
  const e = t.color, r = t.props["dgn.color_index"] === 0 && e.type === "rgb" && e.r === 255 && e.g === 255 && e.b === 255;
  return {
    layer: t.layer ?? void 0,
    colorIndex: r ? 7 : e.type === "aci" ? e.index : e.type === "by_block" ? 0 : void 0,
    trueColor: e.type === "rgb" && !r ? _t(e.r << 16 | e.g << 8 | e.b) : void 0,
    entityVisible: t.visible,
    lineType: re(t.linetype ?? void 0),
    lineWeight: t.lineweight.type === "millimeters" ? oe(t.lineweight.value * 100) : void 0,
    lineTypeScale: typeof t.props["dwg.linetype_scale"] == "number" ? t.props["dwg.linetype_scale"] : void 0
  };
}
function vt(t) {
  return t * 180 / Math.PI;
}
function mn(t, e) {
  const r = e.get(mt(t.style ?? "STANDARD")), n = t.type === "text" ? t.halign : t.attachment.split("_")[1], o = t.type === "text" ? t.valign : t.attachment.split("_")[0];
  return {
    type: "text",
    point: t.position,
    value: t.type === "m_text" ? t.plain : te(t.value),
    height: t.height,
    rotation: vt(t.rotation),
    widthFactor: t.type === "text" ? t.width_factor : 1,
    obliqueAngle: t.type === "text" ? vt(t.oblique) : 0,
    horizontalAlign: n === "right" ? "right" : n === "center" ? "center" : "left",
    verticalAlign: o === "top" ? "top" : o === "middle" ? "middle" : o === "bottom" ? "bottom" : "baseline",
    styleName: t.style ?? r?.name,
    fontFile: r?.fontFile,
    fontFamily: r?.fontFamily
  };
}
function Lr(t, e, r) {
  const n = t.kind, o = t.props["dgn.color_index"];
  switch (t.color.type === "by_layer" && typeof o == "number" && o >= 256 && o < 4294967294 && !r.includes("Some extended DGN colors use their layer colors.") && r.push("Some extended DGN colors use their layer colors."), n.type) {
    case "point":
      return [{ type: "point", point: n.position }];
    case "line":
      return [{ type: "line", start: n.start, end: n.end }];
    case "circle":
      return [{ type: "circle", center: n.center, radius: n.radius }];
    case "arc":
      return [{
        type: "arc",
        center: n.center,
        radius: n.radius,
        startAngle: n.normal.z < 0 ? 180 - vt(n.end_angle) : vt(n.start_angle),
        endAngle: n.normal.z < 0 ? 180 - vt(n.start_angle) : vt(n.end_angle)
      }];
    case "ellipse":
      return [{
        type: "ellipse",
        center: n.center,
        majorAxis: n.major_axis,
        ratio: n.ratio,
        startParameter: n.normal.z < 0 ? -n.end_param : n.start_param,
        endParameter: n.normal.z < 0 ? -n.start_param : n.end_param
      }];
    case "polyline": {
      const a = t.props["dgn.fill_color"], s = t.color, i = n.closed && typeof a == "number" && a === t.props["dgn.color_index"] && s.type === "rgb" ? _t(s.r << 16 | s.g << 8 | s.b) : void 0;
      return typeof a == "number" && !i && !r.includes("Some DGN fill colors are unavailable.") && r.push("Some DGN fill colors are unavailable."), [{
        type: "polyline",
        points: n.vertices.map((c) => c.position),
        closed: n.closed,
        ...i ? { fillColor: i } : {},
        bulges: n.vertices.map((c) => c.bulge * (n.normal.z < 0 ? -1 : 1)),
        strokeWidth: ar(void 0, n.vertices.map((c) => ge(c.start_width, c.end_width)))
      }];
    }
    case "spline":
      return [{ type: "spline", points: n.fit_points.length >= 2 ? n.fit_points : n.control_points, degree: n.degree, closed: n.closed }];
    case "text":
    case "m_text":
      return [mn(n, e)];
    case "face":
      return [{ type: "face", points: n.points }];
    case "leader":
      return [{ type: "polyline", points: n.vertices, closed: !1 }];
    case "hatch":
      return [{
        type: "hatch",
        solid: n.solid,
        patternName: n.pattern ?? void 0,
        loops: n.loops.map((a) => or(a.edges.flatMap(Wa))).filter((a) => a.length >= 3)
      }];
    case "mesh":
      return n.faces.map((a) => ({ type: "face", points: a.map((s) => n.vertices[s]).filter((s) => !!s) }));
    case "image": {
      const [a, s] = n.size_px ?? [1, 1];
      return [{
        type: "image",
        point: n.position,
        source: n.path ?? void 0,
        width: a,
        height: s,
        uVector: { x: n.u_vector.x / a, y: n.u_vector.y / a },
        vVector: { x: n.v_vector.x / s, y: n.v_vector.y / s }
      }];
    }
    case "dimension": {
      const [a, s] = n.points.slice(-2);
      return !a || !s ? [] : [{
        type: "dimension",
        start: a,
        end: s,
        textPoint: n.text_position ?? In(a, s),
        text: n.text && n.text !== "<>" ? te(n.text) : Pn(n.measurement ?? kt(a, s)),
        height: Math.max(kt(a, s) * 0.08, 1)
      }];
    }
    case "unknown": {
      if (n.type_name === "dwg.ATTDEF") {
        const i = Number(t.props["dwg.flags"]);
        if (!(i & 2) || i & 1) return [];
        const c = t.props["dwg.insertion_point"], l = t.props["dwg.default"];
        return Array.isArray(c) && c.length >= 2 && c.slice(0, 2).every(Number.isFinite) && typeof l == "string" && l ? [{
          type: "text",
          point: { x: c[0], y: c[1] },
          value: te(l),
          height: Number(t.props["dwg.height"]) || 1,
          rotation: 0,
          widthFactor: 1,
          obliqueAngle: 0,
          horizontalAlign: "left",
          verticalAlign: "baseline"
        }] : [];
      }
      const a = t.props["dwg.point"], s = t.props["dwg.direction"];
      return ["dwg.RAY", "dwg.XLINE"].includes(n.type_name) && Array.isArray(a) && Array.isArray(s) && a.length >= 2 && s.length >= 2 && a.slice(0, 2).every(Number.isFinite) && s.slice(0, 2).every(Number.isFinite) ? [{
        type: "construction-line",
        point: { x: a[0], y: a[1] },
        direction: { x: s[0], y: s[1] },
        ray: n.type_name === "dwg.RAY"
      }] : (r.push(`DWG ${n.type_name.replace(/^dwg\./, "")} is not supported in the 2D preview; skipped.`), []);
    }
    default:
      return [];
  }
}
function Wa(t) {
  switch (t.type) {
    case "line":
      return [t.start, t.end];
    case "arc":
      return kn(t.center, t.radius, vt(t.start_angle), vt(t.end_angle), t.ccw);
    case "ellipse":
      return Tn(t.center, t.major_axis, t.ratio, vt(t.start_param), vt(t.end_param), t.ccw);
    case "spline":
      return Mn(t.control_points, !1, t.degree);
    case "polyline":
      return rr({
        points: t.vertices.map((e) => e.position),
        bulges: t.vertices.map((e) => e.bulge),
        closed: t.closed
      });
  }
}
function Ya(t) {
  const e = pn(hn(t)), r = e.get("HEADER") ?? [], n = e.get("TABLES") ?? [], o = Va(r), a = xn(r), s = ui(n), i = oi(e.get("OBJECTS") ?? []), c = ri(n), l = si(n, c), d = [], u = [], f = xs(e.get("BLOCKS") ?? [], s, u, i), m = e.get("ENTITIES") ?? [];
  let h = !1, p = 0;
  for (; p < m.length; ) {
    const w = m[p];
    if (w.code === 0 && w.value === "SECTION" && m[p + 1]?.code === 2 && m[p + 1]?.value === "ENTITIES") {
      h = !0, p += 2;
      continue;
    }
    if (w.code === 0 && w.value === "ENDSEC") {
      h = !1, p += 1;
      continue;
    }
    if (!h || w.code !== 0) {
      p += 1;
      continue;
    }
    const x = Qt(m, p);
    if (x.type === "POLYLINE") {
      const j = bn(m, p);
      j.entity && d.push(j.entity), p = j.nextIndex;
      continue;
    }
    if (x.type === "INSERT" || x.type === "MINSERT") {
      const j = Fn(x.type, x.values);
      if (j)
        for (const k of Fs(j, f, u)) d.push(k);
      p = x.nextIndex;
      continue;
    }
    if (x.type === "DIMENSION") {
      const j = vs(x.values);
      if (j?.blockName && f.has(Xt(j.blockName)))
        for (const k of Ss(j, f, u)) d.push(k);
      else {
        const k = bs(x.values);
        k && d.push(k), j?.blockName && !k && u.push(`DXF DIMENSION references missing block "${j.blockName}"; skipped.`);
      }
      p = x.nextIndex;
      continue;
    }
    const I = yn(x.type, x.values, s, i);
    I && d.push(I), p = x.nextIndex;
  }
  const v = Bn(d, l, c, a.lineTypeScale), A = $n(v, o);
  return {
    entities: v,
    bounds: A,
    header: a,
    layers: On([
      ...[...l.values()].map((w) => w.name),
      ...v.map((w) => w.layer).filter(Boolean)
    ]),
    layerStyles: [...l.values()].sort((w, x) => w.name.localeCompare(x.name)),
    lineTypes: [...c.values()].sort((w, x) => w.name.localeCompare(x.name)),
    textStyles: [...s.values()],
    warnings: [...Tt(v, s), ...ae(u)]
  };
}
function pn(t) {
  const e = /* @__PURE__ */ new Map();
  for (let r = 0; r < t.length; r++) {
    if (t[r].code !== 0 || t[r].value !== "SECTION" || t[r + 1]?.code !== 2) continue;
    const n = r, o = t[r + 1].value;
    for (r += 2; r < t.length && !(t[r].code === 0 && t[r].value === "ENDSEC"); ) r++;
    const a = e.get(o);
    if (a)
      for (let s = n; s <= r && s < t.length; s++) a.push(t[s]);
    else
      e.set(o, t.slice(n, r + 1));
  }
  return e;
}
function hn(t) {
  const e = [];
  let r = 0;
  for (; r < t.length; ) {
    const n = t.indexOf(`
`, r);
    if (n < 0) break;
    const o = t.indexOf(`
`, n + 1), a = o < 0 ? t.length : o, s = Number(t.slice(r, n).trim());
    Number.isFinite(s) && e.push({ code: s, value: t.slice(n + 1, a).trimEnd() }), r = a + 1;
  }
  return e;
}
function Va(t) {
  const e = Cr(t, "$EXTMIN", "$EXTMAX");
  return e || Cr(t, "$LIMMIN", "$LIMMAX");
}
function xn(t) {
  const e = Ie(t, "$INSUNITS"), r = Ie(t, "$MEASUREMENT"), n = Nt(Ie(t, "$LTSCALE")), o = Ha(e, r), a = gn(t.find((s, i) => s.code === 3 && t[i - 1]?.code === 9 && t[i - 1]?.value === "$DWGCODEPAGE")?.value);
  return {
    ...o ? { units: o } : {},
    ...n == null ? {} : { lineTypeScale: n },
    ...a ? { textEncoding: a } : {}
  };
}
function gn(t) {
  const e = t?.trim().toLowerCase() ?? "", r = /^(?:ansi_|windows-)(125[0-8]|874)$/.exec(e)?.[1];
  if (r) return `windows-${r}`;
  if (["ansi_932", "dos932", "shift_jis"].includes(e)) return "shift_jis";
  if (["ansi_936", "gb2312", "gbk"].includes(e)) return "gbk";
  if (["ansi_949", "ksc5601", "euc-kr"].includes(e)) return "euc-kr";
  if (["ansi_950", "big5"].includes(e)) return "big5";
  if (e === "dos866" || e === "ibm866") return "ibm866";
  const n = /^iso-?8859-([1-9])$/.exec(e)?.[1];
  if (n) return `iso-8859-${n}`;
  if (e === "macintosh") return e;
}
function Ie(t, e) {
  let r = !1;
  for (let n = 0; n < t.length; n += 1) {
    const o = t[n];
    if (o.code === 0 && o.value === "SECTION" && t[n + 1]?.code === 2 && t[n + 1]?.value === "HEADER") {
      r = !0, n += 1;
      continue;
    }
    if (r && o.code === 0 && o.value === "ENDSEC")
      return;
    if (!r || o.code !== 9 || o.value !== e)
      continue;
    let a = n + 1;
    for (; a < t.length && t[a]?.code !== 9 && t[a]?.code !== 0; ) {
      const s = Number(t[a]?.value);
      if (Number.isFinite(s))
        return s;
      a += 1;
    }
    return;
  }
}
function Ha(t, e) {
  const r = t == null || !Number.isFinite(t) ? void 0 : Math.trunc(t), n = e === 0 ? "imperial" : e === 1 ? "metric" : void 0;
  if (!(r == null && !n))
    return {
      code: r,
      name: Ga(r),
      measurement: n
    };
}
function Ga(t) {
  return t == null ? void 0 : {
    0: "Unitless",
    1: "Inches",
    2: "Feet",
    3: "Miles",
    4: "Millimeters",
    5: "Centimeters",
    6: "Meters",
    7: "Kilometers",
    8: "Microinches",
    9: "Mils",
    10: "Yards",
    11: "Angstroms",
    12: "Nanometers",
    13: "Microns",
    14: "Decimeters",
    15: "Decameters",
    16: "Hectometers",
    17: "Gigameters",
    18: "Astronomical units",
    19: "Light years",
    20: "Parsecs",
    21: "US survey feet",
    22: "US survey inches",
    23: "US survey yards",
    24: "US survey miles"
  }[t];
}
function Cr(t, e, r) {
  const n = Nr(t, e), o = Nr(t, r);
  if (!(!n || !o || n.x >= o.x || n.y >= o.y))
    return {
      minX: n.x,
      minY: n.y,
      maxX: o.x,
      maxY: o.y
    };
}
function Nr(t, e) {
  let r = !1;
  for (let n = 0; n < t.length; n += 1) {
    const o = t[n];
    if (o.code === 0 && o.value === "SECTION" && t[n + 1]?.code === 2 && t[n + 1]?.value === "HEADER") {
      r = !0, n += 1;
      continue;
    }
    if (r && o.code === 0 && o.value === "ENDSEC")
      return;
    if (!r || o.code !== 9 || o.value !== e)
      continue;
    let a, s, i = n + 1;
    for (; i < t.length && t[i]?.code !== 9 && t[i]?.code !== 0; )
      t[i]?.code === 10 && (a = Number(t[i]?.value)), t[i]?.code === 20 && (s = Number(t[i]?.value)), i += 1;
    return W(a, s);
  }
}
function Ka(t, e, r, n = /* @__PURE__ */ new Map()) {
  const o = Qt(t, e);
  return {
    entity: yn(o.type, o.values, r, n),
    nextIndex: o.nextIndex
  };
}
function Qt(t, e) {
  const r = t[e]?.value;
  let n = e + 1;
  for (; n < t.length && t[n]?.code !== 0; )
    n += 1;
  return {
    type: r,
    values: t.slice(e + 1, n),
    nextIndex: n
  };
}
function yn(t, e, r, n = /* @__PURE__ */ new Map()) {
  switch (t) {
    case "LINE":
      return Ja(e);
    case "XLINE":
      return Ir(e, !1);
    case "RAY":
      return Ir(e, !0);
    case "POINT":
      return Za(e);
    case "CIRCLE":
      return Qa(e);
    case "ARC":
      return ts(e);
    case "ELLIPSE":
      return es(e);
    case "LWPOLYLINE":
      return rs(e);
    case "LEADER":
      return ns(e);
    case "SOLID":
    case "TRACE":
    case "3DFACE":
      return os(e);
    case "HATCH":
      return as(e);
    case "SPLINE":
      return ds(e);
    case "TEXT":
    case "MTEXT":
    case "ATTRIB":
    case "ATTDEF":
      return fs(t, e, r);
    case "IMAGE":
      return ms(e, n);
    default:
      return;
  }
}
function Za(t) {
  const e = W(y(t, 10), y(t, 20));
  if (e)
    return {
      ...ct(t),
      type: "point",
      point: e
    };
}
function Ja(t) {
  const e = W(y(t, 10), y(t, 20)), r = W(y(t, 11), y(t, 21));
  if (!(!e || !r))
    return {
      ...ct(t),
      type: "line",
      start: e,
      end: r
    };
}
function Ir(t, e) {
  const r = W(y(t, 10), y(t, 20)), n = W(y(t, 11), y(t, 21));
  if (!(!r || !n || Se(n) < 1e-9))
    return {
      ...ct(t),
      type: "construction-line",
      point: r,
      direction: n,
      ray: e
    };
}
function Qa(t) {
  const e = W(y(t, 10), y(t, 20)), r = y(t, 40);
  if (!(!e || !r || r <= 0))
    return {
      ...ct(t),
      type: "circle",
      center: e,
      radius: r
    };
}
function ts(t) {
  const e = W(y(t, 10), y(t, 20)), r = y(t, 40), n = y(t, 50), o = y(t, 51);
  if (!(!e || !r || r <= 0 || n == null || o == null))
    return {
      ...ct(t),
      type: "arc",
      center: e,
      radius: r,
      startAngle: n,
      endAngle: o
    };
}
function es(t) {
  const e = W(y(t, 10), y(t, 20)), r = W(y(t, 11), y(t, 21)), n = y(t, 40);
  if (!(!e || !r || n == null || n <= 0))
    return {
      ...ct(t),
      type: "ellipse",
      center: e,
      majorAxis: r,
      ratio: n,
      startParameter: y(t, 41) ?? 0,
      endParameter: y(t, 42) ?? Math.PI * 2
    };
}
function rs(t) {
  const e = [], r = [], n = [];
  let o, a, s = 0, i, c;
  const l = () => {
    const u = W(o, a);
    u && (e.push(u), r.push(s), n.push(ge(i, c))), o = void 0, a = void 0, s = 0, i = void 0, c = void 0;
  };
  for (const u of t) {
    if (u.code === 10) {
      l(), o = Number(u.value);
      continue;
    }
    if (u.code === 20) {
      a = Number(u.value);
      continue;
    }
    if (u.code === 42) {
      const f = Number(u.value);
      s = Number.isFinite(f) ? f : 0;
      continue;
    }
    if (u.code === 40) {
      i = Number(u.value);
      continue;
    }
    u.code === 41 && (c = Number(u.value));
  }
  l();
  const d = y(t, 43);
  if (!(e.length < 2))
    return {
      ...ct(t),
      type: "polyline",
      points: e,
      closed: !!((y(t, 70) ?? 0) & 1),
      bulges: r.some((u) => Math.abs(u) > 1e-9) ? r : void 0,
      strokeWidth: ar(d, n)
    };
}
function ns(t) {
  const e = Ut(t, 10, 20);
  if (!(e.length < 2))
    return {
      ...ct(t),
      type: "polyline",
      points: e,
      closed: !1
    };
}
function os(t) {
  const e = W(y(t, 10), y(t, 20)), r = W(y(t, 11), y(t, 21)), n = W(y(t, 12), y(t, 22)), o = W(y(t, 13), y(t, 23)) ?? n, a = [e, r, n, o].filter((s) => !!s);
  if (!(a.length < 3))
    return {
      ...ct(t),
      type: "face",
      points: or(a)
    };
}
function as(t) {
  const e = ss(t);
  if (e.length)
    return {
      ...ct(t),
      type: "hatch",
      loops: e,
      patternName: K(t, 2),
      solid: y(t, 70) === 1 || /^solid$/i.test(K(t, 2) ?? "")
    };
}
function ss(t) {
  const e = [];
  for (let r = 0; r < t.length; r += 1) {
    if (t[r]?.code !== 92)
      continue;
    const n = is(t, r);
    n.points.length >= 3 && e.push(or(n.points)), r = Math.max(r, n.nextIndex - 1);
  }
  return e;
}
function is(t, e) {
  const r = cs(t, e);
  return r.points.length >= 3 ? r : ls(t, e);
}
function cs(t, e) {
  let r = e + 1;
  for (let n = 0; n < t.length; n += 1) {
    if (n !== e || t[n]?.code !== 92)
      continue;
    let o = n + 1;
    if (t[o]?.code !== 72 || (o += 1, t[o]?.code === 73 && (o += 1), t[o]?.code !== 93))
      continue;
    const a = Number(t[o]?.value);
    if (!Number.isFinite(a) || a < 3)
      continue;
    o += 1, r = o;
    const s = [], i = [];
    let c, l, d = 0;
    const u = () => {
      const f = W(c, l);
      f && (s.push(f), i.push(d)), c = void 0, l = void 0, d = 0;
    };
    for (; o < t.length && s.length < a; ) {
      const f = t[o];
      if (f.code === 10)
        u(), c = Number(f.value);
      else if (f.code === 20)
        l = Number(f.value);
      else if (f.code === 42) {
        const m = Number(f.value);
        d = Number.isFinite(m) ? m : 0;
      }
      if (o += 1, W(c, l) && s.length + 1 >= a && t[o]?.code !== 42)
        break;
    }
    if (r = o, u(), s.length >= 3)
      return {
        points: i.some((f) => Math.abs(f) > 1e-9) ? rr({
          points: s,
          closed: !0,
          bulges: i
        }) : s,
        nextIndex: r
      };
  }
  return {
    points: [],
    nextIndex: r
  };
}
function ls(t, e) {
  let r = e + 1;
  for (let n = 0; n < t.length; n += 1) {
    if (n !== e || t[n]?.code !== 92)
      continue;
    let o = n + 1;
    if (t[o]?.code !== 93)
      continue;
    const a = Number(t[o]?.value);
    if (!Number.isFinite(a) || a < 1)
      continue;
    o += 1, r = o;
    const s = [];
    let i = 0;
    for (; o < t.length && i < a; ) {
      if (t[o]?.code !== 72) {
        o += 1;
        continue;
      }
      const c = Number(t[o]?.value), l = [];
      for (o += 1; o < t.length && t[o]?.code !== 72 && t[o]?.code !== 92; )
        l.push(t[o]), o += 1;
      const d = us(c, l);
      for (const u of d)
        Qs(s, u);
      i += 1, r = o;
    }
    if (s.length >= 3)
      return {
        points: s,
        nextIndex: r
      };
  }
  return {
    points: [],
    nextIndex: r
  };
}
function us(t, e) {
  if (t === 1)
    return [W(y(e, 10), y(e, 20)), W(y(e, 11), y(e, 21))].filter(
      (r) => !!r
    );
  if (t === 2) {
    const r = W(y(e, 10), y(e, 20)), n = y(e, 40), o = y(e, 50), a = y(e, 51);
    return !r || n == null || n <= 0 || o == null || a == null ? [] : kn(r, n, o, a, y(e, 73) !== 0);
  }
  if (t === 3) {
    const r = W(y(e, 10), y(e, 20)), n = W(y(e, 11), y(e, 21)), o = y(e, 40), a = y(e, 50), s = y(e, 51);
    return !r || !n || o == null || o <= 0 || a == null || s == null ? [] : Tn(r, n, o, a, s, y(e, 73) !== 0);
  }
  if (t === 4) {
    const r = Ut(e, 11, 21), n = Ut(e, 10, 20), o = r.length >= 2 ? r : n;
    return Mn(o, !!((y(e, 74) ?? 0) & 1), y(e, 94) ?? 3);
  }
  return [];
}
function ds(t) {
  const e = Ut(t, 11, 21), r = Ut(t, 10, 20), n = e.length >= 2 ? e : r;
  if (!(n.length < 2))
    return {
      ...ct(t),
      type: "spline",
      points: n,
      degree: y(t, 71) ?? 3,
      closed: !!((y(t, 70) ?? 0) & 1)
    };
}
function fs(t, e, r) {
  const n = t === "MTEXT", o = W(y(e, 10), y(e, 20)), a = n ? void 0 : W(y(e, 11), y(e, 21)), s = n ? Ys(y(e, 71)) : qs(y(e, 72)), i = n ? Vs(y(e, 71)) : Ws(y(e, 73)), l = !n && (y(e, 72) != null || y(e, 73) != null) ? a ?? o : o, d = te(
    [K(e, 1), ...e.filter((p) => p.code === 3).map((p) => p.value)].filter(Boolean).join("")
  );
  if (!l || !d) return;
  const u = K(e, 7), f = r.get(mt(u ?? "STANDARD")), m = u ?? f?.name, h = n ? y(e, 50) ?? Hs(e) ?? 0 : y(e, 50) ?? 0;
  return {
    ...ct(e),
    type: "text",
    point: l,
    value: d,
    height: y(e, 40) ?? 12,
    rotation: h,
    widthFactor: n ? 1 : y(e, 41) ?? 1,
    obliqueAngle: y(e, 51) ?? 0,
    horizontalAlign: s,
    verticalAlign: i,
    ...n && y(e, 72) === 3 ? { verticalText: !0 } : {},
    styleName: m,
    fontFamily: f?.fontFamily,
    fontFile: f?.fontFile
  };
}
function ms(t, e) {
  const r = W(y(t, 10), y(t, 20)), n = W(y(t, 11), y(t, 21)), o = W(y(t, 12), y(t, 22)), a = y(t, 13), s = y(t, 23);
  if (!r || !n || !o || a == null || s == null || a <= 0 || s <= 0)
    return;
  const i = ei(t), c = i ? e.get(jn(i)) : void 0;
  return {
    ...ct(t),
    type: "image",
    point: r,
    uVector: n,
    vVector: o,
    width: a,
    height: s,
    source: c?.source,
    imageDefHandle: i,
    clipBoundary: ps(t, a, s),
    brightness: y(t, 281),
    contrast: y(t, 282),
    fade: y(t, 283)
  };
}
function ps(t, e, r) {
  const n = y(t, 280), o = y(t, 91);
  if (n === 0 || o == null || o <= 0)
    return;
  const a = Ut(t, 14, 24).slice(0, o);
  if (!(a.length < 2)) {
    if (a.length === 2) {
      const [s, i] = a;
      return !s || !i ? void 0 : wn(s, i, e, r);
    }
    return a.map((s) => hs(s, e, r));
  }
}
function wn(t, e, r, n) {
  const o = Math.max(0, Math.min(t.x, e.x, r)), a = Math.max(0, Math.min(Math.max(t.x, e.x), r)), s = Math.max(0, Math.min(t.y, e.y, n)), i = Math.max(0, Math.min(Math.max(t.y, e.y), n));
  return [
    { x: o, y: s },
    { x: a, y: s },
    { x: a, y: i },
    { x: o, y: i }
  ];
}
function hs(t, e, r) {
  return {
    x: Math.max(0, Math.min(t.x, e)),
    y: Math.max(0, Math.min(t.y, r))
  };
}
function xs(t, e, r, n = /* @__PURE__ */ new Map()) {
  const o = /* @__PURE__ */ new Map();
  let a = !1, s = 0;
  for (; s < t.length; ) {
    const i = t[s];
    if (i.code === 0 && i.value === "SECTION" && t[s + 1]?.code === 2 && t[s + 1]?.value === "BLOCKS") {
      a = !0, s += 2;
      continue;
    }
    if (a && i.code === 0 && i.value === "ENDSEC") {
      a = !1, s += 1;
      continue;
    }
    if (!a || i.code !== 0 || i.value !== "BLOCK") {
      s += 1;
      continue;
    }
    const c = [];
    for (s += 1; s < t.length && t[s]?.code !== 0; )
      c.push(t[s]), s += 1;
    const l = gs(c), d = [], u = [];
    for (; s < t.length; ) {
      const f = t[s];
      if (f.code === 0 && f.value === "ENDBLK") {
        s = Sn(t, s + 1);
        break;
      }
      if (f.code === 0) {
        if (f.value === "POLYLINE") {
          const h = bn(t, s);
          h.entity && d.push(h.entity), s = h.nextIndex;
          continue;
        }
        if (f.value === "INSERT" || f.value === "MINSERT") {
          const h = Qt(t, s), p = Fn(f.value, h.values);
          p && u.push(p), s = h.nextIndex;
          continue;
        }
        const m = Ka(t, s, e, n);
        m.entity && d.push(m.entity), s = m.nextIndex;
        continue;
      }
      s += 1;
    }
    l && o.set(Xt(l.name), {
      ...l,
      entities: d,
      inserts: u
    });
  }
  return ys(o, r), o;
}
function gs(t) {
  const e = K(t, 2);
  if (e)
    return {
      name: e,
      basePoint: {
        x: y(t, 10) ?? 0,
        y: y(t, 20) ?? 0
      }
    };
}
function ys(t, e) {
  const r = /* @__PURE__ */ new Map();
  for (const n of t.values())
    n.entities = vn(n, t, e, r, []);
}
function vn(t, e, r, n, o) {
  const a = Xt(t.name), s = n.get(a);
  if (s)
    return s;
  if (o.includes(a))
    return r.push(`DXF block nesting cycle detected at "${t.name}"; nested INSERT expansion skipped.`), t.entities;
  const i = [...o, a], c = t.inserts.flatMap((d) => ws(d, e, r, n, i)), l = [...t.entities, ...c];
  return n.set(a, l), l;
}
function ws(t, e, r, n, o) {
  const a = e.get(Xt(t.blockName));
  if (!a)
    return r.push(`DXF nested INSERT references missing block "${t.blockName}"; skipped.`), [];
  const s = vn(a, e, r, n, o), i = [];
  for (let c = 0; c < t.rows; c += 1)
    for (let l = 0; l < t.columns; l += 1) {
      const d = {
        blockBasePoint: a.basePoint,
        insertionPoint: tr(t, l, c),
        scaleX: t.scaleX,
        scaleY: t.scaleY,
        rotation: t.rotation
      };
      for (const u of s) i.push(Rt(er(u, d), t));
    }
  return i;
}
function bn(t, e) {
  const r = Qt(t, e), n = [], o = [], a = [];
  let s, i, c = r.nextIndex;
  for (; c < t.length; ) {
    const l = t[c];
    if (l.code !== 0) {
      c += 1;
      continue;
    }
    if (l.value === "SEQEND") {
      c = Sn(t, c + 1);
      break;
    }
    if (l.value !== "VERTEX")
      break;
    const d = Qt(t, c), u = W(y(d.values, 10), y(d.values, 20));
    u && (n.push(u), o.push(y(d.values, 42) ?? 0), a.push(ge(y(d.values, 40), y(d.values, 41))), s ??= K(d.values, 8), i ??= y(d.values, 62)), c = d.nextIndex;
  }
  return n.length < 2 ? {
    nextIndex: c
  } : {
    entity: {
      ...ct(r.values),
      type: "polyline",
      points: n,
      closed: !!((y(r.values, 70) ?? 0) & 1),
      bulges: o.some((l) => Math.abs(l) > 1e-9) ? o : void 0,
      strokeWidth: ar(ge(y(r.values, 40), y(r.values, 41)), a),
      layer: K(r.values, 8) ?? s,
      colorIndex: y(r.values, 62) ?? i
    },
    nextIndex: c
  };
}
function Fn(t, e) {
  const r = K(e, 2), n = W(y(e, 10), y(e, 20));
  if (!r || !n)
    return;
  const o = t === "MINSERT";
  return {
    blockName: r,
    point: n,
    scaleX: y(e, 41) ?? 1,
    scaleY: y(e, 42) ?? 1,
    rotation: y(e, 50) ?? 0,
    columns: o ? Math.max(y(e, 70) ?? 1, 1) : 1,
    rows: o ? Math.max(y(e, 71) ?? 1, 1) : 1,
    columnSpacing: o ? y(e, 44) ?? 0 : 0,
    rowSpacing: o ? y(e, 45) ?? 0 : 0,
    layer: K(e, 8),
    colorIndex: y(e, 62),
    trueColor: _t(y(e, 420)),
    opacity: Ae(y(e, 440)),
    entityVisible: ir(y(e, 60)),
    lineType: re(K(e, 6)),
    lineTypeScale: Nt(y(e, 48)),
    lineWeight: oe(y(e, 370))
  };
}
function vs(t) {
  const e = K(t, 2);
  if (e)
    return {
      blockName: e,
      layer: K(t, 8),
      colorIndex: y(t, 62),
      trueColor: _t(y(t, 420)),
      opacity: Ae(y(t, 440)),
      entityVisible: ir(y(t, 60)),
      lineType: re(K(t, 6)),
      lineTypeScale: Nt(y(t, 48)),
      lineWeight: oe(y(t, 370))
    };
}
function bs(t) {
  const e = W(y(t, 13), y(t, 23)), r = W(y(t, 14), y(t, 24));
  if (!e || !r)
    return;
  const n = W(y(t, 11), y(t, 21)) ?? In(e, r), o = K(t, 1), a = o && o !== "<>" ? te(o) : Pn(kt(e, r));
  return {
    ...ct(t),
    type: "dimension",
    start: e,
    end: r,
    textPoint: n,
    text: a,
    height: y(t, 140) ?? y(t, 40) ?? Math.max(kt(e, r) * 0.08, 1)
  };
}
function Fs(t, e, r) {
  const n = e.get(Xt(t.blockName));
  if (!n)
    return r.push(`DXF INSERT references missing block "${t.blockName}"; skipped.`), [];
  const o = [];
  for (let a = 0; a < t.rows; a += 1)
    for (let s = 0; s < t.columns; s += 1) {
      const i = {
        blockBasePoint: n.basePoint,
        insertionPoint: tr(t, s, a),
        scaleX: t.scaleX,
        scaleY: t.scaleY,
        rotation: t.rotation
      };
      for (const c of n.entities) o.push(Rt(er(c, i), t));
    }
  return o;
}
function Ss(t, e, r) {
  const n = e.get(Xt(t.blockName));
  return n ? n.entities.map((o) => Rt(o, t)) : (r.push(`DXF DIMENSION references missing block "${t.blockName}"; skipped.`), []);
}
function tr(t, e, r) {
  const n = {
    x: e * t.columnSpacing,
    y: r * t.rowSpacing
  }, o = t.rotation * Math.PI / 180, a = Math.cos(o), s = Math.sin(o);
  return {
    x: t.point.x + n.x * a - n.y * s,
    y: t.point.y + n.x * s + n.y * a
  };
}
function er(t, e) {
  const r = $r(e);
  switch (t.type) {
    case "line":
      return {
        ...t,
        start: nt(t.start, e),
        end: nt(t.end, e)
      };
    case "construction-line":
      return {
        ...t,
        point: nt(t.point, e),
        direction: $e(t.direction, e)
      };
    case "dimension":
      return {
        ...t,
        start: nt(t.start, e),
        end: nt(t.end, e),
        textPoint: nt(t.textPoint, e),
        height: t.height * r
      };
    case "point":
      return {
        ...t,
        point: nt(t.point, e)
      };
    case "circle":
      return {
        ...t,
        center: nt(t.center, e),
        radius: t.radius * r
      };
    case "arc":
      return {
        ...t,
        center: nt(t.center, e),
        radius: t.radius * r,
        startAngle: t.startAngle + e.rotation,
        endAngle: t.endAngle + e.rotation
      };
    case "ellipse": {
      const n = nt(t.center, e), o = nt(Xe(t.center, t.majorAxis), e);
      return {
        ...t,
        center: n,
        majorAxis: {
          x: o.x - n.x,
          y: o.y - n.y
        },
        ratio: t.ratio * (Math.abs(e.scaleY) / Math.abs(e.scaleX) || 1)
      };
    }
    case "polyline":
      return {
        ...t,
        points: t.points.map((n) => nt(n, e)),
        strokeWidth: t.strokeWidth == null ? void 0 : t.strokeWidth * $r(e)
      };
    case "face":
      return {
        ...t,
        points: t.points.map((n) => nt(n, e))
      };
    case "hatch":
      return {
        ...t,
        loops: t.loops.map((n) => n.map((o) => nt(o, e)))
      };
    case "spline":
      return {
        ...t,
        points: t.points.map((n) => nt(n, e))
      };
    case "text":
      return {
        ...t,
        point: nt(t.point, e),
        height: t.height * r,
        rotation: t.rotation + e.rotation,
        widthFactor: t.widthFactor * (Math.abs(e.scaleX) / r || 1)
      };
    case "image":
      return {
        ...t,
        point: nt(t.point, e),
        uVector: $e(t.uVector, e),
        vVector: $e(t.vVector, e)
      };
    default:
      return t;
  }
}
function Rt(t, e) {
  const r = !t.layer || Ot(t.layer) === "0", n = r ? e.layer ?? t.layer : t.layer, o = t.colorIndex === 0 || t.colorIndex == null && r, a = o ? e.colorIndex ?? t.colorIndex : t.colorIndex, s = t.trueColor ?? (o ? e.trueColor : void 0), i = t.opacity ?? (r ? e.opacity : void 0), c = t.entityVisible ?? e.entityVisible, l = t.lineType ?? (r ? e.lineType : void 0), d = t.lineTypeScale ?? (r ? e.lineTypeScale : void 0), u = t.lineWeight ?? (r ? e.lineWeight : void 0);
  return {
    ...t,
    layer: n,
    colorIndex: a,
    trueColor: s,
    opacity: i,
    entityVisible: c,
    lineType: l,
    lineTypeScale: d,
    lineWeight: u
  };
}
function nt(t, e) {
  const r = (t.x - e.blockBasePoint.x) * e.scaleX, n = (t.y - e.blockBasePoint.y) * e.scaleY, o = e.rotation * Math.PI / 180, a = Math.cos(o), s = Math.sin(o);
  return {
    x: e.insertionPoint.x + r * a - n * s,
    y: e.insertionPoint.y + r * s + n * a
  };
}
function $e(t, e) {
  const r = t.x * e.scaleX, n = t.y * e.scaleY, o = e.rotation * Math.PI / 180, a = Math.cos(o), s = Math.sin(o);
  return {
    x: r * a - n * s,
    y: r * s + n * a
  };
}
function $r(t) {
  return Math.max((Math.abs(t.scaleX) + Math.abs(t.scaleY)) / 2, 1e-4);
}
function Sn(t, e) {
  for (; e < t.length && t[e]?.code !== 0; )
    e += 1;
  return e;
}
function As(t, e) {
  const r = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  r.classList.add("cadv-canvas");
  const n = Math.max(t.bounds.maxX - t.bounds.minX, 1), o = Math.max(t.bounds.maxY - t.bounds.minY, 1), a = Math.max(n, o) * 0.04;
  r.setAttribute("viewBox", `${-a} ${-a} ${n + a * 2} ${o + a * 2}`), r.setAttribute("role", "img"), r.setAttribute("aria-label", "CAD drawing preview");
  const s = document.createElementNS("http://www.w3.org/2000/svg", "rect");
  s.setAttribute("x", String(-a)), s.setAttribute("y", String(-a)), s.setAttribute("width", String(n + a * 2)), s.setAttribute("height", String(o + a * 2)), s.setAttribute("fill", "#ffffff"), r.appendChild(s);
  const i = document.createElementNS("http://www.w3.org/2000/svg", "g");
  i.setAttribute("fill", "none"), i.setAttribute("stroke", "#223245"), i.setAttribute("stroke-linecap", "round"), i.setAttribute("stroke-linejoin", "round"), r.appendChild(i);
  for (const c of t.entities) {
    const l = Es(c, t.bounds, e, c.type === "text" ? t.shxPaths?.get(c) : void 0);
    l && i.appendChild(l);
  }
  if (!t.entities.length) {
    const c = document.createElementNS("http://www.w3.org/2000/svg", "text");
    c.classList.add("cadv-empty"), c.setAttribute("x", "0"), c.setAttribute("y", "0"), c.textContent = "No supported CAD entities found.", r.appendChild(c);
  }
  return r;
}
function Es(t, e, r, n) {
  const o = (a, s = "stroke") => {
    if (a.setAttribute(s, t.color ?? jt), s === "stroke") {
      !a.hasAttribute("stroke-width") && t.lineWeight != null && t.lineWeight > 0 && a.setAttribute("stroke-width", String(t.lineWeight));
      const i = Js(t.lineType, t.lineTypePattern, t.lineTypeScale);
      i && t.type !== "text" && a.setAttribute("stroke-dasharray", i);
    }
    if (t.layer) {
      a.setAttribute("data-layer", t.layer);
      const i = r.get(t.layer);
      i ? i.push(a) : r.set(t.layer, [a]);
    }
    return t.colorIndex != null && a.setAttribute("data-color-index", String(t.colorIndex)), t.trueColor && a.setAttribute("data-true-color", t.trueColor), t.opacity != null && a.setAttribute("opacity", String(t.opacity)), t.entityVisible === !1 && a.setAttribute("data-entity-visible", "false"), t.visible === !1 ? (a.setAttribute("display", "none"), a.setAttribute("data-layer-visible", "false")) : t.layer && a.setAttribute("data-layer-visible", "true"), a;
  };
  switch (t.type) {
    case "line": {
      const a = document.createElementNS("http://www.w3.org/2000/svg", "line"), s = Z(t.start, e), i = Z(t.end, e);
      return a.setAttribute("x1", String(s.x)), a.setAttribute("y1", String(s.y)), a.setAttribute("x2", String(i.x)), a.setAttribute("y2", String(i.y)), o(a);
    }
    case "construction-line": {
      const a = document.createElementNS("http://www.w3.org/2000/svg", "line"), s = Is(t, e), i = Z(s.start, e), c = Z(s.end, e);
      return a.setAttribute("x1", String(i.x)), a.setAttribute("y1", String(i.y)), a.setAttribute("x2", String(c.x)), a.setAttribute("y2", String(c.y)), a.setAttribute("data-construction-line", t.ray ? "ray" : "xline"), o(a);
    }
    case "dimension": {
      const a = document.createElementNS("http://www.w3.org/2000/svg", "g");
      a.setAttribute("data-dimension", "true");
      const s = document.createElementNS("http://www.w3.org/2000/svg", "path");
      s.setAttribute("d", $s(t, e));
      const i = Z(t.textPoint, e), c = document.createElementNS("http://www.w3.org/2000/svg", "text");
      return c.setAttribute("x", String(i.x)), c.setAttribute("y", String(i.y)), c.setAttribute("stroke", "none"), c.setAttribute("fill", t.color ?? jt), c.setAttribute("font-family", De(void 0)), c.setAttribute("font-size", String(t.height)), c.setAttribute("text-anchor", "middle"), c.setAttribute("dominant-baseline", "middle"), c.textContent = t.text, a.append(s, c), o(a);
    }
    case "point": {
      const a = document.createElementNS("http://www.w3.org/2000/svg", "g"), s = Z(t.point, e), i = Math.max(Math.max(e.maxX - e.minX, e.maxY - e.minY) / 140, 0.8), c = document.createElementNS("http://www.w3.org/2000/svg", "line");
      c.setAttribute("x1", String(s.x - i)), c.setAttribute("y1", String(s.y)), c.setAttribute("x2", String(s.x + i)), c.setAttribute("y2", String(s.y));
      const l = document.createElementNS("http://www.w3.org/2000/svg", "line");
      return l.setAttribute("x1", String(s.x)), l.setAttribute("y1", String(s.y - i)), l.setAttribute("x2", String(s.x)), l.setAttribute("y2", String(s.y + i)), a.setAttribute("data-point", "true"), a.append(c, l), o(a);
    }
    case "circle": {
      const a = document.createElementNS("http://www.w3.org/2000/svg", "circle"), s = Z(t.center, e);
      return a.setAttribute("cx", String(s.x)), a.setAttribute("cy", String(s.y)), a.setAttribute("r", String(t.radius)), o(a);
    }
    case "arc": {
      const a = document.createElementNS("http://www.w3.org/2000/svg", "path");
      return a.setAttribute("d", Ns(t, e)), o(a);
    }
    case "ellipse": {
      const a = Os(t) ? ks(t, e) : Ts(t, e);
      return o(a);
    }
    case "polyline": {
      const a = document.createElementNS("http://www.w3.org/2000/svg", "path");
      return a.setAttribute("d", Ms(t, e)), t.fillColor && a.setAttribute("fill", t.fillColor), t.strokeWidth != null && t.strokeWidth > 0 && a.setAttribute("stroke-width", String(t.strokeWidth)), o(a);
    }
    case "face": {
      const a = document.createElementNS("http://www.w3.org/2000/svg", "polygon");
      return a.setAttribute(
        "points",
        t.points.map((s) => {
          const i = Z(s, e);
          return `${i.x},${i.y}`;
        }).join(" ")
      ), a.setAttribute("fill-opacity", "0.18"), a.setAttribute("stroke-opacity", "0.85"), o(a), a.setAttribute("fill", t.color ?? jt), a;
    }
    case "hatch": {
      const a = document.createElementNS("http://www.w3.org/2000/svg", "path");
      return a.setAttribute("d", Cs(t, e)), a.setAttribute("fill-rule", "evenodd"), a.setAttribute("clip-rule", "evenodd"), a.setAttribute("fill-opacity", t.solid ? "0.18" : "0.1"), a.setAttribute("stroke-opacity", "0.85"), t.patternName && a.setAttribute("data-hatch-pattern", t.patternName), o(a), a.setAttribute("fill", t.color ?? jt), a;
    }
    case "spline": {
      const a = document.createElementNS("http://www.w3.org/2000/svg", "path");
      return a.setAttribute("d", Ls(t, e)), o(a);
    }
    case "text": {
      const a = Z(t.point, e);
      if (n) {
        const c = document.createElementNS("http://www.w3.org/2000/svg", "path");
        return c.setAttribute("d", n.path), c.setAttribute("data-shx-text", "true"), c.setAttribute("role", "img"), c.setAttribute("aria-label", t.value), c.setAttribute("transform", `${jr(t, a)} translate(${a.x} ${a.y})`.trim()), t.lineWeight && t.lineWeight > 0 || (c.setAttribute("stroke-width", "1"), c.setAttribute("vector-effect", "non-scaling-stroke")), o(c);
      }
      const s = document.createElementNS("http://www.w3.org/2000/svg", "text"), i = nr(t.value);
      return s.setAttribute("x", String(a.x)), s.setAttribute("y", String(a.y)), s.setAttribute("stroke", "none"), s.setAttribute("font-family", De(t.fontFamily)), s.setAttribute("font-size", String(t.height)), s.setAttribute("text-anchor", Gs(t.horizontalAlign)), s.setAttribute("dominant-baseline", Ks(t.verticalAlign)), s.setAttribute("transform", jr(t, a)), t.obliqueAngle && s.setAttribute("font-style", "italic"), i.length > 1 ? i.forEach((c, l) => {
        const d = document.createElementNS("http://www.w3.org/2000/svg", "tspan");
        d.setAttribute("x", String(a.x)), l > 0 && d.setAttribute("dy", String(t.height * 1.2)), d.textContent = c, s.appendChild(d);
      }) : s.textContent = i[0] ?? "", o(s, "fill");
    }
    case "image": {
      const a = document.createElementNS("http://www.w3.org/2000/svg", "g"), i = An(t).map((m) => Z(m, e)), [c, l, d, u] = i;
      if (!c || !l || !d || !u)
        return null;
      const f = cr(t.source) ? t.source : void 0;
      if (f) {
        const m = document.createElementNS("http://www.w3.org/2000/svg", "image");
        if (m.setAttribute("href", f), m.setAttribute("x", "0"), m.setAttribute("y", "0"), m.setAttribute("width", String(t.width)), m.setAttribute("height", String(t.height)), m.setAttribute("preserveAspectRatio", "none"), m.setAttribute("transform", Ds(t, e)), t.fade != null && m.setAttribute("opacity", String(Math.max(0, Math.min(1, 1 - t.fade / 100)))), t.source && m.setAttribute("data-image-source", t.source), t.imageDefHandle && m.setAttribute("data-image-def", t.imageDefHandle), t.clipBoundary?.length) {
          const h = js(t), p = document.createElementNS("http://www.w3.org/2000/svg", "clipPath"), v = document.createElementNS("http://www.w3.org/2000/svg", "polygon");
          p.setAttribute("id", h), p.setAttribute("clipPathUnits", "userSpaceOnUse"), v.setAttribute("points", i.map((A) => `${A.x},${A.y}`).join(" ")), p.appendChild(v), a.appendChild(p), m.setAttribute("clip-path", `url(#${h})`), m.setAttribute("data-image-clipped", "true");
        }
        a.appendChild(m);
      } else {
        const m = document.createElementNS("http://www.w3.org/2000/svg", "polygon");
        m.setAttribute("points", i.map((v) => `${v.x},${v.y}`).join(" ")), m.setAttribute("fill", "#f8fafc"), m.setAttribute("fill-opacity", "0.72"), m.setAttribute("stroke-dasharray", "6 3"), t.imageDefHandle && m.setAttribute("data-image-def", t.imageDefHandle), t.source && m.setAttribute("data-image-source", t.source), a.appendChild(o(m));
        const h = document.createElementNS("http://www.w3.org/2000/svg", "text"), p = _s(i);
        h.setAttribute("x", String(p.x)), h.setAttribute("y", String(p.y)), h.setAttribute("text-anchor", "middle"), h.setAttribute("dominant-baseline", "middle"), h.setAttribute("font-family", De(void 0)), h.setAttribute("font-size", String(Math.max(Math.min(t.width, t.height) * 0.12, 2))), t.imageDefHandle && h.setAttribute("data-image-def", t.imageDefHandle), t.source && h.setAttribute("data-image-source", t.source), h.textContent = "IMAGE", a.appendChild(o(h, "fill"));
      }
      return t.imageDefHandle && a.setAttribute("data-image-def", t.imageDefHandle), t.source && a.setAttribute("data-image-source", t.source), o(a);
    }
    default:
      return null;
  }
}
function ks(t, e) {
  const r = document.createElementNS("http://www.w3.org/2000/svg", "ellipse"), n = Z(t.center, e), o = Se(t.majorAxis), a = o * t.ratio;
  return r.setAttribute("cx", String(n.x)), r.setAttribute("cy", String(n.y)), r.setAttribute("rx", String(o)), r.setAttribute("ry", String(a)), r.setAttribute("transform", `rotate(${-Nn(t.majorAxis)} ${n.x} ${n.y})`), r;
}
function Ts(t, e) {
  const r = document.createElementNS("http://www.w3.org/2000/svg", "path"), o = Ln(t).map((a, s) => {
    const i = Z(a, e);
    return `${s === 0 ? "M" : "L"} ${i.x} ${i.y}`;
  });
  return r.setAttribute("d", o.join(" ")), r;
}
function Ms(t, e) {
  const r = t.points[0];
  if (!r)
    return "";
  const n = [], o = Z(r, e);
  n.push(`M ${o.x} ${o.y}`);
  const a = t.closed ? t.points.length : t.points.length - 1;
  for (let s = 0; s < a; s += 1) {
    const i = t.points[s], c = t.points[(s + 1) % t.points.length];
    if (!i || !c)
      continue;
    const l = Z(c, e), d = t.bulges?.[s] ?? 0;
    if (Math.abs(d) < 1e-9) {
      n.push(`L ${l.x} ${l.y}`);
      continue;
    }
    const u = kt(i, c);
    if (u < 1e-9)
      continue;
    const f = Math.abs(4 * Math.atan(d)), m = u * (1 + d * d) / (4 * Math.abs(d)), h = f > Math.PI ? 1 : 0, p = d > 0 ? 0 : 1;
    n.push(`A ${m} ${m} 0 ${h} ${p} ${l.x} ${l.y}`);
  }
  return t.closed && n.push("Z"), n.join(" ");
}
function Ls(t, e) {
  const r = t.points.map((a) => Z(a, e));
  if (r.length < 2)
    return "";
  if (r.length === 2 || t.degree <= 1)
    return r.map((a, s) => `${s === 0 ? "M" : "L"} ${a.x} ${a.y}`).join(" ");
  const n = t.closed ? [...r, r[0]] : r, o = [`M ${n[0].x} ${n[0].y}`];
  for (let a = 0; a < n.length - 1; a += 1) {
    const s = n[a - 1] ?? n[a], i = n[a], c = n[a + 1], l = n[a + 2] ?? c, d = {
      x: i.x + (c.x - s.x) / 6,
      y: i.y + (c.y - s.y) / 6
    }, u = {
      x: c.x - (l.x - i.x) / 6,
      y: c.y - (l.y - i.y) / 6
    };
    o.push(`C ${d.x} ${d.y} ${u.x} ${u.y} ${c.x} ${c.y}`);
  }
  return t.closed && o.push("Z"), o.join(" ");
}
function Cs(t, e) {
  return t.loops.map((r) => {
    const n = r[0];
    if (!n)
      return "";
    const o = [], a = Z(n, e);
    o.push(`M ${a.x} ${a.y}`);
    for (const s of r.slice(1)) {
      const i = Z(s, e);
      o.push(`L ${i.x} ${i.y}`);
    }
    return o.push("Z"), o.join(" ");
  }).filter(Boolean).join(" ");
}
function Ns(t, e) {
  const r = _e(t.center, t.radius, t.startAngle), n = _e(t.center, t.radius, t.endAngle), o = Z(r, e), a = Z(n, e), i = Rs(t.startAngle, t.endAngle) > 180 ? 1 : 0;
  return `M ${o.x} ${o.y} A ${t.radius} ${t.radius} 0 ${i} 0 ${a.x} ${a.y}`;
}
function Is(t, e) {
  const r = Se(t.direction), n = {
    x: t.direction.x / r,
    y: t.direction.y / r
  }, o = Math.max(e.maxX - e.minX, e.maxY - e.minY, 1) * 2;
  return {
    start: t.ray ? t.point : {
      x: t.point.x - n.x * o,
      y: t.point.y - n.y * o
    },
    end: {
      x: t.point.x + n.x * o,
      y: t.point.y + n.y * o
    }
  };
}
function $s(t, e) {
  const r = Z(t.start, e), n = Z(t.end, e), o = Math.max(t.height * 0.8, kt(t.start, t.end) * 0.04, 1), a = kt(t.start, t.end) || 1, s = {
    x: -((n.y - r.y) / a),
    y: (n.x - r.x) / a
  }, i = {
    x: r.x + s.x * o,
    y: r.y + s.y * o
  }, c = {
    x: r.x - s.x * o,
    y: r.y - s.y * o
  }, l = {
    x: n.x + s.x * o,
    y: n.y + s.y * o
  }, d = {
    x: n.x - s.x * o,
    y: n.y - s.y * o
  };
  return [
    `M ${r.x} ${r.y} L ${n.x} ${n.y}`,
    `M ${i.x} ${i.y} L ${c.x} ${c.y}`,
    `M ${l.x} ${l.y} L ${d.x} ${d.y}`
  ].join(" ");
}
function An(t) {
  return t.clipBoundary?.length ? t.clipBoundary.map((e) => En(t, e)) : Ps(t);
}
function Ps(t) {
  return wn({ x: 0, y: 0 }, { x: t.width, y: t.height }, t.width, t.height).map(
    (e) => En(t, e)
  );
}
function En(t, e) {
  return Xe(Xe(t.point, Pr(t.uVector, e.x)), Pr(t.vVector, e.y));
}
function js(t) {
  return `cadv-image-clip-${(t.imageDefHandle ?? t.source ?? `${t.point.x}-${t.point.y}`).replace(/[^a-z0-9_-]+/gi, "-")}`;
}
function Ds(t, e) {
  const r = Z(t.point, e);
  return [
    "matrix(",
    $t(t.uVector.x),
    $t(-t.uVector.y),
    $t(t.vVector.x),
    $t(-t.vVector.y),
    $t(r.x),
    $t(r.y),
    ")"
  ].join(" ");
}
function Rs(t, e) {
  let r = e - t;
  for (; r < 0; ) r += 360;
  for (; r > 360; ) r -= 360;
  return r;
}
function _e(t, e, r) {
  const n = r * Math.PI / 180;
  return {
    x: t.x + Math.cos(n) * e,
    y: t.y + Math.sin(n) * e
  };
}
function rr(t) {
  const e = [], r = t.closed ? t.points.length : t.points.length - 1;
  for (let o = 0; o < r; o += 1) {
    const a = t.points[o], s = t.points[(o + 1) % t.points.length];
    if (!a || !s)
      continue;
    e.push(a);
    const i = t.bulges?.[o] ?? 0;
    Math.abs(i) >= 1e-9 && e.push(...zs(a, s, i));
  }
  const n = t.points[t.points.length - 1];
  return !t.closed && n && e.push(n), e;
}
function zs(t, e, r, n = 24) {
  const o = kt(t, e);
  if (o < 1e-9 || Math.abs(r) < 1e-9)
    return [];
  const a = o * (1 + r * r) / (4 * Math.abs(r)), s = o * (1 - r * r) / (4 * r), i = {
    x: (t.x + e.x) / 2,
    y: (t.y + e.y) / 2
  }, c = {
    x: -(e.y - t.y) / o,
    y: (e.x - t.x) / o
  }, l = {
    x: i.x + c.x * s,
    y: i.y + c.y * s
  }, d = Math.atan2(t.y - l.y, t.x - l.x), u = 4 * Math.atan(r), f = Math.max(6, Math.ceil(Math.abs(u) / (Math.PI * 2) * n)), m = [];
  for (let h = 1; h < f; h += 1) {
    const p = d + u * h / f;
    m.push({
      x: l.x + Math.cos(p) * a,
      y: l.y + Math.sin(p) * a
    });
  }
  return m;
}
function kn(t, e, r, n, o, a = 36) {
  let s = n - r;
  if (o)
    for (; s <= 0; ) s += 360;
  else
    for (; s >= 0; ) s -= 360;
  const i = Math.max(6, Math.ceil(Math.abs(s) / 360 * a)), c = [];
  for (let l = 0; l <= i; l += 1)
    c.push(_e(t, e, r + s * l / i));
  return c;
}
function Tn(t, e, r, n, o, a, s = 72) {
  let i = n * Math.PI / 180, l = o * Math.PI / 180 - i;
  if (a)
    for (; l <= 0; ) l += Math.PI * 2;
  else
    for (; l >= 0; ) l -= Math.PI * 2;
  const d = Math.max(8, Math.ceil(Math.abs(l) / (Math.PI * 2) * s)), u = {
    x: -e.y * r,
    y: e.x * r
  }, f = [];
  for (let m = 0; m <= d; m += 1) {
    const h = i + l * m / d;
    f.push({
      x: t.x + e.x * Math.cos(h) + u.x * Math.sin(h),
      y: t.y + e.y * Math.cos(h) + u.y * Math.sin(h)
    });
  }
  return f;
}
function Mn(t, e, r, n = 8) {
  if (t.length < 2)
    return [];
  if (t.length === 2 || r <= 1)
    return [...t];
  const o = e ? [...t, t[0]] : t, a = [];
  for (let s = 0; s < o.length - 1; s += 1) {
    const i = o[s - 1] ?? o[s], c = o[s], l = o[s + 1], d = o[s + 2] ?? l;
    for (let u = 0; u < n; u += 1) {
      const f = u / n;
      a.push(Bs(i, c, l, d, f));
    }
  }
  return a.push(o[o.length - 1]), a;
}
function Bs(t, e, r, n, o) {
  const a = o * o, s = a * o;
  return {
    x: 0.5 * (2 * e.x + (-t.x + r.x) * o + (2 * t.x - 5 * e.x + 4 * r.x - n.x) * a + (-t.x + 3 * e.x - 3 * r.x + n.x) * s),
    y: 0.5 * (2 * e.y + (-t.y + r.y) * o + (2 * t.y - 5 * e.y + 4 * r.y - n.y) * a + (-t.y + 3 * e.y - 3 * r.y + n.y) * s)
  };
}
function Ln(t, e = 72) {
  const r = Cn(t.startParameter, t.endParameter), n = Math.max(8, Math.ceil(r / (Math.PI * 2) * e)), o = Us(t), a = [];
  for (let s = 0; s <= n; s += 1) {
    const i = t.startParameter + r * s / n;
    a.push({
      x: t.center.x + t.majorAxis.x * Math.cos(i) + o.x * Math.sin(i),
      y: t.center.y + t.majorAxis.y * Math.cos(i) + o.y * Math.sin(i)
    });
  }
  return a;
}
function Us(t) {
  return {
    x: -t.majorAxis.y * t.ratio,
    y: t.majorAxis.x * t.ratio
  };
}
function Os(t) {
  return Math.abs(Cn(t.startParameter, t.endParameter) - Math.PI * 2) < 1e-4;
}
function Cn(t, e) {
  let r = e - t;
  for (; r < 0; ) r += Math.PI * 2;
  for (; r > Math.PI * 2; ) r -= Math.PI * 2;
  return r || Math.PI * 2;
}
function Se(t) {
  return Math.hypot(t.x, t.y);
}
function kt(t, e) {
  return Math.hypot(e.x - t.x, e.y - t.y);
}
function Nn(t) {
  return Math.atan2(t.y, t.x) * 180 / Math.PI;
}
function Xe(t, e) {
  return {
    x: t.x + e.x,
    y: t.y + e.y
  };
}
function Pr(t, e) {
  return {
    x: t.x * e,
    y: t.y * e
  };
}
function In(t, e) {
  return {
    x: (t.x + e.x) / 2,
    y: (t.y + e.y) / 2
  };
}
function _s(t) {
  if (!t.length)
    return { x: 0, y: 0 };
  const e = t.reduce(
    (r, n) => ({
      x: r.x + n.x,
      y: r.y + n.y
    }),
    { x: 0, y: 0 }
  );
  return {
    x: e.x / t.length,
    y: e.y / t.length
  };
}
function Z(t, e) {
  return {
    x: t.x - e.minX,
    y: e.maxY - t.y
  };
}
function $n(t, e) {
  let r = 1 / 0, n = 1 / 0, o = -1 / 0, a = -1 / 0, s = 0;
  const i = (l) => {
    r = Math.min(r, l.x), n = Math.min(n, l.y), o = Math.max(o, l.x), a = Math.max(a, l.y), s++;
  }, c = (l) => {
    for (const d of l) i(d);
  };
  e && (i({ x: e.minX, y: e.minY }), i({ x: e.maxX, y: e.maxY }));
  for (const l of t)
    switch (l.type) {
      case "line":
        i(l.start), i(l.end);
        break;
      case "construction-line":
      case "point":
        i(l.point);
        break;
      case "dimension":
        i(l.start), i(l.end), c(Dr(Zs(l)));
        break;
      case "circle":
      case "arc":
        i({ x: l.center.x - l.radius, y: l.center.y - l.radius }), i({ x: l.center.x + l.radius, y: l.center.y + l.radius });
        break;
      case "ellipse":
        c(Ln(l, 144));
        break;
      case "polyline":
        c(Xs(rr(l), l.strokeWidth));
        break;
      case "face":
      case "spline":
        c(l.points);
        break;
      case "hatch":
        for (const d of l.loops) c(d);
        break;
      case "text":
        c(Dr(l));
        break;
      case "image":
        c(An(l));
        break;
    }
  return s ? { minX: r, minY: n, maxX: o, maxY: a } : {
    minX: 0,
    minY: 0,
    maxX: 100,
    maxY: 100
  };
}
function Xs(t, e) {
  if (!e || e <= 0)
    return t;
  const r = e / 2;
  return t.flatMap((n) => [
    {
      x: n.x - r,
      y: n.y - r
    },
    {
      x: n.x + r,
      y: n.y + r
    }
  ]);
}
function qs(t) {
  switch (t) {
    case 1:
    case 4:
      return "center";
    case 2:
    case 3:
    case 5:
      return "right";
    default:
      return "left";
  }
}
function Ws(t) {
  switch (t) {
    case 1:
      return "bottom";
    case 2:
      return "middle";
    case 3:
      return "top";
    default:
      return "baseline";
  }
}
function Ys(t) {
  switch (t) {
    case 2:
    case 5:
    case 8:
      return "center";
    case 3:
    case 6:
    case 9:
      return "right";
    default:
      return "left";
  }
}
function Vs(t) {
  switch (t) {
    case 1:
    case 2:
    case 3:
      return "top";
    case 4:
    case 5:
    case 6:
      return "middle";
    case 7:
    case 8:
    case 9:
      return "bottom";
    default:
      return "top";
  }
}
function Hs(t) {
  const e = W(y(t, 11), y(t, 21));
  return e && Se(e) > 1e-9 ? Nn(e) : void 0;
}
function Gs(t) {
  switch (t) {
    case "center":
      return "middle";
    case "right":
      return "end";
    default:
      return "start";
  }
}
function Ks(t) {
  switch (t) {
    case "bottom":
      return "text-after-edge";
    case "middle":
      return "middle";
    case "top":
      return "text-before-edge";
    default:
      return "alphabetic";
  }
}
function jr(t, e) {
  const r = [];
  if (t.rotation && r.push(`rotate(${-t.rotation} ${e.x} ${e.y})`), t.widthFactor !== 1 || t.obliqueAngle) {
    const n = t.obliqueAngle ? ` skewX(${-t.obliqueAngle})` : "";
    r.push(`translate(${e.x} ${e.y}) scale(${t.widthFactor} 1)${n} translate(${-e.x} ${-e.y})`);
  }
  return r.join(" ");
}
function nr(t) {
  return t.replace(/\\P/g, `
`).split(`
`);
}
function Dr(t) {
  const e = nr(t.value), r = Math.max(...e.map((c) => c.length * t.height * 0.58 * t.widthFactor), t.height), n = t.height * Math.max(e.length, 1) * 1.2, o = t.horizontalAlign === "center" ? t.point.x - r / 2 : t.horizontalAlign === "right" ? t.point.x - r : t.point.x, a = t.horizontalAlign === "center" ? t.point.x + r / 2 : t.horizontalAlign === "right" ? t.point.x : t.point.x + r, s = t.verticalAlign === "middle" ? t.point.y - n / 2 : t.verticalAlign === "top" ? t.point.y - n : t.point.y, i = t.verticalAlign === "middle" ? t.point.y + n / 2 : t.verticalAlign === "top" ? t.point.y : t.point.y + n;
  return [
    t.point,
    { x: o, y: s },
    { x: a, y: i }
  ];
}
function Zs(t) {
  return {
    type: "text",
    point: t.textPoint,
    value: t.text,
    height: t.height,
    rotation: 0,
    widthFactor: 1,
    obliqueAngle: 0,
    horizontalAlign: "center",
    verticalAlign: "middle"
  };
}
function Pn(t) {
  return Number(t.toFixed(4)).toString();
}
function te(t) {
  return t.replace(/\r\n/g, `
`).replace(/\\P/g, `
`).replace(/\\~/g, " ").replace(/%%d/gi, "°").replace(/%%p/gi, "±").replace(/%%c/gi, "Ø").replace(/\\[Ss]([^;]*);/g, (e, r) => r.replace(/[#$^]/g, "/")).replace(/\\[AaCcFfHhWwQqTt][^;]*;/g, "").replace(/\\[LlOoKk]/g, "").replace(/\\U\+([\da-f]{4})/gi, (e, r) => String.fromCharCode(parseInt(r, 16))).replace(/\\([{}\\])/g, "$1").replace(/[{}]/g, "");
}
function W(t, e) {
  if (!(t == null || e == null || !Number.isFinite(t) || !Number.isFinite(e)))
    return { x: t, y: e };
}
function ct(t) {
  let e, r, n, o, a, s, i, c, l = 0;
  for (const d of t)
    switch (d.code) {
      case 8:
        l & 1 || (e = d.value.trim() || void 0, l |= 1);
        break;
      case 62:
        l & 2 || (r = Number(d.value), l |= 2);
        break;
      case 420:
        l & 4 || (n = Number(d.value), l |= 4);
        break;
      case 440:
        l & 8 || (o = Number(d.value), l |= 8);
        break;
      case 60:
        l & 16 || (a = Number(d.value), l |= 16);
        break;
      case 6:
        l & 32 || (s = d.value.trim() || void 0, l |= 32);
        break;
      case 48:
        l & 64 || (i = Number(d.value), l |= 64);
        break;
      case 370:
        l & 128 || (c = Number(d.value), l |= 128);
        break;
    }
  return {
    layer: e,
    colorIndex: Number.isFinite(r) ? r : void 0,
    trueColor: _t(n),
    opacity: Ae(o),
    entityVisible: ir(a),
    lineType: re(s),
    lineTypeScale: Nt(i),
    lineWeight: oe(c)
  };
}
function re(t) {
  const e = t?.trim();
  if (!(!e || /^by(layer|block)$/i.test(e) || /^continuous$/i.test(e)))
    return ne(e);
}
function ne(t) {
  const e = t?.trim();
  return e ? e.toUpperCase() : void 0;
}
function jn(t) {
  return t.trim().toUpperCase();
}
function oe(t) {
  if (!(t == null || !Number.isFinite(t) || t <= 0))
    return Math.max(t / 100, 0.2);
}
function Nt(t) {
  if (!(t == null || !Number.isFinite(t) || t <= 0))
    return t;
}
function Js(t, e, r = 1) {
  const n = Nt(r) ?? 1, o = Dn(e, n);
  if (o)
    return o;
  if (t) {
    if (/DASHDOT|CENTER/.test(t))
      return Pe([8, 3, 1.5, 3], n);
    if (/DOT/.test(t))
      return Pe([1.5, 3], n);
    if (/DASH|HIDDEN|BORDER|PHANTOM/.test(t))
      return Pe([7, 4], n);
  }
}
function Dn(t, e = 1) {
  const r = t?.filter((a) => Number.isFinite(a)) ?? [];
  if (!r.length || !r.some((a) => Math.abs(a) > 1e-9))
    return;
  const n = Math.max(...r.map((a) => Math.abs(a))), o = Math.max(n * 0.1, 0.1);
  return r.map((a) => {
    const s = Math.abs(a) < 1e-9 ? o : Math.abs(a);
    return Rn(s * e);
  }).join(" ");
}
function Pe(t, e) {
  return t.map((r) => Rn(r * e)).join(" ");
}
function Rn(t) {
  return String(Number(t.toFixed(4)));
}
function $t(t) {
  return String(Number(t.toFixed(6)));
}
function or(t) {
  return t.filter((e, r) => {
    const n = t[r - 1];
    return !zn(n, e);
  });
}
function zn(t, e) {
  return !!(t && e && Math.abs(t.x - e.x) < 1e-9 && Math.abs(t.y - e.y) < 1e-9);
}
function Qs(t, e) {
  zn(t[t.length - 1], e) || t.push(e);
}
function ge(t, e) {
  const r = [t, e].filter((n) => typeof n == "number" && Number.isFinite(n) && n > 0);
  if (r.length)
    return r.reduce((n, o) => n + o, 0) / r.length;
}
function ar(t, e) {
  if (t != null && Number.isFinite(t) && t > 0)
    return t;
  const r = e.filter((n) => typeof n == "number" && Number.isFinite(n) && n > 0);
  if (r.length)
    return r.reduce((n, o) => n + o, 0) / r.length;
}
function Ut(t, e, r) {
  const n = [];
  let o;
  for (const a of t) {
    if (a.code === e) {
      o = Number(a.value);
      continue;
    }
    if (a.code === r && o != null) {
      const s = Number(a.value);
      Number.isFinite(o) && Number.isFinite(s) && n.push({
        x: o,
        y: s
      }), o = void 0;
    }
  }
  return n;
}
function y(t, e) {
  for (const r of t)
    if (r.code === e) {
      const n = Number(r.value);
      return Number.isFinite(n) ? n : void 0;
    }
}
function ti(t, e) {
  return t.filter((r) => r.code === e).map((r) => Number(r.value)).filter((r) => Number.isFinite(r));
}
function K(t, e) {
  return t.find((n) => n.code === e)?.value.trim() || void 0;
}
function ei(t) {
  for (let e = 0; e < t.length; e += 1) {
    const r = t[e];
    if (r?.code === 360 || r?.code === 340)
      return r.value;
    if (r?.code === 1001 && /^ACAD_IMAGE_DICT$/i.test(r.value)) {
      const n = t.slice(e + 1).find((o) => o.code === 360 || o.code === 340)?.value;
      if (n)
        return n;
    }
  }
}
function ri(t) {
  const e = /* @__PURE__ */ new Map();
  let r = !1, n = !1, o = 0;
  for (; o < t.length; ) {
    const a = t[o];
    if (a.code === 0 && a.value === "SECTION" && t[o + 1]?.code === 2 && t[o + 1]?.value === "TABLES") {
      r = !0, o += 2;
      continue;
    }
    if (r && a.code === 0 && a.value === "ENDSEC") {
      r = !1, n = !1, o += 1;
      continue;
    }
    if (!r) {
      o += 1;
      continue;
    }
    if (a.code === 0 && a.value === "TABLE" && t[o + 1]?.code === 2 && t[o + 1]?.value === "LTYPE") {
      n = !0, o += 2;
      continue;
    }
    if (n && a.code === 0 && a.value === "ENDTAB") {
      n = !1, o += 1;
      continue;
    }
    if (!n || a.code !== 0 || a.value !== "LTYPE") {
      o += 1;
      continue;
    }
    const s = [];
    for (o += 1; o < t.length && t[o]?.code !== 0; )
      s.push(t[o]), o += 1;
    const i = ni(s), c = ne(i?.name);
    i && c && e.set(c, i);
  }
  return e;
}
function ni(t) {
  const e = K(t, 2);
  if (!e)
    return;
  const r = ti(t, 49);
  return {
    name: ne(e) ?? e,
    description: K(t, 3),
    pattern: r,
    dashArray: Dn(r)
  };
}
function oi(t) {
  const e = /* @__PURE__ */ new Map();
  let r = !1, n = 0;
  for (; n < t.length; ) {
    const o = t[n];
    if (o.code === 0 && o.value === "SECTION" && t[n + 1]?.code === 2 && t[n + 1]?.value === "OBJECTS") {
      r = !0, n += 2;
      continue;
    }
    if (r && o.code === 0 && o.value === "ENDSEC") {
      r = !1, n += 1;
      continue;
    }
    if (!r || o.code !== 0 || o.value !== "IMAGEDEF") {
      n += 1;
      continue;
    }
    const a = [];
    for (n += 1; n < t.length && t[n]?.code !== 0; )
      a.push(t[n]), n += 1;
    const s = ai(a);
    s && e.set(jn(s.handle), s);
  }
  return e;
}
function ai(t) {
  const e = K(t, 5);
  if (e)
    return {
      handle: e,
      source: K(t, 1),
      width: y(t, 10),
      height: y(t, 20)
    };
}
function si(t, e) {
  const r = /* @__PURE__ */ new Map();
  let n = !1, o = !1, a = 0;
  for (; a < t.length; ) {
    const s = t[a];
    if (s.code === 0 && s.value === "SECTION" && t[a + 1]?.code === 2 && t[a + 1]?.value === "TABLES") {
      n = !0, a += 2;
      continue;
    }
    if (n && s.code === 0 && s.value === "ENDSEC") {
      n = !1, o = !1, a += 1;
      continue;
    }
    if (!n) {
      a += 1;
      continue;
    }
    if (s.code === 0 && s.value === "TABLE" && t[a + 1]?.code === 2 && t[a + 1]?.value === "LAYER") {
      o = !0, a += 2;
      continue;
    }
    if (o && s.code === 0 && s.value === "ENDTAB") {
      o = !1, a += 1;
      continue;
    }
    if (!o || s.code !== 0 || s.value !== "LAYER") {
      a += 1;
      continue;
    }
    const i = [];
    for (a += 1; a < t.length && t[a]?.code !== 0; )
      i.push(t[a]), a += 1;
    const c = ii(i, e);
    c && r.set(Ot(c.name), c);
  }
  return r;
}
function ii(t, e) {
  const r = K(t, 2);
  if (!r)
    return;
  const n = y(t, 62), o = n == null ? void 0 : Math.abs(n), a = re(K(t, 6)), s = a ? e.get(a)?.pattern : void 0, i = _t(y(t, 420)), c = y(t, 70) ?? 0, l = !!(c & 1), d = !!(c & 4);
  return {
    name: r,
    colorIndex: o,
    trueColor: i,
    color: i ?? sr(o),
    opacity: Ae(y(t, 440)),
    lineType: a,
    lineTypePattern: s,
    lineWeight: oe(y(t, 370)),
    frozen: l,
    locked: d,
    visible: (n == null ? !0 : n >= 0) && !l
  };
}
function ci(t) {
  const e = new Map(t.layerStyles.map((r) => [Ot(r.name), r]));
  return t.layers.map((r) => {
    const n = e.get(Ot(r));
    return {
      id: r,
      name: r,
      color: n?.color,
      visible: n?.visible ?? !0
    };
  });
}
function Bn(t, e, r, n = 1) {
  for (const o of t) {
    const a = o.layer ? e.get(Ot(o.layer)) : void 0, s = o.trueColor ?? sr(o.colorIndex), i = o.lineType ?? a?.lineType, c = o.lineTypePattern ?? Un(i, r) ?? a?.lineTypePattern, l = li(o.lineTypeScale, n);
    o.lineType = i, o.lineTypePattern = c, o.lineTypeScale = l, o.lineWeight ??= a?.lineWeight, o.trueColor ??= a?.trueColor, o.opacity ??= a?.opacity, o.color = s ?? a?.color ?? jt, o.visible = (o.entityVisible ?? !0) && (a?.visible ?? !0);
  }
  return t;
}
function li(t, e) {
  const r = Nt(t) ?? 1, n = Nt(e) ?? 1, o = r * n;
  return Math.abs(o - 1) < 1e-9 ? void 0 : o;
}
function Un(t, e) {
  const r = ne(t);
  return r ? e.get(r)?.pattern : void 0;
}
function sr(t) {
  if (t == null)
    return;
  const e = Math.abs(t);
  return e === 0 || e === 256 ? void 0 : {
    1: "#ff0000",
    2: "#ffff00",
    3: "#00ff00",
    4: "#00ffff",
    5: "#0000ff",
    6: "#ff00ff",
    7: jt,
    8: "#808080",
    9: "#c0c0c0"
  }[e] ?? void 0;
}
function _t(t) {
  if (t == null || !Number.isFinite(t))
    return;
  const e = Math.trunc(t) & 16777215, r = e >> 16 & 255, n = e >> 8 & 255, o = e & 255;
  return `#${je(r)}${je(n)}${je(o)}`;
}
function je(t) {
  return t.toString(16).padStart(2, "0");
}
function Ae(t) {
  if (t == null || !Number.isFinite(t) || t < 0)
    return;
  const e = Math.trunc(t);
  if (e <= 90)
    return Number(Math.max(0, Math.min(1, 1 - e / 100)).toFixed(3));
  if ((e & 33554432) === 33554432)
    return Number(Math.max(0, Math.min(1, (e & 255) / 255)).toFixed(3));
}
function ir(t) {
  if (!(t == null || !Number.isFinite(t)))
    return t !== 1;
}
function On(t) {
  const e = /* @__PURE__ */ new Set();
  for (const r of t) {
    const n = r.trim();
    n && e.add(n);
  }
  return [...e].sort();
}
function Ot(t) {
  return t.trim().toLowerCase();
}
function Xt(t) {
  return t.trim().toLowerCase();
}
function ae(t) {
  return [...new Set(t)];
}
function ui(t) {
  const e = /* @__PURE__ */ new Map();
  let r = !1, n = !1, o = 0;
  for (; o < t.length; ) {
    const a = t[o];
    if (a.code === 0 && a.value === "SECTION" && t[o + 1]?.code === 2 && t[o + 1]?.value === "TABLES") {
      r = !0, o += 2;
      continue;
    }
    if (r && a.code === 0 && a.value === "ENDSEC") {
      r = !1, n = !1, o += 1;
      continue;
    }
    if (!r) {
      o += 1;
      continue;
    }
    if (a.code === 0 && a.value === "TABLE" && t[o + 1]?.code === 2 && t[o + 1]?.value === "STYLE") {
      n = !0, o += 2;
      continue;
    }
    if (n && a.code === 0 && a.value === "ENDTAB") {
      n = !1, o += 1;
      continue;
    }
    if (!n || a.code !== 0 || a.value !== "STYLE") {
      o += 1;
      continue;
    }
    const s = [];
    for (o += 1; o < t.length && t[o]?.code !== 0; )
      s.push(t[o]), o += 1;
    const i = di(s);
    i && e.set(mt(i.name), i);
  }
  return e;
}
function di(t) {
  const e = K(t, 2);
  if (!e)
    return;
  const r = K(t, 3), n = K(t, 4);
  return {
    name: e,
    fontFile: r,
    bigFontFile: n,
    ...(y(t, 70) ?? 0) & 4 ? { vertical: !0 } : {},
    fontFamily: r && !Ee(r) ? _n(r) : void 0
  };
}
async function fi(t, e, r, n, o) {
  if (!e)
    return t;
  const a = /* @__PURE__ */ new Set(), s = [];
  for (const l of t.entities) {
    if (wt(o), l.type !== "image" || !l.source || cr(l.source)) {
      s.push(l);
      continue;
    }
    const d = l.source, u = await e({
      family: "cad",
      sourceFormat: r,
      source: d,
      relation: "image",
      handle: l.imageDefHandle,
      name: d.split(/[\\/]/).pop() ?? d
    });
    wt(o);
    const f = mi(u, n);
    for (const m of f.warnings)
      a.add(m);
    s.push({
      ...l,
      source: f.source ?? l.source
    });
  }
  const i = new Map(t.textStyles.map((l) => [mt(l.name), l])), c = Tt(t.entities, i);
  return {
    ...t,
    entities: s,
    warnings: ae([
      ...t.warnings.filter((l) => !c.includes(l)),
      ...Tt(s, i),
      ...a
    ])
  };
}
function mi(t, e) {
  return t ? typeof t == "string" ? {
    source: t,
    warnings: []
  } : t instanceof Blob || ArrayBuffer.isView(t) || t instanceof ArrayBuffer ? {
    source: ye(t, e),
    warnings: []
  } : {
    source: ye(t.source, e),
    warnings: t.warnings ?? []
  } : { warnings: [] };
}
function ye(t, e) {
  if (t) {
    if (typeof t == "string")
      return t;
    if (t instanceof Blob) {
      const r = URL.createObjectURL(t);
      return e.add(r), r;
    }
    if (ArrayBuffer.isView(t)) {
      const r = new Uint8Array(t.buffer, t.byteOffset, t.byteLength);
      return ye(new Blob([new Uint8Array(r)]), e);
    }
    if (t instanceof ArrayBuffer)
      return ye(new Blob([t]), e);
  }
}
function wt(t) {
  if (t?.aborted) throw new DOMException("CAD preview aborted.", "AbortError");
}
async function pi(t, e, r, n, o) {
  const a = new Map(e.textStyles.map((w) => [mt(w.name), w])), s = /* @__PURE__ */ new Map(), i = /* @__PURE__ */ new Map(), c = /* @__PURE__ */ new Map(), l = /* @__PURE__ */ new Set(), d = /* @__PURE__ */ new Set(), u = /* @__PURE__ */ new Set(), f = { instructions: 2e6, strokes: 2e5 }, m = { ...e.bounds };
  let h = 32 * 1024 * 1024;
  const p = async (w) => {
    if (s.has(w)) return s.get(w);
    if (s.size >= 64 || h <= 0) {
      u.add("SHX sidecars exceed the drawing preview resource limit.");
      return;
    }
    s.set(w, void 0);
    try {
      const x = await Et(Promise.resolve(r({
        family: "cad",
        sourceFormat: n,
        source: w,
        relation: "font",
        name: w.split(/[\\/]/).pop() ?? w
      })), o);
      if (wt(o), !x) return;
      const I = typeof x == "object" && !(x instanceof ArrayBuffer || x instanceof Blob || ArrayBuffer.isView(x)), j = I ? x.source : x;
      if (I) for (const F of x.warnings ?? []) u.add(F);
      if (!j) return;
      d.add(w);
      const k = await hi(j, Math.min(h, un), o);
      h -= k.byteLength;
      const E = Ra(k, e.header.textEncoding);
      return s.set(w, E), E;
    } catch (x) {
      wt(o), d.add(w), u.add(`SHX font "${w}" could not be used (${x instanceof Error ? x.message : "read failed"}). Browser text is used where needed.`);
      return;
    }
  };
  for (const [w, x] of e.entities.entries()) {
    if (x.type !== "text") continue;
    if (x !== t.entities[w]) {
      x.fontFile && l.add(x.fontFile);
      continue;
    }
    const I = a.get(mt(x.styleName ?? "STANDARD")), j = we(x.fontFile), k = we(I?.bigFontFile);
    if (!j && !k || (wt(o), x.fontFamily && !j)) continue;
    const E = j ? await p(j) : void 0, F = k ? await p(k) : void 0;
    if (!E && !F || !Number.isFinite(x.height) || x.height <= 0) continue;
    if (x.verticalText || I?.vertical) {
      u.add("Vertical SHX text uses browser fallback.");
      continue;
    }
    const S = f.strokes > 0 && Ba(
      nr(x.value),
      E,
      F,
      x.height,
      x.horizontalAlign,
      x.verticalAlign,
      f
    );
    if (!S) {
      const R = [j, k].filter(Boolean).join(", "), U = f.strokes <= 0 || f.instructions <= 0 ? "preview limit reached" : F?.bigFont && !F.encoding ? "drawing code page is unavailable or a glyph is unsupported" : "glyphs are missing or unsupported";
      u.add(`SHX text (${R}) uses browser fallback: ${U}.`);
      continue;
    }
    c.set(x, { path: S.path, bounds: S.bounds });
    for (const [R, U] of [[j, E], [k, F]])
      R && U && S.fonts.has(U) && i.set(JSON.stringify([R, x.styleName]), {
        fontFile: R,
        styleName: x.styleName,
        status: "available",
        source: "application"
      });
    const $ = x.rotation * Math.PI / 180, b = Math.cos($), L = Math.sin($), D = Math.tan(x.obliqueAngle * Math.PI / 180);
    for (const R of [S.bounds.minX, S.bounds.maxX])
      for (const U of [S.bounds.minY, S.bounds.maxY]) {
        const z = (R - U * D) * x.widthFactor, X = x.point.x + b * z + L * U, G = x.point.y + L * z - b * U;
        !Number.isFinite(X) || !Number.isFinite(G) || (m.minX = Math.min(m.minX, X), m.maxX = Math.max(m.maxX, X), m.minY = Math.min(m.minY, G), m.maxY = Math.max(m.maxY, G));
      }
  }
  if (!d.size && !u.size) return e;
  const v = Tt(e.entities, a, l), A = Tt(e.entities, a, /* @__PURE__ */ new Set([...l, ...d]));
  return {
    ...e,
    bounds: m,
    shxPaths: c,
    shxFonts: [...i.values()],
    warnings: ae([...e.warnings.filter((w) => !v.includes(w)), ...A, ...u])
  };
}
async function hi(t, e, r) {
  const n = (o) => {
    if (o > e) throw new Error("SHX font exceeds the byte limit");
  };
  if (typeof t == "string") {
    const o = await fetch(t, { signal: r });
    if (!o.ok || !o.body) throw new Error(`Unable to read SHX resource (HTTP ${o.status})`);
    const a = o.body.getReader(), s = [];
    let i = 0;
    try {
      for (n(Number(o.headers.get("content-length"))); ; ) {
        const { done: d, value: u } = await a.read();
        if (d) break;
        i += u.byteLength, n(i), s.push(u);
      }
    } catch (d) {
      throw a.cancel().catch(() => {
      }), d;
    } finally {
      a.releaseLock();
    }
    const c = new Uint8Array(i);
    let l = 0;
    for (const d of s)
      c.set(d, l), l += d.byteLength;
    return c;
  }
  return t instanceof Blob ? (n(t.size), new Uint8Array(await Et(t.arrayBuffer(), r))) : (n(t.byteLength), ArrayBuffer.isView(t) ? new Uint8Array(t.buffer, t.byteOffset, t.byteLength) : new Uint8Array(t));
}
function xi(t, e) {
  const r = [], n = /* @__PURE__ */ new Set();
  for (const [o, a] of t.entities.entries()) {
    if (a.type !== "text") continue;
    a.styleName && n.add(mt(a.styleName));
    const s = e.entities[o];
    if (s.type !== "text" || e.shxPaths?.has(s)) continue;
    const i = s !== a;
    r.push({
      fontFamily: a.fontFamily,
      fontFile: a.fontFile,
      styleName: a.styleName,
      resolvedFontFamily: i ? s.fontFamily : void 0,
      source: i ? "application" : void 0
    });
  }
  for (const o of t.textStyles) {
    n.has(mt(o.name)) || r.push({ fontFamily: o.fontFamily, fontFile: o.fontFile, styleName: o.name });
    const a = we(o.bigFontFile) ?? o.bigFontFile;
    a && !e.shxFonts?.some((s) => s.fontFile === a && mt(s.styleName ?? "STANDARD") === mt(o.name)) && r.push({ fontFile: a, styleName: o.name });
  }
  return r;
}
function gi(t, e, r) {
  if (!e)
    return t;
  const n = /* @__PURE__ */ new Set(), o = /* @__PURE__ */ new Set(), a = t.entities.map((c) => {
    if (c.type !== "text")
      return c;
    const l = yi(
      e({
        family: "cad",
        sourceFormat: r,
        fontFamily: c.fontFamily,
        fontFile: c.fontFile,
        styleName: c.styleName,
        text: c.value
      })
    );
    for (const d of l.warnings)
      n.add(d);
    return l.fontFamily ? (c.fontFile && o.add(c.fontFile), {
      ...c,
      fontFamily: l.fontFamily
    }) : c;
  }), s = new Map(t.textStyles.map((c) => [mt(c.name), c])), i = Tt(t.entities, s);
  return {
    ...t,
    entities: a,
    warnings: ae([
      ...t.warnings.filter((c) => !i.includes(c)),
      ...Tt(a, s, o),
      ...n
    ])
  };
}
function yi(t) {
  return t ? typeof t == "string" ? {
    fontFamily: t,
    warnings: []
  } : {
    fontFamily: t.fontFamily,
    warnings: t.warnings ?? []
  } : { warnings: [] };
}
function Tt(t, e, r = /* @__PURE__ */ new Set()) {
  const n = /* @__PURE__ */ new Set(), o = t.filter((i) => i.type === "text"), a = t.filter((i) => i.type === "image"), s = /* @__PURE__ */ new Set();
  for (const i of e.values()) {
    i.fontFile && Ee(i.fontFile) && !r.has(i.fontFile) && s.add(i.fontFile);
    const c = we(i.bigFontFile);
    c && !r.has(c) && s.add(c);
  }
  for (const i of o)
    i.styleName && !e.has(mt(i.styleName)) && n.add(`DXF text style "${i.styleName}" was referenced but not found; browser fallback fonts are used.`);
  s.size && n.add(`DXF references SHX font files (${[...s].sort().join(", ")}), which browsers cannot render directly; CSS fallback fonts are used.`);
  for (const i of a) {
    if (!i.source) {
      n.add(
        i.imageDefHandle ? `DXF IMAGE references IMAGEDEF "${i.imageDefHandle}" but no image path was found; placeholder is shown.` : "DXF IMAGE is missing an IMAGEDEF reference; placeholder is shown."
      );
      continue;
    }
    cr(i.source) || n.add(`DXF IMAGE source "${i.source}" requires an application resource resolver; placeholder is shown.`);
  }
  return [...n];
}
function De(t) {
  const e = "system-ui, sans-serif";
  return t ? `"${t.replace(/"/g, "")}", ${e}` : e;
}
function _n(t) {
  const e = t.split(/[\\/]/).pop() ?? t;
  return e.replace(/\.(ttf|otf|ttc|woff2?|fon)$/i, "").replace(/[_-]+/g, " ").trim() || e;
}
function Ee(t) {
  return /\.shx$/i.test(t.trim());
}
function we(t) {
  const e = t?.trim();
  if (e) {
    if (Ee(e)) return e;
    if (/^[^.]+$/.test(e.split(/[\\/]/).pop() ?? "")) return `${e}.shx`;
  }
}
function cr(t) {
  return !!(t && /^(data:image\/|blob:|https?:\/\/)/i.test(t.trim()));
}
function mt(t) {
  return t.trim().toLowerCase();
}
async function wi(t, e, r) {
  if (typeof t == "string") {
    if (t.trimStart().toLowerCase().startsWith("data:"))
      return vi(t, e);
    const n = await fetch(t, { signal: r });
    if (!n.ok)
      throw new Error(`Failed to load CAD source: ${n.status} ${n.statusText}`.trim());
    return Yt(new Uint8Array(await n.arrayBuffer()), e);
  }
  return t instanceof Blob ? Yt(new Uint8Array(await t.arrayBuffer()), e) : ArrayBuffer.isView(t) ? Yt(new Uint8Array(t.buffer, t.byteOffset, t.byteLength), e) : t instanceof ArrayBuffer ? Yt(new Uint8Array(t), e) : String(t);
}
function Yt(t, e) {
  const r = new TextDecoder();
  if (e === "dxf" && !(t[0] === 239 && t[1] === 187 && t[2] === 191)) {
    const n = r.decode(t.subarray(0, 65536)), o = pn(hn(n)).get("HEADER") ?? [], a = o.find((i, c) => i.code === 1 && o[c - 1]?.code === 9 && o[c - 1]?.value === "$ACADVER")?.value.match(/^AC(\d{4})$/)?.[1], s = xn(o).textEncoding;
    if (s && (!a || Number(a) < 1021)) {
      if (!a)
        try {
          return new TextDecoder("utf-8", { fatal: !0 }).decode(t);
        } catch {
        }
      try {
        return new TextDecoder(s).decode(t);
      } catch {
      }
    }
  }
  return r.decode(t);
}
function vi(t, e) {
  const r = t.indexOf(",");
  if (r < 0)
    return t;
  const n = t.slice(0, r).toLowerCase(), o = t.slice(r + 1);
  if (n.includes(";base64")) {
    const a = atob(o), s = Uint8Array.from(a, (i) => i.charCodeAt(0));
    return Yt(s, e);
  }
  return decodeURIComponent(o);
}
function Xn(t) {
  return String(t ?? "").trim().replace(/^\./, "").toLowerCase();
}
function Ei(t) {
  const e = Ma(t, {
    drivers: [Xa()],
    routes: Oa(),
    locale: "zh-CN"
  });
  return async (r, n) => {
    const o = r.pathname.split("/").at(-1), a = o?.split(".").at(-1);
    if (r.origin !== location.origin || a !== "dxf" && a !== "kicad_pcb")
      throw new Error("预览文件格式无效");
    const s = await fetch(r, { signal: n });
    if (!s.ok) throw new Error("预览文件暂时无法读取");
    const i = await s.arrayBuffer();
    if (n.throwIfAborted(), await e.preview(i, { extension: a, name: o }), n.throwIfAborted(), !t.querySelector(".cadv-canvas")) throw new Error("文件没有可显示的图形");
  };
}
export {
  Kt as a,
  Ai as b,
  zt as c,
  sn as d,
  so as e,
  vo as f,
  eo as g,
  Si as h,
  it as i,
  Lo as j,
  Eo as k,
  Re as l,
  Ye as m,
  ve as n,
  wo as o,
  bi as p,
  Fi as q,
  ko as r,
  St as s,
  se as t,
  Ei as u,
  Et as w
};
