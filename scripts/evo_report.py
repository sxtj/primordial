#!/usr/bin/env python3
"""Summarise the evolutionary dynamics of sweep runs (stdlib only).

usage: scripts/evo_report.py runs/<sweep or run> [...] [--from FRACTION]

For every run, averages the ecology columns of metrics.csv over the late part of the run
(default: the second half of the epochs it reached), then averages replicates that share a
sweep label. Columns:
  live    live cells (carrying code: >= 3 informative windows), fraction of all cells
  effG    effective number of genotypes, exp(Shannon)
  top     share of live cells held by the most common genotype
  sp/effS species (abundant genotypes linked by shared code) and their effective number
  new/k   genotypes that became abundant for the first time, per 1000 epochs
  dom     changes of the dominant genotype per 1000 epochs (sweeps / Red Queen turnover)
  self    self-copies per cell per epoch
  hij     share of copies made by the target's machinery (parasitic copying)
  fid     share of copies after which the target holds exactly the source's genotype
  steps   mean energy spent per collision
  ops     instruction bytes in the dominant genotype
"""
import csv, re, statistics as st, sys
from pathlib import Path

args = sys.argv[1:]
frac = 0.5
if "--from" in args:
    i = args.index("--from"); frac = float(args[i + 1]); del args[i:i + 2]

COLS = "live effG top sp effS new/k dom self hij fid steps ops".split()

def run_stats(d: Path):
    rows = list(csv.DictReader(open(d / "metrics.csv")))
    cells = int(re.search(r"cells = (\d+)", (d / "config.toml").read_text()).group(1))
    last = int(rows[-1]["epoch"])
    late = [r for r in rows if int(r["epoch"]) >= last * frac and int(r["epoch"]) > 0]
    if len(late) < 2:
        return None
    f = lambda k: [float(r[k]) for r in late]
    span = (int(late[-1]["epoch"]) - int(late[0]["epoch"])) or 1
    occ = f("live")
    gid = [r.get("top_gid") for r in late]
    dom = sum(a != b for a, b in zip(gid, gid[1:])) * 1000 / span if gid[0] else float("nan")
    copies = sum(f("copies"))
    return {
        "live": st.mean(occ) / cells,
        "effG": st.mean(f("eff_genotypes")),
        "top": st.mean(t / max(o, 1) for t, o in zip(f("top_genotype"), occ)),
        "sp": st.mean(f("species")),
        "effS": st.mean(f("eff_species")),
        "new/k": sum(f("novel")[1:]) * 1000 / span,
        "dom": dom,
        "self": st.mean(f("self_copies")) / cells,
        "hij": sum(f("hijacks")) / copies if copies else 0.0,
        "fid": sum(f("faithful")) / copies if copies and "faithful" in late[0] else float("nan"),
        "steps": st.mean(f("mean_steps")),
        "ops": st.mean(f("top_ops")),
    }, last

def label_of(sweep: Path):
    labels = {}
    s = sweep / "summary.csv"
    if s.exists():
        for r in csv.DictReader(open(s)):
            label = re.sub(r"\s*rep=\d+", "", r["label"])
            label = re.sub(r'space=\{ kind = "(\w+)"[^}]*\}', r"\1", label)  # space={ kind = "grid", ... } -> grid
            label = re.sub(r"(machine|energy)\.|_rate|\"", "", label)
            labels[f"run_{int(r['run']):04d}"] = label.strip() or "-"
    return labels

print(f"{'sweep / label':58} {'n':>2} {'epoch':>6} " + " ".join(f"{c:>6}" for c in COLS))
for sweep in map(Path, args):
    labels = label_of(sweep)
    groups = {}
    for d in [sweep] if (sweep / "metrics.csv").exists() else sorted(sweep.glob("run_*")):
        r = run_stats(d) if (d / "metrics.csv").exists() else None
        if r:
            groups.setdefault(labels.get(d.name, d.name), []).append(r)
    for label, rs in groups.items():
        m = {c: st.mean(r[0][c] for r in rs) for c in COLS}
        name = f"{sweep.name}: {label}"[:58]
        fmt = lambda c: f"{m[c]:6.3f}" if c in ("live", "top", "self", "hij", "fid") else f"{m[c]:6.1f}"
        print(f"{name:58} {len(rs):>2} {min(r[1] for r in rs):>6} " + " ".join(fmt(c) for c in COLS))
