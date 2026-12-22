class l {
  constructor(i, t) {
    this.options = t;
    const s = this.controller.signal;
    this.element.className = "pptxv-find-controls", this.element.dataset.previewControls = "", this.summary.innerHTML = '<svg viewBox="0 0 20 20" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><circle cx="8" cy="8" r="5"/><path d="m12 12 5 5"/></svg>', this.input.type = "search", this.input.autocomplete = "off", this.input.spellcheck = !1, this.output.setAttribute("aria-live", "polite");
    for (const [e, o, a] of [
      [this.previous, "↑", () => t.next(!0)],
      [this.next, "↓", () => t.next()],
      [this.clear, "×", () => {
        t.find(""), this.input.focus();
      }]
    ])
      e.type = "button", e.textContent = o, e.addEventListener("click", a, { signal: s });
    const n = document.createElement("form");
    n.setAttribute("role", "search"), n.append(this.input, this.output, this.previous, this.next, this.clear), n.addEventListener("submit", (e) => {
      e.preventDefault(), this.input.value === t.state()?.query && t.state()?.total ? t.next() : t.find(this.input.value);
    }, { signal: s });
    const r = (e) => {
      t.reset(this.input.value), !e.isComposing && this.input.value.trim() && (this.timer = setTimeout(() => {
        t.find(this.input.value);
      }, 150));
    };
    this.input.addEventListener("input", r, { signal: s }), this.input.addEventListener("compositionend", r, { signal: s }), this.input.addEventListener("keydown", (e) => {
      e.isComposing || (e.key === "Enter" && e.shiftKey && (e.preventDefault(), t.next(!0)), e.key === "Escape" && (e.preventDefault(), e.stopPropagation(), t.find(""), this.element.open = !1, i.focus()));
    }, { signal: s }), i.addEventListener("keydown", (e) => {
      (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f" && (e.preventDefault(), e.stopPropagation(), this.element.open = !0, this.input.focus(), this.input.select());
    }, { signal: s }), this.element.addEventListener("toggle", () => {
      this.element.open && this.input.focus();
    }, { signal: s }), this.element.append(this.summary, n), this.refreshTranslations();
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
  setQuery(i) {
    this.input.value !== i && (this.input.value = i);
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
    const i = this.options.translate ?? ((t) => t);
    for (const [t, s] of [
      [this.summary, "Find in document"],
      [this.input, "Find in document"],
      [this.previous, "Previous match"],
      [this.next, "Next match"],
      [this.clear, "Clear"]
    ])
      t.setAttribute("aria-label", i(s)), t.title = i(s);
    this.input.placeholder = i("Find in document"), this.update();
  }
  update() {
    const i = this.options.state();
    this.output.setAttribute("aria-busy", String(i?.searching ?? !1));
    const t = i?.error || i?.truncated, s = this.options.translate?.("Search incomplete") ?? "Search incomplete", n = `${(i?.activeIndex ?? -1) + 1} / ${i?.total ?? 0}${i?.truncated ? "+" : ""}${t ? ` · ${s}` : ""}`;
    this.output.value !== n && (this.output.value = n), this.output.classList.toggle("is-incomplete", !!t), this.output.title = t ? s + (i?.error ? `: ${i.error}` : "") : "", this.previous.disabled = this.next.disabled = !i?.total;
  }
}
export {
  l as P
};
