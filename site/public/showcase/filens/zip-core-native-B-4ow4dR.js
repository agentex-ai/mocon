const ia = "/";
const vr = new Date(1980, 0, 1), N = void 0, oa = "Local file header not found", sa = "Overlapping entry found", pn = "Zip64 extra field not found", Yt = "undefined", ct = "function", un = "string", aa = "number", ki = "boolean", Dt = new Uint8Array(), ca = Symbol.asyncDispose || Symbol(), ua = "filenameEncoding", fa = "commentEncoding", la = "decodeText", _a = "extractPrependedData", Ea = "extractAppendedData", Ta = "password", Ra = "rawPassword", Aa = "passThrough", da = "signal", Ia = "checkPasswordOnly", ha = "checkOverlappingEntryOnly", Sa = "checkOverlappingEntry", Wi = "checkAmbiguity", Na = "checkLocalDirectory", ga = "checkLocalFilename", Da = "checkSignature", Oa = "checkCrc32", ma = "checkAuthenticationCode", pa = "useWebWorkers", wa = "useCompressionStream", La = "preventClose", Xi = "strictness", ba = "filenameValidation", Pa = "normalizeFilename", Ca = "maxAppendedDataSize", Fa = "decryptCentralDirectory", ya = "filename", Ma = "comment", de = "strict", Er = "balanced", Jt = "tolerant", xa = "compressed", Ua = "Invalid option (must be a function)", Ba = "Invalid signal (must be an AbortSignal instance)", Ga = "Invalid password (password must be a string, rawPassword must be a Uint8Array)", va = "Invalid passThrough option (must be a boolean or 'compressed')", Ha = "The operation was aborted", Ya = "AbortError";
function zi(t) {
  if (t && typeof t != ct)
    throw new Error(Ua);
  return t;
}
function ka(t) {
  if (t && (typeof t.addEventListener != ct || typeof t.aborted != ki))
    throw new Error(Ba);
  return t || N;
}
function Hr(t) {
  if (t && t.aborted)
    throw t.reason === N ? new DOMException(Ha, Ya) : t.reason;
}
function Wa(t, e) {
  if (t && typeof t != un || e && !(e instanceof Uint8Array))
    throw new Error(Ga);
}
function Xa(t) {
  if (t !== N && typeof t != ki && t !== xa)
    throw new Error(va);
  return t;
}
function Tr(t) {
  return typeof t == un && t.trim() ? Number(t) : t;
}
const Zi = 256 * 1024, za = 64, Ki = 1, Za = "Invalid maxWorkers (must be an integer greater than 0)", Ka = "Invalid baseURI (must be a string)", ja = "Invalid URI (must be a string or a function returning a string)";
let ji = 2;
try {
  typeof navigator != Yt && navigator.hardwareConcurrency && (ji = navigator.hardwareConcurrency);
} catch {
}
const Vi = {
  workerURI: "./core/web-worker-wasm.js",
  wasmURI: "./core/streams/zlib-wasm/zlib-streams.wasm",
  chunkSize: Zi,
  maxWorkers: ji,
  terminateWorkerTimeout: 5e3,
  workerStarvationTimeout: 5e3,
  workerStartupTimeout: 5e3,
  useWebWorkers: !0,
  useCompressionStream: !0,
  CompressionStream: typeof CompressionStream != Yt && CompressionStream,
  DecompressionStream: typeof DecompressionStream != Yt && DecompressionStream
}, qi = "maxWorkers", Ji = "baseURI", $i = [
  "wasmURI",
  "workerURI"
], Va = [
  "useCompressionStream",
  "useWebWorkers"
], Qi = [
  "chunkSize",
  qi,
  "terminateWorkerTimeout",
  "workerStarvationTimeout",
  "workerStartupTimeout"
], to = [
  "createWorker",
  "CompressionStream",
  "DecompressionStream",
  "CompressionStreamFallback",
  "DecompressionStreamFallback"
], qa = [
  Ji,
  ...$i,
  ...Va,
  ...Qi,
  ...to
], eo = { ...Vi };
function no() {
  return eo;
}
function Rr(t) {
  return ro(t.chunkSize);
}
function ro(t) {
  return t = Tr(t), Number.isInteger(t) && t >= Ki ? Math.max(t, za) : Zi;
}
function Ja(t) {
  const e = {};
  for (const n of qa) {
    const r = t[n];
    r !== N && (e[n] = $a(n, r));
  }
  return e;
}
function $a(t, e) {
  if (Qi.includes(t)) {
    if (e = Tr(e), t == qi && (!Number.isInteger(e) || e < Ki))
      throw new Error(Za);
  } else if (to.includes(t))
    zi(e);
  else if (t == Ji) {
    if (e && typeof e != un)
      throw new Error(Ka);
  } else if ($i.includes(t) && e && typeof e != un && typeof e != ct)
    throw new Error(ja);
  return e;
}
function Qa(t) {
  t = t || {};
  const { CompressionStreamZlib: e, DecompressionStreamZlib: n } = t;
  if (e === N && n === N)
    return t;
  const r = Object.assign({}, t);
  return r.CompressionStreamFallback === N && (r.CompressionStreamFallback = e), r.DecompressionStreamFallback === N && (r.DecompressionStreamFallback = n), r;
}
function io(t) {
  const e = Ja(Qa(t));
  Object.assign(Vi, e), Object.assign(eo, e);
}
function Vt(t, e) {
  const n = new Uint8Array(t.length + e.length);
  return n.set(t), n.set(e, t.length), n;
}
function tc(t) {
  return t.byteOffset || t.byteLength != t.buffer.byteLength ? new Uint8Array(t) : t;
}
function k(t) {
  return new DataView(t.buffer, t.byteOffset, t.byteLength);
}
function Lt(t) {
  return !!t && typeof t == "object";
}
const Pe = [[], [], [], [], [], [], [], []];
for (let t = 0; t < 256; t++) {
  let e = t;
  for (let n = 0; n < 8; n++)
    e = e & 1 ? e >>> 1 ^ 3988292384 : e >>> 1;
  Pe[0][t] = e;
}
for (let t = 0; t < 256; t++)
  for (let e = 1; e < 8; e++) {
    const n = Pe[e - 1][t];
    Pe[e][t] = n >>> 8 ^ Pe[0][n & 255];
  }
