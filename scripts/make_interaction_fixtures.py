#!/usr/bin/env python3
"""Compose pixel fixtures for the picker and search overlays.

The captured interaction HTML contains headless-ui transient attributes;
`data-closed` maps to `opacity: 0` in the vendored stylesheet, so those must
be stripped or the composed overlay renders invisible. The picker capture also
has a GEN.INTRO1 cell that our app does not have (no intro content), which
would shift every chapter cell.
"""
from __future__ import annotations

import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REF = ROOT / "reference"
BASE = (REF / "fixtures/reader-gen1.html").read_text(encoding="utf-8")

TRANSIENT = ("data-headlessui-state", "data-open", "data-closed", "data-enter", "data-transition")


def sanitize(html: str) -> str:
    for attr in TRANSIENT:
        html = re.sub(rf'\s{attr}="[^"]*"', "", html)
    html = re.sub(r'\sid="headlessui-[^"]*"', "", html)
    html = re.sub(r'\saria-labelledby="headlessui-[^"]*"', "", html)
    html = re.sub(r'\saria-controls="[^"]*"', "", html)
    html = re.sub(r'\sstyle=""', "", html)
    return html


def picker() -> str:
    html = sanitize((REF / "interactions/book-picker.html").read_text(encoding="utf-8"))
    html = re.sub(r'<a[^>]*href="/bible/111/GEN\.INTRO1\.NIV"[^>]*>Intro</a>', "", html)
    assert "INTRO1" not in html, "intro cell not stripped"
    assert "data-closed" not in html, "transient attributes not stripped"
    return BASE.replace("</body>", html + "\n</body>")


def search() -> str:
    captured = sanitize((REF / "interactions/search-suggestions.html").read_text(encoding="utf-8")).strip()
    assert captured.startswith("<form>") and captured.endswith("</form>")
    inner = captured[len("<form>"):-len("</form>")]

    # Replace the idle field inside <search> with the captured open panel.
    search_tag = '<search class="relative min-h-10 w-[320px] max-w-[320px] overflow-visible min-w-0 flex-1">'
    start = BASE.find(search_tag)
    assert start >= 0, "search element not found"
    form_start = BASE.find("<form>", start)
    form_end = BASE.find("</form>", form_start)
    assert form_start >= 0 and form_end > form_start, "search form not found"
    return BASE[:form_start] + "<form>" + inner + "</form>" + BASE[form_end + len("</form>"):]


def results() -> str:
    base = (REF / "fixtures/home.html").read_text(encoding="utf-8")
    captured = (REF / "interactions/search-results.html").read_text(encoding="utf-8").strip()
    start = base.find("<main")
    end = base.find("</main>", start) + len("</main>")
    assert start >= 0 and end > start, "home main not found"
    return base[:start] + captured + base[end:]


def main() -> None:
    out = REF / "fixtures"
    for name, build in (
        ("book-picker.html", picker),
        ("search-suggestions.html", search),
        ("search-results.html", results),
    ):
        content = build()
        (out / name).write_text(content, encoding="utf-8")
        print(f"  {name}: {len(content):,} bytes")


if __name__ == "__main__":
    main()
