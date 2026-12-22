import { w as X, s as T, j as gt } from "./showcase-cad-ht0kDN_Y.js";
function vt(n) {
  const t = { lines: [] };
  let e = 0;
  for (const s of n.replace(/^\uFEFF/, "").split(/\r?\n/)) {
    const r = /^\s*\[(ti|ar|al|offset):([^\]]*)\]\s*$/i.exec(s);
    if (r) {
      const h = r[1].toLowerCase(), u = r[2].trim();
      h === "offset" ? /^[+-]?\d+$/.test(u) && Number.isFinite(Number(u)) && (e = Number(u) / 1e3) : t[h === "ti" ? "title" : h === "ar" ? "artist" : "album"] = u;
      continue;
    }
    const a = [];
    let o = s.trimStart(), l;
    for (; l = /^\[(\d{1,5}):([0-5]\d)(?:[.:](\d{1,3}))?\]/.exec(o); )
      a.push(Number(l[1]) * 60 + Number(l[2]) + +`0.${l[3] ?? "0"}`), o = o.slice(l[0].length);
    o = o.replace(/<\d{1,5}:[0-5]\d(?:[.:]\d{1,3})?>/g, "").trim();
    for (const h of a) t.lines.push({ time: h, text: o });
  }
  t.lines.sort((s, r) => s.time - r.time);
  const i = [];
  for (const s of t.lines) {
    const r = i[i.length - 1], a = s.time - e;
    r?.time === a ? s.text && !r.text.split(`
`).includes(s.text) && (r.text = [r.text, s.text].filter(Boolean).join(`
`)) : i.push({ time: a, text: s.text });
  }
  return t.lines = i, t;
}
function bt(n, t) {
  let e = 0, i = n.length;
  for (; e < i; ) {
    const s = e + i >>> 1;
    n[s].time <= t ? e = s + 1 : i = s;
  }
  return e - 1;
}
const Q = 2 * 1024 * 1024, wt = 20 * 1024 * 1024;
class yt {
  constructor(t, e, i, s) {
    this.media = t, this.context = e, this.options = i, this.signal = s;
    const r = /^zh\b/i.test(document.documentElement.lang);
    this.labels = r ? {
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
    const a = E("div", "pptxv-audio-body"), o = E("div", "pptxv-audio-album"), l = E("div", "pptxv-audio-placeholder");
    l.setAttribute("aria-hidden", "true"), l.append(E("span", "", "♫")), this.play = this.button(this.labels.play, "", "pptxv-audio-play", async () => {
      if (!t.paused) t.pause();
      else
        try {
          await t.play();
        } catch {
          s.aborted || (this.status.textContent = this.labels.unavailable);
        }
    }), this.artwork.append(l, this.play), this.play.dataset.previewControls = "";
    const h = E("p", "pptxv-audio-eyebrow", this.labels.now);
    o.append(this.artwork, h, this.title, this.details), o.append(this.fileButton(this.labels.cover, "image/*", "pptxv-audio-cover-input", async (v) => {
      if (v.size > wt) {
        this.status.textContent = this.labels.coverLarge;
        return;
      }
      this.setCover(v, 4);
    }));
    const u = E("div", "pptxv-audio-lyric-panel"), c = E("div", "pptxv-audio-lyric-header");
    c.append(E("h3", "", this.labels.lyrics), this.fileButton(
      this.labels.importLyrics,
      ".lrc,text/plain",
      "pptxv-audio-lrc-input",
      async (v) => {
        const w = ++this.lyricsRevision;
        try {
          const y = await this.readLyrics(v);
          !s.aborted && w === this.lyricsRevision && this.setLyrics(y, !0);
        } catch (y) {
          !s.aborted && w === this.lyricsRevision && this.showLyricsError(y);
        }
      }
    )), this.lyricList.tabIndex = 0, this.lyricList.setAttribute("role", "region"), this.lyricList.setAttribute("aria-label", this.labels.lyrics), this.status.setAttribute("role", "status"), this.timing = E("div", "pptxv-audio-timing"), this.timing.dataset.previewControls = "";
    const d = E("output", "", "0.0s");
    d.setAttribute("aria-label", this.labels.timing);
    const p = (v) => {
      this.delay = Math.round((this.delay + v) * 10) / 10, d.textContent = `${this.delay > 0 ? "+" : ""}${this.delay.toFixed(1)}s`, this.sync();
    };
    this.timing.append(
      this.button(this.labels.earlier, "−0.5s", "", () => p(-0.5)),
      d,
      this.button(this.labels.later, "+0.5s", "", () => p(0.5))
    ), this.timing.hidden = !0, u.append(c, this.lyricList, this.timing, this.status), a.append(o, u);
    const f = E("div", "pptxv-audio-footer");
    f.dataset.previewControls = "";
    const b = E("div", "pptxv-audio-extras"), m = this.button(this.labels.repeat, "↻", "pptxv-audio-repeat", () => {
      t.loop = !t.loop, m.setAttribute("aria-pressed", String(t.loop));
    });
    m.setAttribute("aria-pressed", "false");
    const x = E("select", "pptxv-audio-speed");
    x.setAttribute("aria-label", this.labels.speed);
    for (const v of [0.5, 0.75, 1, 1.25, 1.5, 2]) {
      const w = E("option", "", `${v}×`);
      w.value = String(v), w.selected = v === 1, x.append(w);
    }
    x.addEventListener("change", () => {
      t.playbackRate = Number(x.value);
    }, { signal: s }), b.append(m, x), f.append(t, b), this.element.append(a, f), this.updateMetadata(), this.showEmpty(), i.audio?.lyrics !== void 0 && this.setLyrics(i.audio.lyrics), i.audio?.cover !== void 0 && this.setCover(i.audio.cover, 3);
    for (const v of ["timeupdate", "seeking", "seeked", "loadedmetadata", "play", "pause", "ended"])
      t.addEventListener(v, () => this.sync(), { signal: s });
    this.sync();
  }
  element = E("section", "pptxv-audio-player");
  artwork = E("div", "pptxv-audio-artwork");
  title = E("h2", "pptxv-audio-title");
  details = E("p", "pptxv-audio-details");
  lyricList = E("div", "pptxv-audio-lyrics");
  status = E("p", "pptxv-audio-status");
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
    const e = t.replace(/\.[^/.]+$/, ""), i = e.slice(0, e.lastIndexOf("/") + 1), s = this.lyricsRevision;
    await Promise.allSettled([
      (async () => {
        if (this.options.audio?.lyrics !== void 0) return;
        const r = await this.resolve([`${e}.lrc`], "lyrics");
        if (r === void 0 || this.signal.aborted || s !== this.lyricsRevision) return;
        const a = await this.readLyrics(r);
        !this.signal.aborted && s === this.lyricsRevision && this.setLyrics(a);
      })().catch((r) => {
        !this.signal.aborted && s === this.lyricsRevision && this.showLyricsError(r);
      }),
      (async () => {
        if (this.options.audio?.cover !== void 0) return;
        const r = await this.resolve([
          `${e}.jpg`,
          `${e}.png`,
          `${e}.webp`,
          `${i}cover.jpg`,
          `${i}cover.png`,
          `${i}folder.jpg`
        ], "cover");
        r !== void 0 && !this.signal.aborted && this.setCover(r, 2);
      })()
    ]);
  }
  setCover(t, e = 1) {
    if (this.signal.aborted || e < this.coverRank) return;
    this.coverRank = e;
    const i = ++this.coverRevision;
    this.revokeCover();
    const s = E("img", "pptxv-native-audio-cover");
    if (s.alt = `${this.options.audio?.title ?? this.context.descriptor.name ?? "Audio"} — cover`, s.addEventListener("error", () => {
      i === this.coverRevision && (this.revokeCover(), this.coverRank = 0, e >= 3 && (this.status.textContent = this.labels.imageFailed));
    }, { once: !0, signal: this.signal }), typeof t == "string") s.src = t;
    else {
      const r = t instanceof Blob ? t : new Blob([J(t)]);
      this.coverUrl = URL.createObjectURL(r), s.src = this.coverUrl;
    }
    this.image = s, this.artwork.prepend(s);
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
    const i = vt(t);
    if (!i.lines.some((s) => s.text) || i.lines.length > 1e4) {
      this.status.textContent = this.labels.invalid;
      return;
    }
    this.lyrics = i, this.activeLine = -1, this.delay = 0, this.timing.querySelector("output").textContent = "0.0s", this.updateMetadata(), this.lyricButtons = i.lines.map((s) => {
      const r = this.button("", s.text || "♪", "pptxv-audio-lyric", () => {
        !Number.isFinite(this.media.duration) || this.media.duration <= 0 || (this.media.currentTime = Math.min(this.media.duration, Math.max(0, s.time + this.delay)), this.sync());
      });
      return r.dataset.time = String(s.time), r;
    }), this.lyricList.replaceChildren(...this.lyricButtons), this.lyricList.classList.remove("is-empty"), this.timing.hidden = !1, this.status.textContent = e ? this.labels.ready : "", this.sync();
  }
  showEmpty() {
    this.lyricList.classList.add("is-empty");
    const t = E("span", "pptxv-audio-empty-icon", "≋");
    t.setAttribute("aria-hidden", "true"), this.lyricList.append(t, E("p", "", this.labels.empty), E("small", "", this.labels.hint));
  }
  sync() {
    this.element.classList.toggle("is-playing", !this.media.paused && !this.media.ended);
    const t = !this.media.paused && !this.media.ended, e = t ? '<path d="M6 5h4v14H6zM14 5h4v14h-4z"/>' : '<path d="m8 5 11 7-11 7Z"/>';
    this.play.innerHTML = `<svg viewBox="0 0 24 24" width="22" height="22" fill="currentColor" aria-hidden="true">${e}</svg>`, this.play.setAttribute("aria-label", t ? this.labels.pause : this.labels.play), this.play.title = t ? this.labels.pause : this.labels.play;
    const i = bt(this.lyrics.lines, this.media.currentTime - this.delay);
    if (i === this.activeLine) return;
    const s = this.lyricButtons[this.activeLine];
    s?.classList.remove("is-active"), s?.removeAttribute("aria-current"), this.activeLine = i;
    const r = this.lyricButtons[i];
    if (r) {
      r.classList.add("is-active"), r.setAttribute("aria-current", "true");
      const a = r.offsetTop - (this.lyricList.clientHeight - r.clientHeight) / 2, o = typeof matchMedia == "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
      this.lyricList.scrollTo?.({ top: Math.max(0, a), behavior: o ? "auto" : "smooth" });
    }
  }
  button(t, e, i, s) {
    const r = E("button", i, e);
    return r.type = "button", t && (r.setAttribute("aria-label", t), r.title = t), r.addEventListener("click", s, { signal: this.signal }), r;
  }
  fileButton(t, e, i, s) {
    const r = E("span", "pptxv-audio-file");
    r.dataset.previewControls = "";
    const a = E("input", i);
    return a.type = "file", a.accept = e, a.hidden = !0, a.setAttribute("aria-label", t), a.addEventListener("change", () => {
      const o = a.files?.[0];
      a.value = "", o && s(o);
    }, { signal: this.signal }), r.append(this.button(t, t, "pptxv-audio-import", () => a.click()), a), r;
  }
  async resolve(t, e) {
    for (const i of t) {
      if (this.signal.aborted) return;
      const s = await this.options.resourceResolver({
        family: "audio",
        sourceFormat: this.context.route?.sourceFormat ?? this.context.descriptor.extension,
        source: i,
        name: i.split("/").pop(),
        relation: e
      });
      if (s != null)
        if (typeof s == "object" && !(s instanceof Blob) && !(s instanceof ArrayBuffer) && !ArrayBuffer.isView(s)) {
          if (s.source !== void 0) return s.source;
        } else return s;
    }
  }
  async readLyrics(t) {
    let e;
    if (typeof t == "string") {
      const i = await fetch(t, { signal: this.signal });
      if (!i.ok) throw new Error(this.labels.failed);
      if (Number(i.headers.get("Content-Length")) > Q) throw new Error(this.labels.tooLarge);
      e = await i.blob();
    } else e = t instanceof Blob ? t : new Blob([J(t)]);
    if (e.size > Q) throw new Error(this.labels.tooLarge);
    return typeof e.text == "function" ? e.text() : new Promise((i, s) => {
      const r = new FileReader();
      r.onload = () => i(String(r.result)), r.onerror = () => s(new Error(this.labels.failed)), r.readAsText(e);
    });
  }
  showLyricsError(t) {
    this.status.textContent = t instanceof Error && t.message === this.labels.tooLarge ? t.message : this.labels.failed;
  }
}
function E(n, t = "", e) {
  const i = document.createElement(n);
  return t && (i.className = t), e !== void 0 && (i.textContent = e), i;
}
function J(n) {
  const t = ArrayBuffer.isView(n) ? new Uint8Array(n.buffer, n.byteOffset, n.byteLength) : new Uint8Array(n);
  return new Uint8Array(t).buffer;
}
class xt {
  constructor(t, e) {
    this.options = e;
    const i = this.controller.signal;
    this.element.className = "pptxv-find-controls", this.element.dataset.previewControls = "", this.summary.innerHTML = '<svg viewBox="0 0 20 20" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><circle cx="8" cy="8" r="5"/><path d="m12 12 5 5"/></svg>', this.input.type = "search", this.input.autocomplete = "off", this.input.spellcheck = !1, this.output.setAttribute("aria-live", "polite");
    for (const [a, o, l] of [
      [this.previous, "↑", () => e.next(!0)],
      [this.next, "↓", () => e.next()],
      [this.clear, "×", () => {
        e.find(""), this.input.focus();
      }]
    ])
      a.type = "button", a.textContent = o, a.addEventListener("click", l, { signal: i });
    const s = document.createElement("form");
    s.setAttribute("role", "search"), s.append(this.input, this.output, this.previous, this.next, this.clear), s.addEventListener("submit", (a) => {
      a.preventDefault(), this.input.value === e.state()?.query && e.state()?.total ? e.next() : e.find(this.input.value);
    }, { signal: i });
    const r = (a) => {
      e.reset(this.input.value), !a.isComposing && this.input.value.trim() && (this.timer = setTimeout(() => {
        e.find(this.input.value);
      }, 150));
    };
    this.input.addEventListener("input", r, { signal: i }), this.input.addEventListener("compositionend", r, { signal: i }), this.input.addEventListener("keydown", (a) => {
      a.isComposing || (a.key === "Enter" && a.shiftKey && (a.preventDefault(), e.next(!0)), a.key === "Escape" && (a.preventDefault(), a.stopPropagation(), e.find(""), this.element.open = !1, t.focus()));
    }, { signal: i }), t.addEventListener("keydown", (a) => {
      (a.ctrlKey || a.metaKey) && a.key.toLowerCase() === "f" && (a.preventDefault(), a.stopPropagation(), this.element.open = !0, this.input.focus(), this.input.select());
    }, { signal: i }), this.element.addEventListener("toggle", () => {
      this.element.open && this.input.focus();
    }, { signal: i }), this.element.append(this.summary, s), this.refreshTranslations();
  }
  element = document.createElement("details");
  summary = document.createElement("summary");
  input = document.createElement("input");
  output = document.createElement("output");
  previous = document.createElement("button");
  next = document.createElement("button");
  clear = document.createElement("button");
  controller = new AbortController();
  timer;
  setQuery(t) {
    this.input.value !== t && (this.input.value = t);
  }
  cancelPending() {
    clearTimeout(this.timer);
  }
  close() {
    this.cancelPending(), this.setQuery(""), this.element.open = !1;
  }
  destroy() {
    this.cancelPending(), this.controller.abort(), this.element.remove();
  }
  refreshTranslations() {
    const t = this.options.translate ?? ((e) => e);
    for (const [e, i] of [
      [this.summary, "Find in document"],
      [this.input, "Find in document"],
      [this.previous, "Previous match"],
      [this.next, "Next match"],
      [this.clear, "Clear"]
    ])
      e.setAttribute("aria-label", t(i)), e.title = t(i);
    this.input.placeholder = t("Find in document"), this.update();
  }
  update() {
    const t = this.options.state();
    this.output.setAttribute("aria-busy", String(t?.searching ?? !1));
    const e = t?.error || t?.truncated, i = this.options.translate?.("Search incomplete") ?? "Search incomplete", s = `${(t?.activeIndex ?? -1) + 1} / ${t?.total ?? 0}${t?.truncated ? "+" : ""}${e ? ` · ${i}` : ""}`;
    this.output.value !== s && (this.output.value = s), this.output.classList.toggle("is-incomplete", !!e), this.output.title = e ? i + (t?.error ? `: ${t.error}` : "") : "", this.previous.disabled = this.next.disabled = !t?.total;
  }
}
const R = 256 * 1024, U = 32768, Et = 64 * 1024;
function ct(n, t, e) {
  if (n[0] === 255 && n[1] === 254 && n[2] === 0 && n[3] === 0 || n[0] === 0 && n[1] === 0 && n[2] === 254 && n[3] === 255)
    throw new Error("UTF-32 text previews are not supported.");
  const i = /charset\s*=\s*(?:"([^"]+)"|'([^']+)'|([^;\s]+))/i.exec(t ?? ""), s = n[0] === 255 && n[1] === 254 ? "utf-16le" : n[0] === 254 && n[1] === 255 ? "utf-16be" : n[0] === 239 && n[1] === 187 && n[2] === 191 ? "utf-8" : i?.slice(1).find(Boolean)?.trim() ?? "utf-8";
  try {
    return new TextDecoder(s, e);
  } catch {
    throw new Error(`Unsupported text encoding: ${s}.`);
  }
}
function Lt(n, t) {
  const e = ct(n, t, { fatal: !0 }), i = e.encoding, s = [];
  let r;
  try {
    r = e.decode(n);
  } catch {
    r = new TextDecoder(i).decode(n), s.push(ut(i));
  }
  const a = Math.min(r.length, U);
  if (r.includes("\0")) throw q();
  return Y(dt(r, a), a), { text: r, encoding: i, warnings: s };
}
function dt(n, t) {
  let e = 0;
  for (let i = 0; i < t; i++) {
    const s = n.charCodeAt(i);
    (s < 9 || s > 13 && s < 27 || s > 27 && s < 32 || s === 127) && e++;
  }
  return e;
}
function q() {
  return new Error("This file contains binary data and cannot be displayed as text.");
}
function Y(n, t) {
  if (n > Math.max(2, t / 100)) throw q();
}
function ut(n) {
  return `Invalid ${n} text was decoded with replacement characters. Specify the source charset when opening a legacy text file.`;
}
class tt {
  constructor(t, e) {
    this.parts = t, this.length = e;
    let i = 0;
    for (const s of t)
      i += s.length, this.starts.push(i);
  }
  starts = [0];
  lastPart = 0;
  partAt(t) {
    if (this.starts[this.lastPart] <= t && t < this.starts[this.lastPart + 1]) return this.lastPart;
    let e = 0, i = this.parts.length;
    for (; e + 1 < i; ) {
      const s = e + i >>> 1;
      this.starts[s] <= t ? e = s : i = s;
    }
    return this.lastPart = e;
  }
  charCodeAt(t) {
    if (t < 0 || t >= this.length) return NaN;
    const e = this.partAt(t);
    return this.parts[e].charCodeAt(t - this.starts[e]);
  }
  slice(t = 0, e = this.length) {
    if (e = Math.min(e, this.length), e <= t) return "";
    const i = this.partAt(t), s = this.partAt(e - 1);
    if (i === s) return this.parts[i].slice(t - this.starts[i], e - this.starts[i]);
    const r = [this.parts[i].slice(t - this.starts[i])];
    for (let a = i + 1; a < s; a++) r.push(this.parts[a]);
    return r.push(this.parts[s].slice(0, e - this.starts[s])), r.join("");
  }
  *chunks(t = 0) {
    for (let e = this.partAt(t); e < this.parts.length && this.starts[e] < this.length; e++) {
      const i = this.parts[e], s = this.starts[e];
      yield i.slice(Math.max(t - s, 0), this.length - s);
    }
  }
}
function W(n, t, e = 0) {
  if (e >= n.length) return 0;
  let i = 1, s = e, r = !1;
  for (const a of typeof n == "string" ? [n.slice(e)] : n.chunks(e)) {
    let o = 0;
    for (r && (o = +(a.charCodeAt(0) === 10), i++, t?.(s + o), r = !1); o < a.length; o++) {
      const l = a.charCodeAt(o);
      if (l === 13) {
        if (o + 1 === a.length) {
          r = !0;
          break;
        }
        a.charCodeAt(o + 1) === 10 && o++;
      } else if (l !== 10) continue;
      i++, t?.(s + o + 1);
    }
    s += a.length;
  }
  return r && (i++, t?.(s)), i;
}
function kt(n, t) {
  for (let e = n.length - 1; e >= 0; e--) {
    const i = n[e];
    t -= i.length;
    const s = i.lastIndexOf("\r", i.length - 1 - +(e === n.length - 1)), r = i.lastIndexOf(`
`);
    if (r >= 0 && r > s) {
      const a = r ? i.charCodeAt(r - 1) === 13 : n[e - 1]?.endsWith("\r");
      return t + r - +!!a;
    }
    if (s >= 0 && (e < n.length - 1 || s < i.length - 1)) return t + s;
  }
  return 0;
}
async function et(n, t, e, i) {
  const s = new Uint8Array(4), r = [], a = [], o = [];
  let l = 0, h, u, c = 0, d = 0, p = 0, f = Et, b = 0;
  function m() {
    a.length && (r.push(a.join("")), a.length = 0);
  }
  function x(w, y) {
    try {
      h?.decode(w, { stream: y });
    } catch {
      o.push(ut(u.encoding)), h = void 0;
    }
    const L = u.decode(w, { stream: y });
    if (L.includes("\0")) throw q();
    if (d < U) {
      const M = Math.min(L.length, U - d);
      p += dt(L, M), d += M, d === U && Y(p, d);
    }
    L && (c += L.length, L.length >= 4096 ? (m(), r.push(L)) : (a.push(L), a.length === 128 && m()));
  }
  function v(w) {
    h = ct(w, t, { fatal: !0 }), u = new TextDecoder(h.encoding), x(w, !0);
  }
  for await (let w of n) {
    if (e?.throwIfAborted(), !u) {
      const y = Math.min(w.length, s.length - l);
      if (s.set(w.subarray(0, y), l), l += y, l < s.length) continue;
      v(s), w = w.subarray(y);
    }
    for (let y = 0; y < w.length; y += R)
      x(w.subarray(y, y + R), !0);
    if (i && c >= f) {
      m();
      const y = kt(r, c);
      y > b && (b = y, i({ text: new tt(r.slice(), y), encoding: u.encoding, warnings: o.slice() })), f = c * 2;
    }
  }
  return e?.throwIfAborted(), u || v(s.subarray(0, l)), x(s.subarray(0, 0), !1), Y(p, d), m(), { text: c <= R ? r.join("") : new tt(r, c), encoding: u.encoding, warnings: o };
}
async function* Ct(n, t) {
  const e = n.getReader(), i = () => {
    e.cancel().catch(() => {
    });
  };
  t?.addEventListener("abort", i, { once: !0 });
  let s = !1;
  try {
    for (t?.throwIfAborted(); ; ) {
      const r = await e.read();
      if (t?.throwIfAborted(), r.done) {
        s = !0;
        return;
      }
      yield r.value;
    }
  } finally {
    t?.removeEventListener("abort", i), s || i(), e.releaseLock();
  }
}
async function* Tt(n, t) {
  for (let e = 0; e < n.size; e += R)
    t?.throwIfAborted(), yield new Uint8Array(await X(n.slice(e, e + R).arrayBuffer(), t));
}
async function Mt(n, t, e) {
  const { signal: i } = t;
  i?.throwIfAborted();
  let s = t.descriptor.contentType, r;
  if (typeof n == "string") {
    const a = await fetch(n, { signal: i });
    if (!a.ok || i?.aborted)
      throw a.body?.cancel().catch(() => {
      }), i?.throwIfAborted(), new Error(`Failed to load text preview source: ${a.status} ${a.statusText}`.trim());
    if (/charset\s*=/i.test(s ?? "") || (s = a.headers.get("content-type") ?? s), a.body) return et(Ct(a.body, i), s, i, e);
    r = new Uint8Array(await X(a.arrayBuffer(), i));
  } else if (ArrayBuffer.isView(n))
    r = new Uint8Array(n.buffer, n.byteOffset, n.byteLength);
  else if (n instanceof ArrayBuffer) r = new Uint8Array(n);
  else if (n instanceof Blob) {
    if (/charset\s*=/i.test(s ?? "") || (s = n.type || s), n.size > R) return et(Tt(n, i), s, i, e);
    r = new Uint8Array(await X(n.arrayBuffer(), i));
  } else r = new TextEncoder().encode(String(n));
  return i?.throwIfAborted(), Lt(r, s);
}
const O = 128, P = 18, j = 8e6;
class St {
  constructor(t, e, i) {
    this.root = t, this.text = e, this.options = i, this.starts = new Uint32Array(i.lineCount);
    let s = 1;
    W(e, (l) => {
      this.starts[s++] = l;
    }), this.appendBlocks(0), this.shell.className = "pptxv-native-text-shell", this.shell.dataset.virtual = "true", this.shell.dataset.family = i.family, this.shell.dataset.wrap = String(i.wrap), this.content.className = "pptxv-text-window";
    for (const l of [this.before, this.after])
      l.className = "pptxv-text-spacer", l.setAttribute("aria-hidden", "true");
    this.shell.append(this.before, this.content, this.after), t.replaceChildren(this.shell);
    const r = document.createElement("pre");
    r.className = "pptxv-native-text", r.textContent = "0000000000", r.style.cssText = "position:absolute;visibility:hidden;min-width:0;width:max-content;padding:0;white-space:pre", t.append(r);
    const a = r.getBoundingClientRect();
    r.remove(), this.charWidth = a.width / 10 || this.charWidth, this.lineHeight = a.height || this.lineHeight, this.updateGutter(), this.viewportHeight = t.clientHeight, this.estimateHeights();
    const o = this.controller.signal;
    t.addEventListener("scroll", this.schedule, { passive: !0, signal: o }), t.addEventListener("pointerdown", () => {
      this.allSelected = !1;
    }, { signal: o }), t.addEventListener("keydown", (l) => {
      (l.ctrlKey || l.metaKey) && l.key.toLowerCase() === "a" ? (l.preventDefault(), l.stopPropagation(), this.allSelected = !0, this.selectVisible()) : !["Control", "Meta", "Shift"].includes(l.key) && !((l.ctrlKey || l.metaKey) && l.key.toLowerCase() === "c") && (this.allSelected = !1);
    }, { signal: o }), t.addEventListener("copy", (l) => {
      if (!l.clipboardData) return;
      const h = t.ownerDocument.getSelection(), u = h?.rangeCount ? h.getRangeAt(0) : void 0, c = u && this.selectionOffset(u.startContainer, u.startOffset), d = u && this.selectionOffset(u.endContainer, u.endOffset);
      (this.allSelected || c !== void 0 && d !== void 0 && d > c) && (l.preventDefault(), l.clipboardData.setData("text/plain", this.allSelected ? this.text.slice(0) : this.text.slice(c, d)));
    }, { signal: o }), t.ownerDocument.addEventListener("selectionchange", () => {
      if (!this.allSelected) return;
      const l = t.ownerDocument.getSelection(), h = l?.rangeCount ? l.getRangeAt(0) : void 0;
      this.allSelected = !!(h && h.startContainer === this.content && h.startOffset === 0 && h.endContainer === this.content && h.endOffset === this.content.childNodes.length);
    }, { signal: o }), typeof ResizeObserver < "u" && (this.observer = new ResizeObserver(this.schedule), this.observer.observe(t));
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
    const i = this.root.scrollTop * this.scrollRatio(), s = i > 0 ? this.anchorOffset() : void 0;
    t.charCodeAt(e - 1) === 13 && t.charCodeAt(e) === 10 && (this.starts[this.starts.length - 1] = ++e);
    const r = W(t, void 0, e) - 1;
    if (r > 0) {
      const c = new Uint32Array(this.starts.length + r);
      c.set(this.starts);
      let d = this.starts.length;
      W(t, (p) => {
        c[d++] = p;
      }, e), this.starts = c;
    }
    const { firstLine: a } = this.blocks.pop(), o = this.blocks.length;
    this.appendBlocks(a);
    const l = this.mounted.get(o);
    l && (this.observer?.unobserve(l.body), l.body.remove(), this.mounted.delete(o));
    const h = this.updateGutter(), u = (this.root.clientWidth || 800) !== this.width;
    return this.estimateHeights(h || u ? 0 : o), this.root.scrollTop = i / this.scrollRatio(), (h || u) && s !== void 0 ? this.reveal(s, !0) : this.update(), this.starts.length;
  }
  appendBlocks(t) {
    for (let e = t; e < this.starts.length; e += O) {
      const i = Math.min(this.starts.length, e + O);
      this.blocks.push({ firstLine: e, lastLine: i, start: this.starts[e], end: this.starts[i] ?? this.text.length, height: 0 });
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
      for (const o of a.querySelectorAll(".pptxv-text-line")) {
        const l = o.getBoundingClientRect();
        if (l.height && l.bottom > t) return Number(o.dataset.textStart);
      }
    const e = this.logicalTop(), i = this.blockAt(e), s = this.blocks[i], r = s.firstLine + Math.floor((e - this.prefix[i]) / this.lineHeight);
    return this.starts[Math.min(s.lastLine - 1, r)];
  }
  reveal(t, e = !1) {
    const i = Math.max(0, G(this.starts, t) - 1), s = Math.floor(i / O);
    (!this.mounted.has(s) || e) && (this.root.scrollTop = (P + this.prefix[s]) / this.scrollRatio(), this.update()), e && this.alignLine(this.starts[i]), this.rememberPosition();
  }
  scrollBy(t, e = !1) {
    const i = this.root.scrollTop + t / this.scrollRatio();
    this.root.scrollTop = e && this.compressed ? Math.ceil(i) : i, this.compressed && this.positionContent();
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
    const s = (t.nodeType === Node.ELEMENT_NODE ? t : t.parentElement)?.closest(".pptxv-text-line");
    if (!s || !this.content.contains(s)) return;
    const r = this.root.ownerDocument.createRange();
    return r.selectNodeContents(s), r.setEnd(t, e), Number(s.dataset.textStart) + r.toString().length;
  }
  estimateHeights(t = 0) {
    this.width = this.root.clientWidth || 800;
    const e = Math.max(1, Math.floor((this.width - 36 - this.gutterWidth - 14) / this.charWidth));
    let i = t ? this.widest : 1;
    for (let s = t; s < this.blocks.length; s++) {
      const r = this.blocks[s];
      let a = 0;
      for (let o = r.firstLine; o < r.lastLine; o++) {
        const l = this.starts[o];
        let h = this.starts[o + 1] ?? this.text.length;
        if (h > l) {
          const c = this.text.charCodeAt(h - 1);
          (c === 10 || c === 13) && h--, c === 10 && h > l && this.text.charCodeAt(h - 1) === 13 && h--;
        }
        const u = h - l;
        i = Math.max(i, u), a += this.options.wrap ? Math.max(1, Math.ceil(u / e)) : 1;
      }
      r.height = a * this.lineHeight;
    }
    this.widest = i, this.shell.style.minWidth = this.options.wrap ? "100%" : `${Math.max(this.width, i * this.charWidth + this.gutterWidth + 50)}px`, this.reindex(t), this.positionWindow(this.firstBlock, this.firstBlock + this.mounted.size - 1);
  }
  reindex(t = 0) {
    this.prefix.length = t + 1;
    for (let i = t; i < this.blocks.length; i++)
      this.prefix.push(this.prefix[i] + this.blocks[i].height);
    const e = this.prefix[this.blocks.length] + 2 * P > j;
    e !== this.compressed && (this.compressed = e, this.shell.toggleAttribute("data-compressed", e), this.shell.style.height = e ? `${j}px` : "", e || (this.content.style.top = ""));
  }
  scrollRatio() {
    if (!this.compressed) return 1;
    const t = this.viewportHeight;
    return (this.prefix[this.blocks.length] + 2 * P - t) / Math.max(1, j - t);
  }
  logicalTop() {
    return Math.max(0, this.root.scrollTop * this.scrollRatio() - P);
  }
  positionContent() {
    const t = this.root.scrollTop;
    this.content.style.top = `${P + this.prefix[this.firstBlock] + t * (1 - this.scrollRatio())}px`;
  }
  positionWindow(t, e) {
    this.firstBlock = t, this.compressed ? this.positionContent() : (this.before.style.height = `${this.prefix[t]}px`, this.after.style.height = `${this.prefix[this.blocks.length] - this.prefix[e + 1]}px`);
  }
  blockAt(t) {
    return Math.min(this.blocks.length - 1, Math.max(0, G(this.prefix, t) - 1));
  }
  update(t = !1) {
    if (this.destroyed) return;
    const e = this.root.clientHeight, i = this.compressed && e !== this.viewportHeight, s = (this.root.clientWidth || 800) !== this.width, r = this.root.scrollTop > 0 && e > 0 && this.root.scrollHeight > 0 && this.root.scrollTop + e >= this.root.scrollHeight - 2;
    this.viewportHeight = e;
    let a = this.logicalTop(), o;
    if (s || i) {
      const m = Math.max(0, G(this.starts, this.anchor) - 1), x = Math.floor(m / O);
      o = this.starts[m], s && this.estimateHeights(), this.root.scrollTop = (P + this.prefix[x]) / this.scrollRatio(), a = this.logicalTop(), t = !0;
    }
    const l = Math.max(0, this.blockAt(a) - 1), h = Math.min(this.blocks.length - 1, this.blockAt(a + (e || 600)) + 1);
    let u = t;
    for (const [m, x] of this.mounted)
      (m < l || m > h) && (this.observer?.unobserve(x.body), x.body.remove(), this.mounted.delete(m), u = !0);
    let c = this.content.firstChild;
    for (let m = l; m <= h; m++) {
      let x = this.mounted.get(m);
      if (!x) {
        const v = this.blocks[m], w = document.createElement("div"), y = document.createElement("div"), L = document.createElement("pre");
        w.className = "pptxv-native-text-body", y.className = "pptxv-native-text-gutter", y.setAttribute("aria-hidden", "true"), L.className = "pptxv-native-text", L.dataset.family = this.options.family, L.dataset.wrap = String(this.options.wrap), this.options.language && (L.dataset.language = this.options.language), this.options.render(L, y, this.text.slice(v.start, v.end), v.firstLine, v.lastLine - v.firstLine, v.start), w.append(y, L), x = { body: w, pre: L, start: v.start }, this.mounted.set(m, x), this.observer?.observe(w), u = !0;
      }
      c !== x.body && this.content.insertBefore(x.body, c), c = x.body.nextSibling;
    }
    this.positionWindow(l, h), u && this.options.changed();
    const d = this.blockAt(a), p = this.prefix[d], f = this.root.scrollTop * this.scrollRatio();
    let b = !1;
    for (const [m, { body: x }] of this.mounted) {
      const v = x.getBoundingClientRect().height;
      v && Math.abs(v - this.blocks[m].height) > 0.5 && (this.blocks[m].height = v, b = !0);
    }
    b && (this.reindex(), this.positionWindow(l, h), this.root.scrollTop = r ? this.root.scrollHeight : (f + this.prefix[d] - p) / this.scrollRatio(), this.compressed && this.positionContent(), this.schedule()), o !== void 0 && (this.alignLine(o), this.schedule()), u && this.selectVisible(), this.rememberPosition();
  }
}
function G(n, t) {
  let e = 0, i = n.length;
  for (; e < i; ) {
    const s = e + i >>> 1;
    n[s] <= t ? e = s + 1 : i = s;
  }
  return e;
}
const At = {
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
function Nt(n, t, e) {
  n.setAttribute("aria-label", t), n.title = t, n.innerHTML = `<svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${At[e]}</svg>`;
}
function it(n) {
  const t = Math.max(0, Math.floor(Number.isFinite(n) ? n : 0)), e = Math.floor(t / 60), i = String(t % 60).padStart(2, "0");
  return e >= 60 ? `${Math.floor(e / 60)}:${String(e % 60).padStart(2, "0")}:${i}` : `${e}:${i}`;
}
function Pt(n, t) {
  const { signal: e } = t, i = t.mediaName ?? "video", s = t.translate ?? ((g) => g), r = /* @__PURE__ */ new Map(), a = (g, k) => {
    r.set(g, k), g.setAttribute("aria-label", s(k)), (g instanceof HTMLButtonElement || g instanceof HTMLSelectElement) && (g.title = s(k));
  }, o = (g, k, B) => {
    Nt(g, s(k), B), r.set(g, k);
  }, l = document.createElement("div");
  l.className = "pptxv-video-controls", l.dataset.previewControls = "", l.setAttribute("role", "group"), a(l, i === "video" ? "Video controls" : "Panorama video controls");
  const h = document.createElement("div");
  h.className = "panoramav-view-controls", h.dataset.previewControls = "", h.setAttribute("role", "group"), a(h, "Panorama view controls");
  const u = (g, k, B, I) => {
    const A = document.createElement("button");
    return A.type = "button", o(A, k, B), A.addEventListener("click", I, { signal: e }), g.append(A), A;
  };
  let c, d = !1;
  const p = document.createElement("input");
  p.className = "pptxv-video-timeline", p.type = "range", p.min = "0", p.step = "0.01", a(p, "Playback position");
  const f = document.createElement("output");
  f.className = "pptxv-video-time";
  const b = (g) => {
    f.value = `${it(g)} / ${it(c.duration)}`, p.setAttribute("aria-valuetext", f.value), p.style.setProperty("--pptxv-video-progress", `${c.duration > 0 ? Math.min(100, g / c.duration * 100) : 0}%`);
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
  }, { signal: e }), l.append(p);
  const m = document.createElement("div");
  m.className = "pptxv-video-control-row";
  const x = u(m, "Play", "play", t.togglePlayback), v = u(m, "Rewind 5 seconds", "backward", () => t.seek(c.currentTime - 5)), w = u(m, "Forward 5 seconds", "forward", () => t.seek(c.currentTime + 5));
  v.className = w.className = "pptxv-video-skip", m.append(f);
  const y = document.createElement("span");
  y.className = "pptxv-video-control-spacer", m.append(y);
  const L = document.createElement("div");
  L.className = "pptxv-video-volume";
  const M = u(L, "Unmute", "muted", t.toggleMuted), C = document.createElement("input");
  C.type = "range", C.min = "0", C.max = "1", C.step = "0.01", a(C, "Volume"), C.addEventListener("input", () => t.setVolume(Number(C.value)), { signal: e }), L.append(C), m.append(L);
  const S = document.createElement("select");
  S.className = "pptxv-video-rate", a(S, "Playback speed");
  for (const g of [0.5, 1, 1.5, 2]) {
    const k = document.createElement("option");
    k.value = String(g), k.textContent = `${g}×`, S.append(k);
  }
  S.addEventListener("change", () => t.setPlaybackRate(Number(S.value)), { signal: e }), m.append(S);
  let Z = !1;
  const D = u(m, "Enter fullscreen", "fullscreen", () => {
    t.fullscreen().catch(() => {
      Z = !0, F();
    });
  });
  D.disabled = !n.requestFullscreen;
  const F = () => {
    const g = document.fullscreenElement === n;
    o(D, g ? "Exit fullscreen" : "Enter fullscreen", g ? "exitFullscreen" : "fullscreen"), (D.disabled || Z) && (D.title = s("Fullscreen is unavailable in this browser"));
  };
  document.addEventListener("fullscreenchange", F, { signal: e }), F(), l.append(m);
  let _, z;
  return t.zoom && t.resetView && (_ = u(h, "Zoom out", "zoomOut", () => t.zoom?.(-0.2)), z = u(h, "Zoom in", "zoomIn", () => t.zoom?.(0.2)), u(h, "Reset view", "reset", t.resetView), n.append(h)), n.append(l), n.classList.add("pptxv-has-video-controls"), n.tabIndex = 0, n.addEventListener("keydown", (g) => {
    if (!(g.altKey || g.ctrlKey || g.metaKey || g.shiftKey || g.target !== n)) {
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
          D.click();
          break;
        default:
          return;
      }
      g.preventDefault();
    }
  }, { signal: e }), {
    refreshTranslations() {
      r.forEach((g, k) => a(k, g)), F();
    },
    addControl(g) {
      m.insertBefore(g, S);
    },
    sync(g) {
      const k = !c || c.paused !== g.paused, B = !c || c.audioAvailable !== g.audioAvailable || c.muted !== g.muted || c.volume !== g.volume;
      c = g, k && o(x, c.paused ? "Play" : "Pause", c.paused ? "play" : "pause");
      const I = Number.isFinite(c.duration) ? Math.max(0, c.duration) : 0;
      if (p.max = String(I || 0.1), p.disabled = v.disabled = w.disabled = I <= 0, d || (p.value = String(Math.min(c.currentTime, I)), b(c.currentTime)), B) {
        const A = c.muted || c.volume === 0;
        o(M, c.audioAvailable ? A ? "Unmute" : "Mute" : "Audio unavailable for this panorama preview", A ? "muted" : "volume"), M.disabled = C.disabled = !c.audioAvailable, C.hidden = !c.audioAvailable, C.value = String(c.muted ? 0 : c.volume), C.setAttribute("aria-valuetext", `${Math.round(Number(C.value) * 100)}%`);
      }
      S.value = String(c.playbackRate), _ && (_.disabled = (c.scale ?? 1) <= 0.5), z && (z.disabled = (c.scale ?? 1) >= 2.4);
    },
    remove() {
      l.remove(), h.remove(), n.classList.remove("pptxv-has-video-controls"), n.removeAttribute("tabindex");
    }
  };
}
function H(n, t) {
  return t !== void 0 && Number.isFinite(t) && t > 0 ? t : Number.isFinite(n) ? n : void 0;
}
function Rt(n, t, e, i, s = (r) => r) {
  const r = s, a = [], o = t.controls;
  t.controls = !1;
  const l = Pt(n, {
    signal: e,
    translate: s,
    togglePlayback: () => {
      t.paused ? t.play().catch(() => {
      }) : t.pause();
    },
    seek: (d) => {
      const p = H(t.duration, i);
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
      document.fullscreenElement === n ? await document.exitFullscreen?.() : await n.requestFullscreen?.();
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
      const b = r(document.pictureInPictureElement === t ? "Exit picture in picture" : "Picture in picture");
      d.title = p ? r("Picture in picture is unavailable for this video") : b, d.setAttribute("aria-label", b);
    };
    t.addEventListener("enterpictureinpicture", f, { signal: e }), t.addEventListener("leavepictureinpicture", f, { signal: e });
    for (const b of ["loadedmetadata", "loadeddata", "resize"])
      t.addEventListener(b, () => {
        d.disabled = !t.videoWidth;
      }, { signal: e });
    d.disabled = !t.videoWidth, a.push(f), f(), l.addControl(d);
  }
  const h = document.createElement("select");
  h.className = "pptxv-video-rate pptxv-video-captions";
  const u = () => {
    h.setAttribute("aria-label", r("Subtitles")), h.title = r("Subtitles");
    const d = Array.from(t.textTracks).filter((f) => f.kind === "subtitles" || f.kind === "captions");
    h.hidden = d.length === 0, h.replaceChildren();
    const p = document.createElement("option");
    p.value = "-1", p.textContent = r("Subtitles off"), h.append(p), d.forEach((f, b) => {
      const m = document.createElement("option");
      m.value = String(b), m.textContent = f.label || f.language || r("Subtitles {number}").replace("{number}", String(b + 1)), h.append(m);
    }), h.value = String(d.findIndex((f) => f.mode === "showing"));
  };
  h.addEventListener("change", () => {
    Array.from(t.textTracks).filter((p) => p.kind === "subtitles" || p.kind === "captions").forEach((p, f) => {
      p.mode = f === Number(h.value) ? "showing" : "disabled";
    });
  }, { signal: e });
  for (const d of ["addtrack", "removetrack", "change"]) t.textTracks.addEventListener?.(d, u, { signal: e });
  l.addControl(h), u();
  const c = () => l.sync({
    currentTime: t.currentTime,
    duration: H(t.duration, i) ?? 0,
    paused: t.paused,
    muted: t.muted,
    volume: t.volume,
    playbackRate: t.playbackRate,
    audioAvailable: !0
  });
  for (const d of ["loadedmetadata", "durationchange", "timeupdate", "seeked", "play", "pause", "ended", "volumechange", "ratechange"])
    t.addEventListener(d, c, { signal: e });
  return e.addEventListener("abort", () => {
    l.remove(), t.controls = o;
  }, { once: !0 }), c(), {
    refreshTranslations() {
      l.refreshTranslations(), a.forEach((d) => d()), u();
    }
  };
}
const Dt = /* @__PURE__ */ new Set(["png", "jpg", "jpeg", "gif", "webp", "avif", "apng", "ico", "svg", "bmp"]), Bt = /* @__PURE__ */ new Set(["html", "htm", "shtml", "xhtml", "xht", "xhtm"]), It = /* @__PURE__ */ new Set(["mp4", "webm", "mov", "m4v", "ogv", "mkv", "avi", "mpeg", "mpg", "3gp"]), pt = /* @__PURE__ */ new Set(["mp3", "wav", "aac", "m4a", "flac", "ogg", "oga", "opus"]), Wt = {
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
}, Ft = /* @__PURE__ */ new Set(["txt", "log", "text"]), Ot = /* @__PURE__ */ new Set([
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
]), st = 2e5, Ut = new Set(
  "bash cmake conf config cfg cnf dockerfile env fish hcl make mk nix npmrc pl powershell py qmd r rb rego sh toml yaml yarnrc zsh".split(
    " "
  )
), nt = new Set("ada haskell hs lua sql".split(" ")), Ht = new Set("asm clj ini lisp scm".split(" ")), $t = new Set(
  "asciidoc markdown mdx restructuredtext roff textile wiki xml".split(" ")
), _t = new Set(
  `abstract and as async await begin break by case catch class const continue crate create def default defer delete do
  drop elif else end enum ensure except export extends false final finally fn for foreach from fun func get global go
  group having if implements import in include inner insert instanceof interface into is join lambda left let limit loop
  map match mod move mut namespace new nil nonlocal not null of on operator or order outer override package pass private
  protected public raise readonly ref return right select self set static struct super switch table then this throw trait
  true try type typeof undefined union unsafe update use using values var view virtual void when where while with yield`.trim().split(/\s+/)
), zt = new Set("false infinity nan nil none null true undefined".split(" ")), jt = new Set(
  "any bigint bool boolean byte char date datetime decimal double float int integer long never number object short string symbol unknown void".split(
    " "
  )
), Gt = /"(?:\\[\s\S]|[^"\\])*"|'(?:\\[\s\S]|[^'\\])*'|`(?:\\[\s\S]|[^`\\])*`/.source, Vt = /\b(?:0[xX][\dA-Fa-f](?:_?[\dA-Fa-f])*|0[bB][01](?:_?[01])*|0[oO][0-7](?:_?[0-7])*|\d(?:_?\d)*(?:\.\d(?:_?\d)*)?(?:[eE][+-]?\d(?:_?\d)*)?)n?\b/.source, Xt = /[A-Za-z_$][\w$-]*/.source, Yt = /[\[\](){}.,;:+*\/%=&|!<>?~^-]+/.source;
class $ {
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
    await we(this.root);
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
    for (const i of this.listeners[t])
      i(e);
  }
  setLoading(t) {
    t.loading = !0, t.error = null, this.emit("loading", t), this.emit("statechange", t);
  }
  beginElementLoad(t, e, i) {
    this.stopElementLoad();
    const s = new AbortController();
    this.elementLoadController = s;
    const r = () => s.abort();
    return s.signal.addEventListener("abort", () => {
      e.signal?.removeEventListener("abort", r), i(), this.revokeCreatedUrl(), this.root.replaceChildren(), t.loading = !1, this.elementLoadController === s && (this.elementLoadController = null, this.emit("statechange", t));
    }, { once: !0 }), e.signal?.addEventListener("abort", r, { once: !0 }), this.setLoading(t), e.signal?.aborted && s.abort(), s.signal;
  }
  stopElementLoad() {
    const t = this.elementLoadController;
    this.elementLoadController = null, t?.abort();
  }
  setError(t, e) {
    const i = e instanceof Error ? e : new Error(String(e));
    throw t.loading = !1, t.error = i.message, this.emit("error", i), this.emit("statechange", t), i;
  }
  sourceToUrl(t, e) {
    if (this.revokeCreatedUrl(), typeof t == "string")
      return t;
    const i = t instanceof Blob ? t : new Blob([K(t)], e ? { type: e } : void 0);
    return this.createdUrl = URL.createObjectURL(i), this.createdUrl;
  }
  revokeCreatedUrl() {
    this.createdUrl && (URL.revokeObjectURL(this.createdUrl), this.createdUrl = null);
  }
}
class qt extends $ {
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
    const i = this.beginElementLoad(this.state, e, () => {
      this.stopPanDrag(), this.image?.removeAttribute("src"), this.image = null;
    });
    try {
      N(i);
      const s = document.createElement("img");
      s.className = "pptxv-native-image", s.alt = e.descriptor.name ?? "Image preview", s.decoding = "async", s.draggable = !1, s.addEventListener("dragstart", (r) => r.preventDefault(), { signal: i }), s.addEventListener("load", () => {
        i.aborted || (this.state.naturalWidth = s.naturalWidth || void 0, this.state.naturalHeight = s.naturalHeight || void 0, this.state.loading = !1, this.state.error = null, this.applyImageStyle(), this.emit("rendered", this.state), this.emit("statechange", this.state), !i.aborted && /^(?:jpg|jpeg)$/.test(e.route?.sourceFormat ?? e.descriptor.extension ?? "") && this.options.motionPhoto?.(t, s, i, this.options.translate).catch(() => {
        }));
      }, { signal: i }), s.addEventListener("error", () => {
        if (i.aborted) return;
        this.stopElementLoad();
        const r = new Error("Failed to load image preview.");
        this.state.loading = !1, this.state.error = r.message, this.emit("error", r), this.emit("statechange", this.state);
      }, { signal: i }), this.image = s, s.src = this.sourceToUrl(t, e.descriptor.contentType), this.root.className = "pptxv-native-preview pptxv-native-preview--image", this.root.replaceChildren(s), this.applyImageStyle(), gt(this.root, {
        getScale: () => this.state.scale,
        setScale: (r, a) => this.zoomAt(r, a),
        pan: (r, a) => this.pan(r, a),
        enabled: () => !this.state.loading && !this.state.error,
        signal: i
      });
    } catch (s) {
      if (i.aborted) {
        e.signal?.aborted && N(i);
        return;
      }
      this.stopElementLoad(), this.setError(this.state, s);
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
    const i = Math.max(0.05, t);
    if (e && this.scale > 0) {
      const s = e.x - this.root.clientWidth / 2, r = e.y - this.root.clientHeight / 2, a = i / this.scale;
      this.state.panX = s - (s - this.state.panX) * a, this.state.panY = r - (r - this.state.panY) * a;
    }
    this.scale = i, this.state.scale = this.scale, this.fitMode = "none", this.applyImageStyle(), this.emit("statechange", this.state);
  }
  fit(t = "contain") {
    this.fitMode = t, t !== "none" && (this.image && (this.image.style.width = "", this.image.style.height = ""), this.state.scale = 1, this.scale = 1, this.state.panX = 0, this.state.panY = 0), this.applyImageStyle(), this.emit("statechange", this.state);
  }
  rotate(t = 90) {
    Number.isFinite(t) && (this.state.rotation = be(this.state.rotation + t), this.applyImageStyle(), this.emit("statechange", this.state));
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
    const e = this.root.getBoundingClientRect(), i = t.deltaY * (t.deltaMode === 1 ? 16 : t.deltaMode === 2 ? this.root.clientHeight : 1);
    this.zoomAt(Math.min(8, Math.max(0.1, this.scale * Math.exp(-i * 2e-3))), {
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
  startPanDrag(t, e, i) {
    if (this.panDrag = {
      pointerId: t,
      x: e,
      y: i
    }, this.root.classList.add("is-panning"), t === -1) {
      window.addEventListener("mousemove", this.handleMouseMove), window.addEventListener("mouseup", this.handleMouseEnd);
      return;
    }
    window.addEventListener("pointermove", this.handlePointerMove), window.addEventListener("pointerup", this.handlePointerEnd), window.addEventListener("pointercancel", this.handlePointerEnd);
  }
  movePanDrag(t, e, i) {
    if (!this.panDrag || this.panDrag.pointerId !== t)
      return;
    const s = e - this.panDrag.x, r = i - this.panDrag.y;
    this.panDrag = {
      pointerId: t,
      x: e,
      y: i
    }, this.pan(s, r);
  }
  stopPanDrag(t) {
    t != null && this.root.releasePointerCapture?.(t), window.removeEventListener("pointermove", this.handlePointerMove), window.removeEventListener("pointerup", this.handlePointerEnd), window.removeEventListener("pointercancel", this.handlePointerEnd), window.removeEventListener("mousemove", this.handleMouseMove), window.removeEventListener("mouseup", this.handleMouseEnd), this.root.classList.remove("is-panning"), this.panDrag = null;
  }
}
class Kt extends $ {
  constructor(t, e = {}) {
    super(t), this.options = e, this.root.tabIndex = 0, this.container = document.createElement("div"), this.container.className = "pptxv-text-container";
    const i = document.createElement("div");
    i.className = "pptxv-text-controls", i.dataset.previewControls = "", this.findControls = new xt(this.root, {
      state: () => this.state.search,
      find: (s) => this.find(s),
      reset: (s) => this.resetSearch(s),
      next: (s) => this.findNext(s),
      translate: (s) => this.options.translate?.(s) ?? s
    }), this.wrapButton.type = "button", this.wrapButton.addEventListener("click", () => this.setWrap(!this.state.wrap)), i.append(this.findControls.element, this.wrapButton), this.container.append(i, this.root), this.host.replaceChildren(this.container), this.refreshTranslations();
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
    const i = ++this.loadGeneration;
    this.loadController?.abort(), this.removeAbortListener?.(), this.releaseTextWindow(), this.text = "", this.pre = null, this.marks = [], this.findControls.close(), this.resetSearch("", !1);
    const s = new AbortController();
    this.loadController = s;
    const r = () => {
      s.abort(), i === this.loadGeneration && (this.discardText(), this.state.loading = !1, this.emit("statechange", this.getState()));
    };
    e.signal?.addEventListener("abort", r, { once: !0 });
    const a = () => e.signal?.removeEventListener("abort", r);
    this.removeAbortListener = a;
    const o = e.route?.family === "code";
    this.state = {
      ...this.state,
      loading: !1,
      error: null,
      title: e.descriptor.name,
      family: o ? "code" : "text",
      warnings: [],
      encoding: void 0,
      capabilities: { ...this.state.capabilities, codeHighlight: o },
      language: o ? ue(e.route?.sourceFormat) : void 0,
      lineCount: void 0,
      wrap: !o
    }, this.root.replaceChildren(), this.setLoading(this.state), this.refreshTranslations();
    try {
      e.signal?.aborted && r(), V(s.signal);
      const l = await Mt(
        t,
        { ...e, signal: s.signal },
        this.options.virtual === !1 ? void 0 : (c) => {
          i !== this.loadGeneration || s.signal.aborted || (this.showDecodedText(c), this.emit("statechange", this.getState()));
        }
      );
      if (i !== this.loadGeneration) return;
      V(s.signal), this.state.search.pageCount = 1, this.state.loading = !1, this.state.error = null, this.showDecodedText(l);
      const h = this.state.search?.query, u = this.searchGeneration;
      l.warnings.length && this.emit("warnings", l.warnings.slice()), this.emit("rendered", this.getState()), this.emit("statechange", this.getState()), h?.trim() && i === this.loadGeneration && u === this.searchGeneration && !s.signal.aborted && this.find(h);
    } catch (l) {
      if (i !== this.loadGeneration) return;
      this.discardText(), this.state.loading = !1, V(s.signal), this.setError(this.state, l);
    } finally {
      (i !== this.loadGeneration || !this.pre && !this.textWindow) && (a(), i === this.loadGeneration && (this.loadController = null, this.removeAbortListener = null));
    }
  }
  discardText() {
    this.releaseTextWindow(), this.root.replaceChildren(), this.text = "", this.pre = null, this.marks = [], this.state.encoding = void 0, this.state.lineCount = void 0, this.state.warnings = [], this.resetSearch("", !1);
  }
  showDecodedText(t) {
    if (this.state.encoding = t.encoding, this.state.warnings = t.warnings, this.textWindow && (this.state.family !== "code" || this.text.length > st)) {
      this.text = t.text, this.state.lineCount = this.textWindow.append(this.text);
      return;
    }
    const { scrollTop: e, scrollLeft: i } = this.root, s = e > 0 ? this.textWindow?.anchorOffset() : void 0;
    this.text = t.text, this.state.lineCount = W(this.text), this.renderText(), s !== void 0 && this.textWindow ? this.textWindow.reveal(s, !0) : this.root.scrollTop = e, this.root.scrollLeft = i;
  }
  setWrap(t) {
    if (!this.pre && !this.textWindow || this.state.wrap === t) return;
    const e = this.root.scrollTop, i = this.textWindow?.anchorOffset();
    this.state.wrap = t, this.renderText(), i !== void 0 && this.textWindow ? this.textWindow.reveal(i, !0) : this.root.scrollTop = e, this.refreshTranslations(), this.emit("statechange", this.getState());
  }
  releaseTextWindow() {
    this.textWindow?.destroy(), this.textWindow = void 0;
  }
  renderText() {
    this.releaseTextWindow(), this.pre = null, this.marks = [], this.root.className = "pptxv-native-preview pptxv-native-preview--text";
    const t = this.state.family === "code" && this.text.length <= st ? this.text.slice(0) : void 0, e = t !== void 0 ? pe(t, this.state.language) : void 0, i = this.state.lineCount ?? 0;
    if (this.options.virtual !== !1 && i > 500) {
      this.textWindow = new St(this.root, this.text, {
        family: this.state.family,
        wrap: this.state.wrap,
        language: this.state.language,
        lineCount: i,
        render: (h, u, c, d, p, f) => {
          e ? ht(h, t, e, f, f + c.length) : h.textContent = c, h.dataset.highlighted = String(t !== void 0), rt(h, u, c, { firstLine: d, lineCount: p, offset: f });
        },
        changed: () => this.applyMatches(!1)
      }), this.textWindow.refresh(), this.applyMatches();
      return;
    }
    const s = document.createElement("div");
    s.className = "pptxv-native-text-shell", s.dataset.family = this.state.family, s.dataset.wrap = String(this.state.wrap);
    const r = document.createElement("div");
    r.className = "pptxv-native-text-body";
    const a = document.createElement("div");
    a.className = "pptxv-native-text-gutter", a.setAttribute("aria-hidden", "true"), a.textContent = Array.from({ length: i }, (h, u) => String(u + 1)).join(`
`);
    const o = document.createElement("pre");
    o.className = "pptxv-native-text", o.dataset.family = this.state.family, o.dataset.wrap = String(this.state.wrap), this.state.language && (o.dataset.language = this.state.language);
    const l = t ?? this.text.slice(0);
    e ? ht(o, l, e, 0, l.length) : o.textContent = l, o.dataset.highlighted = String(t !== void 0), this.state.wrap && rt(o, a, l), r.append(a, o), s.append(r), this.pre = o, this.marks = [], this.root.className = "pptxv-native-preview pptxv-native-preview--text", this.root.replaceChildren(s), this.applyMatches();
  }
  resetSearch(t = "", e = !0) {
    this.findControls.cancelPending();
    const i = ++this.searchGeneration;
    return this.matches = [], this.clearMarks(), this.state.search = {
      query: t,
      searching: !1,
      total: 0,
      activeIndex: -1,
      pagesScanned: 0,
      pageCount: !this.state.loading && (this.pre || this.textWindow) ? 1 : 0,
      truncated: !1
    }, this.findControls.update(), e && this.emit("statechange", this.getState()), i;
  }
  async find(t) {
    this.findControls.setQuery(t);
    const e = this.resetSearch(t), i = this.text;
    if (e !== this.searchGeneration || this.state.loading || !this.pre && !this.textWindow || !t.trim()) return;
    const s = this.state.search, r = [], a = () => e === this.searchGeneration;
    s.searching = !0, this.findControls.update(), this.emit("statechange", this.getState());
    const o = new RegExp(t.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "giu"), l = 256 * 1024;
    let h = 0;
    for (let u = 0; u < i.length; u += l) {
      if (!a()) return;
      const c = Math.min(i.length, u + l), d = i.slice(u, c + t.length - 1);
      o.lastIndex = Math.max(0, h - u);
      for (let p = o.exec(d); p && p.index < c - u; p = o.exec(d)) {
        if (r.length === 1e4) {
          s.truncated = !0;
          break;
        }
        h = u + p.index + p[0].length, r.push({ start: u + p.index, end: h });
      }
      if (s.truncated) break;
      c < i.length && await new Promise((p) => setTimeout(p, 0));
    }
    a() && (this.matches = r, s.total = r.length, s.activeIndex = r.length ? 0 : -1, s.pagesScanned = 1, s.searching = !1, this.applyMatches(), this.findControls.update(), this.emit("statechange", this.getState()));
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
      for (const { pre: e, start: i } of this.textWindow?.views() ?? (this.pre ? [{ pre: this.pre, start: 0 }] : [])) this.highlightText(e, i);
      this.activateMatch(t);
    }
  }
  highlightText(t, e) {
    const i = document.createTreeWalker(t, NodeFilter.SHOW_TEXT), s = [];
    for (let o = i.nextNode(); o; o = i.nextNode()) s.push(o);
    let r = e, a = 0;
    for (; a < this.matches.length && this.matches[a].end <= r; ) a++;
    for (const o of s) {
      const l = o.data, h = r + l.length;
      for (; a < this.matches.length && this.matches[a].end <= r; ) a++;
      const u = document.createDocumentFragment();
      let c = 0;
      for (let d = a; d < this.matches.length && this.matches[d].start < h; d++) {
        const p = this.matches[d], f = Math.max(0, p.start - r), b = Math.min(l.length, p.end - r);
        if (b <= f) continue;
        u.append(document.createTextNode(l.slice(c, f)));
        const m = document.createElement("mark");
        m.className = "pptxv-text-match", m.dataset.matchIndex = String(d), m.textContent = l.slice(f, b), u.append(m), this.marks.push(m), c = b;
      }
      c && (u.append(document.createTextNode(l.slice(c))), o.replaceWith(u)), r = h;
    }
  }
  activateMatch(t = !0) {
    const e = this.matches[this.state.search?.activeIndex ?? -1];
    t && e && this.textWindow?.reveal(e.start);
    let i;
    for (const a of this.marks) {
      const o = Number(a.dataset.matchIndex) === this.state.search?.activeIndex;
      a.classList.toggle("is-active", o), o && !i && (i = a);
    }
    if (!i || !t) return;
    const s = i.getBoundingClientRect(), r = this.root.getBoundingClientRect();
    if (s.top < r.top || s.bottom > r.bottom) {
      const a = s.top - r.top - this.root.clientHeight / 2;
      this.textWindow ? this.textWindow.scrollBy(a) : this.root.scrollTop += a;
    }
    (s.left < r.left || s.right > r.right) && (this.root.scrollLeft += s.left - r.left - this.root.clientWidth / 2), this.textWindow?.rememberPosition();
  }
  destroy() {
    this.loadGeneration++, this.loadController?.abort(), this.loadController = null, this.removeAbortListener?.(), this.removeAbortListener = null, this.releaseTextWindow(), this.text = "", this.pre = null, this.marks = [], this.resetSearch("", !1), this.findControls.destroy(), this.state.loading = !1, super.destroy(), this.container.parentElement === this.host && this.host.replaceChildren();
  }
  getState() {
    return { ...this.state, warnings: this.state.warnings.slice(), search: this.state.search ? { ...this.state.search } : void 0 };
  }
}
function rt(n, t, e, i) {
  const s = i?.lineCount ?? W(e), r = i?.firstLine ?? 0, a = e.matchAll(/[^\r\n]*(?:\r\n|\r|\n|$)/g), o = document.createDocumentFragment(), l = document.createDocumentFragment(), h = [...n.childNodes];
  let u = 0, c = 0, d = i?.offset ?? 0;
  for (let p = 0; p < s; p++) {
    const f = a.next().value?.[0] ?? "", b = document.createElement("span");
    b.className = "pptxv-text-line", b.style.gridRow = String(p + 1), b.dataset.textStart = String(d), d += f.length;
    let m = f.length;
    for (; m > 0 && u < h.length; ) {
      const v = h[u], w = v.textContent ?? "", y = Math.min(m, w.length - c), L = w.slice(c, c + y);
      if (v.nodeType === Node.TEXT_NODE) b.append(document.createTextNode(L));
      else {
        const M = v.cloneNode(!1);
        M.textContent = L, b.append(M);
      }
      m -= y, c += y, c === w.length && (c = 0, u++);
    }
    const x = document.createElement("span");
    x.className = "pptxv-text-number", x.style.gridRow = String(p + 1), x.textContent = String(r + p + 1) + (p < s - 1 ? `
` : ""), l.append(x), o.append(b);
  }
  n.replaceChildren(o), t.replaceChildren(l);
}
class Zt extends $ {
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
    const i = this.beginElementLoad(this.state, e, () => {
      this.frame?.removeAttribute("src"), this.frame = null;
    });
    try {
      N(i);
      const s = document.createElement("iframe");
      s.className = "pptxv-native-html-frame", s.title = e.descriptor.name ?? "HTML preview", s.setAttribute("sandbox", "allow-same-origin allow-popups"), s.referrerPolicy = "no-referrer", s.addEventListener("load", () => {
        i.aborted || (this.state.loading = !1, this.state.error = null, this.emit("rendered", this.state), this.emit("statechange", this.state));
      }, { signal: i }), s.addEventListener("error", () => {
        if (i.aborted) return;
        this.stopElementLoad();
        const r = new Error("Failed to load HTML preview.");
        this.state.loading = !1, this.state.error = r.message, this.emit("error", r), this.emit("statechange", this.state);
      }, { signal: i }), this.frame = s, s.src = this.sourceToHtmlUrl(t, e), this.root.className = "pptxv-native-preview pptxv-native-preview--html", this.root.replaceChildren(s);
    } catch (s) {
      if (i.aborted) {
        e.signal?.aborted && N(i);
        return;
      }
      this.stopElementLoad(), this.setError(this.state, s);
    }
  }
  getState() {
    return this.state;
  }
  sourceToHtmlUrl(t, e) {
    if (typeof t == "string" && (le(t) || !he(t)))
      return t;
    this.revokeCreatedUrl();
    const i = t instanceof Blob ? t : new Blob([se(t)], {
      type: e.descriptor.contentType ?? "text/html"
    });
    return this.createdUrl = URL.createObjectURL(i), this.createdUrl;
  }
}
class Qt extends $ {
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
    const i = ce(e);
    this.durationSeconds = i === "audio" ? void 0 : e.descriptor.durationSeconds, this.state = {
      ...this.state,
      loading: !1,
      error: null,
      title: e.descriptor.name,
      family: i,
      capabilities: {
        ...this.state.capabilities,
        fullscreen: i !== "audio",
        subtitles: i !== "audio"
      },
      duration: H(NaN, this.durationSeconds),
      currentTime: 0,
      paused: !0,
      playbackRate: 1
    };
    const s = this.beginElementLoad(this.state, e, () => this.releaseMedia());
    try {
      N(s);
      const r = document.createElement(i === "audio" ? "audio" : "video");
      this.media = r, r.className = `pptxv-native-media pptxv-native-media--${i === "audio" ? "audio" : "video"}`, r.controls = !0, r.preload = "metadata", r instanceof HTMLVideoElement && (r.playsInline = !0), r.muted = this.state.muted, r.volume = this.state.volume;
      const a = de(e);
      r.dataset.contentType = a ?? "", r.dataset.sourceFormat = T(e.route?.sourceFormat ?? e.descriptor.extension ?? "");
      const o = this.sourceToUrl(t, a);
      let l = !1, h;
      const u = () => {
        s.aborted || (this.syncMediaState(r), !l && (i === "audio" || r.videoWidth > 0) && (l = !0, this.state.loading = !1, this.emit("rendered", this.state)), this.emit("statechange", this.state));
      };
      r.addEventListener("loadedmetadata", u, { signal: s });
      for (const d of ["loadeddata", "canplay", "resize"]) r.addEventListener(d, u, { signal: s });
      for (const d of ["timeupdate", "durationchange", "seeking", "seeked", "ended", "ratechange"])
        r.addEventListener(d, () => {
          s.aborted || (this.syncMediaState(r), this.emit("statechange", this.state));
        }, { signal: s });
      r.addEventListener("play", () => {
        s.aborted || (this.syncMediaState(r), this.emit("statechange", this.state));
      }, { signal: s }), r.addEventListener("pause", () => {
        s.aborted || (this.syncMediaState(r), this.emit("statechange", this.state));
      }, { signal: s }), r.addEventListener("volumechange", () => {
        s.aborted || (this.syncMediaState(r), this.emit("statechange", this.state));
      }, { signal: s });
      const c = (d = !1) => {
        if (s.aborted) return;
        this.stopElementLoad();
        const p = new Error(
          d ? "The browser cannot decode this video codec. Use a compatible browser or an optional media converter." : a ? `Failed to load media preview (${a}). The browser may not support this codec.` : "Failed to load media preview. The browser may not support this codec."
        );
        this.state.loading = !1, this.state.error = p.message, this.emit("error", p), this.emit("statechange", this.state);
      };
      if (r.addEventListener("error", () => c(), { signal: s }), i !== "audio") {
        document.addEventListener("visibilitychange", () => {
          h = void 0;
        }, { signal: s }), r.addEventListener("loadeddata", () => {
          r.videoWidth || c(!0);
        }, { signal: s }), r.addEventListener("timeupdate", () => {
          s.aborted || (document.visibilityState === "hidden" || r.paused || r.seeking || r.ended || r.readyState < 3 || r.videoWidth > 0 ? h = void 0 : !h || r.currentTime < h.time ? h = { at: performance.now(), time: r.currentTime } : performance.now() - h.at >= 1500 && r.currentTime > h.time && c(!0));
        }, { signal: s });
        for (const d of ["pause", "seeking", "ended"]) r.addEventListener(d, () => {
          h = void 0;
        }, { signal: s });
      }
      if (a) {
        const d = document.createElement("source");
        d.addEventListener("error", () => c(), { signal: s }), d.src = o, a !== "video/quicktime" && (d.type = a), r.appendChild(d);
      } else
        r.src = o;
      if (this.root.className = `pptxv-native-preview pptxv-native-preview--${i === "audio" ? "audio" : "video"}`, this.root.replaceChildren(r), r instanceof HTMLVideoElement && (this.videoPlayer = Rt(this.root, r, s, this.durationSeconds, this.options.translate)), i === "audio") {
        const d = new yt(r, e, this.options, s);
        this.audioPlayer = d, this.root.replaceChildren(d.element);
        const p = ne(t).then((f) => {
          if (f && !s.aborted) {
            const b = new Blob([K(f.bytes)], { type: f.mimeType });
            d.setCover(b);
          }
        }).catch(() => {
        });
        if (await Promise.all([p, d.loadCompanions()]), s.aborted) {
          e.signal?.aborted && N(s);
          return;
        }
      }
    } catch (r) {
      if (s.aborted) {
        e.signal?.aborted && N(s);
        return;
      }
      this.stopElementLoad(), this.setError(this.state, r);
    }
  }
  getState() {
    return this.state;
  }
  syncMediaState(t) {
    this.state.duration = H(t.duration, this.durationSeconds), this.state.currentTime = t.currentTime || 0, this.state.paused = t.paused, this.state.muted = t.muted, this.state.volume = t.volume, this.state.playbackRate = t.playbackRate, this.state.error = null;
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
function Jt() {
  return {
    id: "image",
    family: "image",
    supports: (n) => Dt.has(T(n)),
    createSession: (n, t) => new qt(n, t)
  };
}
function te() {
  return {
    id: "text",
    family: "text",
    supports: (n) => Ft.has(T(n)) || Ot.has(T(n)),
    createSession: (n, t) => new Kt(n, t)
  };
}
function ee() {
  return {
    id: "media",
    family: "video",
    supports: (n) => It.has(T(n)) || pt.has(T(n)),
    createSession: (n, t) => new Qt(n, t)
  };
}
function ie() {
  return {
    id: "html",
    family: "html",
    supports: (n) => Bt.has(T(n)),
    createSession: (n) => new Zt(n)
  };
}
function xe() {
  return [Jt(), te(), ee(), ie()];
}
function V(n) {
  if (n.aborted) throw new DOMException("Text preview loading aborted.", "AbortError");
}
function N(n) {
  if (n.aborted) throw new DOMException("Preview loading aborted.", "AbortError");
}
function se(n) {
  return typeof n == "string" ? n : ArrayBuffer.isView(n) ? K(n) : (n instanceof ArrayBuffer, n);
}
function K(n) {
  if (ArrayBuffer.isView(n)) {
    const t = mt(n);
    if (t.buffer instanceof ArrayBuffer) return t;
    const e = new Uint8Array(t.byteLength);
    return e.set(t), e.buffer;
  }
  return n;
}
function mt(n) {
  return new Uint8Array(n.buffer, n.byteOffset, n.byteLength);
}
async function ne(n) {
  if (typeof n == "string")
    return null;
  if (n instanceof Blob) {
    const i = n.slice(0, Math.min(n.size, 524288));
    return at(new Uint8Array(await i.arrayBuffer()));
  }
  const t = ArrayBuffer.isView(n) ? mt(n) : new Uint8Array(n), e = at(t);
  return e ? { mimeType: e.mimeType, bytes: e.bytes.slice() } : null;
}
function at(n) {
  if (n.length < 10 || n[0] !== 73 || n[1] !== 68 || n[2] !== 51)
    return null;
  const t = n[3] ?? 0, e = ot(n[6] ?? 0, n[7] ?? 0, n[8] ?? 0, n[9] ?? 0);
  if (!Number.isFinite(e) || e <= 0)
    return null;
  const i = 10, s = Math.min(n.length, i + e);
  let r = i;
  for (; r + 10 <= s; ) {
    const a = ft(n, r, r + 4);
    if (!a || a === "\0\0\0\0")
      break;
    const o = t === 4 ? ot(n[r + 4] ?? 0, n[r + 5] ?? 0, n[r + 6] ?? 0, n[r + 7] ?? 0) : ae(n[r + 4] ?? 0, n[r + 5] ?? 0, n[r + 6] ?? 0, n[r + 7] ?? 0);
    if (r += 10, !Number.isFinite(o) || o <= 0 || r + o > s)
      break;
    if (a === "APIC") {
      const l = n.subarray(r, r + o), h = re(l);
      if (h)
        return h;
    }
    r += o;
  }
  return null;
}
function re(n) {
  if (!n.length)
    return null;
  const t = n[0] ?? 0;
  let e = 1;
  const i = lt(n, e);
  if (!i)
    return null;
  const s = i.value || "image/jpeg";
  if (e = i.nextOffset, e >= n.length || (e += 1, e = (t === 1 || t === 2 ? oe(n, e) : lt(n, e))?.nextOffset ?? e, e >= n.length))
    return null;
  const a = n.subarray(e);
  return a.length ? {
    mimeType: s,
    bytes: a
  } : null;
}
function ot(n, t, e, i) {
  return (n & 127) << 21 | (t & 127) << 14 | (e & 127) << 7 | i & 127;
}
function ae(n, t, e, i) {
  return n << 24 | t << 16 | e << 8 | i;
}
function ft(n, t, e) {
  const i = n.subarray(t, Math.min(e, n.length));
  let s = "";
  for (const r of i)
    s += String.fromCharCode(r);
  return s;
}
function lt(n, t) {
  let e = t;
  for (; e < n.length && n[e] !== 0; )
    e += 1;
  return e >= n.length ? null : {
    value: ft(n, t, e),
    nextOffset: e + 1
  };
}
function oe(n, t) {
  let e = t;
  for (; e + 1 < n.length; ) {
    if (n[e] === 0 && n[e + 1] === 0) {
      const i = n.subarray(t, e);
      let s = "";
      try {
        const r = i.length >= 2 && (i[0] === 255 && i[1] === 254 || i[0] === 254 && i[1] === 255);
        s = new TextDecoder(r ? "utf-16" : "utf-16le").decode(i);
      } catch {
        s = "";
      }
      return {
        value: s,
        nextOffset: e + 2
      };
    }
    e += 2;
  }
  return null;
}
function le(n) {
  return n.trimStart().toLowerCase().startsWith("data:");
}
function he(n) {
  return n.trimStart().startsWith("<");
}
function ce(n) {
  if (n.route?.family === "audio" || n.route?.family === "video" || n.route?.family === "panorama-video")
    return n.route.family;
  const t = T(n.descriptor.extension ?? n.route?.sourceFormat);
  return pt.has(t) ? "audio" : "video";
}
function de(n) {
  const t = n.descriptor.contentType?.split(";", 1)[0]?.trim().toLowerCase();
  if (t)
    return t;
  const e = T(n.route?.sourceFormat ?? n.descriptor.extension ?? "");
  return Wt[e];
}
function ue(n) {
  const t = T(n);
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
function pe(n, t) {
  const e = [];
  for (const i of n.matchAll(me(t))) {
    const s = fe(i.groups, n, i.index, i[0]);
    s && e.push({ start: i.index, end: i.index + i[0].length, kind: s });
  }
  return e;
}
function ht(n, t, e, i, s) {
  const r = document.createDocumentFragment();
  let a = i, o = 0, l = e.length;
  for (; o < l; ) {
    const h = o + l >>> 1;
    e[h].end <= i ? o = h + 1 : l = h;
  }
  for (let h = o; h < e.length && e[h].start < s; h++) {
    const u = e[h], c = Math.max(i, u.start), d = Math.min(s, u.end);
    c > a && r.append(document.createTextNode(t.slice(a, c)));
    const p = document.createElement("span");
    p.className = `pptxv-token pptxv-token--${u.kind}`, p.textContent = t.slice(c, d), r.append(p), a = d;
  }
  a < s && r.append(document.createTextNode(t.slice(a, s))), n.replaceChildren(r);
}
function me(n) {
  const t = ["\\/\\*[\\s\\S]*?\\*\\/", "<!--[\\s\\S]*?-->"];
  return Ut.has(n ?? "") && t.push("#[^\\r\\n]*"), nt.has(n ?? "") && t.push("--[^\\r\\n]*"), Ht.has(n ?? "") && t.push(";[^\\r\\n]*"), !$t.has(n ?? "") && !nt.has(n ?? "") && t.push("\\/\\/[^\\r\\n]*"), new RegExp(
    `(?<comment>${t.join("|")})|(?<string>${Gt})|(?<number>${Vt})|(?<identifier>${Xt})|(?<operator>${Yt})`,
    "g"
  );
}
function fe(n, t, e, i) {
  if (n?.comment) return "comment";
  if (n?.string) return "string";
  if (n?.number) return "number";
  if (n?.operator) return "operator";
  if (!n?.identifier) return;
  const s = i.toLowerCase();
  if (zt.has(s)) return "literal";
  if (_t.has(s)) return "keyword";
  if (jt.has(s) || /^[A-Z][A-Za-z0-9_$]*$/.test(i)) return "type";
  const r = ge(t, e - 1), a = ve(t, e + i.length);
  if (t[e - 1] === "<" || t[e - 2] === "<" && t[e - 1] === "/") return "tag";
  if (a === "(") return "function";
  if (r === "." || a === ":") return "property";
}
function ge(n, t) {
  for (; t >= 0 && /\s/.test(n[t]); ) t -= 1;
  return n[t];
}
function ve(n, t) {
  for (; t < n.length && /\s/.test(n[t]); ) t += 1;
  return n[t];
}
function be(n) {
  const t = n % 360;
  return t < 0 ? t + 360 : t;
}
async function we(n) {
  const t = document.fullscreenElement;
  if (t === n && document.exitFullscreen) {
    await document.exitFullscreen();
    return;
  }
  !t && n.requestFullscreen && await n.requestFullscreen();
}
export {
  Zt as HtmlPreviewSession,
  qt as ImagePreviewSession,
  Qt as MediaPreviewSession,
  Kt as TextPreviewSession,
  xe as createDefaultNativePreviewDrivers,
  ie as createHtmlPreviewDriver,
  Jt as createImagePreviewDriver,
  ee as createMediaPreviewDriver,
  te as createTextPreviewDriver
};
