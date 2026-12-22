import { b as Ve, g as Xe, c as Ze } from "./_commonjs-dynamic-modules-BxTKOJet.js";
function Ye(tr, N) {
  for (var W = 0; W < N.length; W++) {
    const J = N[W];
    if (typeof J != "string" && !Array.isArray(J)) {
      for (const R in J)
        if (R !== "default" && !(R in tr)) {
          const X = Object.getOwnPropertyDescriptor(J, R);
          X && Object.defineProperty(tr, R, X.get ? X : {
            enumerable: !0,
            get: () => J[R]
          });
        }
    }
  }
  return Object.freeze(Object.defineProperty(tr, Symbol.toStringTag, { value: "Module" }));
}
var se = { exports: {} };
const qe = {}, We = /* @__PURE__ */ Object.freeze(/* @__PURE__ */ Object.defineProperty({
  __proto__: null,
  default: qe
}, Symbol.toStringTag, { value: "Module" })), Ke = /* @__PURE__ */ Ve(We);
(function(tr) {
  var N = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/=";
  function W(o) {
    for (var c = "", F = 0, A = 0, y = 0, z = 0, M = 0, L = 0, D = 0, P = 0; P < o.length; )
      F = o.charCodeAt(P++), z = F >> 2, A = o.charCodeAt(P++), M = (F & 3) << 4 | A >> 4, y = o.charCodeAt(P++), L = (A & 15) << 2 | y >> 6, D = y & 63, isNaN(A) ? L = D = 64 : isNaN(y) && (D = 64), c += N.charAt(z) + N.charAt(M) + N.charAt(L) + N.charAt(D);
    return c;
  }
  function J(o) {
    var c = "", F = 0, A = 0, y = 0, z = 0, M = 0, L = 0, D = 0;
    o = o.replace(/[^\w\+\/\=]/g, "");
    for (var P = 0; P < o.length; )
      z = N.indexOf(o.charAt(P++)), M = N.indexOf(o.charAt(P++)), F = z << 2 | M >> 4, c += String.fromCharCode(F), L = N.indexOf(o.charAt(P++)), A = (M & 15) << 4 | L >> 2, L !== 64 && (c += String.fromCharCode(A)), D = N.indexOf(o.charAt(P++)), y = (L & 3) << 6 | D, D !== 64 && (c += String.fromCharCode(y));
    return c;
  }
  var R = function() {
    return typeof Buffer < "u" && typeof process < "u" && typeof process.versions < "u" && !!process.versions.node;
  }(), X = function() {
    if (typeof Buffer < "u") {
      var o = !Buffer.from;
      if (!o) try {
        Buffer.from("foo", "utf8");
      } catch {
        o = !0;
      }
      return o ? function(c, F) {
        return F ? new Buffer(c, F) : new Buffer(c);
      } : Buffer.from.bind(Buffer);
    }
    return function() {
    };
  }();
  function jr(o) {
    if (R) {
      if (Buffer.alloc) return Buffer.alloc(o);
      var c = new Buffer(o);
      return c.fill(0), c;
    }
    return typeof Uint8Array < "u" ? new Uint8Array(o) : new Array(o);
  }
  function Hr(o) {
    return R ? Buffer.allocUnsafe ? Buffer.allocUnsafe(o) : new Buffer(o) : typeof Uint8Array < "u" ? new Uint8Array(o) : new Array(o);
  }
  var K = function(c) {
    return R ? X(c, "binary") : c.split("").map(function(F) {
      return F.charCodeAt(0) & 255;
    });
  }, nr = /\u0000/g, ur = /[\u0001-\u0006]/g, or = function(o) {
    for (var c = [], F = 0; F < o[0].length; ++F)
      c.push.apply(c, o[0][F]);
    return c;
  }, le = or, yr = function(o, c, F) {
    for (var A = [], y = c; y < F; y += 2) A.push(String.fromCharCode(Gr(o, y)));
    return A.join("").replace(nr, "");
  }, ue = yr, cr = function(o, c, F) {
    for (var A = [], y = c; y < c + F; ++y) A.push(("0" + o[y].toString(16)).slice(-2));
    return A.join("");
  }, oe = cr, $r = function(o) {
    if (Array.isArray(o[0])) return [].concat.apply([], o);
    var c = 0, F = 0;
    for (F = 0; F < o.length; ++F) c += o[F].length;
    var A = new Uint8Array(c);
    for (F = 0, c = 0; F < o.length; c += o[F].length, ++F) A.set(o[F], c);
    return A;
  }, Q = $r;
  R && (yr = function(o, c, F) {
    return Buffer.isBuffer(o) ? o.toString("utf16le", c, F).replace(nr, "") : ue(o, c, F);
  }, cr = function(o, c, F) {
    return Buffer.isBuffer(o) ? o.toString("hex", c, c + F) : oe(o, c, F);
  }, or = function(o) {
    return o[0].length > 0 && Buffer.isBuffer(o[0][0]) ? Buffer.concat(o[0]) : le(o);
  }, K = function(o) {
    return X(o, "binary");
  }, Q = function(o) {
    return Buffer.isBuffer(o[0]) ? Buffer.concat(o) : $r(o);
  });
  var ce = function(o, c) {
    return o[c];
  }, Gr = function(o, c) {
    return o[c + 1] * 256 + o[c];
  }, ve = function(o, c) {
    var F = o[c + 1] * 256 + o[c];
    return F < 32768 ? F : (65535 - F + 1) * -1;
  }, Jr = function(o, c) {
    return o[c + 3] * (1 << 24) + (o[c + 2] << 16) + (o[c + 1] << 8) + o[c];
  }, b = function(o, c) {
    return (o[c + 3] << 24) + (o[c + 2] << 16) + (o[c + 1] << 8) + o[c];
  };
  function Vr(o, c) {
    var F, A, y = 0;
    switch (o) {
      case 1:
        F = ce(this, this.l);
        break;
      case 2:
        F = (c !== "i" ? Gr : ve)(this, this.l);
        break;
      case 4:
        F = b(this, this.l);
        break;
      case 16:
        y = 2, A = cr(this, this.l, o);
    }
    return this.l += o, y === 0 ? F : A;
  }
  var _e = function(o, c, F) {
    o[F] = c & 255, o[F + 1] = c >>> 8 & 255, o[F + 2] = c >>> 16 & 255, o[F + 3] = c >>> 24 & 255;
  }, we = function(o, c, F) {
    o[F] = c & 255, o[F + 1] = c >> 8 & 255, o[F + 2] = c >> 16 & 255, o[F + 3] = c >> 24 & 255;
  };
  function Fe(o, c, F) {
    var A = 0, y = 0;
    switch (F) {
      case "hex":
        for (; y < o; ++y)
          this[this.l++] = parseInt(c.slice(2 * y, 2 * y + 2), 16) || 0;
        return this;
      case "utf16le":
        var z = this.l + o;
        for (y = 0; y < Math.min(c.length, o); ++y) {
          var M = c.charCodeAt(y);
          this[this.l++] = M & 255, this[this.l++] = M >> 8;
        }
        for (; this.l < z; ) this[this.l++] = 0;
        return this;
    }
    switch (o) {
      case 1:
        A = 1, this[this.l] = c & 255;
        break;
      case 2:
        A = 2, this[this.l] = c & 255, c >>>= 8, this[this.l + 1] = c & 255;
        break;
      case 4:
        A = 4, _e(this, c, this.l);
        break;
      case -4:
        A = 4, we(this, c, this.l);
        break;
    }
    return this.l += A, this;
  }
  function Xr(o, c) {
    var F = cr(this, this.l, o.length >> 1);
    if (F !== o) throw new Error(c + "Expected " + o + " saw " + F);
    this.l += o.length >> 1;
  }
  function V(o, c) {
    o.l = c, o.read_shift = Vr, o.chk = Xr, o.write_shift = Fe;
  }
  function H(o) {
    var c = jr(o);
    return V(c, 0), c;
  }
  /*! crc32.js (C) 2014-present SheetJS -- http://sheetjs.com */
  var Zr = function() {
    var o = {};
    o.version = "1.2.1";
    function c() {
      for (var d = 0, U = new Array(256), p = 0; p != 256; ++p)
        d = p, d = d & 1 ? -306674912 ^ d >>> 1 : d >>> 1, d = d & 1 ? -306674912 ^ d >>> 1 : d >>> 1, d = d & 1 ? -306674912 ^ d >>> 1 : d >>> 1, d = d & 1 ? -306674912 ^ d >>> 1 : d >>> 1, d = d & 1 ? -306674912 ^ d >>> 1 : d >>> 1, d = d & 1 ? -306674912 ^ d >>> 1 : d >>> 1, d = d & 1 ? -306674912 ^ d >>> 1 : d >>> 1, d = d & 1 ? -306674912 ^ d >>> 1 : d >>> 1, U[p] = d;
      return typeof Int32Array < "u" ? new Int32Array(U) : U;
    }
    var F = c();
    function A(d) {
      var U = 0, p = 0, C = 0, I = typeof Int32Array < "u" ? new Int32Array(4096) : new Array(4096);
      for (C = 0; C != 256; ++C) I[C] = d[C];
      for (C = 0; C != 256; ++C)
        for (p = d[C], U = 256 + C; U < 4096; U += 256) p = I[U] = p >>> 8 ^ d[p & 255];
      var S = [];
      for (C = 1; C != 16; ++C) S[C - 1] = typeof Int32Array < "u" ? I.subarray(C * 256, C * 256 + 256) : I.slice(C * 256, C * 256 + 256);
      return S;
    }
    var y = A(F), z = y[0], M = y[1], L = y[2], D = y[3], P = y[4], Z = y[5], mr = y[6], Ar = y[7], Cr = y[8], Ir = y[9], Er = y[10], vr = y[11], Sr = y[12], kr = y[13], Rr = y[14];
    function _r(d, U) {
      for (var p = U ^ -1, C = 0, I = d.length; C < I; ) p = p >>> 8 ^ F[(p ^ d.charCodeAt(C++)) & 255];
      return ~p;
    }
    function Tr(d, U) {
      for (var p = U ^ -1, C = d.length - 15, I = 0; I < C; ) p = Rr[d[I++] ^ p & 255] ^ kr[d[I++] ^ p >> 8 & 255] ^ Sr[d[I++] ^ p >> 16 & 255] ^ vr[d[I++] ^ p >>> 24] ^ Er[d[I++]] ^ Ir[d[I++]] ^ Cr[d[I++]] ^ Ar[d[I++]] ^ mr[d[I++]] ^ Z[d[I++]] ^ P[d[I++]] ^ D[d[I++]] ^ L[d[I++]] ^ M[d[I++]] ^ z[d[I++]] ^ F[d[I++]];
      for (C += 15; I < C; ) p = p >>> 8 ^ F[(p ^ d[I++]) & 255];
      return ~p;
    }
    function Dr(d, U) {
      for (var p = U ^ -1, C = 0, I = d.length, S = 0, T = 0; C < I; )
        S = d.charCodeAt(C++), S < 128 ? p = p >>> 8 ^ F[(p ^ S) & 255] : S < 2048 ? (p = p >>> 8 ^ F[(p ^ (192 | S >> 6 & 31)) & 255], p = p >>> 8 ^ F[(p ^ (128 | S & 63)) & 255]) : S >= 55296 && S < 57344 ? (S = (S & 1023) + 64, T = d.charCodeAt(C++) & 1023, p = p >>> 8 ^ F[(p ^ (240 | S >> 8 & 7)) & 255], p = p >>> 8 ^ F[(p ^ (128 | S >> 2 & 63)) & 255], p = p >>> 8 ^ F[(p ^ (128 | T >> 6 & 15 | (S & 3) << 4)) & 255], p = p >>> 8 ^ F[(p ^ (128 | T & 63)) & 255]) : (p = p >>> 8 ^ F[(p ^ (224 | S >> 12 & 15)) & 255], p = p >>> 8 ^ F[(p ^ (128 | S >> 6 & 63)) & 255], p = p >>> 8 ^ F[(p ^ (128 | S & 63)) & 255]);
      return ~p;
    }
    return o.table = F, o.bstr = _r, o.buf = Tr, o.str = Dr, o;
  }(), rr = function() {
    var c = {};
    c.version = "1.2.2";
    function F(r, n) {
      for (var e = r.split("/"), t = n.split("/"), i = 0, a = 0, s = Math.min(e.length, t.length); i < s; ++i) {
        if (a = e[i].length - t[i].length) return a;
        if (e[i] != t[i]) return e[i] < t[i] ? -1 : 1;
      }
      return e.length - t.length;
    }
    function A(r) {
      if (r.charAt(r.length - 1) == "/") return r.slice(0, -1).indexOf("/") === -1 ? r : A(r.slice(0, -1));
      var n = r.lastIndexOf("/");
      return n === -1 ? r : r.slice(0, n + 1);
    }
    function y(r) {
      if (r.charAt(r.length - 1) == "/") return y(r.slice(0, -1));
      var n = r.lastIndexOf("/");
      return n === -1 ? r : r.slice(n + 1);
    }
    function z(r, n) {
      typeof n == "string" && (n = new Date(n));
      var e = n.getHours();
      e = e << 6 | n.getMinutes(), e = e << 5 | n.getSeconds() >>> 1, r.write_shift(2, e);
      var t = n.getFullYear() - 1980;
      t = t << 4 | n.getMonth() + 1, t = t << 5 | n.getDate(), r.write_shift(2, t);
    }
    function M(r) {
      var n = r.read_shift(2) & 65535, e = r.read_shift(2) & 65535, t = /* @__PURE__ */ new Date(), i = e & 31;
      e >>>= 5;
      var a = e & 15;
      e >>>= 4, t.setMilliseconds(0), t.setFullYear(e + 1980), t.setMonth(a - 1), t.setDate(i);
      var s = n & 31;
      n >>>= 5;
      var u = n & 63;
      return n >>>= 6, t.setHours(n), t.setMinutes(u), t.setSeconds(s << 1), t;
    }
    function L(r) {
      V(r, 0);
      for (var n = {}, e = 0; r.l <= r.length - 4; ) {
        var t = r.read_shift(2), i = r.read_shift(2), a = r.l + i, s = {};
        switch (t) {
          case 21589:
            e = r.read_shift(1), e & 1 && (s.mtime = r.read_shift(4)), i > 5 && (e & 2 && (s.atime = r.read_shift(4)), e & 4 && (s.ctime = r.read_shift(4))), s.mtime && (s.mt = new Date(s.mtime * 1e3));
            break;
        }
        r.l = a, n[t] = s;
      }
      return n;
    }
    var D;
    function P() {
      return D || (D = Ke);
    }
    function Z(r, n) {
      if (r[0] == 80 && r[1] == 75) return fe(r, n);
      if ((r[0] | 32) == 109 && (r[1] | 32) == 105) return ze(r, n);
      if (r.length < 512) throw new Error("CFB file size " + r.length + " < 512");
      var e = 3, t = 512, i = 0, a = 0, s = 0, u = 0, f = 0, l = [], h = r.slice(0, 512);
      V(h, 0);
      var v = mr(h);
      switch (e = v[0], e) {
        case 3:
          t = 512;
          break;
        case 4:
          t = 4096;
          break;
        case 0:
          if (v[1] == 0) return fe(r, n);
        default:
          throw new Error("Major Version: Expected 3 or 4 saw " + e);
      }
      t !== 512 && (h = r.slice(0, t), V(
        h,
        28
        /* blob.l */
      ));
      var w = r.slice(0, t);
      Ar(h, e);
      var g = h.read_shift(4, "i");
      if (e === 3 && g !== 0) throw new Error("# Directory Sectors: Expected 0 saw " + g);
      h.l += 4, s = h.read_shift(4, "i"), h.l += 4, h.chk("00100000", "Mini Stream Cutoff Size: "), u = h.read_shift(4, "i"), i = h.read_shift(4, "i"), f = h.read_shift(4, "i"), a = h.read_shift(4, "i");
      for (var _ = -1, x = 0; x < 109 && (_ = h.read_shift(4, "i"), !(_ < 0)); ++x)
        l[x] = _;
      var m = Cr(r, t);
      vr(f, a, m, t, l);
      var k = kr(m, s, l, t);
      k[s].name = "!Directory", i > 0 && u !== T && (k[u].name = "!MiniFAT"), k[l[0]].name = "!FAT", k.fat_addrs = l, k.ssz = t;
      var E = {}, O = [], sr = [], hr = [];
      Rr(s, k, m, O, i, E, sr, u), Ir(sr, hr, O), O.shift();
      var lr = {
        FileIndex: sr,
        FullPaths: hr
      };
      return n && n.raw && (lr.raw = { header: w, sectors: m }), lr;
    }
    function mr(r) {
      if (r[r.l] == 80 && r[r.l + 1] == 75) return [0, 0];
      r.chk(Yr, "Header Signature: "), r.l += 16;
      var n = r.read_shift(2, "u");
      return [r.read_shift(2, "u"), n];
    }
    function Ar(r, n) {
      var e = 9;
      switch (r.l += 2, e = r.read_shift(2)) {
        case 9:
          if (n != 3) throw new Error("Sector Shift: Expected 9 saw " + e);
          break;
        case 12:
          if (n != 4) throw new Error("Sector Shift: Expected 12 saw " + e);
          break;
        default:
          throw new Error("Sector Shift: Expected 9 or 12 saw " + e);
      }
      r.chk("0600", "Mini Sector Shift: "), r.chk("000000000000", "Reserved: ");
    }
    function Cr(r, n) {
      for (var e = Math.ceil(r.length / n) - 1, t = [], i = 1; i < e; ++i) t[i - 1] = r.slice(i * n, (i + 1) * n);
      return t[e - 1] = r.slice(e * n), t;
    }
    function Ir(r, n, e) {
      for (var t = 0, i = 0, a = 0, s = 0, u = 0, f = e.length, l = [], h = []; t < f; ++t)
        l[t] = h[t] = t, n[t] = e[t];
      for (; u < h.length; ++u)
        t = h[u], i = r[t].L, a = r[t].R, s = r[t].C, l[t] === t && (i !== -1 && l[i] !== i && (l[t] = l[i]), a !== -1 && l[a] !== a && (l[t] = l[a])), s !== -1 && (l[s] = t), i !== -1 && t != l[t] && (l[i] = l[t], h.lastIndexOf(i) < u && h.push(i)), a !== -1 && t != l[t] && (l[a] = l[t], h.lastIndexOf(a) < u && h.push(a));
      for (t = 1; t < f; ++t) l[t] === t && (a !== -1 && l[a] !== a ? l[t] = l[a] : i !== -1 && l[i] !== i && (l[t] = l[i]));
      for (t = 1; t < f; ++t)
        if (r[t].type !== 0) {
          if (u = t, u != l[u]) do
            u = l[u], n[t] = n[u] + "/" + n[t];
          while (u !== 0 && l[u] !== -1 && u != l[u]);
          l[t] = -1;
        }
      for (n[0] += "/", t = 1; t < f; ++t)
        r[t].type !== 2 && (n[t] += "/");
    }
    function Er(r, n, e) {
      for (var t = r.start, i = r.size, a = [], s = t; e && i > 0 && s >= 0; )
        a.push(n.slice(s * S, s * S + S)), i -= S, s = b(e, s * 4);
      return a.length === 0 ? H(0) : Q(a).slice(0, r.size);
    }
    function vr(r, n, e, t, i) {
      var a = T;
      if (r === T) {
        if (n !== 0) throw new Error("DIFAT chain shorter than expected");
      } else if (r !== -1) {
        var s = e[r], u = (t >>> 2) - 1;
        if (!s) return;
        for (var f = 0; f < u && (a = b(s, f * 4)) !== T; ++f)
          i.push(a);
        n >= 1 && vr(b(s, t - 4), n - 1, e, t, i);
      }
    }
    function Sr(r, n, e, t, i) {
      var a = [], s = [];
      i || (i = []);
      var u = t - 1, f = 0, l = 0;
      for (f = n; f >= 0; ) {
        i[f] = !0, a[a.length] = f, s.push(r[f]);
        var h = e[Math.floor(f * 4 / t)];
        if (l = f * 4 & u, t < 4 + l) throw new Error("FAT boundary crossed: " + f + " 4 " + t);
        if (!r[h]) break;
        f = b(r[h], l);
      }
      return { nodes: a, data: or([s]) };
    }
    function kr(r, n, e, t) {
      var i = r.length, a = [], s = [], u = [], f = [], l = t - 1, h = 0, v = 0, w = 0, g = 0;
      for (h = 0; h < i; ++h)
        if (u = [], w = h + n, w >= i && (w -= i), !s[w]) {
          f = [];
          var _ = [];
          for (v = w; v >= 0; ) {
            _[v] = !0, s[v] = !0, u[u.length] = v, f.push(r[v]);
            var x = e[Math.floor(v * 4 / t)];
            if (g = v * 4 & l, t < 4 + g) throw new Error("FAT boundary crossed: " + v + " 4 " + t);
            if (!r[x] || (v = b(r[x], g), _[v])) break;
          }
          a[w] = { nodes: u, data: or([f]) };
        }
      return a;
    }
    function Rr(r, n, e, t, i, a, s, u) {
      for (var f = 0, l = t.length ? 2 : 0, h = n[r].data, v = 0, w = 0, g; v < h.length; v += 128) {
        var _ = h.slice(v, v + 128);
        V(_, 64), w = _.read_shift(2), g = yr(_, 0, w - l), t.push(g);
        var x = {
          name: g,
          type: _.read_shift(1),
          color: _.read_shift(1),
          L: _.read_shift(4, "i"),
          R: _.read_shift(4, "i"),
          C: _.read_shift(4, "i"),
          clsid: _.read_shift(16),
          state: _.read_shift(4, "i"),
          start: 0,
          size: 0
        }, m = _.read_shift(2) + _.read_shift(2) + _.read_shift(2) + _.read_shift(2);
        m !== 0 && (x.ct = _r(_, _.l - 8));
        var k = _.read_shift(2) + _.read_shift(2) + _.read_shift(2) + _.read_shift(2);
        k !== 0 && (x.mt = _r(_, _.l - 8)), x.start = _.read_shift(4, "i"), x.size = _.read_shift(4, "i"), x.size < 0 && x.start < 0 && (x.size = x.type = 0, x.start = T, x.name = ""), x.type === 5 ? (f = x.start, i > 0 && f !== T && (n[f].name = "!StreamData")) : x.size >= 4096 ? (x.storage = "fat", n[x.start] === void 0 && (n[x.start] = Sr(e, x.start, n.fat_addrs, n.ssz)), n[x.start].name = x.name, x.content = n[x.start].data.slice(0, x.size)) : (x.storage = "minifat", x.size < 0 ? x.size = 0 : f !== T && x.start !== T && n[f] && (x.content = Er(x, n[f].data, (n[u] || {}).data))), x.content && V(x.content, 0), a[g] = x, s.push(x);
      }
    }
    function _r(r, n) {
      return new Date((Jr(r, n + 4) / 1e7 * Math.pow(2, 32) + Jr(r, n) / 1e7 - 11644473600) * 1e3);
    }
    function Tr(r, n) {
      return P(), Z(D.readFileSync(r), n);
    }
    function Dr(r, n) {
      var e = n && n.type;
      switch (e || R && Buffer.isBuffer(r) && (e = "buffer"), e || "base64") {
        case "file":
          return Tr(r, n);
        case "base64":
          return Z(K(J(r)), n);
        case "binary":
          return Z(K(r), n);
      }
      return Z(r, n);
    }
    function d(r, n) {
      var e = n || {}, t = e.root || "Root Entry";
      if (r.FullPaths || (r.FullPaths = []), r.FileIndex || (r.FileIndex = []), r.FullPaths.length !== r.FileIndex.length) throw new Error("inconsistent CFB structure");
      r.FullPaths.length === 0 && (r.FullPaths[0] = t + "/", r.FileIndex[0] = { name: t, type: 5 }), e.CLSID && (r.FileIndex[0].clsid = e.CLSID), U(r);
    }
    function U(r) {
      var n = "Sh33tJ5";
      if (!rr.find(r, "/" + n)) {
        var e = H(4);
        e[0] = 55, e[1] = e[3] = 50, e[2] = 54, r.FileIndex.push({ name: n, type: 2, content: e, size: 4, L: 69, R: 69, C: 69 }), r.FullPaths.push(r.FullPaths[0] + n), p(r);
      }
    }
    function p(r, n) {
      d(r);
      for (var e = !1, t = !1, i = r.FullPaths.length - 1; i >= 0; --i) {
        var a = r.FileIndex[i];
        switch (a.type) {
          case 0:
            t ? e = !0 : (r.FileIndex.pop(), r.FullPaths.pop());
            break;
          case 1:
          case 2:
          case 5:
            t = !0, isNaN(a.R * a.L * a.C) && (e = !0), a.R > -1 && a.L > -1 && a.R == a.L && (e = !0);
            break;
          default:
            e = !0;
            break;
        }
      }
      if (!(!e && !n)) {
        var s = new Date(1987, 1, 19), u = 0, f = Object.create ? /* @__PURE__ */ Object.create(null) : {}, l = [];
        for (i = 0; i < r.FullPaths.length; ++i)
          f[r.FullPaths[i]] = !0, r.FileIndex[i].type !== 0 && l.push([r.FullPaths[i], r.FileIndex[i]]);
        for (i = 0; i < l.length; ++i) {
          var h = A(l[i][0]);
          for (t = f[h]; !t; ) {
            for (; A(h) && !f[A(h)]; ) h = A(h);
            l.push([h, {
              name: y(h).replace("/", ""),
              type: 1,
              clsid: Pr,
              ct: s,
              mt: s,
              content: null
            }]), f[h] = !0, h = A(l[i][0]), t = f[h];
          }
        }
        for (l.sort(function(g, _) {
          return F(g[0], _[0]);
        }), r.FullPaths = [], r.FileIndex = [], i = 0; i < l.length; ++i)
          r.FullPaths[i] = l[i][0], r.FileIndex[i] = l[i][1];
        for (i = 0; i < l.length; ++i) {
          var v = r.FileIndex[i], w = r.FullPaths[i];
          if (v.name = y(w).replace("/", ""), v.L = v.R = v.C = -(v.color = 1), v.size = v.content ? v.content.length : 0, v.start = 0, v.clsid = v.clsid || Pr, i === 0)
            v.C = l.length > 1 ? 1 : -1, v.size = 0, v.type = 5;
          else if (w.slice(-1) == "/") {
            for (u = i + 1; u < l.length && A(r.FullPaths[u]) != w; ++u) ;
            for (v.C = u >= l.length ? -1 : u, u = i + 1; u < l.length && A(r.FullPaths[u]) != A(w); ++u) ;
            v.R = u >= l.length ? -1 : u, v.type = 1;
          } else
            A(r.FullPaths[i + 1] || "") == A(w) && (v.R = i + 1), v.type = 2;
        }
      }
    }
    function C(r, n) {
      var e = n || {};
      if (e.fileType == "mad") return je(r, e);
      switch (p(r), e.fileType) {
        case "zip":
          return Ue(r, e);
      }
      var t = function(g) {
        for (var _ = 0, x = 0, m = 0; m < g.FileIndex.length; ++m) {
          var k = g.FileIndex[m];
          if (k.content) {
            var E = k.content.length;
            E > 0 && (E < 4096 ? _ += E + 63 >> 6 : x += E + 511 >> 9);
          }
        }
        for (var O = g.FullPaths.length + 3 >> 2, sr = _ + 7 >> 3, hr = _ + 127 >> 7, lr = sr + x + O + hr, q = lr + 127 >> 7, zr = q <= 109 ? 0 : Math.ceil((q - 109) / 127); lr + q + zr + 127 >> 7 > q; ) zr = ++q <= 109 ? 0 : Math.ceil((q - 109) / 127);
        var G = [1, zr, q, hr, O, x, _, 0];
        return g.FileIndex[0].size = _ << 6, G[7] = (g.FileIndex[0].start = G[0] + G[1] + G[2] + G[3] + G[4] + G[5]) + (G[6] + 7 >> 3), G;
      }(r), i = H(t[7] << 9), a = 0, s = 0;
      {
        for (a = 0; a < 8; ++a) i.write_shift(1, de[a]);
        for (a = 0; a < 8; ++a) i.write_shift(2, 0);
        for (i.write_shift(2, 62), i.write_shift(2, 3), i.write_shift(2, 65534), i.write_shift(2, 9), i.write_shift(2, 6), a = 0; a < 3; ++a) i.write_shift(2, 0);
        for (i.write_shift(4, 0), i.write_shift(4, t[2]), i.write_shift(4, t[0] + t[1] + t[2] + t[3] - 1), i.write_shift(4, 0), i.write_shift(4, 4096), i.write_shift(4, t[3] ? t[0] + t[1] + t[2] - 1 : T), i.write_shift(4, t[3]), i.write_shift(-4, t[1] ? t[0] - 1 : T), i.write_shift(4, t[1]), a = 0; a < 109; ++a) i.write_shift(-4, a < t[2] ? t[1] + a : -1);
      }
      if (t[1])
        for (s = 0; s < t[1]; ++s) {
          for (; a < 236 + s * 127; ++a) i.write_shift(-4, a < t[2] ? t[1] + a : -1);
          i.write_shift(-4, s === t[1] - 1 ? T : s + 1);
        }
      var u = function(g) {
        for (s += g; a < s - 1; ++a) i.write_shift(-4, a + 1);
        g && (++a, i.write_shift(-4, T));
      };
      for (s = a = 0, s += t[1]; a < s; ++a) i.write_shift(-4, ir.DIFSECT);
      for (s += t[2]; a < s; ++a) i.write_shift(-4, ir.FATSECT);
      u(t[3]), u(t[4]);
      for (var f = 0, l = 0, h = r.FileIndex[0]; f < r.FileIndex.length; ++f)
        h = r.FileIndex[f], h.content && (l = h.content.length, !(l < 4096) && (h.start = s, u(l + 511 >> 9)));
      for (u(t[6] + 7 >> 3); i.l & 511; ) i.write_shift(-4, ir.ENDOFCHAIN);
      for (s = a = 0, f = 0; f < r.FileIndex.length; ++f)
        h = r.FileIndex[f], h.content && (l = h.content.length, !(!l || l >= 4096) && (h.start = s, u(l + 63 >> 6)));
      for (; i.l & 511; ) i.write_shift(-4, ir.ENDOFCHAIN);
      for (a = 0; a < t[4] << 2; ++a) {
        var v = r.FullPaths[a];
        if (!v || v.length === 0) {
          for (f = 0; f < 17; ++f) i.write_shift(4, 0);
          for (f = 0; f < 3; ++f) i.write_shift(4, -1);
          for (f = 0; f < 12; ++f) i.write_shift(4, 0);
          continue;
        }
        h = r.FileIndex[a], a === 0 && (h.start = h.size ? h.start - 1 : T);
        var w = a === 0 && e.root || h.name;
        if (w.length > 32 && (console.error("Name " + w + " will be truncated to " + w.slice(0, 32)), w = w.slice(0, 32)), l = 2 * (w.length + 1), i.write_shift(64, w, "utf16le"), i.write_shift(2, l), i.write_shift(1, h.type), i.write_shift(1, h.color), i.write_shift(-4, h.L), i.write_shift(-4, h.R), i.write_shift(-4, h.C), h.clsid) i.write_shift(16, h.clsid, "hex");
        else for (f = 0; f < 4; ++f) i.write_shift(4, 0);
        i.write_shift(4, h.state || 0), i.write_shift(4, 0), i.write_shift(4, 0), i.write_shift(4, 0), i.write_shift(4, 0), i.write_shift(4, h.start), i.write_shift(4, h.size), i.write_shift(4, 0);
      }
      for (a = 1; a < r.FileIndex.length; ++a)
        if (h = r.FileIndex[a], h.size >= 4096)
          if (i.l = h.start + 1 << 9, R && Buffer.isBuffer(h.content))
            h.content.copy(i, i.l, 0, h.size), i.l += h.size + 511 & -512;
          else {
            for (f = 0; f < h.size; ++f) i.write_shift(1, h.content[f]);
            for (; f & 511; ++f) i.write_shift(1, 0);
          }
      for (a = 1; a < r.FileIndex.length; ++a)
        if (h = r.FileIndex[a], h.size > 0 && h.size < 4096)
          if (R && Buffer.isBuffer(h.content))
            h.content.copy(i, i.l, 0, h.size), i.l += h.size + 63 & -64;
          else {
            for (f = 0; f < h.size; ++f) i.write_shift(1, h.content[f]);
            for (; f & 63; ++f) i.write_shift(1, 0);
          }
      if (R)
        i.l = i.length;
      else
        for (; i.l < i.length; ) i.write_shift(1, 0);
      return i;
    }
    function I(r, n) {
      var e = r.FullPaths.map(function(f) {
        return f.toUpperCase();
      }), t = e.map(function(f) {
        var l = f.split("/");
        return l[l.length - (f.slice(-1) == "/" ? 2 : 1)];
      }), i = !1;
      n.charCodeAt(0) === 47 ? (i = !0, n = e[0].slice(0, -1) + n) : i = n.indexOf("/") !== -1;
      var a = n.toUpperCase(), s = i === !0 ? e.indexOf(a) : t.indexOf(a);
      if (s !== -1) return r.FileIndex[s];
      var u = !a.match(ur);
      for (a = a.replace(nr, ""), u && (a = a.replace(ur, "!")), s = 0; s < e.length; ++s)
        if ((u ? e[s].replace(ur, "!") : e[s]).replace(nr, "") == a || (u ? t[s].replace(ur, "!") : t[s]).replace(nr, "") == a) return r.FileIndex[s];
      return null;
    }
    var S = 64, T = -2, Yr = "d0cf11e0a1b11ae1", de = [208, 207, 17, 224, 161, 177, 26, 225], Pr = "00000000000000000000000000000000", ir = {
      /* 2.1 Compund File Sector Numbers and Types */
      MAXREGSECT: -6,
      DIFSECT: -4,
      FATSECT: -3,
      ENDOFCHAIN: T,
      FREESECT: -1,
      /* 2.2 Compound File Header */
      HEADER_SIGNATURE: Yr,
      HEADER_MINOR_VERSION: "3e00",
      MAXREGSID: -6,
      NOSTREAM: -1,
      HEADER_CLSID: Pr,
      /* 2.6.1 Compound File Directory Entry */
      EntryTypes: ["unknown", "storage", "stream", "lockbytes", "property", "root"]
    };
    function xe(r, n, e) {
      P();
      var t = C(r, e);
      D.writeFileSync(n, t);
    }
    function ar(r) {
      for (var n = new Array(r.length), e = 0; e < r.length; ++e) n[e] = String.fromCharCode(r[e]);
      return n.join("");
    }
    function ge(r, n) {
      var e = C(r, n);
      switch (n && n.type || "buffer") {
        case "file":
          return P(), D.writeFileSync(n.filename, e), e;
        case "binary":
          return typeof e == "string" ? e : ar(e);
        case "base64":
          return W(typeof e == "string" ? e : ar(e));
        case "buffer":
          if (R) return Buffer.isBuffer(e) ? e : X(e);
        case "array":
          return typeof e == "string" ? K(e) : e;
      }
      return e;
    }
    var fr;
    function pe(r) {
      try {
        var n = r.InflateRaw, e = new n();
        if (e._processChunk(new Uint8Array([3, 0]), e._finishFlushFlag), e.bytesRead) fr = r;
        else throw new Error("zlib does not expose bytesRead");
      } catch (t) {
        console.error("cannot use native zlib: " + (t.message || t));
      }
    }
    function ye(r, n) {
      if (!fr) return ae(r, n);
      var e = fr.InflateRaw, t = new e(), i = t._processChunk(r.slice(r.l), t._finishFlushFlag);
      return r.l += t.bytesRead, i;
    }
    function me(r) {
      return fr ? fr.deflateRawSync(r) : br(r);
    }
    var Ae = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15], wr = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258], Fr = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
    function Ce(r) {
      var n = (r << 1 | r << 11) & 139536 | (r << 5 | r << 15) & 558144;
      return (n >> 16 | n >> 8 | n) & 255;
    }
    for (var B = typeof Uint8Array < "u", $ = B ? new Uint8Array(256) : [], dr = 0; dr < 256; ++dr) $[dr] = Ce(dr);
    function Ie(r, n) {
      var e = $[r & 255];
      return n <= 8 ? e >>> 8 - n : (e = e << 8 | $[r >> 8 & 255], n <= 16 ? e >>> 16 - n : (e = e << 8 | $[r >> 16 & 255], e >>> 24 - n));
    }
    function Ee(r, n) {
      var e = n & 7, t = n >>> 3;
      return (r[t] | (e <= 6 ? 0 : r[t + 1] << 8)) >>> e & 3;
    }
    function Ur(r, n) {
      var e = n & 7, t = n >>> 3;
      return (r[t] | (e <= 5 ? 0 : r[t + 1] << 8)) >>> e & 7;
    }
    function Se(r, n) {
      var e = n & 7, t = n >>> 3;
      return (r[t] | (e <= 4 ? 0 : r[t + 1] << 8)) >>> e & 15;
    }
    function qr(r, n) {
      var e = n & 7, t = n >>> 3;
      return (r[t] | (e <= 3 ? 0 : r[t + 1] << 8)) >>> e & 31;
    }
    function Wr(r, n) {
      var e = n & 7, t = n >>> 3;
      return (r[t] | (e <= 1 ? 0 : r[t + 1] << 8)) >>> e & 127;
    }
    function xr(r, n, e) {
      var t = n & 7, i = n >>> 3, a = (1 << e) - 1, s = r[i] >>> t;
      return e < 8 - t || (s |= r[i + 1] << 8 - t, e < 16 - t) || (s |= r[i + 2] << 16 - t, e < 24 - t) || (s |= r[i + 3] << 24 - t), s & a;
    }
    function Kr(r, n, e) {
      var t = n & 7, i = n >>> 3;
      return t <= 5 ? r[i] |= (e & 7) << t : (r[i] |= e << t & 255, r[i + 1] = (e & 7) >> 8 - t), n + 3;
    }
    function ke(r, n, e) {
      var t = n & 7, i = n >>> 3;
      return e = (e & 1) << t, r[i] |= e, n + 1;
    }
    function er(r, n, e) {
      var t = n & 7, i = n >>> 3;
      return e <<= t, r[i] |= e & 255, e >>>= 8, r[i + 1] = e, n + 8;
    }
    function Qr(r, n, e) {
      var t = n & 7, i = n >>> 3;
      return e <<= t, r[i] |= e & 255, e >>>= 8, r[i + 1] = e & 255, r[i + 2] = e >>> 8, n + 16;
    }
    function Br(r, n) {
      var e = r.length, t = 2 * e > n ? 2 * e : n + 5, i = 0;
      if (e >= n) return r;
      if (R) {
        var a = Hr(t);
        if (r.copy) r.copy(a);
        else for (; i < r.length; ++i) a[i] = r[i];
        return a;
      } else if (B) {
        var s = new Uint8Array(t);
        if (s.set) s.set(r);
        else for (; i < e; ++i) s[i] = r[i];
        return s;
      }
      return r.length = t, r;
    }
    function j(r) {
      for (var n = new Array(r), e = 0; e < r; ++e) n[e] = 0;
      return n;
    }
    function gr(r, n, e) {
      var t = 1, i = 0, a = 0, s = 0, u = 0, f = r.length, l = B ? new Uint16Array(32) : j(32);
      for (a = 0; a < 32; ++a) l[a] = 0;
      for (a = f; a < e; ++a) r[a] = 0;
      f = r.length;
      var h = B ? new Uint16Array(f) : j(f);
      for (a = 0; a < f; ++a)
        l[i = r[a]]++, t < i && (t = i), h[a] = 0;
      for (l[0] = 0, a = 1; a <= t; ++a) l[a + 16] = u = u + l[a - 1] << 1;
      for (a = 0; a < f; ++a)
        u = r[a], u != 0 && (h[a] = l[u + 16]++);
      var v = 0;
      for (a = 0; a < f; ++a)
        if (v = r[a], v != 0)
          for (u = Ie(h[a], t) >> t - v, s = (1 << t + 4 - v) - 1; s >= 0; --s)
            n[u | s << v] = v & 15 | a << 4;
      return t;
    }
    var Or = B ? new Uint16Array(512) : j(512), Mr = B ? new Uint16Array(32) : j(32);
    if (!B) {
      for (var Y = 0; Y < 512; ++Y) Or[Y] = 0;
      for (Y = 0; Y < 32; ++Y) Mr[Y] = 0;
    }
    (function() {
      for (var r = [], n = 0; n < 32; n++) r.push(5);
      gr(r, Mr, 32);
      var e = [];
      for (n = 0; n <= 143; n++) e.push(8);
      for (; n <= 255; n++) e.push(9);
      for (; n <= 279; n++) e.push(7);
      for (; n <= 287; n++) e.push(8);
      gr(e, Or, 288);
    })();
    var Re = function() {
      for (var n = B ? new Uint8Array(32768) : [], e = 0, t = 0; e < Fr.length - 1; ++e)
        for (; t < Fr[e + 1]; ++t) n[t] = e;
      for (; t < 32768; ++t) n[t] = 29;
      var i = B ? new Uint8Array(259) : [];
      for (e = 0, t = 0; e < wr.length - 1; ++e)
        for (; t < wr[e + 1]; ++t) i[t] = e;
      function a(u, f) {
        for (var l = 0; l < u.length; ) {
          var h = Math.min(65535, u.length - l), v = l + h == u.length;
          for (f.write_shift(1, +v), f.write_shift(2, h), f.write_shift(2, ~h & 65535); h-- > 0; ) f[f.l++] = u[l++];
        }
        return f.l;
      }
      function s(u, f) {
        for (var l = 0, h = 0, v = B ? new Uint16Array(32768) : []; h < u.length; ) {
          var w = (
            /* data.length - boff; */
            Math.min(65535, u.length - h)
          );
          if (w < 10) {
            for (l = Kr(f, l, +(h + w == u.length)), l & 7 && (l += 8 - (l & 7)), f.l = l / 8 | 0, f.write_shift(2, w), f.write_shift(2, ~w & 65535); w-- > 0; ) f[f.l++] = u[h++];
            l = f.l * 8;
            continue;
          }
          l = Kr(f, l, +(h + w == u.length) + 2);
          for (var g = 0; w-- > 0; ) {
            var _ = u[h];
            g = (g << 5 ^ _) & 32767;
            var x = -1, m = 0;
            if ((x = v[g]) && (x |= h & -32768, x > h && (x -= 32768), x < h))
              for (; u[x + m] == u[h + m] && m < 250; ) ++m;
            if (m > 2) {
              _ = i[m], _ <= 22 ? l = er(f, l, $[_ + 1] >> 1) - 1 : (er(f, l, 3), l += 5, er(f, l, $[_ - 23] >> 5), l += 3);
              var k = _ < 8 ? 0 : _ - 4 >> 2;
              k > 0 && (Qr(f, l, m - wr[_]), l += k), _ = n[h - x], l = er(f, l, $[_] >> 3), l -= 3;
              var E = _ < 4 ? 0 : _ - 2 >> 1;
              E > 0 && (Qr(f, l, h - x - Fr[_]), l += E);
              for (var O = 0; O < m; ++O)
                v[g] = h & 32767, g = (g << 5 ^ u[h]) & 32767, ++h;
              w -= m - 1;
            } else
              _ <= 143 ? _ = _ + 48 : l = ke(f, l, 1), l = er(f, l, $[_]), v[g] = h & 32767, ++h;
          }
          l = er(f, l, 0) - 1;
        }
        return f.l = (l + 7) / 8 | 0, f.l;
      }
      return function(f, l) {
        return f.length < 8 ? a(f, l) : s(f, l);
      };
    }();
    function br(r) {
      var n = H(50 + Math.floor(r.length * 1.1)), e = Re(r, n);
      return n.slice(0, e);
    }
    var re = B ? new Uint16Array(32768) : j(32768), ee = B ? new Uint16Array(32768) : j(32768), te = B ? new Uint16Array(128) : j(128), ne = 1, ie = 1;
    function Te(r, n) {
      var e = qr(r, n) + 257;
      n += 5;
      var t = qr(r, n) + 1;
      n += 5;
      var i = Se(r, n) + 4;
      n += 4;
      for (var a = 0, s = B ? new Uint8Array(19) : j(19), u = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], f = 1, l = B ? new Uint8Array(8) : j(8), h = B ? new Uint8Array(8) : j(8), v = s.length, w = 0; w < i; ++w)
        s[Ae[w]] = a = Ur(r, n), f < a && (f = a), l[a]++, n += 3;
      var g = 0;
      for (l[0] = 0, w = 1; w <= f; ++w) h[w] = g = g + l[w - 1] << 1;
      for (w = 0; w < v; ++w) (g = s[w]) != 0 && (u[w] = h[g]++);
      var _ = 0;
      for (w = 0; w < v; ++w)
        if (_ = s[w], _ != 0) {
          g = $[u[w]] >> 8 - _;
          for (var x = (1 << 7 - _) - 1; x >= 0; --x) te[g | x << _] = _ & 7 | w << 3;
        }
      var m = [];
      for (f = 1; m.length < e + t; )
        switch (g = te[Wr(r, n)], n += g & 7, g >>>= 3) {
          case 16:
            for (a = 3 + Ee(r, n), n += 2, g = m[m.length - 1]; a-- > 0; ) m.push(g);
            break;
          case 17:
            for (a = 3 + Ur(r, n), n += 3; a-- > 0; ) m.push(0);
            break;
          case 18:
            for (a = 11 + Wr(r, n), n += 7; a-- > 0; ) m.push(0);
            break;
          default:
            m.push(g), f < g && (f = g);
            break;
        }
      var k = m.slice(0, e), E = m.slice(e);
      for (w = e; w < 286; ++w) k[w] = 0;
      for (w = t; w < 30; ++w) E[w] = 0;
      return ne = gr(k, re, 286), ie = gr(E, ee, 30), n;
    }
    function De(r, n) {
      if (r[0] == 3 && !(r[1] & 3))
        return [jr(n), 2];
      for (var e = 0, t = 0, i = Hr(n || 1 << 18), a = 0, s = i.length >>> 0, u = 0, f = 0; !(t & 1); ) {
        if (t = Ur(r, e), e += 3, t >>> 1)
          t >> 1 == 1 ? (u = 9, f = 5) : (e = Te(r, e), u = ne, f = ie);
        else {
          e & 7 && (e += 8 - (e & 7));
          var l = r[e >>> 3] | r[(e >>> 3) + 1] << 8;
          if (e += 32, l > 0)
            for (!n && s < a + l && (i = Br(i, a + l), s = i.length); l-- > 0; )
              i[a++] = r[e >>> 3], e += 8;
          continue;
        }
        for (; ; ) {
          !n && s < a + 32767 && (i = Br(i, a + 32767), s = i.length);
          var h = xr(r, e, u), v = t >>> 1 == 1 ? Or[h] : re[h];
          if (e += v & 15, v >>>= 4, !(v >>> 8 & 255)) i[a++] = v;
          else {
            if (v == 256) break;
            v -= 257;
            var w = v < 8 ? 0 : v - 4 >> 2;
            w > 5 && (w = 0);
            var g = a + wr[v];
            w > 0 && (g += xr(r, e, w), e += w), h = xr(r, e, f), v = t >>> 1 == 1 ? Mr[h] : ee[h], e += v & 15, v >>>= 4;
            var _ = v < 4 ? 0 : v - 2 >> 1, x = Fr[v];
            for (_ > 0 && (x += xr(r, e, _), e += _), !n && s < g && (i = Br(i, g + 100), s = i.length); a < g; )
              i[a] = i[a - x], ++a;
          }
        }
      }
      return n ? [i, e + 7 >>> 3] : [i.slice(0, a), e + 7 >>> 3];
    }
    function ae(r, n) {
      var e = r.slice(r.l || 0), t = De(e, n);
      return r.l += t[1], t[0];
    }
    function Lr(r, n) {
      if (r)
        typeof console < "u" && console.error(n);
      else throw new Error(n);
    }
    function fe(r, n) {
      var e = r;
      V(e, 0);
      var t = [], i = [], a = {
        FileIndex: t,
        FullPaths: i
      };
      d(a, { root: n.root });
      for (var s = e.length - 4; (e[s] != 80 || e[s + 1] != 75 || e[s + 2] != 5 || e[s + 3] != 6) && s >= 0; ) --s;
      e.l = s + 4, e.l += 4;
      var u = e.read_shift(2);
      e.l += 6;
      var f = e.read_shift(4);
      for (e.l = f, s = 0; s < u; ++s) {
        e.l += 20;
        var l = e.read_shift(4), h = e.read_shift(4), v = e.read_shift(2), w = e.read_shift(2), g = e.read_shift(2);
        e.l += 8;
        var _ = e.read_shift(4), x = L(e.slice(e.l + v, e.l + v + w));
        e.l += v + w + g;
        var m = e.l;
        e.l = _ + 4, Pe(e, l, h, a, x), e.l = m;
      }
      return a;
    }
    function Pe(r, n, e, t, i) {
      r.l += 2;
      var a = r.read_shift(2), s = r.read_shift(2), u = M(r);
      if (a & 8257) throw new Error("Unsupported ZIP encryption");
      for (var f = r.read_shift(4), l = r.read_shift(4), h = r.read_shift(4), v = r.read_shift(2), w = r.read_shift(2), g = "", _ = 0; _ < v; ++_) g += String.fromCharCode(r[r.l++]);
      if (w) {
        var x = L(r.slice(r.l, r.l + w));
        (x[21589] || {}).mt && (u = x[21589].mt), ((i || {})[21589] || {}).mt && (u = i[21589].mt);
      }
      r.l += w;
      var m = r.slice(r.l, r.l + l);
      switch (s) {
        case 8:
          m = ye(r, h);
          break;
        case 0:
          break;
        default:
          throw new Error("Unsupported ZIP Compression method " + s);
      }
      var k = !1;
      a & 8 && (f = r.read_shift(4), f == 134695760 && (f = r.read_shift(4), k = !0), l = r.read_shift(4), h = r.read_shift(4)), l != n && Lr(k, "Bad compressed size: " + n + " != " + l), h != e && Lr(k, "Bad uncompressed size: " + e + " != " + h);
      var E = Zr.buf(m, 0);
      f >> 0 != E >> 0 && Lr(k, "Bad CRC32 checksum: " + f + " != " + E), Nr(t, g, m, { unsafe: !0, mt: u });
    }
    function Ue(r, n) {
      var e = n || {}, t = [], i = [], a = H(1), s = e.compression ? 8 : 0, u = 0, f = 0, l = 0, h = 0, v = 0, w = r.FullPaths[0], g = w, _ = r.FileIndex[0], x = [], m = 0;
      for (f = 1; f < r.FullPaths.length; ++f)
        if (g = r.FullPaths[f].slice(w.length), _ = r.FileIndex[f], !(!_.size || !_.content || g == "Sh33tJ5")) {
          var k = h, E = H(g.length);
          for (l = 0; l < g.length; ++l) E.write_shift(1, g.charCodeAt(l) & 127);
          E = E.slice(0, E.l), x[v] = Zr.buf(_.content, 0);
          var O = _.content;
          s == 8 && (O = me(O)), a = H(30), a.write_shift(4, 67324752), a.write_shift(2, 20), a.write_shift(2, u), a.write_shift(2, s), _.mt ? z(a, _.mt) : a.write_shift(4, 0), a.write_shift(-4, x[v]), a.write_shift(4, O.length), a.write_shift(4, _.content.length), a.write_shift(2, E.length), a.write_shift(2, 0), h += a.length, t.push(a), h += E.length, t.push(E), h += O.length, t.push(O), a = H(46), a.write_shift(4, 33639248), a.write_shift(2, 0), a.write_shift(2, 20), a.write_shift(2, u), a.write_shift(2, s), a.write_shift(4, 0), a.write_shift(-4, x[v]), a.write_shift(4, O.length), a.write_shift(4, _.content.length), a.write_shift(2, E.length), a.write_shift(2, 0), a.write_shift(2, 0), a.write_shift(2, 0), a.write_shift(2, 0), a.write_shift(4, 0), a.write_shift(4, k), m += a.l, i.push(a), m += E.length, i.push(E), ++v;
        }
      return a = H(22), a.write_shift(4, 101010256), a.write_shift(2, 0), a.write_shift(2, 0), a.write_shift(2, v), a.write_shift(2, v), a.write_shift(4, m), a.write_shift(4, h), a.write_shift(2, 0), Q([Q(t), Q(i), a]);
    }
    var pr = {
      htm: "text/html",
      xml: "text/xml",
      gif: "image/gif",
      jpg: "image/jpeg",
      png: "image/png",
      mso: "application/x-mso",
      thmx: "application/vnd.ms-officetheme",
      sh33tj5: "application/octet-stream"
    };
    function Be(r, n) {
      if (r.ctype) return r.ctype;
      var e = r.name || "", t = e.match(/\.([^\.]+)$/);
      return t && pr[t[1]] || n && (t = (e = n).match(/[\.\\]([^\.\\])+$/), t && pr[t[1]]) ? pr[t[1]] : "application/octet-stream";
    }
    function Oe(r) {
      for (var n = W(r), e = [], t = 0; t < n.length; t += 76) e.push(n.slice(t, t + 76));
      return e.join(`\r
`) + `\r
`;
    }
    function Me(r) {
      var n = r.replace(/[\x00-\x08\x0B\x0C\x0E-\x1F\x7E-\xFF=]/g, function(l) {
        var h = l.charCodeAt(0).toString(16).toUpperCase();
        return "=" + (h.length == 1 ? "0" + h : h);
      });
      n = n.replace(/ $/mg, "=20").replace(/\t$/mg, "=09"), n.charAt(0) == `
` && (n = "=0D" + n.slice(1)), n = n.replace(/\r(?!\n)/mg, "=0D").replace(/\n\n/mg, `
=0A`).replace(/([^\r\n])\n/mg, "$1=0A");
      for (var e = [], t = n.split(`\r
`), i = 0; i < t.length; ++i) {
        var a = t[i];
        if (a.length == 0) {
          e.push("");
          continue;
        }
        for (var s = 0; s < a.length; ) {
          var u = 76, f = a.slice(s, s + u);
          f.charAt(u - 1) == "=" ? u-- : f.charAt(u - 2) == "=" ? u -= 2 : f.charAt(u - 3) == "=" && (u -= 3), f = a.slice(s, s + u), s += u, s < a.length && (f += "="), e.push(f);
        }
      }
      return e.join(`\r
`);
    }
    function Le(r) {
      for (var n = [], e = 0; e < r.length; ++e) {
        for (var t = r[e]; e <= r.length && t.charAt(t.length - 1) == "="; ) t = t.slice(0, t.length - 1) + r[++e];
        n.push(t);
      }
      for (var i = 0; i < n.length; ++i) n[i] = n[i].replace(/[=][0-9A-Fa-f]{2}/g, function(a) {
        return String.fromCharCode(parseInt(a.slice(1), 16));
      });
      return K(n.join(`\r
`));
    }
    function Ne(r, n, e) {
      for (var t = "", i = "", a = "", s, u = 0; u < 10; ++u) {
        var f = n[u];
        if (!f || f.match(/^\s*$/)) break;
        var l = f.match(/^(.*?):\s*([^\s].*)$/);
        if (l) switch (l[1].toLowerCase()) {
          case "content-location":
            t = l[2].trim();
            break;
          case "content-type":
            a = l[2].trim();
            break;
          case "content-transfer-encoding":
            i = l[2].trim();
            break;
        }
      }
      switch (++u, i.toLowerCase()) {
        case "base64":
          s = K(J(n.slice(u).join("")));
          break;
        case "quoted-printable":
          s = Le(n.slice(u));
          break;
        default:
          throw new Error("Unsupported Content-Transfer-Encoding " + i);
      }
      var h = Nr(r, t.slice(e.length), s, { unsafe: !0 });
      a && (h.ctype = a);
    }
    function ze(r, n) {
      if (ar(r.slice(0, 13)).toLowerCase() != "mime-version:") throw new Error("Unsupported MAD header");
      var e = n && n.root || "", t = (R && Buffer.isBuffer(r) ? r.toString("binary") : ar(r)).split(`\r
`), i = 0, a = "";
      for (i = 0; i < t.length; ++i)
        if (a = t[i], !!/^Content-Location:/i.test(a) && (a = a.slice(a.indexOf("file")), e || (e = a.slice(0, a.lastIndexOf("/") + 1)), a.slice(0, e.length) != e))
          for (; e.length > 0 && (e = e.slice(0, e.length - 1), e = e.slice(0, e.lastIndexOf("/") + 1), a.slice(0, e.length) != e); )
            ;
      var s = (t[1] || "").match(/boundary="(.*?)"/);
      if (!s) throw new Error("MAD cannot find boundary");
      var u = "--" + (s[1] || ""), f = [], l = [], h = {
        FileIndex: f,
        FullPaths: l
      };
      d(h);
      var v, w = 0;
      for (i = 0; i < t.length; ++i) {
        var g = t[i];
        g !== u && g !== u + "--" || (w++ && Ne(h, t.slice(v, i), e), v = i);
      }
      return h;
    }
    function je(r, n) {
      var e = n || {}, t = e.boundary || "SheetJS";
      t = "------=" + t;
      for (var i = [
        "MIME-Version: 1.0",
        'Content-Type: multipart/related; boundary="' + t.slice(2) + '"',
        "",
        "",
        ""
      ], a = r.FullPaths[0], s = a, u = r.FileIndex[0], f = 1; f < r.FullPaths.length; ++f)
        if (s = r.FullPaths[f].slice(a.length), u = r.FileIndex[f], !(!u.size || !u.content || s == "Sh33tJ5")) {
          s = s.replace(/[\x00-\x08\x0B\x0C\x0E-\x1F\x7E-\xFF]/g, function(m) {
            return "_x" + m.charCodeAt(0).toString(16) + "_";
          }).replace(/[\u0080-\uFFFF]/g, function(m) {
            return "_u" + m.charCodeAt(0).toString(16) + "_";
          });
          for (var l = u.content, h = R && Buffer.isBuffer(l) ? l.toString("binary") : ar(l), v = 0, w = Math.min(1024, h.length), g = 0, _ = 0; _ <= w; ++_) (g = h.charCodeAt(_)) >= 32 && g < 128 && ++v;
          var x = v >= w * 4 / 5;
          i.push(t), i.push("Content-Location: " + (e.root || "file:///C:/SheetJS/") + s), i.push("Content-Transfer-Encoding: " + (x ? "quoted-printable" : "base64")), i.push("Content-Type: " + Be(u, s)), i.push(""), i.push(x ? Me(h) : Oe(h));
        }
      return i.push(t + `--\r
`), i.join(`\r
`);
    }
    function He(r) {
      var n = {};
      return d(n, r), n;
    }
    function Nr(r, n, e, t) {
      var i = t && t.unsafe;
      i || d(r);
      var a = !i && rr.find(r, n);
      if (!a) {
        var s = r.FullPaths[0];
        n.slice(0, s.length) == s ? s = n : (s.slice(-1) != "/" && (s += "/"), s = (s + n).replace("//", "/")), a = { name: y(n), type: 2 }, r.FileIndex.push(a), r.FullPaths.push(s), i || rr.utils.cfb_gc(r);
      }
      return a.content = e, a.size = e ? e.length : 0, t && (t.CLSID && (a.clsid = t.CLSID), t.mt && (a.mt = t.mt), t.ct && (a.ct = t.ct)), a;
    }
    function $e(r, n) {
      d(r);
      var e = rr.find(r, n);
      if (e) {
        for (var t = 0; t < r.FileIndex.length; ++t) if (r.FileIndex[t] == e)
          return r.FileIndex.splice(t, 1), r.FullPaths.splice(t, 1), !0;
      }
      return !1;
    }
    function Ge(r, n, e) {
      d(r);
      var t = rr.find(r, n);
      if (t) {
        for (var i = 0; i < r.FileIndex.length; ++i) if (r.FileIndex[i] == t)
          return r.FileIndex[i].name = y(e), r.FullPaths[i] = e, !0;
      }
      return !1;
    }
    function Je(r) {
      p(r, !0);
    }
    return c.find = I, c.read = Dr, c.parse = Z, c.write = ge, c.writeFile = xe, c.utils = {
      cfb_new: He,
      cfb_add: Nr,
      cfb_del: $e,
      cfb_mov: Ge,
      cfb_gc: Je,
      ReadShift: Vr,
      CheckField: Xr,
      prep_blob: V,
      bconcat: Q,
      use_zlib: pe,
      _deflateRaw: br,
      _inflateRaw: ae,
      consts: ir
    }, c;
  }();
  typeof Ze < "u" && typeof DO_NOT_EXPORT_CFB > "u" && (tr.exports = rr);
})(se);
var he = se.exports;
const Qe = /* @__PURE__ */ Xe(he), rt = /* @__PURE__ */ Ye({
  __proto__: null,
  default: Qe
}, [he]);
export {
  rt as c
};
