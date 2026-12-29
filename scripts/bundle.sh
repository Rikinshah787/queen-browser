#!/bin/bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Builds the release app: target/bundle/<display name>.app
#   scripts/bundle.sh [--out FOLDER] [--id BUNDLE_ID]
# Tests use --id so that they never touch the data of the real app.
set -euo pipefail
cd "$(dirname "$0")/.."
source branding.env
export CARGO_TARGET_DIR=$PWD/target

out=target/bundle
id=$QUEEN_BUNDLE_ID
while [ $# -gt 0 ]; do
  case $1 in
    --out) out=${2:?--out needs a folder}; shift 2 ;;
    --id) id=${2:?--id needs an identifier}; shift 2 ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac
done

# --locked: exactly the versions in Cargo.lock. The flag keeps the user name of whoever builds
# the app out of it: the messages of a crash contain the paths of the source files.
CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=~" \
  cargo build --release --locked --package queen-app --bin queen-browser
if grep -qF "$HOME" target/release/queen-browser; then
  echo "The program contains the path of a folder on this Mac." >&2
  exit 1
fi
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)

app="$out/$QUEEN_DISPLAY_NAME.app"
# Build next to the old app and swap at the end, so a failed build leaves the old one.
new="$out/.new.app"
rm -rf "$new"
mkdir -p "$new/Contents/MacOS" "$new/Contents/Resources"
cp target/release/queen-browser "$new/Contents/MacOS/queen-browser"
cp scripts/AppIcon.icns LICENSE "$new/Contents/Resources/"
python3 scripts/licenses.py > "$new/Contents/Resources/licenses.txt"
# The tracker list has its own license, which the second file explains. The program unpacks it.
compression_tool -encode -a lzfse -i lists/trackers.txt -o "$new/Contents/Resources/trackers.lzfse"
cp lists/README.md "$new/Contents/Resources/trackers.md"

plist="$new/Contents/Info.plist"
cp scripts/Info.plist "$plist"
plutil -replace CFBundleName -string "$QUEEN_DISPLAY_NAME" "$plist"
plutil -replace CFBundleDisplayName -string "$QUEEN_DISPLAY_NAME" "$plist"
plutil -replace CFBundleIdentifier -string "$id" "$plist"
plutil -replace CFBundleShortVersionString -string "$version" "$plist"
plutil -replace CFBundleVersion -string "$version" "$plist"

# An ad-hoc signature is enough for this Mac. Other Macs need a real one (phase 6).
# The hardened runtime stops other programs from loading code into ours.
codesign --force --options runtime --sign - "$new"
codesign --verify --strict "$new"

rm -rf "$app"
mv "$new" "$app"
echo "$app"
