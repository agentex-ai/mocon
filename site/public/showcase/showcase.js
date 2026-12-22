// Theme sync with homepage (Light WorkBuddy × Dark ChatGPT)
const THEME_KEY = "mocon-theme";
const rootEl = document.documentElement;
const themeColorMeta = document.querySelector?.('meta[name="theme-color"]');
const darkQuery = typeof window.matchMedia === "function"
  ? window.matchMedia("(prefers-color-scheme: dark)")
  : null;

function applyShowcaseTheme(mode) {
  const dark = mode === "dark";
  if (dark) rootEl?.setAttribute?.("data-theme", "dark");
  else rootEl?.removeAttribute?.("data-theme");
  themeColorMeta?.setAttribute?.("content", dark ? "#161817" : "#ffffff");
  if (typeof CustomEvent === "function") {
    window.dispatchEvent?.(new CustomEvent("mocon:themechange", { detail: { dark } }));
  }
}

const savedTheme = (() => {
  try { return localStorage.getItem(THEME_KEY); } catch { return null; }
})();
applyShowcaseTheme(savedTheme || (darkQuery?.matches ? "dark" : "light"));

darkQuery?.addEventListener?.("change", (event) => {
  try {
    if (!localStorage.getItem(THEME_KEY)) applyShowcaseTheme(event.matches ? "dark" : "light");
  } catch { }
});

const headerRow = document.querySelector(".site-header .nav-row, .site-header .scene-nav, .site-header .invest-nav");
if (rootEl && headerRow?.querySelector && !headerRow.querySelector("[data-theme-toggle]")) {
  const toggleBtn = document.createElement("button");
  toggleBtn.type = "button";
  toggleBtn.className = "theme-toggle";
  toggleBtn.setAttribute("data-theme-toggle", "");
  toggleBtn.setAttribute("aria-label", "切换深色或浅色外观");
  toggleBtn.title = "切换外观";
  toggleBtn.innerHTML =
    '<svg class="icon-moon" viewBox="0 0 24 24" fill="none" aria-hidden="true"><path d="M20.5 14.5A8.5 8.5 0 0 1 9.5 3.5a8.5 8.5 0 1 0 11 11z" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"/></svg>' +
    '<svg class="icon-sun" viewBox="0 0 24 24" fill="none" aria-hidden="true"><circle cx="12" cy="12" r="4" stroke="currentColor" stroke-width="1.9"/><path d="M12 2.8v2.2M12 19v2.2M4.9 4.9l1.6 1.6M17.5 17.5l1.6 1.6M2.8 12H5M19 12h2.2M4.9 19.1l1.6-1.6M17.5 6.5l1.6-1.6" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"/></svg>';
  toggleBtn.addEventListener("click", () => {
    const next = rootEl.getAttribute("data-theme") === "dark" ? "light" : "dark";
    applyShowcaseTheme(next);
    try { localStorage.setItem(THEME_KEY, next); } catch { }
  });
  const trailing = headerRow.querySelector(".home") || headerRow.lastElementChild;
  if (trailing && trailing !== headerRow.firstElementChild) {
    const actions = document.createElement("div");
    actions.className = "site-header-actions";
    trailing.replaceWith(actions);
    actions.append(toggleBtn, trailing);
  } else {
    headerRow.append(toggleBtn);
  }
}

const link = document.querySelector("#play-film");
const film = document.querySelector("#film-player");

link?.addEventListener("click", (event) => {
  if (!film) return;
  event.preventDefault();
  film.focus({ preventScroll: true });
  film.scrollIntoView({ block: "center" });
  film.play().catch(() => {});
});

