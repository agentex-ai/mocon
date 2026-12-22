"""Replay varied user sentences and optionally compare small local models."""

import argparse
from collections import defaultdict
import json
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
from time import monotonic
from urllib.request import Request, urlopen

from pypdf import PdfReader


ROOT = Path(__file__).resolve().parents[2]
BRIDGE = ROOT / "prepared/skill-bridges/pdf"
CLASSIC = runpy.run_path(str(BRIDGE / "scripts/mocon_pdf.py"))
ONE = runpy.run_path(str(BRIDGE / "scripts/mocon_pdf_request.py"))["request"]
WRITE_PDF = runpy.run_path(str(Path(__file__).with_name("check.py")))["write_pdf"]
NAMES = ("合同 终稿.pdf", "摘要.pdf", "季度报表.pdf")
CONTENT = [["Contract " + str(page) for page in range(1, 7)],
           ["Summary " + str(page) for page in range(1, 4)],
           ["Quarter " + str(page) for page in range(1, 5)]]
CASES = (
    ("帮我看看附件2总共有几页？", {"pages": 3}),
    ("季度报表.pdf 的总页数是多少？", {"pages": 4}),
    ("三份材料分别有多少页？", {"pages": dict(zip(NAMES, (6, 3, 4), strict=True))}),
    ("麻烦把第一个附件的第三页原文抄出来。", {"text": CONTENT[0][2:3]}),
    ("摘出合同 终稿.pdf 第二页到第四页的文字。", {"text": CONTENT[0][1:4]}),
    ("给我摘要.pdf的最后两页原文。", {"text": CONTENT[1][1:3]}),
    ("Please extract pages 2 to 3 of file 3 verbatim.", {"text": CONTENT[2][1:3]}),
    ("告诉我第二份有几页，再提取它的第一页原文。", {"pages": 3, "text": CONTENT[1][:1]}),
    ("把第二份和第一份合成一份 PDF。", {"attachments": [2, 1]}),
    ("把季度报表.pdf、摘要.pdf 按这个顺序拼成一份，保存为会前资料.pdf。", {"attachments": [3, 2], "name": "会前资料.pdf"}),
    ("把上传的 PDF 按原顺序都合并一下。", {"attachments": [1, 2, 3]}),
    ("Merge all the attachments in reverse order.", {"attachments": [3, 2, 1]}),
)


def tool(name, description, properties, required=()):
    return {"type": "function", "function": {"name": name, "description": description,
            "parameters": {"type": "object", "properties": properties, "required": list(required),
                           "additionalProperties": False}}}


ATTACHMENT = {"type": "integer", "enum": [1, 2, 3], "description": "One-based attachment number"}
TYPED = (
    tool("prepared_pdf_pages", "Count the pages in one PDF.", {"attachment": ATTACHMENT}, ["attachment"]),
    tool("prepared_pdf_text", "Extract verbatim text from one PDF. Omit pages for the whole PDF.",
         {"attachment": ATTACHMENT, "pages": {"type": "string", "description": "One page or an inclusive range, e.g. 2-4"}},
         ["attachment"]),
    tool("prepared_pdf_merge", "Merge the selected PDFs in order. Default is upload order.",
         {"order": {"type": "array", "items": ATTACHMENT},
          "name": {"type": "string", "description": "Optional result file name"}}),
)
REQUEST = tool("prepared_pdf_request", "Execute the user's original PDF request on the current attachments.", {})


def actual_pages(output):
    return [page.extract_text().strip() for page in PdfReader(output).pages]


def correct(expected, result, output):
    if "pages" in expected and result.get("pages") != expected["pages"]:
        return False
    if "text" in expected and (not isinstance(result.get("text"), str) or
            [page.strip() for page in result["text"].split("\f") if page.strip()] != expected["text"]):
        return False
    if "attachments" in expected:
        order = expected["attachments"]
        return (result.get("attachments") == order and result.get("name") == expected.get("name", "合并.pdf")
                and output.is_file() and actual_pages(output) == [page for index in order for page in CONTENT[index - 1]])
    return True


def typed(name, arguments, files, output, accumulated):
    if name == "prepared_pdf_merge":
        order = arguments.get("order", [1, 2, 3])
        if len(set(order)) != len(order) or any(type(index) is not int or index not in (1, 2, 3) for index in order):
            raise ValueError("Invalid PDF order")
        output.unlink(missing_ok=True)
        CLASSIC["merge"]([files[index - 1] for index in order], output)
        return {"attachments": order, "name": arguments.get("name", "合并.pdf")}
    index = arguments["attachment"]
    if type(index) is not int or index not in (1, 2, 3):
        raise ValueError("Invalid PDF attachment")
    path = files[index - 1]
    if name == "prepared_pdf_text":
        return {"text": CLASSIC["extract_text"](path, arguments.get("pages"))}
    if name == "prepared_pdf_pages":
        pages = CLASSIC["page_count"](path)
        if accumulated.get("page_counts"):
            accumulated["page_counts"][NAMES[index - 1]] = pages
        else:
            accumulated["page_counts"] = {NAMES[index - 1]: pages}
        return {"pages": pages}
    raise ValueError("Unknown tool")


