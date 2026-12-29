#!/bin/bash
# The page test: 5 sites, 3 loads each, logged out, first screen only. Then: python3 table.py "$WORK/raw" hosts.csv codes.json
cd "$(dirname "$0")"
for r in 1 2 3; do while read -r n u; do ./page.sh $n-r$r $u 25 </dev/null 2>/dev/null; echo "$n-r$r done"; done <<'S'
wikipedia https://en.wikipedia.org/wiki/Main_Page
bbc https://www.bbc.com/
guardian https://www.theguardian.com/international
stackoverflow https://stackoverflow.com/questions
linkedin https://www.linkedin.com/
S
done
