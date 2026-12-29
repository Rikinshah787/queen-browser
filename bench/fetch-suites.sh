#!/bin/sh
# Fetches the three browserbench.org suites at fixed commits into $BENCH_WORK/suites (default .work/suites). About 730 MB.
set -eu
W="${BENCH_WORK:-$(cd "$(dirname "$0")" && pwd)/.work}/suites"
mkdir -p "$W"
get() { # name branch commit
  [ -d "$W/$1" ] || git clone -q --depth 1 -b "$2" "https://github.com/WebKit/$1" "$W/$1"
  have=$(git -C "$W/$1" rev-parse HEAD)
  [ "$have" = "$3" ] || { echo "$1 is at $have, expected $3" >&2; exit 1; }
  echo "$1 $have"
}
get Speedometer release/3.1 1386415be8fef2f6b6bbdbe1828872471c5d802a
get JetStream JetStream3.0 06785cf861ac44855f168cbbe829278c2802e6de
get MotionMark motionmark-release-1.3.3 19ff6c18716610ae856e4991420e9516b7401af0
