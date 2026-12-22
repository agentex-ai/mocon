"""Import a complete Skill and attach a prepared bridge for its pinned source."""

import argparse
from functools import lru_cache
import hashlib
import http.client
import io
import json
import logging
import os
from pathlib import Path, PurePosixPath
import re
import runpy
import stat
import zipfile
from http.server import BaseHTTPRequestHandler
from urllib.parse import parse_qs, quote, unquote, urlencode, urlsplit, urlunsplit


MAX_DOWNLOAD = 48 * 1024 * 1024
MAX_SOURCE = 16 * 1024 * 1024
MAX_RESPONSE = 4 * 1024 * 1024
SLUG = re.compile(r"[a-z0-9]+(?:-[a-z0-9]+)*")
GITHUB_SEGMENT = re.compile(r"[A-Za-z0-9_.-]{1,100}")
ORIGINAL_LINK = re.compile(rb"(?m)^Read \[(MOCON-ORIGINAL(?:-[0-9]+)?\.md)\]\(\1\) for the full workflow\. "
                           rb"Resolve its relative paths from this skill directory\.\r?$")
RELEASES = Path(__file__).resolve().parents[1] / "prepared/skill-bridges"


def public_source(value):
    url = urlsplit(value)
    if url.scheme != "https" or url.netloc not in ("github.com", "skills.sh", "clawhub.ai"):
        raise ValueError("请输入 GitHub、skills.sh 或 ClawHub 的公开 HTTPS 链接。")
    parts = [unquote(item) for item in url.path.strip("/").split("/")]
    if any(not portable_name(item) or "/" in item for item in parts) or any(
        not GITHUB_SEGMENT.fullmatch(item) for item in parts[:2]
    ):
        raise ValueError("链接含有无法识别的路径。请使用 Skill 页面上的网址。")
    if url.netloc == "clawhub.ai" and (len(parts) == 2 or len(parts) == 3 and parts[1] == "skills"):
        slug = parts[-1]
        if SLUG.fullmatch(slug):
            return "clawhub.ai", "/api/v1/download?" + urlencode({"slug": slug}), False, None, slug
    if url.netloc == "skills.sh" and len(parts) == 3 and SLUG.fullmatch(parts[2]):
        return "codeload.github.com", f"/{parts[0]}/{parts[1]}/zip/HEAD", True, None, parts[2]
    if url.netloc == "github.com" and len(parts) >= 2:
        archive = f"/{parts[0]}/{parts[1]}/zip/"
        if len(parts) == 2:
            return "codeload.github.com", archive + "HEAD", True, None, None
        if len(parts) >= 4 and parts[2] == "tree" and GITHUB_SEGMENT.fullmatch(parts[3]):
            folder = "/".join(parts[4:]) if len(parts) > 4 else None
            return "codeload.github.com", archive + quote(parts[3]), True, folder, None
        if len(parts) >= 5 and parts[2] == "blob" and parts[-1] == "SKILL.md" and GITHUB_SEGMENT.fullmatch(parts[3]):
            return "codeload.github.com", archive + quote(parts[3]), True, "/".join(parts[4:-1]), None
    raise ValueError("请提交 Skill 详情页、GitHub Skill 目录或 SKILL.md 链接。")


def download(host, path, limit=MAX_DOWNLOAD):
    connection = http.client.HTTPSConnection(host, timeout=12)
    try:
        connection.request("GET", path, headers={"User-Agent": "Mocon Skill Import"})
        with connection.getresponse() as response:
            if response.status != 200:
                raise ValueError(f"源站返回 HTTP {response.status}。请检查链接或稍后重试。")
            data = response.read(limit + 1)
            if len(data) > limit:
                raise ValueError("源文件超过下载上限。请选择更小的公开 Skill 来源。")
            return data
    finally:
        connection.close()


