import { L as G, F as j, az as B, aA as J, G as V, n as $, O as P, r as Z, a7 as A, ad as q, S as L, aB as M, T as X, R as K, ap as Q, c as Y, v as U } from "./showcase-model-BG623IrV.js";
class z {
  parse(g) {
    const S = {}, T = g.split(`
`);
    let p = null, c = S;
    const f = [S];
    for (const m of T)
      if (m.includes("=")) {
        const l = m.split("="), C = l[0].trim(), u = l[1].trim();
        if (u.endsWith("{")) {
          const w = {};
          f.push(w), c[C] = w, c = w;
        } else if (u.endsWith("(")) {
          const w = u.slice(0, -1);
          c[C] = w;
          const b = {};
          f.push(b), c = b;
        } else
          c[C] = u;
      } else if (m.endsWith("{")) {
        const l = c[p] || {};
        f.push(l), c[p] = l, c = l;
      } else if (m.endsWith("}")) {
        if (f.pop(), f.length === 0) continue;
        c = f[f.length - 1];
      } else if (m.endsWith("(")) {
        const l = {};
        f.push(l), p = m.split("(")[0].trim() || p, c[p] = l, c = l;
      } else m.endsWith(")") ? (f.pop(), c = f[f.length - 1]) : p = m.trim();
    return S;
  }
}
class ee extends G {
  /**
   * Constructs a new USDZ loader.
   *
   * @param {LoadingManager} [manager] - The loading manager.
   */
  constructor(g) {
    super(g);
  }
  /**
   * Starts loading from the given URL and passes the loaded USDZ asset
   * to the `onLoad()` callback.
   *
   * @param {string} url - The path/URL of the file to be loaded. This can also be a data URI.
   * @param {function(Group)} onLoad - Executed when the loading process has been finished.
   * @param {onProgressCallback} onProgress - Executed while the loading is in progress.
   * @param {onErrorCallback} onError - Executed when errors occur.
   */
  load(g, S, T, p) {
    const c = this, f = new j(c.manager);
    f.setPath(c.path), f.setResponseType("arraybuffer"), f.setRequestHeader(c.requestHeader), f.setWithCredentials(c.withCredentials), f.load(g, function(m) {
      try {
        S(c.parse(m));
      } catch (l) {
        p ? p(l) : console.error(l), c.manager.itemError(g);
      }
    }, T, p);
  }
  /**
   * Parses the given USDZ data and returns the resulting group.
   *
   * @param {ArrayBuffer} buffer - The raw USDZ data as an array buffer.
   * @return {Group} The parsed asset as a group.
   */
  parse(g) {
    const S = new z();
    function T(e) {
      const t = {};
      new j().setResponseType("arraybuffer");
      for (const r in e) {
        if (r.endsWith("png")) {
          const n = new Blob([e[r]], { type: "image/png" });
          t[r] = URL.createObjectURL(n);
        }
        if (r.endsWith("usd") || r.endsWith("usda")) {
          if (p(e[r]))
            throw Error("THREE.USDZLoader: Crate files (.usdc or binary .usd) are not supported.");
          const n = J(e[r]);
          t[r] = S.parse(n);
        }
      }
      return t;
    }
    function p(e) {
      const t = e.slice(0, 7), s = new Uint8Array([80, 88, 82, 45, 85, 83, 68, 67]);
      return t.every((r, n) => r === s[n]);
    }
    function c(e) {
      if (e.length < 1) return;
      const t = Object.keys(e)[0];
      let s = !1;
      if (t.endsWith("usda")) return e[t];
      if (t.endsWith("usdc"))
        s = !0;
      else if (t.endsWith("usd"))
        if (p(e[t]))
          s = !0;
        else
          return e[t];
      if (s)
        throw Error("THREE.USDZLoader: Crate files (.usdc or binary .usd) are not supported.");
    }
    const f = B(new Uint8Array(g)), m = T(f), l = c(f), C = J(l), u = S.parse(C);
    function w(e) {
      if (e) {
        if ("prepend references" in e) {
          const s = e["prepend references"].split("@"), r = s[1].replace(/^.\//, ""), n = s[2].replace(/^<\//, "").replace(/>$/, "");
          return b(m[r], n);
        }
        return b(e);
      }
    }
    function b(e, t) {
      if (e) {
        if (t !== void 0) {
          const s = `def Mesh "${t}"`;
          if (s in e)
            return e[s];
        }
        for (const s in e) {
          const r = e[s];
          if (s.startsWith("def Mesh"))
            return r;
          if (typeof r == "object") {
            const n = b(r);
            if (n) return n;
          }
        }
      }
    }
    function k(e) {
      if (!e) return;
      const t = new Z();
      let s = null, r = null, n = null, i = -1;
      if ("int[] faceVertexIndices" in e && (s = JSON.parse(e["int[] faceVertexIndices"])), "int[] faceVertexCounts" in e && (r = JSON.parse(e["int[] faceVertexCounts"]), s = v(s, r)), "point3f[] points" in e) {
        const o = JSON.parse(e["point3f[] points"].replace(/[()]*/g, ""));
        i = o.length;
        let a = new A(new Float32Array(o), 3);
        s !== null && (a = R(a, s)), t.setAttribute("position", a);
      }
      if ("float2[] primvars:st" in e && (e["texCoord2f[] primvars:st"] = e["float2[] primvars:st"]), "texCoord2f[] primvars:st" in e) {
        n = JSON.parse(e["texCoord2f[] primvars:st"].replace(/[()]*/g, ""));
        let o = new A(new Float32Array(n), 2);
        s !== null && (o = R(o, s)), t.setAttribute("uv", o);
      }
      if ("int[] primvars:st:indices" in e && n !== null) {
        const o = new A(new Float32Array(n), 2);
        let a = JSON.parse(e["int[] primvars:st:indices"]);
        a = v(a, r), t.setAttribute("uv", R(o, a));
      }
      if ("normal3f[] normals" in e) {
        const o = JSON.parse(e["normal3f[] normals"].replace(/[()]*/g, ""));
        let a = new A(new Float32Array(o), 3);
        if (o.length === i)
          s !== null && (a = R(a, s));
        else {
          let h = Array.from(Array(o.length / 3).keys());
          h = v(h, r), a = R(a, h);
        }
        t.setAttribute("normal", a);
      } else
        t.computeVertexNormals();
      return t;
    }
    function v(e, t) {
      const s = [];
      for (let r = 0; r < t.length; r++) {
        const n = t[r], i = r * n;
        if (n === 3) {
          const o = e[i + 0], a = e[i + 1], h = e[i + 2];
          s.push(o, a, h);
        } else if (n === 4) {
          const o = e[i + 0], a = e[i + 1], h = e[i + 2], W = e[i + 3];
          s.push(o, a, h), s.push(o, h, W);
        } else
          console.warn("THREE.USDZLoader: Face vertex count of %s unsupported.", n);
      }
      return s;
    }
    function R(e, t) {
      const s = e.array, r = e.itemSize, n = new s.constructor(t.length * r);
      let i = 0, o = 0;
      for (let a = 0, h = t.length; a < h; a++) {
        i = t[a] * r;
        for (let W = 0; W < r; W++)
          n[o++] = s[i++];
      }
      return new A(n, r);
    }
    function D(e) {
      if (e) {
        if ("rel material:binding" in e) {
          const r = e["rel material:binding"].replace(/^<\//, "").replace(/>$/, "").split("/");
          return O(u, ` "${r[1]}"`);
        }
        return O(e);
      }
    }
    function O(e, t = "") {
      for (const s in e) {
        const r = e[s];
        if (s.startsWith("def Material" + t))
          return r;
        if (typeof r == "object") {
          const n = O(r, t);
          if (n) return n;
        }
      }
    }
    function x(e, t) {
      t["float inputs:rotation"] && (e.rotation = parseFloat(t["float inputs:rotation"])), t["float2 inputs:scale"] && (e.repeat = new U().fromArray(JSON.parse("[" + t["float2 inputs:scale"].replace(/[()]*/g, "") + "]"))), t["float2 inputs:translation"] && (e.offset = new U().fromArray(JSON.parse("[" + t["float2 inputs:translation"].replace(/[()]*/g, "") + "]")));
    }
    function E(e) {
      const t = new q();
      if (e !== void 0) {
        const s = e["token outputs:surface.connect"], r = /(\w+).output/.exec(s)[1], n = e[`def Shader "${r}"`];
        if (n !== void 0) {
          if ("color3f inputs:diffuseColor.connect" in n) {
            const i = n["color3f inputs:diffuseColor.connect"], o = d(u, /(\w+).output/.exec(i)[1]);
            t.map = y(o), t.map.colorSpace = L, 'def Shader "Transform2d_diffuse"' in e && x(t.map, e['def Shader "Transform2d_diffuse"']);
          } else if ("color3f inputs:diffuseColor" in n) {
            const i = n["color3f inputs:diffuseColor"].replace(/[()]*/g, "");
            t.color.fromArray(JSON.parse("[" + i + "]"));
          }
          if ("color3f inputs:emissiveColor.connect" in n) {
            const i = n["color3f inputs:emissiveColor.connect"], o = d(u, /(\w+).output/.exec(i)[1]);
            t.emissiveMap = y(o), t.emissiveMap.colorSpace = L, t.emissive.set(16777215), 'def Shader "Transform2d_emissive"' in e && x(t.emissiveMap, e['def Shader "Transform2d_emissive"']);
          } else if ("color3f inputs:emissiveColor" in n) {
            const i = n["color3f inputs:emissiveColor"].replace(/[()]*/g, "");
            t.emissive.fromArray(JSON.parse("[" + i + "]"));
          }
          if ("normal3f inputs:normal.connect" in n) {
            const i = n["normal3f inputs:normal.connect"], o = d(u, /(\w+).output/.exec(i)[1]);
            t.normalMap = y(o), t.normalMap.colorSpace = M, 'def Shader "Transform2d_normal"' in e && x(t.normalMap, e['def Shader "Transform2d_normal"']);
          }
          if ("float inputs:roughness.connect" in n) {
            const i = n["float inputs:roughness.connect"], o = d(u, /(\w+).output/.exec(i)[1]);
            t.roughness = 1, t.roughnessMap = y(o), t.roughnessMap.colorSpace = M, 'def Shader "Transform2d_roughness"' in e && x(t.roughnessMap, e['def Shader "Transform2d_roughness"']);
          } else "float inputs:roughness" in n && (t.roughness = parseFloat(n["float inputs:roughness"]));
          if ("float inputs:metallic.connect" in n) {
            const i = n["float inputs:metallic.connect"], o = d(u, /(\w+).output/.exec(i)[1]);
            t.metalness = 1, t.metalnessMap = y(o), t.metalnessMap.colorSpace = M, 'def Shader "Transform2d_metallic"' in e && x(t.metalnessMap, e['def Shader "Transform2d_metallic"']);
          } else "float inputs:metallic" in n && (t.metalness = parseFloat(n["float inputs:metallic"]));
          if ("float inputs:clearcoat.connect" in n) {
            const i = n["float inputs:clearcoat.connect"], o = d(u, /(\w+).output/.exec(i)[1]);
            t.clearcoat = 1, t.clearcoatMap = y(o), t.clearcoatMap.colorSpace = M, 'def Shader "Transform2d_clearcoat"' in e && x(t.clearcoatMap, e['def Shader "Transform2d_clearcoat"']);
          } else "float inputs:clearcoat" in n && (t.clearcoat = parseFloat(n["float inputs:clearcoat"]));
          if ("float inputs:clearcoatRoughness.connect" in n) {
            const i = n["float inputs:clearcoatRoughness.connect"], o = d(u, /(\w+).output/.exec(i)[1]);
            t.clearcoatRoughness = 1, t.clearcoatRoughnessMap = y(o), t.clearcoatRoughnessMap.colorSpace = M, 'def Shader "Transform2d_clearcoatRoughness"' in e && x(t.clearcoatRoughnessMap, e['def Shader "Transform2d_clearcoatRoughness"']);
          } else "float inputs:clearcoatRoughness" in n && (t.clearcoatRoughness = parseFloat(n["float inputs:clearcoatRoughness"]));
          if ("float inputs:ior" in n && (t.ior = parseFloat(n["float inputs:ior"])), "float inputs:occlusion.connect" in n) {
            const i = n["float inputs:occlusion.connect"], o = d(u, /(\w+).output/.exec(i)[1]);
            t.aoMap = y(o), t.aoMap.colorSpace = M, 'def Shader "Transform2d_occlusion"' in e && x(t.aoMap, e['def Shader "Transform2d_occlusion"']);
          }
        }
      }
      return t;
    }
    function d(e, t) {
      for (const s in e) {
        const r = e[s];
        if (s.startsWith(`def Shader "${t}"`))
          return r;
        if (typeof r == "object") {
          const n = d(r, t);
          if (n) return n;
        }
      }
    }
    function y(e) {
      if ("asset inputs:file" in e) {
        const t = e["asset inputs:file"].replace(/@*/g, "").trim(), r = new X().load(m[t]), n = {
          '"clamp"': Y,
          '"mirror"': Q,
          '"repeat"': K
        };
        return "token inputs:wrapS" in e && (r.wrapS = n[e["token inputs:wrapS"]]), "token inputs:wrapT" in e && (r.wrapT = n[e["token inputs:wrapT"]]), r;
      }
      return null;
    }
    function H(e) {
      const t = k(w(e)), s = E(D(e)), r = t ? new $(t, s) : new P();
      if ("matrix4d xformOp:transform" in e) {
        const n = JSON.parse("[" + e["matrix4d xformOp:transform"].replace(/[()]*/g, "") + "]");
        r.matrix.fromArray(n), r.matrix.decompose(r.position, r.quaternion, r.scale);
      }
      return r;
    }
    function F(e, t) {
      for (const s in e)
        if (s.startsWith("def Scope"))
          F(e[s], t);
        else if (s.startsWith("def Xform")) {
          const r = H(e[s]);
          /def Xform "(\w+)"/.test(s) && (r.name = /def Xform "(\w+)"/.exec(s)[1]), t.add(r), F(e[s], r);
        }
    }
    const N = new V();
    return F(u, N), N;
  }
}
export {
  ee as USDZLoader
};
