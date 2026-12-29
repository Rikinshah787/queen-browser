#!/bin/sh
# Does the language model of macOS send the text of a page anywhere?
#   sh check.sh
# It gives the model long texts of random letters and counts, once a second, what every
# program of this Mac sends to the network. Random letters cannot be made much smaller, so
# an upload would show. Needs macOS 27 with Apple Intelligence turned on.
set -eu
cd "$(dirname "$0")"
work=$(mktemp -d)
swiftc -O ask.swift -o "$work/ask"
nettop -P -x -d -s 1 -L 70 -J bytes_in,bytes_out > "$work/net.csv" &
sleep 3
"$work/ask" 4
wait
python3 - "$work/net.csv" <<'PY'
import collections, sys
sent = collections.Counter()
# The first two blocks hold everything since the programs were started.
for second in open(sys.argv[1]).read().split(',bytes_in,bytes_out,\n')[2:]:
    for line in second.splitlines():
        name, _, out = (line.split(',') + ['', ''])[:3]
        if out: sent[name.rsplit('.', 1)[0]] += int(out)
names = ('model', 'intellig', 'generative', 'inference', 'tgond', 'pcc', 'privateml', 'ask')
ai = {name: size for name, size in sent.items() if any(part in name.lower() for part in names)}
print('sent by the test program and the AI programs of macOS:', sum(ai.values()), 'bytes', ai)
print('sent by all other programs in the same time:', sum(sent.values()) - sum(ai.values()), 'bytes')
print('programs that sent more than 5,000 bytes:', {name: size for name, size in sent.most_common() if size > 5000})
PY
