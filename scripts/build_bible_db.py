#!/usr/bin/env python3
"""Build data/bibles.sqlite from a public-domain USFM bundle.

Source: ebible.org `eng-web_usfm.zip` (World English Bible, public domain).
The generated `html` column is the reader's inner markup, emitted in the same
shape as bible.com's own `cat7xG_*` classes, so the renderer can inject it
verbatim instead of rebuilding it at runtime.
"""
from __future__ import annotations

import html
import json
import re
import sqlite3
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "data" / "bibles.sqlite"
SRC_ZIP = Path("/tmp/opencode/eng-web_usfm.zip")
URL = "https://ebible.org/Scriptures/eng-web_usfm.zip"

TRANSLATION = ("web", "WEB", "World English Bible", "eng", "ebible.org", "Public domain")

BOOK_NAMES: dict[str, str] = {}


def ensure_zip() -> None:
    if SRC_ZIP.exists() and SRC_ZIP.stat().st_size > 100_000:
        return
    print("downloading", URL)
    urllib.request.urlretrieve(URL, SRC_ZIP)


def strip_usfm(text: str) -> str:
    """Drop USFM inline markup, keeping only the words a reader should see."""
    # Footnotes / cross references are a single span: discard it entirely.
    text = re.sub(r"\\[fx]\s+.*?\\[fx]\*", "", text, flags=re.S)

    # Word markers, including the \+w variant nested inside \wj spans: keep
    # the visible word, drop attributes like |strong="H8064".
    def keep_word(m: re.Match[str]) -> str:
        return m.group(1).split("|", 1)[0]

    text = re.sub(r"\\\+?w\s+([^\\]*?)\\\+?w\*", keep_word, text)
    # Anything left is a standalone marker (\wj, \wj*, \p, \add*, …).
    return re.sub(r"\\\+?[a-zA-Z0-9]+\*?", "", text)


def esc(text: str) -> str:
    return html.escape(text.strip(), quote=False)


def parse_book(raw: str) -> tuple[str, dict[int, list[dict]]]:
    """Return (usfm book id, {chapter: [block, ...]})."""
    lines = raw.splitlines()
    book_id = ""
    chapters: dict[int, list[dict]] = {}
    chapter = 0
    block: dict | None = None

    def flush() -> None:
        nonlocal block
        if block and block.get("verses"):
            chapters.setdefault(chapter, []).append(block)
        block = None

    for line in lines:
        line = line.strip()
        if not line:
            continue
        m = re.match(r"\\id\s+(\w+)", line)
        if m:
            book_id = m.group(1).upper()
            continue
        m = re.match(r"\\c\s+(\d+)", line)
        if m:
            flush()
            chapter = int(m.group(1))
            chapters.setdefault(chapter, [])
            continue
        if chapter == 0:
            continue
        m = re.match(r"\\(s|s1|s2|ms|mr|d|r|sp)\s+(.*)", line)
        if m:
            flush()
            chapters[chapter].append({
                "marker": "s1",
                "heading": esc(strip_usfm(m.group(2))),
                "verses": [],
            })
            continue
        m = re.match(r"\\([a-zA-Z0-9]+)\b(?:\s+(.*))?", line)
        if not m:
            if block:
                block["verses"][-1]["text"] += " " + esc(strip_usfm(line))
            continue
        marker, rest = m.group(1), m.group(2) or ""

        if marker == "v":
            vm = re.match(r"(\d+)[a-z]?\s*(.*)", rest)
            if not vm:
                continue
            number = int(vm.group(1))
            text = esc(strip_usfm(vm.group(2)))
            if block is None:
                block = {"marker": "p", "verses": [], "heading": None}
            block["verses"].append({
                "usfm": f"{book_id}.{chapter}.{number}",
                "label": number,
                "text": text,
            })
            continue

        if marker in {"p", "pi", "m", "nb", "q1", "q2", "q3", "q4", "li1", "li2", "b"}:
            flush()
            norm = "li1" if marker.startswith(("q", "li")) else "p"
            block = {"marker": norm, "verses": [], "heading": None}
            continue

        # Footnotes, cross references, formatting markers: strip inline.
        if block and block["verses"] and rest:
            clean = strip_usfm(rest)
            if clean:
                block["verses"][-1]["text"] += " " + esc(clean)

    flush()
    return book_id, chapters


