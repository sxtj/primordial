#!/usr/bin/env python3
"""Does the interaction assay predict which genotypes spread?

usage: scripts/spread_check.py earlier.txt later.txt
where each file is the output of `compute ecology <snapshot> --top K` (use a larger K for the
later snapshot). Prints each earlier genotype's mean payoff, its count then and later, and the
Pearson correlation between payoff and log growth.
"""
import math, re, sys

def parse(path):
    out = []
    for line in open(path):
        m = re.match(r"\s*\d+\s+(\d+)\s+[\d.]+\s+([+-][\d.]+|NaN)\s+\|(.*)\|( \d+)?$", line)
        if m:
            prog = m.group(3).replace(" ", "").replace("0", "")  # instruction sequence only
            out.append((min(prog, prog[::-1]), int(m.group(1)), float(m.group(2))))
    return out

early, late = parse(sys.argv[1]), {g: c for g, c, _ in parse(sys.argv[2])}
xs, ys = [], []
for g, c, p in early:
    xs.append(p)
    ys.append(math.log((late.get(g, 0) + 1) / (c + 1)))
    print(f"{p:+.2f} {c:5} -> {late.get(g, 0):5}  {g}")
n = len(xs)
mx, my = sum(xs) / n, sum(ys) / n
sxy = sum((x - mx) * (y - my) for x, y in zip(xs, ys))
r = sxy / math.sqrt(sum((x - mx) ** 2 for x in xs) * sum((y - my) ** 2 for y in ys) or 1)
print(f"pearson r(payoff, log growth) = {r:+.3f}  (n = {n})")
