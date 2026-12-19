#!/usr/bin/env python3
"""Capture a live bible.com page as a deterministic, hermetic local fixture.

The app ships on WebKitGTK (Dioxus desktop -> wry), so the live page is
captured with the *same* engine. That keeps "pixel perfect" measurable.

What it does, in one WebKitGTK session (ephemeral profile, no cookies):
  1. loads the live URL at a fixed viewport,
  2. waits for fonts + images,
  3. applies the requested theme exactly like the app (``dark`` class +
     ``data-mode``),
  4. serializes the hydrated DOM,
  5. fetches every stylesheet / font / image the page references through the
     page itself (so Fastly bot protection sees the same browser),
  6. rewrites all URLs to local copies and writes a scripts-free fixture.

Output:
    reference/fixtures/<name>.html
    reference/fixtures/_live/<sha1[:16]>.<ext>
    reference/fixtures/_live/manifest.json   (url -> file, for cheap re-runs)

The fixture is served from the repo root (see scripts/refshots.sh), so the
shared ``assets/css/fonts-local.css`` is linked the same way as before.
Absolute site assets referenced from Tailwind arbitrary-value classes are
mirrored under ``assets/`` at their original path, because rewriting the
class text would break the compiled selector (same rule as the old
localize_fixtures.py).

Usage:
    tools/live_capture.py https://www.bible.com home
    tools/live_capture.py https://www.bible.com/bible/111/GEN.1.NIV reader-gen1
"""
from __future__ import annotations

import argparse
import base64
import hashlib
import html as htmlmod
import json
import mimetypes
import os
import re
import sys
import time
import urllib.parse
from pathlib import Path

# Must be set before Gtk/WebKit initialise: offscreen windows have no GL context.
os.environ.setdefault("WEBKIT_DISABLE_COMPOSITING_MODE", "1")
os.environ.setdefault("GDK_SCALE", "1")
os.environ.setdefault("GDK_DPI_SCALE", "1")

import gi  # noqa: E402

gi.require_version("Gtk", "3.0")
gi.require_version("WebKit2", "4.1")
from gi.repository import GLib, Gtk, WebKit2  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
FIXTURES = ROOT / "reference" / "fixtures"
LIVE_DIR = FIXTURES / "_live"
MANIFEST = LIVE_DIR / "manifest.json"
ASSETS = ROOT / "assets"

CSS_URL_RE = re.compile(r"url\(\s*(['\"]?)([^)'\"]+)\1\s*\)", re.I)
# url(&quot;/assets/...&quot;) inside Tailwind arbitrary-value class text.
ABS_CLASS_URL_RE = re.compile(r"url\((?:&quot;|&#34;|\"|')?(/assets/[^)&\"']+)")
INLINE_STYLE_URL_RE = re.compile(
    r"""(?P<pre>\bstyle\s*=\s*["'][^"']*?url\(\s*(?:&quot;|&#34;|["'])?)"""
    r"""(?P<url>[^)&"']+)""",
    re.I,
)
ATTR_URL_RE = re.compile(
    r"""(?P<attr>\b(?:src|poster)\s*=\s*["'])(?P<url>[^"']+?)(?P<close>["'])""",
    re.I,
)
SRCSET_RE = re.compile(r"""(?P<attr>\b(?:srcset)\s*=\s*["'])(?P<val>[^"']+)(?P<close>["'])""", re.I)
IMG_EXT = {".png", ".jpg", ".jpeg", ".webp", ".svg", ".gif", ".avif", ".ico"}
FONT_EXT = {".woff2", ".woff", ".ttf", ".otf"}


def sniff_ext(data: bytes, mime: str, url: str) -> str:
    path_ext = Path(urllib.parse.urlparse(url).path).suffix.lower()
    if path_ext in IMG_EXT | FONT_EXT:
        return path_ext
    if mime:
        ext = mimetypes.guess_extension(mime) or ""
        if ext == ".jpe":
            ext = ".jpg"
        if ext:
            return ext
    if data.startswith(b"\x89PNG"):
        return ".png"
    if data.startswith(b"wOF2"):
        return ".woff2"
    return path_ext or ".bin"


LIVE_DIR_NAME = "_live"


