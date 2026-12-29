#!/bin/bash
# page.sh NAME URL SECONDS: one load through the proxy, with every observer running.
# env: WORK, HOSTS (file of host names to block), NOPROXY=1 to load without the proxy
cd "$(dirname "$0")"; export WORK N=$1 U=$2 SECS=$3; R="$WORK/raw/$N"; rm -f "$R".*; P=$((18500+RANDOM%400))
[ -z "$NOPROXY" ] && export PROXY=$P SECRET=$(openssl rand -hex 16)
"$WORK/owner" run /bin/bash -c 'sleep 3
 if [ -n "$PROXY" ]; then DENYMODE=200alert "$WORK/proxy/target/release/shield" $PROXY "$WORK/raw/$N.proxy.jsonl" 2>/dev/null & Q=$!; sleep 0.5; fi
 "$WORK/loader" "$U" > "$WORK/raw/$N.page.json"; sleep 6; [ -n "$Q" ] && kill $Q; sleep 1' & A=$!
T=$((SECS+13))
"$WORK/watch" $A "$R.net.jsonl" $T 2>/dev/null &
python3 nettop_follow.py $A "$R.nettop.jsonl" $T &
python3 dnswatch.py $A "$R.dns.jsonl" $T &
python3 svcwatch.py $A "$R.svc.json" $T &
wait
