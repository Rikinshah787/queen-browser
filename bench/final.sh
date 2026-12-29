#!/bin/sh
# Full proof run with visible windows. Takes over the screen, so start it and leave the Mac alone.
# Before starting: plug in, close other apps (your own browsers too), stop builds, leave the lid open and the screen unlocked.
# While it runs, caffeinate keeps the display on, because browsers stop drawing when it is off. Your settings are not changed.
#   ./final.sh                                              Chrome, Brave and system WebKit
#   ./final.sh queen="/path/to/Queen Browser.app"           the same, plus our app: about 3 h 35 min
#   TESTS="speedometer startup memory jetstream" ./final.sh queen=...     part 1: about 1 h 25 min
#   TESTS="motionmark" ./final.sh queen=...                               part 2: about 2 h 10 min
# Each test is one session with every browser in it, so splitting by test keeps every comparison fair.
# Runs that turn out invalid are repeated, for up to 3 extra rounds per test. That can add up to 60%, plus waiting time.
# Use a copy of the app that no build will replace during the run. Ctrl-C stops it; finished runs are kept.
set -eu
cd "$(dirname "$0")"
caffeinate -di -w $$ &
B="chrome,brave,webkit${1:+,$1}"
for test in ${TESTS:-speedometer startup memory jetstream motionmark}; do
  case $test in startup) rest=10 ;; memory) rest=15 ;; speedometer) rest=45 ;; *) rest=60 ;; esac
  node run.mjs "$test" --headed --browsers "$B" --runs 5 --extra-rounds 3 --wait-quiet 10 --rest $rest
done
