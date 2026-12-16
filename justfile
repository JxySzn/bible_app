# Development shortcuts. `just` is optional; every recipe is plain shell.

# Recreate the offline fixtures from the Wayback captures in /tmp/opencode.
fixtures:
    python3 scripts/localize_fixtures.py
    python3 scripts/make_interaction_fixtures.py
    python3 scripts/gen_fonts_css.py
    python3 scripts/gen_icons.py
    python3 scripts/build_bible_db.py

# Deterministic reference screenshots (WebKitGTK, offscreen).
shots:
    ./scripts/refshots.sh

shots-home:
    SCREENS=home VIEWPORTS=1440x900 THEMES=light ./scripts/refshots.sh

shots-reader:
    SCREENS=reader-gen1 VIEWPORTS=1440x900 THEMES=light ./scripts/refshots.sh

# Build the web target used for pixel verification (same engine as desktop).
build-web:
    dx build --platform web

# Serve a built web bundle on 8732.
serve-web:
    python3 -m http.server 8732 --bind 127.0.0.1 --directory target/dx/bible-app/release/web/public

# Diff a candidate screenshot against its reference.
diff ref candidate:
    ./tools/pixdiff.sh {{ref}} {{candidate}}

# Run the desktop app.
run:
    dx serve --platform desktop

# Build release and update the locally installed app
# (~/.local/share/bible-app, launcher ~/.local/bin/bible-app).
# See AGENTS.md: run this after any shipped-app change.
update-local:
    ./scripts/install-local.sh
