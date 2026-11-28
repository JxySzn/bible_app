# Bible desktop (unofficial)

A Dioxus desktop app with a pixel-verified recreation of the bible.com shell,
landing screen and chapter reader. Content is bundled public-domain scripture,
so the app works offline and does not touch bible.com at runtime.

## Why it can be pixel-perfect

Dioxus desktop renders in a WebKitGTK webview (`wry`), the same engine used for
the reference captures. We vendor the site's own Tailwind v4 stylesheet,
tokens, fonts and icons, reproduce its DOM class-for-class in RSX, and diff
screenshots with a hard budget. Layout, spacing, colours and line breaking are
measured, not guessed.

The two Adobe Fonts families used by the site (`aktiv-grotesk`,
`ivypresto-headline`) and YouVersion's `Untitled Serif` are proprietary. They
are aliased to the vendored Inter and Source Serif 4, which are open and are
already fallbacks in the site's own font stacks. Glyph shapes therefore differ
slightly; everything else is exact.

## Layout

```
assets/                      vendored CSS, fonts, images (shared by refs and app)
crates/bible-core/           Translation / Chapter / Block / Verse
crates/bible-store/          SQLite access + pre-rendered chapter markup
data/bibles.sqlite           WEB (public domain), generated from ebible.org USFM
reference/fixtures/          localized, script-free snapshots of bible.com
reference/interactions/      live DOM of verse sheet, settings, picker, search
reference/shots/             canonical PNGs: 2 screens x 2 viewports x 2 themes
reference/EVIDENCE.md        provenance of every design decision
scripts/                     fixture, font, icon and database generators
tools/refshot.py             deterministic WebKitGTK screenshotter (offscreen)
tools/pixdiff.sh             pixel budget enforcement + heatmap
src/                         Dioxus app (shell, home, reader, icons)
```

## Reproducing the ground truth

```sh
just fixtures   # needs the two Wayback captures in /tmp/opencode/bible-recon
just shots      # regenerate reference/shots
```

`tools/refshot.py` renders in a `Gtk.OffscreenWindow` with compositing disabled,
so Hyprland cannot resize the viewport and no window flashes on screen.
Reference shots are byte-identical across consecutive runs.

## Building

```sh
dx serve --platform desktop
dx build --platform web      # used by the screenshot harness
```

Build-time hooks for the harness: `BIBLE_SCREEN=reader` and `BIBLE_DARK=1`.

## Data

`scripts/build_bible_db.py` downloads `eng-web_usfm.zip` from ebible.org,
parses USFM paragraph/poetry markers and writes `data/bibles.sqlite`. The
`chapters.html` column is pre-rendered in the site's `cat7xG_*` markup shape,
so the Rust renderer injects it verbatim.

The fixture translation used by the pixel harness is the captured NIV chapter;
it is dev-only and is not shipped as app content.

## Status

- [x] Localized offline fixtures and design tokens
- [x] Deterministic WebKitGTK reference screenshots (8 shots)
- [x] REA evidence ledger for the captured DOM
- [x] Dioxus shell, home and reader scaffolded
- [x] App screenshots diffed to ≤0.05 % against references
- [x] SQLite wired into the reader (desktop); the web bundle is harness-only
- [x] Interactions: verse sheet, reader settings, book picker, search (live DOM observed via CDP; Note/Compare/Share are placeholders)
- [x] Packaging: icon, `.desktop`, PKGBUILD (AUR publication still needs a tag + real checksum)
