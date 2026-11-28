#!/usr/bin/env python3
"""Extract the captured NIV chapter body for pixel verification only.

This is dev-only fixture data used to prove the reader renderer is exact.
The shipped app reads public-domain WEB from data/bibles.sqlite instead.
"""
from __future__ import annotations

import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "reference/fixtures/reader-gen1.html"
OUT = ROOT / "src/fixture_chapter.html"


def reader_body(html: str) -> str:
    start = html.find('<div class="cat7xG_reader"')
    if start < 0:
        raise SystemExit("reader container not found")
    depth = 0
    end = -1
    for m in re.finditer(r"<div\b[^>]*>|</div>", html[start:]):
        token = m.group(0)
        if token.startswith("</"):
            depth -= 1
            if depth == 0:
                end = start + m.end()
                break
        else:
            depth += 1
    if end < 0:
        raise SystemExit("unbalanced reader container")
    h1_end = html.find("</h1>", start)
    return html[h1_end + len("</h1>"):end - len("</div>")].strip()


def main() -> None:
    body = reader_body(SRC.read_text(encoding="utf-8"))
    OUT.write_text(body, encoding="utf-8")
    print(f"wrote {OUT.relative_to(ROOT)} ({len(body):,} bytes)")


if __name__ == "__main__":
    main()
