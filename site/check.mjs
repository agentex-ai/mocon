import assert from "node:assert/strict"
import { createHash } from "node:crypto"
import { access, readFile } from "node:fs/promises"
import { runInNewContext } from "node:vm"
import { readPrices, reviewPrices } from "./public/showcase/investing/review.js"
import { backtestTrend } from "./public/showcase/investing/strategy.js"

const output = new URL("../site-dist/", import.meta.url)
const memory = JSON.parse(await readFile(new URL("benchmarks/memory.json", output), "utf8"))
const longMemEval = JSON.parse(await readFile(new URL("benchmarks/longmemeval.json", output), "utf8"))
const showcase = await readFile(new URL("showcase/index.html", output), "utf8")
const sceneAnchors = {
  office: ["workbook", "form", "slides"],
  calendar: ["agenda-heading"],
  studio: ["film-player", "grading", "captions"],
  knowledge: ["search", "register"],
  programming: ["solar", "pelican", "snake", "research"],
}
const hybrid = longMemEval.summary.all.mocon_hybrid
assert.equal(hybrid.questions, 500)
assert.equal(new Set(longMemEval.rows.map(({ id }) => id)).size, 500)
assert.equal(longMemEval.rows.filter(({ gold_sessions, mocon_hybrid }) =>
  gold_sessions.some((session) => mocon_hybrid.includes(session))).length, hybrid.any_at_5)
