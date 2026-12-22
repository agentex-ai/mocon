const runtime = "https://cdn.jsdelivr.net/npm/@wllama/wllama@4.0.0/esm/"
const weights = "https://huggingface.co/unsloth/Qwen3.5-0.8B-GGUF/resolve/" +
  "6ab461498e2023f6e3c1baea90a8f0fe38ab64d0/Qwen3.5-0.8B-Q4_K_M.gguf"
const button = document.querySelector("#run-check")
const sampleCount = document.querySelector("#sample-count")
const checkSuite = document.querySelector("#check-suite")
const status = document.querySelector("#check-status")
const progress = document.querySelector("#progress")
const table = document.querySelector("#case-results")
const resultView = document.querySelector("#check-results")
const liveResults = document.querySelector("#live-case-results")
const report = document.querySelector("#check-report")
const reportLink = document.querySelector("#check-report-link")

function celebrate(chart) {
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) return
  const layer = document.createElement("div")
  layer.className = "benchmark-confetti"
  layer.setAttribute("aria-hidden", "true")
  chart.append(layer)
  const colors = ["#0b4738", "#28785c", "#73b798", "#b08432", "#dbc47b"]
  const motions = Array.from({ length: 24 }, (_, index) => {
    const piece = document.createElement("span")
    piece.style.backgroundColor = colors[index % colors.length]
    layer.append(piece)
    const spread = (Math.random() - 0.58) * 250
    const rise = 35 + Math.random() * 70
    const spin = (Math.random() - 0.5) * 720
    return piece.animate([
      { transform: "translate(0, 0) rotate(0deg)", opacity: 1 },
      { transform: `translate(${spread * .45}px, ${-rise}px) rotate(${spin * .4}deg)`, opacity: 1, offset: .36 },
      { transform: `translate(${spread}px, ${151 - rise}px) rotate(${spin}deg)`, opacity: 0 },
    ], { duration: 1180 + (index % 5) * 60, fill: "forwards" }).finished
  })
  Promise.allSettled(motions).then(() => layer.remove())
}

const benchmark = document.querySelector("#datefmt-benchmark")
if (benchmark && "IntersectionObserver" in globalThis) {
  const reveal = new IntersectionObserver((entries) => {
    for (const { target, intersectionRatio } of entries) {
      if (intersectionRatio < 0.25) continue
      target.classList.add("is-visible")
      if (target.hasAttribute("data-celebrate")) {
        // ponytail: the longest column transition takes 1,060 ms.
        setTimeout(celebrate, 1070, target)
      }
      reveal.unobserve(target)
    }
  }, { threshold: 0.25 })
  for (const chart of benchmark.querySelectorAll(".benchmark-chart")) {
    chart.classList.add("is-observed")
    reveal.observe(chart)
  }
}

export function replayTool(suite, sample, previous, mode, call) {
  const args = JSON.parse(call.arguments)
  if (!args || typeof args !== "object" || Array.isArray(args)) throw new Error("参数需要一个对象")
  if (mode === "after") {
    if (call.name !== suite.after.tools[0].function.name || Object.keys(args).length > 0) throw new Error("宿主会传入用户原话，请使用空参数")
    return sample.verified
  }
  if (suite.kind === "date") {
    if (call.name === "datefmt_iso_check" && Object.keys(args).length === 1 && typeof args.timestamp === "string") {
      const shape = /^(\d{4}-\d\d-\d\d)[T ](?:[01]\d|2[0-3]):[0-5]\d(?::[0-5]\d(?:\.\d{1,6})?)?(?:Z|[+-](?:[01]\d|2[0-3]):?[0-5]\d)$/u
      const day = shape.exec(args.timestamp)?.[1]
      if (day && validISODate(day)) {
        const epoch = Math.floor(Date.parse(args.timestamp) / 1000)
        return { epoch, utc: new Date(epoch * 1000).toISOString().replace(".000Z", "Z") }
      }
    }
    if (call.name === "datefmt_add_days" && Object.keys(args).length === 2 && Number.isSafeInteger(args.days) &&
        typeof args.day === "string" && validISODate(args.day)) {
      const day = new Date(Date.parse(args.day) + args.days * 86400000).toISOString().split("T")[0]
      if (/^\d{4}-\d\d-\d\d$/u.test(day)) return { day }
    }
    throw new Error("请传入带时区的 ISO 时间，或有效日期和带正负号的天数")
  }
  const index = args.attachment - 1
  if (call.name === "prepared_pdf_merge") {
    const order = args.order ?? suite.names.map((_, i) => i + 1)
    if (!Array.isArray(order) || order.length < 2 || new Set(order).size !== order.length ||
        order.some(i => !Number.isInteger(i) || !suite.pages[i - 1])) throw new Error("合并需要至少两个不同的附件编号")
    return { attachments: order, name: args.name ?? "合并.pdf" }
  }
  if (!Number.isInteger(args.attachment) || !suite.pages[index]) throw new Error("请选择一份 PDF 附件")
  const pages = suite.pages[index]
  if (call.name === "prepared_pdf_pages") {
    previous.pageCounts ??= {}
    previous.pageCounts[suite.names[index]] = pages.length
    return { pages: pages.length }
  }
  if (call.name === "prepared_pdf_text") {
    let start = 1
    let end = pages.length
    if (args.pages !== undefined) {
      const range = typeof args.pages === "string" &&
        /^\s*(?:第\s*)?(\d{1,9})(?:\s*(?:-|–|到|至)\s*(\d{1,9}))?\s*页?\s*$/u.exec(args.pages)
      if (!range) throw new Error("请指定一个页码或一段连续页")
      start = Number(range[1])
      end = Number(range[2] ?? range[1])
      if (start < 1 || end < start || end > pages.length) throw new Error("页码超出 PDF")
    }
    return { text: pages.slice(start - 1, end).join("\n\f") + "\n\f" }
  }
  throw new Error("未知 PDF 工具")
}

