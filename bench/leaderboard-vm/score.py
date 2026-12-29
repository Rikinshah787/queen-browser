"""python3 score.py FOLDER   FOLDER holds one subfolder per pass, each with single.jsonl, load.jsonl and film.jsonl."""
import json, statistics as st, sys
from collections import defaultdict
from pathlib import Path

def load(d):
    rows = lambda f: [json.loads(x) for x in (d / f"{f}.jsonl").read_text().splitlines()]
    ok, mem, rate = defaultdict(lambda: [0, 0]), defaultdict(list), defaultdict(list)
    for x in rows("single"):
        if x["task"] != "cold":
            ok[x["key"], x["task"]][0] += bool(x["ok"]); ok[x["key"], x["task"]][1] += 1
        if x["task"] == "dom": mem[x["key"]].append(x["mib"])
    for x in rows("load"):
        if x["n"] == 4: rate[x["key"]].append(x["valid"] * 1000 / x["ms"])
    film = {x["key"]: x["valid"] for x in rows("film")}
    return {k: dict(checks=sum(10 * ok[k, t][0] / ok[k, t][1] for t in ("book", "dom", "api", "click", "png")) + 10 * film.get(k, 0) / 24,
                    rate=st.median(rate[k]), mem=st.median(mem[k])) for k in mem}

def score(f):
    top, low = max(x["rate"] for x in f.values()), min(x["mem"] for x in f.values())
    return {k: x["checks"] + 25 * x["rate"] / top + 15 * low / x["mem"] for k, x in f.items()}

runs = [load(p.parent) for p in sorted(Path(sys.argv[1]).rglob("single.jsonl")) if p.parent.name != "full"]
scores = [score(r) for r in runs]
show = lambda v, d=1: f"{st.median(v):.{d}f} [{min(v):.{d}f}-{max(v):.{d}f}]"
print(f"{len(runs)} passes, median [lowest-highest]")
for k in sorted(scores[0], key=lambda k: -st.median(s[k] for s in scores)):
    print(f"{k:9} score {show([s[k] for s in scores], 2):24} checks {runs[0][k]['checks']:.0f}/60  pages/s {show([r[k]['rate'] for r in runs]):22} MiB {show([r[k]['mem'] for r in runs])}")
b = {n: st.median(r["blood"][n] for r in runs) for n in ("rate", "mem")}
print(f"\nTo finish above Blood Browser ({b['rate']:.0f} pages/s, {b['mem']:.1f} MiB) with every check passed:")
for k in ("servo", "webkit"):
    m = st.median(r[k]["mem"] for r in runs); gain = 10 + 15 * min(b["mem"], m) / m
    print(f"  at {k}'s {m:.0f} MiB: more than {25 * b['rate'] / gain:.0f} pages/s; it reached {st.median(r[k]['rate'] for r in runs):.0f}")