def portable_name(name):
    return all(part not in ("", ".", "..") and not part.endswith((" ", "."))
               and not re.search(r'[\\:<>"]|[?*|\x00-\x1f]', part)
               and part.split(".", 1)[0].upper() not in {"CON", "PRN", "AUX", "NUL"}
               and not re.fullmatch(r"(?:COM|LPT)[1-9](?:\..*)?", part.upper()) for part in name.split("/"))


def selected_files(raw, github, folder, slug):
    with zipfile.ZipFile(io.BytesIO(raw)) as archive:
        entries = {}
        for item in archive.infolist():
            if item.is_dir():
                continue
            path = item.filename.partition("/")[2] if github else item.filename
            if not path or path.startswith("__MACOSX/"):
                continue
            if path in entries:
                raise ValueError("源归档含有重复的文件路径。")
            entries[path] = item
        choices = [path for path in entries if path.rsplit("/", 1)[-1] == "SKILL.md" and portable_name(path)]
        if folder is not None:
            choices = [path for path in choices if path == (folder + "/" if folder else "") + "SKILL.md"]
        elif slug and len(choices) > 1:
            choices = [path for path in choices if path.rsplit("/", 2)[-2:-1] == [slug]]
        if len(choices) != 1:
            raise ValueError("此链接对应不到唯一的 Skill。请提交含 SKILL.md 的具体目录链接。")
        prefix = choices[0][:-len("SKILL.md")]
        selected = {path[len(prefix):]: entry for path, entry in entries.items() if path.startswith(prefix)}
        if sum(item.file_size for item in selected.values()) > MAX_SOURCE:
            raise ValueError("这个 Skill 的文件总量超过 16 MiB。")
        if len({name.casefold() for name in selected}) != len(selected) or any(
            not portable_name(name) or stat.S_ISLNK(item.external_attr >> 16) or item.flag_bits & 1
            for name, item in selected.items()
        ):
            raise ValueError("这个 Skill 包含不兼容的文件名、链接或加密文件。")
        files = {}
        executable = set()
        for name, item in selected.items():
            with archive.open(item) as source:
                raw_file = source.read(item.file_size + 1)
            if len(raw_file) != item.file_size:
                raise ValueError("源归档的文件内容与清单不一致。")
            files[name] = raw_file
            if item.create_system == 3 and (item.external_attr >> 16) & 0o111:
                executable.add(name)
        return files, executable


def github_directory(repo, ref, folder):
    page = download("github.com", f"/{repo}/tree/{ref}/{quote(folder)}", 2 * 1024 * 1024).decode("utf-8")
    match = re.search(r'<script[^>]+data-target="react-app.embeddedData"[^>]*>(.*?)</script>', page, re.S)
    try:
        route = json.loads(match[1])["payload"]["codeViewTreeRoute"]
        tree = route["tree"]
        commit = route["refInfo"]["currentOid"]
        if route["path"] != folder or tree["totalCount"] != len(tree["items"]) or not re.fullmatch("[0-9a-f]{40}", commit):
            raise ValueError("目录信息不完整。")
        return commit, tree["items"]
    except (KeyError, TypeError, ValueError) as error:
        raise ValueError("无法读取 GitHub Skill 目录。请提交更具体的目录链接。") from error


def github_skill(repo, ref, folder):
    commit, root_items = github_directory(repo, ref, folder)
    files = {}
    seen = set()
    remaining = MAX_SOURCE
    pending = [(folder, root_items)]
    while pending:
        current, items = pending.pop()
        for item in items:
            path = item["path"]
            if not path.startswith(current + "/") or "/" in path[len(current) + 1:] or not portable_name(path):
                raise ValueError("GitHub 目录返回了不兼容的文件路径。")
            if len(seen) >= 160 or path.casefold() in seen:
                raise ValueError("GitHub 目录含有过多文件或重复的文件路径。")
            seen.add(path.casefold())
            if item["contentType"] == "directory":
                _, subitems = github_directory(repo, commit, path)
                pending.append((path, subitems))
            elif item["contentType"] == "file":
                data = download("raw.githubusercontent.com", f"/{repo}/{commit}/{quote(path)}", remaining)
                relative = path[len(folder) + 1:]
                files[relative] = data
                remaining -= len(data)
            else:
                raise ValueError("GitHub Skill 目录包含链接或子模块。")
    return files, {"commit": commit, "directory": folder}


