#!/usr/bin/env bash
# dx hashes and copies only the assets referenced through `asset!`, but the
# vendored stylesheet uses plain relative url() paths for fonts and images.
# Copy the whole vendored tree into the bundle so those references resolve.
set -euo pipefail
cd "$(dirname "$0")/.."

dest=${1:?usage: sync_bundle_assets.sh BUNDLE_DIR}
mkdir -p "$dest/assets"
cp -a assets/. "$dest/assets/"
