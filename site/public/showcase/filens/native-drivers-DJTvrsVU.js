import { n as M, d as at } from "./showcase-e-PYSXXG.js";
import { P as ot } from "./find-controls-DvkkQScU.js";
import { c as W, r as lt } from "./text-source-BKNk5t4p.js";
function ht(r) {
  const t = { lines: [] };
  let e = 0;
  for (const i of r.replace(/^\uFEFF/, "").split(/\r?\n/)) {
    const n = /^\s*\[(ti|ar|al|offset):([^\]]*)\]\s*$/i.exec(i);
    if (n) {
      const l = n[1].toLowerCase(), u = n[2].trim();
      l === "offset" ? /^[+-]?\d+$/.test(u) && Number.isFinite(Number(u)) && (e = Number(u) / 1e3) : t[l === "ti" ? "title" : l === "ar" ? "artist" : "album"] = u;
      continue;
    }
    const a = [];
    let h = i.trimStart(), o;
    for (; o = /^\[(\d{1,5}):([0-5]\d)(?:[.:](\d{1,3}))?\]/.exec(h); )
      a.push(Number(o[1]) * 60 + Number(o[2]) + +`0.${o[3] ?? "0"}`), h = h.slice(o[0].length);
    h = h.replace(/<\d{1,5}:[0-5]\d(?:[.:]\d{1,3})?>/g, "").trim();
    for (const l of a) t.lines.push({ time: l, text: h });
  }
  t.lines.sort((i, n) => i.time - n.time);
  const s = [];
  for (const i of t.lines) {
    const n = s[s.length - 1], a = i.time - e;
    n?.time === a ? i.text && !n.text.split(`
`).includes(i.text) && (n.text = [n.text, i.text].filter(Boolean).join(`
`)) : s.push({ time: a, text: i.text });
  }
  return t.lines = s, t;
}
function ct(r, t) {
  let e = 0, s = r.length;
  for (; e < s; ) {
    const i = e + s >>> 1;
    r[i].time <= t ? e = i + 1 : s = i;
  }
  return e - 1;
}
const q = 2 * 1024 * 1024, dt = 20 * 1024 * 1024;
class ut {
  constructor(t, e, s, i) {
    this.media = t, this.context = e, this.options = s, this.signal = i;
    const n = /^zh\b/i.test(document.documentElement.lang);
    this.labels = n ? {
      now: "正在聆听",
      play: "播放",
      pause: "暂停",
      lyrics: "歌词",
      importLyrics: "导入 LRC",
      cover: "更换封面",
      empty: "让每一句，都有回响",
      hint: "导入 LRC 歌词，随音乐同步显示",
      invalid: "未找到有效的 LRC 时间标签，请检查歌词文件。",
      failed: "无法读取歌词，请重试。",
      tooLarge: "歌词文件过大（最多 2 MB）。",
      imageFailed: "无法显示封面，请选择其他图片。",
      coverLarge: "封面文件过大（最多 20 MB）。",
      repeat: "单曲循环",
      speed: "播放速度",
      earlier: "歌词提前 0.5 秒",
      later: "歌词延后 0.5 秒",
      timing: "歌词偏移",
      ready: "歌词已载入，点击歌词可跳转",
      unavailable: "暂时无法播放，请使用下方播放控件重试。"
    } : {
      now: "NOW PLAYING",
      play: "Play",
      pause: "Pause",
      lyrics: "Lyrics",
      importLyrics: "Import LRC",
      cover: "Change cover",
      empty: "A little closer to the music",
      hint: "Import LRC lyrics to follow along",
      invalid: "No valid LRC timestamps found. Please check the lyrics file.",
      failed: "Unable to read lyrics. Try again.",
      tooLarge: "Lyrics file is too large (2 MB maximum).",
      imageFailed: "Unable to display this cover. Choose another image.",
      coverLarge: "Cover file is too large (20 MB maximum).",
      repeat: "Repeat track",
      speed: "Playback speed",
      earlier: "Lyrics 0.5 seconds earlier",
      later: "Lyrics 0.5 seconds later",
      timing: "Lyrics offset",
      ready: "Lyrics loaded. Click a line to seek.",
      unavailable: "Unable to play. Try the playback controls below."
    }, this.element.setAttribute("aria-label", this.labels.now);
    const a = y("div", "pptxv-audio-body"), h = y("div", "pptxv-audio-album"), o = y("div", "pptxv-audio-placeholder");
    o.setAttribute("aria-hidden", "true"), o.append(y("span", "", "♫")), this.play = this.button(this.labels.play, "", "pptxv-audio-play", async () => {
      if (!t.paused) t.pause();
      else
        try {
          await t.play();
        } catch {
          i.aborted || (this.status.textContent = this.labels.unavailable);
        }
    }), this.artwork.append(o, this.play), this.play.dataset.previewControls = "";
    const l = y("p", "pptxv-audio-eyebrow", this.labels.now);
    h.append(this.artwork, l, this.title, this.details), h.append(this.fileButton(this.labels.cover, "image/*", "pptxv-audio-cover-input", async (v) => {
      if (v.size > dt) {
        this.status.textContent = this.labels.coverLarge;
        return;
      }
      this.setCover(v, 4);
    }));
    const u = y("div", "pptxv-audio-lyric-panel"), c = y("div", "pptxv-audio-lyric-header");
    c.append(y("h3", "", this.labels.lyrics), this.fileButton(
      this.labels.importLyrics,
      ".lrc,text/plain",
      "pptxv-audio-lrc-input",
      async (v) => {
        const x = ++this.lyricsRevision;
        try {
          const L = await this.readLyrics(v);
          !i.aborted && x === this.lyricsRevision && this.setLyrics(L, !0);
        } catch (L) {
          !i.aborted && x === this.lyricsRevision && this.showLyricsError(L);
        }
      }
    )), this.lyricList.tabIndex = 0, this.lyricList.setAttribute("role", "region"), this.lyricList.setAttribute("aria-label", this.labels.lyrics), this.status.setAttribute("role", "status"), this.timing = y("div", "pptxv-audio-timing"), this.timing.dataset.previewControls = "";
    const d = y("output", "", "0.0s");
    d.setAttribute("aria-label", this.labels.timing);
    const p = (v) => {
      this.delay = Math.round((this.delay + v) * 10) / 10, d.textContent = `${this.delay > 0 ? "+" : ""}${this.delay.toFixed(1)}s`, this.sync();
    };
    this.timing.append(
      this.button(this.labels.earlier, "−0.5s", "", () => p(-0.5)),
      d,
      this.button(this.labels.later, "+0.5s", "", () => p(0.5))
    ), this.timing.hidden = !0, u.append(c, this.lyricList, this.timing, this.status), a.append(h, u);
    const f = y("div", "pptxv-audio-footer");
    f.dataset.previewControls = "";
    const b = y("div", "pptxv-audio-extras"), m = this.button(this.labels.repeat, "↻", "pptxv-audio-repeat", () => {
      t.loop = !t.loop, m.setAttribute("aria-pressed", String(t.loop));
    });
    m.setAttribute("aria-pressed", "false");
    const w = y("select", "pptxv-audio-speed");
    w.setAttribute("aria-label", this.labels.speed);
    for (const v of [0.5, 0.75, 1, 1.25, 1.5, 2]) {
      const x = y("option", "", `${v}×`);
      x.value = String(v), x.selected = v === 1, w.append(x);
    }
    w.addEventListener("change", () => {
      t.playbackRate = Number(w.value);
    }, { signal: i }), b.append(m, w), f.append(t, b), this.element.append(a, f), this.updateMetadata(), this.showEmpty(), s.audio?.lyrics !== void 0 && this.setLyrics(s.audio.lyrics), s.audio?.cover !== void 0 && this.setCover(s.audio.cover, 3);
    for (const v of ["timeupdate", "seeking", "seeked", "loadedmetadata", "play", "pause", "ended"])
      t.addEventListener(v, () => this.sync(), { signal: i });
    this.sync();
  }
  element = y("section", "pptxv-audio-player");
  artwork = y("div", "pptxv-audio-artwork");
  title = y("h2", "pptxv-audio-title");
  details = y("p", "pptxv-audio-details");
  lyricList = y("div", "pptxv-audio-lyrics");
  status = y("p", "pptxv-audio-status");
  play;
  timing;
  labels;
  lyrics = { lines: [] };
  lyricButtons = [];
  activeLine = -1;
  delay = 0;
  lyricsRevision = 0;
  coverRevision = 0;
  coverRank = 0;
  coverUrl = null;
  image = null;
  async loadCompanions() {
    if (!this.options.resourceResolver) return;
    const t = (this.context.descriptor.name ?? "").replace(/\\/g, "/").split(/[?#]/, 1)[0];
    if (!t) return;
    const e = t.replace(/\.[^/.]+$/, ""), s = e.slice(0, e.lastIndexOf("/") + 1), i = this.lyricsRevision;
    await Promise.allSettled([
      (async () => {
        if (this.options.audio?.lyrics !== void 0) return;
        const n = await this.resolve([`${e}.lrc`], "lyrics");
        if (n === void 0 || this.signal.aborted || i !== this.lyricsRevision) return;
        const a = await this.readLyrics(n);
        !this.signal.aborted && i === this.lyricsRevision && this.setLyrics(a);
      })().catch((n) => {
        !this.signal.aborted && i === this.lyricsRevision && this.showLyricsError(n);
      }),
      (async () => {
        if (this.options.audio?.cover !== void 0) return;
        const n = await this.resolve([
          `${e}.jpg`,
          `${e}.png`,
          `${e}.webp`,
          `${s}cover.jpg`,
          `${s}cover.png`,
          `${s}folder.jpg`
        ], "cover");
        n !== void 0 && !this.signal.aborted && this.setCover(n, 2);
      })()
    ]);
  }
  setCover(t, e = 1) {
    if (this.signal.aborted || e < this.coverRank) return;
    this.coverRank = e;
    const s = ++this.coverRevision;
    this.revokeCover();
    const i = y("img", "pptxv-native-audio-cover");
    if (i.alt = `${this.options.audio?.title ?? this.context.descriptor.name ?? "Audio"} — cover`, i.addEventListener("error", () => {
      s === this.coverRevision && (this.revokeCover(), this.coverRank = 0, e >= 3 && (this.status.textContent = this.labels.imageFailed));
    }, { once: !0, signal: this.signal }), typeof t == "string") i.src = t;
    else {
      const n = t instanceof Blob ? t : new Blob([X(t)]);
      this.coverUrl = URL.createObjectURL(n), i.src = this.coverUrl;
    }
    this.image = i, this.artwork.prepend(i);
  }
  destroy() {
    this.revokeCover(), this.element.remove();
  }
  revokeCover() {
    this.image?.removeAttribute("src"), this.image?.remove(), this.image = null, this.coverUrl && URL.revokeObjectURL(this.coverUrl), this.coverUrl = null;
  }
  updateMetadata() {
    const t = this.options.audio;
    this.title.textContent = t?.title || this.lyrics.title || this.context.descriptor.name || "Audio";
    const e = [t?.artist || this.lyrics.artist, t?.album || this.lyrics.album].filter(Boolean);
    this.details.textContent = e.join(" · ") || (this.context.route?.sourceFormat ?? this.context.descriptor.extension ?? "Audio").toUpperCase();
  }
  setLyrics(t, e = !1) {
    const s = ht(t);
    if (!s.lines.some((i) => i.text) || s.lines.length > 1e4) {
      this.status.textContent = this.labels.invalid;
      return;
    }
    this.lyrics = s, this.activeLine = -1, this.delay = 0, this.timing.querySelector("output").textContent = "0.0s", this.updateMetadata(), this.lyricButtons = s.lines.map((i) => {
      const n = this.button("", i.text || "♪", "pptxv-audio-lyric", () => {
        !Number.isFinite(this.media.duration) || this.media.duration <= 0 || (this.media.currentTime = Math.min(this.media.duration, Math.max(0, i.time + this.delay)), this.sync());
      });
      return n.dataset.time = String(i.time), n;
    }), this.lyricList.replaceChildren(...this.lyricButtons), this.lyricList.classList.remove("is-empty"), this.timing.hidden = !1, this.status.textContent = e ? this.labels.ready : "", this.sync();
  }
  showEmpty() {
    this.lyricList.classList.add("is-empty");
    const t = y("span", "pptxv-audio-empty-icon", "≋");
    t.setAttribute("aria-hidden", "true"), this.lyricList.append(t, y("p", "", this.labels.empty), y("small", "", this.labels.hint));
  }
  sync() {
    this.element.classList.toggle("is-playing", !this.media.paused && !this.media.ended);
    const t = !this.media.paused && !this.media.ended, e = t ? '<path d="M6 5h4v14H6zM14 5h4v14h-4z"/>' : '<path d="m8 5 11 7-11 7Z"/>';
    this.play.innerHTML = `<svg viewBox="0 0 24 24" width="22" height="22" fill="currentColor" aria-hidden="true">${e}</svg>`, this.play.setAttribute("aria-label", t ? this.labels.pause : this.labels.play), this.play.title = t ? this.labels.pause : this.labels.play;
    const s = ct(this.lyrics.lines, this.media.currentTime - this.delay);
    if (s === this.activeLine) return;
    const i = this.lyricButtons[this.activeLine];
    i?.classList.remove("is-active"), i?.removeAttribute("aria-current"), this.activeLine = s;
    const n = this.lyricButtons[s];
    if (n) {
      n.classList.add("is-active"), n.setAttribute("aria-current", "true");
      const a = n.offsetTop - (this.lyricList.clientHeight - n.clientHeight) / 2, h = typeof matchMedia == "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
      this.lyricList.scrollTo?.({ top: Math.max(0, a), behavior: h ? "auto" : "smooth" });
    }
  }
  button(t, e, s, i) {
    const n = y("button", s, e);
    return n.type = "button", t && (n.setAttribute("aria-label", t), n.title = t), n.addEventListener("click", i, { signal: this.signal }), n;
  }
  fileButton(t, e, s, i) {
    const n = y("span", "pptxv-audio-file");
    n.dataset.previewControls = "";
    const a = y("input", s);
    return a.type = "file", a.accept = e, a.hidden = !0, a.setAttribute("aria-label", t), a.addEventListener("change", () => {
      const h = a.files?.[0];
      a.value = "", h && i(h);
    }, { signal: this.signal }), n.append(this.button(t, t, "pptxv-audio-import", () => a.click()), a), n;
  }
  async resolve(t, e) {
    for (const s of t) {
      if (this.signal.aborted) return;
      const i = await this.options.resourceResolver({
        family: "audio",
        sourceFormat: this.context.route?.sourceFormat ?? this.context.descriptor.extension,
        source: s,
        name: s.split("/").pop(),
        relation: e
      });
      if (i != null)
        if (typeof i == "object" && !(i instanceof Blob) && !(i instanceof ArrayBuffer) && !ArrayBuffer.isView(i)) {
          if (i.source !== void 0) return i.source;
        } else return i;
    }
  }
  async readLyrics(t) {
    let e;
    if (typeof t == "string") {
      const s = await fetch(t, { signal: this.signal });
      if (!s.ok) throw new Error(this.labels.failed);
      if (Number(s.headers.get("Content-Length")) > q) throw new Error(this.labels.tooLarge);
      e = await s.blob();
    } else e = t instanceof Blob ? t : new Blob([X(t)]);
    if (e.size > q) throw new Error(this.labels.tooLarge);
    return typeof e.text == "function" ? e.text() : new Promise((s, i) => {
      const n = new FileReader();
      n.onload = () => s(String(n.result)), n.onerror = () => i(new Error(this.labels.failed)), n.readAsText(e);
    });
  }
  showLyricsError(t) {
    this.status.textContent = t instanceof Error && t.message === this.labels.tooLarge ? t.message : this.labels.failed;
  }
}
function y(r, t = "", e) {
  const s = document.createElement(r);
  return t && (s.className = t), e !== void 0 && (s.textContent = e), s;
}
function X(r) {
  const t = ArrayBuffer.isView(r) ? new Uint8Array(r.buffer, r.byteOffset, r.byteLength) : new Uint8Array(r);
  return new Uint8Array(t).buffer;
}
const F = 128, N = 18, z = 8e6;
class pt {
  constructor(t, e, s) {
    this.root = t, this.text = e, this.options = s, this.starts = new Uint32Array(s.lineCount);
    let i = 1;
    W(e, (o) => {
      this.starts[i++] = o;
    }), this.appendBlocks(0), this.shell.className = "pptxv-native-text-shell", this.shell.dataset.virtual = "true", this.shell.dataset.family = s.family, this.shell.dataset.wrap = String(s.wrap), this.content.className = "pptxv-text-window";
    for (const o of [this.before, this.after])
      o.className = "pptxv-text-spacer", o.setAttribute("aria-hidden", "true");
    this.shell.append(this.before, this.content, this.after), t.replaceChildren(this.shell);
    const n = document.createElement("pre");
    n.className = "pptxv-native-text", n.textContent = "0000000000", n.style.cssText = "position:absolute;visibility:hidden;min-width:0;width:max-content;padding:0;white-space:pre", t.append(n);
    const a = n.getBoundingClientRect();
    n.remove(), this.charWidth = a.width / 10 || this.charWidth, this.lineHeight = a.height || this.lineHeight, this.updateGutter(), this.viewportHeight = t.clientHeight, this.estimateHeights();
    const h = this.controller.signal;
    t.addEventListener("scroll", this.schedule, { passive: !0, signal: h }), t.addEventListener("pointerdown", () => {
      this.allSelected = !1;
    }, { signal: h }), t.addEventListener("keydown", (o) => {
      (o.ctrlKey || o.metaKey) && o.key.toLowerCase() === "a" ? (o.preventDefault(), o.stopPropagation(), this.allSelected = !0, this.selectVisible()) : !["Control", "Meta", "Shift"].includes(o.key) && !((o.ctrlKey || o.metaKey) && o.key.toLowerCase() === "c") && (this.allSelected = !1);
    }, { signal: h }), t.addEventListener("copy", (o) => {
      if (!o.clipboardData) return;
      const l = t.ownerDocument.getSelection(), u = l?.rangeCount ? l.getRangeAt(0) : void 0, c = u && this.selectionOffset(u.startContainer, u.startOffset), d = u && this.selectionOffset(u.endContainer, u.endOffset);
      (this.allSelected || c !== void 0 && d !== void 0 && d > c) && (o.preventDefault(), o.clipboardData.setData("text/plain", this.allSelected ? this.text.slice(0) : this.text.slice(c, d)));
    }, { signal: h }), t.ownerDocument.addEventListener("selectionchange", () => {
      if (!this.allSelected) return;
      const o = t.ownerDocument.getSelection(), l = o?.rangeCount ? o.getRangeAt(0) : void 0;
      this.allSelected = !!(l && l.startContainer === this.content && l.startOffset === 0 && l.endContainer === this.content && l.endOffset === this.content.childNodes.length);
    }, { signal: h }), typeof ResizeObserver < "u" && (this.observer = new ResizeObserver(this.schedule), this.observer.observe(t));
  }
  starts;
  blocks = [];
  prefix = [0];
  shell = document.createElement("div");
  before = document.createElement("div");
  content = document.createElement("div");
  after = document.createElement("div");
  mounted = /* @__PURE__ */ new Map();
  controller = new AbortController();
  observer;
  frame = null;
  width = 0;
  viewportHeight = 0;
  lineHeight = 20.15;
  charWidth = 7.8;
  gutterWidth = 0;
  widest = 1;
  allSelected = !1;
  destroyed = !1;
  anchor = 0;
  firstBlock = 0;
  compressed = !1;
  append(t) {
    let e = this.text.length;
    if (this.text = t, e === t.length) return this.starts.length;
    const s = this.root.scrollTop * this.scrollRatio(), i = s > 0 ? this.anchorOffset() : void 0;
    t.charCodeAt(e - 1) === 13 && t.charCodeAt(e) === 10 && (this.starts[this.starts.length - 1] = ++e);
    const n = W(t, void 0, e) - 1;
    if (n > 0) {
      const c = new Uint32Array(this.starts.length + n);
      c.set(this.starts);
      let d = this.starts.length;
      W(t, (p) => {
        c[d++] = p;
      }, e), this.starts = c;
    }
    const { firstLine: a } = this.blocks.pop(), h = this.blocks.length;
    this.appendBlocks(a);
    const o = this.mounted.get(h);
    o && (this.observer?.unobserve(o.body), o.body.remove(), this.mounted.delete(h));
    const l = this.updateGutter(), u = (this.root.clientWidth || 800) !== this.width;
    return this.estimateHeights(l || u ? 0 : h), this.root.scrollTop = s / this.scrollRatio(), (l || u) && i !== void 0 ? this.reveal(i, !0) : this.update(), this.starts.length;
  }
  appendBlocks(t) {
    for (let e = t; e < this.starts.length; e += F) {
      const s = Math.min(this.starts.length, e + F);
      this.blocks.push({ firstLine: e, lastLine: s, start: this.starts[e], end: this.starts[s] ?? this.text.length, height: 0 });
    }
  }
  updateGutter() {
    const t = Math.max(52, String(this.starts.length).length * this.charWidth + 15);
    return t === this.gutterWidth ? !1 : (this.gutterWidth = t, this.shell.style.setProperty("--pptxv-text-gutter-width", `${t}px`), !0);
  }
  views() {
    return [...this.mounted].sort(([t], [e]) => t - e).map(([, t]) => t);
  }
  rememberPosition() {
    this.destroyed || (this.anchor = this.anchorOffset());
  }
  anchorOffset() {
    const t = this.root.getBoundingClientRect().top;
    for (const { body: a } of this.views())
      for (const h of a.querySelectorAll(".pptxv-text-line")) {
        const o = h.getBoundingClientRect();
        if (o.height && o.bottom > t) return Number(h.dataset.textStart);
      }
    const e = this.logicalTop(), s = this.blockAt(e), i = this.blocks[s], n = i.firstLine + Math.floor((e - this.prefix[s]) / this.lineHeight);
    return this.starts[Math.min(i.lastLine - 1, n)];
  }
  reveal(t, e = !1) {
    const s = Math.max(0, _(this.starts, t) - 1), i = Math.floor(s / F);
    (!this.mounted.has(i) || e) && (this.root.scrollTop = (N + this.prefix[i]) / this.scrollRatio(), this.update()), e && this.alignLine(this.starts[s]), this.rememberPosition();
  }
  scrollBy(t, e = !1) {
    const s = this.root.scrollTop + t / this.scrollRatio();
    this.root.scrollTop = e && this.compressed ? Math.ceil(s) : s, this.compressed && this.positionContent();
  }
  alignLine(t) {
    const e = this.content.querySelector(`.pptxv-text-line[data-text-start="${t}"]`);
    e && this.scrollBy(e.getBoundingClientRect().top - this.root.getBoundingClientRect().top + 1, !0);
  }
  refresh() {
    this.update(!0);
  }
  destroy() {
    this.destroyed = !0, this.controller.abort(), this.observer?.disconnect(), this.frame !== null && cancelAnimationFrame(this.frame), this.frame = null, this.mounted.clear(), this.blocks.length = 0, this.prefix = [];
  }
  schedule = () => {
    this.frame !== null || this.destroyed || (this.frame = requestAnimationFrame(() => {
      this.frame = null, this.update();
    }));
  };
  selectVisible() {
    if (!this.allSelected) return;
    const t = this.root.ownerDocument.getSelection(), e = this.root.ownerDocument.createRange();
    e.selectNodeContents(this.content), t?.removeAllRanges(), t?.addRange(e);
  }
  selectionOffset(t, e) {
    const i = (t.nodeType === Node.ELEMENT_NODE ? t : t.parentElement)?.closest(".pptxv-text-line");
    if (!i || !this.content.contains(i)) return;
    const n = this.root.ownerDocument.createRange();
    return n.selectNodeContents(i), n.setEnd(t, e), Number(i.dataset.textStart) + n.toString().length;
  }
  estimateHeights(t = 0) {
    this.width = this.root.clientWidth || 800;
    const e = Math.max(1, Math.floor((this.width - 36 - this.gutterWidth - 14) / this.charWidth));
    let s = t ? this.widest : 1;
    for (let i = t; i < this.blocks.length; i++) {
      const n = this.blocks[i];
      let a = 0;
      for (let h = n.firstLine; h < n.lastLine; h++) {
        const o = this.starts[h];
        let l = this.starts[h + 1] ?? this.text.length;
        if (l > o) {
          const c = this.text.charCodeAt(l - 1);
          (c === 10 || c === 13) && l--, c === 10 && l > o && this.text.charCodeAt(l - 1) === 13 && l--;
        }
        const u = l - o;
        s = Math.max(s, u), a += this.options.wrap ? Math.max(1, Math.ceil(u / e)) : 1;
      }
      n.height = a * this.lineHeight;
    }
    this.widest = s, this.shell.style.minWidth = this.options.wrap ? "100%" : `${Math.max(this.width, s * this.charWidth + this.gutterWidth + 50)}px`, this.reindex(t), this.positionWindow(this.firstBlock, this.firstBlock + this.mounted.size - 1);
  }
  reindex(t = 0) {
    this.prefix.length = t + 1;
    for (let s = t; s < this.blocks.length; s++)
      this.prefix.push(this.prefix[s] + this.blocks[s].height);
    const e = this.prefix[this.blocks.length] + 2 * N > z;
    e !== this.compressed && (this.compressed = e, this.shell.toggleAttribute("data-compressed", e), this.shell.style.height = e ? `${z}px` : "", e || (this.content.style.top = ""));
  }
  scrollRatio() {
    if (!this.compressed) return 1;
    const t = this.viewportHeight;
    return (this.prefix[this.blocks.length] + 2 * N - t) / Math.max(1, z - t);
  }
  logicalTop() {
    return Math.max(0, this.root.scrollTop * this.scrollRatio() - N);
  }
  positionContent() {
    const t = this.root.scrollTop;
    this.content.style.top = `${N + this.prefix[this.firstBlock] + t * (1 - this.scrollRatio())}px`;
  }
  positionWindow(t, e) {
    this.firstBlock = t, this.compressed ? this.positionContent() : (this.before.style.height = `${this.prefix[t]}px`, this.after.style.height = `${this.prefix[this.blocks.length] - this.prefix[e + 1]}px`);
  }
  blockAt(t) {
    return Math.min(this.blocks.length - 1, Math.max(0, _(this.prefix, t) - 1));
  }
  update(t = !1) {
    if (this.destroyed) return;
    const e = this.root.clientHeight, s = this.compressed && e !== this.viewportHeight, i = (this.root.clientWidth || 800) !== this.width, n = this.root.scrollTop > 0 && e > 0 && this.root.scrollHeight > 0 && this.root.scrollTop + e >= this.root.scrollHeight - 2;
    this.viewportHeight = e;
    let a = this.logicalTop(), h;
    if (i || s) {
      const m = Math.max(0, _(this.starts, this.anchor) - 1), w = Math.floor(m / F);
      h = this.starts[m], i && this.estimateHeights(), this.root.scrollTop = (N + this.prefix[w]) / this.scrollRatio(), a = this.logicalTop(), t = !0;
    }
    const o = Math.max(0, this.blockAt(a) - 1), l = Math.min(this.blocks.length - 1, this.blockAt(a + (e || 600)) + 1);
    let u = t;
    for (const [m, w] of this.mounted)
      (m < o || m > l) && (this.observer?.unobserve(w.body), w.body.remove(), this.mounted.delete(m), u = !0);
    let c = this.content.firstChild;
    for (let m = o; m <= l; m++) {
      let w = this.mounted.get(m);
      if (!w) {
        const v = this.blocks[m], x = document.createElement("div"), L = document.createElement("div"), k = document.createElement("pre");
        x.className = "pptxv-native-text-body", L.className = "pptxv-native-text-gutter", L.setAttribute("aria-hidden", "true"), k.className = "pptxv-native-text", k.dataset.family = this.options.family, k.dataset.wrap = String(this.options.wrap), this.options.language && (k.dataset.language = this.options.language), this.options.render(k, L, this.text.slice(v.start, v.end), v.firstLine, v.lastLine - v.firstLine, v.start), x.append(L, k), w = { body: x, pre: k, start: v.start }, this.mounted.set(m, w), this.observer?.observe(x), u = !0;
      }
      c !== w.body && this.content.insertBefore(w.body, c), c = w.body.nextSibling;
    }
    this.positionWindow(o, l), u && this.options.changed();
    const d = this.blockAt(a), p = this.prefix[d], f = this.root.scrollTop * this.scrollRatio();
    let b = !1;
    for (const [m, { body: w }] of this.mounted) {
      const v = w.getBoundingClientRect().height;
      v && Math.abs(v - this.blocks[m].height) > 0.5 && (this.blocks[m].height = v, b = !0);
    }
    b && (this.reindex(), this.positionWindow(o, l), this.root.scrollTop = n ? this.root.scrollHeight : (f + this.prefix[d] - p) / this.scrollRatio(), this.compressed && this.positionContent(), this.schedule()), h !== void 0 && (this.alignLine(h), this.schedule()), u && this.selectVisible(), this.rememberPosition();
  }
}
function _(r, t) {
  let e = 0, s = r.length;
  for (; e < s; ) {
    const i = e + s >>> 1;
    r[i] <= t ? e = i + 1 : s = i;
  }
  return e;
}
const mt = {
  play: '<path d="m9 5 11 7-11 7Z" fill="currentColor" stroke="none"/>',
  pause: '<path d="M8 5v14M16 5v14" stroke-width="4"/>',
  backward: '<path d="M3 10a9 9 0 1 1 2 8M3 4v6h6"/><text x="12" y="16" text-anchor="middle" fill="currentColor" stroke="none" font-size="10" font-family="system-ui">5</text>',
  forward: '<path d="M21 10a9 9 0 1 0-2 8M21 4v6h-6"/><text x="12" y="16" text-anchor="middle" fill="currentColor" stroke="none" font-size="10" font-family="system-ui">5</text>',
  volume: '<path d="M11 4 6 8H3v8h3l5 4ZM15 8a6 6 0 0 1 0 8M18 4a11 11 0 0 1 0 16"/>',
  muted: '<path d="M11 4 6 8H3v8h3l5 4ZM16 9l6 6M22 9l-6 6"/>',
  fullscreen: '<path d="M8 3H3v5M16 3h5v5M3 16v5h5M21 16v5h-5"/>',
  exitFullscreen: '<path d="M3 8h5V3M21 8h-5V3M8 21v-5H3M16 21v-5h5"/>',
  zoomIn: '<circle cx="10" cy="10" r="7"/><path d="m15 15 6 6M7 10h6M10 7v6"/>',
  zoomOut: '<circle cx="10" cy="10" r="7"/><path d="m15 15 6 6M7 10h6"/>',
  reset: '<path d="M3 10a9 9 0 1 1 2 8M3 4v6h6"/>'
};
function ft(r, t, e) {
  r.setAttribute("aria-label", t), r.title = t, r.innerHTML = `<svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${mt[e]}</svg>`;
}
function Y(r) {
  const t = Math.max(0, Math.floor(Number.isFinite(r) ? r : 0)), e = Math.floor(t / 60), s = String(t % 60).padStart(2, "0");
  return e >= 60 ? `${Math.floor(e / 60)}:${String(e % 60).padStart(2, "0")}:${s}` : `${e}:${s}`;
}
function gt(r, t) {
  const { signal: e } = t, s = t.mediaName ?? "video", i = t.translate ?? ((g) => g), n = /* @__PURE__ */ new Map(), a = (g, E) => {
    n.set(g, E), g.setAttribute("aria-label", i(E)), (g instanceof HTMLButtonElement || g instanceof HTMLSelectElement) && (g.title = i(E));
  }, h = (g, E, D) => {
    ft(g, i(E), D), n.set(g, E);
  }, o = document.createElement("div");
  o.className = "pptxv-video-controls", o.dataset.previewControls = "", o.setAttribute("role", "group"), a(o, s === "video" ? "Video controls" : "Panorama video controls");
  const l = document.createElement("div");
  l.className = "panoramav-view-controls", l.dataset.previewControls = "", l.setAttribute("role", "group"), a(l, "Panorama view controls");
  const u = (g, E, D, B) => {
    const S = document.createElement("button");
    return S.type = "button", h(S, E, D), S.addEventListener("click", B, { signal: e }), g.append(S), S;
  };
  let c, d = !1;
  const p = document.createElement("input");
  p.className = "pptxv-video-timeline", p.type = "range", p.min = "0", p.step = "0.01", a(p, "Playback position");
  const f = document.createElement("output");
  f.className = "pptxv-video-time";
  const b = (g) => {
    f.value = `${Y(g)} / ${Y(c.duration)}`, p.setAttribute("aria-valuetext", f.value), p.style.setProperty("--pptxv-video-progress", `${c.duration > 0 ? Math.min(100, g / c.duration * 100) : 0}%`);
  };
  p.addEventListener("input", () => {
    d = !0, b(Number(p.value));
  }, { signal: e }), p.addEventListener("change", () => {
    const g = Number(p.value);
    d = !1, t.seek(g);
  }, { signal: e }), p.addEventListener("pointercancel", () => {
    d = !1;
  }, { signal: e }), p.addEventListener("blur", () => {
    d = !1;
  }, { signal: e }), o.append(p);
  const m = document.createElement("div");
  m.className = "pptxv-video-control-row";
  const w = u(m, "Play", "play", t.togglePlayback), v = u(m, "Rewind 5 seconds", "backward", () => t.seek(c.currentTime - 5)), x = u(m, "Forward 5 seconds", "forward", () => t.seek(c.currentTime + 5));
  v.className = x.className = "pptxv-video-skip", m.append(f);
  const L = document.createElement("span");
  L.className = "pptxv-video-control-spacer", m.append(L);
  const k = document.createElement("div");
  k.className = "pptxv-video-volume";
  const P = u(k, "Unmute", "muted", t.toggleMuted), C = document.createElement("input");
  C.type = "range", C.min = "0", C.max = "1", C.step = "0.01", a(C, "Volume"), C.addEventListener("input", () => t.setVolume(Number(C.value)), { signal: e }), k.append(C), m.append(k);
  const T = document.createElement("select");
  T.className = "pptxv-video-rate", a(T, "Playback speed");
  for (const g of [0.5, 1, 1.5, 2]) {
    const E = document.createElement("option");
    E.value = String(g), E.textContent = `${g}×`, T.append(E);
  }
  T.addEventListener("change", () => t.setPlaybackRate(Number(T.value)), { signal: e }), m.append(T);
  let V = !1;
  const R = u(m, "Enter fullscreen", "fullscreen", () => {
    t.fullscreen().catch(() => {
      V = !0, I();
    });
  });
  R.disabled = !r.requestFullscreen;
  const I = () => {
    const g = document.fullscreenElement === r;
    h(R, g ? "Exit fullscreen" : "Enter fullscreen", g ? "exitFullscreen" : "fullscreen"), (R.disabled || V) && (R.title = i("Fullscreen is unavailable in this browser"));
  };
  document.addEventListener("fullscreenchange", I, { signal: e }), I(), o.append(m);
  let U, $;
  return t.zoom && t.resetView && (U = u(l, "Zoom out", "zoomOut", () => t.zoom?.(-0.2)), $ = u(l, "Zoom in", "zoomIn", () => t.zoom?.(0.2)), u(l, "Reset view", "reset", t.resetView), r.append(l)), r.append(o), r.classList.add("pptxv-has-video-controls"), r.tabIndex = 0, r.addEventListener("keydown", (g) => {
    if (!(g.altKey || g.ctrlKey || g.metaKey || g.shiftKey || g.target !== r)) {
      switch (g.key.toLowerCase()) {
        case " ":
        case "k":
          t.togglePlayback();
          break;
        case "arrowleft":
          t.seek(c.currentTime - 5);
          break;
        case "arrowright":
          t.seek(c.currentTime + 5);
          break;
        case "m":
          c.audioAvailable && t.toggleMuted();
          break;
        case "f":
          R.click();
          break;
        default:
          return;
      }
      g.preventDefault();
    }
  }, { signal: e }), {
    refreshTranslations() {
      n.forEach((g, E) => a(E, g)), I();
    },
    addControl(g) {
      m.insertBefore(g, T);
    },
    sync(g) {
      const E = !c || c.paused !== g.paused, D = !c || c.audioAvailable !== g.audioAvailable || c.muted !== g.muted || c.volume !== g.volume;
      c = g, E && h(w, c.paused ? "Play" : "Pause", c.paused ? "play" : "pause");
      const B = Number.isFinite(c.duration) ? Math.max(0, c.duration) : 0;
      if (p.max = String(B || 0.1), p.disabled = v.disabled = x.disabled = B <= 0, d || (p.value = String(Math.min(c.currentTime, B)), b(c.currentTime)), D) {
        const S = c.muted || c.volume === 0;
        h(P, c.audioAvailable ? S ? "Unmute" : "Mute" : "Audio unavailable for this panorama preview", S ? "muted" : "volume"), P.disabled = C.disabled = !c.audioAvailable, C.hidden = !c.audioAvailable, C.value = String(c.muted ? 0 : c.volume), C.setAttribute("aria-valuetext", `${Math.round(Number(C.value) * 100)}%`);
      }
      T.value = String(c.playbackRate), U && (U.disabled = (c.scale ?? 1) <= 0.5), $ && ($.disabled = (c.scale ?? 1) >= 2.4);
    },
    remove() {
      o.remove(), l.remove(), r.classList.remove("pptxv-has-video-controls"), r.removeAttribute("tabindex");
    }
  };
}
function O(r, t) {
  return t !== void 0 && Number.isFinite(t) && t > 0 ? t : Number.isFinite(r) ? r : void 0;
}
function vt(r, t, e, s, i = (n) => n) {
  const n = i, a = [], h = t.controls;
  t.controls = !1;
  const o = gt(r, {
    signal: e,
    translate: i,
    togglePlayback: () => {
      t.paused ? t.play().catch(() => {
      }) : t.pause();
    },
    seek: (d) => {
      const p = O(t.duration, s);
      p !== void 0 && (t.currentTime = Math.max(0, Math.min(d, p)));
    },
    toggleMuted: () => {
      t.muted = !t.muted, !t.muted && t.volume === 0 && (t.volume = 1);
    },
    setVolume: (d) => {
      t.volume = d, t.muted = d === 0;
    },
    setPlaybackRate: (d) => {
      t.playbackRate = d;
    },
    fullscreen: async () => {
      document.fullscreenElement === r ? await document.exitFullscreen?.() : await r.requestFullscreen?.();
    }
  });
  if (document.pictureInPictureEnabled && t.requestPictureInPicture) {
    const d = document.createElement("button");
    d.type = "button", d.className = "pptxv-video-pip", d.innerHTML = '<svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true"><rect x="2" y="4" width="20" height="16" rx="2"/><rect x="11" y="11" width="8" height="6" rx="1" fill="currentColor"/></svg>';
    let p = !1;
    d.addEventListener("click", () => {
      (document.pictureInPictureElement === t ? document.exitPictureInPicture() : t.requestPictureInPicture()).catch(() => {
        p = !0, f();
      });
    }, { signal: e });
    const f = () => {
      const b = n(document.pictureInPictureElement === t ? "Exit picture in picture" : "Picture in picture");
      d.title = p ? n("Picture in picture is unavailable for this video") : b, d.setAttribute("aria-label", b);
    };
    t.addEventListener("enterpictureinpicture", f, { signal: e }), t.addEventListener("leavepictureinpicture", f, { signal: e });
    for (const b of ["loadedmetadata", "loadeddata", "resize"])
      t.addEventListener(b, () => {
        d.disabled = !t.videoWidth;
      }, { signal: e });
    d.disabled = !t.videoWidth, a.push(f), f(), o.addControl(d);
  }
  const l = document.createElement("select");
  l.className = "pptxv-video-rate pptxv-video-captions";
  const u = () => {
    l.setAttribute("aria-label", n("Subtitles")), l.title = n("Subtitles");
    const d = Array.from(t.textTracks).filter((f) => f.kind === "subtitles" || f.kind === "captions");
    l.hidden = d.length === 0, l.replaceChildren();
    const p = document.createElement("option");
    p.value = "-1", p.textContent = n("Subtitles off"), l.append(p), d.forEach((f, b) => {
      const m = document.createElement("option");
      m.value = String(b), m.textContent = f.label || f.language || n("Subtitles {number}").replace("{number}", String(b + 1)), l.append(m);
    }), l.value = String(d.findIndex((f) => f.mode === "showing"));
  };
  l.addEventListener("change", () => {
    Array.from(t.textTracks).filter((p) => p.kind === "subtitles" || p.kind === "captions").forEach((p, f) => {
      p.mode = f === Number(l.value) ? "showing" : "disabled";
    });
  }, { signal: e });
  for (const d of ["addtrack", "removetrack", "change"]) t.textTracks.addEventListener?.(d, u, { signal: e });
  o.addControl(l), u();
  const c = () => o.sync({
    currentTime: t.currentTime,
    duration: O(t.duration, s) ?? 0,
    paused: t.paused,
    muted: t.muted,
    volume: t.volume,
    playbackRate: t.playbackRate,
    audioAvailable: !0
  });
  for (const d of ["loadedmetadata", "durationchange", "timeupdate", "seeked", "play", "pause", "ended", "volumechange", "ratechange"])
    t.addEventListener(d, c, { signal: e });
  return e.addEventListener("abort", () => {
    o.remove(), t.controls = h;
  }, { once: !0 }), c(), {
    refreshTranslations() {
      o.refreshTranslations(), a.forEach((d) => d()), u();
    }
  };
}
const bt = /* @__PURE__ */ new Set(["png", "jpg", "jpeg", "gif", "webp", "avif", "apng", "ico", "svg", "bmp"]), yt = /* @__PURE__ */ new Set(["html", "htm", "shtml", "xhtml", "xht", "xhtm"]), wt = /* @__PURE__ */ new Set(["mp4", "webm", "mov", "m4v", "ogv", "mkv", "avi", "mpeg", "mpg", "3gp"]), st = /* @__PURE__ */ new Set(["mp3", "wav", "aac", "m4a", "flac", "ogg", "oga", "opus"]), xt = {
  mp4: "video/mp4",
  webm: "video/webm",
  mov: "video/quicktime",
  m4v: "video/x-m4v",
  ogv: "video/ogg",
  mkv: "video/x-matroska",
  avi: "video/x-msvideo",
  mpeg: "video/mpeg",
  mpg: "video/mpeg",
  "3gp": "video/3gpp",
  mp3: "audio/mpeg",
  wav: "audio/wav",
  aac: "audio/aac",
  m4a: "audio/mp4",
  flac: "audio/flac",
  ogg: "audio/ogg",
  oga: "audio/ogg",
  opus: "audio/opus"
}, Et = /* @__PURE__ */ new Set(["txt", "log", "text"]), Lt = /* @__PURE__ */ new Set([
  "js",
  "jsx",
  "mjs",
  "cjs",
  "ts",
  "tsx",
  "mts",
  "cts",
  "vue",
  "css",
  "scss",
  "sass",
  "less",
  "json",
  "xml",
  "yaml",
  "yml",
  "toml",
  "ini",
  "rst",
  "rest",
  "adoc",
  "asciidoc",
  "asc",
  "tex",
  "latex",
  "ltx",
  "sty",
  "cls",
  "properties",
  "env",
  "conf",
  "config",
  "cfg",
  "cnf",
  "c",
  "cpp",
  "cc",
  "cxx",
  "h",
  "hpp",
  "hh",
  "hxx",
  "cs",
  "go",
  "java",
  "kt",
  "kts",
  "lua",
  "php",
  "py",
  "rb",
  "rs",
  "sh",
  "bat",
  "cmd",
  "ps1",
  "sql",
  "swift",
  "jsonc",
  "json5",
  "gql",
  "graphql",
  "proto",
  "diff",
  "patch",
  "gitignore",
  "dockerignore",
  "editorconfig",
  "r",
  "dart",
  "scala",
  "groovy",
  "gradle",
  "pl",
  "ex",
  "erl",
  "fs",
  "fsi",
  "fsx",
  "vb",
  "clj",
  "hs",
  "jl",
  "zig",
  "m",
  "matlab",
  "svelte",
  "astro",
  "mdx",
  "tf",
  "tfvars",
  "hcl",
  "rego",
  "bicep",
  "prisma",
  "dockerfile",
  "cmake",
  "make",
  "mk",
  "bash",
  "zsh",
  "fish",
  "csproj",
  "vbproj",
  "fsproj",
  "props",
  "targets",
  "sln",
  "cshtml",
  "razor",
  "mustache",
  "hbs",
  "liquid",
  "jinja",
  "twig",
  "ejs",
  "erb",
  "haml",
  "slim",
  "mermaid",
  "mmd",
  "puml",
  "avsc",
  "sol",
  "move",
  "nim",
  "cr",
  "ml",
  "mli",
  "elm",
  "rkt",
  "lisp",
  "scm",
  "asm",
  "s",
  "cu",
  "cuh",
  "d",
  "pas",
  "adb",
  "ads",
  "cob",
  "cbl",
  "f90",
  "f95",
  "vhd",
  "vhdl",
  "sv",
  "svh",
  "ino",
  "glsl",
  "vert",
  "frag",
  "wgsl",
  "hlsl",
  "rmd",
  "qmd",
  "bib",
  "nix",
  "cue",
  "dhall",
  "org",
  "wiki",
  "mediawiki",
  "textile",
  "pod",
  "man",
  "roff",
  "nfo",
  "npmrc",
  "yarnrc",
  "gitattributes",
  "gitmodules",
  "md",
  "markdown",
  "mkd",
  "mkdn",
  "mdown"
]), K = 2e5, kt = new Set(
  "bash cmake conf config cfg cnf dockerfile env fish hcl make mk nix npmrc pl powershell py qmd r rb rego sh toml yaml yarnrc zsh".split(
    " "
  )
), Z = new Set("ada haskell hs lua sql".split(" ")), Ct = new Set("asm clj ini lisp scm".split(" ")), Mt = new Set(
  "asciidoc markdown mdx restructuredtext roff textile wiki xml".split(" ")
), Tt = new Set(
  `abstract and as async await begin break by case catch class const continue crate create def default defer delete do
  drop elif else end enum ensure except export extends false final finally fn for foreach from fun func get global go
  group having if implements import in include inner insert instanceof interface into is join lambda left let limit loop
  map match mod move mut namespace new nil nonlocal not null of on operator or order outer override package pass private
  protected public raise readonly ref return right select self set static struct super switch table then this throw trait
  true try type typeof undefined union unsafe update use using values var view virtual void when where while with yield`.trim().split(/\s+/)
), St = new Set("false infinity nan nil none null true undefined".split(" ")), At = new Set(
  "any bigint bool boolean byte char date datetime decimal double float int integer long never number object short string symbol unknown void".split(
    " "
  )
), Nt = /"(?:\\[\s\S]|[^"\\])*"|'(?:\\[\s\S]|[^'\\])*'|`(?:\\[\s\S]|[^`\\])*`/.source, Pt = /\b(?:0[xX][\dA-Fa-f](?:_?[\dA-Fa-f])*|0[bB][01](?:_?[01])*|0[oO][0-7](?:_?[0-7])*|\d(?:_?\d)*(?:\.\d(?:_?\d)*)?(?:[eE][+-]?\d(?:_?\d)*)?)n?\b/.source, Rt = /[A-Za-z_$][\w$-]*/.source, Dt = /[\[\](){}.,;:+*\/%=&|!<>?~^-]+/.source;
class H {
  constructor(t) {
    this.host = t, this.root = document.createElement("div"), this.root.className = "pptxv-native-preview", this.host.replaceChildren(this.root);
  }
  listeners = {
    loading: /* @__PURE__ */ new Set(),
    rendered: /* @__PURE__ */ new Set(),
    error: /* @__PURE__ */ new Set(),
    statechange: /* @__PURE__ */ new Set(),
    warnings: /* @__PURE__ */ new Set()
  };
  root;
  createdUrl = null;
  elementLoadController = null;
  async fullscreen() {
    await ne(this.root);
  }
  destroy() {
    this.stopElementLoad(), this.revokeCreatedUrl(), this.root.replaceChildren(), this.root.parentElement === this.host && this.host.replaceChildren();
    for (const t of Object.values(this.listeners)) t.clear();
  }
  on(t, e) {
    return this.listeners[t].add(e), () => {
      this.listeners[t].delete(e);
    };
  }
  emit(t, e) {
    for (const s of this.listeners[t])
      s(e);
  }
  setLoading(t) {
    t.loading = !0, t.error = null, this.emit("loading", t), this.emit("statechange", t);
  }
  beginElementLoad(t, e, s) {
    this.stopElementLoad();
    const i = new AbortController();
    this.elementLoadController = i;
    const n = () => i.abort();
    return i.signal.addEventListener("abort", () => {
      e.signal?.removeEventListener("abort", n), s(), this.revokeCreatedUrl(), this.root.replaceChildren(), t.loading = !1, this.elementLoadController === i && (this.elementLoadController = null, this.emit("statechange", t));
    }, { once: !0 }), e.signal?.addEventListener("abort", n, { once: !0 }), this.setLoading(t), e.signal?.aborted && i.abort(), i.signal;
  }
  stopElementLoad() {
    const t = this.elementLoadController;
    this.elementLoadController = null, t?.abort();
  }
  setError(t, e) {
    const s = e instanceof Error ? e : new Error(String(e));
    throw t.loading = !1, t.error = s.message, this.emit("error", s), this.emit("statechange", t), s;
  }
  sourceToUrl(t, e) {
    if (this.revokeCreatedUrl(), typeof t == "string")
      return t;
    const s = t instanceof Blob ? t : new Blob([G(t)], e ? { type: e } : void 0);
    return this.createdUrl = URL.createObjectURL(s), this.createdUrl;
  }
  revokeCreatedUrl() {
    this.createdUrl && (URL.revokeObjectURL(this.createdUrl), this.createdUrl = null);
  }
}
class Bt extends H {
  constructor(t, e = {}) {
    super(t), this.options = e, this.scale = e.initialScale ?? 1, this.fitMode = e.fit ?? "contain", this.state = {
      loading: !1,
      error: null,
      family: "image",
      warnings: [],
      capabilities: {
        zoom: !0,
        fit: !0,
        pan: !0,
        rotate: !0,
        fullscreen: !0,
        download: !0
      },
      scale: this.scale,
      rotation: 0,
      panX: 0,
      panY: 0
    }, this.root.addEventListener("pointerdown", this.handlePointerDown), this.root.addEventListener("mousedown", this.handleMouseDown), this.root.addEventListener("wheel", this.handleWheel, { passive: !1 });
  }
  state;
  scale;
  fitMode;
  image = null;
  panDrag = null;
  async load(t, e) {
    this.state = {
      ...this.state,
      family: e.route?.family === "panorama" ? "panorama" : "image",
      title: e.descriptor.name,
      naturalWidth: void 0,
      naturalHeight: void 0
    };
    const s = this.beginElementLoad(this.state, e, () => {
      this.stopPanDrag(), this.image?.removeAttribute("src"), this.image = null;
    });
    try {
      A(s);
      const i = document.createElement("img");
      i.className = "pptxv-native-image", i.alt = e.descriptor.name ?? "Image preview", i.decoding = "async", i.draggable = !1, i.addEventListener("dragstart", (n) => n.preventDefault(), { signal: s }), i.addEventListener("load", () => {
        s.aborted || (this.state.naturalWidth = i.naturalWidth || void 0, this.state.naturalHeight = i.naturalHeight || void 0, this.state.loading = !1, this.state.error = null, this.applyImageStyle(), this.emit("rendered", this.state), this.emit("statechange", this.state), !s.aborted && /^(?:jpg|jpeg)$/.test(e.route?.sourceFormat ?? e.descriptor.extension ?? "") && this.options.motionPhoto?.(t, i, s, this.options.translate).catch(() => {
        }));
      }, { signal: s }), i.addEventListener("error", () => {
        if (s.aborted) return;
        this.stopElementLoad();
        const n = new Error("Failed to load image preview.");
        this.state.loading = !1, this.state.error = n.message, this.emit("error", n), this.emit("statechange", this.state);
      }, { signal: s }), this.image = i, i.src = this.sourceToUrl(t, e.descriptor.contentType), this.root.className = "pptxv-native-preview pptxv-native-preview--image", this.root.replaceChildren(i), this.applyImageStyle(), at(this.root, {
        getScale: () => this.state.scale,
        setScale: (n, a) => this.zoomAt(n, a),
        pan: (n, a) => this.pan(n, a),
        enabled: () => !this.state.loading && !this.state.error,
        signal: s
      });
    } catch (i) {
      if (s.aborted) {
        e.signal?.aborted && A(s);
        return;
      }
      this.stopElementLoad(), this.setError(this.state, i);
    }
  }
  destroy() {
    this.stopPanDrag(), this.root.removeEventListener("pointerdown", this.handlePointerDown), this.root.removeEventListener("mousedown", this.handleMouseDown), this.root.removeEventListener("wheel", this.handleWheel), super.destroy();
  }
  getState() {
    return this.state;
  }
  setScale(t) {
    this.zoomAt(t);
  }
  zoomAt(t, e) {
    if (!Number.isFinite(t)) return;
    this.preserveFittedImageSize();
    const s = Math.max(0.05, t);
    if (e && this.scale > 0) {
      const i = e.x - this.root.clientWidth / 2, n = e.y - this.root.clientHeight / 2, a = s / this.scale;
      this.state.panX = i - (i - this.state.panX) * a, this.state.panY = n - (n - this.state.panY) * a;
    }
    this.scale = s, this.state.scale = this.scale, this.fitMode = "none", this.applyImageStyle(), this.emit("statechange", this.state);
  }
  fit(t = "contain") {
    this.fitMode = t, t !== "none" && (this.image && (this.image.style.width = "", this.image.style.height = ""), this.state.scale = 1, this.scale = 1, this.state.panX = 0, this.state.panY = 0), this.applyImageStyle(), this.emit("statechange", this.state);
  }
  rotate(t = 90) {
    Number.isFinite(t) && (this.state.rotation = se(this.state.rotation + t), this.applyImageStyle(), this.emit("statechange", this.state));
  }
  pan(t, e) {
    !Number.isFinite(t) || !Number.isFinite(e) || (this.preserveFittedImageSize(), this.state.panX = Number((this.state.panX + t).toFixed(3)), this.state.panY = Number((this.state.panY + e).toFixed(3)), this.fitMode = "none", this.applyImageStyle(), this.emit("statechange", this.state));
  }
  preserveFittedImageSize() {
    this.fitMode !== "none" && this.image?.clientWidth && this.image.clientHeight && (this.image.style.width = `${this.image.clientWidth}px`, this.image.style.height = `${this.image.clientHeight}px`);
  }
  applyImageStyle() {
    this.image && (this.image.style.transform = `translate(${this.state.panX}px, ${this.state.panY}px) rotate(${this.state.rotation}deg) scale(${this.state.scale})`, this.image.style.maxWidth = this.fitMode === "none" || this.fitMode === "height" ? "none" : "100%", this.image.style.maxHeight = this.fitMode === "none" || this.fitMode === "width" ? "none" : "100%");
  }
  handlePointerDown = (t) => {
    t.pointerType === "touch" || t.button !== 0 || !this.image || this.state.loading || this.panDrag || (this.startPanDrag(t.pointerId, t.clientX, t.clientY), this.root.setPointerCapture?.(t.pointerId), t.preventDefault());
  };
  handleWheel = (t) => {
    if (!this.image || this.state.loading || this.state.error || !Number.isFinite(t.deltaY)) return;
    t.preventDefault();
    const e = this.root.getBoundingClientRect(), s = t.deltaY * (t.deltaMode === 1 ? 16 : t.deltaMode === 2 ? this.root.clientHeight : 1);
    this.zoomAt(Math.min(8, Math.max(0.1, this.scale * Math.exp(-s * 2e-3))), {
      x: t.clientX - e.left,
      y: t.clientY - e.top
    });
  };
  handleMouseDown = (t) => {
    t.button !== 0 || !this.image || this.state.loading || this.panDrag || (this.startPanDrag(-1, t.clientX, t.clientY), t.preventDefault());
  };
  handlePointerMove = (t) => {
    this.movePanDrag(t.pointerId, t.clientX, t.clientY);
  };
  handlePointerEnd = (t) => {
    !this.panDrag || t.pointerId !== this.panDrag.pointerId || this.stopPanDrag(t.pointerId);
  };
  handleMouseMove = (t) => {
    !this.panDrag || this.panDrag.pointerId !== -1 || this.movePanDrag(-1, t.clientX, t.clientY);
  };
  handleMouseEnd = () => {
    !this.panDrag || this.panDrag.pointerId !== -1 || this.stopPanDrag();
  };
  startPanDrag(t, e, s) {
    if (this.panDrag = {
      pointerId: t,
      x: e,
      y: s
    }, this.root.classList.add("is-panning"), t === -1) {
      window.addEventListener("mousemove", this.handleMouseMove), window.addEventListener("mouseup", this.handleMouseEnd);
      return;
    }
    window.addEventListener("pointermove", this.handlePointerMove), window.addEventListener("pointerup", this.handlePointerEnd), window.addEventListener("pointercancel", this.handlePointerEnd);
  }
  movePanDrag(t, e, s) {
    if (!this.panDrag || this.panDrag.pointerId !== t)
      return;
    const i = e - this.panDrag.x, n = s - this.panDrag.y;
    this.panDrag = {
      pointerId: t,
      x: e,
      y: s
    }, this.pan(i, n);
  }
  stopPanDrag(t) {
    t != null && this.root.releasePointerCapture?.(t), window.removeEventListener("pointermove", this.handlePointerMove), window.removeEventListener("pointerup", this.handlePointerEnd), window.removeEventListener("pointercancel", this.handlePointerEnd), window.removeEventListener("mousemove", this.handleMouseMove), window.removeEventListener("mouseup", this.handleMouseEnd), this.root.classList.remove("is-panning"), this.panDrag = null;
  }
}
class Wt extends H {
  constructor(t, e = {}) {
    super(t), this.options = e, this.root.tabIndex = 0, this.container = document.createElement("div"), this.container.className = "pptxv-text-container";
    const s = document.createElement("div");
    s.className = "pptxv-text-controls", s.dataset.previewControls = "", this.findControls = new ot(this.root, {
      state: () => this.state.search,
      find: (i) => this.find(i),
      reset: (i) => this.resetSearch(i),
      next: (i) => this.findNext(i),
      translate: (i) => this.options.translate?.(i) ?? i
    }), this.wrapButton.type = "button", this.wrapButton.addEventListener("click", () => this.setWrap(!this.state.wrap)), s.append(this.findControls.element, this.wrapButton), this.container.append(s, this.root), this.host.replaceChildren(this.container), this.refreshTranslations();
  }
  loadGeneration = 0;
  loadController = null;
  removeAbortListener = null;
  container;
  findControls;
  wrapButton = document.createElement("button");
  text = "";
  pre = null;
  textWindow;
  searchGeneration = 0;
  matches = [];
  marks = [];
  state = {
    loading: !1,
    error: null,
    family: "text",
    warnings: [],
    capabilities: { search: !0, wordWrap: !0, lineNumbers: !0, codeHighlight: !1, download: !0 },
    wrap: !0,
    encoding: "utf-8"
  };
  refreshTranslations() {
    this.findControls.refreshTranslations();
    const t = this.options.translate?.("Wrap lines") ?? "Wrap lines";
    this.wrapButton.textContent = t, this.wrapButton.title = t, this.wrapButton.setAttribute("aria-label", t), this.wrapButton.setAttribute("aria-pressed", String(this.state.wrap));
  }
  async load(t, e) {
    const s = ++this.loadGeneration;
    this.loadController?.abort(), this.removeAbortListener?.(), this.releaseTextWindow(), this.text = "", this.pre = null, this.marks = [], this.findControls.close(), this.resetSearch("", !1);
    const i = new AbortController();
    this.loadController = i;
    const n = () => {
      i.abort(), s === this.loadGeneration && (this.discardText(), this.state.loading = !1, this.emit("statechange", this.getState()));
    };
    e.signal?.addEventListener("abort", n, { once: !0 });
    const a = () => e.signal?.removeEventListener("abort", n);
    this.removeAbortListener = a;
    const h = e.route?.family === "code";
    this.state = {
      ...this.state,
      loading: !1,
      error: null,
      title: e.descriptor.name,
      family: h ? "code" : "text",
      warnings: [],
      encoding: void 0,
      capabilities: { ...this.state.capabilities, codeHighlight: h },
      language: h ? Zt(e.route?.sourceFormat) : void 0,
      lineCount: void 0,
      wrap: !h
    }, this.root.replaceChildren(), this.setLoading(this.state), this.refreshTranslations();
    try {
      e.signal?.aborted && n(), j(i.signal);
      const o = await lt(
        t,
        { ...e, signal: i.signal },
        this.options.virtual === !1 ? void 0 : (c) => {
          s !== this.loadGeneration || i.signal.aborted || (this.showDecodedText(c), this.emit("statechange", this.getState()));
        }
      );
      if (s !== this.loadGeneration) return;
      j(i.signal), this.state.search.pageCount = 1, this.state.loading = !1, this.state.error = null, this.showDecodedText(o);
      const l = this.state.search?.query, u = this.searchGeneration;
      o.warnings.length && this.emit("warnings", o.warnings.slice()), this.emit("rendered", this.getState()), this.emit("statechange", this.getState()), l?.trim() && s === this.loadGeneration && u === this.searchGeneration && !i.signal.aborted && this.find(l);
    } catch (o) {
      if (s !== this.loadGeneration) return;
      this.discardText(), this.state.loading = !1, j(i.signal), this.setError(this.state, o);
    } finally {
      (s !== this.loadGeneration || !this.pre && !this.textWindow) && (a(), s === this.loadGeneration && (this.loadController = null, this.removeAbortListener = null));
    }
  }
  discardText() {
    this.releaseTextWindow(), this.root.replaceChildren(), this.text = "", this.pre = null, this.marks = [], this.state.encoding = void 0, this.state.lineCount = void 0, this.state.warnings = [], this.resetSearch("", !1);
  }
  showDecodedText(t) {
    if (this.state.encoding = t.encoding, this.state.warnings = t.warnings, this.textWindow && (this.state.family !== "code" || this.text.length > K)) {
      this.text = t.text, this.state.lineCount = this.textWindow.append(this.text);
      return;
    }
    const { scrollTop: e, scrollLeft: s } = this.root, i = e > 0 ? this.textWindow?.anchorOffset() : void 0;
    this.text = t.text, this.state.lineCount = W(this.text), this.renderText(), i !== void 0 && this.textWindow ? this.textWindow.reveal(i, !0) : this.root.scrollTop = e, this.root.scrollLeft = s;
  }
  setWrap(t) {
    if (!this.pre && !this.textWindow || this.state.wrap === t) return;
    const e = this.root.scrollTop, s = this.textWindow?.anchorOffset();
    this.state.wrap = t, this.renderText(), s !== void 0 && this.textWindow ? this.textWindow.reveal(s, !0) : this.root.scrollTop = e, this.refreshTranslations(), this.emit("statechange", this.getState());
  }
  releaseTextWindow() {
    this.textWindow?.destroy(), this.textWindow = void 0;
  }
  renderText() {
    this.releaseTextWindow(), this.pre = null, this.marks = [], this.root.className = "pptxv-native-preview pptxv-native-preview--text";
    const t = this.state.family === "code" && this.text.length <= K ? this.text.slice(0) : void 0, e = t !== void 0 ? Qt(t, this.state.language) : void 0, s = this.state.lineCount ?? 0;
    if (this.options.virtual !== !1 && s > 500) {
      this.textWindow = new pt(this.root, this.text, {
        family: this.state.family,
        wrap: this.state.wrap,
        language: this.state.language,
        lineCount: s,
        render: (l, u, c, d, p, f) => {
          e ? it(l, t, e, f, f + c.length) : l.textContent = c, l.dataset.highlighted = String(t !== void 0), Q(l, u, c, { firstLine: d, lineCount: p, offset: f });
        },
        changed: () => this.applyMatches(!1)
      }), this.textWindow.refresh(), this.applyMatches();
      return;
    }
    const i = document.createElement("div");
    i.className = "pptxv-native-text-shell", i.dataset.family = this.state.family, i.dataset.wrap = String(this.state.wrap);
    const n = document.createElement("div");
    n.className = "pptxv-native-text-body";
    const a = document.createElement("div");
    a.className = "pptxv-native-text-gutter", a.setAttribute("aria-hidden", "true"), a.textContent = Array.from({ length: s }, (l, u) => String(u + 1)).join(`
`);
    const h = document.createElement("pre");
    h.className = "pptxv-native-text", h.dataset.family = this.state.family, h.dataset.wrap = String(this.state.wrap), this.state.language && (h.dataset.language = this.state.language);
    const o = t ?? this.text.slice(0);
    e ? it(h, o, e, 0, o.length) : h.textContent = o, h.dataset.highlighted = String(t !== void 0), this.state.wrap && Q(h, a, o), n.append(a, h), i.append(n), this.pre = h, this.marks = [], this.root.className = "pptxv-native-preview pptxv-native-preview--text", this.root.replaceChildren(i), this.applyMatches();
  }
  resetSearch(t = "", e = !0) {
    this.findControls.cancelPending();
    const s = ++this.searchGeneration;
    return this.matches = [], this.clearMarks(), this.state.search = {
      query: t,
      searching: !1,
      total: 0,
      activeIndex: -1,
      pagesScanned: 0,
      pageCount: !this.state.loading && (this.pre || this.textWindow) ? 1 : 0,
      truncated: !1
    }, this.findControls.update(), e && this.emit("statechange", this.getState()), s;
  }
  async find(t) {
    this.findControls.setQuery(t);
    const e = this.resetSearch(t), s = this.text;
    if (e !== this.searchGeneration || this.state.loading || !this.pre && !this.textWindow || !t.trim()) return;
    const i = this.state.search, n = [], a = () => e === this.searchGeneration;
    i.searching = !0, this.findControls.update(), this.emit("statechange", this.getState());
    const h = new RegExp(t.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "giu"), o = 256 * 1024;
    let l = 0;
    for (let u = 0; u < s.length; u += o) {
      if (!a()) return;
      const c = Math.min(s.length, u + o), d = s.slice(u, c + t.length - 1);
      h.lastIndex = Math.max(0, l - u);
      for (let p = h.exec(d); p && p.index < c - u; p = h.exec(d)) {
        if (n.length === 1e4) {
          i.truncated = !0;
          break;
        }
        l = u + p.index + p[0].length, n.push({ start: u + p.index, end: l });
      }
      if (i.truncated) break;
      c < s.length && await new Promise((p) => setTimeout(p, 0));
    }
    a() && (this.matches = n, i.total = n.length, i.activeIndex = n.length ? 0 : -1, i.pagesScanned = 1, i.searching = !1, this.applyMatches(), this.findControls.update(), this.emit("statechange", this.getState()));
  }
  findNext(t = !1) {
    const e = this.state.search;
    !e || !this.matches.length || (e.activeIndex = (e.activeIndex + (t ? -1 : 1) + this.matches.length) % this.matches.length, this.activateMatch(), this.findControls.update(), this.emit("statechange", this.getState()));
  }
  clearMarks() {
    for (const t of new Set(this.marks.map((e) => e.parentElement)))
      t && [...t.childNodes].every((e) => e.nodeType === Node.TEXT_NODE || e instanceof HTMLElement && e.classList.contains("pptxv-text-match")) && (t.textContent = t.textContent);
    for (const t of this.marks) t.parentElement && t.replaceWith(...t.childNodes);
    this.marks = [], this.pre?.normalize();
    for (const t of this.textWindow?.views() ?? []) t.pre.normalize();
  }
  applyMatches(t = !0) {
    if (this.clearMarks(), !!this.matches.length) {
      for (const { pre: e, start: s } of this.textWindow?.views() ?? (this.pre ? [{ pre: this.pre, start: 0 }] : [])) this.highlightText(e, s);
      this.activateMatch(t);
    }
  }
  highlightText(t, e) {
    const s = document.createTreeWalker(t, NodeFilter.SHOW_TEXT), i = [];
    for (let h = s.nextNode(); h; h = s.nextNode()) i.push(h);
    let n = e, a = 0;
    for (; a < this.matches.length && this.matches[a].end <= n; ) a++;
    for (const h of i) {
      const o = h.data, l = n + o.length;
      for (; a < this.matches.length && this.matches[a].end <= n; ) a++;
      const u = document.createDocumentFragment();
      let c = 0;
      for (let d = a; d < this.matches.length && this.matches[d].start < l; d++) {
        const p = this.matches[d], f = Math.max(0, p.start - n), b = Math.min(o.length, p.end - n);
        if (b <= f) continue;
        u.append(document.createTextNode(o.slice(c, f)));
        const m = document.createElement("mark");
        m.className = "pptxv-text-match", m.dataset.matchIndex = String(d), m.textContent = o.slice(f, b), u.append(m), this.marks.push(m), c = b;
      }
      c && (u.append(document.createTextNode(o.slice(c))), h.replaceWith(u)), n = l;
    }
  }
  activateMatch(t = !0) {
    const e = this.matches[this.state.search?.activeIndex ?? -1];
    t && e && this.textWindow?.reveal(e.start);
    let s;
    for (const a of this.marks) {
      const h = Number(a.dataset.matchIndex) === this.state.search?.activeIndex;
      a.classList.toggle("is-active", h), h && !s && (s = a);
    }
    if (!s || !t) return;
    const i = s.getBoundingClientRect(), n = this.root.getBoundingClientRect();
    if (i.top < n.top || i.bottom > n.bottom) {
      const a = i.top - n.top - this.root.clientHeight / 2;
      this.textWindow ? this.textWindow.scrollBy(a) : this.root.scrollTop += a;
    }
    (i.left < n.left || i.right > n.right) && (this.root.scrollLeft += i.left - n.left - this.root.clientWidth / 2), this.textWindow?.rememberPosition();
  }
  destroy() {
    this.loadGeneration++, this.loadController?.abort(), this.loadController = null, this.removeAbortListener?.(), this.removeAbortListener = null, this.releaseTextWindow(), this.text = "", this.pre = null, this.marks = [], this.resetSearch("", !1), this.findControls.destroy(), this.state.loading = !1, super.destroy(), this.container.parentElement === this.host && this.host.replaceChildren();
  }
  getState() {
    return { ...this.state, warnings: this.state.warnings.slice(), search: this.state.search ? { ...this.state.search } : void 0 };
  }
}
function Q(r, t, e, s) {
  const i = s?.lineCount ?? W(e), n = s?.firstLine ?? 0, a = e.matchAll(/[^\r\n]*(?:\r\n|\r|\n|$)/g), h = document.createDocumentFragment(), o = document.createDocumentFragment(), l = [...r.childNodes];
  let u = 0, c = 0, d = s?.offset ?? 0;
  for (let p = 0; p < i; p++) {
    const f = a.next().value?.[0] ?? "", b = document.createElement("span");
    b.className = "pptxv-text-line", b.style.gridRow = String(p + 1), b.dataset.textStart = String(d), d += f.length;
    let m = f.length;
    for (; m > 0 && u < l.length; ) {
      const v = l[u], x = v.textContent ?? "", L = Math.min(m, x.length - c), k = x.slice(c, c + L);
      if (v.nodeType === Node.TEXT_NODE) b.append(document.createTextNode(k));
      else {
        const P = v.cloneNode(!1);
        P.textContent = k, b.append(P);
      }
      m -= L, c += L, c === x.length && (c = 0, u++);
    }
    const w = document.createElement("span");
    w.className = "pptxv-text-number", w.style.gridRow = String(p + 1), w.textContent = String(n + p + 1) + (p < i - 1 ? `
` : ""), o.append(w), h.append(b);
  }
  r.replaceChildren(h), t.replaceChildren(o);
}
class It extends H {
  frame = null;
  state = {
    loading: !1,
    error: null,
    family: "html",
    warnings: [],
    capabilities: {
      search: !1,
      print: !0,
      download: !0,
      fullscreen: !0
    }
  };
  async load(t, e) {
    this.state = {
      ...this.state,
      loading: !1,
      error: null,
      title: e.descriptor.name,
      warnings: []
    };
    const s = this.beginElementLoad(this.state, e, () => {
      this.frame?.removeAttribute("src"), this.frame = null;
    });
    try {
      A(s);
      const i = document.createElement("iframe");
      i.className = "pptxv-native-html-frame", i.title = e.descriptor.name ?? "HTML preview", i.setAttribute("sandbox", "allow-same-origin allow-popups"), i.referrerPolicy = "no-referrer", i.addEventListener("load", () => {
        s.aborted || (this.state.loading = !1, this.state.error = null, this.emit("rendered", this.state), this.emit("statechange", this.state));
      }, { signal: s }), i.addEventListener("error", () => {
        if (s.aborted) return;
        this.stopElementLoad();
        const n = new Error("Failed to load HTML preview.");
        this.state.loading = !1, this.state.error = n.message, this.emit("error", n), this.emit("statechange", this.state);
      }, { signal: s }), this.frame = i, i.src = this.sourceToHtmlUrl(t, e), this.root.className = "pptxv-native-preview pptxv-native-preview--html", this.root.replaceChildren(i);
    } catch (i) {
      if (s.aborted) {
        e.signal?.aborted && A(s);
        return;
      }
      this.stopElementLoad(), this.setError(this.state, i);
    }
  }
  getState() {
    return this.state;
  }
  sourceToHtmlUrl(t, e) {
    if (typeof t == "string" && (qt(t) || !Xt(t)))
      return t;
    this.revokeCreatedUrl();
    const s = t instanceof Blob ? t : new Blob([zt(t)], {
      type: e.descriptor.contentType ?? "text/html"
    });
    return this.createdUrl = URL.createObjectURL(s), this.createdUrl;
  }
}
class Ft extends H {
  constructor(t, e = {}) {
    super(t), this.options = e;
  }
  state = {
    loading: !1,
    error: null,
    family: "video",
    warnings: [],
    capabilities: {
      playback: !0,
      timeline: !0,
      volume: !0,
      fullscreen: !0,
      subtitles: !0,
      download: !0
    },
    currentTime: 0,
    paused: !0,
    muted: !1,
    volume: 1
  };
  media = null;
  audioPlayer = null;
  durationSeconds;
  videoPlayer;
  async load(t, e) {
    const s = Yt(e);
    this.durationSeconds = s === "audio" ? void 0 : e.descriptor.durationSeconds, this.state = {
      ...this.state,
      loading: !1,
      error: null,
      title: e.descriptor.name,
      family: s,
      capabilities: {
        ...this.state.capabilities,
        fullscreen: s !== "audio",
        subtitles: s !== "audio"
      },
      duration: O(NaN, this.durationSeconds),
      currentTime: 0,
      paused: !0,
      playbackRate: 1
    };
    const i = this.beginElementLoad(this.state, e, () => this.releaseMedia());
    try {
      A(i);
      const n = document.createElement(s === "audio" ? "audio" : "video");
      this.media = n, n.className = `pptxv-native-media pptxv-native-media--${s === "audio" ? "audio" : "video"}`, n.controls = !0, n.preload = "metadata", n instanceof HTMLVideoElement && (n.playsInline = !0), n.muted = this.state.muted, n.volume = this.state.volume;
      const a = Kt(e);
      n.dataset.contentType = a ?? "", n.dataset.sourceFormat = M(e.route?.sourceFormat ?? e.descriptor.extension ?? "");
      const h = this.sourceToUrl(t, a);
      let o = !1, l;
      const u = () => {
        i.aborted || (this.syncMediaState(n), !o && (s === "audio" || n.videoWidth > 0) && (o = !0, this.state.loading = !1, this.emit("rendered", this.state)), this.emit("statechange", this.state));
      };
      n.addEventListener("loadedmetadata", u, { signal: i });
      for (const d of ["loadeddata", "canplay", "resize"]) n.addEventListener(d, u, { signal: i });
      for (const d of ["timeupdate", "durationchange", "seeking", "seeked", "ended", "ratechange"])
        n.addEventListener(d, () => {
          i.aborted || (this.syncMediaState(n), this.emit("statechange", this.state));
        }, { signal: i });
      n.addEventListener("play", () => {
        i.aborted || (this.syncMediaState(n), this.emit("statechange", this.state));
      }, { signal: i }), n.addEventListener("pause", () => {
        i.aborted || (this.syncMediaState(n), this.emit("statechange", this.state));
      }, { signal: i }), n.addEventListener("volumechange", () => {
        i.aborted || (this.syncMediaState(n), this.emit("statechange", this.state));
      }, { signal: i });
      const c = (d = !1) => {
        if (i.aborted) return;
        this.stopElementLoad();
        const p = new Error(
          d ? "The browser cannot decode this video codec. Use a compatible browser or an optional media converter." : a ? `Failed to load media preview (${a}). The browser may not support this codec.` : "Failed to load media preview. The browser may not support this codec."
        );
        this.state.loading = !1, this.state.error = p.message, this.emit("error", p), this.emit("statechange", this.state);
      };
      if (n.addEventListener("error", () => c(), { signal: i }), s !== "audio") {
        document.addEventListener("visibilitychange", () => {
          l = void 0;
        }, { signal: i }), n.addEventListener("loadeddata", () => {
          n.videoWidth || c(!0);
        }, { signal: i }), n.addEventListener("timeupdate", () => {
          i.aborted || (document.visibilityState === "hidden" || n.paused || n.seeking || n.ended || n.readyState < 3 || n.videoWidth > 0 ? l = void 0 : !l || n.currentTime < l.time ? l = { at: performance.now(), time: n.currentTime } : performance.now() - l.at >= 1500 && n.currentTime > l.time && c(!0));
        }, { signal: i });
        for (const d of ["pause", "seeking", "ended"]) n.addEventListener(d, () => {
          l = void 0;
        }, { signal: i });
      }
      if (a) {
        const d = document.createElement("source");
        d.addEventListener("error", () => c(), { signal: i }), d.src = h, a !== "video/quicktime" && (d.type = a), n.appendChild(d);
      } else
        n.src = h;
      if (this.root.className = `pptxv-native-preview pptxv-native-preview--${s === "audio" ? "audio" : "video"}`, this.root.replaceChildren(n), n instanceof HTMLVideoElement && (this.videoPlayer = vt(this.root, n, i, this.durationSeconds, this.options.translate)), s === "audio") {
        const d = new ut(n, e, this.options, i);
        this.audioPlayer = d, this.root.replaceChildren(d.element);
        const p = _t(t).then((f) => {
          if (f && !i.aborted) {
            const b = new Blob([G(f.bytes)], { type: f.mimeType });
            d.setCover(b);
          }
        }).catch(() => {
        });
        if (await Promise.all([p, d.loadCompanions()]), i.aborted) {
          e.signal?.aborted && A(i);
          return;
        }
      }
    } catch (n) {
      if (i.aborted) {
        e.signal?.aborted && A(i);
        return;
      }
      this.stopElementLoad(), this.setError(this.state, n);
    }
  }
  getState() {
    return this.state;
  }
  syncMediaState(t) {
    this.state.duration = O(t.duration, this.durationSeconds), this.state.currentTime = t.currentTime || 0, this.state.paused = t.paused, this.state.muted = t.muted, this.state.volume = t.volume, this.state.playbackRate = t.playbackRate, this.state.error = null;
  }
  refreshTranslations() {
    this.videoPlayer?.refreshTranslations();
  }
  releaseMedia() {
    this.videoPlayer = void 0;
    const t = this.media;
    this.media = null, t && (t.pause(), t.removeAttribute("src"), t.querySelectorAll("source").forEach((e) => e.removeAttribute("src")), t.load()), this.state.paused = !0, this.audioPlayer?.destroy(), this.audioPlayer = null;
  }
}
function Ot() {
  return {
    id: "image",
    family: "image",
    supports: (r) => bt.has(M(r)),
    createSession: (r, t) => new Bt(r, t)
  };
}
function Ht() {
  return {
    id: "text",
    family: "text",
    supports: (r) => Et.has(M(r)) || Lt.has(M(r)),
    createSession: (r, t) => new Wt(r, t)
  };
}
function Ut() {
  return {
    id: "media",
    family: "video",
    supports: (r) => wt.has(M(r)) || st.has(M(r)),
    createSession: (r, t) => new Ft(r, t)
  };
}
function $t() {
  return {
    id: "html",
    family: "html",
    supports: (r) => yt.has(M(r)),
    createSession: (r) => new It(r)
  };
}
function le() {
  return [Ot(), Ht(), Ut(), $t()];
}
function j(r) {
  if (r.aborted) throw new DOMException("Text preview loading aborted.", "AbortError");
}
function A(r) {
  if (r.aborted) throw new DOMException("Preview loading aborted.", "AbortError");
}
function zt(r) {
  return typeof r == "string" ? r : ArrayBuffer.isView(r) ? G(r) : (r instanceof ArrayBuffer, r);
}
function G(r) {
  if (ArrayBuffer.isView(r)) {
    const t = nt(r);
    if (t.buffer instanceof ArrayBuffer) return t;
    const e = new Uint8Array(t.byteLength);
    return e.set(t), e.buffer;
  }
  return r;
}
function nt(r) {
  return new Uint8Array(r.buffer, r.byteOffset, r.byteLength);
}
async function _t(r) {
  if (typeof r == "string")
    return null;
  if (r instanceof Blob) {
    const s = r.slice(0, Math.min(r.size, 524288));
    return J(new Uint8Array(await s.arrayBuffer()));
  }
  const t = ArrayBuffer.isView(r) ? nt(r) : new Uint8Array(r), e = J(t);
  return e ? { mimeType: e.mimeType, bytes: e.bytes.slice() } : null;
}
function J(r) {
  if (r.length < 10 || r[0] !== 73 || r[1] !== 68 || r[2] !== 51)
    return null;
  const t = r[3] ?? 0, e = tt(r[6] ?? 0, r[7] ?? 0, r[8] ?? 0, r[9] ?? 0);
  if (!Number.isFinite(e) || e <= 0)
    return null;
  const s = 10, i = Math.min(r.length, s + e);
  let n = s;
  for (; n + 10 <= i; ) {
    const a = rt(r, n, n + 4);
    if (!a || a === "\0\0\0\0")
      break;
    const h = t === 4 ? tt(r[n + 4] ?? 0, r[n + 5] ?? 0, r[n + 6] ?? 0, r[n + 7] ?? 0) : Gt(r[n + 4] ?? 0, r[n + 5] ?? 0, r[n + 6] ?? 0, r[n + 7] ?? 0);
    if (n += 10, !Number.isFinite(h) || h <= 0 || n + h > i)
      break;
    if (a === "APIC") {
      const o = r.subarray(n, n + h), l = jt(o);
      if (l)
        return l;
    }
    n += h;
  }
  return null;
}
function jt(r) {
  if (!r.length)
    return null;
  const t = r[0] ?? 0;
  let e = 1;
  const s = et(r, e);
  if (!s)
    return null;
  const i = s.value || "image/jpeg";
  if (e = s.nextOffset, e >= r.length || (e += 1, e = (t === 1 || t === 2 ? Vt(r, e) : et(r, e))?.nextOffset ?? e, e >= r.length))
    return null;
  const a = r.subarray(e);
  return a.length ? {
    mimeType: i,
    bytes: a
  } : null;
}
function tt(r, t, e, s) {
  return (r & 127) << 21 | (t & 127) << 14 | (e & 127) << 7 | s & 127;
}
function Gt(r, t, e, s) {
  return r << 24 | t << 16 | e << 8 | s;
}
function rt(r, t, e) {
  const s = r.subarray(t, Math.min(e, r.length));
  let i = "";
  for (const n of s)
    i += String.fromCharCode(n);
  return i;
}
function et(r, t) {
  let e = t;
  for (; e < r.length && r[e] !== 0; )
    e += 1;
  return e >= r.length ? null : {
    value: rt(r, t, e),
    nextOffset: e + 1
  };
}
function Vt(r, t) {
  let e = t;
  for (; e + 1 < r.length; ) {
    if (r[e] === 0 && r[e + 1] === 0) {
      const s = r.subarray(t, e);
      let i = "";
      try {
        const n = s.length >= 2 && (s[0] === 255 && s[1] === 254 || s[0] === 254 && s[1] === 255);
        i = new TextDecoder(n ? "utf-16" : "utf-16le").decode(s);
      } catch {
        i = "";
      }
      return {
        value: i,
        nextOffset: e + 2
      };
    }
    e += 2;
  }
  return null;
}
function qt(r) {
  return r.trimStart().toLowerCase().startsWith("data:");
}
function Xt(r) {
  return r.trimStart().startsWith("<");
}
function Yt(r) {
  if (r.route?.family === "audio" || r.route?.family === "video" || r.route?.family === "panorama-video")
    return r.route.family;
  const t = M(r.descriptor.extension ?? r.route?.sourceFormat);
  return st.has(t) ? "audio" : "video";
}
function Kt(r) {
  const t = r.descriptor.contentType?.split(";", 1)[0]?.trim().toLowerCase();
  if (t)
    return t;
  const e = M(r.route?.sourceFormat ?? r.descriptor.extension ?? "");
  return xt[e];
}
function Zt(r) {
  const t = M(r);
  return t ? {
    adoc: "asciidoc",
    asc: "asciidoc",
    ads: "ada",
    cjs: "javascript",
    cbl: "cobol",
    cc: "cpp",
    cmd: "batch",
    cls: "tex",
    cts: "typescript",
    cnf: "conf",
    csproj: "xml",
    cshtml: "cshtml",
    cuh: "cuda",
    cxx: "cpp",
    frag: "glsl",
    fsproj: "xml",
    fsi: "fsharp",
    fsx: "fsharp",
    h: "c",
    hh: "cpp",
    hpp: "cpp",
    hxx: "cpp",
    kts: "kt",
    latex: "tex",
    ltx: "tex",
    man: "roff",
    mdown: "markdown",
    m: "matlab",
    mediawiki: "wiki",
    mkd: "markdown",
    mkdn: "markdown",
    mli: "ocaml",
    mjs: "javascript",
    mts: "typescript",
    npmrc: "ini",
    props: "xml",
    ps1: "powershell",
    qmd: "markdown",
    rmd: "markdown",
    s: "asm",
    targets: "xml",
    svh: "systemverilog",
    vert: "glsl",
    vhd: "vhdl",
    yarnrc: "ini",
    yml: "yaml",
    md: "markdown",
    markdown: "markdown",
    sln: "text",
    rest: "restructuredtext",
    rst: "restructuredtext",
    sty: "tex",
    vbproj: "xml"
  }[t] ?? t : void 0;
}
function Qt(r, t) {
  const e = [];
  for (const s of r.matchAll(Jt(t))) {
    const i = te(s.groups, r, s.index, s[0]);
    i && e.push({ start: s.index, end: s.index + s[0].length, kind: i });
  }
  return e;
}
function it(r, t, e, s, i) {
  const n = document.createDocumentFragment();
  let a = s, h = 0, o = e.length;
  for (; h < o; ) {
    const l = h + o >>> 1;
    e[l].end <= s ? h = l + 1 : o = l;
  }
  for (let l = h; l < e.length && e[l].start < i; l++) {
    const u = e[l], c = Math.max(s, u.start), d = Math.min(i, u.end);
    c > a && n.append(document.createTextNode(t.slice(a, c)));
    const p = document.createElement("span");
    p.className = `pptxv-token pptxv-token--${u.kind}`, p.textContent = t.slice(c, d), n.append(p), a = d;
  }
  a < i && n.append(document.createTextNode(t.slice(a, i))), r.replaceChildren(n);
}
function Jt(r) {
  const t = ["\\/\\*[\\s\\S]*?\\*\\/", "<!--[\\s\\S]*?-->"];
  return kt.has(r ?? "") && t.push("#[^\\r\\n]*"), Z.has(r ?? "") && t.push("--[^\\r\\n]*"), Ct.has(r ?? "") && t.push(";[^\\r\\n]*"), !Mt.has(r ?? "") && !Z.has(r ?? "") && t.push("\\/\\/[^\\r\\n]*"), new RegExp(
    `(?<comment>${t.join("|")})|(?<string>${Nt})|(?<number>${Pt})|(?<identifier>${Rt})|(?<operator>${Dt})`,
    "g"
  );
}
function te(r, t, e, s) {
  if (r?.comment) return "comment";
  if (r?.string) return "string";
  if (r?.number) return "number";
  if (r?.operator) return "operator";
  if (!r?.identifier) return;
  const i = s.toLowerCase();
  if (St.has(i)) return "literal";
  if (Tt.has(i)) return "keyword";
  if (At.has(i) || /^[A-Z][A-Za-z0-9_$]*$/.test(s)) return "type";
  const n = ee(t, e - 1), a = ie(t, e + s.length);
  if (t[e - 1] === "<" || t[e - 2] === "<" && t[e - 1] === "/") return "tag";
  if (a === "(") return "function";
  if (n === "." || a === ":") return "property";
}
function ee(r, t) {
  for (; t >= 0 && /\s/.test(r[t]); ) t -= 1;
  return r[t];
}
function ie(r, t) {
  for (; t < r.length && /\s/.test(r[t]); ) t += 1;
  return r[t];
}
function se(r) {
  const t = r % 360;
  return t < 0 ? t + 360 : t;
}
async function ne(r) {
  const t = document.fullscreenElement;
  if (t === r && document.exitFullscreen) {
    await document.exitFullscreen();
    return;
  }
  !t && r.requestFullscreen && await r.requestFullscreen();
}
export {
  It as HtmlPreviewSession,
  Bt as ImagePreviewSession,
  Ft as MediaPreviewSession,
  Wt as TextPreviewSession,
  le as createDefaultNativePreviewDrivers,
  $t as createHtmlPreviewDriver,
  Ot as createImagePreviewDriver,
  Ut as createMediaPreviewDriver,
  Ht as createTextPreviewDriver
};
