#!/bin/sh
# Runs each task of tasks.tsv once, in a window and with the model of macOS, and shows what
# the panel says at the end. It says no to everything that is asked every time.
cd "$(dirname "$0")/../../../.."
tail -n +2 docs/research/data/07-assistant/tasks.tsv | while IFS="	" read -r page request right; do
  printf '\n%s\n  %s\n  Right if %s\n' "$request" "$page" "$right"
  QUEEN_PAGE=$page QUEEN_REQUEST=$request cargo test -q --locked -p queen-app --test assistant -- demo </dev/null
done
