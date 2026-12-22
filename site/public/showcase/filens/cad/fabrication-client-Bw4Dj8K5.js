function h(e) {
  return new Worker(
    "" + new URL("assets/fabrication-worker-BaAh5lrG.js", import.meta.url).href,
    {
      name: e?.name
    }
  );
}
const m = 8 * 1024 * 1024;
function w(e) {
  if (e > m) throw new Error("Fabrication drawing exceeds the 8 MiB preview limit.");
}
async function u(e, f) {
  const o = new TextDecoder();
  if (typeof e == "string") {
    const r = await fetch(e, { signal: f });
    if (!r.ok || !r.body) throw new Error(`Failed to load fabrication drawing (${r.status}).`);
    const s = r.body.getReader();
    let i = 0;
    const t = [];
    try {
      for (w(Number(r.headers.get("content-length"))); ; ) {
        const { value: a, done: l } = await s.read();
        if (l) break;
        i += a.byteLength, w(i), t.push(o.decode(a, { stream: !0 }));
      }
      t.push(o.decode());
    } finally {
      s.cancel().catch(() => {
      }), s.releaseLock();
    }
    return t.join("");
  }
  return e instanceof Blob ? (w(e.size), o.decode(await e.arrayBuffer())) : (w(e.byteLength), o.decode(e));
}
async function y(e, f, o, r) {
  const s = await u(e, r);
  r.throwIfAborted();
  const i = o.getElementById("filens-fabrication-worker")?.textContent;
  if (!i && (/^(blob|data):/.test(import.meta.url) || o.location?.protocol === "file:"))
    throw new Error("Fabrication preview needs its worker asset. Use filens preview FILE --mode serve or deploy the preview assets over HTTP(S).");
  const t = i ? URL.createObjectURL(new Blob([Uint8Array.from(atob(i), (a) => a.charCodeAt(0))], { type: "text/javascript" })) : void 0;
  try {
    return await new Promise((a, l) => {
      const d = t ? new Worker(t) : new h(), c = (n, v) => {
        r.removeEventListener("abort", b), clearTimeout(p), d.terminate(), n ? a(n) : l(v);
      }, b = () => c(void 0, r.reason), p = setTimeout(() => c(void 0, new Error("Fabrication rendering exceeded its preview time limit.")), 15e3);
      r.addEventListener("abort", b, { once: !0 }), d.onmessage = ({ data: n }) => c(n.drawing, new Error(n.error || "Invalid fabrication worker reply.")), d.onerror = () => c(void 0, new Error("The fabrication preview worker could not be loaded or stopped unexpectedly.")), d.onmessageerror = () => c(void 0, new Error("The fabrication preview worker returned an invalid response."));
      try {
        d.postMessage({ text: s, filetype: f });
      } catch (n) {
        c(void 0, n);
      }
    });
  } finally {
    t && URL.revokeObjectURL(t);
  }
}
export {
  y as loadFabrication
};