class LiveCapture:
    def __init__(self, args: argparse.Namespace) -> None:
        self.args = args
        self.loaded = False
        self.failed = None
        self.manifest: dict[str, str] = {}
        if MANIFEST.exists():
            try:
                self.manifest = json.loads(MANIFEST.read_text())
            except Exception:  # noqa: BLE001
                self.manifest = {}

        self.win = Gtk.OffscreenWindow()
        self.win.set_default_size(args.width, args.height)
        ctx = WebKit2.WebContext.new_ephemeral()
        self.view = WebKit2.WebView.new_with_context(ctx)
        self.view.set_size_request(args.width, args.height)
        settings = self.view.get_settings()
        settings.set_hardware_acceleration_policy(WebKit2.HardwareAccelerationPolicy.NEVER)
        settings.set_enable_webgl(False)
        settings.set_enable_page_cache(False)
        settings.set_enable_smooth_scrolling(False)
        self.view.set_zoom_level(1.0)
        self.win.add(self.view)
        self.win.show_all()
        self.view.connect("load-changed", self.on_load_changed)
        self.view.connect("load-failed", self.on_load_failed)

    # -- event loop helpers -------------------------------------------------
    def pump(self, seconds: float) -> None:
        end = time.time() + seconds
        ctx = GLib.MainContext.default()
        while time.time() < end:
            while ctx.pending():
                ctx.iteration(False)
            time.sleep(0.01)

    def js(self, script: str, timeout: float = 90.0) -> str:
        out: dict[str, object] = {}

        def cb(view: WebKit2.WebView, result, _user) -> None:
            try:
                value = view.evaluate_javascript_finish(result)
                out["v"] = "" if value is None or value.is_null() else value.to_string()
            except Exception as exc:  # noqa: BLE001
                out["e"] = str(exc)
            out["done"] = True

        self.view.evaluate_javascript(script, -1, None, None, None, cb, None)
        deadline = time.time() + timeout
        ctx = GLib.MainContext.default()
        while not out.get("done") and time.time() < deadline:
            while ctx.pending():
                ctx.iteration(False)
            time.sleep(0.01)
        if not out.get("done"):
            raise TimeoutError(f"js timed out: {script[:120]}")
        if "e" in out:
            raise RuntimeError(f"js error: {out['e']} in {script[:120]}")
        return str(out.get("v") or "")

    # -- page lifecycle -----------------------------------------------------
    def on_load_failed(self, _view, _event, uri, error) -> None:
        self.failed = f"{uri}: {error.message}"
        self.loaded = True

    def on_load_changed(self, _view, event) -> None:
        if event == WebKit2.LoadEvent.FINISHED:
            self.loaded = True

    def load(self) -> None:
        self.view.load_uri(self.args.url)
        deadline = time.time() + self.args.timeout
        while not self.loaded and time.time() < deadline:
            self.pump(0.05)
        if self.failed:
            raise RuntimeError(self.failed)
        if not self.loaded:
            raise TimeoutError(f"load timed out: {self.args.url}")

        self.pump(self.args.settle / 1000)

        dark = "true" if self.args.theme == "dark" else "false"
        self.js(
            f"""(() => {{
              const root = document.documentElement;
              root.classList.toggle('dark', {dark});
              root.dataset.mode = {dark} ? 'dark' : 'light';
              window.scrollTo(0, 0);
              return true;
            }})()"""
        )

        deadline = time.time() + 15
        while time.time() < deadline:
            ready = self.js(
                """(() => {
                  const fonts = !document.fonts || document.fonts.status === 'loaded';
                  const imgs = Array.from(document.images).every(i => i.complete);
                  return !!(fonts && imgs);
                })()"""
            )
            if ready == "true":
                break
            self.pump(0.2)

        self.js(
            """(() => {
              const hit = Array.from(document.querySelectorAll('body *')).find(
                el => el.childElementCount <= 3 && /YouVersion uses cookies/i.test(el.textContent || ''));
              if (!hit) return 'none';
              let box = hit;
              for (let i = 0; i < 8 && box.parentElement; i++) {
                const s = getComputedStyle(box);
                if (s.position === 'fixed' || s.position === 'sticky') break;
                box = box.parentElement;
              }
              box.remove();
              return 'removed';
            })()"""
        )

        if self.args.js:
            for extra in self.args.js:
                self.js(extra)
                self.pump(0.5)

    # -- asset fetching through the page ------------------------------------
    def install_fetcher(self) -> None:
        self.js(
            """(() => {
              window.__cap = null;
              window.__capErr = null;
              window.__capFetch = (u, mode) => {
                window.__cap = null;
                window.__capErr = null;
                (async () => {
                  try {
                    const ctrl = new AbortController();
                    const timer = setTimeout(() => ctrl.abort(), 60000);
                    const r = await fetch(u, {credentials: 'include', signal: ctrl.signal});
                    clearTimeout(timer);
                    if (!r.ok) throw new Error(r.status + ' ' + u);
                    if (mode === 'text') {
                      window.__cap = await r.text();
                    } else {
                      const b = await r.blob();
                      const fr = new FileReader();
                      fr.onload = () => { window.__cap = fr.result; };
                      fr.readAsDataURL(b);
                    }
                  } catch (e) {
                    window.__capErr = String((e && e.message) || e);
                  }
                })();
                return true;
              };
              window.__capStatus = () => window.__capErr
                ? 'err:' + window.__capErr
                : (window.__cap ? 'done' : 'pending');
              return true;
            })()"""
        )

    def fetch_url(self, url: str, mode: str) -> str | None:
        self.js(f"window.__capFetch({json.dumps(url)}, {json.dumps(mode)})")
        deadline = time.time() + 75
        while time.time() < deadline:
            status = self.js("window.__capStatus()")
            if status == "done":
                return self.js("window.__cap")
            if status.startswith("err:"):
                print(f"  !! {status[4:]}", file=sys.stderr)
                return None
            self.pump(0.05)
        print(f"  !! timeout fetching {url}", file=sys.stderr)
        return None

    def localize_asset(self, url: str) -> str | None:
        """Fetch one asset, save it under _live/, return the local file name."""
        url = htmlmod.unescape(url.strip())
        if not url or url.startswith(("data:", "blob:", "#", "javascript:")):
            return None
        url = urllib.parse.urljoin(self.args.url, url)
        if url in self.manifest:
            self.cache[url] = self.manifest[url]
            return self.manifest[url]
        got = self.fetch_url(url, "dataurl")
        if not got or not got.startswith("data:"):
            return None
        header, _, b64 = got.partition(",")
        mime = header[5:].split(";")[0]
        try:
            data = base64.b64decode(b64)
        except Exception:  # noqa: BLE001
            return None
        ext = sniff_ext(data, mime, url)
        digest = hashlib.sha1(url.encode()).hexdigest()[:16]
        name = f"{digest}{ext}"
        out = LIVE_DIR / name
        out.parent.mkdir(parents=True, exist_ok=True)
        if not out.exists():
            out.write_bytes(data)
        self.manifest[url] = name
        self.cache[url] = name
        return name

    def mirror_abs(self, path: str) -> None:
        """Vendor bible.com-absolute asset paths at the same URL under assets/."""
        if not path.startswith("/assets/"):
            return
        target = ASSETS / path.removeprefix("/assets/")
        if target.exists():
            return
        got = self.fetch_url("https://www.bible.com" + path, "dataurl")
        if not got or not got.startswith("data:"):
            return
        header, _, b64 = got.partition(",")
        mime = header[5:].split(";")[0]
        try:
            data = base64.b64decode(b64)
        except Exception:  # noqa: BLE001
            return
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
        print(f"  mirrored {path} ({mime})")

    # -- capture ------------------------------------------------------------
    def capture(self) -> None:
        self.cache: dict[str, str] = {}
        self.load()
        self.install_fetcher()

        payload = json.loads(
            self.js(
                """JSON.stringify({
                  html: document.documentElement.outerHTML,
                  sheets: Array.from(document.querySelectorAll('link[rel="stylesheet"]')).map(l => l.href),
                  images: Array.from(document.querySelectorAll('img[src], video[poster], link[rel="icon"][href]')).map(el => el.src || el.poster || el.href),
                  srcsets: Array.from(document.querySelectorAll('img[srcset], source[srcset]')).map(el => el.srcset)
                })"""
            )
        )
        html = payload["html"]
        sheets: list[str] = payload["sheets"]
        images: list[str] = payload["images"]
        srcsets: list[str] = payload["srcsets"]

        # Stylesheets: fetch text, localize url(...) in declarations only.
        local_sheets: list[str] = []
        for sheet in sheets:
            if "typekit" in sheet:
                continue  # proprietary families are substituted locally
            css = self.fetch_url(sheet, "text")
            if css is None:
                continue

            def css_repl(m: re.Match[str]) -> str:
                raw = m.group(2).strip()
                if raw.startswith("#"):
                    return m.group(0)
                name = self.localize_asset(urllib.parse.urljoin(sheet, raw))
                return f"url({name})" if name else m.group(0)

            out = []
            depth = 0
            for chunk in re.split(r"([{}])", css):
                if chunk == "{":
                    depth += 1
                elif chunk == "}":
                    depth = max(0, depth - 1)
                elif depth > 0:
                    chunk = CSS_URL_RE.sub(css_repl, chunk)
                out.append(chunk)
            css = "".join(out)

            digest = hashlib.sha1(sheet.encode()).hexdigest()[:16]
            name = f"{digest}.css"
            LIVE_DIR.mkdir(parents=True, exist_ok=True)
            (LIVE_DIR / name).write_text(css, encoding="utf-8")
            self.cache[sheet] = name
            local_sheets.append(name)

        # Mirror absolute paths used inside class arbitrary values.
        for path in sorted(set(ABS_CLASS_URL_RE.findall(html))):
            self.mirror_abs(path)

        # Inline style url(...) declarations (safe: not selectors).
        def inline_repl(m: re.Match[str]) -> str:
            raw = m.group("url").strip()
            if raw.startswith("#"):
                return m.group(0)
            name = self.localize_asset(urllib.parse.urljoin(self.args.url, raw))
            if not name:
                return m.group(0)
            return f"{m.group('pre')}{name}"

        html = INLINE_STYLE_URL_RE.sub(inline_repl, html)

        # Fetch element assets: src/poster and the smallest srcset candidate.
        for url in images:
            self.localize_asset(url)
        srcset_first: dict[str, str | None] = {}
        for srcset in srcsets:
            first = srcset.split(",")[0].strip().split()
            if not first:
                continue
            key = htmlmod.unescape(first[0])
            if key not in srcset_first:
                srcset_first[key] = self.localize_asset(first[0])

        def attr_repl(m: re.Match[str]) -> str:
            attr, url, close = m.group("attr"), htmlmod.unescape(m.group("url")), m.group("close")
            if url.startswith(("data:", "#", "mailto:", "javascript:")):
                return m.group(0)
            abs_url = urllib.parse.urljoin(self.args.url, url)
            name = self.cache.get(abs_url)
            if name is None:
                return m.group(0)
            return f"{attr}{LIVE_DIR_NAME}/{name}{close}"

        html = ATTR_URL_RE.sub(attr_repl, html)

        def srcset_repl(m: re.Match[str]) -> str:
            attr, value, close = m.group("attr"), m.group("val"), m.group("close")
            parts = []
            for item in value.split(","):
                item = item.strip()
                if not item:
                    continue
                bits = item.split()
                key = htmlmod.unescape(bits[0])
                name = srcset_first.get(key)
                if name is None:
                    name = self.cache.get(urllib.parse.urljoin(self.args.url, key))
                if name and len(bits) > 1:
                    parts.append(f"{LIVE_DIR_NAME}/{name} {' '.join(bits[1:])}")
                elif name:
                    parts.append(f"{LIVE_DIR_NAME}/{name}")
            return f"{attr}{', '.join(parts) or value}{close}"

        html = SRCSET_RE.sub(srcset_repl, html)

        # Strip everything that makes the page non-deterministic.
        html = re.sub(r"<script\b[^>]*>.*?</script>", "", html, flags=re.S | re.I)
        html = re.sub(r"<script\b[^>]*/?>", "", html, flags=re.I)
        html = re.sub(r"<noscript\b[^>]*>.*?</noscript>", "", html, flags=re.S | re.I)
        html = re.sub(r"<link\b[^>]*(typekit|archive\.org|googletagmanager|newrelic)[^>]*>", "", html, flags=re.I)
        html = re.sub(r"<link\b[^>]*rel=\"(?:preload|prefetch|modulepreload|dns-prefetch|preconnect)\"[^>]*>", "", html, flags=re.I)

        links = "\n".join(
            [f'<link rel="stylesheet" href="{LIVE_DIR_NAME}/{s}">' for s in local_sheets]
            + ['<link rel="stylesheet" href="../../assets/css/fonts-local.css">']
        )
        inject = f"\n<!-- local vendored styles -->\n{links}\n"
        if "</head>" in html:
            html = html.replace("</head>", inject + "</head>", 1)
        else:
            html = inject + html

        out = FIXTURES / f"{self.args.name}.html"
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(html, encoding="utf-8")
        MANIFEST.write_text(json.dumps(self.manifest, indent=1, sort_keys=True), encoding="utf-8")
        print(f"{out}: {len(html):,} bytes, {len(self.cache)} assets, {len(local_sheets)} sheets")


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("url")
    ap.add_argument("name")
    ap.add_argument("--width", type=int, default=1440)
    ap.add_argument("--height", type=int, default=900)
    ap.add_argument("--theme", choices=["light", "dark"], default="light")
    ap.add_argument("--settle", type=int, default=2500)
    ap.add_argument("--timeout", type=int, default=60)
    ap.add_argument("--js", action="append", default=[],
                    help="extra JS to run before capture (repeatable), e.g. a click")
    args = ap.parse_args()

    cap = LiveCapture(args)
    try:
        cap.capture()
    except Exception as exc:  # noqa: BLE001
        print(f"capture failed: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
