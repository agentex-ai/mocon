"""Read and extract PDF pages with Poppler and merge PDFs with pypdf."""

import argparse
import json
import os
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory


def pdf(path):
    path = Path(path).resolve(strict=True)
    if path.suffix.lower() != ".pdf" or not path.is_file():
        raise ValueError("Expected a PDF file")
    return str(path)


def poppler(program, *args):
    return subprocess.run([program, *args], check=True, timeout=60, capture_output=True).stdout.decode("utf-8")


def page_count(file):
    result = poppler("pdfinfo", "-enc", "UTF-8", pdf(file))
    match = re.search(r"^Pages:[ \t]+([0-9]+)\r?$", result, re.M)
    if not match:
        raise ValueError("Could not read the page count")
    return int(match[1])


def extract_text(file, pages=None):
    flags = []
    if pages is not None:
        # ponytail: one page or a contiguous range. Use the original Skill for arbitrary page sets.
        match = re.fullmatch(r"\s*(?:第\s*)?([0-9]{1,9})(?:\s*(?:-|–|到|至)\s*([0-9]{1,9}))?\s*页?\s*", pages)
        if not match:
            raise ValueError("Expected a page number or an inclusive range such as 2–4")
        first, last = int(match[1]), int(match[2] or match[1])
        if not 1 <= first <= last <= page_count(file):
            raise ValueError("The requested range is outside the PDF")
        flags = ["-f", str(first), "-l", str(last)]
    return poppler("pdftotext", "-layout", "-enc", "UTF-8", *flags, pdf(file), "-")


def merge(files, output):
    from pypdf import PdfWriter

    destination = Path(output).absolute()
    if len(files) < 2 or destination.suffix.lower() != ".pdf":
        raise ValueError("Expected at least two input PDFs and a PDF output path")
    sources = [pdf(file) for file in files]
    with TemporaryDirectory(dir=destination.parent) as folder:
        merged = Path(folder) / "merged.pdf"
        with PdfWriter() as writer:
            for source in sources:
                writer.append(source, import_outline=False)
            writer.write(merged)
        os.link(merged, destination)
    return str(destination)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="operation", required=True)
    count = commands.add_parser("pages")
    count.add_argument("file")
    text = commands.add_parser("text")
    text.add_argument("file")
    text.add_argument("--pages")
    combine = commands.add_parser("merge")
    combine.add_argument("files", nargs="+")
    combine.add_argument("--output", required=True)
    args = vars(parser.parse_args())
    execute = {"pages": page_count, "text": extract_text, "merge": merge}[args.pop("operation")]
    try:
        print(json.dumps(execute(**args), ensure_ascii=True))
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        parser.exit(1, f"{error}\n")
