#!/usr/bin/env bash
# Build the release desktop app and update the locally installed copy.
#
# Canonical install layout on this PC (user-local, NOT the AUR/makepkg
# system install in packaging/PKGBUILD):
#   ~/.local/share/bible-app/bible-app      release binary (dx bundle)
#   ~/.local/share/bible-app/assets/        bundled web assets
#   ~/.local/bin/bible-app                  symlink -> the binary above
#   ~/.local/share/applications/bible-app.desktop
#   ~/.local/share/icons/hicolor/scalable/apps/bible-app.svg
#
# WebKit app data living next to the binary (storage/, mediakeys/,
# hsts-storage.sqlite) is preserved: only the binary and assets/ are
# replaced, after backing the previous pair up to
# ~/.local/share/bible-app/.backup-<timestamp>/.
#
# Usage:
#   ./scripts/install-local.sh                  # build + install
#   BIBLE_APP_SKIP_BUILD=1 ./scripts/install-local.sh
#                                               # reinstall existing build
#   BIBLE_APP_INSTALL_DIR=/somewhere ./scripts/install-local.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

INSTALL_DIR="${BIBLE_APP_INSTALL_DIR:-$HOME/.local/share/bible-app}"
SRC_DIR="target/dx/bible-app/release/linux/app"

if [ "${BIBLE_APP_SKIP_BUILD:-0}" != "1" ]; then
    echo "==> dx build --platform desktop --release"
    dx build --platform desktop --release
fi

test -x "$SRC_DIR/bible-app" || { echo "error: $SRC_DIR/bible-app not found (build first)" >&2; exit 1; }
test -d "$SRC_DIR/assets" || { echo "error: $SRC_DIR/assets not found (build first)" >&2; exit 1; }

mkdir -p "$INSTALL_DIR" "$HOME/.local/bin" \
    "$HOME/.local/share/applications" \
    "$HOME/.local/share/icons/hicolor/scalable/apps"

# Back up the previous binary + assets (never the WebKit storage dirs).
BACKUP_DIR=""
if [ -e "$INSTALL_DIR/bible-app" ] || [ -d "$INSTALL_DIR/assets" ]; then
    BACKUP_DIR="$INSTALL_DIR/.backup-$(date +%Y%m%d-%H%M%S)"
    mkdir -p "$BACKUP_DIR"
    [ -e "$INSTALL_DIR/bible-app" ] && cp -a "$INSTALL_DIR/bible-app" "$BACKUP_DIR/bible-app"
    [ -d "$INSTALL_DIR/assets" ] && cp -a "$INSTALL_DIR/assets" "$BACKUP_DIR/assets"
    echo "==> previous build backed up to $BACKUP_DIR"
fi

# Atomic binary swap (also safe if the app happens to be running).
install -Dm755 "$SRC_DIR/bible-app" "$INSTALL_DIR/.bible-app.new"
mv -f "$INSTALL_DIR/.bible-app.new" "$INSTALL_DIR/bible-app"

# Assets directory (manganis bundles hashed filenames; prune stale ones).
if command -v rsync >/dev/null 2>&1; then
    mkdir -p "$INSTALL_DIR/assets"
    rsync -a --delete "$SRC_DIR/assets/" "$INSTALL_DIR/assets/"
else
    rm -rf "$INSTALL_DIR/assets"
    cp -a "$SRC_DIR/assets" "$INSTALL_DIR/assets"
fi

# Launcher symlink + desktop entry + icon, mirroring the existing setup.
ln -sfn "$INSTALL_DIR/bible-app" "$HOME/.local/bin/bible-app"
sed "s|^Exec=bible-app$|Exec=$HOME/.local/bin/bible-app|" \
    packaging/bible-app.desktop > "$HOME/.local/share/applications/bible-app.desktop"
install -Dm644 packaging/bible-app.svg \
    "$HOME/.local/share/icons/hicolor/scalable/apps/bible-app.svg"

command -v update-desktop-database >/dev/null 2>&1 && \
    update-desktop-database "$HOME/.local/share/applications" || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && \
    gtk-update-icon-cache -q "$HOME/.local/share/icons/hicolor" || true

test -x "$HOME/.local/bin/bible-app" || { echo "error: $HOME/.local/bin/bible-app is not executable" >&2; exit 1; }

echo "==> installed: $INSTALL_DIR/bible-app"
echo "==> launcher:  $HOME/.local/bin/bible-app -> $INSTALL_DIR/bible-app"
[ -n "$BACKUP_DIR" ] && echo "==> backup:    $BACKUP_DIR"
