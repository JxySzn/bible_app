#!/usr/bin/env python3
"""Vendor the live bible.com stylesheets captured by tools/live_capture.py.

Copies every asset referenced by the captured CSS from
reference/fixtures/_live into assets/live, then writes the three app sheets:

    assets/css/site.css          <- home route stylesheet
    assets/css/reader-page.css   <- reader route stylesheet
    assets/css/reader-module.css <- reader CSS module

CSS url() references are rewritten to ``live/<file>``: the app serves the
built stylesheet from /assets/, so that resolves to /assets/live/<file> and
the Dioxus asset pipeline copies the referenced files into the bundle.

Usage:
    scripts/vendor_live_css.py SITE.css READER.css MODULE.css
    scripts/vendor_live_css.py --by-size   # pick the captured sheets by name
"""
from __future__ import annotations

import hashlib
import re
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LIVE = ROOT / "reference" / "fixtures" / "_live"
OUT = ROOT / "assets" / "live"
CSS_DIR = ROOT / "assets" / "css"

URL_RE = re.compile(r"url\(\s*(['\"]?)([^)'\"]+)\1\s*\)", re.I)

# The captured sheets, by role. Names are the sha1-derived file names written
# by live_capture.py; --by-size re-discovers them if the site is rebuilt.
SHEETS = {
    "site.css": "c4172da13698f204.css",
    "reader-page.css": "23ad14aa33707a30.css",
    "reader-module.css": "4aea66ebb0ff4c07.css",
}


def pick_by_size() -> dict[str, str]:
    css = sorted(LIVE.glob("*.css"), key=lambda p: p.stat().st_size, reverse=True)
    if len(css) < 2:
        raise SystemExit("not enough captured CSS files")
    # Largest = home sheet, second largest = reader sheet, 16K-ish = module.
    small = [p for p in css if p.stat().st_size < 32_000]
    return {
        "site.css": css[0].name,
        "reader-page.css": css[1].name,
        "reader-module.css": small[0].name if small else css[-1].name,
    }


def main(argv: list[str]) -> int:
    if "--by-size" in argv or len(argv) < 3:
        sheets = pick_by_size()
    else:
        sheets = {"site.css": argv[0], "reader-page.css": argv[1], "reader-module.css": argv[2]}

    OUT.mkdir(parents=True, exist_ok=True)
    copied = 0
    for name in sheets.values():
        src = LIVE / name
        if not src.exists():
            raise SystemExit(f"missing captured sheet: {src}")

    for role, name in sheets.items():
        css = (LIVE / name).read_text(encoding="utf-8")

        def repl(m: re.Match[str]) -> str:
            nonlocal copied
            raw = m.group(2).strip()
            if raw.startswith(("data:", "#")):
                return m.group(0)
            if raw.startswith("/assets/"):
                target = ROOT / "assets" / raw.removeprefix("/assets/")
                local = OUT / Path(raw).name
            else:
                target = LIVE / raw
                local = OUT / Path(raw).name
            if not target.exists():
                return m.group(0)
            if not local.exists():
                shutil.copyfile(target, local)
                copied += 1
            return f"url(live/{local.name})"

        css = URL_RE.sub(repl, css)
        (CSS_DIR / role).write_text(css, encoding="utf-8")
        print(f"{role} <- {name} ({len(css):,} bytes)")

    print(f"assets/live: {copied} new files copied")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
