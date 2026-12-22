"""Verify a prepared PDF workflow against the original Poppler commands."""

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
EXAMPLE = Path(__file__).resolve().parent
RECIPE = ROOT / "prepared/recipes/pdf-text-and-info-1.0.0.json"
SENTENCE = "提取 PDF「{file}」的正文和信息"


def write_json(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def write_pdf(path, pages):
    objects = [b"<< /Type /Catalog /Pages 2 0 R >>", b"", b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"]
    children = []
    for line in pages:
        page = len(objects) + 1
        children.append(f"{page} 0 R")
        objects.append((f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 360 400] "
                        f"/Resources << /Font << /F1 3 0 R >> >> /Contents {page + 1} 0 R >>").encode())
        stream = f"BT /F1 12 Tf 72 330 Td ({line}) Tj ET".encode("ascii")
        objects.append(f"<< /Length {len(stream)} >>\nstream\n".encode() + stream + b"\nendstream")
    objects[1] = f"<< /Type /Pages /Kids [{' '.join(children)}] /Count {len(pages)} >>".encode()
    data, offsets = bytearray(b"%PDF-1.4\n"), []
    for index, obj in enumerate(objects, 1):
        offsets.append(len(data))
        data += f"{index} 0 obj\n".encode() + obj + b"\nendobj\n"
    start = len(data)
    data += f"xref\n0 {len(objects) + 1}\n0000000000 65535 f \n".encode()
    for offset in offsets:
        data += f"{offset:010} 00000 n \n".encode()
    data += f"trailer\n<< /Size {len(objects) + 1} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n".encode()
    path.write_bytes(data)


def runner_command(directory):
    return [sys.executable, "-I", "-S", "-X", "utf8", str(directory / "mocon-prepared.py")]


def fixtures(directory, poppler, runner):
    directory.mkdir(parents=True)
    shutil.copyfile(runner, directory / "mocon-prepared.py")
    cli = json.loads((EXAMPLE / "pdf-cli.example.json").read_bytes())
    bindings = json.loads((EXAMPLE / "pdf-bindings.example.json").read_bytes())
    for tool, executable in [("pdf_text", "pdftotext"), ("pdf_info", "pdfinfo")]:
        program = poppler / (executable + (".exe" if os.name == "nt" else ""))
        assert program.is_file(), program
        cli["tools"][tool]["program"] = str(program)
    for binding in bindings["bindings"].values():
        binding["program"] = sys.executable
        binding["args"][:0] = ["-I", "-S"]
    write_json(directory / "pdf-cli.json", cli)
    write_json(directory / "pdf-bindings.json", bindings)

    allowed = directory / "pdf-input"
    (allowed / "资料").mkdir(parents=True)
    docs = {"single.pdf": ["Batch acceptance 2042"],
            "资料/双页 报告.pdf": ["North office page one", "South office page two"]}
    write_pdf(directory / "private.pdf", ["Outside configured directory"])
    (allowed / "not-pdf.txt").write_text("Unsupported extension", encoding="utf-8")

    runner = runner_command(directory)
    contracts = []
    for capability in bindings["bindings"]:
        data = subprocess.check_output([*runner, "contract", capability, "--bindings", str(directory / "pdf-bindings.json")],
                                       timeout=25)
        contract = json.loads(data)
        contracts.append(contract)
        write_json(directory / (capability + ".json"), contract)
    write_json(directory / "tools.json", {"tools": [contract["tool"] for contract in contracts]})

    cases = []
    for relative, pages in docs.items():
        file = allowed / relative
        write_pdf(file, pages)
        case = {"name": relative, "command": SENTENCE.format(file=relative), "inputs": {"file": relative},
                "calls": [], "result": {}}
        for key, (capability, binding) in zip(("text", "info"), bindings["bindings"].items()):
            spec = cli["tools"][binding["tool"]]
            args = [str(file) if arg == "{file}" else arg for arg in spec["arguments"]]
            text = subprocess.check_output([spec["program"], *args], timeout=10).decode("utf-8")
            case["result"][key] = text
            case["calls"].append({"tool": capability, "arguments": {"file": relative}, "returns": {"text": text}})
        assert all(page in case["result"]["text"] for page in pages)
        assert f"Pages:           {len(pages)}" in case["result"]["info"]
        cases.append(case)
    write_json(directory / "replay.json", cases)
    return cases, cli


def check(directory, recipe, cases, cli):
    runner = runner_command(directory)
    digest = hashlib.sha256(recipe.read_bytes()).hexdigest()
    source_env = {key: value for key, value in os.environ.items() if not key.startswith("MOCON_")}
    bindings = directory / "pdf-bindings.json"
    subprocess.run([*runner, "replay", str(recipe), "--cases", str(directory / "replay.json")],
                   check=True, env=source_env, timeout=10)
    command = [*runner, "run", str(recipe), "--bindings", str(bindings), "--sha256", digest, "--command"]
    for case in cases:
        actual = subprocess.check_output([*command, case["command"]], timeout=25, env=source_env)
        assert json.loads(actual) == case["result"], case["name"]
    case = cases[-1]
    for arguments, flags in [(case["inputs"], []), ({}, ["--input", f"file={case['inputs']['file']}"])]:
        request = [{"method": "tools/list"}, {"method": "tools/call", "params": {
            "name": "pdf_text_and_info", "arguments": arguments}}]
        payload = "".join(json.dumps({"jsonrpc": "2.0", "id": i, **frame}) + "\n"
                          for i, frame in enumerate(request)).encode()
        stdio = [*runner, "stdio", str(recipe), "--bindings", str(bindings), "--sha256", digest, *flags]
        output = subprocess.check_output(stdio, input=payload, env=source_env, timeout=25)
        listed, returned = [json.loads(line)["result"] for line in output.splitlines()]
        assert set(listed["tools"][0]["inputSchema"]["properties"]) == set(arguments)
        assert returned["structuredContent"] == case["result"]
    for bad in ("../private.pdf", "not-pdf.txt", str(directory / "private.pdf"), "single.pdf:stream"):
        failed = subprocess.run([*command, SENTENCE.format(file=bad)], capture_output=True, timeout=25, env=source_env)
        assert failed.returncode != 0 and not failed.stdout, bad
        assert "MCP 能力调用失败" in failed.stderr.decode("utf-8"), failed.stderr
    cli["tools"]["pdf_text"]["arguments"][0] = "-raw"
    write_json(directory / "pdf-cli.json", cli)
    drift = subprocess.run([*command, cases[0]["command"]], capture_output=True, timeout=25, env=source_env)
    assert drift.returncode != 0 and not drift.stdout and "契约已变更" in drift.stderr.decode("utf-8")
    print("Both PDFs matched direct Poppler outputs. Out-of-scope paths and command drift were rejected.")


def check_bridge(directory, poppler):
    input_dir = directory / "pdf-input"
    single = str(input_dir / "single.pdf")
    multi = str(input_dir / "资料/双页 报告.pdf")
    merge = str(directory / "combined.pdf")
    env = os.environ | {"PATH": str(poppler) + os.pathsep + os.environ["PATH"]}
    bridge = ROOT / "prepared/skill-bridges/pdf/scripts/mocon_pdf.py"
    script = [sys.executable, "-P", "-X", "utf8", str(bridge)]

    def run(*args, check=True):
        return subprocess.run([*script, *args], check=check, capture_output=True, env=env, timeout=15)

    assert json.loads(run("pages", multi).stdout) == 2
    text = json.loads(run("text", multi, "--pages", "第 2 页").stdout)
    assert "South office page two" in text and "North office page one" not in text
    assert run("text", multi, "--pages", "第 2 至 3 页", check=False).returncode != 0
    run("merge", multi, single, "--output", merge)
    text = json.loads(run("text", merge).stdout)
    assert text.index("North office page one") < text.index("South office page two") < text.index("Batch acceptance 2042")
    original = Path(merge).read_bytes()
    assert run("merge", single, multi, "--output", merge, check=False).returncode != 0
    assert Path(merge).read_bytes() == original
    print("The three-operation PDF bridge passed page count, range validation and ordered merge checks.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--poppler", type=Path, required=True, help="directory containing pdfinfo and pdftotext")
    parser.add_argument("--runner", type=Path, default=ROOT / "prepared/run.py")
    parser.add_argument("--package", type=Path, default=RECIPE)
    parser.add_argument("--record", type=Path, help="create fixtures and independent replay in this new directory")
    parser.add_argument("--bridge", action="store_true", help="also check the whole-Skill pilot (requires pypdf)")
    args = parser.parse_args()
    if args.record:
        fixtures(args.record.resolve(), args.poppler.resolve(), args.runner.resolve())
        return
    with tempfile.TemporaryDirectory() as work:
        directory = Path(work) / "pdf-check"
        cases, cli = fixtures(directory, args.poppler.resolve(), args.runner.resolve())
        check(directory, args.package.resolve(), cases, cli)
        if args.bridge:
            check_bridge(directory, args.poppler.resolve())


if __name__ == "__main__":
    main()
