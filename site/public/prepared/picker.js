function installQuote(value, shell) {
  return shell === "powershell"
    ? "'" + value.replace(/['‘’‚‛]/g, (char) => char + char) + "'"
    : "'" + value.replaceAll("'", "'\\''") + "'"
}

function installPath(path, shell) {
  if (!path.trim() || /[\p{Cc}\p{Zl}\p{Zp}]/u.test(path)) return null
  if (path.startsWith("-")) path = "./" + path
  if (shell === "powershell") {
    if (path.includes('"')) return null
    // ponytail: directory arguments can end in \. to avoid Windows PowerShell 5.1 losing the closing quote.
    if (path.endsWith("\\")) path += "."
  }
  return installQuote(path, shell)
}

function installLiteral(value, shell) {
  if (/[\p{Cc}]|[^\S ]/u.test(value)) return null
  if (shell === "powershell" && (value.includes('"') || value.includes(" ") && value.endsWith("\\"))) return null
  return installQuote(value, shell)
}

function installServer(name, shell) {
  const value = [...name].length <= 128 ? installLiteral(name, shell) : null
  return value === null ? null : "--server=" + value
}

function installReadOnly(declaration, names, shell) {
  const server = names.reduce((longest, name) => (
    name.length > longest.length && declaration.startsWith(name + "=") ? name : longest
  ), "")
  const tool = declaration.slice(server.length + 1)
  const value = server && tool && [...tool].length <= 128 ? installLiteral(declaration, shell) : null
  return value === null ? null : "--read-only=" + value
}

document.addEventListener("DOMContentLoaded", () => {
  const panel = document.querySelector("#install")
  const empty = document.querySelector("#install-empty")
  const options = document.querySelector("#install-options")
  const catalog = document.querySelector("#install-catalog-address")
  const catalogPin = panel.dataset.catalogSha256
  const source = document.querySelector("#install-source")
  const clientSource = document.querySelector("#install-client-source")
  const inventorySource = document.querySelector("#install-inventory-source")
  const clientConfig = document.querySelector("#install-client-config")
  const serverList = document.querySelector("#install-servers")
  const readOnlyList = document.querySelector("#install-read-only")
  const inventories = document.querySelector("#install-inventories")
  const template = document.querySelector("#install-inventory-field")
  const output = document.querySelector("#install-output")
  const format = document.querySelector("#install-format")
  const shell = document.querySelector("#install-shell")
  const hint = document.querySelector("#install-hint")
  const result = document.querySelector("#install-result")
  const command = document.querySelector("#install-command")
  const copy = document.querySelector("#install-copy")
  const feedback = document.querySelector("#install-feedback")
  const shortcut = document.querySelector(".install-shortcut")
  const picks = document.querySelectorAll("input[data-package]")
  const selected = new Map()
  shell.value = /^Win/i.test(navigator.userAgentData?.platform || navigator.platform) ? "powershell" : "bash"
  if (catalogPin) {
    catalog.value = location.protocol === "file:" ? "index.json" : new URL("index.json", location.href).href
    document.querySelector("#install-catalog-source").hidden = false
  }

  function render() {
    empty.hidden = selected.size > 0
    options.hidden = shortcut.hidden = selected.size === 0
    shortcut.textContent = "组合安装（" + selected.size + "）"
    feedback.textContent = ""
    const args = ["python", "-X", "utf8", "prepare.py", "catalog-install"]
    const live = source.value === "client"
    clientSource.hidden = !live
    inventorySource.hidden = live
    const toolNames = new Set()
    let invalid = false
    let missing = false
    function readPath(field) {
      const path = installPath(field.value, shell.value)
      missing ||= !field.value.trim()
      invalid ||= path === null && !!field.value.trim()
      field.setAttribute("aria-invalid", String(path === null && field.value !== ""))
      return path
    }
    if (catalogPin) args.push("--catalog", readPath(catalog), "--catalog-sha256", catalogPin)
    for (const { pick, field } of selected.values()) {
      const { package: id, version, sha256 } = pick.dataset
      toolNames.add(id.replaceAll("-", "_"))
      args.push("--release", id, version, sha256)
      if (!live) args.push(readPath(field))
    }
    let invalidServers = false
    let invalidReadOnly = false
    if (live) {
      args.push("--client-config", readPath(clientConfig))
      const names = serverList.value.split("\n").filter((name) => name.trim())
      const servers = names.map((name) => installServer(name, shell.value))
      invalidServers = servers.includes(null) || new Set(names).size !== names.length
      missing ||= !names.length
      serverList.setAttribute("aria-invalid", String(invalidServers))
      for (const server of servers) args.push(server)
      const declarations = readOnlyList.value.split("\n").filter((line) => line.trim())
      const approved = declarations.map((line) => installReadOnly(line, names, shell.value))
      invalidReadOnly = approved.includes(null) || new Set(declarations).size !== declarations.length
      readOnlyList.setAttribute("aria-invalid", String(invalidReadOnly))
      for (const tool of approved) args.push(tool)
    }
    args.push("--output", readPath(output), "--format", format.value)
    let message = ""
    if (selected.size > 32) message = "每次最多安装 32 个流程。"
    else if (toolNames.size < selected.size) message = "有两个流程会注册为同名工具，请取消其中一个。"
    else if (invalidServers) message = "每行填写一个不同的服务名。包含英文双引号或空格加末尾反斜杠的名称可用 Bash / Zsh。"
    else if (invalidReadOnly) message = "每行只读声明须使用已选服务名=工具名。请核对名称和重复项。"
    else if (invalid) message = "请检查路径。路径不能包含控制字符，Windows 路径也不能包含英文双引号。"
    else if (catalogPin && !catalog.value.trim()) message = "请填写流程目录索引路径或地址。"
    else if (missing) message = live ? "请填写配置文件、服务名和新建安装目录。" : "请填写扫描目录和新建安装目录。"
    if (hint.textContent !== message) hint.textContent = message
    result.hidden = selected.size === 0 || message !== ""
    command.value = result.hidden ? "" : args.join(" ")
    command.scrollTop = 0
  }

  for (const pick of picks) {
    pick.checked = false
    pick.closest("label").hidden = false
    pick.addEventListener("change", () => {
      const { package: id, version, title } = pick.dataset
      let current = selected.get(id)
      if (pick.checked) {
        if (current) {
          current.pick.checked = false
          current.pick = pick
        } else {
          const row = template.content.firstElementChild.cloneNode(true)
          current = { pick, row, field: row.querySelector("input") }
          selected.set(id, current)
          inventories.append(row)
        }
        current.row.querySelector("span").textContent = title + " " + version + " 的扫描目录"
      } else if (current?.pick === pick) {
        current.row.remove()
        selected.delete(id)
      }
      render()
    })
  }
  options.addEventListener("input", render)
  copy.addEventListener("click", async () => {
    const value = command.value
    try {
      await navigator.clipboard.writeText(value)
      if (command.value === value) feedback.textContent = "已复制"
    } catch {
      if (command.value !== value) return
      command.focus()
      command.select()
      feedback.textContent = "已选中命令，可手动复制"
    }
  })
  panel.hidden = picks.length === 0
})
