#!/bin/bash
# Does a certificate make macOS contact a host that the certificate names? The certificate is a throwaway one and is never installed.
# It names example.com, a public test domain, with a new made-up path each time. macOS refuses to do this for local addresses.
HERE=$(cd "$(dirname "$0")" && pwd); : "${WORK:?}"; mkdir -p "$WORK/cert"; cd "$WORK/cert"
A=$( (dig +short A example.com; dig +short AAAA example.com) | tr '\n' ' ')
for r in 1 2 3; do for m in default 1 cancel; do bash "$HERE/make-cert.sh" http://example.com; echo "== run $r, WebKit, own check: $m"
 python3 "$HERE/observe.py" "$A" 12 & sleep 1.5; python3 "$HERE/server.py" 18440 9 & sleep 1
 ( [ $m != default ] && export OWNTRUST=$m; SECS=5 "$WORK/loader" https://127.0.0.1:18441/ >/dev/null ); wait; done
 for m in yes no; do bash "$HERE/make-cert.sh" http://example.com; openssl x509 -in leaf.pem -outform DER -out leaf.der; echo "== run $r, direct check, fetch allowed: $m"
 python3 "$HERE/observe.py" "$A" 6 & sleep 2; "$WORK/check" $m; wait; done; done
rm -f r.key i.key leaf.key
