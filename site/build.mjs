import { createHash } from "node:crypto"
import { copyFile, cp, mkdir, readFile, readdir, writeFile } from "node:fs/promises"

const root = new URL("../", import.meta.url)
const output = new URL("site-dist/", root)
const media = new URL("media/", output)

await cp(new URL("site/public/", root), output, { recursive: true })

const showcaseSource = new URL("site/public/showcase/", root)
const showcasePage = await readFile(new URL("index.html", showcaseSource), "utf8")
// ponytail: reuse the existing static exhibit sections at build time. The gallery and the
// direct links share the same content without loading an entire page inside each preview.
const showcaseParts = {
  studio: /<section class="studio-shots"[\s\S]*?<\/section>/,
  programming: /<section class="case program-case" id="solar"[\s\S]*?(?=\s*<section class="case" id="research")/,
  research: /<section class="case" id="research"[\s\S]*?(?=\s*<\/main>)/,
  office: /<section class="case" id="workbook"[\s\S]*?(?=\s*<\/main>)/,
  calendar: /<section class="agenda"[\s\S]*?<\/section>/,
  investing: /<main class="shell invest" id="review">([\s\S]*?)<\/main>/,
}
const exhibits = await Promise.all(Object.entries(showcaseParts).map(async ([name, pattern]) => {
  const directory = name === "research" ? "programming" : name
  const page = await readFile(new URL(`${directory}/index.html`, showcaseSource), "utf8")
  const match = page.match(pattern)
  if (!match || !showcasePage.includes(`<!-- show:${name} -->`)) throw new Error(`Missing showcase section: ${name}`)
  let body = (match[1] ?? match[0]).trim()
    .replace(/\b(href|src|poster|data-office|data-demo)="(?![#/]|https?:)([^"]+)"/g, (_, attribute, path) =>
      `${attribute}="${path.startsWith("../") ? path.slice(3) : `${directory}/${path}`}"`)
    .replaceAll('href="office/#workbook"', 'href="#workbook"')
  if (["programming", "office", "research"].includes(name)) body = body.replace(/<\/?h2\b/g, (tag) => tag.slice(0, -1) + "3")
  if (name === "investing") body = body.replace("<h1>", '<h2 id="review-title">').replace("</h1>", "</h2>")
  return [`<!-- show:${name} -->`, body]
}))
let gallery = showcasePage
for (const [marker, html] of exhibits) gallery = gallery.replace(marker, () => html)
await writeFile(new URL("showcase/index.html", output), gallery)

await mkdir(media, { recursive: true })
await Promise.all([
  copyFile(new URL("examples/investing/order.py", root), new URL("showcase/investing/order.py", output)),
  copyFile(new URL("crates/mocon/assets/mocon-logo.png", root), new URL("mocon-logo.png", media)),
  copyFile(new URL("docs/media/mocon-demo.gif", root), new URL("demo.gif", media)),
  copyFile(new URL("docs/media/mocon-android-demo.mp4", root), new URL("android-demo.mp4", media)),
  copyFile(new URL("docs/media/mocon-android-screens.webp", root), new URL("android-screens.webp", media)),
  copyFile(new URL("docs/media/mocon-handoff-demo.mp4", root), new URL("handoff-demo.mp4", media)),
  copyFile(new URL("docs/media/mocon-handoff-demo.webp", root), new URL("handoff-demo.webp", media)),
  copyFile(new URL("docs/media/mocon-product-overview-zh-CN.pptx", root), new URL("mocon-product-overview-zh-CN.pptx", media)),
])

