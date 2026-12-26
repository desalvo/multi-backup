"""Reproduce the section index from the four pinned official PDFs, offline."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[2]
INDEX = ROOT / "docs/AGID_SECTION_PAGES.json"


def section_index(plan):
    result = {}
    for letter, source in plan["sources"].items():
        pages = {}
        for cid, row in plan["controls"].items():
            if cid.startswith(letter + "-"):
                for section, page in row["sections"].items():
                    if pages.setdefault(section, page) != page:
                        raise ValueError("Inconsistent page for " + cid)
        result[letter] = {"sha256": source["sha256"], "url": source["url"], "pages": pages}
    return result


def verify(plan, folder):
    index = section_index(plan)
    for letter, source in index.items():
        path = folder / (letter + ".pdf")
        if path.is_symlink() or not path.is_file() or not 1 <= path.stat().st_size <= 16 * 1024**2:
            raise ValueError("Unexpected document " + letter)
        data = path.read_bytes()
        if hashlib.sha256(data).hexdigest() != source["sha256"]:
            raise ValueError("Unexpected revision " + letter)
        pages = subprocess.check_output(
            ["pdftotext", "-layout", "-enc", "UTF-8", "-", "-"], input=data,
            timeout=60).decode("utf-8").split("\f")
        for section, number in source["pages"].items():
            heading = r"(?m)^[ \t]*" + re.escape(section) + r"\.?[ \t]+[A-Za-zÀ-Ù]"
            if not 1 <= number <= len(pages) or not re.search(heading, pages[number - 1]):
                raise ValueError(f"Missing section {letter} {section} on page {number}")
    return index


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path, help="Local A.pdf, B.pdf, C.pdf and D.pdf")
    parser.add_argument("--new-index", type=Path, help="Create a fresh file for review")
    args = parser.parse_args()
    plan = json.loads((ROOT / "docs/AGID_AUTOMATION.json").read_bytes())
    result = verify(plan, args.folder)
    if args.new_index:
        with args.new_index.open("x", encoding="utf-8") as output:
            json.dump(result, output, sort_keys=True, indent=2)
            output.write("\n")
    elif result != json.loads(INDEX.read_bytes()):
        raise SystemExit("Section index differs from the checked sources")
    print("Verified", sum(len(row["pages"]) for row in result.values()), "distinct AgID section locations")
