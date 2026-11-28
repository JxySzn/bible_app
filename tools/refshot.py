#!/usr/bin/env python3
"""Deterministic reference screenshots, rendered by WebKitGTK.

The app ships on WebKitGTK (Dioxus desktop -> wry), so references are captured
with the *same* engine. That makes "pixel perfect" measurable instead of
aspirational.

Rendering happens in a Gtk.OffscreenWindow: no compositor involvement, so
Hyprland's tiling cannot resize the viewport, and no window flashes on screen.

Usage:
    tools/refshot.py <file-or-url> <out.png> [--width 1440] [--height 900]
                     [--theme light|dark] [--settle 500]

Theme is applied by toggling `dark` on <html> + data-mode, exactly like the app.
"""
from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path

# Must be set before Gtk/WebKit initialise: offscreen windows have no GL context.
os.environ.setdefault("WEBKIT_DISABLE_COMPOSITING_MODE", "1")
os.environ.setdefault("GDK_SCALE", "1")
os.environ.setdefault("GDK_DPI_SCALE", "1")

import gi  # noqa: E402

gi.require_version("Gtk", "3.0")
gi.require_version("WebKit2", "4.1")
from gi.repository import GLib, Gtk, WebKit2  # noqa: E402

FREEZE_CSS = """
*,*::before,*::after{animation:none!important;transition:none!important;
caret-color:transparent!important}
html{scrollbar-width:none}
::-webkit-scrollbar{width:0!important;height:0!important}
"""


class Shot:
    def __init__(self, args: argparse.Namespace) -> None:
        self.args = args
        self.out = Path(args.out).resolve()
        self.done = False

        win = Gtk.OffscreenWindow()
        win.set_default_size(args.width, args.height)

        view = WebKit2.WebView()
        view.set_size_request(args.width, args.height)
        settings = view.get_settings()
        settings.set_hardware_acceleration_policy(WebKit2.HardwareAccelerationPolicy.NEVER)
        settings.set_enable_webgl(False)
        settings.set_enable_page_cache(False)
        settings.set_enable_smooth_scrolling(False)
        view.set_zoom_level(1.0)

        manager = view.get_user_content_manager()
        manager.add_style_sheet(WebKit2.UserStyleSheet.new(
            FREEZE_CSS,
            WebKit2.UserContentInjectedFrames.ALL_FRAMES,
            WebKit2.UserStyleLevel.USER, None, None))

        win.add(view)
        win.show_all()

        self.win, self.view = win, view
        view.connect("load-changed", self.on_load_changed)
        view.connect("load-failed", self.on_load_failed)

        uri = args.target
        if not uri.startswith(("http://", "https://", "file://")):
            uri = Path(uri).resolve().as_uri()
        view.load_uri(uri)

    def on_load_failed(self, _view, _event, uri, error) -> None:
        print(f"load failed: {uri}: {error.message}", file=sys.stderr)
        Gtk.main_quit()

    def on_load_changed(self, view: WebKit2.WebView, event: int) -> None:
        if event != WebKit2.LoadEvent.FINISHED:
            return
        dark = "true" if self.args.theme == "dark" else "false"
        js = f"""
        (() => {{
          const root = document.documentElement;
          root.classList.toggle('dark', {dark});
          root.dataset.mode = {dark} ? 'dark' : 'light';
          return true;
        }})()
        """
        view.evaluate_javascript(js, -1, None, None, None, self.on_js_done, None)

    def on_js_done(self, view: WebKit2.WebView, result, *_rest) -> None:
        try:
            view.evaluate_javascript_finish(result)
        except Exception as exc:  # noqa: BLE001
            print(f"js error: {exc}", file=sys.stderr)
        self.deadline = self.args.settle + 8000
        GLib.timeout_add(100, self.poll_ready)

    def poll_ready(self) -> bool:
        js = """(() => {
          const fonts = document.fonts && document.fonts.status === 'loaded';
          const imgs = Array.from(document.images).every(i => i.complete);
          // The Dioxus app hydrates asynchronously; wait until its root has
          // children, otherwise the snapshot is a blank transparent frame.
          const root = document.getElementById('main');
          const mounted = !!root && root.children.length > 0;
          return !!(fonts && imgs && mounted);
        })()"""
        self.view.evaluate_javascript(js, -1, None, None, None, self.on_poll, None)
        return False

    def on_poll(self, view: WebKit2.WebView, result, *_rest) -> None:
        ready = False
        try:
            ready = bool(view.evaluate_javascript_finish(result).to_boolean())
        except Exception:  # noqa: BLE001
            ready = False
        self.deadline -= 100
        if ready or self.deadline <= 0:
            GLib.timeout_add(self.args.settle, self.snapshot)
        else:
            GLib.timeout_add(100, self.poll_ready)

    def snapshot(self) -> bool:
        self.view.get_snapshot(WebKit2.SnapshotRegion.VISIBLE,
                               WebKit2.SnapshotOptions.NONE, None,
                               self.on_snapshot, None)
        return False

    def on_snapshot(self, view: WebKit2.WebView, result, *_rest) -> None:
        try:
            surface = view.get_snapshot_finish(result)
        except Exception as exc:  # noqa: BLE001
            print(f"snapshot failed: {exc}", file=sys.stderr)
            Gtk.main_quit()
            return
        self.out.parent.mkdir(parents=True, exist_ok=True)
        surface.write_to_png(str(self.out))
        w, h = surface.get_width(), surface.get_height()
        self.done = (w, h) == (self.args.width, self.args.height)
        if not self.done:
            print(f"size mismatch: got {w}x{h}", file=sys.stderr)
        print(f"{self.out}  {w}x{h}")
        Gtk.main_quit()


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("target")
    ap.add_argument("out")
    ap.add_argument("--width", type=int, default=1440)
    ap.add_argument("--height", type=int, default=900)
    ap.add_argument("--theme", choices=["light", "dark"], default="light")
    ap.add_argument("--settle", type=int, default=500)
    args = ap.parse_args()

    shot = Shot(args)
    GLib.timeout_add_seconds(45, lambda: (Gtk.main_quit(), False)[1])
    Gtk.main()
    return 0 if shot.done else 1


if __name__ == "__main__":
    sys.exit(main())