const prepared = new URL("prepared/", output)
const packages = new URL("packages/", prepared)
const source = new URL("prepared/recipes/", root)
await mkdir(packages, { recursive: true })
const sha256 = (content) => createHash("sha256").update(content).digest("hex")
const pickerFiles = ["install-picker.html", "public/prepared/picker.css", "public/prepared/picker.js"]
const picker = await Promise.all(pickerFiles.map((name) => readFile(new URL(name, import.meta.url), "utf8")))
async function publish(source, path, transform) {
  let content = await readFile(new URL(source, root))
  if (transform) content = Buffer.from(transform(content.toString("utf8")))
  await writeFile(new URL(path, prepared), content)
  return { path, sha256: sha256(content) }
}
const [runner, author, timeBinding, pdfBindings, pdfCli, filesystemBinding, listDirectoryBinding, learnBinding,
  gitBinding, weatherBinding, weatherHttp, githubRepoBinding, githubRepoHttp, huggingFaceConfig, gradioConfig] = await Promise.all([
  publish("prepared/run.py", "run.py"),
  publish("prepared/prepare.py", "prepare.py", (text) => {
    const marker = /^CATALOG_PICKER = None\r?$/m
    if (!marker.test(text)) throw new Error("Missing catalog installer assets marker in prepare.py")
    return text.replace(marker, () => "CATALOG_PICKER = " + JSON.stringify(picker))
  }),
  publish("examples/prepared-external-mcp/bindings.example.json", "time-bindings.example.json"),
  publish("examples/prepared-pdf/pdf-bindings.example.json", "pdf-bindings.example.json"),
  publish("examples/prepared-pdf/pdf-cli.example.json", "pdf-cli.example.json"),
  publish("examples/prepared-filesystem/bindings.example.json", "filesystem-bindings.example.json"),
  publish("examples/prepared-filesystem/list-directory-bindings.example.json", "list-directory-bindings.example.json"),
  publish("examples/prepared-learn/bindings.example.json", "learn-bindings.example.json"),
  publish("examples/prepared-git/bindings.example.json", "git-bindings.example.json"),
  publish("examples/prepared-weather/weather-bindings.example.json", "weather-bindings.example.json"),
  publish("examples/prepared-weather/weather-http.example.json", "weather-http.example.json"),
  publish("examples/prepared-openapi/github-repo-bindings.example.json", "github-repo-bindings.example.json"),
  publish("examples/prepared-openapi/github-repo-http.example.json", "github-repo-http.example.json"),
  publish("examples/prepared-huggingface/mcp.example.json", "huggingface-mcp.example.json"),
  publish("examples/prepared-gradio/mcp.example.json", "gradio-mcp.example.json"),
])
await publish("api/skill-wrap.py", "skill-wrap.py")
await copyFile(new URL(runner.path, prepared), new URL("mocon-prepared.py", prepared))
const entries = []
for (const name of (await readdir(source)).filter((file) => file.endsWith(".json")).sort()) {
  const content = await readFile(new URL(name, source))
  const recipe = JSON.parse(content)
  if (recipe.format !== 1 || !/^[a-z][a-z0-9_-]{0,47}$/.test(recipe.id)
      || !/^\d+\.\d+\.\d+$/.test(recipe.version) || name !== `${recipe.id}-${recipe.version}.json`) {
    throw new Error(`Invalid prepared package filename or version: ${name}`)
  }
  if (content.length > 65536) throw new Error(`Prepared package exceeds 64 KiB: ${name}`)
  await writeFile(new URL(name, packages), content)
  entries.push({
    id: recipe.id, version: recipe.version, title: recipe.title, description: recipe.description,
    path: `packages/${name}`, sha256: sha256(content),
    tools: [...new Set(recipe.steps.map((step) => step.tool))].sort(),
    ...(recipe.commands ? { commands: recipe.commands } : {}),
    ...(recipe.write_step ? { write_step: recipe.write_step } : {}),
  })
}
entries.sort((a, b) => a.id.localeCompare(b.id) || b.version.localeCompare(a.version, "en", { numeric: true }))
const catalog = { format: 1, runner, author, bindingExamples: [timeBinding, pdfBindings, pdfCli, filesystemBinding,
  listDirectoryBinding, learnBinding, gitBinding, weatherBinding, weatherHttp, githubRepoBinding, githubRepoHttp, huggingFaceConfig, gradioConfig], packages: entries }
await writeFile(new URL("index.json", prepared), JSON.stringify(catalog, null, 2) + "\n")
const escape = (value) => value.replace(/[&<>"']/g, (char) => ({
  "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
}[char]))
const canCombine = (entry) => !entry.write_step && entry.tools.length > 0
  && entry.tools.every((tool) => tool.length <= 80 && /^mcp\.[a-z][a-z0-9_-]{0,47}(\.[a-z][a-z0-9_-]{0,47})*$/.test(tool))
