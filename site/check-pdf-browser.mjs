import assert from "node:assert/strict"
import { readFile } from "node:fs/promises"

const directory = new URL("./public/prepared/check/", import.meta.url)
const suite = JSON.parse(await readFile(new URL("pdf-suite.json", directory), "utf8"))
const dates = JSON.parse(await readFile(new URL("date-suite.json", directory), "utf8"))
const module = await readFile(new URL("check.js", directory))
globalThis.document = { querySelector: () => ({ addEventListener() {} }) }
const { passed, replayTool, reportMetrics } = await import("data:text/javascript;base64," + module.toString("base64"))

assert.equal(suite.cases.length, 12)
for (const sample of suite.cases) {
  const output = replayTool(suite, sample, {}, "after", { name: "prepared_pdf_request", arguments: "{}" })
  assert(passed(sample, output), sample.request)
  assert.throws(() => replayTool(
    suite, sample, {}, "after", { name: "prepared_pdf_request", arguments: '{"query":"rewritten"}' }
  ))
}

const sample = suite.cases.find(item => item.expected.attachments && item.expected.name)
const reference = { name: "prepared_pdf_merge", arguments: JSON.stringify({
  order: sample.expected.attachments, name: sample.expected.name,
}) }
assert(passed(sample, replayTool(suite, sample, {}, "before", reference)))
reference.arguments = JSON.stringify({ order: [...sample.expected.attachments].reverse(), name: sample.expected.name })
assert(!passed(sample, replayTool(suite, sample, {}, "before", reference)))

assert.equal(dates.cases.length, 12)
for (const sample of dates.cases) {
  assert(passed(sample, replayTool(dates, sample, {}, "after", { name: "skill_datefmt_request", arguments: "{}" })))
}
const dateCall = (name, args) => replayTool(dates, {}, {}, "before", { name, arguments: JSON.stringify(args) })
assert(passed(dates.cases[0], dateCall("datefmt_iso_check", { timestamp: "2026-09-15T07:42:00+05:30" })))
assert(!passed(dates.cases[0], dateCall("datefmt_iso_check", { timestamp: "2026-09-15T07:42:00Z" })))
assert(passed(dates.cases[4], dateCall("datefmt_add_days", { day: "2024-03-01", days: -1 })))
assert(!passed(dates.cases[4], dateCall("datefmt_add_days", { day: "2024-03-01", days: 1 })))
assert.throws(() => dateCall("datefmt_add_days", { day: "2024-02-30", days: 1 }))

const before = { successes: 1, firstPasses: 1, totalTokens: 8373 }
const after = { successes: 3, firstPasses: 3, totalTokens: 1509 }
assert.deepEqual(reportMetrics(before, after, 3), [
  ["通过率", "33% (1/3)", "100% (3/3)", "+67 个百分点"],
  ["首轮通过", "1 条", "3 条", "+2 条"],
  ["平均 token/条", "2,791", "503", "−82%"],
])
assert.deepEqual(reportMetrics({ ...after, totalTokens: null }, before, 3)[2],
  ["平均 token/条", "—", "2,791", "—"])

const page = await readFile(new URL("../index.html", directory), "utf8")
const figures = [...page.matchAll(/<figure class="benchmark-chart"[^>]*>([\s\S]+?)<\/figure>/g)]
assert.equal(figures.length, 3)
for (const [, figure] of figures) {
  const [before, after] = [...figure.matchAll(/--share: ([\d.]+)%"><strong>([^<]+)<\/strong>/g)]
  const value = (label) => {
    const [number, total = 1] = label.replaceAll(",", "").split("/").map(Number)
    return number / total
  }
  const max = Math.max(value(before[2]), value(after[2]))
  for (const [, share, label] of [before, after]) {
    assert.ok(Math.abs(value(label) / max * 100 - Number(share)) < .01, label)
  }
}
console.log("Browser replay checks PDF merge order, date offsets, signed days and argument drift.")
