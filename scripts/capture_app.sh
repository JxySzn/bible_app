#!/usr/bin/env bash
# Render the built Dioxus web bundle and pixel-diff it against the references.
# Run `dx build --platform web` first.
set -euo pipefail
cd "$(dirname "$0")/.."

DIST=$(find target/dx -path '*/web/public/index.html' -printf '%h\n' 2>/dev/null | head -1)
if [[ -z "$DIST" ]]; then
  echo "no built web bundle found; run: dx build --platform web" >&2
  exit 2
fi
echo "bundle: $DIST"
./scripts/sync_bundle_assets.sh "$DIST"

PORT=${PORT:-8732}
python3 -m http.server "$PORT" --bind 127.0.0.1 --directory "$DIST" >/dev/null 2>&1 &
SERVER=$!
trap 'kill $SERVER 2>/dev/null || true' EXIT
sleep 0.6

mkdir -p reference/candidate reference/diff
fail=0
for vp in 1440x900 1280x800; do
  w=${vp%x*}; h=${vp#*x}
  for screen in home reader; do
    for theme in light dark; do
      q="screen=${screen}&fixture=1"
      [[ "$theme" == dark ]] && q="${q}&dark=1"
      out="reference/candidate/${screen}-${vp}-${theme}.png"
      python3 tools/refshot.py "http://127.0.0.1:${PORT}/?${q}" "$out" \
        --width "$w" --height "$h" --theme light >/dev/null
      ref="reference/shots/${screen}-${vp}-${theme}.png"
      [[ "$screen" == reader ]] && ref="reference/shots/reader-gen1-${vp}-${theme}.png"
      ./tools/pixdiff.sh "$ref" "$out" "reference/diff/${screen}-${vp}-${theme}.png" || fail=1
    done
  done
  for overlay in \
    "book-picker|screen=reader&fixture=1&picker=1" \
    "search-suggestions|screen=reader&fixture=1&search=love" \
    "search-results|fixture=1&results=love"; do
    name=${overlay%%|*}
    q=${overlay#*|}
    for theme in light dark; do
      tq="${q}"
      [[ "$theme" == dark ]] && tq="${tq}&dark=1"
      out="reference/candidate/${name}-${vp}-${theme}.png"
      python3 tools/refshot.py "http://127.0.0.1:${PORT}/?${tq}" "$out" \
        --width "$w" --height "$h" --theme light >/dev/null
      ref="reference/shots/${name}-${vp}-${theme}.png"
      ./tools/pixdiff.sh "$ref" "$out" "reference/diff/${name}-${vp}-${theme}.png" || fail=1
    done
  done
done
exit "$fail"