function validISODate(day) {
  if (!/^(?!0000)\d{4}-\d\d-\d\d$/u.test(day)) return false
  const time = Date.parse(day)
  return Number.isFinite(time) && new Date(time).toISOString().startsWith(day)
}

export function passed(sample, result) {
  const expected = sample.expected
  if ("epoch" in expected || "day" in expected) {
    return Object.entries(expected).every(([key, value]) => result[key] === value)
  }
  if (typeof expected.pages === "number" && expected.pages !== result.pages) return false
  if (expected.pages && typeof expected.pages === "object") {
    const counts = result.pageCounts ?? result.pages
    if (!counts || !Object.entries(expected.pages).every(([name, pages]) => counts[name] === pages)) return false
  }
  if (expected.text) {
    const actual = result.text?.split("\f").map(page => page.trim()).filter(Boolean)
    if (JSON.stringify(actual) !== JSON.stringify(expected.text)) return false
  }
  if (expected.attachments && (result.name !== (expected.name ?? "合并.pdf") ||
      JSON.stringify(result.attachments) !== JSON.stringify(expected.attachments))) return false
  return true
}

async function checkCase(model, suite, sample, mode) {
  const { instructions, tools } = suite[mode]
  const roster = suite.names?.map((name, i) => `${i + 1}. ${name}`).join("\n")
  const input = roster ? sample.request + "\n附件\n" + roster : sample.request
  const messages = [{ role: "system", content: instructions }, { role: "user", content: input }]
  const result = {}
  let tokens = 0
  for (let round = 1; round <= 2; round += 1) {
    const completion = await model.createChatCompletion({
      messages, tools, temperature: 0, max_tokens: 160, cache_prompt: true,
      chat_template_kwargs: { enable_thinking: false },
    })
    const answer = completion.choices[0].message
    const used = completion.usage?.total_tokens
    tokens = tokens !== null && Number.isFinite(used) ? tokens + used : null
    const calls = answer.tool_calls ?? []
    messages.push({ role: "assistant", content: answer.content ?? "", tool_calls: calls })
    for (const call of calls) {
      let response
      try {
        response = replayTool(suite, sample, result, mode, call.function)
        Object.assign(result, response)
      } catch (error) {
        response = { error: error.message }
      }
      messages.push({ role: "tool", tool_call_id: call.id, content: JSON.stringify(response) })
    }
    if (passed(sample, result)) return { success: true, round, tokens }
    messages.push({ role: "user", content: "请用工具补全原请求。" })
  }
  return { success: false, round: 2, tokens }
}

export function reportMetrics(before, after, count) {
  const rate = (passes) => `${Math.round(passes * 100 / count)}% (${passes}/${count})`
  const mean = (tokens) => tokens === null ? "—" : Math.round(tokens / count).toLocaleString("zh-CN")
  const change = (delta, unit) => delta === 0 ? "持平" : `${delta > 0 ? "+" : "−"}${Math.abs(delta)}${unit}`
  const tokenDelta = before.totalTokens > 0 && after.totalTokens !== null
    ? change(Number(((after.totalTokens - before.totalTokens) * 100 / before.totalTokens).toFixed(1)), "%")
    : "—"
  return [
    ["通过率", rate(before.successes), rate(after.successes),
      change(Math.round((after.successes - before.successes) * 100 / count), " 个百分点")],
    ["首轮通过", `${before.firstPasses} 条`, `${after.firstPasses} 条`, change(after.firstPasses - before.firstPasses, " 条")],
    ["平均 token/条", mean(before.totalTokens), mean(after.totalTokens), tokenDelta],
  ]
}

