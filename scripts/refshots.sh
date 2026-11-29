#!/usr/bin/env bash
# Capture every reference screenshot: screens x viewports x themes.
# Served over HTTP from the repo root so bible.com-absolute asset paths
# (/assets/...) resolve exactly as they do on the real site.
set -euo pipefail
cd "$(dirname "$0")/.."

SCREENS=${SCREENS:-"home reader-gen1 book-picker search-suggestions search-results"}
VIEWPORTS=${VIEWPORTS:-"1440x900 1280x800"}
THEMES=${THEMES:-"light dark"}
PORT=${PORT:-8731}

python3 -m http.server "$PORT" --bind 127.0.0.1 --directory . >/dev/null 2>&1 &
SERVER=$!
trap 'kill $SERVER 2>/dev/null || true' EXIT
sleep 0.6

for screen in $SCREENS; do
  fixture="reference/fixtures/${screen}.html"
  [[ -f "$fixture" ]] || { echo "missing fixture: $fixture" >&2; continue; }
  url="http://127.0.0.1:${PORT}/${fixture}"
  for vp in $VIEWPORTS; do
    w=${vp%x*}; h=${vp#*x}
    for theme in $THEMES; do
      out="reference/shots/${screen}-${vp}-${theme}.png"
      python3 tools/refshot.py "$url" "$out" --width "$w" --height "$h" --theme "$theme"
    done
  done
done
