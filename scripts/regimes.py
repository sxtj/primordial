#!/usr/bin/env python3
"""Per-run regime summary for starving energy universes (stdlib only). Experiment 6 in RESEARCH.md.

usage: scripts/regimes.py runs/<sweep>... [--late EPOCHS]

For each run, over the last --late epochs (default 1000):
  deaths   cells that died per epoch (starvation + background death_rate), per 1000 cells
  starv    starvation deaths only: deaths - expected background deaths. Background death hits cells still occupied
           after starvation; metrics count occupied cells after it, so expected = death_rate * occupied / (1 - death_rate)
  fid      faithful copies / copies;  fid_e, fid_o: into empty and into occupied cells
  empty    share of copies that landed in empty cells
  spend    energy spent / energy income per epoch (mean steps * collisions / (regen * cells))
  effG     effective genotypes;  ops: instructions in the dominant genotype
  switch   first epoch after 300 from which starvation deaths stay below 50 per 1000 cells to the end (H -> L), if any
"""
import csv, re, statistics as st, sys
from pathlib import Path

args = sys.argv[1:]
late = 1000
if "--late" in args:
    i = args.index("--late"); late = int(args[i + 1]); del args[i:i + 2]

def num(text, key, default=None):
    m = re.search(rf"^{key} = ([\w.]+)", text, re.M)
    return m.group(1) if m else default

print(f"{'run':34} {'regen':>5} {'starve':>6} {'deaths':>7} {'starv':>6} {'fid':>5} {'fid_e':>5} {'fid_o':>5} {'empty':>5} {'spend':>5} {'effG':>7} {'ops':>4} {'switch':>6}")
for sweep in map(Path, args):
    for d in sorted(sweep.glob("run_*")) if not (sweep / "metrics.csv").exists() else [sweep]:
        cfg = (d / "config.toml").read_text()
        cells, regen = int(num(cfg, "cells")), int(num(cfg, "regen"))
        dr = float(num(cfg, "death_rate", "0"))
        part = "" if (d / "final.bin").exists() else "*"  # * = run still going
        starve = num(cfg, "starve", "false")
        rows = list(csv.DictReader(open(d / "metrics.csv")))
        last = int(rows[-1]["epoch"])
        w = [r for r in rows if int(r["epoch"]) > last - late]
        f = lambda k: sum(float(r[k]) for r in w)
        c = f("copies") or 1
        co = f("copies_occupied")
        ce = c - co
        spend = st.mean(float(r["mean_steps"]) * float(r["collisions"]) for r in w) / (regen * cells)
        occ = lambda r: float(r["occupied"]) if "occupied" in r else cells
        bgr = lambda r: dr * occ(r) / (1 - dr) * 1000 / cells if dr < 1 else 1000
        bg = st.mean(bgr(r) for r in w)
        low = [int(r["epoch"]) > 300 and float(r["deaths"]) * 1000 / cells - bgr(r) < 50 for r in rows]
        switch = next((int(rows[i]["epoch"]) for i in range(len(rows)) if all(low[i:])), "")
        print(f"{(str(d) + part)[-34:]:34} {regen:>5} {starve:>6} {f('deaths') / len(w) * 1000 / cells:7.1f} {f('deaths') / len(w) * 1000 / cells - bg:6.1f} {f('faithful') / c:5.2f} "
              f"{(f('faithful') - f('faithful_occupied')) / ce if ce else float('nan'):5.2f} {f('faithful_occupied') / co if co else float('nan'):5.2f} "
              f"{ce / c:5.2f} {spend:5.2f} {st.mean(float(r['eff_genotypes']) for r in w):7.1f} {st.mean(float(r['top_ops']) for r in w):4.0f} {switch:>6}")