def trial(base, model, mode, query, expected, files, output, original):
    sentence = mode == "sentence"
    instructions = ((BRIDGE / "ENTRY.md").read_text(encoding="utf-8").split("In other agents")[0] if sentence
                    else original if mode == "original" else
                    "For PDF counts, extraction and merges, use the corresponding PDF tool. For multiple PDFs use attachment numbers.")
    messages = [{"role": "system", "content": instructions},
                {"role": "user", "content": query + "\n附件\n" + "\n".join(f"{i}. {name}" for i, name in enumerate(NAMES, 1))}]
    result, tokens, calls = {}, 0, 0
    started = monotonic()
    for turn in range(1, 3):
        body = json.dumps({"model": model, "messages": messages, "tools": [REQUEST] if sentence else TYPED,
                           "temperature": 0, "max_tokens": 224, "cache_prompt": False}).encode()
        with urlopen(Request(base + "/v1/chat/completions", body, {"Content-Type": "application/json"}), timeout=70) as response:
            answer = json.load(response)
        tokens += answer["usage"]["total_tokens"]
        reply = answer["choices"][0]["message"]
        messages.append({"role": "assistant", "content": reply.get("content") or "", "tool_calls": reply.get("tool_calls", [])})
        for call in reply.get("tool_calls", []):
            calls += 1
            try:
                function = call["function"]
                arguments = json.loads(function["arguments"])
                if not isinstance(arguments, dict):
                    raise ValueError("Tool arguments must be an object")
                if sentence:
                    if function["name"] != "prepared_pdf_request" or arguments:
                        raise ValueError("Call prepared_pdf_request with an empty object")
                    output.unlink(missing_ok=True)
                    returned = ONE(query, files, output)
                else:
                    returned = typed(function["name"], arguments, files, output, result)
                result.update(returned)
                if isinstance(expected.get("pages"), dict) and "page_counts" in result:
                    result["pages"] = result["page_counts"]
            except (OSError, ValueError, KeyError, TypeError) as error:
                returned = {"error": str(error)}
            messages.append({"role": "tool", "tool_call_id": call["id"], "content": json.dumps(returned, ensure_ascii=False)})
        if correct(expected, result, output):
            break
        messages.append({"role": "user", "content": "请用工具补全原请求。"})
    return {"mode": mode, "success": correct(expected, result, output), "rounds": turn, "tokens": tokens,
            "calls": calls, "seconds": round(monotonic() - started, 3)}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base")
    parser.add_argument("--model")
    parser.add_argument("--original", type=Path, help="compare with the upstream SKILL.md and the same typed tools")
    parser.add_argument("--browser-suite", type=Path, help="export verified PDF fixture results for the browser test")
    args = parser.parse_args()
    if args.browser_suite and not args.original:
        parser.error("--browser-suite requires the original SKILL.md")
    with tempfile.TemporaryDirectory() as temp:
        work = Path(temp)
        files = [work / name for name in NAMES]
        for file, content in zip(files, CONTENT, strict=True):
            WRITE_PDF(file, content)
        output = work / "merged.pdf"
        replay = []
        for query, expected in CASES:
            output.unlink(missing_ok=True)
            result = ONE(query, files, output)
            assert correct(expected, result, output), (query, result)
            replay.append({"request": query, "expected": expected, "verified": result})
        result = ONE("给我第二页原文，只需要这一页。", files[:1], output)
        assert correct({"text": CONTENT[0][1:2]}, result, output), result
        output.unlink(missing_ok=True)
        query = "把第六份和第二份合并。"
        reply = subprocess.check_output([
            sys.executable, "-X", "utf8", str(BRIDGE / "scripts/mocon_pdf_request.py"),
            "--output", str(output), "--number=2", "--number=6",
            *("--label=" + name for name in NAMES[:2]), *(str(file) for file in files[:2]),
        ], input=query.encode(), timeout=20)
        assert json.loads(reply)["attachments"] == [6, 2]
        assert actual_pages(output) == CONTENT[1] + CONTENT[0]
        for query in ("合并合同 终稿.pdf与不存在.pdf", "把第三份和第二份合并，排除第一份",
                      "提取摘要.pdf第1和第3页原文", "合并第一份的第2页和第二份"):
            try:
                ONE(query, files, work / "must-not-create.pdf")
            except ValueError:
                assert not (work / "must-not-create.pdf").exists()
            else:
                raise AssertionError(query)
        try:
            ONE("合并合同.pdf和第三份", files, work / "must-not-create.pdf", labels=("合同.pdf", "合同.pdf", NAMES[2]))
        except ValueError:
            assert not (work / "must-not-create.pdf").exists()
        else:
            raise AssertionError("Ambiguous PDF filename was accepted")
        print("PDF sentence replay passed", flush=True)
        if args.browser_suite:
            entry = (BRIDGE / "ENTRY.md").read_text(encoding="utf-8").split("In other agents")[0]
            suite = {"format": 1, "names": NAMES, "pages": CONTENT, "cases": replay,
                     "before": {"instructions": args.original.read_text(encoding="utf-8"), "tools": TYPED},
                     "after": {"instructions": entry, "tools": [REQUEST]}}
            args.browser_suite.write_text(json.dumps(suite, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        if args.base:
            results = defaultdict(list)
            upstream = args.original.read_text(encoding="utf-8") if args.original else None
            modes = ("typed", "sentence", "original") if upstream else ("typed", "sentence")
            for idx, (query, expected) in enumerate(CASES):
                offset = idx % len(modes)
                for mode in modes[offset:] + modes[:offset]:
                    output.unlink(missing_ok=True)
                    row = trial(args.base, args.model, mode, query, expected, files, output, upstream)
                    results[mode].append(row)
                    print(json.dumps({"case": idx + 1, **row}), flush=True)
            for mode, rows in results.items():
                print(json.dumps({"mode": mode, "successful": sum(row["success"] for row in rows),
                                  "first_try": sum(row["success"] and row["rounds"] == 1 for row in rows),
                                  "mean_tokens": round(sum(row["tokens"] for row in rows) / len(rows), 1),
                                  "mean_calls": round(sum(row["calls"] for row in rows) / len(rows), 2)}), flush=True)
