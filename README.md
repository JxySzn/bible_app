# Bible desktop (unofficial)

A Dioxus desktop app with a pixel-verified recreation of the bible.com shell,
landing screen and chapter reader. By default it reads bundled public-domain
scripture and works fully offline; an opt-in YouVersion Platform (Bible.com)
API source adds licensed online versions when you supply your own App Key
(see "YouVersion Platform API" below).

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
crates/bible-api/            YouVersion Platform REST client (optional, Cache-Control TTL cache)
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

### Updating the locally installed app

This PC runs a user-local install (binary + `assets/` in
`~/.local/share/bible-app/`, launcher symlink `~/.local/bin/bible-app`, user
`.desktop` entry and icon) — not the AUR package in `packaging/PKGBUILD`.
After any shipped-app change, refresh it with:

```sh
cargo test --workspace
./scripts/install-local.sh    # or: just update-local
```

The script runs `dx build --platform desktop --release`, backs up the
previous binary/assets to `~/.local/share/bible-app/.backup-<timestamp>/`,
atomically swaps in the new build, and refreshes the symlink, desktop
entry, and icon. WebKit app data (`storage/`, `mediakeys/`) next to the
binary is never touched. `AGENTS.md` records this as a standing rule for
agents working in the repo.

Runtime hooks (web harness only): `?screen=reader&fixture=1`, `?picker=1`,
`?search=love`, `?results=love`, `?dark=1`. These drive the book picker, the
search suggestion panel and the full search-results screen for screenshots.
`scripts/capture_app.sh` diffs all 20 screenshots (4 screens x 2 viewports x 2
themes). Reference overlays are composed by `scripts/make_interaction_fixtures.py`.

## Data

`scripts/build_bible_db.py` downloads `eng-web_usfm.zip` from ebible.org,
parses USFM paragraph/poetry markers and writes `data/bibles.sqlite`. The
`chapters.html` column is pre-rendered in the site's `cat7xG_*` markup shape,
so the Rust renderer injects it verbatim.

### YouVersion Platform API (optional, online)

A second, opt-in source is the official YouVersion Platform REST API
(`crates/bible-api`, `https://api.youversion.com/v1` — the Bible.com API).
The bundled offline WEB remains the default everywhere; API mode only
activates when a version is picked in the reader's Version panel.

Setup (bring your own key — a key is never bundled or committed):

1. Register an app at platform.youversion.com and copy its App Key. Accept
   the publisher license for each version you want to read; only licensed
   versions are listed and readable, everything else returns `403`.
2. Provide the key either as an environment variable
   (`YVP_APP_KEY=… dx serve --platform desktop`) or in the file
   `~/.config/bible-app/youversion-app-key` (first line; `0600` recommended)
   for packaged installs launched without a shell environment.
3. In the reader, open Version (top bar) and pick a version. Chapters load
   from `GET /v1/bibles/{id}/passages/{BOOK.CHAPTER}?format=html` with the
   publisher attribution shown under the text; search results resolve
   references through the passages endpoint.

Licensing constraints baked into `bible-api`: responses are cached
**in-memory only, per-user**, for exactly the `Cache-Control` max-age the
server sends (`no-store`/`no-cache`/errors are never cached) — per the
upstream rule that "caching is not a license to keep a copy". Nothing
licensed is written to disk or bundled. Known limitations of this first
cut: API HTML renders in the documented `[data-yv-sdk]` container with
YouVersion's `bible.css`/Untitled Serif (verse-tap, highlights and reader
settings transforms apply to the offline markup only), and search-box
suggestions still come from the local WEB index. The pixel harness never
uses the API (`BIBLE_FIXTURE` / fixture frames short-circuit locally).

The fixture translation used by the pixel harness is the captured NIV chapter;
it is dev-only and is not shipped as app content.

## Status

- [x] Localized offline fixtures and design tokens
- [x] Deterministic WebKitGTK reference screenshots (8 shots)
- [x] REA evidence ledger for the captured DOM
- [x] Dioxus shell, home and reader scaffolded
- [x] App screenshots diffed to ≤0.05 % against references
- [x] SQLite wired into the reader (desktop); the web bundle is harness-only
- [x] Interactions: verse sheet, reader settings, canonical book picker, search suggestions and full results page (live DOM observed via CDP; Compare/Share are placeholders)
- [x] All `href="#"` controls are prevented from navigating; Escape and click-outside dismiss overlays
- [x] Packaging: icon, `.desktop`, PKGBUILD (AUR publication still needs a tag + real checksum)
- [x] Optional YouVersion Platform (Bible.com) API source: licensed-version discovery, chapter HTML + attribution, reference search; offline WEB stays the default and fixture frames stay hermetic (live reading needs your own App Key — see "YouVersion Platform API" above)
- [x] YouVersion account sign-in (OAuth2+PKCE, loopback callback) with highlights + notes sync; bookmarks/plans/reading-progress stay local-only because the Platform API does not support them (needs a registered Platform app with callback `http://localhost:8765/callback` — see `reference/EVIDENCE.md`)
