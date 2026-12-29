#!/bin/bash
# WebRTC escape cases, all on this Mac. Prints, for each way of removing WebRTC, what 12 kinds of frame and 3 kinds of worker can still do.
cd "$(dirname "$0")"; : "${WORK:?}"; IP=$(ipconfig getifaddr en0 || ipconfig getifaddr en1)
python3 -m http.server 18450 --bind 127.0.0.1 >/dev/null 2>&1 & W1=$!
python3 -m http.server 18450 --bind ::1 >/dev/null 2>&1 & W2=$!
sleep 1
for m in none delete lock lockdown restrict; do echo "== $m"; python3 stun.py 14 & S=$!
 RTCMODE=$m SECS=9 JS='return JSON.stringify(window.R)' "$WORK/loader" "http://127.0.0.1:18450/#$IP" | python3 -c "
import json,sys
for k,v in sorted(json.loads(json.loads(sys.stdin.read()).get('js') or '{}').items()):print('   ',k,'->',v)"; wait $S; done
kill $W1 $W2