const [Yr, ec, nc, rc, ic, oc, sc, ac] = Pe;
class Ue {
  constructor(e) {
    this.crc = e || -1;
  }
  append(e) {
    let n = this.crc | 0;
    const r = e.length | 0;
    let i = 0;
    if (r >= 8 && e.buffer) {
      const o = new DataView(e.buffer, e.byteOffset, r), s = r - 8;
      for (; i <= s; i += 8) {
        const a = n ^ o.getInt32(i, !0), c = o.getInt32(i + 4, !0);
        n = ac[a & 255] ^ sc[a >>> 8 & 255] ^ oc[a >>> 16 & 255] ^ ic[a >>> 24 & 255] ^ rc[c & 255] ^ nc[c >>> 8 & 255] ^ ec[c >>> 16 & 255] ^ Yr[c >>> 24 & 255];
      }
    }
    for (; i < r; i++)
      n = n >>> 8 ^ Yr[(n ^ e[i]) & 255];
    this.crc = n;
  }
  get() {
    return ~this.crc;
  }
}
class oo extends TransformStream {
  constructor() {
    let e;
    const n = new Ue();
    super({
      transform(r, i) {
        n.append(r), i.enqueue(r);
      },
      flush() {
        const r = new Uint8Array(4);
        new DataView(r.buffer).setUint32(0, n.get()), e.value = r;
      }
    }), e = this;
  }
}
function cc(t) {
  if (typeof TextEncoder == Yt) {
    t = unescape(encodeURIComponent(t));
    const e = new Uint8Array(t.length);
    for (let n = 0; n < e.length; n++)
      e[n] = t.charCodeAt(n);
    return e;
  } else
    return new TextEncoder().encode(t);
}
const Cn = 16, uc = 60, Rt = 64, se = 20, fc = 16, lc = 56, _c = new Uint8Array([128]), Ec = new Uint8Array(1), kr = new Int32Array([1732584193, 4023233417, 2562383102, 271733878, 3285377520]), Tc = 54, Rc = 92, q = new Uint8Array(256), p = new Int32Array(256), w = new Int32Array(256), L = new Int32Array(256), b = new Int32Array(256);
let Wr = !1;
function Ac(t, e) {
  hc();
  const n = new Int32Array(uc), r = Sc(t, n), i = new Int32Array(Cn / 4), o = so(e);
  let s = 0, a = 0, c = 0, _ = 0;
  return {
    process(l, u) {
      u && o.update(l, 0, l.length), A(l), u || o.update(l, 0, l.length);
    },
    digest() {
      return o.digest();
    }
  };
  function A(l) {
    const u = new DataView(l.buffer, l.byteOffset, l.byteLength), R = l.length;
    let f = 0;
    for (; f + Cn <= R; f += Cn)
      d(), u.setInt32(f, u.getInt32(f) ^ i[0]), u.setInt32(f + 4, u.getInt32(f + 4) ^ i[1]), u.setInt32(f + 8, u.getInt32(f + 8) ^ i[2]), u.setInt32(f + 12, u.getInt32(f + 12) ^ i[3]);
    if (f < R) {
      d();
      for (let I = 0; f < R; f++, I++)
        l[f] ^= i[I >> 2] >>> 24 - 8 * (I & 3);
    }
  }
  function d() {
    s = s + 1 | 0, s || (a = a + 1 | 0, a || (c = c + 1 | 0, c || (_ = _ + 1 | 0)));
    let l = Je(s) ^ n[0], u = Je(a) ^ n[1], R = Je(c) ^ n[2], f = Je(_) ^ n[3], I = p[l >>> 24] ^ w[u >>> 16 & 255] ^ L[R >>> 8 & 255] ^ b[f & 255] ^ n[4], E = p[u >>> 24] ^ w[R >>> 16 & 255] ^ L[f >>> 8 & 255] ^ b[l & 255] ^ n[5], T = p[R >>> 24] ^ w[f >>> 16 & 255] ^ L[l >>> 8 & 255] ^ b[u & 255] ^ n[6], h = p[f >>> 24] ^ w[l >>> 16 & 255] ^ L[u >>> 8 & 255] ^ b[R & 255] ^ n[7];
    l = p[I >>> 24] ^ w[E >>> 16 & 255] ^ L[T >>> 8 & 255] ^ b[h & 255] ^ n[8], u = p[E >>> 24] ^ w[T >>> 16 & 255] ^ L[h >>> 8 & 255] ^ b[I & 255] ^ n[9], R = p[T >>> 24] ^ w[h >>> 16 & 255] ^ L[I >>> 8 & 255] ^ b[E & 255] ^ n[10], f = p[h >>> 24] ^ w[I >>> 16 & 255] ^ L[E >>> 8 & 255] ^ b[T & 255] ^ n[11], I = p[l >>> 24] ^ w[u >>> 16 & 255] ^ L[R >>> 8 & 255] ^ b[f & 255] ^ n[12], E = p[u >>> 24] ^ w[R >>> 16 & 255] ^ L[f >>> 8 & 255] ^ b[l & 255] ^ n[13], T = p[R >>> 24] ^ w[f >>> 16 & 255] ^ L[l >>> 8 & 255] ^ b[u & 255] ^ n[14], h = p[f >>> 24] ^ w[l >>> 16 & 255] ^ L[u >>> 8 & 255] ^ b[R & 255] ^ n[15], l = p[I >>> 24] ^ w[E >>> 16 & 255] ^ L[T >>> 8 & 255] ^ b[h & 255] ^ n[16], u = p[E >>> 24] ^ w[T >>> 16 & 255] ^ L[h >>> 8 & 255] ^ b[I & 255] ^ n[17], R = p[T >>> 24] ^ w[h >>> 16 & 255] ^ L[I >>> 8 & 255] ^ b[E & 255] ^ n[18], f = p[h >>> 24] ^ w[I >>> 16 & 255] ^ L[E >>> 8 & 255] ^ b[T & 255] ^ n[19], I = p[l >>> 24] ^ w[u >>> 16 & 255] ^ L[R >>> 8 & 255] ^ b[f & 255] ^ n[20], E = p[u >>> 24] ^ w[R >>> 16 & 255] ^ L[f >>> 8 & 255] ^ b[l & 255] ^ n[21], T = p[R >>> 24] ^ w[f >>> 16 & 255] ^ L[l >>> 8 & 255] ^ b[u & 255] ^ n[22], h = p[f >>> 24] ^ w[l >>> 16 & 255] ^ L[u >>> 8 & 255] ^ b[R & 255] ^ n[23], l = p[I >>> 24] ^ w[E >>> 16 & 255] ^ L[T >>> 8 & 255] ^ b[h & 255] ^ n[24], u = p[E >>> 24] ^ w[T >>> 16 & 255] ^ L[h >>> 8 & 255] ^ b[I & 255] ^ n[25], R = p[T >>> 24] ^ w[h >>> 16 & 255] ^ L[I >>> 8 & 255] ^ b[E & 255] ^ n[26], f = p[h >>> 24] ^ w[I >>> 16 & 255] ^ L[E >>> 8 & 255] ^ b[T & 255] ^ n[27], I = p[l >>> 24] ^ w[u >>> 16 & 255] ^ L[R >>> 8 & 255] ^ b[f & 255] ^ n[28], E = p[u >>> 24] ^ w[R >>> 16 & 255] ^ L[f >>> 8 & 255] ^ b[l & 255] ^ n[29], T = p[R >>> 24] ^ w[f >>> 16 & 255] ^ L[l >>> 8 & 255] ^ b[u & 255] ^ n[30], h = p[f >>> 24] ^ w[l >>> 16 & 255] ^ L[u >>> 8 & 255] ^ b[R & 255] ^ n[31], l = p[I >>> 24] ^ w[E >>> 16 & 255] ^ L[T >>> 8 & 255] ^ b[h & 255] ^ n[32], u = p[E >>> 24] ^ w[T >>> 16 & 255] ^ L[h >>> 8 & 255] ^ b[I & 255] ^ n[33], R = p[T >>> 24] ^ w[h >>> 16 & 255] ^ L[I >>> 8 & 255] ^ b[E & 255] ^ n[34], f = p[h >>> 24] ^ w[I >>> 16 & 255] ^ L[E >>> 8 & 255] ^ b[T & 255] ^ n[35], I = p[l >>> 24] ^ w[u >>> 16 & 255] ^ L[R >>> 8 & 255] ^ b[f & 255] ^ n[36], E = p[u >>> 24] ^ w[R >>> 16 & 255] ^ L[f >>> 8 & 255] ^ b[l & 255] ^ n[37], T = p[R >>> 24] ^ w[f >>> 16 & 255] ^ L[l >>> 8 & 255] ^ b[u & 255] ^ n[38], h = p[f >>> 24] ^ w[l >>> 16 & 255] ^ L[u >>> 8 & 255] ^ b[R & 255] ^ n[39];
    let S = 40;
    r > 10 && (l = p[I >>> 24] ^ w[E >>> 16 & 255] ^ L[T >>> 8 & 255] ^ b[h & 255] ^ n[40], u = p[E >>> 24] ^ w[T >>> 16 & 255] ^ L[h >>> 8 & 255] ^ b[I & 255] ^ n[41], R = p[T >>> 24] ^ w[h >>> 16 & 255] ^ L[I >>> 8 & 255] ^ b[E & 255] ^ n[42], f = p[h >>> 24] ^ w[I >>> 16 & 255] ^ L[E >>> 8 & 255] ^ b[T & 255] ^ n[43], I = p[l >>> 24] ^ w[u >>> 16 & 255] ^ L[R >>> 8 & 255] ^ b[f & 255] ^ n[44], E = p[u >>> 24] ^ w[R >>> 16 & 255] ^ L[f >>> 8 & 255] ^ b[l & 255] ^ n[45], T = p[R >>> 24] ^ w[f >>> 16 & 255] ^ L[l >>> 8 & 255] ^ b[u & 255] ^ n[46], h = p[f >>> 24] ^ w[l >>> 16 & 255] ^ L[u >>> 8 & 255] ^ b[R & 255] ^ n[47], S = 48), r > 12 && (l = p[I >>> 24] ^ w[E >>> 16 & 255] ^ L[T >>> 8 & 255] ^ b[h & 255] ^ n[48], u = p[E >>> 24] ^ w[T >>> 16 & 255] ^ L[h >>> 8 & 255] ^ b[I & 255] ^ n[49], R = p[T >>> 24] ^ w[h >>> 16 & 255] ^ L[I >>> 8 & 255] ^ b[E & 255] ^ n[50], f = p[h >>> 24] ^ w[I >>> 16 & 255] ^ L[E >>> 8 & 255] ^ b[T & 255] ^ n[51], I = p[l >>> 24] ^ w[u >>> 16 & 255] ^ L[R >>> 8 & 255] ^ b[f & 255] ^ n[52], E = p[u >>> 24] ^ w[R >>> 16 & 255] ^ L[f >>> 8 & 255] ^ b[l & 255] ^ n[53], T = p[R >>> 24] ^ w[f >>> 16 & 255] ^ L[l >>> 8 & 255] ^ b[u & 255] ^ n[54], h = p[f >>> 24] ^ w[l >>> 16 & 255] ^ L[u >>> 8 & 255] ^ b[R & 255] ^ n[55], S = 56), i[0] = (q[I >>> 24] << 24 | q[E >>> 16 & 255] << 16 | q[T >>> 8 & 255] << 8 | q[h & 255]) ^ n[S], i[1] = (q[E >>> 24] << 24 | q[T >>> 16 & 255] << 16 | q[h >>> 8 & 255] << 8 | q[I & 255]) ^ n[S + 1], i[2] = (q[T >>> 24] << 24 | q[h >>> 16 & 255] << 16 | q[I >>> 8 & 255] << 8 | q[E & 255]) ^ n[S + 2], i[3] = (q[h >>> 24] << 24 | q[I >>> 16 & 255] << 16 | q[E >>> 8 & 255] << 8 | q[T & 255]) ^ n[S + 3];
  }
}
function dc(t, e, n, r) {
  const i = so(t), o = new Uint8Array(r), s = new Uint8Array(e.length + 4), a = new DataView(s.buffer);
  s.set(e);
  for (let c = 1, _ = 0; _ < r; c++, _ += se) {
    a.setUint32(e.length, c), i.update(s, 0, s.length);
    let A = i.digest();
    const d = A.slice();
    for (let l = 1; l < n; l++) {
      i.update(A, 0, se), A = i.digest();
      for (let u = 0; u < se; u++)
        d[u] ^= A[u];
    }
    o.set(d.subarray(0, Math.min(se, r - _)), _);
  }
  return o;
}
function so(t) {
  const e = Ic(), n = new Uint8Array(Rt), r = new Uint8Array(Rt);
  t.length > Rt && (e.update(t, 0, t.length), t = e.digest());
  for (let i = 0; i < Rt; i++) {
    const o = i < t.length ? t[i] : 0;
    n[i] = o ^ Tc, r[i] = o ^ Rc;
  }
  return e.update(n, 0, Rt), {
    update(i, o, s) {
      e.update(i, o, s);
    },
    digest() {
      const i = e.digest();
      e.update(r, 0, Rt), e.update(i, 0, se);
      const o = e.digest();
      return e.update(n, 0, Rt), o;
    }
  };
}
function Ic() {
  const t = new Int32Array(kr), e = new Int32Array(fc), n = new Uint8Array(Rt), r = new DataView(n.buffer), i = new Uint8Array(8);
  let o = 0, s = 0;
  return {
    update: a,
    digest: c
  };
  function a(A, d, l) {
    const u = d + l;
    if (s += l, o) {
      for (; d < u && o < Rt; )
        n[o++] = A[d++];
      o == Rt && (_(r, 0), o = 0);
    }
    if (d + Rt <= u) {
      const R = new DataView(A.buffer, A.byteOffset, A.byteLength);
      for (; d + Rt <= u; d += Rt)
        _(R, d);
    }
    for (; d < u; )
      n[o++] = A[d++];
  }
  function c() {
    const A = s * 8, d = Math.floor(A / 4294967296), l = A >>> 0;
    for (a(_c, 0, 1); o != lc; )
      a(Ec, 0, 1);
    i[0] = d >>> 24, i[1] = d >>> 16, i[2] = d >>> 8, i[3] = d, i[4] = l >>> 24, i[5] = l >>> 16, i[6] = l >>> 8, i[7] = l, a(i, 0, 8);
    const u = new Uint8Array(se), R = new DataView(u.buffer);
    for (let f = 0; f < t.length; f++)
      R.setInt32(4 * f, t[f]);
    return t.set(kr), o = 0, s = 0, u;
  }
  function _(A, d) {
    for (let T = 0; T < 16; T++)
      e[T] = A.getInt32(d + 4 * T);
    let l = t[0], u = t[1], R = t[2], f = t[3], I = t[4], E;
    for (let T = 0; T < 15; T += 5)
      I = (l << 5 | l >>> 27) + ((R ^ f) & u ^ f) + I + 1518500249 + e[T] | 0, u = u << 30 | u >>> 2, f = (I << 5 | I >>> 27) + ((u ^ R) & l ^ R) + f + 1518500249 + e[T + 1] | 0, l = l << 30 | l >>> 2, R = (f << 5 | f >>> 27) + ((l ^ u) & I ^ u) + R + 1518500249 + e[T + 2] | 0, I = I << 30 | I >>> 2, u = (R << 5 | R >>> 27) + ((I ^ l) & f ^ l) + u + 1518500249 + e[T + 3] | 0, f = f << 30 | f >>> 2, l = (u << 5 | u >>> 27) + ((f ^ I) & R ^ I) + l + 1518500249 + e[T + 4] | 0, R = R << 30 | R >>> 2;
    I = (l << 5 | l >>> 27) + ((R ^ f) & u ^ f) + I + 1518500249 + e[15] | 0, u = u << 30 | u >>> 2, E = e[13] ^ e[8] ^ e[2] ^ e[0], E = E << 1 | E >>> 31, e[0] = E, f = (I << 5 | I >>> 27) + ((u ^ R) & l ^ R) + f + 1518500249 + E | 0, l = l << 30 | l >>> 2, E = e[14] ^ e[9] ^ e[3] ^ e[1], E = E << 1 | E >>> 31, e[1] = E, R = (f << 5 | f >>> 27) + ((l ^ u) & I ^ u) + R + 1518500249 + E | 0, I = I << 30 | I >>> 2, E = e[15] ^ e[10] ^ e[4] ^ e[2], E = E << 1 | E >>> 31, e[2] = E, u = (R << 5 | R >>> 27) + ((I ^ l) & f ^ l) + u + 1518500249 + E | 0, f = f << 30 | f >>> 2, E = e[0] ^ e[11] ^ e[5] ^ e[3], E = E << 1 | E >>> 31, e[3] = E, l = (u << 5 | u >>> 27) + ((f ^ I) & R ^ I) + l + 1518500249 + E | 0, R = R << 30 | R >>> 2;
    for (let T = 20; T < 40; T += 5)
      E = e[T - 3 & 15] ^ e[T - 8 & 15] ^ e[T - 14 & 15] ^ e[T & 15], E = E << 1 | E >>> 31, e[T & 15] = E, I = (l << 5 | l >>> 27) + (u ^ R ^ f) + I + 1859775393 + E | 0, u = u << 30 | u >>> 2, E = e[T - 2 & 15] ^ e[T - 7 & 15] ^ e[T - 13 & 15] ^ e[T + 1 & 15], E = E << 1 | E >>> 31, e[T + 1 & 15] = E, f = (I << 5 | I >>> 27) + (l ^ u ^ R) + f + 1859775393 + E | 0, l = l << 30 | l >>> 2, E = e[T - 1 & 15] ^ e[T - 6 & 15] ^ e[T - 12 & 15] ^ e[T + 2 & 15], E = E << 1 | E >>> 31, e[T + 2 & 15] = E, R = (f << 5 | f >>> 27) + (I ^ l ^ u) + R + 1859775393 + E | 0, I = I << 30 | I >>> 2, E = e[T & 15] ^ e[T - 5 & 15] ^ e[T - 11 & 15] ^ e[T + 3 & 15], E = E << 1 | E >>> 31, e[T + 3 & 15] = E, u = (R << 5 | R >>> 27) + (f ^ I ^ l) + u + 1859775393 + E | 0, f = f << 30 | f >>> 2, E = e[T + 1 & 15] ^ e[T - 4 & 15] ^ e[T - 10 & 15] ^ e[T + 4 & 15], E = E << 1 | E >>> 31, e[T + 4 & 15] = E, l = (u << 5 | u >>> 27) + (R ^ f ^ I) + l + 1859775393 + E | 0, R = R << 30 | R >>> 2;
    for (let T = 40; T < 60; T += 5)
      E = e[T - 3 & 15] ^ e[T - 8 & 15] ^ e[T - 14 & 15] ^ e[T & 15], E = E << 1 | E >>> 31, e[T & 15] = E, I = (l << 5 | l >>> 27) + (u & R | (u | R) & f) + I + 2400959708 + E | 0, u = u << 30 | u >>> 2, E = e[T - 2 & 15] ^ e[T - 7 & 15] ^ e[T - 13 & 15] ^ e[T + 1 & 15], E = E << 1 | E >>> 31, e[T + 1 & 15] = E, f = (I << 5 | I >>> 27) + (l & u | (l | u) & R) + f + 2400959708 + E | 0, l = l << 30 | l >>> 2, E = e[T - 1 & 15] ^ e[T - 6 & 15] ^ e[T - 12 & 15] ^ e[T + 2 & 15], E = E << 1 | E >>> 31, e[T + 2 & 15] = E, R = (f << 5 | f >>> 27) + (I & l | (I | l) & u) + R + 2400959708 + E | 0, I = I << 30 | I >>> 2, E = e[T & 15] ^ e[T - 5 & 15] ^ e[T - 11 & 15] ^ e[T + 3 & 15], E = E << 1 | E >>> 31, e[T + 3 & 15] = E, u = (R << 5 | R >>> 27) + (f & I | (f | I) & l) + u + 2400959708 + E | 0, f = f << 30 | f >>> 2, E = e[T + 1 & 15] ^ e[T - 4 & 15] ^ e[T - 10 & 15] ^ e[T + 4 & 15], E = E << 1 | E >>> 31, e[T + 4 & 15] = E, l = (u << 5 | u >>> 27) + (R & f | (R | f) & I) + l + 2400959708 + E | 0, R = R << 30 | R >>> 2;
    for (let T = 60; T < 80; T += 5)
      E = e[T - 3 & 15] ^ e[T - 8 & 15] ^ e[T - 14 & 15] ^ e[T & 15], E = E << 1 | E >>> 31, e[T & 15] = E, I = (l << 5 | l >>> 27) + (u ^ R ^ f) + I + 3395469782 + E | 0, u = u << 30 | u >>> 2, E = e[T - 2 & 15] ^ e[T - 7 & 15] ^ e[T - 13 & 15] ^ e[T + 1 & 15], E = E << 1 | E >>> 31, e[T + 1 & 15] = E, f = (I << 5 | I >>> 27) + (l ^ u ^ R) + f + 3395469782 + E | 0, l = l << 30 | l >>> 2, E = e[T - 1 & 15] ^ e[T - 6 & 15] ^ e[T - 12 & 15] ^ e[T + 2 & 15], E = E << 1 | E >>> 31, e[T + 2 & 15] = E, R = (f << 5 | f >>> 27) + (I ^ l ^ u) + R + 3395469782 + E | 0, I = I << 30 | I >>> 2, E = e[T & 15] ^ e[T - 5 & 15] ^ e[T - 11 & 15] ^ e[T + 3 & 15], E = E << 1 | E >>> 31, e[T + 3 & 15] = E, u = (R << 5 | R >>> 27) + (f ^ I ^ l) + u + 3395469782 + E | 0, f = f << 30 | f >>> 2, E = e[T + 1 & 15] ^ e[T - 4 & 15] ^ e[T - 10 & 15] ^ e[T + 4 & 15], E = E << 1 | E >>> 31, e[T + 4 & 15] = E, l = (u << 5 | u >>> 27) + (R ^ f ^ I) + l + 3395469782 + E | 0, R = R << 30 | R >>> 2;
    t[0] = t[0] + l | 0, t[1] = t[1] + u | 0, t[2] = t[2] + R | 0, t[3] = t[3] + f | 0, t[4] = t[4] + I | 0;
  }
}
function hc() {
  if (!Wr) {
    let t = 1, e = 1;
    do
      t = (t ^ t << 1 ^ (t & 128 ? 27 : 0)) & 255, e = (e ^ e << 1) & 255, e = (e ^ e << 2) & 255, e = (e ^ e << 4) & 255, e & 128 && (e ^= 9), q[t] = (e ^ (e << 1 | e >> 7) ^ (e << 2 | e >> 6) ^ (e << 3 | e >> 5) ^ (e << 4 | e >> 4) ^ 99) & 255;
    while (t != 1);
    q[0] = 99;
    for (let n = 0; n < 256; n++) {
      const r = q[n], i = ao(r), o = i << 24 | r << 16 | r << 8 | i ^ r;
      p[n] = o, w[n] = o >>> 8 | o << 24, L[n] = o >>> 16 | o << 16, b[n] = o >>> 24 | o << 8;
    }
    Wr = !0;
  }
}
function Sc(t, e) {
  const n = t.length >> 2, r = n + 6, i = 4 * (r + 1);
  let o = 1;
  for (let s = 0; s < n; s++)
    e[s] = t[4 * s] << 24 | t[4 * s + 1] << 16 | t[4 * s + 2] << 8 | t[4 * s + 3];
  for (let s = n; s < i; s++) {
    let a = e[s - 1];
    s % n == 0 ? (a = Xr(a << 8 | a >>> 24) ^ o << 24, o = ao(o)) : n > 6 && s % n == 4 && (a = Xr(a)), e[s] = e[s - n] ^ a;
  }
  return r;
}
function Xr(t) {
  return q[t >>> 24] << 24 | q[t >>> 16 & 255] << 16 | q[t >>> 8 & 255] << 8 | q[t & 255];
}
function Je(t) {
  return t << 24 | (t & 65280) << 8 | t >>> 8 & 65280 | t >>> 24;
}
function ao(t) {
  return (t << 1 ^ (t >> 7) * 27) & 255;
}
const Nc = typeof crypto != Yt && typeof crypto.getRandomValues == ct, co = "Invalid password", gc = "Invalid authentication code", Ar = "zipjs-abort-check-password", Dc = "Crypto API not supported";
function uo(t) {
  if (Nc)
    return crypto.getRandomValues(t);
  throw new Error(Dc);
}
const dr = 16, Oc = "raw", fo = { name: "PBKDF2" }, mc = { name: "HMAC" }, pc = "SHA-1", lo = 1e3, wc = Object.assign({ hash: mc }, fo), Lc = Object.assign({ iterations: lo, hash: { name: pc } }, fo), bc = ["deriveBits"], Be = [8, 12, 16], Pc = [16, 24, 32], Gt = 10, Xn = 2, _o = typeof crypto != Yt, Ge = _o && crypto.subtle, Cc = _o && typeof Ge != Yt;
let zr = Cc && typeof Ge.importKey == ct && typeof Ge.deriveBits == ct, Fc = Ac;
class yc extends TransformStream {
  constructor({ password: e, rawPassword: n, encryptionStrength: r, checkPasswordOnly: i, checkAuthenticationCode: o = !0 }) {
    const s = {};
    super({
      start() {
        Eo(s, e, n, r);
      },
      async transform(a, c) {
        const {
          password: _,
          strength: A,
          resolveReady: d,
          ready: l
        } = s;
        if (_ ? (await xc(s, A, _, At(a, 0, Be[A] + Xn)), a = At(a, Be[A] + Xn), i ? (ve(s), c.error(new Error(Ar))) : d()) : await l, s.discarded)
          return;
        const u = new Uint8Array(a.length - Gt - (a.length - Gt) % dr);
        c.enqueue(Ro(s, a, u, 0, Gt, !0));
      },
      async flush(a) {
        const {
          engine: c,
          pendingInput: _,
          ready: A
        } = s;
        if (c) {
          if (await A, s.discarded)
            return;
          const d = At(_, _.length - Gt), l = new Uint8Array(At(_, 0, _.length - Gt));
          c.process(l, !0);
          const u = c.digest();
          let R = _.length < Gt ? 1 : 0;
          for (let f = 0; f < Gt; f++)
            R |= u[f] ^ d[f];
          if (R && o) {
            a.error(new Error(gc));
            return;
          }
          a.enqueue(l);
        }
      }
    }), To(this, s);
  }
}
class Mc extends TransformStream {
  constructor({ password: e, rawPassword: n, encryptionStrength: r }) {
    const i = {};
    super({
      start() {
        Eo(i, e, n, r);
      },
      async transform(o, s) {
        const {
          password: a,
          strength: c,
          resolveReady: _,
          ready: A
        } = i;
        let d = Dt;
        if (a ? (d = await Uc(i, c, a), _()) : await A, i.discarded)
          return;
        const l = new Uint8Array(d.length + o.length - o.length % dr);
        l.set(d, 0), s.enqueue(Ro(i, o, l, d.length, 0, !1));
      },
      async flush(o) {
        const {
          engine: s,
          pendingInput: a,
          ready: c
        } = i;
        if (s) {
          if (await c, i.discarded)
            return;
          const _ = new Uint8Array(a);
          s.process(_, !1);
          const A = At(s.digest(), 0, Gt);
          o.enqueue(Vt(_, A));
        }
      }
    }), To(this, i);
  }
}
function Eo(t, e, n, r) {
  Object.assign(t, {
    ready: new Promise((i) => t.resolveReady = i),
    password: Gc(e, n),
    strength: r - 1,
    pendingInput: Dt,
    discarded: !1
  });
}
function To(t, e) {
  const n = t.readable.getReader(), r = new ReadableStream({
    async pull(i) {
      try {
        const { value: o, done: s } = await n.read();
        s ? i.close() : i.enqueue(o);
      } catch (o) {
        throw ve(e), n.cancel(o).catch(() => {
        }), o;
      }
    },
    cancel(i) {
      return ve(e), n.cancel(i);
    }
  });
  Object.defineProperty(t, "readable", {
    get() {
      return r;
    }
  });
}
function Ro(t, e, n, r, i, o) {
  const {
    engine: s,
    pendingInput: a
  } = t;
  a.length && (e = Vt(a, e));
  const c = e.length - i, _ = c - c % dr;
  if (n = vc(n, r + _), _) {
    const A = At(n, r, r + _);
    A.set(At(e, 0, _)), s.process(A, o);
  }
  return t.pendingInput = At(e, _), n;
}
async function xc(t, e, n, r) {
  const i = await Ao(t, e, n, At(r, 0, Be[e])), o = At(r, Be[e]);
  if (i[0] != o[0] || i[1] != o[1])
    throw ve(t), new Error(co);
}
function ve(t) {
  const { engine: e } = t;
  t.discarded = !0, e && e.dispose && e.dispose();
}
async function Uc(t, e, n) {
  const r = uo(new Uint8Array(Be[e])), i = await Ao(t, e, n, r);
  return Vt(r, i);
}
async function Ao(t, e, n, r) {
  t.password = null;
  const i = Pc[e], o = await Bc(n, r, i * 2 + Xn);
  return t.engine = Fc(At(o, 0, i), At(o, i, i * 2)), t.discarded && ve(t), At(o, i * 2);
}
async function Bc(t, e, n) {
  if (zr)
    try {
      const r = await Ge.importKey(Oc, t, wc, !1, bc);
      return new Uint8Array(await Ge.deriveBits(Object.assign({ salt: e }, Lc), r, n * 8));
    } catch {
      zr = !1;
    }
  return dc(t, e, lo, n);
}
function Gc(t, e) {
  return e === N ? cc(t) : e;
}
function vc(t, e) {
  if (e && e > t.length) {
    const n = t;
    t = new Uint8Array(e), t.set(n, 0);
  }
  return t;
}
function At(t, e, n) {
  return t.subarray(e, n);
}
const fe = 12;
class Hc extends TransformStream {
  constructor({ password: e, rawPassword: n, passwordVerification: r, checkPasswordOnly: i }) {
    super({
      start() {
        Io(this, e, n, r);
      },
      transform(o, s) {
        const a = this;
        if (a.password || a.rawPassword) {
          const c = Zr(a, o.subarray(0, fe));
          if (a.password = a.rawPassword = null, c[fe - 1] ^ a.passwordVerification)
            throw new Error(co);
          o = o.subarray(fe);
        }
        i ? s.error(new Error(Ar)) : s.enqueue(Zr(a, o));
      }
    });
  }
}
class Yc extends TransformStream {
  constructor({ password: e, rawPassword: n, passwordVerification: r }) {
    super({
      start() {
        Io(this, e, n, r);
      },
      transform(i, o) {
        const s = this;
        let a, c;
        if (s.password || s.rawPassword) {
          s.password = s.rawPassword = null;
          const _ = uo(new Uint8Array(fe));
          _[fe - 1] = s.passwordVerification, a = new Uint8Array(i.length + _.length), a.set(Kr(s, _), 0), c = fe;
        } else
          a = new Uint8Array(i.length), c = 0;
        a.set(Kr(s, i), c), o.enqueue(a);
      }
    });
  }
}
function Io(t, e, n, r) {
  Object.assign(t, {
    password: e,
    rawPassword: n,
    passwordVerification: r
  }), kc(t, e, n);
}
function Zr(t, e) {
  const n = new Uint8Array(e.length);
  for (let r = 0; r < e.length; r++)
    n[r] = ho(t) ^ e[r], fn(t, n[r]);
  return n;
}
function Kr(t, e) {
  const n = new Uint8Array(e.length);
  for (let r = 0; r < e.length; r++)
    n[r] = ho(t) ^ e[r], fn(t, e[r]);
  return n;
}
function kc(t, e, n) {
  const r = [305419896, 591751049, 878082192];
  if (Object.assign(t, {
    cryptoKeys: r,
    crcKey0: new Ue(r[0]),
    crcKey2: new Ue(r[2])
  }), n)
    for (let i = 0; i < n.length; i++)
      fn(t, n[i]);
  else
    for (let i = 0; i < e.length; i++)
      fn(t, e.charCodeAt(i));
}
function fn(t, e) {
  let [, n] = t.cryptoKeys;
  t.crcKey0.append([e]);
  const r = ~t.crcKey0.get();
  n = jr(Math.imul(jr(n + So(r)), 134775813) + 1), t.crcKey2.append([n >>> 24]);
  const i = ~t.crcKey2.get();
  t.cryptoKeys = [r, n, i];
}
function ho(t) {
  const e = t.cryptoKeys[2] | 2;
  return So(Math.imul(e, e ^ 1) >>> 8);
}
function So(t) {
  return t & 255;
}
function jr(t) {
  return t & 4294967295;
}
function Ee(t) {
  if (t instanceof ReadableStream)
    return t;
  const e = t.getReader();
  return new ReadableStream({
    async pull(n) {
      try {
        const { value: r, done: i } = await e.read();
        i ? n.close() : n.enqueue(r);
      } catch (r) {
        throw e.cancel(r).catch(() => {
        }), r;
      }
    },
    cancel(n) {
      return e.cancel(n);
    }
  });
}
function zn(t, e) {
  t = Ee(t);
  const n = {};
  if (Wc())
    return new Response(t).blob().then((i) => i);
  const r = [];
  return t.pipeTo(new WritableStream({
    write(i) {
      r.push(i);
    }
  })).then(() => new Blob(r, n));
}
function Wc() {
  return typeof Blob.prototype.stream != ct || new Blob([]).stream() instanceof ReadableStream;
}
function Xc(t) {
  if (t instanceof WritableStream)
    return t;
  const e = t.getWriter();
  return new WritableStream({
    write(n) {
      return e.write(n);
    },
    close() {
      return e.close();
    },
    abort(n) {
      return e.abort(n);
    }
  });
}
const zc = "Invalid codec module", Zn = "Compression method not supported", Zc = /* @__PURE__ */ new Map(), Ir = /* @__PURE__ */ new Map();
function Kc(t) {
  return Zc.get(t);
}
function No(t) {
  return Ir.get(t);
}
function jc(t, e) {
  const { CompressionStream: n, DecompressionStream: r } = e;
  if (typeof n != ct && typeof r != ct)
    throw new Error(zc);
  Ir.set(t, { CompressionStream: n, DecompressionStream: r });
}
async function Vc(t, e) {
  !Ir.has(t) && e && jc(t, await import(
    /* webpackIgnore: true */
    /* @vite-ignore */
    e
  ));
}
const ln = "Invalid uncompressed size", qc = "Invalid compressed data", go = "Codec out of memory", Do = "Invalid CRC32", Jc = "Z_MEM_ERROR", Oo = "deflate-raw", $c = "deflate64-raw", _n = "gzip", mo = 10, Kn = 8, Qc = [31, 139, 8];
class tu extends TransformStream {
  constructor(e, { chunkSize: n, CompressionStreamFallback: r, CompressionStream: i }) {
    super({});
    const { compressed: o, encrypted: s, useCompressionStream: a, zipCrypto: c, computeCrc32: _, level: A, deflate64: d, format: l, compressionMethod: u, inputSize: R } = e, f = this;
    let I, E, T, h = super.readable;
    const S = l && No(l), U = Lo(a, i, r), P = _ && o && !d && !S && (!s || c) && !!U;
    if ((!s || c) && _ && !P && (I = new oo(), h = xt(h, I)), o)
      if (S)
        h = Ce(h, wo(S.CompressionStream, l, { level: A, chunkSize: n, compressionMethod: u, uncompressedSize: R }));
      else if (P)
        T = new Vr(), h = Ce(h, new U(_n, { level: A, chunkSize: n })), h = xt(h, T);
      else
        try {
          h = bo(h, a, { level: A, chunkSize: n }, i, r);
        } catch (m) {
          if (!a && r)
            throw Tn(m);
          let g;
          try {
            g = new i(_n);
          } catch {
            throw Tn(m);
          }
          h = Ce(h, g), h = xt(h, new Vr());
        }
    s && (c ? h = xt(h, new Yc(e)) : (E = new Mc(e), h = xt(h, E))), po(f, h, () => {
      (!s || c) && _ && (f.crc32 = P ? T.crc32 : new DataView(I.value.buffer).getUint32(0));
    });
  }
}
class Vr extends TransformStream {
  constructor() {
    let e, n = mo, r = new Uint8Array(0);
    super({
      transform(i, o) {
        if (n) {
          const _ = Math.min(n, i.length);
          if (n -= _, i = i.subarray(_), !i.length)
            return;
        }
        const s = r.length + i.length;
        if (s <= Kn) {
          r = Vt(r, i);
          return;
        }
        const a = s - Kn, c = Math.min(a, r.length);
        o.enqueue(Vt(
          r.subarray(0, c),
          i.subarray(0, a - c)
        )), r = Vt(
          r.subarray(c),
          i.subarray(a - c)
        );
      },
      flush() {
        const i = k(r);
        e.crc32 = i.getUint32(0, !0), e.uncompressedSize = i.getUint32(4, !0);
      }
    }), e = this;
  }
}
function eu(t, e, n, r, i) {
  const o = e.writable.getWriter(), s = e.readable.getReader(), a = r === N ? new Ue() : N;
  let c = 0, _ = !1, A = !1, d, l;
  const u = new ReadableStream({
    start(S) {
      l = S;
    },
    pull() {
      T();
    },
    cancel(S) {
      return A = !0, T(), s.cancel(S);
    }
  });
  return R(), f(), u;
  async function R() {
    const S = t.getReader();
    try {
      const U = new Uint8Array(mo);
      for (U.set(Qc), await o.write(U); ; ) {
        await E(), await o.ready;
        const { value: g, done: C } = await Co(S, i);
        if (C)
          break;
        await o.write(g);
      }
      a && await o.write(new Uint8Array(0));
      const P = new Uint8Array(Kn), m = k(P);
      m.setUint32(0, a ? a.get() : r, !0), m.setUint32(4, n, !0), _ = !0, await o.write(P), await o.close();
    } catch (U) {
      await Po(o, U), await En(S, U);
    }
  }
  async function f() {
    try {
      for (; ; ) {
        const { value: S, done: U } = await I();
        if (U)
          break;
        if (c += S.length, c > n)
          throw new Error(ln);
        a && a.append(S), l.enqueue(S);
      }
      A || (A = !0, l.close());
    } catch (S) {
      h(S), await En(s, S);
    }
  }
  function I() {
    return s.read().catch((S) => {
      if (_) {
        if (!a)
          throw Rn(S, Do);
        if (c != n)
          throw Rn(S, ln);
        return { done: !0 };
      }
      throw Fo(S, i);
    });
  }
  function E() {
    if (!A && l.desiredSize <= 0)
      return new Promise((S) => d = S);
  }
  function T() {
    if (d) {
      const S = d;
      d = N, S();
    }
  }
  function h(S) {
    A || (A = !0, l.error(S), T());
  }
}
class nu extends TransformStream {
  constructor(e, { chunkSize: n, DecompressionStreamFallback: r, DecompressionStream: i }) {
    super({});
    const { zipCrypto: o, encrypted: s, checkCrc32: a, crc32: c, compressed: _, useCompressionStream: A, deflate64: d, format: l, compressionMethod: u, rawBitFlag: R, outputSize: f } = e;
    let I, E, T, h = super.readable;
    if (s && (o ? h = xt(h, new Hc(e)) : (E = new yc(e), h = xt(h, E))), _) {
      const S = /* @__PURE__ */ new Set(), U = l && No(l);
      let P;
      if (U)
        h = Ce(h, wo(U.DecompressionStream, l, { chunkSize: n, compressionMethod: u, rawBitFlag: R, uncompressedSize: f }), S);
      else {
        const m = Lo(A, i, r);
        if (a && !d && c !== N && f !== N && m)
          try {
            P = new m(_n, { chunkSize: n });
          } catch {
            P = N;
          }
        if (!P)
          try {
            h = bo(h, A, { chunkSize: n, deflate64: d }, i, r, S);
          } catch (g) {
            if (d || f === N || !A && r)
              throw Tn(g);
            try {
              P = new i(_n);
            } catch {
              throw Tn(g);
            }
          }
      }
      P ? (T = !0, h = eu(h, P, f, c, S)) : h = ou(h, S);
    }
    a && !T && (I = new oo(), h = xt(h, I)), po(this, h, () => {
      if (I) {
        const S = new DataView(I.value.buffer).getUint32(0, !1);
        if (c != S)
          throw new Error(Do);
      }
    });
  }
}
const qr = /* @__PURE__ */ new Map();
function ru(t, e) {
  if (!t)
    return !1;
  let n = qr.get(t);
  n || (n = /* @__PURE__ */ new Map(), qr.set(t, n));
  let r = n.get(e);
  if (r === N) {
    try {
      new t(e), r = !0;
    } catch {
      r = !1;
    }
    n.set(e, r);
  }
  return r;
}
function iu(t) {
  return ru(t, Oo);
}
function po(t, e, n) {
  e = xt(e, new TransformStream({ flush: n })), Object.defineProperty(t, "readable", {
    get() {
      return e;
    }
  });
}
function wo(t, e, n) {
  if (!t)
    throw new Error(Zn);
  return new t(e, n);
}
function Lo(t, e, n) {
  if (t && e)
    return e;
  if (n && n.requiresModule)
    return n;
}
function bo(t, e, n, r, i, o) {
  const s = e && r ? r : i || r, a = n.deflate64 ? $c : Oo;
  let c;
  try {
    c = new s(a, n);
  } catch (_) {
    if (e && i && s != i)
      c = new i(a, n);
    else
      throw _;
  }
  return Ce(t, c, o);
}
function xt(t, e) {
  return Ee(t).pipeThrough(e);
}
function Ce(t, e, n) {
  const r = e.writable.getWriter(), i = t.getReader();
  return o(), e.readable;
  async function o() {
    try {
      for (; ; ) {
        await r.ready;
        const s = await Co(i, n);
        if (s.done) {
          await r.close();
          break;
        }
        await r.write(s.value);
      }
    } catch (s) {
      await Po(r, s), await En(i, s);
    }
  }
}
async function Po(t, e) {
  try {
    await t.abort(e);
  } catch {
  }
}
async function En(t, e) {
  try {
    await t.cancel(e);
  } catch {
  }
}
function Co(t, e) {
  const n = t.read();
  return e ? n.catch((r) => {
    throw e.add(r), r;
  }) : n;
}
function Fo(t, e) {
  return e.has(t) ? t : Rn(t, yo(t) ? go : qc);
}
function Tn(t) {
  return yo(t) ? Rn(t, go) : t;
}
function yo(t) {
  return Lt(t) && t.code == Jc;
}
function Rn(t, e) {
  const n = new Error(e);
  return n.cause = t, n;
}
function ou(t, e) {
  const n = t.getReader();
  return new ReadableStream({
    async pull(r) {
      try {
        const { value: i, done: o } = await n.read();
        o ? r.close() : r.enqueue(i);
      } catch (i) {
        throw await En(n, i), Fo(i, e);
      }
    },
    cancel(r) {
      return n.cancel(r);
    }
  });
}
const su = 256 * 1024, au = "message", cu = "start", uu = "pull", Jr = "data", fu = "ack", lu = "close", Mo = "deflate", xo = "inflate";
class _u extends TransformStream {
  constructor(e, n) {
    super({});
    const r = this, { codecType: i } = e;
    let o;
    i.startsWith(Mo) ? o = tu : i.startsWith(xo) && (o = nu), r.outputSize = 0;
    let s = 0;
    const a = new o(e, n), c = super.readable, _ = new TransformStream({
      transform(d, l) {
        d && d.length && (s += d.length, l.enqueue(d));
      },
      flush() {
        Object.assign(r, {
          inputSize: s
        });
      }
    }), A = new TransformStream({
      transform(d, l) {
        if (d && d.length && (l.enqueue(d), r.outputSize += d.length, e.outputSize !== N && r.outputSize > e.outputSize))
          throw new Error(ln);
      },
      flush() {
        const { crc32: d } = a;
        Object.assign(r, {
          crc32: d,
          inputSize: s
        });
      }
    });
    Object.defineProperty(r, "readable", {
      get() {
        return c.pipeThrough(_).pipeThrough(a).pipeThrough(A);
      }
    });
  }
}
class Uo extends TransformStream {
  constructor(e) {
    const n = [];
    let r = 0, i = 0;
    (!Number.isFinite(e) || e < 1) && (e = su), super({
      transform(a, c) {
        for (n.push(a), r += a.length; r > e; )
          i += e, c.enqueue(o());
      },
      flush(a) {
        r && (i += r, a.enqueue(s(n, r)));
      }
    }), Object.defineProperty(this, "outputSize", {
      get: () => i
    });
    function o() {
      const a = new Uint8Array(e);
      let c = 0;
      for (; c < e; ) {
        const _ = n[0], A = e - c;
        _.length <= A ? (a.set(_, c), c += _.length, n.shift()) : (a.set(_.subarray(0, A), c), n[0] = _.subarray(A), c += A);
      }
      return r -= e, a;
    }
    function s(a, c) {
      const _ = new Uint8Array(c);
      let A = 0;
      for (const d of a)
        _.set(d, A), A += d.length;
      return _;
    }
  }
}
const Bo = "Worker startup timeout";
let tn, Go, jn, $r = () => {
};
function Eu(t) {
  jn = t;
}
async function Tu(t) {
  if ($r)
    try {
      return await $r(t), !0;
    } catch {
    }
  return !1;
}
function Qr(t) {
  t.createWorker ? Go = !0 : tn = !1;
}
class Fe {
  constructor(e, { readable: n, writable: r }, i, o) {
    const { options: s, config: a, streamOptions: c, useWebWorkers: _, workerURI: A } = i;
    let { createWorker: d } = i;
    const { signal: l } = c;
    return Go && (d = N), Object.assign(e, {
      busy: !0,
      generation: (e.generation || 0) + 1,
      readable: n.pipeThrough(new Uo(Rr(a))).pipeThrough(new Ru(c), { signal: l }),
      writable: r,
      options: Object.assign({}, s),
      workerOptions: i,
      workerURI: A,
      createWorker: d,
      terminate() {
        return new Promise((u) => {
          const { worker: R, busy: f } = e;
          f ? (e.terminateResolvers = e.terminateResolvers || [], e.terminateResolvers.push(u)) : (R && (R.terminate(), e.worker = null), u()), e.interface = null;
        });
      },
      onTaskFinished() {
        if (e.busy) {
          const { terminateResolvers: u, worker: R } = e;
          u && (e.terminateResolvers = null, R && (e.terminated = !0, R.terminate())), e.busy = !1;
          const f = o(e);
          u && u.forEach((I) => I(f));
        }
      }
    }), tn === N && (tn = typeof Worker != Yt), (_ && jn && (tn && A || d) ? jn : vo)(e, a);
  }
}
class Ru extends TransformStream {
  constructor({ onstart: e, onprogress: n, size: r, onend: i }) {
    let o = 0;
    super({
      async start() {
        e && await Fn(e, r);
      },
      async transform(s, a) {
        o += s.length, n && await Fn(n, o, r), a.enqueue(s);
      },
      async flush() {
        i && await Fn(i, o);
      }
    });
  }
}
async function Fn(t, ...e) {
  try {
    await t(...e);
  } catch {
  }
}
function vo(t, e) {
  return {
    run: () => Vn(t, e)
  };
}
async function Vn({ options: t, readable: e, writable: n, onTaskFinished: r, workerOptions: i }, o) {
  let s, a, c;
  try {
    if (t.compressed && !t.format) {
      const R = t.codecType.startsWith(Mo), f = R ? o.CompressionStreamFallback : o.DecompressionStreamFallback, I = R ? o.CompressionStream : o.DecompressionStream;
      t.useCompressionStream ? f && f.requiresModule && !iu(I) && await _() : !await _() && (!f || f.requiresModule) && (t.useCompressionStream = !0);
    }
    t.encrypted && !t.zipCrypto && await _(), s = new _u(t, o), a = new Uo(Rr(o));
    const { signal: A } = i.streamOptions;
    await e.pipeThrough(s).pipeThrough(a).pipeTo(n, { preventClose: !0, preventAbort: !0, signal: A });
    const {
      crc32: d,
      inputSize: l,
      outputSize: u
    } = s;
    return {
      crc32: d,
      inputSize: l,
      outputSize: u
    };
  } catch (A) {
    if (s) {
      const d = a ? a.outputSize : 0;
      if (i.outputSize = d, Lt(A))
        try {
          A.outputSize = d;
        } catch {
        }
    }
    throw A;
  } finally {
    r();
  }
  function _() {
    return c || (c = Tu(o)), c;
  }
}
const ti = { type: "module" }, qn = "error", Au = "messageerror", ei = "abort";
let ni, yn, ri;
Eu(du);
function du(t, e) {
  const { baseURI: n, chunkSize: r, workerStartupTimeout: i } = e;
  let { wasmURI: o } = e;
  if (!t.interface) {
    typeof o == ct && (o = o());
    let s;
    try {
      s = en(t.workerURI, n, t);
    } catch {
      return Qr(t), vo(t, e);
    }
    Object.assign(t, {
      worker: s,
      workerAlive: !1,
      terminated: !1,
      startupError: null,
      interface: {
        run: async () => {
          try {
            return await Iu(t, { chunkSize: r, wasmURI: o, baseURI: n, workerStartupTimeout: i });
          } catch (a) {
            if (a && a.workerStartupFailed)
              return Qr(t), ii(t), Vn(t, e);
            if (a && a.codecImportFailed) {
              if (t.reader)
                return ii(t), Vn(t, e);
              t.onTaskFinished();
            }
            throw a;
          }
        }
      }
    });
  }
  return t.interface;
}
async function Iu(t, e) {
  if (!t.worker) {
    const { startupError: l } = t;
    t.startupError = null;
    const u = l || new Error(Bo);
    throw u.workerStartupFailed = !0, u;
  }
  let n, r;
  const i = new Promise((l, u) => {
    n = l, r = (R) => {
      const { outputSize: f, workerOptions: I } = t;
      if (I.outputSize = f, Lt(R))
        try {
          R.outputSize = f;
        } catch {
        }
      u(R);
    };
  });
  Object.assign(t, {
    reader: null,
    writer: null,
    outputSize: 0,
    destinationFailed: !1,
    destinationError: null,
    resolveResult: n,
    rejectResult: r,
    result: i
  });
  const { readable: o, options: s } = t, { writable: a, closed: c, abortPipe: _ } = hu(t.writable, t);
  try {
    Jn({
      type: cu,
      options: s,
      config: e
    }, t);
  } catch (l) {
    _();
    try {
      await c;
    } catch {
    }
    throw t.onTaskFinished(), l;
  }
  Object.assign(t, {
    reader: o.getReader(),
    writer: a.getWriter()
  });
  const { workerStartupTimeout: A } = e;
  !t.workerAlive && Number.isFinite(A) && A >= 0 && (t.startupTimeout = setTimeout(() => Su(t), A));
  try {
    const l = await i;
    return await d(), await c, l;
  } catch (l) {
    await d(), _();
    try {
      await c;
    } catch {
    }
    const { outputSize: u, workerOptions: R, destinationFailed: f, destinationError: I } = t;
    R.outputSize = u;
    const E = Lt(l) && (l.codecImportFailed || l.workerStartupFailed), T = f && !E ? I : l;
    if (Lt(T))
      try {
        T.outputSize = u;
      } catch {
      }
    throw T;
  }
  async function d() {
    if (!a.locked)
      try {
        await a.getWriter().close();
      } catch {
      }
  }
}
function hu(t, e) {
  const n = new AbortController();
  let r;
  const { writable: i, readable: o } = new TransformStream({
    transform(c, _) {
      e.outputSize += c.length, _.enqueue(c);
    }
  }), s = o.pipeTo(t, { preventClose: !0, preventAbort: !0, signal: n.signal });
  s.catch((c) => {
    r || Object.assign(e, { destinationFailed: !0, destinationError: c });
  });
  const { signal: a } = e.workerOptions.streamOptions;
  if (a) {
    const c = () => n.abort(a.reason), _ = () => a.removeEventListener(ei, c);
    a.addEventListener(ei, c), s.then(_, _);
  }
  return {
    writable: i,
    closed: s,
    abortPipe: () => {
      r = !0, n.abort();
    }
  };
}
function ii(t) {
  const { reader: e } = t;
  e && e.releaseLock(), t.reader = null, t.writer = null;
}
function hr(t) {
  const { worker: e } = t;
  if (e)
    try {
      e.terminate();
    } catch {
    }
  t.interface = null;
}
function en(t, e, n, r, i = !0) {
  const { createWorker: o } = n;
  let s, a, c;
  if (o)
    s = o();
  else if (yn === N || ni !== t) {
    const _ = typeof t == ct;
    _ ? a = t(i) : a = t;
    const A = a.startsWith("data:"), d = a.startsWith("blob:");
    if (A || d) {
      r === N && (r = !1), r && (c = ti);
      try {
        s = new Worker(a, c);
      } catch (l) {
        if (d)
          try {
            URL.revokeObjectURL(a);
          } catch {
          }
        if (_ && d)
          return en(t, e, n, r, !1);
        if (r)
          throw l;
        return en(t, e, n, !0, !1);
      }
    } else {
      r === N && (r = !0), r && (c = ti);
      try {
        a = new URL(a, e);
      } catch {
      }
      try {
        s = new Worker(a, c);
      } catch (l) {
        if (r)
          return en(t, e, n, !1, i);
        throw l;
      }
    }
    ni = t, yn = a, ri = c;
  } else
    s = new Worker(yn, ri);
  return s.addEventListener(au, (_) => {
    n.workerAlive = !0, Ho(n), Nu(_, n);
  }), s.addEventListener(qn, (_) => oi(_, n)), s.addEventListener(Au, (_) => oi(_, n)), s;
}
function Su(t) {
  if (t.startupTimeout = null, t.workerAlive)
    return;
  const { rejectResult: e, writer: n } = t;
  if (hr(t), t.worker = null, e) {
    const r = new Error(Bo);
    r.workerStartupFailed = !0, e(r), n && n.releaseLock();
  }
}
function Ho(t) {
  const { startupTimeout: e } = t;
  e && (clearTimeout(e), t.startupTimeout = null);
}
function oi(t, e) {
  t.preventDefault && t.preventDefault(), Ho(e);
  const { workerAlive: n, rejectResult: r, writer: i, onTaskFinished: o } = e;
  hr(e), n || (e.worker = null);
  let s = t.error || new Error(t.message || qn);
  n || (s = Object.assign(new Error(s.message || qn), { workerStartupFailed: !0 }), e.startupError = s), r && (r(s), i && i.releaseLock(), n && o());
}
function Jn(t, { worker: e, writer: n }) {
  try {
    const { value: r } = t;
    if (r) {
      t.value = tc(r);
      try {
        e.postMessage(t, [t.value.buffer]);
      } catch {
        e.postMessage(t);
      }
    } else
      e.postMessage(t);
  } catch (r) {
    throw n && n.releaseLock(), r;
  }
}
async function Nu({ data: t }, e) {
  const { type: n, value: r, messageId: i, result: o, error: s, errorValue: a } = t, { reader: c, writer: _, resolveResult: A, rejectResult: d, onTaskFinished: l, generation: u } = e, R = () => e.generation != u;
  try {
    if (s)
      f(gu(s, a));
    else {
      if (n == uu) {
        const { value: T, done: h } = await c.read();
        R() || Jn({ type: Jr, value: T, done: h, messageId: i }, e);
      }
      if (n == Jr) {
        const T = new Uint8Array(r);
        await _.ready, await _.write(T), R() || Jn({ type: fu, messageId: i }, e);
      }
      n == lu && I(o);
    }
  } catch (T) {
    R() || (hr(e), f(T));
  }
  function f(T) {
    R() || (d(T), E(), Lt(T) && T.codecImportFailed || l());
  }
  function I(T) {
    R() || (A(T), E(), l());
  }
  function E() {
    _ && _.releaseLock();
  }
}
function gu(t, e) {
  const { message: n, stack: r, code: i, name: o, outputSize: s, cause: a, codecImportFailed: c } = t;
  let _;
  if (e ? _ = e.value : _ = Object.assign(new Error(n), { stack: r, code: i, name: o }), Lt(_))
    try {
      s !== N && (_.outputSize = s), c && (_.codecImportFailed = !0), a && (Lt(_.cause) || (_.cause = Object.assign(new Error(a.message), { name: a.name })), a.code !== N && _.cause.code !== a.code && (_.cause.code = a.code)), e && (_.name !== o && (_.name = o), _.code !== i && (_.code = i));
    } catch {
    }
  return _;
}
let Kt = [];
const qt = [];
let le, nn, si = 0;
async function Du(t, e) {
  const { options: n, config: r } = e, { useWebWorkers: i, useCompressionStream: o, compressed: s, checkCrc32: a, computeCrc32: c, encrypted: _, format: A, codecURI: d } = n, { workerURI: l, createWorker: u, maxWorkers: R } = r;
  A && (d && (n.codecURI = Ou(d, r.baseURI)), await Vc(A, n.codecURI));
  const f = !s && !a && !c && !_, I = A === N || !!n.codecURI;
  return e.useWebWorkers = !f && I && (i || i === N && r.useWebWorkers), e.workerURI = e.useWebWorkers && l ? l : N, e.createWorker = e.useWebWorkers && u ? u : N, n.useCompressionStream = o || o === N && r.useCompressionStream, (await E()).run();
  async function E() {
    const h = Kt.find((S) => !S.busy);
    if (h)
      return ai(h), new Fe(h, t, e, T);
    if (Kt.length < R) {
      const S = { indexWorker: si };
      return si++, Kt.push(S), new Fe(S, t, e, T);
    } else
      return new Promise((S) => {
        qt.push({ resolve: S, stream: t, workerOptions: e }), nn = r.workerStarvationTimeout, An();
      });
  }
  function T(h) {
    if (Sr(), h.terminated)
      return h.terminated = !1, pu();
    if (qt.length) {
      const [{ resolve: S, stream: U, workerOptions: P }] = qt.splice(0, 1);
      S(new Fe(h, U, P, T)), An();
    } else h.worker ? (ai(h), wu(h, e)) : Kt = Kt.filter((S) => S != h);
  }
}
function Ou(t, e) {
  try {
    return new URL(t, e).toString();
  } catch {
    return t;
  }
}
function An() {
  !le && qt.length && Number.isFinite(nn) && nn >= 0 && (le = setTimeout(mu, nn));
}
function Sr() {
  le && (clearTimeout(le), le = null);
}
function mu() {
  if (le = null, qt.length) {
    const [{ resolve: t, stream: e, workerOptions: n }] = qt.splice(0, 1);
    t(new Fe({}, e, Yo(n), ko)), An();
  }
}
function pu() {
  const t = qt.splice(0).map(({ resolve: e, stream: n, workerOptions: r }) => new Promise((i) => {
    e(new Fe({}, n, Yo(r), () => {
      ko(), i();
    }));
  }));
  return Sr(), Promise.all(t);
}
function Yo(t) {
  return Object.assign({}, t, { useWebWorkers: !1, workerURI: N, createWorker: N });
}
function ko() {
  Sr(), An();
}
function wu(t, e) {
  const { config: n } = e, { terminateWorkerTimeout: r } = n;
  Number.isFinite(r) && r >= 0 && (t.terminateTimeout = setTimeout(async () => {
    Kt = Kt.filter((i) => i != t);
    try {
      await t.terminate();
    } catch {
    }
  }, r));
}
function ai(t) {
  const { terminateTimeout: e } = t;
  e && (clearTimeout(e), t.terminateTimeout = null);
}
const Lu = "\0☺☻♥♦♣♠•◘○◙♂♀♪♫☼►◄↕‼¶§▬↨↑↓→←∟↔▲▼ !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~⌂ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■ ".split("");
function bu(t) {
  let e = "";
  for (let n = 0; n < t.length; n++)
    e += Lu[t[n]];
  return e;
}
function rn(t, e) {
  return Pu(t, e, !0);
}
function ci(t) {
  if (t.some((e) => e > 127))
    try {
      return new TextDecoder("utf-8", { fatal: !0 }).decode(t), !0;
    } catch {
      return !1;
    }
  else
    return !1;
}
function Pu(t, e, n) {
  return e && e.trim().toLowerCase() == "cp437" ? bu(t) : new TextDecoder(e, { ignoreBOM: n }).decode(t);
}
const Cu = "Writer iterator completed too soon", Fu = "Invalid writer (size must be writable)", yu = "writable", ui = Symbol();
class Wo {
  constructor() {
    this.size = 0;
  }
  init() {
    this.initialized = !0;
  }
}
class Nr extends Wo {
  get readable() {
    return this.createReadable();
  }
  createReadable({ offset: e = 0, size: n, chunkSize: r = Rr(no()) } = {}) {
    const i = this;
    let o = 0;
    return r = ro(r), new ReadableStream({
      async pull(s) {
        const a = n === N ? r : Math.min(r, n - o), c = await V(i, e + o, a);
        c.length && (s.enqueue(c), o += c.length), (n !== N && o >= n || !c.length && a) && s.close();
      }
    });
  }
}
let $n, Xo;
function Mu() {
  Xo = (async () => {
    try {
      const e = new Blob([new Uint8Array(3)]).slice(1, 2).stream().getReader();
      let n = 0, r = await e.read();
      for (; !r.done; )
        n += r.value.length, r = await e.read();
      $n = n == 1;
    } catch {
      $n = !1;
    }
  })();
}
class zo extends Nr {
  constructor(e) {
    super(), Object.assign(this, {
      sourceBlob: e,
      size: e.size
    }), Xo || Mu();
  }
  createReadable(e) {
    const n = this, { sourceBlob: r, size: i } = n, { offset: o = 0, size: s = i - o } = e || {};
    if (typeof r.stream == ct) {
      if (!o && s >= i)
        return Ee(r.stream());
      if ($n)
        return Ee(r.slice(o, o + s).stream());
    }
    return super.createReadable(e);
  }
  async readUint8Array(e, n) {
    const r = this, i = e + n;
    let a = await (!e && i >= r.size ? r.sourceBlob : r.sourceBlob.slice(e, i)).arrayBuffer();
    return a.byteLength > n && (a = a.slice(e, i)), new Uint8Array(a);
  }
}
class a0 extends Nr {
  constructor(e) {
    super(), e = new Uint8Array(e.buffer, e.byteOffset, e.byteLength), Object.assign(this, {
      array: e,
      size: e.length
    });
  }
  readUint8Array(e, n) {
    return this.array.slice(e, e + n);
  }
}
class xu extends Nr {
  constructor(e) {
    super(), this.readers = e;
  }
  async init() {
    const e = this;
    e.lastDiskNumber = 0;
    const n = e.readers = await Promise.all(e.readers.map(vu));
    e.diskOffsets = n.map((r) => {
      const i = e.size;
      return e.size += r.size, i;
    }), super.init();
  }
  getDiskOffset(e) {
    const { diskOffsets: n, size: r } = this, i = n[e];
    return i === N ? r : i;
  }
  async readUint8Array(e, n) {
    const r = this, { readers: i } = this;
    let o, s = 0, a = e;
    for (; i[s] && a >= i[s].size; )
      a -= i[s].size, s++;
    const c = i[s];
    if (c) {
      const _ = c.size;
      if (a + n <= _)
        o = await V(c, a, n);
      else {
        const A = _ - a, d = await V(c, a, A), l = await r.readUint8Array(e + A, n - A);
        o = Vt(d, l);
      }
    } else
      o = Dt;
    return r.lastDiskNumber = Math.max(s, r.lastDiskNumber), o;
  }
}
class Uu extends Wo {
  constructor(e, n = 4294967295) {
    super();
    const r = this;
    Object.assign(r, {
      diskNumber: 0,
      diskOffset: 0,
      size: 0,
      maxSize: n,
      availableSize: n
    });
    let i, o, s;
    const a = new WritableStream({
      async write(d) {
        if (d === ui) {
          s && await _();
          return;
        }
        const { availableSize: l } = r;
        if (s)
          d.length >= l ? (await c(d.subarray(0, l)), await _(), d.length > l && await this.write(d.subarray(l))) : await c(d);
        else {
          const { value: u, done: R } = await e.next();
          if (R && !u)
            throw new Error(Cu);
          i = u, i.size = 0, i.maxSize && (r.maxSize = i.maxSize), r.availableSize = r.maxSize, await Te(i), o = u.writable, s = o.getWriter(), await this.write(d);
        }
      },
      async close() {
        s && (await s.ready, await A());
      },
      async abort(d) {
        s && await s.abort(d);
      }
    });
    Object.defineProperty(r, yu, {
      get() {
        return a;
      }
    });
    async function c(d) {
      const l = d.length;
      l && (await s.ready, await s.write(d), i.size += l, r.availableSize -= l);
    }
    async function _() {
      await A(), r.diskOffset += i.size, r.diskNumber++, s = null, r.availableSize = r.maxSize;
    }
    async function A() {
      await s.close();
    }
  }
  async closeDisk() {
    const e = this.writable.getWriter();
    try {
      await e.ready, await e.write(ui);
    } finally {
      e.releaseLock();
    }
  }
}
class Zo {
  constructor(e) {
    return Array.isArray(e) && (e = new xu(e)), (e instanceof ReadableStream || typeof e.getReader == ct) && (e = {
      readable: Ee(e)
    }), e;
  }
}
class Bu {
  constructor(e) {
    e.writable === N && typeof e.next == ct && (e = new Uu(e)), (e instanceof WritableStream || typeof e.getWriter == ct) && (e = {
      writable: Xc(e)
    });
    try {
      e.size = e.size === N ? 0 : e.size;
    } catch {
      throw new Error(Fu);
    }
    return e;
  }
}
function Gu(t) {
  return !!(t && t.getData);
}
async function Te(t, e) {
  if (t.init && !t.initialized)
    await t.init(e);
  else
    return Promise.resolve();
}
async function vu(t) {
  return t = new Zo(t), await Te(t), (t.size === N || !t.readUint8Array) && (t = new zo(await zn(t.readable)), await Te(t)), t;
}
function V(t, e, n) {
  return t.readUint8Array(e, n);
}
function Et(t, e, n) {
  if (!t.some((r) => r.reason == e)) {
    const r = { reason: e };
    n !== N && (r.filename = n), t.push(r);
  }
}
const Ko = "filename", jo = "rawFilename", Vo = "comment", qo = "rawComment", Jo = "uncompressedSize", $o = "compressedSize", Qo = "offset", ts = "diskNumberStart", Qn = "lastModDate", tr = "rawLastModDate", es = "lastAccessDate", ns = "rawLastAccessDate", rs = "creationDate", is = "rawCreationDate", Hu = "internalFileAttributes", Yu = "externalFileAttributes", ku = "msdosAttributesRaw", Wu = "msdosAttributes", Xu = "msDosCompatible", zu = "zip64", Zu = "encrypted", Ku = "version", ju = "versionMadeBy", Vu = "zipCrypto", qu = "directory", Ju = "executable", $u = "symlink", Qu = "compressionMethod", tf = "signature", ef = "crc32", nf = "extraField", rf = "extraFieldInfoZip", of = "extraFieldUnix", sf = "extraFieldUnixType1", af = "extraFieldPkwareUnix", cf = "uid", uf = "gid", ff = "unixMode", lf = "setuid", _f = "setgid", Ef = "sticky", Tf = "bitFlag", Rf = "rawBitFlag", Af = "filenameLength", df = "extraFieldLength", If = "unixExternalUpper", hf = "filenameUTF8", Sf = "commentUTF8", Nf = "rawExtraField", gf = "extraFieldZip64", Df = "extraFieldUnicodePath", Of = "extraFieldUnicodeComment", mf = "extraFieldAES", pf = "extraFieldNTFS", wf = "extraFieldExtendedTimestamp", Lf = "extraFieldUSDZ", bf = [
  Ko,
  jo,
  Jo,
  $o,
  Qn,
  tr,
  Vo,
  qo,
  es,
  ns,
  rs,
  is,
  Qo,
  ts,
  Hu,
  Yu,
  ku,
  Wu,
  Xu,
  zu,
  Zu,
  Ku,
  ju,
  Vu,
  qu,
  Ju,
  $u,
  Qu,
  tf,
  ef,
  nf,
  of,
  rf,
  sf,
  af,
  cf,
  uf,
  ff,
  If,
  lf,
  _f,
  Ef,
  Tf,
  Rf,
  Af,
  df,
  hf,
  Sf,
  Nf,
  gf,
  Df,
  Of,
  mf,
  pf,
  wf,
  Lf
];
class fi {
  constructor(e) {
    bf.forEach((n) => this[n] = e[n]);
  }
}
function Pf(t, e, n) {
  return t ? e ? 12 : 16 + n * 4 : 0;
}
const me = "File format is not recognized", Cf = "End of central directory not found", li = "End of Zip64 central directory locator not found", Ff = "Central directory header not found", yf = "File contains encrypted entry", _i = "Encryption method not supported", Ei = "Split zip file", Mf = "Entry data out of bounds", xf = "Ambiguous archive", Uf = "Encrypted central directory is not supported", Bf = "Unsafe filename", Gf = "Invalid strictness (must be 'strict', 'balanced' or 'tolerant')", vf = "Invalid filenameValidation (must be 'strict', 'balanced' or 'tolerant')", Hf = "Invalid maxAppendedDataSize (must be a number greater than or equal to 0)", Yf = "64-bit value exceeds Number.MAX_SAFE_INTEGER", kf = "unsorted central directory", Wf = "unknown version needed to extract", Xf = "compressed patched data", os = "malformed extra field", zf = "unknown zip64 extensible data", Ti = "wrapped entries count", Ri = "appended data", Ai = "prepended data", Zf = "prepended central directory", Kf = "trailing central directory data", jf = "mismatched central directory offset", Vf = "missing zip64 extra field", qf = "duplicate filename", $e = "mismatched zip64 end of central directory record", Jf = "multiple end of central directory records", $f = "mismatched local file header (filename)", Qf = "mismatched local file header (general purpose bit flag)", tl = "mismatched local file header (compression method)", ss = "mismatched local file header (crc32 or sizes)", el = 63, nl = /^[a-zA-Z]:/, rl = /(^|[\\/])\.\.([\\/]|$)/, di = "utf-8", il = "UTF8", Ii = "cp437", hi = 2121, as = 1, cs = [
  [Jo, 4294967295],
  [$o, 4294967295],
  [Qo, 4294967295],
  [ts, 65535]
], Si = {
  65535: {
    getValue: y,
    bytes: 4
  },
  4294967295: {
    getValue: ut,
    bytes: 8
  }
}, ol = BigInt(Number.MAX_SAFE_INTEGER), sl = 64, al = 1032, Ni = 0, gr = 1, dn = 2;
class c0 {
  constructor(e, n = {}) {
    Object.assign(this, {
      reader: new Zo(e),
      options: n || {},
      readRanges: { indexes: /* @__PURE__ */ new Set(), sortedRanges: [], pendingRanges: [] },
      entriesMissingZip64ExtraField: /* @__PURE__ */ new WeakSet()
    });
  }
  async *getEntriesGenerator(e = {}) {
    const n = this;
    let { reader: r } = n;
    if (await Te(r), (r.size === N || !r.readUint8Array) && (r = new zo(await zn(r.readable)), await Te(r)), r.size < 22)
      throw new Error(me);
    const i = n.warnings = [], o = Es(e, n.options), s = o == de, a = o != Jt, c = Pl(J(n, e, Ca), o), _ = Ll(J(n, e, ba), o), A = J(n, e, Pa), { endOfDirectoryInfo: d, endOfDirectoryReachingEndCount: l } = await Cl(r, a, c);
    if (!d)
      throw await Dl(r) ? new Error(Ei) : new Error(Cf);
    a && l > 1 && on(Jf);
    const u = k(d);
    let R = y(u, 12), f = y(u, 16);
    const I = d.offset, E = x(u, 20), T = I + 22 + E, h = r.size - T;
    h > c && on(Ri), h > 0 && Et(i, Ri);
    let S = x(u, 4);
    const U = r.lastDiskNumber || 0;
    let P = x(u, 6), m = x(u, 10), g = 0, C, H, M, B, D = 56, F;
    const Q = f == 4294967295 || R == 4294967295 || m == 65535 || P == 65535;
    if (f != 4294967295 && P != 65535 && (f += ae(r, P)), Q) {
      const z = d.offset >= 20 ? await V(r, d.offset - 20, 20) : Dt, O = k(z);
      if (z.length == 20 && y(O, 0) == 117853008) {
        f = ae(r, y(O, 4)) + ut(O, 8);
        let _t = await V(r, f, 56), j = k(_t);
        if (_t.length < 56 || y(j, 0) != 101075792) {
          const rt = d.offset - 20;
          let et = rt - 56;
          if (await In(r, et, 101075792) || (et = await fl(r, rt)), et !== N && et >= 0 && f != et) {
            const It = f;
            f = et, f > It && (g = f - It), _t = await V(r, f, 56), j = k(_t);
          }
        }
        if (_t.length < 56 || y(j, 0) != 101075792)
          throw new Error(li);
        if (M = !0, B = ut(j, 4) > 44, B) {
          const rt = Math.min(
            ut(j, 4) - 44,
            r.size - f - 56
          );
          if (rt > 0) {
            D += rt;
            const et = await V(r, f + 56, rt);
            F = Tl(et);
          }
        }
        S == 65535 ? S = y(j, 16) : S != y(j, 16) && St(s, i, $e), P == 65535 ? P = y(j, 20) : P != y(j, 20) && St(s, i, $e), m == 65535 ? m = ut(j, 32) : m != ut(j, 32) && St(s, i, $e), R == 4294967295 ? R = ut(j, 40) : R != ut(j, 40) && St(s, i, $e), f = ae(r, P) + ut(j, 48) + g;
      } else if (f == 4294967295 || R == 4294967295 || P == 65535)
        throw new Error(li);
    }
    let Y = R;
    const Z = d.offset - (M ? D + 20 : 0);
    if (U != S)
      throw new Error(Ei);
    if (f < 0)
      throw new Error(me);
    let v = 0, X = f < r.size ? await V(r, f, R) : Dt, K = k(X);
    if (R) {
      let z = Z - R;
      if (f != z && P == S) {
        const O = X.length >= 4 && (y(K, v) == 33639248 || !!(F && F.compressedSize) || Mn(K));
        if (!O && z < 0)
          throw new Error(me);
        let _t = !O;
        if (z >= 0 && z + 4 <= r.size) {
          let j = await Di(r, z);
          if (!j) {
            const rt = await ul(r, Z), et = rt - R;
            rt !== N && et >= 0 && await Di(r, et) && (z = et, j = !0);
          }
          O && (_t = j);
        }
        if (_t && z != f) {
          const j = f;
          f = z, X = await V(r, f, R), K = k(X);
          const rt = f - j, { localHeaderFound: et, shiftedLocalHeaderFound: It } = await ll(r, X, K, rt);
          rt > 0 && !(et && !It) ? (g += rt, C = O) : (St(s, i, jf), rt < 0 && !et && It && (g += rt));
        }
      }
      if (X.length < 4)
        throw new Error(me);
    } else !m && f < Z && P == S && (g += Z - f, f = Z);
    const bt = Z - f;
    if (R != bt && bt >= 0 && P == S && (R = bt, X = await V(r, f, R), K = k(X)), f < 0 || f >= r.size)
      throw new Error(me);
    n.directoryOffset = f, n.directoryLength = Y;
    const Pt = Pi(n, e, Fa);
    let dt, Ct;
    if (Pt && m && X.length >= 4 && y(K, 0) != 33639248 && (B || Mn(K))) {
      const z = El(F, Y, X.length);
      Ct = X.subarray(z), X = await Pt(X.subarray(0, z), F), K = k(X), Y = X.length, dt = !0;
    }
    F && !dt && (X.length < 4 || y(K, 0) == 33639248) && Et(i, zf), H = f;
    const Ft = J(n, e, ua), kt = J(n, e, fa), lt = /* @__PURE__ */ new Set();
    let Se, Ne = -1 / 0;
    const Bt = !s && !M;
    !m && Bt && (m = gi(K, X, v), m && Et(i, Ti));
    const yt = Object.assign({}, n.options, e, { [Xi]: o });
    delete yt[Wi];
    for (let z = 0; z < m; z++) {
      const O = new cl(r, yt);
      if (v + 46 > X.length || y(K, v) != 33639248)
        throw z == 0 && !dt && (B || Mn(K)) ? new Error(Uf) : new Error(Ff);
      us(O, K, v + 6);
      const _t = !!O.bitFlag.languageEncodingFlag, j = v + 46, et = j + O.filenameLength + O.extraFieldLength, It = x(K, v + 4), Oe = It >> 8 == 0, Ke = It >> 8 == 3, je = x(K, v + 32), Ve = et + je, mt = new Uint8Array(X.subarray(j, Ve)), Xt = mt.subarray(0, O.filenameLength), zt = mt.subarray(O.filenameLength + O.extraFieldLength), ot = _t || !Ft && ci(Xt), Mt = _t || !kt && ci(zt), br = y(K, v + 38), Qt = br & 255, Pr = {
        readOnly: !!(Qt & 1),
        hidden: !!(Qt & 2),
        system: !!(Qt & 4),
        directory: !!(Qt & 16),
        archive: !!(Qt & 32)
      }, qs = y(K, v + 42), Cr = Pi(n, e, la) || rn, Fr = ot ? di : Ft || Ii, yr = Mt ? di : kt || Ii;
      let ht = Cr(Xt, Fr, ya);
      ht === N && (ht = rn(Xt, Fr));
      let Pn = Cr(zt, yr, Ma);
      Pn === N && (Pn = rn(zt, yr)), Object.assign(O, {
        index: z,
        decryptedDirectory: dt,
        versionMadeBy: It,
        msDosCompatible: Oe,
        zip64: !1,
        compressedSize: 0,
        uncompressedSize: 0,
        commentLength: je,
        offset: qs,
        diskNumberStart: x(K, v + 34),
        internalFileAttributes: x(K, v + 36),
        externalFileAttributes: br,
        msdosAttributesRaw: Qt,
        msdosAttributes: Pr,
        rawFilename: Xt,
        filenameUTF8: ot,
        commentUTF8: Mt,
        rawExtraField: mt.subarray(O.filenameLength, O.filenameLength + O.extraFieldLength),
        rawComment: zt,
        filename: ht,
        comment: Pn
      });
      let Mr;
      try {
        Mr = fs(O, O, K, v + 6);
      } catch (it) {
        if (s || it.message != pn)
          throw it;
        O.zip64ExtraFieldMissing = !0, Et(i, Vf, O.filename);
      }
      if (ht = O.filename, A) {
        const it = A(ht);
        it !== N && (ht = O.filename = it);
      }
      if (bl(ht, _)) {
        const it = new Error(Bf);
        throw it.filename = ht, it;
      }
      if (Mr && Et(i, os, ht), O.zip64ExtraFieldMissing && O.offset == 4294967295)
        H = 0;
      else {
        O.offset += g;
        const it = ae(r, O.diskNumberStart) + O.offset;
        H = Math.min(it, H), it < Ne && Et(i, kf, ht), Ne = it;
      }
      (O.version & 255) > el && Et(i, Wf, ht), (O.rawBitFlag & 32) == 32 && Et(i, Xf, ht), lt.has(O.filename) && (Se = !0), lt.add(O.filename);
      const te = O.externalFileAttributes >> 16 & 65535;
      O.unixMode === N && te & 16877 && (O.unixMode = te);
      const Js = !!(O.unixMode & 2048), $s = !!(O.unixMode & 1024), Qs = !!(O.unixMode & 512), xr = ((O.unixMode === N ? te : O.unixMode) & 61440) == 40960, ta = O.unixMode !== N && (O.unixMode & 61440) == 16384, ea = (te & 61440) == 16384, Ur = ta || ea || Oe && Pr.directory || O.filename.endsWith(ia), na = !xr && !Ur && (O.unixMode !== N ? (O.unixMode & 73) != 0 : Ke && (te & 73) != 0);
      Object.assign(O, {
        setuid: Js,
        setgid: $s,
        sticky: Qs,
        symlink: xr,
        unixExternalUpper: te,
        executable: na,
        directory: Ur,
        zipCrypto: O.encrypted && !O.extraFieldAES
      });
      const ee = new fi(O);
      if (O.zip64ExtraFieldMissing && n.entriesMissingZip64ExtraField.add(ee), ee.getData = (it, qe) => O.getData(it, ee, n, qe), ee.arrayBuffer = async (it) => {
        const qe = new TransformStream(), Gr = zn(qe.readable).then((ra) => ra.arrayBuffer());
        return Gr.catch(() => {
        }), await O.getData(
          qe,
          ee,
          n,
          Object.assign({}, it, { preventClose: !1 })
        ), Gr;
      }, v = Ve, z == m - 1 && Bt) {
        const it = gi(K, X, v);
        it && (m += it, Et(i, Ti));
      }
      const { onprogress: Br } = e;
      if (Br)
        try {
          await Br(z + 1, m, new fi(O));
        } catch {
        }
      yield ee;
    }
    let Ot = v, gt = xn(X.subarray(v)) || (dt ? xn(Ct) : N);
    if (!gt && !dt) {
      const z = f + v, O = Math.min(Z - z, 65541);
      O >= 6 && (gt = xn(await V(r, z, O)));
    }
    gt && (n.digitalSignature = gt, Ot = v + 6 + gt.length), (v != Y && Ot != Y || !dt && v != R && Ot != R) && St(s, i, Kf), Se && St(s, i, qf);
    const ge = J(n, e, _a), De = J(n, e, Ea), Wt = (s || ge) && m && H == 4 && await Ol(r) ? 4 : 0;
    return s && (g > 0 || m && H > Wt) && on(Ai), (g > 0 || m && H > 4) && Et(i, Ai), C && Et(i, Zf), ge && (n.prependedData = H > Wt ? await V(r, Wt, H - Wt) : Dt), n.comment = E ? await V(r, I + 22, E) : Dt, De && (n.appendedData = T < r.size ? await V(r, T, r.size - T) : Dt), !0;
  }
  async getEntries(e = {}) {
    const n = [];
    for await (const r of this.getEntriesGenerator(e))
      n.push(r);
    return n;
  }
  async close() {
    const { reader: e } = this;
    !e.readUint8Array && e.readable && !e.readable.locked && await e.readable.cancel();
  }
  [ca]() {
    return this.close();
  }
}
class cl {
  constructor(e, n) {
    Object.assign(this, {
      reader: e,
      options: n
    });
  }
  async getData(e, n, r, i = {}) {
    const o = this, { readRanges: s, directoryOffset: a } = r;
    if (o.zip64ExtraFieldMissing)
      throw new Error(pn);
    const c = no(), {
      reader: _,
      index: A,
      offset: d,
      diskNumberStart: l,
      extraFieldAES: u,
      extraFieldZip64: R,
      compressionMethod: f,
      bitFlag: I,
      rawBitFlag: E,
      crc32: T,
      rawLastModDate: h,
      uncompressedSize: S,
      compressedSize: U
    } = o, {
      dataDescriptor: P
    } = I, m = n.localDirectory = {}, g = n.warnings = [], C = ae(_, l) + d, H = await V(_, C, 30), M = k(H);
    let B = J(o, i, Ta), D = J(o, i, Ra);
    const F = Xa(J(o, i, Aa)), Q = !!F, Y = F === !0;
    if (Wa(B, D), B = B && B.length ? B : N, D = D && D.length ? D : N, u && u.originalCompressionMethod != 99)
      throw new Error(Zn);
    if (H.length < 30 || y(M, 0) != 67324752)
      throw new Error(oa);
    us(m, M, 4);
    const {
      extraFieldLength: Z,
      filenameLength: v
    } = m, X = m.dataOffset = C + 30 + v + Z, K = J(o, i, Na), bt = Es(i, o.options), Pt = pl(K, bt), dt = J(o, i, ga), Ct = wl(
      dt === N ? K : dt,
      bt
    );
    let Ft = Dt;
    if (Ct && (v || Z)) {
      const ot = await V(_, C + 30, v + Z);
      Ft = ot.subarray(0, v), m.rawExtraField = ot.subarray(v);
    } else
      m.rawExtraField = Z ? await V(_, C + 30 + v, Z) : Dt;
    Ct && (m.rawFilename = Ft), fs(o, m, M, 4, !0) && Et(g, os), yl(o, m, Ft, Ct, Pt ? N : g);
    const { lastAccessDate: kt, creationDate: lt, uid: Se, gid: Ne } = m;
    kt && n.lastAccessDate === N && (n.lastAccessDate = kt), lt && n.creationDate === N && (n.creationDate = lt), Se !== N && n.uid === N && (n.uid = Se), Ne !== N && n.gid === N && (n.gid = Ne);
    const Bt = J(o, i, Ia), yt = o.encrypted && (!Y || Bt), Ot = yt && !u;
    if (Y || (n.zipCrypto = Ot), yt && (o.rawBitFlag & 64) == 64)
      throw new Error(_i);
    const gt = Q ? N : Kc(f);
    if (f != 0 && f != 8 && f != 9 && !gt && !Q)
      throw new Error(Zn);
    if (yt) {
      if (!Ot && (u.strength < 1 || u.strength > 3))
        throw new Error(_i);
      if (!B && !D)
        throw new Error(yf);
    }
    if (X + U > Math.min(_.size, a))
      throw new Error(Mf);
    const ge = U, De = ka(J(o, i, da));
    Hr(De);
    let Wt = J(o, i, Sa);
    const z = J(o, i, ha);
    z && (Wt = !0);
    const { onstart: O, onprogress: _t, onend: j } = i, rt = f != 0 && !Q, et = Q ? U - Pf(yt, Ot, u && u.strength) : S, It = f == 9;
    let Oe = J(o, i, wa);
    It && (Oe = !1);
    const Ke = J(o, i, Oa), je = (Ke === N ? J(o, i, Da) : Ke) && !Q && (!yt || Ot || u && u.vendorVersion == as), Ve = {
      options: {
        codecType: xo,
        password: B,
        rawPassword: D,
        zipCrypto: Ot,
        encryptionStrength: u && u.strength,
        checkCrc32: je,
        checkAuthenticationCode: J(o, i, ma),
        passwordVerification: Ot && (P ? h >>> 8 & 255 : T >>> 24 & 255),
        outputSize: et,
        crc32: T,
        compressed: rt,
        encrypted: yt,
        useWebWorkers: J(o, i, pa),
        useCompressionStream: Oe,
        deflate64: It,
        format: gt ? gt.format : N,
        codecURI: gt ? gt.codecURI : N,
        compressionMethod: f,
        rawBitFlag: E,
        checkPasswordOnly: Bt
      },
      config: c,
      streamOptions: { signal: De, size: ge, onstart: O, onprogress: _t, onend: j }
    };
    Wt && (await hl({
      reader: _,
      fileEntry: n,
      index: A,
      offset: C,
      crc32: T,
      compressedSize: U,
      uncompressedSize: S,
      dataOffset: X,
      dataDescriptor: P || m.bitFlag.dataDescriptor,
      extraFieldZip64: R || m.extraFieldZip64,
      readRanges: s
    }), Ml(o, m, Pt ? N : g));
    let mt, Xt, zt;
    try {
      if (!z) {
        Bt && (e = new WritableStream()), e = new Bu(e), await Te(e, ml(et, U, rt)), { writable: mt } = e;
        const ot = Ee(_.createReadable({ offset: X, size: ge })), { outputSize: Mt } = await Du({ readable: ot, writable: mt }, Ve);
        if (Hr(De), Mt != et)
          throw Object.assign(new Error(ln), { outputSize: Mt });
        e.size += Mt;
      }
    } catch (ot) {
      if (Lt(ot) && ot.outputSize !== N && (e.size += ot.outputSize), !Bt || !Lt(ot) || ot.message != Ar)
        throw Xt = ot, zt = !0, ot;
    } finally {
      if (!(!Gu(e) && J(o, i, La)) && mt && !mt.locked) {
        const Mt = mt.getWriter();
        if (zt)
          try {
            await Mt.abort(Xt);
          } catch {
          }
        else
          await Mt.close();
      }
    }
    return Bt || z ? N : e.getData ? e.getData() : mt;
  }
}
function Mn(t) {
  return t.byteLength >= 4 && y(t, 0) == 134630224;
}
function gi(t, e, n) {
  let r = 0;
  for (; n + 46 <= e.length && y(t, n) == 33639248; )
    n += 46 + x(t, n + 28) + x(t, n + 30) + x(t, n + 32), r++;
  return r % 65536 ? 0 : r;
}
function Di(t, e) {
  return In(t, e, 33639248);
}
async function In(t, e, n) {
  if (e < 0 || e + 4 > t.size)
    return !1;
  const r = await V(t, e, 4);
  return y(k(r), 0) == n;
}
async function ul(t, e) {
  const n = Math.max(0, e - 65541), r = await V(t, n, e - n), i = k(r);
  for (let o = r.length - 6; o >= 0; o--)
    if (y(i, o) == 84233040 && o + 6 + x(i, o + 4) == r.length)
      return n + o;
}
async function fl(t, e) {
  const n = Math.max(0, e - 65591), r = await V(t, n, e - n), i = k(r);
  for (let o = r.length - 56; o >= 0; o--)
    if (y(i, o) == 101075792 && o + 12 + Number(i.getBigUint64(o + 4, !0)) == r.length)
      return n + o;
}
async function ll(t, e, n, r) {
  let i = { localHeaderFound: !1, shiftedLocalHeaderFound: !1 }, o = 0;
  for (; o + 46 <= e.length && y(n, o) == 33639248; ) {
    const s = _l(e, n, o);
    if (s !== N) {
      const a = await In(t, s, 67324752), c = await In(t, s + r, 67324752);
      if (o || (i = { localHeaderFound: a, shiftedLocalHeaderFound: c }), a != c)
        return { localHeaderFound: a, shiftedLocalHeaderFound: c };
    }
    o += 46 + x(n, o + 28) + x(n, o + 30) + x(n, o + 32);
  }
  return i;
}
function _l(t, e, n) {
  const r = y(e, n + 42);
  if (r != 4294967295)
    return r;
  let i = n + 46 + x(e, n + 28);
  const o = Math.min(i + x(e, n + 30), t.length);
  for (; i + 4 <= o; ) {
    const s = x(e, i), a = x(e, i + 2);
    if (s == 1) {
      let c = i + 4;
      return y(e, n + 24) == 4294967295 && (c += 8), y(e, n + 20) == 4294967295 && (c += 8), c + 8 <= o ? ut(e, c) : N;
    }
    i += 4 + a;
  }
  return N;
}
function xn(t) {
  if (t.length >= 6) {
    const e = k(t);
    if (y(e, 0) == 84233040) {
      const n = x(e, 4);
      if (6 + n <= t.length)
        return new Uint8Array(t.subarray(6, 6 + n));
    }
  }
}
function El(t, e, n) {
  const r = t && t.compressedSize ? t.compressedSize : e;
  return r > 0 && r <= n ? r : n;
}
function Tl(t) {
  const e = { rawExtensibleData: t };
  if (t.length >= 28) {
    const n = k(t), r = x(n, 26);
    Object.assign(e, {
      compressionMethod: x(n, 0),
      compressedSize: ut(n, 2),
      uncompressedSize: ut(n, 10),
      encryptionAlgorithm: x(n, 18),
      bitLength: x(n, 20),
      flags: x(n, 22),
      hashAlgorithm: x(n, 24),
      hashData: t.subarray(28, 28 + r)
    });
  }
  return e;
}
function us(t, e, n) {
  const r = t.rawBitFlag = x(e, n + 2), i = (r & 1) == 1, o = y(e, n + 6);
  Object.assign(t, {
    encrypted: i,
    version: x(e, n),
    bitFlag: {
      level: (r & 6) >> 1,
      dataDescriptor: (r & 8) == 8,
      languageEncodingFlag: (r & 2048) == 2048
    },
    rawLastModDate: o,
    lastModDate: xl(o),
    filenameLength: x(e, n + 22),
    extraFieldLength: x(e, n + 24)
  });
}
function fs(t, e, n, r, i) {
  const { rawExtraField: o } = e, s = e.extraField = /* @__PURE__ */ new Map(), a = k(o);
  let c = 0, _ = !1;
  try {
    for (; c < o.length; ) {
      const g = x(a, c), C = x(a, c + 2);
      s.set(g, {
        type: g,
        data: o.slice(c + 4, c + 4 + C)
      }), c += 4 + C;
    }
  } catch {
    _ = !0;
  }
  c > o.length && (_ = !0);
  const A = x(n, r + 4);
  Object.assign(e, {
    signature: y(n, r + 10),
    crc32: y(n, r + 10),
    compressedSize: y(n, r + 14),
    uncompressedSize: y(n, r + 18)
  });
  const d = s.get(1);
  let l;
  d ? (Rl(d, e, i) || (_ = !0), e.extraFieldZip64 = d) : cs.some(([g, C]) => e[g] == C) && (i ? _ = !0 : l = !0);
  const u = s.get(28789);
  u && (Oi(u, Ko, jo, e, t), e.extraFieldUnicodePath = u);
  const R = s.get(25461);
  R && (Oi(R, Vo, qo, e, t), e.extraFieldUnicodeComment = R);
  const f = s.get(39169);
  f && (A == 99 || e.encrypted) && f.data.length >= 7 ? (Al(f, e, A), e.extraFieldAES = f) : (f && (_ = !0), e.compressionMethod = A);
  const I = s.get(13);
  I && (mi(I, e), e.extraFieldPkwareUnix = I);
  const E = s.get(22613);
  E && (mi(E, e), e.extraFieldUnixType1 = E);
  const T = s.get(21589);
  T && (Il(T, e, i), e.extraFieldExtendedTimestamp = T);
  const h = s.get(10);
  h && (dl(h, e), e.extraFieldNTFS = h);
  const S = s.get(30837);
  let U;
  S && (U = pi(S, e, !0), e.extraFieldInfoZip = S);
  const P = s.get(30805);
  P && (pi(P, U ? {} : e, !1), e.extraFieldUnix = P);
  const m = s.get(6534);
  if (m && (e.extraFieldUSDZ = m), l)
    throw new Error(pn);
  return _;
}
function Rl(t, e, n) {
  e.zip64 = !0;
  const r = k(t.data), i = cs.filter(([a, c]) => e[a] == c), o = i.reduce((a, [, c]) => a + Si[c].bytes, 0);
  if (t.data.length < o) {
    if (n)
      return !1;
    throw new Error(pn);
  }
  const s = [];
  try {
    for (let a = 0, c = 0; a < i.length; a++) {
      const [, _] = i[a], A = Si[_];
      s.push(A.getValue(r, c)), c += A.bytes;
    }
  } catch (a) {
    if (n)
      return !1;
    throw a;
  }
  return i.forEach(([a], c) => {
    e[a] = t[a] = s[c];
  }), !0;
}
function Oi(t, e, n, r, i) {
  if (t.data.length < 5) {
    t.valid = !1;
    return;
  }
  const o = k(t.data), s = new Ue();
  s.append(i[n]);
  const a = k(new Uint8Array(4));
  a.setUint32(0, s.get(), !0);
  const c = y(o, 1), _ = vt(o, 0);
  Object.assign(t, {
    version: _,
    [e]: rn(t.data.subarray(5)),
    valid: _ == 1 && !i.bitFlag.languageEncodingFlag && c == y(a, 0)
  }), t.valid && (r[e] = t[e], r[e + il] = !0);
}
function Al(t, e, n) {
  const r = k(t.data), i = vt(r, 4);
  Object.assign(t, {
    vendorVersion: vt(r, 0),
    vendorId: vt(r, 2),
    strength: i,
    originalCompressionMethod: n,
    compressionMethod: x(r, 5)
  }), e.compressionMethod = t.compressionMethod, t.vendorVersion != as && (e.crc32 = N);
}
function dl(t, e) {
  const n = k(t.data);
  let r = 4, i;
  try {
    for (; r < t.data.length && !i; ) {
      const o = x(n, r), s = x(n, r + 2);
      o == 1 && (i = t.data.slice(r + 4, r + 4 + s)), r += 4 + s;
    }
  } catch {
  }
  if (i && i.length == 24) {
    const o = k(i), s = o.getBigUint64(0, !0), a = o.getBigUint64(8, !0), c = o.getBigUint64(16, !0);
    Object.assign(t, {
      rawLastModDate: s,
      rawLastAccessDate: a,
      rawCreationDate: c
    });
    const _ = Bn(s), A = Bn(a), d = Bn(c), l = { lastModDate: _, lastAccessDate: A, creationDate: d };
    Object.assign(t, l), Object.assign(e, l, { rawLastAccessDate: a, rawCreationDate: c });
  }
}
function mi(t, e) {
  if (t.data.length < 8)
    return;
  const n = k(t.data), r = new Date((y(n, 0) | 0) * 1e3), i = new Date((y(n, 4) | 0) * 1e3), o = { lastAccessDate: r, lastModDate: i };
  t.data.length >= 12 && (o.uid = x(n, 8), o.gid = x(n, 10)), Object.assign(t, o), Object.assign(e, o);
}
function pi(t, e, n) {
  try {
    const r = k(t.data);
    let i, o;
    if (n) {
      let s = 0;
      const a = vt(r, s++), c = vt(r, s++);
      i = wi(t.data.subarray(s, s + c)), s += c;
      const _ = vt(r, s++);
      o = wi(t.data.subarray(s, s + _)), Object.assign(t, { version: a, uid: i, gid: o });
    } else t.data.length >= 4 && (i = x(r, 0), o = x(r, 2), Object.assign(t, { uid: i, gid: o }));
    return i !== N && (e.uid = i), o !== N && (e.gid = o), i !== N || o !== N;
  } catch {
  }
}
function wi(t) {
  const e = new Uint8Array(4);
  return e.set(t, 0), new DataView(e.buffer, e.byteOffset, 4).getUint32(0, !0);
}
function Il(t, e, n) {
  if (!t.data.length)
    return;
  const r = k(t.data), i = vt(r, 0), o = [], s = [];
  n ? ((i & 1) == 1 && (o.push(Qn), s.push(tr)), (i & 2) == 2 && (o.push(es), s.push(ns)), (i & 4) == 4 && (o.push(rs), s.push(is))) : t.data.length >= 5 && (o.push(Qn), s.push(tr));
  let a = 1;
  o.forEach((c, _) => {
    if (t.data.length >= a + 4) {
      const A = y(r, a);
      e[c] = t[c] = new Date((A | 0) * 1e3);
      const d = s[_];
      t[d] = A;
    }
    a += 4;
  });
}
async function hl({
  reader: t,
  fileEntry: e,
  index: n,
  offset: r,
  crc32: i,
  compressedSize: o,
  uncompressedSize: s,
  dataOffset: a,
  dataDescriptor: c,
  extraFieldZip64: _,
  readRanges: A
}) {
  let d = 0;
  if (c) {
    const I = !!_, E = await gl(t, a + o, { crc32: i, compressedSize: o, uncompressedSize: s, zip64: I });
    E ? (e.localDirectory.dataDescriptor = E, d = nr(E.zip64, E.signature)) : d = nr(I, !1);
  }
  const l = {
    start: r,
    end: a + o + d,
    fileEntry: e
  }, { indexes: u, sortedRanges: R, pendingRanges: f } = A;
  if (!u.has(n)) {
    const I = Sl(R, l) || f.find((E) => er(l, E));
    if (I) {
      const E = new Error(sa);
      throw E.overlappingEntry = I.fileEntry, E;
    }
    u.add(n), f.push(l), f.length * f.length > R.length && (f.sort((E, T) => E.start - T.start), A.sortedRanges = Nl(R, f), f.length = 0);
  }
}
function Sl(t, e) {
  let n = 0, r = t.length;
  for (; n < r; ) {
    const s = n + r >>> 1;
    t[s].start < e.start ? n = s + 1 : r = s;
  }
  const i = t[n - 1], o = t[n];
  if (i && er(e, i))
    return i;
  if (o && er(e, o))
    return o;
}
function er(t, e) {
  return t.start < e.end && e.start < t.end;
}
function Nl(t, e) {
  const n = [];
  let r = 0, i = 0;
  for (; r < t.length || i < e.length; )
    i == e.length || r < t.length && t[r].start < e[i].start ? n.push(t[r++]) : n.push(e[i++]);
  return n;
}
async function gl(t, e, { crc32: n, compressedSize: r, uncompressedSize: i, zip64: o }) {
  const a = Math.min(24, Math.max(0, t.size - e)), c = a ? await V(t, e, a) : Dt, _ = k(c), A = [[o, !0], [o, !1], [!o, !0], [!o, !1]].map(([d, l]) => Un(_, d, l)).filter((d) => d && d.compressedSize == r && d.uncompressedSize == i);
  return A.find((d) => d.crc32 == n) || A[0] || Un(_, o, !0) || Un(_, o, !1);
}
function Un(t, e, n) {
  const r = n ? 4 : 0;
  if (t.byteLength < nr(e, n) || n && y(t, 0) != 134695760)
    return N;
  const i = y(t, r);
  let o, s;
  try {
    e ? (o = ut(t, r + 4), s = ut(t, r + 12)) : (o = y(t, r + 4), s = y(t, r + 8));
  } catch {
    return N;
  }
  return { signature: n, zip64: e, crc32: i, compressedSize: o, uncompressedSize: s };
}
function nr(t, e) {
  return (t ? 20 : 12) + (e ? 4 : 0);
}
function ae(t, e) {
  return t.getDiskOffset ? t.getDiskOffset(e) : 0;
}
async function Dl(t) {
  return await ls(t) == 134695760;
}
async function Ol(t) {
  const e = await ls(t);
  return e == 134695760 || e == 808471376;
}
async function ls(t) {
  const e = await V(t, 0, 4);
  return y(k(e));
}
function _s(t) {
  return t === de || t === Er || t === Jt;
}
function ml(t, e, n) {
  return Math.min(t, n ? e * al : e);
}
function Es(t, e) {
  return Li(t, Li(e, Er));
}
function Li(t, e) {
  const n = t[Xi];
  if (n !== N) {
    if (!_s(n))
      throw new Error(Gf);
    return n;
  }
  const r = t[Wi];
  return r === N ? e : r ? de : e == Jt ? Jt : Er;
}
function pl(t, e) {
  return t === N ? e != Jt : !!t;
}
function wl(t, e) {
  return t === N ? e == de : !!t;
}
function Ll(t, e) {
  if (t === N)
    return e;
  if (!_s(t))
    throw new Error(vf);
  return t;
}
function bl(t, e) {
  if (e == Jt)
    return !1;
  const n = t.split("/");
  return n.length > 1 && n[n.length - 1] === "" && n.pop(), rl.test(t) || t.startsWith("/") || t.startsWith("\\") || nl.test(t) ? !0 : e == de && (n.includes(".") || n.includes("") || t.includes("\0"));
}
function Pl(t, e) {
  if (t !== N) {
    const n = Tr(t);
    if (typeof n != aa || Number.isNaN(n) || n < 0)
      throw new Error(Hf);
    return n;
  }
  return e == de ? 0 : e == Jt ? 1 / 0 : 65535;
}
async function Cl(t, e, n) {
  const { size: r } = t, i = Math.min(r, 65557), o = { remaining: sl };
  let s, a, c = 0;
  for await (const [_, A, d, l, u] of Ts(t, i)) {
    const R = x(_, l + 20);
    if (u + 22 + R == r) {
      const f = await Rs(t, _, A, l, u, r, o);
      if (f == dn) {
        if (s || (s = rr(d, l, u)), c++, !e || c > 1)
          break;
      } else f == gr && !a && (a = rr(d, l, u));
    }
  }
  return s || (s = a), s || (s = await Fl(t, n, o)), { endOfDirectoryInfo: s, endOfDirectoryReachingEndCount: c };
}
async function Fl(t, e, n) {
  const { size: r } = t, i = Math.min(r, e == 1 / 0 ? r : 65557 + e);
  let o, s;
  for await (const [a, c, _, A, d] of Ts(t, i)) {
    const l = rr(_, A, d);
    o || (o = l);
    const u = await Rs(t, a, c, A, d, r, n);
    if (u == dn)
      return l;
    u == gr && !s && (s = l);
  }
  return s || o;
}
async function* Ts(t, e) {
  const n = t.size - e, r = await V(t, n, e), i = k(r);
  for (let o = r.length - 22; o >= 0; o--)
    y(i, o) == 101010256 && (yield [i, n, r, o, n + o]);
}
function rr(t, e, n) {
  return { offset: n, buffer: new Uint8Array(t.subarray(e, e + 22)).buffer };
}
async function Rs(t, e, n, r, i, o, s) {
  const a = x(e, r + 10), c = y(e, r + 12), _ = y(e, r + 16);
  if (a == 65535 || c == 4294967295 || _ == 4294967295)
    return await bi(t, e, n, i - 20, o, s) == 117853008 ? dn : Ni;
  if (!a && !c)
    return gr;
  const A = x(e, r + 6);
  for (const d of [i - c, ae(t, A) + _])
    if (await bi(t, e, n, d, o, s) == 33639248)
      return dn;
  return Ni;
}
async function bi(t, e, n, r, i, o) {
  if (r < 0 || r + 4 > i)
    return N;
  if (r >= n)
    return y(e, r - n);
  if (o.remaining > 0) {
    o.remaining--;
    const s = await V(t, r, 4);
    return y(k(s), 0);
  }
  return N;
}
function yl(t, e, n, r, i) {
  const { rawFilename: o } = t, s = !i, a = t.decryptedDirectory && (e.rawBitFlag & 8192) == 8192;
  r && !a && (n.length != o.length || n.some((c, _) => c != o[_])) && St(s, i, $f), (e.rawBitFlag & hi) != (t.rawBitFlag & hi) && St(s, i, Qf), e.compressionMethod != t.compressionMethod && St(s, i, tl), !e.bitFlag.dataDescriptor && !a && (e.crc32 || e.compressedSize || e.uncompressedSize) && (e.crc32 != t.crc32 || e.compressedSize != t.compressedSize || e.uncompressedSize != t.uncompressedSize) && St(s, i, ss);
}
function Ml(t, e, n) {
  const { dataDescriptor: r } = e, i = t.decryptedDirectory && (e.rawBitFlag & 8192) == 8192;
  r && !i && (t.crc32 !== N && r.crc32 != t.crc32 || r.compressedSize != t.compressedSize || r.uncompressedSize != t.uncompressedSize) && St(!n, n, ss);
}
function St(t, e, n) {
  t ? on(n) : Et(e, n);
}
function on(t) {
  const e = new Error(xf);
  throw e.reason = t, e;
}
function J(t, e, n) {
  return e[n] === N ? t.options[n] : e[n];
}
function Pi(t, e, n) {
  return zi(J(t, e, n));
}
function xl(t) {
  const e = (t & 4294901760) >> 16, n = t & 65535, r = new Date(1980 + ((e & 65024) >> 9), ((e & 480) >> 5) - 1, e & 31, (n & 63488) >> 11, (n & 2016) >> 5, (n & 31) * 2, 0);
  return r < vr ? vr : r;
}
function Bn(t) {
  return new Date(Number(t / BigInt(1e4) - BigInt(116444736e5)));
}
function vt(t, e) {
  return t.getUint8(e);
}
function x(t, e) {
  return t.getUint16(e, !0);
}
function y(t, e) {
  return t.getUint32(e, !0);
}
function ut(t, e) {
  const n = t.getBigUint64(e, !0);
  if (n > ol)
    throw new Error(Yf);
  return Number(n);
}
BigInt(0);
BigInt("0x7fffffffffffffff");
try {
  io({ baseURI: import.meta.url });
} catch {
}
var { Uint8Array: tt, Uint16Array: nt, Int32Array: $t, TransformStream: As, Math: Ie, Error: Zt, Array: Ht } = globalThis, hn = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15], at = new tt(0), Gn = new nt(0), ze = [];
for (let t = 0; t < 6; t++) ze.push(t, t == 0 ? 8 : 4);
ze.push(0, 1);
var wn = [];
for (let t = 0; t < 14; t++) wn.push(t, t == 0 ? 4 : 2);
var Dr = new nt([0, 1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128, 192, 256, 384, 512, 768, 1024, 1536, 2048, 3072, 4096, 6144, 8192, 12288, 16384, 24576]), Or = new nt([0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 12, 14, 16, 20, 24, 28, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 0]);
function st(t, e, n, r, i) {
  if (i == 0) return;
  let o = t instanceof tt ? t : new tt(t.buffer, t.byteOffset, t.byteLength), s = n instanceof tt ? n.subarray(r, r + i) : new tt(n.buffer, n.byteOffset + r, i);
  o.set(s, e);
}
function ir(t, e, n) {
  n != 0 && (t instanceof tt ? t : new tt(t.buffer, t.byteOffset, t.byteLength)).fill(0, e, e + n);
}
function ds() {
  return { next_in: at, next_in_index: 0, avail_in: 0, total_in: 0, next_out: at, next_out_index: 0, avail_out: 0, total_out: 0, msg: "", t: 0, i: 0, l: 0, _: void 0 };
}
function Is(t, e) {
  let n = 1 << e;
  return { o: t, u: new tt(n), h: n, k: e, m: 0, v: 0, p: 0, T: 0 };
}
function he(t) {
  let e = [];
  for (let n = 0; n < t.length; n += 2) {
    let r = t[n], i = t[n + 1];
    for (let o = 0; o < i; o++) e.push(r);
  }
  return new nt(e);
}
var sn = class {
  constructor(t, e) {
    this.I = t, this.M = e, this.C = 0;
  }
}, an = class {
  constructor(t, e, n, r, i) {
    this.Z = t, this.W = e, this.q = n, this.O = r, this.S = i;
  }
};
function hs(t) {
  return ql[t < -6 || t > 2 ? 9 : 2 - t] || "";
}
function pe(t, e) {
  try {
    t.msg = hs(e);
  } catch (n) {
    t.msg = "zlib error " + String(e) + " (" + n + ")";
  }
  return e;
}
function Ss(t, e) {
  let n = t >>> 0, r = 0;
  for (let i = 0; i < e; i++) r = r << 1 | 1 & n, n >>>= 1;
  return r;
}
function G(t, e) {
  t.D[t.j++] = e;
}
function He(t, e) {
  G(t, 255 & e), G(t, e >>> 8 & 255);
}
function mr(t, e, n) {
  let r = 255 & n, i = 65535 & e, o = t.A + t.N;
  return t.D[o] = 255 & i, t.D[o + 1] = i >>> 8 & 255, t.D[o + 2] = r, t.N += 3, i = i - 1 & 65535, t.H[ws[r] + Ae + 1].R++, t.J[Ns(i)].R++, t.N == t.U;
}
function Ye(t, e) {
  let n = 255 & e, r = t.A + t.N;
  return t.D[r] = 0, t.D[r + 1] = 0, t.D[r + 2] = n, t.N += 3, t.H[n].R++, t.N == t.U;
}
function ke(t) {
  return t.h - Re;
}
function Ns(t) {
  return t < 256 ? Ci[t] : Ci[256 + (t >> 7)];
}
function gs(t) {
  let e = or + 7, n = 1 << e, r = (1 << e) - 1, i = Ie.floor((e + W - 1) / W), o = 1 << 8 + or;
  return { ...Is(t, 15), o: t, Y: 42, P: 0, B: void 0, F: 32767, G: e, V: n, L: r, X: i, $: new nt(32768), K: new nt(n), ee: o, D: new tt(32768), te: 0, ne: 32768, j: 0, re: 0, ie: 0, fe: 0, le: 0, _e: 0, oe: -2, ae: 0, ue: 0, ce: 0, se: 0, he: 0, de: 0, we: 0, be: 0, ke: 0, ge: 0, me: 0, ve: 0, pe: 0, xe: 0, Te: new $t(2 * Sn + 1), ye: new tt(2 * Sn + 1), Ie: new nt(We + 1), N: 0, U: 0, Me: at, A: 0, ze: 0, Ce: 0, Ze: 8, We: 32768, qe: 0, Oe: 0, Se: 0, H: new Ht(_e).fill(0).map(() => wt()), J: new Ht(2 * Le + 1).fill(0).map(() => wt()), De: new Ht(2 * ce + 1).fill(0).map(() => wt()), je: vn(), Ae: vn(), Qe: vn() };
}
function Ds(t) {
  let e = [];
  for (let n = 0; n < t.length; n += 2) {
    let r = t[n], i = t[n + 1], o = wt();
    o.Ne = r, o.Re = i, e.push(o);
  }
  return e;
}
function wt() {
  return { R: 0, Ne: 0, He: 0, Re: 0 };
}
function vn() {
  return new sn([], Ul(null, at, 0, 0, 0));
}
function Ul(t, e, n, r, i) {
  return new an(t, e, n, r, i);
}
function Bl() {
  let t = new Ht(288).fill(0);
  for (let e = 0; e <= 143; e++) t[e] = 8;
  for (let e = 144; e <= 255; e++) t[e] = 9;
  for (let e = 256; e <= 279; e++) t[e] = 7;
  for (let e = 280; e <= 287; e++) t[e] = 8;
  return t;
}
function Os(t) {
  let { code: e, length: n } = Yl(t), r = new nt(2 * t.length), i = 0;
  for (let o = 0; o < t.length; o++) {
    let s = n[o] || 0, a = e[o] || 0;
    r[i++] = s ? Ss(a, s) : 0, r[i++] = s;
  }
  return new nt(r);
}
function Gl(t, e, n) {
  let r = 0;
  for (let s = 0; s < t.length; s++) {
    let a = e[s] ? 1 << e[s] : 1, c = t[s] + a - 1;
    c > r && (r = c);
  }
  r < n && (r = n);
  let i = new tt(r + 1);
  for (let s = 0; s <= r; s++) for (let a = 0; a < t.length; a++) {
    let c = e[a] ? 1 << e[a] : 1, _ = t[a];
    if (s >= _ && s <= _ + c - 1) {
      i[s] = a;
      break;
    }
  }
  let o = 0;
  for (let s = 0; s < t.length - 1; s++) {
    let a = e[s] ? 1 << e[s] : 1, c = t[s] + a - 1;
    c > o && (o = c);
  }
  return i[o] = t.length - 1, i;
}
function vl(t, e) {
  let n = 0;
  for (let i = 0; i < t.length; i++) {
    let o = e[i] ? 1 << e[i] : 1, s = t[i] + o - 1;
    s > n && (n = s);
  }
  let r = new tt(n + 1);
  for (let i = 0; i <= n; i++) for (let o = 0; o < t.length; o++) {
    let s = e[o] ? 1 << e[o] : 1, a = t[o];
    if (i >= a && i <= a + s - 1) {
      r[i] = o;
      break;
    }
  }
  return r;
}
function Hl(t) {
  let e = new tt(512), n = t.length - 1;
  for (let r = 0; r < 256; r++) e[r] = r <= n ? t[r] : t[n];
  for (let r = 256; r <= n; r++) {
    let i = r >> 7;
    e[256 + (i > 255 ? 255 : i)] = t[r];
  }
  for (let r = 257; r < 512; r++) e[r] == 0 && (e[r] = e[r - 1]);
  return e;
}
function Yl(t) {
  let e = Ie.max(...t), n = new Ht(e + 1).fill(0);
  for (let s of t) s > 0 && n[s]++;
  let r = new Ht(t.length).fill(0), i = new Ht(e + 1).fill(0), o = 0;
  for (let s = 1; s <= e; s++) o = o + n[s - 1] << 1, i[s] = o;
  for (let s = 0; s < t.length; s++) {
    let a = t[s];
    a != 0 && (r[s] = i[a]++);
  }
  return { code: r, length: t };
}
var or = 8, W = 3, Ut = 258, Re = Ut + W + 1, kl = 4096, Hn = 16, Qe = Ut, Wl = 29, Ae = 256, Sn = Ae + 1 + Wl, Le = 30, ce = 19, _e = 2 * Sn + 1, We = 15, Xl = 9, zl = 255, Zl = 32, Kl = 4, Xe = 256, sr = 16, ar = 17, cr = 18, jl = 0, ms = 1, Vl = 2, pt = -1, ql = ["need dictionary", "stream end", "", "file error", "stream error", "data error", "insufficient memory", "buffer error", ""], pr = he(ze), wr = he(wn), cn = new nt(19);
cn[16] = 2, cn[17] = 3, cn[18] = 7;
var Jl = Os(Bl()), $l = Os(new Ht(30).fill(5)), Nn = Ds(Jl), ps = Ds($l), ws = Gl(Or, pr, Ut), Ci = Hl(vl(Dr, wr));
function ye(t, e, n) {
  if (e === void 0 || n === void 0) return 1;
  let r = 65535 & t, i = t >>> 16 & 65535, o = 0;
  for (; n > 0; ) {
    let s = n > 2e3 ? 2e3 : n;
    n -= s;
    do
      r = r + e[o++] | 0, i = i + r | 0;
    while (--s);
    r %= 65521, i %= 65521;
  }
  return (i << 16 | r) >>> 0;
}
var Me = [[], [], [], [], [], [], [], []];
for (let t = 0; t < 256; t++) {
  let e = t;
  for (let n = 0; n < 8; n++) e = 1 & e ? 3988292384 ^ e >>> 1 : e >>> 1;
  Me[0][t] = e;
}
for (let t = 0; t < 256; t++) for (let e = 1; e < 8; e++) {
  let n = Me[e - 1][t];
  Me[e][t] = n >>> 8 ^ Me[0][255 & n];
}
var [Fi, Ql, t_, e_, n_, r_, i_, o_] = Me;
function ft(t = 0, e, n) {
  if (!e) return 0;
  n === void 0 && (n = e.length);
  let r = 0 | ~t, i = 0;
  if ((n = Ie.min(n, e.length)) >= 8) {
    let o = new DataView(e.buffer, e.byteOffset, n), s = n - 8;
    for (; i <= s; i += 8) {
      let a = r ^ o.getInt32(i, !0), c = o.getInt32(i + 4, !0);
      r = o_[255 & a] ^ i_[a >>> 8 & 255] ^ r_[a >>> 16 & 255] ^ n_[a >>> 24 & 255] ^ e_[255 & c] ^ t_[c >>> 8 & 255] ^ Ql[c >>> 16 & 255] ^ Fi[c >>> 24 & 255];
    }
  }
  for (; i < n; i++) r = r >>> 8 ^ Fi[255 & (r ^ e[i])];
  return (4294967295 ^ r) >>> 0;
}
function Ls(t) {
  t.T == 16 ? (He(t, t.p), t.p = 0, t.T = 0) : t.T >= 8 && (G(t, t.p), t.p >>= 8, t.T -= 8);
}
function bs(t) {
  t.T > 8 ? He(t, t.p) : t.T > 0 && G(t, t.p), t.ze = 1 + (t.T - 1 & 7), t.p = 0, t.T = 0;
}
function s_(t, e, n) {
  let r, i, o = [], s = 0;
  for (r = 1; r <= We; r++) s = s + n[r - 1] << 1, o[r] = s;
  for (i = 0; i <= e; i++) {
    let a = t[i].Re;
    a != 0 && (t[i].Ne = Ss(o[a]++, a));
  }
}
function $(t, e, n) {
  t.T > Hn - n ? (t.p = 65535 & (t.p | e << t.T), He(t, t.p), t.p = e >> Hn - t.T & 65535, t.T += n - Hn) : (t.p = 65535 & (t.p | e << t.T), t.T += n);
}
function Ps(t) {
  for (let e = 0; e < t.H.length; e++) t.H[e].R = 0;
  for (let e = 0; e < t.J.length; e++) t.J[e].R = 0;
  for (let e = 0; e < t.De.length; e++) t.De[e].R = 0;
  t.H[Xe].R = 1, t.ie = t.fe = 0, t.N = t.le = 0;
}
function a_(t) {
  if (t.H && t.H.length >= _e) for (let e = 0; e < _e; e++) t.H[e] = wt();
  else {
    t.H = [];
    for (let e = 0; e < _e; e++) t.H.push(wt());
  }
  if (t.J && t.J.length >= 2 * Le + 1) for (let e = 0; e < 2 * Le + 1; e++) t.J[e] = wt();
  else {
    t.J = [];
    for (let e = 0; e < 2 * Le + 1; e++) t.J.push(wt());
  }
  if (t.De && t.De.length >= 2 * ce + 1) for (let e = 0; e < 2 * ce + 1; e++) t.De[e] = wt();
  else {
    t.De = [];
    for (let e = 0; e < 2 * ce + 1; e++) t.De.push(wt());
  }
  t.je = new sn(t.H, new an(Nn, pr, Ae + 1, Sn, We)), t.Ae = new sn(t.J, new an(ps, wr, 0, Le, We)), t.Qe = new sn(t.De, new an(null, cn, 0, ce, 7)), t.p = 0, t.T = 0, t.ze = 0, Ps(t);
}
var jt = 1;
function c_(t, e, n) {
  return n = t.Te[jt], t.Te[jt] = t.Te[t.Oe--], ur(t, e, jt), n;
}
function yi(t, e, n, r) {
  return t[e].R < t[n].R || t[e].R == t[n].R && r[e] <= r[n];
}
function ur(t, e, n) {
  let r = t.Te[n], i = n << 1;
  for (; i <= t.Oe && (i < t.Oe && yi(e, t.Te[i + 1], t.Te[i], t.ye) && i++, !yi(e, r, t.Te[i], t.ye)); ) t.Te[n] = t.Te[i], n = i, i <<= 1;
  t.Te[n] = r;
}
function u_(t, e) {
  let n, r, i, o, s, a, c = e.I, _ = e.C, A = e.M.Z, d = e.M.W, l = e.M.q, u = e.M.S, R = 0;
  for (o = 0; o <= We; o++) t.Ie[o] = 0;
  for (c[t.Te[t.Se]].Re = 0, n = t.Se + 1; n < _e; n++) r = t.Te[n], o = c[c[r].He].Re + 1, o > u && (o = u, R++), c[r].Re = o, !(r > _) && (t.Ie[o]++, s = 0, r >= l && (s = d[r - l]), a = c[r].R, t.ie += a * (o + s), A && (t.fe += a * (A[r].Re + s)));
  if (R != 0) {
    do {
      for (o = u - 1; t.Ie[o] == 0; ) o--;
      t.Ie[o]--, t.Ie[o + 1] += 2, t.Ie[u]--, R -= 2;
    } while (R > 0);
    for (o = u; o != 0; o--) for (r = t.Ie[o]; r != 0; ) i = t.Te[--n], !(i > _) && (c[i].Re != o && (t.ie += (o - c[i].Re) * c[i].R, c[i].Re = o), r--);
  }
}
function fr(t, e) {
  let n, r, i, o = e.I, s = e.M.Z, a = e.M.O, c = -1;
  for (t.Oe = 0, t.Se = _e, n = 0; n < a; n++) o[n].R != 0 ? (t.Te[++t.Oe] = c = n, t.ye[n] = 0) : o[n].Re = 0;
  for (; t.Oe < 2; ) i = t.Te[++t.Oe] = c < 2 ? ++c : 0, o[i].R = 1, t.ye[i] = 0, t.ie--, s && (t.fe -= s[i].Re);
  for (e.C = c, n = Ie.floor(t.Oe / 2); n >= 1; n--) ur(t, o, n);
  i = a;
  do
    n = c_(t, o, n), r = t.Te[jt], t.Te[--t.Se] = n, t.Te[--t.Se] = r, o[i].R = o[n].R + o[r].R, t.ye[i] = (t.ye[n] >= t.ye[r] ? t.ye[n] : t.ye[r]) + 1, o[n].He = o[r].He = i, t.Te[jt] = i++, ur(t, o, jt);
  while (t.Oe >= 2);
  t.Te[--t.Se] = t.Te[jt], u_(t, e), s_(o, e.C, t.Ie);
}
function Mi(t, e, n) {
  let r, i, o = -1, s = e[0].Re, a = 0, c = 7, _ = 4;
  for (s == 0 && (c = 138, _ = 3), e[n + 1].Re = 65535, r = 0; r <= n; r++) i = s, s = e[r + 1].Re, !(++a < c && i == s) && (a < _ ? t.De[i].R += a : i != 0 ? (i != o && t.De[i].R++, t.De[sr].R++) : a <= 10 ? t.De[ar].R++ : t.De[cr].R++, a = 0, o = i, s == 0 ? (c = 138, _ = 3) : i == s ? (c = 6, _ = 3) : (c = 7, _ = 4));
}
function xi(t, e, n) {
  let r, i = -1, o = e[0].Re, s = 0, a = 7, c = 4;
  o == 0 && (a = 138, c = 3);
  for (let _ = 0; _ <= n; _++) if (r = o, o = e[_ + 1].Re, !(++s < a && r == o)) {
    if (s < c) do
      $(t, t.De[r].Ne, t.De[r].Re);
    while (--s != 0);
    else r != 0 ? (r != i && ($(t, t.De[r].Ne, t.De[r].Re), s--), $(t, t.De[sr].Ne, t.De[sr].Re), $(t, s - 3, 2)) : s <= 10 ? ($(t, t.De[ar].Ne, t.De[ar].Re), $(t, s - 3, 3)) : ($(t, t.De[cr].Ne, t.De[cr].Re), $(t, s - 11, 7));
    s = 0, i = r, o == 0 ? (a = 138, c = 3) : r == o ? (a = 6, c = 3) : (a = 7, c = 4);
  }
}
function f_(t) {
  let e;
  for (Mi(t, t.H, t.je.C), Mi(t, t.J, t.Ae.C), fr(t, t.Qe), e = ce - 1; e >= 3 && t.De[hn[e]].Re == 0; e--) ;
  return t.ie += 3 * (e + 1) + 5 + 5 + 4, e;
}
function l_(t, e, n, r) {
  let i;
  for ($(t, e - 257, 5), $(t, n - 1, 5), $(t, r - 4, 4), i = 0; i < r; i++) $(t, t.De[hn[i]].Re, 3);
  xi(t, t.H, e - 1), xi(t, t.J, n - 1);
}
function gn(t, e, n, r, i = 0) {
  $(t, (jl << 1) + r, 3), bs(t), He(t, n), He(t, ~n), n && e && st(t.D, t.j, e, i, n), t.j += n;
}
function __(t) {
  Ls(t);
}
function E_(t) {
  $(t, ms << 1, 3), $(t, Nn[Xe].Ne, Nn[Xe].Re), Ls(t);
}
function Ui(t, e, n) {
  let r, i, o, s, a = 0;
  if (t.N != 0) do
    r = 255 & t.Me[a], r += (255 & t.Me[a + 1]) << 8, i = t.Me[a + 2], a += 3, r == 0 ? $(t, e[i].Ne, e[i].Re) : (o = ws[i], $(t, e[o + Ae + 1].Ne, e[o + Ae + 1].Re), s = pr[o], s != 0 && (i -= Or[o], $(t, i, s)), r--, o = Ns(r), $(t, n[o].Ne, n[o].Re), s = wr[o], s != 0 && (r -= Dr[o], $(t, r, s)));
  while (a < t.N);
  $(t, e[Xe].Ne, e[Xe].Re);
}
function T_(t) {
  let e, n = 4093624447;
  for (e = 0; e <= 31; e++, n >>= 1) if (1 & n && t.H[e].R != 0) return 0;
  if (t.H[9].R != 0 || t.H[10].R != 0 || t.H[13].R != 0) return 1;
  for (e = 32; e < Ae; e++) if (t.H[e].R != 0) return 1;
  return 0;
}
function R_(t, e, n, r, i = 0) {
  let o, s, a = 0;
  t.ke > 0 ? (t.o.t == 2 && (t.o.t = T_(t)), fr(t, t.je), fr(t, t.Ae), a = f_(t), o = t.ie + 3 + 7 >> 3, s = t.fe + 3 + 7 >> 3, (s <= o || t.ge == 4) && (o = s)) : o = s = n + 5, n + 4 <= o && e ? gn(t, e, n, r, i) : s == o ? ($(t, (ms << 1) + r, 3), Ui(t, Nn, ps)) : ($(t, (Vl << 1) + r, 3), l_(t, t.je.C + 1, t.Ae.C + 1, a + 1), Ui(t, t.H, t.J)), Ps(t), r && bs(t);
}
function A_() {
  let t = ds();
  return t._ = gs(t), t;
}
var be = [{ Je: xs, Ue: 0, Ee: 0, Ye: 0, Pe: 0 }, { Je: Yn, Ue: 4, Ee: 4, Ye: 8, Pe: 4 }, { Je: Yn, Ue: 4, Ee: 5, Ye: 16, Pe: 8 }, { Je: Yn, Ue: 4, Ee: 6, Ye: 32, Pe: 32 }, { Je: ie, Ue: 4, Ee: 4, Ye: 16, Pe: 16 }, { Je: ie, Ue: 8, Ee: 16, Ye: 32, Pe: 32 }, { Je: ie, Ue: 8, Ee: 16, Ye: 128, Pe: 128 }, { Je: ie, Ue: 8, Ee: 32, Ye: 128, Pe: 256 }, { Je: ie, Ue: 32, Ee: 128, Ye: 258, Pe: 1024 }, { Je: ie, Ue: 32, Ee: 258, Ye: 258, Pe: 4096 }];
function Bi(t) {
  return 2 * t - (t > 4 ? 9 : 0);
}
function Dn(t, e, n) {
  return ((e << t.X ^ n) & t.L) >>> 0;
}
function On(t, e) {
  t.be = Dn(t, t.be, t.u[e + (W - 1)]);
  let n = t.$[e & t.F] = t.K[t.be];
  return t.K[t.be] = e, n;
}
function Cs(t) {
  t.K[t.V - 1] = 0, ir(t.K, 0, (t.V - 1) * t.K.BYTES_PER_ELEMENT);
}
function d_(t) {
  let e, n, r = t.h;
  for (e = t.V; e > 0; ) e--, n = t.K[e], t.K[e] = n >= r ? n - r : 0;
  for (e = r; e > 0; ) e--, n = t.$[e], t.$[e] = n >= r ? n - r : 0;
}
function lr(t, e, n, r) {
  let i = t.avail_in;
  return i > r && (i = r), i == 0 ? 0 : (t.avail_in -= i, st(e, n, t.next_in, t.next_in_index, i), t._.P == 1 ? t.i = ye(t.i, new tt(e.buffer, e.byteOffset + n, i), i) : t._.P == 2 && (t.i = ft(t.i, new tt(e.buffer, e.byteOffset + n, i), i)), t.next_in_index += i, t.total_in += i, i);
}
function Ln(t) {
  let e, n, r = t.h;
  do {
    if (n = t.We - t.ce - t.ue, n == 0 && t.ue == 0 && t.ce == 0 ? n = r : n == -1 && n--, t.ue >= r + ke(t) && (st(t.u, 0, t.u, r, r - n), t.qe -= r, t.ue -= r, t.ae -= r, t._e > t.ue && (t._e = t.ue), d_(t), n += r), t.o.avail_in == 0) break;
    if (e = lr(t.o, t.u, t.ue + t.ce, n), t.ce += e, t.ce + t._e >= W) {
      let i = t.ue - t._e;
      for (t.be = t.u[i], t.be = Dn(t, t.be, t.u[i + 1]); t._e && (t.be = Dn(t, t.be, t.u[i + W - 1]), t.$[i & t.F] = t.K[t.be], t.K[t.be] = i, i++, t._e--, !(t.ce + t._e < W)); ) ;
    }
  } while (t.ce < Re && t.o.avail_in != 0);
  if (t.m < t.We) {
    let i, o = t.ue + t.ce;
    t.m < o ? (i = t.We - o, i > Qe && (i = Qe), ir(t.u, o, i), t.m = o + i) : t.m < o + Qe && (i = o + Qe - t.m, i > t.We - t.m && (i = t.We - t.m), ir(t.u, t.m, i), t.m += i);
  }
}
function I_(t, e, n = 8, r = 15, i = or, o = 0) {
  let s = 1;
  if (!t) return -2;
  if (t.msg = "", e == -1 && (e = 6), r < 0) {
    if (s = 0, r < -15) return -2;
    r = -r;
  } else r > 15 && (s = 2, r -= 16);
  if (i < 1 || i > Xl || n != 8 || r < 8 || r > 15 || e < 0 || e > 9 || o < 0 || o > 4 || r == 8 && s != 1) return -2;
  r == 8 && (r = 9);
  let a = gs(t);
  return a ? (t._ = a, a.o = t, a.Y = 42, a.P = s, a.B = void 0, a.k = r, a.h = 1 << a.k, a.F = a.h - 1, a.G = i + 7, a.V = 1 << a.G, a.L = a.V - 1, a.X = (a.G + W - 1) / W, a.u = new tt(2 * a.h), a.$ = new nt(a.h), a.K = new nt(a.V), a.m = 0, a.ee = 1 << i + 6, a.D = new tt(a.ee * Kl), a.ne = 4 * a.ee, a.u && a.$ && a.K && a.D ? (a.Me = a.D.subarray(a.ee), a.A = a.te + a.ee, a.U = 3 * (a.ee - 1), a.ke = e, a.ge = o, a.Ze = n, N_(t)) : (a.Y = 666, t.msg = hs(-4), Fs(t), -4)) : -4;
}
function Lr(t) {
  if (t == null) return !0;
  let e = t._;
  return !e || e.o != t || e.Y != 42 && e.Y != 57 && e.Y != 69 && e.Y != 73 && e.Y != 91 && e.Y != 103 && e.Y != 113 && e.Y != 666;
}
function h_(t) {
  let e;
  return Lr(t) ? -2 : (t.total_in = t.total_out = 0, t.msg = "", t.t = 2, e = t._, e.j = 0, e.re = e.te, e.P < 0 && (e.P = -e.P), e.Y = e.P == 2 ? 57 : 42, t.i = e.P == 2 ? ft(0) : ye(0), e.oe = -2, a_(e), 0);
}
function S_(t) {
  t.We = 2 * t.h, Cs(t), t.xe = be[t.ke].Ee, t.me = be[t.ke].Ue, t.ve = be[t.ke].Ye, t.pe = be[t.ke].Pe, t.ue = 0, t.ae = 0, t.ce = 0, t._e = 0, t.se = t.he = W - 1, t.we = 0, t.be = 0;
}
function N_(t) {
  let e = h_(t);
  return e == 0 && S_(t._), e;
}
function we(t, e) {
  G(t, e >> 8), G(t, 255 & e);
}
function Tt(t) {
  let e, n = t._;
  __(n), e = n.j, e > t.avail_out && (e = t.avail_out), e != 0 && (st(t.next_out, t.next_out_index, n.D, n.re, e), t.next_out_index += e, n.re += e, t.total_out += e, t.avail_out -= e, n.j -= e, n.j == 0 && (n.re = n.te));
}
function ne(t, e) {
  let n = t._;
  n.B && n.B.Be && (t.i = ft(t.i, new tt(n.D.buffer, n.te + e, n.j - e), n.j - e));
}
function g_(t, e) {
  let n, r = t._;
  if (Lr(t) || e > 5 || e < 0 || !t.next_out || t.avail_in != 0 && !t.next_in || r.Y == 666 && e != 4) return pe(t, -2);
  if (t.avail_out == 0) return pe(t, -5);
  if (n = r.oe, r.oe = e, r.j != 0) {
    if (Tt(t), t.avail_out == 0) return r.oe = pt, 0;
  } else if (t.avail_in == 0 && Bi(e) <= Bi(n) && e != 4) return pe(t, -5);
  if (r.Y == 666 && t.avail_in != 0) return pe(t, -5);
  if (r.Y == 42 && r.P == 0 && (r.Y = 113), r.Y == 42) {
    let i, o = 8 + (r.k - 8 << 4) << 8;
    if (i = r.ge >= 2 || r.ke < 2 ? 0 : r.ke < 6 ? 1 : r.ke == 6 ? 2 : 3, o |= i << 6, r.ue != 0 && (o |= Zl), o += 31 - o % 31, we(r, o), r.ue != 0 && (we(r, t.i >> 16), we(r, 65535 & t.i)), t.i = 1, r.Y = 113, Tt(t), r.j != 0) return r.oe = pt, 0;
  }
  if (r.Y == 57) {
    if (t.i = ft(0), G(r, 31), G(r, 139), G(r, 8), r.B) G(r, (r.B.Fe ? 1 : 0) + (r.B.Be ? 2 : 0) + (r.B.Ge == null ? 0 : 4) + (r.B.Ve == null ? 0 : 8) + (r.B.Le == null ? 0 : 16)), G(r, 255 & r.B.Xe), G(r, r.B.Xe >>> 8 & 255), G(r, r.B.Xe >>> 16 & 255), G(r, r.B.Xe >>> 24 & 255), G(r, r.ke == 9 ? 2 : r.ge >= 2 || r.ke < 2 ? 4 : 0), G(r, 255 & r.B.$e), r.B.Ge != null && (G(r, 255 & r.B.Ke), G(r, r.B.Ke >>> 8 & 255)), r.B.Be && (t.i = ft(t.i, r.D, r.j)), r.Ce = 0, r.Y = 69;
    else if (G(r, 0), G(r, 0), G(r, 0), G(r, 0), G(r, 0), G(r, r.ke == 9 ? 2 : r.ge >= 2 || r.ke < 2 ? 4 : 0), G(r, zl), r.Y = 113, Tt(t), r.j != 0) return r.oe = pt, 0;
  }
  if (r.Y == 69) {
    if (r.B && r.B.Ge != null) {
      let i = r.j, o = (65535 & r.B.Ke) - r.Ce;
      for (; r.j + o > r.ne; ) {
        let s = r.ne - r.j;
        if (st(r.D, r.j, r.B.Ge, r.Ce, s), r.j = r.ne, ne(t, i), r.Ce += s, Tt(t), r.j != 0) return r.oe = pt, 0;
        i = 0, o -= s;
      }
      st(r.D, r.j, r.B.Ge, r.Ce, o), r.j += o, ne(t, i), r.Ce = 0;
    }
    r.Y = 73;
  }
  if (r.Y == 73) {
    if (r.B && r.B.Ve && r.B.Ve.length) {
      let i, o = r.j;
      do {
        if (r.j == r.ne) {
          if (ne(t, o), Tt(t), r.j != 0) return r.oe = pt, 0;
          o = 0;
        }
        i = r.B.Ve[r.Ce++], G(r, i);
      } while (i != 0);
      ne(t, o), r.Ce = 0;
    }
    r.Y = 91;
  }
  if (r.Y == 91) {
    if (r.B && r.B.Le && r.B.Le.length) {
      let i, o = r.j;
      do {
        if (r.j == r.ne) {
          if (ne(t, o), Tt(t), r.j != 0) return r.oe = pt, 0;
          o = 0;
        }
        i = r.B.Le[r.Ce++], G(r, i);
      } while (i != 0);
      ne(t, o);
    }
    r.Y = 103;
  }
  if (r.Y == 103) {
    if (r.B && r.B.Be) {
      if (r.j + 2 > r.ne && (Tt(t), r.j != 0)) return r.oe = pt, 0;
      G(r, 255 & t.i), G(r, t.i >>> 8 & 255), t.i = ft(0);
    }
    if (r.Y = 113, Tt(t), r.j != 0) return r.oe = pt, 0;
  }
  if (t.avail_in != 0 || r.ce != 0 || e != 0 && r.Y != 666) {
    let i = r.ke == 0 ? xs(r, e) : r.ge == 2 ? O_(r, e) : r.ge == 3 ? D_(r, e) : be[r.ke].Je(r, e);
    if ((i == 2 || i == 3) && (r.Y = 666), i == 0 || i == 2) return t.avail_out == 0 && (r.oe = pt), 0;
    if (i == 1 && (e == 1 ? E_(r) : e != 5 && (gn(r, null, 0, 0), e == 3 && (Cs(r), r.ce == 0 && (r.ue = 0, r.ae = 0, r._e = 0))), Tt(t), t.avail_out == 0)) return r.oe = pt, 0;
  }
  return e != 4 ? 0 : r.P <= 0 ? 1 : (r.P == 2 ? (G(r, 255 & t.i), G(r, t.i >>> 8 & 255), G(r, t.i >>> 16 & 255), G(r, t.i >>> 24 & 255), G(r, 255 & t.total_in), G(r, t.total_in >>> 8 & 255), G(r, t.total_in >>> 16 & 255), G(r, t.total_in >>> 24 & 255)) : (we(r, t.i >>> 16 & 65535), we(r, 65535 & t.i)), Tt(t), r.P > 0 && (r.P = -r.P), r.j != 0 ? 0 : 1);
}
function Fs(t) {
  if (Lr(t)) return -2;
  let e = t._, n = e.Y;
  return e.u = at, e.$ = Gn, e.K = Gn, e.D = at, e.Me = at, e.Te = new $t(0), e.ye = at, e.Ie = Gn, e.H.length = 0, e.J.length = 0, e.De.length = 0, e.B = void 0, e.te = 0, e.re = 0, e.A = 0, n == 113 ? -3 : 0;
}
function ys(t, e) {
  let n, r, i = t.pe, o = t.ue, s = t.he, a = t.ve, c = t.ue > ke(t) ? t.ue - ke(t) : 0, _ = t.$, A = t.F, d = t.u, l = t.ce, u = Ut < l ? Ut : l, R = d[o], f = d[o + 1], I = d[o + s - 1], E = d[o + s];
  s >= t.me && (i >>= 2), a > l && (a = l);
  do {
    if (n = e, d[n + s] != E || d[n + s - 1] != I || d[n] != R || d[n + 1] != f) continue;
    let T = 2;
    for (; T < u && d[o + T] == d[n + T]; ) T++;
    if (r = T, r > s) {
      if (t.qe = e, s = r, r >= a) break;
      I = d[o + s - 1], E = d[o + s];
    }
  } while ((e = _[e & A]) > c && --i != 0);
  return s <= l ? s : l;
}
function Ms(t, e) {
  R_(t, t.u, t.ue - t.ae, e, t.ae), t.ae = t.ue, Tt(t.o);
}
function Nt(t, e) {
  return Ms(t, e ? 1 : 0), t.o.avail_out == 0 ? e ? 2 : 0 : null;
}
var Gi = 65535;
function re(t, e) {
  return t < e ? t : e;
}
function xs(t, e) {
  let n, r, i, o = re(t.ne - 5, t.h), s = 0, a = t.o.avail_in;
  do {
    if (n = Gi, i = t.T + 42 >> 3, t.o.avail_out < i || (i = t.o.avail_out - i, r = t.ue - t.ae, n > r + t.o.avail_in && (n = r + t.o.avail_in), n > i && (n = i), n < o && (n == 0 && e != 4 || e == 0 || n != r + t.o.avail_in))) break;
    s = e == 4 && n == r + t.o.avail_in ? 1 : 0, gn(t, null, 0, s), t.D[t.j - 4] = n, t.D[t.j - 3] = n >> 8, t.D[t.j - 2] = ~n, t.D[t.j - 1] = ~n >> 8, Tt(t.o), r && (r > n && (r = n), st(t.o.next_out, t.o.next_out_index, t.u, t.ae, r), t.o.next_out_index += r, t.o.avail_out -= r, t.o.total_out += r, t.ae += r, n -= r), n && (lr(t.o, t.o.next_out, t.o.next_out_index, n), t.o.next_out_index += n, t.o.avail_out -= n, t.o.total_out += n);
  } while (s == 0);
  if (a -= t.o.avail_in, a) {
    if (a >= t.h) {
      t.le = 2;
      let c = t.o.next_in_index - t.h;
      st(t.u, 0, t.o.next_in, c, t.h), t.ue = t.h, t._e = t.ue;
    } else t.We - t.ue <= a && (t.ue -= t.h, st(t.u, 0, t.u, t.h, t.ue), t.le < 2 && t.le++, t._e > t.ue && (t._e = t.ue)), st(t.u, t.ue, t.o.next_in, t.o.next_in_index - a, a), t.ue += a, t._e += re(a, t.h - t._e);
    t.ae = t.ue;
  }
  return t.m < t.ue && (t.m = t.ue), s ? (t.ze = 8, 3) : e != 0 && e != 4 && t.o.avail_in == 0 && t.ue == t.ae ? 1 : (i = t.We - t.ue, t.o.avail_in > i && t.ae >= t.h && (t.ae -= t.h, t.ue -= t.h, st(t.u, 0, t.u, t.h, t.ue), t.le < 2 && t.le++, i += t.h, t._e > t.ue && (t._e = t.ue)), i > t.o.avail_in && (i = t.o.avail_in), i && (lr(t.o, t.u, t.ue, i), t.ue += i, t._e += re(i, t.h - t._e)), t.m < t.ue && (t.m = t.ue), i = t.T + 42 >> 3, i = re(t.ne - i, Gi), o = re(i, t.h), r = t.ue - t.ae, (r >= o || (r || e == 4) && e != 0 && t.o.avail_in == 0 && r <= i) && (n = re(r, i), s = e == 4 && t.o.avail_in == 0 && n == r ? 1 : 0, gn(t, t.u, n, s, t.ae), t.ae += n, Tt(t.o)), s && (t.ze = 8), s ? 2 : 0);
}
function Yn(t, e) {
  let n, r = !1;
  for (; ; ) {
    if (t.ce < Re) {
      if (Ln(t), t.ce < Re && e == 0) return 0;
      if (t.ce == 0) break;
    }
    if (n = 0, t.ce >= W && (n = On(t, t.ue)), n != 0 && t.ue - n <= ke(t) && (t.se = ys(t, n)), t.se >= W) if (t.ue, t.qe, t.se, r = mr(t, t.ue - t.qe, t.se - W), t.ce -= t.se, t.se <= t.xe && t.ce >= W) {
      t.se--;
      do
        t.ue++, n = On(t, t.ue);
      while (--t.se != 0);
      t.ue++;
    } else t.ue += t.se, t.se = 0, t.be = t.u[t.ue], t.be = Dn(t, t.be, t.u[t.ue + 1]);
    else r = Ye(t, t.u[t.ue]), t.ce--, t.ue++;
    if (r) {
      let i = Nt(t, !1);
      if (i != null) return i;
    }
  }
  if (t._e = t.ue < W - 1 ? t.ue : W - 1, e == 4) {
    let i = Nt(t, !0);
    return i ?? 3;
  }
  if (t.N) {
    let i = Nt(t, !1);
    if (i != null) return i;
  }
  return 1;
}
function ie(t, e) {
  let n, r = !1;
  for (; ; ) {
    if (t.ce < Re) {
      if (Ln(t), t.ce < Re && e == 0) return 0;
      if (t.ce == 0) break;
    }
    if (n = 0, t.ce >= W && (n = On(t, t.ue)), t.he = t.se, t.de = t.qe, t.se = W - 1, n != 0 && t.he < t.xe && t.ue - n <= ke(t) && (t.se = ys(t, n), t.se <= 5 && (t.ge == 1 || t.se == W && t.ue - t.qe > kl) && (t.se = W - 1)), t.he >= W && t.se <= t.he) {
      let i = t.ue + t.ce - W;
      t.ue, t.de, t.he, r = mr(t, t.ue - 1 - t.de, t.he - W), t.ce -= t.he - 1, t.he -= 2;
      do
        ++t.ue <= i && (n = On(t, t.ue));
      while (--t.he != 0);
      if (t.we = 0, t.se = W - 1, t.ue++, r) {
        let o = Nt(t, !1);
        if (o != null) return o;
      }
    } else if (t.we) {
      if (r = Ye(t, t.u[t.ue - 1]), r && Ms(t, 0), t.ue++, t.ce--, t.o.avail_out == 0) return 0;
    } else t.we = 1, t.ue++, t.ce--;
  }
  if (t.we && (r = Ye(t, t.u[t.ue - 1]), t.we = 0), t._e = t.ue < W - 1 ? t.ue : W - 1, e == 4) {
    let i = Nt(t, !0);
    return i ?? 3;
  }
  if (t.N) {
    let i = Nt(t, !1);
    if (i != null) return i;
  }
  return 1;
}
function D_(t, e) {
  let n, r, i, o;
  for (; ; ) {
    if (t.ce <= Ut) {
      if (Ln(t), t.ce <= Ut && e == 0) return 0;
      if (t.ce == 0) break;
    }
    if (t.se = 0, t.ce >= W && t.ue > 0 && (i = t.ue - 1, r = t.u[i], r == ++i && r == ++i && r == ++i)) {
      o = t.ue + Ut;
      do
        ;
      while (r == ++i && r == ++i && r == ++i && r == ++i && r == ++i && r == ++i && r == ++i && r == ++i && i < o);
      t.se = Ut - (o - i), t.se > t.ce && (t.se = t.ce);
    }
    if (t.se >= W ? (t.ue, t.ue, t.se, n = mr(t, 1, t.se - W), t.ce -= t.se, t.ue += t.se, t.se = 0) : (n = Ye(t, t.u[t.ue]), t.ce--, t.ue++), n) {
      let s = Nt(t, !1);
      if (s != null) return s;
    }
  }
  if (t._e = 0, e == 4) {
    let s = Nt(t, !0);
    return s ?? 3;
  }
  if (t.N) {
    let s = Nt(t, !1);
    if (s != null) return s;
  }
  return 1;
}
function O_(t, e) {
  let n = !1;
  for (; ; ) {
    if (t.ce == 0 && (Ln(t), t.ce == 0)) {
      if (e == 0) return 0;
      break;
    }
    if (t.se = 0, n = Ye(t, t.u[t.ue]), t.ce--, t.ue++, n) {
      let r = Nt(t, !1);
      if (r != null) return r;
    }
  }
  if (t._e = 0, e == 4) {
    let r = Nt(t, !0);
    return r ?? 3;
  }
  if (t.N) {
    let r = Nt(t, !1);
    if (r != null) return r;
  }
  return 1;
}
var ue = 852, Us = 592, Bs = 594, Gs = Dr.map((t) => t + 1), vs = Or.subarray(0, -1).map((t) => t + 3), m_ = [16, 1, 73, 1, 200, 1], p_ = [144, 1, 72, 1, 78, 1], Hs = wn.map(Xs), Ys = wn.map(zs);
Hs.push(64, 2), Ys.push(142, 2);
var ks = ze.slice(0, -2).map(Xs), Ws = ze.slice(0, -2).map(zs);
ks.push(...m_), Ws.push(...p_);
var w_ = new nt([...vs, 258, 0, 0]), L_ = new nt([...vs, 3, 0, 0]), b_ = he(ks), P_ = he(Ws), C_ = new nt([...Gs, 0, 0]), F_ = new nt([...Gs, 32769, 49153]), y_ = he(Hs), M_ = he(Ys);
function Xs(t, e) {
  return e % 2 ? t : t + 16;
}
function zs(t, e) {
  return e % 2 ? t : t + 128;
}
function x_(t, e) {
  let n, r = t._, i = t.next_in_index, o = t.next_out_index, s = t.next_in, a = t.next_out, c = r.u, _ = r.p >>> 0, A = r.T >>> 0, d = r.et, l = r.tt, u = (1 << r.nt) - 1, R = (1 << r.rt) - 1, f = r.h >>> 0, I = r.m >>> 0, E = r.v >>> 0, T = r.it, h = o - (e - t.avail_out), S = o + (t.avail_out - 257), U = i + (t.avail_in - 5), P = 0, m = 0, g = 0, C = 0;
  t: do {
    for (; A < 15; ) {
      if (!(i < s.length)) break t;
      _ += s[i++] << A, A += 8;
    }
    n = d[_ & u];
    e: for (; ; ) {
      if (g = n >>> 16 & 255, _ >>>= g, A -= g, g = n >>> 24, g == 0) {
        a[o++] = 65535 & n;
        break;
      }
      if (16 & g) {
        if (P = 65535 & n, g &= 15, g) {
          for (; A < g; ) {
            if (!(i < s.length)) {
              r.ft = 16200;
              break t;
            }
            _ += s[i++] << A, A += 8;
          }
          P += _ & (1 << g) - 1, _ >>>= g, A -= g;
        }
        for (; A < 15; ) {
          if (!(i < s.length)) {
            r.ft = 16200;
            break t;
          }
          _ += s[i++] << A, A += 8;
        }
        n = l[_ & R];
        n: for (; ; ) {
          if (g = n >>> 16 & 255, _ >>>= g, A -= g, g = n >>> 24, 16 & g) {
            if (m = 65535 & n, g &= 15, g) {
              for (; A < g; ) {
                if (!(i < s.length)) {
                  r.ft = 16200;
                  break t;
                }
                _ += s[i++] << A, A += 8;
              }
              m += _ & (1 << g) - 1, _ >>>= g, A -= g;
            }
            let M = P, B = o - h;
            if (m > B) {
              let D = m - B;
              if (D > I && T) {
                t.msg = "invalid distance too far back", r.ft = 16209;
                break t;
              }
              if (E == 0) {
                if (C = f - D, !(D < M)) {
                  for (let F = 0; F < M; ++F) a[o++] = c[C++];
                  continue t;
                }
                for (let F = 0; F < D; ++F) a[o++] = c[C++];
                M -= D, C = o - m;
              } else if (E < D) {
                C = f + E - D;
                let F = D - E;
                if (!(F < M)) {
                  for (let Q = 0; Q < M; ++Q) a[o++] = c[C++];
                  continue t;
                }
                for (let Q = 0; Q < F; ++Q) a[o++] = c[C++];
                if (M -= F, C = 0, !(E < M)) {
                  for (let Q = 0; Q < M; ++Q) a[o++] = c[C++];
                  continue t;
                }
                for (let Q = 0; Q < E; ++Q) a[o++] = c[C++];
                M -= E, C = o - m;
              } else {
                if (C = E - D, !(D < M)) {
                  for (let F = 0; F < M; ++F) a[o++] = c[C++];
                  continue t;
                }
                for (let F = 0; F < D; ++F) a[o++] = c[C++];
                M -= D, C = o - m;
              }
              for (; M > 2; ) a[o++] = a[C++], a[o++] = a[C++], a[o++] = a[C++], M -= 3;
              M && (a[o++] = a[C++], M > 1 && (a[o++] = a[C++]));
            } else {
              for (C = o - m; M > 2; ) a[o++] = a[C++], a[o++] = a[C++], a[o++] = a[C++], M -= 3;
              M && (a[o++] = a[C++], M > 1 && (a[o++] = a[C++]));
            }
            break;
          }
          if (64 & g) {
            t.msg = "invalid distance code", r.ft = 16209;
            break t;
          }
          n = l[(65535 & n) + (_ & (1 << g) - 1)];
          continue n;
        }
        break;
      }
      if (64 & g) {
        if (32 & g) {
          r.ft = 16191;
          break t;
        }
        t.msg = "invalid literal/length code", r.ft = 16209;
        break t;
      }
      n = d[(65535 & n) + (_ & (1 << g) - 1)];
      continue e;
    }
  } while (i < U && o < S);
  let H = A >> 3;
  i -= H, A -= H << 3, _ &= (1 << A) - 1, t.next_in_index = i, t.next_out_index = o, t.avail_in = i < U ? U - i + 5 : 5 - (i - U), t.avail_out = o < S ? S - o + 257 : 257 - (o - S), r.p = _ >>> 0, r.T = A >>> 0;
}
var U_ = new $t(0);
function Zs(t, e) {
  let n = U_, r = e ? ue + Bs : ue + Us;
  return { ...Is(t, 0), o: t, ft: 16180, lt: !1, P: 0, _t: !1, ot: 0, ut: 0, ct: 0, st: 0, u: at, ht: 0, dt: 0, Ge: 0, et: n, tt: n, nt: 0, rt: 0, wt: 0, bt: 0, kt: 0, gt: 0, vt: n, xt: new nt(320), Tt: new nt(288), yt: new $t(r), It: 0, it: !0, Mt: 0, zt: 0, Ct: e };
}
function bn(t, e, n) {
  return t << 24 | e << 16 | n;
}
function kn(t = 0, e = 0, n = 0) {
  return bn(t, e, n);
}
function Wn(t = 1) {
  return bn(64, t, 0);
}
function B_(t = 0) {
  return bn(96, t, 0);
}
function vi(t) {
  return ((255 & t) << 24 | (t >> 8 & 255) << 16 | (t >> 16 & 255) << 8 | t >> 24 & 255) >>> 0;
}
var oe = 15, G_ = { Ct: !1, Zt: w_, Wt: b_, qt: C_, Ot: y_, St: 20, Dt: 257, jt: 0, At: Us, Qt: !1, Nt: !0 }, v_ = { Ct: !0, Zt: L_, Wt: P_, qt: F_, Ot: M_, St: 19, Dt: 256, jt: -1, At: Bs, Qt: !0, Nt: !1 };
function xe(t, e, n, r, i, o, s, a) {
  let c, _, A, d, l, u, R, f, I, E, T, h, S, U, P, m, g, C, H, M = new nt(oe + 1), B = new nt(oe + 1), D = a ? v_ : G_;
  for (c = 0; c <= oe; c++) M[c] = 0;
  for (_ = 0; _ < n; _++) M[e[_]]++;
  for (l = i.Rt, d = oe; d >= 1 && M[d] == 0; d--) ;
  if (l > d && (l = d), d == 0) return D.Nt ? (P = Wn(1), r.Rt[0] = P, r.Rt[1] = P, i.Rt = 1, 0) : -1;
  for (A = 1; A < d && M[A] == 0; A++) ;
  for (l < A && (l = A), f = 1, c = 1; c <= oe; c++) if (f <<= 1, f -= M[c], f < 0) return -1;
  if (f > 0 && (t == 0 || d != 1)) return -1;
  for (B[1] = 0, c = 1; c < oe; c++) B[c + 1] = B[c] + M[c];
  for (_ = 0; _ < n; _++) e[_] != 0 && (o[B[e[_]]++] = _);
  switch (t) {
    case 0:
      g = C = o, H = D.St;
      break;
    case 1:
      g = D.Zt, C = D.Wt, H = D.Dt;
      break;
    default:
      g = D.qt, C = D.Ot, H = D.jt;
  }
  if (E = 0, _ = 0, c = A, m = s.Rt, u = l, R = 0, S = -1, I = 1 << l, U = I - 1, t == 1 && (D.Qt ? I >= ue : I > ue) || t == 2 && (D.Qt ? I >= D.At : I > D.At)) return 1;
  for (; ; ) {
    P = H_(o, _, c, R, t, g, C, H, D.Ct), T = 1 << c - R, h = 1 << u, A = h;
    do {
      h -= T;
      let F = (E >> R) + h;
      r.Rt[m + F] = P;
    } while (h != 0);
    for (T = 1 << c - 1; E & T; ) T >>= 1;
    if (T != 0 ? (E &= T - 1, E += T) : E = 0, _++, --M[c] == 0) {
      if (c == d) break;
      c = e[o[_]];
    }
    if (c > l && (E & U) != S) {
      for (R == 0 && (R = l), m += 1 << u, u = c - R, f = 1 << u; u + R < d && (f -= M[u + R], !(f <= 0)); ) u++, f <<= 1;
      if (I += 1 << u, t == 1 && (D.Qt ? I >= ue : I > ue) || t == 2 && (D.Qt ? I >= D.At : I > D.At)) return 1;
      S = E & U, r.Rt[s.Rt + S] = bn(u, l, m - s.Rt);
    }
  }
  if (E != 0) for (P = Wn(c - R); E != 0; ) {
    for (R != 0 && (E & U) != S && (R = 0, c = l, m = s.Rt, u = l, P = Wn(c)), r.Rt[m + (E >> R)] = P, T = 1 << c - 1; E & T; ) T >>= 1;
    T != 0 ? (E &= T - 1, E += T) : E = 0;
  }
  return s.Rt += I, i.Rt = l, 0;
}
function H_(t, e, n, r, i, o, s, a, c) {
  let _;
  if (c ? t[e] < a : t[e] + 1 < a) _ = kn(0, n - r, t[e]);
  else if (c ? t[e] > a : t[e] >= a) if (c && i == 1) {
    let A = t[e] - 257;
    _ = kn(s[A], n - r, o[A]);
  } else {
    let A = c ? t[e] : t[e] - a;
    _ = kn(s[A], n - r, o[A]);
  }
  else _ = B_(n - r);
  return _;
}
var mn = new $t(0), Y_ = { Ht: !0, Jt: new $t(544), Ut: mn, Et: mn }, k_ = { Ht: !0, Jt: new $t(544), Ut: mn, Et: mn };
function W_() {
  let t = ds();
  return t._ = Zs(t, !1), t;
}
function Ze(t) {
  let e;
  return !(t && (e = t._, !(!e || e.o != t || e.Ct && (e.ft < 16191 || e.ft > 16209) || !e.Ct && (e.ft < 16180 || e.ft > 16211))));
}
function X_(t) {
  let e;
  return Ze(t) ? -2 : (e = t._, t.total_in = t.total_out = e.st = 0, t.msg = "", e.P && (t.i = 1 & e.P), e.ft = e.Ct ? 16191 : 16180, e.lt = !1, e._t = !1, e.ot = -1, e.ut = e.Ct ? 65536 : 32768, delete e.B, e.p = 0, e.T = 0, e.et = e.yt, e.tt = e.yt, e.vt = e.yt, e.it = !0, e.Mt = -1, 0);
}
function z_(t) {
  let e;
  return Ze(t) ? -2 : (e = t._, e.h = 0, e.m = 0, e.v = 0, X_(t));
}
function Z_(t, e) {
  let n, r;
  if (Ze(t)) return -2;
  if (r = t._, e < 0) {
    if (e < -16) return -2;
    n = 0, r.Ct = e == -16, e = -e;
  } else n = 5 + (e >> 4), r.Ct = !1, e < 48 && (e &= 15);
  let i = r.Ct ? 16 : 15;
  return e && (e < 8 || e > i) ? -2 : (r.u.length > 0 && r.k != e && (r.u = at), r.P = n, r.k = e, z_(t));
}
function K_(t, e) {
  let n, r;
  if (!t) return -2;
  t.msg = "";
  let i = e == -16;
  return r = Zs(t, i), t._ = r, r.o = t, r.ft = i ? 16191 : 16180, n = Z_(t, e), n;
}
function j_(t) {
  let e = t.Ct ? k_ : Y_, n = { Rt: 0 };
  if (e.Ht) {
    let r, i, o;
    for (r = 0; r < 144; ) t.xt[r++] = 8;
    for (; r < 256; ) t.xt[r++] = 9;
    for (; r < 280; ) t.xt[r++] = 7;
    for (; r < 288; ) t.xt[r++] = 8;
    e.Jt.fill(0), o = e.Jt, e.Ut = o, i = 9;
    let s = { Rt: o }, a = { Rt: i }, c = { Rt: 0 };
    for (xe(1, t.xt, 288, s, a, t.Tt, c, t.Ct), o = s.Rt, i = a.Rt, t.It = c.Rt, r = 0; r < 32; ) t.xt[r++] = 5;
    i = 5;
    let _ = c.Rt, A = { Rt: o }, d = { Rt: i };
    n.Rt = _, xe(2, t.xt, 32, A, d, t.Tt, n, t.Ct), e.Et = o.slice(_), e.Ht = !1;
  }
  t.et = e.Ut, t.nt = 9, t.tt = e.Et, t.rt = 5, t.It = n.Rt;
}
function V_(t, e, n) {
  let r = t._;
  if (!(r.u && r.u.length != 0 || (r.u = new tt(1 << r.k), r.u))) return 1;
  if (r.h == 0 && (r.h = 1 << r.k, r.v = 0, r.m = 0), n >= r.h) st(r.u, 0, e, e.length - r.h, r.h), r.v = 0, r.m = r.h;
  else {
    let i = r.h - r.v;
    i > n && (i = n), st(r.u, r.v, e, e.length - n, i), (n -= i) ? (st(r.u, 0, e, e.length - n, n), r.v = n, r.m = r.h) : (r.v += i, r.v == r.h && (r.v = 0), r.m < r.h && (r.m += i));
  }
  return 0;
}
var Hi = class extends Zt {
  constructor() {
    super("Need more input");
  }
};
function q_(t, e) {
  let n, r, i, o, s, a, c, _, A, d, l, u, R, f, I, E, T, h = new tt(4);
  if (Ze(t) || !t.next_out || !t.next_in && t.avail_in != 0) return -2;
  a = 0, _ = 0, c = 0, A = 0, r = at, i = 0, o = at, s = 0, n = t._, n.ft == 16191 && (n.ft = 16192), g(), d = a, l = c, T = 0;
  try {
    for (; ; ) switch (n.ft) {
      case 16180:
        if (n.P == 0) {
          n.ft = 16192;
          break;
        }
        if (B(16), 2 & n.P && _ == 35615) {
          n.k == 0 && (n.k = 15), n.ct = ft(0), n.ct = P(n.ct, _), H(), n.ft = 16181;
          break;
        }
        if (n.B && (n.B.Yt = -1), !(1 & n.P) || ((D(8) << 8) + (_ >> 8)) % 31) {
          t.msg = "incorrect header check", n.ft = 16209;
          break;
        }
        if (D(4) != 8) {
          t.msg = "unknown compression method", n.ft = 16209;
          break;
        }
        if (F(4), E = D(4) + 8, n.k == 0 && (n.k = E), E > 15 || E > n.k) {
          t.msg = "invalid window size", n.ft = 16209;
          break;
        }
        n.ut = 1 << E, n.ot = 0, t.i = n.ct = ye(0), n.ft = 512 & _ ? 16189 : 16191, H();
        break;
      case 16181:
        if (B(16), n.ot = _, (255 & n.ot) != 8) {
          t.msg = "unknown compression method", n.ft = 16209;
          break;
        }
        if (57344 & n.ot) {
          t.msg = "unknown header flags set", n.ft = 16209;
          break;
        }
        n.B && (n.B.Fe = _ >> 8 & 1), 512 & n.ot && 4 & n.P && (n.ct = P(n.ct, _)), H(), n.ft = 16182;
      case 16182:
        B(32), n.B && (n.B.Xe = _), 512 & n.ot && 4 & n.P && (n.ct = m(n.ct, _)), H(), n.ft = 16183;
      case 16183:
        B(16), n.B && (n.B.Pt = 255 & _, n.B.$e = _ >> 8), 512 & n.ot && 4 & n.P && (n.ct = P(n.ct, _)), H(), n.ft = 16184;
      case 16184:
        1024 & n.ot ? (B(16), n.ht = _, n.B && (n.B.Ke = _), 512 & n.ot && 4 & n.P && (n.ct = P(n.ct, _)), H()) : n.B && (n.B.Ge = at), n.ft = 16185;
      case 16185:
        if (1024 & n.ot && (u = n.ht, u > a && (u = a), u && (n.B && n.B.Ge && n.B.Bt && (E = n.B.Ke - n.ht) < n.B.Bt && st(n.B.Ge, E, r, i, u), 512 & n.ot && 4 & n.P && (n.ct = ft(n.ct, r.subarray(i, i + u), u)), a -= u, i += u, n.ht -= u), n.ht)) return S();
        n.ht = 0, n.ft = 16186;
      case 16186:
        if (2048 & n.ot) {
          if (a == 0) return S();
          u = 0;
          do
            E = r[i + u++], n.B && n.B.Ft && n.ht < n.B.Ft && (n.B.Ve[n.ht++] = E);
          while (E && u < a);
          if (512 & n.ot && 4 & n.P && (n.ct = ft(n.ct, r.subarray(i, i + u), u)), a -= u, i += u, E) return S();
        } else n.B && (n.B.Ve = at);
        n.ht = 0, n.ft = 16187;
      case 16187:
        if (4096 & n.ot) {
          if (a == 0) return S();
          u = 0;
          do
            E = r[i + u++], n.B && n.B.Gt && n.ht < n.B.Gt && (n.B.Le[n.ht++] = E);
          while (E && u < a);
          if (512 & n.ot && 4 & n.P && (n.ct = ft(n.ct, r.subarray(i, i + u), u)), a -= u, i += u, E) return S();
        } else n.B && (n.B.Le = at);
        n.ft = 16188;
      case 16188:
        if (512 & n.ot) {
          if (B(16), 4 & n.P && _ != (65535 & n.ct)) {
            t.msg = "header crc mismatch", n.ft = 16209;
            break;
          }
          H();
        }
        n.B && (n.B.Be = n.ot >> 9 & 1, n.B.Yt = 1), t.i = n.ct = ft(0), n.ft = 16191;
        break;
      case 16189:
        B(32), t.i = n.ct = vi(_), H(), n.ft = 16190;
      case 16190:
        if (!n._t) return C(), 2;
        t.i = n.ct = ye(0), n.ft = 16191;
      case 16191:
        if (e == 5 || e == 6) return S();
      case 16192:
        if (n.lt) {
          Q(), n.ft = 16206;
          break;
        }
        switch (B(3), n.lt = !!D(1), F(1), D(2)) {
          case 0:
            n.ft = 16193;
            break;
          case 1:
            if (j_(n), n.ft = 16199, e == 6) return F(2), S();
            break;
          case 2:
            n.ft = 16196;
            break;
          case 3:
            t.msg = "invalid block type", n.ft = 16209;
        }
        F(2);
        break;
      case 16193:
        if (Q(), B(32), (65535 & _) != (_ >>> 16 ^ 65535)) {
          t.msg = "invalid stored block lengths", n.ft = 16209;
          break;
        }
        if (n.ht = 65535 & _, H(), n.ft = 16194, e == 6) return S();
      case 16194:
        n.ft = 16195;
      case 16195:
        if (u = n.ht, u) {
          if (u > a && (u = a), u > c && (u = c), u == 0) return S();
          st(o, s, r, i, u), a -= u, i += u, c -= u, s += u, n.ht -= u;
          break;
        }
        n.ft = 16191;
        break;
      case 16196:
        if (B(14), n.bt = D(5) + 257, F(5), n.kt = D(5) + 1, F(5), n.wt = D(4) + 4, F(4), n.bt > 286 || !n.Ct && n.kt > 30) {
          t.msg = n.Ct ? "too many length" : "too many length or distance symbols", n.ft = 16209;
          break;
        }
        n.gt = 0, n.ft = 16197;
      case 16197:
        for (; n.gt < n.wt; ) B(3), n.xt[hn[n.gt++]] = D(3), F(3);
        for (; n.gt < 19; ) n.xt[hn[n.gt++]] = 0;
        n.vt = n.yt, n.et = n.tt = n.vt, n.nt = 7;
        let Y = { Rt: n.vt }, Z = { Rt: n.nt }, v = { Rt: 0 };
        if (T = xe(0, n.xt, 19, Y, Z, n.Tt, v, n.Ct), n.vt = Y.Rt, n.nt = Z.Rt, T) {
          t.msg = "invalid code lengths set", n.ft = 16209;
          break;
        }
        n.gt = 0, n.ft = 16198;
      case 16198:
        for (; n.gt < n.bt + n.kt; ) {
          for (; f = n.et[D(n.nt)], !((f >>> 16 & 255) <= A); ) M();
          if ((65535 & f) < 16) F(f >>> 16 & 255), n.xt[n.gt++] = 65535 & f;
          else {
            if ((65535 & f) == 16) {
              if (B(2 + (f >>> 16 & 255)), F(f >>> 16 & 255), n.gt == 0) {
                t.msg = "invalid bit length repeat", n.ft = 16209;
                break;
              }
              E = n.xt[n.gt - 1], u = 3 + D(2), F(2);
            } else (65535 & f) == 17 ? (B(3 + (f >>> 16 & 255)), F(f >>> 16 & 255), E = 0, u = 3 + D(3), F(3)) : (B(7 + (f >>> 16 & 255)), F(f >>> 16 & 255), E = 0, u = 11 + D(7), F(7));
            if (n.gt + u > n.bt + n.kt) {
              t.msg = "invalid bit length repeat", n.ft = 16209;
              break;
            }
            for (; u--; ) n.xt[n.gt++] = E;
          }
        }
        if (n.ft == 16209) break;
        if (n.xt[256] == 0) {
          t.msg = "invalid code -- missing end-of-block", n.ft = 16209;
          break;
        }
        n.vt = n.yt, n.nt = 9;
        let X = { Rt: n.vt }, K = { Rt: n.nt }, bt = { Rt: 0 };
        T = xe(1, n.xt, n.bt, X, K, n.Tt, bt, n.Ct), n.vt = X.Rt, n.nt = K.Rt;
        let Pt = bt.Rt;
        if (n.et = n.vt.slice(0, Pt), T) {
          t.msg = "invalid literal/lengths set", n.ft = 16209;
          break;
        }
        n.rt = 6;
        let dt = n.xt.subarray(n.bt, n.bt + n.kt), Ct = { Rt: n.vt }, Ft = { Rt: n.rt }, kt = { Rt: Pt };
        if (T = xe(2, dt, n.kt, Ct, Ft, n.Tt, kt, n.Ct), n.vt = Ct.Rt, n.rt = Ft.Rt, n.tt = n.vt.slice(Pt), T) {
          t.msg = "invalid distances set", n.ft = 16209;
          break;
        }
        if (n.ft = 16199, e == 6) return S();
      case 16199:
        n.ft = 16200;
      case 16200:
        if (!n.Ct && a >= 6 && c >= 258) {
          C(), x_(t, l), g(), n.ft == 16191 && (n.Mt = -1);
          break;
        }
        for (n.Mt = 0; f = n.et[D(n.nt)], !((f >>> 16 & 255) <= A); ) M();
        if (f >>> 24 && !(f >>> 24 & 240)) {
          for (I = f; f = n.et[(65535 & I) + (D((I >>> 16 & 255) + (I >>> 24)) >> (I >>> 16 & 255))], !((I >>> 16 & 255) + (f >>> 16 & 255) <= A); ) M();
          F(I >>> 16 & 255), n.Mt += I >>> 16 & 255;
        }
        if (F(f >>> 16 & 255), n.Mt += f >>> 16 & 255, n.ht = 65535 & f, !(f >>> 24)) {
          n.ft = 16205;
          break;
        }
        if (f >>> 24 & 32) {
          n.Mt = -1, n.ft = 16191;
          break;
        }
        if (f >>> 24 & 64) {
          t.msg = "invalid literal/length code", n.ft = 16209;
          break;
        }
        n.Ge = f >>> 24 & (n.Ct ? 31 : 15), n.ft = 16201;
      case 16201:
        n.Ge && (B(n.Ge), n.ht += D(n.Ge), F(n.Ge), n.Mt += n.Ge), n.zt = n.ht, n.ft = 16202;
      case 16202:
        for (; f = n.tt[D(n.rt)], !((f >>> 16 & 255) <= A); ) M();
        if (!(f >>> 24 & 240)) {
          for (I = f; f = n.tt[(65535 & I) + (D((I >>> 16 & 255) + (I >>> 24)) >> (I >>> 16 & 255))], !((I >>> 16 & 255) + (f >>> 16 & 255) <= A); ) M();
          F(I >>> 16 & 255), n.Mt += I >>> 16 & 255;
        }
        if (F(f >>> 16 & 255), n.Mt += f >>> 16 & 255, f >>> 24 & 64) {
          t.msg = "invalid distance code", n.ft = 16209;
          break;
        }
        n.dt = 65535 & f, n.Ge = f >>> 24 & 15, n.ft = 16203;
      case 16203:
        n.Ge && (B(n.Ge), n.dt += D(n.Ge), F(n.Ge), n.Mt += n.Ge), n.ft = 16204;
      case 16204:
        if (c == 0) return S();
        if (u = l - c, n.dt > u) {
          if (u = n.dt - u, u > n.m && n.it) {
            t.msg = "invalid distance too far back", n.ft = 16209;
            break;
          }
          u > n.v ? (u -= n.v, R = n.h - u) : R = n.v - u, u > n.ht && (u = n.ht), u > c && (u = c);
          for (let lt = 0; lt < u; ++lt) o[s] = 255 & n.u[R], ++s, ++R;
        } else {
          R = s - n.dt, u = n.ht, u > c && (u = c);
          for (let lt = 0; lt < u; ++lt) o[s] = o[R], ++s, ++R;
        }
        u > c && (u = c), c -= u, n.ht -= u, n.ht == 0 && (n.ft = 16200);
        break;
      case 16205:
        if (c == 0) return S();
        o[s++] = n.ht, c--, n.ft = 16200;
        break;
      case 16206:
        if (n.P) {
          if (B(32), l -= c, t.total_out += l, n.st += l, 4 & n.P && l) {
            let lt = o.subarray(s - l, s);
            t.i = n.ct = U(n.ct, lt, l);
          }
          if (l = c, 4 & n.P && (n.ot ? _ : vi(_) >>> 0) != n.ct) {
            t.msg = "incorrect data check", n.ft = 16209;
            break;
          }
          H();
        }
        n.ft = 16207;
      case 16207:
        if (n.P && n.ot) {
          if (B(32), 4 & n.P && _ != (4294967295 & n.st)) {
            t.msg = "incorrect length check", n.ft = 16209;
            break;
          }
          H();
        }
        n.ft = 16208;
      case 16208:
        return T = 1, S();
      case 16209:
        return T = -3, S();
      case 16210:
        return -4;
      default:
        return -2;
    }
  } catch (Y) {
    if (Y instanceof Hi) return S();
    throw Y;
  }
  function S() {
    if (C(), n.h || l != t.avail_out && n.ft < 16209 && ((n.Ct ? n.ft < 16208 : n.ft < 16206) || e != 4)) {
      let Y = l - t.avail_out;
      if (V_(t, t.next_out.subarray(t.next_out_index - Y, t.next_out_index), Y)) return n.ft = 16210, -4;
    }
    return d -= t.avail_in, l -= t.avail_out, t.total_in += d, t.total_out += l, n.st += l, 4 & n.P && l && (t.i = n.ct = U(n.ct, t.next_out.subarray(t.next_out_index - l, t.next_out_index), l)), t.t = n.T + (n.lt ? 64 : 0) + (n.ft == 16191 ? 128 : 0) + (n.ft == 16199 || n.ft == 16194 ? 256 : 0), (d == 0 && l == 0 && T == 0 || e == 4 && T == 0) && (T = -5), T;
  }
  function U(Y, Z, v) {
    return n.ot ? ft(Y, Z, v) : ye(Y, Z, v);
  }
  function P(Y, Z) {
    return h[0] = 255 & Z, h[1] = Z >>> 8 & 255, ft(Y, h, 2) >>> 0;
  }
  function m(Y, Z) {
    return h[0] = 255 & Z, h[1] = Z >>> 8 & 255, h[2] = Z >>> 16 & 255, h[3] = Z >>> 24 & 255, ft(Y, h, 4) >>> 0;
  }
  function g() {
    o = t.next_out, s = t.next_out_index, c = t.avail_out, r = t.next_in, i = t.next_in_index, a = t.avail_in, _ = n.p, A = n.T;
  }
  function C() {
    t.next_out = o, t.next_out_index = s, t.avail_out = c, t.next_in = r, t.next_in_index = i, t.avail_in = a, n.p = _, n.T = A;
  }
  function H() {
    _ = 0, A = 0;
  }
  function M() {
    if (a == 0) throw new Hi();
    a--, _ += (255 & r[i]) << A, i++, _ >>>= 0, A += 8;
  }
  function B(Y) {
    for (; A < Y; ) M();
  }
  function D(Y) {
    return _ & (1 << Y) - 1;
  }
  function F(Y) {
    _ >>>= Y, A -= Y;
  }
  function Q() {
    _ >>>= 7 & A, A -= 7 & A;
  }
}
function J_(t) {
  return Ze(t) ? -2 : 0;
}
var _r = 65536, $_ = 32768, Yi = "trailing data after the end of the stream", Q_ = class {
  constructor(t = 16, e = _r) {
    this.Vt = [], this.Lt = t;
    for (let n = 0; n < Ie.min(t, 4); n++) this.Vt.push(new tt(e));
  }
  acquire(t = _r) {
    for (let e = this.Vt.length - 1; e >= 0; e--) {
      let n = this.Vt[e];
      if (n.length >= t) return this.Vt.splice(e, 1), n;
    }
    return new tt(t);
  }
  release(t) {
    this.Vt.length < this.Lt && this.Vt.push(t);
  }
};
function Ks(t) {
  let e = new Q_(32, _r), n = null;
  function r() {
    let o = t.Xt(), s = t.$t(o);
    if (s != 0 && s != 0) throw new Zt("init failed: " + s);
    return { o };
  }
  function i(o) {
    try {
      e.release(o);
    } catch {
    }
  }
  return new As({ start() {
  }, transform(o, s) {
    n || (n = r());
    let a = n.o;
    if (n.Kt) {
      if (o.length) throw new Zt(Yi);
      return;
    }
    let c = 0;
    for (; c < o.length; ) {
      let _ = Ie.min(o.length - c, $_), A = o.subarray(c, c + _);
      for (a.next_in = A, a.next_in_index = 0, a.avail_in = A.length; a.avail_in > 0; ) {
        let d = e.acquire(), l = !1;
        try {
          a.next_out = d, a.next_out_index = 0, a.avail_out = d.length;
          let u = t.en(a, 0), R = d.length - a.avail_out;
          if (R > 0) {
            let f = !1, I = { tn: d.subarray(0, R), release: () => {
              f || (f = !0, e.release(d));
            } };
            l = !0, s.enqueue(I);
          }
          if (u == 1) {
            n.Kt = !0;
            break;
          }
          if (u != 0) throw new Zt("process error: " + u);
        } finally {
          l || i(d);
        }
      }
      if (n.Kt) {
        if (a.avail_in > 0 || c + _ < o.length) throw new Zt(Yi);
        break;
      }
      c += _;
    }
  }, flush(o) {
    if (n && n.Kt) return;
    n || (n = r());
    let s = n.o;
    for (; ; ) {
      let c = e.acquire(), _ = !1;
      try {
        s.next_out = c, s.next_out_index = 0, s.avail_out = c.length;
        let A = t.en(s, 4), d = c.length - s.avail_out;
        if (d > 0) {
          let l = !1, u = { tn: c.subarray(0, d), release: () => {
            l || (l = !0, e.release(c));
          } };
          _ = !0, o.enqueue(u);
        }
        if (A == 1) break;
        if (A != 0) throw new Zt("finalization error: " + A);
      } finally {
        _ || i(c);
      }
    }
    let a = t.nn(s);
    if (a != 0 && a != 0) throw new Zt("end failed: " + a);
  } });
}
function js() {
  return new As({ start() {
  }, transform(t, e) {
    try {
      e.enqueue(t.tn.slice(0));
    } finally {
      t.release();
    }
  }, flush() {
  } });
}
var t0 = /* @__PURE__ */ new Map([["deflate", 15], ["gzip", 31], ["deflate-raw", -15]]), e0 = /* @__PURE__ */ new Map([["deflate", 15], ["gzip", 31], ["deflate-raw", -15], ["deflate64-raw", -16]]);
function Vs(t, e) {
  let n = t.get(e);
  if (n === void 0) throw new TypeError(`Unsupported format: ${e}`);
  return n;
}
function n0(t = "deflate", e) {
  let n = Vs(t0, t), r = e && typeof e.level == "number" ? e.level : -1;
  return Ks({ Xt: () => A_(), $t: (i) => I_(i, r, 8, n, 8, 0), en: g_, nn: Fs });
}
function r0(t = "deflate") {
  let e = Vs(e0, t);
  return Ks({ Xt: () => W_(), $t: (n) => K_(n, e), en: q_, nn: J_ });
}
var i0 = class {
  constructor(t = "deflate", e) {
    let n = n0(t, e);
    this.writable = n.writable, this.readable = n.readable.pipeThrough(js());
  }
}, o0 = class {
  constructor(t = "deflate") {
    let e = r0(t);
    this.writable = e.writable, this.readable = e.readable.pipeThrough(js());
  }
};
io({
  workerURI: "./core/web-worker-native.js",
  wasmURI: null,
  CompressionStreamFallback: i0,
  DecompressionStreamFallback: o0
});
export {
  zo as BlobReader,
  Ha as ERR_ABORTED,
  xf as ERR_AMBIGUOUS_ARCHIVE,
  me as ERR_BAD_FORMAT,
  Ff as ERR_CENTRAL_DIRECTORY_NOT_FOUND,
  go as ERR_CODEC_OUT_OF_MEMORY,
  yf as ERR_ENCRYPTED,
  Uf as ERR_ENCRYPTED_CENTRAL_DIRECTORY,
  Mf as ERR_ENTRY_DATA_OUT_OF_BOUNDS,
  li as ERR_EOCDR_LOCATOR_ZIP64_NOT_FOUND,
  Cf as ERR_EOCDR_NOT_FOUND,
  pn as ERR_EXTRAFIELD_ZIP64_NOT_FOUND,
  gc as ERR_INVALID_AUTHENTICATION_CODE,
  Ka as ERR_INVALID_BASE_URI,
  zc as ERR_INVALID_CODEC_MODULE,
  qc as ERR_INVALID_COMPRESSED_DATA,
  Do as ERR_INVALID_CRC32,
  vf as ERR_INVALID_FILENAME_VALIDATION,
  Ua as ERR_INVALID_FUNCTION_OPTION,
  Hf as ERR_INVALID_MAX_APPENDED_DATA_SIZE,
  Za as ERR_INVALID_MAX_WORKERS,
  co as ERR_INVALID_PASSWORD,
  Ga as ERR_INVALID_PASSWORD_TYPE,
  va as ERR_INVALID_PASS_THROUGH_VALUE,
  Ba as ERR_INVALID_SIGNAL,
  Gf as ERR_INVALID_STRICTNESS,
  ln as ERR_INVALID_UNCOMPRESSED_SIZE,
  ja as ERR_INVALID_URI,
  Cu as ERR_ITERATOR_COMPLETED_TOO_SOON,
  oa as ERR_LOCAL_FILE_HEADER_NOT_FOUND,
  sa as ERR_OVERLAPPING_ENTRY,
  Ei as ERR_SPLIT_ZIP_FILE,
  Bf as ERR_UNSAFE_FILENAME,
  Zn as ERR_UNSUPPORTED_COMPRESSION,
  Dc as ERR_UNSUPPORTED_CRYPTO_API,
  _i as ERR_UNSUPPORTED_ENCRYPTION,
  Yf as ERR_UNSUPPORTED_UINT64,
  Bo as ERR_WORKER_STARTUP_TIMEOUT,
  Fu as ERR_WRITER_SIZE_NOT_WRITABLE,
  Nr as Reader,
  xu as SplitDataReader,
  Uu as SplitDataWriter,
  a0 as Uint8ArrayReader,
  Ri as WARNING_APPENDED_DATA,
  Xf as WARNING_COMPRESSED_PATCHED_DATA,
  qf as WARNING_DUPLICATE_FILENAME,
  os as WARNING_MALFORMED_EXTRA_FIELD,
  jf as WARNING_MISMATCHED_CENTRAL_DIRECTORY_OFFSET,
  Qf as WARNING_MISMATCHED_LOCAL_FILE_HEADER_BIT_FLAG,
  tl as WARNING_MISMATCHED_LOCAL_FILE_HEADER_COMPRESSION_METHOD,
  ss as WARNING_MISMATCHED_LOCAL_FILE_HEADER_CRC32_OR_SIZES,
  $f as WARNING_MISMATCHED_LOCAL_FILE_HEADER_FILENAME,
  $e as WARNING_MISMATCHED_ZIP64_END_OF_CENTRAL_DIRECTORY,
  Vf as WARNING_MISSING_ZIP64_EXTRA_FIELD,
  Jf as WARNING_MULTIPLE_END_OF_CENTRAL_DIRECTORY,
  Zf as WARNING_PREPENDED_CENTRAL_DIRECTORY,
  Ai as WARNING_PREPENDED_DATA,
  Kf as WARNING_TRAILING_CENTRAL_DIRECTORY_DATA,
  Wf as WARNING_UNKNOWN_VERSION,
  zf as WARNING_UNKNOWN_ZIP64_EXTENSIBLE_DATA,
  kf as WARNING_UNSORTED_CENTRAL_DIRECTORY,
  Ti as WARNING_WRAPPED_ENTRIES_COUNT,
  c0 as ZipReader
};