if (film) {
  let localFilm;
  let chapterRequest = 0;
  const chapterStatus = document.querySelector("#chapter-status");
  for (const chapter of document.querySelectorAll("[data-film-time]")) {
    chapter.addEventListener("click", async (event) => {
      if (event.button !== 0 || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
      event.preventDefault();
      const request = ++chapterRequest;
      const start = Number(chapter.dataset.filmTime);
      if (start && (!film.seekable.length || film.seekable.end(0) === 0) && !film.src.startsWith("blob:")) {
        // ponytail: the fixed 12 MiB sample can be read once on hosts without byte ranges.
        // Use a range-capable host for larger films.
        chapterStatus.textContent = "正在读取短片…";
        try {
          const videoUrl = film.currentSrc || film.querySelector("source").src;
          localFilm ??= fetch(videoUrl, { cache: "no-store" }).then(async (response) => {
            if (!response.ok) throw new Error("无法读取短片");
            return URL.createObjectURL(await response.blob());
          });
          const source = await localFilm;
          if (request !== chapterRequest) return;
          film.src = source;
          film.load();
        } catch {
          localFilm = undefined;
          if (request === chapterRequest) chapterStatus.textContent = "暂时无法跳转，可以从播放器打开短片。";
          return;
        }
      }
      chapterStatus.textContent = "";
      film.currentTime = start;
      film.focus({ preventScroll: true });
      film.scrollIntoView({ block: "center" });
      film.play().catch(() => {});
    });
  }
}

const gradeSplit = document.querySelector("#grade-split");
if (gradeSplit) {
  const comparison = gradeSplit.closest("figure");
  const updateSplit = () => comparison.style.setProperty("--split", `${gradeSplit.value}%`);
  gradeSplit.addEventListener("input", updateSplit);
  updateSplit();
  gradeSplit.hidden = false;
}

const previews = document.querySelectorAll("[data-office], [data-model]");
let officeRenderer;

for (const frame of document.querySelectorAll("iframe[data-demo]")) {
  const player = frame.closest("details");
  player.addEventListener("toggle", () => {
    if (player.open) frame.src = frame.dataset.demo;
    else frame.removeAttribute("src");
  });
}

async function renderOffice(preview) {
  const host = preview.querySelector(".office-canvas");
  try {
    officeRenderer ??= import("./filens/office.js");
    const { renderOffice: render } = await officeRenderer;
    await render(host, new URL(preview.dataset.office, location.href));
    preview.dataset.rendered = "";
    host.removeAttribute("aria-hidden");
  } catch (error) {
    host.replaceChildren();
    console.warn("Filens 预览加载失败", error);
  }
}

async function renderModel(preview) {
  const status = preview.querySelector("[role=status]");
  const host = preview.querySelector(".mechanical-canvas");
  const controls = preview.querySelector(".mechanical-controls");
  const explode = controls.querySelector("[data-model-explode]");
  const fallback = () => {
    delete preview.dataset.rendered;
    controls.hidden = true;
    status.textContent = "当前无法打开 3D 预览，可以查看效果图或下载 STEP。";
  };
  try {
    const { openModel } = await import("./filens/model/model.js");
    const session = await openModel(host, new URL(preview.dataset.model, location.href));
    const view = (preset, apart = false) => {
      session.setExplode(apart ? 0.82 : 0);
      session.setCameraViewPreset(preset);
      if (apart) session.pan(0, 64);
      session.setScale(apart ? 1.24 : 1.2);
      session.setDisplayMode(apart || preset === "front" ? "solid-edge" : "shaded");
      explode.setAttribute("aria-pressed", String(apart));
    };
    explode.addEventListener("click", () => view("isometric", explode.getAttribute("aria-pressed") === "false"));
    controls.querySelector("[data-model-ports]").addEventListener("click", () => view("front"));
    controls.querySelector("[data-model-reset]").addEventListener("click", () => view("isometric"));
    host.querySelector("canvas").addEventListener("webglcontextlost", () => {
      session.destroy();
      fallback();
    }, { once: true });
    preview.dataset.rendered = "";
    controls.hidden = false;
  } catch (error) {
    fallback();
    console.warn("Filens 3D 预览加载失败", error);
  }
}

const renderPreview = (preview) => preview.hasAttribute("data-model") ? renderModel(preview) : renderOffice(preview);
if ("IntersectionObserver" in window) {
  const near = new IntersectionObserver((entries) => {
    for (const entry of entries) {
      if (entry.isIntersecting) {
        near.unobserve(entry.target);
        void renderPreview(entry.target);
      }
    }
  }, { rootMargin: "240px" });
  previews.forEach((preview) => near.observe(preview));
} else {
  previews.forEach((preview) => void renderPreview(preview));
}

