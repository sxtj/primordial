#!/usr/bin/env python3
"""Evolutionary activity per run, from abundant.csv and metrics.csv (stdlib only).

usage: scripts/activity.py RUN_DIR... [--window 10000]

Per window of epochs:
  new     genotypes that became abundant for the first time in the window (Bedau-Packard innovations taking hold)
  pers    of those, how many stayed abundant for >= 1000 epochs in total (activity above a drift-scale threshold)
  reigns  distinct dominant genotypes (top_gid) that held the top for >= 500 epochs in a row
  ops     mean instruction count of the dominant genotype
The last window may be partial; its pers is then biased low.
shortcut: no shuffled neutral baseline yet; compare runs with and without the law under test instead.
"""
import csv, sys
from collections import defaultdict
from pathlib import Path

args = sys.argv[1:]
win = 10000
if "--window" in args:
    i = args.index("--window"); win = int(args[i + 1]); del args[i:i + 2]

for d in (d for d in map(Path, args) if (d / "abundant.csv").exists()):
    rows = list(csv.reader(open(d / "abundant.csv")))[1:]
    seen = defaultdict(list)  # gid -> epochs abundant
    for e, gid, _ in rows:
        seen[gid].append(int(e))
    m = list(csv.DictReader(open(d / "metrics.csv")))
    step = int(m[1]["epoch"]) - int(m[0]["epoch"]) if len(m) > 1 else 100
    last = int(m[-1]["epoch"])
    out = []
    for lo in range(0, last, win):
        hi = lo + win
        first = [g for g, es in seen.items() if lo <= min(es) < hi]
        pers = [g for g in first if len(seen[g]) * step >= 1000]
        tops = [r["top_gid"] for r in m if lo <= int(r["epoch"]) < hi]
        long_reigns, prev, n = set(), None, 0
        for t in tops:
            n = n + 1 if t == prev else 1
            prev = t
            if n * step >= 500:
                long_reigns.add(t)
        ops = [float(r["top_ops"]) for r in m if lo <= int(r["epoch"]) < hi]
        out.append(f"{lo//1000:>3}k new {len(first):4} pers {len(pers):3} reigns {len(long_reigns):2} ops {sum(ops)/max(len(ops),1):4.1f}")
    print(f"== {d} (last epoch {last})")
    print("\n".join(out))