const expectedBars = [[hybrid.any_at_5, hybrid.questions], memory.mempalace.session_hit_at_5].map(([found, total]) => {
  const rate = (100 * found / total).toFixed(1)
  return [rate, rate]
})
for (const route of ["index.html", "en/index.html"]) {
  const page = await readFile(new URL(route, output), "utf8")
  const hero = page.match(/<section class="hero">[\s\S]*?<\/section>/)?.[0] ?? ""
  assert.match(hero, /href="\/downloads\/mocon-android-preview-arm64\.apk" download/)
  assert.match(hero, /href="\/downloads\/Mocon-[^"/]+-windows-amd64-setup\.exe" download/)
  assert.match(hero, /href="\/downloads\/Mocon-[^"/]+-macos-arm64\.dmg" download/)
  assert.match(hero, /class="button button-secondary" href="#handoff-demo"/)
  assert.match(hero, /href="#scenarios"/)
  assert.doesNotMatch(hero, /<video|<figure/)
  assert.doesNotMatch(page.slice(0, page.indexOf('<main id="main">')), /href="\/prepared\//)
  assert.doesNotMatch(page, /github\.com\/agentex-ai\/mocon\/releases|github releases|cargo run --locked|ios\/build\.sh/i)
  assert.match(page, /href="#optimizations"/)
  const optimizations = page.slice(page.indexOf('<section class="optimizations"'), page.indexOf('<section class="mobile-demo"'))
  const charts = optimizations.match(/<section class="memory-bench" id="memory-bench"[\s\S]*?<\/section>/)?.[0] ?? ""
  const bars = [...charts.matchAll(/<strong class="memory-score">([\d.]+)%<\/strong>\s*<div class="memory-bar" style="--rate: ([\d.]+)%"/g)]
  assert.deepEqual(bars.map((bar) => bar.slice(1)), expectedBars, `Memory charts in ${route}`)
  assert.ok(charts.includes(`href="${memory.mempalace.source}"`))
  assert.match(page, /<body class="home">/)
  assert.doesNotMatch(page, /desktop-pdf-demo/)
  const sentence = optimizations.match(/<section class="one-sentence" id="one-sentence"[\s\S]*?<\/section>/)?.[0] ?? ""
  assert.match(sentence, /<h3 id="one-sentence-title">(?:一句话调用|Call a Skill in one sentence)<\/h3>/)
  assert.match(sentence, /href="\/prepared\/#skill-wrap"/)
  assert.match(sentence, /href="\/prepared\/#check"/)
  assert.match(sentence, /Qwen3\.5-0\.8B[\s\S]*?Qwen3\.5-2B/)
  assert.deepEqual([...sentence.matchAll(/style="--rate: (\d+)%"[^>]*><strong>(\d+)%<\/strong>/g)]
    .map(([, height, label]) => [Number(height), Number(label)]), [[25, 25], [75, 75], [60, 60], [90, 90]])
  assert.ok(page.indexOf('id="scenarios"') < page.indexOf('id="one-sentence"'))
  assert.match(page, /href="#handoff-demo"[\s\S]*id="handoff-demo"[\s\S]*<video controls playsinline preload="none" poster="\/media\/handoff-demo\.webp"[\s\S]*?<source src="\/media\/handoff-demo\.mp4" type="video\/mp4">/)
  assert.match(page, /<video controls playsinline preload="none" poster="\/media\/android-demo-poster\.webp"[\s\S]*?<source src="\/media\/android-demo\.mp4" type="video\/mp4">/)
  const scenarios = page.match(/<section [^>]*id="scenarios"[\s\S]*?<\/section>/)?.[0] ?? ""
  assert.doesNotMatch(page, /id="examples"/)
  assert.equal([...scenarios.matchAll(/<img src="\/showcase\/assets\/[^"]+\.webp" alt="[^"]+" width="\d+" height="\d+" loading="lazy"/g)].length, 6)
  for (const id of ["film", "grading", "mechanical", "computer", "media-extraction", "library",
    "platform", "documents", "schedule", "research", "software", "review", "strategy", "paper-orders"]) {
    assert.ok(scenarios.includes(`href="/showcase/#${id}"`), `Missing ${id} in ${route}`)
    assert.ok(showcase.includes(`id="${id}"`), `Missing showcase anchor ${id}`)
  }
  for (const [, url] of page.matchAll(/(?:href|src|poster)="\/([^"]*)"/g)) {
    const pathname = url.split("#")[0]
    const target = !pathname || pathname.endsWith("/") ? pathname + "index.html" : pathname
    await access(new URL(target, output))
  }
}
for (const [scene, ids] of Object.entries(sceneAnchors)) {
  const base = new URL(`showcase/${scene}/`, output)
  const html = await readFile(new URL("index.html", base), "utf8")
  for (const id of ids) assert.ok(html.includes(`id="${id}"`), `Missing ${scene}/#${id}`)
  for (const [, reference] of html.matchAll(/(?:href|src|poster|data-office|data-demo)="([^"#]+)(?:#[^"]*)?"/g)) {
    if (reference.startsWith("https://")) continue
    const location = reference.startsWith("/") ? new URL(reference.slice(1), output) : new URL(reference, base)
    await access(location.pathname.endsWith("/") ? new URL("index.html", location) : location)
  }
}
const programming = new URL("showcase/programming/", output)
for (const [id, artifact] of [["solar", "solar.html"], ["pelican", "pelican.html"], ["snake", "snake.zip"]]) {
  const run = JSON.parse(await readFile(new URL(`${id}-run.json`, programming), "utf8"))
  assert.equal(run.case, id)
  assert.equal(run.status, "complete")
  assert.equal(run.artifact, artifact)
  assert.match(run.planner_run, /^[a-f0-9]{32}$/)
  assert.ok(run.coder_runs?.length && run.coder_runs.every((value) => /^[a-f0-9]{32}$/.test(value)))
  assert.ok(run.checks?.length)
  for (const [file, hash] of [[artifact, run.sha256], [`${id}-prompt.txt`, run.prompt_sha256]]) {
    assert.equal(createHash("sha256").update(await readFile(new URL(file, programming))).digest("hex"), hash)
  }
  const previews = id === "snake" ? ["snake-preview.webp", "snake-match.webm"] : [`${id}-preview.webp`]
  for (const file of previews) {
    assert.equal(createHash("sha256").update(await readFile(new URL(`../assets/${file}`, programming))).digest("hex"), run.media_sha256[file])
  }
}
const researchRun = JSON.parse(await readFile(new URL("research-run.json", programming), "utf8"))
assert.equal(researchRun.status, "complete")
assert.equal(researchRun.template.version, "v1")
for (const [file, hash] of [["research-report.html", researchRun.html_sha256], ["research-prompt.txt", researchRun.prompt_sha256]]) {
  assert.equal(createHash("sha256").update(await readFile(new URL(file, programming))).digest("hex"), hash)
}
const analysisToolRun = JSON.parse(await readFile(new URL("analysis-tool-v1-run.json", programming), "utf8"))
assert.equal(analysisToolRun.workflow, "deep-analysis")
assert.equal(analysisToolRun.status, "complete")
assert.equal(analysisToolRun.template, "v1")
const analysisReport = await readFile(new URL("analysis-tool-v1.html", programming))
assert.equal(createHash("sha256").update(analysisReport).digest("hex"), analysisToolRun.html_sha256)
assert.match(showcase, /<main id="content">\s*<section [^>]*id="film"[\s\S]*?<video id="film-player"/)
assert.match(showcase, /<iframe [^>]*src="programming\/research-report\.html"/)
assert.doesNotMatch(showcase, /<!-- show:/)
const galleryIds = [...showcase.matchAll(/\bid="([^"]+)"/g)].map(([, id]) => id)
assert.equal(new Set(galleryIds).size, galleryIds.length, "Showcase anchors must be unique")
for (const [, id] of showcase.matchAll(/href="#([^"]+)"/g)) assert.ok(galleryIds.includes(id), `Missing showcase anchor ${id}`)
for (const id of ["cases", "samples", "library", "platform", "software", "mechanical", "office",
  "presentation", "workbook", "form", "film", "grading", "computer", "media-extraction",
  "solar", "pelican", "snake", "review", "strategy", "agenda-heading", "research"]) {
  assert.ok(showcase.includes(`id="${id}"`), `Missing showcase anchor ${id}`)
}
const schedule = await readFile(new URL("showcase/calendar/index.html", output), "utf8")
const dates = []
const titles = []
for (const name of ["design-review", "bench-check", "handoff-review"]) {
  const calendar = await readFile(new URL(`showcase/assets/${name}.ics`, output), "utf8")
  assert.match(calendar, /BEGIN:VCALENDAR\r?\nVERSION:2\.0\r?\nPRODID:-\/\/Mocon\/\/Calendar\/\/EN/)
  const stamps = [...calendar.matchAll(/DT(?:START|END):(\d{4})(\d{2})(\d{2})T(\d{2})(\d{2})(\d{2})Z/g)]
  assert.equal(stamps.length, 2)
  dates.push(...stamps.map(([, y, m, d, h, minute, s]) => `${y}-${m}-${d}T${h}:${minute}:${s}Z`))
  titles.push(calendar.match(/^SUMMARY:(.+)$/m)?.[1])
}
assert.deepEqual([...schedule.matchAll(/<time datetime="([^"]+)"/g)].map(([, date]) => date), dates)
assert.deepEqual([...schedule.matchAll(/<h3>([^<]+)<\/h3>/g)].map(([, title]) => title), titles)
for (const [, path] of showcase.matchAll(/(?:href|src|poster|data-office|data-demo|data-model)="(?![#/]|https?:)([^"#]+)(?:#[^"]*)?"/g)) {
  const target = new URL(`showcase/${path}`, output)
  await access(path.endsWith("/") ? new URL("index.html", target) : target)
}
await access(new URL("showcase/filens/office.js", output))
await access(new URL("showcase/filens/style.css", output))
await access(new URL("showcase/filens/model/model.js", output))
await access(new URL("showcase/filens/model/style.css", output))

const ledger = await readFile(new URL("showcase/assets/equipment-ledger.zip", output))
const ledgerCheck = JSON.parse(await readFile(new URL("showcase/assets/equipment-ledger-verification.json", output), "utf8"))
assert.equal(createHash("sha256").update(ledger).digest("hex"), ledgerCheck.sha256)

const grade = JSON.parse(await readFile(new URL("showcase/assets/tide-grade-verification.json", output), "utf8"))
const plate = JSON.parse(await readFile(new URL("showcase/assets/mounting-panel-verification.json", output), "utf8"))
const enclosure = JSON.parse(await readFile(new URL("showcase/assets/mocon-home-node-run.json", output), "utf8"))
const mediaExtraction = JSON.parse(await readFile(new URL("showcase/assets/tide-media-verification.json", output), "utf8"))
assert.equal(plate.drc_violations, 0)
assert.equal(plate.edge_cuts_segment_and_arc_match, true)
assert.equal(plate.geometry_unchanged_after_annotations, true)
assert.equal(plate.non_plated_holes.count, 4)
assert.match(await readFile(new URL("showcase/assets/mounting-panel.kicad_pcb", output), "utf8"), /\(title "Mocon Home Node - LAN Panel"\)/)
assert.equal(enclosure.status, "complete")
assert.match(enclosure.id, /^[0-9a-f]{32}$/)
assert.equal(mediaExtraction.cues.length, 2)
assert.equal(mediaExtraction.source_sha256, grade.sha256[mediaExtraction.source])
for (const [name, sha256] of Object.entries({ ...grade.sha256, [grade.source]: grade.source_sha256, ...plate.sha256, ...enclosure.sha256, ...mediaExtraction.sha256 })) {
  const bytes = await readFile(new URL(`showcase/assets/${name}`, output))
  assert.equal(createHash("sha256").update(bytes).digest("hex"), sha256)
}
const showcaseScript = await readFile(new URL("showcase/showcase.js", output), "utf8")
const gradeStyle = new Map()
const gradeEvents = new Map()
const split = { value: "50", hidden: true, closest: () => ({ style: { setProperty: gradeStyle.set.bind(gradeStyle) } }),
  addEventListener: gradeEvents.set.bind(gradeEvents) }
runInNewContext(showcaseScript, { window: {}, document: {
  querySelector: selector => selector === "#grade-split" ? split : { addEventListener() {} },
  querySelectorAll: () => [],
} })
assert.equal(split.hidden, false)
assert.equal(gradeStyle.get("--split"), "50%")
split.value = "20"
gradeEvents.get("input")()
assert.equal(gradeStyle.get("--split"), "20%")

const investing = new URL("showcase/investing/", output)
const investingPage = await readFile(new URL("index.html", investing), "utf8")
assert.match(investingPage, /href="order\.py" download/)
assert.deepEqual(await readFile(new URL("order.py", investing)), await readFile(new URL("../examples/investing/order.py", import.meta.url)))
const prices = readPrices(await readFile(new URL("april-2025.csv", investing), "utf8"))
const review = reviewPrices(prices, "2025-04-01", "2025-04-30")
assert.equal(prices.rows.length, 30)
assert.equal(review.dates.length, 21)
assert.ok(!review.dates.includes("2025-04-18"))
assert.deepEqual(review.series.map(({ symbol, change, drawdown }) =>
  [symbol, (change * 100).toFixed(2), (drawdown * 100).toFixed(2)]), [
  ["AAPL", "-4.79", "-22.99"], ["VOO", "-1.17", "-11.98"], ["BTC-USD", "10.58", "-10.47"],
])
assert.throws(() => reviewPrices(prices, "2025-04-05", "2025-04-06"), /至少两个/)
assert.throws(() => readPrices("date,AAPL\n2025-04-31,100"), /日期/)
assert.throws(() => readPrices("date,AAPL\n2025-04-01,0"), /正数/)
assert.ok(showcase.includes('href="#review"'))
const strategyPrices = readPrices("date,AAPL\n2025-04-01,100\n2025-04-02,120\n2025-04-03,110\n2025-04-04,100\n2025-04-05,140\n2025-04-06,130")
const settings = { symbol: "AAPL", start: "2025-04-01", end: "2025-04-06", window: 2, feeBps: 0, capital: 1000 }
const backtest = backtestTrend(strategyPrices, settings)
assert.deepEqual(backtest.trades.map(({ side, signalDate, date, price }) => [side, signalDate, date, price]), [
  ["买入", "2025-04-02", "2025-04-03", 110], ["卖出", "2025-04-03", "2025-04-04", 100],
  ["买入", "2025-04-05", "2025-04-06", 130],
])
assert.equal(backtest.equity.toFixed(2), "909.09")
assert.deepEqual(backtest.daily.map(({ holdEquity }) => holdEquity), [1000, 1200, 1100, 1000, 1400, 1300])
assert.equal(backtest.hold.fees, 0)
assert.equal(backtest.pending.signalDate, "2025-04-06")
assert.equal(backtestTrend(strategyPrices, { ...settings, start: "2025-04-03" }).trades.length, 1)
assert.ok(backtestTrend(strategyPrices, { ...settings, feeBps: 100 }).equity < backtest.equity)
const demoBacktest = backtestTrend(prices, { symbol: "AAPL", start: "2025-04-01", end: "2025-04-30" })
assert.deepEqual([demoBacktest.daily.length, demoBacktest.equity.toFixed(2), demoBacktest.hold.equity.toFixed(2)], [21, "10711.74", "9511.52"])

console.log("Both pages, local assets, charts, and demo placement passed.")

const prepared = new URL("prepared/", output)
const catalog = JSON.parse(await readFile(new URL("index.json", prepared), "utf8"))
assert.equal(catalog.format, 1)
assert.equal(catalog.runner.path, "run.py")
assert.ok(catalog.packages.length > 0)
const page = await readFile(new URL("index.html", prepared), "utf8")
for (const artifact of [catalog.runner, catalog.author, ...catalog.bindingExamples, ...catalog.packages]) {
  const bytes = await readFile(new URL(artifact.path, prepared))
  assert.equal(createHash("sha256").update(bytes).digest("hex"), artifact.sha256)
  assert.ok(page.includes(`href="${artifact.path}" download`))
  assert.ok(page.includes(artifact.sha256))
  if (artifact.commands) assert.deepEqual(JSON.parse(bytes).commands, artifact.commands)
  if (artifact.write_step) assert.equal(JSON.parse(bytes).write_step, artifact.write_step)
}
assert.match(page, /--command "查资料「验收期限」并打开原文"/)
assert.match(page, /--bindings time-bindings.json/)
assert.ok(page.includes('href="reference.json" download'))
const reference = JSON.parse(await readFile(new URL("reference.json", prepared), "utf8"))
assert.equal(reference.format, 1)
assert.ok(reference.cases.length > 0)
assert.equal(createHash("sha256").update(await readFile(new URL("mocon-prepared.py", prepared))).digest("hex"), catalog.runner.sha256)
console.log("The prepared workflow page, downloads and catalog hashes passed.")

const picks = Array.from(page.matchAll(/data-package="([^"]+)" data-version="([^"]+)" data-sha256="([^"]+)"/g), (match) => match.slice(1))
assert.deepEqual(picks, catalog.packages.filter((entry) => !entry.write_step && entry.tools.every((tool) => tool.startsWith("mcp.")))
  .map(({ id, version, sha256 }) => [id, version, sha256]))
const pickerSource = await readFile(new URL("picker.js", prepared), "utf8")
const installPath = runInNewContext(pickerSource + "\ninstallPath", { document: { addEventListener() {} } })
assert.equal(installPath(" -lake's\\", "bash"), "' -lake'\\''s\\'")
assert.equal(installPath("-cache", "bash"), "'./-cache'")
assert.equal(installPath("C:\\Kai’s files\\", "powershell"), "'C:\\Kai’’s files\\.'")
assert.equal(installPath(" ", "bash"), null)
assert.equal(installPath("a\tb", "bash"), null)
assert.equal(installPath('bad"name', "powershell"), null)
const installServer = runInNewContext(pickerSource + "\ninstallServer", { document: { addEventListener() {} } })
assert.equal(installServer("-time", "powershell"), "--server='-time'")
assert.equal(installServer("Team’s time", "powershell"), "--server='Team’’s time'")
assert.equal(installServer('a "quoted" name', "bash"), "--server='a \"quoted\" name'")
assert.equal(installServer("broken\tname", "bash"), null)
const installReadOnly = runInNewContext(pickerSource + "\ninstallReadOnly", { document: { addEventListener() {} } })
assert.equal(installReadOnly("lab=team=-lookup", ["lab", "lab=team"], "powershell"), "--read-only='lab=team=-lookup'")
assert.equal(installReadOnly("other=lookup", ["lab"], "powershell"), null)
assert.equal(installReadOnly("lab=", ["lab"], "bash"), null)
console.log("Catalog picker pins and shell quoting passed.")
