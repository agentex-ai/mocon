const form = document.querySelector("#skill-wrap")
const status = document.querySelector("#skill-wrap-status")
const submit = form.querySelector("button")
const localOption = document.querySelector("#skill-local-option")
const localBuild = localOption?.querySelector("input")
const localSite = "http://127.0.0.1:8788/"
if (localBuild) localOption.hidden = false

const skillURL = document.querySelector("#skill-url")
const checkSuite = document.querySelector("#check-suite")
const catalog = document.querySelector("#prepared-legacy")
for (const example of document.querySelectorAll("[data-source][data-suite]")) {
  example.addEventListener("click", () => {
    skillURL.value = example.dataset.source
    if (!checkSuite.disabled && checkSuite.value !== example.dataset.suite) {
      checkSuite.value = example.dataset.suite
      checkSuite.dispatchEvent(new Event("change"))
    }
    skillURL.focus()
  })
}

async function readPackage(reply) {
  const name = reply.headers.get("Content-Disposition")?.match(/filename="([a-z0-9-]+\.zip)"/)?.[1]
  if (!name || reply.headers.get("Content-Type") !== "application/zip") throw new Error()
  return { name, kind: reply.headers.get("X-Mocon-Skill"), archive: await reply.blob() }
}

form.addEventListener("submit", async (event) => {
  event.preventDefault()
  if (submit.disabled) return
  submit.disabled = true
  status.textContent = "正在准备 Skill 整包。首次预制可能需要一些时间。"
  try {
    const fields = new URLSearchParams(new FormData(form))
    const useLocal = localBuild?.checked
    const reply = await fetch(form.action, { method: "POST", body: fields })
    if (!reply.ok) {
      const details = await reply.json().catch(() => ({}))
      status.textContent = details.error || "暂时无法生成，请稍后重试。"
      return
    }
    let skill = await readPackage(reply)
    let localNote = ""
    let localLabel = ""
    if (useLocal && skill.kind === "imported" && skill.name.endsWith("-wrapped.zip")) {
      status.textContent = "正在本机制作试用包。"
      const slug = skill.name.slice(0, -"-wrapped.zip".length)
      try {
        const local = await fetch(new URL("website-build", localSite), {
          method: "POST", credentials: "omit", body: skill.archive,
          headers: { "Content-Type": "application/zip", "X-Mocon-Skill-Name": slug },
        })
        if (local.status === 204) localNote = " · 本机工具暂无可用桥接"
        else if (local.status === 409) localNote = " · 本机工具契约已变化，请重新扫描"
        else if (local.status === 503) localNote = " · 本机正在制作另一份 Skill"
        else {
          if (!local.ok) throw new Error()
          const preview = await readPackage(local)
          if (preview.kind !== "preview" || preview.name !== `${slug}-preview.zip`) throw new Error()
          skill = preview
          localLabel = local.headers.get("X-Mocon-Cache") === "hit" ? "本机已有试用包" : "本机试用包"
        }
      } catch {
        localNote = " · 本机制作未完成，请检查启动选项和浏览器权限"
      }
    }
    const { name, kind, archive } = skill
    const link = document.createElement("a")
    const download = URL.createObjectURL(archive)
    link.href = download
    link.download = name
    const label = localLabel || ({ prepared: "已预制", preview: "试用包", imported: "原 Skill 整包" }[kind] || "Skill 整包")
    link.textContent = label + " · 下载 " + name
    status.replaceChildren(link)
    if (kind === "imported") {
      const preparation = reply.headers.get("X-Mocon-Preparation")
      if (preparation === "unconfigured") status.append(" · 暂无对应的线上桥接")
      if (preparation === "uncovered") status.append(" · 本次未生成线上桥接")
      if (preparation === "unavailable") status.append(" · 线上制作服务暂时不可用")
      if (localNote) status.append(localNote)
      const local = new URL(localSite)
      local.searchParams.set("url", fields.get("url") || "")
      const next = document.createElement("a")
      next.href = local.href
      next.textContent = "打开本机预制"
      const setup = document.createElement("a")
      setup.href = "#local-discovery"
      setup.textContent = "启动说明"
      setup.addEventListener("click", () => {
        catalog.open = true
        document.querySelector("#local-discovery").open = true
      })
      status.append(" · ", next, " · ", setup)
    }
    link.click()
    // ponytail: keep one reusable Blob URL for the currently displayed download.
    const previous = form.dataset.download
    if (previous) URL.revokeObjectURL(previous)
    form.dataset.download = download
  } catch {
    status.textContent = "暂时无法连接包装服务。请重试。"
  } finally {
    submit.disabled = false
  }
})
