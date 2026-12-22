function Q(t, e) {
  for (var n = 0; n < e.length; n++) {
    const s = e[n];
    if (typeof s != "string" && !Array.isArray(s)) {
      for (const r in s)
        if (r !== "default" && !(r in t)) {
          const i = Object.getOwnPropertyDescriptor(s, r);
          i && Object.defineProperty(t, r, i.get ? i : {
            enumerable: !0,
            get: () => s[r]
          });
        }
    }
  }
  return Object.freeze(Object.defineProperty(t, Symbol.toStringTag, { value: "Module" }));
}
var v = {}, A = {};
(function(t) {
  const e = ":A-Za-z_\\u00C0-\\u00D6\\u00D8-\\u00F6\\u00F8-\\u02FF\\u0370-\\u037D\\u037F-\\u1FFF\\u200C-\\u200D\\u2070-\\u218F\\u2C00-\\u2FEF\\u3001-\\uD7FF\\uF900-\\uFDCF\\uFDF0-\\uFFFD", n = e + "\\-.\\d\\u00B7\\u0300-\\u036F\\u203F-\\u2040", s = "[" + e + "][" + n + "]*", r = new RegExp("^" + s + "$"), i = function(a, d) {
    const l = [];
    let c = d.exec(a);
    for (; c; ) {
      const g = [];
      g.startIndex = d.lastIndex - c[0].length;
      const E = c.length;
      for (let T = 0; T < E; T++)
        g.push(c[T]);
      l.push(g), c = d.exec(a);
    }
    return l;
  }, o = function(a) {
    const d = r.exec(a);
    return !(d === null || typeof d > "u");
  };
  t.isExist = function(a) {
    return typeof a < "u";
  }, t.isEmptyObject = function(a) {
    return Object.keys(a).length === 0;
  }, t.merge = function(a, d, l) {
    if (d) {
      const c = Object.keys(d), g = c.length;
      for (let E = 0; E < g; E++)
        l === "strict" ? a[c[E]] = [d[c[E]]] : a[c[E]] = d[c[E]];
    }
  }, t.getValue = function(a) {
    return t.isExist(a) ? a : "";
  };
  const f = [
    // '__proto__',
    // 'constructor',
    // 'prototype',
    "hasOwnProperty",
    "toString",
    "valueOf",
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__"
  ], u = ["__proto__", "constructor", "prototype"];
  t.isName = o, t.getAllMatches = i, t.nameRegexp = s, t.DANGEROUS_PROPERTY_NAMES = f, t.criticalProperties = u;
})(A);
const L = A, H = {
  allowBooleanAttributes: !1,
  //A tag can have attributes without any value
  unpairedTags: []
};
v.validate = function(t, e) {
  e = Object.assign({}, H, e);
  const n = [];
  let s = !1, r = !1;
  t[0] === "\uFEFF" && (t = t.substr(1));
  for (let i = 0; i < t.length; i++)
    if (t[i] === "<" && t[i + 1] === "?") {
      if (i += 2, i = M(t, i), i.err) return i;
    } else if (t[i] === "<") {
      let o = i;
      if (i++, t[i] === "!") {
        i = k(t, i);
        continue;
      } else {
        let f = !1;
        t[i] === "/" && (f = !0, i++);
        let u = "";
        for (; i < t.length && t[i] !== ">" && t[i] !== " " && t[i] !== "	" && t[i] !== `
` && t[i] !== "\r"; i++)
          u += t[i];
        if (u = u.trim(), u[u.length - 1] === "/" && (u = u.substring(0, u.length - 1), i--), !oe(u)) {
          let l;
          return u.trim().length === 0 ? l = "Invalid space after '<'." : l = "Tag '" + u + "' is an invalid name.", p("InvalidTag", l, N(t, i));
        }
        const a = te(t, i);
        if (a === !1)
          return p("InvalidAttr", "Attributes for '" + u + "' have open quote.", N(t, i));
        let d = a.value;
        if (i = a.index, d[d.length - 1] === "/") {
          const l = i - d.length;
          d = d.substring(0, d.length - 1);
          const c = U(d, e);
          if (c === !0)
            s = !0;
          else
            return p(c.err.code, c.err.msg, N(t, l + c.err.line));
        } else if (f)
          if (a.tagClosed) {
            if (d.trim().length > 0)
              return p("InvalidTag", "Closing tag '" + u + "' can't have attributes or invalid starting.", N(t, o));
            if (n.length === 0)
              return p("InvalidTag", "Closing tag '" + u + "' has not been opened.", N(t, o));
            {
              const l = n.pop();
              if (u !== l.tagName) {
                let c = N(t, l.tagStartPos);
                return p(
                  "InvalidTag",
                  "Expected closing tag '" + l.tagName + "' (opened in line " + c.line + ", col " + c.col + ") instead of closing tag '" + u + "'.",
                  N(t, o)
                );
              }
              n.length == 0 && (r = !0);
            }
          } else return p("InvalidTag", "Closing tag '" + u + "' doesn't have proper closing.", N(t, i));
        else {
          const l = U(d, e);
          if (l !== !0)
            return p(l.err.code, l.err.msg, N(t, i - d.length + l.err.line));
          if (r === !0)
            return p("InvalidXml", "Multiple possible root nodes found.", N(t, i));
          e.unpairedTags.indexOf(u) !== -1 || n.push({ tagName: u, tagStartPos: o }), s = !0;
        }
        for (i++; i < t.length; i++)
          if (t[i] === "<")
            if (t[i + 1] === "!") {
              i++, i = k(t, i);
              continue;
            } else if (t[i + 1] === "?") {
              if (i = M(t, ++i), i.err) return i;
            } else
              break;
          else if (t[i] === "&") {
            const l = re(t, i);
            if (l == -1)
              return p("InvalidChar", "char '&' is not expected.", N(t, i));
            i = l;
          } else if (r === !0 && !R(t[i]))
            return p("InvalidXml", "Extra text at the end", N(t, i));
        t[i] === "<" && i--;
      }
    } else {
      if (R(t[i]))
        continue;
      return p("InvalidChar", "char '" + t[i] + "' is not expected.", N(t, i));
    }
  if (s) {
    if (n.length == 1)
      return p("InvalidTag", "Unclosed tag '" + n[0].tagName + "'.", N(t, n[0].tagStartPos));
    if (n.length > 0)
      return p("InvalidXml", "Invalid '" + JSON.stringify(n.map((i) => i.tagName), null, 4).replace(/\r?\n/g, "") + "' found.", { line: 1, col: 1 });
  } else return p("InvalidXml", "Start tag expected.", 1);
  return !0;
};
function R(t) {
  return t === " " || t === "	" || t === `
` || t === "\r";
}
function M(t, e) {
  const n = e;
  for (; e < t.length; e++)
    if (t[e] == "?" || t[e] == " ") {
      const s = t.substr(n, e - n);
      if (e > 5 && s === "xml")
        return p("InvalidXml", "XML declaration allowed only at the start of the document.", N(t, e));
      if (t[e] == "?" && t[e + 1] == ">") {
        e++;
        break;
      } else
        continue;
    }
  return e;
}
function k(t, e) {
  if (t.length > e + 5 && t[e + 1] === "-" && t[e + 2] === "-") {
    for (e += 3; e < t.length; e++)
      if (t[e] === "-" && t[e + 1] === "-" && t[e + 2] === ">") {
        e += 2;
        break;
      }
  } else if (t.length > e + 8 && t[e + 1] === "D" && t[e + 2] === "O" && t[e + 3] === "C" && t[e + 4] === "T" && t[e + 5] === "Y" && t[e + 6] === "P" && t[e + 7] === "E") {
    let n = 1;
    for (e += 8; e < t.length; e++)
      if (t[e] === "<")
        n++;
      else if (t[e] === ">" && (n--, n === 0))
        break;
  } else if (t.length > e + 9 && t[e + 1] === "[" && t[e + 2] === "C" && t[e + 3] === "D" && t[e + 4] === "A" && t[e + 5] === "T" && t[e + 6] === "A" && t[e + 7] === "[") {
    for (e += 8; e < t.length; e++)
      if (t[e] === "]" && t[e + 1] === "]" && t[e + 2] === ">") {
        e += 2;
        break;
      }
  }
  return e;
}
const D = '"', ee = "'";
function te(t, e) {
  let n = "", s = "", r = !1;
  for (; e < t.length; e++) {
    if (t[e] === D || t[e] === ee)
      s === "" ? s = t[e] : s !== t[e] || (s = "");
    else if (t[e] === ">" && s === "") {
      r = !0;
      break;
    }
    n += t[e];
  }
  return s !== "" ? !1 : {
    value: n,
    index: e,
    tagClosed: r
  };
}
const ne = new RegExp(`(\\s*)([^\\s=]+)(\\s*=)?(\\s*(['"])(([\\s\\S])*?)\\5)?`, "g");
function U(t, e) {
  const n = L.getAllMatches(t, ne), s = {};
  for (let r = 0; r < n.length; r++) {
    if (n[r][1].length === 0)
      return p("InvalidAttr", "Attribute '" + n[r][2] + "' has no space in starting.", P(n[r]));
    if (n[r][3] !== void 0 && n[r][4] === void 0)
      return p("InvalidAttr", "Attribute '" + n[r][2] + "' is without value.", P(n[r]));
    if (n[r][3] === void 0 && !e.allowBooleanAttributes)
      return p("InvalidAttr", "boolean attribute '" + n[r][2] + "' is not allowed.", P(n[r]));
    const i = n[r][2];
    if (!ie(i))
      return p("InvalidAttr", "Attribute '" + i + "' is an invalid name.", P(n[r]));
    if (!s.hasOwnProperty(i))
      s[i] = 1;
    else
      return p("InvalidAttr", "Attribute '" + i + "' is repeated.", P(n[r]));
  }
  return !0;
}
function se(t, e) {
  let n = /\d/;
  for (t[e] === "x" && (e++, n = /[\da-fA-F]/); e < t.length; e++) {
    if (t[e] === ";")
      return e;
    if (!t[e].match(n))
      break;
  }
  return -1;
}
function re(t, e) {
  if (e++, t[e] === ";")
    return -1;
  if (t[e] === "#")
    return e++, se(t, e);
  let n = 0;
  for (; e < t.length; e++, n++)
    if (!(t[e].match(/\w/) && n < 20)) {
      if (t[e] === ";")
        break;
      return -1;
    }
  return e;
}
function p(t, e, n) {
  return {
    err: {
      code: t,
      msg: e,
      line: n.line || n,
      col: n.col
    }
  };
}
function ie(t) {
  return L.isName(t);
}
function oe(t) {
  return L.isName(t);
}
function N(t, e) {
  const n = t.substring(0, e).split(/\r?\n/);
  return {
    line: n.length,
    // column number is last line's length + 1, because column numbering starts at 1:
    col: n[n.length - 1].length + 1
  };
}
function P(t) {
  return t.startIndex + t[1].length;
}
var F = {};
const { DANGEROUS_PROPERTY_NAMES: X, criticalProperties: ue } = A, Y = (t) => X.includes(t) ? "__" + t : t, z = {
  preserveOrder: !1,
  attributeNamePrefix: "@_",
  attributesGroupName: !1,
  textNodeName: "#text",
  ignoreAttributes: !0,
  removeNSPrefix: !1,
  // remove NS from tag name or attribute name if true
  allowBooleanAttributes: !1,
  //a tag can have attributes without any value
  //ignoreRootElement : false,
  parseTagValue: !0,
  parseAttributeValue: !1,
  trimValues: !0,
  //Trim string values of tag and attributes
  cdataPropName: !1,
  numberParseOptions: {
    hex: !0,
    leadingZeros: !0,
    eNotation: !0
  },
  tagValueProcessor: function(t, e) {
    return e;
  },
  attributeValueProcessor: function(t, e) {
    return e;
  },
  stopNodes: [],
  //nested tags will not be parsed even for errors
  alwaysCreateTextNode: !1,
  isArray: () => !1,
  commentPropName: !1,
  unpairedTags: [],
  processEntities: !0,
  htmlEntities: !1,
  ignoreDeclaration: !1,
  ignorePiTags: !1,
  transformTagName: !1,
  transformAttributeName: !1,
  updateTag: function(t, e, n) {
    return t;
  },
  // skipEmptyListItem: false
  captureMetaData: !1,
  maxNestedTags: 100,
  strictReservedNames: !0,
  onDangerousProperty: Y
};
function ae(t, e) {
  if (typeof t != "string")
    return;
  const n = t.toLowerCase();
  if (X.some((s) => n === s.toLowerCase()))
    throw new Error(
      `[SECURITY] Invalid ${e}: "${t}" is a reserved JavaScript keyword that could cause prototype pollution`
    );
  if (ue.some((s) => n === s.toLowerCase()))
    throw new Error(
      `[SECURITY] Invalid ${e}: "${t}" is a reserved JavaScript keyword that could cause prototype pollution`
    );
}
function Z(t) {
  return typeof t == "boolean" ? {
    enabled: t,
    // true or false
    maxEntitySize: 1e4,
    maxExpansionDepth: 10,
    maxTotalExpansions: 1e3,
    maxExpandedLength: 1e5,
    allowedTags: null,
    tagFilter: null
  } : typeof t == "object" && t !== null ? {
    enabled: t.enabled !== !1,
    maxEntitySize: Math.max(1, t.maxEntitySize ?? 1e4),
    maxExpansionDepth: Math.max(1, t.maxExpansionDepth ?? 1e4),
    maxTotalExpansions: Math.max(1, t.maxTotalExpansions ?? 1 / 0),
    maxExpandedLength: Math.max(1, t.maxExpandedLength ?? 1e5),
    maxEntityCount: Math.max(1, t.maxEntityCount ?? 1e3),
    allowedTags: t.allowedTags ?? null,
    tagFilter: t.tagFilter ?? null
  } : Z(!0);
}
const fe = function(t) {
  const e = Object.assign({}, z, t), n = [
    { value: e.attributeNamePrefix, name: "attributeNamePrefix" },
    { value: e.attributesGroupName, name: "attributesGroupName" },
    { value: e.textNodeName, name: "textNodeName" },
    { value: e.cdataPropName, name: "cdataPropName" },
    { value: e.commentPropName, name: "commentPropName" }
  ];
  for (const { value: s, name: r } of n)
    s && ae(s, r);
  return e.onDangerousProperty === null && (e.onDangerousProperty = Y), e.processEntities = Z(e.processEntities), e;
};
F.buildOptions = fe;
F.defaultOptions = z;
class le {
  constructor(e) {
    this.tagname = e, this.child = [], this[":@"] = {};
  }
  add(e, n) {
    e === "__proto__" && (e = "#__proto__"), this.child.push({ [e]: n });
  }
  addChild(e) {
    e.tagname === "__proto__" && (e.tagname = "#__proto__"), e[":@"] && Object.keys(e[":@"]).length > 0 ? this.child.push({ [e.tagname]: e.child, ":@": e[":@"] }) : this.child.push({ [e.tagname]: e.child });
  }
}
var de = le;
const J = A;
let ce = class {
  constructor(e) {
    this.suppressValidationErr = !e, this.options = e || {};
  }
  readDocType(e, n) {
    const s = /* @__PURE__ */ Object.create(null);
    let r = 0;
    if (e[n + 3] === "O" && e[n + 4] === "C" && e[n + 5] === "T" && e[n + 6] === "Y" && e[n + 7] === "P" && e[n + 8] === "E") {
      n = n + 9;
      let i = 1, o = !1, f = !1, u = "";
      for (; n < e.length; n++)
        if (e[n] === "<" && !f) {
          if (o && w(e, "!ENTITY", n)) {
            n += 7;
            let a, d;
            if ([a, d, n] = this.readEntityExp(e, n + 1, this.suppressValidationErr), d.indexOf("&") === -1) {
              if (this.options.enabled !== !1 && this.options.maxEntityCount != null && r >= this.options.maxEntityCount)
                throw new Error(
                  `Entity count (${r + 1}) exceeds maximum allowed (${this.options.maxEntityCount})`
                );
              const l = a.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
              s[a] = {
                regx: RegExp(`&${l};`, "g"),
                val: d
              }, r++;
            }
          } else if (o && w(e, "!ELEMENT", n)) {
            n += 8;
            const { index: a } = this.readElementExp(e, n + 1);
            n = a;
          } else if (o && w(e, "!ATTLIST", n))
            n += 8;
          else if (o && w(e, "!NOTATION", n)) {
            n += 9;
            const { index: a } = this.readNotationExp(e, n + 1, this.suppressValidationErr);
            n = a;
          } else if (w(e, "!--", n))
            f = !0;
          else
            throw new Error("Invalid DOCTYPE");
          i++, u = "";
        } else if (e[n] === ">") {
          if (f ? e[n - 1] === "-" && e[n - 2] === "-" && (f = !1, i--) : i--, i === 0)
            break;
        } else e[n] === "[" ? o = !0 : u += e[n];
      if (i !== 0)
        throw new Error("Unclosed DOCTYPE");
    } else
      throw new Error("Invalid Tag instead of DOCTYPE");
    return { entities: s, i: n };
  }
  readEntityExp(e, n) {
    n = b(e, n);
    let s = "";
    for (; n < e.length && !/\s/.test(e[n]) && e[n] !== '"' && e[n] !== "'"; )
      s += e[n], n++;
    if (O(s), n = b(e, n), !this.suppressValidationErr) {
      if (e.substring(n, n + 6).toUpperCase() === "SYSTEM")
        throw new Error("External entities are not supported");
      if (e[n] === "%")
        throw new Error("Parameter entities are not supported");
    }
    let r = "";
    if ([n, r] = this.readIdentifierVal(e, n, "entity"), this.options.enabled !== !1 && this.options.maxEntitySize != null && r.length > this.options.maxEntitySize)
      throw new Error(
        `Entity "${s}" size (${r.length}) exceeds maximum allowed size (${this.options.maxEntitySize})`
      );
    return n--, [s, r, n];
  }
  readNotationExp(e, n) {
    n = b(e, n);
    let s = "";
    for (; n < e.length && !/\s/.test(e[n]); )
      s += e[n], n++;
    !this.suppressValidationErr && O(s), n = b(e, n);
    const r = e.substring(n, n + 6).toUpperCase();
    if (!this.suppressValidationErr && r !== "SYSTEM" && r !== "PUBLIC")
      throw new Error(`Expected SYSTEM or PUBLIC, found "${r}"`);
    n += r.length, n = b(e, n);
    let i = null, o = null;
    if (r === "PUBLIC")
      [n, i] = this.readIdentifierVal(e, n, "publicIdentifier"), n = b(e, n), (e[n] === '"' || e[n] === "'") && ([n, o] = this.readIdentifierVal(e, n, "systemIdentifier"));
    else if (r === "SYSTEM" && ([n, o] = this.readIdentifierVal(e, n, "systemIdentifier"), !this.suppressValidationErr && !o))
      throw new Error("Missing mandatory system identifier for SYSTEM notation");
    return { notationName: s, publicIdentifier: i, systemIdentifier: o, index: --n };
  }
  readIdentifierVal(e, n, s) {
    let r = "";
    const i = e[n];
    if (i !== '"' && i !== "'")
      throw new Error(`Expected quoted string, found "${i}"`);
    for (n++; n < e.length && e[n] !== i; )
      r += e[n], n++;
    if (e[n] !== i)
      throw new Error(`Unterminated ${s} value`);
    return n++, [n, r];
  }
  readElementExp(e, n) {
    n = b(e, n);
    let s = "";
    for (; n < e.length && !/\s/.test(e[n]); )
      s += e[n], n++;
    if (!this.suppressValidationErr && !J.isName(s))
      throw new Error(`Invalid element name: "${s}"`);
    n = b(e, n);
    let r = "";
    if (e[n] === "E" && w(e, "MPTY", n))
      n += 4;
    else if (e[n] === "A" && w(e, "NY", n))
      n += 2;
    else if (e[n] === "(") {
      for (n++; n < e.length && e[n] !== ")"; )
        r += e[n], n++;
      if (e[n] !== ")")
        throw new Error("Unterminated content model");
    } else if (!this.suppressValidationErr)
      throw new Error(`Invalid Element Expression, found "${e[n]}"`);
    return {
      elementName: s,
      contentModel: r.trim(),
      index: n
    };
  }
  readAttlistExp(e, n) {
    n = b(e, n);
    let s = "";
    for (; n < e.length && !/\s/.test(e[n]); )
      s += e[n], n++;
    O(s), n = b(e, n);
    let r = "";
    for (; n < e.length && !/\s/.test(e[n]); )
      r += e[n], n++;
    if (!O(r))
      throw new Error(`Invalid attribute name: "${r}"`);
    n = b(e, n);
    let i = "";
    if (e.substring(n, n + 8).toUpperCase() === "NOTATION") {
      if (i = "NOTATION", n += 8, n = b(e, n), e[n] !== "(")
        throw new Error(`Expected '(', found "${e[n]}"`);
      n++;
      let f = [];
      for (; n < e.length && e[n] !== ")"; ) {
        let u = "";
        for (; n < e.length && e[n] !== "|" && e[n] !== ")"; )
          u += e[n], n++;
        if (u = u.trim(), !O(u))
          throw new Error(`Invalid notation name: "${u}"`);
        f.push(u), e[n] === "|" && (n++, n = b(e, n));
      }
      if (e[n] !== ")")
        throw new Error("Unterminated list of notations");
      n++, i += " (" + f.join("|") + ")";
    } else {
      for (; n < e.length && !/\s/.test(e[n]); )
        i += e[n], n++;
      const f = ["CDATA", "ID", "IDREF", "IDREFS", "ENTITY", "ENTITIES", "NMTOKEN", "NMTOKENS"];
      if (!this.suppressValidationErr && !f.includes(i.toUpperCase()))
        throw new Error(`Invalid attribute type: "${i}"`);
    }
    n = b(e, n);
    let o = "";
    return e.substring(n, n + 8).toUpperCase() === "#REQUIRED" ? (o = "#REQUIRED", n += 8) : e.substring(n, n + 7).toUpperCase() === "#IMPLIED" ? (o = "#IMPLIED", n += 7) : [n, o] = this.readIdentifierVal(e, n, "ATTLIST"), {
      elementName: s,
      attributeName: r,
      attributeType: i,
      defaultValue: o,
      index: n
    };
  }
};
const b = (t, e) => {
  for (; e < t.length && /\s/.test(t[e]); )
    e++;
  return e;
};
function w(t, e, n) {
  for (let s = 0; s < e.length; s++)
    if (e[s] !== t[n + s + 1]) return !1;
  return !0;
}
function O(t) {
  if (J.isName(t))
    return t;
  throw new Error(`Invalid entity name ${t}`);
}
var he = ce;
const pe = /^[-+]?0x[a-fA-F0-9]+$/, ge = /^([\-\+])?(0*)([0-9]*(\.[0-9]*)?)$/, Ee = {
  hex: !0,
  // oct: false,
  leadingZeros: !0,
  decimalPoint: ".",
  eNotation: !0
  //skipLike: /regex/
};
function Ne(t, e = {}) {
  if (e = Object.assign({}, Ee, e), !t || typeof t != "string") return t;
  let n = t.trim();
  if (e.skipLike !== void 0 && e.skipLike.test(n)) return t;
  if (t === "0") return 0;
  if (e.hex && pe.test(n))
    return Te(n, 16);
  if (n.search(/[eE]/) !== -1) {
    const s = n.match(/^([-\+])?(0*)([0-9]*(\.[0-9]*)?[eE][-\+]?[0-9]+)$/);
    if (s) {
      if (e.leadingZeros)
        n = (s[1] || "") + s[3];
      else if (!(s[2] === "0" && s[3][0] === ".")) return t;
      return e.eNotation ? Number(n) : t;
    } else
      return t;
  } else {
    const s = ge.exec(n);
    if (s) {
      const r = s[1], i = s[2];
      let o = be(s[3]);
      if (!e.leadingZeros && i.length > 0 && r && n[2] !== ".") return t;
      if (!e.leadingZeros && i.length > 0 && !r && n[1] !== ".") return t;
      if (e.leadingZeros && i === t) return 0;
      {
        const f = Number(n), u = "" + f;
        return u.search(/[eE]/) !== -1 ? e.eNotation ? f : t : n.indexOf(".") !== -1 ? u === "0" && o === "" || u === o || r && u === "-" + o ? f : t : i ? o === u || r + o === u ? f : t : n === u || n === r + u ? f : t;
      }
    } else
      return t;
  }
}
function be(t) {
  return t && t.indexOf(".") !== -1 && (t = t.replace(/0+$/, ""), t === "." ? t = "0" : t[0] === "." ? t = "0" + t : t[t.length - 1] === "." && (t = t.substr(0, t.length - 1))), t;
}
function Te(t, e) {
  if (parseInt) return parseInt(t, e);
  if (Number.parseInt) return Number.parseInt(t, e);
  if (window && window.parseInt) return window.parseInt(t, e);
  throw new Error("parseInt, Number.parseInt, window.parseInt are not supported");
}
var ye = Ne;
function we(t) {
  return typeof t == "function" ? t : Array.isArray(t) ? (e) => {
    for (const n of t)
      if (typeof n == "string" && e === n || n instanceof RegExp && n.test(e))
        return !0;
  } : () => !1;
}
var W = we;
const C = A, I = de, me = he, xe = ye, Ie = W;
let Pe = class {
  constructor(e) {
    if (this.options = e, this.currentNode = null, this.tagsNodeStack = [], this.docTypeEntities = {}, this.lastEntities = {
      apos: { regex: /&(apos|#39|#x27);/g, val: "'" },
      gt: { regex: /&(gt|#62|#x3E);/g, val: ">" },
      lt: { regex: /&(lt|#60|#x3C);/g, val: "<" },
      quot: { regex: /&(quot|#34|#x22);/g, val: '"' }
    }, this.ampEntity = { regex: /&(amp|#38|#x26);/g, val: "&" }, this.htmlEntities = {
      space: { regex: /&(nbsp|#160);/g, val: " " },
      // "lt" : { regex: /&(lt|#60);/g, val: "<" },
      // "gt" : { regex: /&(gt|#62);/g, val: ">" },
      // "amp" : { regex: /&(amp|#38);/g, val: "&" },
      // "quot" : { regex: /&(quot|#34);/g, val: "\"" },
      // "apos" : { regex: /&(apos|#39);/g, val: "'" },
      cent: { regex: /&(cent|#162);/g, val: "¢" },
      pound: { regex: /&(pound|#163);/g, val: "£" },
      yen: { regex: /&(yen|#165);/g, val: "¥" },
      euro: { regex: /&(euro|#8364);/g, val: "€" },
      copyright: { regex: /&(copy|#169);/g, val: "©" },
      reg: { regex: /&(reg|#174);/g, val: "®" },
      inr: { regex: /&(inr|#8377);/g, val: "₹" },
      num_dec: { regex: /&#([0-9]{1,7});/g, val: (n, s) => B(s, 10, "&#") },
      num_hex: { regex: /&#x([0-9a-fA-F]{1,6});/g, val: (n, s) => B(s, 16, "&#x") }
    }, this.addExternalEntities = Oe, this.parseXml = _e, this.parseTextData = Ae, this.resolveNameSpace = Ce, this.buildAttributesMap = $e, this.isItStopNode = Fe, this.replaceEntitiesValue = ve, this.readStopNodeData = Me, this.saveTextToParentTag = Le, this.addChild = Ve, this.ignoreAttributesFn = Ie(this.options.ignoreAttributes), this.entityExpansionCount = 0, this.currentExpandedLength = 0, this.options.stopNodes && this.options.stopNodes.length > 0) {
      this.stopNodesExact = /* @__PURE__ */ new Set(), this.stopNodesWildcard = /* @__PURE__ */ new Set();
      for (let n = 0; n < this.options.stopNodes.length; n++) {
        const s = this.options.stopNodes[n];
        typeof s == "string" && (s.startsWith("*.") ? this.stopNodesWildcard.add(s.substring(2)) : this.stopNodesExact.add(s));
      }
    }
  }
};
function Oe(t) {
  const e = Object.keys(t);
  for (let n = 0; n < e.length; n++) {
    const s = e[n], r = s.replace(/[.\-+*:]/g, "\\.");
    this.lastEntities[s] = {
      regex: new RegExp("&" + r + ";", "g"),
      val: t[s]
    };
  }
}
function Ae(t, e, n, s, r, i, o) {
  if (t !== void 0 && (this.options.trimValues && !s && (t = t.trim()), t.length > 0)) {
    o || (t = this.replaceEntitiesValue(t, e, n));
    const f = this.options.tagValueProcessor(e, t, n, r, i);
    return f == null ? t : typeof f != typeof t || f !== t ? f : this.options.trimValues ? _(t, this.options.parseTagValue, this.options.numberParseOptions) : t.trim() === t ? _(t, this.options.parseTagValue, this.options.numberParseOptions) : t;
  }
}
function Ce(t) {
  if (this.options.removeNSPrefix) {
    const e = t.split(":"), n = t.charAt(0) === "/" ? "/" : "";
    if (e[0] === "xmlns")
      return "";
    e.length === 2 && (t = n + e[1]);
  }
  return t;
}
const Se = new RegExp(`([^\\s=]+)\\s*(=\\s*(['"])([\\s\\S]*?)\\3)?`, "gm");
function $e(t, e, n) {
  if (this.options.ignoreAttributes !== !0 && typeof t == "string") {
    const s = C.getAllMatches(t, Se), r = s.length, i = {};
    for (let o = 0; o < r; o++) {
      const f = this.resolveNameSpace(s[o][1]);
      if (this.ignoreAttributesFn(f, e))
        continue;
      let u = s[o][4], a = this.options.attributeNamePrefix + f;
      if (f.length)
        if (this.options.transformAttributeName && (a = this.options.transformAttributeName(a)), a = ke(a, this.options), u !== void 0) {
          this.options.trimValues && (u = u.trim()), u = this.replaceEntitiesValue(u, n, e);
          const d = this.options.attributeValueProcessor(f, u, e);
          d == null ? i[a] = u : typeof d != typeof u || d !== u ? i[a] = d : i[a] = _(
            u,
            this.options.parseAttributeValue,
            this.options.numberParseOptions
          );
        } else this.options.allowBooleanAttributes && (i[a] = !0);
    }
    if (!Object.keys(i).length)
      return;
    if (this.options.attributesGroupName) {
      const o = {};
      return o[this.options.attributesGroupName] = i, o;
    }
    return i;
  }
}
const _e = function(t) {
  t = t.replace(/\r\n?/g, `
`);
  const e = new I("!xml");
  let n = e, s = "", r = "";
  this.entityExpansionCount = 0, this.currentExpandedLength = 0;
  const i = new me(this.options.processEntities);
  for (let o = 0; o < t.length; o++)
    if (t[o] === "<")
      if (t[o + 1] === "/") {
        const u = m(t, ">", o, "Closing Tag is not closed.");
        let a = t.substring(o + 2, u).trim();
        if (this.options.removeNSPrefix) {
          const c = a.indexOf(":");
          c !== -1 && (a = a.substr(c + 1));
        }
        this.options.transformTagName && (a = this.options.transformTagName(a)), n && (s = this.saveTextToParentTag(s, n, r));
        const d = r.substring(r.lastIndexOf(".") + 1);
        if (a && this.options.unpairedTags.indexOf(a) !== -1)
          throw new Error(`Unpaired tag can not be used as closing tag: </${a}>`);
        let l = 0;
        d && this.options.unpairedTags.indexOf(d) !== -1 ? (l = r.lastIndexOf(".", r.lastIndexOf(".") - 1), this.tagsNodeStack.pop()) : l = r.lastIndexOf("."), r = r.substring(0, l), n = this.tagsNodeStack.pop(), s = "", o = u;
      } else if (t[o + 1] === "?") {
        let u = $(t, o, !1, "?>");
        if (!u) throw new Error("Pi Tag is not closed.");
        if (s = this.saveTextToParentTag(s, n, r), !(this.options.ignoreDeclaration && u.tagName === "?xml" || this.options.ignorePiTags)) {
          const a = new I(u.tagName);
          a.add(this.options.textNodeName, ""), u.tagName !== u.tagExp && u.attrExpPresent && (a[":@"] = this.buildAttributesMap(u.tagExp, r, u.tagName)), this.addChild(n, a, r, o);
        }
        o = u.closeIndex + 1;
      } else if (t.substr(o + 1, 3) === "!--") {
        const u = m(t, "-->", o + 4, "Comment is not closed.");
        if (this.options.commentPropName) {
          const a = t.substring(o + 4, u - 2);
          s = this.saveTextToParentTag(s, n, r), n.add(this.options.commentPropName, [{ [this.options.textNodeName]: a }]);
        }
        o = u;
      } else if (t.substr(o + 1, 2) === "!D") {
        const u = i.readDocType(t, o);
        this.docTypeEntities = u.entities, o = u.i;
      } else if (t.substr(o + 1, 2) === "![") {
        const u = m(t, "]]>", o, "CDATA is not closed.") - 2, a = t.substring(o + 9, u);
        s = this.saveTextToParentTag(s, n, r);
        let d = this.parseTextData(a, n.tagname, r, !0, !1, !0, !0);
        d == null && (d = ""), this.options.cdataPropName ? n.add(this.options.cdataPropName, [{ [this.options.textNodeName]: a }]) : n.add(this.options.textNodeName, d), o = u + 2;
      } else {
        let u = $(t, o, this.options.removeNSPrefix), a = u.tagName;
        const d = u.rawTagName;
        let l = u.tagExp, c = u.attrExpPresent, g = u.closeIndex;
        if (this.options.transformTagName) {
          const h = this.options.transformTagName(a);
          l === a && (l = h), a = h;
        }
        if (this.options.strictReservedNames && (a === this.options.commentPropName || a === this.options.cdataPropName || a === this.options.textNodeName || a === this.options.attributesGroupName))
          throw new Error(`Invalid tag name: ${a}`);
        n && s && n.tagname !== "!xml" && (s = this.saveTextToParentTag(s, n, r, !1));
        const E = n;
        E && this.options.unpairedTags.indexOf(E.tagname) !== -1 && (n = this.tagsNodeStack.pop(), r = r.substring(0, r.lastIndexOf("."))), a !== e.tagname && (r += r ? "." + a : a);
        const T = o;
        if (this.isItStopNode(this.stopNodesExact, this.stopNodesWildcard, r, a)) {
          let h = "";
          if (l.length > 0 && l.lastIndexOf("/") === l.length - 1)
            a[a.length - 1] === "/" ? (a = a.substr(0, a.length - 1), r = r.substr(0, r.length - 1), l = a) : l = l.substr(0, l.length - 1), o = u.closeIndex;
          else if (this.options.unpairedTags.indexOf(a) !== -1)
            o = u.closeIndex;
          else {
            const S = this.readStopNodeData(t, d, g + 1);
            if (!S) throw new Error(`Unexpected end of ${d}`);
            o = S.i, h = S.tagContent;
          }
          const x = new I(a);
          a !== l && c && (x[":@"] = this.buildAttributesMap(l, r, a)), h && (h = this.parseTextData(h, a, r, !0, c, !0, !0)), r = r.substr(0, r.lastIndexOf(".")), x.add(this.options.textNodeName, h), this.addChild(n, x, r, T);
        } else {
          if (l.length > 0 && l.lastIndexOf("/") === l.length - 1) {
            if (a[a.length - 1] === "/" ? (a = a.substr(0, a.length - 1), r = r.substr(0, r.length - 1), l = a) : l = l.substr(0, l.length - 1), this.options.transformTagName) {
              const x = this.options.transformTagName(a);
              l === a && (l = x), a = x;
            }
            const h = new I(a);
            a !== l && c && (h[":@"] = this.buildAttributesMap(l, r, a)), this.addChild(n, h, r, T), r = r.substr(0, r.lastIndexOf("."));
          } else if (this.options.unpairedTags.indexOf(a) !== -1) {
            const h = new I(a);
            a !== l && c && (h[":@"] = this.buildAttributesMap(l, r)), this.addChild(n, h, r, T), r = r.substr(0, r.lastIndexOf(".")), o = u.closeIndex;
            continue;
          } else {
            const h = new I(a);
            if (this.tagsNodeStack.length > this.options.maxNestedTags)
              throw new Error("Maximum nested tags exceeded");
            this.tagsNodeStack.push(n), a !== l && c && (h[":@"] = this.buildAttributesMap(l, r, a)), this.addChild(n, h, r), n = h;
          }
          s = "", o = g;
        }
      }
    else
      s += t[o];
  return e.child;
};
function Ve(t, e, n, s) {
  this.options.captureMetaData || (s = void 0);
  const r = this.options.updateTag(e.tagname, n, e[":@"]);
  r === !1 || (typeof r == "string" && (e.tagname = r), t.addChild(e, s));
}
const ve = function(t, e, n) {
  if (t.indexOf("&") === -1)
    return t;
  const s = this.options.processEntities;
  if (!s.enabled || s.allowedTags && !s.allowedTags.includes(e) || s.tagFilter && !s.tagFilter(e, n))
    return t;
  for (let r in this.docTypeEntities) {
    const i = this.docTypeEntities[r], o = t.match(i.regx);
    if (o) {
      if (this.entityExpansionCount += o.length, s.maxTotalExpansions && this.entityExpansionCount > s.maxTotalExpansions)
        throw new Error(
          `Entity expansion limit exceeded: ${this.entityExpansionCount} > ${s.maxTotalExpansions}`
        );
      const f = t.length;
      if (t = t.replace(i.regx, i.val), s.maxExpandedLength && (this.currentExpandedLength += t.length - f, this.currentExpandedLength > s.maxExpandedLength))
        throw new Error(
          `Total expanded content size exceeded: ${this.currentExpandedLength} > ${s.maxExpandedLength}`
        );
    }
  }
  if (t.indexOf("&") === -1) return t;
  for (const r of Object.keys(this.lastEntities)) {
    const i = this.lastEntities[r], o = t.match(i.regex);
    if (o && (this.entityExpansionCount += o.length, s.maxTotalExpansions && this.entityExpansionCount > s.maxTotalExpansions))
      throw new Error(
        `Entity expansion limit exceeded: ${this.entityExpansionCount} > ${s.maxTotalExpansions}`
      );
    t = t.replace(i.regex, i.val);
  }
  if (t.indexOf("&") === -1) return t;
  if (this.options.htmlEntities)
    for (const r of Object.keys(this.htmlEntities)) {
      const i = this.htmlEntities[r], o = t.match(i.regex);
      if (o && (this.entityExpansionCount += o.length, s.maxTotalExpansions && this.entityExpansionCount > s.maxTotalExpansions))
        throw new Error(
          `Entity expansion limit exceeded: ${this.entityExpansionCount} > ${s.maxTotalExpansions}`
        );
      t = t.replace(i.regex, i.val);
    }
  return t = t.replace(this.ampEntity.regex, this.ampEntity.val), t;
};
function Le(t, e, n, s) {
  return t && (s === void 0 && (s = e.child.length === 0), t = this.parseTextData(
    t,
    e.tagname,
    n,
    !1,
    e[":@"] ? Object.keys(e[":@"]).length !== 0 : !1,
    s
  ), t !== void 0 && t !== "" && e.add(this.options.textNodeName, t), t = ""), t;
}
function Fe(t, e, n, s) {
  return !!(e && e.has(s) || t && t.has(n));
}
function Re(t, e, n = ">") {
  let s, r = "";
  for (let i = e; i < t.length; i++) {
    let o = t[i];
    if (s)
      o === s && (s = "");
    else if (o === '"' || o === "'")
      s = o;
    else if (o === n[0])
      if (n[1]) {
        if (t[i + 1] === n[1])
          return {
            data: r,
            index: i
          };
      } else
        return {
          data: r,
          index: i
        };
    else o === "	" && (o = " ");
    r += o;
  }
}
function m(t, e, n, s) {
  const r = t.indexOf(e, n);
  if (r === -1)
    throw new Error(s);
  return r + e.length - 1;
}
function $(t, e, n, s = ">") {
  const r = Re(t, e + 1, s);
  if (!r) return;
  let i = r.data;
  const o = r.index, f = i.search(/\s/);
  let u = i, a = !0;
  f !== -1 && (u = i.substring(0, f), i = i.substring(f + 1).trimStart());
  const d = u;
  if (n) {
    const l = u.indexOf(":");
    l !== -1 && (u = u.substr(l + 1), a = u !== r.data.substr(l + 1));
  }
  return {
    tagName: u,
    tagExp: i,
    closeIndex: o,
    attrExpPresent: a,
    rawTagName: d
  };
}
function Me(t, e, n) {
  const s = n;
  let r = 1;
  for (; n < t.length; n++)
    if (t[n] === "<")
      if (t[n + 1] === "/") {
        const i = m(t, ">", n, `${e} is not closed`);
        if (t.substring(n + 2, i).trim() === e && (r--, r === 0))
          return {
            tagContent: t.substring(s, n),
            i
          };
        n = i;
      } else if (t[n + 1] === "?")
        n = m(t, "?>", n + 1, "StopNode is not closed.");
      else if (t.substr(n + 1, 3) === "!--")
        n = m(t, "-->", n + 3, "StopNode is not closed.");
      else if (t.substr(n + 1, 2) === "![")
        n = m(t, "]]>", n, "StopNode is not closed.") - 2;
      else {
        const i = $(t, n, ">");
        i && ((i && i.tagName) === e && i.tagExp[i.tagExp.length - 1] !== "/" && r++, n = i.closeIndex);
      }
}
function _(t, e, n) {
  if (e && typeof t == "string") {
    const s = t.trim();
    return s === "true" ? !0 : s === "false" ? !1 : xe(t, n);
  } else
    return C.isExist(t) ? t : "";
}
function B(t, e, n) {
  const s = Number.parseInt(t, e);
  return s >= 0 && s <= 1114111 ? String.fromCodePoint(s) : n + t + ";";
}
function ke(t, e) {
  if (C.criticalProperties.includes(t))
    throw new Error(`[SECURITY] Invalid name: "${t}" is a reserved JavaScript keyword that could cause prototype pollution`);
  return C.DANGEROUS_PROPERTY_NAMES.includes(t) ? e.onDangerousProperty(t) : t;
}
var Ue = Pe, q = {};
function Be(t, e) {
  return j(t, e);
}
function j(t, e, n) {
  let s;
  const r = {};
  for (let i = 0; i < t.length; i++) {
    const o = t[i], f = Ge(o);
    let u = "";
    if (n === void 0 ? u = f : u = n + "." + f, f === e.textNodeName)
      s === void 0 ? s = o[f] : s += "" + o[f];
    else {
      if (f === void 0)
        continue;
      if (o[f]) {
        let a = j(o[f], e, u);
        const d = Ye(a, e);
        o[":@"] ? Xe(a, o[":@"], u, e) : Object.keys(a).length === 1 && a[e.textNodeName] !== void 0 && !e.alwaysCreateTextNode ? a = a[e.textNodeName] : Object.keys(a).length === 0 && (e.alwaysCreateTextNode ? a[e.textNodeName] = "" : a = ""), r[f] !== void 0 && r.hasOwnProperty(f) ? (Array.isArray(r[f]) || (r[f] = [r[f]]), r[f].push(a)) : e.isArray(f, u, d) ? r[f] = [a] : r[f] = a;
      }
    }
  }
  return typeof s == "string" ? s.length > 0 && (r[e.textNodeName] = s) : s !== void 0 && (r[e.textNodeName] = s), r;
}
function Ge(t) {
  const e = Object.keys(t);
  for (let n = 0; n < e.length; n++) {
    const s = e[n];
    if (s !== ":@") return s;
  }
}
function Xe(t, e, n, s) {
  if (e) {
    const r = Object.keys(e), i = r.length;
    for (let o = 0; o < i; o++) {
      const f = r[o];
      s.isArray(f, n + "." + f, !0, !0) ? t[f] = [e[f]] : t[f] = e[f];
    }
  }
}
function Ye(t, e) {
  const { textNodeName: n } = e, s = Object.keys(t).length;
  return !!(s === 0 || s === 1 && (t[n] || typeof t[n] == "boolean" || t[n] === 0));
}
q.prettify = Be;
const { buildOptions: ze } = F, Ze = Ue, { prettify: Je } = q, We = v;
let qe = class {
  constructor(e) {
    this.externalEntities = {}, this.options = ze(e);
  }
  /**
   * Parse XML dats to JS object 
   * @param {string|Buffer} xmlData 
   * @param {boolean|Object} validationOption 
   */
  parse(e, n) {
    if (typeof e != "string") if (e.toString)
      e = e.toString();
    else
      throw new Error("XML data is accepted in String or Bytes[] form.");
    if (n) {
      n === !0 && (n = {});
      const i = We.validate(e, n);
      if (i !== !0)
        throw Error(`${i.err.msg}:${i.err.line}:${i.err.col}`);
    }
    const s = new Ze(this.options);
    s.addExternalEntities(this.externalEntities);
    const r = s.parseXml(e);
    return this.options.preserveOrder || r === void 0 ? r : Je(r, this.options);
  }
  /**
   * Add Entity which is not by default supported by this library
   * @param {string} key 
   * @param {string} value 
   */
  addEntity(e, n) {
    if (n.indexOf("&") !== -1)
      throw new Error("Entity value can't have '&'");
    if (e.indexOf("&") !== -1 || e.indexOf(";") !== -1)
      throw new Error("An entity must be set without '&' and ';'. Eg. use '#xD' for '&#xD;'");
    if (n === "&")
      throw new Error("An entity with value '&' is not permitted");
    this.externalEntities[e] = n;
  }
};
var je = qe;
const Ke = `
`;
function Qe(t, e) {
  let n = "";
  return e.format && e.indentBy.length > 0 && (n = Ke), K(t, e, "", n);
}
function K(t, e, n, s) {
  let r = "", i = !1;
  if (!Array.isArray(t)) {
    if (t != null) {
      let o = t.toString();
      return o = V(o, e), o;
    }
    return "";
  }
  for (let o = 0; o < t.length; o++) {
    const f = t[o], u = He(f);
    if (u === void 0) continue;
    let a = "";
    if (n.length === 0 ? a = u : a = `${n}.${u}`, u === e.textNodeName) {
      let E = f[u];
      De(a, e) || (E = e.tagValueProcessor(u, E), E = V(E, e)), i && (r += s), r += E, i = !1;
      continue;
    } else if (u === e.cdataPropName) {
      i && (r += s), r += `<![CDATA[${f[u][0][e.textNodeName]}]]>`, i = !1;
      continue;
    } else if (u === e.commentPropName) {
      r += s + `<!--${f[u][0][e.textNodeName]}-->`, i = !0;
      continue;
    } else if (u[0] === "?") {
      const E = G(f[":@"], e), T = u === "?xml" ? "" : s;
      let h = f[u][0][e.textNodeName];
      h = h.length !== 0 ? " " + h : "", r += T + `<${u}${h}${E}?>`, i = !0;
      continue;
    }
    let d = s;
    d !== "" && (d += e.indentBy);
    const l = G(f[":@"], e), c = s + `<${u}${l}`, g = K(f[u], e, a, d);
    e.unpairedTags.indexOf(u) !== -1 ? e.suppressUnpairedNode ? r += c + ">" : r += c + "/>" : (!g || g.length === 0) && e.suppressEmptyNode ? r += c + "/>" : g && g.endsWith(">") ? r += c + `>${g}${s}</${u}>` : (r += c + ">", g && s !== "" && (g.includes("/>") || g.includes("</")) ? r += s + e.indentBy + g + s : r += g, r += `</${u}>`), i = !0;
  }
  return r;
}
function He(t) {
  const e = Object.keys(t);
  for (let n = 0; n < e.length; n++) {
    const s = e[n];
    if (Object.prototype.hasOwnProperty.call(t, s) && s !== ":@")
      return s;
  }
}
function G(t, e) {
  let n = "";
  if (t && !e.ignoreAttributes)
    for (let s in t) {
      if (!Object.prototype.hasOwnProperty.call(t, s)) continue;
      let r = e.attributeValueProcessor(s, t[s]);
      r = V(r, e), r === !0 && e.suppressBooleanAttributes ? n += ` ${s.substr(e.attributeNamePrefix.length)}` : n += ` ${s.substr(e.attributeNamePrefix.length)}="${r}"`;
    }
  return n;
}
function De(t, e) {
  t = t.substr(0, t.length - e.textNodeName.length - 1);
  let n = t.substr(t.lastIndexOf(".") + 1);
  for (let s in e.stopNodes)
    if (e.stopNodes[s] === t || e.stopNodes[s] === "*." + n) return !0;
  return !1;
}
function V(t, e) {
  if (t && t.length > 0 && e.processEntities)
    for (let n = 0; n < e.entities.length; n++) {
      const s = e.entities[n];
      t = t.replace(s.regex, s.val);
    }
  return t;
}
var et = Qe;
const tt = et, nt = W, st = {
  attributeNamePrefix: "@_",
  attributesGroupName: !1,
  textNodeName: "#text",
  ignoreAttributes: !0,
  cdataPropName: !1,
  format: !1,
  indentBy: "  ",
  suppressEmptyNode: !1,
  suppressUnpairedNode: !0,
  suppressBooleanAttributes: !0,
  tagValueProcessor: function(t, e) {
    return e;
  },
  attributeValueProcessor: function(t, e) {
    return e;
  },
  preserveOrder: !1,
  commentPropName: !1,
  unpairedTags: [],
  entities: [
    { regex: new RegExp("&", "g"), val: "&amp;" },
    //it must be on top
    { regex: new RegExp(">", "g"), val: "&gt;" },
    { regex: new RegExp("<", "g"), val: "&lt;" },
    { regex: new RegExp("'", "g"), val: "&apos;" },
    { regex: new RegExp('"', "g"), val: "&quot;" }
  ],
  processEntities: !0,
  stopNodes: [],
  // transformTagName: false,
  // transformAttributeName: false,
  oneListGroup: !1
};
function y(t) {
  this.options = Object.assign({}, st, t), this.options.ignoreAttributes === !0 || this.options.attributesGroupName ? this.isAttribute = function() {
    return !1;
  } : (this.ignoreAttributesFn = nt(this.options.ignoreAttributes), this.attrPrefixLen = this.options.attributeNamePrefix.length, this.isAttribute = ot), this.processTextOrObjNode = rt, this.options.format ? (this.indentate = it, this.tagEndChar = `>
`, this.newLine = `
`) : (this.indentate = function() {
    return "";
  }, this.tagEndChar = ">", this.newLine = "");
}
y.prototype.build = function(t) {
  return this.options.preserveOrder ? tt(t, this.options) : (Array.isArray(t) && this.options.arrayNodeName && this.options.arrayNodeName.length > 1 && (t = {
    [this.options.arrayNodeName]: t
  }), this.j2x(t, 0, []).val);
};
y.prototype.j2x = function(t, e, n) {
  let s = "", r = "";
  const i = n.join(".");
  for (let o in t)
    if (Object.prototype.hasOwnProperty.call(t, o))
      if (typeof t[o] > "u")
        this.isAttribute(o) && (r += "");
      else if (t[o] === null)
        this.isAttribute(o) || o === this.options.cdataPropName ? r += "" : o[0] === "?" ? r += this.indentate(e) + "<" + o + "?" + this.tagEndChar : r += this.indentate(e) + "<" + o + "/" + this.tagEndChar;
      else if (t[o] instanceof Date)
        r += this.buildTextValNode(t[o], o, "", e);
      else if (typeof t[o] != "object") {
        const f = this.isAttribute(o);
        if (f && !this.ignoreAttributesFn(f, i))
          s += this.buildAttrPairStr(f, "" + t[o]);
        else if (!f)
          if (o === this.options.textNodeName) {
            let u = this.options.tagValueProcessor(o, "" + t[o]);
            r += this.replaceEntitiesValue(u);
          } else
            r += this.buildTextValNode(t[o], o, "", e);
      } else if (Array.isArray(t[o])) {
        const f = t[o].length;
        let u = "", a = "";
        for (let d = 0; d < f; d++) {
          const l = t[o][d];
          if (!(typeof l > "u")) if (l === null)
            o[0] === "?" ? r += this.indentate(e) + "<" + o + "?" + this.tagEndChar : r += this.indentate(e) + "<" + o + "/" + this.tagEndChar;
          else if (typeof l == "object")
            if (this.options.oneListGroup) {
              const c = this.j2x(l, e + 1, n.concat(o));
              u += c.val, this.options.attributesGroupName && l.hasOwnProperty(this.options.attributesGroupName) && (a += c.attrStr);
            } else
              u += this.processTextOrObjNode(l, o, e, n);
          else if (this.options.oneListGroup) {
            let c = this.options.tagValueProcessor(o, l);
            c = this.replaceEntitiesValue(c), u += c;
          } else
            u += this.buildTextValNode(l, o, "", e);
        }
        this.options.oneListGroup && (u = this.buildObjectNode(u, o, a, e)), r += u;
      } else if (this.options.attributesGroupName && o === this.options.attributesGroupName) {
        const f = Object.keys(t[o]), u = f.length;
        for (let a = 0; a < u; a++)
          s += this.buildAttrPairStr(f[a], "" + t[o][f[a]]);
      } else
        r += this.processTextOrObjNode(t[o], o, e, n);
  return { attrStr: s, val: r };
};
y.prototype.buildAttrPairStr = function(t, e) {
  return e = this.options.attributeValueProcessor(t, "" + e), e = this.replaceEntitiesValue(e), this.options.suppressBooleanAttributes && e === "true" ? " " + t : " " + t + '="' + e + '"';
};
function rt(t, e, n, s) {
  const r = this.j2x(t, n + 1, s.concat(e));
  return t[this.options.textNodeName] !== void 0 && Object.keys(t).length === 1 ? this.buildTextValNode(t[this.options.textNodeName], e, r.attrStr, n) : this.buildObjectNode(r.val, e, r.attrStr, n);
}
y.prototype.buildObjectNode = function(t, e, n, s) {
  if (t === "")
    return e[0] === "?" ? this.indentate(s) + "<" + e + n + "?" + this.tagEndChar : this.indentate(s) + "<" + e + n + this.closeTag(e) + this.tagEndChar;
  {
    let r = "</" + e + this.tagEndChar, i = "";
    return e[0] === "?" && (i = "?", r = ""), (n || n === "") && t.indexOf("<") === -1 ? this.indentate(s) + "<" + e + n + i + ">" + t + r : this.options.commentPropName !== !1 && e === this.options.commentPropName && i.length === 0 ? this.indentate(s) + `<!--${t}-->` + this.newLine : this.indentate(s) + "<" + e + n + i + this.tagEndChar + t + this.indentate(s) + r;
  }
};
y.prototype.closeTag = function(t) {
  let e = "";
  return this.options.unpairedTags.indexOf(t) !== -1 ? this.options.suppressUnpairedNode || (e = "/") : this.options.suppressEmptyNode ? e = "/" : e = `></${t}`, e;
};
y.prototype.buildTextValNode = function(t, e, n, s) {
  if (this.options.cdataPropName !== !1 && e === this.options.cdataPropName)
    return this.indentate(s) + `<![CDATA[${t}]]>` + this.newLine;
  if (this.options.commentPropName !== !1 && e === this.options.commentPropName)
    return this.indentate(s) + `<!--${t}-->` + this.newLine;
  if (e[0] === "?")
    return this.indentate(s) + "<" + e + n + "?" + this.tagEndChar;
  {
    let r = this.options.tagValueProcessor(e, t);
    return r = this.replaceEntitiesValue(r), r === "" ? this.indentate(s) + "<" + e + n + this.closeTag(e) + this.tagEndChar : this.indentate(s) + "<" + e + n + ">" + r + "</" + e + this.tagEndChar;
  }
};
y.prototype.replaceEntitiesValue = function(t) {
  if (t && t.length > 0 && this.options.processEntities)
    for (let e = 0; e < this.options.entities.length; e++) {
      const n = this.options.entities[e];
      t = t.replace(n.regex, n.val);
    }
  return t;
};
function it(t) {
  return this.options.indentBy.repeat(t);
}
function ot(t) {
  return t.startsWith(this.options.attributeNamePrefix) && t !== this.options.textNodeName ? t.substr(this.attrPrefixLen) : !1;
}
var ut = y;
const at = v, ft = je, lt = ut;
var dt = {
  XMLParser: ft,
  XMLValidator: at,
  XMLBuilder: lt
};
const gt = /* @__PURE__ */ Q({
  __proto__: null
}, [dt]);
export {
  gt as f
};
