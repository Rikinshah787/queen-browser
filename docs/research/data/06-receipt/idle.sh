#!/bin/bash
# idle.sh APP_PROGRAM ADDRESS SECONDS NAME: the real app, left alone, with every observer running
cd "$(dirname "$0")"; export WORK; R="$WORK/raw/$4"; T=$(($3+5))
"$WORK/owner" run /bin/bash -c 'sleep 3; exec "$0" --temporary-session "$1"' "$1" "$2" & A=$!
"$WORK/watch" $A "$R.net.jsonl" $T 2>/dev/null &
python3 nettop_follow.py $A "$R.nettop.jsonl" $T &
python3 dnswatch.py $A "$R.dns.jsonl" $T &
python3 services.py "$R.services.jsonl" $T &
sleep $3; kill -TERM $A; wait
