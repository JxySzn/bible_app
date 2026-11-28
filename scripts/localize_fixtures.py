#!/usr/bin/env python3
"""Localize archived bible.com snapshots into deterministic offline fixtures.

Input : raw Wayback captures in /tmp/opencode/bible-recon
Output: assets/css, assets/fonts, assets/img  (shared by fixtures AND the app)
        reference/fixtures/{home,reader-gen1}.html

Everything the reference renderer loads lives in this repo, so a reference
screenshot and the Dioxus app consume byte-identical CSS, fonts and images.
"""
from __future__ import annotations

import hashlib
import html as htmlmod
import mimetypes
import re
import sys
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = Path("/tmp/opencode/bible-recon")
CACHE = ROOT / "reference" / "fixtures" / "_cache"
ASSETS = ROOT / "assets"
CSS_DIR = ASSETS / "css"
FONT_DIR = ASSETS / "fonts"
IMG_DIR = ASSETS / "img"
FIXTURES = ROOT / "reference" / "fixtures"

UA = ("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 "
      "(KHTML, like Gecko) Chrome/155.0 Safari/537.36")

WB = "https://web.archive.org/web/{ts}{mod}/{url}"
URL_RE = re.compile(
    r"(?:https?://web\.archive\.org)?/web/(\d{14})([a-z_]{0,4})?/(https?://[^\s\"'<>)\\]+)")
FONT_EXT = {".woff2", ".woff", ".ttf", ".otf"}
IMG_EXT = {".png", ".jpg", ".jpeg", ".webp", ".svg", ".gif", ".avif", ".ico"}
LOCAL_EXT = FONT_EXT | IMG_EXT | {".css", ".js", ".mjs"}


def sniff(data: bytes) -> str:
    head = data[:16]
    if head.startswith(b"\x89PNG"):
        return "image/png"
    if head.startswith(b"\xff\xd8\xff"):
        return "image/jpeg"
    if head.startswith(b"GIF8"):
        return "image/gif"
    if head.startswith(b"RIFF") and data[8:12] == b"WEBP":
        return "image/webp"
    if head.startswith(b"wOF2"):
        return "font/woff2"
    if head.startswith(b"\x00\x01\x00\x00"):
        return "font/ttf"
    if head.startswith(b"OTTO"):
        return "font/otf"
    if head.lstrip().startswith(b"<svg") or head.lstrip().startswith(b"<?xml"):
        return "image/svg+xml"
    return ""


def wants_local(url: str) -> bool:
    q = urllib.parse.urlparse(htmlmod.unescape(url))
    if q.path == "/_next/image":
        return True
    return Path(q.path).suffix.lower() in LOCAL_EXT


def fetch(url: str) -> tuple[bytes, str] | None:
    key = hashlib.sha1(url.encode()).hexdigest()[:16]
    cached = CACHE / key
    meta = CACHE / (key + ".ct")
    if cached.exists():
        data = cached.read_bytes()
        ctype = meta.read_text().strip() if meta.exists() else ""
        return data, ctype or sniff(data)
    req = urllib.request.Request(url, headers={"User-Agent": UA})
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            data = r.read()
            ctype = r.headers.get("content-type", "").split(";")[0].strip()
    except Exception as e:  # noqa: BLE001
        print(f"  !! {e} {url[:100]}", file=sys.stderr)
        return None
    if len(data) > 4_000_000:
        print(f"  !! too large ({len(data)}b) {url[:100]}", file=sys.stderr)
        return None
    CACHE.mkdir(parents=True, exist_ok=True)
    cached.write_bytes(data)
    meta.write_text(ctype)
    return data, ctype


def resolve(orig: str, ts: str, mod: str) -> tuple[bytes, str] | None:
    """Fetch an archived asset, unwrapping Next.js image optimizer URLs."""
    orig = htmlmod.unescape(orig)
    q = urllib.parse.urlparse(orig)
    if q.path == "/_next/image":
        inner = urllib.parse.parse_qs(q.query).get("url", [None])[0]
        if not inner:
            return None
        inner = urllib.parse.unquote(inner)
        if inner.startswith("/"):
            inner = "https://www.bible.com" + inner
        return fetch(WB.format(ts="2026id_", mod="", url=inner)) or fetch(inner)
    direct = fetch(orig)
    if direct:
        return direct
    return fetch(WB.format(ts=ts, mod=mod or "", url=orig))


def dest_for(url: str, ctype: str) -> tuple[Path, str]:
    path = urllib.parse.urlparse(htmlmod.unescape(url)).path
    name = Path(path).name or "asset"
    digest = hashlib.sha1(url.encode()).hexdigest()[:8]
    ext = Path(name).suffix.lower()
    if not ext:
        ext = mimetypes.guess_extension(ctype) or ".bin"
        if ext == ".jpe":
            ext = ".jpg"
    stem = re.sub(r"[^A-Za-z0-9._-]+", "-", Path(name).stem)[:60] or "asset"
    if ext in FONT_EXT:
        return FONT_DIR, f"{stem}.{digest}{ext}"
    if ext == ".css":
        return CSS_DIR, f"{stem}.{digest}.css"
    if ext in IMG_EXT:
        return IMG_DIR, f"{stem}.{digest}{ext}"
    if ext in {".js", ".mjs", ".json", ".map"}:
        return IMG_DIR, f"{stem}.{digest}{ext}"  # harvested but unused
    return IMG_DIR, f"{stem}.{digest}{ext}"