const page = new URL("index.html", prepared)
const template = await readFile(new URL("site/public/prepared/index.html", root), "utf8")
const example = entries.find((entry) => entry.id === "library-lookup" && entry.version === "1.1.0")
const time = entries.find((entry) => entry.id === "utc-to-shanghai" && entry.version === "1.1.0")
const minutes = entries.find((entry) => entry.id === "mcp-time-get-time-ago" && entry.version === "1.0.0")
const pdf = entries.find((entry) => entry.id === "pdf-text-and-info" && entry.version === "1.0.0")
const directoryRecipe = entries.find((entry) => entry.id === "ensure-directory" && entry.version === "1.0.0")
const listDirectory = entries.find((entry) => entry.id === "mcp-filesystem-list-directory" && entry.version === "1.0.0")
const datefmt = entries.find((entry) => entry.id === "datefmt-utc-shanghai" && entry.version === "1.0.0")
const learn = entries.find((entry) => entry.id === "microsoft-learn-search" && entry.version === "1.0.0")
const gitStatus = entries.find((entry) => entry.id === "mcp-git-working-tree-status" && entry.version === "1.0.0")
const weather = entries.find((entry) => entry.id === "openclaw-current-weather" && entry.version === "1.0.0")
const githubRepo = entries.find((entry) => entry.id === "github-repository-overview" && entry.version === "1.0.0")
const huggingFace = entries.find((entry) => entry.id === "huggingface-model-info" && entry.version === "1.0.0")
const gradio = entries.find((entry) => entry.id === "gradio-docs-search" && entry.version === "1.0.0")
if (!example || !time || !minutes || !pdf || !directoryRecipe || !listDirectory || !datefmt || !learn || !gitStatus || !weather || !githubRepo || !huggingFace || !gradio) throw new Error("Missing packages used by the prepared page")
await writeFile(page, template
  .replace("<!-- install-picker -->", () => picker[0])
  .replace("<!-- runner-sha256 -->", catalog.runner.sha256)
  .replace("<!-- author-sha256 -->", catalog.author.sha256)
  .replace("<!-- binding-sha256 -->", timeBinding.sha256)
  .replace("<!-- pdf-bindings-sha256 -->", pdfBindings.sha256)
  .replace("<!-- pdf-cli-sha256 -->", pdfCli.sha256)
  .replace("<!-- pdf-sha256 -->", pdf.sha256)
  .replace("<!-- filesystem-binding-sha256 -->", filesystemBinding.sha256)
  .replace("<!-- mkdir-sha256 -->", directoryRecipe.sha256)
  .replace("<!-- list-directory-binding-sha256 -->", listDirectoryBinding.sha256)
  .replace("<!-- list-directory-sha256 -->", listDirectory.sha256)
  .replace("<!-- learn-binding-sha256 -->", learnBinding.sha256)
  .replace("<!-- learn-sha256 -->", learn.sha256)
  .replace("<!-- git-binding-sha256 -->", gitBinding.sha256)
  .replace("<!-- git-status-sha256 -->", gitStatus.sha256)
  .replaceAll("<!-- weather-sha256 -->", weather.sha256)
  .replace("<!-- weather-binding-sha256 -->", weatherBinding.sha256)
  .replace("<!-- weather-http-sha256 -->", weatherHttp.sha256)
  .replace("<!-- github-repo-sha256 -->", githubRepo.sha256)
  .replace("<!-- github-repo-binding-sha256 -->", githubRepoBinding.sha256)
  .replace("<!-- huggingface-config-sha256 -->", huggingFaceConfig.sha256)
  .replaceAll("<!-- huggingface-sha256 -->", huggingFace.sha256)
  .replace("<!-- gradio-config-sha256 -->", gradioConfig.sha256)
  .replace("<!-- gradio-sha256 -->", gradio.sha256)
  .replace("<!-- github-repo-http-sha256 -->", githubRepoHttp.sha256)
  .replaceAll("<!-- datefmt-sha256 -->", datefmt.sha256)
  .replaceAll("<!-- example-sha256 -->", example.sha256)
  .replaceAll("<!-- time-sha256 -->", time.sha256)
  .replace("<!-- minutes-sha256 -->", minutes.sha256)
  .replace("<!-- prepared-packages -->", () => entries.map((entry) => `
      <article class="recipe" id="${entry.id}-${entry.version}">
        <div>
          <h3>${escape(entry.title)} <small>${entry.version}</small></h3>
          <p>${escape(entry.description)}</p>
          ${entry.commands ? `<p><code>${escape(entry.commands[0])}</code></p>` : ""}
          ${entry.id === "gradio-docs-search" ? '<p><a href="#run-gradio">安装时在本机声明搜索工具为只读</a></p>' : ""}
          <details>
            <summary>版本与工具权限</summary>
            <dl>
              ${entry.commands ? `<dt>可用句式</dt><dd>${entry.commands.map((command) => `<code>${escape(command)}</code>`).join(" ")}</dd>` : ""}
              <dt>能力</dt><dd>${entry.tools.map((tool) => `<code>${escape(tool)}</code>`).join(" ")}</dd>
              ${entry.write_step ? `<dt>本机写入</dt><dd><code>${escape(entry.write_step)}</code> 需要本机授权</dd>` : ""}
              <dt>SHA-256</dt><dd><code>${entry.sha256}</code></dd>
            </dl>
          </details>
        </div>
        <div class="recipe-actions">
          <a class="button" href="${entry.path}" download>下载预制包</a>
          ${canCombine(entry) ? `<label class="recipe-pick" hidden>
            <input type="checkbox" autocomplete="off" data-package="${entry.id}" data-version="${entry.version}" data-sha256="${entry.sha256}" data-title="${escape(entry.title)}" aria-label="加入安装 ${escape(entry.title)} ${entry.version}">
            加入安装
          </label>` : ""}
        </div>
      </article>`).join("\n")))
