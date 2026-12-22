"""Run a page count, verbatim extraction or merge from one PDF request."""

import argparse
import json
from pathlib import Path
import re
import subprocess
import sys


sys.path.insert(0, str(Path(__file__).resolve().parent))
from mocon_pdf import extract_text, merge, page_count


DIGITS = "零一二三四五六七八九"
NUMBER = r"[0-9零〇一二两三四五六七八九十百千]{1,9}"
PAGES = re.compile(
    rf"(?<![这那同每另])(?:第\s*)?({NUMBER})(?:\s*页?\s*(?:到|至|[-–—~～])\s*(?:第\s*)?({NUMBER}))?\s*页"
    rf"|\bpages?\s+({NUMBER})(?:\s*(?:to|[-–—])\s*({NUMBER}))?(?![0-9])",
    re.I,
)
ATTACHMENT = re.compile(rf"第\s*({NUMBER})\s*(?:份|个|号)|附件\s*({NUMBER})|\b(?:file|attachment)\s+({NUMBER})\b", re.I)
EDGE_PAGES = re.compile(rf"(前|最\s*后|末)\s*({NUMBER})?\s*页|\b(first|last)\s*(?:({NUMBER})\s+)?pages?\b", re.I)


def number(value):
    if value.isascii():
        return int(value)
    value = value.replace("两", "二").replace("〇", "零")
    if all(ch in DIGITS for ch in value):
        return int("".join(str(DIGITS.index(ch)) for ch in value))
    total, digit = 0, 0
    for char in value:
        if char in DIGITS:
            digit = DIGITS.index(char)
        elif char in "十百千":
            total += (digit or 1) * 10 ** ("十百千".index(char) + 1)
            digit = 0
        else:
            raise ValueError("无法识别数字")
    return total + digit