def content_digest(files):
    manifest = {name: hashlib.sha256(data).hexdigest() for name, data in files.items()}
    return hashlib.sha256(json.dumps(manifest, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def bridge_files(directory, limit):
    files, executable = {}, set()
    for file in sorted(directory.rglob("*")):
        info = file.lstat()
        if stat.S_ISLNK(info.st_mode) or getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT:
            raise ValueError("桥接目录不接受链接。")
        if file.is_dir():
            continue
        relative = file.relative_to(directory)
        name = relative.as_posix()
        # Vercel compiles Python files when bundling the function.
        if name == "SOURCE.sha256" or ("__pycache__" in relative.parts and file.suffix == ".pyc"):
            continue
        if not stat.S_ISREG(info.st_mode) or not portable_name(name) or info.st_size > limit:
            raise ValueError("桥接目录含有不兼容文件，或总量超过 Skill 上限。")
        with file.open("rb") as source:
            data = source.read(limit + 1)
        if len(data) > limit:
            raise ValueError("桥接文件总量超过 Skill 上限。")
        limit -= len(data)
        files[name] = data
        # Generated packages are data and the shared runner is invoked through Python.
        generated = (name in ("mocon-prepared/index.json", "mocon-prepared/run.py")
                     or name.startswith("mocon-prepared/packages/") and file.suffix == ".json")
        if info.st_mode & 0o111 and not generated:
            executable.add(name)
    entry = files.pop("ENTRY.md", b"").decode("utf-8-sig").strip()
    if not entry or not files:
        raise ValueError("桥接目录需要 ENTRY.md 和至少一个附加文件。")
    return entry, files, executable - {"ENTRY.md"}


def wrap_skill(source, files, executable, provenance, *, bridge=None, published=None):
    raw = files.get("SKILL.md", b"")
    if not raw or len(raw) > 256 * 1024:
        raise ValueError("SKILL.md 须包含内容且不超过 256 KiB。")
    front = re.match(r"\A---[ \t]*\r?\n(.+?)\r?\n---[ \t]*(?:\r?\n|$)", raw.decode("utf-8-sig"), re.S)
    name = re.search(r"^name:[ \t]*([^\r\n]+)", front[1], re.M) if front else None
    slug = name[1].strip().strip("'\"") if name else ""
    if not name or not re.search(r"^description:[ \t]*\S", front[1], re.M):
        raise ValueError("源 SKILL.md 需要有效的 name 和 description 元数据。")
    metadata = front[1]
    if len(slug) > 64 or not SLUG.fullmatch(slug):
        slug = re.sub(r"[^a-z0-9]+", "-", slug.lower()).strip("-")[:64].rstrip("-")
        if not slug:
            raise ValueError("无法从源 SKILL.md 的 name 得到可安装目录名。")
        metadata = metadata[:name.start()] + f"name: {slug}" + metadata[name.end():]
    used = {path.casefold() for path in files}

    def available(stem, suffix):
        name = stem + suffix
        index = 2
        while name.casefold() in used:
            name = f"{stem}-{index}{suffix}"
            index += 1
        return name

    original = available("MOCON-ORIGINAL", ".md")
    manifest = available("mocon-source", ".json")
    fingerprint = content_digest(files)
    if bridge is not None and (bridge / "SOURCE.sha256").read_text(encoding="ascii").strip() != fingerprint:
        raise ValueError("桥接针对不同的 Skill 内容版本。")
    if bridge is None and published is not None:
        # ponytail: address static releases by content hash and retain the original single-release layout.
        for candidate in (published / f"{slug}--{fingerprint}", published / slug):
            pin = candidate / "SOURCE.sha256"
            if pin.is_file() and pin.read_text(encoding="ascii").strip() == fingerprint:
                bridge = candidate
                break

    prepared_entry = ""
    bridge_evidence = {}
    suffix = "-wrapped.zip"
    if bridge is not None:
        prepared_entry, additions, prepared_executables = bridge_files(bridge, MAX_SOURCE - sum(map(len, files.values())))
        paths = [*used, original.casefold(), manifest.casefold(), *(path.casefold() for path in additions)]
        indexed = set(paths)
        if len(indexed) != len(paths) or any(str(parent) in indexed for path in indexed for parent in PurePosixPath(path).parents):
            raise ValueError("桥接文件与原 Skill 路径冲突。")
        bridge_evidence["bridge_sha256"] = content_digest({"ENTRY.md": prepared_entry.encode(), **additions})
        bridge_evidence["bridge_files"] = sorted(additions)
        index = json.loads(additions["mocon-prepared/index.json"]) if "mocon-prepared/index.json" in additions else {}
        suffix = "-preview.zip" if isinstance(index, dict) and index.get("verification") == "generated-probes" else "-prepared.zip"
        files = {**files, **additions}
        executable = executable | prepared_executables
        prepared_entry += "\n\n## Other workflows\n\n"

    guide = f"""---
{metadata.strip()}
---

# {slug}

{prepared_entry}Read [{original}]({original}) for the full workflow. Resolve its relative paths from this skill directory.
Choose the operation that matches the user request, then load its referenced resources as needed.
Use the bundled scripts for the steps documented by the original skill.
"""
    if len(guide.encode()) > 256 * 1024:
        raise ValueError("生成的 SKILL.md 超过 256 KiB。")
    evidence = {"source": source, **provenance, "source_content_sha256": fingerprint, **bridge_evidence,
                "original_entry": original, "original_sha256": hashlib.sha256(raw).hexdigest()}
    output = io.BytesIO()
    with zipfile.ZipFile(output, "w", compression=zipfile.ZIP_DEFLATED) as package:
        files = {**files, "SKILL.md": guide.encode(), original: raw,
                 manifest: json.dumps(evidence, ensure_ascii=False, indent=2).encode()}
        for path, data in sorted(files.items()):
            info = zipfile.ZipInfo(f"{slug}/{path}")
            info.compress_type = zipfile.ZIP_DEFLATED
            info.create_system = 3
            info.external_attr = ((0o100755 if path in executable and path != "SKILL.md" else 0o100644) << 16)
            package.writestr(info, data)
    if output.tell() > MAX_RESPONSE:
        raise ValueError("包装后的文件超过网页下载上限 4 MiB。")
    return slug + suffix, output.getvalue()


def wrap_url(value, published=RELEASES):
    host, path, github, folder, slug = public_source(value)
    source = urlsplit(value)
    canonical = urlunsplit((source.scheme, source.netloc, source.path, "", ""))
    if source.netloc == "skills.sh":
        repo = path.split("/zip/", 1)[0].lstrip("/")
        for location in (f"skills/{slug}", f".github/skills/{slug}"):
            try:
                files, provenance = github_skill(repo, "HEAD", location)
            except ValueError:
                continue
            if "SKILL.md" in files:
                return wrap_skill(canonical, files, set(), provenance, published=published)
    try:
        raw = download(host, path)
    except ValueError:
        if github and folder:
            repo, ref = path.split("/zip/", 1)
            files, provenance = github_skill(repo.lstrip("/"), ref, folder)
            return wrap_skill(canonical, files, set(), provenance, published=published)
        raise
    files, executable = selected_files(raw, github, folder, slug)
    return wrap_skill(canonical, files, executable, {"archive_sha256": hashlib.sha256(raw).hexdigest()}, published=published)


def local_source(path, folder, *, sha256=None):
    with path.open("rb") as archive:
        raw = archive.read(MAX_DOWNLOAD + 1)
    if len(raw) > MAX_DOWNLOAD:
        raise ValueError("源归档超过下载上限。")
    if sha256 is not None and hashlib.sha256(raw).hexdigest() != sha256.lower():
        raise ValueError("Skill 快照 SHA-256 不符。")
    return unwrap_source(raw, *selected_files(raw, False, folder, None))


def unwrap_source(raw, files, executable):
    wrapped = ORIGINAL_LINK.search(files["SKILL.md"])
    if not wrapped:
        return files, executable, None, {"archive_sha256": hashlib.sha256(raw).hexdigest()}
    original = wrapped[1].decode("ascii")
    records = []
    for name, data in files.items():
        if not re.fullmatch(r"mocon-source(?:-[0-9]+)?\.json", name) or len(data) > 256 * 1024:
            continue
        try:
            record = json.loads(data)
        except (ValueError, RecursionError):
            continue
        if isinstance(record, dict) and record.get("original_entry") == original:
            records.append((name, record))
    if len(records) != 1 or original not in files:
        raise ValueError("包装 Skill 缺少原始说明或唯一来源记录。")
    manifest, record = records[0]
    additions = []
    if record.get("bridge_sha256") is not None:
        additions = record.get("bridge_files")
        if additions is None:
            raise ValueError("这个旧预制包缺少桥接文件清单。请从源网址导入或使用原 Skill 归档。")
        if not isinstance(additions, list) or not additions or not isinstance(record.get("source_content_sha256"), str) or any(
            not isinstance(name, str) or name not in files or name in {"SKILL.md", original, manifest} for name in additions
        ) or len(set(additions)) != len(additions):
            raise ValueError("预制包的桥接文件清单无效。")
    if hashlib.sha256(files[original]).hexdigest() != record.get("original_sha256"):
        raise ValueError("包装 Skill 原始说明的 SHA-256 不符。")
    files["SKILL.md"] = files.pop(original)
    del files[manifest]
    for name in additions:
        del files[name]
    if "source_content_sha256" in record and content_digest(files) != record["source_content_sha256"]:
        raise ValueError("包装 Skill 内容的 SHA-256 不符。")
    provenance = {key: record[key] for key in ("archive_sha256", "commit", "directory") if key in record}
    return files, executable - {original, manifest, *additions}, record.get("source"), provenance


def hosted_preview(name, archive, endpoint, token):
    url = urlsplit(endpoint)
    if (url.scheme != "https" or not url.hostname or url.username is not None
            or not url.path or url.query or url.fragment or not token):
        raise ValueError("Skill 制作服务需要 HTTPS 地址和凭据。")
    slug = name.removesuffix("-wrapped.zip")
    preview = slug + "-preview.zip"
    connection = http.client.HTTPSConnection(url.hostname, url.port or 443, timeout=85)
    try:
        connection.request("POST", url.path, archive, {"Content-Type": "application/zip",
                           "Authorization": f"Bearer {token}", "X-Mocon-Skill-Name": slug})
        with connection.getresponse() as response:
            if response.status == 204:
                return None
            if (response.status != 200 or response.headers.get_content_type() != "application/zip"
                    or response.headers.get_filename() != preview or response.headers.get("X-Mocon-Skill") != "preview"):
                raise ValueError("Skill 制作服务未返回试用包。")
            payload = response.read(MAX_RESPONSE + 1)
            if len(payload) > MAX_RESPONSE or not zipfile.is_zipfile(io.BytesIO(payload)):
                raise ValueError("Skill 制作服务返回的归档无效。")
            files, executable = selected_files(payload, False, slug, None)
            index = json.loads(files.get("mocon-prepared/index.json", b"null"))
            if (not isinstance(index, dict) or index.get("verification") != "generated-probes"
                    or not isinstance(index.get("packages"), list) or not index["packages"]
                    or unwrap_source(payload, files, executable) != unwrap_source(archive, *selected_files(archive, False, slug, None))):
                raise ValueError("试用包与提交的源 Skill 不匹配。")
            return preview, payload
    finally:
        connection.close()


@lru_cache(maxsize=1)
def embedded_builder():
    path = RELEASES.parent / "hosted/embedded.py"
    return runpy.run_path(str(path))["preview"]


class handler(BaseHTTPRequestHandler):
    def do_POST(self):
        try:
            size = int(self.headers.get("Content-Length", 0))
            if not 0 < size <= 4096 or self.headers.get_content_type() != "application/x-www-form-urlencoded":
                raise ValueError("请提交一个公开 Skill 链接。")
            supplied = parse_qs(self.rfile.read(size).decode("utf-8"))
            fields = supplied.get("url", [])
            if len(fields) != 1:
                raise ValueError("请提交一个公开 Skill 链接。")
            name, archive = wrap_url(fields[0].strip())
        except (ValueError, zipfile.BadZipFile) as error:
            self.send_error_text(400, str(error))
        except (OSError, http.client.HTTPException):
            self.send_error_text(502, "暂时无法读取源站。请稍后重试。")
        else:
            endpoint = os.environ.get("MOCON_SKILL_BUILD_URL")
            embedded = os.environ.get("MOCON_SKILL_BUILD_EMBEDDED") == "1"
            preparation = None
            if name.endswith("-wrapped.zip"):
                try:
                    if endpoint:
                        result = hosted_preview(name, archive, endpoint, os.environ.get("MOCON_SKILL_BUILD_TOKEN"))
                    elif embedded:
                        result = embedded_builder()(name, archive)
                    else:
                        result, preparation = None, "unconfigured"
                    if result is not None:
                        name, archive = result
                    elif preparation is None:
                        preparation = "uncovered"
                except (ValueError, OSError, http.client.HTTPException, zipfile.BadZipFile, NotImplementedError, RecursionError) as error:
                    if embedded and not endpoint:
                        logging.warning("Embedded Skill preparation: %s: %.240s", type(error).__name__, str(error))
                    preparation = "unavailable"
            self.send_response(200)
            self.send_header("Content-Type", "application/zip")
            self.send_header("Content-Disposition", f'attachment; filename="{name}"')
            status = "prepared" if name.endswith("-prepared.zip") else "preview" if name.endswith("-preview.zip") else "imported"
            self.send_header("X-Mocon-Skill", status)
            if preparation:
                self.send_header("X-Mocon-Preparation", preparation)
            self.send_header("Content-Length", str(len(archive)))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(archive)

    def send_error_text(self, status, error):
        data = json.dumps({"error": error}, ensure_ascii=False).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(data)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(data)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path, help="website import ZIP or upstream Skill archive")
    parser.add_argument("--folder", help="Skill directory inside a multi-Skill archive")
    parser.add_argument("--bridge", type=Path, help="directory with SOURCE.sha256, ENTRY.md and added files")
    parser.add_argument("--output", type=Path, help="write the assembled ZIP to a new file")
    options = parser.parse_args()
    if (options.bridge is None) != (options.output is None):
        parser.error("--bridge and --output must be supplied together")
    try:
        source_files, executable_files, source_url, source_provenance = local_source(options.archive, options.folder)
        if options.output is None:
            print(content_digest(source_files))
        else:
            _, payload = wrap_skill(source_url or options.archive.name, source_files, executable_files,
                                    source_provenance, bridge=options.bridge)
            target = options.output.open("xb")
            try:
                with target:
                    target.write(payload)
            except OSError:
                options.output.unlink(missing_ok=True)
                raise
    except (OSError, ValueError, zipfile.BadZipFile) as error:
        parser.exit(1, f"{error}\n")