def render(chapter: int, blocks: list[dict], book_id: str) -> str:
    out = [f'<div class="cat7xG_vidweb" data-vid="web" data-iso6393="eng">',
           '<div class="cat7xG_book">',
           f'<div class="cat7xG_chapter" data-usfm="{book_id}.{chapter}">',
           f'<div class="cat7xG_label">{chapter}</div>']
    for b in blocks:
        if b["heading"]:
            out.append(f'<div class="cat7xG_s1"><span class="cat7xG_heading">{b["heading"]}</span></div>')
            continue
        marker = b["marker"]
        out.append(f'<div class="cat7xG_{marker}">')
        for v in b["verses"]:
            out.append(f'<span class="cat7xG_verse" data-usfm="{v["usfm"]}">')
            if v["label"] is not None:
                out.append(f'<span class="cat7xG_label">{v["label"]}</span>')
            out.append(f'<span class="cat7xG_content">{v["text"]}</span></span>')
        out.append("</div>")
    out.append("</div></div></div>")
    return "".join(out)


def main() -> None:
    ensure_zip()
    OUT.parent.mkdir(parents=True, exist_ok=True)
    con = sqlite3.connect(OUT)
    con.executescript("""
        DROP TABLE IF EXISTS verses;
        DROP TABLE IF EXISTS chapters;
        DROP TABLE IF EXISTS books;
        DROP TABLE IF EXISTS translations;
        CREATE TABLE translations(
            id TEXT PRIMARY KEY, abbreviation TEXT, name TEXT,
            language TEXT, source TEXT, license TEXT);
        CREATE TABLE books(
            translation TEXT, usfm TEXT, number INTEGER, name TEXT,
            PRIMARY KEY(translation, usfm));
        CREATE TABLE chapters(
            translation TEXT, book TEXT, number INTEGER, html TEXT,
            PRIMARY KEY(translation, book, number));
        CREATE TABLE verses(
            translation TEXT, usfm TEXT, text TEXT,
            PRIMARY KEY(translation, usfm));
    """)
    con.execute("INSERT INTO translations VALUES (?,?,?,?,?,?)", TRANSLATION)

    nch = nv = 0
    with zipfile.ZipFile(SRC_ZIP) as z:
        names = sorted(n for n in z.namelist() if n.lower().endswith(".usfm"))
        for name in names:
            book_id, chapters = parse_book(z.read(name).decode("utf-8", errors="replace"))
            if not book_id or not chapters:
                continue
            title = next((re.match(r"\\toc1\s+(.*)", l).group(1).strip()
                          for l in z.read(name).decode("utf-8", errors="replace").splitlines()
                          if re.match(r"\\toc1\s+(.*)", l)), book_id)
            con.execute("INSERT OR IGNORE INTO books VALUES (?,?,?,?)",
                        ("web", book_id, 0, title))
            for num, blocks in chapters.items():
                con.execute("INSERT INTO chapters VALUES (?,?,?,?)",
                            ("web", book_id, num, render(num, blocks, book_id)))
                nch += 1
                for b in blocks:
                    for v in b["verses"]:
                        con.execute("INSERT OR REPLACE INTO verses VALUES (?,?,?)",
                                    ("web", v["usfm"], v["text"]))
                        nv += 1
    con.commit()
    con.execute("VACUUM")
    con.close()
    print(f"{OUT.relative_to(ROOT)}: {len(names)} books, {nch} chapters, {nv} verses, "
          f"{OUT.stat().st_size / 1024 / 1024:.1f} MiB")


if __name__ == "__main__":
    main()
