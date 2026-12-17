#!/usr/bin/env python3
"""Time-shift matrix from `compute invade` CSVs (stdlib only). Experiment 7 in RESEARCH.md.

usage: scripts/invasion.py FILE.csv... [--copies C] [--at T]   (C defaults to 40 = 4096 cells / 100)

At the last recorded t (or the last t <= --at T) of each (present, source, rank, rep):
  w_lin  paired lineage fitness: ln((m_inv+0.5)/(C+0.5)) - ln((m_ctl+0.5)/(C+0.5)), mean +- se over reps.
         The control marks random residents, so w_lin is relative to the average resident, not to a neutral copy.
  w_ex   exact copies the invasion added (hybrids and mutants excluded): ln((max(ex_inv - ex_ctl, 0)+0.5)/(C+0.5)),
         ex_ctl = the paired control's count of the same program (residents may already hold it); older CSVs without
         control counts use ex_ctl = 0. Noisy when residents hold the program in numbers comparable to C.
  adapt  w(source) - w(present's own top genotypes, same rank), per measure: < 0 means the source is
         worse than the present's own genotype.
C = cells marked = max(4, cells/100); marked is stored as a fraction of C.
"""
import csv, math, statistics as st, sys
from collections import defaultdict

args = sys.argv[1:]
C = 40
if "--copies" in args:
    i = args.index("--copies"); C = int(args[i + 1]); del args[i:i + 2]
at = None
if "--at" in args:
    i = args.index("--at"); at = int(args[i + 1]); del args[i:i + 2]
lr = lambda m: math.log((m + 0.5) / (C + 0.5))
fin = {}  # (present, source, rank, rep) -> (t, marked count, exact)
for f in args:
    for r in csv.DictReader(open(f)):
        k = (int(r["present_epoch"]), int(r["source_epoch"]), r["rank"] or None, int(r["rep"]))
        t = int(r["t"])
        if at is not None and t > at:
            continue
        if k not in fin or t >= fin[k][0]:
            fin[k] = (t, float(r["marked"]) * C, [int(x) for x in r["exact"].split(";")] if r["exact"] else [])

def ms(xs):
    return (st.mean(xs), st.stdev(xs) / math.sqrt(len(xs)) if len(xs) > 1 else float("nan"))

cell = defaultdict(dict)  # (present, source, rank) -> {"lin": [..], "ex": [..], "alive": n}
for (p, s, k, rep), (t, m, ex) in fin.items():
    if k is None:
        continue
    ctl = fin.get((p, s, None, rep))
    if not ctl:
        continue
    d = cell[(p, s, k)]
    d.setdefault("lin", []).append(lr(m) - lr(ctl[1]))
    base = ctl[2][int(k)] if len(ctl[2]) > int(k) else 0
    d.setdefault("ex", []).append(lr(max(ex[0] - base, 0)))
    d["alive"] = d.get("alive", 0) + (m > 0)

print(f"{'present':>7} {'source':>6} {'rank':>4} {'w_lin':>14} {'w_ex':>14} {'alive':>5} {'adapt_lin':>9} {'adapt_ex':>8}")
for (p, s, k) in sorted(cell, key=lambda x: (x[0], x[1], x[2])):
    d, ref = cell[(p, s, k)], cell.get((p, p, k))
    wl, we = ms(d["lin"]), ms(d["ex"])
    al = wl[0] - ms(ref["lin"])[0] if ref else float("nan")
    ae = we[0] - ms(ref["ex"])[0] if ref else float("nan")
    print(f"{p:>7} {s:>6} {k:>4} {wl[0]:+6.2f} +- {wl[1]:4.2f} {we[0]:+6.2f} +- {we[1]:4.2f} {d['alive']:>3}/{len(d['lin'])} {al:+9.2f} {ae:+8.2f}")

# Asymmetry: for epochs a < b with both directions measured, A = w(b into a) - w(a into b), w_lin averaged over ranks.
# A symmetric home advantage cancels; A > 0 means later genotypes do better than earlier ones (directional change).
wbar = defaultdict(list)
for (p, s, k), d in cell.items():
    wbar[(p, s)].append(st.mean(d["lin"]))
pairs = sorted((a, b) for (b, a) in wbar if a < b and (a, b) in wbar)
if pairs:
    # A_d also subtracts each present's own top genotypes (diagonal), cancelling how invasible each population is.
    print(f"\n{'early':>7} {'late':>6} {'w(late->early)':>14} {'w(early->late)':>14} {'A':>6} {'A_d':>6}")
    for a, b in pairs:
        f, r = st.mean(wbar[(a, b)]), st.mean(wbar[(b, a)])
        da, db = (st.mean(wbar[(x, x)]) if (x, x) in wbar else float("nan") for x in (a, b))
        print(f"{a:>7} {b:>6} {f:>+14.2f} {r:>+14.2f} {f - r:>+6.2f} {(f - da) - (r - db):>+6.2f}")
