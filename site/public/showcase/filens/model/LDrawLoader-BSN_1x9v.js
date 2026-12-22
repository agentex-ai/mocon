import { L as z, aq as W, o as se, F as Q, S as Se, g as ne, a as B, G as Ne, h as De, aC as pe, r as _e, a7 as H, a1 as fe, n as xe } from "./showcase-model-BG623IrV.js";
/*!
 * @license
 * The MIT License
 *
 * Copyright © 2010-2025 three.js authors
 *
 * Permission is hereby granted, free of charge, to any person obtaining a copy
 * of this software and associated documentation files (the "Software"), to deal
 * in the Software without restriction, including without limitation the rights
 * to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
 * copies of the Software, and to permit persons to whom the Software is
 * furnished to do so, subject to the following conditions:
 *
 * The above copyright notice and this permission notice shall be included in
 * all copies or substantial portions of the Software.
 *
 * THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
 * IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
 * FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
 * AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
 * LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
 * OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
 * THE SOFTWARE.
 */
const oe = 0, ie = 1, le = 2, ce = 3, he = 4, ue = 5, X = 0, Oe = 1, Re = 2, Ve = 3, Pe = 4, Ue = 5, de = 6, P = "16", G = "24", q = Se, $ = new B(), K = new B();
class We extends fe {
  constructor(e, t) {
    super(e, t), this.isConditionalLine = !0;
  }
}
function Be(F) {
  for (let e = 0, t = F.length; e < t; e++) {
    const a = F[e], s = a.vertices, h = s[0], f = s[1], o = s[2];
    $.subVectors(f, h), K.subVectors(o, f), a.faceNormal = new B().crossVectors($, K).normalize();
  }
}
const ge = new pe();
function Ge(F, e, t = !1) {
  const a = 100.00000001000001;
  function s(d) {
    const C = ~~(d.x * a), c = ~~(d.y * a), L = ~~(d.z * a);
    return `${C},${c},${L}`;
  }
  function h(d, C) {
    return `${s(d)}_${s(C)}`;
  }
  function f(d, C, c) {
    c.direction.subVectors(C, d).normalize();
    const L = d.dot(c.direction);
    return c.origin.copy(d).addScaledVector(c.direction, -L), c;
  }
  function o(d) {
    return h(d.origin, d.direction);
  }
  const l = /* @__PURE__ */ new Set(), i = /* @__PURE__ */ new Map(), I = /* @__PURE__ */ new Map(), T = [];
  for (let d = 0, C = e.length; d < C; d++) {
    const L = e[d].vertices, u = L[0], m = L[1];
    if (l.add(h(u, m)), l.add(h(m, u)), t) {
      const p = f(u, m, new pe()), y = o(p);
      if (!i.has(y)) {
        f(m, u, p);
        const S = o(p), v = {
          ray: p,
          distances: []
        };
        i.set(y, v), i.set(S, v);
      }
      const w = i.get(y);
      let M = w.ray.direction.dot(u), E = w.ray.direction.dot(m);
      M > E && ([M, E] = [E, M]), w.distances.push(M, E);
    }
  }
  for (let d = 0, C = F.length; d < C; d++) {
    const c = F[d], L = c.vertices, u = L.length;
    for (let m = 0; m < u; m++) {
      const p = m, y = (m + 1) % u, w = L[p], M = L[y], E = h(w, M);
      if (l.has(E))
        continue;
      if (t) {
        f(w, M, ge);
        const v = o(ge);
        if (i.has(v)) {
          const A = i.get(v), { ray: r, distances: k } = A;
          let b = r.direction.dot(w), n = r.direction.dot(M);
          b > n && ([b, n] = [n, b]);
          let _ = !1;
          for (let x = 0, O = k.length; x < O; x += 2)
            if (b >= k[x] && n <= k[x + 1]) {
              _ = !0;
              break;
            }
          if (_)
            continue;
        }
      }
      const S = {
        index: p,
        tri: c
      };
      I.set(E, S);
    }
  }
  const g = I.values();
  for (; ; ) {
    const d = g.next().value;
    if (d === void 0) break;
    const C = [d];
    for (; C.length > 0; ) {
      const c = C.pop().tri, L = c.vertices, u = c.normals, m = c.faceNormal, p = L.length;
      for (let y = 0; y < p; y++) {
        const w = y, M = (y + 1) % p, E = L[w], S = L[M], v = h(E, S);
        I.delete(v);
        const A = h(S, E), r = I.get(A);
        if (r) {
          const k = r.tri, b = r.index, n = k.normals, _ = n.length, x = k.faceNormal;
          if (Math.abs(k.faceNormal.dot(c.faceNormal)) < 0.25)
            continue;
          I.has(A) && (C.push(r), I.delete(A));
          const O = (b + 1) % _;
          u[w] && n[O] && u[w] !== n[O] && (n[O].norm.add(u[w].norm), u[w].norm = n[O].norm);
          let N = u[w] || n[O];
          N === null && (N = { norm: new B() }, T.push(N.norm)), u[w] === null && (u[w] = N, N.norm.add(m)), n[O] === null && (n[O] = N, N.norm.add(x)), u[M] && n[b] && u[M] !== n[b] && (n[b].norm.add(u[M].norm), u[M].norm = n[b].norm);
          let D = u[M] || n[b];
          D === null && (D = { norm: new B() }, T.push(D.norm)), u[M] === null && (u[M] = D, D.norm.add(m)), n[b] === null && (n[b] = D, D.norm.add(x));
        }
      }
    }
  }
  for (let d = 0, C = T.length; d < C; d++)
    T[d].normalize();
}
function me(F) {
  return F === "Part" || F === "Unofficial_Part";
}
function He(F) {
  return /primitive/i.test(F) || F === "Subpart";
}
class j {
  constructor(e, t) {
    this.line = e, this.lineLength = e.length, this.currentCharIndex = 0, this.currentChar = " ", this.lineNumber = t;
  }
  seekNonSpace() {
    for (; this.currentCharIndex < this.lineLength; ) {
      if (this.currentChar = this.line.charAt(this.currentCharIndex), this.currentChar !== " " && this.currentChar !== "	")
        return;
      this.currentCharIndex++;
    }
  }
  getToken() {
    const e = this.currentCharIndex++;
    for (; this.currentCharIndex < this.lineLength && (this.currentChar = this.line.charAt(this.currentCharIndex), !(this.currentChar === " " || this.currentChar === "	")); )
      this.currentCharIndex++;
    const t = this.currentCharIndex;
    return this.seekNonSpace(), this.line.substring(e, t);
  }
  getVector() {
    return new B(parseFloat(this.getToken()), parseFloat(this.getToken()), parseFloat(this.getToken()));
  }
  getRemainingString() {
    return this.line.substring(this.currentCharIndex, this.lineLength);
  }
  isAtTheEnd() {
    return this.currentCharIndex >= this.lineLength;
  }
  setToEnd() {
    this.currentCharIndex = this.lineLength;
  }
  getLineNumberString() {
    return this.lineNumber >= 0 ? " at line " + this.lineNumber : "";
  }
}
class je {
  constructor(e) {
    this.loader = e, this._cache = {};
  }
  cloneResult(e) {
    const t = {};
    return t.faces = e.faces.map((a) => ({
      colorCode: a.colorCode,
      material: a.material,
      vertices: a.vertices.map((s) => s.clone()),
      normals: a.normals.map(() => null),
      faceNormal: null
    })), t.conditionalSegments = e.conditionalSegments.map((a) => ({
      colorCode: a.colorCode,
      material: a.material,
      vertices: a.vertices.map((s) => s.clone()),
      controlPoints: a.controlPoints.map((s) => s.clone())
    })), t.lineSegments = e.lineSegments.map((a) => ({
      colorCode: a.colorCode,
      material: a.material,
      vertices: a.vertices.map((s) => s.clone())
    })), t.type = e.type, t.category = e.category, t.keywords = e.keywords, t.author = e.author, t.subobjects = e.subobjects, t.fileName = e.fileName, t.totalFaces = e.totalFaces, t.startingBuildingStep = e.startingBuildingStep, t.materials = e.materials, t.group = null, t;
  }
  async fetchData(e) {
    let t = !1, a = X;
    for (; a !== de; ) {
      let s = e;
      switch (a) {
        case Ve:
          a = a + 1;
          break;
        case X:
          s = "parts/" + s, a = a + 1;
          break;
        case Oe:
          s = "p/" + s, a = a + 1;
          break;
        case Re:
          s = "models/" + s, a = a + 1;
          break;
        case Pe:
          s = e.substring(0, e.lastIndexOf("/") + 1) + s, a = a + 1;
          break;
        case Ue:
          t ? a = de : (e = e.toLowerCase(), s = e, t = !0, a = X);
          break;
      }
      const h = this.loader, f = new Q(h.manager);
      f.setPath(h.partsLibraryPath), f.setRequestHeader(h.requestHeader), f.setWithCredentials(h.withCredentials);
      try {
        return await f.loadAsync(s);
      } catch {
        continue;
      }
    }
    throw new Error('LDrawLoader: Subobject "' + e + '" could not be loaded.');
  }
  parse(e, t = null) {
    const a = this.loader, s = [], h = [], f = [], o = [], l = {}, i = (v) => l[v] || null;
    let I = "Model", T = null, g = null, d = null, C = 0;
    e.indexOf(`\r
`) !== -1 && (e = e.replace(/\r\n/g, `
`));
    const c = e.split(`
`), L = c.length;
    let u = !1, m = null, p = null, y = !1, w = !0, M = !1, E = !0, S = !1;
    for (let v = 0; v < L; v++) {
      const A = c[v];
      if (A.length === 0) continue;
      if (u) {
        A.startsWith("0 FILE ") ? (this.setData(m, p), m = A.substring(7), p = "") : p += A + `
`;
        continue;
      }
      const r = new j(A, v + 1);
      if (r.seekNonSpace(), r.isAtTheEnd())
        continue;
      const k = r.getToken();
      let b, n, _, x, O, N, D, V, Y, ee, te;
      switch (k) {
        case "0":
          const ae = r.getToken();
          if (ae)
            switch (ae) {
              case "!LDRAW_ORG":
                I = r.getToken();
                break;
              case "!COLOUR":
                b = a.parseColorMetaDirective(r), b ? l[b.userData.code] = b : console.warn("LDrawLoader: Error parsing material" + r.getLineNumberString());
                break;
              case "!CATEGORY":
                T = r.getToken();
                break;
              case "!KEYWORDS":
                const re = r.getRemainingString().split(",");
                re.length > 0 && (g || (g = []), re.forEach(function(U) {
                  g.push(U.trim());
                }));
                break;
              case "FILE":
                v > 0 && (u = !0, m = r.getRemainingString(), p = "", y = !1, w = !0);
                break;
              case "BFC":
                for (; !r.isAtTheEnd(); ) {
                  const U = r.getToken();
                  switch (U) {
                    case "CERTIFY":
                    case "NOCERTIFY":
                      y = U === "CERTIFY", w = !0;
                      break;
                    case "CW":
                    case "CCW":
                      w = U === "CCW";
                      break;
                    case "INVERTNEXT":
                      M = !0;
                      break;
                    case "CLIP":
                    case "NOCLIP":
                      E = U === "CLIP";
                      break;
                    default:
                      console.warn('THREE.LDrawLoader: BFC directive "' + U + '" is unknown.');
                      break;
                  }
                }
                break;
              case "STEP":
                S = !0;
                break;
              case "Author:":
                d = r.getToken();
                break;
            }
          break;
        case "1":
          n = r.getToken(), b = i(n);
          const Ce = parseFloat(r.getToken()), Le = parseFloat(r.getToken()), Me = parseFloat(r.getToken()), we = parseFloat(r.getToken()), be = parseFloat(r.getToken()), Ee = parseFloat(r.getToken()), ye = parseFloat(r.getToken()), Te = parseFloat(r.getToken()), ke = parseFloat(r.getToken()), Fe = parseFloat(r.getToken()), Ie = parseFloat(r.getToken()), ve = parseFloat(r.getToken()), Ae = new De().set(
            we,
            be,
            Ee,
            Ce,
            ye,
            Te,
            ke,
            Le,
            Fe,
            Ie,
            ve,
            Me,
            0,
            0,
            0,
            1
          );
          let R = r.getRemainingString().trim().replace(/\\/g, "/");
          a.fileMap[R] ? R = a.fileMap[R] : R.startsWith("s/") ? R = "parts/" + R : R.startsWith("48/") && (R = "p/" + R), o.push({
            material: b,
            colorCode: n,
            matrix: Ae,
            fileName: R,
            inverted: M,
            startingBuildingStep: S
          }), S = !1, M = !1;
          break;
        case "2":
          n = r.getToken(), b = i(n), N = r.getVector(), D = r.getVector(), _ = {
            material: b,
            colorCode: n,
            vertices: [N, D]
          }, h.push(_);
          break;
        case "5":
          n = r.getToken(), b = i(n), N = r.getVector(), D = r.getVector(), ee = r.getVector(), te = r.getVector(), _ = {
            material: b,
            colorCode: n,
            vertices: [N, D],
            controlPoints: [ee, te]
          }, f.push(_);
          break;
        case "3":
          n = r.getToken(), b = i(n), x = w, O = !y || !E, x === !0 ? (N = r.getVector(), D = r.getVector(), V = r.getVector()) : (V = r.getVector(), D = r.getVector(), N = r.getVector()), s.push({
            material: b,
            colorCode: n,
            faceNormal: null,
            vertices: [N, D, V],
            normals: [null, null, null]
          }), C++, O === !0 && (s.push({
            material: b,
            colorCode: n,
            faceNormal: null,
            vertices: [V, D, N],
            normals: [null, null, null]
          }), C++);
          break;
        case "4":
          n = r.getToken(), b = i(n), x = w, O = !y || !E, x === !0 ? (N = r.getVector(), D = r.getVector(), V = r.getVector(), Y = r.getVector()) : (Y = r.getVector(), V = r.getVector(), D = r.getVector(), N = r.getVector()), s.push({
            material: b,
            colorCode: n,
            faceNormal: null,
            vertices: [N, D, V, Y],
            normals: [null, null, null, null]
          }), C += 2, O === !0 && (s.push({
            material: b,
            colorCode: n,
            faceNormal: null,
            vertices: [Y, V, D, N],
            normals: [null, null, null, null]
          }), C += 2);
          break;
        default:
          throw new Error('LDrawLoader: Unknown line type "' + k + '"' + r.getLineNumberString() + ".");
      }
    }
    return u && this.setData(m, p), {
      faces: s,
      conditionalSegments: f,
      lineSegments: h,
      type: I,
      category: T,
      keywords: g,
      author: d,
      subobjects: o,
      totalFaces: C,
      startingBuildingStep: S,
      materials: l,
      fileName: t,
      group: null
    };
  }
  // returns an (optionally cloned) instance of the data
  getData(e, t = !0) {
    const a = e.toLowerCase(), s = this._cache[a];
    return s === null || s instanceof Promise ? null : t ? this.cloneResult(s) : s;
  }
  // kicks off a fetch and parse of the requested data if it hasn't already been loaded. Returns when
  // the data is ready to use and can be retrieved synchronously with "getData".
  async ensureDataLoaded(e) {
    const t = e.toLowerCase();
    t in this._cache || (this._cache[t] = this.fetchData(e).then((a) => {
      const s = this.parse(a, e);
      return this._cache[t] = s, s;
    })), await this._cache[t];
  }
  // sets the data in the cache from parsed data
  setData(e, t) {
    const a = e.toLowerCase();
    this._cache[a] = this.parse(t, e);
  }
}
function Z(F, e, t, a) {
  return (!a && F === P || a && F === G) && (F = e), t[F] || null;
}
class Ye {
  constructor(e) {
    this.loader = e, this.parseCache = new je(e), this._cache = {};
  }
  // Convert the given file information into a mesh by processing subobjects.
  async processIntoMesh(e) {
    const t = this.loader, a = this.parseCache, s = /* @__PURE__ */ new Set(), h = async (o, l = null) => {
      const i = o.subobjects, I = [];
      for (let d = 0, C = i.length; d < C; d++) {
        const c = i[d], L = a.ensureDataLoaded(c.fileName).then(() => {
          const u = a.getData(c.fileName, !1);
          return He(u.type) ? h(a.getData(c.fileName), c) : this.loadModel(c.fileName).catch((m) => (console.warn(m), null));
        });
        I.push(L);
      }
      const T = new Ne();
      T.userData.category = o.category, T.userData.keywords = o.keywords, T.userData.author = o.author, T.userData.type = o.type, T.userData.fileName = o.fileName, o.group = T;
      const g = await Promise.all(I);
      for (let d = 0, C = g.length; d < C; d++) {
        const c = o.subobjects[d], L = g[d];
        if (L === null)
          continue;
        if (L.isGroup) {
          const k = L;
          c.matrix.decompose(k.position, k.quaternion, k.scale), k.userData.startingBuildingStep = c.startingBuildingStep, k.name = c.fileName, t.applyMaterialsToMesh(k, c.colorCode, o.materials), k.userData.colorCode = c.colorCode, T.add(k);
          continue;
        }
        L.group.children.length && T.add(L.group);
        const u = o.lineSegments, m = o.conditionalSegments, p = o.faces, y = L.lineSegments, w = L.conditionalSegments, M = L.faces, E = c.matrix, S = c.inverted, v = E.determinant() < 0, A = c.colorCode, r = A === P ? G : A;
        for (let k = 0, b = y.length; k < b; k++) {
          const n = y[k], _ = n.vertices;
          _[0].applyMatrix4(E), _[1].applyMatrix4(E), n.colorCode = n.colorCode === G ? r : n.colorCode, n.material = n.material || Z(n.colorCode, n.colorCode, o.materials, !0), u.push(n);
        }
        for (let k = 0, b = w.length; k < b; k++) {
          const n = w[k], _ = n.vertices, x = n.controlPoints;
          _[0].applyMatrix4(E), _[1].applyMatrix4(E), x[0].applyMatrix4(E), x[1].applyMatrix4(E), n.colorCode = n.colorCode === G ? r : n.colorCode, n.material = n.material || Z(n.colorCode, n.colorCode, o.materials, !0), m.push(n);
        }
        for (let k = 0, b = M.length; k < b; k++) {
          const n = M[k], _ = n.vertices;
          for (let x = 0, O = _.length; x < O; x++)
            _[x].applyMatrix4(E);
          n.colorCode = n.colorCode === P ? A : n.colorCode, n.material = n.material || Z(n.colorCode, A, o.materials, !1), s.add(n.colorCode), v !== S && _.reverse(), p.push(n);
        }
        o.totalFaces += L.totalFaces;
      }
      return l && (t.applyMaterialsToMesh(T, l.colorCode, o.materials), T.userData.colorCode = l.colorCode), o;
    };
    for (let o = 0, l = e.faces; o < l; o++)
      s.add(e.faces[o].colorCode);
    if (await h(e), t.smoothNormals) {
      const o = s.size > 1;
      Be(e.faces), Ge(e.faces, e.lineSegments, o);
    }
    const f = e.group;
    return e.faces.length > 0 && f.add(J(this.loader, e.faces, 3, !1, e.totalFaces)), e.lineSegments.length > 0 && f.add(J(this.loader, e.lineSegments, 2)), e.conditionalSegments.length > 0 && f.add(J(this.loader, e.conditionalSegments, 2, !0)), f;
  }
  hasCachedModel(e) {
    return e !== null && e.toLowerCase() in this._cache;
  }
  async getCachedModel(e) {
    if (e !== null && this.hasCachedModel(e)) {
      const t = e.toLowerCase();
      return (await this._cache[t]).clone();
    } else
      return null;
  }
  // Loads and parses the model with the given file name. Returns a cached copy if available.
  async loadModel(e) {
    const t = this.parseCache, a = e.toLowerCase();
    if (this.hasCachedModel(e))
      return this.getCachedModel(e);
    {
      await t.ensureDataLoaded(e);
      const s = t.getData(e), h = this.processIntoMesh(s);
      return this.hasCachedModel(e) ? this.getCachedModel(e) : (me(s.type) && (this._cache[a] = h), (await h).clone());
    }
  }
  // parses the given model text into a renderable object. Returns cached copy if available.
  async parseModel(e) {
    const a = this.parseCache.parse(e);
    return me(a.type) && this.hasCachedModel(a.fileName) ? this.getCachedModel(a.fileName) : this.processIntoMesh(a);
  }
}
function ze(F, e) {
  return F.colorCode === e.colorCode ? 0 : F.colorCode < e.colorCode ? -1 : 1;
}
function J(F, e, t, a = !1, s = null) {
  e.sort(ze), s === null && (s = e.length);
  const h = new Float32Array(t * s * 3), f = t === 3 ? new Float32Array(t * s * 3) : null, o = [], l = new Array(6), i = new _e();
  let I = null, T = 0, g = 0, d = 0;
  for (let c = 0, L = e.length; c < L; c++) {
    const u = e[c];
    let m = u.vertices;
    m.length === 4 && (l[0] = m[0], l[1] = m[1], l[2] = m[2], l[3] = m[0], l[4] = m[2], l[5] = m[3], m = l);
    for (let p = 0, y = m.length; p < y; p++) {
      const w = m[p], M = d + p * 3;
      h[M + 0] = w.x, h[M + 1] = w.y, h[M + 2] = w.z;
    }
    if (t === 3) {
      if (!u.faceNormal) {
        const y = m[0], w = m[1], M = m[2];
        $.subVectors(w, y), K.subVectors(M, w), u.faceNormal = new B().crossVectors($, K).normalize();
      }
      let p = u.normals;
      p.length === 4 && (l[0] = p[0], l[1] = p[1], l[2] = p[2], l[3] = p[0], l[4] = p[2], l[5] = p[3], p = l);
      for (let y = 0, w = p.length; y < w; y++) {
        let M = u.faceNormal;
        p[y] && (M = p[y].norm);
        const E = d + y * 3;
        f[E + 0] = M.x, f[E + 1] = M.y, f[E + 2] = M.z;
      }
    }
    if (I !== u.colorCode) {
      I !== null && i.addGroup(T, g, o.length - 1);
      const p = u.material;
      if (p !== null) {
        if (t === 3)
          o.push(p);
        else if (t === 2)
          if (a) {
            const y = F.edgeMaterialCache.get(p);
            o.push(F.conditionalEdgeMaterialCache.get(y));
          } else
            o.push(F.edgeMaterialCache.get(p));
      } else
        o.push(u.colorCode);
      I = u.colorCode, T = d / 3, g = m.length;
    } else
      g += m.length;
    d += 3 * m.length;
  }
  g > 0 && i.addGroup(T, 1 / 0, o.length - 1), i.setAttribute("position", new H(h, 3)), f !== null && i.setAttribute("normal", new H(f, 3));
  let C = null;
  if (t === 2 ? a ? C = new We(i, o.length === 1 ? o[0] : o) : C = new fe(i, o.length === 1 ? o[0] : o) : t === 3 && (C = new xe(i, o.length === 1 ? o[0] : o)), a) {
    C.isConditionalLine = !0;
    const c = new Float32Array(e.length * 3 * 2), L = new Float32Array(e.length * 3 * 2), u = new Float32Array(e.length * 3 * 2);
    for (let m = 0, p = e.length; m < p; m++) {
      const y = e[m], w = y.vertices, M = y.controlPoints, E = M[0], S = M[1], v = w[0], A = w[1], r = m * 3 * 2;
      c[r + 0] = E.x, c[r + 1] = E.y, c[r + 2] = E.z, c[r + 3] = E.x, c[r + 4] = E.y, c[r + 5] = E.z, L[r + 0] = S.x, L[r + 1] = S.y, L[r + 2] = S.z, L[r + 3] = S.x, L[r + 4] = S.y, L[r + 5] = S.z, u[r + 0] = A.x - v.x, u[r + 1] = A.y - v.y, u[r + 2] = A.z - v.z, u[r + 3] = A.x - v.x, u[r + 4] = A.y - v.y, u[r + 5] = A.z - v.z;
    }
    i.setAttribute("control0", new H(c, 3, !1)), i.setAttribute("control1", new H(L, 3, !1)), i.setAttribute("direction", new H(u, 3, !1));
  }
  return C;
}
class $e extends z {
  /**
   * Constructs a new LDraw loader.
   *
   * @param {LoadingManager} [manager] - The loading manager.
   */
  constructor(e) {
    super(e), this.materials = [], this.materialLibrary = {}, this.edgeMaterialCache = /* @__PURE__ */ new WeakMap(), this.conditionalEdgeMaterialCache = /* @__PURE__ */ new WeakMap(), this.partsCache = new Ye(this), this.fileMap = {}, this.smoothNormals = !0, this.partsLibraryPath = "", this.ConditionalLineMaterial = null, this.missingColorMaterial = new W({ name: z.DEFAULT_MATERIAL_NAME, color: 16711935, roughness: 0.3, metalness: 0 }), this.missingEdgeColorMaterial = new se({ name: z.DEFAULT_MATERIAL_NAME, color: 16711935 }), this.missingConditionalEdgeColorMaterial = null, this.edgeMaterialCache.set(this.missingColorMaterial, this.missingEdgeColorMaterial), this.conditionalEdgeMaterialCache.set(this.missingEdgeColorMaterial, this.missingConditionalEdgeColorMaterial);
  }
  /**
   * This method must be called prior to `load()` unless the model to load does not reference
   * library parts (usually it will be a model with all its parts packed in a single file).
   *
   * @param {string} path - Path to library parts files to load referenced parts from.
   * This is different from Loader.setPath, which indicates the path to load the main asset from.
   * @return {LDrawLoader} A reference to this loader.
   */
  setPartsLibraryPath(e) {
    return this.partsLibraryPath = e, this;
  }
  /**
   * Sets the conditional line material type which depends on the used renderer.
   * Use {@link LDrawConditionalLineMaterial} when using `WebGLRenderer` and
   * {@link LDrawConditionalLineNodeMaterial} when using `WebGPURenderer`.
   *
   * @param {(LDrawConditionalLineMaterial.constructor|LDrawConditionalLineNodeMaterial.constructor)} type - The conditional line material type.
   * @return {LDrawLoader} A reference to this loader.
   */
  setConditionalLineMaterial(e) {
    return this.ConditionalLineMaterial = e, this.missingConditionalEdgeColorMaterial = new this.ConditionalLineMaterial({ name: z.DEFAULT_MATERIAL_NAME, fog: !0, color: 16711935 }), this;
  }
  /**
   * This async method preloads materials from a single LDraw file. In the official
   * parts library there is a special file which is loaded always the first (LDConfig.ldr)
   * and contains all the standard color codes. This method is intended to be used with
   * not packed files, for example in an editor where materials are preloaded and parts
   * are loaded on demand.
   *
   * @async
   * @param {string} url - Path of the LDraw materials asset.
   * @return {Promise} A Promise that resolves when the preload has finished.
   */
  async preloadMaterials(e) {
    const t = new Q(this.manager);
    t.setPath(this.path), t.setRequestHeader(this.requestHeader), t.setWithCredentials(this.withCredentials);
    const a = await t.loadAsync(e), s = /^0 !COLOUR/, h = a.split(/[\n\r]/g), f = [];
    for (let o = 0, l = h.length; o < l; o++) {
      const i = h[o];
      if (s.test(i)) {
        const I = i.replace(s, ""), T = this.parseColorMetaDirective(new j(I));
        f.push(T);
      }
    }
    this.setMaterials(f);
  }
  /**
   * Starts loading from the given URL and passes the loaded LDraw asset
   * to the `onLoad()` callback.
   *
   * @param {string} url - The path/URL of the file to be loaded. This can also be a data URI.
   * @param {function(Group)} onLoad - Executed when the loading process has been finished.
   * @param {onProgressCallback} onProgress - Executed while the loading is in progress.
   * @param {onErrorCallback} onError - Executed when errors occur.
   */
  load(e, t, a, s) {
    const h = new Q(this.manager);
    h.setPath(this.path), h.setRequestHeader(this.requestHeader), h.setWithCredentials(this.withCredentials), h.load(e, (f) => {
      this.setMaterials([]), this.partsCache.parseModel(f).then((o) => {
        this.applyMaterialsToMesh(o, P, this.materialLibrary, !0), this.computeBuildingSteps(o), o.userData.fileName = e, t(o);
      }).catch(s);
    }, a, s);
  }
  /**
   * Parses the given LDraw data and returns the resulting group.
   *
   * @param {string} text - The raw VRML data as a string.
   * @param {function(Group)} onLoad - Executed when the loading/parsing process has been finished.
   * @param {onErrorCallback} onError - Executed when errors occur.
   */
  parse(e, t, a) {
    this.partsCache.parseModel(e).then((s) => {
      this.applyMaterialsToMesh(s, P, this.materialLibrary, !0), this.computeBuildingSteps(s), s.userData.fileName = "", t(s);
    }).catch(a);
  }
  setMaterials(e) {
    this.materialLibrary = {}, this.materials = [];
    for (let t = 0, a = e.length; t < a; t++)
      this.addMaterial(e[t]);
    return this.addMaterial(this.parseColorMetaDirective(new j("Main_Colour CODE 16 VALUE #FF8080 EDGE #333333"))), this.addMaterial(this.parseColorMetaDirective(new j("Edge_Colour CODE 24 VALUE #A0A0A0 EDGE #333333"))), this;
  }
  /**
   * Sets a map which maps referenced library filenames to new filenames.
   * If a fileMap is not specified (the default), library parts will be accessed by trial and
   * error in subfolders 'parts', 'p' and 'models'.
   *
   * @param {Object<string,string>} fileMap - The file map to set.
   * @return {LDrawLoader} A reference to this loader.
   */
  setFileMap(e) {
    return this.fileMap = e, this;
  }
  addMaterial(e) {
    const t = this.materialLibrary;
    return t[e.userData.code] || (this.materials.push(e), t[e.userData.code] = e), this;
  }
  /**
   * Returns a material for the given color code.
   *
   * @param {string} colorCode - The color code.
   * @return {?Material} The material. Returns `null` if no material has been found.
   */
  getMaterial(e) {
    if (e.startsWith("0x2")) {
      const t = e.substring(3);
      return this.parseColorMetaDirective(new j("Direct_Color_" + t + " CODE -1 VALUE #" + t + " EDGE #" + t));
    }
    return this.materialLibrary[e] || null;
  }
  // Applies the appropriate materials to a prebuilt hierarchy of geometry. Assumes that color codes are present
  // in the material array if they need to be filled in.
  applyMaterialsToMesh(e, t, a, s = !1) {
    const h = this, f = t === P;
    e.traverse((l) => {
      if (l.isMesh || l.isLineSegments)
        if (Array.isArray(l.material))
          for (let i = 0, I = l.material.length; i < I; i++)
            l.material[i].isMaterial || (l.material[i] = o(l, l.material[i]));
        else l.material.isMaterial || (l.material = o(l, l.material));
    });
    function o(l, i) {
      if (f && !(i in a) && !s)
        return i;
      const I = l.isLineSegments || l.isConditionalLine;
      (!I && i === P || I && i === G) && (i = t);
      let g = null;
      if (i in a)
        g = a[i];
      else if (s)
        g = h.getMaterial(i), g === null && (console.warn(`LDrawLoader: Material properties for code ${i} not available.`), g = h.missingColorMaterial);
      else
        return i;
      return l.isLineSegments && (g = h.edgeMaterialCache.get(g), l.isConditionalLine && (g = h.conditionalEdgeMaterialCache.get(g))), g;
    }
  }
  /**
   * Returns the Material for the main LDraw color.
   *
   * For an already loaded LDraw asset, returns the Material associated with the main color code.
   * This method can be useful to modify the main material of a model or part that exposes it.
   *
   * The main color code is the standard way to color an LDraw part. It is '16' for triangles and
   * '24' for edges. Usually a complete model will not expose the main color (that is, no part
   * uses the code '16' at the top level, because they are assigned other specific colors) An LDraw
   *  part file on the other hand will expose the code '16' to be colored, and can have additional
   * fixed colors.
   *
   * @return {?Material} The material. Returns `null` if no material has been found.
   */
  getMainMaterial() {
    return this.getMaterial(P);
  }
  /**
   * Returns the material for the edges main LDraw color.
   *
   * @return {?Material} The material. Returns `null` if no material has been found.
   */
  getMainEdgeMaterial() {
    const e = this.getMaterial(G);
    return e ? this.edgeMaterialCache.get(e) : null;
  }
  parseColorMetaDirective(e) {
    let t = null, a = "#FF00FF", s = "#FF00FF", h = 1, f = !1, o = 0, l = oe, i = null;
    const I = e.getToken();
    if (!I)
      throw new Error('LDrawLoader: Material name was expected after "!COLOUR tag' + e.getLineNumberString() + ".");
    let T = null;
    for (; T = e.getToken(), !!T; )
      if (!d(T))
        switch (T.toUpperCase()) {
          case "CODE":
            t = e.getToken();
            break;
          case "VALUE":
            if (a = e.getToken(), a.startsWith("0x"))
              a = "#" + a.substring(2);
            else if (!a.startsWith("#"))
              throw new Error("LDrawLoader: Invalid color while parsing material" + e.getLineNumberString() + ".");
            break;
          case "EDGE":
            if (s = e.getToken(), s.startsWith("0x"))
              s = "#" + s.substring(2);
            else if (!s.startsWith("#")) {
              if (i = this.getMaterial(s), !i)
                throw new Error("LDrawLoader: Invalid edge color while parsing material" + e.getLineNumberString() + ".");
              i = this.edgeMaterialCache.get(i);
            }
            break;
          case "ALPHA":
            if (h = parseInt(e.getToken()), isNaN(h))
              throw new Error("LDrawLoader: Invalid alpha value in material definition" + e.getLineNumberString() + ".");
            h = Math.max(0, Math.min(1, h / 255)), h < 1 && (f = !0);
            break;
          case "LUMINANCE":
            if (!d(e.getToken()))
              throw new Error("LDrawLoader: Invalid luminance value in material definition" + e.getLineNumberString() + ".");
            break;
          case "CHROME":
            l = ie;
            break;
          case "PEARLESCENT":
            l = le;
            break;
          case "RUBBER":
            l = ce;
            break;
          case "MATTE_METALLIC":
            l = he;
            break;
          case "METAL":
            l = ue;
            break;
          case "MATERIAL":
            e.setToEnd();
            break;
          default:
            throw new Error('LDrawLoader: Unknown token "' + T + '" while parsing material' + e.getLineNumberString() + ".");
        }
    let g = null;
    switch (l) {
      case oe:
        g = new W({ roughness: 0.3, metalness: 0 });
        break;
      case le:
        g = new W({ roughness: 0.3, metalness: 0.25 });
        break;
      case ie:
        g = new W({ roughness: 0, metalness: 1 });
        break;
      case ce:
        g = new W({ roughness: 0.9, metalness: 0 });
        break;
      case he:
        g = new W({ roughness: 0.8, metalness: 0.4 });
        break;
      case ue:
        g = new W({ roughness: 0.2, metalness: 0.85 });
        break;
    }
    if (g.color.setStyle(a, q), g.transparent = f, g.premultipliedAlpha = !0, g.opacity = h, g.depthWrite = !f, g.polygonOffset = !0, g.polygonOffsetFactor = 1, o !== 0 && g.emissive.setStyle(a, q).multiplyScalar(o), !i) {
      if (i = new se({
        color: new ne().setStyle(s, q),
        transparent: f,
        opacity: h,
        depthWrite: !f
      }), i.color, i.userData.code = t, i.name = I + " - Edge", this.ConditionalLineMaterial === null)
        throw new Error("THREE.LDrawLoader: ConditionalLineMaterial type must be specified via .setConditionalLineMaterial().");
      const C = new this.ConditionalLineMaterial({
        fog: !0,
        transparent: f,
        depthWrite: !f,
        color: new ne().setStyle(s, q),
        opacity: h
      });
      C.userData.code = t, C.name = I + " - Conditional Edge", this.conditionalEdgeMaterialCache.set(i, C);
    }
    return g.userData.code = t, g.name = I, this.edgeMaterialCache.set(g, i), this.addMaterial(g), g;
    function d(C) {
      let c;
      return C.startsWith("LUMINANCE") ? c = parseInt(C.substring(9)) : c = parseInt(C), isNaN(c) ? !1 : (o = Math.max(0, Math.min(1, c / 255)), !0);
    }
  }
  computeBuildingSteps(e) {
    let t = 0;
    e.traverse((a) => {
      a.isGroup && (a.userData.startingBuildingStep && t++, a.userData.buildingStep = t);
    }), e.userData.numBuildingSteps = t + 1;
  }
}
export {
  $e as LDrawLoader
};