def harvest(text: str, prefix: str) -> str:
    def repl(m: re.Match[str]) -> str:
        ts, mod, url = m.group(1), m.group(2) or "", m.group(3)
        if not wants_local(url):
            return htmlmod.unescape(url)
        got = resolve(url, ts, mod)
        if got is None:
            return m.group(0)
        data, ctype = got
        dest_dir, fname = dest_for(url, ctype)
        dest_dir.mkdir(parents=True, exist_ok=True)
        target = dest_dir / fname
        if not target.exists():
            target.write_bytes(data)
        return f"{prefix}{dest_dir.name}/{fname}"

    return URL_RE.sub(repl, text)


ABS_ASSET_RE = re.compile(r"/assets/(?!css/|img/|fonts/|icons/)[A-Za-z0-9._/-]+")


def mirror_abs_assets(text: str) -> str:
    """Vendor bible.com-absolute asset paths (/assets/...) at the same URL.

    Tailwind compiles arbitrary values like bg-[url("/assets/...")] into an
    exact selector, so the class text must stay untouched. Instead we mirror
    the path under assets/ and serve the repo root over HTTP, which reproduces
    the original URL resolution.
    """

    def repl(m: re.Match[str]) -> str:
        path = m.group(0)
        target = ASSETS / path.removeprefix("/assets/")
        if target.exists():
            return path
        got = fetch(WB.format(ts="2026id_", mod="", url="https://www.bible.com" + path))
        if got is None:
            return path
        data, _ctype = got
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
        return path

    return ABS_ASSET_RE.sub(repl, text)


def strip_scripts(html: str) -> str:
    html = re.sub(r"<script\b[^>]*>.*?</script>", "", html, flags=re.S | re.I)
    html = re.sub(r"<script\b[^>]*/?>", "", html, flags=re.I)
    html = re.sub(r"<noscript\b[^>]*>.*?</noscript>", "", html, flags=re.S | re.I)
    html = re.sub(r"<!-- BEGIN WAYBACK TOOLBAR INSERT -->.*?<!-- END WAYBACK TOOLBAR INSERT -->",
                  "", html, flags=re.S | re.I)
    html = re.sub(r"<link\b[^>]*(archive\.org|typekit|googletagmanager|newrelic)[^>]*>", "", html, flags=re.I)
    html = re.sub(r"<div id=\"wm-ipp[^>]*>.*?</div>", "", html, flags=re.S | re.I)
    return html


def add_local_css(html: str, sheets: list[str]) -> str:
    links = "\n".join(f'<link rel="stylesheet" href="{p}">' for p in sheets)
    inject = "\n<!-- local vendored styles -->\n" + links + "\n"
    if "</head>" in html:
        return html.replace("</head>", inject + "</head>", 1)
    return inject + html


def build_css() -> None:
    CSS_DIR.mkdir(parents=True, exist_ok=True)
    home = (SRC / "app.css").read_text(encoding="utf-8", errors="replace")
    (CSS_DIR / "site.css").write_text(harvest(home, "../../assets/"), encoding="utf-8")
    r1 = (SRC / "reader1.css").read_text(encoding="utf-8", errors="replace")
    (CSS_DIR / "reader-page.css").write_text(harvest(r1, "../../assets/"), encoding="utf-8")
    r2 = (SRC / "reader2.css").read_text(encoding="utf-8", errors="replace")
    (CSS_DIR / "reader-module.css").write_text(harvest(r2, "../../assets/"), encoding="utf-8")


def build_fixture(name: str, src: Path, sheets: list[str]) -> None:
    html = src.read_text(encoding="utf-8", errors="replace")
    html = strip_scripts(html)
    html = harvest(html, "../../assets/")
    html = mirror_abs_assets(html)
    html = add_local_css(html, sheets)
    FIXTURES.mkdir(parents=True, exist_ok=True)
    (FIXTURES / name).write_text(html, encoding="utf-8")
    print(f"  {name}: {len(html):,} bytes")


def main() -> None:
    print("css:")
    build_css()
    print("fixtures:")
    build_fixture("home.html", SRC / "wb.html",
                  ["../../assets/css/site.css", "../../assets/css/fonts-local.css"])
    build_fixture("reader-gen1.html", SRC / "reader.html",
                  ["../../assets/css/site.css", "../../assets/css/reader-page.css",
                   "../../assets/css/reader-module.css", "../../assets/css/fonts-local.css"])
    print("fonts:", len(list(FONT_DIR.glob('*'))) if FONT_DIR.exists() else 0)
    print("images:", len(list(IMG_DIR.glob('*'))) if IMG_DIR.exists() else 0)


if __name__ == "__main__":
    main()