function showReport([before, after], count) {
  document.querySelector("#check-report-context").textContent =
    `${checkSuite.selectedOptions[0].textContent} · ${count} 条请求 · Qwen3.5-0.8B Q4`
  const metrics = document.querySelector("#check-report-metrics")
  metrics.replaceChildren()
  for (const [label, ...values] of reportMetrics(before, after, count)) {
    const row = metrics.insertRow()
    const heading = document.createElement("th")
    heading.scope = "row"
    heading.textContent = label
    row.append(heading)
    for (const value of values) row.insertCell().textContent = value
  }
  report.append(resultView)
  resultView.open = true
  report.hidden = reportLink.hidden = false
  if (document.activeElement === document.body || document.activeElement?.closest("#check")) {
    document.querySelector("#check-report-title").focus()
  }
}

function resetResults() {
  report.hidden = reportLink.hidden = true
  resultView.hidden = true
  resultView.open = false
  liveResults.append(resultView)
  table.replaceChildren()
  for (const mode of ["before", "after"]) {
    document.querySelector(`#${mode}-result`).textContent = "—"
    document.querySelector(`#${mode}-meter`).value = 0
    document.querySelector(`#${mode}-detail`).textContent = ""
  }
  status.textContent = "等待运行"
  progress.hidden = true
}

sampleCount.addEventListener("change", resetResults)
checkSuite.addEventListener("change", resetResults)
button.addEventListener("click", async () => {
  resetResults()
  button.disabled = sampleCount.disabled = checkSuite.disabled = true
  progress.hidden = false
  progress.removeAttribute("value")
  status.textContent = "正在准备浏览器模型…"
  let model
  const groups = []
  let completedCount
  try {
    if (!globalThis.crossOriginIsolated) throw new Error("当前页面无法启动 WASM 模型，请在新标签页重新打开")
    const suiteURL = new URL(checkSuite.value === "date" ? "date-suite.json" : "pdf-suite.json", import.meta.url)
    const [module, response] = await Promise.all([import(runtime + "index.js"), fetch(suiteURL)])
    if (!response.ok) throw new Error("无法读取验收样本")
    const suite = await response.json()
    const samples = sampleCount.value === "3" ? (suite.quick ?? [0, 4, 9]).map(index => suite.cases[index]) : suite.cases
    model = new module.Wllama({ default: runtime + "wasm/wllama.wasm" })
    await model.loadModelFromUrl(weights, {
      n_ctx: 4096, n_threads: Math.min(6, navigator.hardwareConcurrency || 1), n_gpu_layers: 0,
      connections: 1, progressCallback: ({ loaded, total }) => {
        if (!total) return
        progress.max = total
        progress.value = loaded
        status.textContent = `正在加载模型 ${Math.round(100 * loaded / total)}%`
      },
    })
    const rows = samples.map(sample => {
      const row = table.insertRow()
      row.insertCell().textContent = sample.request
      row.insertCell().textContent = "待测"
      row.insertCell().textContent = "待测"
      return row
    })
    progress.max = samples.length * 2
    progress.value = 0
    resultView.hidden = false
    for (const [column, mode] of ["before", "after"].entries()) {
      let successes = 0
      let firstPasses = 0
      let totalTokens = 0
      const summary = document.querySelector(`#${mode}-result`)
      const meter = document.querySelector(`#${mode}-meter`)
      const detail = document.querySelector(`#${mode}-detail`)
      for (const [index, sample] of samples.entries()) {
        status.textContent = `正在检查${mode === "before" ? "改写前" : "改写后"} ${index + 1}/${samples.length}`
        const result = await checkCase(model, suite, sample, mode)
        successes += Number(result.success)
        firstPasses += Number(result.success && result.round === 1)
        totalTokens = totalTokens !== null && result.tokens !== null ? totalTokens + result.tokens : null
        const cell = rows[index].cells[column + 1]
        cell.textContent = result.success ? `${result.round} 轮通过` : "未通过"
        cell.dataset.success = result.success
        const completed = index + 1
        meter.value = successes / completed
        summary.textContent = `${Math.round(100 * meter.value)}%`
        const usage = totalTokens === null ? "token 未记录" : `${Math.round(totalTokens / completed)} token/条`
        detail.textContent = `${successes}/${completed} 通过，${firstPasses} 条首轮通过 · ${usage}`
        progress.value += 1
      }
      groups.push({ successes, firstPasses, totalTokens })
    }
    completedCount = samples.length
  } catch (error) {
    status.textContent = "对照未完成 · " + error.message
  } finally {
    await model?.exit().catch(() => {})
    progress.hidden = true
    button.disabled = sampleCount.disabled = checkSuite.disabled = false
    if (completedCount) {
      showReport(groups, completedCount)
      status.textContent = "对照完成"
    }
  }
})
