#!/usr/bin/env python3
"""Turnover and program content per run, for the disease law. Experiment 10 in RESEARCH.md (stdlib only).

usage: scripts/disease.py BIN LO HI RUN_DIR...      (BIN: a compute binary whose `profile` prints `core`)

From metrics.csv, rows LO..HI:
  chg     changes of top_gid between consecutive rows (at most one per row, so near-ties inflate it)
  tops    distinct top genotypes;  reign  longest unbroken reign, in epochs;  r500  reigns of >= 500 epochs
  share   mean share of live cells held by the top genotype;  effG  effective genotypes;  fid  copy fidelity
  starv   starvation deaths per epoch (deaths - expected background);  dis  disease deaths per epoch
From `compute profile` on the snapshots in LO < epoch <= HI (top 5 of each, distinct programs counted once):
  cost    solo copy cost, min-median-max, of those that copy themselves;  ok  share of them that do
  core    programs whose instructions, strays removed, are a core already present among the top 20 at LO
  loop    programs with the copy loop [{.>] in both arms
  ops     mean instructions per program
"""
import csv, io, re, statistics as st, subprocess, sys
from pathlib import Path

OPS = set("<>{}-+.,[]")
def canon(s):
    s = "".join(c for c in s if c in OPS)
    return min(s, s[::-1])

def profile(binary, snaps, top):
    out = subprocess.run([binary, "profile", *map(str, snaps), "--top", str(top)], capture_output=True, text=True, check=True).stdout
    return list(csv.DictReader(io.StringIO(out)))

def main():
    binary, lo, hi = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
    print(f"{'run':28} {'chg':>4} {'tops':>4} {'reign':>6} {'r500':>4} {'share':>6} {'effG':>6} {'fid':>5} {'starv':>6} {'dis':>6} | {'progs':>5} {'ok':>5} {'cost':>13} {'core':>8} {'loop':>8} {'ops':>5}")
    for d in map(Path, sys.argv[4:]):
        rows = [r for r in csv.DictReader(open(d / "metrics.csv")) if lo <= int(r["epoch"]) <= hi]
        step = int(rows[1]["epoch"]) - int(rows[0]["epoch"])
        tops = [r["top_gid"] for r in rows]
        reigns, n = [], 1
        for a, b in zip(tops, tops[1:] + [None]):
            if a == b:
                n += 1
            else:
                reigns.append(n * step)
                n = 1
        w = rows[1:]  # row LO is the shared starting state
        mean = lambda k: st.mean(float(r.get(k) or 0) for r in w)
        occ, dr = mean("occupied"), float(re.search(r"^death_rate = (\S+)", (d / "config.toml").read_text(), re.M)[1])
        snaps = [p for e in range(lo, hi + 1, 1000) if (p := d / f"snap_{e:07}.bin").exists()]
        old = {canon(p["core"]) for p in profile(binary, snaps[:1], 20)} - {""}
        progs = {canon(p["program"]): p for p in profile(binary, snaps[1:], 5)}
        ps = list(progs.values())
        copies = [p for p in ps if p["solo_first"] == "1" or p["solo_second"] == "1"]
        cost = [min(int(p["cost_first"]), int(p["cost_second"])) for p in copies]
        cored = [p for p in ps if p["core"]]
        known = sum(canon(p["core"]) in old for p in cored)
        both = sum("[{.>]" in p and "]>.{[" in p for p in progs)
        print(f"{str(d)[-28:]:28} {len(reigns) - 1:4} {len(set(tops)):4} {max(reigns):6} {sum(r >= 500 for r in reigns):4} "
              f"{st.mean(int(r['top_genotype']) / int(r['live']) for r in w):6.3f} {mean('eff_genotypes'):6.1f} {mean('faithful') / mean('copies'):5.2f} "
              f"{mean('deaths') - dr / (1 - dr) * occ:6.0f} {mean('disease_deaths'):6.1f} | {len(ps):5} {len(copies) / len(ps):5.2f} "
              f"{min(cost)}-{st.median(cost):.0f}-{max(cost)} {known:3}/{len(cored):<4} {both:3}/{len(ps):<4} {st.mean(int(p['ops']) for p in ps):5.1f}")

main()
