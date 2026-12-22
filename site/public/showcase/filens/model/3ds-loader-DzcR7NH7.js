import { L as f, b as A, F as p, G as b, M as c, K as x, W as m, r as C, n as T, s as g, h as M, T as _, g as w, I as F, J as E } from "./showcase-model-BG623IrV.js";
class I extends f {
  /**
   * Constructs a new 3DS loader.
   *
   * @param {LoadingManager} [manager] - The loading manager.
   */
  constructor(t) {
    super(t), this.debug = !1, this.group = null, this.materials = [], this.meshes = [];
  }
  /**
   * Starts loading from the given URL and passes the loaded 3DS asset
   * to the `onLoad()` callback.
   *
   * @param {string} url - The path/URL of the file to be loaded. This can also be a data URI.
   * @param {function(Group)} onLoad - Executed when the loading process has been finished.
   * @param {onProgressCallback} onProgress - Executed while the loading is in progress.
   * @param {onErrorCallback} onError - Executed when errors occur.
   */
  load(t, s, e, a) {
    const i = this, n = this.path === "" ? A.extractUrlBase(t) : this.path, r = new p(this.manager);
    r.setPath(this.path), r.setResponseType("arraybuffer"), r.setRequestHeader(this.requestHeader), r.setWithCredentials(this.withCredentials), r.load(t, function(o) {
      try {
        s(i.parse(o, n));
      } catch (d) {
        a ? a(d) : console.error(d), i.manager.itemError(t);
      }
    }, e, a);
  }
  /**
   * Parses the given 3DS data and returns the resulting data.
   *
   * @param {ArrayBuffer} arraybuffer - The raw 3DS data as an array buffer.
   * @param {string} path - The asset path.
   * @return {Group} The parsed asset represented as a group.
   */
  parse(t, s) {
    this.group = new b(), this.materials = [], this.meshes = [], this.readFile(t, s);
    for (let e = 0; e < this.meshes.length; e++)
      this.group.add(this.meshes[e]);
    return this.group;
  }
  /**
   * Decode file content to read 3ds data.
   *
   * @private
   * @param {ArrayBuffer} arraybuffer - Arraybuffer data to be loaded.
   * @param {string} path - Path for external resources.
   */
  readFile(t, s) {
    const e = new DataView(t), a = new l(e, 0, this.debugMessage);
    if (a.id === y || a.id === O || a.id === S) {
      let i = a.readChunk();
      for (; i; ) {
        if (i.id === k) {
          const n = i.readDWord();
          this.debugMessage("3DS file version: " + n);
        } else i.id === L ? this.readMeshData(i, s) : this.debugMessage("Unknown main chunk: " + i.hexId);
        i = a.readChunk();
      }
    }
    this.debugMessage("Parsed " + this.meshes.length + " meshes");
  }
  /**
   * Read mesh data chunk.
   *
   * @private
   * @param {Chunk} chunk - to read mesh from
   * @param {string} path - Path for external resources.
   */
  readMeshData(t, s) {
    let e = t.readChunk();
    for (; e; ) {
      if (e.id === v) {
        const a = +e.readDWord();
        this.debugMessage("Mesh Version: " + a);
      } else if (e.id === B) {
        const a = e.readFloat();
        this.debugMessage("Master scale: " + a), this.group.scale.set(a, a, a);
      } else e.id === oe ? (this.debugMessage("Named Object"), this.readNamedObject(e)) : e.id === G ? (this.debugMessage("Material"), this.readMaterialEntry(e, s)) : this.debugMessage("Unknown MDATA chunk: " + e.hexId);
      e = t.readChunk();
    }
  }
  /**
   * Read named object chunk.
   *
   * @private
   * @param {Chunk} chunk - Chunk in use.
   */
  readNamedObject(t) {
    const s = t.readString();
    let e = t.readChunk();
    for (; e; ) {
      if (e.id === de) {
        const a = this.readMesh(e);
        a.name = s, this.meshes.push(a);
      } else
        this.debugMessage("Unknown named object chunk: " + e.hexId);
      e = t.readChunk();
    }
  }
  /**
   * Read material data chunk and add it to the material list.
   *
   * @private
   * @param {Chunk} chunk - Chunk in use.
   * @param {string} path - Path for external resources.
   */
  readMaterialEntry(t, s) {
    let e = t.readChunk();
    const a = new c();
    for (; e; ) {
      if (e.id === V)
        a.name = e.readString(), this.debugMessage("   Name: " + a.name);
      else if (e.id === K)
        this.debugMessage("   Wireframe"), a.wireframe = !0;
      else if (e.id === Z) {
        const i = e.readByte();
        a.wireframeLinewidth = i, this.debugMessage("   Wireframe Thickness: " + i);
      } else if (e.id === q)
        a.side = x, this.debugMessage("   DoubleSided");
      else if (e.id === J)
        this.debugMessage("   Additive Blending"), a.blending = m;
      else if (e.id === H)
        this.debugMessage("   Diffuse Color"), a.color = this.readColor(e);
      else if (e.id === Y)
        this.debugMessage("   Specular Color"), a.specular = this.readColor(e);
      else if (e.id === j)
        this.debugMessage("   Ambient color"), a.color = this.readColor(e);
      else if (e.id === X) {
        const i = this.readPercentage(e);
        a.shininess = i * 100, this.debugMessage("   Shininess : " + i);
      } else if (e.id === z) {
        const i = this.readPercentage(e);
        a.opacity = 1 - i, this.debugMessage("  Transparency : " + i), a.transparent = a.opacity < 1;
      } else e.id === Q ? (this.debugMessage("   ColorMap"), a.map = this.readMap(e, s)) : e.id === ee ? (this.debugMessage("   BumpMap"), a.bumpMap = this.readMap(e, s)) : e.id === $ ? (this.debugMessage("   OpacityMap"), a.alphaMap = this.readMap(e, s)) : e.id === se ? (this.debugMessage("   SpecularMap"), a.specularMap = this.readMap(e, s)) : this.debugMessage("   Unknown material chunk: " + e.hexId);
      e = t.readChunk();
    }
    this.materials[a.name] = a;
  }
  /**
   * Read mesh data chunk.
   *
   * @private
   * @param {Chunk} chunk - Chunk in use.
   * @return {Mesh} - The parsed mesh.
   */
  readMesh(t) {
    let s = t.readChunk();
    const e = new C(), a = new c(), i = new T(e, a);
    for (i.name = "mesh"; s; ) {
      if (s.id === he) {
        const n = s.readWord();
        this.debugMessage("   Vertex: " + n);
        const r = [];
        for (let o = 0; o < n; o++)
          r.push(s.readFloat()), r.push(s.readFloat()), r.push(s.readFloat());
        e.setAttribute("position", new g(r, 3));
      } else if (s.id === le)
        this.readFaceArray(s, i);
      else if (s.id === ce) {
        const n = s.readWord();
        this.debugMessage("   UV: " + n);
        const r = [];
        for (let o = 0; o < n; o++)
          r.push(s.readFloat()), r.push(s.readFloat());
        e.setAttribute("uv", new g(r, 2));
      } else if (s.id === ge) {
        this.debugMessage("   Transformation Matrix (TODO)");
        const n = [];
        for (let d = 0; d < 12; d++)
          n[d] = s.readFloat();
        const r = new M();
        r.elements[0] = n[0], r.elements[1] = n[6], r.elements[2] = n[3], r.elements[3] = n[9], r.elements[4] = n[2], r.elements[5] = n[8], r.elements[6] = n[5], r.elements[7] = n[11], r.elements[8] = n[1], r.elements[9] = n[7], r.elements[10] = n[4], r.elements[11] = n[10], r.elements[12] = 0, r.elements[13] = 0, r.elements[14] = 0, r.elements[15] = 1, r.transpose();
        const o = new M();
        o.copy(r).invert(), e.applyMatrix4(o), r.decompose(i.position, i.quaternion, i.scale);
      } else
        this.debugMessage("   Unknown mesh chunk: " + s.hexId);
      s = t.readChunk();
    }
    return e.computeVertexNormals(), i;
  }
  /**
   * Read face array data chunk.
   *
   * @private
   * @param {Chunk} chunk - Chunk in use.
   * @param {Mesh} mesh - Mesh to be filled with the data read.
   */
  readFaceArray(t, s) {
    const e = t.readWord();
    this.debugMessage("   Faces: " + e);
    const a = [];
    for (let r = 0; r < e; ++r)
      a.push(t.readWord(), t.readWord(), t.readWord()), t.readWord();
    s.geometry.setIndex(a);
    let i = 0, n = 0;
    for (; !t.endOfChunk; ) {
      const r = t.readChunk();
      if (r.id === ue) {
        this.debugMessage("      Material Group");
        const o = this.readMaterialGroup(r), d = o.index.length * 3;
        s.geometry.addGroup(n, d, i), n += d, i++;
        const u = this.materials[o.name];
        Array.isArray(s.material) === !1 && (s.material = []), u !== void 0 && s.material.push(u);
      } else
        this.debugMessage("      Unknown face array chunk: " + r.hexId);
    }
    s.material.length === 1 && (s.material = s.material[0]);
  }
  /**
   * Read texture map data chunk.
   *
   * @private
   * @param {Chunk} chunk - Chunk in use.
   * @param {string} path - Path for external resources.
   * @return {Texture} Texture read from this data chunk.
   */
  readMap(t, s) {
    let e = t.readChunk(), a = {};
    const i = new _(this.manager);
    for (i.setPath(this.resourcePath || s).setCrossOrigin(this.crossOrigin); e; ) {
      if (e.id === te) {
        const n = e.readString();
        a = i.load(n), this.debugMessage("      File: " + s + n);
      } else e.id === re ? (a.offset.x = e.readFloat(), this.debugMessage("      OffsetX: " + a.offset.x)) : e.id === ne ? (a.offset.y = e.readFloat(), this.debugMessage("      OffsetY: " + a.offset.y)) : e.id === ae ? (a.repeat.x = e.readFloat(), this.debugMessage("      RepeatX: " + a.repeat.x)) : e.id === ie ? (a.repeat.y = e.readFloat(), this.debugMessage("      RepeatY: " + a.repeat.y)) : this.debugMessage("      Unknown map chunk: " + e.hexId);
      e = t.readChunk();
    }
    return a;
  }
  /**
   * Read material group data chunk.
   *
   * @private
   * @param {Chunk} chunk - Chunk in use.
   * @return {Object} Object with name and index of the object.
   */
  readMaterialGroup(t) {
    const s = t.readString(), e = t.readWord();
    this.debugMessage("         Name: " + s), this.debugMessage("         Faces: " + e);
    const a = [];
    for (let i = 0; i < e; ++i)
      a.push(t.readWord());
    return { name: s, index: a };
  }
  /**
   * Read a color value.
   *
   * @private
   * @param {Chunk} chunk - Chunk.
   * @return {Color} Color value read.
   */
  readColor(t) {
    const s = t.readChunk(), e = new w();
    if (s.id === R || s.id === P) {
      const a = s.readByte(), i = s.readByte(), n = s.readByte();
      e.setRGB(a / 255, i / 255, n / 255), this.debugMessage("      Color: " + e.r + ", " + e.g + ", " + e.b);
    } else if (s.id === D || s.id === U) {
      const a = s.readFloat(), i = s.readFloat(), n = s.readFloat();
      e.setRGB(a, i, n), this.debugMessage("      Color: " + e.r + ", " + e.g + ", " + e.b);
    } else
      this.debugMessage("      Unknown color chunk: " + s.hexId);
    return e;
  }
  /**
   * Read percentage value.
   *
   * @private
   * @param {Chunk} chunk - Chunk to read data from.
   * @return {number} Data read from the dataview.
   */
  readPercentage(t) {
    const s = t.readChunk();
    switch (s.id) {
      case N:
        return s.readShort() / 100;
      case W:
        return s.readFloat();
      default:
        return this.debugMessage("      Unknown percentage chunk: " + s.hexId), 0;
    }
  }
  /**
   * Print debug message to the console.
   *
   * Is controlled by a flag to show or hide debug messages.
   *
   * @private
   * @param {Object} message - Debug message to print to the console.
   */
  debugMessage(t) {
    this.debug && console.log(t);
  }
}
class l {
  /**
   * Create a new chunk
   *
   * @private
   * @param {DataView} data - DataView to read from.
   * @param {number} position - In data.
   * @param {Function} debugMessage - Logging callback.
   */
  constructor(t, s, e) {
    this.data = t, this.offset = s, this.position = s, this.debugMessage = e, this.debugMessage instanceof Function && (this.debugMessage = function() {
    }), this.id = this.readWord(), this.size = this.readDWord(), this.end = this.offset + this.size, this.end > t.byteLength && this.debugMessage("Bad chunk size for chunk at " + s);
  }
  /**
   * Reads a sub cchunk.
   *
   * @private
   * @return {Chunk | null} next sub chunk.
   */
  readChunk() {
    if (this.endOfChunk)
      return null;
    try {
      const t = new l(this.data, this.position, this.debugMessage);
      return this.position += t.size, t;
    } catch {
      return this.debugMessage("Unable to read chunk at " + this.position), null;
    }
  }
  /**
   * Returns the ID of this chunk as Hex
   *
   * @private
   * @return {string} hex-string of id
   */
  get hexId() {
    return this.id.toString(16);
  }
  get endOfChunk() {
    return this.position >= this.end;
  }
  /**
   * Read byte value.
   *
   * @private
   * @return {number} Data read from the dataview.
   */
  readByte() {
    const t = this.data.getUint8(this.position, !0);
    return this.position += 1, t;
  }
  /**
   * Read 32 bit float value.
   *
   * @private
   * @return {number} Data read from the dataview.
   */
  readFloat() {
    try {
      const t = this.data.getFloat32(this.position, !0);
      return this.position += 4, t;
    } catch (t) {
      return this.debugMessage(t + " " + this.position + " " + this.data.byteLength), 0;
    }
  }
  /**
   * Read 32 bit signed integer value.
   *
   * @private
   * @return {number} Data read from the dataview.
   */
  readInt() {
    const t = this.data.getInt32(this.position, !0);
    return this.position += 4, t;
  }
  /**
   * Read 16 bit signed integer value.
   *
   * @private
   * @return {number} Data read from the dataview.
   */
  readShort() {
    const t = this.data.getInt16(this.position, !0);
    return this.position += 2, t;
  }
  /**
   * Read 64 bit unsigned integer value.
   *
   * @private
   * @return {number} Data read from the dataview.
   */
  readDWord() {
    const t = this.data.getUint32(this.position, !0);
    return this.position += 4, t;
  }
  /**
   * Read 32 bit unsigned integer value.
   *
   * @private
   * @return {number} Data read from the dataview.
   */
  readWord() {
    const t = this.data.getUint16(this.position, !0);
    return this.position += 2, t;
  }
  /**
   * Read NULL terminated ASCII string value from chunk-pos.
   *
   * @private
   * @return {string} Data read from the dataview.
   */
  readString() {
    let t = "", s = this.readByte();
    for (; s; )
      t += String.fromCharCode(s), s = this.readByte();
    return t;
  }
}
const S = 19789, y = 15786, O = 49725, k = 2, D = 16, R = 17, P = 18, U = 19, N = 48, W = 49, L = 15677, v = 15678, B = 256, G = 45055, V = 40960, j = 40976, H = 40992, Y = 41008, X = 41024, z = 41040, q = 41089, J = 41091, K = 41093, Z = 41095, Q = 41472, $ = 41488, ee = 41520, se = 41476, te = 41728, ae = 41812, ie = 41814, re = 41816, ne = 41818, oe = 16384, de = 16640, he = 16656, le = 16672, ue = 16688, ce = 16704, ge = 16736;
function Ae(h, t = "") {
  return Me(h, { resourcePath: t }).object;
}
function Me(h, t = {}) {
  const s = [], e = [], a = new F();
  t.resourceResolver && a.setURLModifier((n) => E(n, t, e, s, "3ds", "3DS"));
  const i = new I(a).parse(h, t.resourcePath ?? "");
  return s.length && (i.userData.previewObjectUrls = s), {
    object: i,
    warnings: e
  };
}
export {
  Ae as load3dsObject,
  Me as load3dsObjectWithWarnings
};
