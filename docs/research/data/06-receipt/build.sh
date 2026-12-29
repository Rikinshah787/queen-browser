#!/bin/bash
# Builds the test tools into $WORK. Private macOS functions are used for testing only, never in the browser.
set -e; cd "$(dirname "$0")"; : "${WORK:?set WORK to a new, empty folder outside the repository}"
[ -e "$WORK/proxy" ] && { echo "WORK is not empty; choose a new folder"; exit 1; }
mkdir -p "$WORK/raw"
SDK=$(xcrun --show-sdk-path)
clang -w -fblocks watch.c ours.c -o "$WORK/watch" -framework CoreFoundation -F"$SDK/System/Library/PrivateFrameworks" -framework NetworkStatistics
clang -w -dynamiclib ours.c -o "$WORK/libours.dylib"
clang -w ../../../../bench/macos/owner.c -o "$WORK/owner"
swiftc -O loader.swift -o "$WORK/loader" 2>/dev/null
swiftc -O cert/check.swift -o "$WORK/check" 2>/dev/null
cp -R ../05-bets/shield "$WORK/proxy"; patch -s -d "$WORK/proxy" -p1 < proxy.patch
(cd "$WORK/proxy" && cargo build -q --release); echo built
