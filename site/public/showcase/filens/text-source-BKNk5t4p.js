import { w as m } from "./showcase-e-PYSXXG.js";
const w = 256 * 1024, A = 32768, N = 64 * 1024;
function B(t, i, e) {
  if (t[0] === 255 && t[1] === 254 && t[2] === 0 && t[3] === 0 || t[0] === 0 && t[1] === 0 && t[2] === 254 && t[3] === 255)
    throw new Error("UTF-32 text previews are not supported.");
  const n = /charset\s*=\s*(?:"([^"]+)"|'([^']+)'|([^;\s]+))/i.exec(i ?? ""), r = t[0] === 255 && t[1] === 254 ? "utf-16le" : t[0] === 254 && t[1] === 255 ? "utf-16be" : t[0] === 239 && t[1] === 187 && t[2] === 191 ? "utf-8" : n?.slice(1).find(Boolean)?.trim() ?? "utf-8";
  try {
    return new TextDecoder(r, e);
  } catch {
    throw new Error(`Unsupported text encoding: ${r}.`);
  }
}
function M(t, i) {
  const e = B(t, i, { fatal: !0 }), n = e.encoding, r = [];
  let s;
  try {
    s = e.decode(t);
  } catch {
    s = new TextDecoder(n).decode(t), r.push(S(n));
  }
  const a = Math.min(s.length, A);
  if (s.includes("\0")) throw C();
  return b(L(s, a), a), { text: s, encoding: n, warnings: r };
}
function L(t, i) {
  let e = 0;
  for (let n = 0; n < i; n++) {
    const r = t.charCodeAt(n);
    (r < 9 || r > 13 && r < 27 || r > 27 && r < 32 || r === 127) && e++;
  }
  return e;
}
function C() {
  return new Error("This file contains binary data and cannot be displayed as text.");
}
function b(t, i) {
  if (t > Math.max(2, i / 100)) throw C();
}
function S(t) {
  return `Invalid ${t} text was decoded with replacement characters. Specify the source charset when opening a legacy text file.`;
}
class P {
  constructor(i, e) {
    this.parts = i, this.length = e;
    let n = 0;
    for (const r of i)
      n += r.length, this.starts.push(n);
  }
  starts = [0];
  lastPart = 0;
  partAt(i) {
    if (this.starts[this.lastPart] <= i && i < this.starts[this.lastPart + 1]) return this.lastPart;
    let e = 0, n = this.parts.length;
    for (; e + 1 < n; ) {
      const r = e + n >>> 1;
      this.starts[r] <= i ? e = r : n = r;
    }
    return this.lastPart = e;
  }
  charCodeAt(i) {
    if (i < 0 || i >= this.length) return NaN;
    const e = this.partAt(i);
    return this.parts[e].charCodeAt(i - this.starts[e]);
  }
  slice(i = 0, e = this.length) {
    if (e = Math.min(e, this.length), e <= i) return "";
    const n = this.partAt(i), r = this.partAt(e - 1);
    if (n === r) return this.parts[n].slice(i - this.starts[n], e - this.starts[n]);
    const s = [this.parts[n].slice(i - this.starts[n])];
    for (let a = n + 1; a < r; a++) s.push(this.parts[a]);
    return s.push(this.parts[r].slice(0, e - this.starts[r])), s.join("");
  }
  *chunks(i = 0) {
    for (let e = this.partAt(i); e < this.parts.length && this.starts[e] < this.length; e++) {
      const n = this.parts[e], r = this.starts[e];
      yield n.slice(Math.max(i - r, 0), this.length - r);
    }
  }
}
function R(t, i, e = 0) {
  if (e >= t.length) return 0;
  let n = 1, r = e, s = !1;
  for (const a of typeof t == "string" ? [t.slice(e)] : t.chunks(e)) {
    let c = 0;
    for (s && (c = +(a.charCodeAt(0) === 10), n++, i?.(r + c), s = !1); c < a.length; c++) {
      const l = a.charCodeAt(c);
      if (l === 13) {
        if (c + 1 === a.length) {
          s = !0;
          break;
        }
        a.charCodeAt(c + 1) === 10 && c++;
      } else if (l !== 10) continue;
      n++, i?.(r + c + 1);
    }
    r += a.length;
  }
  return s && (n++, i?.(r)), n;
}
function _(t, i) {
  for (let e = t.length - 1; e >= 0; e--) {
    const n = t[e];
    i -= n.length;
    const r = n.lastIndexOf("\r", n.length - 1 - +(e === t.length - 1)), s = n.lastIndexOf(`
`);
    if (s >= 0 && s > r) {
      const a = s ? n.charCodeAt(s - 1) === 13 : t[e - 1]?.endsWith("\r");
      return i + s - +!!a;
    }
    if (r >= 0 && (e < t.length - 1 || r < n.length - 1)) return i + r;
  }
  return 0;
}
async function U(t, i, e, n) {
  const r = new Uint8Array(4), s = [], a = [], c = [];
  let l = 0, g, d, u = 0, p = 0, y = 0, v = N, I = 0;
  function x() {
    a.length && (s.push(a.join("")), a.length = 0);
  }
  function T(h, o) {
    try {
      g?.decode(h, { stream: o });
    } catch {
      c.push(S(d.encoding)), g = void 0;
    }
    const f = d.decode(h, { stream: o });
    if (f.includes("\0")) throw C();
    if (p < A) {
      const k = Math.min(f.length, A - p);
      y += L(f, k), p += k, p === A && b(y, p);
    }
    f && (u += f.length, f.length >= 4096 ? (x(), s.push(f)) : (a.push(f), a.length === 128 && x()));
  }
  function E(h) {
    g = B(h, i, { fatal: !0 }), d = new TextDecoder(g.encoding), T(h, !0);
  }
  for await (let h of t) {
    if (e?.throwIfAborted(), !d) {
      const o = Math.min(h.length, r.length - l);
      if (r.set(h.subarray(0, o), l), l += o, l < r.length) continue;
      E(r), h = h.subarray(o);
    }
    for (let o = 0; o < h.length; o += w)
      T(h.subarray(o, o + w), !0);
    if (n && u >= v) {
      x();
      const o = _(s, u);
      o > I && (I = o, n({ text: new P(s.slice(), o), encoding: d.encoding, warnings: c.slice() })), v = u * 2;
    }
  }
  return e?.throwIfAborted(), d || E(r.subarray(0, l)), T(r.subarray(0, 0), !1), b(y, p), x(), { text: u <= w ? s.join("") : new P(s, u), encoding: d.encoding, warnings: c };
}
async function* D(t, i) {
  const e = t.getReader(), n = () => {
    e.cancel().catch(() => {
    });
  };
  i?.addEventListener("abort", n, { once: !0 });
  let r = !1;
  try {
    for (i?.throwIfAborted(); ; ) {
      const s = await e.read();
      if (i?.throwIfAborted(), s.done) {
        r = !0;
        return;
      }
      yield s.value;
    }
  } finally {
    i?.removeEventListener("abort", n), r || n(), e.releaseLock();
  }
}
async function* F(t, i) {
  for (let e = 0; e < t.size; e += w)
    i?.throwIfAborted(), yield new Uint8Array(await m(t.slice(e, e + w).arrayBuffer(), i));
}
async function $(t, i, e) {
  const { signal: n } = i;
  n?.throwIfAborted();
  let r = i.descriptor.contentType, s;
  if (typeof t == "string") {
    const a = await fetch(t, { signal: n });
    if (!a.ok || n?.aborted)
      throw a.body?.cancel().catch(() => {
      }), n?.throwIfAborted(), new Error(`Failed to load text preview source: ${a.status} ${a.statusText}`.trim());
    if (/charset\s*=/i.test(r ?? "") || (r = a.headers.get("content-type") ?? r), a.body) return U(D(a.body, n), r, n, e);
    s = new Uint8Array(await m(a.arrayBuffer(), n));
  } else if (ArrayBuffer.isView(t))
    s = new Uint8Array(t.buffer, t.byteOffset, t.byteLength);
  else if (t instanceof ArrayBuffer) s = new Uint8Array(t);
  else if (t instanceof Blob) {
    if (/charset\s*=/i.test(r ?? "") || (r = t.type || r), t.size > w) return U(F(t, n), r, n, e);
    s = new Uint8Array(await m(t.arrayBuffer(), n));
  } else s = new TextEncoder().encode(String(t));
  return n?.throwIfAborted(), M(s, r);
}
export {
  B as a,
  R as c,
  $ as r
};
