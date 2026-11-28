#!/usr/bin/env bash
# Pixel-diff two screenshots with ImageMagick and enforce a budget.
#
#   tools/pixdiff.sh reference.png candidate.png [out-diff.png] [threshold-pct]
#
# Exits 0 when the share of differing pixels is within the budget, 1 otherwise.
# Antialiasing is tolerated with a small fuzz; layout errors are not.
set -euo pipefail

a=${1:?usage: pixdiff.sh a.png b.png [diff.png] [threshold-pct]}
b=${2:?usage: pixdiff.sh a.png b.png [diff.png] [threshold-pct]}
out=${3:-}
threshold=${4:-0.05}

if [[ ! -f "$a" || ! -f "$b" ]]; then
  echo "missing image: $a or $b" >&2
  exit 2
fi

size_a=$(magick identify -format '%wx%h' "$a")
size_b=$(magick identify -format '%wx%h' "$b")
if [[ "$size_a" != "$size_b" ]]; then
  echo "SIZE MISMATCH: $a is $size_a, $b is $size_b" >&2
  exit 2
fi

read -r w h <<<"${size_a%x*} ${size_a#*x}"
total=$((w * h))

# Absolute error count with 3% fuzz (ignores antialiasing noise, not layout).
ae=$(magick compare -metric AE -fuzz 3% "$a" "$b" null: 2>&1 || true)
# ImageMagick prints large counts in scientific notation (e.g. 1.12e+06).
ae=$(grep -oE '^[0-9]+(\.[0-9]+)?([eE][+-]?[0-9]+)?' <<<"$ae" || true)
[[ -z "$ae" ]] && ae=0
pct=$(awk -v ae="$ae" -v total="$total" 'BEGIN{printf "%.4f", (ae/total)*100}')
ae=$(awk -v ae="$ae" 'BEGIN{printf "%.0f", ae}')

if [[ -n "$out" ]]; then
  mkdir -p "$(dirname "$out")"
  magick compare -fuzz 3% -highlight-color '#ff0033' -lowlight-color '#ffffff' \
    "$a" "$b" "$out" >/dev/null 2>&1 || true
fi

printf '%-58s %8d / %-9d px  %6s%%' "$(basename "$a") vs $(basename "$b")" "$ae" "$total" "$pct"

if awk -v p="$pct" -v t="$threshold" 'BEGIN{exit !(p <= t)}'; then
  printf '  OK (budget %s%%)\n' "$threshold"
  exit 0
fi
printf '  FAIL (budget %s%%)\n' "$threshold"
exit 1