def request(query, files, output=None, *, labels=(), numbers=()):
    if not query.strip() or len(query) > 4096 or len(files) != len(set(files)):
        raise ValueError("需要一条清晰的 PDF 请求和不同的附件")
    numbers = list(numbers or range(1, len(files) + 1))
    labels = list(labels or (Path(file).name for file in files))
    if len(files) != len(labels) or len(files) != len(numbers) or len(set(numbers)) != len(files):
        raise ValueError("附件清单无效")
    name = re.search(r'(?:命名为|文件名(?:是|为)?|保存为|叫作?|\b(?:name it|save as|named)\b)\s*["“「]?(?P<name>[^"”」<>:/\\|?*\r\n,，。；;]{1,80}?\.pdf)(?![\w.])', query, re.I)
    mentions = query if name is None else query[:name.start()] + query[name.end():]
    matches = []
    remaining = mentions
    for index, label in zip(numbers, labels, strict=True):
        filename = rf"(?<![a-z0-9_.-]){re.escape(label)}(?![a-z0-9_.-])"
        for match in re.finditer(filename, mentions, re.I):
            if sum(other.casefold() == label.casefold() for other in labels) > 1:
                raise ValueError("附件重名，请用本轮附件编号")
            matches.append((match.start(), match.end(), index))
        remaining = re.sub(filename, "", remaining, flags=re.I)
    if re.search(r"\.pdf(?![a-z0-9_.-])", remaining, re.I):
        raise ValueError("请求中有文件名与本轮 PDF 不符")
    for match in ATTACHMENT.finditer(mentions):
        matches.append((match.start(), match.end(), number(next(value for value in match.groups() if value))))
    selected = list(dict.fromkeys(index for _, _, index in sorted(matches)))
    if any(index not in numbers for index in selected):
        raise ValueError("附件编号超出本轮清单")

    count = re.search(r"几页|多少页|页数|总页|\b(?:how many pages|page count|number of pages)\b", mentions, re.I)
    text = re.search(r"提取|摘出|抄出|原文|正文|文字|读出|\b(?:extract|transcribe|verbatim|text)\b", mentions, re.I)
    combine = re.search(r"合并|合成|拼成|拼接|并成|\b(?:merge|combine|join)\b", mentions, re.I)
    if re.search(r"不(?:要|用|必)[^，。；,;]{0,12}(?:合并|提取|统计)|\b(?:do not|don't)\s+(?:merge|combine|extract)\b", mentions, re.I):
        raise ValueError("请求中有排除操作，请明确要执行的 PDF 操作")
    if combine:
        if count or text:
            raise ValueError("请明确合并与读取的先后关系")
        if PAGES.search(mentions) or EDGE_PAGES.search(mentions) or re.search(
                r"删除|删掉|跳页|旋转|水印|加密|解密|\b(?:delete|rotate|watermark|encrypt|decrypt)\b", mentions, re.I):
            raise ValueError("合并只接收整份 PDF。请先用原 Skill 处理需要调整的页面")
        if re.search(r"除了?|排除|跳过|不要|不含|\b(?:except|exclude|skip|without)\b", mentions, re.I):
            raise ValueError("请明确列出要合并的附件")
        if re.search(r"倒序|反过来|\breverse\b", mentions, re.I):
            selected = list(reversed(selected or numbers))
        elif re.search(r"在前|放(?:在)?前面|在后|放(?:在)?后面|\bbefore\b|\bafter\b", mentions, re.I):
            ordered = sorted(matches)
            priority = {}
            for position, (_, end, index) in enumerate(ordered):
                suffix = mentions[end:ordered[position + 1][0] if position + 1 < len(ordered) else None]
                mark = re.match(r'\s*["”」`]?\s*(?:放在?|排在?|在)\s*(前|后)', suffix)
                if mark:
                    priority[index] = -1 if mark[1] == "前" else 1
            if not priority or len(set(priority.values())) != len(priority):
                raise ValueError("请明确合并的附件顺序")
            selected.sort(key=lambda index: priority.get(index, 0))
        selected = selected or numbers
        result_name = name["name"].strip() if name else "合并.pdf"
        if not re.fullmatch(r"[^.\s][^<>:/\\|?*\x00-\x1f]{0,79}\.pdf", result_name, re.I):
            raise ValueError("PDF 文件名无效")
        merge([files[numbers.index(index)] for index in selected], output or result_name)
        return {"name": result_name, "attachments": selected}
    if not (count or text):
        raise ValueError("可以查询总页数、提取原文或合并附件")
    if not selected:
        if len(files) == 1:
            selected = numbers
        elif count and not text and re.search(r"各|分别|每份|全部|\b(?:each|both|all)\b", mentions, re.I):
            selected = numbers
        else:
            raise ValueError("请指出要处理的 PDF 附件")
    if len(selected) != 1:
        if count and not text:
            return {"pages": {labels[numbers.index(index)]: page_count(files[numbers.index(index)]) for index in selected}}
        raise ValueError("提取原文时请指出一份 PDF")
    file = files[numbers.index(selected[0])]
    result = {"pages": page_count(file)} if count else {}
    if text:
        edge = list(EDGE_PAGES.finditer(mentions))
        ranges = list(PAGES.finditer(EDGE_PAGES.sub("", mentions)))
        if (len(ranges) > 1 or re.search(rf"{NUMBER}\s*(?:页\s*)?(?:[、,，和与]|\band\b)\s*(?:第\s*)?{NUMBER}\s*页", mentions, re.I)
                or len(edge) + len(ranges) > 1
                or (not ranges and not edge and re.search(r"指定页|那一页|几页的|奇数页|偶数页|\b(?:selected|odd|even) pages\b", mentions, re.I))):
            raise ValueError("请指定一个页码或一段连续页")
        pages = None
        if ranges:
            first, last = ranges[0].groups()[:2] if ranges[0][1] else ranges[0].groups()[2:]
            pages = f"{number(first)}-{number(last or first)}"
        if edge:
            front, quantity, english, english_quantity = edge[0].groups()
            amount = number(quantity or english_quantity or "1")
            end = amount if front == "前" or english and english.lower() == "first" else page_count(file)
            pages = f"{end - amount + 1}-{end}"
        result["text"] = extract_text(file, pages)
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("files", nargs="+")
    parser.add_argument("--output")
    parser.add_argument("--label", action="append", default=[])
    parser.add_argument("--number", action="append", type=int, default=[])
    options = parser.parse_args()
    try:
        query = sys.stdin.buffer.read(16_385)
        if len(query) > 16_384:
            raise ValueError("请求文本超出长度限制")
        result = request(query.decode("utf-8"), options.files, options.output, labels=options.label, numbers=options.number)
        print(json.dumps(result, ensure_ascii=True))
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        parser.exit(1, f"{error}\n")
